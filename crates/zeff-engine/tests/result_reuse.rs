//! The result cache (Engine and Project Specification, section 8.3, point 4; release 0.11.0,
//! step 30a): a statement's result is kept under its key and taken in place of running the
//! statement where all that the statement rests on is as it was, and a run that takes
//! results from the cache prints, says and records what a run that computes everything does.
//!
//! Most tests here run twins: two projects with the same files, given the same scripts in
//! the same order, one with the cache and one without. After every run the two must tell
//! the same and hold the same files.

use proptest::prelude::*;
use std::path::Path;
use zeff_engine::VERSION;
use zeff_engine::fs::{FileSystem, MemoryFileSystem};
use zeff_engine::project::Project;
use zeff_engine::run::{Outcome, ResultUse, RunOptions, run_script_under, run_script_with};

const WAGES: &str = "id,wage,educ\n1,10.5,12\n2,12.0,14\n3,,16\n4,20.0,18\n5,15.5,16\n6,9.0,10\n";
const OTHER_WAGES: &str =
    "id,wage,educ\n1,10.5,12\n2,12.5,14\n3,,16\n4,20.0,18\n5,15.5,16\n6,9.0,10\n7,11.0,11\n";

/// The number of cases of a property run: the usual number, multiplied by
/// `ZEFF_PROPERTY_MULTIPLIER` where it is set, as the nightly job sets it.
fn property_cases(usual: u32) -> u32 {
    let by = std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .unwrap_or(1);
    usual.saturating_mul(by)
}

/// A project in memory that stands from one run to the next, with its cache.
struct Lab {
    fs: MemoryFileSystem,
}

/// The options of a run that keeps every result it may and takes what is kept.
fn keeping() -> RunOptions {
    RunOptions {
        hash_results: true,
        results: Some(ResultUse {
            fresh: false,
            from_us: 0,
        }),
        ..RunOptions::default()
    }
}

