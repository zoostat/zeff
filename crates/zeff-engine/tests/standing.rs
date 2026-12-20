//! Whether each statement's result still stands, asked without a run (open decision #175,
//! C3; release 0.11.0, step 31b). Every answer is held against the run that follows it: a
//! statement said to stand has, in that run, the key it was told with, and a statement said
//! to be kept is read from the cache by that run and no other is.

use std::path::Path;
use zeff_engine::VERSION;
use zeff_engine::fs::{FileSystem, MemoryFileSystem};
use zeff_engine::project::Project;
use zeff_engine::result_schema::json::Json;
use zeff_engine::run::{Outcome, ResultUse, RunOptions, run_script_with, setting_of};
use zeff_engine::run_record::{Build, Record, keep};
use zeff_engine::standing::standing;

const MAIN: &str = "scripts/main.zeff";
const WAGES: &str = "id,wage,educ\n1,10.5,12\n2,12.0,14\n3,,16\n4,20.0,18\n5,15.5,16\n6,9.0,10\n";
const OTHER_WAGES: &str =
    "id,wage,educ\n1,11.5,12\n2,12.0,14\n3,,16\n4,20.0,18\n5,15.5,16\n6,9.0,10\n";

struct Lab {
    fs: MemoryFileSystem,
}

/// A run that keeps every result it may, whatever time it took, and takes what is kept.
fn keeping() -> RunOptions {
    RunOptions {
        hash_results: true,
        result_keys: true,
        results: Some(ResultUse {
            fresh: false,
            from_us: 0,
        }),
        ..RunOptions::default()
    }
}

impl Lab {
    fn new() -> Lab {
        let fs = MemoryFileSystem::new();
        fs.add_file(
            "/p/zeff.toml",
            format!("[project]\nname = \"p\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\n"),
        );
        fs.add_file("/p/data/wages.csv", WAGES);
        // 22 November 2026, 14:03:22, as the clock gives it.
        fs.set_clock(1_795_356_202_000_000);
        Lab { fs }
    }

    fn file(&self, path: &str, contents: &str) {
        self.fs.add_file(format!("/p/{path}"), contents);
    }

    fn project(&self) -> Project {
        Project::open(&self.fs, Path::new("/p")).expect("the project opens")
    }

    /// Run `text` under `options` and keep the record with the output beside it, as
    /// `zeff run` and the browser's host do. The clock goes on a minute, so that each run
    /// has a name after the last.
    fn run_under(&self, text: &str, options: &RunOptions) -> Outcome {
        let project = self.project();
        let registry = zeff_engine::registry::registry().expect("the registry builds");
        let outcome = run_script_with(&self.fs, &project, MAIN, text, options);
        let (mut record, facts) = Record::with_facts(
            &self.fs,
            &project,
            MAIN,
            text,
            &outcome,
            options,
            Build::plain("source"),
            registry,
        );
        keep(&self.fs, &project.root, &mut record).expect("the record is kept");
        let setting = setting_of(&project, MAIN, options);
        zeff_engine::run_output::keep(&self.fs, &project.root, &record, &facts, &setting)
            .expect("the output is kept");
        let now = self.fs.now().expect("the clock is set");
        self.fs.set_clock(now + 60_000_000);
        outcome
    }

    fn run(&self, text: &str) -> Outcome {
        self.run_under(text, &keeping())
    }

    fn asked_under(&self, text: &str, options: &RunOptions, shows: bool) -> Json {
        let registry = zeff_engine::registry::registry().expect("the registry builds");
        standing(
            &self.fs,
            &self.project(),
            MAIN,
            text,
            registry,
            options,
            shows,
        )
    }

    fn asked(&self, text: &str) -> Json {
        self.asked_under(text, &keeping(), false)
    }

    /// Every file of the project, with its bytes.
    fn everything(&self) -> Vec<(String, Vec<u8>)> {
        fn walk(fs: &MemoryFileSystem, folder: &str, found: &mut Vec<(String, Vec<u8>)>) {
            let mut names = fs.list(Path::new(folder)).unwrap_or_default();
            names.sort();
            for name in names {
                let path = format!("{folder}/{name}");
                if fs.is_dir(Path::new(&path)) {
                    walk(fs, &path, found);
                } else if let Ok(bytes) = fs.read(Path::new(&path)) {
                    found.push((path, bytes));
                }
            }
        }
        let mut found = Vec::new();
        walk(&self.fs, "/p", &mut found);
        found
    }

