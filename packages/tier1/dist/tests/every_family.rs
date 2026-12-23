//! The twelve families that came before `dist.weibull`, against R at the precision the
//! reference file keeps, and Student's t at many degrees of freedom (release 0.10.0, steps
//! 46a and 46a2; Engine and Project Specification, section 13). `distributions.rs` holds every
//! family to R's figures as a script prints them, at seven digits; printed figures agree or do
//! not, and measure no deviation. The class of these functions allows a relative 1e-12, so
//! here the kernels the functions call are compared with `tests/reference/r/distributions.json`
//! as it writes its numbers, with fifteen significant digits, and each comparison enters the
//! validation record with how far it stood from R.
//!
//! At twenty-six of its points R's own figure is not right to twelve digits (far-tail
//! quantiles that its search leaves early or gives up at nought, and a density below the smallest normal double).
//! There the engine is held to `tests/reference/far_tails.json`, computed independently at 70
//! digits, which also holds the tail and the quantile of Student's t from 100 to 1e20 degrees
//! of freedom, where R's file has no set between 30 and a million. Comparing at this precision
//! is what found the engine's own faults there, which step 46a2 mended.

use serde_json::Value as Json;
use zeff_core::value::Distribution;
use zeff_dist::families;
use zeff_numeric::random::Stream;
use zeff_testkit::root;

/// R's number, written as text with 15 significant digits or as one of three words.
fn number(json: &Json) -> f64 {
    match json.as_str().expect("a number written as text") {
        "NA" => f64::NAN,
        "Inf" => f64::INFINITY,
        "-Inf" => f64::NEG_INFINITY,
        other => other.parse().expect("a number"),
    }
}

/// The family of a case, with its parameters under the engine's names, or `None` for a family
/// this file does not hold (`weibull_logistic.rs` and `hypergeometric.rs` hold theirs). The
/// negative binomial is given by its size with a probability or with a mean, and the reference
/// file has sets of both kinds.
fn family_of(name: &str, params: &Json) -> Option<Distribution> {
    const FAMILIES: [&str; 12] = [
        "normal",
        "lognormal",
        "uniform",
        "exponential",
        "t",
        "chi2",
        "f",
        "gamma",
        "beta",
        "binomial",
        "poisson",
        "negbinomial",
    ];
    const PARAMETERS: [&str; 18] = [
        "mean", "sd", "meanlog", "sdlog", "min", "max", "rate", "df", "df1", "df2", "shape", "a",
        "b", "n", "p", "lambda", "size", "mu",
    ];
    let name = *FAMILIES.iter().find(|f| **f == name)?;
    let params = params
        .as_object()
        .expect("the parameters of the case")
        .iter()
        .map(|(key, value)| {
            let key = *PARAMETERS
                .iter()
                .find(|p| *p == key)
                .unwrap_or_else(|| panic!("{name}: a parameter `{key}` this file does not know"));
            (key, number(value))
        })
        .collect();
    Some(Distribution::Family { name, params })
}

/// The two entries a comparison has in the validation record, since it is evidence for two
/// functions: the family, on the parameter set of the case, and the function that reads it
/// (`pdf`, `cdf` or `quantile of values`), on the family.
fn records(reference: &str, family: &str, set: &str, reader: &str) -> [zeff_validation::Check; 2] {
    [
        zeff_validation::check(&format!("dist.{family}"), reference, set),
        zeff_validation::check(reader, reference, family),
    ]
}

