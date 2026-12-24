//! The numbers of a JSON file under a declared type (release 0.11.0, step 55a3; Language
//! Reference, section 6.1).
//!
//! A number of JSON is text, with as many digits as its writer chose, and a Float holds about
//! seventeen of them. A variable that `types:` declares text or whole is therefore read from
//! the text of each number and never through a Float: declared text, every value is the text
//! the file writes, and declared whole, every number is the whole number its digits name, or
//! the first that names none is reported. Before the step both were made from the Float the
//! reader held, so that `9007199254740993` beside an identifier of twenty digits became the
//! text `9007199254740992`, and the same number declared whole beside `1.0` the Int
//! `9007199254740992`.
//!
//! The whole number a text names is held here to a second calculation, by division, where
//! the reader strips zeros: the two share no step.

use proptest::prelude::*;
use zeff_columns::json_read::{Ask, Declared, Facts, parse, read};
use zeff_columns::{Column, ColumnType, Value};

/// The values of a column, each as a test names it.
fn cells(column: &Column) -> Vec<String> {
    (0..column.len())
        .map(|row| match column.get(row) {
            None | Some(Value::Na) => "NA".to_owned(),
            Some(Value::Int(i)) => format!("{i}"),
            Some(Value::Float(x)) => format!("{x:?}"),
            Some(Value::Bool(b)) => format!("{b}"),
            Some(Value::Str(s)) => format!("\"{s}\""),
            Some(other) => format!("{other:?}"),
        })
        .collect()
}

/// A file of records of one key, `v`, each record holding the next value as it is written
/// here.
fn records(values: &[&str]) -> String {
    let records: Vec<String> = values.iter().map(|v| format!("{{\"v\": {v}}}")).collect();
    format!("[{}]", records.join(", "))
}

