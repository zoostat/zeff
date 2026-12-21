//! `coef_plot([fits])` and `exponentiate:` (catalogue row 228; open decisions #189 and #218,
//! the third move; release 0.10.0, step 36): several fits on one axis, each estimate and
//! interval the fit's own, a term to a row and a fit to a place within the row; the terms
//! chosen and named; odds ratios on a logarithmic axis; fits that cannot be read against
//! each other refused by the rules of `report`, and fits on different rows said in the
//! caption. The mock-up's three fits (screen 17 of the margin editor's) draw as designed.

use std::rc::Rc;
use zeff_columns::{Column, Table};
use zeff_core::runtime::{Args, CallContext, Fail, Files, Randomness};
use zeff_core::value::{Coord, Fit, Frame, Mark, Plot, Value};
use zeff_diagnostics::{Diagnostic, Source, Sources, Span};
use zeff_plot::scene::{Interval, Scene};
use zeff_testkit::{formula, run, terms};

struct NoFiles;

impl Files for NoFiles {
    fn read(&self, _: &str, _: Span, _: &str) -> Result<Vec<u8>, Fail> {
        unreachable!("no file is read")
    }
}

/// A body called with `values`, in a context of its own.
fn call(body: zeff_core::runtime::Body, values: Vec<Option<Value>>) -> Result<Value, String> {
    let script = "let p = coef_plot([m1, m2, m3])\n";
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

/// A fit under the name the script would have given it.
fn named(fit: Rc<Fit>, name: &str) -> Value {
    let mut fit = (*fit).clone();
    fit.name = Some(name.to_string());
    Value::Fit(Rc::new(fit))
}

/// `coef_plot(fits, terms:, labels:, exponentiate:)` through its body, and its scene.
fn plotted(fits: Value, terms: Option<&[&str]>, exponentiate: bool) -> (Plot, Scene) {
    let plot = match call(
        zeff_plot::fits::coef_plot,
        vec![
            Some(fits),
            terms.map(|names| {
                Value::List(names.iter().map(|n| Value::Str(n.to_string())).collect())
            }),
            None,
            Some(Value::Bool(exponentiate)),
        ],
    ) {
        Ok(Value::Plot(plot)) => (*plot).clone(),
        Ok(other) => panic!("not a plot: {other:?}"),
        Err(e) => panic!("{e}"),
    };
    let scene = zeff_plot::scene(&plot);
    (plot, scene)
}

fn wages() -> Table {
    zeff_datasets::table("wages").expect("the shipped wages")
}

/// The plot of `fits` against the fits themselves: for each term in `rows`, from the top,
/// and each fit that holds it, a point at the fit's estimate and a bar between the limits of
/// its interval, at the fit's place within the term's row, the first fit uppermost.
fn agrees(scene: &Scene, plot: &Plot, fits: &[Rc<Fit>], rows: &[&str], of: fn(f64) -> f64) {
    // Whether the estimates are drawn as ratios: the function is no identity at one.
    let ratios = of(1.0) != 1.0;
    let said = |layer: &'_ zeff_plot::scene::Layer, name: &str, mark: usize| -> f64 {
        layer
            .values
            .iter()
            .find(|shown| shown.name == name)
            .unwrap_or_else(|| panic!("no `{name}` among {:?}", layer.values))
            .values[mark]
    };
    let layers = &scene.panels[0].layers;
    assert_eq!(
        layers.iter().map(|l| l.mark).collect::<Vec<_>>(),
        [Mark::Hline, Mark::Errorbars, Mark::Points]
    );
    assert_eq!(plot.coord, Coord::Flip);
    let (bars, points) = (&layers[1], &layers[2]);
    let step = (0.7 / fits.len() as f64).min(0.22);
    let mut marks = 0;
    for (i, term) in rows.iter().enumerate() {
        for (j, fit) in fits.iter().enumerate() {
            let Some(at) = fit.terms.iter().position(|t| t == term) else {
                continue;
            };
            let place = (rows.len() - i) as f64 + ((fits.len() - 1) as f64 / 2.0 - j as f64) * step;
            let k = (0..points.x.len())
                .find(|&k| points.x[k] == place)
                .unwrap_or_else(|| panic!("no point for {term} of fit {}", j + 1));
            assert_eq!(points.y[k], of(fit.estimates[at]), "{term}, fit {}", j + 1);
            let b = (0..bars.x.len()).find(|&b| bars.x[b] == place).unwrap();
            assert_eq!(
                (bars.low[b], bars.y[b]),
                (of(fit.intervals[at].0), of(fit.intervals[at].1)),
                "{term}, fit {}",
                j + 1
            );
            // What a viewer shows beside the place: the p value of the coefficient, and
            // the standard error of what is drawn, which for a ratio is exp(b) × se(b), as
            // the table of `summary(exponentiate: true)` has it (open decision #217).
            let error = if ratios {
                of(fit.estimates[at]) * fit.std_errors[at]
            } else {
                fit.std_errors[at]
            };
            for (layer, mark) in [(points, k), (bars, b)] {
                assert_eq!(
                    (said(layer, "se", mark), said(layer, "p", mark)),
                    (error, fit.p_values[at]),
                    "{term}, fit {}",
                    j + 1
                );
            }
            marks += 1;
        }
    }
    // Nothing drawn that the fits do not hold.
    assert_eq!((points.x.len(), bars.x.len()), (marks, marks));
    // The side names the terms, the last at the foot.
    let side = scene.scale("x").unwrap();
    assert_eq!(
        side.labels,
        rows.iter().rev().map(|t| t.to_string()).collect::<Vec<_>>()
    );
    assert_eq!(bars.interval, Some(Interval::Confidence(fits[0].level)));
}

