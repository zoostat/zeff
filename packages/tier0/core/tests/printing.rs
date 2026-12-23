//! `print` of a Float against R's default printing (release 0.11.0, step 55a; open decision
//! #334, item 1; Language Reference, section 3.8). The reference is R's
//! `tests/reference/r/printing.json`: some five hundred numbers, each with the text R 4.6.0
//! prints for it at its seven significant digits. Where R writes the number plainly, and where
//! both write an exponent (below 1e-4 and from 1e15), the engine's text is R's to the letter.
//! Between those bounds R writes an exponent whenever that is the shorter text, `1e+05` or
//! `1.414214e+12`, and Zeff never does: such a number is held to R's seven digits in its plain
//! form, and entered in the validation record as an edge case. The properties hold the printer
//! on a number of any size: seven digits and no more, read back within half a unit of the
//! seventh, the same text for a number and its negative, and an order that printing keeps.

use proptest::prelude::*;
use serde_json::Value as Json;
use zeff_core::display::{FLOAT_DIGITS, format_float};
use zeff_testkit::{root, run};

/// The reference file of these tests, as the validation record names it.
const FILE: &str = "r/printing.json";

fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

/// A number written so that the script reads it back exactly.
fn literal(x: f64) -> String {
    if x.fract() == 0.0 && x.abs() < 1e15 {
        format!("{x:.1}")
    } else {
        format!("{x:e}")
    }
}

/// The number a printed text reads as.
fn read(text: &str) -> f64 {
    text.parse()
        .unwrap_or_else(|_| panic!("not a number: {text}"))
}

/// A number rounded to seven significant digits, as a number.
fn at_seven(x: f64) -> f64 {
    read(&format!("{x:.6e}"))
}

/// The digits of a printed number that count: without its sign, its point, its exponent and
/// the zeros that only place the point.
fn significant(text: &str) -> usize {
    let mantissa = text.split('e').next().unwrap_or(text);
    mantissa
        .chars()
        .filter(char::is_ascii_digit)
        .skip_while(|c| *c == '0')
        .count()
}

