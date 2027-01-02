//! Two runs compared: `zeff runs diff` (Engine and Project Specification, section 2.1;
//! open decision #229, point 3; C13 of open decision #175; release 0.11.0, step 32a).
//!
//! The comparison reads the two records alone. It says, one sentence to a difference, how
//! the runs ended, which engine ran them, which script and which text of it, the options,
//! the seeds and readings of the clock, each file read and written, each change made to a
//! file or a folder, each statement's result and what it printed, and the messages one run
//! gave and the other did not. Under
//! `--format json` each difference carries both values.
//!
//! A record keeps the hash of each result, not the result, and what an earlier run printed
//! is let go when a later whole run replaces it (`crate::run_output`). So a result that
//! differs is said to differ, with its type and dimensions in each run; by how much is for
//! the results themselves.
//!
//! Statements are paired by the name they bind, and a statement that binds none by its key
//! (the hash of what it is and what it is given), then by its place among those left, so
//! that a statement moved down the script is still itself. The times runs and statements
//! take always differ and are not compared.

use crate::budget::size_text;
use crate::result_schema::json::Json;
use crate::run_record::{FileChange, Message, Record, StatementRecord, from_nothing};
use crate::runs_read::{Kept, Run, ended, engine_text, message_text, result_text, short_hash};

/// One difference between two runs: the part of the record it is in, the sentence that
/// says it, and its members under `--format json`, among them both values.
#[derive(Debug, Clone, PartialEq)]
pub struct Difference {
    pub part: &'static str,
    pub sentence: String,
    members: Vec<(&'static str, Json)>,
}

impl Difference {
    fn new(part: &'static str, sentence: String, members: Vec<(&'static str, Json)>) -> Self {
        Difference {
            part,
            sentence,
            members,
        }
    }

    /// A difference that is its sentence alone.
    pub(crate) fn said(part: &'static str, sentence: String) -> Self {
        Difference::new(part, sentence, Vec::new())
    }

    pub(crate) fn json(&self) -> Json {
        let mut members = vec![("part", Json::text(self.part))];
        members.extend(self.members.iter().cloned());
        members.push(("sentence", Json::text(&self.sentence)));
        Json::object(members)
    }
}

/// The two runs `asked` names among `runs`, the first and the second.
///
/// - none: the latest run, and the run of the same script before it;
/// - one: that run and the latest run of its script, or, where it is the latest, the run of
///   its script before it, the earlier always first;
/// - two: those two, in the order given.
///
/// A run is named as `zeff runs show` names it. A record of 0.9.0 or 0.10.0 keeps no hash of
/// a result and is refused.
pub fn pair<'r>(runs: &'r [Run], asked: &[&str]) -> Result<(&'r Run, &'r Run), String> {
    let at = |run: &Run| runs.iter().position(|other| other.name == run.name);
    let of_script = |run: &'r Run| -> Vec<&'r Run> {
        runs.iter()
            .filter(|other| other.script() == run.script())
            .collect()
    };
    let only = |run: &Run| {
        format!(
            "`{}` is the only recorded run of `{}`: name two runs, as in `zeff runs diff {} <run>`",
            run.name,
            run.script(),
            run.name
        )
    };
    let (first, second) = match asked {
        [] => {
            let latest = crate::runs_read::find(runs, "last")?;
            let same = of_script(latest);
            match same.len() {
                0 | 1 => return Err(only(latest)),
                n => (same[n - 2], same[n - 1]),
            }
        }
        [one] => {
            let run = crate::runs_read::find(runs, one)?;
            let same = of_script(run);
            let latest = same[same.len() - 1];
            if latest.name != run.name {
                (run, latest)
            } else if same.len() > 1 {
                (same[same.len() - 2], run)
            } else {
                return Err(only(run));
            }
        }
        [one, other] => {
            let first = crate::runs_read::find(runs, one)?;
            let second = crate::runs_read::find(runs, other)?;
            if at(first) == at(second) {
                return Err(format!(
                    "`{one}` and `{other}` name the same run, `{}`",
                    first.name
                ));
            }
            (first, second)
        }
        _ => return Err("`zeff runs diff` compares two runs".to_string()),
    };
    for run in [first, second] {
        if let Kept::Early(early) = &run.kept {
            return Err(format!(
                "`{}` is a record of Zeff {}, which keeps no hash of a result to compare: `zeff runs diff` compares runs of 0.11.0 and later",
                run.name, early.engine
            ));
        }
    }
    Ok((first, second))
}

