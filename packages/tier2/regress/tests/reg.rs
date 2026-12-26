//! `reg` (Language Reference, sections 7.2 and 10.2; Engine and Project Specification, section
//! 13; release 0.4.0, steps 10, 11 and 14): against R's `lm`, `summary`, `confint` and `sandwich`
//! on the shipped `wages`, `wages_large`, Wooldridge's `wage1` and `wage2` and the edge-case
//! files (`tests/reference/r/regression.json`); the exact small cases of
//! `tests/reference/kernels.json`; the generating model of `wages` recovered; every edge-case
//! dataset of the handbook; the properties of scaling, row order, duplicates, leverage, clusters
//! and block size; and the summary with every note and error.

use proptest::prelude::*;
use serde_json::Value as Json;
use zeff_columns::{Column, Table};
use zeff_core::runtime::{Args, CallContext, Fail, Files, Randomness};
use zeff_core::value::{Fit, Frame, Value};
use zeff_data::csv::{CsvOptions, read_csv};
use zeff_diagnostics::{Diagnostic, Source, Sources, Span};
use zeff_regress::ols::Ols;
use zeff_results::design::Design;
use zeff_results::estimator::Estimator;
use zeff_testkit::{formula, root, run, run_with};

struct NoFiles;

impl Files for NoFiles {
    fn read(&self, _: &str, _: Span, _: &str) -> Result<Vec<u8>, Fail> {
        unreachable!("reg reads no file")
    }
}

/// The options of a fit besides its formula.
#[derive(Default, Clone)]
struct Options<'a> {
    se: Option<&'a str>,
    cluster: Option<&'a str>,
    weights: Option<&'a str>,
    weight_type: Option<&'a str>,
    level: Option<f64>,
}

/// `reg` through its body: the fit, with the messages, or the error rendered.
fn fit_of(table: &Table, text: &str, level: Option<f64>) -> Result<(Fit, Vec<String>), String> {
    fit_with(
        table,
        text,
        &Options {
            level,
            ..Options::default()
        },
    )
}

fn fit_with(
    table: &Table,
    text: &str,
    options: &Options<'_>,
) -> Result<(Fit, Vec<String>), String> {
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
    let result = zeff_regress::reg::reg(&mut ctx, args);
    let rendered: Vec<String> = messages.iter().map(|m| m.render(&sources)).collect();
    match result {
        Ok(Value::Fit(fit)) => Ok(((*fit).clone(), rendered)),
        Ok(other) => panic!("not a fit: {other:?}"),
        Err(e) => Err(e.render(&sources)),
    }
}

