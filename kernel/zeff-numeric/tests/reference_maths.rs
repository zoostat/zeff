//! The maths kernel against `tests/reference/maths.json` (Python's `math` and `decimal` modules;
//! testing handbook, section 1.1): the elementary functions within two units in the last place and
//! exact where the answer is exact, the roundings and the divisions exactly. Each comparison is
//! entered in the validation record under the function of the language the kernel serves, with
//! how far the two figures stood apart.

use serde_json::Value as Json;
use std::path::Path;
use zeff_numeric::maths::{self, RoundingMode};

fn reference() -> Json {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/reference/maths.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).expect("maths.json is JSON")
}

/// A number as the reference writes it.
fn number(text: &str) -> f64 {
    match text {
        "Inf" => f64::INFINITY,
        "-Inf" => f64::NEG_INFINITY,
        "NA" => f64::NAN,
        other => other
            .parse()
            .unwrap_or_else(|_| panic!("not a number: {other}")),
    }
}

/// How many representable doubles lie between `a` and `b`.
fn ulps_apart(a: f64, b: f64) -> u64 {
    if a == b {
        return 0;
    }
    let key = |x: f64| -> i64 {
        let bits = x.to_bits() as i64;
        if bits < 0 { i64::MIN - bits } else { bits }
    };
    key(a).abs_diff(key(b))
}

/// Whether the reference's answer must be met exactly: a missing value, an infinity, a zero or
/// a whole number.
fn exact(want: f64) -> bool {
    want.is_nan() || want.is_infinite() || want == 0.0 || want.fract() == 0.0 && want.abs() < 1e15
}

fn agree(what: &str, got: f64, want: f64) {
    if want.is_nan() {
        assert!(got.is_nan(), "{what}: expected NA, got {got:e}");
    } else if exact(want) {
        // Exact answers: infinities, zeros and whole numbers.
        assert_eq!(got, want, "{what}");
    } else {
        let ulps = ulps_apart(got, want);
        assert!(
            ulps <= 2,
            "{what}: {got:e} is {ulps} ulps from the reference {want:e}"
        );
    }
}

/// Two units in the last place as a relative tolerance: a unit is at most 2^-52 of the number.
const TWO_ULPS: f64 = 2.0 * f64::EPSILON;

/// The reference file, as the validation record names it.
const FILE: &str = "maths.json";

/// The agreement of [`agree`], entered in the validation record with the deviation measured:
/// nothing allowed where the answer is exact, two units in the last place elsewhere.
fn held(check: &zeff_validation::Check, what: &str, got: f64, want: f64) {
    agree(what, got, want);
    let relative = if exact(want) { 0.0 } else { TWO_ULPS };
    check.close(what, got, want, relative, 0.0);
}

#[test]
fn the_elementary_functions_agree_with_the_reference_within_two_ulps() {
    let reference = reference();
    let grid: Vec<f64> = reference["grid"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| number(v.as_str().unwrap()))
        .collect();
    let functions = reference["functions"].as_object().unwrap();
    assert!(functions.len() >= 13);
    for (name, values) in functions {
        let f: fn(f64) -> f64 = match name.as_str() {
            "exp" => maths::exp,
            "log" => maths::log,
            "log2" => maths::log2,
            "log10" => maths::log10,
            "log1p" => maths::log1p,
            "expm1" => maths::expm1,
            "sin" => maths::sin,
            "cos" => maths::cos,
            "tan" => maths::tan,
            "asin" => maths::asin,
            "acos" => maths::acos,
            "atan" => maths::atan,
            "sqrt" => maths::sqrt,
            other => panic!("no kernel function called {other}"),
        };
        // The kernel function has the name of the function of the language it serves.
        let check = zeff_validation::check(name, FILE, "Python's grid");
        for (x, want) in grid.iter().zip(values.as_array().unwrap()) {
            let want = number(want.as_str().unwrap());
            held(&check, &format!("{name}({x:e})"), f(*x), want);
        }
    }
    let check = zeff_validation::check("atan2", FILE, "Python's pairs");
    for case in reference["atan2"].as_array().unwrap() {
        let (y, x, want) = (
            number(case[0].as_str().unwrap()),
            number(case[1].as_str().unwrap()),
            number(case[2].as_str().unwrap()),
        );
        held(
            &check,
            &format!("atan2({y}, {x})"),
            maths::atan2(y, x),
            want,
        );
    }
    for case in reference["pow"].as_array().unwrap() {
        let (x, y, want) = (
            number(case[0].as_str().unwrap()),
            number(case[1].as_str().unwrap()),
            number(case[2].as_str().unwrap()),
        );
        // The power is the operator `^`, which is no function of the record.
        agree(&format!("{x} ^ {y}"), zeff_numeric::pow(x, y), want);
    }
}

