//! The interpreter: runs the typed IR statement by statement (Engine and Project Specification,
//! section 8.3). Every statement and argument runs when reached, in order; a statement that is
//! not a `let` prints its value; warnings and notes print under the output they belong to; the
//! first error stops the run (Language Reference, sections 3.1, 3.7 and 10.2).

use crate::pragmas::{Allowed, Allows};
use crate::registry::{Bodies, ZeffBodies, ZeffBuiltin};
use std::borrow::Cow;
use std::collections::HashMap;
use zeff_core::display::{PAGE_WIDTH, show, show_width};
use zeff_core::fused;
use zeff_core::operators::{self, ColumnTrouble, Op, Operand, Trouble};
use zeff_core::runtime::{Args, CallContext, Fail, Files, Randomness, Shown, fail};
use zeff_core::value::{
    ColumnExpr, Failure, Formula as FormulaValue, Frame, FunctionValue, Term as TermValue,
    TypeValue, Value,
};
use zeff_diagnostics::{Diagnostic, Severity, Source, Span, did_you_mean};
use zeff_ir::BindingKind;
use zeff_ir::ir::{Arm, BinaryOp, Block, Term, TermKind, TermStep, UnaryOp};
use zeff_ir::{BuiltinForm, Call, Expr, ExprKind, Program, RecordField, Slot, Statement, Ty};

/// What one statement wrote.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct StatementOutput {
    /// The line the statement starts on.
    pub line: u32,
    pub stdout: String,
    /// Its warnings and notes in the short form, and the error that stopped the run, if any.
    pub stderr: String,
    /// What the statement's value is: of a `let`, the value bound; of a statement that is an
    /// expression, its value; none for a statement that gives nothing (`print(...)`, a loop)
    /// or that failed.
    pub result: Option<ResultFacts>,
    /// Whether it drew from the run's stream of random numbers.
    pub drew: bool,
    /// The error that stopped the run at this statement, as the JSON record of the
    /// diagnostic: its code, message, place, advice and, for an error raised inside a
    /// function or a loop, its chain as fields (C22 of open decision #175).
    pub error: Option<String>,
    /// When it began, by the clock of the run's file system (microseconds since 1970 by the
    /// local wall clock), and how long it took in microseconds; none where the run has no
    /// clock. Facts of one run on one machine, for its record: no result rests on them.
    pub began: Option<i64>,
    pub took: Option<i64>,
    /// Each message it raised, as its record keeps it: the warnings and notes printed, in
    /// the order printed, and the error that stopped the run at it.
    pub said: Vec<Said>,
    /// The seed in force when it ended, and whether the engine chose it.
    pub seed: Option<(i64, bool)>,
    /// The hash of its result in the schema of results (`crate::result_schema::hash`), in a
    /// run that takes them: of the value a `let` bound, an expression gave or a `print`
    /// printed. None for a statement that gives no value, that failed, or whose value is not
    /// of the schema.
    pub hash: Option<String>,
    /// The loops it ran, each with its passes, in a run that keeps a record (C23 of open
    /// decision #175).
    pub loops: Vec<crate::run_record::LoopRecord>,
    /// Whether a partial run left it out, as neither asked for nor needed (C12 of open
    /// decision #175): it did not run, and nothing else of it is filled.
    pub skipped: bool,
    /// The key of its result (`crate::result_cache`), in a run that takes the keys: what the
    /// statement is and what it was given, and nothing of where it stands. None for a
    /// statement that reads a value with no identity.
    pub key: Option<crate::result_cache::Key>,
    /// Whether its result came from the result cache and was not computed.
    pub cached: bool,
    /// Each reading `today()` or `now()` gave it, in the order made: the function and the
    /// value as printed.
    pub clock: Vec<(String, String)>,
    /// Each file of the project or of a data root it read, once each: the path as the script
    /// wrote it and the hash of the bytes read. Of a statement whose result came from the
    /// cache, the files its result was computed from.
    pub files: Vec<(String, String)>,
    /// What the value a `let` bound is to a statement that reads it, in a run that takes
    /// keys.
    pub identity: Option<crate::result_schema::Identity>,
}

/// What a kept result gives the run beyond what it prints, says and binds.
struct Reused {
    /// What is said of the result of a statement that is an expression or a `print`.
    facts: Option<ResultFacts>,
    /// The hash of the result, where the run that kept it took one.
    hash: Option<String>,
}

/// The value a `let` bound, as the result cache keeps it.
struct ValueRan {
    written: crate::result_schema::Written,
    /// The hash of the Arrow file of each public table, and of each table of the state.
    public: Vec<String>,
    state_tables: Vec<String>,
    identity: crate::result_schema::Identity,
    is_a_frame: bool,
}

/// A statement that ran to its end, for the result cache.
struct Ran<'r> {
    printed: &'r str,
    /// Its own messages, as raised.
    raised: &'r [Diagnostic],
    silenced_inside: bool,
    facts: Option<&'r ResultFacts>,
    hash: Option<&'r String>,
    value: Option<&'r ValueRan>,
    met: &'r crate::run::Met,
    took: Option<i64>,
    drew: bool,
    /// The seed before it ran, and whether the engine had chosen it.
    seeded_before: (Option<i64>, bool),
    /// How many frames the run held before it.
    held_before: usize,
}

/// A message of a run, for its record: the code, the kind and the message's own sentence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    pub code: String,
    /// `error`, `warning` or `note`.
    pub severity: &'static str,
    pub message: String,
    /// The file and the line it points at, where it points at one: the check's messages do,
    /// a statement's are at the statement.
    pub file: Option<String>,
    pub line: Option<u32>,
    /// For a note of a step inside a project function, the function: the note was not
    /// printed (open decision #284).
    pub inside: Option<String>,
}

impl Said {
    pub fn of(message: &Diagnostic) -> Said {
        Said {
            code: message.code.clone(),
            severity: match message.severity {
                Severity::Error => "error",
                Severity::Warning => "warning",
                Severity::Note => "note",
            },
            message: message.message.clone(),
            file: None,
            line: None,
            inside: message.inside.clone(),
        }
    }
}

/// What a statement's result is, for an interface that says it beside the statement (C5 of
/// open decision #175): its type and its dimensions, never its values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultFacts {
    /// The name a `let` binds it to.
    pub name: Option<String>,
    /// The type, as `type_of` names it: `Frame`, `RegFit`, `Float`.
    pub ty: String,
    /// The rows of a frame or of a table.
    pub rows: Option<u64>,
    /// The variables of a frame; the columns of a table.
    pub columns: Option<u64>,
    /// The length of a column or a list; the fields of a record.
    pub length: Option<u64>,
    /// The observations a fit or a test used.
    pub n: Option<u64>,
}

impl ResultFacts {
    /// The facts of `value`, bound to `name` where a `let` binds it; `None` for nothing.
    pub fn of(name: Option<String>, value: &Value) -> Option<ResultFacts> {
        if matches!(value, Value::Nothing) {
            return None;
        }
        let mut facts = ResultFacts {
            name,
            ty: value.type_name().to_string(),
            rows: None,
            columns: None,
            length: None,
            n: None,
        };
        match value {
            Value::Frame(frame) => {
                facts.rows = Some(frame.table.rows() as u64);
                facts.columns = Some(frame.table.names().len() as u64);
            }
            Value::Table(table) => {
                facts.rows = Some(table.rows.len() as u64);
                facts.columns = Some(table.columns.len() as u64);
            }
            Value::Column(column) => facts.length = Some(column.len() as u64),
            Value::List(items) => facts.length = Some(items.len() as u64),
            Value::Record(fields) => facts.length = Some(fields.len() as u64),
            Value::Fit(fit) => facts.n = Some(fit.n as u64),
            Value::TestResult(result) => facts.n = Some(result.n as u64),
            _ => {}
        }
        Some(facts)
    }
}

/// What a run wrote: the script's output, and the messages beside it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Output {
    /// What the script printed (standard output).
    pub stdout: String,
    /// Warnings, notes and the error that stopped the run, if any (standard error).
    pub stderr: String,
    /// The same, statement by statement, for the example runner.
    pub statements: Vec<StatementOutput>,
    /// What each frame binding held when made and when freed, for `--verbose` (Engine and
    /// Project Specification, section 8.3, point 7: a frame's reported size counts the parent
    /// buffers it keeps alive).
    pub memory: Vec<MemoryNote>,
    /// The columns each statement checked at run time produced (section 11, "from last run"),
    /// under the hash of the statement's text, for the schema cache.
    pub produced: Vec<(u64, Vec<(String, String)>)>,
    /// The frame each `let` of the script bound, under the hash of the statement's text:
    /// each variable's name, count of missing values and label, for the schema cache (open
    /// decision #145).
    pub frames: Vec<crate::schemas::FrameRecord>,
    /// The warnings a pragma silenced, in the order raised (Language Reference, section 11.1).
    pub allowed: Vec<Allowed>,
    /// Under `zeff test`: every `assert` the run evaluated, in order.
    pub checks: Vec<Check>,
    /// The files of the project the run read and those it wrote, each once, by its path from
    /// the project folder, in the order met: what the run's record keeps, so that a later run
    /// does not overwrite a file this one read and can name the run that wrote a file it reads
    /// (open decision #231, L1 and L3).
    pub files_read: Vec<String>,
    pub files_written: Vec<String>,
    /// The files an `import` took from a copy of the import cache and did not parse (Engine
    /// and Project Specification, section 8.7), each as the script writes its path, once for
    /// each import, in the order met.
    pub imports_from_copies: Vec<String>,
    /// The bytes of the Arrow files made to take the hashes of the statements' results, in a
    /// run that takes them. A frame whose hash was known adds none.
    pub hashed_bytes: u64,
    /// For the run's record: the hash of each file of the project that was read, as it was
    /// when first read, and of each that was written, as last written, with its size in
    /// bytes, by the names of the two lists above; and each file of a data root that was
    /// read, by the path the script writes (`lfs:wages.parquet`), in the order met.
    pub hashes_read: std::collections::BTreeMap<String, (String, u64)>,
    pub hashes_written: std::collections::BTreeMap<String, (String, u64)>,
    pub roots_read: Vec<(String, String, u64)>,
    /// For the run's record: each file of the project that was read and that an earlier
    /// recorded run wrote, with that run's name and its script; the files read that this run
    /// had written first; and the files of data roots that were not the files the last run
    /// read, in the order met (open decision #231, L10 and L12).
    pub written_by: std::collections::BTreeMap<String, (String, String)>,
    pub read_own: std::collections::BTreeSet<String>,
    pub roots_changed: Vec<String>,
    /// For the run's record: each change a script made to the files and folders of the
    /// project, in the order made (open decision #393, point 3).
    pub changes: Vec<crate::run::FileChanged>,
    /// The messages of the check that were shown before the run began.
    pub checked: Vec<Said>,
    /// When the run began and how long it took, as each statement's are kept.
    pub began: Option<i64>,
    pub took: Option<i64>,
    /// For a partial run, the statements it was asked to run, by their places from 1.
    pub asked: Option<Vec<usize>>,
}

/// An `assert` evaluated under `zeff test`, where a failed one is kept and the script carries
/// on, so that every check of a script is reported and not the first that fails alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    /// The line of the statement of the script that reached it.
    pub line: u32,
    /// The error it would have stopped the script with, as shown; `None` when it held.
    pub failure: Option<String>,
}

/// One line of the memory record: a frame bound, with its own bytes and the parent bytes it
/// keeps alive, or a binding freed after its last use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemoryNote {
    Bound {
        name: String,
        line: u32,
        own: usize,
        kept: usize,
        /// Whether the frame lies in a copy mapped into memory (section 8.7), whose columns
        /// count as they are read: `own` is then what has been read so far.
        mapped: bool,
    },
    Freed {
        name: String,
        line: u32,
        /// The columns that frames made from this one gathered before it went.
        gathered: usize,
    },
}

pub struct Interpreter<'a> {
    bodies: &'a Bodies,
    files: &'a dyn Files,
    script: &'a str,
    source: &'a Source,
    env: HashMap<usize, Value>,
    /// The last top-level statement that uses each binding, when bindings are freed after their
    /// last use (`zeff run`; section 6, "Memory"); empty when they are kept.
    last_use: HashMap<usize, usize>,
    free_bindings: bool,
    /// The frames the script bound whose record is still to be taken, each with the hash of
    /// its statement.
    bound_frames: Vec<(zeff_ir::BindingId, u64)>,
    program: &'a Program,
    /// A test hook: the statement at this line panics before it runs, to prove that a failure
    /// inside the engine becomes Z9001 and never a crash.
    panic_at_line: Option<u32>,
    /// The page width printed frames and tables wrap at.
    width: usize,
    /// The frames whose methods are being called, innermost last, with the columns each call's
    /// arguments have named so far (section 3.7, "Name lookup").
    receivers: Vec<Receiver>,
    /// The run's randomness: its seed and whether a draw has used it (section 8.3, point 3).
    random: Randomness,
    /// The place of the statement being run among all the statements, 1 for the first. The run's
    /// randomness uses it only to tell one statement from the next: a draw's stream is keyed by the
    /// statement's ordinal among those that draw, which `Randomness` counts.
    statement: u32,
    /// A `break` or `continue` on its way to the loop it belongs to (section 5.2): set where the
    /// statement runs, read after every statement of every block on the way up, taken by the
    /// loop. The checker lets a block that jumps stand only where a statement may.
    jump: Option<Jump>,
    /// Set for the one call in which `map` or `filter` applies a function that is a test by
    /// `is` to an item that may be a failed value (open decision #170): the parameter may
    /// then hold it, where any other function is refused a failed value as an argument.
    admit_failed: bool,
    /// Whether an `attempt` of the statement that is running has caught a failure.
    caught: bool,
    /// The sources of the project's modules, by file, so that a module function's body runs
    /// under its own file and lines.
    sources: Option<&'a HashMap<String, Source>>,
    /// The built-ins written in Zeff, lowered once at engine start.
    zeff: Option<&'a ZeffBodies>,
    /// Whether column expressions run as fused passes (section 8.3, point 10).
    fusion: bool,
    /// The warnings the project's pragmas allow (section 11.1), and those silenced by the
    /// statement being run, on their way to the output.
    allows: Option<&'a Allows>,
    allowed: Vec<Allowed>,
    /// `--deny-warnings`: a warning no pragma allows stops the run as an error.
    deny_warnings: bool,
    /// Whether the hash of each statement's result is taken, for the run's record.
    hash_results: bool,
    /// The frames whose Arrow file has been hashed in this run, each with that hash: the
    /// frames bound by a `let`, and the frames imports gave from or into a copy that is
    /// that file. A frame is hashed once however many statements give it. Only frames the
    /// run still holds are kept here, so that none outlives its binding.
    table_hashes: Vec<(zeff_columns::Table, String)>,
    /// The values given to `print` by the statement at hand, in order, in a run that takes
    /// the hash of each result: the result of a statement that gives nothing and prints.
    given_to_print: Vec<Value>,
    /// For a partial run, the statements to run, by their places from 0, in order: those asked
    /// for with all they need. `None` runs every statement.
    to_run: Option<Vec<usize>>,
    /// How deep the run stands below the statement at hand: one for each call of a function of
    /// the project and each pass of a loop it is inside. A loop met at depth 0 is the
    /// statement's own and its passes are recorded; a `let` met at depth 1 inside a recorded
    /// pass is a step of that pass.
    depth: u32,
    /// The loop of the statement whose passes are being recorded, the pass that is open, the
    /// steps of that pass, and the loops the statement has finished.
    recorder: Option<LoopRecorder>,
    open_pass: Option<OpenPass>,
    pass_steps: Option<Vec<RawStep>>,
    loops: Vec<crate::run_record::LoopRecord>,
    /// When the pass that closed last ended: the next pass begins then, so that the clock is
    /// read once a pass.
    pass_clock: Option<Option<i64>>,
    /// In a run that takes the key of each statement's result (Engine and Project
    /// Specification, section 8.3, point 4): what every key of the run rests on, and the
    /// identity of the value each `let` of the top level has bound, `None` for a value that
    /// has none. A binding that is let go keeps its identity, since a later statement that
    /// reads it could not have been written.
    keys: Option<crate::result_cache::Setting>,
    identities: HashMap<zeff_ir::BindingId, Option<crate::result_schema::Identity>>,
    /// The result cache of the run, where it has one (`crate::result_store`): a statement's
    /// result is taken from it where one is kept under the statement's key and still
    /// stands, and kept in it otherwise.
    results: Option<&'a crate::result_store::Results<'a>>,
    /// Under `zeff test`: the checks of the statement being run, each with the error of a
    /// failed one; `None` in a run, where a failed `assert` stops the script.
    checks: Option<Vec<Option<Diagnostic>>>,
    /// The handle of the run, where it has one: looked at before each step for a cancellation
    /// (section 8.3, point 7).
    control: Option<&'a crate::control::Control>,
    /// Who is told each step of the run, where someone is.
    listener: Option<crate::control::Listener<'a>>,
    /// The line of the statement of the script being run, for the events of its loops.
    line: u32,
    /// The memory budget of the run, in bytes, where it has one (section 8.3, point 7).
    budget: Option<u64>,
    /// Where a statement's imports wait to be judged as each is made, in a run that keeps
    /// copies of what it imports (`crate::budget::ImportRoom`).
    import_room: Option<&'a crate::budget::ImportRoom>,
    /// Where the frames the run's bindings hold at its end are put, where someone wants
    /// them: the interface of a worker, which shows them (step 33e2).
    kept: Option<&'a std::cell::RefCell<Vec<(String, Frame)>>>,
    /// Where each plot a statement of the script makes is put, where someone wants them: an
    /// interface, which draws them at the size of its pane (open decision #197).
    plots: Option<&'a std::cell::RefCell<Vec<PlotMade>>>,
    /// Where the values each statement printed are put, one list for each statement that ran,
    /// where someone wants them: an interface, which asks for a statement's print again at the
    /// width of its pane (open decision #175, C6).
    prints: Option<&'a std::cell::RefCell<Vec<Vec<Shown>>>>,
    /// The values the statement being run has printed so far, each with its place.
    shown: Vec<Shown>,
}

/// A plot a statement of a run made (open decision #197): the value of a `let`, by its name,
/// or of a statement that is an expression, with the line of the statement. A plot handed to
/// `print(...)` is not one: the statement's value is then nothing, and the plot it printed is
/// listed where it was made.
#[derive(Debug, Clone)]
pub struct PlotMade {
    /// The binding that holds it, when the statement is a `let`.
    pub name: Option<String>,
    pub line: u32,
    pub plot: std::rc::Rc<zeff_core::value::Plot>,
}

#[derive(Debug, Clone, PartialEq)]
enum Jump {
    Break,
    Continue,
    /// `return`, carrying the value to the function call it leaves (section 5.3).
    Return(Value),
}

/// A frame whose method is being called: the frame as given, which its options see; the frame
/// with the definitions evaluated so far added, which the definitions after them see (section
/// 3.7, "Definitions in one call"); whether a definition is being evaluated now; and the columns
/// the arguments have named so far.
struct Receiver {
    original: Frame,
    extended: Frame,
    in_definition: bool,
    /// Under `by:`, the group whose definition is being evaluated: its rows of `extended`.
    view: Option<Frame>,
    /// With `view`, the rows of `extended` that the group holds, in order, counted from 0.
    view_rows: Option<std::rc::Rc<[usize]>>,
    used: Vec<String>,
    /// The variables the definition being evaluated has read so far, so that `aggregate` can
    /// say when one of them is a name the call has just redefined (release 0.8.0, step 20k).
    read_now: Vec<String>,
    /// The rows a branch of `case` decides, while what its value says is said again of those
    /// rows alone (step 20k): the frame a name sees in the meantime.
    subset: Option<Frame>,
}

impl Receiver {
    /// The frame a name or a reducer inside the call sees now.
    fn current(&self) -> &Frame {
        if let Some(subset) = &self.subset {
            return subset;
        }
        match (&self.view, self.in_definition) {
            (Some(view), true) => view,
            (_, true) => &self.extended,
            _ => &self.original,
        }
    }

    /// The rows of the group a definition under `by:` is being evaluated on, for a call inside
    /// it; `None` when the call sees the whole frame.
    fn group_rows(&self) -> Option<std::rc::Rc<[usize]>> {
        if self.subset.is_some() {
            return None;
        }
        match (&self.view, self.in_definition) {
            (Some(_), true) => self.view_rows.clone(),
            _ => None,
        }
    }
}

impl<'a> Interpreter<'a> {
    pub fn new(
        program: &'a Program,
        bodies: &'a Bodies,
        files: &'a dyn Files,
        script: &'a str,
        source: &'a Source,
    ) -> Self {
        Interpreter {
            bodies,
            files,
            script,
            source,
            env: HashMap::new(),
            last_use: HashMap::new(),
            free_bindings: true,
            bound_frames: Vec::new(),
            program,
            panic_at_line: None,
            width: PAGE_WIDTH,
            receivers: Vec::new(),
            random: Randomness::default(),
            statement: 0,
            jump: None,
            admit_failed: false,
            caught: false,
            sources: None,
            zeff: None,
            fusion: true,
            allows: None,
            allowed: Vec::new(),
            deny_warnings: false,
            hash_results: false,
            results: None,
            table_hashes: Vec::new(),
            given_to_print: Vec::new(),
            to_run: None,
            depth: 0,
            recorder: None,
            open_pass: None,
            pass_steps: None,
            loops: Vec::new(),
            pass_clock: None,
            keys: None,
            identities: HashMap::new(),
            checks: None,
            control: None,
            listener: None,
            line: 0,
            budget: None,
            import_room: None,
            kept: None,
            plots: None,
            prints: None,
            shown: Vec::new(),
        }
    }

    /// The warnings the project's pragmas allow (section 11.1).
    pub fn with_allows(mut self, allows: &'a Allows) -> Self {
        self.allows = (!allows.is_empty()).then_some(allows);
        self
    }

    /// `--deny-warnings`: the first warning that no pragma allows stops the run.
    /// The handle by which the run is cancelled between its steps.
    pub fn with_control(mut self, control: Option<&'a crate::control::Control>) -> Self {
        self.control = control;
        self
    }

    /// The frames the run's bindings hold when it ends, or stops, are put here by name, in
    /// the order the bindings were made.
    pub fn with_kept(mut self, kept: Option<&'a std::cell::RefCell<Vec<(String, Frame)>>>) -> Self {
        self.kept = kept;
        self
    }

    /// The plots the statements of the run make are put here as each is made, in the order of
    /// the statements; a run that starts empties it.
    pub fn with_plots(mut self, plots: Option<&'a std::cell::RefCell<Vec<PlotMade>>>) -> Self {
        self.plots = plots;
        self
    }

    /// The values each statement prints are put here, a list for each statement that runs, in
    /// the order of the statements; each value with where its text stands in the statement's
    /// output.
    pub fn with_prints(mut self, prints: Option<&'a std::cell::RefCell<Vec<Vec<Shown>>>>) -> Self {
        self.prints = prints;
        self
    }

    /// Whether a host is given the values this run prints and the plots it makes, to print
    /// and draw them again without a run. Such a run takes from the result cache, and keeps
    /// in it, only a `let` that printed nothing: the value is bound from the cache, and the
    /// frame or plot it is goes to the host from the binding. A statement that prints or
    /// shows is run, since the cache holds its text and not the values the host is given;
    /// what it reads is bound already, so it is the printing alone that is done again.
    fn shows(&self) -> bool {
        self.prints.is_some() || self.plots.is_some()
    }

    /// Put the frames of the top-level bindings where they were asked for.
    fn keep_frames(&self) {
        let Some(kept) = self.kept else {
            return;
        };
        let mut ids: Vec<&usize> = self.env.keys().collect();
        ids.sort_unstable();
        let mut frames = kept.borrow_mut();
        frames.clear();
        for id in ids {
            if self.program.bindings[*id].kind == zeff_ir::BindingKind::Let
                && let Some(Value::Frame(frame)) = self.env.get(id)
            {
                frames.push((self.program.bindings[*id].name.clone(), frame.clone()));
            }
        }
    }

    /// The memory budget of the run: a statement whose estimate passes it is not started.
    pub fn with_budget(mut self, budget: Option<u64>) -> Self {
        self.budget = budget;
        self
    }

    /// Where the imports of a statement wait to be judged against the budget as each is
    /// made, for a run that keeps copies of what it imports.
    pub fn with_import_room(mut self, room: Option<&'a crate::budget::ImportRoom>) -> Self {
        self.import_room = room;
        self
    }

    /// What the run holds: the bytes of the frames its bindings hold, each buffer once
    /// however many frames share it.
    fn held(&self) -> u64 {
        let mut seen = std::collections::HashSet::new();
        // The order of the bindings does not change the sum: a shared buffer is counted
        // with whichever frame comes first.
        self.env
            .values()
            .map(|value| match value {
                Value::Frame(frame) => frame.table.bytes_not_in(&mut seen) as u64,
                _ => 0,
            })
            .sum()
    }

    /// The statement about to run, against the budget (Z0704): what the run holds, and what
    /// the statement may add by the rules of `crate::budget` (open decision #143). `None`
    /// where the estimate is within the budget.
    fn over_budget(&self, statement: &Statement, span: Span, budget: u64) -> Option<Fail> {
        use crate::budget::{BYTES_OF_AN_ITEM, LIST_GROWTH, size_text};
        let held = self.held();
        let mut parts: Vec<String> = Vec::new();
        // What the reader of the message can do about each part, said once each.
        let mut ways: Vec<&'static str> = Vec::new();
        let mut step: u64 = 0;
        // Rule 1: a file imported, held as text and built into columns.
        // An import that a copy of an earlier parse may serve is judged when it is made,
        // with its options in hand (`ImportRoom`): what it adds, and whether it waits.
        let mut imports: Vec<(String, u64, bool)> = Vec::new();
        // The files that one import reads together, by a pattern or a list written out, are
        // judged here by what they hold between them, whether or not copies are kept: the
        // reading, and the stack of their frames.
        let mut together: Vec<(String, Vec<String>)> = Vec::new();
        for path in crate::budget::imported(statement) {
            if let Some(size) = self.files.size(path) {
                let (bytes, part) = crate::budget::import_part(path, size);
                step = step.saturating_add(bytes);
                parts.push(part);
                ways.push(crate::budget::IMPORT_WAY);
                let waits = self.import_room.is_some() && self.files.import_may_be_kept(path);
                imports.push((path.to_string(), bytes, waits));
            } else if zeff_data::many::is_pattern(path) {
                together.push((
                    format!("that `{path}` matches"),
                    zeff_data::many::files_now(self.files, path),
                ));
            }
        }
        for list in crate::budget::imported_lists(statement) {
            together.push((
                "of the list".to_string(),
                list.into_iter().map(str::to_string).collect(),
            ));
        }
        for (named, files) in together {
            let sizes: Vec<u64> = files
                .iter()
                .filter_map(|file| self.files.size(file))
                .collect();
            if sizes.is_empty() {
                continue;
            }
            let total = sizes
                .iter()
                .fold(0u64, |sum, size| sum.saturating_add(*size));
            let ways_of = [crate::budget::IMPORT_WAY, crate::budget::STACK_WAY];
            for ((bytes, part), way) in crate::budget::stack_parts(&named, sizes.len(), total)
                .into_iter()
                .zip(ways_of)
            {
                step = step.saturating_add(bytes);
                parts.push(part);
                ways.push(way);
                imports.push((named.clone(), bytes, false));
            }
        }
        // Rule 2: a loop over a range written out. The range is walked, so the loop holds one
        // item; a list built by the loop holds a value for each pass, and while it grows, the
        // room of a growing list.
        match crate::budget::looped(statement) {
            Some((items, true)) => {
                let bytes = items
                    .saturating_mul(BYTES_OF_AN_ITEM)
                    .saturating_mul(LIST_GROWTH);
                step = step.saturating_add(bytes);
                parts.push(format!(
                    "{} for the list of {items} values its loop builds, and up to twice as much again while the list grows",
                    size_text(bytes)
                ));
                ways.push("loop over a shorter range");
            }
            Some((_, false)) => {
                step = step.saturating_add(BYTES_OF_AN_ITEM);
                parts.push(format!(
                    "{} for the one item its loop keeps at a time",
                    size_text(BYTES_OF_AN_ITEM)
                ));
            }
            None => {}
        }
        // Rule 3: the frames the statement reads, once more, which is what a statement that
        // builds a frame, a list or a result from them needs at most while both stand. A
        // statement whose value is one number, one text or nothing builds none of these.
        let mut used: Vec<zeff_ir::BindingId> = Vec::new();
        if crate::budget::may_build(statement) {
            zeff_ir::uses::statement_uses(statement, &mut used);
        }
        used.sort_unstable();
        used.dedup();
        let mut seen = std::collections::HashSet::new();
        let read: u64 = used
            .iter()
            .filter_map(|id| match self.env.get(id) {
                Some(Value::Frame(frame)) => Some(frame.table.bytes_not_in(&mut seen) as u64),
                _ => None,
            })
            .sum();
        if read > 0 {
            step = step.saturating_add(read);
            parts.push(format!(
                "{} for a copy of the frames it reads",
                size_text(read)
            ));
            ways.push("keep fewer variables with `select`");
        }
        let estimate = held.saturating_add(step);
        // Where the run keeps copies of what it imports, an import is judged when it is
        // made, and knows whether it parses a file or reads a copy (`ImportRoom`). The other
        // rules are judged here, as ever.
        if let Some(room) = self.import_room {
            room.close();
            let waiting: u64 = imports
                .iter()
                .filter(|(_, _, waits)| *waits)
                .fold(0, |sum, (_, bytes, _)| sum.saturating_add(*bytes));
            let other = step - waiting;
            if waiting > 0 && held.saturating_add(other) <= budget {
                // The parts of the message that do not wait: the imports that parse for
                // certain, and the other rules.
                let stays = |at: usize| imports.get(at).is_none_or(|(_, _, waits)| !*waits);
                let mut at = 0;
                parts.retain(|_| {
                    at += 1;
                    stays(at - 1)
                });
                let mut at = 0;
                ways.retain(|_| {
                    at += 1;
                    stays(at - 1)
                });
                room.open(crate::budget::Waiting {
                    budget,
                    held,
                    other,
                    parts,
                    ways,
                    paths: imports
                        .into_iter()
                        .filter_map(|(path, _, waits)| waits.then_some(path))
                        .collect(),
                    span,
                    script: self.script.to_string(),
                });
                return None;
            }
        }
        if estimate <= budget {
            return None;
        }
        Some(crate::budget::refusal(
            self.script,
            span,
            held,
            estimate,
            budget,
            &parts,
            &ways,
        ))
    }

    /// Who is told each step of the run.
    pub fn with_listener(mut self, listener: Option<crate::control::Listener<'a>>) -> Self {
        self.listener = listener;
        self
    }

    fn tell(&self, event: crate::control::Event) {
        if let Some(listener) = self.listener {
            listener(&event);
        }
    }

    /// Before a pass of a loop: the run's handle is told, and a run that has been cancelled
    /// stops here with Z0705, the passes before this one kept.
    fn pass_begins(&mut self, pass: usize, of: Option<usize>, span: Span) -> Result<(), Fail> {
        if self.control.is_some_and(|c| c.is_cancelled()) {
            return Err(fail(
                Diagnostic::error(
                    "Z0705",
                    format!("the run was cancelled before pass {pass} of this loop"),
                )
                .in_file(self.script)
                .primary(span, "stopped here")
                .help("the passes before it ran, and what they printed is above. Nothing after this point ran"),
            ));
        }
        // A loop of millions of passes is looked at for a cancellation before each, but tells
        // of itself about a hundred times: where the total is known, at the first pass, the
        // last, and each pass that begins a new hundredth of it; where it is not, at each of
        // the first hundred passes and then at each power of two.
        let told = match of {
            Some(total) if total > 0 => {
                pass == 1 || pass == total || pass * 100 / total != (pass - 1) * 100 / total
            }
            _ => pass <= 100 || pass.is_power_of_two(),
        };
        if told {
            self.tell(crate::control::Event::Pass {
                pass,
                of,
                line: self.line,
            });
        }
        Ok(())
    }

    /// `zeff test`: a failed `assert` is kept in the output's checks and the script carries on.
    pub fn with_checks(mut self, collect: bool) -> Self {
        self.checks = collect.then(Vec::new);
        self
    }

    pub fn with_denied_warnings(mut self, deny: bool) -> Self {
        self.deny_warnings = deny;
        self
    }

    /// Take the hash of each statement's result, and keep the passes of each loop, for the
    /// run's record.
    pub fn with_result_hashes(mut self, take: bool) -> Self {
        self.hash_results = take;
        self
    }

    /// Take the key of each statement's result, under what every key of the run rests on.
    /// The identity of each value a `let` binds is then taken with its hash, which makes the
    /// state of a fit or a test where a hash alone does not.
    pub fn with_keys(mut self, setting: Option<crate::result_cache::Setting>) -> Self {
        self.keys = setting;
        self
    }

    /// Keep each statement's result in the result cache, and take from it what is kept
    /// (Engine and Project Specification, section 8.3, point 4). It is for a run that takes
    /// the keys ([`Interpreter::with_keys`]).
    pub fn with_results(mut self, results: Option<&'a crate::result_store::Results<'a>>) -> Self {
        self.results = results;
        self
    }

    /// The stretches of text a result of `statement` may point into: the statement, and each
    /// function of the project it reaches, in the order of its key.
    fn anchors(&self, span: Span, key: &crate::result_cache::Key) -> crate::result_store::Anchors {
        let mut stretches = vec![(self.script.to_string(), span)];
        for function in &key.functions {
            let function = &self.program.functions[*function];
            stretches.push((function.file.clone(), function.span));
        }
        let mut files = vec![self.script.to_string()];
        if let Some(sources) = self.sources {
            files.extend(sources.keys().cloned());
        }
        crate::result_store::Anchors { stretches, files }
    }