/// The one variable of such a file under a declaration: its type, its values and the facts.
fn declared(values: &[&str], how: Option<Declared>) -> (ColumnType, Vec<String>, Facts) {
    let text = records(values);
    let parsed = parse(&text, &Ask::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    assert_eq!(parsed.names(), ["v"]);
    let how: Vec<(usize, Declared)> = how.into_iter().map(|h| (0, h)).collect();
    let read = parsed.table(&how);
    let column = read.table.column("v").unwrap();
    (column.ty(), cells(column), read.facts)
}

#[test]
fn a_variable_declared_text_keeps_each_value_as_the_file_writes_it() {
    let values = [
        "12345678901234567890",
        "9007199254740993",
        "0.1234567890123456789",
        "1.50",
        "1E3",
        "1e+3",
        "-0",
        "-0.0",
        "1e400",
        "-1E+400",
        "5e-324",
        "2.50E-1",
        "0",
        "null",
        "true",
        "false",
        "\"007\"",
        "\"a \\\"b\\\"\"",
        "\"\"",
    ];
    let (ty, got, facts) = declared(&values, Some(Declared::Text));
    assert_eq!(ty, ColumnType::Str);
    assert_eq!(
        got,
        [
            "\"12345678901234567890\"",
            "\"9007199254740993\"",
            "\"0.1234567890123456789\"",
            "\"1.50\"",
            "\"1E3\"",
            "\"1e+3\"",
            "\"-0\"",
            "\"-0.0\"",
            "\"1e400\"",
            "\"-1E+400\"",
            "\"5e-324\"",
            "\"2.50E-1\"",
            "\"0\"",
            "NA",
            "\"true\"",
            "\"false\"",
            "\"007\"",
            "\"a \"b\"\"",
            "\"\"",
        ]
    );
    // Nothing was rounded and nothing guessed, so there is nothing to say of the variable.
    assert_eq!(
        facts,
        Facts {
            records: values.len(),
            ..Facts::default()
        }
    );
    // A variable of numbers alone, which undeclared is a Float of the nearest doubles.
    let numbers = ["12345678901234567890", "9007199254740993", "1.50"];
    let (ty, got, _) = declared(&numbers, Some(Declared::Text));
    assert_eq!(ty, ColumnType::Str);
    assert_eq!(
        got,
        [
            "\"12345678901234567890\"",
            "\"9007199254740993\"",
            "\"1.50\""
        ]
    );
    let (ty, got, _) = declared(&numbers, None);
    assert_eq!(ty, ColumnType::Float);
    assert_eq!(got, ["1.2345678901234567e19", "9007199254740992.0", "1.5"]);
}

#[test]
fn a_key_a_record_leaves_out_is_missing_under_either_declaration() {
    let text = "[{\"v\": 7, \"w\": 1}, {\"w\": 2}, {\"v\": null, \"w\": 3}]";
    for (how, ty, want) in [
        (Declared::Text, ColumnType::Str, ["\"7\"", "NA", "NA"]),
        (Declared::Whole, ColumnType::Int, ["7", "NA", "NA"]),
    ] {
        let read = parse(text, &Ask::default()).unwrap().table(&[(0, how)]);
        let v = read.table.column("v").unwrap();
        assert_eq!(v.ty(), ty);
        assert_eq!(cells(v), want);
        // The variable that is not declared is read as before.
        let w = read.table.column("w").unwrap();
        assert_eq!(
            (w.ty(), cells(w)),
            (ColumnType::Int, vec!["1".into(), "2".into(), "3".into()])
        );
    }
}

#[test]
fn a_variable_declared_whole_is_read_from_the_digits_of_each_number() {
    // Each text with the whole number it names.
    let whole: [(&str, i64); 28] = [
        ("0", 0),
        ("-0", 0),
        ("0.0", 0),
        ("-0.000", 0),
        ("0e5", 0),
        ("0.0e-7", 0),
        ("0E99999999999999999999999999", 0),
        ("0e-99999999999999999999999999", 0),
        ("12", 12),
        ("-12", -12),
        ("1.0", 1),
        ("1.000", 1),
        ("1e3", 1000),
        ("1E+3", 1000),
        ("2.50E1", 25),
        ("10e-1", 1),
        ("100e-2", 1),
        ("120.0e-1", 12),
        ("0.012e3", 12),
        ("9007199254740993", 9_007_199_254_740_993),
        ("-9007199254740993", -9_007_199_254_740_993),
        ("9007199254740993.0", 9_007_199_254_740_993),
        ("900719925474099.3e1", 9_007_199_254_740_993),
        ("9223372036854775807", i64::MAX),
        ("-9223372036854775808", i64::MIN),
        ("9.223372036854775807e18", i64::MAX),
        ("-922337203685477580800e-2", i64::MIN),
        ("1e18", 1_000_000_000_000_000_000),
    ];
    let texts: Vec<&str> = whole.iter().map(|(text, _)| *text).collect();
    let (ty, got, facts) = declared(&texts, Some(Declared::Whole));
    assert_eq!(ty, ColumnType::Int);
    let want: Vec<String> = whole.iter().map(|(_, i)| i.to_string()).collect();
    assert_eq!(got, want);
    assert!(facts.not_whole.is_empty() && facts.wide.is_empty() && facts.mixed.is_empty());
    // Each alone as well, so that no value leans on its neighbours.
    for (text, i) in whole {
        let (ty, got, _) = declared(&[text], Some(Declared::Whole));
        assert_eq!((ty, got), (ColumnType::Int, vec![i.to_string()]), "{text}");
    }
    // The fault the step mends: undeclared, the variable is a Float, and the Int made of
    // that Float was the neighbour of the number the file writes.
    let beside = ["9007199254740993", "1.0"];
    let (ty, got, _) = declared(&beside, None);
    assert_eq!(
        (ty, got),
        (
            ColumnType::Float,
            vec!["9007199254740992.0".into(), "1.0".into()]
        )
    );
    let (ty, got, _) = declared(&beside, Some(Declared::Whole));
    assert_eq!(
        (ty, got),
        (ColumnType::Int, vec!["9007199254740993".into(), "1".into()])
    );
}

#[test]
fn the_first_number_that_is_no_whole_number_an_int_holds_is_reported() {
    // Each text with whether it is a whole number beyond an Int, where otherwise it has a
    // digit after the point.
    for (text, beyond) in [
        ("2.5", false),
        ("1.50", false),
        ("1e-1", false),
        ("0.1234567890123456789", false),
        ("1.0000000000000000001", false),
        ("5e-324", false),
        ("1e-99999999999999999999999999", false),
        ("9007199254740993.5", false),
        ("123456789012345678901234567890.5", false),
        ("9223372036854775808", true),
        ("-9223372036854775809", true),
        ("12345678901234567890", true),
        ("1e19", true),
        ("1e400", true),
        ("-1E+400", true),
        ("1e99999999999999999999999999", true),
        ("9.223372036854775808e18", true),
        ("100000000000000000000.000", true),
    ] {
        // Whole numbers before it, to show that the first misfit is the one named.
        let (ty, _, facts) = declared(&["3", "null", text, "2.5"], Some(Declared::Whole));
        assert_eq!(facts.not_whole.len(), 1, "{text}");
        let first = &facts.not_whole[0];
        assert_eq!(
            (first.at, first.row, first.written.as_str(), first.beyond),
            (0, 2, text, beyond),
            "{text}"
        );
        // The variable is then read as its values give, for the table to stand.
        assert_eq!(ty, ColumnType::Float, "{text}");
    }
}

#[test]
fn a_variable_declared_whole_that_holds_other_kinds_is_read_as_its_values_give() {
    // Text among the numbers: Str, each value as the file writes it, as undeclared.
    for values in [
        vec!["9007199254740993", "\"12\"", "1.0"],
        vec!["\"a\"", "\"b\""],
        vec!["true", "false"],
        vec!["true", "1"],
    ] {
        let (ty, got, facts) = declared(&values, Some(Declared::Whole));
        let (plain_ty, plain, plain_facts) = declared(&values, None);
        assert_eq!(
            (ty, &got, &facts),
            (plain_ty, &plain, &plain_facts),
            "{values:?}"
        );
        assert!(facts.not_whole.is_empty());
    }
    // Nothing but `null`: an Int of nothing but NA.
    let (ty, got, _) = declared(&["null", "null"], Some(Declared::Whole));
    assert_eq!((ty, got), (ColumnType::Int, vec!["NA".into(), "NA".into()]));
}

#[test]
fn a_variable_of_lists_is_read_as_it_is_whatever_is_declared() {
    let text = "[{\"v\": [1, 2]}, {\"v\": [3]}, {\"v\": 4}]";
    let plain = read(text, &Ask::default()).unwrap();
    for how in [Declared::Text, Declared::Whole] {
        let got = parse(text, &Ask::default()).unwrap().table(&[(0, how)]);
        assert_eq!(got.facts, plain.facts);
        let (ours, theirs) = (
            got.table.column("v").unwrap(),
            plain.table.column("v").unwrap(),
        );
        assert_eq!(ours.ty(), theirs.ty());
        assert_eq!(cells(ours), cells(theirs));
    }
}

#[test]
fn the_codes_of_na_values_are_taken_out_before_a_declaration() {
    let text = records(&["7", "7.0", "\"7\"", "70", "12345678901234567890", "null"]);
    let ask = Ask {
        na: vec!["7".to_owned()],
        ..Ask::default()
    };
    let read = parse(&text, &ask).unwrap().table(&[(0, Declared::Text)]);
    assert_eq!(
        cells(read.table.column("v").unwrap()),
        ["NA", "NA", "NA", "\"70\"", "\"12345678901234567890\"", "NA"]
    );
    assert_eq!(read.facts.na_cells, [(0, 3)]);
}

/// Which values of a file of one key are missing under the codes given: the same with the
/// variable read as its values make it and declared text. No value of these files is `null`,
/// so each missing value is a code's, and the facts count as many.
fn missing_under(values: &[&str], codes: &[&str]) -> Vec<bool> {
    let text = records(values);
    let ask = Ask {
        na: codes.iter().map(|c| (*c).to_owned()).collect(),
        ..Ask::default()
    };
    let found = |how: &[(usize, Declared)]| -> Vec<bool> {
        let read = parse(&text, &ask).unwrap().table(how);
        let missing: Vec<bool> = cells(read.table.column("v").unwrap())
            .iter()
            .map(|c| c == "NA")
            .collect();
        let counted: usize = read.facts.na_cells.iter().map(|(_, n)| *n).sum();
        assert_eq!(counted, missing.iter().filter(|m| **m).count(), "{text}");
        missing
    };
    let plain = found(&[]);
    assert_eq!(
        found(&[(0, Declared::Text)]),
        plain,
        "declared text: {text}"
    );
    plain
}

#[test]
fn a_whole_code_takes_the_numbers_of_its_digits_and_no_neighbour() {
    // Release 0.11.0, step 55a4. 2^53 + 1 is the first whole number no Float holds, and its
    // Float is 2^53: compared as Floats, the code took the cell that holds 2^53 with it.
    assert_eq!(
        missing_under(
            &[
                "9007199254740992",
                "9007199254740993",
                "9007199254740994",
                "-9007199254740993",
                "7",
            ],
            &["9007199254740993"],
        ),
        [false, true, false, false, false]
    );
    assert_eq!(
        missing_under(
            &["-9007199254740992", "-9007199254740993", "9007199254740993"],
            &["-9007199254740993"],
        ),
        [false, true, false]
    );
    // An identifier of twenty digits, which no Int holds, beside others of its Float.
    assert_eq!(
        missing_under(
            &[
                "12345678901234567890",
                "12345678901234567891",
                "12345678901234567000",
                "-12345678901234567890",
            ],
            &["12345678901234567890"],
        ),
        [true, false, false, false]
    );
    // Of several codes, each takes its own.
    assert_eq!(
        missing_under(
            &[
                "9007199254740992",
                "9007199254740993",
                "9007199254740994",
                "9007199254740995"
            ],
            &["9007199254740993", "x", "9007199254740994"],
        ),
        [false, true, true, false]
    );
}

#[test]
fn a_whole_code_still_takes_its_number_written_another_way() {
    // A number written with a point or an exponent is compared as a Float, as before.
    assert_eq!(
        missing_under(
            &["-99", "-99.0", "-9.9e1", "-990e-1", "99", "-990", "-99.5"],
            &["-99"]
        ),
        [true, true, true, true, false, false, false]
    );
    // Zero has no sign, and a code is trimmed of the spaces at its ends.
    for code in ["0", "-0", " 0 ", "000", "-00"] {
        assert_eq!(
            missing_under(&["0", "-0", "0.0", "-0.0", "0e5", "1", "-1"], &[code]),
            [true, true, true, true, true, false, false],
            "{code}"
        );
    }
    // Zeros in front of a code change no number, and neither does a plus sign.
    assert_eq!(
        missing_under(&["7", "7.0", "70", "-7"], &["007"]),
        [true, true, false, false]
    );
    for code in ["+9007199254740993", " +009007199254740993 "] {
        assert_eq!(
            missing_under(
                &["9007199254740992", "9007199254740993", "-9007199254740993"],
                &[code]
            ),
            [false, true, false],
            "{code}"
        );
    }
    // A sign alone and digits after two signs are no number and no code of one.
    assert_eq!(
        missing_under(&["0", "7"], &["-", "+", "--7", "+-7", "7a", ""]),
        [false, false]
    );
    // A long whole number written with a point or an exponent is a Float, and is the code
    // where it reads as the Float the code reads as.
    assert_eq!(
        missing_under(
            &[
                "9007199254740993.0",
                "9007199254740992.0",
                "9.007199254740993e15",
                "9007199254740994.0",
            ],
            &["9007199254740993"],
        ),
        [true, true, true, false]
    );
    // A code that is no whole number as written is a Float, and takes each whole number that
    // reads as it.
    assert_eq!(
        missing_under(
            &[
                "10000000000000000",
                "10000000000000001",
                "10000000000000002",
                "1e16"
            ],
            &["1e16"],
        ),
        [true, true, false, true]
    );
    assert_eq!(
        missing_under(
            &["9007199254740992", "9007199254740993"],
            &["9007199254740993.0"]
        ),
        [true, true]
    );
    // A code that is no number takes no number, and a text is taken by the code it equals.
    assert_eq!(
        missing_under(&["7", "\"7\"", "\"seven\"", "\"007\""], &["seven", "007"]),
        [true, false, true, true]
    );
}

#[test]
fn a_declaration_of_one_variable_leaves_the_others_as_they_were() {
    let text = "[{\"a\": 12345678901234567890, \"b\": 12345678901234567890, \"c\": 1e400, \"d\": 1, \"e\": \"x\"}, \
                 {\"a\": 1, \"b\": 2, \"c\": 2, \"d\": true, \"e\": \"y\"}]";
    let plain = read(text, &Ask::default()).unwrap();
    let got = parse(text, &Ask::default())
        .unwrap()
        .table(&[(0, Declared::Text)]);
    for name in ["b", "c", "d", "e"] {
        let (ours, theirs) = (
            got.table.column(name).unwrap(),
            plain.table.column(name).unwrap(),
        );
        assert_eq!(
            (ours.ty(), cells(ours)),
            (theirs.ty(), cells(theirs)),
            "{name}"
        );
    }
    // Undeclared, `a` and `b` are whole numbers beyond an Int, `c` holds a number beyond a
    // Float and `d` values of two kinds. Declared text, `a` is none of these.
    assert_eq!(plain.facts.wide, [0, 1]);
    assert_eq!(got.facts.wide, [1]);
    assert_eq!(got.facts.beyond, plain.facts.beyond);
    assert_eq!(got.facts.mixed, plain.facts.mixed);
    assert_eq!(
        cells(got.table.column("a").unwrap()),
        ["\"12345678901234567890\"", "\"1\""]
    );
}

/// The number of cases of a property run: the usual number, multiplied by
/// `ZEFF_PROPERTY_MULTIPLIER` when the nightly job sets it (testing handbook, section 2.2).
fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

/// A number as JSON may write it: a sign, digits, a point with digits after it, an exponent.
#[derive(Debug, Clone)]
struct Written {
    negative: bool,
    whole: String,
    fraction: Option<String>,
    exponent: Option<(char, &'static str, u32)>,
}

impl Written {
    fn text(&self) -> String {
        let mut text = String::new();
        if self.negative {
            text.push('-');
        }
        text.push_str(&self.whole);
        if let Some(fraction) = &self.fraction {
            text.push('.');
            text.push_str(fraction);
        }
        if let Some((letter, sign, power)) = &self.exponent {
            text.push(*letter);
            text.push_str(sign);
            text.push_str(&power.to_string());
        }
        text
    }

    /// The whole number the text names, by a second way: the digits as one integer, times a
    /// power of ten or divided by one, the division showing a fraction by its remainder.
    /// `Err(true)` is a whole number beyond an Int and `Err(false)` a number that is not
    /// whole.
    fn names(&self) -> Result<i64, bool> {
        let digits = format!("{}{}", self.whole, self.fraction.as_deref().unwrap_or(""));
        let integer: u128 = digits.parse().expect("at most 37 digits");
        let power = match &self.exponent {
            Some((_, "-", power)) => -i64::from(*power),
            Some((_, _, power)) => i64::from(*power),
            None => 0,
        } - self.fraction.as_ref().map_or(0, |f| f.len() as i64);
        if integer == 0 {
            return Ok(0);
        }
        let magnitude: u128 = if power >= 0 {
            // More than 19 digits in all is beyond an Int, and 10^19 fits the arithmetic.
            if integer.to_string().len() as i64 + power > 19 {
                return Err(true);
            }
            integer * 10u128.pow(power as u32)
        } else {
            let power = (-power) as u32;
            if power > 38 {
                // A divisor larger than any integer of 37 digits: a fraction is left.
                return Err(false);
            }
            let divisor = 10u128.pow(power);
            if !integer.is_multiple_of(divisor) {
                return Err(false);
            }
            integer / divisor
        };
        let signed = if self.negative {
            -(i128::try_from(magnitude).map_err(|_| true)?)
        } else {
            i128::try_from(magnitude).map_err(|_| true)?
        };
        i64::try_from(signed).map_err(|_| true)
    }
}

fn written() -> impl Strategy<Value = Written> {
    let whole = prop_oneof![
        Just("0".to_owned()),
        "[1-9][0-9]{0,24}",
        // Around the largest Int, where one digit decides.
        "92233720368547758[0-9]{2}",
        "[1-9]0{0,20}",
    ];
    let fraction = prop::option::of(prop_oneof!["[0-9]{1,12}", "0{1,12}", "[0-9]{0,4}0{1,8}"]);
    let exponent = prop::option::of((
        prop_oneof![Just('e'), Just('E')],
        prop_oneof![Just(""), Just("+"), Just("-")],
        0u32..26,
    ));
    (any::<bool>(), whole, fraction, exponent).prop_map(|(negative, whole, fraction, exponent)| {
        Written {
            negative,
            whole,
            fraction,
            exponent,
        }
    })
}

/// A whole number in disguise: its digits with the point moved left and an exponent that
/// moves it back, zeros after it, and either letter.
fn disguised() -> impl Strategy<Value = (i64, String)> {
    (
        any::<i64>(),
        0usize..24,
        0usize..6,
        any::<bool>(),
        any::<bool>(),
    )
        .prop_map(|(value, moved, zeros, capital, plus)| {
            let digits = value.unsigned_abs().to_string();
            // Zeros in front, so that the point has digits to pass.
            let padded = format!("{}{digits}", "0".repeat(moved));
            let (before, after) = padded.split_at(padded.len() - moved);
            // JSON writes no zero in front of a digit: one zero alone before the point.
            let before = before.trim_start_matches('0');
            let before = if before.is_empty() { "0" } else { before };
            let mut text = String::new();
            if value < 0 {
                text.push('-');
            }
            text.push_str(before);
            if moved > 0 || zeros > 0 {
                text.push('.');
                text.push_str(after);
                text.push_str(&"0".repeat(zeros));
                if after.is_empty() && zeros == 0 {
                    text.push('0');
                }
            }
            if moved > 0 {
                text.push(if capital { 'E' } else { 'e' });
                if plus {
                    text.push('+');
                }
                text.push_str(&moved.to_string());
            }
            (value, text)
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(512)))]

    /// Declared text, a number is the text the file writes, whatever it is.
    #[test]
    fn a_number_declared_text_is_its_own_text(numbers in prop::collection::vec(written(), 1..6)) {
        let texts: Vec<String> = numbers.iter().map(Written::text).collect();
        let values: Vec<&str> = texts.iter().map(String::as_str).collect();
        let (ty, got, facts) = declared(&values, Some(Declared::Text));
        prop_assert_eq!(ty, ColumnType::Str);
        let want: Vec<String> = texts.iter().map(|t| format!("\"{t}\"")).collect();
        prop_assert_eq!(got, want);
        prop_assert_eq!(facts, Facts { records: texts.len(), ..Facts::default() });
    }

    /// Declared whole, a number is the whole number the second calculation gives, or it is
    /// reported with the kind of misfit the second calculation finds.
    #[test]
    fn a_number_declared_whole_is_the_whole_number_its_text_names(number in written()) {
        let text = number.text();
        let (ty, got, facts) = declared(&[text.as_str()], Some(Declared::Whole));
        match number.names() {
            Ok(value) => {
                prop_assert_eq!(ty, ColumnType::Int, "{}", &text);
                prop_assert_eq!(got, vec![value.to_string()], "{}", &text);
                prop_assert!(facts.not_whole.is_empty(), "{}", &text);
            }
            Err(beyond) => {
                prop_assert_eq!(facts.not_whole.len(), 1, "{}", &text);
                let first = &facts.not_whole[0];
                prop_assert_eq!(
                    (first.row, first.written.as_str(), first.beyond),
                    (0, text.as_str(), beyond),
                    "{}", &text
                );
            }
        }
    }

    /// Any Int, written with its point moved and an exponent, is that Int again when its
    /// variable is declared whole, and its own text when declared text.
    #[test]
    fn a_whole_number_in_disguise_is_itself((value, text) in disguised()) {
        let (ty, got, facts) = declared(&[text.as_str()], Some(Declared::Whole));
        prop_assert_eq!(ty, ColumnType::Int, "{}", &text);
        prop_assert_eq!(got, vec![value.to_string()], "{}", &text);
        prop_assert!(facts.not_whole.is_empty(), "{}", &text);
        let (_, got, _) = declared(&[text.as_str()], Some(Declared::Text));
        prop_assert_eq!(got, vec![format!("\"{text}\"")]);
    }

    /// A variable of Ints written plainly is the same under a declaration of whole as with
    /// none, and declared text it is their digits.
    /// A code written as a whole number takes a number written as a whole number where the
    /// two are equal, and no other, however near: both are held here as integers of 128
    /// bits, which hold thirty digits exactly, and the reader compares their digits.
    #[test]
    fn a_whole_code_takes_a_whole_number_only_where_the_two_are_equal(
        digits in prop_oneof!["[1-9][0-9]{0,29}", "9007199254740[0-9]{3}", "1[0-9]{19}", Just("0".to_owned())],
        negative in any::<bool>(),
        steps in prop::collection::vec(
            prop_oneof![Just(0i128), Just(1i128), Just(-1i128), Just(2i128), -300i128..300, any::<i64>().prop_map(i128::from)],
            1..6,
        ),
        flips in prop::collection::vec(any::<bool>(), 6),
        zeros in 0usize..3,
        spaces in 0usize..2,
        plus in any::<bool>(),
    ) {
        let code: i128 = digits.parse().unwrap();
        let code = if negative { -code } else { code };
        let numbers: Vec<i128> = steps
            .iter()
            .zip(&flips)
            .map(|(step, flip)| if *flip { -(code + step) } else { code + step })
            .collect();
        let texts: Vec<String> = numbers.iter().map(i128::to_string).collect();
        let values: Vec<&str> = texts.iter().map(String::as_str).collect();
        // The code as a script may give it: a plus sign, zeros in front and spaces at its
        // ends.
        let written = format!(
            "{}{}{}{}{}",
            " ".repeat(spaces),
            if code < 0 { "-" } else if plus { "+" } else { "" },
            "0".repeat(zeros),
            code.unsigned_abs(),
            " ".repeat(spaces)
        );
        let want: Vec<bool> = numbers.iter().map(|n| *n == code).collect();
        prop_assert_eq!(missing_under(&values, &[&written]), want, "code {} numbers {:?}", written, texts);
    }

    #[test]
    fn plain_whole_numbers_are_the_same_declared_or_not(values in prop::collection::vec(any::<i64>(), 1..8)) {
        let texts: Vec<String> = values.iter().map(i64::to_string).collect();
        let values: Vec<&str> = texts.iter().map(String::as_str).collect();
        let whole = declared(&values, Some(Declared::Whole));
        let plain = declared(&values, None);
        prop_assert_eq!((whole.0, &whole.1), (ColumnType::Int, &texts));
        prop_assert_eq!((plain.0, &plain.1), (ColumnType::Int, &texts));
        let (_, got, _) = declared(&values, Some(Declared::Text));
        prop_assert_eq!(got, texts.iter().map(|t| format!("\"{t}\"")).collect::<Vec<_>>());
    }
}
