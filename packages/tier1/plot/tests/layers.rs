//! A layer's own mappings (Language Reference, section 7.6, "Mappings and constants"; release
//! 0.7.0, step 23a; open decision #106): what a layer names of its own takes the place, for
//! that layer, of what the plot maps. A layer that repeats the mappings of its plot, or names
//! them where the plot names none, draws the scene the plot alone would give; a layer that
//! names another variable draws that one on the scales the layers share.

mod common;

use common::*;
use proptest::prelude::*;
use zeff_core::value::{Aesthetic, PlotConstant, PlotSetting};
use zeff_plot::scene::{Paint, Shaping, Sizing, start, with_layer};

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(200)))]

    #[test]
    fn a_layer_that_names_what_the_plot_maps_draws_what_the_plot_draws(
        rows in rows(),
        mappings in showing(),
        alpha in prop_oneof![Just(1.0), 0.05..1.0f64],
    ) {
        let frame = tried(&rows);
        let on_the_plot = drawn_with(frame.clone(), &mappings, Vec::new(), alpha);
        let named: Vec<_> = mappings.iter().map(|(a, n)| mapped(*a, n)).collect();
        let mut layer = points(alpha);
        layer.mappings = named.clone();
        // Named by the layer alone, on a plot that maps nothing.
        let bare = start(frame.clone(), Vec::new(), Vec::new());
        prop_assert_eq!(&with_layer(&bare, layer.clone()).1, &on_the_plot);
        // Named by the plot and by the layer both.
        let both = start(frame, named, Vec::new());
        prop_assert_eq!(&with_layer(&both, layer).1, &on_the_plot);
    }
}

#[test]
fn a_layer_draws_its_own_variable_on_the_scale_the_layers_share() {
    let plot = start(
        small("d"),
        vec![
            mapped(Aesthetic::X, "dose"),
            mapped(Aesthetic::Y, "response"),
        ],
        Vec::new(),
    );
    let (plot, _) = with_layer(&plot, points(1.0));
    let mut own = points(1.0);
    own.mappings = vec![mapped(Aesthetic::Y, "weight")];
    let (_, scene) = with_layer(&plot, own);
    let layers = &scene.panels[0].layers;
    // The first layer draws the response, the second the weight, against the same doses.
    assert_eq!(layers[0].y, [2.1, 3.9, 6.2, 7.8, 9.0, 11.5]);
    assert_eq!(layers[1].y, [60.0, 72.5, 81.0, 55.0, 90.0, 68.0]);
    assert_eq!(layers[1].x, layers[0].x);
    assert_eq!(layers[1].rows, [1, 2, 3, 4, 5, 6]);
    // For the validation record: the marks of the two layers written just above.
    zeff_validation::check(
        "points",
        zeff_validation::STORED,
        "six doses with a response and a weight",
    )
    .agreed(
        "two layers of points on one scale: the response of the first, the weight of the second, and its rows",
        3,
    );
    // The axis runs over both, 5% of the range beyond each end, under the title of the plot.
    let y = scene.scale("y").unwrap();
    assert_eq!(y.title, "response");
    zeff_validation::check(
        "plot of a frame",
        zeff_validation::STORED,
        "six doses with a response and a weight",
    )
    .agreed(
        "the axis keeps the title of what the plot maps, under a layer that names another variable",
        1,
    );
    assert!((y.limits.0 - (2.1 - 0.05 * 87.9)).abs() < 1e-9);
    assert!((y.limits.1 - (90.0 + 0.05 * 87.9)).abs() < 1e-9);
}