    /// The value an entry of the result cache keeps. A table that a frame of the run holds
    /// is that frame's, so that a fit read back shares the frame it was made on; any other
    /// is read from the cache. `None` where a table is not to be had or the value does not
    /// read.
    fn kept_value(
        &self,
        results: &crate::result_store::Results<'_>,
        kept: &crate::result_store::KeptValue,
    ) -> Option<Value> {
        let table = |hash: &String| {
            self.table_hashes
                .iter()
                .find(|(_, of)| of == hash)
                .map(|(table, _)| table.clone())
                .or_else(|| crate::result_store::kept_table(results.fs, results.root, hash))
        };
        let tables = kept
            .tables
            .iter()
            .map(table)
            .collect::<Option<Vec<zeff_columns::Table>>>()?;
        let state = match &kept.state {
            Some((description, hashes)) => Some(crate::result_schema::State {
                description: description.clone(),
                tables: hashes
                    .iter()
                    .map(table)
                    .collect::<Option<Vec<zeff_columns::Table>>>()?,
            }),
            None => None,
        };
        crate::result_schema::read_with_state(&kept.description, &tables, state.as_ref()).ok()
    }

    /// The kept result of `statement`, where one is kept under `key` and all that the
    /// statement met when it was computed is as it was: the text of the project where the
    /// result holds a place of it, the seed and the statement's place among those that draw
    /// where it drew, and every file it read. The run then stands as if the statement had
    /// run: the value of a `let` is bound, what the statement printed and the messages it
    /// raised are in `printed` and `messages`, its files have been read and its draws drawn.
    /// Nothing is changed where no result is taken.
    fn reuse(
        &mut self,
        statement: &Statement,
        key: &crate::result_cache::Key,
        span: Span,
        printed: &mut String,
        messages: &mut Vec<Diagnostic>,
    ) -> Option<Reused> {
        let results = self.results?;
        if results.fresh || key.timers {
            return None;
        }
        let entry = crate::result_store::find(results.fs, results.root, &key.hash)?;
        let binding = match statement {
            Statement::Let { binding, .. } => Some(*binding),
            _ => None,
        };
        if entry.value.is_some() != binding.is_some() || (self.hash_results && !entry.hashed) {
            return None;
        }
        if self.shows() && (binding.is_none() || !entry.printed.is_empty()) {
            return None;
        }
        if (key.placed || entry.sources.is_some())
            && entry.sources.as_deref() != Some(results.sources.as_str())
        {
            return None;
        }
        if let Some((seed, place)) = entry.drew
            && (self.random.seed != Some(seed)
                || self.random.chosen
                || self.random.drawing.checked_add(1) != Some(place))
        {
            return None;
        }
        if !entry
            .reads
            .iter()
            .all(|read| results.files.holds(&read.written, &read.hash))
        {
            return None;
        }
        let anchors = self.anchors(span, key);
        let said = entry
            .messages
            .iter()
            .map(|kept| crate::result_store::restore_message(kept, self.script, &anchors))
            .collect::<Option<Vec<Diagnostic>>>()?;
        let read_at = entry
            .reads
            .iter()
            .map(|read| crate::result_store::restore_read(read, &anchors))
            .collect::<Option<Vec<Span>>>()?;
        let value = match &entry.value {
            Some(kept) => Some(self.kept_value(results, kept)?),
            None => None,
        };
        // The result stands. From here on the run is brought to where the statement would
        // have left it.
        for item in crate::result_store::items_of(&entry) {
            results.files.used(item);
        }
        for (read, at) in entry.reads.iter().zip(read_at) {
            results
                .files
                .read_again(&read.written, &read.hash, at, &read.script);
        }
        if let Some((_, place)) = entry.drew {
            self.random.drawing = place;
            self.random.used = true;
            self.random.last_statement = self.statement;
            self.random.last_pass = 0;
            self.random.calls_in_statement = 0;
        }
        if let (Some(binding), Some(value), Some(kept)) = (binding, value, &entry.value) {
            self.bind(binding, value);
            self.identities.insert(binding, Some(kept.identity.clone()));
            if let Some(Value::Frame(frame)) = self.env.get(&binding)
                && let Some(of_the_frame) = kept.tables.first()
                && !self
                    .table_hashes
                    .iter()
                    .any(|(hashed, _)| hashed.is_the_table(&frame.table))
            {
                self.table_hashes
                    .push(((*frame.table).clone(), of_the_frame.clone()));
            }
        }
        printed.push_str(&entry.printed);
        *messages = said;
        Some(Reused {
            facts: entry.facts,
            hash: entry.hash,
        })
    }

    /// Keep the result of a statement that ran to its end, under its key, where it is one
    /// that may be kept (`crate::result_store`). Never kept, so always run: a statement that
    /// wrote a file, so that every check on writing is made and the file is there; that
    /// asked the time; that set the seed, or drew under a seed the engine chose; inside
    /// which a pragma silenced a warning, whose record is the run's; in which a failure
    /// was caught that the files or a cancelled run may have caused;
    /// whose value is not of the schema of results; and an `import` alone, whose frame the
    /// import cache keeps.
    fn keep(
        &self,
        statement: &Statement,
        key: &crate::result_cache::Key,
        span: Span,
        ran: Ran<'_>,
    ) {
        use crate::result_store::{BYTES_A_MICROSECOND, BYTES_ALWAYS, Entry, KeptValue};
        let Some(results) = self.results else {
            return;
        };
        let seeded = (self.random.seed, self.random.chosen);
        // A failure that `attempt` caught is a result like any other where it came of the
        // values alone, as a model that does not converge. Where the statement asked the
        // files for anything, the failure may be theirs, a file that is not there or an
        // import the memory budget refused, and it holds only until they change. So does a
        // failure caught in a run that has been cancelled, which may be the cancelling.
        let outside = self.caught
            && (ran.met.asked || self.control.is_some_and(|control| control.is_cancelled()));
        if key.timers
            || outside
            || ran.met.wrote
            || ran.met.listed
            || ran.met.clock
            || ran.silenced_inside
            || seeded != ran.seeded_before
            || (ran.drew && (seeded.0.is_none() || seeded.1))
            || ran.took.unwrap_or(0) < results.from_us
        {
            return;
        }
        let is_let = matches!(statement, Statement::Let { .. });
        if is_let != ran.value.is_some() {
            return;
        }
        if self.shows() && (!is_let || !ran.printed.is_empty()) {
            return;
        }
        let anchors = self.anchors(span, key);
        let Some(messages) = ran
            .raised
            .iter()
            .map(|message| crate::result_store::keep_message(message, self.script, &anchors))
            .collect::<Option<Vec<_>>>()
        else {
            return;
        };
        // The tables the value holds, each with the hash of its file, once each.
        let mut tables: Vec<(&zeff_columns::Table, &String)> = Vec::new();
        if let Some(value) = ran.value {
            let of_state = value
                .written
                .state
                .iter()
                .flat_map(|state| state.tables.iter())
                .zip(&value.state_tables);
            for (table, hash) in value
                .written
                .tables
                .iter()
                .zip(&value.public)
                .chain(of_state)
            {
                if !tables.iter().any(|(_, of)| *of == hash) {
                    tables.push((table, hash));
                }
            }
            // The frame an `import` gave, as it gave it: the import cache keeps it, and the
            // import reads it from there as soon as an entry would be read from here.
            if let Some((frame, _)) = tables.first()
                && value.is_a_frame
                && ran
                    .met
                    .imported
                    .iter()
                    .any(|given| given.is_the_table(frame))
            {
                return;
            }
        }
        // A table that a frame of the run holds is not written: the statement was given
        // the frame, and a run that takes this result holds the frame too. Nor is one that
        // is kept already.
        // In a fresh run a table earlier runs kept is written again, once.
        let again = |hash: &str| {
            results.fresh
                && !results
                    .files
                    .has_used(&crate::result_store::table_item(hash))
        };
        let in_place = |hash: &str| {
            !again(hash) && crate::result_store::has_table(results.fs, results.root, hash)
        };
        let held = &self.table_hashes[..ran.held_before.min(self.table_hashes.len())];
        let to_write: Vec<(&zeff_columns::Table, &String)> = tables
            .into_iter()
            .filter(|(_, hash)| !held.iter().any(|(_, of)| of == *hash) && !in_place(hash.as_str()))
            .collect();
        let bytes = to_write
            .iter()
            .map(|(table, _)| {
                let size = table.byte_size();
                (size.own + size.kept) as u64
            })
            .sum::<u64>()
            .saturating_add(ran.printed.len() as u64);
        let room = BYTES_ALWAYS.saturating_add(
            (ran.took.unwrap_or(0).max(0) as u64).saturating_mul(BYTES_A_MICROSECOND),
        );
        if ran.took.is_some() && bytes > room {
            return;
        }
        // A value that holds a place of the script, and a result that rests on one, stand
        // only in the project's text as it is.
        let bound = key.placed || ran.value.is_some_and(|value| value.identity.placed);
        let entry = Entry {
            key: key.hash.clone(),
            printed: ran.printed.to_string(),
            messages,
            facts: if is_let { None } else { ran.facts.cloned() },
            hashed: self.hash_results,
            hash: ran.hash.cloned(),
            value: ran.value.map(|value| KeptValue {
                description: value.written.description.clone(),
                tables: value.public.to_vec(),
                state: value
                    .written
                    .state
                    .as_ref()
                    .map(|state| (state.description.clone(), value.state_tables.clone())),
                identity: value.identity.clone(),
            }),
            reads: ran
                .met
                .reads
                .iter()
                .map(|read| crate::result_store::keep_read(read, &anchors))
                .collect(),
            drew: ran
                .drew
                .then(|| (seeded.0.unwrap_or(0), self.random.drawing)),
            sources: bound.then(|| results.sources.clone()),
        };
        // The tables first, and the entry only where every one of them is kept: an entry
        // never names a table that was not written.
        if to_write.iter().all(|(table, hash)| {
            let kept = crate::result_store::keep_table(
                results.fs,
                results.root,
                table,
                hash,
                again(hash.as_str()),
            );
            if kept {
                results
                    .files
                    .put(crate::result_store::table_item(hash.as_str()));
            }
            kept
        }) && crate::result_store::keep(results.fs, results.root, &entry)
        {
            // The entry is put, and the tables it names that were in place are used.
            let mut items = crate::result_store::items_of(&entry).into_iter();
            if let Some(of_the_entry) = items.next() {
                results.files.put(of_the_entry);
            }
            for item in items {
                results.files.used(item);
            }
        }
    }

    /// The key of a statement of the top level, as the run stands before it.
    fn key_of(&self, statement: &Statement) -> Option<crate::result_cache::Key> {
        let setting = self.keys.as_ref()?;
        let source = self.source;
        let sources = self.sources;
        let script = self.script;
        crate::result_cache::key(
            setting,
            self.program,
            statement,
            &|file| {
                if file == script {
                    Some(source.text())
                } else {
                    sources
                        .and_then(|sources| sources.get(file))
                        .map(Source::text)
                }
            },
            &|binding| self.identities.get(&binding).cloned().flatten(),
        )
    }

    /// Run only these statements, by their places from 0: a partial run (C12 of open decision
    /// #175). The others are left out, each with an output that says so.
    pub fn with_statements(mut self, to_run: Option<Vec<usize>>) -> Self {
        self.to_run = to_run;
        self
    }

    /// Whether a loop that begins now is the statement's own, and its passes are recorded.
    fn records_loop(&self) -> bool {
        self.hash_results && self.depth == 0 && self.recorder.is_none()
    }

    /// A pass of the recorded loop opens: what the loop variable holds, and where the pass's
    /// messages begin.
    fn pass_opens(&mut self, pass: u64, value: Option<Value>, from: usize) {
        self.depth += 1;
        self.pass_steps = Some(Vec::new());
        let began = match self.pass_clock.take() {
            Some(ended) => ended,
            None => self.files.clock(),
        };
        self.open_pass = Some(OpenPass {
            pass,
            value,
            from,
            began,
        });
    }

    /// The open pass closes: how it ended, the value it gave or the state it returned, and
    /// what `done` said.
    fn pass_closes(
        &mut self,
        ended: &'static str,
        value: Option<&Value>,
        state: Option<Vec<(String, crate::result_schema::json::Json)>>,
        done: Option<bool>,
        messages: &[Diagnostic],
        error: Option<&Diagnostic>,
    ) {
        let Some(open) = self.open_pass.take() else {
            return;
        };
        self.depth = self.depth.saturating_sub(1);
        let steps = self.pass_steps.take().unwrap_or_default();
        let said: Vec<crate::run_record::Message> = messages
            .get(open.from..)
            .unwrap_or_default()
            .iter()
            .chain(error)
            .map(|message| self.pass_message(message))
            .collect();
        let now = self.files.clock();
        self.pass_clock = Some(now);
        let record = RawPass {
            pass: open.pass,
            value: open.value,
            steps,
            given: value.and_then(RawFacts::of),
            state,
            done,
            ended,
            messages: said,
            duration_us: open
                .began
                .zip(now)
                .map(|(began, ended)| (ended - began).max(0)),
        };
        if let Some(recorder) = self.recorder.as_mut() {
            recorder.push(record);
        }
    }

    /// A message raised in a pass, as the record keeps it: the line it points at in the
    /// script, where it points at the script.
    fn pass_message(&self, message: &Diagnostic) -> crate::run_record::Message {
        let said = Said::of(message);
        let line = match message.file.as_deref() {
            Some(file) if file != self.script => None,
            _ => message
                .labels
                .first()
                .map(|label| self.source.line_of(label.span.start)),
        };
        crate::run_record::Message {
            statement: None,
            file: None,
            line,
            code: said.code,
            severity: said.severity.to_string(),
            message: said.message,
            inside: said.inside,
        }
    }

    /// The recorded loop ends, the way `result` says: a pass still open failed with its error.
    fn loop_ends<T>(&mut self, result: &Result<T, Fail>, messages: &[Diagnostic]) {
        if self.open_pass.is_some() {
            let error = result.as_ref().err().map(|error| &**error);
            self.pass_closes("failed", None, None, None, messages, error);
        }
        self.pass_clock = None;
        if let Some(recorder) = self.recorder.take() {
            let record = recorder.finish(|pass| self.pass_record(pass));
            self.loops.push(record);
        }
    }

    /// A pass kept, in the words of the record.
    fn pass_record(&self, pass: RawPass) -> crate::run_record::PassRecord {
        let given = pass.given;
        crate::run_record::PassRecord {
            pass: pass.pass,
            value: pass.value.as_ref().map(Self::in_brief),
            steps: pass
                .steps
                .into_iter()
                .map(|step| crate::run_record::StepRecord {
                    line: step.line,
                    name: self.program.bindings[step.binding].name.clone(),
                    ty: step.facts.ty.to_string(),
                    rows: step.facts.rows,
                    columns: step.facts.columns,
                    length: step.facts.length,
                })
                .collect(),
            ty: given.map(|facts| facts.ty.to_string()),
            rows: given.and_then(|facts| facts.rows),
            columns: given.and_then(|facts| facts.columns),
            length: given.and_then(|facts| facts.length),
            state: pass.state,
            done: pass.done,
            ended: pass.ended.to_string(),
            messages: pass.messages,
            duration_us: pass.duration_us,
        }
    }

    /// A field of `iterate`'s state as the record keeps it: a number, a logical value or `NA`
    /// as itself, and anything else in a few words.
    fn state_json(fields: &[(String, Value)]) -> Vec<(String, crate::result_schema::json::Json)> {
        use crate::result_schema::json::Json;
        fields
            .iter()
            .map(|(name, value)| {
                let json = match value {
                    Value::Int(n) => Json::int(*n),
                    Value::Float(x) => Json::float(*x),
                    Value::Bool(b) => Json::Bool(*b),
                    Value::Na => Json::Null,
                    other => Json::text(Self::in_brief(other)),
                };
                (name.clone(), json)
            })
            .collect()
    }

    /// As a statement ends: the notes a later call of the statement withdrew are taken out with
    /// their marks (open decision #130), and then, out of `messages` from position `from` on,
    /// every warning that a pragma on the
    /// statement beginning at `start` in the file being run allows is taken and recorded. A pragma
    /// covers whatever its statement runs, so this is called as each statement ends, at every
    /// depth, on the messages raised since it began.
    fn silence(&mut self, start: usize, from: usize, messages: &mut Vec<Diagnostic>) {
        withdraw_notes(from, messages);
        let Some(allows) = self.allows else {
            return;
        };
        if from >= messages.len() || !allows.any_on(self.script, start) {
            return;
        }
        let raised = messages.split_off(from);
        for message in raised {
            match allows
                .on(self.script, start, &message.code)
                .filter(|_| crate::pragmas::allowable(&message))
            {
                Some(allow) => {
                    self.allowed
                        .push(Allowed::new(allow, self.script, self.source, &message));
                }
                None => messages.push(message),
            }
        }
    }

    /// Whether column expressions inside frame methods run as fused passes (the default) or
    /// through the tree-walking evaluation that is the oracle of the fused one (Engine and
    /// Project Specification, section 8.3, point 10; `ZEFF_UNFUSED` in the run options).
    pub fn with_fusion(mut self, fusion: bool) -> Self {
        self.fusion = fusion;
        self
    }

    /// The built-ins written in Zeff.
    pub fn with_zeff(mut self, zeff: &'a ZeffBodies) -> Self {
        self.zeff = Some(zeff);
        self
    }

    /// The modules' sources, by project-relative file.
    pub fn with_sources(mut self, sources: &'a HashMap<String, Source>) -> Self {
        self.sources = Some(sources);
        self
    }

    /// The page width frames and tables wrap at (`--width`).
    pub fn with_width(mut self, width: usize) -> Self {
        self.width = width;
        self
    }

    /// Whether a binding is freed after its last use in the script (section 6, "Memory"); a
    /// session keeps every binding.
    pub fn with_freeing(mut self, free: bool) -> Self {
        self.free_bindings = free;
        self
    }

    /// The test hook: make the statement at `line` panic before it runs.
    #[doc(hidden)]
    pub fn with_panic_at(mut self, line: Option<u32>) -> Self {
        self.panic_at_line = line;
        self
    }

