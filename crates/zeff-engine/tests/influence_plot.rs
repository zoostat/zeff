//! `fit.influence_plot()` against R (catalogue row 630; open decision #218; release 0.10.0,
//! step 35), on the cases of `tests/reference/r/influence_plot.json`: the leverage, the
//! externally studentized residual and Cook's distance of the rows of a regression and of a
//! binary model (`hatvalues`, `rstudent`, `cooks.distance`), the two leverages the plot marks,
//! and the rows `car::influencePlot` names. Then the plot held to those numbers, mark for
//! mark; a stored scene; the edge cases; and every refusal, through the engine.

use serde_json::Value as Json;
use std::rc::Rc;
use zeff_columns::{Column, Table};
use zeff_core::runtime::{Args, CallContext, Fail, Files, Randomness};
use zeff_core::value::{Fit, Frame, Mark, Plot, Value};
use zeff_diagnostics::{Diagnostic, Source, Sources, Span};
use zeff_plot::scene::Scene;
use zeff_regress::influence_plot::{Influence, influence_of};
use zeff_testkit::{formula, root, run, terms};

struct NoFiles;

impl Files for NoFiles {
    fn read(&self, _: &str, _: Span, _: &str) -> Result<Vec<u8>, Fail> {
        unreachable!("no file is read")
    }
}

