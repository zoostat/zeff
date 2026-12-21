//! `fit.influence()` and `fit.influence_plot()` on fits of `reg` built here (catalogue rows
//! 247 and 630; release 0.10.0, step 49a2): what the measures and the plot promise at the
//! edges, held by this package's own tests. The plots of real fits against R, with the fits
//! of `glm`, are tested through the engine (`crates/zeff-engine/tests/influence_plot.rs`);
//! the weekly mutation run tests this package's code against this package's tests, and left
//! standing what those alone held.

use std::rc::Rc;
use zeff_columns::{Column, Table};
use zeff_core::runtime::{Args, Body, CallContext, Fail, Files, Randomness};
use zeff_core::value::{Fit, Frame, Mark, Plot, Value};
use zeff_diagnostics::{Diagnostic, Source, Sources, Span};
use zeff_plot::scene::Scene;
use zeff_regress::diagnostics::measures;
use zeff_regress::influence_plot::{influence_of, influence_plot};
use zeff_testkit::{formula, run, terms};

struct NoFiles;

impl Files for NoFiles {
    fn read(&self, _: &str, _: Span, _: &str) -> Result<Vec<u8>, Fail> {
        unreachable!("no file is read")
    }
}

/// A body called with `values`, in a context of its own; a refusal as it is printed.
fn call(body: Body, values: Vec<Option<Value>>) -> Result<Value, String> {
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

/// `reg` through its body: data, formula, fe, se, cluster, weights, weight_type, level.
fn reg(table: &Table, text: &str, fe: Option<&str>) -> Rc<Fit> {
    match call(
        zeff_regress::reg::reg,
        vec![
            Some(Value::Frame(Frame::new(table.clone()))),
            Some(Value::Formula(formula(text))),
            fe.map(|fe| Value::Terms(terms(fe))),
            None,
            None,
            None,
            None,
            Some(Value::Float(0.95)),
        ],
    ) {
        Ok(Value::Fit(fit)) => fit,
        Ok(other) => panic!("not a fit: {other:?}"),
        Err(e) => panic!("{e}"),
    }
}

/// `fit.influence_plot()` through its body, and its scene.
fn plotted(fit: &Rc<Fit>) -> (Plot, Scene) {
    let plot = match call(influence_plot, vec![Some(Value::Fit(Rc::clone(fit)))]) {
        Ok(Value::Plot(plot)) => (*plot).clone(),
        Ok(other) => panic!("not a plot: {other:?}"),
        Err(e) => panic!("{e}"),
    };
    let scene = zeff_plot::scene(&plot);
    (plot, scene)
}

fn floats(values: &[f64]) -> Column {
    Column::floats(values.iter().map(|v| Some(*v))).0
}

fn table(columns: Vec<(&str, Column)>) -> Table {
    Table::new(
        columns
            .into_iter()
            .map(|(name, column)| (name.to_string(), column))
            .collect(),
    )
    .unwrap()
}

/// Ten rows of which the last alone has `only` at one, so that the fit passes through it.
fn with_a_row_alone() -> Table {
    table(vec![
        (
            "y",
            floats(&[2.1, 3.4, 1.9, 5.2, 4.4, 3.8, 2.7, 6.1, 5.5, 9.0]),
        ),
        (
            "x",
            floats(&[1.0, 2.2, 1.4, 3.9, 3.1, 2.4, 2.0, 4.8, 4.1, 2.9]),
        ),
        (
            "only",
            floats(&[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0]),
        ),
    ])
}

/// A row the fit passes through has a leverage of one, which the arithmetic leaves a few
/// rounding units short, and neither a distance nor a studentized residual: from 0.4.0 to
/// 0.9.0 it was given a huge distance and a residual made of rounding. The other rows are
/// R's: `hatvalues`, `cooks.distance` and `rstudent` of `lm(y ~ x + only)` in R 4.6.0, where
/// the tenth row has a leverage of 1 and `NaN` for the other two.
#[test]
fn a_row_the_fit_passes_through_has_a_leverage_of_one_and_no_other_measure() {
    let fit = reg(&with_a_row_alone(), "y ~ x + only", None);
    let measured = measures(&fit);
    assert_eq!(measured.len(), 10);
    let (h, cooks, studentized) = measured[9];
    assert!((1.0 - h).abs() <= 10.0 * f64::EPSILON, "{h:e}");
    assert!(
        cooks.is_nan() && studentized.is_nan(),
        "{cooks:e} {studentized:e}"
    );
    for (row, (got, want)) in measured[..9].iter().zip(R_ROWS).enumerate() {
        for (what, got, want) in [
            ("leverage", got.0, want.0),
            ("Cook's distance", got.1, want.1),
            ("studentized residual", got.2, want.2),
        ] {
            assert!(
                (got - want).abs() <= 1e-10 * want.abs(),
                "row {}: {what} {got} against R's {want}",
                row + 1
            );
        }
    }
    // The plot weighs the nine rows that have every measure, and names them as the script
    // counts rows.
    let found = influence_of(&fit).unwrap();
    assert_eq!(found.row, [0, 1, 2, 3, 4, 5, 6, 7, 8]);
    let (_, scene) = plotted(&fit);
    assert_eq!(points_of(&scene).x.len(), 9);
}

/// R 4.6.0 on the rows of [`with_a_row_alone`]: leverage, Cook's distance and studentized
/// residual of the first nine rows of `lm(y ~ x + only)`.
const R_ROWS: [(f64, f64, f64); 9] = [
    (
        0.345_077_461_269_365_3,
        0.21450885390475727,
        1.1261138658164096,
    ),
    (
        0.13518240879560214,
        0.019973601014191524,
        0.589_585_959_035_092_1,
    ),
    (
        0.251_124_437_781_109_5,
        0.37124273268672514,
        -2.3274195704928573,
    ),
    (
        0.20739630184907545,
        0.00010690466192236979,
        -0.032_415_380_417_724_85,
    ),
    (
        0.11944027986006998,
        0.009_502_763_559_939_29,
        0.43095894207906904,
    ),
    (0.12118940529735132, 0.07624708964629516, 1.3650257770202896),
    (
        0.15517241379310345,
        0.100_255_919_242_899_9,
        -1.3535831437428325,
    ),
    (
        0.42103948025987004,
        0.12675198316848624,
        -0.695_962_326_856_787_9,
    ),
    (
        0.24437781109445275,
        0.007_348_427_234_278_81,
        0.24290183477396207,
    ),
];

fn points_of(scene: &Scene) -> &zeff_plot::scene::Layer {
    scene.panels[0]
        .layers
        .iter()
        .find(|l| l.mark == Mark::Points)
        .expect("a layer of points")
}

/// A row without which the fit is exact has a distance and no studentized residual: the
/// error without it is nought, and nothing is left to scale its residual by. Two groups of
/// four, of which the last row alone is off its group's value. R 4.6.0, on `lm(y ~ x)`:
/// `hatvalues` 0.25, `cooks.distance` 0.99999999999999978 and `rstudent` `NaN` for the eighth
/// row, and -0.79056941504209499 for the three rows beside it. The row has no place on the
/// plot, whose upright axis is the studentized residual, and is left out of it.
#[test]
fn a_row_without_which_the_fit_is_exact_has_a_distance_and_no_studentized_residual() {
    let data = table(vec![
        ("x", floats(&[0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0])),
        ("y", floats(&[1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 6.0])),
    ]);
    let fit = reg(&data, "y ~ x", None);
    let measured = measures(&fit);
    let (h, cooks, studentized) = measured[7];
    assert!((h - 0.25).abs() < 1e-12, "{h}");
    assert!((cooks - 1.0).abs() < 1e-12, "{cooks}");
    assert!(studentized.is_nan(), "{studentized}");
    for &(h, cooks, studentized) in &measured[4..7] {
        assert!((h - 0.25).abs() < 1e-12, "{h}");
        assert!((cooks - 0.111_111_111_111_111_08).abs() < 1e-12, "{cooks}");
        assert!(
            (studentized + 0.790_569_415_042_095).abs() < 1e-10,
            "{studentized}"
        );
    }
    let found = influence_of(&fit).unwrap();
    assert_eq!(found.row, [0, 1, 2, 3, 4, 5, 6]);
    assert!(found.studentized.iter().all(|t| t.is_finite()));
    assert!(found.cooks.iter().all(|d| d.is_finite()));
    let (_, scene) = plotted(&fit);
    assert_eq!(points_of(&scene).x.len(), 7);
}

/// With one fixed effect the plot is drawn, and the model's parameters are its coefficients
/// and the levels the effect absorbed: the leverages sum to them, and the two upright lines
/// stand at twice and three times their share of the rows.
#[test]
fn a_fit_with_one_fixed_effect_counts_the_levels_it_absorbed() {
    let y = [2.1, 3.4, 1.9, 5.2, 4.4, 3.8, 2.7, 6.1, 5.5, 4.0, 3.1, 9.2];
    let x = [1.0, 2.2, 1.4, 3.9, 3.1, 2.4, 2.0, 4.8, 4.1, 2.9, 2.5, 7.5];
    let groups = ["a", "b", "c"].map(str::to_string).to_vec();
    let codes: Vec<Option<i32>> = (0..12).map(|i| Some(i % 3)).collect();
    let data = table(vec![
        ("y", floats(&y)),
        ("x", floats(&x)),
        ("g", Column::categories(groups, codes).unwrap()),
    ]);
    let fit = reg(&data, "y ~ x", Some("g"));
    let found = influence_of(&fit).unwrap();
    // The slope and one level for each of the three groups.
    assert_eq!(found.parameters, 4.0);
    assert_eq!(found.observations, 12.0);
    let total: f64 = found.leverage.iter().sum();
    assert!((total - 4.0).abs() < 1e-12, "{total}");
    assert_eq!(found.cutoffs(), (2.0 * 4.0 / 12.0, 3.0 * 4.0 / 12.0));
    let (_, scene) = plotted(&fit);
    assert_eq!(points_of(&scene).x.len(), 12);
}

/// The frame behind the plot gives each point the number of its row as the script counts
/// rows, from one, whatever rows the fit left out.
#[test]
fn the_frame_behind_the_plot_numbers_the_rows_from_one() {
    let y = [
        Some(2.1),
        Some(3.4),
        None,
        Some(5.2),
        Some(4.4),
        Some(3.8),
        Some(2.7),
        Some(6.1),
    ];
    let data = table(vec![
        ("y", Column::floats(y).0),
        ("x", floats(&[1.0, 2.2, 1.4, 3.9, 3.1, 2.4, 2.0, 4.8])),
    ]);
    let fit = reg(&data, "y ~ x", None);
    let (plot, scene) = plotted(&fit);
    let rows: Vec<Option<i64>> = plot
        .frame
        .table
        .column("row")
        .expect("the variable `row`")
        .as_ints()
        .expect("whole numbers")
        .collect();
    assert_eq!(
        rows,
        [1, 2, 4, 5, 6, 7, 8].map(Some),
        "the third row has no outcome"
    );
    // A few rows are drawn as the grammar sizes them, half see-through.
    assert_eq!(points_of(&scene).alpha, 0.5);
}

/// On an intercept alone every row has one leverage, and the axis across still has room on
/// either side of it: four hundredths of a unit before and twelve after, as for a spread of
/// one.
#[test]
fn rows_of_one_leverage_still_have_room_across() {
    let data = table(vec![("y", floats(&[2.0, 3.5, 1.0, 4.0, 6.5]))]);
    let fit = reg(&data, "y ~ 1", None);
    let found = influence_of(&fit).unwrap();
    assert!(found.leverage.iter().all(|h| *h == found.leverage[0]));
    let h = found.leverage[0];
    assert!((h - 0.2).abs() < 1e-15);
    let (_, scene) = plotted(&fit);
    let limits = scene.scale("x").expect("a scale across").limits;
    assert_eq!(limits, (h - 0.04, h + 0.12));
}

/// The two ways of having nothing to draw are told apart: too few rows for an error without
/// one of them, and residuals that are all nought.
#[test]
fn a_fit_with_nothing_to_weigh_says_which_way() {
    let few = run("frame(x = [1.0, 2.0, 4.0], y = [1.0, 3.0, 4.0]).reg(y ~ x).influence_plot()\n");
    assert_eq!(few.exit_code, 1);
    assert!(
        few.output
            .stderr
            .contains("leaves no residual degrees of freedom to estimate the error without a row"),
        "{}",
        few.output.stderr
    );
    assert!(!few.output.stderr.contains("all nought"));
    let exact = run(
        "frame(x = [1.0, 2.0, 3.0, 4.0], y = [0.0, 0.0, 0.0, 0.0]).reg(y ~ x).influence_plot()\n",
    );
    assert_eq!(exact.exit_code, 1);
    assert!(
        exact
            .output
            .stderr
            .contains("its residuals are all nought, so there is no error to scale them by"),
        "{}",
        exact.output.stderr
    );
    assert!(!exact.output.stderr.contains("degrees of freedom"));
}
