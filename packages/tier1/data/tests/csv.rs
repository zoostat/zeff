//! The CSV reader: field splitting against Python's `csv` module, the rules of Language Reference
//! sections 3.8, 4.1 and 6.1, and every diagnostic it can raise.
//!
//! The reader is `import`'s, and what it is held to here is entered in the validation record
//! under `import` as it is asserted (release 0.10.0, step 45): the fields of each reference
//! file against Python's, the files grouped by what they exercise, and the boundaries.

use serde_json::Value;
use zeff_columns::{ColumnType, Value as V};
use zeff_data::csv::{
    CsvError, CsvOptions, NameRule, NumberFormat, TypeSpec, csv_schema, parse_records,
    parse_records_with, read_csv,
};
use zeff_dates::{DateFormat, days_from_civil, parse_iso_datetime};
use zeff_diagnostics::{Severity, Source, Sources, Span};

// ----- helpers -----

fn read(text: &str) -> zeff_data::csv::CsvRead {
    read_csv(text.as_bytes(), &CsvOptions::default()).unwrap_or_else(|e| panic!("{e:?}\n{text}"))
}

fn read_with(text: &str, options: CsvOptions) -> zeff_data::csv::CsvRead {
    read_csv(text.as_bytes(), &options).unwrap_or_else(|e| panic!("{e:?}\n{text}"))
}

fn error(text: &str) -> CsvError {
    read_csv(text.as_bytes(), &CsvOptions::default())
        .err()
        .unwrap_or_else(|| panic!("expected an error for {text:?}"))
}

fn types(text: &str) -> Vec<ColumnType> {
    read(text).schema.types
}

fn notes(read: &zeff_data::csv::CsvRead) -> Vec<String> {
    read.messages
        .iter()
        .map(|d| {
            format!(
                "{}{}",
                if d.code.is_empty() {
                    String::new()
                } else {
                    format!("{} ", d.code)
                },
                d.message
            )
        })
        .collect()
}

/// The diagnostic of an error, rendered as if `import("<path>")` stood on line 1 of a script.
fn render(error: &CsvError, path: &str) -> String {
    let script = format!("let d = import(\"{path}\")\n");
    let d = error.diagnostic(path, Span::new(8, 14), "scripts/main.zeff");
    let mut sources = Sources::new();
    sources.add(Source::new("scripts/main.zeff", script));
    d.render(&sources)
}

fn ints(read: &zeff_data::csv::CsvRead, name: &str) -> Vec<Option<i64>> {
    read.table
        .column(name)
        .unwrap()
        .as_ints()
        .unwrap()
        .collect()
}

fn floats(read: &zeff_data::csv::CsvRead, name: &str) -> Vec<Option<f64>> {
    read.table
        .column(name)
        .unwrap()
        .as_floats()
        .unwrap()
        .collect()
}

fn strs(read: &zeff_data::csv::CsvRead, name: &str) -> Vec<Option<String>> {
    read.table
        .column(name)
        .unwrap()
        .as_strs()
        .unwrap()
        .map(|v| v.map(str::to_string))
        .collect()
}

// ----- the reference: Python's csv module -----

/// The reference file of this file, as the validation record names it.
const REFERENCE: &str = "csv_cases.json";

/// What a reference file exercises: the name its comparison is entered under in the validation
/// record, so that the entry of `import` lists a handful of kinds of file and not each file.
fn exercised_by(file: &str) -> &'static str {
    match file {
        "plain.csv"
        | "single_column.csv"
        | "empty_fields.csv"
        | "spaces.csv"
        | "trailing_delimiter.csv" => "plain fields",
        "quoted.csv"
        | "quoted_delimiters.csv"
        | "quotes_in_unquoted_field.csv"
        | "escaped_quote_only.csv"
        | "long_quoted_block.csv"
        | "single_quotes.csv"
        | "no_quotes.csv" => "quoting",
        "semicolon.csv" | "tab.tsv" => "delimiters",
        "decimal_comma.csv" | "thousands.csv" => "number marks inside fields",
        "crlf.csv" | "no_final_newline.csv" | "blank_lines.csv" => "line endings and blank lines",
        "bom.csv" | "unicode.csv" | "latin1.csv" => "encodings and the byte-order mark",
        _ => "other files",
    }
}

/// An edge case of the reader, entered under `import`.
fn edge(case: &str, outcome: &str) {
    zeff_validation::check("import", REFERENCE, "edge cases").edge(case, outcome);
}

#[test]
fn every_reference_file_splits_into_the_fields_python_sees() {
    let json = include_str!("../../../../tests/reference/csv_cases.json");
    let reference: Value = serde_json::from_str(json).unwrap();
    assert!(reference["reference"]["python"].as_str().is_some());
    let files = reference["files"].as_object().unwrap();
    assert!(files.len() >= 22);
    for (name, case) in files {
        let path = format!(
            "{}/../../../tests/reference/csv/{name}",
            env!("CARGO_MANIFEST_DIR")
        );
        let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let delimiter = case["delimiter"].as_str().unwrap().as_bytes()[0];
        let expected: Vec<Vec<String>> = case["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                r.as_array()
                    .unwrap()
                    .iter()
                    .map(|f| f.as_str().unwrap().to_string())
                    .collect()
            })
            .collect();
        let quote = match case.get("quotechar") {
            None => Some(b'"'),
            Some(Value::Null) => None,
            Some(q) => Some(q.as_str().unwrap().as_bytes()[0]),
        };
        let encoding = case
            .get("encoding")
            .and_then(|e| e.as_str())
            .and_then(|e| encoding_rs::Encoding::for_label(e.as_bytes()));
        let options = CsvOptions {
            delim: Some(delimiter),
            quote,
            encoding,
            ..CsvOptions::default()
        };
        let found =
            parse_records_with(&bytes, &options).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!(found, expected, "{name}");
        zeff_validation::check("import", REFERENCE, exercised_by(name)).same(
            &format!("{name}: the fields of every row, as Python's csv module splits them"),
            &found,
            &expected,
        );
        if quote == Some(b'"') && encoding.is_none() {
            assert_eq!(
                parse_records(&bytes, delimiter).unwrap(),
                expected,
                "{name}"
            );
        }
    }
}

// ----- the shape of a file -----

#[test]
fn a_plain_file() {
    let r = read("id,wage,female\n1,23.4,true\n2,19.0,false\n3,,true\n");
    assert_eq!(r.schema.names, ["id", "wage", "female"]);
    assert_eq!(
        r.schema.types,
        [ColumnType::Int, ColumnType::Float, ColumnType::Bool]
    );
    assert_eq!(r.table.rows(), 3);
    assert_eq!(ints(&r, "id"), [Some(1), Some(2), Some(3)]);
    assert_eq!(floats(&r, "wage"), [Some(23.4), Some(19.0), None]);
    assert_eq!(
        r.table.column("female").unwrap().get(1),
        Some(V::Bool(false))
    );
    // The empty cell is counted (open decision #326, item 5).
    assert_eq!(notes(&r), ["1 value of wage read as NA: 1 empty cell"]);
}

#[test]
fn crlf_a_missing_final_line_break_and_a_byte_order_mark() {
    assert_eq!(read("a,b\r\n1,2\r\n3,4\r\n").table.rows(), 2);
    assert_eq!(read("a,b\n1,2\n3,4").table.rows(), 2);
    let r = read("\u{feff}a,b\n1,2\n");
    assert_eq!(
        r.schema.names,
        ["a", "b"],
        "the mark is not part of the first name"
    );
    assert_eq!(
        notes(&r),
        ["a byte-order mark at the start of the file was removed"]
    );
    edge(
        "a byte-order mark at the start of the file",
        "removed, with a note; it is no part of the first name",
    );
    edge(
        "line breaks of two characters, and no line break after the last row",
        "the same rows",
    );
}

#[test]
fn quotes_doubled_quotes_and_line_breaks_inside_quotes() {
    let r =
        read("name,note,n\n\"Smith, John\",\"He said \"\"hello\"\"\",1\n\"two\nlines\",plain,2\n");
    assert_eq!(
        strs(&r, "name"),
        [Some("Smith, John".into()), Some("two\nlines".into())]
    );
    assert_eq!(
        strs(&r, "note"),
        [Some("He said \"hello\"".into()), Some("plain".into())]
    );
    assert_eq!(ints(&r, "n"), [Some(1), Some(2)]);
}

#[test]
fn the_delimiter_is_detected_from_the_first_line_and_noted() {
    let semi = read("a;b;c\n1;2;3\n");
    assert_eq!(semi.schema.names, ["a", "b", "c"]);
    assert_eq!(notes(&semi), ["delimiter `;` detected from the first line"]);
    let tab = read("a\tb\n1\t2\n");
    assert_eq!(tab.schema.names, ["a", "b"]);
    assert_eq!(notes(&tab), ["delimiter tab detected from the first line"]);
    // A comma wins over a semicolon that only appears inside a value.
    let comma = read("a,b\n\"x;y\",2\n");
    assert_eq!(comma.schema.names, ["a", "b"]);
    assert!(comma.messages.is_empty());
    // A quoted semicolon on the first line does not count.
    let quoted = read("\"a;b\",c\n1,2\n");
    assert_eq!(quoted.schema.names, ["a;b", "c"]);
    // An explicit delimiter is never second-guessed.
    let explicit = read_with(
        "a;b\n1;2\n",
        CsvOptions {
            delim: Some(b'|'),
            ..CsvOptions::default()
        },
    );
    assert_eq!(explicit.schema.names, ["a;b"]);
    assert!(explicit.messages.is_empty());
}

