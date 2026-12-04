//! A bare `NA` where a function names a variable (release 0.10.0, step 46f; Language
//! Reference, section 5.6): as an argument `NA` stands for "not given", so for an option it is
//! the option left out, and for an argument the function cannot do without it is the argument
//! left out, refused at the check (Z0406) before anything runs. Until this step the `NA`
//! reached the function, and several ended in an internal error.

use zeff_testkit::run;

const FRAME: &str = "let w = frame(wage = [1.0, 2.0, 4.0, 8.0], educ = [10, 12, 16, 12], firm = [1, 1, 2, 2], year = [1, 2, 1, 2])\n";

fn said(script: &str) -> (i32, String, String) {
    let outcome = run(&format!("{FRAME}{script}"));
    (
        outcome.exit_code,
        outcome.output.stdout,
        outcome.output.stderr,
    )
}

#[test]
fn a_required_name_given_as_na_is_the_argument_left_out() {
    for (call, needs) in [
        ("w.mean(NA)", "`mean` needs `var`"),
        ("w.mean(var: NA)", "`mean` needs `var`"),
        ("w.median(NA)", "`median` needs `var`"),
        ("w.sd(NA)", "`sd` needs `var`"),
        ("w.quantile(NA, 0.5)", "`quantile` needs `var`"),
        ("w.tabulate(NA)", "`tabulate` needs `vars`"),
        ("w.t_test(NA)", "`t_test` needs `var`"),
        ("w.label(NA, [1 => \"low\"])", "`label` needs `var`"),
        ("w.select(NA)", "`select` needs `vars`"),
        ("w.sort(NA)", "`sort` needs `vars`"),
        ("w.drop(NA)", "`drop` needs `vars`"),
        ("w.reg(NA)", "`reg` needs `formula`"),
        ("w.glm(NA, family: binomial)", "`glm` needs `formula`"),
        ("dataset(NA)", "`dataset` needs `name`"),
    ] {
        let (code, out, err) = said(&format!("{call}\n"));
        assert_ne!(code, 0, "{call}");
        assert_eq!(out, "", "{call}: nothing runs");
        assert!(err.starts_with("error[Z0406]"), "{call}: {err}");
        assert!(err.contains(needs), "{call}: {err}");
        assert!(err.contains("`NA` names nothing"), "{call}: {err}");
        assert!(err.contains("usage:"), "{call}: {err}");
        assert!(!err.contains("Z9001"), "{call}: {err}");
    }
}

#[test]
fn an_option_given_as_na_is_the_option_left_out() {
    for (with, without) in [
        ("w.mean(wage, by: NA)", "w.mean(wage)"),
        ("w.t_test(wage, group: NA)", "w.t_test(wage)"),
        ("w.reg(wage ~ educ, cluster: NA)", "w.reg(wage ~ educ)"),
        ("w.summary(NA)", "w.summary()"),
        (
            "w.aggregate(m = mean(wage), by: NA)",
            "w.aggregate(m = mean(wage))",
        ),
    ] {
        // What is printed and what is said, a warning of the fit included, are the same.
        let given = said(&format!("{with}\n"));
        assert_eq!(given.0, 0, "{with}: {}", given.2);
        assert_eq!(given, said(&format!("{without}\n")), "{with}");
    }
}

#[test]
fn a_function_of_the_rows_given_na_says_what_it_wants() {
    let panel = "let p = w.panel(unit: firm, time: year)\n";
    for name in ["lag", "lead", "diff"] {
        let (code, _, err) = said(&format!("{panel}p.add(x = {name}(NA))\n"));
        assert_ne!(code, 0, "{name}");
        assert!(err.starts_with("error[Z0401]"), "{name}: {err}");
        assert!(
            err.contains(&format!(
                "`{name}` takes a variable of the frame, but this is one value"
            )),
            "{name}: {err}"
        );
        assert!(!err.contains("Z9001"), "{name}: {err}");
    }
}
