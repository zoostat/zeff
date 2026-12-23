//! The plots of results as a script writes them (Language Reference, section 7.6, "Result
//! plots"): the corners of `coef_plot` that the tests of the fitting packages do not turn,
//! found in the coverage report of 10 December 2026 (release 0.10.0, step 49a3). A term named
//! twice in `terms:` is drawn once; a label that is not text is refused; a list of fits whose
//! coefficients are no logarithms of a ratio is not exponentiated; and a list of fits of the
//! intercept alone has nothing to draw. The figures themselves, against R, are tested with
//! the packages that fit the models (`regress` and `glm`) and through the engine.

use zeff_testkit::run;

/// Ten rows: an outcome that rises with `x`, a second regressor, and a 0/1 outcome.
const DATA: &str = "let d = frame(
    y = [2.1, 3.9, 6.2, 7.8, 9.0, 11.5, 13.2, 15.1, 16.8, 19.4],
    x = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0],
    z = [3.0, 1.0, 4.0, 1.0, 5.0, 9.0, 2.0, 6.0, 5.0, 3.0],
    u = [0, 1, 0, 0, 1, 0, 1, 1, 0, 1]
)
let m = d.reg(y ~ x)
let m2 = d.reg(y ~ x + z)
";

/// Exit code, standard output and messages of the data and the fits with `more` after them.
fn go(more: &str) -> (i32, String, String) {
    let outcome = run(&format!("{DATA}{more}\n"));
    (
        outcome.exit_code,
        outcome.output.stdout,
        outcome.output.stderr,
    )
}

/// What a script that runs prints.
fn printed(more: &str) -> String {
    let (code, stdout, stderr) = go(more);
    assert_eq!(code, 0, "{more}\n{stderr}");
    stdout
}

/// The first error of a script that is refused: its line, and the line of its label.
fn refused(more: &str) -> (String, String) {
    let (code, stdout, stderr) = go(more);
    assert_eq!(code, 1, "{more}\n{stdout}\n{stderr}");
    assert_eq!(stdout, "", "{more}");
    let from = stderr
        .find("error[")
        .unwrap_or_else(|| panic!("no error: {stderr}"));
    let mut lines = stderr[from..].lines();
    let first = lines.next().unwrap_or_default().to_string();
    let label = lines
        .find(|line| line.contains('^'))
        .unwrap_or_default()
        .trim_start_matches([' ', '|'])
        .trim_start_matches('^')
        .trim()
        .to_string();
    (first, label)
}

#[test]
fn a_term_named_twice_is_drawn_once() {
    // Of one fit: one interval and one point, as where the term is named once.
    let once = printed("m.coef_plot(terms: [\"x\"])");
    let twice = printed("m.coef_plot(terms: [\"x\", \"x\"])");
    assert_eq!(twice, once);
    assert!(
        twice.contains("      2   errorbars   m          1   low ci_lower, high ci_upper, interval ci 0.95, width 0\n"),
        "{twice}"
    );
    assert!(
        twice.contains("      3   points      m          1   size 4.5, alpha 1\n"),
        "{twice}"
    );
    // Of two fits: one row of the figure, with the estimate of each fit in it.
    let once = printed("coef_plot([m, m2], terms: [\"x\"])");
    let twice = printed("coef_plot([m, m2], terms: [\"x\", \"x\"])");
    assert_eq!(twice, once);
    assert!(
        twice.contains("  x                 linear   0.4 to 1.6                x\n"),
        "{twice}"
    );
    assert!(
        twice.contains("      3   points      m, m2       2   size 4.5, shape by fit, alpha 1\n"),
        "{twice}"
    );
    // A term named among others twice keeps the place it was first named at.
    assert_eq!(
        printed("m2.coef_plot(terms: [\"z\", \"x\", \"z\"])"),
        printed("m2.coef_plot(terms: [\"z\", \"x\"])")
    );
}

#[test]
fn a_label_that_is_not_text_is_refused() {
    assert_eq!(
        refused("m.coef_plot(labels: {x: 3})"),
        (
            "error[Z0401]: `labels:` takes text for each term, but `x` is an Int".to_string(),
            "not text".to_string()
        )
    );
    // The same of a list of fits, and a label that is text is taken.
    assert_eq!(
        refused("coef_plot([m, m2], labels: {z: true})").0,
        "error[Z0401]: `labels:` takes text for each term, but `z` is a Bool"
    );
    let named = printed("m.coef_plot(labels: {x: \"Dose (mg)\"})");
    assert!(
        named.contains("  x                 category   0.4 to 1.6                Dose (mg)\n"),
        "{named}"
    );
}

#[test]
fn fits_whose_coefficients_are_no_logarithms_of_a_ratio_are_not_exponentiated() {
    // Two regressions by least squares.
    assert_eq!(
        refused("coef_plot([m, m2], exponentiate: true)"),
        (
            "error[Z0401]: `exponentiate:` is for a `glm` fit with a logit link: the coefficients of `reg` are differences in the outcome, not logarithms of a ratio".to_string(),
            "not for a regression".to_string()
        )
    );
    // Two probit fits: their coefficients are on one scale, which is not that of a ratio.
    assert_eq!(
        refused(
            "let p = d.glm(u ~ x, family: binomial, link: probit)\nlet p2 = d.glm(u ~ x + z, family: binomial, link: probit)\ncoef_plot([p, p2], exponentiate: true)"
        ),
        (
            "error[Z0401]: `exponentiate:` needs a logit link: the coefficients of a probit link are not logarithms of a ratio".to_string(),
            "the link is probit".to_string()
        )
    );
    // Two logistic fits are drawn as ratios: a logarithmic axis, and the line of no effect
    // at one.
    let ratios = printed(
        "let g = d.glm(u ~ x, family: binomial)\nlet g2 = d.glm(u ~ x + z, family: binomial)\ncoef_plot([g, g2], exponentiate: true)",
    );
    assert!(ratios.contains("  y      odds ratio   log   "), "{ratios}");
    assert!(
        ratios.contains("      1   hline       g, g2       1   at 1, width 0.5, style dashed\n"),
        "{ratios}"
    );
}

#[test]
fn fits_of_the_intercept_alone_have_no_coefficient_to_draw() {
    assert_eq!(
        refused("let k = d.reg(y ~ 1)\nlet k2 = d.reg(y ~ 1, se: robust)\ncoef_plot([k, k2])"),
        (
            "error[Z0401]: `coef_plot` draws the coefficients beside the intercept, and these fits have none".to_string(),
            "fits of the intercept alone".to_string()
        )
    );
    // Named in `terms:`, the intercepts are drawn: a row for the term, a point for each fit.
    let drawn = printed(
        "let k = d.reg(y ~ 1)\nlet k2 = d.reg(y ~ 1, se: robust)\ncoef_plot([k, k2], terms: [\"(intercept)\"])",
    );
    assert!(
        drawn.contains("      3   points      k, k2       2   size 4.5, shape by fit, alpha 1\n"),
        "{drawn}"
    );
}

/// An empty list of terms is refused as what it is, for one fit and for several: until step
/// 49a3 of release 0.10.0 the message said that the fit had no coefficient beside the
/// intercept, which was untrue of a fit with `x`.
#[test]
fn an_empty_list_of_terms_is_refused_as_an_empty_list() {
    for call in ["m.coef_plot(terms: [])", "coef_plot([m, m2], terms: [])"] {
        let (first, label) = refused(call);
        assert_eq!(
            first, "error[Z0401]: `terms:` of `coef_plot` names no term",
            "{call}"
        );
        assert_eq!(label, "an empty list", "{call}");
    }
}
