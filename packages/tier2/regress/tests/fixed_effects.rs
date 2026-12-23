//! `fe:` in `reg` (Language Reference, sections 6, 7.1, 7.2 and 10.2; Engine and Project
//! Specification, section 8.3, point 10, and section 13; release 0.6.0, step 18): against
//! fixest's `feols` on the shipped `wages` and Wooldridge's `wagepan`
//! (`tests/reference/r/fixed_effects.json`); the edge cases of the checklist as a snapshot; the
//! properties that `fe: g` is `category(g)` written out, that the row order changes nothing,
//! that a regressor constant within the groups is absorbed and named, and that fits sharing
//! their effects and rows reuse the group indexes; and `predict` with the effects' part.

use proptest::prelude::*;
use serde_json::Value as Json;
use zeff_columns::{Column, Table};
use zeff_core::runtime::{Args, CallContext, Fail, Files, Randomness};
use zeff_core::value::{Fit, Frame, Value};
use zeff_data::csv::{CsvOptions, read_csv};
use zeff_diagnostics::{Diagnostic, Source, Sources, Span};
use zeff_testkit::{formula, root, run, terms};

struct NoFiles;

impl Files for NoFiles {
    fn read(&self, _: &str, _: Span, _: &str) -> Result<Vec<u8>, Fail> {
        unreachable!("reg reads no file")
    }
}

/// The options of a fit besides its formula.
#[derive(Default, Clone)]
struct Options<'a> {
    fe: Option<&'a str>,
    se: Option<&'a str>,
    cluster: Option<&'a str>,
    weights: Option<&'a str>,
    weight_type: Option<&'a str>,
    level: Option<f64>,
}

/// A call context over a one-line script, for a package body called by hand.
fn with_context<T>(
    script: &str,
    f: impl FnOnce(&mut CallContext<'_>, &Sources) -> Result<T, Fail>,
) -> Result<(T, Vec<String>), String> {
    let mut output = String::new();
    let mut messages: Vec<Diagnostic> = Vec::new();
    let mut random = Randomness::default();
    let mut sources = Sources::new();
    sources.add(Source::new("t.zeff", script));
    let mut ctx = CallContext {
        files: &NoFiles,
        script: "t.zeff",
        text: script,
        columns_used: Vec::new(),
        frame: None,
        group_rows: None,
        callee_span: Span::new(10, 13),
        arg_spans: vec![Some(Span::new(8, 9)), Some(Span::new(14, 20))],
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
    let result = f(&mut ctx, &sources);
    let rendered: Vec<String> = messages.iter().map(|m| m.render(&sources)).collect();
    match result {
        Ok(value) => Ok((value, rendered)),
        Err(e) => Err(e.render(&sources)),
    }
}

/// `reg` through its body: the fit, with the messages, or the error rendered.
fn fit_with(
    table: &Table,
    text: &str,
    options: &Options<'_>,
) -> Result<(Fit, Vec<String>), String> {
    fit_frame(&Frame::new(table.clone()), text, options)
}

/// The same on a frame, which a script's binding shares between its fits.
fn fit_frame(
    frame: &Frame,
    text: &str,
    options: &Options<'_>,
) -> Result<(Fit, Vec<String>), String> {
    let script = format!("let m = d.reg({text})\n");
    with_context(&script, |ctx, _| {
        let args = Args {
            values: vec![
                Some(Value::Frame(frame.clone())),
                Some(Value::Formula(formula(text))),
                options.fe.map(|t| Value::Terms(terms(t))),
                options.se.map(|w| Value::Word(w.to_string())),
                options.cluster.map(|v| Value::Var(v.to_string())),
                options.weights.map(|v| Value::Var(v.to_string())),
                options.weight_type.map(|w| Value::Word(w.to_string())),
                options.level.map(Value::Float),
            ],
            rest: Vec::new(),
            definitions: Vec::new(),
        };
        match zeff_regress::reg::reg(ctx, args)? {
            Value::Fit(fit) => Ok((*fit).clone()),
            other => panic!("not a fit: {other:?}"),
        }
    })
}

/// `fit.predict(newdata:)` through its body.
fn predict_with(fit: &Fit, newdata: &Table) -> Result<(Vec<Option<f64>>, Vec<String>), String> {
    with_context("let p = m.predict(newdata: n)\n", |ctx, _| {
        let args = Args {
            values: vec![
                Some(Value::Fit(std::rc::Rc::new(fit.clone()))),
                Some(Value::Frame(Frame::new(newdata.clone()))),
            ],
            rest: Vec::new(),
            definitions: Vec::new(),
        };
        match zeff_results::interface::predict(ctx, args)? {
            Value::Column(column) => Ok(column.as_floats().expect("floats").collect()),
            other => panic!("not a column: {other:?}"),
        }
    })
}

fn json(file: &str) -> Json {
    let path = root().join("tests/reference").join(file);
    serde_json::from_slice(
        &std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())),
    )
    .unwrap()
}

fn number(value: &Json) -> f64 {
    match value {
        Json::String(s) => match s.as_str() {
            "NA" => f64::NAN,
            "Inf" => f64::INFINITY,
            "-Inf" => f64::NEG_INFINITY,
            other => other.parse().unwrap(),
        },
        Json::Number(n) => n.as_f64().unwrap(),
        other => panic!("not a number: {other}"),
    }
}

fn close(a: f64, b: f64, relative: f64, absolute: f64) -> bool {
    (a.is_nan() && b.is_nan())
        || (a - b).abs() <= relative * a.abs().max(b.abs())
        || (a - b).abs() <= absolute
}

/// The reference of this file: fixest's `feols`, and R's `lm` for the leverages.
const REFERENCE: &str = "r/fixed_effects.json";

/// A comparison with the reference, asserted as `close` judges and entered in the validation
/// record: within the relative tolerance, or within the absolute one where that is the wider
/// at the reference's size (a figure near nought).
fn agrees(
    record: &zeff_validation::Check,
    what: &str,
    got: f64,
    want: f64,
    relative: f64,
    absolute: f64,
) {
    if relative * want.abs() >= absolute {
        record.close(what, got, want, relative, 0.0);
    } else {
        record.close(what, got, want, 0.0, absolute);
    }
}

