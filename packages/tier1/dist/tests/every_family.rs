//! The twelve families that came before `dist.weibull`, against R at the precision the
//! reference file keeps, and Student's t at many degrees of freedom (release 0.10.0, steps
//! 46a and 46a2; Engine and Project Specification, section 13). `distributions.rs` holds every
//! family to R's figures as a script prints them, at six digits; printed figures agree or do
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
