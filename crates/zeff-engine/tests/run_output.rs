//! What a run printed and said, kept beside its record, and the last output of a script given
//! without a run (open decisions #175, C2, and #179; release 0.11.0, step 31).

use std::path::Path;
use zeff_engine::fs::{FileSystem, MemoryFileSystem};
use zeff_engine::project::Project;
use zeff_engine::result_schema::json::Json;
use zeff_engine::run::{Outcome, RunOptions, run_script_with};
use zeff_engine::run_output;
use zeff_engine::run_record::{Build, Record, keep};

/// 22 November 2026, 14:03:22, as the clock gives it: microseconds since 1970.
const A_SUNDAY: i64 = 1_795_356_202_000_000;
const MINUTE: i64 = 60_000_000;
const MAIN: &str = "scripts/main.zeff";

fn a_project(clock: Option<i64>) -> (MemoryFileSystem, Project) {
    let fs = MemoryFileSystem::new();
    fs.add_file(
        "/p/zeff.toml",
        format!(
            "[project]\nname = \"p\"\nzeff = \"{}\"\nedition = \"preview\"\n",
            zeff_engine::VERSION
        ),
    );
    if let Some(clock) = clock {
        fs.set_clock(clock);
    }
    let project = Project::open(&fs, Path::new("/p")).expect("the project opens");
    (fs, project)
}

/// Run `text` as `script`, whole or only the statements `asked`, and keep the run's record
/// with its output beside it, as `zeff run` and the browser's host do.
fn run(
    fs: &MemoryFileSystem,
    project: &Project,
    script: &str,
    text: &str,
    asked: Option<Vec<usize>>,
) -> (Outcome, Record) {
    let registry = zeff_engine::registry::registry().expect("the registry builds");
    let options = RunOptions {
        hash_results: true,
        result_keys: true,
        statements: asked,
        ..RunOptions::default()
    };
    let outcome = run_script_with(fs, project, script, text, &options);
    let (mut record, facts) = Record::with_facts(
        fs,
        project,
        script,
        text,
        &outcome,
        &options,
        Build::plain("source"),
        registry,
    );
    keep(fs, &project.root, &mut record).expect("the record is kept");
    let setting = zeff_engine::run::setting_of(project, SCRIPT, &options);
    run_output::keep(fs, &project.root, &record, &facts, &setting).expect("the output is kept");
    (outcome, record)
}

fn text_at<'a>(value: &'a Json, name: &str) -> Option<&'a str> {
    value.get(name).and_then(Json::as_str)
}

fn statements(last: &Json) -> &[Json] {
    last.get("statements")
        .and_then(Json::as_array)
        .expect("the statements")
}

fn keys_of(record: &Record) -> Vec<Option<String>> {
    record
        .statements
        .iter()
        .map(|statement| statement.key.clone())
        .collect()
}

const SCRIPT: &str =
    "let d = frame(x = [1.0, 2, 3, 4])\nlet m = d.mean(x)\nprint(m)\nprint(d.sum(x))\n";

