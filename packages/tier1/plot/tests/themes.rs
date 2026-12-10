//! The themes of a figure (Language Reference, section 7.6, "Guides and theme": `theme`;
//! release 0.7.0, step 26b): `journal`, as frozen at step 22; `minimal`, without the lines
//! of the axes and their ticks; `slide`, twice the size; and every size of a theme in
//! proportion to its base size.

mod common;

use common::*;
use zeff_columns::Column;
use zeff_core::value::{
    Aesthetic, Arrangement, AxisKind, Coord, Frame, Kernel, Mark, Plot, PlotAxis, PlotConstant,
    PlotLayer, PlotSetting, PlotTheme, Stacking, Stat, ThemeName,
};
use zeff_plot::drawing::{Anchor, Drawing, Item, Primitive, Step};
use zeff_plot::layout::{BASE_SIZE, JOURNAL, SCREEN_PIXEL, SLIDE_BASE_SIZE, Size, Theme, layout};
use zeff_plot::scene::{Scene, start, with_layer};

fn themed(name: ThemeName, base_size: Option<f64>) -> PlotTheme {
    PlotTheme {
        name,
        base_size,
        mode: zeff_core::value::ThemeMode::Light,
    }
}

/// Six points, with a theme.
fn scene_of(theme: PlotTheme) -> Scene {
    let mut plot: Plot = start(
        small("d"),
        vec![
            mapped(Aesthetic::X, "dose"),
            mapped(Aesthetic::Y, "response"),
        ],
        Vec::new(),
    );
    plot.theme = theme;
    with_layer(&plot, points(1.0)).1
}

/// The items of a drawing called `name`: how many are lines and how many are text.
fn of_axis(drawing: &Drawing, name: &str) -> (usize, usize) {
    let mut found = (0, 0);
    for item in drawing
        .items
        .iter()
        .filter(|item| item.name.as_deref() == Some(name))
    {
        match item.primitive {
            Primitive::Segment { .. } => found.0 += 1,
            Primitive::Text { .. } => found.1 += 1,
            _ => {}
        }
    }
    found
}

/// The sizes of the type of the items called `name`.
fn type_of(drawing: &Drawing, name: &str) -> Vec<f64> {
    drawing
        .items
        .iter()
        .filter(|item| item.name.as_deref() == Some(name))
        .filter_map(|item| match &item.primitive {
            Primitive::Text { spans, .. } => spans.first().map(|span| span.size),
            _ => None,
        })
        .collect()
}

#[test]
fn journal_at_its_own_size_is_the_theme_that_was_frozen() {
    assert_eq!(Theme::of(&PlotTheme::default()), JOURNAL);
    assert_eq!(
        Theme::of(&themed(ThemeName::Journal, Some(BASE_SIZE))),
        JOURNAL
    );
    assert_eq!((BASE_SIZE, SLIDE_BASE_SIZE), (9.0, 18.0));
}

#[test]
fn every_size_of_a_theme_is_in_proportion_to_its_base_size() {
    let larger = Theme::of(&themed(ThemeName::Journal, Some(12.0)));
    let k = 12.0 / 9.0;
    assert_eq!(larger.name, "journal");
    assert_eq!(larger.title_size, 12.0);
    for (ours, theirs) in [
        (larger.label_size, JOURNAL.label_size),
        (larger.heading_size, JOURNAL.heading_size),
        (larger.axis_width, JOURNAL.axis_width),
        (larger.grid_width, JOURNAL.grid_width),
        (larger.tick_length, JOURNAL.tick_length),
        (larger.margin, JOURNAL.margin),
        (larger.label_gap, JOURNAL.label_gap),
        (larger.title_gap, JOURNAL.title_gap),
        (larger.legend_gap, JOURNAL.legend_gap),
        (larger.ramp_width, JOURNAL.ramp_width),
        (larger.ramp_length, JOURNAL.ramp_length),
    ] {
        assert!(
            (ours - theirs * k).abs() < 1e-12,
            "{ours} is not {theirs} times {k}"
        );
    }
    // The colours, the leading and the key of a mark of the default size are the theme's
    // own, whatever the size.
    assert_eq!(
        (
            larger.ink,
            larger.grid,
            larger.background,
            larger.leading,
            larger.key_size
        ),
        (
            JOURNAL.ink,
            JOURNAL.grid,
            JOURNAL.background,
            JOURNAL.leading,
            JOURNAL.key_size
        )
    );
    // The slide theme is the journal theme at 18 points; a base size of its own comes first.
    let slide = Theme::of(&themed(ThemeName::Slide, None));
    assert_eq!(
        (slide.title_size, slide.label_size, slide.heading_size),
        (18.0, 16.0, 20.0)
    );
    assert_eq!(
        (slide.axis_width, slide.margin, slide.axis_lines),
        (1.0, 8.0, true)
    );
    assert_eq!(
        Theme::of(&themed(ThemeName::Slide, Some(24.0))).title_size,
        24.0
    );
}

#[test]
fn the_scene_carries_the_theme_and_writes_it_when_it_is_not_the_usual() {
    let usual = scene_of(PlotTheme::default());
    assert_eq!(usual.theme, PlotTheme::default());
    assert!(!usual.json().write().contains("\"theme\""));
    let slide = scene_of(themed(ThemeName::Slide, Some(24.0)));
    let json = slide.json().write();
    assert!(json.contains("\"theme\""), "{json}");
    assert!(
        json.contains("\"name\": \"slide\"") && json.contains("\"base_size\": 24"),
        "{json}"
    );
    // The theme is all that differs: the scales and the marks are as they were.
    assert_eq!(
        (&slide.scales, &slide.panels),
        (&usual.scales, &usual.panels)
    );
    // For the validation record: the theme as the scene carries and writes it.
    zeff_validation::check("theme", zeff_validation::STORED, "six doses and their responses").agreed("the scene carries the theme, and writes its name and its base size when it is not the usual one", 3);
}

