//! A truncation near its bounds (release 0.8.0, step 20i): the probability between a bound and a
//! near point taken without the subtraction that loses its digits, and the quantile inverted on
//! the same form. The reference is the `near_bound` list of `tests/reference/r/distributions.json`
//! (the series of the integral of the density, and the exponential's closed forms); the property
//! is that the distribution function and the quantile undo each other from deep in one tail to
//! deep in the other.

use serde_json::Value as Json;
use zeff_core::value::Distribution;
use zeff_dist::families;
use zeff_numeric::random::Stream;
use zeff_testkit::root;

fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

fn number(json: &Json) -> f64 {
    match json.as_str().unwrap() {
        "Inf" => f64::INFINITY,
        "-Inf" => f64::NEG_INFINITY,
        other => other.parse().unwrap(),
    }
}

fn family(name: &'static str, params: Vec<(&'static str, f64)>) -> Distribution {
    Distribution::Family { name, params }
}

fn truncated(inner: Distribution, lower: f64, upper: f64) -> Distribution {
    Distribution::Truncated {
        inner: Box::new(inner),
        lower,
        upper,
    }
}

fn standard_normal() -> Distribution {
    family("normal", vec![("mean", 0.0), ("sd", 1.0)])
}

/// The inner family of a reference case.
fn inner_of(case: &Json) -> Distribution {
    let param = |name: &str| number(&case["params"][name]);
    match case["inner"].as_str().unwrap() {
        "normal" => family("normal", vec![("mean", param("mean")), ("sd", param("sd"))]),
        "exponential" => family("exponential", vec![("rate", param("rate"))]),
        "t" => family("t", vec![("df", param("df"))]),
        other => panic!("no inner family `{other}` in this test"),
    }
}

fn relative(got: f64, want: f64) -> f64 {
    if got == want {
        0.0
    } else {
        ((got - want) / want).abs()
    }
}

/// The reference is written with fifteen significant digits, so half a unit of the fifteenth is
/// its own rounding; the engine is held to 1e-13 beyond that.
const HELD_TO: f64 = 1e-13;

/// The two entries a comparison of a truncation has in the validation record, since it is
/// evidence for two functions: `dist.truncated`, on the case (the inner family and the
/// interval), and the function that reads it (`cdf` or `quantile of values`), on truncations.
fn records(case: &str, reader: &str) -> [zeff_validation::Check; 2] {
    let reference = "r/distributions.json";
    [
        zeff_validation::check("dist.truncated", reference, case),
        zeff_validation::check(reader, reference, "truncated"),
    ]
}

/// Enters an edge case, which the test has just asserted, in the validation record under each
/// of the functions it concerns.
fn edge(functions: &[&str], case: &str, outcome: &str) {
    for function in functions {
        zeff_validation::check(function, "r/distributions.json", "edge cases").edge(case, outcome);
    }
}

#[test]
fn both_tails_and_the_quantile_agree_with_the_series_near_each_bound() {
    let text =
        std::fs::read_to_string(root().join("tests/reference/r/distributions.json")).unwrap();
    let r: Json = serde_json::from_str(&text).unwrap();
    let cases = r["near_bound"].as_array().unwrap();
    assert_eq!(cases.len(), 8);
    let mut misses = Vec::new();
    for case in cases {
        let (lower, upper) = (
            number(&case["bounds"]["lower"]),
            number(&case["bounds"]["upper"]),
        );
        let d = truncated(inner_of(case), lower, upper);
        let name = format!("{} on [{lower}, {upper}]", case["inner"].as_str().unwrap());
        for (i, x) in case["x"].as_array().unwrap().iter().enumerate() {
            let x = number(x);
            let got = families::cdf(&d, x);
            for (side, got, want) in [
                ("lower", got.lower, number(&case["lower"][i])),
                ("upper", got.upper, number(&case["upper"][i])),
            ] {
                if relative(got, want) > HELD_TO {
                    misses.push(format!("{name}: {side} tail at {x:e}: {got:e}, R {want:e}"));
                } else {
                    // Each agreement goes into the validation record with how far it stood
                    // from the reference; a miss is kept for the list below, which names them
                    // all at once.
                    for record in records(&name, "cdf") {
                        record.close(
                            &format!("{name}: {side} tail at {x:e}"),
                            got,
                            want,
                            HELD_TO,
                            0.0,
                        );
                    }
                }
            }
        }
        for (i, p) in case["p"].as_array().unwrap().iter().enumerate() {
            let p = number(p);
            let got = families::quantile(&d, p);
            let want = number(&case["quantile"][i]);
            // The median of an interval even about zero is zero, and R's root is the rounding
            // of its last step: both are held to zero at the scale of the interval.
            let nothing = f64::EPSILON * (upper - lower);
            if lower < 0.0 && upper > 0.0 && want.abs() < nothing {
                if got.abs() >= nothing {
                    misses.push(format!("{name}: quantile at {p:e}: {got:e}, R {want:e}"));
                } else {
                    // No comparison of two figures, each the rounding of a zero: an edge case
                    // of the record.
                    edge(
                        &["dist.truncated", "quantile of values"],
                        &format!("{name}: the median of an interval even about nought"),
                        "0 at the scale of the interval, as R's root is",
                    );
                }
                continue;
            }
            if relative(got, want) > HELD_TO {
                misses.push(format!("{name}: quantile at {p:e}: {got:e}, R {want:e}"));
            } else {
                for record in records(&name, "quantile of values") {
                    record.close(
                        &format!("{name}: quantile at {p:e}"),
                        got,
                        want,
                        HELD_TO,
                        0.0,
                    );
                }
            }
        }
    }
    assert!(misses.is_empty(), "{}", misses.join("\n"));
}

