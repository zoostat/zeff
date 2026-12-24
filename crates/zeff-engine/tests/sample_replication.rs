//! The sample project `samples/replication` (release 0.11.0, step 65) against R: every figure it
//! prints, read in full from the same calls on the project's own three files and held to
//! `tests/reference/r/replication.json`, which R 4.6.0 writes after reading the files with haven,
//! arrow and readxl (the fit with `lm`, its CR1 errors written out). The sample's own output, and
//! the bytes of the Parquet file it saves, are held byte for byte by the conformance suite, and
//! its replication package is built and verified by the command line's tests.

use zeff_testkit::{root, run_with};

const REFERENCE: &str = "r/replication.json";
const DATASET: &str = "samples/replication";

/// The sample's script, as the project holds it.
const SAMPLE: &str = include_str!("../../../samples/replication/scripts/main.zeff");

/// The project's three files, as the sample reads them.
const FILES: [(&str, &[u8]); 3] = [
    (
        "data/survey.dta",
        include_bytes!("../../../samples/replication/data/survey.dta"),
    ),
    (
        "data/firms.parquet",
        include_bytes!("../../../samples/replication/data/firms.parquet"),
    ),
    (
        "data/regions.xlsx",
        include_bytes!("../../../samples/replication/data/regions.xlsx"),
    ),
];

/// The frames and the fit as the sample makes them.
const SETUP: &str = r#"
let survey = import("data/survey.dta")
let firms = import("data/firms.parquet")
let regions = import("data/regions.xlsx", sheet: "2025", range: "A4:C44", names: snake)
let workers = survey.merge(firms, on: firm, relation: many_to_one).merge(regions.select([region, unemployment_rate]), on: region, relation: many_to_one)
let curve = workers.reg(log(wage) ~ educ + exper + exper^2 + female + log(size) + sector + log(unemployment_rate), cluster: region)
let e = curve.estimates()
"#;

const TERMS: [&str; 9] = [
    "(intercept)",
    "educ",
    "exper",
    "exper^2",
    "female",
    "log(size)",
    "sector=services",
    "sector=public",
    "log(unemployment_rate)",
];

const COLUMNS: [&str; 6] = [
    "estimate",
    "std_error",
    "statistic",
    "p_value",
    "ci_lower",
    "ci_upper",
];

/// Each figure: the function it is entered under, R's key and the expression of Zeff that gives
/// it in full. A count of rows shows what `import` read or `merge` joined, is the same number
/// or is not, and is entered under the one or the other. A mean, a standard deviation, a
/// least and a greatest value are entered under the function that computes them, so that the
/// pages of `import` and `merge` do not say of numbers they only pass on that they computed
/// them (corrected at step 66a of release 0.11.0).
fn cases() -> Vec<(&'static str, String, String)> {
    let mut cases = vec![
        (
            "import",
            "survey: rows".to_string(),
            "survey.n_rows()".to_string(),
        ),
        (
            "import",
            "survey: missing wages".to_string(),
            "survey.where(is_missing(wage)).n_rows()".to_string(),
        ),
    ];
    for level in ["manufacturing", "services", "public"] {
        cases.push((
            "import",
            format!("firms: count of {level}"),
            format!("firms.where(sector == \"{level}\").n_rows()"),
        ));
    }
    let summaries = [
        ("regions", "unemployment_rate"),
        ("workers", "wage"),
        ("workers", "educ"),
        ("workers", "exper"),
        ("workers", "size"),
        ("workers", "unemployment_rate"),
    ];
    for (frame, variable) in summaries {
        for (what, call) in [
            ("N", "n_rows"),
            ("mean", "mean"),
            ("sd", "sd"),
            ("min", "min"),
            ("max", "max"),
        ] {
            cases.push((
                match (call, frame) {
                    ("n_rows", "regions") => "import",
                    ("n_rows", _) => "merge",
                    ("mean", _) => "mean",
                    ("sd", _) => "sd",
                    ("min", _) => "min of a frame",
                    _ => "max of a frame",
                },
                format!("{frame}: {what} of {variable}"),
                if call == "n_rows" {
                    format!("{frame}.where(!is_missing({variable})).n_rows()")
                } else {
                    format!("{frame}.{call}({variable})")
                },
            ));
        }
    }
    for term in TERMS {
        for column in COLUMNS {
            cases.push((
                "reg",
                format!("curve: {column} of {term}"),
                format!("e.where(term == \"{term}\").sum({column})"),
            ));
        }
    }
    for (key, expression) in [
        ("curve: N", "curve.n_obs()"),
        ("curve: clusters", "e.where(term == \"educ\").sum(df) + 1"),
        ("curve: r_squared", "curve.r_squared().r_squared"),
        ("curve: adjusted r_squared", "curve.r_squared().adjusted"),
    ] {
        cases.push(("reg", key.to_string(), expression.to_string()));
    }
    cases
}