fn file(name: &str) -> Json {
    let text = std::fs::read_to_string(root().join("tests/reference").join(name)).unwrap();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn every_family_agrees_with_r_within_the_distribution_class() {
    let r = file("r/distributions.json");
    let independent = file("far_tails.json");
    // The points computed independently, by the words R's file has for them.
    let key = |family: &str, params: &Json, quantity: &str, at: &str| {
        format!("{family} {params} {quantity} {at}")
    };
    let points: std::collections::BTreeMap<String, f64> = independent["points"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                key(
                    p["family"].as_str().unwrap(),
                    &p["params"],
                    p["quantity"].as_str().unwrap(),
                    p["at"].as_str().unwrap(),
                ),
                number(&p["value"]),
            )
        })
        .collect();
    let mut used = 0;
    let mut sets = 0;
    let mut compared = 0;
    for family in r["families"].as_array().unwrap() {
        let name = family["family"].as_str().unwrap();
        let Some(d) = family_of(name, &family["params"]) else {
            continue;
        };
        sets += 1;
        let set = family["params"].to_string();
        let mut compare = |reader: &str, quantity: &str, at: &Json, got: f64, theirs: &Json| {
            let at = at.as_str().unwrap();
            let (reference, want) = match points.get(&key(name, &family["params"], quantity, at)) {
                Some(value) => {
                    used += 1;
                    ("far_tails.json", *value)
                }
                None => ("r/distributions.json", number(theirs)),
            };
            compared += 1;
            let what = format!("{set}: {quantity} at {at}");
            if want != 0.0 && want.abs() < f64::MIN_POSITIVE {
                // Below the smallest normal double a number has lost its last digits: the
                // two may differ by two of the smallest steps, and the record, which measures
                // digits, is not given them.
                assert!(
                    (got - want).abs() <= 2.0 * f64::from_bits(1),
                    "{name} {what}: {got:e} against {want:e}"
                );
                return;
            }
            for record in records(reference, name, &set, reader) {
                record.close(&what, got, want, 1e-12, 0.0);
            }
        };
        for (i, x) in family["x"].as_array().unwrap().iter().enumerate() {
            let at = number(x);
            let tails = families::cdf(&d, at);
            compare("pdf", "pdf", x, families::pdf(&d, at), &family["pdf"][i]);
            compare("cdf", "lower", x, tails.lower, &family["lower"][i]);
            compare("cdf", "upper", x, tails.upper, &family["upper"][i]);
        }
        for (i, p) in family["p"].as_array().unwrap().iter().enumerate() {
            compare(
                "quantile of values",
                "quantile",
                p,
                families::quantile(&d, number(p)),
                &family["quantile"][i],
            );
        }
    }
    assert_eq!(sets, 35, "the sets of the twelve families");
    assert_eq!(compared, 35 * (21 * 3 + 15));
    assert_eq!(
        used,
        points.len(),
        "every independent point is a point of R's file"
    );
}

#[test]
fn students_t_at_many_degrees_of_freedom_agrees_with_the_values_computed_at_seventy_digits() {
    let independent = file("far_tails.json");
    let mut compared = 0;
    for set in independent["t_large_df"].as_array().unwrap() {
        let df = set["df"].as_str().unwrap();
        let d = Distribution::Family {
            name: "t",
            params: vec![("df", number(&set["df"]))],
        };
        let name = format!("df = {df}");
        for (x, want) in set["x"]
            .as_array()
            .unwrap()
            .iter()
            .zip(set["lower"].as_array().unwrap())
        {
            let got = families::cdf(&d, number(x)).lower;
            for record in records("far_tails.json", "t", &name, "cdf") {
                record.close(
                    &format!("{name}: lower at {}", x.as_str().unwrap()),
                    got,
                    number(want),
                    1e-12,
                    0.0,
                );
            }
            compared += 1;
        }
        for (p, want) in set["p"]
            .as_array()
            .unwrap()
            .iter()
            .zip(set["quantile"].as_array().unwrap())
        {
            let got = families::quantile(&d, number(p));
            for record in records("far_tails.json", "t", &name, "quantile of values") {
                record.close(
                    &format!("{name}: quantile at {}", p.as_str().unwrap()),
                    got,
                    number(want),
                    1e-12,
                    0.0,
                );
            }
            compared += 1;
        }
    }
    // Fifteen sets of twelve tails, and nine quantiles for all but the last.
    assert_eq!(compared, 15 * 12 + 14 * 9);
}

