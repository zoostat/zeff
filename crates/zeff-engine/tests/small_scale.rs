//! Data at the ends of the number scale (release 0.10.0, step 48a; open decisions #324 and
//! #362): the columns of `tests/datasets/magnitudes.csv`, whose `tiny` holds values near
//! 1e-301, and its `wide` carried up by powers of two. The squares of such values, and their
//! cubes and fourth powers sooner, leave the range of the arithmetic, and until this step the
//! engine then gave `NA` for a correlation that exists, "all equal" for values that are not,
//! a standard error of nought for a fit.
//!
//! A statistic that owes nothing to the unit of its data is computed on the data scaled and is
//! right: Pearson's correlation, the skewness, the kurtosis, each held here to the exact
//! values of `tests/reference/small_scale.json` (Python's rational arithmetic; R is not used,
//! since its reader loses eight digits of a value this small). A result in the unit of the
//! data, whose variance no number holds, is refused with the message of a variable too large
//! (Z0803), which says how to change the unit.

use serde_json::Value as Json;
use zeff_stats::{Method, correlate};
use zeff_testkit::{root, run_with};

const REFERENCE: &str = "small_scale.json";
const DATASET: &str = "magnitudes";
const FRAME: &str = "let m = import(\"data/magnitudes.csv\").add(wide_up = wide * 2^300, wide_far = wide * 2^360, half = offset > 1000000000.5, x = wide / 1e7, z = wide / 1e7 + (offset - 1000000000))\n";