#[test]
fn the_last_output_of_a_script_is_given_without_a_run() {
    let (fs, project) = a_project(Some(A_SUNDAY));
    assert!(
        run_output::last(&fs, &project.root, MAIN).is_none(),
        "nothing before the first run"
    );
    let (outcome, record) = run(&fs, &project, MAIN, SCRIPT, None);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert_eq!(outcome.output.stdout, "2.5\n10\n");
    // The output is beside the record, and the record's folder holds the two.
    let folder = Path::new("/p/.zeff/runs/2026-11-22T14-03-22");
    let mut names = fs.list(folder).expect("the run's folder");
    names.sort();
    assert_eq!(names, ["output.json", "run.json"]);
    // The clock moves on, and nothing runs: the last output is what the run gave, with the
    // run it is from and when each statement began.
    fs.set_clock(A_SUNDAY + 90 * MINUTE);
    let last = run_output::last(&fs, &project.root, MAIN).expect("the last output");
    assert_eq!(text_at(&last, "type"), Some("last_run"));
    assert_eq!(text_at(&last, "script"), Some(MAIN));
    assert_eq!(text_at(&last, "run"), Some("2026-11-22T14-03-22"));
    assert_eq!(text_at(&last, "on"), Some("2026-11-22"));
    assert_eq!(text_at(&last, "at"), Some("14:03:22"));
    assert_eq!(
        text_at(&last, "script_hash"),
        Some(record.script_hash.as_str())
    );
    assert_eq!(last.get("exit_code").and_then(Json::as_int), Some(0));
    assert_eq!(last.get("asked"), Some(&Json::Null));
    let told = statements(&last);
    assert_eq!(told.len(), 4);
    let printed: Vec<&str> = told
        .iter()
        .map(|statement| text_at(statement, "stdout").expect("what it printed"))
        .collect();
    assert_eq!(printed, ["", "", "2.5\n", "10\n"]);
    for (statement, recorded) in told.iter().zip(&record.statements) {
        assert_eq!(text_at(statement, "run"), Some("2026-11-22T14-03-22"));
        assert_eq!(statement.get("ran"), Some(&Json::Bool(true)));
        assert_eq!(statement.get("cached"), Some(&Json::Bool(false)));
        // When it began is the record's, to the microsecond, and so are its key and the
        // hash of its result.
        assert_eq!(text_at(statement, "began"), recorded.began.as_deref());
        assert!(
            text_at(statement, "began")
                .is_some_and(|began| began.starts_with("2026-11-22T14:03:22"))
        );
        assert_eq!(text_at(statement, "key"), recorded.key.as_deref());
        assert!(text_at(statement, "key").is_some_and(|key| key.starts_with("blake3:")));
        assert_eq!(text_at(statement, "result"), recorded.result.as_deref());
    }
    assert_eq!(text_at(&told[1], "name"), Some("m"));
    assert_eq!(text_at(&told[1], "type"), Some("Float"));
    // Asked again it is the same, byte for byte: nothing was run and nothing was written.
    assert_eq!(
        run_output::last(&fs, &project.root, MAIN).map(|last| last.line()),
        Some(last.line())
    );
    assert_eq!(fs.list(Path::new("/p/.zeff/runs")).unwrap().len(), 1);
    // Another script has no output, and its runs do not hide this one's.
    assert!(run_output::last(&fs, &project.root, "scripts/other.zeff").is_none());
    let (_, other) = run(&fs, &project, "scripts/other.zeff", "print(7)\n", None);
    let still = run_output::last(&fs, &project.root, MAIN).expect("the last output");
    assert_eq!(still.line(), last.line());
    let of_other = run_output::last(&fs, &project.root, "scripts/other.zeff").expect("its own");
    assert_eq!(text_at(&of_other, "run"), Some(other.id.as_str()));
    assert_eq!(text_at(&statements(&of_other)[0], "stdout"), Some("7\n"));
}

#[test]
fn the_last_output_is_of_the_last_run_and_holds_what_stopped_it() {
    let (fs, project) = a_project(Some(A_SUNDAY));
    run(&fs, &project, MAIN, SCRIPT, None);
    fs.set_clock(A_SUNDAY + MINUTE);
    let stopping = "let d = frame(x = [1.0, 2, 3, 4])\nprint(d.mean(x))\nassert(d.sum(x) > 100, \"too small\")\nprint(d.sum(x))\n";
    let (outcome, record) = run(&fs, &project, MAIN, stopping, None);
    assert_eq!(outcome.exit_code, 1);
    let last = run_output::last(&fs, &project.root, MAIN).expect("the last output");
    assert_eq!(text_at(&last, "run"), Some(record.id.as_str()));
    assert_eq!(text_at(&last, "at"), Some("14:04:22"));
    assert_eq!(last.get("exit_code").and_then(Json::as_int), Some(1));
    let told = statements(&last);
    assert_eq!(text_at(&told[1], "stdout"), Some("2.5\n"));
    // The statement that stopped the run carries its error; the one after it did not run,
    // and is from no run: what the earlier run of another text printed is not shown.
    let error = told[2].get("error").expect("the error");
    assert_eq!(text_at(error, "code"), Some("Z0001"));
    assert!(text_at(&told[2], "stderr").is_some_and(|said| said.contains("too small")));
    assert_eq!(told[3].get("ran"), Some(&Json::Bool(false)));
    assert_eq!(told[3].get("run"), Some(&Json::Null));
    assert_eq!(told[3].get("began"), Some(&Json::Null));
    assert_eq!(text_at(&told[3], "stdout"), Some(""));
}