/// The dark form of a theme is part of the scene as it is written: the theme is written
/// with its form where the form is not the light one, also where the name and the size are
/// the usual ones, and a light theme is written without the word, as it was before the forms
/// came (found in the coverage report of 10 December 2026, release 0.10.0, step 49a3).
#[test]
fn the_scene_writes_the_form_of_its_theme_where_it_is_dark() {
    let dark = |name: ThemeName| PlotTheme {
        mode: zeff_core::value::ThemeMode::Dark,
        ..themed(name, None)
    };
    // `journal` in its dark form: not the usual theme, so written, with its form.
    let json = scene_of(dark(ThemeName::Journal)).json().write();
    assert!(
        json.contains("\"name\": \"journal\"") && json.contains("\"mode\": \"dark\""),
        "{json}"
    );
    let read: serde_json::Value = serde_json::from_str(&json).expect("the scene is JSON");
    assert_eq!(
        read["theme"],
        serde_json::json!({"name": "journal", "base_size": null, "mode": "dark"})
    );
    // `screen` in both forms: the light one has no word for its form.
    let json = scene_of(dark(ThemeName::Screen)).json().write();
    let read: serde_json::Value = serde_json::from_str(&json).expect("the scene is JSON");
    assert_eq!(
        read["theme"],
        serde_json::json!({"name": "screen", "base_size": null, "mode": "dark"})
    );
    let json = scene_of(themed(ThemeName::Screen, None)).json().write();
    let read: serde_json::Value = serde_json::from_str(&json).expect("the scene is JSON");
    assert_eq!(
        read["theme"],
        serde_json::json!({"name": "screen", "base_size": null})
    );
    assert!(!json.contains("\"mode\""), "{json}");
}

#[test]
fn minimal_draws_no_line_of_an_axis_and_no_tick() {
    let scene = scene_of(themed(ThemeName::Minimal, None));
    let journal = layout(&scene, Size::OneColumn, &JOURNAL).unwrap();
    let minimal = layout(&scene, Size::OneColumn, &Theme::of(&scene.theme)).unwrap();
    for axis in ["axis:x", "axis:y"] {
        let (lines, texts) = of_axis(&journal, axis);
        assert!(
            lines >= 3 && texts >= 3,
            "{axis}: {lines} lines, {texts} texts"
        );
        let (bare_lines, bare_texts) = of_axis(&minimal, axis);
        // Not a line, and every label and the title still there.
        assert_eq!((bare_lines, bare_texts), (0, texts), "{axis}");
    }
    // The gridlines stay, and the panel gains the room of the ticks.
    assert_eq!(of_axis(&minimal, "grid").0, of_axis(&journal, "grid").0);
    let (_, width, height, _) = panel_of(&minimal);
    let (_, journal_width, journal_height, _) = panel_of(&journal);
    assert!((width - journal_width - JOURNAL.tick_length).abs() < 1e-9);
    assert!((height - journal_height - JOURNAL.tick_length).abs() < 1e-9);
    insta::assert_snapshot!("six_points_minimal", minimal.describe());
    zeff_validation::check("theme", zeff_validation::STORED, "six doses and their responses").agreed("the minimal theme: no line of an axis and no tick, every label still there, and the figure stored", 3);
}

#[test]
fn a_larger_base_size_sets_larger_type_and_leaves_the_marks_their_size() {
    let scene = scene_of(themed(ThemeName::Slide, None));
    let drawing = layout(&scene, Size::Slide, &Theme::of(&scene.theme)).unwrap();
    // The labels at 16 points and the titles at 18.
    let sizes = type_of(&drawing, "axis:x");
    assert!(sizes.contains(&16.0) && sizes.contains(&18.0), "{sizes:?}");
    assert!(sizes.iter().all(|size| *size == 16.0 || *size == 18.0));
    // The points are 4.5 points across, as the plot has them: a theme does not size marks.
    let (_, _, _, marks) = panel_of(&drawing);
    let points: Vec<f64> = marks
        .iter()
        .filter_map(|item| match &item.primitive {
            Primitive::Point { size, .. } => Some(*size),
            _ => None,
        })
        .collect();
    assert!(
        !points.is_empty() && points.iter().all(|size| *size == 4.5),
        "{points:?}"
    );
    insta::assert_snapshot!("six_points_on_a_slide", drawing.describe());
    zeff_validation::check(
        "theme",
        zeff_validation::STORED,
        "six doses and their responses",
    )
    .agreed(
        "the slide theme: the figure stored, its labels at 16 points and its titles at 18",
        1,
    );
    // At 12 points on a page of one column the type is a third larger than usual.
    let scene = scene_of(themed(ThemeName::Journal, Some(12.0)));
    let drawing = layout(&scene, Size::OneColumn, &Theme::of(&scene.theme)).unwrap();
    let sizes = type_of(&drawing, "axis:y");
    assert!(
        sizes
            .iter()
            .all(|size| (*size - 32.0 / 3.0).abs() < 1e-9 || *size == 12.0),
        "{sizes:?}"
    );
}

// ----- a theme as a script names it, and what it is told at its boundaries -----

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