/// The case of the checklist: a standard normal truncated to [0, 2] at 1.196288e-12, where the
/// difference of the two tails gave 1.0000734e-12. The first two terms of the series are exact
/// to far more than sixteen digits there.
#[test]
fn the_case_that_lost_its_digits() {
    let d = truncated(standard_normal(), 0.0, 2.0);
    let x = 1.196288e-12_f64;
    // phi(0) * x / (Phi(2) - 1/2), with R's 0.39894228040143268 and 0.47724986805182079.
    let want = 0.398_942_280_401_432_7 * x / 0.477_249_868_051_820_8;
    let got = families::cdf(&d, x).lower;
    assert!(relative(got, want) < 1e-14, "{got:e} against {want:e}");
    let back = families::quantile(&d, got);
    assert!(relative(back, x) < 1e-14, "{back:e} against {x:e}");
    let at = families::quantile(&d, 1e-12);
    let want = 1e-12 * 0.477_249_868_051_820_8 / 0.398_942_280_401_432_7;
    assert!(relative(at, want) < 1e-14, "{at:e} against {want:e}");
}

/// An interval far out in a tail holds probability, and is a distribution like any other: the
/// difference of the lower tails gave these no probability at all.
#[test]
fn an_interval_far_in_the_upper_tail_holds_its_probability() {
    let normal = truncated(standard_normal(), 9.0, f64::INFINITY);
    let mass = families::truncated_mass(&standard_normal(), 9.0, f64::INFINITY);
    // R: pnorm(9, lower.tail = FALSE) = 1.1285884059538408e-19.
    assert!(
        relative(mass, 1.128_588_405_953_840_8e-19) < 1e-13,
        "{mass:e}"
    );
    // R: qnorm(pnorm(9, lower.tail = FALSE) / 2, lower.tail = FALSE) = 9.0757870654918325.
    let median = families::quantile(&normal, 0.5);
    assert!(relative(median, 9.075_787_065_491_832) < 1e-13, "{median}");

    // A Poisson with mean 3 at 40 and above. R: dpois(40, 3) / ppois(39, 3, lower.tail = FALSE)
    // = 0.92696577094831922, and dpois(41, 3) over the same = 0.067826763727925773.
    let poisson = truncated(
        family("poisson", vec![("lambda", 3.0)]),
        40.0,
        f64::INFINITY,
    );
    assert!(relative(families::pdf(&poisson, 40.0), 0.926_965_770_948_319_2) < 1e-12);
    assert!(relative(families::pdf(&poisson, 41.0), 0.067_826_763_727_925_77) < 1e-12);
    assert!(relative(families::cdf(&poisson, 40.0).lower, 0.926_965_770_948_319_2) < 1e-12);
    assert_eq!(families::quantile(&poisson, 0.5), 40.0);
    assert_eq!(families::quantile(&poisson, 0.93), 41.0);
    assert_eq!(families::quantile(&poisson, 0.999_999), 45.0);
}

/// A discrete truncation's quantile is the smallest whole number whose probability at or below
/// reaches p, so the quantile of a point's own probability is the point.
#[test]
fn a_discrete_quantile_gives_back_the_point_of_its_probability() {
    let cases = [
        (family("poisson", vec![("lambda", 3.0)]), 1.0, 6.0),
        (
            family("poisson", vec![("lambda", 3.0)]),
            40.0,
            f64::INFINITY,
        ),
        (family("poisson", vec![("lambda", 250.0)]), 300.0, 340.0),
        (
            family("binomial", vec![("n", 50.0), ("p", 0.2)]),
            25.0,
            50.0,
        ),
        (
            family("negbinomial", vec![("size", 3.0), ("p", 0.4)]),
            f64::NEG_INFINITY,
            12.0,
        ),
    ];
    for (inner, lower, upper) in cases {
        let d = truncated(inner, lower, upper);
        let from = lower.max(0.0) as i64;
        let to = if upper.is_finite() {
            upper as i64
        } else {
            from + 30
        };
        for k in from..=to {
            let k = k as f64;
            if families::pdf(&d, k) < 1e-300 {
                continue;
            }
            let p = families::cdf(&d, k).lower;
            if p >= 1.0 {
                // The quantile at 1 is the last whole number kept, whatever the point.
                continue;
            }
            let back = families::quantile(&d, p);
            // Two points whose probabilities at or below round to the same double share the first.
            assert!(
                back == k || (back < k && families::cdf(&d, back).lower == p),
                "{d:?}: the quantile of P(X <= {k}) = {p:e} is {back}"
            );
        }
    }
}