#[test]
fn header_false_names_the_columns_v1_v2() {
    let r = read_with(
        "1,2,3\n4,5,6\n",
        CsvOptions {
            header: false,
            ..CsvOptions::default()
        },
    );
    assert_eq!(r.schema.names, ["v1", "v2", "v3"]);
    assert_eq!(r.table.rows(), 2);
    assert_eq!(ints(&r, "v1"), [Some(1), Some(4)]);
}

#[test]
fn skip_drops_lines_before_the_header_and_rows_keep_their_file_numbers() {
    let text = "# produced by the survey tool\n# 2026-10-16\na,b\n1,2\n3,x,y\n";
    let r = read_with(
        "# a\n# b\na,b\n1,2\n",
        CsvOptions {
            skip: 2,
            ..CsvOptions::default()
        },
    );
    assert_eq!(r.schema.names, ["a", "b"]);
    let e = read_csv(
        text.as_bytes(),
        &CsvOptions {
            skip: 2,
            ..CsvOptions::default()
        },
    )
    .unwrap_err();
    assert_eq!(
        e,
        CsvError::FieldCount {
            row: 2,
            line: 5,
            found: 3,
            expected: 2
        },
        "the second row of data, on line 5 of the file as an editor counts"
    );
    // Skipping more lines than the file has leaves nothing.
    assert_eq!(
        read_csv(
            b"a,b\n1,2\n",
            &CsvOptions {
                skip: 9,
                ..CsvOptions::default()
            }
        )
        .unwrap_err(),
        CsvError::NoHeader
    );
}

#[test]
fn blank_lines_are_skipped_with_a_note() {
    let r = read("a,b\n\n1,2\n   \n\n3,4\n");
    assert_eq!(r.table.rows(), 2);
    assert_eq!(notes(&r), ["3 blank lines skipped"]);
    let one = read("a\n1\n\n2\n");
    assert_eq!(ints(&one, "a"), [Some(1), Some(2)]);
    assert_eq!(notes(&one), ["1 blank line skipped"]);
    edge(
        "blank lines among the rows",
        "skipped, and a note counts them",
    );
}

#[test]
fn spaces_are_part_of_text_but_not_of_numbers() {
    let r = read("a, b ,c\n 1 ,x , y \n");
    assert_eq!(
        r.schema.names,
        ["a", " b ", "c"],
        "header names are kept as written"
    );
    assert_eq!(ints(&r, "a"), [Some(1)]);
    assert_eq!(strs(&r, " b "), [Some("x ".into())]);
    assert_eq!(strs(&r, "c"), [Some(" y ".into())]);
}

// ----- types -----

#[test]
fn types_are_guessed_as_the_specification_says() {
    assert_eq!(types("a\ntrue\nFALSE\nTrue\n"), [ColumnType::Bool]);
    assert_eq!(types("a\n0\n1\n0\n"), [ColumnType::Int], "0 and 1 stay Int");
    assert_eq!(types("a\n1\n-2\n3000000000\n"), [ColumnType::Int]);
    assert_eq!(types("a\n1\n2.5\n"), [ColumnType::Float]);
    assert_eq!(types("a\n1e3\n.5\n-2.\n+1\n"), [ColumnType::Float]);
    assert_eq!(types("a\n1\nInf\n-Inf\n"), [ColumnType::Float]);
    assert_eq!(types("a\n1.5\nNaN\n"), [ColumnType::Float]);
    assert_eq!(types("a\n2026-10-16\n2024-02-29\n"), [ColumnType::Date]);
    assert_eq!(
        types("a\n2026-10-16T13:45:30\n2026-10-16 08:00\n"),
        [ColumnType::DateTime]
    );
    assert_eq!(types("a\nx\ny\n"), [ColumnType::Str]);
    assert_eq!(types("a\n1\nx\n"), [ColumnType::Str], "mixed is text");
    assert_eq!(
        types("a\n\"1,000\"\n\"2,000\"\n"),
        [ColumnType::Str],
        "grouped digits need thousands:, which arrives in 0.2.0"
    );
    assert_eq!(
        types("a\n\"1,5\"\n\"2,5\"\n"),
        [ColumnType::Str],
        "a decimal comma needs decimal:"
    );
    assert_eq!(
        types("a\n99999999999999999999\n1\n"),
        [ColumnType::Float],
        "beyond 64 bits is a Float"
    );
    assert_eq!(types("a\n0x10\n"), [ColumnType::Str]);
    assert_eq!(types("a\n1_000\n"), [ColumnType::Str]);
    assert_eq!(types("a\n\n\n"), [ColumnType::Str], "nothing to guess from");
    assert_eq!(types("a\nNA\n.\n\n"), [ColumnType::Str]);
    assert_eq!(
        types("a\n2026-02-30\n2026-01-01\n"),
        [ColumnType::Str],
        "an impossible date is not a date"
    );
    assert_eq!(
        types("a\n2026-1-5\n"),
        [ColumnType::Str],
        "ISO means two digits"
    );
    assert_eq!(
        types("a\ntrue\n1\n"),
        [ColumnType::Str],
        "Bool and Int do not mix"
    );
}

#[test]
fn the_missing_markers() {
    let r = read("a,b\n,x\nNA,NA\n.,.\n1,y\n");
    assert_eq!(ints(&r, "a"), [None, None, None, Some(1)]);
    assert_eq!(
        strs(&r, "b"),
        [Some("x".into()), None, None, Some("y".into())]
    );
    // `na` in lower case and `N/A` are not missing markers.
    let other = read("a\nna\nN/A\n");
    assert_eq!(strs(&other, "a"), [Some("na".into()), Some("N/A".into())]);
    edge(
        "an empty field, `NA` and `.`",
        "missing in a numeric column, and `NA` and `.` in a text column too; `na` and `N/A` are text",
    );
}

#[test]
fn na_values_add_codes_and_are_noted() {
    let options = CsvOptions {
        na_values: vec!["-99".into(), "-98".into(), "varies".into()],
        ..CsvOptions::default()
    };
    let r = read_with(
        "wage,hours\n-99,40\n-98,varies\n23.5,-99.0\n-99,35\n",
        options,
    );
    assert_eq!(
        r.schema.types,
        [ColumnType::Float, ColumnType::Int],
        "the codes do not make a column text"
    );
    assert_eq!(floats(&r, "wage"), [None, None, Some(23.5), None]);
    assert_eq!(
        ints(&r, "hours"),
        [Some(40), None, None, Some(35)],
        "-99.0 matched the code -99 as a number"
    );
    assert_eq!(
        notes(&r),
        [
            "3 values of wage read as NA from na_values -99, -98",
            "2 values of hours read as NA from na_values -99, varies"
        ]
    );
}

#[test]
fn nan_becomes_na_with_a_note_and_inf_is_a_value() {
    let r = read("x\n1\nNaN\nnan\nInf\n-inf\n");
    assert_eq!(
        floats(&r, "x"),
        [
            Some(1.0),
            None,
            None,
            Some(f64::INFINITY),
            Some(f64::NEG_INFINITY)
        ]
    );
    assert_eq!(notes(&r), ["2 values of x read as NA from NaN"]);
    assert_eq!(r.table.column("x").unwrap().n_missing(), 2);
    edge(
        "`NaN`, `Inf` and `-inf` in a numeric column",
        "NaN is read as NA, and a note counts them; the infinities are values",
    );
}

#[test]
fn dates_in_iso_form_are_read_and_others_are_text_with_a_note() {
    let iso = read("sold\n2026-10-16\nNA\n2024-02-29\n");
    assert_eq!(
        iso.table.column("sold").unwrap().get(0),
        Some(V::Date(20_742))
    );
    assert_eq!(iso.table.column("sold").unwrap().get(1), Some(V::Na));
    assert_eq!(notes(&iso), ["1 value of sold read as NA: 1 \"NA\""]);

    let dmy = read("sold\n16/10/2026\n04/05/2026\n01/01/2025\n");
    assert_eq!(dmy.schema.types, [ColumnType::Str]);
    assert_eq!(
        notes(&dmy),
        ["sold looks like dates (16/10/2026, 04/05/2026, 01/01/2025) and was read as text"]
    );
    assert_eq!(
        dmy.messages[0].help,
        ["declare `types: {sold: Date(\"%d/%m/%Y\")}`"],
        "16 in the first place: the day comes first"
    );

    let ambiguous = read("sold\n04/05/2026\n05/05/2026\n06/05/2026\n07/05/2026\n");
    assert_eq!(
        ambiguous.messages[0].help,
        [
            "if the day comes first, declare `types: {sold: Date(\"%d/%m/%Y\")}`. If the month does, declare `\"%m/%d/%Y\"`"
        ]
    );
    let mdy = read("sold\n10/16/2026\n");
    assert_eq!(
        mdy.messages[0].help,
        ["declare `types: {sold: Date(\"%m/%d/%Y\")}`"]
    );
    let ymd = read("Sold Date\n2026.10.16\n2026.1.5\n");
    assert_eq!(
        ymd.messages[0].help,
        ["declare `types: {`Sold Date`: Date(\"%Y.%m.%d\")}`"]
    );
    // Mixed shapes, or text that is not date-like, give no note.
    assert!(read("a\n16/10/2026\nhello\n").messages.is_empty());
    assert!(read("a\n16/10/2026\n2026-10-16\n").messages.is_empty());
}

