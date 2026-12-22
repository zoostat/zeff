//! A row whose `case` condition is `NA` (Language Reference, section 5.1; open decision #239,
//! release 0.11.0, step 45a). The rule stands: an arm whose condition is `NA` does not match,
//! so such a row goes on to the next arm and, where there is one, to the catch-all `_`. With
//! `case { wage > 30 => "high", _ => "low" }` the 211 workers of `wages` with no wage were
//! classed "low" and nothing said so. W0214 now counts the rows, names the variables whose
//! `NA` sent them there and shows the arm that keeps them apart.

use zeff_testkit::run;

const W: &str = "let w = dataset(wages)\n";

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

/// What a script prints, with no warning: a `where` on a variable with missing values may
/// add its note of the rows it dropped.
fn prints_unwarned(script: &str) -> String {
    let outcome = run(script);
    assert_eq!(outcome.exit_code, 0, "{script}:\n{}", outcome.output.stderr);
    assert!(
        !outcome.output.stderr.contains("warning["),
        "{script}:\n{}",
        outcome.output.stderr
    );
    outcome.output.stdout
}

/// The messages of a script that runs.
fn messages(script: &str) -> String {
    let outcome = run(script);
    assert_eq!(outcome.exit_code, 0, "{script}:\n{}", outcome.output.stderr);
    outcome.output.stderr
}

#[test]
fn the_example_of_the_entry() {
    let script = format!(
        "{W}let d = w.add(hi = case {{ wage > 30 => \"high\", _ => \"low\" }})\n\
         d.where(hi == \"low\").n_rows()\n\
         d.where(hi == \"high\").n_rows()\n\
         w.where(is_missing(wage)).n_rows()\n\
         w.where(wage <= 30).n_rows()\n"
    );
    let outcome = run(&script);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    // The rule is unchanged: the 211 rows with no wage are "low", with the 12,165 whose
    // wage is 30 or less.
    assert_eq!(outcome.output.stdout, "12376\n6036\n211\n12165\n");
    assert!(
        outcome.output.stderr.starts_with(
            "warning[W0214]: 211 rows took the value of the `_` arm of the `case` because `wage` is NA there (line 2)\n  \
             = help: an arm whose condition is NA does not match. To keep a missing value missing, add a first arm, `is_missing(wage) => NA`\n"
        ),
        "{}",
        outcome.output.stderr
    );
    assert_eq!(outcome.output.stderr.matches("warning[").count(), 1);
}

#[test]
fn the_arm_the_help_shows_keeps_them_apart_and_says_nothing() {
    let printed = prints_unwarned(&format!(
        "{W}let d = w.add(hi = case {{ is_missing(wage) => NA, wage > 30 => \"high\", _ => \"low\" }})\n\
         d.where(hi == \"low\").n_rows()\n\
         d.where(is_missing(hi)).n_rows()\n"
    ));
    assert_eq!(printed, "12165\n211\n");
    // An arm of their own, anywhere before the catch-all.
    let printed = prints(&format!(
        "{W}let d = w.add(hi = case {{ wage > 30 => \"high\", is_missing(wage) => \"not known\", _ => \"low\" }})\n\
         d.where(hi == \"not known\").n_rows()\n"
    ));
    assert_eq!(printed, "211\n");
}

#[test]
fn a_catch_all_that_leaves_them_missing_says_nothing() {
    // `_ => NA`, and `_ => wage`, which is NA where the wage is.
    let printed = prints(&format!(
        "{W}let d = w.add(hi = case {{ wage > 30 => \"high\", _ => NA }}, top = case {{ wage > 100 => 100, _ => wage }})\n\
         d.where(is_missing(hi)).n_rows()\n\
         d.where(is_missing(top)).n_rows()\n"
    ));
    assert_eq!(printed, "12376\n211\n");
}

#[test]
fn without_a_catch_all_the_rows_are_na_as_before() {
    let said = messages(&format!(
        "{W}let d = w.add(hi = case {{ wage > 30 => \"high\", wage <= 30 => \"low\" }})\n"
    ));
    assert!(
        said.starts_with(
            "warning[W0208]: 211 rows matched no arm of the `case` and are NA (line 2)"
        ),
        "{said}"
    );
    assert!(!said.contains("W0214"), "{said}");
}