fn reference() -> Json {
    let text = std::fs::read_to_string(root().join("tests/reference/small_scale.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn number(json: &Json) -> f64 {
    json.as_str().unwrap().parse().unwrap()
}

/// The columns of the file, read as the engine's reader reads a number.
fn columns() -> std::collections::BTreeMap<String, Vec<f64>> {
    let text = std::fs::read_to_string(root().join("tests/datasets/magnitudes.csv")).unwrap();
    let mut lines = text.lines();
    let names: Vec<&str> = lines.next().unwrap().split(',').collect();
    let mut columns: std::collections::BTreeMap<String, Vec<f64>> =
        std::collections::BTreeMap::new();
    for line in lines {
        for (name, cell) in names.iter().zip(line.split(',')) {
            columns
                .entry((*name).to_string())
                .or_default()
                .push(cell.parse().unwrap());
        }
    }
    let up: Vec<f64> = columns["wide"].iter().map(|x| x * 2f64.powi(300)).collect();
    columns.insert("wide_up".to_string(), up);
    columns
}

/// What a script prints and says on the file.
fn said(script: &str) -> (i32, String, String) {
    let bytes = std::fs::read(root().join("tests/datasets/magnitudes.csv")).unwrap();
    let outcome = run_with(
        &[("data/magnitudes.csv", bytes.as_slice())],
        &format!("{FRAME}{script}"),
    );
    (
        outcome.exit_code,
        outcome.output.stdout,
        outcome.output.stderr,
    )
}

#[test]
fn a_correlation_of_values_near_1e_301_is_the_true_one() {
    let reference = reference();
    let columns = columns();
    let check = zeff_validation::check("correlation", REFERENCE, DATASET);
    for (pair, want) in reference["correlation"].as_object().unwrap() {
        let (a, b) = pair.split_once(" and ").unwrap();
        let (estimate, p) = correlate(&columns[a], &columns[b], Method::Pearson, true);
        let estimate = estimate.unwrap_or_else(|| panic!("{pair}: no correlation"));
        check.close(&format!("r of {pair}"), estimate, number(want), 1e-12, 0.0);
        assert!(p.is_some_and(|p| (0.0..=1.0).contains(&p)), "{pair}: {p:?}");
    }
    // The covariances, each a number the arithmetic holds.
    let check = zeff_validation::check("covariance", REFERENCE, DATASET);
    for (pair, want) in reference["covariance"].as_object().unwrap() {
        let (a, b) = pair.split_once(" and ").unwrap();
        let got = zeff_numeric::association::covariance(&columns[a], &columns[b]).unwrap();
        check.close(
            &format!("covariance of {pair}"),
            got,
            number(want),
            1e-12,
            0.0,
        );
    }
    // The table of a script: the review's case (#324), 0.036 and 0.078 where it printed NA.
    let (code, out, err) = said(
        "m.correlation([offset, wide, tiny])\nm.correlation([offset, wide, tiny], p_values: true)\n",
    );
    assert_eq!(code, 0, "{err}");
    assert!(!out.contains("NA"), "{out}");
    assert!(out.contains("  tiny      0.036   0.078   1.000"), "{out}");
    zeff_validation::check("correlation", zeff_validation::STORED, DATASET).edge(
        "a variable whose values are near 1e-301 (open decision #324)",
        "its correlations, 0.036 and 0.078, where releases to 0.9.0 gave NA with no note",
    );
    // A variable that is truly constant at that size has no correlation, and the note says so.
    let (code, out, err) = said("m.add(flat = 5e-301).correlation([offset, flat])\n");
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("NA"), "{out}");
    assert!(err.contains("flat"), "{err}");
}

#[test]
fn skewness_and_kurtosis_are_the_same_whatever_the_unit() {
    let reference = reference();
    for (column, wanted) in reference["shape"].as_object().unwrap() {
        let (code, out, err) = said(&format!(
            "print(to(m.skewness({column}), Str))\nprint(to(m.skewness({column}, adjusted: false), Str))\nprint(to(m.kurtosis({column}), Str))\nprint(to(m.kurtosis({column}, adjusted: false), Str))\n"
        ));
        assert_eq!(code, 0, "{column}: {err}");
        assert!(!err.contains("warning["), "{column}: {err}");
        let got: Vec<f64> = out
            .lines()
            .map(|line| line.parse().unwrap_or_else(|_| panic!("{column}: {out}")))
            .collect();
        for (i, (function, key)) in [
            ("skewness", "skewness"),
            ("skewness", "skewness_unadjusted"),
            ("kurtosis", "kurtosis"),
            ("kurtosis", "kurtosis_unadjusted"),
        ]
        .iter()
        .enumerate()
        {
            zeff_validation::check(function, REFERENCE, DATASET).close(
                &format!("{key} of {column}"),
                got[i],
                number(&wanted[*key]),
                1e-10,
                0.0,
            );
        }
    }
    for function in ["skewness", "kurtosis"] {
        zeff_validation::check(function, zeff_validation::STORED, DATASET).edge(
            "values near 1e-301, and values whose cubes or fourth powers pass the largest number",
            "the true figure, where releases to 0.9.0 gave NA with a warning of 0 / 0 or of Inf - Inf",
        );
    }
}

#[test]
fn a_result_in_the_unit_of_values_too_small_to_square_is_refused() {
    for (function, call) in [
        ("t_test", "m.t_test(tiny, mu: 0)"),
        ("t_test", "m.t_test(tiny, group: half)"),
        ("t_test", "m.t_test(tiny, wide, paired: true)"),
        ("anova", "m.anova(tiny, group: half)"),
        ("anova", "m.anova(tiny, group: half, equal_var: true)"),
        ("variance_test", "m.variance_test(tiny, group: half)"),
        ("reg", "m.reg(tiny ~ x)"),
        ("reg", "m.reg(tiny ~ x, se: robust)"),
        ("ivreg", "m.ivreg(tiny ~ x, instruments: x ~ z)"),
        ("reliability", "m.reliability([tiny, x])"),
    ] {
        let (code, out, err) = said(&format!("{call}\n"));
        assert_ne!(code, 0, "{call}: {out}");
        assert!(
            err.starts_with("note:") || err.starts_with("error[Z0803]"),
            "{call}: {err}"
        );
        // A test refuses by the size of the values; a fit by its residuals, whose squares
        // are what it cannot form.
        assert!(
            err.contains(if matches!(function, "reg" | "ivreg") {
                "error[Z0803]: `tiny` has values too small to compute with (its residuals, below 1e-154 in size, cannot be squared)"
            } else {
                "error[Z0803]: `tiny` has values too small to compute with (below 1e-150 in size)"
            }),
            "{call}: {err}"
        );
        assert!(err.contains("multiply"), "{call}: {err}");
        assert!(
            !err.contains("all equal") && !err.contains("no variation"),
            "{call}: {err}"
        );
        zeff_validation::check(function, zeff_validation::STORED, DATASET).edge(
            &format!("values near 1e-301, too small to square: `{call}`"),
            "refused, Z0803: the variable is to be multiplied by a power of ten first",
        );
    }
    // The same data in a unit that can be squared give their answers, and no p-value differs.
    let (code, out, err) =
        said("let u = m.add(t = tiny * 1e300)\nu.t_test(t, mu: 0)\nu.reg(t ~ x)\n");
    assert_eq!(code, 0, "{err}");
    // The t of the mean, and the t of the fit's intercept and slope: 39.65 and 1.74 in R's
    // `lm` on the values multiplied by 2^1000, where R on the values themselves prints a
    // standard error of 0 and a t of infinity.
    assert!(out.contains("t = 39.55"), "{out}");
    assert!(out.contains("39.65") && out.contains("1.74"), "{out}");
    // A variable of noughts, and one of a few noughts beside ordinary values, are not too small.
    let (code, _, err) = said(
        "m.add(z = 0.0).reg(z ~ x)\nm.add(z = case { x > 0 => 0.0, _ => 1.0 }).t_test(z, mu: 0)\n",
    );
    assert_eq!(code, 0, "{err}");
}
