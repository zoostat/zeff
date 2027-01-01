//! Maths, part 2 (Language Reference, sections 3.7, 4.1 and 5.6): `exp`, `log` with `base:`,
//! `log2`, `log10`, `log1p`, `expm1`, `sin`, `cos`, `tan`, `asin`, `acos`, `atan` and `atan2`
//! through the engine, on scalars and on columns. The reference is `tests/reference/maths.json`
//! (Python's exact arithmetic) and R's `tests/reference/r/maths.json`; the edge cases are the
//! datasets of `tests/datasets/`; the properties are the identities of the functions; and every
//! message is a snapshot. What is compared with a reference file, and each edge case asserted, is
//! entered in the validation record; the kernel's own tests measure how far each function
//! stands from both files, where these hold the printed values.

use proptest::prelude::*;
use serde_json::Value as Json;
use zeff_core::display::format_float;
use zeff_testkit::{root, run};

fn go(script: &str) -> (i32, String, String) {
    let outcome = run(script);
    (
        outcome.exit_code,
        outcome.output.stdout,
        outcome.output.stderr,
    )
}

fn without_format_notes(stderr: &str) -> String {
    stderr
        .lines()
        .filter(|l| !l.contains(" read as CSV: "))
        // and the count of the missing codes, which the data package tests (release 0.11.0,
        // step 17)
        .filter(|l| !l.contains(" read as NA: "))
        .map(|l| format!("{l}\n"))
        .collect()
}

/// A script that prints each expression on its own line, and the lines it printed.
fn printed(expressions: &[String]) -> Vec<String> {
    let script: String = expressions
        .iter()
        .map(|e| format!("print({e})\n"))
        .collect();
    let (code, stdout, stderr) = go(&script);
    assert_eq!(code, 0, "{stderr}");
    zeff_testkit::spread(&stdout)
}

fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

fn reference(path: &str) -> Json {
    let text = std::fs::read_to_string(root().join(path)).unwrap();
    serde_json::from_str(&text).unwrap()
}

/// What a reference value prints as.
fn shown(text: &str) -> String {
    match text {
        "NA" | "Inf" | "-Inf" => text.to_string(),
        other => format_float(other.parse().unwrap()),
    }
}

fn literal(text: &str) -> String {
    match text {
        "Inf" => "1 / 0".to_string(),
        "-Inf" => "-1 / 0".to_string(),
        other => other.to_string(),
    }
}

/// The two reference files, as the validation record names them.
const PYTHON: &str = "maths.json";
const R: &str = "r/maths.json";

/// What the record says of a comparison of printed figures, which agree or do not.
const PRINTED: &str = "the values printed, at their seven digits";

const FUNCTIONS: [&str; 13] = [
    "exp", "log", "log2", "log10", "log1p", "expm1", "sin", "cos", "tan", "asin", "acos", "atan",
    "sqrt",
];

#[test]
fn every_function_prints_the_exact_reference_on_the_whole_grid() {
    let reference = reference("tests/reference/maths.json");
    let grid: Vec<&str> = reference["grid"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    for name in FUNCTIONS {
        let expected: Vec<&str> = reference["functions"][name]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        let expressions: Vec<String> = grid
            .iter()
            .map(|x| format!("{name}({})", literal(x)))
            .collect();
        let lines = printed(&expressions);
        for (i, x) in grid.iter().enumerate() {
            assert_eq!(lines[i], shown(expected[i]), "{name}({x})");
        }
        zeff_validation::check(name, PYTHON, "Python's grid").agreed(PRINTED, grid.len());
    }
    // `log` with a base against log2 and log10.
    for (base, name) in [("2", "log2"), ("10", "log10")] {
        let expected: Vec<&str> = reference["functions"][name]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        let expressions: Vec<String> = grid
            .iter()
            .map(|x| format!("log({}, base: {base})", literal(x)))
            .collect();
        let lines = printed(&expressions);
        for (i, x) in grid.iter().enumerate() {
            assert_eq!(lines[i], shown(expected[i]), "log({x}, base: {base})");
        }
        zeff_validation::check("log", PYTHON, "Python's grid").agreed(
            &format!(
                "log(x, base: {base}) printed, at its seven digits, against the file's {name}"
            ),
            grid.len(),
        );
    }
    let expressions: Vec<String> = reference["atan2"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            format!(
                "atan2({}, {})",
                literal(c[0].as_str().unwrap()),
                literal(c[1].as_str().unwrap())
            )
        })
        .collect();
    let lines = printed(&expressions);
    for (i, c) in reference["atan2"].as_array().unwrap().iter().enumerate() {
        assert_eq!(lines[i], shown(c[2].as_str().unwrap()), "{c}");
    }
    zeff_validation::check("atan2", PYTHON, "Python's pairs").agreed(PRINTED, lines.len());
}