#[test]
fn datetimes_with_offsets_are_converted_to_utc_with_a_warning() {
    let r = read("at\n2026-10-16T13:45:30+02:00\n2026-10-16T11:45:30\n2026-10-16T11:45:30Z\n");
    let column = r.table.column("at").unwrap();
    let expected = parse_iso_datetime("2026-10-16T11:45:30").unwrap().micros;
    assert!((0..3).all(|i| column.get(i) == Some(V::DateTime(expected))));
    // The warning counts the value whose clock was moved, and that one alone. The value
    // ending in `Z` is UTC already, and is noted (open decision #459).
    assert_eq!(r.messages.len(), 2);
    assert_eq!(r.messages[0].severity, Severity::Note);
    assert_eq!(r.messages[1].severity, Severity::Warning);
    assert_eq!(
        notes(&r),
        [
            "1 value of at is marked as UTC, by `Z` or an offset of zero, and is read as it stands",
            "W0702 1 value of at had a time-zone offset and was converted to UTC"
        ]
    );
}

/// A file of times that all end in `Z`, or in an offset of zero however written, reads with
/// a note and no warning: no clock was moved. At 0.11.0 each drew W0702.
#[test]
fn times_marked_as_utc_are_read_as_they_stand_with_a_note() {
    let text = "at\n2026-10-16T11:45:30Z\n2026-10-16T11:45:30+00:00\n2026-10-16 11:45:30-00:00\n2026-10-16T11:45:30+0000\n2026-10-16T11:45:30z\n2026-10-16T11:45:30+00\nNA\n";
    let r = read(text);
    let column = r.table.column("at").unwrap();
    let expected = parse_iso_datetime("2026-10-16T11:45:30").unwrap().micros;
    assert!((0..6).all(|i| column.get(i) == Some(V::DateTime(expected))));
    let said: Vec<String> = notes(&r)
        .into_iter()
        .filter(|note| !note.contains(" read as NA: "))
        .collect();
    assert_eq!(
        said,
        [
            "6 values of at are marked as UTC, by `Z` or an offset of zero, and are read as they stand"
        ]
    );
    assert!(r.messages.iter().all(|m| m.severity == Severity::Note));
    // The smallest offset moves the clock, and is warned of; one value is said in the
    // singular.
    let r = read("at\n2026-10-16T11:45:30+00:01\n2026-10-16T11:44:30Z\n2026-10-16T11:44:30\n");
    let column = r.table.column("at").unwrap();
    let expected = parse_iso_datetime("2026-10-16T11:44:30").unwrap().micros;
    assert!((0..3).all(|i| column.get(i) == Some(V::DateTime(expected))));
    assert_eq!(
        notes(&r),
        [
            "1 value of at is marked as UTC, by `Z` or an offset of zero, and is read as it stands",
            "W0702 1 value of at had a time-zone offset and was converted to UTC"
        ]
    );
    // Times with no mark of a zone say nothing, and a column declared by a format has no
    // offset to read.
    assert!(notes(&read("at\n2026-10-16T11:45:30\n2026-10-17 08:00\n")).is_empty());
}

#[test]
fn declared_types_override_the_guess() {
    let options = CsvOptions {
        types: vec![
            ("zip".into(), TypeSpec::Str),
            (
                "sold".into(),
                TypeSpec::Date(Some(DateFormat::new("%d/%m/%Y").unwrap())),
            ),
            (
                "at".into(),
                TypeSpec::DateTime(Some(DateFormat::new("%d.%m.%Y %H:%M").unwrap())),
            ),
            ("flag".into(), TypeSpec::Int),
            ("n".into(), TypeSpec::Float),
        ],
        ..CsvOptions::default()
    };
    let r = read_with(
        "zip,sold,at,flag,n\n00123,16/10/2026,16.10.2026 13:45,0,3\n00456,,,1,4\n",
        options,
    );
    assert_eq!(
        r.schema.types,
        [
            ColumnType::Str,
            ColumnType::Date,
            ColumnType::DateTime,
            ColumnType::Int,
            ColumnType::Float
        ]
    );
    assert_eq!(
        strs(&r, "zip"),
        [Some("00123".into()), Some("00456".into())],
        "leading zeros survive as text"
    );
    assert_eq!(
        r.table.column("sold").unwrap().get(0),
        Some(V::Date(days_from_civil(2026, 10, 16).unwrap()))
    );
    assert_eq!(r.table.column("sold").unwrap().get(1), Some(V::Na));
    let at = parse_iso_datetime("2026-10-16T13:45").unwrap().micros;
    assert_eq!(r.table.column("at").unwrap().get(0), Some(V::DateTime(at)));
    assert_eq!(floats(&r, "n"), [Some(3.0), Some(4.0)]);
    assert_eq!(
        notes(&r),
        [
            "1 value of sold read as NA: 1 empty cell",
            "1 value of at read as NA: 1 empty cell"
        ],
        "a declared text column gets no date-like note"
    );
}

#[test]
fn a_declared_type_that_a_value_does_not_fit_is_z0606_at_once() {
    let options = CsvOptions {
        types: vec![("n".into(), TypeSpec::Int)],
        ..CsvOptions::default()
    };
    let e = read_csv(b"n\n1\nx\n", &options).unwrap_err();
    assert_eq!(
        e,
        CsvError::DoesNotFit {
            row: 2,
            line: 3,
            column: "n".into(),
            value: "x".into(),
            ty: ColumnType::Int,
            declared: true,
            late: false,
            others: Vec::new(),
        }
    );
    let text = render(&e, "data/x.csv");
    assert!(text.contains("declared as Int by `types:`"), "{text}");
    assert!(
        text.contains("add \"x\" to `na_values:`, or fix the file"),
        "{text}"
    );
}

/// The value quoted is on one line, a tab or a carriage return in it written as the escape a
/// Zeff string takes, and a column declared a date and time says so (found in the coverage
/// report of 10 December 2026, release 0.10.0, step 49a4).
#[test]
fn a_value_that_does_not_fit_is_quoted_with_its_tab_and_its_carriage_return_escaped() {
    let options = CsvOptions {
        types: vec![("n".into(), TypeSpec::Int)],
        ..CsvOptions::default()
    };
    let e = read_csv(b"n\n1\n\"4\tx\ry\"\n", &options).unwrap_err();
    let text = render(&e, "data/x.csv");
    assert!(
        text.contains("data row 2 (line 3) of `data/x.csv` has text in a numeric column"),
        "{text}"
    );
    assert!(
        text.contains("add \"4\\tx\\ry\" to `na_values:`, or fix the file"),
        "{text}"
    );
    let options = CsvOptions {
        types: vec![("when".into(), TypeSpec::DateTime(None))],
        ..CsvOptions::default()
    };
    let e = read_csv(b"when\n2026-01-02 10:00\nsoon\n", &options).unwrap_err();
    let text = render(&e, "data/x.csv");
    assert!(
        text.contains("data row 2 (line 3) of `data/x.csv` has a value that is not a date and time in a DateTime column"),
        "{text}"
    );
}

#[test]
fn types_naming_a_column_the_file_lacks_is_z0101() {
    let options = CsvOptions {
        types: vec![("Hours".into(), TypeSpec::Str)],
        ..CsvOptions::default()
    };
    let e = read_csv(b"wage,hours\n1,2\n", &options).unwrap_err();
    assert_eq!(
        e,
        CsvError::NoSuchColumn {
            name: "Hours".into(),
            candidates: vec!["wage".into(), "hours".into()]
        }
    );
    let text = render(&e, "data/wages.csv");
    assert!(
        text.starts_with("error[Z0101]: no column `Hours` in `data/wages.csv`"),
        "{text}"
    );
    assert!(text.contains("did you mean `hours`?"), "{text}");
    let far = CsvError::NoSuchColumn {
        name: "zzz".into(),
        candidates: vec!["wage".into(), "hours".into()],
    };
    assert!(render(&far, "d.csv").contains("the file has: wage, hours"));
}

// ----- the first 1,000 rows -----

/// A file whose column `hours` holds numbers for `rows` rows and then one value `odd`.
fn long_file(rows: usize, odd: &str) -> String {
    let mut text = String::from("id,hours\n");
    for i in 1..=rows {
        text.push_str(&format!("{i},{}\n", 30.0 + (i % 7) as f64 / 2.0));
    }
    text.push_str(&format!("{},{odd}\n", rows + 1));
    text
}

