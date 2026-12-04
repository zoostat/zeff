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
