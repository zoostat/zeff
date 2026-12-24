//! The sixteen families' density, distribution function, quantile and draw (Engine and Project
//! Specification, section 13: tails computed directly; every draw by inverse CDF from the uniform
//! stream, section 8.3, point 3). This release's families: normal, log-normal, uniform and
//! exponential (step 7); the rest follow at steps 8 to 10. The thirteenth, the studentized range
//! (release 0.7.0, step 18), is summed in `zeff_numeric::tukey`; the Weibull and the logistic
//! (release 0.10.0, step 5) have closed forms, and the hypergeometric (step 6) sums each tail
//! outwards from the point asked.

use zeff_core::value::Distribution;
use zeff_numeric::maths;
use zeff_numeric::quadrature;
use zeff_numeric::random::Stream;
use zeff_numeric::special::{self, Tails};
use zeff_numeric::tukey;

const LN_SQRT_2PI: f64 = 0.918_938_533_204_672_8;

/// A family's parameter by name, which every constructor fills in.
fn param(params: &[(&'static str, f64)], name: &str) -> f64 {
    params
        .iter()
        .find(|(n, _)| *n == name)
        .map_or(f64::NAN, |(_, v)| *v)
}

/// Whether the distribution takes whole numbers only (its draws are Ints).
pub fn is_discrete(d: &Distribution) -> bool {
    match d {
        Distribution::Family { name, .. } => {
            matches!(
                *name,
                "binomial" | "poisson" | "negbinomial" | "hypergeometric"
            )
        }
        Distribution::Truncated { inner, .. } => is_discrete(inner),
        Distribution::Mixture { parts } => parts.iter().all(|(d, _)| is_discrete(d)),
    }
}

/// The density at `x` (the probability mass for a discrete distribution).
pub fn pdf(d: &Distribution, x: f64) -> f64 {
    let (name, params) = match d {
        Distribution::Family { name, params } => (name, params),
        Distribution::Truncated {
            inner,
            lower,
            upper,
        } => {
            if is_discrete(inner) {
                let (bottom, top) = whole_bounds(*lower, *upper);
                return match whole(x) {
                    // A probability: the quotient of two computed numbers is held at one.
                    Some(k) if k >= bottom && k <= top => {
                        (pdf(inner, k) / truncated_mass(inner, *lower, *upper)).min(1.0)
                    }
                    _ => 0.0,
                };
            }
            if x < *lower || x > *upper {
                return 0.0;
            }
            return pdf(inner, x) / truncated_mass(inner, *lower, *upper);
        }
        Distribution::Mixture { parts } => {
            return parts.iter().map(|(d, p)| p * pdf(d, x)).sum();
        }
    };
    match *name {
        "normal" => {
            let (mean, sd) = (param(params, "mean"), param(params, "sd"));
            special::normal_density((x - mean) / sd) / sd
        }
        "lognormal" => {
            if x <= 0.0 {
                return 0.0;
            }
            let (meanlog, sdlog) = (param(params, "meanlog"), param(params, "sdlog"));
            special::normal_density((maths::log(x) - meanlog) / sdlog) / (x * sdlog)
        }
        "uniform" => {
            let (min, max) = (param(params, "min"), param(params, "max"));
            if x < min || x > max {
                0.0
            } else {
                1.0 / (max - min)
            }
        }
        "exponential" => {
            let rate = param(params, "rate");
            if x < 0.0 {
                0.0
            } else {
                rate * maths::exp(-rate * x)
            }
        }
        "t" => {
            let df = param(params, "df");
            // (1 + t²/ν)^(-(ν+1)/2) / (√ν B(½, ν/2)), in logarithms.
            maths::exp(
                -special::log_beta(0.5, df / 2.0)
                    - 0.5 * maths::log(df)
                    - (df + 1.0) / 2.0 * maths::log1p(x * x / df),
            )
        }
        "chi2" => {
            let df = param(params, "df");
            if x < 0.0 {
                0.0
            } else {
                special::gamma_density(df / 2.0, x / 2.0) / 2.0
            }
        }
        "tukey" => tukey::density(x, param(params, "groups"), param(params, "df")),
        "f" => {
            let (d1, d2) = (param(params, "df1"), param(params, "df2"));
            if x < 0.0 {
                return 0.0;
            }
            if x == 0.0 {
                return if d1 < 2.0 {
                    f64::INFINITY
                } else if d1 == 2.0 {
                    1.0
                } else {
                    0.0
                };
            }
            // The beta density of w = d1 x / (d1 x + d2) times dw/dx = w (1 - w) / x, which is the
            // term w^(d1/2) (1 - w)^(d2/2) / B(d1/2, d2/2) over x.
            let scaled = d1 * x;
            match f_arguments(d1, d2, x) {
                Some((w, v, deviation)) => {
                    special::beta_term_at(d1 / 2.0, d2 / 2.0, w, v, deviation) / x
                }
                // Where d1 x leaves the Floats at either end, the density at the end itself.
                None => {
                    let beta = if scaled <= d2 {
                        special::beta_density(d1 / 2.0, d2 / 2.0, scaled / (scaled + d2))
                    } else {
                        special::beta_density(d2 / 2.0, d1 / 2.0, d2 / (scaled + d2))
                    };
                    beta * d1 * d2 / ((scaled + d2) * (scaled + d2))
                }
            }
        }
        "gamma" => {
            let (shape, rate) = (param(params, "shape"), param(params, "rate"));
            if x < 0.0 {
                0.0
            } else {
                rate * special::gamma_density(shape, rate * x)
            }
        }
        "beta" => {
            let (a, b) = (param(params, "a"), param(params, "b"));
            if !(0.0..=1.0).contains(&x) {
                0.0
            } else {
                special::beta_density(a, b, x)
            }
        }
        "weibull" => {
            let (shape, scale) = (param(params, "shape"), param(params, "scale"));
            if x < 0.0 {
                return 0.0;
            }
            if x == 0.0 {
                // The density at the origin is unbounded for a shape below one, 1 / scale at a
                // shape of one (the exponential) and nought above it.
                return if shape < 1.0 {
                    f64::INFINITY
                } else if shape == 1.0 {
                    1.0 / scale
                } else {
                    0.0
                };
            }
            // (k/λ) z^(k−1) e^(−z^k) with z = x/λ. Far out the survival e^(−z^k) is nought
            // before the power in front of it overflows, and the density is nought with it.
            let z = x / scale;
            let survival = maths::exp(-zeff_numeric::pow(z, shape));
            if survival == 0.0 {
                return 0.0;
            }
            shape / scale * zeff_numeric::pow(z, shape - 1.0) * survival
        }
        "logistic" => {
            let (location, scale) = (param(params, "location"), param(params, "scale"));
            // e^(−|z|) / (s (1 + e^(−|z|))²): the density is even in z, and written on the
            // side where the exponential is at most one it neither overflows nor loses digits.
            let e = maths::exp(-((x - location) / scale).abs());
            e / (scale * (1.0 + e) * (1.0 + e))
        }
        "binomial" => {
            let (n, p) = (param(params, "n"), param(params, "p"));
            match whole(x) {
                Some(k) if (0.0..=n).contains(&k) => binomial_mass(k, n, p),
                _ => 0.0,
            }
        }
        "hypergeometric" => {
            let (successes, failures, draws) = hypergeometric_params(params);
            match whole(x) {
                Some(k) => hypergeometric_mass(k, successes, failures, draws),
                None => 0.0,
            }
        }
        "poisson" => {
            let lambda = param(params, "lambda");
            match whole(x) {
                Some(k) if k >= 0.0 => poisson_mass(k, lambda),
                _ => 0.0,
            }
        }
        "negbinomial" => {
            let negbinomial = NegBinomial::of(params);
            match whole(x) {
                Some(k) if k >= 0.0 && negbinomial.q == 0.0 => f64::from(u8::from(k == 0.0)),
                Some(k) if k >= 0.0 => negbinomial.mass(k),
                _ => 0.0,
            }
        }
        _ => f64::NAN,
    }
}

/// A discrete distribution's argument as a whole number: a value within 1e-7 (relative) of one
/// counts as it, as R's `dbinom` and its kin treat floating-point noise; `None` otherwise.
fn whole(x: f64) -> Option<f64> {
    if x < 0.0 {
        return None;
    }
    let k = x.round();
    if (x - k).abs() <= 1e-7 * x.abs().max(1.0) {
        Some(k)
    } else {
        None
    }
}

/// The largest whole number not above `x`, with the same tolerance for noise just below one.
fn floor_whole(x: f64) -> f64 {
    if x < 0.0 {
        return -1.0;
    }
    // R's fuzz: an absolute 1e-7, so that 2.9999999 counts as 3. It was once relative (1e-7 of
    // x), which at x = 1e9 added 100 and gave P(X ≤ 1e9 + 100) for P(X ≤ 1e9).
    (x + 1e-7).floor()
}

/// The whole numbers a truncation of a count distribution keeps, as its first and its last: the
/// smallest at or above `lower` and the largest at or below `upper`, where a bound within 1e-7
/// of a whole number counts as that number, by the allowance for noise of `floor_whole`. The
/// density, the distribution function, the quantile and the probability of the interval all
/// read the bounds through here, so that they agree on which numbers are kept. The first
/// exceeds the last where the interval holds no whole number; an upper bound below zero, however
/// near it, keeps none, as the families give no probability to a negative argument.
fn whole_bounds(lower: f64, upper: f64) -> (f64, f64) {
    let bottom = if lower <= 0.0 {
        0.0
    } else {
        // The sum with zero turns a negative zero, as the rounding of -5e-8 gives, into zero.
        (lower - 1e-7).ceil().max(0.0) + 0.0
    };
    (bottom, floor_whole(upper))
}

/// The negative binomial as its functions read it, from either parameterisation.
struct NegBinomial {
    size: f64,
    /// The probability of a success, and q = 1 − p. Given the mean, p = size / (size + mean)
    /// and q = mean / (size + mean), each a quotient of its own: one minus a p that rounds to
    /// one would be nought where the mean is small beside the size.
    p: f64,
    q: f64,
    mean: Option<f64>,
}

impl NegBinomial {
    fn of(params: &[(&'static str, f64)]) -> NegBinomial {
        let size = param(params, "size");
        let p = param(params, "p");
        if p.is_nan() {
            let mean = param(params, "mu");
            let total = size + mean;
            NegBinomial {
                size,
                p: size / total,
                q: mean / total,
                mean: Some(mean),
            }
        } else {
            NegBinomial {
                size,
                p,
                q: 1.0 - p,
                mean: None,
            }
        }
    }

    /// size q − b p, the deviation from the mean that the beta function of (size, b) reads at
    /// p: from the mean itself where that was given, p (mean − b), and from p otherwise, each
    /// without the rounding of a p formed first.
    fn deviation(&self, b: f64) -> f64 {
        match self.mean {
            Some(mean) => self.p * (mean - b),
            None => special::beta_deviation(self.size, b, self.p),
        }
    }

    /// Γ(size + k) / (Γ(size) k!) p^size q^k: the term p^size q^k / B(size, k) over k.
    fn mass(&self, k: f64) -> f64 {
        if k == 0.0 {
            // p^size, as (1 + mean / size)^(−size) where the mean was given.
            return match self.mean {
                Some(mean) => maths::exp(-self.size * maths::log1p(mean / self.size)),
                None => maths::exp(self.size * maths::log(self.p)),
            };
        }
        special::beta_term_at(self.size, k, self.p, self.q, self.deviation(k)) / k
    }
}

/// C(n, k) p^k (1 − p)^(n − k): the term p^k (1 − p)^(n − k) / B(k, n − k) of the beta function
/// times n / (k (n − k)). The term is Loader's saddle-point form, Stirling remainders and
/// deviance, with the deviation k − n p formed exactly; with n p rounded first, the probability
/// loses digits from about a hundred thousand trials.
fn binomial_mass(k: f64, n: f64, p: f64) -> f64 {
    if p == 0.0 {
        return f64::from(u8::from(k == 0.0));
    }
    if p == 1.0 {
        return f64::from(u8::from(k == n));
    }
    if k == 0.0 {
        return maths::exp(n * maths::log1p(-p));
    }
    if k == n {
        return maths::exp(n * maths::log(p));
    }
    let failures = n - k;
    let deviation = special::beta_deviation(k, failures, p);
    special::beta_term_at(k, failures, p, 1.0 - p, deviation) * (n / k) / failures
}

/// The arguments of the beta function of (d1/2, d2/2) for F at x > 0: w = d1 x / (d1 x + d2),
/// 1 − w = d2 / (d1 x + d2), and the deviation (d1/2)(1 − w) − (d2/2) w = (d1/2)(1 − w)(1 − x),
/// each from the degrees of freedom themselves. `None` where d1 x or d1 x + d2 leaves the Floats.
fn f_arguments(d1: f64, d2: f64, x: f64) -> Option<(f64, f64, f64)> {
    let scaled = d1 * x;
    let total = scaled + d2;
    let (w, v) = (scaled / total, d2 / total);
    if !total.is_finite() || w == 0.0 || v == 0.0 {
        return None;
    }
    Some((w, v, d1 / 2.0 * v * (1.0 - x)))
}

/// e^−λ λ^k / k! by the same saddle-point form.
fn poisson_mass(k: f64, lambda: f64) -> f64 {
    if k == 0.0 {
        return maths::exp(-lambda);
    }
    maths::exp(
        -special::stirling_remainder(k)
            - special::deviance(k, lambda)
            - 0.5 * maths::log(k)
            - LN_SQRT_2PI,
    )
}

/// The logarithm of C(n, k) p^k q^(n − k) by the same saddle-point form, for a success
/// probability given with its complement, each worked out on its own; minus infinity where the
/// probability is nought. The hypergeometric probabilities are quotients of three of these at
/// p = draws / population, where one minus a probability near one would keep few digits of q,
/// and the quotient is formed as a sum of logarithms: a product of two probabilities that are
/// each small can fall among the smallest numbers a Float holds, which keep few digits, before
/// the division brings it back. Kept apart from `binomial_mass`, whose every bit is published.
fn ln_binomial_mass_pq(k: f64, n: f64, p: f64, q: f64) -> f64 {
    let certain = |holds: bool| if holds { 0.0 } else { f64::NEG_INFINITY };
    if p == 0.0 {
        return certain(k == 0.0);
    }
    if q == 0.0 {
        return certain(k == n);
    }
    if n == 0.0 {
        return 0.0;
    }
    // n log q and n log p: where the base is near one the logarithm is taken through the
    // deviance, which has n log q = −deviance(n, nq) − np without the logarithm of a number
    // near one.
    if k == 0.0 {
        return if p < 0.1 {
            -special::deviance(n, n * q) - n * p
        } else {
            n * maths::log(q)
        };
    }
    if k == n {
        return if q < 0.1 {
            -special::deviance(n, n * p) - n * q
        } else {
            n * maths::log(p)
        };
    }
    let remainder = special::stirling_remainder(n)
        - special::stirling_remainder(k)
        - special::stirling_remainder(n - k);
    let deviance = special::deviance(k, n * p) + special::deviance(n - k, n * q);
    let log_scale = -0.5 * maths::log(k * (n - k) / n) - LN_SQRT_2PI;
    remainder - deviance + log_scale
}

/// The hypergeometric's successes, failures and draws.
fn hypergeometric_params(params: &[(&'static str, f64)]) -> (f64, f64, f64) {
    (
        param(params, "successes"),
        param(params, "failures"),
        param(params, "draws"),
    )
}

/// The smallest and the largest number of successes the draws can hold.
fn hypergeometric_support(successes: f64, failures: f64, draws: f64) -> (f64, f64) {
    ((draws - failures).max(0.0), draws.min(successes))
}

/// C(m, k) C(n, d − k) / C(m + n, d) for whole k: the probability of k successes among d draws
/// made without replacement from m successes and n failures. With p = d / (m + n) it is the
/// quotient b(k; m, p) b(d − k; n, p) / b(d; m + n, p) of three binomial probabilities, each by
/// the saddle-point form, so that populations of 1e9 lose no digit to the logarithm of a
/// binomial coefficient; the three are combined as logarithms and the exponential taken once.
fn hypergeometric_mass(k: f64, successes: f64, failures: f64, draws: f64) -> f64 {
    let (first, last) = hypergeometric_support(successes, failures, draws);
    if k < first || k > last {
        return 0.0;
    }
    if draws == 0.0 {
        return 1.0;
    }
    let population = successes + failures;
    let (p, q) = (draws / population, (population - draws) / population);
    let log = ln_binomial_mass_pq(k, successes, p, q)
        + ln_binomial_mass_pq(draws - k, failures, p, q)
        - ln_binomial_mass_pq(draws, population, p, q);
    // A probability: what is computed is held at one.
    maths::exp(log).min(1.0)
}

/// A sum of positive terms with its rounding carried along (Neumaier's form), for the tails
/// below, which may add tens of thousands of terms.
struct Carried {
    sum: f64,
    lost: f64,
}

impl Carried {
    fn add(&mut self, term: f64) {
        let next = self.sum + term;
        self.lost += if self.sum >= term {
            (self.sum - next) + term
        } else {
            (term - next) + self.sum
        };
        self.sum = next;
    }

    fn total(&self) -> f64 {
        self.sum + self.lost
    }
}

/// P(X ≤ x) and P(X > x) for whole x inside the support. The tail on x's side of the mean is
/// summed directly, outwards from x, each term from the one before by the ratio of neighbouring
/// probabilities; the other tail is its complement, which loses nothing since the summed tail
/// is the smaller one or near one half. A tail far out is therefore a sum of a few positive
/// terms and keeps its digits however small it is.
fn hypergeometric_tails(x: f64, successes: f64, failures: f64, draws: f64) -> Tails {
    // The terms die away as a normal density does; a term is dropped once it is below 1e-24 of
    // the sum, some ten standard deviations out, past which the rest cannot reach the last bit.
    const NEGLIGIBLE: f64 = 1e-24;
    let (first, last) = hypergeometric_support(successes, failures, draws);
    let population = successes + failures;
    if x * population <= draws * successes {
        // At or below the mean: P(X ≤ x) = P(x) (1 + r(x) + r(x) r(x − 1) + ...), with
        // r(j) = P(j − 1) / P(j) = j (n − d + j) / ((m − j + 1) (d − j + 1)).
        let mut series = Carried {
            sum: 1.0,
            lost: 0.0,
        };
        let mut term = 1.0;
        let mut j = x;
        while j > first {
            term *= j / (successes - j + 1.0) * ((failures - draws + j) / (draws - j + 1.0));
            if term <= NEGLIGIBLE * series.sum {
                break;
            }
            series.add(term);
            j -= 1.0;
        }
        let lower = (hypergeometric_mass(x, successes, failures, draws) * series.total()).min(1.0);
        Tails {
            lower,
            upper: 1.0 - lower,
        }
    } else {
        // Above the mean: P(X > x) = P(x + 1) (1 + s(x + 1) + s(x + 1) s(x + 2) + ...), with
        // s(j) = P(j + 1) / P(j) = (m − j) (d − j) / ((j + 1) (n − d + j + 1)).
        let mut series = Carried {
            sum: 1.0,
            lost: 0.0,
        };
        let mut term = 1.0;
        let mut j = x + 1.0;
        while j < last {
            term *= (successes - j) / (j + 1.0) * ((draws - j) / (failures - draws + j + 1.0));
            if term <= NEGLIGIBLE * series.sum {
                break;
            }
            series.add(term);
            j += 1.0;
        }
        let upper =
            (hypergeometric_mass(x + 1.0, successes, failures, draws) * series.total()).min(1.0);
        Tails {
            lower: 1.0 - upper,
            upper,
        }
    }
}

/// How many roundings of the smaller of p and 1 − p the distribution function of a count
/// distribution may stand short of p and still count as reaching it: see [`reaches`].
const JUMP_ROUNDINGS: f64 = 1024.0;

/// Whether a count distribution's function, of value `lower` at a whole number, reaches `p`
/// (open decision #418, A1; release 0.11.0, step 64c). The quantile is the smallest whole
/// number whose distribution function is at or above p, and where p is the function's own
/// value at a whole number, the computed function may stand a few roundings short of it: of
/// a fair coin, P(X ≤ 0) is one half and came out a rounding below, so that the quantile at
/// one half was 1. So the function reaches p where it is within about a thousand roundings
/// of the smaller of p and 1 − p. Measured against exact arithmetic at every whole number
/// of 600 small distributions of the four families, the computed function stands up to 141
/// roundings of p short of the jump wherever both tails are above 1e-10, and up to 276 far
/// in the lower tail for a binomial of 60 trials or fewer. R's `qbinom` lowers p by 64
/// roundings of p itself, which is too few for some of these and, beside one, is far more
/// than the upper tail p leaves, so that the answer moves (the hypergeometric distribution,
/// release 0.10.0, step 6, which has had this rule since). A function that is not a number
/// reaches nothing.
fn reaches(lower: f64, p: f64) -> bool {
    lower >= p - JUMP_ROUNDINGS * f64::EPSILON * p.min(1.0 - p)
}

/// The smallest whole number k with F(k) ≥ p, as [`reaches`] reads it, found from a start
/// near the mean by widening a bracket and then halving it, so that a far quantile costs a
/// few dozen evaluations of F.
fn discrete_quantile(d: &Distribution, p: f64, start: f64, upper_bound: f64) -> f64 {
    if p <= 0.0 {
        return 0.0;
    }
    if p >= 1.0 {
        return upper_bound;
    }
    // Where the distribution function is NA (parameters so large that the incomplete functions
    // cannot be evaluated) there is nothing to search: the first NA ends the search with NA.
    let undefined = std::cell::Cell::new(false);
    let f = |k: f64| {
        let value = cdf(d, k).lower;
        if value.is_nan() {
            undefined.set(true);
        }
        reaches(value, p)
    };
    // A start beyond the largest Float (a mean of Inf) is searched from the largest Float.
    let mut k = if start.is_nan() {
        0.0
    } else {
        start.round().clamp(0.0, upper_bound.min(f64::MAX))
    };
    // The bracket widens by doubling from a step that is one at small start and a fraction of the
    // start at large, so that a quantile near 1e300 is bracketed in about forty evaluations of F
    // rather than a thousand.
    let first_step = (k * zeff_numeric::powi(2.0, -40)).max(1.0);
    // Bracket: lo has F(lo) < p (or lo = -1), hi has F(hi) >= p.
    let (mut lo, mut hi);
    if f(k) {
        hi = k;
        let mut step = first_step;
        loop {
            let next = hi - step;
            if next < 0.0 {
                lo = -1.0;
                break;
            }
            let reached = f(next);
            if undefined.get() {
                return f64::NAN;
            }
            if !reached {
                lo = next;
                break;
            }
            hi = next;
            step *= 2.0;
        }
    } else {
        if undefined.get() {
            return f64::NAN;
        }
        lo = k;
        let mut step = first_step;
        loop {
            let next = lo + step;
            if next >= upper_bound {
                hi = upper_bound;
                break;
            }
            let reached = f(next);
            if undefined.get() {
                return f64::NAN;
            }
            if reached {
                hi = next;
                break;
            }
            lo = next;
            step *= 2.0;
        }
    }
    if hi.is_infinite() {
        // No whole number a Float can hold reaches p: the quantile is beyond the Floats.
        if !f(f64::MAX) || undefined.get() {
            return if undefined.get() { f64::NAN } else { hi };
        }
        hi = f64::MAX;
    }
    while hi - lo > 1.0 {
        k = (lo / 2.0 + hi / 2.0).floor();
        // Above 2^53 neighbouring Floats are more than 1 apart and the middle is one of them.
        if k <= lo || k >= hi {
            break;
        }
        let reached = f(k);
        if undefined.get() {
            return f64::NAN;
        }
        if reached {
            hi = k;
        } else {
            lo = k;
        }
    }
    hi
}

/// Above this many degrees of freedom the tails of Student's t come from Hill's expansion
/// about the normal distribution, [`t_tails_by_expansion`]: the continued fraction of the
/// incomplete beta function loses about ν × 1e-17 of its value as ν grows, and is past the
/// 1e-12 of the class from some 100,000. At 10,000 the two methods are each within 1e-12 of
/// the values computed at 70 digits (`tests/reference/far_tails.json`); below, the expansion
/// loses its far tail and the continued fraction has every digit.
const T_BY_EXPANSION_ABOVE: f64 = 10_000.0;

/// The tails of Student's t at many degrees of freedom, by the expansion of G. W. Hill
/// (Algorithm 395, Communications of the ACM 13, 1970): with a = ν − ½, b = 48 a² and
/// y = a ln(1 + t²/ν), the tail beyond |t| is the normal tail beyond
/// z = √y (1 + (y + 3)/b − (0.4 y³ + 3.3 y² + 24 y + 85.5) / (b (0.8 y² + 100 + b))).
/// The terms left out are of the order of 1/a³, so that from ν = 10,000 the tail is right to
/// thirteen digits wherever it is a number at all. Releases 0.3.0 to 0.9.0 took the continued
/// fraction up to 400,000 and, above that, the cruder normal approximation R once took there,
/// which is wrong by up to 5e-7 in a far tail (release 0.10.0, step 46a2).
fn t_tails_by_expansion(df: f64, t: f64) -> Tails {
    if df.is_infinite() {
        return special::normal_tails(t);
    }
    let a = df - 0.5;
    let b = 48.0 * a * a;
    // t²/ν as the square of t/√ν, which a huge t does not overflow.
    let ratio = t / df.sqrt();
    let y = a * maths::log1p(ratio * ratio);
    // Beyond z = 39 the normal tail is below every double.
    if y.is_nan() || y > 1e4 {
        return if t > 0.0 {
            Tails {
                lower: 1.0,
                upper: 0.0,
            }
        } else {
            Tails {
                lower: 0.0,
                upper: 1.0,
            }
        };
    }
    let z = (((((-0.4 * y - 3.3) * y - 24.0) * y - 85.5) / (0.8 * y * y + 100.0 + b) + y + 3.0)
        / b
        + 1.0)
        * y.sqrt();
    special::normal_tails(if t < 0.0 { -z } else { z })
}

/// The t distribution's tails: half the incomplete beta function at ν / (ν + t²), on the side of
/// t; above 10,000 degrees of freedom Hill's expansion about the normal distribution.
fn t_tails(df: f64, t: f64) -> Tails {
    if t.is_infinite() {
        return if t > 0.0 {
            Tails {
                lower: 1.0,
                upper: 0.0,
            }
        } else {
            Tails {
                lower: 0.0,
                upper: 1.0,
            }
        };
    }
    if df > T_BY_EXPANSION_ABOVE {
        return t_tails_by_expansion(df, t);
    }
    // Past |t| = 1e150 the ratio ν / (ν + t²) is below the smallest Float, and the tail is its
    // leading term in logarithms: ½ x^(ν/2) / ((ν/2) B(ν/2, ½)) with ln x = ln ν − 2 ln |t|.
    let half = if t.abs() > 1e150 {
        let a = df / 2.0;
        let ln_x = maths::log(df) - 2.0 * maths::log(t.abs());
        0.5 * maths::exp(a * ln_x - maths::log(a) - special::log_beta(a, 0.5))
    } else if t * t < df {
        // Near the centre the ratio ν / (ν + t²) rounds towards one and loses the digits of
        // F(t) − ½, so the complement y = t² / (ν + t²) serves: I_x(ν/2, ½) = 1 − I_y(½, ν/2).
        let y = t * t / (df + t * t);
        0.5 * special::incomplete_beta(0.5, df / 2.0, y).upper
    } else {
        let x = df / (df + t * t);
        0.5 * special::incomplete_beta(df / 2.0, 0.5, x).lower
    };
    if t >= 0.0 {
        Tails {
            lower: 1.0 - half,
            upper: half,
        }
    } else {
        Tails {
            lower: half,
            upper: 1.0 - half,
        }
    }
}

/// The t distribution's quantile: from the inverse incomplete beta on the smaller tail.
fn t_quantile(df: f64, p: f64) -> f64 {
    if df > T_BY_EXPANSION_ABOVE {
        // Invert the expansion of `t_tails` from the normal quantile, on the smaller tail and
        // in logarithms: ln of the tail is nearly a parabola in t, so that Newton's steps
        // arrive in a few from the normal start even at a probability of 1e-300, where steps
        // on the tail itself would creep. The slope of the tail is the density, whose
        // constant at many degrees of freedom is that of the normal less 1/(4ν).
        let (q, negative) = if p <= 0.5 {
            (p, true)
        } else {
            (1.0 - p, false)
        };
        let mut t = special::normal_quantile(q, false);
        if t.is_finite() && t < 0.0 {
            let ln_q = maths::log(q);
            for _ in 0..50 {
                let tail = t_tails(df, t).lower;
                let ratio = t / df.sqrt();
                let density = maths::exp(
                    -0.918_938_533_204_672_8
                        - 0.25 / df
                        - 0.5 * (df + 1.0) * maths::log1p(ratio * ratio),
                );
                if !(tail > 0.0 && density > 0.0) {
                    break;
                }
                let step = (maths::log(tail) - ln_q) * tail / density;
                if !step.is_finite() {
                    break;
                }
                t -= step;
                if step.abs() <= 4.0 * f64::EPSILON * t.abs() {
                    break;
                }
            }
        }
        return if negative { t } else { -t };
    }
    let (q, negative) = if p <= 0.5 {
        (p, true)
    } else {
        (1.0 - p, false)
    };
    let a = df / 2.0;
    // In the deep tail the ratio x = ν / (ν + t²) lies below the smallest Float, and the tail's
    // leading term inverts in logarithms: ln x = (ln 2q + ln a + ln B(a, ½)) / a,
    // |t| = √ν e^(−ln x / 2).
    let ln_x = (maths::log(2.0 * q) + maths::log(a) + special::log_beta(a, 0.5)) / a;
    if ln_x < -660.0 {
        let magnitude = df.sqrt() * maths::exp(-ln_x / 2.0);
        return if negative { -magnitude } else { magnitude };
    }
    // I_x(ν/2, ½) = 2q with x = ν / (ν + t²), and 1 − I_y(½, ν/2) = 2q with y = 1 − x =
    // t² / (ν + t²): the smaller of x and y is solved for, since t² is ν y / x and one minus a
    // number near one holds few of its digits (at 10,000 degrees of freedom and q = 0.2, x is
    // within 1e-4 of one). The two are equal at t² = ν, where the two-sided tail is I_½(ν/2, ½).
    let at_equal = special::incomplete_beta(df / 2.0, 0.5, 0.5).lower;
    let magnitude = if 2.0 * q < at_equal {
        let x = special::incomplete_beta_inverse(df / 2.0, 0.5, 2.0 * q, false);
        (df * (1.0 - x) / x).sqrt()
    } else {
        let y = special::incomplete_beta_inverse(0.5, df / 2.0, 2.0 * q, true);
        (df * y / (1.0 - y)).sqrt()
    };
    if negative { -magnitude } else { magnitude }
}

/// The probability a distribution gives to [lower, upper].
pub fn truncated_mass(inner: &Distribution, lower: f64, upper: f64) -> f64 {
    Cut::new(inner, lower, upper).mass
}

/// The share of a tail below which the difference of two tail probabilities is taken from the
/// integral of the density instead: there the subtraction has lost two or more of its bits.
const CLOSE: f64 = 0.25;

/// How far the integral of the density may stand from the difference of the tails and still be
/// believed, in units of the tail, when a mixture is involved: the rounding of the two tails. A
/// narrow component that the rule stepped over shows as a disagreement larger than this, and the
/// difference of the tails is then kept.
const AGREES_CLOSELY: f64 = 64.0 * f64::EPSILON;

/// The same for a single family, whose density has no narrow part to step over: a guard against
/// a gross failure alone, since the family's own tails may be less exact than the integral.
const AGREES: f64 = 1e-9;

/// Whether the density can stand for the distribution function over a short interval: a
/// continuous family other than the studentized range, whose density is itself summed.
fn integrable(d: &Distribution) -> bool {
    match d {
        Distribution::Family { name, .. } => !matches!(
            *name,
            "binomial" | "poisson" | "negbinomial" | "hypergeometric" | "tukey"
        ),
        Distribution::Truncated { inner, .. } => integrable(inner),
        Distribution::Mixture { parts } => parts.iter().all(|(d, _)| integrable(d)),
    }
}

/// Whether a mixture stands anywhere inside the distribution.
fn mixed(d: &Distribution) -> bool {
    match d {
        Distribution::Family { .. } => false,
        Distribution::Truncated { inner, .. } => mixed(inner),
        Distribution::Mixture { .. } => true,
    }
}

/// A truncation's pieces, worked out once for a call: the inner tails at each bound and the
/// interval's probability.
///
/// The probability between two points is the difference of two tails, taken on the side where
/// both are small: the lower tails when both points lie below the median, the upper tails when
/// both lie above. Where the two tails are still nearly equal (a point close to a bound, or a
/// narrow interval), the difference keeps few digits, and the density is integrated between the
/// points instead.
struct Cut<'a> {
    inner: &'a Distribution,
    /// The bounds; for a count distribution, the first and the last whole number kept.
    lower: f64,
    upper: f64,
    /// P(X < lower) and P(X ≥ lower).
    below: Tails,
    /// P(X ≤ upper) and P(X > upper).
    above: Tails,
    /// P(lower ≤ X ≤ upper).
    mass: f64,
    discrete: bool,
    smooth: bool,
    agrees: f64,
}

impl<'a> Cut<'a> {
    fn new(inner: &'a Distribution, lower: f64, upper: f64) -> Cut<'a> {
        let discrete = is_discrete(inner);
        // A count distribution is cut at whole numbers: the first and the last it keeps.
        let (lower, upper) = if discrete {
            whole_bounds(lower, upper)
        } else {
            (lower, upper)
        };
        let below = if lower == f64::NEG_INFINITY {
            Tails {
                lower: 0.0,
                upper: 1.0,
            }
        } else {
            let at = cdf(inner, lower);
            if discrete {
                let here = pdf(inner, lower);
                Tails {
                    lower: (at.lower - here).max(0.0),
                    upper: (at.upper + here).min(1.0),
                }
            } else {
                at
            }
        };
        let above = if upper == f64::INFINITY {
            Tails {
                lower: 1.0,
                upper: 0.0,
            }
        } else {
            cdf(inner, upper)
        };
        let mut cut = Cut {
            inner,
            lower,
            upper,
            below,
            above,
            mass: f64::NAN,
            discrete,
            smooth: integrable(inner),
            agrees: if mixed(inner) { AGREES_CLOSELY } else { AGREES },
        };
        cut.mass = if discrete && lower > upper {
            // No whole number in the interval: the two tails may differ in their last digit,
            // and the difference is not left to say so.
            0.0
        } else if discrete && lower == upper {
            // One whole number: its own probability, which the difference of two tails gives
            // to a digit less.
            pdf(inner, lower)
        } else {
            cut.between(lower, below, upper, above)
        };
        cut
    }

    /// The inner probability between `a` and `b`, given the inner tails at each.
    fn between(&self, a: f64, at_a: Tails, b: f64, at_b: Tails) -> f64 {
        let (difference, tail) = if at_b.lower <= at_b.upper {
            // Both at or below the median.
            (at_b.lower - at_a.lower, at_b.lower)
        } else if at_a.upper <= at_a.lower {
            // Both at or above it.
            (at_a.upper - at_b.upper, at_a.upper)
        } else {
            // One on each side: what the two outer tails leave.
            (1.0 - (at_a.lower + at_b.upper), 1.0)
        };
        if self.smooth && a.is_finite() && b.is_finite() && a < b && difference < CLOSE * tail {
            let density = |x: f64| pdf(self.inner, x);
            if let Some(integral) = quadrature::integral(&density, a, b)
                && (integral - difference).abs() <= self.agrees * tail
            {
                return integral;
            }
        }
        difference.max(0.0)
    }

    /// P(X ≤ x) of the truncation, for `x` inside the interval and the inner tails `at` it.
    fn lower_at(&self, x: f64, at: Tails) -> f64 {
        (self.between(self.lower, self.below, x, at) / self.mass).clamp(0.0, 1.0)
    }

    /// P(X > x) of the truncation.
    fn upper_at(&self, x: f64, at: Tails) -> f64 {
        (self.between(x, at, self.upper, self.above) / self.mass).clamp(0.0, 1.0)
    }

    /// The quantile at `p` strictly between 0 and 1.
    fn quantile(&self, p: f64) -> f64 {
        // Where the inner quantile at F(lower⁻) + p · mass falls: exact enough far from the
        // bounds, and a first value near them.
        let first = quantile(self.inner, (self.below.lower + p * self.mass).min(1.0));
        if self.discrete {
            self.smallest_with(first, p)
        } else {
            self.root_from(first, p)
        }
    }

    /// The root of the truncation's distribution function at `p`, by Newton's steps from
    /// `first` held inside a bracket; the lower tail is matched for `p` up to one half and the
    /// upper tail beyond, so that neither end loses its digits.
    fn root_from(&self, first: f64, p: f64) -> f64 {
        let by_upper = p > 0.5;
        let target = if by_upper { 1.0 - p } else { p };
        let tolerance = 4.0 * f64::EPSILON * target;
        // Rising in x on either side: below zero left of the root, above it to the right.
        let residual = |x: f64| {
            let at = cdf(self.inner, x);
            if by_upper {
                target - self.upper_at(x, at)
            } else {
                self.lower_at(x, at) - target
            }
        };
        let (mut low, mut high) = (self.lower, self.upper);
        let mut x = if first.is_finite() {
            first.clamp(low, high)
        } else if low.is_finite() {
            low
        } else {
            high
        };
        // The point whose probability stands nearest the target so far, and how many steps
        // have passed without a nearer one: the function is computed, so its last digits
        // waver, and a search that no longer gains has reached them.
        let (mut best, mut nearest, mut idle) = (x, f64::INFINITY, 0);
        let mut stride = 0.0;
        for _ in 0..ROOT_STEPS {
            let r = residual(x);
            if r.is_nan() {
                return best;
            }
            if r.abs() < nearest {
                (best, nearest, idle) = (x, r.abs(), 0);
            } else {
                idle += 1;
            }
            if nearest <= tolerance || idle >= IDLE_STEPS {
                return best;
            }
            if r < 0.0 {
                low = x;
            } else {
                high = x;
            }
            let mut next = x - r * self.mass / pdf(self.inner, x);
            if !(next > low && next < high) {
                next = if low.is_finite() && high.is_finite() {
                    low + 0.5 * (high - low)
                } else {
                    // No point yet on the far side of the root: step out, twice as far each time.
                    stride = if stride == 0.0 {
                        x.abs().max(1.0)
                    } else {
                        2.0 * stride
                    };
                    if high.is_finite() {
                        x - stride
                    } else {
                        x + stride
                    }
                };
                if !(next > low && next < high) {
                    return best;
                }
            }
            x = next;
        }
        best
    }

    /// The smallest whole number of the interval whose probability at or below reaches `p`,
    /// searched from `first`.
    fn smallest_with(&self, first: f64, p: f64) -> f64 {
        let reaches = |k: f64| reaches(self.lower_at(k, cdf(self.inner, k)), p);
        let (bottom, top) = (self.lower, self.upper);
        if bottom > top {
            // An interval with no whole number has no quantile; `dist.truncated` refuses it.
            return f64::NAN;
        }
        let start = if first.is_finite() {
            first.clamp(bottom, top)
        } else {
            bottom
        };
        // A whole number that does not reach p, or one below the interval, and one that does.
        let (mut short, mut enough);
        let mut step = 1.0;
        if reaches(start) {
            enough = start;
            loop {
                if enough <= bottom {
                    return bottom;
                }
                let trial = (enough - step).max(bottom);
                if !reaches(trial) {
                    short = trial;
                    break;
                }
                enough = trial;
                step *= 2.0;
            }
        } else {
            short = start;
            loop {
                if short >= top || step > WHOLE_NUMBERS {
                    return short.min(top);
                }
                let trial = (short + step).min(top);
                if reaches(trial) {
                    enough = trial;
                    break;
                }
                short = trial;
                step *= 2.0;
            }
        }
        while enough - short > 1.0 {
            let middle = short + ((enough - short) / 2.0).floor();
            if reaches(middle) {
                enough = middle;
            } else {
                short = middle;
            }
        }
        enough
    }
}

/// How many steps the search for a truncation's quantile may take.
const ROOT_STEPS: usize = 100;

/// How many steps in a row may bring the search no nearer before it stops.
const IDLE_STEPS: usize = 4;

/// The largest step of the search among whole numbers: every whole number up to here is a
/// double.
const WHOLE_NUMBERS: f64 = 9_007_199_254_740_992.0;

/// P(X ≤ x) and P(X > x), each computed on its own side.
pub fn cdf(d: &Distribution, x: f64) -> Tails {
    let (name, params) = match d {
        Distribution::Family { name, params } => (name, params),
        Distribution::Truncated {
            inner,
            lower,
            upper,
        } => {
            // A count distribution is read at the whole number at or below x, and against the
            // first and the last whole number kept.
            let (x, lower, upper) = if is_discrete(inner) {
                let (bottom, top) = whole_bounds(*lower, *upper);
                (floor_whole(x), bottom, top)
            } else {
                (x, *lower, *upper)
            };
            if x < lower {
                return Tails {
                    lower: 0.0,
                    upper: 1.0,
                };
            }
            if x >= upper {
                return Tails {
                    lower: 1.0,
                    upper: 0.0,
                };
            }
            let cut = Cut::new(inner, lower, upper);
            let at = cdf(inner, x);
            return Tails {
                lower: cut.lower_at(x, at),
                upper: cut.upper_at(x, at),
            };
        }
        Distribution::Mixture { parts } => {
            let mut lower = 0.0;
            let mut upper = 0.0;
            for (d, p) in parts {
                let tails = cdf(d, x);
                lower += p * tails.lower;
                upper += p * tails.upper;
            }
            return Tails { lower, upper };
        }
    };
    let exact = |lower: f64| Tails {
        lower,
        upper: 1.0 - lower,
    };
    match *name {
        "normal" => {
            let (mean, sd) = (param(params, "mean"), param(params, "sd"));
            special::normal_tails((x - mean) / sd)
        }
        "lognormal" => {
            if x <= 0.0 {
                return exact(0.0);
            }
            let (meanlog, sdlog) = (param(params, "meanlog"), param(params, "sdlog"));
            special::normal_tails((maths::log(x) - meanlog) / sdlog)
        }
        "uniform" => {
            let (min, max) = (param(params, "min"), param(params, "max"));
            if x <= min {
                exact(0.0)
            } else if x >= max {
                exact(1.0)
            } else {
                let lower = (x - min) / (max - min);
                Tails {
                    lower,
                    upper: (max - x) / (max - min),
                }
            }
        }
        "exponential" => {
            let rate = param(params, "rate");
            if x <= 0.0 {
                exact(0.0)
            } else {
                Tails {
                    lower: -maths::expm1(-rate * x),
                    upper: maths::exp(-rate * x),
                }
            }
        }
        "t" => t_tails(param(params, "df"), x),
        "tukey" => tukey::tails(x, param(params, "groups"), param(params, "df")),
        "chi2" => {
            if x <= 0.0 {
                exact(0.0)
            } else {
                special::incomplete_gamma(param(params, "df") / 2.0, x / 2.0)
            }
        }
        "f" => {
            let (d1, d2) = (param(params, "df1"), param(params, "df2"));
            if x <= 0.0 {
                exact(0.0)
            } else if x.is_infinite() {
                exact(1.0)
            } else {
                // I_w(d1/2, d2/2) at w = d1 x / (d1 x + d2), with 1 - w and the deviation from
                // the mean given beside it.
                let scaled = d1 * x;
                if let Some((w, v, deviation)) = f_arguments(d1, d2, x) {
                    special::incomplete_beta_at(d1 / 2.0, d2 / 2.0, w, v, deviation)
                } else if scaled <= d2 {
                    special::incomplete_beta(d1 / 2.0, d2 / 2.0, scaled / (scaled + d2))
                } else {
                    let mirrored = special::incomplete_beta(d2 / 2.0, d1 / 2.0, d2 / (scaled + d2));
                    Tails {
                        lower: mirrored.upper,
                        upper: mirrored.lower,
                    }
                }
            }
        }
        "gamma" => {
            let (shape, rate) = (param(params, "shape"), param(params, "rate"));
            if x <= 0.0 {
                exact(0.0)
            } else {
                special::incomplete_gamma(shape, rate * x)
            }
        }
        "beta" => {
            let (a, b) = (param(params, "a"), param(params, "b"));
            if x <= 0.0 {
                exact(0.0)
            } else if x >= 1.0 {
                exact(1.0)
            } else {
                special::incomplete_beta(a, b, x)
            }
        }
        "weibull" => {
            let (shape, scale) = (param(params, "shape"), param(params, "scale"));
            if x <= 0.0 {
                exact(0.0)
            } else {
                // 1 − e^(−t) and e^(−t) with t = (x/λ)^k, each computed directly.
                let t = zeff_numeric::pow(x / scale, shape);
                Tails {
                    lower: -maths::expm1(-t),
                    upper: maths::exp(-t),
                }
            }
        }
        "logistic" => {
            let (location, scale) = (param(params, "location"), param(params, "scale"));
            // 1 / (1 + e^(−z)) and its complement, each from the exponential that is at most
            // one, so that the small tail is a quotient and never one minus the large tail.
            let z = (x - location) / scale;
            let e = maths::exp(-z.abs());
            let (small, large) = (e / (1.0 + e), 1.0 / (1.0 + e));
            if z >= 0.0 {
                Tails {
                    lower: large,
                    upper: small,
                }
            } else {
                Tails {
                    lower: small,
                    upper: large,
                }
            }
        }
        "hypergeometric" => {
            let (successes, failures, draws) = hypergeometric_params(params);
            let (first, last) = hypergeometric_support(successes, failures, draws);
            let k = floor_whole(x);
            if k < first {
                exact(0.0)
            } else if k >= last {
                exact(1.0)
            } else {
                hypergeometric_tails(k, successes, failures, draws)
            }
        }
        "binomial" => {
            let (n, p) = (param(params, "n"), param(params, "p"));
            let k = floor_whole(x);
            if k < 0.0 {
                exact(0.0)
            } else if k >= n {
                exact(1.0)
            } else {
                // P(X ≤ k) = I_{1−p}(n − k, k + 1) = 1 − I_p(k + 1, n − k), both tails on their
                // own side: the second form reads p as it was given, not a rounded 1 − p.
                let mirrored = special::incomplete_beta(k + 1.0, n - k, p);
                Tails {
                    lower: mirrored.upper,
                    upper: mirrored.lower,
                }
            }
        }
        "poisson" => {
            let lambda = param(params, "lambda");
            let k = floor_whole(x);
            if k < 0.0 {
                exact(0.0)
            } else {
                // P(X ≤ k) = Q(k + 1, λ).
                let tails = special::incomplete_gamma(k + 1.0, lambda);
                Tails {
                    lower: tails.upper,
                    upper: tails.lower,
                }
            }
        }
        "negbinomial" => {
            let negbinomial = NegBinomial::of(params);
            let k = floor_whole(x);
            if k < 0.0 {
                exact(0.0)
            } else if negbinomial.q == 0.0 {
                exact(1.0)
            } else {
                // P(X ≤ k) = I_p(size, k + 1).
                let NegBinomial { size, p, q, .. } = negbinomial;
                special::incomplete_beta_at(size, k + 1.0, p, q, negbinomial.deviation(k + 1.0))
            }
        }
        _ => Tails {
            lower: f64::NAN,
            upper: f64::NAN,
        },
    }
}

/// The smallest x with P(X ≤ x) ≥ p, for p in [0, 1].
pub fn quantile(d: &Distribution, p: f64) -> f64 {
    let (name, params) = match d {
        Distribution::Family { name, params } => (name, params),
        Distribution::Truncated {
            inner,
            lower,
            upper,
        } => {
            if is_discrete(inner) {
                // Every answer is a whole number between the first and the last kept; the
                // bounds as written need not be whole, and are not answers themselves.
                let (bottom, top) = whole_bounds(*lower, *upper);
                if p <= 0.0 {
                    // The first number kept, or the inner distribution's own first where that
                    // is higher (a truncation of a truncation).
                    return quantile(inner, 0.0).max(bottom).min(top);
                }
                if p >= 1.0 {
                    return quantile(inner, 1.0).min(top);
                }
                return Cut::new(inner, bottom, top).quantile(p);
            }
            if p <= 0.0 {
                return *lower;
            }
            if p >= 1.0 {
                return *upper;
            }
            return Cut::new(inner, *lower, *upper)
                .quantile(p)
                .clamp(*lower, *upper);
        }
        Distribution::Mixture { parts } => return mixture_quantile(parts, p),
    };
    match *name {
        "normal" => {
            let (mean, sd) = (param(params, "mean"), param(params, "sd"));
            mean + sd * special::normal_quantile(p, false)
        }
        "lognormal" => {
            let (meanlog, sdlog) = (param(params, "meanlog"), param(params, "sdlog"));
            maths::exp(meanlog + sdlog * special::normal_quantile(p, false))
        }
        "uniform" => {
            let (min, max) = (param(params, "min"), param(params, "max"));
            min + p * (max - min)
        }
        "exponential" => -maths::log1p(-p) / param(params, "rate"),
        "t" => t_quantile(param(params, "df"), p),
        "tukey" => tukey::quantile(p, false, param(params, "groups"), param(params, "df")),
        "chi2" => 2.0 * special::incomplete_gamma_inverse(param(params, "df") / 2.0, p, false),
        "f" => {
            let (d1, d2) = (param(params, "df1"), param(params, "df2"));
            // x = (d2 / d1) · w / (1 − w) with I_w(d1/2, d2/2) = p; for p past one half, 1 − w
            // comes from the mirrored inverse so that it keeps its digits.
            if p <= 0.5 {
                let w = special::incomplete_beta_inverse(d1 / 2.0, d2 / 2.0, p, false);
                d2 / d1 * w / (1.0 - w)
            } else {
                let y = special::incomplete_beta_inverse(d2 / 2.0, d1 / 2.0, 1.0 - p, false);
                d2 / d1 * (1.0 - y) / y
            }
        }
        "gamma" => {
            let (shape, rate) = (param(params, "shape"), param(params, "rate"));
            special::incomplete_gamma_inverse(shape, p, false) / rate
        }
        "beta" => {
            special::incomplete_beta_inverse(param(params, "a"), param(params, "b"), p, false)
        }
        "weibull" => {
            let (shape, scale) = (param(params, "shape"), param(params, "scale"));
            // λ (−log(1 − p))^(1/k).
            scale * zeff_numeric::pow(-maths::log1p(-p), 1.0 / shape)
        }
        "logistic" => {
            let (location, scale) = (param(params, "location"), param(params, "scale"));
            // The log-odds of p. Near one half the odds are near one and their logarithm would
            // lose its leading digits; there the odds less one, (2p − 1) / (1 − p), is formed
            // from a difference that is exact, and its `log1p` taken.
            let log_odds = if (0.25..=0.75).contains(&p) {
                maths::log1p((2.0 * p - 1.0) / (1.0 - p))
            } else {
                maths::log(p / (1.0 - p))
            };
            location + scale * log_odds
        }
        "hypergeometric" => {
            let (successes, failures, draws) = hypergeometric_params(params);
            let (first, last) = hypergeometric_support(successes, failures, draws);
            if p <= 0.0 {
                return first;
            }
            if p >= 1.0 {
                return last;
            }
            let population = successes + failures;
            let mean = draws * successes / population;
            let sd = if population > 1.0 {
                (mean * (failures / population) * ((population - draws) / (population - 1.0)))
                    .sqrt()
            } else {
                0.0
            };
            let start = mean + sd * special::normal_quantile(p.max(1e-300), false);
            // A symmetric distribution has its distribution function at exactly one half at a
            // whole number, and a computed one half may fall a rounding short of it: the
            // search allows for that, as for every count distribution ([`reaches`]).
            discrete_quantile(d, p, start.clamp(first, last), last)
        }
        "binomial" => {
            let (n, q) = (param(params, "n"), param(params, "p"));
            let mean = n * q;
            let sd = (n * q * (1.0 - q)).sqrt();
            let start = mean + sd * special::normal_quantile(p.clamp(1e-300, 1.0 - 1e-16), false);
            discrete_quantile(d, p, start, n)
        }
        "poisson" => {
            let lambda = param(params, "lambda");
            if p >= 1.0 {
                return f64::INFINITY;
            }
            let start = lambda + lambda.sqrt() * special::normal_quantile(p.max(1e-300), false);
            discrete_quantile(d, p, start, f64::INFINITY)
        }
        "negbinomial" => {
            let negbinomial = NegBinomial::of(params);
            if p >= 1.0 {
                return if negbinomial.q == 0.0 {
                    0.0
                } else {
                    f64::INFINITY
                };
            }
            let mean = negbinomial
                .mean
                .unwrap_or(negbinomial.size * negbinomial.q / negbinomial.p);
            let sd = (mean / negbinomial.p).sqrt();
            let start = mean + sd * special::normal_quantile(p.max(1e-300), false);
            discrete_quantile(d, p, start, f64::INFINITY)
        }
        _ => f64::NAN,
    }
}

/// The smallest x with the mixed distribution function at or above p: bracketed by the
/// components' own quantiles, then halved until the bracket closes, which lands on a jump when the
/// components are discrete.
fn mixture_quantile(parts: &[(Distribution, f64)], p: f64) -> f64 {
    if p <= 0.0 || p >= 1.0 {
        let ends = parts.iter().map(|(d, _)| quantile(d, p));
        return if p <= 0.0 {
            ends.fold(f64::INFINITY, f64::min)
        } else {
            ends.fold(f64::NEG_INFINITY, f64::max)
        };
    }
    let mixed = Distribution::Mixture {
        parts: parts.to_vec(),
    };
    // A mixture of count distributions has jumps, and its quantile allows for the rounding
    // of the distribution function at them, as theirs do ([`reaches`]).
    let counts = all_discrete(parts);
    let f = |x: f64| {
        let value = cdf(&mixed, x).lower;
        if counts {
            reaches(value, p)
        } else {
            value >= p
        }
    };
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for (d, _) in parts {
        let q = quantile(d, p);
        lo = lo.min(q);
        hi = hi.max(q);
    }
    if lo == hi {
        return lo;
    }
    // Widen the bracket where a component's quantile does not bound the mixture's.
    while lo.is_finite() && f(lo) {
        lo -= (hi - lo).max(1.0);
    }
    while hi.is_finite() && !f(hi) {
        hi += (hi - lo).max(1.0);
    }
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if mid <= lo || mid >= hi {
            break;
        }
        if f(mid) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    if counts { hi.ceil() } else { hi }
}

fn all_discrete(parts: &[(Distribution, f64)]) -> bool {
    parts.iter().all(|(d, _)| is_discrete(d))
}

/// One draw from the stream: the inverse CDF at a uniform shifted by half a grid step, so that a
/// draw never meets the quantile's endpoints; a mixture spends one uniform choosing the component
/// and one drawing from it (Engine and Project Specification, section 8.3, point 3).
pub fn draw(d: &Distribution, stream: &mut Stream) -> f64 {
    const HALF_STEP: f64 = 5.551_115_123_125_783e-17;
    match d {
        Distribution::Mixture { parts } => {
            let choice = stream.uniform();
            let mut cumulative = 0.0;
            for (component, p) in parts {
                cumulative += p;
                if choice < cumulative {
                    return draw(component, stream);
                }
            }
            // Rounding at the top: the last component.
            draw(&parts[parts.len() - 1].0, stream)
        }
        _ => quantile(d, stream.uniform() + HALF_STEP),
    }
}
