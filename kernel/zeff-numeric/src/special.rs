//! The special functions behind the distributions (Engine and Project Specification, sections 8.3
//! point 3 and 13; release 0.3.0, step 2): the gamma and beta functions, the error functions and
//! the normal tail, the regularised incomplete gamma and beta functions with their inverses. One
//! pure-Rust implementation on every target: `lgamma`, `tgamma`, `erf` and `erfc` come from the
//! `libm` crate like the elementary functions; the rest is written here with fixed algorithms and
//! a fixed order of operations. Tails are computed directly, never as one minus the other side
//! (section 13), so a probability of 1e-300 carries its relative accuracy.

use crate::maths;

const LN_SQRT_2PI: f64 = 0.918_938_533_204_672_8; // ln(sqrt(2 pi))
const SQRT_2: f64 = std::f64::consts::SQRT_2;
const SQRT_PI: f64 = 1.772_453_850_905_516; // sqrt(pi)
const EPSILON: f64 = 1e-16;
const TINY: f64 = 1e-300;
const MAX_ITERATIONS: usize = 2_000_000;

/// The two tails of a cumulative distribution, each computed directly where it is small.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tails {
    pub lower: f64,
    pub upper: f64,
}

impl Tails {
    fn direct_lower(lower: f64) -> Tails {
        Tails {
            lower,
            upper: 1.0 - lower,
        }
    }

    fn direct_upper(upper: f64) -> Tails {
        Tails {
            lower: 1.0 - upper,
            upper,
        }
    }

    fn nan() -> Tails {
        Tails {
            lower: f64::NAN,
            upper: f64::NAN,
        }
    }

    /// The tail asked for.
    pub fn tail(self, upper: bool) -> f64 {
        if upper { self.upper } else { self.lower }
    }
}

// ----- gamma and beta -----

/// ln |Γ(x)|; `+Inf` at zero and the negative integers.
pub fn log_gamma(x: f64) -> f64 {
    libm::lgamma(x)
}

/// Γ(x); not-a-number at zero and the negative integers, `Inf` past 171.6.
pub fn gamma(x: f64) -> f64 {
    if x == 0.0 || (x < 0.0 && x == x.floor()) {
        return f64::NAN;
    }
    if x > 0.0 && x <= 171.0 && x == x.floor() {
        // Γ(n) = (n - 1)! exactly, where libm's value may be a unit off.
        return FACTORIALS[x as usize - 1];
    }
    libm::tgamma(x)
}

/// n! as the double nearest the exact value, for 0 ≤ n ≤ 170; `Inf` above; not-a-number below.
pub fn factorial(n: i64) -> f64 {
    if n < 0 {
        f64::NAN
    } else if n > 170 {
        f64::INFINITY
    } else {
        FACTORIALS[n as usize]
    }
}

/// The number of ways to choose `k` of `n`: exact while the integers fit, then one rounding per
/// step; 0 outside 0 ≤ k ≤ n; not-a-number for a negative `n`.
pub fn choose(n: i64, k: i64) -> f64 {
    if n < 0 {
        return f64::NAN;
    }
    if k < 0 || k > n {
        return 0.0;
    }
    let k = k.min(n - k);
    if k == 0 {
        return 1.0;
    }
    // C(n, k) >= C(1200, 600) > 1e360 once k > 600 (then n >= 1200), past the largest double.
    if k > 600 {
        return f64::INFINITY;
    }
    let (n, k) = (n as u128, k as u128);
    let mut exact: u128 = 1;
    let mut i: u128 = 1;
    while i <= k {
        match exact.checked_mul(n - k + i) {
            Some(product) => exact = product / i, // C(n - k + i, i) is an integer
            None => break,
        }
        i += 1;
    }
    let mut value = exact as f64;
    while i <= k {
        // The ratio first: the running value never exceeds the result, so it cannot overflow
        // before the last step.
        value *= (n - k + i) as f64 / i as f64;
        i += 1;
    }
    value
}

/// ln B(a, b) for positive `a` and `b`, through the Stirling form so that large arguments lose no
/// digits to cancellation.
pub fn log_beta(a: f64, b: f64) -> f64 {
    if !(a > 0.0 && b > 0.0) {
        return f64::NAN;
    }
    if a.is_infinite() || b.is_infinite() {
        return f64::NEG_INFINITY;
    }
    let (small, large) = if a < b { (a, b) } else { (b, a) };
    if large < 10.0 {
        return log_gamma(a) + log_gamma(b) - log_gamma(a + b);
    }
    // lgamma(small) + lgamma(large) - lgamma(small + large), the last two by their Stirling forms:
    // (large - 0.5) ln(large / (large + small)) - small ln(large + small) + small + S(large) - S(small + large)
    let sum = small + large;
    let difference = -(large - 0.5) * maths::log1p(small / large) - small * maths::log(sum)
        + small
        + stirling_remainder(large)
        - stirling_remainder(sum);
    log_gamma(small) + difference
}

/// B(a, b).
pub fn beta(a: f64, b: f64) -> f64 {
    maths::exp(log_beta(a, b))
}

/// lgamma(x) - [(x - 0.5) ln x - x + ln sqrt(2 pi)]: the Stirling series for x ≥ 10, the
/// difference itself below.
pub fn stirling_remainder(x: f64) -> f64 {
    if x < 10.0 {
        return log_gamma(x) - ((x - 0.5) * maths::log(x) - x + LN_SQRT_2PI);
    }
    // B_2k / (2k (2k - 1) x^(2k - 1)), k = 1..9; the tenth term is below 1e-18 at x = 10.
    const COEFFICIENTS: [f64; 9] = [
        1.0 / 12.0,
        -1.0 / 360.0,
        1.0 / 1260.0,
        -1.0 / 1680.0,
        1.0 / 1188.0,
        -691.0 / 360_360.0,
        1.0 / 156.0,
        -3617.0 / 122_400.0,
        43_867.0 / 244_188.0,
    ];
    let inverse_square = 1.0 / (x * x);
    let mut power = 1.0 / x;
    let mut total = 0.0;
    for c in COEFFICIENTS {
        total += c * power;
        power *= inverse_square;
    }
    total
}

/// x ln(x / m) + m − x, the deviance term of Loader's binomial and Poisson probabilities, by its
/// series when x is near m (where the plain form cancels) and plainly otherwise.
pub fn deviance(x: f64, m: f64) -> f64 {
    if (x - m).abs() < 0.1 * (x + m) {
        let v = (x - m) / (x + m);
        let mut total = (x - m) * v;
        let mut term = 2.0 * x * v;
        let v2 = v * v;
        let mut j = 1.0;
        // |v| < 0.1, so each term is at most a hundredth of the last and nine terms reach the
        // precision; the cap turns a broken series into not-a-number rather than a hang.
        for _ in 0..100 {
            term *= v2;
            let next = term / (2.0 * j + 1.0);
            total += next;
            if next.abs() <= total.abs() * 1e-17 {
                return total;
            }
            j += 1.0;
        }
        return f64::NAN;
    }
    x * maths::log(x / m) + m - x
}

/// log1p(d) - d for |d| < 0.1, by its series -d²/2 + d³/3 - d⁴/4 + …, where the plain form
/// cancels; the one caller takes the plain logarithm of the ratio outside that range.
fn log1p_minus(d: f64) -> f64 {
    debug_assert!(d.abs() < 0.1);
    let mut power = d * d;
    let mut sign = -1.0;
    let mut k = 2.0;
    let mut total = -power / 2.0;
    // Each term is at most a tenth of the last, so seventeen terms reach the precision; the cap
    // turns a broken series into not-a-number rather than a hang.
    for _ in 0..100 {
        power *= d;
        sign = -sign;
        k += 1.0;
        let next = sign * power / k;
        total += next;
        if next.abs() <= total.abs() * 1e-17 {
            return total;
        }
    }
    f64::NAN
}

/// a (ln(x / a) - (x - a) / a): the exponent's data-dependent part, through the series near the
/// mean and the plain logarithm of the ratio away from it, where log1p of the deviation would
/// lose the digits of a small ratio.
fn scaled_log_ratio(a: f64, x: f64) -> f64 {
    let d = (x - a) / a;
    if d.abs() < 0.1 {
        a * log1p_minus(d)
    } else {
        a * (maths::log(x / a) - d)
    }
}

// ----- the error functions and the normal distribution -----

pub fn erf(x: f64) -> f64 {
    libm::erf(x)
}

pub fn erfc(x: f64) -> f64 {
    libm::erfc(x)
}

/// Φ(x) and 1 - Φ(x), each from `erfc` so that both tails keep their relative accuracy.
pub fn normal_tails(x: f64) -> Tails {
    if x.is_nan() {
        return Tails::nan();
    }
    let scaled = x / SQRT_2;
    Tails {
        lower: 0.5 * erfc(-scaled),
        upper: 0.5 * erfc(scaled),
    }
}

/// The standard normal density.
pub fn normal_density(x: f64) -> f64 {
    maths::exp(-0.5 * x * x) / (SQRT_2 * 1.772_453_850_905_516) // sqrt(2 pi)
}

