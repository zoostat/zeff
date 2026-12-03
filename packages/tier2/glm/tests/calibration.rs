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

#[test]
fn the_table_and_the_statistic_agree_with_r() {
    let file = root().join("tests/reference/r/calibration.json");
    let reference: Json = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let cases = reference["cases"].as_object().unwrap();
    assert_eq!(cases.len(), 6);
    let mut worst: f64 = 0.0;
    for (key, case) in cases {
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
        assert_eq!(
            result.n as u64,
            case["observations"].as_u64().unwrap(),
            "{key}: N"
        );
        // The groups: as many as R made, each with its rows, its ones and its expected ones.
        let found = zeff_glm::calibration::calibrate(
            &fitted_probabilities(&fitted),
            &fitted.likelihood.as_ref().unwrap().outcome,
            fitted.weights.as_deref(),
            asked as usize,
        );
        assert_eq!(
            found.groups.len() as u64,
            case["groups"].as_u64().unwrap(),
            "{key}: the groups"
        );
        let (n, ones, expected) = (
            numbers(&case["n"]),
            numbers(&case["ones"]),
            numbers(&case["expected"]),
        );
        let (low, high) = (numbers(&case["low"]), numbers(&case["high"]));
        for (k, group) in found.groups.iter().enumerate() {
            assert_eq!(
                (group.n, group.ones),
                (n[k], ones[k]),
                "{key}, group {}",
                k + 1
            );
            for (what, ours, theirs) in [
                ("expected", group.expected, expected[k]),
                ("lowest", group.low, low[k]),
                ("highest", group.high, high[k]),
            ] {
                let far = (ours - theirs).abs() / theirs.abs();
                assert!(
                    far <= 1e-8,
                    "{key}, group {}: {what} {ours} against R's {theirs}",
                    k + 1
                );
                worst = worst.max(far);
            }
        }
        // The statistic, its degrees of freedom and its p-value, as the result gives them.
        assert_eq!(
            result.statistic.df,
            [case["df"].as_u64().unwrap() as f64],
            "{key}"
        );
        for (what, ours, theirs) in [
            (
                "the statistic",
                result.statistic.value,
                number(&case["statistic"]),
            ),
            ("the p-value", result.p_value, number(&case["p"])),
        ] {
            let far = (ours - theirs).abs() / theirs.abs();
            assert!(far <= 1e-7, "{key}: {what} {ours:e} against R's {theirs:e}");
            worst = worst.max(far);
        }
        assert_eq!(result.statistic.value, found.statistic, "{key}");
        // A row of the result for each group.
        assert_eq!(result.terms.len(), found.groups.len(), "{key}");
    }
    println!("the largest relative difference from R is {worst:e}");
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
