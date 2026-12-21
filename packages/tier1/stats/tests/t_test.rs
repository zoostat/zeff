//! `t_test` (release 0.7.0, step 9; Language Reference, sections 4, 6 and 10.2; open decision
//! #91): the reference (`tests/reference/r/t_test.json`, R's `t.test` in its three forms on the
//! shipped wages and R's sleep data, the effect sizes by hand) within the closed-form class
//! through the package's own function; the edge cases of the checklist (zero variance, one row,
//! all `NA`) and the refusals; two properties (shifting both groups changes nothing but the
//! means; scaling scales the difference and its interval); and snapshots of every form and
//! every message.

use proptest::prelude::*;
use serde_json::Value as Json;
use zeff_columns::{Column, Table as Columns};
use zeff_core::runtime::{Args, CallContext, Fail, Files, Randomness};
use zeff_core::value::{Frame, TestResult, Value};
use zeff_diagnostics::{Diagnostic, Span};
use zeff_stats::t_test::t_test;
use zeff_testkit::{root, run};

struct NoFiles;

impl Files for NoFiles {
    fn read(&self, _: &str, _: Span, _: &str) -> Result<Vec<u8>, Fail> {
        unreachable!("no file is read")
    }
}

fn with_context<T>(f: impl FnOnce(&mut CallContext<'_>) -> T) -> T {
    let mut output = String::new();
    let mut messages: Vec<Diagnostic> = Vec::new();
    let mut random = Randomness::default();
    let mut ctx = CallContext {
        files: &NoFiles,
        script: "t.zeff",
        text: "d.t_test(x)",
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
    f(&mut ctx)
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

/// The arguments of `t_test` by slot: data, var, b, mu, group, equal_var, effect, paired,
/// alternative, level, weights, weight_type.
fn call(frame: &Frame, slots: Vec<(usize, Value)>) -> Result<TestResult, Fail> {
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
    with_context(|ctx| t_test(ctx, args)).map(|v| match v {
        Value::TestResult(r) => (*r).clone(),
        other => panic!("not a TestResult: {other:?}"),
    })
}

fn var(name: &str) -> Value {
    Value::Var(name.to_string())
}

fn word(w: &str) -> Value {
    Value::Word(w.to_string())
}

fn number(v: &Json) -> f64 {
    match v.as_str().unwrap() {
        "Inf" => f64::INFINITY,
        "-Inf" => f64::NEG_INFINITY,
        "NA" => f64::NAN,
        s => s.parse().unwrap(),
    }
}

fn reference() -> Json {
    let text = std::fs::read_to_string(root().join("tests/reference/r/t_test.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

/// Within the closed-form class: a relative 1e-6, with an absolute floor for values near zero
/// and for p-values deep in a tail, which both sides compute from their own tail functions.
fn close(got: f64, want: f64) -> bool {
    if got.is_infinite() || want.is_infinite() {
        return got == want;
    }
    (got - want).abs() <= 1e-6 * want.abs().max(1e-9)
}

/// The shipped wages, the columns the reference uses: lwage, female and union.
fn wages() -> Frame {
    let text =
        std::fs::read_to_string(root().join("packages/tier1/datasets/data/wages.csv")).unwrap();
    let mut lines = text.lines();
    let header: Vec<&str> = lines.next().unwrap().split(',').collect();
    let at = |name: &str| header.iter().position(|h| *h == name).unwrap();
    let (wage, female, union) = (at("wage"), at("female"), at("union"));
    let mut lwage = Vec::new();
    let mut f = Vec::new();
    let mut u = Vec::new();
    for line in lines {
        let cells: Vec<&str> = line.split(',').collect();
        lwage.push(match cells[wage] {
            "" | "NA" => None,
            w => Some(w.parse::<f64>().unwrap().ln()),
        });
        f.push(cells[female].parse::<i64>().ok());
        u.push(cells[union].parse::<i64>().ok());
    }
    frame_of(vec![
        ("lwage", Column::floats(lwage).0),
        ("female", Column::ints(f)),
        ("union", Column::ints(u)),
    ])
}

/// Compares a result with a case of the reference, each figure within the closed-form class
/// (a relative 1e-6, with a floor of 1e-15 for a figure at nought), and enters each in the
/// validation record under the dataset the case is of.
fn check(dataset: &str, case: &Json, result: &TestResult, mu: Option<f64>) {
    let name = case["name"].as_str().unwrap();
    let record = zeff_validation::check("t_test", "r/t_test.json", dataset);
    let want = |label: &str, got: f64, expected: f64| {
        record.close(&format!("{name}: {label}"), got, expected, 1e-6, 1e-15);
    };
    want("t", result.statistic.value, number(&case["statistic"]));
    want("df", result.statistic.df[0], number(&case["df"]));
    want("p", result.p_value, number(&case["p_value"]));
    let shift = mu.unwrap_or(0.0);
    let estimate = result.estimate.as_ref().unwrap();
    want(
        "estimate",
        estimate.value,
        number(&case["estimate"]) - shift,
    );
    let (lower, upper) = estimate.ci.unwrap();
    want("ci lower", lower, number(&case["ci_lower"]) - shift);
    want("ci upper", upper, number(&case["ci_upper"]) - shift);
    // The standard error of the difference is R's `t.test()$stderr` (open decision #171;
    // release 0.9.0, step 34), and t is the difference over it.
    let se = estimate
        .std_error
        .expect("a t-test has the standard error of its difference");
    want("std error", se, number(&case["stderr"]));
    assert!(
        (estimate.value / se - result.statistic.value).abs()
            <= 1e-9 * result.statistic.value.abs().max(1.0),
        "{name}: t is not the difference over its standard error"
    );
    if let Some(effect) = &result.effect {
        let key = if effect.label.starts_with("Cohen") {
            "d"
        } else {
            "g"
        };
        want(key, effect.value, number(&case[key]));
        let (el, eu) = effect.ci.unwrap();
        let ci = case[format!("{key}_ci")].as_array().unwrap();
        want("effect ci lower", el, number(&ci[0]));
        want("effect ci upper", eu, number(&ci[1]));
    }
}

// ----- the reference -----

#[test]
fn the_three_forms_agree_with_t_test_on_the_wages() {
    let r = reference();
    let w = wages();
    let cases = r["wages"].as_array().unwrap();
    let by_name = |name: &str| {
        cases
            .iter()
            .find(|c| c["name"] == name)
            .unwrap_or_else(|| panic!("no case {name}"))
    };
    check(
        "wages",
        by_name("welch_female"),
        &call(&w, vec![(1, var("lwage")), (4, var("female"))]).unwrap(),
        None,
    );
    check(
        "wages",
        by_name("welch_female_less"),
        &call(
            &w,
            vec![(1, var("lwage")), (4, var("female")), (8, word("less"))],
        )
        .unwrap(),
        None,
    );
    check(
        "wages",
        by_name("pooled_union_99"),
        &call(
            &w,
            vec![
                (1, var("lwage")),
                (4, var("union")),
                (5, Value::Bool(true)),
                (6, word("d")),
                (9, Value::Float(0.99)),
            ],
        )
        .unwrap(),
        None,
    );
    check(
        "wages",
        by_name("welch_union_greater_90"),
        &call(
            &w,
            vec![
                (1, var("lwage")),
                (4, var("union")),
                (8, word("greater")),
                (9, Value::Float(0.90)),
            ],
        )
        .unwrap(),
        None,
    );
    check(
        "wages",
        by_name("mu3_greater"),
        &call(
            &w,
            vec![
                (1, var("lwage")),
                (3, Value::Float(3.0)),
                (8, word("greater")),
            ],
        )
        .unwrap(),
        Some(3.0),
    );
    check(
        "wages",
        by_name("mu3_90"),
        &call(
            &w,
            vec![
                (1, var("lwage")),
                (3, Value::Float(3.0)),
                (9, Value::Float(0.9)),
            ],
        )
        .unwrap(),
        Some(3.0),
    );
    check(
        "wages",
        by_name("mu0"),
        &call(&w, vec![(1, var("lwage"))]).unwrap(),
        Some(0.0),
    );
}

#[test]
fn the_paired_form_agrees_with_t_test_on_the_sleep_data() {
    let r = reference();
    let a: Vec<Option<f64>> = r["sleep_a"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| Some(number(v)))
        .collect();
    let b: Vec<Option<f64>> = r["sleep_b"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| Some(number(v)))
        .collect();
    let frame = frame_of(vec![("a", Column::floats(a).0), ("b", Column::floats(b).0)]);
    let cases = r["sleep"].as_array().unwrap();
    check(
        "sleep",
        &cases[0],
        &call(
            &frame,
            vec![(1, var("a")), (2, var("b")), (7, Value::Bool(true))],
        )
        .unwrap(),
        None,
    );
    check(
        "sleep",
        &cases[1],
        &call(
            &frame,
            vec![
                (1, var("a")),
                (2, var("b")),
                (7, Value::Bool(true)),
                (8, word("less")),
            ],
        )
        .unwrap(),
        None,
    );
    check(
        "sleep",
        &cases[2],
        &call(
            &frame,
            vec![
                (1, var("a")),
                (2, var("b")),
                (7, Value::Bool(true)),
                (8, word("greater")),
                (9, Value::Float(0.99)),
            ],
        )
        .unwrap(),
        None,
    );
}

#[test]
fn frequency_weights_replicate_rows() {
    let r = reference();
    let frame = frame_of(vec![
        ("x", Column::floats(vec![Some(1.0), Some(2.0), Some(4.0)]).0),
        ("f", Column::ints(vec![Some(2), Some(1), Some(3)])),
    ]);
    let result = call(
        &frame,
        vec![
            (1, var("x")),
            (3, Value::Float(1.0)),
            (10, var("f")),
            (11, word("frequency")),
        ],
    )
    .unwrap();
    check("weighted rows", &r["weighted"], &result, Some(1.0));
    assert_eq!(result.n, 6);
    // Analytic weights all equal are no weights at all.
    let unweighted = call(&frame, vec![(1, var("x"))]).unwrap();
    let analytic = frame_of(vec![
        ("x", Column::floats(vec![Some(1.0), Some(2.0), Some(4.0)]).0),
        ("w", Column::floats(vec![Some(0.5), Some(0.5), Some(0.5)]).0),
    ]);
    let weighted = call(
        &analytic,
        vec![(1, var("x")), (10, var("w")), (11, word("analytic"))],
    )
    .unwrap();
    assert!(close(weighted.statistic.value, unweighted.statistic.value));
    assert!(close(weighted.p_value, unweighted.p_value));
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
fn zero_variance_one_row_and_all_na_are_refused_with_their_reasons() {
    for (script, code, phrase) in [
        (
            "frame(x = [2, 2, 2, 2]).t_test(x)\n",
            "Z0401",
            "all equal, so the t statistic is undefined",
        ),
        (
            "frame(x = [2.5]).t_test(x)\n",
            "Z0401",
            "at least two values of x, but there is one",
        ),
        (
            "frame(x = [NA, NA, 1.5]).t_test(x)\n",
            "Z0401",
            "at least two values of x, but there is one",
        ),
        (
            "frame(x = [1, 2, 3, 4], g = [0, 0, 1, 1]).where(x > 2).t_test(x, group: g)\n",
            "Z0412",
            "has one level",
        ),
        (
            "frame(x = [1, 2, 3, 4], g = [0, 1, 2, 3]).t_test(x, group: g)\n",
            "Z0412",
            "has 4 levels",
        ),
        (
            "frame(x = [1, 2, 3, 4], g = [0, 0, 1, 1]).t_test(x, group: g, mu: 1)\n",
            "Z0401",
            "neither `mu:` nor `paired:`",
        ),
        (
            "frame(x = [1, 2, 3, 4], y = [1, 2, 3, 5]).t_test(x, y)\n",
            "Z0401",
            "needs `paired: true`",
        ),
        (
            "frame(x = [1, 2, 3, 4]).t_test(x, paired: true)\n",
            "Z0401",
            "needs two variables",
        ),
        (
            "frame(x = [1, 2, 3, 4], w = [1, 1, 2, 2]).t_test(x, weights: w)\n",
            "Z0411",
            "sampling weights",
        ),
        (
            "frame(s = [\"a\", \"b\"]).t_test(s)\n",
            "Z0401",
            "must be a Bool, Int or Float variable",
        ),
        (
            "frame(x = [1, 2, 3]).t_test(x, level: 1.5)\n",
            "Z0401",
            "between 0 and 1",
        ),
    ] {
        let (exit, _, stderr) = go(script);
        assert_eq!(exit, 1, "{script}\n{stderr}");
        assert!(stderr.contains(code), "{script}\n{stderr}");
        assert!(stderr.contains(phrase), "{script}\n{stderr}");
        zeff_validation::check("t_test", "r/t_test.json", "edge cases")
            .edge(script.trim(), &format!("refused, {code}: {phrase}"));
    }
    // All `NA` in one group is the group's shortage, named.
    let (exit, _, stderr) = go("frame(x = [1, 2, NA, NA], g = [0, 0, 1, 1]).t_test(x, group: g)\n");
    assert_eq!(exit, 1);
    assert!(
        stderr.contains("at least two values of x in g=1, but there is none"),
        "{stderr}"
    );
}

#[test]
fn na_rows_are_dropped_and_counted_once() {
    let (exit, stdout, stderr) = go(
        "let f = frame(x = [1.5, NA, 2.5, 4.0, 3.5, NA, 1.0], g = [0, 0, 0, 1, 1, 1, NA])\nf.t_test(x, group: g)\n",
    );
    assert_eq!(exit, 0, "{stderr}");
    assert!(
        stderr.contains("3 rows with NA in x or g dropped"),
        "{stderr}"
    );
    let row = |level: &str| -> Vec<String> {
        stdout
            .lines()
            .find(|l| l.starts_with(&format!("  {level} ")))
            .unwrap_or_else(|| panic!("no row {level} in {stdout}"))
            .split_whitespace()
            .map(str::to_string)
            .collect()
    };
    assert_eq!(row("g=0"), vec!["g=0", "2", "2.000", "0.707"]);
    assert_eq!(row("g=1"), vec!["g=1", "2", "3.750", "0.354"]);
}

// ----- the methods that read a result -----

/// A number as a script prints it: `Inf`, `-Inf` and `NA` as the reference file writes them.
fn printed_number(text: &str) -> f64 {
    match text.trim() {
        "Inf" => f64::INFINITY,
        "-Inf" => f64::NEG_INFINITY,
        "NA" => f64::NAN,
        s => s.parse().unwrap_or_else(|_| panic!("not a number: {s:?}")),
    }
}

/// A limit of the reference as `ci()` writes one: at the decimals of the limit it printed.
fn at_the_decimals_of(printed: &str, want: f64) -> String {
    if want.is_infinite() {
        return if want > 0.0 { "Inf" } else { "-Inf" }.to_string();
    }
    let decimals = printed.split_once('.').map_or(0, |(_, d)| d.len());
    format!("{want:.decimals$}")
}

/// The methods that read a test's result (`statistic`, `df`, `p_values`, `effect_size`,
/// `n_obs`, `estimates`, `ci`, `h0`, `h1` and `alternative`; open decision #94), through a
/// script on the wages and on the sleep data. Each number is printed in full and compared with
/// the figure the reference holds for the same case, within the closed-form class as `check`
/// above compares it; the limits of `ci()` at the decimals it prints; the sentences and the
/// word with what is written here. Each comparison is entered in the validation record under
/// the method that gave the value.
#[test]
fn the_methods_of_a_result_give_the_figures_of_the_reference() {
    let r = reference();
    let list = |key: &str| -> String {
        r[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let wages = "let w = dataset(wages).add(lwage = log(wage))\n".to_string();
    let sleep = format!(
        "let w = frame(a = [{}], b = [{}])\n",
        list("sleep_a"),
        list("sleep_b")
    );
    let case_of = |dataset: &str, name: &str| -> Json {
        r[dataset]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == name)
            .unwrap_or_else(|| panic!("no case {name}"))
            .clone()
    };
    // The dataset, its frame, the call, the case of the reference, the effect size the call
    // asks for, the title of `ci()`, the word of the alternative and the two sentences.
    for (dataset, data, call, name, effect, title, alternative, h0, h1) in [
        (
            "wages",
            &wages,
            "w.t_test(lwage, group: female)",
            "welch_female",
            Some(("Hedges' g", "g")),
            "ci: 95%",
            "two_sided",
            "the population means of lwage are equal in male and female",
            "the population means of lwage differ between male and female",
        ),
        (
            "wages",
            &wages,
            "w.t_test(lwage, group: union, equal_var: true, effect: d, level: 0.99)",
            "pooled_union_99",
            Some(("Cohen's d", "d")),
            "ci: 99%",
            "two_sided",
            "the population means of lwage are equal in no and yes",
            "the population means of lwage differ between no and yes",
        ),
        (
            "sleep",
            &sleep,
            "w.t_test(a, b, paired: true)",
            "paired",
            None,
            "ci: 95%",
            "two_sided",
            "the population mean of the paired differences a − b is 0",
            "the population mean of the paired differences a − b is not 0",
        ),
        (
            "sleep",
            &sleep,
            "w.t_test(a, b, paired: true, alternative: less)",
            "paired_less",
            None,
            "ci: 95%",
            "less",
            "the population mean of the paired differences a − b is 0",
            "the population mean of the paired differences a − b is less than 0",
        ),
    ] {
        let case = case_of(dataset, name);
        let mut script = format!(
            "{data}let t = {call}\n\
             print(to(t.statistic(), Str))\n\
             print(to(t.df()[1], Str))\n\
             print(to(t.p_values(), Str))\n\
             print(to(t.effect_size(), Str))\n\
             print(t.n_obs())\n\
             print(t.alternative())\n\
             print(t.h0())\n\
             print(t.h1())\n\
             let e = t.estimates()\n\
             print(e.n_rows())\n\
             let difference = e.where(!is_missing(statistic))\n"
        );
        for column in [
            "estimate",
            "std_error",
            "statistic",
            "df",
            "p_value",
            "ci_lower",
            "ci_upper",
        ] {
            script.push_str(&format!("print(to(difference.max({column}), Str))\n"));
        }
        if effect.is_some() {
            // The row of the effect size is the one with no statistic of its own.
            script.push_str("let size = e.where(is_missing(statistic))\n");
            for column in ["estimate", "ci_lower", "ci_upper"] {
                script.push_str(&format!("print(to(size.max({column}), Str))\n"));
            }
        }
        script.push_str("t.ci()\n");
        let (exit, stdout, stderr) = go(&script);
        assert_eq!(exit, 0, "{script}\n{stderr}");
        let lines: Vec<&str> = stdout.lines().collect();
        let figure = |key: &str| number(&case[key]);
        let record = |method: &str| zeff_validation::check(method, "r/t_test.json", dataset);
        let stored =
            |method: &str| zeff_validation::check(method, zeff_validation::STORED, dataset);
        let close = |method: &str, label: &str, line: &str, want: f64| {
            record(method).close(
                &format!("{name}: {label}"),
                printed_number(line),
                want,
                1e-6,
                1e-15,
            );
        };

        close("statistic", "t", lines[0], figure("statistic"));
        close("df", "df", lines[1], figure("df"));
        close("p_values", "p", lines[2], figure("p_value"));
        match effect {
            Some((label, key)) => close("effect_size", label, lines[3], figure(key)),
            // A paired test prints no effect size, and the method says so.
            None => {
                assert_eq!(lines[3], "NA", "{name}");
                zeff_validation::check("effect_size", "r/t_test.json", "edge cases").edge(
                    &format!("{call}.effect_size(), a test that prints no effect size"),
                    "NA",
                );
            }
        }
        // The observations: both groups together, or the pairs.
        let n = match case.get("n") {
            Some(n) => n.as_u64().unwrap(),
            None => case["n1"].as_u64().unwrap() + case["n2"].as_u64().unwrap(),
        };
        record("n_obs").same(&format!("{name}: n"), lines[4], n.to_string().as_str());
        stored("alternative").same(&format!("{name}: the word"), lines[5], alternative);
        stored("h0").same(&format!("{name}: the sentence"), lines[6], h0);
        stored("h1").same(&format!("{name}: the sentence"), lines[7], h1);

        // `estimates()`: a row for the difference, and one for the effect size where there is one.
        assert_eq!(lines[8], if effect.is_some() { "2" } else { "1" }, "{name}");
        for (line, label, key) in [
            (9, "difference", "estimate"),
            (10, "std error", "stderr"),
            (11, "t", "statistic"),
            (12, "df", "df"),
            (13, "p", "p_value"),
            (14, "ci lower", "ci_lower"),
            (15, "ci upper", "ci_upper"),
        ] {
            close("estimates", label, lines[line], figure(key));
        }
        let mut next = 16;
        if let Some((label, key)) = effect {
            let limits = case[format!("{key}_ci")].as_array().unwrap();
            close("estimates", label, lines[16], figure(key));
            close(
                "estimates",
                &format!("{label}, ci lower"),
                lines[17],
                number(&limits[0]),
            );
            close(
                "estimates",
                &format!("{label}, ci upper"),
                lines[18],
                number(&limits[1]),
            );
            next = 19;
        }

        // `ci()`: the title with the level the test was made at, then a row for each interval,
        // its two limits the last two words of the row.
        assert_eq!(lines[next], title, "{name}");
        let limits_of = |starts: &str| -> (String, String) {
            let row = lines[next + 1..]
                .iter()
                .find(|l| l.trim_start().starts_with(starts))
                .unwrap_or_else(|| panic!("{name}: no row {starts} in {stdout}"));
            let mut words = row.split_whitespace().rev();
            let upper = words.next().unwrap().to_string();
            (words.next().unwrap().to_string(), upper)
        };
        let ci = |label: &str, got: &str, want: f64| {
            record("ci").same(
                &format!("{name}: {label}, at the decimals printed"),
                got,
                at_the_decimals_of(got, want).as_str(),
            );
        };
        let (lower, upper) = limits_of("difference");
        ci("lower", &lower, figure("ci_lower"));
        ci("upper", &upper, figure("ci_upper"));
        if let Some((label, key)) = effect {
            let limits = case[format!("{key}_ci")].as_array().unwrap();
            let (lower, upper) = limits_of(label);
            ci(&format!("{label}, lower"), &lower, number(&limits[0]));
            ci(&format!("{label}, upper"), &upper, number(&limits[1]));
        }
    }
}

/// What the methods do at their boundaries, each asserted and entered in the validation record
/// as an edge case: a result that has not what is asked for, a term named where the result has
/// no rows, another level than the test was made at, and a receiver that is no test's result.
#[test]
fn the_edge_cases_of_the_methods_of_a_result() {
    let edge = |method: &str| {
        // The sentences and the word are held by what the tests write out; the numbers by the
        // reference file.
        let reference = match method {
            "h0" | "h1" | "alternative" => zeff_validation::STORED,
            _ => "r/t_test.json",
        };
        zeff_validation::check(method, reference, "edge cases")
    };
    let prints = |script: &str, expected: &str| {
        let (exit, stdout, stderr) = go(script);
        assert_eq!(exit, 0, "{script}\n{stderr}");
        assert_eq!(stdout, expected, "{script}\n{stderr}");
    };
    let refuses = |script: &str, code: &str, phrase: &str| {
        let (exit, _, stderr) = go(script);
        assert_eq!(exit, 1, "{script}\n{stderr}");
        assert!(
            stderr.contains(&format!("error[{code}]")),
            "{script}\n{stderr}"
        );
        assert!(stderr.contains(phrase), "{script}\n{stderr}");
    };

    // A test of one sample prints no effect size: `NA`, and no row for it in `estimates()`.
    let one = "let t = frame(x = [1.0, 2.0, 4.0, 3.5]).t_test(x, mu: 1)\n";
    prints(&format!("{one}print(t.effect_size())\n"), "NA\n");
    edge("effect_size").edge(
        "frame(x = [1.0, 2.0, 4.0, 3.5]).t_test(x, mu: 1).effect_size(), a test of one sample",
        "NA",
    );
    prints(&format!("{one}print(t.estimates().n_rows())\n"), "1\n");
    edge("estimates").edge(
        "frame(x = [1.0, 2.0, 4.0, 3.5]).t_test(x, mu: 1).estimates(), a test with no effect size",
        "one row, of the difference",
    );

    // An exact test has no statistic, and a statistic that is no t, F or chi-squared has no
    // degrees of freedom; a test with no estimate has no interval.
    let exact = "let t = frame(a = [1, 0, 1, 0, 1, 1], b = [1, 0, 0, 1, 0, 0]).mcnemar_test(a, b, method: exact)\n";
    prints(
        &format!("{exact}print(t.statistic())\nprint(t.df())\n"),
        "NA\nNA\n",
    );
    edge("statistic").edge(
        "mcnemar_test(a, b, method: exact).statistic(), an exact test",
        "NA",
    );
    edge("df").edge(
        "mcnemar_test(a, b, method: exact).df(), an exact test",
        "NA",
    );
    let shapiro = "let t = frame(x = [1.2, 3.4, 2.2, 2.9, 5.1, 4.4]).shapiro_test(x)\n";
    prints(
        &format!("{shapiro}print(t.df())\nprint(t.ci())\n"),
        "NA\nNA\n",
    );
    edge("df").edge(
        "shapiro_test(x).df(), a statistic with no degrees of freedom",
        "NA",
    );
    edge("ci").edge("shapiro_test(x).ci(), a test with no estimate", "NA");

    // The observations are the rows used: those with `NA` are left out, and under frequency
    // weights a row counts as many times as its weight.
    prints(
        "let f = frame(x = [1.5, NA, 2.5, 4.0, 3.5, NA, 1.0], g = [0, 0, 0, 1, 1, 1, NA])\nprint(f.t_test(x, group: g).n_obs())\n",
        "4\n",
    );
    edge("n_obs").edge(
        "seven rows, three of them with NA in the variable or the group",
        "4, the rows used",
    );
    prints(
        "let w = frame(x = [1.0, 2.0, 4.0], f = [2, 1, 3])\nprint(w.t_test(x, mu: 1, weights: f, weight_type: frequency).n_obs())\n",
        "6\n",
    );
    edge("n_obs").edge(
        "three rows with frequency weights 2, 1 and 3",
        "6, the sum of the weights",
    );

    // A term named, where the result of a t-test has no rows to name.
    let two = "let t = frame(x = [1.5, 2.5, 2.0, 4.0, 3.5, 5.0], g = [0, 0, 0, 1, 1, 1]).t_test(x, group: g)\n";
    for method in ["statistic", "df", "p_values", "effect_size", "ci"] {
        refuses(
            &format!("{two}t.{method}(x)\n"),
            "Z0414",
            "`x` names a term, but a test's result has no terms",
        );
        edge(method).edge(
            &format!("t_test(x, group: g).{method}(x), a term named on a result with no rows"),
            "refused, Z0414: a test's result has no terms",
        );
    }
    refuses(
        &format!("{two}t.estimates(x)\n"),
        "Z0407",
        "`estimates` takes 0 arguments, but more were given",
    );
    edge("estimates").edge(
        "t_test(x, group: g).estimates(x), a term named",
        "refused, Z0407: `estimates` takes 0 arguments",
    );

    // The intervals of a test are those it was made at.
    refuses(
        &format!("{two}t.ci(level: 0.9)\n"),
        "Z0401",
        "`ci` of a test's result gives the intervals the test was made at, 95%, not at 90%",
    );
    edge("ci").edge(
        "t_test(x, group: g).ci(level: 0.9), another level than the test was made at",
        "refused, Z0401: the intervals the test was made at, 95%, not at 90%",
    );

    // A regression is no test's result: its values are read by term.
    let fit = "let m = frame(x = [1, 2, 3, 4, 5], y = [1.1, 1.9, 3.2, 3.9, 5.3]).reg(y ~ x)\n";
    for method in ["statistic", "df", "effect_size", "h0", "h1", "alternative"] {
        refuses(
            &format!("{fit}m.{method}()\n"),
            "Z0401",
            &format!("`{method}` cannot be called on a RegFit"),
        );
        edge(method).edge(
            &format!("reg(y ~ x).{method}(), a regression"),
            &format!("refused, Z0401: `{method}` cannot be called on a RegFit"),
        );
    }
    // A test of a regression's coefficients prints no hypotheses in words.
    prints(
        &format!("{fit}let t = m.test(x == 0)\nprint(t.h0())\nprint(t.h1())\n"),
        "NA\nNA\n",
    );
    for method in ["h0", "h1"] {
        edge(method).edge(
            &format!("reg(y ~ x).test(x == 0).{method}(), a result that prints no hypotheses"),
            "NA",
        );
    }
}

// ----- two properties -----

fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

fn two_group_frame(a: &[f64], b: &[f64]) -> Frame {
    let mut x = Vec::new();
    let mut g = Vec::new();
    for v in a {
        x.push(Some(*v));
        g.push(Some(0));
    }
    for v in b {
        x.push(Some(*v));
        g.push(Some(1));
    }
    frame_of(vec![("x", Column::floats(x).0), ("g", Column::ints(g))])
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(40)))]
    #[test]
    fn shifting_both_groups_changes_nothing_but_the_means_and_scaling_scales_the_difference(
        a in prop::collection::vec(-50.0f64..50.0, 3..25),
        b in prop::collection::vec(-50.0f64..50.0, 3..25),
        shift in -1000.0f64..1000.0,
        scale in 0.01f64..100.0,
    ) {
        let base = call(&two_group_frame(&a, &b), vec![(1, var("x")), (4, var("g"))]);
        let Ok(base) = base else { return Ok(()); }; // constant data, refused by design
        let shifted_a: Vec<f64> = a.iter().map(|v| v + shift).collect();
        let shifted_b: Vec<f64> = b.iter().map(|v| v + shift).collect();
        let shifted = call(&two_group_frame(&shifted_a, &shifted_b), vec![(1, var("x")), (4, var("g"))]).unwrap();
        let tol = |x: f64| 1e-6 * x.abs().max(1.0);
        prop_assert!((shifted.statistic.value - base.statistic.value).abs() <= tol(base.statistic.value) * 1e3, "t {} against {}", shifted.statistic.value, base.statistic.value);
        prop_assert!((shifted.p_value - base.p_value).abs() <= 1e-6, "p {} against {}", shifted.p_value, base.p_value);
        let (e0, e1) = (base.estimate.as_ref().unwrap().value, shifted.estimate.as_ref().unwrap().value);
        prop_assert!((e0 - e1).abs() <= tol(e0) * 1e3, "difference {} against {}", e1, e0);
        prop_assert!((base.effect.as_ref().unwrap().value - shifted.effect.as_ref().unwrap().value).abs() <= 1e-6 * 1e3);
        let scaled_a: Vec<f64> = a.iter().map(|v| v * scale).collect();
        let scaled_b: Vec<f64> = b.iter().map(|v| v * scale).collect();
        let scaled = call(&two_group_frame(&scaled_a, &scaled_b), vec![(1, var("x")), (4, var("g"))]).unwrap();
        prop_assert!((scaled.statistic.value - base.statistic.value).abs() <= tol(base.statistic.value), "t under scaling");
        let scaled_estimate = scaled.estimate.as_ref().unwrap();
        prop_assert!((scaled_estimate.value - e0 * scale).abs() <= tol(e0 * scale), "difference under scaling");
        let (l0, u0) = base.estimate.as_ref().unwrap().ci.unwrap();
        let (l1, u1) = scaled_estimate.ci.unwrap();
        prop_assert!((l1 - l0 * scale).abs() <= tol(l0 * scale) && (u1 - u0 * scale).abs() <= tol(u0 * scale), "interval under scaling");
        prop_assert!((scaled.effect.as_ref().unwrap().value - base.effect.as_ref().unwrap().value).abs() <= 1e-6, "g under scaling");
    }
}

// ----- the snapshots -----

#[test]
fn every_form_and_every_message() {
    let (exit, stdout, stderr) = go(
        "let wages = dataset(wages).add(lwage = log(wage))\nwages.t_test(lwage, group: female)\nwages.t_test(lwage, mu: 3, alternative: greater)\nwages.t_test(lwage, group: union, equal_var: true, effect: d, level: 0.99)\nwages.t_test(lwage, group: female, alternative: less)\nlet pairs = frame(before = [0.7, -1.6, -0.2, -1.2, -0.1, 3.4, 3.7, 0.8, 0.0, 2.0], after = [1.9, 0.8, 1.1, 0.1, -0.1, 4.4, 5.5, 1.6, 4.6, 3.4])\npairs.t_test(before, after, paired: true)\npairs.t_test(before, after, paired: true, alternative: less, level: 0.9)\nlet w = frame(x = [1.0, 2.0, 4.0], f = [2, 1, 3])\nw.t_test(x, mu: 1, weights: f, weight_type: frequency)\nlet g = frame(x = [1.5, 2.5, 2.0, 4.0, 3.5, 5.0], s = [\"a\", \"a\", \"a\", \"b\", \"b\", \"b\"])\ng.t_test(x, group: s)\n",
    );
    assert_eq!(exit, 0, "{stderr}");
    insta::assert_snapshot!("forms", format!("{stdout}---\n{stderr}"));
    let mut all = String::new();
    for script in [
        "frame(x = [2, 2, 2, 2]).t_test(x)\n",
        "frame(x = [2.5]).t_test(x)\n",
        "frame(x = [1, 2, 3, 4], g = [0, 1, 2, 3]).t_test(x, group: g)\n",
        "frame(x = [1, 2, 3, 4], g = [0, 0, 1, 1]).t_test(x, group: g, mu: 1)\n",
        "frame(x = [1, 2, 3, 4], y = [1, 2, 3, 5]).t_test(x, y)\n",
        "frame(x = [1, 2, 3, 4]).t_test(x, paired: true)\n",
        "frame(x = [1, 2, 3, 4], y = [1, 2, 3, 5]).t_test(x, y, paired: true, mu: 2)\n",
        "frame(x = [1, 2, 3, 4], w = [1, 1, 2, 2]).t_test(x, weights: w)\n",
        "frame(s = [\"a\", \"b\"]).t_test(s)\n",
        "frame(x = [1, 2, 3]).t_test(x, level: 1.5)\n",
        "frame(x = [1, 2, 3]).t_test(y)\n",
    ] {
        let (exit, _, stderr) = go(script);
        assert_eq!(exit, 1, "{script}");
        all.push_str(&stderr);
        all.push('\n');
    }
    insta::assert_snapshot!("messages", all);
}
