//! `iterate` (Language Reference, section 5.5; catalogue row 435; release 0.5.0, step 10):
//! the loop to convergence without mutation, its note and its warning, the checks at the call,
//! every message, the EM example of section 5.5 on a two-component mixture, and the properties
//! of the checklist.

use proptest::prelude::*;
use std::path::Path;
use zeff_engine::VERSION;
use zeff_engine::fs::MemoryFileSystem;
use zeff_engine::project::Project;
use zeff_engine::run::{Outcome, run_script};

fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

fn run(script: &str) -> Outcome {
    let fs = MemoryFileSystem::new();
    fs.add_file(
        "/p/zeff.toml",
        format!("[project]\nname = \"p\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\n"),
    );
    let project = Project::open(&fs, Path::new("/p")).unwrap();
    run_script(&fs, &project, "scripts/main.zeff", script)
}

/// Newton's step towards the square root of `a`, and the stopping rule.
const NEWTON: &str = "/// One Newton step.\nfn newton(s: Record, a: Float) -> Record { {x: (s.x + a / s.x) / 2} }\n/// Close enough.\nfn close(old: Record, new: Record) -> Bool { abs(new.x - old.x) < 1e-12 }\n";

/// An entry of the validation record: `iterate` runs functions of the script's, which no other
/// program has, so it is held by the output written in each test or stored beside it.
fn stored(dataset: &str) -> zeff_validation::Check {
    zeff_validation::check("iterate", zeff_validation::STORED, dataset)
}

#[test]
fn iterate_converges_and_notes_the_passes() {
    let out = run(&format!(
        "{NEWTON}let r = iterate(start: {{x: 1.0}}, step: newton, args: {{a: 2.0}}, done: close)\nabs(r.x - sqrt(2)) < 1e-12\nr\n"
    ));
    assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
    // Printed numbers carry seven significant digits, so the closeness is tested in the script.
    assert_eq!(out.output.stdout, "true\nx: 1.414214\n");
    assert!(
        out.output.stderr.contains("passes until done (line 5)"),
        "{}",
        out.output.stderr
    );
    stored("Newton's square root of 2").agreed(
        "the root within 1e-12 of `sqrt(2)`, the state as printed, and the note of the passes",
        3,
    );
}

#[test]
fn done_true_after_the_first_step_gives_one_pass() {
    let out = run(
        "/// Adds one.\nfn inc(s: Record) -> Record { {n: s.n + 1} }\n/// Always.\nfn always(old: Record, new: Record) -> Bool { true }\niterate(start: {n: 0}, step: inc, done: always)\n",
    );
    assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
    assert_eq!(out.output.stdout, "n: 1\n");
    assert!(
        out.output
            .stderr
            .contains("note: 1 pass until done (line 5)"),
        "{}",
        out.output.stderr
    );
    stored("edge cases").edge(
        "`done` true after the first step",
        "one pass: the state after it, and the note `1 pass until done`",
    );
}

#[test]
fn stopping_at_max_returns_the_last_state_and_warns() {
    let out = run(&format!(
        "{NEWTON}iterate(start: {{x: 1.0}}, step: newton, args: {{a: 2.0}}, done: close, max: 1)\n"
    ));
    assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
    assert_eq!(out.output.stdout, "x: 1.5\n");
    assert!(
        out.output
            .stderr
            .contains("iterate stopped at max: 1 pass without done becoming true (line 5)"),
        "{}",
        out.output.stderr
    );
    assert!(
        out.output.stderr.contains("warning[W0805]"),
        "{}",
        out.output.stderr
    );
    stored("edge cases").edge(
        "a step that has not settled at `max:` (Newton's step, max: 1)",
        "the last state, x: 1.5, with warning W0805: iterate stopped at max: 1 pass without done becoming true",
    );
}

#[test]
fn keep_true_gives_every_state_in_order() {
    let out = run(&format!(
        "{NEWTON}let path = iterate(start: {{x: 1.0}}, step: newton, args: {{a: 9.0}}, done: close, keep: true)\npath\n"
    ));
    assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
    // The list begins with the starting state, then a state for each pass (open decision #275:
    // the list begins with the starting state, as a path does). It prints in brackets, read
    // here one record to a line.
    assert!(
        out.output.stdout.starts_with("[{x: 1}, {x: 5}, "),
        "{}",
        out.output.stdout
    );
    let spread = zeff_testkit::spread(&out.output.stdout);
    let lines: Vec<&str> = spread.iter().map(String::as_str).collect();
    assert_eq!(lines[0], "{x: 1}", "{:?}", lines);
    assert_eq!(lines[1], "{x: 5}", "{:?}", lines);
    let passes = lines.len() - 1;
    assert!(
        out.output
            .stderr
            .contains(&format!("{passes} passes until done")),
        "{}",
        out.output.stderr
    );
    stored("Newton's square root of 9, with every state kept").agreed(
        "the starting state, x: 1, the first pass, x: 5, and one state more than the note counts passes",
        3,
    );
}

