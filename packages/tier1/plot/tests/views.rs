//! A kept plot under a view (open decision #350, points 3, 4 and 7; release 0.11.0, step
//! 39a): limits along the axes, the other axis fitted to the marks in sight, and the groups
//! of switched-off keys taken out, with nothing computed again. The scene of a view is the
//! scene of the same plot with the same limits written in its script, and a fitted axis has
//! the limits of a plot of the rows in sight alone.

mod common;

use common::*;
use proptest::prelude::*;
use zeff_columns::Column;
use zeff_core::value::{
    Aesthetic, Arrangement, AxisKind, BinRule, BinScale, FacetScales, Frame, Mark, Plot, PlotAxis,
    PlotFacet, PlotLayer, Stat,
};
use zeff_plot::drawing::{Item, Primitive};
use zeff_plot::layout::{JOURNAL, Size, layout, layout_placed};
use zeff_plot::scale::share;
use zeff_plot::scene::{Layer, Paint, ScaleKind, Scene, scene, start, with_layer};
use zeff_plot::view::{View, viewed};

fn texts(values: &[&str]) -> Column {
    Column::strs(values.iter().map(|v| Some(*v)))
}

/// Twelve rows in three groups: `x` from 1 to 12, `y` rising with a wave, `g` in turn.
fn twelve() -> Frame {
    let x: Vec<f64> = (1..=12).map(f64::from).collect();
    let y: Vec<f64> = (1..=12)
        .map(|i| f64::from(i) * 2.0 + f64::from(i % 3) * 5.0)
        .collect();
    let g: Vec<&str> = (1..=12)
        .map(|i| match i % 3 {
            0 => "a",
            1 => "b",
            _ => "c",
        })
        .collect();
    frame(
        "d",
        vec![("x", numbers(&x)), ("y", numbers(&y)), ("g", texts(&g))],
    )
}

/// The rows of `twelve` whose `x` is from `lower` to `upper` and whose group is not `out`.
fn some_of_twelve(lower: f64, upper: f64, out: Option<&str>) -> Frame {
    let kept: Vec<i32> = (1..=12)
        .filter(|i| f64::from(*i) >= lower && f64::from(*i) <= upper)
        .filter(|i| {
            let group = match i % 3 {
                0 => "a",
                1 => "b",
                _ => "c",
            };
            Some(group) != out
        })
        .collect();
    let x: Vec<f64> = kept.iter().map(|i| f64::from(*i)).collect();
    let y: Vec<f64> = kept
        .iter()
        .map(|i| f64::from(*i) * 2.0 + f64::from(i % 3) * 5.0)
        .collect();
    frame("d", vec![("x", numbers(&x)), ("y", numbers(&y))])
}

fn scatter(frame: Frame, colour: bool) -> Plot {
    let mut mappings = vec![mapped(Aesthetic::X, "x"), mapped(Aesthetic::Y, "y")];
    if colour {
        mappings.push(mapped(Aesthetic::Color, "g"));
    }
    let plot: Plot = start(frame, mappings, Vec::new());
    with_layer(&plot, points(1.0)).0
}

/// `plot` with limits written as a script writes them: the last thing said of the axis.
fn with_limits(plot: &Plot, aesthetic: Aesthetic, limits: (f64, f64)) -> Plot {
    let mut next = plot.clone();
    let mut axis = plot
        .axis_setting(aesthetic)
        .cloned()
        .unwrap_or(PlotAxis::of(aesthetic, AxisKind::Linear));
    axis.limits = (Some(limits.0), Some(limits.1));
    next.axes.retain(|axis| axis.aesthetic != aesthetic);
    next.axes.push(axis);
    next
}

fn limits_of(scene: &Scene, id: &str) -> (f64, f64) {
    scene.scale(id).unwrap().limits
}