/// The standard normal quantile: the `x` with Φ(x) = p (or 1 - Φ(x) = p for `upper`), to full
/// precision by Halley steps on `erfc` from Abramowitz and Stegun's 26.2.23 start.
pub fn normal_quantile(p: f64, upper: bool) -> f64 {
    if !(0.0..=1.0).contains(&p) {
        return f64::NAN;
    }
    if p == 0.0 {
        return if upper {
            f64::INFINITY
        } else {
            f64::NEG_INFINITY
        };
    }
    if p == 1.0 {
        return if upper {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }
    if p == 0.5 {
        return 0.0;
    }
    // Solve for the lower tail probability q < 0.5, then reflect.
    let (q, reflect) = if p < 0.5 { (p, false) } else { (1.0 - p, true) };
    let t = (-2.0 * maths::log(q)).sqrt();
    let mut x = -(t
        - (2.515517 + 0.802853 * t + 0.010328 * t * t)
            / (1.0 + 1.432788 * t + 0.189269 * t * t + 0.001308 * t * t * t));
    for _ in 0..6 {
        let f = normal_tails(x).lower - q;
        let density = normal_density(x);
        if density == 0.0 || f == 0.0 {
            break;
        }
        let ratio = f / density;
        // Halley: f''/f' = -x for the normal.
        let step = ratio / (1.0 - 0.5 * x * ratio);
        x -= step;
        if step.abs() <= 1e-16 * x.abs().max(1.0) {
            break;
        }
    }
    let lower_quantile = if reflect { -x } else { x };
    if upper {
        -lower_quantile
    } else {
        lower_quantile
    }
}

// ----- the regularised incomplete gamma function -----

/// exp(a ln x - x - lgamma(a)), through log1p and the Stirling remainder for a ≥ 10 so that a
/// large `a` loses no digits to cancellation.
fn gamma_prefix(a: f64, x: f64) -> f64 {
    let exponent = if a < 10.0 {
        a * maths::log(x) - x - log_gamma(a)
    } else {
        scaled_log_ratio(a, x) + 0.5 * maths::log(a) - LN_SQRT_2PI - stirling_remainder(a)
    };
    maths::exp(exponent)
}

/// P(a, x) and Q(a, x), the regularised lower and upper incomplete gamma functions, for a > 0
/// and x ≥ 0: the series below a + 1, the continued fraction above, the other side as the
/// complement.
pub fn incomplete_gamma(a: f64, x: f64) -> Tails {
    if a.is_nan() || a <= 0.0 || x.is_nan() || x < 0.0 {
        return Tails::nan();
    }
    if x == 0.0 {
        return Tails {
            lower: 0.0,
            upper: 1.0,
        };
    }
    if x.is_infinite() {
        return Tails {
            lower: 1.0,
            upper: 0.0,
        };
    }
    let prefix = gamma_prefix(a, x);
    if prefix == 0.0 {
        // The leading factor has underflowed, and what it multiplies is below one on either
        // side: that side is nought to every digit a double has. Nothing is summed, because
        // far above the shape the fraction's terms vanish and its test of arrival, a ratio of
        // exactly one, is never met at the values whose reciprocal does not multiply back to
        // one: the answer was not-a-number there (releases 0.3.0 to 0.9.0).
        return if x < a + 1.0 {
            Tails::direct_lower(0.0)
        } else {
            Tails::direct_upper(0.0)
        };
    }
    if x < a + 1.0 {
        // P = prefix * sum_{n>=0} x^n / (a (a+1) ... (a+n))
        let mut term = 1.0 / a;
        let mut total = term;
        let mut n = 0.0;
        let mut converged = false;
        for _ in 0..MAX_ITERATIONS {
            n += 1.0;
            term *= x / (a + n);
            total += term;
            if term.abs() < total.abs() * EPSILON {
                converged = true;
                break;
            }
        }
        if !converged {
            // The series needs about 8√a terms near x = a: past the limit the partial sum would
            // be a wrong number, and not-a-number is the honest answer (Temme's expansions later).
            return Tails::nan();
        }
        Tails::direct_lower(prefix * total)
    } else {
        // Q = prefix * continued fraction (modified Lentz).
        let mut b = x + 1.0 - a;
        let mut c = 1.0 / TINY;
        let mut d = 1.0 / b;
        let mut h = d;
        let mut i = 0.0;
        let mut converged = false;
        for _ in 0..MAX_ITERATIONS {
            i += 1.0;
            let an = -i * (i - a);
            b += 2.0;
            d = an * d + b;
            if d.abs() < TINY {
                d = TINY;
            }
            c = b + an / c;
            if c.abs() < TINY {
                c = TINY;
            }
            d = 1.0 / d;
            let delta = d * c;
            h *= delta;
            if (delta - 1.0).abs() < EPSILON {
                converged = true;
                break;
            }
        }
        if !converged {
            return Tails::nan();
        }
        Tails::direct_upper(prefix * h)
    }
}

/// The density of the gamma distribution with shape `a` and unit rate at `x`: P'(a, x).
pub fn gamma_density(a: f64, x: f64) -> f64 {
    if x == 0.0 {
        return if a < 1.0 {
            f64::INFINITY
        } else if a == 1.0 {
            1.0
        } else {
            0.0
        };
    }
    gamma_prefix(a, x) / x
}

/// The `x` with P(a, x) = p (or Q(a, x) = p for `upper`), by safeguarded Newton steps from the
/// Wilson–Hilferty start on whichever tail is the smaller.
pub fn incomplete_gamma_inverse(a: f64, p: f64, upper: bool) -> f64 {
    if a.is_nan() || a <= 0.0 || !(0.0..=1.0).contains(&p) {
        return f64::NAN;
    }
    if p == 0.0 {
        return if upper { f64::INFINITY } else { 0.0 };
    }
    if p == 1.0 {
        return if upper { 0.0 } else { f64::INFINITY };
    }
    // Work on the smaller tail.
    let (target, target_upper) = if p <= 0.5 {
        (p, upper)
    } else {
        (1.0 - p, !upper)
    };
    // A lower tail whose leading term (p a Γ(a))^(1/a) lies below the smallest Float: the
    // quantile is zero to every digit a double has.
    if !target_upper && (maths::log(target) + maths::log(a) + log_gamma(a)) / a < -745.0 {
        return 0.0;
    }
    let z = normal_quantile(target, target_upper);
    let mut x = {
        let wh = 1.0 - 1.0 / (9.0 * a) + z / (3.0 * a.sqrt());
        let guess = a * wh * wh * wh;
        if guess > 0.0 && guess.is_finite() {
            guess
        } else if target_upper {
            // A deep upper tail: start past the mean.
            a + 1.0
        } else {
            // A deep lower tail: (p a Γ(a))^(1/a) from the leading term of the series.
            maths::exp((maths::log(target) + maths::log(a) + log_gamma(a)) / a)
        }
    };
    let arrived = newton_with_bracket(
        x,
        0.0,
        f64::INFINITY,
        |x| incomplete_gamma(a, x).tail(target_upper) - target,
        |x| {
            let density = gamma_density(a, x);
            if target_upper { -density } else { density }
        },
        &mut x,
    );
    if !arrived && !target_upper {
        // Deep in the lower tail: from the leading term of the series, in logarithms.
        let start = maths::exp((maths::log(target) + maths::log(a) + log_gamma(a)) / a);
        x = lower_tail_root_in_logs(
            start,
            f64::INFINITY,
            |x| incomplete_gamma(a, x).lower,
            |x| gamma_density(a, x),
            target,
        );
    }
    x
}

// ----- the regularised incomplete beta function -----
//
// The function is computed from three numbers that are each known to full precision: x, its
// complement y = 1 - x, and the deviation λ = a y - b x = a - (a + b) x, the distance of x from
// the mean a / (a + b) counted in units of 1 / (a + b). Rounding the deviation loses the function
// at a large parameter (a relative error of the larger parameter times 1e-16, open decision 317),
// so it is formed exactly, and every later quantity is written with it:
//
// - the factor x^a y^b / B(a, b) is sqrt(ab / (2π(a + b))) exp(a L(-λ/a) + b L(λ/b) - ΔS), with
//   L(u) = ln(1 + u) - u by a series that does not cancel and ΔS of the Stirling remainders;
// - the continued fraction is the classical one contracted to its even part, with λ + 1 where
//   the classical form subtracts two nearly equal numbers;
// - where both parameters are large and x is near the mean, the fraction would need many terms,
//   and an expansion about the mean in the complementary error function is summed instead.
//
// The side of the mean on which x lies is computed directly, the other as its complement.

/// From this size of the smaller parameter the expansion about the mean is used near the mean.
const BETA_EXPANSION_FROM: f64 = 100.0;
/// The expansion serves while the deviation is at most this part of the smaller parameter: its
/// terms then fall by that ratio, and twenty of them reach the precision. The bound is a wide
/// margin (measured against values of seventy digits, the expansion holds its digits to half
/// the smaller parameter), kept narrow because the fraction is quick beyond it.
const BETA_EXPANSION_WITHIN: f64 = 0.03;
const BETA_EXPANSION_TERMS: usize = 20;
/// Just below the mean with the larger parameter first, the fraction needs about 85 / (b + λ)
/// terms: it is used from this value of b + λ, and the mirrored fraction's complement below it.
const BETA_FRACTION_FROM: f64 = 0.25;
/// A root of an upper tail below this is not taken from one minus the root of the mirrored
/// lower tail, which holds it to eight digits there and to fewer below.
const BETA_UPPER_ROOT_IN_X: f64 = 1e-8;
/// Below this exponent the factor is under the smallest Float and the tail is nought.
const BETA_EXPONENT_FLOOR: f64 = -745.5;

/// a + b as a rounded sum and its exact error.
fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let sum = a + b;
    let shadow = sum - a;
    (sum, (a - (sum - shadow)) + (b - shadow))
}

/// The upper and lower halves of a double, each of at most 26 bits (Dekker).
fn split(a: f64) -> (f64, f64) {
    let scaled = 134_217_729.0 * a; // 2^27 + 1
    let high = scaled - (scaled - a);
    (high, a - high)
}

/// a b as a rounded product and its exact error, without a fused operation.
fn two_product(a: f64, b: f64) -> (f64, f64) {
    let product = a * b;
    let (a_high, a_low) = split(a);
    let (b_high, b_low) = split(b);
    (
        product,
        ((a_high * b_high - product) + a_high * b_low + a_low * b_high) + a_low * b_low,
    )
}

/// The deviation a - (a + b) x of the double x, rounded once: both products and both
/// differences keep their errors, which are added at the end.
pub fn beta_deviation(a: f64, b: f64, x: f64) -> f64 {
    if a.max(b) >= 1e290 {
        // The halves of so large a number cannot be formed; nothing is computed accurately there.
        return a - (a + b) * x;
    }
    let (ax, ax_error) = two_product(a, x);
    let (bx, bx_error) = two_product(b, x);
    let (first, first_error) = two_sum(a, -ax);
    let (second, second_error) = two_sum(first, -bx);
    second + (first_error + second_error - ax_error - bx_error)
}

/// L(u) = ln(1 + u) - u for u > -1. Between -0.4 and 0.6, with v = u / (2 + u), it is
/// v (-u + 2 v² (1/3 + v²/5 + v⁴/7 + …)), in which nothing cancels for u < 0 and little for u > 0;
/// |v| < 1/4 there, so eighteen terms reach the precision. Outside, the two terms differ enough.
fn log_excess(u: f64) -> f64 {
    if u > -0.4 && u < 0.6 {
        let v = u / (2.0 + u);
        let v2 = v * v;
        let mut total = 0.0;
        let mut k = 17.0;
        while k >= 0.0 {
            total = total * v2 + 1.0 / (2.0 * k + 3.0);
            k -= 1.0;
        }
        return v * (-u + 2.0 * v2 * total);
    }
    maths::log1p(u) - u
}

