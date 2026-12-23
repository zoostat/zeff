//! A number that becomes text as a value (release 0.11.0, step 55a2; Language Reference,
//! section 3.7: a Float as text is the shortest text that reads back to the same number).
//!
//! Three places of `import` made such a text through the printer of section 3.8, which rounds
//! to seven significant digits (six until 0.11.0) and is for a reader's eye: a missing-value
//! code given as a number, a number of a workbook or of a JSON file whose column is declared
//! `Str`, and a number in a workbook column of more than one kind. The first was a wrong
//! result in every release from 0.1.0 to 0.10.0: `na_values: [-9999.9999]` read the cells
//! that hold -10000 as missing and kept those that hold -9999.9999. The other two are of
//! readers new in 0.11.0. Each is now the text `to(x, Str)` gives.
//!
//! The workbook's numbers read as text are held to what R's `readxl` gives for the same cells
//! (`tests/reference/r/excel_read.R`, `col_types = "text"`): the same text, but that R writes
//! an exponent as `1e+300` and Zeff as `1e300`.

use proptest::prelude::*;
use serde_json::Value as Json;
use zeff_core::display::format_float;
use zeff_core::types::float_text;
use zeff_testkit::{root, run_with};

/// The reference file of the workbook's cells, as the validation record names it.
const REFERENCE: &str = "r/excel_read.json";

