//! The inverses of the incomplete gamma and beta functions deep in a lower tail, against
//! `tests/reference/far_tails.json` (Python's `decimal` module at 70 digits, rounded once;
//! release 0.10.0, step 46a2). `special.json` holds the inverses down to a probability of
//! 1e-10; these go from 1e-30 to 1e-300 at first parameters up to 500,000, where the root
//! finder of releases 0.3.0 to 0.9.0 ran out of its steps before it arrived and gave the
//! place it had reached: `incomplete_beta_inverse(500, 0.5, 1e-300)` was 0.636 for 0.253.

use serde_json::Value as Json;
use std::path::Path;
use zeff_numeric::special::{incomplete_beta_inverse, incomplete_gamma_inverse};

fn reference() -> Json {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/reference/far_tails.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).expect("far_tails.json is JSON")
}

fn number(json: &Json) -> f64 {
    json.as_str()
        .expect("a number written as text")
        .parse()
        .expect("a number")
}

/// The tolerance of the distribution class, 1e-12 relative; a root that lies below every
/// double is nought exactly.
fn disagreement(got: f64, want: f64) -> Option<f64> {
    if want == 0.0 {
        return (got != 0.0).then_some(f64::INFINITY);
    }
    let error = ((got - want) / want).abs();
    (error.is_nan() || error > 1e-12).then_some(error)
}

#[test]
fn the_inverse_of_the_incomplete_gamma_function_deep_in_its_lower_tail() {
    let r = reference();
    let mut failures = Vec::new();
    let mut compared = 0;
    for set in r["incomplete_gamma_inverse"].as_array().unwrap() {
        let a = number(&set["a"]);
        for (p, want) in set["p"]
            .as_array()
            .unwrap()
            .iter()
            .zip(set["x"].as_array().unwrap())
        {
            let (p, want) = (number(p), number(want));
            let got = incomplete_gamma_inverse(a, p, false);
            compared += 1;
            if let Some(error) = disagreement(got, want) {
                failures.push(format!(
                    "a = {a}, p = {p:e}: {got:e} against {want:e} ({error:e})"
                ));
            }
        }
    }
    assert_eq!(compared, 6 * 7);
    assert!(
        failures.is_empty(),
        "{} of {compared}:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn the_inverse_of_the_incomplete_beta_function_deep_in_its_lower_tail() {
    let r = reference();
    let mut failures = Vec::new();
    let mut compared = 0;
    for set in r["incomplete_beta_inverse"].as_array().unwrap() {
        let (a, b) = (number(&set["a"]), number(&set["b"]));
        for (p, want) in set["p"]
            .as_array()
            .unwrap()
            .iter()
            .zip(set["x"].as_array().unwrap())
        {
            let (p, want) = (number(p), number(want));
            let got = incomplete_beta_inverse(a, b, p, false);
            compared += 1;
            if let Some(error) = disagreement(got, want) {
                failures.push(format!(
                    "a = {a}, b = {b}, p = {p:e}: {got:e} against {want:e} ({error:e})"
                ));
            }
        }
    }
    assert_eq!(compared, 8 * 7);
    assert!(
        failures.is_empty(),
        "{} of {compared}:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// The incomplete gamma function at a shape from 100,000 to a thousand million, at points up to
/// eight standard deviations from the mean: within the 1e-12 of the class throughout (the
/// largest deviation is 4e-13, at the largest shape). It is the function `dist.gamma`,
/// `dist.chi2` and `dist.poisson` read, and enters the validation record under each.
#[test]
fn the_incomplete_gamma_function_at_a_large_shape_is_within_its_class() {
    use zeff_numeric::special::incomplete_gamma;
    let r = reference();
    let mut compared = 0;
    for set in r["incomplete_gamma_large"].as_array().unwrap() {
        let a = number(&set["a"]);
        let name = format!("shape = {}", set["a"].as_str().unwrap());
        for (i, x) in set["x"].as_array().unwrap().iter().enumerate() {
            let tails = incomplete_gamma(a, number(x));
            for function in ["dist.gamma", "dist.chi2", "dist.poisson"] {
                let record = zeff_validation::check(function, "far_tails.json", &name);
                let at = x.as_str().unwrap();
                record.close(
                    &format!("lower tail at {at}"),
                    tails.lower,
                    number(&set["lower"][i]),
                    1e-12,
                    0.0,
                );
                record.close(
                    &format!("upper tail at {at}"),
                    tails.upper,
                    number(&set["upper"][i]),
                    1e-12,
                    0.0,
                );
            }
            compared += 1;
        }
    }
    assert_eq!(compared, 5 * 7);
}

/// The reason the validation record gives for the limit below.
const LARGE_PARAMETER: &str =
    "a parameter above 100,000 (a known issue since 0.3.0: docs/known_issues.md)";

/// The incomplete beta function at a parameter from 30,000 to a hundred million. With both
/// parameters large and neither above five million it is within the 1e-12 of the class. Beyond
/// that it is not, and has not been since 0.3.0: its continued fraction and the deviation of
/// x from the mean each lose about the size of the larger parameter times 1e-16. What it
/// loses is measured here and bounded: 1e-10 while the larger parameter is a million or less,
/// and with both large to a hundred million; 1e-7 at a hundred million against a small one.
/// It is the function `dist.beta`, `dist.f`, `dist.binomial` and `dist.negbinomial` read, and
/// the limit stands in the validation record under each (`dist.t` reads it only up to 10,000
/// degrees of freedom since release 0.10.0).
#[test]
fn the_incomplete_beta_function_at_a_large_parameter_within_its_stated_limit() {
    use zeff_numeric::special::incomplete_beta;
    let r = reference();
    let mut within_class = 0;
    let mut limited = 0;
    for set in r["incomplete_beta_large"].as_array().unwrap() {
        let (a, b) = (number(&set["a"]), number(&set["b"]));
        let (smaller, larger) = (a.min(b), a.max(b));
        let name = format!(
            "a = {}, b = {}",
            set["a"].as_str().unwrap(),
            set["b"].as_str().unwrap()
        );
        let in_class = smaller >= 1e4 && larger <= 5e6;
        let bound = if larger <= 1e6 || smaller >= 1e4 {
            1e-10
        } else {
            1e-7
        };
        for (i, x) in set["x"].as_array().unwrap().iter().enumerate() {
            let tails = incomplete_beta(a, b, number(x));
            let at = x.as_str().unwrap();
            for (tail, got, want) in [
                ("lower", tails.lower, number(&set["lower"][i])),
                ("upper", tails.upper, number(&set["upper"][i])),
            ] {
                let what = format!("{tail} tail at {at}");
                for function in ["dist.beta", "dist.f", "dist.binomial", "dist.negbinomial"] {
                    let record = zeff_validation::check(function, "far_tails.json", &name);
                    if in_class {
                        record.close(&what, got, want, 1e-12, 0.0);
                    } else {
                        record.limit(&what, got, want, bound, LARGE_PARAMETER);
                    }
                }
            }
            if in_class {
                within_class += 1;
            } else {
                limited += 1;
            }
        }
    }
    // Four sets of seven points within the class; six sets beyond it, of which the four with a
    // small parameter have the points that lie inside (0, 1) alone.
    assert_eq!(within_class, 4 * 7);
    assert_eq!(limited, 4 + 4 + 5 + 5 + 7 + 5);
}