/// ln(x ratio), without forming the product where x is too small to be scaled exactly.
fn log_scaled(x: f64, ratio: f64) -> f64 {
    if x < 1e-290 {
        maths::log(x) + maths::log(ratio)
    } else {
        maths::log(x * ratio)
    }
}

/// a ln(x (a + b) / a) + b ln(y (a + b) / b) = a L(-λ/a) + b L(λ/b): never positive, nought at
/// the mean. Far from the mean, where the argument of L nears -1, the logarithm of the ratio
/// itself serves.
fn beta_exponent(a: f64, b: f64, x: f64, y: f64, deviation: f64) -> f64 {
    let sum = a + b;
    let u_a = -deviation / a;
    let u_b = deviation / b;
    let term_a = if u_a > -0.4 {
        a * log_excess(u_a)
    } else {
        a * (log_scaled(x, sum / a) - u_a)
    };
    let term_b = if u_b > -0.4 {
        b * log_excess(u_b)
    } else {
        b * (log_scaled(y, sum / b) - u_b)
    };
    term_a + term_b
}

/// S(a) + S(b) - S(a + b) of the Stirling remainders.
fn beta_stirling(a: f64, b: f64) -> f64 {
    stirling_remainder(a) + stirling_remainder(b) - stirling_remainder(a + b)
}

/// x^a y^b / B(a, b) from the exponent of [`beta_exponent`]; the same for (b, a, y, x).
fn beta_factor(a: f64, b: f64, exponent: f64) -> f64 {
    maths::exp(exponent + 0.5 * maths::log(a * b / (a + b)) - LN_SQRT_2PI - beta_stirling(a, b))
}

/// The continued fraction F with I_x(a, b) = x^a y^b / (B(a, b) F), for x at or below the mean
/// (λ ≥ 0) or a little above it:
///
/// F = β₀ + α₁ / (β₁ + α₂ / (β₂ + …)), β₀ = a (λ + 1) / (a + 1),
/// α_m = (a + m - 1)(a + b + m - 1) m (b - m) x² / (a + 2m - 1)²,
/// β_m = m + m (b - m) x / (a + 2m - 1) + (a + m)(λ + 1 + m (1 + y)) / (a + 2m + 1),
///
/// by the forward recurrence of its numerators and denominators, rescaled at every step so that
/// the denominator is one. Not-a-number past the limit of terms.
fn beta_fraction(a: f64, b: f64, x: f64, y: f64, deviation: f64) -> f64 {
    let sum = a + b;
    let mut ratio = a * (deviation + 1.0) / (a + 1.0);
    let mut numerator_before = 1.0;
    let mut denominator_before = 0.0;
    let mut m = 0.0;
    for _ in 0..MAX_ITERATIONS {
        m += 1.0;
        let middle = a + (2.0 * m - 1.0);
        let alpha = (a + (m - 1.0)) * (sum + (m - 1.0)) * m * (b - m) * x * x / (middle * middle);
        let beta = m
            + m * (b - m) * x / middle
            + (a + m) * (deviation + 1.0 + m * (1.0 + y)) / (a + (2.0 * m + 1.0));
        let numerator = beta * ratio + alpha * numerator_before;
        let denominator = beta + alpha * denominator_before;
        let before = ratio;
        numerator_before = ratio / denominator;
        denominator_before = 1.0 / denominator;
        ratio = numerator / denominator;
        if (ratio - before).abs() <= EPSILON * ratio.abs() {
            return ratio;
        }
    }
    f64::NAN
}

/// The tail on the near side of the mean for two large parameters and x near the mean (λ ≥ 0,
/// I_x(a, b)): with f = -exponent, z = sqrt(f), h the smaller parameter over the larger and
/// κ = ±sqrt(2 large / (small (a + b))), positive when a is the smaller,
///
/// I = exp(-ΔS) [ ½ erfc(z) Σ_even d_n κⁿ c_n + exp(-f) / sqrt(π) Σ d_n κⁿ P_n ],
///
/// where c_0 = 1, c_n = (n - 1) c_{n-2} / 2, P_0 = 0, P_1 = ½, P_n = ½ zⁿ⁻¹ + (n - 1) P_{n-2} / 2
/// are the moments of the normal curve beyond z, and the d_n come from reverting the exponent's
/// own series about the mean: with g_j = 2 (1 + (-1)^j h^{j+1}) / ((j + 2)(1 + h)), d_0 = 1,
/// d_1 = g_1 / 2 and d_n = -[ξⁿ] (1 + g_1 ξ + g_2 ξ² + …)^{-(n-1)/2} / (n - 1). The terms fall by
/// κ z ≈ λ / small.
fn beta_expansion(a: f64, b: f64, exponent: f64) -> f64 {
    const N: usize = BETA_EXPANSION_TERMS;
    let f = -exponent;
    let z = f.sqrt();
    let (small, large) = if a <= b { (a, b) } else { (b, a) };
    let h = small / large;
    let magnitude = (2.0 * large / (small * (a + b))).sqrt();
    let kappa = if a <= b { magnitude } else { -magnitude };

    // g_j; for odd j the numerator 1 - h^{j+1} is (1 - h)(1 + h)(1 + h² + … + h^{j-1}), which
    // keeps its digits when h is near one.
    let mut g = [0.0; N + 1];
    let mut odd_sum = 1.0;
    let mut power = 1.0; // h^(j - 1)
    for (j, slot) in g.iter_mut().enumerate().skip(1) {
        let scale = 2.0 / (j as f64 + 2.0);
        if j % 2 == 1 {
            if j > 1 {
                odd_sum += power;
            }
            *slot = scale * (1.0 - h) * odd_sum;
        } else {
            *slot = scale * (1.0 + power * h * h) / (1.0 + h);
        }
        power *= h;
    }

    // d_n, each from the coefficients of a power of the series (the recurrence of J. C. P.
    // Miller: m c_m = Σ_j (j (r + 1) - m) g_j c_{m-j} for the r-th power).
    let mut d = [0.0; N + 1];
    d[0] = 1.0;
    d[1] = g[1] / 2.0;
    for n in 2..=N {
        let r = -(n as f64 - 1.0) / 2.0;
        let mut c = [0.0; N + 1];
        c[0] = 1.0;
        for m in 1..=n {
            let mut total = 0.0;
            for j in 1..=m {
                total += (j as f64 * (r + 1.0) - m as f64) * g[j] * c[m - j];
            }
            c[m] = total / m as f64;
        }
        d[n] = -c[n] / (n as f64 - 1.0);
    }

    let mut with_erfc = 1.0;
    let mut with_density = d[1] * kappa * 0.5;
    let mut moment_two_before = 0.0; // P_0
    let mut moment_before = 0.5; // P_1
    let mut even_before = 1.0; // c_0
    let mut z_power = 1.0;
    let mut kappa_power = kappa;
    for (n, coefficient) in d.iter().enumerate().skip(2) {
        let half = (n as f64 - 1.0) / 2.0;
        z_power *= z;
        kappa_power *= kappa;
        let moment = 0.5 * z_power + half * moment_two_before;
        with_density += coefficient * kappa_power * moment;
        if n % 2 == 0 {
            let even = half * even_before;
            with_erfc += coefficient * kappa_power * even;
            even_before = even;
        }
        moment_two_before = moment_before;
        moment_before = moment;
    }
    maths::exp(-beta_stirling(a, b))
        * (0.5 * erfc(z) * with_erfc + maths::exp(-f) / SQRT_PI * with_density)
}

/// I_x(a, b) for x at or below the mean (λ ≥ 0), or, where that would take too many terms, its
/// complement: the value and whether it is the function itself.
fn beta_below_the_mean(a: f64, b: f64, x: f64, y: f64, deviation: f64) -> (f64, bool) {
    let exponent = beta_exponent(a, b, x, y, deviation);
    if exponent < BETA_EXPONENT_FLOOR {
        return (0.0, true);
    }
    let smaller = a.min(b);
    if smaller >= BETA_EXPANSION_FROM && deviation <= BETA_EXPANSION_WITHIN * smaller {
        return (beta_expansion(a, b, exponent), true);
    }
    let factor = beta_factor(a, b, exponent);
    // The fraction is quick once x is below (a + 1) / (a + b + 2), which is λ above the first
    // bound here; in the band between that and the mean it is still used while b + λ allows.
    if deviation * (a + b + 2.0) >= a - b || b + deviation >= BETA_FRACTION_FROM {
        (factor / beta_fraction(a, b, x, y, deviation), true)
    } else {
        (factor / beta_fraction(b, a, y, x, -deviation), false)
    }
}

/// I_x(a, b) and its complement from x, y = 1 - x and the deviation λ = a y - b x, for a caller
/// that knows the three more closely than one rounded x allows (a ratio of two numbers gives x
/// and y each to full precision, and λ from the numbers themselves). The side of the mean on
/// which x lies is computed directly.
pub fn incomplete_beta_at(a: f64, b: f64, x: f64, y: f64, deviation: f64) -> Tails {
    if !(a > 0.0 && b > 0.0) || !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
        return Tails::nan();
    }
    if x == 0.0 {
        return Tails {
            lower: 0.0,
            upper: 1.0,
        };
    }
    if y == 0.0 {
        return Tails {
            lower: 1.0,
            upper: 0.0,
        };
    }
    if deviation.is_nan() {
        return Tails::nan();
    }
    let (value, lower) = if deviation >= 0.0 {
        beta_below_the_mean(a, b, x, y, deviation)
    } else {
        let (value, direct) = beta_below_the_mean(b, a, y, x, -deviation);
        (value, !direct)
    };
    if lower {
        Tails::direct_lower(value)
    } else {
        Tails::direct_upper(value)
    }
}

/// I_x(a, b) and 1 - I_x(a, b), the regularised incomplete beta function and its complement, for
/// a, b > 0 and 0 ≤ x ≤ 1.
pub fn incomplete_beta(a: f64, b: f64, x: f64) -> Tails {
    if !(a > 0.0 && b > 0.0) || !(0.0..=1.0).contains(&x) {
        return Tails::nan();
    }
    if x == 1.0 {
        return Tails {
            lower: 1.0,
            upper: 0.0,
        };
    }
    incomplete_beta_at(a, b, x, 1.0 - x, beta_deviation(a, b, x))
}

/// The density of the beta distribution at `x`: I'_x(a, b).
pub fn beta_density(a: f64, b: f64, x: f64) -> f64 {
    if x <= 0.0 || x >= 1.0 {
        let at_zero = x == 0.0 && a < 1.0 || x == 1.0 && b < 1.0;
        if at_zero {
            return f64::INFINITY;
        }
        if x == 0.0 && a == 1.0 {
            return b;
        }
        if x == 1.0 && b == 1.0 {
            return a;
        }
        return 0.0;
    }
    beta_density_at(a, b, x, 1.0 - x, beta_deviation(a, b, x))
}