    /// Run every statement. The error that stopped the run, if any, is rendered into
    /// `output.stderr` and returned.
    pub fn run(mut self, output: &mut Output) -> Result<(), Fail> {
        if self.free_bindings {
            self.last_use = crate::liveness::last_uses(self.program);
        }
        for (index, statement) in self.program.statements.iter().enumerate() {
            self.statement += 1;
            self.random.pass = 0;
            self.jump = None;
            self.depth = 0;
            self.recorder = None;
            self.open_pass = None;
            self.pass_steps = None;
            self.pass_clock = None;
            self.loops.clear();
            // A partial run leaves out what it was not asked for and does not need.
            if let Some(to_run) = &self.to_run
                && to_run.binary_search(&index).is_err()
            {
                output.statements.push(StatementOutput {
                    line: self.source.line_of(statement_span(statement).start),
                    skipped: true,
                    ..StatementOutput::default()
                });
                continue;
            }
            let mut printed = String::new();
            let mut messages: Vec<Diagnostic> = Vec::new();
            let span = match statement {
                Statement::Let { span, .. }
                | Statement::Print { span, .. }
                | Statement::Expr { span, .. }
                | Statement::For { span, .. }
                | Statement::Break { span }
                | Statement::Continue { span }
                | Statement::Return { span, .. } => *span,
            };
            let line = self.source.line_of(span.start);
            self.line = line;
            // A run that has been cancelled stops before the statement (Z0705): the statements
            // before it ran and keep their output; this one and those after it do not run.
            let of = self.program.statements.len();
            let cancelled = self.control.is_some_and(|c| c.is_cancelled());
            if !cancelled {
                self.tell(crate::control::Event::Started {
                    statement: index + 1,
                    of,
                    line,
                });
            }
            // A failure inside the engine never crashes the run: it is Z9001 at the statement,
            // and the run stops as it would at any error (Language Reference, section 11.1).
            // The plot a statement that is an expression or a `print` gives, for an interface.
            let mut shown_plot = None;
            // The value of a statement that is an expression, for what is said of its result.
            let mut given: Option<ResultFacts> = None;
            // The value a statement that is an expression or a `print` gave, kept until its
            // hash is taken.
            let mut valued: Option<Value> = None;
            let hash_results = self.hash_results;
            let drawn_before = self.random.drawing;
            // The key of the result, as the run stands before the statement.
            let key = self.key_of(statement);
            let keyed = self.keys.is_some();
            let began = self.files.clock();
            // What the statements before this one met is theirs.
            if let Some(results) = self.results {
                let _ = results.files.take_met();
            }
            let seeded_before = (self.random.seed, self.random.chosen);
            self.caught = false;
            // A result kept under the key is taken in place of running the statement, where
            // all that the statement met when it was computed is as it was (section 8.3,
            // point 4). A run that was cancelled stops here whatever is kept.
            let reused = match &key {
                Some(key) if !cancelled && self.panic_at_line != Some(line) => {
                    self.reuse(statement, key, span, &mut printed, &mut messages)
                }
                _ => None,
            };
            if let Some(reused) = &reused {
                given = reused.facts.clone();
            }
            let evaluation = if reused.is_some() {
                Ok(Ok(()))
            } else {
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    if let Some(budget) = self.budget
                        && !cancelled
                        && let Some(over) = self.over_budget(statement, span, budget)
                    {
                        return Err(over);
                    }
                    if cancelled {
                        return Err(fail(
                        Diagnostic::error("Z0705", "the run was cancelled before this statement")
                            .in_file(self.script)
                            .primary(span, "not run")
                            .help("the statements before it ran, and what they printed is above. This one and those after it did not run"),
                    ));
                    }
                    if self.panic_at_line == Some(line) {
                        panic!("a test panic injected at line {line}");
                    }
                    match statement {
                        Statement::Let { binding, value, .. } => self
                            .eval(value, &mut printed, &mut messages)
                            .map(|v| self.bind(*binding, v)),
                        Statement::Print { value, .. } => {
                            self.eval(value, &mut printed, &mut messages).map(|v| {
                                let text = show_width(&v, self.width);
                                if self.prints.is_some() && !text.is_empty() {
                                    self.shown.push(Shown {
                                        at: printed.len(),
                                        len: text.len(),
                                        value: v.clone(),
                                    });
                                }
                                printed.push_str(&text);
                                given = ResultFacts::of(None, &v);
                                if let Value::Plot(plot) = &v {
                                    shown_plot = Some(plot.clone());
                                }
                                if hash_results {
                                    valued = Some(v);
                                }
                            })
                        }
                        Statement::Expr { value, .. } => {
                            self.eval(value, &mut printed, &mut messages).map(|v| {
                                given = ResultFacts::of(None, &v);
                                if let Value::Plot(plot) = &v {
                                    shown_plot = Some(plot.clone());
                                }
                                if hash_results {
                                    valued = Some(v);
                                }
                            })
                        }
                        Statement::For {
                            binding,
                            iter,
                            body,
                            ..
                        } => self
                            .run_for(*binding, iter, body, None, &mut printed, &mut messages)
                            .map(|_| ()),
                        // Outside a loop or a function the parser refuses these (Z0313).
                        Statement::Break { .. }
                        | Statement::Continue { .. }
                        | Statement::Return { .. } => Ok(()),
                    }
                }))
            };
            // For the result cache: the statement's own messages as it raised them, before
            // any pragma on it silences one, and whether a pragma inside it has done so.
            let raised = (self.results.is_some() && reused.is_none()).then(|| messages.clone());
            let silenced_inside = !self.allowed.is_empty();
            let result = match evaluation {
                Ok(result) => result,
                Err(payload) => Err(fail(
                    Diagnostic::error(
                        "Z9001",
                        format!(
                            "internal error: this is a bug in Zeff, not in your script ({})",
                            panic_text(payload.as_ref())
                        ),
                    )
                    .in_file(self.script)
                    .primary(span, "the statement that failed inside the engine")
                    .help("the statements before it ran. Please report the script and the data that led here"),
                )),
            };
            // The messages the statement's reads left behind (a data root's file that
            // changed, W0701) join the statement's own.
            messages.extend(self.files.take_messages());
            once_for_the_statement(&mut messages);
            self.silence(span.start, 0, &mut messages);
            output.allowed.append(&mut self.allowed);
            // `--deny-warnings` (section 11.1): a warning that no pragma allows is an error,
            // and the run stops after the statement that raised it. A statement that failed
            // stops the run with its own error.
            let refused = self.deny_warnings
                && result.is_ok()
                && messages.iter().any(crate::pragmas::deniable);
            let mut statement_errors = String::new();
            let mut first_refused: Option<Diagnostic> = None;
            // What is printed of them: each kind raised in several forms as one line, with its
            // count and the range of its numbers (open decision #420, point 6). The record
            // keeps every message, and a refused run prints each warning as its error.
            let shown = if refused {
                None
            } else {
                Some(crate::kinds::one_line_for_each_kind(&messages))
            };
            for message in shown.as_ref().unwrap_or(&messages) {
                if refused && crate::pragmas::deniable(message) {
                    let error = crate::pragmas::denied(message);
                    statement_errors.push_str(&error.short(Some(line)));
                    first_refused.get_or_insert_with(|| message.clone());
                } else if message.inside.is_none() {
                    // A note of a step inside a project function is in the record alone
                    // (open decision #284).
                    statement_errors.push_str(&message.short(Some(line)));
                }
            }
            let result = match first_refused {
                Some(warning) => Err(fail(warning)),
                None => result,
            };
            let failed = result.is_err();
            // For the run's record: what was printed of the statement's messages, and the
            // error it stopped on.
            let mut said: Vec<Said> = messages
                .iter()
                .map(|message| {
                    if refused && crate::pragmas::deniable(message) {
                        Said::of(&crate::pragmas::denied(message))
                    } else {
                        Said::of(message)
                    }
                })
                .collect();
            if let Err(error) = &result
                && !refused
            {
                said.push(Said::of(error));
            }
            let mut record: Option<String> = None;
            if let Err(error) = &result {
                // The script's source and the modules', so that an error inside a module
                // function names its file and line.
                let mut sources = zeff_diagnostics::Sources::new();
                sources.add(self.source.clone());
                if let Some(modules) = self.sources {
                    for module in modules.values() {
                        sources.add(module.clone());
                    }
                }
                if refused {
                    // The warning that was refused, as the error it was made.
                    record = Some(crate::pragmas::denied(error).to_json(&sources));
                } else {
                    statement_errors.push_str(&error.render(&sources));
                    record = Some(error.to_json(&sources));
                }
            }
            // The checks of the statement, under `zeff test`: a failed one as it is shown.
            if let Some(checks) = self.checks.as_mut() {
                let mut sources = zeff_diagnostics::Sources::new();
                sources.add(self.source.clone());
                if let Some(modules) = self.sources {
                    for module in modules.values() {
                        sources.add(module.clone());
                    }
                }
                for failure in checks.drain(..) {
                    output.checks.push(Check {
                        line,
                        failure: failure.map(|error| error.render(&sources)),
                    });
                }
            }
            if !printed.is_empty() || !statement_errors.is_empty() {
                self.tell(crate::control::Event::Output {
                    stdout: printed.clone(),
                    stderr: statement_errors.clone(),
                });
            }
            output.stdout.push_str(&printed);
            output.stderr.push_str(&statement_errors);
            let mut printed_values = std::mem::take(&mut self.given_to_print);
            if let Some(prints) = self.prints {
                // Kept only where the value's text stands as it was printed: a piece whose
                // text was dropped, or moved, is left to the output as it is.
                let mut pieces = std::mem::take(&mut self.shown);
                pieces.retain(|piece| {
                    printed
                        .get(piece.at..piece.at + piece.len)
                        .is_some_and(|text| text == show_width(&piece.value, self.width))
                });
                pieces.sort_by_key(|piece| piece.at);
                prints.borrow_mut().push(pieces);
            }
            let facts = match statement {
                Statement::Let { binding, .. } if !failed => self.env.get(binding).and_then(|v| {
                    ResultFacts::of(Some(self.program.bindings[*binding].name.clone()), v)
                }),
                _ if failed => None,
                _ => given.take(),
            };
            // How long the statement took is read before the hash of its result is taken:
            // the hash is the record's work, and no part of the statement's.
            let took = began
                .zip(self.files.clock())
                .map(|(began, ended)| (ended - began).max(0));
            // What the imports of the statement learnt is taken in any case, so that the
            // files hold no frame.
            let learnt = self.files.tables_hashed();
            // For the result cache: the frames the run held before the statement, and the
            // value a `let` bound as it is written.
            let held_before = self.table_hashes.len();
            let mut written_value = None;
            // A statement that failed has no result, whether it was computed or its kept
            // result was refused under `--deny-warnings`.
            let hash = if failed {
                None
            } else if let Some(reused) = &reused {
                reused.hash.clone().filter(|_| hash_results)
            } else if !(hash_results || keyed) {
                None
            } else {
                self.table_hashes.extend(learnt);
                // The result of a statement: what a `let` binds or an expression gives.
                // Where it gives nothing and prints, as `print(...)` does, what it printed,
                // or the list of what it printed where that is more than one value. A
                // statement that gives nothing and prints nothing has no result.
                if hash_results && matches!(valued, None | Some(Value::Nothing)) {
                    valued = match printed_values.len() {
                        0 => None,
                        1 => printed_values.pop(),
                        _ => Some(Value::List(std::mem::take(&mut printed_values))),
                    };
                }
                let value = match statement {
                    Statement::Let { binding, .. } => self.env.get(binding),
                    _ => valued.as_ref(),
                };
                let known = &self.table_hashes;
                let knows = |table: &zeff_columns::Table| {
                    known
                        .iter()
                        .find(|(hashed, _)| hashed.is_the_table(table))
                        .map(|(_, hash)| hash.clone())
                };
                // In a run that takes keys, the value a `let` binds is given its identity,
                // and its hash is taken on the way: whatever it is, nothing among them,
                // since a later statement may read it.
                let (hashed, identity) = match (statement, value) {
                    (Statement::Let { .. }, Some(value)) if keyed => {
                        match crate::result_schema::identify(value, &knows) {
                            Ok(identified) => {
                                output.hashed_bytes += identified.state_bytes;
                                written_value = Some(ValueRan {
                                    written: identified.written,
                                    public: identified.public.tables.clone(),
                                    state_tables: identified.state_tables,
                                    identity: identified.identity.clone(),
                                    is_a_frame: matches!(value, Value::Frame(_)),
                                });
                                (Some(identified.public), Some(identified.identity))
                            }
                            Err(_) => (None, None),
                        }
                    }
                    (_, Some(value)) if hash_results => {
                        (crate::result_schema::hash_knowing(value, &knows).ok(), None)
                    }
                    _ => (None, None),
                };
                if let Statement::Let { binding, .. } = statement
                    && keyed
                {
                    self.identities.insert(*binding, identity);
                }
                if let Some(hashed) = &hashed {
                    output.hashed_bytes += hashed.bytes;
                }
                if let (Statement::Let { .. }, Some(Value::Frame(frame)), Some(hashed)) =
                    (statement, value, &hashed)
                    && let Some(of_the_frame) = hashed.tables.first()
                    && !self
                        .table_hashes
                        .iter()
                        .any(|(hashed, _)| hashed.is_the_table(&frame.table))
                {
                    self.table_hashes
                        .push(((*frame.table).clone(), of_the_frame.clone()));
                }
                // The record has the hash in a run that asks for hashes. A statement that
                // gives nothing has no result, and so no hash of one.
                hashed
                    .filter(|_| hash_results && !matches!(value, Some(Value::Nothing)))
                    .map(|hashed| hashed.hash)
            };
            // The result is kept for the next run, where it may be.
            if let (Some(key), Some(raised), false) = (&key, &raised, failed) {
                let met = self
                    .results
                    .map(|results| results.files.take_met())
                    .unwrap_or_default();
                self.keep(
                    statement,
                    key,
                    span,
                    Ran {
                        printed: &printed,
                        raised,
                        silenced_inside,
                        facts: facts.as_ref(),
                        hash: hash.as_ref(),
                        value: written_value.as_ref(),
                        met: &met,
                        took,
                        drew: self.random.drawing != drawn_before,
                        seeded_before,
                        held_before,
                    },
                );
            }
            drop(written_value);
            drop(valued);
            drop(printed_values);
            self.hold_only_hashes_of_frames_held();
            output.statements.push(StatementOutput {
                line,
                stdout: printed,
                stderr: statement_errors,
                result: facts,
                drew: self.random.drawing != drawn_before,
                error: record,
                began,
                took,
                said,
                seed: self.random.seed.map(|seed| (seed, self.random.chosen)),
                hash,
                loops: std::mem::take(&mut self.loops),
                skipped: false,
                key,
                cached: reused.is_some(),
                clock: self.files.take_readings(),
                files: self.files.take_file_reads(),
                identity: match statement {
                    Statement::Let { binding, .. } => {
                        self.identities.get(binding).cloned().flatten()
                    }
                    _ => None,
                },
            });
            if let Some(plots) = self.plots {
                let made = match statement {
                    Statement::Let { binding, .. } => match self.env.get(binding) {
                        Some(Value::Plot(plot)) if !failed => Some(PlotMade {
                            name: Some(self.program.bindings[*binding].name.clone()),
                            line,
                            plot: plot.clone(),
                        }),
                        _ => None,
                    },
                    _ => shown_plot.take().map(|plot| PlotMade {
                        name: None,
                        line,
                        plot,
                    }),
                };
                plots.borrow_mut().extend(made);
            }
            if let Statement::Let { binding, span, .. } = statement
                && let Some(Value::Frame(frame)) = self.env.get(binding)
                && let Some((_, hash)) =
                    self.program.run_time_frames.iter().find(|(s, _)| s == span)
            {
                let columns: Vec<(String, String)> = frame
                    .table
                    .names()
                    .iter()
                    .enumerate()
                    .map(|(i, name)| {
                        let ty = frame
                            .table
                            .column_at(i)
                            .map_or("Unknown", |c| c.ty().name());
                        (name.clone(), ty.to_string())
                    })
                    .collect();
                output.produced.push((*hash, columns));
            }
            // A frame bound by the script: what it holds is recorded when it is let go, or
            // when the run ends (open decision #145).
            if let Statement::Let { binding, span, .. } = statement
                && matches!(self.env.get(binding), Some(Value::Frame(_)))
                && let Some((_, hash)) = self.program.frame_lets.iter().find(|(s, _)| s == span)
            {
                self.bound_frames.push((*binding, *hash));
            }
            if let Statement::Let { binding, .. } = statement
                && let Some(Value::Frame(frame)) = self.env.get(binding)
            {
                let size = frame.table.byte_size();
                output.memory.push(MemoryNote::Bound {
                    name: self.program.bindings[*binding].name.clone(),
                    line,
                    own: size.own,
                    kept: size.kept,
                    mapped: frame.table.lies_in_a_file(),
                });
            }
            if self.free_bindings && !failed {
                self.free_after(index, line, output);
                self.hold_only_hashes_of_frames_held();
            }
            if !cancelled {
                self.tell(crate::control::Event::Finished {
                    statement: index + 1,
                    of,
                    line,
                    failed,
                });
            }
            if failed {
                self.record_frames(None, output);
                self.keep_frames();
                return result.map(|_| ());
            }
        }
        self.record_frames(None, output);
        self.keep_frames();
        Ok(())
    }

    /// Record what the frames the script bound hold, for an editor to show beside their
    /// variables at the next check (open decision #145): each variable's count of missing
    /// values and its label. Of one binding as it is let go, or of all that are left when
    /// the run ends. Only the columns the run has gathered are read: a column still pending
    /// on the frame it was selected from is left out, so that recording never makes a frame
    /// hold more than the run made it hold.
    fn record_frames(&mut self, only: Option<zeff_ir::BindingId>, output: &mut Output) {
        let (now, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.bound_frames)
            .into_iter()
            .partition(|(binding, _)| only.is_none_or(|id| id == *binding));
        self.bound_frames = later;
        for (binding, hash) in now {
            let Some(Value::Frame(frame)) = self.env.get(&binding) else {
                continue;
            };
            let variables: Vec<(String, u64, String)> = frame
                .table
                .names()
                .iter()
                .enumerate()
                .filter_map(|(i, name)| {
                    let column = frame.table.gathered_at(i)?;
                    let label = column
                        .metadata()
                        .get(zeff_columns::MetadataKey::Label)
                        .unwrap_or("");
                    Some((name.clone(), column.n_missing() as u64, label.to_string()))
                })
                .collect();
            output.frames.push(crate::schemas::FrameRecord {
                statement: hash,
                rows: Some(frame.table.rows() as u64),
                variables,
            });
        }
    }

    /// Let go of the hash of every frame no binding holds, and with it of the frame.
    fn hold_only_hashes_of_frames_held(&mut self) {
        if self.table_hashes.is_empty() {
            return;
        }
        let env = &self.env;
        self.table_hashes.retain(|(hashed, _)| {
            env.values().any(
                |value| matches!(value, Value::Frame(frame) if frame.table.is_the_table(hashed)),
            )
        });
    }

    /// Free every top-level binding whose last use is the statement at `index` (or that was never
    /// used, right after its `let`), and let the selections made from a freed frame gather what
    /// they still read from it, so that its buffers go (section 6, "Memory").
    fn free_after(&mut self, index: usize, line: u32, output: &mut Output) {
        let dead: Vec<usize> = self
            .env
            .keys()
            .copied()
            .filter(|id| {
                self.program.bindings[*id].kind == zeff_ir::BindingKind::Let
                    && self.last_use.get(id).is_none_or(|last| *last <= index)
            })
            .collect();
        for id in dead {
            self.record_frames(Some(id), output);
            let Some(value) = self.env.remove(&id) else {
                continue;
            };
            let mut gathered = 0;
            if let Value::Frame(frame) = &value {
                let token = frame.table.token();
                for other in self.env.values() {
                    if let Value::Frame(kept) = other {
                        gathered += kept.table.release(token);
                    }
                }
            }
            output.memory.push(MemoryNote::Freed {
                name: self.program.bindings[id].name.clone(),
                line,
                gathered,
            });
        }
    }

    /// Bind a value to a `let`: a frame or a fit takes the binding's name (for its printed
    /// header and the titles of its tests).
    fn bind(&mut self, binding: zeff_ir::BindingId, mut value: Value) {
        let name = self.program.bindings[binding].name.clone();
        match &mut value {
            Value::Frame(frame) => frame.name = Some(name),
            Value::Fit(fit) => std::rc::Rc::make_mut(fit).name = Some(name),
            _ => {}
        }
        self.env.insert(binding, value);
    }

    /// A block: its statements in order, then its value (section 3.1, "Value of a block"). An
    /// expression statement that is not the last is evaluated for its effects; a `let` inside a
    /// block is fresh each time the block runs (section 3.7, "Block scope").
    fn eval_block(
        &mut self,
        block: &Block,
        printed: &mut String,
        messages: &mut Vec<Diagnostic>,
    ) -> Result<Value, Fail> {
        for statement in &block.statements {
            // The messages the statement raises, for the pragma that may stand on it.
            let raised_from = messages.len();
            let start = match statement {
                Statement::Let { span, .. }
                | Statement::Print { span, .. }
                | Statement::Expr { span, .. }
                | Statement::For { span, .. }
                | Statement::Break { span }
                | Statement::Continue { span }
                | Statement::Return { span, .. } => span.start,
            };
            let ran = self.run_in_block(statement, printed, messages);
            self.silence(start, raised_from, messages);
            ran?;
            // A jump leaves the block at once; the loop it belongs to takes it.
            if self.jump.is_some() {
                return Ok(Value::Nothing);
            }
        }
        match &block.tail {
            Some(tail) => {
                let raised_from = messages.len();
                let value = self.eval(tail, printed, messages);
                self.silence(tail.span.start, raised_from, messages);
                value
            }
            None => Ok(Value::Nothing),
        }
    }

    /// One statement of a block that is not its value.
    fn run_in_block(
        &mut self,
        statement: &Statement,
        printed: &mut String,
        messages: &mut Vec<Diagnostic>,
    ) -> Result<(), Fail> {
        match statement {
            Statement::Let {
                binding,
                value,
                span,
            } => {
                let v = self.eval(value, printed, messages)?;
                if self.depth == 1
                    && self.pass_steps.is_some()
                    && let Some(facts) = RawFacts::of(&v)
                {
                    let line = self.source.line_of(span.start);
                    if let Some(steps) = self.pass_steps.as_mut() {
                        steps.push(RawStep {
                            line,
                            binding: *binding,
                            facts,
                        });
                    }
                }
                self.bind(*binding, v);
            }
            Statement::Expr { value, .. } | Statement::Print { value, .. } => {
                self.eval(value, printed, messages)?;
            }
            Statement::For {
                binding,
                iter,
                body,
                ..
            } => {
                self.run_for(*binding, iter, body, None, printed, messages)?;
            }
            Statement::Break { .. } => self.jump = Some(Jump::Break),
            Statement::Continue { .. } => self.jump = Some(Jump::Continue),
            Statement::Return { value, .. } => {
                let v = match value {
                    Some(e) => self.eval(e, printed, messages)?,
                    None => Value::Nothing,
                };
                self.jump = Some(Jump::Return(v));
            }
        }
        Ok(())
    }

    /// What a `for` runs over (section 5.2): the items of a list, or each variable of a `Vars`
    /// as a `Var`; a range of variables cannot be expanded without a frame.
    /// The items of a value a `for` runs over, held: a list's, or the variables of a list of
    /// variables. A range is walked by the loop itself and never comes here.
    fn items_run_over(&self, value: Value, iter: &Expr) -> Result<Vec<Value>, Fail> {
        match value {
            Value::List(items) => Ok(items),
            Value::Vars(names) => {
                if let Some(range) = names.iter().find(|n| n.contains("..")) {
                    return Err(fail(
                        Diagnostic::error(
                            "Z0221",
                            format!("`for` cannot run over the range `{range}` outside a frame"),
                        )
                        .in_file(self.script)
                        .primary(iter.span, "a range of variables")
                        .help("a range is expanded against the frame it meets. Name the variables one by one, `vars(x1, x2, x3)`"),
                    ));
                }
                Ok(names.into_iter().map(Value::Var).collect())
            }
            Value::Var(name) => Ok(vec![Value::Var(name)]),
            _ => Err(self.internal(iter, "a `for` over something the checker did not refuse")),
        }
    }

    /// The two ends of a range `a..b` (Z0207 where one is `NA`).
    fn range_ends(
        &mut self,
        range: &Expr,
        start: &Expr,
        end: &Expr,
        printed: &mut String,
        messages: &mut Vec<Diagnostic>,
    ) -> Result<(i64, i64), Fail> {
        let (a, b) = (
            self.eval(start, printed, messages)?,
            self.eval(end, printed, messages)?,
        );
        match (a, b) {
            (Value::Int(a), Value::Int(b)) => Ok((a, b)),
            _ => Err(fail(
                Diagnostic::error("Z0207", "a range end is NA")
                    .in_file(self.script)
                    .primary(range.span, "both ends must be Ints")
                    .help("a range runs from one whole number to another: `2..5`"),
            )),
        }
    }

    /// A `for` loop (section 5.2): each pass binds the loop variable, counts as a pass of the
    /// random stream and runs the body; `continue` ends the pass and `break` the loop. With
    /// `collected` the body's value of every pass that does not `continue` is gathered, for
    /// `[for ...]`.
    fn run_for(
        &mut self,
        binding: zeff_ir::BindingId,
        iter: &Expr,
        body: &Block,
        collected: Option<&mut Vec<Value>>,
        printed: &mut String,
        messages: &mut Vec<Diagnostic>,
    ) -> Result<(), Fail> {
        // The statement's own loop keeps its passes for the record; a loop inside a pass or a
        // function is part of that pass or call, and counts as one level deeper.
        let recorded = self.records_loop();
        if recorded {
            let variable = &self.program.bindings[binding];
            self.recorder = Some(LoopRecorder::new(
                "for",
                self.source.line_of(variable.span.start),
                Some(variable.name.clone()),
                None,
            ));
        } else {
            self.depth += 1;
        }
        let result =
            self.run_for_passes(binding, iter, body, collected, recorded, printed, messages);
        if recorded {
            self.loop_ends(&result, messages);
        } else {
            self.depth -= 1;
        }
        result
    }

    #[allow(clippy::too_many_arguments)]
    fn run_for_passes(
        &mut self,
        binding: zeff_ir::BindingId,
        iter: &Expr,
        body: &Block,
        mut collected: Option<&mut Vec<Value>>,
        recorded: bool,
        printed: &mut String,
        messages: &mut Vec<Diagnostic>,
    ) -> Result<(), Fail> {
        // A range is walked, one number at a pass, and never listed: a loop of ten million
        // passes holds one item, and can be cancelled before its first (step 38g of 0.7.0).
        let items: Box<dyn Iterator<Item = Value>> = match &iter.kind {
            ExprKind::Range { start, end } => {
                let (from, to) = self.range_ends(iter, start, end, printed, messages)?;
                Box::new((from..=to).map(Value::Int))
            }
            // A range held under a name or given by a function is walked in the same way
            // (open decision #346).
            _ => match self.eval(iter, printed, messages)? {
                Value::Range(from, to) => Box::new((from..=to).map(Value::Int)),
                other => Box::new(self.items_run_over(other, iter)?.into_iter()),
            },
        };
        // An exact count where the items are held; for a range, its length, which may be
        // more than a machine counts.
        let passes = match items.size_hint() {
            (low, Some(high)) if low == high => Some(high),
            _ => None,
        };
        let before = messages.len();
        let mut made = 0usize;
        for (at, item) in items.enumerate() {
            self.pass_begins(at + 1, passes, iter.span)?;
            self.random.pass += 1;
            if recorded {
                self.pass_opens(at as u64 + 1, Some(item.clone()), messages.len());
            }
            self.bind(binding, item);
            made += 1;
            // An error that leaves a pass takes with it the pass and what the loop variable
            // held (C22 of open decision #175): a field of the error's record, which the
            // message does not print.
            let value = self
                .eval_block(body, printed, messages)
                .map_err(|mut error| {
                    if error.severity == zeff_diagnostics::Severity::Error {
                        let variable = &self.program.bindings[binding];
                        let written = self.source.position(variable.span.start);
                        error.chain.push(zeff_diagnostics::Link::Pass {
                            pass: at as u64 + 1,
                            of: passes.map(|n| n as u64),
                            variable: variable.name.clone(),
                            value: self.env.get(&binding).map_or(String::new(), Self::in_brief),
                            file: self.script.to_string(),
                            line: written.line,
                            column: written.column,
                        });
                    }
                    error
                })?;
            if recorded {
                let ended = match &self.jump {
                    Some(Jump::Break) => "break",
                    Some(Jump::Continue) => "continue",
                    Some(Jump::Return(_)) => "return",
                    None => "next",
                };
                let given = (self.jump.is_none() && collected.is_some()).then_some(&value);
                self.pass_closes(ended, given, None, None, messages, None);
            }
            match self.jump.take() {
                Some(Jump::Break) => break,
                Some(Jump::Continue) => continue,
                // A `return` inside the loop leaves the loop too, on its way to the call.
                Some(Jump::Return(v)) => {
                    self.jump = Some(Jump::Return(v));
                    break;
                }
                None => {
                    if let Some(out) = collected.as_deref_mut() {
                        out.push(value);
                    }
                }
            }
        }
        once_for_the_passes(messages, before, made, "passes");
        Ok(())
    }

    /// A term with its loop variables replaced by the variables they hold (section 5.2, "Loop
    /// variable in a formula"), so that `y ~ educ` is `lwage ~ educ` in this pass and keeps that
    /// name in the result.
    fn resolve_term(
        &self,
        term: &Term,
        at: &Expr,
        messages: &mut Vec<Diagnostic>,
    ) -> Result<Term, Fail> {
        let mut parts = |parts: &[Term]| -> Result<Vec<Term>, Fail> {
            parts
                .iter()
                .map(|p| self.resolve_term(p, at, messages))
                .collect()
        };
        Ok(match &term.kind {
            TermKind::Bound(id) => {
                let name = match self.variable_of_the_frame(*id, messages) {
                    Some(name) => name,
                    None => match self.env.get(id) {
                        Some(Value::Var(name)) => name.clone(),
                        Some(Value::Na)
                            if self.program.bindings[*id].kind == BindingKind::Parameter =>
                        {
                            return Err(self.no_variable_given(
                                "a formula needs a variable here",
                                &self.program.bindings[*id].name,
                                term.span,
                            ));
                        }
                        _ => {
                            return Err(
                                self.internal(at, "a loop variable in a formula holds no variable")
                            );
                        }
                    },
                };
                Term {
                    text: name.clone(),
                    span: term.span,
                    kind: TermKind::Var(name),
                }
            }
            TermKind::Interaction(inner) => {
                let inner = parts(inner)?;
                Term {
                    text: inner
                        .iter()
                        .map(|t| t.text.as_str())
                        .collect::<Vec<_>>()
                        .join(":"),
                    span: term.span,
                    kind: TermKind::Interaction(inner),
                }
            }
            TermKind::Product(inner) => {
                let inner = parts(inner)?;
                Term {
                    text: inner
                        .iter()
                        .map(|t| t.text.as_str())
                        .collect::<Vec<_>>()
                        .join(" * "),
                    span: term.span,
                    kind: TermKind::Product(inner),
                }
            }
            TermKind::Expr(expr) => {
                let (expr, changed) = self.substitute_vars(expr);
                if changed {
                    let text = self.source.text()[term.span.start..term.span.end].to_string();
                    let text = self.substitute_text(&text);
                    Term {
                        text,
                        span: term.span,
                        kind: TermKind::Expr(Box::new(expr)),
                    }
                } else {
                    term.clone()
                }
            }
            TermKind::Var(_) | TermKind::Range(_, _) => term.clone(),
        })
    }

    /// Where a bound name in a formula is a binding of the script, made with `let`, and the
    /// frame the call draws has a variable of that name: the variable, said with a warning
    /// since both exist (section 6, "Names inside a frame's methods"; W0102; open decision
    /// #323). `None` for a parameter, a loop variable or a name bound inside a function, which
    /// come before the frame's variables, and where no frame is in scope or it has no such
    /// variable.
    fn variable_of_the_frame(
        &self,
        id: zeff_ir::BindingId,
        messages: &mut Vec<Diagnostic>,
    ) -> Option<String> {
        let (name, frame_name) = self.variable_before(id)?;
        messages.push(
            Diagnostic::warning(
                "W0102",
                format!("`{name}` is both a variable of {frame_name} and a binding. The variable was used"),
            )
            .help(SET_COMES_SECOND),
        );
        Some(name)
    }

    /// The terms a term of a formula stands for when the statement runs: itself, with its
    /// loop variables replaced, or, for a name bound to a list of variables or of terms, each
    /// of those (section 6; open decisions #274 and #323). A range named in a list of
    /// variables stays a range until it meets the frame.
    fn term_values(
        &self,
        term: &Term,
        at: &Expr,
        messages: &mut Vec<Diagnostic>,
    ) -> Result<Vec<TermValue>, Fail> {
        if let TermKind::Bound(id) = &term.kind
            && self.variable_before(*id).is_none()
        {
            match self.env.get(id) {
                Some(Value::Vars(names)) => {
                    return Ok(names
                        .iter()
                        .map(|name| TermValue {
                            text: name.clone(),
                            kind: match name.split_once("..") {
                                Some((first, last)) => zeff_core::value::TermKind::Range(
                                    first.to_string(),
                                    last.to_string(),
                                    Vec::new(),
                                ),
                                None => zeff_core::value::TermKind::Var(name.clone()),
                            },
                        })
                        .collect());
                }
                Some(Value::Terms(terms)) => return Ok(terms.clone()),
                _ => {}
            }
        }
        Ok(vec![self.term_value(term, at, messages)?])
    }

    /// The variable of the frame in scope that comes before the binding `id`, with the name
    /// the frame is shown by: one of the binding's own name, where the binding was made with
    /// `let` in the script. Asked without a warning.
    fn variable_before(&self, id: zeff_ir::BindingId) -> Option<(String, String)> {
        let binding = &self.program.bindings[id];
        if binding.kind != zeff_ir::BindingKind::Let || binding.in_function {
            return None;
        }
        let frame = self.receivers.last()?.current();
        frame.table.column(&binding.name)?;
        Some((binding.name.clone(), frame.shown_name()))
    }

    /// An expression term with every loop variable that holds a `Var` written as that variable;
    /// whether anything changed.
    fn substitute_vars(&self, expr: &Expr) -> (Expr, bool) {
        let mut changed = false;
        let out = self.substitute_in(expr, &mut changed);
        (out, changed)
    }

    fn substitute_in(&self, expr: &Expr, changed: &mut bool) -> Expr {
        let mut sub = |e: &Expr| Box::new(self.substitute_in(e, changed));
        let kind = match &expr.kind {
            ExprKind::Binding(id) => match self.env.get(id) {
                Some(Value::Var(name)) => {
                    *changed = true;
                    ExprKind::Var(name.clone())
                }
                _ => expr.kind.clone(),
            },
            ExprKind::Unary { op, operand } => ExprKind::Unary {
                op: *op,
                operand: sub(operand),
            },
            ExprKind::Binary { op, lhs, rhs } => ExprKind::Binary {
                op: *op,
                lhs: sub(lhs),
                rhs: sub(rhs),
            },
            ExprKind::List(items) => ExprKind::List(items.iter().map(|e| *sub(e)).collect()),
            ExprKind::Call(call) => {
                let mut call = call.clone();
                for arg in call.args.iter_mut().flatten() {
                    *arg = *sub(arg);
                }
                for arg in call.rest.iter_mut() {
                    *arg = *sub(arg);
                }
                for (_, arg) in call.definitions.iter_mut() {
                    *arg = *sub(arg);
                }
                ExprKind::Call(call)
            }
            _ => expr.kind.clone(),
        };
        Expr {
            ty: expr.ty.clone(),
            span: expr.span,
            kind,
        }
    }

    /// The written text of a term with its loop variables replaced by the variables they hold,
    /// name by name, so that the term's name in a result reads `log(lwage)` and not `log(y)`.
    fn substitute_text(&self, text: &str) -> String {
        let mut out = String::new();
        let mut word = String::new();
        let flush = |word: &mut String, out: &mut String, me: &Self| {
            if word.is_empty() {
                return;
            }
            let replaced = me
                .program
                .bindings
                .iter()
                .enumerate()
                .rev()
                .find(|(_, b)| b.name == *word && b.kind == BindingKind::LoopVariable)
                .and_then(|(id, _)| match me.env.get(&id) {
                    Some(Value::Var(name)) => Some(name.clone()),
                    _ => None,
                });
            out.push_str(&replaced.unwrap_or_else(|| word.clone()));
            word.clear();
        };
        for c in text.chars() {
            if c.is_ascii_alphanumeric() || c == '_' {
                word.push(c);
            } else {
                flush(&mut word, &mut out, self);
                out.push(c);
            }
        }
        flush(&mut word, &mut out, self);
        out
    }

    /// Z0203 when a condition is not one Bool at run time: `NA`, or a column the checker could
    /// not see (a name that is both a variable and a binding).
    fn not_one_bool(&self, of: &str, value: &Value, condition: &Expr) -> Fail {
        let text = self.source.text()[condition.span.start..condition.span.end].trim();
        let (message, label, help) = match value {
            Value::Na => (
                format!("{of} needs one Bool, but the condition is NA"),
                "NA decides nothing".to_string(),
                "an `NA` condition is neither true nor false. Test it first with `is_missing`, or give the comparison a value with `coalesce`",
            ),
            Value::Column(column) if of == "`if`" => (
                format!(
                    "{of} needs one Bool, but `{text}` is {} column",
                    with_article(column.ty().name())
                ),
                "a column, not one value".to_string(),
                "`if` decides what the script does and takes one Bool. A value chosen row by row is a `case`: `case { condition => a, _ => b }` (section 5.1)",
            ),
            other => (
                format!("{of} needs one Bool, but `{text}` is {}", other.type_word()),
                "not a Bool".to_string(),
                "write a comparison, `wages.n_rows() < 30`, or a binding that holds a Bool",
            ),
        };
        fail(
            Diagnostic::error("Z0203", message)
                .in_file(self.script)
                .primary(condition.span, label)
                .help(help),
        )
    }

    /// `case` (section 5.1): the arms in order, the first true one winning and its value alone
    /// evaluated; the first condition that is a column turns the rest row-wise (section 3.7,
    /// "Columns and scalars"), and the rows no arm matches are `NA` with W0208. Which arm
    /// gives the value is the kernel of `core` (`zeff_core::cases`), which a `case` kept in
    /// a mapping runs as well; the arms are evaluated here.
    fn eval_case(
        &mut self,
        arms: &[Arm],
        printed: &mut String,
        messages: &mut Vec<Diagnostic>,
    ) -> Result<Value, Fail> {
        use zeff_core::cases::{self, Failed, Part};
        let conditions: Vec<bool> = arms.iter().map(|arm| arm.condition.is_some()).collect();
        // The rows the arm about to be evaluated decides, when it decides only some of them.
        let decided: std::cell::RefCell<Option<(usize, Vec<usize>, usize)>> =
            std::cell::RefCell::new(None);
        let outcome = cases::choose_over(
            &conditions,
            |part| match part {
                Part::Condition(k) => match &arms[k].condition {
                    Some(condition) => self.eval(condition, printed, messages),
                    None => Ok(Value::Bool(true)),
                },
                Part::Value(k) | Part::Arm(k) => {
                    let some = decided
                        .borrow_mut()
                        .take()
                        .filter(|(arm, rows, of)| *arm == k && rows.len() < *of);
                    match some {
                        Some((_, rows, of)) => {
                            self.eval_branch(&arms[k].value, &rows, of, printed, messages)
                        }
                        None => self.eval(&arms[k].value, printed, messages),
                    }
                }
            },
            |arm, rows, of| *decided.borrow_mut() = Some((arm, rows.to_vec(), of)),
        );
        match outcome {
            Ok(chosen) => {
                messages.extend(chosen.warning());
                if let Some(first) = chosen.defaulted.arms.first() {
                    let written = |k: usize| {
                        let span = arms[k].condition.as_ref().map_or(arms[k].span, |c| c.span);
                        (
                            span,
                            self.source.text()[span.start..span.end].trim().to_string(),
                        )
                    };
                    let names = self.missing_in(arms, &chosen.defaulted);
                    let (span, text) = written(*first);
                    messages.extend(
                        chosen
                            .defaulted_warning(&names, &text)
                            .map(|warning| warning.in_file(self.script).primary(span, "NA here")),
                    );
                }
                Ok(chosen.value)
            }
            Err(Failed::Other(refusal)) => Err(refusal),
            Err(Failed::Trouble(trouble)) => {
                let at = |part: Part| match part {
                    Part::Condition(k) => arms[k]
                        .condition
                        .as_ref()
                        .map_or(arms[k].span, |condition| condition.span),
                    Part::Value(k) => arms[k].value.span,
                    Part::Arm(k) => arms[k].span,
                };
                let text = |k: usize| {
                    let span = at(Part::Condition(k));
                    self.source.text()[span.start..span.end].trim().to_string()
                };
                Err(fail(cases::diagnostic(&trouble, self.script, at, text)))
            }
        }
    }

    /// The variables whose `NA` sent rows of a `case` to its catch-all (W0214): those written
    /// in the conditions that were `NA`, in the order written, that are `NA` in one of the
    /// rows at least. Empty when they do not account for every row (a condition on
    /// `lag(wage)` is `NA` where `wage` is not), or when the `case` is not over the rows of
    /// the frame in scope, and the message then quotes the condition.
    fn missing_in(&self, arms: &[Arm], defaulted: &zeff_core::cases::Defaulted) -> Vec<String> {
        let Some(receiver) = self.receivers.last() else {
            return Vec::new();
        };
        let table = &receiver.current().table;
        let mut names: Vec<String> = Vec::new();
        for k in &defaulted.arms {
            let Some(condition) = &arms[*k].condition else {
                continue;
            };
            zeff_ir::walk::expr(condition, &mut |found| {
                let zeff_ir::walk::Found::Expr(expr) = found else {
                    return;
                };
                let (ExprKind::Var(name)
                | ExprKind::VarOrBound { name, .. }
                | ExprKind::FrameName { name, .. }) = &expr.kind
                else {
                    return;
                };
                let missing = table.column(name).is_some_and(|column| {
                    defaulted
                        .rows
                        .iter()
                        .any(|r| *r < column.len() && column.is_na(*r))
                });
                if missing && !names.contains(name) {
                    names.push(name.clone());
                }
            });
        }
        let accounted = defaulted.rows.iter().all(|r| {
            names.iter().any(|name| {
                table
                    .column(name)
                    .is_some_and(|column| *r < column.len() && column.is_na(*r))
            })
        });
        if accounted { names } else { Vec::new() }
    }

    /// A variable named to a function inside a definition (`mean(spend)`): noted as read by
    /// the definition being evaluated.
    fn reads(&mut self, name: &str) {
        if let Some(receiver) = self.receivers.last_mut()
            && receiver.in_definition
            && !receiver.read_now.iter().any(|read| read == name)
        {
            receiver.read_now.push(name.to_string());
        }
    }

    /// The value of a branch of `case` that decides only some of the rows. It is one column over
    /// every row, as the reducers and the neighbouring rows inside it need; but a warning that
    /// counts rows (values that could not be converted, divisions that gave `NA`) would count
    /// rows the branch never decides, "961 values could not be converted" of rows that earlier
    /// branches took. When the value warns, it is evaluated once more on the rows the branch
    /// decides, and what that evaluation says is what the script is told; a branch whose own
    /// rows give no trouble says nothing (release 0.8.0, step 20k).
    fn eval_branch(
        &mut self,
        value: &Expr,
        rows: &[usize],
        of: usize,
        printed: &mut String,
        messages: &mut Vec<Diagnostic>,
    ) -> Result<Value, Fail> {
        let mut said = Vec::new();
        let result = self.eval(value, printed, &mut said)?;
        let warned = said
            .iter()
            .any(|d| d.severity == zeff_diagnostics::Severity::Warning);
        if warned
            && matches!(result, Value::Column(_))
            && let Some(again) = self.said_of_rows(value, rows, of)
        {
            said = again;
        }
        messages.extend(said);
        Ok(result)
    }

    /// What `value` says when it is evaluated on `rows` of the frame whose method is being
    /// called, which has `of` rows; `None` when there is no such frame or the evaluation fails,
    /// and the caller then keeps what the evaluation on every row said. Nothing of this
    /// evaluation is kept but its messages: its value is dropped, it prints nothing, and the
    /// run's randomness is put back as it was.
    fn said_of_rows(&mut self, value: &Expr, rows: &[usize], of: usize) -> Option<Vec<Diagnostic>> {
        let receiver = self.receivers.last_mut()?;
        let current = receiver.current().clone();
        if current.table.rows() != of {
            return None;
        }
        let before = receiver.subset.replace(Frame {
            table: std::rc::Rc::new(current.table.take_rows(rows)),
            ..current
        });
        let random = self.random.clone();
        let mut again = Vec::new();
        let mut unprinted = String::new();
        let outcome = self.eval(value, &mut unprinted, &mut again);
        self.random = random;
        if let Some(receiver) = self.receivers.last_mut() {
            receiver.subset = before;
        }
        outcome.ok().map(|_| again)
    }

    /// A call of a function the script defines (section 5.3): the arguments evaluated in the
    /// order written, then bound in parameter order with each default evaluated after the
    /// parameters before it and `NA` for an optional parameter left out; a column given to a
    /// scalar parameter is Z0218; the body runs, a `return` leaving it with its value.
    #[allow(clippy::too_many_arguments)]
    fn call_user(
        &mut self,
        function: zeff_ir::FnId,
        callee_span: Span,
        args: &[Option<Expr>],
        spreads: &[zeff_ir::Spread],
        order: &[Slot],
        printed: &mut String,
        messages: &mut Vec<Diagnostic>,
    ) -> Result<Value, Fail> {
        let program = self.program;
        let f = &program.functions[function];
        let mut values: Vec<Option<Value>> = vec![None; f.params.len()];
        for slot in order {
            match slot {
                Slot::Param(i) => {
                    if let Some(expr) = &args[*i] {
                        values[*i] = Some(self.eval(expr, printed, messages)?);
                    }
                }
                Slot::Spread(i) => {
                    let spread = &spreads[*i];
                    let Value::Record(record) = self.eval(&spread.value, printed, messages)? else {
                        return Err(self
                            .internal(&spread.value, "a spread of a value that is not a record"));
                    };
                    for (field, position) in &spread.targets {
                        if let Some((_, v)) = record.iter().find(|(n, _)| n == field) {
                            values[*position] = Some(v.clone());
                        }
                    }
                }
                Slot::Rest(_) | Slot::Definition(_) => {}
            }
        }
        self.enter_user(function, callee_span, args, values, printed, messages)
    }

    /// What a project function was given, read at the call and in the caller's file: a column
    /// where one value is declared (Z0218), a failed value (Z0220), a variable the caller's own
    /// caller left out (Z0406), and a value that is not of the parameter's declared type
    /// (Z0401; open decision #439).
    fn arguments_fit(
        &self,
        f: &zeff_ir::Function,
        callee_span: Span,
        args: &[Option<Expr>],
        values: &[Option<Value>],
    ) -> Result<(), Fail> {
        for (i, (param, value)) in f.params.iter().zip(values).enumerate() {
            let Some(value) = value else { continue };
            let given = args.get(i).and_then(|arg| arg.as_ref());
            let span = given.map_or(callee_span, |arg| arg.span);
            if let Value::Column(column) = value
                && scalar_parameter(&param.ty)
            {
                return Err(self.column_for_one_value(f, param, column, span));
            }
            if let Value::Failed(failure) = value
                && !self.admit_failed
            {
                return Err(self.failed_used(failure, span, "as an argument"));
            }
            if matches!(value, Value::Na)
                && !param.optional
                && param.default.is_none()
                && matches!(param.ty, Ty::Var | Ty::Vars)
                && let Some(arg) = given
                && let Some(left_out) = self.left_out_variable(arg)
            {
                return Err(self.no_variable_given(
                    &format!("`{}` needs a variable for `{}`", f.name, param.name),
                    left_out,
                    arg.span,
                ));
            }
            if !is_of(value, &param.ty) {
                return Err(fail(
                    Diagnostic::error(
                        "Z0401",
                        format!(
                            "`{}` of `{}` must be {}, but this is {}",
                            param.name,
                            f.name,
                            param.ty.with_article(),
                            value.type_word()
                        ),
                    )
                    .in_file(self.script)
                    .primary(span, value.type_word())
                    .help(format!("usage: `{}`", usage_of(f))),
                ));
            }
        }
        Ok(())
    }

    /// A function of the script entered with its arguments evaluated: from here the function sees
    /// its parameters and other functions only (section 5.3), so the frames whose methods enclose
    /// the call are hidden from its defaults and its body, and given back after. A module
    /// function runs under its own file, so that its messages name its lines.
    fn enter_user(
        &mut self,
        function: zeff_ir::FnId,
        callee_span: Span,
        args: &[Option<Expr>],
        values: Vec<Option<Value>>,
        printed: &mut String,
        messages: &mut Vec<Diagnostic>,
    ) -> Result<Value, Fail> {
        let f = &self.program.functions[function];
        // What each argument is, held to the declared type of its parameter (section 5.3,
        // "Types"; open decision #439). The checker held it wherever it knew the argument's
        // type; a value typed only when the script runs is held here, at the call. What was
        // given is read before the function's own file is entered, so that a message about an
        // argument names the caller's line: a column where one value is declared (Z0218), a
        // failed value (Z0220), a variable the caller's own caller left out (Z0406), and a
        // value of another type than the declared one (Z0401).
        let declared = !f.name.starts_with("fn(");
        let fits = if declared {
            self.arguments_fit(f, callee_span, args, &values)
        } else {
            Ok(())
        };
        let saved = std::mem::take(&mut self.receivers);
        let (saved_script, saved_source) = (self.script, self.source);
        if f.file != self.script
            && let Some(source) = self.sources.and_then(|s| s.get(&f.file))
        {
            self.script = source.name();
            self.source = source;
        }
        // What the function was given, in a few words, should it fail: said before the values
        // go to the call.
        let given = Self::given(f, &values);
        // A loop inside the function is part of the call, not a loop of the statement.
        self.depth += 1;
        let result = match fits {
            Ok(()) => self.run_user(f, callee_span, args, values, false, printed, messages),
            Err(refused) => Err(refused),
        };
        self.depth -= 1;
        self.script = saved_script;
        self.source = saved_source;
        self.receivers = saved;
        // And what the body gave is held to the declared result, at the call (open decision
        // #439): the checker held the body wherever it knew the type of what it gives.
        let result = match result {
            Ok(value)
                if declared
                    && !matches!(f.returns, Ty::Nothing | Ty::Unknown)
                    && !is_of(&value, &f.returns) =>
            {
                let gave = match &value {
                    Value::Nothing => "nothing".to_string(),
                    other => other.type_word(),
                };
                Err(fail(
                    Diagnostic::error(
                        "Z0225",
                        format!(
                            "`{}` is declared to return {}, but it gave {gave}",
                            f.name,
                            f.returns.with_article()
                        ),
                    )
                    .in_file(self.script)
                    .primary(callee_span, format!("gave {gave}"))
                    .help(format!(
                        "declare the type the body gives, `-> {}`, or make the body give the declared type",
                        zeff_core::types::type_name(&value)
                    )),
                ))
            }
            other => other,
        };
        // The traceback (open decision #76): an error that leaves a function takes with it the
        // function, what it was given and where it was called, so that an error three calls
        // deep reads from where it was raised out to the line of the script.
        result.map_err(|mut error| {
            if error.severity == zeff_diagnostics::Severity::Error {
                let at = saved_source.position(callee_span.start);
                error.chain.push(zeff_diagnostics::Link::Call {
                    function: f.name.clone(),
                    given,
                    file: saved_script.to_string(),
                    line: at.line,
                    column: at.column,
                });
            }
            error
        })
    }

    /// The arguments a function was given, as a traceback shows them: each parameter with
    /// what it held, in a few words.
    fn given(f: &zeff_ir::Function, values: &[Option<Value>]) -> Vec<(String, String)> {
        f.params
            .iter()
            .zip(values)
            .filter_map(|(param, value)| {
                Some((param.name.clone(), Self::in_brief(value.as_ref()?)))
            })
            .collect()
    }

    /// A value in a few words, for the chain of an error: a number, a logical value or `NA`
    /// as it is, a text in quotes and cut short, a variable by its name, and anything larger
    /// by its type alone.
    fn in_brief(value: &Value) -> String {
        const LONGEST: usize = 24;
        let shown = match value {
            Value::Int(_) | Value::Float(_) | Value::Bool(_) | Value::Na => show(value),
            Value::Str(text) => {
                let cut: String = text.chars().take(LONGEST).collect();
                if cut.len() < text.len() {
                    format!("\"{cut}…\"")
                } else {
                    format!("\"{cut}\"")
                }
            }
            Value::Var(name) => name.clone(),
            // A frame by its shape, which is often what made the call fail.
            Value::Frame(frame) => {
                let (rows, variables) = (frame.table.rows(), frame.table.names().len());
                format!(
                    "a frame of {} {} × {} {}",
                    zeff_diagnostics::count(rows as u64),
                    if rows == 1 { "row" } else { "rows" },
                    variables,
                    if variables == 1 {
                        "variable"
                    } else {
                        "variables"
                    }
                )
            }
            // A small record of single values as it is written, which is what the
            // state of an iteration is.
            Value::Record(fields)
                if fields.len() <= 4
                    && fields.iter().all(|(_, v)| {
                        matches!(
                            v,
                            Value::Int(_) | Value::Float(_) | Value::Bool(_) | Value::Na
                        )
                    }) =>
            {
                let written: Vec<String> = fields
                    .iter()
                    .map(|(name, v)| format!("{name}: {}", show(v).trim_end()))
                    .collect();
                format!("{{{}}}", written.join(", "))
            }
            Value::List(items) => format!(
                "a list of {} {}",
                zeff_diagnostics::count(items.len() as u64),
                if items.len() == 1 { "item" } else { "items" }
            ),
            other => zeff_core::types::type_name(other),
        };
        shown.trim_end().to_string()
    }

    /// Whether a function value is a test by `is` of its one parameter, `fn(f) is(f, Failed)`
    /// or `fn(f) f.is(RegFit)`, alone or under `!`: the functions `map` and `filter` may apply
    /// to a list that holds a failed value (open decision #170; release 0.9.0, step 33b), since
    /// `is` is the function that looks at one (section 3.7, "Failed values").
    fn is_a_test_by_is(&self, function: &FunctionValue) -> bool {
        let Some(index) = function.script else {
            return false;
        };
        let f = &self.program.functions[index];
        let [param] = f.params.as_slice() else {
            return false;
        };
        if !f.body.statements.is_empty() {
            return false;
        }
        let Some(mut body) = f.body.tail.as_deref() else {
            return false;
        };
        // `!is(f, Failed)`: the items that did not fail.
        while let ExprKind::Unary { operand, .. } = &body.kind {
            body = operand;
        }
        matches!(
            &body.kind,
            ExprKind::Call(call)
                if call.package == "core"
                    && call.name == "is"
                    && matches!(
                        call.args.first(),
                        Some(Some(Expr { kind: ExprKind::Binding(id), .. })) if *id == param.binding
                    )
        )
    }

    /// A function value applied to values in parameter order (what `iterate` does with its
    /// `step:` and `done:`): a function of the script through its parameters, a built-in through
    /// its body.
    fn apply(
        &mut self,
        function: &FunctionValue,
        values: Vec<Option<Value>>,
        span: Span,
        printed: &mut String,
        messages: &mut Vec<Diagnostic>,
    ) -> Result<Value, Fail> {
        match function.script {
            Some(index) => {
                let count = self.program.functions[index].params.len();
                let mut values = values;
                values.resize(count, None);
                let args: Vec<Option<Expr>> = vec![None; count];
                self.restore_captured(function);
                self.enter_user(index, span, &args, values, printed, messages)
            }
            None => {
                let package = function.package.clone().unwrap_or_default();
                let spans = vec![None; values.len()];
                self.invoke_builtin(
                    &package,
                    &function.name,
                    values,
                    Vec::new(),
                    span,
                    spans,
                    printed,
                    messages,
                )
            }
        }
    }

    /// A function literal's captured bindings put back in sight before its body runs: the values
    /// they had where it was written (section 3.7, "Functions as values").
    fn restore_captured(&mut self, function: &FunctionValue) {
        for (id, value) in &function.captured {
            self.env.insert(*id, value.clone());
        }
    }

    /// `map(list, f)`, `filter(list, f)` and `reduce(list, f, start)` (Language Reference,
    /// section 3.7, "Functions as values"): `f` applied to each item in order, the results as a
    /// list, the items it answers `true` for, or the running value from `start`. A list holding
    /// a `Failed` item is refused at the call as any list argument is (Z0220); `filter` needs
    /// `true` or `false` from `f` (Z0203 on `NA`).
    fn run_list_function(
        &mut self,
        call: &Call,
        mut values: Vec<Option<Value>>,
        printed: &mut String,
        messages: &mut Vec<Diagnostic>,
    ) -> Result<Value, Fail> {
        let span_of = |i: usize| {
            call.args
                .get(i)
                .and_then(|a| a.as_ref())
                .map_or(call.callee_span, |e| e.span)
        };
        let name = call.name.as_str();
        let (script, callee_span) = (self.script, call.callee_span);
        let internal = move |what: &str| {
            fail(
                Diagnostic::error(
                    "Z9001",
                    format!("internal error: this is a bug in Zeff, not in your script (`{name}` {what})"),
                )
                .in_file(script)
                .primary(callee_span, "the call that failed"),
            )
        };
        let mut take = |i: usize| values.get_mut(i).and_then(Option::take);
        let Some(Value::List(items)) = take(0) else {
            return Err(internal("without a list"));
        };
        let Some(Value::Function(f)) = take(1) else {
            return Err(internal("without a function"));
        };
        let start = take(2);
        let f_span = span_of(1);
        // A function that is a test by `is` may be handed a failed item (open decision #170).
        let tests = self.is_a_test_by_is(&f);
        match name {
            "map" => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    self.admit_failed = tests;
                    out.push(self.apply(&f, vec![Some(item)], f_span, printed, messages)?);
                }
                Ok(Value::List(out))
            }
            "filter" => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    self.admit_failed = tests;
                    match self.apply(&f, vec![Some(item.clone())], f_span, printed, messages)? {
                        Value::Bool(true) => out.push(item),
                        Value::Bool(false) => {}
                        Value::Na => {
                            return Err(fail(
                                Diagnostic::error("Z0203", "`f` of `filter` gave NA where true or false was needed")
                                    .in_file(self.script)
                                    .primary(f_span, "answered NA for an item")
                                    .help("decide the missing case in the function: `!is_missing(x) && x > 0`, or `coalesce(x > 0, false)`"),
                            ));
                        }
                        _ => return Err(internal("got no Bool from `f`")),
                    }
                }
                Ok(Value::List(out))
            }
            _ => {
                let Some(mut running) = start else {
                    return Err(internal("without a start"));
                };
                for item in items {
                    running = self.apply(
                        &f,
                        vec![Some(running), Some(item)],
                        f_span,
                        printed,
                        messages,
                    )?;
                }
                Ok(running)
            }
        }
    }

    /// `iterate` (Language Reference, section 5.5): `step(state, ..args)` until `done(old, new)`
    /// is true or `max:` passes, the final state returned, or every state under `keep: true`,
    /// the starting one first; the number of passes is a note under the result, and stopping
    /// at `max:` is W0805. Without `done:` the passes are exactly `max:`, with neither the
    /// note nor the warning (open decision #275). Every
    /// pass keeps the fields of `start:` (Z0401 otherwise), and `done` must answer true or false
    /// (Z0203 on NA).
    fn run_iterate(
        &mut self,
        call: &Call,
        mut values: Vec<Option<Value>>,
        printed: &mut String,
        messages: &mut Vec<Diagnostic>,
    ) -> Result<Value, Fail> {
        let span_of = |i: usize| {
            call.args
                .get(i)
                .and_then(|a| a.as_ref())
                .map_or(call.callee_span, |e| e.span)
        };
        let script = self.script;
        let at = move |d: Diagnostic, span: Span| d.in_file(script).primary(span, "in this call");
        let mut take = |i: usize| values.get_mut(i).and_then(Option::take);
        let Some(Value::Record(start)) = take(0) else {
            return Err(fail(at(
                Diagnostic::error(
                    "Z9001",
                    "internal error: this is a bug in Zeff, not in your script (`iterate` without a record to start from)",
                ),
                call.callee_span,
            )));
        };
        let Some(Value::Function(step)) = take(1) else {
            return Err(fail(at(
                Diagnostic::error(
                    "Z9001",
                    "internal error: this is a bug in Zeff, not in your script (`iterate` without a step function)",
                ),
                call.callee_span,
            )));
        };
        let done = match take(2) {
            Some(Value::Function(done)) => Some(done),
            None => None,
            Some(_) => {
                return Err(fail(at(
                    Diagnostic::error(
                        "Z9001",
                        "internal error: this is a bug in Zeff, not in your script (`done:` of `iterate` is not a function)",
                    ),
                    call.callee_span,
                )));
            }
        };
        let args: Vec<(String, Value)> = match take(3) {
            Some(Value::Record(fields)) => fields,
            _ => Vec::new(),
        };
        let max = match take(4) {
            Some(Value::Int(n)) => n,
            _ => 1000,
        };
        if max < 1 {
            return Err(fail(
                Diagnostic::error("Z0401", format!("`max:` of `iterate` cannot be {max}"))
                    .in_file(self.script)
                    .primary(span_of(4), "fewer than one pass")
                    .help("`max:` is the most passes to make, at least 1, and 1,000 unless given"),
            ));
        }
        let keep = matches!(take(5), Some(Value::Bool(true)));
        // The further arguments of `step`, by the names of its parameters after the state; a
        // built-in step takes them in the order written.
        let further: Vec<Option<Value>> = match step.script {
            Some(index) => self.program.functions[index]
                .params
                .iter()
                .skip(1)
                .map(|p| {
                    args.iter()
                        .find(|(n, _)| *n == p.name)
                        .map(|(_, v)| v.clone())
                })
                .collect(),
            None => args.iter().map(|(_, v)| Some(v.clone())).collect(),
        };
        let names: Vec<String> = start.iter().map(|(n, _)| n.clone()).collect();
        let step_span = span_of(1);
        let done_span = span_of(2);
        let recorded = self.records_loop();
        if recorded {
            self.recorder = Some(LoopRecorder::new(
                "iterate",
                self.source.line_of(call.callee_span.start),
                None,
                Some(Self::state_json(&start)),
            ));
        } else {
            self.depth += 1;
        }
        let result = self.iterate_passes(
            IterateParts {
                start,
                step,
                done,
                further,
                max,
                keep,
                names,
                callee_span: call.callee_span,
                step_span,
                done_span,
            },
            recorded,
            printed,
            messages,
        );
        if recorded {
            self.loop_ends(&result, messages);
        } else {
            self.depth -= 1;
        }
        result
    }

    /// The passes of `iterate`, from the parts its call was given.
    fn iterate_passes(
        &mut self,
        parts: IterateParts,
        recorded: bool,
        printed: &mut String,
        messages: &mut Vec<Diagnostic>,
    ) -> Result<Value, Fail> {
        let IterateParts {
            start,
            step,
            done,
            further,
            max,
            keep,
            names,
            callee_span,
            step_span,
            done_span,
        } = parts;
        let script = self.script;
        let at = move |d: Diagnostic, span: Span| d.in_file(script).primary(span, "in this call");
        let mut state = start;
        // Under `keep: true` the list begins with the starting state, as a path does.
        let mut states: Vec<Value> = Vec::new();
        if keep {
            states.push(Value::Record(state.clone()));
        }
        let mut passes: i64 = 0;
        let mut converged = false;
        for pass in 1..=max {
            // `max:` is a limit and not a count, so the loop does not know how many passes
            // it will make.
            self.pass_begins(
                usize::try_from(pass).unwrap_or(usize::MAX),
                None,
                callee_span,
            )?;
            if recorded {
                self.pass_opens(pass as u64, None, messages.len());
            }
            let mut given: Vec<Option<Value>> = Vec::with_capacity(1 + further.len());
            given.push(Some(Value::Record(state.clone())));
            given.extend(further.iter().cloned());
            let new = match self.apply(&step, given, step_span, printed, messages)? {
                Value::Record(fields) => fields,
                other => {
                    return Err(fail(at(
                        Diagnostic::error(
                            "Z9001",
                            format!(
                                "internal error: this is a bug in Zeff, not in your script (`step` of `iterate` gave {} where the checker promised a record)",
                                zeff_core::types::type_name(&other)
                            ),
                        ),
                        step_span,
                    )));
                }
            };
            for (n, _) in &new {
                if !names.contains(n) {
                    return Err(fail(
                        Diagnostic::error("Z0401", format!("`step` of `iterate` returned a record with a field `{n}` the state lacks"))
                            .in_file(self.script)
                            .primary(step_span, format!("pass {pass} added `{n}`"))
                            .help(format!("every pass keeps the fields of `start:` ({}). Add `{n}` to `start:` or leave it out of the record `step` returns", names.join(", "))),
                    ));
                }
            }
            for n in &names {
                if !new.iter().any(|(m, _)| m == n) {
                    return Err(fail(
                        Diagnostic::error("Z0401", format!("`step` of `iterate` returned a record without the field `{n}` of the state"))
                            .in_file(self.script)
                            .primary(step_span, format!("pass {pass} dropped `{n}`"))
                            .help(format!("every pass keeps the fields of `start:` ({}). Return `{n}` as well, unchanged if need be", names.join(", "))),
                    ));
                }
            }
            let asked = match &done {
                // Without `done:` the passes are exactly `max:`.
                None => Value::Bool(false),
                Some(done) => self.apply(
                    done,
                    vec![
                        Some(Value::Record(state.clone())),
                        Some(Value::Record(new.clone())),
                    ],
                    done_span,
                    printed,
                    messages,
                )?,
            };
            let stop = match asked {
                Value::Bool(b) => b,
                Value::Na => {
                    return Err(fail(
                        Diagnostic::error("Z0203", "`done` of `iterate` gave NA where true or false was needed")
                            .in_file(self.script)
                            .primary(done_span, format!("NA at pass {pass}"))
                            .help("a comparison with NA is NA. Test the fields with `is_missing` first, or stop on a quantity that is never missing"),
                    ));
                }
                other => {
                    return Err(fail(at(
                        Diagnostic::error(
                            "Z9001",
                            format!(
                                "internal error: this is a bug in Zeff, not in your script (`done` of `iterate` gave {} where the checker promised a Bool)",
                                zeff_core::types::type_name(&other)
                            ),
                        ),
                        done_span,
                    )));
                }
            };
            passes = pass;
            if recorded {
                let kept = Self::state_json(&new);
                let answered = done.as_ref().map(|_| stop);
                self.pass_closes("next", None, Some(kept), answered, messages, None);
            }
            if keep {
                states.push(Value::Record(new.clone()));
            }
            state = new;
            if stop {
                converged = true;
                break;
            }
        }
        if converged {
            messages.push(Diagnostic::plain_note(format!(
                "{} until done",
                passes_text(passes)
            )));
        } else if done.is_some() {
            messages.push(
                Diagnostic::warning(
                    "W0805",
                    format!("iterate stopped at max: {} without done becoming true", passes_text(max)),
                )
                .help("the state returned is the last one. Raise `max:` or loosen `done:`, and `keep: true` shows the path"),
            );
        }
        Ok(if keep {
            Value::List(states)
        } else {
            Value::Record(state)
        })
    }

    /// Z0218: a column given where a project function declares one value.
    fn column_for_one_value(
        &self,
        f: &zeff_ir::Function,
        param: &zeff_ir::Param,
        column: &zeff_columns::Column,
        span: Span,
    ) -> Fail {
        fail(
            Diagnostic::error(
                "Z0218",
                format!(
                    "`{}` of `{}` takes one value, {}, but this is a {} column",
                    param.name,
                    f.name,
                    param.ty.with_article(),
                    column.ty().name()
                ),
            )
            .in_file(self.script)
            .primary(span, "a column")
            .help(format!(
                "declare `{}: Column<{}>`, or write the expression inside `add`. A project function is not applied row by row",
                param.name, param.ty
            )),
        )
    }

    /// The second half of a call: the parameters bound in order, each default evaluated after
    /// the parameters before it, then the body.
    #[allow(clippy::too_many_arguments)]
    fn run_user(
        &mut self,
        f: &zeff_ir::Function,
        callee_span: Span,
        args: &[Option<Expr>],
        mut values: Vec<Option<Value>>,
        allow_columns: bool,
        printed: &mut String,
        messages: &mut Vec<Diagnostic>,
    ) -> Result<Value, Fail> {
        // Whether this call is `map` or `filter` handing an item to a test by `is`.
        let admit_failed = std::mem::take(&mut self.admit_failed);
        for (i, param) in f.params.iter().enumerate() {
            let value = match values[i].take() {
                Some(v) => v,
                None => match &param.default {
                    Some(default) => self.eval(default, printed, messages)?,
                    None => Value::Na,
                },
            };
            if !allow_columns
                && let Value::Column(column) = &value
                && scalar_parameter(&param.ty)
            {
                let span = args[i].as_ref().map_or(callee_span, |e| e.span);
                return Err(self.column_for_one_value(f, param, column, span));
            }
            if let Value::Failed(failure) = &value
                && !admit_failed
            {
                let span = args[i].as_ref().map_or(callee_span, |e| e.span);
                return Err(self.failed_used(failure, span, "as an argument"));
            }
            // A variable the caller of the enclosing function left out, handed on to a
            // parameter that must have one.
            if matches!(value, Value::Na)
                && !param.optional
                && param.default.is_none()
                && matches!(param.ty, Ty::Var | Ty::Vars)
                && let Some(arg) = args[i].as_ref()
                && let Some(left_out) = self.left_out_variable(arg)
            {
                return Err(self.no_variable_given(
                    &format!("`{}` needs a variable for `{}`", f.name, param.name),
                    left_out,
                    arg.span,
                ));
            }
            // A project function's parameter holds what its type says (section 3.7,
            // "Conversions"; open decision #347). A built-in written in Zeff takes its
            // arguments as evaluated, by the form chosen for their types.
            let value = if allow_columns {
                value
            } else {
                as_declared(value, &param.ty)
            };
            self.bind(param.binding, value);
        }
        // A pragma above the `fn` covers the whole body.
        let raised_from = messages.len();
        let result = self.eval_block(&f.body, printed, messages);
        self.silence(f.span.start, raised_from, messages);
        // A project function prints as a built-in does (open decision #284): the notes the
        // engine raised on the steps of its body are kept in the record of the run and are not
        // printed. What the body says itself with `note` is printed, and so is every warning.
        // A function written where it is used, `fn(x) ...`, is a part of the line it stands
        // on; a built-in written in Zeff places its notes at the call.
        if !allow_columns && !f.name.starts_with("fn(") {
            for message in &mut messages[raised_from..] {
                if message.severity == Severity::Note
                    && !message.written
                    && message.inside.is_none()
                    && zeff_core::runtime::withdrawn(message).is_none()
                {
                    message.inside = Some(f.name.clone());
                }
            }
        }
        let result = result?;
        let result = match self.jump.take() {
            Some(Jump::Return(value)) => value,
            Some(_) => return Err(fail(
                Diagnostic::error("Z9001", "internal error: this is a bug in Zeff, not in your script (a jump left a function)")
                    .in_file(self.script)
                    .primary(callee_span, "the call that failed"),
            )),
            None => result,
        };
        // And what it gives is what its declared result says.
        Ok(if allow_columns {
            result
        } else {
            as_declared(result, &f.returns)
        })
    }

    /// A built-in written in Zeff (Engine and Project Specification, section 9.1): its lowered
    /// body run under its own program, file and lines, with the parameters bound to the arguments
    /// as evaluated (a column whole, since the body's operators lift; section 3.7, "Columns and
    /// scalars") and nothing else in scope. Every message it raises is placed at the call in the
    /// script, since the body is the engine's, not the user's.
    fn run_zeff(
        &mut self,
        builtin: &'a ZeffBuiltin,
        call: &Call,
        values: Vec<Option<Value>>,
        printed: &mut String,
        messages: &mut Vec<Diagnostic>,
    ) -> Result<Value, Fail> {
        // The form whose columns are the arguments' and whose chosen types are theirs, exactly
        // first, then accepting them. None fits when a column's values and another argument
        // are of types that do not join, which the checker cannot see when the column's type
        // is not known before the run: that is Z0214 at the call, as the Rust form gave it.
        self.declared_columns_fit(builtin, call, &values)?;
        let form = builtin
            .forms
            .iter()
            .find(|f| columns_match(f, &values) && types_match(f, &values, true))
            .or_else(|| {
                builtin
                    .forms
                    .iter()
                    .find(|f| columns_match(f, &values) && types_match(f, &values, false))
            });
        let Some(form) = form else {
            return Err(self.no_form_fits(builtin, call, &values));
        };
        let f = &form.program.functions[form.function];
        // The enclosing frame (open decision #69): the frame of the frame method the call
        // stands in, the group's rows under `by:`, bound to the first parameter before the
        // arguments; Z0401 outside one, as `n()` gives it.
        let (values, args): (Vec<Option<Value>>, Cow<'_, [Option<Expr>]>) = if builtin.enclosing {
            let Some(frame) = self.receivers.last().map(|r| r.current().clone()) else {
                return Err(fail(
                    Diagnostic::error(
                        "Z0401",
                        format!(
                            "`{}` reads the frame around it and stands inside a frame method such as `add` or `aggregate`",
                            builtin.name
                        ),
                    )
                    .in_file(self.script)
                    .primary(call.callee_span, "no frame here")
                    .help(format!(
                        "write it inside a definition, as in `wages.add(y = {}(...))`",
                        builtin.name
                    )),
                ));
            };
            let values = std::iter::once(Some(Value::Frame(frame)))
                .chain(values)
                .collect();
            let args = std::iter::once(None)
                .chain(call.args.iter().cloned())
                .collect::<Vec<_>>();
            (values, Cow::Owned(args))
        } else {
            (values, Cow::Borrowed(call.args.as_slice()))
        };
        // A list of variables given to the body (open decision #90): resolved against the
        // frame the function works on, its first argument or the enclosing frame, before the
        // parameter is bound, so that the body sees plain names: a range expanded by position,
        // each name once, a name the frame lacks refused (Z0101) and a range that runs backwards
        // (Z0401), in the words of the verbs written in Rust.
        let mut values = values;
        if let Some(Some(Value::Frame(frame))) = values.first().cloned() {
            for (i, param) in f.params.iter().enumerate().skip(1) {
                if param.ty != zeff_ir::Ty::Vars {
                    continue;
                }
                let Some(Some(Value::Vars(names))) = values.get(i) else {
                    continue;
                };
                let span = args
                    .get(i)
                    .and_then(|a| a.as_ref())
                    .map_or(call.callee_span, |e| e.span);
                let positions = zeff_data::verbs::resolve_names(self.script, span, &frame, names)?;
                let resolved: Vec<String> = positions
                    .iter()
                    .map(|&p| frame.table.names()[p].clone())
                    .collect();
                values[i] = Some(Value::Vars(resolved));
            }
        }
        let saved_program = std::mem::replace(&mut self.program, &form.program);
        let saved_env = std::mem::take(&mut self.env);
        let saved_receivers = std::mem::take(&mut self.receivers);
        let (saved_script, saved_source) = (self.script, self.source);
        self.script = builtin.source.name();
        self.source = &builtin.source;
        let before = messages.len();
        let result = self.run_user(f, call.callee_span, &args, values, true, printed, messages);
        self.program = saved_program;
        self.env = saved_env;
        self.receivers = saved_receivers;
        self.script = saved_script;
        self.source = saved_source;
        let inside = |d: &Diagnostic| d.file.as_deref() == Some(builtin.source.name());
        for message in messages[before..].iter_mut() {
            if inside(message) {
                let moved = std::mem::replace(message, Diagnostic::error("", ""));
                *message = place_at_call(moved, self.script, call.callee_span);
            }
        }
        // A warning of the body about rows with `NA` in a column the body made of a parameter
        // names the argument as the script wrote it, `wage` and not the body's `value`
        // (release 0.8.0, step 8o); and a warning or note the body raises twice word for word,
        // once for each of two reductions of the one column, is said once.
        let params = &builtin.forms[0].program.functions[builtin.forms[0].function].params;
        let stands_for: Vec<(&str, &str)> = BODY_COLUMNS
            .iter()
            .filter(|(package, function, _, _)| {
                *package == builtin.package && *function == builtin.name
            })
            .filter_map(|(_, _, column, param)| {
                let i = params
                    .iter()
                    .position(|p| p.name == *param)?
                    .checked_sub(usize::from(builtin.enclosing))?;
                let span = call.args.get(i)?.as_ref()?.span;
                Some((
                    *column,
                    self.source.text().get(span.start..span.end)?.trim(),
                ))
            })
            .collect();
        for message in messages[before..].iter_mut() {
            if let Some((variable, _, _)) = na_warning_parts(message)
                && let Some((_, written)) = stands_for.iter().find(|(c, _)| *c == variable)
            {
                message.message = message.message.replacen(
                    &format!(" in {variable}"),
                    &format!(" in {written}"),
                    1,
                );
            }
        }
        let mut said: Vec<(String, String)> = Vec::new();
        let mut at = before;
        while at < messages.len() {
            let key = (messages[at].code.clone(), messages[at].message.clone());
            if said.contains(&key) {
                messages.remove(at);
            } else {
                said.push(key);
                at += 1;
            }
        }
        result.map_err(|mut e| {
            // A pass of a loop in the body is not a line of the project: the chain of an
            // error keeps the passes of the project's own loops alone.
            e.chain.retain(|link| {
                !matches!(link, zeff_diagnostics::Link::Pass { file, .. } if file == builtin.source.name())
            });
            if inside(&e) && !e.code.starts_with("Z9") {
                // An error the body raised with `argument:` is marked on that argument of the
                // call, as a body written in Rust marks it; a missing argument, and any other
                // error, on the call (open decision #89).
                let params = &builtin.forms[0].program.functions[builtin.forms[0].function].params;
                let at = e
                    .labels
                    .first()
                    .and_then(|l| l.text.strip_prefix(zeff_core::program::ARGUMENT_LABEL))
                    .and_then(|name| params.iter().position(|p| p.name == name))
                    .and_then(|i| i.checked_sub(usize::from(builtin.enclosing)))
                    .and_then(|i| call.args.get(i))
                    .and_then(|a| a.as_ref())
                    .map(|a| a.span);
                // The arguments as the script wrote them, by which a refusal of one of them
                // is known to be about the call and not about a step of the body.
                let written: Vec<&str> = call
                    .args
                    .iter()
                    .flatten()
                    .filter_map(|a| self.source.text().get(a.span.start..a.span.end))
                    .collect();
                let named = named_after(*e, &builtin.name, &written);
                Box::new(match at {
                    Some(span) => {
                        let mut d = named;
                        d.labels.clear();
                        d.in_file(self.script).primary(span, "this argument")
                    }
                    None => place_at_call(named, self.script, call.callee_span),
                })
            } else {
                e
            }
        })
    }

    /// A parameter declared as a column, `x: Column<Float>`, given a column of another type at
    /// the run (a frame literal's column is not typed before it): Z0401 in the checker's words,
    /// where the checker would have said it had it known the column (section 3.7).
    fn declared_columns_fit(
        &self,
        builtin: &ZeffBuiltin,
        call: &Call,
        values: &[Option<Value>],
    ) -> Result<(), Fail> {
        let params = &builtin.forms[0].program.functions[builtin.forms[0].function].params;
        for (i, (param, value)) in params.iter().zip(values).enumerate() {
            let (Ty::Column(inner), Some(Value::Column(column))) = (&param.ty, value) else {
                continue;
            };
            let given = Ty::parse(column.ty().name()).unwrap_or(Ty::Unknown);
            if given == Ty::Unknown || inner.accepts(&given) {
                continue;
            }
            let span = call
                .args
                .get(i - usize::from(builtin.enclosing))
                .and_then(|a| a.as_ref())
                .map_or(call.callee_span, |e| e.span);
            return Err(fail(
                Diagnostic::error(
                    "Z0401",
                    format!(
                        "`{}` of `{}` must be a {}, but this is a Column<{}>",
                        param.name,
                        builtin.name,
                        param.ty,
                        column.ty().name()
                    ),
                )
                .in_file(self.script)
                .primary(span, format!("a Column<{}>", column.ty().name()))
                .help(format!("usage: `{}`", builtin.usage)),
            ));
        }
        Ok(())
    }

    /// No form of a built-in written in Zeff fits the arguments: two of them are of types that
    /// do not join (section 3.7, "Joining types"), Z0214 as the checker words it; anything else
    /// is a bug, since the checker admits a call only under a form it checked.
    fn no_form_fits(&self, builtin: &ZeffBuiltin, call: &Call, values: &[Option<Value>]) -> Fail {
        let mut so_far: Option<Ty> = None;
        for value in values.iter().flatten() {
            let given = match value {
                Value::Na => continue,
                Value::Column(c) => Ty::parse(c.ty().name()),
                other => Ty::parse(&zeff_core::types::type_name(other)),
            };
            let Some(given) = given else { continue };
            match &so_far {
                None => so_far = Some(given),
                Some(seen) => match Ty::join(seen, &given) {
                    Some(joined) => so_far = Some(joined),
                    None => {
                        return fail(
                            Diagnostic::error(
                                "Z0214",
                                format!(
                                    "`{}` needs values of one type, but these are {} and {}",
                                    builtin.name,
                                    seen.with_article(),
                                    given.with_article()
                                ),
                            )
                            .in_file(self.script)
                            .primary(call.callee_span, "values of two types")
                            .help("Int and Float join as Float, and NA fits any type. Convert with `to` where a mixture is meant"),
                        );
                    }
                },
            }
        }
        fail(
            Diagnostic::error(
                "Z9001",
                format!(
                    "internal error: this is a bug in Zeff, not in your script (no form of `{}` fits the arguments given)",
                    builtin.name
                ),
            )
            .in_file(self.script)
            .primary(call.callee_span, "the call that failed"),
        )
    }

    /// A built-in's body run with evaluated arguments, in parameter order, for a call through a
    /// function value; the context is the one a written call gets, without lifting.
    #[allow(clippy::too_many_arguments)]
    fn invoke_builtin(
        &mut self,
        package: &str,
        name: &str,
        mut values: Vec<Option<Value>>,
        mut rest: Vec<Value>,
        callee_span: Span,
        arg_spans: Vec<Option<Span>>,
        printed: &mut String,
        messages: &mut Vec<Diagnostic>,
    ) -> Result<Value, Fail> {
        // As at a call written out: a range is given as the list of its items.
        if !keeps_a_range(package, name) {
            values.iter_mut().flatten().for_each(list_a_range);
            rest.iter_mut().for_each(list_a_range);
        }
        // A function value names a built-in by its package and its name; where a package has
        // two of the name, methods of types apart, it is the one whose type is written first
        // in the order of the letters, so that the choice is the same on every run.
        let found = self
            .bodies
            .iter()
            .filter(|((p, n, _), _)| p == package && n == name)
            .min_by(|a, b| a.0.2.cmp(&b.0.2))
            .map(|(_, body)| body);
        let Some(body) = found else {
            return Err(fail(
                Diagnostic::error("Z9001", format!("internal error: this is a bug in Zeff, not in your script (`{package}::{name}` has no body)"))
                    .in_file(self.script)
                    .primary(callee_span, "the call that failed"),
            ));
        };
        let enclosing = self.receivers.last().map(|r| r.current().clone());
        let rest_spans = vec![callee_span; rest.len()];
        let before = messages.len();
        if self.hash_results && (package, name) == ("core", "print") {
            self.given_to_print.extend(
                values
                    .first()
                    .cloned()
                    .flatten()
                    .into_iter()
                    .chain(rest.iter().cloned()),
            );
        }
        let program = self.program;
        let own_help = |name: &str| crate::help::own_page(&program.functions, name);
        let mut ctx = CallContext {
            files: self.files,
            script: self.script,
            text: self.source.text(),
            columns_used: Vec::new(),
            frame: enclosing,
            group_rows: self.receivers.last().and_then(Receiver::group_rows),
            callee_span,
            arg_spans,
            rest_spans,
            definition_spans: Vec::new(),
            output: printed,
            messages,
            random: &mut self.random,
            statement: self.statement,
            width: self.width,
            shown: if self.prints.is_some() {
                Some(&mut self.shown)
            } else {
                None
            },
            own_help: Some(&own_help),
        };
        let result = body(
            &mut ctx,
            Args {
                values,
                rest,
                definitions: Vec::new(),
            },
        );
        self.refuse_unknown_codes(messages, before, callee_span)?;
        result
    }

    /// Z0220 (section 5.6): a failed value used anywhere but in a list, reporting the failure
    /// it holds.
    fn failed_used(&self, failure: &Failure, span: Span, how: &str) -> Fail {
        fail(
            Diagnostic::error(
                "Z0220",
                format!(
                    "a failed value cannot be used {how}. It failed with {} at {}. {}",
                    failure.code,
                    failure.place(),
                    capitalised(&failure.message)
                ),
            )
            .in_file(self.script)
            .primary(span, "a failed value")
            .help("test it first with `x.is(Failed)`, or keep it in a list for `report` and `len` to skip with a count (section 5.4)"),
        )
    }

    fn eval(
        &mut self,
        expr: &Expr,
        printed: &mut String,
        messages: &mut Vec<Diagnostic>,
    ) -> Result<Value, Fail> {
        Ok(match &expr.kind {
            ExprKind::Int(i) => Value::Int(*i),
            ExprKind::Float(x) => Value::Float(*x),
            ExprKind::Str(s) => Value::Str(s.clone()),
            ExprKind::Bool(b) => Value::Bool(*b),
            ExprKind::Na => Value::Na,
            ExprKind::TypeName { name, format } => Value::Type(TypeValue {
                name: name.clone(),
                format: format.clone(),
            }),
            ExprKind::Binding(id) => {
                // A loop variable read inside a frame method, as a variable argument or a
                // value, clashes with a column of its name (section 3.7, "Name lookup", rule 2);
                // a name bound in the body of a function never does (open decision #140).
                if self.program.bindings[*id].kind != BindingKind::Let
                    && !self.program.bindings[*id].in_function
                    && let Some(receiver) = self.receivers.last()
                    && receiver
                        .current()
                        .table
                        .column(&self.program.bindings[*id].name)
                        .is_some()
                {
                    let name = &self.program.bindings[*id].name;
                    let frame_name = receiver.current().shown_name();
                    return Err(fail(
                        Diagnostic::error(
                            "Z0106",
                            format!("`{name}` is both a loop variable or parameter and a variable of {frame_name}"),
                        )
                        .in_file(self.script)
                        .primary(expr.span, "which one is meant?")
                        .help("rename the loop variable, or the column with `rename`. Inside a frame method a loop variable wins over a column, so a clash is never resolved silently"),
                    ));
                }
                match self.env.get(id) {
                    Some(value) => value.clone(),
                    None => {
                        return Err(self.internal(expr, "a binding was read before it was made"));
                    }
                }
            }
            ExprKind::Var(name) => {
                self.reads(name);
                Value::Var(name.clone())
            }
            ExprKind::Vars(names) => {
                for name in names {
                    self.reads(name);
                }
                Value::Vars(names.clone())
            }
            // A causal graph (section 7.3): the checker has lowered the block and found it a
            // graph of causes; the value holds it as written.
            ExprKind::Dag(graph) => {
                use zeff_core::dag::{Dag, Edge, Link};
                use zeff_ir::ir::DagEdgeKind;
                Value::Dag(std::rc::Rc::new(Dag::new(
                    graph.nodes.clone(),
                    graph
                        .edges
                        .iter()
                        .map(|edge| Edge {
                            from: edge.from,
                            to: edge.to,
                            link: match edge.kind {
                                DagEdgeKind::Directed => Link::Directed,
                                DagEdgeKind::Bidirected => Link::Bidirected,
                                DagEdgeKind::Undirected => Link::Undirected,
                            },
                        })
                        .collect(),
                    graph.latent.clone(),
                    graph.selected.clone(),
                )))
            }
            ExprKind::Formula(formula) => {
                let outcome = match &formula.outcome {
                    Some(term) => Some(self.term_value(term, expr, messages)?),
                    None => None,
                };
                let mut value = FormulaValue {
                    outcome,
                    terms: Vec::new(),
                    intercept: true,
                };
                self.apply_steps(&mut value, &formula.steps, expr, messages)?;
                Value::Formula(value)
            }
            ExprKind::FormulaSteps { formula, steps } => {
                let Value::Formula(mut value) = self.eval(formula, printed, messages)? else {
                    return Err(self.internal(expr, "`+` or `-` on a value that is not a formula"));
                };
                self.apply_steps(&mut value, steps, expr, messages)?;
                Value::Formula(value)
            }
            ExprKind::Terms(terms) => {
                let mut all = Vec::with_capacity(terms.len());
                for term in terms {
                    all.extend(self.term_values(term, expr, messages)?);
                }
                Value::Terms(all)
            }
            ExprKind::Instruments(instruments) => {
                let mut side = |terms: &[Term]| -> Result<Vec<TermValue>, Fail> {
                    let mut all = Vec::with_capacity(terms.len());
                    for term in terms {
                        all.extend(self.term_values(term, expr, messages)?);
                    }
                    Ok(all)
                };
                Value::Instruments {
                    endogenous: side(&instruments.endogenous)?,
                    excluded: side(&instruments.excluded)?,
                    included: side(&instruments.included)?,
                }
            }
            ExprKind::FrameName {
                name,
                binding,
                constant,
            } => match self.frame_lookup(expr, name, *binding, constant.as_deref(), messages)? {
                Named::Column(column) => Value::Column(column),
                Named::Binding(id, frame) => self.bound_in_frame(id, &frame, expr)?,
                Named::Constant(constant) => self.eval(constant, printed, messages)?,
            },
            // A name that may be a variable of the frame or a bound value (open decision
            // #127): the variable where the frame the call draws has one, said with a warning
            // since a binding has the name too; else the value of the binding.
            ExprKind::VarOrBound { name, binding } => {
                let column = self
                    .receivers
                    .last()
                    .filter(|receiver| receiver.current().table.column(name).is_some())
                    .map(|receiver| receiver.current().shown_name());
                match column {
                    Some(frame_name) => {
                        let a_set =
                            matches!(self.env.get(binding), Some(Value::Var(_) | Value::Vars(_)));
                        messages.push(
                            Diagnostic::warning(
                                "W0102",
                                format!("`{name}` is both a variable of {frame_name} and a binding. The variable was used"),
                            )
                            .help(if a_set {
                                SET_COMES_SECOND
                            } else {
                                "rename the binding, or the variable with `rename`. Where an option takes a variable or a value, a bare name is the frame's variable first"
                            }),
                        );
                        Value::Var(name.clone())
                    }
                    // The value goes to an option of a built-in function, a list for a range.
                    None => match self.env.get(binding) {
                        Some(value) => value.clone().listed(),
                        None => {
                            return Err(
                                self.internal(expr, "a binding was read before it was made")
                            );
                        }
                    },
                }
            }
            ExprKind::Word(word) => Value::Word(word.clone()),
            ExprKind::Term(inner) => match self.eval(inner, printed, messages)? {
                Value::Str(name) => Value::Term(name),
                // A parameter of a function that holds a variable is the term of that name
                // (open decision #147).
                Value::Var(name) => Value::Term(name),
                Value::Na => Value::Na,
                _ => return Err(self.internal(expr, "a term name that is not text")),
            },
            // An expression over the terms is handed to the function as written, its bare names
            // as term references, for `test` to read as a restriction and `derive` to
            // differentiate.
            ExprKind::TermExpr(inner) => Value::TermExpr {
                expr: crate::formulas::column_expr(inner)
                    .map_err(|what| self.internal(expr, &what))?,
                text: self.source.text()[inner.span.start..inner.span.end]
                    .trim()
                    .to_string(),
            },
            // An expression over the frame is handed to the function to evaluate itself (section
            // 7.6: `y: log(wage)`), its names resolved here against the frame where the call
            // stands, as a column argument's are (section 3.7, "Name lookup").
            ExprKind::FrameExpr { expr: inner, text } => {
                let mut renamed = Vec::new();
                let kept = self.kept_expr(inner, &mut renamed, messages)?;
                Value::Expr {
                    expr: kept,
                    text: rename_words(text, &renamed),
                }
            }
            // A list of Ints and Floats is a list of Floats (section 3.7, "Conversions": the
            // change is implicit at a list join; open decision #440): by the type the checker
            // joined, and by the values where it had none for an item.
            ExprKind::List(items) => {
                let mut values = Vec::with_capacity(items.len());
                for item in items {
                    values.push(self.eval(item, printed, messages)?.listed());
                }
                joined_as(Value::List(values), &expr.ty)
            }
            // A record literal: a spread copies a record's fields in their place, and a field
            // written out overrides one a spread supplies wherever it stands (the checker has
            // refused a field written twice or supplied by two spreads).
            ExprKind::Record(fields) => {
                let mut values: Vec<(String, Value)> = Vec::with_capacity(fields.len());
                let mut written: Vec<String> = Vec::new();
                for field in fields {
                    match field {
                        RecordField::Named(name, value) => {
                            let v = self.eval(value, printed, messages)?.listed();
                            if let Value::Failed(failure) = &v {
                                return Err(self.failed_used(failure, value.span, "in a record"));
                            }
                            match values.iter_mut().find(|(n, _)| n == name) {
                                Some(slot) => slot.1 = v,
                                None => values.push((name.clone(), v)),
                            }
                            written.push(name.clone());
                        }
                        RecordField::Spread(spread) => {
                            let Value::Record(copied) = self.eval(spread, printed, messages)?
                            else {
                                return Err(self
                                    .internal(spread, "a spread of a value that is not a record"));
                            };
                            for (name, v) in copied {
                                if written.contains(&name) {
                                    continue;
                                }
                                match values.iter_mut().find(|(n, _)| *n == name) {
                                    Some(slot) => slot.1 = v,
                                    None => values.push((name, v)),
                                }
                            }
                        }
                    }
                }
                Value::Record(values)
            }
            ExprKind::FromSpread { .. } => {
                return Err(self.internal(expr, "a spread's field was evaluated as an expression"));
            }
            ExprKind::Mapping(entries) => {
                let mut values = Vec::with_capacity(entries.len());
                for (key, value) in entries {
                    let k = self.eval(key, printed, messages)?;
                    let v = self.eval(value, printed, messages)?;
                    if let Value::Failed(failure) = &v {
                        return Err(self.failed_used(failure, value.span, "in a mapping"));
                    }
                    if let Value::Failed(failure) = &k {
                        return Err(self.failed_used(failure, key.span, "as a mapping key"));
                    }
                    if values.iter().any(|(e, _)| operators::identical(e, &k)) {
                        return Err(fail(
                            Diagnostic::error(
                                "Z0222",
                                "a mapping's keys are unique, but this key appears twice",
                            )
                            .in_file(self.script)
                            .primary(key.span, format!("`{}` again", shown(&k)))
                            .help("keep one entry for the key"),
                        ));
                    }
                    values.push((k, v.listed()));
                }
                // The values of a mapping join as the items of a list do.
                let (keys, joined): (Vec<Value>, Vec<Value>) = values.into_iter().unzip();
                let joined = match &expr.ty {
                    Ty::Mapping(_, of) => {
                        match joined_as(Value::List(joined), &Ty::List(of.clone())) {
                            Value::List(joined) => joined,
                            _ => unreachable!("a list stays a list"),
                        }
                    }
                    _ => zeff_core::collections::joined(joined),
                };
                Value::Mapping(keys.into_iter().zip(joined).collect())
            }
            // Inside a frame method an expression over columns is compiled into a plan and run
            // as a fused pass (section 8.3, point 10 of the Engine and Project Specification);
            // outside one, where no column of a frame is in scope, the tree is walked.
            ExprKind::Unary { .. } | ExprKind::Binary { .. } if !self.receivers.is_empty() => {
                return self.eval_fused(expr, printed, messages);
            }
            ExprKind::Call(call) if !self.receivers.is_empty() && self.row_wise_candidate(call) => {
                return self.eval_fused(expr, printed, messages);
            }
            ExprKind::Unary { op, operand } => {
                let value = self.eval(operand, printed, messages)?;
                if let Value::Failed(failure) = &value {
                    return Err(self.failed_used(failure, operand.span, "in arithmetic"));
                }
                if let Value::Column(column) = &value {
                    let result = operators::column_unary(*op == UnaryOp::Neg, column)
                        .map_err(|trouble| self.column_trouble(trouble, expr))?;
                    return Ok(Value::Column(result));
                }
                match op {
                    UnaryOp::Not => operators::not(&value),
                    UnaryOp::Neg => operators::negate(&value),
                }
                .map_err(|trouble| self.trouble(trouble, expr))?
            }
            ExprKind::Binary { op, lhs, rhs } => {
                let op = operator(*op);
                let left = self.eval(lhs, printed, messages)?;
                if let Value::Failed(failure) = &left {
                    return Err(self.failed_used(failure, lhs.span, "in an expression"));
                }
                if !matches!(left, Value::Column(_))
                    && let Some(decided) = operators::decided_by_left(op, &left)
                {
                    return Ok(decided);
                }
                let right = self.eval(rhs, printed, messages)?;
                if let Value::Failed(failure) = &right {
                    return Err(self.failed_used(failure, rhs.span, "in an expression"));
                }
                if matches!(left, Value::Column(_)) || matches!(right, Value::Column(_)) {
                    let (result, notes) =
                        operators::column_binary(op, operand(&left), operand(&right))
                            .map_err(|trouble| self.column_trouble(trouble, expr))?;
                    operators::warnings_of(notes, messages);
                    return Ok(Value::Column(result));
                }
                // A word compares with text by its spelling (a parameter `effect: d | g`).
                let as_text = |v: Value| match v {
                    Value::Word(w) if op.is_comparison() => Value::Str(w),
                    other => other,
                };
                let (left, right) = (as_text(left), as_text(right));
                let (value, note) = operators::binary(op, &left, &right)
                    .map_err(|trouble| self.trouble(trouble, expr))?;
                if let Some(note) = note {
                    messages.push(operators::warning_of(note, &value));
                }
                value
            }
            // A range is held as its two ends (sections 3.2 and 4; open decision #346). Its
            // count must be an Int, since `len` gives it and a position in it is one.
            ExprKind::Range { start, end } => {
                let (from, to) = self.range_ends(expr, start, end, printed, messages)?;
                if to >= from
                    && to
                        .checked_sub(from)
                        .and_then(|d| d.checked_add(1))
                        .is_none()
                {
                    return Err(fail(
                        Diagnostic::error(
                            "Z0211",
                            format!("Int overflow: the range `{from}..{to}` has more items than fit in 64 bits"),
                        )
                        .in_file(self.script)
                        .primary(expr.span, "the range")
                        .help("the items of a range are counted by an Int. Write a range between nearer ends"),
                    ));
                }
                Value::Range(from, to)
            }
            // The list of a range's items, where a list is expected (section 3.7,
            // "Conversions"). The checker writes this node around a range and nothing else.
            ExprKind::Listed(inner) => self.eval(inner, printed, messages)?.listed(),
            ExprKind::Index { receiver, index } => {
                let target = self.eval(receiver, printed, messages)?;
                let key = self.eval(index, printed, messages)?;
                match target {
                    Value::Frame(frame) => {
                        let Value::Str(name) = &key else {
                            return Err(self
                                .internal(expr, "a frame indexed by something that is not text"));
                        };
                        match frame.table.column(name) {
                            Some(column) => Value::Column(column.clone()),
                            None => {
                                let columns: Vec<&str> =
                                    frame.table.names().iter().map(String::as_str).collect();
                                return Err(fail(zeff_diagnostics::messages::no_variable(
                                    self.script,
                                    index.span,
                                    &frame.shown_name(),
                                    name,
                                    &columns,
                                )));
                            }
                        }
                    }
                    Value::List(items) => {
                        let position = match key {
                            Value::Int(i) if i >= 1 && (i as usize) <= items.len() => i as usize,
                            other => return Err(self.outside(&other, items.len(), index.span)),
                        };
                        items[position - 1].clone()
                    }
                    // An item of a range, from its first end, as of the list of its items.
                    Value::Range(from, to) => {
                        let count = range_count(from, to);
                        match key {
                            Value::Int(i) if i >= 1 && i <= count => Value::Int(from + (i - 1)),
                            other => return Err(self.outside_of(&other, count, index.span)),
                        }
                    }
                    // The value of one row of a column, `NA` where it is missing.
                    Value::Column(column) => match key {
                        Value::Int(i) if i >= 1 && (i as usize) <= column.len() => {
                            if let Some(refusal) = zeff_core::lift::opaque_refusal(
                                self.script,
                                index.span,
                                "an index cannot take a value out of",
                                &column,
                            ) {
                                return Err(fail(refusal));
                            }
                            zeff_core::lift::cell_value(&column, i as usize - 1)
                        }
                        other => {
                            return Err(self.outside_column(&other, column.len(), index.span));
                        }
                    },
                    Value::Mapping(entries) => {
                        match entries.iter().find(|(k, _)| operators::identical(k, &key)) {
                            Some((_, v)) => v.clone(),
                            None => {
                                return Err(fail(
                                Diagnostic::error("Z0204", format!("no key `{}` in the mapping", shown(&key)))
                                    .in_file(self.script)
                                    .primary(index.span, "not a key")
                                    .help("`is_in(k, keys(m))` tests for a key first. The keys are those written in the mapping"),
                            ));
                            }
                        }
                    }
                    // A value the checker could not type (it came through a parameter typed
                    // `Result`, or from a method whose result depends on the receiver): the
                    // mistake is the script's, Z0221 as at check time, never an internal
                    // error (release 0.8.0, step 20g).
                    other => {
                        let found = zeff_core::types::type_name(&other);
                        let a = if found.starts_with(['A', 'E', 'I', 'O', 'U']) {
                            "an"
                        } else {
                            "a"
                        };
                        return Err(fail(
                            Diagnostic::error(
                                "Z0221",
                                format!("`[ ]` indexes a list or a mapping, not {a} {found}"),
                            )
                            .in_file(self.script)
                            .primary(expr.span, format!("{a} {found}"))
                            .help("`xs[2]` takes the second item of a list. `m[k]` looks a key up in a mapping. A result's numbers are read by its methods, such as `.estimates()`"),
                        ));
                    }
                }
            }
            ExprKind::Slice {
                receiver,
                start,
                end,
            } => {
                let target = self.eval(receiver, printed, messages)?;
                // A stretch of a range is the list of those of its items, taken from its
                // ends: the range itself is never listed.
                if let Value::Range(from, to) = target {
                    let count = range_count(from, to);
                    let a = self.eval(start, printed, messages)?;
                    let b = self.eval(end, printed, messages)?;
                    let (Value::Int(a), Value::Int(b)) = (&a, &b) else {
                        let which = if matches!(a, Value::Int(_)) { b } else { a };
                        return Err(self.outside_of(&which, count, expr.span));
                    };
                    if *a < 1 || *a > count {
                        return Err(self.outside_of(&Value::Int(*a), count, start.span));
                    }
                    if *b < 1 || *b > count {
                        return Err(self.outside_of(&Value::Int(*b), count, end.span));
                    }
                    return Ok(Value::Range(from + (*a - 1), from + (*b - 1)).listed());
                }
                let Value::List(items) = target else {
                    return Err(self.internal(expr, "slicing a value that is not a list"));
                };
                let a = self.eval(start, printed, messages)?;
                let b = self.eval(end, printed, messages)?;
                let (Value::Int(a), Value::Int(b)) = (&a, &b) else {
                    let which = if matches!(a, Value::Int(_)) { b } else { a };
                    return Err(self.outside(&which, items.len(), expr.span));
                };
                if *a < 1 || (*a as usize) > items.len() {
                    return Err(self.outside(&Value::Int(*a), items.len(), start.span));
                }
                if *b < 1 || (*b as usize) > items.len() {
                    return Err(self.outside(&Value::Int(*b), items.len(), end.span));
                }
                if b < a {
                    Value::List(Vec::new())
                } else {
                    Value::List(items[(*a as usize - 1)..(*b as usize)].to_vec())
                }
            }
            ExprKind::Field { receiver, name } => {
                let target = self.eval(receiver, printed, messages)?;
                match target {
                    Value::Record(fields) => {
                        let names: Vec<String> = fields.iter().map(|(n, _)| n.clone()).collect();
                        match fields.into_iter().find(|(n, _)| n == name) {
                            Some((_, v)) => v,
                            // A record whose fields the checker could not know (it came
                            // through a parameter typed `Record`), or one whose fields depend
                            // on what was computed (`r_squared()` has `within` only for a fit
                            // with fixed effects): the mistake is the script's, Z0209 as at
                            // check time, never an internal error (release 0.8.0, step 20g).
                            None => {
                                return Err(fail(
                                    Diagnostic::error(
                                        "Z0209",
                                        format!("the record has no field `{name}`"),
                                    )
                                    .in_file(self.script)
                                    .primary(
                                        expr.span,
                                        format!("its fields are {}", names.join(", ")),
                                    )
                                    .help("`keys(r)` lists the fields a record has. A field that depends on the fit, such as `within` of `r_squared()`, is there only when the fit has what it measures"),
                                ));
                            }
                        }
                    }
                    // The checker could not type the receiver (a column of an unchecked frame, before
                    // the schema pass of 0.6.0): the mistake is the script's, Z0213 as at check time.
                    other => {
                        let found = zeff_core::types::type_name(&other);
                        let a = if found.starts_with(['A', 'E', 'I', 'O', 'U']) {
                            "an"
                        } else {
                            "a"
                        };
                        // A result is read by its methods (open decision #94): the help names
                        // them, as the checker's does.
                        let help = match &other {
                            Value::TestResult(_) => format!(
                                "a test's result is read by its methods: `.statistic()`, `.df()`, `.p_values()`, `.estimates()`, `.ci()`, `.effect_size()`, `.n_obs()`, `.h0()`, `.h1()` and `.alternative()`. A method call has parentheses: `.{name}()`"
                            ),
                            Value::Fit(_) => format!(
                                "a fit is read by its methods, by term: `.coef(term)`, `.std_errors(term)`, `.p_values(term)` and `.ci(term)`, or `.estimates()` for them all. A method call has parentheses: `.{name}()`"
                            ),
                            // A variable of the frame, read with a dot: how a variable
                            // is read, as the checker says it (open decision #338).
                            Value::Frame(frame) if frame.table.column(name).is_some() => {
                                zeff_ir::check::variable_help(name)
                            }
                            _ => format!("a method call has parentheses: `.{name}()`"),
                        };
                        return Err(fail(
                            Diagnostic::error(
                                "Z0213",
                                format!("`.{name}` reads a record field, but this is {a} {found}"),
                            )
                            .in_file(self.script)
                            .primary(expr.span, format!("{a} {found}"))
                            .help(help),
                        ));
                    }
                }
            }
            ExprKind::Call(call) => self.call(call, printed, messages)?,
            ExprKind::Block(block) => self.eval_block(block, printed, messages)?,
            ExprKind::If {
                condition,
                then,
                otherwise,
            } => match self.eval(condition, printed, messages)? {
                Value::Bool(true) => {
                    let value = self.eval_block(then, printed, messages)?;
                    // Without `else` an `if` is a statement and gives nothing (section 3.7).
                    // With one it gives the join of its two blocks, so an Int where the
                    // other block gives a Float is a Float (open decision #440).
                    if otherwise.is_some() {
                        as_declared(value, &expr.ty)
                    } else {
                        Value::Nothing
                    }
                }
                Value::Bool(false) => match otherwise {
                    Some(block) => {
                        let value = self.eval_block(block, printed, messages)?;
                        as_declared(value, &expr.ty)
                    }
                    None => Value::Nothing,
                },
                other => return Err(self.not_one_bool("`if`", &other, condition)),
            },
            // The arms of a `case` join as the blocks of an `if` do.
            ExprKind::Case(arms) => {
                let value = self.eval_case(arms, printed, messages)?;
                as_declared(value, &expr.ty)
            }
            // `attempt(expr)` (section 5.4): a script error becomes a `Failed` value holding the
            // error's code, message and line; an internal error (Z9xxx) stays an error, since it
            // is a bug and not the script's failure. Warnings raised before the failure stay.
            ExprKind::CallFn {
                function,
                callee_span,
                args,
                spreads,
                order,
            } => self.call_user(
                *function,
                *callee_span,
                args,
                spreads,
                order,
                printed,
                messages,
            )?,
            ExprKind::FunctionValue(f) => Value::Function(FunctionValue {
                package: f.package.clone(),
                name: f.name.clone(),
                script: f.script,
                arity: f.arity,
                rest: f.rest,
                signature: f.signature.clone(),
                // A literal takes the bindings in sight with it, as they are now.
                captured: f
                    .captures
                    .iter()
                    .filter_map(|id| self.env.get(id).map(|v| (*id, v.clone())))
                    .collect(),
            }),
            // A call through a function value (section 3.7, "Functions as values"): a function
            // of the script runs as a call of it; a built-in runs its body with the arguments in
            // parameter order.
            ExprKind::CallValue { callee, args } => {
                let Value::Function(function) = self.eval(callee, printed, messages)? else {
                    return Err(
                        self.internal(callee, "a call through a value that is not a function")
                    );
                };
                match function.script {
                    Some(index) => {
                        let count = self.program.functions[index].params.len();
                        let mut slots: Vec<Option<Expr>> = args.iter().cloned().map(Some).collect();
                        slots.resize(count, None);
                        let order: Vec<Slot> =
                            (0..args.len().min(count)).map(Slot::Param).collect();
                        self.restore_captured(&function);
                        self.call_user(index, callee.span, &slots, &[], &order, printed, messages)?
                    }
                    None => {
                        let package = function.package.clone().unwrap_or_default();
                        let mut values: Vec<Option<Value>> = Vec::with_capacity(function.arity);
                        let mut rest: Vec<Value> = Vec::new();
                        let mut spans: Vec<Option<Span>> = Vec::new();
                        for (i, arg) in args.iter().enumerate() {
                            let v = self.eval(arg, printed, messages)?;
                            if i < function.arity {
                                values.push(Some(v));
                                spans.push(Some(arg.span));
                            } else {
                                rest.push(v);
                            }
                        }
                        values.resize(function.arity, None);
                        spans.resize(function.arity, None);
                        self.invoke_builtin(
                            &package,
                            &function.name,
                            values,
                            rest,
                            callee.span,
                            spans,
                            printed,
                            messages,
                        )?
                    }
                }
            }
            // `timer(expr)` (catalogue row 64): the run's clock read before and after the
            // expression, and the time between noted. The clock is the run's, given through the
            // file system as `today()` and `now()` have it, so a test with a fixed clock notes
            // nought. An expression that fails ends the statement as it would have, and nothing
            // is noted.
            ExprKind::Timer(inner) => {
                let Some(started) = self.files.now() else {
                    return Err(
                        self.internal(expr, "`timer` was called in a run that has no clock")
                    );
                };
                let value = self.eval(inner, printed, messages)?;
                let ended = self.files.now().unwrap_or(started);
                messages.push(Diagnostic::plain_note(format!(
                    "elapsed time {}",
                    zeff_core::display::elapsed_text(ended - started)
                )));
                value
            }
            ExprKind::Attempt(inner) => match self.eval(inner, printed, messages) {
                Ok(value) => value,
                Err(error) if error.code.starts_with("Z9") => return Err(error),
                Err(error) => {
                    self.caught = true;
                    // The line is read in the file the error names: the script's, or a module's
                    // when the failure happened inside a module function.
                    let module = error
                        .file
                        .as_deref()
                        .filter(|file| *file != self.script)
                        .and_then(|file| self.sources.and_then(|s| s.get(file)));
                    let source = module.unwrap_or(self.source);
                    let line = error
                        .labels
                        .iter()
                        .find(|l| l.primary)
                        .or(error.labels.first())
                        .map_or_else(
                            || self.source.line_of(inner.span.start),
                            |l| source.line_of(l.span.start),
                        );
                    Value::Failed(Failure {
                        code: error.code.clone(),
                        message: error.message.clone(),
                        line,
                        file: module.map(|s| s.name().to_string()),
                    })
                }
            },
            ExprKind::ListFor {
                binding,
                iter,
                body,
            } => {
                let mut items = Vec::new();
                self.run_for(*binding, iter, body, Some(&mut items), printed, messages)?;
                // The items of a comprehension join as those of a list written out.
                joined_as(Value::List(items), &expr.ty)
            }
            ExprKind::Error => {
                return Err(self.internal(expr, "an expression that failed to check was run"));
            }
        })
    }

    /// What a bare name inside a frame method's argument names (section 3.7, "Name lookup"): a
    /// name bound in the body of a function first, whatever the frame holds; in a script, a
    /// loop variable or a parameter first, a clash with a column being an error; then the
    /// receiver's column, with a warning when a binding has the name too; then a binding; then,
    /// for a name that is none of these, the constant of `core` of that name (`PI`, `E`).
    fn frame_lookup<'e>(
        &mut self,
        expr: &Expr,
        name: &str,
        binding: Option<zeff_ir::BindingId>,
        constant: Option<&'e Expr>,
        messages: &mut Vec<Diagnostic>,
    ) -> Result<Named<'e>, Fail> {
        let Some(receiver) = self.receivers.last_mut() else {
            return Err(self.internal(expr, "a frame name was read outside a frame method"));
        };
        let frame = receiver.current().clone();
        // A name bound in the body of a function is that binding whatever the frame's variables
        // are called, so that the function means the same on every frame (open decision #140).
        if let Some(id) = binding
            && self.program.bindings[id].in_function
        {
            return Ok(Named::Binding(id, frame));
        }
        // A loop variable (or a parameter) in scope wins over a column, and a clash is an error
        // (section 3.7, "Name lookup", rule 2): `for y in vars(...)` must never regress a column
        // named `y`.
        if let Some(id) = binding
            && self.program.bindings[id].kind != BindingKind::Let
        {
            if frame.table.column(name).is_some() {
                let frame_name = frame.shown_name();
                return Err(fail(
                    Diagnostic::error(
                        "Z0106",
                        format!("`{name}` is both a loop variable or parameter and a variable of {frame_name}"),
                    )
                    .in_file(self.script)
                    .primary(expr.span, "which one is meant?")
                    .help("rename the loop variable, or the column with `rename`. Inside a frame method a loop variable wins over a column, so a clash is never resolved silently"),
                ));
            }
            return Ok(Named::Binding(id, frame));
        }
        if let Some(column) = frame.table.column(name) {
            if !receiver.used.iter().any(|u| u == name) {
                receiver.used.push(name.to_string());
            }
            if receiver.in_definition && !receiver.read_now.iter().any(|u| u == name) {
                receiver.read_now.push(name.to_string());
            }
            let column = column.clone();
            if let Some(id) = binding {
                let frame_name = frame.shown_name();
                let bound = self.program.bindings[id].name.clone();
                messages.push(
                    Diagnostic::warning(
                        "W0102",
                        format!("`{bound}` is both a variable of {frame_name} and a binding. The variable was used"),
                    )
                    .help(format!("rename the binding, or write `{frame_name}[\"{bound}\"]` and the binding apart. Inside a frame method a bare name is the frame's variable first")),
                );
            }
            return Ok(Named::Column(column));
        }
        match (binding, constant) {
            (Some(id), _) => Ok(Named::Binding(id, frame)),
            (None, Some(constant)) => Ok(Named::Constant(constant)),
            (None, None) => {
                let frame_name = frame.shown_name();
                let columns: Vec<&str> = frame.table.names().iter().map(String::as_str).collect();
                Err(fail(zeff_diagnostics::messages::no_variable(
                    self.script,
                    expr.span,
                    &frame_name,
                    name,
                    &columns,
                )))
            }
        }
    }

    /// An expression over the frame as a function keeps it to evaluate itself (section 7.6): a
    /// name is the frame's variable or, by the lookup of section 3.7, the value a binding holds
    /// where the call stands, so the function needs nothing of the script. `renamed` collects
    /// the bindings that stand for a variable, for the expression's text to name the variable.
    fn kept_expr(
        &mut self,
        expr: &Expr,
        renamed: &mut Vec<(String, String)>,
        messages: &mut Vec<Diagnostic>,
    ) -> Result<ColumnExpr, Fail> {
        Ok(match &expr.kind {
            ExprKind::Int(i) => ColumnExpr::Int(*i),
            ExprKind::Float(x) => ColumnExpr::Float(*x),
            ExprKind::Str(s) => ColumnExpr::Str(s.clone()),
            ExprKind::Bool(b) => ColumnExpr::Bool(*b),
            ExprKind::Na => ColumnExpr::Na,
            ExprKind::Word(word) => ColumnExpr::Word(word.clone()),
            ExprKind::TypeName { name, .. } => ColumnExpr::Type(name.clone()),
            ExprKind::FrameName {
                name,
                binding,
                constant,
            } => match self.frame_lookup(expr, name, *binding, constant.as_deref(), messages)? {
                Named::Column(_) => ColumnExpr::Var(name.clone()),
                Named::Binding(id, frame) => self.kept_binding(id, &frame, expr, renamed)?,
                // A constant of `core` is kept as its value; it prints nothing.
                Named::Constant(constant) => {
                    match self.eval(constant, &mut String::new(), messages)? {
                        Value::Float(x) => ColumnExpr::Float(x),
                        Value::Int(i) => ColumnExpr::Int(i),
                        _ => return Err(self.internal(expr, "a constant that is not a number")),
                    }
                }
            },
            ExprKind::List(items) => ColumnExpr::List(
                items
                    .iter()
                    .map(|item| self.kept_expr(item, renamed, messages))
                    .collect::<Result<_, _>>()?,
            ),
            ExprKind::Unary { op, operand } => ColumnExpr::Unary {
                negate: *op == UnaryOp::Neg,
                operand: Box::new(self.kept_expr(operand, renamed, messages)?),
            },
            ExprKind::Binary { op, lhs, rhs } => {
                let lhs = Box::new(self.kept_expr(lhs, renamed, messages)?);
                let rhs = Box::new(self.kept_expr(rhs, renamed, messages)?);
                ColumnExpr::Binary {
                    op: operator(*op),
                    lhs,
                    rhs,
                }
            }
            ExprKind::Case(arms) => {
                let mut kept = Vec::with_capacity(arms.len());
                for arm in arms {
                    let condition = match &arm.condition {
                        Some(condition) => Some(self.kept_expr(condition, renamed, messages)?),
                        None => None,
                    };
                    let written = arm.condition.as_ref().map_or(String::new(), |condition| {
                        self.source.text()[condition.span.start..condition.span.end]
                            .trim()
                            .to_string()
                    });
                    kept.push(zeff_core::value::CaseArm {
                        condition,
                        written,
                        value: self.kept_expr(&arm.value, renamed, messages)?,
                    });
                }
                ColumnExpr::Case(kept)
            }
            ExprKind::Call(call) => {
                let mut args = Vec::with_capacity(call.args.len());
                for arg in &call.args {
                    args.push(match arg {
                        Some(arg) => Some(self.kept_expr(arg, renamed, messages)?),
                        None => None,
                    });
                }
                // A function of `core` written in Zeff runs in the interpreter alone, so the
                // function that keeps the expression could not call it. Its body, one
                // expression of its parameters, is taken into the kept expression here, with
                // the arguments in the place of the parameters (open decision #107, option B).
                let zeff = self.zeff;
                let key = (call.package.clone(), call.name.clone());
                if let Some(builtin) = zeff.and_then(|z| z.get(&key)) {
                    return self.kept_body(builtin, call, args);
                }
                // `fill_missing(x, value)` of `data` fills with a value as `coalesce` does, and
                // was the Zeff body `coalesce(x, value)` until release 0.8.0, step 8i, taken in
                // here as the bodies above are. The kept expression holds that call of `core`,
                // which every package may make; the checker admits no form with `method:`.
                if call.package == "data" && call.name == "fill_missing" {
                    let pair: Vec<Option<ColumnExpr>> = args.into_iter().take(2).collect();
                    let lifted = pair.iter().any(|a| a.as_ref().is_some_and(gives_column));
                    return Ok(ColumnExpr::Call {
                        package: "core".to_string(),
                        name: "coalesce".to_string(),
                        args: pair,
                        rest: Vec::new(),
                        lifted,
                        returns: "Join".to_string(),
                    });
                }
                let mut rest = Vec::with_capacity(call.rest.len());
                for arg in &call.rest {
                    rest.push(self.kept_expr(arg, renamed, messages)?);
                }
                kept_call(call, args, rest)
            }
            _ => return Err(self.internal(expr, "a kept expression the checker does not admit")),
        })
    }

    /// Z0401 for a function written in Zeff that a kept expression cannot hold.
    fn not_kept_body(&self, call: &Call) -> Fail {
        fail(
            Diagnostic::error(
                "Z0401",
                format!("`{}` cannot be computed inside a mapping", call.name),
            )
            .in_file(self.script)
            .primary(call.callee_span, "a call a mapping cannot make")
            .help("a mapping computes a function written in Zeff when its body is one expression of its arguments. Compute the value with `add` first and map the new variable"),
        )
    }

    /// A call of a built-in written in Zeff, inside a kept expression: the body of the
    /// function with each parameter replaced by its argument, already kept. The body must be
    /// one expression, as those of `logit`, `inv_logit` and `clamp` are; the
    /// scalar form is taken, and its calls apply row by row where an argument is a column.
    fn kept_body(
        &self,
        builtin: &ZeffBuiltin,
        call: &Call,
        args: Vec<Option<ColumnExpr>>,
    ) -> Result<ColumnExpr, Fail> {
        let Some(form) = builtin.forms.first() else {
            return Err(self.not_kept_body(call));
        };
        let function = &form.program.functions[form.function];
        let Some(tail) = &function.body.tail else {
            return Err(self.not_kept_body(call));
        };
        if builtin.enclosing
            || !function.body.statements.is_empty()
            || !call.rest.is_empty()
            || args.len() != function.params.len()
        {
            return Err(self.not_kept_body(call));
        }
        let mut bound: Vec<(zeff_ir::BindingId, ColumnExpr)> = Vec::new();
        for (param, arg) in function.params.iter().zip(args) {
            // An argument left out has a default, which only the interpreter evaluates.
            let Some(arg) = arg else {
                return Err(self.not_kept_body(call));
            };
            bound.push((param.binding, arg));
        }
        self.kept_in_body(tail, &bound, call)
    }

    /// An expression of the body of a built-in written in Zeff, with the parameters replaced
    /// by the arguments of the call that a mapping keeps.
    fn kept_in_body(
        &self,
        expr: &Expr,
        bound: &[(zeff_ir::BindingId, ColumnExpr)],
        outer: &Call,
    ) -> Result<ColumnExpr, Fail> {
        Ok(match &expr.kind {
            ExprKind::Int(i) => ColumnExpr::Int(*i),
            ExprKind::Float(x) => ColumnExpr::Float(*x),
            ExprKind::Str(s) => ColumnExpr::Str(s.clone()),
            ExprKind::Bool(b) => ColumnExpr::Bool(*b),
            ExprKind::Na => ColumnExpr::Na,
            ExprKind::Word(word) => ColumnExpr::Word(word.clone()),
            ExprKind::TypeName { name, .. } => ColumnExpr::Type(name.clone()),
            ExprKind::Binding(id) => match bound.iter().find(|(param, _)| param == id) {
                Some((_, arg)) => arg.clone(),
                None => return Err(self.not_kept_body(outer)),
            },
            ExprKind::List(items) => ColumnExpr::List(
                items
                    .iter()
                    .map(|item| self.kept_in_body(item, bound, outer))
                    .collect::<Result<_, _>>()?,
            ),
            ExprKind::Unary { op, operand } => ColumnExpr::Unary {
                negate: *op == UnaryOp::Neg,
                operand: Box::new(self.kept_in_body(operand, bound, outer)?),
            },
            ExprKind::Binary { op, lhs, rhs }
                if !matches!(
                    op,
                    zeff_syntax::ast::BinaryOp::Range | zeff_syntax::ast::BinaryOp::Interact
                ) =>
            {
                ColumnExpr::Binary {
                    op: operator(*op),
                    lhs: Box::new(self.kept_in_body(lhs, bound, outer)?),
                    rhs: Box::new(self.kept_in_body(rhs, bound, outer)?),
                }
            }
            ExprKind::Call(call)
                if !call.implicit_receiver
                    && call.definitions.is_empty()
                    && call.spreads.is_empty() =>
            {
                let mut args = Vec::with_capacity(call.args.len());
                for arg in &call.args {
                    args.push(match arg {
                        Some(arg) => Some(self.kept_in_body(arg, bound, outer)?),
                        None => None,
                    });
                }
                let key = (call.package.clone(), call.name.clone());
                if let Some(builtin) = self.zeff.and_then(|z| z.get(&key)) {
                    return self.kept_body(builtin, call, args);
                }
                let mut rest = Vec::with_capacity(call.rest.len());
                for arg in &call.rest {
                    rest.push(self.kept_in_body(arg, bound, outer)?);
                }
                kept_call(call, args, rest)
            }
            _ => return Err(self.not_kept_body(outer)),
        })
    }

    /// A binding read inside a kept expression: one that holds a `Var` stands for that variable
    /// of the frame (section 6, "Names inside a frame's methods"); one that holds a number, a
    /// logical value, text, `NA` or a list of these is that constant.
    fn kept_binding(
        &self,
        id: zeff_ir::BindingId,
        frame: &Frame,
        expr: &Expr,
        renamed: &mut Vec<(String, String)>,
    ) -> Result<ColumnExpr, Fail> {
        fn constant(value: &Value) -> Option<ColumnExpr> {
            Some(match value {
                Value::Int(i) => ColumnExpr::Int(*i),
                Value::Float(x) => ColumnExpr::Float(*x),
                Value::Bool(b) => ColumnExpr::Bool(*b),
                Value::Str(s) => ColumnExpr::Str(s.clone()),
                Value::Na => ColumnExpr::Na,
                Value::List(items) => {
                    ColumnExpr::List(items.iter().map(constant).collect::<Option<_>>()?)
                }
                // A range is the list of its items.
                Value::Range(from, to) => {
                    ColumnExpr::List((*from..=*to).map(ColumnExpr::Int).collect())
                }
                _ => return None,
            })
        }
        let bound = &self.program.bindings[id].name;
        match self.env.get(&id) {
            Some(Value::Var(variable)) => {
                if frame.table.column(variable).is_none() {
                    let frame_name = frame.shown_name();
                    let columns: Vec<&str> =
                        frame.table.names().iter().map(String::as_str).collect();
                    return Err(fail(zeff_diagnostics::messages::no_variable(
                        self.script,
                        expr.span,
                        &frame_name,
                        variable,
                        &columns,
                    )));
                }
                if !renamed.iter().any(|(from, _)| from == bound) {
                    renamed.push((bound.clone(), variable.clone()));
                }
                Ok(ColumnExpr::Var(variable.clone()))
            }
            Some(value) => constant(value).ok_or_else(|| {
                fail(
                    Diagnostic::error(
                        "Z0401",
                        format!(
                            "`{bound}` holds {}, which an expression mapped to an aesthetic cannot use",
                            with_article(&zeff_core::types::type_name(value))
                        ),
                    )
                    .in_file(self.script)
                    .primary(expr.span, "not a variable of the frame or a constant")
                    .help("a mapping is computed from the frame's variables and from numbers, logical values and text. Put anything else into the frame with `add` first and map the new variable"),
                )
            }),
            None => Err(self.internal(expr, "a binding was read before it was made")),
        }
    }

    /// A binding read inside a frame method: a binding holding a `Var` stands for the variable
    /// it names (section 6, "Names inside a frame's methods"), so its column is the value; any
    /// other binding is its value.
    fn bound_in_frame(
        &self,
        id: zeff_ir::BindingId,
        frame: &Frame,
        expr: &Expr,
    ) -> Result<Value, Fail> {
        match self.env.get(&id) {
            Some(Value::Var(variable)) => match frame.table.column(variable) {
                Some(column) => Ok(Value::Column(column.clone())),
                None => {
                    let frame_name = frame.shown_name();
                    let columns: Vec<&str> =
                        frame.table.names().iter().map(String::as_str).collect();
                    Err(fail(zeff_diagnostics::messages::no_variable(
                        self.script,
                        expr.span,
                        &frame_name,
                        variable,
                        &columns,
                    )))
                }
            },
            // Inside a frame's method a name is typed only when the script runs, so a range
            // under it is the list of its items there (open decision #346).
            Some(value) => Ok(value.clone().listed()),
            None => Err(self.internal(expr, "a binding was read before it was made")),
        }
    }

    /// The group index of `by:` on `frame` (section 6, "Row order"): keys in order, `NA` last.
    fn group_by(
        &self,
        frame: &Frame,
        by: &[String],
        at: &Option<Expr>,
    ) -> Result<zeff_columns::Groups, Fail> {
        let span = at.as_ref().map_or(Span::new(0, 0), |e| e.span);
        let shown = frame.shown_name();
        let columns: Vec<&str> = frame.table.names().iter().map(String::as_str).collect();
        let mut keys: Vec<&zeff_columns::Column> = Vec::with_capacity(by.len());
        for name in by {
            match frame.table.column(name) {
                Some(c) => keys.push(c),
                None => {
                    return Err(fail(zeff_diagnostics::messages::no_variable(
                        self.script,
                        span,
                        &shown,
                        name,
                        &columns,
                    )));
                }
            }
        }
        zeff_columns::Groups::by(&keys).map_err(|e| match e {
            zeff_columns::GroupError::OpaqueKey(ty) => fail(
                Diagnostic::error(
                    "Z0401",
                    format!("a {} variable cannot group rows", ty.name()),
                )
                .in_file(self.script)
                .primary(span, "an opaque variable in `by:`")
                .help("group by a Bool, Int, Float, Str, Date, DateTime or Category variable"),
            ),
            other => fail(
                Diagnostic::error(
                    "Z9001",
                    format!(
                        "internal error: this is a bug in Zeff, not in your script ({other:?})"
                    ),
                )
                .in_file(self.script)
                .primary(span, "the grouping that failed"),
            ),
        })
    }

    /// A definition under `by:`: evaluated once per group on the group's rows, each result (a
    /// column of the group's length or one value for every row of the group) put back in row
    /// order (section 6: `add(dev = lwage - mean(lwage), by: firm)`). `keeps_rows` says that the
    /// verb keeps the frame's rows (`add`, `update`) and does not reduce each group to one.
    fn eval_by_group(
        &mut self,
        expr: &Expr,
        groups: &zeff_columns::Groups,
        keeps_rows: bool,
        printed: &mut String,
        messages: &mut Vec<Diagnostic>,
        raw: Option<&mut Vec<Diagnostic>>,
    ) -> Result<Value, Fail> {
        let rows = self.receivers.last().map_or(0, |r| r.extended.table.rows());
        if rows == 0 {
            // A frame of no rows has no group. A verb that keeps one row for each group
            // (`aggregate`) then has no row to give and nothing to compute. For `add` and
            // `update` the definition is evaluated once on those no rows, as it is without `by:`,
            // so that the new variable has its type: `rank(p)` gives an empty Float column
            // whether or not the rows are grouped.
            if !keeps_rows {
                return Ok(Value::Na);
            }
            if let Some(receiver) = self.receivers.last_mut() {
                receiver.view = Some(Frame {
                    table: std::rc::Rc::new(receiver.extended.table.take_rows(&[])),
                    name: receiver.extended.name.clone(),
                });
                receiver.view_rows = Some(Vec::new().into());
            }
            return match raw {
                Some(raw) => self.eval(expr, printed, raw),
                None => self.eval(expr, printed, messages),
            };
        }
        let mut per_row: Vec<Value> = vec![Value::Na; rows];
        // The first column a group gave: its type is the variable's when every row is `NA`.
        let mut kind: Option<zeff_columns::Column> = None;
        let mut group_messages: Vec<Diagnostic> = Vec::new();
        let mut all_messages: Vec<Diagnostic> = Vec::new();
        for g in 0..groups.len() {
            let members = groups.rows(g);
            if let Some(receiver) = self.receivers.last_mut() {
                receiver.view = Some(Frame {
                    table: std::rc::Rc::new(receiver.extended.table.take_rows(members)),
                    name: receiver.extended.name.clone(),
                });
                receiver.view_rows = Some(members.into());
            }
            let mut these: Vec<Diagnostic> = Vec::new();
            let value = self.eval(expr, printed, &mut these)?;
            for message in once_per_variable(these) {
                if !group_messages
                    .iter()
                    .any(|m| m.code == message.code && m.message == message.message)
                {
                    group_messages.push(message.clone());
                }
                all_messages.push(message);
            }
            match &value {
                Value::Column(c) if c.len() == members.len() => {
                    // Under `by:` the values are gathered row by row, which an opaque column
                    // has no form for (section 4.3, rule 2).
                    if let Some(refusal) = zeff_core::lift::opaque_refusal(
                        self.script,
                        expr.span,
                        "a definition under `by:` cannot give",
                        c,
                    ) {
                        return Err(fail(refusal));
                    }
                    if kind.is_none() {
                        kind = Some(c.clone());
                    }
                    for (k, &row) in members.iter().enumerate() {
                        per_row[row] = cell_value(c, k);
                    }
                }
                Value::Column(c) => {
                    return Err(fail(
                        Diagnostic::error(
                            "Z0217",
                            format!(
                                "the definition gives {} for a group of {}",
                                plural_rows(c.len()),
                                plural_rows(members.len())
                            ),
                        )
                        .in_file(self.script)
                        .primary(expr.span, "a column of another length")
                        .help("under `by:` a definition is evaluated group by group and must give one value per row of the group, or one value for the group"),
                    ));
                }
                scalar => {
                    for &row in members {
                        per_row[row] = scalar.clone();
                    }
                }
            }
        }
        // `aggregate` counts the reducers' warnings once per statement, as `summary` does: every
        // group's messages go to the call, which merges them after its last definition.
        match raw {
            Some(raw) => raw.extend(all_messages),
            None => messages.extend(group_messages),
        }
        match zeff_core::lift::collect_column(&per_row) {
            Some(column) => Ok(Value::Column(column)),
            // Every row is `NA`. Where the groups gave columns the variable keeps their type, as
            // it does without `by:`; a definition that gave each group one `NA` has none.
            None if per_row.iter().all(|v| matches!(v, Value::Na)) => Ok(match kind {
                Some(column) => Value::Column(column.take_optional(&vec![None; rows])),
                None => Value::Na,
            }),
            None => Err(fail(
                Diagnostic::error(
                    "Z0214",
                    "the definition gives values of more than one type across the groups",
                )
                .in_file(self.script)
                .primary(expr.span, "types that do not join")
                .help("a variable holds one type. Make every group's value the same type"),
            )),
        }
    }

    /// A call. Under `zeff test` a call of `assert` that fails with the script's own error
    /// (Z0001) is kept as a failed check and gives `Nothing`, as one that holds does; any
    /// other error of the call, a condition that is `NA` among them, stops the script.
    fn call(
        &mut self,
        call: &Call,
        printed: &mut String,
        messages: &mut Vec<Diagnostic>,
    ) -> Result<Value, Fail> {
        if self.checks.is_none() || call.package != "core" || call.name != "assert" {
            return self.call_plain(call, printed, messages);
        }
        let outcome = match self.call_plain(call, printed, messages) {
            Ok(value) => (Ok(value), None),
            Err(error) if error.code == "Z0001" => (Ok(Value::Nothing), Some(*error)),
            Err(error) => return Err(error),
        };
        if let Some(checks) = self.checks.as_mut() {
            checks.push(outcome.1);
        }
        outcome.0
    }

    fn call_plain(
        &mut self,
        call: &Call,
        printed: &mut String,
        messages: &mut Vec<Diagnostic>,
    ) -> Result<Value, Fail> {
        let key = (call.package.clone(), call.name.clone());
        let zeff = self.zeff.and_then(|z| z.get(&key));
        let body = self
            .bodies
            .get(&(call.package.clone(), call.name.clone(), call.on.clone()));
        if zeff.is_none() && body.is_none() {
            return Err(self.no_body(call));
        }
        let mut values: Vec<Option<Value>> = vec![None; call.args.len()];
        let mut rest: Vec<Value> = vec![Value::Nothing; call.rest.len()];
        let mut definitions: Vec<(String, Value)> = call
            .definitions
            .iter()
            .map(|(n, _)| (n.clone(), Value::Nothing))
            .collect();
        // In the order written (section 3.7, "Arguments"). A frame receiver, evaluated first, is
        // in scope for the arguments that follow it. The options of a frame method that takes
        // definitions (`by:` of `add`) come before its definitions, which they shape.
        let mut pushed = false;
        let has_definitions = !call.definitions.is_empty();
        let order: Vec<Slot> = if has_definitions {
            let mut first: Vec<Slot> = call
                .order
                .iter()
                .filter(|s| !matches!(s, Slot::Definition(_)))
                .cloned()
                .collect();
            first.extend(
                call.order
                    .iter()
                    .filter(|s| matches!(s, Slot::Definition(_)))
                    .cloned(),
            );
            first
        } else {
            call.order.clone()
        };
        // A mark is a method of a plot, and the variables its arguments name are those of the
        // frame its layer draws: its own, given with `data:`, or the plot's (open decision
        // #106). The frame of `data:` is therefore evaluated right after the plot, wherever it
        // was written, so that it is in scope for every argument that names a variable.
        let is = |i: usize, ty: Ty| {
            call.args
                .get(i)
                .and_then(Option::as_ref)
                .is_some_and(|e| e.ty == ty)
        };
        let on_a_plot = is(0, Ty::Plot);
        let mut order = order;
        if on_a_plot
            && let Some(at) = order
                .iter()
                .position(|slot| matches!(slot, Slot::Param(i) if *i > 0 && is(*i, Ty::Frame)))
            && let Some(after) = order.iter().position(|slot| matches!(slot, Slot::Param(0)))
            && at > after + 1
        {
            let own = order.remove(at);
            order.insert(after + 1, own);
        }
        // The groups of `by:` on a frame method with definitions, each evaluated group by group.
        let mut groups: Option<zeff_columns::Groups> = None;
        // `aggregate` merges the reducers' warnings of every group and definition into one per
        // variable (the ruling of release 0.6.0, step 12: counted once per statement as
        // `summary` counts them); so do `add` and `update` under `by:`, whose definitions are
        // evaluated group by group the same way (step 23a), and not without it, where a
        // definition's warnings are its own.
        let merges_warnings = call.package == "data" && call.name == "aggregate";
        let merges_under_by =
            call.package == "data" && matches!(call.name.as_str(), "add" | "update");
        let mut raw_warnings: Vec<Vec<Diagnostic>> = Vec::new();
        // The definitions of an `aggregate` so far that took the name of a variable of the frame.
        let mut redefined: Vec<String> = Vec::new();
        if call.implicit_receiver
            && let Some(receiver) = self.receivers.last()
        {
            values[0] = Some(Value::Frame(receiver.current().clone()));
        }
        for slot in &order {
            match slot {
                Slot::Param(i) => {
                    if let Some(expr) = &call.args[*i] {
                        let value = self.eval(expr, printed, messages);
                        let value = match value {
                            Ok(v) => v,
                            Err(e) => {
                                if pushed {
                                    self.receivers.pop();
                                }
                                return Err(e);
                            }
                        };
                        // A range among the variables of `by:` (step 8m of release 0.8.0) is
                        // expanded against the frame before the groups are made, as it is for
                        // every other parameter that takes variables.
                        let value = match (&value, self.receivers.last()) {
                            (Value::Vars(names), Some(receiver))
                                if has_definitions
                                    && pushed
                                    && call.by_slot == Some(*i)
                                    && names.iter().any(|name| name.contains("..")) =>
                            {
                                let frame = receiver.original.clone();
                                match zeff_data::verbs::resolve_names(
                                    self.script,
                                    expr.span,
                                    &frame,
                                    names,
                                ) {
                                    Ok(positions) => Value::Vars(
                                        positions
                                            .iter()
                                            .map(|&p| frame.table.names()[p].clone())
                                            .collect(),
                                    ),
                                    Err(e) => {
                                        self.receivers.pop();
                                        return Err(e);
                                    }
                                }
                            }
                            _ => value,
                        };
                        if has_definitions
                            && pushed
                            && *i > 0
                            && let Some(receiver) = self.receivers.last()
                            && let Some(by) = by_names(&value)
                            && call.by_slot == Some(*i)
                        {
                            groups =
                                Some(self.group_by(&receiver.original, &by, &call.args[*i])?);
                        }
                        if *i == 0
                            && !pushed
                            && let Value::Frame(frame) = &value
                        {
                            self.receivers.push(Receiver {
                                original: frame.clone(),
                                extended: frame.clone(),
                                in_definition: false,
                                view: None,
                                view_rows: None,
                                used: Vec::new(),
                                read_now: Vec::new(),
                                subset: None,
                            });
                            pushed = true;
                        }
                        // The frame of a plot is in scope for the arguments of its marks, and
                        // a layer's own frame takes its place.
                        if on_a_plot
                            && *i == 0
                            && !pushed
                            && let Value::Plot(plot) = &value
                        {
                            self.receivers.push(Receiver {
                                original: plot.frame.clone(),
                                extended: plot.frame.clone(),
                                in_definition: false,
                                view: None,
                                view_rows: None,
                                used: Vec::new(),
                                read_now: Vec::new(),
                                subset: None,
                            });
                            pushed = true;
                        } else if on_a_plot
                            && pushed
                            && *i > 0
                            && let Value::Frame(own) = &value
                            && let Some(receiver) = self.receivers.last_mut()
                        {
                            receiver.original = own.clone();
                            receiver.extended = own.clone();
                        }
                        values[*i] = Some(value);
                    }
                }
                Slot::Rest(i) => match self.eval(&call.rest[*i], printed, messages) {
                    Ok(v) => rest[*i] = v,
                    Err(e) => {
                        if pushed {
                            self.receivers.pop();
                        }
                        return Err(e);
                    }
                },
                // A spread, evaluated where it stands: its fields fill the parameters they
                // target (an argument written out has no target here, so it keeps its value).
                Slot::Spread(i) => {
                    let spread = &call.spreads[*i];
                    let record = match self.eval(&spread.value, printed, messages) {
                        Ok(Value::Record(fields)) => fields,
                        Ok(_) => {
                            if pushed {
                                self.receivers.pop();
                            }
                            return Err(self.internal(
                                &spread.value,
                                "a spread of a value that is not a record",
                            ));
                        }
                        Err(e) => {
                            if pushed {
                                self.receivers.pop();
                            }
                            return Err(e);
                        }
                    };
                    for (field, position) in &spread.targets {
                        if let Some((_, v)) = record.iter().find(|(n, _)| n == field) {
                            values[*position] = Some(v.clone());
                        }
                    }
                }
                Slot::Definition(i) => {
                    if pushed && let Some(receiver) = self.receivers.last_mut() {
                        receiver.in_definition = true;
                        receiver.read_now.clear();
                    }
                    if merges_warnings || (merges_under_by && groups.is_some()) {
                        raw_warnings.push(Vec::new());
                    }
                    let raw = raw_warnings.last_mut();
                    let evaluated = match (&groups, pushed, raw) {
                        (Some(groups), true, raw) => self.eval_by_group(
                            &call.definitions[*i].1,
                            groups,
                            !merges_warnings,
                            printed,
                            messages,
                            raw,
                        ),
                        (_, _, Some(raw)) => {
                            let value = self.eval(&call.definitions[*i].1, printed, raw);
                            // One evaluation on every row: its reducers saw the same rows.
                            *raw = once_per_variable(std::mem::take(raw));
                            value
                        }
                        _ => self.eval(&call.definitions[*i].1, printed, messages),
                    };
                    if pushed && let Some(receiver) = self.receivers.last_mut() {
                        receiver.in_definition = false;
                        receiver.view = None;
                        receiver.view_rows = None;
                        // A summary that takes the name of a variable is that variable for the
                        // definitions after it, one value for each group: `spend = mean(spend)`
                        // followed by `sd_spend = sd(spend)` gives the spread of a single
                        // value. A later definition that reads the name is told (step 20k).
                        if merges_warnings {
                            let name = &call.definitions[*i].0;
                            let taken: Vec<&String> = receiver
                                .read_now
                                .iter()
                                .filter(|read| redefined.contains(read))
                                .collect();
                            if evaluated.is_ok() && !taken.is_empty() {
                                let names = taken
                                    .iter()
                                    .map(|n| format!("`{n}`"))
                                    .collect::<Vec<_>>()
                                    .join(" and ");
                                let several = taken.len() > 1;
                                messages.push(
                                    Diagnostic::plain_note(format!(
                                        "`{name}` reads {names} as this call has just defined {}, {}, not the variable{} of {}",
                                        if several { "them" } else { "it" },
                                        if groups.is_some() {
                                            "one value for each group"
                                        } else {
                                            "a single value"
                                        },
                                        if several { "s" } else { "" },
                                        receiver.original.shown_name()
                                    ))
                                    .help(format!(
                                        "to summarise the variable{}, define `{name}` before {}, or give {}",
                                        if several { "s" } else { "" },
                                        if several {
                                            "them".to_string()
                                        } else {
                                            format!("`{}`", taken[0])
                                        },
                                        if several {
                                            "those summaries names of their own"
                                        } else {
                                            "that summary a name of its own"
                                        },
                                    )),
                                );
                            }
                            if receiver.original.table.column(name).is_some()
                                && !redefined.contains(name)
                            {
                                redefined.push(name.clone());
                            }
                        }
                    }
                    match evaluated {
                        Ok(v) => {
                            // `add(l = len(job))` on a text variable: `len` of a column is
                            // the number of its rows, and `add` spreads that one number over
                            // every row, where the length of each value was meant (open
                            // decision #165; release 0.9.0, step 31a). The result looked
                            // plausible and nothing said so: a note names `n_chars`.
                            if pushed
                                && call.package == "data"
                                && call.name == "add"
                                // One number for the frame, or one for each group of `by:`.
                                && (matches!(v, Value::Int(_)) || groups.is_some())
                                && let ExprKind::Call(inner) = &call.definitions[*i].1.kind
                                && inner.package == "core"
                                && inner.name == "len"
                                && let Some(Some(of)) = inner.args.first()
                                && let Some(written) =
                                    self.source.text().get(of.span.start..of.span.end)
                                && let written = written.trim()
                                // A text variable of the frame, by its name: the type is
                                // the column's own, which the check may not know.
                                && self.receivers.last().is_some_and(|receiver| {
                                    receiver
                                        .extended
                                        .table
                                        .column(written)
                                        .is_some_and(|column| {
                                            matches!(
                                                column.ty(),
                                                zeff_columns::ColumnType::Str
                                                    | zeff_columns::ColumnType::Category
                                            )
                                        })
                                })
                            {
                                messages.push(Diagnostic::plain_note(format!(
                                    "`len({written})` is the number of rows of `{written}`{}. `n_chars({written})` gives the length of each value",
                                    if groups.is_some() {
                                        " in each group, the same on every row of the group"
                                    } else {
                                        ", the same on every row"
                                    }
                                )));
                            }
                            // `NA` given a type, `add(v = to(NA, Float))`, is a variable of that
                            // type with no value in any row (Language Reference, section 3.7:
                            // the help of Z0219 "gives the type at the use, `to(NA, Int)`").
                            // The type is the one the check gave the definition; `NA` alone
                            // has none and is still refused (release 0.8.0, step 20h).
                            let v = match (&v, call.name.as_str()) {
                                (Value::Na, "add") if pushed => {
                                    let ty = match &call.definitions[*i].1.ty {
                                        Ty::Int => Some(zeff_columns::ColumnType::Int),
                                        Ty::Float => Some(zeff_columns::ColumnType::Float),
                                        Ty::Str => Some(zeff_columns::ColumnType::Str),
                                        Ty::Bool => Some(zeff_columns::ColumnType::Bool),
                                        Ty::Date => Some(zeff_columns::ColumnType::Date),
                                        Ty::DateTime => Some(zeff_columns::ColumnType::DateTime),
                                        _ => None,
                                    };
                                    match (ty, self.receivers.last()) {
                                        (Some(ty), Some(receiver)) => {
                                            Value::Column(zeff_columns::Column::missing(
                                                ty,
                                                receiver.extended.table.rows(),
                                            ))
                                        }
                                        _ => v,
                                    }
                                }
                                _ => v,
                            };
                            // A definition of a frame method is a variable for the definitions
                            // after it (section 3.7, "Definitions in one call"); the options of
                            // the call keep seeing the frame as given.
                            if pushed
                                && let Some(receiver) = self.receivers.last_mut()
                                && let Some(column) =
                                    zeff_core::lift::broadcast(&v, receiver.extended.table.rows())
                                && column.len() == receiver.extended.table.rows()
                                && let Ok(table) = receiver
                                    .extended
                                    .table
                                    .with_column(&call.definitions[*i].0, column)
                            {
                                receiver.extended.table = std::rc::Rc::new(table);
                            }
                            definitions[*i].1 = v;
                        }
                        Err(e) => {
                            if pushed {
                                self.receivers.pop();
                            }
                            return Err(e);
                        }
                    }
                }
            }
        }
        let columns_used = if pushed {
            self.receivers.pop().map(|r| r.used).unwrap_or_default()
        } else {
            Vec::new()
        };
        if !raw_warnings.is_empty() {
            messages.extend(merge_na_warnings(raw_warnings));
        }
        self.apply_call(
            call,
            values,
            rest,
            definitions,
            columns_used,
            printed,
            messages,
        )
    }

    /// A call whose arguments are evaluated: the checks on the values, then the body, row by row
    /// when a scalar function was given a column.
    #[allow(clippy::too_many_arguments)]
    fn apply_call(
        &mut self,
        call: &Call,
        mut values: Vec<Option<Value>>,
        mut rest: Vec<Value>,
        mut definitions: Vec<(String, Value)>,
        columns_used: Vec<String>,
        printed: &mut String,
        messages: &mut Vec<Diagnostic>,
    ) -> Result<Value, Fail> {
        // A built-in function is given a range as the list of its items (section 3.7,
        // "Conversions"; open decision #346). The checker has written that wherever it knew
        // the type. This holds it for a value typed only when the script runs. `len`,
        // `type_of` and `is` look at the range itself.
        if !keeps_a_range(&call.package, &call.name) {
            values.iter_mut().flatten().for_each(list_a_range);
            rest.iter_mut().for_each(list_a_range);
            definitions.iter_mut().for_each(|(_, v)| list_a_range(v));
        }
        // An optional variable of a project function that its caller left out holds nothing,
        // and is refused by name where a built-in must have a variable (open decision #341).
        for (i, value) in values.iter().enumerate() {
            // `name_of` is asked of such a variable and answers `NA`.
            if call.signature.required.get(i) == Some(&true)
                && !(call.package == "core" && call.name == "name_of")
                && matches!(value, Some(Value::Na))
                && call
                    .signature
                    .types
                    .get(i)
                    .is_some_and(|ty| ty.split(" | ").any(|part| part == "Var" || part == "Vars"))
                && let Some(arg) = call.args[i].as_ref()
                && let Some(left_out) = self.left_out_variable(arg)
            {
                return Err(self.no_variable_given(
                    &format!(
                        "`{}` needs a variable for `{}`",
                        call.name, call.signature.names[i]
                    ),
                    left_out,
                    arg.span,
                ));
            }
        }
        // A list of variables given where one is taken (open decision #87): exactly one,
        // `cluster: vars(firm)` or a record's field or a binding holding it, is that variable;
        // any other count is refused here, where the count is first known.
        for (i, value) in values.iter_mut().enumerate() {
            if call.signature.var.get(i) != Some(&true) {
                continue;
            }
            if let Some(Value::Vars(names)) = value {
                if names.len() == 1 && !names[0].contains("..") {
                    *value = Some(Value::Var(names[0].clone()));
                } else {
                    let span = call.args[i].as_ref().map_or(call.callee_span, |e| e.span);
                    let listed = names
                        .iter()
                        .map(|n| format!("`{n}`"))
                        .collect::<Vec<_>>()
                        .join(", ");
                    return Err(fail(
                        Diagnostic::error(
                            "Z0401",
                            format!(
                                "`{}` takes one variable here, but this names {}: {listed}",
                                call.name,
                                if names.len() == 1 {
                                    "a range of variables".to_string()
                                } else {
                                    format!("{} variables", names.len())
                                }
                            ),
                        )
                        .in_file(self.script)
                        .primary(span, "more than one variable")
                        .help("name one variable, as `vars(firm)` or a binding that holds one"),
                    ));
                }
            }
        }
        let key = (call.package.clone(), call.name.clone());
        let zeff = self.zeff.and_then(|z| z.get(&key));
        let body = self
            .bodies
            .get(&(call.package.clone(), call.name.clone(), call.on.clone()));
        // `map` and `filter` with a test by `is` look at each item as `is` does.
        let tests_each_item = call.package == "core"
            && matches!(call.name.as_str(), "map" | "filter")
            && matches!(values.get(1), Some(Some(Value::Function(f))) if self.is_a_test_by_is(f));
        if !takes_failed(call) && !tests_each_item {
            let in_list = |v: &Value| match v {
                Value::List(items) => items.iter().find_map(|i| match i {
                    Value::Failed(f) => Some(f.clone()),
                    _ => None,
                }),
                _ => None,
            };
            let given = values
                .iter()
                .enumerate()
                .filter_map(|(i, v)| {
                    v.as_ref().map(|v| {
                        (
                            call.args[i].as_ref().map_or(call.callee_span, |e| e.span),
                            v,
                        )
                    })
                })
                .chain(rest.iter().enumerate().map(|(i, v)| (call.rest[i].span, v)))
                .chain(
                    definitions
                        .iter()
                        .enumerate()
                        .map(|(i, (_, v))| (call.definitions[i].1.span, v)),
                );
            for (span, value) in given {
                match value {
                    Value::Failed(failure) => {
                        return Err(self.failed_used(failure, span, "as an argument"));
                    }
                    other => {
                        if let Some(failure) = in_list(other) {
                            return Err(self.failed_used(
                                &failure,
                                span,
                                "in a list given as an argument",
                            ));
                        }
                    }
                }
            }
        }
        let arg_spans: Vec<Option<zeff_diagnostics::Span>> = call
            .args
            .iter()
            .map(|a| a.as_ref().map(|e| e.span))
            .collect();
        // A `Term` argument names a column of the receiver's model matrix (section 3.7,
        // "Resolution by parameter type"), checked here against the result it is used with.
        if let Some(Some(receiver)) = values.first() {
            for (i, value) in values.iter().enumerate().skip(1) {
                if let Some(Value::Term(name)) = value {
                    self.check_term(
                        call,
                        receiver,
                        name,
                        arg_spans[i].unwrap_or(call.callee_span),
                    )?;
                }
            }
        }
        // `iterate` is the interpreter's: it calls the functions it is given (section 5.5).
        if call.package == "core" && call.name == "iterate" {
            let before = messages.len();
            self.random.repeating += 1;
            let result = self.run_iterate(call, values, printed, messages);
            self.random.repeating -= 1;
            once_for_the_passes(messages, before, 0, "passes");
            return result;
        }
        // So are `map`, `filter` and `reduce` (section 3.7, "Functions as values").
        if call.package == "core" && matches!(call.name.as_str(), "map" | "filter" | "reduce") {
            let items = match values.first() {
                Some(Some(Value::List(items))) => items.len(),
                _ => 0,
            };
            let before = messages.len();
            self.random.repeating += 1;
            let result = self.run_list_function(call, values, printed, messages);
            self.random.repeating -= 1;
            once_for_the_passes(messages, before, items, "items");
            return result;
        }
        // A built-in written in Zeff: its lowered body, with the arguments as evaluated.
        if let Some(builtin) = zeff {
            return self.run_zeff(builtin, call, values, printed, messages);
        }
        let Some(body) = body else {
            return Err(self.no_body(call));
        };
        let enclosing = self.receivers.last().map(|r| r.current().clone());
        // A range of variables, `[educ..age]`, given to a parameter that takes variables
        // (Language Reference, section 6, "Names inside a frame's methods"; release 0.8.0, step
        // 8m): expanded here, by position against the frame the function works on (its receiver,
        // or the frame around the call), each name once, exactly as `select` expands it, so that
        // every function written in Rust sees plain names. A list with no range in it is left
        // as written, and the function names what it lacks in its own words.
        let mut values = values;
        let works_on = match values.first() {
            Some(Some(Value::Frame(frame))) => Some(frame.clone()),
            // A method of a plot names the variables of the frame the plot draws.
            Some(Some(Value::Plot(plot))) => Some(plot.frame.clone()),
            // A method of a fit names the variables of the frame the fit was computed on
            // (`margins`; release 0.9.0, step 11a).
            Some(Some(Value::Fit(fit))) => fit
                .source
                .as_ref()
                .map(|source| source.frame.clone())
                .or_else(|| enclosing.clone()),
            _ => enclosing.clone(),
        };
        if let Some(frame) = works_on {
            for (i, value) in values.iter_mut().enumerate() {
                let takes_variables = call
                    .signature
                    .types
                    .get(i)
                    .is_some_and(|ty| ty.split('|').any(|part| part.trim() == "Vars"));
                let Some(Value::Vars(names)) = value else {
                    continue;
                };
                if !takes_variables || !names.iter().any(|name| name.contains("..")) {
                    continue;
                }
                let span = arg_spans
                    .get(i)
                    .copied()
                    .flatten()
                    .unwrap_or(call.callee_span);
                let positions = zeff_data::verbs::resolve_names(self.script, span, &frame, names)?;
                *value = Some(Value::Vars(
                    positions
                        .iter()
                        .map(|&p| frame.table.names()[p].clone())
                        .collect(),
                ));
            }
        }
        let before = messages.len();
        if self.hash_results && (call.package.as_str(), call.name.as_str()) == ("core", "print") {
            self.given_to_print.extend(
                values
                    .first()
                    .cloned()
                    .flatten()
                    .into_iter()
                    .chain(rest.iter().cloned()),
            );
        }
        let program = self.program;
        let own_help = |name: &str| crate::help::own_page(&program.functions, name);
        let mut ctx = CallContext {
            files: self.files,
            script: self.script,
            text: self.source.text(),
            columns_used,
            frame: enclosing,
            group_rows: self.receivers.last().and_then(Receiver::group_rows),
            callee_span: call.callee_span,
            arg_spans,
            rest_spans: call.rest.iter().map(|e| e.span).collect(),
            definition_spans: call.definitions.iter().map(|(_, e)| e.span).collect(),
            output: printed,
            messages,
            random: &mut self.random,
            statement: self.statement,
            width: self.width,
            shown: if self.prints.is_some() {
                Some(&mut self.shown)
            } else {
                None
            },
            own_help: Some(&own_help),
        };
        let args = Args {
            values,
            rest,
            definitions,
        };
        // A scalar function given a column applies row by row (section 3.7): as the checker
        // marked it, or as the values show when a column of the frame shadows a binding the
        // checker typed the name as (section 3.7, "Name lookup"; W0102).
        let column_given = call.liftable
            && (args
                .values
                .iter()
                .zip(&call.scalar_params)
                .any(|(v, scalar)| *scalar && matches!(v, Some(Value::Column(_))))
                || (call.rest_scalar && args.rest.iter().any(|v| matches!(v, Value::Column(_)))));
        let result = if call.lifted || column_given {
            let names: Vec<&str> = call.signature.names.iter().map(String::as_str).collect();
            let types: Vec<&str> = call.signature.types.iter().map(String::as_str).collect();
            zeff_core::lift::call_rowwise(
                *body,
                &mut ctx,
                args,
                &call.returns,
                zeff_core::lift::Params {
                    function: &call.name,
                    names: &names,
                    types: &types,
                },
            )
        } else {
            body(&mut ctx, args)
        };
        self.refuse_unknown_codes(messages, before, call.callee_span)?;
        result
    }

    /// Z0401: a code given to `warn` or `note` that no warning of the engine has (section 5.4:
    /// `code:` takes a warning's code). The body cannot know the engine's codes, so the message
    /// it raised is refused here, at the call that gave the code, and removed.
    fn refuse_unknown_codes(
        &self,
        messages: &mut Vec<Diagnostic>,
        from: usize,
        callee_span: Span,
    ) -> Result<(), Fail> {
        let known = crate::explain::codes();
        let Some(at) = messages[from..]
            .iter()
            .position(|m| !m.code.is_empty() && !known.contains(&m.code.as_str()))
        else {
            return Ok(());
        };
        let unknown = messages.remove(from + at);
        Err(fail(
            Diagnostic::error(
                "Z0401",
                format!("no warning has the code `{}`", unknown.code),
            )
            .in_file(self.script)
            .primary(callee_span, "not a code Zeff raises")
            .help("copy the code from the warning itself. `zeff help W0203` explains a code"),
        ))
    }

    /// Z9001: a registered function with neither a Rust body nor a Zeff one, which the build
    /// check of the registry makes impossible.
    fn no_body(&self, call: &Call) -> Fail {
        fail(
            Diagnostic::error("Z9001", format!("internal error: this is a bug in Zeff, not in your script (`{}::{}` has no body)", call.package, call.name))
                .in_file(self.script)
                .primary(call.callee_span, "the call that failed"),
        )
    }

    /// Z0414 (provisional): a term name that the result does not have. The terms of a fit are
    /// the columns of its model matrix, those with an estimate and those omitted as collinear; a
    /// test's result has none.
    /// Whether a call is one a plan applies row by row itself (section 3.7, "Columns and
    /// scalars"): a scalar function of `core`, `text` or `time` with a Rust body, written
    /// without a spread or a definition, that is not one of the functions that take a failed
    /// value; the rest are evaluated as the tree-walk evaluates them and stand in the plan as
    /// values.
    fn row_wise_candidate(&self, call: &Call) -> bool {
        let key = (call.package.clone(), call.name.clone());
        call.liftable
            && !call.implicit_receiver
            && call.spreads.is_empty()
            && call.definitions.is_empty()
            && !takes_failed(call)
            && !(call.package == "core" && call.name == "iterate")
            && self.zeff.and_then(|z| z.get(&key)).is_none()
            && self
                .bodies
                .get(&(call.package.clone(), call.name.clone(), call.on.clone()))
                .is_some()
    }

    /// An expression inside a frame method, compiled into a plan and evaluated (fused, unless
    /// the run says otherwise): the same bits and messages as the tree-walk gives.
    fn eval_fused(
        &mut self,
        expr: &Expr,
        printed: &mut String,
        messages: &mut Vec<Diagnostic>,
    ) -> Result<Value, Fail> {
        let mut plan = fused::Plan::new(self.script);
        self.build_into(expr, printed, &mut plan);
        self.evaluate_plan(&plan, printed, messages)
    }

    fn evaluate_plan(
        &mut self,
        plan: &fused::Plan,
        printed: &mut String,
        messages: &mut Vec<Diagnostic>,
    ) -> Result<Value, Fail> {
        let frame = self.receivers.last().map(|r| r.current().clone());
        let mut resources = fused::Resources {
            files: self.files,
            text: self.source.text(),
            frame,
            output: printed,
            random: &mut self.random,
            statement: self.statement,
            width: self.width,
        };
        fused::evaluate(plan, self.fusion, &mut resources, messages)
    }

    /// Append the nodes of `expr` to the plan, in the order the tree-walk evaluates them, the
    /// last node its root: an operator or a row-wise call over columns is a node of its own, an
    /// operator on two scalars is folded as it is met (so `&&` and `||` on a scalar left side
    /// still skip the right side), and anything else is evaluated now and stands as a value.
    /// `false` when the building stopped at an error, which the plan raises after the nodes
    /// before it have been evaluated, as the tree-walk would have.
    fn build_into(&mut self, expr: &Expr, printed: &mut String, plan: &mut fused::Plan) -> bool {
        match &expr.kind {
            ExprKind::Unary { op, operand } => {
                if !self.build_into(operand, printed, plan) {
                    return false;
                }
                let node = plan.root();
                let negation = *op == UnaryOp::Neg;
                let scalar = match &plan.nodes[node] {
                    fused::Node::Value(Value::Failed(failure)) => {
                        let error = self.failed_used(failure, operand.span, "in arithmetic");
                        plan.truncate(error);
                        return false;
                    }
                    fused::Node::Value(Value::Column(_)) => None,
                    fused::Node::Value(value) => Some(value.clone()),
                    _ => None,
                };
                match scalar {
                    None => {
                        plan.push(
                            fused::Node::Unary {
                                negation,
                                operand: node,
                                span: expr.span,
                            },
                            Vec::new(),
                        );
                        true
                    }
                    Some(value) => {
                        let folded = if negation {
                            operators::negate(&value)
                        } else {
                            operators::not(&value)
                        };
                        match folded {
                            Ok(v) => {
                                plan.push(fused::Node::Value(v), Vec::new());
                                true
                            }
                            Err(trouble) => {
                                plan.truncate(self.trouble(trouble, expr));
                                false
                            }
                        }
                    }
                }
            }
            ExprKind::Binary { op, lhs, rhs } => {
                let op = operator(*op);
                if !self.build_into(lhs, printed, plan) {
                    return false;
                }
                let left = plan.root();
                let left_value = match &plan.nodes[left] {
                    fused::Node::Value(v) => Some(v.clone()),
                    _ => None,
                };
                if let Some(Value::Failed(failure)) = &left_value {
                    let error = self.failed_used(failure, lhs.span, "in an expression");
                    plan.truncate(error);
                    return false;
                }
                if let Some(v) = &left_value
                    && !matches!(v, Value::Column(_))
                    && let Some(decided) = operators::decided_by_left(op, v)
                {
                    plan.push(fused::Node::Value(decided), Vec::new());
                    return true;
                }
                if !self.build_into(rhs, printed, plan) {
                    return false;
                }
                let right = plan.root();
                let right_value = match &plan.nodes[right] {
                    fused::Node::Value(v) => Some(v.clone()),
                    _ => None,
                };
                if let Some(Value::Failed(failure)) = &right_value {
                    let error = self.failed_used(failure, rhs.span, "in an expression");
                    plan.truncate(error);
                    return false;
                }
                let is_column = |v: &Option<Value>| matches!(v, Some(Value::Column(_)));
                match (left_value, right_value) {
                    (Some(l), Some(r))
                        if !is_column(&Some(l.clone())) && !is_column(&Some(r.clone())) =>
                    {
                        // A word compares with text by its spelling (a parameter `effect: d | g`).
                        let as_text = |v: Value| match v {
                            Value::Word(w) if op.is_comparison() => Value::Str(w),
                            other => other,
                        };
                        let (l, r) = (as_text(l), as_text(r));
                        match operators::binary(op, &l, &r) {
                            Ok((value, note)) => {
                                let messages = match note {
                                    Some(note) => vec![operators::warning_of(note, &value)],
                                    None => Vec::new(),
                                };
                                plan.push(fused::Node::Value(value), messages);
                                true
                            }
                            Err(trouble) => {
                                plan.truncate(self.trouble(trouble, expr));
                                false
                            }
                        }
                    }
                    _ => {
                        plan.push(
                            fused::Node::Binary {
                                op,
                                lhs: left,
                                rhs: right,
                                span: expr.span,
                            },
                            Vec::new(),
                        );
                        true
                    }
                }
            }
            ExprKind::Call(call) if self.row_wise_candidate(call) => {
                self.build_call(call, expr, printed, plan)
            }
            _ => {
                let mut messages = Vec::new();
                match self.eval(expr, printed, &mut messages) {
                    Ok(value) => {
                        plan.push(fused::Node::Value(value), messages);
                        true
                    }
                    Err(error) => {
                        plan.push(fused::Node::Value(Value::Nothing), messages);
                        plan.truncate(error);
                        false
                    }
                }
            }
        }
    }

    /// A scalar function's call in a plan: its arguments built as plans of their own in the
    /// order written; given a column, the call is a row-wise node over them; otherwise the
    /// arguments are evaluated and the call applied once, as any other call.
    fn build_call(
        &mut self,
        call: &Call,
        expr: &Expr,
        printed: &mut String,
        plan: &mut fused::Plan,
    ) -> bool {
        let mut built: Vec<(Slot, fused::Plan)> = Vec::new();
        let mut params: Vec<Option<usize>> = vec![None; call.args.len()];
        let mut rest: Vec<Option<usize>> = vec![None; call.rest.len()];
        for slot in &call.order {
            let arg = match slot {
                Slot::Param(i) => call.args[*i].as_ref(),
                Slot::Rest(i) => Some(&call.rest[*i]),
                Slot::Spread(_) | Slot::Definition(_) => None,
            };
            let Some(arg) = arg else {
                continue;
            };
            let mut sub = fused::Plan::new(self.script);
            let ok = self.build_into(arg, printed, &mut sub);
            if !ok {
                for (_, earlier) in built {
                    plan.absorb(earlier);
                }
                plan.absorb(sub);
                return false;
            }
            match slot {
                Slot::Param(i) => params[*i] = Some(built.len()),
                Slot::Rest(i) => rest[*i] = Some(built.len()),
                _ => {}
            }
            built.push((*slot, sub));
        }
        let value_of = |k: usize| -> Option<Value> {
            let sub = &built[k].1;
            match &sub.nodes[sub.root()] {
                fused::Node::Value(v) => Some(v.clone()),
                _ => None,
            }
        };
        let is_column = |k: usize| built[k].1.is_column(built[k].1.root());
        // A failed value is an argument only of the functions that look at it (section 3.7,
        // "Failed values"), and none of those is applied row by row.
        let spans: Vec<(Option<usize>, Span)> = params
            .iter()
            .enumerate()
            .map(|(i, k)| {
                (
                    *k,
                    call.args[i].as_ref().map_or(call.callee_span, |e| e.span),
                )
            })
            .chain(
                rest.iter()
                    .enumerate()
                    .map(|(i, k)| (*k, call.rest[i].span)),
            )
            .collect();
        for (k, span) in &spans {
            let Some(k) = k else { continue };
            let Some(value) = value_of(*k) else { continue };
            let failure = match &value {
                Value::Failed(failure) => Some((failure.clone(), "as an argument")),
                Value::List(items) => items.iter().find_map(|i| match i {
                    Value::Failed(f) => Some((f.clone(), "in a list given as an argument")),
                    _ => None,
                }),
                _ => None,
            };
            if let Some((failure, how)) = failure {
                let error = self.failed_used(&failure, *span, how);
                for (_, sub) in built {
                    plan.absorb(sub);
                }
                plan.truncate(error);
                return false;
            }
        }
        // A `Term` argument is checked against the result it is used with.
        if let Some(Some(first)) = params.first()
            && let Some(receiver) = value_of(*first)
        {
            for (i, k) in params.iter().enumerate().skip(1) {
                if let Some(k) = k
                    && let Some(Value::Term(name)) = value_of(*k)
                    && let Err(error) = self.check_term(call, &receiver, &name, spans[i].1)
                {
                    for (_, sub) in built {
                        plan.absorb(sub);
                    }
                    plan.truncate(error);
                    return false;
                }
            }
        }
        let column_given = call.liftable
            && (params
                .iter()
                .zip(&call.scalar_params)
                .any(|(k, scalar)| *scalar && k.is_some_and(is_column))
                || (call.rest_scalar && rest.iter().any(|k| k.is_some_and(is_column))));
        if call.lifted || column_given {
            let Some(body) =
                self.bodies
                    .get(&(call.package.clone(), call.name.clone(), call.on.clone()))
            else {
                for (_, sub) in built {
                    plan.absorb(sub);
                }
                plan.truncate(self.no_body(call));
                return false;
            };
            let body = *body;
            let mut roots: Vec<usize> = Vec::with_capacity(built.len());
            for (_, sub) in built {
                roots.push(plan.absorb(sub));
            }
            let node = fused::CallNode {
                body,
                args: params.iter().map(|k| k.map(|k| roots[k])).collect(),
                rest: rest
                    .iter()
                    .map(|k| roots[k.expect("every further value is built")])
                    .collect(),
                returns: call.returns.clone(),
                callee_span: call.callee_span,
                arg_spans: call
                    .args
                    .iter()
                    .map(|a| a.as_ref().map(|e| e.span))
                    .collect(),
                rest_spans: call.rest.iter().map(|e| e.span).collect(),
                function: call.name.clone(),
                param_names: call.signature.names.clone(),
                param_types: call.signature.types.clone(),
            };
            plan.push(fused::Node::Call(Box::new(node)), Vec::new());
            let _ = expr;
            return true;
        }
        // Not row by row: the arguments evaluated in the order written, then the call once.
        let mut messages: Vec<Diagnostic> = Vec::new();
        let mut values: Vec<Option<Value>> = vec![None; call.args.len()];
        let mut further: Vec<Value> = vec![Value::Nothing; call.rest.len()];
        for (k, (slot, sub)) in built.iter().enumerate() {
            match self.evaluate_plan(sub, printed, &mut messages) {
                Ok(value) => match slot {
                    Slot::Param(i) => values[*i] = Some(value),
                    Slot::Rest(i) => further[*i] = value,
                    _ => {}
                },
                Err(error) => {
                    let _ = k;
                    plan.push(fused::Node::Value(Value::Nothing), messages);
                    plan.truncate(error);
                    return false;
                }
            }
        }
        match self.apply_call(
            call,
            values,
            further,
            Vec::new(),
            Vec::new(),
            printed,
            &mut messages,
        ) {
            Ok(value) => {
                plan.push(fused::Node::Value(value), messages);
                true
            }
            Err(error) => {
                plan.push(fused::Node::Value(Value::Nothing), messages);
                plan.truncate(error);
                false
            }
        }
    }

    fn check_term(
        &self,
        call: &Call,
        receiver: &Value,
        name: &str,
        span: zeff_diagnostics::Span,
    ) -> Result<(), Fail> {
        // `posthoc` names a term of the model of an `anova` (`dose`, `dose:diet`), which is not a
        // column of a model matrix; it checks the name against that model itself (release
        // 0.7.0, step 19b).
        if call.package == "stats" && call.name == "posthoc" {
            return Ok(());
        }
        let terms: Vec<&str> = match receiver {
            Value::Fit(fit) => fit
                .terms
                .iter()
                .chain(fit.omitted.iter())
                .map(String::as_str)
                .collect(),
            Value::TestResult(test) => {
                // A row of the table read by its name (open decision #100): a term of a
                // factorial `anova`, a comparison of `posthoc` or an effect of `margins`, on
                // the methods that read one figure of a row; and, where the rows rest on
                // estimates (`posthoc`, `margins`), on the two that read a row's standard
                // error and its interval (release 0.9.0, step 13).
                let estimated = test.terms.iter().any(|row| row.estimate.is_some());
                let by_row = call.package == "results"
                    && (matches!(
                        call.name.as_str(),
                        "p_values" | "statistic" | "df" | "effect_size"
                    ) || (estimated && matches!(call.name.as_str(), "std_errors" | "ci")));
                if by_row && test.row(name).is_some() {
                    return Ok(());
                }
                let rows: Vec<&str> = test.terms.iter().map(|row| row.term.as_str()).collect();
                let listed = rows
                    .iter()
                    .map(|row| format!("`{row}`"))
                    .collect::<Vec<_>>()
                    .join(", ");
                let (message, label, help) = if test.terms.is_empty() {
                    (
                        format!("`{name}` names a term, but a test's result has no terms"),
                        "a TestResult has no terms",
                        "a test's result holds one statistic and one p-value. Ask for them without naming a term".to_string(),
                    )
                } else if by_row {
                    // After a question the list of rows is a sentence of its own.
                    let (near, the) = did_you_mean(name, rows.iter().copied())
                        .map_or((String::new(), "the"), |near| {
                            (format!("did you mean `{near}`? "), "The")
                        });
                    (
                        format!("`{name}` is not a row of this table"),
                        "unknown row",
                        format!(
                            "{near}{the} rows are {listed}. Without a name the method gives the figure of the whole test"
                        ),
                    )
                } else {
                    (
                        format!(
                            "`{name}` names a row, but `{}` reads no row of a test's result",
                            call.name
                        ),
                        "no row is taken here",
                        if estimated {
                            "`p_values`, `std_errors`, `ci`, `statistic`, `df` and `effect_size` read one row by its name. `estimates()` gives every row of the table as a frame".to_string()
                        } else {
                            "`p_values`, `statistic`, `df` and `effect_size` read one row by its name. `estimates()` gives every row of the table as a frame".to_string()
                        },
                    )
                };
                return Err(fail(
                    Diagnostic::error("Z0414", message)
                        .in_file(self.script)
                        .primary(span, label)
                        .help(help),
                ));
            }
            _ => return Ok(()),
        };
        if terms.contains(&name) {
            return Ok(());
        }
        let listed = terms
            .iter()
            .map(|t| format!("`{t}`"))
            .collect::<Vec<_>>()
            .join(", ");
        let d = Diagnostic::error("Z0414", format!("`{name}` is not a term of this fit"))
            .in_file(self.script)
            .primary(span, "unknown term");
        let d = match did_you_mean(name, terms.iter().copied()) {
            Some(near) => d.help(format!("did you mean `{near}`? the terms are {listed}")),
            None => d.help(format!("the terms are {listed}")),
        };
        Err(fail(d))
    }

    /// Z0207: an index outside the list, or NA.
    fn outside(&self, index: &Value, len: usize, span: zeff_diagnostics::Span) -> Fail {
        self.outside_of(index, len as i64, span)
    }

    /// [`Interpreter::outside`] for a count that a range may have and a list may not.
    fn outside_of(&self, index: &Value, len: i64, span: zeff_diagnostics::Span) -> Fail {
        let message = match index {
            Value::Na => "the index is NA".to_string(),
            other => format!("index {} is outside 1..{}", shown(other), len),
        };
        fail(
            Diagnostic::error("Z0207", message)
                .in_file(self.script)
                .primary(
                    span,
                    format!(
                        "the list has {} {}",
                        len,
                        if len == 1 { "item" } else { "items" }
                    ),
                )
                .help("positions count from 1 to the list's length"),
        )
    }

    /// An index that names no row of a column.
    fn outside_column(&self, index: &Value, len: usize, span: zeff_diagnostics::Span) -> Fail {
        let message = match index {
            Value::Na => "the index is NA".to_string(),
            other if len == 0 => format!("index {}, but the column has no row", shown(other)),
            other => format!("index {} is outside 1..{}", shown(other), len),
        };
        fail(
            Diagnostic::error("Z0207", message)
                .in_file(self.script)
                .primary(
                    span,
                    format!(
                        "the column has {} {}",
                        zeff_diagnostics::count(len as u64),
                        if len == 1 { "row" } else { "rows" }
                    ),
                )
                .help("positions count from 1 to the number of rows. `last(x)` is the value of the last row"),
        )
    }

    /// The error of an operator on two values (section 4.1), at the expression.
    fn trouble(&self, trouble: Trouble, expr: &Expr) -> Fail {
        fail(operators::trouble_diagnostic(
            trouble,
            self.script,
            expr.span,
        ))
    }

    /// The error of an operator applied row by row, at the expression.
    fn column_trouble(&self, trouble: ColumnTrouble, expr: &Expr) -> Fail {
        fail(operators::column_trouble_diagnostic(
            trouble,
            self.script,
            expr.span,
        ))
    }

    /// The steps of a formula's right side applied to a formula value: a term added, a term
    /// removed (by its written form; nothing removed is a note), the intercept switched.
    fn apply_steps(
        &self,
        value: &mut FormulaValue,
        steps: &[TermStep],
        at: &Expr,
        messages: &mut Vec<Diagnostic>,
    ) -> Result<(), Fail> {
        for step in steps {
            match step {
                TermStep::Add(term) => value.terms.extend(self.term_values(term, at, messages)?),
                // A name bound to a variable, to several or to terms takes each of them out.
                TermStep::Remove(term) if matches!(term.kind, TermKind::Bound(_)) => {
                    for taken in self.term_values(term, at, messages)? {
                        let variable = match &taken.kind {
                            zeff_core::value::TermKind::Var(name) => Some(name.as_str()),
                            _ => None,
                        };
                        if !value.less(&taken.text, variable) {
                            messages.push(Diagnostic::plain_note(format!(
                                "`- {}` removed nothing: the formula has no term `{}`",
                                taken.text, taken.text
                            )));
                        }
                    }
                }
                TermStep::Remove(term) => {
                    // A variable that is no written term may lie in a range: the range keeps
                    // its name and leaves it out when it meets the frame, and says then if
                    // it was not there.
                    if !value.less(&term.text, crate::formulas::variable_of(term)) {
                        messages.push(Diagnostic::plain_note(format!(
                            "`- {}` removed nothing: the formula has no term `{}`",
                            term.text, term.text
                        )));
                    }
                }
                TermStep::Intercept(on) => value.intercept = *on,
            }
        }
        Ok(())
    }

    /// A lowered term as the formula value keeps it.
    fn term_value(
        &self,
        term: &Term,
        at: &Expr,
        messages: &mut Vec<Diagnostic>,
    ) -> Result<TermValue, Fail> {
        let term = self.resolve_term(term, at, messages)?;
        crate::formulas::term_value(&term).map_err(|what| self.internal(at, &what))
    }

    /// The name of the parameter `expr` reads, where it is a variable of a project function
    /// declared optional, `y: Var?`, that the caller left out: it then holds nothing.
    fn left_out_variable(&self, expr: &Expr) -> Option<&str> {
        let ExprKind::Binding(id) = &expr.kind else {
            return None;
        };
        let binding = &self.program.bindings[*id];
        (binding.kind == BindingKind::Parameter
            && matches!(binding.ty, Ty::Var | Ty::Vars)
            && matches!(self.env.get(id), Some(Value::Na)))
        .then_some(binding.name.as_str())
    }

    /// Z0406 for a variable that was left out and is used where one is needed: `what` says
    /// who needs it.
    fn no_variable_given(&self, what: &str, left_out: &str, span: Span) -> Fail {
        fail(
            Diagnostic::error(
                "Z0406",
                format!("{what}, but `{left_out}` was left out of the call"),
            )
            .in_file(self.script)
            .primary(span, format!("`{left_out}` names no variable"))
            .help(format!(
                "`{left_out}` is an optional parameter. Ask before using it, as in `if is_missing({left_out}) {{ ... }}`, or take the `?` from its type so that every call names it"
            )),
        )
    }

    fn internal(&self, expr: &Expr, what: &str) -> Fail {
        fail(
            Diagnostic::error(
                "Z9001",
                format!("internal error: this is a bug in Zeff, not in your script ({what})"),
            )
            .in_file(self.script)
            .primary(expr.span, "here"),
        )
    }
}

