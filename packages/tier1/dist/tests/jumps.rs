//! The quantile of a count distribution at a jump of its distribution function (release
//! 0.11.0, step 64c; open decision #418, A1). The quantile is the smallest whole number whose
//! distribution function reaches p. Where p is the function's own value at a whole number
//! the computed function may stand a few roundings short of it, and the quantile came out
//! one too high: `dist.binomial(n: 1, p: 0.5).quantile(0.5)` gave 1. The search now takes
//! the function to reach p within about a thousand roundings of the smaller of p and 1 − p.
//!
//! Here: every jump of the small distributions whose probabilities a Float holds exactly,
//! with p taken in whole-number arithmetic; R's quantiles at jumps and beside them for the
//! four families (`tests/reference/r/jumps.json`); the quantile of the distribution function
//! at k is k, at any size; and a truncation and a mixture of counts at their jumps.

use serde_json::Value as Json;
use zeff_core::value::Distribution;
use zeff_dist::families;
use zeff_numeric::random::Stream;
use zeff_testkit::{root, run};

const REFERENCE: &str = "r/jumps.json";

fn family(name: &'static str, params: Vec<(&'static str, f64)>) -> Distribution {
    Distribution::Family { name, params }
}

fn binomial(n: f64, p: f64) -> Distribution {
    family("binomial", vec![("n", n), ("p", p)])
}

/// The allowance of the quantile, restated: so many roundings of the smaller tail.
fn allowance(p: f64, roundings: f64) -> f64 {
    roundings * f64::EPSILON * p.min(1.0 - p)
}

/// A distribution whose every cumulative probability is a whole number over a power of two
/// small enough for a Float to hold exactly: what it is, and those numerators with the power.
struct Exact {
    what: String,
    d: Distribution,
    /// The numerator of P(X ≤ k) for k = 0, 1, …
    sums: Vec<u128>,
    /// The denominator is 2 to this power.
    power: u32,
}

impl Exact {
    /// P(X ≤ k), exact: the numerator is below 2^53 and the division is by a power of two.
    fn at(&self, k: usize) -> f64 {
        let numerator = self.sums[k];
        assert!(numerator < 1u128 << 53, "{}", self.what);
        numerator as f64 / 2f64.powi(self.power as i32)
    }
}

fn choose(n: u128, k: u128) -> u128 {
    (0..k).fold(1u128, |c, i| c * (n - i) / (i + 1))
}

/// The binomial distributions with p of one half, one quarter and three quarters, and the
/// negative binomial ones with p of one half and one quarter, as far as every cumulative
/// probability is exact.
fn exact_distributions() -> Vec<Exact> {
    let mut all = Vec::new();
    // p = a / 2^s: the probability of k successes in n is C(n, k) a^k (2^s − a)^(n − k) / 2^(s n).
    for (p, a, s, most) in [
        (0.5, 1u128, 1u32, 52u128),
        (0.25, 1, 2, 26),
        (0.75, 3, 2, 26),
    ] {
        for n in 1..=most {
            let b = (1u128 << s) - a;
            let mut sums = Vec::new();
            let mut run = 0u128;
            for k in 0..=n {
                run += choose(n, k) * a.pow(k as u32) * b.pow((n - k) as u32);
                sums.push(run);
            }
            all.push(Exact {
                what: format!("binomial(n: {n}, p: {p})"),
                d: binomial(n as f64, p),
                sums,
                power: s * n as u32,
            });
        }
    }
    // The count of failures before the r-th success: C(k + r − 1, k) a^r (2^s − a)^k / 2^(s (r + k)).
    for (p, a, s, most) in [(0.5, 1u128, 1u32, 50u32), (0.25, 1, 2, 25)] {
        for r in 1..=8u128 {
            let last = (most - r as u32) as u128;
            let b = (1u128 << s) - a;
            // Over one denominator, 2^(s (r + last)).
            let mut sums = Vec::new();
            let mut run = 0u128;
            for k in 0..=last {
                run += choose(k + r - 1, k) * b.pow(k as u32) * (1u128 << (s * (last - k) as u32));
                sums.push(run);
            }
            all.push(Exact {
                what: format!("negbinomial(size: {r}, p: {p})"),
                d: family(
                    "negbinomial",
                    vec![("size", r as f64), ("p", p), ("mu", f64::NAN)],
                ),
                sums,
                power: s * (r + last) as u32,
            });
        }
    }
    all
}

/// The definition's value in exact arithmetic: the first count whose exact probability at or
/// below is at least `p`, `None` past the counts listed.
fn defined(exact: &Exact, p: f64) -> Option<usize> {
    (0..exact.sums.len()).find(|&k| exact.at(k) >= p)
}