/// The density from x, y = 1 - x and the deviation, strictly inside the interval.
pub fn beta_density_at(a: f64, b: f64, x: f64, y: f64, deviation: f64) -> f64 {
    beta_term_at(a, b, x, y, deviation) / (x * y)
}

/// x^a y^b / B(a, b) from x, y = 1 - x and the deviation λ = a y - b x, strictly inside the
/// interval: the density times x y. The probabilities of the binomial and the negative binomial
/// distributions and the density of F are this term over a number of their own, so that a
/// density at a point near nought is not divided by it and multiplied again.
pub fn beta_term_at(a: f64, b: f64, x: f64, y: f64, deviation: f64) -> f64 {
    beta_factor(a, b, beta_exponent(a, b, x, y, deviation))
}

/// The `x` with I_x(a, b) = p (or 1 - I_x(a, b) = p for `upper`), by safeguarded Newton steps
/// from a normal start on whichever tail is the smaller.
pub fn incomplete_beta_inverse(a: f64, b: f64, p: f64, upper: bool) -> f64 {
    if !(a > 0.0 && b > 0.0) || !(0.0..=1.0).contains(&p) {
        return f64::NAN;
    }
    if p == 0.0 {
        return if upper { 1.0 } else { 0.0 };
    }
    if p == 1.0 {
        return if upper { 0.0 } else { 1.0 };
    }
    let (target, target_upper) = if p <= 0.5 {
        (p, upper)
    } else {
        (1.0 - p, !upper)
    };
    // A tail whose leading term lies below the smallest Float: the quantile is the end of the
    // interval to every digit a double has.
    if !target_upper && (maths::log(target) + maths::log(a) + log_beta(a, b)) / a < -745.0 {
        return 0.0;
    }
    // An upper tail whose leading term (p b B(a, b))^(1/b) is below half a unit in the last place
    // of one: no double below one has so small a tail, so the quantile is one.
    if target_upper && (maths::log(target) + maths::log(b) + log_beta(a, b)) / b < -36.8 {
        return 1.0;
    }
    let sum = a + b;
    let mean = a / sum;
    let sd = (a * b / (sum * sum * (sum + 1.0))).sqrt();
    let z = normal_quantile(target, target_upper);
    let guess = mean + z * sd;
    let mut x = if guess > 0.0 && guess < 1.0 {
        guess
    } else if target_upper {
        // A deep upper tail: 1 - (p b B(a, b))^(1/b) from the leading term near one.
        1.0 - maths::exp((maths::log(target) + maths::log(b) + log_beta(a, b)) / b)
    } else {
        maths::exp((maths::log(target) + maths::log(a) + log_beta(a, b)) / a)
    };
    if !(x > 0.0 && x < 1.0) {
        x = mean;
    }
    let arrived = newton_with_bracket(
        x,
        0.0,
        1.0,
        |x| incomplete_beta(a, b, x).tail(target_upper) - target,
        |x| {
            let density = beta_density(a, b, x);
            if target_upper { -density } else { density }
        },
        &mut x,
    );
    if !arrived && !target_upper {
        // Deep in the lower tail: from the leading term near nought, in logarithms.
        let start = maths::exp((maths::log(target) + maths::log(a) + log_beta(a, b)) / a);
        x = lower_tail_root_in_logs(
            start,
            1.0,
            |x| incomplete_beta(a, b, x).lower,
            |x| beta_density(a, b, x),
            target,
        );
    }
    if !arrived && target_upper {
        // Deep in the upper tail the steps on the tail itself creep as they do in the lower
        // one. The upper tail of (a, b) at x is the lower tail of (b, a) at y = 1 - x, which the
        // search in logarithms finds from its leading term.
        let start = maths::exp((maths::log(target) + maths::log(b) + log_beta(a, b)) / b);
        let y = lower_tail_root_in_logs(
            start,
            1.0,
            |y| incomplete_beta(b, a, y).lower,
            |y| beta_density(b, a, y),
            target,
        );
        x = 1.0 - y;
        let ln_target = maths::log(target);
        if x < BETA_UPPER_ROOT_IN_X {
            // One minus y is known to sixteen digits of one, not of itself: below a hundred
            // millionth it holds eight digits or fewer, and none at all below 1e-16, where it
            // may be nought. The root is then searched for in ln x, from wherever 1 - y stands.
            x = upper_tail_root_in_logs(
                x,
                |x| incomplete_beta(a, b, x).upper,
                |x| beta_density(a, b, x),
                ln_target,
            );
        }
        // Where x is small, neither 1 - y nor ln x holds its last digits: they come from steps
        // on the logarithm of the upper tail in x itself, whose slope is minus the density over
        // the tail.
        for _ in 0..4 {
            let tail = incomplete_beta(a, b, x).upper;
            let density = beta_density(a, b, x);
            if !(tail > 0.0 && density > 0.0) {
                break;
            }
            let step = (maths::log(tail) - ln_target) * tail / density;
            if !(step.is_finite() && step.abs() < 1e-6 * x) {
                break;
            }
            x += step;
            if step.abs() <= 2.0 * f64::EPSILON * x {
                break;
            }
        }
    }
    x
}

/// The root of `tail(x) = target` for a decreasing upper tail whose root lies near nought, given
/// the logarithm of the target: Newton's method on ln tail against ln x, between the smallest
/// double and one, with a bracket kept at every step, as [`lower_tail_root_in_logs`] does for a
/// lower tail. From the right of the root the steps arrive without overshooting, and a step
/// that leaves the bracket halves it in ln x, so a root of any size is reached. Where the tail
/// has underflowed to nought the root lies below. `start` is only a place to begin, and nought,
/// which 1 - y gives when the root is below the spacing of the doubles under one, is replaced by
/// half that spacing. ln x holds x to thirteen or fourteen digits: the caller takes the last
/// ones by steps in x. Not-a-number when the search does not arrive: the place it stopped at is
/// not given as a root.
fn upper_tail_root_in_logs(
    start: f64,
    tail: impl Fn(f64) -> f64,
    density: impl Fn(f64) -> f64,
    ln_target: f64,
) -> f64 {
    let mut u = f64::NAN;
    let arrived = newton_with_bracket(
        maths::log(start.max(f64::EPSILON / 2.0)),
        -745.0,
        0.0,
        |u| {
            let above = tail(maths::exp(u));
            if above > 0.0 {
                maths::log(above) - ln_target
            } else if above == 0.0 {
                // Below any target: a finite number, so that the two ends say which way the
                // function runs.
                -f64::MAX
            } else {
                f64::NAN
            }
        },
        |u| {
            // The slope of ln tail against ln x is minus x times the density over the tail.
            let x = maths::exp(u);
            let above = tail(x);
            if above > 0.0 {
                -x * density(x) / above
            } else {
                0.0
            }
        },
        &mut u,
    );
    if arrived { maths::exp(u) } else { f64::NAN }
}

/// Newton's method on an increasing or decreasing `f` with a bracket kept at every step: a step
/// that leaves the bracket, or fails to shrink it, is replaced by a bisection (an expansion when
/// the bracket is open above). `f` is the function less its target; `derivative` its slope.
///
/// Returns whether it arrived: `false` when the steps ran out, and `result` is then only the
/// place reached, or when the function gave no number, and `result` is then not-a-number. Deep in a lower tail that begins as a power
/// x^a, each step moves x by its a-th part, so that a root far below the start is not reached
/// in any number of steps worth taking; [`lower_tail_root_in_logs`] finds it then.
fn newton_with_bracket(
    start: f64,
    mut lo: f64,
    mut hi: f64,
    f: impl Fn(f64) -> f64,
    derivative: impl Fn(f64) -> f64,
    result: &mut f64,
) -> bool {
    let mut x = start;
    // Which way `f` runs: from its values at the ends of a finite bracket, where both are
    // defined; otherwise from its slope at the start, which lies where the function moves (the
    // slope at the midpoint of [0, 1] underflows to zero for a beta distribution concentrated
    // far from one half, and a zero slope says nothing about the direction).
    let increasing_sign = {
        let from_ends = if lo.is_finite() && hi.is_finite() {
            let (f_lo, f_hi) = (f(lo), f(hi));
            if f_lo.is_finite() && f_hi.is_finite() && f_lo != f_hi {
                Some(f_hi > f_lo)
            } else {
                None
            }
        } else {
            None
        };
        match from_ends {
            Some(increasing) => increasing,
            None => {
                let at_start = derivative(start);
                if at_start != 0.0 && at_start.is_finite() {
                    at_start > 0.0
                } else {
                    let probe = if lo.is_finite() && hi.is_finite() {
                        0.5 * (lo + hi)
                    } else {
                        start
                    };
                    derivative(probe) >= 0.0
                }
            }
        }
    };
    let mut arrived = false;
    for _ in 0..200 {
        let fx = f(x);
        if fx == 0.0 {
            arrived = true;
            break;
        }
        if fx.is_nan() {
            // The function cannot be computed here, so nothing says where the root is: no
            // place was reached, and the caller is not handed this one as if it were.
            *result = f64::NAN;
            return false;
        }
        // Tighten the bracket from the sign of f.
        let below = (fx < 0.0) == increasing_sign; // x is below the root
        if below {
            lo = x;
        } else {
            hi = x;
        }
        let slope = derivative(x);
        let mut next = if slope != 0.0 && slope.is_finite() {
            x - fx / slope
        } else {
            f64::NAN
        };
        if !(next > lo && next < hi) {
            next = if hi.is_infinite() {
                lo.max(1e-300) * 2.0 + 1.0
            } else {
                0.5 * (lo + hi)
            };
        }
        let step = (next - x).abs();
        x = next;
        if step <= 4.0 * f64::EPSILON * x.abs() || hi - lo <= 4.0 * f64::EPSILON * x.abs() {
            arrived = true;
            break;
        }
    }
    *result = x;
    arrived
}