    /// Ask of `text`, then run it, and hold the answer against the run. The answer comes
    /// back, as a row of `s` for a statement that stands and `.` for one that does not.
    fn asked_and_run(&self, text: &str) -> (String, Json) {
        let answer = self.asked(text);
        let outcome = self.run(text);
        let told = statements(&answer);
        assert_eq!(told.len(), outcome.output.statements.len(), "{text}");
        for (said, ran) in told.iter().zip(&outcome.output.statements) {
            let key = ran.key.as_ref().map(|key| format!("blake3:{}", key.hash));
            let at = said.get("index").and_then(Json::as_count);
            if flag(said, "stands") {
                assert_eq!(
                    said.get("key").and_then(Json::as_str),
                    key.as_deref(),
                    "statement {at:?} of {text}"
                );
            }
            // What is said to be kept is read by the run. The run reads nothing else, but
            // for two kinds of statement, of which the answer says the safe thing: a draw
            // below a changed one, whose place only the run finds, and a statement that has
            // no key before the run, since it reads a value the run has yet to make, which
            // may come out as it was.
            let unsure =
                said.line().contains("\"what\": \"seed\"") || said.get("key") == Some(&Json::Null);
            assert!(
                flag(said, "kept") == ran.cached || (unsure && ran.cached),
                "statement {at:?} of {text}: {}",
                said.line()
            );
            if let Some(told_key) = said.get("key").and_then(Json::as_str) {
                assert_eq!(Some(told_key), key.as_deref(), "statement {at:?} of {text}");
            }
        }
        (row(&answer), answer)
    }
}

fn statements(answer: &Json) -> &[Json] {
    answer
        .get("statements")
        .and_then(Json::as_array)
        .expect("the statements")
}

fn flag(statement: &Json, name: &str) -> bool {
    statement.get(name).and_then(Json::as_bool) == Some(true)
}

fn row(answer: &Json) -> String {
    statements(answer)
        .iter()
        .map(
            |statement| {
                if flag(statement, "stands") { 's' } else { '.' }
            },
        )
        .collect()
}

/// The reasons of statement `index`, from 1, each as its `what` and then whatever else it
/// carries.
fn reasons(answer: &Json, index: usize) -> Vec<String> {
    statements(answer)[index - 1]
        .get("reasons")
        .and_then(Json::as_array)
        .expect("the reasons")
        .iter()
        .map(|reason| {
            let mut said = reason
                .get("what")
                .and_then(Json::as_str)
                .expect("what")
                .to_string();
            for name in ["name", "path"] {
                if let Some(text) = reason.get(name).and_then(Json::as_str) {
                    said.push_str(&format!(" {text}"));
                }
            }
            for name in ["index", "line"] {
                if let Some(count) = reason.get(name).and_then(Json::as_count) {
                    said.push_str(&format!(" {name} {count}"));
                }
            }
            said
        })
        .collect()
}

const SCRIPT: &str = "let w = import(\"data/wages.csv\")\n\
let high = w.where(educ >= 14)\n\
let m = high.mean(wage)\n\
print(m)\n\
let rows = w.n_rows()\n\
print(rows)\n";

#[test]
fn a_script_never_run_has_no_statement_that_stands() {
    let lab = Lab::new();
    let answer = lab.asked(SCRIPT);
    assert_eq!(answer.get("type").and_then(Json::as_str), Some("standing"));
    assert_eq!(answer.get("checked"), Some(&Json::Bool(true)));
    assert_eq!(answer.get("run"), Some(&Json::Null));
    assert_eq!(row(&answer), "......");
    for index in 1..=6 {
        assert_eq!(reasons(&answer, index), ["not_run"]);
    }
    // The first statement reads nothing, so its key is known before any run; the second
    // reads a value no run has made.
    assert!(
        statements(&answer)[0]
            .get("key")
            .and_then(Json::as_str)
            .is_some()
    );
    assert_eq!(statements(&answer)[1].get("key"), Some(&Json::Null));
}