#[test]
fn every_exact_jump_gives_the_definitions_value() {
    let mut jumps = 0;
    let mut beside = 0;
    for exact in exact_distributions() {
        for k in 0..exact.sums.len() {
            let p = exact.at(k);
            if p >= 1.0 {
                continue;
            }
            // At the jump itself, the count.
            let got = families::quantile(&exact.d, p);
            assert_eq!(got, k as f64, "{} at its jump {k}, p = {p:e}", exact.what);
            jumps += 1;
            // Beside it, by four times the allowance and more: the definition's value again,
            // the next count above and this one below.
            for q in [p + allowance(p, 4096.0), p - allowance(p, 4096.0)] {
                let Some(want) = defined(&exact, q) else {
                    continue;
                };
                if q == p || q <= 0.0 || q >= 1.0 {
                    continue;
                }
                let got = families::quantile(&exact.d, q);
                assert_eq!(
                    got, want as f64,
                    "{} beside its jump {k}, p = {q:e}",
                    exact.what
                );
                if want != k {
                    beside += 1;
                }
            }
        }
    }
    // 52 + 26 + 26 binomial distributions and 16 negative binomial ones.
    assert_eq!(jumps, 2_624, "jumps");
    // The next count above a jump, wherever the step beside it is one a Float can show.
    assert_eq!(
        beside, 2_081,
        "answers beside a jump that are another count"
    );
}

/// Fair coins beyond 52, whose jumps no Float holds: p is the Float nearest the jump, and
/// whole-number arithmetic says on which side of the jump it lies. At the jump or below it,
/// the count is the definition's value and must be the answer. Above it, by less than a
/// Float can show beside the jump, the definition gives the next count and the count itself
/// is allowed, since that p is also what `cdf` gives there.
#[test]
fn the_float_nearest_a_jump_that_no_float_holds() {
    let (mut at_or_below, mut above, mut upper_side) = (0, 0, 0);
    for n in 53..=100u128 {
        let d = binomial(n as f64, 0.5);
        let scale = 2f64.powi(n as i32);
        let mut run = 0u128;
        for k in 0..n {
            run += choose(n, k);
            // The nearest Float: a whole number to a Float rounds to nearest, and the
            // division by a power of two is exact.
            let p = run as f64 / scale;
            if p >= 1.0 {
                continue;
            }
            // p as a whole number over 2^n, exactly: a Float times a power of two.
            let numerator = (p * scale) as u128;
            assert_eq!(numerator as f64, p * scale);
            let got = families::quantile(&d, p);
            if numerator <= run {
                assert_eq!(
                    got, k as f64,
                    "n = {n} at {k}, p = {p:e} at the jump or below it"
                );
                at_or_below += 1;
                if p > 0.5 {
                    upper_side += 1;
                }
            } else {
                assert!(
                    got == k as f64 || got == (k + 1) as f64,
                    "n = {n} at {k}, p = {p:e} above the jump: {got}"
                );
                above += 1;
            }
        }
    }
    assert!(
        at_or_below > 2_000 && above > 1_000,
        "{at_or_below}, {above}"
    );
    assert!(upper_side > 800, "{upper_side} beside one");
}

/// Jumps where 64 roundings, R's allowance, are too few: the computed distribution function
/// stands between 115 and 220 roundings short of the jump. Each p is the Float nearest the
/// jump and lies at it or below it, as worked out in exact rational arithmetic, so the
/// count is the definition's value beyond doubt.
#[test]
fn jumps_where_sixty_four_roundings_are_too_few() {
    let hypergeometric = family(
        "hypergeometric",
        vec![("successes", 100.0), ("failures", 100.0), ("draws", 100.0)],
    );
    for (d, k, bits) in [
        (binomial(36.0, 0.99), 1.0, 0x31b8_9acf_4e21_8c2b_u64),
        (binomial(41.0, 0.99), 7.0, 0x3355_981d_c6dc_5108),
        (binomial(43.0, 0.99), 7.0, 0x3289_5a54_ae6b_df24),
        (binomial(46.0, 0.99), 11.0, 0x337e_ce3b_6bb2_5d1d),
        (hypergeometric.clone(), 22.0, 0x3cc7_2bca_3aa0_1bb8),
        (hypergeometric, 33.0, 0x3eb4_e3a0_0f14_89d6),
    ] {
        let p = f64::from_bits(bits);
        let short = (p - families::cdf(&d, k).lower) / (f64::EPSILON * p);
        assert!(
            short > 64.0 && short < 512.0,
            "{d:?} at {k}: {short} roundings short"
        );
        assert_eq!(families::quantile(&d, p), k, "{d:?} at {k}, p = {p:e}");
    }
}