fn dataset(file: &str) -> Table {
    let path = root().join("tests/datasets").join(format!("{file}.csv"));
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

/// Wooldridge's textbook data, as `regression.R` writes it beside the references (question 2 of
/// the release): the same rows R fitted.
fn reference_data(file: &str) -> Table {
    let path = root()
        .join("tests/reference/data")
        .join(format!("{file}.csv"));
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    read_csv(&bytes, &CsvOptions::default())
        .unwrap_or_else(|e| panic!("{file}: {e:?}"))
        .table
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

fn close(a: f64, b: f64, relative: f64, absolute: f64) -> bool {
    (a - b).abs() <= relative * a.abs().max(b.abs()) + absolute
}

/// The main reference of `reg`: R's `lm`, `summary`, `confint` and `sandwich`.
const REFERENCE: &str = "r/regression.json";

/// Enters an edge case of `reg`, which the test has just asserted, in the validation record:
/// the input in a few words or the script itself, and what `reg` does with it.
fn edge(case: &str, outcome: &str) {
    zeff_validation::check("reg", REFERENCE, "edge cases").edge(case, outcome);
}

fn floats(values: &[f64]) -> Column {
    Column::floats(values.iter().map(|v| Some(*v))).0
}

fn table(columns: Vec<(&str, Column)>) -> Table {
    Table::new(
        columns
            .into_iter()
            .map(|(n, c)| (n.to_string(), c))
            .collect(),
    )
    .unwrap()
}

// ----- the reference: R's lm -----

#[test]
fn fits_agree_with_r() {
    let reference = json(REFERENCE);
    for (name, case) in reference["cases"].as_object().unwrap() {
        let data = case["data"].as_str().unwrap();
        let table = table_of(data);
        // Every comparison of the case is entered in the validation record, as evidence for
        // `reg` on the case's data; R² and its adjusted form for `r_squared` as well.
        let record = zeff_validation::check("reg", REFERENCE, data);
        let fit_measure = zeff_validation::check("r_squared", REFERENCE, data);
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
        let (fit, _) = fit_with(&table, text, &options).unwrap_or_else(|e| panic!("{name}: {e}"));
        let terms: Vec<String> = case["terms"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t.as_str().unwrap().to_string())
            .collect();
        let omitted: Vec<String> = case["omitted"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t.as_str().unwrap().to_string())
            .collect();
        // R orders terms by degree; Zeff keeps the order written, so the sets are compared and
        // the values matched by name.
        let sorted = |mut v: Vec<String>| {
            v.sort();
            v
        };
        record.same(
            &format!("{name}: the terms"),
            &sorted(fit.terms.clone()),
            &sorted(terms),
        );
        record.same(
            &format!("{name}: the omitted terms"),
            &sorted(fit.omitted.clone()),
            &sorted(omitted),
        );
        record.same(
            &format!("{name}: N"),
            &(fit.n as u64),
            &case["nobs"].as_u64().unwrap(),
        );
        record.same(
            &format!("{name}: df"),
            &(fit.df_residual as u64),
            &case["df_residual"].as_u64().unwrap(),
        );
        let columns = case["columns"].as_object().unwrap();
        for (i, term) in fit.terms.iter().enumerate() {
            let r = &columns[term];
            let check = |what: &str, zeff: f64, key: &str, relative: f64, absolute: f64| {
                record.close(
                    &format!("{name}: {what} of {term}"),
                    zeff,
                    number(&r[key]),
                    relative,
                    absolute,
                );
            };
            check("estimate", fit.estimates[i], "estimate", 1e-10, 1e-14);
            check("std.error", fit.std_errors[i], "std_error", 1e-10, 1e-14);
            check("t value", fit.statistics[i], "t_value", 1e-10, 1e-12);
            check("p value", fit.p_values[i], "p_value", 1e-8, 1e-14);
            check("ci lower", fit.intervals[i].0, "ci_lower", 1e-10, 1e-14);
            check("ci upper", fit.intervals[i].1, "ci_upper", 1e-10, 1e-14);
        }
        let measure = |what: &str, zeff: f64, key: &str| {
            record.close(
                &format!("{name}: {what}"),
                zeff,
                number(&case[key]),
                1e-10,
                1e-14,
            );
        };
        for (what, zeff, key) in [
            ("R²", fit.r_squared.unwrap(), "r_squared"),
            (
                "adjusted R²",
                fit.adjusted_r_squared.unwrap(),
                "adj_r_squared",
            ),
        ] {
            measure(what, zeff, key);
            fit_measure.close(
                &format!("{name}: {what}"),
                zeff,
                number(&case[key]),
                1e-10,
                1e-14,
            );
        }
        // Under analytic and sampling weights Zeff scales the weights to sum to the rows (Stata's
        // convention), so its residual variance is in the data's units where R's carries the
        // weights' scale; the estimates, errors and R² agree, the scale-bound measures do not.
        let scaled_weights = matches!(options.weight_type, Some("analytic") | Some("sampling"))
            && options.weights.is_some();
        if !scaled_weights {
            measure("sigma", fit.sigma, "sigma");
            measure(
                "residual sum of squares",
                fit.residual_sum_of_squares,
                "rss",
            );
            measure("log-likelihood", fit.log_likelihood, "log_likelihood");
        }
    }
}

/// The powers written out fit what R fits with `poly` (release 0.9.0, step 35; open decision
/// #196). The message for `poly(exper, 2)` in a formula says to write `exper + exper^2` and
/// that, in a model with an intercept, the fitted values are those of R's orthogonal `poly`:
/// so the measures of fit are R's, and so are the coefficients of the terms outside the
/// polynomial. R's figures are of `lm(log(wage) ~ educ + poly(exper, 2) + female)`.
#[test]
fn the_powers_written_out_fit_what_r_fits_with_poly() {
    let reference = json(REFERENCE);
    let r = &reference["poly"];
    assert!(r["r_formula"].as_str().unwrap().contains("poly(exper, 2)"));
    let data = r["data"].as_str().unwrap();
    let table = table_of(data);
    let (fit, _) = fit_with(&table, r["formula"].as_str().unwrap(), &Options::default()).unwrap();
    // Entered in the validation record as R's fit with `poly`, on the data of the case.
    let record = zeff_validation::check("reg", REFERENCE, data);
    record.same("R's poly: N", &(fit.n as u64), &r["nobs"].as_u64().unwrap());
    record.same(
        "R's poly: df",
        &(fit.df_residual as u64),
        &r["df_residual"].as_u64().unwrap(),
    );
    let same = |what: &str, zeff: f64, key: &str| {
        record.close(
            &format!("R's poly: {what}"),
            zeff,
            number(&r[key]),
            1e-10,
            1e-14,
        );
    };
    same("R²", fit.r_squared.unwrap(), "r_squared");
    zeff_validation::check("r_squared", REFERENCE, data).close(
        "R's poly: R²",
        fit.r_squared.unwrap(),
        number(&r["r_squared"]),
        1e-10,
        1e-14,
    );
    same("sigma", fit.sigma, "sigma");
    same(
        "residual sum of squares",
        fit.residual_sum_of_squares,
        "rss",
    );
    for term in ["educ", "female"] {
        let at = fit.terms.iter().position(|t| t == term).unwrap();
        same(term, fit.estimates[at], term);
    }
}

/// The generating model of the shipped `wages` (its generating script; the testing handbook,
/// section 1.2): the return to schooling of 0.074 inside the 95 per cent interval of the pooled
/// regression with errors clustered by worker, and the other coefficients inside their 99 per
/// cent intervals. The formula's base industry is Agriculture, 0.15 below the generator's base
/// Retail, so each industry effect is 0.15 above the script's figure.
#[test]
fn the_generating_model_of_wages_is_recovered() {
    let wages = table_of("wages");
    let text = "log(wage) ~ educ + exper + exper^2 + female + union + industry + year";
    let fit_at = |level: f64| {
        fit_with(
            &wages,
            text,
            &Options {
                cluster: Some("worker"),
                level: Some(level),
                ..Options::default()
            },
        )
        .unwrap()
        .0
    };
    let interval = |fit: &Fit, term: &str| -> (f64, f64) {
        let i = fit
            .terms
            .iter()
            .position(|t| t == term)
            .unwrap_or_else(|| panic!("no term `{term}`"));
        fit.intervals[i]
    };
    let fit = fit_at(0.95);
    let (lo, hi) = interval(&fit, "educ");
    assert!(
        lo <= 0.074 && 0.074 <= hi,
        "the return to schooling: 0.074 outside [{lo}, {hi}]"
    );
    assert_eq!(fit.n, 18_179);
    let wide = fit_at(0.99);
    for (term, truth) in [
        ("exper", 0.041),
        ("exper^2", -0.0007),
        ("female", -0.112),
        ("union", 0.08),
        ("year", 0.015),
    ] {
        let (lo, hi) = interval(&wide, term);
        assert!(
            lo <= truth && truth <= hi,
            "{term}: {truth} outside the 99 per cent interval [{lo}, {hi}]"
        );
    }
    // The eleven industry effects share the base industry's sampling error (Agriculture has 3
    // per cent of the workers), so they are judged together: the Wald statistic of the eleven
    // deviations under the clustered covariance against the 99 per cent point of χ² on eleven
    // degrees of freedom.
    let industries = [
        ("industry=Mining", 0.30),
        ("industry=Utilities", 0.27),
        ("industry=Construction", 0.20),
        ("industry=Manufacturing", 0.19),
        ("industry=Retail", 0.15),
        ("industry=Transport", 0.17),
        ("industry=Finance", 0.29),
        ("industry=Services", 0.12),
        ("industry=Education", 0.16),
        ("industry=Health", 0.21),
        ("industry=Public administration", 0.23),
    ];
    let statistic = wald(&fit, &industries);
    assert!(
        statistic < 24.725,
        "the industry effects: Wald statistic {statistic:.2} on 11 degrees of freedom"
    );
}

/// The Wald statistic (b − β)ᵀ V⁻¹ (b − β) of the named terms against their true values, with V
/// the fit's variance sub-matrix inverted by Gauss–Jordan elimination with partial pivoting.
fn wald(fit: &Fit, truths: &[(&str, f64)]) -> f64 {
    let k = fit.terms.len();
    let positions: Vec<usize> = truths
        .iter()
        .map(|(term, _)| fit.terms.iter().position(|t| t == term).unwrap())
        .collect();
    let m = positions.len();
    let deviations: Vec<f64> = positions
        .iter()
        .zip(truths)
        .map(|(&i, (_, truth))| fit.estimates[i] - truth)
        .collect();
    let mut a: Vec<Vec<f64>> = positions
        .iter()
        .map(|&i| positions.iter().map(|&j| fit.vcov[i * k + j]).collect())
        .collect();
    let mut inverse: Vec<Vec<f64>> = (0..m)
        .map(|i| (0..m).map(|j| f64::from(u8::from(i == j))).collect())
        .collect();
    for col in 0..m {
        let pivot = (col..m)
            .max_by(|&x, &y| a[x][col].abs().partial_cmp(&a[y][col].abs()).unwrap())
            .unwrap();
        a.swap(col, pivot);
        inverse.swap(col, pivot);
        let p = a[col][col];
        for j in 0..m {
            a[col][j] /= p;
            inverse[col][j] /= p;
        }
        for row in 0..m {
            if row != col {
                let f = a[row][col];
                for j in 0..m {
                    a[row][j] -= f * a[col][j];
                    inverse[row][j] -= f * inverse[col][j];
                }
            }
        }
    }
    let mut statistic = 0.0;
    for i in 0..m {
        for j in 0..m {
            statistic += deviations[i] * inverse[i][j] * deviations[j];
        }
    }
    statistic
}

/// The exact least-squares cases of `kernels.py`, each a small matrix with its rational
/// solution: fitted without an intercept on the matrix's own columns.
#[test]
fn the_exact_small_cases_fit_within_rounding() {
    let reference = json("kernels.json");
    for (name, case) in reference["least_squares"].as_object().unwrap() {
        let x: Vec<Vec<f64>> = case["x"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row.as_array().unwrap().iter().map(number).collect())
            .collect();
        let y: Vec<f64> = case["y"].as_array().unwrap().iter().map(number).collect();
        let rows = x.len();
        let cols = x[0].len();
        let mut columns: Vec<(String, Column)> = vec![("y".to_string(), floats(&y))];
        for c in 0..cols {
            let values: Vec<f64> = x.iter().map(|row| row[c]).collect();
            columns.push((format!("c{c}"), floats(&values)));
        }
        let t = Table::new(columns).unwrap();
        let text = format!(
            "y ~ {} - 1",
            (0..cols)
                .map(|c| format!("c{c}"))
                .collect::<Vec<_>>()
                .join(" + ")
        );
        let kept: Vec<usize> = case["kept"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap() as usize)
            .collect();
        let rank = case["rank"].as_u64().unwrap() as usize;
        // Each case is a set of data of its own in the validation record, under its name.
        let record = zeff_validation::check("reg", "kernels.json", name);
        match fit_of(&t, &text, None) {
            Ok((fit, _)) => {
                assert!(
                    rows > rank,
                    "{name}: a fit with no residual degrees of freedom"
                );
                let expected_terms: Vec<String> = kept.iter().map(|c| format!("c{c}")).collect();
                record.same("the kept columns", &fit.terms, &expected_terms);
                // A column left out has no coefficient (`null`).
                let coefficients: Vec<f64> = case["coefficients"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| if v.is_null() { f64::NAN } else { number(v) })
                    .collect();
                // A near-collinear design carries its condition number into the solution.
                let relative = (1e-13 * fit.condition_number).max(1e-12);
                for (i, &c) in kept.iter().enumerate() {
                    record.close(
                        &format!("coefficient of c{c}"),
                        fit.estimates[i],
                        coefficients[c],
                        relative,
                        1e-13,
                    );
                }
                let rss = number(&case["residual_sum_of_squares"]);
                record.close(
                    "residual sum of squares",
                    fit.residual_sum_of_squares,
                    rss,
                    1e-10,
                    1e-12,
                );
                let leverage: Vec<f64> = case["leverage"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(number)
                    .collect();
                for (i, (z, r)) in fit.leverage.iter().zip(&leverage).enumerate() {
                    record.close(&format!("leverage of row {i}"), *z, *r, 1e-10, 1e-12);
                }
            }
            Err(e) => {
                assert!(rows <= rank, "{name}: refused, {e}");
                assert!(e.contains("Z0802"), "{name}: {e}");
                record.on("edge cases").edge(
                    &format!("{name}: {rows} rows and {rank} independent columns"),
                    "refused, Z0802",
                );
            }
        }
    }
}

// ----- the summary, the edge cases and every message -----

fn printed(script: &str) -> String {
    let outcome = run(script);
    format!(
        "{}--- messages ---\n{}[exit {}]\n",
        outcome.output.stdout, outcome.output.stderr, outcome.exit_code
    )
}

#[test]
fn the_summary_and_the_edge_cases() {
    let scripts = [
        "let m = dataset(wages).reg(log(wage) ~ educ + exper + exper^2 + female)\nm\ntype_of(m)\nm.is(Result)\nm.is(RegFit)\n[m]\n",
        "dataset(wages).reg(log(wage) ~ category(industry, contrast: sum) + educ, level: 0.9)\n",
        "dataset(wages).reg(wage ~ educ + exper - 1)\n",
        "let w = import(\"data/wages_large.csv\")\nw.reg(wage ~ educ + hours + (educ * 2))\n",
        "dataset(wages).add(one = 1).reg(wage ~ educ + one)\n",
        "dataset(wages).reg(wage ~ educ + exper + educ)\n",
        "dataset(wages).head(3).reg(wage ~ educ + exper + female)\n",
        "dataset(wages).head(1).reg(wage ~ educ)\n",
        "dataset(wages).add(c = 5).reg(c ~ educ)\n",
        "dataset(wages).where(wage > 1e9).reg(wage ~ educ)\n",
        "let w = import(\"data/wages_large.csv\")\nw.where(is_missing(hours)).reg(wage ~ hours)\n",
        "dataset(wages).reg(log(wage) ~ exper + exper^2 + exper^3 + exper^4 + exper^5)\n",
        "dataset(wages).reg(wage ~ educ, level: 1.5)\n",
        "dataset(wages).reg(wage ~ educ, se: robust)\n",
        "dataset(wages).reg(wage ~ region)\n",
        "let w = import(\"data/wages_large.csv\")\nw.reg(wage ~ region)\n",
        "dataset(wages).reg(industry ~ educ)\n",
        "let f = log(wage) ~ educ\ndataset(wages).reg(f + female - 1)\n",
        "let w = dataset(wages)\nw.reg(log(wage) ~ educ + exper + female, se: robust)\nw.reg(log(wage) ~ educ + exper + female, se: hc2)\nw.reg(log(wage) ~ educ + exper + female, se: hc3)\n",
        "dataset(wages).reg(log(wage) ~ educ + exper + female, cluster: worker)\n",
        "dataset(wages).reg(log(wage) ~ educ + exper + female, cluster: industry)\n",
        "dataset(wages).reg(log(wage) ~ educ + female, weights: hours)\n",
        "dataset(wages).reg(log(wage) ~ educ + female, weights: hours, weight_type: analytic)\n",
        "dataset(wages).reg(log(wage) ~ educ + female, weights: exper, weight_type: frequency)\n",
        "dataset(wages).reg(log(wage) ~ educ + female, weights: hours, se: classical)\n",
        "dataset(wages).reg(log(wage) ~ educ + female, cluster: worker, se: hc2)\n",
        "dataset(wages).reg(log(wage) ~ educ + female, se: bootstrap)\n",
        "dataset(wages).head(40).reg(log(wage) ~ educ + female, cluster: worker)\n",
        "dataset(wages).add(one = 1).reg(log(wage) ~ educ, cluster: one)\n",
        "dataset(wages).add(w = wage - 10).reg(log(wage) ~ educ, weights: w)\n",
        "dataset(wages).add(w = hours / 7).reg(log(wage) ~ educ, weights: w, weight_type: frequency)\n",
        "dataset(wages).add(w = to(worker == 1, Int) * 1e6 + 1).reg(log(wage) ~ educ, weights: w)\n",
        "dataset(wages).reg(log(wage) ~ educ, weights: industry)\n",
        "dataset(wages).reg(log(wage) ~ educ, weights: nope)\n",
        "dataset(wages).reg(log(wage) ~ educ, cluster: nope)\n",
        "let w = dataset(wages).head(30).add(y = wage + to(worker == 1, Int) * 500)\nw.reg(y ~ educ)\n",
        // Near-singular without any column being dropped: `y` is `a` plus a little of `u`, and `z`
        // is `u` plus a little of `v`, so a large combination of the three is almost zero while each
        // column keeps a tenth of a thousandth of its norm after the ones before it.
        "let d = frame(a = [1.1, -0.7, 2.3, 0.4, -1.9, 0.8, 1.5, -2.2, 0.3, 1.7, -0.5, 2.9], u = [0.3, 1.4, -0.8, 2.1, 0.6, -1.3, 0.9, 0.2, -1.7, 1.1, 2.4, -0.4], v = [-1.2, 0.5, 0.7, -0.3, 1.8, 0.1, -0.9, 1.3, 0.6, -2.1, 0.8, 1.0], w = [2.0, 1.0, 3.0, 0.5, 1.5, 2.5, 3.5, 0.0, 1.2, 2.2, 0.7, 1.9])\nlet e = d.add(y = a + 1e-5 * u, z = u + 1e-5 * v)\ne.reg(w ~ a + y + z)\n",
        // Every edge-case dataset of the handbook (step 14): all NA, no rows, one row, Bool
        // variables, Unicode labels, awkward names, no variation, levels holding symbols, the
        // magnitudes file with its subnormal column, a level with no observations, a calendar
        // year under clustered errors, and an exact fit.
        "import(\"data/all_na.csv\", types: {x: Float, y: Float}).reg(y ~ x)\n",
        "import(\"data/empty.csv\", types: {x: Float, y: Float}).reg(y ~ x)\n",
        "import(\"data/one_row.csv\").reg(y ~ x)\n",
        "let b = import(\"data/bools.csv\")\nb.reg(with_na ~ treated)\nb.reg(treated ~ mixed_case)\n",
        "import(\"data/unicode_labels.csv\").reg(n ~ to(city == \"東京\", Int))\n",
        "let a = import(\"data/awkward_names.csv\")\na.reg(`Gross Sales (total)` ~ `日本語`)\na.reg(Wage ~ `x y`)\n",
        "let z = import(\"data/zero_variance.csv\")\nz.reg(constant ~ big_constant)\nz.reg(constant_with_na ~ constant)\n",
        "import(\"data/level_symbols.csv\").reg(y ~ category(grp))\n",
        "import(\"data/magnitudes.csv\").reg(offset ~ wide + tiny)\n",
        "dataset(wages).where(industry != \"Mining\").reg(log(wage) ~ educ + industry)\n",
        "dataset(wages).reg(log(wage) ~ educ + industry + year, cluster: worker)\n",
        "dataset(wages).add(y2 = 3 * educ + 1).reg(y2 ~ educ)\n",
        "dataset(wages).add(zero = 0).reg(wage ~ educ + zero)\n",
    ];
    let mut all = String::new();
    for script in scripts {
        all.push_str(&format!("> {script}{}\n", printed(script)));
    }
    insta::assert_snapshot!("summary_and_edge_cases", all);
}

// ----- properties -----

fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

/// A small frame of an outcome and two regressors from random values, with enough rows.
fn frame_of(values: &[(f64, f64, f64)]) -> Table {
    table(vec![
        ("y", floats(&values.iter().map(|v| v.0).collect::<Vec<_>>())),
        ("a", floats(&values.iter().map(|v| v.1).collect::<Vec<_>>())),
        ("b", floats(&values.iter().map(|v| v.2).collect::<Vec<_>>())),
    ])
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(25)))]

    /// Doubling the outcome doubles every estimate to the bit, and scaling it by three scales
    /// them within rounding; the t statistics do not move.
    #[test]
    fn scaling_the_outcome_scales_the_coefficients(values in prop::collection::vec((-5.0f64..5.0, -3.0f64..3.0, -3.0f64..3.0), 6..40)) {
        let t = frame_of(&values);
        let (base, _) = fit_of(&t, "y ~ a + b", None).unwrap();
        let (doubled, _) = fit_of(&t, "(y * 2) ~ a + b", None).unwrap();
        for (b, d) in base.estimates.iter().zip(&doubled.estimates) {
            prop_assert_eq!((b * 2.0).to_bits(), d.to_bits());
        }
        let (tripled, _) = fit_of(&t, "(y * 3) ~ a + b", None).unwrap();
        for ((b, d), (tb, td)) in base.estimates.iter().zip(&tripled.estimates).zip(base.statistics.iter().zip(&tripled.statistics)) {
            prop_assert!(close(b * 3.0, *d, 1e-12, 1e-14));
            prop_assert!(close(*tb, *td, 1e-10, 1e-12));
        }
    }

    /// Rescaling a regressor by a million changes no t statistic, p-value or R².
    #[test]
    fn rescaling_a_regressor_changes_no_t_statistic(values in prop::collection::vec((-5.0f64..5.0, -3.0f64..3.0, -3.0f64..3.0), 6..40)) {
        let t = frame_of(&values);
        let (base, _) = fit_of(&t, "y ~ a + b", None).unwrap();
        let (scaled, _) = fit_of(&t, "y ~ (a * 1e6) + b", None).unwrap();
        for (b, s) in base.statistics.iter().zip(&scaled.statistics) {
            prop_assert!(close(*b, *s, 1e-10, 1e-12), "{} against {}", b, s);
        }
        for (b, s) in base.p_values.iter().zip(&scaled.p_values) {
            prop_assert!(close(*b, *s, 1e-8, 1e-14));
        }
        prop_assert!(close(base.r_squared.unwrap(), scaled.r_squared.unwrap(), 1e-10, 1e-14));
        prop_assert!(close(base.estimates[1] / 1e6, scaled.estimates[1], 1e-10, 1e-20));
    }

    /// Powers of two on the outcome and on each regressor move no t statistic under any kind
    /// of standard error, wherever the standard errors have squares a number holds and the
    /// scores keep their digits (release 0.11.0, step 52a; open decision #362). The sandwich
    /// is formed in scaled units: the squares of scores near 1e-140 were lost before, and
    /// those of scores near 1e140 infinite.
    #[test]
    fn powers_of_two_on_the_variables_move_no_t_statistic_under_any_standard_errors(
        values in prop::collection::vec((-5.0f64..5.0, -3.0f64..3.0, -3.0f64..3.0), 12..40),
        together in any::<bool>(),
        shift in -345i32..345,
        apart in (-100i32..100, -100i32..100, -100i32..100),
        kind in 0usize..5,
    ) {
        // The three variables moved together to either end of the scale and a little apart,
        // or each on its own and far apart. Either way a standard error, which is as the
        // outcome over its regressor, has a square that is a number, and a score, which is as
        // the regressor times the outcome, keeps its digits (it is above 2^-966).
        let (py, pa, pb) = if together {
            (shift + apart.0, shift + apart.1, shift + apart.2)
        } else {
            (2 * apart.0, 2 * apart.1 + shift / 23, 2 * apart.2 - shift / 23)
        };
        prop_assert!((py - pa).abs() < 440 && (py - pb).abs() < 440);
        prop_assert!(py + pa > -900 && py + pb > -900);
        let two = |p: i32| f64::from_bits(((1023 + p) as u64) << 52);
        let framed = |py: i32, pa: i32, pb: i32| {
            table(vec![
                ("y", floats(&values.iter().map(|v| v.0 * two(py)).collect::<Vec<_>>())),
                ("a", floats(&values.iter().map(|v| v.1 * two(pa)).collect::<Vec<_>>())),
                ("b", floats(&values.iter().map(|v| v.2 * two(pb)).collect::<Vec<_>>())),
                ("g", floats(&(0..values.len()).map(|i| (i % 5) as f64).collect::<Vec<_>>())),
            ])
        };
        let options = [
            Options::default(),
            Options { se: Some("robust"), ..Options::default() },
            Options { se: Some("hc2"), ..Options::default() },
            Options { se: Some("hc3"), ..Options::default() },
            Options { cluster: Some("g"), ..Options::default() },
        ];
        let base = fit_with(&framed(0, 0, 0), "y ~ a + b", &options[kind]);
        let far = fit_with(&framed(py, pa, pb), "y ~ a + b", &options[kind]);
        match (base, far) {
            (Ok((base, _)), Ok((far, _))) => {
                for (b, s) in base.statistics.iter().zip(&far.statistics) {
                    prop_assert!(close(*b, *s, 1e-9, 1e-9), "{} against {}", b, s);
                }
                for ((b, s), by) in base.std_errors.iter().zip(&far.std_errors).zip([py, py - pa, py - pb]) {
                    prop_assert!(close(*b * two(by), *s, 1e-9, 0.0), "{} against {}", b * two(by), s);
                }
            }
            // A fit refused as it stands, for a leverage of one, is refused at any size.
            (Err(_), Err(_)) => {}
            (base, far) => prop_assert!(false, "{:?} against {:?}", base.map(|_| ()), far.map(|_| ())),
        }
    }

    /// Reordering the rows changes no printed value.
    #[test]
    fn reordering_rows_changes_no_printed_value(values in prop::collection::vec((-5.0f64..5.0, -3.0f64..3.0, -3.0f64..3.0), 6..40), seed in any::<u64>()) {
        let t = frame_of(&values);
        let n = values.len();
        let mut order: Vec<usize> = (0..n).collect();
        let mut state = seed | 1;
        for i in (1..n).rev() {
            state ^= state << 13; state ^= state >> 7; state ^= state << 17;
            let j = (state % (i as u64 + 1)) as usize;
            order.swap(i, j);
        }
        let permuted = t.take_rows(&order);
        let (a, _) = fit_of(&t, "y ~ a + b", None).unwrap();
        let (b, _) = fit_of(&permuted, "y ~ a + b", None).unwrap();
        prop_assert_eq!(zeff_core::display::show(&Value::Fit(std::rc::Rc::new(a))), zeff_core::display::show(&Value::Fit(std::rc::Rc::new(b))));
    }

    /// A duplicate regressor is dropped with a note, whatever the data.
    #[test]
    fn a_duplicate_regressor_is_dropped_with_a_note(values in prop::collection::vec((-5.0f64..5.0, -3.0f64..3.0, -3.0f64..3.0), 6..30)) {
        let t = frame_of(&values);
        let (fit, messages) = fit_of(&t, "y ~ a + b + (a * 2)", None).unwrap();
        prop_assert_eq!(&fit.omitted, &["(a * 2)".to_string()]);
        prop_assert_eq!(&fit.terms, &["(intercept)", "a", "b"]);
        prop_assert!(messages.iter().any(|m| m.contains("`(a * 2)` is collinear with the columns before it and was dropped")), "{:?}", messages);
    }

    /// Rows of zeros in a model without an intercept have no leverage and zero scores, so they
    /// add nothing to the HC2 and HC3 sandwiches: their standard errors are the same with and
    /// without those rows, while HC1's change by its finite-sample factor N / (N − k) alone.
    /// (The earlier form of this property, that the three kinds stay within a factor of two of
    /// one another, is false for a row of high leverage, and a random draw found one.)
    #[test]
    fn rows_of_zeros_add_nothing_to_hc2_and_hc3(values in prop::collection::vec((-5.0f64..5.0, -3.0f64..3.0, -3.0f64..3.0), 6..30)) {
        let plain = frame_of(&values);
        let mut rows: Vec<(f64, f64, f64)> = values.clone();
        rows.push((0.0, 0.0, 0.0));
        rows.push((0.0, 0.0, 0.0));
        let with_zeros = frame_of(&rows);
        let fit = |t: &Table, se: &str| {
            fit_with(t, "y ~ a + b - 1", &Options { se: Some(se), ..Options::default() }).unwrap().0
        };
        for se in ["hc2", "hc3"] {
            let (a, b) = (fit(&plain, se), fit(&with_zeros, se));
            for (x, y) in a.std_errors.iter().zip(&b.std_errors) {
                prop_assert!(close(*x, *y, 1e-12, 1e-15), "{se}: {} against {}", x, y);
            }
            prop_assert_eq!(b.n, values.len() + 2);
        }
        let (a, b) = (fit(&plain, "robust"), fit(&with_zeros, "robust"));
        let (n, k) = (values.len() as f64, 2.0);
        let factor = ((n + 2.0) / (n + 2.0 - k) * (n - k) / n).sqrt();
        for (x, y) in a.std_errors.iter().zip(&b.std_errors) {
            prop_assert!(close(x * factor, *y, 1e-12, 1e-15), "robust: {} against {}", x * factor, y);
        }
    }

    /// Clustering with every row its own cluster is HC1: the adjustments G/(G − 1) · (N − 1)/(N − k)
    /// and N/(N − k) agree when G is N.
    #[test]
    fn every_row_its_own_cluster_is_hc1(values in prop::collection::vec((-5.0f64..5.0, -3.0f64..3.0, -3.0f64..3.0), 6..40)) {
        let mut t = frame_of(&values);
        let ids: Vec<f64> = (0..values.len()).map(|i| i as f64).collect();
        t = t.with_column("id", floats(&ids)).unwrap();
        let (robust, _) = fit_with(&t, "y ~ a + b", &Options { se: Some("robust"), ..Options::default() }).unwrap();
        let (clustered, messages) = fit_with(&t, "y ~ a + b", &Options { cluster: Some("id"), ..Options::default() }).unwrap();
        for (a, b) in robust.std_errors.iter().zip(&clustered.std_errors) {
            prop_assert!(close(*a, *b, 1e-12, 1e-15), "{} against {}", a, b);
        }
        prop_assert!(messages.iter().any(|m| m.contains("hold one observation")));
        prop_assert_eq!(clustered.df_residual, values.len() - 1);
    }

    /// The reused design gives the same bits as a fresh one: the same frame value fitted twice
    /// with different standard errors, against a copy of the frame fitted anew.
    #[test]
    fn a_reused_design_gives_the_same_bits(values in prop::collection::vec((-5.0f64..5.0, -3.0f64..3.0, -3.0f64..3.0), 6..40)) {
        let t = frame_of(&values);
        let frame = Frame::new(t.clone());
        let fresh = Frame::new(t.clone());
        let fit = |frame: &Frame, se: &str| {
            let f = formula("y ~ a + b");
            let mut output = String::new();
            let mut messages: Vec<Diagnostic> = Vec::new();
            let mut random = Randomness::default();
            let mut ctx = CallContext {
                files: &NoFiles, script: "t.zeff", text: "", columns_used: Vec::new(), frame: None, group_rows: None,
                callee_span: Span::new(0, 1), arg_spans: Vec::new(), rest_spans: Vec::new(), definition_spans: Vec::new(),
                output: &mut output, messages: &mut messages, random: &mut random, statement: 1,
                width: zeff_core::display::PAGE_WIDTH,
                shown: None,
                own_help: None,
            };
            let args = Args {
                values: vec![Some(Value::Frame(frame.clone())), Some(Value::Formula(f)), Some(Value::Word(se.to_string())), None, None, None, None],
                rest: Vec::new(),
                definitions: Vec::new(),
            };
            match zeff_regress::reg::reg(&mut ctx, args) {
                Ok(Value::Fit(fit)) => (*fit).clone(),
                other => panic!("{other:?}"),
            }
        };
        let first = fit(&frame, "classical");
        let second = fit(&frame, "robust");
        let anew = fit(&fresh, "robust");
        for ((a, b), c) in first.estimates.iter().zip(&second.estimates).zip(&anew.estimates) {
            prop_assert_eq!(a.to_bits(), b.to_bits());
            prop_assert_eq!(b.to_bits(), c.to_bits());
        }
        for (b, c) in second.std_errors.iter().zip(&anew.std_errors) {
            prop_assert_eq!(b.to_bits(), c.to_bits());
        }
        for (b, c) in second.residuals.iter().zip(&anew.residuals) {
            prop_assert_eq!(b.to_bits(), c.to_bits());
        }
    }

    /// The design in blocks of any size gives the same bits.
    #[test]
    fn any_block_size_gives_the_same_bits(values in prop::collection::vec((-5.0f64..5.0, -3.0f64..3.0, -3.0f64..3.0), 6..60), block_rows in 1usize..20) {
        let t = frame_of(&values);
        let f = formula("y ~ a + b");
        let frame = Frame::new(t);
        let mut fits = Vec::new();
        for rows in [block_rows, 65_536] {
            let mut output = String::new();
            let mut messages: Vec<Diagnostic> = Vec::new();
            let mut random = Randomness::default();
            let mut ctx = CallContext {
                files: &NoFiles, script: "t.zeff", text: "", columns_used: Vec::new(), frame: None, group_rows: None,
                callee_span: Span::new(0, 1), arg_spans: Vec::new(), rest_spans: Vec::new(), definition_spans: Vec::new(),
                output: &mut output, messages: &mut messages, random: &mut random, statement: 1,
                width: zeff_core::display::PAGE_WIDTH,
                shown: None,
                own_help: None,
            };
            let design = Design::build(&mut ctx, &frame, &f, &[]).unwrap().with_block_rows(rows);
            fits.push(Ols.fit(&mut ctx, &design).unwrap());
        }
        for (a, b) in fits[0].estimates.iter().zip(&fits[1].estimates) {
            prop_assert_eq!(a.to_bits(), b.to_bits());
        }
        for (a, b) in fits[0].residuals.iter().zip(&fits[1].residuals) {
            prop_assert_eq!(a.to_bits(), b.to_bits());
        }
        prop_assert_eq!(fits[0].residual_sum_of_squares.to_bits(), fits[1].residual_sum_of_squares.to_bits());
    }
}