#[test]
fn what_a_layer_sets_or_names_comes_before_what_the_plot_says() {
    let colour = |hex: &str| PlotConstant {
        aesthetic: Aesthetic::Color,
        value: PlotSetting::Colour {
            hex: hex.to_string(),
            written: hex.to_string(),
        },
    };
    // The plot colours by the arm; one layer sets a colour, one names the arm again, one
    // says nothing.
    let plot = start(
        small("d"),
        vec![
            mapped(Aesthetic::X, "dose"),
            mapped(Aesthetic::Y, "response"),
            mapped(Aesthetic::Color, "arm"),
        ],
        Vec::new(),
    );
    let mut set = points(1.0);
    set.constants = vec![colour("#B22222")];
    let (plot, _) = with_layer(&plot, set);
    let mut named = points(1.0);
    named.mappings = vec![mapped(Aesthetic::Color, "arm")];
    let (plot, _) = with_layer(&plot, named);
    let (_, scene) = with_layer(&plot, points(1.0));
    let layers = &scene.panels[0].layers;
    assert_eq!(layers[0].color, Paint::Constant("#B22222".to_string()));
    assert!(matches!(&layers[1].color, Paint::Scaled(values) if values.len() == 6));
    assert_eq!(layers[1].color, layers[2].color);
    // One legend, for the scale the two layers read.
    assert_eq!(scene.legends.len(), 1);

    // The plot sets a colour, a size and a shape; a layer that names a variable for each
    // reads the variable, and one that says nothing takes what the plot sets.
    let plot = start(
        small("d"),
        vec![
            mapped(Aesthetic::X, "dose"),
            mapped(Aesthetic::Y, "response"),
        ],
        vec![
            colour("#4682B4"),
            PlotConstant {
                aesthetic: Aesthetic::Size,
                value: PlotSetting::Size(7.0),
            },
            PlotConstant {
                aesthetic: Aesthetic::Shape,
                value: PlotSetting::Shape("square"),
            },
        ],
    );
    let mut named = points(1.0);
    named.mappings = vec![
        mapped(Aesthetic::Color, "arm"),
        mapped(Aesthetic::Size, "weight"),
        mapped(Aesthetic::Shape, "arm"),
    ];
    let (plot, _) = with_layer(&plot, named);
    let (_, scene) = with_layer(&plot, points(1.0));
    let layers = &scene.panels[0].layers;
    assert!(matches!(&layers[0].color, Paint::Scaled(_)));
    assert!(matches!(&layers[0].size, Sizing::Scaled(_)));
    assert!(matches!(&layers[0].shape, Shaping::Scaled(_)));
    assert_eq!(layers[1].color, Paint::Constant("#4682B4".to_string()));
    assert_eq!(layers[1].size, Sizing::Constant(7.0));
    assert_eq!(layers[1].shape, Shaping::Constant("square"));
    // The scales are named by the first layer that names a variable for them.
    assert_eq!(scene.scale("color").unwrap().title, "arm");
    assert_eq!(scene.scale("size").unwrap().title, "weight");
    assert_eq!(scene.scale("shape").unwrap().title, "arm");
    zeff_validation::check(
        "plot of a frame",
        zeff_validation::STORED,
        "six doses of two arms",
    )
    .agreed(
        "what the plot sets, a colour, a size and a shape, is what a layer that says nothing draws; and one legend for the scale its layers read",
        4,
    );
}

// ----- a plot as a script starts it, and what it is told at its boundaries -----

/// Exit code, standard output and messages of a script, as the engine runs it.
fn ran(script: &str) -> (i32, String, String) {
    let outcome = zeff_testkit::run(script);
    (
        outcome.exit_code,
        outcome.output.stdout,
        outcome.output.stderr,
    )
}

/// Whether a printed plot has this line, whatever the widths of the columns of its tables:
/// the words of the line with one space between them.
fn has_line(printed: &str, wanted: &str) -> bool {
    printed
        .lines()
        .any(|line| line.split_whitespace().collect::<Vec<_>>().join(" ") == wanted)
}

