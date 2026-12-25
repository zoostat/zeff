//! Property tests: relations that must hold for any data, within rounding.

use proptest::prelude::*;
use zeff_numeric::{mean, sd, sum, variance};

fn data() -> impl Strategy<Value = Vec<f64>> {
    prop::collection::vec(-1.0e6..1.0e6_f64, 2..200)
}

fn scale(values: &[f64]) -> f64 {
    values.iter().fold(1.0, |m: f64, v| m.max(v.abs()))
}

proptest! {
    #[test]
    fn shifting_every_value_shifts_the_mean(values in data(), shift in -1.0e6..1.0e6_f64) {
        let shifted: Vec<f64> = values.iter().map(|v| v + shift).collect();
        let expected = mean(&values).unwrap() + shift;
        let bound = 1e-9 * (scale(&values) + shift.abs());
        prop_assert!((mean(&shifted).unwrap() - expected).abs() <= bound);
    }

    #[test]
    fn shifting_every_value_leaves_the_sd_unchanged(values in data(), shift in -1.0e6..1.0e6_f64) {
        let shifted: Vec<f64> = values.iter().map(|v| v + shift).collect();
        let before = sd(&values).unwrap();
        let after = sd(&shifted).unwrap();
        let bound = 1e-9 * (scale(&values) + shift.abs());
        prop_assert!((after - before).abs() <= bound, "{before} against {after}");
    }

    #[test]
    fn scaling_every_value_scales_the_sd(values in data(), factor in -1.0e3..1.0e3_f64) {
        let scaled: Vec<f64> = values.iter().map(|v| v * factor).collect();
        let expected = sd(&values).unwrap() * factor.abs();
        let actual = sd(&scaled).unwrap();
        prop_assert!((actual - expected).abs() <= 1e-9 * (expected + 1e-300));
    }

    #[test]
    fn the_variance_is_never_negative(values in data()) {
        prop_assert!(variance(&values).unwrap() >= 0.0);
    }

    #[test]
    fn reversing_the_order_changes_the_sum_by_no_more_than_rounding(values in data()) {
        let mut reversed = values.clone();
        reversed.reverse();
        let bound = 1e-12 * values.iter().map(|v| v.abs()).sum::<f64>();
        prop_assert!((sum(&values) - sum(&reversed)).abs() <= bound);
    }

    #[test]
    fn the_same_input_gives_the_same_bits_twice(values in data()) {
        prop_assert_eq!(sum(&values).to_bits(), sum(&values).to_bits());
        prop_assert_eq!(sd(&values).unwrap().to_bits(), sd(&values).unwrap().to_bits());
    }
}