/// The options of a run that has no cache. It takes the keys, so that it tells them too.
fn computing() -> RunOptions {
    RunOptions {
        hash_results: true,
        result_keys: true,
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

    fn run_with(&self, script: &str, options: &RunOptions) -> Outcome {
        let project = Project::open(&self.fs, Path::new("/p")).expect("the project opens");
        run_script_with(&self.fs, &project, "scripts/main.zeff", script, options)
    }

    /// A run that keeps and takes results.
    fn run(&self, script: &str) -> Outcome {
        self.run_with(script, &keeping())
    }

    /// The names of the files of a folder of the cache, in order.
    fn kept(&self, folder: &str) -> Vec<String> {
        let mut names = self
            .fs
            .list(Path::new(&format!("/p/.zeff/cache/results{folder}")))
            .unwrap_or_default();
        names.retain(|name| name != "tables");
        names.sort();
        names
    }

    /// Every file of the project outside `.zeff`, with its bytes.
    fn files(&self) -> Vec<(String, Vec<u8>)> {
        fn walk(fs: &MemoryFileSystem, folder: &str, found: &mut Vec<(String, Vec<u8>)>) {
            let mut names = fs.list(Path::new(folder)).unwrap_or_default();
            names.sort();
            for name in names {
                let path = format!("{folder}/{name}");
                if fs.is_dir(Path::new(&path)) {
                    if name != ".zeff" {
                        walk(fs, &path, found);
                    }
                } else if let Ok(bytes) = fs.read(Path::new(&path)) {
                    found.push((path, bytes));
                }
            }
        }
        let mut found = Vec::new();
        walk(&self.fs, "/p", &mut found);
        found
    }
}

/// Which statements of a run took their result from the cache, as a row of `c` and `.`.
fn cached(outcome: &Outcome) -> String {
    outcome
        .output
        .statements
        .iter()
        .map(|statement| if statement.cached { 'c' } else { '.' })
        .collect()
}

/// Everything of a run that must be the same whether its results were computed or taken
/// from the cache: what it printed and said, how it ended, and of each statement what it
/// printed and said, the facts and the hash of its result, whether it drew and under which
/// seed, and its key; the files the run read and wrote with their hashes; the frames it
/// bound; and the warnings its pragmas silenced. When each statement began and how long it
/// took are the run's own, and so are the passes of its loops, which a statement that did
/// not run has none of.
fn told(outcome: &Outcome) -> String {
    let output = &outcome.output;
    let mut all = format!(
        "exit {}\nstdout:\n{}\nstderr:\n{}\n",
        outcome.exit_code, output.stdout, output.stderr
    );
    for statement in &output.statements {
        all.push_str(&format!(
            "line {}: {:?} {:?} {:?} drew {} error {:?} said {:?} seed {:?} hash {:?} skipped {} key {:?}\n",
            statement.line,
            statement.stdout,
            statement.stderr,
            statement.result,
            statement.drew,
            statement.error,
            statement.said,
            statement.seed,
            statement.hash,
            statement.skipped,
            statement.key.as_ref().map(|key| &key.hash),
        ));
    }
    all.push_str(&format!(
        "read {:?}\nwritten {:?}\nhashes read {:?}\nhashes written {:?}\nroots {:?}\nwritten by {:?}\nread own {:?}\nroots changed {:?}\nallowed {:?}\nchecked {:?}\nproduced {:?}\nframes {:?}\n",
        output.files_read,
        output.files_written,
        output.hashes_read,
        output.hashes_written,
        output.roots_read,
        output.written_by,
        output.read_own,
        output.roots_changed,
        output.allowed,
        output.checked,
        output.produced,
        output.frames,
    ));
    all
}

/// Two projects with the same files, one run with the cache and one without.
struct Twins {
    with: Lab,
    without: Lab,
}

impl Twins {
    fn new() -> Twins {
        Twins {
            with: Lab::new(),
            without: Lab::new(),
        }
    }

    /// Twins that keep working copies of what they import, as the desktop does.
    fn with_copies() -> Twins {
        let twins = Twins::new();
        twins.with.fs.keep_copies();
        twins.without.fs.keep_copies();
        twins
    }

    fn file(&self, path: &str, contents: &str) {
        self.with.file(path, contents);
        self.without.file(path, contents);
    }

    /// Run `script` in both, under options changed by `change`, and hold the two to tell the
    /// same and to leave the same files. The run with the cache is given.
    fn run_as(&self, script: &str, change: impl Fn(RunOptions) -> RunOptions) -> Outcome {
        let with = self.with.run_with(script, &change(keeping()));
        let without = self.without.run_with(script, &change(computing()));
        assert!(
            without.output.statements.iter().all(|s| !s.cached),
            "a run with no cache takes nothing from one"
        );
        let (one, two) = (told(&with), told(&without));
        assert!(
            one == two,
            "the run with the cache ({}) tells another story of\n{script}\n--- with the cache\n{one}\n--- without\n{two}",
            cached(&with)
        );
        let (ours, theirs) = (self.with.files(), self.without.files());
        if ours != theirs {
            let text = |files: &[(String, Vec<u8>)]| -> Vec<String> {
                files
                    .iter()
                    .filter(|file| !ours.contains(file) || !theirs.contains(file))
                    .map(|(path, bytes)| format!("{path}:\n{}", String::from_utf8_lossy(bytes)))
                    .collect()
            };
            panic!(
                "the files differ after\n{script}\n--- with the cache\n{}\n--- without\n{}",
                text(&ours).join("\n"),
                text(&theirs).join("\n")
            );
        }
        with
    }

    fn run(&self, script: &str) -> Outcome {
        self.run_as(script, |options| options)
    }

    /// The row of `c` and `.` of a run of `script`.
    fn row(&self, script: &str) -> String {
        cached(&self.run(script))
    }
}

const SCRIPT: &str = "let w = import(\"data/wages.csv\")\n\
let rich = w.where(wage > 10)\n\
let fit = rich.reg(wage ~ educ)\n\
print(fit.coef(educ))\n\
let n = 3\n\
for k in [1, 2] {\n    print(k * n)\n}\n\
let squares = map([1, 2, 3], fn(i) i * i + n)\n\
squares\n\
print(fit)\n";

#[test]
fn a_second_run_takes_what_the_first_kept_and_tells_the_same() {
    let twins = Twins::new();
    let first = twins.run(SCRIPT);
    assert_eq!(first.exit_code, 0, "{}", first.output.stderr);
    assert_eq!(cached(&first), ".........");
    let second = twins.run(SCRIPT);
    assert_eq!(cached(&second), "ccccccccc");
    assert_eq!(told(&second), told(&first));
    assert_eq!(twins.row(SCRIPT), "ccccccccc");
    // An entry for each statement, and each table once: the frame read, the rows kept of it,
    // and what the fit holds beyond the frame it was made on.
    assert_eq!(twins.with.kept("").len(), 9);
    let tables = twins.with.kept("/tables");
    assert!(tables.len() >= 4, "{tables:?}");
    assert_eq!(
        tables
            .iter()
            .filter(|name| name.ends_with(".arrow"))
            .count()
            * 2,
        tables.len(),
        "each table has its small file: {tables:?}"
    );
    // The loop of a statement that did not run has no passes to tell of.
    let looped = &second.output.statements[5];
    assert!(looped.cached && looped.loops.is_empty());
    assert_eq!(first.output.statements[5].loops.len(), 1);
}

#[test]
fn an_edited_statement_is_computed_and_what_reads_an_unchanged_value_is_not() {
    let twins = Twins::new();
    twins.run(SCRIPT);
    // The same value written another way: the statement runs, and nothing that reads it.
    let same = SCRIPT.replace("let n = 3", "let n = 1 + 2");
    assert_eq!(twins.row(&same), "cccc.cccc");
    // Another value: what reads it runs, and what reads those.
    let other = SCRIPT.replace("let n = 3", "let n = 4");
    assert_eq!(twins.row(&other), "cccc....c");
    // Other rows kept: the fit and what prints it run, and what the last run kept stands.
    let fewer = other.replace("wage > 10", "wage > 11");
    assert_eq!(twins.row(&fewer), "c...cccc.");
    // Back to the first script: every result of it is still kept.
    assert_eq!(twins.row(SCRIPT), "ccccccccc");
}

#[test]
fn a_statement_that_moved_keeps_its_result_and_says_its_new_line() {
    let twins = Twins::new();
    let script = "let w = import(\"data/wages.csv\")\n\
warn(\"a word of warning\")\n\
let rich = w.where(wage > 10)\n\
print(rich.reg(wage ~ educ).coef(educ))\n";
    let first = twins.run(script);
    assert!(
        first.output.stderr.contains("(line 3)"),
        "{}",
        first.output.stderr
    );
    assert_eq!(twins.row(script), "cccc");
    // Lines above, and the statements in another order where none reads another.
    let moved = format!("// Words.\n\n\n{script}");
    let run = twins.run(&moved);
    assert_eq!(cached(&run), "cccc");
    assert!(
        run.output
            .stderr
            .contains("warning: a word of warning (line 5)")
    );
    assert!(
        run.output.stderr.contains("(line 6)"),
        "{}",
        run.output.stderr
    );
    let turned = "let w = import(\"data/wages.csv\")\n\
let rich = w.where(wage > 10)\n\
print(rich.reg(wage ~ educ).coef(educ))\n\
warn(\"a word of warning\")\n";
    let run = twins.run(turned);
    assert_eq!(cached(&run), "cccc");
    assert!(
        run.output
            .stderr
            .contains("warning: a word of warning (line 4)")
    );
}

#[test]
fn a_changed_file_is_read_again_and_what_was_kept_of_the_old_one_stands() {
    let twins = Twins::new();
    twins.run(SCRIPT);
    twins.file("data/wages.csv", OTHER_WAGES);
    // The frame and all that rests on it; the rest is as it was.
    assert_eq!(twins.row(SCRIPT), "....cccc.");
    assert_eq!(twins.row(SCRIPT), "ccccccccc");
    // The first file again: its frame is read again, since the entry under the statement's
    // key is the other file's by now, and what was kept of that frame is found.
    twins.file("data/wages.csv", WAGES);
    assert_eq!(twins.row(SCRIPT), ".cccccccc");
    assert_eq!(twins.row(SCRIPT), "ccccccccc");
    // A statement that reads the file and goes on: kept, with the file it read.
    let chained = "print(import(\"data/wages.csv\").where(wage > 10).reg(wage ~ educ).coef(educ))\nprint(1)\n";
    assert_eq!(twins.row(chained), "..");
    assert_eq!(twins.row(chained), "cc");
    twins.file("data/wages.csv", OTHER_WAGES);
    assert_eq!(twins.row(chained), ".c");
    // The same bytes written again are the same file.
    twins.file("data/wages.csv", OTHER_WAGES);
    assert_eq!(twins.row(chained), "cc");
}

#[test]
fn with_working_copies_an_import_alone_is_left_to_the_import_cache() {
    let twins = Twins::with_copies();
    assert_eq!(twins.row(SCRIPT), ".........");
    let second = twins.run(SCRIPT);
    assert_eq!(cached(&second), ".cccccccc");
    assert_eq!(second.output.imports_from_copies, ["data/wages.csv"]);
    // The frame's table is not written a second time for the cache of results.
    twins.file("data/wages.csv", OTHER_WAGES);
    assert_eq!(twins.row(SCRIPT), "....cccc.");
    assert_eq!(twins.row(SCRIPT), ".cccccccc");
}

const DRAWS: &str = "seed(7)\n\
let a = dist.normal().draw(n: 3)\n\
let b = dist.uniform().draw(n: 2)\n\
print(a)\n\
print(b)\n\
let s = sample(import(\"data/wages.csv\"), n: 3)\n\
print(s)\n\
let own = dist.normal().draw(n: 2, seed: 11)\n";

#[test]
fn a_draw_is_kept_under_its_seed_and_its_place_among_the_draws() {
    let twins = Twins::new();
    assert_eq!(twins.row(DRAWS), "........");
    // `seed` itself always runs.
    assert_eq!(twins.row(DRAWS), ".ccccccc");
    // Another seed: every draw of the run's stream is drawn again. A call with a seed of
    // its own is no draw of the run's.
    let other = DRAWS.replace("seed(7)", "seed(8)");
    assert_eq!(twins.row(&other), ".......c");
    assert_eq!(twins.row(&other), ".ccccccc");
    // The first seed again: the draws are drawn, since the entries are the other seed's by
    // now, and what was kept of their values is found.
    assert_eq!(twins.row(DRAWS), "...cc.cc");
    // A draw before the others moves each of them one place on.
    let one_more = DRAWS.replace("seed(7)\n", "seed(7)\nlet z = dist.normal().draw(n: 1)\n");
    assert_eq!(twins.row(&one_more), "........c");
    assert_eq!(twins.row(&one_more), ".cccccccc");
    // A draw that is kept, and one after it that runs: the one that runs draws as it would
    // in a run that computed both.
    let longer = one_more.replace("draw(n: 2)", "draw(n: 4)");
    assert_eq!(twins.row(&longer), ".cc.c.ccc");
    // A statement that draws nothing, put among them, moves no draw.
    let between = longer.replace("print(a)\n", "print(a)\nlet n = 1\n");
    assert_eq!(twins.row(&between), ".cccc.cccc");
}

#[test]
fn a_draw_under_a_seed_the_engine_chose_is_never_kept() {
    // The two runs choose two seeds, so this is told of one project alone.
    let lab = Lab::new();
    let script =
        "let a = dist.normal().draw(n: 3)\nprint(len(a))\nlet b = dist.normal().draw(n: 2)\n";
    let first = lab.run(script);
    assert_eq!(first.exit_code, 0, "{}", first.output.stderr);
    assert_eq!(cached(&first), "...");
    assert_eq!(cached(&lab.run(script)), "...");
    // What was kept is what the two runs printed of their draws, each under the identity of
    // the numbers it read, and no draw.
    assert_eq!(lab.kept("").len(), 2, "{:?}", lab.kept(""));
    assert!(lab.kept("/tables").is_empty());
}

#[test]
fn the_clock_a_timer_a_seed_and_a_written_file_are_never_kept() {
    let twins = Twins::new();
    let script = "let t = today()\n\
let late = year(t) > 2000\n\
print(late)\n\
let u = timer(1 + 1)\n\
print(u)\n\
let w = import(\"data/wages.csv\")\n\
w.save(\"output/w.csv\")\n\
print(year(now()) > 2000)\n\
seed(3)\n";
    assert_eq!(twins.row(script), ".........");
    // What reads the day is kept under the day it read; the statements that ask the time,
    // time themselves, write a file or set the seed run.
    let second = twins.run(script);
    assert_eq!(cached(&second), ".cc.cc...");
    assert_eq!(second.output.files_written, ["output/w.csv"]);
    assert_eq!(twins.row(script), ".cc.cc...");
}

const TOOLS: &str = "/// A slope, with a word said.\n/// data: The frame.\n/// returns: The slope of wage on educ.\n/// > slope(dataset(wages))\n/// 1\nfn slope(data: Frame) -> Float {\n    warn(\"the slope of few rows\")\n    data.reg(wage ~ educ).coef(educ)\n}\n";

const SAID: &str = "use functions::tools\n\
let w = import(\"data/wages.csv\")\n\
warn(\"a word of warning\")\n\
note(\"a note\")\n\
print(slope(w))\n\
// zeff: allow(W1006) two rows drive it, as they should\n\
print(w.reg(wage ~ educ).coef(educ))\n";

#[test]
fn what_a_statement_said_is_said_again_and_a_pragma_and_deny_warnings_are_applied_again() {
    let twins = Twins::new();
    twins.file("functions/tools.zeff", TOOLS);
    let first = twins.run(SAID);
    assert_eq!(first.exit_code, 0, "{}", first.output.stderr);
    assert_eq!(cached(&first), ".....");
    assert_eq!(first.output.allowed.len(), 1);
    assert!(first.output.stderr.contains("warning[W1006]"));
    let second = twins.run(SAID);
    assert_eq!(cached(&second), "ccccc");
    assert_eq!(second.output.allowed.len(), 1);
    // The function moved down its file: nothing runs, and its warning is still its own.
    twins.file(
        "functions/tools.zeff",
        &format!("/// Nine.\n/// returns: Nine.\n/// > nine()\n/// 9\nfn nine() -> Int {{ 9 }}\n\n{TOOLS}"),
    );
    assert_eq!(twins.row(SAID), "ccccc");
    // The function changed: what calls it runs.
    twins.file(
        "functions/tools.zeff",
        &TOOLS.replace("few rows", "six rows"),
    );
    assert_eq!(twins.row(SAID), "ccc.c");
    // Under `--deny-warnings` a kept warning is refused as a new one is, and the run stops.
    let denied = twins.run_as(SAID, |options| RunOptions {
        deny_warnings: true,
        ..options
    });
    assert_eq!(denied.exit_code, 3);
    assert_eq!(cached(&denied), "cc");
    // The pragma taken away: the statement is another, and its warning is said.
    let bare = SAID.replace(
        "// zeff: allow(W1006) two rows drive it, as they should\n",
        "",
    );
    let run = twins.run(&bare);
    assert!(run.output.allowed.is_empty());
    assert_eq!(run.output.stderr.matches("warning[W1006]").count(), 2);
    // And a run that was refused kept nothing wrong: without the option all is as before.
    assert_eq!(twins.row(SAID), "ccccc");
}

/// The notes of the steps inside a project function, which a run keeps in its record and
/// does not print (open decision #284), are kept with the result and are still not printed
/// by the run that takes it.
#[test]
fn a_note_kept_of_a_step_inside_a_function_is_kept_again_and_not_printed() {
    let script = "let w = import(\"data/wages.csv\")\n/// The rows above a cut.\nfn above(data: Frame, cut: Float) -> Frame {\n    note(\"cutting\")\n    data.where(wage > cut)\n}\nlet high = above(w, 100)\nprint(high.n_rows())\n";
    let lab = Lab::new();
    let twin = Lab::new();
    let first = lab.run(script);
    assert_eq!(first.exit_code, 0, "{}", first.output.stderr);
    assert!(
        first
            .output
            .stderr
            .ends_with("(line 1)\nnote: cutting (line 7)\n")
    );
    let said: Vec<(Option<&str>, &str)> = first.output.statements[1]
        .said
        .iter()
        .map(|said| (said.inside.as_deref(), said.message.as_str()))
        .collect();
    assert_eq!(said.len(), 3, "{said:?}");
    assert_eq!(said[0], (None, "cutting"));
    assert!(
        said[1..].iter().all(|(inside, _)| *inside == Some("above")),
        "{said:?}"
    );
    let second = lab.run(script);
    assert_eq!(cached(&second), "ccc");
    assert_eq!(told(&second), told(&first));
    assert_eq!(told(&second), told(&twin.run_with(script, &computing())));
}

#[test]
fn a_statement_inside_which_a_pragma_silenced_a_warning_always_runs() {
    let twins = Twins::new();
    let script = "let w = import(\"data/wages.csv\")\n\
for k in [1, 2] {\n    // zeff: allow(W1006) meant\n    print(w.reg(wage ~ educ).coef(educ) * k)\n}\n\
print(1)\n";
    let first = twins.run(script);
    assert_eq!(first.output.allowed.len(), 2, "{:?}", first.output.allowed);
    let second = twins.run(script);
    assert_eq!(cached(&second), "c.c");
    assert_eq!(second.output.allowed.len(), 2);
}

#[test]
fn a_result_that_holds_a_line_of_the_script_stands_only_in_the_same_text() {
    let twins = Twins::new();
    let script = "let w = import(\"data/wages.csv\")\n\
let caught = attempt(error(\"no\"))\n\
print(caught.is(Failed))\n\
let n = 1\n";
    assert_eq!(twins.row(script), "....");
    assert_eq!(twins.row(script), "cccc");
    // A line added at the end: the failure names a line of another text now.
    assert_eq!(twins.row(&format!("{script}print(n)\n")), "c..c.");
}

#[test]
fn a_warning_that_moved_with_its_statement_points_at_where_the_statement_is() {
    let twins = Twins::new();
    twins.file("functions/tools.zeff", TOOLS);
    let script = "use functions::tools\n\
let w = import(\"data/wages.csv\")\n\
// zeff: allow(W1006) two rows drive it, as they should\n\
print(w.reg(wage ~ educ).coef(educ))\n\
print(slope(w) + 1)\n\
print(w.reg(wage ~ educ).coef(educ) + 2)\n";
    let deny = |options: RunOptions| RunOptions {
        deny_warnings: true,
        ..options
    };
    assert_eq!(twins.row(script), "....");
    // The statements three lines down, and the function five lines down its file: all is
    // kept, and what the pragma silenced, the warning inside the function and the warning
    // that `--deny-warnings` refuses are told at their new places, as a run that computed
    // them tells them.
    twins.file(
        "functions/tools.zeff",
        &format!("/// Nine.\n/// returns: Nine.\n/// > nine()\n/// 9\nfn nine() -> Int {{ 9 }}\n\n{TOOLS}"),
    );
    let moved = script.replace("let w", "// Words.\n\n\nlet w");
    let plain = twins.run(&moved);
    assert_eq!(cached(&plain), "cccc");
    assert_eq!(plain.output.allowed.len(), 1);
    let refused = twins.run_as(&moved, deny);
    assert_eq!(refused.exit_code, 3);
    assert_eq!(cached(&refused), "ccc");
    assert!(refused.output.statements[2].hash.is_none());
    // Without the function's warning in the way, the script's own is the one refused.
    let own = moved.replace("print(slope(w) + 1)\n", "");
    let refused = twins.run_as(&own, deny);
    assert_eq!(cached(&refused), "ccc");
    let error = refused.output.statements[2].error.clone().expect("refused");
    assert!(error.contains("W1006"), "{error}");
    assert!(refused.output.statements[2].hash.is_none());
}

#[test]
fn a_failure_the_files_caused_is_not_kept_and_one_the_values_caused_is() {
    let twins = Twins::new();
    let script = "let missing = attempt(import(\"data/later.csv\"))\n\
print(missing.is(Failed))\n\
let none = attempt(frame(x = [1.0, 2.0], y = [2.0, 1.0]).where(x > 5).reg(y ~ x))\n\
print(none.is(Failed))\n\
let found = attempt(import(\"data/wages.csv\").where(wage > 100).reg(wage ~ educ))\n\
print(found.is(Failed))\n\
let rich = import(\"data/wages.csv\").where(wage > 10)\n";
    let first = twins.run(script);
    assert_eq!(first.exit_code, 0, "{}", first.output.stderr);
    assert_eq!(first.output.stdout, "true\ntrue\ntrue\n");
    // The failure of a model is the values' own, and kept. A failure in a statement that
    // asked for a file is not, whether the file was missing or read. A statement after it
    // that reads a file and catches nothing is kept as any other.
    assert_eq!(twins.row(script), ".ccc.cc");
    // The file is there now: the import is made, and what read the failure is told so.
    twins.file("data/later.csv", "x\n1\n2\n");
    let run = twins.run(script);
    assert_eq!(cached(&run), "..cc.cc");
    assert_eq!(run.output.stdout, "false\ntrue\ntrue\n");
}

#[test]
fn a_failure_caught_in_a_run_that_was_cancelled_is_not_kept() {
    use zeff_engine::control::{Control, Event};
    let lab = Lab::new();
    // The loop is cancelled before its fourth pass, and `attempt` catches that as it
    // catches any failure: the statement ends, and the run stops before the next.
    let script = "let got = attempt([for i in 1..5 { i * 2 }])\nprint(got.is(Failed))\n";
    let project = Project::open(&lab.fs, Path::new("/p")).expect("the project opens");
    let control = Control::new();
    let listener = |event: &Event| {
        if matches!(event, Event::Pass { pass: 3, .. }) {
            control.cancel();
        }
    };
    let cancelled = run_script_under(
        &lab.fs,
        &project,
        "scripts/main.zeff",
        script,
        &keeping(),
        &control,
        Some(&listener),
    );
    assert_eq!(cancelled.exit_code, 1, "{}", cancelled.output.stderr);
    assert_eq!(
        cancelled.output.statements.len(),
        2,
        "{}",
        cancelled.output.stderr
    );
    assert!(cancelled.output.statements[0].error.is_none());
    assert!(lab.kept("").is_empty(), "{:?}", lab.kept(""));
    // The run that is not cancelled computes the list, and keeps it.
    let run = lab.run(script);
    assert_eq!(cached(&run), "..");
    assert_eq!(run.output.stdout, "false\n");
    assert_eq!(cached(&lab.run(script)), "cc");
}

#[test]
fn a_statement_that_fails_is_not_kept_and_those_before_it_are() {
    let twins = Twins::new();
    let script = "let w = import(\"data/wages.csv\")\n\
let rich = w.where(wage > 10)\n\
error(\"no further\")\n\
print(1)\n";
    let first = twins.run(script);
    assert_eq!(first.exit_code, 1);
    assert_eq!(cached(&first), "...");
    let second = twins.run(script);
    assert_eq!(second.exit_code, 1);
    assert_eq!(cached(&second), "cc.");
    assert_eq!(twins.with.kept("").len(), 2);
    // Mended, the run goes on from what is kept.
    assert_eq!(
        twins.row(&script.replace("error(\"no further\")", "print(2)")),
        "cc.."
    );
}

#[test]
fn a_result_kept_without_its_hash_is_not_taken_by_a_run_that_records_hashes() {
    let lab = Lab::new();
    let unhashed = RunOptions {
        hash_results: false,
        ..keeping()
    };
    let first = lab.run_with(SCRIPT, &unhashed);
    assert!(first.output.statements.iter().all(|s| s.hash.is_none()));
    assert_eq!(cached(&lab.run_with(SCRIPT, &unhashed)), "ccccccccc");
    // A run that records hashes computes, and keeps the results with their hashes.
    let hashed = lab.run(SCRIPT);
    assert_eq!(cached(&hashed), ".........");
    assert!(hashed.output.statements.iter().all(|s| s.hash.is_some()));
    let again = lab.run(SCRIPT);
    assert_eq!(cached(&again), "ccccccccc");
    assert_eq!(told(&again), told(&hashed));
    // A run that records none takes them, and tells no hash.
    let without = lab.run_with(SCRIPT, &unhashed);
    assert_eq!(cached(&without), "ccccccccc");
    assert!(without.output.statements.iter().all(|s| s.hash.is_none()));
    assert_eq!(without.output.stdout, hashed.output.stdout);
}

#[test]
fn a_damaged_entry_or_table_is_passed_over_and_written_again() {
    let twins = Twins::new();
    let first = twins.run(SCRIPT);
    let key = |at: usize| first.output.statements[at].key.clone().expect("a key").hash;
    let results = "/p/.zeff/cache/results";
    // An entry with one character changed, one cut short, one emptied.
    let entry = |at: usize| format!("{results}/{}.json", key(at));
    let text = twins.with.fs.read_to_string(Path::new(&entry(1))).unwrap();
    let changed = text.replacen("\"printed\": \"\"", "\"printed\": \"x\"", 1);
    assert_ne!(changed, text);
    twins.with.fs.add_file(entry(1), changed);
    let text = twins.with.fs.read_to_string(Path::new(&entry(4))).unwrap();
    twins.with.fs.add_file(entry(4), &text[..text.len() / 2]);
    twins.with.fs.add_file(entry(7), "");
    assert_eq!(twins.row(SCRIPT), "c.cc.cc.c");
    assert_eq!(twins.row(SCRIPT), "ccccccccc");
    // Every table damaged in its own way: nothing that needs one is taken.
    for (at, name) in twins.with.kept("/tables").iter().enumerate() {
        if !name.ends_with(".arrow") {
            continue;
        }
        let path = format!("{results}/tables/{name}");
        let mut bytes = twins.with.fs.read(Path::new(&path)).unwrap();
        match at % 3 {
            0 => {
                let middle = bytes.len() / 2;
                bytes[middle] ^= 1;
            }
            1 => bytes.truncate(bytes.len() - 8),
            _ => bytes.clear(),
        }
        twins.with.fs.add_file(path, bytes);
    }
    // The frame read, the rows kept of it and the fit need their tables; a number and what
    // was printed need none.
    assert_eq!(twins.row(SCRIPT), "...cccccc");
    assert_eq!(twins.row(SCRIPT), "ccccccccc");
}

#[test]
fn a_statement_runs_again_on_values_read_back_and_gives_what_it_gave() {
    // Each statement in turn is the only one computed, on values every one of which was
    // read back from the cache; then every other one; then the other half.
    let twins = Twins::new();
    let first = twins.run(SCRIPT);
    let count = first.output.statements.len();
    let forget = |which: &dyn Fn(usize) -> bool| {
        for (at, statement) in first.output.statements.iter().enumerate() {
            if which(at) {
                let key = &statement.key.as_ref().expect("a key").hash;
                twins
                    .with
                    .fs
                    .add_file(format!("/p/.zeff/cache/results/{key}.json"), "");
            }
        }
    };
    for alone in 0..count {
        forget(&|at| at == alone);
        let run = twins.run(SCRIPT);
        let expected: String = (0..count)
            .map(|at| if at == alone { '.' } else { 'c' })
            .collect();
        assert_eq!(cached(&run), expected);
        assert_eq!(told(&run), told(&first));
    }
    for parity in 0..2 {
        forget(&|at| at % 2 == parity);
        let run = twins.run(SCRIPT);
        assert_eq!(
            run.output.statements.iter().filter(|s| !s.cached).count(),
            (count + 1 - parity) / 2
        );
        assert_eq!(told(&run), told(&first));
    }
}

#[test]
fn a_fresh_run_takes_nothing_and_keeps_what_it_computes() {
    let fresh = |options: RunOptions| RunOptions {
        results: Some(ResultUse {
            fresh: true,
            from_us: 0,
        }),
        ..options
    };
    let twins = Twins::new();
    // The plain twin has no cache to pass over: it is given its own options back.
    let first = twins.with.run_with(SCRIPT, &fresh(keeping()));
    assert_eq!(cached(&first), ".........");
    assert_eq!(twins.with.kept("").len(), 9);
    let again = twins.with.run_with(SCRIPT, &fresh(keeping()));
    assert_eq!(cached(&again), ".........");
    assert_eq!(told(&again), told(&first));
    // What the fresh run kept is taken by the next run.
    let taken = twins.with.run(SCRIPT);
    assert_eq!(cached(&taken), "ccccccccc");
    assert_eq!(told(&taken), told(&first));
    assert_eq!(
        told(&twins.without.run_with(SCRIPT, &computing())),
        told(&first)
    );
}

#[test]
fn a_statement_quicker_than_the_threshold_is_not_kept() {
    let lab = Lab::new();
    // The clock of these projects stands still, so that every statement takes no time.
    let slow_only = RunOptions {
        results: Some(ResultUse {
            fresh: false,
            from_us: 1,
        }),
        ..keeping()
    };
    assert_eq!(cached(&lab.run_with(SCRIPT, &slow_only)), ".........");
    assert_eq!(cached(&lab.run_with(SCRIPT, &slow_only)), ".........");
    assert!(lab.kept("").is_empty());
    assert!(lab.kept("/tables").is_empty());
}

#[test]
fn a_run_that_gives_more_than_its_output_computes_every_statement() {
    let lab = Lab::new();
    assert_eq!(cached(&lab.run(SCRIPT)), ".........");
    assert_eq!(cached(&lab.run(SCRIPT)), "ccccccccc");
    // A run that collects checks, as `zeff test` does, and a partial run.
    let checks = RunOptions {
        collect_checks: true,
        ..keeping()
    };
    assert_eq!(cached(&lab.run_with(SCRIPT, &checks)), ".........");
    let partial = RunOptions {
        statements: Some(vec![4]),
        ..keeping()
    };
    let run = lab.run_with(SCRIPT, &partial);
    assert!(run.output.statements.iter().all(|s| !s.cached));
    // And a run with no cache at all.
    assert_eq!(cached(&lab.run_with(SCRIPT, &computing())), ".........");
    assert_eq!(cached(&lab.run(SCRIPT)), "ccccccccc");
}

#[test]
fn a_large_table_that_took_no_time_to_make_is_not_written() {
    let twins = Twins::new();
    // 2,400,000 numbers are 19.2 MB, over the 16 MiB a statement that took no time may write.
    let script = "let big = frame(x = dist.normal().draw(n: 2400000, seed: 1))\n\
print(big.mean(x) < 1)\n\
let small = frame(x = dist.normal().draw(n: 1000, seed: 1))\n";
    assert_eq!(twins.row(script), "...");
    // What reads the large frame is kept under the frame's identity all the same.
    assert_eq!(twins.row(script), ".cc");
    let tables = twins.with.kept("/tables");
    assert_eq!(tables.len(), 2, "{tables:?}");
}

// ----- The property: a run with the cache tells what a run without it tells -----

/// A value of a generated script: a small whole number, or a name bound above.
fn operand(bound: usize) -> BoxedStrategy<String> {
    if bound == 0 {
        (0..4i64).prop_map(|n| n.to_string()).boxed()
    } else {
        prop_oneof![
            (0..4i64).prop_map(|n| n.to_string()),
            (0..bound).prop_map(|at| format!("v{at}")),
        ]
        .boxed()
    }
}

/// An expression over the names bound above, a whole number: plain arithmetic, a call of a
/// function of the project, a file read, a draw from the run's stream and one with a seed of
/// its own, a failure caught, and the clock.
fn expression(bound: usize) -> BoxedStrategy<String> {
    let one = operand(bound);
    let two = operand(bound);
    prop_oneof![
        3 => operand(bound),
        3 => (
            one.clone(),
            two.clone(),
            prop_oneof![Just("+"), Just("-"), Just("*")]
        )
            .prop_map(|(a, b, op)| format!("{a} {op} {b}")),
        2 => (one.clone(), two.clone()).prop_map(|(a, b)| format!("both({a}, {b})")),
        2 => (one.clone(), two.clone())
            .prop_map(|(a, b)| format!("map([{a}, {b}, 1], fn(i) i * {b} + {a})[2]")),
        2 => (one.clone(), prop_oneof![Just("a"), Just("b")])
            .prop_map(|(a, file)| format!("import(\"data/{file}.csv\").where(x > {a}).n_rows()")),
        2 => one.clone().prop_map(|a| format!(
            "to(floor(dist.uniform().draw(n: 1)[1] * 10), Int) + {a}"
        )),
        1 => (one.clone(), 0..3i64).prop_map(|(a, seed)| format!(
            "to(floor(dist.uniform().draw(n: 1, seed: {seed})[1] * 10), Int) + {a}"
        )),
        1 => one.clone().prop_map(|a| format!(
            "if attempt(error(\"no\")).is(Failed) {{ {a} }} else {{ 0 }}"
        )),
        1 => one.clone().prop_map(|a| format!("timer({a} + 1)")),
        1 => one.prop_map(|a| format!("if year(today()) > 2000 {{ {a} }} else {{ 0 }}")),
    ]
    .boxed()
}

/// A statement of a generated script, given how many names are bound above it, and whether it
/// binds one more.
fn a_statement(bound: usize) -> BoxedStrategy<(String, bool)> {
    prop_oneof![
        6 => expression(bound).prop_map(move |e| (format!("let v{bound} = {e}"), true)),
        3 => expression(bound).prop_map(|e| (format!("print({e})"), false)),
        1 => (expression(bound), operand(bound))
            .prop_map(|(e, n)| (format!("for k in [1, 2] {{\n    print(k + {e} - {n})\n}}"), false)),
        1 => operand(bound).prop_map(|n| (format!("warn(\"a warning of {{{n}}}\")"), false)),
        1 => (0..3u8).prop_map(|n| (format!("note(\"note {n}\")"), false)),
        1 => (operand(bound), 0..2u8)
            .prop_map(|(n, file)| (format!("frame(x = [{n}, 1]).save(\"output/f{file}.csv\")"), false)),
        1 => (0..2u8).prop_map(|file| (
            format!("print(import(\"output/f{file}.csv\").n_rows())"),
            false
        )),
        // A file that may not be there yet, and is after a later run saved it.
        1 => (0..2u8).prop_map(|file| (
            format!("print(attempt(import(\"output/f{file}.csv\")).is(Failed))"),
            false
        )),
        1 => Just(("// A line of words.".to_string(), false)),
    ]
    .boxed()
}

/// A script of up to `most` statements, each reading only what is bound above it.
fn a_script(most: usize) -> BoxedStrategy<Vec<String>> {
    fn grow(so_far: Vec<String>, bound: usize, left: usize) -> BoxedStrategy<Vec<String>> {
        if left == 0 {
            return Just(so_far).boxed();
        }
        a_statement(bound)
            .prop_flat_map(move |(statement, binds)| {
                let mut next = so_far.clone();
                next.push(statement);
                grow(next, bound + usize::from(binds), left - 1)
            })
            .boxed()
    }
    (1..=most)
        .prop_flat_map(|count| grow(Vec::new(), 0, count))
        .boxed()
}

/// The function the generated scripts call, in two versions, the second of which warns.
fn functions(version: u8) -> String {
    let both = match version {
        0 => "a * 10 + b",
        1 => "a * 10 - b",
        _ => "{\n    warn(\"both was called\")\n    a * 10 + b\n}",
    };
    format!("/// Both.\nfn both(a: Int, b: Int) -> Int {{ {both} }}\n")
}

/// A data file of the generated projects, in two versions.
fn data(version: u8) -> &'static str {
    match version {
        0 => "x\n1\n2\n3\n",
        _ => "x\n1\n2\n3\n4\n",
    }
}

