//! A list of variables or of terms under a name, in a formula and in `instruments:` (release
//! 0.11.0, step 43b; open decisions #274 and #323; Language Reference, sections 3.7, 6 and
//! 7.1). `reg(y ~ x)` with `x: Vars` was refused, "no variable `x`", and so was a set made
//! in the script, `let xs = vars(age, tenure)`. Each stands for its variables as terms of the
//! formula: every fit here is the same fit written out.

use proptest::prelude::*;
use zeff_testkit::run;

/// The number of cases of a property run: the usual number, multiplied by
/// `ZEFF_PROPERTY_MULTIPLIER` when the nightly job sets it (testing handbook, section 2.2).
fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

/// What a script prints, with no message at all.
fn prints(script: &str) -> String {
    let outcome = run(script);
    assert_eq!(outcome.exit_code, 0, "{script}:\n{}", outcome.output.stderr);
    assert_eq!(outcome.output.stderr, "", "{script}: no message expected");
    outcome.output.stdout
}

/// What a script prints and says, whatever its exit code.
fn said(script: &str) -> String {
    let outcome = run(script);
    format!(
        "---- exit code {}\n{}{}",
        outcome.exit_code, outcome.output.stdout, outcome.output.stderr
    )
}

/// What a script prints, whatever warnings it draws: a fit by instruments on this data
/// says that its instruments are weak, by a set as written out.
fn prints_with_warnings(script: &str) -> String {
    let outcome = run(script);
    assert_eq!(outcome.exit_code, 0, "{script}:\n{}", outcome.output.stderr);
    assert!(
        !outcome.output.stderr.contains("W0102"),
        "{script}:\n{}",
        outcome.output.stderr
    );
    outcome.output.stdout
}

/// The two halves of what a script prints, which must be the same: the script prints one
/// thing by a set and then the same thing written out.
fn the_same_twice(script: &str) {
    halves_agree(script, &prints(script));
}

/// As [`the_same_twice`], for a fit by instruments.
fn the_same_twice_with_warnings(script: &str) {
    halves_agree(script, &prints_with_warnings(script));
}

fn halves_agree(script: &str, printed: &str) {
    let lines: Vec<&str> = printed.lines().collect();
    assert!(
        !lines.is_empty() && lines.len().is_multiple_of(2),
        "{script}:\n{printed}"
    );
    let (by_a_set, written_out) = lines.split_at(lines.len() / 2);
    assert_eq!(by_a_set, written_out, "{script}:\n{printed}");
}

const STAFF: &str =
    "let staff = dataset(staff)\nlet xs = vars(age, tenure)\nlet zs = vars(offer, distance)\n";

// ----- a set made in the script (#323) -----

/// The case of the entry: each model stopped with Z0101, "no variable `xs` in `staff`".
#[test]
fn a_set_of_the_script_stands_for_its_variables_in_a_formula() {
    the_same_twice(&format!(
        "{STAFF}staff.reg(productivity ~ training + xs)\nstaff.reg(productivity ~ training + age + tenure)\n"
    ));
    // First among the terms, between them, and twice.
    the_same_twice(&format!(
        "{STAFF}staff.reg(productivity ~ xs + training + zs).coef()\nstaff.reg(productivity ~ age + tenure + training + offer + distance).coef()\n"
    ));
    // With fixed effects, robust errors and an interaction beside it.
    the_same_twice(&format!(
        "{STAFF}staff.reg(productivity ~ training + xs + age:offer, fe: site, se: robust)\nstaff.reg(productivity ~ training + age + tenure + age:offer, fe: site, se: robust)\n"
    ));
}

/// And in `instruments:`, on the right of `~` and on the left.
#[test]
fn a_set_stands_for_its_variables_in_instruments() {
    the_same_twice(&format!(
        "{STAFF}staff.ivreg(productivity ~ training + xs, instruments: training ~ zs)\nstaff.ivreg(productivity ~ training + age + tenure, instruments: training ~ offer + distance)\n"
    ));
    the_same_twice_with_warnings(&format!(
        "{STAFF}let endog = vars(training, tenure)\nstaff.ivreg(productivity ~ age + endog, instruments: endog ~ zs).coef()\nstaff.ivreg(productivity ~ age + training + tenure, instruments: training + tenure ~ offer + distance).coef()\n"
    ));
}

/// Under `fe:` a set names the effects absorbed.
#[test]
fn a_set_stands_for_its_variables_under_fe() {
    the_same_twice(
        "let staff = dataset(staff)\nlet by = vars(site, region)\nstaff.reg(productivity ~ training + age, fe: by)\nstaff.reg(productivity ~ training + age, fe: site + region)\n",
    );
}

