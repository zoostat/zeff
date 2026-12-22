//! The form of a statement apart from where it is written (Engine and Project Specification,
//! section 8.3, point 4: a statement's result is kept under a hash of its IR and of the IR of
//! every function of the project it reaches).
//!
//! The IR names a binding and a function by its place in the program's lists, and a stretch of
//! text by its offsets in the file. So the same statement has another IR once a line is
//! written above it, though it does what it did. Here those three are rewritten: a place in
//! the text is counted from the start of the statement, or of the function, that holds it; a
//! binding and a function are numbered in the order the statement first meets them. What is
//! left is the same for the same statement wherever it stands, and differs wherever the
//! statement would do something else: the form is the debug text of the IR itself, so that
//! nothing the interpreter reads is left out of it by an oversight here. A part this module
//! fails to rewrite stays as it was written, which makes two forms differ that need not have,
//! and never makes two forms the same that should differ.
//!
//! The walk names every field of every node, with no `..` and no arm that takes whatever is
//! left, so that a new field or a new kind of node does not compile until it is placed here.

use crate::ir::{Arm, Block, Formula, Instruments, Term, TermKind, TermStep};
use crate::{
    BindingId, Call, Expr, ExprKind, FnId, Function, FunctionValue, Param, Program, RecordField,
    Spread, Statement,
};
use std::fmt::Write as _;
use zeff_diagnostics::Span;

/// What a walk over a statement or a function hands over, each to be rewritten where it lies.
pub trait Places {
    /// A stretch of the text.
    fn span(&mut self, span: &mut Span);
    /// A binding's id: `made` where the `let`, the loop or the parameter that binds it is
    /// met, and not where it is read.
    fn binding(&mut self, id: &mut BindingId, made: bool);
    /// The id of a function of the project.
    fn function(&mut self, id: &mut FnId);
    /// An `attempt` is met.
    fn attempt(&mut self) {}
    /// A `timer` is met.
    fn timer(&mut self) {}
}

/// Hand over every place of a statement.
pub fn statement_places(statement: &mut Statement, places: &mut dyn Places) {
    match statement {
        Statement::Let {
            binding,
            value,
            span,
        } => {
            places.span(span);
            places.binding(binding, true);
            expr_places(value, places);
        }
        Statement::Print { value, span } | Statement::Expr { value, span } => {
            places.span(span);
            expr_places(value, places);
        }
        Statement::For {
            binding,
            iter,
            body,
            span,
        } => {
            places.span(span);
            expr_places(iter, places);
            places.binding(binding, true);
            block_places(body, places);
        }
        Statement::Break { span } | Statement::Continue { span } => places.span(span),
        Statement::Return { value, span } => {
            places.span(span);
            if let Some(value) = value {
                expr_places(value, places);
            }
        }
    }
}

/// Hand over every place of a function of the project.
pub fn function_places(function: &mut Function, places: &mut dyn Places) {
    let Function {
        name: _,
        name_span,
        module: _,
        public: _,
        file: _,
        params,
        returns: _,
        body,
        span,
        doc: _,
        hash: _,
    } = function;
    places.span(span);
    places.span(name_span);
    for param in params {
        let Param {
            binding,
            name: _,
            ty: _,
            default,
            optional: _,
            span,
        } = param;
        places.span(span);
        places.binding(binding, true);
        if let Some(default) = default {
            expr_places(default, places);
        }
    }
    block_places(body, places);
}

fn block_places(block: &mut Block, places: &mut dyn Places) {
    let Block {
        statements,
        tail,
        span,
    } = block;
    places.span(span);
    for statement in statements {
        statement_places(statement, places);
    }
    if let Some(tail) = tail {
        expr_places(tail, places);
    }
}

fn call_places(call: &mut Call, places: &mut dyn Places) {
    let Call {
        package: _,
        name: _,
        on: _,
        callee_span,
        args,
        rest,
        definitions,
        spreads,
        order: _,
        lifted: _,
        liftable: _,
        scalar_params: _,
        rest_scalar: _,
        signature: _,
        implicit_receiver: _,
        by_slot: _,
        returns: _,
    } = call;
    places.span(callee_span);
    for arg in args.iter_mut().flatten() {
        expr_places(arg, places);
    }
    for value in rest {
        expr_places(value, places);
    }
    for (_, value) in definitions {
        expr_places(value, places);
    }
    spreads_places(spreads, places);
}

fn spreads_places(spreads: &mut [Spread], places: &mut dyn Places) {
    for spread in spreads {
        let Spread { value, targets: _ } = spread;
        expr_places(value, places);
    }
}

fn term_places(term: &mut Term, places: &mut dyn Places) {
    let Term {
        text: _,
        span,
        kind,
    } = term;
    places.span(span);
    match kind {
        TermKind::Var(_) | TermKind::Range(_, _) => {}
        TermKind::Bound(id) => places.binding(id, false),
        TermKind::Interaction(parts) | TermKind::Product(parts) => {
            for part in parts {
                term_places(part, places);
            }
        }
        TermKind::Expr(expr) => expr_places(expr, places),
    }
}