/// The themes of a figure of the shipped wages as a script names them, and the plain
/// boundaries of `theme`: each is asserted by its exit code, its code and its reason, and
/// entered in the validation record as an edge case.
#[test]
fn a_script_names_a_theme_for_the_wages_and_is_told_what_is_no_theme() {
    const WAGES: &str = "let w = dataset(wages)\nlet p = w.plot(x: educ, y: wage).points()\n";
    for (statement, line) in [
        ("p.theme(minimal)", "theme: minimal"),
        (
            "p.theme(slide, base_size: 24)",
            "theme: slide, base size 24",
        ),
    ] {
        let (code, stdout, stderr) = ran(&format!("{WAGES}{statement}\n"));
        assert_eq!(code, 0, "{stderr}");
        assert!(has_line(&stdout, line), "{line}\n{stdout}");
        // A theme changes nothing of what is drawn.
        assert!(
            has_line(&stdout, "1 points w 18,201 size 4.5, alpha 1"),
            "{stdout}"
        );
    }
    // The usual theme is not written.
    let (code, stdout, stderr) = ran(&format!("{WAGES}p.theme(journal)\n"));
    assert_eq!(code, 0, "{stderr}");
    assert!(!stdout.contains("theme:"), "{stdout}");
    zeff_validation::check(
        "theme",
        zeff_validation::STORED,
        "wage against educ in wages",
    )
    .agreed(
        "the printed plot: the theme and its base size where they are not the usual, and no line for the usual theme",
        3,
    );
    const DOSES: &str = "let d = frame(dose = [1, 2, 3, 4], response = [2.1, 3.9, 6.2, 7.8], arm = [\"a\", \"b\", \"a\", \"b\"])\n";
    let refused = |statement: &str, words: &str| {
        let (code, stdout, stderr) = ran(&format!("{DOSES}{statement}\n"));
        assert_eq!(code, 1, "{statement}\n{stdout}\n{stderr}");
        assert!(stderr.contains(words), "{statement}\n{stderr}");
    };
    let edge = zeff_validation::check("theme", zeff_validation::STORED, "edge cases");
    refused(
        "d.plot(x: dose, y: response).points().theme(dark)",
        "error[Z0402]: `dark` is not one of the allowed words",
    );
    edge.edge(
        "a word that is no theme",
        "refused, Z0402: `dark` is not one of the allowed words",
    );
    refused(
        "d.plot(x: dose, y: response).points().theme(journal, base_size: 0)",
        "error[Z0401]: `base_size:` of `theme` is the size of the titles of the axes, in points, and must be 9 or more, but this is 0",
    );
    edge.edge(
        "a base size of nought",
        "refused, Z0401: `base_size:` of `theme` is the size of the titles of the axes, in points, and must be 9 or more, but this is 0",
    );
}

// ----- `screen` on the pixels of a screen, and its marks (found in the coverage report of
// 10 December 2026, release 0.10.0, step 49a3) -----

/// The theme `screen` in its light form, and the same with nothing put on pixels.
fn screen_and_unsharpened() -> (Theme, Theme) {
    let screen = Theme::of(&themed(ThemeName::Screen, None));
    (
        screen,
        Theme {
            pixel: None,
            ..screen
        },
    )
}

/// A layer of a mark with everything else as the points of the other tests have it.
fn layer_of(mark: Mark) -> PlotLayer {
    PlotLayer {
        mark,
        ..points(1.0)
    }
}

/// The scene of a plot of some variables of a frame, with its layers, in the coordinates.
fn scene_with(
    frame: Frame,
    mappings: &[(Aesthetic, &str)],
    coord: Coord,
    layers: Vec<PlotLayer>,
) -> Scene {
    let mut plot: Plot = start(
        frame,
        mappings
            .iter()
            .map(|(aesthetic, name)| mapped(*aesthetic, name))
            .collect(),
        Vec::new(),
    );
    plot.theme = themed(ThemeName::Screen, None);
    plot.coord = coord;
    let mut scene = None;
    for layer in layers {
        let (next, drawn) = with_layer(&plot, layer);
        plot = next;
        scene = Some(drawn);
    }
    scene.expect("a plot with a layer")
}

/// Every item of a drawing, those inside its panels among them, in the order drawn.
fn every(drawing: &Drawing) -> Vec<&Item> {
    fn gather<'a>(items: &'a [Item], found: &mut Vec<&'a Item>) {
        for item in items {
            match &item.primitive {
                Primitive::Clip { items, .. } => gather(items, found),
                _ => found.push(item),
            }
        }
    }
    let mut found = Vec::new();
    gather(&drawing.items, &mut found);
    found
}

/// The items of a drawing that carry `name`.
fn called<'a>(drawing: &'a Drawing, name: &str) -> Vec<&'a Primitive> {
    every(drawing)
        .into_iter()
        .filter(|item| item.name.as_deref() == Some(name))
        .map(|item| &item.primitive)
        .collect()
}

/// How far a length is from the edge of a pixel, and from the middle of one, in pixels.
fn off_an_edge(v: f64) -> f64 {
    let pixels = v / SCREEN_PIXEL;
    (pixels - pixels.round()).abs()
}

fn off_a_middle(v: f64) -> f64 {
    off_an_edge(v - SCREEN_PIXEL / 2.0)
}

/// A reference line of a width the script gives, at a place on its axis.
fn rule(mark: Mark, place: f64, width: f64) -> PlotLayer {
    PlotLayer {
        width: Some(width),
        constants: vec![PlotConstant {
            aesthetic: if mark == Mark::Hline {
                Aesthetic::Y
            } else {
                Aesthetic::X
            },
            value: PlotSetting::Place(place),
        }],
        ..layer_of(mark)
    }
}

