//! The binned residuals behind `fit.residual_plot(kind: binned)` (catalogue row 624; open
//! decision #218; release 0.10.0, step 34), as a rule on numbers: a few rows worked by hand,
//! and what holds whatever the rows. The plots themselves, of real fits and against R, are
//! tested through the engine (`crates/zeff-engine/tests/residual_plot.rs`).

mod common;

use common::*;
use proptest::prelude::*;
use zeff_plot::residuals::{Bin, binned, envelope, usual_bins};

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-12 * a.abs().max(b.abs()).max(1.0)
}

#[test]
fn eight_rows_in_four_bins_by_hand() {
    // Fitted probabilities in order, two rows to a bin; residuals chosen to be easy.
    let p = [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8];
    let r = [0.5, -0.5, 0.2, 0.4, -0.1, -0.3, 0.0, 0.6];
    let bins = binned(&p, &r, &[1.0; 8], 4);
    assert_eq!(bins.len(), 4);
    let wanted = [
        // Mean probability, mean residual, 2 sd / √2 with sd over n − 1.
        (0.15, 0.0, 2.0 * (0.5f64).sqrt() / 2f64.sqrt()),
        (0.35, 0.3, 2.0 * (0.02f64).sqrt() / 2f64.sqrt()),
        (0.55, -0.2, 2.0 * (0.02f64).sqrt() / 2f64.sqrt()),
        (0.75, 0.3, 2.0 * (0.18f64).sqrt() / 2f64.sqrt()),
    ];
    for (bin, (fitted, residual, two_se)) in bins.iter().zip(wanted) {
        assert!(near(bin.fitted, fitted), "{bin:?}");
        assert!(near(bin.residual, residual), "{bin:?}");
        assert!(near(bin.two_se, two_se), "{bin:?}");
        assert_eq!(bin.n, 2.0);
    }
}

#[test]
fn rows_of_one_probability_are_never_parted() {
    // Six rows of one probability and two of another, in four bins: the ends at the ranks
    // 2, 4 and 6 are all the first value, taken once, so two bins and not four.
    let p = [0.3, 0.3, 0.3, 0.3, 0.3, 0.3, 0.9, 0.9];
    let r = [0.7, -0.3, -0.3, 0.7, -0.3, -0.3, 0.1, -0.9];
    let bins = binned(&p, &r, &[1.0; 8], 4);
    assert_eq!(bins.iter().map(|b| b.n).collect::<Vec<_>>(), [6.0, 2.0]);
    assert!(near(bins[0].fitted, 0.3) && near(bins[1].fitted, 0.9));
    assert!(near(bins[0].residual, 0.2 / 6.0) && near(bins[1].residual, -0.4));
    // One value throughout: one bin.
    let one = binned(&[0.5; 5], &[0.5, -0.5, 0.5, -0.5, 0.5], &[1.0; 5], 3);
    assert_eq!(one.len(), 1);
    assert_eq!(one[0].n, 5.0);
}

#[test]
fn a_bin_of_one_row_has_no_spread() {
    let bins = binned(&[0.2, 0.8], &[0.8, -0.8], &[1.0; 2], 2);
    assert_eq!(
        bins,
        [
            Bin {
                fitted: 0.2,
                residual: 0.8,
                two_se: 0.0,
                n: 1.0
            },
            Bin {
                fitted: 0.8,
                residual: -0.8,
                two_se: 0.0,
                n: 1.0
            },
        ]
    );
}