#[test]
fn every_figure_of_the_sample_is_rs() {
    // The calls are the sample's own, compared with its lines joined, as the formatter may
    // break a call, and without the comma it then writes after the last argument.
    let joined = SAMPLE.split_whitespace().collect::<Vec<_>>().join(" ");
    let joined = joined.replace("( ", "(").replace(", )", ")");
    for call in [
        "import(\"data/survey.dta\")",
        "import(\"data/firms.parquet\")",
        "import(\"data/regions.xlsx\", sheet: \"2025\", range: \"A4:C44\", names: snake)",
        "survey .merge(firms, on: firm, relation: many_to_one) .merge(regions.select([region, unemployment_rate]), on: region, relation: many_to_one)",
        "workers.reg(log(wage) ~ educ + exper + exper^2 + female + log(size) + sector + log(unemployment_rate), cluster: region)",
    ] {
        assert!(joined.contains(call), "the sample no longer calls `{call}`");
    }
    let cases = cases();
    let mut script = SETUP.to_string();
    for (_, _, expression) in &cases {
        script.push_str(&format!("print(to({expression}, Str))\n"));
    }
    let outcome = run_with(&FILES, &script);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let printed: Vec<&str> = outcome.output.stdout.lines().collect();
    assert_eq!(printed.len(), cases.len(), "{}", outcome.output.stdout);
    let text = std::fs::read_to_string(root().join("tests/reference/r/replication.json")).unwrap();
    let reference: serde_json::Value = serde_json::from_str(&text).unwrap();
    let values = reference["values"].as_object().unwrap();
    for ((function, key, expression), got) in cases.iter().zip(printed) {
        let want: f64 = values[key.as_str()]
            .as_str()
            .unwrap_or_else(|| panic!("R wrote no `{key}`"))
            .parse()
            .unwrap();
        let got: f64 = got
            .parse()
            .unwrap_or_else(|_| panic!("{expression}: {got}"));
        let check = zeff_validation::check(function, REFERENCE, DATASET);
        if matches!(*function, "import" | "merge") {
            // A count of rows, which is R's or is not.
            check.same(key, &got, &want);
        } else {
            check.close(key, got, want, 1e-9, 1e-12);
        }
    }
    // Every figure R wrote is read.
    for key in values.keys() {
        assert!(
            cases.iter().any(|(_, k, _)| k == key),
            "no case reads R's `{key}`"
        );
    }
}

#[test]
fn the_sample_reads_three_formats_and_reads_back_the_file_it_saves() {
    let outcome = run_with(&FILES, SAMPLE);
    let (stdout, stderr) = (&outcome.output.stdout, &outcome.output.stderr);
    assert_eq!(outcome.exit_code, 0, "{stderr}");
    assert!(
        stderr.contains("data/survey.dta read as Stata, version 119: 2,000 rows × 7 variables"),
        "{stderr}"
    );
    assert!(
        stderr.contains("52 values of wage are missing with a letter in Stata"),
        "{stderr}"
    );
    assert!(
        stderr.contains("data/firms.parquet read as Parquet: 250 rows × 3 variables"),
        "{stderr}"
    );
    assert!(stderr.contains("data/regions.xlsx read as Excel: 40 rows × 3 variables from sheet `2025`, 2 of 2, cells A4:C44"), "{stderr}");
    assert!(
        stderr.contains("saved output/analysis.parquet, 1,948 rows × 10 variables"),
        "{stderr}"
    );
    // Read back, the saved file carries the labels of the survey and the category of the
    // register.
    assert!(stderr.contains("output/analysis.parquet read as Parquet: 1,948 rows × 10 variables, types as the file gives them. The file carries labels for 7 variables, value labels for 2 variables and 1 category"), "{stderr}");
    // The value labels of `female` are printed, and the fit is clustered by the forty regions.
    assert!(
        stdout.contains("  female     Int (lab)           2,000         0   female\n"),
        "{stdout}"
    );
    assert!(
        stdout.contains("standard errors: clustered by region (40 clusters, CR1)"),
        "{stdout}"
    );
    assert!(!stderr.contains("W1002"), "{stderr}");
}