#[test]
fn a_script_that_does_not_check_has_no_statements() {
    let lab = Lab::new();
    lab.run(SCRIPT);
    let answer = lab.asked("let w = import(\"data/wages.csv\"\n");
    assert_eq!(answer.get("checked"), Some(&Json::Bool(false)));
    assert!(statements(&answer).is_empty());
}

#[test]
fn after_a_run_every_statement_stands_under_the_key_the_run_gave_it() {
    let lab = Lab::new();
    let first = lab.run(SCRIPT);
    let answer = lab.asked(SCRIPT);
    assert_eq!(row(&answer), "ssssss");
    let run = answer.get("run").and_then(Json::as_str).expect("the run");
    for (said, ran) in statements(&answer).iter().zip(&first.output.statements) {
        let key = ran.key.as_ref().map(|key| format!("blake3:{}", key.hash));
        assert_eq!(said.get("key").and_then(Json::as_str), key.as_deref());
        assert_eq!(said.get("reasons"), Some(&Json::Array(Vec::new())));
        let was = said.get("was").expect("the statement it was");
        assert_eq!(was.get("index"), said.get("index"));
        assert_eq!(was.get("run").and_then(Json::as_str), Some(run));
        assert!(flag(said, "kept"));
    }
    let lines: Vec<Option<usize>> = statements(&answer)
        .iter()
        .map(|said| said.get("line").and_then(Json::as_count))
        .collect();
    assert_eq!(
        lines,
        [Some(1), Some(2), Some(3), Some(4), Some(5), Some(6)]
    );
    assert_eq!(
        statements(&answer)[2].get("name").and_then(Json::as_str),
        Some("m")
    );
    // And the run that follows reads every one of them.
    assert_eq!(lab.asked_and_run(SCRIPT).0, "ssssss");
}

#[test]
fn an_edited_statement_and_what_reads_it_do_not_stand_and_the_rest_does() {
    let lab = Lab::new();
    lab.run(SCRIPT);
    let edited = SCRIPT.replace("educ >= 14", "educ >= 16");
    let answer = lab.asked(&edited);
    assert_eq!(row(&answer), "s...ss");
    assert_eq!(reasons(&answer, 2), ["statement"]);
    assert_eq!(reasons(&answer, 3), ["reads high index 2 line 2"]);
    assert_eq!(reasons(&answer, 4), ["reads m index 3 line 3"]);
    // The edited statement reads a value that stands, so its new key is known; what reads
    // it has none before a run.
    assert!(
        statements(&answer)[1]
            .get("key")
            .and_then(Json::as_str)
            .is_some()
    );
    assert_eq!(statements(&answer)[2].get("key"), Some(&Json::Null));
    // It is known as the binding it was.
    let was = statements(&answer)[1].get("was").expect("was");
    assert_eq!(was.get("index").and_then(Json::as_count), Some(2));
    assert_eq!(lab.asked_and_run(&edited).0, "s...ss");
    // Once run, all of it stands again.
    assert_eq!(row(&lab.asked(&edited)), "ssssss");
}

#[test]
fn lines_put_in_above_change_nothing_and_a_new_statement_is_told_as_new() {
    let lab = Lab::new();
    lab.run(SCRIPT);
    let moved = format!("// The wages.\n\nprint(\"wages\")\n{SCRIPT}");
    let (stands, answer) = lab.asked_and_run(&moved);
    assert_eq!(stands, ".ssssss");
    assert_eq!(reasons(&answer, 1), ["statement"]);
    assert_eq!(statements(&answer)[0].get("was"), Some(&Json::Null));
    // Each statement is known as the statement it was, one place up, on its new line.
    let second = &statements(&answer)[1];
    assert_eq!(second.get("line").and_then(Json::as_count), Some(4));
    assert_eq!(
        second.get("was").and_then(|was| was.get("index")),
        Some(&Json::count(1))
    );
}

#[test]
fn two_statements_written_alike_each_stand_as_one_of_the_two() {
    let lab = Lab::new();
    let script = "let a = 2\nprint(a)\nprint(a)\n";
    lab.run(script);
    let answer = lab.asked(script);
    assert_eq!(row(&answer), "sss");
    let was: Vec<Option<usize>> = statements(&answer)
        .iter()
        .map(|said| said.get("was")?.get("index")?.as_count())
        .collect();
    assert_eq!(was, [Some(1), Some(2), Some(3)]);
    // A third one is new, and the two that were there stand.
    let (stands, _) = lab.asked_and_run("let a = 2\nprint(a)\nprint(a)\nprint(a)\n");
    assert_eq!(stands, "sss.");
}