#[test]
fn a_value_after_the_first_thousand_rows_that_does_not_fit_is_z0606() {
    let e = error(&long_file(1000, "varies"));
    assert_eq!(
        e,
        CsvError::DoesNotFit {
            row: 1001,
            line: 1002,
            column: "hours".into(),
            value: "varies".into(),
            ty: ColumnType::Float,
            declared: false,
            late: false,
            others: Vec::new(),
        }
    );
    // Within the first thousand rows the same value makes the column text instead.
    let r = read(&long_file(999, "varies"));
    assert_eq!(r.schema.types, [ColumnType::Int, ColumnType::Str]);
    assert_eq!(
        csv_schema(long_file(1000, "varies").as_bytes(), &CsvOptions::default())
            .unwrap()
            .0
            .types,
        [ColumnType::Int, ColumnType::Float],
        "the schema is the guess; the error is found when the data is read"
    );
}

#[test]
fn the_specification_example_of_z0606_is_reproduced() {
    const SPEC: &str = include_str!("../../../../docs/spec/zeff_language_reference.md");
    let expected = SPEC
        .split("```")
        .find(|block| block.trim_start().starts_with("error[Z0606]"))
        .expect("the example is in the specification")
        .trim_start()
        .to_string();
    let e = CsvError::DoesNotFit {
        row: 14_206,
        line: 14_207,
        column: "hours".into(),
        value: "varies".into(),
        ty: ColumnType::Float,
        declared: false,
        late: false,
        others: Vec::new(),
    };
    let script = "// data\n// data\n// data\n// data\nlet wages = import(\"data/wages.csv\", na_values: [-99])\n";
    let start = script.rfind("import").unwrap();
    let d = e.diagnostic(
        "data/wages.csv",
        Span::new(start, start + 6),
        "scripts/main.zeff",
    );
    let mut sources = Sources::new();
    sources.add(Source::new("scripts/main.zeff", script));
    assert_eq!(d.render(&sources), expected);
}

/// A column guessed as whole numbers from its first 1,000 rows, with a decimal further down
/// (open decision #169; release 0.9.0, step 32b): it is read as Floats, whole, and a note
/// names the first row that holds a decimal. The whole numbers before and after it are the
/// same numbers; a missing value stays missing; an exponent, an infinity and `NaN` widen as
/// a decimal does; text still stops the import, and so does a decimal in a column declared
/// `Int`; a decimal among the first 1,000 rows was always a Float column and says nothing.
#[test]
fn a_guessed_int_is_widened_by_a_later_decimal() {
    let mut text = String::from("id,n,k\n");
    for i in 1..=1000 {
        text.push_str(&format!("{i},{i},{}\n", i % 7));
    }
    let got = read(&format!(
        "{text}1001,3.5,1\n1002,,2\n1003,7,3\n1004,-2.25,4\n"
    ));
    // The schema of the file as read says what the column is; the schema read from the first
    // rows alone, which the check uses before a run, still says whole numbers.
    assert_eq!(
        got.schema.types,
        vec![ColumnType::Int, ColumnType::Float, ColumnType::Int]
    );
    let n = got.table.column("n").unwrap();
    assert_eq!(n.ty(), ColumnType::Float);
    assert_eq!(n.len(), 1004);
    let values: Vec<Option<f64>> = n.as_floats().unwrap().collect();
    // The whole numbers of the first thousand rows, exactly, then the rows after them.
    for (at, value) in values[..1000].iter().enumerate() {
        assert_eq!(*value, Some((at + 1) as f64));
    }
    assert_eq!(values[1000..], [Some(3.5), None, Some(7.0), Some(-2.25)]);
    // The other columns are untouched: whole numbers still.
    assert_eq!(got.table.column("id").unwrap().ty(), ColumnType::Int);
    assert_eq!(got.table.column("k").unwrap().ty(), ColumnType::Int);
    let notes: Vec<&str> = got.messages.iter().map(|m| m.message.as_str()).collect();
    assert_eq!(
        notes,
        [
            "n read as Float: its first 1,000 rows hold whole numbers, and data row 1,001 (line 1,002) holds 3.5",
            "1 value of n read as NA: 1 empty cell",
        ]
    );

    // An exponent and an infinity are Floats too; `NaN` is read as missing, with its note.
    for (value, expected) in [
        ("1e3", Some(1000.0)),
        ("Inf", Some(f64::INFINITY)),
        ("-Inf", Some(f64::NEG_INFINITY)),
    ] {
        let got = read(&format!("{text}1001,{value},1\n"));
        let n = got.table.column("n").unwrap();
        assert_eq!(n.ty(), ColumnType::Float, "{value}");
        assert_eq!(n.as_floats().unwrap().last().unwrap(), expected, "{value}");
        assert!(
            got.messages[0]
                .message
                .ends_with(&format!("data row 1,001 (line 1,002) holds {value}")),
            "{}",
            got.messages[0].message
        );
    }
    let got = read(&format!("{text}1001,NaN,1\n"));
    let n = got.table.column("n").unwrap();
    assert_eq!(n.ty(), ColumnType::Float);
    assert_eq!(n.as_floats().unwrap().last().unwrap(), None);
    assert_eq!(got.messages.len(), 2, "{:?}", got.messages);

    // Text after the widening still stops the import, as text in a numeric column.
    let e = error(&format!("{text}1001,3.5,1\n1002,varies,2\n"));
    assert_eq!(
        e,
        CsvError::DoesNotFit {
            row: 1002,
            line: 1003,
            column: "n".into(),
            value: "varies".into(),
            ty: ColumnType::Int,
            declared: false,
            late: false,
            others: Vec::new(),
        }
    );
    assert!(render(&e, "d.csv").contains("has text in a numeric column"));
    // Text alone, with no decimal before it, is the error it was.
    let e = error(&format!("{text}1001,varies,1\n"));
    assert!(matches!(
        e,
        CsvError::DoesNotFit {
            row: 1001,
            line: 1002,
            ty: ColumnType::Int,
            declared: false,
            late: false,
            ..
        }
    ));

    // A decimal among the first 1,000 rows: a Float column from the guess, and no note.
    let early = read(&format!("id,n\n1,1\n2,2.5\n{}", "3,3\n".repeat(1200)));
    assert_eq!(early.schema.types, vec![ColumnType::Int, ColumnType::Float]);
    assert!(early.messages.is_empty(), "{:?}", early.messages);

    // A decimal comma, where the file says so, widens as a decimal point does.
    let mut semis = String::from("id;n\n");
    for i in 1..=1000 {
        semis.push_str(&format!("{i};{i}\n"));
    }
    semis.push_str("1001;3,5\n");
    let options = CsvOptions {
        numbers: zeff_data::csv::NumberFormat {
            decimal: b',',
            ..Default::default()
        },
        ..CsvOptions::default()
    };
    let got = read_with(&semis, options);
    let n = got.table.column("n").unwrap();
    assert_eq!(n.ty(), ColumnType::Float);
    assert_eq!(n.as_floats().unwrap().last().unwrap(), Some(3.5));
}

#[test]
fn the_other_shapes_of_z0606() {
    let mut text = String::from("id,n\n");
    for i in 1..=1000 {
        text.push_str(&format!("{i},{i}\n"));
    }
    // A decimal after the first 1,000 rows of a column guessed as whole numbers no longer
    // stops the import (open decision #169; release 0.9.0, step 32b: the column is read as
    // Floats, with a note, which `a_guessed_int_is_widened_by_a_later_decimal` holds). A
    // column declared `Int` is kept to, and the decimal is the error it was.
    let declared = CsvOptions {
        types: vec![("n".into(), TypeSpec::Int)],
        ..CsvOptions::default()
    };
    let e = read_csv(format!("{text}1001,3.5\n").as_bytes(), &declared).unwrap_err();
    assert_eq!(
        e,
        CsvError::DoesNotFit {
            row: 1001,
            line: 1002,
            column: "n".into(),
            value: "3.5".into(),
            ty: ColumnType::Int,
            declared: true,
            late: false,
            others: Vec::new(),
        }
    );
    let shown = render(&e, "d.csv");
    assert!(
        shown.contains("has a decimal in a whole-number column"),
        "{shown}"
    );
    assert!(shown.contains("`types: {n: Float}`"), "{shown}");

    let mut bools = String::from("flag\n");
    bools.push_str(&"true\n".repeat(1000));
    bools.push_str("maybe\n");
    let e = error(&bools);
    assert_eq!(
        e,
        CsvError::DoesNotFit {
            row: 1001,
            line: 1002,
            column: "flag".into(),
            value: "maybe".into(),
            ty: ColumnType::Bool,
            declared: false,
            late: false,
            others: Vec::new(),
        }
    );
    assert!(render(&e, "d.csv").contains("not true or false in a Bool column"));

    let mut dates = String::from("sold\n");
    dates.push_str(&"2026-10-16\n".repeat(1000));
    dates.push_str("16/10/2026\n");
    let e = error(&dates);
    assert_eq!(
        e,
        CsvError::DoesNotFit {
            row: 1001,
            line: 1002,
            column: "sold".into(),
            value: "16/10/2026".into(),
            ty: ColumnType::Date,
            declared: false,
            late: false,
            others: Vec::new(),
        }
    );
    assert!(render(&e, "d.csv").contains("not a date in a Date column"));
}

// ----- the header -----