fn workbook(name: &str) -> Vec<u8> {
    let path = root().join("tests/reference/r/workbooks").join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// What a script prints, each line a value: the script ends in a column, which prints its
/// heading and then a value a line.
fn column(files: &[(&str, &[u8])], script: &str) -> Vec<String> {
    let outcome = run_with(files, script);
    assert_eq!(outcome.exit_code, 0, "{script}\n{}", outcome.output.stderr);
    let mut lines = outcome.output.stdout.lines();
    let heading = lines.next().unwrap_or_default();
    assert!(heading.starts_with("Column<"), "{script}\n{heading}");
    lines.map(str::to_owned).collect()
}

/// The five cells of every file below: two codes of more than seven significant digits, the
/// number each prints as, and a number that is neither.
const CELLS: [&str; 5] = ["-9999.9999", "-10000", "0.12345678", "0.1234568", "7.5"];

/// Which of the five cells the two codes make missing: the two that hold them.
const MISSING: [&str; 5] = ["true", "false", "true", "false", "false"];

#[test]
fn a_missing_code_given_as_a_number_is_matched_as_that_number() {
    let csv = format!("x\n{}\n", CELLS.join("\n"));
    let tabbed = format!("id\tx\n{}\n", CELLS.map(|c| format!("1\t{c}")).join("\n"));
    let fixed: String = CELLS.iter().map(|c| format!("{c:<12}ab\n")).collect();
    let records = format!(
        "[{}]\n",
        CELLS.map(|c| format!("{{\"x\": {c}}}")).join(", ")
    );
    let lines: String = CELLS.iter().map(|c| format!("{{\"x\": {c}}}\n")).collect();
    let codes = "na_values: [-9999.9999, 0.12345678]";
    for (format, path, bytes, options) in [
        ("CSV", "data/c.csv", csv.as_bytes(), String::new()),
        (
            "tab-separated text",
            "data/c.tsv",
            tabbed.as_bytes(),
            String::new(),
        ),
        (
            "fixed-width text",
            "data/c.txt",
            fixed.as_bytes(),
            "widths: [12, 2], names: [\"x\", \"tail\"], ".to_owned(),
        ),
        ("JSON", "data/c.json", records.as_bytes(), String::new()),
        (
            "JSON Lines",
            "data/c.jsonl",
            lines.as_bytes(),
            String::new(),
        ),
    ] {
        let script = format!(
            "let d = import(\"{path}\", {options}{codes})\nd.add(m = is_missing(x))[\"m\"]\n"
        );
        assert_eq!(column(&[(path, bytes)], &script), MISSING, "{format}");
        // The cells that stay are the numbers the file holds, to the last digit.
        let kept =
            format!("let d = import(\"{path}\", {options}{codes})\nd.add(t = to(x, Str))[\"t\"]\n");
        assert_eq!(
            column(&[(path, bytes)], &kept),
            ["NA", "-10000", "NA", "0.1234568", "7.5"],
            "{format}"
        );
        zeff_validation::check("import", zeff_validation::STORED, "missing-value codes")
            .on(format)
            .edge(
                "codes given as numbers of more than seven significant digits, -9999.9999 and 0.12345678, beside cells that print as they do",
                "the cells that hold the codes are NA, and -10000 and 0.1234568 keep their values",
            );
    }
    // A workbook: the cells of `made.xlsx` that hold fifteen threes after the point and 1e300.
    let made = workbook("made.xlsx");
    let files: &[(&str, &[u8])] = &[("data/made.xlsx", &made)];
    assert_eq!(
        column(
            files,
            "let d = import(\"data/made.xlsx\", na_values: [0.333333333333333, 1e300])\nd.add(m = is_missing(decimal))[\"m\"]\n"
        ),
        ["false", "true", "false", "false", "true", "true"]
    );
    // The same code cut to seven digits names another number, and no cell holds it.
    assert_eq!(
        column(
            files,
            "let d = import(\"data/made.xlsx\", na_values: [0.3333333])\nd.add(m = is_missing(decimal))[\"m\"]\n"
        ),
        ["false", "true", "false", "false", "false", "false"]
    );
    zeff_validation::check("import", zeff_validation::STORED, "missing-value codes")
        .on("Excel")
        .edge(
            "codes given as numbers, 0.333333333333333 and 1e300, in a workbook",
            "the two cells that hold them are NA, and the code 0.3333333 matches no cell",
        );
}

#[test]
fn a_whole_or_a_very_large_or_small_code_is_matched_too() {
    // What the option has always done, held beside the correction: a whole number matches a
    // cell written with a point, and codes at the two ends of the doubles match their cells.
    let csv = b"x\n-99.0\n-99\n1e300\n1.5e-7\n0.5\n5e-324\n123456789012345680000\n";
    assert_eq!(
        column(
            &[("data/w.csv", csv)],
            "let d = import(\"data/w.csv\", types: {x: Float}, na_values: [-99, 1e300, 1.5e-7, 5e-324, 123456789012345680000.0])\nd.add(m = is_missing(x))[\"m\"]\n"
        ),
        ["true", "true", "true", "true", "false", "true", "true"]
    );
}

fn r_reference() -> Json {
    let path = root().join("tests/reference/r/excel_read.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

/// R's texts of a column of the workbook read as text, `NA` for an empty cell.
fn r_texts(r: &Json, name: &str) -> Vec<String> {
    r["as_text"][name]
        .as_array()
        .unwrap_or_else(|| panic!("no column {name} in the reference"))
        .iter()
        .map(|cell| cell.as_str().unwrap_or("NA").to_owned())
        .collect()
}

#[test]
fn a_workbook_number_read_as_text_is_the_text_to_gives_and_r_reads() {
    let made = workbook("made.xlsx");
    let files: &[(&str, &[u8])] = &[("data/made.xlsx", &made)];
    let r = r_reference();
    let record = zeff_validation::check("import", REFERENCE, "made.xlsx, numbers read as text");
    for name in ["whole", "decimal"] {
        // Declared `Str`, the column holds what `to(x, Str)` makes of the numbers.
        let declared = column(
            files,
            &format!("import(\"data/made.xlsx\", types: {{{name}: Str}})[\"{name}\"]\n"),
        );
        let converted = column(
            files,
            &format!("import(\"data/made.xlsx\").add(t = to({name}, Str))[\"t\"]\n"),
        );
        assert_eq!(declared, converted, "{name}");
        // And what R reads, cell by cell, but for the form of an exponent.
        let theirs = r_texts(&r, name);
        assert_eq!(declared.len(), theirs.len(), "{name}");
        for (row, (ours, theirs)) in declared.iter().zip(&theirs).enumerate() {
            let what = format!("{name}, row {}, read as text", row + 1);
            if theirs.contains("e+") {
                assert_eq!(*ours, theirs.replace("e+", "e"), "{what}");
                zeff_validation::check("import", REFERENCE, "edge cases").edge(
                    "a number of a workbook read as text, where R writes an exponent, 1e+300",
                    "the shortest text that reads back to the number, 1e300, as `to(x, Str)` gives it",
                );
            } else {
                record.same(&what, ours.as_str(), theirs.as_str());
            }
        }
    }
    assert_eq!(
        column(
            files,
            "import(\"data/made.xlsx\", types: {decimal: Str})[\"decimal\"]\n"
        ),
        ["1.5", "NA", "0.1", "-2.25", "1e300", "0.333333333333333"]
    );
    // The column of more than one kind: its numbers are R's texts. Its date is not, since R
    // gives a date's serial number there and Zeff the date (open decision #410).
    let mixed = column(files, "import(\"data/made.xlsx\")[\"mixed\"]\n");
    let theirs = r_texts(&r, "mixed");
    for row in [0, 2, 5] {
        record.same(
            &format!("mixed, row {}, a number among other kinds", row + 1),
            mixed[row].as_str(),
            theirs[row].as_str(),
        );
    }
    assert_eq!(mixed, ["1", "n/a", "2.5", "TRUE", "2023-03-15", "-99"]);
}

#[test]
fn a_json_number_declared_text_is_the_text_to_gives() {
    let file = b"[{\"x\": 0.1234567891, \"n\": 3}, {\"x\": -9999.9999, \"n\": 4}, {\"x\": 1e300, \"n\": 5}, {\"x\": 1.5e-7, \"n\": null}, {\"x\": 2.50, \"n\": 7}]\n";
    let files: &[(&str, &[u8])] = &[("data/n.json", file)];
    let declared = column(files, "import(\"data/n.json\", types: {x: Str})[\"x\"]\n");
    assert_eq!(
        declared,
        ["0.1234567891", "-9999.9999", "1e300", "1.5e-7", "2.5"]
    );
    assert_eq!(
        declared,
        column(
            files,
            "import(\"data/n.json\").add(t = to(x, Str))[\"t\"]\n"
        )
    );
    assert_eq!(
        column(files, "import(\"data/n.json\", types: {n: Str})[\"n\"]\n"),
        ["3", "4", "5", "NA", "7"]
    );
    zeff_validation::check(
        "import",
        zeff_validation::STORED,
        "numbers declared as text",
    )
    .on("JSON")
    .edge(
        "numbers of a JSON file declared `Str`, among them 0.1234567891, 1e300 and 1.5e-7",
        "each the shortest text that reads back to the number, as `to(x, Str)` gives it",
    );
}

fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

/// A finite number of any size and either sign, with every digit a double has.
fn any_number() -> impl Strategy<Value = f64> {
    (1.0f64..10.0, -300i32..300, any::<bool>()).prop_map(|(mantissa, power, negative)| {
        let x = mantissa * 10f64.powi(power);
        if negative { -x } else { x }
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(48)))]

    /// A code given as a number makes missing the cell that holds that number, and no cell
    /// that holds a neighbour of it: the doubles on either side, and the number it prints as.
    #[test]
    fn a_code_reads_as_missing_its_own_number_and_no_neighbour(x in any_number()) {
        let printed: f64 = format_float(x).parse().unwrap();
        let cells = [x, x.next_up(), x.next_down(), printed];
        let mut text = String::from("x\n");
        for cell in cells {
            text.push_str(&format!("{cell:?}\n"));
        }
        let script = format!(
            "let d = import(\"data/p.csv\", types: {{x: Float}}, na_values: [{x:?}])\nd.add(m = is_missing(x))[\"m\"]\n"
        );
        let missing = column(&[("data/p.csv", text.as_bytes())], &script);
        let expected: Vec<String> = cells.iter().map(|cell| (*cell == x).to_string()).collect();
        prop_assert_eq!(missing, expected, "{}", text);
        // The text of the code is the one text `to(x, Str)` gives, which reads back to it.
        prop_assert_eq!(float_text(x).parse::<f64>().unwrap(), x);
    }
}