/// The one straight line among some items: its two ends and its width.
fn the_line(parts: &[&Primitive]) -> ((f64, f64), (f64, f64), f64) {
    match parts {
        [
            Primitive::Segment {
                from, to, stroke, ..
            },
        ] => (*from, *to, stroke.width),
        other => panic!("not one line: {other:?}"),
    }
}

/// A filled polygon: its corners, its fill and its opacity.
type Filled<'a> = (&'a [(f64, f64)], &'a str, f64);

/// A text of an axis: its words, where it is, how it is anchored and turned, and its size.
type Words = (String, (f64, f64), Anchor, f64, f64);

/// The filled polygons among some items: the corners of each, its fill and its opacity.
fn filled<'a>(parts: &[&'a Primitive]) -> Vec<Filled<'a>> {
    parts
        .iter()
        .filter_map(|part| match part {
            Primitive::Polygon {
                rings,
                fill: Some(fill),
                stroke: None,
                opacity,
            } => Some((&rings[0][..], fill.as_str(), *opacity)),
            _ => None,
        })
        .collect()
}

/// On a screen a level or upright line that is an even number of pixels wide has its middle
/// between two rows of pixels, so that it covers whole rows, and one an odd number wide has
/// its middle on the middle of a row; either way it has moved by no more than half a pixel
/// from where a page would have it (found in the coverage report of 10 December 2026,
/// release 0.10.0, step 49a3).
#[test]
fn on_a_screen_a_line_covers_whole_rows_of_pixels_whatever_its_width() {
    let (screen, unsharpened) = screen_and_unsharpened();
    // Level lines of two pixels and of one, upright lines of four and of three.
    let scene = scene_with(
        small("d"),
        &[(Aesthetic::X, "dose"), (Aesthetic::Y, "response")],
        Coord::Cartesian,
        vec![
            layer_of(Mark::Points),
            rule(Mark::Hline, 5.0, 2.0 * SCREEN_PIXEL),
            rule(Mark::Hline, 7.0, SCREEN_PIXEL),
            rule(Mark::Vline, 3.0, 4.0 * SCREEN_PIXEL),
            rule(Mark::Vline, 4.0, 3.0 * SCREEN_PIXEL),
        ],
    );
    let sharp = layout(&scene, Size::OneColumn, &screen).unwrap();
    let plain = layout(&scene, Size::OneColumn, &unsharpened).unwrap();
    for (name, level, pixels) in [
        ("layer:2", true, 2.0),
        ("layer:3", true, 1.0),
        ("layer:4", false, 4.0),
        ("layer:5", false, 3.0),
    ] {
        let (from, to, width) = the_line(&called(&sharp, name));
        let (was, _, _) = the_line(&called(&plain, name));
        assert_eq!(width, pixels * SCREEN_PIXEL, "{name}");
        // Where its middle is, across its length; and its ends, along it.
        let (middle, before, ends) = if level {
            assert_eq!(from.1, to.1, "{name}");
            (from.1, was.1, (from.0, to.0))
        } else {
            assert_eq!(from.0, to.0, "{name}");
            (from.0, was.0, (from.1, to.1))
        };
        if pixels % 2.0 == 0.0 {
            assert!(off_an_edge(middle) < 1e-9, "{name}: {middle}");
        } else {
            assert!(off_a_middle(middle) < 1e-9, "{name}: {middle}");
        }
        assert!(off_an_edge(ends.0) < 1e-9 && off_an_edge(ends.1) < 1e-9);
        assert!(
            (middle - before).abs() <= SCREEN_PIXEL / 2.0 + 1e-9,
            "{name}: {before} to {middle}"
        );
        // A page has it at its place, which is on no pixel.
        assert!(off_an_edge(before) > 1e-6 && off_a_middle(before) > 1e-6);
    }
}

/// A bar too short for a pixel is a pixel long on a screen, where it would be lost between
/// two: laid along the page, the bar of 1 beside one of 1,000 starts on the edge the other
/// starts on and reaches one pixel from it, towards its value (found in the coverage report
/// of 10 December 2026, release 0.10.0, step 49a3).
#[test]
fn on_a_screen_a_bar_too_short_for_a_pixel_is_one_pixel_long() {
    let (screen, unsharpened) = screen_and_unsharpened();
    let far = frame(
        "f",
        vec![
            ("g", zeff_columns::Column::strs(["a", "b"].map(Some))),
            ("v", numbers(&[1.0, 1000.0])),
        ],
    );
    let scene = scene_with(
        far,
        &[(Aesthetic::X, "g"), (Aesthetic::Y, "v")],
        Coord::Flip,
        vec![PlotLayer {
            width: Some(0.9),
            ..layer_of(Mark::Bars(Arrangement::Stack))
        }],
    );
    let ends = |drawing: &Drawing| -> Vec<(f64, f64)> {
        filled(&called(drawing, "layer:1"))
            .iter()
            .map(|(corners, _, _)| {
                corners.iter().fold((f64::MAX, f64::MIN), |(lo, hi), c| {
                    (lo.min(c.0), hi.max(c.0))
                })
            })
            .collect()
    };
    let sharp = ends(&layout(&scene, Size::OneColumn, &screen).unwrap());
    let plain = ends(&layout(&scene, Size::OneColumn, &unsharpened).unwrap());
    assert_eq!((sharp.len(), plain.len()), (2, 2));
    // On a page the short bar is there, and thinner than half a pixel.
    let thin = plain[0].1 - plain[0].0;
    assert!(thin > 0.0 && thin < SCREEN_PIXEL / 2.0, "{thin}");
    assert_eq!(plain[0].0, plain[1].0);
    // On a screen the two start on one edge of a pixel, and the short one ends on the next.
    assert_eq!(sharp[0].0, sharp[1].0);
    assert!(off_an_edge(sharp[0].0) < 1e-9 && off_an_edge(sharp[1].1) < 1e-9);
    assert!(
        (sharp[0].1 - sharp[0].0 - SCREEN_PIXEL).abs() < 1e-9,
        "{sharp:?}"
    );
    assert!(sharp[1].1 - sharp[1].0 > 200.0 * SCREEN_PIXEL);
    // The baseline is the row of pixels to the left of that edge.
    let layout_of = layout(&scene, Size::OneColumn, &screen).unwrap();
    let (from, to, width) = the_line(&called(&layout_of, "baseline"));
    assert_eq!(from.0, to.0);
    assert!((sharp[0].0 - from.0 - width / 2.0).abs() < 1e-9);
}

