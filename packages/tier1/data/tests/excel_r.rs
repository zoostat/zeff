//! What R's `readxl` reads from the Excel workbooks Zeff writes (testing handbook, section
//! 1.1, "Storage round trips"; Language Reference, section 6.1, "Saving"; release 0.11.0,
//! step 21).
//!
//! `tests/reference/r/excel_save.R` reads each kept workbook cell by cell and writes every
//! cell's kind and value. This file holds the frame `save` wrote to that, cell by cell: a
//! number to the same number, true and false, text as it was, a date or a datetime to the
//! millisecond, and each departure the note of `save` names (an infinity as missing, a date
//! outside Excel's calendar as text, a whole number past 2^53 to the nearest number, a last
//! row without values not seen). R's `readxl` reads an empty text as missing, as Excel shows it.

use serde_json::Value as Json;
use zeff_columns::workbook_write::check;
use zeff_columns::{ColumnType, Table, Value as Cell};
use zeff_data::excel::{reference_files, xlsx_bytes};
use zeff_testkit::root;

/// The reference file of this file, as the validation record names it.
const REFERENCE: &str = "r/excel_save.json";

fn r_reference() -> Json {
    let path = root().join("tests/reference/r/excel_save.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

/// A control character as the R script writes it, `<07>`.
fn visible(text: &str) -> String {
    text.chars()
        .map(|c| {
            if (c as u32) < 32 && c != '\n' {
                format!("<{:02X}>", c as u32)
            } else {
                c.to_string()
            }
        })
        .collect()
}

/// Whole milliseconds, half away from zero, as `readxl` rounds a datetime.
fn millis(micros: i64) -> i64 {
    let whole = micros.div_euclid(1000);
    if micros.rem_euclid(1000) >= 500 {
        whole + 1
    } else {
        whole
    }
}

/// What R should find in a cell: its kind and its value as the R script writes them, a
/// number as the number itself.
#[derive(Debug, PartialEq)]
enum Expected {
    Missing,
    Number(f64),
    Logical(bool),
    Text(String),
    Millis(i64),
}

fn expected(table: &Table, column: &str, row: usize, codes: bool) -> Expected {
    let data = table.column(column).unwrap();
    let in_calendar = |days: i32| (-25_567..=2_932_896).contains(&days);
    match data.get(row).unwrap() {
        Cell::Na => Expected::Missing,
        Cell::Bool(b) => Expected::Logical(b),
        Cell::Int(i) => Expected::Number(i as f64),
        Cell::Float(x) if x.is_finite() => Expected::Number(x),
        Cell::Float(_) => Expected::Missing,
        Cell::Str("") => Expected::Missing,
        Cell::Str(text) => Expected::Text(visible(text)),
        Cell::Category(label) if codes => {
            let code = data.as_codes().unwrap().nth(row).unwrap().unwrap();
            let _ = label;
            Expected::Number(f64::from(code + 1))
        }
        Cell::Category(label) => Expected::Text(label.to_owned()),
        Cell::Date(d) if in_calendar(d) => Expected::Millis(i64::from(d) * 86_400_000),
        Cell::Date(d) => Expected::Text(zeff_dates::format_iso_date(d)),
        Cell::DateTime(t) if in_calendar(zeff_dates::days_of_micros(t)) => {
            Expected::Millis(millis(t))
        }
        Cell::DateTime(t) => Expected::Text(zeff_dates::format_iso_datetime(t)),
        Cell::Opaque(_) => panic!("no opaque column is written"),
    }
}

fn found(cell: &Json) -> Expected {
    if cell.is_null() {
        return Expected::Missing;
    }
    let value = cell["value"].as_str().unwrap();
    match cell["kind"].as_str().unwrap() {
        "numeric" => Expected::Number(value.parse().unwrap()),
        "logical" => Expected::Logical(value == "true"),
        "character" => Expected::Text(value.to_owned()),
        "datetime" => Expected::Millis(value.parse().unwrap()),
        other => panic!("a cell of kind {other}"),
    }
}

/// The class R guesses for a column a workbook holds of one kind.
fn class_of(ty: ColumnType, codes: bool) -> &'static str {
    match ty {
        ColumnType::Bool => "logical",
        ColumnType::Int | ColumnType::Float => "numeric",
        ColumnType::Category if codes => "numeric",
        ColumnType::Str | ColumnType::Category => "character",
        ColumnType::Date | ColumnType::DateTime => "POSIXct",
        ColumnType::Opaque(_) => unreachable!(),
    }
}

#[test]
fn r_reads_each_workbook_zeff_wrote_cell_by_cell() {
    let reference = r_reference();
    for (file, table, codes) in reference_files() {
        // The workbook R read is the frame as `save` writes it.
        let kept = std::fs::read(root().join("tests/reference/exports").join(file)).unwrap();
        assert!(
            xlsx_bytes(&table, codes).unwrap() == kept,
            "{file} is not what `save` writes now"
        );
        let described = &reference["files"][file];
        let departures = check(&table).unwrap();
        let rows = table.rows() - departures.empty_last_rows;
        assert_eq!(described["rows"].as_u64(), Some(rows as u64), "{file}");
        let names: Vec<&str> = described["names"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_str().unwrap())
            .collect();
        assert_eq!(names, table.names(), "{file}");
        let mut compared = names.len() + 1;
        for (name, column) in table.columns() {
            // A column of one kind is read as R's class for it. A column of no values is
            // read as logical, and one that mixes dates with text as character.
            let class = described["classes"][name].as_str().unwrap();
            let mixed = departures.as_text.iter().any(|(n, _)| n == name);
            let want = if rows == 0 {
                "logical"
            } else if mixed {
                "character"
            } else {
                class_of(column.ty(), codes)
            };
            assert_eq!(class, want, "{file}, the class of `{name}`");
            let cells = described["cells"][name].as_array().unwrap();
            assert_eq!(cells.len(), rows, "{file}, `{name}`");
            for (row, cell) in cells.iter().enumerate() {
                assert_eq!(
                    found(cell),
                    expected(&table, name, row, codes),
                    "{file}, `{name}`, row {}",
                    row + 1
                );
            }
            compared += cells.len() + 1;
        }
        zeff_validation::check("save", REFERENCE, file).agreed(
            "the cells R's readxl reads from an Excel workbook Zeff wrote: numbers, true and false, text, dates and datetimes to the millisecond, and the departures the note names",
            compared,
        );
    }
}

#[test]
fn the_note_names_what_the_workbook_holds_otherwise() {
    let files = reference_files();
    let said = |name: &str| {
        let (_, table, _) = files.iter().find(|(file, _, _)| *file == name).unwrap();
        zeff_data::excel::departures_said(table, &check(table).unwrap())
    };
    assert_eq!(
        said("sample.xlsx"),
        [
            "Excel keeps no time zone, so `at` is written as clock times in UTC",
            "1 infinite value in `x` is written as `#NUM!`, the error Excel shows for a number it cannot hold, which R reads as NA",
            "a workbook keeps no levels, and `.parquet` or `.arrow` keep every one",
        ]
    );
    assert_eq!(
        said("edges.xlsx"),
        [
            "Excel keeps no time zone, so `at` is written as clock times in UTC",
            "2 infinite values in `odd` are written as `#NUM!`, the error Excel shows for a number it cannot hold, which R reads as NA",
            "3 whole numbers in `big` are beyond 2^53 in size, which a cell holds only to the nearest number it can",
            "3 dates in `when` and `at` are before 1900 or after 9999, outside Excel's calendar, and are written as text",
            "the last row has no values, and a reader of Excel does not see a row without values",
        ]
    );
    assert!(said("empty.xlsx").is_empty());
    assert_eq!(
        said("described.xlsx").last().unwrap(),
        "a workbook keeps no variable labels, value labels, levels or panel declaration, and `.parquet` or `.arrow` keep every one"
    );
}
