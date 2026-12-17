//! A table written as an Excel workbook, `.xlsx` (Language Reference, section 6.1, "Saving";
//! release 0.11.0, step 21).
//!
//! One sheet, `Sheet1`, with the names in its first row and one row per row of the table.
//! Numbers, text, true and false are cells of their kind. Dates and datetimes are Excel's
//! serial numbers in the 1900 system, with a format that shows them as dates. A category is
//! written as its label, or with `codes` as its position among the levels. Every part of the
//! workbook and every setting is fixed here, so that the same table gives the same bytes on
//! every machine: the parts in one order, text shared in the order it is first met, the zip
//! archive of the workspace's own crate with its fixed date.
//!
//! [`check`] says what the workbook cannot hold before anything is written, and what it holds
//! otherwise than the frame does. [`write`] gives the bytes. Nothing here writes a file.

use crate::column::{Column, ColumnType, Value};
use crate::ipc::IpcError;
use crate::readers;
use crate::table::Table;
use std::collections::HashMap;
use std::fmt::Write;

/// The rows of a sheet, the names' row among them.
pub const MAX_ROWS: usize = 1_048_576;
/// The columns of a sheet.
pub const MAX_COLUMNS: usize = 16_384;
/// The characters of a cell's text.
pub const MAX_TEXT: usize = 32_767;
/// The name of the one sheet.
pub const SHEET: &str = "Sheet1";

/// The largest whole number a cell holds exactly, 2^53: a cell holds a number of 64 bits.
const EXACT: i64 = 1 << 53;
/// The serial of 1900-01-01, the first day of Excel's 1900 system, and of 9999-12-31, the last.
const FIRST_DAY: i32 = -25_567;
const LAST_DAY: i32 = 2_932_896;
/// Excel counts 29 February 1900, a day that never was, so its serials from 1 March 1900 are
/// the days since 30 December 1899, and those before are the days since 31 December 1899.
const MARCH_1900: i32 = -25_508;
const SERIAL_OF_EPOCH: i32 = 25_569;
const MICROS_PER_DAY: i64 = 86_400_000_000;

/// Why a workbook cannot hold a table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// A column of a kind a cell cannot hold: a list, a record, bytes, a geometry and the
    /// other opaque kinds.
    Kind { column: String, kind: &'static str },
    /// More rows than a sheet holds below its names.
    Rows(usize),
    /// More columns than a sheet holds.
    Columns(usize),
    /// A text longer than a cell holds: the column, the row (from 1) and its length in
    /// characters. A name is reported with no row.
    Text {
        column: String,
        row: Option<usize>,
        length: usize,
    },
}

/// What the workbook holds otherwise than the frame, by column, in the order of the columns.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Departures {
    /// Infinite values, written as `#NUM!`, the error Excel shows for a number it cannot hold.
    /// A frame holds no NaN (section 4.1).
    pub not_finite: Vec<(String, usize)>,
    /// Whole numbers beyond 2^53 in size, written as the nearest number a cell holds.
    pub inexact: Vec<(String, usize)>,
    /// Dates and datetimes before 1900 or after 9999, which Excel cannot hold, written as text.
    pub as_text: Vec<(String, usize)>,
    /// The columns of datetimes, written as clock times in UTC: Excel keeps no time zone.
    pub datetimes: Vec<String>,
    /// The rows at the end in which every value is missing. A sheet holds no empty row, so a
    /// reader of the workbook does not find them.
    pub empty_last_rows: usize,
}

