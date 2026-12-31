//! The reducers of step 17 (Language Reference, sections 3.7, 4.1, 6 and 10.2): `variance`,
//! `median`, `quantile`, `min`, `max`, `sum`, `n`, `n_distinct`, and `by:` and `weights:` on every
//! statistic, through the engine. The references are R's `tests/reference/r/descriptive.json`
//! (the nine quantile types, the weighted statistics) and Python's exact `descriptive.json`.

use proptest::prelude::*;
use serde_json::Value as Json;
use zeff_core::display::format_float;
use zeff_testkit::{Expected, root, run, run_with};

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

fn number(json: &Json) -> f64 {
    match json.as_str().unwrap() {
        "NA" => f64::NAN,
        "Inf" => f64::INFINITY,
        "-Inf" => f64::NEG_INFINITY,
        other => other.parse().unwrap(),
    }
}

/// A printed Float compared with a reference at the seven digits printed.
fn assert_printed(what: &str, printed: &str, expected: f64) {
    let want = format_float(expected);
    if printed == want {
        return;
    }
    let got: f64 = printed.parse().unwrap_or(f64::NAN);
    assert!(
        (got - expected).abs() <= 2e-6 * expected.abs().max(1e-300),
        "{what}: printed {printed}, reference {expected}"
    );
}

// ----- the validation record -----

/// The name the validation record gives a statistic: `min`, `max` and `quantile` are each two
/// functions, and the one of a frame is written with what it is called on.
fn recorded(statistic: &str) -> String {
    match statistic {
        "min" | "max" | "quantile" => format!("{statistic} of a frame"),
        other => other.to_string(),
    }
}

/// Enters in the validation record the printed figures a test has just held to a reference
/// with `assert_printed`: one line for each function, with the number of its figures. A printed
/// figure agrees or does not, so these measure no deviation; the test of the statistics in
/// full, below, does. The function is the word before the bracket of each description
/// (`frequency variance(wage)` is of `variance`).
fn record_printed(reference: &str, dataset: &str, expected: &[(String, f64)]) {
    let mut figures: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for (what, _) in expected {
        let call = what.split('(').next().unwrap();
        *figures
            .entry(recorded(call.rsplit(' ').next().unwrap()))
            .or_default() += 1;
    }
    for (function, count) in figures {
        zeff_validation::check(&function, reference, dataset)
            .agreed("the figures printed, at their seven digits", count);
    }
}

/// A value a script printed in full with `print(to(x, Str))`, the shortest text that reads
/// back to the same number; `NA` reads as a NaN, which the record takes for a missing value.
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

/// One question of a test of values in full: the function as the record names it, what is
/// asked, the expression that answers it on the frame `d`, the reference's value and the
/// relative tolerance it is held to.
struct Asked {
    function: String,
    what: String,
    expression: String,
    want: f64,
    relative: f64,
}

impl Asked {
    fn new(statistic: &str, what: String, expression: String, want: f64, relative: f64) -> Asked {
        Asked {
            function: recorded(statistic),
            what,
            expression,
            want,
            relative,
        }
    }
}

/// Loads a frame as `d`, prints every expression in full, and holds each value to the
/// reference within its tolerance, entering it in the validation record with the deviation
/// measured.
fn hold_in_full(
    files: &[(&str, &[u8])],
    load: &str,
    reference: &str,
    dataset: &str,
    asked: &[Asked],
) {
    let mut script = format!("let d = {load}\n");
    for a in asked {
        script.push_str(&format!("print(to({}, Str))\n", a.expression));
    }
    let outcome = run_with(files, &script);
    assert_eq!(
        outcome.exit_code, 0,
        "{dataset}:\n{script}\n{}",
        outcome.output.stderr
    );
    let lines: Vec<&str> = outcome.output.stdout.lines().collect();
    assert_eq!(
        lines.len(),
        asked.len(),
        "{dataset}: {}",
        outcome.output.stdout
    );
    for (line, a) in lines.iter().zip(asked) {
        zeff_validation::check(&a.function, reference, dataset).close(
            &a.what,
            in_full(line),
            a.want,
            a.relative,
            0.0,
        );
    }
}

// ----- the references -----

