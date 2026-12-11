//! The rule behind `fit.influence_plot()` (catalogue row 630; open decision #218; release
//! 0.10.0, step 35), as a rule on numbers: which rows the plot names and where its two
//! upright lines stand, by hand and whatever the rows. The plots themselves, of real fits and
//! against R, are tested through the engine (`crates/zeff-engine/tests/influence_plot.rs`).

use proptest::prelude::*;
use zeff_regress::influence_plot::{Influence, NAMED};

fn of(rows: &[(f64, f64, f64)]) -> Influence {
    Influence {
        row: (0..rows.len()).collect(),
        leverage: rows.iter().map(|r| r.0).collect(),
        studentized: rows.iter().map(|r| r.1).collect(),
        cooks: rows.iter().map(|r| r.2).collect(),
        residual_name: "studentized residuals",
        parameters: 3.0,
        observations: rows.len() as f64,
    }
}

#[test]
fn the_rows_named_by_hand() {
    // Leverage, studentized residual, Cook's distance.
    let found = of(&[
        (0.10, 0.5, 0.01),
        (0.60, -0.2, 0.30), // the largest leverage, the second distance
        (0.20, 3.1, 0.40),  // the largest residual, the largest distance
        (0.15, -2.9, 0.20), // the second residual in size
        (0.50, 0.1, 0.02),  // the second leverage
        (0.12, 1.0, 0.03),
    ]);
    assert_eq!(found.named(), [1, 2, 3, 4]);
    // Twice and three times the mean leverage, 3 / 6.
    assert_eq!(found.cutoffs(), (1.0, 1.5));
}

#[test]
fn of_rows_that_tie_the_first_in_the_frame_is_named() {
    // Four rows the same in everything: the first two are named, for each measure.
    let found = of(&[(0.2, 1.0, 0.1); 4]);
    assert_eq!(found.named(), [0, 1]);
    // Rows on one spot share a name; a row elsewhere has its own.
    assert_eq!(found.labels(), [(0, "1, 2".to_string())]);
    // Two rows on one spot with the largest residuals and distances, and two others with
    // the largest leverages.
    let apart = of(&[
        (0.2, 3.0, 0.1),
        (0.2, 3.0, 0.1),
        (0.9, 0.1, 0.05),
        (0.8, 0.2, 0.04),
    ]);
    assert_eq!(
        apart.labels(),
        [
            (0, "1, 2".to_string()),
            (2, "3".to_string()),
            (3, "4".to_string())
        ]
    );
    // Fewer rows than names: all of them.
    assert_eq!(of(&[(0.2, 1.0, 0.1)]).named(), [0]);
    assert!(of(&[]).named().is_empty());
}

#[test]
fn rows_alike_in_one_measure_alone_keep_their_own_names() {
    // The first two rows have one leverage and the first and the third one residual, but no
    // two stand on one spot: each of the three named has a name of its own.
    let found = of(&[
        (0.9, 3.0, 0.5),
        (0.9, -1.0, 0.4),
        (0.2, 3.0, 0.1),
        (0.1, 0.1, 0.01),
    ]);
    assert_eq!(found.named(), [0, 1, 2]);
    assert_eq!(
        found.labels(),
        [
            (0, "1".to_string()),
            (1, "2".to_string()),
            (2, "3".to_string())
        ]
    );
}

fn property_cases(usual: u32) -> u32 {
    if std::env::var_os("CI").is_some() {
        usual
    } else {
        usual / 4
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(512)))]

    /// Whatever the rows: the names are places among them, in rising order, none twice, at
    /// most three times `NAMED`; the row of the largest of each measure is among them; no
    /// row left out has a larger leverage, distance or residual in size than every row named
    /// for that measure; and the names do not change when every distance is doubled, the
    /// leverages halved, or the residuals turned about.
    #[test]
    fn the_names_are_the_largest_of_each_measure(
        rows in prop::collection::vec((0.0f64..1.0, -5.0f64..5.0, 0.0f64..2.0), 1..60)
    ) {
        let found = of(&rows);
        let named = found.named();
        prop_assert!(!named.is_empty() && named.len() <= 3 * NAMED);
        prop_assert!(named.windows(2).all(|pair| pair[0] < pair[1]));
        prop_assert!(named.iter().all(|at| *at < rows.len()));
        let measures: [&dyn Fn(usize) -> f64; 3] = [
            &|at| rows[at].0,
            &|at| rows[at].1.abs(),
            &|at| rows[at].2,
        ];
        for measure in measures {
            let largest = (0..rows.len()).map(measure).fold(f64::NEG_INFINITY, f64::max);
            prop_assert!(named.iter().any(|at| measure(*at) == largest));
            // The `NAMED`-th largest value among the names bounds every row left out.
            let mut of_names: Vec<f64> = named.iter().map(|at| measure(*at)).collect();
            of_names.sort_by(|a, b| b.total_cmp(a));
            let bound = of_names[NAMED.min(of_names.len()) - 1];
            for at in 0..rows.len() {
                if !named.contains(&at) {
                    prop_assert!(measure(at) <= bound, "row {} left out", at);
                }
            }
        }
        let changed: Vec<(f64, f64, f64)> =
            rows.iter().map(|r| (r.0 / 2.0, -r.1, 2.0 * r.2)).collect();
        prop_assert_eq!(of(&changed).named(), named);
    }
}
