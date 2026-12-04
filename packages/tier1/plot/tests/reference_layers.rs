//! The three statistical layers against R (release 0.10.0, step 46g; Language Reference,
//! section 7.6, "Statistical layers"; `tests/reference/r/plot_layers.json`): on four series,
//! the bins of `histogram` under each rule with their counts, densities, fractions and
//! mid-points, as `hist`; the line of `density` under each of the six kernels, its 512
//! places as `density` and its heights as the mean of the kernel over the values; and the
//! five numbers of `boxplot` with the values beyond its whiskers, as `boxplot.stats`. Each
//! comparison is in full and reports to the validation record.

mod common;

use common::*;
use serde_json::Value;
use zeff_core::value::{Aesthetic, BinRule, BinScale, Kernel, Mark, Plot, PlotLayer, Stat};
use zeff_plot::scene::{Scene, start, with_layer};
use zeff_testkit::root;

const REFERENCE: &str = "r/plot_layers.json";

fn reference() -> Value {
    let text = std::fs::read_to_string(root().join("tests/reference/r/plot_layers.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

/// A number of the file, written as text at fifteen digits.
fn number(value: &Value) -> f64 {
    value.as_str().unwrap().parse().unwrap()
}

fn numbers_of(value: &Value) -> Vec<f64> {
    value.as_array().unwrap().iter().map(number).collect()
}

/// A column of the large wages file, its missing values left out.
fn wages(column: usize) -> Vec<f64> {
    let text = std::fs::read_to_string(root().join("tests/datasets/wages_large.csv")).unwrap();
    text.lines()
        .skip(1)
        .filter_map(|line| line.split(',').nth(column).unwrap().parse().ok())
        .collect()
}

/// The values of a series, by the label the file gives it.
fn values(label: &str) -> Vec<f64> {
    match label {
        "the 200 values of the series" => (1..=200)
            .map(|i| f64::from((i * 37) % 101) + f64::from(i % 7) * 0.25)
            .collect(),
        "the 57 values of the series" => (1..=57)
            .map(|i| f64::from((i * i) % 23) / 4.0 + f64::from(i) / 100.0)
            .collect(),
        "wage of the large wages file" => wages(1),
        "hours of the large wages file" => wages(2),
        other => panic!("no series is called {other}"),
    }
}

/// The scene of one layer over a series: as `x` for a histogram or a density, as `y` for a
/// box.
fn scene(values: &[f64], aesthetic: Aesthetic, layer: PlotLayer) -> Scene {
    let plot: Plot = start(
        frame("d", vec![("v", numbers(values))]),
        vec![mapped(aesthetic, "v")],
        Vec::new(),
    );
    with_layer(&plot, layer).1
}

fn bins(rule: BinRule, scale: BinScale) -> PlotLayer {
    PlotLayer {
        mark: Mark::Bars(zeff_core::value::Arrangement::Stack),
        width: Some(1.0),
        stat: Some(Stat::Bins {
            rule,
            binwidth: None,
            start: None,
            scale,
        }),
        ..points(1.0)
    }
}

#[test]
fn the_bins_of_a_histogram_are_those_of_hist() {
    let reference = reference();
    for case in reference["cases"].as_array().unwrap() {
        let label = case["label"].as_str().unwrap();
        let x = values(label);
        assert_eq!(x.len() as u64, case["n"].as_u64().unwrap(), "{label}");
        let check = zeff_validation::check("histogram of a plot", REFERENCE, label);
        for (name, rule) in [
            ("sturges", BinRule::Sturges),
            ("scott", BinRule::Scott),
            ("fd", BinRule::Fd),
        ] {
            let wanted = &case["histogram"][name];
            let counted = scene(&x, Aesthetic::X, bins(rule, BinScale::Count));
            let layer = &counted.panels[0].layers[0];
            let counts: Vec<f64> = wanted["counts"]
                .as_array()
                .unwrap()
                .iter()
                .map(|count| count.as_f64().unwrap())
                .collect();
            check.same(
                &format!("the number of bins, {name}"),
                &layer.y.len(),
                &counts.len(),
            );
            check.same(&format!("the counts, {name}"), &layer.y, &counts);
            let width = number(&wanted["width"]);
            for (i, (found, mid)) in layer.x.iter().zip(numbers_of(&wanted["mids"])).enumerate() {
                check.close(&format!("mid-point {i}, {name}"), *found, mid, 1e-12, 0.0);
                check.close(
                    &format!("width {i}, {name}"),
                    layer.span[i],
                    width,
                    1e-12,
                    0.0,
                );
            }
            for (scale, key) in [
                (BinScale::Density, "density"),
                (BinScale::Fraction, "fraction"),
            ] {
                let scaled = scene(&x, Aesthetic::X, bins(rule, scale));
                let heights = &scaled.panels[0].layers[0].y;
                assert_eq!(heights.len(), counts.len());
                for (i, (found, height)) in heights.iter().zip(numbers_of(&wanted[key])).enumerate()
                {
                    check.close(&format!("{key} {i}, {name}"), *found, height, 1e-12, 0.0);
                }
            }
        }
    }
}

#[test]
fn the_line_of_a_density_is_the_mean_of_the_kernel_at_the_places_of_density() {
    let reference = reference();
    for case in reference["cases"].as_array().unwrap() {
        let label = case["label"].as_str().unwrap();
        let x = values(label);
        let check = zeff_validation::check("density of a plot", REFERENCE, label);
        for kernel in [
            Kernel::Gaussian,
            Kernel::Epanechnikov,
            Kernel::Rectangular,
            Kernel::Triangular,
            Kernel::Biweight,
            Kernel::Cosine,
        ] {
            let name = kernel.name();
            let wanted = &case["density"][name];
            let layer = PlotLayer {
                mark: Mark::Lines,
                stat: Some(Stat::Density {
                    bandwidth: None,
                    adjust: 1.0,
                    kernel,
                }),
                ..points(1.0)
            };
            let drawn = scene(&x, Aesthetic::X, layer);
            let line = &drawn.panels[0].layers[0];
            assert_eq!((line.x.len(), line.y.len()), (512, 512), "{label}, {name}");
            // The first and the last place say the bandwidth: three of them beyond the ends.
            check.close(
                &format!("the first place, {name}"),
                line.x[0],
                number(&wanted["from"]),
                1e-12,
                0.0,
            );
            check.close(
                &format!("the last place, {name}"),
                line.x[511],
                number(&wanted["to"]),
                1e-12,
                0.0,
            );
            let places = wanted["places"].as_array().unwrap();
            let at = numbers_of(&wanted["at"]);
            let heights = numbers_of(&wanted["height"]);
            for ((place, at), height) in places.iter().zip(at).zip(heights) {
                let i = place.as_u64().unwrap() as usize - 1;
                check.close(
                    &format!("place {}, {name}", i + 1),
                    line.x[i],
                    at,
                    1e-12,
                    1e-12,
                );
                check.close(
                    &format!("the height at place {}, {name}", i + 1),
                    line.y[i],
                    height,
                    1e-10,
                    1e-14,
                );
            }
        }
    }
}

#[test]
fn the_five_numbers_of_a_box_are_those_of_boxplot_stats() {
    let reference = reference();
    for case in reference["cases"].as_array().unwrap() {
        let label = case["label"].as_str().unwrap();
        let x = values(label);
        let wanted = &case["box"];
        let check = zeff_validation::check("boxplot of a plot", REFERENCE, label);
        let layer = PlotLayer {
            mark: Mark::Box(true),
            ..points(1.0)
        };
        let drawn = scene(&x, Aesthetic::Y, layer);
        let boxed = &drawn.panels[0].layers[0];
        let five = [
            boxed.whiskers[0].0,
            boxed.low[0],
            boxed.middle[0],
            boxed.y[0],
            boxed.whiskers[0].1,
        ];
        for ((found, stat), what) in five.iter().zip(numbers_of(&wanted["stats"])).zip([
            "the lower end of the whiskers",
            "the lower hinge",
            "the median",
            "the upper hinge",
            "the upper end of the whiskers",
        ]) {
            check.close(what, *found, stat, 1e-12, 0.0);
        }
        let mut beyond: Vec<f64> = boxed.beyond.iter().map(|(_, value)| *value).collect();
        beyond.sort_by(f64::total_cmp);
        check.same(
            "how many values lie beyond the whiskers",
            &(beyond.len() as u64),
            &wanted["n_beyond"].as_u64().unwrap(),
        );
        check.same(
            "the values beyond the whiskers",
            &beyond,
            &numbers_of(&wanted["beyond"]),
        );
    }
}