/// A step that needs no stopping rule: one period of x → x / 2 + 1, counted in `t`.
const HALVE: &str =
    "/// One period.\nfn period(s: Record) -> Record { {t: s.t + 1, x: s.x / 2 + 1} }\n";

#[test]
fn without_done_the_passes_are_exactly_max() {
    // Open decision #275: a loop of fixed length, with neither the note of the passes nor
    // the warning that `done` never became true.
    let out = run(&format!(
        "{HALVE}let ended = iterate(start: {{t: 0, x: 0.0}}, step: period, max: 10)\nended.t\nended.x\n"
    ));
    assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
    assert_eq!(out.output.stderr, "");
    // The same ten steps, made here.
    let mut x = 0.0_f64;
    for _ in 0..10 {
        x = x / 2.0 + 1.0;
    }
    assert_eq!(x, 1.998046875);
    assert_eq!(out.output.stdout, "10\n1.998047\n");
    let out = run(&format!(
        "{HALVE}iterate(start: {{t: 0, x: 0.0}}, step: period, max: 10).x == 1.998046875\n"
    ));
    assert_eq!(out.output.stdout, "true\n", "{}", out.output.stderr);
    // One pass.
    let out = run(&format!(
        "{HALVE}iterate(start: {{t: 0, x: 0.0}}, step: period, max: 1)\n"
    ));
    assert_eq!(
        (out.output.stdout.as_str(), out.output.stderr.as_str()),
        ("t: 1\nx: 1\n", "")
    );
    stored("a loop of fixed length, without `done:`").agreed(
        "ten periods of x / 2 + 1 from 0 give 1.998046875 exactly, as the same steps made in the test, with no note and no warning",
        2,
    );
}

#[test]
fn without_done_a_kept_path_has_the_start_and_max_states_more() {
    let out = run(&format!(
        "{HALVE}let path = iterate(start: {{t: 0, x: 0.0}}, step: period, max: 4, keep: true)\npath\nlen(path)\npath[1].x\npath[5].x\n"
    ));
    assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
    assert_eq!(out.output.stderr, "");
    assert_eq!(
        out.output.stdout,
        "[{t: 0, x: 0}, {t: 1, x: 1}, {t: 2, x: 1.5}, {t: 3, x: 1.75}, {t: 4, x: 1.875}]\n5\n0\n1.875\n"
    );
    stored("a kept path of fixed length").agreed(
        "the starting state and the four after it, 0, 1, 1.5, 1.75 and 1.875",
        5,
    );
}

#[test]
fn done_or_max_is_needed() {
    // With neither, the passes would be the 1,000 of the default, unasked.
    let out = run(&format!(
        "{HALVE}iterate(start: {{t: 0, x: 0.0}}, step: period)\n"
    ));
    assert_eq!(out.exit_code, 1);
    assert!(
        out.output
            .stderr
            .starts_with("error[Z0406]: `iterate` needs `done:` or `max:`"),
        "{}",
        out.output.stderr
    );
    // With `done:` alone the limit is the default, as before.
    let out = run(&format!(
        "{NEWTON}iterate(start: {{x: 1.0}}, step: newton, args: {{a: 2.0}}, done: close).x\n"
    ));
    assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
    stored("edge cases").edge("neither `done:` nor `max:`", "refused, Z0406");
}

#[test]
fn a_step_without_further_parameters_needs_no_args() {
    let out = run(
        "/// Halves towards zero.\nfn halve(s: Record) -> Record { {x: s.x / 2, k: s.k + 1} }\n/// Small.\nfn small(old: Record, new: Record) -> Bool { new.x < 0.01 }\niterate(start: {x: 1.0, k: 0}, step: halve, done: small)\n",
    );
    assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
    assert_eq!(out.output.stdout, "x: 0.0078125\nk: 7\n");
    stored("halving from 1 until below 0.01, the passes counted in the state")
        .agreed("the state after seven passes, both fields", 2);
}