/// An outcome far below the scale of one (a finding of the formula fuzz target): the sums of
/// squares of the residuals and of the outcome underflow to zero, and the self-check must not
/// take the vanished norms for a failure of orthogonality. Until release 0.10.0 the fit was
/// then given, its slope right and every standard error 0, every t infinite; from step 48a
/// (open decision #362) it is refused, Z0803, since its residuals cannot be squared. An exact
/// fit of such an outcome, whose residuals are nought, still stands, and a constant regressor
/// of that size is dropped with a note rather than an internal error.
#[test]
fn a_tiny_outcome_passes_the_self_check() {
    let table = Table::new(vec![
        (
            "y".to_string(),
            Column::floats([Some(1e-300), Some(2e-300), Some(3e-300)]).0,
        ),
        (
            "a".to_string(),
            Column::floats([Some(1.0), Some(2.0), Some(4.0)]).0,
        ),
    ])
    .unwrap();
    let refused = fit_of(&table, "y ~ a", None).unwrap_err();
    assert!(
        refused.contains("error[Z0803]: `y` has values too small to compute with (its residuals, below 1e-154 in size, cannot be squared)"),
        "{refused}"
    );
    assert!(!refused.contains("Z9001"), "{refused}");
    edge(
        "an outcome of 1e-300 in size, whose residuals are not nought and cannot be squared",
        "refused, Z0803: the outcome is to be multiplied by a power of ten first (to release 0.9.0 it was fitted with standard errors of 0)",
    );
    // The same outcome in a unit that can be squared: the slope is 9/14 of that unit.
    let unit = Table::new(vec![
        (
            "y".to_string(),
            Column::floats([Some(1.0), Some(2.0), Some(3.0)]).0,
        ),
        (
            "a".to_string(),
            Column::floats([Some(1.0), Some(2.0), Some(4.0)]).0,
        ),
    ])
    .unwrap();
    let (fit, _) = fit_of(&unit, "y ~ a", None).unwrap();
    let i = fit.terms.iter().position(|t| t == "a").unwrap();
    assert!(
        (fit.estimates[i] - 9.0 / 14.0).abs() <= 1e-12,
        "{:?}",
        fit.estimates
    );
    // An exact fit of an outcome of that size, whose residuals are nought, still stands:
    // `an_estimate_of_exactly_the_smallest_normal_number_is_accepted`, below, is one.
    let constant = Table::new(vec![
        (
            "y".to_string(),
            Column::floats([Some(1e-300), Some(1e-300)]).0,
        ),
        (
            "a".to_string(),
            Column::floats([Some(1e-300), Some(1e-300)]).0,
        ),
    ])
    .unwrap();
    let (fit, messages) = fit_of(&constant, "y ~ a", None).unwrap();
    assert_eq!(fit.omitted, vec!["a".to_string()]);
    assert!(
        messages
            .iter()
            .any(|m| m.contains("too small to be scaled")),
        "{messages:?}"
    );
    edge(
        "a constant regressor of 1e-300 in size",
        "the term is dropped with a note: too small to be scaled",
    );
}