#[test]
fn the_limits_of_a_view_are_those_a_script_writes() {
    let plot = scatter(twelve(), true);
    let view = View {
        x: Some((2.5, 8.5)),
        y: Some((0.0, 30.0)),
        ..View::default()
    };
    let seen = viewed(&plot, &view).unwrap();
    let written = with_limits(
        &with_limits(&plot, Aesthetic::X, (2.5, 8.5)),
        Aesthetic::Y,
        (0.0, 30.0),
    );
    assert_eq!(seen.scene, scene(&written));
    assert_eq!(seen.plot.axes, written.axes);
    assert_eq!(seen.limits, (Some((2.5, 8.5)), Some((0.0, 30.0))));
    // The limits are the range in sight exactly, with breaks chosen for it, and the marks
    // beyond are counted, as for a script.
    assert_eq!(limits_of(&seen.scene, "x"), (2.5, 8.5));
    assert_eq!(
        seen.scene.scale("x").unwrap().breaks,
        [3.0, 4.0, 5.0, 6.0, 7.0, 8.0]
    );
    assert!(
        seen.scene.notes.iter().any(|note| note
            == "6 marks beyond the limits of the `x` axis are cut off at the edge of the panel"),
        "{:?}",
        seen.scene.notes
    );
    // No mark is dropped and none is changed: the layers are those of the plot.
    let base = scene(&plot);
    assert_eq!(seen.scene.panels[0].layers, base.panels[0].layers);
    // A view that asks nothing gives the plot as it is.
    let plain = viewed(&plot, &View::default()).unwrap();
    assert_eq!(plain.scene, base);
    assert_eq!(plain.limits, (None, None));
}

#[test]
fn a_view_keeps_what_the_script_said_of_the_axis() {
    // A log axis with its own breaks and labels: the view changes the limits alone.
    let mut plot = scatter(twelve(), false);
    plot.axes.push(PlotAxis {
        breaks: Some(vec![5.0, 10.0, 20.0, 40.0]),
        labels: Some(
            ["five", "ten", "twenty", "forty"]
                .map(str::to_string)
                .to_vec(),
        ),
        ..PlotAxis::of(Aesthetic::Y, AxisKind::Log)
    });
    let seen = viewed(
        &plot,
        &View {
            y: Some((8.0, 30.0)),
            ..View::default()
        },
    )
    .unwrap();
    let y = seen.scene.scale("y").unwrap();
    assert_eq!(y.kind, ScaleKind::Log);
    assert_eq!(y.limits, (8.0, 30.0));
    assert_eq!(y.breaks, [10.0, 20.0]);
    assert_eq!(y.labels, ["ten", "twenty"]);
    assert_eq!(
        seen.scene,
        scene(&with_limits(&plot, Aesthetic::Y, (8.0, 30.0)))
    );
    // A limit the scale has no place for is refused in plain words.
    assert_eq!(
        viewed(
            &plot,
            &View {
                y: Some((0.0, 30.0)),
                ..View::default()
            }
        )
        .unwrap_err(),
        "a limit of 0 has no place on the `y` axis, since a log scale has the values above 0"
    );
}

#[test]
fn the_other_axis_is_fitted_to_the_marks_in_sight() {
    let plot = scatter(twelve(), true);
    let view = View {
        x: Some((3.5, 8.5)),
        fit: true,
        ..View::default()
    };
    let seen = viewed(&plot, &view).unwrap();
    // The limits of `y` are those of a plot of the rows in sight alone: rows 4 to 8.
    let alone = scene(&scatter(some_of_twelve(3.5, 8.5, None), false));
    let fitted = limits_of(&alone, "y");
    assert_eq!(limits_of(&seen.scene, "y"), fitted);
    assert_eq!(seen.limits, (Some((3.5, 8.5)), Some(fitted)));
    // The lowest `y` in sight is 12 and the highest 26, with a twentieth of their
    // difference, 0.7, beyond each.
    assert_eq!(fitted, zeff_plot::scale::limits(Some((12.0, 26.0))));
    assert!((fitted.0 - 11.3).abs() < 1e-12 && (fitted.1 - 26.7).abs() < 1e-12);
    // Written in a script, the fitted limits give the same scene.
    let written = with_limits(
        &with_limits(&plot, Aesthetic::X, (3.5, 8.5)),
        Aesthetic::Y,
        fitted,
    );
    assert_eq!(seen.scene, scene(&written));
    // Without `fit` the other axis stays as it was.
    let unfitted = viewed(
        &plot,
        &View {
            fit: false,
            ..view.clone()
        },
    )
    .unwrap();
    assert_eq!(
        limits_of(&unfitted.scene, "y"),
        limits_of(&scene(&plot), "y")
    );
    assert_eq!(unfitted.limits, (Some((3.5, 8.5)), None));
    // Along the other way: `x` fitted to the marks whose `y` is in sight.
    let seen = viewed(
        &plot,
        &View {
            y: Some((20.0, 40.0)),
            fit: true,
            ..View::default()
        },
    )
    .unwrap();
    // `y` is from 20 to 40 in rows 5, 8, 10, 11 and 12: `x` from 5 to 12.
    assert_eq!(limits_of(&seen.scene, "x"), (5.0 - 0.35, 12.0 + 0.35));
    // With limits along both axes there is nothing to fit.
    let both = viewed(
        &plot,
        &View {
            x: Some((1.0, 4.0)),
            y: Some((0.0, 100.0)),
            fit: true,
            ..View::default()
        },
    )
    .unwrap();
    assert_eq!(limits_of(&both.scene, "y"), (0.0, 100.0));
    // With no mark in sight the other axis stays as it was.
    let none = viewed(
        &plot,
        &View {
            x: Some((3.2, 3.8)),
            fit: true,
            ..View::default()
        },
    )
    .unwrap();
    assert_eq!(limits_of(&none.scene, "y"), limits_of(&scene(&plot), "y"));
    assert_eq!(none.limits, (Some((3.2, 3.8)), None));
}