/// Whether a workbook can hold the table, and what it holds otherwise.
pub fn check(table: &Table) -> Result<Departures, Refusal> {
    if table.n_cols() > MAX_COLUMNS {
        return Err(Refusal::Columns(table.n_cols()));
    }
    if table.rows() > MAX_ROWS - 1 {
        return Err(Refusal::Rows(table.rows()));
    }
    let mut out = Departures::default();
    for (name, column) in table.columns() {
        if let ColumnType::Opaque(kind) = column.ty() {
            return Err(Refusal::Kind {
                column: name.clone(),
                kind: kind.name(),
            });
        }
        let length = name.chars().count();
        if length > MAX_TEXT {
            return Err(Refusal::Text {
                column: name.clone(),
                row: None,
                length,
            });
        }
    }
    for (name, column) in table.columns() {
        let mut not_finite = 0;
        let mut inexact = 0;
        let mut as_text = 0;
        for row in 0..column.len() {
            match column.get(row) {
                Some(Value::Float(x)) if !x.is_finite() => not_finite += 1,
                Some(Value::Int(i)) if !(-EXACT..=EXACT).contains(&i) => inexact += 1,
                Some(Value::Date(d)) if serial_day(d).is_none() => as_text += 1,
                Some(Value::DateTime(t)) if serial_day(zeff_dates::days_of_micros(t)).is_none() => {
                    as_text += 1;
                }
                Some(Value::Str(text) | Value::Category(text)) => {
                    let length = text.chars().count();
                    if length > MAX_TEXT {
                        return Err(Refusal::Text {
                            column: name.clone(),
                            row: Some(row + 1),
                            length,
                        });
                    }
                }
                _ => {}
            }
        }
        for (list, n) in [
            (&mut out.not_finite, not_finite),
            (&mut out.inexact, inexact),
            (&mut out.as_text, as_text),
        ] {
            if n > 0 {
                list.push((name.clone(), n));
            }
        }
        if column.ty() == ColumnType::DateTime {
            out.datetimes.push(name.clone());
        }
    }
    if table.n_cols() > 0 {
        let columns: Vec<&Column> = table.columns().map(|(_, c)| c).collect();
        out.empty_last_rows = (0..table.rows())
            .rev()
            .take_while(|&row| {
                columns
                    .iter()
                    .all(|c| matches!(c.get(row), Some(Value::Na)))
            })
            .count();
    }
    Ok(out)
}

/// The serial of a day in Excel's 1900 system, `None` before 1900 or after 9999.
fn serial_day(days: i32) -> Option<i32> {
    if !(FIRST_DAY..=LAST_DAY).contains(&days) {
        return None;
    }
    Some(if days >= MARCH_1900 {
        days + SERIAL_OF_EPOCH
    } else {
        days + SERIAL_OF_EPOCH - 1
    })
}

/// The table as an `.xlsx` workbook, categories as their labels or, with `codes`, as their
/// positions among the levels from 1. A table [`check`] refuses is refused here too. The engine
/// built for the browser asks the readers' file of the build for the workbook.
pub fn write(table: &Table, codes: bool) -> Result<Vec<u8>, IpcError> {
    if cfg!(feature = "readers-apart") {
        return readers::workbook_write(table, codes);
    }
    write_here(table, codes)
}

/// [`write`] by the writer of this file: what the native engine and the readers' file run.
pub(crate) fn write_here(table: &Table, codes: bool) -> Result<Vec<u8>, IpcError> {
    if let Err(refusal) = check(table) {
        return Err(IpcError::Malformed(format!(
            "a table the workbook cannot hold was not checked first ({refusal:?})"
        )));
    }
    table.compact();
    let mut shared = Shared::default();
    let sheet = sheet_xml(table, codes, &mut shared);
    let strings = shared.xml();
    let parts: [(&str, &[u8]); 7] = [
        ("[Content_Types].xml", CONTENT_TYPES.as_bytes()),
        ("_rels/.rels", ROOT_RELATIONS.as_bytes()),
        ("xl/workbook.xml", WORKBOOK.as_bytes()),
        ("xl/_rels/workbook.xml.rels", WORKBOOK_RELATIONS.as_bytes()),
        ("xl/styles.xml", STYLES.as_bytes()),
        ("xl/sharedStrings.xml", strings.as_bytes()),
        ("xl/worksheets/sheet1.xml", sheet.as_bytes()),
    ];
    zip::pack::archive(&parts).map_err(|error| IpcError::Malformed(error.to_string()))
}

const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const DOCUMENT_RELATIONS: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

