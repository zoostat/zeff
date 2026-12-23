//! `interact` (Language Reference, section 7.2; release 0.4.0, steps 8 and 9): admitted inside a
//! formula with its page's forms, refused outside one, and every message of the checker.

use zeff_testkit::run;

#[test]
fn interact_is_a_term_and_nothing_else() {
    let scripts = [
        "let f = y ~ interact([a, b, c], order: 2) + d\nf\nf + interact([category(e), g], order: 2)\nlet a = 1\nlet b = 2\ninteract([a, b], order: 2)\n",
        "let f = y ~ interact(a, order: 2)\n",
        "let f = y ~ interact([a, b], order: \"two\")\n",
        "let f = y ~ interact([a, b], order: 1)\nf\n",
    ];
    let mut all = String::new();
    for script in scripts {
        let outcome = run(script);
        all.push_str(&format!(
            "> {script}{}{}[exit {}]\n\n",
            outcome.output.stdout, outcome.output.stderr, outcome.exit_code
        ));
    }
    insta::assert_snapshot!("interact", all);
}

/// The names and the estimates a script prints with `print(fit.coef())`.
fn coefficients(script: &str) -> (Vec<String>, Vec<String>) {
    let outcome = run(script);
    assert_eq!(outcome.exit_code, 0, "{script}\n{}", outcome.output.stderr);
    outcome
        .output
        .stdout
        .lines()
        .map(|line| {
            let (name, estimate) = line.split_once(" => ").expect(line);
            (name.to_owned(), estimate.to_owned())
        })
        .unzip()
}

/// A number written inside an item of `interact` keeps every digit in the names of the terms
/// the item makes (release 0.11.0, step 55a2): the name was made through the printer, whose
/// seven digits gave `z * 0.1234568` for 0.123456789. The estimates are those of the same
/// model with its terms written out.
#[test]
fn a_number_inside_an_item_keeps_every_digit_in_the_names_of_its_terms() {
    const D: &str = "let d = frame(y = [1.0, 2.1, 2.9, 4.2, 5.1, 5.8, 7.2, 8.1], x = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0], z = [0.5, 0.1, 0.9, 0.3, 0.7, 0.2, 0.8, 0.4])\n";
    let (names, estimates) = coefficients(&format!(
        "{D}print(d.reg(y ~ interact([x, (z * 0.123456789)], order: 2)).coef())\n"
    ));
    assert_eq!(
        names,
        ["(intercept)", "x", "z * 0.123456789", "x:z * 0.123456789"]
    );
    let (written, same) = coefficients(&format!(
        "{D}print(d.reg(y ~ x + (z * 0.123456789) + x:(z * 0.123456789)).coef())\n"
    ));
    assert_eq!(
        written,
        [
            "(intercept)",
            "x",
            "(z * 0.123456789)",
            "x:(z * 0.123456789)"
        ]
    );
    assert_eq!(estimates, same);
    // A whole number and a short decimal are named as they always were.
    let (names, _) = coefficients(&format!(
        "{D}print(d.reg(y ~ interact([x, (z * 2.0)], order: 2)).coef())\n"
    ));
    assert_eq!(names, ["(intercept)", "x", "z * 2", "x:z * 2"]);
    let (names, _) = coefficients(&format!(
        "{D}print(d.reg(y ~ interact([x, (z * 0.25)], order: 2)).coef())\n"
    ));
    assert_eq!(names, ["(intercept)", "x", "z * 0.25", "x:z * 0.25"]);
}