/// Values beyond the size whose square can be represented (a finding of the formula fuzz
/// target): an outcome above 1e150 is refused with Z0803 before anything is squared, and a
/// regressor of that size is dropped with a note, as one below 1e-150 is.
#[test]
fn values_too_large_to_square() {
    let huge_outcome: &[u8] = b"y,a\n0.5,1\n1e300,2\n-1,4\n2,3\n";
    let huge_regressor: &[u8] = b"y,a,b\n0.5,1e300,1\n3,2,2\n-1,4,4\n2,3,5\n";
    // Factors that are finite but whose product overflows (the fuzz target's case).
    let overflowing_product: &[u8] =
        b"y,a,b\n3.25,1e300,1\n1,3.25,-1e300\n1e-300,-1e300,-1e300\n2,1,2\n";
    let mut all = String::new();
    for (file, script) in [
        (
            huge_outcome,
            "let d = import(\"data/huge.csv\")\nd.reg(y ~ a)\n",
        ),
        (
            huge_regressor,
            "let d = import(\"data/huge.csv\")\nd.reg(y ~ a + b)\n",
        ),
        (
            huge_outcome,
            "let d = import(\"data/huge.csv\")\nd.reg(y ~ a, se: robust)\n",
        ),
        (
            overflowing_product,
            "let d = import(\"data/huge.csv\")\nd.reg(y ~ a * b, se: robust)\n",
        ),
    ] {
        let outcome = run_with(&[("data/huge.csv", file)], script);
        all.push_str(&format!(
            "> {script}{}--- messages ---\n{}[exit {}]\n\n",
            outcome.output.stdout, outcome.output.stderr, outcome.exit_code
        ));
    }
    insta::assert_snapshot!("magnitudes", all);
}

