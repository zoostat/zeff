//! The result interface (Engine and Project Specification, section 8.1, rule 5; Language
//! Reference, sections 3.7, 3.8 and 10.2; release 0.4.0, step 15; questions 3 (d) and 4): the
//! six methods against R on every reference regression (`tests/reference/r/regression.json`:
//! `coef(summary())`, `confint` at each case's level, `nobs`, the standardized coefficients,
//! `AIC` and `BIC`), and their printed forms, both homes of `summary` and every message through
//! the engine.

use serde_json::Value as Json;
use std::rc::Rc;
use zeff_columns::{Column, Table};
use zeff_core::runtime::{Args, Body, CallContext, Fail, Files, Randomness};
use zeff_core::value::{Fit, Frame, Value};
use zeff_data::csv::{CsvOptions, read_csv};
use zeff_diagnostics::{Diagnostic, Source, Sources, Span};
use zeff_results::interface::{
    ci, estimates, likelihood_measures, n_obs, p_values, standardized, std_errors,
};
use zeff_testkit::{formula, root, run};

struct NoFiles;

impl Files for NoFiles {
    fn read(&self, _: &str, _: Span, _: &str) -> Result<Vec<u8>, Fail> {
        unreachable!("no file is read")
    }
}

#[derive(Default, Clone)]
struct Options<'a> {
    se: Option<&'a str>,
    cluster: Option<&'a str>,
    weights: Option<&'a str>,
    weight_type: Option<&'a str>,
    level: Option<f64>,
}