// ----- the maths kernel (release 0.2.0, step 5) -----

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases_maths(300)))]

    /// The standard deviation follows its values to any size, weighted or not (release 0.11.0,
    /// step 52a; open decision #362): values multiplied by a power of two, from 2^-900 to 2^900,
    /// have a standard deviation multiplied by it, to the bit. Nothing is squared before it is
    /// brought to an ordinary size, so no square is lost to the smallest number or passes the
    /// largest. And the weighted variance of values of ordinary size is, to the bit, what the
    /// sum of w (x - m)^2 gives with no scaling.
    #[test]
    fn the_standard_deviation_follows_its_values_to_any_size(
        pairs in prop::collection::vec((-1.0e6..1.0e6_f64, 0.01..100.0_f64), 2..60),
        exponent in -900i32..=900,
        kind in prop::sample::select(vec![
            zeff_numeric::order::WeightKind::Frequency,
            zeff_numeric::order::WeightKind::Analytic,
            zeff_numeric::order::WeightKind::Sampling,
        ]),
    ) {
        use zeff_numeric::order::{WeightKind, weighted_mean, weighted_sd, weighted_variance};
        let values: Vec<f64> = pairs.iter().map(|p| p.0).collect();
        let weights: Vec<f64> = pairs.iter().map(|p| p.1).collect();
        let power = 2f64.powi(exponent);
        let moved: Vec<f64> = values.iter().map(|v| v * power).collect();
        // Values whose deviations are nothing but the rounding of their mean keep no digit
        // to follow, and a divisor that is not positive gives no variance.
        let total = sum(&weights);
        let frequency = kind == WeightKind::Frequency;
        prop_assume!(!frequency || total > 1.0);
        let plain = sd(&values).unwrap();
        prop_assert_eq!(sd(&moved).unwrap().to_bits(), (plain * power).to_bits());
        let weighted = weighted_sd(&values, &weights, kind).unwrap();
        prop_assert_eq!(
            weighted_sd(&moved, &weights, kind).unwrap().to_bits(),
            (weighted * power).to_bits()
        );
        let variance = weighted_variance(&values, &weights, kind).unwrap();
        prop_assert_eq!(weighted.to_bits(), variance.sqrt().to_bits());
        let mean = weighted_mean(&values, &weights).unwrap();
        let n = values.len() as f64;
        let (scale, divisor) = if frequency { (1.0, total - 1.0) } else { (n / total, n - 1.0) };
        let terms: Vec<f64> = values
            .iter()
            .zip(&weights)
            .map(|(x, w)| {
                let d = x - mean;
                w * scale * d * d
            })
            .collect();
        prop_assert_eq!(variance.to_bits(), (sum(&terms) / divisor).to_bits());
    }

    #[test]
    fn log_undoes_exp_and_the_circle_closes(x in -700.0f64..700.0) {
        let back = zeff_numeric::maths::log(zeff_numeric::maths::exp(x));
        prop_assert!((back - x).abs() <= 1e-13 * (1.0 + x.abs()), "log(exp({x})) = {back}");
        let (s, c) = (zeff_numeric::maths::sin(x), zeff_numeric::maths::cos(x));
        prop_assert!((s * s + c * c - 1.0).abs() <= 4e-16, "sin² + cos² at {x}: {}", s * s + c * c);
        let root = zeff_numeric::maths::sqrt(x.abs());
        // A correctly rounded root squared is within two units in the last place of x.
        prop_assert!((root * root - x.abs()).abs() <= 5e-16 * (1.0 + x.abs()));
    }

    #[test]
    fn rounding_is_idempotent_and_within_half_a_unit(x in -1e9f64..1e9, digits in -3i32..6) {
        use zeff_numeric::maths::{RoundingMode, round};
        for mode in [RoundingMode::Even, RoundingMode::Away] {
            let once = round(x, digits, mode);
            prop_assert_eq!(round(once, digits, mode).to_bits(), once.to_bits(), "idempotent");
            let unit = 10f64.powi(-digits);
            // Within half a unit of the exact value, allowing for the spacing of doubles at x.
            prop_assert!((once - x).abs() <= unit / 2.0 + 1e-15 * (1.0 + x.abs()), "round({x}, {digits}) = {once}");
            prop_assert!(once.is_finite());
        }
    }

    #[test]
    fn floored_division_and_remainder_recompose(a in any::<i64>(), b in any::<i64>()) {
        use zeff_numeric::maths::{div_int, mod_int};
        prop_assume!(b != 0);
        if a == i64::MIN && b == -1 {
            prop_assert_eq!(div_int(a, b), None);
            prop_assert_eq!(mod_int(a, b), Some(0));
        } else {
            let (q, r) = (div_int(a, b).unwrap(), mod_int(a, b).unwrap());
            prop_assert_eq!((b as i128) * (q as i128) + (r as i128), a as i128);
            prop_assert!(r == 0 || (r < 0) == (b < 0), "the remainder takes the sign of b");
            prop_assert!((r as i128).abs() < (b as i128).abs());
        }
    }
}

