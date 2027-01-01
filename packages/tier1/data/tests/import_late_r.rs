//! A column with no value in its first 1,000 rows, against R's readers (testing handbook,
//! section 1.1; release 0.12.0, step 12a; open decision #458): the files of
//! `tests/reference/r/import_late.R`, read by Zeff, give in each column the type, the count of
//! values, their sum, the first and last three and the row of the first value that
//! `data.table::fread` gives. Every number is a whole number or a multiple of a quarter, so the
//! comparison is exact.
//!
//! Where Zeff departs from `fread`, the place is named in [`Departure`] with the reason, and
//! the test holds R to the departure, so that a later version of R that reads otherwise is
//! seen here.

use serde_json::Value as Json;
use zeff_columns::{Column, ColumnType, Value as Cell};
use zeff_data::csv::{CsvError, CsvOptions, CsvRead, TypeSpec, csv_schema, read_csv};
use zeff_dates::{format_iso_date, format_iso_datetime};
use zeff_testkit::root;

/// The reference file of this file, as the validation record names it.
const REFERENCE: &str = "r/import_late.json";

fn r_reference() -> Json {
    let path = root().join("tests/reference/r/import_late.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

/// A file of the reference, as the R script wrote it.
fn file(name: &str) -> Vec<u8> {
    let path = root().join("tests/reference/r/import_late").join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Where Zeff and `fread` part, on purpose.
#[derive(Debug, PartialEq, Clone, Copy)]
enum Departure {
    /// A column with no value in any row. `fread` and `read.csv` make it a logical column of
    /// `NA`. Zeff has nothing to guess a type from and keeps it `Str`, as it always has, and
    /// a note says so (#458, option A).
    NoValue,
}

fn departs(column: &str) -> Option<Departure> {
    (column == "never").then_some(Departure::NoValue)
}

/// The Zeff type of a class `fread` gives a column.
fn zeff_type(class: &str) -> ColumnType {
    match class {
        "integer" => ColumnType::Int,
        "numeric" => ColumnType::Float,
        "character" => ColumnType::Str,
        "logical" => ColumnType::Bool,
        "IDate" => ColumnType::Date,
        "POSIXct" => ColumnType::DateTime,
        other => panic!("a class the test has no type for: {other}"),
    }
}

/// The values of a column that are not missing, each as the R script writes it, the rows
/// they stand in counted from 1, and their sum where they are numbers.
fn described(column: &Column) -> (Vec<String>, Vec<usize>, Option<f64>) {
    let mut texts = Vec::new();
    let mut rows = Vec::new();
    let mut sum = None;
    for row in 0..column.len() {
        let text = match column.get(row) {
            Some(Cell::Na) | None => continue,
            Some(Cell::Int(k)) => {
                sum = Some(sum.unwrap_or(0.0) + k as f64);
                k.to_string()
            }
            Some(Cell::Float(x)) => {
                sum = Some(sum.unwrap_or(0.0) + x);
                format!("{x:.2}")
            }
            Some(Cell::Bool(b)) => b.to_string(),
            Some(Cell::Str(s)) => s.to_owned(),
            Some(Cell::Date(days)) => format_iso_date(days),
            Some(Cell::DateTime(micros)) => format_iso_datetime(micros),
            Some(other) => panic!("row {} holds {other:?}", row + 1),
        };
        texts.push(text);
        rows.push(row + 1);
    }
    (texts, rows, sum)
}

fn texts(value: &Json) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect()
}

/// Holds each column of a reading to what `fread` read, and counts the comparisons.
fn held_to_fread(read: &CsvRead, columns: &[Json]) -> usize {
    let mut compared = 0;
    assert_eq!(read.schema.names.len(), columns.len());
    for (at, theirs) in columns.iter().enumerate() {
        let name = theirs["name"].as_str().unwrap();
        assert_eq!(read.schema.names[at], name);
        let column = read.table.column(name).unwrap();
        let class = theirs["fread"].as_str().unwrap();
        let values = theirs["values"].as_u64().unwrap() as usize;
        let (mine, rows, sum) = described(column);
        assert_eq!(mine.len(), values, "{name}: the count of values");
        compared += 1;
        match departs(name) {
            Some(Departure::NoValue) => {
                // R is held to the departure: a logical column with no value.
                assert_eq!(class, "logical", "{name}");
                assert_eq!(values, 0, "{name}");
                assert_eq!(column.ty(), ColumnType::Str, "{name}");
                continue;
            }
            None => assert_eq!(column.ty(), zeff_type(class), "{name}: the type"),
        }
        compared += 1;
        assert_eq!(
            rows.first().copied(),
            theirs["first_row"].as_u64().map(|row| row as usize),
            "{name}: the row of the first value"
        );
        let first = texts(&theirs["first"]);
        let last = texts(&theirs["last"]);
        assert_eq!(mine[..first.len()], first[..], "{name}: the first values");
        assert_eq!(
            mine[mine.len() - last.len()..],
            last[..],
            "{name}: the last values"
        );
        compared += 1 + first.len() + last.len();
        if let Some(theirs) = theirs["sum"].as_str() {
            let theirs: f64 = theirs.parse().unwrap();
            assert_eq!(
                sum.map(f64::to_bits),
                Some(theirs.to_bits()),
                "{name}: the sum"
            );
            compared += 1;
        }
    }
    compared
}

fn notes(read: &CsvRead) -> Vec<&str> {
    read.messages.iter().map(|m| m.message.as_str()).collect()
}

#[test]
fn late_columns_are_read_as_fread_reads_them() {
    let reference = r_reference();
    let late = &reference["late"];
    let bytes = file(late["file"].as_str().unwrap());
    let columns = late["columns"].as_array().unwrap();
    let read = read_csv(&bytes, &CsvOptions::default()).unwrap();
    assert_eq!(
        read.table.rows() as u64,
        reference["rows"].as_u64().unwrap()
    );
    let compared = held_to_fread(&read, columns);

    // What the reading says: the counts of the missing codes, then each column that was
    // read as a Float after whole numbers, then the late columns in the file's order, and
    // last the column with no value.
    let said: Vec<&str> = notes(&read)
        .into_iter()
        .filter(|note| !note.contains(" read as NA: "))
        .collect();
    assert_eq!(
        said,
        [
            "wide_late read as Float: its first 1,000 values hold whole numbers, and data row 2,250 (line 2,251) holds 7.5",
            "edge read as Float: its first 1,000 rows hold whole numbers, and data row 1,001 (line 1,002) holds 1001.50",
            "int_late read as Int: its first 1,000 rows hold no value, and its type is guessed from the values that begin at data row 1,201 (line 1,202)",
            "float_late read as Float: its first 1,000 rows hold no value, and its type is guessed from the values that begin at data row 1,001 (line 1,002)",
            "mixed_late read as Float: its first 1,000 rows hold no value, and its type is guessed from the values that begin at data row 1,101 (line 1,102)",
            "wide_late read as Float: its first 1,000 rows hold no value, and its type is guessed from the values that begin at data row 1,001 (line 1,002)",
            "text_late read as Str: its first 1,000 rows hold no value, and its type is guessed from the values that begin at data row 1,501 (line 1,502)",
            "when_late read as DateTime: its first 1,000 rows hold no value, and its type is guessed from the values that begin at data row 1,101 (line 1,102)",
            "day_late read as Date: its first 1,000 rows hold no value, and its type is guessed from the values that begin at data row 1,301 (line 1,302)",
            "flag_late read as Bool: its first 1,000 rows hold no value, and its type is guessed from the values that begin at data row 1,051 (line 1,052)",
            "code_late read as Int: its first 1,000 rows hold no value, and its type is guessed from the values that begin at data row 1,101 (line 1,102)",
            "never read as Str: it holds no value in any row",
        ]
    );

    // The names and types alone, as the check of a script reads them, are those of the
    // reading, but for a column read as Float after whole numbers, which the check cannot
    // know without reading every value.
    let (schema, _) = csv_schema(&bytes, &CsvOptions::default()).unwrap();
    assert_eq!(schema.names, read.schema.names);
    for ((name, checked), read) in schema
        .names
        .iter()
        .zip(&schema.types)
        .zip(&read.schema.types)
    {
        match name.as_str() {
            "wide_late" | "edge" => {
                assert_eq!((*checked, *read), (ColumnType::Int, ColumnType::Float))
            }
            _ => assert_eq!(checked, read, "{name}"),
        }
    }

    let record = zeff_validation::check("import", REFERENCE, "late.csv");
    record.agreed(
        "of each column with no value in its first 1,000 rows: the type, the count of values, the row of the first, the first and last three, and the sum, as fread reads them",
        compared,
    );
    record.edge(
        "a column with no value in any row",
        "read as Str with a note, where fread and read.csv make it a logical column of NA: nothing says what type it is",
    );
}

/// A late column is held to its first 1,000 values as any column is held to its first 1,000
/// rows: text further down stops the import (Z0606), where `fread` reads the whole column
/// again as text. Declared `Str`, it is read as `fread` reads it.
#[test]
fn text_after_the_first_values_of_a_late_column_stops_the_import() {
    let reference = r_reference();
    let late = &reference["late_text"];
    let bytes = file(late["file"].as_str().unwrap());
    let columns = late["columns"].as_array().unwrap();
    assert_eq!(columns[1]["fread"], "character");
    assert_eq!(columns[1]["read_csv"], "character");
    match read_csv(&bytes, &CsvOptions::default()) {
        Err(CsvError::DoesNotFit {
            row,
            line,
            column,
            value,
            ty,
            declared,
            late,
            others,
        }) => {
            assert_eq!((row, line), (2_100, 2_101));
            assert_eq!((column.as_str(), value.as_str()), ("turns", "seven"));
            assert_eq!(ty, ColumnType::Int);
            assert!(!declared);
            assert!(late);
            assert!(others.is_empty());
        }
        other => panic!("{:?}", other.map(|read| read.schema)),
    }
    let declared = CsvOptions {
        types: vec![("turns".to_owned(), TypeSpec::Str)],
        ..CsvOptions::default()
    };
    let read = read_csv(&bytes, &declared).unwrap();
    let compared = held_to_fread(&read, columns);
    // A declared column is not guessed, so nothing is said of where its values begin.
    assert!(
        notes(&read)
            .iter()
            .all(|note| note.contains(" read as NA: "))
    );
    let record = zeff_validation::check("import", REFERENCE, "late_text.csv");
    record.agreed(
        "a late column of whole numbers that turns to text, declared Str: the type, the count, the row of the first value and the values as fread reads them",
        compared,
    );
    record.edge(
        "text after the first 1,000 values of a late column, its type guessed",
        "Z0606, naming the row, as for any column: fread reads the column again as text",
    );
}
