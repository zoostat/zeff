//! `fit.calibration(bins:)` (catalogue row 702; open decision #218, the second move; release
//! 0.10.0, step 38): the calibration table of a binary fit against R on the cases of
//! `tests/reference/r/calibration.json` (the groups of `hoslem.test` and the Hosmer–Lemeshow
//! statistic, written out in base R two ways), with fewer groups where fitted probabilities
//! tie and under frequency weights; then the printed forms and every refusal through the
//! engine.

use serde_json::Value as Json;
use std::rc::Rc;
use zeff_columns::Table;
use zeff_core::runtime::{Args, CallContext, Fail, Files, Randomness};
use zeff_core::value::{Fit, Frame, TestResult, Value};
use zeff_diagnostics::{Diagnostic, Source, Sources, Span};
use zeff_glm::calibration::calibration;
use zeff_testkit::{formula, root, run};

struct NoFiles;

impl Files for NoFiles {
    fn read(&self, _: &str, _: Span, _: &str) -> Result<Vec<u8>, Fail> {
        unreachable!("no file is read")
    }
}

/// A body called with `values`, in a context of its own.
fn call(body: zeff_core::runtime::Body, script: &str, values: Vec<Option<Value>>) -> Value {
    let mut output = String::new();
    let mut messages: Vec<Diagnostic> = Vec::new();
    let mut random = Randomness::default();
    let mut sources = Sources::new();
    sources.add(Source::new("t.zeff", script));
    let spans = vec![Some(Span::new(0, 1)); values.len()];
    let mut ctx = CallContext {
        files: &NoFiles,
        script: "t.zeff",
        text: script,
        columns_used: Vec::new(),
        frame: None,
        group_rows: None,
        callee_span: Span::new(0, 1),
        arg_spans: spans,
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
    match body(
        &mut ctx,
        Args {
            values,
            rest: Vec::new(),
            definitions: Vec::new(),
        },
    ) {
        Ok(value) => value,
        Err(e) => panic!("{}", e.render(&sources)),
    }
}

/// `glm` through its body: data, formula, family, link, fe, se, cluster, weights, weight_type,
/// level.
fn fit(table: &Table, text: &str, link: &str, weights: Option<(&str, &str)>) -> Rc<Fit> {
    let values = vec![
        Some(Value::Frame(Frame::new(table.clone()))),
        Some(Value::Formula(formula(text))),
        Some(Value::Word("binomial".to_string())),
        Some(Value::Word(link.to_string())),
        None,
        None,
        None,
        weights.map(|(name, _)| Value::Var(name.to_string())),
        weights.map(|(_, kind)| Value::Word(kind.to_string())),
        Some(Value::Float(0.95)),
    ];
    match call(
        zeff_glm::binary::glm,
        "d.glm(y ~ x, family: binomial)",
        values,
    ) {
        Value::Fit(fit) => fit,
        other => panic!("not a fit: {other:?}"),
    }
}

/// `fit.calibration(bins:)` through the function's body.
fn calibration_of(fit: &Rc<Fit>, bins: i64) -> Rc<TestResult> {
    let values = vec![Some(Value::Fit(Rc::clone(fit))), Some(Value::Int(bins))];
    match call(calibration, "m.calibration(bins: 10)", values) {
        Value::TestResult(result) => result,
        other => panic!("not a result: {other:?}"),
    }
}

fn text(value: &Json) -> &str {
    value
        .as_str()
        .unwrap_or_else(|| panic!("not text: {value}"))
}

fn number(value: &Json) -> f64 {
    text(value).parse().unwrap()
}

fn numbers(value: &Json) -> Vec<f64> {
    value.as_array().unwrap().iter().map(number).collect()
}

/// The reference file of the calibration table.
const REFERENCE: &str = "r/calibration.json";

#[test]
fn the_table_and_the_statistic_agree_with_r() {
    let file = root().join("tests/reference/r/calibration.json");
    let reference: Json = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let cases = reference["cases"].as_object().unwrap();
    assert_eq!(cases.len(), 6);
    let mut worst: f64 = 0.0;
    for (key, case) in cases {
        // The validation record: each case under the shipped frame it is fitted to.
        let record = zeff_validation::check("calibration", REFERENCE, text(&case["frame"]));
        let table = zeff_datasets::table(text(&case["frame"])).expect("a shipped frame");
        let table = match case["first_rows"].as_u64().unwrap() {
            0 => table,
            first => table.head(first as usize),
        };
        let weights = text(&case["weights"]);
        let weights = (!weights.is_empty()).then_some((weights, "frequency"));
        let fitted = fit(&table, text(&case["formula"]), text(&case["link"]), weights);
        let asked = case["asked"].as_i64().unwrap();
        let result = calibration_of(&fitted, asked);
        record.same(
            &format!("{key}: N"),
            &(result.n as u64),
            &case["observations"].as_u64().unwrap(),
        );
        // The groups: as many as R made, each with its rows, its ones and its expected ones.
        let found = zeff_glm::calibration::calibrate(
            &fitted_probabilities(&fitted),
            &fitted.likelihood.as_ref().unwrap().outcome,
            fitted.weights.as_deref(),
            asked as usize,
        );
        record.same(
            &format!("{key}: the groups"),
            &(found.groups.len() as u64),
            &case["groups"].as_u64().unwrap(),
        );
        let (n, ones, expected) = (
            numbers(&case["n"]),
            numbers(&case["ones"]),
            numbers(&case["expected"]),
        );
        let (low, high) = (numbers(&case["low"]), numbers(&case["high"]));
        for (k, group) in found.groups.iter().enumerate() {
            record.same(
                &format!("{key}, group {}: the rows and the ones", k + 1),
                &(group.n, group.ones),
                &(n[k], ones[k]),
            );
            for (what, ours, theirs) in [
                ("expected", group.expected, expected[k]),
                ("lowest", group.low, low[k]),
                ("highest", group.high, high[k]),
            ] {
                record.close(
                    &format!("{key}, group {}: {what}", k + 1),
                    ours,
                    theirs,
                    1e-8,
                    0.0,
                );
                worst = worst.max(zeff_validation::deviation(ours, theirs));
            }
        }
        // The statistic, its degrees of freedom and its p-value, as the result gives them.
        record.same(
            &format!("{key}: the degrees of freedom"),
            &result.statistic.df,
            &vec![case["df"].as_u64().unwrap() as f64],
        );
        for (what, ours, theirs) in [
            (
                "the statistic",
                result.statistic.value,
                number(&case["statistic"]),
            ),
            ("the p-value", result.p_value, number(&case["p"])),
        ] {
            record.close(&format!("{key}: {what}"), ours, theirs, 1e-7, 0.0);
            worst = worst.max(zeff_validation::deviation(ours, theirs));
        }
        assert_eq!(result.statistic.value, found.statistic, "{key}");
        // A row of the result for each group.
        assert_eq!(result.terms.len(), found.groups.len(), "{key}");
        // Fitted probabilities that tie leave fewer groups than were asked for, as in R: an
        // edge case of the function, which the comparisons above have held.
        let made = found.groups.len() as i64;
        if made < asked {
            zeff_validation::check("calibration", REFERENCE, "edge cases").edge(
                &format!(
                    "{} on {}, {asked} groups asked for where fitted probabilities tie",
                    text(&case["formula"]),
                    text(&case["frame"])
                ),
                &format!(
                    "{made} groups, as R makes, and {} degrees of freedom",
                    made - 2
                ),
            );
        }
    }
    println!("the largest relative difference from R is {worst:e}");
}

/// The end of a group whose place is a whole number but for rounding (release 0.11.0, step
/// 52c): scores given as they are, in close pairs, so that the row next to such an end is at
/// it under one setting and above it under the other. R takes the place as it is computed.
/// Until this step Zeff took it for the whole number, and in every case here at least one row
/// was in another group than R's. The file holds R's groups, which are exact.
#[test]
fn the_groups_are_r_s_where_an_end_is_a_hair_from_a_row() {
    let file = root().join("tests/reference/r/calibration.json");
    let reference: Json = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let places = reference["places"].as_object().unwrap();
    assert_eq!(places.len(), 15);
    let record = zeff_validation::check("calibration", REFERENCE, "scores given in close pairs");
    let (mut weighted, mut fewer) = (0, 0);
    for (key, case) in places {
        let scores: Vec<f64> = case["scores"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap().parse().unwrap())
            .collect();
        let whole = |list: &Json| -> Vec<f64> {
            list.as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_u64().unwrap() as f64)
                .collect()
        };
        let outcomes = whole(&case["outcomes"]);
        let weights = whole(&case["weights"]);
        let weights = (!weights.is_empty()).then_some(weights);
        weighted += usize::from(weights.is_some());
        let asked = case["asked"].as_u64().unwrap() as usize;
        let found = zeff_glm::calibration::calibrate(&scores, &outcomes, weights.as_deref(), asked);
        record.same(
            &format!("{key}: the groups"),
            &(found.groups.len() as u64),
            &case["groups"].as_u64().unwrap(),
        );
        fewer += usize::from(found.groups.len() < asked);
        let (n, ones, expected) = (
            numbers(&case["n"]),
            numbers(&case["ones"]),
            numbers(&case["expected"]),
        );
        let (low, high) = (numbers(&case["low"]), numbers(&case["high"]));
        for (k, group) in found.groups.iter().enumerate() {
            record.same(
                &format!("{key}, group {}: the rows and the ones", k + 1),
                &(group.n, group.ones),
                &(n[k], ones[k]),
            );
            for (what, ours, theirs) in [
                ("expected", group.expected, expected[k]),
                ("lowest", group.low, low[k]),
                ("highest", group.high, high[k]),
            ] {
                record.close(
                    &format!("{key}, group {}: {what}", k + 1),
                    ours,
                    theirs,
                    1e-12,
                    0.0,
                );
            }
        }
        // The statistic is the sum of what the groups add, each from its rows, its ones and
        // its expected ones, which R's table has just held. (R's own statistic of these
        // tables is not in the file: see the script.)
        let sum: f64 = found.groups.iter().map(|group| group.contribution()).sum();
        assert!(
            (found.statistic - sum).abs() <= 1e-12 * sum.abs(),
            "{key}: {} against {sum}",
            found.statistic
        );
        assert_eq!(found.df + 2, found.groups.len(), "{key}");
    }
    // The file holds what the test was written for: rows counted once and rows counted by
    // their weights, and ends that fall together.
    assert_eq!(weighted, 3);
    assert!(fewer >= 6, "{fewer}");
}