#[test]
fn the_three_fits_of_the_mock_up_draw_as_designed() {
    let w = wages();
    let m1 = reg(&w, "log(wage) ~ educ + exper + exper^2", None, None);
    let m2 = reg(
        &w,
        "log(wage) ~ educ + exper + exper^2 + female + union",
        None,
        None,
    );
    let m3 = reg(
        &w,
        "log(wage) ~ educ + exper + exper^2 + female + union",
        Some("industry"),
        None,
    );
    let fits = [m1.clone(), m2.clone(), m3.clone()];
    let list = Value::List(vec![named(m1, "m1"), named(m2, "m2"), named(m3, "m3")]);
    let (plot, scene) = plotted(list.clone(), None, false);
    let rows = ["educ", "exper", "exper^2", "female", "union"];
    agrees(&scene, &plot, &fits, &rows, |x| x);
    // Thirteen estimates: three fits of three terms, two of two more.
    assert_eq!(scene.panels[0].layers[2].x.len(), 13);
    assert_eq!(scene.panels[0].layers[0].y, [0.0]);
    assert_eq!(scene.scale("y").unwrap().title, "estimate");
    assert_eq!(
        scene.caption.as_deref(),
        Some("Bars: 95% confidence intervals")
    );
    // A shape for each fit, named in the legend.
    let shapes = scene.scale("shape").unwrap();
    assert_eq!(shapes.title, "fit");
    assert_eq!(shapes.labels, ["m1", "m2", "m3"]);
    // The terms chosen and ordered; a variable of a category stands for its levels.
    let (plot, scene) = plotted(list, Some(&["union", "educ"]), false);
    agrees(&scene, &plot, &fits, &["union", "educ"], |x| x);
    let m4 = reg(&w, "log(wage) ~ educ + industry", None, None);
    let (_, scene) = plotted(
        Value::List(vec![named(fits[0].clone(), "a"), named(m4, "b")]),
        Some(&["industry"]),
        false,
    );
    assert_eq!(scene.scale("x").unwrap().labels.len(), 11);
    assert!(
        scene
            .scale("x")
            .unwrap()
            .labels
            .iter()
            .all(|l| l.starts_with("industry="))
    );
}