#[test]
fn header_problems_are_z0605() {
    assert_eq!(error(""), CsvError::NoHeader);
    assert_eq!(error("\n\n"), CsvError::NoHeader);
    assert_eq!(
        error("a,b,a\n1,2,3\n"),
        CsvError::RepeatedName {
            name: "a".into(),
            positions: (1, 3)
        }
    );
    assert_eq!(
        error("Wage,wage\n1,2\n"),
        CsvError::CaseClash {
            first: "Wage".into(),
            second: "wage".into()
        }
    );
    let snake = CsvOptions {
        names: NameRule::Snake,
        ..CsvOptions::default()
    };
    assert_eq!(
        read_csv(b"Gross Sales,gross_sales\n1,2\n", &snake).unwrap_err(),
        CsvError::SnakeClash {
            first: "Gross Sales".into(),
            second: "gross_sales".into(),
            snake: "gross_sales".into()
        }
    );
    assert_eq!(
        read_csv(b"a,a\n1,2\n", &snake).unwrap_err(),
        CsvError::RepeatedName {
            name: "a".into(),
            positions: (1, 2)
        }
    );
    // A header row alone is a frame with no rows.
    let empty = read("a,b\n");
    assert_eq!((empty.table.rows(), empty.table.n_cols()), (0, 2));
    assert_eq!(empty.schema.types, [ColumnType::Str, ColumnType::Str]);
    edge(
        "a header and no rows",
        "a frame of no rows, its two variables Str",
    );
}

/// The boundaries of the reader, each read from a file that has the fault, rendered as
/// `import` reports it, and asserted by its code and its reason; each is entered in the
/// validation record as an edge case of `import`. The tests around hold the same faults by
/// the reader's own error values, and the stored outputs hold every word.
#[test]
fn the_boundaries_say_their_code_and_their_reason() {
    let late_text = long_file(1000, "varies");
    let cases: Vec<(&str, &[u8], &str, &str)> = vec![
        ("an empty file", b"", "Z0605", "has no header line"),
        (
            "a name that stands twice in the header",
            b"a,b,a\n1,2,3\n",
            "Z0605",
            "has two columns called `a` (positions 1 and 3)",
        ),
        (
            "two names that differ only in case",
            b"Wage,wage\n1,2\n",
            "Z0605",
            "has columns `Wage` and `wage`, which differ only in case",
        ),
        (
            "a row with a field too few",
            b"a,b,c\n1,2\n",
            "Z0607",
            "data row 1 (line 2) of `data/f.csv` has 2 fields, but the header has 3",
        ),
        (
            "a quote that is never closed",
            b"a,b\n1,\"two\n3,4\n",
            "Z0607",
            "line 2 of `data/f.csv` opens a quote that is never closed",
        ),
        (
            "bytes that are not UTF-8, in the third row",
            b"a,b\n1,x\n2,\xff\xfe\n",
            "Z0608",
            "line 3 of `data/f.csv` is not valid UTF-8",
        ),
        (
            "text after the first 1,000 rows of a column guessed numeric",
            late_text.as_bytes(),
            "Z0606",
            "data row 1,001 (line 1,002) of `data/f.csv` has text in a numeric column",
        ),
    ];
    for (case, bytes, code, phrase) in cases {
        let e = read_csv(bytes, &CsvOptions::default())
            .err()
            .unwrap_or_else(|| panic!("{case}: read without an error"));
        let shown = render(&e, "data/f.csv");
        assert!(shown.starts_with(&format!("error[{code}]")), "{shown}");
        assert!(shown.contains(phrase), "{shown}");
        edge(case, &format!("refused, {code}: {phrase}"));
    }
    // A byte sequence the declared encoding has not.
    let e = read_csv(
        b"a\n1\n\x81 \n",
        &CsvOptions {
            encoding: encoding_rs::Encoding::for_label(b"shift_jis"),
            ..CsvOptions::default()
        },
    )
    .unwrap_err();
    let shown = render(&e, "data/f.csv");
    assert!(
        shown.starts_with("error[Z0608]: line 3 of `data/f.csv` cannot be decoded as Shift_JIS"),
        "{shown}"
    );
    edge(
        "a byte the declared encoding has not (`encoding: \"shift_jis\"`)",
        "refused, Z0608: row 3 cannot be decoded as Shift_JIS",
    );
}

#[test]
fn names_snake_renames_awkward_headers_and_says_so() {
    let r = read_with(
        "Gross Sales (total),café,wage,2024,日本語\n1,2,3,4,5\n",
        CsvOptions {
            names: NameRule::Snake,
            ..CsvOptions::default()
        },
    );
    assert_eq!(
        r.schema.names,
        ["gross_sales_total", "cafe", "wage", "x2024", "v5"]
    );
    assert_eq!(
        notes(&r),
        [
            "`names: snake` renamed 4 columns: `Gross Sales (total)` to `gross_sales_total`, `café` to `cafe`, `2024` to `x2024`, `日本語` to `v5`"
        ]
    );
    let unchanged = read_with(
        "wage,hours\n1,2\n",
        CsvOptions {
            names: NameRule::Snake,
            ..CsvOptions::default()
        },
    );
    assert!(unchanged.messages.is_empty());
}

#[test]
fn awkward_names_are_kept_by_default() {
    let r = read("Gross Sales (total),café,日本語,`case`,x y\n1,2,3,4,5\n");
    assert_eq!(
        r.schema.names,
        ["Gross Sales (total)", "café", "日本語", "`case`", "x y"]
    );
}

// ----- rows -----

#[test]
fn a_row_with_the_wrong_number_of_fields_is_z0607() {
    assert_eq!(
        error("a,b,c\n1,2\n"),
        CsvError::FieldCount {
            row: 1,
            line: 2,
            found: 2,
            expected: 3
        }
    );
    assert_eq!(
        error("a,b\n1,2\n3,4,5\n"),
        CsvError::FieldCount {
            row: 2,
            line: 3,
            found: 3,
            expected: 2
        }
    );
    // A quoted line break does not change which line a later row is on.
    assert_eq!(
        error("a,b\n\"x\ny\nz\",1\n3\n"),
        CsvError::FieldCount {
            row: 2,
            line: 5,
            found: 1,
            expected: 2
        }
    );
    let text = render(
        &CsvError::FieldCount {
            row: 14_206,
            line: 14_207,
            found: 3,
            expected: 4,
        },
        "data/wages.csv",
    );
    assert!(
        text.starts_with(
            "error[Z0607]: data row 14,206 (line 14,207) of `data/wages.csv` has 3 fields, but the header has 4"
        ),
        "{text}"
    );
}

#[test]
fn an_unclosed_quote_is_z0607_naming_its_row() {
    assert_eq!(
        error("a,b\n1,\"two\n3,4\n"),
        CsvError::UnclosedQuote { line: 2 }
    );
    assert!(
        render(&CsvError::UnclosedQuote { line: 2 }, "d.csv")
            .contains("opens a quote that is never closed")
    );
}

#[test]
fn a_file_that_is_not_utf8_is_z0608_naming_its_row() {
    let mut bytes = b"a,b\n1,x\n2,".to_vec();
    bytes.extend_from_slice(&[0xff, 0xfe]);
    bytes.extend_from_slice(b"\n");
    assert_eq!(
        read_csv(&bytes, &CsvOptions::default()).unwrap_err(),
        CsvError::NotUtf8 { line: 3 }
    );
    let mut header = vec![0xC3, 0x28];
    header.extend_from_slice(b",b\n1,2\n");
    assert_eq!(
        read_csv(&header, &CsvOptions::default()).unwrap_err(),
        CsvError::NotUtf8 { line: 1 }
    );
    let text = render(&CsvError::NotUtf8 { line: 3 }, "data/x.csv");
    assert!(
        text.starts_with("error[Z0608]: line 3 of `data/x.csv` is not valid UTF-8"),
        "{text}"
    );
    // Latin-1 text is the usual case.
    let latin1 = b"name\nM\xfcller\n";
    assert_eq!(
        read_csv(latin1, &CsvOptions::default()).unwrap_err(),
        CsvError::NotUtf8 { line: 2 }
    );
}

// ----- text -----

#[test]
fn text_that_differs_only_in_normalisation_is_w0601() {
    let r = read("city\ncaf\u{e9}\ncafe\u{301}\nparis\n");
    assert_eq!(
        r.table.column("city").unwrap().n_valid(),
        3,
        "both forms are kept as values"
    );
    assert_eq!(r.messages.len(), 1);
    assert_eq!(r.messages[0].code, "W0601");
    assert!(
        r.messages[0]
            .message
            .starts_with("city holds values that differ only in their Unicode normalisation form")
    );
    assert!(
        read("city\ncaf\u{e9}\ncaf\u{e9}\n").messages.is_empty(),
        "the same form twice is fine"
    );
    assert!(read("city\ncafe\u{301}\nnaïve\n").messages.is_empty());
}

#[test]
fn unicode_text_and_empty_strings() {
    let r = read("a\n日本語\n😀\n\"\"\n\n");
    assert_eq!(
        strs(&r, "a"),
        [Some("日本語".into()), Some("😀".into()), None],
        "a quoted empty string is a missing value; the empty line is blank"
    );
    assert_eq!(
        notes(&r),
        [
            "1 blank line skipped",
            "1 value of a read as NA: 1 empty cell"
        ]
    );
}

