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
/// seven digits gave `z * 0.1234568` for 0.123456789. From 0.12.0 the item is named as it is
/// written, brackets and all (step 5c; open decision #449), so the names are those of the same
/// model with its terms written out, as the estimates are.
#[test]
fn a_number_inside_an_item_keeps_every_digit_in_the_names_of_its_terms() {
    const D: &str = "let d = frame(y = [1.0, 2.1, 2.9, 4.2, 5.1, 5.8, 7.2, 8.1], x = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0], z = [0.5, 0.1, 0.9, 0.3, 0.7, 0.2, 0.8, 0.4])\n";
    let (names, estimates) = coefficients(&format!(
        "{D}print(d.reg(y ~ interact([x, (z * 0.123456789)], order: 2)).coef())\n"
    ));
    assert_eq!(
        names,
        [
            "(intercept)",
            "x",
            "(z * 0.123456789)",
            "x:(z * 0.123456789)"
        ]
    );
    let (written, same) = coefficients(&format!(
        "{D}print(d.reg(y ~ x + (z * 0.123456789) + x:(z * 0.123456789)).coef())\n"
    ));
    assert_eq!(written, names);
    assert_eq!(estimates, same);
    // A number keeps the form it was written in: `2.0` is no `2`.
    let (names, _) = coefficients(&format!(
        "{D}print(d.reg(y ~ interact([x, (z * 2.0)], order: 2)).coef())\n"
    ));
    assert_eq!(names, ["(intercept)", "x", "(z * 2.0)", "x:(z * 2.0)"]);
    let (names, _) = coefficients(&format!(
        "{D}print(d.reg(y ~ interact([x, (z * 0.25)], order: 2)).coef())\n"
    ));
    assert_eq!(names, ["(intercept)", "x", "(z * 0.25)", "x:(z * 0.25)"]);
}

const W: &str = "let d = frame(y = [1.0, 2.1, 2.9, 4.2, 5.1, 5.8, 7.2, 8.1, 9.3, 9.9, 11.2, 11.8], x = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.5, 11.0, 12.5], z = [0.5, 0.1, 0.9, 0.3, 0.7, 0.2, 0.8, 0.4, 0.6, 0.15, 0.35, 0.95], w = [1.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0], g = [\"a\", \"b\", \"c\", \"a\", \"b\", \"c\", \"a\", \"b\", \"c\", \"a\", \"b\", \"c\"])\n";

/// The names and the estimates of a model, its warnings left aside.
fn fitted(formula: &str) -> (Vec<String>, Vec<String>) {
    let outcome = run(&format!("{W}print(d.reg({formula}).coef())\n"));
    assert_eq!(outcome.exit_code, 0, "{formula}\n{}", outcome.output.stderr);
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

/// The case of open decision #449 (release 0.12.0, step 5c): `interact([w, ((x + z) * 2)],
/// order: 2)` named its terms `x + z * 2` and `w:x + z * 2`, which read as other arithmetic
/// than was done. An item is named as the script has it, so the terms are those of the model
/// written out, name for name and estimate for estimate.
#[test]
fn an_item_that_is_an_expression_is_named_as_it_is_written() {
    let (names, estimates) = fitted("y ~ interact([w, ((x + z) * 2)], order: 2)");
    assert_eq!(
        names,
        ["(intercept)", "w", "((x + z) * 2)", "w:((x + z) * 2)"]
    );
    assert_eq!(
        (names, estimates),
        fitted("y ~ w + ((x + z) * 2) + w:((x + z) * 2)")
    );
}

/// Every form an item takes is named as the same term written out: a function of a variable,
/// a power, a category with its options, arithmetic in brackets, at order 2 and at order 3.
#[test]
fn every_form_of_item_is_named_as_the_term_written_out() {
    for (with_interact, written_out) in [
        (
            "y ~ interact([w, log(x)], order: 2)",
            "y ~ w + log(x) + w:log(x)",
        ),
        ("y ~ interact([w, x^2], order: 2)", "y ~ w + x^2 + w:x^2"),
        (
            "y ~ interact([x, category(g, contrast: sum)], order: 2)",
            "y ~ x + category(g, contrast: sum) + x:category(g, contrast: sum)",
        ),
        (
            "y ~ interact([w, (x - z), log(x)], order: 2)",
            "y ~ w + (x - z) + log(x) + w:(x - z) + w:log(x) + (x - z):log(x)",
        ),
        (
            "y ~ interact([w, (x - z), (z * 2.5)], order: 3)",
            "y ~ w + (x - z) + (z * 2.5) + w:(x - z) + w:(z * 2.5) + (x - z):(z * 2.5) + w:(x - z):(z * 2.5)",
        ),
        // The spacing of the script is not kept: a term has one written form.
        (
            "y ~ interact([ w,(x-z) , log( x ) ],order:2)",
            "y ~ w + (x - z) + log(x) + w:(x - z) + w:log(x) + (x - z):log(x)",
        ),
    ] {
        assert_eq!(
            fitted(with_interact),
            fitted(written_out),
            "{with_interact}"
        );
    }
}

/// An item that holds a comma, a bracket or a quote inside text, or a list of its own, is
/// read whole.
#[test]
fn an_item_with_text_and_lists_inside_is_read_whole() {
    let (names, _) =
        fitted("y ~ interact([x, category(g, levels: [\"c\", \"a\", \"b\"])], order: 2)");
    assert_eq!(
        names,
        fitted("y ~ x + category(g, levels: [\"c\", \"a\", \"b\"]) + x:category(g, levels: [\"c\", \"a\", \"b\"])").0
    );
    use zeff_results::design::items_as_written;
    let items = |term: &str| items_as_written(term).expect(term);
    assert_eq!(
        items("interact([w, ((x + z) * 2)], order: 2)"),
        ["w", "((x + z) * 2)"]
    );
    assert_eq!(
        items("interact([base(g, \"a, ]b\"), `odd, [name]`, f(x, [1, 2]), (z)], order: 3)"),
        ["base(g, \"a, ]b\")", "`odd, [name]`", "f(x, [1, 2])", "(z)"]
    );
    assert_eq!(
        items("interact([base(g, \"a \\\" ] b\"), w,], order: 2)"),
        ["base(g, \"a \\\" ] b\")", "w"]
    );
    assert_eq!(items_as_written("interact(vs, order: 2)"), None);
    assert_eq!(items_as_written("interact([a, b"), None);
}

/// Inside a loop over variables the name carries the variable of the pass, as a term written
/// out in the loop does.
#[test]
fn an_item_over_a_loop_variable_is_named_by_the_variable_of_the_pass() {
    let outcome = run(&format!(
        "{W}for v in vars(x, z) {{\n    print(d.reg(y ~ interact([w, (v * 2)], order: 2)).coef().keys())\n    print(d.reg(y ~ w + (v * 2) + w:(v * 2)).coef().keys())\n}}\n"
    ));
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let lines: Vec<&str> = outcome.output.stdout.lines().collect();
    assert_eq!(lines.len(), 4, "{}", outcome.output.stdout);
    assert_eq!(lines[0], lines[1]);
    assert_eq!(lines[2], lines[3]);
    assert!(lines[0].contains("w:(x * 2)"), "{}", lines[0]);
    assert!(lines[2].contains("w:(z * 2)"), "{}", lines[2]);
}