/// One run of a generated sequence: the script, the seed it sets if any, the version of its
/// function and of each data file.
#[derive(Debug, Clone)]
struct Round {
    statements: Vec<String>,
    seed: Option<u8>,
    version: u8,
    files: (u8, u8),
    functions_first: bool,
}

fn a_round(statements: BoxedStrategy<Vec<String>>) -> BoxedStrategy<Round> {
    (
        statements,
        prop_oneof![3 => (0..2u8).prop_map(Some), 1 => Just(None)],
        0..3u8,
        (0..2u8, 0..2u8),
        any::<bool>(),
    )
        .prop_map(
            |(statements, seed, version, files, functions_first)| Round {
                statements,
                seed,
                version,
                files,
                functions_first,
            },
        )
        .boxed()
}

impl Round {
    fn text(&self) -> String {
        let seed = self
            .seed
            .map_or(String::new(), |seed| format!("seed({seed})\n"));
        let body = self.statements.join("\n");
        if self.functions_first {
            format!("{}{seed}{body}\n", functions(self.version))
        } else {
            format!("{seed}{body}\n{}", functions(self.version))
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(48)))]

    /// A project run three times, its script, its seed, its function and its data files
    /// changed between the runs or left as they were, tells with the cache what it tells
    /// without it, run after run, and leaves the same files. The scripts are of a kind, so
    /// that statements of one often are statements of the next, moved, under another seed,
    /// reading a file that changed, or calling a function that did.
    #[test]
    fn a_run_with_the_cache_tells_what_a_run_without_it_tells(
        one in a_round(a_script(7)),
        two in a_round(a_script(7)),
        take in 0..8usize,
        same_setting in any::<bool>(),
    ) {
        // The second script begins with some of the first, so that much of it is shared.
        let mut second: Vec<String> = one.statements.iter().take(take).cloned().collect();
        let kept = second.iter().filter(|s| s.starts_with("let ")).count();
        // What follows is the second script's own, its names moved past those kept.
        for statement in &two.statements {
            let mut out = String::new();
            let mut rest = statement.as_str();
            while let Some(at) = rest.find('v') {
                let digits: String = rest[at + 1..].chars().take_while(char::is_ascii_digit).collect();
                out.push_str(&rest[..at]);
                match digits.parse::<usize>() {
                    Ok(n) if !rest[..at].ends_with(|c: char| c.is_ascii_alphabetic()) => {
                        out.push_str(&format!("v{}", n + kept));
                    }
                    _ => {
                        out.push('v');
                        out.push_str(&digits);
                    }
                }
                rest = &rest[at + 1 + digits.len()..];
            }
            out.push_str(rest);
            second.push(out);
        }
        let two = if same_setting {
            Round { statements: second, ..one.clone() }
        } else {
            Round { statements: second, ..two }
        };
        let twins = Twins::new();
        // A run whose engine chose the seed tells of a seed no other run has: the twins are
        // compared where the script sets one, and where it draws nothing.
        for round in [&one, &two, &one, &two] {
            twins.file("data/a.csv", data(round.files.0));
            twins.file("data/b.csv", data(round.files.1));
            let text = round.text();
            if round.seed.is_none() && text.contains("draw(n: 1)") {
                let with = twins.with.run(&text);
                let without = twins.without.run_with(&text, &computing());
                prop_assert_eq!(with.exit_code, without.exit_code);
                // What such a run saved differs between the twins as its draws do. Each
                // such file is written over in both, so that they hold the same again.
                let (ours, theirs) = (twins.with.files(), twins.without.files());
                for (path, _) in ours.iter().chain(&theirs) {
                    let same = ours.iter().find(|file| &file.0 == path)
                        == theirs.iter().find(|file| &file.0 == path);
                    if !same {
                        twins.file(path.trim_start_matches("/p/"), "x\n7\n");
                    }
                }
                continue;
            }
            twins.run(&text);
        }
    }
}

