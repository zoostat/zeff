//! The quantiles of the exponential and the gamma distributions far in the lower tail (release
//! 0.10.0, step 48a; open decision #324), at p = 1e-300, 1e-200 and 1e-100 over several shapes
//! and rates, against R's `qexp` and `qgamma` (`tests/reference/r/far_quantiles.json`), within
//! the 1e-12 of the distribution class. A guard: a review took these quantiles for wrong in
//! their eighth digit, and the error was the comparison's, since R's reader turns the text of
//! a number of this size into one wrong in its eighth digit. The values are therefore written
//! by R with seventeen digits and read here, never read back by R.

use serde_json::Value as Json;
use zeff_testkit::{root, run};

const REFERENCE: &str = "r/far_quantiles.json";

#[test]
fn the_far_lower_tail_of_the_exponential_and_the_gamma_is_rs() {
    let text =
        std::fs::read_to_string(root().join("tests/reference/r/far_quantiles.json")).unwrap();
    let reference: Json = serde_json::from_str(&text).unwrap();
    let cases = reference["cases"].as_array().unwrap();
    assert!(cases.len() >= 50, "{} cases", cases.len());
    let field = |case: &Json, name: &str| case[name].as_str().unwrap().to_string();
    let mut script = String::new();
    for case in cases {
        let call = if field(case, "family") == "exponential" {
            format!("dist.exponential(rate: {})", field(case, "rate"))
        } else {
            format!(
                "dist.gamma(shape: {}, rate: {})",
                field(case, "shape"),
                field(case, "rate")
            )
        };
        script.push_str(&format!(
            "print(to({call}.quantile({}), Str))\n",
            field(case, "p")
        ));
    }
    let outcome = run(&script);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let printed: Vec<&str> = outcome.output.stdout.lines().collect();
    assert_eq!(printed.len(), cases.len());
    for (case, got) in cases.iter().zip(printed) {
        let family = field(case, "family");
        let want: f64 = field(case, "quantile").parse().unwrap();
        let got: f64 = got.parse().unwrap();
        let what = format!(
            "quantile at p = {}, shape {}, rate {}",
            field(case, "p"),
            field(case, "shape"),
            field(case, "rate")
        );
        // The family, and the reader of a quantile, each on the far lower tail.
        zeff_validation::check(&format!("dist.{family}"), REFERENCE, "the far lower tail")
            .close(&what, got, want, 1e-12, 0.0);
        zeff_validation::check(
            "quantile of values",
            REFERENCE,
            &format!("dist.{family}, the far lower tail"),
        )
        .close(&what, got, want, 1e-12, 0.0);
    }
}