/// Wooldridge's panel as `fixed_effects.R` writes it beside the references: the same rows fixest
/// fitted.
fn reference_data(file: &str) -> Table {
    let path = root()
        .join("tests/reference/data")
        .join(format!("{file}.csv"));
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    read_csv(&bytes, &CsvOptions::default())
        .unwrap_or_else(|e| panic!("{file}: {e:?}"))
        .table
}

fn table_of(name: &str) -> Table {
    match name {
        "wages" => zeff_datasets::table("wages").expect("the shipped wages"),
        other => reference_data(other),
    }
}

/// The tolerance of the comparison: the class is closed form (1e-6 relative); the projections
/// stop at 1e-8 here and 1e-11 in fixest, and the slowest case (worker and year effects over
/// 3,878 workers) agrees to 1e-8 on its estimates and errors, so the comparison holds every
/// case to 1e-7, ten times tighter than the class.
const RELATIVE: f64 = 1e-7;

#[test]
fn fits_agree_with_fixest() {
    let reference = json(REFERENCE);
    for (name, case) in reference["cases"].as_object().unwrap() {
        let data = case["data"].as_str().unwrap();
        let table = table_of(data);
        // Every comparison of the case is entered in the validation record, as evidence for
        // `reg` on the case's data; the four R² for `r_squared` as well, and the predictions
        // for `predict`.
        let record = zeff_validation::check("reg", REFERENCE, data);
        let text = case["formula"].as_str().unwrap();
        let non_empty = |key: &str| {
            let v = case[key].as_str().unwrap_or("");
            (!v.is_empty()).then_some(v)
        };
        let se = match case["se"].as_str().unwrap() {
            "HC1" => Some("robust"),
            _ => None,
        };
        let options = Options {
            fe: Some(case["fe"].as_str().unwrap()),
            se,
            cluster: non_empty("cluster"),
            weights: non_empty("weights"),
            weight_type: non_empty("weight_type"),
            level: Some(number(&case["level"])),
        };
        let (fit, _) = fit_with(&table, text, &options).unwrap_or_else(|e| panic!("{name}: {e}"));
        let strings = |key: &str| -> Vec<String> {
            let mut v: Vec<String> = case[key]
                .as_array()
                .unwrap()
                .iter()
                .map(|t| t.as_str().unwrap().to_string())
                .collect();
            v.sort();
            v
        };
        let sorted = |mut v: Vec<String>| {
            v.sort();
            v
        };
        record.same(
            &format!("{name}: the terms"),
            &sorted(fit.terms.clone()),
            &strings("terms"),
        );
        record.same(
            &format!("{name}: the omitted terms"),
            &sorted(fit.omitted.clone()),
            &strings("omitted"),
        );
        record.same(
            &format!("{name}: N"),
            &(fit.n as u64),
            &case["nobs"].as_u64().unwrap(),
        );
        record.same(
            &format!("{name}: singletons"),
            &(fit.singletons as u64),
            &case["singletons"].as_u64().unwrap(),
        );
        let sizes: Vec<u64> = fit.effects.iter().map(|e| e.keys.len() as u64).collect();
        let expected_sizes: Vec<u64> = case["fixef_sizes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap())
            .collect();
        record.same(
            &format!("{name}: the levels of each effect"),
            &sizes,
            &expected_sizes,
        );
        record.same(
            &format!("{name}: the t table's df"),
            &(fit.df_residual as u64),
            &case["df_t"].as_u64().unwrap(),
        );
        // The residual degrees of freedom of the fit measures count every effect; under
        // `cluster:` fixest's residual df leaves the nested effects out, which the standard
        // errors test below through the small-sample adjustment.
        if options.cluster.is_none() {
            let df_residual = fit.n - fit.terms.len() - fit.absorbed_parameters;
            record.same(
                &format!("{name}: residual df"),
                &(df_residual as u64),
                &case["df_residual"].as_u64().unwrap(),
            );
        }
        let columns = case["columns"].as_object().unwrap();
        for (i, term) in fit.terms.iter().enumerate() {
            let r = &columns[term];
            let check = |what: &str, zeff: f64, key: &str, relative: f64, absolute: f64| {
                agrees(
                    &record,
                    &format!("{name}: {what} of {term}"),
                    zeff,
                    number(&r[key]),
                    relative,
                    absolute,
                );
            };
            check("estimate", fit.estimates[i], "estimate", RELATIVE, 1e-12);
            check("std.error", fit.std_errors[i], "std_error", RELATIVE, 1e-12);
            check("t value", fit.statistics[i], "t_value", RELATIVE, 1e-10);
            check("p value", fit.p_values[i], "p_value", 1e-6, 1e-12);
            check("ci lower", fit.intervals[i].0, "ci_lower", RELATIVE, 1e-12);
            check("ci upper", fit.intervals[i].1, "ci_upper", RELATIVE, 1e-12);
        }
        let measure = |what: &str, zeff: Option<f64>, key: &str| {
            agrees(
                &record,
                &format!("{name}: {what}"),
                zeff.unwrap_or(f64::NAN),
                number(&case[key]),
                RELATIVE,
                1e-12,
            );
        };
        let fit_measure = zeff_validation::check("r_squared", REFERENCE, data);
        for (what, zeff, key) in [
            ("R² overall", fit.r_squared, "r_squared"),
            (
                "adjusted R² overall",
                fit.adjusted_r_squared,
                "adj_r_squared",
            ),
            ("R² within", fit.r_squared_within, "within_r_squared"),
            (
                "adjusted R² within",
                fit.adjusted_r_squared_within,
                "adj_within_r_squared",
            ),
        ] {
            measure(what, zeff, key);
            agrees(
                &fit_measure,
                &format!("{name}: {what}"),
                zeff.unwrap_or(f64::NAN),
                number(&case[key]),
                RELATIVE,
                1e-12,
            );
        }
        // The weighted residual sum of squares is in the data's units in fixest and in the
        // scaled weights' here; without weights they agree.
        if options.weights.is_none() {
            measure(
                "residual sum of squares",
                Some(fit.residual_sum_of_squares),
                "rss",
            );
        }
        // The fitted values (the effects' part included) and residuals of the first twenty rows
        // fixest used, matched by frame row since the fit holds its rows in the kernel's order;
        // a residual near zero is judged at the outcome's scale (an absolute 1e-7).
        let rows: Vec<usize> = case["rows_20"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap() as usize - 1)
            .collect();
        for (j, &row) in rows.iter().enumerate() {
            let i = fit
                .rows
                .iter()
                .position(|&r| r == row)
                .unwrap_or_else(|| panic!("{name}: row {row} not used"));
            let (fitted, residual) = (
                number(&case["fitted_20"][j]),
                number(&case["residuals_20"][j]),
            );
            agrees(
                &record,
                &format!("{name}: fitted value of row {}", row + 1),
                fit.fitted[i],
                fitted,
                RELATIVE,
                1e-7,
            );
            // A residual is the outcome less the fitted value and carries the fitted value's
            // error at the outcome's scale. One too near nought to agree relatively is asserted
            // at that scale, as before, and left out of the record, where its relative
            // deviation would measure how near nought the residual is and not the engine.
            if (fit.residuals[i] - residual).abs() <= RELATIVE * residual.abs() {
                record.close(
                    &format!("{name}: residual of row {}", row + 1),
                    fit.residuals[i],
                    residual,
                    RELATIVE,
                    0.0,
                );
            } else {
                assert!(
                    (fit.residuals[i] - residual).abs() <= 1e-7,
                    "{name}: residual of row {row}: Zeff {} fixest {residual}",
                    fit.residuals[i]
                );
            }
        }
        // `predict` on the first ten rows of the data, the effects' part included, `NA` where a
        // row has `NA` in a model variable.
        let head = head_of(&table, 10);
        let (predicted, _) = predict_with(&fit, &head).unwrap_or_else(|e| panic!("{name}: {e}"));
        let method = zeff_validation::check("predict", REFERENCE, data);
        for (j, value) in predicted.iter().enumerate() {
            let expected = number(&case["predict_10"][j]);
            // An `NA` stands as a missing value, which agrees with fixest's `NA` alone.
            let value = value.unwrap_or(f64::NAN);
            for check in [&record, &method] {
                agrees(
                    check,
                    &format!("{name}: prediction of row {}", j + 1),
                    value,
                    expected,
                    RELATIVE,
                    1e-7,
                );
            }
        }
    }
}

/// The first `n` rows of a table.
fn head_of(table: &Table, n: usize) -> Table {
    table.take_rows(&(0..n.min(table.rows())).collect::<Vec<_>>())
}

fn printed(script: &str) -> String {
    let outcome = run(script);
    format!("{}{}", outcome.output.stdout, outcome.output.stderr)
}

/// The edge cases of the checklist, through the engine: every row a singleton; one group; an
/// effect collinear with a regressor, absorbed; an effect that is a model variable too; `- 1`
/// with `fe:`; a Date effect; zero weights with `fe:`; `cluster:` nested and not nested in an
/// effect; the refusals of `*`, a range, an expression and the intercept in `fe:`; `hc2`, `hc3`
/// and `influence` with one effect and with several; and the printed fit of section 10.2 with its `report` table.
#[test]
fn the_edge_cases() {
    let mut all = String::new();
    let scripts = [
        // Every row a singleton: the unit effect of a cross-section.
        "let d = frame(id = [1, 2, 3, 4], y = [1.0, 2.0, 3.0, 5.0], x = [1.0, 3.0, 2.0, 4.0])\nd.reg(y ~ x, fe: id)\n",
        // One group: the effect is the intercept.
        "let d = frame(g = [1, 1, 1, 1, 1], y = [1.0, 2.0, 3.0, 5.0, 4.0], x = [1.0, 3.0, 2.0, 4.0, 5.0])\nd.reg(y ~ x, fe: g)\nd.reg(y ~ x)\n",
        // W1004 under weights: the share of variation left is the weighted one, the heavy
        // weights on the group with the large values so that the weighted total shows.
        "let d = frame(g = [1, 1, 1, 2, 2, 2, 3, 3, 3], w = [1, 2, 1, 1, 2, 1, 9, 8, 9], y = [1.0, 2.5, 2.0, 4.0, 3.0, 5.5, 6.0, 7.5, 6.5], x = [10.05, 10.1, 10.0, 20.15, 20.0, 20.05, 30.0, 30.1, 30.05])\nd.reg(y ~ x, fe: g, weights: w, weight_type: analytic)\nd.reg(y ~ x, fe: g)\n",
        // An outcome constant within the effect's groups: the effects fit it, and it is not
        // itself reported as absorbed.
        "let d = frame(g = [1, 1, 1, 2, 2, 2], y = [3.0, 3.0, 3.0, 5.0, 5.0, 5.0], x = [1.0, 2.0, 4.0, 3.0, 5.0, 9.0])\nd.reg(y ~ x, fe: g)\n",
        // An effect whose name needs backticks, alone and in an interaction.
        "let d = frame(`my var` = [1, 1, 1, 2, 2, 2], g = [1, 2, 1, 2, 1, 2], y = [1.0, 2.5, 2.0, 4.0, 3.0, 5.5], x = [1.0, 2.0, 4.0, 3.0, 5.0, 9.0])\nd.reg(y ~ x, fe: `my var`)\nd.reg(y ~ x, fe: `my var`:g)\n",
        // A fixed effect's variable inside a term's arithmetic is a variable of the formula too:
        // in a call, a power, a negation, a list and an interaction.
        "let w = dataset(wages)\nw.reg(log(wage) ~ educ + log(firm), fe: firm)\n",
        "let w = dataset(wages)\nw.reg(log(wage) ~ educ + firm^2, fe: firm)\n",
        "let w = dataset(wages)\nw.reg(log(wage) ~ educ + (-firm), fe: firm)\n",
        "let w = dataset(wages)\nw.reg(log(wage) ~ educ + is_in(educ, [firm]), fe: firm)\n",
        "let w = dataset(wages)\nw.reg(log(wage) ~ educ + educ:firm, fe: firm)\n",
        // A variable of a range is a variable of the formula: an end of the range and a
        // variable inside it are refused alike as fixed effects.
        "let d = frame(y = [1.0, 2.5, 2.0, 4.0, 3.0, 5.5, 6.0, 7.5], x1 = [1, 1, 2, 2, 3, 3, 4, 4], x2 = [1, 2, 1, 2, 1, 2, 1, 2], x3 = [1.0, 3.0, 2.0, 5.0, 4.0, 7.0, 6.0, 9.0])\nd.reg(y ~ x1..x3, fe: x1)\n",
        "let d = frame(y = [1.0, 2.5, 2.0, 4.0, 3.0, 5.5, 6.0, 7.5], x1 = [1, 1, 2, 2, 3, 3, 4, 4], x2 = [1, 2, 1, 2, 1, 2, 1, 2], x3 = [1.0, 3.0, 2.0, 5.0, 4.0, 7.0, 6.0, 9.0])\nd.reg(y ~ x1..x3, fe: x2)\n",
        // An effect that stands before the range in the frame, and one after it, are not of it.
        "let d = frame(g = [1, 1, 1, 1, 2, 2, 2, 2], y = [1.0, 2.5, 2.0, 4.0, 3.0, 5.5, 6.0, 7.5], x1 = [1, 1, 2, 2, 3, 3, 4, 4], x2 = [1, 2, 1, 2, 1, 2, 1, 2], x3 = [1.0, 3.0, 2.0, 5.0, 4.0, 7.0, 6.0, 9.0], h = [1, 2, 2, 1, 1, 2, 2, 1])\nd.reg(y ~ x1..x3, fe: g)\nd.reg(y ~ x1..x3, fe: h)\n",
        // A range written backwards is the design's to refuse, under an effect as without one.
        "let d = frame(g = [1, 1, 1, 1, 2, 2, 2, 2], y = [1.0, 2.5, 2.0, 4.0, 3.0, 5.5, 6.0, 7.5], x1 = [1, 1, 2, 2, 3, 3, 4, 4], x2 = [1, 2, 1, 2, 1, 2, 1, 2], x3 = [1.0, 3.0, 2.0, 5.0, 4.0, 7.0, 6.0, 9.0])\nd.reg(y ~ x3..x1, fe: g)\n",
        // The intercept alone under an effect: nothing to estimate, refused by the fit itself.
        "let d = frame(g = [1, 1, 1, 2, 2, 2], y = [1.0, 2.5, 2.0, 4.0, 3.0, 5.5], x = [1, 2, 3, 4, 5, 6])\nd.reg(y ~ 1, fe: g)\n",
        // A regressor constant within the groups is absorbed and named; `- 1` has no effect.
        "let d = frame(g = [1, 1, 2, 2, 3, 3], z = [10, 10, 20, 20, 30, 30], y = [1.0, 2.0, 3.0, 5.0, 4.0, 7.0], x = [1.0, 3.0, 2.0, 4.0, 5.0, 8.0])\nlet m = d.reg(y ~ x + z, fe: g)\nm\nd.reg(y ~ x - 1, fe: g)\n",
        // A Date effect, and an effect of text.
        "let d = frame(text = [\"2024-01-01\", \"2024-01-01\", \"2024-01-02\", \"2024-01-02\", \"2024-01-03\", \"2024-01-03\"], shop = [\"a\", \"b\", \"a\", \"b\", \"a\", \"b\"], y = [1.0, 2.5, 3.0, 5.0, 4.0, 7.5], x = [1.0, 3.0, 2.0, 4.0, 5.0, 8.0]).add(day = to(text, Date))\nd.reg(y ~ x, fe: day)\nd.reg(y ~ x, fe: shop + day)\n",
        // Zero weights leave their rows out before the groups are made; NA in an effect drops the row.
        "let d = frame(g = [1, 1, 2, 2, 3, 3, 3], w = [1, 0, 1, 2, 1, 1, 1], y = [1.0, 2.5, 3.0, 5.0, 4.0, 7.5, 6.0], x = [1.0, 3.0, 2.0, 4.0, 5.0, 8.0, 7.0])\nd.reg(y ~ x, fe: g, weights: w, weight_type: analytic)\nlet e = frame(g = [1, 1, 2, 2, 3, 3, NA], y = [1.0, 2.5, 3.0, 5.0, 4.0, 7.5, 6.0], x = [1.0, 3.0, 2.0, 4.0, 5.0, 8.0, 7.0])\ne.reg(y ~ x, fe: g)\n",
        // The cluster variable nested in the effect, and the effect nested in the cluster.
        "let w = dataset(wages)\nw.reg(log(wage) ~ educ + female, fe: firm, cluster: worker)\nw.reg(log(wage) ~ educ + female, fe: firm, cluster: industry)\n",
        // The refusals of the checker and of the fit.
        "let w = dataset(wages)\nw.reg(log(wage) ~ educ, fe: firm * year)\n",
        "let w = dataset(wages)\nw.reg(log(wage) ~ educ, fe: educ..exper)\n",
        "let w = dataset(wages)\nw.reg(log(wage) ~ educ, fe: log(firm))\n",
        "let w = dataset(wages)\nw.reg(log(wage) ~ educ, fe: firm - 1)\n",
        "let w = dataset(wages)\nw.reg(log(wage) ~ educ, fe: 1)\n",
        "let w = dataset(wages)\nw.reg(log(wage) ~ educ + firm, fe: firm)\n",
        // Leverage under `fe:`: with one effect, an interaction included, `hc2`, `hc3` and
        // `influence` are available; with several they are refused, naming release 1.1.
        "let w = dataset(wages)\nw.reg(log(wage) ~ educ, fe: firm:year, se: hc3)\n",
        "let w = dataset(wages)\nw.reg(log(wage) ~ educ, fe: firm, se: hc2)\n",
        "let w = dataset(wages)\nw.reg(log(wage) ~ educ, fe: firm).influence()\n",
        "let w = dataset(wages)\nw.reg(log(wage) ~ educ, fe: firm + year, se: hc3)\n",
        "let w = dataset(wages)\nw.reg(log(wage) ~ educ, fe: firm + year, se: hc2)\n",
        "let w = dataset(wages)\nw.reg(log(wage) ~ educ, fe: firm + year).influence()\n",
        "let w = dataset(wages)\nw.reg(log(wage) ~ educ, fe: nowhere)\n",
        // The printed fit of section 10.2, `r_squared`, `report` with and without the within row,
        // and `predict` with the effects' part.
        "let w = dataset(wages)\nlet m1 = w.reg(log(wage) ~ educ + exper + exper^2 + female, se: robust)\nlet m2 = w.reg(log(wage) ~ educ + exper + exper^2 + female, fe: industry + year, cluster: worker)\nm2\nm2.r_squared()\nreport([m1, m2])\nreport([m1, m2], stats: [n_obs, r_squared, r_squared_within])\nm2.predict(newdata: w.head(3))\nm2.fitted()\nm2.residuals()\n",
        // W1004: a regressor that barely varies within the effects' groups.
        "let w = dataset(wages)\nw.reg(log(wage) ~ exper + exper^2, fe: worker + year, cluster: worker)\n",
        // A loop variable as an effect, and an effect given in a bound formula's frame.
        "let w = dataset(wages)\nlet fits = [for g in vars(firm, industry) { w.reg(log(wage) ~ educ, fe: g) }]\nreport(fits)\n",
    ];
    for script in scripts {
        all.push_str(&printed(script));
        all.push_str("----\n");
    }
    insta::assert_snapshot!("edge_cases", all);
}

/// Fixed effects that leave no residual degree of freedom are refused (Z0802), as a model
/// without effects is when it has as many regressors as rows: six rows, three regressors and
/// three groups, under each kind of standard error and for `ivreg`; and two regressors with
/// two sets of effects, whose parameters are three and one. With one degree left the fit is
/// R's (`lm(y ~ x1 + g + h)`: 0.5 with standard error 0.2886751346, t 1.7320508 and p 0.3333333
/// on one degree of freedom).
///
/// Found at release 0.8.0, step 24a2, from the coverage report: the fit saw only the
/// regressors, went on to a variance of 0/0, and ended in an internal error.
#[test]
fn effects_that_leave_no_residual_freedom_are_refused() {
    let frame = "let d = frame(y = [1.0, 2.0, 3.5, 2.5, 4.0, 3.0], x1 = [1.0, 2.0, 4.0, 3.0, 5.5, 2.5], x2 = [0.5, -1.0, 2.0, 1.5, 0.0, 3.0], x3 = [2.0, 0.5, 1.0, -1.0, 3.0, 1.5], z = [1.5, 0.2, 2.2, 1.1, 3.5, 0.9], g = [\"a\", \"a\", \"b\", \"b\", \"c\", \"c\"], h = [\"p\", \"q\", \"p\", \"q\", \"p\", \"q\"])\n";
    for call in [
        "d.reg(y ~ x1 + x2 + x3, fe: g)",
        "d.reg(y ~ x1 + x2 + x3, fe: g, se: robust)",
        "d.reg(y ~ x1 + x2 + x3, fe: g, se: hc3)",
        "d.reg(y ~ x1 + x2 + x3, fe: g, cluster: g)",
        "d.ivreg(y ~ x1 + x2 + x3, fe: g, instruments: x3 ~ z)",
    ] {
        let out = printed(&format!("{frame}{call}\n"));
        assert!(
            out.contains("error[Z0802]: no residual degrees of freedom: 6 rows, 3 regressors and 3 parameters of `fe: g`"),
            "{call}:\n{out}"
        );
        assert!(!out.contains("Z9001"), "{call}:\n{out}");
        let (function, reference) = if call.starts_with("d.ivreg") {
            ("ivreg", "r/iv.json")
        } else {
            ("reg", REFERENCE)
        };
        zeff_validation::check(function, reference, "edge cases").edge(
            &format!("{call}, on six rows in three groups of g"),
            "refused, Z0802: no residual degrees of freedom: 6 rows, 3 regressors and 3 parameters of `fe: g`",
        );
    }
    let two = printed(&format!("{frame}d.reg(y ~ x1 + x2, fe: g + h)\n"));
    assert!(
        two.contains(
            "no residual degrees of freedom: 6 rows, 2 regressors and 4 parameters of `fe: g + h`"
        ),
        "{two}"
    );
    let edges = zeff_validation::check("reg", REFERENCE, "edge cases");
    edges.edge(
        "d.reg(y ~ x1 + x2, fe: g + h), on six rows in three groups of g and two of h",
        "refused: no residual degrees of freedom: 6 rows, 2 regressors and 4 parameters of `fe: g + h`",
    );
    insta::assert_snapshot!("no_residual_freedom_with_effects", two);
    // One degree of freedom left: the fit, as R gives it.
    let one = printed(&format!(
        "{frame}let e = d.reg(y ~ x1, fe: g + h).estimates()\nprint(e)\nprint(e.where(abs(std_error - 0.2886751346) < 1e-9).n_rows())\n"
    ));
    assert!(
        one.contains("x1          0.5   0.2886751    1.732051    1    NA   0.3333333"),
        "{one}"
    );
    assert!(one.ends_with("\n1\n"), "{one}");
    edges.edge(
        "d.reg(y ~ x1, fe: g + h), which leaves one residual degree of freedom",
        "fitted: 0.5 with standard error 0.288675, t 1.73205 and p 0.333333 on one degree of freedom",
    );
}

/// The frame of the property tests: `n` rows in `groups` groups with a group effect, a regressor
/// and a second regressor constant within the groups.
fn panel(n: usize, groups: usize, seed: u64) -> Table {
    let mut stream = zeff_numeric::random::Stream::new(seed, 1, 0);
    let effect: Vec<f64> = (0..groups).map(|_| 4.0 * stream.uniform() - 2.0).collect();
    let mut g = Vec::new();
    let mut x = Vec::new();
    let mut z = Vec::new();
    let mut y = Vec::new();
    for i in 0..n {
        let group = i % groups;
        let xi = 2.0 * stream.uniform() - 1.0;
        g.push(Some((group + 1) as i64));
        x.push(Some(xi));
        z.push(Some(effect[group] * 10.0));
        y.push(Some(
            1.5 * xi + effect[group] + 0.1 * (stream.uniform() - 0.5),
        ));
    }
    Table::new(vec![
        ("g".to_string(), Column::ints(g)),
        ("x".to_string(), Column::floats(x).0),
        ("z".to_string(), Column::floats(z).0),
        ("y".to_string(), Column::floats(y).0),
    ])
    .unwrap()
}

fn property_cases(usual: u32) -> u32 {
    if std::env::var_os("CI").is_some() {
        usual
    } else {
        usual / 4
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(40)))]

    /// A fit with `fe: g` equals the fit with `category(g)` written out, within 1e-10 on the
    /// shared coefficients and their classical errors: one effect is centring by group, exact in
    /// one pass, and the degrees of freedom are the same.
    #[test]
    fn one_effect_is_the_category_written_out(n in 12usize..60, groups in 2usize..5, seed in 1u64..1000) {
        let table = panel(n, groups, seed);
        let (with_fe, _) = fit_with(&table, "y ~ x", &Options { fe: Some("g"), ..Options::default() }).unwrap();
        let (written, _) = fit_with(&table, "y ~ x + category(g)", &Options::default()).unwrap();
        let i = written.terms.iter().position(|t| t == "x").unwrap();
        let j = with_fe.terms.iter().position(|t| t == "x").unwrap();
        prop_assert!(close(with_fe.estimates[j], written.estimates[i], 1e-10, 1e-12), "{} vs {}", with_fe.estimates[j], written.estimates[i]);
        prop_assert!(close(with_fe.std_errors[j], written.std_errors[i], 1e-10, 1e-12), "{} vs {}", with_fe.std_errors[j], written.std_errors[i]);
        prop_assert_eq!(with_fe.df_residual, written.df_residual);
        prop_assert!(close(with_fe.r_squared.unwrap(), written.r_squared.unwrap(), 1e-10, 1e-12));
        prop_assert!(close(with_fe.residual_sum_of_squares, written.residual_sum_of_squares, 1e-10, 1e-12));
    }

    /// Reordering the rows changes nothing: the rows are ordered once by the effect, so a
    /// rotation of the frame gives the same estimates, errors and measures.
    #[test]
    fn the_row_order_changes_nothing(n in 12usize..60, groups in 2usize..5, seed in 1u64..1000, shift in 1usize..11) {
        let table = panel(n, groups, seed);
        let rotated: Vec<usize> = (0..n).map(|i| (i + shift) % n).collect();
        let turned = table.take_rows(&rotated);
        let options = Options { fe: Some("g"), ..Options::default() };
        let (a, _) = fit_with(&table, "y ~ x", &options).unwrap();
        let (b, _) = fit_with(&turned, "y ~ x", &options).unwrap();
        prop_assert!(close(a.estimates[0], b.estimates[0], 1e-12, 1e-14));
        prop_assert!(close(a.std_errors[0], b.std_errors[0], 1e-12, 1e-14));
        prop_assert!(close(a.r_squared_within.unwrap(), b.r_squared_within.unwrap(), 1e-12, 1e-14));
        prop_assert_eq!(a.n, b.n);
    }

    /// A regressor constant within the groups is absorbed by the effect, dropped with the note
    /// that says so, and shown as omitted.
    #[test]
    fn a_regressor_constant_within_groups_is_absorbed(n in 12usize..60, groups in 2usize..5, seed in 1u64..1000) {
        let table = panel(n, groups, seed);
        let (fit, messages) = fit_with(&table, "y ~ x + z", &Options { fe: Some("g"), ..Options::default() }).unwrap();
        prop_assert_eq!(fit.omitted.clone(), vec!["z".to_string()]);
        prop_assert!(messages.iter().any(|m| m.contains("`z` is absorbed by `fe: g` and was dropped")), "{messages:?}");
    }
}