/// One of the count distributions with parameters drawn from the stream, and the largest whole
/// number it can give.
fn any_count(stream: &mut Stream) -> (Distribution, f64) {
    let u = |stream: &mut Stream, low: f64, high: f64| low + (high - low) * stream.uniform();
    match (stream.uniform() * 3.0) as usize {
        0 => (
            family("poisson", vec![("lambda", u(stream, 0.2, 30.0))]),
            f64::INFINITY,
        ),
        1 => {
            let n = u(stream, 1.0, 60.0).floor();
            (
                family("binomial", vec![("n", n), ("p", u(stream, 0.05, 0.95))]),
                n,
            )
        }
        _ => (
            family(
                "negbinomial",
                vec![("size", u(stream, 0.5, 20.0)), ("p", u(stream, 0.1, 0.9))],
            ),
            f64::INFINITY,
        ),
    }
}

/// A truncation of a count distribution keeps the whole numbers of its interval, and a bound
/// within 1e-7 of a whole number counts as that number, as the families themselves read their
/// argument. Every function of the truncation reads the bounds the same way: the density, the
/// distribution function, the quantile and the draws agree with the probabilities of the kept
/// numbers, summed one by one, wherever the bounds are written (on a whole number, a hair to
/// either side of one, or between two).
#[test]
fn a_count_distribution_is_cut_at_the_whole_numbers_its_bounds_keep() {
    let mut stream = Stream::new(20_261_119, 2, 0);
    // What a lower bound may stand below or beside its whole number, and an upper bound above
    // or beside its own, without changing which numbers are kept.
    let lower_offsets = [0.0, 1e-10, -1e-10, 9e-8, -9e-8, -0.4, -0.9];
    let upper_offsets = [0.0, 1e-10, -1e-10, 9e-8, -9e-8, 0.4, 0.9];
    let cases = property_cases(600);
    let mut tried = 0;
    for case in 0..cases {
        let (inner, last) = any_count(&mut stream);
        let a = (stream.uniform() * 30.0).floor();
        let b = a + (stream.uniform() * 12.0).floor();
        let lower = a + lower_offsets[case as usize % 7];
        let upper = b + upper_offsets[(case as usize / 7) % 7];
        if lower >= upper {
            // `dist.truncated` refuses it.
            continue;
        }
        if upper < 0.0 {
            // An upper bound below zero, however near, keeps nothing: the families give no
            // probability to a negative argument.
            assert_eq!(families::truncated_mass(&inner, lower, upper), 0.0);
            continue;
        }
        let kept: Vec<f64> = (a as i64..=b as i64).map(|k| k as f64).collect();
        let weights: Vec<f64> = kept.iter().map(|&k| families::pdf(&inner, k)).collect();
        let total: f64 = weights.iter().sum();
        if total < 1e-250 {
            continue;
        }
        let d = truncated(inner.clone(), lower, upper);
        let what = format!("{inner:?} on [{lower:e}, {upper:e}]");
        let mass = families::truncated_mass(&inner, lower, upper);
        assert!(
            relative(mass, total) < 1e-9,
            "{what}: mass {mass:e}, {total:e}"
        );
        // The density and the distribution function, at each kept number and beside the ends.
        let mut cumulative = 0.0;
        for (&k, &w) in kept.iter().zip(&weights) {
            cumulative += w;
            let density = families::pdf(&d, k);
            assert!(
                (density - w / total).abs() <= 1e-9 * (w / total),
                "{what}: density at {k} is {density:e}, not {:e}",
                w / total
            );
            let at = families::cdf(&d, k).lower;
            assert!(
                (at - cumulative / total).abs() <= 1e-9,
                "{what}: P(X <= {k}) is {at:e}, not {:e}",
                cumulative / total
            );
            // Between this number and the next, the distribution function stays.
            assert_eq!(families::cdf(&d, k + 0.5).lower, at, "{what} at {k} + 0.5");
        }
        assert_eq!(families::pdf(&d, a - 1.0), 0.0, "{what}: below the first");
        assert_eq!(families::pdf(&d, b + 1.0), 0.0, "{what}: above the last");
        assert_eq!(families::pdf(&d, a + 0.5), 0.0, "{what}: between two");
        assert_eq!(families::cdf(&d, a - 1.0).lower, 0.0, "{what}");
        assert_eq!(families::cdf(&d, b).lower, 1.0, "{what}");
        assert_eq!(families::cdf(&d, b).upper, 0.0, "{what}");
        // The quantile: a kept number, the smallest whose probability at or below reaches p.
        assert_eq!(families::quantile(&d, 0.0), a, "{what}: the quantile at 0");
        assert_eq!(
            families::quantile(&d, 1.0),
            b.min(last),
            "{what}: the quantile at 1"
        );
        let mut ps = vec![1e-300, 1e-12, 0.5, 1.0 - 1e-12];
        ps.extend((0..6).map(|_| stream.uniform()));
        for p in ps {
            let q = families::quantile(&d, p);
            assert!(
                q.fract() == 0.0 && (a..=b).contains(&q),
                "{what}: the quantile at {p:e} is {q:e}"
            );
            assert!(families::cdf(&d, q).lower >= p, "{what} at {p:e}: {q}");
            assert!(
                q == a || families::cdf(&d, q - 1.0).lower < p,
                "{what} at {p:e}: {q} is not the smallest"
            );
        }
        for _ in 0..10 {
            let x = families::draw(&d, &mut stream);
            assert!(
                x.fract() == 0.0 && (a..=b).contains(&x),
                "{what}: a draw of {x:e}"
            );
        }
        tried += 1;
    }
    assert!(tried >= cases / 2, "{tried} of {cases} trials");
}

