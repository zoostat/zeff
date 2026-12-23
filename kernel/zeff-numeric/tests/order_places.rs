//! The place of a sample quantile and the quantile between equal values (release 0.11.0, step
//! 52c). The default definition is held to R 4.6.0 to the bit on the cases of
//! `tests/reference/r/quantile_group.json`: places that are whole numbers but for the rounding
//! of the probability, which R takes as they are computed, and equal values, between which
//! every definition gives that value. Then by hand, by a sweep over every place of small
//! samples, and as properties of any sample.

use proptest::prelude::*;
use serde_json::Value as Json;
use std::path::Path;
use zeff_numeric::order::{default_quantile, quantile};

fn reference() -> Json {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/reference/r/quantile_group.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).expect("the R reference is JSON")
}

/// A number written by R with 17 significant digits, which name one double.
fn number(json: &Json) -> f64 {
    json.as_str().unwrap().parse().unwrap()
}

/// The number of cases of a property run: the usual number, multiplied by
/// `ZEFF_PROPERTY_MULTIPLIER` when the nightly job sets it (testing handbook, section 2.2).
fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

#[test]
fn quantiles_at_places_nearly_whole_and_between_equal_values_are_r_s_to_the_bit() {
    let reference = reference();
    let cases = reference["quantiles"].as_array().unwrap();
    assert_eq!(cases.len(), 55);
    let check = zeff_validation::check(
        "quantile of a frame",
        "r/quantile_group.json",
        "places nearly whole, and equal values",
    );
    let (mut default, mut between_equal) = (0, 0);
    for case in cases {
        let mut values: Vec<f64> = case["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(number)
            .collect();
        values.sort_by(f64::total_cmp);
        let (p, kind) = (number(&case["p"]), case["type"].as_u64().unwrap() as u8);
        let got = quantile(&values, p, kind).unwrap();
        let want = number(&case["value"]);
        check.close(
            &format!("{} values, type {kind} at {p}", values.len()),
            got,
            want,
            0.0,
            0.0,
        );
        assert_eq!(
            got.to_bits(),
            want.to_bits(),
            "{} values, type {kind} at {p}: {got:e} against R's {want:e}",
            values.len()
        );
        default += usize::from(kind == 7);
        if values.len() <= 6 && values.windows(2).any(|w| w[0] == w[1]) {
            // Between equal values, or at one of them: a value of the sample.
            assert!(values.contains(&got), "type {kind} at {p}: {got:e}");
            between_equal += 1;
        }
    }
    // The file holds what the test was written for: the default definition at its places, and
    // the nine definitions between equal values.
    assert_eq!((default, between_equal), (15, 49));
}

#[test]
fn the_place_is_taken_as_it_is_computed() {
    // Three tenths of ten steps on is 3.0000000000000004, and one more is 4 exactly: the
    // quantile is the fourth value, with no share of the fifth.
    let powers: Vec<f64> = (0..18).map(|k| f64::from(1u32 << k)).collect();
    let three_tenths = 3.0 * (1.0 / 10.0);
    assert!(10.0 * three_tenths > 3.0);
    assert_eq!(1.0 + 10.0 * three_tenths, 4.0);
    assert_eq!(quantile(&powers[..11], three_tenths, 7), Some(8.0));
    // Three seventeenths of seventeen steps on is 2.9999999999999996: the place is a hair
    // below the fourth, and so is the quantile, which is the fourth value less a share of
    // its distance from the third. R 4.6.0 gives 7.9999999999999982.
    let three_seventeenths = 3.0 * (1.0 / 17.0);
    let place = 1.0 + 17.0 * three_seventeenths;
    assert!(place < 4.0 && 4.0 - place < 1e-15);
    let share = place - 3.0;
    let q = quantile(&powers, three_seventeenths, 7).unwrap();
    assert_eq!(q, (1.0 - share) * 4.0 + share * 8.0);
    assert_eq!(q.to_bits(), 7.999_999_999_999_998_f64.to_bits());
    assert!(q < 8.0);
    // The row of the fourth value is above that quantile, so three rows are at or below it.
    assert_eq!(powers.iter().filter(|v| **v <= q).count(), 3);
    // The ends: the lowest and the highest value, with nothing looked at beyond them.
    assert_eq!(quantile(&powers, 0.0, 7), Some(1.0));
    assert_eq!(quantile(&powers, 1.0, 7), Some(131_072.0));
    assert_eq!(quantile(&[2.5], 0.3, 7), Some(2.5));
    // The same rule for a table that counts its rows: each value twice is the sample written
    // out, whose place is 1 + (2n − 1) p.
    let doubled: Vec<f64> = powers.iter().flat_map(|v| [*v, *v]).collect();
    for p in [0.0, 0.1, three_seventeenths, 0.5, 0.77, 1.0] {
        let counted = default_quantile(36.0, p, |j| powers[((j - 1.0) / 2.0).floor() as usize]);
        assert_eq!(Some(counted), quantile(&doubled, p, 7), "{p}");
    }
}

#[test]
fn powers_of_two_have_as_many_values_at_or_below_a_quantile_as_its_place_says() {
    // Among powers of two the quantile at a place that is no whole number is strictly between
    // its two neighbours, however near one of them the place is: 2^j (1 + h) with 0 < h < 1.
    // So the values at or below it are as many as the whole part of the place, for every
    // number of values, every number of groups and every end, with the probability formed
    // either way: k * (1 / g), as a table's groups have it, and k / g. An allowance for
    // rounding in the place fails this at eighteen values in seventeen groups.
    let powers: Vec<f64> = (0..60).map(|k| (1u64 << k) as f64).collect();
    let mut nearly_whole = 0;
    for n in 2..=60usize {
        for g in 2..=40u32 {
            for k in 1..g {
                for p in [
                    f64::from(k) * (1.0 / f64::from(g)),
                    f64::from(k) / f64::from(g),
                ] {
                    let place = 1.0 + (n as f64 - 1.0) * p;
                    let q = quantile(&powers[..n], p, 7).unwrap();
                    let at_or_below = powers[..n].iter().filter(|v| **v <= q).count();
                    assert_eq!(at_or_below as f64, place.floor(), "{n} values at {k}/{g}");
                    if place != place.round() && (place - place.round()).abs() < 1e-13 {
                        nearly_whole += 1;
                    }
                }
            }
        }
    }
    // The sweep meets the places it is for.
    assert!(nearly_whole > 100, "{nearly_whole}");
}

/// A sample with many equal values, of sizes that are awkward in binary.
fn tied() -> impl Strategy<Value = Vec<f64>> {
    prop::collection::vec(
        prop::sample::select(vec![0.1, 0.3, 0.7, 4.7, 5.8, 1e-300, -2.2, 1.0 / 3.0]),
        1..40,
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(400)))]

    /// Under each of the nine definitions a quantile is no lower than the lowest value and no
    /// higher than the highest, and the quantile of equal values is that value to the bit.
    #[test]
    fn a_quantile_lies_among_the_values(mut values in tied(), p in 0.0..=1.0_f64, kind in 1..=9u8) {
        values.sort_by(f64::total_cmp);
        let q = quantile(&values, p, kind).unwrap();
        let (lowest, highest) = (values[0], values[values.len() - 1]);
        prop_assert!(lowest <= q && q <= highest, "{q:e} outside {lowest:e} to {highest:e}");
        let same = vec![values[0]; values.len()];
        prop_assert_eq!(quantile(&same, p, kind).unwrap().to_bits(), values[0].to_bits());
    }

    /// Under each definition a quantile between two equal values is that value: wherever the
    /// quantile is not a value of the sample, it lies strictly between two that differ.
    #[test]
    fn a_quantile_that_is_no_value_lies_between_two_that_differ(
        mut values in tied(),
        p in 0.0..=1.0_f64,
        kind in 1..=9u8,
    ) {
        values.sort_by(f64::total_cmp);
        let q = quantile(&values, p, kind).unwrap();
        if !values.contains(&q) {
            let above = values.partition_point(|v| *v < q);
            prop_assert!(above > 0 && above < values.len());
            prop_assert!(values[above - 1] < q && q < values[above]);
        }
    }

    /// The default definition, written out: the place 1 + (n − 1) p as it is computed, the
    /// value there when the place is whole or its two neighbours are equal, and otherwise the
    /// two neighbours in the shares of the place's fraction.
    #[test]
    fn the_default_quantile_is_at_its_place(
        mut values in prop_oneof![tied(), prop::collection::vec(-1.0e6..1.0e6_f64, 1..60)],
        p in prop_oneof![
            0.0..=1.0_f64,
            (1..40u32, 2..41u32).prop_map(|(k, g)| (f64::from(k.min(g)) * (1.0 / f64::from(g))).min(1.0)),
        ],
    ) {
        values.sort_by(f64::total_cmp);
        let n = values.len();
        let place = 1.0 + (n as f64 - 1.0) * p;
        let lower = place.floor() as usize;
        let share = place - place.floor();
        let below = values[lower - 1];
        let q = quantile(&values, p, 7).unwrap();
        if share == 0.0 || values[lower] == below {
            prop_assert_eq!(q.to_bits(), below.to_bits());
        } else {
            let above = values[lower];
            prop_assert_eq!(q.to_bits(), ((1.0 - share) * below + share * above).to_bits());
            prop_assert!(below <= q && q <= above);
        }
    }
}