/// The marks of a layer whose colour is not at `place`, by a filter of the test's own.
fn without(layer: &Layer, place: f64) -> (Vec<f64>, Vec<f64>, Vec<usize>) {
    let Paint::Scaled(colours) = &layer.color else {
        panic!("a layer coloured by a scale");
    };
    let kept: Vec<usize> = (0..layer.x.len())
        .filter(|at| colours[*at] != place)
        .collect();
    (
        kept.iter().map(|at| layer.x[*at]).collect(),
        kept.iter().map(|at| layer.y[*at]).collect(),
        kept.iter().map(|at| layer.rows[*at]).collect(),
    )
}

#[test]
fn a_hidden_key_takes_its_marks_out_and_leaves_the_others_as_they_were() {
    let plot = scatter(twelve(), true);
    let base = scene(&plot);
    assert_eq!(base.scale("color").unwrap().labels, ["a", "b", "c"]);
    let view = View {
        hidden: vec![("color".to_string(), 2)],
        ..View::default()
    };
    let seen = viewed(&plot, &view).unwrap();
    let (was, now) = (&base.panels[0].layers[0], &seen.scene.panels[0].layers[0]);
    let (x, y, rows) = without(was, 2.0);
    assert_eq!((&now.x, &now.y, &now.rows), (&x, &y, &rows));
    assert_eq!(now.x.len(), 8);
    // The rows of `b` are 1, 4, 7 and 10.
    assert!(now.rows.iter().all(|row| row % 3 != 1));
    assert_eq!(
        now.color,
        Paint::Scaled(vec![3.0, 1.0, 3.0, 1.0, 3.0, 1.0, 3.0, 1.0])
    );
    // The scales, the axes and the legend are those of the plot: the key stays, and the
    // scene says it is switched off.
    assert_eq!(seen.scene.scales, base.scales);
    assert_eq!(seen.scene.legends, base.legends);
    assert_eq!(seen.scene.hidden, [("color", 2)]);
    assert!(seen.scene.to_json().contains(
        "\"hidden\": [\n    {\n      \"scale\": \"color\",\n      \"place\": 2\n    }\n  ]"
    ));
    assert!(!base.to_json().contains("\"hidden\""));
    // Hiding alone fits nothing, and a fit leaves the hidden group out: with `c` hidden,
    // rows 4, 6 and 7 are in sight from 3.5 to 8.5, their `y` from 12 to 19.
    let seen = viewed(
        &plot,
        &View {
            x: Some((3.5, 8.5)),
            fit: true,
            hidden: vec![("color".to_string(), 3)],
            ..View::default()
        },
    )
    .unwrap();
    let alone = scene(&scatter(some_of_twelve(3.5, 8.5, Some("c")), false));
    assert_eq!(limits_of(&seen.scene, "y"), limits_of(&alone, "y"));
    assert_eq!(limits_of(&seen.scene, "y"), (12.0 - 0.35, 19.0 + 0.35));
    // Every key hidden leaves a panel with no mark, and its axes as they were.
    let seen = viewed(
        &plot,
        &View {
            hidden: (1..=3).map(|place| ("color".to_string(), place)).collect(),
            ..View::default()
        },
    )
    .unwrap();
    assert!(seen.scene.panels[0].layers[0].x.is_empty());
    assert_eq!(seen.scene.scales, base.scales);
}