/// The number of cases of a property run: the usual number, multiplied by `ZEFF_PROPERTY_MULTIPLIER`
/// when the nightly job sets it (testing handbook, section 2.2).
fn property_cases_maths(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

// ----- the special functions (release 0.3.0, step 2) -----

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases_maths(200)))]

    /// Γ(x + 1) = x Γ(x), and ln Γ likewise, for x where neither side overflows.
    #[test]
    fn the_gamma_recurrence_holds(x in 0.05..150.0_f64) {
        use zeff_numeric::special::{gamma, log_gamma};
        let left = gamma(x + 1.0);
        let right = x * gamma(x);
        prop_assert!((left - right).abs() <= 1e-13 * right.abs(), "gamma: {left} against {right}");
        let left = log_gamma(x + 1.0);
        let right = log_gamma(x) + x.ln();
        prop_assert!((left - right).abs() <= 1e-13 * right.abs().max(1.0), "log_gamma: {left} against {right}");
    }

    /// Both tails of every incomplete function sum to one, lie in [0, 1], and the lower tail does
    /// not fall as x rises.
    #[test]
    fn the_incomplete_functions_are_probabilities(
        a in 0.05..2000.0_f64, b in 0.05..2000.0_f64, x in 0.0..1.0_f64, y in 0.0..1.0_f64
    ) {
        use zeff_numeric::special::{incomplete_beta, incomplete_gamma};
        let gx = x * 3.0 * a;
        let gy = y * 3.0 * a;
        let g1 = incomplete_gamma(a, gx.min(gy));
        let g2 = incomplete_gamma(a, gx.max(gy));
        prop_assert!((0.0..=1.0).contains(&g1.lower) && (0.0..=1.0).contains(&g1.upper));
        prop_assert!((g1.lower + g1.upper - 1.0).abs() <= 1e-14);
        prop_assert!(g1.lower <= g2.lower + 1e-15, "P not monotone: {} then {}", g1.lower, g2.lower);
        let b1 = incomplete_beta(a, b, x.min(y));
        let b2 = incomplete_beta(a, b, x.max(y));
        prop_assert!((0.0..=1.0).contains(&b1.lower) && (0.0..=1.0).contains(&b1.upper));
        prop_assert!((b1.lower + b1.upper - 1.0).abs() <= 1e-14);
        prop_assert!(b1.lower <= b2.lower + 1e-15, "I not monotone: {} then {}", b1.lower, b2.lower);
        // Symmetry: I_x(a, b) = 1 - I_{1-x}(b, a).
        let direct = incomplete_beta(a, b, x);
        // 1 − x is rounded, and a tail's sensitivity to x is about a / x, so a far tail may move
        // by a / x units in the last place: within 1e-9 here (a up to 2000, x down to 1e-3 or so).
        let mirrored = incomplete_beta(b, a, 1.0 - x);
        prop_assert!((direct.lower - mirrored.upper).abs() <= 1e-9 * direct.lower.max(mirrored.upper) + 1e-300,
            "symmetry: {} against {}", direct.lower, mirrored.upper);
    }

    /// The incomplete beta function at any size, to a million million and up to nine standard
    /// deviations from the mean: both tails lie in [0, 1] and sum to one, the lower tail does not
    /// fall as x rises (within the class, for two points computed by different methods), the two
    /// sides mirror each other exactly, and the density is the slope of the function: over a
    /// short step of a thousandth of a standard deviation the lower tail rises by the density at
    /// the middle times the step, to the third order of the step.
    #[test]
    fn the_incomplete_beta_function_is_a_probability_at_any_size(
        log_a in -1.0..12.0_f64, log_b in -1.0..12.0_f64, z in -9.0..9.0_f64, w in -9.0..9.0_f64
    ) {
        use zeff_numeric::special::{beta_density, beta_deviation, incomplete_beta, incomplete_beta_at};
        let (a, b) = (10f64.powf(log_a), 10f64.powf(log_b));
        let sum = a + b;
        let mean = a / sum;
        let sd = (a * b / (sum * sum * (sum + 1.0))).sqrt();
        // A point that would fall outside (0, 1), beside a small parameter, is brought to a
        // thousandth of the way from the mean to that end.
        let inside = |x: f64| x.max(mean * 1e-3).min(1.0 - (1.0 - mean) * 1e-3);
        let (x1, x2) = (inside(mean + z.min(w) * sd), inside(mean + z.max(w) * sd));
        let (t1, t2) = (incomplete_beta(a, b, x1), incomplete_beta(a, b, x2));
        for t in [t1, t2] {
            prop_assert!((0.0..=1.0).contains(&t.lower) && (0.0..=1.0).contains(&t.upper), "{t:?}");
            prop_assert!((t.lower + t.upper - 1.0).abs() <= 1e-15, "{t:?}");
        }
        prop_assert!(t1.lower <= t2.lower * (1.0 + 1e-12), "I falls: {} then {}", t1.lower, t2.lower);
        prop_assert!(t2.upper <= t1.upper * (1.0 + 1e-12), "the upper tail rises: {} then {}", t1.upper, t2.upper);
        let (y1, deviation) = (1.0 - x1, beta_deviation(a, b, x1));
        let mirrored = incomplete_beta_at(b, a, y1, x1, -deviation);
        prop_assert_eq!((t1.lower, t1.upper), (mirrored.upper, mirrored.lower));
        // The slope, where the function is neither minute nor within rounding of its ends, where
        // a thousandth of a standard deviation is many doubles wide, and where the density bends
        // little over it: the rise over a step h differs from the slope by h² f'' / (24 f) of
        // itself, and f'' / f = ((a - 1) / x - (b - 1) / y)² - (a - 1) / x² - (b - 1) / y².
        let step = 0.001 * sd;
        let (below, above) = (x1 - step / 2.0, x1 + step / 2.0);
        let slope_of_log = (a - 1.0) / x1 - (b - 1.0) / y1;
        let bend = slope_of_log * slope_of_log - (a - 1.0) / (x1 * x1) - (b - 1.0) / (y1 * y1);
        let steady = step * step / 24.0 * bend.abs() < 1e-4;
        if t1.lower > 1e-200 && t1.upper > 1e-200 && step > 1e-6 * x1.min(y1) && steady && below > 0.0 && above < 1.0 {
            let (low, high) = (incomplete_beta(a, b, below), incomplete_beta(a, b, above));
            let rise = if t1.lower <= t1.upper { high.lower - low.lower } else { low.upper - high.upper };
            let slope = beta_density(a, b, x1) * (above - below);
            prop_assert!((rise - slope).abs() <= 1e-3 * slope, "a = {a}, b = {b}, x = {x1}: a rise of {rise:e} against {slope:e}");
        }
    }

    /// Every inverse undoes its function: the probability comes back within the class tolerance,
    /// or, where the function is so steep that the doubles around the quantile straddle p (a beta
    /// tail within 1e-13 of one, with a small shape), the returned double lies within the
    /// inverse's own stopping tolerance of the quantile: Newton ends when its bracket is within
    /// 4ε of x, so the tails at x(1 ∓ 4ε) enclose p.
    #[test]
    fn the_inverses_round_trip(
        a in 0.1..500.0_f64, b in 0.1..500.0_f64, p in 1e-12..0.999_999_f64, upper in any::<bool>()
    ) {
        use zeff_numeric::special::*;
        fn nearest(f: impl Fn(f64) -> f64, x: f64, p: f64, max: f64) -> bool {
            let back = f(x);
            if (back - p).abs() <= 1e-11 * p {
                return true;
            }
            let width = 4.0 * f64::EPSILON * x.abs();
            let below = f((x - width).max(0.0));
            let above = f((x + width).min(max));
            let (lo, hi) = (below.min(above), below.max(above));
            lo <= p && p <= hi
        }
        let x = incomplete_gamma_inverse(a, p, upper);
        prop_assert!(nearest(|x| incomplete_gamma(a, x).tail(upper), x, p, f64::INFINITY), "gamma: p {p} -> x {x} -> {}", incomplete_gamma(a, x).tail(upper));
        let x = incomplete_beta_inverse(a, b, p, upper);
        if x == 1.0 {
            // The quantile is not representable below one: the nearest double has a larger tail.
            let inside = incomplete_beta(a, b, 1.0 - f64::EPSILON / 2.0).tail(upper);
            prop_assert!(inside >= p, "beta at one: p {p}, the tail just below one is {inside}");
        } else {
            prop_assert!(nearest(|x| incomplete_beta(a, b, x).tail(upper), x, p, 1.0), "beta: p {p} -> x {x} -> {}", incomplete_beta(a, b, x).tail(upper));
        }
        let z = normal_quantile(p, upper);
        let back = normal_tails(z).tail(upper);
        prop_assert!((back - p).abs() <= 1e-13 * p, "normal: p {p} -> z {z} -> {back}");
    }

    /// The inverse of the incomplete beta function undoes it deep in either tail, from a
    /// probability of 1e-12 to 1e-300 and parameters from a tenth to a hundred thousand (release
    /// 0.11.0, step 50c: in the upper tail the search crept below about 1e-150 and gave the place
    /// it had reached). The probability comes back within 1e-11 of itself, or the doubles on
    /// either side of the root straddle it; a root below every double is nought, and one within
    /// half a unit in the last place of one is one. A root of the upper tail a few units in the
    /// last place below one is held as a number, to 1e-13 of one minus the root of the mirrored
    /// lower tail: the tail there changes by many times itself from one double to the next, and
    /// a caller that needs 1 - x asks for the mirrored root.
    #[test]
    fn the_inverse_of_the_beta_function_round_trips_deep_in_either_tail(
        log_a in -1.0..5.0_f64, log_b in -1.0..5.0_f64, digits in 12.0..300.0_f64, upper in any::<bool>()
    ) {
        use zeff_numeric::special::{incomplete_beta, incomplete_beta_inverse};
        let (a, b, p) = (10f64.powf(log_a), 10f64.powf(log_b), 10f64.powf(-digits));
        let x = incomplete_beta_inverse(a, b, p, upper);
        let tail = |x: f64| incomplete_beta(a, b, x).tail(upper);
        prop_assert!((0.0..=1.0).contains(&x), "a {a}, b {b}, p {p:e}, upper {upper}: {x}");
        if x == 0.0 {
            prop_assert!(!upper && tail(5e-324) >= p, "at nought: a {a}, b {b}, p {p:e}, upper {upper}");
        } else if x == 1.0 {
            let inside = tail(1.0 - f64::EPSILON / 2.0);
            prop_assert!(upper && inside >= p, "at one: a {a}, b {b}, p {p:e}, upper {upper}: {inside:e}");
        } else {
            let back = tail(x);
            // The search stops when a step is within 4ε of x, so the root is within about twice
            // that; among the smallest doubles the next one is 5e-324 away, however small x is.
            let width = (8.0 * f64::EPSILON * x).max(1e-323);
            let (below, above) = (tail((x - width).max(0.0)), tail((x + width).min(1.0)));
            let straddled = below.min(above) <= p && p <= below.max(above);
            let mirrored = upper && {
                let y = incomplete_beta_inverse(b, a, p, false);
                (x - (1.0 - y)).abs() <= 1e-13 * x
            };
            prop_assert!(
                (back - p).abs() <= 1e-11 * p || straddled || mirrored,
                "a {a}, b {b}, p {p:e}, upper {upper}: x {x:e} gives {back:e}"
            );
        }
    }

    /// The same in the upper tail of a beta function whose second parameter is very large, from
    /// a thousand million to 1e100, with a first parameter from a tenth to a hundred thousand,
    /// where the root is small, down to 1e-98 (release 0.11.0, step 68b: below a probability of
    /// about 1e-150 and a root of about 1e-10 the root was one minus that of the mirrored lower
    /// tail, which holds no digit of so small a number). The root is inside the interval, and
    /// the probability comes back within 1e-11 of itself or the doubles on either side of the
    /// root straddle it.
    #[test]
    fn the_inverse_of_the_beta_function_finds_a_small_root_of_its_upper_tail(
        log_a in -1.0..5.0_f64, log_b in 9.0..100.0_f64, digits in 12.0..300.0_f64
    ) {
        use zeff_numeric::special::{incomplete_beta, incomplete_beta_inverse};
        let (a, b, p) = (10f64.powf(log_a), 10f64.powf(log_b), 10f64.powf(-digits));
        let x = incomplete_beta_inverse(a, b, p, true);
        prop_assert!(x > 0.0 && x < 1.0, "a {a}, b {b}, p {p:e}: {x:e}");
        let tail = |x: f64| incomplete_beta(a, b, x).upper;
        let back = tail(x);
        // As above: where the tail falls by thousands of times its own size across x, the
        // doubles on either side of the root straddle the probability.
        let width = 8.0 * f64::EPSILON * x;
        let (below, above) = (tail(x - width), tail(x + width));
        let straddled = above <= p && p <= below;
        prop_assert!(
            (back - p).abs() <= 1e-11 * p || straddled,
            "a {a}, b {b}, p {p:e}: x {x:e} gives {back:e}"
        );
    }
}