// ----- the schema alone -----

#[test]
fn the_schema_is_the_names_and_types_without_the_data() {
    let (schema, messages) = csv_schema(b"a;b\n1;x\n", &CsvOptions::default()).unwrap();
    assert_eq!(schema.names, ["a", "b"]);
    assert_eq!(schema.types, [ColumnType::Int, ColumnType::Str]);
    assert_eq!(messages.len(), 1, "the delimiter note");
    assert_eq!(
        csv_schema(b"a,b,c\n1,2\n", &CsvOptions::default()).unwrap_err(),
        CsvError::FieldCount {
            row: 1,
            line: 2,
            found: 2,
            expected: 3
        }
    );
}

// ----- the messages, as snapshots -----

#[test]
fn messages() {
    let cases: Vec<(&str, CsvError)> = vec![
        ("not_utf8", CsvError::NotUtf8 { line: 3 }),
        ("no_header", CsvError::NoHeader),
        (
            "repeated_name",
            CsvError::RepeatedName {
                name: "wage".into(),
                positions: (1, 3),
            },
        ),
        (
            "case_clash",
            CsvError::CaseClash {
                first: "Wage".into(),
                second: "wage".into(),
            },
        ),
        (
            "snake_clash",
            CsvError::SnakeClash {
                first: "Gross Sales".into(),
                second: "gross_sales".into(),
                snake: "gross_sales".into(),
            },
        ),
        (
            "field_count",
            CsvError::FieldCount {
                row: 14_206,
                line: 14_207,
                found: 3,
                expected: 4,
            },
        ),
        ("unclosed_quote", CsvError::UnclosedQuote { line: 2 }),
        (
            "does_not_fit_text",
            CsvError::DoesNotFit {
                row: 1001,
                line: 1002,
                column: "hours".into(),
                value: "varies".into(),
                ty: ColumnType::Float,
                declared: false,
                late: false,
                others: Vec::new(),
            },
        ),
        (
            "does_not_fit_decimal",
            CsvError::DoesNotFit {
                row: 1001,
                line: 1002,
                column: "n".into(),
                value: "3.5".into(),
                ty: ColumnType::Int,
                declared: false,
                late: false,
                others: Vec::new(),
            },
        ),
        (
            "does_not_fit_bool",
            CsvError::DoesNotFit {
                row: 1001,
                line: 1002,
                column: "flag".into(),
                value: "maybe".into(),
                ty: ColumnType::Bool,
                declared: false,
                late: false,
                others: Vec::new(),
            },
        ),
        (
            "does_not_fit_date",
            CsvError::DoesNotFit {
                row: 1001,
                line: 1002,
                column: "sold".into(),
                value: "16/10/2026".into(),
                ty: ColumnType::Date,
                declared: false,
                late: false,
                others: Vec::new(),
            },
        ),
        (
            "does_not_fit_declared",
            CsvError::DoesNotFit {
                row: 2,
                line: 3,
                column: "Gross Sales".into(),
                value: "x".into(),
                ty: ColumnType::Int,
                declared: true,
                late: false,
                others: Vec::new(),
            },
        ),
        (
            "no_such_column",
            CsvError::NoSuchColumn {
                name: "Hours".into(),
                candidates: vec!["wage".into(), "hours".into()],
            },
        ),
    ];
    for (name, e) in cases {
        insta::assert_snapshot!(name, render(&e, "data/wages.csv"));
    }
    let r = read(
        "sold,at,city\n16/10/2026,2026-10-16T13:45:30+02:00,caf\u{e9}\n04/05/2026,2026-10-16T11:45:30,cafe\u{301}\n",
    );
    let shown: Vec<String> = r
        .messages
        .iter()
        .map(|d| d.render(&Sources::new()))
        .collect();
    insta::assert_snapshot!("notes_and_warnings", shown.join("\n"));
}

#[test]
fn types_may_name_a_column_by_its_header_or_its_snake_name() {
    let text = "Gross Wage,ID\n00123,1\n00456,2\n";
    for declared in ["Gross Wage", "gross_wage"] {
        let options = CsvOptions {
            names: NameRule::Snake,
            types: vec![(declared.into(), TypeSpec::Str)],
            ..CsvOptions::default()
        };
        let r = read_with(text, options);
        assert_eq!(r.schema.names, ["gross_wage", "id"]);
        assert_eq!(
            strs(&r, "gross_wage"),
            [Some("00123".into()), Some("00456".into())],
            "{declared}"
        );
    }
}

// ----- the options of release 0.2.0: quote, decimal, thousands, encoding -----

#[test]
fn another_quote_character_or_none() {
    let single = read_with(
        "name,n\n'Smith, John',1\n'it''s',2\n",
        CsvOptions {
            quote: Some(b'\''),
            ..CsvOptions::default()
        },
    );
    assert_eq!(
        strs(&single, "name"),
        [Some("Smith, John".to_string()), Some("it's".to_string())]
    );
    assert_eq!(ints(&single, "n"), [Some(1), Some(2)]);
    // Without quoting, a quotation mark is an ordinary character and never opens a value.
    let none = read_with(
        "a,b\n\"x,1\n2,\"y\"\n",
        CsvOptions {
            quote: None,
            ..CsvOptions::default()
        },
    );
    assert_eq!(
        strs(&none, "a"),
        [Some("\"x".to_string()), Some("2".to_string())]
    );
    assert_eq!(
        strs(&none, "b"),
        [Some("1".to_string()), Some("\"y\"".to_string())]
    );
    // With the usual quote, the same file reads `"x,1\n2,"` as one value and has too few fields.
    assert!(matches!(
        error("a,b\n\"x,1\n2,\"y\"\n"),
        CsvError::FieldCount {
            row: 1,
            line: 2,
            found: 1,
            expected: 2
        }
    ));
    assert!(matches!(
        error("a,b\n\"x,1\n"),
        CsvError::UnclosedQuote { line: 2 }
    ));
}

#[test]
fn a_decimal_comma_makes_the_semicolon_the_default_delimiter() {
    let comma = CsvOptions {
        numbers: NumberFormat {
            decimal: b',',
            thousands: None,
        },
        ..CsvOptions::default()
    };
    let read = read_with("a;b;c\n1,5;2;x\n-3,0;1e3;y\n", comma.clone());
    assert_eq!(
        read.schema.types,
        [ColumnType::Float, ColumnType::Float, ColumnType::Str]
    );
    assert_eq!(floats(&read, "a"), [Some(1.5), Some(-3.0)]);
    assert_eq!(floats(&read, "b"), [Some(2.0), Some(1000.0)]);
    // A `.` is then not a decimal mark: `1.5` is text.
    let dotted = read_with("a;b\n1.5;2\n", comma.clone());
    assert_eq!(dotted.schema.types, [ColumnType::Str, ColumnType::Int]);
    // Whole numbers stay Ints, and `na_values:` codes are read under the same format.
    let codes = read_with(
        "a;b\n-99;1,5\n2;-99,5\n",
        CsvOptions {
            na_values: vec!["-99".into(), "-99,5".into()],
            ..comma
        },
    );
    assert_eq!(ints(&codes, "a"), [None, Some(2)]);
    assert_eq!(floats(&codes, "b"), [Some(1.5), None]);
}

#[test]
fn thousands_separators_are_removed_only_between_groups_of_three() {
    let grouped = CsvOptions {
        numbers: NumberFormat {
            decimal: b'.',
            thousands: Some(b','),
        },
        ..CsvOptions::default()
    };
    let read = read_with(
        "a,b\n\"1,234\",\"1,234.5\"\n\"12,345,678\",7\n5,\"-1,000.25\"\n",
        grouped.clone(),
    );
    assert_eq!(read.schema.types, [ColumnType::Int, ColumnType::Float]);
    assert_eq!(ints(&read, "a"), [Some(1234), Some(12_345_678), Some(5)]);
    assert_eq!(
        floats(&read, "b"),
        [Some(1234.5), Some(7.0), Some(-1000.25)]
    );
    // Badly grouped digits are text, not a number read wrongly.
    let bad = read_with("a\n\"1,23\"\n\"12,3456\"\n\",123\"\n", grouped);
    assert_eq!(bad.schema.types, [ColumnType::Str]);
    // The German way: `.` between groups and a decimal comma.
    let german = read_with(
        "a;b\n1.234,5;1\n987,25;2\n1.000.000;3\n",
        CsvOptions {
            numbers: NumberFormat {
                decimal: b',',
                thousands: Some(b'.'),
            },
            ..CsvOptions::default()
        },
    );
    assert_eq!(german.schema.types, [ColumnType::Float, ColumnType::Int]);
    assert_eq!(
        floats(&german, "a"),
        [Some(1234.5), Some(987.25), Some(1_000_000.0)]
    );
    // A space as the separator, as French files have it.
    let spaced = read_with(
        "a\n\"1 234\"\n\"12 345 678\"\n",
        CsvOptions {
            numbers: NumberFormat {
                decimal: b'.',
                thousands: Some(b' '),
            },
            ..CsvOptions::default()
        },
    );
    assert_eq!(ints(&spaced, "a"), [Some(1234), Some(12_345_678)]);
}

