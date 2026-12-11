//! Values too small to square (release 0.10.0, step 48a; open decision #362; Language
//! Reference, section 11, Z0803), the mirror of `oversized.rs`. A test that squares its values
//! cannot compute with a variable whose largest value is below 1e-150 in size: every square
//! is less than the arithmetic holds, a variance comes out as nought, and values that differ
//! were taken for values that are all equal. The tests of means and of variances and both
//! forms of `anova` refuse such a variable and say how to change its unit; at 1e-150 itself
//! they give what the same data give at their ordinary size; and a variable of noughts is
//! not too small. The same refusals on the shipped file of magnitudes are tested through the
//! engine (`crates/zeff-engine/tests/small_scale.rs`); these are the package's own, which the
//! weekly mutation run reads (step 49a2).

use zeff_testkit::run;

fn go(script: &str) -> (i32, String, String) {
    let outcome = run(script);
    (
        outcome.exit_code,
        outcome.output.stdout,
        outcome.output.stderr,
    )
}

const DATA: &str = "let small = frame(y = [0.2, 0.4, 0.6, 1.0, 0.1, 0.3, 0.9, 0.5, 0.7], z = [1.0, 2, 3, 4, 5, 6, 7, 8, 10], g = [1, 1, 1, 2, 2, 2, 3, 3, 3], h = [1, 1, 1, 1, 2, 2, 2, 2, 2])\nlet at_limit = small.add(y = y * 1e-150)\nlet below = small.add(y = y * 1e-151)\nlet nought = small.add(y = 0.0)\n";

#[test]
fn a_variable_below_1e_150_is_refused_by_the_tests_that_square_it() {
    for (statement, what, unit) in [
        ("below.t_test(y, mu: 0)", "variable", "the result"),
        ("below.t_test(y, group: h)", "variable", "the result"),
        (
            "below.t_test(y, group: h, equal_var: true)",
            "variable",
            "the result",
        ),
        ("below.t_test(y, z, paired: true)", "variable", "the result"),
        ("below.t_test(z, y, paired: true)", "variable", "the result"),
        ("below.variance_test(y, group: h)", "variable", "the result"),
        ("below.anova(y, group: g)", "variable", "the result"),
        (
            "below.anova(y, group: g, equal_var: true)",
            "variable",
            "the result",
        ),
        (
            "below.anova(y ~ category(g) + z)",
            "outcome",
            "the sums of squares",
        ),
        (
            "below.anova(y ~ category(g) * category(h), type: 3)",
            "outcome",
            "the sums of squares",
        ),
    ] {
        let (exit, stdout, stderr) = go(&format!("{DATA}{statement}\n"));
        assert_eq!(exit, 1, "{statement}: {stdout}");
        assert_eq!(stdout, "", "{statement}: nothing is printed");
        assert!(
            stderr.contains(
                "error[Z0803]: `y` has values too small to compute with (below 1e-150 in size)"
            ),
            "{statement}: {stderr}"
        );
        assert!(
            stderr.contains(&format!(
                "multiply the {what} by a power of ten first, `add(y_u = y * 1e150)`, and read {unit} in those units"
            )),
            "{statement}: {stderr}"
        );
        assert!(
            !stderr.contains("all equal") && !stderr.contains("the same value"),
            "{statement}: {stderr}"
        );
    }
}

#[test]
fn at_1e_150_the_tests_give_what_the_data_give_at_their_ordinary_size() {
    // The largest value is 1e-150 to the bit, which is not below it.
    let script = [
        "at_limit.where(y == 1e-150).n_rows() == 1",
        "at_limit.where(y > 1e-150).n_rows() == 0",
        "abs(at_limit.t_test(y, mu: 3e-151).statistic() - small.t_test(y, mu: 0.3).statistic()) < 1e-9",
        "abs(at_limit.t_test(y, group: h).statistic() - small.t_test(y, group: h).statistic()) < 1e-9",
        // Against `z`, of ordinary size, the differences are of ordinary size too.
        "abs(at_limit.t_test(y, z, paired: true).statistic() - small.add(y = 0.0).t_test(y, z, paired: true).statistic()) < 1e-9",
        "abs(at_limit.variance_test(y, group: h).statistic() - small.variance_test(y, group: h).statistic()) < 1e-9",
        "abs(at_limit.anova(y, group: g).statistic() - small.anova(y, group: g).statistic()) < 1e-9",
        "abs(at_limit.anova(y, group: g, equal_var: true).statistic() - small.anova(y, group: g, equal_var: true).statistic()) < 1e-9",
    ]
    .join("\n");
    let (exit, stdout, stderr) = go(&format!("{DATA}{script}\n"));
    assert_eq!(exit, 0, "{stderr}");
    assert_eq!(stdout, "true\n".repeat(8), "{stderr}");
    // The factorial form: its F and p of each row are those of the data at their ordinary
    // size. R 4.6.0, `drop1(lm(y ~ factor(g) + z), test = "F")`: F 0.4139 and 0.2496, p 0.6818
    // and 0.6386; the F of the model in `summary` is 0.5127, p 0.6911.
    let rows = |frame: &str| -> Vec<String> {
        let (exit, stdout, stderr) = go(&format!("{DATA}{frame}.anova(y ~ category(g) + z)\n"));
        assert_eq!(exit, 0, "{stderr}");
        stdout
            .lines()
            .filter(|line| {
                let line = line.trim_start();
                line.starts_with("g ") || line.starts_with("z ") || line.starts_with("model ")
            })
            .map(|line| {
                // df, then SS and MS in the unit of the data, then F, p and the effect size.
                let cells: Vec<&str> = line.split_whitespace().collect();
                format!("{} {} {}", cells[0], cells[1], cells[4..].join(" "))
            })
            .collect()
    };
    let (at_limit, ordinary) = (rows("at_limit"), rows("small"));
    assert_eq!(
        ordinary,
        [
            "model 3 0.51 0.691 0.235",
            "g 2 0.41 0.682 0.142",
            "z 1 0.25 0.639 0.048"
        ]
    );
    assert_eq!(at_limit, ordinary);
}

#[test]
fn a_variable_of_noughts_is_not_too_small() {
    // Nothing varies, which is what each says; none calls the variable too small.
    for statement in [
        "nought.t_test(y, mu: 0)",
        "nought.t_test(y, group: h)",
        "nought.anova(y, group: g)",
        "nought.anova(y ~ category(g) + z)",
    ] {
        let (_, _, stderr) = go(&format!("{DATA}{statement}\n"));
        assert!(!stderr.contains("Z0803"), "{statement}: {stderr}");
        assert!(!stderr.contains("too small"), "{statement}: {stderr}");
    }
    let (exit, _, stderr) = go(&format!("{DATA}nought.anova(y ~ category(g) + z)\n"));
    assert_eq!(exit, 1);
    assert!(
        stderr.contains(
            "error[Z0401]: `y` has the same value in every row used, so there is no variation to divide among the terms"
        ),
        "{stderr}"
    );
}
