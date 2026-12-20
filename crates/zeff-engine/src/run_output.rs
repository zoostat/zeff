//! What a run printed and said, statement by statement, kept beside its record (Engine and
//! Project Specification, section 2, "Recorded runs": each run stores its outputs; open
//! decision #179; release 0.11.0, step 31): `.zeff/runs/<id>/output.json`.
//!
//! The record names no value of a result (its page, section 15). The output does, since it
//! is what the statements printed, so it is a file of its own, which a reader of records
//! never opens.
//!
//! [`last`] is what an interface asks when a project is opened: the last output of a script,
//! each statement with the run it is from and when it ran, without a run.

use crate::fs::FileSystem;
use crate::result_cache::Setting;
use crate::result_schema::json::Json;
use crate::run_record::{self, Record};
use crate::runs::FOLDER;
use crate::statements::StatementFacts;
use std::path::Path;

/// The file beside a run's record.
pub const FILE: &str = "output.json";

/// The version of the file, its member `zeff_run_output`. Version 2 holds for each statement
/// what it is on its own and the files it read, and the setting of the run.
pub const VERSION: i64 = 2;

/// The output of the run `record` is of, as the file's text: what the run told of each
/// statement (`crate::statements`), with what its record says of when it ran and the hash
/// of its result.
pub fn text(record: &Record, facts: &[StatementFacts], setting: &Setting) -> String {
    let statements = facts
        .iter()
        .map(|fact| {
            let mut members = match Json::parse(&fact.json()) {
                Some(Json::Object(members)) => members,
                _ => Vec::new(),
            };
            let recorded = record
                .statements
                .iter()
                .find(|statement| statement.index == fact.index);
            let of_the_record = [
                (
                    "began",
                    Json::optional_text(recorded.and_then(|s| s.began.as_deref())),
                ),
                (
                    "duration_us",
                    recorded
                        .and_then(|s| s.duration_us)
                        .map_or(Json::Null, Json::int),
                ),
                (
                    "result",
                    Json::optional_text(recorded.and_then(|s| s.result.as_deref())),
                ),
            ];
            for (name, value) in of_the_record {
                members.push((name.to_string(), value));
            }
            members.push(("rests_on".to_string(), rests_on(fact)));
            Json::Object(members)
        })
        .collect();
    Json::object(vec![
        ("zeff_run_output", Json::int(VERSION)),
        ("run", Json::text(&record.id)),
        ("script", Json::text(&record.script)),
        ("script_hash", Json::text(&record.script_hash)),
        ("setting", Json::text(setting.hash())),
        ("on", Json::optional_text(record.on.as_deref())),
        ("at", Json::optional_text(record.at.as_deref())),
        ("exit_code", Json::int(i64::from(record.exit_code))),
        (
            "asked",
            record.asked.as_ref().map_or(Json::Null, |asked| {
                Json::Array(asked.iter().map(|at| Json::count(*at)).collect())
            }),
        ),
        ("statements", Json::Array(statements)),
    ])
    .write()
}

/// What a statement's result rests on, for the question of whether it still stands
/// (`crate::standing`): what the statement is on its own, the project's code as the run read
/// it, what its value is to a statement that reads it, the files it read and its part in
/// the stream of random numbers. Null of a statement whose own text was not to be had.
fn rests_on(fact: &StatementFacts) -> Json {
    let Some(own) = &fact.own else {
        return Json::Null;
    };
    let pairs = |pairs: &[(String, String)], first: &str| {
        Json::Array(
            pairs
                .iter()
                .map(|(name, hash)| {
                    Json::object(vec![(first, Json::text(name)), ("hash", Json::text(hash))])
                })
                .collect(),
        )
    };
    Json::object(vec![
        ("text", Json::text(&own.text)),
        ("form", Json::text(&own.form)),
        ("functions", pairs(&own.functions, "name")),
        ("sources", Json::optional_text(fact.sources.as_deref())),
        (
            "identity",
            fact.identity.as_ref().map_or(Json::Null, |identity| {
                Json::object(vec![
                    ("hash", Json::text(&identity.hash)),
                    ("placed", Json::Bool(identity.placed)),
                ])
            }),
        ),
        ("files", pairs(&fact.files, "path")),
        ("drew", Json::Bool(fact.drew)),
        ("random", Json::Bool(fact.random)),
    ])
}

/// Keep the output of a run beside its record, which has been kept and so has its name.
/// `setting` is what the keys of the run rest on beyond its statements
/// (`crate::run::setting_of`).
pub fn keep(
    fs: &dyn FileSystem,
    root: &Path,
    record: &Record,
    facts: &[StatementFacts],
    setting: &Setting,
) -> std::io::Result<()> {
    let folder = root.join(FOLDER).join(&record.id);
    fs.write(&folder.join(FILE), text(record, facts, setting).as_bytes())?;
    if record.asked.is_none() {
        let_go(fs, root, record);
    }
    Ok(())
}

