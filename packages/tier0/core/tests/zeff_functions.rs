//! The functions of `core` written in Zeff against R (testing handbook, section 1.1; release
//! 0.5.0, step 14): `logit` against `qlogis`, `inv_logit` against `plogis` and `clamp` against
//! `pmin(pmax())`, from `tests/reference/r/zeff_functions.R`, with probabilities down to 1e-12
//! from both ends and log odds out to 1e12. Each value is compared inside the engine with `==`,
//! so the comparison is of the exact doubles; `clamp` must match exactly, and `logit` and
//! `inv_logit` exactly or within a relative 1e-15 (the two logarithms and exponentials of the
//! two platforms' maths libraries may differ in the last bit).

use serde_json::Value as Json;
use zeff_testkit::{root, run};

fn r_reference() -> Json {
    let path = root().join("tests/reference/r/zeff_functions.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

/// A number or `NA`/`Inf`/`-Inf` as R wrote it, as a Zeff expression.
fn expression(value: &Json) -> String {
    let text = value.as_str().unwrap();
    match text {
        "Inf" | "-Inf" | "NA" => text.to_string(),
        other => other.to_string(),
    }
}

/// For each case two lines: whether the result is exactly R's, and whether it is exactly or
/// within a relative 1e-15 of it. Warnings go to the error stream and are not asked about.
fn compare(call: impl Fn(&Json) -> String, cases: &[Json]) -> (usize, usize) {
    let mut script = String::new();
    for case in cases {
        let got = call(case);
        let want = expression(&case["expected"]);
        script.push_str(&format!(
            "let r = {got}\nlet e = {want}\nr == e\nr == e || abs(r - e) <= 1e-15 * abs(e)\n"
        ));
    }
    let out = run(&script);
    assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
    let lines: Vec<&str> = out.output.stdout.lines().collect();
    assert_eq!(lines.len(), cases.len() * 2, "{}", out.output.stdout);
    let mut exact = 0;
    let mut close = 0;
    for (i, case) in cases.iter().enumerate() {
        if lines[2 * i] == "true" {
            exact += 1;
        }
        assert_eq!(
            lines[2 * i + 1],
            "true",
            "{} differs from R's {} by more than 1e-15 relative",
            call(case),
            case["expected"]
        );
        close += 1;
    }
    (exact, close)
}

#[test]
fn logit_agrees_with_qlogis() {
    let reference = r_reference();
    let cases = reference["logit"].as_array().unwrap();
    let (exact, close) = compare(|c| format!("logit({})", expression(&c["p"])), cases);
    eprintln!("logit: {exact} of {close} exactly R's qlogis");
    assert!(exact * 10 >= close * 9, "{exact} of {close} exact");
}

#[test]
fn inv_logit_agrees_with_plogis() {
    let reference = r_reference();
    let cases = reference["inv_logit"].as_array().unwrap();
    let (exact, close) = compare(|c| format!("inv_logit({})", expression(&c["x"])), cases);
    eprintln!("inv_logit: {exact} of {close} exactly R's plogis");
    assert!(exact * 10 >= close * 9, "{exact} of {close} exact");
}

#[test]
fn clamp_agrees_with_pmin_pmax_exactly() {
    let reference = r_reference();
    let cases = reference["clamp"].as_array().unwrap();
    let (exact, total) = compare(
        |c| {
            format!(
                "clamp({}, {}, {})",
                expression(&c["x"]),
                expression(&c["low"]),
                expression(&c["high"])
            )
        },
        cases,
    );
    assert_eq!(exact, total, "clamp is exact: {exact} of {total}");
}

/// What a script printed for a value in full: a number, or one of three words.
fn in_full(line: &str) -> f64 {
    match line.trim() {
        "NA" => f64::NAN,
        "Inf" => f64::INFINITY,
        "-Inf" => f64::NEG_INFINITY,
        other => other
            .parse()
            .unwrap_or_else(|_| panic!("not a number: {other}")),
    }
}

/// The three functions again for the validation record, which wants how far each figure
/// stands from R's and not only that it is near: each result is printed in full with
/// `to(x, Str)`, the shortest text that reads back to the same number, and held to R's value
/// at the relative 1e-15 the comparisons above allow, `clamp` at nought. A case is entered
/// under one of two sets, the plain arguments and the extreme ones; and a case whose argument
/// or answer is `NA` or infinite is an edge case of the function, with what it gives.
#[test]
fn the_three_functions_in_full_stand_within_1e_15_of_r() {
    let reference = r_reference();
    let file = "r/zeff_functions.json";
    let text = |v: &Json| v.as_str().unwrap().to_string();
    let plain = |v: &Json| in_full(v.as_str().unwrap()).is_finite();
    type Case = (String, &'static str);
    let call_of = |function: &str, c: &Json| -> Case {
        match function {
            "logit" => {
                let p = in_full(c["p"].as_str().unwrap());
                (
                    format!("logit({})", text(&c["p"])),
                    if (0.01..=0.99).contains(&p) {
                        "probabilities from 0.01 to 0.99"
                    } else {
                        "probabilities near nought and one"
                    },
                )
            }
            "inv_logit" => {
                let x = in_full(c["x"].as_str().unwrap());
                (
                    format!("inv_logit({})", text(&c["x"])),
                    if x.abs() <= 10.0 {
                        "log odds within ten of nought"
                    } else {
                        "log odds far from nought"
                    },
                )
            }
            _ => {
                let (x, low, high) = (
                    in_full(c["x"].as_str().unwrap()),
                    in_full(c["low"].as_str().unwrap()),
                    in_full(c["high"].as_str().unwrap()),
                );
                (
                    format!(
                        "clamp({}, {}, {})",
                        text(&c["x"]),
                        text(&c["low"]),
                        text(&c["high"])
                    ),
                    if x >= low && x <= high {
                        "values inside the range"
                    } else {
                        "values outside the range, or not numbers"
                    },
                )
            }
        }
    };
    for (function, relative) in [("logit", 1e-15), ("inv_logit", 1e-15), ("clamp", 0.0)] {
        let cases = reference[function].as_array().unwrap();
        let calls: Vec<Case> = cases.iter().map(|c| call_of(function, c)).collect();
        let script: String = calls
            .iter()
            .map(|(call, _)| format!("print(to({call}, Str))\n"))
            .collect();
        let out = run(&script);
        assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
        let lines: Vec<&str> = out.output.stdout.lines().collect();
        assert_eq!(lines.len(), cases.len(), "{function}");
        let mut edges = 0;
        for ((case, (call, dataset)), line) in cases.iter().zip(&calls).zip(&lines) {
            let (got, want) = (in_full(line), in_full(case["expected"].as_str().unwrap()));
            let check = zeff_validation::check(function, file, dataset);
            check.close(call, got, want, relative, 0.0);
            let arguments_plain = case
                .as_object()
                .unwrap()
                .iter()
                .filter(|(key, _)| *key != "expected")
                .all(|(_, v)| plain(v));
            if !arguments_plain || !want.is_finite() {
                check
                    .on("edge cases")
                    .edge(call, case["expected"].as_str().unwrap());
                edges += 1;
            }
        }
        // R's file has no infinite or missing argument but for `logit`: the edge cases of
        // the other two are below.
        assert!(edges > 0 || function != "logit", "{function}: no edge case");
    }
    // The ends of the line and a missing value, as R's `plogis` gives them: one, nought, NA.
    let out =
        run("print(inv_logit(Inf))\nprint(inv_logit(-Inf))\nprint(inv_logit(to(NA, Float)))\n");
    assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
    assert_eq!(out.output.stdout, "1\n0\nNA\n");
    let edge = zeff_validation::check("inv_logit", file, "edge cases");
    edge.edge("inv_logit(Inf)", "1");
    edge.edge("inv_logit(-Inf)", "0");
    edge.edge("inv_logit(NA)", "NA");
    // `clamp` at a missing value, at the infinities, and with its bounds the wrong way round,
    // where R's `pmin(pmax(x, low), high)` gives the upper bound: NA, 1, 0 and 0.
    let out = run(
        "print(clamp(to(NA, Float), 0, 1))\nprint(clamp(Inf, 0, 1))\nprint(clamp(-Inf, 0, 1))\nprint(clamp(5, 1, 0))\n",
    );
    assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
    assert_eq!(out.output.stdout, "NA\n1\n0\n0\n");
    let edge = zeff_validation::check("clamp", file, "edge cases");
    edge.edge("clamp(NA, 0, 1)", "NA");
    edge.edge("clamp(Inf, 0, 1)", "1");
    edge.edge("clamp(-Inf, 0, 1)", "0");
    edge.edge(
        "clamp(5, 1, 0), the bounds the wrong way round",
        "0, the upper bound, as R gives",
    );
}