// ----- the random stream (release 0.3.0, step 4) -----

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases_maths(200)))]

    /// A stream is a pure function of (seed, statement, pass): the same triple gives the same
    /// draws, and a change to any part changes the first draw; every uniform is one of the 2^53
    /// values in [0, 1).
    #[test]
    fn the_stream_is_a_function_of_its_key_and_position(
        seed in any::<u64>(), ordinal in 1..1_000_000u32, pass in 0..1000u32, n in 1..64usize
    ) {
        use zeff_numeric::random::Stream;
        let draws: Vec<f64> = (0..n).map(|_| Stream::new(seed, ordinal, pass)).enumerate()
            .map(|(i, mut s)| { for _ in 0..i { s.uniform(); } s.uniform() })
            .collect();
        let mut straight = Stream::new(seed, ordinal, pass);
        for (i, want) in draws.iter().enumerate() {
            let got = straight.uniform();
            prop_assert_eq!(got, *want, "draw {} differs between a fresh and a running stream", i);
            prop_assert!((0.0..1.0).contains(&got));
            prop_assert_eq!((got * 9_007_199_254_740_992.0).fract(), 0.0);
        }
        let mut other = Stream::new(seed, ordinal + 1, pass);
        prop_assert_ne!(other.uniform(), draws[0]);
        let mut other = Stream::new(seed ^ 1, ordinal, pass);
        prop_assert_ne!(other.uniform(), draws[0]);
        let mut other = Stream::new(seed, ordinal, pass + 1);
        prop_assert_ne!(other.uniform(), draws[0]);
    }
}