/// A formula under a name takes a set as its terms, `f + xs` adds them and `f - xs` takes
/// each of them out. No frame is in scope there, so the set is what the name means.
#[test]
fn a_formula_under_a_name_takes_adds_and_removes_a_set() {
    assert_eq!(
        prints(&format!(
            "{STAFF}let f = productivity ~ training + xs\nf\nf - xs\nf - xs + zs\n(productivity ~ training) + xs + zs - xs\n"
        )),
        "productivity ~ training + age + tenure\nproductivity ~ training\nproductivity ~ training + offer + distance\nproductivity ~ training + offer + distance\n"
    );
    the_same_twice(&format!(
        "{STAFF}let f = productivity ~ training\nstaff.reg(f + xs).coef()\nstaff.reg(f + age + tenure).coef()\n"
    ));
    // A variable of the set that the formula does not have is said, as for one written.
    let outcome = run(&format!(
        "{STAFF}let f = productivity ~ training + age\nf - xs\n"
    ));
    assert_eq!(outcome.output.stdout, "productivity ~ training\n");
    assert_eq!(
        outcome.output.stderr,
        "note: `- tenure` removed nothing: the formula has no term `tenure` (line 5)\n"
    );
}

/// A range named in a set stays a range until it meets the frame.
#[test]
fn a_range_in_a_set_is_the_range() {
    the_same_twice(
        "let staff = dataset(staff)\nlet xs = vars(training, age..distance)\nstaff.reg(productivity ~ xs).coef()\nstaff.reg(productivity ~ training + age..distance).coef()\n",
    );
}

/// A loop over sets: the loop variable is the set of the pass.
#[test]
fn a_loop_runs_over_sets() {
    the_same_twice(
        "let staff = dataset(staff)\nfor xs in [vars(age), vars(age, tenure)] {\n    print(staff.reg(productivity ~ training + xs).coef())\n}\nprint(staff.reg(productivity ~ training + age).coef())\nprint(staff.reg(productivity ~ training + age + tenure).coef())\n",
    );
}

/// Section 6's order: a variable of the frame comes before a set of the script of the same
/// name, with W0102 to say that both exist. In a formula, in `instruments:` and as an
/// argument that takes variables.
#[test]
fn a_variable_of_the_frame_comes_before_a_set_of_its_name() {
    let head = "let staff = dataset(staff)\nlet age = vars(tenure, offer)\n";
    let warning = |line: u32| {
        format!(
            "warning[W0102]: `age` is both a variable of staff and a binding. The variable was used (line {line})\n"
        )
    };
    let outcome = run(&format!(
        "{head}staff.reg(productivity ~ training + age).coef()\n"
    ));
    assert_eq!(
        outcome.output.stdout,
        prints("dataset(staff).reg(productivity ~ training + age).coef()\n")
    );
    assert!(
        outcome.output.stderr.starts_with(&warning(3)),
        "{}",
        outcome.output.stderr
    );
    let outcome = run(&format!(
        "{head}staff.ivreg(productivity ~ training + tenure, instruments: training ~ age).coef()\n"
    ));
    assert_eq!(
        outcome.output.stdout,
        run(
            "dataset(staff).ivreg(productivity ~ training + tenure, instruments: training ~ age).coef()\n"
        )
        .output
        .stdout
    );
    assert!(
        outcome.output.stderr.starts_with(&warning(3)),
        "{}",
        outcome.output.stderr
    );
    let outcome = run(&format!("{head}staff.summary(age, stats: [n, mean])\n"));
    assert_eq!(
        outcome.output.stdout,
        prints("dataset(staff).summary(age, stats: [n, mean])\n")
    );
    assert!(
        outcome.output.stderr.starts_with(&warning(3)),
        "{}",
        outcome.output.stderr
    );
    // Where the frame has no variable of that name the set is used, and nothing is said.
    the_same_twice(
        "let other = dataset(staff).rename(years = age)\nlet age = vars(tenure, offer)\nother.reg(productivity ~ training + age).coef()\nother.reg(productivity ~ training + tenure + offer).coef()\n",
    );
    the_same_twice(
        "let other = dataset(staff).rename(years = age)\nlet age = vars(tenure, offer)\nother.summary(age, stats: [n, mean])\nother.summary([tenure, offer], stats: [n, mean])\n",
    );
}

// ----- a parameter of a function (#274) -----