/// The advice of W0102 where a set of variables made in the script has the name of a variable
/// of the frame (section 6, "Names inside a frame's methods"; open decision #323).
const SET_COMES_SECOND: &str = "rename the binding, or the variable with `rename`. A bare name is a variable of the frame first, and a set of variables made with `let` only where the frame has no variable of that name";

/// The IR's operator as the value rules know it.
/// The operator of `core` for a syntax operator; `..` and `:` never reach the interpreter.
/// A failed value is an argument only of the functions that look at it or skip it (section 3.7,
/// "Failed values"): `is`, `type_of` and `print`, and in a list `report` and `len`.
fn takes_failed(call: &Call) -> bool {
    matches!(
        (call.package.as_str(), call.name.as_str()),
        ("core", "is")
            | ("core", "type_of")
            | ("core", "print")
            | ("core", "len")
            | ("core", "n_missing")
            | ("publish", "report")
    )
}

/// What a bare name inside a frame method's argument names: a column of the receiver, or a
/// binding of the script, with the frame the name was looked up in.
enum Named<'e> {
    Column(zeff_columns::Column),
    Binding(zeff_ir::BindingId, Frame),
    /// A constant of `core`, as the call the checker made of it.
    Constant(&'e Expr),
}

/// A call of a function in Rust as a kept expression holds it. It applies row by row as the
/// checker marked it, or as the names turned out when a column of the frame shadows a binding
/// (section 3.7, "Name lookup"; W0102), which the checker cannot see, or when the call stands
/// in the body of a built-in written in Zeff and an argument of that built-in is a column.
fn kept_call(call: &Call, args: Vec<Option<ColumnExpr>>, rest: Vec<ColumnExpr>) -> ColumnExpr {
    let lifted = call.lifted
        || (call.liftable
            && (args
                .iter()
                .zip(&call.scalar_params)
                .any(|(a, scalar)| *scalar && a.as_ref().is_some_and(gives_column))
                || (call.rest_scalar && rest.iter().any(gives_column))));
    ColumnExpr::Call {
        package: call.package.clone(),
        name: call.name.clone(),
        args,
        rest,
        lifted,
        returns: call.returns.clone(),
    }
}