#[test]
fn every_function_agrees_with_r_as_printed() {
    let r = reference("tests/reference/r/maths.json");
    let grid: Vec<&str> = r["grid"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    for name in FUNCTIONS {
        let expected: Vec<&str> = r["functions"][name]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        let expressions: Vec<String> = grid
            .iter()
            .map(|x| format!("{name}({})", literal(x)))
            .collect();
        let lines = printed(&expressions);
        for (i, x) in grid.iter().enumerate() {
            // R's values are stored with 15 digits and Zeff prints 7: a display tie could differ
            // in the last digit, so the comparison is numeric.
            let (a, b) = (parse(&lines[i]), parse(&shown(expected[i])));
            let close = match (a, b) {
                (None, None) => true,
                (Some(a), Some(b)) => a == b || (a - b).abs() <= 2e-6 * a.abs().max(b.abs()),
                _ => false,
            };
            assert!(close, "{name}({x}): Zeff {} R {}", lines[i], expected[i]);
        }
        zeff_validation::check(name, R, "R's grid").agreed(
            "the values printed, at their seven digits, a display tie apart at most",
            grid.len(),
        );
    }
}

fn parse(text: &str) -> Option<f64> {
    match text {
        "NA" => None,
        "Inf" => Some(f64::INFINITY),
        "-Inf" => Some(f64::NEG_INFINITY),
        other => other.parse().ok(),
    }
}

#[test]
fn scalars_and_the_edges_of_section_4_1() {
    let (code, stdout, stderr) = go(
        "exp(0)\nexp(1)\nexp(NA)\nlog(1)\nlog(E)\nlog(8, base: 2)\nlog(1000, base: 10)\nlog(81, base: 3)\nlog(NA)\nlog(2, base: NA)\n\
         log2(8)\nlog10(0.01)\nlog1p(0)\nlog1p(1e-10)\nexpm1(0)\nexpm1(1e-10)\n\
         sin(0)\ncos(0)\ntan(0)\nasin(1)\nacos(1)\natan(1)\natan2(1, 1)\natan2(0, -1)\natan2(0, 0)\natan2(NA, 1)\natan(1e300)\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        stdout,
        "1\n2.718282\nNA\n0\n1\n3\n3\n4\nNA\nNA\n\
         3\n-2\n0\n1e-10\n0\n1e-10\n\
         0\n1\n0\n1.570796\n0\n0.7853982\n0.7853982\n3.141593\n0\nNA\n1.570796\n"
    );
    assert_eq!(stderr, "");
    // The warnings of section 4.1 on scalars.
    let (code, stdout, stderr) = go(
        "log(0)\nlog(-1)\nlog(0, base: 0.5)\nlog(2, base: 1)\nlog(2, base: -2)\nlog2(0)\nlog10(-3)\nlog1p(-1)\nlog1p(-2)\n\
         let inf = 1 / 0\nsin(inf)\ncos(-inf)\ntan(inf)\nasin(2)\nacos(-1.5)\nexp(1000)\nexp(-1000)\natan(inf)\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        stdout,
        "-Inf\nNA\nInf\nNA\nNA\n-Inf\nNA\n-Inf\nNA\nNA\nNA\nNA\nNA\nNA\nInf\n0\n1.570796\n"
    );
    insta::assert_snapshot!("scalar_warnings", stderr);
}

#[test]
fn columns_apply_row_by_row_and_count_their_warnings() {
    let (code, stdout, stderr) = go(
        "let w = import(\"data/wages.csv\")\nlog(w[\"hours\"])\nexp(w[\"id\"] - 1)\natan2(w[\"wage\"], w[\"hours\"])\nlog(w[\"hours\"] - 35)\nlog(w[\"wage\"] - 23.4, base: 10)\nasin(w[\"id\"] - 2)\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        stdout,
        "Column<Float>: 3 values\n[1] 3.688879 3.555348       NA\n\
         Column<Float>: 3 values\n[1] 1.000000 2.718282 7.389056\n\
         Column<Float>: 3 values\n[1] 0.5293171 0.4973427        NA\n\
         Column<Float>: 3 values\n[1] 1.609438     -Inf       NA\n\
         Column<Float>: 3 values\n[1]      -Inf        NA 0.8920946\n\
         Column<Float>: 3 values\n[1] -1.570796  0.000000  1.570796\n"
    );
    insta::assert_snapshot!("column_warnings", without_format_notes(&stderr));
    let (code, stdout, stderr) = go(
        "let d = import(\"data/infinities.csv\")\nsin(d[\"plus\"])\nexp(d[\"minus\"])\natan(d[\"both\"])\nlog(d[\"nan_mixed\"])\n\
         let e = import(\"data/empty.csv\", types: {x: Float, y: Int})\nexp(e[\"x\"])\nlog(e[\"y\"])\n\
         let a = import(\"data/all_na.csv\", types: {x: Float, y: Int})\natan2(a[\"x\"], a[\"y\"])\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        stdout,
        "Column<Float>: 3 values\n[1] 0.8414710        NA 0.9092974\n\
         Column<Float>: 3 values\n[1] 2.718282 0.000000 7.389056\n\
         Column<Float>: 3 values\n[1]  0.7853982  1.5707963 -1.5707963\n\
         Column<Float>: 3 values\n[1] 0.4054651        NA        NA\n\
         Column<Float>: 0 values\n\
         Column<Float>: 0 values\n\
         Column<Float>: 3 values\n[1] NA NA NA\n"
    );
    assert_eq!(
        without_format_notes(&stderr),
        "note: 2 values of nan_mixed read as NA from NaN (line 1)\nwarning[W0205]: sin of an infinite value gave NA in 1 row (line 2)\n  = help: an angle must be finite. `where(is_finite(x))` keeps the rows that are\nnote: z read as Str: it holds no value in any row (line 9)\n"
    );
}

#[test]
fn the_wrong_kinds_of_argument_are_refused_before_the_run() {
    let mut all = String::new();
    for script in [
        "exp(\"a\")\n",
        "log(2, base: \"e\")\n",
        "atan2(1)\n",
        "sin(true)\n",
    ] {
        let (code, _, stderr) = go(script);
        assert_eq!(code, 1, "{script}");
        all.push_str(&stderr);
        all.push('\n');
    }
    insta::assert_snapshot!("wrong_arguments", all);
}

/// What each function does at its edges (section 4.1), asserted one by one and entered in the
/// validation record: the function, the case, the expression, what it prints, the message it
/// gives (its first line, or nothing where there must be none) and the outcome as the record
/// words it.
#[test]
fn the_edge_cases_one_by_one() {
    const QUIET: &str = "";
    const NA: &str = "NA, and no message";
    let cases = [
        ("exp", "a missing value", "exp(NA)", "NA", QUIET, NA),
        (
            "exp",
            "infinity",
            "exp(Inf)",
            "Inf",
            QUIET,
            "Inf, and no message",
        ),
        (
            "exp",
            "minus infinity",
            "exp(-Inf)",
            "0",
            QUIET,
            "0, and no message",
        ),
        (
            "exp",
            "an argument whose exponential is beyond the largest Float",
            "exp(1000)",
            "Inf",
            QUIET,
            "Inf, and no message",
        ),
        ("log", "a missing value", "log(NA)", "NA", QUIET, NA),
        (
            "log",
            "zero",
            "log(0)",
            "-Inf",
            "warning[W0204]: log of zero gave -Inf (line 1)",
            "-Inf with W0204: log of zero gave -Inf",
        ),
        (
            "log",
            "a negative number",
            "log(-1)",
            "NA",
            "warning[W0205]: log of a negative number gave NA (line 1)",
            "NA with W0205: log of a negative number gave NA",
        ),
        (
            "log",
            "infinity",
            "log(Inf)",
            "Inf",
            QUIET,
            "Inf, and no message",
        ),
        (
            "log",
            "a base of 1",
            "log(2, base: 1)",
            "NA",
            "warning[W0205]: log to a base that is not positive or is 1 gave NA (line 1)",
            "NA with W0205: log to a base that is not positive or is 1 gave NA",
        ),
        ("log2", "a missing value", "log2(NA)", "NA", QUIET, NA),
        (
            "log2",
            "zero",
            "log2(0)",
            "-Inf",
            "warning[W0204]: log2 of zero gave -Inf (line 1)",
            "-Inf with W0204: log2 of zero gave -Inf",
        ),
        (
            "log2",
            "a negative number",
            "log2(-1)",
            "NA",
            "warning[W0205]: log2 of a negative number gave NA (line 1)",
            "NA with W0205: log2 of a negative number gave NA",
        ),
        ("log10", "a missing value", "log10(NA)", "NA", QUIET, NA),
        (
            "log10",
            "zero",
            "log10(0)",
            "-Inf",
            "warning[W0204]: log10 of zero gave -Inf (line 1)",
            "-Inf with W0204: log10 of zero gave -Inf",
        ),
        (
            "log10",
            "a negative number",
            "log10(-3)",
            "NA",
            "warning[W0205]: log10 of a negative number gave NA (line 1)",
            "NA with W0205: log10 of a negative number gave NA",
        ),
        ("log1p", "a missing value", "log1p(NA)", "NA", QUIET, NA),
        (
            "log1p",
            "minus one",
            "log1p(-1)",
            "-Inf",
            "warning[W0204]: log1p of -1 gave -Inf (line 1)",
            "-Inf with W0204: log1p of -1 gave -Inf",
        ),
        (
            "log1p",
            "a number below minus one",
            "log1p(-2)",
            "NA",
            "warning[W0205]: log1p below -1 gave NA (line 1)",
            "NA with W0205: log1p below -1 gave NA",
        ),
        ("expm1", "a missing value", "expm1(NA)", "NA", QUIET, NA),
        (
            "expm1",
            "infinity",
            "expm1(Inf)",
            "Inf",
            QUIET,
            "Inf, and no message",
        ),
        (
            "expm1",
            "minus infinity",
            "expm1(-Inf)",
            "-1",
            QUIET,
            "-1, and no message",
        ),
        ("sin", "a missing value", "sin(NA)", "NA", QUIET, NA),
        (
            "sin",
            "infinity",
            "sin(Inf)",
            "NA",
            "warning[W0205]: sin of an infinite value gave NA (line 1)",
            "NA with W0205: sin of an infinite value gave NA",
        ),
        ("cos", "a missing value", "cos(NA)", "NA", QUIET, NA),
        (
            "cos",
            "minus infinity",
            "cos(-Inf)",
            "NA",
            "warning[W0205]: cos of an infinite value gave NA (line 1)",
            "NA with W0205: cos of an infinite value gave NA",
        ),
        ("tan", "a missing value", "tan(NA)", "NA", QUIET, NA),
        (
            "tan",
            "infinity",
            "tan(Inf)",
            "NA",
            "warning[W0205]: tan of an infinite value gave NA (line 1)",
            "NA with W0205: tan of an infinite value gave NA",
        ),
        ("asin", "a missing value", "asin(NA)", "NA", QUIET, NA),
        (
            "asin",
            "an argument above 1",
            "asin(2)",
            "NA",
            "warning[W0205]: asin outside [-1, 1] gave NA (line 1)",
            "NA with W0205: asin outside [-1, 1] gave NA",
        ),
        ("acos", "a missing value", "acos(NA)", "NA", QUIET, NA),
        (
            "acos",
            "an argument below -1",
            "acos(-1.5)",
            "NA",
            "warning[W0205]: acos outside [-1, 1] gave NA (line 1)",
            "NA with W0205: acos outside [-1, 1] gave NA",
        ),
        ("atan", "a missing value", "atan(NA)", "NA", QUIET, NA),
        (
            "atan",
            "infinity",
            "atan(Inf)",
            "1.570796",
            QUIET,
            "a quarter turn, 1.570796, and no message",
        ),
        (
            "atan",
            "minus infinity",
            "atan(-Inf)",
            "-1.570796",
            QUIET,
            "a quarter turn back, -1.570796, and no message",
        ),
        ("atan2", "a missing value", "atan2(NA, 1)", "NA", QUIET, NA),
        (
            "atan2",
            "both arguments zero",
            "atan2(0, 0)",
            "0",
            QUIET,
            "0, and no message",
        ),
        (
            "atan2",
            "both arguments infinite",
            "atan2(Inf, Inf)",
            "0.7853982",
            QUIET,
            "an eighth of a turn, 0.7853982, and no message",
        ),
    ];
    for (function, case, expression, prints, message, outcome) in cases {
        let (code, stdout, stderr) = go(&format!("print({expression})\n"));
        assert_eq!(code, 0, "{expression}: {stderr}");
        assert_eq!(stdout, format!("{prints}\n"), "{expression}");
        if message.is_empty() {
            assert_eq!(stderr, "", "{expression}");
        } else {
            assert!(stderr.starts_with(message), "{expression}: {stderr}");
        }
        zeff_validation::check(function, PYTHON, "edge cases").edge(case, outcome);
    }
}

fn finite() -> impl Strategy<Value = f64> {
    prop_oneof![-50.0..50.0f64, -1e-6..1e-6f64, 1e-3..1e6f64, -1e6..-1e-3f64]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(12)))]

    #[test]
    fn the_identities_hold(xs in prop::collection::vec(finite(), 1..8)) {
        let mut expressions = Vec::new();
        for x in &xs {
            let lit = format!("({x:?})");
            let ax = format!("abs({lit})");
            expressions.push(format!("abs(sin({lit}) ^ 2 + cos({lit}) ^ 2 - 1) <= 1e-12"));
            expressions.push(format!("abs(tan({lit}) - sin({lit}) / cos({lit})) <= 1e-9 * (1 + abs(tan({lit})))"));
            expressions.push(format!("abs(exp(log({ax} + 1)) - ({ax} + 1)) <= 1e-12 * ({ax} + 1)"));
            expressions.push(format!("abs(log({ax} + 1, base: 2) - log2({ax} + 1)) <= 1e-12 * (1 + abs(log2({ax} + 1)))"));
            expressions.push(format!("abs(log10({ax} + 1) - log({ax} + 1) / log(10)) <= 1e-12 * (1 + abs(log10({ax} + 1)))"));
            expressions.push(format!("abs(expm1(log1p({lit} / 1e7)) - {lit} / 1e7) <= 1e-20 + 1e-15 * abs({lit})"));
            expressions.push(format!("abs(atan(tan(atan({lit}))) - atan({lit})) <= 1e-12"));
            expressions.push(format!("abs(asin(sin(atan({lit}) / 2)) - atan({lit}) / 2) <= 1e-12"));
            // acos near 1 is ill-conditioned (a 1e-8 angle has a cosine that rounds to 1), so the
            // angle is kept in (0.5, 2.1).
            expressions.push(format!("abs(acos(cos(abs(atan({lit})) + 0.5)) - (abs(atan({lit})) + 0.5)) <= 1e-12"));
            expressions.push(format!("abs(atan2({lit}, 1) - atan({lit})) <= 1e-15"));
            expressions.push(format!("abs(atan2({lit}, -1) - atan2(-{lit}, -1) * sign(-{lit}) * sign({lit})) <= 1e-15 || {lit} == 0"));
        }
        let lines = printed(&expressions);
        for (expression, line) in expressions.iter().zip(&lines) {
            prop_assert_eq!(line, "true", "{}", expression);
        }
    }
}