#[test]
fn the_band_of_the_qq_plot_by_hand() {
    // Three values: the plotting positions are (i − 3/8) / (3 + 1/4), so the middle one is a
    // half and its quantile nought, where the density of the normal is 1/√(2π). With the
    // line of intercept 1 and slope 2, the band there is 1 ∓ 1.959964 × 2 √(2π) × √(¼ / 3).
    let low = -0.869_423_773_288_886_1;
    let band = envelope(&[low, 0.0, -low], (1.0, 2.0));
    let half =
        1.959_963_984_540_054 * 2.0 * (2.0 * std::f64::consts::PI).sqrt() * (0.25f64 / 3.0).sqrt();
    assert!(
        near(band[1].0, 1.0 - half) && near(band[1].1, 1.0 + half),
        "{band:?}"
    );
    // The band is as wide on either side of the middle, and wider in the tails.
    assert!(near(band[0].1 - band[0].0, band[2].1 - band[2].0));
    assert!(band[0].1 - band[0].0 > band[1].1 - band[1].0);
    // About the line: its centre is the line at each quantile.
    for (z, (lower, upper)) in [low, 0.0, -low].iter().zip(&band) {
        assert!(near((lower + upper) / 2.0, 1.0 + 2.0 * z));
    }
    // A line that is flat has a band of no width; no values, no band.
    assert!(
        envelope(&[low, 0.0, -low], (1.0, 0.0))
            .iter()
            .all(|b| b.0 == 1.0 && b.1 == 1.0)
    );
    assert!(envelope(&[], (0.0, 1.0)).is_empty());
}

#[test]
fn the_usual_number_of_bins_is_that_of_the_rule() {
    // The whole part of the square root from a hundred, ten below, half for ten or fewer,
    // and never fewer than two.
    for (total, bins) in [
        (18_390.0, 135),
        (100.0, 10),
        (99.0, 10),
        (11.0, 10),
        (10.0, 5),
        (7.0, 3),
        (3.0, 2),
        (2.0, 2),
        (10_000.0, 100),
        (248_108.0, 498),
    ] {
        assert_eq!(usual_bins(total), bins, "{total}");
    }
}

/// Rows of a fitted probability, a residual and a whole weight; few distinct probabilities,
/// so that rows share them.
fn fitted_rows() -> impl Strategy<Value = Vec<(f64, f64, u8)>> {
    prop::collection::vec(
        (
            (1u32..40).prop_map(|k| f64::from(k) / 40.0),
            -1.0f64..1.0,
            1u8..5,
        ),
        2..120,
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(256)))]

    /// Whatever the rows: every row is in one bin, the bins are in the order of their
    /// probability and none is empty, there are no more than asked for, the mean residual
    /// of all is the mean of the bins weighted by their counts, and no band is below nought.
    #[test]
    fn the_bins_part_the_rows(rows in fitted_rows(), asked in 2usize..30) {
        let p: Vec<f64> = rows.iter().map(|r| r.0).collect();
        let r: Vec<f64> = rows.iter().map(|r| r.1).collect();
        let asked = asked.min(p.len());
        let bins = binned(&p, &r, &vec![1.0; p.len()], asked);
        prop_assert!(!bins.is_empty() && bins.len() <= asked);
        prop_assert_eq!(bins.iter().map(|b| b.n).sum::<f64>(), p.len() as f64);
        prop_assert!(bins.iter().all(|b| b.n >= 1.0 && b.two_se >= 0.0));
        prop_assert!(bins.windows(2).all(|w| w[0].fitted < w[1].fitted));
        let whole = r.iter().sum::<f64>() / r.len() as f64;
        let of_bins = bins.iter().map(|b| b.n * b.residual).sum::<f64>() / r.len() as f64;
        prop_assert!((whole - of_bins).abs() < 1e-12, "{} {}", whole, of_bins);
    }

    /// The bins do not depend on the order of the rows.
    #[test]
    fn the_order_of_the_rows_does_not_matter(rows in fitted_rows(), asked in 2usize..30, turn in 1usize..50) {
        let asked = asked.min(rows.len());
        let of = |rows: &[(f64, f64, u8)]| {
            let p: Vec<f64> = rows.iter().map(|r| r.0).collect();
            let r: Vec<f64> = rows.iter().map(|r| r.1).collect();
            let w: Vec<f64> = rows.iter().map(|r| f64::from(r.2)).collect();
            binned(&p, &r, &w, asked)
        };
        let mut turned = rows.clone();
        turned.rotate_left(turn % rows.len());
        turned.reverse();
        let (a, b) = (of(&rows), of(&turned));
        prop_assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(&b) {
            prop_assert!(near(x.fitted, y.fitted) && near(x.residual, y.residual));
            prop_assert!((x.two_se - y.two_se).abs() < 1e-12 && x.n == y.n);
        }
    }

    /// A row that counts three is three rows: the bins of weighted rows are those of the
    /// rows written out as many times.
    #[test]
    fn a_frequency_weight_is_so_many_rows(rows in fitted_rows(), asked in 2usize..30) {
        let asked = asked.min(rows.len());
        let p: Vec<f64> = rows.iter().map(|r| r.0).collect();
        let r: Vec<f64> = rows.iter().map(|r| r.1).collect();
        let w: Vec<f64> = rows.iter().map(|r| f64::from(r.2)).collect();
        let (mut long_p, mut long_r) = (Vec::new(), Vec::new());
        for row in &rows {
            for _ in 0..row.2 {
                long_p.push(row.0);
                long_r.push(row.1);
            }
        }
        let weighted = binned(&p, &r, &w, asked);
        let written = binned(&long_p, &long_r, &vec![1.0; long_p.len()], asked);
        prop_assert_eq!(weighted.len(), written.len());
        for (x, y) in weighted.iter().zip(&written) {
            prop_assert!(near(x.fitted, y.fitted) && near(x.residual, y.residual));
            prop_assert!((x.two_se - y.two_se).abs() < 1e-12 && x.n == y.n);
        }
    }
}