#[test]
fn the_checks_at_the_call() {
    // `args:` is matched against `step`'s parameters by name and type; the fields read from the
    // state against `start:`; `max:` below 1 refused; the required options required.
    let codes = |script: &str| -> Vec<String> {
        let out = run(script);
        assert_eq!(out.exit_code, 1, "{script}\n{}", out.output.stderr);
        out.output
            .stderr
            .lines()
            .filter_map(|l| l.strip_prefix("error[").map(|r| r[..5].to_string()))
            .collect()
    };
    assert_eq!(
        codes(&format!(
            "{NEWTON}iterate(start: {{x: 1.0}}, step: newton, done: close)\n"
        )),
        ["Z0406"]
    );
    // A run stops at the first error: the missing `a` first, the unknown `b` on its own.
    assert_eq!(
        codes(&format!(
            "{NEWTON}iterate(start: {{x: 1.0}}, step: newton, args: {{b: 2.0}}, done: close)\n"
        )),
        ["Z0406"]
    );
    assert_eq!(
        codes(&format!(
            "{NEWTON}iterate(start: {{x: 1.0}}, step: newton, args: {{a: 2.0, b: 1}}, done: close)\n"
        )),
        ["Z0404"]
    );
    assert_eq!(
        codes(&format!(
            "{NEWTON}iterate(start: {{x: 1.0}}, step: newton, args: {{a: \"two\"}}, done: close)\n"
        )),
        ["Z0401"]
    );
    assert_eq!(
        codes(&format!(
            "{NEWTON}iterate(start: {{y: 1.0}}, step: newton, args: {{a: 2.0}}, done: close)\n"
        )),
        ["Z0209"]
    );
    assert_eq!(
        codes(&format!(
            "{NEWTON}iterate(start: {{x: 1.0}}, step: newton, args: {{a: 2.0}}, done: close, max: 0)\n"
        )),
        ["Z0401"]
    );
    assert_eq!(codes("iterate(start: {x: 1.0})\n"), ["Z0406"]);
    let edge = stored("edge cases");
    edge.edge(
        "`step` takes an argument that `args:` does not give",
        "refused, Z0406",
    );
    edge.edge(
        "`args:` gives a field `step` has no parameter for",
        "refused, Z0404",
    );
    edge.edge(
        "`args:` gives text where `step` takes a Float",
        "refused, Z0401",
    );
    edge.edge(
        "`step` reads a field that `start:` does not have",
        "refused, Z0209",
    );
    edge.edge("`max:` of nought", "refused, Z0401");
    edge.edge("`step:`, `done:` and `max:` left out", "refused, Z0406");
}

#[test]
fn a_step_that_changes_the_fields_is_refused_at_the_call() {
    let out = run(
        "/// Grows the record.\nfn grow(s: Record) -> Record { {x: s.x, extra: 1} }\n/// Never.\nfn never(old: Record, new: Record) -> Bool { false }\niterate(start: {x: 1.0}, step: grow, done: never, max: 3)\n",
    );
    assert_eq!(out.exit_code, 1);
    assert!(
        out.output.stderr.contains("error[Z0401]") && out.output.stderr.contains("`extra`"),
        "{}",
        out.output.stderr
    );
    let out = run(
        "/// Shrinks the record.\nfn shrink(s: Record) -> Record { {x: s.x} }\n/// Never.\nfn never(old: Record, new: Record) -> Bool { false }\niterate(start: {x: 1.0, k: 2}, step: shrink, done: never, max: 3)\n",
    );
    assert_eq!(out.exit_code, 1);
    assert!(
        out.output.stderr.contains("error[Z0401]") && out.output.stderr.contains("`k`"),
        "{}",
        out.output.stderr
    );
    let edge = stored("edge cases");
    edge.edge(
        "a step that adds a field to the state",
        "refused at the call, Z0401, naming the field `extra`",
    );
    edge.edge(
        "a step that drops a field of the state",
        "refused at the call, Z0401, naming the field `k`",
    );
}

#[test]
fn done_giving_na_is_refused() {
    let out = run(
        "/// Keeps NA.\nfn blanked(s: Record) -> Record { {x: NA * 1.0} }\n/// Compares with NA.\nfn cmp(old: Record, new: Record) -> Bool { new.x > 0 }\niterate(start: {x: 1.0}, step: blanked, done: cmp)\n",
    );
    assert_eq!(out.exit_code, 1);
    assert!(
        out.output.stderr.contains("error[Z0203]"),
        "{}",
        out.output.stderr
    );
    stored("edge cases").edge(
        "`done` gives NA, from a state that holds NA",
        "the script stops, Z0203",
    );
}