/// What is not level or upright stays where it is on a screen: the area under a line of two
/// rows, four corners with a slanted top, is the one a page has; and a tile that takes its
/// colour from the theme is a plain rectangle of that colour, on the pixels, with neither
/// the tint nor the outline a bar is given (found in the coverage report of 10 December
/// 2026, release 0.10.0, step 49a3).
#[test]
fn on_a_screen_a_slanted_area_stays_and_a_tile_is_plain() {
    let (screen, unsharpened) = screen_and_unsharpened();
    let two = frame(
        "t",
        vec![("x", numbers(&[1.0, 2.0])), ("y", numbers(&[3.0, 5.0]))],
    );
    let scene = scene_with(
        two,
        &[(Aesthetic::X, "x"), (Aesthetic::Y, "y")],
        Coord::Cartesian,
        vec![layer_of(Mark::Area(Stacking::Overlay))],
    );
    let sharp = layout(&scene, Size::OneColumn, &screen).unwrap();
    let plain = layout(&scene, Size::OneColumn, &unsharpened).unwrap();
    let (on_screen, on_page) = (called(&sharp, "layer:1"), called(&plain, "layer:1"));
    assert_eq!(on_screen, on_page);
    let areas = filled(&on_screen);
    assert_eq!(areas.len(), 1);
    let corners = areas[0].0;
    assert_eq!(corners.len(), 4);
    // The top slants, from the first row up to the second; the two sides are upright and
    // the foot is level.
    assert!(corners[0].1 > corners[1].1 && corners[0].0 < corners[1].0);
    assert_eq!(corners[1].0, corners[2].0);
    assert_eq!(corners[2].1, corners[3].1);
    assert_eq!(corners[3].0, corners[0].0);
    // Four tiles, of two arms at two wards.
    let cells = frame(
        "g",
        vec![
            (
                "arm",
                zeff_columns::Column::strs(["p", "q", "p", "q"].map(Some)),
            ),
            (
                "ward",
                zeff_columns::Column::strs(["n", "n", "s", "s"].map(Some)),
            ),
        ],
    );
    let scene = scene_with(
        cells,
        &[(Aesthetic::X, "arm"), (Aesthetic::Y, "ward")],
        Coord::Cartesian,
        vec![layer_of(Mark::Tile)],
    );
    let sharp = layout(&scene, Size::OneColumn, &screen).unwrap();
    let parts = called(&sharp, "layer:1");
    let tiles = filled(&parts);
    // Nothing but the four rectangles: no outline, and no tint.
    assert_eq!((parts.len(), tiles.len()), (4, 4));
    for (corners, fill, opacity) in &tiles {
        assert_eq!((*fill, *opacity), (screen.mark, 1.0));
        assert_eq!(corners.len(), 4);
        for corner in *corners {
            assert!(off_an_edge(corner.0) < 1e-9 && off_an_edge(corner.1) < 1e-9);
        }
    }
    // They share their edges: the first ends where the second starts, and the third stands
    // on the first.
    assert_eq!(tiles[0].0[1], tiles[1].0[0]);
    assert_eq!(tiles[0].0[3], tiles[2].0[0]);
}

/// The area under a density laid along the page stands on an upright foot, at the left of
/// the panel: on a screen the foot is on the edge of a pixel and the baseline is the row of
/// pixels to its left, upright, from the top of the panel to its foot; on a page the same
/// foot is on no pixel (found in the coverage report of 10 December 2026, release 0.10.0,
/// step 49a3).
#[test]
fn on_a_screen_a_density_laid_flat_stands_on_an_upright_edge_of_pixels() {
    let (screen, unsharpened) = screen_and_unsharpened();
    let density = PlotLayer {
        stat: Some(Stat::Density {
            bandwidth: None,
            adjust: 1.0,
            kernel: Kernel::Gaussian,
        }),
        ..layer_of(Mark::Lines)
    };
    let scene = scene_with(
        small("d"),
        &[(Aesthetic::X, "response")],
        Coord::Flip,
        vec![density],
    );
    let sharp = layout(&scene, Size::OneColumn, &screen).unwrap();
    let plain = layout(&scene, Size::OneColumn, &unsharpened).unwrap();
    let foot = |drawing: &Drawing| -> ((f64, f64), (f64, f64), usize) {
        let parts = called(drawing, "layer:1");
        let areas = filled(&parts);
        assert_eq!(areas.len(), 1);
        let (corners, fill, opacity) = areas[0];
        // Tinted in the colour of the theme.
        assert_eq!((fill, opacity), (screen.mark, 0.4));
        (corners[0], corners[corners.len() - 1], corners.len())
    };
    let (first, last, corners) = foot(&sharp);
    // The 512 places of the estimate and the two ends of the foot.
    assert_eq!(corners, 514);
    assert_eq!(first.0, last.0);
    assert!(first.1 > last.1);
    assert!(off_an_edge(first.0) < 1e-9, "{first:?}");
    let (was, was_last, _) = foot(&plain);
    assert_eq!(was.0, was_last.0);
    assert!(off_an_edge(was.0) > 1e-6, "{was:?}");
    assert!((first.0 - was.0).abs() <= SCREEN_PIXEL / 2.0);
    // The rest of the area is where it was.
    assert_eq!((first.1, last.1), (was.1, was_last.1));
    // The baseline: one pixel wide, upright, its right edge the foot of the area, from the
    // top of the panel to its foot. The area stands on nought, which the axis of a density
    // holds with a margin under it, so the line is inside the panel.
    let (from, to, width) = the_line(&called(&sharp, "baseline"));
    assert_eq!(width, SCREEN_PIXEL);
    assert_eq!(from.0, to.0);
    assert!((from.0 + SCREEN_PIXEL / 2.0 - first.0).abs() < 1e-9);
    let (at, _, height, _) = panel_of(&sharp);
    assert_eq!((from.1, to.1), (at.1, at.1 + height));
    assert!(from.0 > at.0);
}