#[test]
fn a_key_of_a_legend_of_two_scales_is_hidden_on_both() {
    // Colour and shape by one variable share a legend.
    let plot: Plot = start(
        twelve(),
        vec![
            mapped(Aesthetic::X, "x"),
            mapped(Aesthetic::Y, "y"),
            mapped(Aesthetic::Color, "g"),
            mapped(Aesthetic::Shape, "g"),
        ],
        Vec::new(),
    );
    let plot = with_layer(&plot, points(1.0)).0;
    let base = scene(&plot);
    assert_eq!(base.legends.len(), 1);
    assert_eq!(base.legends[0].scales, ["color", "shape"]);
    let by_shape = viewed(
        &plot,
        &View {
            hidden: vec![("shape".to_string(), 1)],
            ..View::default()
        },
    )
    .unwrap();
    let by_colour = viewed(
        &plot,
        &View {
            hidden: vec![("color".to_string(), 1)],
            ..View::default()
        },
    )
    .unwrap();
    assert_eq!(by_shape.scene, by_colour.scene);
    assert_eq!(by_shape.scene.hidden, [("color", 1), ("shape", 1)]);
    assert_eq!(by_shape.scene.panels[0].layers[0].x.len(), 8);
}

fn bins() -> PlotLayer {
    PlotLayer {
        mark: Mark::Bars(Arrangement::Stack),
        width: Some(1.0),
        stat: Some(Stat::Bins {
            rule: BinRule::Sturges,
            binwidth: None,
            start: None,
            scale: BinScale::Count,
        }),
        ..points(1.0)
    }
}

#[test]
fn what_the_engine_computed_stays_as_it_was_computed() {
    // The bins of a histogram by group: under limits they are the bins of the run, and a
    // hidden group leaves the bars of the others where the stack put them.
    let plot: Plot = start(
        twelve(),
        vec![mapped(Aesthetic::X, "y"), mapped(Aesthetic::Fill, "g")],
        Vec::new(),
    );
    let plot = with_layer(&plot, bins()).0;
    let base = scene(&plot);
    let was = &base.panels[0].layers[0];
    let seen = viewed(
        &plot,
        &View {
            x: Some((10.0, 25.0)),
            fit: true,
            hidden: vec![("fill".to_string(), 1)],
            ..View::default()
        },
    )
    .unwrap();
    let now = &seen.scene.panels[0].layers[0];
    let Paint::Scaled(fills) = &was.fill else {
        panic!("bars filled by a scale");
    };
    let kept: Vec<usize> = (0..was.x.len()).filter(|at| fills[*at] != 1.0).collect();
    assert!(kept.len() < was.x.len() && !kept.is_empty());
    let pick = |all: &[f64]| -> Vec<f64> { kept.iter().map(|at| all[*at]).collect() };
    assert_eq!(now.x, pick(&was.x));
    assert_eq!(now.y, pick(&was.y));
    assert_eq!(now.low, pick(&was.low));
    assert_eq!(now.span, pick(&was.span));
    assert_eq!(now.values.len(), 1);
    assert_eq!(now.values[0].values, pick(&was.values[0].values));
    assert_eq!(now.computed, Some("bins"));
    // A bin is in sight when any part of it is: `y` is fitted to the bars that reach into
    // the limits, from the foot of the lowest to the top of the highest.
    let in_sight: Vec<usize> = kept
        .iter()
        .copied()
        .filter(|at| {
            was.x[*at] + was.span[*at] / 2.0 >= 10.0 && was.x[*at] - was.span[*at] / 2.0 <= 25.0
        })
        .collect();
    assert!(!in_sight.is_empty() && in_sight.len() < kept.len());
    let least = in_sight
        .iter()
        .map(|at| was.low[*at].min(was.y[*at]))
        .fold(f64::INFINITY, f64::min);
    let most = in_sight
        .iter()
        .map(|at| was.y[*at])
        .fold(f64::NEG_INFINITY, f64::max);
    assert_eq!(
        limits_of(&seen.scene, "y"),
        zeff_plot::scale::limits(Some((least, most)))
    );
}

#[test]
fn an_axis_each_panel_scales_for_itself_is_not_fitted() {
    let mut plot = scatter(twelve(), false);
    plot.facet = Some(PlotFacet {
        by: vec!["g".to_string()],
        scales: FacetScales::FreeY,
        ..PlotFacet::default()
    });
    let base = scene(&plot);
    assert!(base.panels.iter().all(|panel| panel.own_y.is_some()));
    let seen = viewed(
        &plot,
        &View {
            x: Some((3.5, 8.5)),
            fit: true,
            ..View::default()
        },
    )
    .unwrap();
    assert_eq!(seen.limits, (Some((3.5, 8.5)), None));
    for (was, now) in base.panels.iter().zip(&seen.scene.panels) {
        assert_eq!(was.own_y, now.own_y);
        assert_eq!(was.layers, now.layers);
    }
    assert_eq!(limits_of(&seen.scene, "x"), (3.5, 8.5));
}

