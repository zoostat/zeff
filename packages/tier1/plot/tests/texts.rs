//! `text` in the scene and on the page (Language Reference, section 7.6, "Marks"; release
//! 0.7.0, step 24d): the label of each row written at its place, in the size of the layer and
//! the colour of the row, moved by the layer's nudge in points.

mod common;

use common::*;
use proptest::prelude::*;
use zeff_columns::Column;
use zeff_core::value::{Aesthetic, Frame, Mark, PlotLayer};
use zeff_plot::drawing::{Anchor, Primitive};
use zeff_plot::layout::{JOURNAL, Size, layout};
use zeff_plot::scene::{Paint, Sizing, TEXT_SIZE, start, with_layer};

fn text(label: &str) -> PlotLayer {
    PlotLayer {
        mark: Mark::Text,
        mappings: vec![mapped(Aesthetic::Label, label)],
        ..points(1.0)
    }
}

/// Four countries: income, life expectancy, a name (one missing), and whether rich.
fn countries() -> Frame {
    frame(
        "c",
        vec![
            ("income", numbers(&[12.0, 30.0, 45.0, 20.0])),
            ("life", numbers(&[61.0, 72.0, 80.0, 66.0])),
            (
                "name",
                Column::strs([Some("Aland"), Some("Borduria"), Some("Carpania"), None]),
            ),
            ("rich", Column::strs(["no", "yes", "yes", "no"].map(Some))),
        ],
    )
}

#[test]
fn each_row_writes_its_label_at_its_place() {
    // The limits are those of ggplot2 4.0.3 for `geom_point` and `geom_text` on the same
    // rows: 10.35 to 46.65 and 60.05 to 80.95, the labels counting as the points do.
    let plot = start(
        countries(),
        vec![mapped(Aesthetic::X, "income"), mapped(Aesthetic::Y, "life")],
        Vec::new(),
    );
    let (_, scene) = with_layer(&plot, text("name"));
    let layer = &scene.panels[0].layers[0];
    assert_eq!(layer.mark, Mark::Text);
    // The row without a name writes nothing, and a note counts it.
    assert_eq!(layer.label, ["Aland", "Borduria", "Carpania"]);
    assert_eq!(layer.rows, [1, 2, 3]);
    assert_eq!(layer.x, [12.0, 30.0, 45.0]);
    assert_eq!(layer.y, [61.0, 72.0, 80.0]);
    assert_eq!(layer.size, Sizing::Constant(TEXT_SIZE));
    assert_eq!(layer.nudge, (0.0, 0.0));
    assert_eq!(scene.notes, ["1 row with NA in name dropped"]);
    let json = scene.json().write();
    assert!(json.contains("\"mark\": \"text\""), "{json}");
    assert!(
        json.contains("\"label\": [\"Aland\", \"Borduria\", \"Carpania\"]"),
        "{json}"
    );
    assert!(json.contains("\"nudge\": [0, 0]"), "{json}");
    // For the validation record: the labels written just above.
    zeff_validation::check("text", zeff_validation::STORED, "four countries, one without a name").agreed("each row writes its label at its place: the labels, their rows and their places, their size and their nudge, and the scene as it is written", 10);
    let edge = zeff_validation::check("text", zeff_validation::STORED, "edge cases");
    edge.edge(
        "a row with `NA` for its label",
        "writes nothing, with the note: 1 row with NA in name dropped",
    );
    // With the points, the axes are those of the four rows.
    let (plot, _) = with_layer(&plot, points(1.0));
    let (_, scene) = with_layer(&plot, text("name"));
    let (x, y) = (
        scene.scale("x").unwrap().limits,
        scene.scale("y").unwrap().limits,
    );
    assert!(
        (x.0 - 10.35).abs() < 1e-12 && (x.1 - 46.65).abs() < 1e-12,
        "{x:?}"
    );
    assert!(
        (y.0 - 60.05).abs() < 1e-12 && (y.1 - 80.95).abs() < 1e-12,
        "{y:?}"
    );
    // A number is written as it prints.
    let (_, scene) = with_layer(&plot, text("life"));
    assert_eq!(scene.panels[0].layers[1].label, ["61", "72", "80", "66"]);
    zeff_validation::check(
        "text",
        zeff_validation::STORED,
        "four countries, one without a name",
    )
    .agreed("a number is written as it prints", 1);
}

