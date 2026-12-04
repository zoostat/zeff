//! `skewness` and `kurtosis` against the four forms of Joanes and Gill written out in base R
//! (testing handbook, section 1.1; release 0.5.0, step 20), on the samples of
//! `tests/reference/r/moments.R`, within a relative 1e-12.

use serde_json::Value as Json;
use zeff_testkit::{root, run};

fn r_reference() -> Json {
    let path = root().join("tests/reference/r/moments.json");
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

#[test]
fn the_four_forms_agree_with_r() {
    let reference = r_reference();
    for (at, case) in reference["cases"].as_array().unwrap().iter().enumerate() {
        let items = strings(&case["items"]);
        let frame = format!("[{}]", items.join(", "));
        let forms = [
            ("d.skewness(x, adjusted: false)", "g1"),
            ("d.skewness(x)", "G1"),
            ("d.kurtosis(x, adjusted: false)", "g2"),
            ("d.kurtosis(x)", "G2"),
            ("d.kurtosis(x, excess: false, adjusted: false)", "g2_plus_3"),
            ("d.kurtosis(x, excess: false)", "G2_plus_3"),
        ];
        let body: String = forms
            .iter()
            .map(|(call, key)| {
                let expected = case[key].as_str().unwrap();
                if expected == "NA" {
                    format!("is_missing({call})\n")
                } else {
                    format!("abs({call} - {expected}) <= 1e-12 * abs({expected})\n")
                }
            })
            .collect();
        let out = run(&format!("let d = frame(x = {frame})\n{body}"));
        assert_eq!(out.exit_code, 0, "{frame}\n{}", out.output.stderr);
        let lines: Vec<&str> = out.output.stdout.lines().collect();
        for (line, (call, key)) in lines.iter().zip(&forms) {
            assert_eq!(
                *line, "true",
                "{call} on {frame} against R's {key} = {}",
                case[key]
            );
        }
        // The validation record. The script above answers `true` and keeps no figure, so
        // each form is printed in full and held to R's within the same relative 1e-12, with
        // the deviation measured; where R has `NA`, so must the engine.
        let body: String = forms
            .iter()
            .map(|(call, _)| format!("print(to({call}, Str))\n"))
            .collect();
        let out = run(&format!("let d = frame(x = {frame})\n{body}"));
        assert_eq!(out.exit_code, 0, "{frame}\n{}", out.output.stderr);
        let lines: Vec<&str> = out.output.stdout.lines().collect();
        assert_eq!(lines.len(), forms.len(), "{frame}");
        let dataset = format!("sample {} of {} values", at + 1, items.len());
        for (line, (call, key)) in lines.iter().zip(&forms) {
            let function = if call.contains("skewness") {
                "skewness"
            } else {
                "kurtosis"
            };
            let check = zeff_validation::check(function, "r/moments.json", &dataset);
            let what = format!("{call} against R's {key}");
            match case[key].as_str().unwrap() {
                "NA" => check.same(&what, *line, "NA"),
                expected => check.close(&what, in_full(line), in_full(expected), 1e-12, 0.0),
            }
        }
    }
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

/// What the two moments do at the edges, each asserted and entered in the validation record:
/// too few values for the form asked, no variation, every value missing, and a text variable.
#[test]
fn the_edge_cases_of_skewness_and_kurtosis() {
    let record = |function: &str| zeff_validation::check(function, "r/moments.json", "edge cases");
    // The frame, the call, what it prints, the warning, the case and the outcome.
    for (frame, function, call, printed, warning, case, outcome) in [
        (
            "frame(x = [1, 2])",
            "skewness",
            "d.skewness(x)",
            "NA",
            "warning[W0205]: skewness needs at least three values for the adjusted form: the result is NA",
            "two values, the adjusted form",
            "NA with W0205: needs at least three values",
        ),
        (
            "frame(x = [1, 2, 4])",
            "kurtosis",
            "d.kurtosis(x)",
            "NA",
            "warning[W0205]: kurtosis needs at least four values for the adjusted form: the result is NA",
            "three values, the adjusted form",
            "NA with W0205: needs at least four values",
        ),
        (
            "frame(x = [1, 2, 4])",
            "kurtosis",
            "d.kurtosis(x, adjusted: false)",
            "-1.5",
            "",
            "three values, the form that is not adjusted",
            "a value, -1.5 for 1, 2, 4, and no warning",
        ),
        (
            "frame(x = [5])",
            "skewness",
            "d.skewness(x)",
            "NA",
            "warning[W0205]: skewness needs at least three values",
            "one row",
            "NA with W0205: needs at least three values",
        ),
        (
            "frame(x = [5])",
            "kurtosis",
            "d.kurtosis(x)",
            "NA",
            "warning[W0205]: kurtosis needs at least four values",
            "one row",
            "NA with W0205: needs at least four values",
        ),
        (
            "frame(x = [4, 4, 4, 4])",
            "skewness",
            "d.skewness(x)",
            "NA",
            "warning[W0205]: 0 / 0 gave NA",
            "no variation",
            "NA with W0205: 0 / 0",
        ),
        (
            "frame(x = [4, 4, 4, 4])",
            "kurtosis",
            "d.kurtosis(x)",
            "NA",
            "warning[W0205]: 0 / 0 gave NA",
            "no variation",
            "NA with W0205: 0 / 0",
        ),
        (
            "frame(x = [NA, NA, 1.5]).where(is_missing(x))",
            "skewness",
            "d.skewness(x)",
            "NA",
            "warning[W0201]: all 2 rows have NA in x: the result is NA",
            "every value missing",
            "NA with W0201: all 2 rows have NA",
        ),
        (
            "frame(x = [NA, NA, 1.5]).where(is_missing(x))",
            "kurtosis",
            "d.kurtosis(x)",
            "NA",
            "warning[W0201]: all 2 rows have NA in x: the result is NA",
            "every value missing",
            "NA with W0201: all 2 rows have NA",
        ),
    ] {
        let out = run(&format!("let d = {frame}\n{call}\n"));
        assert_eq!(out.exit_code, 0, "{call} on {frame}: {}", out.output.stderr);
        assert_eq!(
            out.output.stdout,
            format!("{printed}\n"),
            "{call} on {frame}"
        );
        if warning.is_empty() {
            assert_eq!(out.output.stderr, "", "{call} on {frame}");
        } else {
            assert!(
                out.output.stderr.contains(warning),
                "{call} on {frame}: {}",
                out.output.stderr
            );
        }
        record(function).edge(case, outcome);
    }
    for function in ["skewness", "kurtosis"] {
        let out = run(&format!("frame(x = [\"a\", \"b\"]).{function}(x)\n"));
        assert_eq!(out.exit_code, 1, "{}", out.output.stderr);
        assert!(
            out.output.stderr.contains(&format!(
                "error[Z0401]: `{function}` needs a Bool, Int or Float, but `x` is Str"
            )),
            "{}",
            out.output.stderr
        );
        record(function).edge(
            "a text variable",
            "refused, Z0401: needs a Bool, Int or Float",
        );
    }
}