#[test]
fn an_encoding_decodes_the_file_and_an_undecodable_byte_is_z0608() {
    let latin1 = encoding_rs::Encoding::for_label(b"windows-1252");
    let bytes = b"name,n\ncaf\xe9,1\nJ\xf6rg,2\n";
    let read = zeff_data::csv::read_csv(
        bytes,
        &CsvOptions {
            encoding: latin1,
            ..CsvOptions::default()
        },
    )
    .unwrap();
    assert_eq!(
        strs(&read, "name"),
        [Some("café".to_string()), Some("Jörg".to_string())]
    );
    assert_eq!(ints(&read, "n"), [Some(1), Some(2)]);
    // Without the option, the same bytes are not UTF-8.
    assert!(matches!(
        zeff_data::csv::read_csv(bytes, &CsvOptions::default()),
        Err(CsvError::NotUtf8 { line: 2 })
    ));
    // UTF-16 with its byte-order mark, as Excel exports Unicode text.
    let mut utf16: Vec<u8> = vec![0xFF, 0xFE];
    for unit in "a,b\n1,東京\n".encode_utf16() {
        utf16.extend_from_slice(&unit.to_le_bytes());
    }
    let read = zeff_data::csv::read_csv(
        &utf16,
        &CsvOptions {
            encoding: encoding_rs::Encoding::for_label(b"utf-16le"),
            ..CsvOptions::default()
        },
    )
    .unwrap();
    assert_eq!(strs(&read, "b"), [Some("東京".to_string())]);
    // A byte sequence the encoding does not have (a Shift_JIS lead byte before a space), named
    // by row; the single-byte encodings of the WHATWG list give every byte a character.
    let bad = zeff_data::csv::read_csv(
        b"a\n1\n\x81 \n",
        &CsvOptions {
            encoding: encoding_rs::Encoding::for_label(b"shift_jis"),
            ..CsvOptions::default()
        },
    );
    match bad {
        Err(CsvError::Undecodable { line, encoding }) => {
            assert_eq!(line, 3);
            assert_eq!(encoding, "Shift_JIS");
        }
        other => panic!("{other:?}"),
    }
    let shown = render(
        &CsvError::Undecodable {
            line: 3,
            encoding: "ISO-8859-15".to_string(),
        },
        "data/f.csv",
    );
    assert!(
        shown.starts_with("error[Z0608]: line 3 of `data/f.csv` cannot be decoded as ISO-8859-15"),
        "{shown}"
    );
    insta::assert_snapshot!("undecodable_byte", shown);
    insta::assert_snapshot!(
        "not_utf8_suggests_encoding",
        render(&CsvError::NotUtf8 { line: 2 }, "data/f.csv")
    );
}

#[test]
fn a_header_of_tens_of_thousands_of_names_is_read_without_comparing_them_in_pairs() {
    // Found by the nightly fuzz target: 34 KB of delimiters took nineteen seconds, because every
    // column name was compared, lower-cased, with every earlier one.
    let n = 40_000;
    let header: Vec<String> = (0..n).map(|i| format!("v{i}")).collect();
    let row: Vec<String> = (0..n).map(|i| i.to_string()).collect();
    let text = format!("{}\n{}\n", header.join(","), row.join(","));
    let started = std::time::Instant::now();
    let read = read_csv(text.as_bytes(), &CsvOptions::default()).unwrap();
    assert_eq!(read.table.n_cols(), n);
    assert!(
        started.elapsed() < std::time::Duration::from_secs(20),
        "{:?}",
        started.elapsed()
    );
    // The first repeat and the first case clash are still the ones reported.
    let clash = format!("{},V3\n1,2,3,4,5\n", "v0,v1,v2,v3,v4");
    assert!(matches!(
        read_csv(clash.as_bytes(), &CsvOptions::default()),
        Err(CsvError::CaseClash { .. })
    ));
}

// ----- the messages and notes of release 0.11.0, step 17 (open decisions #326 and #327) -----

#[test]
fn a_column_without_a_name_is_read_by_its_position_with_a_note() {
    // The file `write.csv` writes from a frame with row names: its first name is empty.
    let r = read("\"\",\"wage\",\"hours\"\n\"1\",12.5,40\n\"2\",9.75,38\n");
    assert_eq!(r.schema.names, ["v1", "wage", "hours"]);
    assert_eq!(r.table.rows(), 2);
    assert_eq!(
        notes(&r),
        ["column 1 has no name in the file and is read as v1"]
    );
    edge(
        "an empty name in the header",
        "read, the column named by its position (v1, v2, ...) as `header: false` names it, with a note",
    );
    let r = read("a,,c,\n1,2,3,4\n");
    assert_eq!(r.schema.names, ["a", "v2", "c", "v4"]);
    assert_eq!(
        notes(&r),
        ["columns 2 and 4 have no name in the file and are read as v2 and v4"]
    );
    let r = read(",,,x\n1,2,3,4\n");
    assert_eq!(
        notes(&r)[0],
        "columns 1, 2 and 3 have no name in the file and are read as v1, v2 and v3"
    );
    // `types:` reaches such a column by its new name.
    let options = CsvOptions {
        types: vec![("v1".to_string(), TypeSpec::Str)],
        ..CsvOptions::default()
    };
    let r = read_with(",x\n1,2\n", options);
    assert_eq!(r.schema.types, [ColumnType::Str, ColumnType::Int]);
    // A name the file gives to another column is still a repeat.
    assert_eq!(
        error("v2,,c\n1,2,3\n"),
        CsvError::RepeatedName {
            name: "v2".into(),
            positions: (1, 2)
        }
    );
    // `names: snake` gave the same name before, with its own note.
    let options = CsvOptions {
        names: NameRule::Snake,
        ..CsvOptions::default()
    };
    let r = read_with(",Wage\n1,2\n", options);
    assert_eq!(r.schema.names, ["v1", "wage"]);
    assert_eq!(
        notes(&r),
        ["`names: snake` renamed 2 columns: `` to `v1`, `Wage` to `wage`"]
    );
    // And `zeff check` reads the names the same way.
    let (schema, messages) = csv_schema(b",x\n1,2\n", &CsvOptions::default()).unwrap();
    assert_eq!(schema.names, ["v1", "x"]);
    assert_eq!(messages.len(), 1);
}

#[test]
fn the_default_missing_codes_are_counted_in_a_note() {
    let r = read("a,b,c\n1,.,x\n,.,NA\n3,.,\nNA,.,y\n");
    assert_eq!(
        notes(&r),
        [
            "2 values of a read as NA: 1 empty cell, 1 \"NA\"",
            "4 values of b read as NA: 4 \".\"",
            "2 values of c read as NA: 1 empty cell, 1 \"NA\"",
            // A column with no value in any row stays Str, and a note says so (#458).
            "b read as Str: it holds no value in any row",
        ]
    );
    // White space around a code is no other code, and a cell of spaces is an empty one.
    let r = read("a,b\n1,  \n2, NA \n3,x\n");
    assert_eq!(
        notes(&r),
        ["2 values of b read as NA: 1 empty cell, 1 \"NA\""]
    );
    // Beside the codes of `na_values:`, which keep their own note.
    let options = CsvOptions {
        na_values: vec!["-99".to_string()],
        ..CsvOptions::default()
    };
    let r = read_with("a\n1\n-99\n.\n", options);
    assert_eq!(
        notes(&r),
        [
            "1 value of a read as NA: 1 \".\"",
            "1 value of a read as NA from na_values -99",
        ]
    );
    // A column without a missing value has no note, and counts pass 999 with a comma.
    let mut text = String::from("a,b\n");
    for i in 0..1_500 {
        text.push_str(&format!("{i},.\n"));
    }
    assert_eq!(
        notes(&read(&text)),
        [
            "1,500 values of b read as NA: 1,500 \".\"",
            "b read as Str: it holds no value in any row",
        ]
    );
}

#[test]
fn every_column_that_does_not_fit_is_named_in_one_refusal() {
    // Three columns guessed from the first 1,000 rows, two of which meet text further down,
    // and a third column declared Int that meets a decimal.
    let mut text = String::from("a,b,c,d\n");
    for i in 0..1_000 {
        text.push_str(&format!("{i},{i},{i},{i}\n"));
    }
    text.push_str("1,2,n/a,4\n5,x,7,8.5\n");
    let options = CsvOptions {
        types: vec![("d".to_string(), TypeSpec::Int)],
        ..CsvOptions::default()
    };
    let e = read_csv(text.as_bytes(), &options).unwrap_err();
    let CsvError::DoesNotFit {
        row,
        line,
        column,
        value,
        others,
        ..
    } = &e
    else {
        panic!("{e:?}")
    };
    // The leftmost column first, then the others from the left, each with its first value.
    assert_eq!(
        (*row, *line, column.as_str(), value.as_str()),
        (1_002, 1_003, "b", "x")
    );
    let others: Vec<(usize, &str, &str)> = others
        .iter()
        .map(|o| (o.row, o.column.as_str(), o.value.as_str()))
        .collect();
    assert_eq!(others, [(1_001, "c", "n/a"), (1_002, "d", "8.5")]);
    let shown = render(&e, "data/f.csv");
    assert!(
        shown.contains("declare them with `types: {b: Str, c: Str, d: Float}`, add the values to `na_values:`, or fix the file"),
        "{shown}"
    );
    insta::assert_snapshot!("does_not_fit_several", shown);

    // More columns than a screen holds: the first nine are named, and the rest counted.
    let mut header: Vec<String> = Vec::new();
    let mut first: Vec<String> = Vec::new();
    let mut late: Vec<String> = Vec::new();
    for c in 0..14 {
        header.push(format!("x{c}"));
        first.push(c.to_string());
        late.push("?".to_string());
    }
    let mut text = format!("{}\n", header.join(","));
    for _ in 0..1_000 {
        text.push_str(&format!("{}\n", first.join(",")));
    }
    text.push_str(&format!("{}\n", late.join(",")));
    let shown = render(&error(&text), "data/f.csv");
    assert_eq!(shown.matches("help: column `x").count(), 9, "{shown}");
    assert!(
        shown.contains("4 more columns hold values that do not fit"),
        "{shown}"
    );
    assert!(shown.contains("x13: Str}"), "{shown}");
}

