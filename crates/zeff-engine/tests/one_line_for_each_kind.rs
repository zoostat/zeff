//! One line for each kind of warning or note of a statement (open decision #420, point 6;
//! release 0.12.0, step 7). A loop of 999 passes that takes a mean over a few missing values
//! printed a line of W0201 for each count of missing rows, and with a seed in each pass a
//! note for each pass: 1,010 lines for one statement. A statement now prints each kind once,
//! with the range of the numbers that differ and the count of the times it was raised. What
//! the script wrote itself, two forms of a kind, an error, and a warning `--deny-warnings`
//! refuses are printed as they were raised, and a pragma and the record of the run see every
//! message.

use proptest::prelude::*;
use std::path::Path;
use zeff_engine::VERSION;
use zeff_engine::fs::MemoryFileSystem;
use zeff_engine::project::Project;
use zeff_engine::run::{Outcome, RunOptions, run_script_with};

fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

fn run_with(script: &str, deny_warnings: bool) -> Outcome {
    let fs = MemoryFileSystem::new();
    fs.add_file(
        "/p/zeff.toml",
        format!("[project]\nname = \"p\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\n"),
    );
    let project = Project::open(&fs, Path::new("/p")).unwrap();
    let options = RunOptions {
        deny_warnings,
        ..RunOptions::default()
    };
    run_script_with(&fs, &project, "scripts/main.zeff", script, &options)
}

fn run(script: &str) -> Outcome {
    run_with(script, false)
}

/// Eight values, of which the second, the fourth and the sixth are missing: the first `k`
/// rows hold `k / 2` missing values up to six rows, and three from there.
const FRAME: &str = "let d = frame(x = [1.0, NA, 3.0, NA, 5.0, NA, 7.0, 8.0])\n";

/// The missing values among the first `k` rows of [`FRAME`].
fn missing(k: usize) -> usize {
    (k / 2).min(3)
}

// ----- the loop of the audit -----

/// The statement of #420: 999 samples of 200 rows, each with its seed, and the mean of each.
/// It printed 999 notes and nine lines of W0201, and prints one of each. The count and the
/// range are checked against the samples themselves, counted in the same script.
#[test]
fn the_loop_of_999_passes_prints_one_line_for_each_kind() {
    let outcome = run(
        "let w = dataset(wages)\nlet means = [for s in 1..999 { w.sample(n: 200, seed: s).mean(wage) }]\nprint(len(means))\n",
    );
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert_eq!(outcome.output.stdout, "999\n");
    assert_eq!(
        outcome.output.stderr,
        "note: 200 of 18,412 rows sampled with seed 1 to 999, 999 times (line 2)\nwarning[W0201]: 1 to 9 rows with NA in wage were skipped, 894 times in 999 passes (line 2)\n"
    );
    // The same samples, with the missing wages of each counted: 894 hold at least one, the
    // fewest 1 and the most 9.
    let counted = run(
        "let w = dataset(wages)\nlet miss = [for s in 1..999 { w.sample(n: 200, seed: s).where(is_missing(wage)).n_rows() }]\nlet with = frame(k = miss).where(k > 0)\nprint(with.n_rows())\nprint(with.min(k))\nprint(with.max(k))\n",
    );
    assert_eq!(counted.exit_code, 0, "{}", counted.output.stderr);
    assert_eq!(counted.output.stdout, "894\n1\n9\n");
    // And the note of the empty selections is one line, with its own count: 999 - 894.
    assert_eq!(
        counted.output.stderr,
        "note: 200 of 18,412 rows sampled with seed 1 to 999, 999 times (line 2)\nnote: no row kept: the result is empty, in 105 of 999 passes (line 2)\n"
    );
}