/// The cases the nightly fuzz target found (release 0.8.0, step 20n): an interval whose only
/// whole number, 0, lies a hair below its lower bound. The probability of the interval counted
/// 0, as the families read 1e-10, while the quantile searched from the next whole number up, 1,
/// to the last, 0, and the search failed with an internal error.
#[test]
fn a_lower_bound_a_hair_above_a_whole_number_keeps_that_number() {
    let poisson = family("poisson", vec![("lambda", 3.0)]);
    let d = truncated(poisson.clone(), 1e-10, 0.5);
    // The probability of the interval is that of 0, e^-3 = 0.0497870683678639 in R.
    let mass = families::truncated_mass(&poisson, 1e-10, 0.5);
    assert!(relative(mass, 0.049_787_068_367_863_9) < 1e-14, "{mass:e}");
    for p in [0.0, 1e-300, 0.5, 1.0 - 1e-12, 1.0] {
        assert_eq!(families::quantile(&d, p), 0.0, "at {p:e}");
    }
    assert_eq!(families::pdf(&d, 0.0), 1.0);
    assert_eq!(families::cdf(&d, 0.0).lower, 1.0);
    let mut stream = Stream::new(1, 0, 0);
    assert_eq!(families::draw(&d, &mut stream), 0.0);
    // The input as the fuzz target wrote it: denormal bounds, and a mean of 7.1e-304.
    let tiny = family("poisson", vec![("lambda", 7.1e-304)]);
    let d = truncated(tiny, 4e-323, 2.1e-314);
    for p in [0.0, 0.5, 1.0] {
        assert_eq!(families::quantile(&d, p), 0.0, "at {p:e}");
    }
    assert_eq!(families::draw(&d, &mut stream), 0.0);
    // The same hair at both ends of a wider interval: 1 and 2 are kept, with R's
    // `dpois(1:2, 3) / sum(dpois(1:2, 3))`, 0.4 and 0.6.
    let d = truncated(poisson.clone(), 0.999_999_999_9, 2.000_000_000_1);
    assert!((families::pdf(&d, 1.0) - 0.4).abs() < 1e-15);
    assert!((families::pdf(&d, 2.0) - 0.6).abs() < 1e-15);
    assert_eq!(families::quantile(&d, 0.0), 1.0);
    assert_eq!(families::quantile(&d, 0.4 - 1e-12), 1.0);
    assert_eq!(families::quantile(&d, 0.4 + 1e-12), 2.0);
    assert_eq!(families::quantile(&d, 1.0), 2.0);
    edge(
        &["dist.truncated"],
        "a Poisson on [0.9999999999, 2.0000000001]: each bound a hair from a whole number",
        "1 and 2 are kept, the quantile at 0 is 1 and at 1 is 2",
    );
}

