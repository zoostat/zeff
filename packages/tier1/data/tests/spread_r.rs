//! `iqr` and `mad` against R (testing handbook, section 1.1; release 0.5.0, step 19): `IQR` under
//! the nine quantile types and `mad` under three constants, on the vectors of
//! `tests/reference/r/spread.R`, within a relative 1e-12 (the quantile definitions agree to the
//! bit; the median of the deviations and the constant's product may differ in the last bit).

use serde_json::Value as Json;
use zeff_testkit::{root, run};

fn r_reference() -> Json {
    let path = root().join("tests/reference/r/spread.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

fn strings(value: &Json) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect()
}

/// One line per check, `true` when Zeff's value is R's within 1e-12 relative (`NA` against `NA`).
fn checks(frame: &str, calls: &[(String, String)]) -> Vec<String> {
    let body: String = calls
        .iter()
        .map(|(call, expected)| {
            if expected == "NA" {
                format!("is_missing({call})\n")
            } else if expected == "Inf" || expected == "-Inf" {
                format!("{call} == {expected}\n")
            } else {
                format!("abs({call} - {expected}) <= 1e-12 * abs({expected})\n")
            }
        })
        .collect();
    let out = run(&format!("let d = frame(x = {frame})\n{body}"));
    assert_eq!(out.exit_code, 0, "{frame}\n{}", out.output.stderr);
    out.output.stdout.lines().map(str::to_string).collect()
}

/// A value a script printed in full with `print(to(x, Str))`, or one written in R's file: the
/// shortest text that reads back to the same number.
fn in_full(text: &str) -> f64 {
    match text.trim() {
        "Inf" => f64::INFINITY,
        "-Inf" => f64::NEG_INFINITY,
        other => other
            .parse()
            .unwrap_or_else(|_| panic!("not a number: {other}")),
    }
}

/// The validation record. `checks` answers `true` and keeps no figure, so each call is made
/// again, its value printed in full and held to R's within the same relative 1e-12, with the
/// deviation measured; where R has `NA`, so must the engine.
fn record(function: &str, dataset: &str, frame: &str, calls: &[(String, String)]) {
    let body: String = calls
        .iter()
        .map(|(call, _)| format!("print(to({call}, Str))\n"))
        .collect();
    let out = run(&format!("let d = frame(x = {frame})\n{body}"));
    assert_eq!(out.exit_code, 0, "{frame}\n{}", out.output.stderr);
    let lines: Vec<&str> = out.output.stdout.lines().collect();
    assert_eq!(lines.len(), calls.len(), "{frame}");
    let check = zeff_validation::check(function, "r/spread.json", dataset);
    for (line, (call, expected)) in lines.iter().zip(calls) {
        match expected.as_str() {
            "NA" => check.same(call, *line, "NA"),
            expected => check.close(call, in_full(line), in_full(expected), 1e-12, 0.0),
        }
    }
}

#[test]
fn iqr_agrees_with_r_under_the_nine_types() {
    let reference = r_reference();
    for (at, case) in reference["cases"].as_array().unwrap().iter().enumerate() {
        let items = strings(&case["items"]);
        let frame = format!("[{}]", items.join(", "));
        let calls: Vec<(String, String)> = case["iqr"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| {
                (
                    format!("d.iqr(x, type: {})", c["type"]),
                    c["value"].as_str().unwrap().to_string(),
                )
            })
            .collect();
        let lines = checks(&frame, &calls);
        for (line, (call, expected)) in lines.iter().zip(&calls) {
            assert_eq!(line, "true", "{call} on {frame} against R's {expected}");
        }
        record(
            "iqr",
            &format!("vector {} of length {}", at + 1, items.len()),
            &frame,
            &calls,
        );
    }
}

#[test]
fn mad_agrees_with_r_under_the_constants() {
    let reference = r_reference();
    for (at, case) in reference["cases"].as_array().unwrap().iter().enumerate() {
        let items = strings(&case["items"]);
        let frame = format!("[{}]", items.join(", "));
        let calls: Vec<(String, String)> = case["mad"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| {
                (
                    format!("d.mad(x, constant: {})", c["constant"].as_str().unwrap()),
                    c["value"].as_str().unwrap().to_string(),
                )
            })
            .collect();
        let lines = checks(&frame, &calls);
        for (line, (call, expected)) in lines.iter().zip(&calls) {
            assert_eq!(line, "true", "{call} on {frame} against R's {expected}");
        }
        record(
            "mad",
            &format!("vector {} of length {}", at + 1, items.len()),
            &frame,
            &calls,
        );
    }
}

/// What the two spreads do at the edges, each asserted and entered in the validation record:
/// one row, no variation, every value missing, an empty frame and a text variable.
#[test]
fn the_edge_cases_of_iqr_and_mad() {
    for function in ["iqr", "mad"] {
        let check = zeff_validation::check(function, "r/spread.json", "edge cases");
        // The frame, what the call prints, the warning (or none), the case and the outcome.
        for (frame, printed, warning, case, outcome) in [
            ("frame(x = [5])", "0", "", "one row", "0, and no warning"),
            (
                "frame(x = [4, 4, 4, 4])",
                "0",
                "",
                "no variation",
                "0, and no warning",
            ),
            (
                "frame(x = [NA, NA, 1.5]).where(is_missing(x))",
                "NA",
                "warning[W0201]: all 2 rows have NA in x: the result is NA",
                "every value missing",
                "NA with W0201: all 2 rows have NA",
            ),
            (
                "frame(x = [1.5, 2.5]).where(x > 9)",
                "NA",
                "warning[W0201]: x has no values: the result is NA",
                "an empty frame",
                "NA with W0201: no values",
            ),
        ] {
            let out = run(&format!("let d = {frame}\nd.{function}(x)\n"));
            assert_eq!(
                out.exit_code, 0,
                "{function} on {frame}: {}",
                out.output.stderr
            );
            assert_eq!(
                out.output.stdout,
                format!("{printed}\n"),
                "{function} on {frame}"
            );
            if warning.is_empty() {
                assert_eq!(out.output.stderr, "", "{function} on {frame}");
            } else {
                assert!(
                    out.output.stderr.contains(warning),
                    "{function} on {frame}: {}",
                    out.output.stderr
                );
            }
            check.edge(case, outcome);
        }
        let out = run(&format!("frame(x = [\"a\", \"b\"]).{function}(x)\n"));
        assert_eq!(out.exit_code, 1, "{}", out.output.stderr);
        assert!(
            out.output.stderr.contains(&format!(
                "error[Z0401]: `{function}` needs a Bool, Int or Float, but `x` is Str"
            )),
            "{}",
            out.output.stderr
        );
        check.edge(
            "a text variable",
            "refused, Z0401: needs a Bool, Int or Float",
        );
    }
}
