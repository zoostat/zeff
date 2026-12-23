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

/// The columns of step 52a of release 0.11.0: `offset` carried past the size whose square a
/// number holds, the weights of the reference, an outcome near 1e-140 beside a regressor and
/// an instrument near 1e100, and an outcome near 1e100 beside a regressor near 1e-100.
const FAR: &str = "let f = m.add(offset_far = offset * 2^600, w = 1 + to(offset > 1000000000.5, Int), y = (offset - 1000000000) * 1e-140, xl = z * 1e100, zl = (x + z) * 1e100, yb = (offset - 1000000000) * 1e100, xs = z * 1e-100, zs = (x + z) * 1e-100)\n";

/// The standard deviation of values whose variance no number holds, plain and weighted
/// (release 0.11.0, step 52a; open decision #362): held to the exact values of the reference.
/// The plain one has scaled its deviations before squaring them since 0.3.0. The weighted one
/// did not until this step: from 0.2.0 to 0.10.0 it was 0 for `tiny`, whose standard deviation
/// is 2.8e-301, and `NA` with a warning for values above 1e154.
#[test]
fn the_standard_deviation_is_right_whatever_the_size_and_the_weights() {
    let reference = reference();
    for (column, wanted) in reference["deviation"].as_object().unwrap() {
        let (code, out, err) = said(&format!(
            "{FAR}print(to(f.sd({column}), Str))\nprint(to(f.sd({column}, weights: w, weight_type: frequency), Str))\nprint(to(f.sd({column}, weights: w, weight_type: analytic), Str))\nprint(to(f.sd({column}, weights: w), Str))\n"
        ));
        assert_eq!(code, 0, "{column}: {err}");
        assert!(!err.contains("warning["), "{column}: {err}");
        let got: Vec<f64> = out
            .lines()
            .map(|line| line.parse().unwrap_or_else(|_| panic!("{column}: {out}")))
            .collect();
        assert_eq!(got.len(), 4, "{column}: {out}");
        // Sampling weights give the standard deviation of analytic ones.
        for (i, key) in ["plain", "frequency", "analytic", "analytic"]
            .iter()
            .enumerate()
        {
            zeff_validation::check("sd", REFERENCE, DATASET).close(
                &format!(
                    "{column}, {}",
                    [
                        "plain",
                        "frequency weights",
                        "analytic weights",
                        "sampling weights"
                    ][i]
                ),
                got[i],
                number(&wanted[*key]),
                1e-12,
                0.0,
            );
        }
    }
    zeff_validation::check("sd", zeff_validation::STORED, DATASET).edge(
        "weighted, of values near 1e-301 and of values near 1e189",
        "the true figure, where releases to 0.10.0 gave 0 and NA",
    );
}

