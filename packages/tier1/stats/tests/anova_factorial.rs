//! `anova`, the factorial form (release 0.7.0, step 17; Language Reference, sections 4, 6, 7.2
//! and 10.2; open decisions #91 and #98): the reference (`tests/reference/r/anova.json`, key
//! `factorial`: R 4.6.0's `anova(lm())` for type 1 and car 3.1-5's `Anova()` for types 2 and 3,
//! on balanced and unbalanced layouts, the terms in both orders, a covariate alone and in an
//! interaction, three factors, an empty cell, rows with `NA`, frequency and analytic weights)
//! within a relative 1e-9, figure by figure and again through the function; the properties (the
//! three types agree on a balanced layout; the type 1 sums of squares add up to the model's;
//! types 2 and 3 do not depend on the order of the terms; frequency weights repeat rows); the
//! edge cases (every refusal and every note); and snapshots of every form and every message.
//!
//! `effect:` (step 17b; open decision #99, question 2): partial omega squared and partial epsilon
//! squared of every row of the same reference, where they are written out on the three tables
//! and the whole model's epsilon squared is checked against `summary(lm)$adj.r.squared`; the
//! properties (partial epsilon squared never exceeds partial eta squared, partial omega squared
//! lies between 0 and partial epsilon squared, both are negative exactly when the row's F is
//! below 1, frequency weights repeat rows); and the edge cases (one category gives the measures
//! of the classical one-way form; the note that names the rows whose estimate is negative).
//!
//! A variable with value labels that enters the model as a number (release 0.11.0, step 54c;
//! open decision #332; W0513): the key `labelled` of the reference, where each model is fitted
//! by car with the variable as a number and again as a factor, on generated layouts and on the
//! shipped `staff` and `wages`. Both tables within a relative 1e-9, and the rows the warning
//! names against the rows that R itself finds different; the edge cases (where nothing is
//! said); a snapshot; and the property that the rows named are the rows that differ, whatever
//! the data.

use proptest::prelude::*;
use serde_json::Value as Json;
use zeff_columns::{Column, Metadata, MetadataKey, Table as Columns, format_value_labels};
use zeff_core::runtime::{Args, CallContext, Fail, Files, Randomness};
use zeff_core::value::{Frame, TestResult, Value};
use zeff_diagnostics::{Diagnostic, Span};
use zeff_numeric::order::WeightKind;
use zeff_results::design::Design;
use zeff_stats::anova::anova;
use zeff_stats::anova_factorial::{Factorial, Kind, Undefined, table_of, tested_at_zero};
use zeff_testkit::{formula, root, run};

struct NoFiles;

impl Files for NoFiles {
    fn read(&self, _: &str, _: Span, _: &str) -> Result<Vec<u8>, Fail> {
        unreachable!("no file is read")
    }
}

/// The slots of `anova`: data, var, group, equal_var, weights, weight_type, type, effect.
const SLOTS: usize = 8;
const WEIGHTS: usize = 4;
const WEIGHT_TYPE: usize = 5;
const TYPE: usize = 6;
const EFFECT: usize = 7;