// ----- a run that shows its values to a host (release 0.11.0, step 31a) -----

fn never() -> bool {
    false
}

/// A run for a host that is given the frames, the plots and the printed values.
fn shown(lab: &Lab, script: &str, options: &RunOptions) -> (Outcome, zeff_engine::run::Showing) {
    let project = Project::open(&lab.fs, Path::new("/p")).expect("the project opens");
    let control = zeff_engine::control::Control::asking(never);
    zeff_engine::run::run_script_showing(
        &lab.fs,
        &project,
        "scripts/main.zeff",
        script,
        options,
        &control,
        None,
    )
}

#[test]
fn a_run_that_shows_its_values_takes_and_keeps_only_bindings_that_printed_nothing() {
    let script = "let d = frame(x = [1.0, 2, 3, 4, 5, 6], y = [2.0, 1, 4, 3, 7, 5])\nlet fit = d.reg(y ~ x)\nprint(fit)\nfit\nd.scatter(x, y)\nlet m = d.mean(y)\nprint(m)\n";
    let cached = |outcome: &Outcome| -> Vec<bool> {
        outcome
            .output
            .statements
            .iter()
            .map(|statement| statement.cached)
            .collect()
    };
    // A run with no host keeps every statement it may, the printing ones among them, and
    // takes them all at the next run.
    let lab = Lab::new();
    let first = lab.run(script);
    assert_eq!(first.exit_code, 0, "{}", first.output.stderr);
    let kept_by_a_plain_run = lab.kept("").len();
    assert!(kept_by_a_plain_run >= 6, "{kept_by_a_plain_run}");
    assert!(cached(&lab.run(script)).iter().filter(|c| **c).count() >= 6);
    // A run for a host finds all of them and takes the three bindings alone. What prints
    // and what draws is run, and the host is given the values and the plot.
    let (outcome, showing) = shown(&lab, script, &keeping());
    assert_eq!(
        cached(&outcome),
        [true, true, false, false, false, true, false]
    );
    assert_eq!(outcome.output.stdout, first.output.stdout);
    assert_eq!(outcome.output.stderr, first.output.stderr);
    // The same run with no cache at all, on a project of its own: the same in every part.
    let twin = Lab::new();
    let (computed, of_twin) = shown(&twin, script, &computing());
    assert_eq!(cached(&computed), [false; 7]);
    assert_eq!(computed.output.stdout, outcome.output.stdout);
    assert_eq!(showing.plots.len(), 1);
    assert_eq!(of_twin.plots.len(), 1);
    assert_eq!(showing.plots[0].line, of_twin.plots[0].line);
    let pieces = |showing: &zeff_engine::run::Showing| -> Vec<usize> {
        showing.prints.iter().map(Vec::len).collect()
    };
    // (A number prints the same at every width, and is no piece.)
    assert_eq!(pieces(&showing), [0, 0, 1, 1, 1, 0, 0]);
    assert_eq!(pieces(&showing), pieces(&of_twin));
    let names = |showing: &zeff_engine::run::Showing| -> Vec<String> {
        showing
            .frames
            .iter()
            .map(|(name, _)| name.clone())
            .collect()
    };
    assert_eq!(names(&showing), ["d"]);
    assert_eq!(names(&showing), names(&of_twin));
    for (kept, made) in outcome
        .output
        .statements
        .iter()
        .zip(&computed.output.statements)
    {
        assert_eq!(kept.stdout, made.stdout);
        assert_eq!(kept.hash, made.hash);
        assert_eq!(kept.result, made.result);
    }
    // A run for a host keeps the bindings alone: on a project with nothing kept, three
    // entries, and the next such run takes the three.
    let fresh = Lab::new();
    let (_, _) = shown(&fresh, script, &keeping());
    assert_eq!(fresh.kept("").len(), 3);
    let (again, of_again) = shown(&fresh, script, &keeping());
    assert_eq!(
        cached(&again),
        [true, true, false, false, false, true, false]
    );
    assert_eq!(again.output.stdout, first.output.stdout);
    assert_eq!(pieces(&of_again), pieces(&of_twin));
    assert_eq!(of_again.plots.len(), 1);
}