/// Whether a kept expression gives a column: it reads a variable of the frame, through the
/// operators and the calls that apply row by row.
fn gives_column(expr: &ColumnExpr) -> bool {
    match expr {
        ColumnExpr::Var(_) => true,
        ColumnExpr::Unary { operand, .. } => gives_column(operand),
        ColumnExpr::Binary { lhs, rhs, .. } => gives_column(lhs) || gives_column(rhs),
        ColumnExpr::Call { lifted, .. } => *lifted,
        _ => false,
    }
}

/// An expression's text with each binding that stands for a variable written as that variable,
/// word by word outside text literals, so that `log(v)` in a loop over variables reads
/// `log(wage)`. The variable is written as a script writes it, in backticks when it is not a
/// plain name (section 3.6).
fn rename_words(text: &str, renamed: &[(String, String)]) -> String {
    if renamed.is_empty() {
        return text.to_string();
    }
    let variable = |word: &str| {
        let (_, to) = renamed.iter().find(|(from, _)| from == word)?;
        let plain = to
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && to.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        Some(if plain { to.clone() } else { format!("`{to}`") })
    };
    let mut out = String::with_capacity(text.len());
    let mut word = String::new();
    // A word before a colon names an argument (`base: 2`), whatever else bears its name.
    let flush = |word: &mut String, out: &mut String, argument: bool| {
        match variable(word) {
            Some(to) if !argument => out.push_str(&to),
            _ => out.push_str(word),
        }
        word.clear();
    };
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c.is_alphanumeric() || c == '_' {
            word.push(c);
            continue;
        }
        flush(&mut word, &mut out, c == ':');
        match c {
            // A text literal is copied as it stands.
            '"' => {
                out.push(c);
                let mut escaped = false;
                for inner in chars.by_ref() {
                    out.push(inner);
                    if inner == '"' && !escaped {
                        break;
                    }
                    escaped = inner == '\\' && !escaped;
                }
            }
            // A name in backticks is one word.
            '`' => {
                let name: String = chars.by_ref().take_while(|inner| *inner != '`').collect();
                match variable(&name) {
                    Some(to) => out.push_str(&to),
                    None => {
                        out.push('`');
                        out.push_str(&name);
                        out.push('`');
                    }
                }
            }
            _ => out.push(c),
        }
    }
    flush(&mut word, &mut out, false);
    out
}