#[test]
fn odds_ratios_are_the_exponentials_of_the_fits_on_a_logarithmic_axis() {
    let w = wages();
    let g1 = glm(&w, "union ~ educ + exper", "logit", None);
    let g2 = glm(&w, "union ~ educ + exper + female + hours", "logit", None);
    let fits = [g1.clone(), g2.clone()];
    let list = Value::List(vec![named(g1.clone(), "g1"), named(g2, "g2")]);
    let (plot, scene) = plotted(list, None, true);
    agrees(
        &scene,
        &plot,
        &fits,
        &["educ", "exper", "female", "hours"],
        zeff_numeric::maths::exp,
    );
    // The line of no effect is at one, and the axis is logarithmic.
    assert_eq!(scene.panels[0].layers[0].y, [1.0]);
    let ratios = scene.scale("y").unwrap();
    assert_eq!(ratios.title, "odds ratio");
    assert_eq!(format!("{:?}", ratios.kind), "Log");
    // The fits are on different rows (`hours` has gaps), which the caption says as `report`
    // would under its table.
    assert_eq!(
        scene.caption.as_deref(),
        Some(
            "Bars: 95% confidence intervals. g2: 18,355 rows, against 18,390 in g1: 35 rows have NA in hours, which only g2 holds"
        )
    );
    // One fit: the same numbers on its own figure.
    let (_, scene) = plotted(named(g1.clone(), "g1"), None, true);
    let points = &scene.panels[0].layers[2];
    let wanted: Vec<f64> = (0..g1.terms.len())
        .filter(|&at| g1.terms[at] != "(intercept)")
        .map(|at| zeff_numeric::maths::exp(g1.estimates[at]))
        .collect();
    let mut drawn = points.y.clone();
    drawn.sort_by(f64::total_cmp);
    let mut sorted = wanted.clone();
    sorted.sort_by(f64::total_cmp);
    assert_eq!(drawn, sorted);
    assert_eq!(scene.panels[0].layers[0].y, [1.0]);
}

#[test]
fn the_scene_of_three_small_fits_is_as_stored() {
    let y = [2.1, 3.4, 1.9, 5.2, 4.4, 3.8, 2.7, 6.1, 5.5, 4.0, 3.1, 9.2];
    let x = [1.0, 2.2, 1.4, 3.9, 3.1, 2.4, 2.0, 4.8, 4.1, 2.9, 2.5, 7.5];
    let z = [0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 1.0, 0.0];
    let column = |values: &[f64]| Column::floats(values.iter().map(|v| Some(*v))).0;
    let table = Table::new(vec![
        ("y".to_string(), column(&y)),
        ("x".to_string(), column(&x)),
        ("z".to_string(), column(&z)),
    ])
    .unwrap();
    let list = Value::List(vec![
        named(reg(&table, "y ~ x", None, None), "a"),
        named(reg(&table, "y ~ x + z", None, None), "b"),
        named(reg(&table, "y ~ z", None, None), "c"),
    ]);
    let (_, scene) = plotted(list, None, false);
    insta::assert_snapshot!("three_small_fits", scene.json().write());
    // For the validation record: the places of the points and the bars are the fits' own
    // figures, held above, which is the engine against itself and no evidence; what is
    // entered is the stored scene.
    zeff_validation::check(
        "coef_plot",
        zeff_validation::STORED,
        "three fits of y on x and z in twelve rows",
    )
    .agreed("the scene of three fits on one axis", 1);
}

const FITS: &str = "let w = dataset(wages)
let m1 = w.reg(log(wage) ~ educ + exper)
let m2 = w.reg(log(wage) ~ educ + exper + female + union)
let g1 = w.glm(union ~ educ + exper, family: binomial)
let g2 = w.glm(union ~ educ + exper + female, family: binomial)
let p1 = w.glm(union ~ educ + exper, family: binomial, link: probit)
";

#[test]
fn every_refusal_says_what_to_write() {
    let scripts = [
        // Fits that cannot share an axis: another outcome, another scale.
        "coef_plot([m1, w.reg(wage ~ educ + exper)])\n",
        "coef_plot([m1, g1])\n",
        "coef_plot([g1, p1])\n",
        // Intervals at different levels.
        "coef_plot([m1, w.reg(log(wage) ~ educ + exper + female, level: 0.9)])\n",
        // Not a list of fits.
        "coef_plot([m1, w])\n",
        "coef_plot([w.t_test(wage, mu: 20), w.t_test(wage, mu: 25)])\n",
        "coef_plot([])\n",
        // `exponentiate:` where the coefficients are not logarithms of a ratio.
        "m1.coef_plot(exponentiate: true)\n",
        "p1.coef_plot(exponentiate: true)\n",
        "coef_plot([g1, g2, p1], exponentiate: true)\n",
        // Terms no fit holds, or not written as text; a label for a term no fit holds.
        "coef_plot([m1, m2], terms: [\"educ\", \"tenure\"])\n",
        "m1.coef_plot(terms: [\"tenure\"])\n",
        "coef_plot([m1, m2], terms: [educ])\n",
        "coef_plot([m1, m2], labels: {tenure: \"Tenure\"})\n",
    ];
    let mut all = String::new();
    for script in scripts {
        let outcome = run(&format!("{FITS}{script}"));
        assert_eq!(outcome.exit_code, 1, "{script}{}", outcome.output.stderr);
        all.push_str(&format!("> {script}{}\n", outcome.output.stderr));
    }
    insta::assert_snapshot!("coef_plot_of_several_refusals", all);
}

