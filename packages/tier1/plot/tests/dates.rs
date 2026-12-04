//! An axis of dates (Language Reference, section 7.6, "Scales"; release 0.7.0, step 25c1): a
//! Date or a DateTime variable mapped to `x` or `y` is placed in proportion to the time, as
//! the microseconds since 1970-01-01 00:00:00 UTC; the breaks fall on the calendar and are
//! written as dates; the layers of a plot share the axis; a missing date is not drawn and is
//! counted; and the layout places a mark at the share of the time between the limits.

mod common;

use common::*;
use proptest::prelude::*;
use zeff_columns::Column;
use zeff_core::value::{Aesthetic, Arrangement, AxisKind, Frame, Mark, PlotAxis, PlotLayer};
use zeff_dates::days_from_civil;
use zeff_plot::dates::{DAY, HOUR, breaks, labels, limits};
use zeff_plot::drawing::Primitive;
use zeff_plot::layout::{JOURNAL, Size, layout};
use zeff_plot::scene::{Misplaced, Range, ScaleKind, axis_fault, describe, start, with_layer};

/// A day as its count since 1970-01-01.
fn day(year: i32, month: u32, date: u32) -> i32 {
    days_from_civil(year, month, date).unwrap()
}

/// A day as its place on the scale of dates.
fn at(year: i32, month: u32, date: u32) -> f64 {
    f64::from(day(year, month, date)) * DAY as f64
}

/// Five readings: the day of each, with one missing, and the level read.
fn readings() -> Frame {
    frame(
        "r",
        vec![
            (
                "day",
                Column::dates([
                    Some(day(2024, 1, 15)),
                    Some(day(2024, 2, 29)),
                    None,
                    Some(day(2024, 4, 1)),
                    Some(day(2024, 6, 20)),
                ]),
            ),
            ("level", numbers(&[3.0, 5.0, 4.0, 8.0, 6.0])),
        ],
    )
}

fn layer(mark: Mark) -> PlotLayer {
    PlotLayer {
        mark,
        ..points(1.0)
    }
}

#[test]
fn a_date_stands_at_its_midnight_and_the_breaks_on_the_calendar() {
    let plot = start(
        readings(),
        vec![mapped(Aesthetic::X, "day"), mapped(Aesthetic::Y, "level")],
        Vec::new(),
    );
    let (_, scene) = with_layer(&plot, points(1.0));
    let drawn = &scene.panels[0].layers[0];
    assert_eq!(
        drawn.x,
        [
            at(2024, 1, 15),
            at(2024, 2, 29),
            at(2024, 4, 1),
            at(2024, 6, 20)
        ]
    );
    assert_eq!(drawn.y, [3.0, 5.0, 8.0, 6.0]);
    let x = scene.scale("x").unwrap();
    assert_eq!(x.kind, ScaleKind::Date);
    assert_eq!(x.range, Range::Position);
    assert_eq!(x.title, "day");
    // 157 days from 15 January to 20 June: 5% of them, 7.85 days, beyond each end.
    let pad = 0.05 * 157.0 * DAY as f64;
    assert_eq!(x.limits, (at(2024, 1, 15) - pad, at(2024, 6, 20) + pad));
    assert_eq!(
        x.breaks,
        [
            at(2024, 2, 1),
            at(2024, 3, 1),
            at(2024, 4, 1),
            at(2024, 5, 1),
            at(2024, 6, 1)
        ]
    );
    assert_eq!(
        x.labels,
        ["2024-02", "2024-03", "2024-04", "2024-05", "2024-06"]
    );
    assert_eq!(scene.notes, ["1 row with NA in day or level dropped"]);
    // For the validation record: the places and the axis of dates written just above.
    zeff_validation::check("points", zeff_validation::STORED, "five readings by day").agreed(
        "the places of the points on an axis of dates, its kind, its title, its limits, its breaks on the calendar and their labels",
        8,
    );
    zeff_validation::check("points", zeff_validation::STORED, "edge cases").edge(
        "a row with `NA` for its date",
        "left out, with the note: 1 row with NA in day or level dropped",
    );
    // The other axis keeps its linear scale.
    assert_eq!(scene.scale("y").unwrap().kind, ScaleKind::Linear);
    // The scene says the kind by its name.
    assert!(scene.json().write().contains("\"kind\": \"date\""));
}