/// Bounds that are not whole numbers are not answers: the quantile at 0 is the first kept
/// number, and the quantile at 1 the last the distribution can give. A binomial of ten trials
/// on [2.5, 20.5] keeps 3 to 10; R 4.6.0, with `p <- dbinom(3:10, 10, 0.5); p <- p / sum(p)`,
/// gives p[1] = 0.12396694214876036, p[8] = 0.00103305785123967 and the quantiles 3, 5 and 7 at
/// 0.1, 0.5 and 0.9.
#[test]
fn a_bound_between_two_whole_numbers_is_not_a_quantile() {
    let d = truncated(family("binomial", vec![("n", 10.0), ("p", 0.5)]), 2.5, 20.5);
    assert_eq!(families::quantile(&d, 0.0), 3.0);
    assert_eq!(families::quantile(&d, 1.0), 10.0);
    for (p, want) in [(0.1, 3.0), (0.5, 5.0), (0.9, 7.0)] {
        assert_eq!(families::quantile(&d, p), want, "at {p}");
    }
    assert!((families::pdf(&d, 3.0) - 0.123_966_942_148_760_36).abs() < 1e-14);
    assert!((families::pdf(&d, 10.0) - 0.001_033_057_851_239_67).abs() < 1e-15);
    assert_eq!(families::pdf(&d, 2.5), 0.0);
    assert_eq!(families::pdf(&d, 2.0), 0.0);
    assert_eq!(families::cdf(&d, 2.9).lower, 0.0);
    assert!((families::cdf(&d, 3.0).lower - 0.123_966_942_148_760_36).abs() < 1e-14);
    assert_eq!(families::cdf(&d, 10.0).lower, 1.0);
    edge(
        &["dist.truncated", "quantile of values"],
        "a binomial of ten trials on [2.5, 20.5]: the quantiles at 0 and at 1",
        "3 and 10, the first and the last whole number kept, not the bounds",
    );
    edge(
        &["dist.truncated", "pdf"],
        "a binomial of ten trials on [2.5, 20.5]: the density at the bound 2.5 and at 2",
        "0",
    );
}

/// An interval between two whole numbers keeps none: its probability is exactly zero, which
/// `dist.truncated` refuses (Z0413), and nothing asked of it fails.
#[test]
fn an_interval_with_no_whole_number_holds_no_probability() {
    for inner in [
        family("poisson", vec![("lambda", 3.0)]),
        family("binomial", vec![("n", 10.0), ("p", 0.5)]),
        family("negbinomial", vec![("size", 3.0), ("p", 0.4)]),
    ] {
        for (lower, upper) in [
            (0.2, 0.5),
            (1e-6, 0.5),
            (3.1, 3.9),
            (-5.0, -1.0),
            (7.3, 7.300_001),
        ] {
            assert_eq!(
                families::truncated_mass(&inner, lower, upper),
                0.0,
                "{inner:?} on [{lower}, {upper}]"
            );
            let d = truncated(inner.clone(), lower, upper);
            assert!(families::quantile(&d, 0.5).is_nan());
        }
    }
}

/// One of the continuous families with parameters drawn from the stream.
fn any_inner(stream: &mut Stream) -> Distribution {
    let u = |stream: &mut Stream, low: f64, high: f64| low + (high - low) * stream.uniform();
    match (stream.uniform() * 8.0) as usize {
        0 => family(
            "normal",
            vec![("mean", u(stream, -5.0, 5.0)), ("sd", u(stream, 0.1, 4.0))],
        ),
        1 => family(
            "lognormal",
            vec![
                ("meanlog", u(stream, -1.0, 1.0)),
                ("sdlog", u(stream, 0.2, 1.5)),
            ],
        ),
        2 => family("exponential", vec![("rate", u(stream, 0.1, 5.0))]),
        3 => family("t", vec![("df", u(stream, 1.0, 40.0))]),
        4 => family("chi2", vec![("df", u(stream, 0.5, 30.0))]),
        5 => family(
            "gamma",
            vec![
                ("shape", u(stream, 0.3, 9.0)),
                ("rate", u(stream, 0.2, 4.0)),
            ],
        ),
        6 => family(
            "beta",
            vec![("a", u(stream, 0.4, 6.0)), ("b", u(stream, 0.4, 6.0))],
        ),
        _ => family(
            "f",
            vec![("df1", u(stream, 2.0, 20.0)), ("df2", u(stream, 3.0, 40.0))],
        ),
    }
}

