//! What a mark stands for beyond its place (open decision #350, point 2; release 0.11.0,
//! step 39): the scene says of a bin of a histogram, of a bar that counts rows and of a box
//! how many rows it is drawn from, of a counted bar its share of the rows of its panel, and
//! of a mark of a plot that names variables to show, their values in its row. The counts are
//! those of R's `table`, `hist` and `boxplot.stats` on the same values (R 4.6.0).

mod common;

use common::*;
use proptest::prelude::*;
use zeff_columns::Column;
use zeff_core::value::{
    Aesthetic, Arrangement, BinRule, BinScale, Frame, Mark, Plot, PlotFacet, PlotLayer, Stat,
};
use zeff_plot::scene::{COUNT, Layer, SHARE, Scene, scene, start, with_layer};

/// The values of the name `name` of a layer.
fn named<'a>(layer: &'a Layer, name: &str) -> &'a [f64] {
    layer
        .values
        .iter()
        .find(|shown| shown.name == name)
        .map(|shown| shown.values.as_slice())
        .unwrap_or_else(|| panic!("no `{name}` among {:?}", layer.values))
}

fn texts(values: &[&str]) -> Column {
    Column::strs(values.iter().map(|v| Some(*v)))
}

/// The 200 rows the reference numbers were computed on in R: for `i` from 1 to 200,
/// `a = (i * 37) %% 101 + (i %% 7) * 0.25`, `g` is `p` where 3 divides `i` and `q`
/// elsewhere, `site` is `n` for the first 120 rows and `s` after them, and `k = i %% 4`.
fn rows(missing: &[i32]) -> Frame {
    let a: Vec<Option<f64>> = (1..=200)
        .map(|i| {
            (!missing.contains(&i)).then(|| f64::from((i * 37) % 101) + f64::from(i % 7) * 0.25)
        })
        .collect();
    let g: Vec<&str> = (1..=200)
        .map(|i| if i % 3 == 0 { "p" } else { "q" })
        .collect();
    let site: Vec<&str> = (1..=200)
        .map(|i| if i <= 120 { "n" } else { "s" })
        .collect();
    let k: Vec<f64> = (1..=200).map(|i| f64::from(i % 4)).collect();
    frame(
        "d",
        vec![
            ("a", floats(&a)),
            ("g", texts(&g)),
            ("site", texts(&site)),
            ("k", numbers(&k)),
        ],
    )
}

fn bins(scale: BinScale) -> PlotLayer {
    PlotLayer {
        mark: Mark::Bars(Arrangement::Stack),
        width: Some(1.0),
        stat: Some(Stat::Bins {
            rule: BinRule::Fd,
            binwidth: None,
            start: None,
            scale,
        }),
        ..points(1.0)
    }
}

fn bars(how: Arrangement) -> PlotLayer {
    PlotLayer {
        mark: Mark::Bars(how),
        width: Some(0.9),
        ..points(1.0)
    }
}

/// A plot of some mappings, parted by `site` where asked.
fn plot_of(frame: Frame, mappings: &[(Aesthetic, &str)], parted: bool) -> Plot {
    let mut plot: Plot = start(
        frame,
        mappings
            .iter()
            .map(|(aesthetic, name)| mapped(*aesthetic, name))
            .collect(),
        Vec::new(),
    );
    if parted {
        plot.facet = Some(PlotFacet {
            by: vec!["site".to_string()],
            ..PlotFacet::default()
        });
    }
    plot
}

#[test]
fn a_bin_says_how_many_rows_it_holds_whatever_its_height_shows() {
    // `table(cut(a, seq(0.75, 101.25, length.out = 7), right = FALSE, include.lowest =
    // TRUE))` counts 34, 33, 33, 32, 35 and 33, as `hist` does.
    for scale in [
        BinScale::Count,
        BinScale::Density,
        BinScale::Fraction,
        BinScale::Percent,
    ] {
        let plot = plot_of(rows(&[]), &[(Aesthetic::X, "a")], false);
        let scene = with_layer(&plot, bins(scale)).1;
        let layer = &scene.panels[0].layers[0];
        assert_eq!(layer.values.len(), 1, "{scale:?}");
        assert_eq!(layer.computed, Some("bins"));
        assert_eq!(
            named(layer, COUNT),
            [34.0, 33.0, 33.0, 32.0, 35.0, 33.0],
            "{scale:?}"
        );
        // Under `count` the bar is as high as its count, and under the others it is not.
        assert_eq!(layer.y == named(layer, COUNT), scale == BinScale::Count);
        assert!(layer.rows.is_empty());
    }
}