#[test]
fn an_axis_of_dates_takes_its_limits_as_instants() {
    const DAY: f64 = 86_400_000_000.0;
    let days: Vec<Option<i32>> = (0..10).map(|i| Some(20_000 + i * 30)).collect();
    let value: Vec<f64> = (0..10).map(|i| f64::from(i * i)).collect();
    let dated = frame(
        "d",
        vec![("x", Column::dates(days)), ("y", numbers(&value))],
    );
    let plot = scatter(dated, false);
    let base = scene(&plot);
    assert_eq!(base.scale("x").unwrap().kind, ScaleKind::Date);
    let within = (20_085.0 * DAY, 20_185.0 * DAY);
    let seen = viewed(
        &plot,
        &View {
            x: Some(within),
            fit: true,
            ..View::default()
        },
    )
    .unwrap();
    let x = seen.scene.scale("x").unwrap();
    assert_eq!((x.kind, x.limits), (ScaleKind::Date, within));
    assert_eq!(
        seen.plot.axis_setting(Aesthetic::X).unwrap().kind,
        AxisKind::Date
    );
    // Days 20,090, 20,120, 20,150 and 20,180 are in sight: `y` from 9 to 36.
    assert_eq!(limits_of(&seen.scene, "y"), (9.0 - 1.35, 36.0 + 1.35));
}

#[test]
fn what_a_view_cannot_ask_is_said_in_plain_words() {
    let plot = scatter(twelve(), true);
    let refused = |view: View| viewed(&plot, &view).unwrap_err();
    assert_eq!(
        refused(View {
            x: Some((5.0, 5.0)),
            ..View::default()
        }),
        "the limits of the `x` axis are two numbers, the lower below the upper, and 5 and 5 were given"
    );
    assert_eq!(
        refused(View {
            y: Some((f64::NAN, 5.0)),
            ..View::default()
        }),
        "the limits of the `y` axis are two numbers, the lower below the upper, and no number and 5 were given"
    );
    assert_eq!(
        refused(View {
            hidden: vec![("size".to_string(), 1)],
            ..View::default()
        }),
        "this plot has no legend of `size` with a key for each group"
    );
    assert_eq!(
        refused(View {
            hidden: vec![("fill".to_string(), 1)],
            ..View::default()
        }),
        "this plot has no legend of `fill` with a key for each group"
    );
    assert_eq!(
        refused(View {
            hidden: vec![("color".to_string(), 4)],
            ..View::default()
        }),
        "the legend of `color` has 3 keys, numbered from 1, and key 4 was asked for"
    );
    assert_eq!(
        refused(View {
            hidden: vec![("color".to_string(), 0)],
            ..View::default()
        }),
        "the legend of `color` has 3 keys, numbered from 1, and key 0 was asked for"
    );
    // An axis of categories has no limits, and a plot with no such axis none either.
    let by_group: Plot = start(
        twelve(),
        vec![mapped(Aesthetic::X, "g"), mapped(Aesthetic::Y, "y")],
        Vec::new(),
    );
    let by_group = with_layer(&by_group, points(1.0)).0;
    assert_eq!(
        viewed(
            &by_group,
            &View {
                x: Some((1.0, 2.0)),
                ..View::default()
            }
        )
        .unwrap_err(),
        "the `x` axis is of categories, which have their places and take no limits"
    );
    // A colour that is a ramp of numbers has no key to switch off.
    let ramp: Plot = start(
        twelve(),
        vec![
            mapped(Aesthetic::X, "x"),
            mapped(Aesthetic::Y, "y"),
            mapped(Aesthetic::Color, "y"),
        ],
        Vec::new(),
    );
    let ramp = with_layer(&ramp, points(1.0)).0;
    assert_eq!(
        viewed(
            &ramp,
            &View {
                hidden: vec![("color".to_string(), 1)],
                ..View::default()
            }
        )
        .unwrap_err(),
        "this plot has no legend of `color` with a key for each group"
    );
}

/// The points drawn under a name, wherever a region that clips holds them, in their order.
fn points_named(items: &[Item], name: &str, found: &mut Vec<(f64, f64)>) {
    for item in items {
        match &item.primitive {
            Primitive::Point { at, .. } if item.name.as_deref() == Some(name) => found.push(*at),
            Primitive::Clip { items, .. } => points_named(items, name, found),
            _ => {}
        }
    }
}

/// How many primitives a name has, wherever they are.
fn count_named(items: &[Item], name: &str) -> usize {
    items
        .iter()
        .map(|item| match &item.primitive {
            Primitive::Clip { items, .. } => count_named(items, name),
            _ => usize::from(item.name.as_deref() == Some(name)),
        })
        .sum()
}

