//! What Zeff reads from Excel workbooks, held to what R's `readxl` reads from the same files
//! (testing handbook, section 1.1, "Storage round trips"; Language Reference, section 6.1;
//! release 0.11.0, step 21b).
//!
//! `tests/reference/r/excel_read.R` reads each case, a workbook with a sheet, a range, a header
//! and missing-value texts, cell by cell, and writes every cell's kind and value. This file
//! reads each case with the reader of `import` and compares cell by cell: a number to the same
//! number, true and false, text as it is, a date or a datetime to the millisecond. Where the
//! two read a column differently by design, the case and the column are named below with the
//! reason, and the cells are still compared value by value.
//!
//! The OpenDocument spreadsheet is held to `tests/reference/r/ods_read.R`, which reads the
//! sheet's own XML with `xml2` (and checks itself against `readODS` wherever that is
//! installed), and to what Zeff reads from its twin, a workbook of the same values that R reads.

use serde_json::Value as Json;
use zeff_columns::workbook::Sheet;
use zeff_columns::{ColumnType, Table, Value as Cell};
use zeff_data::reader::{FileRead, Place, ReadOptions, Reader, WorkbookOptions};
use zeff_data::workbook::{ExcelFile, OdsFile};
use zeff_diagnostics::Span;
use zeff_testkit::root;

/// The reference file of this file, as the validation record names it.
const REFERENCE: &str = "r/excel_read.json";

/// The day R's `readxl` puts a time of day on, 31 December 1899, in milliseconds since 1970.
const TIME_DAY: i64 = -25_568 * 86_400_000;