/// The quantile of Student's t between the tails and the centre, up to 10,000 degrees of freedom
/// (release 0.11.0, step 50c). There the quantile is small beside the square root of the degrees
/// of freedom, and x = ν / (ν + t²) is near one: found from x, the quantile at 10,000 degrees of
/// freedom and a probability of 0.2 was 3.6e-12 from its value, beyond the class. It is found
/// from 1 − x.
#[test]
fn students_t_between_its_tails_and_its_centre_agrees_with_the_values_computed_at_seventy_digits() {
    let independent = file("far_tails.json");
    let mut compared = 0;
    for set in independent["t_quantile_middle"].as_array().unwrap() {
        let df = set["df"].as_str().unwrap();
        let d = Distribution::Family {
            name: "t",
            params: vec![("df", number(&set["df"]))],
        };
        let name = format!("df = {df}");
        for (p, want) in set["p"]
            .as_array()
            .unwrap()
            .iter()
            .zip(set["quantile"].as_array().unwrap())
        {
            let got = families::quantile(&d, number(p));
            for record in records("far_tails.json", "t", &name, "quantile of values") {
                record.close(
                    &format!("{name}: quantile at {}", p.as_str().unwrap()),
                    got,
                    number(want),
                    1e-12,
                    0.0,
                );
            }
            compared += 1;
        }
    }
    // Ten sets of ten probabilities.
    assert_eq!(compared, 10 * 10);
}

/// F, the binomial and the negative binomial to a parameter of a million million (release
/// 0.11.0, step 50b): the distribution function, its complement and the density or probability
/// at up to eight standard deviations from the mean. Each family hands the beta function its
/// argument, the complement of the argument and the deviation from the mean, formed from its own
/// parameters, since an argument rounded first costs the digits that the function then keeps.
#[test]
fn the_families_of_the_beta_function_at_large_parameters_are_within_their_class() {
    let independent = file("far_tails.json");
    let mut compared = 0;
    for set in independent["families_large"].as_array().unwrap() {
        let family = set["family"].as_str().unwrap();
        let name = set["params"].to_string();
        let d = family_of(family, &set["params"]).expect("a family of this file");
        for (i, x) in set["x"].as_array().unwrap().iter().enumerate() {
            let at = x.as_str().unwrap();
            let tails = families::cdf(&d, number(x));
            for record in records("far_tails.json", family, &name, "cdf") {
                record.close(
                    &format!("{name}: lower at {at}"),
                    tails.lower,
                    number(&set["lower"][i]),
                    1e-12,
                    0.0,
                );
                record.close(
                    &format!("{name}: upper at {at}"),
                    tails.upper,
                    number(&set["upper"][i]),
                    1e-12,
                    0.0,
                );
            }
            for record in records("far_tails.json", family, &name, "pdf") {
                record.close(
                    &format!("{name}: pdf at {at}"),
                    families::pdf(&d, number(x)),
                    number(&set["pdf"][i]),
                    1e-12,
                    0.0,
                );
            }
            compared += 1;
        }
    }
    // Eight sets of F and seven of the binomial at seven points, two of the binomial with a
    // minute probability at nought alone, and ten of the negative binomial, of which five begin
    // at or near nought and have fewer.
    assert_eq!(compared, 8 * 7 + 7 * 7 + 2 + 5 * 7 + 5 + 4 + 5 + 5 + 5);
}

fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