/// An observation alone in a cell of the design (a finding of the formula fuzz target): its
/// leverage is one, so HC2 and HC3, which divide by one minus the leverage, are refused with
/// Z0802, while HC1 and classical errors fit.
#[test]
fn an_observation_with_leverage_one_refuses_hc2_and_hc3() {
    let file: &[u8] = b"y,a,d\n1e8,-1,0\n-2,1e8,1\n1e8,1e8,1\n3,2,1\n";
    let mut all = String::new();
    for se in ["hc2", "hc3", "robust", "classical"] {
        let script =
            format!("let d = import(\"data/one.csv\")\nd.reg(y ~ category(d) - 1, se: {se})\n");
        let outcome = run_with(&[("data/one.csv", file)], &script);
        all.push_str(&format!(
            "> {script}{}--- messages ---\n{}[exit {}]\n\n",
            outcome.output.stdout, outcome.output.stderr, outcome.exit_code
        ));
    }
    insta::assert_snapshot!("leverage_one", all);
}

/// Two observations each alone in a cell: the refusal counts them (release 0.8.0, step 24a2;
/// the coverage report showed that only one such row had ever been met).
#[test]
fn two_observations_with_leverage_one_are_counted() {
    for se in ["hc2", "hc3"] {
        let outcome = run(&format!(
            "let d = frame(y = [1.0, 2.0, 3.5, 2.5, 4.0, 3.0], g = [\"a\", \"b\", \"c\", \"c\", \"c\", \"c\"])\nd.reg(y ~ category(g), se: {se})\n"
        ));
        assert_eq!(outcome.exit_code, 1);
        assert!(
            outcome.output.stderr.contains(&format!(
                "error[Z0802]: `se: {se}` needs every observation's leverage below one, but 2 rows have leverage one"
            )),
            "{}",
            outcome.output.stderr
        );
        edge(
            &format!(
                "se: {se}, with two observations each alone in a level of a category (leverage one)"
            ),
            &format!(
                "refused, Z0802: `se: {se}` needs every observation's leverage below one, but 2 rows have leverage one"
            ),
        );
    }
}

/// A robust variance whose meat has rank one (a finding of the formula fuzz target): two rows
/// share the one design pattern with a nonzero residual and the third fits itself exactly, so
/// one variance and its covariances are exact zeros that rounding leaves as residue; the
/// symmetry check must lend them the matrix's scale rather than call them a fault.
#[test]
fn a_rank_one_meat_passes_the_symmetry_check() {
    let file: &[u8] = b"y,c,d\n-81,x,1\n3.25,x,1\n3.25,x,0\n";
    let script = "let d = import(\"data/rank.csv\")\nd.reg(y ~ d:category(c), se: robust)\n";
    let outcome = run_with(&[("data/rank.csv", file)], script);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert!(
        outcome
            .output
            .stdout
            .contains("standard errors: robust (HC1)")
    );
    edge(
        "se: robust, on three rows of which two share the one design pattern with a residual and the third is fitted exactly",
        "fitted, with robust (HC1) errors: the exact noughts of the variance are not taken for a fault",
    );
}

/// A perfect fit under sampling weights (a finding of the formula fuzz target): two identical
/// rows and a third, so every residual is rounding residue, and the sandwich is nothing but
/// cancellation; the symmetry check must bound its rounding by the sizes of the terms, not by
/// the vanishing result.
#[test]
fn a_perfect_fit_with_sampling_weights_passes_the_symmetry_check() {
    let file: &[u8] = b"y,a\n2,1e8\n125,125\n125,125\n";
    let script = "let d = import(\"data/perfect.csv\")\nd.reg(y ~ a, weights: a)\n";
    let outcome = run_with(&[("data/perfect.csv", file)], script);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert!(
        outcome
            .output
            .stdout
            .contains("standard errors: robust (HC1)"),
        "{}",
        outcome.output.stdout
    );
    edge(
        "a perfect fit under sampling weights (two identical rows and a third)",
        "fitted, with robust (HC1) errors",
    );
}

/// Sampling weights of any size (a finding of the formula fuzz target): a weight of 1e300 beside
/// ordinary ones is scaled with the others to average one, so the weighted design stays inside
/// the range the arithmetic can square; the regressor of that size is dropped with its note, and
/// the fit prints.
#[test]
fn sampling_weights_of_any_size_are_scaled_before_use() {
    let file: &[u8] = b"y,a\n0.5,1e200\n1,3e200\n1e-300,1e299\n2,4e200\n";
    let script = "let d = import(\"data/w.csv\")\nd.reg(y ~ (a * 2), weights: a)\n";
    let outcome = run_with(&[("data/w.csv", file)], script);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert!(
        outcome.output.stderr.contains("too large to be scaled"),
        "{}",
        outcome.output.stderr
    );
    edge(
        "sampling weights up to 1e300 in size, on a regressor of that size",
        "fitted: the weights are scaled to average one and the regressor is dropped with a note, too large to be scaled",
    );
    // Weights more than 1e150 apart are refused: a row with such a weight is a share of nothing.
    let apart: &[u8] = b"y,a\n0.5,1e8\n1,3.25\n1e-300,1e300\n2,4\n";
    let refused = run_with(&[("data/w.csv", apart)], script);
    assert_eq!(refused.exit_code, 1);
    assert!(
        refused
            .output
            .stderr
            .contains("error[Z0224]: `a` holds weights too far apart"),
        "{}",
        refused.output.stderr
    );
    edge(
        "sampling weights more than 1e150 apart",
        "refused, Z0224: the variable holds weights too far apart",
    );
    // The scale of sampling weights changes nothing: the same fit under the weights times a
    // thousand prints the same table.
    let scaled: &[u8] = b"y,w\n0.5,2000\n1,3250\n2,4000\n3,1000\n";
    let plain: &[u8] = b"y,w\n0.5,2\n1,3.25\n2,4\n3,1\n";
    let fit = |file: &[u8]| {
        run_with(
            &[("data/w.csv", file)],
            "let d = import(\"data/w.csv\")\nd.add(x = [1, 2, 3, 5]).reg(y ~ x, weights: w)\n",
        )
        .output
        .stdout
    };
    assert_eq!(fit(scaled), fit(plain));
}