/// The distribution function and the quantile undo each other, on the lower tail up to one half
/// and on the upper tail beyond, for probabilities from 1e-300 to 1 - 1e-12: wherever the
/// truncation is cut (in the lower tail, across the middle, in the upper tail, or to a sliver).
#[test]
fn the_distribution_function_and_the_quantile_undo_each_other() {
    let mut stream = Stream::new(20_261_119, 1, 0);
    let cases = property_cases(300);
    let mut tried = 0;
    for case in 0..cases {
        let inner = any_inner(&mut stream);
        // Two inner probabilities for the bounds: anywhere, or both deep in one tail, or close
        // together.
        let kind = case % 4;
        let (low, high) = match kind {
            0 => (stream.uniform() * 0.5, 0.5 + stream.uniform() * 0.5),
            1 => (1e-9 * stream.uniform(), 1e-6 * (1.0 + stream.uniform())),
            2 => {
                let at = 0.05 + 0.9 * stream.uniform();
                (at, at + 1e-7 * (1.0 + stream.uniform()))
            }
            _ => (
                1.0 - 1e-6 * (1.0 + stream.uniform()),
                1.0 - 1e-9 * stream.uniform(),
            ),
        };
        let lower = families::quantile(&inner, low);
        let upper = families::quantile(&inner, high);
        if !(lower.is_finite() && upper.is_finite() && lower < upper) {
            continue;
        }
        let mass = families::truncated_mass(&inner, lower, upper);
        assert!(mass > 0.0, "{inner:?} on [{lower}, {upper}]");
        let d = truncated(inner, lower, upper);
        for exponent in [300.0, 100.0, 30.0, 12.0, 6.0, 3.0, 1.0, 0.4] {
            let small = 10f64.powf(-exponent * (0.5 + 0.5 * stream.uniform()));
            for p in [small, 1.0 - small.max(1e-12)] {
                let x = families::quantile(&d, p);
                assert!((lower..=upper).contains(&x), "{d:?} at {p:e}: {x}");
                let back = families::cdf(&d, x);
                let (got, want) = if p <= 0.5 {
                    (back.lower, p)
                } else {
                    (back.upper, 1.0 - p)
                };
                // A quantile is a double. Beside a bound that is not zero it cannot be placed
                // more finely than its last digit, and the probability it gives back moves by
                // that digit's share of the distance to the bound.
                let distance = if p <= 0.5 { x - lower } else { upper - x };
                let grain = f64::EPSILON * x.abs() / distance;
                if grain > 1e-3 {
                    // Within a few doubles of the bound: the quantile is a double beside the
                    // root, so the doubles on either side of it stand on either side of the
                    // target.
                    let miss_at = |at: f64| {
                        let tails = families::cdf(&d, at.clamp(lower, upper));
                        if p <= 0.5 {
                            tails.lower - want
                        } else {
                            want - tails.upper
                        }
                    };
                    assert!(
                        miss_at(x.next_down()) <= 0.0 && miss_at(x.next_up()) >= 0.0,
                        "{d:?} at {p:e}: the quantile {x:e} gives {got:e} back"
                    );
                    continue;
                }
                let miss = relative(got, want);
                assert!(
                    miss <= 2.0 * grain + 1e-13,
                    "{d:?} at {p:e}: the quantile {x:e} gives {got:e} back ({miss:e}, of which \
                     the last digit of the quantile explains {grain:e})"
                );
                tried += 1;
            }
        }
    }
    // Most trials are held to thirteen digits; the rest stood within a few doubles of a bound.
    assert!(tried >= 8 * cases, "{tried} of {} trials", 16 * cases);
}

/// A truncation of a truncation is the truncation to what both intervals keep: the same
/// density, the same two tails beside a bound, where the density is integrated through both
/// layers, and the same quantile, for a continuous family, for a mixture and for a count
/// distribution. Found wanting by the coverage report of release 0.8.0: no test had cut a
/// truncation again.
#[test]
fn a_truncation_cut_again_is_the_truncation_to_what_both_keep() {
    let mixture = Distribution::Mixture {
        parts: vec![
            (standard_normal(), 0.7),
            (family("normal", vec![("mean", 1.0), ("sd", 0.5)]), 0.3),
        ],
    };
    for inner in [
        standard_normal(),
        family("gamma", vec![("shape", 2.5), ("rate", 1.5)]),
        mixture,
    ] {
        let twice = truncated(truncated(inner.clone(), -1.0, 3.0), 0.25, 2.0);
        let once = truncated(inner.clone(), 0.25, 2.0);
        for x in [
            0.25 + 1e-12,
            0.25 + 1e-6,
            0.5,
            1.0,
            1.9,
            2.0 - 1e-6,
            2.0 - 1e-12,
        ] {
            let (a, b) = (families::cdf(&twice, x), families::cdf(&once, x));
            assert!(
                relative(a.lower, b.lower) < 1e-12 && relative(a.upper, b.upper) < 1e-12,
                "{inner:?} at {x}: {a:?} and {b:?}"
            );
            let (f, g) = (families::pdf(&twice, x), families::pdf(&once, x));
            assert!(relative(f, g) < 1e-12, "{inner:?} at {x}: {f:e} and {g:e}");
        }
        for p in [1e-12, 1e-6, 0.1, 0.5, 0.9, 1.0 - 1e-6, 1.0 - 1e-12] {
            let (a, b) = (families::quantile(&twice, p), families::quantile(&once, p));
            assert!(
                relative(a, b) < 1e-12,
                "{inner:?} at {p:e}: {a:e} and {b:e}"
            );
        }
    }
    // A count distribution: 2 to 9 cut again to 4.5 and above keeps 5 to 9.
    let poisson = family("poisson", vec![("lambda", 3.0)]);
    let twice = truncated(truncated(poisson.clone(), 2.0, 9.0), 4.5, 20.0);
    let once = truncated(poisson, 5.0, 9.0);
    for k in 0..=12 {
        let k = f64::from(k);
        let (f, g) = (families::pdf(&twice, k), families::pdf(&once, k));
        assert!((f - g).abs() <= 1e-15, "at {k}: {f:e} and {g:e}");
        let (a, b) = (
            families::cdf(&twice, k).lower,
            families::cdf(&once, k).lower,
        );
        assert!((a - b).abs() <= 1e-15, "at {k}: {a:e} and {b:e}");
    }
    for p in [0.0, 0.01, 0.3, 0.5, 0.9, 0.999, 1.0] {
        assert_eq!(
            families::quantile(&twice, p),
            families::quantile(&once, p),
            "at {p}"
        );
    }
}