#[test]
fn a_statement_a_partial_run_left_out_is_given_from_the_run_before() {
    let (fs, project) = a_project(Some(A_SUNDAY));
    let text = "let a = 2\nprint(a)\nlet b = 5\nprint(b * 2)\n";
    let (_, whole) = run(&fs, &project, MAIN, text, None);
    // Two partial runs follow: the last statement with what it needs, then the second.
    fs.set_clock(A_SUNDAY + MINUTE);
    let (_, first) = run(&fs, &project, MAIN, text, Some(vec![4]));
    fs.set_clock(A_SUNDAY + 2 * MINUTE);
    let (outcome, second) = run(&fs, &project, MAIN, text, Some(vec![2]));
    assert_eq!(outcome.output.stdout, "2\n");
    let last = run_output::last(&fs, &project.root, MAIN).expect("the last output");
    assert_eq!(text_at(&last, "run"), Some(second.id.as_str()));
    assert_eq!(last.get("asked"), Some(&Json::Array(vec![Json::count(2)])));
    let from: Vec<Option<&str>> = statements(&last)
        .iter()
        .map(|statement| text_at(statement, "run"))
        .collect();
    assert_eq!(
        from,
        [
            Some(second.id.as_str()),
            Some(second.id.as_str()),
            Some(first.id.as_str()),
            Some(first.id.as_str()),
        ]
    );
    let began: Vec<&str> = statements(&last)
        .iter()
        .map(|statement| &text_at(statement, "began").expect("when it began")[..19])
        .collect();
    assert_eq!(
        began,
        [
            "2026-11-22T14:05:22",
            "2026-11-22T14:05:22",
            "2026-11-22T14:04:22",
            "2026-11-22T14:04:22",
        ]
    );
    let printed: Vec<&str> = statements(&last)
        .iter()
        .map(|statement| text_at(statement, "stdout").unwrap())
        .collect();
    assert_eq!(printed, ["", "2\n", "", "10\n"]);
    // A partial run that is the only run of this text: the statements it left out are from
    // no run, though an earlier run of another text ran statements at their places.
    fs.set_clock(A_SUNDAY + 3 * MINUTE);
    let changed = "let a = 3\nprint(a)\nlet b = 5\nprint(b * 2)\n";
    let (_, third) = run(&fs, &project, MAIN, changed, Some(vec![2]));
    let last = run_output::last(&fs, &project.root, MAIN).expect("the last output");
    let from: Vec<Option<&str>> = statements(&last)
        .iter()
        .map(|statement| text_at(statement, "run"))
        .collect();
    assert_eq!(
        from,
        [Some(third.id.as_str()), Some(third.id.as_str()), None, None]
    );
    assert_eq!(text_at(&statements(&last)[1], "stdout"), Some("3\n"));
    assert_eq!(text_at(&statements(&last)[3], "stdout"), Some(""));
    // And a whole run after it is the whole of the last output.
    fs.set_clock(A_SUNDAY + 4 * MINUTE);
    let (_, fourth) = run(&fs, &project, MAIN, changed, None);
    let last = run_output::last(&fs, &project.root, MAIN).expect("the last output");
    assert!(
        statements(&last)
            .iter()
            .all(|statement| text_at(statement, "run") == Some(fourth.id.as_str()))
    );
    assert_ne!(whole.id, fourth.id);
}