#[test]
fn a_run_that_shows_its_values_computes_a_binding_that_printed() {
    let lab = Lab::new();
    lab.file(
        "functions/loud.zeff",
        "/// A frame's summary, printed on the way.\n///\n/// The frame given, after its summary is printed.\n///\n/// d: The frame.\n/// returns: The frame, as it was given.\n/// > loud(frame(x = [1.0, 2.0])).n_rows()\n/// 2\nfn loud(d: Frame) -> Frame {\n    print(d)\n    d\n}\n",
    );
    let script = "use functions::loud\nlet d = frame(x = [1.0, 2, 3, 4, 5, 6], y = [2.0, 1, 4, 3, 7, 5])\nlet same = loud(d)\nlet rows = same.n_rows()\nprint(rows)\n";
    // A plain run keeps the binding that printed, with its text, and takes it again.
    let first = lab.run(script);
    assert_eq!(first.exit_code, 0, "{}", first.output.stderr);
    assert!(lab.run(script).output.statements[1].cached);
    // A run for a host computes it: the host is given the frame that was printed, to print
    // it again at another width, which the kept text cannot give. The bindings around it
    // that printed nothing are taken.
    let (outcome, showing) = shown(&lab, script, &keeping());
    let cached: Vec<bool> = outcome
        .output
        .statements
        .iter()
        .map(|statement| statement.cached)
        .collect();
    assert_eq!(cached, [true, false, true, false]);
    assert_eq!(outcome.output.stdout, first.output.stdout);
    assert_eq!(showing.prints[1].len(), 1);
    // And it keeps none such: on a project with nothing kept, the two silent bindings.
    let fresh = Lab::new();
    fresh.file(
        "functions/loud.zeff",
        &lab.fs
            .read_to_string(Path::new("/p/functions/loud.zeff"))
            .unwrap(),
    );
    let (_, _) = shown(&fresh, script, &keeping());
    assert_eq!(fresh.kept("").len(), 2);
}
