//! Excel workbooks in `save` (Language Reference, section 6.1, "Saving"; release 0.11.0,
//! step 21).
//!
//! The kernel writes the workbook (`zeff_columns::workbook_write`). This module says in the
//! engine's words what a workbook cannot hold, and what it holds otherwise than the frame, and
//! keeps the tables the reference checks write.

use zeff_columns::workbook_write::{self, Departures, MAX_COLUMNS, MAX_ROWS, MAX_TEXT, Refusal};
use zeff_columns::{Column, ColumnType, Table};
use zeff_diagnostics::count;

/// The bytes of a table as an `.xlsx` workbook, as `save` writes one, the same on every machine.
pub fn xlsx_bytes(table: &Table, codes: bool) -> Result<Vec<u8>, String> {
    workbook_write::check(table).map_err(|refusal| format!("{refusal:?}"))?;
    workbook_write::write(table, codes).map_err(|e| e.to_string())
}

/// A refusal in words: the message, the label under the call, and the help.
pub fn refusal_words(refusal: &Refusal) -> (String, String, String) {
    match refusal {
        Refusal::Kind { column, kind } => (
            format!("`{column}` is a column of {kind} that a workbook cannot hold"),
            "a frame with an opaque column".to_owned(),
            format!(
                "`drop({column})` before saving, or save as `.parquet` or `.arrow`, which keep every type"
            ),
        ),
        Refusal::Rows(rows) => (
            format!(
                "the frame has {} rows and a sheet of Excel holds {} below its names",
                count(*rows as u64),
                count((MAX_ROWS - 1) as u64)
            ),
            "too many rows for a workbook".to_owned(),
            "save as `.parquet`, which R, Python and Stata read, or save a part of the rows with `where` or `head`".to_owned(),
        ),
        Refusal::Columns(columns) => (
            format!(
                "the frame has {} variables and a sheet of Excel holds {}",
                count(*columns as u64),
                count(MAX_COLUMNS as u64)
            ),
            "too many variables for a workbook".to_owned(),
            "save as `.parquet`, or `select` the variables wanted first".to_owned(),
        ),
        Refusal::Text {
            column,
            row,
            length,
        } => (
            match row {
                Some(row) => format!(
                    "row {} of `{column}` holds {} characters, more than the {} a cell of Excel holds",
                    count(*row as u64),
                    count(*length as u64),
                    count(MAX_TEXT as u64)
                ),
                None => format!(
                    "a name of {} characters is longer than the {} a cell of Excel holds",
                    count(*length as u64),
                    count(MAX_TEXT as u64)
                ),
            },
            "a text too long for a cell".to_owned(),
            "save as `.parquet` or `.csv`, which hold text of any length, or shorten the text with `substr`".to_owned(),
        ),
    }
}

/// Names in backticks, joined as a list is said: `a`, `a` and `b`, `a`, `b` and `c`.
fn names_said(names: &[&str]) -> String {
    let quoted: Vec<String> = names.iter().map(|n| format!("`{n}`")).collect();
    match quoted.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    }
}

/// How many values, said: `1 value`, `3 values`.
fn values(n: usize, one: &str, many: &str) -> String {
    match n {
        1 => format!("1 {one}"),
        n => format!("{} {many}", count(n as u64)),
    }
}

/// The sentences that follow "saved …" for a workbook: each thing it holds otherwise than the
/// frame, then what it does not keep at all.
pub fn departures_said(table: &Table, departures: &Departures) -> Vec<String> {
    let mut out = Vec::new();
    let total = |list: &[(String, usize)]| list.iter().map(|(_, n)| n).sum::<usize>();
    let columns = |list: &[(String, usize)]| {
        names_said(&list.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>())
    };
    if !departures.datetimes.is_empty() {
        let names: Vec<&str> = departures.datetimes.iter().map(String::as_str).collect();
        out.push(format!(
            "Excel keeps no time zone, so {} {} written as clock times in UTC",
            names_said(&names),
            if names.len() == 1 { "is" } else { "are" }
        ));
    }
    if !departures.not_finite.is_empty() {
        out.push(format!(
            "{} in {} {} written as `#NUM!`, the error Excel shows for a number it cannot hold, which R reads as NA",
            values(total(&departures.not_finite), "infinite value", "infinite values"),
            columns(&departures.not_finite),
            if total(&departures.not_finite) == 1 { "is" } else { "are" }
        ));
    }
    if !departures.inexact.is_empty() {
        out.push(format!(
            "{} in {} {} beyond 2^53 in size, which a cell holds only to the nearest number it can",
            values(total(&departures.inexact), "whole number", "whole numbers"),
            columns(&departures.inexact),
            if total(&departures.inexact) == 1 {
                "is"
            } else {
                "are"
            }
        ));
    }
    if !departures.as_text.is_empty() {
        out.push(format!(
            "{} in {} {} before 1900 or after 9999, outside Excel's calendar, and {} written as text",
            values(total(&departures.as_text), "date", "dates"),
            columns(&departures.as_text),
            if total(&departures.as_text) == 1 { "is" } else { "are" },
            if total(&departures.as_text) == 1 { "is" } else { "are" }
        ));
    }
    if departures.empty_last_rows > 0 {
        out.push(format!(
            "the last {} no values, and a reader of Excel does not see a row without values",
            match departures.empty_last_rows {
                1 => "row has".to_owned(),
                n => format!("{} rows have", count(n as u64)),
            }
        ));
    }
    let mut kept: Vec<&str> = Vec::new();
    let any = |test: &dyn Fn(&Column) -> bool| table.columns().any(|(_, c)| test(c));
    if any(&|c| c.metadata().get(zeff_columns::MetadataKey::Label).is_some()) {
        kept.push("variable labels");
    }
    if any(&|c| {
        c.metadata()
            .get(zeff_columns::MetadataKey::ValueLabels)
            .is_some()
    }) {
        kept.push("value labels");
    }
    if any(&|c| c.ty() == ColumnType::Category) {
        kept.push("levels");
    }
    if table.metadata().panel.is_some() {
        kept.push("panel declaration");
    }
    if !kept.is_empty() {
        let said = match kept.split_last() {
            Some((last, [])) => (*last).to_owned(),
            Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
            None => String::new(),
        };
        out.push(format!(
            "a workbook keeps no {said}, and `.parquet` or `.arrow` keep every one"
        ));
    }
    out
}