#[test]
fn the_bins_of_groups_and_of_panels_have_their_own_counts() {
    // `table(g, cut_a)`: p has 10, 11, 14, 9, 10 and 12, and q 24, 22, 19, 23, 25 and 21.
    let plot = plot_of(
        rows(&[]),
        &[(Aesthetic::X, "a"), (Aesthetic::Fill, "g")],
        false,
    );
    let scene = with_layer(&plot, bins(BinScale::Count)).1;
    let layer = &scene.panels[0].layers[0];
    assert_eq!(
        named(layer, COUNT),
        [
            10.0, 24.0, 11.0, 22.0, 14.0, 19.0, 9.0, 23.0, 10.0, 25.0, 12.0, 21.0
        ]
    );
    // Stacked, the height of a bar is where it ends, and its count what it adds.
    for (i, count) in named(layer, COUNT).iter().enumerate() {
        assert_eq!(layer.y[i] - layer.low[i], *count);
    }
    // `table(site, g, cut_a)`: in each panel, bin by bin, p and then q.
    let plot = plot_of(
        rows(&[]),
        &[(Aesthetic::X, "a"), (Aesthetic::Fill, "g")],
        true,
    );
    let scene = with_layer(&plot, bins(BinScale::Density)).1;
    assert_eq!(scene.panels.len(), 2);
    assert_eq!(
        named(&scene.panels[0].layers[0], COUNT),
        [
            4.0, 16.0, 8.0, 12.0, 8.0, 12.0, 4.0, 15.0, 8.0, 13.0, 8.0, 12.0
        ]
    );
    assert_eq!(
        named(&scene.panels[1].layers[0], COUNT),
        [6.0, 8.0, 3.0, 10.0, 6.0, 7.0, 5.0, 8.0, 2.0, 12.0, 4.0, 9.0]
    );
}

#[test]
fn a_bar_that_counts_rows_says_its_count_and_its_share() {
    // `table(k)` is 50 at each of 0, 1, 2 and 3, and `prop.table` a quarter.
    let plot = plot_of(rows(&[]), &[(Aesthetic::X, "k")], false);
    let scene = with_layer(&plot, bars(Arrangement::Stack)).1;
    let layer = &scene.panels[0].layers[0];
    assert_eq!(named(layer, COUNT), [50.0; 4]);
    assert_eq!(named(layer, SHARE), [0.25; 4]);
    assert_eq!(layer.computed, Some("count"));
    assert!(scene.to_json().contains("\"computed\": \"count\""));
    assert_eq!(layer.y, [50.0; 4]);
    // `table(g, k)`: p has 16, 16, 17 and 17, and q 34, 34, 33 and 33. Side by side,
    // stacked or as shares of their place, a bar's count is its rows, and its share is of
    // the rows of the panel, which are 200.
    for how in [Arrangement::Dodge, Arrangement::Stack, Arrangement::Share] {
        let plot = plot_of(
            rows(&[]),
            &[(Aesthetic::X, "k"), (Aesthetic::Fill, "g")],
            false,
        );
        let scene = with_layer(&plot, bars(how)).1;
        let layer = &scene.panels[0].layers[0];
        let counts = [16.0, 34.0, 16.0, 34.0, 17.0, 33.0, 17.0, 33.0];
        assert_eq!(named(layer, COUNT), counts, "{how:?}");
        let shares: Vec<f64> = counts.iter().map(|n| n / 200.0).collect();
        assert_eq!(named(layer, SHARE), shares, "{how:?}");
    }
    // `table(site, g, k)`: in the panel of `n`, 10 and 20 at each place, of 120 rows; in
    // that of `s`, 6 and 14 twice and 7 and 13 twice, of 80.
    let plot = plot_of(
        rows(&[]),
        &[(Aesthetic::X, "k"), (Aesthetic::Fill, "g")],
        true,
    );
    let scene = with_layer(&plot, bars(Arrangement::Dodge)).1;
    let north = &scene.panels[0].layers[0];
    assert_eq!(named(north, COUNT), [10.0, 20.0].repeat(4));
    assert_eq!(named(north, SHARE), [10.0 / 120.0, 20.0 / 120.0].repeat(4));
    let south = &scene.panels[1].layers[0];
    assert_eq!(
        named(south, COUNT),
        [6.0, 14.0, 6.0, 14.0, 7.0, 13.0, 7.0, 13.0]
    );
    assert_eq!(named(south, SHARE)[0], 6.0 / 80.0);
    assert_eq!(named(south, SHARE)[7], 13.0 / 80.0);
}