/// Robust and clustered standard errors of variables far from one in size (release 0.11.0,
/// step 52a; open decision #362). The scores of a fit, a regressor times the residuals, are
/// squared for them. With the outcome and a regressor both near 1e-140 the squares fell below
/// the smallest number and were lost in part: from 0.4.0 to 0.10.0 `reg` printed a robust
/// standard error a fifth of the true one, with no message. With both near 1e140 the squares
/// were infinite and the fit ended in an internal error. The sandwich is now formed in scaled
/// units. The fit with the variables as they are is held to exact arithmetic, and every t at
/// the other units to that fit, since the t of an estimate owes nothing to a unit.
#[test]
fn robust_standard_errors_are_right_whatever_the_units() {
    const BASE: &str = "let b = m.add(u = offset - 1000000000, h = to(half, Int), k = floor((offset - 1000000000) * 10))\n";
    let calls = [
        ("reg", "hc1", "reg(ys ~ zs + hs, se: robust)"),
        ("reg", "hc2", "reg(ys ~ zs + hs, se: hc2)"),
        ("reg", "hc3", "reg(ys ~ zs + hs, se: hc3)"),
        ("reg", "cluster", "reg(ys ~ zs + hs, cluster: k)"),
        (
            "ivreg",
            "",
            "ivreg(ys ~ zs + hs, instruments: zs ~ xs, se: robust)",
        ),
        (
            "ivreg",
            "",
            "ivreg(ys ~ zs + hs, instruments: zs ~ xs, cluster: k)",
        ),
    ];
    // For each call, the standard errors of the two regressors and their t.
    let figures = |py: i32, pz: i32, ph: i32| -> Vec<[f64; 4]> {
        let mut script = format!(
            "{BASE}let s = b.add(ys = u * 1e{py}, zs = z * 1e{pz}, hs = h * 1e{ph}, xs = x * 1e{pz})\n"
        );
        for (i, (_, _, call)) in calls.iter().enumerate() {
            script.push_str(&format!(
                "let f{i} = s.{call}\nprint(to(f{i}.std_errors(zs), Str))\nprint(to(f{i}.std_errors(hs), Str))\nprint(to(f{i}.coef(zs) / f{i}.std_errors(zs), Str))\nprint(to(f{i}.coef(hs) / f{i}.std_errors(hs), Str))\n"
            ));
        }
        let (code, out, err) = said(&script);
        assert_eq!(code, 0, "{py}, {pz}, {ph}: {err}");
        assert!(!err.contains("error["), "{py}, {pz}, {ph}: {err}");
        let numbers: Vec<f64> = out
            .lines()
            .map(|line| line.parse().unwrap_or_else(|_| panic!("{out}")))
            .collect();
        assert_eq!(numbers.len(), 4 * calls.len(), "{out}");
        numbers
            .chunks(4)
            .map(|c| [c[0], c[1], c[2], c[3]])
            .collect()
    };
    let ordinary = figures(0, 0, 0);
    let reference = reference();
    assert_eq!(reference["clusters"].as_u64(), Some(10));
    for ((function, kind, call), got) in calls.iter().zip(&ordinary) {
        if kind.is_empty() {
            continue;
        }
        let wanted = &reference["robust"][*kind];
        for (at, name) in ["z", "h"].iter().enumerate() {
            zeff_validation::check(function, REFERENCE, DATASET).close(
                &format!("`{call}`, the standard error of {name}"),
                got[at],
                number(&wanted[*name]["std_error"]),
                1e-10,
                0.0,
            );
            zeff_validation::check(function, REFERENCE, DATASET).close(
                &format!("`{call}`, the t of {name}"),
                got[2 + at],
                number(&wanted[*name]["t"]),
                1e-10,
                0.0,
            );
        }
    }
    // The powers of ten the outcome, the first regressor with its instrument, and the second
    // regressor are multiplied by. In each the standard errors have squares a number holds.
    for (py, pz, ph) in [
        (-140, -140, 0),
        (140, 140, 0),
        (-140, -140, -140),
        (140, 140, 140),
        (-120, 20, -140),
        (120, -20, 140),
        (-145, -145, -145),
        (150, 150, 150),
        (-60, 90, 30),
        (-40, -40, 0),
        (45, 40, -30),
    ] {
        let far = figures(py, pz, ph);
        for (((function, _, call), got), wanted) in calls.iter().zip(&far).zip(&ordinary) {
            for at in 2..4 {
                assert!(
                    (got[at] - wanted[at]).abs() <= 1e-10 * wanted[at].abs(),
                    "{py}, {pz}, {ph}, `{call}`: {} against {}",
                    got[at],
                    wanted[at]
                );
            }
            // The standard errors themselves, by the powers of ten: one rounding each.
            for (at, by) in [(0, py - pz), (1, py - ph)] {
                let expected = wanted[at] * format!("1e{by}").parse::<f64>().unwrap();
                assert!(
                    (got[at] - expected).abs() <= 1e-10 * expected,
                    "{py}, {pz}, {ph}, `{call}`: {} against {expected}",
                    got[at]
                );
            }
            zeff_validation::check(function, zeff_validation::STORED, DATASET).edge(
                &format!(
                    "`{call}` with the outcome times 1e{py}, the first regressor times 1e{pz} and the second times 1e{ph}"
                ),
                "the t of each estimate is that of the variables as they are, within 1e-10",
            );
        }
    }
    // Scores too small to have kept their digits: an outcome near 1e-150 beside a regressor
    // near 1e-145, whose products are near 1e-295. The classical standard errors need no such
    // product and are given. The robust and clustered ones are refused.
    let corner = format!("{BASE}let s = b.add(ys = u * 1e-150, zs = z * 1e-145)\n");
    let (code, out, err) = said(&format!(
        "{corner}let c = s.reg(ys ~ zs)\nprint(to(c.coef(zs) / c.std_errors(zs), Str))\n"
    ));
    assert_eq!(code, 0, "{err}");
    let (code, plain, err) = said(&format!(
        "{BASE}let c = b.reg(u ~ z)\nprint(to(c.coef(z) / c.std_errors(z), Str))\n"
    ));
    assert_eq!(code, 0, "{err}");
    let (got, wanted): (f64, f64) = (out.trim().parse().unwrap(), plain.trim().parse().unwrap());
    assert!(
        (got - wanted).abs() <= 1e-10 * wanted.abs(),
        "{got} against {wanted}"
    );
    for (function, call, word) in [
        ("reg", "s.reg(ys ~ zs, se: robust)", "robust"),
        ("reg", "s.reg(ys ~ zs, se: hc2)", "robust"),
        ("reg", "s.reg(ys ~ zs, se: hc3)", "robust"),
        ("reg", "s.reg(ys ~ zs, cluster: k)", "clustered"),
    ] {
        let (code, out, err) = said(&format!("{corner}{call}\n"));
        assert_ne!(code, 0, "{call}: {out}");
        assert!(
            err.contains(&format!(
                "error[Z0803]: `zs` times the residuals is too small to compute with (below 1.6e-291 in size), so no {word} standard error can be formed"
            )),
            "{call}: {err}"
        );
        assert!(
            err.contains("Change the unit of one first, as in `add(y_u = y * 1e100)`"),
            "{call}: {err}"
        );
        zeff_validation::check(function, zeff_validation::STORED, DATASET).edge(
            &format!("an outcome near 1e-150 on a regressor near 1e-145: `{call}`"),
            "refused, Z0803: the regressor times the residuals has lost its digits, and a unit is to be changed first",
        );
    }
    // An exact fit in those units stands, as every exact fit does.
    let (code, out, err) = said(&format!(
        "{BASE}let e = b.add(zs = z * 1e-145).add(exact = 1e-150 + 2e-5 * zs)\nprint(e.reg(exact ~ zs, se: robust))\nprint(e.reg(exact ~ zs, cluster: k))\n"
    ));
    assert_eq!(code, 0, "{err}");
    assert_eq!(out.matches("  zs            0.000020").count(), 2, "{out}");
}