/// The root of `tail(x) = target` for an increasing lower tail, found in logarithms: Newton's
/// method on ln tail against ln x, with a bracket kept at every step. A lower tail that begins
/// as a power x^a is close to a straight line in these coordinates, so a few steps arrive from
/// anywhere, where the same method on the tail itself creeps (release 0.10.0, step 46a2: the
/// inverses of the incomplete gamma and beta functions were wrong below a probability of about
/// 1e-100 at a large first parameter). `top` is the largest x the root can be, one for the
/// beta function and infinite for the gamma. The last steps are taken on the tail itself,
/// which is where the last digits of x are. Where the tail is not-a-number the root is taken
/// to lie below, and when the search closes on such a place the answer is not-a-number: the
/// place a search stopped at is never given as a root (release 0.10.0, step 49a2a).
fn lower_tail_root_in_logs(
    start: f64,
    top: f64,
    tail: impl Fn(f64) -> f64,
    density: impl Fn(f64) -> f64,
    target: f64,
) -> f64 {
    let ln_target = maths::log(target);
    // ln x from the smallest double to `top`, or to the largest double.
    let (mut lo, mut hi) = (-745.0, maths::log(top.min(f64::MAX)));
    let mut u = maths::log(start).clamp(lo, hi);
    if !u.is_finite() {
        u = 0.5 * (lo + hi);
    }
    // Whether the upper end of the bracket is a place where the tail could not be computed,
    // and whether the root was reached.
    let mut blind = false;
    let mut found = false;
    for _ in 0..200 {
        let x = maths::exp(u);
        let below = tail(x);
        if below.is_nan() {
            // The tail cannot be computed here. The two functions fail only near their
            // centre, which lies above the root of a lower tail of a half or less: the
            // root, if it can be told at all, is below.
            hi = u;
            blind = true;
            u = 0.5 * (lo + hi);
            if hi - lo <= 4.0 * f64::EPSILON * u.abs().max(1.0) {
                break;
            }
            continue;
        }
        // A tail that underflowed to nought lies below any target.
        let g = if below > 0.0 {
            maths::log(below) - ln_target
        } else {
            f64::NEG_INFINITY
        };
        if g == 0.0 {
            found = true;
            break;
        }
        if g < 0.0 {
            lo = u;
        } else {
            hi = u;
            blind = false;
        }
        // The slope of ln tail against ln x is x times the density over the tail.
        let slope = x * density(x) / below;
        let newton = if g.is_finite() && slope > 0.0 && slope.is_finite() {
            u - g / slope
        } else {
            f64::NAN
        };
        let small = 4.0 * f64::EPSILON * u.abs().max(1.0);
        if (newton - u).abs() <= small {
            // A step of Newton's below what ln x can hold: the root is here. (A step that
            // small does not move u, and was once taken for a step out of the bracket: the
            // bracket was then halved some sixty times to arrive at the same place.)
            found = true;
            break;
        }
        u = if newton > lo && newton < hi {
            newton
        } else {
            0.5 * (lo + hi)
        };
        if hi - lo <= small {
            // A bracket that small holds the root when the tail was computed at both ends.
            found = !blind;
            break;
        }
    }
    if blind && !found {
        // The bracket closed on the place where the tail fails: the root lies inside that
        // place and cannot be told.
        return f64::NAN;
    }
    // ln x near 700 holds x to thirteen digits only: the last ones come from steps on the
    // tail itself, which square the digits each time now that the root is at hand.
    let mut x = maths::exp(u);
    for _ in 0..4 {
        let step = (tail(x) - target) / density(x);
        if !(step.is_finite() && step.abs() < 1e-6 * x) {
            break;
        }
        x -= step;
        if step.abs() <= 2.0 * f64::EPSILON * x {
            break;
        }
    }
    x
}