#[test]
fn a_bar_as_high_as_a_variable_is_read_by_its_row() {
    let plot = plot_of(
        rows(&[]),
        &[(Aesthetic::X, "k"), (Aesthetic::Y, "a")],
        false,
    );
    let scene = with_layer(&plot, bars(Arrangement::Stack)).1;
    let layer = &scene.panels[0].layers[0];
    assert!(layer.values.is_empty());
    assert_eq!(layer.computed, None);
    assert_eq!(layer.rows.len(), layer.x.len());
    assert!(!scene.to_json().contains("\"computed\""));
    assert!(!scene.to_json().contains("\"values\""));
}

#[test]
fn a_box_says_how_many_values_its_five_numbers_are_of() {
    let boxes = PlotLayer {
        mark: Mark::Box(true),
        ..points(1.0)
    };
    // `tapply(a, g, function(v) boxplot.stats(v)$n)` is 66 and 134.
    let plot = plot_of(
        rows(&[]),
        &[(Aesthetic::X, "g"), (Aesthetic::Y, "a")],
        false,
    );
    let scene = with_layer(&plot, boxes.clone()).1;
    assert_eq!(named(&scene.panels[0].layers[0], COUNT), [66.0, 134.0]);
    assert_eq!(scene.panels[0].layers[0].computed, Some("boxplot"));
    // With `NA` in rows 5, 50 and 51 it is 65 and 132: a row without a value is in no box.
    let plot = plot_of(
        rows(&[5, 50, 51]),
        &[(Aesthetic::X, "g"), (Aesthetic::Y, "a")],
        false,
    );
    let scene = with_layer(&plot, boxes.clone()).1;
    assert_eq!(named(&scene.panels[0].layers[0], COUNT), [65.0, 132.0]);
    // `tapply(a, list(site, g), length)`: 40 and 80 in `n`, 26 and 54 in `s`.
    let plot = plot_of(rows(&[]), &[(Aesthetic::X, "g"), (Aesthetic::Y, "a")], true);
    let scene = with_layer(&plot, boxes).1;
    assert_eq!(named(&scene.panels[0].layers[0], COUNT), [40.0, 80.0]);
    assert_eq!(named(&scene.panels[1].layers[0], COUNT), [26.0, 54.0]);
}

/// Six estimates with what a viewer shows of each: `se`, one of them missing.
fn estimates() -> Frame {
    frame(
        "e",
        vec![
            ("x", numbers(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0])),
            (
                "y",
                floats(&[Some(0.5), Some(1.5), None, Some(2.5), Some(3.5), Some(4.5)]),
            ),
            (
                "se",
                floats(&[Some(0.1), None, Some(0.3), Some(0.4), Some(0.5), Some(0.6)]),
            ),
        ],
    )
}