#[test]
fn a_date_and_time_stands_at_its_instant() {
    let noon = i64::from(day(2024, 3, 5)) * DAY + 12 * HOUR;
    let times = frame(
        "t",
        vec![
            (
                "when",
                Column::datetimes([Some(noon), Some(noon + 3 * HOUR), Some(noon + 7 * HOUR)]),
            ),
            ("level", numbers(&[1.0, 2.0, 3.0])),
        ],
    );
    let plot = start(
        times,
        vec![mapped(Aesthetic::X, "when"), mapped(Aesthetic::Y, "level")],
        Vec::new(),
    );
    let (_, scene) = with_layer(&plot, layer(Mark::Lines));
    let x = scene.scale("x").unwrap();
    assert_eq!(x.kind, ScaleKind::Date);
    assert_eq!(
        scene.panels[0].layers[0].x,
        [
            noon as f64,
            (noon + 3 * HOUR) as f64,
            (noon + 7 * HOUR) as f64
        ]
    );
    // Seven hours, marked by the hour, within one day: the time of the clock alone.
    assert_eq!(
        x.labels,
        [
            "12:00", "13:00", "14:00", "15:00", "16:00", "17:00", "18:00", "19:00"
        ]
    );
    zeff_validation::check(
        "lines",
        zeff_validation::STORED,
        "three instants of one afternoon",
    )
    .agreed(
        "a line on an axis of dates and times: its kind, the instants of its marks and the labels by the hour",
        3,
    );
}

#[test]
fn dates_along_y_and_on_both_axes() {
    let pairs = frame(
        "p",
        vec![
            (
                "ordered",
                Column::dates([
                    Some(day(2020, 1, 1)),
                    Some(day(2021, 1, 1)),
                    Some(day(2022, 1, 1)),
                ]),
            ),
            (
                "delivered",
                Column::dates([
                    Some(day(2020, 3, 1)),
                    Some(day(2021, 6, 1)),
                    Some(day(2023, 1, 1)),
                ]),
            ),
        ],
    );
    let plot = start(
        pairs,
        vec![
            mapped(Aesthetic::X, "ordered"),
            mapped(Aesthetic::Y, "delivered"),
        ],
        Vec::new(),
    );
    let (_, scene) = with_layer(&plot, points(1.0));
    let (x, y) = (scene.scale("x").unwrap(), scene.scale("y").unwrap());
    assert_eq!((x.kind, y.kind), (ScaleKind::Date, ScaleKind::Date));
    assert_eq!(
        x.labels,
        ["2020-01", "2020-07", "2021-01", "2021-07", "2022-01"]
    );
    assert_eq!(
        y.labels,
        [
            "2020-07", "2021-01", "2021-07", "2022-01", "2022-07", "2023-01"
        ]
    );
    assert_eq!(
        scene.panels[0].layers[0].y,
        [at(2020, 3, 1), at(2021, 6, 1), at(2023, 1, 1)]
    );
}

#[test]
fn one_day_and_no_day_still_give_an_axis() {
    let one = frame(
        "o",
        vec![
            ("day", Column::dates([Some(day(2024, 3, 5))])),
            ("level", numbers(&[2.0])),
        ],
    );
    let plot = start(
        one,
        vec![mapped(Aesthetic::X, "day"), mapped(Aesthetic::Y, "level")],
        Vec::new(),
    );
    let (_, scene) = with_layer(&plot, points(1.0));
    let x = scene.scale("x").unwrap();
    assert_eq!(x.limits, (at(2024, 3, 4), at(2024, 3, 6)));
    assert_eq!(x.labels, ["2024-03-04", "2024-03-05", "2024-03-06"]);
    let edge = zeff_validation::check("points", zeff_validation::STORED, "edge cases");
    edge.edge(
        "one row, on an axis of dates",
        "an axis of a day either side of it: 2024-03-04 to 2024-03-06",
    );
    // One bar at one date is nine tenths of a day wide.
    let (_, scene) = with_layer(&plot, layer(Mark::Bars(Arrangement::Stack)));
    assert_eq!(scene.panels[0].layers[0].span, [0.9 * DAY as f64]);
    zeff_validation::check("bars", zeff_validation::STORED, "edge cases").edge(
        "one bar alone, on an axis of dates",
        "nine tenths of a day wide",
    );
    // No date at all: the first day of 1970, as a linear axis with no value runs from 0 to 1.
    let none = frame(
        "n",
        vec![
            ("day", Column::dates([None, None])),
            ("level", numbers(&[2.0, 3.0])),
        ],
    );
    let plot = start(
        none,
        vec![mapped(Aesthetic::X, "day"), mapped(Aesthetic::Y, "level")],
        Vec::new(),
    );
    let (_, scene) = with_layer(&plot, points(1.0));
    let x = scene.scale("x").unwrap();
    assert_eq!(x.kind, ScaleKind::Date);
    assert_eq!(x.limits, (0.0, DAY as f64));
    assert_eq!(x.labels, ["1970-01-01", "1970-01-02"]);
    assert!(scene.panels[0].layers[0].x.is_empty());
    assert_eq!(scene.notes, ["2 rows with NA in day or level dropped"]);
    edge.edge(
        "every date `NA`",
        "no mark, an axis from 1970-01-01 to 1970-01-02, and the note: 2 rows with NA in day or level dropped",
    );
}

