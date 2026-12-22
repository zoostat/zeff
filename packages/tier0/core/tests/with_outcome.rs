//! `f.with_outcome(outcome)`, the formula with another outcome (release 0.11.0, step 43c; open
//! decision #274; Language Reference, section 7.1), against R's `update(f, y ~ .)` on the
//! formulas of `tests/reference/r/with_outcome.R`, exact, and against the same formula written
//! out: its text, and the fits of `reg`, `ivreg` and `glm` on two built-in datasets.

use proptest::prelude::*;
use serde_json::Value as Json;
use zeff_testkit::{root, run};

/// The file R's answers were written to.
const REFERENCE: &str = "r/with_outcome.json";

fn r_reference() -> Json {
    let path = root().join("tests/reference/r/with_outcome.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

/// An entry of the validation record held to the output written in the test.
fn stored(dataset: &str) -> zeff_validation::Check {
    zeff_validation::check("with_outcome", zeff_validation::STORED, dataset)
}

fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

/// The lines a script prints, with no message.
fn printed(script: &str) -> Vec<String> {
    let out = run(script);
    assert_eq!(out.exit_code, 0, "{script}\n{}", out.output.stderr);
    assert_eq!(out.output.stderr, "", "{script}");
    out.output.stdout.lines().map(str::to_string).collect()
}

/// The lines a script prints, whatever notes and warnings it draws.
fn printed_with_messages(script: &str) -> Vec<String> {
    let out = run(script);
    assert_eq!(out.exit_code, 0, "{script}\n{}", out.output.stderr);
    out.output.stdout.lines().map(str::to_string).collect()
}

/// What a script prints and says, whatever its exit code.
fn said(script: &str) -> String {
    let out = run(script);
    format!(
        "---- exit code {}\n{}{}",
        out.exit_code, out.output.stdout, out.output.stderr
    )
}

/// The two halves of what was printed, which must be the same: one thing by `with_outcome`
/// and then the same thing with the formula written out.
fn halves_agree(script: &str, lines: &[String]) {
    assert!(
        !lines.is_empty() && lines.len().is_multiple_of(2),
        "{script}:\n{lines:?}"
    );
    let (by_the_function, written_out) = lines.split_at(lines.len() / 2);
    assert_eq!(by_the_function, written_out, "{script}");
}

// ----- against R -----

/// Each formula of the reference with its new outcome: the text R's `update` gives, the terms
/// and the intercept R's `terms` reads from it, and the first outcome put back.
#[test]
fn the_formula_is_the_one_r_gives() {
    let reference = r_reference();
    let cases = reference["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 11);
    for case in cases {
        let text = |key: &str| case[key].as_str().unwrap().to_string();
        let (formula, outcome) = (text("formula"), text("outcome"));
        let first = formula.split(" ~ ").next().unwrap();
        let lines = printed(&format!(
            "let f = {formula}\nlet g = f.with_outcome({outcome})\ng\ng.with_outcome({first})\nf\n"
        ));
        let record = zeff_validation::check(
            "with_outcome",
            REFERENCE,
            &format!("the formula `{formula}` of {}", text("dataset")),
        );
        assert_eq!(lines[0], text("updated"), "{formula}");
        record.agreed("the formula with its new outcome, as text", 1);
        // R's own reading of what it gave: the terms in their order, and the intercept.
        let terms: Vec<&str> = case["terms"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t.as_str().unwrap())
            .collect();
        let no_intercept = if case["intercept"] == 0 { " - 1" } else { "" };
        assert_eq!(
            lines[0],
            format!("{outcome} ~ {}{no_intercept}", terms.join(" + ")),
            "{formula}"
        );
        record.agreed("the terms in their order, and the intercept", 2);
        assert_eq!(lines[1], text("back"), "{formula}");
        record.agreed("the first outcome put back", 1);
        // The formula given is as it was.
        assert_eq!(lines[2], formula);
    }
}

// ----- against the formula written out -----

/// On the built-in staff: least squares, with fixed effects and robust errors, and by
/// instruments. The printed fit, with its heading, is that of the formula written out.
#[test]
fn fits_on_staff_are_those_of_the_formula_written_out() {
    let head = "let staff = dataset(staff)\nlet f = productivity ~ training + age\n";
    for (by_the_function, written_out) in [
        (
            "staff.reg(f.with_outcome(tenure))",
            "staff.reg(tenure ~ training + age)",
        ),
        (
            "staff.reg(f.with_outcome(tenure) + offer, fe: site, se: robust)",
            "staff.reg(tenure ~ training + age + offer, fe: site, se: robust)",
        ),
        (
            "staff.ivreg(f.with_outcome(tenure), instruments: training ~ offer + distance)",
            "staff.ivreg(tenure ~ training + age, instruments: training ~ offer + distance)",
        ),
        (
            "staff.reg((f - age).with_outcome(distance) - 1)",
            "staff.reg(distance ~ training - 1)",
        ),
    ] {
        let script = format!("{head}{by_the_function}\n{written_out}\n");
        halves_agree(&script, &printed_with_messages(&script));
    }
    stored("the built-in staff").agreed(
        "the printed fits of reg, with fixed effects and robust errors, and of ivreg",
        4,
    );
}

/// On the built-in wages: least squares on each of two outcomes from one formula, and a
/// logistic fit.
#[test]
fn fits_on_wages_are_those_of_the_formula_written_out() {
    let head = "let w = dataset(wages).where(year == 2020)\nlet f = wage ~ educ + exper + female\n";
    for (by_the_function, written_out) in [
        (
            "for y in vars(wage, hours) {\n    print(w.reg(f.with_outcome(y)).coef())\n}",
            "print(w.reg(wage ~ educ + exper + female).coef())\nprint(w.reg(hours ~ educ + exper + female).coef())",
        ),
        (
            "w.glm(f.with_outcome(union), family: binomial)",
            "w.glm(union ~ educ + exper + female, family: binomial)",
        ),
    ] {
        let script = format!("{head}{by_the_function}\n{written_out}\n");
        halves_agree(&script, &printed_with_messages(&script));
    }
    stored("the built-in wages").agreed(
        "the coefficients of reg on two outcomes, and the printed fit of glm",
        3,
    );
}

/// The estimator of the owner's note on functions, a logistic regression by repeated least
/// squares, as he wrote it: its formula names the working response, `work ~ ...`.
const AS_WRITTEN: &str = "/// One Newton step: weighted least squares on the working response.
fn logit_pass(state: Record, f: Formula, y: Var) -> Record {
    let d = state.data.update(
        p = inv_logit(eta),
        w = p * (1 - p),
    )
    let d = d.update(work = eta + (y_obs - p) / w)
    let fit = d.reg(f, weights: w, weight_type: analytic)
    let d = d.update(eta = fit.fitted())
    let d = d.update(ll = y_obs * log(inv_logit(eta)) + (1 - y_obs) * log(1 - inv_logit(eta)))
    {data: d, fit: fit, loglik: d.sum(ll)}
}

/// True when the log-likelihood has stopped rising.
fn logit_done(old: Record, new: Record) -> Bool {
    abs(new.loglik - old.loglik) < 1e-10
}

/// Coefficients of a logistic regression of the 0/1 outcome y; f is written with `work` as its outcome.
fn logit_fit(data: Frame, f: Formula, y: Var) -> Record {
    let d = data.add(y_obs = to(y, Float), eta = 0.0, p = 0.5, w = 0.25, work = 0.0, ll = 0.0)
    let s0 = {data: d, fit: d.reg(f), loglik: -Inf}
    let out = iterate(start: s0, step: logit_pass, done: logit_done, args: {f: f, y: y}, max: 50)
    {coef: out.fit.coef(), loglik: out.loglik}
}

let wages = dataset(wages).where(year == 2020 && !is_missing(exper))
";

/// The estimator runs unchanged, and gives the coefficients of `glm`. Written with
/// `with_outcome`, it is handed the model as its caller thinks of it, `union ~ ...`, and
/// puts its working response in the outcome's place itself.
#[test]
fn the_logistic_estimator_of_the_note_on_functions() {
    let as_written = format!(
        "{AS_WRITTEN}let fit = wages.logit_fit(work ~ educ + exper + female, y: union)\nfit.coef\nwages.glm(union ~ educ + exper + female, family: binomial).coef()\n"
    );
    let lines = printed(&as_written);
    assert_eq!(lines.len(), 8, "{lines:?}");
    halves_agree(&as_written, &lines);

    let with_the_function = AS_WRITTEN
        .replace(
            "    let s0 = {data: d, fit: d.reg(f), loglik: -Inf}\n    let out = iterate(start: s0, step: logit_pass, done: logit_done, args: {f: f, y: y}, max: 50)",
            "    let g = f.with_outcome(work)\n    let s0 = {data: d, fit: d.reg(g), loglik: -Inf}\n    let out = iterate(start: s0, step: logit_pass, done: logit_done, args: {f: g, y: y}, max: 50)",
        )
        .replace(
            "f is written with `work` as its outcome.",
            "f is the model, as for `glm`.",
        );
    assert!(with_the_function.contains("f.with_outcome(work)"));
    let script = format!(
        "{with_the_function}let fit = wages.logit_fit(union ~ educ + exper + female, y: union)\nfit.coef\nwages.glm(union ~ educ + exper + female, family: binomial).coef()\n"
    );
    let lines = printed(&script);
    assert_eq!(lines.len(), 8, "{lines:?}");
    halves_agree(&script, &lines);
    stored("the logistic estimator of the note on functions, on wages of 2020").agreed(
        "the four coefficients, those of glm to the digits printed",
        4,
    );
}

// ----- the edge cases -----

/// The outcome by each way a variable is named, and what is kept.
#[test]
fn the_ways_an_outcome_is_named() {
    let head = "let f = productivity ~ training + age\n";
    for (what, call, gives) in [
        (
            "a bare name",
            "f.with_outcome(tenure)",
            "tenure ~ training + age",
        ),
        (
            "the argument by its name",
            "f.with_outcome(outcome: tenure)",
            "tenure ~ training + age",
        ),
        (
            "the function form",
            "with_outcome(f, tenure)",
            "tenure ~ training + age",
        ),
        (
            "a name in backticks",
            "f.with_outcome(`tenure`)",
            "tenure ~ training + age",
        ),
        (
            "a binding that holds one variable",
            "let v = vars(distance)\nf.with_outcome(v)",
            "distance ~ training + age",
        ),
        (
            "the outcome the formula has",
            "f.with_outcome(productivity)",
            "productivity ~ training + age",
        ),
        (
            "a variable among the terms, as a formula written out may have",
            "f.with_outcome(age)",
            "age ~ training + age",
        ),
        (
            "twice, where the second outcome stays",
            "f.with_outcome(tenure).with_outcome(offer)",
            "offer ~ training + age",
        ),
        (
            "a formula with no intercept, an interaction and a product",
            "(productivity ~ training * age + age:tenure - 1).with_outcome(distance)",
            "distance ~ training * age + age:tenure - 1",
        ),
        (
            "a formula with a range of variables",
            "(productivity ~ training + age..distance).with_outcome(tenure)",
            "tenure ~ training + age..distance",
        ),
        (
            "a formula whose outcome is an expression",
            "(log(productivity) ~ training).with_outcome(tenure)",
            "tenure ~ training",
        ),
        (
            "terms added and taken out after it",
            "f.with_outcome(tenure) - age + distance",
            "tenure ~ training + distance",
        ),
        ("its type", "type_of(f.with_outcome(tenure))", "Formula"),
    ] {
        let lines = printed(&format!("{head}{call}\n"));
        assert_eq!(lines, [gives], "{what}: {call}");
        stored("edge cases").edge(what, gives);
    }
    // The formula given is not changed.
    assert_eq!(
        printed(&format!("{head}let g = f.with_outcome(tenure)\nf\n")),
        ["productivity ~ training + age"]
    );
    // A loop variable that holds a variable.
    assert_eq!(
        printed(&format!(
            "{head}for y in vars(tenure, offer) {{\n    print(f.with_outcome(y))\n}}\n"
        )),
        ["tenure ~ training + age", "offer ~ training + age"]
    );
    stored("edge cases").edge(
        "a loop variable that holds a variable",
        "that variable is the outcome in each pass",
    );
}

/// Inside a frame's method the name is a variable of the frame first, as section 6 has it:
/// a set of the script of the same name comes second, with a warning.
#[test]
fn a_variable_of_the_frame_comes_before_a_set_of_its_name() {
    let out = run(
        "let staff = dataset(staff)\nlet f = productivity ~ training + age\nlet tenure = vars(offer)\nstaff.reg(f.with_outcome(tenure)).coef()\nf.with_outcome(tenure)\n",
    );
    assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
    let lines: Vec<&str> = out.output.stdout.lines().collect();
    assert_eq!(
        &lines[..3],
        printed("dataset(staff).reg(tenure ~ training + age).coef()\n")
    );
    // With no frame in sight the name is the set.
    assert_eq!(lines[3], "offer ~ training + age");
    assert!(
        out.output.stderr.starts_with(
            "warning[W0102]: `tenure` is both a variable of staff and a binding. The variable was used (line 4)\n"
        ),
        "{}",
        out.output.stderr
    );
    stored("edge cases").edge(
        "a set of the script named as a variable of the frame, inside a frame's method",
        "the variable, with W0102",
    );
}

/// Every refusal, as it is printed.
#[test]
fn every_message() {
    let head = "let staff = dataset(staff)\nlet f = productivity ~ training + age\n";
    let mut all = String::new();
    for (what, call) in [
        ("an expression", "f.with_outcome(log(tenure))"),
        ("text", "f.with_outcome(\"tenure\")"),
        ("NA", "f.with_outcome(NA)"),
        ("two variables", "f.with_outcome(vars(tenure, offer))"),
        ("a list", "f.with_outcome([tenure, offer])"),
        ("no outcome", "f.with_outcome()"),
        ("one argument too many", "f.with_outcome(tenure, offer)"),
        ("a frame before it", "staff.with_outcome(tenure)"),
        ("a number before it", "5.with_outcome(tenure)"),
        (
            "a variable the frame does not have, when the formula meets the frame",
            "staff.reg(f.with_outcome(wage))",
        ),
        (
            "an optional variable of a function that the caller left out",
            "/// Another outcome, which may be left out.\nfn again(g: Formula, y: Var?) -> Formula {\n    g.with_outcome(y)\n}\nagain(f, tenure)\nagain(f)",
        ),
    ] {
        let script = format!("{head}{call}\n");
        let outcome = said(&script);
        let first = outcome
            .lines()
            .find(|l| l.starts_with("error["))
            .unwrap_or_else(|| panic!("{what}: no error\n{outcome}"));
        stored("edge cases").edge(what, first);
        all.push_str(&format!("==== {what}\n{call}\n{outcome}\n"));
    }
    insta::assert_snapshot!("every_message", all);
}

// ----- properties -----

const NAMES: [&str; 6] = [
    "age",
    "offer",
    "distance",
    "training",
    "tenure",
    "productivity",
];

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(16)))]

    /// For any terms and any two outcomes: the formula is the new outcome with the terms as
    /// they were written, the second of two outcomes alone stays, the first outcome put back
    /// gives the first formula, and the formula given is unchanged.
    #[test]
    fn the_terms_are_kept_and_the_last_outcome_stays(
        order in Just(NAMES.to_vec()).prop_shuffle(),
        taken in 1usize..=3,
        joins in proptest::collection::vec(0usize..3, 2),
        no_intercept in any::<bool>(),
    ) {
        let (first, second, third) = (order[3], order[4], order[5]);
        let mut terms = order[0].to_string();
        for (i, name) in order[1..taken].iter().enumerate() {
            terms.push_str([" + ", ":", " * "][joins[i]]);
            terms.push_str(name);
        }
        if no_intercept {
            terms.push_str(" - 1");
        }
        let lines = printed(&format!(
            "let f = {first} ~ {terms}\nlet g = f.with_outcome({second})\ng\ng.with_outcome({third})\ng.with_outcome({first})\nf\n{second} ~ {terms}\n"
        ));
        prop_assert_eq!(&lines[0], &lines[4], "{}", terms);
        prop_assert_eq!(&lines[0], &format!("{second} ~ {terms}"));
        prop_assert_eq!(&lines[1], &format!("{third} ~ {terms}"));
        prop_assert_eq!(&lines[2], &lines[3]);
        prop_assert_eq!(&lines[3], &format!("{first} ~ {terms}"));
    }
}