#[test]
fn a_changed_file_is_told_by_its_path_and_a_file_put_back_stands_again() {
    let lab = Lab::new();
    lab.run(SCRIPT);
    lab.file("data/wages.csv", OTHER_WAGES);
    let answer = lab.asked(SCRIPT);
    assert_eq!(row(&answer), "......");
    assert_eq!(reasons(&answer, 1), ["file data/wages.csv"]);
    assert_eq!(reasons(&answer, 2), ["reads w index 1 line 1"]);
    assert_eq!(reasons(&answer, 5), ["reads w index 1 line 1"]);
    // The file as it was: what the last output shows is the result of the code again.
    lab.file("data/wages.csv", WAGES);
    assert_eq!(row(&lab.asked(SCRIPT)), "ssssss");
    // A file that is gone.
    lab.fs
        .remove_file(Path::new("/p/data/wages.csv"))
        .expect("the file is removed");
    assert_eq!(reasons(&lab.asked(SCRIPT), 1), ["file data/wages.csv"]);
    lab.file("data/wages.csv", OTHER_WAGES);
    assert_eq!(lab.asked_and_run(SCRIPT).0, "......");
}

const TOOLS: &str = "/// The mean wage.\n/// data: The frame.\n/// returns: The mean of wage.\n/// > centre(dataset(wages))\n/// 1\nfn centre(data: Frame) -> Float {\n    data.mean(wage)\n}\n\n/// The rows.\n/// data: The frame.\n/// returns: How many rows.\n/// > size(dataset(wages))\n/// 1\nfn size(data: Frame) -> Int {\n    data.n_rows()\n}\n";

const WITH_TOOLS: &str = "use functions::tools\n\
let w = import(\"data/wages.csv\")\n\
let c = centre(w)\n\
let k = size(w)\n\
print(c)\n";

#[test]
fn a_changed_function_is_told_by_its_name_to_the_statements_that_reach_it() {
    let lab = Lab::new();
    lab.file("functions/tools.zeff", TOOLS);
    let first = lab.run(WITH_TOOLS);
    assert_eq!(first.exit_code, 0, "{}", first.output.stderr);
    assert_eq!(row(&lab.asked(WITH_TOOLS)), "ssss");
    lab.file(
        "functions/tools.zeff",
        &TOOLS.replace("data.mean(wage)", "data.median(wage)"),
    );
    let (stands, answer) = lab.asked_and_run(WITH_TOOLS);
    assert_eq!(stands, "s.s.");
    assert_eq!(reasons(&answer, 2), ["function centre"]);
    assert_eq!(reasons(&answer, 4), ["reads c index 2 line 3"]);
}

const DRAWS: &str = "seed(7)\n\
let a = dist.normal().draw(n: 3)\n\
let rows = 4\n\
let b = dist.uniform().draw(n: 2)\n\
print(b)\n";

#[test]
fn a_draw_stands_while_the_seed_and_the_draws_above_it_do() {
    let lab = Lab::new();
    lab.run(DRAWS);
    assert_eq!(lab.asked_and_run(DRAWS).0, "sssss");
    // A statement between the draws that has no part in the stream changes nothing.
    let between = DRAWS.replace("let rows = 4", "let rows = 5");
    let (stands, answer) = lab.asked_and_run(&between);
    assert_eq!(stands, "ss.ss");
    assert_eq!(reasons(&answer, 3), ["statement"]);
    // Another seed: every draw below it.
    let seeded = between.replace("seed(7)", "seed(8)");
    let (stands, answer) = lab.asked_and_run(&seeded);
    assert_eq!(stands, "..s..");
    assert_eq!(reasons(&answer, 1), ["statement"]);
    assert_eq!(reasons(&answer, 2), ["seed"]);
    assert_eq!(reasons(&answer, 4), ["seed"]);
    assert_eq!(reasons(&answer, 5), ["reads b index 4 line 4"]);
    // A draw edited: the draws below it.
    let edited = seeded.replace("draw(n: 3)", "draw(n: 4)");
    let (stands, answer) = lab.asked_and_run(&edited);
    assert_eq!(stands, "s.s..");
    assert_eq!(reasons(&answer, 4), ["seed"]);
    // A draw taken out from above: the draw below has another place.
    let fewer = edited.replace("let a = dist.normal().draw(n: 4)\n", "");
    let (stands, answer) = lab.asked_and_run(&fewer);
    assert_eq!(stands, "ss..");
    assert_eq!(reasons(&answer, 3), ["seed"]);
    // A draw put in above.
    let more = fewer.replace(
        "let rows = 5\n",
        "let rows = 5\nlet z = dist.normal().draw(n: 1)\n",
    );
    let (stands, answer) = lab.asked_and_run(&more);
    assert_eq!(stands, "ss...");
    assert_eq!(reasons(&answer, 3), ["statement"]);
    assert_eq!(reasons(&answer, 4), ["seed"]);
}

