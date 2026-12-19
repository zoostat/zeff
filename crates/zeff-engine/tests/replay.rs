//! `zeff run --replay` (Engine and Project Specification, section 2.1; Language Reference,
//! section 3.8; open decision #419; release 0.11.0, step 30b): `today()` and `now()` give the
//! values the last recorded run of the script read, call by call, and say so; a call the
//! record has no reading for reads the clock and says which reading it is.

use std::path::Path;
use zeff_engine::fs::MemoryFileSystem;
use zeff_engine::project::Project;
use zeff_engine::run::{Outcome, Replaying, ResultUse, RunOptions, run_script_with};
use zeff_engine::run_record::{Build, Record, keep, last_of};

/// 22 November 2026, 14:03:22, as the clock gives it: microseconds since 1970.
const A_SUNDAY: i64 = 1_795_356_202_000_000;
/// Three days and a little more.
const LATER: i64 = A_SUNDAY + 3 * 86_400_000_000 + 4_000_123;

const SCRIPT: &str = "let stamp = today()\nprint(stamp)\nlet at = now()\nprint(at)\nprint(time_between(stamp, date(\"2027-01-01\")))\n";

fn a_project() -> (MemoryFileSystem, Project) {
    let fs = MemoryFileSystem::new();
    fs.add_file(
        "/p/zeff.toml",
        format!(
            "[project]\nname = \"p\"\nzeff = \"{}\"\nedition = \"preview\"\n",
            zeff_engine::VERSION
        ),
    );
    fs.set_clock(A_SUNDAY);
    let project = Project::open(&fs, Path::new("/p")).expect("the project opens");
    (fs, project)
}

/// Run `text` as `script`, with `--replay` or without, and keep the run's record.
fn run(
    fs: &MemoryFileSystem,
    project: &Project,
    script: &str,
    text: &str,
    replay: bool,
) -> (Outcome, Record) {
    let registry = zeff_engine::registry::registry().expect("the registry builds");
    let options = RunOptions {
        hash_results: true,
        replay: replay.then(|| Replaying::of_the_last_run(fs, &project.root, script)),
        ..RunOptions::default()
    };
    let outcome = run_script_with(fs, project, script, text, &options);
    let build = Build {
        version: "0.11.0".to_string(),
        build: "source".to_string(),
        target: None,
        commit: None,
        toolchain: None,
        launcher: None,
    };
    let mut record = Record::of(
        fs, project, script, text, &outcome, &options, build, registry,
    );
    keep(fs, &project.root, &mut record).expect("the record is kept");
    (outcome, record)
}

const MAIN: &str = "scripts/main.zeff";

#[test]
fn a_replayed_run_prints_what_the_recorded_run_printed() {
    let (fs, project) = a_project();
    let (first, record) = run(&fs, &project, MAIN, SCRIPT, false);
    assert_eq!(first.exit_code, 0, "{}", first.output.stderr);
    assert_eq!(first.output.stdout, "2026-11-22\n2026-11-22T14:03:22\n40\n");
    // The clock moves on. A plain run tells another day; a replayed one the recorded day.
    fs.set_clock(LATER);
    let (plain, _) = run(&fs, &project, "scripts/other.zeff", SCRIPT, false);
    assert_eq!(
        plain.output.stdout,
        "2026-11-25\n2026-11-25T14:03:26.000123\n37\n"
    );
    let (again, replayed) = run(&fs, &project, MAIN, SCRIPT, true);
    assert_eq!(again.exit_code, 0, "{}", again.output.stderr);
    assert_eq!(again.output.stdout, first.output.stdout);
    insta::assert_snapshot!("a_replayed_run", again.output.stderr);
    // The readings are the record's, and the results the same to the hash.
    assert_eq!(replayed.clock, record.clock);
    let hashes = |record: &Record| -> Vec<Option<String>> {
        record.statements.iter().map(|s| s.result.clone()).collect()
    };
    assert_eq!(hashes(&replayed), hashes(&record));
    // The replayed run began at another time and is a record of its own, which the next
    // replay takes its values from.
    assert_ne!(replayed.id, record.id);
    let (third, _) = run(&fs, &project, MAIN, SCRIPT, true);
    assert_eq!(third.output.stdout, first.output.stdout);
    assert!(
        third
            .output
            .stderr
            .contains(&format!("the run {} read", replayed.id)),
        "{}",
        third.output.stderr
    );
}