/// A body called with `values`, in a context of its own.
fn call(body: zeff_core::runtime::Body, values: Vec<Option<Value>>) -> Result<Value, String> {
    let script = "let p = m.influence_plot()\n";
    let mut output = String::new();
    let mut messages: Vec<Diagnostic> = Vec::new();
    let mut random = Randomness::default();
    let mut sources = Sources::new();
    sources.add(Source::new("t.zeff", script));
    let spans = vec![Some(Span::new(8, 9)); values.len()];
    let mut ctx = CallContext {
        files: &NoFiles,
        script: "t.zeff",
        text: script,
        columns_used: Vec::new(),
        frame: None,
        group_rows: None,
        callee_span: Span::new(10, 23),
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
    body(
        &mut ctx,
        Args {
            values,
            rest: Vec::new(),
            definitions: Vec::new(),
        },
    )
    .map_err(|e| e.render(&sources))
}

fn a_fit(value: Result<Value, String>) -> Rc<Fit> {
    match value {
        Ok(Value::Fit(fit)) => fit,
        Ok(other) => panic!("not a fit: {other:?}"),
        Err(e) => panic!("{e}"),
    }
}

/// `reg` through its body: data, formula, fe, se, cluster, weights, weight_type, level.
fn reg(table: &Table, text: &str, fe: Option<&str>, weights: Option<(&str, &str)>) -> Rc<Fit> {
    a_fit(call(
        zeff_regress::reg::reg,
        vec![
            Some(Value::Frame(Frame::new(table.clone()))),
            Some(Value::Formula(formula(text))),
            fe.map(|fe| Value::Terms(terms(fe))),
            None,
            None,
            weights.map(|(name, _)| Value::Var(name.to_string())),
            weights.map(|(_, kind)| Value::Word(kind.to_string())),
            Some(Value::Float(0.95)),
        ],
    ))
}

/// `glm` through its body: data, formula, family, link, fe, se, cluster, weights,
/// weight_type, level.
fn glm(table: &Table, text: &str, link: &str, weights: Option<(&str, &str)>) -> Rc<Fit> {
    a_fit(call(
        zeff_glm::binary::glm,
        vec![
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
        ],
    ))
}

/// `fit.influence_plot()` through its body, and its scene.
fn plotted(fit: &Rc<Fit>) -> (Plot, Scene) {
    let plot = match call(
        zeff_regress::influence_plot::influence_plot,
        vec![Some(Value::Fit(Rc::clone(fit)))],
    ) {
        Ok(Value::Plot(plot)) => (*plot).clone(),
        Ok(other) => panic!("not a plot: {other:?}"),
        Err(e) => panic!("{e}"),
    };
    let scene = zeff_plot::scene(&plot);
    (plot, scene)
}

/// The shipped frame a case of the reference is on.
fn shipped(case: &Json) -> Table {
    let name = case["frame"].as_str().unwrap();
    zeff_datasets::table(name).unwrap_or_else(|| panic!("the shipped {name}"))
}

fn reference() -> Json {
    let path = root().join("tests/reference/r/influence_plot.json");
    serde_json::from_str(&std::fs::read_to_string(path).expect("the reference is read"))
        .expect("the reference is JSON")
}

fn number(value: &Json) -> f64 {
    value
        .as_str()
        .unwrap_or_else(|| panic!("not a number written as text: {value}"))
        .parse()
        .unwrap()
}

fn numbers(value: &Json) -> Vec<f64> {
    value.as_array().unwrap().iter().map(number).collect()
}

/// The reference of this file: R's `hatvalues`, `rstudent` and `cooks.distance`, and the
/// rows `car::influencePlot` names.
const REFERENCE: &str = "r/influence_plot.json";

/// The data a case of the reference is on, as the validation record names it: the shipped
/// frame, and how many of its first rows where the case takes a part of it.
fn data_of(case: &Json) -> String {
    let frame = case["frame"].as_str().unwrap();
    match case["first_rows"].as_u64().unwrap() {
        0 => frame.to_string(),
        first => format!("{frame}, first {first} rows"),
    }
}

/// `got` within a relative `tolerance` of `wanted`, or within 1e-13 of it, and how far it
/// is; the comparison is entered in the validation record under `check`.
fn close(check: &zeff_validation::Check, got: f64, wanted: f64, tolerance: f64, what: &str) -> f64 {
    let far = (got - wanted).abs() / wanted.abs().max(1e-300);
    if far <= tolerance {
        check.close(what, got, wanted, tolerance, 0.0);
    } else {
        check.close(what, got, wanted, 0.0, 1e-13);
    }
    far
}

fn all_close(
    check: &zeff_validation::Check,
    got: &[f64],
    at: &[usize],
    wanted: &Json,
    tolerance: f64,
    what: &str,
) -> f64 {
    let wanted = numbers(wanted);
    assert_eq!(at.len(), wanted.len(), "{what}");
    at.iter()
        .zip(&wanted)
        .map(|(row, w)| {
            close(
                check,
                got[*row],
                *w,
                tolerance,
                &format!("{what}, row {}", row + 1),
            )
        })
        .fold(0.0, f64::max)
}

/// The value of the frame's row `row` (counted from one, as R counts) among `values`.
fn at_rows(found: &Influence, values: &[f64], rows: &Json) -> Vec<f64> {
    rows.as_array()
        .unwrap()
        .iter()
        .map(|row| {
            let row = row.as_u64().unwrap() as usize - 1;
            let place = found
                .row
                .binary_search(&row)
                .unwrap_or_else(|_| panic!("row {} has no influence", row + 1));
            values[place]
        })
        .collect()
}

/// The fit of a case of the reference.
fn fitted(case: &Json) -> Rc<Fit> {
    let weights = case["weights"].as_str().filter(|w| !w.is_empty());
    let weight_type = case["weight_type"].as_str().unwrap();
    let table = match case["first_rows"].as_u64().unwrap() {
        0 => shipped(case),
        first => shipped(case).head(first as usize),
    };
    let text = case["formula"].as_str().unwrap();
    let weights = weights.map(|w| (w, weight_type));
    match case["link"].as_str().unwrap() {
        "" => reg(
            &table,
            text,
            case["fe"].as_str().filter(|fe| !fe.is_empty()),
            weights,
        ),
        link => glm(&table, text, link, weights),
    }
}

#[test]
fn the_influence_of_every_row_agrees_with_r_and_the_plot_draws_it() {
    let reference = reference();
    let mut worst: f64 = 0.0;
    for (kind, cases) in reference["cases"].as_object().unwrap() {
        for (name, case) in cases.as_object().unwrap() {
            let what = format!("{kind}, {name}");
            // Entered in the validation record as evidence for `influence_plot` on the
            // case's data.
            let check = &zeff_validation::check("influence_plot", REFERENCE, &data_of(case));
            let fit = fitted(case);
            let found = influence_of(&fit).unwrap();
            // The observations and the parameters, and with them the two leverages marked.
            check.same(
                &format!("{what}: observations"),
                &found.observations,
                &(case["n"].as_u64().unwrap() as f64),
            );
            check.same(
                &format!("{what}: parameters"),
                &found.parameters,
                &(case["k"].as_u64().unwrap() as f64),
            );
            let (twice, thrice) = found.cutoffs();
            worst = worst.max(close(
                check,
                twice,
                number(&case["low_cutoff"]),
                1e-12,
                &format!("{what}: the leverage marked at twice the mean"),
            ));
            worst = worst.max(close(
                check,
                thrice,
                number(&case["high_cutoff"]),
                1e-12,
                &format!("{what}: the leverage marked at three times the mean"),
            ));
            // Row by row, at the rows R wrote.
            let all: Vec<usize> = (0..case["rows"].as_array().unwrap().len()).collect();
            for (values, key, tolerance) in [
                (&found.leverage, "leverage", 1e-8),
                (&found.studentized, "studentized", 1e-7),
                (&found.cooks, "cooks", 1e-7),
            ] {
                let got = at_rows(&found, values, &case["rows"]);
                let what = format!("{what}, {key}");
                worst = worst.max(all_close(check, &got, &all, &case[key], tolerance, &what));
            }
            // The largest of each.
            let largest = |values: &[f64]| values.iter().fold(0.0f64, |m, v| m.max(v.abs()));
            for (values, key) in [
                (&found.leverage, "largest_leverage"),
                (&found.studentized, "largest_studentized"),
                (&found.cooks, "largest_cooks"),
            ] {
                worst = worst.max(close(
                    check,
                    largest(values),
                    number(&case[key]),
                    1e-7,
                    &format!("{what}, {key}"),
                ));
            }
            // The rows named: those of car's rule, as rows of the frame counted from one.
            let named: Vec<u64> = found
                .named()
                .iter()
                .map(|place| found.row[*place] as u64 + 1)
                .collect();
            if let Some(wanted) = case.get("labelled") {
                let wanted: Vec<u64> = wanted
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|row| row.as_u64().unwrap())
                    .collect();
                check.same(&format!("{what}: the rows named"), &named, &wanted);
            }
            // The plot draws those numbers: the lines to judge by, the points, the names. An
            // upright line is drawn where a leverage reaches it.
            let (_, scene) = plotted(&fit);
            let layers = &scene.panels[0].layers;
            let reach = found.leverage.iter().fold(0.0f64, |hi, h| hi.max(*h));
            let upright: Vec<f64> = [twice, thrice]
                .into_iter()
                .filter(|x| *x <= reach)
                .collect();
            let mut marks = vec![Mark::Hline, Mark::Hline, Mark::Hline];
            marks.extend(upright.iter().map(|_| Mark::Vline));
            marks.extend([Mark::Points, Mark::Text]);
            assert_eq!(
                layers.iter().map(|l| l.mark).collect::<Vec<_>>(),
                marks,
                "{what}"
            );
            assert_eq!(
                (&layers[0].y, &layers[1].y, &layers[2].y),
                (&vec![0.0], &vec![-2.0], &vec![2.0]),
                "{what}"
            );
            let drawn: Vec<f64> = layers[3..3 + upright.len()]
                .iter()
                .map(|l| l.x[0])
                .collect();
            assert_eq!(drawn, upright, "{what}");
            let (points, labels) = (&layers[layers.len() - 2], &layers[layers.len() - 1]);
            assert_eq!(
                (&points.x, &points.y),
                (&found.leverage, &found.studentized),
                "{what}"
            );
            // A name for each place where rows stand, rows on one spot sharing it.
            let written = found.labels();
            assert_eq!(
                labels.label,
                written
                    .iter()
                    .map(|(_, name)| name.clone())
                    .collect::<Vec<_>>(),
                "{what}"
            );
            assert_eq!(
                labels.x,
                written
                    .iter()
                    .map(|(place, _)| found.leverage[*place])
                    .collect::<Vec<_>>(),
                "{what}"
            );
            let all_names: Vec<String> = written
                .iter()
                .flat_map(|(_, name)| name.split(", ").map(str::to_string))
                .collect();
            let mut sorted: Vec<u64> = all_names.iter().map(|n| n.parse().unwrap()).collect();
            sorted.sort_unstable();
            assert_eq!(sorted, named, "{what}: every row named is written once");
            assert_eq!(scene.scale("x").unwrap().title, "leverage");
            assert_eq!(
                scene.scale("y").unwrap().title,
                if kind == "binary" {
                    "standardized Pearson residuals"
                } else {
                    "studentized residuals"
                }
            );
            assert_eq!(scene.scale("size").unwrap().title, "Cook's distance");
        }
    }
    println!("the largest relative difference from R is {worst:e}");
    assert!(worst < 1e-7);
}