fn steps_places(steps: &mut [TermStep], places: &mut dyn Places) {
    for step in steps {
        match step {
            TermStep::Add(term) | TermStep::Remove(term) => term_places(term, places),
            TermStep::Intercept(_) => {}
        }
    }
}

fn expr_places(expr: &mut Expr, places: &mut dyn Places) {
    let Expr { ty: _, span, kind } = expr;
    places.span(span);
    match kind {
        ExprKind::Int(_)
        | ExprKind::Float(_)
        | ExprKind::Str(_)
        | ExprKind::Bool(_)
        | ExprKind::Na
        | ExprKind::TypeName { name: _, format: _ }
        | ExprKind::Var(_)
        | ExprKind::Vars(_)
        | ExprKind::Word(_)
        | ExprKind::FromSpread {
            spread: _,
            field: _,
        }
        | ExprKind::Dag(_)
        | ExprKind::Error => {}
        ExprKind::Binding(id) => places.binding(id, false),
        ExprKind::FrameName {
            name: _,
            binding,
            constant,
        } => {
            if let Some(id) = binding {
                places.binding(id, false);
            }
            if let Some(constant) = constant {
                expr_places(constant, places);
            }
        }
        ExprKind::VarOrBound { name: _, binding } => places.binding(binding, false),
        ExprKind::Term(inner) | ExprKind::TermExpr(inner) => expr_places(inner, places),
        ExprKind::FrameExpr {
            expr: inner,
            text: _,
        } => expr_places(inner, places),
        ExprKind::List(items) => {
            for item in items {
                expr_places(item, places);
            }
        }
        ExprKind::Record(fields) => {
            for field in fields {
                match field {
                    RecordField::Named(_, value) | RecordField::Spread(value) => {
                        expr_places(value, places);
                    }
                }
            }
        }
        ExprKind::Mapping(entries) => {
            for (key, value) in entries {
                expr_places(key, places);
                expr_places(value, places);
            }
        }
        ExprKind::Unary { op: _, operand } => expr_places(operand, places),
        ExprKind::Binary { op: _, lhs, rhs } => {
            expr_places(lhs, places);
            expr_places(rhs, places);
        }
        ExprKind::Range { start, end } => {
            expr_places(start, places);
            expr_places(end, places);
        }
        ExprKind::Index { receiver, index } => {
            expr_places(receiver, places);
            expr_places(index, places);
        }
        ExprKind::Slice {
            receiver,
            start,
            end,
        } => {
            expr_places(receiver, places);
            expr_places(start, places);
            expr_places(end, places);
        }
        ExprKind::Field { receiver, name: _ } => expr_places(receiver, places),
        ExprKind::Listed(inner) => expr_places(inner, places),
        ExprKind::Call(call) => call_places(call, places),
        ExprKind::Attempt(inner) => {
            places.attempt();
            expr_places(inner, places);
        }
        ExprKind::Timer(inner) => {
            places.timer();
            expr_places(inner, places);
        }
        ExprKind::FunctionValue(function) => {
            let FunctionValue {
                package: _,
                name: _,
                script,
                arity: _,
                rest: _,
                signature: _,
                captures,
            } = function;
            if let Some(id) = script {
                places.function(id);
            }
            for id in captures {
                places.binding(id, false);
            }
        }
        ExprKind::CallValue { callee, args } => {
            expr_places(callee, places);
            for arg in args {
                expr_places(arg, places);
            }
        }
        ExprKind::CallFn {
            function,
            callee_span,
            args,
            spreads,
            order: _,
        } => {
            places.function(function);
            places.span(callee_span);
            for arg in args.iter_mut().flatten() {
                expr_places(arg, places);
            }
            spreads_places(spreads, places);
        }
        ExprKind::Block(block) => block_places(block, places),
        ExprKind::If {
            condition,
            then,
            otherwise,
        } => {
            expr_places(condition, places);
            block_places(then, places);
            if let Some(otherwise) = otherwise {
                block_places(otherwise, places);
            }
        }
        ExprKind::Case(arms) => {
            for arm in arms {
                let Arm {
                    condition,
                    value,
                    span,
                } = arm;
                places.span(span);
                if let Some(condition) = condition {
                    expr_places(condition, places);
                }
                expr_places(value, places);
            }
        }
        ExprKind::ListFor {
            binding,
            iter,
            body,
        } => {
            expr_places(iter, places);
            places.binding(binding, true);
            block_places(body, places);
        }
        ExprKind::Formula(formula) => {
            let Formula { outcome, steps } = formula;
            if let Some(outcome) = outcome {
                term_places(outcome, places);
            }
            steps_places(steps, places);
        }
        ExprKind::FormulaSteps { formula, steps } => {
            expr_places(formula, places);
            steps_places(steps, places);
        }
        ExprKind::Terms(terms) => {
            for term in terms {
                term_places(term, places);
            }
        }
        ExprKind::Instruments(instruments) => {
            let Instruments {
                endogenous,
                excluded,
                included,
            } = instruments;
            for term in endogenous.iter_mut().chain(excluded).chain(included) {
                term_places(term, places);
            }
        }
    }
}