#[test]
fn before_a_mark_is_drawn_the_axis_has_the_extent_of_the_frame() {
    let mut plot = start(
        readings(),
        vec![mapped(Aesthetic::X, "day"), mapped(Aesthetic::Y, "level")],
        Vec::new(),
    );
    let scene = describe(&mut plot);
    let x = scene.scale("x").unwrap();
    assert_eq!(x.kind, ScaleKind::Date);
    assert_eq!(
        x.labels,
        ["2024-02", "2024-03", "2024-04", "2024-05", "2024-06"]
    );
    zeff_validation::check(
        "plot of a frame",
        zeff_validation::STORED,
        "five readings by day",
    )
    .agreed(
        "a plot with no layer yet: its axis of dates over the extent of the frame, and the labels of its breaks",
        2,
    );
}

#[test]
fn a_layer_of_times_shares_an_axis_of_days() {
    // The plot's days and a layer's own instants, in another frame, stand on one axis.
    let plot = start(
        readings(),
        vec![mapped(Aesthetic::X, "day"), mapped(Aesthetic::Y, "level")],
        Vec::new(),
    );
    let noon = i64::from(day(2024, 3, 5)) * DAY + 12 * HOUR;
    let own = frame(
        "e",
        vec![
            ("when", Column::datetimes([Some(noon)])),
            ("level", numbers(&[7.0])),
        ],
    );
    let (plot, _) = with_layer(&plot, points(1.0));
    let mut over = points(1.0);
    over.data = Some(own);
    over.mappings = vec![mapped(Aesthetic::X, "when")];
    let (_, scene) = with_layer(&plot, over);
    assert_eq!(scene.panels[0].layers[1].x, [noon as f64]);
    assert_eq!(scene.scale("x").unwrap().kind, ScaleKind::Date);
}

#[test]
fn a_log_or_a_square_root_scale_has_no_place_for_dates() {
    for kind in [AxisKind::Log, AxisKind::Sqrt] {
        let mut plot = start(
            readings(),
            vec![mapped(Aesthetic::X, "day"), mapped(Aesthetic::Y, "level")],
            Vec::new(),
        );
        plot.axes.push(PlotAxis::of(Aesthetic::X, kind));
        let fault = axis_fault(&plot).unwrap();
        assert_eq!(fault.axis, "x");
        assert_eq!(fault.what, Misplaced::Dates("day".to_string()));
    }
    zeff_validation::check("scale_x", zeff_validation::STORED, "edge cases").edge(
        "a log or a square-root scale on an axis of dates",
        "found and named: the axis holds the dates of `day`",
    );
}