#[test]
fn the_frame_of_the_layout_says_where_each_value_is_on_the_page() {
    use zeff_core::value::Coord;
    for flip in [false, true] {
        let mut plot = scatter(twelve(), true);
        if flip {
            plot.coord = Coord::Flip;
        }
        let seen = viewed(
            &plot,
            &View {
                x: Some((2.5, 10.5)),
                fit: true,
                ..View::default()
            },
        )
        .unwrap();
        let (drawing, stand) =
            layout_placed(&seen.scene, Size::Points(480.0, 320.0), &JOURNAL, false).unwrap();
        // The drawing is the one the layout makes without the places.
        assert_eq!(
            drawing,
            layout(&seen.scene, Size::Points(480.0, 320.0), &JOURNAL).unwrap()
        );
        assert_eq!(stand.panels.len(), 1);
        let place = stand.panels[0];
        assert_eq!(place.panel, 0);
        assert!(place.left > 0.0 && place.left + place.width < 480.0);
        assert!(place.top > 0.0 && place.top + place.height < 320.0);
        // Every point is where its two values are along the panel's sides: the share of the
        // way along its scale, from the left edge across and from the foot upwards.
        let (x, y) = (
            seen.scene.scale("x").unwrap(),
            seen.scene.scale("y").unwrap(),
        );
        let layer = &seen.scene.panels[0].layers[0];
        let mut drawn = Vec::new();
        points_named(&drawing.items, "layer:1", &mut drawn);
        assert_eq!(drawn.len(), layer.x.len());
        for (at, centre) in drawn.iter().enumerate() {
            let along_x = share(x.kind, x.limits, layer.x[at]);
            let along_y = share(y.kind, y.limits, layer.y[at]);
            let (across, up) = if flip {
                (along_y, along_x)
            } else {
                (along_x, along_y)
            };
            let wanted = (
                place.left + across * place.width,
                place.top + (1.0 - up) * place.height,
            );
            assert!(
                (centre.0 - wanted.0).abs() < 1e-9 && (centre.1 - wanted.1).abs() < 1e-9,
                "flip {flip}, mark {at}: {centre:?}, not {wanted:?}"
            );
        }
        // The three keys of the legend, one under the other at the right of the panel.
        assert_eq!(stand.keys.len(), 3);
        for (at, key) in stand.keys.iter().enumerate() {
            assert_eq!((key.scales.as_slice(), key.place), (&["color"][..], at + 1));
            assert!(!key.hidden);
            assert!(key.left >= place.left + place.width && key.left + key.width <= 480.0);
            assert!(key.width > 0.0 && key.height > 0.0);
            if at > 0 {
                assert!(key.top >= stand.keys[at - 1].top + stand.keys[at - 1].height - 1e-9);
            }
        }
    }
}

#[test]
fn a_view_is_laid_out_in_every_kind_of_coordinates() {
    use zeff_core::value::Coord;
    for coord in [
        Coord::Cartesian,
        Coord::Flip,
        Coord::Fixed(0.5),
        Coord::Polar,
    ] {
        let mut plot = scatter(twelve(), true);
        plot.coord = coord;
        let view = View {
            x: Some((2.5, 10.5)),
            fit: true,
            hidden: vec![("color".to_string(), 3)],
            ..View::default()
        };
        let seen = viewed(&plot, &view).unwrap();
        // The marks are those the same view leaves in plain coordinates: the coordinates say
        // how the two scales are drawn. The fitted axis is the one the plot would give the
        // rows in sight in these coordinates, which round a centre has no margin.
        let plain = viewed(&scatter(twelve(), true), &view).unwrap();
        assert_eq!(seen.limits.0, Some((2.5, 10.5)));
        assert_eq!(
            seen.limits.1,
            if coord == Coord::Polar {
                Some((6.0, 25.0))
            } else {
                plain.limits.1
            }
        );
        assert_eq!(seen.scene.panels[0].layers, plain.scene.panels[0].layers);
        let (drawing, stand) =
            layout_placed(&seen.scene, Size::Points(480.0, 320.0), &JOURNAL, false).unwrap();
        assert_eq!(stand.panels.len(), 1);
        assert_eq!(
            stand.keys.iter().map(|key| key.hidden).collect::<Vec<_>>(),
            [false, false, true]
        );
        let mut drawn = Vec::new();
        points_named(&drawing.items, "layer:1", &mut drawn);
        // Every point within the limits is inside the panel's place. One beyond them is
        // kept in the scene, as the limits of a script keep it: the panel's edge cuts it
        // off, and round a centre, where there is no such edge, it is not drawn.
        let place = stand.panels[0];
        let layer = &seen.scene.panels[0].layers[0];
        let within: Vec<usize> = (0..layer.x.len())
            .filter(|mark| (2.5..=10.5).contains(&layer.x[*mark]))
            .collect();
        assert!(within.len() >= 4 && within.len() < layer.x.len());
        let in_sight: Vec<(f64, f64)> = if coord == Coord::Polar {
            assert_eq!(drawn.len(), within.len());
            drawn
        } else {
            assert_eq!(drawn.len(), layer.x.len());
            within.iter().map(|mark| drawn[*mark]).collect()
        };
        for at in &in_sight {
            assert!(
                at.0 >= place.left - 1e-9
                    && at.0 <= place.left + place.width + 1e-9
                    && at.1 >= place.top - 1e-9
                    && at.1 <= place.top + place.height + 1e-9,
                "{coord:?}: {at:?} outside {place:?}"
            );
        }
    }
}