fn r_reference() -> Json {
    let path = root().join("tests/reference/r/excel_read.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

fn workbook(name: &str) -> Vec<u8> {
    let path = root().join("tests/reference/r/workbooks").join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// A file read as `import` reads it, with the options of a case.
fn read(name: &str, case: &Json) -> FileRead {
    let mut options = ReadOptions::default();
    options.text.header = case["header"].as_bool().unwrap_or(true);
    if let Some(na) = case["na"].as_array() {
        options.text.na_values = na.iter().map(|v| v.as_str().unwrap().to_owned()).collect();
    }
    options.workbook = WorkbookOptions {
        sheet: match &case["sheet"] {
            Json::String(name) => Some(Sheet::Name(name.clone())),
            Json::Number(n) => Some(Sheet::Number(n.as_u64().unwrap() as usize)),
            _ => None,
        },
        range: case["range"].as_str().map(str::to_owned),
        ..WorkbookOptions::default()
    };
    let place = Place {
        path: name,
        span: Span { start: 0, end: 0 },
        file: "",
    };
    let reader: &dyn Reader = if name.ends_with(".ods") {
        &OdsFile
    } else {
        &ExcelFile
    };
    reader
        .read(&workbook(name), &options, &place)
        .unwrap_or_else(|d| panic!("{name}: {}", d.message))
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

/// The milliseconds of a date or datetime Zeff wrote as text in a column of mixed cells.
fn millis_of_text(text: &str) -> Option<i64> {
    if let Some(days) = zeff_dates::parse_iso_date(text) {
        return Some(i64::from(days) * 86_400_000);
    }
    zeff_dates::parse_iso_datetime(text).map(|p| millis(p.micros))
}

/// Whether Zeff's cell holds what R found in it.
fn agrees(r: &Json, zeff: &Cell<'_>) -> bool {
    if r.is_null() {
        return matches!(zeff, Cell::Na);
    }
    let value = r["value"].as_str().unwrap();
    match (r["kind"].as_str().unwrap(), zeff) {
        ("numeric", Cell::Int(i)) => value.parse::<f64>().unwrap() == *i as f64,
        ("numeric", Cell::Float(x)) => value.parse::<f64>().unwrap() == *x,
        ("numeric", Cell::Str(text)) => {
            text.parse::<f64>().ok() == Some(value.parse::<f64>().unwrap())
        }
        ("logical", Cell::Bool(b)) => value == if *b { "true" } else { "false" },
        ("logical", Cell::Str(text)) => *text == if value == "true" { "TRUE" } else { "FALSE" },
        ("character", Cell::Str(text)) => visible(text) == value,
        ("datetime", other) => {
            let ms: i64 = value.parse().unwrap();
            match other {
                Cell::Date(days) => i64::from(*days) * 86_400_000 == ms,
                Cell::DateTime(micros) => millis(*micros) == ms,
                // A time of day, which R puts on 31 December 1899.
                Cell::Str(text) if text.len() == 8 && text.as_bytes()[2] == b':' => {
                    let part = |at: usize| text[at..at + 2].parse::<i64>().unwrap();
                    let seconds = part(0) * 3600 + part(3) * 60 + part(6);
                    ms - TIME_DAY == seconds * 1000
                }
                Cell::Str(text) => millis_of_text(text) == Some(ms),
                _ => false,
            }
        }
        _ => false,
    }
}

/// The columns where Zeff's type is not the one R's class names, by the case's position in
/// the reference file and the column's position, with the reason.
const DEPARTURES: &[(usize, usize, &str)] = &[
    // `readxl` reads a column of nothing but missing cells as logical. Zeff reads it as Str,
    // as its CSV reader reads a column of empty cells.
    (0, 4, "a column of empty cells"),
    (1, 4, "a column of empty cells"),
    (5, 2, "a column of formulas with no value saved"),
    (6, 4, "a column of empty cells"),
    // Given `na`, `readxl` reads the column of numbers, text, true, false and a date as
    // numbers: true is 1 and the date its serial number. Zeff keeps text, and turns nothing
    // into a number that the cell does not hold as one.
    (1, 7, "numbers, true and false, and a date"),
    // `readxl` reads a time of day as a datetime on 31 December 1899. Zeff reads it as text,
    // `10:30:00`, as a frame has no type for a time of day.
    (5, 3, "times of day"),
];

/// The cells where Zeff's value is not R's: the case's position in the reference file, the
/// column's name, the row counted from 0, what R reads there, and the reason. Zeff reads
/// each of them as NA.
const CELL_DEPARTURES: &[(usize, &str, usize, &str, &str)] = &[
    // The number of 31 December 9999 in the calendar that counts from 1900, in a workbook
    // that counts from 1904, where it is 1 January 10004. `readxl` reads that moment, in
    // milliseconds. Excel shows the cell as no date, and the calendar of the language ends
    // with the year 9999 (Language Reference, section 3.8), so Zeff reads NA and a note
    // counts the cell (release 0.11.0, step 66; open decision #453).
    (
        6,
        "day",
        5,
        "253528531200000",
        "a day past 31 December 9999",
    ),
];

/// Whether Zeff's type is the one R's class names.
fn same_class(class: &str, ty: ColumnType, cells: &[Json]) -> bool {
    match class {
        "numeric" => matches!(ty, ColumnType::Int | ColumnType::Float),
        "logical" => ty == ColumnType::Bool,
        "character" => ty == ColumnType::Str,
        "POSIXct" => matches!(ty, ColumnType::Date | ColumnType::DateTime),
        _ => panic!("no class {class} ({} cells)", cells.len()),
    }
}

#[test]
fn zeff_reads_each_case_as_r_reads_it_cell_by_cell() {
    let reference = r_reference();
    let cases = reference["cases"].as_array().unwrap();
    let mut compared_by_file: Vec<(String, usize)> = Vec::new();
    for (at, case) in cases.iter().enumerate() {
        let file = case["case"]["file"].as_str().unwrap();
        let read = read(file, &case["case"]);
        let table = &read.table;
        let names: Vec<&str> = case["names"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_str().unwrap())
            .collect();
        let classes = case["classes"].as_array().unwrap();
        let cells = case["cells"].as_array().unwrap();
        let rows = case["rows"].as_u64().unwrap() as usize;
        assert_eq!(table.n_cols(), names.len(), "case {at}, {file}: columns");
        assert_eq!(table.rows(), rows, "case {at}, {file}: rows");
        let mut compared = 2;
        for (j, ((name, column), class)) in table.columns().zip(classes).enumerate() {
            // An empty name in the workbook is named by its position, as `header: false` names.
            let expected = if names[j].is_empty() {
                format!("v{}", j + 1)
            } else {
                names[j].to_owned()
            };
            assert_eq!(
                *name,
                expected,
                "case {at}, {file}: name of column {}",
                j + 1
            );
            let class = class.as_str().unwrap();
            let column_cells = cells[j].as_array().unwrap();
            let departure = DEPARTURES.iter().find(|(c, k, _)| *c == at && *k == j);
            match departure {
                Some((_, _, why)) => assert!(
                    !same_class(class, column.ty(), column_cells),
                    "case {at}, {file}, `{name}`: listed as a departure ({why}), but R's {class} is Zeff's {}",
                    column.ty().name()
                ),
                None => assert!(
                    same_class(class, column.ty(), column_cells),
                    "case {at}, {file}, `{name}`: R reads {class}, Zeff {}",
                    column.ty().name()
                ),
            }
            // The cells listed as departures are not counted among those that agree.
            let mut apart = 0;
            for (row, r) in column_cells.iter().enumerate() {
                let zeff = column.get(row).unwrap();
                let departure = CELL_DEPARTURES
                    .iter()
                    .find(|(c, n, k, _, _)| *c == at && *n == *name && *k == row);
                if let Some((_, _, _, in_r, why)) = departure {
                    assert_eq!(
                        (r["value"].as_str(), &zeff),
                        (Some(*in_r), &Cell::Na),
                        "case {at}, {file}, `{name}`, row {}: listed as a departure ({why})",
                        row + 1
                    );
                    apart += 1;
                    continue;
                }
                assert!(
                    agrees(r, &zeff),
                    "case {at}, {file}, `{name}`, row {}: R {r}, Zeff {zeff:?}",
                    row + 1
                );
            }
            compared += column_cells.len() + 1 - apart;
        }
        match compared_by_file.iter_mut().find(|(f, _)| f == file) {
            Some((_, n)) => *n += compared,
            None => compared_by_file.push((file.to_owned(), compared)),
        }
    }
    for (file, compared) in compared_by_file {
        zeff_validation::check("import", REFERENCE, &file).agreed(
            "the names, types and cells R's readxl reads from a workbook, with a sheet, a range, a header and missing-value texts: numbers, true and false, text, dates and datetimes to the millisecond, and the departures this test names",
            compared,
        );
    }
}

#[test]
fn the_sheets_are_those_r_lists() {
    let reference = r_reference();
    for (file, sheets) in reference["sheets"].as_object().unwrap() {
        let r: Vec<&str> = sheets
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap())
            .collect();
        let read = read(file, &Json::Null);
        let note = read.note.clone();
        let count = r.len();
        let first = format!("`{}`", r[0]);
        assert!(note.contains(&first), "{file}: {note}");
        if count > 1 {
            assert!(note.contains(&format!("1 of {count}")), "{file}: {note}");
            // The last sheet by its number, and by its name.
            for asked in [
                serde_json::json!({ "sheet": count }),
                serde_json::json!({ "sheet": r[count - 1] }),
            ] {
                let note = read_note(file, &asked);
                assert!(
                    note.contains(&format!("`{}`, {count} of {count}", r[count - 1])),
                    "{file}: {note}"
                );
            }
        } else {
            assert!(note.contains("its one sheet"), "{file}: {note}");
        }
    }
}

fn read_note(file: &str, case: &Json) -> String {
    read(file, case).note
}

fn messages(read: &FileRead) -> Vec<String> {
    read.messages.iter().map(|m| m.message.clone()).collect()
}

#[test]
fn the_notes_say_what_the_cells_held() {
    let extras = read("made.xlsx", &serde_json::json!({ "sheet": "extras" }));
    assert_eq!(
        messages(&extras),
        [
            "`clock` read as Str, as text such as `09:30:00`. Its cells hold times of day, and a frame has no type for a time of day",
            "3 formulas are read as the values the spreadsheet saved with them. 3 have no value saved and are read as NA. Open the file in the spreadsheet and save it again to keep their values",
            "1 merged area (B2:B3) read as the value of its first cell, the other cells NA",
        ]
    );
    let cached = read("cached.xlsx", &Json::Null);
    assert_eq!(
        messages(&cached),
        [
            "2 values of err read as NA from cells holding an error of the spreadsheet, such as `#N/A` or `#DIV/0!`",
            "4 formulas are read as the values the spreadsheet saved with them. 1 has no value saved and is read as NA. Open the file in the spreadsheet and save it again to keep its value",
        ]
    );
    let kinds = read("made.xlsx", &serde_json::json!({ "na": ["-99", "n/a"] }));
    assert_eq!(
        messages(&kinds),
        [
            "`mixed` is read as Str, as its cells hold values of more than one kind, such as numbers and text. Declare a type with `types:` to read it otherwise",
            "1 value of whole read as NA from na_values \"-99\", \"n/a\"",
            "1 value of text read as NA from na_values \"-99\", \"n/a\"",
            "2 values of mixed read as NA from na_values \"-99\", \"n/a\"",
        ]
    );
    let in_1904 = read("made_1904.xlsx", &Json::Null);
    assert!(
        in_1904.note.contains("its dates counted from 1904"),
        "{}",
        in_1904.note
    );
}

/// A length of time as the format writes it, `PT36H` or `PT9H30M15S`, as Zeff prints a
/// Duration: days apart, and seconds only when there are some.
fn printed_duration(iso: &str) -> String {
    let mut seconds = 0_i64;
    let mut number = String::new();
    for c in iso.trim_start_matches("PT").chars() {
        match c {
            'H' => seconds += number.parse::<i64>().unwrap() * 3600,
            'M' => seconds += number.parse::<i64>().unwrap() * 60,
            'S' => seconds += number.parse::<i64>().unwrap(),
            digit => {
                number.push(digit);
                continue;
            }
        }
        number.clear();
    }
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    let clock = if rest % 60 == 0 {
        format!("{:02}:{:02}", rest / 3600, rest / 60 % 60)
    } else {
        format!("{:02}:{:02}:{:02}", rest / 3600, rest / 60 % 60, rest % 60)
    };
    if days > 0 {
        format!("{days}d {clock}")
    } else {
        clock
    }
}

/// Whether Zeff's cell holds what the spreadsheet's XML holds, as R read it.
fn agrees_with_the_xml(r: &Json, zeff: &Cell<'_>) -> bool {
    if r.is_null() {
        return matches!(zeff, Cell::Na);
    }
    let value = r["value"].as_str().unwrap();
    match (r["kind"].as_str().unwrap(), zeff) {
        ("float", Cell::Int(i)) => value.parse::<f64>().unwrap() == *i as f64,
        ("float", Cell::Float(x)) => value.parse::<f64>().unwrap() == *x,
        ("boolean", Cell::Bool(b)) => value == if *b { "true" } else { "false" },
        ("string", Cell::Str(text)) => *text == value,
        ("date", Cell::Date(days)) => zeff_dates::parse_iso_date(value) == Some(*days),
        ("date", Cell::DateTime(micros)) => {
            zeff_dates::parse_iso_datetime(value).map(|p| p.micros) == Some(*micros)
        }
        ("time", Cell::Opaque(text)) => *text == printed_duration(value),
        _ => false,
    }
}

/// The OpenDocument spreadsheet reads to the cells its XML holds, as R reads them, and as its
/// twin, the workbook of the same values that R reads above.
#[test]
fn the_opendocument_spreadsheet_reads_as_its_xml_and_its_twin() {
    let path = root().join("tests/reference/r/ods_read.json");
    let r: Json = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let ods = read("book.ods", &Json::Null);
    let sheets: Vec<&str> = r["sheets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap())
        .collect();
    assert_eq!(sheets, ["Sheet1", "Notes"]);
    let names: Vec<&str> = r["names"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap())
        .collect();
    assert_eq!(
        ods.table
            .columns()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        names
    );
    let rows = r["rows"].as_u64().unwrap() as usize;
    assert_eq!(ods.table.rows(), rows);
    let mut cells = 0;
    for ((name, column), expected) in ods.table.columns().zip(r["cells"].as_array().unwrap()) {
        for (row, cell) in expected.as_array().unwrap().iter().enumerate() {
            let zeff = column.get(row).unwrap();
            assert!(
                agrees_with_the_xml(cell, &zeff),
                "`{name}`, row {}: R {cell}, Zeff {zeff:?}",
                row + 1
            );
            cells += 1;
        }
    }
    zeff_validation::check("import", "r/ods_read.json", "book.ods").agreed(
        "an OpenDocument spreadsheet read cell by cell to what its XML holds: numbers, true and false, text, dates, datetimes, lengths of time and a merged area",
        2 + cells,
    );

    let twin = read("ods_twin.xlsx", &Json::Null);
    assert!(ods.note.starts_with("book.ods read as OpenDocument: 3 rows × 7 variables from sheet `Sheet1`, 1 of 2, cells A1:G4"), "{}", ods.note);
    let span = ods.table.column("span").unwrap();
    assert_eq!(span.ty().name(), "Duration");
    assert_eq!(
        (0..3).map(|r| span.get(r).unwrap()).collect::<Vec<_>>(),
        [
            Cell::Opaque("09:30:15".to_owned()),
            Cell::Opaque("1d 12:00".to_owned()),
            Cell::Na
        ]
    );
    let without_span: Table = ods.table.select(&[0, 1, 2, 3, 4, 5]);
    for ((name, a), (_, b)) in without_span.columns().zip(twin.table.columns()) {
        assert_eq!(a.ty(), b.ty(), "`{name}`");
        for row in 0..3 {
            assert_eq!(a.get(row), b.get(row), "`{name}`, row {}", row + 1);
        }
    }
    zeff_validation::check("import", "r/excel_read.json", "book.ods").agreed(
        "an OpenDocument spreadsheet read as the Excel workbook of the same values, which R reads",
        6 * 3,
    );
}

/// A value as a workbook can hold it, for the round trip below.
#[derive(Debug, PartialEq)]
enum Held {
    Missing,
    Number(f64),
    Logical(bool),
    Text(String),
    Millis(i64),
}

/// What a workbook `save` wrote holds for a value of the frame: the departures the note of
/// `save` names, and nothing else.
fn held(value: &Cell<'_>, code: Option<i32>) -> Held {
    let in_calendar = |days: i32| (-25_567..=2_932_896).contains(&days);
    match value {
        Cell::Na => Held::Missing,
        Cell::Bool(b) => Held::Logical(*b),
        Cell::Int(i) => Held::Number(*i as f64),
        Cell::Float(x) if x.is_finite() => Held::Number(*x),
        Cell::Float(_) => Held::Missing,
        Cell::Str("") => Held::Missing,
        Cell::Str(text) => Held::Text((*text).to_owned()),
        Cell::Category(_) if code.is_some() => Held::Number(f64::from(code.unwrap() + 1)),
        Cell::Category(label) => Held::Text((*label).to_owned()),
        Cell::Date(d) if in_calendar(*d) => Held::Millis(i64::from(*d) * 86_400_000),
        Cell::Date(d) => Held::Text(zeff_dates::format_iso_date(*d)),
        Cell::DateTime(t) if in_calendar(zeff_dates::days_of_micros(*t)) => {
            Held::Millis(millis(*t))
        }
        Cell::DateTime(t) => Held::Text(zeff_dates::format_iso_datetime(*t)),
        Cell::Opaque(text) => Held::Text(text.clone()),
    }
}

/// Whether the value read back is the value held: the same, or in a column of mixed cells the
/// same as text.
fn read_back_as(held: &Held, read: &Cell<'_>) -> bool {
    match (held, read) {
        (Held::Missing, Cell::Na) => true,
        (Held::Number(x), Cell::Int(i)) => *x == *i as f64,
        (Held::Number(x), Cell::Float(y)) => x == y,
        (Held::Number(x), Cell::Str(text)) => text.parse::<f64>().ok() == Some(*x),
        (Held::Logical(b), Cell::Bool(c)) => b == c,
        (Held::Logical(b), Cell::Str(text)) => *text == if *b { "TRUE" } else { "FALSE" },
        (Held::Text(a), Cell::Str(b)) => a == b,
        (Held::Millis(ms), Cell::Date(d)) => i64::from(*d) * 86_400_000 == *ms,
        (Held::Millis(ms), Cell::DateTime(t)) => millis(*t) == *ms,
        (Held::Millis(ms), Cell::Str(text)) => millis_of_text(text) == Some(*ms),
        _ => false,
    }
}

/// Each workbook `save` wrote for the reference reads back as the frame it was written from,
/// value by value, with the departures the note of `save` names.
#[test]
fn a_workbook_save_wrote_reads_back_as_its_frame() {
    let mut compared = 0;
    for (name, table, codes) in zeff_data::excel::reference_files() {
        let path = root().join("tests/reference/exports").join(name);
        let bytes = std::fs::read(&path).unwrap();
        let place = Place {
            path: name,
            span: Span { start: 0, end: 0 },
            file: "",
        };
        let read = ExcelFile
            .read(&bytes, &ReadOptions::default(), &place)
            .unwrap_or_else(|d| panic!("{name}: {}", d.message));
        let names: Vec<&str> = read.table.names().iter().map(String::as_str).collect();
        let written: Vec<&str> = table.names().iter().map(String::as_str).collect();
        assert_eq!(names, written, "{name}");
        // A last row with no value is not seen in the workbook.
        let rows = read.table.rows();
        assert!(rows <= table.rows(), "{name}");
        for (column_name, column) in table.columns() {
            let back = read.table.column(column_name).unwrap();
            let codes_of: Option<Vec<Option<i32>>> = (codes && column.ty() == ColumnType::Category)
                .then(|| column.as_codes().unwrap().collect());
            for row in 0..table.rows() {
                let code = codes_of.as_ref().and_then(|c| c[row]);
                let expected = held(&column.get(row).unwrap(), code);
                if row >= rows {
                    assert_eq!(
                        expected,
                        Held::Missing,
                        "{name}, `{column_name}`, row {}",
                        row + 1
                    );
                    continue;
                }
                let got = back.get(row).unwrap();
                assert!(
                    read_back_as(&expected, &got),
                    "{name}, `{column_name}`, row {}: written {expected:?}, read {got:?}",
                    row + 1
                );
                compared += 1;
            }
        }
    }
    // The workbooks are those R read at step 21 (`excel_save.R`), so the record has them there.
    assert_eq!(compared, 203);
}
