//! `proportion_test` and `chi2_test` (release 0.7.0, step 10; Language Reference, sections 4
//! and 10.2; open decision #91): the reference (`tests/reference/r/counts.json`: R's
//! `prop.test` uncorrected and corrected, `binom.test`, `chisq.test`, Newcombe's interval by
//! hand) within the closed-form class through the package's own functions; the edge cases (an
//! empty cell, a proportion of 0 or 1, the refusals); properties (swapping the groups flips the
//! sign; the cross-table's statistic is symmetric in its two variables; frequency weights
//! scaled by k scale chi-squared by k); and snapshots of every form and every message.

use proptest::prelude::*;
use serde_json::Value as Json;
use zeff_columns::{Column, Table as Columns};
use zeff_core::runtime::{Args, CallContext, Fail, Files, Randomness};
use zeff_core::value::{Frame, TestResult, Value};
use zeff_diagnostics::{Diagnostic, Span};
use zeff_stats::chi2_test::chi2_test;
use zeff_stats::proportion_test::proportion_test;
use zeff_testkit::{root, run};

struct NoFiles;

impl Files for NoFiles {
    fn read(&self, _: &str, _: Span, _: &str) -> Result<Vec<u8>, Fail> {
        unreachable!("no file is read")
    }
}

type Body = fn(&mut CallContext<'_>, Args) -> Result<Value, Fail>;

/// A call of `body` with the arguments by slot; the messages it gave come back with the result.
fn call(
    body: Body,
    frame: &Frame,
    slots: Vec<(usize, Value)>,
) -> Result<(TestResult, Vec<Diagnostic>), Fail> {
    let mut values: Vec<Option<Value>> = vec![None; 12];
    values[0] = Some(Value::Frame(frame.clone()));
    for (slot, value) in slots {
        values[slot] = Some(value);
    }
    let args = Args {
        values,
        rest: Vec::new(),
        definitions: Vec::new(),
    };
    let mut output = String::new();
    let mut messages: Vec<Diagnostic> = Vec::new();
    let mut random = Randomness::default();
    let result = {
        let mut ctx = CallContext {
            files: &NoFiles,
            script: "t.zeff",
            text: "d.test(x)",
            columns_used: Vec::new(),
            frame: None,
            group_rows: None,
            callee_span: Span::new(2, 8),
            arg_spans: vec![None; 12],
            rest_spans: Vec::new(),
            definition_spans: Vec::new(),
            output: &mut output,
            messages: &mut messages,
            random: &mut random,
            statement: 1,
            width: zeff_core::display::PAGE_WIDTH,
            shown: None,
            own_help: None,
        };
        body(&mut ctx, args)?
    };
    match result {
        Value::TestResult(r) => Ok(((*r).clone(), messages)),
        other => panic!("not a TestResult: {other:?}"),
    }
}

fn frame_of(columns: Vec<(&str, Column)>) -> Frame {
    let table = Columns::new(
        columns
            .into_iter()
            .map(|(n, c)| (n.to_string(), c))
            .collect(),
    )
    .unwrap();
    Frame::new(table)
}

fn var(name: &str) -> Value {
    Value::Var(name.to_string())
}

fn word(w: &str) -> Value {
    Value::Word(w.to_string())
}

fn number(v: &Json) -> f64 {
    match v {
        Json::String(s) => match s.as_str() {
            "Inf" => f64::INFINITY,
            "-Inf" => f64::NEG_INFINITY,
            "NA" => f64::NAN,
            s => s.parse().unwrap(),
        },
        other => other.as_f64().unwrap(),
    }
}

fn reference() -> Json {
    let text = std::fs::read_to_string(root().join("tests/reference/r/counts.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

const REFERENCE: &str = "r/counts.json";

/// Compares a figure with the reference's within the closed-form class (a relative 1e-6, with a
/// floor of 1e-15 for a figure at nought) and enters it in the validation record.
fn close(check: &zeff_validation::Check, what: &str, got: f64, want: f64) {
    check.close(what, got, want, 1e-6, 1e-15);
}

/// The data of a case that does not run on the wages, as the validation record names it: the
/// name the reference file gives it and its counts.
fn counted(name: &str, counts: &str) -> String {
    let data = name.split('_').next().unwrap();
    format!("{data}, {counts}")
}

/// The shipped wages' industry (text), without the rows of one industry.
fn wages_without(industry: &str) -> Frame {
    let text =
        std::fs::read_to_string(root().join("packages/tier1/datasets/data/wages.csv")).unwrap();
    let mut lines = text.lines();
    let header: Vec<&str> = lines.next().unwrap().split(',').collect();
    let at = header.iter().position(|h| *h == "industry").unwrap();
    let kept: Vec<Option<String>> = lines
        .map(|line| line.split(',').nth(at).unwrap().to_string())
        .filter(|value| value != industry)
        .map(Some)
        .collect();
    frame_of(vec![("industry", Column::strs(kept))])
}

/// A Bool column of `x` successes in `n` trials.
fn trials(x: usize, n: usize) -> Column {
    Column::bools((0..n).map(|i| Some(i < x)))
}

/// The shipped wages: union (0/1), female (0/1) and industry (text).
fn wages() -> Frame {
    let text =
        std::fs::read_to_string(root().join("packages/tier1/datasets/data/wages.csv")).unwrap();
    let mut lines = text.lines();
    let header: Vec<&str> = lines.next().unwrap().split(',').collect();
    let at = |name: &str| header.iter().position(|h| *h == name).unwrap();
    let (union, female, industry) = (at("union"), at("female"), at("industry"));
    let (mut u, mut f, mut i) = (Vec::new(), Vec::new(), Vec::new());
    for line in lines {
        let cells: Vec<&str> = line.split(',').collect();
        u.push(cells[union].parse::<i64>().ok());
        f.push(cells[female].parse::<i64>().ok());
        i.push(Some(cells[industry].to_string()));
    }
    frame_of(vec![
        ("union", Column::ints(u)),
        ("female", Column::ints(f)),
        ("industry", Column::strs(i)),
    ])
}

fn alternative_of(name: &str) -> Option<&'static str> {
    if name.contains("less") {
        Some("less")
    } else if name.contains("greater") {
        Some("greater")
    } else {
        None
    }
}

fn level_of(name: &str) -> Option<f64> {
    if name.ends_with("_99") {
        Some(0.99)
    } else {
        None
    }
}

// ----- the reference -----

#[test]
fn one_proportion_agrees_with_prop_test_and_binom_test() {
    let r = reference();
    let w = wages();
    for case in r["one_sample"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let x = case["x"].as_u64().unwrap() as usize;
        let n = case["n"].as_u64().unwrap() as usize;
        let (frame, dataset) = if name.starts_with("union") {
            (w.clone(), "wages".to_string())
        } else {
            (
                frame_of(vec![("union", trials(x, n))]),
                counted(name, &format!("{x} of {n}")),
            )
        };
        let check = zeff_validation::check("proportion_test", REFERENCE, &dataset);
        for interval in ["wilson", "wald", "exact"] {
            let mut slots = vec![
                (1, var("union")),
                (2, Value::Float(number(&case["p"]))),
                (4, word(interval)),
            ];
            if name.contains("corrected") {
                slots.push((3, Value::Bool(true)));
            }
            if let Some(a) = alternative_of(name) {
                slots.push((6, word(a)));
            }
            if let Some(l) = level_of(name) {
                slots.push((7, Value::Float(l)));
            }
            let (result, _) = call(proportion_test, &frame, slots).unwrap();
            let want = |label: &str, got: f64, expected: f64| {
                close(
                    &check,
                    &format!("{name}, {interval}: {label}"),
                    got,
                    expected,
                );
            };
            want("z", result.statistic.value, number(&case["z"]));
            want("p", result.p_value, number(&case["p_value"]));
            let estimate = result.estimate.as_ref().unwrap();
            want("proportion", estimate.value, x as f64 / n as f64);
            let (lower, upper) = estimate.ci.unwrap();
            let ci = case[interval].as_array().unwrap();
            want("lower", lower, number(&ci[0]));
            want("upper", upper, number(&ci[1]));
        }
    }
}

#[test]
fn two_proportions_agree_with_prop_test_and_newcombe() {
    let r = reference();
    let w = wages();
    for case in r["two_sample"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let xs: Vec<usize> = case["x"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap() as usize)
            .collect();
        let ns: Vec<usize> = case["n"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap() as usize)
            .collect();
        let (frame, dataset) = if name.starts_with("union") {
            (w.clone(), "wages".to_string())
        } else {
            let mut outcome = Vec::new();
            let mut group = Vec::new();
            for g in 0..2 {
                for i in 0..ns[g] {
                    outcome.push(Some(i < xs[g]));
                    group.push(Some(g as i64));
                }
            }
            (
                frame_of(vec![
                    ("union", Column::bools(outcome)),
                    ("female", Column::ints(group)),
                ]),
                counted(
                    name,
                    &format!("{} of {} and {} of {}", xs[0], ns[0], xs[1], ns[1]),
                ),
            )
        };
        let check = zeff_validation::check("proportion_test", REFERENCE, &dataset);
        for interval in ["wilson", "wald"] {
            let mut slots = vec![(1, var("union")), (5, var("female")), (4, word(interval))];
            if name.contains("corrected") {
                slots.push((3, Value::Bool(true)));
            }
            if let Some(a) = alternative_of(name) {
                slots.push((6, word(a)));
            }
            if let Some(l) = level_of(name) {
                slots.push((7, Value::Float(l)));
            }
            let (result, _) = call(proportion_test, &frame, slots).unwrap();
            let want = |label: &str, got: f64, expected: f64| {
                close(
                    &check,
                    &format!("{name}, {interval}: {label}"),
                    got,
                    expected,
                );
            };
            want("z", result.statistic.value, number(&case["z"]));
            want("p", result.p_value, number(&case["p_value"]));
            let estimate = result.estimate.as_ref().unwrap();
            want("delta", estimate.value, number(&case["delta"]));
            let (lower, upper) = estimate.ci.unwrap();
            let key = if interval == "wald" {
                "wald"
            } else {
                "newcombe"
            };
            let ci = case[key].as_array().unwrap();
            want("lower", lower, number(&ci[0]));
            want("upper", upper, number(&ci[1]));
        }
    }
}

#[test]
fn chi_squared_agrees_with_chisq_test() {
    let r = reference();
    let w = wages();
    for case in r["chi2"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        // The validation record: the data a case runs on. Every case not named here runs on
        // the shipped wages, and a name the match below does not know stops the test there.
        let check = zeff_validation::check(
            "chi2_test",
            REFERENCE,
            match name {
                "small_empty_cell" => "small, one empty cell",
                "votes_unobserved" => "votes",
                "industry_without_mining" => "wages without Mining",
                "print_alike" | "print_alike_named" => "values that print alike",
                "doses_named" => "doses of many digits",
                _ => "wages",
            },
        );
        let (frame, slots): (Frame, Vec<(usize, Value)>) = match name {
            "industry_female" => (w.clone(), vec![(1, var("industry")), (2, var("female"))]),
            "union_female" => (w.clone(), vec![(1, var("union")), (2, var("female"))]),
            "union_female_corrected" => (
                w.clone(),
                vec![
                    (1, var("union")),
                    (2, var("female")),
                    (3, Value::Bool(true)),
                ],
            ),
            "small_empty_cell" => (
                frame_of(vec![
                    ("a", Column::strs(["x", "x", "y", "y", "z"].map(Some))),
                    ("b", Column::ints([1, 2, 1, 2, 1].map(Some))),
                ]),
                vec![(1, var("a")), (2, var("b"))],
            ),
            "female_half" => (
                w.clone(),
                vec![
                    (1, var("female")),
                    (4, Value::List(vec![Value::Float(0.5), Value::Float(0.5)])),
                ],
            ),
            "industry_equal" => (
                w.clone(),
                vec![
                    (1, var("industry")),
                    (4, Value::List(vec![Value::Float(1.0 / 12.0); 12])),
                ],
            ),
            // A category that no row holds, named by `levels:` (open decision #170; release
            // 0.9.0, step 33c): R's table of a factor with the level named.
            "votes_unobserved" => (
                frame_of(vec![(
                    "party",
                    Column::strs(["a", "a", "b", "a", "b", "a", "a", "b", "a", "a"].map(Some)),
                )]),
                vec![
                    (1, var("party")),
                    (
                        4,
                        Value::List(vec![
                            Value::Float(0.5),
                            Value::Float(0.3),
                            Value::Float(0.2),
                        ]),
                    ),
                    (
                        7,
                        Value::List(
                            ["a", "b", "c"]
                                .iter()
                                .map(|l| Value::Str(l.to_string()))
                                .collect(),
                        ),
                    ),
                ],
            ),
            // The wages without the rows of one industry, fitted to twelve equal shares, the
            // twelve industries named in R's order.
            "industry_without_mining" => (
                wages_without("Mining"),
                vec![
                    (1, var("industry")),
                    (4, Value::List(vec![Value::Float(1.0 / 12.0); 12])),
                    (
                        7,
                        Value::List(
                            r["industry_levels"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|l| Value::Str(l.as_str().unwrap().to_string()))
                                .collect(),
                        ),
                    ),
                ],
            ),
            // The levels in another order than the values': the proportions follow them.
            "female_reordered" => (
                w.clone(),
                vec![
                    (1, var("female")),
                    (4, Value::List(vec![Value::Float(0.45), Value::Float(0.55)])),
                    (7, Value::List(vec![Value::Int(1), Value::Int(0)])),
                ],
            ),
            // Two values that differ beyond the seventh significant digit and print alike
            // (release 0.11.0, step 55a2): each is a category of its own, as in R's table.
            "print_alike" => (
                frame_of(vec![("x", print_alike())]),
                vec![(1, var("x")), (4, floats(&[0.4, 0.3, 0.3]))],
            ),
            // The same, each named as the number it is, in another order than the values'.
            "print_alike_named" => (
                frame_of(vec![("x", print_alike())]),
                vec![
                    (1, var("x")),
                    (4, floats(&[0.5, 0.3, 0.2])),
                    (7, floats(&[1_000_000.2, 7.5, 1_000_000.1])),
                ],
            ),
            // Doses of many digits named as numbers, one of them held by no row.
            "doses_named" => (
                frame_of(vec![("dose", Column::floats(DOSES.map(Some)).0)]),
                vec![
                    (1, var("dose")),
                    (4, floats(&[0.4, 0.3, 0.2, 0.1])),
                    (7, floats(&DOSE_LEVELS)),
                ],
            ),
            other => panic!("unknown case {other}"),
        };
        let (result, messages) = call(chi2_test, &frame, slots).unwrap();
        let want = |label: &str, got: f64, expected: f64| {
            close(&check, &format!("{name}: {label}"), got, expected);
        };
        want("chi2", result.statistic.value, number(&case["statistic"]));
        // The degrees of freedom are a count: R's, exactly.
        check.same(
            &format!("{name}: df"),
            &result.statistic.df[0],
            &number(&case["df"]),
        );
        want("p", result.p_value, number(&case["p_value"]));
        let low = case["expected"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| number(e) < 5.0)
            .count();
        let warned = messages.iter().any(|m| m.code == "W0211");
        check.same(
            &format!("{name}: W0211 against {low} low expected counts"),
            &warned,
            &(low > 0),
        );
    }
}

/// Twelve doses of many digits, and the levels a test names: the three the rows hold and one
/// that no row holds.
const DOSES: [f64; 12] = [
    0.1234567891,
    2.5,
    0.1234567891,
    2.5,
    0.1234567891,
    2.5,
    0.1234567891,
    2.5,
    0.1234567891,
    0.1234567891,
    7.25,
    7.25,
];
const DOSE_LEVELS: [f64; 4] = [0.1234567891, 2.5, 7.25, 9.123456789];

/// Twelve values of which 1000000.1 and 1000000.2 print alike, as 1000000.
fn print_alike() -> Column {
    let mut values = vec![1_000_000.1; 3];
    values.extend([1_000_000.2; 5]);
    values.extend([7.5; 4]);
    Column::floats(values.into_iter().map(Some)).0
}

fn floats(values: &[f64]) -> Value {
    Value::List(values.iter().map(|x| Value::Float(*x)).collect())
}

/// The cell of the `observed` column in the row of a printed table that starts with `label`.
fn observed(table: &str, label: &str) -> Vec<String> {
    table
        .lines()
        .filter_map(|line| {
            let mut cells = line.split_whitespace();
            (cells.next() == Some(label)).then(|| cells.next().unwrap_or_default().to_owned())
        })
        .collect()
}

/// A value is a category by the number it is and never by the text it prints as (release
/// 0.11.0, step 55a2). From 0.9.0 to 0.10.0 the test of fit placed each value by its printed
/// text, so that two values printing alike were counted as one and the second counted 0.
#[test]
fn values_that_print_alike_are_counted_apart() {
    let r = reference();
    let case = |name: &str| {
        r["chi2"]
            .as_array()
            .unwrap()
            .iter()
            .find(|case| case["name"] == name)
            .unwrap_or_else(|| panic!("no case {name}"))
            .clone()
    };
    const X: &str = "let d = frame(x = [1000000.1, 1000000.1, 1000000.1, 1000000.2, 1000000.2, 1000000.2, 1000000.2, 1000000.2, 7.5, 7.5, 7.5, 7.5])\n";
    // Through the engine: the two values are two rows of the table, with their own counts.
    let (exit, stdout, stderr) = go(&format!("{X}d.chi2_test(x, p: [0.4, 0.3, 0.3])\n"));
    assert_eq!(exit, 0, "{stderr}");
    assert_eq!(observed(&stdout, "7.5"), ["4"], "{stdout}");
    assert_eq!(observed(&stdout, "1000000"), ["3", "5"], "{stdout}");
    assert!(stdout.contains("chi2(2) = 0.78   p = 0.678"), "{stdout}");
    // As `tabulate` has always counted them.
    let (_, tabulated, _) = go(&format!("{X}d.tabulate(x)\n"));
    assert_eq!(observed(&tabulated, "1000000"), ["3", "5"], "{tabulated}");
    // Named as numbers in another order: each number names its own rows.
    let (exit, stdout, stderr) = go(&format!(
        "{X}d.chi2_test(x, p: [0.5, 0.3, 0.2], levels: [1000000.2, 7.5, 1000000.1])\n"
    ));
    assert_eq!(exit, 0, "{stderr}");
    assert_eq!(observed(&stdout, "1000000"), ["5", "3"], "{stdout}");
    assert!(stdout.contains("chi2(2) = 0.36   p = 0.835"), "{stdout}");
    // One of the two left out: refused, and the value is told with every digit.
    let (exit, _, stderr) = go(&format!(
        "{X}d.chi2_test(x, p: [0.4, 0.6], levels: [7.5, 1000000.1])\n"
    ));
    assert_eq!(exit, 1, "{stderr}");
    assert!(
        stderr.contains(
            "error[Z0401]: `x` holds the value 1000000.2, which `levels:` of `chi2_test` does not name"
        ),
        "{stderr}"
    );
    assert!(
        stderr.contains("The rows hold: 7.5, 1000000.1, 1000000.2"),
        "{stderr}"
    );
    // The text the two print as names neither: a level is a value, with every digit.
    let (exit, _, stderr) = go(&format!(
        "{X}d.chi2_test(x, p: [0.4, 0.6], levels: [\"7.5\", \"1000000\"])\n"
    ));
    assert_eq!(exit, 1, "{stderr}");
    assert!(
        stderr.contains(
            "`x` holds the value 1000000.1, which `levels:` of `chi2_test` does not name"
        ),
        "{stderr}"
    );
    // A number computed as 0.1 + 0.2 is not 0.3, here as in `category(x, levels: [0.3])`.
    let (exit, _, stderr) = go(
        "frame(y = [0.1 + 0.2, 0.5, 0.3, 0.5]).chi2_test(y, p: [0.5, 0.5], levels: [0.3, 0.5])\n",
    );
    assert_eq!(exit, 1, "{stderr}");
    assert!(
        stderr.contains(
            "`y` holds the value 0.30000000000000004, which `levels:` of `chi2_test` does not name"
        ),
        "{stderr}"
    );
    assert!(
        stderr.contains("The rows hold: 0.3, 0.30000000000000004, 0.5"),
        "{stderr}"
    );
    // A departure from R, which the reference file has as R gives it: R makes the levels of
    // a factor from fifteen significant digits, so that its table has the two as one level,
    // though it too counts three different values. Zeff's table has three rows.
    let merged = &r["merged_at_fifteen_digits"];
    assert_eq!(merged["levels"], serde_json::json!(["0.3", "0.5"]));
    assert_eq!(merged["counts"], serde_json::json!([2, 2]));
    assert_eq!(merged["distinct"], serde_json::json!(3));
    let (exit, stdout, stderr) =
        go("frame(y = [0.1 + 0.2, 0.5, 0.3, 0.5]).chi2_test(y, p: [0.25, 0.25, 0.5])\n");
    assert_eq!(exit, 0, "{stderr}");
    assert_eq!(observed(&stdout, "0.3"), ["1", "1"], "{stdout}");
    assert_eq!(observed(&stdout, "0.5"), ["2"], "{stdout}");
    // A number named twice is named twice, and two numbers that print alike are two.
    let (exit, _, stderr) =
        go("frame(y = [0.3, 0.5]).chi2_test(y, p: [0.5, 0.25, 0.25], levels: [0.3, 0.5, 0.3])\n");
    assert_eq!(exit, 1, "{stderr}");
    assert!(
        stderr.contains("`levels:` of `chi2_test` names 0.3 twice"),
        "{stderr}"
    );
    let edges = zeff_validation::check("chi2_test", REFERENCE, "edge cases");
    edges.edge(
        "a fit to `p:` of a variable holding 1000000.1 three times and 1000000.2 five times, which print alike",
        "two categories, observed 3 and 5, as `tabulate` counts them and as R's table has them",
    );
    edges.edge(
        "`levels: [7.5, 1000000.1]` where the rows hold 1000000.2 as well",
        "refused, Z0401: `x` holds the value 1000000.2, which `levels:` of `chi2_test` does not name",
    );
    edges.edge(
        "`levels: [0.3, 0.5]` where a row holds 0.1 + 0.2",
        "refused, Z0401: `y` holds the value 0.30000000000000004, which `levels:` does not name",
    );
    edges.edge(
        "a fit to `p:` of a variable holding 0.3 and a number computed as 0.1 + 0.2",
        "two categories of one row each, where R's table has them as one level of two rows, its levels being written with fifteen digits",
    );

    // A category made from the doses names its levels with every digit, and `levels:` takes
    // them as the numbers: the figures of the variable itself, which are R's.
    const D: &str = "let d = frame(dose = [0.1234567891, 2.5, 0.1234567891, 2.5, 0.1234567891, 2.5, 0.1234567891, 2.5, 0.1234567891, 0.1234567891, 7.25, 7.25]).add(g = category(dose))\n";
    const NAMED: &str = "p: [0.4, 0.3, 0.2, 0.1], levels: [0.1234567891, 2.5, 7.25, 9.123456789]";
    let (exit, of_category, stderr) = go(&format!("{D}d.chi2_test(g, {NAMED})\n"));
    assert_eq!(exit, 0, "{stderr}");
    let (exit, of_variable, stderr) = go(&format!("{D}d.chi2_test(dose, {NAMED})\n"));
    assert_eq!(exit, 0, "{stderr}");
    let want = case("doses_named");
    let shown = format!(
        "chi2(3) = {:.2}   p = {:.3}",
        number(&want["statistic"]),
        number(&want["p_value"])
    );
    assert_eq!(shown, "chi2(3) = 1.61   p = 0.657");
    for (table, levels) in [
        (&of_category, ["0.1234567891", "2.5", "7.25", "9.123456789"]),
        (&of_variable, ["0.1234568", "2.5", "7.25", "9.123457"]),
    ] {
        for (level, count) in levels.iter().zip(["6", "4", "2", "0"]) {
            assert_eq!(observed(table, level), [count], "{table}");
        }
        assert!(table.contains(&shown), "{table}");
    }
    // A level that no row holds is shown as a value of the variable would be: a number as it
    // prints where the variable is a number, whole or not, and as it is written where the
    // variable is text.
    let (exit, of_text, stderr) = go(
        "frame(s = [\"2.5\", \"2.5\", \"7.25\"]).chi2_test(s, p: [0.5, 0.25, 0.25], levels: [2.5, 7.25, 9.123456789])\n",
    );
    assert_eq!(exit, 0, "{stderr}");
    assert_eq!(observed(&of_text, "9.123456789"), ["0"], "{of_text}");
    let (exit, of_whole, stderr) = go(
        "frame(n = [1, 1, 2]).chi2_test(n, p: [0.5, 0.25, 0.25], levels: [1.0, 2.0, 9.123456789])\n",
    );
    assert_eq!(exit, 0, "{stderr}");
    assert_eq!(observed(&of_whole, "1"), ["2"], "{of_whole}");
    assert_eq!(observed(&of_whole, "9.123457"), ["0"], "{of_whole}");
    // A decimal variable with value labels, as a Stata file can bring one: its values are
    // named by their labels, as they print.
    let mut labels = zeff_columns::Metadata::new();
    labels.set(
        zeff_columns::MetadataKey::ValueLabels,
        zeff_columns::format_value_labels(&[("1", "low"), ("2", "high")]),
    );
    let labelled = frame_of(vec![(
        "x",
        Column::floats([1.0, 2.0, 2.0, 1.0, 2.0].map(Some))
            .0
            .with_metadata(labels),
    )]);
    let by_label = Value::List(
        ["high", "low"]
            .iter()
            .map(|l| Value::Str((*l).to_string()))
            .collect(),
    );
    let (result, _) = call(
        chi2_test,
        &labelled,
        vec![(1, var("x")), (4, floats(&[0.5, 0.5])), (7, by_label)],
    )
    .unwrap();
    // Three rows of `high` and two of `low` against two and a half each.
    assert!((result.statistic.value - 0.2).abs() <= 1e-12);
    edges.edge(
        "the levels of a category made from numbers of many digits, named in `levels:` as the numbers, one of them held by no row",
        "each number names the level `category` made of it, the figures those of the variable itself, and the level no row holds counts 0",
    );
}

// ----- the edge cases -----

fn go(script: &str) -> (i32, String, String) {
    let outcome = run(script);
    (
        outcome.exit_code,
        outcome.output.stdout,
        outcome.output.stderr,
    )
}

#[test]
fn proportions_of_zero_and_one_have_bounded_intervals() {
    let none = frame_of(vec![("y", trials(0, 10))]);
    let all = frame_of(vec![("y", trials(10, 10))]);
    for interval in ["wilson", "wald", "exact"] {
        let (r0, _) = call(
            proportion_test,
            &none,
            vec![(1, var("y")), (2, Value::Float(0.5)), (4, word(interval))],
        )
        .unwrap();
        let (lower, upper) = r0.estimate.as_ref().unwrap().ci.unwrap();
        assert_eq!(lower, 0.0, "{interval}");
        // Wald's interval collapses to a point at a proportion of 0 or 1, its known flaw.
        if interval == "wald" {
            assert_eq!(upper, 0.0);
        } else {
            assert!(upper > 0.0 && upper < 1.0, "{interval}: {upper}");
        }
        assert_eq!(r0.estimate.as_ref().unwrap().value, 0.0);
        let edge = zeff_validation::check("proportion_test", REFERENCE, "edge cases");
        edge.edge(
            &format!("no success in 10 trials, ci: {interval}"),
            if interval == "wald" {
                "the proportion is 0 and its interval is the point 0"
            } else {
                "the proportion is 0 and its interval runs from 0 to a limit below 1"
            },
        );
        let (r1, _) = call(
            proportion_test,
            &all,
            vec![(1, var("y")), (2, Value::Float(0.5)), (4, word(interval))],
        )
        .unwrap();
        let (lower, upper) = r1.estimate.as_ref().unwrap().ci.unwrap();
        assert_eq!(upper, 1.0, "{interval}");
        if interval == "wald" {
            assert_eq!(lower, 1.0);
        } else {
            assert!(lower > 0.0 && lower < 1.0, "{interval}: {lower}");
        }
        assert!(r1.statistic.value > 0.0 && r0.statistic.value < 0.0);
        edge.edge(
            &format!("10 successes in 10 trials, ci: {interval}"),
            if interval == "wald" {
                "the interval is the point 1"
            } else {
                "the interval runs from a limit above 0 to 1"
            },
        );
    }
}

#[test]
fn the_refusals_of_both_tests() {
    for (script, code, phrase) in [
        (
            "frame(y = [1, 2, 3]).proportion_test(y, p: 0.5)\n",
            "Z0401",
            "holds 2",
        ),
        (
            "frame(s = [\"a\", \"b\"]).proportion_test(s, p: 0.5)\n",
            "Z0401",
            "is a Str",
        ),
        (
            "frame(y = [true, false]).proportion_test(y, p: 1.5)\n",
            "Z0401",
            "between 0 and 1",
        ),
        (
            "frame(y = [true, false]).proportion_test(y)\n",
            "Z0401",
            "needs `p:`",
        ),
        (
            "frame(y = [true, false], g = [0, 1]).proportion_test(y, p: 0.5, group: g)\n",
            "Z0401",
            "not both",
        ),
        (
            "frame(y = [true, false, true, false], g = [0, 0, 1, 1]).proportion_test(y, group: g, ci: exact)\n",
            "Z0401",
            "no exact interval",
        ),
        (
            "frame(y = [true, false, true], g = [0, 1, 2]).proportion_test(y, group: g)\n",
            "Z0412",
            "has 3 levels",
        ),
        (
            "frame(y = [true, false], w = [1.5, 2.5]).proportion_test(y, p: 0.5, weights: w, weight_type: analytic)\n",
            "Z0401",
            "frequency weights, not analytic",
        ),
        (
            "frame(y = [true, false], w = [1, 2]).proportion_test(y, p: 0.5, weights: w)\n",
            "Z0411",
            "sampling weights",
        ),
        (
            "frame(y = [NA, NA]).proportion_test(y, p: 0.5)\n",
            "Z0219",
            "holds only `NA`",
        ),
        (
            "frame(a = [1, 2], b = [1, 2]).chi2_test(a, b, p: [0.5, 0.5])\n",
            "Z0401",
            "not both",
        ),
        (
            "frame(a = [1, 2]).chi2_test(a)\n",
            "Z0401",
            "needs a second variable",
        ),
        (
            "frame(a = [1, 1], b = [1, 2]).chi2_test(a, b)\n",
            "Z0401",
            "at least two values of `a`",
        ),
        (
            "frame(a = [1, 2, 3]).chi2_test(a, p: [0.5, 0.5])\n",
            "Z0401",
            "has 2 proportions, but `a` has 3 values: 1, 2, 3",
        ),
        (
            "frame(a = [1, 2]).chi2_test(a, p: [0.5, 0.3])\n",
            "Z0401",
            "sum to 0.8",
        ),
        (
            "frame(a = [1, 2]).chi2_test(a, p: [\"x\", \"y\"])\n",
            "Z0401",
            "holds a Str",
        ),
        (
            "frame(a = [1, 2], w = [1.5, 2.5]).chi2_test(a, p: [0.5, 0.5], weights: w, weight_type: analytic)\n",
            "Z0401",
            "frequency weights, not analytic",
        ),
    ] {
        let (exit, _, stderr) = go(script);
        assert_eq!(exit, 1, "{script}\n{stderr}");
        assert!(stderr.contains(code), "{script}\n{stderr}");
        assert!(stderr.contains(phrase), "{script}\n{stderr}");
        let function = if script.contains(".chi2_test(") {
            "chi2_test"
        } else {
            "proportion_test"
        };
        zeff_validation::check(function, REFERENCE, "edge cases")
            .edge(script.trim(), &format!("refused, {code}: {phrase}"));
    }
}

#[test]
fn an_empty_cell_warns_and_na_rows_are_dropped() {
    let (exit, stdout, stderr) = go(
        "let f = frame(a = [\"x\", \"x\", \"y\", \"y\", \"z\", NA], b = [1, 2, 1, 2, 1, 1])\nf.chi2_test(a, b)\n",
    );
    assert_eq!(exit, 0, "{stderr}");
    assert!(
        stderr.contains("warning[W0211]: 6 of 6 expected counts are below 5"),
        "{stderr}"
    );
    assert!(stderr.contains("1 row with NA in a dropped"), "{stderr}");
    assert!(stdout.contains("chi2(2) = 0.83   p = 0.659"), "{stdout}");
    zeff_validation::check("chi2_test", REFERENCE, "edge cases").edge(
        "an empty cell and a row with NA in a 3 × 2 table of five rows",
        "chi2(2) = 0.83, p = 0.659, with W0211: 6 of 6 expected counts are below 5; the NA row dropped and counted",
    );
}

// ----- properties -----

fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(40)))]
    #[test]
    fn swapping_the_groups_flips_the_sign_and_the_table_is_symmetric(
        outcomes in prop::collection::vec(any::<bool>(), 4..60),
        groups in prop::collection::vec(0i64..2, 4..60),
        k in 2u64..6,
    ) {
        let n = outcomes.len().min(groups.len());
        let y: Vec<Option<bool>> = outcomes[..n].iter().map(|b| Some(*b)).collect();
        let g: Vec<Option<i64>> = groups[..n].iter().map(|v| Some(*v)).collect();
        let swapped: Vec<Option<i64>> = g.iter().map(|v| v.map(|x| 1 - x)).collect();
        let frame = frame_of(vec![("y", Column::bools(y.clone())), ("g", Column::ints(g.clone())), ("h", Column::ints(swapped))]);
        let first = call(proportion_test, &frame, vec![(1, var("y")), (5, var("g"))]);
        let Ok((a, _)) = first else { return Ok(()); }; // one group only, or no trials: refused by design
        let (b, _) = call(proportion_test, &frame, vec![(1, var("y")), (5, var("h"))]).unwrap();
        prop_assert!((a.statistic.value + b.statistic.value).abs() <= 1e-9, "z {} and {}", a.statistic.value, b.statistic.value);
        prop_assert!((a.p_value - b.p_value).abs() <= 1e-12);
        let (la, ua) = a.estimate.as_ref().unwrap().ci.unwrap();
        let (lb, ub) = b.estimate.as_ref().unwrap().ci.unwrap();
        prop_assert!((la + ub).abs() <= 1e-9 && (ua + lb).abs() <= 1e-9, "intervals {:?} and {:?}", (la, ua), (lb, ub));
        // The cross-table's statistic does not depend on which variable is the row. An outcome
        // with one value has no cross-table, which `chi2_test` refuses by design.
        if y.iter().all(|b| *b == Some(true)) || y.iter().all(|b| *b == Some(false)) {
            return Ok(());
        }
        let yi: Vec<Option<i64>> = y.iter().map(|b| b.map(i64::from)).collect();
        let table = frame_of(vec![("y", Column::ints(yi)), ("g", Column::ints(g))]);
        let (ab, _) = call(chi2_test, &table, vec![(1, var("y")), (2, var("g"))]).unwrap();
        let (ba, _) = call(chi2_test, &table, vec![(1, var("g")), (2, var("y"))]).unwrap();
        prop_assert!((ab.statistic.value - ba.statistic.value).abs() <= 1e-9 * ab.statistic.value.abs().max(1.0));
        prop_assert_eq!(ab.statistic.df, ba.statistic.df);
        // Frequency weights of k on every row multiply chi-squared by k.
        let weights = Column::ints(vec![Some(k as i64); n]);
        let weighted = frame_of(vec![("y", table.table.column("y").unwrap().clone()), ("g", table.table.column("g").unwrap().clone()), ("w", weights)]);
        let (scaled, _) = call(chi2_test, &weighted, vec![(1, var("y")), (2, var("g")), (5, var("w")), (6, word("frequency"))]).unwrap();
        prop_assert!((scaled.statistic.value - k as f64 * ab.statistic.value).abs() <= 1e-9 * (k as f64 * ab.statistic.value).abs().max(1.0), "{} against {} × {}", scaled.statistic.value, k, ab.statistic.value);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(60)))]
    /// The test of fit counts each value the rows hold as a category of its own, however near
    /// two values lie and whatever they print as, and a list of `levels:` that names the same
    /// values as numbers, in the other order, gives the same statistic.
    #[test]
    fn a_fit_counts_each_value_apart_however_alike_two_print(
        picks in prop::collection::vec((0usize..4, 0u64..3), 6..40),
    ) {
        // Four values far apart, each with neighbours one and two units in the last place away:
        // the neighbours print as it does.
        const BASES: [f64; 4] = [0.1, 7.5, 1_000_000.1, 123_456.789];
        let values: Vec<f64> = picks
            .iter()
            .map(|(base, steps)| f64::from_bits(BASES[*base].to_bits() + steps))
            .collect();
        let mut distinct = values.clone();
        distinct.sort_by(f64::total_cmp);
        distinct.dedup();
        let k = distinct.len();
        prop_assume!(k >= 2);
        let n = values.len() as f64;
        let expected = n / k as f64;
        let statistic: f64 = distinct
            .iter()
            .map(|d| {
                let observed = values.iter().filter(|v| *v == d).count() as f64;
                (observed - expected) * (observed - expected) / expected
            })
            .sum();
        let frame = frame_of(vec![("x", Column::floats(values.iter().map(|v| Some(*v))).0)]);
        let shares = floats(&vec![1.0 / k as f64; k]);
        let (unnamed, _) = call(chi2_test, &frame, vec![(1, var("x")), (4, shares.clone())]).unwrap();
        prop_assert!((unnamed.statistic.value - statistic).abs() <= 1e-9 * statistic.max(1.0), "{} against {}", unnamed.statistic.value, statistic);
        prop_assert_eq!(unnamed.statistic.df[0], (k - 1) as f64);
        let reversed: Vec<f64> = distinct.iter().rev().copied().collect();
        let (named, _) = call(chi2_test, &frame, vec![(1, var("x")), (4, shares), (7, floats(&reversed))]).unwrap();
        prop_assert!((named.statistic.value - statistic).abs() <= 1e-9 * statistic.max(1.0), "{} against {}", named.statistic.value, statistic);
    }
}