#[test]
fn a_run_recorded_with_no_output_hides_the_outputs_before_it() {
    let (fs, project) = a_project(Some(A_SUNDAY));
    run(&fs, &project, MAIN, SCRIPT, None);
    // A later run of the script whose output was not kept, as by an engine before this step
    // or on a disk that filled: what the older run printed is not the last output.
    fs.set_clock(A_SUNDAY + MINUTE);
    let registry = zeff_engine::registry::registry().unwrap();
    let options = RunOptions::default();
    let outcome = run_script_with(&fs, &project, MAIN, SCRIPT, &options);
    let mut bare = Record::of(
        &fs,
        &project,
        MAIN,
        SCRIPT,
        &outcome,
        &options,
        Build::plain("source"),
        registry,
    );
    keep(&fs, &project.root, &mut bare).unwrap();
    assert!(run_output::last(&fs, &project.root, MAIN).is_none());
    // A run of another script with no output hides nothing of this one's.
    fs.set_clock(A_SUNDAY + 90_000_000);
    let (_, shown) = run(&fs, &project, MAIN, SCRIPT, None);
    fs.set_clock(A_SUNDAY + 100_000_000);
    let outcome = run_script_with(&fs, &project, "scripts/other.zeff", SCRIPT, &options);
    let mut of_other = Record::of(
        &fs,
        &project,
        "scripts/other.zeff",
        SCRIPT,
        &outcome,
        &options,
        Build::plain("source"),
        registry,
    );
    keep(&fs, &project.root, &mut of_other).unwrap();
    let last = run_output::last(&fs, &project.root, MAIN).expect("the last output");
    assert_eq!(text_at(&last, "run"), Some(shown.id.as_str()));
    assert!(run_output::last(&fs, &project.root, "scripts/other.zeff").is_none());
    // The same holds of an output of a version this engine does not know, and of one that
    // is not JSON; a folder that is no run is passed over.
    fs.set_clock(A_SUNDAY + 2 * MINUTE);
    let (_, newer) = run(&fs, &project, MAIN, SCRIPT, None);
    assert!(run_output::last(&fs, &project.root, MAIN).is_some());
    let file = format!("/p/.zeff/runs/{}/output.json", newer.id);
    let text = fs.read_to_string(Path::new(&file)).unwrap();
    assert!(text.contains("\"zeff_run_output\": 2,"), "{text}");
    fs.add_file(
        &file,
        text.replace("\"zeff_run_output\": 2,", "\"zeff_run_output\": 3,"),
    );
    assert!(run_output::last(&fs, &project.root, MAIN).is_none());
    fs.add_file(&file, "not json");
    assert!(run_output::last(&fs, &project.root, MAIN).is_none());
    fs.add_file(&file, text.clone());
    fs.add_file("/p/.zeff/runs/notes/output.json", text);
    let last = run_output::last(&fs, &project.root, MAIN).expect("the last output");
    assert_eq!(text_at(&last, "run"), Some(newer.id.as_str()));
}

#[test]
fn a_run_with_no_clock_is_undated_and_its_statements_began_at_no_time() {
    let (fs, project) = a_project(None);
    let (_, record) = run(&fs, &project, MAIN, SCRIPT, None);
    assert_eq!(record.id, "undated");
    let last = run_output::last(&fs, &project.root, MAIN).expect("the last output");
    assert_eq!(text_at(&last, "run"), Some("undated"));
    assert_eq!(last.get("on"), Some(&Json::Null));
    assert_eq!(last.get("at"), Some(&Json::Null));
    for statement in statements(&last) {
        assert_eq!(statement.get("began"), Some(&Json::Null));
        assert_eq!(text_at(statement, "run"), Some("undated"));
    }
    // A second run with no clock is numbered, and is the last.
    let (_, second) = run(&fs, &project, MAIN, "print(1)\n", None);
    assert_eq!(second.id, "undated-2");
    let last = run_output::last(&fs, &project.root, MAIN).expect("the last output");
    assert_eq!(text_at(&last, "run"), Some("undated-2"));
    assert_eq!(statements(&last).len(), 1);
}

#[test]
fn a_statement_is_given_from_the_latest_run_that_ran_it() {
    let (fs, project) = a_project(Some(A_SUNDAY));
    let text = "let a = 2\nprint(a)\nlet b = 5\nprint(b * 2)\n";
    let (_, whole) = run(&fs, &project, MAIN, text, None);
    // The same two statements run twice more, each time as a partial run.
    fs.set_clock(A_SUNDAY + MINUTE);
    let (_, first) = run(&fs, &project, MAIN, text, Some(vec![2]));
    fs.set_clock(A_SUNDAY + 2 * MINUTE);
    let (_, second) = run(&fs, &project, MAIN, text, Some(vec![2]));
    let last = run_output::last(&fs, &project.root, MAIN).expect("the last output");
    let from: Vec<Option<&str>> = statements(&last)
        .iter()
        .map(|statement| text_at(statement, "run"))
        .collect();
    // The two are from the latest run, not from the one before it, which ran them too; the
    // others are from the whole run, two runs back.
    assert_eq!(
        from,
        [
            Some(second.id.as_str()),
            Some(second.id.as_str()),
            Some(whole.id.as_str()),
            Some(whole.id.as_str()),
        ]
    );
    assert_ne!(first.id, second.id);
    assert!(
        statements(&last)
            .iter()
            .all(|statement| statement.get("ran") == Some(&Json::Bool(true)))
    );
}