#[test]
fn the_plots_print_and_take_what_any_plot_takes() {
    let script = format!(
        "{FITS}coef_plot([m1, m2])
coef_plot([m1, m2], terms: [\"union\", \"educ\"], labels: {{educ: \"Years of schooling\"}})
coef_plot([g1, g2], exponentiate: true).labels(title: \"Odds of union membership\").theme(journal)
g2.coef_plot(exponentiate: true, terms: [\"female\", \"educ\"])
m2.coef_plot(terms: [\"(intercept)\", \"educ\"], labels: {{educ: \"Schooling\"}})
coef_plot([m1])
coef_plot([m1, m1])
"
    );
    let outcome = run(&script);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    insta::assert_snapshot!("coef_plot_of_several_printed", outcome.output.stdout);
    zeff_validation::check(
        "coef_plot",
        zeff_validation::STORED,
        "fits of log(wage) and of union in wages, two on one axis",
    )
    .agreed(
        "the plots as printed: two fits on one axis, terms chosen and named, odds ratios, a list of one fit and one fit twice",
        7,
    );
}

/// What `coef_plot` does at its boundaries, each asserted here with its code and a phrase of
/// its reason and entered in the validation record as an edge case; the messages in full
/// are held by the snapshot of the refusals above.
#[test]
fn the_boundaries_say_their_code_and_their_reason() {
    let edge = zeff_validation::check("coef_plot", zeff_validation::STORED, "edge cases");
    for (case, script, code, phrase) in [
        (
            "a term that no fit of the list holds",
            "coef_plot([m1, m2], terms: [\"educ\", \"tenure\"])\n",
            "Z0414",
            "`tenure` is not a term of any of these fits",
        ),
        (
            "a term that the fit does not hold",
            "m1.coef_plot(terms: [\"tenure\"])\n",
            "Z0414",
            "`tenure` is not a term of this fit",
        ),
        (
            "an empty list of fits",
            "coef_plot([])\n",
            "Z0401",
            "`coef_plot` was given an empty list of fits",
        ),
        (
            "fits of two outcomes on one axis",
            "coef_plot([m1, w.reg(wage ~ educ + exper)])\n",
            "Z0401",
            "(1) and (2) cannot share the axis of a coefficient plot: (1) explains log(wage), (2) explains wage",
        ),
        (
            "fits with intervals at two levels",
            "coef_plot([m1, w.reg(log(wage) ~ educ + exper + female, level: 0.9)])\n",
            "Z0401",
            "bars of two levels on one axis cannot be read against each other",
        ),
        (
            "`exponentiate:` of a least-squares fit",
            "m1.coef_plot(exponentiate: true)\n",
            "Z0401",
            "`exponentiate:` is for a `glm` fit with a logit link",
        ),
    ] {
        let outcome = run(&format!("{FITS}{script}"));
        let stderr = &outcome.output.stderr;
        assert_eq!(outcome.exit_code, 1, "{script}{stderr}");
        assert!(
            stderr.contains(&format!("error[{code}]")),
            "{script}{stderr}"
        );
        assert!(stderr.contains(phrase), "{script}{stderr}");
        edge.edge(case, &format!("refused, {code}: {phrase}"));
    }
    // A list of one fit is drawn: the plot of that fit, with its place on the axis.
    let outcome = run(&format!("{FITS}coef_plot([m1])\n"));
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let stdout = &outcome.output.stdout;
    assert!(
        stdout.contains("      3   points      m1         2   size 4.5, shape by fit, alpha 1\n"),
        "{stdout}"
    );
    edge.edge(
        "a list of one fit",
        "drawn: two points for its two terms beside the intercept",
    );
}