/// The two of the checklist, and their kin in the other families, through a script.
#[test]
fn the_jumps_a_script_meets() {
    let outcome = run("print(dist.binomial(n: 1, p: 0.5).quantile(0.5))\n\
         print(dist.binomial(n: 10, p: 0.5).quantile(0.376953125))\n\
         print(dist.binomial(n: 10, p: 0.5).quantile(0.3769532))\n\
         print(dist.negbinomial(size: 3, p: 0.5).quantile(0.5))\n\
         print(dist.hypergeometric(successes: 10, failures: 10, draws: 10).quantile(0.5))\n\
         let d = dist.poisson(lambda: 2)\n\
         print(d.quantile(d.cdf(3)))\n");
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert_eq!(outcome.output.stdout, "0\n4\n5\n2\n5\n3\n");
    for (what, got) in [
        ("a fair coin at one half", "0"),
        ("ten fair coins at 386/1024", "4"),
    ] {
        zeff_validation::check("dist.binomial", REFERENCE, "edge cases").edge(what, got);
    }
}

#[test]
fn rs_quantiles_at_jumps_and_beside_them() {
    let text = std::fs::read_to_string(root().join("tests/reference/r/jumps.json")).unwrap();
    let reference: Json = serde_json::from_str(&text).unwrap();
    let cases = reference["cases"].as_array().unwrap();
    assert!(cases.len() >= 200, "{} cases", cases.len());
    let mut script = String::new();
    for case in cases {
        let params: Vec<String> = case["params"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(name, value)| format!("{name}: {}", value.as_str().unwrap()))
            .collect();
        let call = format!(
            "dist.{}({})",
            case["family"].as_str().unwrap(),
            params.join(", ")
        );
        for p in ["p", "above", "below"] {
            script.push_str(&format!(
                "print({call}.quantile({}))\n",
                case[p].as_str().unwrap()
            ));
        }
    }
    let outcome = run(&script);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let printed: Vec<f64> = outcome
        .output
        .stdout
        .lines()
        .map(|line| line.parse().unwrap())
        .collect();
    assert_eq!(printed.len(), 3 * cases.len());
    let mut families_seen = std::collections::BTreeSet::new();
    for (case, got) in cases.iter().zip(printed.chunks(3)) {
        let name = case["family"].as_str().unwrap();
        families_seen.insert(name.to_string());
        for (at, field) in ["at_p", "at_above", "at_below"].into_iter().enumerate() {
            let want = case[field].as_f64().unwrap();
            let what = format!(
                "{} {} at {field} of k = {}",
                name, case["params"], case["k"]
            );
            assert_eq!(got[at], want, "{what}");
            zeff_validation::check(&format!("dist.{name}"), REFERENCE, "jumps")
                .close(&what, got[at], want, 0.0, 0.0);
            zeff_validation::check(
                "quantile of values",
                REFERENCE,
                &format!("dist.{name}, jumps"),
            )
            .close(&what, got[at], want, 0.0, 0.0);
        }
    }
    assert_eq!(families_seen.len(), 4);
}

fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

