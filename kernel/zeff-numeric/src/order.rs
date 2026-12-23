//! Order statistics and weighted statistics (Language Reference, section 4.1; the owner's
//! decision of 19 October 2026 on weighted statistics): the nine sample-quantile definitions of
//! Hyndman and Fan (1996) as R's `quantile(type=)` computes them, the median, and the weighted
//! mean, variance, sum and quantile under frequency, analytic and sampling weights.

/// The default sample quantile, the seventh definition of Hyndman and Fan, of `n` values in
/// rising order at the probability `p`, where `at(j)` is the `j`-th of them counted from one:
/// the place is `1 + (n − 1) p`, and the quantile lies between the values either side of it, a
/// share of the way that is the place's fraction.
///
/// The arithmetic is that of R 4.6.0's default to the bit, in two things that are easy to get
/// nearly right. The place is taken as it is computed, with no allowance for rounding: a place
/// that is a whole number but for the rounding of `p` (17 times `3.0 * (1.0 / 17.0)` is
/// 2.9999999999999996) lies between two values, and the quantile is a hair below the upper one,
/// so that a row with that value is above the quantile and not at it. Until 0.11.0 such a place
/// was taken for the whole number, which put the row in another group than R's (step 52c). And
/// between two equal values the quantile is that value, with no arithmetic: two shares of one
/// number need not sum to it, and nine tenths of 0.3 and one tenth of it sum to
/// 0.30000000000000004.
///
/// `n` need not be whole: the rows of a table under weights are counted by them. A place below
/// the first value or beyond the last is for `at` to answer.
pub fn default_quantile(n: f64, p: f64, at: impl Fn(f64) -> f64) -> f64 {
    let place = 1.0 + (n - 1.0).max(0.0) * p;
    let lower = place.floor();
    let share = place - lower;
    let below = at(lower);
    if share > 0.0 {
        let above = at(lower + 1.0);
        if above != below {
            return (1.0 - share) * below + share * above;
        }
    }
    below
}

/// R's `quantile(x, probs = p, type = kind)` on `sorted`, which must be sorted ascending and
/// hold no not-a-number; `None` for no values or a type outside 1..=9.
///
/// Type 7, the default, is R 4.6.0's to the bit ([`default_quantile`]). The other eight keep
/// the arithmetic R had until its version 4.5.0, with an allowance of four rounding units of
/// one for a place that is nearly whole. R now lets that allowance grow with the place, so that
/// the two differ where a place is whole but for rounding: in the last digit under the types
/// that interpolate, and by as much as the step between two values under types 2 and 3
/// (`docs/known_issues.md`; open decision #446).
/// Under every type the quantile between two equal values is that value.
pub fn quantile(sorted: &[f64], p: f64, kind: u8) -> Option<f64> {
    let n = sorted.len();
    if n == 0 || !(1..=9).contains(&kind) || !(0.0..=1.0).contains(&p) {
        return None;
    }
    let fuzz = 4.0 * f64::EPSILON;
    let nf = n as f64;
    // x[j] with R's 1-based index, clamped to the ends.
    let x = |j: i64| -> f64 { sorted[j.clamp(1, n as i64) as usize - 1] };
    if kind == 7 {
        return Some(default_quantile(nf, p, |j| x(j as i64)));
    }
    // The value a share `h` of the way from the `j`-th value to the next. Between two equal
    // values it is that value.
    let between = |j: i64, h: f64| -> f64 {
        let (below, above) = (x(j), x(j + 1));
        if h == 0.0 {
            below
        } else if h == 1.0 {
            above
        } else if below == above {
            below
        } else {
            (1.0 - h) * below + h * above
        }
    };
    if kind <= 3 {
        let nppm = if kind == 3 { nf * p - 0.5 } else { nf * p };
        let j = (nppm + fuzz).floor();
        let h = match kind {
            1 => {
                if nppm > j {
                    1.0
                } else {
                    0.0
                }
            }
            2 => {
                if nppm > j {
                    1.0
                } else {
                    0.5
                }
            }
            _ => {
                if nppm != j || (j as i64).rem_euclid(2) == 1 {
                    1.0
                } else {
                    0.0
                }
            }
        };
        return Some(between(j as i64, h));
    }
    let (a, b) = match kind {
        4 => (0.0, 1.0),
        5 => (0.5, 0.5),
        6 => (0.0, 0.0),
        8 => (1.0 / 3.0, 1.0 / 3.0),
        _ => (3.0 / 8.0, 3.0 / 8.0),
    };
    let nppm = a + p * (nf + 1.0 - a - b);
    let j = (nppm + fuzz).floor();
    let mut h = nppm - j;
    if h.abs() < fuzz {
        h = 0.0;
    }
    Some(between(j as i64, h))
}

