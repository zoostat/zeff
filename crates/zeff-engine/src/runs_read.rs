//! The runs of a project read for a person: `zeff runs list` and `zeff runs show` (Engine and
//! Project Specification, section 2.1; the run record's page; release 0.11.0, step 32).
//!
//! `list` gives each recorded run in a line, the latest first: its name, its script, how it
//! ended, how many of its statements ran, how long it took and the engine that ran it.
//! `show` gives one run in plain words: when it began and how it ended, the engine and the
//! options, its seeds and readings of the clock, each file it read and wrote, its messages
//! and the warnings its pragmas silenced, the functions it called and each statement. Under
//! `--format json` both give the record's own members.
//!
//! A run is named as its folder is (`2026-12-20T15-03-22`); a record of releases 0.9.0 and
//! 0.10.0, the provisional form, as its file is without the ending (`20261012-093000`). Both
//! forms are read, the provisional one for what it holds.

use crate::budget::size_text;
use crate::fs::FileSystem;
use crate::result_schema::json::Json;
use crate::run_record::Record;
use crate::runs::{CallMade, RunRecord};
use std::path::Path;

/// One recorded run, of either form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kept {
    /// The run record of release 0.11.0.
    Record(Box<Record>),
    /// The provisional record of releases 0.9.0 and 0.10.0.
    Early(RunRecord),
}

/// A recorded run with its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub name: String,
    pub kept: Kept,
}

impl Run {
    pub(crate) fn script(&self) -> &str {
        match &self.kept {
            Kept::Record(record) => &record.script,
            Kept::Early(record) => &record.script,
        }
    }
}

/// Every run recorded in the project at `root`, the first run first. A file of the folder
/// of runs that is no record is passed over.
pub fn all(fs: &dyn FileSystem, root: &Path) -> Vec<Run> {
    crate::runs::kept_texts(fs, root)
        .into_iter()
        .filter_map(|(name, text)| {
            let kept = if text.trim_start().starts_with('{') {
                Kept::Record(Box::new(Record::read(&text)?))
            } else {
                Kept::Early(RunRecord::read(&text)?)
            };
            Some(Run { name, kept })
        })
        .collect()
}