#[test]
fn a_plot_names_what_a_viewer_shows_of_each_row() {
    let mut plot = plot_of(
        estimates(),
        &[(Aesthetic::X, "x"), (Aesthetic::Y, "y")],
        false,
    );
    // A plot the script builds names nothing, and its points say nothing more.
    let plain = with_layer(&plot, points(1.0)).1;
    assert!(plain.panels[0].layers[0].values.is_empty());
    assert!(!plain.to_json().contains("\"values\""));
    plot.shown = vec![
        ("se".to_string(), "standard error".to_string()),
        ("absent".to_string(), "nothing".to_string()),
    ];
    let (with_points, drawn) = with_layer(&plot, points(1.0));
    let layer = &drawn.panels[0].layers[0];
    // The third row has no `y` and draws no mark: each value is that of its mark's row.
    assert_eq!(layer.rows, [1, 2, 4, 5, 6]);
    assert_eq!(layer.values.len(), 1);
    assert_eq!(layer.values[0].name, "se");
    assert_eq!(layer.values[0].title, "standard error");
    let se = &layer.values[0].values;
    assert_eq!(
        (se[0], se[2], se[3], se[4], se[1].is_nan()),
        (0.1, 0.4, 0.5, 0.6, true)
    );
    // A value that is missing is written as `null`.
    assert!(drawn.to_json().contains(
        "\"values\": [\n            {\n              \"name\": \"se\",\n              \"title\": \"standard error\",\n              \"values\": [0.1, null, 0.4, 0.5, 0.6]\n            }\n          ]"
    ));
    // A layer with a frame of its own draws other rows, and says nothing of these; a line
    // across the panel is drawn from no row.
    let own = PlotLayer {
        data: Some(frame(
            "other",
            vec![("x", numbers(&[2.0, 3.0])), ("y", numbers(&[1.0, 2.0]))],
        )),
        ..points(1.0)
    };
    let scene = with_layer(&with_points, own).1;
    assert_eq!(scene.panels[0].layers[0].values.len(), 1);
    assert!(scene.panels[0].layers[1].values.is_empty());
}

#[test]
fn a_curve_the_engine_computed_says_so_and_takes_nothing_of_a_row() {
    use zeff_core::value::Kernel;
    let mut plot = plot_of(
        rows(&[]),
        &[(Aesthetic::X, "k"), (Aesthetic::Y, "a")],
        false,
    );
    // Even where the plot names a variable to show of each row.
    plot.shown = vec![("a".to_string(), "a".to_string())];
    let fitted = PlotLayer {
        mark: Mark::Lines,
        stat: Some(Stat::Line { level: 0.95 }),
        ..points(1.0)
    };
    let (plot, _) = with_layer(&plot, points(1.0));
    let (_, drawn) = with_layer(&plot, fitted);
    let layers = &drawn.panels[0].layers;
    assert_eq!(layers[0].computed, None);
    assert_eq!(layers[0].values.len(), 1);
    for layer in &layers[1..] {
        assert_eq!(layer.computed, Some("fit"), "{:?}", layer.mark);
        assert!(layer.values.is_empty(), "{:?}", layer.mark);
    }
    assert!(layers.len() >= 2);
    let plot = plot_of(rows(&[]), &[(Aesthetic::X, "a")], false);
    let curve = PlotLayer {
        mark: Mark::Lines,
        stat: Some(Stat::Density {
            bandwidth: None,
            adjust: 1.0,
            kernel: Kernel::Gaussian,
        }),
        ..points(1.0)
    };
    let drawn = with_layer(&plot, curve).1;
    assert_eq!(drawn.panels[0].layers[0].computed, Some("density"));
    assert!(drawn.to_json().contains("\"computed\": \"density\""));
}

#[test]
fn the_values_of_a_layer_are_the_same_however_often_its_scene_is_derived() {
    let plot = plot_of(
        rows(&[7]),
        &[(Aesthetic::X, "a"), (Aesthetic::Fill, "g")],
        true,
    );
    let (plot, first) = with_layer(&plot, bins(BinScale::Percent));
    assert_eq!(scene(&plot), first);
    assert_eq!(scene(&plot).to_json(), first.to_json());
}

/// The layers of every panel of a scene.
fn layers(scene: &Scene) -> impl Iterator<Item = &Layer> {
    scene.panels.iter().flat_map(|panel| panel.layers.iter())
}