pub(crate) fn operator(op: BinaryOp) -> Op {
    match op {
        BinaryOp::Pow => Op::Pow,
        BinaryOp::Mul => Op::Mul,
        BinaryOp::Div => Op::Div,
        BinaryOp::Add => Op::Add,
        BinaryOp::Sub => Op::Sub,
        BinaryOp::Eq => Op::Eq,
        BinaryOp::Ne => Op::Ne,
        BinaryOp::Lt => Op::Lt,
        BinaryOp::Le => Op::Le,
        BinaryOp::Gt => Op::Gt,
        BinaryOp::Ge => Op::Ge,
        BinaryOp::And => Op::And,
        BinaryOp::Or => Op::Or,
        // The checker turns `..` into a Range node and refuses `:`.
        BinaryOp::Range | BinaryOp::Interact => Op::Eq,
    }
}

/// A value as one side of a row-wise operation.
fn operand(value: &Value) -> Operand<'_> {
    match value {
        Value::Column(c) => Operand::Column(c),
        other => Operand::Scalar(other),
    }
}

/// What a panic said, for the message.
fn panic_text(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        (*text).to_string()
    } else if let Some(text) = payload.downcast_ref::<String>() {
        text.clone()
    } else {
        "no further detail".to_string()
    }
}

/// The columns a body written in Zeff makes of its own from a parameter, by function: the
/// package, the function, the body's variable and the parameter it holds. A warning of the
/// body about rows with `NA` in that variable names the argument instead, as the script wrote
/// it (release 0.8.0, step 8o): `winsorize(wage)` skips rows with `NA` in `wage`, not in the
/// body's `value`.
const BODY_COLUMNS: &[(&str, &str, &str, &str)] = &[
    ("data", "winsorize", "value", "x"),
    ("data", "standardize", "value", "x"),
    ("data", "center", "value", "x"),
];