/// With the run's seed each pass draws from a stream of its own and the note is the same
/// word for word: it says "in each of 999 passes", which no longer reads as if every pass
/// drew the same rows.
#[test]
fn a_note_of_every_pass_says_in_each_pass() {
    let outcome = run(
        "seed(7)\nlet w = dataset(wages)\nlet means = [for s in 1..999 { w.sample(n: 200).mean(wage) }]\nprint(len(means))\n",
    );
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert_eq!(outcome.output.stdout, "999\n");
    let lines: Vec<&str> = outcome.output.stderr.lines().collect();
    assert_eq!(lines.len(), 2, "{}", outcome.output.stderr);
    assert_eq!(
        lines[0],
        "note: 200 of 18,412 rows sampled with a seed of its own, derived from 7, in each of 999 passes (line 3)"
    );
    assert!(
        lines[1].starts_with("warning[W0201]: 1 to ")
            && lines[1].contains(" rows with NA in wage were skipped, ")
            && lines[1].ends_with(" times in 999 passes (line 3)"),
        "{}",
        lines[1]
    );
    assert!(!outcome.output.stderr.contains("the same"));
}

// ----- what is one line, and what is not -----

#[test]
fn two_forms_of_a_kind_are_both_printed_and_three_are_one_line() {
    let two = run(&format!(
        "{FRAME}let m = [for k in [2, 4] {{ d.head(k).mean(x) }}]\n"
    ));
    assert_eq!(
        two.output.stderr,
        "warning[W0201]: 1 row with NA in x was skipped (line 2)\nwarning[W0201]: 2 rows with NA in x were skipped (line 2)\n"
    );
    let three = run(&format!(
        "{FRAME}let m = [for k in [2, 4, 6] {{ d.head(k).mean(x) }}]\n"
    ));
    assert_eq!(
        three.output.stderr,
        "warning[W0201]: 1 to 3 rows with NA in x were skipped, 3 times (line 2)\n"
    );
    // Not in a loop: three calls of one statement, with three counts and with one.
    let calls = run(&format!(
        "{FRAME}print([d.head(2).mean(x), d.head(4).mean(x), d.head(6).mean(x)])\nprint([d.head(4).mean(x), d.head(4).mean(x), d.head(4).mean(x)])\n"
    ));
    assert_eq!(calls.output.stdout, "[1, 2, 3]\n[2, 2, 2]\n");
    assert_eq!(
        calls.output.stderr,
        "warning[W0201]: 1 to 3 rows with NA in x were skipped, 3 times (line 2)\nwarning[W0201]: 2 rows with NA in x were skipped, 3 times (line 3)\n"
    );
    // Never across statements: three statements, three lines.
    let apart = run(&format!(
        "{FRAME}let a = d.head(2).mean(x)\nlet b = d.head(4).mean(x)\nlet c = d.head(6).mean(x)\n"
    ));
    assert_eq!(
        apart.output.stderr,
        "warning[W0201]: 1 row with NA in x was skipped (line 2)\nwarning[W0201]: 2 rows with NA in x were skipped (line 3)\nwarning[W0201]: 3 rows with NA in x were skipped (line 4)\n"
    );
}

#[test]
fn a_loop_in_a_loop_and_several_kinds_of_one_statement() {
    // Two passes of four: 1, 2, 3 and 3 missing rows in each, eight warnings in all.
    let nested = run(&format!(
        "{FRAME}let m = [for a in [1, 2] {{ [for k in [2, 4, 6, 8] {{ d.head(k).mean(x) }}] }}]\n"
    ));
    assert_eq!(
        nested.output.stderr,
        "warning[W0201]: 1 to 3 rows with NA in x were skipped, 8 times (line 2)\n"
    );
    // Two kinds of warning in each pass: each is a line, with its help once.
    let kinds = run(&format!(
        "{FRAME}let m = [for k in [2, 4, 6] {{ d.head(k).add(l = log(x - 1)).mean(l) }}]\n"
    ));
    assert_eq!(
        kinds.output.stderr,
        "warning[W0204]: log of zero gave -Inf in 1 row, in each of 3 passes (line 2)\n  = help: `log1p(x)` is log(1 + x) and is finite at zero, and `where(x > 0)` keeps the rows that have a logarithm\nwarning[W0201]: 1 to 3 rows with NA in l were skipped, 3 times (line 2)\n"
    );
    // Another variable is another kind: three counts of each of two variables are two lines.
    let two_variables = run(
        "let d = frame(x = [1.0, NA, 3.0, NA, 5.0, NA], y = [NA, 2.0, NA, 4.0, NA, 6.0])\nlet m = [for k in [2, 4, 6] { d.head(k).mean(x) + d.head(k).mean(y) }]\n",
    );
    assert_eq!(
        two_variables.output.stderr,
        "warning[W0201]: 1 to 3 rows with NA in x were skipped, 3 times (line 2)\nwarning[W0201]: 1 to 3 rows with NA in y were skipped, 3 times (line 2)\n"
    );
}

