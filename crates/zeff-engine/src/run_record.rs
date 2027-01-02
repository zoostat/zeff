//! The run record, version 1 (Engine and Project Specification, section 2, "Recorded runs",
//! and section 8.7, "Hashing"; `docs/spec/zeff_run_record.md`; open decisions #206, #134,
//! #229, #231 and #372; release 0.11.0, step 28). Every `zeff run` leaves one in the project,
//! `.zeff/runs/<id>/run.json`: what ran, on which engine, when, what it read and wrote with
//! the hash of each file, what it said, and each statement with its time.
//!
//! The record is one JSON document under a version number. Every member is always written:
//! one that a later command fills is empty until then, so that the form need not change when
//! that command comes. The times are facts of one run on one machine: no fingerprint holds
//! them, and nothing compares them.

use crate::bibliography::Cites;
use crate::fs::FileSystem;
use crate::interpreter::Said;
use crate::project::Project;
use crate::result_schema::json::Json;
use crate::run::{Outcome, RunOptions};
use crate::runs::{CallMade, FOLDER, day_and_time};
use std::collections::BTreeSet;
use std::path::Path;
use zeff_ir::walk::{Found, walk};
use zeff_ir::{ExprKind, Program};
use zeff_registry::Registry;

/// The version of the record's form.
pub const VERSION: i64 = 1;

/// The record's file, inside the folder that carries the run's name.
pub const FILE: &str = "run.json";

/// The members kept empty for commands that come later, each with what it holds until then:
/// the hash of the record before this one, a plan's stamp, the checksums an author declares
/// for the sources, a signature and the Git commit (open decision #134); stand-in data, an
/// anonymous package and a verifier's certificates (open decision #229, points 6, 9 and 10);
/// the external steps and the responses fetched (Engine and Project Specification, sections
/// 8.5 and 8.6).
pub const RESERVED: [(&str, Json); 10] = [
    ("previous", Json::Null),
    ("plan", Json::Null),
    ("declared", Json::Array(Vec::new())),
    ("signature", Json::Null),
    ("git", Json::Null),
    ("stand_ins", Json::Array(Vec::new())),
    ("anonymous", Json::Bool(false)),
    ("certificates", Json::Array(Vec::new())),
    ("external", Json::Array(Vec::new())),
    ("fetched", Json::Array(Vec::new())),
];

/// What a build says of itself, as `zeff version --verbose` prints it. The host hands it
/// over: the engine knows its own version alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Build {
    pub version: String,
    /// `official` or `source`.
    pub build: String,
    pub target: Option<String>,
    pub commit: Option<String>,
    pub toolchain: Option<String>,
    pub launcher: Option<String>,
}

impl Build {
    /// A build that says only its version and its kind.
    pub fn plain(build: &str) -> Build {
        Build {
            version: crate::VERSION.to_string(),
            build: build.to_string(),
            target: None,
            commit: None,
            toolchain: None,
            launcher: None,
        }
    }
}

/// How the run was asked for, where it bears on what the run gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    pub width: usize,
    pub deny_warnings: bool,
    pub memory: Option<u64>,
}

/// The seed in force from a statement on: given by `seed(n)`, or chosen by the engine at
/// the first draw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seed {
    pub statement: usize,
    pub seed: i64,
    pub chosen: bool,
}

/// A reading of the clock by `today()` or `now()` (W0703), with the value it gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockRead {
    pub statement: usize,
    pub function: String,
    pub value: String,
}

/// A message of the run: of the check, before any statement ran, or of a statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub statement: Option<usize>,
    pub file: Option<String>,
    pub line: Option<u32>,
    /// Empty for a note that has no code, which the record writes as null.
    pub code: String,
    pub severity: String,
    pub message: String,
    /// For a note of a step inside a project function, the function: the note is kept here
    /// and was not printed (open decision #284).
    pub inside: Option<String>,
}

/// A warning a pragma silenced, with the reason the pragma gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Silenced {
    pub code: String,
    pub file: String,
    pub line: u32,
    pub reason: String,
    pub message: String,
}

/// A file the run read: a file of the project by its path from the project folder, a file
/// of a data root by the path a script writes (`lfs:wages.parquet`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRead {
    pub path: String,
    /// `blake3:` and 64 hexadecimal digits: the bytes as they were when first read.
    pub hash: String,
    pub bytes: u64,
    /// The data root's name, for a file of one.
    pub root: Option<String>,
    /// Whether an `import` took it from a copy of the import cache and did not parse it.
    pub from_copy: bool,
    /// The run that wrote the file, by its name and its script (open decision #231, L10):
    /// the latest earlier run that is recorded as having written it, or this run where it
    /// wrote the file before reading it. This run's name is empty until the record is kept,
    /// as `id` is.
    pub written_by: Option<(String, String)>,
    /// Whether a data root's file was not the file the last run read (W0701; L12).
    pub changed: bool,
}

/// A file the run wrote, with the hash of the bytes last written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileWritten {
    pub path: String,
    pub hash: String,
    pub bytes: u64,
}

/// One change a script made to a file or a folder of the project (open decision #393, point
/// 3). A folder's path ends with `/`, and a folder has no hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    /// `move`, `copy`, `remove` or `make_folder`.
    pub what: String,
    /// The file or folder moved, copied, removed or made.
    pub path: String,
    /// Where a move or a copy put it.
    pub to: Option<String>,
    /// The hash of the file the change took away: the file removed, or the file a move or a
    /// copy replaced.
    pub before: Option<String>,
    /// The hash of the file a move or a copy put at `to`.
    pub after: Option<String>,
    /// Whether what the change took away or met was there before the run and was not of its
    /// making, so that a run from nothing does not meet it.
    pub earlier: bool,
}

/// The changes as a run from nothing would make them, which is how two runs are compared:
/// a removal of what was there before the run is left out, since such a run finds nothing
/// to remove, and a file replaced or a folder met that was there before the run is as one
/// that was not there.
pub fn from_nothing(changes: &[FileChange]) -> Vec<FileChange> {
    changes
        .iter()
        .filter(|change| !(change.earlier && change.what == "remove"))
        .map(|change| {
            let mut plain = change.clone();
            if plain.earlier {
                plain.before = None;
                plain.earlier = false;
            }
            plain
        })
        .collect()
}