// ----- found in the coverage report of 10 December 2026 (release 0.10.0, step 49a3) -----

/// Asked for more bins than the rows count, the binned residuals give each row a bin of its
/// own: an end that would stand before the first row is left out, and two ends that fall on
/// one row are one (found in the coverage report of 10 December 2026, release 0.10.0, step
/// 49a3). `residual_plot` refuses `bins:` above the number of rows before it asks; the rule
/// itself answers.
#[test]
fn more_bins_than_rows_give_each_row_its_own_bin() {
    // Three rows in five bins. The running count is asked to reach ⌊3k/5⌋ for k = 1 to 4,
    // which is 0, 1, 1 and 2: no end, the first row twice, and the second row.
    let (p, r) = ([0.5, 0.2, 0.8], [-0.1, 0.3, 0.4]);
    let bins = binned(&p, &r, &[1.0; 3], 5);
    assert_eq!(
        bins,
        [
            Bin {
                fitted: 0.2,
                residual: 0.3,
                two_se: 0.0,
                n: 1.0
            },
            Bin {
                fitted: 0.5,
                residual: -0.1,
                two_se: 0.0,
                n: 1.0
            },
            Bin {
                fitted: 0.8,
                residual: 0.4,
                two_se: 0.0,
                n: 1.0
            },
        ]
    );
    // One row in two bins: the one end would stand before the row, and there is one bin.
    assert_eq!(
        binned(&[0.4], &[0.6], &[1.0], 2),
        [Bin {
            fitted: 0.4,
            residual: 0.6,
            two_se: 0.0,
            n: 1.0
        }]
    );
}

/// What a script prints, its messages aside.
fn printed(script: &str) -> String {
    let outcome = zeff_testkit::run(script);
    assert_eq!(outcome.exit_code, 0, "{script}\n{}", outcome.output.stderr);
    outcome.output.stdout
}

/// The plots a script printed, one text for each.
fn plots(printed: &str) -> Vec<&str> {
    let starts: Vec<usize> = printed.match_indices("plot: ").map(|(at, _)| at).collect();
    starts
        .iter()
        .enumerate()
        .map(|(i, &from)| &printed[from..starts.get(i + 1).copied().unwrap_or(printed.len())])
        .collect()
}

