//! `fit.residual_plot(kind:, bins:, type:)` against R (catalogue row 624; open decision #218;
//! release 0.10.0, step 34), on the cases of `tests/reference/r/residual_plot.json`: the
//! fitted values, the residuals and the standardized residuals of `rstandard`, the quantiles
//! and the line of the normal Q–Q plot, and the binned residuals of a 0/1 outcome by the rule
//! of `arm::binnedplot`, with and without weights. Then the plots held to those numbers, mark
//! for mark; a row of leverage one; and every refusal, through the engine.

use serde_json::Value as Json;
use std::rc::Rc;
use zeff_columns::{Column, Table};
use zeff_core::runtime::{Args, CallContext, Fail, Files, Randomness};
use zeff_core::value::{Fit, Frame, Mark, Plot, Value};
use zeff_diagnostics::{Diagnostic, Source, Sources, Span};
use zeff_plot::residuals::{MOST_DRAWN, PANELS, Parts, binned, parts, usual_bins};
use zeff_plot::scene::Scene;
use zeff_results::likelihood::ResidualKind;
use zeff_testkit::{formula, root, run, terms};

struct NoFiles;

impl Files for NoFiles {
    fn read(&self, _: &str, _: Span, _: &str) -> Result<Vec<u8>, Fail> {
        unreachable!("no file is read")
    }
}