/// Bars laid along the page on an axis the script starts at nought: no place of the axis is
/// below nought, the bars stand on the left edge of the panel, and the baseline is the row
/// of pixels to the left of that edge, upright (found in the coverage report of 10 December
/// 2026, release 0.10.0, step 49a3). Where the axis is left to the plot it holds nought
/// with a margin under it, and the line is inside the panel.
#[test]
fn on_a_screen_bars_laid_flat_from_the_edge_of_the_panel_have_the_baseline_beside_it() {
    let (screen, _) = screen_and_unsharpened();
    let drawn_with = |limits: (Option<f64>, Option<f64>)| -> Drawing {
        let mut plot: Plot = start(
            frame(
                "f",
                vec![
                    ("g", zeff_columns::Column::strs(["a", "b"].map(Some))),
                    ("v", numbers(&[3.0, 5.0])),
                ],
            ),
            vec![mapped(Aesthetic::X, "g"), mapped(Aesthetic::Y, "v")],
            Vec::new(),
        );
        plot.theme = themed(ThemeName::Screen, None);
        plot.coord = Coord::Flip;
        plot.axes = vec![PlotAxis {
            limits,
            ..PlotAxis::of(Aesthetic::Y, AxisKind::Linear)
        }];
        let scene = with_layer(
            &plot,
            PlotLayer {
                width: Some(0.9),
                ..layer_of(Mark::Bars(Arrangement::Stack))
            },
        )
        .1;
        layout(&scene, Size::OneColumn, &screen).unwrap()
    };
    // Where the bars start, where the panel starts, and the baseline.
    let read = |drawing: &Drawing| -> (f64, f64, (f64, f64), (f64, f64)) {
        let parts = called(drawing, "layer:1");
        let bars = filled(&parts);
        assert_eq!(bars.len(), 2);
        let starts: Vec<f64> = bars
            .iter()
            .map(|(corners, _, _)| corners.iter().map(|c| c.0).fold(f64::MAX, f64::min))
            .collect();
        assert_eq!(starts[0], starts[1]);
        let (from, to, width) = the_line(&called(drawing, "baseline"));
        assert_eq!(width, SCREEN_PIXEL);
        let (at, _, height, _) = panel_of(drawing);
        assert_eq!((from.1, to.1), (at.1, at.1 + height));
        (starts[0], at.0, from, to)
    };
    let (foot, left, from, to) = read(&drawn_with((Some(0.0), Some(6.0))));
    assert_eq!(foot, left);
    assert_eq!(from.0, to.0);
    assert!(
        (left - from.0 - SCREEN_PIXEL / 2.0).abs() < 1e-9,
        "{from:?}"
    );
    assert!(off_an_edge(left) < 1e-9);
    // Left to the plot, the axis starts under nought: the bars and the line are inside.
    let (foot, left, from, _) = read(&drawn_with((None, None)));
    assert!(foot > left);
    assert!(
        (foot - from.0 - SCREEN_PIXEL / 2.0).abs() < 1e-9,
        "{from:?}"
    );
}

/// A theme with a baseline that is drawn for a page, on no pixels: the line is exactly where
/// the marks stand, on the foot of the panel under points and on nought under bars (found in
/// the coverage report of 10 December 2026, release 0.10.0, step 49a3). The script's themes
/// have a baseline on a screen alone; a caller of the layout can give one to a page.
#[test]
fn a_baseline_for_a_page_is_exactly_where_the_marks_stand() {
    let (_, unsharpened) = screen_and_unsharpened();
    assert!(unsharpened.baseline.is_some() && unsharpened.pixel.is_none());
    // Points: the foot of the panel, from its left to its right.
    let scene = scene_with(
        small("d"),
        &[(Aesthetic::X, "dose"), (Aesthetic::Y, "response")],
        Coord::Cartesian,
        vec![layer_of(Mark::Points)],
    );
    let drawing = layout(&scene, Size::OneColumn, &unsharpened).unwrap();
    let (at, wide, high, _) = panel_of(&drawing);
    let (from, to, _) = the_line(&called(&drawing, "baseline"));
    assert_eq!(
        (from, to),
        ((at.0, at.1 + high), (at.0 + wide, at.1 + high))
    );
    // Bars: the level they all stand on, which is above the foot of the panel.
    let shops = frame(
        "f",
        vec![
            ("g", zeff_columns::Column::strs(["a", "b"].map(Some))),
            ("v", numbers(&[3.0, 5.0])),
        ],
    );
    let scene = scene_with(
        shops,
        &[(Aesthetic::X, "g"), (Aesthetic::Y, "v")],
        Coord::Cartesian,
        vec![PlotLayer {
            width: Some(0.9),
            ..layer_of(Mark::Bars(Arrangement::Stack))
        }],
    );
    let drawing = layout(&scene, Size::OneColumn, &unsharpened).unwrap();
    let (at, _, high, _) = panel_of(&drawing);
    let (from, to, _) = the_line(&called(&drawing, "baseline"));
    let parts = called(&drawing, "layer:1");
    let bars = filled(&parts);
    assert_eq!(bars.len(), 2);
    for (corners, _, _) in &bars {
        let foot = corners.iter().map(|c| c.1).fold(f64::MIN, f64::max);
        assert_eq!(foot, from.1);
    }
    assert_eq!(from.1, to.1);
    assert!(from.1 < at.1 + high);
}

