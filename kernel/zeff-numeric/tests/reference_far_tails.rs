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

/// The same inverse deep in its upper tail (release 0.11.0, step 50c): the x with
/// 1 - I_x(a, b) = p, from 1e-30 to 1e-300. Until then the search on the tail itself crept and
/// gave the place it had reached, `incomplete_beta_inverse(500, 500, 1e-300, true)` 0.855 for
/// 0.932; it is now made in logarithms on the mirrored lower tail, as the lower one is. Where
/// the root is within half a unit in the last place of one, it is one. Five pairs have a second
/// parameter from 5e13 to a million million million, whose roots lie from 7e-12 down to 1e-16
/// (step 68b): one minus the mirrored root holds few of their digits or none, and until that
/// step they came back wrong from the fourth digit, `incomplete_beta_inverse(30, 1e18, 1e-200,
/// true)` 7.8e-16 for 5.7e-16. They are now searched for in x itself.
#[test]
fn the_inverse_of_the_incomplete_beta_function_deep_in_its_upper_tail() {
    let r = reference();
    let mut failures = Vec::new();
    let mut compared = 0;
    for set in r["incomplete_beta_inverse_upper"].as_array().unwrap() {
        let (a, b) = (number(&set["a"]), number(&set["b"]));
        for (p, want) in set["p"]
            .as_array()
            .unwrap()
            .iter()
            .zip(set["x"].as_array().unwrap())
        {
            let (p, want) = (number(p), number(want));
            let got = incomplete_beta_inverse(a, b, p, true);
            compared += 1;
            if let Some(error) = disagreement(got, want) {
                failures.push(format!(
                    "a = {a}, b = {b}, p = {p:e}: {got:e} against {want:e} ({error:e})"
                ));
            }
        }
    }
    assert_eq!(compared, 13 * 7);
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

/// The incomplete beta function at a parameter from 30,000 to a million million, at points up
/// to eight standard deviations from the mean, and at the points near the mean where its method
/// changes (the expansion about the mean, the continued fraction, and the mirrored fraction),
/// with a minute second parameter just below the mean, where the tail is minute too: within
/// the 1e-12 of the class throughout. Until release 0.11.0 it was not, beyond a parameter
/// of a few million: the deviation of x from the mean was rounded, which lost the size of the
/// larger parameter times 1e-16 (open decision 317). It is the function `dist.beta`, `dist.f`,
/// `dist.binomial` and `dist.negbinomial` read, and enters the validation record under each
/// (`dist.t` reads it only up to 10,000 degrees of freedom since release 0.10.0).
#[test]
fn the_incomplete_beta_function_at_a_large_parameter_is_within_its_class() {
    use zeff_numeric::special::incomplete_beta;
    let r = reference();
    let mut compared = [0; 3];
    for (which, key) in [
        "incomplete_beta_large",
        "incomplete_beta_largest",
        "incomplete_beta_near_the_mean",
    ]
    .into_iter()
    .enumerate()
    {
        for set in r[key].as_array().unwrap() {
            let (a, b) = (number(&set["a"]), number(&set["b"]));
            let name = format!(
                "a = {}, b = {}",
                set["a"].as_str().unwrap(),
                set["b"].as_str().unwrap()
            );
            for (i, x) in set["x"].as_array().unwrap().iter().enumerate() {
                let tails = incomplete_beta(a, b, number(x));
                let at = x.as_str().unwrap();
                for (tail, got, want) in [
                    ("lower", tails.lower, number(&set["lower"][i])),
                    ("upper", tails.upper, number(&set["upper"][i])),
                ] {
                    let what = format!("{tail} tail at {at}");
                    for function in ["dist.beta", "dist.f", "dist.binomial", "dist.negbinomial"] {
                        zeff_validation::check(function, "far_tails.json", &name)
                            .close(&what, got, want, 1e-12, 0.0);
                    }
                }
                compared[which] += 1;
            }
        }
    }
    // Ten sets of seven steps each to a hundred million and eleven beyond (the last at a
    // million million million, where only the expansion about the mean answers near the mean:
    // step 68b), less the steps that fall outside (0, 1) beside a small parameter; eleven sets
    // of deviations near the mean, three of a minute second parameter, and four points a few
    // doubles from the mean at a million million million.
    assert_eq!(
        compared,
        [
            4 + 4 + 5 + 5 + 5 + 7 * 5,
            7 * 7 + 6 + 5 + 4 + 4,
            176 + 7 + 4
        ]
    );
}

/// The density of the beta distribution at the same parameters, to a million million and at
/// one pair beyond: within the class. It is the factor x^a (1-x)^b / B(a, b) of the function above, over x (1-x), and
/// the density `dist.beta` and `dist.f` read.
#[test]
fn the_beta_density_at_a_large_parameter_is_within_its_class() {
    use zeff_numeric::special::beta_density;
    let r = reference();
    let mut compared = 0;
    for set in r["beta_density_large"].as_array().unwrap() {
        let (a, b) = (number(&set["a"]), number(&set["b"]));
        let name = format!(
            "a = {}, b = {}",
            set["a"].as_str().unwrap(),
            set["b"].as_str().unwrap()
        );
        for (i, x) in set["x"].as_array().unwrap().iter().enumerate() {
            let got = beta_density(a, b, number(x));
            let what = format!("density at {}", x.as_str().unwrap());
            for function in ["dist.beta", "dist.f"] {
                zeff_validation::check(function, "far_tails.json", &name).close(
                    &what,
                    got,
                    number(&set["density"][i]),
                    1e-12,
                    0.0,
                );
            }
            compared += 1;
        }
    }
    assert_eq!(compared, 58 + 68);
}