const FITS: &str = "/// A fit on a list of regressors.\nfn fit_on(data: Frame, y: Var, x: Vars) -> RegFit {\n    data.reg(y ~ x)\n}\n/// A fit with effects absorbed.\nfn fit_fe(data: Frame, y: Var, x: Vars, by: Terms) -> RegFit {\n    data.reg(y ~ training + x, fe: by)\n}\n/// A fit on terms.\nfn fit_terms(data: Frame, t: Terms) -> RegFit {\n    data.reg(productivity ~ training + t)\n}\n/// By instruments.\nfn fit_iv(data: Frame, f: Formula, endog: Vars, by: Vars) -> IvFit {\n    data.ivreg(f + endog, instruments: endog ~ by)\n}\n/// A formula less some variables.\nfn less(f: Formula, x: Vars) -> Formula {\n    f - x\n}\nlet staff = dataset(staff)\n";

/// The case of the entry: `reg(z ~ x)` with `x: Vars` was Z0101, "no variable `x`".
#[test]
fn a_list_of_variables_given_to_a_function_stands_for_them() {
    the_same_twice(&format!(
        "{FITS}staff.fit_on(productivity, [training, age])\nstaff.reg(productivity ~ training + age)\n"
    ));
    the_same_twice(&format!(
        "{FITS}staff.fit_on(productivity, [training, age..distance]).coef()\nstaff.reg(productivity ~ training + age..distance).coef()\n"
    ));
    // One variable given where a list is taken.
    the_same_twice(&format!(
        "{FITS}staff.fit_on(productivity, [tenure]).coef()\nstaff.reg(productivity ~ tenure).coef()\n"
    ));
    // A set of the script handed on.
    the_same_twice(&format!(
        "{FITS}let xs = vars(training, tenure)\nstaff.fit_on(productivity, xs).coef()\nstaff.reg(productivity ~ training + tenure).coef()\n"
    ));
}

/// A `Terms` parameter, in a formula and as the fixed effects.
#[test]
fn terms_given_to_a_function_stand_for_themselves() {
    the_same_twice(&format!(
        "{FITS}staff.fit_terms(t: age:tenure + offer).coef()\nstaff.reg(productivity ~ training + age:tenure + offer).coef()\n"
    ));
    the_same_twice(&format!(
        "{FITS}staff.fit_fe(productivity, [age, tenure], by: site + region).coef()\nstaff.reg(productivity ~ training + age + tenure, fe: site + region).coef()\n"
    ));
}

/// In `instruments:` and under `f + x` and `f - x` inside a function.
#[test]
fn a_function_builds_instruments_and_formulas_from_lists() {
    the_same_twice_with_warnings(&format!(
        "{FITS}staff.fit_iv(productivity ~ age, [training, tenure], [offer, distance]).coef()\nstaff.ivreg(productivity ~ age + training + tenure, instruments: training + tenure ~ offer + distance).coef()\n"
    ));
    assert_eq!(
        prints(&format!(
            "{FITS}less(productivity ~ training + age + tenure, [age, tenure])\n"
        )),
        "productivity ~ training\n"
    );
}

/// Inside a function a parameter comes before a variable of the frame of its name, with no
/// warning (section 6): `age` here is the list the caller gave.
#[test]
fn a_parameter_comes_before_a_variable_of_its_name() {
    the_same_twice(
        "/// A parameter named as a variable of the frame.\nfn fit(data: Frame, age: Vars) -> RegFit {\n    data.reg(productivity ~ training + age)\n}\nlet staff = dataset(staff)\nstaff.fit([tenure, offer]).coef()\nstaff.reg(productivity ~ training + tenure + offer).coef()\n",
    );
}

/// So does one variable given under such a name, and a set made inside the function: only a
/// set of the script comes after the frame's variables.
#[test]
fn a_name_bound_inside_a_function_comes_before_a_variable_of_its_name() {
    the_same_twice(
        "/// One variable under the name of another.\nfn fit(data: Frame, age: Var) -> RegFit {\n    data.reg(productivity ~ training + age)\n}\nlet staff = dataset(staff)\nstaff.fit(tenure).coef()\nstaff.reg(productivity ~ training + tenure).coef()\n",
    );
    the_same_twice(
        "/// A set made inside, in a formula.\nfn fit(data: Frame) -> RegFit {\n    let age = vars(tenure, offer)\n    data.reg(productivity ~ training + age)\n}\nlet staff = dataset(staff)\nstaff.fit().coef()\nstaff.reg(productivity ~ training + tenure + offer).coef()\n",
    );
    the_same_twice(
        "/// A set made inside, as an argument.\nfn cut(data: Frame) -> Frame {\n    let age = vars(tenure, offer)\n    data.select(age).head(2)\n}\nlet staff = dataset(staff)\nstaff.cut()\nstaff.select([tenure, offer]).head(2)\n",
    );
}