/// One statement of the script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatementRecord {
    pub index: usize,
    pub line: u32,
    pub end_line: u32,
    pub ran: bool,
    pub failed: bool,
    /// The name a `let` binds.
    pub name: Option<String>,
    /// The type of its result and the result's dimensions.
    pub ty: Option<String>,
    pub rows: Option<u64>,
    pub columns: Option<u64>,
    pub length: Option<u64>,
    pub n: Option<u64>,
    /// When it began, `2026-12-19T14:03:22.123456` by the machine's clock, and how long it
    /// took in microseconds.
    pub began: Option<String>,
    pub duration_us: Option<i64>,
    /// Whether its result came from the result cache.
    pub cached: bool,
    /// The hash of its result, in the schema of results, and of what it printed.
    pub result: Option<String>,
    pub printed: Option<String>,
    /// Its identity: the key its result is kept under (C2 of open decision #175).
    pub key: Option<String>,
    /// The earlier statements whose bindings it reads.
    pub reads: Vec<usize>,
    /// The built-in functions it calls, with the options written, and the functions of the
    /// project it calls or names.
    pub calls: Vec<CallMade>,
    pub functions: Vec<String>,
    pub drew: bool,
    /// The loops it ran, each with its passes (C23 of open decision #175).
    pub loops: Vec<LoopRecord>,
}

/// The passes a loop keeps in full; beyond them a loop keeps the first [`KEPT_FIRST`], the
/// last [`KEPT_LAST`] and up to [`KEPT_FOUND`] of those between that failed, raised a
/// warning or kept no rows, so that a record is bounded however many passes a loop makes
/// (open decision #76: "a long `for` loop needs the inspector to fold"; #184).
pub const KEPT_FIRST: usize = 100;
pub const KEPT_LAST: usize = 100;
pub const KEPT_FOUND: usize = 100;

/// A loop a statement ran, with its passes as the loop inspector shows them (C23 of open
/// decision #175, as #383 leaves it; #76): a `for` written in the statement, `[for ...]`
/// among them, or a call of `iterate`. A loop that runs inside a pass of another, or inside a
/// function of the project, is part of that pass or of that call and is not listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopRecord {
    /// `for` or `iterate`.
    pub kind: String,
    /// The line it is written on.
    pub line: u32,
    /// The loop variable of a `for`.
    pub variable: Option<String>,
    /// The state `iterate` began from, field by field; none for a `for`.
    pub start: Option<Vec<(String, Json)>>,
    /// The passes it made.
    pub passes: u64,
    /// The passes kept, in order: every pass, or as [`KEPT_FIRST`] says.
    pub kept: Vec<PassRecord>,
}

/// One pass of a loop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassRecord {
    /// Its number, from 1.
    pub pass: u64,
    /// What the loop variable held, in a few words, as an error's chain gives it.
    pub value: Option<String>,
    /// Each `let` of the body that ran in the pass, with what it bound.
    pub steps: Vec<StepRecord>,
    /// The type and dimensions of the value the body gave, where it gave one.
    pub ty: Option<String>,
    pub rows: Option<u64>,
    pub columns: Option<u64>,
    pub length: Option<u64>,
    /// For `iterate`: the state the pass returned, field by field, and what `done` gave.
    pub state: Option<Vec<(String, Json)>>,
    pub done: Option<bool>,
    /// How it ended: `next`, `continue`, `break`, `return` or `failed`.
    pub ended: String,
    /// The messages it raised, and the error it failed on.
    pub messages: Vec<Message>,
    pub duration_us: Option<i64>,
}

/// A `let` of a loop's body, in one pass: the name, and the type and dimensions of the value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepRecord {
    pub line: u32,
    pub name: String,
    pub ty: String,
    pub rows: Option<u64>,
    pub columns: Option<u64>,
    pub length: Option<u64>,
}

/// A fitted model a `let` bound, with what later statements did with it: every built-in
/// function called by a statement that reads the binding (open decision #372: the checks
/// made on each fit are read from here).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FitRecord {
    pub statement: usize,
    pub name: String,
    pub ty: String,
    pub applied: Vec<(usize, CallMade)>,
}

/// One run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// The run's name, which is its folder's: `2026-12-19T14-03-22`. Given when it is kept.
    pub id: String,
    pub engine: Build,
    pub script: String,
    pub script_hash: String,
    /// The day and the time of day the run began, by the machine's clock.
    pub on: Option<String>,
    pub at: Option<String>,
    pub duration_us: Option<i64>,
    pub exit_code: i32,
    /// For a partial run, the statements it was asked to run, by index (C12 of open
    /// decision #175); none for a run of the whole script.
    pub asked: Option<Vec<usize>>,
    pub options: Options,
    pub seeds: Vec<Seed>,
    pub clock: Vec<ClockRead>,
    pub messages: Vec<Message>,
    pub silenced: Vec<Silenced>,
    pub read: Vec<FileRead>,
    pub wrote: Vec<FileWritten>,
    /// Each change the script made to the files and folders of the project, in the order
    /// made. Empty in a record made before release 0.12.0.
    pub changes: Vec<FileChange>,
    /// The scripts of the project in the order they run, as `run` of `zeff.toml` listed them
    /// when the run was made (open decision #395). Empty for a project that lists none, and
    /// its record then has no member `order`, as before release 0.12.0.
    pub order: Vec<String>,
    /// Every distinct call of a built-in function in the script and in the project's
    /// functions, for `zeff audit`.
    pub calls: Vec<CallMade>,
    /// What those calls rest on that `calls` does not say, for `zeff cite`: the datasets
    /// named and the options a page ties a work to.
    pub cites: Vec<Cites>,
    pub statements: Vec<StatementRecord>,
    pub fits: Vec<FitRecord>,
    /// The members of [`RESERVED`], by name, in its order.
    pub reserved: Vec<(String, Json)>,
    /// The most memory the program that made the run held at one moment, in bytes, from its
    /// start to the end of the run (open decision #229, point 2): what its own allocator
    /// counted, so without the files it mapped. `None` where the host did not count, as the
    /// engine in a browser and a run made inside another program do not. Like the times, it
    /// is a fact of one run on one machine: no hash holds it and nothing compares it.
    pub peak_memory_bytes: Option<u64>,
}