/// A file as a difference says it: its size and the beginning of its hash.
fn file_text(bytes: u64, hash: &str) -> String {
    format!("{} ({})", size_text(bytes), short_hash(hash))
}

fn file_json(bytes: u64, hash: &str) -> Json {
    Json::object(vec![
        ("bytes", Json::int(bytes as i64)),
        ("hash", Json::text(hash)),
    ])
}

/// The seeds of a run in words: `7 (set at statement 1)`, `none`.
fn seeds_text(record: &Record) -> String {
    if record.seeds.is_empty() {
        return "none".to_string();
    }
    record
        .seeds
        .iter()
        .map(|seed| {
            if seed.chosen {
                format!(
                    "{} (chosen by the engine at statement {})",
                    seed.seed, seed.statement
                )
            } else {
                format!("{} (set at statement {})", seed.seed, seed.statement)
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn seeds_json(record: &Record) -> Json {
    Json::Array(
        record
            .seeds
            .iter()
            .map(|seed| {
                Json::object(vec![
                    ("statement", Json::count(seed.statement)),
                    ("seed", Json::int(seed.seed)),
                    ("chosen", Json::Bool(seed.chosen)),
                ])
            })
            .collect(),
    )
}

fn asked_text(record: &Record) -> String {
    match &record.asked {
        None => "the whole script".to_string(),
        Some(asked) => format!(
            "statements {}",
            asked
                .iter()
                .map(|at| at.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn asked_json(record: &Record) -> Json {
    record.asked.as_ref().map_or(Json::Null, |asked| {
        Json::Array(asked.iter().map(|at| Json::count(*at)).collect())
    })
}

/// The statements of two runs paired: by the name each binds; a statement that binds none
/// by its key where both runs took one and they agree, and then by its place among the
/// statements that bind none and are left. A statement of one run alone is paired with
/// `None`. The pairs follow the second run's statements, then those of the first alone.
fn paired<'r>(
    first: &'r [StatementRecord],
    second: &'r [StatementRecord],
) -> Vec<(Option<&'r StatementRecord>, Option<&'r StatementRecord>)> {
    // Each statement's tag: its name with how many times the name was bound before, or its
    // place among the statements that bind none.
    fn tags(statements: &[StatementRecord]) -> Vec<(Option<String>, usize)> {
        let mut seen: Vec<(Option<String>, usize)> = Vec::new();
        statements
            .iter()
            .map(|statement| {
                let name = statement.name.clone();
                let times = seen.iter().filter(|(other, _)| *other == name).count();
                seen.push((name.clone(), times));
                (name, times)
            })
            .collect()
    }
    let mut used = vec![false; first.len()];
    let mut found: Vec<Option<usize>> = vec![None; second.len()];
    // Named statements, by their names.
    let first_tags = tags(first);
    for (at, tag) in tags(second).iter().enumerate() {
        if tag.0.is_some() {
            found[at] = first_tags.iter().position(|other| other == tag);
        }
    }
    for at in found.iter().flatten() {
        used[*at] = true;
    }
    // Statements that bind no name, by their keys.
    for (at, statement) in second.iter().enumerate() {
        let Some(key) = statement.key.as_ref().filter(|_| statement.name.is_none()) else {
            continue;
        };
        let same = (0..first.len()).find(|&other| {
            !used[other] && first[other].name.is_none() && first[other].key.as_ref() == Some(key)
        });
        if let Some(other) = same {
            used[other] = true;
            found[at] = Some(other);
        }
    }
    // And those left, by their places.
    for (at, statement) in second.iter().enumerate() {
        if statement.name.is_some() || found[at].is_some() {
            continue;
        }
        let next = (0..first.len()).find(|&other| !used[other] && first[other].name.is_none());
        if let Some(other) = next {
            used[other] = true;
            found[at] = Some(other);
        }
    }
    let mut pairs: Vec<_> = second
        .iter()
        .zip(&found)
        .map(|(statement, at)| (at.map(|at| &first[at]), Some(statement)))
        .collect();
    for (at, statement) in first.iter().enumerate() {
        if !used[at] {
            pairs.push((Some(statement), None));
        }
    }
    pairs
}

/// A statement as a difference names it: `` `m` (line 2) ``, `` `m` (line 2, then 3) ``, `the
/// statement at line 4`.
fn statement_label(first: Option<&StatementRecord>, second: Option<&StatementRecord>) -> String {
    let lines = match (first, second) {
        (Some(a), Some(b)) if a.line != b.line => format!("line {}, then {}", a.line, b.line),
        (Some(one), _) | (None, Some(one)) => format!("line {}", one.line),
        (None, None) => String::new(),
    };
    match first.or(second).and_then(|s| s.name.as_deref()) {
        Some(name) => format!("`{name}` ({lines})"),
        None => format!("the statement at {lines}"),
    }
}

/// A sentence begun with a capital: `the statement at line 3 ran` → `The statement ...`.
fn capital(sentence: String) -> String {
    let mut letters = sentence.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => sentence,
    }
}

fn statement_members(
    first: Option<&StatementRecord>,
    second: Option<&StatementRecord>,
    what: &str,
) -> Vec<(&'static str, Json)> {
    let line = |s: Option<&StatementRecord>| s.map_or(Json::Null, |s| Json::int(i64::from(s.line)));
    vec![
        (
            "name",
            Json::optional_text(first.or(second).and_then(|s| s.name.as_deref())),
        ),
        ("what", Json::text(what)),
        ("first_line", line(first)),
        ("second_line", line(second)),
    ]
}

fn result_json(statement: &StatementRecord) -> Json {
    Json::object(vec![
        ("result", Json::text(result_text(statement))),
        ("hash", Json::optional_text(statement.result.as_deref())),
    ])
}

/// How the sentences of a comparison name its two runs: `the first run`, `the second run`
/// for `zeff runs diff`, and `the author's run`, `the new run` for `zeff verify`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sides {
    /// `first` in `the first run`.
    pub first: &'static str,
    pub second: &'static str,
    /// `the first run's script`.
    pub first_script: &'static str,
    pub second_script: &'static str,
}

impl Sides {
    /// Two runs of a project, in the order given.
    pub const IN_ORDER: Sides = Sides {
        first: "first",
        second: "second",
        first_script: "the first run's script",
        second_script: "the second run's script",
    };
}

/// What differs between the runs `first` and `second` record, in the order of a shown run:
/// how they ended, the engine, the script, the options, the seeds, the clock, the files
/// read and written, the statements and the messages.
pub fn differences(first: &Record, second: &Record) -> Vec<Difference> {
    differences_of(first, second, Sides::IN_ORDER)
}

/// [`differences`], its sentences naming the two runs as `sides` says.
pub fn differences_of(first: &Record, second: &Record, sides: Sides) -> Vec<Difference> {
    let mut found = Vec::new();
    let then = |a: &str, b: &str| format!("{a}, then {b}");

    // How each ended: the words follow from the exit code, and say more.
    let first_ended = ended(&Kept::Record(Box::new(first.clone())));
    let second_ended = ended(&Kept::Record(Box::new(second.clone())));
    if first_ended != second_ended {
        found.push(Difference::new(
            "ended",
            format!(
                "How the run ended: {} (exit code {}), then {} (exit code {}).",
                first_ended, first.exit_code, second_ended, second.exit_code
            ),
            vec![
                (
                    "first",
                    Json::object(vec![
                        ("ended", Json::text(&first_ended)),
                        ("exit_code", Json::int(i64::from(first.exit_code))),
                    ]),
                ),
                (
                    "second",
                    Json::object(vec![
                        ("ended", Json::text(&second_ended)),
                        ("exit_code", Json::int(i64::from(second.exit_code))),
                    ]),
                ),
            ],
        ));
    }

    // The engine.
    if first.engine != second.engine {
        found.push(Difference::new(
            "engine",
            format!(
                "The engine was {}.",
                then(&engine_text(&first.engine), &engine_text(&second.engine))
            ),
            vec![
                ("first", Json::text(engine_text(&first.engine))),
                ("second", Json::text(engine_text(&second.engine))),
            ],
        ));
    }

    // The script and its text.
    if first.script != second.script {
        found.push(Difference::new(
            "script",
            format!("The script was {}.", then(&first.script, &second.script)),
            vec![
                ("what", Json::text("script")),
                ("first", Json::text(&first.script)),
                ("second", Json::text(&second.script)),
            ],
        ));
    }
    if first.script_hash != second.script_hash {
        found.push(Difference::new(
            "script",
            format!(
                "The script's text changed: {}.",
                then(
                    &short_hash(&first.script_hash),
                    &short_hash(&second.script_hash)
                )
            ),
            vec![
                ("what", Json::text("text")),
                ("first", Json::text(&first.script_hash)),
                ("second", Json::text(&second.script_hash)),
            ],
        ));
    }
    if first.order != second.order {
        let listed = |order: &[String]| match order {
            [] => "in no order".to_string(),
            scripts => format!("in the order {}", scripts.join(", ")),
        };
        let as_json = |order: &[String]| Json::Array(order.iter().map(Json::text).collect());
        found.push(Difference::new(
            "script",
            format!(
                "The project listed its scripts {}.",
                then(&listed(&first.order), &listed(&second.order))
            ),
            vec![
                ("what", Json::text("order")),
                ("first", as_json(&first.order)),
                ("second", as_json(&second.order)),
            ],
        ));
    }

    // The options.
    if first.asked != second.asked {
        found.push(Difference::new(
            "options",
            format!(
                "The run was of {}.",
                then(&asked_text(first), &asked_text(second))
            ),
            vec![
                ("what", Json::text("asked")),
                ("first", asked_json(first)),
                ("second", asked_json(second)),
            ],
        ));
    }
    if first.options.width != second.options.width {
        found.push(Difference::new(
            "options",
            format!(
                "The width was {}.",
                then(
                    &first.options.width.to_string(),
                    &second.options.width.to_string()
                )
            ),
            vec![
                ("what", Json::text("width")),
                ("first", Json::count(first.options.width)),
                ("second", Json::count(second.options.width)),
            ],
        ));
    }
    if first.options.deny_warnings != second.options.deny_warnings {
        let said = |deny: bool| {
            if deny {
                "refused (--deny-warnings)"
            } else {
                "allowed"
            }
        };
        found.push(Difference::new(
            "options",
            format!(
                "Warnings were {}.",
                then(
                    said(first.options.deny_warnings),
                    said(second.options.deny_warnings)
                )
            ),
            vec![
                ("what", Json::text("deny_warnings")),
                ("first", Json::Bool(first.options.deny_warnings)),
                ("second", Json::Bool(second.options.deny_warnings)),
            ],
        ));
    }
    if first.options.memory != second.options.memory {
        let said = |memory: Option<u64>| memory.map_or("none".to_string(), size_text);
        let json = |memory: Option<u64>| memory.map_or(Json::Null, |bytes| Json::int(bytes as i64));
        found.push(Difference::new(
            "options",
            format!(
                "The memory budget was {}.",
                then(&said(first.options.memory), &said(second.options.memory))
            ),
            vec![
                ("what", Json::text("memory")),
                ("first", json(first.options.memory)),
                ("second", json(second.options.memory)),
            ],
        ));
    }

    // The seeds.
    if first.seeds != second.seeds {
        found.push(Difference::new(
            "seeds",
            format!(
                "The seeds were {}.",
                then(&seeds_text(first), &seeds_text(second))
            ),
            vec![("first", seeds_json(first)), ("second", seeds_json(second))],
        ));
    }

    // The clock, reading by reading.
    let readings = first.clock.len().max(second.clock.len());
    for at in 0..readings {
        let (a, b) = (first.clock.get(at), second.clock.get(at));
        if a == b {
            continue;
        }
        let said = |read: &crate::run_record::ClockRead| {
            format!("{}() at statement {}", read.function, read.statement)
        };
        let json = |read: Option<&crate::run_record::ClockRead>| {
            read.map_or(Json::Null, |read| {
                Json::object(vec![
                    ("statement", Json::count(read.statement)),
                    ("function", Json::text(&read.function)),
                    ("value", Json::text(&read.value)),
                ])
            })
        };
        let sentence = match (a, b) {
            (Some(a), Some(b)) if a.function == b.function && a.statement == b.statement => {
                format!("{} gave {}.", said(a), then(&a.value, &b.value))
            }
            (Some(a), Some(b)) => format!(
                "The clock was read by {} and gave {}, then by {} and gave {}.",
                said(a),
                a.value,
                said(b),
                b.value
            ),
            (Some(a), None) => format!(
                "The clock was read by {}, which gave {}, in the {} run alone.",
                said(a),
                a.value,
                sides.first
            ),
            (None, Some(b)) => format!(
                "The clock was read by {}, which gave {}, in the {} run alone.",
                said(b),
                b.value,
                sides.second
            ),
            (None, None) => continue,
        };
        found.push(Difference::new(
            "clock",
            sentence,
            vec![("first", json(a)), ("second", json(b))],
        ));
    }

    // The files read, by their paths.
    let read = |record: &Record, path: &str| {
        record
            .read
            .iter()
            .find(|file| file.path == path)
            .map(|file| (file.bytes, file.hash.clone()))
    };
    let wrote = |record: &Record, path: &str| {
        record
            .wrote
            .iter()
            .find(|file| file.path == path)
            .map(|file| (file.bytes, file.hash.clone()))
    };
    for (part, verb, paths, of) in [
        (
            "read",
            "read",
            paths(
                first.read.iter().map(|f| f.path.as_str()),
                second.read.iter().map(|f| f.path.as_str()),
            ),
            &read as &dyn Fn(&Record, &str) -> Option<(u64, String)>,
        ),
        (
            "wrote",
            "written",
            paths(
                first.wrote.iter().map(|f| f.path.as_str()),
                second.wrote.iter().map(|f| f.path.as_str()),
            ),
            &wrote,
        ),
    ] {
        for path in paths {
            let (a, b) = (of(first, &path), of(second, &path));
            let json = |file: &Option<(u64, String)>| {
                file.as_ref()
                    .map_or(Json::Null, |(bytes, hash)| file_json(*bytes, hash))
            };
            let sentence = match (&a, &b) {
                (Some((_, x)), Some((_, y))) if x == y => continue,
                (Some((m, x)), Some((n, y))) => format!(
                    "{path} {}: {}.",
                    if part == "read" {
                        "changed between the runs"
                    } else {
                        "was written with other bytes"
                    },
                    then(&file_text(*m, x), &file_text(*n, y))
                ),
                (Some(_), None) => format!("{path} was {verb} by the {} run alone.", sides.first),
                (None, Some(_)) => {
                    format!("{path} was {verb} by the {} run alone.", sides.second)
                }
                (None, None) => continue,
            };
            found.push(Difference::new(
                part,
                sentence,
                vec![
                    ("path", Json::text(&path)),
                    ("first", json(&a)),
                    ("second", json(&b)),
                ],
            ));
        }
    }

    // The changes each run made to its files and folders, as a run from nothing would make
    // them: what one run cleared away of an earlier run's is no difference between the two.
    // The changes of one kind to one path are paired in the order made.
    let (ours, theirs) = (from_nothing(&first.changes), from_nothing(&second.changes));
    let same_place =
        |a: &FileChange, b: &FileChange| a.what == b.what && a.path == b.path && a.to == b.to;
    let mut theirs_left: Vec<Option<&FileChange>> = theirs.iter().map(Some).collect();
    let mut pairs: Vec<(Option<&FileChange>, Option<&FileChange>)> = Vec::new();
    for change in &ours {
        let at = theirs_left
            .iter()
            .position(|other| other.is_some_and(|other| same_place(change, other)));
        pairs.push((Some(change), at.and_then(|at| theirs_left[at].take())));
    }
    pairs.extend(theirs_left.into_iter().flatten().map(|b| (None, Some(b))));
    for (a, b) in pairs {
        let Some(change) = a.or(b) else {
            continue;
        };
        let to = change.to.as_deref().unwrap_or("");
        let done = match change.what.as_str() {
            "move" => format!("{} was moved to {to}", change.path),
            "copy" => format!("{} was copied to {to}", change.path),
            "remove" => format!("{} was removed", change.path),
            "make_folder" => format!("{} was made", change.path),
            other => format!("{} was changed ({other})", change.path),
        };
        let hash =
            |hash: &Option<String>| hash.as_deref().map_or("no file".to_string(), short_hash);
        let sentence = match (a, b) {
            (Some(x), Some(y)) if x.before == y.before && x.after == y.after => continue,
            (Some(x), Some(y)) if x.after != y.after => format!(
                "{done} with other bytes: {}.",
                then(&hash(&x.after), &hash(&y.after))
            ),
            (Some(x), Some(y)) if change.what == "remove" => format!(
                "{done} with other bytes: {}.",
                then(&hash(&x.before), &hash(&y.before))
            ),
            (Some(x), Some(y)) => format!(
                "{done} in place of another file: {}.",
                then(&hash(&x.before), &hash(&y.before))
            ),
            (Some(_), None) => format!("{done} by the {} run alone.", sides.first),
            (None, _) => format!("{done} by the {} run alone.", sides.second),
        };
        let json = |change: Option<&FileChange>| {
            change.map_or(Json::Null, |change| {
                Json::object(vec![
                    ("before", Json::optional_text(change.before.as_deref())),
                    ("after", Json::optional_text(change.after.as_deref())),
                ])
            })
        };
        found.push(Difference::new(
            "changed",
            sentence,
            vec![
                ("what", Json::text(&change.what)),
                ("path", Json::text(&change.path)),
                ("to", Json::optional_text(change.to.as_deref())),
                ("first", json(a)),
                ("second", json(b)),
            ],
        ));
    }

    // The statements, paired.
    for (a, b) in paired(&first.statements, &second.statements) {
        let label = statement_label(a, b);
        let mut push = |what: &str, sentence: String, first: Json, second: Json| {
            let mut members = statement_members(a, b, what);
            members.push(("first", first));
            members.push(("second", second));
            found.push(Difference::new("statement", capital(sentence), members));
        };
        match (a, b) {
            (Some(x), None) => push(
                "only",
                format!("{label} is in {} alone.", sides.first_script),
                result_json(x),
                Json::Null,
            ),
            (None, Some(y)) => push(
                "only",
                format!("{label} is in {} alone.", sides.second_script),
                Json::Null,
                result_json(y),
            ),
            (Some(x), Some(y)) if x.ran != y.ran => push(
                "ran",
                format!(
                    "{label} ran in the {} run alone.",
                    if x.ran { sides.first } else { sides.second }
                ),
                Json::Bool(x.ran),
                Json::Bool(y.ran),
            ),
            (Some(x), Some(y)) if x.failed != y.failed => push(
                "failed",
                format!(
                    "{label} failed in the {} run alone.",
                    if x.failed { sides.first } else { sides.second }
                ),
                Json::Bool(x.failed),
                Json::Bool(y.failed),
            ),
            // Both ran, or neither did; both failed, or neither did.
            (Some(x), Some(y)) => {
                // A statement with no value, as `print(m)` is, is said by what it printed.
                let valued = x.ty.is_some() || y.ty.is_some();
                if let (true, Some(r), Some(s)) = (valued, &x.result, &y.result)
                    && r != s
                {
                    push(
                        "result",
                        format!(
                            "The result of {label} differs: {} ({}), then {} ({}).",
                            result_text(x),
                            short_hash(r),
                            result_text(y),
                            short_hash(s)
                        ),
                        result_json(x),
                        result_json(y),
                    );
                }
                if x.printed != y.printed {
                    let said = |printed: &Option<String>| {
                        printed.as_deref().map_or("nothing".to_string(), short_hash)
                    };
                    push(
                        "printed",
                        format!(
                            "What {label} printed differs: {}.",
                            then(&said(&x.printed), &said(&y.printed))
                        ),
                        Json::optional_text(x.printed.as_deref()),
                        Json::optional_text(y.printed.as_deref()),
                    );
                }
            }
            _ => {}
        }
    }

    // The messages one run gave and the other did not, matched by what they say and not by
    // their lines, so that a statement moved down the script says what it said.
    let said = |message: &Message| {
        (
            message.severity.clone(),
            message.code.clone(),
            message.message.clone(),
        )
    };
    let mut second_left: Vec<Option<&Message>> = second.messages.iter().map(Some).collect();
    let mut first_alone = Vec::new();
    for message in &first.messages {
        let found_at = second_left
            .iter()
            .position(|other| other.is_some_and(|other| said(other) == said(message)));
        match found_at {
            Some(at) => second_left[at] = None,
            None => first_alone.push(message),
        }
    }
    let message_json = |message: &Message, script: &str| {
        Json::object(vec![
            ("severity", Json::text(&message.severity)),
            (
                "code",
                Json::optional_text(Some(message.code.as_str()).filter(|c| !c.is_empty())),
            ),
            (
                "line",
                message
                    .line
                    .map_or(Json::Null, |line| Json::int(i64::from(line))),
            ),
            ("message", Json::text(&message.message)),
            ("text", Json::text(message_text(message, script))),
        ])
    };
    for message in first_alone {
        found.push(Difference::new(
            "message",
            format!(
                "The {} run alone said {}",
                sides.first,
                message_text(message, &first.script)
            ),
            vec![
                ("first", message_json(message, &first.script)),
                ("second", Json::Null),
            ],
        ));
    }
    for message in second_left.into_iter().flatten() {
        found.push(Difference::new(
            "message",
            format!(
                "The {} run alone said {}",
                sides.second,
                message_text(message, &second.script)
            ),
            vec![
                ("first", Json::Null),
                ("second", message_json(message, &second.script)),
            ],
        ));
    }
    found
}

/// The paths of two lists, each once, the first list's order and then the second's.
fn paths<'a>(
    first: impl Iterator<Item = &'a str>,
    second: impl Iterator<Item = &'a str>,
) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for path in first.chain(second) {
        if !all.iter().any(|seen| seen == path) {
            all.push(path.to_string());
        }
    }
    all
}

fn record(run: &Run) -> &Record {
    match &run.kept {
        Kept::Record(record) => record,
        Kept::Early(_) => unreachable!("`pair` refuses an early record"),
    }
}

/// The parts in the order they are said, each with the word that heads it.
const PARTS: [(&str, &str); 11] = [
    ("ended", "ended"),
    ("engine", "engine"),
    ("script", "script"),
    ("options", "options"),
    ("seeds", "seeds"),
    ("clock", "clock"),
    ("read", "read"),
    ("wrote", "wrote"),
    ("changed", "changed"),
    ("statement", "statements"),
    ("message", "messages"),
];

/// `zeff runs diff`: the two runs, and what differs between them in sentences under the
/// part of the record each is in; or that they agree.
pub fn diff_text(first: &Run, second: &Run) -> String {
    let (a, b) = (record(first), record(second));
    let mut out = if a.script == b.script {
        format!(
            "run {} against run {}, both of {}\n",
            first.name, second.name, a.script
        )
    } else {
        format!(
            "run {} of {} against run {} of {}\n",
            first.name, a.script, second.name, b.script
        )
    };
    let found = differences(a, b);
    if found.is_empty() {
        out.push_str(
            "\nThe two runs agree: the same engine, script, options, seeds, readings of the clock, files, results and messages.\n",
        );
        return out;
    }
    out.push_str(&format!(
        "\n{} {}\n",
        found.len(),
        if found.len() == 1 {
            "difference"
        } else {
            "differences"
        }
    ));
    for (part, word) in PARTS {
        let of_part: Vec<&Difference> = found.iter().filter(|d| d.part == part).collect();
        if of_part.is_empty() {
            continue;
        }
        out.push_str(&format!("\n{word}\n"));
        for difference in of_part {
            out.push_str(&format!("  {}\n", difference.sentence));
        }
    }
    out
}

/// `zeff runs diff --format json`: one line of type `runs_diff`, with the two runs, whether
/// they agree, and each difference with its part, what it is of, both values and its
/// sentence.
pub fn diff_json(first: &Run, second: &Run) -> String {
    let (a, b) = (record(first), record(second));
    let found = differences(a, b);
    let run = |run: &Run, record: &Record| {
        Json::object(vec![
            ("run", Json::text(&run.name)),
            ("script", Json::text(&record.script)),
        ])
    };
    Json::object(vec![
        ("type", Json::text("runs_diff")),
        ("first", run(first, a)),
        ("second", run(second, b)),
        ("agree", Json::Bool(found.is_empty())),
        (
            "differences",
            Json::Array(found.iter().map(Difference::json).collect()),
        ),
    ])
    .line()
}