const CONTENT_TYPES: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
    "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">",
    "<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>",
    "<Default Extension=\"xml\" ContentType=\"application/xml\"/>",
    "<Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/>",
    "<Override PartName=\"/xl/worksheets/sheet1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>",
    "<Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/>",
    "<Override PartName=\"/xl/sharedStrings.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml\"/>",
    "</Types>"
);

const ROOT_RELATIONS: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
    "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
    "<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/>",
    "</Relationships>"
);

const WORKBOOK: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
    "<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" ",
    "xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">",
    "<workbookPr date1904=\"false\"/>",
    "<sheets><sheet name=\"Sheet1\" sheetId=\"1\" r:id=\"rId1\"/></sheets>",
    "</workbook>"
);

const WORKBOOK_RELATIONS: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
    "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
    "<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet1.xml\"/>",
    "<Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>",
    "<Relationship Id=\"rId3\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/sharedStrings\" Target=\"sharedStrings.xml\"/>",
    "</Relationships>"
);

/// The cell styles, by position: 0 plain, 1 the names' row in bold, 2 a date, 3 a datetime.
/// Both formats are written in ISO order, so that a date reads the same in every country.
const STYLES: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
    "<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">",
    "<numFmts count=\"2\">",
    "<numFmt numFmtId=\"164\" formatCode=\"yyyy\\-mm\\-dd\"/>",
    "<numFmt numFmtId=\"165\" formatCode=\"yyyy\\-mm\\-dd\\ hh:mm:ss\"/>",
    "</numFmts>",
    "<fonts count=\"2\">",
    "<font><sz val=\"11\"/><name val=\"Calibri\"/><family val=\"2\"/></font>",
    "<font><b/><sz val=\"11\"/><name val=\"Calibri\"/><family val=\"2\"/></font>",
    "</fonts>",
    "<fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill>",
    "<fill><patternFill patternType=\"gray125\"/></fill></fills>",
    "<borders count=\"1\"><border><left/><right/><top/><bottom/><diagonal/></border></borders>",
    "<cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs>",
    "<cellXfs count=\"4\">",
    "<xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/>",
    "<xf numFmtId=\"0\" fontId=\"1\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyFont=\"1\"/>",
    "<xf numFmtId=\"164\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyNumberFormat=\"1\"/>",
    "<xf numFmtId=\"165\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyNumberFormat=\"1\"/>",
    "</cellXfs>",
    "<cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles>",
    "</styleSheet>"
);

const BOLD: u8 = 1;
const DATE: u8 = 2;
const DATETIME: u8 = 3;

/// The texts of the workbook, each once, numbered in the order they are first met.
#[derive(Default)]
struct Shared {
    index: HashMap<String, usize>,
    texts: Vec<String>,
    uses: usize,
}

impl Shared {
    fn number(&mut self, text: &str) -> usize {
        self.uses += 1;
        if let Some(&n) = self.index.get(text) {
            return n;
        }
        let n = self.texts.len();
        self.index.insert(text.to_owned(), n);
        self.texts.push(text.to_owned());
        n
    }

    fn xml(&self) -> String {
        let mut out = String::from(HEAD);
        let _ = write!(
            out,
            "<sst xmlns=\"{MAIN}\" count=\"{}\" uniqueCount=\"{}\">",
            self.uses,
            self.texts.len()
        );
        for text in &self.texts {
            // Blanks at either end, and line breaks, are kept only where XML is told to.
            let keep = text.starts_with(char::is_whitespace)
                || text.ends_with(char::is_whitespace)
                || text.contains(['\n', '\t', '\r']);
            out.push_str(if keep {
                "<si><t xml:space=\"preserve\">"
            } else {
                "<si><t>"
            });
            escape_into(&mut out, text);
            out.push_str("</t></si>");
        }
        out.push_str("</sst>");
        out
    }
}