#[test]
fn the_layout_places_a_date_at_the_share_of_the_time() {
    let plot = start(
        readings(),
        vec![mapped(Aesthetic::X, "day"), mapped(Aesthetic::Y, "level")],
        Vec::new(),
    );
    let (_, scene) = with_layer(&plot, points(1.0));
    let drawing = layout(&scene, Size::OneColumn, &JOURNAL).unwrap();
    let (place, width, _, items) = panel_of(&drawing);
    let x = scene.scale("x").unwrap();
    let centres: Vec<f64> = items
        .iter()
        .filter_map(|item| match &item.primitive {
            Primitive::Point { at, .. } => Some(at.0),
            _ => None,
        })
        .collect();
    assert_eq!(centres.len(), 4);
    for (centre, date) in centres.iter().zip(&scene.panels[0].layers[0].x) {
        let share = (date - x.limits.0) / (x.limits.1 - x.limits.0);
        let expected = place.0 + share * width;
        assert!(
            (centre - expected).abs() < 1e-6,
            "{centre} is not {expected}"
        );
    }
    // The labels are written under the panel, every second one, since all five would touch.
    let written = drawing.describe();
    for (i, label) in x.labels.iter().enumerate() {
        assert_eq!(
            written.contains(&format!("{label:?}")),
            i % 2 == 0,
            "{label} in {written}"
        );
    }
    insta::assert_snapshot!("readings_by_day", written);
    zeff_validation::check("points", zeff_validation::STORED, "five readings by day").agreed(
        "the drawing: four points in the panel, and the figure stored with every second label written",
        2,
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(256)))]

    /// Whatever the limits, within the calendar: a break is never outside them, the breaks
    /// rise, each has a label of its own, and they are few enough to read.
    #[test]
    fn the_breaks_lie_within_the_limits_and_rise(
        start in -700_000_i64..2_900_000,
        minutes in 1_i64..60 * 24 * 365 * 400,
        whole_days in any::<bool>(),
    ) {
        let lo = (start * DAY) as f64;
        let hi = lo + (minutes * 60_000_000) as f64;
        let found = breaks(lo, hi, whole_days);
        prop_assert!(!found.is_empty());
        prop_assert!(found.len() <= 16, "{} breaks", found.len());
        prop_assert!(found.iter().all(|b| *b >= lo && *b <= hi));
        prop_assert!(found.windows(2).all(|pair| pair[0] < pair[1]));
        let written = labels(&found);
        prop_assert_eq!(written.len(), found.len());
        prop_assert!(written.windows(2).all(|pair| pair[0] != pair[1]), "{:?}", written);
    }

    /// The limits hold every value, with the same margin at both ends.
    #[test]
    fn the_limits_hold_the_extent(
        first in -700_000_i64..2_900_000,
        days in 1_i64..40_000,
    ) {
        let (lo, hi) = ((first * DAY) as f64, ((first + days) * DAY) as f64);
        let (low, high) = limits(Some((lo, hi)), true);
        prop_assert!(low < lo && high > hi);
        prop_assert_eq!(lo - low, high - hi);
    }
}

// ----- what a script says of a scale of dates (step 25c2) -----

/// The readings with the scale of `x` set.
fn set(axis: PlotAxis) -> zeff_plot::scene::Scene {
    let mut plot = start(
        readings(),
        vec![mapped(Aesthetic::X, "day"), mapped(Aesthetic::Y, "level")],
        Vec::new(),
    );
    plot.axes.push(axis);
    assert_eq!(axis_fault(&plot), None);
    let (_, scene) = with_layer(&plot, points(1.0));
    scene
}

#[test]
fn the_limits_of_a_scale_of_dates_are_the_visible_range() {
    let mut axis = PlotAxis::of(Aesthetic::X, AxisKind::Date);
    axis.limits = (Some(at(2024, 2, 1)), Some(at(2024, 5, 1)));
    let scene = set(axis);
    let x = scene.scale("x").unwrap();
    // The ends as they are set, with no margin; no row is dropped for them.
    assert_eq!(x.limits, (at(2024, 2, 1), at(2024, 5, 1)));
    assert_eq!(x.labels, ["2024-02", "2024-03", "2024-04", "2024-05"]);
    assert_eq!(scene.panels[0].layers[0].x.len(), 4);
    assert!(
        scene.notes.contains(
            &"2 marks beyond the limits of the `x` axis are cut off at the edge of the panel"
                .to_string()
        )
    );
    zeff_validation::check("scale_x", zeff_validation::STORED, "five readings by day").agreed(
        "limits of dates as a script sets them: the two ends with no margin, and the labels within them",
        2,
    );
    zeff_validation::check("scale_x", zeff_validation::STORED, "edge cases").edge(
        "limits of dates that leave marks outside them",
        "every row kept, with the note: 2 marks beyond the limits of the `x` axis are cut off at the edge of the panel",
    );
    // One end set, the other left to the dates drawn.
    let mut axis = PlotAxis::of(Aesthetic::X, AxisKind::Date);
    axis.limits = (None, Some(at(2024, 5, 1)));
    let x = set(axis).scale("x").unwrap().clone();
    assert_eq!(x.limits.1, at(2024, 5, 1));
    assert!(x.limits.0 < at(2024, 1, 15));
}