/// The member that holds the most memory the program that made the run held.
pub const PEAK_MEMORY: &str = "peak_memory_bytes";

/// The member that holds the order of the project's scripts, in the record of a project that
/// lists one.
pub const ORDER: &str = "order";

impl Record {
    /// The most memory the program that made the run held at one moment, in bytes.
    pub fn peak_memory(&self) -> Option<u64> {
        self.peak_memory_bytes
    }

    /// Keep the most memory the program held, which the host reads once the run is made.
    pub fn set_peak_memory(&mut self, bytes: u64) {
        self.peak_memory_bytes = Some(bytes);
    }
}

/// The hash with its algorithm's name, as every hash of a record is written.
pub fn named(hash: &str) -> String {
    format!("{}:{hash}", zeff_hash::ALGORITHM)
}

/// The hash of `bytes` as a record writes the hash of a file: `blake3:` and 64 hexadecimal
/// digits.
pub fn hash_of(bytes: &[u8]) -> String {
    named(&zeff_hash::hash_hex(bytes))
}

/// A clock's reading as a record writes a statement's beginning.
fn moment(micros: i64) -> String {
    let (day, time) = day_and_time(micros);
    format!("{day}T{time}.{:06}", micros.rem_euclid(1_000_000))
}

/// The built-in functions each statement of the script calls: for each statement, by its
/// place from 0, every distinct call written inside it, in order.
fn calls_by_statement(
    program: &Program,
    script: &str,
    registry: &Registry,
    graph: &crate::dependencies::Graph,
) -> Vec<Vec<CallMade>> {
    let mut found: Vec<BTreeSet<CallMade>> = vec![BTreeSet::new(); graph.statements.len()];
    let mut tell = |what: Found<'_>| {
        let Found::Expr(expr) = what else {
            return;
        };
        let ExprKind::Call(call) = &expr.kind else {
            return;
        };
        if let Some(at) = graph.statement_at(expr.span.start) {
            found[at].insert(crate::runs::call_made(call, registry));
        }
    };
    // A function the script itself defines is inside no statement, and is passed over.
    walk(program, script, true, &mut tell);
    found
        .into_iter()
        .map(|calls| calls.into_iter().collect())
        .collect()
}

impl Record {
    /// The record of the run of `text` as `script` that gave `outcome`.
    #[allow(clippy::too_many_arguments)]
    pub fn of(
        fs: &dyn FileSystem,
        project: &Project,
        script: &str,
        text: &str,
        outcome: &Outcome,
        options: &RunOptions,
        build: Build,
        registry: &Registry,
    ) -> Record {
        Record::with_facts(fs, project, script, text, outcome, options, build, registry).0
    }