/// Remove the outputs that the whole run `record` is of has replaced. A whole run is the
/// whole of the last output of its script, so the outputs of the script's runs before it are
/// never shown again ([`last`]); they hold what was printed, and would grow with every run.
/// The records of those runs stay. The search goes back through the runs named before this
/// one, as far as the whole run of the script before it, which did the same in its turn; a
/// run named after this one, as after the clock was set back, is left as it is.
fn let_go(fs: &dyn FileSystem, root: &Path, record: &Record) {
    let runs = root.join(FOLDER);
    let names = run_record::in_order(fs, root);
    let Some(at) = names.iter().position(|name| *name == record.id) else {
        return;
    };
    for name in names[..at].iter().rev() {
        let file = runs.join(name).join(FILE);
        if !fs.is_file(&file) {
            continue;
        }
        let Some(output) = read(fs, &runs.join(name)) else {
            continue;
        };
        if output.get("script").and_then(Json::as_str) != Some(record.script.as_str()) {
            continue;
        }
        let whole = output.get("asked") == Some(&Json::Null);
        let _ = fs.remove_file(&file);
        if whole {
            break;
        }
    }
}

/// The output file of the run in `folder`, where it has one of this version.
fn read(fs: &dyn FileSystem, folder: &Path) -> Option<Json> {
    let bytes = fs.read(&folder.join(FILE)).ok()?;
    let output = Json::parse(std::str::from_utf8(&bytes).ok()?)?;
    (output.get("zeff_run_output")?.as_int()? == VERSION).then_some(output)
}

/// Whether the run in `folder` was of `script`, by its record.
fn recorded_of(fs: &dyn FileSystem, folder: &Path, script: &str) -> bool {
    fs.read(&folder.join(run_record::FILE))
        .ok()
        .and_then(|bytes| Record::read(std::str::from_utf8(&bytes).ok()?))
        .is_some_and(|record| record.script == script)
}

/// A statement of an output file, with the run it is from.
fn from_run(statement: &Json, run: Option<&str>) -> Json {
    let mut members = match statement {
        Json::Object(members) => members.clone(),
        _ => Vec::new(),
    };
    members.push(("run".to_string(), Json::optional_text(run)));
    Json::Object(members)
}

fn ran(statement: &Json) -> bool {
    statement.get("ran").and_then(Json::as_bool) == Some(true)
}

/// The last output of `script` in the project at `root`, as an object of type `last_run`:
/// the last recorded run of the script, with each statement as the run told it (what it
/// printed and said, its result's type and dimensions, its key), when it began, and the run
/// it is from.
///
/// A partial run ran only some statements. One it left out is taken from the run before it,
/// and so on back to the last whole run, as long as those runs were of the same text of the
/// script, so that the statements are the same ones. A statement that none of them ran is
/// given as not run, from no run.
///
/// `None` where no run of the script is recorded with its output.
pub fn last(fs: &dyn FileSystem, root: &Path, script: &str) -> Option<Json> {
    let runs = root.join(FOLDER);
    let mut head: Option<Json> = None;
    let mut statements: Vec<Json> = Vec::new();
    for name in run_record::in_order(fs, root).into_iter().rev() {
        let folder = runs.join(&name);
        let Some(output) = read(fs, &folder) else {
            // A run of the script that kept no output ends the search: what an older run
            // printed is not the last output.
            if recorded_of(fs, &folder, script) {
                break;
            }
            continue;
        };
        if output.get("script").and_then(Json::as_str) != Some(script) {
            continue;
        }
        let of_the_run = output.get("statements").and_then(Json::as_array)?;
        match &head {
            None => {
                statements = of_the_run
                    .iter()
                    .map(|statement| from_run(statement, ran(statement).then_some(name.as_str())))
                    .collect();
                head = Some(output.clone());
            }
            Some(first) => {
                if output.get("script_hash") != first.get("script_hash")
                    || of_the_run.len() != statements.len()
                {
                    break;
                }
                for (shown, earlier) in statements.iter_mut().zip(of_the_run) {
                    if !ran(shown) && ran(earlier) {
                        *shown = from_run(earlier, Some(&name));
                    }
                }
            }
        }
        // A whole run left nothing out.
        if output.get("asked") == Some(&Json::Null) || statements.iter().all(ran) {
            break;
        }
    }
    let head = head?;
    let member = |name: &str| head.get(name).cloned().unwrap_or(Json::Null);
    Some(Json::object(vec![
        ("type", Json::text("last_run")),
        ("script", member("script")),
        ("script_hash", member("script_hash")),
        ("setting", member("setting")),
        ("run", member("run")),
        ("on", member("on")),
        ("at", member("at")),
        ("exit_code", member("exit_code")),
        ("asked", member("asked")),
        ("statements", Json::Array(statements)),
    ]))
}