/// A body called with `values`, in a context of its own.
fn call(body: zeff_core::runtime::Body, values: Vec<Option<Value>>) -> Result<Value, String> {
    let script = "let p = m.residual_plot(kind: all, bins: 20, type: deviance)\n";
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

/// `fit.residual_plot(kind:, bins:, type:)` through its body, and its scene.
fn plotted(
    fit: &Rc<Fit>,
    kind: Option<&str>,
    bins: Option<i64>,
    residual: Option<&str>,
) -> (Plot, Scene) {
    let word = |w: Option<&str>| w.map(|w| Value::Word(w.to_string()));
    let plot = match call(
        zeff_plot::residuals::residual_plot,
        vec![
            Some(Value::Fit(Rc::clone(fit))),
            word(kind),
            bins.map(Value::Int),
            word(residual),
        ],
    ) {
        Ok(Value::Plot(plot)) => (*plot).clone(),
        Ok(other) => panic!("not a plot: {other:?}"),
        Err(e) => panic!("{e}"),
    };
    let scene = zeff_plot::scene(&plot);
    (plot, scene)
}

/// The parts of a fit as the plots draw them, a value for each observation: under frequency
/// weights a row as many times as it stands for observations, which is what R has on the
/// rows written out.
fn drawn_parts(fit: &Fit, kind: Option<ResidualKind>) -> Parts {
    let mut found = parts(fit, kind).unwrap();
    found.fitted = found.written_out(&found.fitted);
    found.residual = found.written_out(&found.residual);
    found.standardized = found.written_out(&found.standardized);
    found
}

/// The shipped frame a case of the reference is on.
fn shipped(case: &Json) -> Table {
    let name = case["frame"].as_str().unwrap();
    zeff_datasets::table(name).unwrap_or_else(|| panic!("the shipped {name}"))
}

fn reference() -> Json {
    let path = root().join("tests/reference/r/residual_plot.json");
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

/// The rows R wrote, counted from nought.
fn rows(case: &Json) -> Vec<usize> {
    case["at"]
        .as_array()
        .unwrap()
        .iter()
        .map(|at| at.as_u64().unwrap() as usize - 1)
        .collect()
}

/// The reference of this file: R's `rstandard`, `qqnorm` and the rule of `arm::binnedplot`.
const REFERENCE: &str = "r/residual_plot.json";

/// The check of a case of the reference in the validation record: `residual_plot` on the
/// case's data, the shipped frame, and how many of its first rows where the case takes a
/// part of it.
fn check_of(case: &Json) -> zeff_validation::Check {
    let frame = case["frame"].as_str().unwrap();
    let data = match case["first_rows"].as_u64().unwrap_or(0) {
        0 => frame.to_string(),
        first => format!("{frame}, first {first} rows"),
    };
    zeff_validation::check("residual_plot", REFERENCE, &data)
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

/// The Q–Q plot of `standardized` against R's: the quantiles of the normal at the plotting
/// positions and the sorted values at the ranks R wrote, the line through the quartiles, and
/// the band about it.
fn qq_agrees(
    check: &zeff_validation::Check,
    scene: &Scene,
    standardized: &[f64],
    wanted: &Json,
    tolerance: f64,
    what: &str,
) -> f64 {
    let layers = &scene.panels[0].layers;
    assert_eq!(
        layers.iter().map(|l| l.mark).collect::<Vec<_>>(),
        [Mark::Ribbon, Mark::Points, Mark::Lines],
        "{what}"
    );
    let (band, points, line) = (&layers[0], &layers[1], &layers[2]);
    assert_eq!(points.x.len(), standardized.len(), "{what}");
    // The points in the order of their height: the ranks.
    let mut order: Vec<usize> = (0..points.x.len()).collect();
    order.sort_by(|a, b| {
        points.y[*a]
            .total_cmp(&points.y[*b])
            .then(points.x[*a].total_cmp(&points.x[*b]))
    });
    let theoretical: Vec<f64> = order.iter().map(|i| points.x[*i]).collect();
    let sample: Vec<f64> = order.iter().map(|i| points.y[*i]).collect();
    let mut sorted = standardized.to_vec();
    sorted.sort_by(f64::total_cmp);
    assert_eq!(
        sample, sorted,
        "{what}: the points are the standardized residuals"
    );
    let at = rows(wanted);
    let part = |of: &str| format!("{what}: Q–Q plot, {of}");
    let mut far = all_close(
        check,
        &theoretical,
        &at,
        &wanted["theoretical"],
        1e-12,
        &part("the normal quantile"),
    );
    far = far.max(all_close(
        check,
        &sample,
        &at,
        &wanted["sample"],
        tolerance,
        &part("the sorted standardized residual"),
    ));
    // The line, from its two ends.
    assert_eq!(line.x.len(), 2, "{what}");
    let slope = (line.y[1] - line.y[0]) / (line.x[1] - line.x[0]);
    let intercept = line.y[0] - slope * line.x[0];
    far = far.max(close(
        check,
        slope,
        number(&wanted["slope"]),
        tolerance,
        &part("the slope of the line"),
    ));
    far = far.max(close(
        check,
        intercept,
        number(&wanted["intercept"]),
        tolerance.max(1e-9),
        &part("the intercept of the line"),
    ));
    // The band: at the quantiles in rising order, its lower and upper limits.
    assert_eq!(
        band.x, theoretical,
        "{what}: the band stands at the quantiles"
    );
    far = far.max(all_close(
        check,
        &band.low,
        &at,
        &wanted["lower"],
        tolerance,
        &part("the lower limit of the band"),
    ));
    far = far.max(all_close(
        check,
        &band.y,
        &at,
        &wanted["upper"],
        tolerance,
        &part("the upper limit of the band"),
    ));
    assert_eq!(
        scene.scale("x").unwrap().title,
        "quantiles of the standard normal"
    );
    far
}

#[test]
fn least_squares_agrees_with_rstandard_and_qqnorm() {
    let reference = reference();
    let mut worst: f64 = 0.0;
    for (name, case) in reference["cases"]["least_squares"].as_object().unwrap() {
        let weights = case["weights"].as_str().filter(|w| !w.is_empty());
        let weight_type = case["weight_type"].as_str().unwrap();
        let fit = reg(
            &shipped(case),
            case["formula"].as_str().unwrap(),
            case["fe"].as_str().filter(|fe| !fe.is_empty()),
            weights.map(|w| (w, weight_type)),
        );
        let found: Parts = drawn_parts(&fit, None);
        // Entered in the validation record as evidence for `residual_plot` on the case's data.
        let check = &check_of(case);
        let name = &format!("least squares, {name}");
        assert_eq!(found.copies.is_some(), weight_type == "frequency", "{name}");
        check.same(
            &format!("{name}: observations"),
            &(found.fitted.len() as u64),
            &case["n"].as_u64().unwrap(),
        );
        assert!(found.binary.is_none());
        let at = rows(case);
        let root: Vec<f64> = found.standardized.iter().map(|s| s.abs().sqrt()).collect();
        for (values, key, of, tolerance) in [
            (&found.fitted, "fitted", "fitted value", 1e-10),
            (&found.residual, "residual", "residual", 1e-8),
            (
                &found.standardized,
                "standardized",
                "standardized residual",
                1e-8,
            ),
            (&root, "root", "root of the standardized residual", 1e-8),
        ] {
            worst = worst.max(all_close(
                check,
                values,
                &at,
                &case[key],
                tolerance,
                &format!("{name}: {of}"),
            ));
        }
        let squares: f64 = found.standardized.iter().map(|s| s * s).sum();
        let largest = found
            .standardized
            .iter()
            .fold(0.0f64, |m, s| m.max(s.abs()));
        worst = worst.max(close(
            check,
            squares,
            number(&case["sum_of_squares"]),
            1e-10,
            &format!("{name}: sum of the squared standardized residuals"),
        ));
        worst = worst.max(close(
            check,
            largest,
            number(&case["largest"]),
            1e-10,
            &format!("{name}: largest standardized residual"),
        ));

        // The plots draw those numbers. Residuals against fitted, with the line at nought.
        let (_, scene) = plotted(&fit, Some("fitted"), None, None);
        let layers = &scene.panels[0].layers;
        assert_eq!(
            layers.iter().map(|l| l.mark).collect::<Vec<_>>(),
            [Mark::Points, Mark::Hline]
        );
        assert_eq!(
            (&layers[0].x, &layers[0].y),
            (&found.fitted, &found.residual)
        );
        assert_eq!(layers[1].y, [0.0]);
        assert_eq!(scene.scale("x").unwrap().title, "fitted values");
        assert_eq!(scene.scale("y").unwrap().title, "residuals");
        // Scale–location.
        let (_, scene) = plotted(&fit, Some("scale_location"), None, None);
        let layers = &scene.panels[0].layers;
        assert_eq!(layers.len(), 1);
        assert_eq!((&layers[0].x, &layers[0].y), (&found.fitted, &root));
        assert_eq!(scene.scale("y").unwrap().title, "√|standardized residuals|");
        // The normal Q–Q plot.
        let (_, scene) = plotted(&fit, Some("qq"), None, None);
        worst = worst.max(qq_agrees(
            check,
            &scene,
            &found.standardized,
            &case["qq"],
            1e-8,
            name,
        ));
        assert_eq!(scene.scale("y").unwrap().title, "standardized residuals");
        // The three together: a panel each, on its own axes, with the same marks.
        let (_, scene) = plotted(&fit, None, None, None);
        assert_eq!(scene.panels.len(), 3);
        let strips: Vec<&str> = scene
            .panels
            .iter()
            .map(|p| p.strip.as_deref().unwrap())
            .collect();
        assert_eq!(strips, PANELS);
        assert!(scene.panels.iter().all(|p| p.x.is_some() && p.y.is_some()));
        let n = found.fitted.len();
        let marks = |panel: usize, mark: Mark| {
            scene.panels[panel]
                .layers
                .iter()
                .find(|l| l.mark == mark && !l.x.is_empty())
        };
        let first = marks(0, Mark::Points).unwrap();
        assert_eq!((&first.x, &first.y), (&found.fitted, &found.residual));
        assert_eq!(marks(0, Mark::Lines).unwrap().y, [0.0, 0.0]);
        assert!(marks(0, Mark::Ribbon).is_none() && marks(2, Mark::Ribbon).is_none());
        let second = marks(1, Mark::Points).unwrap();
        assert_eq!(second.y, found.standardized);
        let (line, band) = (
            marks(1, Mark::Lines).unwrap(),
            marks(1, Mark::Ribbon).unwrap(),
        );
        assert_eq!((second.x.len(), line.x.len(), band.x.len()), (n, 2, n));
        let slope = (line.y[1] - line.y[0]) / (line.x[1] - line.x[0]);
        close(
            check,
            slope,
            number(&case["qq"]["slope"]),
            1e-8,
            &format!("{name}: the three panels, the slope of the Q–Q line"),
        );
        // The band of the panel is that of the plot alone.
        let alone = plotted(&fit, Some("qq"), None, None).1;
        assert_eq!(
            (&band.low, &band.y),
            (&alone.panels[0].layers[0].low, &alone.panels[0].layers[0].y)
        );
        let third = marks(2, Mark::Points).unwrap();
        assert_eq!((&third.x, &third.y), (&found.fitted, &root));
        assert!(marks(2, Mark::Lines).is_none());
        // The histogram counts every row once.
        let (_, scene) = plotted(&fit, Some("histogram"), Some(30), None);
        let bars = &scene.panels[0].layers[0];
        assert_eq!(bars.x.len(), 30);
        assert_eq!(bars.y.iter().sum::<f64>(), n as f64);
        assert_eq!(scene.scale("x").unwrap().title, "residuals");
    }
    println!("least squares: the largest relative difference from R is {worst:e}");
    assert!(worst < 1e-8);
}

/// The bins of a fit against R's.
fn bins_agree(
    check: &zeff_validation::Check,
    found: &[zeff_plot::residuals::Bin],
    wanted: &Json,
    tolerance: f64,
    what: &str,
) -> f64 {
    check.same(
        &format!("{what}: the number of bins"),
        &(found.len() as u64),
        &wanted["bins"].as_u64().unwrap(),
    );
    let mut far: f64 = 0.0;
    let at: Vec<usize> = (0..found.len()).collect();
    let of = |f: fn(&zeff_plot::residuals::Bin) -> f64| found.iter().map(f).collect::<Vec<f64>>();
    far = far.max(all_close(
        check,
        &of(|b| b.n),
        &at,
        &wanted["n"],
        1e-9,
        &format!("{what}: count of the bin"),
    ));
    far = far.max(all_close(
        check,
        &of(|b| b.fitted),
        &at,
        &wanted["fitted"],
        tolerance,
        &format!("{what}: mean fitted probability of the bin"),
    ));
    // A mean residual is a small difference of numbers near a half: held to the size of a
    // residual, not to its own. Where it also agrees relatively it is entered in the
    // validation record; one too near nought for that is asserted at the size of a residual
    // alone and left out, since its relative deviation would measure how near nought the
    // mean is and not the engine.
    for (bin_number, ((bin, r), se)) in found
        .iter()
        .zip(numbers(&wanted["residual"]))
        .zip(numbers(&wanted["two_se"]))
        .enumerate()
    {
        let bin_number = bin_number + 1;
        assert!(
            (bin.residual - r).abs() <= tolerance,
            "{what}: {} against {r}",
            bin.residual
        );
        if (bin.residual - r).abs() <= tolerance * r.abs() {
            check.close(
                &format!("{what}: mean residual of bin {bin_number}"),
                bin.residual,
                r,
                tolerance,
                0.0,
            );
        }
        far = far.max((bin.residual - r).abs());
        far = far.max(close(
            check,
            bin.two_se,
            se,
            tolerance,
            &format!("{what}: two standard errors of bin {bin_number}"),
        ));
    }
    far
}

#[test]
fn a_binary_model_agrees_with_r_in_every_kind_of_residual_and_in_its_bins() {
    let reference = reference();
    let mut worst: f64 = 0.0;
    for (name, case) in reference["cases"]["binary"].as_object().unwrap() {
        let weights = case["weights"].as_str().filter(|w| !w.is_empty());
        let weight_type = case["weight_type"].as_str().unwrap();
        let table = match case["first_rows"].as_u64().unwrap() {
            0 => shipped(case),
            first => shipped(case).head(first as usize),
        };
        let fit = glm(
            &table,
            case["formula"].as_str().unwrap(),
            case["link"].as_str().unwrap(),
            weights.map(|w| (w, weight_type)),
        );
        let deviance = parts(&fit, None).unwrap();
        let (probability, response) = deviance.binary.clone().expect("a binary model");
        let count = deviance.count.clone();
        let total: f64 = count.iter().sum();
        // Entered in the validation record as evidence for `residual_plot` on the case's data.
        let check = &check_of(case);
        let given = (!["logit", "small", "staff"].contains(&name.as_str()))
            .then_some(case["binned"]["asked"].as_u64().unwrap() as i64);
        let name = &format!("binary, {name}");
        close(
            check,
            total,
            case["n"].as_u64().unwrap() as f64,
            1e-9,
            &format!("{name}: what the rows count"),
        );
        // The bins: as many as R made, each with its count, its two means and its band.
        let asked = case["binned"]["asked"].as_u64().unwrap() as usize;
        let found = binned(&probability, &response, &count, asked);
        worst = worst.max(bins_agree(check, &found, &case["binned"], 1e-8, name));
        let unique = case["binned"]["unique_ends"].as_bool().unwrap();
        check.same(
            &format!("{name}: whether every bin asked for was made"),
            &(found.len() == asked),
            &unique,
        );
        // The plot draws them: the band about nought, the line, the points.
        if given.is_none() {
            check.same(
                &format!("{name}: the usual number of bins"),
                &usual_bins(total),
                &asked,
            );
        }
        let (_, scene) = plotted(&fit, Some("binned"), given, None);
        let layers = &scene.panels[0].layers;
        assert_eq!(
            layers.iter().map(|l| l.mark).collect::<Vec<_>>(),
            [Mark::Ribbon, Mark::Hline, Mark::Points],
            "{name}"
        );
        let fitted: Vec<f64> = found.iter().map(|b| b.fitted).collect();
        let residual: Vec<f64> = found.iter().map(|b| b.residual).collect();
        let band: Vec<f64> = found.iter().map(|b| b.two_se).collect();
        assert_eq!((&layers[2].x, &layers[2].y), (&fitted, &residual), "{name}");
        assert_eq!((&layers[0].x, &layers[0].y), (&fitted, &band), "{name}");
        assert_eq!(
            layers[0].low,
            band.iter().map(|b| -b).collect::<Vec<_>>(),
            "{name}"
        );
        assert_eq!(layers[1].y, [0.0]);
        assert_eq!(
            scene.scale("x").unwrap().title,
            "mean fitted probability of the bin"
        );
        assert_eq!(scene.scale("y").unwrap().title, "mean residual of the bin");
        // Row by row: the linear predictor, the probability, and the four kinds of residual;
        // under frequency weights, observation by observation of the rows written out.
        let shown = drawn_parts(&fit, None);
        let probability = deviance.written_out(&probability);
        let at = rows(case);
        check.same(
            &format!("{name}: observations"),
            &(shown.fitted.len() as u64),
            &case["n"].as_u64().unwrap(),
        );
        worst = worst.max(all_close(
            check,
            &shown.fitted,
            &at,
            &case["fitted"],
            1e-8,
            &format!("{name}: linear predictor"),
        ));
        worst = worst.max(all_close(
            check,
            &probability,
            &at,
            &case["probability"],
            1e-8,
            &format!("{name}: fitted probability"),
        ));
        for (word, kind) in [
            ("deviance", ResidualKind::Deviance),
            ("pearson", ResidualKind::Pearson),
            ("response", ResidualKind::Response),
            ("working", ResidualKind::Working),
        ] {
            let found = drawn_parts(&fit, Some(kind));
            let what = format!("{name}, {word}");
            worst = worst.max(all_close(
                check,
                &found.residual,
                &at,
                &case[word],
                1e-8,
                &format!("{what} residual"),
            ));
            // The plot of that kind draws it against the linear predictor.
            let (_, scene) = plotted(&fit, Some("fitted"), None, Some(word));
            let points = &scene.panels[0].layers[0];
            assert_eq!(
                (&points.x, &points.y),
                (&found.fitted, &found.residual),
                "{what}"
            );
            assert_eq!(scene.scale("x").unwrap().title, "linear predictor");
            let title = &scene.scale("y").unwrap().title;
            assert!(title.to_lowercase().starts_with(word) && title.ends_with(" residuals"));
            // The standardized residuals of the two kinds R has, and their Q–Q plots.
            let key = format!("standardized_{word}");
            if case.get(&key).is_some() {
                worst = worst.max(all_close(
                    check,
                    &found.standardized,
                    &at,
                    &case[&key],
                    1e-8,
                    &format!("{what} residual, standardized"),
                ));
                let (_, scene) = plotted(&fit, Some("qq"), None, Some(word));
                let qq = &case[format!("qq_{word}")];
                worst = worst.max(qq_agrees(
                    check,
                    &scene,
                    &found.standardized,
                    qq,
                    1e-8,
                    &what,
                ));
            }
        }
        // Without `type:`, the deviance residuals.
        let (_, scene) = plotted(&fit, Some("fitted"), None, None);
        assert_eq!(scene.panels[0].layers[0].y, shown.residual, "{name}");
        assert_eq!(scene.scale("y").unwrap().title, "deviance residuals");
    }
    println!("binary models: the largest difference from R is {worst:e}");
    assert!(worst < 1e-8);
}

#[test]
fn a_row_of_leverage_one_is_left_out_of_what_it_has_no_number_for() {
    // The last row alone has `only` at one, so the fit passes through it: its leverage is
    // one and it has no standardized residual. R says `NaN` there, and leaves the point out.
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
    let found = parts(&fit, None).unwrap();
    assert!(found.standardized[9].is_nan());
    assert!(found.standardized[..9].iter().all(|s| s.is_finite()));
    // Its residual is drawn against its fitted value; the plots of the standardized
    // residuals draw the nine others.
    let marks = |kind: Option<&str>| {
        let scene = plotted(&fit, kind, None, None).1;
        let points = scene.panels[0]
            .layers
            .iter()
            .find(|l| l.mark == Mark::Points)
            .unwrap();
        points.x.len()
    };
    assert_eq!(marks(Some("fitted")), 10);
    assert_eq!(marks(Some("qq")), 9);
    assert_eq!(marks(Some("scale_location")), 9);
    assert_eq!(marks(None), 9);
    zeff_validation::check("residual_plot", REFERENCE, "edge cases").edge(
        "ten rows of which the last has leverage one (alone at one in an indicator)",
        "its standardized residual is missing: kind: fitted draws all ten rows, and the plots of the standardized residuals the other nine",
    );
}

#[test]
fn the_scenes_of_a_small_fit_are_as_stored() {
    // Twelve rows, small enough to read: the three panels of a regression, and the binned
    // residuals of a model of a 0/1 outcome in three bins.
    let y = [2.1, 3.4, 1.9, 5.2, 4.4, 3.8, 2.7, 6.1, 5.5, 4.0, 3.1, 2.2];
    let x = [1.0, 2.2, 1.4, 3.9, 3.1, 2.4, 2.0, 4.8, 4.1, 2.9, 2.5, 1.1];
    let d = [0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 1.0, 0.0];
    let column = |values: &[f64]| Column::floats(values.iter().map(|v| Some(*v))).0;
    let table = Table::new(vec![
        ("y".to_string(), column(&y)),
        ("x".to_string(), column(&x)),
        ("d".to_string(), column(&d)),
    ])
    .unwrap();
    let (_, scene) = plotted(&reg(&table, "y ~ x", None, None), None, None, None);
    insta::assert_snapshot!("three_panels_of_twelve_rows", scene.json().write());
    let (_, scene) = plotted(
        &glm(&table, "d ~ x", "logit", None),
        Some("binned"),
        Some(3),
        None,
    );
    insta::assert_snapshot!("three_bins_of_twelve_rows", scene.json().write());
}

#[test]
fn a_fit_that_stands_for_too_many_observations_is_told_so() {
    // Twelve rows, one of which stands for six million observations: the bins take any
    // number, and the plots that draw each observation say why they do not.
    let y = [0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 1.0, 0.0];
    let x = [1.0, 2.2, 1.4, 3.9, 3.1, 2.4, 2.0, 4.8, 4.1, 2.9, 2.5, 1.1];
    let mut w = [1.0; 12];
    w[3] = (MOST_DRAWN + 1_000_000) as f64;
    let column = |values: &[f64]| Column::floats(values.iter().map(|v| Some(*v))).0;
    let table = Table::new(vec![
        ("y".to_string(), column(&y)),
        ("x".to_string(), column(&x)),
        ("w".to_string(), column(&w)),
    ])
    .unwrap();
    let fit = glm(&table, "y ~ x", "logit", Some(("w", "frequency")));
    let (_, scene) = plotted(&fit, Some("binned"), Some(3), None);
    assert!(!scene.panels[0].layers[2].x.is_empty());
    let refused = call(
        zeff_plot::residuals::residual_plot,
        vec![Some(Value::Fit(Rc::clone(&fit))), None, None, None],
    )
    .unwrap_err();
    insta::assert_snapshot!("too_many_observations", refused);
    zeff_validation::check("residual_plot", REFERENCE, "edge cases").edge(
        "a row whose frequency weight stands for six million observations",
        "kind: binned is drawn; the three panels, which draw each observation, are refused",
    );
    // A weight of three is three points.
    w[3] = 3.0;
    let table = Table::new(vec![
        ("y".to_string(), column(&y)),
        ("x".to_string(), column(&x)),
        ("w".to_string(), column(&w)),
    ])
    .unwrap();
    let fit = glm(&table, "y ~ x", "logit", Some(("w", "frequency")));
    let (_, scene) = plotted(&fit, Some("fitted"), None, None);
    assert_eq!(scene.panels[0].layers[0].x.len(), 14);
}

#[test]
fn every_refusal_says_what_to_write() {
    let scripts = [
        // Not a fit.
        "dataset(wages).residual_plot()\n",
        "dataset(wages).summary(wage).residual_plot()\n",
        // A fit by instrumental variables: its standardized residuals have no reference yet.
        "dataset(wages).ivreg(log(wage) ~ educ + exper, instruments: educ ~ age).residual_plot()\n",
        // Bins: too few, and for a plot that has none.
        "dataset(wages).reg(wage ~ educ).residual_plot(kind: histogram, bins: 1)\n",
        "dataset(wages).reg(wage ~ educ).residual_plot(kind: qq, bins: 20)\n",
        "dataset(wages).reg(wage ~ educ).residual_plot(bins: 20)\n",
        // The binned residuals of a model that is not of a 0/1 outcome, and more bins than rows.
        "dataset(wages).reg(wage ~ educ).residual_plot(kind: binned)\n",
        "dataset(wages).head(30).glm(union ~ educ, family: binomial).residual_plot(kind: binned, bins: 40)\n",
        // A fit whose every residual is nought: nothing to standardize.
        "let d = frame(x = [1.0, 2.0, 3.0, 4.0], y = [0.0, 0.0, 0.0, 0.0])\nd.reg(y ~ x).residual_plot()\n",
        "let d = frame(x = [1.0, 2.0, 3.0, 4.0], y = [0.0, 0.0, 0.0, 0.0])\nd.reg(y ~ x).residual_plot(kind: qq)\n",
        "let d = frame(x = [1.0, 2.0, 3.0, 4.0], y = [0.0, 0.0, 0.0, 0.0])\nd.reg(y ~ x).residual_plot(kind: scale_location)\n",
        // Several fixed effects: the leverage of the full design waits for release 1.1.
        "dataset(wages).reg(log(wage) ~ educ, fe: industry + year).residual_plot()\n",
        "dataset(wages).reg(log(wage) ~ educ, fe: industry + year).residual_plot(kind: qq)\n",
        // A kind of residual a regression by least squares does not have.
        "dataset(wages).reg(wage ~ educ).residual_plot(type: pearson)\n",
        // Words that are no kind.
        "dataset(wages).reg(wage ~ educ).residual_plot(kind: leverage)\n",
        "dataset(wages).glm(union ~ educ, family: binomial).residual_plot(type: student)\n",
    ];
    let mut all = String::new();
    for script in scripts {
        let outcome = run(script);
        assert_eq!(outcome.exit_code, 1, "{script}{}", outcome.output.stderr);
        all.push_str(&format!("> {script}{}\n", outcome.output.stderr));
    }
    insta::assert_snapshot!("residual_plot_refusals", all);
    // The boundaries among these, entered in the validation record as refused (the words of
    // each refusal are those the snapshot holds): one bin, more bins than rows, a fit whose
    // every residual is nought, and several fixed effects.
    let edges = zeff_validation::check("residual_plot", REFERENCE, "edge cases");
    for boundary in [3, 7, 8, 9, 10, 11, 12] {
        edges.edge(scripts[boundary].trim(), "refused");
    }
}

#[test]
fn the_edge_case_datasets_draw_or_say_why_not() {
    // The testing handbook's edge-case datasets on which a model can be fitted, and fits at
    // the edge: an exact fit, whose residuals are rounding error, so that it has no
    // standardized residual and the plots of them say so (open decision #375), while the
    // residuals themselves are drawn; residuals that are exactly nought, drawn as they are; an outcome
    // without variation; a regressor of extreme values, with fitted probabilities at 0 and
    // 1; magnitudes of a thousand million; and a fit with as many regressors as rows, which
    // `reg` refuses before there is anything to plot.
    let scripts = [
        "let d = frame(x = [1.0, 2.0, 3.0, 4.0, 5.0], y = [3.0, 5.0, 7.0, 9.0, 11.0])\nd.reg(y ~ x).residual_plot()\n",
        "let d = frame(x = [1.0, 2.0, 3.0, 4.0, 5.0], y = [3.0, 5.0, 7.0, 9.0, 11.0])\nd.reg(y ~ x).residual_plot(kind: fitted)\nd.reg(y ~ x).residual_plot(kind: histogram)\n",
        "let d = frame(x = [1.0, 2.0, 3.0, 4.0], y = [0.0, 0.0, 0.0, 0.0])\nd.reg(y ~ x).residual_plot(kind: fitted)\nd.reg(y ~ x).residual_plot(kind: histogram)\n",
        "import(\"data/zero_variance.csv\").reg(constant ~ big_constant).residual_plot(kind: fitted)\n",
        "let e = import(\"data/extreme_regressor.csv\").glm(y ~ x + z, family: binomial)\ne.residual_plot(kind: binned)\ne.residual_plot(kind: qq)\ne.residual_plot(type: working)\n",
        "import(\"data/magnitudes.csv\").reg(offset ~ wide).residual_plot(kind: scale_location)\n",
        // Several fixed effects: the residuals themselves are drawn.
        "let a = dataset(wages).reg(log(wage) ~ educ, fe: industry + year)\na.residual_plot(kind: fitted)\na.residual_plot(kind: histogram, bins: 30)\n",
        "frame(x = [1.0, 2.0], y = [1.0, 3.0]).reg(y ~ x).residual_plot()\n",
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
    insta::assert_snapshot!("residual_plot_edge_cases", all);
    // The fit that is essentially perfect, kind by kind: the three plots of standardized
    // residuals are refused with the reason, and the two of the residuals are drawn.
    let exact = "let d = frame(x = [1.0, 2.0, 3.0, 4.0, 5.0], y = [3.0, 5.0, 7.0, 9.0, 11.0])\nd.reg(y ~ x).residual_plot";
    for kind in ["()", "(kind: all)", "(kind: qq)", "(kind: scale_location)"] {
        let outcome = run(&format!("{exact}{kind}\n"));
        assert_eq!(outcome.exit_code, 1, "{kind}: {}", outcome.output.stderr);
        assert!(
            outcome.output.stderr.contains(
                "error[Z0401]: no row of this fit has a standardized residual: the fit is essentially perfect, so its residuals are rounding and nothing more"
            ),
            "{kind}: {}",
            outcome.output.stderr
        );
        assert!(
            outcome
                .output
                .stderr
                .contains("`kind: fitted` draws the residuals as they are"),
            "{kind}: {}",
            outcome.output.stderr
        );
    }
    for kind in ["(kind: fitted)", "(kind: histogram)"] {
        let outcome = run(&format!("{exact}{kind}\n"));
        assert_eq!(outcome.exit_code, 0, "{kind}: {}", outcome.output.stderr);
        assert!(outcome.output.stdout.starts_with("plot: "), "{kind}");
    }
    let edges = zeff_validation::check("residual_plot", REFERENCE, "edge cases");
    edges.edge(
        "y = 1 + 2 x fitted on x, a fit that is essentially perfect: `residual_plot()`, `kind: qq` and `kind: scale_location`",
        "refused, Z0401: its residuals are rounding and nothing more, so no row has a standardized residual",
    );
    edges.edge(
        "the same fit, `kind: fitted` and `kind: histogram`",
        "drawn, the residuals as they are",
    );
}

#[test]
fn the_plot_prints_exports_and_takes_what_any_plot_takes() {
    // `type: response` is the one kind a regression by least squares has, and may be said.
    let script = "let m = dataset(wages).head(200).reg(log(wage) ~ educ + exper)
m.residual_plot()
m.residual_plot(kind: fitted, type: response)
m.residual_plot(kind: scale_location).labels(title: \"Spread along the fit\").theme(journal)
let g = dataset(wages).head(200).glm(union ~ educ + exper, family: binomial, link: probit)
g.residual_plot(kind: binned)
g.residual_plot(kind: binned, bins: 5)
g.residual_plot(kind: histogram, type: working)
g.residual_plot(type: pearson)
";
    let outcome = run(script);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    insta::assert_snapshot!("residual_plot_printed", outcome.output.stdout);
}