/// A variance that no number holds is `NA` with its warning at both ends of the scale, never
/// 0 (release 0.11.0, step 52a; open decision #362): the variance of `tiny` is near 1e-602.
/// Values that are all equal have a variance of nought, which is true and is printed.
#[test]
fn a_variance_no_number_holds_is_na_with_its_warning() {
    let small = "the squared deviations of tiny are too small for a number (below 2.2e-308), so its variance is NA";
    for call in [
        "f.variance(tiny)",
        "f.variance(tiny, weights: w, weight_type: frequency)",
        "f.variance(tiny, weights: w, weight_type: analytic)",
        "f.variance(tiny, weights: w)",
    ] {
        let (code, out, err) = said(&format!("{FAR}print(to({call}, Str))\n"));
        assert_eq!(code, 0, "{call}: {err}");
        assert_eq!(out.trim(), "NA", "{call}: {out}");
        assert!(
            err.contains(&format!("warning[W0205]: {small}")),
            "{call}: {err}"
        );
    }
    // By group, each group's variance, and the same inside `aggregate`.
    let (code, out, err) = said(&format!(
        "{FAR}print(f.variance(tiny, by: half))\nprint(f.aggregate(v = variance(tiny), s = sd(tiny), by: half))\n"
    ));
    assert_eq!(code, 0, "{err}");
    assert!(
        !out.contains("0.000") && out.matches("NA").count() == 4,
        "{out}"
    );
    assert!(err.contains(small), "{err}");
    // The other end of the scale, as it has been since 0.3.0.
    let (code, out, err) = said(&format!("{FAR}print(to(f.variance(offset_far), Str))\n"));
    assert_eq!(code, 0, "{err}");
    assert_eq!(out.trim(), "NA", "{out}");
    assert!(
        err.contains("the squared deviations of offset_far overflow, so its variance is NA"),
        "{err}"
    );
    // A variance a number holds is given, however small, and values that are all equal have
    // a variance of nought with no warning.
    let (code, out, err) = said(&format!(
        "{FAR}let g = f.add(t = tiny * 1e150, c = 1e-200)\nprint(to(g.variance(t), Str))\nprint(to(g.variance(c), Str))\nprint(to(g.sd(c), Str))\nprint(to(g.variance(c, weights: w, weight_type: frequency), Str))\n"
    ));
    assert_eq!(code, 0, "{err}");
    assert!(!err.contains("warning["), "{err}");
    let lines: Vec<&str> = out.lines().collect();
    let wanted = number(&reference()["deviation"]["tiny"]["plain"]) * 1e150;
    let got: f64 = lines[0].parse().unwrap();
    assert!(
        (got - wanted * wanted).abs() <= 1e-10 * wanted * wanted,
        "{got:e} against {:e}",
        wanted * wanted
    );
    assert_eq!(&lines[1..], ["0", "0", "0"], "{out}");
    zeff_validation::check("variance", zeff_validation::STORED, DATASET).edge(
        "values near 1e-301, whose variance is near 1e-602",
        "NA, with the warning W0205, where releases to 0.10.0 printed 0",
    );
}