#[test]
fn a_whole_run_that_stopped_shows_nothing_of_an_earlier_run_after_the_stop() {
    let (fs, project) = a_project(Some(A_SUNDAY));
    fs.add_file("/p/data/w.csv", "id,wage\n1,2.5\n2,4.5\n3,8.0\n");
    let text = "let d = import(\"data/w.csv\")\nprint(d.mean(wage))\nassert(d.mean(wage) < 6, \"too large\")\nprint(d.sum(wage))\n";
    let (outcome, _) = run(&fs, &project, MAIN, text, None);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert_eq!(outcome.output.stdout, "5\n15\n");
    // The data change and the same text is run whole again: it stops at the third
    // statement. The fourth did not run, and what it printed a run ago is not shown, though
    // that run was of the same text.
    fs.set_clock(A_SUNDAY + MINUTE);
    fs.add_file("/p/data/w.csv", "id,wage\n1,2.5\n2,4.5\n3,14.0\n");
    let (outcome, stopped) = run(&fs, &project, MAIN, text, None);
    assert_eq!(outcome.exit_code, 1);
    let last = run_output::last(&fs, &project.root, MAIN).expect("the last output");
    assert_eq!(text_at(&last, "run"), Some(stopped.id.as_str()));
    let told = statements(&last);
    assert_eq!(text_at(&told[1], "stdout"), Some("7\n"));
    assert_eq!(told[3].get("ran"), Some(&Json::Bool(false)));
    assert_eq!(told[3].get("run"), Some(&Json::Null));
    assert_eq!(text_at(&told[3], "stdout"), Some(""));
}

#[test]
fn a_whole_run_lets_go_of_the_outputs_it_replaces() {
    let (fs, project) = a_project(Some(A_SUNDAY));
    let text = "let a = 2\nprint(a)\nlet b = 5\nprint(b * 2)\n";
    let output_of = |record: &Record| format!("/p/.zeff/runs/{}/output.json", record.id);
    let record_of = |record: &Record| format!("/p/.zeff/runs/{}/run.json", record.id);
    let (_, first) = run(&fs, &project, MAIN, text, None);
    fs.set_clock(A_SUNDAY + MINUTE);
    let (_, other) = run(&fs, &project, "scripts/other.zeff", "print(7)\n", None);
    fs.set_clock(A_SUNDAY + 2 * MINUTE);
    let (_, partial) = run(&fs, &project, MAIN, text, Some(vec![2]));
    // A partial run lets go of nothing: the statements it left out are shown from the run
    // before it.
    for record in [&first, &other, &partial] {
        assert!(fs.is_file(Path::new(&output_of(record))), "{}", record.id);
    }
    // A whole run is the whole of the last output. The outputs of the script's runs before
    // it are never shown again, and are removed; their records stay, and so does the output
    // of another script.
    fs.set_clock(A_SUNDAY + 3 * MINUTE);
    let (_, second) = run(&fs, &project, MAIN, text, None);
    assert!(!fs.is_file(Path::new(&output_of(&first))));
    assert!(!fs.is_file(Path::new(&output_of(&partial))));
    assert!(fs.is_file(Path::new(&output_of(&second))));
    assert!(fs.is_file(Path::new(&output_of(&other))));
    for record in [&first, &other, &partial, &second] {
        assert!(fs.is_file(Path::new(&record_of(record))), "{}", record.id);
    }
    let last = run_output::last(&fs, &project.root, MAIN).expect("the last output");
    assert_eq!(text_at(&last, "run"), Some(second.id.as_str()));
    let of_other = run_output::last(&fs, &project.root, "scripts/other.zeff").expect("its own");
    assert_eq!(text_at(&of_other, "run"), Some(other.id.as_str()));
    // A whole run goes back no further than the whole run before it, which did the same in
    // its turn: an output older than that, put there by hand, is not looked for.
    let old = output_of(&first);
    let kept = fs.read_to_string(Path::new(&output_of(&second))).unwrap();
    fs.set_clock(A_SUNDAY + 4 * MINUTE);
    let (_, third) = run(&fs, &project, MAIN, text, None);
    fs.add_file(&old, kept);
    fs.set_clock(A_SUNDAY + 5 * MINUTE);
    let (_, fourth) = run(&fs, &project, MAIN, text, None);
    assert!(!fs.is_file(Path::new(&output_of(&third))));
    assert!(fs.is_file(Path::new(&old)));
    // A run named before the others, as after the clock was set back, removes nothing of
    // the runs named after it.
    fs.set_clock(A_SUNDAY - MINUTE);
    let (_, early) = run(&fs, &project, MAIN, text, None);
    assert!(fs.is_file(Path::new(&output_of(&fourth))));
    assert!(fs.is_file(Path::new(&output_of(&early))));
    let last = run_output::last(&fs, &project.root, MAIN).expect("the last output");
    assert_eq!(text_at(&last, "run"), Some(fourth.id.as_str()));
}