/// Two fits sharing their effects and rows reuse the group indexes (section 8.3, point 10): the
/// counts of built and reused sets, which `--verbose` prints, move by one each.
#[test]
fn fits_sharing_effects_and_rows_reuse_the_group_indexes() {
    let table = panel(40, 4, 7);
    let frame = Frame::new(table.clone());
    zeff_regress::reg::reset_fixed_effect_work();
    let options = Options {
        fe: Some("g"),
        ..Options::default()
    };
    fit_frame(&frame, "y ~ x", &options).unwrap();
    assert_eq!(zeff_regress::reg::fixed_effect_work(), (1, 0));
    // Another formula over the same frame, effects and rows: the indexes and `x` reused.
    let (second, _) = fit_frame(&frame, "y ~ x + z", &options).unwrap();
    assert_eq!(zeff_regress::reg::fixed_effect_work(), (1, 1));
    assert_eq!(second.omitted, vec!["z".to_string()]);
    // The same again with robust errors: the whole fit is reused, nothing rebuilt.
    fit_frame(
        &frame,
        "y ~ x + z",
        &Options {
            se: Some("robust"),
            ..options.clone()
        },
    )
    .unwrap();
    assert_eq!(zeff_regress::reg::fixed_effect_work(), (1, 1));
    // Other rows (a row with NA) build new indexes.
    let mut values: Vec<Option<f64>> = table.column("x").unwrap().as_floats().unwrap().collect();
    values[3] = None;
    let other = Frame::new(table.with_column("x", Column::floats(values).0).unwrap());
    fit_frame(&other, "y ~ x", &options).unwrap();
    assert_eq!(zeff_regress::reg::fixed_effect_work(), (2, 1));
    // The counts go back to zero at the start of a run.
    zeff_regress::reg::reset_fixed_effect_work();
    assert_eq!(zeff_regress::reg::fixed_effect_work(), (0, 0));
}