/// `note` and `warn` of the script are printed each time, as written: the script chose its
/// words, and a number in them may be a name.
#[test]
fn what_the_script_wrote_is_printed_each_time() {
    let outcome = run(
        "for k in [1, 2, 3] { note(join([\"pass\", format(k), \"of 3\"], \" \")) }\nfor k in [1, 2, 3] { warn(join([\"wave\", format(k), \"is short\"], \" \")) }\n",
    );
    assert_eq!(
        outcome.output.stderr,
        "note: pass 1 of 3 (line 1)\nnote: pass 2 of 3 (line 1)\nnote: pass 3 of 3 (line 1)\nwarning: wave 1 is short (line 2)\nwarning: wave 2 is short (line 2)\nwarning: wave 3 is short (line 2)\n"
    );
}

/// Inside a function of the script the engine's notes are in the record alone (open decision
/// #284), so a loop over such a function prints none of them; the function's own `note` is
/// printed each time, and its warnings are one line, which stands where the first of them
/// was raised.
#[test]
fn the_notes_of_a_functions_own_body_are_left_out() {
    let script = format!(
        "{FRAME}/// The mean of the first rows, with a sample taken on the way.\nfn part(d: Frame, k: Int) -> Float {{\n    let some = d.head(k).sample(n: 2, seed: k)\n    note(join([format(k), \"rows taken\"], \" \"))\n    return d.head(k).mean(x)\n}}\nlet m = [for k in [2, 4, 6] {{ part(d, k) }}]\n"
    );
    let outcome = run(&script);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert_eq!(
        outcome.output.stderr,
        "note: 2 rows taken (line 8)\nwarning[W0201]: 1 to 3 rows with NA in x were skipped, 3 times (line 8)\nnote: 4 rows taken (line 8)\nnote: 6 rows taken (line 8)\n"
    );
    // The same steps written in the loop itself print the notes of `sample`, as one line.
    let outcome = run(&format!(
        "{FRAME}let m = [for k in [2, 4, 6] {{ d.head(k).sample(n: 2, seed: k).n_rows() }}]\n"
    ));
    assert_eq!(
        outcome.output.stderr,
        "note: 2 of 2 to 6 rows sampled with seed 2 to 6, 3 times (line 2)\n"
    );
}

// ----- a pragma, `--deny-warnings` and an error see every message -----

#[test]
fn a_pragma_allows_every_form_and_deny_warnings_refuses_each() {
    let allowed = run(&format!(
        "{FRAME}// zeff: allow(W0201) the gaps are known\nlet m = [for k in [2, 4, 6] {{ d.head(k).mean(x) }}]\n"
    ));
    assert_eq!(allowed.output.stderr, "");
    let kept: Vec<&str> = allowed
        .output
        .allowed
        .iter()
        .map(|a| a.message.as_str())
        .collect();
    assert_eq!(
        kept,
        [
            "1 row with NA in x was skipped",
            "2 rows with NA in x were skipped",
            "3 rows with NA in x were skipped"
        ]
    );
    // Refused, each warning is its own error, as it was raised.
    let refused = run_with(
        &format!("{FRAME}let m = [for k in [2, 4, 6] {{ d.head(k).mean(x) }}]\nprint(\"after\")\n"),
        true,
    );
    assert_eq!(refused.exit_code, 3);
    assert_eq!(refused.output.stdout, "");
    let errors: Vec<&str> = refused
        .output
        .stderr
        .lines()
        .filter(|l| l.starts_with("error"))
        .collect();
    assert_eq!(
        errors,
        [
            "error[W0201]: 1 row with NA in x was skipped (line 2)",
            "error[W0201]: 2 rows with NA in x were skipped (line 2)",
            "error[W0201]: 3 rows with NA in x were skipped (line 2)"
        ]
    );
}