#[test]
fn a_key_that_is_switched_off_is_drawn_faint_with_a_line_through_its_label() {
    let plot = scatter(twelve(), true);
    let shown = viewed(&plot, &View::default()).unwrap();
    let seen = viewed(
        &plot,
        &View {
            hidden: vec![("color".to_string(), 2)],
            ..View::default()
        },
    )
    .unwrap();
    let size = Size::Points(480.0, 320.0);
    let (before, stood) = layout_placed(&shown.scene, size, &JOURNAL, false).unwrap();
    let (after, stand) = layout_placed(&seen.scene, size, &JOURNAL, false).unwrap();
    // The legend keeps its three keys where they were, and says which is switched off.
    assert_eq!(stand.panels, stood.panels);
    assert_eq!(stand.keys.len(), 3);
    for (was, now) in stood.keys.iter().zip(&stand.keys) {
        assert_eq!(
            (was.left, was.top, was.width, was.height),
            (now.left, now.top, now.width, now.height)
        );
    }
    assert_eq!(
        stand.keys.iter().map(|key| key.hidden).collect::<Vec<_>>(),
        [false, true, false]
    );
    // One primitive more under the legend's name: the line through the label.
    assert_eq!(
        count_named(&after.items, "legend:color"),
        count_named(&before.items, "legend:color") + 1
    );
    // The points of the three keys: the second has lost most of its colour, towards the
    // white of the page, and the others are as they were.
    let colours = |items: &[Item]| -> Vec<String> {
        items
            .iter()
            .filter(|item| item.name.as_deref() == Some("legend:color"))
            .filter_map(|item| match &item.primitive {
                Primitive::Point { colour, .. } => Some(colour.clone()),
                _ => None,
            })
            .collect()
    };
    let (was, now) = (colours(&before.items), colours(&after.items));
    assert_eq!((was.len(), now.len()), (3, 3));
    assert_eq!((&was[0], &was[2]), (&now[0], &now[2]));
    assert_ne!(was[1], now[1]);
    let part = |colour: &str, at: usize| u8::from_str_radix(&colour[at..at + 2], 16).unwrap();
    for at in [1, 3, 5] {
        // Three tenths of the colour, seven of the white behind it.
        let wanted = (255.0 + (f64::from(part(&was[1], at)) - 255.0) * 0.3).round() as u8;
        assert_eq!(part(&now[1], at), wanted, "{} from {}", now[1], was[1]);
    }
    // In the panel the eight points of the other two groups are drawn, each where it was.
    let (mut all, mut left) = (Vec::new(), Vec::new());
    points_named(&before.items, "layer:1", &mut all);
    points_named(&after.items, "layer:1", &mut left);
    assert_eq!((all.len(), left.len()), (12, 8));
    assert!(left.iter().all(|at| all.contains(at)));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(48)))]

    /// Whatever the rows, the limits and the keys switched off: limits change no mark of any
    /// layer, a hidden key takes out its own marks and no other, and the scene is the scene
    /// of the plot with the same limits written in its script. The layers are points, the
    /// bins of a histogram and boxes, so that what the engine computed is among them.
    #[test]
    fn limits_and_hidden_groups_change_no_computed_mark(
        given in prop::collection::vec((-40i32..40, -40i32..40, 0u8..3), 2..50),
        lower in -45i32..40,
        width in 1i32..60,
        along_x in any::<bool>(),
        fit in any::<bool>(),
        off in prop::collection::vec(1usize..=3, 0..3),
        kind in 0u8..3,
    ) {
        let x: Vec<f64> = given.iter().map(|row| f64::from(row.0) / 2.0).collect();
        let y: Vec<f64> = given.iter().map(|row| f64::from(row.1) / 2.0).collect();
        let g: Vec<String> = given.iter().map(|row| format!("g{}", row.2)).collect();
        let groups = {
            let mut all = g.clone();
            all.sort();
            all.dedup();
            all.len()
        };
        let data = frame(
            "d",
            vec![
                ("x", numbers(&x)),
                ("y", numbers(&y)),
                ("g", Column::strs(g.iter().map(|g| Some(g.as_str())))),
            ],
        );
        let (plot, scale) = match kind {
            0 => (scatter(data, true), "color"),
            1 => {
                let plot: Plot = start(
                    data,
                    vec![mapped(Aesthetic::X, "x"), mapped(Aesthetic::Fill, "g")],
                    Vec::new(),
                );
                (with_layer(&plot, bins()).0, "fill")
            }
            _ => {
                let plot: Plot = start(
                    data,
                    vec![
                        mapped(Aesthetic::X, "g"),
                        mapped(Aesthetic::Y, "y"),
                        mapped(Aesthetic::Fill, "g"),
                    ],
                    Vec::new(),
                );
                let boxes = PlotLayer { mark: Mark::Box(true), ..points(1.0) };
                (with_layer(&plot, boxes).0, "fill")
            }
        };
        let base = scene(&plot);
        let limits = (f64::from(lower), f64::from(lower + width));
        // Boxes stand on an axis of categories, which takes no limits.
        let along_x = along_x && kind != 2;
        let off: Vec<usize> = off.into_iter().filter(|place| *place <= groups).collect();
        let view = View {
            x: along_x.then_some(limits),
            y: (!along_x).then_some(limits),
            fit,
            hidden: off.iter().map(|place| (scale.to_string(), *place)).collect(),
        };
        let seen = viewed(&plot, &view).unwrap();
        // The scene of the plot with the limits of the view written in its script, less
        // the marks of the hidden keys.
        let mut written = plot.clone();
        if let Some(limits) = seen.limits.0 {
            written = with_limits(&written, Aesthetic::X, limits);
        }
        if let Some(limits) = seen.limits.1 {
            written = with_limits(&written, Aesthetic::Y, limits);
        }
        let written = scene(&written);
        prop_assert_eq!(&seen.scene.scales, &written.scales);
        prop_assert_eq!(&seen.scene.notes, &written.notes);
        prop_assert_eq!(&seen.scene.legends, &written.legends);
        // Limits changed no mark: the layers of the written scene are those of the plot.
        for (was, now) in base.panels.iter().zip(&written.panels) {
            prop_assert_eq!(&was.layers, &now.layers);
        }
        // And what is in sight is every mark of the plot but those of the hidden keys, each
        // as it was.
        for (was, now) in base.panels.iter().zip(&seen.scene.panels) {
            for (was, now) in was.layers.iter().zip(&now.layers) {
                let places: Vec<f64> = match (scale, &was.color, &was.fill) {
                    ("color", Paint::Scaled(values), _) | ("fill", _, Paint::Scaled(values)) => {
                        values.clone()
                    }
                    _ => vec![0.0; was.x.len()],
                };
                let kept: Vec<usize> = (0..was.x.len())
                    .filter(|at| !off.contains(&(places[*at] as usize)))
                    .collect();
                let pick = |all: &[f64]| -> Vec<f64> {
                    if all.len() == was.x.len() {
                        kept.iter().map(|at| all[*at]).collect()
                    } else {
                        all.to_vec()
                    }
                };
                prop_assert_eq!(&now.x, &pick(&was.x));
                prop_assert_eq!(&now.y, &pick(&was.y));
                prop_assert_eq!(&now.low, &pick(&was.low));
                prop_assert_eq!(&now.span, &pick(&was.span));
                prop_assert_eq!(&now.middle, &pick(&was.middle));
                prop_assert_eq!(now.values.len(), was.values.len());
                for (was, now) in was.values.iter().zip(&now.values) {
                    prop_assert_eq!(&now.values, &pick(&was.values));
                }
                prop_assert_eq!(now.computed, was.computed);
                // The values beyond the whiskers of the boxes in sight, each with its box.
                let beyond: Vec<(usize, f64)> = was
                    .beyond
                    .iter()
                    .filter_map(|(of_box, value)| {
                        kept.iter().position(|at| at == of_box).map(|at| (at, *value))
                    })
                    .collect();
                prop_assert_eq!(&now.beyond, &beyond);
            }
        }
    }
}