#[test]
fn every_message_of_iterate() {
    let cases: Vec<(&str, String)> = vec![
        ("note_passes", format!("{NEWTON}iterate(start: {{x: 1.0}}, step: newton, args: {{a: 2.0}}, done: close)\n")),
        ("w0805_at_max", format!("{NEWTON}iterate(start: {{x: 1.0}}, step: newton, args: {{a: 2.0}}, done: close, max: 2)\n")),
        ("args_missing", format!("{NEWTON}iterate(start: {{x: 1.0}}, step: newton, done: close)\n")),
        ("args_unknown", format!("{NEWTON}iterate(start: {{x: 1.0}}, step: newton, args: {{a: 2.0, b: 1}}, done: close)\n")),
        ("args_wrong_type", format!("{NEWTON}iterate(start: {{x: 1.0}}, step: newton, args: {{a: \"two\"}}, done: close)\n")),
        ("start_lacks_field", format!("{NEWTON}iterate(start: {{y: 1.0}}, step: newton, args: {{a: 2.0}}, done: close)\n")),
        ("max_below_one", format!("{NEWTON}iterate(start: {{x: 1.0}}, step: newton, args: {{a: 2.0}}, done: close, max: 0)\n")),
        ("options_missing", "iterate(start: {x: 1.0})\n".to_string()),
        ("done_and_max_missing", format!("{HALVE}iterate(start: {{t: 0, x: 0.0}}, step: period)\n")),
        ("without_done", format!("{HALVE}iterate(start: {{t: 0, x: 0.0}}, step: period, max: 3)\n")),
        ("without_done_kept", format!("{HALVE}iterate(start: {{t: 0, x: 0.0}}, step: period, max: 3, keep: true)\n")),
        ("kept_until_done", format!("{NEWTON}iterate(start: {{x: 1.0}}, step: newton, args: {{a: 2.0}}, done: close, keep: true)\n")),
        ("done_that_is_not_a_function", format!("{HALVE}let never = false\niterate(start: {{t: 0, x: 0.0}}, step: period, done: never, max: 3)\n")),
        ("step_adds_field", "/// Grows.\nfn grow(s: Record) -> Record { {x: s.x, extra: 1} }\n/// Never.\nfn never(old: Record, new: Record) -> Bool { false }\niterate(start: {x: 1.0}, step: grow, done: never, max: 3)\n".to_string()),
        ("step_drops_field", "/// Shrinks.\nfn shrink(s: Record) -> Record { {x: s.x} }\n/// Never.\nfn never(old: Record, new: Record) -> Bool { false }\niterate(start: {x: 1.0, k: 2}, step: shrink, done: never, max: 3)\n".to_string()),
        ("done_na", "/// Keeps NA.\nfn blanked(s: Record) -> Record { {x: NA * 1.0} }\n/// Compares with NA.\nfn cmp(old: Record, new: Record) -> Bool { new.x > 0 }\niterate(start: {x: 1.0}, step: blanked, done: cmp)\n".to_string()),
        ("max_from_a_binding", format!("{NEWTON}let m = 0\niterate(start: {{x: 1.0}}, step: newton, args: {{a: 2.0}}, done: close, max: m)\n")),
    ];
    let mut text = String::new();
    for (name, script) in &cases {
        let out = run(script);
        text.push_str(&format!("## {name} (exit {})\n", out.exit_code));
        text.push_str(&out.output.stdout);
        text.push_str(&out.output.stderr);
        text.push('\n');
    }
    insta::assert_snapshot!("every_message", text);
}

/// The EM example of section 5.5 on a two-component normal mixture of the wages, written with
/// `dist.normal().pdf` and the reducers: the E step gives each row its responsibility for the
/// second component, the M step the weighted means, the common standard deviation, the share
/// and the log-likelihood.
const EM: &str = "let w = dataset(wages).where(!is_missing(wage))
/// One E step and one M step for two normals with one sd.
fn em_step(s: Record, data: Frame) -> Record {
    let d = data.add(
        p1 = (1 - s.share) * dist.normal(s.mu1, s.sd).pdf(wage),
        p2 = s.share * dist.normal(s.mu2, s.sd).pdf(wage),
        r = p2 / (p1 + p2),
        ll = log(p1 + p2),
        q = 1 - r)
    let mu1 = d.mean(wage, weights: q)
    let mu2 = d.mean(wage, weights: r)
    let e = d.add(sq = q * (wage - mu1)^2 + r * (wage - mu2)^2)
    {mu1: mu1, mu2: mu2, sd: sqrt(e.mean(sq)), share: d.mean(r), loglik: d.sum(ll)}
}
/// True when the log-likelihood has stopped improving, relative to its size.
fn converged(old: Record, new: Record) -> Bool {
    abs(new.loglik - old.loglik) < 1e-8 * abs(new.loglik)
}
let s0 = {mu1: 10.0, mu2: 30.0, sd: 10.0, share: 0.5, loglik: -1e300}
let fit = iterate(start: s0, step: em_step, args: {data: w}, done: converged, max: 500)
fit
";