// ----- a statement's identity (C2) -----

#[test]
fn a_statement_has_the_key_it_had_wherever_it_stands_and_another_when_it_is_changed() {
    let (fs, project) = a_project(Some(A_SUNDAY));
    let (_, first) = run(&fs, &project, MAIN, SCRIPT, None);
    let keys = keys_of(&first);
    assert!(keys.iter().all(Option::is_some), "{keys:?}");
    // Four statements, four keys.
    let mut distinct = keys.clone();
    distinct.sort();
    distinct.dedup();
    assert_eq!(distinct.len(), 4);
    // The record reads back with its keys.
    let text = fs
        .read_to_string(Path::new(&format!("/p/.zeff/runs/{}/run.json", first.id)))
        .unwrap();
    assert_eq!(
        Record::read(&text).map(|record| keys_of(&record)),
        Some(keys.clone())
    );
    // A second run of the same text, a minute on: the same keys. The time is in none.
    fs.set_clock(A_SUNDAY + MINUTE);
    let (_, again) = run(&fs, &project, MAIN, SCRIPT, None);
    assert_eq!(keys_of(&again), keys);
    // A comment and a blank line above, and a statement put in between: every statement
    // has the key it had, on another line and at another place.
    let moved = "// the data\n\nlet d = frame(x = [1.0, 2, 3, 4])\nprint(\"between\")\nlet m = d.mean(x)\nprint(m)\nprint(d.sum(x))\n";
    let (_, moved) = run(&fs, &project, MAIN, moved, None);
    let after = keys_of(&moved);
    assert_eq!(after.len(), 5);
    assert_eq!(
        [&after[0], &after[2], &after[3], &after[4]],
        [&keys[0], &keys[1], &keys[2], &keys[3]]
    );
    // The data changed: the statement itself has another key, and so has every statement
    // that reads it, to the end of the chain.
    let other = "let d = frame(x = [1.0, 2, 3, 5])\nlet m = d.mean(x)\nprint(m)\nprint(d.sum(x))\n";
    let (_, other) = run(&fs, &project, MAIN, other, None);
    for (now, before) in keys_of(&other).iter().zip(&keys) {
        assert_ne!(now, before);
    }
    // A statement changed in the middle: those before it and beside it keep their keys.
    let middle =
        "let d = frame(x = [1.0, 2, 3, 4])\nlet m = d.median(x)\nprint(m)\nprint(d.sum(x))\n";
    let (_, middle) = run(&fs, &project, MAIN, middle, None);
    let now = keys_of(&middle);
    assert_eq!(now[0], keys[0]);
    assert_ne!(now[1], keys[1]);
    assert_eq!(now[3], keys[3]);
    // The same text as another script is another question.
    let (_, elsewhere) = run(&fs, &project, "scripts/other.zeff", SCRIPT, None);
    for (there, here) in keys_of(&elsewhere).iter().zip(&keys) {
        assert_ne!(there, here);
    }
}

#[test]
fn a_record_written_before_the_key_reads_with_none() {
    let (fs, project) = a_project(Some(A_SUNDAY));
    let (_, record) = run(&fs, &project, MAIN, "let a = 2\nprint(a)\n", None);
    let text = record.text();
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| !line.trim_start().starts_with("\"key\": "))
        .collect();
    assert_eq!(lines.len() + 2, text.lines().count());
    let read = Record::read(&lines.join("\n")).expect("the older record reads");
    assert_eq!(keys_of(&read), [None, None]);
    assert_eq!(read.statements[1].printed, record.statements[1].printed);
    // A run that takes no keys records none, and a statement that did not run has none.
    let registry = zeff_engine::registry::registry().unwrap();
    let options = RunOptions::default();
    let outcome = run_script_with(&fs, &project, MAIN, "print(1)\n", &options);
    let bare = Record::of(
        &fs,
        &project,
        MAIN,
        "print(1)\n",
        &outcome,
        &options,
        Build::plain("source"),
        registry,
    );
    assert_eq!(keys_of(&bare), [None]);
    let stopping = "let a = 2\nassert(a > 3, \"small\")\nprint(a)\n";
    let (_, stopped) = run(&fs, &project, MAIN, stopping, None);
    let keys = keys_of(&stopped);
    assert!(keys[0].is_some());
    assert_eq!(keys[2], None);
}