/// The median: `quantile` of type 7 at one half, the mean of the two middle values.
pub fn median(sorted: &[f64]) -> Option<f64> {
    quantile(sorted, 0.5, 7)
}

/// How weights enter a statistic (Stata's fweight, aweight and pweight).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeightKind {
    /// A row counted `w` times: N is the sum of the weights.
    Frequency,
    /// Precision weights: the mean is Σwx / Σw and the variance uses the weights scaled to sum
    /// to n, with divisor n − 1, as Stata's `summarize [aweight]`.
    Analytic,
    /// Survey weights: the mean is Σwx / Σw, the sum the weighted total Σwx, the variance as for
    /// analytic weights.
    Sampling,
}

/// Σwx / Σw, or `None` when the weights sum to zero or there is no value.
pub fn weighted_mean(values: &[f64], weights: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let total = crate::sum(weights);
    if total <= 0.0 {
        return None;
    }
    let products: Vec<f64> = values.iter().zip(weights).map(|(x, w)| x * w).collect();
    Some(crate::sum(&products) / total)
}

/// The weighted sum: Σwx under frequency and sampling weights; under analytic weights the
/// weights are scaled to sum to n first, so the sum is n · Σwx / Σw.
pub fn weighted_sum(values: &[f64], weights: &[f64], kind: WeightKind) -> f64 {
    let products: Vec<f64> = values.iter().zip(weights).map(|(x, w)| x * w).collect();
    let raw = crate::sum(&products);
    match kind {
        WeightKind::Analytic => {
            let total = crate::sum(weights);
            if total > 0.0 {
                raw * (values.len() as f64) / total
            } else {
                f64::NAN
            }
        }
        _ => raw,
    }
}

/// The weighted sample variance. Frequency weights replicate rows: Σw(x − m)² / (Σw − 1).
/// Analytic and sampling weights are scaled to sum to n: Σw'(x − m)² / (n − 1) with
/// w' = w · n / Σw, as Stata's `summarize [aweight]`. `None` when the divisor is not positive.
///
/// The deviations are multiplied by a power of two before they are squared, as in the
/// unweighted [`crate::variance`], which is exact and changes no bit of the variance of ordinary
/// values (release 0.11.0, step 52a; open decision #362). A variance below the smallest number
/// comes out as nought or with few digits: [`weighted_sd`] is right there.
pub fn weighted_variance(values: &[f64], weights: &[f64], kind: WeightKind) -> Option<f64> {
    scaled_weighted_variance(values, weights, kind).map(|(scaled, scale)| scaled / scale / scale)
}

/// The weighted sample standard deviation: the root of [`weighted_variance`], taken before the
/// scale of the deviations is undone, so that it is right for values whose squares the
/// arithmetic cannot hold. Values near 1e-300 have a standard deviation near 1e-300 and a
/// variance of nought as a double, of which the root was 0 from 0.2.0 to 0.10.0, and values
/// above 1e154 have a variance that is infinite.
pub fn weighted_sd(values: &[f64], weights: &[f64], kind: WeightKind) -> Option<f64> {
    scaled_weighted_variance(values, weights, kind).map(|(scaled, scale)| scaled.sqrt() / scale)
}

/// The weighted variance of the deviations multiplied by the second number, a power of two that
/// puts the largest of them in [1, 2).
fn scaled_weighted_variance(
    values: &[f64],
    weights: &[f64],
    kind: WeightKind,
) -> Option<(f64, f64)> {
    let n = values.len();
    if n == 0 {
        return None;
    }
    let total = crate::sum(weights);
    if total <= 0.0 {
        return None;
    }
    let mean = weighted_mean(values, weights)?;
    let (scale, divisor) = match kind {
        WeightKind::Frequency => (1.0, total - 1.0),
        _ => ((n as f64) / total, n as f64 - 1.0),
    };
    if divisor <= 0.0 {
        return None;
    }
    let (deviations, power) = crate::scaled_deviations(values, mean);
    let terms: Vec<f64> = deviations
        .iter()
        .zip(weights)
        .map(|(d, w)| w * scale * d * d)
        .collect();
    Some((crate::sum(&terms) / divisor, power))
}