#[test]
fn only_the_rows_that_reach_the_catch_all_are_counted() {
    // A row with no wage and more than ten years of experience is taken by the second arm.
    let script = format!(
        "{W}let d = w.add(g = case {{ wage > 30 => \"a\", exper > 10 => \"b\", _ => \"c\" }})\n\
         w.where((is_missing(wage) || wage <= 30) && (is_missing(exper) || exper <= 10) && (is_missing(wage) || is_missing(exper))).n_rows()\n\
         w.where(is_missing(wage)).n_rows()\n"
    );
    let outcome = run(&script);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let mut lines = outcome.output.stdout.lines();
    let reached: usize = lines.next().unwrap().parse().unwrap();
    let missing: usize = lines.next().unwrap().parse().unwrap();
    assert!(reached > 0 && reached < missing, "{reached} of {missing}");
    assert!(
        outcome.output.stderr.contains(&format!(
            "warning[W0214]: {reached} rows took the value of the `_` arm"
        )),
        "{reached}: {}",
        outcome.output.stderr
    );
}

#[test]
fn the_groups_of_by_are_counted_one_by_one_and_add_up() {
    let said = messages(&format!(
        "{W}let d = w.add(hi = case {{ wage > 30 => \"high\", _ => \"low\" }}, by: female)\n"
    ));
    let counts: Vec<usize> = said
        .lines()
        .filter_map(|line| line.strip_prefix("warning[W0214]: "))
        .map(|rest| rest.split(' ').next().unwrap().parse().unwrap())
        .collect();
    assert_eq!(counts.len(), 2, "{said}");
    assert_eq!(counts.iter().sum::<usize>(), 211, "{said}");
}

#[test]
fn an_allow_comment_with_its_reason_silences_it() {
    let printed = prints(&format!(
        "{W}// zeff: allow(W0214) workers with no wage are counted with the low paid\n\
         let d = w.add(hi = case {{ wage > 30 => \"high\", _ => \"low\" }})\n\
         d.where(hi == \"low\").n_rows()\n"
    ));
    assert_eq!(printed, "12376\n");
}

#[test]
fn a_case_with_no_missing_condition_says_nothing() {
    let printed = prints(&format!(
        "{W}let d = w.add(s = case {{ female == 1 => \"f\", _ => \"m\" }}, late = case {{ year > 2017 => 1, _ => 0 }})\n\
         d.where(s == \"m\").n_rows() + d.where(s == \"f\").n_rows()\n"
    ));
    assert_eq!(printed, "18412\n");
    assert_eq!(
        prints("let k = 2\nlet y = case { k > 3 => \"big\", _ => \"small\" }\ny\n"),
        "small\n"
    );
}

#[test]
fn every_message() {
    let mut all = String::new();
    for (name, script) in [
        (
            "one variable",
            format!("{W}let d = w.add(hi = case {{ wage > 30 => \"high\", _ => \"low\" }})\n"),
        ),
        (
            "two variables in one condition, and a third in the next",
            format!(
                "{W}let d = w.add(g = case {{ wage > 30 && hours > 40 => \"a\", exper > 10 => \"b\", _ => \"c\" }})\n"
            ),
        ),
        (
            "a condition that is NA where its variable is not: the condition is quoted",
            format!(
                "{W}let lim = 30\nlet d = w.add(hi = case {{ lag(wage) > lim => \"high\", _ => \"low\" }})\n"
            ),
        ),
        (
            "over one value",
            "let k = to(NA, Int)\nlet y = case { k > 3 => \"big\", _ => \"small\" }\ny\n"
                .to_string(),
        ),
        (
            "over one value, two conditions",
            "let k = to(NA, Int)\nlet y = case { k > 3 => \"big\", k < 0 => \"below\", _ => \"small\" }\ny\n"
                .to_string(),
        ),
        (
            "in a function of the project",
            format!(
                "/// Pay in two bands.\nfn banded(data: Frame, v: Var) -> Frame {{\n    data.add(band = case {{ v > 30 => \"high\", _ => \"low\" }})\n}}\n{W}let d = w.banded(wage)\nd.where(band == \"low\").n_rows()\n"
            ),
        ),
        (
            "in `where`",
            format!(
                "{W}w.where(case {{ wage > 30 => true, _ => female == 1 }}).n_rows()\n"
            ),
        ),
        (
            "as the check shows it",
            format!("{W}let d = w.add(hi = case {{ wage > 30 => \"high\", _ => \"low\" }})\nd.undefined_method()\n"),
        ),
    ] {
        all.push_str(&format!("== {name}\n{script}{}\n", said(&script)));
    }
    insta::assert_snapshot!("case_missing_every_message", all);
}