    /// [`Record::of`], with what the run tells of each statement, which the record is made
    /// from: a host that also shows the statements, or keeps the run's output beside its
    /// record (`crate::run_output`), has them without checking the script again.
    #[allow(clippy::too_many_arguments)]
    pub fn with_facts(
        fs: &dyn FileSystem,
        project: &Project,
        script: &str,
        text: &str,
        outcome: &Outcome,
        options: &RunOptions,
        build: Build,
        registry: &Registry,
    ) -> (Record, Vec<crate::statements::StatementFacts>) {
        let checked = crate::run::check_in_project(fs, project, script, text, registry);
        let program = &checked.checked.program;
        let output = &outcome.output;
        let facts = crate::statements::statement_facts(program, script, text, registry, output);
        let graph = crate::dependencies::graph_in(program, script, Some(registry));
        let calls = calls_by_statement(program, script, registry, &graph);
        let (on, at) = match output.began {
            Some(micros) => {
                let (day, time) = day_and_time(micros);
                (Some(day), Some(time))
            }
            None => (None, None),
        };
        let mut messages: Vec<Message> = output
            .checked
            .iter()
            .map(|said| message(None, said))
            .collect();
        let mut seeds = Vec::new();
        let mut clock = Vec::new();
        let mut in_force: Option<(i64, bool)> = None;
        let mut statements = Vec::with_capacity(facts.len());
        for (at, fact) in facts.iter().enumerate() {
            let ran = output.statements.get(at).filter(|ran| !ran.skipped);
            if let Some(ran) = ran {
                for said in &ran.said {
                    let mut kept = message(Some(fact.index), said);
                    kept.line = Some(fact.line);
                    messages.push(kept);
                }
                // Each reading as the script was given it, and not as its note tells: a
                // note may be silenced by a pragma, or said once for the passes of a loop.
                clock.extend(ran.clock.iter().map(|(function, value)| ClockRead {
                    statement: fact.index,
                    function: function.clone(),
                    value: value.clone(),
                }));
                // The seed where a statement sets it, and where the engine chose one.
                if let Some((seed, chosen)) = ran.seed
                    && (fact.seeds || ran.seed != in_force)
                {
                    seeds.push(Seed {
                        statement: fact.index,
                        seed,
                        chosen,
                    });
                }
                in_force = ran.seed;
            }
            let result = fact.result.as_ref();
            statements.push(StatementRecord {
                index: fact.index,
                line: fact.line,
                end_line: fact.end_line,
                ran: fact.ran,
                failed: fact.error.is_some(),
                name: fact.name.clone(),
                ty: result.map(|facts| facts.ty.clone()),
                rows: result.and_then(|facts| facts.rows),
                columns: result.and_then(|facts| facts.columns),
                length: result.and_then(|facts| facts.length),
                n: result.and_then(|facts| facts.n),
                began: ran.and_then(|ran| ran.began).map(moment),
                duration_us: ran.and_then(|ran| ran.took),
                cached: ran.is_some_and(|ran| ran.cached),
                result: ran.and_then(|ran| ran.hash.as_deref()).map(named),
                printed: (!fact.stdout.is_empty())
                    .then(|| named(&zeff_hash::hash_hex(fact.stdout.as_bytes()))),
                key: fact.key.clone(),
                reads: fact.reads.clone(),
                calls: calls.get(at).cloned().unwrap_or_default(),
                functions: fact.calls.clone(),
                drew: fact.drew,
                loops: ran.map_or_else(Vec::new, |ran| ran.loops.clone()),
            });
        }
        let fits = statements
            .iter()
            .filter(|statement| statement.ran && !statement.failed)
            .filter_map(|statement| {
                let name = statement.name.clone()?;
                let ty = statement.ty.clone().filter(|ty| ty.ends_with("Fit"))?;
                let applied = statements
                    .iter()
                    .filter(|later| later.ran && later.reads.contains(&statement.index))
                    .flat_map(|later| later.calls.iter().map(|call| (later.index, call.clone())))
                    .collect();
                Some(FitRecord {
                    statement: statement.index,
                    name,
                    ty,
                    applied,
                })
            })
            .collect();
        let mut read: Vec<FileRead> = output
            .files_read
            .iter()
            .map(|path| {
                let (hash, bytes) = output.hashes_read.get(path).cloned().unwrap_or_default();
                FileRead {
                    path: path.clone(),
                    hash: named(&hash),
                    bytes,
                    root: None,
                    from_copy: output.imports_from_copies.contains(path),
                    written_by: if output.read_own.contains(path) {
                        Some((String::new(), script.to_string()))
                    } else {
                        output.written_by.get(path).cloned()
                    },
                    changed: false,
                }
            })
            .collect();
        read.extend(
            output
                .roots_read
                .iter()
                .map(|(path, hash, bytes)| FileRead {
                    path: path.clone(),
                    hash: named(hash),
                    bytes: *bytes,
                    root: path.split_once(':').map(|(root, _)| root.to_string()),
                    from_copy: output.imports_from_copies.contains(path),
                    written_by: None,
                    changed: output.roots_changed.contains(path),
                }),
        );
        let wrote = output
            .files_written
            .iter()
            .map(|path| {
                let (hash, bytes) = output.hashes_written.get(path).cloned().unwrap_or_default();
                FileWritten {
                    path: path.clone(),
                    hash: named(&hash),
                    bytes,
                }
            })
            .collect();
        // What each statement is on its own, for the output of the run: the question of
        // whether a result still stands is answered from it (`crate::standing`).
        let mut facts = facts;
        let owns = crate::standing::owns(program, script, text, &checked.module_sources);
        let sources = crate::standing::sources(script, text, &checked.module_sources);
        for (fact, own) in facts.iter_mut().zip(owns) {
            fact.own = own;
            fact.sources = Some(sources.clone());
        }
        let record = Record {
            id: String::new(),
            engine: build,
            script: script.to_string(),
            script_hash: named(&zeff_hash::hash_hex(text.as_bytes())),
            on,
            at,
            duration_us: output.took,
            exit_code: outcome.exit_code,
            asked: output.asked.clone(),
            options: Options {
                width: options.width,
                deny_warnings: options.deny_warnings,
                memory: options.memory,
            },
            seeds,
            clock,
            messages,
            silenced: output
                .allowed
                .iter()
                .map(|allowed| Silenced {
                    code: allowed.code.clone(),
                    file: allowed.file.clone(),
                    line: allowed.line,
                    reason: allowed.reason.clone(),
                    message: allowed.message.clone(),
                })
                .collect(),
            read,
            wrote,
            changes: output
                .changes
                .iter()
                .map(|change| FileChange {
                    what: change.what.to_string(),
                    path: change.path.clone(),
                    to: change.to.clone(),
                    before: change.before.as_deref().map(named),
                    after: change.after.as_deref().map(named),
                    earlier: change.earlier,
                })
                .collect(),
            order: project.manifest.run.clone(),
            calls: crate::runs::calls_of(program, script, registry),
            cites: crate::bibliography::cites_of(program, script, registry),
            statements,
            fits,
            reserved: RESERVED
                .iter()
                .map(|(name, empty)| (name.to_string(), empty.clone()))
                .collect(),
            peak_memory_bytes: None,
        };
        (record, facts)
    }

    /// The run in a few words, as a message names it.
    pub fn described(&self) -> String {
        match (&self.on, &self.at) {
            (Some(on), Some(at)) => format!("the run of `{}` on {on} at {at}", self.script),
            _ => format!("an undated run of `{}`", self.script),
        }
    }

    /// The record as its file holds it.
    pub fn text(&self) -> String {
        self.json().write()
    }