#[test]
fn a_file_of_one_column_of_spaced_values_is_warned_of() {
    let text = "id name age\n1 Ann 34\n2 Bob 51\n";
    let r = read(text);
    assert_eq!(r.table.n_cols(), 1);
    assert_eq!(
        notes(&r),
        ["W0603 the file was read as one column, and every value in it holds a space"]
    );
    let help = &r.messages[0].help;
    assert_eq!(
        help,
        &["if the values are separated by spaces, read the file with `delim: \" \"`"]
    );
    // Read as the warning says, it is three columns.
    let options = CsvOptions {
        delim: Some(b' '),
        ..CsvOptions::default()
    };
    let r = read_with(text, options);
    assert_eq!(r.table.n_cols(), 3);
    assert!(r.messages.is_empty(), "{:?}", notes(&r));

    // Not for a column of sentences under a name without a space, nor for one value
    // without a space, nor for numbers, nor when `delim:` was given.
    assert!(notes(&read("comment\nvery good\nnot bad\n")).is_empty());
    assert!(notes(&read("a b\nx y\nz\n")).is_empty());
    assert!(notes(&read("a\n1\n2\n")).is_empty());
    let options = CsvOptions {
        delim: Some(b','),
        ..CsvOptions::default()
    };
    assert!(read_with(text, options).messages.is_empty());
    // A file without a header has no name to look at.
    let options = CsvOptions {
        header: false,
        ..CsvOptions::default()
    };
    let r = read_with("1 Ann\n2 Bob\n", options);
    assert_eq!(notes(&r).len(), 1);
}

#[test]
fn values_with_the_replacement_character_are_warned_of() {
    // A file once read as Latin-1 text and saved as UTF-8: the ô of Côte is lost.
    let mut text = String::from("country,\"note\"\n");
    text.push_str("France,ok\n");
    text.push_str("C\u{FFFD}te d'Ivoire,\"two\nlines\"\n");
    text.push_str("Chile,ok\n");
    text.push_str("C\u{FFFD}te d'Ivoire,\"x \u{FFFD}\"\n");
    let r = read(&text);
    assert_eq!(
        notes(&r),
        [
            "W0604 2 rows hold the replacement character U+FFFD, the first of them data row 2 (line 3) of the file"
        ]
    );
    assert!(r.messages[0].help[0].contains("`encoding: \"windows-1252\"`"));
    // The line of the first counts a line break inside quotes before it.
    let text = "a,b\n\"x\ny\",1\n\"\u{FFFD}\",2\n";
    assert_eq!(
        notes(&read(text)),
        ["W0604 1 row holds the replacement character U+FFFD, data row 2 (line 4) of the file"]
    );
    // A file without it says nothing.
    assert!(notes(&read("a\nCôte\n")).is_empty());
}

// ----- a column with no value in the rows a type is guessed from (open decision #458) -----

/// A file of `rows` rows whose column `b` holds nothing before data row `first`.
fn late_text(rows: usize, first: usize, value: impl Fn(usize) -> String) -> String {
    let mut text = String::from("a,b\n");
    for row in 1..=rows {
        if row < first {
            text.push_str(&format!("{row},\n"));
        } else {
            text.push_str(&format!("{row},{}\n", value(row)));
        }
    }
    text
}

/// The column a late column is read as is the column the same file gives with that type
/// declared: the same type and the same value in every row. And the names and types read
/// alone, as the check of a script reads them, are the types of the reading.
#[test]
fn a_late_column_is_the_column_its_type_declared_gives() {
    type Make = fn(usize) -> String;
    let kinds: [(Make, ColumnType, TypeSpec); 6] = [
        (|row| (row * 3).to_string(), ColumnType::Int, TypeSpec::Int),
        (
            |row| format!("{}.25", row),
            ColumnType::Float,
            TypeSpec::Float,
        ),
        (
            |row| ["north", "south", "7 west"][row % 3].to_string(),
            ColumnType::Str,
            TypeSpec::Str,
        ),
        (
            |row| (row % 2 == 0).to_string(),
            ColumnType::Bool,
            TypeSpec::Bool,
        ),
        (
            |row| format!("2026-04-{:02}", row % 30 + 1),
            ColumnType::Date,
            TypeSpec::Date(None),
        ),
        (
            |row| format!("2026-04-{:02} 09:{:02}:30", row % 30 + 1, row % 60),
            ColumnType::DateTime,
            TypeSpec::DateTime(None),
        ),
    ];
    for (value, ty, spec) in kinds {
        for (rows, first) in [
            (1_001, 1_001),
            (1_040, 1_002),
            (2_400, 1_001),
            (3_000, 2_999),
        ] {
            let text = late_text(rows, first, value);
            let guessed = read(&text);
            assert_eq!(guessed.schema.types, [ColumnType::Int, ty], "{first}");
            let declared = read_with(
                &text,
                CsvOptions {
                    types: vec![("b".to_string(), spec.clone())],
                    ..CsvOptions::default()
                },
            );
            assert_eq!(declared.schema.types, guessed.schema.types);
            let (one, two) = (
                guessed.table.column("b").unwrap(),
                declared.table.column("b").unwrap(),
            );
            for row in 0..rows {
                assert_eq!(one.get(row), two.get(row), "row {}", row + 1);
                assert_eq!(one.get(row) == Some(V::Na), row + 1 < first);
            }
            // The guess says where the values begin, and the declaration says nothing.
            let line = format!(
                "b read as {}: its first 1,000 rows hold no value, and its type is guessed from the values that begin at data row {} (line {})",
                ty.name(),
                zeff_diagnostics::count(first as u64),
                zeff_diagnostics::count(first as u64 + 1)
            );
            assert!(notes(&guessed).contains(&line), "{:?}", notes(&guessed));
            assert!(
                notes(&declared)
                    .iter()
                    .all(|note| !note.contains("guessed"))
            );
            let (schema, _) = csv_schema(text.as_bytes(), &CsvOptions::default()).unwrap();
            assert_eq!(schema.types, guessed.schema.types);
        }
    }
}

/// The rows a type is guessed from are the first 1,000 that hold a value, each column by its
/// own: the missing codes among them, the defaults and the script's, are not values.
#[test]
fn the_values_a_late_column_is_guessed_from_pass_over_the_missing_codes() {
    // 1,000 whole numbers from row 1,001, every second row between them a code, and then
    // a decimal: it is past the first 1,000 values, so the column is Int until its row.
    let mut text = String::from("a,b\n");
    for row in 1..=1_000 {
        text.push_str(&format!("{row},{}\n", ["", "NA", ".", "-99"][row % 4]));
    }
    for k in 1..=1_000 {
        text.push_str(&format!("x,{k}\nx,{}\n", ["", "NA", ".", "-99"][k % 4]));
    }
    let with_codes = CsvOptions {
        na_values: vec!["-99".to_string()],
        types: vec![("a".to_string(), TypeSpec::Str)],
        ..CsvOptions::default()
    };
    let whole = read_with(&text, with_codes.clone());
    assert_eq!(whole.schema.types[1], ColumnType::Int);
    // The 1,001st value decides nothing: a decimal there widens, and text there is refused.
    let widened = read_with(&format!("{text}x,2.5\n"), with_codes.clone());
    assert_eq!(widened.schema.types[1], ColumnType::Float);
    assert!(
        notes(&widened).contains(
            &"b read as Float: its first 1,000 values hold whole numbers, and data row 3,001 (line 3,002) holds 2.5"
                .to_string()
        ),
        "{:?}",
        notes(&widened)
    );
    match read_csv(format!("{text}x,seven\n").as_bytes(), &with_codes) {
        Err(CsvError::DoesNotFit { row, late, ty, .. }) => {
            assert_eq!((row, late, ty), (3_001, true, ColumnType::Int));
        }
        other => panic!("{:?}", other.map(|read| read.schema)),
    }
    // Without the script's code, -99 is a value, and the column is not late at all.
    let plain = read_with(
        &text,
        CsvOptions {
            types: vec![("a".to_string(), TypeSpec::Str)],
            ..CsvOptions::default()
        },
    );
    assert_eq!(plain.schema.types[1], ColumnType::Int);
    assert!(notes(&plain).iter().all(|note| !note.contains("guessed")));
}