#[test]
fn a_run_with_no_record_and_a_record_with_no_reading_read_the_clock() {
    let (fs, project) = a_project();
    // No run of the script is recorded.
    let (none, _) = run(&fs, &project, MAIN, "print(today())\n", true);
    assert_eq!(none.output.stdout, "2026-11-22\n");
    insta::assert_snapshot!("no_run_recorded", none.output.stderr);
    // A run of another script is no record of this one.
    let (other, _) = run(
        &fs,
        &project,
        "scripts/other.zeff",
        "print(today())\n",
        true,
    );
    assert!(
        other
            .output
            .stderr
            .contains("no run of this script is recorded"),
        "{}",
        other.output.stderr
    );
    // The last record of the script read no clock.
    let (_, quiet) = run(&fs, &project, MAIN, "print(1)\n", false);
    assert!(quiet.clock.is_empty());
    fs.set_clock(LATER);
    let (after, _) = run(&fs, &project, MAIN, "print(today())\n", true);
    assert_eq!(after.output.stdout, "2026-11-25\n");
    insta::assert_snapshot!("a_record_with_no_reading", after.output.stderr);
}

#[test]
fn a_script_whose_calls_have_changed_is_told_which() {
    let (fs, project) = a_project();
    run(&fs, &project, MAIN, "print(today())\nprint(now())\n", false);
    fs.set_clock(LATER);
    // One more call than the record: the two are given again, the third reads the clock.
    let (more, record) = run(
        &fs,
        &project,
        MAIN,
        "print(today())\nprint(now())\nprint(today())\n",
        true,
    );
    assert_eq!(
        more.output.stdout,
        "2026-11-22\n2026-11-22T14:03:22\n2026-11-25\n"
    );
    insta::assert_snapshot!("one_more_call_than_the_record", more.output.stderr);
    // The record of that run holds all three, the read one among them.
    assert_eq!(record.clock.len(), 3);
    assert_eq!(record.clock[2].value, "2026-11-25");
    // A call of the other function at a reading's place: the clock is read there, and the
    // readings after it are still given by their place.
    let (turned, _) = run(
        &fs,
        &project,
        MAIN,
        "print(now())\nprint(now())\nprint(today())\n",
        true,
    );
    assert_eq!(
        turned.output.stdout,
        "2026-11-25T14:03:26.000123\n2026-11-22T14:03:22\n2026-11-25\n"
    );
    insta::assert_snapshot!("another_function_at_a_reading", turned.output.stderr);
}

#[test]
fn the_calls_of_a_loop_are_replayed_one_by_one_and_a_run_with_one_reading_says_once() {
    let (fs, project) = a_project();
    let looped = "for k in [1, 2] {\n    print(now())\n}\n";
    let (first, _) = run(&fs, &project, MAIN, looped, false);
    fs.set_clock(LATER);
    let (again, _) = run(&fs, &project, MAIN, looped, true);
    assert_eq!(
        again.output.stdout, first.output.stdout,
        "{}",
        again.output.stderr
    );
    // A record of one reading, and a script that makes two.
    run(&fs, &project, MAIN, "print(today())\n", false);
    let (two, _) = run(
        &fs,
        &project,
        MAIN,
        "print(today())\nprint(today())\n",
        true,
    );
    assert!(
        two.output
            .stderr
            .contains("read the clock once, and this is the second reading"),
        "{}",
        two.output.stderr
    );
}