/// A truncation whose whole probability is near the smallest double (open decision #173): a
/// standard normal cut at −37, whose probability is 5.7e-300, and an exponential cut at 700
/// mean lifetimes. Near the bound the results keep their digits: R on the log scale,
/// `exp(pnorm(x, log.p = TRUE) - pnorm(-37, log.p = TRUE))` and
/// `qnorm(log(p) + pnorm(-37, log.p = TRUE), log.p = TRUE)`. Further in the inner tail is
/// below 2.2e-308, where a double has fewer digits, and below 4.9e-324, where it has none:
/// the distribution function is then 0 and the quantile the last point the tail can tell,
/// which is the limit stated on the help page, held here so that it is not passed unseen.
/// Nothing asked of such a truncation fails or runs on: the search for a quantile ends on
/// every branch (release 0.8.0, step 24a2b; the coverage report showed these branches unrun).
#[test]
fn far_in_a_tail_the_digits_hold_down_to_the_smallest_double() {
    let d = truncated(standard_normal(), f64::NEG_INFINITY, -37.0);
    for (x, want, tolerance) in [
        (-37.1, 0.024_534_005_633_961_5, 1e-11),
        (-37.4, 3.412_203_753_510_62e-7, 1e-11),
        (-37.5, 8.043_482_179_497_52e-9, 1e-11),
        (-37.6, 1.877_212_260_252_2e-10, 1e-11),
        (-37.8, 9.922_754_904_460_43e-14, 1e-9),
        (-38.0, 5.039_546_707_091_25e-17, 1e-6),
    ] {
        let got = families::cdf(&d, x).lower;
        assert!(
            relative(got, want) < tolerance,
            "at {x}: {got:e} against {want:e}"
        );
    }
    for (p, want, tolerance) in [
        (1e-2, -37.124_165_306_319, 1e-13),
        (1e-6, -37.371_260_104_451_8, 1e-13),
        (1e-8, -37.494_197_725_069_7, 1e-13),
        (1e-10, -37.616_734_135_361_8, 1e-12),
        (1e-14, -37.860_618_865_445_3, 1e-9),
        (1e-20, -38.223_532_392_204_3, 1e-6),
    ] {
        let got = families::quantile(&d, p);
        assert!(
            relative(got, want) < tolerance,
            "at {p:e}: {got} against {want}"
        );
    }
    // Past the edge: zero, and the last point the tail can tell.
    assert_eq!(families::cdf(&d, -39.0).lower, 0.0);
    assert_eq!(families::cdf(&d, -39.0).upper, 1.0);
    for p in [1e-30, 1e-100, 1e-300] {
        let q = families::quantile(&d, p);
        assert!((-38.6..-38.4).contains(&q), "at {p:e}: {q}");
    }
    assert_eq!(families::quantile(&d, 0.0), f64::NEG_INFINITY);
    assert_eq!(families::quantile(&d, 1.0), -37.0);
    let far = "a standard normal cut at -37, whose whole probability is 5.7e-300";
    edge(
        &["dist.truncated", "cdf"],
        &format!(
            "{far}: the distribution function at -39, where the inner tail is below the smallest double"
        ),
        "0, and the upper tail 1",
    );
    edge(
        &["dist.truncated", "quantile of values"],
        &format!("{far}: the quantile at 1e-30, 1e-100 and 1e-300"),
        "between -38.6 and -38.4, the last point the tail can tell",
    );
    edge(
        &["dist.truncated", "quantile of values"],
        &format!("{far}: the quantiles at 0 and at 1"),
        "-Inf and -37, the bound",
    );
    // The mirror image: the upper tails of a cut at +37 are the lower tails of the cut at −37.
    let mirror = truncated(standard_normal(), 37.0, f64::INFINITY);
    for x in [37.1, 37.6, 38.0] {
        let (a, b) = (families::cdf(&mirror, x).upper, families::cdf(&d, -x).lower);
        assert!(relative(a, b) < 1e-12, "at {x}: {a:e} and {b:e}");
    }
    assert!(
        relative(
            families::quantile(&mirror, 1.0 - 1e-8),
            37.494_197_725_069_7
        ) < 1e-9
    );

    // The exponential: the probability beyond 700 + t, given beyond 700, is e^-t.
    let e = truncated(
        family("exponential", vec![("rate", 1.0)]),
        700.0,
        f64::INFINITY,
    );
    for (t, want) in [
        (5.0, 0.006_737_946_999_085_47),
        (8.0, 0.000_335_462_627_902_512),
        (12.0, 6.144_212_353_328_21e-6),
    ] {
        let got = families::cdf(&e, 700.0 + t).upper;
        // The inner tail at 708 and beyond is below 2.2e-308.
        let tolerance = if t < 8.0 { 1e-12 } else { 1e-6 };
        assert!(
            relative(got, want) < tolerance,
            "at 700 + {t}: {got:e} against {want:e}"
        );
    }
    assert!(relative(families::quantile(&e, 0.5), 700.693_147_180_56) < 1e-13);
    assert_eq!(families::cdf(&e, 750.0).upper, 0.0);
    edge(
        &["dist.truncated", "cdf"],
        "an exponential cut at 700 mean lifetimes: the upper tail at 750",
        "0",
    );
}

