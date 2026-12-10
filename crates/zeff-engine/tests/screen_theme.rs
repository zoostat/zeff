//! The theme `screen` (open decisions #349 and #363; release 0.10.0, step 48c1): six figures
//! of a small frame, drawn in its light and its dark form. The drawings are stored and read;
//! the frame and the colours are also read here one by one, so that what the theme promises
//! is said in the test and not only held in a stored file.

use std::path::Path;
use std::rc::Rc;

use zeff_core::value::{Plot, ThemeName};
use zeff_engine::VERSION;
use zeff_engine::control::Control;
use zeff_engine::fs::MemoryFileSystem;
use zeff_engine::project::Project;
use zeff_engine::run::{RunOptions, run_script, run_script_showing};
use zeff_plot::drawing::{Drawing, Primitive};
use zeff_plot::font::FaceName;

/// Twelve rows: a dose and a response, an arm of two groups, a year, and a ward of eight.
const DATA: &str = "let d = frame(
    dose = [1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0, 4.5, 5.0, 5.5, 6.0, 6.5],
    response = [2.1, 2.9, 3.2, 4.4, 4.1, 5.6, 5.9, 6.1, 7.4, 7.2, 8.8, 18.5],
    arm = [\"a\", \"b\", \"a\", \"b\", \"a\", \"b\", \"a\", \"b\", \"a\", \"b\", \"a\", \"b\"],
    year = [2018, 2018, 2019, 2019, 2020, 2020, 2021, 2021, 2022, 2022, 2023, 2023],
    ward = [\"w1\", \"w2\", \"w3\", \"w4\", \"w5\", \"w6\", \"w7\", \"w8\", \"w1\", \"w2\", \"w3\", \"w4\"]
).label(response, \"Response after the course\")
";

/// The six figures of the drawing the owner approved, by the names used here.
const FIGURES: [(&str, &str); 6] = [
    ("scatter", "d.scatter(dose, response, fit: linear)"),
    ("bars", "d.bar(arm)"),
    ("boxes", "d.boxplot(response, group: arm)"),
    ("histogram", "d.histogram(response, bins: 4)"),
    ("density", "d.density(response)"),
    ("lines", "d.line(year, response, color: arm)"),
];

fn project() -> (MemoryFileSystem, Project) {
    let fs = MemoryFileSystem::new();
    fs.add_file(
        "/p/zeff.toml",
        format!("[project]\nname = \"p\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\n"),
    );
    let project = Project::open(&fs, Path::new("/p")).unwrap();
    (fs, project)
}

/// The plots the statements of `script` make.
fn plots(script: &str) -> Vec<Rc<Plot>> {
    let (fs, project) = project();
    let (outcome, showing) = run_script_showing(
        &fs,
        &project,
        "scripts/main.zeff",
        script,
        &RunOptions::default(),
        &Control::new(),
        None,
    );
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    showing.plots.into_iter().map(|made| made.plot).collect()
}

/// The six figures, each with `more` written after it.
fn six(more: &str) -> Vec<(&'static str, Rc<Plot>)> {
    let script: String = FIGURES
        .iter()
        .map(|(_, call)| format!("{call}{more}\n"))
        .collect();
    let made = plots(&format!("{DATA}{script}"));
    assert_eq!(made.len(), FIGURES.len());
    FIGURES.iter().map(|(name, _)| *name).zip(made).collect()
}

/// A plot laid out on a page of 480 by 320 pixels of a screen, which is 360 by 240 points, in
/// the theme its script gives.
fn drawn(plot: &Plot) -> Drawing {
    zeff_plot::figure::drawing_at(plot, 360.0, 240.0, None, None).expect("a figure")
}

/// A drawing as text, a line too long to read cut in its middle: a curve of several hundred
/// places keeps its first and its last, and its colours, which end the line.
fn read(drawing: &Drawing) -> String {
    drawing
        .describe()
        .lines()
        .map(|line| {
            let count = line.chars().count();
            if count <= 260 {
                return format!("{line}\n");
            }
            let head: String = line.chars().take(120).collect();
            let tail: String = line.chars().skip(count - 110).collect();
            format!("{head} … {count} characters … {tail}\n")
        })
        .collect()
}

/// A straight line of a drawing: where it runs from and to, its colour and its width.
type Line = ((f64, f64), (f64, f64), String, f64);

/// A text of a drawing: its words, where it starts, its turn, its face and its colour.
type Words = (String, (f64, f64), f64, FaceName, String);

/// The straight lines of a drawing that carry `name`.
fn lines_named(drawing: &Drawing, name: &str) -> Vec<Line> {
    drawing
        .primitives()
        .into_iter()
        .filter(|item| item.name.as_deref() == Some(name))
        .filter_map(|item| match &item.primitive {
            Primitive::Segment {
                from, to, stroke, ..
            } => Some((*from, *to, stroke.colour.clone(), stroke.width)),
            _ => None,
        })
        .collect()
}

/// The texts of a drawing that carry `name`.
fn texts_named(drawing: &Drawing, name: &str) -> Vec<Words> {
    drawing
        .primitives()
        .into_iter()
        .filter(|item| item.name.as_deref() == Some(name))
        .filter_map(|item| match &item.primitive {
            Primitive::Text {
                at, turn, spans, ..
            } => Some((
                spans.iter().map(|span| span.text.as_str()).collect(),
                *at,
                *turn,
                spans[0].face,
                spans[0].colour.clone(),
            )),
            _ => None,
        })
        .collect()
}

/// The panel of a drawing: its left, top, width and height.
fn panel(drawing: &Drawing) -> (f64, f64, f64, f64) {
    drawing
        .primitives()
        .into_iter()
        .find_map(|item| match &item.primitive {
            Primitive::Clip {
                at, width, height, ..
            } if item.name.as_deref() == Some("panel") => Some((at.0, at.1, *width, *height)),
            _ => None,
        })
        .expect("a panel")
}

/// Every colour a drawing is drawn in, as its text names them.
fn colours(drawing: &Drawing) -> Vec<String> {
    let text = drawing.describe();
    let mut found: Vec<String> = text
        .split('#')
        .skip(1)
        .filter_map(|rest| rest.get(..6))
        .filter(|six| six.chars().all(|c| c.is_ascii_hexdigit()))
        .map(|six| format!("#{six}"))
        .collect();
    found.sort();
    found.dedup();
    found
}

/// What the two forms of the theme are drawn in: the ground, the ink of titles, the ink of
/// numbers, the gridlines, the baseline, and the colour of a mark with none mapped.
struct Form {
    more: &'static str,
    ground: &'static str,
    titles: &'static str,
    numbers: &'static str,
    grid: &'static str,
    baseline: &'static str,
    mark: &'static str,
}

const LIGHT: Form = Form {
    more: ".theme(screen)",
    ground: "#FFFFFF",
    titles: "#1F2330",
    numbers: "#3D4250",
    grid: "#E8EAEF",
    baseline: "#A7ADB9",
    mark: "#0072B2",
};

const DARK: Form = Form {
    more: ".theme(screen, mode: dark)",
    ground: "#15171D",
    titles: "#ECEEF2",
    numbers: "#C3C8D2",
    grid: "#2A2E38",
    baseline: "#5B6272",
    mark: "#56B4E9",
};

/// The frame of the six figures in one form, read part by part.
fn the_frame_is_that_of_the_drawing(form: &Form) {
    for (name, plot) in six(form.more) {
        let drawing = drawn(&plot);
        let (left, top, width, height) = panel(&drawing);
        let (right, foot) = (left + width, top + height);
        // The ground is the whole page, in the colour of the form.
        let ground = drawing.primitives()[0];
        assert_eq!(ground.name.as_deref(), Some("background"), "{name}");
        assert!(
            matches!(&ground.primitive, Primitive::Rectangle { fill: Some(fill), .. } if fill == form.ground),
            "{name}"
        );
        // No line of an axis and no tick: an axis is its labels and its title alone.
        for axis in ["axis:x", "axis:y"] {
            assert!(lines_named(&drawing, axis).is_empty(), "{name} {axis}");
            assert!(
                drawing
                    .primitives()
                    .iter()
                    .filter(|item| item.name.as_deref() == Some(axis))
                    .all(|item| matches!(item.primitive, Primitive::Text { .. })),
                "{name} {axis}"
            );
        }
        // Gridlines one pixel of a screen wide, in the colour of the form: level ones at the
        // breaks of the vertical axis, which is of numbers in all six, and upright ones
        // under the cloud of points alone.
        let grid = lines_named(&drawing, "grid");
        assert!(
            grid.iter()
                .all(|line| line.2 == form.grid && line.3 == 0.75),
            "{name}"
        );
        let level = grid.iter().filter(|line| line.0.1 == line.1.1).count();
        let upright = grid.iter().filter(|line| line.0.0 == line.1.0).count();
        assert_eq!(level + upright, grid.len(), "{name}");
        assert_eq!(
            level,
            texts_named(&drawing, "axis:y").len() - 1,
            "{name}: a level gridline at each break of the vertical axis"
        );
        if name == "scatter" {
            assert_eq!(
                upright,
                texts_named(&drawing, "axis:x").len() - 1,
                "{name}: an upright gridline at each break of the horizontal axis"
            );
        } else {
            assert_eq!(upright, 0, "{name}");
        }
        // One baseline across the panel: at its foot, and at zero under bars.
        let baseline = lines_named(&drawing, "baseline");
        assert_eq!(baseline.len(), 1, "{name}");
        let (from, to, colour, wide) = &baseline[0];
        assert_eq!((colour.as_str(), *wide), (form.baseline, 0.75), "{name}");
        assert_eq!((from.0, to.0), (left, right), "{name}");
        assert_eq!(from.1, to.1, "{name}");
        if name == "bars" || name == "histogram" {
            // The gridline at zero is where the bars stand, above the foot of the panel.
            let zero = grid
                .iter()
                .filter(|line| line.0.1 == line.1.1)
                .map(|line| line.0.1)
                .fold(f64::MIN, f64::max);
            assert_eq!(from.1, zero, "{name}");
            assert!(from.1 < foot, "{name}");
        } else {
            assert_eq!(from.1, foot, "{name}");
        }
        // The title of the vertical axis is set across, over the panel, from the margin;
        // the titles are in the heavier face and the ink of titles, the numbers in theirs.
        let up = texts_named(&drawing, "axis:y");
        let (words, at, turn, face, colour) = up.last().expect("a title");
        assert!(
            ["Response after the course", "count", "density"].contains(&words.as_str()),
            "{name}: {words}"
        );
        assert_eq!(*turn, 0.0, "{name}");
        assert!(at.1 < top && at.0 < left, "{name}");
        assert_eq!(
            (*face, colour.as_str()),
            (FaceName::SansSemiBold, form.titles)
        );
        let across = texts_named(&drawing, "axis:x");
        let (_, below, _, face, colour) = across.last().expect("a title");
        assert!(below.1 > foot, "{name}");
        assert_eq!(
            (*face, colour.as_str()),
            (FaceName::SansSemiBold, form.titles)
        );
        for (_, _, turn, face, colour) in
            up[..up.len() - 1].iter().chain(&across[..across.len() - 1])
        {
            assert_eq!(*turn, 0.0, "{name}");
            assert_eq!(
                (*face, colour.as_str()),
                (FaceName::Sans, form.numbers),
                "{name}"
            );
        }
        // A mark with no colour mapped is in the one colour of the form; the lines by arm
        // are in the first two of the eight, and the boxes, which have an outline and no
        // colour until step 48c2, in the ink of the titles on the ground.
        let drawn_in = colours(&drawing);
        let marks: Vec<&str> = drawn_in
            .iter()
            .map(String::as_str)
            .filter(|colour| {
                ![
                    form.ground,
                    form.titles,
                    form.numbers,
                    form.grid,
                    form.baseline,
                ]
                .contains(colour)
            })
            .collect();
        match name {
            "lines" => assert_eq!(marks, ["#56B4E9", "#E69F00"], "{name}"),
            "boxes" => assert!(marks.is_empty(), "{name}: {marks:?}"),
            _ => assert_eq!(marks, [form.mark], "{name}"),
        }
    }
}

#[test]
fn the_frame_and_the_colours_of_the_light_form() {
    the_frame_is_that_of_the_drawing(&LIGHT);
}

#[test]
fn the_frame_and_the_colours_of_the_dark_form() {
    the_frame_is_that_of_the_drawing(&DARK);
}

/// The drawings themselves, stored: what a later change to the layout is read against.
#[test]
fn the_six_figures_are_drawn_as_stored_in_both_forms() {
    for (form, stored) in [(&LIGHT, "light"), (&DARK, "dark")] {
        for (name, plot) in six(form.more) {
            insta::assert_snapshot!(format!("screen_{stored}_{name}"), read(&drawn(&plot)));
        }
    }
}

/// The two forms differ in their colours and in nothing else: every mark, line and word
/// stands where it stood.
#[test]
fn the_dark_form_moves_nothing() {
    let pairs = [
        (LIGHT.ground, DARK.ground),
        (LIGHT.titles, DARK.titles),
        (LIGHT.numbers, DARK.numbers),
        (LIGHT.grid, DARK.grid),
        (LIGHT.baseline, DARK.baseline),
        (LIGHT.mark, DARK.mark),
    ];
    for ((name, light), (_, dark)) in six(LIGHT.more).into_iter().zip(six(DARK.more)) {
        if name == "lines" {
            // Sky blue is the second of the mapped colours and the dark form's own colour.
            continue;
        }
        let mut recoloured = drawn(&light).describe();
        for (from, to) in pairs {
            recoloured = recoloured.replace(from, to);
        }
        assert_eq!(recoloured, drawn(&dark).describe(), "{name}");
    }
}

/// Bars that lie along the page: the gridlines are upright, at the breaks of the counts;
/// the categories up the side have none; and the baseline is the upright line at zero.
#[test]
fn bars_laid_flat_have_upright_gridlines_and_an_upright_baseline() {
    let made = plots(&format!("{DATA}d.bar(arm).coord(flip).theme(screen)\n"));
    let drawing = drawn(&made[0]);
    let (left, top, width, height) = panel(&drawing);
    let grid = lines_named(&drawing, "grid");
    assert!(!grid.is_empty() && grid.iter().all(|line| line.0.0 == line.1.0));
    // The names of the axes are the data's: the counts are `y`, drawn along the foot.
    assert_eq!(grid.len(), texts_named(&drawing, "axis:y").len() - 1);
    let baseline = lines_named(&drawing, "baseline");
    assert_eq!(baseline.len(), 1);
    let (from, to, ..) = &baseline[0];
    assert_eq!(from.0, to.0);
    assert_eq!((from.1, to.1), (top, top + height));
    // At zero, which is the first of the upright gridlines, inside the panel.
    let zero = grid.iter().map(|line| line.0.0).fold(f64::MAX, f64::min);
    assert_eq!(from.0, zero);
    assert!(from.0 > left && from.0 < left + width);
    // The title of the categories is set across, over the panel.
    let up = texts_named(&drawing, "axis:x");
    let (words, at, turn, ..) = up.last().unwrap();
    assert_eq!((words.as_str(), *turn), ("arm", 0.0));
    assert!(at.1 < top);
}

/// Eight groups take the eight colours in their order; in the dark form the last, black,
/// is drawn nearly white, in the marks and in the keys of the legend.
#[test]
fn the_black_of_the_mapped_colours_is_nearly_white_on_the_dark_ground() {
    let made = plots(&format!(
        "{DATA}let p = d.plot(x: dose, y: response, color: ward).points()\np.theme(screen)\np.theme(screen, mode: dark)\n"
    ));
    // The `let` makes the first plot of the run; the two that follow are the themed ones.
    let (light, dark) = (drawn(&made[1]), drawn(&made[2]));
    let (light, dark) = (colours(&light), colours(&dark));
    assert!(light.contains(&"#000000".to_string()), "{light:?}");
    assert!(!dark.contains(&"#000000".to_string()), "{dark:?}");
    assert!(dark.contains(&"#F1F2F5".to_string()), "{dark:?}");
    // The other seven are the same in both.
    for colour in [
        "#E69F00", "#56B4E9", "#009E73", "#F0E442", "#0072B2", "#D55E00", "#CC79A7",
    ] {
        assert!(light.contains(&colour.to_string()), "{colour} in light");
        assert!(dark.contains(&colour.to_string()), "{colour} in dark");
    }
    // A colour the script names is the script's: black stays black.
    let made = plots(&format!(
        "{DATA}d.plot(x: dose, y: response).points(color: \"#000000\").theme(screen, mode: dark)\n"
    ));
    assert!(colours(&drawn(&made[0])).contains(&"#000000".to_string()));
}

/// A title of the vertical axis too long for one line is broken along the page, and the
/// panel starts lower by a line for it; the horizontal title keeps its place.
#[test]
fn a_long_vertical_title_is_broken_over_the_panel() {
    let short = plots(&format!("{DATA}d.scatter(dose, response).theme(screen)\n"));
    let long = plots(&format!(
        "{DATA}d.label(response, \"Response after the course of treatment, measured by the nurse of the ward on the morning of the seventh day\").scatter(dose, response).theme(screen)\n"
    ));
    let (short, long) = (drawn(&short[0]), drawn(&long[0]));
    let lines = |drawing: &Drawing| {
        texts_named(drawing, "axis:y")
            .into_iter()
            .filter(|text| text.3 == FaceName::SansSemiBold)
            .collect::<Vec<_>>()
    };
    let (one, two) = (lines(&short), lines(&long));
    assert_eq!(one.len(), 1);
    assert_eq!(two.len(), 2);
    // Both lines start at the margin, the second a line under the first.
    assert_eq!(two[0].1.0, two[1].1.0);
    let line = two[1].1.1 - two[0].1.1;
    assert!(line > 10.0 && line < 16.0, "{line}");
    // The last line stands where the one line stood, measured from the panel.
    assert!((panel(&long).1 - panel(&short).1 - line).abs() < 1e-9);
    assert!(((panel(&long).1 - two[1].1.1) - (panel(&short).1 - one[0].1.1)).abs() < 1e-9);
}

/// The size of the type: 10 points for the titles of the axes where the script gives none,
/// and every size in proportion to the one it gives.
#[test]
fn the_base_size_is_ten_points_and_follows_the_script() {
    let made = plots(&format!(
        "{DATA}let p = d.scatter(dose, response)\np.theme(screen)\np.theme(screen, base_size: 15)\n"
    ));
    let sizes = |plot: &Plot| {
        let drawing = drawn(plot);
        let grid = lines_named(&drawing, "grid")[0].3;
        let sizes: Vec<f64> = drawing
            .primitives()
            .into_iter()
            .filter(|item| item.name.as_deref() == Some("axis:x"))
            .filter_map(|item| match &item.primitive {
                Primitive::Text { spans, .. } => Some(spans[0].size),
                _ => None,
            })
            .collect();
        (sizes[0], *sizes.last().unwrap(), grid)
    };
    let (label, title, grid) = sizes(&made[1]);
    assert_eq!(title, 10.0);
    assert!((label - 80.0 / 9.0).abs() < 1e-12, "{label}");
    assert_eq!(grid, 0.75);
    let (label, title, grid) = sizes(&made[2]);
    assert_eq!(title, 15.0);
    assert!((label - 120.0 / 9.0).abs() < 1e-12, "{label}");
    assert_eq!(grid, 1.125);
}

/// The dark form is `screen`'s alone until the themes of print have theirs (#142), and a
/// plot says its theme and its form on its last line.
#[test]
fn the_dark_form_of_another_theme_is_refused_and_the_plot_says_its_form() {
    let (fs, project) = project();
    for theme in ["journal", "minimal", "slide"] {
        let outcome = run_script(
            &fs,
            &project,
            "scripts/main.zeff",
            &format!("{DATA}d.scatter(dose, response).theme({theme}, mode: dark)\n"),
        );
        assert_eq!(outcome.exit_code, 1, "{theme}");
        assert!(
            outcome.output.stderr.contains(&format!(
                "error[Z0401]: `mode: dark` of `theme` is the dark form of `screen`, and `{theme}` has none"
            )),
            "{}",
            outcome.output.stderr
        );
    }
    // The light form of any theme may be written out.
    let outcome = run_script(
        &fs,
        &project,
        "scripts/main.zeff",
        &format!(
            "{DATA}let p = d.scatter(dose, response)\np.theme(minimal, mode: light)\np.theme(screen)\np.theme(screen, mode: dark, base_size: 12)\n"
        ),
    );
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let last: Vec<&str> = outcome
        .output
        .stdout
        .lines()
        .filter(|line| line.starts_with("theme: "))
        .collect();
    assert_eq!(
        last,
        [
            "theme: minimal",
            "theme: screen",
            "theme: screen, dark, base size 12"
        ]
    );
    // The plot knows its theme, its form, and that its script gave them.
    let made = plots(&format!(
        "{DATA}let p = d.scatter(dose, response)\np\np.theme(screen, mode: dark)\np.theme(journal)\n"
    ));
    assert!(!made[1].themed && made[1].theme.name == ThemeName::Journal);
    assert!(made[2].themed && made[2].theme.name == ThemeName::Screen);
    assert_eq!(made[2].theme.mode.name(), "dark");
    assert!(made[3].themed && made[3].theme.name == ThemeName::Journal);
}