/// A loop variable of the script that has the name of a variable of the frame is refused by
/// name, as section 6 has it (Z0106), whether it holds one variable or a set, in a formula
/// and as an argument, on a frame the checker knows and on one known only when the script
/// runs.
#[test]
fn a_loop_variable_of_the_name_of_a_variable_is_refused() {
    let unseen = "/// A frame the checker cannot see into.\nfn give(k: Int) -> Frame {\n    dataset(staff).head(k)\n}\nlet staff = give(2000)\n";
    for head in ["let staff = dataset(staff)\n", unseen] {
        for body in [
            "for age in vars(tenure, offer) {\n    print(staff.reg(productivity ~ training + age).coef())\n}\n",
            "for age in [vars(tenure, offer)] {\n    print(staff.reg(productivity ~ training + age).coef())\n}\n",
            "for age in [vars(tenure, offer)] {\n    print(staff.ivreg(productivity ~ training, instruments: training ~ age).coef())\n}\n",
            "for age in [vars(tenure, offer)] {\n    print(staff.select(age).head(2))\n}\n",
        ] {
            let outcome = run(&format!("{head}{body}"));
            assert_eq!(outcome.exit_code, 1, "{head}{body}");
            assert_eq!(outcome.output.stdout, "", "{head}{body}");
            assert!(
                outcome.output.stderr.starts_with(
                    "error[Z0106]: `age` is both a loop variable or parameter and a variable of staff\n"
                ),
                "{head}{body}:\n{}",
                outcome.output.stderr
            );
        }
    }
}

// ----- what is refused -----

/// Where one variable stands, a list is refused: as the outcome, and as a part of an
/// interaction or a product, as a range is. And what `instruments:` owes the formula is
/// checked when the statement runs, on the variables the sets name.
#[test]
fn every_message_of_a_set_in_a_formula() {
    let mut all = String::new();
    for script in [
        format!("{STAFF}staff.reg(xs ~ training)\n"),
        format!("{STAFF}staff.reg(productivity ~ xs:training)\n"),
        format!("{STAFF}staff.reg(productivity ~ training * xs)\n"),
        format!(
            "{FITS}/// Terms as an outcome.\nfn odd(data: Frame, t: Terms) -> RegFit {{\n    data.reg(t ~ training)\n}}\nstaff.odd(t: age + tenure)\n"
        ),
        // A variable the frame does not have, named by a set.
        format!("{STAFF}let more = vars(age, wage)\nstaff.reg(productivity ~ training + more)\n"),
        // An instrumented variable that is no regressor, and too few instruments.
        format!("{STAFF}staff.ivreg(productivity ~ training + age, instruments: xs ~ zs)\n"),
        format!(
            "{STAFF}let one = vars(offer)\nstaff.ivreg(productivity ~ training + xs, instruments: xs ~ one)\n"
        ),
        // A variable on both sides of `~`, through two sets.
        format!("{STAFF}staff.ivreg(productivity ~ training + xs, instruments: xs ~ xs)\n"),
    ] {
        all.push_str(&format!("==== {script}{}\n", said(&script)));
    }
    insta::assert_snapshot!("every_message", all);
}

// ----- a property -----

const REGRESSORS: [&str; 5] = ["age", "offer", "distance", "training", "tenure"];

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(12)))]

    /// Any variables, in any order, as a set of the script and as a list given to a function,
    /// give the fit of the same variables written out with `+`.
    #[test]
    fn any_set_gives_the_fit_written_out(
        order in Just(REGRESSORS.to_vec()).prop_shuffle(),
        taken in 1usize..=5,
        fixed in any::<bool>(),
    ) {
        let names = &order[..taken];
        let options = if fixed { ", fe: site" } else { "" };
        let script = format!(
            "/// A fit on a list of regressors.\nfn fit_on(data: Frame, x: Vars) -> RegFit {{\n    data.reg(productivity ~ x{options})\n}}\nlet staff = dataset(staff)\nlet xs = vars({})\nprint(staff.reg(productivity ~ xs{options}).coef())\nprint(staff.fit_on([{}]).coef())\nprint(staff.reg(productivity ~ {}{options}).coef())\n",
            names.join(", "),
            names.join(", "),
            names.join(" + "),
        );
        let printed = prints(&script);
        let lines: Vec<&str> = printed.lines().collect();
        prop_assert_eq!(lines.len() % 3, 0, "{}", printed);
        let third = lines.len() / 3;
        prop_assert_eq!(&lines[..third], &lines[third..2 * third], "{}", script);
        prop_assert_eq!(&lines[..third], &lines[2 * third..], "{}", script);
    }
}