/// The plot of the shipped wages before any layer, as a script starts it, and the plain
/// boundaries of `plot` and of its first layer: each is asserted by its exit code and by
/// what is printed, or by its code and its reason, and entered in the validation record as
/// an edge case.
#[test]
fn a_script_starts_a_plot_of_the_wages_and_is_told_what_it_cannot_map() {
    // The limits are ggplot2's on the shipped file: educ from 8 to 20 and wage from 3.53 to
    // 152.39, 5% of the range beyond each end; the titles are the labels of the variables.
    let (code, stdout, stderr) = ran("let w = dataset(wages)\nw.plot(x: educ, y: wage)\n");
    assert_eq!(code, 0, "{stderr}");
    for line in [
        "x Years of schooling linear 7.4 to 20.6 8, 10, 12, 14, 16, 18, 20",
        "y Hourly wage linear -3.913 to 159.833 0, 50, 100, 150",
        "no layer yet: a mark such as `.points()` adds one",
    ] {
        assert!(has_line(&stdout, line), "{line}\n{stdout}");
    }
    zeff_validation::check(
        "plot of a frame",
        zeff_validation::STORED,
        "wage against educ in wages",
    )
    .agreed(
        "the printed plot before any layer: its two axes, and the line that says no layer is there",
        3,
    );
    // With its points: 18,201 of the 18,412 rows have both values.
    let (code, stdout, stderr) = ran("let w = dataset(wages)\nw.plot(x: educ, y: wage).points()\n");
    assert_eq!(code, 0, "{stderr}");
    assert!(
        has_line(&stdout, "1 points w 18,201 size 4.5, alpha 1"),
        "{stdout}"
    );
    assert!(
        stderr.contains("note: 211 rows with NA in educ or wage dropped"),
        "{stderr}"
    );
    zeff_validation::check(
        "points",
        zeff_validation::STORED,
        "wage against educ in wages",
    )
    .agreed(
        "the printed layer: its mark, its frame and its 18,201 marks",
        1,
    );

    // One row, and none: a plot all the same.
    let on_plot = zeff_validation::check("plot of a frame", zeff_validation::STORED, "edge cases");
    let on_points = zeff_validation::check("points", zeff_validation::STORED, "edge cases");
    let (code, stdout, stderr) = ran("import(\"data/one_row.csv\").plot(x: x, y: y).points()\n");
    assert_eq!(code, 0, "{stderr}");
    assert!(
        has_line(&stdout, "x x linear 39.9 to 44.1 40, 41, 42, 43, 44"),
        "{stdout}"
    );
    assert!(
        has_line(&stdout, "1 points the frame 1 size 4.5, alpha 1"),
        "{stdout}"
    );
    on_points.edge(
        "a frame of one row",
        "one mark, exit code 0, on an axis with room round the value: 39.9 to 44.1 for 42",
    );
    let (code, stdout, stderr) = ran("import(\"data/empty.csv\").plot(x: x, y: y).points()\n");
    assert_eq!(code, 0, "{stderr}");
    assert!(
        has_line(&stdout, "1 points the frame 0 size 4.5, alpha 1"),
        "{stdout}"
    );
    on_plot.edge(
        "a frame of no rows",
        "a plot with its two axes and a layer of no mark, exit code 0",
    );

    // What is refused: the exit code is 1, and the message has its code and its reason.
    const DOSES: &str = "let d = frame(dose = [1, 2, 3, 4], response = [2.1, 3.9, 6.2, 7.8])\n";
    let refused = |statement: &str, words: &str| {
        let (code, stdout, stderr) = ran(&format!("{DOSES}{statement}\n"));
        assert_eq!(code, 1, "{statement}\n{stdout}\n{stderr}");
        assert!(stderr.contains(words), "{statement}\n{stderr}");
    };
    refused(
        "d.plot(x: dose, y: nope)",
        "error[Z0101]: no variable `nope` in `d`",
    );
    on_plot.edge(
        "a variable that is not in the frame",
        "refused, Z0101: no variable `nope` in `d`",
    );
    refused(
        "d.plot(x: dose, y: response, color: dose + 1)",
        "error[Z0401]: `color:` of `plot` takes a variable of the frame or a string, not an expression",
    );
    on_plot.edge(
        "an expression where a colour takes a variable",
        "refused, Z0401: `color:` of `plot` takes a variable of the frame or a string, not an expression",
    );
    refused(
        "d.plot(x: dose, y: response).points(size: nope)",
        "error[Z0101]: no variable `nope` in `d`",
    );
    on_points.edge(
        "a size by a variable that is not in the frame",
        "refused, Z0101: no variable `nope` in `d`",
    );
}