/// The case the property met on the build machine (21 December 2026): two rows in two
/// panels, the row of the first without a value. The first panel draws no box and counts
/// no mark, and the second counts its one row.
#[test]
fn a_panel_without_a_box_counts_no_mark() {
    let d = frame(
        "d",
        vec![
            ("a", floats(&[None, Some(0.0)])),
            ("g", texts(&["g0", "g0"])),
            ("site", texts(&["s0", "s1"])),
        ],
    );
    let plot = plot_of(d, &[(Aesthetic::X, "g"), (Aesthetic::Y, "a")], true);
    let boxes = PlotLayer {
        mark: Mark::Box(true),
        ..points(1.0)
    };
    let drawn = with_layer(&plot, boxes).1;
    assert_eq!(drawn.panels.len(), 2);
    let (none, one) = (&drawn.panels[0].layers[0], &drawn.panels[1].layers[0]);
    assert!(none.x.is_empty());
    assert!(none.values.iter().all(|shown| shown.values.is_empty()));
    assert_eq!(one.x.len(), 1);
    assert_eq!(named(one, COUNT), [1.0]);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(64)))]

    /// Whatever the rows, their groups and their panels: every row with a value is counted
    /// in one bin, one bar and one box, a list has a number for each mark, and the shares of
    /// the bars of a panel are those of its rows and sum to one.
    #[test]
    fn every_row_with_a_value_is_counted_once(
        given in prop::collection::vec(
            (prop::option::weighted(0.9, -50i32..50), 0u8..3, 0u8..2, 0u8..4),
            1..60,
        ),
        parted in any::<bool>(),
        how in prop::sample::select(vec![Arrangement::Dodge, Arrangement::Stack]),
    ) {
        let value: Vec<Option<f64>> = given.iter().map(|row| row.0.map(|v| f64::from(v) / 4.0)).collect();
        let group: Vec<String> = given.iter().map(|row| format!("g{}", row.1)).collect();
        let site: Vec<String> = given.iter().map(|row| format!("s{}", row.2)).collect();
        let place: Vec<f64> = given.iter().map(|row| f64::from(row.3)).collect();
        let held = value.iter().flatten().count() as f64;
        let build = || {
            frame(
                "d",
                vec![
                    ("a", floats(&value)),
                    ("g", Column::strs(group.iter().map(|g| Some(g.as_str())))),
                    ("site", Column::strs(site.iter().map(|s| Some(s.as_str())))),
                    ("k", numbers(&place)),
                ],
            )
        };
        // The bins of a histogram.
        let plot = plot_of(build(), &[(Aesthetic::X, "a"), (Aesthetic::Fill, "g")], parted);
        let drawn = with_layer(&plot, bins(BinScale::Fraction)).1;
        let mut counted = 0.0;
        for layer in layers(&drawn) {
            prop_assert!(layer.values.len() <= 1);
            for shown in &layer.values {
                prop_assert_eq!(shown.values.len(), layer.x.len());
                counted += shown.values.iter().sum::<f64>();
            }
        }
        prop_assert_eq!(counted, held);
        // The bars that count rows, at the places of `k`.
        let plot = plot_of(build(), &[(Aesthetic::X, "k"), (Aesthetic::Fill, "g")], parted);
        let drawn = with_layer(&plot, bars(how)).1;
        let mut counted = 0.0;
        for layer in layers(&drawn) {
            let (counts, shares) = (named(layer, COUNT), named(layer, SHARE));
            prop_assert_eq!(counts.len(), layer.x.len());
            prop_assert_eq!(shares.len(), layer.x.len());
            let rows: f64 = counts.iter().sum();
            for (count, share) in counts.iter().zip(shares) {
                prop_assert_eq!(*share, count / rows);
            }
            prop_assert!((shares.iter().sum::<f64>() - 1.0).abs() < 1e-12);
            counted += rows;
        }
        prop_assert_eq!(counted, given.len() as f64);
        // The boxes of `a` at each group.
        let plot = plot_of(build(), &[(Aesthetic::X, "g"), (Aesthetic::Y, "a")], parted);
        let boxes = PlotLayer { mark: Mark::Box(true), ..points(1.0) };
        let drawn = with_layer(&plot, boxes).1;
        let mut counted = 0.0;
        for layer in layers(&drawn) {
            // A panel none of whose rows has a value draws no box, and its list of counts
            // has a number for each mark as everywhere: none.
            if layer.x.is_empty() {
                prop_assert!(layer.values.iter().all(|shown| shown.values.is_empty()));
                continue;
            }
            prop_assert_eq!(named(layer, COUNT).len(), layer.x.len());
            counted += named(layer, COUNT).iter().sum::<f64>();
        }
        prop_assert_eq!(counted, held);
    }
}