/// A standard error whose square is lost though the residuals can be squared (release 0.11.0,
/// step 52a; open decision #362): an outcome near 1e-140 on a regressor near 1e100 has a slope
/// near 1e-242 with a standard error near 1e-243, whose square no number holds. From 0.4.0 to
/// 0.10.0 the fit printed a standard error of 0 and a t of infinity for it. It is refused under
/// every kind of standard error, as a fit whose residuals cannot be squared is. So is the other
/// end: an outcome near 1e100 on a regressor near 1e-100 has a slope near 1e198 whose standard
/// error has a square above the largest number, and was printed as infinite, with a t of 0 and
/// a p-value of 1.
#[test]
fn a_standard_error_whose_square_is_lost_is_refused() {
    let small = [
        ("reg", "f.reg(y ~ xl)"),
        ("reg", "f.reg(y ~ xl, se: robust)"),
        ("reg", "f.reg(y ~ xl, se: hc2)"),
        ("reg", "f.reg(y ~ xl, se: hc3)"),
        ("reg", "f.reg(y ~ xl, cluster: half)"),
        ("reg", "f.reg(y ~ xl, weights: w, weight_type: frequency)"),
        ("ivreg", "f.ivreg(y ~ xl, instruments: xl ~ zl)"),
        ("ivreg", "f.ivreg(y ~ xl, instruments: xl ~ zl, se: robust)"),
    ];
    let large = [
        ("reg", "f.reg(yb ~ xs)"),
        ("reg", "f.reg(yb ~ xs, se: robust)"),
        ("reg", "f.reg(yb ~ xs, se: hc3)"),
        ("reg", "f.reg(yb ~ xs, cluster: half)"),
        ("ivreg", "f.ivreg(yb ~ xs, instruments: xs ~ zs)"),
        (
            "ivreg",
            "f.ivreg(yb ~ xs, instruments: xs ~ zs, se: robust)",
        ),
    ];
    for (calls, term, which, change, sizes) in [
        (
            &small[..],
            "xl",
            "too small to compute with (below 2.2e-308)",
            "`add(y_u = y * 1e100)`",
            "an outcome near 1e-140 on a regressor near 1e100",
        ),
        (
            &large[..],
            "xs",
            "too large to compute with (above 1.8e308)",
            "`add(y_m = y / 1e100)`",
            "an outcome near 1e100 on a regressor near 1e-100",
        ),
    ] {
        for (function, call) in calls {
            let (code, out, err) = said(&format!("{FAR}{call}\n"));
            assert_ne!(code, 0, "{call}: {out}");
            assert!(
                err.contains(&format!(
                    "error[Z0803]: the standard error of `{term}` has a square {which}"
                )),
                "{call}: {err}"
            );
            assert!(
                err.contains(&format!("Change the unit of one first, as in {change}")),
                "{call}: {err}"
            );
            assert!(!out.contains("Inf"), "{call}: {out}");
            zeff_validation::check(function, zeff_validation::STORED, DATASET).edge(
                &format!("{sizes}: `{call}`"),
                "refused, Z0803: the square of a standard error is lost, and a unit is to be changed first",
            );
        }
    }
    // The same fit in units that are nearer gives its answer, and its t is the t of the
    // variables at their ordinary size.
    let (code, out, err) = said(&format!(
        "{FAR}let n = f.add(yn = y * 1e40, xn = xl / 1e50, yo = y * 1e140, xo = xl / 1e100)\nlet a = n.reg(yn ~ xn)\nlet b = n.reg(yo ~ xo)\nprint(to(a.std_errors(xn), Str))\nprint(to(a.coef(xn) / a.std_errors(xn), Str))\nprint(to(b.coef(xo) / b.std_errors(xo), Str))\n"
    ));
    assert_eq!(code, 0, "{err}");
    let lines: Vec<f64> = out.lines().map(|line| line.parse().unwrap()).collect();
    assert!(lines[0] > 1e-154 && lines[0] < 1e-152, "{out}");
    assert!(
        (lines[1] - lines[2]).abs() <= 1e-9 * lines[2].abs(),
        "{out}"
    );
    // A fit that is exact stands, as one of an outcome too small to square does: its
    // variances say nothing whatever their size, and its note says so.
    let (code, out, err) = said(&format!(
        "{FAR}let e = f.add(exact = 1e-100 + 2e-200 * xl)\nprint(e.reg(exact ~ xl))\nprint(e.reg(exact ~ xl, se: hc3))\n"
    ));
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("2.0e-200"), "{out}");
    assert_eq!(
        err.matches("the fit is essentially perfect").count(),
        2,
        "{err}"
    );
    // The level of a category that holds one observation has a residual of nought and, under
    // robust errors, a variance of nought that is true: it is no lost square, and the fit
    // stands as it did.
    let (code, out, err) = said(
        "let d = frame(y = [1e8, -2.0, 1e8, 3.0], d = [0, 1, 1, 1])\nprint(d.reg(y ~ category(d) - 1, se: robust))\n",
    );
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("d=0") && out.contains("Inf"), "{out}");
}