fn small() -> Table {
    let y = [2.1, 3.4, 1.9, 5.2, 4.4, 3.8, 2.7, 6.1, 5.5, 4.0, 3.1, 9.2];
    let x = [1.0, 2.2, 1.4, 3.9, 3.1, 2.4, 2.0, 4.8, 4.1, 2.9, 2.5, 7.5];
    let d = [0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 1.0, 0.0];
    let column = |values: &[f64]| Column::floats(values.iter().map(|v| Some(*v))).0;
    Table::new(vec![
        ("y".to_string(), column(&y)),
        ("x".to_string(), column(&x)),
        ("d".to_string(), column(&d)),
    ])
    .unwrap()
}

#[test]
fn the_scenes_of_a_small_fit_are_as_stored() {
    // Twelve rows, the last far from the others in `x`: its leverage is the largest.
    let table = small();
    let fit = reg(&table, "y ~ x", None, None);
    let found = influence_of(&fit).unwrap();
    assert!(found.named().contains(&11));
    let (_, scene) = plotted(&fit);
    insta::assert_snapshot!("influence_of_twelve_rows", scene.json().write());
    let (_, scene) = plotted(&glm(&table, "d ~ x", "logit", None));
    insta::assert_snapshot!("influence_of_twelve_rows_of_a_glm", scene.json().write());
}