/// What one statement says several times in the same words, or step by step of one chain, is
/// said once with a count (release 0.8.0, step 20l).
///
/// W1006, "an observation drives a coefficient", is raised by every fit: three fits of the
/// same rows in one statement (the columns of a `report`, the passes of a loop) said it three
/// times word for word, the same row named in each. It is said once, "the same for 3 fits".
/// Two fits that name different rows differ in their words and are both said.
///
/// `append` notes what it added and which variables it filled; a chain of them,
/// `a.append(b).append(c)`, or a loop that stacks a frame in each pass, printed one note for
/// each step. The notes of a chain (each begins with the rows the one before it ended with)
/// become one: how many times, the rows added in all, below how many, and what was filled.
fn once_for_the_statement(messages: &mut Vec<Diagnostic>) {
    let mut at = 0;
    while at < messages.len() {
        if messages[at].code != "W1006" {
            at += 1;
            continue;
        }
        let mut times = 1u64;
        let mut later = at + 1;
        while later < messages.len() {
            if messages[later].code == "W1006"
                && messages[later].message == messages[at].message
                && messages[later].help == messages[at].help
                && messages[later].labels == messages[at].labels
                && messages[later].inside == messages[at].inside
            {
                messages.remove(later);
                times += 1;
            } else {
                later += 1;
            }
        }
        if times > 1 {
            messages[at].message.push_str(&format!(
                ", the same for {} fits",
                zeff_diagnostics::count(times)
            ));
        }
        at += 1;
    }
    let mut at = 0;
    while at < messages.len() {
        let Some((mut added, below, first)) = append_note(&messages[at]) else {
            at += 1;
            continue;
        };
        let mut filled: Vec<String> = first.into_iter().collect();
        let mut times = 1u64;
        let mut later = at + 1;
        while later < messages.len() {
            match append_note(&messages[later]) {
                // The next step of the chain: it adds below what this one ended with.
                Some((more, under, what))
                    if under == below + added && messages[later].inside == messages[at].inside =>
                {
                    added += more;
                    times += 1;
                    for part in what {
                        if !filled.contains(&part) {
                            filled.push(part);
                        }
                    }
                    messages.remove(later);
                }
                _ => later += 1,
            }
        }
        if times > 1 {
            let rows = |n: u64| {
                format!(
                    "{} {}",
                    zeff_diagnostics::count(n),
                    if n == 1 { "row" } else { "rows" }
                )
            };
            let mut note = format!(
                "append, {} times: {} added below {}",
                zeff_diagnostics::count(times),
                rows(added),
                rows(below)
            );
            for part in filled {
                note.push_str(". ");
                // A step after the first appends to what the steps before it made.
                note.push_str(&part.replace(" only in the frame,", " only in the frames above,"));
            }
            messages[at].message = note;
        }
        at += 1;
    }
}