/// The table of values a workbook holds otherwise than the frame, for the reference checks:
/// dates on both sides of Excel's calendar and of 1 March 1900, datetimes to the microsecond,
/// whole numbers past 2^53, the numbers a cell cannot hold, text with characters XML cannot
/// hold and the longest text a cell holds, and a last row without values.
/// `tests/reference/exports/edges.xlsx` is this table as `save` writes it.
pub fn edges() -> Table {
    let day = |y, m, d| zeff_dates::days_from_civil(y, m, d).expect("a valid day");
    let at = |y, m, d, micros: i64| zeff_dates::micros_of_days(day(y, m, d)) + micros;
    let hour = 3_600_000_000;
    let long = "x".repeat(MAX_TEXT);
    Table::new(vec![
        (
            "when".to_owned(),
            Column::dates([
                Some(day(1899, 12, 31)),
                Some(day(1900, 1, 1)),
                Some(day(1900, 2, 28)),
                Some(day(1900, 3, 1)),
                Some(day(9999, 12, 31)),
                Some(day(1, 1, 1)),
                Some(day(2023, 3, 15)),
                None,
            ]),
        ),
        (
            "at".to_owned(),
            Column::datetimes([
                Some(at(1900, 1, 1, 12 * hour)),
                Some(at(2023, 3, 15, 10_666_667_000)),
                Some(at(1899, 6, 1, 0)),
                Some(at(2024, 1, 1, 1)),
                Some(at(1969, 12, 31, 24 * hour - 1)),
                Some(at(9999, 12, 31, 23 * hour + 999)),
                None,
                None,
            ]),
        ),
        (
            "big".to_owned(),
            Column::ints([
                Some(1 << 53),
                Some((1 << 53) + 1),
                Some(-(1 << 53) - 1),
                Some(i64::MAX),
                Some(0),
                Some(-1),
                Some(123_456_789_012),
                None,
            ]),
        ),
        (
            "odd".to_owned(),
            Column::floats([
                Some(-1.5),
                Some(f64::NEG_INFINITY),
                Some(f64::INFINITY),
                Some(5e-324),
                Some(f64::MAX),
                Some(-0.0),
                Some(1.0 / 3.0),
                None,
            ])
            .0,
        ),
        (
            "text".to_owned(),
            Column::strs([
                Some("bell\u{7}and\u{1}start"),
                Some("_x0041_ stays as written"),
                Some("<tag> & \"quotes\" 'single'"),
                Some(long.as_str()),
                Some(""),
                Some("\ttab first and two\nlines "),
                Some("emoji 😀 and ü"),
                None,
            ]),
        ),
    ])
    .expect("the edge table builds")
}

/// The workbooks the reference checks read, kept in `tests/reference/exports/`: the name, the
/// table and whether a category is written as its codes. The sample frame of `save` twice,
/// with its labels and with its codes; the edge table; a frame of two columns and no rows; and
/// the sample frame with the metadata only an Arrow file keeps, which the workbook drops.
pub fn reference_files() -> Vec<(&'static str, Table, bool)> {
    let sample = crate::save::sample();
    let empty = Table::new(vec![
        ("id".to_owned(), Column::ints([])),
        ("name".to_owned(), Column::strs::<&str>([])),
    ])
    .expect("the empty table builds");
    let described = crate::arrow::sample();
    let computable: Vec<usize> = described
        .columns()
        .enumerate()
        .filter(|(_, (_, c))| !matches!(c.ty(), ColumnType::Opaque(_)))
        .map(|(at, _)| at)
        .collect();
    let described = described.select(&computable);
    vec![
        ("sample.xlsx", sample.clone(), false),
        ("sample_codes.xlsx", sample, true),
        ("edges.xlsx", edges(), false),
        ("empty.xlsx", empty, false),
        ("described.xlsx", described, false),
    ]
}