#[test]
fn the_em_example_of_section_5_5_converges() {
    let out = run(EM);
    assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
    assert!(
        out.output.stderr.contains("until done") && !out.output.stderr.contains("W0805"),
        "{}",
        out.output.stderr
    );
    insta::assert_snapshot!(
        "em_mixture",
        format!("{}{}", out.output.stdout, out.output.stderr)
    );
    stored("the EM steps of a mixture of two normals on the wages").agreed(
        "the two means, the standard deviation, the share and the log-likelihood where the steps settle, and the note of the passes, as stored",
        6,
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(32)))]

    /// The contraction x → (x + a/x)/2 converges to √a for a from 1e-8 to 1e12, and `keep: true`
    /// gives as many states as passes: the state at the pass the note counts exists, the one
    /// after it does not.
    #[test]
    fn newton_converges_to_the_square_root(exponent in -8f64..12f64) {
        let a = 10f64.powf(exponent);
        let script = format!(
            "{NEWTON}let r = iterate(start: {{x: 1.0}}, step: newton, args: {{a: {a:?}}}, done: close, max: 200)\nabs(r.x - sqrt({a:?})) <= 1e-9 * sqrt({a:?})\n"
        );
        let out = run(&script);
        prop_assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
        prop_assert_eq!(out.output.stdout.trim(), "true", "√{} not reached", a);
        prop_assert!(!out.output.stderr.contains("stopped at max"), "{}", out.output.stderr);
        let note = out.output.stderr.lines().find(|l| l.contains("until done")).expect("the note");
        let passes: usize = note.split_whitespace().nth(1).expect("a count").replace(',', "").parse().expect("a number");
        let script = format!(
            "{NEWTON}let path = iterate(start: {{x: 1.0}}, step: newton, args: {{a: {a:?}}}, done: close, max: 200, keep: true)\npath[1].x == 1\npath[{}].x == r_of_the_last\nattempt(path[{}]).is(Failed)\n",
            passes + 1,
            passes + 2
        ).replace("r_of_the_last", &format!("iterate(start: {{x: 1.0}}, step: newton, args: {{a: {a:?}}}, done: close, max: 200).x"));
        let out = run(&script);
        prop_assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
        prop_assert_eq!(out.output.stdout, "true\ntrue\ntrue\n", "{}", out.output.stderr);
    }

    /// Without `done:` the passes are exactly `max:`: the state counts them, the kept path
    /// has one state more, and its last state is the state returned without `keep:`.
    #[test]
    fn a_loop_of_fixed_length_makes_exactly_max_passes(max in 1i64..40) {
        let script = format!(
            "/// Adds one.\nfn inc(s: Record) -> Record {{ {{n: s.n + 1}} }}\nlet ended = iterate(start: {{n: 0}}, step: inc, max: {max})\nlet path = iterate(start: {{n: 0}}, step: inc, max: {max}, keep: true)\nended.n\nlen(path)\npath[1].n\npath[{}].n\n",
            max + 1
        );
        let out = run(&script);
        prop_assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
        prop_assert_eq!(out.output.stderr.as_str(), "");
        prop_assert_eq!(out.output.stdout, format!("{max}\n{}\n0\n{max}\n", max + 1));
    }

    /// Stopping at `max:` returns the state after exactly `max:` passes and warns.
    #[test]
    fn stopping_at_max_gives_the_state_after_max_passes(max in 1i64..12) {
        let script = format!(
            "/// Adds one.\nfn inc(s: Record) -> Record {{ {{n: s.n + 1}} }}\n/// Never.\nfn never(old: Record, new: Record) -> Bool {{ false }}\niterate(start: {{n: 0}}, step: inc, done: never, max: {max}).n\n"
        );
        let out = run(&script);
        prop_assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
        prop_assert_eq!(out.output.stdout.trim(), max.to_string());
        prop_assert!(out.output.stderr.contains("stopped at max"), "{}", out.output.stderr);
    }
}