/// In polar coordinates `screen` sets the title of the vertical axis across, as it does
/// over a panel of the usual kind: level, from the left, in the heavier face, over the
/// labels of the axis, where the themes of print turn it to read upwards beside them. And a
/// circle is not put on the pixels: its spokes slant, and the figure is the one a page
/// has (found in the coverage report of 10 December 2026, release 0.10.0, step 49a3).
#[test]
fn on_a_screen_the_vertical_title_of_a_polar_plot_is_set_across() {
    let (screen, unsharpened) = screen_and_unsharpened();
    let scene = scene_with(
        small("d"),
        &[(Aesthetic::X, "dose"), (Aesthetic::Y, "response")],
        Coord::Polar,
        vec![layer_of(Mark::Points)],
    );
    let words = |drawing: &Drawing| -> Vec<Words> {
        called(drawing, "axis:y")
            .iter()
            .filter_map(|part| match part {
                Primitive::Text {
                    at,
                    anchor,
                    turn,
                    spans,
                    ..
                } => Some((spans[0].text.clone(), *at, *anchor, *turn, spans[0].size)),
                _ => None,
            })
            .collect()
    };
    let sharp = layout(&scene, Size::OneColumn, &screen).unwrap();
    let on_screen = words(&sharp);
    let (labels, title): (Vec<_>, Vec<_>) = on_screen.iter().partition(|word| word.0 != "response");
    assert_eq!(
        labels
            .iter()
            .map(|word| word.0.as_str())
            .collect::<Vec<_>>(),
        ["4", "6", "8", "10"]
    );
    let [(_, at, anchor, turn, size)] = title[..] else {
        panic!("{title:?}");
    };
    assert_eq!(
        (*anchor, *turn, *size),
        (Anchor::Start, 0.0, screen.title_size)
    );
    // Over every label of the axis, starting to the left of where they end, on the page.
    assert!(labels.iter().all(|label| at.1 < label.1.1 - label.4));
    assert!(
        labels
            .iter()
            .all(|label| at.0 < label.1.0 && label.2 == Anchor::End)
    );
    assert!(at.0 >= screen.margin && at.1 > screen.title_size);
    // In `journal` the same title is turned to read upwards.
    let print = layout(&scene, Size::OneColumn, &JOURNAL).unwrap();
    let turned = words(&print);
    let title = turned.iter().find(|word| word.0 == "response").unwrap();
    assert_eq!((title.2, title.3), (Anchor::Middle, 90.0));
    // Nothing of the circle is moved onto the pixels.
    assert_eq!(
        sharp,
        layout(&scene, Size::OneColumn, &unsharpened).unwrap()
    );
    let slanted = called(&sharp, "grid")
        .iter()
        .filter(|part| {
            matches!(part, Primitive::Segment { from, to, .. } if from.0 != to.0 && from.1 != to.1)
        })
        .count();
    assert_eq!(slanted, 4);
}

/// Where every step of a ring ends, counted from the place of its point.
fn ring_from(at: (f64, f64), ring: &Primitive) -> Vec<(f64, f64)> {
    let Primitive::Path { steps, .. } = ring else {
        panic!("a ring is a path: {ring:?}");
    };
    steps
        .iter()
        .filter_map(|step| match step {
            Step::Move(to) | Step::Line(to) | Step::Arc { to, .. } => {
                Some((to.0 - at.0, to.1 - at.1))
            }
            _ => None,
        })
        .collect()
}