/// The rule of an essentially perfect fit follows the units (release 0.11.0, step 52b; open
/// decision #375). It compares the residual variance with 1e-30 of the fitted values' scale,
/// their squared mean plus their variance, and until this step it formed those squares in the
/// units of the data: for fitted values below about 1e-139 the threshold was no number, and an
/// exact fit of such an outcome was printed with t values of `Inf` and without the note. The
/// comparison is now made in units that bring the largest fitted value near one, so the same
/// line is noted as perfect at any size, with `NA` for the figures made of its residuals.
#[test]
fn an_exact_fit_is_noted_as_perfect_whatever_its_units() {
    let note = "note: the fit is essentially perfect, so the standard errors, the t values, the measures of influence and the likelihood say nothing";
    for unit in ["1e-300", "1e-200", "1e-150", "1e-100", "1", "1e100"] {
        let (code, out, err) = said(&format!(
            "let d = frame(x = [1.0, 2.0, 3.0, 5.0]).add(z = (0.1 + 0.3 * x) * {unit})\nlet k = d.reg(z ~ x)\nprint(is_missing(k.fit_measures().log_likelihood))\nprint(is_missing(k.fit_measures().aic))\nprint(n_missing(k.influence()[\"studentized\"]))\nprint(n_missing(k.influence()[\"cooks_distance\"]))\nprint(n_missing(k.influence()[\"leverage\"]))\n"
        ));
        assert_eq!(code, 0, "{unit}: {err}");
        assert_eq!(err.matches(note).count(), 1, "{unit}: {err}");
        assert!(!err.contains("W1006"), "{unit}: {err}");
        assert_eq!(out, "true\ntrue\n4\n4\n0\n", "{unit}");
        zeff_validation::check("reg", zeff_validation::STORED, "edge cases").edge(
            &format!("z = (0.1 + 0.3 x) × {unit} fitted on x, an exact line"),
            "fitted, with the note of an essentially perfect fit, and NA for its log-likelihood, AIC, Cook's distances and studentized residuals",
        );
    }
    // A line that is not exact has no note at any of these sizes that it can be fitted at.
    for unit in ["1e-100", "1", "1e100"] {
        let (code, out, err) = said(&format!(
            "let d = frame(x = [1.0, 2.0, 3.0, 5.0], e = [0.0, 0.01, -0.02, 0.02]).add(z = (0.1 + 0.3 * x + e) * {unit})\nlet k = d.reg(z ~ x)\nprint(is_missing(k.fit_measures().aic))\nprint(n_missing(k.influence()[\"studentized\"]))\n"
        ));
        assert_eq!(code, 0, "{unit}: {err}");
        assert!(!err.contains("essentially perfect"), "{unit}: {err}");
        assert_eq!(out, "false\n0\n", "{unit}");
    }
}
