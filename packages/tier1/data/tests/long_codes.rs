//! A missing-value code that is a long whole number (release 0.11.0, step 55a4; Language
//! Reference, section 6.1).
//!
//! A code of `na_values:` was matched to a cell as a Float, and a Float holds about sixteen
//! digits. A code that is a long whole number therefore also read its neighbours as missing:
//! `na_values: [9007199254740993]` read the cell `9007199254740992` as missing too, in a CSV
//! file in every release from 0.1.0 to 0.10.0 and in the JSON reader new in 0.11.0. An
//! identifier of nineteen digits given as a code took with it every identifier within a
//! hundred or so of it.
//!
//! A code and a cell that are both written as whole numbers are now compared by their
//! digits. Any other two numbers are compared as Floats, as before, so that `-99` is also
//! `-99.0` and `7` is also `7e0`. A cell of a workbook holds a Float and no text, and is
//! compared as one.
//!
//! R's `read.csv` and `readr` compare a code with a cell as text (`na.strings`, `na`), so they
//! too keep the neighbour, and they do not read `-99.0` as the code `-99`.

use proptest::prelude::*;
use zeff_testkit::run_with;

/// What a script prints, each line a value: the script ends in a column, which prints its
/// heading and then a value a line.
fn column(files: &[(&str, &[u8])], script: &str) -> Vec<String> {
    let outcome = run_with(files, script);
    assert_eq!(outcome.exit_code, 0, "{script}\n{}", outcome.output.stderr);
    // The values the column holds, whatever the layout it prints in.
    let mut lines = zeff_testkit::spread(&outcome.output.stdout).into_iter();
    let heading = lines.next().unwrap_or_default();
    assert!(heading.starts_with("Column<"), "{script}\n{heading}");
    lines.collect()
}

/// A reader of text, with the cells of one variable `x` written as its file writes them.
struct Written {
    format: &'static str,
    path: &'static str,
    bytes: Vec<u8>,
    /// The options that read the file, before the cleaning options.
    options: &'static str,
}

/// Whether JSON can write the text as a number: a minus sign or none, digits with no zero in
/// front of another digit, and then a point with digits, an exponent, both or neither.
fn json_number(text: &str) -> bool {
    let digits_of = |text: &str| {
        text.find(|c: char| !c.is_ascii_digit())
            .unwrap_or(text.len())
    };
    let rest = text.strip_prefix('-').unwrap_or(text);
    let (whole, rest) = rest.split_at(digits_of(rest));
    if whole.is_empty() || (whole.len() > 1 && whole.starts_with('0')) {
        return false;
    }
    let rest = match rest.strip_prefix('.') {
        Some(after) if digits_of(after) > 0 => &after[digits_of(after)..],
        Some(_) => return false,
        None => rest,
    };
    match rest.strip_prefix(['e', 'E']) {
        Some(after) => {
            let digits = after.strip_prefix(['-', '+']).unwrap_or(after);
            !digits.is_empty() && digits_of(digits) == digits.len()
        }
        None => rest.is_empty(),
    }
}