#[test]
fn another_width_or_build_is_told_as_the_setting() {
    let lab = Lab::new();
    lab.run(SCRIPT);
    let narrow = RunOptions {
        width: 60,
        ..keeping()
    };
    let answer = lab.asked_under(SCRIPT, &narrow, false);
    assert_eq!(row(&answer), "......");
    assert_eq!(reasons(&answer, 1), ["setting"]);
    assert_eq!(reasons(&answer, 2), ["setting", "reads w index 1 line 1"]);
    let other_build = RunOptions {
        build: Some("another build".to_string()),
        ..keeping()
    };
    let answer = lab.asked_under(SCRIPT, &other_build, false);
    assert_eq!(reasons(&answer, 1), ["setting"]);
}

#[test]
fn a_statement_that_did_not_run_does_not_stand() {
    let lab = Lab::new();
    let script = "let a = 2\nerror(\"no further\")\nprint(a)\n";
    let stopped = lab.run(script);
    assert_ne!(stopped.exit_code, 0);
    let answer = lab.asked(script);
    assert_eq!(row(&answer), "ss.");
    assert_eq!(reasons(&answer, 3), ["not_run"]);
}

#[test]
fn standing_and_kept_are_two_facts() {
    let lab = Lab::new();
    // A run that keeps only what took a second: nothing here.
    let slow_only = RunOptions {
        results: Some(ResultUse {
            fresh: false,
            from_us: 1_000_000,
        }),
        ..keeping()
    };
    lab.run_under(SCRIPT, &slow_only);
    let answer = lab.asked_under(SCRIPT, &slow_only, false);
    assert_eq!(row(&answer), "ssssss");
    assert!(statements(&answer).iter().all(|said| !flag(said, "kept")));
    // Kept by a run that keeps everything: a run that shows its values would read only the
    // bindings, and a run with no cache reads nothing.
    lab.run(SCRIPT);
    let kept = |answer: &Json| -> String {
        statements(answer)
            .iter()
            .map(|said| if flag(said, "kept") { 'k' } else { '.' })
            .collect()
    };
    assert_eq!(kept(&lab.asked(SCRIPT)), "kkkkkk");
    assert_eq!(kept(&lab.asked_under(SCRIPT, &keeping(), true)), "kkk.k.");
    let no_cache = RunOptions {
        results: None,
        ..keeping()
    };
    let answer = lab.asked_under(SCRIPT, &no_cache, false);
    assert_eq!(row(&answer), "ssssss");
    assert_eq!(kept(&answer), "......");
    let fresh = RunOptions {
        results: Some(ResultUse {
            fresh: true,
            from_us: 0,
        }),
        ..keeping()
    };
    assert_eq!(kept(&lab.asked_under(SCRIPT, &fresh, false)), "......");
}

#[test]
fn a_statement_that_reads_the_clock_stands_and_is_not_kept() {
    let lab = Lab::new();
    let script = "let d = today()\nprint(d)\nlet two = 2\n";
    lab.run(script);
    let (stands, answer) = lab.asked_and_run(script);
    assert_eq!(stands, "sss");
    assert!(!flag(&statements(&answer)[0], "kept"));
    assert!(flag(&statements(&answer)[2], "kept"));
}

#[test]
fn asking_writes_nothing() {
    let lab = Lab::new();
    lab.run(SCRIPT);
    let before = lab.everything();
    assert!(before.iter().any(|(path, _)| path.contains("/.zeff/runs/")));
    lab.asked(SCRIPT);
    lab.asked(&SCRIPT.replace("educ >= 14", "educ >= 16"));
    assert!(lab.everything() == before);
}