#[test]
fn a_label_is_centred_on_its_place_and_moved_by_the_nudge_in_points() {
    let plot = start(
        countries(),
        vec![
            mapped(Aesthetic::X, "income"),
            mapped(Aesthetic::Y, "life"),
            mapped(Aesthetic::Color, "rich"),
        ],
        Vec::new(),
    );
    let (plot, _) = with_layer(&plot, points(1.0));
    let mut layer = text("name");
    layer.size = Some(10.0);
    layer.nudge = (3.0, 7.0);
    let (_, scene) = with_layer(&plot, layer);
    assert_eq!(
        scene.panels[0].layers[1].color,
        Paint::Scaled(vec![1.0, 2.0, 2.0])
    );
    let drawing = layout(&scene, Size::OneColumn, &JOURNAL).unwrap();
    let (_, _, _, marks) = panel_of(&drawing);
    // Four points, then three labels.
    assert_eq!(marks.len(), 7);
    let place = |i: usize| match &marks[i].primitive {
        Primitive::Point { at, .. } => *at,
        other => panic!("{other:?} is not a point"),
    };
    for (i, (word, colour)) in [
        ("Aland", "#E69F00"),
        ("Borduria", "#56B4E9"),
        ("Carpania", "#56B4E9"),
    ]
    .into_iter()
    .enumerate()
    {
        match &marks[4 + i].primitive {
            Primitive::Text {
                at,
                anchor: Anchor::Middle,
                turn,
                spans,
                frame: None,
            } => {
                assert_eq!(*turn, 0.0);
                assert_eq!(spans.len(), 1);
                assert_eq!((spans[0].text.as_str(), spans[0].size), (word, 10.0));
                assert_eq!(spans[0].colour, colour);
                // Three points to the right of its point, and seven above the line on which
                // a label centred on the point would stand.
                let point = place(i);
                assert!((at.0 - point.0 - 3.0).abs() < 1e-9, "{at:?} {point:?}");
                let centred = at.1 + 7.0;
                assert!(
                    centred > point.1 && centred - point.1 < 10.0,
                    "{at:?} {point:?}"
                );
            }
            other => panic!("{other:?} is not a text"),
        }
    }
    insta::assert_snapshot!("three_labels", drawing.describe());
    zeff_validation::check("text", zeff_validation::STORED, "four countries, coloured by whether rich").agreed("the drawing: four points and three labels, each in its colour and its size, and the figure stored", 12);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(300)))]

    #[test]
    fn every_row_with_a_place_and_a_label_writes_it_once(rows in rows()) {
        // The category `g` as the label, at `x` and `y`.
        let plot = start(
            tried(&rows),
            vec![mapped(Aesthetic::X, "x"), mapped(Aesthetic::Y, "y")],
            Vec::new(),
        );
        let (_, scene) = with_layer(&plot, text("g"));
        let layer = &scene.panels[0].layers[0];
        let has = |value: Option<f64>| value.is_some_and(f64::is_finite);
        let expected: Vec<usize> = rows
            .iter()
            .enumerate()
            .filter(|(_, r)| has(r.0) && has(r.1) && r.2.is_some())
            .map(|(i, _)| i + 1)
            .collect();
        prop_assert_eq!(&layer.rows, &expected);
        prop_assert_eq!(layer.label.len(), expected.len());
        for (label, row) in layer.label.iter().zip(&expected) {
            prop_assert_eq!(label, &format!("group <{:02}> & co", rows[row - 1].2.unwrap()));
        }
        // On the page, one text for each, whatever the labels hold.
        let drawing = layout(&scene, Size::OneColumn, &JOURNAL).unwrap();
        let (_, _, _, marks) = panel_of(&drawing);
        let texts = marks
            .iter()
            .filter(|item| matches!(item.primitive, Primitive::Text { .. }))
            .count();
        prop_assert_eq!(texts, expected.len());
    }
}

// ----- labels and annotations as a script writes them, and what it is told at their boundaries -----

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