/// The note of an `append` taken apart: the rows it added, the rows it added them below, and
/// what it says of the variables it filled. `None` for any other message.
fn append_note(message: &Diagnostic) -> Option<(u64, u64, Vec<String>)> {
    if message.severity != zeff_diagnostics::Severity::Note || !message.code.is_empty() {
        return None;
    }
    let said = message.message.strip_prefix("append: ")?;
    let (added, rest) = said.split_once(" added below ")?;
    let (below, filled) = match rest.split_once(". ") {
        Some((below, filled)) => (below, filled.split(". ").map(str::to_string).collect()),
        None => (rest, Vec::new()),
    };
    let rows = |text: &str| -> Option<u64> {
        let (number, word) = text.split_once(' ')?;
        if word != "row" && word != "rows" {
            return None;
        }
        number.replace(',', "").parse().ok()
    };
    Some((rows(added)?, rows(below)?, filled))
}

/// A note or a warning raised word for word in several passes of one loop, or for several
/// items of `map`, `filter` or `reduce`, is said once, with the count: a simulation of a
/// thousand passes that draws a sample in each prints one note, not a thousand (release 0.8.0,
/// step 8o), and one that takes a mean over a missing value prints one warning (open decision
/// #149; release 0.9.0, step 30). `made` is the number of passes or items, 0 where it is not
/// known; `what` names them. Two messages are the same when their kind, code, words, advice
/// and place are; the one kept stands where the first was raised. Never across statements:
/// this is called for the passes of one loop. W1006 has its own rule and its own words (one
/// for the fits of a statement, `once_for_the_statement`); errors end the loop.
/// Where a statement of the script stands.
fn statement_span(statement: &Statement) -> Span {
    match statement {
        Statement::Let { span, .. }
        | Statement::Print { span, .. }
        | Statement::Expr { span, .. }
        | Statement::For { span, .. }
        | Statement::Break { span }
        | Statement::Continue { span }
        | Statement::Return { span, .. } => *span,
    }
}

/// A pass of a recorded loop while it runs: its number, what the loop variable holds, where
/// its messages begin, and when it began.
#[derive(Debug)]
struct OpenPass {
    pass: u64,
    value: Option<Value>,
    from: usize,
    began: Option<i64>,
}

/// The type and dimensions of a value, as a pass keeps them before they are put in words.
#[derive(Debug, Clone, Copy)]
struct RawFacts {
    ty: &'static str,
    rows: Option<u64>,
    columns: Option<u64>,
    length: Option<u64>,
}

impl RawFacts {
    fn of(value: &Value) -> Option<RawFacts> {
        let (rows, columns, length) = match value {
            Value::Nothing => return None,
            Value::Frame(frame) => (
                Some(frame.table.rows() as u64),
                Some(frame.table.names().len() as u64),
                None,
            ),
            Value::Table(table) => (
                Some(table.rows.len() as u64),
                Some(table.columns.len() as u64),
                None,
            ),
            Value::Column(column) => (None, None, Some(column.len() as u64)),
            Value::List(items) => (None, None, Some(items.len() as u64)),
            Value::Record(fields) => (None, None, Some(fields.len() as u64)),
            _ => (None, None, None),
        };
        Some(RawFacts {
            ty: value.type_name(),
            rows,
            columns,
            length,
        })
    }
}

/// A `let` of a pass's body, as the pass keeps it.
#[derive(Debug)]
struct RawStep {
    line: u32,
    binding: zeff_ir::BindingId,
    facts: RawFacts,
}

/// A pass of a recorded loop as it is kept while the loop runs: nothing is put in words
/// until the loop ends, and then only for the passes the record keeps, so that a loop of a
/// million passes pays for little more than reading the clock.
#[derive(Debug)]
struct RawPass {
    pass: u64,
    value: Option<Value>,
    steps: Vec<RawStep>,
    given: Option<RawFacts>,
    state: Option<Vec<(String, crate::result_schema::json::Json)>>,
    done: Option<bool>,
    ended: &'static str,
    messages: Vec<crate::run_record::Message>,
    duration_us: Option<i64>,
}

impl RawPass {
    /// Whether a long loop keeps the pass among those between its first and its last: it
    /// failed, raised a warning or an error, or a step or its value kept no rows.
    fn found(&self) -> bool {
        self.ended == "failed"
            || self
                .messages
                .iter()
                .any(|message| message.severity != "note")
            || self.given.is_some_and(|facts| facts.rows == Some(0))
            || self.steps.iter().any(|step| step.facts.rows == Some(0))
    }
}

/// The passes of one loop as they are made, kept as [`crate::run_record::KEPT_FIRST`] says.
#[derive(Debug)]
struct LoopRecorder {
    kind: &'static str,
    line: u32,
    variable: Option<String>,
    start: Option<Vec<(String, crate::result_schema::json::Json)>>,
    passes: u64,
    first: Vec<RawPass>,
    found: Vec<RawPass>,
    last: std::collections::VecDeque<RawPass>,
}

impl LoopRecorder {
    fn new(
        kind: &'static str,
        line: u32,
        variable: Option<String>,
        start: Option<Vec<(String, crate::result_schema::json::Json)>>,
    ) -> LoopRecorder {
        LoopRecorder {
            kind,
            line,
            variable,
            start,
            passes: 0,
            first: Vec::new(),
            found: Vec::new(),
            last: std::collections::VecDeque::new(),
        }
    }

    fn push(&mut self, pass: RawPass) {
        use crate::run_record::{KEPT_FIRST, KEPT_FOUND, KEPT_LAST};
        self.passes += 1;
        if self.first.len() < KEPT_FIRST {
            self.first.push(pass);
            return;
        }
        self.last.push_back(pass);
        if self.last.len() > KEPT_LAST
            && let Some(between) = self.last.pop_front()
            && self.found.len() < KEPT_FOUND
            && between.found()
        {
            self.found.push(between);
        }
    }

    /// The loop's record, each pass kept put in words by `words`.
    fn finish(
        self,
        mut words: impl FnMut(RawPass) -> crate::run_record::PassRecord,
    ) -> crate::run_record::LoopRecord {
        crate::run_record::LoopRecord {
            kind: self.kind.to_string(),
            line: self.line,
            variable: self.variable,
            start: self.start,
            passes: self.passes,
            kept: self
                .first
                .into_iter()
                .chain(self.found)
                .chain(self.last)
                .map(&mut words)
                .collect(),
        }
    }
}

/// What a call of `iterate` was given, once read.
struct IterateParts {
    start: Vec<(String, Value)>,
    step: FunctionValue,
    done: Option<FunctionValue>,
    further: Vec<Option<Value>>,
    max: i64,
    keep: bool,
    names: Vec<String>,
    callee_span: Span,
    step_span: Span,
    done_span: Span,
}

fn once_for_the_passes(messages: &mut Vec<Diagnostic>, from: usize, made: usize, what: &str) {
    let repeated =
        |d: &Diagnostic| d.severity != zeff_diagnostics::Severity::Error && d.code != "W1006";
    let mut at = from;
    while at < messages.len() {
        if !repeated(&messages[at]) {
            at += 1;
            continue;
        }
        let mut times = 1usize;
        let mut later = at + 1;
        while later < messages.len() {
            if messages[later].severity == messages[at].severity
                && messages[later].code == messages[at].code
                && messages[later].message == messages[at].message
                && messages[later].help == messages[at].help
                && messages[later].labels == messages[at].labels
                && messages[later].inside == messages[at].inside
            {
                messages.remove(later);
                times += 1;
            } else {
                later += 1;
            }
        }
        // A note an inner loop already said once for each of its passes is, in an outer loop,
        // said in each pass of both: the counts multiply.
        let inner = crate::kinds::times_taken(&messages[at].message)
            .filter(|(_, said)| said.made > 0 && said.times == said.made && said.what == what)
            .map(|(before, said)| (before.len(), said.made));
        if times > 1
            && times == made
            && let Some((cut, each)) = inner
        {
            messages[at].message.truncate(cut);
            let all = each.saturating_mul(times as u64);
            messages[at]
                .message
                .push_str(&crate::kinds::times_said(all, all, what));
        } else if times > 1 {
            let said = crate::kinds::times_said(times as u64, made as u64, what);
            messages[at].message.push_str(&said);
        }
        at += 1;
    }
}

/// The variables a `by:` argument names.
fn by_names(value: &Value) -> Option<Vec<String>> {
    match value {
        Value::Var(name) => Some(vec![name.clone()]),
        Value::Vars(names) => Some(names.clone()),
        _ => None,
    }
}

/// One cell of a column as a value.
/// A reducer's W0201 as (variable, rows with NA, whether every row had NA): the forms of the
/// data package's `skipped`, `{n} rows with NA in {var} were skipped`, `1 row with NA in {var}
/// was skipped` and `all {n} rows have NA in {var}: the result is NA`.
fn na_warning_parts(message: &Diagnostic) -> Option<(String, u64, bool)> {
    if message.code != "W0201" {
        return None;
    }
    let text = message.message.as_str();
    let parse_count = |text: &str| -> Option<u64> { text.replace(',', "").parse().ok() };
    if let Some(rest) = text.strip_prefix("all ")
        && let Some((count, rest)) = rest.split_once(" rows have NA in ")
        && let Some((var, _)) = rest.split_once(':')
        && let Some(n) = parse_count(count)
    {
        return Some((var.to_string(), n, true));
    }
    if let Some((count, rest)) = text.split_once(" row")
        && let Some((_, rest)) = rest.split_once(" with NA in ")
        && let Some((var, _)) = rest.rsplit_once(" w")
        && let Some(n) = parse_count(count)
    {
        return Some((var.to_string(), n, false));
    }
    None
}

/// A reducer's W0201 from its parts, as `skipped` words it.
fn na_warning(var: &str, n: u64, all: bool) -> Diagnostic {
    let rows = format!(
        "{} {}",
        zeff_diagnostics::count(n),
        if n == 1 { "row" } else { "rows" }
    );
    Diagnostic::warning(
        "W0201",
        if all {
            // As `skipped` words it, the count always with `rows`.
            format!(
                "all {} rows have NA in {var}: the result is NA",
                zeff_diagnostics::count(n)
            )
        } else {
            format!(
                "{rows} with NA in {var} {} skipped",
                if n == 1 { "was" } else { "were" }
            )
        },
    )
}

/// The messages of one evaluation of a definition, with the rows that had `NA` in a variable
/// counted once: two reducers on one variable, as in `max(x) - min(x)`, skip the same rows of
/// the same group, so their two warnings are one, with the larger count where weights made
/// them differ. Every other message is kept as it came, and the order of first appearance holds.
fn once_per_variable(messages: Vec<Diagnostic>) -> Vec<Diagnostic> {
    let mut out: Vec<Diagnostic> = Vec::with_capacity(messages.len());
    // Where each variable's warning stands in `out`, with what it says.
    let mut seen: Vec<(String, usize, u64)> = Vec::new();
    for message in messages {
        match na_warning_parts(&message) {
            Some((var, n, all)) => match seen.iter_mut().find(|(v, _, _)| *v == var) {
                Some((_, at, largest)) => {
                    if n > *largest {
                        *largest = n;
                        out[*at] = na_warning(&var, n, all);
                    }
                }
                None => {
                    seen.push((var, out.len(), n));
                    out.push(message);
                }
            },
            None => out.push(message),
        }
    }
    out
}

/// The reducers' warnings of an `aggregate`, one definition's messages per inner list: within a
/// definition the rows with `NA` in a variable are summed over the groups; across definitions
/// one warning per variable is kept, the largest count, since the rows with `NA` in a variable
/// are the same rows whichever reducer skipped them (`summary` reports them once so); every
/// other message is kept once.
fn merge_na_warnings(per_definition: Vec<Vec<Diagnostic>>) -> Vec<Diagnostic> {
    let mut kept: Vec<(String, u64, bool)> = Vec::new();
    let mut others: Vec<Diagnostic> = Vec::new();
    for raw in per_definition {
        let mut summed: Vec<(String, u64, bool)> = Vec::new();
        for message in raw {
            match na_warning_parts(&message) {
                Some((var, n, all)) => match summed.iter_mut().find(|(v, _, _)| *v == var) {
                    Some(entry) => {
                        entry.1 += n;
                        entry.2 &= all;
                    }
                    None => summed.push((var, n, all)),
                },
                None => {
                    if !others
                        .iter()
                        .any(|m| m.code == message.code && m.message == message.message)
                    {
                        others.push(message);
                    }
                }
            }
        }
        for (var, n, all) in summed {
            match kept.iter_mut().find(|(v, _, _)| *v == var) {
                Some(entry) if entry.1 < n => *entry = (var, n, all),
                Some(_) => {}
                None => kept.push((var, n, all)),
            }
        }
    }
    let mut merged: Vec<Diagnostic> = kept
        .into_iter()
        .map(|(var, n, all)| na_warning(&var, n, all))
        .collect();
    merged.extend(others);
    merged
}

fn cell_value(column: &zeff_columns::Column, row: usize) -> Value {
    match column.get(row).unwrap_or(zeff_columns::Value::Na) {
        zeff_columns::Value::Na => Value::Na,
        zeff_columns::Value::Bool(b) => Value::Bool(b),
        zeff_columns::Value::Int(i) => Value::Int(i),
        zeff_columns::Value::Float(x) => Value::Float(x),
        zeff_columns::Value::Str(s) | zeff_columns::Value::Category(s) => Value::Str(s.to_string()),
        zeff_columns::Value::Date(days) => Value::Date(days),
        zeff_columns::Value::DateTime(micros) => Value::DateTime(micros),
        zeff_columns::Value::Opaque(_) => Value::Na,
    }
}

/// A parameter type that names one row's value, which a column may not stand in for in a
/// project function (section 3.7, "Columns and scalars").
/// `1 pass`, `12 passes`, with the thousands separator of section 3.8.
fn passes_text(n: i64) -> String {
    let count = zeff_diagnostics::count(n.max(0) as u64);
    if n == 1 {
        format!("{count} pass")
    } else {
        format!("{count} passes")
    }
}

/// A Z0203 raised by an `if` inside the body of a built-in written in Zeff names the built-in,
/// whose argument the condition is: "`assert` needs one Bool, but the condition is NA". And
/// a variable of the wrong type, refused by a function the body calls, is refused in the name
/// of the built-in the script called, where the variable is one the script itself gave:
/// "`mad` needs a Bool, Int or Float, but `industry` is Category", not "`median` needs ..."
/// (the known issue of 0.5.0, mended at release 0.10.0, step 33). `written` is the arguments
/// of the script's call as written.
fn named_after(mut d: Diagnostic, name: &str, written: &[&str]) -> Diagnostic {
    if d.code == "Z0401"
        && let Some((inner, rest)) = d
            .message
            .strip_prefix('`')
            .and_then(|m| m.split_once("` needs "))
        && let Some((_, after)) = rest.split_once(", but `")
        && let Some((variable, _)) = after.split_once('`')
        && inner != name
        && written
            .iter()
            .any(|w| *w == variable || w.trim_matches('`') == variable)
    {
        d.message = format!("`{name}` needs {rest}");
        return d;
    }
    if d.code == "Z0203"
        && let Some(rest) = d.message.strip_prefix("`if` needs one Bool, but ")
    {
        let what = rest.rsplit_once(" is ").map_or(rest, |(_, what)| what);
        d.message = format!("`{name}` needs one Bool, but the condition is {what}");
        d.help = vec![format!(
            "`{name}` takes one Bool. Test a value that may be missing with `is_missing` first, and reduce a column with `all` or `any`"
        )];
    }
    d
}

/// The withdrawals of a statement, resolved as it ends (open decision #130, option B): each mark
/// a call left (`CallContext::withdraw`) takes out the last note of the same words raised
/// before it since the statement began, and goes itself. Done here and not when the mark is
/// left, because the interpreter holds positions in the list while the statement runs; a mark
/// whose note an earlier statement printed finds nothing and goes alone.
fn withdraw_notes(from: usize, messages: &mut Vec<Diagnostic>) {
    use zeff_core::runtime::withdrawn;
    if from >= messages.len() || !messages[from..].iter().any(|m| withdrawn(m).is_some()) {
        return;
    }
    let raised = messages.split_off(from);
    let mut kept: Vec<Diagnostic> = Vec::with_capacity(raised.len());
    for message in raised {
        match withdrawn(&message) {
            Some(note) => {
                if let Some(at) = kept.iter().rposition(|k| {
                    k.code.is_empty()
                        && k.severity == zeff_diagnostics::Severity::Note
                        && k.message == note
                }) {
                    kept.remove(at);
                }
            }
            None => kept.push(message),
        }
    }
    messages.extend(kept);
}

/// A message raised inside the body of a built-in written in Zeff, placed at the call in the
/// script: the script's file, one label at the call, the text kept.
fn place_at_call(mut d: Diagnostic, script: &str, span: Span) -> Diagnostic {
    d.labels.clear();
    d.in_file(script).primary(span, "in this call")
}

/// Whether a declared type names `Float` where a value of it could hold a whole number.
fn names_a_float(ty: &Ty) -> bool {
    match ty {
        Ty::Float => true,
        Ty::Column(inner) | Ty::List(inner) => names_a_float(inner),
        Ty::Mapping(_, values) => names_a_float(values),
        Ty::Record(fields) => fields.iter().any(|(_, t)| names_a_float(t)),
        _ => false,
    }
}

/// A value as the declared type of a project function's parameter or result holds it
/// (Language Reference, section 3.7, "Conversions": Int to Float is implicit everywhere, exact
/// up to 2^53; open decision #347). An Int where a `Float` is declared becomes a Float, a
/// `Column<Int>` where a `Column<Float>` is declared the column `to(x, Float)` gives, and the
/// items of a list, the fields of a record type and the values of a mapping likewise. What the
/// value is decides, not what the checker knew of it, so a value typed only when the script
/// runs is changed too. Everything else is given back as it came.
fn as_declared(value: Value, ty: &Ty) -> Value {
    if !names_a_float(ty) {
        return value;
    }
    match (ty, value) {
        (Ty::Float, Value::Int(i)) => Value::Float(i as f64),
        (Ty::Column(_), Value::Column(column)) => {
            let floats: Option<Vec<Option<f64>>> = column
                .as_ints()
                .map(|ints| ints.map(|v| v.map(|i| i as f64)).collect());
            match floats {
                Some(floats) => Value::Column(zeff_columns::Column::floats(floats).0),
                None => Value::Column(column),
            }
        }
        (Ty::List(items), Value::List(values)) => {
            Value::List(values.into_iter().map(|v| as_declared(v, items)).collect())
        }
        (Ty::Record(fields), Value::Record(values)) => Value::Record(
            values
                .into_iter()
                .map(|(name, v)| match fields.iter().find(|(f, _)| *f == name) {
                    Some((_, t)) => {
                        let v = as_declared(v, t);
                        (name, v)
                    }
                    None => (name, v),
                })
                .collect(),
        ),
        (Ty::Mapping(_, values), Value::Mapping(pairs)) => Value::Mapping(
            pairs
                .into_iter()
                .map(|(k, v)| (k, as_declared(v, values)))
                .collect(),
        ),
        (_, value) => value,
    }
}

/// A list as the join of its items holds it (section 3.7, "Conversions"; open decision #440):
/// by the type the checker joined, where each Int of a `List<Float>` becomes a Float; and by
/// the values themselves where the checker had no type for an item, so that a list of a number
/// read from a record and a Float is a list of Floats too.
fn joined_as(list: Value, ty: &Ty) -> Value {
    match as_declared(list, ty) {
        Value::List(items) if names_no_type(ty) => {
            Value::List(zeff_core::collections::joined(items))
        }
        other => other,
    }
}

/// Whether a type leaves the type of an item open: the checker could not type it.
fn names_no_type(ty: &Ty) -> bool {
    match ty {
        Ty::Unknown | Ty::Any => true,
        Ty::List(inner) => names_no_type(inner),
        _ => false,
    }
}

/// Whether a value is what a declared type of a project function names, by what the value is
/// (Language Reference, section 5.3, "Types"; open decision #439): a number, text, a date, a
/// frame, a result of a kind, a column of a kind, a list of items of a type, a record with the
/// fields named, a mapping, a range, a function. An Int is a Float where one is declared, as a
/// `Column<Int>` is a `Column<Float>`; `NA` is of every type, and a `Failed` value stands
/// where the value it replaces would. `List`, `Column` and `Record` written alone take any
/// items, any column and any record, and the items of a list are read only as far as the type
/// names them. Of a type whose values the engine holds in several forms (a variable, a word,
/// a term, a type name) nothing is asked here: the checker has read those where they are
/// written.
fn is_of(value: &Value, ty: &Ty) -> bool {
    use zeff_columns::ColumnType;
    match (ty, value) {
        (_, Value::Na | Value::Failed(_)) => true,
        (Ty::Bool, value) => matches!(value, Value::Bool(_)),
        (Ty::Int, value) => matches!(value, Value::Int(_)),
        (Ty::Float, value) => matches!(value, Value::Int(_) | Value::Float(_)),
        (Ty::Str, value) => matches!(value, Value::Str(_)),
        (Ty::Date, value) => matches!(value, Value::Date(_)),
        (Ty::DateTime, value) => matches!(value, Value::DateTime(_)),
        (Ty::Frame, value) => matches!(value, Value::Frame(_)),
        (Ty::Table, value) => matches!(value, Value::Table(_)),
        (Ty::Plot, value) => matches!(value, Value::Plot(_)),
        (Ty::Distribution, value) => matches!(value, Value::Distribution(_)),
        (Ty::Formula, value) => matches!(value, Value::Formula(_)),
        (Ty::Dag, value) => matches!(value, Value::Dag(_)),
        (Ty::Range, value) => matches!(value, Value::Range(..)),
        (Ty::Result(None), value) => matches!(value, Value::Fit(_) | Value::TestResult(_)),
        (Ty::Result(Some(kind)), Value::Fit(fit)) => fit.kind == kind.name(),
        (Ty::Result(Some(kind)), Value::TestResult(_)) => kind.name() == "TestResult",
        (Ty::Result(Some(_)), _) => false,
        (Ty::Column(of), Value::Column(column)) => match (&**of, column.ty()) {
            (Ty::Bool, held) => held == ColumnType::Bool,
            (Ty::Int, held) => held == ColumnType::Int,
            (Ty::Float, held) => matches!(held, ColumnType::Int | ColumnType::Float),
            (Ty::Str, held) => held == ColumnType::Str,
            (Ty::Date, held) => held == ColumnType::Date,
            (Ty::DateTime, held) => held == ColumnType::DateTime,
            (Ty::Category, held) => held == ColumnType::Category,
            _ => true,
        },
        (Ty::Column(_), _) => false,
        (Ty::List(of), Value::List(items)) => {
            matches!(**of, Ty::Unknown | Ty::Any) || items.iter().all(|item| is_of(item, of))
        }
        // A range is the list of its items wherever a list is declared (section 3.7).
        (Ty::List(of), Value::Range(..)) => is_of(&Value::Int(0), of),
        (Ty::List(_), _) => false,
        (Ty::Mapping(keys, values), Value::Mapping(pairs)) => pairs
            .iter()
            .all(|(key, value)| is_of(key, keys) && is_of(value, values)),
        (Ty::Mapping(..), _) => false,
        (Ty::AnyRecord, value) => matches!(value, Value::Record(_)),
        (Ty::Record(fields), Value::Record(held)) => {
            fields.len() == held.len()
                && fields.iter().all(|(name, of)| {
                    held.iter()
                        .any(|(field, value)| field == name && is_of(value, of))
                })
        }
        (Ty::Record(_), _) => false,
        (Ty::Fn(..), value) => matches!(value, Value::Function(_)),
        (Ty::Union(options), value) => options.iter().any(|option| is_of(value, option)),
        _ => true,
    }
}

/// A project function's usage line, as the checker writes it in a message: each parameter
/// with its type, and `= …` where it may be left out.
fn usage_of(f: &zeff_ir::Function) -> String {
    let params: Vec<String> = f
        .params
        .iter()
        .map(|param| {
            if param.optional || param.default.is_some() {
                format!("{}: {} = …", param.name, param.ty)
            } else {
                format!("{}: {}", param.name, param.ty)
            }
        })
        .collect();
    format!("{}({})", f.name, params.join(", "))
}

fn scalar_parameter(ty: &zeff_ir::Ty) -> bool {
    use zeff_ir::Ty;
    matches!(
        ty,
        Ty::Bool | Ty::Int | Ty::Float | Ty::Str | Ty::Date | Ty::DateTime
    )
}

/// A type's name with its article: `an Int`, `a Float`.
fn with_article(name: &str) -> String {
    let article = if name.starts_with(['A', 'E', 'I', 'O', 'U']) {
        "an"
    } else {
        "a"
    };
    format!("{article} {name}")
}

fn plural_rows(n: usize) -> String {
    format!(
        "{} {}",
        zeff_diagnostics::count(n as u64),
        if n == 1 { "row" } else { "rows" }
    )
}

/// Whether a built-in function looks at a range as it is, and not at the list of its items.
fn keeps_a_range(package: &str, name: &str) -> bool {
    package == "core" && matches!(name, "len" | "type_of" | "is")
}

/// A range made the list of its items, in place; any other value is left.
fn list_a_range(value: &mut Value) {
    if matches!(value, Value::Range(..)) {
        *value = std::mem::replace(value, Value::Nothing).listed();
    }
}

/// How many items a range has: none when its ends are the wrong way round. The count is an
/// Int by the rule that makes a range.
fn range_count(from: i64, to: i64) -> i64 {
    if to < from { 0 } else { to - from + 1 }
}

fn shown(value: &Value) -> String {
    show(value).trim_end().to_string()
}

/// Whether the arguments' columns fit a form: a parameter the form reads as a column, or one
/// declared as a column (`x: Column<Float>`, `x: List | Column`), takes a column and no other
/// does; an argument left out fits any form.
fn columns_match(form: &BuiltinForm, values: &[Option<Value>]) -> bool {
    let params = &form.program.functions[form.function].params;
    values.iter().enumerate().all(|(i, value)| match value {
        None => true,
        Some(value) => {
            let given_column = matches!(value, Value::Column(_));
            let takes_column = params.get(i).is_some_and(|p| matches!(p.ty, Ty::Column(_)));
            given_column == takes_column
        }
    })
}

/// Whether the arguments fit a form's chosen types (open decision #68): a parameter declared
/// with several types takes the form whose type is the argument's, exactly when `exact`, else
/// one that accepts it (an Int for a Float); `NA` fits any, and a column fits by its values'
/// type where the form reads a scalar, by `Column<T>` where it is declared as one.
fn types_match(form: &BuiltinForm, values: &[Option<Value>], exact: bool) -> bool {
    form.chosen
        .iter()
        .zip(values)
        .all(|(chosen, value)| match (chosen, value) {
            (None, _) | (_, None) | (_, Some(Value::Na)) => true,
            (Some(ty), Some(value)) => {
                let given = match value {
                    Value::Column(c) => {
                        let items = Ty::parse(c.ty().name()).unwrap_or(Ty::Unknown);
                        if matches!(ty, Ty::Column(_)) {
                            Some(Ty::Column(Box::new(items)))
                        } else {
                            Some(items)
                        }
                    }
                    other => Ty::parse(&zeff_core::types::type_name(other)),
                };
                given.is_some_and(|given| {
                    if exact {
                        given == *ty
                    } else {
                        ty.accepts(&given)
                    }
                })
            }
        })
}

/// A sentence's first letter in a capital: the failure's own message opens a sentence.
fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or(String::new(), |first| {
        first.to_uppercase().chain(chars).collect()
    })
}