fn with_context<T>(
    text: &str,
    body: impl FnOnce(&mut CallContext<'_>) -> Result<T, Fail>,
) -> Result<T, Fail> {
    with_messages(text, body).0
}

/// The same, with the notes and warnings the body raised.
fn with_messages<T>(
    text: &str,
    body: impl FnOnce(&mut CallContext<'_>) -> Result<T, Fail>,
) -> (Result<T, Fail>, Vec<Diagnostic>) {
    let mut output = String::new();
    let mut messages: Vec<Diagnostic> = Vec::new();
    let mut random = Randomness::default();
    let result = {
        let mut ctx = CallContext {
            files: &NoFiles,
            script: "t.zeff",
            text,
            columns_used: Vec::new(),
            frame: None,
            group_rows: None,
            callee_span: Span::new(2, 7),
            arg_spans: vec![None; SLOTS],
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
        body(&mut ctx)
    };
    (result, messages)
}

/// The design of `text` on `frame`, its categories coded by deviations, as `anova` builds it.
fn design(frame: &Frame, text: &str, weights: Option<(&str, WeightKind)>) -> Design {
    let model = formula(text);
    let built = with_context(text, |ctx| {
        let extra: Vec<&str> = weights.iter().map(|(name, _)| *name).collect();
        let mut design = Design::build(ctx, frame, &model, &extra)?;
        if let Some((name, kind)) = weights {
            design = design.weighted(ctx, frame, name, kind)?;
        }
        Ok(design.sum_coded().0)
    });
    match built {
        Ok(design) => design,
        Err(_) => panic!("the design of `{text}` builds"),
    }
}

/// `anova` called with a formula and the options given by slot.
fn call(frame: &Frame, text: &str, slots: Vec<(usize, Value)>) -> Result<TestResult, Fail> {
    let mut values: Vec<Option<Value>> = vec![None; SLOTS];
    values[0] = Some(Value::Frame(frame.clone()));
    values[1] = Some(Value::Formula(formula(text)));
    for (slot, value) in slots {
        values[slot] = Some(value);
    }
    let args = Args {
        values,
        rest: Vec::new(),
        definitions: Vec::new(),
    };
    with_context(text, |ctx| anova(ctx, args)).map(|v| match v {
        Value::TestResult(r) => (*r).clone(),
        other => panic!("not a TestResult: {other:?}"),
    })
}

/// `anova` called as `call` calls it, with the warnings W0513 it raised: the message and the
/// help of each, in the order raised.
fn call_with_warnings(
    frame: &Frame,
    text: &str,
    slots: Vec<(usize, Value)>,
) -> (TestResult, Vec<(String, String)>) {
    let mut values: Vec<Option<Value>> = vec![None; SLOTS];
    values[0] = Some(Value::Frame(frame.clone()));
    values[1] = Some(Value::Formula(formula(text)));
    for (slot, value) in slots {
        values[slot] = Some(value);
    }
    let args = Args {
        values,
        rest: Vec::new(),
        definitions: Vec::new(),
    };
    let (result, messages) = with_messages(text, |ctx| anova(ctx, args));
    let result = match result {
        Ok(Value::TestResult(r)) => (*r).clone(),
        Ok(other) => panic!("not a TestResult: {other:?}"),
        Err(_) => panic!("`{text}`: the function refuses"),
    };
    let warnings = messages
        .into_iter()
        .filter(|m| m.code == "W0513")
        .map(|m| {
            assert_eq!(m.severity, zeff_diagnostics::Severity::Warning);
            (m.message, m.help.join(" | "))
        })
        .collect();
    (result, warnings)
}

/// One row of a result read by its name, as a script reads it: `statistic(term)`, `df(term)`,
/// `p_values(term)` and `effect_size(term)`.
fn by_name(result: &TestResult, term: &str) -> (f64, Vec<f64>, f64, f64) {
    use zeff_results::interface::{df, effect_size, p_values, statistic};
    let read = |body: fn(&mut CallContext<'_>, Args) -> Result<Value, Fail>| {
        let args = Args {
            values: vec![
                Some(Value::TestResult(std::rc::Rc::new(result.clone()))),
                Some(Value::Term(term.to_string())),
            ],
            rest: Vec::new(),
            definitions: Vec::new(),
        };
        match with_context("t.statistic(term)", |ctx| body(ctx, args)) {
            Ok(value) => value,
            Err(_) => panic!("the row `{term}` is not read"),
        }
    };
    let float = |value: Value| match value {
        Value::Float(x) => x,
        other => panic!("`{term}`: not a number: {other:?}"),
    };
    let dfs = match read(df) {
        Value::List(items) => items.into_iter().map(float).collect(),
        other => panic!("`{term}`: not a list: {other:?}"),
    };
    (
        float(read(statistic)),
        dfs,
        float(read(p_values)),
        float(read(effect_size)),
    )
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

/// A category column of `levels`, each row by the position of its level.
fn category(levels: &[&str], codes: impl Iterator<Item = Option<i32>>) -> Column {
    Column::categories(levels.iter().map(|l| (*l).to_string()).collect(), codes).unwrap()
}

/// An Int column whose codes carry value labels, as `label` and the readers of Stata and SPSS
/// files leave it: each code of `labels` with its text.
fn labelled(values: impl Iterator<Item = Option<i64>>, labels: &[(i64, &str)]) -> Column {
    let pairs: Vec<(String, String)> = labels
        .iter()
        .map(|(code, text)| (code.to_string(), (*text).to_string()))
        .collect();
    let mut store = Metadata::new();
    store.set(MetadataKey::ValueLabels, format_value_labels(&pairs));
    Column::ints(values).with_metadata(store)
}

fn number(v: &Json) -> Option<f64> {
    match v {
        Json::String(s) => match s.as_str() {
            "NA" => None,
            s => Some(s.parse().unwrap()),
        },
        other => Some(other.as_f64().unwrap()),
    }
}

fn text_of(v: &Json) -> Option<String> {
    match v {
        Json::String(s) if s == "NA" => None,
        Json::String(s) => Some(s.clone()),
        other => Some(other.to_string()),
    }
}

fn reference() -> Json {
    let text = std::fs::read_to_string(root().join("tests/reference/r/anova.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

/// The data of a factorial case of `anova.R`, by its place in the file: the name it has in
/// the validation record. Several cases fit other formulas to the same rows.
fn data_of(index: usize) -> &'static str {
    match index {
        0 => "balanced layout, 2 × 3, 18 rows",
        1..=7 | 10 | 11 => "unbalanced layout, 60 rows",
        8 => "unbalanced layout, 90 rows",
        9 => "layout with an empty cell",
        12 => "layout with NA in three variables",
        13 | 14 => "layout of 40 rows with weights",
        _ => panic!("the factorial case {index} of anova.R has no name here"),
    }
}

/// An edge case of `anova` and what the function does on it, for the validation record: said
/// right after the assertions that hold it.
fn edge(case: &str, outcome: &str) {
    zeff_validation::check("anova", "r/anova.json", "edge cases").edge(case, outcome);
}

/// The frame of a reference case: the factors as categories whose levels are the values seen,
/// in alphabetical order as R's `factor`; frequency weights as whole numbers; the rest as
/// numbers.
fn case_frame(case: &Json) -> Frame {
    let factors: Vec<&str> = case["factors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    let frequency = case["weight_type"].as_str() == Some("frequency");
    let weights = text_of(&case["weights"]);
    let columns = case["columns"].as_object().unwrap();
    frame_of(
        columns
            .iter()
            .map(|(name, values)| {
                let values = values.as_array().unwrap();
                let column = if factors.contains(&name.as_str()) {
                    let cells: Vec<Option<String>> = values.iter().map(text_of).collect();
                    let mut levels: Vec<&str> =
                        cells.iter().flatten().map(String::as_str).collect();
                    levels.sort_unstable();
                    levels.dedup();
                    category(
                        &levels,
                        cells.iter().map(|cell| {
                            cell.as_ref()
                                .map(|c| levels.iter().position(|l| l == c).unwrap() as i32)
                        }),
                    )
                } else if frequency && weights.as_deref() == Some(name.as_str()) {
                    Column::ints(values.iter().map(|v| number(v).map(|w| w as i64)))
                } else {
                    Column::floats(values.iter().map(number)).0
                };
                (name.as_str(), column)
            })
            .collect(),
    )
}

/// The weights of a reference case, as the design and as the function take them.
fn case_weights(case: &Json) -> Option<(String, WeightKind)> {
    let name = text_of(&case["weights"])?;
    let kind = match case["weight_type"].as_str().unwrap() {
        "frequency" => WeightKind::Frequency,
        "analytic" => WeightKind::Analytic,
        other => panic!("no weight type {other}"),
    };
    Some((name, kind))
}

const KINDS: [(Kind, &str, i64); 3] = [
    (Kind::Sequential, "type1", 1),
    (Kind::Marginal, "type2", 2),
    (Kind::Partial, "type3", 3),
];

// ----- the reference -----

#[test]
fn the_three_types_agree_with_anova_lm_and_with_car() {
    let reference = reference();
    let cases = reference["factorial"].as_array().unwrap();
    assert!(cases.len() >= 15, "the reference has its cases");
    let mut refused = 0;
    for (index, case) in cases.iter().enumerate() {
        // Each figure within its relative tolerance of R's, and entered in the validation
        // record under the data of its case. No figure of the file is nought, so nothing is
        // allowed beside the relative tolerance.
        let record = zeff_validation::check("anova", "r/anova.json", data_of(index));
        let text = case["formula"].as_str().unwrap();
        let frame = case_frame(case);
        let weights = case_weights(case);
        let built = design(
            &frame,
            text,
            weights.as_ref().map(|(n, k)| (n.as_str(), *k)),
        );
        let residual_df = number(&case["residual_df"]).unwrap();
        let residual_ss = number(&case["residual_ss"]).unwrap();
        let total_ss = number(&case["total_ss"]).unwrap();
        let n = number(&case["n"]).unwrap();
        for (kind, key, type_number) in KINDS {
            let what = format!("{text}, {key}, weights {:?}", case["weights"]);
            let mut slots = vec![(TYPE, Value::Int(type_number))];
            if let Some((name, weight_kind)) = &weights {
                slots.push((WEIGHTS, Value::Var(name.clone())));
                let word = match weight_kind {
                    WeightKind::Frequency => "frequency",
                    _ => "analytic",
                };
                slots.push((WEIGHT_TYPE, Value::Word(word.to_string())));
            }
            let Some(rows) = case[key].as_array() else {
                // car refuses type 3 where a cell is empty, and so does Zeff, by both routes.
                assert_eq!(case[key].as_str(), Some("NA"), "{what}");
                assert!(
                    matches!(table_of(&built, kind), Err(Undefined::Aliased { .. })),
                    "{what}"
                );
                assert!(call(&frame, text, slots).is_err(), "{what}");
                edge(
                    &format!("`type: 3` where a cell is empty (`{text}`)"),
                    "refused, where car's `Anova(type = 3)` gives no table either",
                );
                refused += 1;
                continue;
            };
            // Figure by figure, before any rounding.
            let table: Factorial = match table_of(&built, kind) {
                Ok(table) => table,
                Err(why) => panic!("{what}: {why:?}"),
            };
            let close = |label: &str, got: f64, want: f64, relative: f64| {
                record.close(&format!("{what}: {label}"), got, want, relative, 0.0);
            };
            record.same(&format!("{what}: terms"), &table.terms.len(), &rows.len());
            close("residual df", table.residual_df, residual_df, 1e-12);
            close("residual SS", table.residual_ss, residual_ss, 1e-9);
            close("total SS", table.total_ss, total_ss, 1e-9);
            record.same(
                &format!("{what}: model df"),
                &(table.model.df as f64),
                &number(&case["model_df"]).unwrap(),
            );
            close(
                "model F",
                table.model.f,
                number(&case["model_f"]).unwrap(),
                1e-9,
            );
            close(
                "model p",
                table.model.p,
                number(&case["model_p"]).unwrap(),
                1e-9,
            );
            close(
                "R squared",
                table.model.ss / table.total_ss,
                number(&case["r_squared"]).unwrap(),
                1e-9,
            );
            for (got, key, name) in [
                (table.model.partial_omega_squared, "model_omega", "omega"),
                (
                    table.model.partial_omega_squared_f,
                    "model_omega_f",
                    "omega from F",
                ),
                (
                    table.model.partial_epsilon_squared,
                    "model_epsilon",
                    "epsilon",
                ),
            ] {
                let want = number(&case[key]).unwrap();
                close(&format!("the model's {name} squared"), got, want, 1e-9);
            }
            for (row, want) in table.terms.iter().zip(rows) {
                let term = want["term"].as_str().unwrap();
                record.same(
                    &format!("{what}: the row of {term}"),
                    row.label.as_str(),
                    term,
                );
                record.same(
                    &format!("{what}: {term}: df"),
                    &(row.df as f64),
                    &number(&want["df"]).unwrap(),
                );
                let ss = number(&want["ss"]).unwrap();
                close(&format!("{term}: SS"), row.ss, ss, 1e-9);
                let f = number(&want["f"]).unwrap();
                close(&format!("{term}: F"), row.f, f, 1e-9);
                let p = number(&want["p"]).unwrap();
                close(&format!("{term}: p"), row.p, p, 1e-9);
                // Partial eta squared from R's two sums of squares.
                close(
                    &format!("{term}: partial eta squared"),
                    row.partial_eta_squared,
                    ss / (ss + residual_ss),
                    1e-9,
                );
                let omega = number(&want["omega"]).unwrap();
                close(
                    &format!("{term}: partial omega squared"),
                    row.partial_omega_squared,
                    omega,
                    1e-9,
                );
                // The figure from F alone, as Stata's `estat esize, omega` and R's
                // `F_to_omega2` give it (open decision #101; step 38e).
                let omega_f = number(&want["omega_f"]).unwrap();
                close(
                    &format!("{term}: partial omega squared from F"),
                    row.partial_omega_squared_f,
                    omega_f,
                    1e-9,
                );
                let epsilon = number(&want["epsilon"]).unwrap();
                close(
                    &format!("{term}: partial epsilon squared"),
                    row.partial_epsilon_squared,
                    epsilon,
                    1e-9,
                );
            }
            // The same figures through the function, as a script reads them.
            // Under `effect:` the rows carry the measure asked for, by its name.
            for word in ["omega", "omega_f", "epsilon"] {
                let mut asked = slots.clone();
                asked.push((EFFECT, Value::Word(word.to_string())));
                let result = match call(&frame, text, asked) {
                    Ok(result) => result,
                    Err(_) => panic!("{what}: the function refuses `effect: {word}`"),
                };
                assert_eq!(result.terms.len(), rows.len(), "{what}");
                for (row, want) in result.terms.iter().zip(rows) {
                    let effect = row.effect.as_ref().unwrap();
                    let named = match word {
                        "omega_f" => "partial omega squared from F".to_string(),
                        word => format!("partial {word} squared"),
                    };
                    assert_eq!(effect.label, named);
                    // Read by its name, the row gives the same figure.
                    assert_eq!(
                        by_name(&result, &row.term).3.to_bits(),
                        effect.value.to_bits()
                    );
                    close(
                        &format!("{}: partial {word} squared through `effect:`", row.term),
                        effect.value,
                        number(&want[word]).unwrap(),
                        1e-9,
                    );
                    assert!(effect.ci.is_none());
                }
            }
            let result = match call(&frame, text, slots) {
                Ok(result) => result,
                Err(_) => panic!("{what}: the function refuses"),
            };
            record.same(&format!("{what}: n"), &(result.n as f64), &n);
            assert_eq!(result.statistic.name, "F");
            close(
                "the function's F",
                result.statistic.value,
                number(&case["model_f"]).unwrap(),
                1e-9,
            );
            assert_eq!(result.statistic.df.len(), 2);
            close(
                "the function's residual df",
                result.statistic.df[1],
                residual_df,
                1e-12,
            );
            close(
                "the function's p",
                result.p_value,
                number(&case["model_p"]).unwrap(),
                1e-9,
            );
            record.same(
                &format!("{what}: the function's terms"),
                &result.terms.len(),
                &rows.len(),
            );
            // Each row read by its name (open decision #100; step 38d): `statistic`, `df`,
            // `p_values` and `effect_size` of a term are R's F, degrees of freedom and
            // p-value of that term, and its partial eta squared.
            for want in rows {
                let term = want["term"].as_str().unwrap();
                let ss = number(&want["ss"]).unwrap();
                let (f, df, p, effect) = by_name(&result, term);
                close(
                    &format!("statistic(\"{term}\")"),
                    f,
                    number(&want["f"]).unwrap(),
                    1e-9,
                );
                // The second of the two is the kernel's own, so the pair stays a plain
                // assertion, out of the record.
                assert_eq!(
                    df,
                    vec![number(&want["df"]).unwrap(), table.residual_df],
                    "{what}: df(\"{term}\")"
                );
                close(
                    &format!("p_values(\"{term}\")"),
                    p,
                    number(&want["p"]).unwrap(),
                    1e-9,
                );
                close(
                    &format!("effect_size(\"{term}\")"),
                    effect,
                    ss / (ss + residual_ss),
                    1e-9,
                );
            }
            for (row, want) in result.terms.iter().zip(rows) {
                let term = want["term"].as_str().unwrap();
                record.same(
                    &format!("{what}: the function's row of {term}"),
                    row.term.as_str(),
                    term,
                );
                close(
                    &format!("{term}: the function's F"),
                    row.statistic.value,
                    number(&want["f"]).unwrap(),
                    1e-9,
                );
                assert_eq!(
                    row.statistic.df,
                    vec![number(&want["df"]).unwrap(), table.residual_df],
                    "{what}"
                );
                close(
                    &format!("{term}: the function's p"),
                    row.p_value,
                    number(&want["p"]).unwrap(),
                    1e-9,
                );
                let ss = number(&want["ss"]).unwrap();
                let effect = row.effect.as_ref().unwrap();
                assert_eq!(effect.label, "partial eta squared");
                close(
                    &format!("{term}: the function's partial eta squared"),
                    effect.value,
                    ss / (ss + residual_ss),
                    1e-9,
                );
            }
        }
    }
    assert_eq!(refused, 1, "one case has an empty cell");
}

// ----- a variable with value labels that enters as a number (W0513) -----

/// The words of W0513 and of its help: the variable, the rows of the table it names, in the
/// order of the table, and the two values of the variable.
fn warned(variable: &str, rows: &[String], values: [i64; 2]) -> (String, String) {
    let named: Vec<String> = rows.iter().map(|row| format!("`{row}`")).collect();
    let list = match named.as_slice() {
        [] => panic!("a warning names a row"),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    };
    let (test, is) = if rows.len() == 1 {
        ("test", "is")
    } else {
        ("tests", "are")
    };
    (
        format!(
            "`{variable}` has value labels and enters the model as a number. Under `type: 3` the {test} of {list} {is} taken where `{variable}` is 0, not averaged over its two values, {} and {}",
            values[0], values[1]
        ),
        format!("for the average over the two values, write `category({variable})` in the formula"),
    )
}

/// What R says of one variable of a case of the block `labelled`: its name, the formula with
/// the variable written as a category, its two values among the rows used, and the rows of
/// the type 3 table that car gives differently with the variable as a factor.
fn told(variable: &Json) -> (String, String, [i64; 2], Vec<String>) {
    let values: Vec<i64> = variable["values"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_i64().unwrap())
        .collect();
    let differ = variable["differ"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    (
        variable["variable"].as_str().unwrap().to_string(),
        variable["formula"].as_str().unwrap().to_string(),
        [values[0], values[1]],
        differ,
    )
}

/// The warnings W0513 that R's rows ask for: one for each variable with a row that differs,
/// in the order the variables stand in the formula.
fn asked(variables: &[Json]) -> Vec<(String, String)> {
    variables
        .iter()
        .map(told)
        .filter(|(_, _, _, differ)| !differ.is_empty())
        .map(|(name, _, values, differ)| warned(&name, &differ, values))
        .collect()
}

/// The frame of a case of the block `labelled`: the factors as categories, as `case_frame`
/// makes them, each variable the case names as labelled an Int whose codes carry labels, and
/// the rest as numbers.
fn labelled_frame(case: &Json) -> Frame {
    let names = |key: &str| -> Vec<String> {
        case[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect()
    };
    let (factors, codes) = (names("factors"), names("labelled"));
    let columns = case["columns"].as_object().unwrap();
    frame_of(
        columns
            .iter()
            .map(|(name, values)| {
                let values = values.as_array().unwrap();
                let column = if factors.contains(name) {
                    let cells: Vec<Option<String>> = values.iter().map(text_of).collect();
                    let mut levels: Vec<&str> =
                        cells.iter().flatten().map(String::as_str).collect();
                    levels.sort_unstable();
                    levels.dedup();
                    category(
                        &levels,
                        cells.iter().map(|cell| {
                            cell.as_ref()
                                .map(|c| levels.iter().position(|l| l == c).unwrap() as i32)
                        }),
                    )
                } else if codes.contains(name) {
                    let cells: Vec<Option<i64>> =
                        values.iter().map(|v| number(v).map(|x| x as i64)).collect();
                    let mut seen: Vec<i64> = cells.iter().flatten().copied().collect();
                    seen.sort_unstable();
                    seen.dedup();
                    let texts: Vec<String> = seen.iter().map(|c| format!("group {c}")).collect();
                    let labels: Vec<(i64, &str)> = seen
                        .iter()
                        .copied()
                        .zip(texts.iter().map(String::as_str))
                        .collect();
                    labelled(cells.into_iter(), &labels)
                } else {
                    Column::floats(values.iter().map(number)).0
                };
                (name.as_str(), column)
            })
            .collect(),
    )
}

/// The rows of a type 3 table against R's, figure by figure: the terms in R's order, their
/// degrees of freedom, sums of squares, F and p.
fn rows_agree(record: &zeff_validation::Check, what: &str, table: &Factorial, rows: &[Json]) {
    record.same(&format!("{what}: terms"), &table.terms.len(), &rows.len());
    for (row, want) in table.terms.iter().zip(rows) {
        let term = want["term"].as_str().unwrap();
        record.same(
            &format!("{what}: the row of {term}"),
            row.label.as_str(),
            term,
        );
        record.same(
            &format!("{what}: {term}: df"),
            &(row.df as f64),
            &number(&want["df"]).unwrap(),
        );
        for (figure, got, key) in [("SS", row.ss, "ss"), ("F", row.f, "f"), ("p", row.p, "p")] {
            record.close(
                &format!("{what}: {term}: {figure}"),
                got,
                number(&want[key]).unwrap(),
                1e-9,
                0.0,
            );
        }
    }
}

/// A shipped dataset as a script reads it, by the name the block `labelled` gives its data.
fn shipped(data: &str) -> &'static str {
    match data {
        "shipped staff" => "dataset(staff)",
        "shipped wages, 2018" => "dataset(wages).where(year == 2018)",
        other => panic!("the block `labelled` of anova.R has no data named {other}"),
    }
}

/// A case of the block `labelled` on a shipped dataset, through a script as a user writes it:
/// F and p of every row within a relative 1e-9 of car's, with each variable as a number and
/// as a category; the warnings as printed; nothing said under types 1 and 2.
fn shipped_case(case: &Json) {
    let data = case["data"].as_str().unwrap();
    let record = zeff_validation::check("anova", "r/anova.json", data);
    let text = case["formula"].as_str().unwrap();
    let variables = case["by_variable"].as_array().unwrap();
    // Each row's F and p compared in the script itself, which prints `true` where they agree.
    let compared = |name: &str, rows: &[Json]| -> String {
        rows.iter()
            .map(|row| {
                let term = row["term"].as_str().unwrap();
                format!(
                    "abs({name}.statistic(\"{term}\") / {} - 1) <= 1e-9\nabs({name}.p_values(\"{term}\") / {} - 1) <= 1e-9\n",
                    row["f"].as_str().unwrap(),
                    row["p"].as_str().unwrap()
                )
            })
            .collect()
    };
    let rows = case["type3"].as_array().unwrap();
    let mut script = format!(
        "let d = {}\nlet r = d.anova({text}, type: 3)\n{}",
        shipped(data),
        compared("r", rows)
    );
    let mut lines = 2 * rows.len();
    for (k, variable) in variables.iter().enumerate() {
        let (_, written, _, _) = told(variable);
        let rows = variable["type3"].as_array().unwrap();
        script.push_str(&format!(
            "let c{k} = d.anova({written}, type: 3)\n{}",
            compared(&format!("c{k}"), rows)
        ));
        lines += 2 * rows.len();
    }
    let (exit, stdout, stderr) = go(&script);
    assert_eq!(exit, 0, "{text}: {stderr}");
    assert_eq!(stdout, "true\n".repeat(lines), "{text}: {stderr}");
    record.agreed(
        &format!(
            "{text}: F and p of every row of the type 3 table, with each labelled variable as a number and as a category"
        ),
        lines,
    );
    // The warnings of the call with every variable as a number, which is on line 2: R's rows.
    let printed = |(message, help): (String, String)| {
        format!("warning[W0513]: {message} (line 2)\n  = help: {help}\n")
    };
    let expected: String = asked(variables).into_iter().map(printed).collect();
    let raised: String = stderr
        .split_inclusive('\n')
        .scan(false, |ours, line| {
            *ours = line.contains("(line 2)") || (*ours && line.starts_with("  = help: "));
            Some((*ours, line))
        })
        .filter(|(ours, line)| *ours && !line.starts_with("note: "))
        .map(|(_, line)| line)
        .collect();
    record.same(
        &format!("{text}: the rows W0513 names, against the rows car gives differently"),
        raised.as_str(),
        expected.as_str(),
    );
    // Written as a category, a variable is no longer warned of: it is named by the call that
    // has every variable as a number and by the calls that write another variable as a
    // category, and not by the call that writes it as one.
    for variable in variables {
        let (name, _, _, differ) = told(variable);
        let own = stderr
            .lines()
            .filter(|l| l.starts_with(&format!("warning[W0513]: `{name}` ")))
            .count();
        let calls = if differ.is_empty() {
            0
        } else {
            variables.len()
        };
        assert_eq!(
            own, calls,
            "{text}: the calls that warn of `{name}`\n{stderr}"
        );
        assert_eq!(variable["same_type1"], true, "{text}: R's type 1 table");
        assert_eq!(variable["same_type2"], true, "{text}: R's type 2 table");
    }
    // Types 1 and 2, where car's tables are the same either way: nothing is said.
    let (exit, _, stderr) = go(&format!(
        "let d = {}\nd.anova({text}, type: 1)\nd.anova({text})\n",
        shipped(data)
    ));
    assert_eq!(exit, 0, "{text}: {stderr}");
    assert!(!stderr.contains("W0513"), "{text}: {stderr}");
}

#[test]
fn a_labelled_variable_is_warned_of_in_the_rows_car_gives_differently() {
    let reference = reference();
    let cases = reference["labelled"].as_array().unwrap();
    assert!(cases.len() >= 16, "the reference has its cases");
    let (mut said, mut silent) = (0, 0);
    for case in cases {
        let variables = case["by_variable"].as_array().unwrap();
        let expected = asked(variables);
        said += expected.len();
        silent += variables.len() - expected.len();
        if case["columns"].as_str() == Some("NA") {
            shipped_case(case);
            continue;
        }
        let record =
            zeff_validation::check("anova", "r/anova.json", case["data"].as_str().unwrap());
        let text = case["formula"].as_str().unwrap();
        let frame = labelled_frame(case);
        let weights = case_weights(case);
        let weighting = weights.as_ref().map(|(n, k)| (n.as_str(), *k));
        let slots = |type_number: i64| {
            let mut slots = vec![(TYPE, Value::Int(type_number))];
            if let Some((name, _)) = &weights {
                slots.push((WEIGHTS, Value::Var(name.clone())));
                slots.push((WEIGHT_TYPE, Value::Word("analytic".to_string())));
            }
            slots
        };
        // As a number, which is how a labelled Int enters: car's table with the variable as a
        // number, and the residual line.
        let what = format!("{text}, the labelled variables as numbers, type 3");
        let as_number = design(&frame, text, weighting);
        let table = match table_of(&as_number, Kind::Partial) {
            Ok(table) => table,
            Err(why) => panic!("{what}: {why:?}"),
        };
        rows_agree(&record, &what, &table, case["type3"].as_array().unwrap());
        record.close(
            &format!("{what}: residual df"),
            table.residual_df,
            number(&case["residual_df"]).unwrap(),
            1e-12,
            0.0,
        );
        record.close(
            &format!("{what}: residual SS"),
            table.residual_ss,
            number(&case["residual_ss"]).unwrap(),
            1e-9,
            0.0,
        );
        // The warnings of the function are R's rows: one warning for each variable that car
        // gives a row differently for, naming those rows and no other.
        let (result, raised) = call_with_warnings(&frame, text, slots(3));
        record.same(
            &format!("{what}: n"),
            &(result.n as f64),
            &number(&case["n"]).unwrap(),
        );
        for (row, through) in table.terms.iter().zip(&result.terms) {
            assert_eq!(row.f.to_bits(), through.statistic.value.to_bits(), "{what}");
        }
        record.same(
            &format!("{text}: the rows W0513 names, against the rows car gives differently"),
            &raised,
            &expected,
        );
        for variable in variables {
            // Written as a category: car's table with the variable as a factor, and nothing
            // more is said of that variable.
            let (name, written, _, _) = told(variable);
            let what = format!("{written}, type 3");
            let as_category = design(&frame, &written, weighting);
            let table = match table_of(&as_category, Kind::Partial) {
                Ok(table) => table,
                Err(why) => panic!("{what}: {why:?}"),
            };
            rows_agree(
                &record,
                &what,
                &table,
                variable["type3"].as_array().unwrap(),
            );
            let (_, raised) = call_with_warnings(&frame, &written, slots(3));
            assert!(
                !raised
                    .iter()
                    .any(|(message, _)| message.starts_with(&format!("`{name}` "))),
                "{what}: {raised:?}"
            );
            // Types 1 and 2: car's two tables are the same, and so are the engine's.
            assert_eq!(variable["same_type1"], true, "{text}: R's type 1 table");
            assert_eq!(variable["same_type2"], true, "{text}: R's type 2 table");
            for (kind, type_number) in [(Kind::Sequential, 1), (Kind::Marginal, 2)] {
                let number_table = table_of(&as_number, kind).unwrap();
                let category_table = table_of(&as_category, kind).unwrap();
                for (a, b) in number_table.terms.iter().zip(&category_table.terms) {
                    record.close(
                        &format!(
                            "{text}, type {type_number}: {}: F with `{name}` as a number and as a category",
                            a.label
                        ),
                        a.f,
                        b.f,
                        1e-9,
                        0.0,
                    );
                }
            }
        }
        for type_number in [1, 2] {
            let (_, raised) = call_with_warnings(&frame, text, slots(type_number));
            assert!(raised.is_empty(), "{text}, type {type_number}: {raised:?}");
        }
    }
    // The reference has both: variables the warning speaks of, and variables it is silent on.
    assert!(said >= 14 && silent >= 3, "{said} warned of, {silent} not");
}

/// A layout of sixteen rows with a 0/1 variable `t` that carries labels, the same variable
/// under other codes and types, a covariate, and a code of three values.
const LABELLED: &str = "let d = frame(y = [3.1, 4.2, 5.0, 6.3, 2.2, 7.9, 4.4, 5.1, 6.6, 3.8, 4.9, 7.2, 5.5, 2.9, 8.1, 3.3], a = [\"p\", \"p\", \"p\", \"p\", \"q\", \"q\", \"q\", \"q\", \"r\", \"r\", \"r\", \"r\", \"p\", \"q\", \"r\", \"p\"], t = [0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 1, 0, 1, 0], x = [1.2, 0.4, 2.2, 1.9, 0.3, 2.8, 1.1, 0.7, 2.5, 1.6, 0.2, 2.1, 1.4, 0.9, 2.6, 1.8], h = [0, 1, 2, 0, 1, 2, 0, 1, 2, 0, 1, 2, 2, 0, 1, 1]).add(a = category(a), plain = t, flag = t == 1, two = t + 1, sign = 2 * t - 1, part = t).label(t, [0 => \"no\", 1 => \"yes\"]).label(two, [1 => \"no\", 2 => \"yes\"]).label(sign, [-1 => \"no\", 1 => \"yes\"]).label(part, [1 => \"yes\"]).label(h, [0 => \"low\", 1 => \"middle\", 2 => \"high\"])\n";

/// The warnings W0513 a line on the layout `LABELLED` prints, each on its line.
fn warnings_of(line: &str) -> (i32, Vec<String>) {
    let (exit, _, stderr) = go(&format!("{LABELLED}{line}\n"));
    (
        exit,
        stderr
            .lines()
            .filter(|l| l.contains("W0513"))
            .map(str::to_string)
            .collect(),
    )
}

#[test]
fn where_a_labelled_variable_is_warned_of_and_where_nothing_is_said() {
    // Said: a labelled variable of two values in an interaction, under type 3.
    for (line, says, case, outcome) in [
        (
            "d.anova(y ~ a * t, type: 3)",
            "warning[W0513]: `t` has value labels and enters the model as a number. Under `type: 3` the test of `a` is taken where `t` is 0, not averaged over its two values, 0 and 1 (line 2)",
            "a labelled 0/1 variable in an interaction, `type: 3`",
            "W0513, the variable and the row it changes named",
        ),
        (
            "d.anova(y ~ a * two, type: 3)",
            "warning[W0513]: `two` has value labels and enters the model as a number. Under `type: 3` the test of `a` is taken where `two` is 0, not averaged over its two values, 1 and 2 (line 2)",
            "a labelled variable of the codes 1 and 2 in an interaction, `type: 3`",
            "W0513: the row is tested where the variable is 0, a value no row has",
        ),
        (
            "d.anova(y ~ a * part, type: 3)",
            "warning[W0513]: `part` has value labels and enters the model as a number. Under `type: 3` the test of `a` is taken where `part` is 0, not averaged over its two values, 0 and 1 (line 2)",
            "a 0/1 variable with a label on one of its two codes, `type: 3`",
            "W0513, as with a label on both",
        ),
        (
            "d.anova(y ~ a * t * x, type: 3)",
            "warning[W0513]: `t` has value labels and enters the model as a number. Under `type: 3` the tests of `a`, `x` and `a:x` are taken where `t` is 0, not averaged over its two values, 0 and 1 (line 2)",
            "a labelled 0/1 variable in a three-way interaction, `type: 3`",
            "W0513, naming every term inside an interaction with the variable",
        ),
        (
            "d.anova(y ~ a * x * t + h * t, type: 3)",
            "warning[W0513]: `t` has value labels and enters the model as a number. Under `type: 3` the tests of `a`, `x`, `h` and `a:x` are taken where `t` is 0, not averaged over its two values, 0 and 1 (line 2)",
            "a labelled 0/1 variable in two interactions written one after the other, `type: 3`",
            "W0513, the rows named in the order of the table",
        ),
        (
            "d.where(h != 2).anova(y ~ a * h, type: 3)",
            "warning[W0513]: `h` has value labels and enters the model as a number. Under `type: 3` the test of `a` is taken where `h` is 0, not averaged over its two values, 0 and 1 (line 2)",
            "a labelled code of three values of which the rows kept have two, `type: 3`",
            "W0513: the values counted are those among the rows used",
        ),
    ] {
        let (exit, warnings) = warnings_of(line);
        assert_eq!(exit, 0, "{line}");
        assert_eq!(warnings, [says], "{line}");
        edge(case, outcome);
    }
    // Not said.
    for (line, case, outcome) in [
        (
            "d.anova(y ~ a * t)",
            "a labelled 0/1 variable in an interaction, `type: 2`",
            "no warning: the table is the same with the variable as a category",
        ),
        (
            "d.anova(y ~ a * t, type: 1)",
            "a labelled 0/1 variable in an interaction, `type: 1`",
            "no warning: the table is the same with the variable as a category",
        ),
        (
            "d.anova(y ~ a + t, type: 3)",
            "a labelled 0/1 variable in no interaction, `type: 3`",
            "no warning: no row depends on how the variable enters",
        ),
        (
            "d.anova(y ~ a * x + t, type: 3)",
            "a labelled 0/1 variable beside an interaction of other terms, `type: 3`",
            "no warning",
        ),
        (
            "d.anova(y ~ a * category(t), type: 3)",
            "a labelled 0/1 variable written `category(t)`, `type: 3`",
            "no warning: it is a category",
        ),
        (
            "d.anova(y ~ a * plain, type: 3)",
            "a 0/1 Int without value labels in an interaction, `type: 3`",
            "no warning: it prints as a number and enters as one",
        ),
        (
            "d.anova(y ~ a * flag, type: 3)",
            "a Bool in an interaction, `type: 3`",
            "no warning (open decision #447)",
        ),
        (
            "d.anova(y ~ a * h, type: 3)",
            "a labelled code of three values in an interaction, `type: 3`",
            "no warning (open decision #447)",
        ),
        (
            "d.anova(y ~ a * sign, type: 3)",
            "a labelled variable of the codes -1 and 1 in an interaction, `type: 3`",
            "no warning: 0 lies midway between the codes, where a category of two levels is tested",
        ),
        (
            "d.anova(y ~ a * log(two), type: 3)",
            "a labelled variable inside an expression, `type: 3`",
            "no warning: the term is the expression, a number the script made",
        ),
        (
            "d.anova(y ~ a * to(t, Float), type: 3)",
            "a labelled 0/1 variable written `to(t, Float)` in the formula, `type: 3`",
            "no warning: the script says that the number is meant",
        ),
        (
            "d.anova(t ~ a * x, type: 3)",
            "a labelled 0/1 variable as the outcome, `type: 3`",
            "no warning: no term lies inside an interaction with it",
        ),
    ] {
        let (exit, warnings) = warnings_of(line);
        assert_eq!(exit, 0, "{line}");
        assert!(warnings.is_empty(), "{line}: {warnings:?}");
        edge(case, outcome);
    }
    // With the codes -1 and 1 the two tables are one, which is why nothing is said.
    let (exit, stdout, stderr) = go(&format!(
        "{LABELLED}let n = d.anova(y ~ a * sign, type: 3)\nlet c = d.anova(y ~ a * category(sign), type: 3)\nabs(n.statistic(\"a\") / c.statistic(\"a\") - 1) <= 1e-12\nabs(n.statistic(\"sign\") / c.statistic(\"sign\") - 1) <= 1e-12\nabs(n.statistic(\"a:sign\") / c.statistic(\"a:sign\") - 1) <= 1e-12\n"
    ));
    assert_eq!(exit, 0, "{stderr}");
    assert_eq!(stdout, "true\ntrue\ntrue\n", "{stderr}");
    // A variable left with one value among the rows used cannot be told from the intercept:
    // type 3 is refused, as before, and the warning is not reached.
    let (exit, _, stderr) = go(&format!(
        "{LABELLED}d.where(t == 0).anova(y ~ a * t, type: 3)\n"
    ));
    assert_eq!(exit, 1);
    assert!(
        stderr.contains("error[Z0401]") && !stderr.contains("W0513"),
        "{stderr}"
    );
    edge(
        "a labelled 0/1 variable with one value among the rows used, in an interaction, `type: 3`",
        "refused (Z0401), as any term that repeats the others, with no warning",
    );
}

#[test]
fn a_labelled_variable_as_printed() {
    let (exit, stdout, stderr) = go(&format!(
        "{LABELLED}d.anova(y ~ a * t, type: 3)\nd.anova(y ~ a * category(t), type: 3)\nd.anova(y ~ a * t * x, type: 3)\nd.anova(y ~ a * two, type: 3)\nlet s = dataset(staff)\ns.anova(productivity ~ region * training, type: 3)\ns.anova(productivity ~ region * category(training), type: 3)\ns.anova(productivity ~ region * training * offer, type: 3)\n"
    ));
    assert_eq!(exit, 0, "{stderr}");
    insta::assert_snapshot!("labelled", format!("{stdout}---\n{stderr}"));
}

// ----- the properties -----

fn property_cases() -> u32 {
    std::env::var("property_cases")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1)
        * 48
}

const LEVELS: [&str; 4] = ["p", "q", "r", "s"];

/// Rows of an outcome, two category codes, a covariate and a whole weight.
fn rows() -> impl Strategy<Value = Vec<(f64, i32, i32, f64, i64)>> {
    prop::collection::vec(
        (-3.0..3.0f64, 0..3i32, 0..3i32, -2.0..2.0f64, 1..4i64),
        14..40,
    )
}

fn layout(rows: &[(f64, i32, i32, f64, i64)]) -> Frame {
    frame_of(vec![
        ("y", Column::floats(rows.iter().map(|r| Some(r.0))).0),
        ("a", category(&LEVELS, rows.iter().map(|r| Some(r.1)))),
        ("b", category(&LEVELS, rows.iter().map(|r| Some(r.2)))),
        ("x", Column::floats(rows.iter().map(|r| Some(r.3))).0),
        ("w", Column::ints(rows.iter().map(|r| Some(r.4)))),
    ])
}

/// Whether each of the two categories has two levels or more among the rows.
fn two_levels_each(rows: &[(f64, i32, i32, f64, i64)]) -> bool {
    let distinct = |pick: fn(&(f64, i32, i32, f64, i64)) -> i32| {
        let mut seen: Vec<i32> = rows.iter().map(pick).collect();
        seen.sort_unstable();
        seen.dedup();
        seen.len() >= 2
    };
    distinct(|r| r.1) && distinct(|r| r.2)
}

fn by_label<'a>(table: &'a Factorial, label: &str) -> &'a zeff_stats::anova_factorial::Row {
    table
        .terms
        .iter()
        .find(|row| row.label == label)
        .unwrap_or_else(|| panic!("no row {label}"))
}

/// The models of the property of W0513: `t` is the labelled variable, `a` and `c` categories
/// and `x` a covariate. Each holds the lower terms of its interactions.
const MODELS: [&str; 11] = [
    "y ~ a * t",
    "y ~ a * t + x",
    "y ~ a + t",
    "y ~ t * x",
    "y ~ a * t * c",
    "y ~ a * t * x",
    "y ~ a * t + c * t",
    "y ~ a * c + t",
    "y ~ a * c + t * x",
    "y ~ c * a * t + x",
    "y ~ a * c * t + x * t",
];

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases()))]

    /// The warning stands where the two tables differ (open decision #332): on any data, with
    /// any two codes, the rows of the type 3 table that change when the labelled variable is
    /// written as a category are the rows the warning names, and no warning is given when no
    /// row changes. Types 1 and 2 are the same table either way.
    #[test]
    fn the_rows_a_labelled_number_is_warned_of_are_the_rows_that_differ_as_a_category(
        more in prop::collection::vec((0..3i32, 0..2i32, 0..2i32), 0..24),
        figures in prop::collection::vec((-3.0..3.0f64, -2.0..2.0f64), 48),
        codes in prop::sample::select(vec![(0i64, 1i64), (1, 2), (3, 7), (-1, 2), (-1, 1), (-4, 4)]),
        model in 0..MODELS.len(),
    ) {
        // Every cell of a × t × c twice, so that no model is short of a cell, then more rows.
        let mut cells: Vec<(i32, i32, i32)> = (0..24).map(|i| (i % 3, (i / 3) % 2, (i / 6) % 2)).collect();
        cells.extend(more);
        let n = cells.len();
        let y = || Column::floats(figures[..n].iter().map(|f| Some(f.0))).0;
        let x = || Column::floats(figures[..n].iter().map(|f| Some(f.1))).0;
        let a = || category(&LEVELS, cells.iter().map(|cell| Some(cell.0)));
        let c = || category(&LEVELS, cells.iter().map(|cell| Some(cell.2)));
        let code = |cell: &(i32, i32, i32)| if cell.1 == 0 { codes.0 } else { codes.1 };
        let as_number = frame_of(vec![
            ("y", y()),
            ("a", a()),
            ("c", c()),
            ("x", x()),
            ("t", labelled(cells.iter().map(|cell| Some(code(cell))), &[(codes.0, "no"), (codes.1, "yes")])),
        ]);
        let as_category = frame_of(vec![
            ("y", y()),
            ("a", a()),
            ("c", c()),
            ("x", x()),
            ("t", category(&LEVELS, cells.iter().map(|cell| Some(cell.1)))),
        ]);
        let text = MODELS[model];
        let number = design(&as_number, text, None);
        let category = design(&as_category, text, None);
        let three = table_of(&number, Kind::Partial);
        prop_assume!(three.is_ok());
        let three = three.unwrap();
        let other = table_of(&category, Kind::Partial).unwrap();
        // The rows that differ, by their sums of squares on the scale of the total.
        let mut differ: Vec<String> = Vec::new();
        for (row, same) in three.terms.iter().zip(&other.terms) {
            prop_assert_eq!(&row.label, &same.label);
            prop_assert_eq!(row.df, same.df);
            if (row.ss - same.ss).abs() > 1e-10 * three.total_ss {
                differ.push(row.label.clone());
            }
        }
        prop_assert!((three.residual_ss - other.residual_ss).abs() <= 1e-10 * three.total_ss);
        let (_, raised) = call_with_warnings(&as_number, text, vec![(TYPE, Value::Int(3))]);
        let expected: Vec<(String, String)> = if differ.is_empty() {
            Vec::new()
        } else {
            vec![warned("t", &differ, [codes.0, codes.1])]
        };
        prop_assert_eq!(&raised, &expected, "{} with the codes {:?}", text, codes);
        // The rule alone names the rows inside an interaction with the variable; with 0 midway
        // between the codes none of them differs, and otherwise each does.
        let inside = tested_at_zero(&number.terms(), "t");
        if codes.0 + codes.1 == 0 {
            prop_assert!(differ.is_empty(), "{} {:?}: {:?}", text, codes, differ);
        } else {
            prop_assert_eq!(&inside, &differ, "{} {:?}", text, codes);
        }
        // Types 1 and 2: one table, and nothing said.
        for (kind, type_number) in [(Kind::Sequential, 1), (Kind::Marginal, 2)] {
            let one = table_of(&number, kind).unwrap();
            let two = table_of(&category, kind).unwrap();
            for (row, same) in one.terms.iter().zip(&two.terms) {
                prop_assert!(
                    (row.ss - same.ss).abs() <= 1e-10 * one.total_ss,
                    "{} type {}: {} {} {}", text, type_number, row.label, row.ss, same.ss
                );
            }
            let (_, raised) = call_with_warnings(&as_number, text, vec![(TYPE, Value::Int(type_number))]);
            prop_assert!(raised.is_empty(), "{} type {}: {:?}", text, type_number, raised);
        }
    }

    #[test]
    fn the_three_types_agree_on_a_balanced_layout(
        a_levels in 2..4usize,
        b_levels in 2..4usize,
        replicates in 2..4usize,
        values in prop::collection::vec(-3.0..3.0f64, 48),
    ) {
        let n = a_levels * b_levels * replicates;
        let values = &values[..n];
        prop_assume!(values.iter().any(|v| *v != values[0]));
        let frame = frame_of(vec![
            ("y", Column::floats(values.iter().map(|v| Some(*v))).0),
            ("a", category(&LEVELS, (0..n).map(|i| Some((i % a_levels) as i32)))),
            ("b", category(&LEVELS, (0..n).map(|i| Some(((i / a_levels) % b_levels) as i32)))),
        ]);
        let built = design(&frame, "y ~ a * b", None);
        let one = table_of(&built, Kind::Sequential);
        prop_assume!(one.is_ok());
        let one = one.unwrap();
        let two = table_of(&built, Kind::Marginal).unwrap();
        let three = table_of(&built, Kind::Partial).unwrap();
        let scale = one.total_ss;
        for ((r1, r2), r3) in one.terms.iter().zip(&two.terms).zip(&three.terms) {
            prop_assert_eq!(&r1.label, &r2.label);
            prop_assert_eq!(&r1.label, &r3.label);
            prop_assert_eq!(r1.df, r2.df);
            prop_assert_eq!(r1.df, r3.df);
            prop_assert!((r1.ss - r2.ss).abs() <= 1e-9 * scale, "{} {} {}", r1.label, r1.ss, r2.ss);
            prop_assert!((r1.ss - r3.ss).abs() <= 1e-9 * scale, "{} {} {}", r1.label, r1.ss, r3.ss);
        }
        // On a balanced layout the terms' sums of squares add up to the model's under every type.
        let sum: f64 = three.terms.iter().map(|r| r.ss).sum();
        prop_assert!((sum - three.model.ss).abs() <= 1e-9 * scale);
    }

    #[test]
    fn the_sums_of_squares_add_up_and_the_marginal_types_ignore_the_order_of_the_terms(
        rows in rows(),
    ) {
        prop_assume!(two_levels_each(&rows));
        let frame = layout(&rows);
        let built = design(&frame, "y ~ a * b + x", None);
        let one = table_of(&built, Kind::Sequential);
        prop_assume!(one.is_ok());
        let one = one.unwrap();
        let scale = one.total_ss;
        // Type 1: the terms' sums of squares are the model's, and the model's and the residual
        // are the total.
        let sum: f64 = one.terms.iter().map(|r| r.ss).sum();
        prop_assert!((sum - one.model.ss).abs() <= 1e-9 * scale, "{sum} {}", one.model.ss);
        prop_assert!((one.model.ss + one.residual_ss - one.total_ss).abs() <= 1e-9 * scale);
        let df: usize = one.terms.iter().map(|r| r.df).sum();
        prop_assert_eq!(df, one.model.df);
        prop_assert_eq!(one.model.df + 1, one.rank);
        // The last term in is adjusted for all the others under every type.
        let two = table_of(&built, Kind::Marginal).unwrap();
        prop_assert!((by_label(&one, "a:b").ss - by_label(&two, "a:b").ss).abs() <= 1e-9 * scale);
        for table in [&one, &two] {
            for row in table.terms.iter().filter(|row| row.df > 0) {
                prop_assert!(row.ss >= -1e-9 * scale);
                prop_assert!(row.f >= -1e-9, "{}", row.f);
                prop_assert!((0.0..=1.0).contains(&row.p), "{}", row.p);
                prop_assert!((-1e-9..=1.0).contains(&row.partial_eta_squared));
            }
            // Partial epsilon squared never exceeds partial eta squared; partial omega squared
            // lies between 0 and partial epsilon squared; both are negative exactly when the
            // row's F is below 1. The same holds on the row of the whole model.
            for row in std::iter::once(&table.model)
                .chain(&table.terms)
                .filter(|row| row.df > 0)
            {
                let (eta, omega, epsilon) = (
                    row.partial_eta_squared,
                    row.partial_omega_squared,
                    row.partial_epsilon_squared,
                );
                prop_assert!(epsilon <= eta, "{}: {epsilon} {eta}", row.label);
                prop_assert!(omega.abs() <= epsilon.abs(), "{}: {omega} {epsilon}", row.label);
                // The figure from F (open decision #101): the formula of Stata's manual on the
                // row's F; never the smaller in size, of the sign of omega squared, and below 1.
                let from_f = row.partial_omega_squared_f;
                let written = (row.f - 1.0) / (row.f + (table.residual_df + 1.0) / row.df as f64);
                prop_assert!(
                    (from_f - written).abs() <= 1e-9 * (1.0 + written.abs()),
                    "{}: {from_f} against {written}",
                    row.label
                );
                prop_assert!(
                    from_f.abs() >= omega.abs() - 1e-12,
                    "{}: {from_f} {omega}",
                    row.label
                );
                prop_assert!(from_f == 0.0 || omega == 0.0 || (from_f < 0.0) == (omega < 0.0));
                prop_assert!(from_f < 1.0);
                prop_assert!(omega == 0.0 || (omega < 0.0) == (epsilon < 0.0));
                prop_assert!(epsilon < 1.0 && omega < 1.0);
                if row.f < 1.0 - 1e-9 {
                    prop_assert!(omega < 0.0 && epsilon < 0.0, "{}: F {}", row.label, row.f);
                }
                if row.f > 1.0 + 1e-9 {
                    prop_assert!(omega > 0.0 && epsilon > 0.0, "{}: F {}", row.label, row.f);
                }
            }
            // On the row of the whole model partial eta squared is R² and partial epsilon
            // squared the adjusted R².
            let r_squared = table.model.ss / table.total_ss;
            let n = table.residual_df + table.rank as f64;
            let adjusted = 1.0 - (1.0 - r_squared) * (n - 1.0) / table.residual_df;
            prop_assert!((table.model.partial_eta_squared - r_squared).abs() <= 1e-9);
            // On that row the two omegas are one figure: N less the model's degrees of freedom
            // is the residual's plus one.
            prop_assert!(
                (table.model.partial_omega_squared_f - table.model.partial_omega_squared).abs()
                    <= 1e-9 * (1.0 + table.model.partial_omega_squared.abs()),
                "{} against {}",
                table.model.partial_omega_squared_f,
                table.model.partial_omega_squared
            );
            prop_assert!(
                (table.model.partial_epsilon_squared - adjusted).abs() <= 1e-9 * (1.0 + adjusted.abs()),
                "{} against {adjusted}",
                table.model.partial_epsilon_squared
            );
        }
        // Types 2 and 3 with the terms written in another order.
        let turned = design(&frame, "y ~ x + b * a", None);
        let two_turned = table_of(&turned, Kind::Marginal).unwrap();
        for (label, other) in [("a", "a"), ("b", "b"), ("x", "x"), ("a:b", "b:a")] {
            let (r, t) = (by_label(&two, label), by_label(&two_turned, other));
            prop_assert_eq!(r.df, t.df);
            prop_assert!((r.ss - t.ss).abs() <= 1e-8 * scale, "{label}: {} {}", r.ss, t.ss);
        }
        match (table_of(&built, Kind::Partial), table_of(&turned, Kind::Partial)) {
            (Ok(three), Ok(three_turned)) => {
                prop_assert_eq!(three.rank, three.columns);
                for (label, other) in [("a", "a"), ("b", "b"), ("x", "x"), ("a:b", "b:a")] {
                    let (r, t) = (by_label(&three, label), by_label(&three_turned, other));
                    prop_assert!((r.ss - t.ss).abs() <= 1e-8 * scale, "{label}: {} {}", r.ss, t.ss);
                }
                // Each term's partial test is the last step of some sequence, so no type 3 sum
                // of squares exceeds what the model explains with the residual.
                prop_assert!((by_label(&three, "a:b").ss - by_label(&two, "a:b").ss).abs() <= 1e-9 * scale);
                prop_assert!((by_label(&three, "x").ss - by_label(&two, "x").ss).abs() <= 1e-8 * scale);
            }
            (Err(Undefined::Aliased { rank, columns }), Err(Undefined::Aliased { .. })) => {
                // An empty cell: fewer independent columns than the model writes.
                prop_assert!(rank < columns);
                prop_assert!(two.rank < two.columns);
            }
            (left, right) => prop_assert!(false, "{left:?} against {right:?}"),
        }
    }

    #[test]
    fn frequency_weights_count_each_row_that_many_times(rows in rows()) {
        prop_assume!(two_levels_each(&rows));
        let weighted = design(&layout(&rows), "y ~ a + b + x", Some(("w", WeightKind::Frequency)));
        let written: Vec<(f64, i32, i32, f64, i64)> = rows
            .iter()
            .flat_map(|r| std::iter::repeat_n((r.0, r.1, r.2, r.3, 1), r.4 as usize))
            .collect();
        let expanded = design(&layout(&written), "y ~ a + b + x", None);
        for kind in [Kind::Sequential, Kind::Marginal, Kind::Partial] {
            match (table_of(&weighted, kind), table_of(&expanded, kind)) {
                (Ok(w), Ok(e)) => {
                    let scale = e.total_ss;
                    prop_assert_eq!(w.residual_df, e.residual_df);
                    prop_assert!((w.residual_ss - e.residual_ss).abs() <= 1e-9 * scale);
                    prop_assert!((w.total_ss - e.total_ss).abs() <= 1e-9 * scale);
                    for (rw, re) in w.terms.iter().zip(&e.terms) {
                        prop_assert_eq!(rw.df, re.df);
                        prop_assert!((rw.ss - re.ss).abs() <= 1e-9 * scale, "{} {}", rw.ss, re.ss);
                        if rw.df > 0 && re.ss > 1e-6 * scale {
                            for (got, want) in [
                                (rw.partial_omega_squared, re.partial_omega_squared),
                                (rw.partial_epsilon_squared, re.partial_epsilon_squared),
                            ] {
                                prop_assert!(
                                    (got - want).abs() <= 1e-7 * (1.0 + want.abs()),
                                    "{}: {got} against {want}",
                                    rw.label
                                );
                            }
                        }
                    }
                }
                (Err(w), Err(e)) => prop_assert_eq!(w, e),
                (w, e) => prop_assert!(false, "{w:?} against {e:?}"),
            }
        }
    }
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

/// A small layout: twelve rows, a of three levels, b and s of two, a covariate and a weight.
const D: &str = "let d = frame(y = [3.1, 4.2, 5.0, 6.3, 2.2, 7.9, 4.4, 5.1, 6.6, 3.8, 4.9, 7.2], a = [\"p\", \"p\", \"p\", \"p\", \"q\", \"q\", \"q\", \"q\", \"r\", \"r\", \"r\", \"r\"], b = [\"u\", \"v\", \"u\", \"v\", \"u\", \"v\", \"u\", \"v\", \"u\", \"v\", \"u\", \"v\"], x = [1.0, 2.5, 0.3, 4.1, 2.2, 3.3, 1.9, 0.7, 2.8, 3.9, 1.1, 2.0], w = [1, 2, 1, 0, 1, 3, 1, 1, 2, 1, 1, 1], s = [\"k\", \"l\", \"k\", \"l\", \"k\", \"l\", \"k\", \"l\", \"k\", \"l\", \"k\", \"l\"]).add(a = category(a), b = category(b))\n";

fn with_d(line: &str) -> (i32, String, String) {
    go(&format!("{D}{line}\n"))
}

#[test]
fn each_form_keeps_its_own_arguments() {
    for (line, code, part) in [
        (
            "d.anova(y ~ a * b, group: a)",
            "Z0401",
            "`group:` belongs to the one-way form",
        ),
        (
            "d.anova(y ~ a * b, equal_var: true)",
            "Z0401",
            "`equal_var:` belongs to the one-way form",
        ),
        (
            "d.anova(y, group: a, type: 3)",
            "Z0401",
            "`type:` belongs to the factorial form",
        ),
        (
            "d.anova(y ~ a * b, type: 4)",
            "Z0401",
            "must be 1, 2 or 3, not 4",
        ),
        (
            "d.anova(y ~ a * b, type: 0)",
            "Z0401",
            "must be 1, 2 or 3, not 0",
        ),
        ("d.anova(y ~ a * b, type: \"2\")", "Z0401", "must be an Int"),
        (
            "d.anova(y ~ a * b, effect: cohen)",
            "Z0402",
            "`cohen` is not one of the allowed words",
        ),
        (
            "d.anova(y ~ a * b - 1)",
            "Z0401",
            "the formula removes the intercept",
        ),
        ("d.anova(y ~ 1)", "Z0401", "has no term to test"),
        ("d.anova(~ a * b)", "Z0322", "one-sided formula"),
        (
            "d.anova(y ~ a + x, weights: w)",
            "Z0411",
            "sampling weights",
        ),
        ("d.anova(y ~ a + s)", "Z0401", "`s` is text"),
        ("d.anova(y ~ a + nosuch)", "Z0101", "no variable `nosuch`"),
    ] {
        let (exit, _, stderr) = with_d(line);
        assert_eq!(exit, 1, "{line}");
        assert!(
            stderr.contains(&format!("error[{code}]")),
            "{line}: {stderr}"
        );
        assert!(stderr.contains(part), "{line}: {stderr}");
        edge(line, &format!("refused, {code}: {part}"));
    }
}

#[test]
fn a_table_that_cannot_be_computed_is_refused_with_the_reason() {
    for (line, code, part) in [
        (
            "d.where(y > 100).anova(y ~ a)",
            "Z0801",
            "no row remains for `anova`",
        ),
        (
            "d.where(a == \"p\").anova(y ~ a + b)",
            "Z0401",
            "`a` has one level among the rows used",
        ),
        (
            "d.add(k = 2.5).anova(k ~ a + b)",
            "Z0401",
            "`k` has the same value in every row used",
        ),
        (
            "d.add(big = y * 1e160).anova(big ~ a)",
            "Z0803",
            "an outcome too large to square",
        ),
        (
            "d.add(big = x * 1e160).anova(y ~ a + big)",
            "Z0803",
            "a term too large to square",
        ),
        (
            "d.anova(y ~ a * b * x)",
            "Z0802",
            "no residual degrees of freedom: 12 observations and 12 estimated columns",
        ),
        (
            "d.add(z = 2 * y + 1).anova(y ~ z)",
            "Z0802",
            "reproduces `y` exactly",
        ),
        (
            "d.where(!(a == \"r\" && b == \"v\")).anova(y ~ a * b, type: 3)",
            "Z0401",
            "`type: 3` cannot adjust each term for every other: 1 of the model's 6 columns is determined by the others",
        ),
        (
            "d.add(x2 = 2 * x).anova(y ~ x + x2, type: 3)",
            "Z0401",
            "a term that repeats the others",
        ),
    ] {
        let (exit, _, stderr) = with_d(line);
        assert_eq!(exit, 1, "{line}");
        assert!(
            stderr.contains(&format!("error[{code}]")),
            "{line}: {stderr}"
        );
        assert!(stderr.contains(part), "{line}: {stderr}");
        edge(line, &format!("refused, {code}: {part}"));
    }
}

#[test]
fn an_empty_cell_a_repeated_term_and_a_model_of_slopes_are_said_in_notes() {
    // An empty cell: types 1 and 2 give the table, the interaction on the degrees of freedom
    // the cells leave it.
    let (exit, stdout, stderr) = with_d("d.where(!(a == \"r\" && b == \"v\")).anova(y ~ a * b)");
    assert_eq!(exit, 0, "{stderr}");
    assert!(stdout.contains("  a:b         1 "), "{stdout}");
    assert!(stdout.contains("  model       4 "), "{stdout}");
    assert!(
        stderr.contains("1 of the model's 6 columns is determined by the others (a combination of levels with no observations, or a term that repeats the others) and carries no degree of freedom"),
        "{stderr}"
    );
    edge(
        "d.where(!(a == \"r\" && b == \"v\")).anova(y ~ a * b)",
        "computed, the interaction on the 1 degree of freedom the cells leave it, with a note that 1 of the model's 6 columns is determined by the others",
    );
    // A variable that repeats another has no test once the other is in the model.
    let (exit, stdout, stderr) = with_d("d.add(x2 = 2 * x).anova(y ~ x + x2)");
    assert_eq!(exit, 0, "{stderr}");
    assert!(stdout.contains("  x           0    0.000\n"), "{stdout}");
    assert!(stdout.contains("  x2          0    0.000\n"), "{stdout}");
    assert!(
        stderr.contains("`x` has no degrees of freedom once the other terms are in the model"),
        "{stderr}"
    );
    assert!(
        stderr.contains("(a term that repeats the others)"),
        "{stderr}"
    );
    assert!(
        stderr.contains("no term of the formula is a category, so each row tests a slope"),
        "{stderr}"
    );
    edge(
        "d.add(x2 = 2 * x).anova(y ~ x + x2)",
        "computed: `x` and `x2` have 0 degrees of freedom each, with a note that `x` has none once the other terms are in the model",
    );
    // Under type 1 the first of the two keeps its degree of freedom.
    let (exit, stdout, stderr) = with_d("d.add(x2 = 2 * x).anova(y ~ x + x2, type: 1)");
    assert_eq!(exit, 0, "{stderr}");
    assert!(stdout.contains("  x           1 "), "{stdout}");
    assert!(stdout.contains("  x2          0 "), "{stdout}");
    edge(
        "d.add(x2 = 2 * x).anova(y ~ x + x2, type: 1)",
        "computed: `x` keeps its 1 degree of freedom and `x2` has 0",
    );
    // Rows with NA and rows of zero weight are counted.
    let (exit, stdout, stderr) = go(
        "let m = frame(y = [1.5, 2.5, NA, 4.5, 5.5, 6.5, 7.5, 3.5, 2.0, 6.0], g = [\"a\", \"a\", \"b\", \"b\", NA, \"c\", \"c\", \"b\", \"a\", \"c\"], w = [1, 1, 1, 0, 1, 2, 1, 1, 1, 1])\nm.anova(y ~ category(g), weights: w, weight_type: frequency)\n",
    );
    assert_eq!(exit, 0, "{stderr}");
    assert!(stdout.contains("N = 8, frequency weights w"), "{stdout}");
    assert!(
        stderr.contains(
            "2 rows with NA in a model variable dropped, 1 row with zero weight left out"
        ),
        "{stderr}"
    );
    edge(
        "rows with NA and a row of zero weight under frequency weights",
        "computed on N = 8, with a note: 2 rows with NA in a model variable dropped, 1 row with zero weight left out",
    );
}

#[test]
fn one_category_gives_the_classical_one_way_table() {
    // `anova(y ~ g)` and `anova(y, group: g, equal_var: true)` are the same test.
    let (exit, stdout, stderr) = with_d(
        "let f = d.anova(y ~ a)\nlet o = d.anova(y, group: a, equal_var: true)\nf.statistic() - o.statistic()\nf.p_values() - o.p_values()\nf.df()\no.df()",
    );
    assert_eq!(exit, 0, "{stderr}");
    let spread = zeff_testkit::spread(&stdout);
    let lines: Vec<&str> = spread.iter().map(String::as_str).collect();
    assert!(lines[0].parse::<f64>().unwrap().abs() < 1e-12, "{stdout}");
    assert!(lines[1].parse::<f64>().unwrap().abs() < 1e-12, "{stdout}");
    // `df()` is a list of two numbers, read here one to a line.
    assert_eq!(lines.len(), 6, "{stdout}");
    assert_eq!(lines[2..4], lines[4..6], "{stdout}");
    assert_eq!(lines[2..4], ["2", "9"], "{stdout}");
}

#[test]
fn one_category_gives_the_measures_of_the_classical_one_way_form() {
    // `anova(y ~ a, effect:)` and `anova(y, group: a, equal_var: true, effect:)` report the same
    // omega squared and the same epsilon squared: with one term the partial measure is the plain
    // one, on the term's row and on the row of the whole model.
    let y = [
        3.1, 4.2, 5.0, 6.3, 2.2, 7.9, 4.4, 5.1, 6.6, 3.8, 4.9, 7.2, 9.5,
    ];
    let frame = frame_of(vec![
        ("y", Column::floats(y.iter().map(|v| Some(*v))).0),
        (
            "a",
            category(&["p", "q", "r"], (0..13).map(|i| Some(i * 3 / 13))),
        ),
    ]);
    let table = table_of(&design(&frame, "y ~ a", None), Kind::Marginal).unwrap();
    let mut omegas: Vec<f64> = Vec::new();
    for word in ["eta", "omega", "omega_f", "epsilon"] {
        let asked = Value::Word(word.to_string());
        let factorial = call(&frame, "y ~ a", vec![(EFFECT, asked.clone())]).unwrap();
        let mut values: Vec<Option<Value>> = vec![None; SLOTS];
        values[0] = Some(Value::Frame(frame.clone()));
        values[1] = Some(Value::Var("y".to_string()));
        values[2] = Some(Value::Var("a".to_string()));
        values[3] = Some(Value::Bool(true));
        values[EFFECT] = Some(asked);
        let args = Args {
            values,
            rest: Vec::new(),
            definitions: Vec::new(),
        };
        let one_way = match with_context("d.anova(y, group: a)", |ctx| anova(ctx, args)) {
            Ok(Value::TestResult(result)) => (*result).clone(),
            _ => panic!("the one-way form refuses"),
        };
        let plain = one_way.effect.as_ref().unwrap();
        let partial = factorial.terms[0].effect.as_ref().unwrap();
        let named = match word {
            "omega_f" => "omega squared from F".to_string(),
            word => format!("{word} squared"),
        };
        assert_eq!(plain.label, named);
        assert_eq!(partial.label, format!("partial {named}"));
        if word.starts_with("omega") {
            omegas.push(plain.value);
            omegas.push(partial.value);
        }
        assert!(
            (plain.value - partial.value).abs() < 1e-12,
            "{word}: {} against {}",
            plain.value,
            partial.value
        );
        let model = match word {
            "eta" => table.model.partial_eta_squared,
            "omega" => table.model.partial_omega_squared,
            "omega_f" => table.model.partial_omega_squared_f,
            _ => table.model.partial_epsilon_squared,
        };
        assert!((model - partial.value).abs() < 1e-12, "{word}");
    }
    // With one term the figure from F is omega squared itself (open decision #101): in the
    // one-way form bit for bit, in a model of one term within rounding.
    assert_eq!(omegas.len(), 4);
    assert_eq!(omegas[0].to_bits(), omegas[2].to_bits());
    assert!((omegas[1] - omegas[3]).abs() < 1e-12, "{omegas:?}");
}

/// `effect: omega_f` (open decision #101, option A; step 38e): the partial omega squared from
/// F, beside `omega`, which stays the ruled formula.
#[test]
fn the_partial_omega_squared_from_f_is_named_and_is_the_larger_in_size() {
    // For each term of a model of several terms the figure from F is the larger in size, and
    // it is the formula of Stata's manual on the row's own F and degrees of freedom.
    let script = [
        "let w = d.anova(y ~ a * b, effect: omega)",
        "let f = d.anova(y ~ a * b, effect: omega_f)",
        "abs(f.effect_size(\"a\")) > abs(w.effect_size(\"a\"))",
        "abs(f.effect_size(\"b\")) > abs(w.effect_size(\"b\"))",
        "abs(f.effect_size(\"a:b\")) > abs(w.effect_size(\"a:b\"))",
        "let stata = (f.statistic(\"b\") - 1) / (f.statistic(\"b\") + (f.df(\"b\")[2] + 1) / f.df(\"b\")[1])",
        "abs(f.effect_size(\"b\") - stata) < 1e-12",
        "f.effect_size()",
        "f.estimates().where(term == \"partial omega squared from F (b)\").n_rows()",
    ]
    .join("\n");
    let (exit, stdout, stderr) = with_d(&script);
    assert_eq!(exit, 0, "{stderr}");
    assert_eq!(
        stdout.lines().collect::<Vec<_>>(),
        ["true", "true", "true", "true", "NA", "1"],
        "{stdout}"
    );
    // F below 1: the figure is negative, printed as it is, with the note of #99 under its name.
    assert_eq!(
        notes_of(&stderr),
        vec![
            "note: F is below 1 for the model and `a`, so their partial omega squared is negative. Read each as no evidence of an effect (line 2)",
            "note: F is below 1 for the model and `a`, so their partial omega squared from F is negative. Read each as no evidence of an effect (line 3)",
        ],
        "{stderr}"
    );
    // The table names the measure in its heading and under it, with the formula.
    let (exit, stdout, stderr) = with_d("d.anova(y ~ a * b, effect: omega_f)");
    assert_eq!(exit, 0, "{stderr}");
    assert!(
        stdout.contains("p value   partial omega squared from F\n"),
        "{stdout}"
    );
    assert!(
        stdout.contains(
            "partial omega squared from F = (F − 1) / (F + (df residual + 1) / df), N = 12"
        ),
        "{stdout}"
    );
    // The word is refused where it is misspelt, with the four words.
    let (exit, _, stderr) = with_d("d.anova(y ~ a * b, effect: omega_g)");
    assert_eq!(exit, 1);
    assert!(stderr.contains("Z0402"), "{stderr}");
    assert!(stderr.contains("eta, omega, omega_f, epsilon"), "{stderr}");
    assert!(stderr.contains("did you mean `omega_f`?"), "{stderr}");
    edge(
        "d.anova(y ~ a * b, effect: omega_g)",
        "refused, Z0402: eta, omega, omega_f, epsilon. Did you mean `omega_f`?",
    );
}

/// The notes of a run on `d` without the two its own first line raises, where `category`
/// replaces `a` and `b`.
fn notes_of(stderr: &str) -> Vec<&str> {
    stderr
        .lines()
        .filter(|l| !l.ends_with("replaced the variable of that name (line 1)"))
        .collect()
}

#[test]
fn the_rows_whose_estimate_is_negative_are_named_in_one_note() {
    // Partial eta squared cannot be negative, so it has no note.
    let (exit, stdout, stderr) = with_d("d.anova(y ~ a * b)");
    assert_eq!(exit, 0, "{stderr}");
    assert!(stdout.contains("partial eta squared"), "{stdout}");
    assert!(notes_of(&stderr).is_empty(), "{stderr}");
    // F is 0.94 for the model and 0.35 for a, 1.96 for b and 1.02 for a:b.
    for word in ["omega", "epsilon"] {
        let (exit, stdout, stderr) = with_d(&format!("d.anova(y ~ a * b, effect: {word})"));
        assert_eq!(exit, 0, "{stderr}");
        assert!(
            stdout.contains(&format!("p value   partial {word} squared")),
            "{stdout}"
        );
        assert!(!stdout.contains("eta squared"), "{stdout}");
        assert_eq!(
            notes_of(&stderr),
            vec![format!(
                "note: F is below 1 for the model and `a`, so their partial {word} squared is negative. Read each as no evidence of an effect (line 2)"
            )],
            "{stderr}"
        );
        let lines: Vec<&str> = stdout.lines().collect();
        let row = |name: &str| -> f64 {
            let line = lines
                .iter()
                .find(|l| l.trim_start().starts_with(&format!("{name} ")))
                .unwrap_or_else(|| panic!("no row {name}: {stdout}"));
            line.split_whitespace().last().unwrap().parse().unwrap()
        };
        assert!(row("model") < 0.0 && row("a") < 0.0, "{stdout}");
        assert!(row("b") > 0.0 && row("a:b") > 0.0, "{stdout}");
        edge(
            &format!("d.anova(y ~ a * b, effect: {word}), F below 1 for the model and `a`"),
            &format!(
                "their partial {word} squared is negative and printed, and one note names the two rows"
            ),
        );
    }
    // One row alone: F is 1.04 for the model, 2.03 for b and 0.05 for x.
    let (exit, _, stderr) = with_d("d.anova(y ~ b + x, type: 1, effect: omega)");
    assert_eq!(exit, 0, "{stderr}");
    assert_eq!(
        notes_of(&stderr),
        vec![
            "note: F is below 1 for `x`, so its partial omega squared is negative. Read it as no evidence of an effect (line 2)"
        ],
        "{stderr}"
    );
    // `estimates()` carries the figure of the table, -0.121, as it is.
    let (exit, stdout, stderr) = with_d(
        "d.anova(y ~ a * b, effect: omega).estimates().where(term == \"partial omega squared (a)\")",
    );
    assert_eq!(exit, 0, "{stderr}");
    assert!(stdout.contains("frame: 1 row × 9 variables"), "{stdout}");
    assert!(stdout.contains("-0.1214506"), "{stdout}");
}

#[test]
fn the_methods_of_the_result_read_the_whole_model_and_estimates_reads_the_terms() {
    let (exit, stdout, stderr) = with_d(
        "let t = d.anova(y ~ a * b + x)\nt.statistic()\nt.df()\nt.n_obs()\nt.estimates().n_rows()",
    );
    assert_eq!(exit, 0, "{stderr}");
    let spread = zeff_testkit::spread(&stdout);
    let lines: Vec<&str> = spread.iter().map(String::as_str).collect();
    assert_eq!(lines[1], "6", "{stdout}");
    assert_eq!(lines[2], "5", "{stdout}");
    assert_eq!(lines[3], "12", "{stdout}");
    assert_eq!(lines[4], "8", "{stdout}");
}

/// One term of the table read by its name (open decision #100, option A; step 38d).
#[test]
fn a_term_of_the_table_is_read_by_its_name() {
    // Each figure is the one `estimates()` holds in the row of that term, bit for bit; a bare
    // name reads as text does, and an interaction is named as the table prints it.
    let script = [
        "let t = d.anova(y ~ a * b + x)",
        "let e = t.estimates()",
        "let a = e.where(term == \"a\")",
        "t.statistic(\"a\") == a.max(statistic)",
        "t.p_values(\"a\") == a.max(p_value)",
        "t.df(\"a\")[1] == a.max(df)",
        "t.df(\"a\")[2] == a.max(df2)",
        "t.effect_size(\"a\") == e.where(term == \"partial eta squared (a)\").max(estimate)",
        "let ab = e.where(term == \"a:b\")",
        "t.statistic(\"a:b\") == ab.max(statistic)",
        "t.p_values(\"a:b\") == ab.max(p_value)",
        "t.df(\"a:b\")[1] == ab.max(df)",
        "t.effect_size(\"a:b\") == e.where(term == \"partial eta squared (a:b)\").max(estimate)",
        "t.statistic(a) == t.statistic(\"a\")",
        "t.p_values(b) == t.p_values(\"b\")",
        "t.df(x)[1] == t.df(\"x\")[1]",
        "t.effect_size(term: b) == t.effect_size(\"b\")",
        "len(t.df(\"a\"))",
    ]
    .join("\n");
    let (exit, stdout, stderr) = with_d(&script);
    assert_eq!(exit, 0, "{stderr}");
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines[..13], ["true"; 13], "{stdout}");
    assert_eq!(lines[13], "2", "{stdout}");
    // Without a name the four are the whole model's, as before; under `effect:` the row's
    // measure is the one asked for.
    let (exit, stdout, stderr) = with_d(
        "let t = d.anova(y ~ a * b, effect: omega)\nt.effect_size(\"a\") == t.estimates().where(term == \"partial omega squared (a)\").max(estimate)\nt.effect_size()\nt.statistic() == t.statistic(\"a\")\n",
    );
    assert_eq!(exit, 0, "{stderr}");
    assert_eq!(stdout, "true\nNA\nfalse\n");
    // A name that is no term of the table, with the terms; the row of the whole model is the
    // call without a name.
    for (line, said) in [
        (
            "d.anova(y ~ a * b).p_values(\"c\")",
            "`c` is not a row of this table",
        ),
        (
            "d.anova(y ~ a * b).statistic(\"a:c\")",
            "did you mean `a:b`? The rows are `a`, `b`, `a:b`",
        ),
        (
            "d.anova(y ~ a * b).df(\"model\")",
            "Without a name the method gives the figure of the whole test",
        ),
        (
            "d.anova(y ~ a * b).effect_size(\"residual\")",
            "`residual` is not a row of this table",
        ),
        // A one-way result has one row and no name for it.
        (
            "d.anova(y, group: a).statistic(\"a\")",
            "a test's result has no terms",
        ),
        (
            "d.anova(y, group: a).p_values(a)",
            "a test's result has no terms",
        ),
        // The methods that read no row of a test's result say which do.
        (
            "d.anova(y ~ a * b).std_errors(\"a\")",
            "`p_values`, `statistic`, `df` and `effect_size` read one row by its name",
        ),
    ] {
        let (exit, _, stderr) = with_d(line);
        assert_eq!(exit, 1, "{line}");
        assert!(stderr.contains("error[Z0414]"), "{line}: {stderr}");
        assert!(stderr.contains(said), "{line}: {stderr}");
    }
}

// ----- the snapshots -----

#[test]
fn every_form_and_every_message() {
    let (exit, stdout, stderr) = go(&format!(
        "{D}d.anova(y ~ a * b)\nd.anova(y ~ a * b + x, type: 1)\nd.anova(y ~ x + a * b, type: 1)\nd.anova(y ~ a * b + x, type: 3)\nd.anova(y ~ a + category(s))\nd.anova(y ~ a + x, weights: w, weight_type: frequency)\nd.anova(y ~ a + x, weights: w, weight_type: analytic)\nd.where(!(a == \"r\" && b == \"v\")).anova(y ~ a * b)\nd.add(x2 = 2 * x).anova(y ~ x + x2)\nd.anova(y ~ x)\nlet wages = dataset(wages).add(lwage = log(wage))\nwages.anova(lwage ~ industry * category(female) + educ)\nwages.anova(lwage ~ industry * category(female) + educ, type: 3)\nwages.where(year == 2010).anova(lwage ~ industry + category(union) + educ * exper, type: 1)\nlet t = d.anova(y ~ a * b + x)\nt.statistic()\nt.df()\nt.p_values()\nt.n_obs()\nt.effect_size()\nt.estimates()\nt.ci()\nt.summary()\nd.anova(y ~ a * b, effect: omega)\nd.anova(y ~ a * b, effect: omega_f)\nd.anova(y ~ a * b + x, type: 3, effect: epsilon)\nd.anova(y ~ a + x, weights: w, weight_type: frequency, effect: omega)\nd.anova(y ~ b, effect: epsilon)\nwages.anova(lwage ~ industry * category(female) + educ, effect: omega)\nwages.anova(lwage ~ industry * category(female) + educ, type: 3, effect: epsilon)\nlet u = d.anova(y ~ a * b + x, effect: epsilon)\nu.estimates()\nu.summary()\n"
    ));
    assert_eq!(exit, 0, "{stderr}");
    insta::assert_snapshot!("forms", format!("{stdout}---\n{stderr}"));
    let mut all = String::new();
    for line in [
        "d.anova(y ~ a * b, group: a)",
        "d.anova(y ~ a * b, equal_var: true)",
        "d.anova(y, group: a, type: 3)",
        "d.anova(y ~ a * b, type: 4)",
        "d.anova(y ~ a * b, type: \"2\")",
        "d.anova(y ~ a * b - 1)",
        "d.anova(y ~ 1)",
        "d.anova(y ~ a + x, weights: w)",
        "d.where(y > 100).anova(y ~ a)",
        "d.where(a == \"p\").anova(y ~ a + b)",
        "d.add(k = 2.5).anova(k ~ a + b)",
        "d.add(big = y * 1e160).anova(big ~ a)",
        "d.add(big = x * 1e160).anova(y ~ a + big)",
        "d.anova(y ~ a * b * x)",
        "d.add(z = 2 * y + 1).anova(y ~ z)",
        "d.where(!(a == \"r\" && b == \"v\")).anova(y ~ a * b, type: 3)",
        "d.add(x2 = 2 * x).anova(y ~ x + x2, type: 3)",
        "d.anova(y ~ a + s)",
        "d.anova(y ~ a * b).p_values(\"c\")",
        "d.anova(y ~ a * b).statistic(\"a:c\")",
        "d.anova(y, group: a).df(\"a\")",
        "d.anova(y ~ a * b).std_errors(\"a\")",
        "d.anova(y ~ a * b, effect: cohen)",
        "d.anova(y ~ a * b, effect: omga)",
    ] {
        let (exit, _, stderr) = with_d(line);
        assert_eq!(exit, 1, "{line}");
        all.push_str(&stderr);
        all.push('\n');
    }
    insta::assert_snapshot!("messages", all);
}