#[test]
fn the_statistics_agree_with_r_on_the_large_file() {
    let r = reference("tests/reference/r/descriptive.json");
    let columns = &r["datasets"]["wages_large"]["columns"];
    let mut script = String::from("let d = import(\"data/wages_large.csv\")\n");
    let mut expected: Vec<(String, f64)> = Vec::new();
    for var in ["wage", "hours", "educ"] {
        let stats = &columns[var];
        for stat in ["mean", "sd", "variance", "median", "min", "max", "sum"] {
            script.push_str(&format!("d.{stat}({var})\n"));
            expected.push((format!("{stat}({var})"), number(&stats[stat])));
        }
        let probs: Vec<f64> = stats["quantiles"]["probs"]
            .as_array()
            .unwrap()
            .iter()
            .map(number)
            .collect();
        for kind in 1..=9 {
            let values = stats["quantiles"][format!("type{kind}")]
                .as_array()
                .unwrap();
            for (p, want) in probs.iter().zip(values) {
                script.push_str(&format!("d.quantile({var}, p: {p:?}, type: {kind})\n"));
                expected.push((format!("quantile({var}, {p}, type {kind})"), number(want)));
            }
        }
    }
    let (code, stdout, stderr) = go(&script);
    assert_eq!(code, 0, "{stderr}");
    let spread = zeff_testkit::spread(&stdout);
    let lines: Vec<&str> = spread.iter().map(String::as_str).collect();
    assert_eq!(lines.len(), expected.len());
    for (line, (what, want)) in lines.iter().zip(&expected) {
        assert_printed(what, line, *want);
    }
    record_printed("r/descriptive.json", "wages_large", &expected);
    // Counts: n_distinct and the rows.
    let (code, stdout, stderr) = go(
        "let d = import(\"data/wages_large.csv\")\nn_distinct(d[\"region\"])\nn_distinct(d[\"hours\"])\nd.add(k = n(), r = n_distinct(region))[\"k\"]\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.starts_with("5\n"), "{stdout}");
    assert!(
        stdout.contains("\nColumn<Int>: 1,200 values\n  [1] 1200 1200 "),
        "{stdout}"
    );
}

#[test]
fn the_weighted_statistics_agree_with_r() {
    let r = reference("tests/reference/r/descriptive.json");
    let weighted = &r["datasets"]["wages_large"]["weighted"];
    let mut script = String::from("let d = import(\"data/wages_large.csv\")\n");
    let mut expected: Vec<(String, f64)> = Vec::new();
    for var in ["wage", "hours"] {
        let w = &weighted[var];
        for (call, key) in [
            ("mean", "mean"),
            ("variance", "variance_analytic"),
            ("sd", "sd_analytic"),
            ("sum", "sum_analytic"),
        ] {
            script.push_str(&format!(
                "d.{call}({var}, weights: educ, weight_type: analytic)\n"
            ));
            expected.push((format!("analytic {call}({var})"), number(&w[key])));
        }
        for (call, key) in [
            ("mean", "mean"),
            ("variance", "variance_frequency"),
            ("sd", "sd_frequency"),
            ("sum", "sum_frequency"),
            ("median", "median"),
        ] {
            script.push_str(&format!(
                "d.{call}({var}, weights: educ, weight_type: frequency)\n"
            ));
            expected.push((format!("frequency {call}({var})"), number(&w[key])));
        }
        script.push_str(&format!(
            "d.sum({var}, weights: educ)\nd.mean({var}, weights: educ)\n"
        ));
        expected.push((format!("sampling sum({var})"), number(&w["sum_frequency"])));
        expected.push((format!("sampling mean({var})"), number(&w["mean"])));
        let probs: Vec<f64> = w["quantiles"]["probs"]
            .as_array()
            .unwrap()
            .iter()
            .map(number)
            .collect();
        for (p, want) in probs
            .iter()
            .zip(w["quantiles"]["values"].as_array().unwrap())
        {
            script.push_str(&format!("d.quantile({var}, p: {p:?}, weights: educ)\n"));
            expected.push((format!("weighted quantile({var}, {p})"), number(want)));
        }
    }
    let (code, stdout, stderr) = go(&script);
    assert_eq!(code, 0, "{stderr}");
    let spread = zeff_testkit::spread(&stdout);
    let lines: Vec<&str> = spread.iter().map(String::as_str).collect();
    assert_eq!(lines.len(), expected.len(), "{stdout}");
    for (line, (what, want)) in lines.iter().zip(&expected) {
        assert_printed(what, line, *want);
    }
    record_printed(
        "r/descriptive.json",
        "wages_large, weighted by educ",
        &expected,
    );
}

#[test]
fn the_exact_python_reference_on_the_descriptive_datasets() {
    let p = reference("tests/reference/descriptive.json");
    for (name, dataset) in p["datasets"].as_object().unwrap() {
        let csv = std::fs::read(root().join(format!("tests/reference/data/{name}.csv"))).unwrap();
        let outcome = run_with(
            &[("data/x.csv", &csv)],
            "let d = import(\"data/x.csv\")\nd.sum(x)\nd.mean(x)\nd.variance(x)\nd.sd(x)\n",
        );
        assert_eq!(outcome.exit_code, 0, "{name}: {}", outcome.output.stderr);
        let lines: Vec<&str> = outcome.output.stdout.lines().collect();
        for (line, key) in lines.iter().zip(["sum", "mean", "variance", "sd"]) {
            let want = dataset[key].as_str().unwrap();
            if want == "NA" {
                assert_eq!(*line, "NA", "{name}: {key}");
            } else {
                assert_printed(&format!("{name}: {key}"), line, want.parse().unwrap());
            }
            zeff_validation::check(key, "descriptive.json", name)
                .agreed("the figure printed, at its seven digits", 1);
        }
    }
}

/// The statistics in full against both references (release 0.10.0, step 45). The tests above
/// hold what a script prints, seven digits, which agrees or does not and measures nothing. Here
/// each value is printed in full with `to(x, Str)` and held to the reference within a relative
/// 1e-12, so that the validation record has a deviation for every statistic: R's file on its
/// six datasets (the nine quantile types and the weighted statistics among them), where the
/// figures have fifteen digits, and Python's exact file on its five.
#[test]
fn the_statistics_in_full_are_within_1e_12_of_both_references() {
    let r = reference("tests/reference/r/descriptive.json");
    for (name, dataset) in r["datasets"].as_object().unwrap() {
        let csv = std::fs::read(root().join(dataset["file"].as_str().unwrap())).unwrap();
        let files: &[(&str, &[u8])] = &[("data/x.csv", &csv)];
        let mut asked = Vec::new();
        for (var, stats) in dataset["columns"].as_object().unwrap() {
            for stat in ["mean", "sd", "variance", "median", "sum"] {
                asked.push(Asked::new(
                    stat,
                    format!("{stat}({var})"),
                    format!("d.{stat}({var})"),
                    number(&stats[stat]),
                    1e-12,
                ));
            }
            // The smallest and the largest value are values of the data, held exactly. R's
            // file keeps fifteen digits and the values of `offset` and `wide` have more, so
            // there a difference would be the file's rounding and not the engine's: those two
            // are held exactly against Python's file in the next test, as `magnitudes`.
            if !["offset", "wide"].contains(&name.as_str()) {
                for stat in ["min", "max"] {
                    asked.push(Asked::new(
                        stat,
                        format!("{stat}({var})"),
                        format!("d.{stat}({var})"),
                        number(&stats[stat]),
                        0.0,
                    ));
                }
            }
            let probs: Vec<f64> = stats["quantiles"]["probs"]
                .as_array()
                .unwrap()
                .iter()
                .map(number)
                .collect();
            for kind in 1..=9 {
                let values = stats["quantiles"][format!("type{kind}")]
                    .as_array()
                    .unwrap();
                for (p, want) in probs.iter().zip(values) {
                    asked.push(Asked::new(
                        "quantile",
                        format!("quantile({var}, {p}, type {kind})"),
                        format!("d.quantile({var}, p: {p:?}, type: {kind})"),
                        number(want),
                        1e-12,
                    ));
                }
            }
            // The counts are whole numbers the file holds, so they are held exactly. R counts
            // the values present, and so both are asked of the rows that have one: `n()` counts
            // rows whatever they hold, and `n_distinct` takes `NA` for a value of its own.
            let present = format!("d.where(!is_missing({var}))");
            asked.push(Asked::new(
                "n",
                format!("n(), of the rows where {var} is present"),
                format!("{present}.aggregate(k = n())[\"k\"][1]"),
                stats["n"].as_u64().unwrap() as f64,
                0.0,
            ));
            asked.push(Asked::new(
                "n_distinct",
                format!("n_distinct({var}), of the values present"),
                format!("n_distinct({present}[\"{var}\"])"),
                stats["n_distinct"].as_u64().unwrap() as f64,
                0.0,
            ));
        }
        hold_in_full(
            files,
            "import(\"data/x.csv\")",
            "r/descriptive.json",
            name,
            &asked,
        );
        let Some(weighted) = dataset.get("weighted") else {
            continue;
        };
        let mut asked = Vec::new();
        for var in ["wage", "hours"] {
            let w = &weighted[var];
            for (kind, stat, key) in [
                ("analytic", "mean", "mean"),
                ("analytic", "variance", "variance_analytic"),
                ("analytic", "sd", "sd_analytic"),
                ("analytic", "sum", "sum_analytic"),
                ("frequency", "mean", "mean"),
                ("frequency", "variance", "variance_frequency"),
                ("frequency", "sd", "sd_frequency"),
                ("frequency", "sum", "sum_frequency"),
                ("frequency", "median", "median"),
                ("sampling", "sum", "sum_frequency"),
                ("sampling", "mean", "mean"),
            ] {
                asked.push(Asked::new(
                    stat,
                    format!("{kind} {stat}({var})"),
                    format!("d.{stat}({var}, weights: educ, weight_type: {kind})"),
                    number(&w[key]),
                    1e-12,
                ));
            }
            let probs: Vec<f64> = w["quantiles"]["probs"]
                .as_array()
                .unwrap()
                .iter()
                .map(number)
                .collect();
            for (p, want) in probs
                .iter()
                .zip(w["quantiles"]["values"].as_array().unwrap())
            {
                asked.push(Asked::new(
                    "quantile",
                    format!("weighted quantile({var}, {p})"),
                    format!("d.quantile({var}, p: {p:?}, weights: educ)"),
                    number(want),
                    1e-12,
                ));
            }
        }
        hold_in_full(
            files,
            "import(\"data/x.csv\")",
            "r/descriptive.json",
            &format!("{name}, weighted by educ"),
            &asked,
        );
    }
    let p = reference("tests/reference/descriptive.json");
    for (name, dataset) in p["datasets"].as_object().unwrap() {
        let csv = std::fs::read(root().join(format!("tests/reference/data/{name}.csv"))).unwrap();
        let asked: Vec<Asked> = ["sum", "mean", "variance", "sd"]
            .iter()
            .map(|stat| {
                Asked::new(
                    stat,
                    format!("{stat}(x)"),
                    format!("d.{stat}(x)"),
                    in_full(dataset[*stat].as_str().unwrap()),
                    1e-12,
                )
            })
            .collect();
        hold_in_full(
            &[("data/x.csv", &csv)],
            "import(\"data/x.csv\")",
            "descriptive.json",
            name,
            &asked,
        );
    }
}

/// `min`, `max` and `n()` against the exact reference of every dataset, the edge cases among
/// them: the smallest and the largest value are values of the data and the rows are counted,
/// so each is the reference's number itself, a deviation of nought.
#[test]
fn min_max_and_the_rows_are_the_exact_reference_s_on_every_dataset() {
    let reference = zeff_testkit::reference();
    assert!(reference.datasets.len() >= 10);
    for (name, dataset) in &reference.datasets {
        let mut asked = vec![Asked::new(
            "n",
            "n(), the rows of the frame".to_string(),
            "d.aggregate(k = n())[\"k\"][1]".to_string(),
            dataset.rows as f64,
            0.0,
        )];
        // A column with no value is text to the reader; the reference knows it as numeric.
        let mut types = Vec::new();
        for (column, stats) in &dataset.columns {
            let Some(written) = zeff_testkit::in_code(column) else {
                continue;
            };
            if stats.n == 0 {
                types.push(format!("{written}: Float"));
            }
            for (stat, expected) in [("min", &stats.min), ("max", &stats.max)] {
                let want = match expected {
                    Expected::Nothing | Expected::Na => f64::NAN,
                    Expected::Inf => f64::INFINITY,
                    Expected::NegInf => f64::NEG_INFINITY,
                    Expected::Number(x) => *x,
                };
                asked.push(Asked::new(
                    stat,
                    format!("{stat}({column})"),
                    format!("d.{stat}({written})"),
                    want,
                    0.0,
                ));
            }
        }
        let options = if types.is_empty() {
            String::new()
        } else {
            format!(", types: {{{}}}", types.join(", "))
        };
        hold_in_full(
            &[],
            &dataset.import_call(&options),
            "functions.json",
            name,
            &asked,
        );
    }
}

// ----- groups and the reducers inside add -----

#[test]
fn by_gives_a_table_in_key_order_with_na_last() {
    let csv = "g,x,w\na,1,1\nb,10,2\na,3,1\n,7,1\nb,20,2\na,,1\n";
    let outcome = run_with(
        &[("data/g.csv", csv.as_bytes())],
        "let d = import(\"data/g.csv\")\nd.mean(x, by: g)\nd.sum(x, by: g)\nd.n_rows()\nd.quantile(x, p: [0.5, 1], by: g)\nd.summary(x, by: g, stats: [n, mean])\nd.mean(x, by: g, weights: w)\n",
    );
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    insta::assert_snapshot!("by_tables", outcome.output.stdout);
    assert_eq!(
        without_format_notes(&outcome.output.stderr),
        "warning[W0201]: 1 row with NA in x was skipped (line 2)\nwarning[W0201]: 1 row with NA in x was skipped (line 3)\nwarning[W0201]: 1 row with NA in x was skipped (line 5)\nwarning[W0201]: 1 row with NA in x was skipped (line 6)\nwarning[W0201]: 1 row with NA in x was skipped (line 7)\n"
    );
}

#[test]
fn reducers_inside_add_work_per_group() {
    let csv = "g,x\na,1\nb,10\na,3\nb,20\na,2\n";
    let outcome = run_with(
        &[("data/g.csv", csv.as_bytes())],
        "let d = import(\"data/g.csv\")\nd.add(dev = x - mean(x), by: g)[\"dev\"]\nd.add(share = x / sum(x), rows = n(), kinds = n_distinct(g), by: g)\nd.add(m = mean(x), big = x > median(x))[\"big\"]\nd.add(x = x - mean(x), by: g)[\"x\"]\nd.add(top = max(x), by: g)[\"top\"]\n",
    );
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert_eq!(
        outcome.output.stdout,
        "Column<Float>: 5 values\n[1] -1 -5  1  5  0\nframe: 5 rows × 5 variables\n\n      g    x       share   rows   kinds\n  1   a    1   0.1666667      3       1\n  2   b   10   0.3333333      2       1\n  3   a    3         0.5      3       1\n  4   b   20   0.6666667      2       1\n  5   a    2   0.3333333      3       1\n\
         Column<Bool>: 5 values\n[1] false  true   false  true   false\n\
         Column<Float>: 5 values\n[1] -1 -5  1  5  0\n\
         Column<Int>: 5 values\n[1]  3 20  3 20  3\n"
    );
    assert_eq!(
        without_format_notes(&outcome.output.stderr),
        "note: `x` replaced the variable of that name (line 5)\n"
    );
}

#[test]
fn describe_by_group_lists_each_group_s_variables() {
    let csv = "g,x\na,1\nb,\na,3\n";
    let outcome = run_with(
        &[("data/g.csv", csv.as_bytes())],
        "let d = import(\"data/g.csv\")\nd.describe(by: g)\n",
    );
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert_eq!(
        outcome.output.stdout,
        "d: 3 rows × 2 variables, by g\n\n  g   variable   type   non-missing   missing   example\n  a   g          Str              2         0   a\n  a   x          Int              2         0   1\n  b   g          Str              1         0   b\n  b   x          Int              0         1   NA\n"
    );
}

// ----- the rules of section 3.7 and 4.1 -----

#[test]
fn int_stays_int_bool_counts_true_and_all_missing_is_na() {
    let (code, stdout, stderr) = go(
        "let w = import(\"data/wages.csv\")\nw.sum(hours) + 1\nw.min(hours)\nw.max(id) + 9223372036854775000\nw.sum(wage)\n\
         let b = import(\"data/one_row.csv\")\nb.sum(flag)\nb.mean(flag)\n\
         let a = import(\"data/all_na.csv\", types: {x: Float, y: Int})\na.sum(x)\na.median(y)\na.min(x)\n\
         let e = import(\"data/empty.csv\", types: {x: Float, y: Int})\ne.sum(x)\ne.variance(y)\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        stdout,
        "76\n35\n9223372036854775003\n73.6\n1\n1\nNA\nNA\nNA\nNA\nNA\n"
    );
    insta::assert_snapshot!("reducer_warnings", without_format_notes(&stderr));
    let (code, _, stderr) =
        go("let w = import(\"data/wages.csv\")\nw.add(big = 4611686018427387904).sum(big)\n");
    assert_eq!(code, 1);
    assert!(
        stderr.contains("error[Z0211]: Int overflow: the sum of big does not fit in 64 bits"),
        "{stderr}"
    );
    zeff_validation::check("sum", "functions.json", "edge cases").edge(
        "a sum of Ints beyond 64 bits",
        "refused, Z0211: Int overflow, the sum does not fit in 64 bits",
    );
}

/// What each reducer does on the edge-case datasets, asserted one by one and entered in the
/// validation record: the value printed, the warning with its code where there is one and no
/// warning where there is none, and the refusal of a text variable.
#[test]
fn the_edge_cases_of_the_reducers() {
    const ALL_NA: &str = "import(\"data/all_na.csv\", types: {x: Float, y: Int})";
    const EMPTY: &str = "import(\"data/empty.csv\", types: {x: Float, y: Int})";
    const ONE_ROW: &str = "import(\"data/one_row.csv\")";
    const CONSTANT: &str = "import(\"data/zero_variance.csv\")";
    const INFINITE: &str = "import(\"data/infinities.csv\")";
    const EVERY_NA: &str = "warning[W0201]: all 3 rows have NA in x: the result is NA";
    const NO_VALUES: &str = "warning[W0201]: x has no values: the result is NA";
    let rows = "print(d.aggregate(k = n())[\"k\"][1])";
    // The statistic, the dataset, the case, the frame, the statement, what it prints, the
    // warning (or none) and the outcome as the record words it.
    let cases = [
        (
            "variance",
            "one_row",
            "one row",
            ONE_ROW,
            "d.variance(x)",
            "NA",
            "warning[W0205]: variance needs at least two values, but x has one",
            "NA with W0205: variance needs at least two values",
        ),
        (
            "variance",
            "zero_variance",
            "no variation",
            CONSTANT,
            "d.variance(constant)",
            "0",
            "",
            "0, and no warning",
        ),
        (
            "variance",
            "all_na",
            "every value missing",
            ALL_NA,
            "d.variance(x)",
            "NA",
            EVERY_NA,
            "NA with W0201: all 3 rows have NA",
        ),
        (
            "variance",
            "empty",
            "an empty frame",
            EMPTY,
            "d.variance(x)",
            "NA",
            NO_VALUES,
            "NA with W0201: no values",
        ),
        (
            "variance",
            "infinities",
            "an infinite value",
            INFINITE,
            "d.variance(plus)",
            "NA",
            "warning[W0205]: plus holds an infinite value, so its variance is NA",
            "NA with W0205: an infinite value",
        ),
        (
            "median",
            "one_row",
            "one row",
            ONE_ROW,
            "d.median(x)",
            "42",
            "",
            "the value itself",
        ),
        (
            "median",
            "zero_variance",
            "no variation",
            CONSTANT,
            "d.median(constant)",
            "3.25",
            "",
            "the constant",
        ),
        (
            "median",
            "all_na",
            "every value missing",
            ALL_NA,
            "d.median(x)",
            "NA",
            EVERY_NA,
            "NA with W0201: all 3 rows have NA",
        ),
        (
            "median",
            "empty",
            "an empty frame",
            EMPTY,
            "d.median(x)",
            "NA",
            NO_VALUES,
            "NA with W0201: no values",
        ),
        (
            "quantile",
            "one_row",
            "one row",
            ONE_ROW,
            "d.quantile(x, p: 0.9)",
            "42",
            "",
            "the value itself, whatever p",
        ),
        (
            "quantile",
            "zero_variance",
            "no variation",
            CONSTANT,
            "d.quantile(constant, p: 0.25)",
            "3.25",
            "",
            "the constant, whatever p",
        ),
        (
            "quantile",
            "all_na",
            "every value missing",
            ALL_NA,
            "d.quantile(x, p: 0.5)",
            "NA",
            EVERY_NA,
            "NA with W0201: all 3 rows have NA",
        ),
        (
            "quantile",
            "empty",
            "an empty frame",
            EMPTY,
            "d.quantile(x, p: 0.5)",
            "NA",
            NO_VALUES,
            "NA with W0201: no values",
        ),
        (
            "min",
            "one_row",
            "one row",
            ONE_ROW,
            "d.min(x)",
            "42",
            "",
            "the value itself",
        ),
        (
            "min",
            "all_na",
            "every value missing",
            ALL_NA,
            "d.min(x)",
            "NA",
            EVERY_NA,
            "NA with W0201: all 3 rows have NA",
        ),
        (
            "min",
            "empty",
            "an empty frame",
            EMPTY,
            "d.min(x)",
            "NA",
            NO_VALUES,
            "NA with W0201: no values",
        ),
        (
            "min",
            "infinities",
            "an infinite value",
            INFINITE,
            "d.min(minus)",
            "-Inf",
            "",
            "-Inf, and no warning",
        ),
        (
            "max",
            "one_row",
            "one row",
            ONE_ROW,
            "d.max(x)",
            "42",
            "",
            "the value itself",
        ),
        (
            "max",
            "all_na",
            "every value missing",
            ALL_NA,
            "d.max(x)",
            "NA",
            EVERY_NA,
            "NA with W0201: all 3 rows have NA",
        ),
        (
            "max",
            "empty",
            "an empty frame",
            EMPTY,
            "d.max(x)",
            "NA",
            NO_VALUES,
            "NA with W0201: no values",
        ),
        (
            "max",
            "infinities",
            "an infinite value",
            INFINITE,
            "d.max(plus)",
            "Inf",
            "",
            "Inf, and no warning",
        ),
        (
            "sum",
            "one_row",
            "one row",
            ONE_ROW,
            "d.sum(x)",
            "42",
            "",
            "the value itself",
        ),
        (
            "sum",
            "all_na",
            "every value missing",
            ALL_NA,
            "d.sum(x)",
            "NA",
            EVERY_NA,
            "NA with W0201: all 3 rows have NA",
        ),
        (
            "sum",
            "empty",
            "an empty frame",
            EMPTY,
            "d.sum(x)",
            "NA",
            NO_VALUES,
            "NA with W0201: no values",
        ),
        (
            "sum",
            "infinities",
            "Inf and -Inf together",
            INFINITE,
            "d.sum(both)",
            "NA",
            "warning[W0205]: both holds both Inf and -Inf, so its sum is NA",
            "NA with W0205: both Inf and -Inf",
        ),
        (
            "sum",
            "infinities",
            "an infinite value",
            INFINITE,
            "d.sum(plus)",
            "Inf",
            "",
            "Inf, and no warning",
        ),
        ("n", "empty", "an empty frame", EMPTY, rows, "0", "", "0"),
        (
            "n",
            "all_na",
            "every value missing",
            ALL_NA,
            rows,
            "3",
            "",
            "the rows are counted whatever they hold: 3",
        ),
        ("n", "one_row", "one row", ONE_ROW, rows, "1", "", "1"),
        (
            "n_distinct",
            "all_na",
            "every value missing",
            ALL_NA,
            "n_distinct(d[\"x\"])",
            "1",
            "",
            "1: NA counts as one value",
        ),
        (
            "n_distinct",
            "empty",
            "an empty frame",
            EMPTY,
            "n_distinct(d[\"x\"])",
            "0",
            "",
            "0",
        ),
        (
            "n_distinct",
            "one_row",
            "one row",
            ONE_ROW,
            "n_distinct(d[\"x\"])",
            "1",
            "",
            "1",
        ),
        (
            "n_distinct",
            "zero_variance",
            "no variation",
            CONSTANT,
            "n_distinct(d[\"constant\"])",
            "1",
            "",
            "1",
        ),
        (
            "n_distinct",
            "zero_variance",
            "a constant with one value missing",
            CONSTANT,
            "n_distinct(d[\"constant_with_na\"])",
            "2",
            "",
            "2: the constant, and NA",
        ),
    ];
    for (statistic, dataset, case, frame, statement, printed, warning, outcome) in cases {
        let (code, stdout, stderr) = go(&format!("let d = {frame}\n{statement}\n"));
        assert_eq!(code, 0, "{statement} on {dataset}: {stderr}");
        assert_eq!(stdout, format!("{printed}\n"), "{statement} on {dataset}");
        if warning.is_empty() {
            assert!(
                !stderr.contains("warning["),
                "{statement} on {dataset}: {stderr}"
            );
        } else {
            assert!(
                stderr.contains(warning),
                "{statement} on {dataset}: {stderr}"
            );
        }
        zeff_validation::check(&recorded(statistic), "functions.json", dataset).edge(case, outcome);
    }
    // A text variable is refused by each statistic of numbers, and counted by `n_distinct`.
    for (statistic, call, needs) in [
        ("variance", "w.variance(name)", "a Bool, Int or Float"),
        ("median", "w.median(name)", "a Bool, Int or Float"),
        (
            "quantile",
            "w.quantile(name, p: 0.5)",
            "a Bool, Int or Float",
        ),
        ("sum", "w.sum(name)", "a Bool, Int or Float"),
        ("min", "w.min(name)", "a Bool, Int, Float, Date or DateTime"),
        ("max", "w.max(name)", "a Bool, Int, Float, Date or DateTime"),
    ] {
        let (code, _, stderr) = go(&format!("let w = import(\"data/wages.csv\")\n{call}\n"));
        assert_eq!(code, 1, "{call}: {stderr}");
        assert!(
            stderr.contains(&format!(
                "error[Z0401]: `{statistic}` needs {needs}, but `name` is Str"
            )),
            "{call}: {stderr}"
        );
        zeff_validation::check(&recorded(statistic), "functions.json", "edge cases")
            .edge("a text variable", &format!("refused, Z0401: needs {needs}"));
    }
    let (code, stdout, stderr) = go(
        "let w = import(\"data/wages.csv\")\nprint(w.aggregate(k = n_distinct(name))[\"k\"][1])\n",
    );
    assert_eq!((code, stdout.as_str()), (0, "3\n"), "{stderr}");
    zeff_validation::check("n_distinct", "functions.json", "edge cases").edge(
        "a text variable",
        "counted as any other: 3 names in the 3 rows of wages.csv",
    );
}

#[test]
fn the_weights_rules_of_section_4_1() {
    let csv = "x,w,neg,frac,zero,wna\n1,1,1,1,0,1\n2,2,-1,1.5,1,\n3,1,1,1,1,1\n";
    let files: &[(&str, &[u8])] = &[("data/w.csv", csv.as_bytes())];
    let outcome = run_with(
        files,
        "let d = import(\"data/w.csv\")\nd.mean(x, weights: w)\nd.mean(x, weights: zero)\nd.mean(x, weights: wna)\nd.sum(x, weights: w, weight_type: frequency)\nd.sum(x, weights: w)\nd.sum(x, weights: w, weight_type: analytic)\nd.n_rows()\n",
    );
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert_eq!(outcome.output.stdout, "2\n2.5\n2\n8\n8\n6\n3\n");
    insta::assert_snapshot!("weight_notes", without_format_notes(&outcome.output.stderr));
    let mut all = String::new();
    for script in [
        "let d = import(\"data/w.csv\")\nd.mean(x, weights: neg)\n",
        "let d = import(\"data/w.csv\")\nd.mean(x, weights: frac, weight_type: frequency)\n",
        "let d = import(\"data/w.csv\")\nd.mean(x, weights: nope)\n",
        "let d = import(\"data/w.csv\")\nd.mean(x, weights: x, weight_type: heavy)\n",
    ] {
        let outcome = run_with(files, script);
        assert_eq!(outcome.exit_code, 1, "{script}");
        all.push_str(&without_format_notes(&outcome.output.stderr));
        all.push('\n');
    }
    insta::assert_snapshot!("weight_errors", all);
}

#[test]
fn quantile_options_are_checked_and_n_needs_a_frame() {
    let mut all = String::new();
    for script in [
        "let w = import(\"data/wages.csv\")\nw.quantile(wage)\n",
        "let w = import(\"data/wages.csv\")\nw.quantile(wage, p: 1.5)\n",
        "let w = import(\"data/wages.csv\")\nw.quantile(wage, p: 0.5, type: 10)\n",
        "let w = import(\"data/wages.csv\")\nw.quantile(wage, p: \"half\")\n",
        "n()\n",
        "let w = import(\"data/wages.csv\")\nw.mean(name)\n",
        "let w = import(\"data/wages.csv\")\nw.mean(wage, by: nope)\n",
    ] {
        let (code, _, stderr) = go(script);
        assert_eq!(code, 1, "{script}");
        all.push_str(&without_format_notes(&stderr));
        all.push('\n');
    }
    insta::assert_snapshot!("reducer_refusals", all);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(10)))]

    #[test]
    fn group_means_weight_back_to_the_grand_mean(values in prop::collection::vec((0u8..3, -50i64..50), 2..16)) {
        let csv: String = std::iter::once("g,x".to_string())
            .chain(values.iter().map(|(g, x)| format!("{g},{x}")))
            .collect::<Vec<_>>()
            .join("\n") + "\n";
        let outcome = run_with(
            &[("data/p.csv", csv.as_bytes())],
            "let d = import(\"data/p.csv\")\nd.add(m = mean(x), by: g).mean(m)\nd.mean(x)\nd.add(dev = x - mean(x), by: g).sum(dev)\nd.sum(x, by: g)\nd.sum(x)\n",
        );
        prop_assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
        let lines: Vec<&str> = outcome.output.stdout.lines().collect();
        // The mean of the group means put back on every row is the grand mean (two routes through
        // floating point: within 1e-12, since a total of zero leaves a rounding residue of 1e-16),
        // and the deviations from group means sum to zero.
        let (via_groups, grand): (f64, f64) = (lines[0].parse().unwrap(), lines[1].parse().unwrap());
        prop_assert!(
            (via_groups - grand).abs() <= 1e-12 * grand.abs().max(1.0),
            "{} against {}",
            lines[0],
            lines[1]
        );
        let dev: f64 = lines[2].parse().unwrap();
        prop_assert!(dev.abs() < 1e-9, "{}", lines[2]);
        let total: i64 = values.iter().map(|(_, x)| *x).sum();
        prop_assert_eq!(*lines.last().unwrap(), total.to_string());
    }
}
