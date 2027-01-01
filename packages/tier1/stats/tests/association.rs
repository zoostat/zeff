//! `correlation` and `covariance` (release 0.3.0, step 11) against R's `cor`, `cov` and
//! `cor.test` (`tests/reference/r/association.json`): the printed matrices at three decimals, the
//! estimates and p-values of every pair within 1e-12 through the package's own function, the N
//! per pair, and the refusals and warnings as snapshots.

use serde_json::Value as Json;
use zeff_stats::{Method, correlate};
use zeff_testkit::{root, run};

fn go(script: &str) -> (i32, String, String) {
    let outcome = run(script);
    (
        outcome.exit_code,
        outcome.output.stdout,
        outcome.output.stderr,
    )
}

fn reference() -> Json {
    let text = std::fs::read_to_string(root().join("tests/reference/r/association.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn number(json: &Json) -> f64 {
    match json.as_str().unwrap() {
        "NA" => f64::NAN,
        "Inf" => f64::INFINITY,
        "-Inf" => f64::NEG_INFINITY,
        other => other.parse().unwrap(),
    }
}

/// The reference file and the data of the matrices, as the validation record names them.
const REFERENCE: &str = "r/association.json";
const DATA: &str = "wages_large.csv";

/// The large wages file with `female` as a number, as the R script reads it.
const LOAD: &str = "let w = import(\"data/wages_large.csv\", types: {female: Bool})\n";

/// The cells of a printed square table, by row, after its title and heading.
fn cells(text: &str, title_lines: usize, k: usize) -> Vec<Vec<String>> {
    text.lines()
        .skip(title_lines + 2)
        .take(k)
        .map(|l| l.split_whitespace().skip(1).map(str::to_string).collect())
        .collect()
}

#[test]
fn the_matrices_print_r_at_three_decimals() {
    let r = reference();
    let vars = "[id, wage, hours, female, educ]";
    for m in r["matrices"].as_array().unwrap() {
        let (method, missing) = (
            m["method"].as_str().unwrap(),
            m["missing"].as_str().unwrap(),
        );
        let (code, stdout, stderr) = go(&format!(
            "{LOAD}w.correlation({vars}, method: {method}, missing: {missing})\n"
        ));
        assert_eq!(code, 0, "{stderr}");
        let title_lines = if missing == "listwise" { 2 } else { 1 };
        let got = cells(&stdout, title_lines, 5);
        // The validation record: a printed cell is R's figure at three decimals, exactly.
        let check = zeff_validation::check("correlation", REFERENCE, DATA);
        for (i, row) in m["correlation"].as_array().unwrap().iter().enumerate() {
            for (j, value) in row.as_array().unwrap().iter().enumerate() {
                check.same(
                    &format!("{method}, {missing} [{i}][{j}] at three decimals"),
                    &got[i][j],
                    &format!("{:.3}", number(value)),
                );
            }
        }
    }
    for c in r["covariances"].as_array().unwrap() {
        let missing = c["missing"].as_str().unwrap();
        let (code, stdout, stderr) =
            go(&format!("{LOAD}w.covariance({vars}, missing: {missing})\n"));
        assert_eq!(code, 0, "{stderr}");
        let title_lines = if missing == "listwise" { 2 } else { 1 };
        let got = cells(&stdout, title_lines, 5);
        let check = zeff_validation::check("covariance", REFERENCE, DATA);
        for (i, row) in c["covariance"].as_array().unwrap().iter().enumerate() {
            for (j, value) in row.as_array().unwrap().iter().enumerate() {
                check.same(
                    &format!("{missing} [{i}][{j}] at three decimals"),
                    &got[i][j],
                    &format!("{:.3}", number(value)),
                );
            }
        }
    }
    // The N per pair under pairwise deletion.
    let (code, stdout, stderr) = go(&format!("{LOAD}w.correlation({vars})\n"));
    assert_eq!(code, 0, "{stderr}");
    let after = stdout.split("N per pair\n").nth(1).unwrap();
    let got = cells(after, 0, 5);
    let check = zeff_validation::check("correlation", REFERENCE, DATA);
    for (i, row) in r["n_pairs"].as_array().unwrap().iter().enumerate() {
        for (j, value) in row.as_array().unwrap().iter().enumerate() {
            let n = number(value) as u64;
            check.same(
                &format!("N per pair [{i}][{j}]"),
                &got[i][j].replace(',', ""),
                &n.to_string(),
            );
        }
    }
}

#[test]
fn every_estimate_and_p_value_agrees_with_cor_test_to_twelve_digits() {
    let r = reference();
    for pair in r["pairs"].as_array().unwrap() {
        let label = pair["label"].as_str().unwrap();
        // The validation record: each pair of the reference file is a dataset of `correlation`,
        // whose kernel this is.
        let check = zeff_validation::check("correlation", REFERENCE, label);
        let x: Vec<f64> = pair["x"].as_array().unwrap().iter().map(number).collect();
        let y: Vec<f64> = pair["y"].as_array().unwrap().iter().map(number).collect();
        // The covariance of the pair, by the kernel `covariance` calls for every cell of its
        // table, against R's `cov` at the fifteen digits of the file: the matrices are held as
        // printed, at three decimals, which measures no deviation.
        let covariance =
            zeff_numeric::association::covariance(&x, &y).expect("a pair with a covariance");
        let want_covariance = number(&pair["covariance"]);
        if want_covariance.abs() <= 1e-15 {
            // R's figure is the residue its rounding left of an exact nought (the tied series
            // of thirty): asserted, and left out of the record, where its relative deviation
            // would measure that residue and not the engine.
            assert!(
                covariance.abs() <= 1e-15,
                "{label}: covariance {covariance:e}"
            );
        } else {
            zeff_validation::check("covariance", REFERENCE, label).close(
                "covariance",
                covariance,
                want_covariance,
                1e-12,
                0.0,
            );
        }
        for (method, name) in [
            (Method::Pearson, "pearson"),
            (Method::Spearman, "spearman"),
            (Method::Kendall, "kendall"),
        ] {
            let (estimate, p) = correlate(&x, &y, method, true);
            let want_estimate = number(&pair[name]["estimate"]);
            let want_p = number(&pair[name]["p"]);
            let close = |what: &str, got: Option<f64>, want: f64, absolute: f64| {
                // A pair with nothing to estimate is R's NA; a figure is never itself missing.
                assert!(
                    !matches!(got, Some(g) if g.is_nan()),
                    "{label}, {name} {what}: Zeff {got:?}, R {want:e}"
                );
                let got = got.unwrap_or(f64::NAN);
                if want != 0.0 && want.abs() <= absolute {
                    // R's figure is the residue its rounding left of an exact 0: asserted, and
                    // left out of the record, where its relative deviation would measure that
                    // residue and not the engine.
                    assert!(
                        (got - want).abs() <= 1e-12 * want.abs() + absolute,
                        "{label}, {name} {what}: Zeff {got:e}, R {want:e}"
                    );
                } else {
                    check.close(&format!("{name}: {what}"), got, want, 1e-12, absolute);
                }
            };
            // An estimate lies in [−1, 1]: R leaves a residue of 1e-17 where the exact answer is 0.
            close("estimate", estimate, want_estimate, 1e-15);
            // R's Edgeworth series for Spearman's statistic clamps to 0 deep in a tail; a p-value
            // below 1e-15 on both sides is the same answer. Anywhere else there is no floor.
            close("p", p, want_p, if want_p == 0.0 { 1e-15 } else { 0.0 });
        }
    }
}

/// What the two functions do at the boundaries, each asserted and entered in the validation
/// record as an edge case: a variable that does not vary, one row, no row with both values,
/// and a variable that is no number.
#[test]
fn the_edge_cases_of_correlation_and_covariance() {
    let correlation = zeff_validation::check("correlation", REFERENCE, "edge cases");
    let covariance = zeff_validation::check("covariance", REFERENCE, "edge cases");

    // A constant: no correlation with anything, said in a warning; its covariances are nought.
    let script = "frame(x = [1, 1, 1, 1], y = [1, 2, 3, 5]).correlation([x, y])";
    let (code, stdout, stderr) = go(&format!("{script}\n"));
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(cells(&stdout, 2, 2), [["1.000", "NA"], ["NA", "1.000"]]);
    assert!(
        stderr.contains("warning[W0205]: correlation of x, which does not vary, gave NA"),
        "{stderr}"
    );
    correlation.edge(script, "NA, with W0205: x does not vary");
    let script = "frame(x = [1, 1, 1, 1], y = [1, 2, 3, 5]).covariance([x, y])";
    let (code, stdout, stderr) = go(&format!("{script}\n"));
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(
        cells(&stdout, 2, 2),
        [["0.000", "0.000"], ["0.000", "2.917"]]
    );
    covariance.edge(script, "0 with the constant, and no warning");

    // One row: nothing varies, and a covariance has no degree of freedom left.
    let script = "frame(x = [1.5], y = [2.5]).correlation([x, y])";
    let (code, stdout, stderr) = go(&format!("{script}\n"));
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(cells(&stdout, 2, 2), [["1.000", "NA"], ["NA", "1.000"]]);
    assert_eq!(stderr.matches("warning[W0205]").count(), 2, "{stderr}");
    correlation.edge(script, "NA, with W0205 for each variable");
    let script = "frame(x = [1.5], y = [2.5]).covariance([x, y])";
    let (code, stdout, stderr) = go(&format!("{script}\n"));
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(cells(&stdout, 2, 2), [["NA", "NA"], ["NA", "NA"]]);
    covariance.edge(script, "NA in every cell");

    // No row holds both values: the pair has no N, and no correlation.
    let script = "frame(x = [1, 2, NA, NA], y = [NA, NA, 3, 5]).correlation([x, y])";
    let (code, stdout, stderr) = go(&format!("{script}\n"));
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(cells(&stdout, 1, 2), [["1.000", "NA"], ["NA", "1.000"]]);
    let pairs = cells(stdout.split("N per pair\n").nth(1).unwrap(), 0, 2);
    assert_eq!(pairs, [["2", "0"], ["0", "2"]]);
    correlation.edge(script, "NA, and an N of 0 for the pair");
    // Missing values in some rows: each pair uses the rows where both are present.
    let script = "frame(x = [1, 2, NA, 4], y = [2, NA, 3, 9]).covariance([x, y])";
    let (code, stdout, stderr) = go(&format!("{script}\n"));
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        cells(&stdout, 1, 2),
        [["2.333", "10.500"], ["10.500", "14.333"]]
    );
    let pairs = cells(stdout.split("N per pair\n").nth(1).unwrap(), 0, 2);
    assert_eq!(pairs, [["3", "2"], ["2", "3"]]);
    covariance.edge(script, "each pair on its own rows, the N of each printed");

    // A variable that is no number is refused before anything is computed.
    for (function, check) in [("correlation", &correlation), ("covariance", &covariance)] {
        let script = format!("frame(x = [1, 2, 3], s = [\"a\", \"b\", \"c\"]).{function}([x, s])");
        let (code, _, stderr) = go(&format!("{script}\n"));
        assert_eq!(code, 1, "{stderr}");
        assert!(
            stderr.contains(&format!(
                "error[Z0401]: `{function}` needs a Bool, Int or Float, but `s` is Str"
            )),
            "{stderr}"
        );
        check.edge(&script, "refused, Z0401: needs a Bool, Int or Float");
    }
}

#[test]
fn the_layout_the_warnings_and_the_refusals() {
    let (code, stdout, stderr) = go(
        "let f = frame(x = [1, 2, 3, 4, 5, 6, 7, 8], y = [2, 1, 4, 3, 7, 5, 8, 6], c = [3, 3, 3, 3, 3, 3, 3, 3], g = [NA, 1, 2, 3, 4, 5, 6, 7])\nf.correlation([x, y], p_values: true)\nf.correlation([x, y, c])\nf.correlation([x, y, g])\nf.correlation([x, g], missing: listwise)\nf.covariance([x, y])\nf.covariance([x, g, y])\n",
    );
    assert_eq!(code, 0, "{stderr}");
    insta::assert_snapshot!("layout", format!("{stdout}---\n{stderr}"));
    let mut all = String::new();
    for script in [
        "let f = frame(x = [1, 2, 3], y = [2, 1, 4], s = [\"a\", \"b\", \"c\"])\nf.correlation(x)\n",
        "let f = frame(x = [1, 2, 3], y = [2, 1, 4], s = [\"a\", \"b\", \"c\"])\nf.correlation([x, s])\n",
        "let f = frame(x = [1, 2, 3], y = [2, 1, 4], s = [\"7\", \"8.5\", NA])\nf.correlation([x, s])\n",
        "let f = frame(x = [1, 2, 3], y = [2, 1, 4], s = [\"a\", \"b\", \"c\"])\nf.correlation([x, z])\n",
        "let f = frame(x = [1, 2, 3], y = [2, 1, 4], s = [\"a\", \"b\", \"c\"])\nf.correlation([x, y], method: cosine)\n",
        "let f = frame(x = [1, 2, 3], y = [2, 1, 4], s = [\"a\", \"b\", \"c\"])\nf.covariance([x, y], missing: never)\n",
        "correlation([x, y])\n",
    ] {
        let (code, _, stderr) = go(script);
        assert_eq!(code, 1, "{script}");
        all.push_str(&stderr);
        all.push('\n');
    }
    insta::assert_snapshot!("refusals", all);
}