/// A mixture with a component far narrower than the interval between a bound and a point: the
/// rule that integrates the density steps over it, the disagreement with the tails shows, and
/// the difference of the tails is kept.
#[test]
fn a_narrow_component_of_a_mixture_is_not_stepped_over() {
    let narrow = family("normal", vec![("mean", 0.0004), ("sd", 1e-9)]);
    let mixture = Distribution::Mixture {
        parts: vec![(standard_normal(), 0.999), (narrow, 0.001)],
    };
    let d = truncated(mixture, 0.0, 2.0);
    // The wide component gives [0, 0.001] 0.999 * (Phi(0.001) - 1/2) and the narrow one all of
    // its 0.001; the interval's whole probability is 0.999 * (Phi(2) - 1/2) + 0.001.
    let part = 0.999 * 0.000_398_942_213_911_062_64 + 0.001;
    let whole = 0.999 * 0.477_249_868_051_820_8 + 0.001;
    let got = families::cdf(&d, 0.001).lower;
    assert!(relative(got, part / whole) < 1e-12, "{got:e}");
}

/// The same for a jump: a uniform component that begins inside the interval. The density steps
/// up at 0.0001, where the rule can pass it unseen.
#[test]
fn a_jump_in_the_density_of_a_mixture_is_not_passed_over() {
    let uniform = family("uniform", vec![("min", 0.0001), ("max", 1.0)]);
    let mixture = Distribution::Mixture {
        parts: vec![(standard_normal(), 0.5), (uniform, 0.5)],
    };
    let d = truncated(mixture, 0.0, 2.0);
    // At 0.00025: half of Phi(0.00025) - 1/2 = 9.9735569061445989e-5 (R: the series of the
    // integral), and half of the uniform's 0.00015 / 0.9999.
    let part = 0.5 * 9.973_556_906_144_599e-5 + 0.5 * 0.00015 / 0.9999;
    let whole = 0.5 * 0.477_249_868_051_820_8 + 0.5;
    let got = families::cdf(&d, 0.00025).lower;
    assert!(relative(got, part / whole) < 1e-11, "{got:e}");
}

/// The F distribution far in its upper tail, where w = d1 x / (d1 x + d2) nears 1: the tail and
/// the density are taken at 1 - w, and agree with R's `pf` and `df`.
#[test]
fn the_f_distribution_keeps_its_digits_far_in_the_upper_tail() {
    let f = |d1: f64, d2: f64| family("f", vec![("df1", d1), ("df2", d2)]);
    let heavy = f(19.709_146_212_320_235, 3.554_567_581_940_035_7);
    let upper = families::cdf(&heavy, 1e6).upper;
    assert!(
        relative(upper, 3.919_422_049_075_479e-11) < 1e-13,
        "{upper:e}"
    );
    let density = families::pdf(&heavy, 1e6);
    assert!(
        relative(density, 6.965_920_016_088_323e-17) < 1e-13,
        "{density:e}"
    );
    let usual = f(7.0, 12.0);
    for (x, tail, density) in [
        (3.0, 0.045_675_436_467_533_34, 0.047_392_200_218_599_995),
        (50.0, 6.155_430_991_923_965e-8, 7.054_719_561_964_961e-9),
        (
            1e4,
            1.263_564_301_931_994_4e-21,
            7.579_622_294_790_473_5e-25,
        ),
        (1e8, 1.265_329_031_438_441_3e-45, 7.591_974_012_001_08e-53),
    ] {
        let got = families::cdf(&usual, x);
        assert!(relative(got.upper, tail) < 1e-13, "{x}: {:e}", got.upper);
        let got = families::pdf(&usual, x);
        assert!(relative(got, density) < 1e-13, "{x}: {got:e}");
    }
    // A value so large that d1 x overflows has no upper tail left, and all of the lower.
    let far = families::cdf(&usual, 1e308);
    assert_eq!((far.lower, far.upper), (1.0, 0.0));
    edge(
        &["dist.f", "cdf"],
        "df1 = 7, df2 = 12: a value so large, 1e308, that df1 times it overflows",
        "the lower tail is 1 and the upper tail 0",
    );
}