/// The probability of a count is the step of the distribution function there, at any size, for
/// the binomial and for the negative binomial given by a probability or by a mean. The
/// probability comes from the term of the beta function and the two tails from its continued
/// fraction or its expansion, so the two agree only where both are right. The step is taken on
/// the smaller tail, and may lose the tails' own 1e-12 over the share of the tail that the step
/// is.
#[test]
fn the_probability_of_a_count_is_the_step_of_its_distribution_function_at_any_size() {
    let mut stream = Stream::new(20_261_223, 1, 0);
    let cases = property_cases(3_000);
    let mut tried = 0;
    for case in 0..cases {
        let z = 16.0 * stream.uniform() - 8.0;
        let p = 1.0 / (1.0 + 10f64.powf(18.0 * stream.uniform() - 9.0));
        let (d, mean, sd, last) = match case % 3 {
            0 => {
                let n = 10f64.powf(12.0 * stream.uniform()).round().max(2.0);
                let d = Distribution::Family {
                    name: "binomial",
                    params: vec![("n", n), ("p", p)],
                };
                (d, n * p, (n * p * (1.0 - p)).sqrt(), n)
            }
            1 => {
                let size = 10f64.powf(13.0 * stream.uniform() - 1.0);
                let d = Distribution::Family {
                    name: "negbinomial",
                    params: vec![("size", size), ("p", p)],
                };
                let mean = size * (1.0 - p) / p;
                (d, mean, (mean / p).sqrt(), f64::INFINITY)
            }
            _ => {
                let size = 10f64.powf(13.0 * stream.uniform() - 1.0);
                let mean = 10f64.powf(15.0 * stream.uniform() - 3.0);
                let d = Distribution::Family {
                    name: "negbinomial",
                    params: vec![("size", size), ("mu", mean)],
                };
                (d, mean, (mean * (1.0 + mean / size)).sqrt(), f64::INFINITY)
            }
        };
        // Beyond 2^53 a count and the count before it are one Float.
        if mean + 8.0 * sd > 9e15 {
            continue;
        }
        let k = (mean + z * sd).round().clamp(1.0, last);
        let mass = families::pdf(&d, k);
        if mass.is_nan() || mass < 1e-290 {
            assert!(!mass.is_nan(), "{d:?} at {k}");
            continue;
        }
        let (here, before) = (families::cdf(&d, k), families::cdf(&d, k - 1.0));
        let (step, tail) = if here.lower <= 0.5 {
            (here.lower - before.lower, here.lower)
        } else {
            (before.upper - here.upper, before.upper)
        };
        let allowed = 2e-12 * tail / mass + 1e-12;
        let found = (step / mass - 1.0).abs();
        assert!(
            found <= allowed,
            "{d:?} at {k}: the step {step:e} and the probability {mass:e} differ by {found:e}, \
             beyond {allowed:e}"
        );
        tried += 1;
    }
    assert!(tried > cases / 2, "{tried} of {cases} cases were tried");
}

/// The truncations and the mixtures of R's file, through the engine: a script prints each
/// figure as the shortest text that reads back to the same number, so that nothing is lost on
/// the way, and each is held to R's at the 1e-12 of the class. `distributions.rs` holds the
/// same figures as printed at seven digits.
///
/// At nine points R's own figure is not right to twelve digits: it takes a probability
/// beside a bound as the difference of two nearly equal tails, finds the quantile of a mixture
/// by a search stopped at about 1e-8, and gives nought for a quantile at 1e-300. Those are
/// kept out of the record, where they would measure R, and the engine is held there to itself:
/// the distribution function at a quantile gives the probability back, and the quantile of a
/// probability the point.
#[test]
fn truncations_and_mixtures_agree_with_r_within_the_distribution_class() {
    let r = file("r/distributions.json");
    let mut sets = 0;
    let mut compared = 0;
    let mut set_aside = 0;
    for family in r["families"].as_array().unwrap() {
        if family["family"] != "composite" {
            continue;
        }
        sets += 1;
        let expression = family["expression"].as_str().unwrap();
        let function = if expression.starts_with("dist.truncated(") {
            "truncated"
        } else {
            "mixture"
        };
        // One statement to a figure, in the order they are read back: the reader of the
        // record, the quantity, where it is taken, and R's figure.
        let mut script = format!("let d = {expression}\n");
        let mut wanted: Vec<(&str, &str, &str, f64)> = Vec::new();
        for (i, x) in family["x"].as_array().unwrap().iter().enumerate() {
            let x = x.as_str().unwrap();
            for (reader, call, quantity) in [
                ("pdf", format!("d.pdf({x})"), "pdf"),
                ("cdf", format!("d.cdf({x})"), "lower"),
                ("cdf", format!("d.cdf({x}, upper: true)"), "upper"),
            ] {
                script.push_str(&format!("print(to({call}, Str))\n"));
                wanted.push((reader, quantity, x, number(&family[quantity][i])));
            }
        }
        for (i, p) in family["p"].as_array().unwrap().iter().enumerate() {
            let p = p.as_str().unwrap();
            script.push_str(&format!("print(to(d.quantile({p}), Str))\n"));
            wanted.push((
                "quantile of values",
                "quantile",
                p,
                number(&family["quantile"][i]),
            ));
        }
        let figures = |script: &str| -> Vec<f64> {
            let outcome = zeff_testkit::run(script);
            assert_eq!(
                outcome.exit_code, 0,
                "{expression}\n{}",
                outcome.output.stderr
            );
            outcome
                .output
                .stdout
                .lines()
                .map(|line| number(&Json::String(line.to_string())))
                .collect()
        };
        let printed = figures(&script);
        assert_eq!(printed.len(), wanted.len(), "{expression}");
        for (got, (reader, quantity, at, want)) in printed.iter().zip(&wanted) {
            let (got, want) = (*got, *want);
            compared += 1;
            let what = format!("{quantity} at {at}");
            if zeff_validation::deviation(got, want) <= 1e-12 && (want == 0.0) == (got == 0.0) {
                for record in records("r/distributions.json", function, expression, reader) {
                    record.close(&what, got, want, 1e-12, 0.0);
                }
                continue;
            }
            // R's figure is the approximate one: the engine against itself.
            set_aside += 1;
            let at_number: f64 = at.parse().unwrap();
            if *quantity == "quantile" {
                let back = figures(&format!(
                    "let d = {expression}\nprint(to(d.cdf({got:e}), Str))\nprint(to(d.cdf({got:e}, upper: true), Str))\nprint(to(d.cdf({got:e} - 1), Str))\n"
                ));
                if expression.contains("poisson") {
                    // A count: the smallest whose probability at or below it reaches p.
                    assert!(
                        back[0] >= at_number && back[2] < at_number,
                        "{expression}: {what}"
                    );
                } else if at_number <= 0.5 {
                    assert!(
                        zeff_validation::within(back[0], at_number, 1e-12, 0.0),
                        "{expression}: {what}: the distribution function gives {:e} back",
                        back[0]
                    );
                } else {
                    // A probability beside one fixes its quantile only as far as the
                    // probability itself is known, a few units in its last place: the
                    // distribution function gives it back to that.
                    assert!(
                        (back[0] - at_number).abs() <= 4.0 * f64::EPSILON,
                        "{expression}: {what}: the distribution function gives {:e} back",
                        back[0]
                    );
                }
            } else {
                assert_eq!(*quantity, "lower", "{expression}: {what}");
                let back = figures(&format!(
                    "let d = {expression}\nprint(to(d.quantile({got:e}), Str))\n"
                ));
                assert!(
                    zeff_validation::within(back[0], at_number, 1e-12, 0.0),
                    "{expression}: {what}: the quantile gives {:e} back",
                    back[0]
                );
            }
        }
    }
    assert_eq!(sets, 6);
    assert_eq!(compared, 6 * (21 * 3 + 15));
    // Nine and no more: a tenth would be a figure of the engine's that left R's unseen.
    assert_eq!(set_aside, 9);
}