/// The same cells in a CSV file, tab-separated text, fixed-width text, a JSON file and JSON
/// Lines. A cell that JSON cannot write as a number, such as `007` or `+7`, is left out of
/// the two JSON files.
fn written(cells: &[&str]) -> Vec<(Written, Vec<usize>)> {
    let all: Vec<usize> = (0..cells.len()).collect();
    let in_json: Vec<usize> = all
        .iter()
        .copied()
        .filter(|at| json_number(cells[*at]))
        .collect();
    assert!(
        in_json.len() >= 2,
        "two numbers at least for a file of JSON Lines: {cells:?}"
    );
    let json_cells: Vec<&str> = in_json.iter().map(|at| cells[*at]).collect();
    vec![
        (
            Written {
                format: "CSV",
                path: "data/c.csv",
                bytes: format!("x\n{}\n", cells.join("\n")).into_bytes(),
                options: "",
            },
            all.clone(),
        ),
        (
            Written {
                format: "tab-separated text",
                path: "data/c.tsv",
                bytes: format!(
                    "id\tx\n{}\n",
                    cells
                        .iter()
                        .map(|c| format!("1\t{c}"))
                        .collect::<Vec<_>>()
                        .join("\n")
                )
                .into_bytes(),
                options: "",
            },
            all.clone(),
        ),
        (
            Written {
                format: "fixed-width text",
                path: "data/c.txt",
                bytes: cells
                    .iter()
                    .map(|c| format!("{c:<28}ab\n"))
                    .collect::<String>()
                    .into_bytes(),
                options: "widths: [28, 2], names: [\"x\", \"tail\"], ",
            },
            all,
        ),
        (
            Written {
                format: "JSON",
                path: "data/c.json",
                bytes: format!(
                    "[{}]\n",
                    json_cells
                        .iter()
                        .map(|c| format!("{{\"x\": {c}}}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
                .into_bytes(),
                options: "",
            },
            in_json.clone(),
        ),
        (
            Written {
                format: "JSON Lines",
                path: "data/c.jsonl",
                bytes: json_cells
                    .iter()
                    .map(|c| format!("{{\"x\": {c}}}\n"))
                    .collect::<String>()
                    .into_bytes(),
                options: "",
            },
            in_json,
        ),
    ]
}

/// Holds that `codes`, as a script writes them, read as missing exactly the cells marked,
/// in every reader of text, with the variable as its values make it and declared `Str`.
fn holds(codes: &str, cells: &[(&str, bool)]) {
    let texts: Vec<&str> = cells.iter().map(|(text, _)| *text).collect();
    for (file, rows) in written(&texts) {
        let want: Vec<String> = rows.iter().map(|at| cells[*at].1.to_string()).collect();
        for types in ["", "types: {x: Str}, "] {
            let script = format!(
                "let d = import(\"{}\", {}{types}na_values: {codes})\nd.add(m = is_missing(x))[\"m\"]\n",
                file.path, file.options
            );
            let got = column(&[(file.path, &file.bytes)], &script);
            assert_eq!(got, want, "{}, {types}codes {codes}", file.format);
        }
    }
}

/// Records an edge case of the step for every reader of text.
fn edge(case: &str, holds: &str) {
    for format in [
        "CSV",
        "tab-separated text",
        "fixed-width text",
        "JSON",
        "JSON Lines",
    ] {
        zeff_validation::check("import", zeff_validation::STORED, "missing-value codes")
            .on(format)
            .edge(case, holds);
    }
}

#[test]
fn a_whole_code_reads_as_missing_the_cells_of_its_digits_and_no_neighbour() {
    // 2^53 + 1 is the first whole number no Float holds: its Float is 2^53.
    holds(
        "[9007199254740993]",
        &[
            ("9007199254740992", false),
            ("9007199254740993", true),
            ("9007199254740994", false),
            ("-9007199254740993", false),
            ("7", false),
        ],
    );
    holds(
        "[-9007199254740993]",
        &[
            ("-9007199254740992", false),
            ("-9007199254740993", true),
            ("9007199254740993", false),
        ],
    );
    // An identifier of nineteen digits, which an Int holds: its Float is shared by every
    // whole number within about a hundred of it.
    holds(
        "[1234567890123456789]",
        &[
            ("1234567890123456788", false),
            ("1234567890123456789", true),
            ("1234567890123456790", false),
            ("1234567890123456768", false),
        ],
    );
    edge(
        "a code that is a whole number beyond 2^53, 9007199254740993 or an identifier of nineteen digits, beside the cells that share its Float",
        "the cell that holds the code is NA, and its neighbours keep their values",
    );
}

#[test]
fn the_helper_knows_a_number_of_json() {
    for number in [
        "0", "-0", "7", "-99", "1.50", "1e3", "-9.9E+1", "0.5", "10", "1E-2",
    ] {
        assert!(json_number(number), "{number}");
    }
    for other in [
        "", "-", "+7", "007", "-00", "1.", ".5", "1e", "1e+", "7a", "- 7", "0x0", "--7",
    ] {
        assert!(!json_number(other), "{other}");
    }
}

#[test]
fn a_sign_spaces_and_zeros_in_front_change_no_whole_number() {
    // A code given with spaces at its ends, with a plus sign or with zeros in front is the
    // whole number it writes, and so is a cell.
    for codes in [
        "[\" 9007199254740993 \"]",
        "[\"+9007199254740993\"]",
        "[\"009007199254740993\"]",
    ] {
        holds(
            codes,
            &[
                ("9007199254740992", false),
                ("9007199254740993", true),
                ("+9007199254740993", true),
                ("+9007199254740992", false),
                ("0009007199254740993", true),
                ("0009007199254740992", false),
                ("-9007199254740993", false),
            ],
        );
    }
    // A text that is no number is no code's, and a plus sign makes none of a number.
    holds(
        "[\"0\", \"7\"]",
        &[
            ("-", false),
            ("+", false),
            ("7a", false),
            ("--7", false),
            ("- 7", false),
            ("0x0", false),
            ("+7", true),
            ("+0", true),
            ("7", true),
            ("70", false),
        ],
    );
    edge(
        "a long whole code with spaces at its ends, a plus sign or zeros in front, beside cells written so",
        "the cells of its number are NA, and their neighbours keep their values",
    );
}

#[test]
fn an_identifier_of_twenty_digits_given_as_text_reads_its_own_cells_as_missing() {
    // No Int holds twenty digits and the language refuses the literal, so the code is text.
    holds(
        "[\"12345678901234567890\"]",
        &[
            ("12345678901234567890", true),
            ("12345678901234567891", false),
            ("12345678901234567000", false),
            ("5", false),
        ],
    );
    edge(
        "an identifier of twenty digits given as a code in text, beside others that share its Float",
        "the cells that hold it are NA, and the others keep their values",
    );
}

#[test]
fn a_whole_code_still_reads_the_same_number_written_otherwise() {
    // What the option has always done, held beside the correction.
    holds(
        "[-99]",
        &[
            ("-99", true),
            ("-99.0", true),
            ("-9.9e1", true),
            ("-099", true),
            ("99", false),
            ("-990", false),
        ],
    );
    holds(
        "[7]",
        &[
            ("7", true),
            ("7.0", true),
            ("7e0", true),
            ("007", true),
            ("70", false),
            ("-7", false),
        ],
    );
    // Zero has no sign, however it is written.
    holds(
        "[0]",
        &[
            ("0", true),
            ("-0", true),
            ("0.0", true),
            ("-0.0", true),
            ("00", true),
            ("1", false),
        ],
    );
    // A long whole number written with a point is compared as a Float, as any number with a
    // point is: it is the code, and so is its neighbour written so.
    holds(
        "[9007199254740993]",
        &[
            ("9007199254740993.0", true),
            ("9007199254740992.0", true),
            ("9007199254740992", false),
        ],
    );
    edge(
        "a whole code beside the same number written with a point, an exponent or zeros in front, and zero written 0, -0, 0.0 and 00",
        "each is NA, as before the correction",
    );
}

#[test]
fn a_code_that_is_a_float_is_compared_as_a_float() {
    // A Float of 1e16 or more is written with an exponent, `1e16`, and is no whole number as
    // written: it names every cell that reads as that Float.
    holds(
        "[1e16]",
        &[
            ("10000000000000000", true),
            ("10000000000000001", true),
            ("1e16", true),
            ("10000000000000002", false),
        ],
    );
    // The same beside a code that is a whole number, each compared in its own way.
    holds(
        "[\"1e16\", \"7\", \"9007199254740993\"]",
        &[
            ("10000000000000000", true),
            ("10000000000000001", true),
            ("10000000000000002", false),
            ("7", true),
            ("7.0", true),
            ("9007199254740993", true),
            ("9007199254740992", false),
        ],
    );
    // Below 1e16 a whole Float is written as its digits, and names the cells of those digits.
    holds(
        "[9007199254740992.0]",
        &[
            ("9007199254740992", true),
            ("9007199254740993", false),
            ("9007199254740992.0", true),
        ],
    );
    edge(
        "a code given as a Float, 1e16, beside whole numbers that read as that Float",
        "each cell that reads as the Float is NA, since a code written with an exponent is a Float",
    );
}

#[test]
fn grouped_digits_are_compared_as_the_whole_numbers_they_are() {
    let csv = b"x,y\n\"9,007,199,254,740,992\",1\n\"9,007,199,254,740,993\",2\n9007199254740993,3\n\"9,007,199,254,740,994\",4\n";
    let files: &[(&str, &[u8])] = &[("data/g.csv", csv)];
    for codes in ["[9007199254740993]", "[\"9,007,199,254,740,993\"]"] {
        assert_eq!(
            column(
                files,
                &format!(
                    "let d = import(\"data/g.csv\", thousands: \",\", na_values: {codes})\nd.add(m = is_missing(x))[\"m\"]\n"
                )
            ),
            ["false", "true", "true", "false"],
            "{codes}"
        );
    }
    // The cells that stay are the whole numbers the file holds, to the last digit.
    assert_eq!(
        column(
            files,
            "import(\"data/g.csv\", thousands: \",\", na_values: [9007199254740993])[\"x\"]\n"
        ),
        ["9007199254740992", "NA", "NA", "9007199254740994"]
    );
    zeff_validation::check("import", zeff_validation::STORED, "missing-value codes")
        .on("CSV")
        .edge(
            "a long whole code beside cells of grouped digits, with `thousands:`",
            "the cells of its digits are NA, grouped or not, and their neighbours keep their values",
        );
}

#[test]
fn a_cell_of_a_workbook_is_a_float_and_is_compared_as_one() {
    // A workbook's cell holds a number of about fifteen digits and no text. The cell written
    // from 9007199254740992 reads as that Float, and so does the code 9007199254740993.
    let script = "let d = frame(x = [9007199254740992, 9007199254740994, 7])\n\
                  d.save(\"output/w.xlsx\")\n\
                  import(\"output/w.xlsx\", na_values: [9007199254740993]).add(m = is_missing(x))[\"m\"]\n";
    assert_eq!(column(&[], script), ["true", "false", "false"]);
    zeff_validation::check("import", zeff_validation::STORED, "missing-value codes")
        .on("Excel")
        .edge(
            "a long whole code beside a cell of a workbook that holds its nearest Float",
            "the cell is NA, since a cell of a workbook holds a Float and no digits",
        );
}

fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

/// A whole number of up to thirty digits and one near it: the same, a neighbour, or another.
fn near_pairs() -> impl Strategy<Value = (i128, i128)> {
    (
        prop_oneof!["[1-9][0-9]{0,29}", "9007199254740[0-9]{3}", "1[0-9]{19}"],
        any::<bool>(),
        prop_oneof![
            Just(0i128),
            Just(0i128),
            Just(1i128),
            Just(-1i128),
            Just(2i128),
            -200i128..200,
            any::<i64>().prop_map(i128::from),
        ],
        any::<bool>(),
    )
        .prop_map(|(digits, negative, step, flip)| {
            let code: i128 = digits.parse().unwrap();
            let code = if negative { -code } else { code };
            let cell = if flip { -(code + step) } else { code + step };
            (code, cell)
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(24)))]

    /// A code that is a whole number reads a cell written as a whole number as missing
    /// where the two are the same number, and nowhere else, however close the two are. The
    /// test compares them as integers of 128 bits, which hold thirty digits exactly.
    #[test]
    fn a_whole_code_names_a_whole_cell_only_where_the_two_are_equal(
        pairs in prop::collection::vec(near_pairs(), 1..4),
        zeros in 0usize..3,
        plus in any::<bool>(),
    ) {
        let (code, _) = pairs[0];
        let cells: Vec<i128> = pairs.iter().map(|(_, cell)| *cell).chain([code]).collect();
        let want: Vec<String> = cells.iter().map(|cell| (*cell == code).to_string()).collect();
        let texts: Vec<String> = cells.iter().map(i128::to_string).collect();
        // Zeros in front of the digits and a plus sign change no number, in a file of text.
        let padded: Vec<String> = cells
            .iter()
            .map(|cell| {
                let sign = if *cell < 0 { "-" } else if plus { "+" } else { "" };
                format!("{sign}{}{}", "0".repeat(zeros), cell.unsigned_abs())
            })
            .collect();
        let csv = format!("x\n{}\n", padded.join("\n"));
        let json = format!(
            "[{}]\n",
            texts.iter().map(|c| format!("{{\"x\": {c}}}")).collect::<Vec<_>>().join(", ")
        );
        let lines: String = texts.iter().map(|c| format!("{{\"x\": {c}}}\n")).collect();
        // A file of JSON Lines of one record is read from step 55a5: two records at least.
        let lines = format!("{lines}{{\"x\": null}}\n");
        let mut want_lines = want.clone();
        want_lines.push("true".to_owned());
        for (path, bytes, want) in [
            ("data/p.csv", csv.as_bytes(), &want),
            ("data/p.json", json.as_bytes(), &want),
            ("data/p.jsonl", lines.as_bytes(), &want_lines),
        ] {
            for types in ["", "types: {x: Str}, "] {
                let script = format!(
                    "let d = import(\"{path}\", {types}na_values: [\"{code}\"])\nd.add(m = is_missing(x))[\"m\"]\n"
                );
                let got = column(&[(path, bytes)], &script);
                prop_assert_eq!(&got, want, "{} {} code {} cells {:?}", path, types, code, &texts);
            }
        }
    }
}