/// The ring in the ground round a point of `screen` stands round the point wherever the
/// coordinates put it, and upright as the point is. Until step 49a3 of release 0.10.0 the
/// ring was made before the coordinates were turned: flipped, the ring of a triangle lay on
/// its side round a triangle that stood, and in polar coordinates a ring was wound into a
/// short stroke through its point. So was the ring of a value beyond the whiskers of a box.
#[test]
fn on_a_screen_a_ring_stands_round_its_point_however_the_coordinates_are_turned() {
    let (screen, _) = screen_and_unsharpened();
    // Each point of a drawing with the steps of the ring drawn after it, by its shape.
    let ringed = |coord: Coord, layer: PlotLayer, mappings: &[(Aesthetic, &str)]| {
        let scene = scene_with(small("d"), mappings, coord, vec![layer]);
        let drawing = layout(&scene, Size::OneColumn, &screen).unwrap();
        // The marks of the layer: the keys of a legend are points too, and have no ring.
        let items: Vec<&Item> = every(&drawing)
            .into_iter()
            .filter(|item| item.name.as_deref() == Some("layer:1"))
            .collect();
        let mut found: Vec<(&'static str, Vec<(f64, f64)>)> = Vec::new();
        for (i, item) in items.iter().enumerate() {
            if let Primitive::Point { at, shape, .. } = &item.primitive {
                let next = items.get(i + 1).expect("a ring after the last point");
                assert_eq!(next.name, item.name, "{coord:?}");
                found.push((*shape, ring_from(*at, &next.primitive)));
            }
        }
        found
    };
    let same = |a: &[(f64, f64)], b: &[(f64, f64)]| {
        a.len() == b.len()
            && a.iter()
                .zip(b)
                .all(|(p, q)| (p.0 - q.0).abs() < 1e-9 && (p.1 - q.1).abs() < 1e-9)
    };
    // A cloud of two shapes, a circle and one with corners.
    let cloud = [
        (Aesthetic::X, "dose"),
        (Aesthetic::Y, "response"),
        (Aesthetic::Shape, "arm"),
    ];
    let level = ringed(Coord::Cartesian, layer_of(Mark::Points), &cloud);
    assert_eq!(level.len(), 6);
    let shapes: std::collections::BTreeSet<&str> = level.iter().map(|point| point.0).collect();
    assert_eq!(shapes.len(), 2, "{shapes:?}");
    for coord in [Coord::Flip, Coord::Polar, Coord::Fixed(1.0)] {
        let turned = ringed(coord, layer_of(Mark::Points), &cloud);
        assert_eq!(turned.len(), 6, "{coord:?}");
        for (shape, ring) in &turned {
            let as_level = level
                .iter()
                .find(|point| point.0 == *shape)
                .map(|point| &point.1)
                .unwrap();
            assert!(same(ring, as_level), "{coord:?} {shape}: {ring:?}");
        }
    }
    // A box with a value far beyond its whiskers: its ring is a circle round it.
    let far = frame(
        "d",
        vec![
            (
                "arm",
                Column::strs(["a", "a", "a", "a", "a", "a"].map(Some)),
            ),
            ("response", numbers(&[2.1, 3.9, 6.2, 7.8, 9.0, 31.5])),
        ],
    );
    let boxed = |coord: Coord| {
        let scene = scene_with(
            far.clone(),
            &[(Aesthetic::X, "arm"), (Aesthetic::Y, "response")],
            coord,
            vec![layer_of(Mark::Box(true))],
        );
        let drawing = layout(&scene, Size::OneColumn, &screen).unwrap();
        let items: Vec<&Item> = every(&drawing)
            .into_iter()
            .filter(|item| item.name.as_deref() == Some("layer:1"))
            .collect();
        let (i, at) = items
            .iter()
            .enumerate()
            .find_map(|(i, item)| match &item.primitive {
                Primitive::Point { at, .. } => Some((i, *at)),
                _ => None,
            })
            .expect("a value beyond the whiskers");
        ring_from(at, &items[i + 1].primitive)
    };
    let level = boxed(Coord::Cartesian);
    assert_eq!(level.len(), 3);
    assert!(same(&boxed(Coord::Flip), &level));
    assert!(same(&boxed(Coord::Polar), &level));
}

/// A long title of the vertical axis, set across by `screen`, ends inside the page where the
/// panel stands in the middle of its room (polar or fixed coordinates). It is broken for the
/// width of the page, and until step 49a3 of release 0.10.0 it started over the panel, so
/// that its longer line ran past the right edge. A short title starts over the panel still.
#[test]
fn on_a_screen_a_long_title_set_across_ends_inside_the_page() {
    let (screen, _) = screen_and_unsharpened();
    let long = "response of the patient to the dose that was given in units of the scale";
    let titled = |name: &str, coord: Coord| -> (f64, Vec<(String, f64)>) {
        let data = frame(
            "d",
            vec![
                ("dose", numbers(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0])),
                (name, numbers(&[2.1, 3.9, 6.2, 7.8, 9.0, 11.5])),
            ],
        );
        let scene = scene_with(
            data,
            &[(Aesthetic::X, "dose"), (Aesthetic::Y, name)],
            coord,
            vec![layer_of(Mark::Points)],
        );
        let drawing = layout(&scene, Size::OneColumn, &screen).unwrap();
        let lines = called(&drawing, "axis:y")
            .iter()
            .filter_map(|part| match part {
                Primitive::Text { at, spans, .. } if spans[0].size == screen.title_size => {
                    Some((spans[0].text.clone(), at.0))
                }
                _ => None,
            })
            .collect();
        (drawing.width, lines)
    };
    let wide = |words: &str| {
        f64::from(zeff_plot::font::set(screen.title_face, words).width) * screen.title_size / 1000.0
    };
    for coord in [Coord::Polar, Coord::Fixed(1.0), Coord::Cartesian] {
        let (page, lines) = titled(long, coord);
        assert_eq!(lines.len(), 2, "{coord:?} {lines:?}");
        assert_eq!(
            lines
                .iter()
                .map(|line| line.0.as_str())
                .collect::<Vec<_>>()
                .join(" "),
            long
        );
        for (words, from) in &lines {
            assert!(*from >= screen.margin - 1e-9, "{coord:?} {words}");
            assert!(
                from + wide(words) <= page - screen.margin + 1e-9,
                "{coord:?}: `{words}` from {from} is {} wide on a page of {page}",
                wide(words)
            );
        }
        // The lines start at one place.
        assert_eq!(lines[0].1, lines[1].1);
    }
    // A short title over a circle starts over the panel, further in than the margin.
    let (_, short) = titled("response", Coord::Polar);
    let [(_, from)] = &short[..] else {
        panic!("{short:?}");
    };
    assert!(*from > screen.margin + 10.0, "{from}");
}