#[test]
fn a_replay_needs_no_clock_and_a_pragma_and_deny_warnings_hold_as_for_a_reading() {
    let (fs, project) = a_project();
    let script =
        "// zeff: allow(W0703) the day stamps the table\nlet stamp = today()\nprint(stamp)\n";
    let (first, _) = run(&fs, &project, MAIN, script, false);
    assert!(first.output.stderr.is_empty(), "{}", first.output.stderr);
    // Replayed, the pragma silences the note as it did.
    fs.set_clock(LATER);
    let (again, record) = run(&fs, &project, MAIN, script, true);
    assert_eq!(again.output.stdout, "2026-11-22\n");
    assert!(again.output.stderr.is_empty(), "{}", again.output.stderr);
    assert_eq!(record.clock.len(), 1);
    // Without the pragma `--deny-warnings` refuses the replayed call as it refuses a read.
    let bare = "let stamp = today()\nprint(stamp)\n";
    run(&fs, &project, MAIN, bare, false);
    let options = RunOptions {
        deny_warnings: true,
        replay: Some(Replaying::of_the_last_run(&fs, &project.root, MAIN)),
        ..RunOptions::default()
    };
    let refused = run_script_with(&fs, &project, MAIN, bare, &options);
    assert_eq!(refused.exit_code, 3, "{}", refused.output.stderr);
    assert!(
        refused
            .output
            .stderr
            .contains("today() took the recorded value: 2026-11-25"),
        "{}",
        refused.output.stderr
    );
}

#[test]
fn a_replayed_reading_is_never_taken_from_the_result_cache() {
    let (fs, project) = a_project();
    let script = "let stamp = today()\nprint(stamp)\n";
    let keeping = |replay: bool| RunOptions {
        results: Some(ResultUse {
            fresh: false,
            from_us: 0,
        }),
        replay: replay.then(|| Replaying {
            run: Some("2026-11-22T14-03-22".to_string()),
            readings: vec![("today".to_string(), "2026-01-31".to_string())],
        }),
        ..RunOptions::default()
    };
    // Replayed twice, from a record that is given by hand: computed both times. The print
    // of the day is a result like any other, kept under the day it read.
    for _ in 0..2 {
        let run = run_script_with(&fs, &project, MAIN, script, &keeping(true));
        assert_eq!(run.output.stdout, "2026-01-31\n");
        assert!(!run.output.statements[0].cached);
    }
    // Without the replay the clock's day is read, and the kept print of another day is
    // not taken for it.
    let plain = run_script_with(&fs, &project, MAIN, script, &keeping(false));
    assert_eq!(plain.output.stdout, "2026-11-22\n");
    assert!(plain.output.statements.iter().all(|s| !s.cached));
}

#[test]
fn the_last_record_of_a_script_is_found_by_name_and_a_partial_run_is_passed_over() {
    let (fs, project) = a_project();
    // Eleven runs within one second: the names end `-2` to `-11`, and the last is `-11`.
    let mut ids = Vec::new();
    for k in 0..11 {
        let (_, record) = run(&fs, &project, MAIN, &format!("print({k})\n"), false);
        ids.push(record.id);
    }
    assert_eq!(ids[0], "2026-11-22T14-03-22");
    assert_eq!(ids[10], "2026-11-22T14-03-22-11");
    let last = last_of(&fs, &project.root, MAIN).expect("a record");
    assert_eq!(last.id, ids[10]);
    // A later second comes after every run of the earlier one.
    fs.set_clock(A_SUNDAY + 1_000_000);
    let (_, later) = run(&fs, &project, MAIN, "print(today())\n", false);
    assert_eq!(last_of(&fs, &project.root, MAIN).unwrap().id, later.id);
    // A partial run is no record to replay: it made only some of the readings.
    fs.set_clock(A_SUNDAY + 2_000_000);
    let registry = zeff_engine::registry::registry().unwrap();
    let text = "print(today())\nprint(1)\n";
    let options = RunOptions {
        statements: Some(vec![2]),
        ..RunOptions::default()
    };
    let outcome = run_script_with(&fs, &project, MAIN, text, &options);
    let mut partial = Record::of(
        &fs,
        &project,
        MAIN,
        text,
        &outcome,
        &options,
        Build::plain("source"),
        registry,
    );
    keep(&fs, &project.root, &mut partial).unwrap();
    assert!(partial.asked.is_some());
    assert_eq!(last_of(&fs, &project.root, MAIN).unwrap().id, later.id);
    // Another script has no record, and a folder that is no run is passed over.
    assert!(last_of(&fs, &project.root, "scripts/other.zeff").is_none());
    fs.add_file("/p/.zeff/runs/notes/run.json", "{}");
    assert_eq!(last_of(&fs, &project.root, MAIN).unwrap().id, later.id);
}