/// Frequency weights of any size (a finding of the formula fuzz target): frequency weights are
/// counts and are not rescaled, so the weighted outcome and design are the plain ones times the
/// square root of the weight; the self-check on the residuals must measure the outcome at that
/// scale, or weights near 1e15 and more fail it falsely. The estimates under equal frequency
/// weights are those of the unweighted fit. A total of frequency weights beyond 2^53, the
/// largest count the arithmetic holds exactly, is refused rather than printed saturated.
#[test]
fn frequency_weights_of_any_size_fit_or_are_refused() {
    let fuzzed: &[u8] = b"y,a,b,c,d\n1e-300,1e300,1e300,,0\n1e-300,1e-300,1e300,,0\n";
    let script =
        "let f = import(\"data/f.csv\")\nf.reg(y ~ a, weights: b, weight_type: frequency)\n";
    let outcome = run_with(&[("data/f.csv", fuzzed)], script);
    assert!(
        !outcome.output.stderr.contains("Z9001"),
        "{}",
        outcome.output.stderr
    );
    assert!(
        outcome
            .output
            .stderr
            .contains("error[Z0224]: `b` holds frequency weights that sum to 2e+300, more observations than can be counted exactly"),
        "{}",
        outcome.output.stderr
    );
    edge(
        "frequency weights of 1e300",
        "refused, Z0224: the frequency weights sum to more observations than can be counted exactly",
    );
    for weight in ["1", "1e8", "1e12", "3e15"] {
        let file = format!("y,a,b,c,d\n1,2,{weight},,0\n2,3,{weight},,0\n4,5,{weight},,1\n");
        let outcome = run_with(&[("data/f.csv", file.as_bytes())], script);
        assert_eq!(
            outcome.exit_code, 0,
            "weight {weight}: {}",
            outcome.output.stderr
        );
        let estimates: Vec<String> = outcome
            .output
            .stdout
            .lines()
            .filter(|line| {
                line.trim_start().starts_with("(intercept)") || line.trim_start().starts_with("a ")
            })
            .map(|line| {
                line.split_whitespace()
                    .take(2)
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect();
        assert_eq!(
            estimates,
            ["(intercept) -1.0000", "a 1.0000"],
            "weight {weight}"
        );
        edge(
            &format!("equal frequency weights of {weight} on three rows of an exact line"),
            "fitted: the estimates of the unweighted fit, -1.0000 and 1.0000",
        );
    }
    // The N line prints the exact total at the limit.
    let at_limit: &[u8] =
        b"y,a,b,c,d\n1,2,3002399751580330,,0\n2,3,3002399751580331,,0\n4,5,3002399751580331,,1\n";
    let outcome = run_with(&[("data/f.csv", at_limit)], script);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert!(
        outcome
            .output
            .stdout
            .contains("N = 9,007,199,254,740,992 (the sum of the frequency weights over 3 rows)"),
        "{}",
        outcome.output.stdout
    );
    edge(
        "frequency weights that sum to 2^53, the largest count held exactly",
        "fitted: N = 9,007,199,254,740,992 is printed exactly",
    );
    let beyond: &[u8] = b"y,a,b,c,d\n1,2,1e16,,0\n2,3,1,,0\n4,5,1,,1\n";
    let outcome = run_with(&[("data/f.csv", beyond)], script);
    assert_eq!(outcome.exit_code, 1);
    assert!(
        outcome
            .output
            .stderr
            .contains("error[Z0224]: `b` holds frequency weights that sum to 1e+16, more observations than can be counted exactly"),
        "{}",
        outcome.output.stderr
    );
    edge(
        "frequency weights that sum to 1e16, beyond 2^53",
        "refused, Z0224: the frequency weights sum to more observations than can be counted exactly",
    );
}

/// A robust variance with an exact zero on its diagonal (a finding of the formula fuzz target):
/// the rows with a nonzero residual share one design pattern, so a coefficient's scores cancel
/// and its variance is zero in arithmetic and a negative residue in floating point, which the
/// check must take for zero rather than for a fault.
#[test]
fn a_zero_variance_left_as_negative_residue_is_zero() {
    let file: &[u8] = b"y,a,b,d\n0.5,0,0,1\n0,0,0,1\n0,0,0,0\n0,0,2,0\n";
    let script = "let d = import(\"data/zero.csv\")\nd.reg(y ~ d + a * b, se: robust)\n";
    let outcome = run_with(&[("data/zero.csv", file)], script);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    edge(
        "se: robust, where a coefficient's scores cancel and its variance is an exact nought",
        "fitted without a fault",
    );
    insta::assert_snapshot!("zero_variance", outcome.output.stdout);
}

/// One category variable coded twice with different contrasts (a finding of the formula fuzz
/// target): the two codings span the same columns under the same names, so the second is a
/// duplicate kept once, with the note, rather than a second set of columns of the same names.
#[test]
fn a_category_coded_twice_is_one_term() {
    let file: &[u8] = b"y,c,b\n31,x,31\n30,x,31\n31,y,30\n29,x,31\n31,z,31\n0.5,z,0\n0.5,x,0\n";
    let script = "let d = import(\"data/twice.csv\")\nd.reg(y ~ category(c, contrast: helmert) + b + category(c, contrast: sum))\n";
    let outcome = run_with(&[("data/twice.csv", file)], script);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert!(
        outcome
            .output
            .stderr
            .contains("`category(c, contrast: helmert)` is written twice, once as `category(c, contrast: sum)`, and is kept once"),
        "{}",
        outcome.output.stderr
    );
    assert_eq!(
        outcome.output.stdout.matches("c=y").count(),
        1,
        "{}",
        outcome.output.stdout
    );
    edge(
        "one category coded twice, with helmert and with sum contrasts",
        "the second coding is kept out with a note: written twice and kept once",
    );
}

/// A weighted design column that overflows where its factors are finite (a finding of the
/// formula fuzz target): the product `a:b` is 1e308, and the row's weight scales it beyond the
/// largest double; the column is dropped as oversized without a not-a-number reaching the
/// factorisation, and the fit prints.
#[test]
fn an_oversized_column_never_enters_the_factorisation() {
    let file: &[u8] = b"y,a,b\n1e8,1e160,1e8\n1e8,1e160,1e8\n1e8,1e160,-65\n127,1e300,1e8\n1e8,1e160,1e-300\n76,1e200,110\n1e8,1e160,1e8\n1e8,1e160,1e8\n";
    let script = "let d = import(\"data/over.csv\")\nd.reg(y ~ b + a * b, weights: a)\n";
    let outcome = run_with(&[("data/over.csv", file)], script);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert!(
        outcome.output.stderr.contains("too large to be scaled"),
        "{}",
        outcome.output.stderr
    );
    edge(
        "a product of regressors of 1e308 under weights that carry it beyond the largest number",
        "fitted: the column is dropped with a note, too large to be scaled",
    );
}

// ----- the variance layer's survivors of the weekly mutation run (release 0.4.0, step 22a) -----

/// Two clusters are enough for clustered errors (one is refused): the t table then has one
/// degree of freedom.
#[test]
fn two_clusters_are_enough() {
    let values: Vec<(f64, f64, f64)> = (0..8)
        .map(|i| {
            let x = f64::from(i);
            (x * 0.5 + (x * 1.3).sin(), x, (x * 0.7).cos())
        })
        .collect();
    let ids: Vec<f64> = (0..8).map(|i| f64::from(i % 2)).collect();
    let t = frame_of(&values).with_column("id", floats(&ids)).unwrap();
    let (fit, _) = fit_with(
        &t,
        "y ~ a + b",
        &Options {
            cluster: Some("id"),
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(fit.df_residual, 1);
    assert!(fit.std_errors.iter().all(|s| s.is_finite() && *s > 0.0));
    edge(
        "cluster: with two clusters",
        "fitted: one degree of freedom for the t table, every standard error finite and positive",
    );
}

/// A perfect fit under clustered errors with an ill-conditioned bread (the clustered counterpart
/// of the sandwich under sampling weights above): every residual is rounding residue, the
/// cluster sums of the scores are residue too, and the sandwich is nothing but cancellation, so
/// the symmetry check must bound its rounding by the sizes of the terms, which the sums of the
/// absolute scores carry.
#[test]
fn a_perfect_fit_with_clustered_errors_passes_the_symmetry_check() {
    let file: &[u8] = b"y,a,g\n2,1e8,1\n125,125,2\n125,125,2\n";
    let script = "let d = import(\"data/perfect.csv\")\nd.reg(y ~ a, cluster: g)\n";
    let outcome = run_with(&[("data/perfect.csv", file)], script);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert!(
        outcome
            .output
            .stdout
            .contains("clustered by g (2 clusters, CR1)"),
        "{}",
        outcome.output.stdout
    );
    edge(
        "a perfect fit under clustered errors (two clusters, an ill-conditioned design)",
        "fitted, clustered (2 clusters, CR1)",
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(25)))]

    /// Under frequency weights a row stands for as many observations as its weight, each with its
    /// share of the row's leverage: HC2 and HC3, and HC1 by its count alone, are the same as on
    /// the data written out row by row.
    #[test]
    fn frequency_weights_give_the_standard_errors_of_the_expanded_data(values in prop::collection::vec((-5.0f64..5.0, -3.0f64..3.0, -3.0f64..3.0, 1u8..4), 5..20)) {
        let rows: Vec<(f64, f64, f64)> = values.iter().map(|v| (v.0, v.1, v.2)).collect();
        let w: Vec<f64> = values.iter().map(|v| f64::from(v.3)).collect();
        let weighted = frame_of(&rows).with_column("w", floats(&w)).unwrap();
        let expanded_rows: Vec<(f64, f64, f64)> = values
            .iter()
            .flat_map(|v| std::iter::repeat_n((v.0, v.1, v.2), usize::from(v.3)))
            .collect();
        let expanded = frame_of(&expanded_rows);
        for se in ["hc2", "hc3", "robust"] {
            let (a, _) = fit_with(&weighted, "y ~ a + b", &Options { se: Some(se), weights: Some("w"), weight_type: Some("frequency"), ..Options::default() }).unwrap();
            let (b, _) = fit_with(&expanded, "y ~ a + b", &Options { se: Some(se), ..Options::default() }).unwrap();
            prop_assert_eq!(a.n, b.n);
            for (x, y) in a.std_errors.iter().zip(&b.std_errors) {
                prop_assert!(close(*x, *y, 1e-9, 1e-14), "{se}: {} against {}", x, y);
            }
        }
    }
}

/// Without an intercept the total sum of squares is the weighted sum of the squared outcomes,
/// so R² under frequency weights is one less the residual sum over it.
#[test]
fn r_squared_without_an_intercept_weights_the_squared_outcomes() {
    let t = table(vec![
        ("y", floats(&[1.0, 2.0, 3.0, 4.0])),
        ("a", floats(&[1.0, 2.0, 2.0, 5.0])),
        ("w", floats(&[1.0, 2.0, 3.0, 1.0])),
    ]);
    let (fit, _) = fit_with(
        &t,
        "y ~ a - 1",
        &Options {
            weights: Some("w"),
            weight_type: Some("frequency"),
            ..Options::default()
        },
    )
    .unwrap();
    let total = 1.0 + 2.0 * 4.0 + 3.0 * 9.0 + 16.0;
    let expected = 1.0 - fit.residual_sum_of_squares / total;
    assert!(
        close(fit.r_squared.unwrap(), expected, 1e-12, 0.0),
        "{} against {expected}",
        fit.r_squared.unwrap()
    );
    zeff_validation::check("r_squared", REFERENCE, "edge cases").edge(
        "a fit without an intercept under frequency weights",
        "R² is one less the residual sum of squares over the weighted sum of the squared outcomes",
    );
}

/// `level:` is open at both ends, whatever the number's form: an integer 0 or 1 is refused as a
/// float is.
#[test]
fn every_form_of_a_level_at_the_ends_is_refused() {
    for level in ["1", "0", "1.0", "0.0"] {
        let text = printed(&format!(
            "dataset(wages).reg(wage ~ educ, level: {level})\n"
        ));
        assert!(
            text.contains("Z0401") && text.contains("strictly between 0 and 1"),
            "level {level}: {text}"
        );
        edge(
            &format!("level: {level}"),
            "refused, Z0401: a level is strictly between 0 and 1",
        );
    }
}

/// Sixty rows in thirty clusters: the few-clusters warning starts below thirty, not at it.
#[test]
fn the_few_clusters_warning_starts_below_thirty() {
    let values: Vec<(f64, f64, f64)> = (0..60)
        .map(|i| {
            let x = f64::from(i);
            (x * 0.5 + (x * 1.3).sin(), x, (x * 0.7).cos())
        })
        .collect();
    let warned = |clusters: i32| {
        let ids: Vec<f64> = (0..60).map(|i| f64::from(i % clusters)).collect();
        let t = frame_of(&values).with_column("id", floats(&ids)).unwrap();
        let (_, messages) = fit_with(
            &t,
            "y ~ a + b",
            &Options {
                cluster: Some("id"),
                ..Options::default()
            },
        )
        .unwrap();
        messages.iter().any(|m| m.contains("W1002"))
    };
    assert!(!warned(30), "thirty clusters are not few");
    assert!(warned(29), "twenty-nine clusters are few");
    edge("cluster: with thirty clusters", "fitted, without W1002");
    edge(
        "cluster: with twenty-nine clusters",
        "fitted, with W1002: few clusters",
    );
}

/// Thirteen rows with one weight of 14 among ones have an effective sample size of exactly
/// 3.25, a quarter of the rows: the extreme-weights warning starts below a quarter, not at it.
#[test]
fn the_extreme_weights_warning_starts_below_a_quarter() {
    let values: Vec<(f64, f64, f64)> = (0..13)
        .map(|i| {
            let x = f64::from(i);
            (x * 0.5 + (x * 1.3).sin(), x, (x * 0.7).cos())
        })
        .collect();
    let warned = |first: f64| {
        let mut w = vec![1.0; 13];
        w[0] = first;
        let t = frame_of(&values).with_column("w", floats(&w)).unwrap();
        let (_, messages) = fit_with(
            &t,
            "y ~ a + b",
            &Options {
                weights: Some("w"),
                weight_type: Some("analytic"),
                ..Options::default()
            },
        )
        .unwrap();
        messages.iter().any(|m| m.contains("W1003"))
    };
    assert!(
        !warned(14.0),
        "an effective size of a quarter is not extreme"
    );
    assert!(warned(15.0), "an effective size below a quarter is extreme");
    edge(
        "analytic weights whose effective sample size is exactly a quarter of the rows",
        "fitted, without W1003",
    );
    edge(
        "analytic weights whose effective sample size is below a quarter of the rows",
        "fitted, with W1003: extreme weights",
    );
}

/// Forty rows on a line and five, then six, rows far out on alternate sides and lifted by
/// fifty: each far row moves an estimate by more than its standard error, so the warning lists
/// five rows and counts the rest from the sixth.
#[test]
fn the_driving_rows_are_listed_five_at_a_time() {
    let rows_listed = |far: usize| {
        let mut xs: Vec<f64> = (1..=40).map(f64::from).collect();
        let mut ys = xs.clone();
        for i in 0..far {
            let x = if i % 2 == 0 { -199.0 } else { 240.0 };
            xs.push(x);
            ys.push(x + 50.0);
        }
        let t = table(vec![("y", floats(&ys)), ("x", floats(&xs))]);
        let (_, messages) = fit_with(&t, "y ~ x", &Options::default()).unwrap();
        messages
            .iter()
            .find(|m| m.contains("W1006"))
            .cloned()
            .unwrap_or_default()
    };
    let five = rows_listed(5);
    assert!(five.contains("(rows 41, 42, 43, 44, 45)"), "{five}");
    let six = rows_listed(6);
    assert!(
        six.contains("(rows 41, 42, 43, 44, 45 and 1 more)"),
        "{six}"
    );
    edge(
        "six rows that each move an estimate by more than its standard error",
        "fitted, with W1006: five rows are listed and the sixth is counted, (rows 41, 42, 43, 44, 45 and 1 more)",
    );
}

/// R's rule for an essentially perfect fit compares the residual variance with 1e-30 of the
/// fitted values' scale, their squared mean plus their variance. Three fits sit on either side
/// of that line by construction: an intercept alone on 1.25 with residuals of five units in the
/// last place (a variance of 25 units squared, between 1e-30 times the squared mean and 1e-30
/// times the mutated scales); a line through 10 ± 40x with residuals of 4e-14 (between 1e-30 of
/// the scale and of the scale with its variance divided by the mean); and the same line with
/// residuals ten times larger, which is not perfect.
#[test]
fn the_perfect_fit_rule_measures_the_fitted_values_by_their_mean_and_spread() {
    let perfect = |t: &Table, text: &str| {
        let (fit, _) = fit_with(t, text, &Options::default()).unwrap();
        fit.notes.iter().any(|n| n.contains("essentially perfect"))
    };
    let unit = f64::EPSILON;
    let around = table(vec![(
        "y",
        floats(&[1.25 - 5.0 * unit, 1.25, 1.25 + 5.0 * unit]),
    )]);
    assert!(perfect(&around, "y ~ 1"));
    let line = |noise: f64| {
        let xs = [-3.0, -1.0, 1.0, 3.0];
        let signs = [1.0, -1.0, -1.0, 1.0];
        let ys: Vec<f64> = xs
            .iter()
            .zip(&signs)
            .map(|(x, s)| 10.0 + 40.0 * x + s * noise)
            .collect();
        table(vec![("y", floats(&ys)), ("x", floats(&xs))])
    };
    assert!(perfect(&line(4e-14), "y ~ x"));
    assert!(!perfect(&line(4e-13), "y ~ x"));
    edge(
        "a line with residuals of 4e-14 about fitted values of the size of a hundred",
        "fitted, with the note of an essentially perfect fit",
    );
    edge(
        "the same line with residuals of 4e-13",
        "fitted, without the note of an essentially perfect fit",
    );
}

/// An outcome of exactly 1e150 in size is the largest the fit computes with; beyond it the
/// outcome is refused (`values_too_large_to_square` above).
#[test]
fn an_outcome_at_the_size_limit_is_accepted() {
    let t = table(vec![
        ("y", floats(&[1e150, 2.0, 3.0, 5.0])),
        ("x", floats(&[1.0, 2.0, 3.0, 4.0])),
    ]);
    let (fit, _) = fit_with(&t, "y ~ x", &Options::default()).unwrap();
    assert!(
        fit.estimates.iter().all(|b| b.is_finite()),
        "{:?}",
        fit.estimates
    );
    assert!(
        fit.std_errors.iter().all(|s| s.is_finite()),
        "{:?}",
        fit.std_errors
    );
    edge(
        "an outcome of exactly 1e150 in size, the largest the fit computes with",
        "fitted: every estimate and standard error finite",
    );
}

/// An outcome too small against its regressors (a finding of the formula fuzz target): an
/// estimate below the smallest normal number, 2.2e-308, keeps a few digits only, so the fitted
/// values computed from it are wrong in their leading digits and the self-check fails; the fit
/// is refused with Z0803, as an outcome too large is. The same outcome against regressors of
/// ordinary size has estimates of normal size and fits (`a_tiny_outcome_passes_the_self_check`).
#[test]
fn an_outcome_too_small_against_its_regressors_is_refused() {
    let fuzzed: &[u8] =
        b"y,a,b,c,d\n-0.0,1e8,0.5,z,0\n1e-300,1e-300,3.25,z,0\n1e-300,1e-300,-1e300,x,1\n";
    let script = "let f = import(\"data/f.csv\")\nf.reg(y ~ a^2 + b, se: robust)\n";
    let outcome = run_with(&[("data/f.csv", fuzzed)], script);
    assert!(
        !outcome.output.stderr.contains("Z9001"),
        "{}",
        outcome.output.stderr
    );
    assert!(
        outcome.output.stderr.contains(
            "error[Z0803]: `y` has values too small to compute with against its regressors (an estimate below 2.2e-308 in size)"
        ),
        "{}",
        outcome.output.stderr
    );
    edge(
        "an outcome of 1e-300 in size against regressors up to 1e300 in size, se: robust",
        "refused, Z0803: values too small to compute with against its regressors (an estimate below 2.2e-308 in size)",
    );
    // The slope of 1e-300 on 1e16 is 1e-316, subnormal; on 1e6 it is 1e-306, a normal number.
    let fit_against = |scale: f64| {
        let t = table(vec![
            ("y", floats(&[1e-300, 2e-300, 3e-300, 5e-300])),
            ("x", floats(&[scale, 2.0 * scale, 3.0 * scale, 4.0 * scale])),
        ]);
        fit_with(&t, "y ~ x", &Options::default())
    };
    // Fitted until release 0.10.0, with standard errors of 0: its estimates are normal
    // numbers and its residuals cannot be squared, which step 48a refuses under the same code
    // (open decision #362).
    let small = fit_against(1e6).expect_err("refused");
    assert!(
        small.contains("error[Z0803]: `y` has values too small to compute with (its residuals, below 1e-154 in size, cannot be squared)"),
        "{small}"
    );
    edge(
        "an outcome of 1e-300 on a regressor of 1e6 in size (a slope of 1e-306, a normal number)",
        "refused, Z0803: its residuals cannot be squared (to release 0.9.0 it was fitted with standard errors of 0)",
    );
    let refused = fit_against(1e16).expect_err("refused");
    assert!(refused.contains("Z0803"), "{refused}");
    edge(
        "an outcome of 1e-300 on a regressor of 1e16 in size (a slope of 1e-316, below the smallest normal number)",
        "refused, Z0803",
    );
}

/// The variance layer's refusals under clustered standard errors, which the tests of step 52a
/// reached under the other kinds alone (release 0.11.0, step 68b: survivors of the weekly
/// mutation run). Scores that have lost their digits are refused in the words of the kind asked
/// for. A standard error whose square no number holds is refused as one, at either end. The
/// level of a category that holds one observation has a standard error of nought exactly,
/// which is not a lost one.
#[test]
fn clustered_standard_errors_are_refused_or_nought_as_the_robust_ones_are() {
    let base: [(f64, f64); 12] = [
        (1.0, 0.5),
        (2.5, 1.0),
        (2.0, 1.5),
        (4.5, 2.0),
        (4.0, 2.5),
        (6.5, 3.0),
        (6.0, 3.5),
        (8.5, 4.0),
        (8.0, 4.5),
        (10.5, 5.0),
        (10.0, 5.5),
        (12.5, 6.5),
    ];
    let framed = |by_y: f64, by_x: f64| {
        table(vec![
            (
                "y",
                floats(&base.iter().map(|v| v.0 * by_y).collect::<Vec<_>>()),
            ),
            (
                "x",
                floats(&base.iter().map(|v| v.1 * by_x).collect::<Vec<_>>()),
            ),
            (
                "g",
                floats(&(0..base.len()).map(|i| (i % 4) as f64).collect::<Vec<_>>()),
            ),
        ])
    };
    let kinds = [
        (
            Options {
                se: Some("robust"),
                ..Options::default()
            },
            "robust",
        ),
        (
            Options {
                se: Some("hc2"),
                ..Options::default()
            },
            "robust",
        ),
        (
            Options {
                se: Some("hc3"),
                ..Options::default()
            },
            "robust",
        ),
        (
            Options {
                cluster: Some("g"),
                ..Options::default()
            },
            "clustered",
        ),
    ];
    // An outcome near 1e-150 beside a regressor near 1e-145: their products are near 1e-295.
    fit_with(&framed(1e-150, 1e-145), "y ~ x", &Options::default()).expect("classical");
    for (options, word) in &kinds {
        let refused = fit_with(&framed(1e-150, 1e-145), "y ~ x", options).expect_err("refused");
        assert!(
            refused.contains(&format!(
                "error[Z0803]: `x` times the residuals is too small to compute with (below 1.6e-291 in size), so no {word} standard error can be formed"
            )),
            "{word}: {refused}"
        );
    }
    // A standard error is as the outcome over its regressor: near 1e160 and near 1e-160 here,
    // with squares beyond either end.
    for (by_y, by_x, which) in [
        (1e140, 1e-20, "too large to compute with (above 1.8e308)"),
        (1e-140, 1e20, "too small to compute with (below 2.2e-308)"),
    ] {
        for (options, word) in &kinds {
            let refused = fit_with(&framed(by_y, by_x), "y ~ x", options).expect_err("refused");
            assert!(
                refused.contains(&format!(
                    "error[Z0803]: the standard error of `x` has a square {which}"
                )),
                "{word}, {by_y:e}: {refused}"
            );
            assert!(!refused.contains("Z9001"), "{word}, {by_y:e}: {refused}");
        }
    }
    // Three levels in columns that do not overlap, the last with one observation: its residual
    // is nought, so no score stands beside its estimate and its standard error is nought.
    // (`hc2` and `hc3` refuse such an observation for its leverage of one.)
    let level = |which: usize| -> Vec<f64> {
        (0..base.len())
            .map(|i| {
                let at = if i == 11 { 2 } else { i % 2 };
                if at == which { 1.0 } else { 0.0 }
            })
            .collect()
    };
    let levels = table(vec![
        ("y", floats(&base.iter().map(|v| v.0).collect::<Vec<_>>())),
        ("a", floats(&level(0))),
        ("b", floats(&level(1))),
        ("c", floats(&level(2))),
        (
            "g",
            floats(&(0..base.len()).map(|i| (i % 4) as f64).collect::<Vec<_>>()),
        ),
    ]);
    for (options, word) in [&kinds[0], &kinds[3]] {
        let (fit, _) = fit_with(&levels, "y ~ a + b + c - 1", options)
            .unwrap_or_else(|e| panic!("{word}: {e}"));
        assert_eq!(fit.std_errors[2], 0.0, "{word}: {:?}", fit.std_errors);
        assert!(
            fit.std_errors[..2].iter().all(|s| *s > 0.0),
            "{word}: {:?}",
            fit.std_errors
        );
    }
    // Clusters whose residuals cancel, in units near 1e-140: the clustered variance of the
    // mean is the square of a sum that is rounding alone, far below the smallest number, and
    // it is a nought that is true, not a lost one. What says so is the size of the terms that
    // cancelled, which is kept in the units the sandwich is formed in.
    let two = |p: i32| f64::from_bits(((1023 + p) as u64) << 52);
    let pairs: Vec<f64> = (0..12)
        .map(|i| {
            let size = (i / 2 + 1) as f64 * two(-465);
            if i % 2 == 0 { size } else { -size }
        })
        .collect();
    let cancelling = table(vec![
        ("y", floats(&pairs)),
        (
            "g",
            floats(&(0..12).map(|i| (i / 2) as f64).collect::<Vec<_>>()),
        ),
    ]);
    let (fit, _) = fit_with(&cancelling, "y ~ 1", &kinds[3].0).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        fit.std_errors[0] < 1e-10 * two(-465),
        "{:?}",
        fit.std_errors
    );
    let (robust, _) = fit_with(&cancelling, "y ~ 1", &kinds[0].0).unwrap_or_else(|e| panic!("{e}"));
    assert!(robust.std_errors[0] > two(-465), "{:?}", robust.std_errors);
}

/// The boundary of that rule belongs to the accepted side: an estimate of exactly the smallest
/// normal number, 2.2250738585072014e-308, is a normal number that computes fully, and the fit
/// is accepted. Two rows of that outcome on a constant regressor without an intercept give the
/// estimate exactly (their mean, through a factorisation of two ones).
#[test]
fn an_estimate_of_exactly_the_smallest_normal_number_is_accepted() {
    let m = f64::MIN_POSITIVE;
    let t = table(vec![("y", floats(&[m, m])), ("x", floats(&[1.0, 1.0]))]);
    let (fit, _) = fit_with(&t, "y ~ x - 1", &Options::default()).unwrap();
    assert_eq!(fit.estimates, vec![m]);
    edge(
        "an estimate of exactly the smallest normal number, 2.2250738585072014e-308",
        "fitted: the estimate is that number exactly",
    );
}

/// An outcome of zeros fits with estimates of exactly zero and residuals of zero, whose
/// orthogonality the self-check accepts although its bound is zero too.
#[test]
fn an_outcome_of_zeros_fits_with_zero_estimates() {
    let t = table(vec![
        ("y", floats(&[0.0, 0.0, 0.0, 0.0])),
        ("x", floats(&[1.0, 2.0, 3.0, 5.0])),
    ]);
    let (fit, _) = fit_with(&t, "y ~ x", &Options::default()).unwrap();
    assert!(
        fit.estimates.iter().all(|b| *b == 0.0),
        "{:?}",
        fit.estimates
    );
    assert!(
        fit.notes.iter().any(|n| n.contains("no variation")),
        "{:?}",
        fit.notes
    );
    edge(
        "an outcome of noughts",
        "fitted: every estimate exactly nought, with a note of no variation",
    );
}

/// The variables a term names, as a function of another package asks for them (`check` of a
/// causal graph): those inside its arithmetic and inside `interact`, every variable of a
/// range but the ones `-` took out of it, and none for an `event` term, whose time variable
/// is read for the relative periods alone.
#[test]
fn the_variables_a_term_names() {
    let columns: Vec<String> = ["y", "a", "b", "c", "d", "year", "treat", "x", "z"]
        .map(str::to_string)
        .to_vec();
    let named = |text: &str| -> Vec<Vec<String>> {
        zeff_testkit::terms(text)
            .iter()
            .map(|term| zeff_regress::reg::term_variables(term, &columns))
            .collect()
    };
    let names = |list: &[&str]| -> Vec<String> { list.iter().map(|n| n.to_string()).collect() };
    assert_eq!(named("log(x) + z"), [names(&["x"]), names(&["z"])]);
    assert_eq!(named("x:z"), [names(&["x", "z"])]);
    assert_eq!(named("interact([x, z])"), [names(&["x", "z"])]);
    assert_eq!(named("event(year, treat)"), [names(&[])]);
    assert_eq!(named("a..c"), [names(&["a", "b", "c"])]);
    assert_eq!(named("a..d - b"), [names(&["a", "c", "d"])]);
    assert_eq!(named("a..d - b - d"), [names(&["a", "c"])]);
    // A range whose end the frame lacks gives its ends alone.
    assert_eq!(named("a..q"), [names(&["a", "q"])]);
}