/// A fit through `reg`'s body, as the regression tests make it.
fn fit_with(table: &Table, text: &str, options: &Options<'_>) -> Rc<Fit> {
    let f = formula(text);
    let mut output = String::new();
    let mut messages: Vec<Diagnostic> = Vec::new();
    let mut random = Randomness::default();
    let script = format!("let m = d.reg({text})\n");
    let mut sources = Sources::new();
    sources.add(Source::new("t.zeff", &script));
    let mut ctx = CallContext {
        files: &NoFiles,
        script: "t.zeff",
        text: &script,
        columns_used: Vec::new(),
        frame: None,
        group_rows: None,
        callee_span: Span::new(10, 13),
        arg_spans: vec![Some(Span::new(8, 9)), Some(Span::new(14, 14 + text.len()))],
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
    let args = Args {
        values: vec![
            Some(Value::Frame(Frame::new(table.clone()))),
            Some(Value::Formula(f)),
            None,
            options.se.map(|w| Value::Word(w.to_string())),
            options.cluster.map(|v| Value::Var(v.to_string())),
            options.weights.map(|v| Value::Var(v.to_string())),
            options.weight_type.map(|w| Value::Word(w.to_string())),
            options.level.map(Value::Float),
        ],
        rest: Vec::new(),
        definitions: Vec::new(),
    };
    match zeff_regress::reg::reg(&mut ctx, args) {
        Ok(Value::Fit(fit)) => fit,
        Ok(other) => panic!("not a fit: {other:?}"),
        Err(e) => panic!("{}", e.render(&sources)),
    }
}

/// A result method called on a fit with the arguments given (the receiver added).
fn call(body: Body, fit: &Rc<Fit>, args: Vec<Option<Value>>) -> Value {
    let mut output = String::new();
    let mut messages: Vec<Diagnostic> = Vec::new();
    let mut random = Randomness::default();
    let mut sources = Sources::new();
    sources.add(Source::new("t.zeff", "m.method()"));
    let mut values = vec![Some(Value::Fit(Rc::clone(fit)))];
    values.extend(args);
    let spans = vec![Some(Span::new(0, 1)); values.len()];
    let mut ctx = CallContext {
        files: &NoFiles,
        script: "t.zeff",
        text: "m.method()",
        columns_used: Vec::new(),
        frame: None,
        group_rows: None,
        callee_span: Span::new(2, 8),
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

fn dataset(file: &str) -> Table {
    let path = root().join("tests/datasets").join(format!("{file}.csv"));
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    read_csv(&bytes, &CsvOptions::default())
        .unwrap_or_else(|e| panic!("{file}: {e:?}"))
        .table
}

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
        "wage1" | "wage2" => reference_data(name),
        other => dataset(other),
    }
}

fn json(file: &str) -> Json {
    let text = std::fs::read_to_string(root().join("tests/reference").join(file)).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn number(value: &Json) -> f64 {
    match value {
        Json::Number(n) => n.as_f64().unwrap(),
        Json::String(s) => match s.as_str() {
            "NA" => f64::NAN,
            "Inf" => f64::INFINITY,
            "-Inf" => f64::NEG_INFINITY,
            t => t.parse().unwrap(),
        },
        other => panic!("not a number: {other}"),
    }
}

/// The reference file every comparison of this file is made with.
const REFERENCE: &str = "r/regression.json";

/// The two entries a comparison of a result method has in the validation record, since it is
/// evidence for two functions: the method, and `reg`, whose fit the method reads. `dataset` is
/// the data of the reference case.
fn method_and_reg(method: &str, dataset: &str) -> [zeff_validation::Check; 2] {
    [
        zeff_validation::check(method, REFERENCE, dataset),
        zeff_validation::check("reg", REFERENCE, dataset),
    ]
}

/// Holds a figure of the engine to R's and enters it in the validation record under each of
/// `records`, within `relative · |theirs| + absolute`: what the comparison of this file
/// allowed before it was recorded (`relative · max(|ours|, |theirs|) + absolute`), or a hair
/// less where the engine's figure is the larger of the two. That comparison never held a
/// missing or an infinite figure to another, and the recorder would hold two of a kind to
/// agree, so both are first required to be numbers: nothing passes here that did not before.
#[track_caller]
fn held(
    records: &[zeff_validation::Check],
    what: &str,
    ours: f64,
    theirs: f64,
    relative: f64,
    absolute: f64,
) {
    assert!(
        ours.is_finite() && theirs.is_finite(),
        "{what}: {ours} against {theirs}"
    );
    for record in records {
        record.close(what, ours, theirs, relative, absolute);
    }
}

/// As `held`, for a figure that may be missing on both sides (a residual, a fitted value or a
/// prediction of a row R gives `NA` for): two missing values agree, as they always did here.
#[track_caller]
fn held_or_missing(
    records: &[zeff_validation::Check],
    what: &str,
    ours: f64,
    theirs: f64,
    relative: f64,
    absolute: f64,
) {
    assert!(
        !ours.is_infinite() && !theirs.is_infinite(),
        "{what}: {ours} against {theirs}"
    );
    for record in records {
        record.close(what, ours, theirs, relative, absolute);
    }
}

/// Enters an edge case of `method`, which the test has just asserted, in the validation
/// record: the case in a few words or the script itself, and what the method does with it.
fn edge(method: &str, case: &str, outcome: &str) {
    zeff_validation::check(method, REFERENCE, "edge cases").edge(case, outcome);
}

fn float(value: &Value) -> f64 {
    match value {
        Value::Float(x) => *x,
        Value::Int(i) => *i as f64,
        Value::Na => f64::NAN,
        other => panic!("not a number: {other:?}"),
    }
}

fn term(name: &str) -> Option<Value> {
    Some(Value::Term(name.to_string()))
}

#[test]
fn the_interface_agrees_with_r_on_every_reference_fit() {
    let reference = json(REFERENCE);
    for (name, case) in reference["cases"].as_object().unwrap() {
        // Every comparison of the case is entered in the validation record on the case's data.
        let data = case["data"].as_str().unwrap();
        let table = table_of(data);
        let text = case["formula"].as_str().unwrap();
        let level = number(&case["level"]);
        let non_empty = |key: &str| {
            let v = case[key].as_str().unwrap_or("");
            (!v.is_empty()).then_some(v)
        };
        let se = match case["se"].as_str().unwrap_or("classical") {
            "classical" => Some("classical"),
            "HC1" => Some("robust"),
            "HC2" => Some("hc2"),
            "HC3" => Some("hc3"),
            _ => None,
        };
        let options = Options {
            se: if non_empty("cluster").is_some() {
                None
            } else {
                se
            },
            cluster: non_empty("cluster"),
            weights: non_empty("weights"),
            weight_type: non_empty("weight_type"),
            level: Some(level),
        };
        let fit = fit_with(&table, text, &options);
        let columns = case["columns"].as_object().unwrap();
        // The mappings: every term with an estimate, in the model's order.
        let errors = match call(std_errors, &fit, vec![None]) {
            Value::Mapping(entries) => entries,
            other => panic!("{name}: std_errors() gave {other:?}"),
        };
        let p = match call(p_values, &fit, vec![None]) {
            Value::Mapping(entries) => entries,
            other => panic!("{name}: p_values() gave {other:?}"),
        };
        assert_eq!(errors.len(), fit.terms.len(), "{name}");
        let of_errors = method_and_reg("std_errors", data);
        let of_p = method_and_reg("p_values", data);
        let of_ci = method_and_reg("ci", data);
        for (i, t) in fit.terms.iter().enumerate() {
            let r = &columns[t];
            assert_eq!(errors[i].0, Value::Str(t.clone()), "{name}: the order");
            let (se_zeff, se_r) = (float(&errors[i].1), number(&r["std_error"]));
            held(
                &of_errors,
                &format!("{name}: {t}: the standard error in the mapping"),
                se_zeff,
                se_r,
                1e-10,
                1e-14,
            );
            let (p_zeff, p_r) = (float(&p[i].1), number(&r["p_value"]));
            held(
                &of_p,
                &format!("{name}: {t}: the p-value in the mapping"),
                p_zeff,
                p_r,
                1e-8,
                1e-14,
            );
            // One term named: the same values, and the interval at the case's level.
            held(
                &of_errors,
                &format!("{name}: {t}: the standard error by name"),
                float(&call(std_errors, &fit, vec![term(t)])),
                se_r,
                1e-10,
                1e-14,
            );
            held(
                &of_p,
                &format!("{name}: {t}: the p-value by name"),
                float(&call(p_values, &fit, vec![term(t)])),
                p_r,
                1e-8,
                1e-14,
            );
            match call(ci, &fit, vec![term(t), Some(Value::Float(level))]) {
                Value::List(limits) => {
                    let (lo, hi) = (float(&limits[0]), float(&limits[1]));
                    held(
                        &of_ci,
                        &format!("{name}: {t}: the lower limit at {level}"),
                        lo,
                        number(&r["ci_lower"]),
                        1e-10,
                        1e-14,
                    );
                    held(
                        &of_ci,
                        &format!("{name}: {t}: the upper limit at {level}"),
                        hi,
                        number(&r["ci_upper"]),
                        1e-10,
                        1e-14,
                    );
                }
                other => panic!("{name}: ci({t}) gave {other:?}"),
            }
        }
        // The table of intervals: one row per term, titled with the level.
        match call(ci, &fit, vec![None, Some(Value::Float(level))]) {
            Value::Table(table) => {
                assert_eq!(table.rows.len(), fit.terms.len(), "{name}");
                assert!(table.title.starts_with("ci: "), "{name}: {}", table.title);
            }
            other => panic!("{name}: ci() gave {other:?}"),
        }
        // The observations.
        let observations = call(n_obs, &fit, vec![]);
        for record in method_and_reg("n_obs", data) {
            record.same(
                &format!("{name}: the observations"),
                &observations,
                &Value::Int(case["nobs"].as_i64().unwrap()),
            );
        }
        // The estimates frame: its shape alone, which is no comparison with R, so nothing of
        // it is entered in the validation record.
        match call(estimates, &fit, vec![]) {
            Value::Frame(frame) => {
                assert_eq!(frame.table.rows(), fit.terms.len(), "{name}");
                let names: Vec<&str> = frame.table.names().iter().map(String::as_str).collect();
                assert_eq!(
                    names,
                    [
                        "term",
                        "estimate",
                        "std_error",
                        "statistic",
                        "df",
                        "df2",
                        "p_value",
                        "ci_lower",
                        "ci_upper"
                    ],
                    "{name}"
                );
            }
            other => panic!("{name}: estimates() gave {other:?}"),
        }
        // The standardized coefficients and the information criteria: what `summary` prints
        // with `standardized: true` and `fit_measures: true`, from the two functions it calls
        // for them, so they are entered under `summary`.
        let of_summary = method_and_reg("summary of a result", data);
        let betas = standardized(&fit);
        for (i, t) in fit.terms.iter().enumerate() {
            let r_beta = number(&columns[t]["beta"]);
            match betas[i] {
                Some(beta) => held(
                    &of_summary,
                    &format!("{name}: {t}: the standardized coefficient"),
                    beta,
                    r_beta,
                    1e-9,
                    1e-12,
                ),
                // A column without variation (the intercept): R writes 0.
                None => assert!(
                    r_beta == 0.0 || r_beta.is_nan(),
                    "{name}: {t} beta {r_beta}"
                ),
            }
        }
        {
            let (log_likelihood, aic, bic) =
                likelihood_measures(&fit).expect("a fit that is not perfect");
            assert_eq!(log_likelihood.to_bits(), fit.log_likelihood.to_bits());
            let (aic_r, bic_r) = (number(&case["aic"]), number(&case["bic"]));
            held(
                &of_summary,
                &format!("{name}: AIC"),
                aic,
                aic_r,
                1e-10,
                1e-12,
            );
            held(
                &of_summary,
                &format!("{name}: BIC"),
                bic,
                bic_r,
                1e-10,
                1e-12,
            );
        }
    }
}

fn printed(script: &str) -> String {
    let outcome = run(script);
    format!(
        "{}--- messages ---\n{}[exit {}]\n",
        outcome.output.stdout, outcome.output.stderr, outcome.exit_code
    )
}

#[test]
fn the_printed_forms_both_homes_of_summary_and_every_message() {
    let scripts = [
        "let m = dataset(wages).reg(log(wage) ~ educ + exper + female)\nm.summary()\nm.summary(standardized: true)\nm.summary(fit_measures: true)\nm.summary(standardized: true, fit_measures: true)\n",
        "let wages = dataset(wages)\nwages.summary([wage, educ])\nlet m = wages.reg(log(wage) ~ educ + female)\nm.summary()\ntype_of(m.summary())\ntype_of(wages.summary([wage]))\n",
        "let m = dataset(wages).reg(log(wage) ~ educ + exper + female)\nm.estimates()\nm.estimates().where(p_value < 0.05)\nm.estimates().n_rows()\n",
        "let m = dataset(wages).reg(log(wage) ~ educ + exper + female)\nm.std_errors()\nm.std_errors(educ)\nm.std_errors(\"exper\")\nlet educ = 5\nm.std_errors(educ)\nm.std_errors()[\"female\"] * 2\nstd_errors(m, female)\n",
        "let m = dataset(wages).reg(log(wage) ~ educ + exper + female)\nm.p_values()\nm.p_values(female)\n",
        "let m = dataset(wages).reg(log(wage) ~ educ + exper + female)\nm.ci()\nm.ci(educ)\nm.ci(educ, level: 0.9)\nm.ci(level: 0.999)\nm.ci().export(\"output/ci.tex\")\n",
        "let m = dataset(wages).reg(log(wage) ~ educ + exper + female)\nm.n_obs()\ndataset(wages).reg(log(wage) ~ educ, weights: exper, weight_type: frequency).n_obs()\n",
        // An omitted term has no estimate: NA by name, absent from the mappings.
        "let m = dataset(wages).add(twice = educ * 2).reg(log(wage) ~ educ + twice + female)\nm.std_errors()\nm.std_errors(twice)\nm.p_values(twice)\nm.ci(twice)\nm.summary(standardized: true)\n",
        // A weighted and a clustered fit keep their standard errors in the accessors.
        "let w = dataset(wages)\nlet c = w.reg(log(wage) ~ educ + female, cluster: worker)\nc.std_errors()\nc.ci(educ)\nlet f = w.reg(log(wage) ~ educ + female, weights: hours)\nf.std_errors(educ)\nf.summary(standardized: true, fit_measures: true)\n",
        "let m = dataset(wages).reg(log(wage) ~ educ + female)\nm.ci(level: 1.5)\n",
        "let m = dataset(wages).reg(log(wage) ~ educ + female)\nm.ci(educ, level: 0)\n",
        "let m = dataset(wages).reg(log(wage) ~ educ + female)\nm.std_errors(nope)\n",
        "let m = dataset(wages).reg(log(wage) ~ educ + female)\nm.p_values(\"educ:female\")\n",
        "let m = dataset(wages).reg(log(wage) ~ educ + female)\nm.summary(standardized: 1)\n",
        "dataset(wages).std_errors()\n",
        "let m = dataset(wages).reg(log(wage) ~ educ + female)\nm.std_errors(educ) + m.ci()\n",
    ];
    let mut all = String::new();
    for script in scripts {
        all.push_str(&format!("> {script}{}\n", printed(script)));
    }
    insta::assert_snapshot!("interface", all);
    // The layout of the summary of a regression is no other program's: it is held by the
    // output stored above, which prints it seven times on the shipped wages (plain,
    // standardized, with the fit measures, with both, beside the summary of the frame, with
    // an omitted term, and weighted).
    zeff_validation::check("summary of a result", zeff_validation::STORED, "wages").agreed(
        "the summary of a regression as it prints: plain, standardized, with the fit measures, with an omitted term and weighted",
        7,
    );
}

// ----- the estimator interface, part 1 (step 16) -----

fn column_values(value: &Value) -> Vec<f64> {
    match value {
        Value::Column(c) => c
            .as_floats()
            .expect("a Float column")
            .map(|v| v.unwrap_or(f64::NAN))
            .collect(),
        other => panic!("not a column: {other:?}"),
    }
}

#[test]
fn the_estimator_interface_agrees_with_r_on_every_reference_fit() {
    use zeff_results::interface::{coef, fit_measures, fitted, predict, residuals, vcov};
    let reference = json(REFERENCE);
    for (name, case) in reference["cases"].as_object().unwrap() {
        // Every comparison of the case is entered in the validation record on the case's data.
        let data = case["data"].as_str().unwrap();
        let table = table_of(data);
        let text = case["formula"].as_str().unwrap();
        let level = number(&case["level"]);
        let non_empty = |key: &str| {
            let v = case[key].as_str().unwrap_or("");
            (!v.is_empty()).then_some(v)
        };
        let se = match case["se"].as_str().unwrap_or("classical") {
            "classical" => Some("classical"),
            "HC1" => Some("robust"),
            "HC2" => Some("hc2"),
            "HC3" => Some("hc3"),
            _ => None,
        };
        let options = Options {
            se: if non_empty("cluster").is_some() {
                None
            } else {
                se
            },
            cluster: non_empty("cluster"),
            weights: non_empty("weights"),
            weight_type: non_empty("weight_type"),
            level: Some(level),
        };
        let fit = fit_with(&table, text, &options);
        let columns = case["columns"].as_object().unwrap();
        // The coefficients, by term and one by one.
        let estimates = match call(coef, &fit, vec![None]) {
            Value::Mapping(entries) => entries,
            other => panic!("{name}: coef() gave {other:?}"),
        };
        let of_coef = method_and_reg("coef", data);
        for (i, t) in fit.terms.iter().enumerate() {
            let r = number(&columns[t]["estimate"]);
            assert_eq!(estimates[i].0, Value::Str(t.clone()), "{name}");
            held(
                &of_coef,
                &format!("{name}: {t}: the coefficient in the mapping"),
                float(&estimates[i].1),
                r,
                1e-10,
                1e-14,
            );
            held(
                &of_coef,
                &format!("{name}: {t}: the coefficient by name"),
                float(&call(coef, &fit, vec![term(t)])),
                r,
                1e-10,
                1e-14,
            );
        }
        // The variance matrix: the fit's values against R's by name, and the table's cells the
        // printed form of those values.
        let r_terms: Vec<String> = case["vcov_terms"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t.as_str().unwrap().to_string())
            .collect();
        let r_vcov = case["vcov"].as_array().unwrap();
        let k = fit.terms.len();
        assert_eq!(r_terms.len(), k, "{name}: the terms of vcov");
        // R writes each row of the matrix as an object keyed by the column's term.
        let position = |t: &str| r_terms.iter().position(|x| x == t).unwrap();
        match call(vcov, &fit, vec![]) {
            Value::Table(table) => {
                assert_eq!(table.rows.len(), k, "{name}");
                assert_eq!(table.columns.len(), k + 1, "{name}");
                assert!(table.title.starts_with("vcov: "), "{name}: {}", table.title);
                // The method gives the matrix as a table of printed cells, which holds no
                // number to measure. Each cell is first held to be the printed form of the
                // fit's value, and that value is then held to R's: the two together say that
                // `vcov` prints R's matrix, and the deviation entered under it is that of the
                // value its cell prints.
                let of_vcov = method_and_reg("vcov", data);
                for (i, row) in table.rows.iter().enumerate() {
                    let ti = &fit.terms[i];
                    assert_eq!(row[0], *ti);
                    for (j, tj) in fit.terms.iter().enumerate() {
                        let z = fit.vcov[i * k + j];
                        assert_eq!(row[j + 1], zeff_core::display::format_float(z), "{name}");
                        let r = number(&r_vcov[position(ti)][tj.as_str()]);
                        held(
                            &of_vcov,
                            &format!("{name}: the covariance of {ti} and {tj}"),
                            z,
                            r,
                            1e-10,
                            1e-16,
                        );
                    }
                }
            }
            other => panic!("{name}: vcov() gave {other:?}"),
        }
        // The fit measures.
        match call(fit_measures, &fit, vec![]) {
            Value::Record(fields) => {
                let field = |n: &str| {
                    float(
                        &fields
                            .iter()
                            .find(|(f, _)| f == n)
                            .unwrap_or_else(|| panic!("{name}: no field {n}"))
                            .1,
                    )
                };
                let of_measures = method_and_reg("fit_measures", data);
                for (ours, theirs, absolute) in [
                    ("r_squared", "r_squared", 1e-14),
                    ("adjusted", "adj_r_squared", 1e-14),
                    ("log_likelihood", "log_likelihood", 1e-12),
                    ("aic", "aic", 1e-12),
                    ("bic", "bic", 1e-12),
                ] {
                    held(
                        &of_measures,
                        &format!("{name}: {ours}"),
                        field(ours),
                        number(&case[theirs]),
                        1e-10,
                        absolute,
                    );
                }
            }
            other => panic!("{name}: fit_measures() gave {other:?}"),
        }
        // Residuals and fitted values: full length, NA in the dropped rows, the first twenty of
        // the rows used as R gives them (R replicates the rows under frequency weights, so those
        // cases are compared in length alone).
        let frequency = options.weight_type == Some("frequency") && options.weights.is_some();
        for (method, body, key, own) in [
            (
                "residuals",
                residuals as Body,
                "residuals_20",
                &fit.residuals,
            ),
            ("fitted", fitted as Body, "fitted_20", &fit.fitted),
        ] {
            let values = column_values(&call(body, &fit, vec![]));
            assert_eq!(values.len(), table.rows(), "{name}: the length");
            for (i, &row) in fit.rows.iter().enumerate() {
                assert!(
                    values[row].to_bits() == own[i].to_bits(),
                    "{name}: row {row}"
                );
            }
            let dropped = (0..table.rows()).filter(|r| values[*r].is_nan()).count();
            assert_eq!(dropped, table.rows() - fit.rows.len(), "{name}: NA rows");
            if dropped > 0 {
                edge(
                    method,
                    "a fit that left rows of its frame out for a missing value",
                    "a column as long as the frame, NA in each row the fit left out",
                );
            }
            if !frequency {
                let of_method = method_and_reg(method, data);
                let r_values: Vec<f64> = case[key].as_array().unwrap().iter().map(number).collect();
                for (i, r) in r_values.iter().enumerate() {
                    let z = values[fit.rows[i]];
                    held_or_missing(
                        &of_method,
                        &format!("{name}: {method} of row {} of the rows used", i + 1),
                        z,
                        *r,
                        1e-9,
                        1e-12,
                    );
                }
            }
        }
        // Predictions for the first ten rows, as R's `predict` on the same rows.
        let ten: Vec<usize> = (0..10).collect();
        let newdata = Value::Frame(Frame::new(table.take_rows(&ten)));
        let predicted = column_values(&call(predict, &fit, vec![Some(newdata)]));
        let r_predicted: Vec<f64> = case["predict_10"]
            .as_array()
            .unwrap()
            .iter()
            .map(number)
            .collect();
        assert_eq!(predicted.len(), 10, "{name}");
        let of_predict = method_and_reg("predict", data);
        for (i, r) in r_predicted.iter().enumerate() {
            held_or_missing(
                &of_predict,
                &format!("{name}: the prediction for row {}", i + 1),
                predicted[i],
                *r,
                1e-9,
                1e-12,
            );
        }
    }
}

#[test]
fn the_estimator_methods_print_and_every_message() {
    let scripts = [
        "let m = dataset(wages).reg(log(wage) ~ educ + exper + female)\nm.coef()\nm.coef(educ)\nm.coef(\"female\")\nm.vcov()\nm.fit_measures()\nm.fit_measures().aic\nm.fit_measures().r_squared\n",
        "let wages = dataset(wages)\nlet m = wages.reg(log(wage) ~ educ + exper + female)\nlet r = m.residuals()\ntype_of(r)\nwages.add(res = m.residuals(), yhat = m.fitted()).summary([res, yhat])\nwages.add(res = m.residuals()).where(is_missing(res)).n_rows()\n",
        "let wages = dataset(wages)\nlet m = wages.reg(log(wage) ~ educ + exper + female + industry)\nm.predict(newdata: wages.head(5))\nm.predict(newdata: frame(educ = [12, 16], exper = [5, 10], female = [0, 1], industry = [\"Retail\", \"Finance\"]))\nm.predict(newdata: frame(educ = [12, 16, NA], exper = [5, 10, 2], female = [0, 1, 1], industry = [\"Retail\", \"Space\", \"Health\"]))\n",
        // A sum contrast and a base: the new design uses the fit's levels in the fit's order, and
        // the two parameterisations predict the same values.
        "let wages = dataset(wages)\nlet m = wages.reg(log(wage) ~ educ + category(industry, contrast: sum))\nm.predict(newdata: wages.head(3))\nlet b = wages.reg(log(wage) ~ educ + base(industry, \"Retail\"))\nb.predict(newdata: wages.head(3))\n",
        // An omitted term: no coefficient, and no part in a prediction.
        "let wages = dataset(wages)\nlet m = wages.add(twice = educ * 2).reg(log(wage) ~ educ + twice)\nm.coef()\nm.coef(twice)\nm.vcov()\nm.predict(newdata: frame(educ = [12], twice = [99]))\n",
        "let m = dataset(wages).reg(log(wage) ~ educ + exper + female)\nm.predict()\n",
        "let m = dataset(wages).reg(log(wage) ~ educ + exper + female)\nm.predict(newdata: frame(educ = [12], exper = [5]))\n",
        "let m = dataset(wages).reg(log(wage) ~ educ + exper + female)\nm.predict(newdata: 5)\n",
        "let m = dataset(wages).reg(log(wage) ~ educ + exper + female)\nm.predict(newdata: frame(educ = [\"twelve\"], exper = [5], female = [0]))\n",
        "let m = dataset(wages).reg(log(wage) ~ educ + exper + female)\nm.coef(nope)\n",
        "dataset(wages).vcov()\n",
    ];
    let mut all = String::new();
    for script in scripts {
        all.push_str(&format!("> {script}{}\n", printed(script)));
    }
    insta::assert_snapshot!("estimator", all);
}

// ----- the survivors of the weekly mutation run (release 0.4.0, step 22a) -----

/// A regressor without variation (a constant column in a model without an intercept) has no
/// standardized coefficient, as the intercept has none.
#[test]
fn a_constant_regressor_has_no_standardized_coefficient() {
    let column = |values: &[f64]| Column::floats(values.iter().map(|v| Some(*v))).0;
    let table = Table::new(vec![
        ("y".to_string(), column(&[3.5, 1.0, 2.5, 4.0])),
        ("one".to_string(), column(&[1.0, 1.0, 1.0, 1.0])),
        ("a".to_string(), column(&[2.0, 1.0, 3.0, 5.0])),
    ])
    .unwrap();
    let fit = fit_with(&table, "y ~ one + a - 1", &Options::default());
    assert_eq!(fit.terms, ["one", "a"]);
    let betas = standardized(&fit);
    assert!(betas[0].is_none() && betas[1].is_some(), "{betas:?}");
    edge(
        "summary of a result",
        "a regressor that does not vary, in a model without an intercept",
        "no standardized coefficient for it, as the intercept has none",
    );
}

#[test]
fn a_constant_outcome_has_no_standardized_coefficient() {
    let column = |values: &[f64]| Column::floats(values.iter().map(|v| Some(*v))).0;
    let table = Table::new(vec![
        ("y".to_string(), column(&[2.0, 2.0, 2.0, 2.0])),
        ("a".to_string(), column(&[2.0, 1.0, 3.0, 5.0])),
    ])
    .unwrap();
    let fit = fit_with(&table, "y ~ a", &Options::default());
    assert_eq!(fit.outcome_sd, 0.0);
    let betas = standardized(&fit);
    assert!(betas.iter().all(Option::is_none), "{betas:?}");
    edge(
        "summary of a result",
        "an outcome that does not vary",
        "no standardized coefficient for any term",
    );
}

/// A level of exactly one is outside (0, 1) and refused, as zero is.
#[test]
fn a_level_of_one_is_refused() {
    let outcome = run("let m = dataset(wages).reg(log(wage) ~ educ)\nm.ci(educ, level: 1)\n");
    assert_ne!(outcome.exit_code, 0);
    let err = &outcome.output.stderr;
    assert!(
        err.contains("Z0401") && err.contains("strictly between 0 and 1"),
        "{err}"
    );
    edge(
        "ci",
        "dataset(wages).reg(log(wage) ~ educ).ci(educ, level: 1)",
        "refused, Z0401: `level:` is a probability strictly between 0 and 1",
    );
}

// ----- the boundaries of the methods (release 0.10.0, the validation record) -----

/// The plain boundaries of the methods, which the two snapshots above hold among everything
/// else they print: a term that is not in the model, a term omitted as collinear, a level
/// outside (0, 1), a prediction without its frame or for a level the fit never saw, and the
/// observations under frequency weights. Each is asserted here by its code and its phrase and
/// entered in the validation record as an edge case of its method.
#[test]
fn the_plain_boundaries_of_each_method() {
    const M: &str = "let m = dataset(wages).reg(log(wage) ~ educ + female)\n";
    // `twice` is twice `educ`, so the fit omits it as collinear.
    const T: &str =
        "let m = dataset(wages).add(twice = educ * 2).reg(log(wage) ~ educ + twice + female)\n";

    let refused = [
        (
            "std_errors",
            "m.std_errors(nope)",
            "Z0414",
            "`nope` is not a term of this fit",
        ),
        (
            "p_values",
            "m.p_values(\"educ:female\")",
            "Z0414",
            "`educ:female` is not a term of this fit",
        ),
        (
            "coef",
            "m.coef(nope)",
            "Z0414",
            "`nope` is not a term of this fit",
        ),
        (
            "ci",
            "m.ci(level: 1.5)",
            "Z0401",
            "`level:` is a probability strictly between 0 and 1, but this is 1.5",
        ),
        (
            "ci",
            "m.ci(educ, level: 0)",
            "Z0401",
            "`level:` is a probability strictly between 0 and 1, but this is 0",
        ),
        (
            "predict",
            "m.predict()",
            "Z0406",
            "`predict` needs `newdata:`, the frame to predict for",
        ),
        (
            "predict",
            "m.predict(newdata: frame(educ = [12]))",
            "Z0101",
            "no variable `female` in `the frame`",
        ),
        (
            "predict",
            "m.predict(newdata: 5)",
            "Z0401",
            "`newdata` of `predict` must be a Frame, but this is an Int",
        ),
        (
            "summary of a result",
            "m.summary(standardized: 1)",
            "Z0401",
            "`standardized` of `summary` must be a Bool, but this is an Int",
        ),
    ];
    for (method, call, code, said) in refused {
        let outcome = run(&format!("{M}{call}\n"));
        assert_ne!(outcome.exit_code, 0, "{call}");
        let err = &outcome.output.stderr;
        assert!(
            err.contains(&format!("error[{code}]: {said}")),
            "{call}: {err}"
        );
        edge(
            method,
            &format!("{call}, on a fit of log(wage) ~ educ + female"),
            &format!("refused, {code}: {said}"),
        );
    }

    // A term the fit omitted has no estimate: `NA` by its name, and no part in the matrix.
    for (method, call) in [
        ("std_errors", "m.std_errors(twice)"),
        ("p_values", "m.p_values(twice)"),
        ("ci", "m.ci(twice)"),
        ("coef", "m.coef(twice)"),
    ] {
        let outcome = run(&format!("{T}{call}\n"));
        assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
        assert_eq!(outcome.output.stdout.trim(), "NA", "{call}");
        edge(
            method,
            &format!("{call}, where the fit omitted `twice` as collinear"),
            "NA",
        );
    }
    let outcome = run(&format!("{T}m.vcov()\n"));
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let matrix = &outcome.output.stdout;
    assert!(matrix.contains("vcov: classical"), "{matrix}");
    assert!(
        matrix.contains("female") && !matrix.contains("twice"),
        "{matrix}"
    );
    edge(
        "vcov",
        "m.vcov(), where the fit omitted `twice` as collinear",
        "the matrix of the terms that have an estimate; the omitted term has no row and no column",
    );

    // A level of a category the fit never saw: the row's prediction is NA, with a warning.
    let outcome = run(
        "let wages = dataset(wages)\nlet m = wages.reg(log(wage) ~ educ + industry)\nm.predict(newdata: frame(educ = [12, 16], industry = [\"Retail\", \"Space\"]))\n",
    );
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert!(
        outcome.output.stderr.contains(
            "warning[W0207]: 1 row of newdata holds a level of `industry` the fit never saw, so its prediction is NA"
        ),
        "{}",
        outcome.output.stderr
    );
    assert!(
        outcome
            .output
            .stdout
            .lines()
            .any(|line| line.trim() == "NA"),
        "{}",
        outcome.output.stdout
    );
    edge(
        "predict",
        "newdata with a level of `industry` the fit never saw",
        "NA for that row, with W0207: the level was never seen by the fit",
    );

    // Frequency weights: the observations are the sum of the weights, and a row of weight
    // nought is no observation.
    let outcome = run(
        "dataset(wages).reg(log(wage) ~ educ, weights: exper, weight_type: frequency).n_obs()\n",
    );
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert_eq!(outcome.output.stdout.trim(), "273933");
    assert!(
        outcome.output.stderr.contains(
            "note: 340 rows with a zero weight left out of the estimate and the observation count"
        ),
        "{}",
        outcome.output.stderr
    );
    edge(
        "n_obs",
        "dataset(wages).reg(log(wage) ~ educ, weights: exper, weight_type: frequency).n_obs()",
        "273933, the sum of the weights; the 340 rows of weight nought are left out, with a note",
    );
}

/// The boundaries of `fit_measures`, each asserted and entered in the validation record: an
/// outcome that does not vary has no R-squared, which is `NA` with a note that says why; a fit
/// that is essentially perfect has an R-squared of one; and a result that is no fitted model
/// has no measures of fit.
#[test]
fn the_boundaries_of_fit_measures() {
    let record = zeff_validation::check("fit_measures", "r/regression.json", "edge cases");

    let script = "frame(y = [3, 3, 3, 3, 3], x = [1, 2, 3, 4, 5]).reg(y ~ x).fit_measures()";
    let outcome = run(&format!("{script}\n"));
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert!(
        outcome
            .output
            .stdout
            .contains("r_squared: NA\nadjusted: NA\n"),
        "{}",
        outcome.output.stdout
    );
    assert!(
        outcome
            .output
            .stderr
            .contains("note: `y` has no variation, so R² is undefined"),
        "{}",
        outcome.output.stderr
    );
    record.edge(
        script,
        "R-squared is NA, with a note that the outcome has no variation",
    );

    let script = "frame(y = [1, 2, 3, 4, 5], x = [2, 4, 6, 8, 10]).reg(y ~ x).fit_measures()";
    let outcome = run(&format!("{script}\n"));
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert!(
        outcome
            .output
            .stdout
            .contains("r_squared: 1\nadjusted: 1\n"),
        "{}",
        outcome.output.stdout
    );
    assert!(
        outcome.output.stderr.contains(
            "note: the fit is essentially perfect, so the standard errors, the t values, the measures of influence and the likelihood say nothing"
        ),
        "{}",
        outcome.output.stderr
    );
    // Its likelihood is the logarithm of a residual sum of squares that is rounding, and it
    // and the criteria built on it are `NA` (open decision #375), each as a number that can
    // be asked for.
    assert!(
        outcome
            .output
            .stdout
            .starts_with("log_likelihood: NA\naic: NA\nbic: NA\nr_squared: 1\nadjusted: 1\n"),
        "{}",
        outcome.output.stdout
    );
    record.edge(
        script,
        "R-squared is 1 and the log-likelihood, AIC and BIC are NA, with a note that the fit is essentially perfect",
    );
    let asked = "let m = frame(y = [1, 2, 3, 4, 5], x = [2, 4, 6, 8, 10]).reg(y ~ x)\nprint(is_missing(m.fit_measures().aic))\nprint(is_missing(m.fit_measures().bic))\nprint(is_missing(m.fit_measures().log_likelihood))\nprint(m.summary(fit_measures: true))\n";
    let outcome = run(asked);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert!(
        outcome.output.stdout.starts_with("true\ntrue\ntrue\n"),
        "{}",
        outcome.output.stdout
    );
    assert!(
        outcome
            .output
            .stdout
            .contains("\nR² 1.000, adjusted R² 1.000\nlog-likelihood NA, AIC NA, BIC NA\n"),
        "{}",
        outcome.output.stdout
    );
    zeff_validation::check("summary of a result", "r/regression.json", "edge cases").edge(
        "frame(y = [1, 2, 3, 4, 5], x = [2, 4, 6, 8, 10]).reg(y ~ x).summary(fit_measures: true)",
        "the line of fit measures reads NA for the log-likelihood, AIC and BIC of a fit that is essentially perfect",
    );
    // The same line with one value moved is no perfect fit, and has all three.
    let script = "frame(y = [1, 2, 3, 4, 5.5], x = [2, 4, 6, 8, 10]).reg(y ~ x).fit_measures()";
    let outcome = run(&format!("{script}\n"));
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert!(
        !outcome.output.stdout.contains("NA") && !outcome.output.stderr.contains("perfect"),
        "{}{}",
        outcome.output.stdout,
        outcome.output.stderr
    );

    let script = "frame(x = [1, 2, 3, 5, 8]).t_test(x, mu: 2).fit_measures()";
    let outcome = run(&format!("{script}\n"));
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert_eq!(outcome.output.stdout, "NA\n");
    record.edge(script, "NA: a test's result has no measures of fit");
}

// ----- the survivors of the weekly mutation run (release 0.10.0, step 49a2) -----

/// Whether the squares of a fit's residuals are lost to the arithmetic (open decision #362):
/// their sum is below the smallest normal number while some residual is more than a part in
/// a thousand million of the largest outcome. `reg` and `ivreg` ask it of their fits; here
/// the rule is asked at its own limits.
#[test]
fn the_squares_of_residuals_vanish_below_the_smallest_normal_number() {
    use zeff_results::estimator::squares_vanish;
    let outcome = 1e-155_f64;
    let residuals = [3e-160, -1e-160, 0.0, -2e-160];
    // Lost: the sum of squares is nought, or a number below the smallest normal one.
    assert!(squares_vanish(&residuals, 0.0, outcome));
    assert!(squares_vanish(&residuals, 1.4e-319, outcome));
    // Kept: the smallest normal number is a sum the arithmetic holds.
    assert!(!squares_vanish(&residuals, f64::MIN_POSITIVE, outcome));
    assert!(!squares_vanish(&residuals, 1e-300, outcome));
    // An exact fit is no such case: residuals of nought, or of no more than the rounding of
    // the outcome, a part in a thousand million of it; one residual above that is enough.
    assert!(!squares_vanish(&[0.0, 0.0, 0.0], 0.0, outcome));
    let rounding = 1e-9 * outcome;
    assert!(!squares_vanish(&[rounding, -rounding, 0.0], 0.0, outcome));
    assert!(squares_vanish(
        &[rounding, -2.0 * rounding, 0.0],
        0.0,
        outcome
    ));
    // Residuals that are not numbers say nothing, and an outcome of noughts has no size to
    // measure a residual by.
    assert!(!squares_vanish(&[f64::NAN, f64::INFINITY], 0.0, outcome));
    assert!(!squares_vanish(&[0.0, 0.0], 0.0, 0.0));
}

/// The name of an interaction written bare reads as an option (release 0.11.0, step 39c,
/// found while writing the first example project): the refusal says how such a name is
/// given, it is the one thing said of the statement whatever stands around the call, and
/// the name as text gives the coefficient.
#[test]
fn an_interaction_named_bare_is_refused_once_and_told_how_it_is_given() {
    const M: &str = "let m = dataset(wages).add(ef = educ * female).reg(log(wage) ~ educ + female + educ:female)\n";
    let help = "a term with a colon in its name is given as text, `\"educ:female\"`. Usage: `fit.";
    for (method, around) in [
        ("coef", "m.coef(educ:female)"),
        // What stands around the call is told nothing: the minus sign was once told that a
        // Mapping cannot be negated, ahead of the refusal that is its cause.
        ("coef", "let v = -m.coef(educ:female)"),
        ("coef", "print(m.coef(educ:female) * 2 + 1)"),
        ("std_errors", "let s = 1 / m.std_errors(educ:female)"),
        ("p_values", "m.p_values(educ:female)"),
        ("ci", "m.ci(educ:female, level: 0.9)"),
    ] {
        let outcome = run(&format!("{M}{around}\n"));
        let stderr = &outcome.output.stderr;
        assert_eq!(outcome.exit_code, 1, "{around}\n{stderr}");
        assert_eq!(stderr.matches("error[").count(), 1, "{around}\n{stderr}");
        assert!(
            stderr.contains(&format!(
                "error[Z0404]: `{method}` has no argument called `educ`"
            )),
            "{around}\n{stderr}"
        );
        assert!(stderr.contains(help), "{around}\n{stderr}");
    }
    // As text, the name gives the coefficient, a number to compute with.
    let outcome = run(&format!(
        "{M}let v = -m.coef(\"educ:female\")\nprint(v == -m.coef()[\"educ:female\"])\n"
    ));
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert_eq!(outcome.output.stdout, "true\n");
    // A name near an option is still told the option, and another refused argument still
    // says nothing of what stands around it.
    let outcome = run(&format!("{M}let v = -m.coef(trem: educ)\n"));
    let stderr = &outcome.output.stderr;
    assert_eq!(stderr.matches("error[").count(), 1, "{stderr}");
    assert!(stderr.contains("did you mean `term:`?"), "{stderr}");
}