/// The weighted quantile by cumulative weight: the smallest value whose cumulative weight reaches
/// `p` of the total (with `p = 0.5`, the weighted median). `pairs` are (value, weight) sorted by
/// value. Under frequency weights this is the type-1 quantile of the replicated sample.
pub fn weighted_quantile(pairs: &[(f64, f64)], p: f64) -> Option<f64> {
    if pairs.is_empty() || !(0.0..=1.0).contains(&p) {
        return None;
    }
    let weights: Vec<f64> = pairs.iter().map(|(_, w)| *w).collect();
    let total = crate::sum(&weights);
    if total <= 0.0 {
        return None;
    }
    let target = p * total;
    let mut cumulative = 0.0;
    for (value, weight) in pairs {
        cumulative += weight;
        if cumulative >= target && *weight > 0.0 {
            return Some(*value);
        }
    }
    pairs.last().map(|(v, _)| *v)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The weighted quantile refuses a probability outside [0, 1] and never answers with a value
    /// of zero weight.
    #[test]
    fn the_weighted_quantile_guards_its_probability_and_its_weights() {
        assert_eq!(weighted_quantile(&[(1.0, 1.0)], 1.5), None);
        assert_eq!(weighted_quantile(&[(1.0, 1.0)], -0.5), None);
        assert_eq!(weighted_quantile(&[], 0.5), None);
        assert_eq!(weighted_quantile(&[(1.0, 0.0), (2.0, 1.0)], 0.0), Some(2.0));
        assert_eq!(weighted_quantile(&[(1.0, 1.0), (2.0, 0.0)], 1.0), Some(1.0));
    }

    #[test]
    fn the_nine_types_on_a_small_sample() {
        // R: quantile(c(1, 2, 3, 4, 10), 0.5, type = k) is 3 for every type but 3 (SAS's
        // nearest-even order statistic, 2) and 4 (the linear interpolation of the empirical
        // distribution function, 2.5); at p = 0.1 type 7 interpolates to 1.4.
        let x = [1.0, 2.0, 3.0, 4.0, 10.0];
        for kind in 1..=9 {
            let want = match kind {
                3 => 2.0,
                4 => 2.5,
                _ => 3.0,
            };
            assert_eq!(quantile(&x, 0.5, kind), Some(want), "type {kind}");
        }
        assert_eq!(quantile(&x, 0.1, 7), Some(1.4));
        assert_eq!(quantile(&x, 0.1, 1), Some(1.0));
        assert_eq!(quantile(&x, 0.0, 7), Some(1.0));
        assert_eq!(quantile(&x, 1.0, 7), Some(10.0));
        // R: quantile(1:4, 0.5, type = 1) is 2, type 2 is 2.5, type 6 is 2.5.
        let y = [1.0, 2.0, 3.0, 4.0];
        assert_eq!(quantile(&y, 0.5, 1), Some(2.0));
        assert_eq!(quantile(&y, 0.5, 2), Some(2.5));
        assert_eq!(quantile(&y, 0.5, 6), Some(2.5));
        assert_eq!(median(&y), Some(2.5));
        assert_eq!(quantile(&[], 0.5, 7), None);
        assert_eq!(quantile(&y, 0.5, 10), None);
    }

    #[test]
    fn weighted_statistics_follow_the_decided_formulas() {
        let x = [1.0, 2.0, 4.0];
        let w = [1.0, 1.0, 2.0];
        // Replicated: 1, 2, 4, 4: mean 2.75, variance (1.75² + 0.75² + 1.25² + 1.25²) / 3.
        assert_eq!(weighted_mean(&x, &w), Some(2.75));
        let replicated = [1.0, 2.0, 4.0, 4.0];
        assert!(
            (weighted_variance(&x, &w, WeightKind::Frequency).unwrap()
                - crate::variance(&replicated).unwrap())
            .abs()
                < 1e-15
        );
        assert_eq!(weighted_sum(&x, &w, WeightKind::Frequency), 11.0);
        assert_eq!(weighted_sum(&x, &w, WeightKind::Sampling), 11.0);
        // Analytic: weights scaled to sum to 3 (0.75, 0.75, 1.5), divisor 2.
        let scaled: f64 = [
            0.75 * 1.75f64.powi(2),
            0.75 * 0.75f64.powi(2),
            1.5 * 1.25f64.powi(2),
        ]
        .iter()
        .sum::<f64>()
            / 2.0;
        assert!((weighted_variance(&x, &w, WeightKind::Analytic).unwrap() - scaled).abs() < 1e-15);
        assert!((weighted_sum(&x, &w, WeightKind::Analytic) - 11.0 * 3.0 / 4.0).abs() < 1e-15);
        assert_eq!(
            weighted_quantile(&[(1.0, 1.0), (2.0, 1.0), (4.0, 2.0)], 0.5),
            Some(2.0)
        );
        assert_eq!(
            weighted_quantile(&[(1.0, 1.0), (2.0, 1.0), (4.0, 2.0)], 0.75),
            Some(4.0)
        );
        assert_eq!(weighted_mean(&[], &[]), None);
        assert_eq!(
            weighted_variance(&[1.0], &[1.0], WeightKind::Frequency),
            None
        );
    }

    /// The weighted standard deviation follows its values to any size (release 0.11.0, step
    /// 52a): values multiplied by a power of two have a standard deviation multiplied by it,
    /// to the bit, down to values near 1e-301, whose variance is nought as a double, and up to
    /// values near 1e181, whose variance is infinite. For values of ordinary size it is the
    /// root of the variance to the bit, and the variance is what the sum of w (x - m)^2 gives
    /// with no scaling.
    #[test]
    fn the_weighted_standard_deviation_follows_its_values_to_any_size() {
        let x = [3.25, -1.5, 0.125, 7.0, 2.75, -4.5, 0.3, 11.7];
        let w = [1.0, 2.0, 1.0, 3.0, 2.0, 1.0, 4.0, 2.0];
        for kind in [
            WeightKind::Frequency,
            WeightKind::Analytic,
            WeightKind::Sampling,
        ] {
            let deviation = weighted_sd(&x, &w, kind).unwrap();
            let variance = weighted_variance(&x, &w, kind).unwrap();
            assert_eq!(deviation.to_bits(), variance.sqrt().to_bits(), "{kind:?}");
            // The variance with no scaling, as it was computed until this step.
            let total = crate::sum(&w);
            let mean = weighted_mean(&x, &w).unwrap();
            let (scale, divisor) = match kind {
                WeightKind::Frequency => (1.0, total - 1.0),
                _ => (x.len() as f64 / total, x.len() as f64 - 1.0),
            };
            let terms: Vec<f64> = x
                .iter()
                .zip(&w)
                .map(|(x, w)| {
                    let d = x - mean;
                    w * scale * d * d
                })
                .collect();
            assert_eq!(
                variance.to_bits(),
                (crate::sum(&terms) / divisor).to_bits(),
                "{kind:?}"
            );
            for exponent in [-1000, -600, -3, 5, 400, 600] {
                let power = 2f64.powi(exponent);
                let moved: Vec<f64> = x.iter().map(|x| x * power).collect();
                assert_eq!(
                    weighted_sd(&moved, &w, kind).unwrap().to_bits(),
                    (deviation * power).to_bits(),
                    "{kind:?}, 2^{exponent}"
                );
            }
            let small: Vec<f64> = x.iter().map(|x| x * 2f64.powi(-1000)).collect();
            assert_eq!(weighted_variance(&small, &w, kind), Some(0.0), "{kind:?}");
            let large: Vec<f64> = x.iter().map(|x| x * 2f64.powi(600)).collect();
            assert_eq!(
                weighted_variance(&large, &w, kind),
                Some(f64::INFINITY),
                "{kind:?}"
            );
        }
        // Values that are all equal have a standard deviation of nought at any size.
        assert_eq!(
            weighted_sd(
                &[1e-200, 1e-200, 1e-200],
                &[1.0, 2.0, 3.0],
                WeightKind::Frequency
            ),
            Some(0.0)
        );
        assert_eq!(weighted_sd(&[1.0], &[1.0], WeightKind::Frequency), None);
    }
}