#[test]
fn a_float_prints_as_r_prints_it() {
    assert_eq!(FLOAT_DIGITS, 7);
    let text = std::fs::read_to_string(root().join("tests/reference/r/printing.json")).unwrap();
    let r: Json = serde_json::from_str(&text).unwrap();
    let cases: Vec<(f64, String)> = r["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|case| {
            (
                read(case["x"].as_str().unwrap()),
                case["printed"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert!(cases.len() >= 480, "{} cases", cases.len());
    let script: String = cases
        .iter()
        .map(|(x, _)| format!("print({})\n", literal(*x)))
        .collect();
    let outcome = run(&script);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let lines: Vec<&str> = outcome.output.stdout.lines().collect();
    assert_eq!(lines.len(), cases.len());
    let (mut same, mut plain_below, mut plain_above) = (0, 0, 0);
    for ((x, in_r), line) in cases.iter().zip(&lines) {
        // What a script prints is what the printer gives.
        assert_eq!(*line, format_float(*x), "{x:e}");
        if !in_r.contains('e') || line.contains('e') {
            // R writes the number plainly, or both write an exponent: the same text.
            assert_eq!(line, in_r, "{x:e}");
            same += 1;
            continue;
        }
        // R writes an exponent and Zeff does not, which Zeff does only from 1e-4 up to 1e15.
        assert!(
            (1e-4..1e15).contains(&x.abs()),
            "{x:e}: Zeff {line}, R {in_r}"
        );
        if x.abs() < 1e7 {
            // The same seven digits, written plainly: `100000` for R's `1e+05`.
            assert_eq!(read(line), read(in_r), "{x:e}: Zeff {line}, R {in_r}");
            plain_below += 1;
        } else {
            // From ten million every digit before the point is kept, and R's seven digits
            // are those of that whole number: `1414213562373` for R's `1.414214e+12`.
            assert_eq!(*line, format!("{x:.0}"), "{x:e}");
            assert_eq!(
                at_seven(read(line)),
                read(in_r),
                "{x:e}: Zeff {line}, R {in_r}"
            );
            plain_above += 1;
        }
    }
    assert!(same > 250 && plain_below > 3 && plain_above > 50);
    let record = zeff_validation::check("print", FILE, "R's set of numbers");
    record.agreed("the text printed, R's to the letter", same);
    record.edge(
        "a number from 1e-4 up to ten million that R writes with an exponent",
        &format!(
            "written plainly with R's seven digits, `100000` where R writes `1e+05` ({plain_below} numbers of the set)"
        ),
    );
    record.edge(
        "a number from ten million up to 1e15 that R writes with an exponent",
        &format!(
            "written plainly with every digit before the point, `1414213562373` where R writes `1.414214e+12` ({plain_above} numbers of the set)"
        ),
    );
}

/// A number that stands exactly between two figures of seven digits goes to the one whose last
/// digit is even, since the rounding is of the exact value the Float holds. R 4.6.0 gives the
/// same digits on the machine the references are made on, two of them in its exponent form
/// (`1e+06` and `1e+07`). Ties are left out of the reference file, where the count of digits R
/// settles on may differ between platforms.
#[test]
fn a_tie_at_the_seventh_digit_goes_to_the_even_digit() {
    for (x, printed) in [
        (123_456.75, "123456.8"),
        (100_000.25, "100000.2"),
        (100_000.75, "100000.8"),
        (1_234_565.5, "1234566"),
        (1_234_566.5, "1234566"),
        (1_234_567.5, "1234568"),
        (1_000_000.5, "1000000"),
        (1_000_001.5, "1000002"),
        (9_999_999.5, "10000000"),
        (0.5, "0.5"),
        (2.5, "2.5"),
    ] {
        assert_eq!(format_float(x), printed, "{x}");
        assert_eq!(format_float(-x), format!("-{printed}"), "{x}");
    }
    zeff_validation::check(
        "print",
        zeff_validation::STORED,
        "ties of the seventh digit",
    )
    .edge(
        "a number exactly between two figures of seven digits",
        "the figure whose last digit is even, 123456.8 for 123456.75 and 100000.2 for 100000.25",
    );
}

/// A finite number of any size and either sign: a mantissa and a power of ten.
fn any_size() -> impl Strategy<Value = f64> {
    (1.0f64..10.0, -300i32..300, any::<bool>()).prop_map(|(mantissa, power, negative)| {
        let x = mantissa * 10f64.powi(power);
        if negative { -x } else { x }
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(2000)))]

    #[test]
    fn a_printed_float_has_seven_digits_and_reads_back_within_half_a_unit(x in any_size()) {
        let text = format_float(x);
        let back = read(&text);
        // An exponent below 1e-4 and from 1e15, by the number as printed, and nowhere else.
        prop_assert_eq!(text.contains('e'), !(1e-4..1e15).contains(&back.abs()), "{}", text);
        let mantissa = text.split('e').next().unwrap_or(&text);
        if mantissa.contains('.') {
            // No zero is printed that says nothing.
            prop_assert!(!mantissa.ends_with('0') && !mantissa.ends_with('.'), "{}", text);
        }
        if text.contains('e') || back.abs() < 1e7 {
            // Seven digits at most, and the number printed within half a unit of the seventh,
            // which is never more than five parts in ten million of the number.
            prop_assert!(significant(&text) <= FLOAT_DIGITS, "{}", text);
            prop_assert!((back - x).abs() <= 5e-7 * x.abs() * (1.0 + 1e-9), "{} for {:e}", text, x);
        } else {
            // From ten million, the nearest whole number with every digit.
            prop_assert!(!text.contains('.'), "{}", text);
            prop_assert!((back - x).abs() <= 0.5, "{} for {:e}", text, x);
        }
        // Printing what was printed changes nothing.
        prop_assert_eq!(format_float(back), text.clone());
        // A number and its negative print alike.
        let other = format_float(-x);
        if x > 0.0 {
            prop_assert_eq!(other, format!("-{text}"));
        } else {
            prop_assert_eq!(format!("-{other}"), text);
        }
    }

    #[test]
    fn printing_keeps_the_order_of_two_numbers(a in any_size(), b in any_size()) {
        let (low, high) = if a <= b { (a, b) } else { (b, a) };
        prop_assert!(read(&format_float(low)) <= read(&format_float(high)), "{:e} and {:e}", low, high);
    }

    #[test]
    fn a_neighbour_in_the_seventh_digit_prints_apart(mantissa in 1_000_000u32..9_999_999, power in -10i32..3) {
        // Two numbers one unit of the seventh digit apart print as two texts, and each as itself.
        let scale = 10f64.powi(power);
        let (a, b) = (f64::from(mantissa) * scale, f64::from(mantissa + 1) * scale);
        prop_assert_ne!(format_float(a), format_float(b));
        prop_assert_eq!(at_seven(read(&format_float(a))), at_seven(a));
    }
}