// ----- the studentized range (release 0.7.0, step 18) -----

/// A point of the studentized range, a number of groups and degrees of freedom, each spread
/// evenly on a logarithmic scale: q from 0.1 to 8, 2 to 60 groups, 1 to 10,000 degrees of
/// freedom.
fn studentized() -> impl Strategy<Value = (f64, f64, f64)> {
    (-1.0..0.903_f64, 0.31..1.78_f64, 0.0..4.0_f64)
        .prop_map(|(q, groups, df)| (10f64.powf(q), 10f64.powf(groups).floor(), 10f64.powf(df)))
}

proptest! {
    // Every value here is an integral summed afresh, so the cases are few.
    #![proptest_config(ProptestConfig::with_cases(property_cases_maths(24)))]

    /// The smaller tail moves strictly with q, the larger (one minus it) never the wrong way; the
    /// lower tail falls as groups are added (the range of more values is larger); and the density,
    /// an integral of its own, is the slope of the tails: a central difference of the smaller
    /// tail over a step of q / 10,000 gives it within 1e-4.
    #[test]
    fn the_studentized_range_is_ordered_and_its_density_is_its_slope((q, groups, df) in studentized()) {
        use zeff_numeric::tukey::{density, tails};
        let h = 1e-4 * q;
        let (below, here, above) = (tails(q - h, groups, df), tails(q, groups, df), tails(q + h, groups, df));
        prop_assert!((0.0..=1.0).contains(&here.lower) && (0.0..=1.0).contains(&here.upper));
        prop_assert!(below.lower <= here.lower && here.lower <= above.lower,
            "the lower tail does not rise: {} {} {}", below.lower, here.lower, above.lower);
        prop_assert!(below.upper >= here.upper && here.upper >= above.upper,
            "the upper tail does not fall: {} {} {}", below.upper, here.upper, above.upper);
        if here.lower <= here.upper {
            prop_assert!(below.lower < here.lower && here.lower < above.lower,
                "the lower tail stands still: {} {} {}", below.lower, here.lower, above.lower);
        } else {
            prop_assert!(below.upper > here.upper && here.upper > above.upper,
                "the upper tail stands still: {} {} {}", below.upper, here.upper, above.upper);
        }
        let more = tails(q, groups + 1.0, df);
        prop_assert!(more.lower <= here.lower && more.upper >= here.upper,
            "more groups, smaller range: {} then {}", here.lower, more.lower);
        let slope = if here.lower <= here.upper {
            (above.lower - below.lower) / (2.0 * h)
        } else {
            (below.upper - above.upper) / (2.0 * h)
        };
        let f = density(q, groups, df);
        prop_assert!(f > 0.0);
        prop_assert!((slope - f).abs() <= 1e-4 * f, "density {f} against the slope {slope}");
    }
}

proptest! {
    // A quantile is some twenty integrals, so the cases are fewer still.
    #![proptest_config(ProptestConfig::with_cases(property_cases_maths(12)))]

    /// The quantile undoes either tail: the probability comes back within the class tolerance.
    #[test]
    fn the_studentized_quantile_round_trips(
        (_, groups, df) in studentized(), p in 1e-12..0.999_f64, upper in any::<bool>()
    ) {
        use zeff_numeric::tukey::{quantile, tails};
        let q = quantile(p, upper, groups, df);
        prop_assert!(q > 0.0 && q.is_finite());
        let back = tails(q, groups, df).tail(upper);
        prop_assert!((back - p).abs() <= 1e-12 * p, "p {p} -> q {q} -> {back}");
    }
}