#[test]
fn a_row_of_leverage_one_is_left_out() {
    // The last row alone has `only` at one: the fit passes through it, and it has neither a
    // studentized residual nor a distance.
    let y = [2.1, 3.4, 1.9, 5.2, 4.4, 3.8, 2.7, 6.1, 5.5, 9.0];
    let x = [1.0, 2.2, 1.4, 3.9, 3.1, 2.4, 2.0, 4.8, 4.1, 2.9];
    let only = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0];
    let column = |values: &[f64]| Column::floats(values.iter().map(|v| Some(*v))).0;
    let table = Table::new(vec![
        ("y".to_string(), column(&y)),
        ("x".to_string(), column(&x)),
        ("only".to_string(), column(&only)),
    ])
    .unwrap();
    let fit = reg(&table, "y ~ x + only", None, None);
    let found = influence_of(&fit).unwrap();
    assert_eq!(found.row, [0, 1, 2, 3, 4, 5, 6, 7, 8]);
    let (_, scene) = plotted(&fit);
    let points = scene.panels[0]
        .layers
        .iter()
        .find(|l| l.mark == Mark::Points)
        .unwrap();
    assert_eq!(points.x.len(), 9);
    zeff_validation::check("influence_plot", REFERENCE, "edge cases").edge(
        "ten rows of which the last has leverage one (alone at one in an indicator)",
        "that row is left out: the other nine have a point",
    );
}