// ----- the snapshots -----

#[test]
fn every_form_and_every_message() {
    let (exit, stdout, stderr) = go(
        "let wages = dataset(wages)\nwages.proportion_test(union, p: 0.3)\nwages.proportion_test(union, p: 0.3, correct: true, ci: exact, alternative: greater)\nwages.proportion_test(union, group: female)\nwages.proportion_test(union, group: female, ci: wald, correct: true, level: 0.99)\nwages.proportion_test(union, group: female, alternative: less)\nwages.chi2_test(industry, female)\nwages.chi2_test(union, female, correct: true)\nwages.chi2_test(female, p: [0.5, 0.5])\nlet small = frame(a = [\"x\", \"x\", \"y\", \"y\", \"z\"], b = [1, 2, 1, 2, 1])\nsmall.chi2_test(a, b)\nlet coin = frame(heads = [true, true, false, true, true, true, false, true, true, false], w = [1, 1, 1, 2, 1, 1, 1, 1, 1, 1])\ncoin.proportion_test(heads, p: 0.5, ci: exact)\ncoin.proportion_test(heads, p: 0.5, ci: wald, alternative: less)\ncoin.proportion_test(heads, p: 0.5, weights: w, weight_type: frequency)\n",
    );
    assert_eq!(exit, 0, "{stderr}");
    insta::assert_snapshot!("forms", format!("{stdout}---\n{stderr}"));
    let mut all = String::new();
    for script in [
        "frame(y = [1, 2, 3]).proportion_test(y, p: 0.5)\n",
        "frame(s = [\"a\", \"b\"]).proportion_test(s, p: 0.5)\n",
        "frame(y = [true, false]).proportion_test(y, p: 1.5)\n",
        "frame(y = [true, false]).proportion_test(y)\n",
        "frame(y = [true, false], g = [0, 1]).proportion_test(y, p: 0.5, group: g)\n",
        "frame(y = [true, false, true, false], g = [0, 0, 1, 1]).proportion_test(y, group: g, ci: exact)\n",
        "frame(y = [true, false], w = [1.5, 2.5]).proportion_test(y, p: 0.5, weights: w, weight_type: analytic)\n",
        "frame(a = [1, 2], b = [1, 2]).chi2_test(a, b, p: [0.5, 0.5])\n",
        "frame(a = [1, 2]).chi2_test(a)\n",
        "frame(a = [1, 1], b = [1, 2]).chi2_test(a, b)\n",
        "frame(a = [1, 2, 3]).chi2_test(a, p: [0.5, 0.5])\n",
        "frame(a = [1, 2]).chi2_test(a, p: [0.5, 0.3])\n",
        "frame(a = [1, 2]).chi2_test(a, p: [\"x\", \"y\"])\n",
        "frame(a = [1, 2], w = [1.5, 2.5]).chi2_test(a, p: [0.5, 0.5], weights: w, weight_type: analytic)\n",
    ] {
        let (exit, _, stderr) = go(script);
        assert_eq!(exit, 1, "{script}");
        all.push_str(&stderr);
        all.push('\n');
    }
    insta::assert_snapshot!("messages", all);
}