/// A fit in which one row alone has a standardized residual: two regressors that each mark
/// one row, no intercept, and a third row both leave out. The two marked rows are fitted
/// exactly, with a leverage of one; the third has a leverage of nought and the whole of the
/// residual, 3, which is also the residual standard error on its one degree of freedom, so
/// its standardized residual is 1. A Q–Q plot of one value is one point, at the middle
/// quantile, with no line through quartiles and no band, since one value has neither (found
/// in the coverage report of 10 December 2026, release 0.10.0, step 49a3).
#[test]
fn one_standardized_residual_is_one_point_with_no_line_and_no_band() {
    const FIT: &str = "let d = frame(y = [1.0, 2.0, 3.0], a = [1.0, 0.0, 0.0], b = [0.0, 1.0, 0.0])\nlet m = d.reg(y ~ a + b - 1)\n";
    let text = printed(&format!(
        "{FIT}m.residual_plot(kind: qq)\nm.residual_plot(kind: scale_location)\nm.residual_plot()\n"
    ));
    let drawn = plots(&text);
    assert_eq!(drawn.len(), 3, "{text}");
    // The Q–Q plot: the middle quantile of the normal is 0 and the value is 1; a scale of
    // one value reaches half a unit to either side of it.
    let qq = drawn[0];
    for line in [
        "plot: standardized against theoretical\n",
        "  x      quantiles of the standard normal   linear   -0.5 to 0.5   -0.4, -0.2, 0, 0.2, 0.4\n",
        "  y      standardized residuals             linear   0.5 to 1.5    0.6, 0.8, 1, 1.2, 1.4\n",
        "      1   points   the frame       1   size 4.5, alpha 1\n",
    ] {
        assert!(qq.contains(line), "{line}\n{qq}");
    }
    assert!(!qq.contains("ribbon") && !qq.contains("lines"), "{qq}");
    // The scale–location plot: the same row, at its fitted value, 0, and √|1|.
    let scale = drawn[1];
    for line in [
        "  x      fitted values               linear   -0.5 to 0.5   -0.4, -0.2, 0, 0.2, 0.4\n",
        "  y      √|standardized residuals|   linear   0.5 to 1.5    0.6, 0.8, 1, 1.2, 1.4\n",
        "      1   points   the frame       1   size 4.5, alpha 1\n",
    ] {
        assert!(scale.contains(line), "{line}\n{scale}");
    }
    // The three panels: the row once in each, the line at nought across the first panel,
    // and neither the line nor the band of the Q–Q panel.
    let all = drawn[2];
    for line in [
        "      1   points   the frame           3   size 4.5, alpha 1\n",
        "      2   lines    its own frame       2   width 1, 1 line\n",
        "panels: 3 by panel: residuals against fitted, normal Q–Q, scale–location, each with its own `x` and `y` axes\n",
    ] {
        assert!(all.contains(line), "{line}\n{all}");
    }
    assert!(!all.contains("ribbon"), "{all}");
}