#[test]
fn every_refusal_says_what_to_write() {
    let scripts = [
        // Not a fit, and a fit by instrumental variables.
        "dataset(wages).influence_plot()\n",
        "dataset(wages).t_test(wage, group: female).influence_plot()\n",
        "dataset(wages).ivreg(log(wage) ~ educ + exper, instruments: educ ~ age).influence_plot()\n",
        // Several fixed effects: the leverage of the full design waits.
        "dataset(wages).reg(log(wage) ~ educ, fe: industry + year).influence_plot()\n",
        // One more row than coefficients: no error variance without a row.
        "frame(x = [1.0, 2.0, 4.0], y = [1.0, 3.0, 4.0]).reg(y ~ x).influence_plot()\n",
        // It takes no options.
        "dataset(wages).reg(wage ~ educ).influence_plot(kind: cooks)\n",
    ];
    let mut all = String::new();
    for script in scripts {
        let outcome = run(script);
        assert_eq!(outcome.exit_code, 1, "{script}{}", outcome.output.stderr);
        all.push_str(&format!("> {script}{}\n", outcome.output.stderr));
    }
    insta::assert_snapshot!("influence_plot_refusals", all);
    // The boundaries among these, entered in the validation record as refused: the words of
    // each refusal are those the snapshot holds.
    let edges = zeff_validation::check("influence_plot", REFERENCE, "edge cases");
    for boundary in [scripts[3], scripts[4]] {
        edges.edge(boundary.trim(), "refused");
    }
}

#[test]
fn the_edge_case_datasets_draw_or_say_why_not() {
    // An exact fit, whose residuals are rounding error, so that no row has a studentized
    // residual and the plot says so (open decision #375); an outcome without variation;
    // regressors of extreme values, with fitted probabilities at 0 and 1; magnitudes of a
    // thousand million; one fixed effect; frequency weights; and as many regressors as rows,
    // which `reg` refuses before there is anything to plot.
    let scripts = [
        "let d = frame(x = [1.0, 2.0, 3.0, 4.0, 5.0], y = [3.0, 5.0, 7.0, 9.0, 11.0])\nd.reg(y ~ x).influence_plot()\n",
        "let d = frame(x = [1.0, 2.0, 3.0, 4.0], y = [0.0, 0.0, 0.0, 0.0])\nd.reg(y ~ x).influence_plot()\n",
        "import(\"data/extreme_regressor.csv\").glm(y ~ x + z, family: binomial).influence_plot()\n",
        "import(\"data/magnitudes.csv\").reg(offset ~ wide).influence_plot()\n",
        "dataset(wages).reg(log(wage) ~ educ, fe: industry).influence_plot()\n",
        "dataset(wages).reg(log(wage) ~ exper, weights: educ, weight_type: frequency).influence_plot()\n",
        "frame(x = [1.0, 2.0], y = [1.0, 3.0]).reg(y ~ x).influence_plot()\n",
    ];
    let mut all = String::new();
    for script in scripts {
        let outcome = run(script);
        all.push_str(&format!(
            "> {script}{}{}[exit {}]\n\n",
            outcome.output.stdout, outcome.output.stderr, outcome.exit_code
        ));
        assert!(!all.contains("Z9001"), "{all}");
    }
    insta::assert_snapshot!("influence_plot_edge_cases", all);
    let outcome = run(scripts[0]);
    assert_eq!(outcome.exit_code, 1, "{}", outcome.output.stderr);
    assert!(
        outcome.output.stderr.contains(
            "error[Z0401]: no row of this fit has a studentized residual: the fit is essentially perfect, so its residuals are rounding and nothing more"
        ) && outcome.output.stderr.contains("`fit.influence()` gives the leverages"),
        "{}",
        outcome.output.stderr
    );
    zeff_validation::check("influence_plot", REFERENCE, "edge cases").edge(
        "y = 1 + 2 x fitted on x, a fit that is essentially perfect",
        "refused, Z0401: its residuals are rounding and nothing more, so no row has a studentized residual",
    );
}

#[test]
fn the_plot_prints_exports_and_takes_what_any_plot_takes() {
    let script = "let m = dataset(wages).head(200).reg(log(wage) ~ educ + exper)
m.influence_plot()
m.influence_plot().labels(title: \"Rows that could move the fit\").theme(journal)
let g = dataset(wages).head(200).glm(union ~ educ + exper, family: binomial, link: probit)
g.influence_plot()
";
    let outcome = run(script);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    insta::assert_snapshot!("influence_plot_printed", outcome.output.stdout);
}
