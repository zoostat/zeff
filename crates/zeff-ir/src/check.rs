//! Lowering the syntax tree to the typed IR, with every check that needs no data (Language
//! Reference, section 3.7, "Name lookup" and "Resolution by parameter type"; section 11).
//!
//! Every statement is checked, and every error found is reported, so that a mistake late in a
//! script shows with the rest. A statement that fails still leaves an expression in the IR, typed
//! `Unknown`, which no later check reports again.

use crate::ir::{
    Arm, Binding, BindingId, BindingKind, Block, Call, CallSignature, Dag, DagEdge, DagEdgeKind,
    Expr, ExprKind, FnId, Formula, Function, FunctionValue, Instruments, Param, Program,
    RecordField, Slot, Spread, Statement, Term, TermKind, TermStep,
};
use crate::schema::{FrameSchema, ImportRequest, SchemaLookup, Schemas, statement_hash};
use crate::ty::{ResultKind, Ty};
use std::rc::Rc;
use zeff_diagnostics::messages::no_variable;
use zeff_diagnostics::{Diagnostic, Diagnostics, Edit, Fix, Severity, Span, did_you_mean};

/// The schemas of frame bindings while a function body is evaluated for its result's schema.
type SchemaEnv = std::collections::HashMap<BindingId, Rc<FrameSchema>>;
use zeff_registry::{Registered, Registry, Rest};
use zeff_syntax::ast;
use zeff_syntax::ast::UnaryOp;
use zeff_syntax::written::written;

/// The checked program and everything found on the way.
#[derive(Debug, Clone)]
pub struct Checked {
    pub program: Program,
    pub diagnostics: Diagnostics,
}

/// Parse and check the text of a script.
pub fn check_source(file: &str, text: &str, registry: &Registry) -> Checked {
    let parsed = zeff_syntax::parse(file, text);
    let mut checked = check_with_text(file, &parsed.script, registry, Some(text));
    let mut all: Vec<Diagnostic> = parsed.diagnostics.into_vec();
    all.extend(checked.diagnostics.into_vec());
    all.sort_by_key(|d| d.labels.first().map_or(usize::MAX, |l| l.span.start));
    let mut diagnostics = Diagnostics::new();
    for d in all {
        diagnostics.push(d);
    }
    checked.diagnostics = diagnostics;
    checked
}

/// Lower a parsed script.
pub fn check(file: &str, script: &ast::Script, registry: &Registry) -> Checked {
    check_with_text(file, script, registry, None)
}

/// Lower a parsed script, with its text when known, which gives each function its hash.
pub fn check_with_text(
    file: &str,
    script: &ast::Script,
    registry: &Registry,
    text: Option<&str>,
) -> Checked {
    check_project(file, script, registry, text, &[])
}

/// A module of the project's `functions/` folder, parsed (Language Reference, section 5.3,
/// "Modules"): its name (the file's stem), its project-relative file, its text and its items.
#[derive(Debug, Clone)]
pub struct ModuleSource {
    pub name: String,
    pub file: String,
    pub text: String,
    pub script: ast::Script,
}

/// Lower a script with the project's modules: the modules' functions and the script's share one
/// program; a module holds only `///` text, `fn` definitions and `use` lines, sees every other
/// module's public functions, and a script sees what its `use` lines bring in (section 5.3).
pub fn check_project(
    file: &str,
    script: &ast::Script,
    registry: &Registry,
    text: Option<&str>,
    modules: &[ModuleSource],
) -> Checked {
    check_project_with(file, script, registry, text, modules, None)
}

/// [`check_project`] with the engine's schemas (section 11, "Checking before running"): the
/// variables of every frame whose schema the engine knows are checked before anything runs.
pub fn check_project_with(
    file: &str,
    script: &ast::Script,
    registry: &Registry,
    text: Option<&str>,
    modules: &[ModuleSource],
    schemas: Option<&dyn Schemas>,
) -> Checked {
    let mut checker = Checker::new(file, registry, text);
    checker.schemas = schemas;
    // The modules: each a name that is one, holding only `///` text, `fn` definitions and `use`
    // lines (Z0323); their signatures are collected before anything else (section 5.3, "Order").
    checker.modules = modules.iter().map(|m| m.name.clone()).collect();
    let mut module_definitions: Vec<(usize, &ast::FnDef)> = Vec::new();
    for (i, module) in modules.iter().enumerate() {
        checker.file = module.file.clone();
        checker.current_module = Some(module.name.clone());
        checker.check_module_name(module);
        for item in &module.script.items {
            match item {
                ast::Item::Fn(f) => {
                    checker.declare(f);
                    module_definitions.push((i, f));
                }
                ast::Item::Use(u) => checker.use_decl(u, false),
                ast::Item::Statement(s) => checker.report(
                    Diagnostic::error(
                        "Z0323",
                        "a module file holds `///` text, `fn` definitions and `use` lines only",
                    )
                    .primary(s.span, "a statement in a module")
                    .help("move the statement to a script in `scripts/`. A module's functions take what they need as arguments"),
                ),
            }
        }
    }
    checker.current_module = None;
    checker.file = file.to_string();
    // The script's signatures, so that a body or a statement may call a function defined later;
    // then the bodies, the modules' first; then the statements.
    let definitions: Vec<&ast::FnDef> = script
        .items
        .iter()
        .filter_map(|item| match item {
            ast::Item::Fn(f) => Some(f),
            _ => None,
        })
        .collect();
    // The script's own bindings, by name, for the help of Z0101 inside a body: the bodies are
    // checked before the statements, so they are collected from the text.
    checker.hidden_scope = script
        .items
        .iter()
        .filter_map(|item| match item {
            ast::Item::Statement(ast::Stmt {
                kind: ast::StmtKind::Let { name, .. },
                ..
            }) => Some(name.text.clone()),
            _ => None,
        })
        .collect();
    for f in &definitions {
        checker.declare(f);
    }
    // The script's `use` lines, before any body: a function of the script sees what they bring
    // in as its top level does (section 5.3, "Scope" and "Modules").
    for item in &script.items {
        if let ast::Item::Use(u) = item {
            checker.use_decl(u, true);
        }
    }
    let mut index = 0;
    for (i, f) in &module_definitions {
        checker.file = modules[*i].file.clone();
        checker.current_module = Some(modules[*i].name.clone());
        checker.text = Some(modules[*i].text.as_str());
        checker.function_body(f, index);
        index += 1;
    }
    checker.current_module = None;
    checker.file = file.to_string();
    checker.text = text;
    for f in &definitions {
        checker.function_body(f, index);
        index += 1;
    }
    checker.check_recursion();
    let mut statements = Vec::new();
    for item in &script.items {
        match item {
            ast::Item::Use(_) | ast::Item::Fn(_) => {}
            ast::Item::Statement(s) => {
                if let Some(statement) = checker.statement(s) {
                    statements.push(statement);
                }
            }
        }
    }
    let functions = lowered_functions(checker.functions, &checker.signatures);
    let mut schemas: Vec<(Span, FrameSchema)> = checker
        .frame_schemas
        .iter()
        .map(|(span, schema)| (*span, (**schema).clone()))
        .collect();
    schemas.sort_by_key(|(span, _)| (span.start, span.end));
    let mut bound_schemas: Vec<(BindingId, FrameSchema)> = checker
        .binding_schemas
        .iter()
        .map(|(id, schema)| (*id, (**schema).clone()))
        .collect();
    bound_schemas.sort_by_key(|(id, _)| *id);
    let run_time_frames = checker.run_time_statements;
    Checked {
        program: Program {
            statements,
            bindings: checker.bindings,
            functions,
            schemas,
            bound_schemas,
            frame_lets: checker.frame_lets,
            run_time_frames,
        },
        diagnostics: checker.found,
    }
}

/// The type names that are values for `types:` (section 3.7, "Words and types").
/// The type names a script may write as values (section 3.7, "Words and types": for `to`, `is`,
/// `type_of` comparisons and `types:`); the result types join them at step 12 of release 0.4.0.
const TYPE_NAMES: &[&str] = &[
    "Bool",
    "Int",
    "Float",
    "Str",
    "Date",
    "DateTime",
    "Category",
    "Frame",
    "Table",
    "Plot",
    "Column",
    "List",
    "Range",
    "Record",
    "Mapping",
    "Distribution",
    "Formula",
    "Dag",
    "Terms",
    "Term",
    "Result",
    "RegFit",
    "IvFit",
    "GlmFit",
    "TestResult",
    "Failed",
    "Any",
    "Type",
];

struct Checker<'a> {
    file: String,
    registry: &'a Registry,
    found: Diagnostics,
    /// Where the function being checked gives back a function literal, as the value of its
    /// body or of a `return`: each is refused where it stands (Z0205; open decision #348,
    /// question 4).
    returned_literals: Vec<Span>,
    bindings: Vec<Binding>,
    /// The bindings in scope, by name; a later `let` shadows an earlier one.
    scope: Vec<(String, BindingId)>,
    /// How many frame-method arguments that take columns enclose the expression being checked:
    /// inside one, a bare name is a column of the receiver before it is a binding.
    frame_scope: usize,
    /// The bindings with a built-in function's name that a call has been warned of (W0101):
    /// the warning is given once for a binding, at the first call.
    hidden_told: Vec<BindingId>,
    /// The schema of the frame each enclosing definition is written on (`data.aggregate(m =
    /// max(day))`), innermost last, `None` where the checker does not know it: what a reducer
    /// inside the definition is asked of.
    definition_schemas: Vec<Option<Rc<FrameSchema>>>,
    /// The definitions of the enclosing `aggregate` checked so far, each one value per group:
    /// a later definition names an earlier one as that value, not as a column (section 3.7,
    /// "Definitions in one call").
    scalar_definitions: Vec<(String, Ty)>,
    /// How many formulas are being lowered: inside one, a bare name is a variable of the frame the
    /// formula will be used with (section 3.7, "Resolution by parameter type").
    formula_depth: usize,
    /// How many `fe:` arguments are being lowered: their terms are read as a formula's are, and
    /// a refusal names `fe:` where it would name the formula.
    effects_depth: usize,
    /// How many expressions over terms are being lowered (`test`, `derive`): inside one, a bare
    /// name is a coefficient of the fit, never a column or a binding (section 7.2).
    term_depth: usize,
    /// The loop variables in scope, innermost last, for W0302 (a `let` that shadows one).
    loops: Vec<String>,
    /// How many record literals enclose the expression being checked: inside one, a bare name
    /// that some parameter of the registry accepts as a word is that word, `{se: robust}`
    /// (section 3.1, "Definitions": option records), kept for the call the record is spread into.
    record_depth: usize,
    /// Every word some registered parameter accepts.
    words: std::collections::BTreeSet<String>,
    /// The bindings whose value comes from `attempt` and may be a `Failed` value (section 3.7,
    /// "Failed values"), and those among them a guard has narrowed for the current block
    /// ("Narrowing"); a method on an unguarded one is W0209.
    maybe_failed: std::collections::HashSet<BindingId>,
    safe: Vec<BindingId>,
    /// The engine's schemas (section 11, "Checking before running"; step 20 of release 0.6.0),
    /// when a project supplies them; without them every frame is checked when the script runs.
    schemas: Option<&'a dyn Schemas>,
    /// The schema of each frame-making expression, by its span, and of each binding that holds
    /// such a frame.
    frame_schemas: std::collections::HashMap<Span, Rc<FrameSchema>>,
    binding_schemas: std::collections::HashMap<BindingId, Rc<FrameSchema>>,
    /// For each function, the pairs (frame parameter, `Var` parameter) its body uses together,
    /// so that a call can check the variable against the frame it gives (section 3.7).
    var_uses: Vec<Vec<(usize, usize)>>,
    /// The span of the script statement being checked, for the hash under which a run records
    /// the columns of a step checked at run time.
    current_statement: Option<Span>,
    /// The script's statements that make such a frame, with their hashes.
    run_time_statements: Vec<(Span, u64)>,
    /// The script's own `let` statements that bind a frame, with their hashes.
    frame_lets: Vec<(Span, u64)>,
    /// How many project functions are being evaluated for their result's schema, one inside
    /// another; a bound, since a function may not call itself (Z0108).
    schema_depth: usize,
    /// The script's text, for the functions' hashes.
    text: Option<&'a str>,
    /// The signatures of the script's functions, collected before any body or statement is
    /// checked, so that definitions are order-independent (section 5.3, "Order").
    signatures: Vec<Signature>,
    /// The lowered functions, by the same index.
    functions: Vec<Option<Function>>,
    /// The function whose body is being checked, and the functions each body calls, for the
    /// recursion check (Z0108).
    current_function: Option<FnId>,
    /// The parameters of the function being checked that are a variable or a list of
    /// variables the caller may leave out, `group: Var?`: `is_missing` may be asked of one
    /// (open decision #341).
    optional_variables: Vec<BindingId>,
    calls: Vec<Vec<(FnId, Span)>>,
    /// The script's bindings while a function body is checked, for the help of Z0101.
    hidden_scope: Vec<String>,
    /// The names of the project's modules, in `functions/`.
    modules: Vec<String>,
    /// The module whose items are being checked, or `None` for the script.
    current_module: Option<String>,
    /// The functions the script's `use` lines brought in, by name (section 5.3, "Modules").
    imported: Vec<(String, FnId)>,
    /// Every built-in a lowered call or function value names, in order, for the loader of the
    /// built-ins written in Zeff (the tier rule and the generated "Warnings and notes").
    called: Vec<(String, String)>,
    /// The codes the bodies give `warn` and `note`, each once.
    raised_codes: Vec<String>,
    /// The codes a built-in's body gives `error` (open decision #89), each once.
    raised_error_codes: Vec<String>,
    /// While a built-in written in Zeff is checked: the form under check (which of its scalar
    /// parameters are read as columns, section 3.7, "Columns and scalars", and the type chosen
    /// for each parameter declared with several types, open decision #68).
    form_under: Option<FormUnder>,
    /// Whether the file is a built-in's (Engine and Project Specification, section 9.1), where a
    /// parameter may be declared with several types, `x: Bool | Int`, and the result typed by
    /// `Join` or `Same`.
    builtin_file: bool,
    /// Every field a function body reads from a parameter typed `Record` alone: the function, the
    /// parameter's binding, the field and where it is read, so that the call that supplies the
    /// record can check it has the field (section 3.7, "Records"; `iterate`'s state).
    record_reads: Vec<(FnId, BindingId, String, Span)>,
}

impl<'a> Checker<'a> {
    fn new(file: &str, registry: &'a Registry, text: Option<&'a str>) -> Self {
        Checker {
            file: file.to_string(),
            registry,
            found: Diagnostics::new(),
            returned_literals: Vec::new(),
            bindings: Vec::new(),
            scope: Vec::new(),
            frame_scope: 0,
            hidden_told: Vec::new(),
            definition_schemas: Vec::new(),
            scalar_definitions: Vec::new(),
            formula_depth: 0,
            effects_depth: 0,
            term_depth: 0,
            loops: Vec::new(),
            record_depth: 0,
            maybe_failed: std::collections::HashSet::new(),
            safe: Vec::new(),
            schemas: None,
            frame_schemas: std::collections::HashMap::new(),
            binding_schemas: std::collections::HashMap::new(),
            var_uses: Vec::new(),
            current_statement: None,
            run_time_statements: Vec::new(),
            frame_lets: Vec::new(),
            schema_depth: 0,
            text,
            signatures: Vec::new(),
            functions: Vec::new(),
            current_function: None,
            optional_variables: Vec::new(),
            calls: Vec::new(),
            hidden_scope: Vec::new(),
            modules: Vec::new(),
            current_module: None,
            imported: Vec::new(),
            called: Vec::new(),
            raised_codes: Vec::new(),
            raised_error_codes: Vec::new(),
            form_under: None,
            builtin_file: false,
            record_reads: Vec::new(),
            words: registry
                .functions()
                .iter()
                .flat_map(|f| f.spec.params.iter())
                .filter_map(|p| Ty::parse(p.ty))
                .flat_map(|ty| ty.words())
                .collect(),
        }
    }
}

/// The lowered functions by signature position; one whose body could not be checked stands as
/// an empty function of its name, so that later indices still hold.
fn lowered_functions(functions: Vec<Option<Function>>, signatures: &[Signature]) -> Vec<Function> {
    functions
        .into_iter()
        .zip(signatures.iter())
        .map(|(f, sig)| {
            f.unwrap_or_else(|| Function {
                name: sig.name.clone(),
                name_span: sig.name_span,
                module: sig.module.clone(),
                public: sig.public,
                file: sig.file.clone(),
                params: Vec::new(),
                returns: Ty::Unknown,
                body: Block {
                    statements: Vec::new(),
                    tail: None,
                    span: sig.name_span,
                },
                span: sig.name_span,
                doc: Vec::new(),
                hash: 0,
            })
        })
        .collect()
}

/// The text of a type as written, `Column<Float>`, `keep | snake`, `Fn(Float) -> Float`.
pub fn type_text(ty: &ast::Type) -> String {
    written_type(ty)
}

/// A built-in function written in Zeff, checked and lowered (Engine and Project Specification,
/// section 9.1): the program holding it and its private helpers, its index, every built-in its
/// bodies call, and how many forms were checked.
#[derive(Debug, Clone)]
pub struct BuiltinChecked {
    /// One lowering per form, the written form first; the interpreter runs the form whose
    /// columns match the arguments given.
    pub forms: Vec<BuiltinForm>,
    pub calls: Vec<(String, String)>,
    /// The codes the bodies give `warn` and `note` (section 5.4), for the page's "Warnings and
    /// notes".
    pub codes: Vec<String>,
    /// The codes the bodies give `error` (`error(message, code: Z0401)`, in a built-in's file
    /// alone; open decision #89), for the same part of the page.
    pub error_codes: Vec<String>,
    /// Whether the first parameter is the enclosing frame (open decision #69), which a call
    /// never gives: the interpreter supplies the frame of the frame method the call stands in.
    pub enclosing: bool,
    /// The pragmas of the file (Language Reference, section 11.1), which silence a warning of
    /// the body where they stand.
    pub allows: Vec<zeff_syntax::Allow>,
}

/// Whether `text` has the shape of a diagnostic code: `W` or `Z` and four digits.
pub fn is_code_text(text: &str) -> bool {
    text.len() == 5 && text.starts_with(['W', 'Z']) && text[1..].bytes().all(|b| b.is_ascii_digit())
}

/// Whether a parameter is written `data: Frame = enclosing`: in a built-in's file, and there
/// only, the first parameter so marked is the enclosing frame, the frame of the frame method
/// the call stands in (the group's rows under `by:`), which the interpreter supplies and the
/// usage line leaves out (Engine and Project Specification, section 9.1; open decision #69).
pub fn enclosing_param(p: &ast::Param) -> bool {
    matches!(
        p.default.as_ref().map(|d| &d.kind),
        Some(ast::ExprKind::Name(path)) if path.segments.len() == 1 && path.segments[0].text == "enclosing"
    )
}

/// One form of a built-in written in Zeff: which parameters are given as columns, the type
/// chosen for each parameter declared with several types (`None` for one declared with one), and
/// the body lowered under those types (a call inside it lifts exactly where this form needs it).
#[derive(Debug, Clone)]
pub struct BuiltinForm {
    pub columns: Vec<bool>,
    pub chosen: Vec<Option<Ty>>,
    pub program: Program,
    pub function: FnId,
}

/// The form of a built-in under check: the function, which of its parameters are read as columns,
/// and the type chosen for each parameter declared with several types.
#[derive(Debug, Clone)]
struct FormUnder {
    name: String,
    columns: Vec<bool>,
    chosen: Vec<Option<Ty>>,
}

/// The type of one item of a list whose items have the type `items`: an item of a `List`
/// written alone, a list of any items (section 4; open decision #348, question 3), has a type
/// the checker does not know, as a field of a `Record` written alone has.
fn one_item(items: &Ty) -> Ty {
    match items {
        Ty::Any => Ty::Unknown,
        other => other.clone(),
    }
}

/// Where a function's body gives back a function literal: the value of the body (its last
/// expression) and of every `return`, through the branches of an `if` or a `case`. A literal
/// inside a call's arguments is not one of them: that is where a literal stands.
fn literals_given_back(body: &ast::Block, out: &mut Vec<Span>) {
    fn value(e: &ast::Expr, out: &mut Vec<Span>) {
        match &e.kind {
            ast::ExprKind::FnLiteral { .. } => out.push(e.span),
            ast::ExprKind::Paren(inner) => value(inner, out),
            ast::ExprKind::If {
                then, otherwise, ..
            } => {
                block(then, true, out);
                match otherwise.as_deref() {
                    Some(ast::Else::If(e)) => value(e, out),
                    Some(ast::Else::Block(b)) => block(b, true, out),
                    None => {}
                }
            }
            ast::ExprKind::Case { arms } => {
                for arm in arms {
                    match &arm.body {
                        ast::ArmBody::Expr(e) => value(e, out),
                        ast::ArmBody::Block(b) => block(b, true, out),
                    }
                }
            }
            _ => {}
        }
    }
    // Every `return` of a block, at any depth, and, where the block is itself a value, its
    // last expression.
    fn block(b: &ast::Block, is_value: bool, out: &mut Vec<Span>) {
        let last = b.statements.len().saturating_sub(1);
        for (i, statement) in b.statements.iter().enumerate() {
            match &statement.kind {
                ast::StmtKind::Return(Some(e)) => value(e, out),
                ast::StmtKind::Expr(e) if is_value && i == last => value(e, out),
                ast::StmtKind::Expr(e) => returns_in(e, out),
                ast::StmtKind::For(f) => block(&f.body, false, out),
                _ => {}
            }
        }
    }
    // The `return`s inside an `if` or a `case` that is a statement, not a value.
    fn returns_in(e: &ast::Expr, out: &mut Vec<Span>) {
        match &e.kind {
            ast::ExprKind::If {
                then, otherwise, ..
            } => {
                block(then, false, out);
                match otherwise.as_deref() {
                    Some(ast::Else::If(e)) => returns_in(e, out),
                    Some(ast::Else::Block(b)) => block(b, false, out),
                    None => {}
                }
            }
            ast::ExprKind::Case { arms } => {
                for arm in arms {
                    if let ast::ArmBody::Block(b) = &arm.body {
                        block(b, false, out);
                    }
                }
            }
            _ => {}
        }
    }
    block(body, true, out);
}

/// `Join` or `Same` written as a return type in a built-in's file (open decision #68): a rule
/// resolved under each form rather than a type.
fn joined_return(ty: &ast::Type) -> Option<&'static str> {
    match &ty.kind {
        ast::TypeKind::Named { path, args } if args.is_empty() && path.segments.len() == 1 => {
            match path.segments[0].text.as_str() {
                "Join" => Some("Join"),
                "Same" => Some("Same"),
                _ => None,
            }
        }
        _ => None,
    }
}

/// The one type of several, joined left to right (section 3.7, "Joining types"); `None` when two
/// do not join.
fn join_all(types: &[Ty]) -> Option<Ty> {
    let (first, rest) = types.split_first()?;
    rest.iter()
        .try_fold(first.clone(), |so_far, t| Ty::join(&so_far, t))
}

/// A problem found in a built-in's file: the form it was found under (empty for the written
/// one, else which parameters were read as columns) and the diagnostic.
#[derive(Debug, Clone)]
pub struct BuiltinProblem {
    pub form: String,
    pub diagnostic: Diagnostic,
}

/// Check and lower the file of a built-in written in Zeff: it holds `///` text and `fn`
/// definitions only, one public function called `name` and the private helpers (`_x`) only it
/// uses. When `lift` is set (a scalar function of `core`, or a method that applies row by row,
/// section 3.7, "Columns and scalars"), the body is checked once for every way its scalar
/// parameters may be given as columns, since a column reaches the body whole and its operators
/// lift; the program kept is the written form's. Any diagnostic, a warning included, is a build
/// failure, since a built-in ships clean.
pub fn check_builtin(
    name: &str,
    file: &str,
    text: &str,
    registry: &Registry,
    lift: bool,
) -> Result<BuiltinChecked, Vec<BuiltinProblem>> {
    let parsed = zeff_syntax::parse(file, text);
    let plain = |d: Diagnostic| BuiltinProblem {
        form: String::new(),
        diagnostic: d,
    };
    let mut problems: Vec<BuiltinProblem> = parsed
        .diagnostics
        .into_vec()
        .into_iter()
        .map(plain)
        .collect();
    let mut definitions: Vec<&ast::FnDef> = Vec::new();
    for item in &parsed.script.items {
        match item {
            ast::Item::Fn(f) => definitions.push(f),
            ast::Item::Use(u) => problems.push(plain(
                Diagnostic::error(
                    "Z0323",
                    "a built-in's file holds `///` text and `fn` definitions only",
                )
                .in_file(file)
                .primary(u.span, "a `use` line in a built-in's file")
                .help("a built-in calls the functions of its own package and of the packages below it by their names. Nothing is brought in"),
            )),
            ast::Item::Statement(s) => problems.push(plain(
                Diagnostic::error(
                    "Z0323",
                    "a built-in's file holds `///` text and `fn` definitions only",
                )
                .in_file(file)
                .primary(s.span, "a statement in a built-in's file")
                .help("a built-in is one function and the private helpers only it uses"),
            )),
        }
    }
    let Some(main) = definitions.iter().position(|f| f.name.text == name) else {
        problems.push(plain(
            Diagnostic::error(
                "Z0323",
                format!("`{file}` defines no function called `{name}`"),
            )
            .in_file(file)
            .primary(Span::new(0, 0), "the file")
            .help("a built-in's file is named after the one public function it defines"),
        ));
        return Err(problems);
    };
    for f in &definitions {
        if f.name.text != name && !f.name.text.starts_with('_') {
            problems.push(plain(
                Diagnostic::error(
                    "Z0323",
                    format!("`{}` is a second public function in `{file}`", f.name.text),
                )
                .in_file(file)
                .primary(f.name.span, "a second public function")
                .help(format!("a file holds one built-in, `{name}`, and the private helpers only it uses, named with a leading `_`")),
            ));
        }
    }
    // The enclosing frame (open decision #69): `data: Frame = enclosing` marks the first
    // parameter of the built-in's own `fn` line, typed `Frame`; a helper takes the frame as an
    // argument, and the page has no entry for it, since a call gives no argument for it.
    for f in &definitions {
        for (i, p) in f.params.iter().enumerate() {
            if !enclosing_param(p) {
                continue;
            }
            let d = p
                .default
                .as_ref()
                .expect("a marked parameter has a default");
            let problem = if f.name.text != name {
                Some((
                    "the enclosing frame belongs to the built-in's own `fn` line",
                    format!(
                        "a helper takes the frame as an argument: `{}(data: Frame, ...)`, called with the frame `{name}` was given",
                        f.name.text
                    ),
                ))
            } else if i != 0 {
                Some((
                    "the enclosing frame is the first parameter",
                    format!(
                        "write `{}: Frame = enclosing` first, before the arguments a call gives",
                        p.name.text
                    ),
                ))
            } else if written_type(&p.ty) != "Frame" {
                Some((
                    "the enclosing frame is typed `Frame`",
                    format!(
                        "write `{}: Frame = enclosing`. The frame method the call stands in supplies a frame, never `NA`",
                        p.name.text
                    ),
                ))
            } else {
                None
            };
            if let Some((message, help)) = problem {
                problems.push(plain(
                    Diagnostic::error("Z0323", message)
                        .in_file(file)
                        .primary(d.span, "`= enclosing`")
                        .help(help),
                ));
            }
        }
    }
    let enclosing = definitions[main]
        .params
        .first()
        .is_some_and(enclosing_param);
    if enclosing {
        let hidden = &definitions[main].params[0].name.text;
        for line in &definitions[main].doc {
            if line.text.trim_start().starts_with('>') {
                break;
            }
            if line
                .text
                .split_once(':')
                .is_some_and(|(key, _)| key.trim() == hidden)
            {
                problems.push(plain(
                    Diagnostic::error(
                        "Z0323",
                        format!("the help of `{name}` describes `{hidden}`, the enclosing frame, which a call never gives"),
                    )
                    .in_file(file)
                    .primary(line.span, "no entry for the enclosing frame")
                    .help("the page lists the arguments of the usage line. Say in the description that the function stands inside a frame method"),
                ));
            }
        }
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    // The types each parameter may take: the options of one declared with several types
    // (`x: Bool | Int | Float | Str`, open decision #68), or the one it is declared with (an
    // optional type, `Float?`, is never read as a column).
    let main_params = &definitions[main].params;
    let declared: Vec<Option<Ty>> = main_params
        .iter()
        .map(|p| Ty::parse(&written_type(&p.ty)))
        .collect();
    let options: Vec<Vec<Option<Ty>>> = main_params
        .iter()
        .map(
            |p| match Ty::parse(written_type(&p.ty).trim_end_matches('?')) {
                Some(Ty::Union(types)) => types.into_iter().map(Some).collect(),
                _ => vec![None],
            },
        )
        .collect();
    // Every choice of one type per parameter, in the order written; when the result is `Join`,
    // a choice whose types do not join is left out, since no call reaches it (Z0214).
    let mut choices: Vec<Vec<Option<Ty>>> = vec![Vec::new()];
    for param in &options {
        choices = choices
            .iter()
            .flat_map(|so_far| {
                param.iter().map(move |option| {
                    let mut choice = so_far.clone();
                    choice.push(option.clone());
                    choice
                })
            })
            .collect();
    }
    if joined_return(&definitions[main].ret) == Some("Join") {
        choices.retain(|chosen| {
            let types: Vec<Ty> = chosen
                .iter()
                .zip(&declared)
                .filter_map(|(c, d)| c.clone().or_else(|| d.clone()))
                .collect();
            types.is_empty() || join_all(&types).is_some()
        });
    }
    // Under each choice, the scalar parameters, each of which a column may stand for when the
    // function lifts.
    let mut plan: Vec<(Vec<Option<Ty>>, Vec<usize>)> = Vec::new();
    for chosen in choices {
        let scalar_positions: Vec<usize> = if lift {
            chosen
                .iter()
                .zip(&declared)
                .enumerate()
                .filter(|(_, (c, d))| c.as_ref().or(d.as_ref()).is_some_and(scalar_type))
                .map(|(i, _)| i)
                .collect()
        } else {
            Vec::new()
        };
        if scalar_positions.len() > 8 {
            problems.push(plain(
                Diagnostic::error(
                    "Z0323",
                    format!(
                        "`{name}` has {} scalar parameters. A lifted built-in may have at most 8",
                        scalar_positions.len()
                    ),
                )
                .in_file(file)
                .primary(definitions[main].name.span, "too many forms to check")
                .help("take a list where the function needs many values"),
            ));
            return Err(problems);
        }
        plan.push((chosen, scalar_positions));
    }
    let total: usize = plan.iter().map(|(_, s)| 1usize << s.len()).sum();
    if total > 256 {
        problems.push(plain(
            Diagnostic::error(
                "Z0323",
                format!("`{name}` has {total} forms to check. A built-in may have at most 256"),
            )
            .in_file(file)
            .primary(definitions[main].name.span, "too many forms to check")
            .help(
                "fewer parameters of several types, or a list where the function needs many values",
            ),
        ));
        return Err(problems);
    }
    let mut lowered: Vec<BuiltinForm> = Vec::new();
    let mut calls: Vec<(String, String)> = Vec::new();
    let mut codes: Vec<String> = Vec::new();
    let mut error_codes: Vec<String> = Vec::new();
    let mut seen: Vec<(String, String, usize)> = Vec::new();
    for (chosen, scalar_positions) in &plan {
        for form in 0..(1usize << scalar_positions.len()) {
            let mask: Vec<bool> = (0..main_params.len())
                .map(|i| {
                    scalar_positions
                        .iter()
                        .position(|p| *p == i)
                        .is_some_and(|bit| form & (1 << bit) != 0)
                })
                .collect();
            let mut parts: Vec<String> = Vec::new();
            for (i, p) in main_params.iter().enumerate() {
                if let Some(t) = &chosen[i] {
                    parts.push(format!("`{}` read as {}", p.name.text, t.with_article()));
                }
                if mask[i] {
                    parts.push(format!("`{}` given as a column", p.name.text));
                }
            }
            let form_text = if parts.is_empty() {
                String::new()
            } else {
                format!("with {}", parts.join(" and "))
            };
            let mut checker = Checker::new(file, registry, Some(text));
            checker.builtin_file = true;
            checker.form_under = Some(FormUnder {
                name: name.to_string(),
                columns: mask.clone(),
                chosen: chosen.clone(),
            });
            for f in &definitions {
                checker.declare(f);
            }
            for (i, f) in definitions.iter().enumerate() {
                checker.function_body(f, i);
            }
            checker.check_recursion();
            let found = checker.found.into_vec();
            let functions = lowered_functions(checker.functions, &checker.signatures);
            lowered.push(BuiltinForm {
                columns: mask,
                chosen: chosen.clone(),
                program: Program {
                    statements: Vec::new(),
                    bindings: checker.bindings,
                    functions,
                    schemas: Vec::new(),
                    bound_schemas: Vec::new(),
                    frame_lets: Vec::new(),
                    run_time_frames: Vec::new(),
                },
                function: main,
            });
            calls.extend(checker.called);
            for code in checker.raised_codes {
                if !codes.contains(&code) {
                    codes.push(code);
                }
            }
            for code in checker.raised_error_codes {
                if !error_codes.contains(&code) {
                    error_codes.push(code);
                }
            }
            for d in found {
                let key = (
                    d.code.clone(),
                    d.message.clone(),
                    d.labels.first().map_or(0, |l| l.span.start),
                );
                if !seen.contains(&key) {
                    seen.push(key);
                    problems.push(BuiltinProblem {
                        form: form_text.clone(),
                        diagnostic: d,
                    });
                }
            }
        }
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    calls.sort();
    calls.dedup();
    codes.sort();
    error_codes.sort();
    Ok(BuiltinChecked {
        forms: lowered,
        calls,
        codes,
        error_codes,
        enclosing,
        allows: parsed.allows,
    })
}

/// A function's signature as the pre-pass collects it.
#[derive(Debug, Clone)]
struct Signature {
    name: String,
    name_span: Span,
    params: Vec<(String, Ty, bool, Span)>,
    returns: Ty,
    module: Option<String>,
    public: bool,
    file: String,
}

/// The functions a function may not call (section 3.7, "Effects"; Z0110): those whose result
/// depends on something outside the arguments, or that write.
const SCRIPT_ONLY: &[&str] = &["import", "save", "export", "seed", "today", "now", "timer"];

/// The keys of a `///` page besides the parameters (section 9.1 of the Engine and Project
/// Specification), which Z0320 never names.
const DOC_KEYS: &[&str] = &[
    "returns",
    "details",
    "reference",
    "references",
    "example",
    "examples",
    // Of the contract of 0.8.0, the one key of a single word; the others (`in brief`,
    // `missing values`, `coming from`, `common mistake`) have a space, which no parameter has.
    "related",
];

impl Checker<'_> {
    fn report(&mut self, diagnostic: Diagnostic) {
        self.found.push(diagnostic.in_file(self.file.clone()));
    }

    /// Z0304: a construct the grammar has but this release does not run.
    fn not_yet(&mut self, span: Span, what: &str, release: &str, help: &str) {
        self.report(
            Diagnostic::error("Z0304", format!("{what} is not available in this release"))
                .primary(span, format!("arrives with Zeff {release}"))
                .help(help),
        );
    }

    /// A `dag { }` block (section 7.3) lowered to a graph: the nodes in the order first
    /// written, each edge once, a chain as its edges and a group as an edge for each of its
    /// members. Z0508 for what is no graph of causes: an edge from a node to itself, a node
    /// declared both `latent` and `selected`, and a directed cycle, which is named. The names
    /// are not looked up anywhere: a graph is checked against a frame only when it is used
    /// with one.
    fn dag(&mut self, lines: &[ast::DagLine], span: Span) -> Expr {
        let mut nodes: Vec<String> = Vec::new();
        let mut edges: Vec<DagEdge> = Vec::new();
        // Where each directed edge was written, for the message of a cycle.
        let mut written_at: Vec<Span> = Vec::new();
        let (mut latent, mut selected): (Vec<usize>, Vec<usize>) = (Vec::new(), Vec::new());
        let mut sound = true;
        let place = |nodes: &mut Vec<String>, name: &str| -> usize {
            match nodes.iter().position(|n| n == name) {
                Some(at) => at,
                None => {
                    nodes.push(name.to_string());
                    nodes.len() - 1
                }
            }
        };
        for line in lines {
            match line {
                ast::DagLine::Edges {
                    nodes: written,
                    edges: links,
                } => {
                    let members = |node: &ast::DagNode| -> Vec<ast::Ident> {
                        match node {
                            ast::DagNode::Single(name) => vec![name.clone()],
                            ast::DagNode::Group(names) => names.clone(),
                        }
                    };
                    // Every node of the line is a node of the graph, in the order written,
                    // one that stands alone among them.
                    for node in written {
                        for name in members(node) {
                            place(&mut nodes, &name.text);
                        }
                    }
                    for (i, link) in links.iter().enumerate() {
                        let kind = match link {
                            ast::EdgeKind::Directed => DagEdgeKind::Directed,
                            ast::EdgeKind::Bidirected => DagEdgeKind::Bidirected,
                            ast::EdgeKind::Undirected => DagEdgeKind::Undirected,
                        };
                        for left in members(&written[i]) {
                            for right in members(&written[i + 1]) {
                                let (from, to) = (
                                    place(&mut nodes, &left.text),
                                    place(&mut nodes, &right.text),
                                );
                                if from == to {
                                    sound = false;
                                    self.report(
                                        Diagnostic::error(
                                            "Z0508",
                                            format!(
                                                "`{}` is joined to itself in a `dag {{ }}` block",
                                                left.text
                                            ),
                                        )
                                        .primary(right.span, "the same node on both sides")
                                        .help("an edge joins two different variables. A variable that depends on its own past is two variables, one for each time"),
                                    );
                                    continue;
                                }
                                let same = |e: &DagEdge| {
                                    e.kind == kind
                                        && ((e.from == from && e.to == to)
                                            || (kind != DagEdgeKind::Directed
                                                && e.from == to
                                                && e.to == from))
                                };
                                if !edges.iter().any(same) {
                                    edges.push(DagEdge { from, to, kind });
                                    written_at.push(Span::new(left.span.start, right.span.end));
                                }
                            }
                        }
                    }
                }
                ast::DagLine::Declare { kind, names } => {
                    for name in names {
                        let at = place(&mut nodes, &name.text);
                        let (list, other, word, clash) = match kind {
                            ast::DagDeclaration::Latent => {
                                (&mut latent, &selected, "latent", "selected")
                            }
                            ast::DagDeclaration::Selected => {
                                (&mut selected, &latent, "selected", "latent")
                            }
                        };
                        if other.contains(&at) {
                            sound = false;
                            self.report(
                                Diagnostic::error(
                                    "Z0508",
                                    format!(
                                        "`{}` is declared both `{clash}` and `{word}` in a `dag {{ }}` block",
                                        name.text
                                    ),
                                )
                                .primary(name.span, format!("declared `{clash}` above"))
                                .help("a latent variable is not observed, and the data cannot be selected on what is not observed: declare the variable one or the other"),
                            );
                        } else if !list.contains(&at) {
                            list.push(at);
                        }
                    }
                }
            }
        }
        // A directed cycle, found by following the directed edges from each node in the order
        // written, and named from its first node round to it again.
        let directed: Vec<(usize, usize, usize)> = edges
            .iter()
            .enumerate()
            .filter(|(_, e)| e.kind == DagEdgeKind::Directed)
            .map(|(i, e)| (e.from, e.to, i))
            .collect();
        if let Some((cycle, closing)) = directed_cycle(nodes.len(), &directed) {
            sound = false;
            let mut names: Vec<&str> = cycle.iter().map(|&at| nodes[at].as_str()).collect();
            names.push(nodes[cycle[0]].as_str());
            self.report(
                Diagnostic::error(
                    "Z0508",
                    format!(
                        "the `dag {{ }}` block has a directed cycle: {}",
                        names.join(" -> ")
                    ),
                )
                .primary(written_at[closing], "this edge closes the cycle")
                .help("a causal graph has no cycle: a variable cannot be a cause of itself. For two variables that move together write `a <-> b`. For feedback over time write one variable for each period"),
            );
        }
        if !sound {
            return Expr::error(span);
        }
        Expr {
            ty: Ty::Dag,
            span,
            kind: ExprKind::Dag(Dag {
                nodes,
                edges,
                latent,
                selected,
            }),
        }
    }

    fn lookup(&self, name: &str) -> Option<BindingId> {
        self.scope
            .iter()
            .rev()
            .find(|(n, _)| n == name)
            .map(|(_, id)| *id)
    }

    // ----- statements -----

    fn statement(&mut self, statement: &ast::Stmt) -> Option<Statement> {
        if self.current_function.is_none() {
            self.current_statement = Some(statement.span);
        }
        self.statement_inner(statement)
    }

    fn statement_inner(&mut self, statement: &ast::Stmt) -> Option<Statement> {
        match &statement.kind {
            ast::StmtKind::Let { name, value } => {
                let value = self.expr_keeping(value, None);
                let value = self.no_nothing(value, "bound");
                // A word exists as an argument and as a field of a record (section 3.7, "Words
                // and types"): under a name it could not be used again, since a name written
                // where a word is taken is read as that word (open decision #348, question 1).
                if let Ty::Words(words) = &value.ty
                    && matches!(value.kind, ExprKind::CallFn { .. })
                    && !self.builtin_file
                {
                    let listed = words
                        .iter()
                        .map(|w| format!("`{w}`"))
                        .collect::<Vec<_>>()
                        .join(" or ");
                    self.report(
                        Diagnostic::error(
                            "Z0206",
                            format!("a word cannot be bound, so `{}` cannot hold this", name.text),
                        )
                        .primary(value.span, format!("gives the word {listed}"))
                        .help(format!(
                            "write the call itself where the word is wanted, in place of `{}`. A word stands as an argument or as a field of a record, never under a name",
                            name.text
                        )),
                    );
                }
                if value.ty == Ty::Na {
                    self.report(
                        Diagnostic::error(
                            "Z0219",
                            format!(
                                "`NA` alone has no type, so `{}` cannot be bound to it",
                                name.text
                            ),
                        )
                        .primary(value.span, "the type is unknown")
                        .help(format!(
                            "give it the type of its use, as in `let {} = to(NA, Int)`",
                            name.text
                        )),
                    );
                }
                self.check_binding_name(name);
                if self.loops.contains(&name.text) {
                    self.report(
                        Diagnostic::warning(
                            "W0302",
                            format!("`{}` shadows the loop variable of the same name", name.text),
                        )
                        .primary(name.span, "a `let` with a loop variable's name")
                        .help("the loop variable is hidden until the block ends. A different name keeps both readable"),
                    );
                }
                let id = self.bind(name, value.ty.clone(), BindingKind::Let);
                if matches!(value.kind, ExprKind::Attempt(_)) {
                    self.maybe_failed.insert(id);
                }
                // One of the script's own statements that binds a frame: a run records what
                // it bound under the hash of its text, and what the last run recorded is
                // added to what is known of the frame's variables.
                let recorded = match (self.current_statement, self.text) {
                    (Some(span), Some(text))
                        if value.ty == Ty::Frame
                            && span == statement.span
                            && self.current_function.is_none() =>
                    {
                        let hash = statement_hash(text.get(span.start..span.end).unwrap_or(""));
                        self.frame_lets.push((span, hash));
                        self.schemas.and_then(|s| s.last_frame(hash))
                    }
                    _ => None,
                };
                if let Some(schema) = self.schema_of(&value) {
                    let schema = match recorded {
                        Some(last) => {
                            let mut known = (*schema).clone();
                            if known.rows.is_none() && last.rows.is_some() {
                                known.rows = last.rows;
                                known.rows_last_run = true;
                            }
                            for (name, missing, label) in last.variables {
                                if !known.has(&name) {
                                    continue;
                                }
                                let facts = known.facts_mut(&name);
                                if facts.missing.is_none() {
                                    facts.missing = Some(missing);
                                    facts.last_run = true;
                                }
                                if facts.label.is_empty() && !label.is_empty() {
                                    facts.label = label;
                                }
                            }
                            Rc::new(known)
                        }
                        None => schema,
                    };
                    self.binding_schemas.insert(id, schema);
                }
                Some(Statement::Let {
                    binding: id,
                    value,
                    span: statement.span,
                })
            }
            ast::StmtKind::Expr(e) => {
                let value = self.expr(e, None);
                Some(Statement::Print {
                    value,
                    span: statement.span,
                })
            }
            ast::StmtKind::For(f) => {
                let (binding, iter, body, _) = self.for_loop(f);
                Some(Statement::For {
                    binding,
                    iter,
                    body,
                    span: statement.span,
                })
            }
            // Outside a function the parser's Z0313.
            ast::StmtKind::Return(value) => {
                let returns = self
                    .current_function
                    .map(|id| self.signatures[id].returns.clone())
                    .unwrap_or(Ty::Unknown);
                let name = self
                    .current_function
                    .map(|id| self.signatures[id].name.clone())
                    .unwrap_or_default();
                let value = match value {
                    Some(e) => {
                        // A range is given back as one only by a function declared to.
                        let lowered = if returns == Ty::Range {
                            self.expr_keeping(e, Some(&returns))
                        } else {
                            self.expr(e, Some(&returns))
                        };
                        let lowered = self.no_nothing(lowered, "returned");
                        if returns == Ty::Nothing {
                            self.report(
                                Diagnostic::error(
                                    "Z0225",
                                    format!("`{name}` is declared to return Nothing, but this `return` gives {}", lowered.ty.with_article()),
                                )
                                .primary(lowered.span, "a value")
                                .help("write `return` alone, or declare the type the function gives: `-> Float`"),
                            );
                        } else if !returns.accepts(&lowered.ty) {
                            self.report(
                                Diagnostic::error(
                                    "Z0225",
                                    format!(
                                        "`{name}` is declared to return {}, but this `return` gives {}",
                                        returns.with_article(),
                                        lowered.ty.with_article()
                                    ),
                                )
                                .primary(lowered.span, lowered.ty.with_article())
                                .help("every `return` and the body's last expression give the declared type. Int is accepted for Float"),
                            );
                        }
                        Some(lowered)
                    }
                    None => {
                        if returns != Ty::Nothing && returns != Ty::Unknown {
                            self.report(
                                Diagnostic::error(
                                    "Z0225",
                                    format!("`{name}` is declared to return {}, but this `return` gives nothing", returns.with_article()),
                                )
                                .primary(statement.span, "no value")
                                .help("write the value after `return`"),
                            );
                        }
                        None
                    }
                };
                Some(Statement::Return {
                    value,
                    span: statement.span,
                })
            }
            // Outside a loop both are the parser's Z0313.
            ast::StmtKind::Break => Some(Statement::Break {
                span: statement.span,
            }),
            ast::StmtKind::Continue => Some(Statement::Continue {
                span: statement.span,
            }),
        }
    }

    /// A new binding, in scope from here to the end of the enclosing block.
    fn bind(&mut self, name: &ast::Ident, ty: Ty, kind: BindingKind) -> BindingId {
        let id = self.bindings.len();
        self.bindings.push(Binding {
            name: name.text.clone(),
            ty,
            span: name.span,
            kind,
            in_function: self.current_function.is_some(),
        });
        self.scope.push((name.text.clone(), id));
        id
    }

    /// `for x in xs { body }` (section 5.2): the loop runs over a `List`, a `Range` (a
    /// `List<Int>`) or `Vars`, and binds its variable, typed by the element, for the body alone.
    fn for_loop(&mut self, f: &ast::ForLoop) -> (BindingId, Expr, Block, Ty) {
        let iter = self.expr_keeping(&f.iter, None);
        let iter = self.no_nothing(iter, "run over by `for`");
        let element = match &iter.ty {
            Ty::List(inner) => one_item(inner),
            // Walked from one end to the other, never listed.
            Ty::Range => Ty::Int,
            Ty::Vars => Ty::Var,
            Ty::Unknown => Ty::Unknown,
            other => {
                self.report(
                    Diagnostic::error(
                        "Z0221",
                        format!(
                            "`for` runs over a List, a Range or a list of variables, but this is {}",
                            other.with_article()
                        ),
                    )
                    .primary(iter.span, "not something to loop over")
                    .help("write a list, `[1, 2, 3]`, a range, `1..200`, or `vars(lwage, hours)` for variables. A frame's rows are not looped over, its verbs work on them at once"),
                );
                Ty::Unknown
            }
        };
        self.check_binding_name(&f.var);
        let depth = self.scope.len();
        let binding = self.bind(&f.var, element, BindingKind::LoopVariable);
        self.loops.push(f.var.text.clone());
        let (body, ty) = self.block(&f.body, None);
        self.loops.pop();
        self.scope.truncate(depth);
        (binding, iter, body, ty)
    }

    /// A `let` may not reuse a `core` name (section 3.6, "Built-in names"). A binding with the
    /// name of another package's function is made and says nothing here: `let df = 2 * n - 2`
    /// and `let scale = data.mad(x)` are everyday names, and the warning is given where it can
    /// matter, at the first call of that name while the binding is in force (W0101, in `call`;
    /// open decisions #277 and #290).
    fn check_binding_name(&mut self, name: &ast::Ident) {
        if RESERVED_CORE_NAMES.contains(&name.text.as_str()) {
            self.report(
                Diagnostic::error(
                    "Z0105",
                    format!("`{}` is a name of `core` and cannot be rebound", name.text),
                )
                .primary(name.span, "a reserved name")
                .help("type names and the names reserved for later values belong to `core` (sections 3.7 and 4.3). Choose another name"),
            );
            return;
        }
        let homes: Vec<&Registered> = self.registry.named(&name.text);
        if homes.is_empty() {
            return;
        }
        if homes.iter().any(|f| f.spec.package == "core") {
            self.report(
                Diagnostic::error(
                    "Z0105",
                    format!("`{}` is a name of `core` and cannot be rebound", name.text),
                )
                .primary(name.span, "a built-in name")
                .help("choose another name. The names of `core` are fixed"),
            );
        }
    }

    /// W0101 (section 3.6, "Built-in names"; open decisions #277 and #290): `name(...)` is
    /// written where a binding called `name` is in force and a package has a function of that
    /// name. A name in call position is a function (section 3.7, "Name lookup"), so the call
    /// is to the function and the binding is not read, which a reader may not expect. Said
    /// once for a binding, at the first such call. Inside a frame's method nothing is said:
    /// there a name before `(` is a function whatever the frame's variables are called, and
    /// `aggregate(k = n())` beside `let n = w.n_rows()` is how the language is written.
    fn call_beside_a_binding(&mut self, name: &str, callee_span: Span) {
        if self.frame_scope > 0 {
            return;
        }
        let Some(id) = self.lookup(name) else {
            return;
        };
        if self.hidden_told.contains(&id) || matches!(self.bindings[id].ty, Ty::Fn(..)) {
            return;
        }
        let Some(package) = self
            .registry
            .named(name)
            .first()
            .map(|home| home.spec.package)
            .filter(|package| *package != "core")
        else {
            return;
        };
        self.hidden_told.push(id);
        let bound = self.bindings[id].span;
        self.report(
            Diagnostic::warning(
                "W0101",
                format!("`{name}` is called here as the function `{package}::{name}`, and `{name}` is also a binding"),
            )
            .primary(callee_span, "the function, not the binding")
            .secondary(bound, "the binding")
            .help("a name before `(` is always a function. A different name for the binding avoids the confusion"),
        );
    }

    /// Z0206: `Nothing` cannot be bound or passed.
    fn no_nothing(&mut self, expr: Expr, what: &str) -> Expr {
        if expr.ty == Ty::Nothing {
            let help = if matches!(
                expr.kind,
                ExprKind::If {
                    otherwise: None,
                    ..
                }
            ) {
                "an `if` without `else` is a statement and gives nothing. Add an `else` branch to use it as a value (section 3.7)"
            } else if matches!(expr.kind, ExprKind::If { .. }) {
                "an `if` is a value only when every branch ends in a value, the last `else` included. One of these gives nothing (section 3.1, \"Value of a block\")"
            } else {
                "`print` and the other statements that print or warn return nothing. Use the value they were given"
            };
            self.report(
                Diagnostic::error(
                    "Z0206",
                    format!("this gives no value, so it cannot be {what}"),
                )
                .primary(expr.span, "its type is Nothing")
                .help(help),
            );
            return Expr {
                ty: Ty::Unknown,
                ..expr
            };
        }
        expr
    }

    // ----- expressions -----

    /// Lower an expression where `expected` is the type of the parameter it is given to, if any.
    /// A range comes out as the `List<Int>` of its items (section 3.7, "Conversions"; open
    /// decision #346): the few places where a range stands as a range ask for it with
    /// [`Checker::expr_keeping`].
    fn expr(&mut self, expr: &ast::Expr, expected: Option<&Ty>) -> Expr {
        listed(self.expr_keeping(expr, expected))
    }

    /// [`Checker::expr`] for a place that keeps a range as its two ends: the value of a `let`,
    /// of a block and of the branches of an `if` or a `case`, what a function declared
    /// `-> Range` gives, an argument for a parameter declared `Range`, what `for` runs over,
    /// what `[ ]` indexes, and what `len`, `type_of` and `is` look at.
    fn expr_keeping(&mut self, expr: &ast::Expr, expected: Option<&Ty>) -> Expr {
        let span = expr.span;
        match &expr.kind {
            ast::ExprKind::Int(v) => Expr {
                ty: Ty::Int,
                span,
                kind: ExprKind::Int(*v),
            },
            ast::ExprKind::Float(v) => Expr {
                ty: Ty::Float,
                span,
                kind: ExprKind::Float(*v),
            },
            ast::ExprKind::Str(s) => {
                if let Some(Ty::Words(words)) = expected {
                    let words = words.clone();
                    self.report(
                        Diagnostic::error(
                            "Z0403",
                            format!("expected one of {}, found text", words.join(", ")),
                        )
                        .primary(span, "a word, not a string")
                        .help(format!("write the word without quotes: `{}`", s)),
                    );
                    return Expr::error(span);
                }
                Expr {
                    ty: Ty::Str,
                    span,
                    kind: ExprKind::Str(s.clone()),
                }
            }
            ast::ExprKind::Bool(b) => Expr {
                ty: Ty::Bool,
                span,
                kind: ExprKind::Bool(*b),
            },
            // A bare NA takes the type of its place; where that place takes several types (a
            // union), it stays NA, which every type accepts.
            ast::ExprKind::Na => Expr {
                ty: expected
                    .filter(|t| **t != Ty::Any && !matches!(t, Ty::Union(_)))
                    .cloned()
                    .unwrap_or(Ty::Na),
                span,
                kind: ExprKind::Na,
            },
            ast::ExprKind::Inf => Expr {
                ty: Ty::Float,
                span,
                kind: ExprKind::Float(f64::INFINITY),
            },
            ast::ExprKind::Unary {
                op: ast::UnaryOp::Neg,
                operand,
            } => match &operand.kind {
                ast::ExprKind::Int(v) => Expr {
                    ty: Ty::Int,
                    span,
                    kind: ExprKind::Int(-v),
                },
                ast::ExprKind::Float(v) => Expr {
                    ty: Ty::Float,
                    span,
                    kind: ExprKind::Float(-v),
                },
                ast::ExprKind::Inf => Expr {
                    ty: Ty::Float,
                    span,
                    kind: ExprKind::Float(f64::NEG_INFINITY),
                },
                _ => self.unary(ast::UnaryOp::Neg, operand, span),
            },
            ast::ExprKind::Unary { op, operand } => self.unary(*op, operand, span),
            ast::ExprKind::Binary { op, lhs, rhs } => self.binary(*op, lhs, rhs, span, expected),
            ast::ExprKind::Paren(inner) => self.expr_keeping(inner, expected),
            ast::ExprKind::Name(path) => self.name(path, span, expected),
            ast::ExprKind::Call { callee, args } => self.call(callee, None, args, span, expected),
            ast::ExprKind::Method {
                receiver,
                name,
                args,
            } => {
                // A name R writes with a dot, `t.test(x)`, reads here as a method of a
                // binding `t`. Where no such binding is and the whole is what R calls one
                // function of Zeff, it is answered as any foreign name is (open decision
                // #213), and not with "nothing is called `t`".
                if let (Some(first), [method]) = (plain_name(receiver), name.segments.as_slice())
                    && self.lookup(&first).is_none()
                {
                    let dotted = format!("{first}.{}", method.text);
                    if let Some((from, function)) = self.foreign_name(&dotted) {
                        self.report(
                            Diagnostic::error("Z0103", format!("no function is called `{dotted}`"))
                                .primary(
                                    Span::new(receiver.span.start, method.span.end),
                                    "not a function of Zeff",
                                )
                                .help(format!(
                                    "{from}'s `{dotted}` is `{function}` in Zeff. `zeff help {function}` shows how it is called"
                                )),
                        );
                        return Expr::error(span);
                    }
                }
                self.call(name, Some(receiver), args, span, expected)
            }
            ast::ExprKind::List(items) => self.list(items, span, expected),
            ast::ExprKind::Record(fields) => self.record(fields, span),
            ast::ExprKind::Formula { op, lhs, rhs } => self.formula(*op, lhs.as_deref(), rhs, span),
            ast::ExprKind::Field { receiver, name } => self.field(receiver, name, span),
            ast::ExprKind::Index { receiver, index } => self.index(receiver, index, span),
            ast::ExprKind::Mapping(entries) => self.mapping(entries, span, expected),
            ast::ExprKind::ListFor(f) => {
                let (binding, iter, body, ty) = self.for_loop(f);
                if ty == Ty::Nothing {
                    self.report(
                        Diagnostic::error(
                            "Z0206",
                            "this gives no value, so it cannot be put in a list",
                        )
                        .primary(body.span, "the body ends without a value")
                        .help("`[for ...]` collects the value of its body's last expression in every pass. End the body with the value to collect, or drop the brackets"),
                    );
                }
                Expr {
                    ty: Ty::List(Box::new(ty)),
                    span,
                    kind: ExprKind::ListFor {
                        binding,
                        iter: Box::new(iter),
                        body,
                    },
                }
            }
            ast::ExprKind::If {
                cond,
                then,
                otherwise,
            } => self.if_expr(cond, then, otherwise.as_deref(), span, expected),
            ast::ExprKind::Case { arms } => self.case_expr(arms, span, expected),
            ast::ExprKind::FnLiteral { params, body } => {
                self.fn_literal(params, body, span, expected)
            }
            ast::ExprKind::Model(_) => {
                self.not_yet(
                    span,
                    "a `model { }` block",
                    "1.12",
                    "latent-variable models arrive with release 1.12",
                );
                Expr::error(span)
            }
            ast::ExprKind::Dag(lines) => self.dag(lines, span),
            ast::ExprKind::As { .. } => {
                self.not_yet(
                    span,
                    "a label",
                    "1.12",
                    "model blocks arrive with release 1.12",
                );
                Expr::error(span)
            }
            ast::ExprKind::Dot => {
                self.dot_alone(span);
                Expr::error(span)
            }
        }
    }

    // ----- blocks, `if` and `case` (sections 3.1, 3.7 and 5.1) -----

    /// A block: its statements in a scope of their own, and its value, the last statement when
    /// that is an expression (section 3.1, "Value of a block"; section 3.7, "Block scope"). An
    /// expression statement before the last is kept for its effects and its value discarded:
    /// only the script's own statements print. A range it gives is the list of its items.
    fn block(&mut self, block: &ast::Block, expected: Option<&Ty>) -> (Block, Ty) {
        listed_block(self.block_keeping(block, expected))
    }

    /// [`Checker::block`] where a range is kept as its two ends.
    fn block_keeping(&mut self, block: &ast::Block, expected: Option<&Ty>) -> (Block, Ty) {
        let depth = self.scope.len();
        let safe_depth = self.safe.len();
        let mut statements = Vec::new();
        let mut tail = None;
        let last = block.statements.len().saturating_sub(1);
        for (i, statement) in block.statements.iter().enumerate() {
            if i == last
                && let ast::StmtKind::Expr(e) = &statement.kind
            {
                tail = Some(Box::new(self.expr_keeping(e, expected)));
                break;
            }
            match self.statement(statement) {
                Some(Statement::Print { value, span }) => {
                    statements.push(Statement::Expr { value, span });
                }
                Some(other) => statements.push(other),
                None => {}
            }
        }
        self.scope.truncate(depth);
        self.safe.truncate(safe_depth);
        let ty = tail.as_ref().map_or(Ty::Nothing, |e| e.ty.clone());
        (
            Block {
                statements,
                tail,
                span: block.span,
            },
            ty,
        )
    }

    /// `x.is(Failed)` or `!x.is(Failed)` as a condition: the binding and whether negated
    /// (section 3.7, "Narrowing").
    fn failed_guard(condition: &Expr) -> Option<(BindingId, bool)> {
        let (inner, negated) = match &condition.kind {
            ExprKind::Unary {
                op: UnaryOp::Not,
                operand,
            } => (operand.as_ref(), true),
            _ => (condition, false),
        };
        let ExprKind::Call(call) = &inner.kind else {
            return None;
        };
        if call.package != "core" || call.name != "is" {
            return None;
        }
        match (call.args.first(), call.args.get(1)) {
            (
                Some(Some(Expr {
                    kind: ExprKind::Binding(id),
                    ..
                })),
                Some(Some(Expr {
                    kind: ExprKind::TypeName { name, .. },
                    ..
                })),
            ) if name == "Failed" => Some((*id, negated)),
            _ => None,
        }
    }

    /// Whether a block ends in `continue`, `break`, `return` or a call to `error`, so that what
    /// follows it runs only when the block did not (section 3.7, "Narrowing").
    fn block_leaves(block: &Block) -> bool {
        if let Some(tail) = &block.tail {
            return matches!(&tail.kind, ExprKind::Call(call) if call.package == "core" && call.name == "error");
        }
        matches!(
            block.statements.last(),
            Some(Statement::Break { .. } | Statement::Continue { .. } | Statement::Return { .. })
        )
    }

    // ----- functions (section 5.3) -----

    /// A type as a signature writes it (section 3.4, `type`): a named type with its arguments, a
    /// nullable `T?` (optional, `NA` when absent), a list of words, a record type; function types
    /// arrive with step 7.
    /// `Range` written as the type of an item, a field or a value (open decision #346): a
    /// range put into a list, a record or a mapping is the list of its items, so none of them
    /// holds a range and the type is refused (Z0101).
    fn no_range_inside(&mut self, inner: Ty, span: Span) -> Ty {
        if inner != Ty::Range {
            return inner;
        }
        self.report(
            Diagnostic::error(
                "Z0101",
                "`Range` is the type of a range by itself, not of an item, a field or a value",
            )
            .primary(span, "no list, record or mapping holds a range")
            .help("a range put into a list, a record or a mapping is the list of its items. Write `List<Int>` here, as in `List<List<Int>>`"),
        );
        Ty::Unknown
    }

    fn lower_type(&mut self, ty: &ast::Type) -> (Ty, bool) {
        match &ty.kind {
            ast::TypeKind::Nullable(inner) => (self.lower_type(inner).0, true),
            ast::TypeKind::Words(words) => {
                // In a built-in's file a list of type names is a parameter of several types,
                // `x: Bool | Int | Float | Str` (open decision #68); a project function declares
                // one type.
                if words
                    .iter()
                    .all(|w| w.text.starts_with(|c: char| c.is_ascii_uppercase()))
                {
                    let written = written_type(ty);
                    if !self.builtin_file {
                        self.report(
                            Diagnostic::error("Z0101", format!("no type is called `{written}`"))
                                .primary(ty.span, "several types")
                                .help("a parameter of several types belongs to a built-in's file (Engine and Project Specification, section 9.1). A project function declares one type, or takes a List"),
                        );
                        return (Ty::Unknown, false);
                    }
                    return match Ty::parse(&written) {
                        Some(union) => (union, false),
                        None => {
                            self.report(
                                Diagnostic::error("Z0101", format!("no type is called `{written}`"))
                                    .primary(ty.span, "not a type")
                                    .help("each name of a parameter of several types is a type of section 4: Bool, Int, Float, Str, Date, DateTime, List or Column"),
                            );
                            (Ty::Unknown, false)
                        }
                    };
                }
                (
                    Ty::Words(words.iter().map(|w| w.text.clone()).collect()),
                    false,
                )
            }
            ast::TypeKind::Record(fields) => (
                Ty::Record(
                    fields
                        .iter()
                        .map(|(n, t)| {
                            let field = self.lower_type(t).0;
                            (n.text.clone(), self.no_range_inside(field, t.span))
                        })
                        .collect(),
                ),
                false,
            ),
            ast::TypeKind::Fn { params, rest, ret } => {
                let params: Vec<Ty> = params.iter().map(|p| self.lower_type(p).0).collect();
                let ret = self.lower_type(ret).0;
                (Ty::Fn(params, *rest, Box::new(ret)), false)
            }
            ast::TypeKind::Named { path, args } => {
                let name = path.segments.last().map(|s| s.text.as_str()).unwrap_or("");
                // `Column<Category>` (section 4; open decision #345): `Category` is the type of
                // a column's values and of nothing else.
                let of_categories = |t: &ast::Type| {
                    matches!(&t.kind, ast::TypeKind::Named { path, args }
                        if args.is_empty()
                            && path.segments.len() == 1
                            && path.segments[0].text == "Category")
                };
                if name == "Column" && args.len() == 1 && of_categories(&args[0]) {
                    return (Ty::Column(Box::new(Ty::Category)), false);
                }
                if of_categories(ty) {
                    self.report(
                        Diagnostic::error(
                            "Z0101",
                            "`Category` is the type of a column's values, not of one value",
                        )
                        .primary(ty.span, "not a type by itself")
                        .help("write `Column<Category>` for a category column. One value of it is its label, a Str"),
                    );
                    return (Ty::Unknown, false);
                }
                // A failure is never the declared type of anything (open decision #348,
                // question 5): `attempt(e)` has the type of `e`.
                if name == "Failed" && args.is_empty() && !self.builtin_file {
                    self.report(
                        Diagnostic::error("Z0101", "`Failed` is not a type a signature names")
                            .primary(ty.span, "not a parameter's type or a result's")
                            .help("a failure travels inside a list, whose type is that of what was attempted, as `List<GlmFit>` (section 5.4). Test an item with `x.is(Failed)`"),
                    );
                    return (Ty::Unknown, false);
                }
                let lowered: Vec<Ty> = args
                    .iter()
                    .map(|a| {
                        let inner = self.lower_type(a).0;
                        self.no_range_inside(inner, a.span)
                    })
                    .collect();
                let named = match (name, lowered.len()) {
                    ("Column", 1) => Some(Ty::Column(Box::new(lowered[0].clone()))),
                    ("List", 1) => Some(Ty::List(Box::new(lowered[0].clone()))),
                    ("Mapping", 2) => Some(Ty::Mapping(
                        Box::new(lowered[0].clone()),
                        Box::new(lowered[1].clone()),
                    )),
                    (_, 0) => Ty::parse(name),
                    _ => None,
                };
                match named {
                    Some(named) => (named, false),
                    None => {
                        let mut d = Diagnostic::error(
                            "Z0101",
                            format!("no type is called `{}`", written_type(ty)),
                        )
                        .primary(ty.span, "not a type");
                        if LATER_TYPES.contains(&name) {
                            // A name `core` keeps for a type that a later release brings.
                            d = Diagnostic::error(
                                "Z0101",
                                format!("the type `{name}` comes in a later release"),
                            )
                            .primary(ty.span, "not a type yet")
                            .help("the name is kept for it, so that no script can take it. The types of today are those of section 4, among them Float, Str, Frame, Column<Float>, List<RegFit> and Record");
                        } else if let Some(near) = did_you_mean(name, TYPE_NAMES.iter().copied()) {
                            d = d.help(format!("did you mean `{near}`?"));
                        } else {
                            d = d.help("the types of section 4: Bool, Int, Float, Str, Frame, List<RegFit>, Range, Var, Formula, Record, the result types, and a column of Bool, Int, Float, Str, Date, DateTime or Category, as `Column<Float>`");
                        }
                        self.report(d);
                        (Ty::Unknown, false)
                    }
                }
            }
        }
    }

    /// The pre-pass over a definition: its name and signature, before any body is checked.
    fn declare(&mut self, f: &ast::FnDef) {
        let name = f.name.text.clone();
        if RESERVED_CORE_NAMES.contains(&name.as_str()) {
            self.report(
                Diagnostic::error(
                    "Z0105",
                    format!("`{name}` is a name of `core` and cannot be rebound"),
                )
                .primary(f.name.span, "a reserved name")
                .help("type names and the names reserved for later values belong to `core` (sections 3.7 and 4.3). Choose another name"),
            );
        }
        if let Some(earlier) = self
            .signatures
            .iter()
            .find(|s| s.name == name && s.module == self.current_module)
        {
            self.report(
                Diagnostic::error("Z0107", format!("`{name}` is defined twice in this file"))
                    .primary(f.name.span, "the second definition")
                    .secondary(earlier.name_span, "the first")
                    .help(
                        "give each function its own name. A file's functions share one namespace",
                    ),
            );
        }
        let mut params: Vec<(String, Ty, bool, Span)> = Vec::new();
        for p in &f.params {
            let (ty, nullable) = self.lower_type(&p.ty);
            // A form of a built-in: the one type chosen for a parameter declared with several,
            // and a column where this form reads a scalar parameter as one.
            let ty = match &self.form_under {
                Some(form) if form.name == name => {
                    let i = params.len();
                    let ty = form.chosen.get(i).cloned().flatten().unwrap_or(ty);
                    if form.columns.get(i).copied().unwrap_or(false) {
                        Ty::Column(Box::new(ty))
                    } else {
                        ty
                    }
                }
                _ => ty,
            };
            if params.iter().any(|(n, _, _, _)| *n == p.name.text) {
                self.report(
                    Diagnostic::error(
                        "Z0405",
                        format!("`{}` is declared twice in `{name}`", p.name.text),
                    )
                    .primary(p.name.span, "the second time")
                    .help("give each parameter its own name"),
                );
            }
            // The enclosing frame of a built-in is always supplied, so it is never optional.
            let optional =
                nullable || (p.default.is_some() && !(self.builtin_file && enclosing_param(p)));
            params.push((p.name.text.clone(), ty, optional, p.name.span));
        }
        // In a built-in's file the result may be typed `Join`, the one type of every argument,
        // or `Same`, the first argument's (section 3.7, "Joining types"; open decision #68),
        // resolved under each form from the parameters' types.
        let returns = match (self.builtin_file, joined_return(&f.ret)) {
            (true, Some(rule)) => match &self.form_under {
                Some(form) if form.name == name => {
                    let rows: Vec<Ty> = params
                        .iter()
                        .map(|(_, t, _, _)| match t {
                            Ty::Column(inner) => (**inner).clone(),
                            other => other.clone(),
                        })
                        .collect();
                    if rule == "Same" {
                        rows.first().cloned().unwrap_or(Ty::Unknown)
                    } else {
                        join_all(&rows).unwrap_or(Ty::Unknown)
                    }
                }
                _ => Ty::Unknown,
            },
            _ => self.lower_type(&f.ret).0,
        };
        // A form of a lifted built-in with a column among its arguments gives a column (section
        // 3.7, "Columns and scalars").
        let returns = match &self.form_under {
            Some(form)
                if form.name == name
                    && form.columns.iter().any(|m| *m)
                    && scalar_type(&returns) =>
            {
                Ty::Column(Box::new(returns))
            }
            _ => returns,
        };
        let public = !name.starts_with('_');
        self.signatures.push(Signature {
            name,
            name_span: f.name.span,
            params,
            returns,
            module: self.current_module.clone(),
            public,
            file: self.file.clone(),
        });
        self.functions.push(None);
        self.calls.push(Vec::new());
    }

    /// A function's body, checked in a scope of its own that holds its parameters and nothing
    /// of the script (section 5.3, "Scope"); its defaults, each in the scope of the parameters
    /// before it; its result against the declared type; its `///` page.
    fn function_body(&mut self, f: &ast::FnDef, index: FnId) {
        let saved_scope = std::mem::take(&mut self.scope);
        let saved_loops = std::mem::take(&mut self.loops);
        let saved_safe = std::mem::take(&mut self.safe);
        let saved = (self.frame_scope, self.formula_depth, self.term_depth);
        self.frame_scope = 0;
        self.formula_depth = 0;
        self.term_depth = 0;
        self.current_function = Some(index);
        let sig = self.signatures[index].clone();
        // What the checker has found before this definition: a definition that was not read
        // whole keeps nothing found in it (open decision #343).
        let found_before = self.found.len();
        self.returned_literals.clear();
        literals_given_back(&f.body, &mut self.returned_literals);
        self.optional_variables.clear();
        let mut params = Vec::with_capacity(f.params.len());
        for (i, (p, (pname, ty, optional, pspan))) in f.params.iter().zip(&sig.params).enumerate() {
            // Under a form of a lifted built-in that reads this parameter as a column, its default
            // is still one row's value, which stands for every row (section 3.7).
            let default_ty: Ty = match (&self.form_under, ty) {
                (Some(form), Ty::Column(inner))
                    if form.name == sig.name && form.columns.get(i) == Some(&true) =>
                {
                    (**inner).clone()
                }
                _ => ty.clone(),
            };
            let ty = &default_ty;
            // `= enclosing` marks the enclosing frame of a built-in (open decision #69), which
            // the interpreter supplies: there is no default to evaluate. In a project it names
            // nothing, unless a binding of that name is in scope.
            let marker = enclosing_param(p) && self.lookup("enclosing").is_none();
            if marker && !self.builtin_file {
                let d = p
                    .default
                    .as_ref()
                    .expect("a marked parameter has a default");
                self.report(
                    Diagnostic::error("Z0101", "nothing is called `enclosing` here")
                        .primary(d.span, "not a binding")
                        .help("the enclosing frame belongs to a built-in's file (Engine and Project Specification, section 9.1). A project function takes the frame as an argument, `data: Frame`, and is called as a method on it"),
                );
            }
            let default = p.default.as_ref().filter(|_| !marker).map(|d| {
                let lowered = self.argument(d, ty, false, false);
                let lowered = self.no_nothing(lowered, "a default");
                if !ty.accepts(&lowered.ty) {
                    self.report(
                        Diagnostic::error(
                            "Z0401",
                            format!(
                                "the default of `{pname}` must be {}, but this is {}",
                                ty.with_article(),
                                lowered.ty.with_article()
                            ),
                        )
                        .primary(lowered.span, lowered.ty.with_article())
                        .help("a default has the parameter's type. A `Var` default names a column of the frame passed"),
                    );
                }
                lowered
            });
            let ty = &sig.params[i].1;
            let binding = self.bind(&p.name, ty.as_held(), BindingKind::Parameter);
            if *optional && p.default.is_none() && matches!(ty, Ty::Var | Ty::Vars) {
                self.optional_variables.push(binding);
            }
            params.push(Param {
                binding,
                name: pname.clone(),
                ty: ty.clone(),
                default,
                optional: *optional,
                span: *pspan,
            });
        }
        // A body gives a range as a range only where the function is declared to.
        let (body, body_ty) = if sig.returns == Ty::Range {
            self.block_keeping(&f.body, Some(&sig.returns))
        } else {
            self.block(&f.body, Some(&sig.returns))
        };
        let name = &sig.name;
        if !f.read_whole {
            // An error of reading lies inside the definition: the body stops where the reading
            // did, so its type and everything else found in it would speak of a body the user
            // did not write (open decision #343). The error of reading is reported by itself.
            self.found.truncate(found_before);
        } else if sig.returns != Ty::Nothing && sig.returns != Ty::Unknown {
            if body_ty == Ty::Nothing {
                if !matches!(
                    body.statements.last(),
                    Some(Statement::Return { value: Some(_), .. })
                ) {
                    self.report(
                        Diagnostic::error(
                            "Z0225",
                            format!(
                                "`{name}` is declared to return {}, but its body ends without a value",
                                sig.returns.with_article()
                            ),
                        )
                        .primary(f.ret.span, "the declared type")
                        .help("end the body with the expression that is the result, or `return` it. A body ending in a `let`, a `for` or an `if` without `else` gives nothing"),
                    );
                }
            } else if !sig.returns.accepts(&body_ty) {
                self.report(
                    Diagnostic::error(
                        "Z0225",
                        format!(
                            "`{name}` is declared to return {}, but its body gives {}",
                            sig.returns.with_article(),
                            body_ty.with_article()
                        ),
                    )
                    .primary(body.tail.as_ref().map_or(f.body.span, |t| t.span), body_ty.with_article())
                    .secondary(f.ret.span, "the declared type")
                    .help("the body's last expression gives the declared type. Int is accepted for Float"),
                );
            }
        }
        self.check_doc(f, &sig);
        let doc: Vec<String> = f.doc.iter().map(|d| d.text.clone()).collect();
        let hash = self
            .text
            .and_then(|t| t.get(f.span.start..f.span.end))
            .map_or(0, fnv1a);
        self.functions[index] = Some(Function {
            name: sig.name.clone(),
            name_span: sig.name_span,
            module: sig.module.clone(),
            public: sig.public,
            file: sig.file.clone(),
            params,
            returns: sig.returns.clone(),
            body,
            span: f.span,
            doc,
            hash,
        });
        self.current_function = None;
        self.scope = saved_scope;
        self.loops = saved_loops;
        self.safe = saved_safe;
        (self.frame_scope, self.formula_depth, self.term_depth) = saved;
    }

    /// The `///` lines of a script function (section 5.3, "Help"): W0303 without a summary line;
    /// Z0320 for a `name: text` line whose name is no parameter of the function.
    fn check_doc(&mut self, f: &ast::FnDef, sig: &Signature) {
        if sig.module.is_some() {
            self.check_module_page(f, sig);
        } else if f.doc.is_empty() {
            self.report(
                Diagnostic::warning(
                    "W0303",
                    format!("`{}` has no summary line", sig.name),
                )
                .primary(f.name.span, "a function without `///` text")
                .help("write one line above it, such as `/// What the function gives.`, which is its help, its hover text and the title of its dialog"),
            );
            return;
        }
        // From the first `> statement` line on, the lines are the examples' printed output, which
        // may hold a colon (a warning's text) without naming a parameter.
        let examples_from = f
            .doc
            .iter()
            .position(|d| d.text.trim_start().starts_with('>'))
            .unwrap_or(f.doc.len());
        for line in &f.doc[..examples_from] {
            let Some((key, _)) = line.text.split_once(':') else {
                continue;
            };
            let key = key.trim();
            let is_name = !key.is_empty()
                && key
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
                && !key.starts_with(|c: char| c.is_ascii_digit());
            if !is_name || DOC_KEYS.contains(&key) || sig.params.iter().any(|(n, _, _, _)| n == key)
            {
                continue;
            }
            let mut d = Diagnostic::error(
                "Z0320",
                format!(
                    "the help of `{}` describes `{key}`, which is not one of its parameters",
                    sig.name
                ),
            )
            .primary(line.span, "no such parameter");
            let names: Vec<&str> = sig.params.iter().map(|(n, _, _, _)| n.as_str()).collect();
            d = match did_you_mean(key, names.iter().copied()) {
                Some(near) => d.help(format!("did you mean `{near}:`?")),
                None => d.help("a `name: text` line documents a parameter. Prose that needs a colon can start with a capital or a backtick"),
            };
            self.report(d);
        }
    }

    /// A module function needs the complete page of section 9.1 of the Engine and Project
    /// Specification (Z0319): the summary line, every parameter, `returns:` and one example that
    /// parses. A private helper, whose name begins with `_`, needs the summary line alone, as a
    /// function of a script does (open decision #269): only its own module calls it.
    fn check_module_page(&mut self, f: &ast::FnDef, sig: &Signature) {
        let mut missing: Vec<String> = Vec::new();
        let is_key_line = |text: &str| {
            text.starts_with('>')
                || text.split_once(':').is_some_and(|(key, _)| {
                    let key = key.trim();
                    !key.is_empty()
                        && key.chars().all(|c| {
                            c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == ' '
                        })
                        && !key.starts_with(|c: char| c.is_ascii_digit())
                })
        };
        let summary = f
            .doc
            .first()
            .filter(|d| !d.text.trim().is_empty() && !is_key_line(&d.text));
        if summary.is_none() {
            missing.push("a summary line, first".to_string());
        }
        if !sig.public {
            if summary.is_none() {
                self.report(
                    Diagnostic::error(
                        "Z0319",
                        format!(
                            "the private function `{}` in {} has no summary line",
                            sig.name, sig.file
                        ),
                    )
                    .primary(f.name.span, "a module function without its summary line")
                    .help("write one line above it, such as `/// What the function gives.`. A function whose name begins with `_` needs no more, since only its own module calls it"),
                );
            }
            return;
        }
        for (pname, _, _, _) in &sig.params {
            let documented = f.doc.iter().any(|d| {
                d.text
                    .split_once(':')
                    .is_some_and(|(key, _)| key.trim() == pname)
            });
            if !documented {
                missing.push(format!("`{pname}:` and its meaning"));
            }
        }
        if !f
            .doc
            .iter()
            .any(|d| d.text.trim_start().starts_with("returns:"))
        {
            missing.push("`returns:` and what the value holds".to_string());
        }
        let example: Vec<&str> = f
            .doc
            .iter()
            .filter_map(|d| d.text.strip_prefix('>'))
            .map(|rest| rest.strip_prefix(' ').unwrap_or(rest))
            .collect();
        if example.is_empty() {
            missing.push("one example, a line `> statement` with its output under it".to_string());
        } else {
            let parsed = zeff_syntax::parse(&self.file, &example.join("\n"));
            if let Some(problem) = parsed.diagnostics.iter().next() {
                missing.push(format!(
                    "an example that parses (this one does not, {})",
                    problem.message
                ));
            }
        }
        if missing.is_empty() {
            return;
        }
        self.report(
            Diagnostic::error(
                "Z0319",
                format!(
                    "the page of `{}` in {} is incomplete. It lacks {}",
                    sig.name,
                    sig.file,
                    missing.join(", ")
                ),
            )
            .primary(f.name.span, "a module function without its complete page")
            .help("a function in `functions/` carries its page in `///` lines: the summary, a description, `name: text` for each parameter, `returns:`, and `> statement` examples with their output (section 9.1 of the Engine and Project Specification)"),
        );
    }

    /// A module's name is its file's stem: a name of the language, and not a package's (Z0323).
    fn check_module_name(&mut self, module: &ModuleSource) {
        let name = module.name.as_str();
        let valid = !name.is_empty()
            && name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !valid {
            self.report(
                Diagnostic::error(
                    "Z0323",
                    format!("`{}` is not a name a module can have", module.file),
                )
                .primary(Span::new(0, 0), "the file's name")
                .help("name the file in snake_case, as `clean_wages.zeff`, since `use functions::clean_wages` names it (section 3.6)"),
            );
            return;
        }
        let packages: Vec<&str> = self
            .registry
            .functions()
            .iter()
            .map(|f| f.spec.package)
            .collect();
        if packages.contains(&name) || NAMESPACES.contains(&name) || name == "functions" {
            self.report(
                Diagnostic::error(
                    "Z0323",
                    format!("a module may not be named `{name}`, the name of a package"),
                )
                .primary(Span::new(0, 0), "the file's name")
                .help(format!(
                    "rename the file. `{name}::f` names the package's function"
                )),
            );
        }
    }

    /// A `use` line (section 5.3, "Modules"): `use functions::clean` brings every public function
    /// of `functions/clean.zeff` into the script and `use functions::clean::name` one of them;
    /// inside a module, which sees every other module without it, the line is only checked.
    fn use_decl(&mut self, u: &ast::UseDecl, into_script: bool) {
        let segments: Vec<String> = u.path.segments.iter().map(|s| s.text.clone()).collect();
        let names: Vec<&str> = segments.iter().map(String::as_str).collect();
        match names.as_slice() {
            ["functions"] => self.report(
                Diagnostic::error("Z0103", "`use functions` names no module")
                    .primary(u.span, "which module?")
                    .help("write `use functions::clean` for every public function of `functions/clean.zeff`, or `use functions::clean::share_missing` for one"),
            ),
            ["functions", module] | ["functions", module, _] => {
                if !self.modules.iter().any(|m| m == module) {
                    let mut d = Diagnostic::error(
                        "Z0103",
                        format!("no module is called `{module}`: there is no `functions/{module}.zeff`"),
                    )
                    .primary(u.span, "not a module of the project");
                    d = match did_you_mean(module, self.modules.iter().map(String::as_str)) {
                        Some(near) => d.help(format!("did you mean `functions::{near}`?")),
                        None if self.modules.is_empty() => d.help("the project has no `functions/` folder yet. A module is one file in it"),
                        None => d.help(format!("the modules are: {}", self.modules.join(", "))),
                    };
                    self.report(d);
                    return;
                }
                let chosen: Vec<(String, FnId)> = match names.as_slice() {
                    [_, _, function] => {
                        let found = self.signatures.iter().position(|s| {
                            s.module.as_deref() == Some(module) && s.name == *function && s.public
                        });
                        match found {
                            Some(id) => vec![((*function).to_string(), id)],
                            None => {
                                let public: Vec<&str> = self
                                    .signatures
                                    .iter()
                                    .filter(|s| s.module.as_deref() == Some(module) && s.public)
                                    .map(|s| s.name.as_str())
                                    .collect();
                                let mut d = Diagnostic::error(
                                    "Z0103",
                                    format!("no public function `{function}` in `functions/{module}.zeff`"),
                                )
                                .primary(u.span, "not a function of the module");
                                d = match did_you_mean(function, public.iter().copied()) {
                                    Some(near) => d.help(format!("did you mean `{near}`?")),
                                    None if public.is_empty() => d.help("the module defines no public function. A name starting with `_` is private to its file"),
                                    None => d.help(format!("the module's public functions are: {}", public.join(", "))),
                                };
                                self.report(d);
                                return;
                            }
                        }
                    }
                    _ => self
                        .signatures
                        .iter()
                        .enumerate()
                        .filter(|(_, s)| s.module.as_deref() == Some(module) && s.public)
                        .map(|(id, s)| (s.name.clone(), id))
                        .collect(),
                };
                if into_script {
                    for (name, id) in chosen {
                        self.import(name, id, module, u.span);
                    }
                }
            }
            [package, ..] => self.not_yet(
                u.span,
                &format!("`use {package}`"),
                "2.0",
                &format!("third-party packages arrive with Zeff 2.0. The project's own modules are brought in as `use functions::{package}`"),
            ),
            [] => {}
        }
    }

    /// One name brought into the script by `use`: a second module defining it, or a function of
    /// the script, is Z0107 until the name is written in full.
    fn import(&mut self, name: String, id: FnId, module: &str, span: Span) {
        if let Some(own) = self
            .signatures
            .iter()
            .find(|s| s.name == name && s.module.is_none())
        {
            self.report(
                Diagnostic::error(
                    "Z0107",
                    format!("`{name}` is a function of this script and of `functions/{module}.zeff`"),
                )
                .primary(span, format!("brings in `{name}` again"))
                .secondary(own.name_span, "the script's")
                .help(format!("write the one meant in full: `functions::{name}(...)` for the script's, `{module}::{name}(...)` for the module's")),
            );
            return;
        }
        if let Some((_, earlier)) = self.imported.iter().find(|(n, _)| *n == name) {
            if *earlier == id {
                return;
            }
            let first = self.signatures[*earlier].module.clone().unwrap_or_default();
            self.report(
                Diagnostic::error(
                    "Z0107",
                    format!("`{name}` is defined in both `functions/{first}.zeff` and `functions/{module}.zeff`"),
                )
                .primary(span, format!("brings in `{name}` again"))
                .help(format!("write the one meant in full: `{first}::{name}(...)` or `{module}::{name}(...)`")),
            );
            return;
        }
        self.imported.push((name, id));
    }

    /// The project functions a bare name may mean where it is written: in a module, the module's
    /// own and every other module's public functions; in the script, its own and those `use`
    /// brought in (section 5.3, "Modules").
    fn visible_functions(&self, name: &str) -> Vec<FnId> {
        match &self.current_module {
            Some(module) => self
                .signatures
                .iter()
                .enumerate()
                .filter(|(_, s)| {
                    s.name == name
                        && s.module.is_some()
                        && (s.module.as_deref() == Some(module.as_str()) || s.public)
                })
                .map(|(id, _)| id)
                .collect(),
            None => {
                let mut ids: Vec<FnId> = self
                    .signatures
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| s.name == name && s.module.is_none())
                    .map(|(id, _)| id)
                    .collect();
                ids.extend(
                    self.imported
                        .iter()
                        .filter(|(n, _)| n == name)
                        .map(|(_, id)| *id),
                );
                ids
            }
        }
    }

    /// The one function of this engine that R or Stata calls `name` (open decision #213), with
    /// where the name is from: read from the catalogue's column of equivalents, and given
    /// only where the name stands for exactly one function that this release has, so that
    /// the answer names something that can be called. `R` where both use the name.
    fn foreign_name(&self, name: &str) -> Option<(&'static str, String)> {
        // A function of the project under this name, in a module not brought in, is what
        // the writer most likely means: that answer stands.
        if self.signatures.iter().any(|s| s.name == name) {
            return None;
        }
        zeff_registry::foreign_answer(self.registry, name)
    }

    /// The help of Z0103 for a bare name that is no function: the nearest name among the
    /// project's functions a bare name may mean here, the built-in ones and, in a script, the
    /// public functions of the modules it has not brought in; a public function of such a module
    /// under this very name is answered with the `use` line that brings it in.
    fn near_function(&self, name: &str) -> Option<String> {
        // A name a release took out: the call that takes its place, before any near name.
        if let Some(rewrite) = zeff_registry::replaced(name)
            && !self.signatures.iter().any(|s| s.name == name)
        {
            return Some(rewrite.to_string());
        }
        let here = |s: &Signature| match &self.current_module {
            Some(module) => {
                s.module.is_some() && (s.module.as_deref() == Some(module.as_str()) || s.public)
            }
            None => s.module.is_none(),
        };
        // A module's function the script has not brought in, by the name written.
        let elsewhere = |n: &str| {
            self.signatures.iter().enumerate().find(|(id, s)| {
                s.name == n
                    && s.public
                    && s.module.is_some()
                    && !here(s)
                    && !self.imported.iter().any(|(_, i)| i == id)
            })
        };
        if let Some((_, s)) = elsewhere(name) {
            let module = s.module.as_deref().unwrap_or_default();
            return Some(format!(
                "`use functions::{module}` brings it in, or write `{module}::{name}(...)`"
            ));
        }
        // A private function of another file, by the name written.
        if let Some(s) = self.signatures.iter().find(|s| {
            s.name == name && !s.public && s.module.is_some() && s.module != self.current_module
        }) {
            let module = s.module.as_deref().unwrap_or_default();
            return Some(format!(
                "`{name}` is private to `functions/{module}.zeff`: a name starting with `_` is seen in its own file only"
            ));
        }
        // A function the catalogue has for a later release, by the name written: when it
        // arrives, before any near name (`did` is not a misspelt `div`).
        if let Some(later) = arrives_later(name) {
            return Some(later);
        }
        let mut names: Vec<&str> = self
            .signatures
            .iter()
            .filter(|s| here(s))
            .map(|s| s.name.as_str())
            .collect();
        names.extend(self.imported.iter().map(|(n, _)| n.as_str()));
        names.extend(self.registry.functions().iter().map(|f| f.spec.name));
        let known = names.len();
        if self.current_module.is_none() {
            names.extend(
                self.signatures
                    .iter()
                    .filter(|s| s.public && s.module.is_some())
                    .map(|s| s.name.as_str()),
            );
        }
        let near = did_you_mean(name, names.iter().copied())?;
        let at = names.iter().position(|n| *n == near)?;
        if at < known {
            return Some(format!("did you mean `{near}`?"));
        }
        let (_, s) = elsewhere(near)?;
        let module = s.module.as_deref().unwrap_or_default();
        Some(format!(
            "did you mean `{module}::{near}`? `use functions::{module}` brings it in by its short name"
        ))
    }

    /// Z0108: a function may not call itself directly or through other functions (section 3.7,
    /// "Recursion"); each cycle is reported once, at the first function of it, with the chain.
    fn check_recursion(&mut self) {
        let n = self.signatures.len();
        let mut reported: Vec<bool> = vec![false; n];
        for start in 0..n {
            // A depth-first walk from `start` looking for a path back to it.
            let mut stack: Vec<(FnId, Vec<FnId>)> = vec![(start, vec![start])];
            let mut seen = vec![false; n];
            let mut cycle: Option<Vec<FnId>> = None;
            while let Some((at, path)) = stack.pop() {
                for (next, _) in &self.calls[at] {
                    if *next == start {
                        cycle = Some(path.clone());
                        break;
                    }
                    if !seen[*next] {
                        seen[*next] = true;
                        let mut longer = path.clone();
                        longer.push(*next);
                        stack.push((*next, longer));
                    }
                }
                if cycle.is_some() {
                    break;
                }
            }
            let Some(path) = cycle else { continue };
            if path.iter().any(|f| reported[*f]) {
                continue;
            }
            for f in &path {
                reported[*f] = true;
            }
            let names: Vec<String> = path
                .iter()
                .map(|f| format!("`{}`", self.signatures[*f].name))
                .collect();
            let chain = if names.len() == 1 {
                format!("{} calls itself", names[0])
            } else {
                format!(
                    "{} calls {}, which calls {}",
                    names[0],
                    names[1..].join(", which calls "),
                    names[0]
                )
            };
            let span = self.signatures[start].name_span;
            self.report(
                Diagnostic::error("Z0108", format!("a function may not call itself: {chain}"))
                    .primary(span, "the cycle starts here")
                    .help("iteration is `for` and `iterate` (section 5.5), so that every script finishes"),
            );
        }
    }

    /// A call of a function the script defines (section 5.3, "Matching"): positional arguments
    /// in order, then named ones, with the spreads of section 3.7; a column given to a scalar
    /// parameter is Z0218, since a project function is not lifted.
    fn call_user(
        &mut self,
        index: FnId,
        receiver: Option<Expr>,
        args: &[ast::Arg],
        callee_span: Span,
        span: Span,
    ) -> Expr {
        let sig = self.signatures[index].clone();
        let fname = sig.name.clone();
        if let Some(current) = self.current_function {
            self.calls[current].push((index, callee_span));
        }
        let usage = format!(
            "{fname}({})",
            sig.params
                .iter()
                .map(|(n, ty, optional, _)| if *optional {
                    format!("{n}: {ty} = …")
                } else {
                    format!("{n}: {ty}")
                })
                .collect::<Vec<_>>()
                .join(", ")
        );
        let mut slots: Vec<Option<Expr>> = vec![None; sig.params.len()];
        let mut from_spread: Vec<Option<usize>> = vec![None; sig.params.len()];
        let mut spreads: Vec<Spread> = Vec::new();
        let mut order: Vec<Slot> = Vec::new();
        let mut next_positional = 0usize;
        if let Some(r) = receiver {
            if sig.params.is_empty() {
                self.report(
                    Diagnostic::error(
                        "Z0407",
                        format!("`{fname}` takes no argument, but it was called on a value"),
                    )
                    .primary(r.span, "one too many")
                    .help(format!("usage: `{usage}`")),
                );
                return Expr::error(span);
            }
            slots[0] = Some(r);
            order.push(Slot::Param(0));
            next_positional = 1;
        }
        let mut named_seen = false;
        for arg in args {
            match arg {
                ast::Arg::Positional(e) => {
                    if named_seen {
                        self.report(
                            Diagnostic::error("Z0408", "a positional argument after a named one")
                                .primary(e.span, "once one argument is named, the rest must be")
                                .help("write it as `name: value`, or move it before the named arguments"),
                        );
                        continue;
                    }
                    if next_positional < sig.params.len() {
                        let ty = sig.params[next_positional].1.clone();
                        slots[next_positional] = Some(self.argument(e, &ty, false, false));
                        order.push(Slot::Param(next_positional));
                        next_positional += 1;
                    } else {
                        self.report(
                            Diagnostic::error(
                                "Z0407",
                                format!(
                                    "`{fname}` takes {} {}, but more were given",
                                    sig.params.len(),
                                    if sig.params.len() == 1 {
                                        "argument"
                                    } else {
                                        "arguments"
                                    }
                                ),
                            )
                            .primary(e.span, "one too many")
                            .help(format!("usage: `{usage}`")),
                        );
                    }
                }
                ast::Arg::Named {
                    name: arg_name,
                    value,
                } => {
                    named_seen = true;
                    let Some(position) = sig
                        .params
                        .iter()
                        .position(|(n, _, _, _)| *n == arg_name.text)
                    else {
                        let mut d = Diagnostic::error(
                            "Z0404",
                            format!("`{fname}` has no argument called `{}`", arg_name.text),
                        )
                        .primary(arg_name.span, "unknown argument");
                        let names: Vec<&str> =
                            sig.params.iter().map(|(n, _, _, _)| n.as_str()).collect();
                        d = match did_you_mean(&arg_name.text, names.iter().copied()) {
                            Some(near) => d.help(format!("did you mean `{near}:`?")),
                            None => d.help(format!("usage: `{usage}`")),
                        };
                        self.report(d);
                        continue;
                    };
                    if slots[position].is_some() && from_spread[position].is_none() {
                        self.report(
                            Diagnostic::error(
                                "Z0405",
                                format!("`{}` is given twice", arg_name.text),
                            )
                            .primary(arg_name.span, "the second time")
                            .help("remove one of them"),
                        );
                        continue;
                    }
                    if let Some(s) = from_spread[position].take() {
                        spreads[s].targets.retain(|(_, idx)| *idx != position);
                    }
                    let ty = sig.params[position].1.clone();
                    slots[position] = Some(self.argument(value, &ty, false, false));
                    order.push(Slot::Param(position));
                }
                ast::Arg::Define { name: def_name, .. } => {
                    self.report(
                        Diagnostic::error(
                            "Z0404",
                            format!(
                                "`{fname}` takes no definitions. `{} = ...` defines a column",
                                def_name.text
                            ),
                        )
                        .primary(def_name.span, "`=` defines, `:` sets an option")
                        .help(format!("write `{}: ...`. Usage: `{usage}`", def_name.text)),
                    );
                }
                ast::Arg::Spread(e) => {
                    named_seen = true;
                    let spread = self.expr(e, None);
                    let spread = self.no_nothing(spread, "spread");
                    let Ty::Record(fields) = spread.ty.clone() else {
                        if spread.ty != Ty::Unknown {
                            self.spread_not_a_record(&spread);
                        }
                        continue;
                    };
                    let sindex = spreads.len();
                    let mut targets = Vec::new();
                    for (field, field_ty) in &fields {
                        let Some(position) = sig.params.iter().position(|(n, _, _, _)| n == field)
                        else {
                            self.report(
                                Diagnostic::error("Z0404", format!("`{fname}` has no argument called `{field}`, which the spread supplies"))
                                    .primary(spread.span, format!("supplies `{field}`"))
                                    .help(format!("usage: `{usage}`")),
                            );
                            continue;
                        };
                        match (&slots[position], from_spread[position]) {
                            (Some(_), None) => continue,
                            (Some(_), Some(_)) => {
                                self.report(
                                    Diagnostic::error("Z0405", format!("`{field}` is given twice, by two spreads"))
                                        .primary(spread.span, format!("supplies `{field}` again"))
                                        .help(format!("write `{field}:` out to say which value is meant, or spread one record only")),
                                );
                                continue;
                            }
                            (None, _) => {}
                        }
                        let ty = &sig.params[position].1;
                        // A list of variables where one is taken is accepted here and counted
                        // at the call: exactly one is that variable (open decision #87).
                        if !ty.accepts(field_ty) && !(*ty == Ty::Var && *field_ty == Ty::Vars) {
                            self.report(
                                Diagnostic::error("Z0401", format!("`{field}` of `{fname}` must be {}, but the spread gives {}", ty.with_article(), field_ty.with_article()))
                                    .primary(spread.span, format!("`{field}` is {}", field_ty.with_article()))
                                    .help(format!("usage: `{usage}`")),
                            );
                            continue;
                        }
                        slots[position] = Some(Expr {
                            ty: field_ty.clone(),
                            span: spread.span,
                            kind: ExprKind::FromSpread {
                                spread: sindex,
                                field: field.clone(),
                            },
                        });
                        from_spread[position] = Some(sindex);
                        targets.push((field.clone(), position));
                    }
                    order.push(Slot::Spread(sindex));
                    spreads.push(Spread {
                        value: spread,
                        targets,
                    });
                }
            }
        }
        for given in slots.iter_mut().flatten() {
            if given.ty == Ty::Nothing {
                let span = given.span;
                self.report(
                    Diagnostic::error("Z0206", "this gives no value, so it cannot be passed")
                        .primary(span, "its type is Nothing")
                        .help("`print` and the other statements that print or warn return nothing"),
                );
                given.ty = Ty::Unknown;
            }
        }
        for (i, (pname, ty, optional, _)) in sig.params.iter().enumerate() {
            match &slots[i] {
                None if !optional => {
                    self.report(
                        Diagnostic::error("Z0406", format!("`{fname}` needs `{pname}`"))
                            .primary(callee_span, format!("`{pname}` is missing"))
                            .help(format!("usage: `{usage}`")),
                    );
                }
                // A project function is not lifted: its parameter types are taken literally
                // (section 3.7, "Columns and scalars").
                Some(given) if scalar_type(ty) && matches!(given.ty, Ty::Column(_)) => {
                    self.report(
                        Diagnostic::error(
                            "Z0218",
                            format!("`{pname}` of `{fname}` takes one value, {}, but this is {}", ty.with_article(), given.ty.with_article()),
                        )
                        .primary(given.span, "a column")
                        .help(format!("declare `{pname}: Column<{ty}>`, or write the expression inside `add`. A project function is not applied row by row")),
                    );
                }
                // A list of variables where one is taken (open decision #87): a literal of
                // exactly one, `vars(firm)`, is that variable; a literal of two or more, or a
                // range, is refused here; a binding or a spread is counted at the call.
                Some(given) if *ty == Ty::Var && given.ty == Ty::Vars => {
                    self.one_variable_list(pname, &fname, given);
                }
                Some(given) if !ty.accepts(&given.ty) => {
                    let help = match ty {
                        Ty::Var => "name a variable of the frame, without quotes".to_string(),
                        Ty::Vars => {
                            "name the variables with `vars(a, b)`, or a list inside a frame method"
                                .to_string()
                        }
                        _ => format!("usage: `{usage}`"),
                    };
                    self.report(
                        Diagnostic::error(
                            "Z0401",
                            format!(
                                "`{pname}` of `{fname}` must be {}, but this is {}",
                                ty.with_article(),
                                given.ty.with_article()
                            ),
                        )
                        .primary(given.span, given.ty.with_article())
                        .help(help),
                    );
                }
                _ => {}
            }
        }
        let lowered = Expr {
            ty: sig.returns.as_held(),
            span,
            kind: ExprKind::CallFn {
                function: index,
                callee_span,
                args: slots,
                spreads,
                order,
            },
        };
        self.user_call_schema_pass(lowered, index)
    }

    /// The condition of an `if` (section 5.1): one Bool. A column is refused here with Z0203, as
    /// section 11's example shows, and a bare `NA` when the statement runs (section 5.6).
    fn condition(&mut self, expr: &ast::Expr) -> Expr {
        let lowered = self.expr(expr, Some(&Ty::Bool));
        let lowered = self.no_nothing(lowered, "used as a condition");
        match &lowered.ty {
            Ty::Bool | Ty::Na | Ty::Unknown => lowered,
            Ty::Column(inner) => {
                let what = if matches!(**inner, Ty::Bool | Ty::Unknown) {
                    "a Bool column".to_string()
                } else {
                    lowered.ty.with_article()
                };
                self.report(
                    Diagnostic::error(
                        "Z0203",
                        format!("`if` needs one Bool, but `{}` is {what}", written(expr)),
                    )
                    .primary(lowered.span, "a column, not one value")
                    .help("`if` decides what the script does and takes one Bool. A value chosen row by row is a `case`: `case { condition => a, _ => b }` (section 5.1)"),
                );
                Expr::error(lowered.span)
            }
            other => {
                let what = other.with_article();
                self.report(
                    Diagnostic::error(
                        "Z0203",
                        format!("`if` needs one Bool, but `{}` is {what}", written(expr)),
                    )
                    .primary(lowered.span, "not a Bool")
                    .help(
                        "write a comparison, `wages.n_rows() < 30`, or a binding that holds a Bool",
                    ),
                );
                Expr::error(lowered.span)
            }
        }
    }

    /// `if cond { } [else { } | else if ...]`: without `else` the type is `Nothing` (section 3.7),
    /// with one the branches are joined (section 3.7, "Joining types").
    fn if_expr(
        &mut self,
        cond: &ast::Expr,
        then: &ast::Block,
        otherwise: Option<&ast::Else>,
        span: Span,
        expected: Option<&Ty>,
    ) -> Expr {
        let condition = self.condition(cond);
        let guard = Self::failed_guard(&condition);
        // Inside `if !x.is(Failed) { ... }` the binding is known to have succeeded.
        if let Some((id, true)) = guard {
            self.safe.push(id);
        }
        let (then_block, then_ty) = self.block_keeping(then, expected);
        if let Some((_, true)) = guard {
            self.safe.pop();
        }
        // After `if x.is(Failed) { ... }` whose block leaves, the rest of the enclosing block
        // runs only for a value that succeeded.
        if let Some((id, false)) = guard
            && Self::block_leaves(&then_block)
        {
            self.safe.push(id);
        }
        let Some(otherwise) = otherwise else {
            let (then_block, _) = listed_block((then_block, then_ty));
            return Expr {
                ty: Ty::Nothing,
                span,
                kind: ExprKind::If {
                    condition: Box::new(condition),
                    then: then_block,
                    otherwise: None,
                },
            };
        };
        let (else_block, else_ty) = match otherwise {
            ast::Else::Block(b) => self.block_keeping(b, expected),
            // `else if`: an else block whose value is the next `if`.
            ast::Else::If(e) => {
                let inner = self.expr_keeping(e, expected);
                let ty = inner.ty.clone();
                (
                    Block {
                        statements: Vec::new(),
                        tail: Some(Box::new(inner)),
                        span: e.span,
                    },
                    ty,
                )
            }
        };
        // An `if` gives a range where both branches do. A range beside a list is that list.
        let ((then_block, then_ty), (else_block, else_ty)) =
            if then_ty == Ty::Range && else_ty == Ty::Range {
                ((then_block, then_ty), (else_block, else_ty))
            } else {
                (
                    listed_block((then_block, then_ty)),
                    listed_block((else_block, else_ty)),
                )
            };
        let ty = self.join_branches(&then_ty, &else_ty, then_block.span, else_block.span);
        Expr {
            ty,
            span,
            kind: ExprKind::If {
                condition: Box::new(condition),
                then: then_block,
                otherwise: Some(else_block),
            },
        }
    }

    /// The one type of an `if` with `else` (section 3.7, "Joining types"): a branch that gives
    /// no value (one ending in a `let`, or an `else if` with no final `else`) makes the whole `if`
    /// a statement of type `Nothing`, so that binding it is Z0206; two types that do not join
    /// are Z0214.
    fn join_branches(&mut self, a: &Ty, b: &Ty, a_span: Span, b_span: Span) -> Ty {
        if *a == Ty::Nothing || *b == Ty::Nothing {
            return Ty::Nothing;
        }
        match Ty::join(a, b) {
            Some(ty) => ty,
            None => {
                self.report(
                    Diagnostic::error(
                        "Z0214",
                        format!(
                            "the branches of an `if` must give one type: this one has {} and {}",
                            a.with_article(),
                            b.with_article()
                        ),
                    )
                    .primary(b_span, b.with_article())
                    .secondary(a_span, a.with_article())
                    .help("Int and Float join as Float and NA fits any type. Other types need a conversion, `to(x, Str)`"),
                );
                Ty::Unknown
            }
        }
    }

    /// `case { cond => value, ..., _ => value }` (section 5.1): every condition a Bool or a Bool
    /// column, every value joined to one type, a column when any condition or value is one
    /// (section 3.7, "Columns and scalars"); W0301 for an arm no row can reach.
    fn case_expr(&mut self, arms: &[ast::Arm], span: Span, expected: Option<&Ty>) -> Expr {
        if arms.is_empty() {
            // The parser has reported the missing arm (Z0301).
            return Expr::error(span);
        }
        // The arms' values are checked against the element type where a column is expected.
        let element_expected: Option<Ty> = match expected {
            Some(Ty::Column(inner)) => Some((**inner).clone()),
            other => other.cloned(),
        };
        let mut lowered = Vec::with_capacity(arms.len());
        let mut column = false;
        let mut element: Option<Ty> = None;
        let last = arms.len() - 1;
        for (i, arm) in arms.iter().enumerate() {
            let condition = match &arm.pattern {
                None => None,
                Some(c) => {
                    let e = self.expr(c, Some(&Ty::Bool));
                    let e = self.no_nothing(e, "used as a condition");
                    match &e.ty {
                        Ty::Bool | Ty::Na | Ty::Unknown => {}
                        Ty::Column(inner) if matches!(**inner, Ty::Bool | Ty::Na | Ty::Unknown) => {
                            column = true;
                        }
                        other => {
                            let what = other.with_article();
                            self.report(
                                Diagnostic::error(
                                    "Z0203",
                                    format!(
                                        "a `case` arm's condition must be a Bool or a Bool column, but `{}` is {what}",
                                        written(c)
                                    ),
                                )
                                .primary(e.span, "not a condition")
                                .help("write a comparison, `age < 25`, or a Bool variable. The catch-all is `_`"),
                            );
                        }
                    }
                    if i != last && matches!(e.kind, ExprKind::Bool(true)) {
                        self.report(
                            Diagnostic::warning(
                                "W0301",
                                "this condition is always true, so the arms after it can never be reached",
                            )
                            .primary(e.span, "`true` matches every row")
                            .help("write the catch-all as the last arm, `_ => value`, or remove the arms after this one"),
                        );
                    }
                    Some(e)
                }
            };
            let value = match &arm.body {
                ast::ArmBody::Expr(e) => self.expr_keeping(e, element_expected.as_ref()),
                ast::ArmBody::Block(b) => {
                    let (block, ty) = self.block_keeping(b, element_expected.as_ref());
                    Expr {
                        ty,
                        span: b.span,
                        kind: ExprKind::Block(block),
                    }
                }
            };
            let value = self.no_nothing(value, "the value of a `case` arm");
            let (is_column, inner) = unwrap_column(&value.ty);
            column |= is_column;
            element = Some(match element {
                None => inner,
                Some(so_far) => match Ty::join(&so_far, &inner) {
                    Some(joined) => joined,
                    None => {
                        self.report(
                            Diagnostic::error(
                                "Z0214",
                                format!(
                                    "the arms of a `case` must give one type: this one has {} after {}",
                                    inner.with_article(),
                                    so_far.with_article()
                                ),
                            )
                            .primary(value.span, inner.with_article())
                            .help("Int and Float join as Float and NA fits any type. Other types need a conversion, `to(x, Str)`"),
                        );
                        Ty::Unknown
                    }
                },
            });
            lowered.push(Arm {
                condition,
                value,
                span: arm.span,
            });
        }
        let element = match element {
            Some(Ty::Na) | None => element_expected.unwrap_or(Ty::Na),
            Some(t) => t,
        };
        // A `case` gives a range where every arm does. A range beside a list is that list.
        if element != Ty::Range {
            for arm in &mut lowered {
                let value = std::mem::replace(&mut arm.value, Expr::error(arm.span));
                arm.value = listed(value);
            }
        }
        let ty = if column {
            Ty::Column(Box::new(element))
        } else {
            element
        };
        Expr {
            ty,
            span,
            kind: ExprKind::Case(lowered),
        }
    }

    /// Whether `value`, given where a parameter of type `ty` takes a variable by its name and
    /// no expression, computes something from a name that is no binding: `color: wage > 20`,
    /// `group: -educ`, `label: upper(industry)`. Such a name is meant as a variable of the
    /// frame, and the mistake is the expression, not the name (release 0.7.0, step 20e). A
    /// bare name, a list, a range, `vars(...)` and an expression over bindings alone
    /// (`size: 2 + 1`) are not that mistake.
    fn computes_where_a_variable_is_named(&self, value: &ast::Expr, ty: &Ty) -> bool {
        if !accepts_var_value(Some(ty)) || takes_expression(ty) || takes_columns(ty) {
            return false;
        }
        let mut inner = value;
        while let ast::ExprKind::Paren(e) = &inner.kind {
            inner = e;
        }
        let computes = match &inner.kind {
            ast::ExprKind::Unary { .. } => true,
            ast::ExprKind::Binary { op, .. } => {
                !matches!(op, ast::BinaryOp::Range | ast::BinaryOp::Interact)
            }
            // A call of a known function that does not itself give variables, as `vars` does.
            ast::ExprKind::Call { callee, .. } => {
                let homes = self
                    .registry
                    .named(callee.segments.last().map_or("", |s| s.text.as_str()));
                !homes.is_empty()
                    && homes
                        .iter()
                        .all(|f| !matches!(Ty::parse(f.spec.returns), Some(Ty::Var | Ty::Vars)))
            }
            _ => false,
        };
        computes && self.names_no_binding(inner)
    }

    /// Whether an expression holds a bare name that is neither a binding nor a constant of
    /// `core`: inside a frame's method, a variable of the frame.
    fn names_no_binding(&self, expr: &ast::Expr) -> bool {
        match &expr.kind {
            ast::ExprKind::Name(path) => {
                path.segments.len() == 1
                    && self.lookup(&path.segments[0].text).is_none()
                    && self
                        .core_constant(&path.segments[0].text, expr.span)
                        .is_none()
            }
            ast::ExprKind::Paren(inner) => self.names_no_binding(inner),
            ast::ExprKind::Unary { operand, .. } => self.names_no_binding(operand),
            ast::ExprKind::Binary { lhs, rhs, .. } => {
                self.names_no_binding(lhs) || self.names_no_binding(rhs)
            }
            ast::ExprKind::Call { args, .. } => args.iter().any(|arg| match arg {
                ast::Arg::Positional(e) | ast::Arg::Spread(e) => self.names_no_binding(e),
                ast::Arg::Named { value, .. } | ast::Arg::Define { value, .. } => {
                    self.names_no_binding(value)
                }
            }),
            ast::ExprKind::List(items) => items.iter().any(|item| self.names_no_binding(item)),
            ast::ExprKind::Index { receiver, index } => {
                self.names_no_binding(receiver) || self.names_no_binding(index)
            }
            _ => false,
        }
    }

    /// An argument of a call: inside a frame method, an argument whose parameter takes a column
    /// is checked with the receiver's columns in scope (section 3.7, "Name lookup"). Inside a
    /// method of a plot (`plot_method`), an expression given where a variable or an expression
    /// is taken is one over the variables of the frame the layer draws.
    /// A list of variables given where a parameter takes one (open decision #87): a literal of
    /// exactly one plain name, `vars(firm)`, stands for that variable and passes; a literal of
    /// two or more, or a range, is refused here, where the count is known; a binding or a
    /// spread's field is counted by the interpreter at the call.
    fn one_variable_list(&mut self, pname: &str, fname: &str, given: &Expr) {
        // The names a literal lists: `vars(a, b)` lowers to a call of `vars` whose arguments
        // are the names; anything else it may hold is counted when the statement runs.
        let names: Vec<String> = match &given.kind {
            ExprKind::Vars(names) => names.clone(),
            ExprKind::Call(listed) if listed.name == "vars" => {
                let mut names = Vec::new();
                for item in listed.args.iter().flatten().chain(listed.rest.iter()) {
                    match &item.kind {
                        ExprKind::Var(name) => names.push(name.clone()),
                        ExprKind::Vars(more) => names.extend(more.iter().cloned()),
                        _ => return,
                    }
                }
                names
            }
            _ => return,
        };
        if names.len() == 1 && !names[0].contains("..") {
            return;
        }
        let what = if names.len() == 1 {
            "a range of variables".to_string()
        } else {
            let listed = names
                .iter()
                .map(|n| format!("`{n}`"))
                .collect::<Vec<_>>()
                .join(", ");
            format!("{} variables: {listed}", names.len())
        };
        let first = names
            .first()
            .map(|n| n.split("..").next().unwrap_or(n))
            .unwrap_or("x");
        self.report(
            Diagnostic::error(
                "Z0401",
                format!("`{pname}` of `{fname}` takes one variable, but this names {what}"),
            )
            .primary(given.span, "more than one variable")
            .help(format!(
                "name one variable, `{pname}: {first}` or `{pname}: vars({first})`"
            )),
        );
    }

    /// `help(dist.normal)`: a name with a point is no bare name, so it is given in quotes
    /// (section 9.2 of the Engine and Project Specification, the row of `help`). Says so and
    /// gives true where the argument is one, `RegFit.residuals` among them.
    fn dotted_name_to_help(&mut self, value: &ast::Expr) -> bool {
        let ast::ExprKind::Field { receiver, name } = &value.kind else {
            return false;
        };
        let ast::ExprKind::Name(path) = &receiver.kind else {
            return false;
        };
        let [first] = path.segments.as_slice() else {
            return false;
        };
        if self.lookup(&first.text).is_some() {
            return false;
        }
        self.report(
            Diagnostic::error("Z0401", "`help` takes a name with a point in quotes")
                .primary(value.span, "a name with a point")
                .help(format!("write `help(\"{}.{}\")`", first.text, name.text)),
        );
        true
    }

    fn argument(
        &mut self,
        value: &ast::Expr,
        ty: &Ty,
        frame_method: bool,
        plot_method: bool,
    ) -> Expr {
        // An expression over the terms of a fit (`test`, `derive`): lowered with bare names as
        // coefficients, checked to give the inner type, and kept as written for the function.
        if let Ty::TermExpr(inner) = ty {
            self.term_depth += 1;
            let lowered = self.expr(value, Some(inner));
            self.term_depth -= 1;
            if lowered.ty == Ty::Unknown {
                return lowered;
            }
            if !inner.accepts(&lowered.ty) {
                self.report(
                    Diagnostic::error(
                        "Z0401",
                        format!(
                            "this must be {} over the terms of the fit, but it is {}",
                            inner.with_article(),
                            lowered.ty.with_article()
                        ),
                    )
                    .primary(lowered.span, lowered.ty.with_article())
                    .help(if **inner == Ty::Bool {
                        "a restriction is an equality over the terms, such as `educ == exper` or `educ + exper == 1`"
                    } else {
                        "a definition is an expression over the terms, such as `educ / exper` or `exp(educ * 10)`"
                    }),
                );
                return Expr::error(lowered.span);
            }
            // Arithmetic and calls over the terms, and nothing else: an `if`, a `case` or a
            // field read from a record is a value the function has no rule for (found with
            // open decision #321, where the same gap of a formula ended in an internal error).
            if let Some(part) = outside_a_term(&lowered) {
                if !matches!(part.kind, ExprKind::Error) {
                    self.report(
                        Diagnostic::error(
                            "Z0401",
                            format!(
                                "{} cannot be part of an expression over the terms of a fit",
                                part_in_words(part)
                            ),
                        )
                        .primary(part.span, "not arithmetic over the terms")
                        .help(if **inner == Ty::Bool {
                            "a restriction is an equality over the terms, such as `educ == exper` or `educ + exper == 1`. A name in it is read as a term of the fit, so a number is written as a number"
                        } else {
                            "a definition is an expression over the terms, such as `educ / exper` or `exp(educ * 10)`. A name in it is read as a term of the fit, so a number is written as a number"
                        }),
                    );
                }
                return Expr::error(lowered.span);
            }
            return Expr {
                ty: ty.clone(),
                span: lowered.span,
                kind: ExprKind::TermExpr(Box::new(lowered)),
            };
        }
        if *ty == Ty::Terms {
            return self.terms_argument(value);
        }
        if *ty == Ty::Instruments {
            return self.instruments_argument(value);
        }
        // An expression over the frame where a variable or an expression is taken (section 7.6:
        // `y: log(wage)`). A bare name stays a variable and a bare `NA` stays "not given"; any
        // other expression is lowered with the frame's columns in scope, as a column argument
        // is (section 3.7, "Name lookup"), and kept for the function to evaluate.
        if takes_expression(ty) && !plain_name_or_na(value) {
            let over_a_frame = frame_method || plot_method;
            if over_a_frame {
                self.frame_scope += 1;
            }
            let lowered = self.expr(value, None);
            if over_a_frame {
                self.frame_scope -= 1;
            }
            if matches!(lowered.kind, ExprKind::Error) {
                return lowered;
            }
            if let Some((span, what)) = not_kept(&lowered) {
                self.report(
                    Diagnostic::error(
                        "Z0401",
                        format!("an expression mapped to an aesthetic cannot use {what}"),
                    )
                    .primary(span, "not kept in a mapping")
                    .help("a mapping is computed from variables, numbers, the operators, `case` and the functions of `core`, `time` and `text`, as in `log(wage)`, `wage / hours` or `year(hired)`. Compute anything else with `add` first and map the new variable"),
                );
                return Expr::error(lowered.span);
            }
            return Expr {
                ty: Ty::Expr,
                span: lowered.span,
                kind: ExprKind::FrameExpr {
                    expr: Box::new(lowered),
                    text: written(value),
                },
            };
        }
        let columns = frame_method && takes_columns(ty);
        if columns {
            self.frame_scope += 1;
        }
        // A parameter declared `Range` takes the range as it is.
        let lowered = if *ty == Ty::Range {
            self.expr_keeping(value, Some(ty))
        } else {
            self.expr(value, Some(ty))
        };
        if columns {
            self.frame_scope -= 1;
        }
        // Text where a term is expected names the term (section 4: a `Term` is a bare name or
        // text), resolved against the result when the statement runs.
        if *ty == Ty::Term && lowered.ty == Ty::Str {
            let span = lowered.span;
            return Expr {
                ty: Ty::Term,
                span,
                kind: ExprKind::Term(Box::new(lowered)),
            };
        }
        lowered
    }

    /// Fixed-effect terms (section 7.1, `fe:`; section 6, the shared argument): the operands of
    /// `+`, each a variable, a loop variable holding one, or an interaction `a:b` of such;
    /// `fe:` admits `+` and `:` only, so `*`, `-`, a range, an expression over variables and
    /// the intercept are refused with help.
    fn terms_argument(&mut self, value: &ast::Expr) -> Expr {
        let span = value.span;
        self.formula_depth += 1;
        self.effects_depth += 1;
        let mut steps = Vec::new();
        self.terms_into(value, true, &mut steps);
        self.effects_depth -= 1;
        self.formula_depth -= 1;
        let refuse = |this: &mut Self, at: Span, what: &str, help: &str| {
            this.report(
                Diagnostic::error(
                    "Z0401",
                    format!("`fe:` takes fixed effects joined by `+`, and {what}"),
                )
                .primary(at, "not a fixed effect")
                .help(help),
            );
            Expr::error(span)
        };
        let mut terms = Vec::new();
        for step in steps {
            let term = match step {
                TermStep::Add(term) => term,
                TermStep::Remove(term) => {
                    return refuse(
                        self,
                        term.span,
                        &format!("`- {}` removes nothing from it", term.text),
                        "`fe:` admits `+` and `:` only: `fe: firm + year`, or `fe: firm:year` for an interacted effect",
                    );
                }
                TermStep::Intercept(_) => {
                    return refuse(
                        self,
                        span,
                        "`1` is not one: the intercept is absorbed by the effects",
                        "write the effects alone, `fe: firm + year`",
                    );
                }
            };
            let is_variable = |t: &Term| matches!(t.kind, TermKind::Var(_) | TermKind::Bound(_));
            let (what, help) = match &term.kind {
                _ if is_variable(&term) => {
                    terms.push(term);
                    continue;
                }
                TermKind::Interaction(parts) if parts.iter().all(is_variable) => {
                    terms.push(term);
                    continue;
                }
                TermKind::Interaction(_) => (
                    format!("`{}` interacts something that is not a variable", term.text),
                    "an interacted effect joins variables with `:`: `fe: industry:year`",
                ),
                TermKind::Product(_) => (
                    format!("`{}` uses `*`, which it does not admit", term.text),
                    "`fe:` admits `+` and `:` only: write `fe: a + b` for two effects, or `fe: a:b` for their interaction",
                ),
                TermKind::Range(..) => (
                    format!("`{}` is a range of variables", term.text),
                    "name each effect: `fe: firm + year`",
                ),
                TermKind::Expr(_) => (
                    format!("`{}` is an expression, not a variable", term.text),
                    "a fixed effect is a variable of the frame, or an interaction `a:b` of two. Compute a new variable with `add` first",
                ),
                TermKind::Var(_) | TermKind::Bound(_) => {
                    unreachable!("a variable is a fixed effect")
                }
            };
            return refuse(self, term.span, &what, help);
        }
        if terms.is_empty() {
            return refuse(
                self,
                span,
                "this names none",
                "write the effects to absorb: `fe: firm`, `fe: firm + year`",
            );
        }
        Expr {
            ty: Ty::Terms,
            span,
            kind: ExprKind::Terms(terms),
        }
    }

    /// `instruments: endog ~ instr` (section 7.1; release 0.8.0, step 9): the instrumented
    /// regressors on the left of `~` and their instruments on the right, each side terms joined
    /// by `+`, with ranges as in a formula. A variable on both sides is Z0505. What the two
    /// sides owe the formula of the same call is checked once that is lowered too.
    fn instruments_argument(&mut self, value: &ast::Expr) -> Expr {
        let span = value.span;
        let usage = "write `instruments: educ ~ nearc4`. Several of either are joined with `+`: `instruments: educ + exper ~ nearc4 + nearc2 + age2`";
        fn bare(e: &ast::Expr) -> &ast::Expr {
            match &e.kind {
                ast::ExprKind::Paren(inner) => bare(inner),
                _ => e,
            }
        }
        let refuse = |this: &mut Self, at: Span, what: &str, label: &str| {
            this.report(
                Diagnostic::error(
                    "Z0401",
                    format!(
                        "`instruments:` takes the instrumented regressors, `~`, and their instruments, and {what}"
                    ),
                )
                .primary(at, label)
                .help(usage),
            );
            Expr::error(span)
        };
        let (lhs, rhs) = match &bare(value).kind {
            ast::ExprKind::Formula {
                op: ast::FormulaOp::Tilde,
                lhs: Some(lhs),
                rhs,
            } => (lhs.as_ref(), rhs.as_ref()),
            ast::ExprKind::Formula {
                op: ast::FormulaOp::Tilde,
                lhs: None,
                ..
            } => {
                return refuse(
                    self,
                    span,
                    "nothing stands on the left of `~`",
                    "no instrumented regressor",
                );
            }
            _ => return refuse(self, span, "this has no `~`", "not `endog ~ instr`"),
        };
        let refused = |this: &Self| {
            this.found
                .iter()
                .filter(|d| d.severity == Severity::Error)
                .count()
        };
        let before = refused(self);
        self.formula_depth += 1;
        let (mut left, mut right) = (Vec::new(), Vec::new());
        self.terms_into(lhs, true, &mut left);
        self.terms_into(rhs, true, &mut right);
        self.formula_depth -= 1;
        // A term that was refused is not an instrument left out: the refusal is the message,
        // and counting the terms that are left would add a second, of under-identification,
        // which is shown in its place (found with open decision #321).
        if refused(self) > before {
            return Expr::error(span);
        }
        // Each side is terms added: nothing is removed from it and it has no intercept.
        let mut sides: [Vec<Term>; 2] = [Vec::new(), Vec::new()];
        for (side, steps) in [left, right].into_iter().enumerate() {
            for step in steps {
                match step {
                    TermStep::Add(term) => sides[side].push(term),
                    TermStep::Remove(term) => {
                        return refuse(
                            self,
                            term.span,
                            &format!("`- {}` removes nothing from them", term.text),
                            "a term removed",
                        );
                    }
                    TermStep::Intercept(_) => {
                        return refuse(
                            self,
                            span,
                            "`1` is neither: the intercept is its own instrument",
                            "an intercept",
                        );
                    }
                }
            }
        }
        let [endogenous, excluded] = sides;
        if let Some(product) = endogenous
            .iter()
            .find(|t| matches!(t.kind, TermKind::Product(_)))
        {
            let (at, what) = (
                product.span,
                format!("`{}` is several terms at once", product.text),
            );
            return refuse(
                self,
                at,
                &what,
                "name each instrumented term: `a + b + a:b`",
            );
        }
        // A variable on both sides of `~` would be an instrument for itself (Z0505).
        if let Some(both) = excluded
            .iter()
            .find(|t| endogenous.iter().any(|e| e.text == t.text))
        {
            self.report(
                Diagnostic::error(
                    "Z0505",
                    format!("`{}` is on both sides of `~` in `instruments:`", both.text),
                )
                .primary(both.span, "an instrument for itself")
                .help(format!(
                    "the left of `~` holds the regressors that are instrumented and the right the variables that instrument them. `{}` belongs on one side",
                    both.text
                )),
            );
            return Expr::error(span);
        }
        Expr {
            ty: Ty::Instruments,
            span,
            kind: ExprKind::Instruments(Instruments {
                endogenous,
                excluded,
                included: Vec::new(),
            }),
        }
    }

    /// What `instruments:` owes the formula of the same call (section 7.1): an instrumented
    /// regressor that is not a regressor of the formula is Z0504, in the words of section 11;
    /// the outcome is no instrument and is not instrumented (Z0401); an instrument that is a
    /// regressor of the formula already is an included instrument, moved there for the function
    /// to say so in a note; and fewer excluded instruments than instrumented regressors is
    /// under-identification (Z0804). A formula held in a binding, and a side with a range or a
    /// loop variable, are known only when the statement runs, and are checked then.
    fn instruments_against_formula(
        &mut self,
        slots: &mut [Option<Expr>],
        formula_at: usize,
        instruments_at: usize,
    ) {
        let Some(Expr {
            kind: ExprKind::Formula(formula),
            ..
        }) = &slots[formula_at]
        else {
            return;
        };
        let Some(Expr {
            kind: ExprKind::Instruments(instruments),
            span,
            ..
        }) = &slots[instruments_at]
        else {
            return;
        };
        let span = *span;
        // The regressors as the formula's steps leave them, by their text.
        let mut regressors: Vec<&Term> = Vec::new();
        for step in &formula.steps {
            match step {
                TermStep::Add(term) => regressors.push(term),
                TermStep::Remove(term) => regressors.retain(|r| r.text != term.text),
                TermStep::Intercept(_) => {}
            }
        }
        let open = |t: &Term| {
            matches!(
                t.kind,
                TermKind::Range(..) | TermKind::Bound(_) | TermKind::Product(_)
            )
        };
        let formula_open = regressors.iter().any(|r| open(r));
        let is_regressor = |t: &Term| regressors.iter().any(|r| r.text == t.text);
        let outcome = formula.outcome.as_ref().map(|o| o.text.clone());
        let mut errors: Vec<Diagnostic> = Vec::new();
        for (term, role) in instruments
            .endogenous
            .iter()
            .map(|t| (t, "instrumented"))
            .chain(instruments.excluded.iter().map(|t| (t, "an instrument")))
        {
            if outcome.as_deref() == Some(term.text.as_str()) {
                errors.push(
                    Diagnostic::error(
                        "Z0401",
                        format!(
                            "`{}` is the outcome of the formula and cannot be {role}",
                            term.text
                        ),
                    )
                    .primary(term.span, "the outcome")
                    .help("`instruments:` names regressors of the formula on the left of `~` and variables outside it on the right. The outcome is neither"),
                );
            }
        }
        if errors.is_empty() && !formula_open {
            let adds: Vec<String> = regressors.iter().map(|r| r.text.clone()).collect();
            for term in instruments.endogenous.iter().filter(|t| !open(t)) {
                if !is_regressor(term) {
                    let mut with = adds.clone();
                    with.push(term.text.clone());
                    errors.push(
                        Diagnostic::error(
                            "Z0504",
                            format!("`{}` is instrumented but is not a regressor", term.text),
                        )
                        .primary(term.span, "instrumented here, missing from the formula")
                        .help(format!(
                            "add it to the regressors: `{} ~ {}`",
                            outcome.as_deref().unwrap_or("y"),
                            with.join(" + ")
                        )),
                    );
                }
            }
        }
        if !errors.is_empty() {
            for error in errors {
                self.report(error);
            }
            slots[instruments_at] = Some(Expr::error(span));
            return;
        }
        // An instrument that is a regressor of the formula is included already.
        let (included, excluded): (Vec<Term>, Vec<Term>) = instruments
            .excluded
            .iter()
            .cloned()
            .partition(|t| !formula_open && is_regressor(t));
        let endogenous = instruments.endogenous.clone();
        let countable = !formula_open && !endogenous.iter().chain(&excluded).any(open);
        if countable && excluded.len() < endogenous.len() {
            let count = |n: usize, one: &str, many: &str| {
                if n == 1 {
                    format!("1 {one}")
                } else {
                    format!("{n} {many}")
                }
            };
            let mut d = Diagnostic::error(
                "Z0804",
                format!(
                    "the model is under-identified: {} for {}",
                    count(excluded.len(), "excluded instrument", "excluded instruments"),
                    count(
                        endogenous.len(),
                        "instrumented regressor",
                        "instrumented regressors"
                    )
                ),
            )
            .primary(span, "fewer instruments than instrumented regressors")
            .help("each instrumented regressor needs at least one instrument that is not a regressor of the formula");
            if !included.is_empty() {
                d = d.help(format!(
                    "{} already in the formula, so {} an included instrument and identifies nothing",
                    match included.as_slice() {
                        [one] => format!("`{}` is", one.text),
                        many => format!(
                            "{} are",
                            many.iter()
                                .map(|t| format!("`{}`", t.text))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                    },
                    if included.len() == 1 { "it is" } else { "each is" }
                ));
            }
            self.report(d);
            slots[instruments_at] = Some(Expr::error(span));
            return;
        }
        slots[instruments_at] = Some(Expr {
            ty: Ty::Instruments,
            span,
            kind: ExprKind::Instruments(Instruments {
                endogenous,
                excluded,
                included,
            }),
        });
    }

    /// A bare name: what it means depends on the parameter's type (section 3.7, "Resolution by
    /// parameter type").
    fn name(&mut self, path: &ast::Path, span: Span, expected: Option<&Ty>) -> Expr {
        if path.segments.len() > 1 {
            self.report(
                Diagnostic::error("Z0101", format!("`{}` is not a value", path_text(path)))
                    .primary(span, "a qualified name names a function")
                    .help("call it: `functions::summary(...)`"),
            );
            return Expr::error(span);
        }
        let text = path.segments[0].text.clone();
        // Where a parameter takes a function, a bare name is a function of the script or a
        // built-in one (section 3.7, "Functions as values").
        if let Some(Ty::Fn(..)) = expected
            && self.lookup(&text).is_none()
        {
            return self.function_value(&text, span, expected.unwrap());
        }
        // A binding holding a `Var` or `Vars` stands for the variables it names (section 6,
        // "Names inside a frame's methods"): a loop variable over `vars(...)`.
        if accepts_var_value(expected)
            && let Some(id) = self.lookup(&text)
            && matches!(self.bindings[id].ty, Ty::Var | Ty::Vars)
        {
            // A set made in the script comes after a variable of the frame of that name,
            // which is known when the statement runs (W0102; open decision #323). A parameter,
            // a loop variable and a name bound inside a function come first.
            let binding = &self.bindings[id];
            let of_the_script = binding.kind == BindingKind::Let && !binding.in_function;
            return Expr {
                ty: binding.ty.clone(),
                span,
                kind: if of_the_script {
                    ExprKind::VarOrBound {
                        name: text,
                        binding: id,
                    }
                } else {
                    ExprKind::Binding(id)
                },
            };
        }
        // Where a parameter takes a variable or a formula (`anova`), a binding holding a formula
        // stands for the formula; any other name there is a variable of the frame.
        if let Some(Ty::Union(options)) = expected
            && options.iter().any(|o| matches!(o, Ty::Formula))
            && let Some(id) = self.lookup(&text)
            && matches!(self.bindings[id].ty, Ty::Formula)
        {
            return Expr {
                ty: Ty::Formula,
                span,
                kind: ExprKind::Binding(id),
            };
        }
        match expected {
            Some(Ty::Var) => {
                return Expr {
                    ty: Ty::Var,
                    span,
                    kind: ExprKind::Var(text),
                };
            }
            Some(Ty::Vars) => {
                return Expr {
                    ty: Ty::Vars,
                    span,
                    kind: ExprKind::Vars(vec![text]),
                };
            }
            // Where a code is expected, a bare `W0205` is that code, as text; whether the engine
            // raises it is checked when the statement runs.
            Some(Ty::Code) if is_code_text(&text) => {
                return Expr {
                    ty: Ty::Code,
                    span,
                    kind: ExprKind::Str(text),
                };
            }
            Some(Ty::Union(options)) if options.iter().any(|o| matches!(o, Ty::Var | Ty::Vars)) => {
                // Where the parameter also takes a value, a number, text or a date, a binding holding
                // such a value may be what the name means (open decision #127): a loop
                // variable or a parameter is that value, as everywhere in a frame method, and
                // so is every name a function binds in its own body (open decision #140); for
                // a `let` of the script the frame's variable of the name comes first, which is
                // known when the statement runs.
                if let Some(id) = self.lookup(&text) {
                    let bound = self.bindings[id].ty.clone();
                    let taken = options.iter().any(|o| {
                        matches!(o, Ty::Float | Ty::Int | Ty::Str | Ty::Date | Ty::DateTime)
                            && o.accepts(&bound)
                    });
                    if taken
                        && matches!(
                            bound,
                            Ty::Float | Ty::Int | Ty::Str | Ty::Date | Ty::DateTime
                        )
                    {
                        let kind = if self.bindings[id].kind == BindingKind::Let
                            && !self.bindings[id].in_function
                        {
                            ExprKind::VarOrBound {
                                name: text,
                                binding: id,
                            }
                        } else {
                            ExprKind::Binding(id)
                        };
                        return Expr {
                            ty: Ty::Var,
                            span,
                            kind,
                        };
                    }
                }
                return Expr {
                    ty: Ty::Var,
                    span,
                    kind: ExprKind::Var(text),
                };
            }
            Some(Ty::List(inner)) if matches!(**inner, Ty::Words(_)) => {
                if let Ty::Words(words) = &**inner
                    && words.contains(&text)
                {
                    self.report(
                        Diagnostic::error(
                            "Z0401",
                            format!("`{text}` must be written in a list here"),
                        )
                        .primary(span, "a word where a list of words is expected")
                        .help(format!("write `[{text}]`. Several words go in one list")),
                    );
                    return Expr::error(span);
                }
            }
            // Where a term is expected, a bare name is that term, whatever else bears the name
            // (section 3.7, "Resolution by parameter type"); it is checked against the result's
            // model matrix when the statement runs. Inside the body of a function, a name the
            // function binds that holds a variable or text is the term it names, one rule with
            // the function's names coming first everywhere (open decision #147, with #140).
            Some(Ty::Term)
                if self.current_function.is_some()
                    && let Some(id) = self.lookup(&text)
                    && self.bindings[id].in_function
                    && matches!(self.bindings[id].ty, Ty::Var | Ty::Str) =>
            {
                return Expr {
                    ty: Ty::Term,
                    span,
                    kind: ExprKind::Term(Box::new(Expr {
                        ty: self.bindings[id].ty.clone(),
                        span,
                        kind: ExprKind::Binding(id),
                    })),
                };
            }
            Some(Ty::Term) => {
                return Expr {
                    ty: Ty::Term,
                    span,
                    kind: ExprKind::Term(Box::new(Expr {
                        ty: Ty::Str,
                        span,
                        kind: ExprKind::Str(text),
                    })),
                };
            }
            // Where a type is expected, a type name is one before it could be a column or a
            // binding (`to(hours, Float)` inside `add`).
            Some(Ty::Type) if TYPE_NAMES.contains(&text.as_str()) => {
                return Expr {
                    ty: Ty::Type,
                    span,
                    kind: ExprKind::TypeName {
                        name: text,
                        format: None,
                    },
                };
            }
            // Where a parameter takes one of some words or a value of another type
            // (`size: one_column | two_column | slide | List<Float>`), a bare name that is one
            // of the words is the word; a name that is a binding is the binding, read below;
            // any other name is refused as a word that is not allowed.
            Some(Ty::Union(options))
                if options.iter().any(|o| matches!(o, Ty::Words(_)))
                    && (expected.is_some_and(|e| e.words().contains(&text))
                        || self.lookup(&text).is_none()) =>
            {
                let words = expected.map(Ty::words).unwrap_or_default();
                if words.contains(&text) {
                    return Expr {
                        ty: Ty::Words(vec![text.clone()]),
                        span,
                        kind: ExprKind::Word(text),
                    };
                }
                let others: Vec<String> = options
                    .iter()
                    .filter(|o| !matches!(o, Ty::Words(_)))
                    .map(Ty::with_article)
                    .collect();
                let mut d =
                    Diagnostic::error("Z0402", format!("`{text}` is not one of the allowed words"))
                        .primary(
                            span,
                            format!(
                                "expected one of {}, or {}",
                                words.join(", "),
                                others.join(" or ")
                            ),
                        );
                if let Some(near) = did_you_mean(&text, words.iter().map(String::as_str)) {
                    d = d.help(format!("did you mean `{near}`?"));
                }
                self.report(d);
                return Expr::error(span);
            }
            Some(Ty::Words(words)) => {
                if words.contains(&text) {
                    return Expr {
                        ty: Ty::Words(words.clone()),
                        span,
                        kind: ExprKind::Word(text),
                    };
                }
                let words = words.clone();
                let mut d =
                    Diagnostic::error("Z0402", format!("`{text}` is not one of the allowed words"))
                        .primary(span, format!("expected one of {}", words.join(", ")));
                if let Some(near) = did_you_mean(&text, words.iter().map(String::as_str)) {
                    d = d.help(format!("did you mean `{near}`?"));
                }
                self.report(d);
                return Expr::error(span);
            }
            _ => {}
        }
        if self.term_depth > 0 {
            // Inside a restriction or a definition over the terms, a bare name is a coefficient
            // of the fit (section 7.2), a number whose term is checked when the statement runs.
            return Expr {
                ty: Ty::Float,
                span,
                kind: ExprKind::Var(text),
            };
        }
        if self.formula_depth > 0 {
            // Inside a formula a bare name is a variable of the frame the formula is used with,
            // resolved when the model is fitted (section 3.7, "Resolution by parameter type");
            // a binding that holds a formula is the one name that cannot be meant as a variable,
            // and a loop variable holding a `Var` is the variable it holds (section 5.2).
            if let Some(id) = self.lookup(&text)
                && self.bindings[id].ty == Ty::Var
            {
                return Expr {
                    ty: Ty::Column(Box::new(Ty::Unknown)),
                    span,
                    kind: ExprKind::Binding(id),
                };
            }
            if self
                .var_term(
                    &ast::Expr {
                        kind: ast::ExprKind::Name(path.clone()),
                        span,
                    },
                    text.clone(),
                )
                .is_none()
            {
                return Expr::error(span);
            }
            return Expr {
                ty: Ty::Column(Box::new(Ty::Unknown)),
                span,
                kind: ExprKind::Var(text),
            };
        }
        if self.frame_scope > 0 {
            // An earlier definition of the enclosing `aggregate`: one value per group.
            if let Some((_, ty)) = self
                .scalar_definitions
                .iter()
                .rev()
                .find(|(name, _)| *name == text)
            {
                return Expr {
                    ty: ty.clone(),
                    span,
                    kind: ExprKind::FrameName {
                        name: text,
                        binding: None,
                        constant: None,
                    },
                };
            }
            // Inside a frame method's column argument: the receiver's column first, then a
            // binding; which one is known only when the statement runs (section 3.7). A name
            // bound in the body of a function is that binding on every frame (open decision
            // #140), which the interpreter settles by the binding's own record.
            let binding = self.lookup(&text);
            // With a binding of the name in scope the value may be either, so its type is not
            // known; without one it is a column; a binding that holds a `Var` (a parameter or a
            // loop variable) stands for the column it names (section 6).
            // A name that is no binding may still be a constant of `core` (`PI`, `E`), which a
            // column of the frame hides: column, then binding, then constant, the order of the
            // lookup outside a frame method with the column put first.
            let constant = match binding {
                Some(_) => None,
                None => self.core_constant(&text, span).map(Box::new),
            };
            let ty = match binding {
                Some(id) if self.bindings[id].ty == Ty::Var => Ty::Column(Box::new(Ty::Unknown)),
                Some(_) => Ty::Unknown,
                None if constant.is_some() => Ty::Unknown,
                None => Ty::Column(Box::new(Ty::Unknown)),
            };
            return Expr {
                ty,
                span,
                kind: ExprKind::FrameName {
                    name: text,
                    binding,
                    constant,
                },
            };
        }
        if let Some(id) = self.lookup(&text) {
            return Expr {
                ty: self.bindings[id].ty.clone(),
                span,
                kind: ExprKind::Binding(id),
            };
        }
        if TYPE_NAMES.contains(&text.as_str()) {
            return Expr {
                ty: Ty::Type,
                span,
                kind: ExprKind::TypeName {
                    name: text,
                    format: None,
                },
            };
        }
        if let Some(constant) = self.core_constant(&text, span) {
            return constant;
        }
        if self.record_depth > 0 && self.words.contains(&text) {
            return Expr {
                ty: Ty::Words(vec![text.clone()]),
                span,
                kind: ExprKind::Word(text),
            };
        }
        let mut d = Diagnostic::error("Z0101", format!("nothing is called `{text}` here"))
            .primary(span, "not a binding");
        // Inside a function the script's bindings are out of sight (section 5.3, "Scope").
        if self.current_function.is_some() && self.hidden_scope.contains(&text) {
            self.report(
                Diagnostic::error("Z0101", format!("nothing is called `{text}` here"))
                    .primary(span, "a binding of the script, hidden from the function")
                    .help(format!(
                        "a function sees only its parameters and other functions (section 5.3). Pass `{text}` in as an argument"
                    )),
            );
            return Expr::error(span);
        }
        let candidates: Vec<&str> = self.scope.iter().map(|(n, _)| n.as_str()).collect();
        if let Some(near) = did_you_mean(&text, candidates) {
            d = d.help(format!("did you mean `{near}`?"));
        } else if self.record_depth > 0
            && let Some(near) = did_you_mean(&text, self.words.iter().map(String::as_str))
        {
            d = d.help(format!(
                "did you mean `{near}`? Inside a record a bare name is a word some argument accepts, kept for the call the record is spread into"
            ));
        } else if !self.registry.named(&text).is_empty() {
            d = d.help(format!(
                "`{text}` is a function. Call it with parentheses: `{text}(...)`"
            ));
        } else if expected.is_none() {
            d = d.help("a bare name is a binding made with `let`. Text is written in quotes, and a variable is named inside a frame's method, as in `wages.mean(wage)`");
        }
        self.report(d);
        Expr::error(span)
    }

    fn list(&mut self, items: &[ast::Expr], span: Span, expected: Option<&Ty>) -> Expr {
        // A list of bare names where variables are expected is a Vars.
        if matches!(expected, Some(Ty::Vars) | Some(Ty::Union(_))) && accepts_vars(expected) {
            let mut names = Vec::new();
            let mut all_names = true;
            for item in items {
                match &item.kind {
                    ast::ExprKind::Name(p) if p.segments.len() == 1 => {
                        names.push(p.segments[0].text.clone())
                    }
                    ast::ExprKind::Binary {
                        op: ast::BinaryOp::Range,
                        lhs,
                        rhs,
                    } if variable_range(lhs, rhs).is_some() => {
                        names.push(variable_range(lhs, rhs).unwrap_or_default())
                    }
                    _ => all_names = false,
                }
            }
            if all_names && !items.is_empty() {
                return Expr {
                    ty: Ty::Vars,
                    span,
                    kind: ExprKind::Vars(names),
                };
            }
        }
        let element = match expected {
            Some(Ty::List(inner)) => Some((**inner).clone()),
            // Where the place takes a list among other types, the list literal is that list.
            Some(Ty::Union(options)) => options.iter().find_map(|o| match o {
                Ty::List(inner) => Some((**inner).clone()),
                _ => None,
            }),
            _ => None,
        };
        let mut lowered = Vec::with_capacity(items.len());
        let mut ty: Option<Ty> = None;
        for item in items {
            let e = self.expr(item, element.as_ref());
            let e = self.no_nothing(e, "put in a list");
            ty = match ty {
                None => Some(e.ty.clone()),
                Some(so_far) => match Ty::join(&so_far, &e.ty) {
                    Some(joined) => Some(joined),
                    None => {
                        self.report(
                            Diagnostic::error(
                                "Z0214",
                                format!(
                                    "a list holds one type: this one has {} and {}",
                                    so_far.with_article(),
                                    e.ty.with_article()
                                ),
                            )
                            .primary(e.span, e.ty.with_article())
                            .help("put values of one type in a list. Int and Float join as Float"),
                        );
                        Some(Ty::Unknown)
                    }
                },
            };
            lowered.push(e);
        }
        let element_ty = match ty {
            Some(Ty::Na) | None => match element {
                Some(t) => t,
                None if items.is_empty() => {
                    self.report(
                        Diagnostic::error("Z0219", "`[]` alone has no type")
                            .primary(span, "an empty list of what?")
                            .help("where a parameter takes the list, its type is known. Elsewhere give one value"),
                    );
                    Ty::Unknown
                }
                None => Ty::Na,
            },
            Some(t) => t,
        };
        Expr {
            ty: Ty::List(Box::new(element_ty)),
            span,
            kind: ExprKind::List(lowered),
        }
    }

    // ----- operators (sections 3.3, 3.7 and 4.1) -----

    /// Z0221 (provisional, open decision #46): an operator applied to types it does not take.
    fn wrong_operands(&mut self, span: Span, message: String, label: String, help: &str) -> Expr {
        self.report(
            Diagnostic::error("Z0221", message)
                .primary(span, label)
                .help(help),
        );
        Expr::error(span)
    }

    // ----- formulas (sections 3.3, 7.1 and 7.2) -----

    /// `lhs ~ rhs`: a formula value, lowered to its outcome and the steps of its right side. The
    /// operators `=~` and `~~` are the parser's Z0308 outside a model block, and model blocks are
    /// not yet available, so nothing is added here.
    fn formula(
        &mut self,
        op: ast::FormulaOp,
        lhs: Option<&ast::Expr>,
        rhs: &ast::Expr,
        span: Span,
    ) -> Expr {
        if op != ast::FormulaOp::Tilde {
            return Expr::error(span);
        }
        let Some(lhs) = lhs else {
            self.report(
                Diagnostic::error(
                    "Z0322",
                    "a one-sided formula `~ x` is allowed only where a parameter takes one",
                )
                .primary(span, "no outcome on the left of `~`")
                .help("write the outcome on the left: `y ~ x`. No function of this release takes a one-sided formula"),
            );
            return Expr::error(span);
        };
        self.formula_depth += 1;
        let outcome = self.outcome(lhs);
        let mut steps = Vec::new();
        self.terms_into(rhs, true, &mut steps);
        self.formula_depth -= 1;
        match outcome {
            Some(outcome) => Expr {
                ty: Ty::Formula,
                span,
                kind: ExprKind::Formula(Formula {
                    outcome: Some(outcome),
                    steps,
                }),
            },
            None => Expr::error(span),
        }
    }

    /// `f + terms` and `f - term` on a formula value (section 7.1): a new formula with the steps
    /// applied; any other operator on a formula is refused.
    fn formula_operator(
        &mut self,
        op: ast::BinaryOp,
        left: Expr,
        rhs: &ast::Expr,
        span: Span,
    ) -> Expr {
        use ast::BinaryOp as B;
        if !matches!(op, B::Add | B::Sub) {
            self.report(
                Diagnostic::error(
                    "Z0221",
                    format!("`{}` is not defined for a formula", op.symbol()),
                )
                .primary(span, "an operator a formula does not take")
                .help("`f + x` adds a term to the formula `f` and `f - x` removes one. `f - 1` removes the intercept"),
            );
            return Expr::error(span);
        }
        self.formula_depth += 1;
        let mut steps = Vec::new();
        self.terms_into(rhs, op == B::Add, &mut steps);
        self.formula_depth -= 1;
        // `f + a + b` is `(f + a) + b`: the steps of the inner formula come first.
        let (formula, steps) = match left.kind {
            ExprKind::FormulaSteps {
                formula,
                steps: mut earlier,
            } => {
                earlier.extend(steps);
                (formula, earlier)
            }
            _ => (Box::new(left), steps),
        };
        Expr {
            ty: Ty::Formula,
            span,
            kind: ExprKind::FormulaSteps { formula, steps },
        }
    }

    /// The outcome: one variable, or an expression over variables, arithmetic throughout.
    fn outcome(&mut self, expr: &ast::Expr) -> Option<Term> {
        if let Some(name) = plain_name(expr) {
            if self.several_under(&name, expr.span, "the outcome of a formula") {
                return None;
            }
            return self.var_term(expr, name);
        }
        if let ast::ExprKind::Binary {
            op: ast::BinaryOp::Interact,
            ..
        } = &expr.kind
        {
            self.report(
                Diagnostic::error(
                    "Z0401",
                    "the outcome of a formula is a variable or an expression over variables, not an interaction",
                )
                .primary(expr.span, "an interaction on the left of `~`")
                .help("interactions are terms of the right side: `y ~ a:b`"),
            );
            return None;
        }
        self.arith_term(expr)
    }

    /// The `+`, `-` and `..` spine of a formula's right side, into steps: each `+` operand a
    /// term added, each `-` operand a term removed, a literal `1` the intercept, and a range of
    /// variables the term it names.
    fn terms_into(&mut self, expr: &ast::Expr, adding: bool, steps: &mut Vec<TermStep>) {
        let mut operands = Vec::new();
        spine(expr, adding, &mut operands);
        for operand in operands {
            self.step_of(operand, steps);
        }
    }

    /// One operand of the spine as a step.
    fn step_of(&mut self, operand: Operand<'_>, steps: &mut Vec<TermStep>) {
        let (adding, term) = match operand {
            Operand::Range {
                adding,
                first,
                last,
                span,
            } => match (plain_name(first), plain_name(last)) {
                (Some(a), Some(b)) => (
                    adding,
                    Some(Term {
                        text: format!("{a}..{b}"),
                        span,
                        kind: TermKind::Range(a, b),
                    }),
                ),
                _ => {
                    self.report(
                        Diagnostic::error(
                            "Z0401",
                            "a range of variables runs from one name to another: `x1..x9`",
                        )
                        .primary(span, "not a range of variables")
                        .help("name the first and the last variable of the range. `..` binds more loosely than `+`, `*` and `:`, so a range stands on its own as a term"),
                    );
                    return;
                }
            },
            Operand::Single(adding, expr) => match &expr.kind {
                ast::ExprKind::Int(1) => {
                    steps.push(TermStep::Intercept(adding));
                    return;
                }
                ast::ExprKind::Unary {
                    op: ast::UnaryOp::Neg,
                    operand,
                } if matches!(operand.kind, ast::ExprKind::Int(1)) => {
                    steps.push(TermStep::Intercept(!adding));
                    return;
                }
                _ => (adding, self.term(expr)),
            },
        };
        if let Some(term) = term {
            steps.push(if adding {
                TermStep::Add(term)
            } else {
                TermStep::Remove(term)
            });
        }
    }

    /// One term of a formula's right side (section 7.1): a variable, a range, an interaction, a
    /// product, or an expression over variables.
    fn term(&mut self, expr: &ast::Expr) -> Option<Term> {
        use ast::BinaryOp as B;
        use ast::ExprKind as E;
        if let Some(name) = plain_name(expr) {
            return self.var_term(expr, name);
        }
        // `..` does not chain and binds more loosely than `+`, so a second range in one formula
        // is written in brackets, `(z1..z3)`, which is the range itself.
        if let Some(inner) = unbracketed(expr)
            && let E::Binary {
                op: B::Range,
                lhs,
                rhs,
            } = &inner.kind
            && let (Some(a), Some(b)) = (plain_name(lhs), plain_name(rhs))
        {
            return Some(Term {
                text: format!("{a}..{b}"),
                span: expr.span,
                kind: TermKind::Range(a, b),
            });
        }
        match &expr.kind {
            E::Binary { op: B::Range, .. } => {
                let mut operands = Vec::new();
                spine(expr, true, &mut operands);
                let mut steps = Vec::new();
                for operand in operands {
                    self.step_of(operand, &mut steps);
                }
                match steps.pop() {
                    Some(TermStep::Add(term)) if steps.is_empty() => Some(term),
                    _ => None,
                }
            }
            E::Binary {
                op: B::Interact, ..
            } => self.interaction(expr),
            E::Binary { op: B::Mul, .. } => self.product(expr),
            _ => self.term_part(expr, "a term"),
        }
    }

    /// `a:b:c`: the interaction of its parts, each a variable or an expression over variables.
    fn interaction(&mut self, expr: &ast::Expr) -> Option<Term> {
        let mut parts = Vec::new();
        let mut complete = true;
        for part in chain(expr, ast::BinaryOp::Interact) {
            match self.part_of(part, "an interaction") {
                Some(term) => parts.push(term),
                None => complete = false,
            }
        }
        complete.then(|| Term {
            text: written(expr),
            span: expr.span,
            kind: TermKind::Interaction(parts),
        })
    }

    /// `a * b * c`: the product of its parts, each a variable, an interaction or an expression.
    fn product(&mut self, expr: &ast::Expr) -> Option<Term> {
        let mut parts = Vec::new();
        let mut complete = true;
        for part in chain(expr, ast::BinaryOp::Mul) {
            let term = if matches!(
                part.kind,
                ast::ExprKind::Binary {
                    op: ast::BinaryOp::Interact,
                    ..
                }
            ) {
                self.interaction(part)
            } else {
                self.part_of(part, "a product")
            };
            match term {
                Some(term) => parts.push(term),
                None => complete = false,
            }
        }
        complete.then(|| Term {
            text: written(expr),
            span: expr.span,
            kind: TermKind::Product(parts),
        })
    }

    /// A part of an interaction or a product: a variable, or an expression over variables; a
    /// range is refused, since its variables are several terms.
    fn part_of(&mut self, expr: &ast::Expr, of: &str) -> Option<Term> {
        if let Some(name) = plain_name(expr) {
            if self.several_under(&name, expr.span, &format!("part of {of}")) {
                return None;
            }
            return self.var_term(expr, name);
        }
        if let ast::ExprKind::Binary {
            op: ast::BinaryOp::Range,
            ..
        } = &expr.kind
        {
            self.report(
                Diagnostic::error(
                    "Z0401",
                    format!("a range of variables cannot be part of {of}"),
                )
                .primary(expr.span, "a range")
                .help("name the variables one by one: `x1:female + x2:female`"),
            );
            return None;
        }
        self.term_part(expr, &format!("a part of {of}"))
    }

    /// An expression as a term or a part of one: refused when it is a literal, a collection or
    /// any other value that is no column (`what` names the place), else lowered as arithmetic.
    fn term_part(&mut self, expr: &ast::Expr, what: &str) -> Option<Term> {
        use ast::ExprKind as E;
        match &expr.kind {
            E::Int(_) | E::Float(_) => {
                self.report(
                    Diagnostic::error("Z0401", format!("`{}` is not {what}", written(expr)))
                        .primary(expr.span, "a number")
                        .help("`- 1` removes the intercept and `y ~ 1` is the intercept-only model. Inside brackets and calls a number is arithmetic, as in `(x * 2)`"),
                );
                None
            }
            E::Str(_)
            | E::Bool(_)
            | E::Na
            | E::Inf
            | E::List(_)
            | E::Mapping(_)
            | E::Record(_)
            | E::ListFor(_)
            | E::If { .. }
            | E::Case { .. }
            | E::Model(_)
            | E::Dag(_)
            | E::Formula { .. } => {
                let kind = match &expr.kind {
                    E::Str(_) => "text",
                    E::Bool(_) => "a Bool",
                    E::Na => "NA",
                    E::Inf => "Inf",
                    E::List(_) => "a list",
                    E::Mapping(_) => "a mapping",
                    E::Record(_) => "a record",
                    E::Formula { .. } => "a formula",
                    _ => "a block",
                };
                self.report(
                    Diagnostic::error("Z0401", format!("{kind} is not {what}"))
                        .primary(expr.span, "not a term")
                        .help("a term is a variable, a range `x1..x9`, an interaction `a:b`, a product `a * b`, or an expression over variables such as `log(x)` or `x^2`"),
                );
                None
            }
            E::Dot => {
                self.dot_alone(expr.span);
                None
            }
            // `as` outside a model block is the parser's Z0308; nothing to add.
            E::As { .. } => None,
            _ => self.arith_term(expr),
        }
    }

    /// A bare name as a term: a variable of the frame the formula is used with; a binding that
    /// holds a formula is the one name that cannot be meant as a variable (Z0221).
    fn var_term(&mut self, expr: &ast::Expr, name: String) -> Option<Term> {
        // A loop variable holding a `Var` stands for the variable it holds (section 5.2), and
        // a binding holding a `Vars` or `Terms` for the variables or terms it names (section 6,
        // "Names inside a frame's methods"; open decisions #274 and #323): a parameter of a
        // function, a loop variable, or a set made in the script, `let xs = vars(age, tenure)`.
        // Which of a set of the script and a variable of the frame a name means is settled
        // when the statement runs, since the frame's variables are not known before.
        if let Some(id) = self.lookup(&name)
            && matches!(self.bindings[id].ty, Ty::Var | Ty::Vars | Ty::Terms)
        {
            return Some(Term {
                text: written(expr),
                span: expr.span,
                kind: TermKind::Bound(id),
            });
        }
        if let Some(id) = self.lookup(&name)
            && self.bindings[id].ty == Ty::Formula
        {
            self.report(
                Diagnostic::error(
                    "Z0221",
                    format!("`{name}` is a formula, and a formula is not a term of another"),
                )
                .primary(expr.span, "a formula inside a formula")
                .help("`f + x` adds the term `x` to the formula `f`. To join two formulas, write the terms of one after the other"),
            );
            return None;
        }
        Some(Term {
            text: written(expr),
            span: expr.span,
            kind: TermKind::Var(name),
        })
    }

    /// Whether `name` is a binding that holds several variables or terms, refused (Z0401)
    /// where one variable stands: as the outcome of a formula, and as a part of an interaction
    /// or a product, as a range of variables is refused there.
    fn several_under(&mut self, name: &str, span: Span, place: &str) -> bool {
        let Some(id) = self.lookup(name) else {
            return false;
        };
        let what = match self.bindings[id].ty {
            Ty::Vars => "a list of variables",
            Ty::Terms => "a list of terms",
            _ => return false,
        };
        self.report(
            Diagnostic::error(
                "Z0401",
                format!("`{name}` holds {what} and cannot be {place}"),
            )
            .primary(span, what)
            .help(format!(
                "{what} stands in a formula as terms of its own, `y ~ x + {name}`. Name one variable here"
            )),
        );
        true
    }

    /// An expression over variables as a term: lowered with every bare name a variable, it must
    /// give a column or a number; a bracketed sum is W0503.
    fn arith_term(&mut self, expr: &ast::Expr) -> Option<Term> {
        let lowered = self.expr(expr, None);
        if matches!(lowered.kind, ExprKind::Error) {
            return None;
        }
        let (_, element) = unwrap_column(&lowered.ty);
        let gives_a_column = matches!(
            element,
            Ty::Int
                | Ty::Float
                | Ty::Bool
                | Ty::Str
                | Ty::Date
                | Ty::DateTime
                | Ty::Na
                | Ty::Unknown
        );
        if !gives_a_column {
            let found = lowered.ty.clone();
            self.report(
                Diagnostic::error(
                    "Z0401",
                    format!(
                        "`{}` gives {}, not a column, so it cannot be a term",
                        written(expr),
                        found.with_article()
                    ),
                )
                .primary(expr.span, found.with_article())
                .help("a term computes a column of the frame: a variable, `log(x)`, `x^2`, `category(x)`"),
            );
            return None;
        }
        // A term is arithmetic and calls over variables: anything else inside it is a value of
        // the script, which the model's terms have no rule for (open decision #321).
        if let Some(part) = outside_a_term(&lowered) {
            let what = part_in_words(part);
            // A part the checker has refused already carries its own message.
            if !matches!(part.kind, ExprKind::Error) {
                self.report(
                    Diagnostic::error(
                        "Z0401",
                        format!("{what} cannot be part of a term: a term is computed from the variables of the frame"),
                    )
                    .primary(part.span, "not arithmetic over variables")
                    .help("a term is a variable, a range `x1..x9`, an interaction `a:b`, a product `a * b`, or an expression over variables such as `log(x)` or `x^2`. Compute anything else as a variable first, with `add`"),
                );
            }
            return None;
        }
        self.warn_bracketed_sum(expr);
        Some(Term {
            text: written(expr),
            span: expr.span,
            kind: TermKind::Expr(Box::new(lowered)),
        })
    }

    /// W0503 (section 7.2, "Arithmetic"): a bracketed sum is one column in Zeff where R reads
    /// terms, and `(a + b)^2` squares the sum where R gives every two-way interaction.
    fn warn_bracketed_sum(&mut self, expr: &ast::Expr) {
        let (powered, inner) = match &expr.kind {
            ast::ExprKind::Binary {
                op: ast::BinaryOp::Pow,
                lhs,
                ..
            } => match bracketed_sum(lhs) {
                Some(inner) => (true, inner),
                None => return,
            },
            _ => match bracketed_sum(expr) {
                Some(inner) => (false, inner),
                None => return,
            },
        };
        let names: Vec<String> = chain(inner, ast::BinaryOp::Add)
            .into_iter()
            .filter_map(plain_name)
            .collect();
        let all_names = names.len() == chain(inner, ast::BinaryOp::Add).len();
        let (message, help) = if powered {
            (
                format!(
                    "`{}` is a power of the sum `{}`. R reads it as the interactions of its terms",
                    written(expr),
                    written(inner)
                ),
                if all_names && names.len() >= 2 {
                    format!(
                        "`interact([{}], order: 2)` gives every two-way interaction. `{}` writes them out",
                        names.join(", "),
                        {
                            let mut terms = names.clone();
                            for i in 0..names.len() {
                                for j in i + 1..names.len() {
                                    terms.push(format!("{}:{}", names[i], names[j]));
                                }
                            }
                            terms.join(" + ")
                        }
                    )
                } else {
                    "`interact([a, b], order: 2)` gives every two-way interaction. `a + b + a:b` writes them out".to_string()
                },
            )
        } else {
            (
                format!(
                    "`{}` is one column, the sum `{}`. R reads brackets as grouping terms",
                    written(expr),
                    written(inner)
                ),
                format!("write the terms without brackets: `{}`", written(inner)),
            )
        };
        self.report(
            Diagnostic::warning("W0503", message)
                .primary(expr.span, "arithmetic inside brackets")
                .help(help),
        );
    }

    /// Z0321: `.` alone stands for every other column only in the formulas of `learn` and
    /// `tune` (section 7.5, release 1.14).
    fn dot_alone(&mut self, span: Span) {
        self.report(
            Diagnostic::error(
                "Z0321",
                "`.` alone stands for every other column only in the formulas of `learn` and `tune`",
            )
            .primary(span, "`.` outside those formulas")
            .help("name the terms: `y ~ x1..x9`. The formulas of `learn` arrive with release 1.14"),
        );
    }

    fn unary(&mut self, op: ast::UnaryOp, operand: &ast::Expr, span: Span) -> Expr {
        let inner = self.expr(operand, None);
        let inner = self.no_nothing(inner, "negated");
        // A column takes the operator row by row (section 3.7, "Columns and scalars").
        let (column, element) = unwrap_column(&inner.ty);
        let ty = match (op, &element) {
            (_, Ty::Unknown) => Ty::Unknown,
            (ast::UnaryOp::Neg, Ty::Int) => Ty::Int,
            (ast::UnaryOp::Neg, Ty::Float) => Ty::Float,
            (ast::UnaryOp::Neg, Ty::Na) => Ty::Na,
            (ast::UnaryOp::Not, Ty::Bool) => Ty::Bool,
            (ast::UnaryOp::Not, Ty::Na) => Ty::Na,
            (ast::UnaryOp::Neg, other) => {
                let other = other.clone();
                return self.wrong_operands(
                    span,
                    format!("`-` needs a number, but this is {}", other.with_article()),
                    other.with_article(),
                    if other == Ty::Bool {
                        "Bool is not a number. `to(x, Int)` turns true and false into 1 and 0"
                    } else {
                        "only an Int or a Float can be negated"
                    },
                );
            }
            (ast::UnaryOp::Not, other) => {
                let other = other.clone();
                return self.wrong_operands(
                    span,
                    format!("`!` needs a Bool, but this is {}", other.with_article()),
                    other.with_article(),
                    "`!` negates true, false and NA. Compare a number first, as in `!(x > 0)`",
                );
            }
        };
        let ty = if column { Ty::Column(Box::new(ty)) } else { ty };
        Expr {
            ty,
            span,
            kind: ExprKind::Unary {
                op,
                operand: Box::new(inner),
            },
        }
    }

    /// The type an expression will have, read from what is declared and without checking the
    /// expression (so nothing is reported and nothing recorded): the type of a binding; the
    /// declared result of the function a call names, for a namespaced call (`dist.t(...)`), a
    /// call of a name with one home, a qualified call, and a method on a value whose own type
    /// is found the same way. `None` for anything else, and where the declared result depends
    /// on the arguments (`Same`, `Join`). It chooses the home of a name by its first argument.
    fn declared_type(&self, e: &ast::Expr) -> Option<Ty> {
        let result_of = |f: &Registered| {
            Ty::parse(f.spec.returns).filter(|t| !matches!(t, Ty::Unknown | Ty::Any))
        };
        match &e.kind {
            ast::ExprKind::Paren(inner) => self.declared_type(inner),
            ast::ExprKind::Name(path) if path.segments.len() == 1 => self
                .lookup(&path.segments[0].text)
                .map(|id| self.bindings[id].ty.clone())
                .filter(|ty| *ty != Ty::Unknown),
            ast::ExprKind::Method { receiver, name, .. } if name.segments.len() == 1 => {
                let method = name.segments[0].text.as_str();
                if let ast::ExprKind::Name(path) = &receiver.kind
                    && path.segments.len() == 1
                    && NAMESPACES.contains(&path.segments[0].text.as_str())
                {
                    let named = format!("{}.{method}", path.segments[0].text);
                    return match self.registry.named(&named).as_slice() {
                        [one] => result_of(one),
                        _ => None,
                    };
                }
                let on = self.declared_type(receiver)?;
                self.registry
                    .named(method)
                    .into_iter()
                    .find(|f| takes_first(&f.spec, &on))
                    .and_then(result_of)
            }
            ast::ExprKind::Call { callee, .. } => match callee.segments.as_slice() {
                [name] => match self.registry.named(&name.text).as_slice() {
                    [one] => result_of(one),
                    _ => None,
                },
                [package, name] => self
                    .registry
                    .function(&package.text, &name.text)
                    .and_then(result_of),
                _ => None,
            },
            _ => None,
        }
    }

    fn binary(
        &mut self,
        op: ast::BinaryOp,
        lhs: &ast::Expr,
        rhs: &ast::Expr,
        span: Span,
        expected: Option<&Ty>,
    ) -> Expr {
        if op == ast::BinaryOp::Range
            && accepts_vars(expected)
            && let Some(range) = variable_range(lhs, rhs)
        {
            return Expr {
                ty: Ty::Vars,
                span,
                kind: ExprKind::Vars(vec![range]),
            };
        }
        use ast::BinaryOp as B;
        if op == B::Interact {
            let (label, help) = if self.formula_depth > 0 {
                (
                    "inside brackets or a call, where operators are arithmetic",
                    "inside brackets and function calls a formula's operators compute columns. Write the interaction as a term of its own: `y ~ a:b`",
                )
            } else {
                (
                    "not in a formula",
                    "write `a:b` inside a formula or a `fe:` argument. Multiplication is `*`",
                )
            };
            self.report(
                Diagnostic::error("Z0306", "`:` is an interaction and belongs in a formula")
                    .primary(span, label)
                    .help(help),
            );
            return Expr::error(span);
        }
        let _ = expected;
        // A chained comparison or range (`a < b < c`, `1..2..3`) is the parser's Z0314; the
        // checker adds nothing to it.
        let comparison = |o: B| matches!(o, B::Eq | B::Ne | B::Lt | B::Le | B::Gt | B::Ge);
        let chained = |e: &ast::Expr| {
            matches!(&e.kind, ast::ExprKind::Binary { op: inner, .. }
                if (comparison(*inner) && comparison(op)) || (*inner == B::Range && op == B::Range))
        };
        if chained(lhs) || chained(rhs) {
            return Expr::error(span);
        }
        // `x == NA` and `x != NA` with the literal `NA` (section 4.1, the row "Testing"): a
        // comparison with `NA` is `NA` whatever `x` holds, so the test the script means is
        // `is_missing`. Refused here, where the literal is still in sight; a value that turns
        // out to be `NA` when the script runs compares as section 4.1 says.
        if matches!(op, B::Eq | B::Ne) {
            fn literal_na(e: &ast::Expr) -> bool {
                match &e.kind {
                    ast::ExprKind::Paren(inner) => literal_na(inner),
                    ast::ExprKind::Na => true,
                    _ => false,
                }
            }
            let at = match (literal_na(lhs), literal_na(rhs)) {
                (_, true) => Some((rhs, lhs)),
                (true, false) => Some((lhs, rhs)),
                (false, false) => None,
            };
            if let Some((na, other)) = at {
                // The other side as the help writes it: without the brackets around it.
                fn bare(e: &ast::Expr) -> &ast::Expr {
                    match &e.kind {
                        ast::ExprKind::Paren(inner) => bare(inner),
                        _ => e,
                    }
                }
                let sign = if op == B::Eq { "==" } else { "!=" };
                let help = if literal_na(other) {
                    "both sides are the literal `NA`. `is_missing(x)` tests whether a value is missing".to_string()
                } else {
                    format!(
                        "write `{}is_missing({})`. `NA` stands for a value that is not known, so nothing is known to equal it",
                        if op == B::Eq { "" } else { "!" },
                        written(bare(other))
                    )
                };
                self.report(
                    Diagnostic::error(
                        "Z0226",
                        format!(
                            "`{sign} NA` is never true: a comparison with `NA` gives `NA`, not true or false"
                        ),
                    )
                    .primary(na.span, "the literal `NA`")
                    .help(help),
                );
                return Expr::error(span);
            }
        }
        if op == B::Range
            && let Some(name) = leftmost_name(lhs)
            && let Some(id) = self.lookup(&name)
            && self.bindings[id].ty == Ty::Formula
        {
            // `f + x1..x9` parses as `(f + x1)..x9`: the formula at the far left takes the
            // operands after it as its steps.
            let whole = ast::Expr {
                kind: ast::ExprKind::Binary {
                    op,
                    lhs: Box::new(lhs.clone()),
                    rhs: Box::new(rhs.clone()),
                },
                span,
            };
            let mut operands = Vec::new();
            spine(&whole, true, &mut operands);
            operands.remove(0);
            let formula = Expr {
                ty: Ty::Formula,
                span: lhs.span,
                kind: ExprKind::Binding(id),
            };
            self.formula_depth += 1;
            let mut steps = Vec::new();
            for operand in operands {
                self.step_of(operand, &mut steps);
            }
            self.formula_depth -= 1;
            return Expr {
                ty: Ty::Formula,
                span,
                kind: ExprKind::FormulaSteps {
                    formula: Box::new(formula),
                    steps,
                },
            };
        }
        let left = self.expr(lhs, None);
        if left.ty == Ty::Formula && !comparison(op) {
            return self.formula_operator(op, left, rhs, span);
        }
        let left = self.no_nothing(left, "used in an expression");
        let right = self.expr(rhs, None);
        if right.ty == Ty::Formula && !comparison(op) {
            self.report(
                Diagnostic::error(
                    "Z0221",
                    format!("`{}` with a formula puts the formula first: `f + terms`", op.symbol()),
                )
                .primary(right.span, "a formula on the right")
                .help("`f + x` adds a term to the formula `f` and `f - x` removes one. Nothing else combines with a formula"),
            );
            return Expr::error(span);
        }
        let right = self.no_nothing(right, "used in an expression");
        // Columns take the operator row by row; the rules below apply to their element types,
        // and the result is a column when either side is one.
        let (left_column, left_ty) = unwrap_column(&left.ty);
        let (right_column, right_ty) = unwrap_column(&right.ty);
        let column = left_column || right_column;
        if column && op == B::Range {
            return self.wrong_operands(
                span,
                "`..` needs two Ints, not a column".to_string(),
                "a column".to_string(),
                "a range runs from one whole number to another: `2..5`",
            );
        }
        if left_ty == Ty::Unknown || right_ty == Ty::Unknown {
            let ty = if column {
                Ty::Column(Box::new(if comparison_or_logic(op) {
                    Ty::Bool
                } else {
                    Ty::Unknown
                }))
            } else {
                Ty::Unknown
            };
            return Expr {
                ty,
                span,
                kind: ExprKind::Binary {
                    op,
                    lhs: Box::new(left),
                    rhs: Box::new(right),
                },
            };
        }
        let (left, right) = (
            Expr {
                ty: left_ty,
                ..left
            },
            Expr {
                ty: right_ty,
                ..right
            },
        );
        if op == B::Range {
            if !is_int_like(&left.ty) || !is_int_like(&right.ty) {
                let found = if !is_int_like(&left.ty) {
                    &left.ty
                } else {
                    &right.ty
                }
                .clone();
                return self.wrong_operands(
                    span,
                    format!(
                        "`..` needs two Ints, but one end is {}",
                        found.with_article()
                    ),
                    found.with_article(),
                    "a range runs from one whole number to another: `2..5`",
                );
            }
            return Expr {
                ty: Ty::Range,
                span,
                kind: ExprKind::Range {
                    start: Box::new(left),
                    end: Box::new(right),
                },
            };
        }
        let symbol = op.symbol();
        let ty = match op {
            B::And | B::Or => {
                if !is_bool_like(&left.ty) || !is_bool_like(&right.ty) {
                    let found = if !is_bool_like(&left.ty) {
                        &left.ty
                    } else {
                        &right.ty
                    }
                    .clone();
                    return self.wrong_operands(
                        span,
                        format!(
                            "`{symbol}` needs two Bools, but one side is {}",
                            found.with_article()
                        ),
                        found.with_article(),
                        "`&&` and `||` combine comparisons, as in `age > 18 && female`",
                    );
                }
                Ty::Bool
            }
            B::Eq | B::Ne | B::Lt | B::Le | B::Gt | B::Ge => {
                if is_compound(&left.ty) || is_compound(&right.ty) {
                    let found = if is_compound(&left.ty) {
                        &left.ty
                    } else {
                        &right.ty
                    }
                    .clone();
                    self.report(
                        Diagnostic::error("Z0208", format!("`{symbol}` is not defined for {}", found.with_article()))
                            .primary(span, "compared here")
                            .help(if found == Ty::Dag {
                                "comparison is for single values: numbers, text, Bool, dates and NA. `equal(g, h)` says whether two graphs are the same graph"
                            } else {
                                "comparison is for single values: numbers, text, Bool, dates and NA. Compare the items of a list one by one"
                            }),
                    );
                    return Expr::error(span);
                }
                let same = match (&left.ty, &right.ty) {
                    (Ty::Na, _) | (_, Ty::Na) => true,
                    (a, b) if is_number(a) && is_number(b) => true,
                    (Ty::Str, Ty::Str) | (Ty::Bool, Ty::Bool) => true,
                    (Ty::Date, Ty::Date) | (Ty::DateTime, Ty::DateTime) => true,
                    // A word (a parameter `effect: d | g` inside a function) compares with text
                    // by its spelling, as a category compares with text by its label.
                    (Ty::Words(_), Ty::Str)
                    | (Ty::Str, Ty::Words(_))
                    | (Ty::Words(_), Ty::Words(_)) => true,
                    _ => false,
                };
                // A word parameter compared with a text that is none of its words (section
                // 3.7, "Words and types"; open decision #344): the comparison would never be
                // true, and a misspelt word sent every call to the other branch in silence.
                if matches!(op, B::Eq | B::Ne) {
                    for (word, text) in [(&left, &right), (&right, &left)] {
                        if let (Ty::Words(words), ExprKind::Str(written)) = (&word.ty, &text.kind)
                            && !words.contains(written)
                        {
                            let asked = match &word.kind {
                                ExprKind::Binding(id) => {
                                    format!("`{}`", self.bindings[*id].name)
                                }
                                _ => "the word".to_string(),
                            };
                            let mut d = Diagnostic::error(
                                "Z0403",
                                format!(
                                    "expected one of {}, found \"{written}\"",
                                    words.join(", ")
                                ),
                            )
                            .primary(text.span, format!("not a word of {asked}"));
                            d = match did_you_mean(written, words.iter().map(String::as_str)) {
                                Some(near) => d.help(format!("did you mean \"{near}\"?")),
                                None => d.help(format!(
                                    "{asked} is always one of its words, so this is never true. Compare it with one of them in quotes, as in `== \"{}\"`",
                                    words[0]
                                )),
                            };
                            self.report(d);
                            return Expr::error(span);
                        }
                    }
                }
                if !same {
                    // A Date never compares with text (section 3.7, "Comparison"): Z0210, with
                    // the conversion to write.
                    let is_time = |t: &Ty| matches!(t, Ty::Date | Ty::DateTime);
                    if (is_time(&left.ty) && right.ty == Ty::Str)
                        || (is_time(&right.ty) && left.ty == Ty::Str)
                    {
                        let (date, text) = if is_time(&left.ty) {
                            (&left, &right)
                        } else {
                            (&right, &left)
                        };
                        self.report(
                            Diagnostic::error(
                                "Z0210",
                                format!("`{symbol}` compares {} with text", date.ty.with_article()),
                            )
                            .primary(text.span, "text, not a date")
                            .help("write the text as a date: `to(\"2020-01-01\", Date)`, or `date(\"2020-01-01\")` from the `time` package"),
                        );
                        return Expr::error(span);
                    }
                    let (l, r) = (left.ty.clone(), right.ty.clone());
                    // Inside a restriction over the terms of a fit, text beside a number is a
                    // term's name written in quotes: a term is written bare, or in backticks
                    // when it is not a plain name (`rank=Associate`).
                    if self.term_depth > 0
                        && let Some((text, at)) =
                            [&left, &right]
                                .into_iter()
                                .find_map(|side| match &side.kind {
                                    ExprKind::Str(text) => Some((text.clone(), side.span)),
                                    _ => None,
                                })
                    {
                        self.report(
                            Diagnostic::error(
                                "Z0221",
                                format!("`{symbol}` compares values of one type, but these are {} and {}", l.with_article(), r.with_article()),
                            )
                            .primary(at, "text, not a term of the fit")
                            .help(if is_plain_name(&text) {
                                format!("a term is written bare, not in quotes: `{text}`. `coef()` lists the names")
                            } else {
                                format!("a term is written in backticks, not in quotes: `` `{text}` ``. `coef()` lists the names")
                            }),
                        );
                        return Expr::error(span);
                    }
                    return self.wrong_operands(
                        span,
                        format!("`{symbol}` compares values of one type, but these are {} and {}", l.with_article(), r.with_article()),
                        "different types".to_string(),
                        "Int and Float compare as numbers. Text compares with text and Bool with Bool",
                    );
                }
                if matches!(op, B::Lt | B::Le | B::Gt | B::Ge)
                    && (left.ty == Ty::Bool || right.ty == Ty::Bool)
                    && !(left.ty == Ty::Bool && right.ty == Ty::Bool)
                {
                    return self.wrong_operands(
                        span,
                        format!("`{symbol}` compares a Bool only with a Bool"),
                        "a Bool beside a number".to_string(),
                        "false sorts before true. To count, `to(x, Int)` turns true into 1",
                    );
                }
                Ty::Bool
            }
            B::Add | B::Sub | B::Mul | B::Div | B::Pow => {
                // Dates (section 3.7, "Dates"): `Date - Date` is Int days and nothing else
                // computes on a date, each refusal naming the function that does what was meant.
                let is_time = |t: &Ty| matches!(t, Ty::Date | Ty::DateTime);
                if is_time(&left.ty) || is_time(&right.ty) {
                    let dated = if is_time(&left.ty) {
                        &left.ty
                    } else {
                        &right.ty
                    }
                    .clone();
                    let other = if is_time(&left.ty) {
                        &right.ty
                    } else {
                        &left.ty
                    }
                    .clone();
                    return match (op, &dated, &other) {
                        (B::Sub, Ty::Date, Ty::Date | Ty::Na) => self.finish_binary(
                            op,
                            Ty::Int,
                            left,
                            right,
                            span,
                            column,
                            left_column,
                            right_column,
                        ),
                        (B::Sub, Ty::DateTime, Ty::DateTime | Ty::Na) => self.wrong_operands(
                            span,
                            "`-` between two DateTimes is not defined in 1.0".to_string(),
                            "two DateTimes".to_string(),
                            "`time_between(start, end, unit: hour)` counts the whole hours between two times, and `unit:` takes seconds to years. A Duration type comes after 1.0",
                        ),
                        (B::Add | B::Sub, _, o) if is_number(o) && *o != Ty::Na => self.wrong_operands(
                            span,
                            format!("`{symbol}` does not apply to {} and a number", dated.with_article()),
                            "a date beside a number".to_string(),
                            "`add_time(d, n)` moves a date by n days, and by weeks, months or years with `unit:`. `Date - Date` gives the days between two dates",
                        ),
                        _ => self.wrong_operands(
                            span,
                            format!("`{symbol}` needs numbers, but one side is {}", dated.with_article()),
                            dated.with_article(),
                            "the arithmetic of dates is `Date - Date`, which gives days, `add_time` and `time_between`",
                        ),
                    };
                }
                if left.ty == Ty::Str || right.ty == Ty::Str {
                    self.report(
                        Diagnostic::error("Z0215", format!("`{symbol}` does not apply to text"))
                            .primary(span, "text in arithmetic")
                            .help("`join` puts texts together and `format` builds text from values. A number in text converts with `to(x, Float)`"),
                    );
                    return Expr::error(span);
                }
                if !is_number(&left.ty) || !is_number(&right.ty) {
                    let found = if !is_number(&left.ty) {
                        &left.ty
                    } else {
                        &right.ty
                    }
                    .clone();
                    let help = if found == Ty::Bool {
                        "Bool is not a number. `to(x, Int)` turns true and false into 1 and 0"
                    } else {
                        "arithmetic takes Ints and Floats"
                    };
                    return self.wrong_operands(
                        span,
                        format!(
                            "`{symbol}` needs numbers, but one side is {}",
                            found.with_article()
                        ),
                        found.with_article(),
                        help,
                    );
                }
                match op {
                    B::Div | B::Pow => Ty::Float,
                    _ => match (&left.ty, &right.ty) {
                        (Ty::Float, _) | (_, Ty::Float) => Ty::Float,
                        (Ty::Na, Ty::Na) => Ty::Na,
                        _ => Ty::Int,
                    },
                }
            }
            B::Interact | B::Range => unreachable!("handled above"),
        };
        self.finish_binary(op, ty, left, right, span, column, left_column, right_column)
    }

    /// The expression of a binary operator whose element type `ty` is settled: a column when
    /// either side is one, each side's type wrapped back as it was given.
    #[allow(clippy::too_many_arguments)]
    fn finish_binary(
        &mut self,
        op: ast::BinaryOp,
        ty: Ty,
        left: Expr,
        right: Expr,
        span: Span,
        column: bool,
        left_column: bool,
        right_column: bool,
    ) -> Expr {
        let ty = if column { Ty::Column(Box::new(ty)) } else { ty };
        let (left, right) = (
            Expr {
                ty: if left_column {
                    Ty::Column(Box::new(left.ty.clone()))
                } else {
                    left.ty.clone()
                },
                ..left
            },
            Expr {
                ty: if right_column {
                    Ty::Column(Box::new(right.ty.clone()))
                } else {
                    right.ty.clone()
                },
                ..right
            },
        );
        Expr {
            ty,
            span,
            kind: ExprKind::Binary {
                op,
                lhs: Box::new(left),
                rhs: Box::new(right),
            },
        }
    }

    /// `xs[i]`, `xs[a..b]` or `m[k]` (section 3.7, "Indexing" and "Mappings").
    fn index(&mut self, receiver: &ast::Expr, index: &ast::Expr, span: Span) -> Expr {
        // A formula has no form for an index (section 7.1). Inside one a bare name is a variable
        // of the frame, so `xs[1]` would be read as one row of a column called `xs`, a value
        // the model's terms have no rule for (open decision #321: it ended in an internal
        // error). Refused here, whatever is indexed and wherever in the term.
        if self.formula_depth > 0 {
            let term = format!("{}[{}]", written(receiver), written(index));
            let (message, label, help) = if self.effects_depth > 0 {
                (
                    format!("`fe:` takes no `[ ]`: `{term}` cannot be a fixed effect"),
                    "an index inside `fe:`",
                    "name the variable itself, as in `fe: firm`. To fit a model for each variable of a set, loop over it: `for x in xs { d.reg(y ~ z, fe: x) }`",
                )
            } else {
                (
                    format!("a formula takes no `[ ]`: `{term}` cannot be a term or a part of one"),
                    "an index inside a formula",
                    "name the variable itself, as in `y ~ age`. To fit a model for each variable of a set, loop over it: `for x in xs { d.reg(y ~ x) }`",
                )
            };
            self.report(
                Diagnostic::error("Z0221", message)
                    .primary(span, label)
                    .help(help),
            );
            return Expr::error(span);
        }
        // A range is indexed as the list of its items is, from its ends.
        let target = self.expr_keeping(receiver, None);
        let target = self.no_nothing(target, "indexed");
        let target_ty = match &target.ty {
            Ty::Range => Ty::List(Box::new(Ty::Int)),
            other => other.clone(),
        };
        match target_ty {
            Ty::Unknown => {
                let i = self.expr(index, None);
                Expr {
                    ty: Ty::Unknown,
                    span,
                    kind: ExprKind::Index {
                        receiver: Box::new(target),
                        index: Box::new(i),
                    },
                }
            }
            Ty::List(item) => {
                if let ast::ExprKind::Binary {
                    op: ast::BinaryOp::Range,
                    lhs,
                    rhs,
                } = &index.kind
                {
                    let start = self.expr(lhs, Some(&Ty::Int));
                    let end = self.expr(rhs, Some(&Ty::Int));
                    for bound in [&start, &end] {
                        if !is_int_like(&bound.ty) {
                            let found = bound.ty.clone();
                            return self.wrong_operands(
                                bound.span,
                                format!(
                                    "a sub-list's bounds are Ints, but this is {}",
                                    found.with_article()
                                ),
                                found.with_article(),
                                "write `xs[2..4]` for the items from 2 to 4",
                            );
                        }
                    }
                    return Expr {
                        ty: Ty::List(item),
                        span,
                        kind: ExprKind::Slice {
                            receiver: Box::new(target),
                            start: Box::new(start),
                            end: Box::new(end),
                        },
                    };
                }
                let i = self.expr(index, Some(&Ty::Int));
                if !is_int_like(&i.ty) {
                    let found = i.ty.clone();
                    return self.wrong_operands(
                        i.span,
                        format!(
                            "a list is indexed by an Int, but this is {}",
                            found.with_article()
                        ),
                        found.with_article(),
                        "positions count from 1: `xs[1]` is the first item",
                    );
                }
                Expr {
                    ty: one_item(&item),
                    span,
                    kind: ExprKind::Index {
                        receiver: Box::new(target),
                        index: Box::new(i),
                    },
                }
            }
            // `x[i]` of a column: the value of one row, from 1 (open decision #168; release
            // 0.9.0, step 32a). A stretch of rows is not a column's to give: `head` and
            // `where` keep rows of a frame, and `to(x, List)[a..b]` is a sub-list.
            Ty::Column(item) => {
                if let ast::ExprKind::Binary {
                    op: ast::BinaryOp::Range,
                    ..
                } = &index.kind
                {
                    return self.wrong_operands(
                        index.span,
                        "a column is indexed by one position. A range of rows is not taken from it"
                            .to_string(),
                        "a range".to_string(),
                        "`x[1]` is the value of the first row. `to(x, List)[2..4]` is the list of the values of rows 2 to 4, and `head` and `where` keep rows of the frame",
                    );
                }
                let i = self.expr(index, Some(&Ty::Int));
                if !is_int_like(&i.ty) {
                    let found = i.ty.clone();
                    return self.wrong_operands(
                        i.span,
                        format!(
                            "a column is indexed by an Int, but this is {}",
                            found.with_article()
                        ),
                        found.with_article(),
                        "positions count from 1: `x[1]` is the value of the first row",
                    );
                }
                Expr {
                    ty: *item,
                    span,
                    kind: ExprKind::Index {
                        receiver: Box::new(target),
                        index: Box::new(i),
                    },
                }
            }
            Ty::Mapping(key, value) => {
                let k = self.expr(index, Some(&key));
                if !key.accepts(&k.ty) {
                    let (found, wanted) = (k.ty.clone(), (*key).clone());
                    return self.wrong_operands(
                        k.span,
                        format!(
                            "this mapping's keys are {}, but this is {}",
                            wanted.with_article(),
                            found.with_article()
                        ),
                        found.with_article(),
                        "look a mapping up by a key of its own type",
                    );
                }
                Expr {
                    ty: *value,
                    span,
                    kind: ExprKind::Index {
                        receiver: Box::new(target),
                        index: Box::new(k),
                    },
                }
            }
            // `wages["lwage"]`: a column as a value; its type is known when the statement runs
            // (the schema pass of `zeff check` arrives with 0.6.0).
            Ty::Frame => {
                if let ast::ExprKind::Name(path) = &index.kind
                    && path.segments.len() == 1
                    && self.lookup(&path.segments[0].text).is_none()
                {
                    let written = &path.segments[0].text;
                    return self.wrong_operands(
                        index.span,
                        format!("a frame's column is named in quotes: `[\"{written}\"]`"),
                        "a bare name".to_string(),
                        "inside a frame method the bare name names the column. Between brackets it is text",
                    );
                }
                let name = self.expr(index, Some(&Ty::Str));
                if !matches!(name.ty, Ty::Str | Ty::Unknown) {
                    let found = name.ty.clone();
                    return self.wrong_operands(
                        name.span,
                        format!("a frame's column is named in quotes, but this is {}", found.with_article()),
                        found.with_article(),
                        "write `wages[\"lwage\"]`. Inside a frame method, the bare name `lwage` names the column",
                    );
                }
                Expr {
                    ty: Ty::Column(Box::new(Ty::Unknown)),
                    span,
                    kind: ExprKind::Index {
                        receiver: Box::new(target),
                        index: Box::new(name),
                    },
                }
            }
            // A table is what a result prints: its numbers are read from the result itself.
            Ty::Table => self.wrong_operands(
                span,
                "`[ ]` indexes a list or a mapping, not a Table".to_string(),
                "a Table".to_string(),
                "a table is printed, not indexed: `.estimates()` gives a result's estimates and intervals as a frame, and `.ci(term)` the two ends of one term's interval as a list",
            ),
            other => self.wrong_operands(
                span,
                format!(
                    "`[ ]` indexes a list or a mapping, not {}",
                    other.with_article()
                ),
                other.with_article(),
                "`xs[2]` takes the second item of a list. `m[k]` looks a key up in a mapping",
            ),
        }
    }

    /// `r.name` on a record (Z0209 for a missing field, Z0213 on anything else).
    /// Whether an expression is a chain of fields, `f.d` or `f.inner.e`, read from a bare name
    /// that is a binding holding a record.
    fn field_of_a_record(&self, expr: &ast::Expr) -> bool {
        match &expr.kind {
            ast::ExprKind::Field { receiver, .. } => match &receiver.kind {
                ast::ExprKind::Name(path) if path.segments.len() == 1 => {
                    self.lookup(&path.segments[0].text).is_some_and(|id| {
                        matches!(self.bindings[id].ty, Ty::Record(_) | Ty::AnyRecord)
                    })
                }
                ast::ExprKind::Field { .. } => self.field_of_a_record(receiver),
                _ => false,
            },
            _ => false,
        }
    }

    fn field(&mut self, receiver: &ast::Expr, name: &ast::Ident, span: Span) -> Expr {
        let target = self.expr(receiver, None);
        let target = self.no_nothing(target, "read as a record");
        match &target.ty {
            Ty::Unknown | Ty::AnyRecord => {
                if let (Ty::AnyRecord, ExprKind::Binding(id), Some(function)) =
                    (&target.ty, &target.kind, self.current_function)
                    && self.bindings[*id].kind == BindingKind::Parameter
                {
                    self.record_reads
                        .push((function, *id, name.text.clone(), name.span));
                }
                Expr {
                    ty: Ty::Unknown,
                    span,
                    kind: ExprKind::Field {
                        receiver: Box::new(target),
                        name: name.text.clone(),
                    },
                }
            }
            Ty::Record(fields) => match fields.iter().find(|(n, _)| *n == name.text) {
                Some((_, ty)) => Expr {
                    ty: ty.clone(),
                    span,
                    kind: ExprKind::Field {
                        receiver: Box::new(target),
                        name: name.text.clone(),
                    },
                },
                None => {
                    let names: Vec<&str> = fields.iter().map(|(n, _)| n.as_str()).collect();
                    let mut d = Diagnostic::error(
                        "Z0209",
                        format!("the record has no field `{}`", name.text),
                    )
                    .primary(name.span, format!("its fields are {}", names.join(", ")));
                    if let Some(near) = did_you_mean(&name.text, names.iter().copied()) {
                        d = d.help(format!("did you mean `{near}`?"));
                    }
                    self.report(d);
                    Expr::error(span)
                }
            },
            other => {
                let other = other.clone();
                // A frame whose variables are known and hold the name: the script reads a
                // column, and no method is missing its parentheses (open decision #338).
                // Where the variables are known and do not hold it, only a method can be meant.
                let holds = (other == Ty::Frame)
                    .then(|| self.schema_of(&target))
                    .flatten()
                    .map(|schema| schema.columns.iter().any(|(n, _)| *n == name.text));
                let help = match holds {
                    Some(true) => variable_help(&name.text),
                    Some(false) => format!("a method call has parentheses: `.{}()`", name.text),
                    None => result_field_help(&other, &name.text),
                };
                self.report(
                    Diagnostic::error(
                        "Z0213",
                        format!(
                            "`.{}` reads a record field, but this is {}",
                            name.text,
                            other.with_article()
                        ),
                    )
                    .primary(span, other.with_article())
                    .help(help),
                );
                Expr::error(span)
            }
        }
    }

    /// `[k => v, ...]`: one key type, one value type, keys unique (section 3.7, "Mappings").
    fn mapping(
        &mut self,
        entries: &[(ast::Expr, ast::Expr)],
        span: Span,
        expected: Option<&Ty>,
    ) -> Expr {
        // `Mapping<Any, Any>` expects a mapping of any kinds: `Any` is no expectation for the
        // entries, whose own types are then joined.
        let not_any = |t: &Ty| (!matches!(t, Ty::Any)).then(|| t.clone());
        let (want_key, want_value) = match expected {
            Some(Ty::Mapping(k, v)) => (not_any(k), not_any(v)),
            _ => (None, None),
        };
        let mut lowered = Vec::with_capacity(entries.len());
        let mut key_ty: Option<Ty> = want_key.clone();
        let mut value_ty: Option<Ty> = want_value.clone();
        for (key, value) in entries {
            let k = self.expr(key, want_key.as_ref());
            let k = self.no_nothing(k, "used as a key");
            let v = self.expr(value, want_value.as_ref());
            let v = self.no_nothing(v, "put in a mapping");
            for (so_far, ty, what) in [(&mut key_ty, &k.ty, "key"), (&mut value_ty, &v.ty, "value")]
            {
                *so_far = match so_far.take() {
                    None => Some(ty.clone()),
                    Some(t) => match Ty::join(&t, ty) {
                        Some(joined) => Some(joined),
                        None => {
                            self.report(
                                Diagnostic::error(
                                    "Z0214",
                                    format!(
                                        "a mapping has one {what} type: this one has {} and {}",
                                        t.with_article(),
                                        ty.with_article()
                                    ),
                                )
                                .primary(
                                    if what == "key" { k.span } else { v.span },
                                    ty.with_article(),
                                )
                                .help("give every entry the same kinds of key and value"),
                            );
                            Some(Ty::Unknown)
                        }
                    },
                };
            }
            // Z0222 (provisional, open decision #46): a key written twice.
            if let Some((earlier, _)) = lowered
                .iter()
                .find(|(e, _): &&(Expr, Expr)| same_literal(&e.kind, &k.kind))
            {
                let earlier: &Expr = earlier;
                self.report(
                    Diagnostic::error(
                        "Z0222",
                        "a mapping's keys are unique, but this key is written twice",
                    )
                    .primary(k.span, "the second time")
                    .secondary(earlier.span, "the first time")
                    .help("keep one entry for the key"),
                );
                return Expr::error(span);
            }
            lowered.push((k, v));
        }
        let ty = match (key_ty, value_ty) {
            (Some(k), Some(v)) => Ty::Mapping(Box::new(k), Box::new(v)),
            _ => Ty::Unknown,
        };
        Expr {
            ty,
            span,
            kind: ExprKind::Mapping(lowered),
        }
    }

    /// A record literal (section 3.4, `field`): named fields and spreads, `..r`, which copy the
    /// fields of a record. The type keeps the order written; a field written out overrides one a
    /// spread supplies, wherever it stands (section 3.7, "Arguments"); a field written twice, or
    /// supplied by two spreads, is Z0222.
    fn record(&mut self, fields: &[ast::RecordField], span: Span) -> Expr {
        self.record_depth += 1;
        let mut lowered = Vec::new();
        // The fields in order: name, type, whether written out (not from a spread), its span.
        let mut types: Vec<(String, Ty, bool, Span)> = Vec::new();
        for field in fields {
            match field {
                ast::RecordField::Named { name, value } => {
                    let e = self.expr(value, None);
                    let e = self.no_nothing(e, "put in a record");
                    match types.iter_mut().find(|(n, _, _, _)| *n == name.text) {
                        Some((_, _, written, _)) if *written => {
                            self.report(
                                Diagnostic::error(
                                    "Z0222",
                                    format!("a record's field names are unique, but `{}` is written twice", name.text),
                                )
                                .primary(name.span, "the second time")
                                .help("keep one of them"),
                            );
                        }
                        // Written out, it overrides the spread's field in that field's place.
                        Some(slot) => {
                            slot.1 = e.ty.clone();
                            slot.2 = true;
                            slot.3 = name.span;
                        }
                        None => types.push((name.text.clone(), e.ty.clone(), true, name.span)),
                    }
                    lowered.push(RecordField::Named(name.text.clone(), e));
                }
                ast::RecordField::Spread(e) => {
                    let spread = self.expr(e, None);
                    let spread = self.no_nothing(spread, "spread");
                    let Ty::Record(spread_fields) = &spread.ty else {
                        if spread.ty != Ty::Unknown {
                            self.spread_not_a_record(&spread);
                        }
                        continue;
                    };
                    for (n, ty) in spread_fields {
                        match types.iter().find(|(name, _, _, _)| name == n) {
                            // A field written out before the spread keeps its value.
                            Some((_, _, true, _)) => {}
                            Some(_) => self.report(
                                Diagnostic::error(
                                    "Z0222",
                                    format!("a record's field names are unique, but `{n}` comes from two spreads"),
                                )
                                .primary(spread.span, format!("supplies `{n}` again"))
                                .help(format!("write `{n}:` out to say which value is meant, or spread one record only")),
                            ),
                            None => types.push((n.clone(), ty.clone(), false, spread.span)),
                        }
                    }
                    lowered.push(RecordField::Spread(spread));
                }
            }
        }
        self.record_depth -= 1;
        Expr {
            ty: Ty::Record(types.into_iter().map(|(n, ty, _, _)| (n, ty)).collect()),
            span,
            kind: ExprKind::Record(lowered),
        }
    }

    /// `attempt(expr)` (section 5.4; catalogue row 424): one expression, whose type is the
    /// result's; a failure becomes a `Failed` value when the statement runs.
    fn attempt(
        &mut self,
        args: &[ast::Arg],
        callee_span: Span,
        span: Span,
        expected: Option<&Ty>,
    ) -> Expr {
        let positional: Vec<&ast::Expr> = args
            .iter()
            .filter_map(|a| match a {
                ast::Arg::Positional(e) => Some(e),
                _ => None,
            })
            .collect();
        if positional.len() != 1 || positional.len() != args.len() {
            let code = if args.is_empty() { "Z0406" } else { "Z0407" };
            let message = if args.is_empty() {
                "`attempt` needs `expr`".to_string()
            } else {
                "`attempt` takes one expression and no options".to_string()
            };
            self.report(
                Diagnostic::error(code, message)
                    .primary(callee_span, "usage: `attempt(expr)`")
                    .help("write the expression that may fail inside the parentheses: `attempt(d.reg(y ~ x))`"),
            );
            return Expr::error(span);
        }
        let inner = self.expr(positional[0], expected);
        // `attempt(error("..."))` (open decision #170; release 0.9.0, step 33b): `error` gives
        // no value because it never comes back, which is the very thing `attempt` is for; the
        // result is the failed value that holds its message. Anything else that gives
        // nothing, a `print` or an `if` without `else`, is still refused.
        let raises = matches!(
            &inner.kind,
            ExprKind::Call(call) if call.package == "core" && call.name == "error"
        );
        let inner = if raises {
            Expr {
                ty: Ty::Unknown,
                ..inner
            }
        } else {
            self.no_nothing(inner, "run by `attempt`")
        };
        Expr {
            ty: inner.ty.clone(),
            span,
            kind: ExprKind::Attempt(Box::new(inner)),
        }
    }

    /// `timer(expr)` (catalogue row 64; release 0.9.0, step 16): one expression, whose value
    /// and type are the result's; the time it takes is noted when the statement runs. It reads
    /// the clock, so a function may not call it (section 3.7, "Effects"; Z0110). Unlike
    /// `attempt`, it may time an expression that gives nothing, such as an `export`.
    fn timer(
        &mut self,
        args: &[ast::Arg],
        callee_span: Span,
        span: Span,
        expected: Option<&Ty>,
    ) -> Expr {
        if let Some(id) = self.current_function {
            let function = self.signatures[id].name.clone();
            self.report(
                Diagnostic::error(
                    "Z0110",
                    format!("`timer` is allowed only in a script, not inside the function `{function}`"),
                )
                .primary(callee_span, "reads or writes outside the arguments")
                .help("a function's result depends on its arguments alone, so it may be cached. Time the call of the function in the script: `timer(f(x))`"),
            );
            return Expr::error(span);
        }
        let positional: Vec<&ast::Expr> = args
            .iter()
            .filter_map(|a| match a {
                ast::Arg::Positional(e) => Some(e),
                _ => None,
            })
            .collect();
        if positional.len() != 1 || positional.len() != args.len() {
            let code = if args.is_empty() { "Z0406" } else { "Z0407" };
            let message = if args.is_empty() {
                "`timer` needs `expr`".to_string()
            } else {
                "`timer` takes one expression and no options".to_string()
            };
            self.report(
                Diagnostic::error(code, message)
                    .primary(callee_span, "usage: `timer(expr)`")
                    .help("write the expression to time inside the parentheses: `timer(d.reg(y ~ x))`"),
            );
            return Expr::error(span);
        }
        let inner = self.expr(positional[0], expected);
        Expr {
            ty: inner.ty.clone(),
            span,
            kind: ExprKind::Timer(Box::new(inner)),
        }
    }

    /// A named function where a parameter of type `Fn(...) -> R` takes one (section 3.7,
    /// "Functions as values"; section 5.3, "Values"): the script's function of that name, else
    /// the built-in; its signature must match the parameter's type exactly, defaults ignored
    /// (Z0205 listing both).
    fn function_value(&mut self, name: &str, span: Span, expected: &Ty) -> Expr {
        let script = self.visible_functions(name).first().copied();
        let built_in: Vec<&Registered> = self.registry.named(name);
        let (value, actual) = match (script, built_in.first()) {
            (Some(index), Some(_)) => {
                self.report(
                    Diagnostic::error(
                        "Z0109",
                        format!("`{name}` is both a built-in function and a function of this script"),
                    )
                    .primary(span, "which one is meant?")
                    .help("rename the script's function. A function passed as a value is written by its bare name"),
                );
                let _ = index;
                return Expr::error(span);
            }
            (Some(index), None) => {
                let sig = &self.signatures[index];
                let params: Vec<Ty> = sig.params.iter().map(|(_, ty, _, _)| ty.clone()).collect();
                let signature = format!(
                    "fn {}({}) -> {}",
                    sig.name,
                    sig.params
                        .iter()
                        .map(|(n, ty, optional, _)| if *optional {
                            format!("{n}: {ty} = …")
                        } else {
                            format!("{n}: {ty}")
                        })
                        .collect::<Vec<_>>()
                        .join(", "),
                    sig.returns
                );
                (
                    FunctionValue {
                        package: None,
                        name: sig.name.clone(),
                        script: Some(index),
                        arity: sig.params.len(),
                        rest: false,
                        signature,
                        captures: Vec::new(),
                    },
                    Ty::Fn(params, false, Box::new(sig.returns.clone())),
                )
            }
            // A built-in is read at the argument types the parameter names: `abs` takes an Int
            // or a Float and gives a `Number`, so it is `Fn(Float) -> Float` where that is
            // wanted and `Fn(Int) -> Int` where that is.
            (None, Some(f)) => {
                let Ty::Fn(want, dots, _) = expected else {
                    return Expr::error(span);
                };
                let declared: Vec<Ty> = f
                    .spec
                    .params
                    .iter()
                    .map(|p| Ty::parse(p.ty).unwrap_or(Ty::Unknown))
                    .collect();
                let rest = matches!(f.spec.rest, Some(Rest::Values(_)));
                let count_fits = want.len() == declared.len()
                    || (rest && want.len() >= declared.len())
                    || (*dots && declared.len() >= want.len());
                let fits = count_fits && want.iter().zip(&declared).all(|(w, d)| d.accepts(w));
                let returns = match f.spec.returns {
                    "Number" => {
                        if want.contains(&Ty::Float) {
                            Ty::Float
                        } else {
                            Ty::Int
                        }
                    }
                    other => Ty::parse(other).unwrap_or(Ty::Unknown),
                };
                let params = if fits { want.clone() } else { declared };
                self.called
                    .push((f.spec.package.to_string(), f.spec.name.to_string()));
                (
                    FunctionValue {
                        package: Some(f.spec.package.to_string()),
                        name: f.spec.name.to_string(),
                        script: None,
                        arity: f.spec.params.len(),
                        rest,
                        signature: f.spec.usage(),
                        captures: Vec::new(),
                    },
                    Ty::Fn(params, rest, Box::new(returns)),
                )
            }
            (None, None) => {
                let mut d = Diagnostic::error("Z0103", format!("no function is called `{name}`"))
                    .primary(span, "not a function");
                if let Some(near) = self.near_function(name) {
                    d = d.help(near);
                }
                self.report(d.help(format!("a parameter of type `{expected}` takes the bare name of a function with that signature")));
                return Expr::error(span);
            }
        };
        if !expected.accepts(&actual) {
            self.report(
                Diagnostic::error(
                    "Z0205",
                    format!("`{name}` has the signature `{actual}`, but `{expected}` is needed here"),
                )
                .primary(span, format!("`{actual}`"))
                .help("a function passed as a value matches the parameter types and the return type exactly, defaults ignored. Write a function with that signature"),
            );
            return Expr::error(span);
        }
        Expr {
            ty: actual,
            span,
            kind: ExprKind::FunctionValue(value),
        }
    }

    /// A function literal, `fn(i) i / n` (section 3.7, "Functions as values"): accepted where a
    /// parameter takes a function, whose type gives each parameter its type unless one is
    /// written (and then they must agree); the body is one expression, checked in the scope of
    /// the parameters over the bindings in sight where the literal stands, which the value
    /// takes with it. It is lowered as a function of the program with a name no call can
    /// write, and typed by the function type, with the body's type where that leaves the
    /// result open (`map`).
    fn fn_literal(
        &mut self,
        params: &[ast::LiteralParam],
        body: &ast::Expr,
        span: Span,
        expected: Option<&Ty>,
    ) -> Expr {
        let written_form = format!(
            "fn({})",
            params
                .iter()
                .map(|p| p.name.text.clone())
                .collect::<Vec<_>>()
                .join(", ")
        );
        let given_back = self.returned_literals.contains(&span);
        let Some(Ty::Fn(want, dots, ret)) = expected.filter(|_| !given_back) else {
            self.report(
                Diagnostic::error(
                    "Z0205",
                    if given_back {
                        format!("`{written_form}` is given back by a function, and a function literal cannot be")
                    } else {
                        format!("`{written_form}` stands where no parameter takes a function")
                    },
                )
                .primary(span, "a function literal")
                .help("a function literal stands only where a parameter takes a function, as in `map(xs, fn(i) i / n)`. Name it with `fn` at the top level, `fn name(i: Int) -> Float { ... }`, to bind it, give it back or call it by name"),
            );
            return Expr::error(span);
        };
        let (want, dots, ret) = (want.clone(), *dots, (**ret).clone());
        let fits = if dots {
            params.len() >= want.len()
        } else {
            params.len() == want.len()
        };
        if !fits {
            let takes = want.len();
            self.report(
                Diagnostic::error(
                    "Z0205",
                    format!(
                        "`{written_form}` has {} {}, but `{}` takes {takes}",
                        params.len(),
                        if params.len() == 1 {
                            "parameter"
                        } else {
                            "parameters"
                        },
                        expected.unwrap()
                    ),
                )
                .primary(
                    span,
                    format!(
                        "{} {}",
                        params.len(),
                        if params.len() == 1 {
                            "parameter"
                        } else {
                            "parameters"
                        }
                    ),
                )
                .help(format!(
                    "write one parameter per value the function is given{}",
                    if dots { ", and more after them" } else { "" }
                )),
            );
            return Expr::error(span);
        }
        // Each parameter's type: the function type's, or the one written, which must agree.
        let mut types: Vec<Ty> = Vec::with_capacity(params.len());
        let mut sound = true;
        for (i, p) in params.iter().enumerate() {
            let given = p.ty.as_ref().map(|t| self.lower_type(t).0);
            let ty = match (want.get(i), given) {
                (Some(w), Some(g)) if *w != g && g != Ty::Unknown => {
                    self.report(
                        Diagnostic::error(
                            "Z0205",
                            format!(
                                "`{}` is declared {}, but `{}` gives it {}",
                                p.name.text,
                                g.with_article(),
                                expected.unwrap(),
                                w.with_article()
                            ),
                        )
                        .primary(p.ty.as_ref().map_or(p.name.span, |t| t.span), g.with_article())
                        .help("leave the type out, and the parameter takes the type the function type gives it"),
                    );
                    sound = false;
                    w.clone()
                }
                (Some(w), _) => w.clone(),
                (None, Some(g)) => g,
                (None, None) => {
                    self.report(
                        Diagnostic::error(
                            "Z0205",
                            format!("`{}` needs its type written", p.name.text),
                        )
                        .primary(p.name.span, "no type")
                        .help(format!(
                            "`{}` says nothing of the parameters after the first {}. Write `{}: Float`, or the type it has",
                            expected.unwrap(),
                            want.len(),
                            p.name.text
                        )),
                    );
                    sound = false;
                    Ty::Unknown
                }
            };
            types.push(ty);
        }
        if !sound {
            return Expr::error(span);
        }
        // The bindings made from here on are the literal's own; what its body reads of the
        // ones before is what the value takes with it.
        let floor = self.bindings.len();
        let depth = self.scope.len();
        let mut lowered_params: Vec<Param> = Vec::with_capacity(params.len());
        let mut sig_params: Vec<(String, Ty, bool, Span)> = Vec::with_capacity(params.len());
        for (p, ty) in params.iter().zip(&types) {
            if sig_params.iter().any(|(n, _, _, _)| *n == p.name.text) {
                self.report(
                    Diagnostic::error(
                        "Z0405",
                        format!("`{}` is declared twice in `{written_form}`", p.name.text),
                    )
                    .primary(p.name.span, "the second time")
                    .help("give each parameter its own name"),
                );
            }
            let binding = self.bind(&p.name, ty.clone(), BindingKind::Parameter);
            lowered_params.push(Param {
                binding,
                name: p.name.text.clone(),
                ty: ty.clone(),
                default: None,
                optional: false,
                span: p.name.span,
            });
            sig_params.push((p.name.text.clone(), ty.clone(), false, p.name.span));
        }
        let open = matches!(ret, Ty::Unknown | Ty::Any);
        let lowered = if ret == Ty::Range {
            self.expr_keeping(body, Some(&ret))
        } else {
            self.expr(body, if open { None } else { Some(&ret) })
        };
        let lowered = self.no_nothing(lowered, "the body of a function literal");
        self.scope.truncate(depth);
        let mut captures: Vec<BindingId> = Vec::new();
        crate::uses::expr_uses(&lowered, &mut captures);
        captures.retain(|id| *id < floor);
        captures.sort_unstable();
        captures.dedup();
        let returns = if open {
            lowered.ty.clone()
        } else {
            if !ret.accepts(&lowered.ty) && lowered.ty != Ty::Unknown {
                self.report(
                    Diagnostic::error(
                        "Z0205",
                        format!(
                            "the body of `{written_form}` gives {}, but `{}` needs {}",
                            lowered.ty.with_article(),
                            expected.unwrap(),
                            ret.with_article()
                        ),
                    )
                    .primary(lowered.span, lowered.ty.with_article())
                    .help("a function passed as a value matches the parameter types and the return type exactly. Write a body of that type"),
                );
                return Expr::error(span);
            }
            ret.clone()
        };
        let signature = format!(
            "fn({}) -> {returns}",
            sig_params
                .iter()
                .map(|(n, t, _, _)| format!("{n}: {t}"))
                .collect::<Vec<_>>()
                .join(", ")
        );
        let index = self.signatures.len();
        self.signatures.push(Signature {
            name: written_form.clone(),
            name_span: span,
            params: sig_params,
            returns: returns.clone(),
            module: self.current_module.clone(),
            public: false,
            file: self.file.clone(),
        });
        self.functions.push(Some(Function {
            name: written_form,
            name_span: span,
            module: self.current_module.clone(),
            public: false,
            file: self.file.clone(),
            params: lowered_params,
            returns: returns.clone(),
            body: Block {
                statements: Vec::new(),
                tail: Some(Box::new(lowered)),
                span,
            },
            span,
            doc: Vec::new(),
            hash: 0,
        }));
        self.calls.push(Vec::new());
        Expr {
            ty: Ty::Fn(types, false, Box::new(returns)),
            span,
            kind: ExprKind::FunctionValue(FunctionValue {
                package: None,
                name: signature.clone(),
                script: Some(index),
                arity: params.len(),
                rest: false,
                signature,
                captures,
            }),
        }
    }

    /// `map(list, f)`, `filter(list, f)` and `reduce(list, f, start)` of `core` (section 3.7,
    /// "Functions as values"): the list is read first and its items' type is what `f` is given,
    /// `Fn(T) -> ?` for `map` (its result a list of what `f` gives), `Fn(T) -> Bool` for
    /// `filter` (its result the list's type) and `Fn(S, T) -> S` for `reduce`, where `S` is
    /// the type of `start`, read before `f`; a bare name or a function literal fits.
    fn list_function(
        &mut self,
        spec: &zeff_registry::FunctionSpec,
        receiver: Option<Expr>,
        args: &[ast::Arg],
        callee_span: Span,
        span: Span,
    ) -> Expr {
        let fname = spec.name.to_string();
        let names: Vec<&str> = spec.params.iter().map(|p| p.name).collect();
        // The arguments by parameter, as written, before any is lowered.
        let mut given: Vec<Option<&ast::Expr>> = vec![None; names.len()];
        let mut order: Vec<Slot> = Vec::new();
        let mut next = usize::from(receiver.is_some());
        if receiver.is_some() {
            order.push(Slot::Param(0));
        }
        let mut named_seen = false;
        for arg in args {
            let (position, value) = match arg {
                ast::Arg::Positional(e) => {
                    if named_seen {
                        self.report(
                            Diagnostic::error("Z0408", "a positional argument after a named one")
                                .primary(e.span, "once one argument is named, the rest must be")
                                .help("write it as `name: value`, or move it before the named arguments"),
                        );
                        return Expr::error(span);
                    }
                    if next >= names.len() {
                        self.report(
                            Diagnostic::error(
                                "Z0407",
                                format!(
                                    "`{fname}` takes {} arguments, but more were given",
                                    names.len()
                                ),
                            )
                            .primary(e.span, "one too many")
                            .help(format!("usage: `{}`", spec.usage())),
                        );
                        return Expr::error(span);
                    }
                    next += 1;
                    (next - 1, e)
                }
                ast::Arg::Named { name, value } => {
                    named_seen = true;
                    let Some(position) = names.iter().position(|n| *n == name.text) else {
                        let mut d = Diagnostic::error(
                            "Z0404",
                            format!("`{fname}` has no argument `{}:`", name.text),
                        )
                        .primary(name.span, "not an argument");
                        d = match did_you_mean(&name.text, names.iter().copied()) {
                            Some(near) => d.help(format!("did you mean `{near}:`?")),
                            None => d.help(format!("usage: `{}`", spec.usage())),
                        };
                        self.report(d);
                        return Expr::error(span);
                    };
                    (position, value)
                }
                ast::Arg::Define { name, .. } => {
                    self.report(
                        Diagnostic::error(
                            "Z0404",
                            format!("`{fname}` takes no definition `{} = ...`", name.text),
                        )
                        .primary(name.span, "not an argument")
                        .help(format!("usage: `{}`", spec.usage())),
                    );
                    return Expr::error(span);
                }
                ast::Arg::Spread(e) => {
                    self.report(
                        Diagnostic::error("Z0404", format!("`{fname}` takes no spread"))
                            .primary(e.span, "a spread")
                            .help(format!("write the arguments out: `{}`", spec.usage())),
                    );
                    return Expr::error(span);
                }
            };
            if given[position].is_some() {
                self.report(
                    Diagnostic::error(
                        "Z0405",
                        format!("`{}` of `{fname}` is given twice", names[position]),
                    )
                    .primary(value.span, "the second time")
                    .help("give each argument once"),
                );
                return Expr::error(span);
            }
            given[position] = Some(value);
            order.push(Slot::Param(position));
        }
        for (i, name) in names.iter().enumerate() {
            if given[i].is_none() && !(i == 0 && receiver.is_some()) {
                self.report(
                    Diagnostic::error("Z0406", format!("`{fname}` needs `{name}`"))
                        .primary(callee_span, format!("`{name}` not given"))
                        .help(format!("usage: `{}`", spec.usage())),
                );
                return Expr::error(span);
            }
        }
        // The list, then `start` for `reduce`, then `f` typed by them.
        let list = match receiver {
            Some(r) => r,
            None => self.argument(
                given[0].unwrap(),
                &Ty::List(Box::new(Ty::Any)),
                false,
                false,
            ),
        };
        let items = match &list.ty {
            Ty::List(inner) => (**inner).clone(),
            Ty::Unknown => Ty::Unknown,
            other => {
                self.report(
                    Diagnostic::error(
                        "Z0401",
                        format!("`list` of `{fname}` must be a List, but this is {}", other.with_article()),
                    )
                    .primary(list.span, other.with_article())
                    .help(format!("`{fname}` goes over the items of a list. `[for ...]` and `seq` make one, and `wages[\"wage\"]` is a column, which `add` goes over")),
                );
                return Expr::error(span);
            }
        };
        let items = if items == Ty::Any { Ty::Unknown } else { items };
        let mut slots: Vec<Option<Expr>> = vec![None; names.len()];
        let start = given.get(2).copied().flatten().map(|e| self.expr(e, None));
        let start = start.map(|s| self.no_nothing(s, "`start` of `reduce`"));
        let f_type = match fname.as_str() {
            "map" => Ty::Fn(vec![items.clone()], false, Box::new(Ty::Unknown)),
            "filter" => Ty::Fn(vec![items.clone()], false, Box::new(Ty::Bool)),
            _ => {
                let acc = start.as_ref().map_or(Ty::Unknown, |s| s.ty.clone());
                Ty::Fn(vec![acc.clone(), items.clone()], false, Box::new(acc))
            }
        };
        let f = self.argument(given[1].unwrap(), &f_type, false, false);
        // A value that is no function, `let k = 3` and `map(xs, k)`: refused here. It reached
        // the run and stopped it with an internal error (found at release 0.11.0, step 45a).
        if !matches!(f.ty, Ty::Fn(..) | Ty::Unknown) && !matches!(f.kind, ExprKind::Error) {
            let pname = names[1];
            let mut refusal = Diagnostic::error(
                "Z0401",
                format!(
                    "`{pname}` of `{fname}` must be a function, but this is {}",
                    f.ty.with_article()
                ),
            )
            .primary(f.span, f.ty.with_article());
            // A binding comes before a function of the same name where a value is written.
            let hides = match &given[1].unwrap().kind {
                ast::ExprKind::Name(path) if path.segments.len() == 1 => {
                    let written = path.segments[0].text.as_str();
                    self.lookup(written)
                        .filter(|_| !self.registry.named(written).is_empty())
                        .map(|id| (written.to_string(), self.bindings[id].span))
                }
                _ => None,
            };
            refusal = match hides {
                Some((written, bound)) => refusal
                    .secondary(bound, "bound here")
                    .help(format!("`{written}` is a binding here, and a binding comes before the function of the same name. Give the binding another name")),
                None => refusal.help(format!(
                    "`{fname}` takes a function here. Write a function's name, or a function in place, `{}`",
                    match fname.as_str() {
                        "map" => "fn(x) x + 1",
                        "filter" => "fn(x) x > 0",
                        _ => "fn(acc, x) acc + x",
                    }
                )),
            };
            self.report(refusal);
            return Expr::error(span);
        }
        let ty = match (fname.as_str(), &f.ty) {
            ("map", Ty::Fn(_, _, gives)) => Ty::List(gives.clone()),
            ("map", _) => Ty::List(Box::new(Ty::Unknown)),
            ("filter", _) => Ty::List(Box::new(items)),
            _ => start.as_ref().map_or(Ty::Unknown, |s| s.ty.clone()),
        };
        slots[0] = Some(list);
        slots[1] = Some(f);
        if let Some(start) = start {
            slots[2] = Some(start);
        }
        self.called.push(("core".to_string(), fname.clone()));
        Expr {
            ty,
            span,
            kind: ExprKind::Call(Call {
                package: "core".to_string(),
                name: fname,
                on: spec.on().to_string(),
                callee_span,
                args: slots,
                rest: Vec::new(),
                definitions: Vec::new(),
                spreads: Vec::new(),
                order,
                lifted: false,
                liftable: false,
                scalar_params: vec![false; names.len()],
                signature: Box::new(CallSignature {
                    var: vec![false; names.len()],
                    names: names.iter().map(|n| n.to_string()).collect(),
                    types: vec![String::new(); names.len()],
                    required: vec![false; names.len()],
                }),
                rest_scalar: false,
                implicit_receiver: false,
                by_slot: None,
                returns: spec.returns.to_string(),
            }),
        }
    }

    /// A call through a binding of function type: positional arguments, as many as the type's
    /// parameters (more when it ends in `..`), each of the parameter's type.
    fn call_value(
        &mut self,
        id: BindingId,
        args: &[ast::Arg],
        callee_span: Span,
        span: Span,
    ) -> Expr {
        let Ty::Fn(params, rest, returns) = self.bindings[id].ty.clone() else {
            return Expr::error(span);
        };
        let name = self.bindings[id].name.clone();
        let mut lowered = Vec::new();
        for (i, arg) in args.iter().enumerate() {
            match arg {
                ast::Arg::Positional(e) => {
                    let ty = params.get(i).cloned().unwrap_or(Ty::Any);
                    if i >= params.len() && !rest {
                        self.report(
                            Diagnostic::error(
                                "Z0407",
                                format!(
                                    "`{name}` takes {} {}, but more were given",
                                    params.len(),
                                    if params.len() == 1 {
                                        "argument"
                                    } else {
                                        "arguments"
                                    }
                                ),
                            )
                            .primary(e.span, "one too many")
                            .help(format!("`{name}` is a `{}`", self.bindings[id].ty)),
                        );
                        continue;
                    }
                    let given = self.argument(e, &ty, false, false);
                    let given = self.no_nothing(given, "passed");
                    if !ty.accepts(&given.ty) {
                        self.report(
                            Diagnostic::error(
                                "Z0401",
                                format!(
                                    "argument {} of `{name}` must be {}, but this is {}",
                                    i + 1,
                                    ty.with_article(),
                                    given.ty.with_article()
                                ),
                            )
                            .primary(given.span, given.ty.with_article())
                            .help(format!("`{name}` is a `{}`", self.bindings[id].ty)),
                        );
                    }
                    lowered.push(given);
                }
                other => {
                    let (what, sp) = match other {
                        ast::Arg::Named { name: n, .. } => ("named", n.span),
                        ast::Arg::Define { name: n, .. } => ("a definition", n.span),
                        ast::Arg::Spread(e) => ("a spread", e.span),
                        ast::Arg::Positional(e) => ("positional", e.span),
                    };
                    self.report(
                        Diagnostic::error(
                            "Z0404",
                            format!("`{name}` is a function value and takes positional arguments only, not {what}"),
                        )
                        .primary(sp, "not positional")
                        .help("a function type names its parameters' types, not their names, so arguments are given in order"),
                    );
                }
            }
        }
        if lowered.len() < params.len() {
            self.report(
                Diagnostic::error(
                    "Z0406",
                    format!(
                        "`{name}` needs {} {}, but {} given",
                        params.len(),
                        if params.len() == 1 {
                            "argument"
                        } else {
                            "arguments"
                        },
                        if lowered.len() == 1 {
                            "1 was".to_string()
                        } else {
                            format!("{} were", lowered.len())
                        }
                    ),
                )
                .primary(
                    callee_span,
                    format!("`{name}` is a `{}`", self.bindings[id].ty),
                )
                .help("give every argument the function type names"),
            );
        }
        Expr {
            ty: (*returns).clone(),
            span,
            kind: ExprKind::CallValue {
                callee: Box::new(Expr {
                    ty: self.bindings[id].ty.clone(),
                    span: callee_span,
                    kind: ExprKind::Binding(id),
                }),
                args: lowered,
            },
        }
    }

    /// Z0401: a spread needs a record whose fields are known.
    fn spread_not_a_record(&mut self, spread: &Expr) {
        let what = if spread.ty == Ty::AnyRecord {
            "a record whose fields are not known here".to_string()
        } else {
            spread.ty.with_article()
        };
        self.report(
            Diagnostic::error(
                "Z0401",
                format!("`..` spreads a record's fields, but this is {what}"),
            )
            .primary(spread.span, "not a record")
            .help("a spread takes a record literal, `{se: robust}`, or a binding that holds one"),
        );
    }

    // ----- calls -----

    /// `name(args)`, `receiver.name(args)` or `package::name(args)`.
    fn call(
        &mut self,
        callee: &ast::Path,
        receiver: Option<&ast::Expr>,
        args: &[ast::Arg],
        span: Span,
        expected: Option<&Ty>,
    ) -> Expr {
        let name = callee
            .segments
            .last()
            .map(|s| s.text.clone())
            .unwrap_or_default();
        let callee_span = callee.span;

        // `Date("%d/%m/%Y")` and `DateTime(...)` are type constructors, not functions.
        if receiver.is_none()
            && callee.segments.len() == 1
            && (name == "Date" || name == "DateTime")
        {
            return self.type_constructor(&name, args, span);
        }
        // `attempt(expr)` is the interpreter's: the expression under a catch (section 5.4).
        if receiver.is_none() && callee.segments.len() == 1 && name == "attempt" {
            return self.attempt(args, callee_span, span, expected);
        }
        // Written as a method, `x.attempt()` is `attempt(x)` (section 3.1, "Methods"): the
        // receiver is the expression under the catch, so its failure is caught too.
        if let Some(tried) = receiver
            && callee.segments.len() == 1
            && name == "attempt"
        {
            let mut all = vec![ast::Arg::Positional(tried.clone())];
            all.extend(args.iter().cloned());
            return self.attempt(&all, callee_span, span, expected);
        }
        // `timer(expr)` is the interpreter's too: the expression between two readings of the
        // clock (catalogue row 64).
        if receiver.is_none() && callee.segments.len() == 1 && name == "timer" {
            return self.timer(args, callee_span, span, expected);
        }
        // Written as a method, `x.timer()` is `timer(x)` (section 3.1, "Methods").
        if let Some(timed) = receiver
            && callee.segments.len() == 1
            && name == "timer"
        {
            let mut all = vec![ast::Arg::Positional(timed.clone())];
            all.extend(args.iter().cloned());
            return self.timer(&all, callee_span, span, expected);
        }

        // `dist.normal(...)`: `dist`, `power` and `spec` are namespaces, not values (section 3.7,
        // "Namespaces"), so the call names the function `dist.normal` and has no receiver; a
        // binding of that name cannot exist (Z0105).
        let (name, receiver) = match receiver {
            Some(ast::Expr {
                kind: ast::ExprKind::Name(path),
                ..
            }) if path.segments.len() == 1
                && NAMESPACES.contains(&path.segments[0].text.as_str())
                && callee.segments.len() == 1 =>
            {
                (format!("{}.{name}", path.segments[0].text), None)
            }
            other => (name, other),
        };
        // A method's receiver written as a bare name inside a frame method's argument is the
        // binding of that name when one exists: a column has no methods in this release, so the
        // run-time choice between column and binding (section 3.7) does not arise for a receiver.
        let receiver = receiver.map(|r| match &r.kind {
            ast::ExprKind::Name(path)
                if path.segments.len() == 1
                    && self.frame_scope > 0
                    && self.lookup(&path.segments[0].text).is_some() =>
            {
                let id = self.lookup(&path.segments[0].text).unwrap();
                Expr {
                    ty: self.bindings[id].ty.clone(),
                    span: r.span,
                    kind: ExprKind::Binding(id),
                }
            }
            // A field of a record, `f.d.quantile(p)`, by the same rule (open decision #338,
            // item 1): a column has no fields, so a field read from a name that is a binding
            // holding a record is that record's field, with its type, and the method is
            // chosen by it. Read as a name that might be a variable of the frame, its type
            // was unknown and the frame's own function of that name was taken.
            ast::ExprKind::Field { .. } if self.frame_scope > 0 && self.field_of_a_record(r) => {
                let frame_scope = std::mem::replace(&mut self.frame_scope, 0);
                let field = self.expr(r, None);
                self.frame_scope = frame_scope;
                field
            }
            _ => self.expr(r, None),
        });

        // A binding that holds a function value (a parameter typed `Fn`) is called with
        // positional arguments, in the order of its type's parameters.
        if callee.segments.len() == 1
            && receiver.is_none()
            && let Some(id) = self.lookup(&name)
            && matches!(self.bindings[id].ty, Ty::Fn(..))
        {
            return self.call_value(id, args, callee_span, span);
        }
        // Any other binding of the name is not what a call reads (W0101).
        if callee.segments.len() == 1 && receiver.is_none() {
            self.call_beside_a_binding(&name, callee_span);
        }
        // A function of a module written in full, `clean::name` (section 5.3, "Modules").
        if callee.segments.len() == 2 && self.modules.contains(&callee.segments[0].text) {
            let module = callee.segments[0].text.clone();
            let own = self.current_module.as_deref() == Some(module.as_str());
            let found = self.signatures.iter().position(|s| {
                s.module.as_deref() == Some(module.as_str()) && s.name == name && (s.public || own)
            });
            return match found {
                Some(index) => self.call_user(index, receiver, args, callee_span, span),
                None => {
                    self.report(
                        Diagnostic::error(
                            "Z0103",
                            format!("no public function `{name}` in `functions/{module}.zeff`"),
                        )
                        .primary(callee_span, "not a function of the module")
                        .help(format!("a name starting with `_` is private to its file. A public function of the module has a page at `zeff help {module}::name`")),
                    );
                    Expr::error(span)
                }
            };
        }
        // A function of the project (section 5.3): by its bare name, when no built-in has it,
        // or written in full as `functions::name` (section 3.6, "Built-in names").
        let qualified_project =
            callee.segments.len() == 2 && callee.segments[0].text == "functions";
        let visible = if callee.segments.len() == 1 || qualified_project {
            self.visible_functions(&name)
        } else {
            Vec::new()
        };
        if visible.len() > 1 {
            let homes: Vec<String> = visible
                .iter()
                .map(|id| {
                    format!(
                        "`{}::{name}`",
                        self.signatures[*id]
                            .module
                            .clone()
                            .unwrap_or_else(|| "functions".to_string())
                    )
                })
                .collect();
            self.report(
                Diagnostic::error(
                    "Z0107",
                    format!("`{name}` is defined in more than one module"),
                )
                .primary(callee_span, "which one is meant?")
                .help(format!("write it in full: {}", homes.join(" or "))),
            );
            return Expr::error(span);
        }
        if let Some(index) = visible.first().copied() {
            if !qualified_project && !self.registry.named(&name).is_empty() {
                let package = self.registry.named(&name)[0].spec.package;
                let full = match &self.signatures[index].module {
                    Some(module) => format!("{module}::{name}"),
                    None => format!("functions::{name}"),
                };
                self.report(
                    Diagnostic::error(
                        "Z0109",
                        format!("`{name}` is both a built-in function and a function of this project"),
                    )
                    .primary(callee_span, "which one is meant?")
                    .help(format!("write it in full: `{full}(...)` for the project's, `{package}::{name}(...)` for the built-in"))
                    // The project's own is what the script called before a built-in took the
                    // name, so that is the rewrite `zeff engine use --write` applies.
                    .fix(Fix {
                        description: format!("write `{full}`"),
                        edits: vec![Edit {
                            span: callee_span,
                            replacement: full.clone(),
                        }],
                    }),
                );
                return Expr::error(span);
            }
            return self.call_user(index, receiver, args, callee_span, span);
        }
        if qualified_project {
            let mut d = Diagnostic::error(
                "Z0103",
                format!("no function of this project is called `{name}` here"),
            )
            .primary(
                callee_span,
                "not a function of the script or brought in by `use`",
            );
            let names: Vec<&str> = self.signatures.iter().map(|s| s.name.as_str()).collect();
            let elsewhere: Vec<String> = self
                .signatures
                .iter()
                .filter(|s| s.name == name && s.public)
                .filter_map(|s| {
                    s.module.as_ref().map(|m| {
                        format!("`use functions::{m}` brings it in, or write `{m}::{name}(...)`")
                    })
                })
                .collect();
            if let Some(first) = elsewhere.first() {
                d = d.help(first.clone());
            } else if let Some(near) = did_you_mean(&name, names.iter().copied()) {
                d = d.help(format!("did you mean `functions::{near}`?"));
            } else {
                d = d.help("`functions::` names a function defined with `fn` in this script or brought in from the project's `functions/` folder with `use`");
            }
            self.report(d);
            return Expr::error(span);
        }
        // Find the function: by package when qualified, by the receiver's type for a method, by
        // the name otherwise (one home per name per type, section 8.1, rule 6).
        let homes: Vec<&Registered> = if callee.segments.len() == 2 {
            match self.registry.function(&callee.segments[0].text, &name) {
                Some(f) => vec![f],
                None => Vec::new(),
            }
        } else {
            self.registry.named(&name)
        };
        if homes.is_empty() {
            let written = if name.contains('.') {
                name.clone()
            } else {
                path_text(callee)
            };
            let bare = callee.segments.len() == 1;
            let mut d = Diagnostic::error("Z0103", format!("no function is called `{written}`"))
                .primary(
                    callee_span,
                    if bare && !self.signatures.is_empty() {
                        "not a function of Zeff or of this project"
                    } else {
                        "not a function of Zeff"
                    },
                );
            // Python's `not (x > 1)`, which reads as a call (open decision #470). A project
            // that defines a function `not` has been answered above, and `x.not()` is no
            // operator.
            if bare && receiver.is_none() && name == "not" {
                self.report(
                    Diagnostic::error("Z0315", "`not` is written `!` in Zeff")
                        .primary(callee_span, "not a Zeff operator")
                        .help("Zeff writes `&&` for and, `||` for or, and `!` for not, as in `a > 1 && !(b > 2)`"),
                );
                return Expr::error(span);
            }
            // What an R user writes inside a formula (open decision #196; release 0.9.0, step
            // 35): the Zeff form of the term, and no near name, which could only mislead.
            if bare
                && receiver.is_none()
                && self.formula_depth > 0
                && let Some(advice) = r_formula_idiom(&name, args)
            {
                for line in advice {
                    d = d.help(line);
                }
                self.report(d);
                return Expr::error(span);
            }
            // A name R or Stata gives one function of Zeff (open decision #213): that
            // function, from the catalogue's own column of equivalents, and no near name,
            // which could only mislead.
            // R's `c(1, 2, 3)`, the commonest line of all: a list has its own brackets.
            if bare && receiver.is_none() && name == "c" {
                self.report(d.help(
                    "a list is written in square brackets in Zeff: `[1, 2, 3]`. To add an item to a list, use `append`",
                ));
                return Expr::error(span);
            }
            if let Some((from, function)) = self.foreign_name(&name) {
                self.report(d.help(format!(
                    "{from}'s `{name}` is `{function}` in Zeff. `zeff help {function}` shows how it is called"
                )));
                return Expr::error(span);
            }
            let near = if bare {
                self.near_function(&name)
            } else {
                let names: Vec<&str> = self
                    .registry
                    .functions()
                    .iter()
                    .map(|f| f.spec.name)
                    .collect();
                did_you_mean(&name, names).map(|near| format!("did you mean `{near}`?"))
            };
            if let Some(help) = near {
                d = d.help(help);
            } else if let Some((namespace, _)) = name.split_once('.') {
                d = d.help(format!(
                    "`zeff help {namespace}` lists the functions of the `{namespace}` namespace"
                ));
            } else if self.lookup(&name).is_some() {
                d = d.help(format!("`{name}` is a binding. A binding is not called"));
            } else {
                d = d.help("`zeff help` lists the functions of this release");
            }
            self.report(d);
            return Expr::error(span);
        }
        let chosen: &Registered = match &receiver {
            Some(r) => {
                // `x.f(a)` is `f(x, a)` for every function (section 3.1, "Methods"): the one whose
                // first parameter takes the receiver, or takes each row of it when the function
                // is a scalar one of `core` (section 3.7, "Columns and scalars").
                let fits: Vec<&&Registered> = homes
                    .iter()
                    .filter(|f| takes_first(&f.spec, &r.ty))
                    .collect();
                match fits.first() {
                    Some(f) => f,
                    None if r.ty == Ty::Unknown => return Expr::error(span),
                    None => {
                        // "a Frame or a Result"; of three or more, "a Frame, a Result or a
                        // Dag".
                        let each: Vec<String> = homes
                            .iter()
                            .filter_map(|f| f.spec.params.first())
                            .map(|p| Ty::parse(p.ty).map_or(p.ty.to_string(), |t| t.with_article()))
                            .collect();
                        let takes = match each.as_slice() {
                            [] => String::new(),
                            [one] => one.clone(),
                            [head @ .., last] => format!("{} or {last}", head.join(", ")),
                        };
                        let on_a_kind = homes.iter().any(|f| {
                            f.spec.receiver().is_some_and(|p| {
                                matches!(Ty::parse(p.ty), Some(Ty::Result(Some(_))))
                            })
                        });
                        let takes_text = if r.ty == Ty::Result(None) && on_a_kind {
                            // A list of results of several kinds has the type `Result`, which
                            // offers only the methods every result has (section 3.7, "Joining
                            // types").
                            format!(
                                "`{name}` is a method of {takes}. This value may be any kind of result, so bind the fit under its own name and call `{name}` on that"
                            )
                        } else if name == "logit" && r.ty == Ty::Frame {
                            // `d.logit(y ~ x)` means a model (open decision #112): the maths
                            // function keeps its name, and the help names the model's.
                            "`logit(p)` is the log-odds of a number. A logistic regression is `data.glm(y ~ x, family: binomial)`".to_string()
                        } else if takes.is_empty() {
                            // A function of no argument (`n`, `row_number`) has nothing to
                            // take a receiver: the help said "takes  first", naming nothing.
                            format!(
                                "`{name}` takes no argument and is written `{name}()`, with nothing before it"
                            )
                        } else {
                            format!(
                                "`{name}` takes {takes} first. `x.{name}(...)` is `{name}(x, ...)`"
                            )
                        };
                        self.report(
                            Diagnostic::error(
                                "Z0401",
                                format!("`{name}` cannot be called on {}", r.ty.with_article()),
                            )
                            .primary(r.span, format!("this is {}", r.ty.with_article()))
                            .help(takes_text),
                        );
                        return Expr::error(span);
                    }
                }
            }
            None => {
                // Inside a frame method's definition, a name with a row-wise home in `core` and a
                // reducer home in `data` (`min`, `max`) is the reducer when the arguments fit it:
                // one variable, where the row-wise function needs two values (section 8.1, rule 6).
                let positional = args
                    .iter()
                    .filter(|a| matches!(a, ast::Arg::Positional(_)))
                    .count();
                let reducer = homes.iter().find(|f| {
                    f.spec.method
                        && f.spec.params.first().is_some_and(|p| p.ty == "Frame")
                        && f.spec.params.iter().skip(1).filter(|p| !p.option).count() == positional
                });
                // `f(x, a)` is `x.f(a)` (section 3.1, "Methods"): where a name has several
                // homes that are methods and the first argument is a binding, whose type is
                // known, the home is the one whose first parameter takes it, as it would be
                // for the method form (`histogram(wages, lwage)` is the histogram of a frame,
                // `histogram(p)` the layer of a plot).
                let first_is = args.iter().find_map(|a| match a {
                    ast::Arg::Positional(e) => Some(e),
                    _ => None,
                });
                // The first argument's type is read whatever its form (release 0.8.0, step 8n): a
                // binding, a namespaced call such as `dist.t(df: 24)`, a call, or a method
                // chain, so that `quantile(dist.t(df: 24), 0.975)` is the quantile of a
                // distribution as `quantile(d, 0.975)` is.
                let known: Option<Ty> = first_is.and_then(|e| self.declared_type(e));
                let by_first = known.filter(|ty| *ty != Ty::Unknown).and_then(|ty| {
                    homes.iter().find(|f| {
                        f.spec.method
                            && f.spec
                                .params
                                .first()
                                .and_then(|p| Ty::parse(p.ty))
                                .is_some_and(|t| t.accepts(&ty))
                    })
                });
                match (reducer, by_first) {
                    (Some(f), _) if self.frame_scope > 0 && homes.len() > 1 => f,
                    (_, Some(f)) if homes.len() > 1 => f,
                    _ => homes[0],
                }
            }
        };
        let spec = chosen.spec.clone();
        let (package, fname) = (spec.package.to_string(), spec.name.to_string());
        // `map`, `filter` and `reduce` type their function by the list's items (section 3.7,
        // "Functions as values"), so their arguments are matched on their own.
        if package == "core" && matches!(fname.as_str(), "map" | "filter" | "reduce") {
            return self.list_function(&spec, receiver, args, callee_span, span);
        }
        // A function's result depends on its arguments alone (section 3.7, "Effects").
        if self.current_function.is_some() && SCRIPT_ONLY.contains(&fname.as_str()) {
            let function = self
                .current_function
                .map(|id| self.signatures[id].name.clone())
                .unwrap_or_default();
            self.report(
                Diagnostic::error(
                    "Z0110",
                    format!("`{fname}` is allowed only in a script, not inside the function `{function}`"),
                )
                .primary(callee_span, "reads or writes outside the arguments")
                .help("a function's result depends on its arguments alone, so it may be cached. Import the data in the script and pass the frame in"),
            );
            return Expr::error(span);
        }

        // Match the arguments to the parameters (section 3.1, "Calls").
        let params: Vec<(String, Ty, bool)> = spec
            .params
            .iter()
            .map(|p| {
                // A positional parameter with a default may be left out, as the table of
                // section 3.4 says of defaults (`t_test`'s second variable, release 0.7.0).
                (
                    p.name.to_string(),
                    Ty::parse(p.ty).unwrap_or(Ty::Unknown),
                    p.option || p.default.is_some(),
                )
            })
            .collect();
        let mut slots: Vec<Option<Expr>> = vec![None; params.len()];
        // The spread that filled each slot, so that an argument written out after it overrides
        // it in silence and a second spread of the same field is Z0405.
        let mut from_spread: Vec<Option<usize>> = vec![None; params.len()];
        let mut spreads: Vec<Spread> = Vec::new();
        let mut rest: Vec<Expr> = Vec::new();
        let mut definitions: Vec<(String, Expr)> = Vec::new();
        let mut order: Vec<Slot> = Vec::new();
        let mut next_positional = 0usize;
        // A frame method called without a receiver inside another frame method's definition is a
        // reducer: the enclosing frame (or its group) is the receiver (section 6).
        let implicit_receiver = receiver.is_none()
            && spec.method
            && self.frame_scope > 0
            && spec.params.first().is_some_and(|p| p.ty == "Frame");
        // The receiver as a message may write it: the name of the binding it is.
        let receiver_name: Option<String> = match receiver.as_ref().map(|r| &r.kind) {
            Some(ExprKind::Binding(id)) => Some(self.bindings[*id].name.clone()),
            _ => None,
        };
        if let Some(r) = receiver {
            if let ExprKind::Binding(id) = &r.kind
                && self.maybe_failed.contains(id)
                && !self.safe.contains(id)
                && !matches!(fname.as_str(), "is" | "type_of" | "print")
            {
                let bound = self.bindings[*id].name.clone();
                self.report(
                    Diagnostic::warning(
                        "W0209",
                        format!("`{bound}` may hold a failed value, so `{fname}` may stop the script"),
                    )
                    .primary(r.span, "a value from `attempt`")
                    .help(format!("guard the call: `if {bound}.is(Failed) {{ ... }}` with a `continue`, `break` or `error` inside, or `if !{bound}.is(Failed) {{ {bound}.{fname}(...) }}`")),
                );
            }
            slots[0] = Some(r);
            order.push(Slot::Param(0));
            next_positional = 1;
        } else if implicit_receiver {
            next_positional = 1;
        }
        // A method on a frame: its column-taking arguments see the receiver's columns.
        let frame_method = spec.method && params.first().is_some_and(|(_, ty, _)| *ty == Ty::Frame);
        // A method on a plot (open decision #106): a mark names variables of the frame its
        // layer draws, which only the run knows, so an expression given where one is taken is
        // kept over that frame's variables and checked against them when the mark is added.
        let plot_method = spec.method && params.first().is_some_and(|(_, ty, _)| *ty == Ty::Plot);
        // The definitions of this call, when each is one value per group, start a list of their
        // own; any other call (a reducer or `sqrt` inside a definition) keeps seeing the list of
        // the `aggregate` it stands in.
        let own_scalar_definitions = frame_method
            && matches!(&spec.rest, Some(Rest::Definitions(ty)) if !takes_columns(&Ty::parse(ty).unwrap_or(Ty::Any)));
        let outer_scalar_definitions = if own_scalar_definitions {
            Some(std::mem::take(&mut self.scalar_definitions))
        } else {
            None
        };
        let mut named_seen = false;
        // An argument mistake in this call; a message that would only follow from it is not added.
        let mut argument_error = false;
        for arg in args {
            match arg {
                ast::Arg::Positional(e) => {
                    if named_seen {
                        self.report(
                            Diagnostic::error("Z0408", "a positional argument after a named one")
                                .primary(e.span, "once one argument is named, the rest must be")
                                .help("write it as `name: value`, or move it before the named arguments"),
                        );
                        continue;
                    }
                    // A function that takes further values takes its options by name alone
                    // (`print(x, ..., sep: Str)`, open decision #95): a value given by place
                    // after its required parameters is one of the further values.
                    let by_place = if matches!(spec.rest, Some(Rest::Values(_))) {
                        params.iter().take_while(|(_, _, option)| !option).count()
                    } else {
                        params.len()
                    };
                    if next_positional < by_place {
                        let (name, ty, _) = &params[next_positional];
                        let lowered = if (frame_method || plot_method)
                            && !implicit_receiver
                            && self.computes_where_a_variable_is_named(e, ty)
                        {
                            argument_error = true;
                            self.report(not_a_variable(
                                e,
                                ty,
                                name,
                                &fname,
                                receiver_name.as_deref(),
                                if args.len() > 1 { "v, ..." } else { "v" },
                                plot_method,
                            ));
                            Expr::error(e.span)
                        } else if fname == "help" && self.dotted_name_to_help(e) {
                            argument_error = true;
                            Expr::error(e.span)
                        } else {
                            self.argument(e, ty, frame_method, plot_method)
                        };
                        slots[next_positional] = Some(lowered);
                        order.push(Slot::Param(next_positional));
                        next_positional += 1;
                    } else if let Some(Rest::Values(ty)) = &spec.rest {
                        let ty = Ty::parse(ty).unwrap_or(Ty::Any);
                        let lowered = self.argument(e, &ty, frame_method, plot_method);
                        order.push(Slot::Rest(rest.len()));
                        rest.push(lowered);
                    } else {
                        let takes = params.len() - usize::from(spec.method);
                        self.report(
                            Diagnostic::error(
                                "Z0407",
                                format!(
                                    "`{fname}` takes {takes} {}, but more were given",
                                    if takes == 1 { "argument" } else { "arguments" }
                                ),
                            )
                            .primary(e.span, "one too many")
                            .help(format!("usage: `{}`", spec.usage())),
                        );
                    }
                }
                ast::Arg::Named {
                    name: arg_name,
                    value,
                } => {
                    named_seen = true;
                    let Some(position) = params.iter().position(|(n, _, _)| *n == arg_name.text)
                    else {
                        argument_error = true;
                        if matches!(spec.rest, Some(Rest::Definitions(_)))
                            && params.len() == usize::from(spec.method)
                        {
                            self.report(
                                Diagnostic::error(
                                    "Z0404",
                                    format!("`{fname}` takes definitions, not options. `{}:` sets an option", arg_name.text),
                                )
                                .primary(arg_name.span, "`:` sets an option, `=` defines")
                                .help(format!("write `{} = ...` to define the column. Usage: `{}`", arg_name.text, spec.usage())),
                            );
                            continue;
                        }
                        let mut d = Diagnostic::error(
                            "Z0404",
                            format!("`{fname}` has no argument called `{}`", arg_name.text),
                        )
                        .primary(arg_name.span, "unknown argument");
                        let names: Vec<&str> = params
                            .iter()
                            .skip(usize::from(spec.method))
                            .map(|(n, _, _)| n.as_str())
                            .collect();
                        // `m.coef(educ:female)`: the name of an interaction written bare
                        // reads as an option called `educ`. A function that takes a term is
                        // told how such a name is given (Language Reference, section 7.2,
                        // "Term names").
                        let as_term = match &value.kind {
                            ast::ExprKind::Name(path)
                                if path.segments.len() == 1
                                    && spec.params.iter().any(|p| p.ty == "Term") =>
                            {
                                Some(format!("{}:{}", arg_name.text, path.segments[0].text))
                            }
                            _ => None,
                        };
                        d = match (did_you_mean(&arg_name.text, names.iter().copied()), as_term) {
                            (Some(near), _) => d.help(format!("did you mean `{near}:`?")),
                            (None, Some(term)) => d.help(format!(
                                "a term with a colon in its name is given as text, `\"{term}\"`. Usage: `{}`",
                                spec.usage()
                            )),
                            (None, None) => d.help(format!("usage: `{}`", spec.usage())),
                        };
                        self.report(d);
                        continue;
                    };
                    if spec.method && position == 0 {
                        self.report(
                            Diagnostic::error(
                                "Z0404",
                                format!(
                                    "`{}` is the receiver of `{fname}`, written before the dot",
                                    arg_name.text
                                ),
                            )
                            .primary(arg_name.span, "not an option")
                            .help(format!("write `{}.{fname}(...)`", arg_name.text)),
                        );
                        continue;
                    }
                    if slots[position].is_some() && from_spread[position].is_none() {
                        self.report(
                            Diagnostic::error(
                                "Z0405",
                                format!("`{}` is given twice", arg_name.text),
                            )
                            .primary(arg_name.span, "the second time")
                            .help("remove one of them"),
                        );
                        continue;
                    }
                    // An argument written out overrides the spread's field (section 3.7).
                    if let Some(s) = from_spread[position].take() {
                        spreads[s].targets.retain(|(_, idx)| *idx != position);
                    }
                    let (_, ty, _) = &params[position];
                    let lowered = if (frame_method || plot_method)
                        && !implicit_receiver
                        && self.computes_where_a_variable_is_named(value, ty)
                    {
                        argument_error = true;
                        self.report(not_a_variable(
                            value,
                            ty,
                            &format!("{}:", arg_name.text),
                            &fname,
                            receiver_name.as_deref(),
                            &format!(
                                "{}{}: v",
                                if args.len() > 1 { "..., " } else { "" },
                                arg_name.text
                            ),
                            plot_method,
                        ));
                        Expr::error(value.span)
                    } else if fname == "help" && self.dotted_name_to_help(value) {
                        argument_error = true;
                        Expr::error(value.span)
                    } else {
                        self.argument(value, ty, frame_method, plot_method)
                    };
                    slots[position] = Some(lowered);
                    order.push(Slot::Param(position));
                }
                ast::Arg::Define {
                    name: def_name,
                    value,
                } => {
                    match &spec.rest {
                        Some(Rest::Definitions(ty)) => {
                            let ty = Ty::parse(ty).unwrap_or(Ty::Any);
                            // A definition of a frame method is an expression over the frame's
                            // variables whatever it must give: a column for `add`, one value per
                            // group for `aggregate`, whose reducers take the frame implicitly.
                            if frame_method {
                                self.frame_scope += 1;
                                let around = slots
                                    .first()
                                    .and_then(|s| s.as_ref())
                                    .and_then(|r| self.schema_of(r));
                                self.definition_schemas.push(around);
                            }
                            let lowered = self.argument(value, &ty, frame_method, plot_method);
                            if frame_method {
                                self.frame_scope -= 1;
                                self.definition_schemas.pop();
                            }
                            let lowered = self.no_nothing(lowered, "defined");
                            if definitions.iter().any(|(n, _)| *n == def_name.text) {
                                self.report(
                                    Diagnostic::error(
                                        "Z0405",
                                        format!("`{}` is defined twice", def_name.text),
                                    )
                                    .primary(def_name.span, "the second time")
                                    .help("give each definition its own name"),
                                );
                                continue;
                            }
                            if !ty.accepts(&lowered.ty) {
                                argument_error = true;
                                // `aggregate` alone reduces its groups; every other verb's
                                // definition is a column or a name of the kind its usage says.
                                let reduces = fname == "aggregate";
                                let message = if reduces {
                                    format!(
                                        "`{}` of `{fname}` gives {}, not one value per group",
                                        def_name.text,
                                        lowered.ty.with_article()
                                    )
                                } else {
                                    format!(
                                        "`{fname}` defines columns from {}, but `{}` is {}",
                                        ty.with_article(),
                                        def_name.text,
                                        lowered.ty.with_article()
                                    )
                                };
                                let help = if reduces {
                                    "a definition reduces the group to one value, as `mean(wage)` or `sd(wage) / sqrt(n())` do. `add` keeps a value per row".to_string()
                                } else {
                                    format!("usage: `{}`", spec.usage())
                                };
                                self.report(
                                    Diagnostic::error("Z0401", message)
                                        .primary(lowered.span, lowered.ty.with_article())
                                        .help(help),
                                );
                                continue;
                            }
                            if !takes_columns(&ty) {
                                self.scalar_definitions
                                    .push((def_name.text.clone(), lowered.ty.clone()));
                            }
                            order.push(Slot::Definition(definitions.len()));
                            definitions.push((def_name.text.clone(), lowered));
                        }
                        _ => {
                            argument_error = true;
                            self.report(
                            Diagnostic::error("Z0404", format!("`{fname}` takes no definitions. `{} = ...` defines a column", def_name.text))
                                .primary(def_name.span, "`=` defines, `:` sets an option")
                                .help(format!("write `{}: ...` for an option. Usage: `{}`", def_name.text, spec.usage())),
                        );
                        }
                    }
                }
                // `..opts`: the record's fields as named arguments, evaluated where the spread
                // stands (section 3.7, "Arguments").
                ast::Arg::Spread(e) => {
                    named_seen = true;
                    let spread = self.expr(e, None);
                    let spread = self.no_nothing(spread, "spread");
                    let Ty::Record(fields) = spread.ty.clone() else {
                        argument_error = true;
                        if spread.ty != Ty::Unknown {
                            self.spread_not_a_record(&spread);
                        }
                        continue;
                    };
                    let index = spreads.len();
                    let mut targets = Vec::new();
                    for (field, field_ty) in &fields {
                        let Some(position) = params.iter().position(|(n, _, _)| n == field) else {
                            argument_error = true;
                            let mut d = Diagnostic::error(
                                "Z0404",
                                format!("`{fname}` has no argument called `{field}`, which the spread supplies"),
                            )
                            .primary(spread.span, format!("supplies `{field}`"));
                            let names: Vec<&str> = params
                                .iter()
                                .skip(usize::from(spec.method))
                                .map(|(n, _, _)| n.as_str())
                                .collect();
                            d = match did_you_mean(field, names.iter().copied()) {
                                Some(near) => d.help(format!("did you mean `{near}`? Only the fields that name arguments can be spread. Usage: `{}`", spec.usage())),
                                None => d.help(format!("usage: `{}`", spec.usage())),
                            };
                            self.report(d);
                            continue;
                        };
                        if spec.method && position == 0 {
                            argument_error = true;
                            self.report(
                                Diagnostic::error(
                                    "Z0404",
                                    format!("`{field}` is the receiver of `{fname}`, written before the dot, and cannot come from a spread"),
                                )
                                .primary(spread.span, format!("supplies `{field}`"))
                                .help(format!("write `{field}.{fname}(...)` and leave `{field}` out of the record")),
                            );
                            continue;
                        }
                        match (&slots[position], from_spread[position]) {
                            // Written out before the spread: the written argument stands.
                            (Some(_), None) => continue,
                            (Some(_), Some(_)) => {
                                self.report(
                                    Diagnostic::error(
                                        "Z0405",
                                        format!("`{field}` is given twice, by two spreads"),
                                    )
                                    .primary(spread.span, format!("supplies `{field}` again"))
                                    .help(format!("write `{field}:` out to say which value is meant, or spread one record only")),
                                );
                                continue;
                            }
                            (None, _) => {}
                        }
                        let (_, ty, _) = &params[position];
                        // A list of variables where one is taken is counted at the call (#87).
                        if !ty.accepts(field_ty) && !(*ty == Ty::Var && *field_ty == Ty::Vars) {
                            argument_error = true;
                            self.report(
                                Diagnostic::error(
                                    "Z0401",
                                    format!(
                                        "`{field}` of `{fname}` must be {}, but the spread gives {}",
                                        ty.with_article(),
                                        field_ty.with_article()
                                    ),
                                )
                                .primary(spread.span, format!("`{field}` is {}", field_ty.with_article()))
                                .help(format!("usage: `{}`", spec.usage())),
                            );
                            continue;
                        }
                        slots[position] = Some(Expr {
                            ty: field_ty.clone(),
                            span: spread.span,
                            kind: ExprKind::FromSpread {
                                spread: index,
                                field: field.clone(),
                            },
                        });
                        from_spread[position] = Some(index);
                        targets.push((field.clone(), position));
                    }
                    order.push(Slot::Spread(index));
                    spreads.push(Spread {
                        value: spread,
                        targets,
                    });
                }
            }
        }
        if let Some(outer) = outer_scalar_definitions {
            self.scalar_definitions = outer;
        }

        for given in slots.iter_mut().flatten().chain(rest.iter_mut()) {
            if given.ty == Ty::Nothing {
                let span = given.span;
                self.report(
                    Diagnostic::error("Z0206", "this gives no value, so it cannot be passed")
                        .primary(span, "its type is Nothing")
                        .help("`print` and the other statements that print or warn return nothing"),
                );
                given.ty = Ty::Unknown;
            }
        }

        if matches!(spec.rest, Some(Rest::Definitions(_)))
            && definitions.is_empty()
            && !argument_error
        {
            self.report(
                Diagnostic::error("Z0406", format!("`{fname}` needs at least one definition"))
                    .primary(callee_span, "nothing defined")
                    .help(format!("usage: `{}`", spec.usage())),
            );
        }
        // A scalar function of `core`, `text` or `time` applies row by row to a column and gives
        // a column (section 3.7, "Columns and scalars"); its parameter types are read as the
        // types of one row. So does a method on a value that is not a frame that returns a
        // scalar (`d.pdf(x)` on a distribution). A function that returns nothing (`assert`)
        // never lifts: a column of nothing is not a value, and a column given to it is a mistake
        // (Z0203 for `assert`, section 5.6). Nor does one that returns a list (`split`): a column
        // holds one row's value, not a list, so the function takes one text and a column given
        // to it is refused as to any other parameter.
        let row_result = match Ty::parse(spec.returns) {
            Some(t) => scalar_type(&t),
            // The return words resolved at the call (`Number`, `Join`, `Same`, `Typed`, …) name
            // one row's value where the arguments are rows.
            None => !matches!(spec.returns, "List" | "Keys" | "Appended" | "NumberList"),
        };
        let liftable = spec.returns != "Nothing"
            && row_result
            && ((matches!(spec.package, "core" | "text" | "time") && !spec.method)
                || (spec.method
                    && params.first().is_some_and(|(_, ty, _)| *ty != Ty::Frame)
                    && Ty::parse(spec.returns).is_some_and(|t| scalar_type(&t))));
        // `instruments:` against the formula of the same call (section 7.1): the instrumented
        // regressors must be regressors, an instrument that is a regressor already is an
        // included one, and what is left must identify the model.
        if let Some(at) = params.iter().position(|(_, ty, _)| *ty == Ty::Instruments)
            && let Some(formula_at) = params.iter().position(|(_, ty, _)| *ty == Ty::Formula)
        {
            self.instruments_against_formula(&mut slots, formula_at, at);
        }
        // Two rules that the types of the parameters do not say, each refused here in the words
        // its function uses when it runs, so that the script does not start (open decision
        // #338, item 2). An option a spread may hand over is known only to the run.
        if spreads.is_empty() {
            let slot_of = |name: &str| params.iter().position(|(p, _, _)| *p == name);
            // `curve` has no curve it draws unasked: `type:` has no default.
            if spec.package == "glm"
                && fname == "curve"
                && slot_of("type").is_some_and(|at| slots[at].is_none())
            {
                self.report(
                    Diagnostic::error("Z0406", "`curve` needs `type:`")
                        .primary(callee_span, "`type:` is missing")
                        .help(
                            "the ROC curve is `type: roc`, the precision–recall curve `type: pr`",
                        ),
                );
            }
            // The size of a page and the notes under a figure are options of a plot's export.
            if spec.package == "results"
                && fname == "export"
                && let Some(exported) = slots[0].as_ref().map(|value| value.ty.clone())
                && matches!(
                    exported,
                    Ty::Table | Ty::Result(_) | Ty::Record(_) | Ty::AnyRecord
                )
            {
                for option in ["size", "notes"] {
                    if let Some(given) = slot_of(option).and_then(|at| slots[at].as_ref()) {
                        self.report(
                            Diagnostic::error(
                                "Z0401",
                                format!(
                                    "`{option}:` belongs to the export of a plot, and this is {}",
                                    // A record by its kind, as the run names it, not by
                                    // its fields.
                                    if matches!(exported, Ty::Record(_) | Ty::AnyRecord) {
                                        "a Record".to_string()
                                    } else {
                                        exported.with_article()
                                    }
                                ),
                            )
                            .primary(given.span, "not used for a table or a result")
                            .help(if option == "size" {
                                "leave `size:` out. A table takes the width of the page of the document it is put in"
                            } else {
                                "leave `notes:` out. The notes of a table are the lines under it, and they are always written"
                            }),
                        );
                    }
                }
            }
        }
        let lifts = |ty: &Ty, given: &Ty| -> bool {
            liftable && scalar_type(ty) && matches!(given, Ty::Column(inner) if ty.accepts(inner))
        };
        let mut lifted = false;
        // Required arguments, and the type of each given one.
        for (i, (pname, ty, option)) in params.iter().enumerate() {
            if i == 0 && implicit_receiver {
                continue;
            }
            if let Some(given) = &slots[i]
                && lifts(ty, &given.ty)
            {
                lifted = true;
                continue;
            }
            match &slots[i] {
                None if !option => {
                    self.report(
                        Diagnostic::error("Z0406", format!("`{fname}` needs `{pname}`"))
                            .primary(callee_span, format!("`{pname}` is missing"))
                            .help(format!("usage: `{}`", spec.usage())),
                    );
                }
                // A bare `NA` as an argument stands for "not given". Where a required argument
                // names a variable, variables, a formula or its terms, no value can stand in
                // its place, so the call has left it out and is refused as such before anything
                // runs. (Until release 0.10.0 the `NA` reached the function, and `mean`,
                // `tabulate`, `t_test`, `label` and `dataset` ended in an internal error.)
                Some(given) if !option && matches!(given.kind, ExprKind::Na) && names_only(ty) => {
                    self.report(
                        Diagnostic::error("Z0406", format!("`{fname}` needs `{pname}`"))
                            .primary(given.span, "`NA` names nothing")
                            .help(format!("usage: `{}`", spec.usage())),
                    );
                }
                // A single value where a condition over the rows is wanted (Z0203, section 5.6).
                Some(given)
                    if matches!(ty, Ty::Column(inner) if **inner == Ty::Bool)
                        && matches!(given.ty, Ty::Bool | Ty::Na) =>
                {
                    self.report(
                        Diagnostic::error(
                            "Z0203",
                            format!(
                                "`{fname}` needs a condition that is true or false in every row, but this is {}",
                                if given.ty == Ty::Na { "NA".to_string() } else { "a single Bool".to_string() }
                            ),
                        )
                        .primary(given.span, "not a condition over the rows")
                        .help("a condition is an expression over the frame's variables, such as `hours > 40`. `is_missing(x)` tests for a missing value"),
                    );
                }
                // `assert` on a column (Z0203, section 5.6): one Bool is wanted, and a column of
                // Bools is reduced to one with `all` or `any`.
                Some(given)
                    if fname == "assert"
                        && pname == "condition"
                        && matches!(given.ty, Ty::Column(_)) =>
                {
                    self.report(
                        Diagnostic::error(
                            "Z0203",
                            format!(
                                "`assert` needs one Bool, but this is {}",
                                given.ty.with_article()
                            ),
                        )
                        .primary(given.span, "a column, not one value")
                        .help("reduce the column to one Bool: `assert(all(d[\"x\"] > 0), ...)` checks every row, `any` checks for one"),
                    );
                }
                // A list of variables where one is taken (open decision #87).
                Some(given) if *ty == Ty::Var && given.ty == Ty::Vars => {
                    self.one_variable_list(pname, &fname, given);
                }
                // An optional variable of the function around the call, `group: Var?`, asked
                // whether the caller left it out (section 5.3, "Optional without a default";
                // open decision #341): it is `NA` then, and `is_missing` says so.
                Some(given)
                    if spec.package == "core"
                        && fname == "is_missing"
                        && matches!(given.ty, Ty::Var | Ty::Vars)
                        && matches!(&given.kind, ExprKind::Binding(id) if self.optional_variables.contains(id)) =>
                    {}
                Some(given) if !ty.accepts(&given.ty) => {
                    let (message, label) = if spec.method && i == 0 {
                        (
                            format!("`{fname}` cannot be called on {}", given.ty.with_article()),
                            format!("this is {}", given.ty.with_article()),
                        )
                    } else {
                        (
                            format!(
                                "`{pname}` of `{fname}` must be {}, but this is {}",
                                ty.with_article(),
                                given.ty.with_article()
                            ),
                            given.ty.with_article(),
                        )
                    };
                    let help = match ty {
                        // `dataset` takes a name that is no variable of any frame: the name
                        // of a shipped dataset (release 0.9.0, step 38e).
                        Ty::Var if fname == "dataset" => {
                            "name the dataset without quotes, as in `dataset(wages)`. `datasets()` lists them".to_string()
                        }
                        // `help` takes a name that is no variable either.
                        _ if fname == "help" => {
                            "write the name of a function or a package, as in `help(reg)`, or its name in quotes, as in `help(\"dist.normal\")`".to_string()
                        }
                        // A function that takes a causal graph names a node of the graph
                        // (release 0.10.0, steps 14 and 15).
                        Ty::Var if params.iter().any(|(_, t, _)| *t == Ty::Dag) => {
                            "name one node of the graph, without quotes".to_string()
                        }
                        Ty::Var => "name a variable of the frame, without quotes".to_string(),
                        Ty::Vars => {
                            "name the variables in a list, as in `[lwage, educ]`".to_string()
                        }
                        // A variable is tested only for having been left out (open decision
                        // #341).
                        _ if spec.package == "core"
                            && fname == "is_missing"
                            && matches!(given.ty, Ty::Var | Ty::Vars) =>
                        {
                            "only an optional parameter, as in `group: Var?`, can be asked whether the caller left it out. Inside a frame's method, `is_missing(x)` tests the values of a column".to_string()
                        }
                        _ => format!("usage: `{}`", spec.usage()),
                    };
                    self.report(
                        Diagnostic::error("Z0401", message)
                            .primary(given.span, label)
                            .help(help),
                    );
                }
                _ => {}
            }
        }
        if let Some(Rest::Values(rest_ty)) = &spec.rest {
            let rest_ty = Ty::parse(rest_ty).unwrap_or(Ty::Any);
            for given in &rest {
                if lifts(&rest_ty, &given.ty) {
                    lifted = true;
                } else if !rest_ty.accepts(&given.ty) {
                    self.report(
                        Diagnostic::error(
                            "Z0401",
                            format!(
                                "every further argument of `{fname}` must be {}, but this is {}",
                                rest_ty.with_article(),
                                given.ty.with_article()
                            ),
                        )
                        .primary(given.span, given.ty.with_article())
                        .help(format!("usage: `{}`", spec.usage())),
                    );
                }
            }
        }
        // `Join` (section 3.7, "Joining types"): the one type of every argument, `coalesce`'s rule;
        // types that do not join are an error naming both (Z0214). A bare word chooses among an
        // option's words and is no value to join (`fill_missing(x, method: forward)`), and a
        // function that takes a column whole and is not lifted gives a column when given one.
        let mut joined_a_column = false;
        let mut ty = if spec.returns == "Join" {
            let mut joined: Option<Ty> = None;
            let mut failed = false;
            for given in slots.iter().flatten().chain(rest.iter()) {
                if matches!(given.kind, ExprKind::Word(_)) {
                    continue;
                }
                let row_ty = match &given.ty {
                    Ty::Column(inner) => {
                        joined_a_column = true;
                        (**inner).clone()
                    }
                    other => other.clone(),
                };
                joined = Some(match &joined {
                    None => row_ty,
                    Some(so_far) => match Ty::join(so_far, &row_ty) {
                        Some(j) => j,
                        None => {
                            failed = true;
                            self.report(
                                Diagnostic::error(
                                    "Z0214",
                                    format!(
                                        "`{fname}` needs values of one type, but these are {} and {}",
                                        so_far.with_article(),
                                        row_ty.with_article()
                                    ),
                                )
                                .primary(given.span, row_ty.with_article())
                                .help("Int and Float join as Float, and NA fits any type. Convert with `to` where a mixture is meant"),
                            );
                            break;
                        }
                    },
                });
            }
            if failed {
                Ty::Unknown
            } else {
                match joined {
                    Some(Ty::Na) | None => Ty::Unknown,
                    Some(t) => t,
                }
            }
        // `Typed` (`to`): the type named by the argument of type `Type`, as a column when the
        // receiver is one; unknown when the type is not written as a name.
        } else if spec.returns == "Typed" {
            let named = slots.iter().flatten().find_map(|e| match &e.kind {
                ExprKind::TypeName { name, .. } => Some(name.as_str()),
                _ => None,
            });
            let target = match named {
                Some("Category") => Ty::Column(Box::new(Ty::Unknown)),
                Some(name) => Ty::parse(name).unwrap_or(Ty::Unknown),
                None => Ty::Unknown,
            };
            let receiver_is_column = slots
                .first()
                .and_then(|s| s.as_ref())
                .is_some_and(|e| matches!(e.ty, Ty::Column(_)));
            // `to(column, List)` is the list of the column's values, not a column of lists
            // (open decision #168): a list of the row type; a list given is itself.
            if named == Some("List") {
                match slots.first().and_then(|s| s.as_ref()).map(|e| e.ty.clone()) {
                    Some(Ty::Column(inner)) => Ty::List(inner),
                    Some(list @ Ty::List(_)) => list,
                    _ => Ty::List(Box::new(Ty::Unknown)),
                }
            } else {
                match (receiver_is_column, &target) {
                    (true, Ty::Column(_)) | (false, _) => target,
                    (true, t) => Ty::Column(Box::new(t.clone())),
                }
            }
        // `ByTerm<A, B>` (a result method of question 4): A when a term is named, or when the
        // receiver is a test's result, which has one value; B over every term; unknown for a
        // receiver of the interface type, whose kind is not known.
        } else if let Some(inner) = spec
            .returns
            .strip_prefix("ByTerm<")
            .and_then(|r| r.strip_suffix('>'))
        {
            let (one, all) = split_top_level(inner);
            let term_given = params
                .iter()
                .position(|(n, _, _)| n == "term")
                .is_some_and(|i| slots[i].is_some());
            let receiver_ty = slots.first().and_then(|s| s.as_ref()).map(|e| e.ty.clone());
            match (term_given, receiver_ty) {
                (true, _) => Ty::parse(one).unwrap_or(Ty::Unknown),
                // The intervals of a test's result are a table, as a fit's are: of its
                // estimate and its effect size, or of the rows of `posthoc`. Typed as the
                // one value, `t.ci()[1]` passed the check and stopped the run with an
                // internal error (release 0.8.0, step 20g).
                (false, Some(Ty::Result(Some(ResultKind::TestResult)))) if spec.name == "ci" => {
                    Ty::parse(all).unwrap_or(Ty::Unknown)
                }
                (false, Some(Ty::Result(Some(ResultKind::TestResult)))) => {
                    Ty::parse(one).unwrap_or(Ty::Unknown)
                }
                (false, Some(Ty::Result(None))) => Ty::Unknown,
                _ => Ty::parse(all).unwrap_or(Ty::Unknown),
            }
        // `ByFit<A, B>` (`fit_measures`; release 0.9.0, step 8a): A for a least-squares fit, B
        // for a fit by maximum likelihood, whose measures are not the same ones; unknown for a
        // receiver of the interface type, whose kind is not known.
        } else if let Some(inner) = spec
            .returns
            .strip_prefix("ByFit<")
            .and_then(|r| r.strip_suffix('>'))
        {
            let (least_squares, likelihood) = split_top_level(inner);
            match slots.first().and_then(|s| s.as_ref()).map(|e| e.ty.clone()) {
                Some(Ty::Result(Some(ResultKind::GlmFit))) => {
                    Ty::parse(likelihood).unwrap_or(Ty::Unknown)
                }
                Some(Ty::Result(None)) | None => Ty::Unknown,
                _ => Ty::parse(least_squares).unwrap_or(Ty::Unknown),
            }
        // `Number` (section 3.7): Int when every number given is an Int, Float otherwise.
        // `Element` (`first`, `last`): the type of the first argument's items; `Same`
        // (`reversed`): the first argument's type; `Appended` (`append`): a list of the join of the
        // items' type and the item added (section 3.7, "Joining types"; Z0214 when they do not).
        } else if spec.returns == "Element" {
            match slots.first().and_then(|s| s.as_ref()).map(|e| &e.ty) {
                // Of a column, the type of one row's value (open decision #168).
                Some(Ty::List(inner) | Ty::Column(inner)) => one_item(inner),
                _ => Ty::Unknown,
            }
        // `Keys` (`keys`): the field names of a record as `List<Str>`, the keys of a mapping as a
        // list of its key type.
        } else if spec.returns == "Keys" {
            match slots.first().and_then(|s| s.as_ref()).map(|e| &e.ty) {
                Some(Ty::Record(_) | Ty::AnyRecord) => Ty::List(Box::new(Ty::Str)),
                Some(Ty::Mapping(k, _)) => Ty::List(k.clone()),
                _ => Ty::Unknown,
            }
        } else if spec.returns == "Same" {
            slots
                .first()
                .and_then(|s| s.as_ref())
                .map_or(Ty::Unknown, |e| e.ty.clone())
        } else if spec.returns == "Appended" {
            let items = match slots.first().and_then(|s| s.as_ref()).map(|e| &e.ty) {
                Some(Ty::List(inner)) => (**inner).clone(),
                _ => Ty::Unknown,
            };
            match slots.get(1).and_then(|s| s.as_ref()) {
                // An empty list, `[]`, takes the type of the item added.
                Some(added) if matches!(items, Ty::Any | Ty::Unknown) => {
                    Ty::List(Box::new(added.ty.clone()))
                }
                Some(added) => match Ty::join(&items, &added.ty) {
                    Some(joined) => Ty::List(Box::new(joined)),
                    None => {
                        self.report(
                            Diagnostic::error(
                                "Z0214",
                                format!(
                                    "`append` adds {} to a list of {}, which have no one type",
                                    added.ty.with_article(),
                                    items.with_article()
                                ),
                            )
                            .primary(added.span, added.ty.with_article())
                            .help("a list holds values of one type. Int and Float join as Float, and NA fits any list. Convert with `to` where a mixture is meant"),
                        );
                        Ty::Unknown
                    }
                },
                None => Ty::List(Box::new(items)),
            }
        } else if spec.package == "data"
            && matches!(spec.name, "min" | "max")
            && let Some(extreme) = self.extreme_type(&spec, &slots)
        {
            // The smallest and the largest of a variable have the variable's type (open
            // decision #96): a date or a time for one of dates or times, an Int for Ints, a
            // Float for the rest; where the checker does not know the variable, the run says.
            extreme
        } else if let Some(resolved) = self.option_result_type(&spec, &slots) {
            // A result whose type an option decides (`rank`, `running`): the one type the
            // option written gives, not the union of all of them (release 0.8.0, step 20f).
            resolved
        } else if spec.returns == "Number" || spec.returns == "NumberList" {
            let numbers = slots
                .iter()
                .flatten()
                .chain(rest.iter())
                .map(|e| match &e.ty {
                    Ty::Column(inner) => (**inner).clone(),
                    other => other.clone(),
                })
                .filter(|t| matches!(t, Ty::Int | Ty::Float | Ty::Unknown));
            let mut result = Ty::Int;
            for t in numbers {
                match t {
                    Ty::Unknown => {
                        result = Ty::Unknown;
                        break;
                    }
                    Ty::Float => result = Ty::Float,
                    _ => {}
                }
            }
            // `NumberList` (`seq`): a list of that number type.
            if spec.returns == "NumberList" && result != Ty::Unknown {
                Ty::List(Box::new(result))
            } else {
                result
            }
        } else {
            let declared = Ty::parse(spec.returns).unwrap_or(Ty::Unknown);
            // A reducer whose `p:` takes one probability or a list of them (`quantile`) gives
            // one value or a list of them, by what it was given.
            let given_list = spec.params.iter().enumerate().any(|(i, p)| {
                p.ty == "Float | List"
                    && matches!(
                        slots.get(i).and_then(|s| s.as_ref()).map(|e| &e.ty),
                        Some(Ty::List(_))
                    )
            });
            if given_list && !matches!(declared, Ty::List(_) | Ty::Unknown) {
                Ty::List(Box::new(declared))
            } else if let Ty::Union(members) = &declared
                && let [Ty::List(_), Ty::Column(_)] = members.as_slice()
            {
                // A function declared to return `List<T> | Column<T>` (`p_adjust`) gives back
                // what its first argument is: a column for a column, so that it defines a
                // variable inside `add`, and a list for a list. An argument whose type is not
                // known here leaves the result to the run.
                match slots.first().and_then(|s| s.as_ref()).map(|e| &e.ty) {
                    Some(Ty::Column(_)) => members[1].clone(),
                    Some(Ty::List(_)) => members[0].clone(),
                    _ => Ty::Unknown,
                }
            } else {
                declared
            }
        };
        // A lifted call gives a column, whatever its row type: with a row type not yet known (a
        // column of a frame whose schema the checker does not see before 0.6.0) the result is
        // `Column<Unknown>`, so that an enclosing scalar function lifts over it in turn
        // (`min(max(w["educ"], 10), 14)`) and does not receive the column whole.
        if (lifted || joined_a_column) && !matches!(ty, Ty::Column(_)) {
            ty = Ty::Column(Box::new(ty));
        }
        // A call one of whose arguments was refused is not the call the script meant: what
        // it gives is not known, so that nothing more is said of the expression around it.
        // Without this, `-m.coef(a:b)` was told that a Mapping cannot be negated, ahead of
        // the refusal of `a:` that is its cause.
        if argument_error {
            ty = Ty::Unknown;
        }
        let _ = expected;
        self.called.push((package.clone(), fname.clone()));
        // The code a body gives `warn` or `note`, for the page of a built-in written in Zeff
        // (Engine and Project Specification, section 9.1, "Warnings and notes").
        if package == "core"
            && matches!(fname.as_str(), "warn" | "note")
            && let Some(position) = spec.params.iter().position(|p| p.name == "code")
            && let Some(Expr {
                kind: ExprKind::Str(code),
                ..
            }) = slots.get(position).and_then(Option::as_ref)
            && !self.raised_codes.contains(code)
        {
            self.raised_codes.push(code.clone());
        }
        // The code and the argument a built-in's body gives `error` (open decision #89): for
        // the engine's own functions alone, so that a body written in Zeff refuses an argument
        // under the code a body written in Rust gives; a script's error is Z0001 (section 5.4).
        if package == "core" && fname == "error" {
            let given = |name: &str| {
                spec.params
                    .iter()
                    .position(|p| p.name == name)
                    .and_then(|i| slots.get(i).and_then(Option::as_ref))
            };
            let mut refused: Vec<(&str, Span)> = Vec::new();
            for name in ["code", "argument"] {
                if let Some(expr) = given(name)
                    && !self.builtin_file
                {
                    refused.push((name, expr.span));
                }
            }
            let code = match given("code") {
                Some(Expr {
                    kind: ExprKind::Str(code),
                    ..
                }) if self.builtin_file => Some(code.clone()),
                _ => None,
            };
            for (name, at) in refused {
                self.report(
                    Diagnostic::error(
                        "Z0404",
                        format!("`{name}:` of `error` is for the engine's own functions. A script's error is Z0001"),
                    )
                    .primary(at, "not taken in a script")
                    .help("write `error(message)`. Only a warning takes a code in a script, one of the engine's warning codes, as in `warn(message, code: W0205)`"),
                );
            }
            if let Some(code) = code
                && !self.raised_error_codes.contains(&code)
            {
                self.raised_error_codes.push(code);
            }
        }
        let is_iterate = package == "core" && fname == "iterate";
        // `len`, `type_of` and `is` look at a range as it is: its count from its ends, and its
        // own type. Every other built-in function is given the list.
        if package == "core" && matches!(fname.as_str(), "len" | "type_of" | "is") {
            for slot in slots.iter_mut().flatten() {
                if let ExprKind::Listed(_) = &slot.kind {
                    let listed = std::mem::replace(slot, Expr::error(span));
                    if let ExprKind::Listed(inner) = listed.kind {
                        *slot = *inner;
                    }
                }
            }
        }
        let lowered = Expr {
            ty,
            span,
            kind: ExprKind::Call(Call {
                package,
                name: fname,
                on: spec.on().to_string(),
                callee_span,
                args: slots,
                rest,
                definitions,
                spreads,
                order,
                lifted,
                liftable,
                scalar_params: params.iter().map(|(_, ty, _)| scalar_type(ty)).collect(),
                rest_scalar: matches!(&spec.rest, Some(Rest::Values(ty)) if Ty::parse(ty).is_some_and(|t| scalar_type(&t))),
                signature: Box::new(CallSignature {
                    var: params.iter().map(|(_, ty, _)| *ty == Ty::Var).collect(),
                    names: params.iter().map(|(n, _, _)| n.to_string()).collect(),
                    types: spec.params.iter().map(|p| p.ty.to_string()).collect(),
                    required: params.iter().map(|(_, _, optional)| !*optional).collect(),
                }),
                implicit_receiver,
                by_slot: params.iter().position(|(n, _, _)| n == "by"),
                returns: spec.returns.to_string(),
            }),
        };
        let lowered = self.schema_pass(lowered, &params, frame_method);
        if is_iterate {
            return self.finish_iterate(lowered);
        }
        lowered
    }

    /// The type `min` or `max` of a frame gives for the variable it is asked of: the variable's
    /// own for a `Date`, a `DateTime` or an Int, a Float for any other number, and unknown where
    /// the checker knows neither the variable's type nor the frame's schema, which is then the
    /// run's to say. The frame is the one the call is written on, or, for a reducer inside a
    /// definition, the one the definition is written on. `None` where no variable is named.
    fn extreme_type(
        &self,
        spec: &zeff_registry::FunctionSpec,
        slots: &[Option<Expr>],
    ) -> Option<Ty> {
        let at = spec.params.iter().position(|p| p.name == "var")?;
        let var = slots.get(at)?.as_ref()?;
        let known: Option<Ty> = match (&var.ty, &var.kind) {
            (Ty::Column(inner), _) if **inner != Ty::Unknown => Some(inner.as_ref().clone()),
            (_, ExprKind::Var(name)) => {
                let schema = match slots.first().and_then(|s| s.as_ref()) {
                    Some(frame) => self.schema_of(frame),
                    None => self.definition_schemas.last().cloned().flatten(),
                };
                schema.and_then(|s| s.column(name).cloned())
            }
            _ => None,
        };
        Some(match known {
            Some(ty @ (Ty::Date | Ty::DateTime | Ty::Int)) => ty,
            Some(Ty::Float | Ty::Bool) => Ty::Float,
            _ => Ty::Unknown,
        })
    }

    /// The result of a function whose type depends on an option (release 0.8.0, step 20f): the
    /// catalogue and the registry give such a result as a union, `Column<Float> | Column<Int>`,
    /// and each page gives one type to an option; an expression is typed by the option
    /// written, or by the default where none is, so that `rank(x) / n()` is arithmetic on a
    /// column of numbers and not on "one type or another".
    ///
    /// * `rank(x, ties:)`: Floats under `average`, the default, since a tied rank may end in
    ///   a half; Ints under `min`, `max` and `first`.
    /// * `running(x, stat:)`: under `sum` the type of `x`, Int for Int and Float for Float;
    ///   Floats under `product`.
    /// * `row(vars, stat:)`: Floats under `mean` and `sum`; Ints under `n_missing`, a count
    ///   (release 0.9.0, step 31c), so that `row(vars, stat: n_missing) == 0` compares whole
    ///   numbers.
    ///
    /// Where the option is not a word written in the call (it comes from a record of
    /// options), or the type of `x` is not known before the run, the result is a column whose
    /// row type the run decides, which every operator takes. `None` for any other function.
    fn option_result_type(
        &self,
        spec: &zeff_registry::FunctionSpec,
        slots: &[Option<Expr>],
    ) -> Option<Ty> {
        if spec.package != "data" || !matches!(spec.name, "rank" | "running" | "row") {
            return None;
        }
        // The word an option was given: `Some(None)` where it is not written, `None` where it
        // is written as something other than a word.
        let word = |name: &str| -> Option<Option<&str>> {
            let at = spec.params.iter().position(|p| p.name == name)?;
            match slots.get(at).and_then(|s| s.as_ref()) {
                None => Some(None),
                Some(given) => match &given.kind {
                    ExprKind::Word(word) => Some(Some(word.as_str())),
                    _ => None,
                },
            }
        };
        let column = |row: Ty| Ty::Column(Box::new(row));
        Some(match spec.name {
            "rank" => match word("ties") {
                Some(None | Some("average")) => column(Ty::Float),
                Some(Some("min" | "max" | "first")) => column(Ty::Int),
                _ => column(Ty::Unknown),
            },
            "row" => match word("stat") {
                Some(Some("mean" | "sum")) => column(Ty::Float),
                Some(Some("n_missing")) => column(Ty::Int),
                _ => column(Ty::Unknown),
            },
            _ => match word("stat") {
                Some(Some("product")) => column(Ty::Float),
                Some(Some("sum")) => {
                    // The row type of `x`: its own where it is typed, the frame's where it is
                    // a variable of a frame whose schema is known.
                    let x = slots.first().and_then(|s| s.as_ref());
                    let known = match x.map(|e| (&e.ty, &e.kind)) {
                        Some((Ty::Column(inner), _)) if **inner != Ty::Unknown => {
                            Some(inner.as_ref().clone())
                        }
                        Some((_, ExprKind::Var(name))) => self
                            .definition_schemas
                            .last()
                            .cloned()
                            .flatten()
                            .and_then(|schema| schema.column(name).cloned()),
                        _ => None,
                    };
                    match known {
                        Some(ty @ (Ty::Int | Ty::Float)) => column(ty),
                        _ => column(Ty::Unknown),
                    }
                }
                _ => column(Ty::Unknown),
            },
        })
    }

    // ----- the schema pass (section 11, "Checking before running"; step 20) -----

    /// The schema of a frame-valued expression, when the checker knows it: a binding's, or the
    /// one recorded for the expression that makes the frame.
    fn schema_of(&self, expr: &Expr) -> Option<Rc<FrameSchema>> {
        match &expr.kind {
            ExprKind::Binding(id) => self.binding_schemas.get(id).cloned(),
            _ => self.frame_schemas.get(&expr.span).cloned(),
        }
    }

    /// After a call is lowered: the schema of the frame it makes (`import` of a file whose
    /// schema the engine gives, `dataset`, `frame`), recorded under the call; and, for a method
    /// on a frame whose schema is known, every variable named in its arguments checked against
    /// the frame's columns.
    fn schema_pass(
        &mut self,
        lowered: Expr,
        params: &[(String, Ty, bool)],
        frame_method: bool,
    ) -> Expr {
        let ExprKind::Call(call) = &lowered.kind else {
            return lowered;
        };
        let made: Option<FrameSchema> = match (call.package.as_str(), call.name.as_str()) {
            ("data", "import") => self.import_schema(call, params),
            ("datasets", "dataset") => match call.args.first() {
                Some(Some(Expr {
                    kind: ExprKind::Var(name),
                    ..
                })) => self.schemas.and_then(|s| s.dataset(name)),
                _ => None,
            },
            ("data", "frame") => Some(FrameSchema {
                columns: call
                    .definitions
                    .iter()
                    .map(|(name, value)| {
                        let ty = match &value.ty {
                            Ty::Column(inner) | Ty::List(inner) => (**inner).clone(),
                            other => other.clone(),
                        };
                        (name.clone(), ty)
                    })
                    .collect(),
                origin: "the frame".to_string(),
                from_last_run: false,
                facts: Vec::new(),
                // Written out as lists of one length, the frame has that many rows.
                rows: {
                    let lengths: Vec<usize> = call
                        .definitions
                        .iter()
                        .filter_map(|(_, value)| match &value.kind {
                            ExprKind::List(items) => Some(items.len()),
                            _ => None,
                        })
                        .collect();
                    match lengths.first() {
                        Some(first)
                            if lengths.len() == call.definitions.len()
                                && lengths.iter().all(|n| n == first) =>
                        {
                            Some(*first as u64)
                        }
                        _ => None,
                    }
                },
                rows_last_run: false,
            }),
            ("data", "to_wide") => {
                self.run_time_step(call, "`to_wide`", "its columns depend on the data")
            }
            _ if lowered.ty == Ty::Frame => self.verb_schema(call, &SchemaEnv::new()),
            _ => None,
        };
        if let Some(schema) = made {
            self.frame_schemas.insert(lowered.span, Rc::new(schema));
        }
        // Inside a function body: every `Var` parameter a method on a frame parameter touches,
        // in an argument, a formula or a condition, noted for the calls (section 3.7).
        if frame_method
            && self.current_function.is_some()
            && let Some(Some(receiver)) = call.args.first()
            && matches!(&receiver.kind, ExprKind::Binding(id) if self.bindings[*id].kind == BindingKind::Parameter)
        {
            let mut vars: Vec<BindingId> = Vec::new();
            for arg in call.args.iter().skip(1).flatten() {
                self.var_parameters_in(arg, &mut vars);
            }
            for (_, value) in &call.definitions {
                self.var_parameters_in(value, &mut vars);
            }
            for var in vars {
                self.note_var_use(receiver, var);
            }
        }
        if frame_method
            && let Some(Some(receiver)) = call.args.first()
            && let Some(schema) = self.schema_of(receiver)
        {
            let shown = match &receiver.kind {
                ExprKind::Binding(id) => self.bindings[*id].name.clone(),
                _ => schema.origin.clone(),
            };
            // The names this call defines count as its columns: a later definition may name
            // an earlier one (section 3.7, "Definitions in one call").
            let defined: Vec<String> = call.definitions.iter().map(|(n, _)| n.clone()).collect();
            for (i, (_, ty, _)) in params.iter().enumerate().skip(1) {
                if let Some(Some(arg)) = call.args.get(i) {
                    self.check_variable_argument(arg, ty, &schema, &shown, receiver, i);
                    self.check_frame_names(arg, &schema, &shown, &defined, false);
                }
            }
            for (_, value) in &call.definitions {
                self.check_frame_names(value, &schema, &shown, &defined, false);
            }
        }
        lowered
    }

    /// An `import` whose arguments are all literals asked of the engine: its schema when the
    /// file exists, a note that the frame is checked at run time when it does not, the error
    /// when the path cannot be read; `None` without an answer (an option computed, or no
    /// engine behind the checker).
    fn import_schema(&mut self, call: &Call, params: &[(String, Ty, bool)]) -> Option<FrameSchema> {
        let schemas = self.schemas?;
        // The arguments by the names of the parameters: the signature is put together from
        // the readers' options, and an option this pass does not know is no literal it can
        // send, so the run reads the file.
        const KNOWN: [&str; 21] = [
            "path",
            "format",
            "file",
            "columns",
            "records",
            "catalog",
            "table",
            "widths",
            "positions",
            "sheet",
            "range",
            "delim",
            "quote",
            "decimal",
            "header",
            "skip",
            "encoding",
            "na_values",
            "types",
            "names",
            "thousands",
        ];
        for (i, (name, _, _)) in params.iter().enumerate() {
            if !KNOWN.contains(&name.as_str()) && call.args.get(i).is_some_and(Option::is_some) {
                return None;
            }
        }
        let literal = |name: &str| -> Option<&Expr> {
            let i = params.iter().position(|(n, _, _)| n == name)?;
            call.args.get(i).and_then(|a| a.as_ref())
        };
        let text = |name: &str| -> Result<Option<String>, ()> {
            match literal(name) {
                None => Ok(None),
                Some(Expr {
                    kind: ExprKind::Str(s),
                    ..
                }) => Ok(Some(s.clone())),
                Some(_) => Err(()),
            }
        };
        let mut request = ImportRequest {
            header: true,
            ..ImportRequest::default()
        };
        request.path = text("path").ok()??;
        request.format = text("format").ok()?;
        request.delim = text("delim").ok()?;
        match literal("header") {
            None => {}
            Some(Expr {
                kind: ExprKind::Bool(b),
                ..
            }) => request.header = *b,
            Some(_) => return None,
        }
        match literal("skip") {
            None => {}
            Some(Expr {
                kind: ExprKind::Int(i),
                ..
            }) => request.skip = *i,
            Some(_) => return None,
        }
        match literal("na_values") {
            None => {}
            Some(Expr {
                kind: ExprKind::List(items),
                ..
            }) => {
                for item in items {
                    request.na_values.push(match &item.kind {
                        ExprKind::Str(s) => s.clone(),
                        ExprKind::Int(i) => i.to_string(),
                        ExprKind::Float(x) => {
                            if x.fract() == 0.0 && x.abs() < 1e15 {
                                format!("{}", *x as i64)
                            } else {
                                format!("{x}")
                            }
                        }
                        ExprKind::Unary {
                            op: UnaryOp::Neg,
                            operand,
                        } => match &operand.kind {
                            ExprKind::Int(i) => format!("-{i}"),
                            ExprKind::Float(x) => format!("-{x}"),
                            _ => return None,
                        },
                        _ => return None,
                    });
                }
            }
            Some(_) => return None,
        }
        match literal("types") {
            None => {}
            Some(Expr {
                kind: ExprKind::Record(fields),
                ..
            }) => {
                for field in fields {
                    match field {
                        RecordField::Named(
                            name,
                            Expr {
                                kind: ExprKind::TypeName { name: ty, format },
                                ..
                            },
                        ) => request
                            .types
                            .push((name.clone(), ty.clone(), format.clone())),
                        _ => return None,
                    }
                }
            }
            Some(_) => return None,
        }
        match literal("names") {
            None => {}
            Some(Expr {
                kind: ExprKind::Word(w),
                ..
            }) => request.snake_names = w == "snake",
            Some(Expr {
                kind: ExprKind::List(items),
                ..
            }) => {
                let mut names = Vec::with_capacity(items.len());
                for item in items {
                    match &item.kind {
                        ExprKind::Str(s) => names.push(s.clone()),
                        _ => return None,
                    }
                }
                request.names_list = Some(names);
            }
            Some(_) => return None,
        }
        // A whole number as written, a negative one included.
        let whole = |e: &Expr| -> Option<i64> {
            match &e.kind {
                ExprKind::Int(i) => Some(*i),
                ExprKind::Unary {
                    op: UnaryOp::Neg,
                    operand,
                } => match &operand.kind {
                    ExprKind::Int(i) => i.checked_neg(),
                    _ => None,
                },
                _ => None,
            }
        };
        match literal("widths") {
            None => {}
            Some(Expr {
                kind: ExprKind::List(items),
                ..
            }) => request.widths = Some(items.iter().map(whole).collect::<Option<Vec<_>>>()?),
            Some(_) => return None,
        }
        match literal("positions") {
            None => {}
            Some(Expr {
                kind: ExprKind::List(items),
                ..
            }) => {
                let mut positions = Vec::with_capacity(items.len());
                for item in items {
                    match &item.kind {
                        ExprKind::List(pair) if pair.len() == 2 => {
                            positions.push((whole(&pair[0])?, whole(&pair[1])?));
                        }
                        _ => return None,
                    }
                }
                request.positions = Some(positions);
            }
            Some(_) => return None,
        }
        // `columns:` as the names written, a range as `first..last`, as the readers take them.
        match literal("columns") {
            None => {}
            Some(given) => {
                let mut names = Vec::new();
                let items: Vec<&Expr> = match &given.kind {
                    ExprKind::List(items) => items.iter().collect(),
                    _ => vec![given],
                };
                for item in items {
                    match &item.kind {
                        ExprKind::Var(name) => names.push(name.clone()),
                        ExprKind::Vars(more) => names.extend(more.iter().cloned()),
                        _ => return None,
                    }
                }
                request.columns = Some(names);
            }
        }
        request.records = text("records").ok()?;
        // The catalogue of formats a SAS file is read with gives value labels, which no
        // column's name or type rests on: the check asks for the columns without it,
        // whatever `catalog:` is given, and a catalogue that is not there or not one is the
        // run's to refuse.
        request.file = text("file").ok()?;
        request.table = text("table").ok()?;
        request.quote = text("quote").ok()?;
        request.decimal = text("decimal").ok()?;
        request.thousands = text("thousands").ok()?;
        request.encoding = text("encoding").ok()?;
        match literal("sheet") {
            None => {}
            Some(Expr {
                kind: ExprKind::Str(s),
                ..
            }) => request.sheet_name = Some(s.clone()),
            Some(Expr {
                kind: ExprKind::Int(i),
                ..
            }) => request.sheet_number = Some(*i),
            Some(_) => return None,
        }
        request.range = text("range").ok()?;
        let path_span = literal("path").map_or(call.callee_span, |e| e.span);
        let format_span = literal("format").map_or(path_span, |e| e.span);
        match schemas.import(&request) {
            SchemaLookup::Known(schema) => Some(schema),
            SchemaLookup::RunTime(why) => {
                self.run_time_step(call, &format!("`{}`", request.path), &why)
            }
            SchemaLookup::Unknown => None,
            SchemaLookup::Problem(mut diagnostic) => {
                // The engine knows no span: a label points at the path as written, or at the
                // format where the engine says the label is about `format:`.
                use crate::schema::{
                    AT_CALL, AT_COLUMNS, AT_NAMES, AT_RANGE, AT_RECORDS, AT_SHEET, AT_TABLE,
                    AT_TYPES,
                };
                let at = |name: &str| literal(name).map_or(path_span, |e| e.span);
                for label in &mut diagnostic.labels {
                    label.span = match label.span {
                        span if span == crate::schema::AT_FORMAT => format_span,
                        span if span == AT_CALL => call.callee_span,
                        span if span == AT_COLUMNS => at("columns"),
                        span if span == AT_RECORDS => at("records"),
                        span if span == AT_NAMES => at("names"),
                        span if span == AT_TYPES => at("types"),
                        span if span == AT_SHEET => at("sheet"),
                        span if span == AT_RANGE => at("range"),
                        span if span == AT_TABLE => at("table"),
                        _ => path_span,
                    };
                }
                self.report(diagnostic);
                None
            }
        }
    }

    /// A step whose columns depend on the data (`to_wide`, an import of a file that does not
    /// exist yet): noted as checked at run time, with the mark the editor shows, and recorded
    /// under the hash of its statement so that the run stores the columns it produced; the
    /// columns of the last run, when recorded, are the schema, marked from last run (section
    /// 11, "Checking before running").
    fn run_time_step(&mut self, call: &Call, what: &str, why: &str) -> Option<FrameSchema> {
        let hash = match (self.current_statement, self.text) {
            (Some(span), Some(text)) if self.current_function.is_none() => {
                let hash = statement_hash(text.get(span.start..span.end).unwrap_or(""));
                if !self.run_time_statements.iter().any(|(s, _)| *s == span) {
                    self.run_time_statements.push((span, hash));
                }
                Some(hash)
            }
            _ => None,
        };
        let last_run = hash
            .and_then(|h| self.schemas.and_then(|s| s.last_run(h)))
            .map(|columns| FrameSchema {
                from_last_run: true,
                ..FrameSchema::from_names("the frame", &columns)
            });
        let (message, label) = match &last_run {
            Some(_) => (
                format!(
                    "{what} is checked at run time: {why}. The columns of the last run are used, marked from last run"
                ),
                "the columns of the last run",
            ),
            None => (
                format!(
                    "{what} is checked at run time: {why}, so the variables of this frame are checked when the script runs"
                ),
                "no schema before the run",
            ),
        };
        let span = if call.name == "import" {
            call.args
                .first()
                .and_then(|a| a.as_ref())
                .map_or(call.callee_span, |e| e.span)
        } else {
            call.callee_span
        };
        self.report(
            Diagnostic::plain_note(message)
                .primary(span, label)
                .mark("checked at run time"),
        );
        last_run
    }

    /// The schema of a frame-valued expression evaluated with the schemas of `env` for the
    /// bindings it reads (a function's parameters at a call): a binding's schema, a verb's
    /// result, or a project function's result.
    fn schema_eval(&mut self, expr: &Expr, env: &SchemaEnv) -> Option<Rc<FrameSchema>> {
        if let Some(found) = self.frame_schemas.get(&expr.span) {
            return Some(Rc::clone(found));
        }
        match &expr.kind {
            ExprKind::Binding(id) => env
                .get(id)
                .cloned()
                .or_else(|| self.binding_schemas.get(id).cloned()),
            ExprKind::Call(call) if expr.ty == Ty::Frame => {
                self.verb_schema(call, env).map(Rc::new)
            }
            ExprKind::CallFn { function, args, .. } if expr.ty == Ty::Frame => {
                self.function_schema(*function, args, env)
            }
            ExprKind::Block(block) => {
                let tail = block.tail.as_ref()?;
                self.schema_eval(tail, env)
            }
            ExprKind::If {
                then, otherwise, ..
            } => {
                let a = self.schema_eval(then.tail.as_ref()?, env)?;
                let b = self.schema_eval(otherwise.as_ref()?.tail.as_ref()?, env)?;
                (a.columns == b.columns).then_some(a)
            }
            _ => None,
        }
    }

    /// The schema a project function returns for the frames given to it: its body's value,
    /// and every `return` of its top level, evaluated with the arguments' schemas; `None`
    /// when they disagree or cannot be told.
    fn function_schema(
        &mut self,
        function: FnId,
        args: &[Option<Expr>],
        env: &SchemaEnv,
    ) -> Option<Rc<FrameSchema>> {
        if self.schema_depth > 8 {
            return None;
        }
        let lowered = self.functions.get(function)?.clone()?;
        let mut inner = SchemaEnv::new();
        for (i, param) in lowered.params.iter().enumerate() {
            if param.ty == Ty::Frame
                && let Some(Some(arg)) = args.get(i)
                && let Some(schema) = self.schema_eval(arg, env)
            {
                inner.insert(param.binding, schema);
            }
        }
        self.schema_depth += 1;
        let tail = lowered
            .body
            .tail
            .as_ref()
            .and_then(|t| self.schema_eval(t, &inner));
        let mut result = tail;
        let mut returns: Vec<&Expr> = Vec::new();
        returns_in(&lowered.body, &mut returns);
        for e in returns {
            let returned = self.schema_eval(e, &inner);
            result = match (result, returned) {
                (Some(a), Some(b)) if a.columns == b.columns => Some(a),
                (None, Some(b)) => Some(b),
                _ => {
                    self.schema_depth -= 1;
                    return None;
                }
            };
        }
        self.schema_depth -= 1;
        result
    }

    /// The columns a verb of `data` gives from its receiver's (Language Reference, section 6,
    /// each verb's rule as the engine applies it); `None` where they depend on the data or on
    /// a frame whose schema is not known.
    fn verb_schema(&mut self, call: &Call, env: &SchemaEnv) -> Option<FrameSchema> {
        if call.package != "data" {
            return None;
        }
        let receiver = call.args.first()?.as_ref()?;
        let input = self.schema_eval(receiver, env)?;
        let arg = |i: usize| -> Option<&Expr> { call.args.get(i).and_then(|a| a.as_ref()) };
        let names_of = |e: &Expr| -> Option<Vec<String>> {
            match &e.kind {
                ExprKind::Var(name) => Some(vec![name.clone()]),
                ExprKind::Vars(names) => Some(names.clone()),
                // `vars(a, b)`: the names it lists, when each is written as a name. Anything
                // else it may hold is known only when the statement runs.
                ExprKind::Call(listed) if listed.name == "vars" => {
                    let mut names = Vec::new();
                    for item in listed.args.iter().flatten().chain(listed.rest.iter()) {
                        match &item.kind {
                            ExprKind::Var(name) => names.push(name.clone()),
                            ExprKind::Vars(more) => names.extend(more.iter().cloned()),
                            _ => return None,
                        }
                    }
                    Some(names)
                }
                _ => None,
            }
        };
        // A range `x1..x9` expands by position (section 7.1); a name the frame lacks is left
        // out, having been reported.
        let expand = |names: &[String]| -> Vec<String> {
            let mut out = Vec::new();
            for name in names {
                match name.split_once("..") {
                    Some((first, last)) => {
                        let position = |n: &str| input.columns.iter().position(|(c, _)| c == n);
                        if let (Some(a), Some(b)) = (position(first), position(last))
                            && a <= b
                        {
                            out.extend(input.columns[a..=b].iter().map(|(c, _)| c.clone()));
                        }
                    }
                    None => out.push(name.clone()),
                }
            }
            out
        };
        let element = |ty: &Ty| -> Ty {
            match ty {
                Ty::Column(inner) | Ty::List(inner) => (**inner).clone(),
                Ty::Na => Ty::Unknown,
                other => other.clone(),
            }
        };
        let text_of = |e: Option<&Expr>| -> Option<String> {
            match e.map(|e| &e.kind) {
                Some(ExprKind::Str(s)) => Some(s.clone()),
                _ => None,
            }
        };
        let mut out = (*input).clone();
        match call.name.as_str() {
            "head" | "tail" | "where" | "sort" | "sample" | "drop_missing" | "distinct"
            | "panel" => {}
            "label" => {
                // A label written as text in the script is known at once; an empty one
                // removes it. A mapping labels the values, not the variable.
                if let (Some(var), Some(text)) = (
                    arg(1).and_then(names_of).and_then(|mut v| v.pop()),
                    text_of(arg(2)),
                ) && out.has(&var)
                {
                    let facts = out.facts_mut(&var);
                    facts.label = text.trim().to_string();
                    facts.last_run = false;
                }
            }
            "recode" => {
                let var = names_of(arg(1)?)?.pop()?;
                let value_ty = match arg(2).map(|e| &e.ty) {
                    Some(Ty::Mapping(_, value)) => (**value).clone(),
                    _ => Ty::Unknown,
                };
                if let Some(column) = out.columns.iter_mut().find(|(n, _)| *n == var) {
                    column.1 = value_ty;
                }
                // Its values are others now: what was known of them is no longer.
                if let Some(facts) = out.facts.iter_mut().find(|f| f.name == var) {
                    facts.kind = String::new();
                }
            }
            "select" => {
                let names = expand(&names_of(arg(1)?)?);
                out.columns = names
                    .iter()
                    .filter_map(|n| input.column(n).map(|t| (n.clone(), t.clone())))
                    .collect();
            }
            "drop" => {
                let names = expand(&names_of(arg(1)?)?);
                out.columns.retain(|(n, _)| !names.contains(n));
            }
            "rename" => {
                for (new, old) in &call.definitions {
                    if let ExprKind::Var(old) = &old.kind
                        && let Some(column) = out.columns.iter_mut().find(|(n, _)| n == old)
                    {
                        column.0 = new.clone();
                        // What is known of the variable goes with it under its new name.
                        out.facts.retain(|f| f.name != *new);
                        if let Some(facts) = out.facts.iter_mut().find(|f| f.name == *old) {
                            facts.name = new.clone();
                        }
                    }
                }
            }
            "add" | "update" => {
                for (name, value) in &call.definitions {
                    let ty = element(&value.ty);
                    match out.columns.iter_mut().find(|(n, _)| n == name) {
                        Some(column) => column.1 = ty,
                        None if call.name == "add" => out.columns.push((name.clone(), ty)),
                        None => {}
                    }
                }
            }
            "merge" => {
                let other = self.schema_eval(arg(1)?, env)?;
                // A semi or an anti join keeps rows of the left frame and adds no column.
                if matches!(
                    arg(3).map(|e| &e.kind),
                    Some(ExprKind::Word(w)) if w == "semi" || w == "anti"
                ) {
                    out.from_last_run |= other.from_last_run;
                    return Some(out);
                }
                let on = expand(&names_of(arg(2)?)?);
                let suffixes = match arg(5).map(|e| &e.kind) {
                    Some(ExprKind::List(items)) if items.len() == 2 => {
                        match (&items[0].kind, &items[1].kind) {
                            (ExprKind::Str(a), ExprKind::Str(b)) => Some((a.clone(), b.clone())),
                            _ => return None,
                        }
                    }
                    Some(_) => return None,
                    None => None,
                };
                let shared: Vec<&String> = input
                    .columns
                    .iter()
                    .map(|(n, _)| n)
                    .filter(|n| !on.contains(n) && other.has(n))
                    .collect();
                if !shared.is_empty() && suffixes.is_none() {
                    return None;
                }
                let mut columns: Vec<(String, Ty)> = input
                    .columns
                    .iter()
                    .map(|(n, t)| {
                        let name = match &suffixes {
                            Some((a, _)) if shared.contains(&n) => format!("{n}{a}"),
                            _ => n.clone(),
                        };
                        (name, t.clone())
                    })
                    .collect();
                for (n, t) in &other.columns {
                    if on.contains(n) {
                        continue;
                    }
                    let name = match &suffixes {
                        Some((_, b)) if shared.contains(&n) => format!("{n}{b}"),
                        _ => n.clone(),
                    };
                    columns.push((name, t.clone()));
                }
                out.columns = columns;
                out.from_last_run |= other.from_last_run;
            }
            "append" => {
                let other = self.schema_eval(arg(1)?, env)?;
                for (n, t) in &other.columns {
                    match out.columns.iter_mut().find(|(c, _)| c == n) {
                        Some(column) => {
                            if Ty::join(&column.1, t).is_none() {
                                column.1 = Ty::Unknown;
                            } else if let Some(joined) = Ty::join(&column.1, t) {
                                column.1 = joined;
                            }
                        }
                        None => out.columns.push((n.clone(), t.clone())),
                    }
                }
                out.from_last_run |= other.from_last_run;
            }
            "to_long" => {
                let stub = text_of(arg(1))?;
                // Variables that cannot be read before the run leave the frame's variables
                // unknown, and not fewer than they are.
                let ids = match arg(2) {
                    Some(given) => expand(&names_of(given)?),
                    None => Vec::new(),
                };
                let names_to = text_of(arg(3))?;
                let values_to = text_of(arg(4))?;
                let names_ty = match arg(5).map(|e| &e.kind) {
                    Some(ExprKind::TypeName { name, .. }) => crate::schema::column_ty(name),
                    Some(_) => return None,
                    None => Ty::Str,
                };
                let stubs: Vec<&(String, Ty)> = input
                    .columns
                    .iter()
                    .filter(|(n, _)| n.starts_with(&stub) && !ids.contains(n))
                    .collect();
                if stubs.is_empty() {
                    return None;
                }
                let mut value_ty = stubs[0].1.clone();
                for (_, t) in &stubs[1..] {
                    value_ty = Ty::join(&value_ty, t).unwrap_or(Ty::Unknown);
                }
                let mut columns: Vec<(String, Ty)> = ids
                    .iter()
                    .filter_map(|n| input.column(n).map(|t| (n.clone(), t.clone())))
                    .collect();
                columns.extend(
                    input
                        .columns
                        .iter()
                        .filter(|(n, _)| !ids.contains(n) && !(n.starts_with(&stub)))
                        .cloned(),
                );
                columns.push((names_to, names_ty));
                columns.push((values_to, value_ty));
                out.columns = columns;
            }
            "aggregate" => {
                // The same for the groups: a `by:` that cannot be read before the run leaves
                // the variables of the result unknown.
                let by = match arg(1) {
                    Some(given) => expand(&names_of(given)?),
                    None => Vec::new(),
                };
                let mut columns: Vec<(String, Ty)> = by
                    .iter()
                    .filter_map(|n| input.column(n).map(|t| (n.clone(), t.clone())))
                    .collect();
                for (name, value) in &call.definitions {
                    columns.push((name.clone(), element(&value.ty)));
                }
                out.columns = columns;
            }
            _ => return None,
        }
        // What else was known of the variables (open decision #145): kept for those the step
        // keeps and does not define anew; and their counts of missing values only through a
        // step that keeps every row.
        let defined: Vec<&String> = match call.name.as_str() {
            "rename" => Vec::new(),
            _ => call.definitions.iter().map(|(name, _)| name).collect(),
        };
        out.facts.retain(|f| {
            out.columns.iter().any(|(n, _)| *n == f.name) && !defined.contains(&&f.name)
        });
        let keeps_every_row = matches!(
            call.name.as_str(),
            "sort" | "panel" | "label" | "select" | "drop" | "rename" | "add" | "update"
        );
        if !keeps_every_row {
            for facts in &mut out.facts {
                facts.missing = None;
                facts.last_run = false;
            }
            out.rows = None;
            out.rows_last_run = false;
        }
        Some(out)
    }

    /// A variable, or a range `x1..x9` kept as written and expanded against the frame: both
    /// ends must be columns, in that order (Z0401 as the run says it when they are not).
    fn require_name_or_range(&mut self, name: &str, span: Span, schema: &FrameSchema, shown: &str) {
        let Some((first, last)) = name.split_once("..") else {
            self.require_column(name, span, schema, shown);
            return;
        };
        self.require_column(first, span, schema, shown);
        self.require_column(last, span, schema, shown);
        let position = |n: &str| schema.columns.iter().position(|(c, _)| c == n);
        if let (Some(a), Some(b)) = (position(first), position(last))
            && b < a
        {
            let diagnostic = Diagnostic::error(
                "Z0401",
                format!("the range `{first}..{last}` runs backwards: `{last}` comes before `{first}` in {shown}"),
            )
            .primary(span, "a range runs from an earlier variable to a later one")
            .help(format!("the variables of {shown}, in order: {}", schema.names().join(", ")));
            self.report(from_last_run_if(diagnostic, schema));
        }
    }

    /// A constant of `core` (`PI`, `E`): a bare name that calls a function of no arguments.
    fn core_constant(&self, name: &str, span: Span) -> Option<Expr> {
        let constant = self.registry.function("core", name)?;
        if constant.row.kind != "constant" {
            return None;
        }
        Some(Expr {
            ty: Ty::parse(constant.spec.returns).unwrap_or(Ty::Unknown),
            span,
            kind: ExprKind::Call(Call {
                package: "core".to_string(),
                name: name.to_string(),
                on: constant.spec.on().to_string(),
                callee_span: span,
                args: Vec::new(),
                rest: Vec::new(),
                definitions: Vec::new(),
                spreads: Vec::new(),
                order: Vec::new(),
                lifted: false,
                liftable: false,
                scalar_params: Vec::new(),
                signature: Box::default(),
                rest_scalar: false,
                implicit_receiver: false,
                by_slot: None,
                returns: constant.spec.returns.to_string(),
            }),
        })
    }

    /// A variable the frame lacks (Z0101, Z0102), as the run-time message says it; a warning
    /// marked from last run when the schema is the last run's record (section 11).
    fn require_column(&mut self, name: &str, span: Span, schema: &FrameSchema, shown: &str) {
        if schema.has(name) {
            return;
        }
        let columns = schema.names();
        let diagnostic = no_variable(&self.file, span, shown, name, &columns);
        self.report(from_last_run_if(diagnostic, schema));
    }

    /// A loop variable or parameter read inside a frame method that is also a column of the
    /// frame: Z0106, which the interpreter raises when the statement runs and the checker can
    /// raise first with the schema in hand. A name bound in the body of a function is never a
    /// clash: there the function's own names come first (open decision #140).
    fn clash(&mut self, id: BindingId, span: Span, schema: &FrameSchema, shown: &str) {
        let binding = &self.bindings[id];
        if binding.kind != BindingKind::Let && !binding.in_function && schema.has(&binding.name) {
            let name = binding.name.clone();
            let diagnostic = Diagnostic::error(
                "Z0106",
                format!("`{name}` is both a loop variable or parameter and a variable of {shown}"),
            )
            .primary(span, "which one is meant?")
            .help("rename the loop variable, or the column with `rename`. Inside a frame method a loop variable wins over a column, so a clash is never resolved silently");
            self.report(from_last_run_if(diagnostic, schema));
        }
    }

    /// A `Var`, `Vars`, `Terms` or `Formula` argument against the receiver's schema; inside a
    /// function body, a `Var` parameter given with a frame parameter is noted for the calls.
    fn check_variable_argument(
        &mut self,
        arg: &Expr,
        ty: &Ty,
        schema: &FrameSchema,
        shown: &str,
        receiver: &Expr,
        position: usize,
    ) {
        let takes_names = match ty {
            Ty::Var | Ty::Vars | Ty::Terms | Ty::Instruments | Ty::Formula => true,
            Ty::Union(options) => options
                .iter()
                .any(|o| matches!(o, Ty::Var | Ty::Vars | Ty::Terms | Ty::Formula)),
            _ => false,
        };
        if !takes_names {
            return;
        }
        let _ = position;
        match &arg.kind {
            ExprKind::Var(name) => self.require_name_or_range(name, arg.span, schema, shown),
            ExprKind::Vars(names) => {
                for name in names {
                    self.require_name_or_range(name, arg.span, schema, shown);
                }
            }
            ExprKind::Terms(terms) => {
                for term in terms {
                    self.check_term(term, schema, shown);
                }
            }
            ExprKind::Instruments(instruments) => {
                for term in instruments
                    .endogenous
                    .iter()
                    .chain(&instruments.excluded)
                    .chain(&instruments.included)
                {
                    self.check_term(term, schema, shown);
                }
            }
            ExprKind::Formula(formula) => {
                if let Some(outcome) = &formula.outcome {
                    self.check_term(outcome, schema, shown);
                }
                for step in &formula.steps {
                    match step {
                        TermStep::Add(t) | TermStep::Remove(t) => self.check_term(t, schema, shown),
                        TermStep::Intercept(_) => {}
                    }
                }
            }
            ExprKind::FormulaSteps { steps, .. } => {
                for step in steps {
                    match step {
                        TermStep::Add(t) | TermStep::Remove(t) => self.check_term(t, schema, shown),
                        TermStep::Intercept(_) => {}
                    }
                }
            }
            ExprKind::Binding(id) => {
                self.clash(*id, arg.span, schema, shown);
                self.note_var_use(receiver, *id);
            }
            _ => {}
        }
    }

    /// The `Var` parameters an expression reads: as a value, in a formula's term or in a
    /// nested call that is not a method on another frame.
    fn var_parameters_in(&self, expr: &Expr, out: &mut Vec<BindingId>) {
        let note = |id: BindingId, out: &mut Vec<BindingId>| {
            if self.bindings[id].kind == BindingKind::Parameter
                && self.bindings[id].ty == Ty::Var
                && !out.contains(&id)
            {
                out.push(id);
            }
        };
        fn terms_of(term: &Term, out: &mut Vec<BindingId>, checker: &Checker<'_>) {
            match &term.kind {
                TermKind::Bound(id) => {
                    if checker.bindings[*id].kind == BindingKind::Parameter && !out.contains(id) {
                        out.push(*id);
                    }
                }
                TermKind::Interaction(parts) | TermKind::Product(parts) => {
                    for part in parts {
                        terms_of(part, out, checker);
                    }
                }
                TermKind::Expr(e) => checker.var_parameters_in(e, out),
                TermKind::Var(_) | TermKind::Range(..) => {}
            }
        }
        match &expr.kind {
            ExprKind::Binding(id) | ExprKind::VarOrBound { binding: id, .. } => note(*id, out),
            ExprKind::FrameName {
                binding: Some(id), ..
            } => note(*id, out),
            ExprKind::Unary { operand, .. } | ExprKind::FrameExpr { expr: operand, .. } => {
                self.var_parameters_in(operand, out);
            }
            ExprKind::Binary { lhs, rhs, .. } => {
                self.var_parameters_in(lhs, out);
                self.var_parameters_in(rhs, out);
            }
            ExprKind::List(items) => {
                for item in items {
                    self.var_parameters_in(item, out);
                }
            }
            ExprKind::Terms(terms) => {
                for term in terms {
                    terms_of(term, out, self);
                }
            }
            ExprKind::Instruments(instruments) => {
                for term in instruments
                    .endogenous
                    .iter()
                    .chain(&instruments.excluded)
                    .chain(&instruments.included)
                {
                    terms_of(term, out, self);
                }
            }
            ExprKind::Formula(formula) => {
                if let Some(outcome) = &formula.outcome {
                    terms_of(outcome, out, self);
                }
                for step in &formula.steps {
                    if let TermStep::Add(t) | TermStep::Remove(t) = step {
                        terms_of(t, out, self);
                    }
                }
            }
            ExprKind::FormulaSteps { steps, .. } => {
                for step in steps {
                    if let TermStep::Add(t) | TermStep::Remove(t) = step {
                        terms_of(t, out, self);
                    }
                }
            }
            ExprKind::Call(call) => {
                let on_other_frame = call
                    .args
                    .first()
                    .and_then(|a| a.as_ref())
                    .is_some_and(|r| r.ty == Ty::Frame && !call.implicit_receiver);
                if on_other_frame {
                    return;
                }
                for arg in call.args.iter().flatten() {
                    self.var_parameters_in(arg, out);
                }
                for arg in &call.rest {
                    self.var_parameters_in(arg, out);
                }
                for (_, value) in &call.definitions {
                    self.var_parameters_in(value, out);
                }
            }
            ExprKind::Case(arms) => {
                for arm in arms {
                    if let Some(condition) = &arm.condition {
                        self.var_parameters_in(condition, out);
                    }
                    self.var_parameters_in(&arm.value, out);
                }
            }
            _ => {}
        }
    }

    /// Inside a function body: a `Var` parameter used with a frame parameter, so that a call
    /// checks the variable it gives against the frame it gives (section 3.7).
    fn note_var_use(&mut self, receiver: &Expr, var: BindingId) {
        let Some(function) = self.current_function else {
            return;
        };
        let ExprKind::Binding(frame) = &receiver.kind else {
            return;
        };
        if self.bindings[*frame].kind != BindingKind::Parameter
            || self.bindings[var].kind != BindingKind::Parameter
        {
            return;
        }
        let params = &self.signatures[function].params;
        let index_of = |name: &str| params.iter().position(|(n, _, _, _)| n == name);
        let (Some(f), Some(v)) = (
            index_of(&self.bindings[*frame].name),
            index_of(&self.bindings[var].name),
        ) else {
            return;
        };
        if self.var_uses.len() <= function {
            self.var_uses.resize(function + 1, Vec::new());
        }
        if !self.var_uses[function].contains(&(f, v)) {
            self.var_uses[function].push((f, v));
        }
    }

    /// A term of a formula or of `fe:` against the schema: its variables, the ends of a range,
    /// the parts of an interaction or a product, and the variables inside its arithmetic.
    fn check_term(&mut self, term: &Term, schema: &FrameSchema, shown: &str) {
        match &term.kind {
            TermKind::Var(name) => self.require_column(name, term.span, schema, shown),
            TermKind::Bound(id) => self.clash(*id, term.span, schema, shown),
            TermKind::Range(a, b) => {
                self.require_column(a, term.span, schema, shown);
                self.require_column(b, term.span, schema, shown);
            }
            TermKind::Interaction(parts) | TermKind::Product(parts) => {
                for part in parts {
                    self.check_term(part, schema, shown);
                }
            }
            TermKind::Expr(expr) => self.check_frame_names(expr, schema, shown, &[], true),
        }
    }

    /// The bare names of an expression inside a frame method's argument (`FrameName`, and with
    /// `vars_too` the `Var` names of a formula's arithmetic, which the argument check covers
    /// otherwise) against the schema, the names the call defines counting as columns; a nested
    /// method on another frame keeps its own arguments.
    fn check_frame_names(
        &mut self,
        expr: &Expr,
        schema: &FrameSchema,
        shown: &str,
        defined: &[String],
        vars_too: bool,
    ) {
        match &expr.kind {
            ExprKind::FrameName {
                name,
                binding,
                constant,
            } => match binding {
                Some(id) => self.clash(*id, expr.span, schema, shown),
                None => {
                    // A name that is no column may be a constant of `core`.
                    if !defined.contains(name) && constant.is_none() {
                        self.require_column(name, expr.span, schema, shown);
                    }
                }
            },
            ExprKind::Var(name) if vars_too => {
                if !defined.contains(name) {
                    self.require_column(name, expr.span, schema, shown);
                }
            }
            ExprKind::Unary { operand, .. } => {
                self.check_frame_names(operand, schema, shown, defined, vars_too);
            }
            ExprKind::FrameExpr { expr: inner, .. } => {
                self.check_frame_names(inner, schema, shown, defined, vars_too);
            }
            ExprKind::Binary { lhs, rhs, .. } => {
                self.check_frame_names(lhs, schema, shown, defined, vars_too);
                self.check_frame_names(rhs, schema, shown, defined, vars_too);
            }
            ExprKind::List(items) => {
                for item in items {
                    self.check_frame_names(item, schema, shown, defined, vars_too);
                }
            }
            ExprKind::Call(call) => {
                // A method on another frame checks its own arguments; a reducer or a scalar
                // function over this frame's columns is walked.
                let on_other_frame = call
                    .args
                    .first()
                    .and_then(|a| a.as_ref())
                    .is_some_and(|r| r.ty == Ty::Frame && !call.implicit_receiver);
                if on_other_frame {
                    return;
                }
                for arg in call.args.iter().flatten() {
                    self.check_frame_names(arg, schema, shown, defined, vars_too);
                }
                for arg in &call.rest {
                    self.check_frame_names(arg, schema, shown, defined, vars_too);
                }
                for (_, value) in &call.definitions {
                    self.check_frame_names(value, schema, shown, defined, vars_too);
                }
            }
            ExprKind::Case(arms) => {
                for arm in arms {
                    if let Some(condition) = &arm.condition {
                        self.check_frame_names(condition, schema, shown, defined, vars_too);
                    }
                    self.check_frame_names(&arm.value, schema, shown, defined, vars_too);
                }
            }
            _ => {}
        }
    }

    /// A call of a project function: every `Var` its body uses with a frame parameter checked
    /// against the frame this call gives, when that frame's schema is known.
    fn user_call_schema_pass(&mut self, lowered: Expr, function: FnId) -> Expr {
        let ExprKind::CallFn { args, .. } = &lowered.kind else {
            return lowered;
        };
        if lowered.ty == Ty::Frame
            && let Some(schema) = self.function_schema(function, args, &SchemaEnv::new())
        {
            self.frame_schemas.insert(lowered.span, schema);
        }
        let uses = self.var_uses.get(function).cloned().unwrap_or_default();
        for (f, v) in uses {
            let (Some(Some(frame)), Some(Some(var))) = (args.get(f), args.get(v)) else {
                continue;
            };
            let Some(schema) = self.schema_of(frame) else {
                continue;
            };
            let shown = match &frame.kind {
                ExprKind::Binding(id) => self.bindings[*id].name.clone(),
                _ => schema.origin.clone(),
            };
            match &var.kind {
                ExprKind::Var(name) => self.require_column(name, var.span, &schema, &shown),
                ExprKind::Binding(id) => self.clash(*id, var.span, &schema, &shown),
                _ => {}
            }
        }
        lowered
    }

    /// The checks of `iterate` that its signature cannot say (Language Reference, section 5.5;
    /// section 3.7, "Records"): `start:` and `step:` are needed, and `done:` or `max:`, since
    /// without `done:` the passes are exactly `max:` (open decision #275); the fields of `args:`
    /// are the parameters of `step` after the state, by name and type; the fields `step` and
    /// `done` read from the state are fields of `start:`; `max:` written below 1 is refused; and
    /// the result has the type of `start:`, in a list under `keep: true`.
    fn finish_iterate(&mut self, mut expr: Expr) -> Expr {
        let ExprKind::Call(call) = &expr.kind else {
            return expr;
        };
        let callee_span = call.callee_span;
        let arg = |i: usize| call.args.get(i).and_then(|a| a.as_ref());
        for (i, name) in [(0, "start"), (1, "step")] {
            if arg(i).is_none() {
                self.report(
                    Diagnostic::error("Z0406", format!("`iterate` needs `{name}:`"))
                        .primary(callee_span, format!("`{name}:` not given"))
                        .help("usage: `iterate(start: Record, step: Fn(Record, ..) -> Record, done: Fn(Record, Record) -> Bool, args: Record, max: Int = 1000, keep: Bool = false)`"),
                );
            }
        }
        if arg(2).is_none() && arg(4).is_none() {
            self.report(
                Diagnostic::error("Z0406", "`iterate` needs `done:` or `max:`")
                    .primary(callee_span, "neither is given")
                    .help("with `done:` the passes stop when it is true. With `max:` alone, `max: 100`, exactly that many passes are made"),
            );
        }
        let start_ty = arg(0).map(|e| e.ty.clone());
        let start_fields: Option<Vec<(String, Ty)>> = match &start_ty {
            Some(Ty::Record(fields)) => Some(fields.clone()),
            _ => None,
        };
        // The fields `args:` supplies, with their types, when they can be known.
        let supplied: Option<Vec<(String, Ty, Span)>> = match arg(3) {
            None => Some(Vec::new()),
            Some(a) => match (&a.kind, &a.ty) {
                (ExprKind::Record(fields), _)
                    if fields.iter().all(|f| matches!(f, RecordField::Named(..))) =>
                {
                    Some(
                        fields
                            .iter()
                            .filter_map(|f| match f {
                                RecordField::Named(n, e) => Some((n.clone(), e.ty.clone(), e.span)),
                                RecordField::Spread(_) => None,
                            })
                            .collect(),
                    )
                }
                (_, Ty::Record(fields)) => Some(
                    fields
                        .iter()
                        .map(|(n, t)| (n.clone(), t.clone(), a.span))
                        .collect(),
                ),
                _ => None,
            },
        };
        let args_span = arg(3).map_or(callee_span, |a| a.span);
        // The functions given as values: a function of the script has a signature to check
        // `args:` against and reads to check `start:` against; a built-in has neither.
        let script_fn = |e: Option<&Expr>| match e.map(|e| &e.kind) {
            Some(ExprKind::FunctionValue(v)) => v.script,
            _ => None,
        };
        if let Some(step) = script_fn(arg(1)) {
            let sig = self.signatures[step].clone();
            if let Some(supplied) = &supplied {
                for (pname, pty, optional, _) in sig.params.iter().skip(1) {
                    match supplied.iter().find(|(n, _, _)| n == pname) {
                        Some((_, given, span)) => {
                            if !pty.accepts(given) {
                                self.report(
                                    Diagnostic::error(
                                        "Z0401",
                                        format!(
                                            "`{pname}` of `{}` takes {}, but `args:` gives {}",
                                            sig.name,
                                            pty.with_article(),
                                            given.with_article()
                                        ),
                                    )
                                    .primary(*span, given.with_article())
                                    .help(format!("`args:` holds the arguments of `{}` after the state, each of its parameter's type", sig.name)),
                                );
                            }
                        }
                        None if !*optional => {
                            self.report(
                                Diagnostic::error(
                                    "Z0406",
                                    format!(
                                        "`{}` needs `{pname}`, which `args:` does not supply",
                                        sig.name
                                    ),
                                )
                                .primary(args_span, format!("no `{pname}` here"))
                                .help(format!("write `args: {{{pname}: ...}}`. `iterate` passes the fields of `args:` to `{}` by name after the state", sig.name)),
                            );
                        }
                        None => {}
                    }
                }
                let further: Vec<&str> = sig
                    .params
                    .iter()
                    .skip(1)
                    .map(|(n, _, _, _)| n.as_str())
                    .collect();
                for (n, _, span) in supplied {
                    if !further.contains(&n.as_str()) {
                        let mut d = Diagnostic::error(
                            "Z0404",
                            format!("`{}` has no parameter `{n}`", sig.name),
                        )
                        .primary(*span, "not a parameter of `step`");
                        d = match did_you_mean(n, further.iter().copied()) {
                            Some(near) => d.help(format!("did you mean `{near}`?")),
                            None if further.is_empty() => d.help(format!(
                                "`{}` takes the state alone. Leave `args:` out",
                                sig.name
                            )),
                            None => d.help(format!(
                                "after the state, `{}` takes {}",
                                sig.name,
                                further
                                    .iter()
                                    .map(|p| format!("`{p}`"))
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            )),
                        };
                        self.report(d);
                    }
                }
            }
        }
        // The fields read from the state, against `start:`'s.
        if let Some(fields) = &start_fields {
            let names: Vec<&str> = fields.iter().map(|(n, _)| n.as_str()).collect();
            let start_span = arg(0).map_or(callee_span, |e| e.span);
            let mut reported: Vec<String> = Vec::new();
            for (which, positions) in [
                (script_fn(arg(1)), vec![0usize]),
                (script_fn(arg(2)), vec![0, 1]),
            ] {
                let Some(id) = which else { continue };
                let Some(Some(function)) = self.functions.get(id) else {
                    continue;
                };
                let reads: Vec<(String, String, Span)> = positions
                    .iter()
                    .filter_map(|p| function.params.get(*p))
                    .flat_map(|param| {
                        self.record_reads
                            .iter()
                            .filter(|(f, b, _, _)| *f == id && *b == param.binding)
                            .map(|(_, _, field, span)| (param.name.clone(), field.clone(), *span))
                            .collect::<Vec<_>>()
                    })
                    .collect();
                let fname = function.name.clone();
                for (param, field, span) in reads {
                    if !names.contains(&field.as_str()) && !reported.contains(&field) {
                        reported.push(field.clone());
                        let mut d = Diagnostic::error(
                            "Z0209",
                            format!(
                                "`{fname}` reads `{param}.{field}`, which `start:` does not have"
                            ),
                        )
                        .primary(start_span, format!("its fields are {}", names.join(", ")))
                        .secondary(span, "read here");
                        if let Some(near) = did_you_mean(&field, names.iter().copied()) {
                            d = d.help(format!("did you mean `{near}`?"));
                        } else {
                            d = d.help(format!(
                                "every pass keeps the fields of `start:`. Add `{field}` to it"
                            ));
                        }
                        self.report(d);
                    }
                }
            }
        }
        // `max:` written as a number below 1.
        if let Some(m) = arg(4)
            && let ExprKind::Int(n) = m.kind
            && n < 1
        {
            self.report(
                Diagnostic::error("Z0401", format!("`max:` of `iterate` cannot be {n}"))
                    .primary(m.span, "fewer than one pass")
                    .help("`max:` is the most passes to make, at least 1, and 1,000 unless given"),
            );
        }
        // The result: the state's type, a list of it under `keep: true`; unknown when `keep:` is
        // not written as `true` or `false`.
        let keep = match arg(5).map(|e| &e.kind) {
            None => Some(false),
            Some(ExprKind::Bool(b)) => Some(*b),
            Some(_) => None,
        };
        expr.ty = match (start_ty, keep) {
            (Some(t), Some(false)) => t,
            (Some(t), Some(true)) => Ty::List(Box::new(t)),
            _ => Ty::Unknown,
        };
        expr
    }

    /// `Date("%d/%m/%Y")` or `DateTime("%Y-%m-%d %H:%M")`: a type with a format.
    fn type_constructor(&mut self, name: &str, args: &[ast::Arg], span: Span) -> Expr {
        let format = match args {
            [
                ast::Arg::Positional(ast::Expr {
                    kind: ast::ExprKind::Str(s),
                    span: arg_span,
                    ..
                }),
            ] => match zeff_dates::DateFormat::new(s) {
                Ok(f) if name == "Date" && f.has_time() => {
                    self.report(
                        Diagnostic::error(
                            "Z0409",
                            format!("`{s}` has a time, so it is a DateTime format"),
                        )
                        .primary(*arg_span, "a Date has no time of day")
                        .help(format!(
                            "write `DateTime(\"{s}\")`, or remove the time directives"
                        )),
                    );
                    return Expr::error(span);
                }
                Ok(f) if name == "DateTime" && !f.has_time() => {
                    self.report(
                        Diagnostic::error(
                            "Z0409",
                            format!("`{s}` has no time, so it is a Date format"),
                        )
                        .primary(*arg_span, "a DateTime needs an hour")
                        .help(format!("write `Date(\"{s}\")`, or add `%H:%M`")),
                    );
                    return Expr::error(span);
                }
                Ok(_) => s.clone(),
                Err(reason) => {
                    self.report(
                            Diagnostic::error("Z0409", format!("`{s}` is not a date format"))
                                .primary(*arg_span, reason.to_string())
                                .help("a format uses %Y, %y, %m, %b, %d, %H, %M and %S, as in `Date(\"%d/%m/%Y\")`"),
                        );
                    return Expr::error(span);
                }
            },
            _ => {
                self.report(
                    Diagnostic::error("Z0409", format!("`{name}(...)` takes one format in quotes"))
                        .primary(span, "expected a format such as \"%d/%m/%Y\"")
                        .help(format!("write `{name}` alone for the ISO form, or `{name}(\"%d/%m/%Y\")` for another")),
                );
                return Expr::error(span);
            }
        };
        Expr {
            ty: Ty::Type,
            span,
            kind: ExprKind::TypeName {
                name: name.to_string(),
                format: Some(format),
            },
        }
    }
}

/// A parameter type that takes a column, so that a bare name in the argument is a column of
/// the receiver (`where(condition)`, the definitions of `add`).
/// `A, B` split at the first comma outside angle brackets: `Float, Mapping<Str, Float>` gives
/// `Float` and `Mapping<Str, Float>`.
fn split_top_level(text: &str) -> (&str, &str) {
    let mut depth = 0usize;
    for (i, c) in text.char_indices() {
        match c {
            '<' | '{' => depth += 1,
            '>' | '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => return (text[..i].trim(), text[i + 1..].trim()),
            _ => {}
        }
    }
    (text.trim(), "")
}

/// The refusal of an expression where a parameter takes a variable by its name (release 0.7.0,
/// step 20e): `param` is the parameter as the message names it (`color:`), `shown` the
/// arguments of the corrected call (`..., color: v`). The code is that of the other refusals of
/// what a mapping may hold (open decision #107).
fn not_a_variable(
    value: &ast::Expr,
    ty: &Ty,
    param: &str,
    fname: &str,
    receiver: Option<&str>,
    shown: &str,
    on_a_plot: bool,
) -> Diagnostic {
    fn taken(ty: &Ty, out: &mut Vec<&'static str>) {
        let what = match ty {
            Ty::Union(options) => {
                options.iter().for_each(|option| taken(option, out));
                return;
            }
            Ty::Var => "a variable of the frame",
            Ty::Vars => "variables of the frame",
            Ty::Str => "a string",
            Ty::Int | Ty::Float => "a number",
            Ty::Bool => "true or false",
            _ => return,
        };
        if !out.contains(&what) {
            out.push(what);
        }
    }
    let mut takes = Vec::new();
    taken(ty, &mut takes);
    let takes = match takes.as_slice() {
        [] => "a variable of the frame".to_string(),
        [one] => (*one).to_string(),
        [first @ .., last] => format!("{} or {last}", first.join(", ")),
    };
    let computed = written(value);
    // The receiver by its name when it is a binding; a longer one would bury the advice.
    let help = match receiver {
        // A mark is given to a plot, and the variable is made on the frame the plot draws.
        _ if on_a_plot => format!(
            "compute it first on the frame, with `add(v = {computed})`, and name the new variable: `.{fname}({shown})`"
        ),
        Some(name) => format!(
            "compute it first and name the new variable: `{name}.add(v = {computed}).{fname}({shown})`"
        ),
        None => format!(
            "compute it first and name the new variable: `.add(v = {computed})` before `.{fname}({shown})`"
        ),
    };
    Diagnostic::error(
        "Z0401",
        format!("`{param}` of `{fname}` takes {takes}, not an expression"),
    )
    .primary(value.span, "an expression")
    .help(help)
}

/// Whether a parameter takes an expression over the frame (`Expr`, or a union with it).
fn takes_expression(ty: &Ty) -> bool {
    match ty {
        Ty::Expr => true,
        Ty::Union(options) => options.iter().any(takes_expression),
        _ => false,
    }
}

/// A bare name or a bare `NA`, in brackets or not: what a parameter of type `Var | Expr` takes
/// as a variable, or as nothing given, rather than as an expression.
/// Whether a parameter's type names something and holds no value: a variable, variables, a
/// formula, its terms or its instruments, or a choice among those alone.
fn names_only(ty: &Ty) -> bool {
    match ty {
        Ty::Var | Ty::Vars | Ty::Formula | Ty::Terms | Ty::Instruments => true,
        Ty::Union(types) => !types.is_empty() && types.iter().all(names_only),
        _ => false,
    }
}

fn plain_name_or_na(value: &ast::Expr) -> bool {
    match &value.kind {
        ast::ExprKind::Paren(inner) => plain_name_or_na(inner),
        ast::ExprKind::Name(path) => path.segments.len() == 1,
        ast::ExprKind::Na => true,
        _ => false,
    }
}

/// The first part of an expression over the frame that a function cannot keep to evaluate
/// itself, with what it is: a kept expression is made of variables, constants, the operators and
/// calls of the functions of `core`, which every package may call (Engine and Project
/// Specification, section 8.1), as a term of a formula is (section 7.2, "Arithmetic").
fn not_kept(expr: &Expr) -> Option<(Span, String)> {
    match &expr.kind {
        ExprKind::Int(_)
        | ExprKind::Float(_)
        | ExprKind::Str(_)
        | ExprKind::Bool(_)
        | ExprKind::Na
        | ExprKind::Word(_)
        | ExprKind::TypeName { .. }
        | ExprKind::FrameName { .. }
        | ExprKind::Error => None,
        ExprKind::List(items) => items.iter().find_map(not_kept),
        ExprKind::Unary { operand, .. } => not_kept(operand),
        ExprKind::Binary { op, lhs, rhs } => match op {
            ast::BinaryOp::Range => Some((expr.span, "a range".to_string())),
            ast::BinaryOp::Interact => Some((expr.span, "an interaction".to_string())),
            _ => not_kept(lhs).or_else(|| not_kept(rhs)),
        },
        ExprKind::Call(call) => {
            // The functions that work row by row: those of `core`, `time` and `text` (open
            // decision #107, option B). A reducer of `data` would be computed on the rows of
            // one layer, and is left to `add`.
            // `fill_missing` with a value is `coalesce` under another name, and was a function
            // of `core` until release 0.8.0, step 8i; with `method:` it follows the rows of a
            // frame, and is left to `add`.
            let fills_with_a_value = call.package == "data"
                && call.name == "fill_missing"
                && call.args.get(2).is_none_or(Option::is_none);
            if call.package == "data" && call.name == "fill_missing" && !fills_with_a_value {
                return Some((
                    call.callee_span,
                    "`fill_missing` with `method:`, which follows the rows of a frame".to_string(),
                ));
            }
            if !matches!(call.package.as_str(), "core" | "time" | "text") && !fills_with_a_value {
                return Some((
                    call.callee_span,
                    format!("`{}`, a function of `{}`", call.name, call.package),
                ));
            }
            if call.implicit_receiver || !call.definitions.is_empty() || !call.spreads.is_empty() {
                return Some((call.callee_span, format!("`{}` called this way", call.name)));
            }
            if call.returns == "Nothing" {
                return Some((
                    call.callee_span,
                    format!("`{}`, which gives no value", call.name),
                ));
            }
            call.args
                .iter()
                .flatten()
                .find_map(not_kept)
                .or_else(|| call.rest.iter().find_map(not_kept))
        }
        ExprKind::CallFn { .. } => Some((expr.span, "a function of the project".to_string())),
        // `case` chooses row by row, as it does in `add` (open decision #107, option B).
        ExprKind::Case(arms) => arms.iter().find_map(|arm| {
            arm.condition
                .as_ref()
                .and_then(not_kept)
                .or_else(|| not_kept(&arm.value))
        }),
        ExprKind::If { .. } => Some((expr.span, "`if`".to_string())),
        ExprKind::Index { .. } | ExprKind::Slice { .. } | ExprKind::Field { .. } => {
            Some((expr.span, "a part taken from another value".to_string()))
        }
        _ => Some((expr.span, "this".to_string())),
    }
}

fn takes_columns(ty: &Ty) -> bool {
    match ty {
        Ty::Column(_) => true,
        Ty::Union(options) => options.iter().any(takes_columns),
        _ => false,
    }
}

/// `a..b` with two bare names where variables are expected: a variable range (section 3.7,
/// "Variable ranges"), kept as one entry and expanded against the frame when the statement runs.
fn variable_range(lhs: &ast::Expr, rhs: &ast::Expr) -> Option<String> {
    match (&lhs.kind, &rhs.kind) {
        (ast::ExprKind::Name(a), ast::ExprKind::Name(b))
            if a.segments.len() == 1 && b.segments.len() == 1 =>
        {
            Some(format!("{}..{}", a.segments[0].text, b.segments[0].text))
        }
        _ => None,
    }
}

/// A parameter type that names one row's value, so that a column may stand in for it.
/// Whether a function may be written as a method of a value of this type, `x.f(a)` for
/// `f(x, a)` (section 3.1, "Methods"): its first parameter takes the value, or takes each row
/// of it when the function is a scalar one of `core` and the value a column (section 3.7,
/// "Columns and scalars"). The checker chooses a function of a name by it, and an editor
/// offers the functions after a dot by it.
pub fn takes_first(spec: &zeff_registry::FunctionSpec, value: &Ty) -> bool {
    spec.params
        .first()
        .and_then(|p| Ty::parse(p.ty))
        .is_some_and(|t| {
            t.accepts(value)
                || (spec.package == "core"
                    && !spec.method
                    && scalar_type(&t)
                    && matches!(value, Ty::Column(inner) if t.accepts(inner)))
        })
}

fn scalar_type(ty: &Ty) -> bool {
    match ty {
        Ty::Bool | Ty::Int | Ty::Float | Ty::Str | Ty::Date | Ty::DateTime => true,
        Ty::Union(options) => options.iter().all(scalar_type),
        _ => false,
    }
}

/// A place that takes a variable or variables, where a binding holding one stands for it.
fn accepts_var_value(expected: Option<&Ty>) -> bool {
    match expected {
        Some(Ty::Var) | Some(Ty::Vars) => true,
        Some(Ty::Union(options)) => options.iter().any(|o| matches!(o, Ty::Var | Ty::Vars)),
        _ => false,
    }
}

fn accepts_vars(expected: Option<&Ty>) -> bool {
    match expected {
        Some(Ty::Vars) => true,
        Some(Ty::Union(options)) => options.contains(&Ty::Vars),
        _ => false,
    }
}

fn path_text(path: &ast::Path) -> String {
    path.segments
        .iter()
        .map(|s| s.text.as_str())
        .collect::<Vec<_>>()
        .join("::")
}

fn is_number(ty: &Ty) -> bool {
    matches!(ty, Ty::Int | Ty::Float | Ty::Na)
}

/// A cycle among directed edges `(from, to, edge)` over `count` nodes: its nodes in order from
/// the first met, and the edge that leads back to that node; `None` when there is none. The
/// nodes are tried in order and the edges of each in the order given, so the same graph always
/// names the same cycle. The walk keeps its own stack: a chain of any length is no deeper for
/// the engine.
pub fn directed_cycle(
    count: usize,
    edges: &[(usize, usize, usize)],
) -> Option<(Vec<usize>, usize)> {
    // 0: not met; 1: on the path being walked; 2: done, with no cycle through it.
    let mut state = vec![0u8; count];
    let out = |node: usize| edges.iter().filter(move |e| e.0 == node);
    for start in 0..count {
        if state[start] != 0 {
            continue;
        }
        // The path walked, each node with the number of its edges already followed.
        let mut path: Vec<(usize, usize)> = vec![(start, 0)];
        state[start] = 1;
        while let Some(&(node, followed)) = path.last() {
            match out(node).nth(followed) {
                None => {
                    state[node] = 2;
                    path.pop();
                }
                Some(&(_, to, edge)) => {
                    if let Some(last) = path.last_mut() {
                        last.1 += 1;
                    }
                    match state[to] {
                        0 => {
                            state[to] = 1;
                            path.push((to, 0));
                        }
                        1 => {
                            let from = path.iter().position(|&(n, _)| n == to).unwrap_or(0);
                            return Some((path[from..].iter().map(|&(n, _)| n).collect(), edge));
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    None
}

fn is_int_like(ty: &Ty) -> bool {
    matches!(ty, Ty::Int | Ty::Na | Ty::Unknown)
}

fn is_bool_like(ty: &Ty) -> bool {
    matches!(ty, Ty::Bool | Ty::Na)
}

/// The types `==` is not defined for (section 3.7, "Compound values").
fn is_compound(ty: &Ty) -> bool {
    matches!(
        ty,
        Ty::List(_)
            | Ty::Record(_)
            | Ty::AnyRecord
            | Ty::Mapping(_, _)
            | Ty::Frame
            | Ty::Table
            | Ty::Plot
            | Ty::Formula
            | Ty::Dag
            | Ty::Terms
            | Ty::Instruments
            | Ty::Result(_)
    )
}

/// An operand of a formula's `+`, `-` and `..` spine: one expression with its sign, or a range of
/// variables, `x1..x9`, with the sign of its first name.
enum Operand<'a> {
    Single(bool, &'a ast::Expr),
    Range {
        adding: bool,
        first: &'a ast::Expr,
        last: &'a ast::Expr,
        span: Span,
    },
}

/// The spine flattened into operands. `..` binds more loosely than `+` and `-` (section 3.3), so
/// `d + x1..x9 + z` parses as `(d + x1)..(x9 + z)`; the range joins the nearest operand on each
/// side, which gives `d`, `x1..x9` and `z`.
fn spine<'a>(expr: &'a ast::Expr, adding: bool, out: &mut Vec<Operand<'a>>) {
    use ast::BinaryOp as B;
    match &expr.kind {
        ast::ExprKind::Binary {
            op: B::Add,
            lhs,
            rhs,
        } => {
            spine(lhs, adding, out);
            spine(rhs, adding, out);
        }
        ast::ExprKind::Binary {
            op: B::Sub,
            lhs,
            rhs,
        } => {
            spine(lhs, adding, out);
            spine(rhs, !adding, out);
        }
        ast::ExprKind::Binary {
            op: B::Range,
            lhs,
            rhs,
        } => {
            let mut left = Vec::new();
            spine(lhs, adding, &mut left);
            let mut right = Vec::new();
            spine(rhs, true, &mut right);
            let first = left.pop();
            let last = if right.is_empty() {
                None
            } else {
                Some(right.remove(0))
            };
            out.extend(left);
            match (first, last) {
                (Some(Operand::Single(sign, first)), Some(Operand::Single(_, last))) => {
                    out.push(Operand::Range {
                        adding: sign,
                        first,
                        last,
                        span: Span::new(first.span.start, last.span.end),
                    });
                }
                // A chained range is the parser's Z0314; nothing to add.
                (first, last) => {
                    out.extend(first);
                    out.extend(last);
                }
            }
            out.extend(right);
        }
        _ => out.push(Operand::Single(adding, expr)),
    }
}

/// The expression inside one or more pairs of brackets, or `None` without brackets.
fn unbracketed(expr: &ast::Expr) -> Option<&ast::Expr> {
    match &expr.kind {
        ast::ExprKind::Paren(inner) => Some(unbracketed(inner).unwrap_or(inner)),
        _ => None,
    }
}

/// The name at the far left of a `+`, `-` and `..` spine, when it is a plain name.
fn leftmost_name(expr: &ast::Expr) -> Option<String> {
    match &expr.kind {
        ast::ExprKind::Binary {
            op: ast::BinaryOp::Add | ast::BinaryOp::Sub | ast::BinaryOp::Range,
            lhs,
            ..
        } => leftmost_name(lhs),
        _ => plain_name(expr),
    }
}

/// A range as the `List<Int>` of its items, and any other expression as it is (section 3.7,
/// "Conversions"; open decision #346).
fn listed(expr: Expr) -> Expr {
    if expr.ty != Ty::Range {
        return expr;
    }
    Expr {
        ty: Ty::List(Box::new(Ty::Int)),
        span: expr.span,
        kind: ExprKind::Listed(Box::new(expr)),
    }
}

/// [`listed`] for the value of a block.
fn listed_block((mut block, ty): (Block, Ty)) -> (Block, Ty) {
    if ty != Ty::Range {
        return (block, ty);
    }
    block.tail = block.tail.map(|tail| Box::new(listed(*tail)));
    (block, Ty::List(Box::new(Ty::Int)))
}

/// What a part of a term that is no arithmetic over variables is, for the message that
/// refuses it.
fn part_in_words(part: &Expr) -> &'static str {
    match &part.kind {
        ExprKind::If { .. } => "an `if`",
        ExprKind::Case(_) => "a `case`",
        ExprKind::Block(_) => "a block",
        ExprKind::Field { .. } => "a field of a record",
        ExprKind::Range { .. }
        | ExprKind::Binary {
            op: ast::BinaryOp::Range,
            ..
        } => "a range",
        ExprKind::Binary { .. } => "an interaction",
        _ => "a value of the script",
    }
}

/// The first part of a lowered term that is not arithmetic or a call over variables, numbers
/// and words: the shapes the engine turns into a column of the model matrix (`column_expr`
/// of the engine's `formulas`, after the loop variables are written out), which this mirrors,
/// so that the engine's refusal of any other shape is never reached from a script. A part already refused is returned too, so
/// that the term is not kept.
fn outside_a_term(expr: &Expr) -> Option<&Expr> {
    match &expr.kind {
        ExprKind::Int(_)
        | ExprKind::Float(_)
        | ExprKind::Str(_)
        | ExprKind::Bool(_)
        | ExprKind::Na
        | ExprKind::Word(_)
        | ExprKind::TypeName { .. }
        | ExprKind::Var(_)
        | ExprKind::FrameName { .. } => None,
        // A loop variable or a parameter that holds a variable: the interpreter writes the
        // variable in its place before the term is built (section 5.2).
        ExprKind::Binding(_) => None,
        ExprKind::List(items) => items.iter().find_map(outside_a_term),
        ExprKind::Unary { operand, .. } => outside_a_term(operand),
        ExprKind::Binary { op, lhs, rhs } => {
            if matches!(op, ast::BinaryOp::Range | ast::BinaryOp::Interact) {
                Some(expr)
            } else {
                outside_a_term(lhs).or_else(|| outside_a_term(rhs))
            }
        }
        ExprKind::Call(call) => call
            .args
            .iter()
            .flatten()
            .chain(call.rest.iter())
            .find_map(outside_a_term),
        _ => Some(expr),
    }
}

/// The one segment of a plain name, or `None` for a qualified path.
fn plain_name(expr: &ast::Expr) -> Option<String> {
    match &expr.kind {
        ast::ExprKind::Name(path) if path.segments.len() == 1 => {
            Some(path.segments[0].text.clone())
        }
        _ => None,
    }
}

/// The left-leaning chain of one operator (`a:b:c`, `a * b * c`), its operands in order.
fn chain(expr: &ast::Expr, op: ast::BinaryOp) -> Vec<&ast::Expr> {
    let mut rights = Vec::new();
    let mut node = expr;
    while let ast::ExprKind::Binary {
        op: inner,
        lhs,
        rhs,
    } = &node.kind
        && *inner == op
    {
        rights.push(&**rhs);
        node = lhs;
    }
    let mut parts = vec![node];
    parts.extend(rights.into_iter().rev());
    parts
}

/// A bracketed sum or difference, which a formula computes as one column where R reads terms
/// (section 7.2, "Arithmetic"): the expression inside the brackets.
fn bracketed_sum(expr: &ast::Expr) -> Option<&ast::Expr> {
    match &expr.kind {
        ast::ExprKind::Paren(inner) => match &inner.kind {
            ast::ExprKind::Binary {
                op: ast::BinaryOp::Add | ast::BinaryOp::Sub,
                ..
            } => Some(inner),
            ast::ExprKind::Paren(_) => bracketed_sum(inner),
            _ => None,
        },
        _ => None,
    }
}

/// Whether two lowered expressions are the same literal (for the keys of a mapping literal).
fn same_literal(a: &ExprKind, b: &ExprKind) -> bool {
    match (a, b) {
        (ExprKind::Int(x), ExprKind::Int(y)) => x == y,
        (ExprKind::Float(x), ExprKind::Float(y)) => x == y,
        (ExprKind::Int(x), ExprKind::Float(y)) | (ExprKind::Float(y), ExprKind::Int(x)) => {
            *x as f64 == *y
        }
        (ExprKind::Str(x), ExprKind::Str(y)) => x == y,
        (ExprKind::Bool(x), ExprKind::Bool(y)) => x == y,
        (ExprKind::Na, ExprKind::Na) => true,
        _ => false,
    }
}

/// A column type's element type, and whether it was a column.
fn unwrap_column(ty: &Ty) -> (bool, Ty) {
    match ty {
        Ty::Column(inner) => (true, (**inner).clone()),
        other => (false, other.clone()),
    }
}

/// Whether an operator gives a Bool: a comparison or `&&`/`||`.
fn comparison_or_logic(op: ast::BinaryOp) -> bool {
    use ast::BinaryOp as B;
    matches!(
        op,
        B::Eq | B::Ne | B::Lt | B::Le | B::Gt | B::Ge | B::And | B::Or
    )
}

/// The names of `core` that are not functions: the type names (section 3.7, "Words and types")
/// and the values reserved for later with their meaning fixed (section 4.3, rules 2 and 5).
/// The namespaces of section 3.7: `dist.normal(...)` names a function, not a method on a value.
const NAMESPACES: &[&str] = &["dist", "power", "spec"];

/// The names among them of types that a later release brings (section 4.3, rules 2 and 5, and
/// section 3.6): a signature that names one is told so.
const LATER_TYPES: &[&str] = &[
    "SurveyDesign",
    "Geometry",
    "Bytes",
    "FileRef",
    "Duration",
    "Period",
    "Matrix",
    "Vector",
    "Network",
    "Diagram",
    "RichText",
];

const RESERVED_CORE_NAMES: &[&str] = &[
    "Bool",
    "Int",
    "Float",
    "Str",
    "Date",
    "DateTime",
    "Category",
    "Frame",
    "Table",
    "Column",
    "List",
    "Record",
    "Mapping",
    "Range",
    "Var",
    "Vars",
    "Term",
    "Terms",
    "Formula",
    "Model",
    "Dag",
    "Distribution",
    "Result",
    "Failed",
    "Nothing",
    "Any",
    "Type",
    "Plot",
    "SurveyDesign",
    "Geometry",
    "Bytes",
    "FileRef",
    "Duration",
    "Period",
    "Matrix",
    "Vector",
    "Network",
    // Kept for the diagram block and for rich text in labels (open decision #119).
    "Diagram",
    "RichText",
    "matrix",
    "vector",
    "transpose",
    "dist",
    "power",
    "spec",
];

/// What Z0103 says of a name the catalogue has for a later release (open decision #196;
/// release 0.9.0, step 35): the release and the package, as `zeff help <name>` says them, and
/// that command for the rest. A name the catalogue has in two packages is given both. A name
/// it has only as an option of a function (`poisson`, a family of `glm`) is said to be one.
/// Constants and blocks are not called and are left out.
fn arrives_later(name: &str) -> Option<String> {
    let catalogue = zeff_registry::Catalogue::compiled().ok()?;
    let rows = catalogue.rows_named(name);
    let places = |function: bool| {
        let mut places: Vec<String> = Vec::new();
        for row in &rows {
            let is_function = matches!(
                row.kind.as_str(),
                "function" | "frame method" | "result method"
            );
            if is_function != function || (!function && row.kind != "option") {
                continue;
            }
            let when = if row.status == "roadmap" {
                "a release after 1.0".to_string()
            } else {
                format!("release {}", row.release)
            };
            let place = format!("with {when}, in the `{}` package", row.package);
            if !places.contains(&place) {
                places.push(place);
            }
        }
        places
    };
    let functions = places(true);
    if !functions.is_empty() {
        return Some(format!(
            "`{name}` arrives {}. `zeff help {name}` says what it will do",
            functions.join(", and ")
        ));
    }
    let options = places(false);
    if options.is_empty() {
        return None;
    }
    Some(format!(
        "`{name}` arrives {}, as an option and not a function of its own. `zeff help {name}` says what it will do",
        options.join(", and ")
    ))
}

/// The advice of Z0103 for the two calls an R user writes inside a formula and Zeff does not
/// have (open decision #196, option A; release 0.9.0, step 35), with the term as Zeff writes
/// it, made from what the script wrote:
///
/// - `I(exper^2)`: arithmetic in a formula is worked out before fitting (Language Reference,
///   section 7.2), so the term stands without `I()`. A power, a call and a name stand as they
///   are; anything else goes in brackets, where the operators are arithmetic and not the
///   formula's own (`I(a * b)` is `(a * b)`, since a bare `a * b` crosses the two).
/// - `poly(exper, 2)`: the powers written out, and the polynomial contrasts of an ordered
///   category, which is the other thing R's `poly` is used for.
fn r_formula_idiom(name: &str, args: &[ast::Arg]) -> Option<Vec<String>> {
    let mut positional = args.iter().filter_map(|a| match a {
        ast::Arg::Positional(e) => Some(e),
        _ => None,
    });
    let first = positional.next();
    // Whether a term can take a power, or stand in a formula, without brackets of its own.
    let stands = |e: &ast::Expr| {
        matches!(
            e.kind,
            ast::ExprKind::Name(_)
                | ast::ExprKind::Call { .. }
                | ast::ExprKind::Paren(_)
                | ast::ExprKind::Int(_)
                | ast::ExprKind::Float(_)
        )
    };
    match name {
        "I" => {
            let advice = match first {
                Some(e)
                    if stands(e)
                        || matches!(
                            &e.kind,
                            ast::ExprKind::Binary {
                                op: ast::BinaryOp::Pow,
                                ..
                            }
                        ) =>
                {
                    format!("write `{}`", written(e))
                }
                Some(e) => format!(
                    "write `({})`, since operators inside brackets are arithmetic",
                    written(e)
                ),
                None => "write the term as it is, `exper^2`".to_string(),
            };
            Some(vec![format!(
                "arithmetic in a formula is worked out before fitting, so `I()` is not needed: {advice}"
            )])
        }
        "poly" => {
            let x = match first {
                Some(e) if stands(e) => written(e),
                Some(e) => format!("({})", written(e)),
                None => "x".to_string(),
            };
            // The degree: the second argument, or `degree:`, where it is a whole number written
            // out; two where it cannot be read.
            let degree = positional
                .next()
                .or_else(|| {
                    args.iter().find_map(|a| match a {
                        ast::Arg::Named { name, value } if name.text == "degree" => Some(value),
                        _ => None,
                    })
                })
                .and_then(|e| match e.kind {
                    ast::ExprKind::Int(k) if k >= 1 => Some(k),
                    _ => None,
                })
                .unwrap_or(2);
            let power = |k: i64| {
                if k == 1 {
                    x.clone()
                } else {
                    format!("{x}^{k}")
                }
            };
            let powers = if degree <= 5 {
                format!(
                    "`{}`",
                    (1..=degree).map(power).collect::<Vec<_>>().join(" + ")
                )
            } else {
                format!(
                    "`{} + {} + {}`, and so on up to `{}`",
                    power(1),
                    power(2),
                    power(3),
                    power(degree)
                )
            };
            Some(vec![
                format!(
                    "write the powers out: {powers}. In a model with an intercept the fitted values are those of R's `poly`, and the coefficients those of `raw = TRUE`"
                ),
                "for an ordered category, `category(x, contrast: poly)` gives the polynomial contrasts".to_string(),
            ])
        }
        _ => None,
    }
}

/// A type as written in a signature, for a message.
fn written_type(ty: &ast::Type) -> String {
    match &ty.kind {
        ast::TypeKind::Named { path, args } => {
            let name = path_text(path);
            if args.is_empty() {
                name
            } else {
                format!(
                    "{name}<{}>",
                    args.iter().map(written_type).collect::<Vec<_>>().join(", ")
                )
            }
        }
        ast::TypeKind::Nullable(inner) => format!("{}?", written_type(inner)),
        ast::TypeKind::Words(words) => words
            .iter()
            .map(|w| w.text.clone())
            .collect::<Vec<_>>()
            .join(" | "),
        ast::TypeKind::Fn { .. } => "Fn(...)".to_string(),
        ast::TypeKind::Record(_) => "{...}".to_string(),
    }
}

/// FNV-1a over a text's bytes: the same on every target.
fn fnv1a(text: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// A diagnostic whose only evidence is a schema cached from the last run is a warning, marked
/// `from last run`, never an error (section 11, "Checking before running").
fn from_last_run_if(mut diagnostic: Diagnostic, schema: &FrameSchema) -> Diagnostic {
    if schema.from_last_run {
        diagnostic.severity = Severity::Warning;
        diagnostic.message.push_str(" (from last run)");
        diagnostic = diagnostic.mark("from last run");
    }
    diagnostic
}

/// Every `return` with a value inside a block, at any depth: in the block's statements, in the
/// branches of an `if` and in the body of a loop.
fn returns_in<'e>(block: &'e Block, out: &mut Vec<&'e Expr>) {
    fn in_expr<'e>(expr: &'e Expr, out: &mut Vec<&'e Expr>) {
        match &expr.kind {
            ExprKind::Block(block) => returns_in(block, out),
            ExprKind::If {
                then, otherwise, ..
            } => {
                returns_in(then, out);
                if let Some(otherwise) = otherwise {
                    returns_in(otherwise, out);
                }
            }
            _ => {}
        }
    }
    for statement in &block.statements {
        match statement {
            Statement::Return { value: Some(e), .. } => out.push(e),
            Statement::Let { value, .. }
            | Statement::Print { value, .. }
            | Statement::Expr { value, .. } => in_expr(value, out),
            Statement::For { body, .. } => returns_in(body, out),
            _ => {}
        }
    }
    if let Some(tail) = &block.tail {
        in_expr(tail, out);
    }
}

/// The help of Z0213: a result is read by its methods (open decision #94), so `t.statistic`
/// names them; anything else is a method call missing its parentheses.
pub(crate) fn result_field_help(ty: &Ty, name: &str) -> String {
    match ty {
        Ty::Result(Some(ResultKind::TestResult)) | Ty::Result(None) => format!(
            "a test's result is read by its methods: `.statistic()`, `.df()`, `.p_values()`, `.estimates()`, `.ci()`, `.effect_size()`, `.n_obs()`, `.h0()`, `.h1()` and `.alternative()`. A method call has parentheses: `.{name}()`"
        ),
        Ty::Result(Some(_)) => format!(
            "a fit is read by its methods, by term: `.coef(term)`, `.std_errors(term)`, `.p_values(term)` and `.ci(term)`, or `.estimates()` for them all. A method call has parentheses: `.{name}()`"
        ),
        // A frame whose variables are not known here: the name may be a variable or a method.
        Ty::Frame => format!(
            "{}. A method call has parentheses: `.{name}()`",
            variable_help(name)
        ),
        _ => format!("a method call has parentheses: `.{name}()`"),
    }
}

/// The help of Z0213 where a variable of a frame is read with a dot, `w.wage`: how a variable
/// is read in Zeff (open decision #338).
pub fn variable_help(name: &str) -> String {
    format!(
        "a variable is named inside a function of its frame, as in `.mean({name})`. Its values as a list are `[\"{name}\"]`"
    )
}

/// Whether a text is a name that needs no backticks: letters, digits and `_`, not starting
/// with a digit.
fn is_plain_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|c| c.is_alphabetic() || c == '_')
        && chars.all(|c| c.is_alphanumeric() || c == '_')
}