/// A statement of a program in the form that is the same wherever the statement stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Form {
    /// The statement, each function of the project it reaches, and each binding they name,
    /// a line for each.
    pub text: String,
    /// The bindings it reads and does not make, by their ids in the program, in the order
    /// first met: what earlier statements bound. A function it reaches by name reads none;
    /// one written as a value reads what it takes with it.
    pub reads: Vec<BindingId>,
    /// The functions of the project it reaches, by their ids in the program, in the order
    /// first met: those it calls or names, and those they call or name.
    pub functions: Vec<FnId>,
    /// Whether it, or a function it reaches, holds an `attempt`, whose failure keeps the line
    /// it happened at.
    pub attempts: bool,
    /// Whether it, or a function it reaches, holds a `timer`, which reads the clock.
    pub timers: bool,
}

/// The numbering of one form: every binding and function in the order first met.
struct Numbers {
    /// The statement or the function being walked: a place inside it is counted from its
    /// start.
    within: Span,
    /// How many places of the text the walk of `within` has met, and which of them, by that
    /// count, lie outside it and so stay as they are written.
    met: usize,
    elsewhere: Vec<usize>,
    bindings: Vec<(BindingId, bool)>,
    functions: Vec<FnId>,
    attempts: bool,
    timers: bool,
}

impl Numbers {
    fn new() -> Numbers {
        Numbers {
            within: Span::new(0, 0),
            met: 0,
            elsewhere: Vec::new(),
            bindings: Vec::new(),
            functions: Vec::new(),
            attempts: false,
            timers: false,
        }
    }

    fn walk_within(&mut self, within: Span) {
        self.within = within;
        self.met = 0;
        self.elsewhere.clear();
    }
}

impl Places for Numbers {
    fn span(&mut self, span: &mut Span) {
        if self.within.start <= span.start && span.end <= self.within.end {
            span.start -= self.within.start;
            span.end -= self.within.start;
        } else {
            self.elsewhere.push(self.met);
        }
        self.met += 1;
    }

    fn binding(&mut self, id: &mut BindingId, made: bool) {
        let at = match self.bindings.iter().position(|(known, _)| known == id) {
            Some(at) => at,
            None => {
                self.bindings.push((*id, false));
                self.bindings.len() - 1
            }
        };
        if made {
            self.bindings[at].1 = true;
        }
        *id = at;
    }

    fn function(&mut self, id: &mut FnId) {
        let at = match self.functions.iter().position(|known| known == id) {
            Some(at) => at,
            None => {
                self.functions.push(*id);
                self.functions.len() - 1
            }
        };
        *id = at;
    }

    fn attempt(&mut self) {
        self.attempts = true;
    }

    fn timer(&mut self) {
        self.timers = true;
    }
}

/// The form of `statement`, a statement of the top level of `program`.
///
/// The text has a line for the statement, a line for each function it reaches and a line for
/// each binding, in the order first met. Debug text writes a line break inside a string as
/// `\n`, so each stays one line. After the statement and after each function stands the list
/// of its places of the text that lie outside it, by their count in the walk, since those keep
/// the offsets they were written with and must not be taken for places inside.
pub fn form(program: &Program, statement: &Statement) -> Form {
    let mut numbers = Numbers::new();
    let mut text = String::new();
    let mut own = statement.clone();
    let within = match &own {
        Statement::Let { span, .. }
        | Statement::Print { span, .. }
        | Statement::Expr { span, .. }
        | Statement::For { span, .. }
        | Statement::Break { span }
        | Statement::Continue { span }
        | Statement::Return { span, .. } => *span,
    };
    numbers.walk_within(within);
    statement_places(&mut own, &mut numbers);
    let _ = writeln!(text, "statement {own:?}");
    let _ = writeln!(text, "elsewhere {:?}", numbers.elsewhere);
    // The functions reached, each as it is first met: walking one may meet more.
    let mut next = 0;
    while next < numbers.functions.len() {
        let id = numbers.functions[next];
        next += 1;
        match program.functions.get(id) {
            Some(function) => {
                let mut function = function.clone();
                numbers.walk_within(function.span);
                function_places(&mut function, &mut numbers);
                let _ = writeln!(text, "function {function:?}");
                let _ = writeln!(text, "elsewhere {:?}", numbers.elsewhere);
            }
            None => {
                let _ = writeln!(text, "function of no place {id}");
            }
        }
    }
    let mut reads = Vec::new();
    for (id, made) in &numbers.bindings {
        match program.bindings.get(*id) {
            Some(binding) => {
                let _ = writeln!(
                    text,
                    "binding {} {:?} {:?} {:?} {}",
                    if *made { "made" } else { "read" },
                    binding.name,
                    binding.ty,
                    binding.kind,
                    binding.in_function
                );
            }
            None => {
                let _ = writeln!(text, "binding of no place {id}");
            }
        }
        if !made {
            reads.push(*id);
        }
    }
    Form {
        text,
        reads,
        functions: numbers.functions,
        attempts: numbers.attempts,
        timers: numbers.timers,
    }
}