/// n! for n = 0 to 170, each the double nearest the exact value (written by Python's exact
/// integers, rounded once).
const FACTORIALS: [f64; 171] = [
    1.0,
    1.0,
    2.0,
    6.0,
    24.0,
    120.0,
    720.0,
    5040.0,
    40320.0,
    362880.0,
    3628800.0,
    39916800.0,
    479001600.0,
    6227020800.0,
    87178291200.0,
    1307674368000.0,
    20922789888000.0,
    355687428096000.0,
    6402373705728000.0,
    1.21645100408832e+17,
    2.43290200817664e+18,
    5.109094217170944e+19,
    1.1240007277776077e+21,
    2.585201673888498e+22,
    6.204484017332394e+23,
    1.5511210043330986e+25,
    4.0329146112660565e+26,
    1.0888869450418352e+28,
    3.0488834461171387e+29,
    8.841761993739702e+30,
    2.6525285981219107e+32,
    8.222838654177922e+33,
    2.631308369336935e+35,
    8.683317618811886e+36,
    2.9523279903960416e+38,
    1.0333147966386145e+40,
    3.7199332678990125e+41,
    1.3763753091226346e+43,
    5.230226174666011e+44,
    2.0397882081197444e+46,
    8.159152832478977e+47,
    3.345252661316381e+49,
    1.40500611775288e+51,
    6.041526306337383e+52,
    2.658271574788449e+54,
    1.1962222086548019e+56,
    5.502622159812089e+57,
    2.5862324151116818e+59,
    1.2413915592536073e+61,
    6.082818640342675e+62,
    3.0414093201713376e+64,
    1.5511187532873822e+66,
    8.065817517094388e+67,
    4.2748832840600255e+69,
    2.308436973392414e+71,
    1.2696403353658276e+73,
    7.109985878048635e+74,
    4.0526919504877214e+76,
    2.3505613312828785e+78,
    1.3868311854568984e+80,
    8.32098711274139e+81,
    5.075802138772248e+83,
    3.146997326038794e+85,
    1.98260831540444e+87,
    1.2688693218588417e+89,
    8.247650592082472e+90,
    5.443449390774431e+92,
    3.647111091818868e+94,
    2.4800355424368305e+96,
    1.711224524281413e+98,
    1.1978571669969892e+100,
    8.504785885678623e+101,
    6.1234458376886085e+103,
    4.4701154615126844e+105,
    3.307885441519386e+107,
    2.48091408113954e+109,
    1.8854947016660504e+111,
    1.4518309202828587e+113,
    1.1324281178206297e+115,
    8.946182130782976e+116,
    7.156945704626381e+118,
    5.797126020747368e+120,
    4.753643337012842e+122,
    3.945523969720659e+124,
    3.314240134565353e+126,
    2.81710411438055e+128,
    2.4227095383672734e+130,
    2.107757298379528e+132,
    1.8548264225739844e+134,
    1.650795516090846e+136,
    1.4857159644817615e+138,
    1.352001527678403e+140,
    1.2438414054641308e+142,
    1.1567725070816416e+144,
    1.087366156656743e+146,
    1.032997848823906e+148,
    9.916779348709496e+149,
    9.619275968248212e+151,
    9.426890448883248e+153,
    9.332621544394415e+155,
    9.332621544394415e+157,
    9.42594775983836e+159,
    9.614466715035127e+161,
    9.90290071648618e+163,
    1.0299016745145628e+166,
    1.081396758240291e+168,
    1.1462805637347084e+170,
    1.226520203196138e+172,
    1.324641819451829e+174,
    1.4438595832024937e+176,
    1.588245541522743e+178,
    1.7629525510902446e+180,
    1.974506857221074e+182,
    2.2311927486598138e+184,
    2.5435597334721877e+186,
    2.925093693493016e+188,
    3.393108684451898e+190,
    3.969937160808721e+192,
    4.684525849754291e+194,
    5.574585761207606e+196,
    6.689502913449127e+198,
    8.094298525273444e+200,
    9.875044200833601e+202,
    1.214630436702533e+205,
    1.506141741511141e+207,
    1.882677176888926e+209,
    2.372173242880047e+211,
    3.0126600184576594e+213,
    3.856204823625804e+215,
    4.974504222477287e+217,
    6.466855489220474e+219,
    8.47158069087882e+221,
    1.1182486511960043e+224,
    1.4872707060906857e+226,
    1.9929427461615188e+228,
    2.6904727073180504e+230,
    3.659042881952549e+232,
    5.012888748274992e+234,
    6.917786472619489e+236,
    9.615723196941089e+238,
    1.3462012475717526e+241,
    1.898143759076171e+243,
    2.695364137888163e+245,
    3.854370717180073e+247,
    5.5502938327393044e+249,
    8.047926057471992e+251,
    1.1749972043909107e+254,
    1.727245890454639e+256,
    2.5563239178728654e+258,
    3.80892263763057e+260,
    5.713383956445855e+262,
    8.62720977423324e+264,
    1.3113358856834524e+267,
    2.0063439050956823e+269,
    3.0897696138473508e+271,
    4.789142901463394e+273,
    7.471062926282894e+275,
    1.1729568794264145e+278,
    1.853271869493735e+280,
    2.9467022724950384e+282,
    4.7147236359920616e+284,
    7.590705053947219e+286,
    1.2296942187394494e+289,
    2.0044015765453026e+291,
    3.287218585534296e+293,
    5.423910666131589e+295,
    9.003691705778438e+297,
    1.503616514864999e+300,
    2.5260757449731984e+302,
    4.269068009004705e+304,
    7.257415615307999e+306,
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Past the limit of terms the series and fractions give not-a-number, never a partial sum:
    /// at 1e12 the gamma series once returned 0.477 where 0.5000001 is right.
    #[test]
    fn an_incomplete_function_past_its_limit_of_terms_is_not_a_number() {
        assert!(incomplete_gamma(1e12, 1e12).lower.is_nan());
        assert!(incomplete_gamma(1e12, 1e12).upper.is_nan());
        assert!((incomplete_gamma(1e10, 1e10).lower - 0.500001329807601).abs() < 2e-12);
        let near_centre = incomplete_beta(1e13, 1e13, 0.5 + 1e-13f64.sqrt()).lower;
        assert!((near_centre - 0.997661132509).abs() < 1e-9);
    }

    #[test]
    fn the_edges_of_the_domains_are_answered_not_crashed() {
        assert!(gamma(0.0).is_nan() && gamma(-1.0).is_nan() && gamma(-2.0).is_nan());
        assert_eq!(gamma(171.0), FACTORIALS[170]);
        assert_eq!(gamma(172.0), f64::INFINITY);
        assert_eq!(log_gamma(1.0), 0.0);
        assert_eq!(log_gamma(2.0), 0.0);
        assert_eq!(log_gamma(0.0), f64::INFINITY);
        assert!(factorial(-1).is_nan());
        assert_eq!(factorial(171), f64::INFINITY);
        assert_eq!(factorial(0), 1.0);
        assert_eq!(choose(5, 7), 0.0);
        assert_eq!(choose(5, -1), 0.0);
        assert!(choose(-5, 2).is_nan());
        assert_eq!(choose(10, 3), 120.0);
        assert_eq!(choose(1000, 500), choose(1000, 500));
        assert_eq!(choose(1100, 550), f64::INFINITY);
        assert!(log_beta(0.0, 1.0).is_nan() && log_beta(1.0, -1.0).is_nan());
        assert_eq!(log_beta(1.0, f64::INFINITY), f64::NEG_INFINITY);
        assert!(incomplete_gamma(0.0, 1.0).lower.is_nan());
        assert!(incomplete_gamma(1.0, -1.0).lower.is_nan());
        assert_eq!(incomplete_gamma(2.0, 0.0).upper, 1.0);
        assert_eq!(incomplete_gamma(2.0, f64::INFINITY).lower, 1.0);
        assert!(incomplete_beta(1.0, 1.0, 1.5).lower.is_nan());
        assert_eq!(incomplete_beta(2.0, 2.0, 0.0).upper, 1.0);
        assert_eq!(incomplete_beta(2.0, 2.0, 1.0).lower, 1.0);
        assert_eq!(incomplete_gamma_inverse(2.0, 0.0, false), 0.0);
        assert_eq!(incomplete_gamma_inverse(2.0, 1.0, false), f64::INFINITY);
        assert_eq!(incomplete_beta_inverse(2.0, 3.0, 1.0, true), 0.0);
        assert!(incomplete_beta_inverse(2.0, 3.0, 1.5, true).is_nan());
        assert_eq!(normal_quantile(0.0, false), f64::NEG_INFINITY);
        assert_eq!(normal_quantile(1.0, true), f64::NEG_INFINITY);
        assert!(normal_quantile(-0.1, false).is_nan());
        assert_eq!(normal_quantile(0.5, false), 0.0);
        assert!(normal_tails(f64::NAN).lower.is_nan());
        assert_eq!(normal_tails(f64::NEG_INFINITY).lower, 0.0);
        assert_eq!(normal_tails(-40.0).lower, 0.0);
        assert_eq!(gamma_density(1.0, 0.0), 1.0);
        assert_eq!(gamma_density(0.5, 0.0), f64::INFINITY);
        assert_eq!(beta_density(1.0, 1.0, 0.0), 1.0);
        assert_eq!(beta_density(0.5, 2.0, 0.0), f64::INFINITY);
        assert_eq!(beta_density(2.0, 2.0, 1.0), 0.0);
    }

    /// A beta distribution concentrated far from one half (the exact interval of a proportion
    /// of 5,856 in 18,412): the density at the midpoint of [0, 1] underflows to zero, which once
    /// read as "increasing" and sent the solver to the wrong end (found at release 0.7.0, step
    /// 10). R's `qbeta` to 15 digits; the class is 1e-12 relative.
    #[test]
    fn the_beta_inverse_holds_where_the_density_underflows_at_one_half() {
        for (p, upper, want) in [
            (0.99, false, 0.326086002970978),
            (0.975, false, 0.324818409385426),
            (0.025, false, 0.311365431743488),
            (0.01, false, 0.310118523882235),
            (0.01, true, 0.326086002970978),
        ] {
            let x = incomplete_beta_inverse(5857.0, 12557.0, p, upper);
            assert!(
                (x - want).abs() <= 1e-12 * want,
                "p = {p}, upper = {upper}: {x} against {want}"
            );
        }
        let swapped = incomplete_beta_inverse(12557.0, 5857.0, 0.99, false);
        assert!((swapped - 0.689881476117765).abs() <= 1e-12);
    }

    /// Binomial coefficients are exact while the integers fit and rounded once after; a product
    /// of rounded ratios would differ in the last digits.
    #[test]
    fn binomial_coefficients_are_exact_or_rounded_once() {
        assert_eq!(choose(50, 25), 126_410_606_437_752_f64);
        assert_eq!(choose(60, 30), 118_264_581_564_861_424_u128 as f64);
        assert_eq!(
            choose(100, 50),
            100_891_344_545_564_193_334_812_497_256_u128 as f64
        );
        // C(1200, 600) is past the largest Float: the computed value overflows to Inf, as the
        // early answer for k > 600 does.
        assert_eq!(choose(1200, 600), f64::INFINITY);
        // C(n, k) = C(n, n − k) to the bit: both are computed from the smaller index.
        assert_eq!(choose(200, 150), choose(200, 50));
        assert_eq!(choose(300, 290), choose(300, 10));
        assert_eq!(choose(300, 10), 1_398_320_233_241_701_770_u64 as f64);
    }

    /// The beta inverse's underflow guards: an upper tail whose quantile has no double below one
    /// answers one, and a lower tail far above the guard is computed (the median of a beta with
    /// shapes 0.01 and 1 is 0.5^100).
    #[test]
    fn the_beta_inverse_guards_only_what_underflows() {
        assert_eq!(incomplete_beta_inverse(0.5, 0.5, 1e-300, true), 1.0);
        assert_eq!(incomplete_beta_inverse(0.5, 0.5, 1e-300, false), 0.0);
        let median = incomplete_beta_inverse(0.01, 1.0, 0.5, false);
        let exact = 0.5f64.powi(100);
        assert!((median - exact).abs() <= 1e-13 * exact, "{median:e}");
    }

    /// A root of the upper tail too small for one minus the mirrored root to hold (step 68b).
    /// With a first parameter of one the upper tail is (1 - x)^b, so the root is 1 - p^(1/b),
    /// which is -ln(p) / b to every digit here: 160 ln(10) / 1e17, 170 ln(10) / 1e20 and
    /// 200 ln(10) / 1e100, at the doubles nearest those numbers. The last two are below the
    /// spacing of the doubles under one, where 1 - y is nought or a few of those spacings and
    /// the tail at the place the search starts from has underflowed.
    #[test]
    fn the_beta_inverse_finds_a_root_of_the_upper_tail_too_small_for_its_mirror() {
        for (b, p, want) in [
            (1e17, 1e-160, 3.684_136_148_790_466e-15),
            (1e20, 1e-170, 3.914_394_658_089_878e-18),
            (1e100, 1e-200, 4.605_170_185_988_091e-98),
        ] {
            let x = incomplete_beta_inverse(1.0, b, p, true);
            assert!(
                (x - want).abs() <= 1e-14 * want,
                "b = {b}, p = {p:e}: {x:e} against {want:e}"
            );
        }
    }

    /// Loader's deviance x ln(x / m) + m − x, by its series near m and plainly away from it,
    /// against values computed exactly in decimal arithmetic; the plain form alone would lose
    /// digits to cancellation near m (2e-10 of the value at x = 1,000,001, m = 1,000,000).
    #[test]
    fn the_deviance_holds_its_exact_values() {
        let cases = [
            (100.0, 110.0, 0.468982019567514),
            (1000.5, 1000.0, 0.00012497917187343803),
            (1_000_001.0, 1_000_000.0, 4.999998333334166e-07),
            (3.0, 2.9, 0.0017046550270440448),
            (0.5, 0.6, 0.008839221603022687),
            (1.0, 10.0, 6.697414907005954),
            (50.0, 2.0, 112.94379124341003),
        ];
        for (x, m, want) in cases {
            let got = deviance(x, m);
            assert!(
                ((got - want) / want).abs() <= 1e-14,
                "deviance({x}, {m}) = {got:e}, exact {want:e}"
            );
        }
        assert_eq!(deviance(10.0, 10.0), 0.0);
    }

    /// The incomplete beta function, its density and its inverse refuse a shape that is not
    /// positive before the edges x = 0, x = 1, p = 0 and p = 1 are answered; the density at the
    /// ends is infinite for a shape below one, the other shape at one, and zero above one.
    #[test]
    fn the_beta_functions_refuse_a_zero_shape_at_their_edges() {
        assert!(incomplete_beta(0.0, 1.0, 0.0).lower.is_nan());
        assert!(incomplete_beta(1.0, 0.0, 0.0).lower.is_nan());
        assert!(incomplete_beta(0.0, 1.0, 1.0).lower.is_nan());
        assert!(incomplete_beta(1.0, 0.0, 1.0).lower.is_nan());
        assert!(incomplete_beta_inverse(0.0, 1.0, 0.0, false).is_nan());
        assert!(incomplete_beta_inverse(1.0, 0.0, 1.0, true).is_nan());
        assert!(incomplete_beta_inverse(0.0, 1.0, 1.0, false).is_nan());
        assert_eq!(beta_density(2.0, 0.5, 1.0), f64::INFINITY);
        assert_eq!(beta_density(1.0, 2.0, 0.0), 2.0);
        assert_eq!(beta_density(2.0, 1.0, 1.0), 2.0);
        assert_eq!(beta_density(2.0, 0.5, 0.0), 0.0);
        assert_eq!(beta_density(0.5, 2.0, 1.0), 0.0);
    }

    /// The deviation a - (a + b) x is the exact one, rounded once: at a million million the
    /// plain form is wrong by thousands of its own last place. The values are exact rationals
    /// (x is a sum of two powers of two), worked by hand.
    #[test]
    fn the_deviation_from_the_mean_is_formed_exactly() {
        // x = 1/2 + 2^-40: a - 2a x = -a 2^-39.
        let x = 0.5 + 2f64.powi(-40);
        assert_eq!(beta_deviation(1e12, 1e12, x), -1e12 * 2f64.powi(-39));
        // x = 1/4 + 2^-50, a = 3, b = 9: 3 - 12 x = -12 2^-50.
        assert_eq!(
            beta_deviation(3.0, 9.0, 0.25 + 2f64.powi(-50)),
            -12.0 * 2f64.powi(-50)
        );
        // a = 2^40 + 1, b = 3 2^40 + 1, x = 1/4: the deviation is 1 - 2/4 = 1/2, which the
        // rounded sum a + b cannot give.
        let (a, b) = (2f64.powi(40) + 1.0, 3.0 * 2f64.powi(40) + 1.0);
        assert_eq!(beta_deviation(a, b, 0.25), 0.5);
        // At the mean of a distribution whose mean is a double.
        assert_eq!(beta_deviation(1e12, 3e12, 0.25), 0.0);
        // Beyond the range of the halves the plain form answers, finitely.
        assert_eq!(beta_deviation(1e304, 1e304, 0.25), 5e303);
        // The two error-free pieces by themselves.
        assert_eq!(two_sum(1.0, 2f64.powi(-60)), (1.0, 2f64.powi(-60)));
        let third = 1.0 / 3.0;
        let (product, error) = two_product(third, 3.0);
        assert_eq!(product, 1.0);
        assert_eq!(error, -2f64.powi(-54));
    }

    /// L(u) = ln(1 + u) - u, by its series and outside it, against values at 30 digits (Python's
    /// `decimal`); the two forms meet at -0.4 and 0.6 without a step.
    #[test]
    fn the_excess_of_the_logarithm_keeps_its_digits() {
        for (u, want) in [
            (1e-8, -4.999_999_966_666_667e-17),
            (-1e-8, -5.000_000_033_333_334e-17),
            (0.01, -4.966_914_683_191_715e-5),
            (-0.3, -0.056_674_943_938_732_375),
            (-0.399_999, -0.110_824_957_100_712_9),
            (-0.4, -0.110_825_623_765_990_7),
            (0.599_999, -0.129_995_995_754_459_75),
            (0.6, -0.129_996_370_754_264_43),
            (3.0, -1.613_705_638_880_109_4),
            (-0.9, -1.402_585_092_994_046),
        ] {
            let got = log_excess(u);
            assert!(
                (got - want).abs() <= 4e-16 * want.abs(),
                "L({u}) = {got:e} against {want:e}"
            );
        }
        assert_eq!(log_excess(0.0), 0.0);
    }

    /// The function from x, y and the deviation is its own mirror image, to the last bit: the
    /// lower tail of (a, b) at x is the upper tail of (b, a) at y. Either side of the mean, in
    /// the expansion, the fraction and the mirrored fraction.
    #[test]
    fn the_two_sides_of_the_beta_function_mirror_each_other_exactly() {
        for (a, b, x) in [
            (3.0, 7.0, 0.2),
            (3.0, 7.0, 0.9),
            (1e12, 1e12, 0.500_000_1),
            (5e5, 2e3, 0.996),
            (300.0, 0.2, 0.9996),
            (300.0, 0.2, 0.99),
            (0.2, 300.0, 1e-9),
        ] {
            let y = 1.0 - x;
            let deviation = beta_deviation(a, b, x);
            let direct = incomplete_beta_at(a, b, x, y, deviation);
            let mirrored = incomplete_beta_at(b, a, y, x, -deviation);
            assert_eq!(direct.lower, mirrored.upper, "a = {a}, b = {b}, x = {x}");
            assert_eq!(direct.upper, mirrored.lower, "a = {a}, b = {b}, x = {x}");
            assert_eq!(incomplete_beta(a, b, x), direct);
        }
    }

    /// The edges of the function given its three numbers: the ends of the interval, a number
    /// outside it, a deviation that is not a number, and a tail below the smallest Float.
    #[test]
    fn the_beta_function_from_its_deviation_answers_its_edges() {
        let at_zero = incomplete_beta_at(2.0, 3.0, 0.0, 1.0, 2.0);
        assert_eq!((at_zero.lower, at_zero.upper), (0.0, 1.0));
        let at_one = incomplete_beta_at(2.0, 3.0, 1.0, 0.0, -3.0);
        assert_eq!((at_one.lower, at_one.upper), (1.0, 0.0));
        assert!(incomplete_beta_at(2.0, 3.0, 0.5, 1.5, 0.0).lower.is_nan());
        assert!(incomplete_beta_at(2.0, 3.0, -0.5, 0.5, 0.0).lower.is_nan());
        assert!(
            incomplete_beta_at(2.0, 3.0, 0.5, 0.5, f64::NAN)
                .lower
                .is_nan()
        );
        assert!(incomplete_beta_at(0.0, 3.0, 0.5, 0.5, 0.0).lower.is_nan());
        // A shape of nought is refused before the ends of the interval are answered.
        assert!(incomplete_beta_at(0.0, 3.0, 0.0, 1.0, 0.0).lower.is_nan());
        assert!(incomplete_beta_at(3.0, 0.0, 0.0, 1.0, 3.0).lower.is_nan());
        assert!(incomplete_beta_at(0.0, 3.0, 1.0, 0.0, -3.0).lower.is_nan());
        assert!(incomplete_beta_at(3.0, 0.0, 1.0, 0.0, 0.0).lower.is_nan());
        // Forty standard deviations below the mean at a million million: nought, and one.
        let far = incomplete_beta(1e12, 1e12, 0.499_98);
        assert_eq!((far.lower, far.upper), (0.0, 1.0));
        let far = incomplete_beta(1e12, 1e12, 0.500_02);
        assert_eq!((far.lower, far.upper), (1.0, 0.0));
        // The smallest x there is: the lower tail is x^a / (a B(a, b)) to every digit. The ratio
        // (a + b) / a is not a whole number here, so that x times it, the smallest double times
        // 1.714, would round to twice x.
        let least = incomplete_beta(0.7, 0.5, 5e-324).lower;
        let want = 2.764_429_899_705_967e-227;
        assert!((least - want).abs() <= 1e-13 * want, "{least:e}");
    }

    /// Where the expansion about the mean hands over to the continued fraction (a deviation of
    /// three parts in a hundred of the smaller parameter, from a smaller parameter of 100), the
    /// two agree to a few units in the last place, so the function has no step there.
    #[test]
    fn the_expansion_and_the_fraction_of_the_beta_function_meet() {
        for (a, b) in [
            (100.0, 100.0),
            (100.0, 1e6),
            (1e6, 100.0),
            (1e9, 3e9),
            (4e3, 150.0),
        ] {
            let smaller = f64::min(a, b);
            for deviation in [0.0, 0.5, 0.01 * smaller, BETA_EXPANSION_WITHIN * smaller] {
                let x = (a - deviation) / (a + b);
                let y = (b + deviation) / (a + b);
                let exponent = beta_exponent(a, b, x, y, deviation);
                let expansion = beta_expansion(a, b, exponent);
                let fraction = beta_factor(a, b, exponent) / beta_fraction(a, b, x, y, deviation);
                assert!(
                    (expansion - fraction).abs() <= 2e-14 * fraction,
                    "a = {a}, b = {b}, deviation = {deviation}: {expansion:e} against {fraction:e}"
                );
            }
        }
    }

    /// The smallest probability a double holds has a finite quantile: the Halley step stops
    /// where the density underflows rather than dividing by it.
    #[test]
    fn the_normal_quantile_of_the_smallest_probability_is_finite() {
        let z = normal_quantile(f64::from_bits(1), false);
        assert!(z.is_finite() && (-39.0..-38.0).contains(&z), "{z}");
        let z = normal_quantile(f64::from_bits(1), true);
        assert!(z.is_finite() && (38.0..39.0).contains(&z), "{z}");
    }

    #[test]
    fn log_beta_refuses_a_zero_parameter() {
        assert!(log_beta(1.0, 0.0).is_nan());
        assert!(log_beta(0.0, 0.0).is_nan());
        assert!(log_beta(2.5, 0.0).is_nan());
    }

    /// The gamma inverse refuses a shape that is not positive, or not a number, before the edges
    /// p = 0 and p = 1 are answered; a tiny shape's median is tiny but far above the underflow
    /// guard; a tail whose quantile lies below the smallest Float is zero.
    #[test]
    fn the_gamma_inverse_guards_its_shape_and_its_underflow() {
        assert!(incomplete_gamma_inverse(0.0, 0.0, false).is_nan());
        assert!(incomplete_gamma_inverse(-1.0, 1.0, false).is_nan());
        assert!(incomplete_gamma_inverse(f64::NAN, 0.0, true).is_nan());
        assert!(incomplete_gamma_inverse(0.0, 0.5, false).is_nan());
        // R 4.6.0: qgamma(0.5, shape = 0.01).
        let median = incomplete_gamma_inverse(0.01, 0.5, false);
        let r = 4.465535018910372e-31;
        assert!((median - r).abs() <= 1e-14 * r, "{median:e}");
        assert_eq!(incomplete_gamma_inverse(0.1, 1e-33, false), 0.0);
    }

    #[test]
    fn deep_tails_keep_their_relative_accuracy() {
        // Q(1, x) = e^-x exactly: the far tail is not computed as one minus the other side.
        let q = incomplete_gamma(1.0, 600.0).upper;
        assert!((q - (-600.0f64).exp()).abs() <= 1e-12 * q, "{q:e}");
        // I_x(1, 1) = x: a probability of 1e-200 comes back as itself.
        assert!((incomplete_beta(1.0, 1.0, 1e-200).lower - 1e-200).abs() <= 1e-213);
        // The normal tail at -37 is 5.7e-300, not zero.
        assert!(normal_tails(-37.0).lower > 5e-300);
    }

    /// The root search in logarithms, on tails made for the test (release 0.10.0, step 49a2:
    /// the weekly mutation run left the mutants of its last steps standing, since the
    /// far-tail quantiles reach the search only with a root of ordinary size, where ln x is
    /// small and those steps have nothing to add). Here the root is near 1e-150, so that ln x
    /// holds it to thirteen digits and the steps on the tail itself must bring the rest: the
    /// root of a square is an exact double and is found to its last place, from a start far
    /// above it and from one far below.
    #[test]
    fn the_root_in_logs_is_found_to_its_last_digits_far_from_one() {
        let two = |k: i32| crate::powi(2.0, k);
        for root in [
            3.0 * two(-500),
            5.0 * two(-480),
            7.0 * two(-450),
            11.0 * two(-505),
        ] {
            // The square of a double of three bits is exact, so the root is the double itself.
            let target = root * root;
            assert!(target > f64::MIN_POSITIVE && maths::sqrt(target) == root);
            for start in [1e-3, 1.0, root * 1e-40, 0.0] {
                for top in [1.0, f64::INFINITY] {
                    let got = lower_tail_root_in_logs(start, top, |x| x * x, |x| 2.0 * x, target);
                    assert!(
                        (got - root).abs() <= f64::EPSILON * root,
                        "root {root:e} from {start:e} under {top:e}: {got:e}, off by {:e}",
                        (got - root) / root
                    );
                }
            }
        }
    }

    /// The search keeps a bracket, so a density that misleads cannot lose the root: with a
    /// slope a million million times too small every step of Newton's leaves the bracket and
    /// is replaced by its middle, and the last steps, which such a density would throw far
    /// off, are not taken. The root is then what the logarithm holds, thirteen digits.
    #[test]
    fn the_root_in_logs_does_not_follow_a_density_that_misleads() {
        let two = |k: i32| crate::powi(2.0, k);
        for root in [
            3.0 * two(-500),
            5.0 * two(-480),
            7.0 * two(-450),
            11.0 * two(-505),
        ] {
            let target = root * root;
            for start in [1e-3, 1.0, root * 1e-40] {
                let got =
                    lower_tail_root_in_logs(start, 1.0, |x| x * x, |x| 2.0 * x * 1e-12, target);
                assert!(
                    (got - root).abs() <= 1e-11 * root,
                    "root {root:e} from {start:e}: {got:e}, off by {:e}",
                    (got - root) / root
                );
            }
        }
    }

    /// Far above its shape the function is one, at every value and not at some: the continued
    /// fraction's terms vanish there, and its test of arrival, a ratio of exactly one, failed
    /// at the values whose reciprocal does not multiply back to one, about one in three. The
    /// answer was not-a-number after two million steps where one is right (releases 0.3.0 to
    /// 0.9.0; found at release 0.10.0, step 49a2a). R 4.6.0: `pchisq(1e30, 3)` and
    /// `pgamma(1e30, 2.5)` are 1, `ppois(3, 1e30)` is 0.
    #[test]
    fn far_above_its_shape_the_incomplete_gamma_function_is_one_at_every_value() {
        let mut values = 0;
        for a in [0.5, 1.5, 2.5, 4.0, 100.0, 1e6, 1e10, 1e13] {
            for scale in [1e17, 1e30, 1e100, 1e160, 1e300] {
                for k in 0..40 {
                    let x = scale * (1.0 + f64::from(k) / 40.0);
                    let tails = incomplete_gamma(a, x);
                    assert_eq!(
                        (tails.lower, tails.upper),
                        (1.0, 0.0),
                        "a = {a:e}, x = {x:e}"
                    );
                    values += 1;
                }
            }
        }
        assert_eq!(values, 8 * 5 * 40);
        // And far below it the function is nought, where the leading factor is.
        let tails = incomplete_gamma(1e13, 1e12);
        assert_eq!((tails.lower, tails.upper), (0.0, 1.0));
    }

    /// The search is Newton's method, not a halving of the bracket: a tail that is a power is
    /// a straight line in logarithms and is reached at once, and one that bends is reached in
    /// a few steps, from three hundred orders of magnitude away. Halving alone would take
    /// sixty evaluations and arrive as well, so the count is what holds the method.
    #[test]
    fn the_root_in_logs_arrives_in_a_few_steps() {
        let two = |k: i32| crate::powi(2.0, k);
        let root = 3.0 * two(-500);
        type Curve = fn(f64, f64) -> f64;
        let power: (Curve, Curve) = (|x, _| x * x, |x, _| 2.0 * x);
        let bends: (Curve, Curve) = (
            |x, r| x * x / (1.0 + x / r),
            |x, r| (2.0 * x + x * x / r) / ((1.0 + x / r) * (1.0 + x / r)),
        );
        for (what, (tail, density), most) in
            [("a power", power, 6), ("a tail that bends", bends, 12)]
        {
            let target = tail(root, root);
            for start in [1e-3, 1.0, root * 1e-40, root * 2.0] {
                let evaluations = std::cell::Cell::new(0);
                let got = lower_tail_root_in_logs(
                    start,
                    1.0,
                    |x| {
                        evaluations.set(evaluations.get() + 1);
                        tail(x, root)
                    },
                    |x| density(x, root),
                    target,
                );
                assert!(
                    (got - root).abs() <= f64::EPSILON * root,
                    "{what} from {start:e}: {got:e}"
                );
                assert!(
                    evaluations.get() <= most,
                    "{what} from {start:e}: {} evaluations",
                    evaluations.get()
                );
            }
        }
    }

    /// The same on the gamma function itself, whose last bit wanders so that the search never
    /// lands on the target exactly and must end by its own rule: a step of Newton's below
    /// what the logarithm holds. From the leading term it arrives in a few evaluations (5 to
    /// 22 here; the bracket halved to the same place took about sixty), and it arrives at the
    /// same root when a place where the function fails is met first, though that place is
    /// then still the upper end of its bracket.
    #[test]
    fn the_root_in_logs_of_the_gamma_function_ends_by_its_own_rule() {
        for (a, target, most) in [
            (500.0, 1e-300, 10),
            (50.0, 1e-300, 12),
            (5000.0, 1e-200, 32),
            (500_000.0, 1e-100, 44),
        ] {
            let plain = incomplete_gamma_inverse(a, target, false);
            let leading = maths::exp((maths::log(target) + maths::log(a) + log_gamma(a)) / a);
            for fails in [false, true] {
                let evaluations = std::cell::Cell::new(0);
                let got = lower_tail_root_in_logs(
                    if fails { a } else { leading },
                    f64::INFINITY,
                    |x| {
                        evaluations.set(evaluations.get() + 1);
                        if fails && x >= 0.99 * a {
                            f64::NAN
                        } else {
                            incomplete_gamma(a, x).lower
                        }
                    },
                    |x| gamma_density(a, x),
                    target,
                );
                assert!(
                    (got - plain).abs() <= 1e-13 * plain,
                    "a = {a}, fails {fails}: {got:e} against {plain:e}"
                );
                assert!(
                    evaluations.get() <= most + if fails { 12 } else { 0 },
                    "a = {a}, fails {fails}: {} evaluations",
                    evaluations.get()
                );
            }
        }
    }

    /// Where the tail cannot be computed the search does not guess (release 0.10.0, step
    /// 49a2a: it read not-a-number as a tail below the target and walked on, to 2.7e160 for
    /// the 0.3 quantile of a gamma distribution with shape 1e13). A root below the place where
    /// the tail fails is found all the same, from above that place and from below; a root
    /// inside it is not-a-number.
    #[test]
    fn the_root_in_logs_is_not_a_number_where_the_tail_cannot_be_computed() {
        let two = |k: i32| crate::powi(2.0, k);
        let root = 3.0 * two(-500);
        let target = root * root;
        // The tail fails from a thousand times the root upwards: the root is found.
        let fails_above = |edge: f64| move |x: f64| if x >= edge { f64::NAN } else { x * x };
        for start in [1e-3, 1.0, root * 1e-40, root * 999.0, root * 1001.0] {
            let got = lower_tail_root_in_logs(
                start,
                1.0,
                fails_above(root * 1000.0),
                |x| 2.0 * x,
                target,
            );
            assert!(
                (got - root).abs() <= f64::EPSILON * root,
                "from {start:e}: {got:e}"
            );
        }
        // The same of a tail that bends, which Newton's steps climb from below without ever
        // passing the root: the place where the tail failed is still the upper end of the
        // bracket when they arrive, and the root is found all the same.
        let bends = |x: f64| x * x / (1.0 + x / root);
        let slope_of_it = |x: f64| (2.0 * x + x * x / root) / ((1.0 + x / root) * (1.0 + x / root));
        for start in [1e-3, 1.0, root * 1001.0] {
            let got = lower_tail_root_in_logs(
                start,
                1.0,
                |x| {
                    if x >= root * 1000.0 {
                        f64::NAN
                    } else {
                        bends(x)
                    }
                },
                slope_of_it,
                bends(root),
            );
            assert!(
                (got - root).abs() <= f64::EPSILON * root,
                "a tail that bends, from {start:e}: {got:e}"
            );
        }
        // A tail that bends the other way, which Newton's first step overshoots, into a place
        // of failure that begins two parts in a hundred above the root: the bracket is then
        // about one in logarithms, with the root inside it, and the search goes on to find it.
        let rises = |x: f64| x * x * (1.0 + x / root);
        let got = lower_tail_root_in_logs(
            root / 3.0,
            1.0,
            |x| if x >= root * 1.02 { f64::NAN } else { rises(x) },
            |x| 2.0 * x + 3.0 * x * x / root,
            rises(root),
        );
        assert!(
            (got - root).abs() <= f64::EPSILON * root,
            "a tail that rises faster: {got:e}"
        );
        // The tail fails from a thousandth of the root upwards, or just below it, or
        // everywhere: no root can be told.
        for edge in [root / 1000.0, root * (1.0 - 1e-9), 0.0] {
            for start in [1e-3, 1.0, root * 1e-40, root, 0.0] {
                let got =
                    lower_tail_root_in_logs(start, 1.0, fails_above(edge), |x| 2.0 * x, target);
                assert!(got.is_nan(), "edge {edge:e}, from {start:e}: {got:e}");
            }
        }
        // A tail that has underflowed to nought below the place where it fails says on which
        // side the root is, and nothing more: not-a-number again.
        let got = lower_tail_root_in_logs(
            1e-3,
            f64::INFINITY,
            |x| {
                if x < 1.0 {
                    0.0
                } else if x < 2.0 {
                    f64::NAN
                } else {
                    1.0
                }
            },
            |_| 0.0,
            0.3,
        );
        assert!(got.is_nan(), "{got:e}");
    }

    /// At a shape of 1e11 and beyond the function cannot be computed near its centre (a known
    /// issue since 0.3.0), and a quantile that lies there is not-a-number: never the start of
    /// a search, nor the place a search stopped at (the 0.3 quantile at shape 1e13 was 2.7e160
    /// while release 0.10.0 was being built, and at 1e12 the start itself in the releases
    /// before). A quantile far enough into the lower tail to be computed is still given.
    /// The search of the upper tail is ended the same way where the function gives no number.
    #[test]
    fn the_gamma_inverse_is_not_a_number_where_the_function_is() {
        for (a, p, upper) in [
            (1e12, 0.3, false),
            (1e12, 0.5, false),
            (1e13, 0.3, false),
            (1e13, 1e-100, false),
        ] {
            let got = incomplete_gamma_inverse(a, p, upper);
            assert!(got.is_nan(), "a = {a:e}, p = {p:e}, upper {upper}: {got:e}");
        }
        // R 4.6.0: qgamma(1e-100, 1e12).
        let got = incomplete_gamma_inverse(1e12, 1e-100, false);
        let r = 9.99978726696959e11;
        assert!((got - r).abs() <= 1e-12 * r, "{got:e}");
        // Above the centre the continued fraction still arrives at these shapes, and an
        // upper quantile is given where the search meets no place it cannot compute.
        // R 4.6.0: qgamma(p, a, lower.tail = FALSE).
        for (a, p, r) in [
            (1e12, 0.3, 1000000524400.271),
            (1e12, 1e-100, 1000021273604.0812),
            (1e13, 0.3, 10000001658299.785),
        ] {
            let got = incomplete_gamma_inverse(a, p, true);
            assert!(
                (got - r).abs() <= 1e-13 * r,
                "a = {a:e}, p = {p:e}: {got:e}"
            );
        }
        // Where it does meet one the answer is not-a-number, though R gives 10000067272717.471.
        assert!(incomplete_gamma_inverse(1e13, 1e-100, true).is_nan());
    }
}