/// The labels of the shipped wages and an annotation as a script writes them, and the plain
/// boundaries of `text` and `annotate`: each is asserted by its exit code and by what is
/// printed, or by its code and its reason, and entered in the validation record as an edge
/// case.
#[test]
fn a_script_writes_labels_and_annotations_and_is_told_what_cannot_be_written() {
    // A label for each of the 18,201 rows of the wages that have both values.
    let (code, stdout, stderr) =
        ran("let w = dataset(wages)\nw.plot(x: educ, y: wage, label: industry).text()\n");
    assert_eq!(code, 0, "{stderr}");
    assert!(
        has_line(&stdout, "1 text w 18,201 label industry, size 8"),
        "{stdout}"
    );
    zeff_validation::check(
        "text",
        zeff_validation::STORED,
        "wage against educ in wages, labelled by industry",
    )
    .agreed(
        "the printed layer: its mark, its 18,201 labels and their size",
        1,
    );

    // An annotation within the points: a layer of one text, and the axes as they were.
    const DOSES: &str = "let d = frame(dose = [1, 2, 3, 4], response = [2.1, 3.9, 6.2, 7.8], arm = [\"a\", \"b\", \"a\", \"b\"])\n";
    let (code, stdout, stderr) = ran(&format!(
        "{DOSES}d.plot(x: dose, y: response).points().annotate(\"peak\", x: 3, y: 6.2)\n"
    ));
    assert_eq!(code, 0, "{stderr}");
    assert!(
        has_line(&stdout, "2 text annotation 1 \"peak\" at 3, 6.2, size 8"),
        "{stdout}"
    );
    assert!(
        has_line(
            &stdout,
            "x dose linear 0.85 to 4.15 1, 1.5, 2, 2.5, 3, 3.5, 4"
        ),
        "{stdout}"
    );
    let stored = zeff_validation::check(
        "annotate",
        zeff_validation::STORED,
        "four doses and their responses",
    );
    stored.agreed(
        "the printed layer of one text at its place, and the axis of the points unchanged",
        2,
    );
    // Beyond the points: the axis reaches the text, 5% of the new range beyond it.
    let (code, stdout, stderr) = ran(&format!(
        "{DOSES}d.plot(x: dose, y: response).points().annotate(\"far\", x: 30, y: 6.2)\n"
    ));
    assert_eq!(code, 0, "{stderr}");
    assert!(
        has_line(&stdout, "2 text annotation 1 \"far\" at 30, 6.2, size 8"),
        "{stdout}"
    );
    assert!(
        has_line(
            &stdout,
            "x dose linear -0.45 to 31.45 0, 5, 10, 15, 20, 25, 30"
        ),
        "{stdout}"
    );
    stored.agreed(
        "the printed layer of a text beyond the points, and the axis that reaches it",
        2,
    );
    let on_annotate = zeff_validation::check("annotate", zeff_validation::STORED, "edge cases");
    on_annotate.edge(
        "a place beyond every mark",
        "written, exit code 0, and the axis reaches it: -0.45 to 31.45 for a text at 30 over doses from 1 to 4",
    );
    let (code, stdout, stderr) = ran(
        "let w = dataset(wages)\nw.plot(x: educ, y: wage).points().annotate(\"the highest wage\", x: 16, y: 152.39, size: 9)\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert!(
        has_line(
            &stdout,
            "2 text annotation 1 \"the highest wage\" at 16, 152.39, size 9"
        ),
        "{stdout}"
    );
    zeff_validation::check(
        "annotate",
        zeff_validation::STORED,
        "wage against educ in wages",
    )
    .agreed(
        "the printed layer of one text at its place, in the size of the script",
        1,
    );

    // What is refused: the exit code is 1, and the message has its code and its reason.
    let refused = |statement: &str, words: &str| {
        let (code, stdout, stderr) = ran(&format!("{DOSES}{statement}\n"));
        assert_eq!(code, 1, "{statement}\n{stdout}\n{stderr}");
        assert!(stderr.contains(words), "{statement}\n{stderr}");
    };
    refused(
        "d.plot(x: dose, y: response).points().annotate(\"\", x: 3, y: 6.2)",
        "error[Z0401]: `text:` of `annotate` is empty: there is nothing to write",
    );
    on_annotate.edge(
        "an empty text",
        "refused, Z0401: `text:` of `annotate` is empty: there is nothing to write",
    );
    refused(
        "d.plot(x: dose, y: response).points().annotate(\"here\", x: 2)",
        "error[Z0406]: `annotate` needs `y`",
    );
    on_annotate.edge(
        "a place with no `y`",
        "refused, Z0406: `annotate` needs `y`",
    );
    refused(
        "d.plot(x: dose).annotate(\"here\", x: 2, y: 3)",
        "error[Z0401]: `annotate` writes at a place on the `y` axis, but nothing is mapped to `y` yet",
    );
    on_annotate.edge(
        "a plot with nothing mapped to `y` yet",
        "refused, Z0401: `annotate` writes at a place on the `y` axis, but nothing is mapped to `y` yet",
    );
    let on_text = zeff_validation::check("text", zeff_validation::STORED, "edge cases");
    refused(
        "d.plot(x: dose, y: response).text(label: \"peak\")",
        "error[Z0401]: `label` of `text` must be a Var, but this is a Str",
    );
    on_text.edge(
        "a label that is a string and no variable",
        "refused, Z0401: `label` of `text` must be a Var, but this is a Str",
    );
    refused(
        "d.plot(x: dose, y: response).text()",
        "error[Z0401]: `text` writes the `label` of each row at its place, but neither the plot nor this layer maps a variable to `label`",
    );
    on_text.edge(
        "no label, in the plot or in the layer",
        "refused, Z0401: `text` writes the `label` of each row at its place, but neither the plot nor this layer maps a variable to `label`",
    );
    refused(
        "d.plot(x: dose, y: response).text(label: nope)",
        "error[Z0101]: no variable `nope` in `d`",
    );
    on_text.edge(
        "a label by a variable that is not in the frame",
        "refused, Z0101: no variable `nope` in `d`",
    );
}