#[test]
fn a_name_that_comes_to_stand_for_something_else_is_told_as_another_meaning() {
    let lab = Lab::new();
    lab.run(SCRIPT);
    // A binding named as a variable of the frame: the statement below is written as it was
    // and is no longer the same statement.
    let shadowed = SCRIPT.replace("let high", "let educ = 15\nlet high");
    let (stands, answer) = lab.asked_and_run(&shadowed);
    assert_eq!(stands, "s....ss");
    assert_eq!(reasons(&answer, 2), ["statement"]);
    assert_eq!(
        reasons(&answer, 3),
        ["meaning", "reads educ index 2 line 2"]
    );
    assert_eq!(reasons(&answer, 4), ["reads high index 3 line 3"]);
}

#[test]
fn a_result_that_holds_a_line_of_the_script_stands_only_in_the_same_text() {
    let lab = Lab::new();
    let script = "let w = import(\"data/wages.csv\")\n\
let caught = attempt(error(\"no\"))\n\
print(caught.is(Failed))\n\
let rows = 1\n";
    lab.run(script);
    assert_eq!(lab.asked_and_run(script).0, "ssss");
    // A line added at the end: the failure names a line of another text now.
    let longer = format!("{script}print(rows)\n");
    let (stands, answer) = lab.asked_and_run(&longer);
    assert_eq!(stands, "s..s.");
    assert_eq!(reasons(&answer, 2), ["project"]);
    assert_eq!(reasons(&answer, 3), ["reads caught index 2 line 2"]);
    assert_eq!(reasons(&answer, 5), ["statement"]);
}

#[test]
fn a_statement_a_partial_run_left_out_stands_as_the_run_before_gave_it() {
    let lab = Lab::new();
    lab.run(SCRIPT);
    // The fourth statement alone, with what it needs.
    let partial = RunOptions {
        statements: Some(vec![0, 1, 2, 3]),
        results: None,
        ..keeping()
    };
    lab.run_under(SCRIPT, &partial);
    let answer = lab.asked(SCRIPT);
    assert_eq!(row(&answer), "ssssss");
    let runs: Vec<Option<&str>> = statements(&answer)
        .iter()
        .map(|said| said.get("was")?.get("run")?.as_str())
        .collect();
    assert!(runs.iter().all(Option::is_some), "{runs:?}");
    assert_ne!(runs[0], runs[5]);
    assert_eq!(answer.get("run").and_then(Json::as_str), runs[0]);
}

#[test]
fn a_file_whose_hash_is_kept_is_not_read_to_be_known_as_it_was() {
    let lab = Lab::new();
    // With working copies a run keeps the hash of each file it read, by its size and times.
    lab.fs.keep_copies();
    lab.run(SCRIPT);
    assert_eq!(row(&lab.asked(SCRIPT)), "ssssss");
    lab.file("data/wages.csv", OTHER_WAGES);
    let answer = lab.asked(SCRIPT);
    assert_eq!(reasons(&answer, 1), ["file data/wages.csv"]);
}

#[test]
fn a_result_kept_without_its_hash_stands_and_is_not_kept_for_a_run_that_records_hashes() {
    let lab = Lab::new();
    let unhashed = RunOptions {
        hash_results: false,
        ..keeping()
    };
    lab.run_under(SCRIPT, &unhashed);
    let (stands, answer) = lab.asked_and_run(SCRIPT);
    assert_eq!(stands, "ssssss");
    assert!(statements(&answer).iter().all(|said| !flag(said, "kept")));
}

#[test]
fn a_run_that_shows_its_values_would_read_only_a_binding_that_printed_nothing() {
    let lab = Lab::new();
    let script = "let a = 2\nassert(a > 1, \"too small\")\nprint(a)\n";
    lab.run(script);
    let kept = |shows: bool| -> String {
        statements(&lab.asked_under(script, &keeping(), shows))
            .iter()
            .map(|said| if flag(said, "kept") { 'k' } else { '.' })
            .collect()
    };
    assert_eq!(kept(false), "kkk");
    // The check printed nothing and binds nothing; the print binds nothing.
    assert_eq!(kept(true), "k..");
}