/// Whatever the distribution and the count: the quantile of the distribution function at k
/// is k, wherever k has a probability that the function shows, and is never above k.
#[test]
fn the_quantile_of_the_distribution_function_at_a_count_is_the_count() {
    let mut stream = Stream::new(20_261_224, 1, 0);
    let cases = property_cases(4_000);
    let (mut tried, mut clear) = (0, 0);
    for case in 0..cases {
        let z = 12.0 * stream.uniform() - 6.0;
        let p = 1.0 / (1.0 + 10f64.powf(8.0 * stream.uniform() - 4.0));
        let (d, mean, sd, last) = match case % 4 {
            0 => {
                let n = 10f64.powf(9.0 * stream.uniform()).round().max(1.0);
                (binomial(n, p), n * p, (n * p * (1.0 - p)).sqrt(), n)
            }
            1 => {
                let lambda = 10f64.powf(10.0 * stream.uniform() - 2.0);
                (
                    family("poisson", vec![("lambda", lambda)]),
                    lambda,
                    lambda.sqrt(),
                    f64::INFINITY,
                )
            }
            2 => {
                let size = 10f64.powf(7.0 * stream.uniform() - 1.0);
                let mean = size * (1.0 - p) / p;
                (
                    family(
                        "negbinomial",
                        vec![("size", size), ("p", p), ("mu", f64::NAN)],
                    ),
                    mean,
                    (mean / p).sqrt(),
                    f64::INFINITY,
                )
            }
            _ => {
                let successes = 10f64.powf(6.0 * stream.uniform()).round();
                let failures = 10f64.powf(6.0 * stream.uniform()).round();
                let population = successes + failures;
                let draws = (population * stream.uniform()).round().max(1.0);
                let mean = draws * successes / population;
                let sd = (mean
                    * (failures / population)
                    * ((population - draws) / (population - 1.0).max(1.0)))
                .sqrt();
                (
                    family(
                        "hypergeometric",
                        vec![
                            ("successes", successes),
                            ("failures", failures),
                            ("draws", draws),
                        ],
                    ),
                    mean,
                    sd,
                    draws.min(successes),
                )
            }
        };
        let first = families::quantile(&d, 0.0);
        let k = (mean + z * sd.max(0.5))
            .round()
            .clamp(first, last.min(1e15));
        let at = families::cdf(&d, k);
        let q = at.lower;
        if q.is_nan() || q <= 0.0 || q >= 1.0 {
            continue;
        }
        tried += 1;
        let got = families::quantile(&d, q);
        assert!(got <= k, "{d:?}: the quantile of F({k}) = {q:e} is {got}");
        // The count below stands clear of the jump: then k itself is the answer.
        if k > first {
            let below = families::cdf(&d, k - 1.0).lower;
            if below < q - allowance(q, 4096.0) {
                clear += 1;
                assert_eq!(got, k, "{d:?}: the quantile of F({k}) = {q:e}");
            }
        } else {
            clear += 1;
            assert_eq!(
                got, k,
                "{d:?}: the quantile of F({k}) = {q:e}, the first count"
            );
        }
    }
    assert!(tried * 10 > cases * 6, "{tried} of {cases} tried");
    assert!(
        clear * 10 > tried * 9,
        "{clear} of {tried} with a clear step"
    );
}

/// A truncation and a mixture of counts have jumps too, and the same allowance.
#[test]
fn a_truncation_and_a_mixture_of_counts_at_their_jumps() {
    // Three fair coins kept at one or two heads: each has probability one half.
    let kept = Distribution::Truncated {
        inner: Box::new(binomial(3.0, 0.5)),
        lower: 1.0,
        upper: 2.0,
    };
    assert_eq!(families::quantile(&kept, 0.5), 1.0);
    assert_eq!(families::quantile(&kept, 0.5 + 1e-9), 2.0);
    // Every truncation of a fair binomial that cuts off an end or both, at every count kept.
    // The share at or below a count is one whole number over another, and p is the Float
    // nearest it, which may lie a rounding above the share: the count is the answer still.
    let mut jumps = 0;
    for n in 2..=20u128 {
        for (bottom, top) in [(1, n - 1), (0, n - 1), (1, n)] {
            let total: u128 = (bottom..=top).map(|k| choose(n, k)).sum();
            let d = Distribution::Truncated {
                inner: Box::new(binomial(n as f64, 0.5)),
                lower: bottom as f64,
                upper: top as f64,
            };
            let mut run = 0u128;
            for k in bottom..top {
                run += choose(n, k);
                let p = run as f64 / total as f64;
                assert_eq!(
                    families::quantile(&d, p),
                    k as f64,
                    "n = {n}, {bottom} to {top}, at {k}"
                );
                jumps += 1;
            }
        }
    }
    assert_eq!(jumps, 551);
    // One fair coin or two, by the toss of a third: P(X ≤ 0) = 3/8 and P(X ≤ 1) = 7/8.
    let mixed = Distribution::Mixture {
        parts: vec![(binomial(1.0, 0.5), 0.5), (binomial(2.0, 0.5), 0.5)],
    };
    assert_eq!(families::quantile(&mixed, 0.375), 0.0);
    assert_eq!(families::quantile(&mixed, 0.875), 1.0);
    assert_eq!(families::quantile(&mixed, 0.375 + 1e-9), 1.0);
    // Mixtures of two fair binomials of every pair of sizes to 12, at every jump: the
    // probabilities are whole numbers over 2^(the larger size + 1).
    let mut mixed_jumps = 0;
    for a in 1..=12u128 {
        for b in (a + 1)..=12u128 {
            let d = Distribution::Mixture {
                parts: vec![
                    (binomial(a as f64, 0.5), 0.5),
                    (binomial(b as f64, 0.5), 0.5),
                ],
            };
            let mut run = 0u128;
            for k in 0..b {
                let of_a = if k <= a { choose(a, k) << (b - a) } else { 0 };
                run += of_a + choose(b, k);
                let p = run as f64 / (1u128 << (b + 1)) as f64;
                assert_eq!(
                    families::quantile(&d, p),
                    k as f64,
                    "sizes {a} and {b}, at {k}"
                );
                mixed_jumps += 1;
            }
        }
    }
    assert_eq!(mixed_jumps, 572);
}