/// A statement that fails after its warnings prints them as one line, and then its error
/// whole.
#[test]
fn an_error_is_printed_whole_after_the_line_of_its_warnings() {
    let outcome = run(&format!(
        "{FRAME}let m = [for k in [2, 4, 6, 9] {{ d.head(k).mean(if k < 9 {{ x }} else {{ nothing }}) }}]\n"
    ));
    assert_ne!(outcome.exit_code, 0);
    insta::assert_snapshot!("an_error_after_warnings", outcome.output.stderr);
}

/// Statements of several shapes, read by eye: the words of each line and where it stands
/// among the lines of the other kinds.
#[test]
fn every_shape() {
    let script = format!(
        "{FRAME}let w = dataset(wages)
// counts that differ, with a note of every pass between them
let a = [for s in 1..40 {{ w.sample(n: 100, seed: s).mean(wage) }}]
// one count in most passes
let b = [for k in [4, 4, 4, 4, 2, 6] {{ d.head(k).mean(x) }}]
// items of map
/// The mean of the first rows.
fn first_mean(k: Int) -> Float {{ frame(x = [1.0, NA, 3.0, NA, 5.0, NA, 7.0, 8.0]).head(k).mean(x) }}
let c = map([2, 4, 6, 8, 8], first_mean)
// shares and decimals
let e = [for k in [2, 4, 6] {{ d.head(k).add(l = log(x - 1)).where(l > 0).n_rows() }}]
// one pass alone
let f = [for k in [2] {{ d.head(k).mean(x) }}]
"
    );
    let outcome = run(&script);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    insta::assert_snapshot!("every_shape", outcome.output.stderr);
}

// ----- the property -----

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(48)))]

    /// For any passes over the first `k` rows: the lines printed are one for each count of
    /// missing rows where there are one or two counts, and where there are three or more one
    /// line whose range runs from the fewest to the most and whose count is the number of
    /// passes that met a missing value, with the passes of the loop where a count came twice.
    #[test]
    fn the_range_and_the_count_are_those_of_the_passes(ks in prop::collection::vec(1usize..=8, 1..14)) {
        let list: Vec<String> = ks.iter().map(ToString::to_string).collect();
        let outcome = run(&format!(
            "{FRAME}let m = [for k in [{}] {{ d.head(k).mean(x) }}]\n",
            list.join(", ")
        ));
        prop_assert_eq!(outcome.exit_code, 0, "{}", &outcome.output.stderr);
        let counts: Vec<usize> = ks.iter().map(|k| missing(*k)).filter(|c| *c > 0).collect();
        let mut forms = counts.clone();
        forms.sort_unstable();
        forms.dedup();
        let lines: Vec<&str> = outcome.output.stderr.lines().collect();
        if forms.len() < 3 {
            prop_assert_eq!(lines.len(), forms.len(), "{}", &outcome.output.stderr);
            for line in &lines {
                prop_assert!(line.starts_with("warning[W0201]: "), "{}", line);
                prop_assert!(!line.contains(" to "), "{}", line);
            }
        } else {
            // A count met in two passes or more carries the passes of the loop.
            let twice = forms.iter().any(|f| counts.iter().filter(|c| *c == f).count() > 1);
            let times = if twice {
                format!("{} times in {} passes", counts.len(), ks.len())
            } else {
                format!("{} times", counts.len())
            };
            prop_assert_eq!(
                outcome.output.stderr,
                format!("warning[W0201]: 1 to 3 rows with NA in x were skipped, {times} (line 2)\n")
            );
        }
    }
}