/// Two effects on an outcome of a small scale: the effects' values are recovered to the
/// outcome's own scale, so that `predict` on the rows of the fit gives the fitted values. The
/// second effect is unbalanced against the first (half the rows in one level), so that one
/// sweep over the effects is not yet the answer.
#[test]
fn predict_recovers_two_effects_on_a_small_scale() {
    let table = panel(60, 5, 9);
    let mut stream = zeff_numeric::random::Stream::new(5, 1, 0);
    let levels: Vec<usize> = (0..table.rows())
        .map(|_| {
            let u = stream.uniform();
            if u < 0.5 {
                0
            } else {
                1 + (u * 6.0) as usize % 3
            }
        })
        .collect();
    let y: Vec<Option<f64>> = table
        .column("y")
        .unwrap()
        .as_floats()
        .unwrap()
        .enumerate()
        .map(|(i, v)| v.map(|v| (v + levels[i] as f64) * 1e-6))
        .collect();
    let h: Vec<Option<i64>> = levels.iter().map(|&l| Some(l as i64)).collect();
    let table = table
        .with_column("y", Column::floats(y).0)
        .unwrap()
        .with_column("h", Column::ints(h))
        .unwrap();
    let (fit, _) = fit_with(
        &table,
        "y ~ x",
        &Options {
            fe: Some("g + h"),
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(fit.effects.len(), 2);
    let (predicted, messages) = predict_with(&fit, &table).unwrap();
    assert!(messages.is_empty(), "{messages:?}");
    let scale = fit.fitted.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    assert!(scale < 1e-4, "the outcome is small: {scale}");
    for (i, &row) in fit.rows.iter().enumerate() {
        let p = predicted[row].unwrap();
        assert!(
            (p - fit.fitted[i]).abs() <= 1e-8 * scale,
            "row {row}: {p} vs {}",
            fit.fitted[i]
        );
    }
}

/// Akaike's and Schwarz's criteria of a fixed-effects fit count the effects' parameters beside
/// the terms, as fixest does: −2ℓ + 2(k + p + 1) and −2ℓ + ln(N)(k + p + 1).
#[test]
fn the_information_criteria_count_the_absorbed_parameters() {
    let table = panel(60, 5, 3);
    let (fit, _) = fit_with(
        &table,
        "y ~ x",
        &Options {
            fe: Some("g"),
            ..Options::default()
        },
    )
    .unwrap();
    assert!(fit.absorbed_parameters > 0, "{}", fit.absorbed_parameters);
    let parameters = (fit.terms.len() + fit.absorbed_parameters) as f64 + 1.0;
    let (_, aic, bic) = zeff_results::interface::likelihood_measures(&fit).unwrap();
    assert!(
        close(
            aic,
            -2.0 * fit.log_likelihood + 2.0 * parameters,
            1e-12,
            1e-12
        ),
        "{aic}"
    );
    assert!(
        close(
            bic,
            -2.0 * fit.log_likelihood + zeff_numeric::maths::log(fit.n as f64) * parameters,
            1e-12,
            1e-12
        ),
        "{bic}"
    );
    // Without effects the count is the terms alone, so the two differ by 2p and p ln N.
    let (plain, _) = fit_with(&table, "y ~ x", &Options::default()).unwrap();
    assert_eq!(plain.absorbed_parameters, 0);
}

/// `predict` adds each row's effects to the regressors' part: on the rows the fit used it gives
/// the fitted values, and a level the fit never saw predicts `NA` with a warning.
#[test]
fn predict_includes_the_effects() {
    let table = panel(30, 3, 11);
    let (fit, _) = fit_with(
        &table,
        "y ~ x",
        &Options {
            fe: Some("g"),
            ..Options::default()
        },
    )
    .unwrap();
    let (predicted, messages) = predict_with(&fit, &table).unwrap();
    assert!(messages.is_empty(), "{messages:?}");
    for (i, &row) in fit.rows.iter().enumerate() {
        let p = predicted[row].unwrap();
        assert!(
            close(p, fit.fitted[i], 1e-12, 1e-14),
            "row {row}: {p} vs {}",
            fit.fitted[i]
        );
    }
    let mut g: Vec<Option<i64>> = table.column("g").unwrap().as_ints().unwrap().collect();
    g[0] = Some(99);
    let unseen = table.with_column("g", Column::ints(g)).unwrap();
    let (predicted, messages) = predict_with(&fit, &unseen).unwrap();
    assert!(predicted[0].is_none());
    assert!(predicted[1].is_some());
    assert!(
        messages.iter().any(|m| m.contains("W0207")
            && m.contains("`g`")
            && m.contains("1 row of newdata holds")
            && m.contains("its prediction is NA")),
        "{messages:?}"
    );
    let edges = zeff_validation::check("predict", REFERENCE, "edge cases");
    edges.edge(
        "newdata with one row at a level of the fixed effect the fit never saw",
        "NA for that row, with W0207: 1 row of newdata holds a level the fit did not see",
    );
    // Two rows with unseen levels: the wording is plural.
    let mut g: Vec<Option<i64>> = table.column("g").unwrap().as_ints().unwrap().collect();
    g[0] = Some(99);
    g[1] = Some(98);
    let unseen = table.with_column("g", Column::ints(g)).unwrap();
    let (predicted, messages) = predict_with(&fit, &unseen).unwrap();
    assert!(predicted[0].is_none() && predicted[1].is_none() && predicted[2].is_some());
    assert!(
        messages
            .iter()
            .any(|m| m.contains("2 rows of newdata hold a level")
                && m.contains("their predictions are NA")),
        "{messages:?}"
    );
    edges.edge(
        "newdata with two rows at levels of the fixed effect the fit never saw",
        "NA for both rows, with the warning in the plural: their predictions are NA",
    );
}

/// Leverage under one absorbed effect (release 0.8.0, step 17), against R's `lm` with the
/// effect's indicators written out (`fixed_effects.json`, `leverage`): the HC2 and HC3 standard
/// errors of sandwich, and through `influence` the leverages of `hatvalues`, `cooks.distance`
/// and `rstudent`, on `wagepan` with the person absorbed, without weights and with hours as
/// analytic weights.
#[test]
fn leverage_under_one_effect_agrees_with_the_indicators_written_out() {
    let reference = json(REFERENCE);
    let cases = reference["leverage"].as_object().unwrap();
    assert_eq!(cases.len(), 2);
    for (name, case) in cases {
        let data = case["data"].as_str().unwrap();
        let table = table_of(data);
        // The standard errors are evidence for `reg`, the measures for `influence`.
        let record = zeff_validation::check("reg", REFERENCE, data);
        let measures = zeff_validation::check("influence", REFERENCE, data);
        let text = case["formula"].as_str().unwrap();
        let weights = case["weights"].as_str().filter(|w| !w.is_empty());
        let numbers =
            |key: &str| -> Vec<f64> { case[key].as_array().unwrap().iter().map(number).collect() };
        let mut kept: Option<Fit> = None;
        for (se, key) in [("hc2", "se_hc2"), ("hc3", "se_hc3")] {
            let options = Options {
                fe: Some("nr"),
                se: Some(se),
                weights,
                weight_type: weights.map(|_| "analytic"),
                ..Options::default()
            };
            let (fit, _) =
                fit_with(&table, text, &options).unwrap_or_else(|e| panic!("{name}: {e}"));
            for ((term, ours), theirs) in fit.terms.iter().zip(&fit.std_errors).zip(numbers(key)) {
                record.close(
                    &format!("{name}: {se} error of {term}"),
                    *ours,
                    theirs,
                    1e-8,
                    0.0,
                );
            }
            kept = Some(fit);
        }
        // The measures of `influence`, for the first twenty rows.
        let fit = kept.unwrap();
        let measured = zeff_regress::diagnostics::measures(&fit);
        for (i, ((h, cooks), studentized)) in numbers("leverage_20")
            .iter()
            .zip(numbers("cooks_20"))
            .zip(numbers("studentized_20"))
            .enumerate()
        {
            assert_eq!(fit.rows[i], i, "{name}: the panel is sorted by person");
            let row = i + 1;
            measures.close(
                &format!("{name}: leverage of row {row}"),
                measured[i].0,
                *h,
                1e-8,
                0.0,
            );
            agrees(
                &measures,
                &format!("{name}: Cook's distance of row {row}"),
                measured[i].1,
                cooks,
                1e-7,
                1e-14,
            );
            measures.close(
                &format!("{name}: studentized residual of row {row}"),
                measured[i].2,
                studentized,
                1e-7,
                0.0,
            );
        }
    }
}

/// A one-way effect by `fe:` gives the leverages of its indicators written out, whatever the
/// data: on small random panels with groups of unequal size, weighted and not. The two fits
/// keep their rows in different orders, so the leverages are compared row by row of the frame.
#[test]
fn one_effect_by_fe_has_the_leverages_of_its_indicators() {
    for seed in 0..12u64 {
        let mut stream = zeff_numeric::random::Stream::new(seed, 17, 0);
        let groups = 4 + seed as usize % 5;
        let n = 40 + 9 * seed as usize;
        let (mut g, mut x, mut w, mut y) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for i in 0..n {
            // The first rows give every group two members; the rest fall unevenly.
            let group = if i < 2 * groups {
                i % groups
            } else {
                ((stream.uniform() * stream.uniform()) * groups as f64) as usize
            };
            let xi = 2.0 * stream.uniform() - 1.0;
            g.push(Some(group as i64 + 1));
            x.push(Some(xi));
            w.push(Some(0.25 + 3.0 * stream.uniform()));
            y.push(Some(1.5 * xi + group as f64 + stream.uniform()));
        }
        let t = Table::new(vec![
            ("g".to_string(), Column::ints(g)),
            ("x".to_string(), Column::floats(x).0),
            ("w".to_string(), Column::floats(w).0),
            ("y".to_string(), Column::floats(y).0),
        ])
        .unwrap();
        for weights in [None, Some("w")] {
            let options = |fe: Option<&'static str>| Options {
                fe,
                weights,
                weight_type: weights.map(|_| "analytic"),
                ..Options::default()
            };
            let (absorbed, _) = fit_with(&t, "y ~ x", &options(Some("g"))).unwrap();
            let (written, _) = fit_with(&t, "y ~ x + category(g)", &options(None)).unwrap();
            let mut by_row = vec![f64::NAN; n];
            for (row, h) in written.rows.iter().zip(&written.leverage) {
                by_row[*row] = *h;
            }
            assert_eq!(absorbed.rows.len(), n, "seed {seed}");
            let mut total = 0.0;
            for (row, h) in absorbed.rows.iter().zip(&absorbed.leverage) {
                assert!(
                    close(*h, by_row[*row], 1e-9, 1e-12),
                    "seed {seed}, row {row}: {h} against {}",
                    by_row[*row]
                );
                total += h;
            }
            // The leverages sum to the number of parameters: the slope and one per group.
            assert!(
                close(total, 1.0 + groups as f64, 1e-9, 0.0),
                "seed {seed}: {total}"
            );
        }
    }
}

/// `cluster:` takes the variables `fe:` takes (release 0.8.0, step 20h): a text variable and
/// a date serve as clusters by the identity of their values, with and without fixed effects,
/// and the errors are fixest's on a character vector and on a Date (`fixed_effects.json`,
/// `identity_clusters`). Before, `reg` refused the first as "text, and a model needs numbers
/// or a category" and the second with a message that named release 0.6.0 as to come.
#[test]
fn a_text_variable_and_a_date_serve_as_clusters() {
    let reference = json(REFERENCE);
    let cases = reference["identity_clusters"].as_object().unwrap();
    assert_eq!(cases.len(), 4);
    // The shipped wages with the industry as text and a date made from the year, as the R
    // script makes them: the day 365 (year − 1970) days after 1 January 1970.
    let wages = table_of("wages");
    let sector: Vec<Option<String>> = wages
        .column("industry")
        .unwrap()
        .as_labels()
        .expect("a category")
        .map(|label| label.map(str::to_string))
        .collect();
    let day: Vec<Option<i32>> = wages
        .column("year")
        .unwrap()
        .as_ints()
        .expect("whole years")
        .map(|year| year.map(|y| (y as i32 - 1970) * 365))
        .collect();
    let table = wages
        .with_column("sector", Column::strs(sector))
        .unwrap()
        .with_column("day", Column::dates(day))
        .unwrap();
    assert_eq!(table.column("sector").unwrap().ty().name(), "Str");
    assert_eq!(table.column("day").unwrap().ty().name(), "Date");
    for (name, case) in cases {
        let options = Options {
            fe: case["fe"].as_str().filter(|fe| !fe.is_empty()),
            cluster: case["cluster"].as_str(),
            ..Options::default()
        };
        let (fit, _) = fit_with(&table, case["formula"].as_str().unwrap(), &options)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        // The cases are on the shipped wages, with the two variables made above.
        let record = zeff_validation::check("reg", REFERENCE, "wages");
        let what = format!("clusters of {name}");
        record.same(
            &format!("{what}: N"),
            &(fit.n as u64),
            &case["n"].as_u64().unwrap(),
        );
        let names: Vec<String> = case["names"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_str().unwrap().to_string())
            .collect();
        record.same(&format!("{what}: the terms"), &fit.terms, &names);
        for (i, term) in names.iter().enumerate() {
            let (b, se) = (number(&case["coefficients"][i]), number(&case["se"][i]));
            record.close(
                &format!("{what}: estimate of {term}"),
                fit.estimates[i],
                b,
                RELATIVE,
                0.0,
            );
            record.close(
                &format!("{what}: clustered error of {term}"),
                fit.std_errors[i],
                se,
                RELATIVE,
                0.0,
            );
        }
        // The same clusters by the category and by the year give the same errors to the bit:
        // a cluster is the identity of its values, whatever their type.
        let twin = Options {
            cluster: Some(if case["cluster"] == "sector" {
                "industry"
            } else {
                "year"
            }),
            ..options
        };
        let (other, _) = fit_with(&table, case["formula"].as_str().unwrap(), &twin).unwrap();
        assert_eq!(fit.std_errors, other.std_errors, "{name}");
    }
}