#[test]
fn the_breaks_and_their_labels_as_the_script_sets_them() {
    // Breaks of the script's own, those within the limits, written as the scale writes.
    let mut axis = PlotAxis::of(Aesthetic::X, AxisKind::Date);
    axis.breaks = Some(vec![at(2023, 1, 1), at(2024, 3, 15), at(2024, 6, 1)]);
    let x = set(axis).scale("x").unwrap().clone();
    assert_eq!(x.breaks, [at(2024, 3, 15), at(2024, 6, 1)]);
    assert_eq!(x.labels, ["2024-03-15", "2024-06-01"]);
    // A pattern writes the breaks the scale chooses, and those the script sets.
    let mut axis = PlotAxis::of(Aesthetic::X, AxisKind::Date);
    axis.pattern = Some("%b %Y".to_string());
    let x = set(axis).scale("x").unwrap().clone();
    assert_eq!(
        x.labels,
        ["Feb 2024", "Mar 2024", "Apr 2024", "May 2024", "Jun 2024"]
    );
    let mut axis = PlotAxis::of(Aesthetic::X, AxisKind::Date);
    axis.breaks = Some(vec![at(2024, 3, 15), at(2024, 6, 1)]);
    axis.pattern = Some("%d %B".to_string());
    assert_eq!(
        set(axis).scale("x").unwrap().labels,
        ["15 March", "01 June"]
    );
    // A label for each break.
    let mut axis = PlotAxis::of(Aesthetic::X, AxisKind::Date);
    axis.breaks = Some(vec![at(2024, 3, 15), at(2024, 6, 1)]);
    axis.labels = Some(vec!["spring".to_string(), "summer".to_string()]);
    assert_eq!(set(axis).scale("x").unwrap().labels, ["spring", "summer"]);
    // Limits that hold no break of the script leave the axis without one.
    let mut axis = PlotAxis::of(Aesthetic::X, AxisKind::Date);
    axis.limits = (Some(at(2024, 2, 1)), Some(at(2024, 2, 10)));
    axis.breaks = Some(vec![at(2024, 6, 1)]);
    let x = set(axis).scale("x").unwrap().clone();
    assert!(x.breaks.is_empty() && x.labels.is_empty());
    zeff_validation::check("scale_x", zeff_validation::STORED, "five readings by day").agreed(
        "the breaks of a script within the limits, a pattern the labels are written by, and a label for each break",
        5,
    );
    zeff_validation::check("scale_x", zeff_validation::STORED, "edge cases").edge(
        "limits that hold no break of the script",
        "an axis with no break and no label",
    );
}

#[test]
fn a_scale_of_dates_and_an_axis_of_numbers_do_not_meet() {
    // A scale of dates on numbers.
    let mut plot = start(
        readings(),
        vec![mapped(Aesthetic::X, "level"), mapped(Aesthetic::Y, "level")],
        Vec::new(),
    );
    plot.axes.push(PlotAxis::of(Aesthetic::X, AxisKind::Date));
    assert_eq!(
        axis_fault(&plot).unwrap().what,
        Misplaced::Numbers("level".to_string())
    );
    // Limits in numbers, said before the dates came.
    let mut plot = start(
        readings(),
        vec![mapped(Aesthetic::X, "day"), mapped(Aesthetic::Y, "level")],
        Vec::new(),
    );
    let mut axis = PlotAxis::of(Aesthetic::X, AxisKind::Linear);
    axis.limits = (Some(0.0), Some(5.0));
    plot.axes.push(axis);
    assert_eq!(
        axis_fault(&plot).unwrap().what,
        Misplaced::Dates("day".to_string())
    );
    // A linear scale with nothing set says nothing an axis of dates cannot bear.
    plot.axes.clear();
    plot.axes.push(PlotAxis::of(Aesthetic::X, AxisKind::Linear));
    assert_eq!(axis_fault(&plot), None);
    let edge = zeff_validation::check("scale_x", zeff_validation::STORED, "edge cases");
    edge.edge(
        "a scale of dates on an axis of numbers",
        "found and named: the axis holds the numbers of `level`",
    );
    edge.edge(
        "limits in numbers on an axis of dates",
        "found and named: the axis holds the dates of `day`",
    );
}

#[test]
fn a_reference_line_stands_at_one_date() {
    use zeff_core::value::{PlotConstant, PlotSetting};
    let plot = start(
        readings(),
        vec![mapped(Aesthetic::X, "day"), mapped(Aesthetic::Y, "level")],
        Vec::new(),
    );
    let (plot, _) = with_layer(&plot, points(1.0));
    let mut line = layer(Mark::Vline);
    line.constants = vec![PlotConstant {
        aesthetic: Aesthetic::X,
        value: PlotSetting::Moment(at(2024, 9, 1)),
    }];
    let (_, scene) = with_layer(&plot, line);
    assert_eq!(scene.panels[0].layers[1].x, [at(2024, 9, 1)]);
    zeff_validation::check("vline", zeff_validation::STORED, "five readings by day")
        .agreed("a reference line at one date, at its midnight", 1);
    // The line counts for the limits as a mark does: the axis reaches September.
    assert!(scene.scale("x").unwrap().limits.1 > at(2024, 9, 1));
}