/// Text as the workbook's XML holds it. `&`, `<` and `>` are written as XML's entities. A
/// character XML cannot hold, a control character other than tab and the line breaks, is
/// written as Excel writes it, `_x0001_`, and an underscore that would begin such a form is
/// written `_x005F_` so that the text reads back as it was.
fn escape_into(out: &mut String, text: &str) {
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '_' if looks_escaped(rest) => out.push_str("_x005F_"),
            '\t' | '\n' | '\r' => out.push(c),
            c if (c as u32) < 0x20 || c == '\u{FFFE}' || c == '\u{FFFF}' => {
                let _ = write!(out, "_x{:04X}_", c as u32);
            }
            c => out.push(c),
        }
        rest = &rest[c.len_utf8()..];
    }
}

/// Whether text begins with Excel's form of an escaped character, `_x` four hexadecimal digits
/// and `_`.
fn looks_escaped(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() >= 7 && b[1] == b'x' && b[2..6].iter().all(u8::is_ascii_hexdigit) && b[6] == b'_'
}

/// The letters of a column, from 0: `A`, `Z`, `AA`, `XFD`.
fn column_letters(mut at: usize) -> String {
    let mut letters = Vec::new();
    loop {
        letters.push(b'A' + (at % 26) as u8);
        if at < 26 {
            break;
        }
        at = at / 26 - 1;
    }
    letters.reverse();
    String::from_utf8(letters).expect("ASCII letters")
}

/// A number as a cell holds it: the shortest text that reads back to the same number, with
/// an exponent as Excel writes one (`1E+300`, `1E-7`), and zero without a sign.
fn number_text(x: f64) -> String {
    if x == 0.0 {
        return "0".to_owned();
    }
    let text = format!("{x:?}");
    match text.split_once('e') {
        Some((digits, exponent)) => {
            let digits = digits.strip_suffix(".0").unwrap_or(digits);
            if let Some(minus) = exponent.strip_prefix('-') {
                format!("{digits}E-{minus}")
            } else {
                format!("{digits}E+{exponent}")
            }
        }
        None => text.strip_suffix(".0").unwrap_or(&text).to_owned(),
    }
}

/// The serial number of a datetime: whole days and the fraction of a day.
fn datetime_serial(micros: i64, day: i32) -> f64 {
    let within = micros - zeff_dates::micros_of_days(zeff_dates::days_of_micros(micros));
    f64::from(day) + within as f64 / MICROS_PER_DAY as f64
}

/// One cell of a row of the table. `codes` holds the codes of a category column when they are
/// written in the place of the labels.
fn cell(
    out: &mut String,
    column: &Column,
    row: usize,
    reference: &str,
    codes: Option<&[Option<i32>]>,
    shared: &mut Shared,
) {
    let value = column.get(row).unwrap_or(Value::Na);
    let mut text_cell = |out: &mut String, text: &str| {
        let n = shared.number(text);
        let _ = write!(out, "<c r=\"{reference}\" t=\"s\"><v>{n}</v></c>");
    };
    match value {
        Value::Na | Value::Opaque(_) => {}
        Value::Bool(b) => {
            let _ = write!(
                out,
                "<c r=\"{reference}\" t=\"b\"><v>{}</v></c>",
                u8::from(b)
            );
        }
        Value::Int(i) => {
            let _ = write!(out, "<c r=\"{reference}\"><v>{i}</v></c>");
        }
        Value::Float(x) if x.is_finite() => {
            let _ = write!(out, "<c r=\"{reference}\"><v>{}</v></c>", number_text(x));
        }
        Value::Float(_) => {
            let _ = write!(out, "<c r=\"{reference}\" t=\"e\"><v>#NUM!</v></c>");
        }
        Value::Str(text) => text_cell(out, text),
        Value::Category(label) => match codes.and_then(|codes| codes[row]) {
            Some(code) => {
                let _ = write!(out, "<c r=\"{reference}\"><v>{}</v></c>", code + 1);
            }
            None => text_cell(out, label),
        },
        Value::Date(d) => match serial_day(d) {
            Some(serial) => {
                let _ = write!(out, "<c r=\"{reference}\" s=\"{DATE}\"><v>{serial}</v></c>");
            }
            None => text_cell(out, &zeff_dates::format_iso_date(d)),
        },
        Value::DateTime(t) => match serial_day(zeff_dates::days_of_micros(t)) {
            Some(serial) => {
                let _ = write!(
                    out,
                    "<c r=\"{reference}\" s=\"{DATETIME}\"><v>{}</v></c>",
                    number_text(datetime_serial(t, serial))
                );
            }
            None => text_cell(out, &zeff_dates::format_iso_datetime(t)),
        },
    }
}