/// Under frequency weights a row stands for so many observations, and each is drawn. With
/// a fixed effect the fit keeps its rows by the levels of the effect and not in the order of
/// the frame, and the number each row stands for must go with its own row: every kind of
/// plot is the one of the same model fitted to the rows written out, in what it prints and
/// in the figure it writes (found in the coverage report of 10 December 2026, release
/// 0.10.0, step 49a3).
#[test]
fn frequency_weights_under_a_fixed_effect_draw_each_row_as_often_as_it_counts() {
    // Eight rows in two groups, alternately, standing for 19 observations.
    const FITS: &str = "let d = frame(
    y = [1.0, 2.0, 4.0, 3.0, 7.0, 5.0, 6.0, 9.0],
    x = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 9.0],
    g = [\"b\", \"a\", \"b\", \"a\", \"b\", \"a\", \"b\", \"a\"],
    w = [2, 1, 2, 4, 3, 4, 1, 2]
)
let e = frame(
    y = [1.0, 1.0, 2.0, 4.0, 4.0, 3.0, 3.0, 3.0, 3.0, 7.0, 7.0, 7.0, 5.0, 5.0, 5.0, 5.0, 6.0, 9.0, 9.0],
    x = [1.0, 1.0, 2.0, 3.0, 3.0, 4.0, 4.0, 4.0, 4.0, 5.0, 5.0, 5.0, 6.0, 6.0, 6.0, 6.0, 7.0, 9.0, 9.0],
    g = [\"b\", \"b\", \"a\", \"b\", \"b\", \"a\", \"a\", \"a\", \"a\", \"b\", \"b\", \"b\", \"a\", \"a\", \"a\", \"a\", \"b\", \"a\", \"a\"]
)
let weighted = d.reg(y ~ x, fe: g, weights: w, weight_type: frequency)
let written = e.reg(y ~ x, fe: g)
";
    const KINDS: [&str; 5] = [
        "kind: fitted",
        "kind: qq",
        "kind: scale_location",
        "kind: histogram, bins: 3",
        "",
    ];
    let mut script = FITS.to_string();
    for kind in KINDS {
        script.push_str(&format!(
            "weighted.residual_plot({kind})\nwritten.residual_plot({kind})\n"
        ));
    }
    let text = printed(&script);
    let drawn = plots(&text);
    assert_eq!(drawn.len(), 2 * KINDS.len(), "{text}");
    for (pair, kind) in drawn.chunks(2).zip(KINDS) {
        assert_eq!(pair[0], pair[1], "{kind}");
    }
    // The 19 observations are drawn, and in the three panels each of them three times.
    assert!(
        drawn[0].contains("      1   points   the frame      19   size 4.5, alpha 1\n"),
        "{}",
        drawn[0]
    );
    assert!(
        drawn[8].contains("      2   points   the frame          57   size 4.5, alpha 1\n"),
        "{}",
        drawn[8]
    );
    // The histogram counts the observations and not the rows. Its three bins are 1.05443
    // wide from -2.14033; the residuals of rows 1, 4 and 6 (-0.650, -0.154 and -0.317) lie
    // in the second, and those rows stand for 2, 4 and 4 observations: a bin of 10, the
    // highest, which the axis of the counts is drawn to hold.
    for line in [
        "      1   histogram   the frame       3   3 bins of 1.054426 from -2.140325\n",
        "  y      count       linear   -0.5 to 10.5            0, 2, 4, 6, 8, 10\n",
    ] {
        assert!(drawn[6].contains(line), "{line}\n{}", drawn[6]);
    }
    // The figures, written as SVG: the same file from the weighted fit and from the rows
    // written out.
    let (fs, project) = zeff_testkit::project();
    let mut exports = FITS.to_string();
    for (i, kind) in ["kind: fitted", "kind: histogram, bins: 3", ""]
        .iter()
        .enumerate()
    {
        exports.push_str(&format!(
            "weighted.residual_plot({kind}).export(\"output/weighted_{i}.svg\")\nwritten.residual_plot({kind}).export(\"output/written_{i}.svg\")\n"
        ));
    }
    let outcome = zeff_testkit::run_script(&fs, &project, "scripts/main.zeff", &exports);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let read = |name: &str| -> Vec<u8> {
        zeff_testkit::FileSystem::read(&fs, std::path::Path::new(&format!("/t/output/{name}")))
            .unwrap_or_else(|_| panic!("{name} was not written"))
    };
    for i in 0..3 {
        let weighted = read(&format!("weighted_{i}.svg"));
        assert!(weighted.starts_with(b"<svg") || weighted.starts_with(b"<?xml"));
        assert!(
            weighted == read(&format!("written_{i}.svg")),
            "figure {i} differs"
        );
    }
}