/// `draw` is of the stochastic class: what it promises is that the same seed gives the same
/// draws, to the last bit, and another seed others. Each distribution is drawn from in a
/// script run twice, the draws printed as the shortest text that reads back to the same
/// number, and the two runs compared; the record holds the comparison with the engine itself
/// as its reference. That the draws have the distribution they claim is the nightly test's
/// (`nightly_stochastic.rs`), over fifty seeds.
#[test]
fn draws_repeat_with_their_seed_to_the_last_bit() {
    let draws = |seed: u32, expression: &str| -> Vec<String> {
        let outcome = zeff_testkit::run(&format!(
            "seed({seed})\nlet x = draw({expression}, 25)\nfor i in 1..25 {{\n    print(to(x[i], Str))\n}}\n"
        ));
        assert_eq!(
            outcome.exit_code, 0,
            "{expression}\n{}",
            outcome.output.stderr
        );
        outcome.output.stdout.lines().map(str::to_string).collect()
    };
    for expression in [
        "dist.normal()",
        "dist.t(df: 7)",
        "dist.t(df: 1000000)",
        "dist.gamma(2.5, rate: 0.5)",
        "dist.beta(2, 5)",
        "dist.poisson(4)",
        "dist.binomial(20, 0.3)",
        "dist.hypergeometric(30, 70, 20)",
        "dist.truncated(dist.normal(), lower: 0)",
        "dist.mixture([dist.normal(), dist.normal(mean: 3)], probs: [0.4, 0.6])",
    ] {
        let first = draws(20_261_204, expression);
        assert_eq!(first.len(), 25, "{expression}");
        zeff_validation::check("draw", zeff_validation::ITSELF, expression).same(
            "twenty-five draws under one seed, run twice",
            &draws(20_261_204, expression),
            &first,
        );
        assert_ne!(
            draws(7, expression),
            first,
            "{expression}: another seed, the same draws"
        );
    }
}