/// The run `asked` names among `runs`: `last` for the latest, a run's whole name, or the
/// beginning of one name alone. The message says why none is found.
pub fn find<'r>(runs: &'r [Run], asked: &str) -> Result<&'r Run, String> {
    if runs.is_empty() {
        return Err("this project has no recorded run: `zeff run` records each run".to_string());
    }
    if asked == "last" {
        return Ok(&runs[runs.len() - 1]);
    }
    if let Some(run) = runs.iter().find(|run| run.name == asked) {
        return Ok(run);
    }
    let starting: Vec<&Run> = runs
        .iter()
        .filter(|run| run.name.starts_with(asked))
        .collect();
    match starting.as_slice() {
        [run] => Ok(run),
        [] => Err(format!(
            "no recorded run is named `{asked}`: `zeff runs list` lists them"
        )),
        many => Err(format!(
            "`{asked}` begins the names of {} runs: {}; give more of the name",
            many.len(),
            many.iter()
                .map(|run| run.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// A count with its thousands set apart: `18,412`.
fn count_text(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// A time a run or a statement took: `420 ms`, `1.2 s`, `4 min 12 s`.
fn took_text(us: i64) -> String {
    let us = us.max(0);
    if us < 1_000_000 {
        format!("{} ms", us / 1_000)
    } else if us < 60_000_000 {
        format!("{:.1} s", us as f64 / 1e6)
    } else {
        let seconds = us / 1_000_000;
        format!("{} min {} s", seconds / 60, seconds % 60)
    }
}

/// A hash as the text shows it: its algorithm and the first twelve digits.
pub(crate) fn short_hash(hash: &str) -> String {
    match hash.split_once(':') {
        Some((algorithm, digits)) => {
            format!("{algorithm}:{}", digits.get(..12).unwrap_or(digits))
        }
        None => hash.get(..12).unwrap_or(hash).to_string(),
    }
}

/// The first error of a run, with its line where it has one.
fn first_error(record: &Record) -> Option<(&str, Option<u32>)> {
    record
        .messages
        .iter()
        .find(|message| message.severity == "error")
        .map(|message| (message.code.as_str(), message.line))
}

/// How a run ended, in words that follow "ended": `at its end`, `stopped at line 4 (Z0402)`.
pub(crate) fn ended(kept: &Kept) -> String {
    let record = match kept {
        Kept::Record(record) => record,
        Kept::Early(early) => {
            return match early.exit_code {
                0 => "at its end".to_string(),
                code => format!("with exit code {code}"),
            };
        }
    };
    let error = first_error(record);
    let at = |line: Option<u32>| line.map_or(String::new(), |line| format!(" at line {line}"));
    let code = |code: &str| {
        if code.is_empty() {
            String::new()
        } else {
            format!(" ({code})")
        }
    };
    match record.exit_code {
        0 if record.asked.is_some() => "at the end of the statements asked".to_string(),
        0 => "at its end".to_string(),
        1 => match error {
            Some((error, line)) if record.statements.iter().all(|s| !s.ran) => {
                format!("refused by the check{}{}", at(line), code(error))
            }
            Some((error, line)) => format!("stopped{}{}", at(line), code(error)),
            None => "stopped at an error".to_string(),
        },
        2 => "stopped by an internal error".to_string(),
        3 => match error {
            Some((error, line)) => format!("at a warning refused{}{}", at(line), code(error)),
            None => "at a warning refused".to_string(),
        },
        other => format!("with exit code {other}"),
    }
}

/// How many statements ran: `8`, or `3 of 8`.
fn statements_text(record: &Record) -> String {
    let total = record.statements.len();
    let ran = record.statements.iter().filter(|s| s.ran).count();
    if ran == total {
        total.to_string()
    } else {
        format!("{ran} of {total}")
    }
}

/// The lines of a table, each cell padded to its column's widest but the last.
fn table(rows: &[Vec<String>], indent: &str) -> String {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let widths: Vec<usize> = (0..columns)
        .map(|at| {
            rows.iter()
                .filter_map(|row| row.get(at))
                .map(|cell| cell.chars().count())
                .max()
                .unwrap_or(0)
        })
        .collect();
    let mut out = String::new();
    for row in rows {
        let mut line = indent.to_string();
        for (at, cell) in row.iter().enumerate() {
            line.push_str(cell);
            if at + 1 < row.len() {
                let pad = widths[at] - cell.chars().count() + 2;
                line.push_str(&" ".repeat(pad));
            }
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

/// `zeff runs list`: the runs of the project, or of `script` alone, the latest first.
pub fn list_text(runs: &[Run], script: Option<&str>) -> String {
    let shown: Vec<&Run> = runs
        .iter()
        .rev()
        .filter(|run| script.is_none_or(|script| run.script() == script))
        .collect();
    if shown.is_empty() {
        return match script {
            Some(script) => format!("no run of `{script}` is recorded in this project\n"),
            None => "this project has no recorded run: `zeff run` records each run\n".to_string(),
        };
    }
    let mut rows = vec![vec![
        "run".to_string(),
        "script".to_string(),
        "ended".to_string(),
        "statements".to_string(),
        "took".to_string(),
        "engine".to_string(),
    ]];
    for run in &shown {
        let (statements, took, engine) = match &run.kept {
            Kept::Record(record) => (
                statements_text(record),
                record.duration_us.map_or(String::new(), took_text),
                record.engine.version.clone(),
            ),
            Kept::Early(early) => (
                String::new(),
                String::new(),
                format!("{}, an early record", early.engine),
            ),
        };
        rows.push(vec![
            run.name.clone(),
            run.script().to_string(),
            ended(&run.kept),
            statements,
            took,
            engine,
        ]);
    }
    let whose = match script {
        Some(script) => format!("of `{script}`"),
        None => "of this project".to_string(),
    };
    let count = match shown.len() {
        1 => "1 run".to_string(),
        n => format!("{n} runs"),
    };
    format!("{count} {whose}, the latest first\n\n{}", table(&rows, ""))
}

/// `zeff runs list --format json`: one line, of type `runs`, each run with its name, form,
/// script, day and time, engine, exit code, how it ended, and for a record of 0.11.0 the
/// statements and how long it took.
pub fn list_json(runs: &[Run], script: Option<&str>) -> String {
    let shown = runs
        .iter()
        .rev()
        .filter(|run| script.is_none_or(|script| run.script() == script))
        .map(|run| {
            let common = |form: i64, on: Option<&str>, at: Option<&str>, engine: &str| {
                vec![
                    ("run", Json::text(&run.name)),
                    ("form", Json::int(form)),
                    ("script", Json::text(run.script())),
                    ("on", Json::optional_text(on)),
                    ("at", Json::optional_text(at)),
                    ("engine", Json::text(engine)),
                ]
            };
            match &run.kept {
                Kept::Record(record) => {
                    let mut members = common(
                        crate::run_record::VERSION,
                        record.on.as_deref(),
                        record.at.as_deref(),
                        &record.engine.version,
                    );
                    let error = first_error(record);
                    members.extend([
                        ("exit_code", Json::int(i64::from(record.exit_code))),
                        ("ended", Json::text(ended(&run.kept))),
                        (
                            "error",
                            error.map_or(Json::Null, |(code, line)| {
                                Json::object(vec![
                                    (
                                        "code",
                                        Json::optional_text(Some(code).filter(|c| !c.is_empty())),
                                    ),
                                    (
                                        "line",
                                        line.map_or(Json::Null, |line| Json::count(line as usize)),
                                    ),
                                ])
                            }),
                        ),
                        (
                            "asked",
                            record.asked.as_ref().map_or(Json::Null, |asked| {
                                Json::Array(asked.iter().map(|at| Json::count(*at)).collect())
                            }),
                        ),
                        ("statements", Json::count(record.statements.len())),
                        (
                            "ran",
                            Json::count(record.statements.iter().filter(|s| s.ran).count()),
                        ),
                        (
                            "duration_us",
                            record.duration_us.map_or(Json::Null, Json::int),
                        ),
                    ]);
                    Json::object(members)
                }
                Kept::Early(early) => {
                    let mut members =
                        common(0, early.on.as_deref(), early.at.as_deref(), &early.engine);
                    members.extend([
                        ("exit_code", Json::int(i64::from(early.exit_code))),
                        ("ended", Json::text(ended(&run.kept))),
                        ("error", Json::Null),
                        ("asked", Json::Null),
                        ("statements", Json::Null),
                        ("ran", Json::Null),
                        ("duration_us", Json::Null),
                    ]);
                    Json::object(members)
                }
            }
        })
        .collect();
    Json::object(vec![
        ("type", Json::text("runs")),
        ("script", Json::optional_text(script)),
        ("runs", Json::Array(shown)),
    ])
    .line()
}

/// The place of a run's script in the order of the project's scripts, and the order: `2 of
/// 3: scripts/clean.zeff, scripts/fit.zeff, scripts/report.zeff`.
pub fn order_text(record: &Record) -> String {
    let scripts = record.order.join(", ");
    match record.order.iter().position(|s| *s == record.script) {
        Some(at) => format!("{} of {}: {scripts}", at + 1, record.order.len()),
        None => format!("not among the {} listed: {scripts}", record.order.len()),
    }
}

/// A call as the text names it, by its package: `regress.reg with se:, weights:`. A function
/// whose name holds its package's already, `dist.normal`, is named as it is.
fn call_text(call: &CallMade) -> String {
    let name = if call.function.contains('.') {
        call.function.clone()
    } else {
        format!("{}.{}", call.package, call.function)
    };
    if call.options.is_empty() {
        name
    } else {
        format!(
            "{name} with {}",
            call.options
                .iter()
                .map(|option| format!("{option}:"))
                .collect::<Vec<_>>()
                .join(", ")
        )
    }
}

/// A heading with its count: `read (2 files)`.
fn heading(word: &str, count: usize, one: &str, many: &str) -> String {
    let noun = if count == 1 { one } else { many };
    format!("\n{word} ({count} {noun})\n")
}

/// When a run began, in words: `20 December at 15:03:22`, or that it had no clock.
fn began_text(on: Option<&str>, at: Option<&str>, this_year: Option<&str>) -> String {
    match (on, at) {
        (Some(on), Some(at)) => format!("{} at {at}", crate::audit::day_said(on, this_year)),
        _ => "with no clock, so the record has no day or time".to_string(),
    }
}

/// `zeff runs show`: one run in plain words. `this_year` leaves the year out of a day of
/// this year, as it is when a day is spoken.
pub fn show_text(run: &Run, this_year: Option<&str>) -> String {
    match &run.kept {
        Kept::Record(record) => record_text(&run.name, record, this_year),
        Kept::Early(early) => early_text(&run.name, early, this_year),
    }
}

/// The engine as a shown run names it: `Zeff 0.11.0, built from source for aarch64-apple-darwin
/// (commit 1a2b3c, rustc 1.92.0)`.
pub(crate) fn engine_text(engine: &crate::run_record::Build) -> String {
    let mut built = match engine.build.as_str() {
        "official" => format!("Zeff {}, an official build", engine.version),
        "source" => format!("Zeff {}, built from source", engine.version),
        other => format!("Zeff {}, a build named {other}", engine.version),
    };
    if let Some(target) = &engine.target {
        built.push_str(&format!(" for {target}"));
    }
    let detail: Vec<String> = [
        engine
            .commit
            .as_ref()
            .map(|commit| format!("commit {commit}")),
        engine.toolchain.clone(),
        engine
            .launcher
            .as_ref()
            .map(|launcher| format!("through the launcher {launcher}")),
    ]
    .into_iter()
    .flatten()
    .collect();
    if !detail.is_empty() {
        built.push_str(&format!(" ({})", detail.join(", ")));
    }
    built
}

/// A message in one line, by its first: `note[W0703] at line 3: today() read the clock`. Its
/// file is named where it is not the run's script, and a note of a step inside a project
/// function, which the run kept and did not print, names the function.
pub(crate) fn message_text(message: &crate::run_record::Message, script: &str) -> String {
    let code = if message.code.is_empty() {
        String::new()
    } else {
        format!("[{}]", message.code)
    };
    let place = match (&message.file, message.line) {
        (Some(file), Some(line)) if file != script => format!(" at {file} line {line}"),
        (_, Some(line)) => format!(" at line {line}"),
        _ => String::new(),
    };
    let first = message.message.lines().next().unwrap_or_default();
    match &message.inside {
        Some(function) => format!(
            "{}{code}{place}, not printed, inside `{function}`: {first}",
            message.severity
        ),
        None => format!("{}{code}{place}: {first}", message.severity),
    }
}

/// What a statement gave, as the table of a shown run says it: `not run`, `failed`, its type
/// with its dimensions (`Frame 6 × 3`, `Column of 3`), `printed`, or `nothing`.
pub(crate) fn result_text(statement: &crate::run_record::StatementRecord) -> String {
    if !statement.ran {
        return "not run".to_string();
    }
    if statement.failed {
        return "failed".to_string();
    }
    match &statement.ty {
        Some(ty) => {
            let mut said = ty.clone();
            if let (Some(rows), Some(columns)) = (statement.rows, statement.columns) {
                said.push_str(&format!(" {} × {}", count_text(rows), count_text(columns)));
            } else if let Some(length) = statement.length {
                said.push_str(&format!(" of {}", count_text(length)));
            } else if let Some(n) = statement.n {
                said.push_str(&format!(", n = {}", count_text(n)));
            }
            said
        }
        None if statement.printed.is_some() => "printed".to_string(),
        None => "nothing".to_string(),
    }
}

fn record_text(name: &str, record: &Record, this_year: Option<&str>) -> String {
    let mut out = format!("run {name} of {}\n", record.script);
    let mut about: Vec<Vec<String>> = Vec::new();
    let mut began = began_text(record.on.as_deref(), record.at.as_deref(), this_year);
    if let Some(us) = record.duration_us {
        began.push_str(&format!(", and took {}", took_text(us)));
    }
    about.push(vec!["began".to_string(), began]);
    about.push(vec![
        "ended".to_string(),
        format!(
            "{} (exit code {})",
            ended(&Kept::Record(Box::new(record.clone()))),
            record.exit_code
        ),
    ]);
    if let Some(bytes) = record.peak_memory() {
        about.push(vec![
            "memory".to_string(),
            format!("{} at most", size_text(bytes)),
        ]);
    }
    about.push(vec!["engine".to_string(), engine_text(&record.engine)]);
    about.push(vec![
        "asked".to_string(),
        match &record.asked {
            None => "the whole script".to_string(),
            Some(asked) => format!(
                "statements {}, a partial run",
                asked
                    .iter()
                    .map(|at| at.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        },
    ]);
    about.push(vec![
        "options".to_string(),
        format!(
            "width {}; {}; {}",
            record.options.width,
            if record.options.deny_warnings {
                "warnings refused (--deny-warnings)"
            } else {
                "warnings allowed"
            },
            record
                .options
                .memory
                .map_or("no memory budget".to_string(), |bytes| {
                    format!("a memory budget of {}", size_text(bytes))
                })
        ),
    ]);
    about.push(vec![
        "script".to_string(),
        format!("its text was {}", short_hash(&record.script_hash)),
    ]);
    // Its place among the project's scripts, where the project lists them in their order.
    if !record.order.is_empty() {
        about.push(vec!["order".to_string(), order_text(record)]);
    }
    out.push_str(&table(&about, "  "));

    if !record.seeds.is_empty() {
        out.push_str(&heading("seeds", record.seeds.len(), "seed", "seeds"));
        for seed in &record.seeds {
            let how = if seed.chosen {
                "chosen by the engine at the first draw"
            } else {
                "set by the script"
            };
            out.push_str(&format!(
                "  {} from statement {}, {how}\n",
                seed.seed, seed.statement
            ));
        }
    }
    if !record.clock.is_empty() {
        out.push_str(&heading("clock", record.clock.len(), "reading", "readings"));
        for read in &record.clock {
            out.push_str(&format!(
                "  statement {}: {}() gave {}\n",
                read.statement, read.function, read.value
            ));
        }
    }
    if !record.read.is_empty() {
        out.push_str(&heading("read", record.read.len(), "file", "files"));
        let rows: Vec<Vec<String>> = record
            .read
            .iter()
            .map(|file| {
                let mut notes = Vec::new();
                if let Some(root) = &file.root {
                    notes.push(format!("from the data root {root}"));
                }
                if file.from_copy {
                    notes.push("from its copy in the import cache".to_string());
                }
                if let Some((run, script)) = &file.written_by {
                    if run.is_empty() {
                        notes.push("written by this run".to_string());
                    } else {
                        notes.push(format!("written by run {run} of {script}"));
                    }
                }
                if file.changed {
                    notes.push("not the file the run before read".to_string());
                }
                vec![
                    file.path.clone(),
                    size_text(file.bytes),
                    short_hash(&file.hash),
                    notes.join("; "),
                ]
            })
            .collect();
        out.push_str(&table(&rows, "  "));
    }
    if !record.wrote.is_empty() {
        out.push_str(&heading("wrote", record.wrote.len(), "file", "files"));
        let rows: Vec<Vec<String>> = record
            .wrote
            .iter()
            .map(|file| {
                vec![
                    file.path.clone(),
                    size_text(file.bytes),
                    short_hash(&file.hash),
                ]
            })
            .collect();
        out.push_str(&table(&rows, "  "));
    }
    if !record.changes.is_empty() {
        out.push_str(&heading(
            "changed",
            record.changes.len(),
            "file or folder",
            "files and folders",
        ));
        let rows: Vec<Vec<String>> = record
            .changes
            .iter()
            .map(|change| {
                let done = match change.what.as_str() {
                    "move" => "moved",
                    "copy" => "copied",
                    "remove" => "removed",
                    "make_folder" => "made",
                    other => other,
                };
                let mut notes = Vec::new();
                if let Some(after) = &change.after {
                    notes.push(short_hash(after));
                }
                match (&change.before, change.what.as_str()) {
                    (Some(before), "remove") => notes.push(short_hash(before)),
                    (Some(before), _) => notes.push(format!("in place of {}", short_hash(before))),
                    (None, _) => {}
                }
                if change.earlier {
                    notes.push(
                        match (change.what.as_str(), &change.before) {
                            ("make_folder", _) => "it was there before the run",
                            ("remove", _) => "there before the run",
                            _ => "which was there before the run",
                        }
                        .to_string(),
                    );
                }
                vec![
                    done.to_string(),
                    change.path.clone(),
                    change
                        .to
                        .as_ref()
                        .map_or(String::new(), |to| format!("to {to}")),
                    notes.join(", "),
                ]
            })
            .collect();
        out.push_str(&table(&rows, "  "));
    }
    if !record.messages.is_empty() {
        out.push_str(&heading(
            "messages",
            record.messages.len(),
            "message",
            "messages",
        ));
        for message in &record.messages {
            out.push_str(&format!("  {}\n", message_text(message, &record.script)));
        }
    }
    if !record.silenced.is_empty() {
        out.push_str(&heading(
            "silenced",
            record.silenced.len(),
            "warning",
            "warnings",
        ));
        for silenced in &record.silenced {
            out.push_str(&format!(
                "  {} at {} line {}, because \"{}\": {}\n",
                silenced.code,
                silenced.file,
                silenced.line,
                silenced.reason,
                silenced.message.lines().next().unwrap_or_default()
            ));
        }
    }
    if !record.calls.is_empty() {
        out.push_str(&heading(
            "calls",
            record.calls.len(),
            "function",
            "functions",
        ));
        for call in &record.calls {
            out.push_str(&format!("  {}\n", call_text(call)));
        }
    }
    if !record.statements.is_empty() {
        out.push_str(&heading(
            "statements",
            record.statements.len(),
            "statement",
            "statements",
        ));
        let mut rows = vec![vec![
            "line".to_string(),
            "name".to_string(),
            "result".to_string(),
            "took".to_string(),
            String::new(),
        ]];
        for statement in &record.statements {
            let result = result_text(statement);
            let mut notes = Vec::new();
            if statement.cached {
                notes.push("read from the cache".to_string());
            }
            if statement.drew {
                notes.push("drew random numbers".to_string());
            }
            for kept in &statement.loops {
                notes.push(match kept.passes {
                    1 => format!("1 pass of `{}`", kept.kind),
                    n => format!("{} passes of `{}`", count_text(n), kept.kind),
                });
            }
            let line = if statement.end_line > statement.line {
                format!("{}-{}", statement.line, statement.end_line)
            } else {
                statement.line.to_string()
            };
            rows.push(vec![
                line,
                statement.name.clone().unwrap_or_default(),
                result,
                statement.duration_us.map_or(String::new(), took_text),
                notes.join("; "),
            ]);
        }
        out.push_str(&table(&rows, "  "));
    }
    out
}

fn early_text(name: &str, early: &RunRecord, this_year: Option<&str>) -> String {
    let mut out = format!(
        "run {name} of {}, an early record: Zeff 0.9.0 and 0.10.0 kept less of a run\n",
        early.script
    );
    let built = match early.build.as_str() {
        "official" => format!("Zeff {}, an official build", early.engine),
        "source" => format!("Zeff {}, built from source", early.engine),
        other => format!("Zeff {}, a build named {other}", early.engine),
    };
    let about = vec![
        vec![
            "began".to_string(),
            began_text(early.on.as_deref(), early.at.as_deref(), this_year),
        ],
        vec![
            "ended".to_string(),
            format!(
                "{} (exit code {})",
                ended(&Kept::Early(early.clone())),
                early.exit_code
            ),
        ],
        vec!["engine".to_string(), built],
    ];
    out.push_str(&table(&about, "  "));
    for (word, files) in [("read", &early.read), ("wrote", &early.wrote)] {
        if !files.is_empty() {
            out.push_str(&heading(word, files.len(), "file", "files"));
            for file in files {
                out.push_str(&format!("  {file}\n"));
            }
        }
    }
    if !early.calls.is_empty() {
        out.push_str(&heading(
            "calls",
            early.calls.len(),
            "function",
            "functions",
        ));
        for call in &early.calls {
            out.push_str(&format!("  {}\n", call_text(call)));
        }
    }
    out
}

/// `zeff runs show --format json`: the record itself, in one line. A record of 0.11.0 is
/// given as its file holds it, its members in their order; an early record with the members
/// it has, `zeff_run` being 0.
pub fn show_json(run: &Run) -> String {
    match &run.kept {
        Kept::Record(record) => record.json().line(),
        Kept::Early(early) => Json::object(vec![
            ("zeff_run", Json::int(0)),
            ("id", Json::text(&run.name)),
            (
                "engine",
                Json::object(vec![
                    ("version", Json::text(&early.engine)),
                    ("build", Json::text(&early.build)),
                ]),
            ),
            ("script", Json::text(&early.script)),
            ("on", Json::optional_text(early.on.as_deref())),
            ("at", Json::optional_text(early.at.as_deref())),
            ("exit_code", Json::int(i64::from(early.exit_code))),
            (
                "calls",
                Json::Array(
                    early
                        .calls
                        .iter()
                        .map(|call| {
                            Json::object(vec![
                                ("function", Json::text(&call.function)),
                                ("package", Json::text(&call.package)),
                                ("options", Json::texts(&call.options)),
                            ])
                        })
                        .collect(),
                ),
            ),
            ("read", Json::texts(&early.read)),
            ("wrote", Json::texts(&early.wrote)),
        ])
        .line(),
    }
}