/// The fitted probabilities of a binary fit, in the order of its rows.
fn fitted_probabilities(fit: &Fit) -> Vec<f64> {
    fit.fitted.clone()
}

fn printed(script: &str) -> String {
    let outcome = run(script);
    format!(
        "{}--- messages ---\n{}[exit {}]\n",
        outcome.output.stdout, outcome.output.stderr, outcome.exit_code
    )
}

#[test]
fn the_table_printed_and_refused() {
    const W: &str = "let wages = dataset(wages)\n";
    let scripts = [
        // The result, read as any result of a test is.
        format!(
            "{W}let g = wages.glm(union ~ educ + exper + exper^2 + female + industry, family: binomial)\nlet c = g.calibration()\nc\nc.statistic()\nc.df()\nc.p_values()\nc.estimates()\nc.n_obs()\n"
        ),
        // Other numbers of groups; a probit; fitted probabilities that tie, which leave
        // fewer groups; frequency weights; a fit at another level.
        format!(
            "{W}let g = wages.glm(union ~ educ + exper + age + female, family: binomial, link: probit)\ng.calibration(bins: 8)\ng.calibration(bins: 3)\nwages.glm(union ~ educ, family: binomial).calibration()\nwages.glm(union ~ exper + female, family: binomial, weights: educ, weight_type: frequency).calibration()\nwages.glm(union ~ educ + exper, family: binomial, level: 0.99).calibration(bins: 6)\n"
        ),
        // The refusals.
        format!("{W}wages.reg(union ~ educ).calibration()\n"),
        format!("{W}wages.calibration()\n"),
        format!("{W}wages.glm(union ~ educ, family: binomial).calibration(bins: 2)\n"),
        format!("{W}wages.glm(union ~ educ, family: binomial).calibration(bins: 0.5)\n"),
        format!("{W}wages.glm(union ~ female, family: binomial).calibration()\n"),
        format!(
            "{W}wages.glm(union ~ educ + exper, family: binomial, weights: hours).calibration()\n"
        ),
        format!("{W}wages.glm(union ~ educ, family: binomial).calibration(newdata: wages)\n"),
    ];
    let mut out = String::new();
    for script in &scripts {
        out.push_str(&format!(
            "=== {} ===\n{}\n",
            script.trim_end(),
            printed(script)
        ));
    }
    insta::assert_snapshot!(out);
}

/// A model with a constant alone gives every row one fitted probability, and so one group,
/// said in the singular (found in the coverage report of 10 December 2026, release 0.10.0,
/// step 49a3).
#[test]
fn a_model_with_a_constant_alone_has_one_group_and_nothing_to_test() {
    let out = printed("dataset(wages).glm(union ~ 1, family: binomial).calibration()\n");
    assert!(
        out.contains("error[Z0401]: the fitted probabilities of `union` fall into 1 group, and the test needs three or more"),
        "{out}"
    );
    assert!(out.ends_with("[exit 1]\n"), "{out}");
    zeff_validation::check("calibration", REFERENCE, "edge cases").edge(
        "a model with a constant alone",
        "refused, Z0401: the fitted probabilities fall into 1 group",
    );
}