#[test]
fn rounding_agrees_with_python_and_the_decimal_module_exactly() {
    let reference = reference();
    let mut checked = 0;
    let check = zeff_validation::check("round", FILE, "Python's decimal places");
    for case in reference["round"].as_array().unwrap() {
        let x = number(case[0].as_str().unwrap());
        let digits = case[1].as_i64().unwrap() as i32;
        let even = number(case[2].as_str().unwrap());
        let away = number(case[3].as_str().unwrap());
        assert_eq!(
            maths::round(x, digits, RoundingMode::Even).to_bits(),
            even.to_bits(),
            "round({x:?}, {digits}) half to even: got {}, Python gives {even}",
            maths::round(x, digits, RoundingMode::Even)
        );
        assert_eq!(
            maths::round(x, digits, RoundingMode::Away).to_bits(),
            away.to_bits(),
            "round({x:?}, {digits}) half away: got {}, decimal gives {away}",
            maths::round(x, digits, RoundingMode::Away)
        );
        check.close(
            &format!("round({x:?}, digits: {digits}), half to even"),
            maths::round(x, digits, RoundingMode::Even),
            even,
            0.0,
            0.0,
        );
        check.close(
            &format!("round({x:?}, digits: {digits}), half away from zero"),
            maths::round(x, digits, RoundingMode::Away),
            away,
            0.0,
            0.0,
        );
        checked += 1;
    }
    assert!(checked > 100);
    let check = check.on("Python's significant digits");
    for case in reference["round_significant"].as_array().unwrap() {
        let x = number(case[0].as_str().unwrap());
        let sig = case[1].as_u64().unwrap() as u32;
        let want = number(case[2].as_str().unwrap());
        assert_eq!(
            maths::round_significant(x, sig, RoundingMode::Even),
            want,
            "{x} to {sig} significant digits"
        );
        check.close(
            &format!("round({x:?}, sig: {sig})"),
            maths::round_significant(x, sig, RoundingMode::Even),
            want,
            0.0,
            0.0,
        );
    }
}

#[test]
fn floored_division_agrees_with_python_exactly() {
    let reference = reference();
    let div = zeff_validation::check("div", FILE, "Python's whole numbers");
    let modulo = zeff_validation::check("mod", FILE, "Python's whole numbers");
    for case in reference["div_mod_int"].as_array().unwrap() {
        let (a, b) = (case[0].as_i64().unwrap(), case[1].as_i64().unwrap());
        let (q, r) = (case[2].as_i64(), case[3].as_i64().unwrap());
        // Python's quotient of i64::MIN by -1 does not fit an i64; the kernel says so.
        assert_eq!(maths::div_int(a, b), q, "div({a}, {b})");
        assert_eq!(maths::mod_int(a, b), Some(r), "mod({a}, {b})");
        // The whole numbers are compared as they are, above; the record takes the same two
        // figures as Floats and measures nothing between them.
        match (maths::div_int(a, b), q) {
            (Some(got), Some(want)) => {
                div.close(&format!("div({a}, {b})"), got as f64, want as f64, 0.0, 0.0);
            }
            (None, None) => div.on("edge cases").edge(
                "the smallest Int divided by -1",
                "no value in the kernel: the quotient does not fit in 64 bits",
            ),
            _ => unreachable!("the two were found equal"),
        }
        let got = maths::mod_int(a, b).expect("a remainder");
        modulo.close(&format!("mod({a}, {b})"), got as f64, r as f64, 0.0, 0.0);
    }
    let div = div.on("Python's Floats");
    let modulo = modulo.on("Python's Floats");
    for case in reference["div_mod_float"].as_array().unwrap() {
        let (a, b) = (
            number(case[0].as_str().unwrap()),
            number(case[1].as_str().unwrap()),
        );
        let (q, r) = (
            number(case[2].as_str().unwrap()),
            number(case[3].as_str().unwrap()),
        );
        assert_eq!(maths::div_float(a, b), q, "div({a}, {b})");
        div.close(
            &format!("div({a}, {b})"),
            maths::div_float(a, b),
            q,
            0.0,
            0.0,
        );
        held(
            &modulo,
            &format!("mod({a}, {b})"),
            maths::mod_float(a, b),
            r,
        );
    }
}