/// The sheet: the names in bold in its first row, then the rows of the table. A row in which
/// every value is missing is left out, as Excel leaves it out.
fn sheet_xml(table: &Table, codes: bool, shared: &mut Shared) -> String {
    let letters: Vec<String> = (0..table.n_cols()).map(column_letters).collect();
    let columns: Vec<&Column> = table.columns().map(|(_, c)| c).collect();
    let all_codes: Vec<Option<Vec<Option<i32>>>> = columns
        .iter()
        .map(|c| codes.then(|| c.as_codes().map(Iterator::collect)).flatten())
        .collect();
    let mut out = String::from(HEAD);
    let _ = write!(
        out,
        "<worksheet xmlns=\"{MAIN}\" xmlns:r=\"{DOCUMENT_RELATIONS}\">"
    );
    let dimension = match letters.last() {
        None => "A1".to_owned(),
        Some(last) => format!("A1:{last}{}", table.rows() + 1),
    };
    let _ = write!(out, "<dimension ref=\"{dimension}\"/><sheetData>");
    if !letters.is_empty() {
        out.push_str("<row r=\"1\">");
        for (name, letter) in table.names().iter().zip(&letters) {
            let n = shared.number(name);
            let _ = write!(
                out,
                "<c r=\"{letter}1\" s=\"{BOLD}\" t=\"s\"><v>{n}</v></c>"
            );
        }
        out.push_str("</row>");
    }
    let mut cells = String::new();
    for row in 0..table.rows() {
        let r = row + 2;
        cells.clear();
        for ((column, letter), codes) in columns.iter().zip(&letters).zip(&all_codes) {
            let reference = format!("{letter}{r}");
            cell(
                &mut cells,
                column,
                row,
                &reference,
                codes.as_deref(),
                shared,
            );
        }
        if !cells.is_empty() {
            let _ = write!(out, "<row r=\"{r}\">{cells}</row>");
        }
    }
    out.push_str("</sheetData></worksheet>");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_are_lettered_as_excel_letters_them() {
        for (at, letters) in [
            (0, "A"),
            (25, "Z"),
            (26, "AA"),
            (51, "AZ"),
            (52, "BA"),
            (701, "ZZ"),
            (702, "AAA"),
            (MAX_COLUMNS - 1, "XFD"),
        ] {
            assert_eq!(column_letters(at), letters);
        }
    }

    #[test]
    fn days_are_excel_serials_around_the_day_that_never_was() {
        let day = |y, m, d| zeff_dates::days_from_civil(y, m, d).unwrap();
        assert_eq!(serial_day(day(1900, 1, 1)), Some(1));
        assert_eq!(serial_day(day(1900, 2, 28)), Some(59));
        assert_eq!(serial_day(day(1900, 3, 1)), Some(61));
        assert_eq!(serial_day(day(1970, 1, 1)), Some(25_569));
        assert_eq!(serial_day(day(2023, 3, 15)), Some(45_000));
        assert_eq!(serial_day(day(9999, 12, 31)), Some(2_958_465));
        assert_eq!(serial_day(day(1899, 12, 31)), None);
        assert_eq!(serial_day(day(1900, 1, 1) - 1), None);
        assert_eq!(serial_day(LAST_DAY + 1), None);
        assert_eq!(FIRST_DAY, day(1900, 1, 1));
        assert_eq!(MARCH_1900, day(1900, 3, 1));
        assert_eq!(LAST_DAY, day(9999, 12, 31));
    }

    #[test]
    fn numbers_are_written_as_excel_writes_them() {
        for (x, text) in [
            (1.5, "1.5"),
            (120.0, "120"),
            (-0.0, "0"),
            (0.1, "0.1"),
            (1e300, "1E+300"),
            (1e-7, "1E-7"),
            (-2.5e-10, "-2.5E-10"),
            (123_456_789.123_456_79, "123456789.12345679"),
            (f64::MAX, "1.7976931348623157E+308"),
        ] {
            assert_eq!(number_text(x), text, "{x}");
            assert_eq!(text.parse::<f64>().unwrap(), x);
        }
    }

    #[test]
    fn what_a_sheet_cannot_hold_is_refused_before_anything_is_written() {
        let table = |columns: Vec<(String, Column)>| Table::new(columns).unwrap();
        let spans = table(vec![
            ("n".to_owned(), Column::ints([Some(1)])),
            ("span".to_owned(), Column::durations([Some(5)])),
        ]);
        assert_eq!(
            check(&spans),
            Err(Refusal::Kind {
                column: "span".to_owned(),
                kind: "Duration"
            })
        );
        assert!(matches!(
            write_here(&spans, false),
            Err(IpcError::Malformed(_))
        ));
        let wide = table(
            (0..=MAX_COLUMNS)
                .map(|i| (format!("v{i}"), Column::ints([])))
                .collect(),
        );
        assert_eq!(check(&wide), Err(Refusal::Columns(MAX_COLUMNS + 1)));
        let widest = table(
            wide.columns()
                .take(MAX_COLUMNS)
                .map(|(n, c)| (n.clone(), c.clone()))
                .collect(),
        );
        assert!(check(&widest).is_ok());
        let named = table(vec![("é".repeat(MAX_TEXT + 1), Column::ints([Some(1)]))]);
        assert_eq!(
            check(&named),
            Err(Refusal::Text {
                column: "é".repeat(MAX_TEXT + 1),
                row: None,
                length: MAX_TEXT + 1
            })
        );
        // The length is counted in characters, not bytes.
        let longest = table(vec![(
            "s".to_owned(),
            Column::strs([Some("é".repeat(MAX_TEXT))]),
        )]);
        assert!(check(&longest).is_ok());
    }

    #[test]
    fn the_same_table_gives_the_same_bytes_and_shares_each_text_once() {
        let words = Column::strs([Some("b"), Some("a"), Some("b"), None, Some("a")]);
        let t = Table::new(vec![("a".to_owned(), words)]).unwrap();
        let mut shared = Shared::default();
        let sheet = sheet_xml(&t, false, &mut shared);
        // The name `a` is met first, so it is text 0 and the value `a` uses it too.
        assert_eq!(shared.texts, ["a", "b"]);
        assert_eq!(shared.uses, 5);
        assert!(sheet.contains("<dimension ref=\"A1:A6\"/>"));
        assert!(sheet.contains("<row r=\"2\"><c r=\"A2\" t=\"s\"><v>1</v></c></row>"));
        assert!(
            !sheet.contains("r=\"5\""),
            "a row of missing values is left out"
        );
        assert_eq!(
            write_here(&t, false).unwrap(),
            write_here(&t, false).unwrap()
        );
        let none = Table::new(Vec::new()).unwrap();
        assert!(
            sheet_xml(&none, false, &mut Shared::default())
                .contains("<dimension ref=\"A1\"/><sheetData></sheetData>")
        );
    }

    #[test]
    fn text_is_escaped_so_that_it_reads_back_as_it_was() {
        let escaped = |text: &str| {
            let mut out = String::new();
            escape_into(&mut out, text);
            out
        };
        assert_eq!(
            escaped("a & b < c > \"d\""),
            "a &amp; b &lt; c &gt; &quot;d&quot;"
        );
        assert_eq!(escaped("bell\u{7}tab\tline\n"), "bell_x0007_tab\tline\n");
        assert_eq!(escaped("_x0041_ and _x00_"), "_x005F_x0041_ and _x00_");
        assert_eq!(escaped("naïve café"), "naïve café");
        assert_eq!(escaped("\u{FFFF}"), "_xFFFF_");
    }
}