    pub fn json(&self) -> Json {
        let mut members = vec![
            ("zeff_run", Json::int(VERSION)),
            ("id", Json::text(&self.id)),
            (
                "engine",
                Json::object(vec![
                    ("version", Json::text(&self.engine.version)),
                    ("build", Json::text(&self.engine.build)),
                    ("target", Json::optional_text(self.engine.target.as_deref())),
                    ("commit", Json::optional_text(self.engine.commit.as_deref())),
                    (
                        "toolchain",
                        Json::optional_text(self.engine.toolchain.as_deref()),
                    ),
                    (
                        "launcher",
                        Json::optional_text(self.engine.launcher.as_deref()),
                    ),
                ]),
            ),
            ("script", Json::text(&self.script)),
            ("script_hash", Json::text(&self.script_hash)),
            ("on", Json::optional_text(self.on.as_deref())),
            ("at", Json::optional_text(self.at.as_deref())),
            ("duration_us", optional_int(self.duration_us)),
            ("exit_code", Json::int(i64::from(self.exit_code))),
            (
                "asked",
                self.asked.as_ref().map_or(Json::Null, |asked| {
                    Json::Array(asked.iter().map(|at| Json::count(*at)).collect())
                }),
            ),
            (
                "options",
                Json::object(vec![
                    ("width", Json::count(self.options.width)),
                    ("deny_warnings", Json::Bool(self.options.deny_warnings)),
                    ("memory", optional_count(self.options.memory)),
                ]),
            ),
            (
                "seeds",
                Json::Array(
                    self.seeds
                        .iter()
                        .map(|seed| {
                            Json::object(vec![
                                ("statement", Json::count(seed.statement)),
                                ("seed", Json::int(seed.seed)),
                                ("chosen", Json::Bool(seed.chosen)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "clock",
                Json::Array(
                    self.clock
                        .iter()
                        .map(|read| {
                            Json::object(vec![
                                ("statement", Json::count(read.statement)),
                                ("function", Json::text(&read.function)),
                                ("value", Json::text(&read.value)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "messages",
                Json::Array(
                    self.messages
                        .iter()
                        .map(|message| {
                            Json::object(vec![
                                (
                                    "statement",
                                    message.statement.map_or(Json::Null, Json::count),
                                ),
                                ("file", Json::optional_text(message.file.as_deref())),
                                ("line", optional_int(message.line.map(i64::from))),
                                (
                                    "code",
                                    Json::optional_text(
                                        (!message.code.is_empty()).then_some(&*message.code),
                                    ),
                                ),
                                ("severity", Json::text(&message.severity)),
                                ("message", Json::text(&message.message)),
                                ("inside", Json::optional_text(message.inside.as_deref())),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "silenced",
                Json::Array(
                    self.silenced
                        .iter()
                        .map(|silenced| {
                            Json::object(vec![
                                ("code", Json::text(&silenced.code)),
                                ("file", Json::text(&silenced.file)),
                                ("line", Json::int(i64::from(silenced.line))),
                                ("reason", Json::text(&silenced.reason)),
                                ("message", Json::text(&silenced.message)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "read",
                Json::Array(
                    self.read
                        .iter()
                        .map(|file| {
                            Json::object(vec![
                                ("path", Json::text(&file.path)),
                                ("hash", Json::text(&file.hash)),
                                ("bytes", optional_count(Some(file.bytes))),
                                ("root", Json::optional_text(file.root.as_deref())),
                                ("from_copy", Json::Bool(file.from_copy)),
                                (
                                    "written_by",
                                    file.written_by
                                        .as_ref()
                                        .map_or(Json::Null, |(run, script)| {
                                            Json::object(vec![
                                                ("run", Json::text(run)),
                                                ("script", Json::text(script)),
                                            ])
                                        }),
                                ),
                                ("changed", Json::Bool(file.changed)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "wrote",
                Json::Array(
                    self.wrote
                        .iter()
                        .map(|file| {
                            Json::object(vec![
                                ("path", Json::text(&file.path)),
                                ("hash", Json::text(&file.hash)),
                                ("bytes", optional_count(Some(file.bytes))),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "changes",
                Json::Array(
                    self.changes
                        .iter()
                        .map(|change| {
                            Json::object(vec![
                                ("what", Json::text(&change.what)),
                                ("path", Json::text(&change.path)),
                                ("to", Json::optional_text(change.to.as_deref())),
                                ("before", Json::optional_text(change.before.as_deref())),
                                ("after", Json::optional_text(change.after.as_deref())),
                                ("earlier", Json::Bool(change.earlier)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "calls",
                Json::Array(self.calls.iter().map(call_json).collect()),
            ),
            (
                "cites",
                Json::Array(self.cites.iter().map(cites_json).collect()),
            ),
            (
                "statements",
                Json::Array(
                    self.statements
                        .iter()
                        .map(|statement| {
                            Json::object(vec![
                                ("index", Json::count(statement.index)),
                                ("line", Json::int(i64::from(statement.line))),
                                ("end_line", Json::int(i64::from(statement.end_line))),
                                ("ran", Json::Bool(statement.ran)),
                                ("failed", Json::Bool(statement.failed)),
                                ("name", Json::optional_text(statement.name.as_deref())),
                                ("type", Json::optional_text(statement.ty.as_deref())),
                                ("rows", optional_count(statement.rows)),
                                ("columns", optional_count(statement.columns)),
                                ("length", optional_count(statement.length)),
                                ("n", optional_count(statement.n)),
                                ("began", Json::optional_text(statement.began.as_deref())),
                                ("duration_us", optional_int(statement.duration_us)),
                                ("cached", Json::Bool(statement.cached)),
                                ("result", Json::optional_text(statement.result.as_deref())),
                                ("printed", Json::optional_text(statement.printed.as_deref())),
                                ("key", Json::optional_text(statement.key.as_deref())),
                                (
                                    "reads",
                                    Json::Array(
                                        statement.reads.iter().map(|at| Json::count(*at)).collect(),
                                    ),
                                ),
                                (
                                    "calls",
                                    Json::Array(statement.calls.iter().map(call_json).collect()),
                                ),
                                ("functions", Json::texts(&statement.functions)),
                                ("drew", Json::Bool(statement.drew)),
                                (
                                    "loops",
                                    Json::Array(statement.loops.iter().map(loop_json).collect()),
                                ),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "fits",
                Json::Array(
                    self.fits
                        .iter()
                        .map(|fit| {
                            Json::object(vec![
                                ("statement", Json::count(fit.statement)),
                                ("name", Json::text(&fit.name)),
                                ("type", Json::text(&fit.ty)),
                                (
                                    "applied",
                                    Json::Array(
                                        fit.applied
                                            .iter()
                                            .map(|(statement, call)| {
                                                Json::object(vec![
                                                    ("statement", Json::count(*statement)),
                                                    ("function", Json::text(&call.function)),
                                                    ("package", Json::text(&call.package)),
                                                    ("options", Json::texts(&call.options)),
                                                ])
                                            })
                                            .collect(),
                                    ),
                                ),
                            ])
                        })
                        .collect(),
                ),
            ),
        ];
        // The order of the project's scripts, where the project lists one.
        if !self.order.is_empty() {
            members.push((
                ORDER,
                Json::Array(self.order.iter().map(Json::text).collect()),
            ));
        }
        for (name, value) in &self.reserved {
            members.push((name.as_str(), value.clone()));
        }
        members.push((
            PEAK_MEMORY,
            self.peak_memory_bytes.map_or(Json::Null, |bytes| {
                Json::int(i64::try_from(bytes).unwrap_or(i64::MAX))
            }),
        ));
        Json::object(members)
    }

    /// The record `text` holds; `None` for a text that is not a record of this version. A
    /// member this engine does not know is passed over, so that a record a later engine
    /// wrote with more in it is still read.
    pub fn read(text: &str) -> Option<Record> {
        let json = Json::parse(text)?;
        if json.get("zeff_run")?.as_int()? != VERSION {
            return None;
        }
        let engine = json.get("engine")?;
        let options = json.get("options")?;
        Some(Record {
            id: text_at(&json, "id")?,
            engine: Build {
                version: text_at(engine, "version")?,
                build: text_at(engine, "build")?,
                target: optional_text_at(engine, "target")?,
                commit: optional_text_at(engine, "commit")?,
                toolchain: optional_text_at(engine, "toolchain")?,
                launcher: optional_text_at(engine, "launcher")?,
            },
            script: text_at(&json, "script")?,
            script_hash: text_at(&json, "script_hash")?,
            on: optional_text_at(&json, "on")?,
            at: optional_text_at(&json, "at")?,
            duration_us: optional_int_at(&json, "duration_us")?,
            exit_code: i32::try_from(json.get("exit_code")?.as_int()?).ok()?,
            asked: match json.get("asked")? {
                Json::Null => None,
                _ => Some(list_at(&json, "asked", Json::as_count)?),
            },
            options: Options {
                width: options.get("width")?.as_count()?,
                deny_warnings: options.get("deny_warnings")?.as_bool()?,
                memory: optional_count_at(options, "memory")?,
            },
            seeds: list_at(&json, "seeds", |seed| {
                Some(Seed {
                    statement: seed.get("statement")?.as_count()?,
                    seed: seed.get("seed")?.as_int()?,
                    chosen: seed.get("chosen")?.as_bool()?,
                })
            })?,
            clock: list_at(&json, "clock", |read| {
                Some(ClockRead {
                    statement: read.get("statement")?.as_count()?,
                    function: text_at(read, "function")?,
                    value: text_at(read, "value")?,
                })
            })?,
            messages: list_at(&json, "messages", |message| {
                Some(Message {
                    statement: match message.get("statement")? {
                        Json::Null => None,
                        at => Some(at.as_count()?),
                    },
                    file: optional_text_at(message, "file")?,
                    line: match optional_int_at(message, "line")? {
                        Some(line) => Some(u32::try_from(line).ok()?),
                        None => None,
                    },
                    code: optional_text_at(message, "code")?.unwrap_or_default(),
                    severity: text_at(message, "severity")?,
                    message: text_at(message, "message")?,
                    inside: inside_at(message)?,
                })
            })?,
            silenced: list_at(&json, "silenced", |silenced| {
                Some(Silenced {
                    code: text_at(silenced, "code")?,
                    file: text_at(silenced, "file")?,
                    line: u32::try_from(silenced.get("line")?.as_int()?).ok()?,
                    reason: text_at(silenced, "reason")?,
                    message: text_at(silenced, "message")?,
                })
            })?,
            read: list_at(&json, "read", |file| {
                Some(FileRead {
                    path: text_at(file, "path")?,
                    hash: text_at(file, "hash")?,
                    bytes: optional_count_at(file, "bytes")??,
                    root: optional_text_at(file, "root")?,
                    from_copy: file.get("from_copy")?.as_bool()?,
                    written_by: match file.get("written_by")? {
                        Json::Null => None,
                        by => Some((text_at(by, "run")?, text_at(by, "script")?)),
                    },
                    changed: file.get("changed")?.as_bool()?,
                })
            })?,
            wrote: list_at(&json, "wrote", |file| {
                Some(FileWritten {
                    path: text_at(file, "path")?,
                    hash: text_at(file, "hash")?,
                    bytes: optional_count_at(file, "bytes")??,
                })
            })?,
            // Not in a record made before release 0.12.0, step 13b.
            changes: match json.get("changes") {
                Some(_) => list_at(&json, "changes", |change| {
                    Some(FileChange {
                        what: text_at(change, "what")?,
                        path: text_at(change, "path")?,
                        to: optional_text_at(change, "to")?,
                        before: optional_text_at(change, "before")?,
                        after: optional_text_at(change, "after")?,
                        earlier: change.get("earlier")?.as_bool()?,
                    })
                })?,
                None => Vec::new(),
            },
            // Only in the record of a project that lists its scripts in their order.
            order: match json.get(ORDER) {
                Some(_) => list_at(&json, ORDER, |script| script.as_str().map(str::to_string))?,
                None => Vec::new(),
            },
            calls: list_at(&json, "calls", call_read)?,
            // Not in a record made before release 0.11.0, step 35.
            cites: match json.get("cites") {
                Some(_) => list_at(&json, "cites", cites_read)?,
                None => Vec::new(),
            },
            statements: list_at(&json, "statements", |statement| {
                Some(StatementRecord {
                    index: statement.get("index")?.as_count()?,
                    line: u32::try_from(statement.get("line")?.as_int()?).ok()?,
                    end_line: u32::try_from(statement.get("end_line")?.as_int()?).ok()?,
                    ran: statement.get("ran")?.as_bool()?,
                    failed: statement.get("failed")?.as_bool()?,
                    name: optional_text_at(statement, "name")?,
                    ty: optional_text_at(statement, "type")?,
                    rows: optional_count_at(statement, "rows")?,
                    columns: optional_count_at(statement, "columns")?,
                    length: optional_count_at(statement, "length")?,
                    n: optional_count_at(statement, "n")?,
                    began: optional_text_at(statement, "began")?,
                    duration_us: optional_int_at(statement, "duration_us")?,
                    cached: statement.get("cached")?.as_bool()?,
                    result: optional_text_at(statement, "result")?,
                    printed: optional_text_at(statement, "printed")?,
                    // A member added to version 1: a record written before it has none.
                    key: statement
                        .get("key")
                        .and_then(Json::as_str)
                        .map(str::to_string),
                    reads: list_at(statement, "reads", Json::as_count)?,
                    calls: list_at(statement, "calls", call_read)?,
                    functions: list_at(statement, "functions", |name| {
                        name.as_str().map(str::to_string)
                    })?,
                    drew: statement.get("drew")?.as_bool()?,
                    loops: list_at(statement, "loops", loop_read)?,
                })
            })?,
            fits: list_at(&json, "fits", |fit| {
                Some(FitRecord {
                    statement: fit.get("statement")?.as_count()?,
                    name: text_at(fit, "name")?,
                    ty: text_at(fit, "type")?,
                    applied: list_at(fit, "applied", |applied| {
                        Some((applied.get("statement")?.as_count()?, call_read(applied)?))
                    })?,
                })
            })?,
            reserved: RESERVED
                .iter()
                .map(|(name, _)| Some((name.to_string(), json.get(name)?.clone())))
                .collect::<Option<Vec<_>>>()?,
            peak_memory_bytes: match json.get(PEAK_MEMORY)? {
                Json::Null => None,
                bytes => Some(bytes.as_count()? as u64),
            },
        })
    }
}

fn fields_json(fields: Option<&Vec<(String, Json)>>) -> Json {
    match fields {
        None => Json::Null,
        Some(fields) => Json::Array(
            fields
                .iter()
                .map(|(name, value)| {
                    Json::object(vec![("name", Json::text(name)), ("value", value.clone())])
                })
                .collect(),
        ),
    }
}

fn fields_read(json: &Json, name: &str) -> Option<Option<Vec<(String, Json)>>> {
    match json.get(name)? {
        Json::Null => Some(None),
        fields => Some(Some(
            fields
                .as_array()?
                .iter()
                .map(|field| Some((text_at(field, "name")?, field.get("value")?.clone())))
                .collect::<Option<Vec<_>>>()?,
        )),
    }
}

fn message_json(message: &Message) -> Json {
    Json::object(vec![
        ("file", Json::optional_text(message.file.as_deref())),
        ("line", optional_int(message.line.map(i64::from))),
        (
            "code",
            Json::optional_text(Some(message.code.as_str()).filter(|code| !code.is_empty())),
        ),
        ("severity", Json::text(&message.severity)),
        ("message", Json::text(&message.message)),
        ("inside", Json::optional_text(message.inside.as_deref())),
    ])
}

/// The member `inside` of a message, which a record written before release 0.11.0 lacks.
fn inside_at(message: &Json) -> Option<Option<String>> {
    match message.get("inside") {
        None => Some(None),
        Some(_) => optional_text_at(message, "inside"),
    }
}

fn message_read(json: &Json) -> Option<Message> {
    Some(Message {
        statement: None,
        file: optional_text_at(json, "file")?,
        line: match optional_int_at(json, "line")? {
            Some(line) => Some(u32::try_from(line).ok()?),
            None => None,
        },
        code: optional_text_at(json, "code")?.unwrap_or_default(),
        severity: text_at(json, "severity")?,
        message: text_at(json, "message")?,
        inside: inside_at(json)?,
    })
}

fn loop_json(record: &LoopRecord) -> Json {
    let kept = record.kept.len() as u64;
    Json::object(vec![
        ("kind", Json::text(&record.kind)),
        ("line", Json::int(i64::from(record.line))),
        ("variable", Json::optional_text(record.variable.as_deref())),
        ("start", fields_json(record.start.as_ref())),
        ("passes", optional_count(Some(record.passes))),
        (
            "omitted",
            optional_count(Some(record.passes.saturating_sub(kept))),
        ),
        (
            "kept",
            Json::Array(
                record
                    .kept
                    .iter()
                    .map(|pass| {
                        Json::object(vec![
                            ("pass", optional_count(Some(pass.pass))),
                            ("value", Json::optional_text(pass.value.as_deref())),
                            (
                                "steps",
                                Json::Array(
                                    pass.steps
                                        .iter()
                                        .map(|step| {
                                            Json::object(vec![
                                                ("line", Json::int(i64::from(step.line))),
                                                ("name", Json::text(&step.name)),
                                                ("type", Json::text(&step.ty)),
                                                ("rows", optional_count(step.rows)),
                                                ("columns", optional_count(step.columns)),
                                                ("length", optional_count(step.length)),
                                            ])
                                        })
                                        .collect(),
                                ),
                            ),
                            ("type", Json::optional_text(pass.ty.as_deref())),
                            ("rows", optional_count(pass.rows)),
                            ("columns", optional_count(pass.columns)),
                            ("length", optional_count(pass.length)),
                            ("state", fields_json(pass.state.as_ref())),
                            ("done", pass.done.map_or(Json::Null, Json::Bool)),
                            ("ended", Json::text(&pass.ended)),
                            (
                                "messages",
                                Json::Array(pass.messages.iter().map(message_json).collect()),
                            ),
                            ("duration_us", optional_int(pass.duration_us)),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}

fn loop_read(json: &Json) -> Option<LoopRecord> {
    let record = LoopRecord {
        kind: text_at(json, "kind")?,
        line: u32::try_from(json.get("line")?.as_int()?).ok()?,
        variable: optional_text_at(json, "variable")?,
        start: fields_read(json, "start")?,
        passes: optional_count_at(json, "passes")??,
        kept: list_at(json, "kept", |pass| {
            Some(PassRecord {
                pass: optional_count_at(pass, "pass")??,
                value: optional_text_at(pass, "value")?,
                steps: list_at(pass, "steps", |step| {
                    Some(StepRecord {
                        line: u32::try_from(step.get("line")?.as_int()?).ok()?,
                        name: text_at(step, "name")?,
                        ty: text_at(step, "type")?,
                        rows: optional_count_at(step, "rows")?,
                        columns: optional_count_at(step, "columns")?,
                        length: optional_count_at(step, "length")?,
                    })
                })?,
                ty: optional_text_at(pass, "type")?,
                rows: optional_count_at(pass, "rows")?,
                columns: optional_count_at(pass, "columns")?,
                length: optional_count_at(pass, "length")?,
                state: fields_read(pass, "state")?,
                done: match pass.get("done")? {
                    Json::Null => None,
                    done => Some(done.as_bool()?),
                },
                ended: text_at(pass, "ended")?,
                messages: list_at(pass, "messages", message_read)?,
                duration_us: optional_int_at(pass, "duration_us")?,
            })
        })?,
    };
    // The count of passes left out is the passes made less those kept.
    let omitted = optional_count_at(json, "omitted")??;
    (omitted == record.passes.checked_sub(record.kept.len() as u64)?).then_some(record)
}

fn message(statement: Option<usize>, said: &Said) -> Message {
    Message {
        statement,
        file: said.file.clone(),
        line: said.line,
        code: said.code.clone(),
        severity: said.severity.to_string(),
        message: said.message.clone(),
        inside: said.inside.clone(),
    }
}

fn call_json(call: &CallMade) -> Json {
    Json::object(vec![
        ("function", Json::text(&call.function)),
        ("package", Json::text(&call.package)),
        ("options", Json::texts(&call.options)),
    ])
}

fn call_read(call: &Json) -> Option<CallMade> {
    Some(CallMade {
        function: text_at(call, "function")?,
        package: text_at(call, "package")?,
        options: list_at(call, "options", |option| {
            option.as_str().map(str::to_string)
        })?,
    })
}

fn cites_json(cites: &Cites) -> Json {
    Json::object(vec![
        ("function", Json::text(&cites.function)),
        ("package", Json::text(&cites.package)),
        ("dataset", Json::optional_text(cites.dataset.as_deref())),
        ("options", Json::texts(&cites.options)),
    ])
}

fn cites_read(cites: &Json) -> Option<Cites> {
    Some(Cites {
        function: text_at(cites, "function")?,
        package: text_at(cites, "package")?,
        dataset: optional_text_at(cites, "dataset")?,
        options: list_at(cites, "options", |option| {
            option.as_str().map(str::to_string)
        })?,
    })
}

fn optional_int(n: Option<i64>) -> Json {
    n.map_or(Json::Null, Json::int)
}

fn optional_count(n: Option<u64>) -> Json {
    n.map_or(Json::Null, |n| Json::Number(n.to_string()))
}

fn text_at(json: &Json, name: &str) -> Option<String> {
    json.get(name)?.as_str().map(str::to_string)
}

/// A member that is a text or null: `None` when it is missing or anything else.
fn optional_text_at(json: &Json, name: &str) -> Option<Option<String>> {
    match json.get(name)? {
        Json::Null => Some(None),
        text => Some(Some(text.as_str()?.to_string())),
    }
}

fn optional_int_at(json: &Json, name: &str) -> Option<Option<i64>> {
    match json.get(name)? {
        Json::Null => Some(None),
        n => Some(Some(n.as_int()?)),
    }
}

fn optional_count_at(json: &Json, name: &str) -> Option<Option<u64>> {
    match json.get(name)? {
        Json::Null => Some(None),
        Json::Number(text) => Some(Some(text.parse().ok()?)),
        _ => None,
    }
}

fn list_at<T>(json: &Json, name: &str, item: impl Fn(&Json) -> Option<T>) -> Option<Vec<T>> {
    json.get(name)?.as_array()?.iter().map(item).collect()
}

/// The record of the last whole run of `script` in the project at `root`, which
/// `zeff run --replay` takes the clock from. Runs are in the order of their names, the day
/// and the time they began and then their number within the second; a run with no clock
/// comes before every dated one. A partial run is passed over: it made only some of the
/// script's readings.
pub fn last_of(fs: &dyn FileSystem, root: &Path, script: &str) -> Option<Record> {
    let folder = root.join(FOLDER);
    in_order(fs, root).into_iter().rev().find_map(|name| {
        let text = fs.read(&folder.join(&name).join(FILE)).ok()?;
        let record = Record::read(std::str::from_utf8(&text).ok()?)?;
        (record.script == script && record.asked.is_none()).then_some(record)
    })
}

/// The names of the runs recorded in the project at `root`, the first run first: by the day
/// and the time they began and then their number within the second, a run with no clock
/// before every dated one.
pub fn in_order(fs: &dyn FileSystem, root: &Path) -> Vec<String> {
    let folder = root.join(FOLDER);
    let mut names: Vec<(bool, String, u32, String)> = fs
        .list(&folder)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|name| {
            // `2026-12-19T14-03-22`, `2026-12-19T14-03-22-2`, `undated`, `undated-2`.
            let dated =
                name.len() >= 19 && name.is_char_boundary(19) && !name.starts_with("undated");
            let stem_len = if dated { 19 } else { "undated".len() };
            let (stem, rest) = (name.get(..stem_len)?, name.get(stem_len..)?);
            let number = match rest.strip_prefix('-') {
                Some(number) => number.parse().ok()?,
                None if rest.is_empty() => 1,
                None => return None,
            };
            Some((dated, stem.to_string(), number, name))
        })
        .collect();
    names.sort();
    names.into_iter().map(|(_, _, _, name)| name).collect()
}

/// Keep `record` in the project at `root`: `.zeff/runs/<id>/run.json`, the name being the
/// day and the time the run began (`2026-12-19T14-03-22`, as section 10.2 of the Language
/// Reference names a run's folder), numbered where two runs began within one second, or
/// `undated` for a run that had no clock. The record is given its name, and the path from
/// the project folder is returned: `.zeff/runs/2026-12-19T14-03-22`.
pub fn keep(fs: &dyn FileSystem, root: &Path, record: &mut Record) -> std::io::Result<String> {
    let mut folder = root.to_path_buf();
    for part in FOLDER.split('/') {
        folder.push(part);
        fs.ensure_dir(&folder)?;
    }
    let stem = match (&record.on, &record.at) {
        (Some(on), Some(at)) => format!("{on}T{}", at.replace(':', "-")),
        _ => "undated".to_string(),
    };
    // A name is free when no record of either form has it: the records of releases 0.9.0
    // and 0.10.0 are files, `<name>.toml`.
    let taken =
        |id: &str| fs.is_dir(&folder.join(id)) || fs.is_file(&folder.join(format!("{id}.toml")));
    let mut id = stem.clone();
    let mut number = 1;
    // The folder is this run's own, so it is created and never shared: where another run
    // that began within the same second took the name after it was found free, the next
    // number is tried.
    let own = loop {
        while taken(&id) {
            number += 1;
            id = format!("{stem}-{number}");
        }
        let own = folder.join(&id);
        match fs.create_dir(&own) {
            Ok(()) => break own,
            Err(_) if taken(&id) => {}
            Err(e) => return Err(e),
        }
    };
    // A file this run wrote and then read was written by the run that now has its name.
    for file in &mut record.read {
        if let Some((run, _)) = &mut file.written_by
            && run.is_empty()
        {
            run.clone_from(&id);
        }
    }
    record.id = id;
    fs.write(&own.join(FILE), record.text().as_bytes())?;
    Ok(format!("{FOLDER}/{}", record.id))
}
