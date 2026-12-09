//! Calls that were refused only when the script ran, and are refused when it is checked
//! (release 0.10.0, step 48a; open decision #338, item 2): `curve()` without `type:`, which
//! has no default, and `size:` or `notes:` given to the export of something that is no plot.
//! Each script prints a line first; checked, the script does not start, so nothing is printed.

use zeff_testkit::run;

const START: &str = "let w = dataset(wages)\nprint(\"the script has started\")\n";

fn said(script: &str) -> (i32, String, String) {
    let outcome = run(&format!("{START}{script}"));
    (
        outcome.exit_code,
        outcome.output.stdout,
        outcome.output.stderr,
    )
}

#[test]
fn a_curve_without_its_type_and_a_plots_option_on_a_table_stop_the_check() {
    let mut all = String::new();
    for (name, script) in [
        (
            "curve_without_type",
            "let m = w.glm(union ~ educ, family: binomial)\nm.curve()\n",
        ),
        (
            "curve_with_new_data_and_no_type",
            "let m = w.glm(union ~ educ, family: binomial)\nm.curve(newdata: w)\n",
        ),
        (
            "notes_on_a_table",
            "w.summary([wage]).export(\"output/s.tex\", notes: true)\n",
        ),
        (
            "size_on_a_table",
            "w.summary([wage]).export(\"output/s.tex\", size: one_column)\n",
        ),
        (
            "notes_on_a_fit",
            "w.reg(wage ~ educ).export(\"output/r.tex\", notes: true)\n",
        ),
        (
            "notes_on_a_test",
            "w.t_test(wage, mu: 20).export(\"output/t.tex\", notes: true)\n",
        ),
        (
            "notes_on_named_values",
            "export({mean_wage: 1.5}, \"output/v.typ\", notes: true)\n",
        ),
    ] {
        let (code, out, err) = said(script);
        assert_ne!(code, 0, "{name}");
        assert_eq!(out, "", "{name}: the script started before it was refused");
        all.push_str(&format!("==== {name}\n{script}----\n{err}\n"));
    }
    insta::assert_snapshot!("refused_at_the_check", all);
}

#[test]
fn what_is_right_still_runs() {
    // A curve of each type, a plot with its options, a table and a fit without them, and
    // options handed over in a record, which only the run can read.
    let (code, out, err) = said(
        "let m = w.glm(union ~ educ, family: binomial)\nm.curve(type: roc)\nm.curve(type: pr)\nlet how = {type: roc}\nm.curve(..how)\nw.scatter(educ, wage).export(\"output/p.svg\", size: one_column, notes: true)\nw.summary([wage]).export(\"output/s.tex\")\nw.reg(wage ~ educ).export(\"output/r.tex\")\n",
    );
    assert_eq!(code, 0, "{err}");
    assert!(out.starts_with("the script has started\n"), "{out}");
    assert!(!err.contains("error["), "{err}");
}
