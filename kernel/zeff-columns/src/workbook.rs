//! Excel and OpenDocument workbooks read (Language Reference, section 6.1, the rows of Excel and
//! OpenDocument; release 0.11.0, step 21b).
//!
//! One sheet, chosen by name or by number, is read into a table. Without a range the table is
//! the smallest rectangle that holds every cell with a value, so rows and columns left empty
//! above and to the left of the data are passed over, as R's `readxl` passes them. With a
//! range such as `A2:F500` it is that rectangle. The first row gives the names unless
//! `header` is false. Each column takes the type its cells have:
//!
//! - numbers: Int where every one is whole and an Int holds it, Float otherwise;
//! - true and false: Bool; text: Str;
//! - dates: Date where every one is at midnight, DateTime otherwise, to the millisecond, from
//!   either of Excel's calendars (1900 and 1904);
//! - a column of times of day alone (dates before the calendar's first day): text such as
//!   `09:30:00`, since a frame has no type for a time of day;
//! - lengths of time: Duration;
//! - a column whose cells are of more than one kind: Str, each cell written as text, and
//!   named among the mixed columns so that the reader of the data package can guess again.
//!
//! An empty cell, a cell holding one of Excel's errors (`#N/A`, `#DIV/0!`), and Excel's day
//! 29 February 1900, which never was, are `NA`, and [`Facts`] counts them. A formula is read
//! as the value the workbook saved with it, a merged area as the value of its first cell. The
//! facts say how many of each there were, for the notes.
//!
//! The spreadsheet crate does the reading of the formats. This module turns its cells into
//! columns, and nothing here touches a file.

use crate::column::{Column, ColumnType};
use crate::ipc::IpcError;
use crate::readers;
use crate::table::Table;
pub use crate::workbook_rows::ByPlace;
use calamine::{Data, DataType, Range, Reader, Sheets};
use std::io::Cursor;

/// Which sheet: by its name, or by its position from 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sheet {
    Name(String),
    Number(usize),
}

/// What is asked of a workbook.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    /// The first sheet when not given.
    pub sheet: Option<Sheet>,
    /// A rectangle in Excel's form, `A2:F500`, or one cell, `B3`, for the rectangle from it to
    /// the last cell with a value.
    pub range: Option<String>,
    /// Whether the first row of the rectangle gives the names.
    pub header: bool,
    /// Texts read as missing: a text cell that is one of them, its spaces at either end
    /// apart, and a number cell equal to one that is a number.
    pub na: Vec<String>,
}

/// The kind of workbook a file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `.xlsx` and `.xlsm`.
    Xlsx,
    /// `.xls`, the format of Excel 97 to 2003.
    Xls,
    /// `.xlsb`, Excel's binary workbook.
    Xlsb,
    /// `.ods`.
    Ods,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Xlsx => "Excel",
            Kind::Xls => "Excel 97",
            Kind::Xlsb => "Excel binary",
            Kind::Ods => "OpenDocument",
        }
    }
}

/// What reading found besides the table, for the notes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    pub kind: Kind,
    /// The sheet read, its position from 1, and every sheet's name in order.
    pub sheet: String,
    pub position: usize,
    pub sheets: Vec<String>,
    /// The rectangle read, in Excel's form, `B3:F40`; empty for a sheet with no values.
    pub range: String,
    /// The names in the first row as the cells hold them, one per column, empty where a cell
    /// is empty; `None` with `header: false`.
    pub names: Option<Vec<String>>,
    /// The columns read as text because their cells are of more than one kind.
    pub mixed: Vec<usize>,
    /// The columns of times of day, read as text.
    pub times_of_day: Vec<usize>,
    /// Cells on Excel's day 29 February 1900, read as `NA`.
    pub impossible_days: usize,
    /// Cells of a date whose number is below zero or past 31 December 9999, read as `NA`.
    pub outside_days: usize,
    /// Cells holding one of Excel's errors, read as `NA`, by column.
    pub errors: Vec<(usize, usize)>,
    /// Cells read as `NA` because they hold one of the texts of [`Ask::na`], by column.
    pub na_cells: Vec<(usize, usize)>,
    /// Cells holding a formula, and those of them with no value saved.
    pub formulas: usize,
    pub formulas_without_value: usize,
    /// The merged areas within the rectangle, in Excel's form.
    pub merged: Vec<String>,
    /// Whether the workbook counts its dates from 1904.
    pub from_1904: bool,
    /// The rows and cells of the workbook read by their place, where it writes a row's
    /// number otherwise than in digits (open decision #471).
    pub by_place: Option<ByPlace>,
}

/// A sheet read: its columns, named `v1`, `v2` and so on in order, and the facts.
#[derive(Debug, Clone)]
pub struct Read {
    pub table: Table,
    pub facts: Facts,
}

/// Why a workbook was not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkbookError {
    /// Not a workbook of any of the four kinds, with what the spreadsheet crate said.
    NotWorkbook(String),
    /// A workbook protected by a password.
    Password,
    /// No sheet of that name, or no sheet at that position; every sheet's name.
    NoSheet { asked: Sheet, sheets: Vec<String> },
    /// A range not written as Excel writes one.
    Range(String),
    /// A workbook whose parts are not as the format says.
    Damaged(String),
    /// More columns than a frame of this engine reads at once.
    Transport(IpcError),
}

impl std::fmt::Display for WorkbookError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WorkbookError::NotWorkbook(why) => write!(f, "not a workbook ({why})"),
            WorkbookError::Password => f.write_str("a workbook protected by a password"),
            WorkbookError::NoSheet { asked, .. } => write!(f, "no sheet {asked:?}"),
            WorkbookError::Range(range) => write!(f, "`{range}` is not a range"),
            WorkbookError::Damaged(why) => write!(f, "a damaged workbook ({why})"),
            WorkbookError::Transport(error) => write!(f, "{error}"),
        }
    }
}

/// One sheet of a workbook read as `ask` says. The engine built for the browser asks the
/// readers' file of the build.
pub fn read(file: &[u8], kind: Kind, ask: &Ask) -> Result<Read, WorkbookError> {
    if cfg!(feature = "readers-apart") {
        return readers::workbook_read(file, kind, ask);
    }
    read_here(file, kind, ask)
}

// ----- cells -----

/// A cell as this module sees it, whatever the format.
#[derive(Debug, Clone, PartialEq)]
pub enum Got {
    Empty,
    Error,
    Bool(bool),
    Number(f64),
    Text(String),
    /// A serial number of a date or a datetime, and whether it counts from 1904.
    Serial(f64, bool),
    /// A length of time, in days.
    Days(f64),
    /// A date or a datetime as OpenDocument writes it, `2026-01-31T09:30:00`.
    Iso(String),
    /// A length of time as OpenDocument writes it, `PT9H30M0S`.
    IsoDuration(String),
}

/// The microseconds of a day, and of a millisecond.
const MICROS_PER_DAY: i64 = 86_400_000_000;
const MILLIS_PER_DAY: f64 = 86_400_000.0;

/// What a serial number of Excel stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Moment {
    /// Whole milliseconds since 1970.
    At(i64),
    /// 29 February 1900, which Excel counts and which never was.
    Never,
    /// A number below zero or past 31 December 9999, the last day of Excel's calendar and
    /// of Zeff's, or one that is no number. Excel shows such a cell as no date.
    Outside,
}

fn moment_of(serial: f64, from_1904: bool) -> Moment {
    // The last serial of the calendar in either system, and a day more: past it, the
    // milliseconds are not counted at all, so that no number is too large to be looked at.
    if !serial.is_finite() || !(0.0..2_958_467.0).contains(&serial) {
        return Moment::Outside;
    }
    let millis = (serial * MILLIS_PER_DAY).round() as i64;
    let day = millis.div_euclid(86_400_000);
    let within = millis.rem_euclid(86_400_000);
    // The day that serial 0 stands for, as days since 1970.
    let first = if from_1904 {
        -24_107 // 1904-01-01
    } else if day < 60 {
        -25_568 // 1899-12-31: serial 1 is 1 January 1900
    } else if day == 60 {
        return Moment::Never;
    } else {
        -25_569 // 1899-12-30, past the day that never was
    };
    if first + day > i64::from(zeff_dates::MAX_DAYS) {
        return Moment::Outside;
    }
    Moment::At((first + day) * 86_400_000 + within)
}

/// What a serial number of Excel stands for: whole milliseconds since 1970, rounded half away
/// from zero as `readxl` rounds, or `None` for 29 February 1900, for a negative serial and
/// for one past 31 December 9999.
pub fn serial_millis(serial: f64, from_1904: bool) -> Option<i64> {
    match moment_of(serial, from_1904) {
        Moment::At(millis) => Some(millis),
        Moment::Never | Moment::Outside => None,
    }
}

/// [`serial_millis`] for a cell of a column, with the cell counted where it is no day.
fn counted_millis(serial: f64, from_1904: bool, days: &mut NoDays) -> Option<i64> {
    match moment_of(serial, from_1904) {
        Moment::At(millis) => Some(millis),
        Moment::Never => {
            days.impossible += 1;
            None
        }
        Moment::Outside => {
            days.outside += 1;
            None
        }
    }
}

/// The cells of dates that are no day, by why.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct NoDays {
    /// On 29 February 1900.
    impossible: usize,
    /// Below zero or past 31 December 9999.
    outside: usize,
}

/// A column's kind, from its cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Of {
    Nothing,
    Bool,
    Number,
    Text,
    Moment,
    Length,
    Mixed,
}

fn of(cell: &Got) -> Of {
    match cell {
        Got::Empty | Got::Error => Of::Nothing,
        Got::Bool(_) => Of::Bool,
        Got::Number(_) => Of::Number,
        Got::Text(_) => Of::Text,
        Got::Serial(..) | Got::Iso(_) => Of::Moment,
        Got::Days(_) | Got::IsoDuration(_) => Of::Length,
    }
}

/// The milliseconds of an OpenDocument date or datetime.
fn iso_millis(text: &str) -> Option<i64> {
    if let Some(days) = zeff_dates::parse_iso_date(text) {
        return Some(i64::from(days) * 86_400_000);
    }
    let parsed = zeff_dates::parse_iso_datetime(text.trim_end_matches('Z'))?;
    let micros = parsed.micros;
    Some((micros as f64 / 1000.0).round() as i64)
}

/// The microseconds of an OpenDocument length of time, `PT9H30M15.5S` or `P1DT2H`.
fn iso_duration_micros(text: &str) -> Option<i64> {
    let (negative, rest) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let rest = rest.strip_prefix('P')?;
    let (days_part, time_part) = match rest.split_once('T') {
        Some((d, t)) => (d, t),
        None => (rest, ""),
    };
    let mut micros: f64 = 0.0;
    let mut take = |part: &str, units: &[(char, f64)]| -> Option<()> {
        let mut number = String::new();
        for c in part.chars() {
            if c.is_ascii_digit() || c == '.' {
                number.push(c);
            } else {
                let scale = units.iter().find(|(u, _)| *u == c)?.1;
                micros += number.parse::<f64>().ok()? * scale;
                number.clear();
            }
        }
        number.is_empty().then_some(())
    };
    take(days_part, &[('D', 86_400e6)])?;
    take(time_part, &[('H', 3_600e6), ('M', 60e6), ('S', 1e6)])?;
    let micros = micros.round() as i64;
    Some(if negative { -micros } else { micros })
}

/// What a column of cells became, with what the facts count.
struct Built {
    column: Column,
    mixed: bool,
    time_of_day: bool,
    days: NoDays,
    errors: usize,
}

/// A cell written as text in a mixed column: a number as the shortest text that reads back to
/// it, which is what `to(x, Str)` gives (`3`, `2.5`, `1e300`), true and false as `TRUE` and
/// `FALSE` as Excel shows them, a date in ISO form.
fn as_text(cell: &Got, days: &mut NoDays) -> Option<String> {
    match cell {
        Got::Empty | Got::Error => None,
        Got::Bool(b) => Some(if *b { "TRUE" } else { "FALSE" }.to_owned()),
        Got::Number(x) => Some(crate::float_text(*x)),
        Got::Text(t) => Some(t.clone()),
        Got::Serial(serial, from_1904) => {
            counted_millis(*serial, *from_1904, days).map(moment_text)
        }
        Got::Iso(text) | Got::IsoDuration(text) => Some(text.clone()),
        Got::Days(days) => Some(crate::float_text(*days)),
    }
}

fn moment_text(millis: i64) -> String {
    if millis.rem_euclid(86_400_000) == 0 {
        zeff_dates::format_iso_date((millis.div_euclid(86_400_000)) as i32)
    } else {
        zeff_dates::format_iso_datetime(millis * 1000)
    }
}

/// A column from its cells.
fn build(cells: &[Got]) -> Built {
    let errors = cells.iter().filter(|c| matches!(c, Got::Error)).count();
    let kinds: Vec<Of> = cells.iter().map(of).filter(|k| *k != Of::Nothing).collect();
    let kind = match kinds.first() {
        None => Of::Nothing,
        Some(first) if kinds.iter().all(|k| k == first) => *first,
        Some(_) => Of::Mixed,
    };
    let mut days = NoDays::default();
    let mut time_of_day = false;
    let column = match kind {
        Of::Nothing => Column::missing(ColumnType::Str, cells.len()),
        Of::Bool => Column::bools(cells.iter().map(|c| match c {
            Got::Bool(b) => Some(*b),
            _ => None,
        })),
        Of::Number => {
            let numbers: Vec<Option<f64>> = cells
                .iter()
                .map(|c| match c {
                    Got::Number(x) => Some(*x),
                    _ => None,
                })
                .collect();
            // Whole numbers an Int holds exactly: up to 2^63 in size.
            let whole = numbers
                .iter()
                .flatten()
                .all(|x| *x == x.trunc() && x.abs() < 9_223_372_036_854_775_808.0);
            if whole {
                Column::ints(numbers.iter().map(|x| x.map(|x| x as i64)))
            } else {
                Column::floats(numbers).0
            }
        }
        Of::Text => Column::strs(cells.iter().map(|c| match c {
            Got::Text(t) => Some(t.as_str()),
            _ => None,
        })),
        Of::Moment => {
            let millis: Vec<Option<i64>> = cells
                .iter()
                .map(|c| match c {
                    Got::Serial(serial, from_1904) => {
                        counted_millis(*serial, *from_1904, &mut days)
                    }
                    Got::Iso(text) => iso_millis(text),
                    _ => None,
                })
                .collect();
            // A column of times alone: every serial before the calendar's first day.
            let times = cells.iter().all(|c| match c {
                Got::Serial(serial, _) => *serial < 1.0,
                Got::Iso(_) => false,
                _ => true,
            });
            if times {
                time_of_day = true;
                Column::strs(cells.iter().map(|c| match c {
                    Got::Serial(serial, _) => {
                        let millis = (serial * MILLIS_PER_DAY).round() as i64;
                        let seconds = millis.rem_euclid(86_400_000) / 1000;
                        Some(format!(
                            "{:02}:{:02}:{:02}",
                            seconds / 3600,
                            seconds / 60 % 60,
                            seconds % 60
                        ))
                    }
                    _ => None,
                }))
            } else if millis
                .iter()
                .flatten()
                .all(|m| m.rem_euclid(86_400_000) == 0)
            {
                Column::dates(
                    millis
                        .iter()
                        .map(|m| m.map(|m| m.div_euclid(86_400_000) as i32)),
                )
            } else {
                Column::datetimes(millis.iter().map(|m| m.map(|m| m * 1000)))
            }
        }
        Of::Length => Column::durations(cells.iter().map(|c| match c {
            Got::Days(days) => Some((days * MICROS_PER_DAY as f64).round() as i64),
            Got::IsoDuration(text) => iso_duration_micros(text),
            _ => None,
        })),
        Of::Mixed => {
            let texts: Vec<Option<String>> = cells.iter().map(|c| as_text(c, &mut days)).collect();
            Column::strs(texts.iter().map(Option::as_deref))
        }
    };
    Built {
        column,
        mixed: kind == Of::Mixed,
        time_of_day,
        days,
        errors,
    }
}

// ----- ranges -----

/// A column's letters as its position from 0: `A` 0, `AA` 26.
fn column_of(letters: &str) -> Option<u32> {
    let mut n: u32 = 0;
    for c in letters.chars() {
        let c = c.to_ascii_uppercase();
        if !c.is_ascii_uppercase() {
            return None;
        }
        n = n.checked_mul(26)?.checked_add(c as u32 - 'A' as u32 + 1)?;
    }
    (n > 0 && n <= 16_384).then(|| n - 1)
}

/// A cell's reference as (row, column) from 0: `B3` is (2, 1). `$` marks are allowed.
fn cell_of(text: &str) -> Option<(u32, u32)> {
    let text = text.replace('$', "");
    let split = text.find(|c: char| c.is_ascii_digit())?;
    let (letters, digits) = text.split_at(split);
    let row: u32 = digits.parse().ok()?;
    (1..=1_048_576).contains(&row).then_some(())?;
    Some((row - 1, column_of(letters)?))
}

/// A cell's reference from (row, column) from 0.
pub fn reference(row: u32, column: u32) -> String {
    let mut letters = Vec::new();
    let mut at = column;
    loop {
        letters.push(b'A' + (at % 26) as u8);
        if at < 26 {
            break;
        }
        at = at / 26 - 1;
    }
    letters.reverse();
    format!(
        "{}{}",
        String::from_utf8(letters).expect("letters"),
        row + 1
    )
}

/// A cell by its row and column, both counted from 0.
pub type CellAt = (u32, u32);

/// A range written as Excel writes one: its first and last cells, or one cell for the
/// rectangle from it onwards (`None` for the end).
pub fn parse_range(text: &str) -> Option<(CellAt, Option<CellAt>)> {
    let text = text.trim();
    match text.split_once(':') {
        Some((a, b)) => {
            let (a, b) = (cell_of(a)?, cell_of(b)?);
            Some((
                (a.0.min(b.0), a.1.min(b.1)),
                Some((a.0.max(b.0), a.1.max(b.1))),
            ))
        }
        None => Some((cell_of(text)?, None)),
    }
}

// ----- the workbook -----

fn damaged(error: impl std::fmt::Display) -> WorkbookError {
    WorkbookError::Damaged(error.to_string())
}

/// The cell of the spreadsheet crate as this module sees it.
fn got(cell: &Data) -> Got {
    match cell {
        Data::Empty => Got::Empty,
        Data::Error(_) => Got::Error,
        Data::Bool(b) => Got::Bool(*b),
        Data::Int(i) => Got::Number(*i as f64),
        Data::Float(x) => Got::Number(*x),
        Data::String(s) if s.is_empty() => Got::Empty,
        Data::String(s) => Got::Text(s.clone()),
        Data::DateTime(dt) => {
            let from_1904 =
                *dt == calamine::ExcelDateTime::new(
                    dt.as_f64(),
                    calamine::ExcelDateTimeType::DateTime,
                    true,
                ) || *dt
                    == calamine::ExcelDateTime::new(
                        dt.as_f64(),
                        calamine::ExcelDateTimeType::TimeDelta,
                        true,
                    );
            if dt.is_duration() {
                Got::Days(dt.as_f64())
            } else {
                Got::Serial(dt.as_f64(), from_1904)
            }
        }
        Data::DateTimeIso(s) => Got::Iso(s.clone()),
        Data::DurationIso(s) => Got::IsoDuration(s.clone()),
    }
}

/// Whether a cell is one of the texts `na:` gives: a text cell, its spaces at either end
/// apart, or a number cell equal to one of them that is a number.
fn missing_by_ask(cell: &Got, na: &[String], numbers: &[f64]) -> bool {
    match cell {
        Got::Text(text) => na.iter().any(|n| n.trim() == text.trim()),
        Got::Number(x) => numbers.contains(x),
        _ => false,
    }
}

/// Whether an error of the spreadsheet crate is a password's.
fn password(error: &calamine::Error) -> bool {
    use calamine::{Error, OdsError, XlsError, XlsbError, XlsxError};
    matches!(
        error,
        Error::Xlsx(XlsxError::Password)
            | Error::Xls(XlsError::Password)
            | Error::Xlsb(XlsbError::Password)
            | Error::Ods(OdsError::Password)
    )
}

/// [`read`] by the reader of this file: what the native engine and the readers' file run.
///
/// A sheet of `.xlsx` at which the spreadsheet crate stops because a row's number is not
/// written in digits is read again from the workbook with its rows numbered by their place
/// (open decision #471). A workbook that cannot be read so either is refused for what stops
/// the second reading, which is what is left to mend in it.
pub(crate) fn read_here(file: &[u8], kind: Kind, ask: &Ask) -> Result<Read, WorkbookError> {
    let mut row_numbers = false;
    let first = read_as_written(file, kind, ask, &mut row_numbers);
    if first.is_ok() || !row_numbers {
        return first;
    }
    let rewritten = crate::workbook_rows::by_place(file, |marked| part_of_sheet(marked, ask));
    let Some((rewritten, by_place)) = rewritten else {
        return first;
    };
    let mut read = read_as_written(&rewritten, kind, ask, &mut row_numbers)?;
    read.facts.by_place = Some(by_place);
    Ok(read)
}

/// The position among the parts of the archive of the part that holds the sheet `ask` wants:
/// the number the spreadsheet crate reads from cell A1 of that sheet, in a workbook whose
/// every sheet holds the position of its part there ([`crate::workbook_rows::by_place`]).
fn part_of_sheet(marked: &[u8], ask: &Ask) -> Option<usize> {
    let mut book: calamine::Xlsx<_> = calamine::open_workbook_from_rs(Cursor::new(marked)).ok()?;
    let sheets = book.sheet_names();
    let name = sheets.get(position_of(&sheets, ask)?)?;
    let range = book.worksheet_range(name).ok()?;
    match range.get_value((0, 0))? {
        Data::Int(n) => usize::try_from(*n).ok(),
        Data::Float(x) if *x >= 0.0 && x.fract() == 0.0 && *x < 65_536.0 => Some(*x as usize),
        _ => None,
    }
}

/// The position, from 0, of the sheet `ask` wants among the workbook's sheets.
fn position_of(sheets: &[String], ask: &Ask) -> Option<usize> {
    match &ask.sheet {
        None => (!sheets.is_empty()).then_some(0),
        Some(Sheet::Name(name)) => sheets.iter().position(|s| s == name),
        Some(Sheet::Number(n)) => (*n >= 1 && *n <= sheets.len()).then(|| n - 1),
    }
}

/// Whether the spreadsheet crate stopped at a row's number, or at a cell's reference, that
/// holds a character other than a letter or a digit where it read one.
fn stopped_at_a_row_number(error: &calamine::Error) -> bool {
    matches!(
        error,
        calamine::Error::Xlsx(calamine::XlsxError::Alphanumeric(_))
    )
}

/// One sheet read from the workbook as it is written. `row_numbers` is set where the
/// spreadsheet crate stopped at a row's number.
fn read_as_written(
    file: &[u8],
    kind: Kind,
    ask: &Ask,
    row_numbers: &mut bool,
) -> Result<Read, WorkbookError> {
    *row_numbers = false;
    let cursor = Cursor::new(file);
    let opened: Result<Sheets<Cursor<&[u8]>>, calamine::Error> = match kind {
        Kind::Xlsx => calamine::open_workbook_from_rs(cursor)
            .map(Sheets::Xlsx)
            .map_err(calamine::Error::Xlsx),
        Kind::Xls => calamine::open_workbook_from_rs(cursor)
            .map(Sheets::Xls)
            .map_err(calamine::Error::Xls),
        Kind::Xlsb => calamine::open_workbook_from_rs(cursor)
            .map(Sheets::Xlsb)
            .map_err(calamine::Error::Xlsb),
        Kind::Ods => calamine::open_workbook_from_rs(cursor)
            .map(Sheets::Ods)
            .map_err(calamine::Error::Ods),
    };
    let mut book = match opened {
        Ok(book) => book,
        Err(error) if password(&error) => return Err(WorkbookError::Password),
        Err(error) => return Err(WorkbookError::NotWorkbook(error.to_string())),
    };
    let sheets = book.sheet_names();
    let Some(position) = position_of(&sheets, ask) else {
        return Err(WorkbookError::NoSheet {
            asked: ask.sheet.clone().unwrap_or(Sheet::Number(1)),
            sheets,
        });
    };
    let name = sheets[position].clone();
    let range = book.worksheet_range(&name).map_err(|error| {
        if password(&error) {
            WorkbookError::Password
        } else {
            *row_numbers = kind == Kind::Xlsx && stopped_at_a_row_number(&error);
            damaged(error)
        }
    })?;
    // The formulas, where the format keeps them apart from the values.
    let formulas: Option<Range<String>> = book.worksheet_formula(&name).ok();
    let merged = merged_areas(&mut book, &name);
    let asked = match &ask.range {
        None => None,
        Some(text) => Some(parse_range(text).ok_or_else(|| WorkbookError::Range(text.clone()))?),
    };
    // The rectangle: the one asked for, or the smallest that holds every value.
    let used: Vec<(u32, u32)> = range
        .used_cells()
        .filter(|(_, _, cell)| !cell.is_empty() && !matches!(cell, Data::String(s) if s.is_empty()))
        .map(|(row, column, _)| {
            let (r0, c0) = range.start().unwrap_or((0, 0));
            (r0 + row as u32, c0 + column as u32)
        })
        .collect();
    let rectangle = match asked {
        Some((first, Some(last))) => Some((first, last)),
        Some((first, None)) => {
            let last_row = used
                .iter()
                .map(|c| c.0)
                .max()
                .unwrap_or(first.0)
                .max(first.0);
            let last_column = used
                .iter()
                .map(|c| c.1)
                .max()
                .unwrap_or(first.1)
                .max(first.1);
            Some((first, (last_row, last_column)))
        }
        None if used.is_empty() => None,
        None => {
            let first = (
                used.iter().map(|c| c.0).min().unwrap_or(0),
                used.iter().map(|c| c.1).min().unwrap_or(0),
            );
            let last = (
                used.iter().map(|c| c.0).max().unwrap_or(0),
                used.iter().map(|c| c.1).max().unwrap_or(0),
            );
            Some((first, last))
        }
    };
    let mut facts = Facts {
        kind,
        sheet: name,
        position: position + 1,
        sheets: sheets.clone(),
        range: String::new(),
        names: ask.header.then(Vec::new),
        mixed: Vec::new(),
        times_of_day: Vec::new(),
        impossible_days: 0,
        outside_days: 0,
        errors: Vec::new(),
        na_cells: Vec::new(),
        formulas: 0,
        formulas_without_value: 0,
        merged: Vec::new(),
        from_1904: false,
        by_place: None,
    };
    let Some(((r0, c0), (r1, c1))) = rectangle else {
        let table = Table::new(Vec::new()).map_err(damaged)?;
        return Ok(Read { table, facts });
    };
    facts.range = format!("{}:{}", reference(r0, c0), reference(r1, c1));
    let cell_at =
        |row: u32, column: u32| -> Got { range.get_value((row, column)).map_or(Got::Empty, got) };
    let first_data = if ask.header { r0 + 1 } else { r0 };
    let na_numbers: Vec<f64> = ask
        .na
        .iter()
        .filter_map(|t| t.trim().parse::<f64>().ok())
        .collect();
    let mut columns = Vec::new();
    for column in c0..=c1 {
        if let Some(names) = facts.names.as_mut() {
            let mut none = NoDays::default();
            names.push(as_text(&cell_at(r0, column), &mut none).unwrap_or_default());
        }
        let mut na_cells = 0;
        let cells: Vec<Got> = (first_data..=r1.max(first_data.saturating_sub(1)))
            .filter(|row| *row >= first_data)
            .map(|row| {
                let cell = cell_at(row, column);
                if missing_by_ask(&cell, &ask.na, &na_numbers) {
                    na_cells += 1;
                    Got::Empty
                } else {
                    cell
                }
            })
            .collect();
        if na_cells > 0 {
            facts.na_cells.push(((column - c0) as usize, na_cells));
        }
        facts.from_1904 |= cells.iter().any(|c| matches!(c, Got::Serial(_, true)));
        let built = build(&cells);
        let at = (column - c0) as usize;
        if built.mixed {
            facts.mixed.push(at);
        }
        if built.time_of_day {
            facts.times_of_day.push(at);
        }
        if built.errors > 0 {
            facts.errors.push((at, built.errors));
        }
        facts.impossible_days += built.days.impossible;
        facts.outside_days += built.days.outside;
        columns.push((format!("v{}", at + 1), built.column));
    }
    if let Some(formulas) = &formulas {
        for (row, column, formula) in formulas.used_cells() {
            let (fr, fc) = formulas.start().unwrap_or((0, 0));
            let (row, column) = (fr + row as u32, fc + column as u32);
            if formula.is_empty() || row < first_data || row > r1 || column < c0 || column > c1 {
                continue;
            }
            facts.formulas += 1;
            if matches!(cell_at(row, column), Got::Empty) {
                facts.formulas_without_value += 1;
            }
        }
    }
    facts.merged = merged
        .into_iter()
        .filter(|((a, b), (c, d))| *a <= r1 && *c >= r0 && *b <= c1 && *d >= c0)
        .map(|((a, b), (c, d))| format!("{}:{}", reference(a, b), reference(c, d)))
        .collect();
    let table = Table::new(columns).map_err(damaged)?;
    Ok(Read { table, facts })
}

/// The merged areas of a sheet, as their first and last cells, in the format's order.
fn merged_areas(book: &mut Sheets<Cursor<&[u8]>>, sheet: &str) -> Vec<((u32, u32), (u32, u32))> {
    let areas = match book {
        Sheets::Xlsx(xlsx) => xlsx.merge_cells_by_sheet_name(sheet).ok(),
        Sheets::Xls(xls) => xls.merge_cells_by_sheet_name(sheet).ok(),
        Sheets::Xlsb(xlsb) => xlsb.merge_cells_by_sheet_name(sheet).ok(),
        Sheets::Ods(_) => None,
    };
    areas
        .unwrap_or_default()
        .into_iter()
        .map(|d| (d.start, d.end))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::Value;

    fn day(y: i32, m: u32, d: u32) -> i64 {
        i64::from(zeff_dates::days_from_civil(y, m, d).unwrap()) * 86_400_000
    }

    #[test]
    fn serials_are_the_days_readxl_reads_in_both_calendars() {
        // R's readxl 1.5.0 on 17 December 2026: 1 is 1900-01-01, 59 is 1900-02-28, 60 is NA,
        // 61 is 1900-03-01, 0 is 1899-12-31, 0.4375 is 1899-12-31 10:30, 2958465 is 9999-12-31,
        // 45000.123456789 is 2023-03-15 02:57:46.667, and 0.999999999 rounds to 1900-01-01.
        assert_eq!(serial_millis(1.0, false), Some(day(1900, 1, 1)));
        assert_eq!(serial_millis(59.0, false), Some(day(1900, 2, 28)));
        assert_eq!(serial_millis(60.0, false), None);
        assert_eq!(serial_millis(60.5, false), None);
        assert_eq!(serial_millis(61.0, false), Some(day(1900, 3, 1)));
        assert_eq!(serial_millis(0.0, false), Some(day(1899, 12, 31)));
        assert_eq!(
            serial_millis(0.4375, false),
            Some(day(1899, 12, 31) + 37_800_000)
        );
        assert_eq!(serial_millis(2_958_465.0, false), Some(day(9999, 12, 31)));
        assert_eq!(
            serial_millis(45_000.123_456_789, false),
            Some(day(2023, 3, 15) + 10_666_667)
        );
        assert_eq!(serial_millis(0.999_999_999, false), Some(day(1900, 1, 1)));
        assert_eq!(serial_millis(-1.0, false), None);
        // The 1904 calendar: 0 is 1904-01-01, 1 is 1904-01-02, 59 is 1904-02-29, 60 1904-03-01.
        assert_eq!(serial_millis(0.0, true), Some(day(1904, 1, 1)));
        assert_eq!(serial_millis(1.0, true), Some(day(1904, 1, 2)));
        assert_eq!(serial_millis(59.0, true), Some(day(1904, 2, 29)));
        assert_eq!(serial_millis(60.0, true), Some(day(1904, 3, 1)));
    }

    #[test]
    fn a_column_takes_the_type_its_cells_have() {
        let built = |cells: Vec<Got>| build(&cells);
        let ints = built(vec![Got::Number(1.0), Got::Empty, Got::Number(-3.0)]);
        assert_eq!(ints.column.ty(), ColumnType::Int);
        let floats = built(vec![Got::Number(1.0), Got::Number(2.5)]);
        assert_eq!(floats.column.ty(), ColumnType::Float);
        let big = built(vec![Got::Number(1e19)]);
        assert_eq!(big.column.ty(), ColumnType::Float);
        let dates = built(vec![Got::Serial(45_000.0, false), Got::Error]);
        assert_eq!(dates.column.ty(), ColumnType::Date);
        assert_eq!(dates.errors, 1);
        let moments = built(vec![Got::Serial(45_000.5, false), Got::Serial(61.0, false)]);
        assert_eq!(moments.column.ty(), ColumnType::DateTime);
        let times = built(vec![Got::Serial(0.4375, false), Got::Empty]);
        assert!(times.time_of_day);
        assert_eq!(times.column.get(0), Some(Value::Str("10:30:00")));
        let impossible = built(vec![Got::Serial(60.0, false), Got::Serial(61.0, false)]);
        assert_eq!(impossible.days.impossible, 1);
        assert_eq!(impossible.column.get(0), Some(Value::Na));
        // A date below zero, past 31 December 9999 or of no number at all is no day, in a
        // column of dates and in one of mixed cells: each is counted and read as NA, and
        // none stops the reading (release 0.11.0, step 66, where the fuzz target of the
        // reader met a number too large to count in milliseconds).
        let outside = [-1.0, 2_958_466.0, 1e15, 1e300, f64::INFINITY, f64::NAN];
        let mut cells: Vec<Got> = outside.iter().map(|&x| Got::Serial(x, false)).collect();
        cells.push(Got::Serial(2_958_465.75, false));
        let dates = built(cells.clone());
        assert_eq!(dates.column.ty(), ColumnType::DateTime);
        assert_eq!(
            dates.days,
            NoDays {
                impossible: 0,
                outside: 6
            }
        );
        for row in 0..6 {
            assert_eq!(dates.column.get(row), Some(Value::Na), "row {row}");
        }
        assert_ne!(dates.column.get(6), Some(Value::Na));
        cells.push(Got::Text("n/a".to_owned()));
        let mixed = built(cells);
        assert!(mixed.mixed);
        assert_eq!(
            mixed.days,
            NoDays {
                impossible: 0,
                outside: 6
            }
        );
        assert_eq!(mixed.column.get(0), Some(Value::Na));
        assert_eq!(mixed.column.get(6), Some(Value::Str("9999-12-31T18:00:00")));
        // The last day of the calendar in the system of 1904, and the day after it.
        assert_eq!(serial_millis(2_957_003.0, true), Some(day(9999, 12, 31)));
        assert_eq!(serial_millis(2_957_004.0, true), None);
        assert_eq!(serial_millis(2_958_466.0, false), None);
        let mixed = built(vec![
            Got::Number(1.0),
            Got::Text("n/a".into()),
            Got::Number(2.5),
            Got::Bool(true),
            Got::Serial(45_000.0, false),
        ]);
        assert!(mixed.mixed);
        let texts: Vec<Option<String>> = (0..5)
            .map(|r| match mixed.column.get(r) {
                Some(Value::Str(s)) => Some(s.to_owned()),
                _ => None,
            })
            .collect();
        assert_eq!(
            texts,
            [
                Some("1".to_owned()),
                Some("n/a".to_owned()),
                Some("2.5".to_owned()),
                Some("TRUE".to_owned()),
                Some("2023-03-15".to_owned()),
            ]
        );
        let none = built(vec![Got::Empty, Got::Error]);
        assert_eq!(none.column.ty(), ColumnType::Str);
        let lengths = built(vec![
            Got::IsoDuration("PT9H30M15.5S".into()),
            Got::Days(1.5),
        ]);
        assert_eq!(
            lengths.column.ty(),
            ColumnType::Opaque(crate::Opaque::Duration)
        );
        let iso = built(vec![
            Got::Iso("2026-01-31".into()),
            Got::Iso("2026-02-01".into()),
        ]);
        assert_eq!(iso.column.ty(), ColumnType::Date);
    }

    #[test]
    fn a_number_among_other_kinds_is_the_text_that_reads_back_to_it() {
        // The text of a number in a column of more than one kind is a value and no display:
        // what `to(x, Str)` gives. A very large number is short and not three hundred digits,
        // and a number of many digits keeps them all (release 0.11.0, step 55a2).
        let numbers = [
            1e300,
            1.5e-7,
            1.0 / 3.0,
            1e15,
            -0.0,
            -9999.9999,
            123_456_789.125,
            1e16,
        ];
        let mut cells = vec![Got::Text("n/a".into())];
        cells.extend(numbers.iter().map(|x| Got::Number(*x)));
        cells.push(Got::Days(2.0));
        let mixed = build(&cells);
        assert!(mixed.mixed);
        let texts: Vec<&str> = (0..cells.len())
            .map(|r| match mixed.column.get(r) {
                Some(Value::Str(s)) => s,
                other => panic!("row {r} holds {other:?}"),
            })
            .collect();
        assert_eq!(
            texts,
            [
                "n/a",
                "1e300",
                "1.5e-7",
                "0.3333333333333333",
                "1000000000000000",
                "0",
                "-9999.9999",
                "123456789.125",
                "1e16",
                "2",
            ]
        );
        for (text, x) in texts[1..=numbers.len()].iter().zip(numbers) {
            assert_eq!(text.parse::<f64>().unwrap(), x, "{text}");
        }
    }

    #[test]
    fn ranges_are_read_as_excel_writes_them() {
        assert_eq!(parse_range("A2:F500"), Some(((1, 0), Some((499, 5)))));
        assert_eq!(parse_range("$b$3"), Some(((2, 1), None)));
        assert_eq!(parse_range("F500:A2"), Some(((1, 0), Some((499, 5)))));
        assert_eq!(parse_range("XFD1048576"), Some(((1_048_575, 16_383), None)));
        assert_eq!(parse_range("XFE1"), None);
        assert_eq!(parse_range("A0"), None);
        assert_eq!(parse_range("2:3"), None);
        assert_eq!(parse_range("sheet"), None);
        assert_eq!(reference(1_048_575, 16_383), "XFD1048576");
        assert_eq!(reference(0, 26), "AA1");
    }

    #[test]
    fn lengths_of_time_are_read_as_opendocument_writes_them() {
        assert_eq!(iso_duration_micros("PT9H30M15.5S"), Some(34_215_500_000));
        assert_eq!(iso_duration_micros("P1DT2H"), Some(93_600_000_000));
        assert_eq!(iso_duration_micros("-PT1M"), Some(-60_000_000));
        assert_eq!(iso_duration_micros("9H"), None);
    }

    /// A workbook of Excel with one sheet, whose rows are these, as the format writes them.
    fn book(rows: &str) -> Vec<u8> {
        let sheet = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData>{rows}</sheetData></worksheet>"
        );
        let parts: [(&str, &str); 6] = [
            ("[Content_Types].xml", TYPES),
            ("_rels/.rels", RELS),
            ("xl/workbook.xml", WORKBOOK),
            ("xl/_rels/workbook.xml.rels", WORKBOOK_RELS),
            ("xl/worksheets/sheet1.xml", &sheet),
            ("xl/styles.xml", STYLES),
        ];
        let files: Vec<(&str, &[u8])> = parts
            .iter()
            .map(|(name, text)| (*name, text.as_bytes()))
            .collect();
        crate::packed::zip_of(&files).expect("a small workbook")
    }

    const TYPES: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/worksheets/sheet1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/></Types>";
    const RELS: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>";
    const WORKBOOK: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets><sheet name=\"Sheet1\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>";
    const WORKBOOK_RELS: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet1.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/></Relationships>";
    const STYLES: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><fonts count=\"1\"><font/></fonts><fills count=\"1\"><fill/></fills><borders count=\"1\"><border/></borders><cellStyleXfs count=\"1\"><xf/></cellStyleXfs><cellXfs count=\"2\"><xf numFmtId=\"0\"/><xf numFmtId=\"14\" applyNumberFormat=\"1\"/></cellXfs></styleSheet>";

    /// One row of a sheet: its number, and its cells, each a column letter and what is
    /// inside the cell's element.
    fn row(r: u32, cells: &[(&str, &str)]) -> String {
        let cells: String = cells
            .iter()
            .map(|(column, inside)| format!("<c r=\"{column}{r}\">{inside}</c>"))
            .collect();
        format!("<row r=\"{r}\">{cells}</row>")
    }

    fn ask(range: Option<&str>, na: &[&str]) -> Ask {
        Ask {
            sheet: None,
            range: range.map(str::to_owned),
            header: false,
            na: na.iter().map(|text| (*text).to_owned()).collect(),
        }
    }

    #[test]
    fn each_kind_of_workbook_and_each_refusal_has_its_words() {
        assert_eq!(
            [Kind::Xlsx, Kind::Xls, Kind::Xlsb, Kind::Ods].map(Kind::name),
            ["Excel", "Excel 97", "Excel binary", "OpenDocument"]
        );
        assert_eq!(
            WorkbookError::NotWorkbook("no parts".to_owned()).to_string(),
            "not a workbook (no parts)"
        );
        assert_eq!(
            WorkbookError::Password.to_string(),
            "a workbook protected by a password"
        );
        assert_eq!(
            WorkbookError::Range("A:".to_owned()).to_string(),
            "`A:` is not a range"
        );
        assert_eq!(
            WorkbookError::Damaged("a sheet ends early".to_owned()).to_string(),
            "a damaged workbook (a sheet ends early)"
        );
    }

    #[test]
    fn a_whole_number_is_an_int_up_to_the_last_one_an_int_holds() {
        // 2^63 is one more than an Int holds, and the number before it that a cell can
        // hold is 1,024 less.
        let top = 9_223_372_036_854_775_808.0_f64;
        let below = 9_223_372_036_854_774_784.0_f64;
        for beyond in [top, -top] {
            let built = build(&[Got::Number(beyond), Got::Number(1.0)]);
            assert_eq!(built.column.ty(), ColumnType::Float, "{beyond}");
            assert_eq!(built.column.get(0), Some(Value::Float(beyond)));
        }
        let built = build(&[Got::Number(below), Got::Number(-below)]);
        assert_eq!(built.column.ty(), ColumnType::Int);
        assert_eq!(
            built.column.get(0),
            Some(Value::Int(9_223_372_036_854_774_784))
        );
        assert_eq!(
            built.column.get(1),
            Some(Value::Int(-9_223_372_036_854_774_784))
        );
    }

    #[test]
    fn a_column_of_times_alone_holds_no_day_of_the_calendar() {
        // Serials below one are times of day. One is the calendar's first day, and a
        // column that holds it holds moments.
        let times = build(&[Got::Serial(0.5, false), Got::Serial(0.999, false)]);
        assert!(times.time_of_day);
        let moments = build(&[Got::Serial(0.5, false), Got::Serial(1.0, false)]);
        assert!(!moments.time_of_day);
        assert_eq!(moments.column.ty(), ColumnType::DateTime);
    }

    #[test]
    fn a_length_of_time_in_days_is_read_in_microseconds() {
        // A cell Excel shows as hours beyond 24 holds days: a day and a half, six hours,
        // and a millionth of a second.
        let built = build(&[
            Got::Days(1.5),
            Got::Days(0.25),
            Got::Empty,
            Got::Days(1.0 / 86_400_000_000.0),
        ]);
        assert_eq!(
            built.column.ty(),
            ColumnType::Opaque(crate::Opaque::Duration)
        );
        let shown: Vec<String> = (0..4)
            .map(|row| format!("{:?}", built.column.get(row)))
            .collect();
        assert_eq!(
            shown,
            [
                "Some(Opaque(\"1d 12:00\"))",
                "Some(Opaque(\"06:00\"))",
                "Some(Na)",
                "Some(Opaque(\"00:00:00.000001\"))"
            ]
        );
    }

    #[test]
    fn a_workbook_under_a_password_is_known_from_one_that_is_no_workbook() {
        // An OpenDocument file says in its list of parts that a part is encrypted.
        let manifest = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<manifest:manifest xmlns:manifest=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0\"><manifest:file-entry manifest:full-path=\"content.xml\" manifest:media-type=\"text/xml\"><manifest:encryption-data manifest:checksum-type=\"SHA1/1K\" manifest:checksum=\"x\"></manifest:encryption-data></manifest:file-entry></manifest:manifest>";
        let mime: &[u8] = b"application/vnd.oasis.opendocument.spreadsheet";
        let locked = crate::packed::zip_of(&[
            ("mimetype", mime),
            ("META-INF/manifest.xml", manifest.as_bytes()),
            ("content.xml", b"\x01\x02\x03"),
        ])
        .unwrap();
        assert_eq!(
            read(&locked, Kind::Ods, &ask(None, &[])).unwrap_err(),
            WorkbookError::Password
        );
        // The same file with nothing encrypted and no sheets inside is no workbook.
        let open = manifest.replace(
            "<manifest:encryption-data manifest:checksum-type=\"SHA1/1K\" manifest:checksum=\"x\"></manifest:encryption-data>",
            "",
        );
        let unlocked = crate::packed::zip_of(&[
            ("mimetype", mime),
            ("META-INF/manifest.xml", open.as_bytes()),
            ("content.xml", b"\x01\x02\x03"),
        ])
        .unwrap();
        let refused = read(&unlocked, Kind::Ods, &ask(None, &[])).unwrap_err();
        assert_ne!(refused, WorkbookError::Password);
        assert!(matches!(
            read(b"id,x\n1,2\n", Kind::Xlsx, &ask(None, &[])).unwrap_err(),
            WorkbookError::NotWorkbook(_)
        ));
    }

    /// A workbook of several sheets: each a name, the part that holds it, and its rows. The
    /// parts stand in the archive in the order given, whatever the order of the sheets.
    fn book_of(sheets: &[(&str, &str, &str)], archive_order: &[usize]) -> Vec<u8> {
        let workbook = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets>{}</sheets></workbook>",
            sheets
                .iter()
                .enumerate()
                .map(|(i, (name, _, _))| format!(
                    "<sheet name=\"{name}\" sheetId=\"{}\" r:id=\"rId{}\"/>",
                    i + 1,
                    i + 1
                ))
                .collect::<String>()
        );
        let rels = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{}</Relationships>",
            sheets
                .iter()
                .enumerate()
                .map(|(i, (_, part, _))| format!(
                    "<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"{part}\"/>",
                    i + 1
                ))
                .collect::<String>()
        );
        let texts: Vec<(String, String)> = archive_order
            .iter()
            .map(|&i| {
                let (_, part, rows) = sheets[i];
                (
                    format!("xl/{}", part.trim_start_matches("/xl/")),
                    format!(
                        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData>{rows}</sheetData></worksheet>"
                    ),
                )
            })
            .collect();
        let mut files: Vec<(&str, &[u8])> = vec![
            ("[Content_Types].xml", TYPES.as_bytes()),
            ("_rels/.rels", RELS.as_bytes()),
        ];
        // A sheet before the workbook's own parts, and the rest after them.
        files.push((&texts[0].0, texts[0].1.as_bytes()));
        files.push(("xl/workbook.xml", workbook.as_bytes()));
        files.push(("xl/_rels/workbook.xml.rels", rels.as_bytes()));
        for (name, text) in &texts[1..] {
            files.push((name, text.as_bytes()));
        }
        crate::packed::zip_of(&files).expect("a small workbook")
    }

    /// The cells of a table, row by row, each as its debug text.
    fn cells(table: &Table) -> Vec<Vec<String>> {
        (0..table.rows())
            .map(|row| {
                table
                    .columns()
                    .map(|(_, column)| format!("{:?}", column.get(row)))
                    .collect()
            })
            .collect()
    }

    #[test]
    fn a_sheet_whose_rows_are_not_numbered_in_digits_is_read_by_their_place() {
        let number = |n: u32| format!("<v>{n}</v>");
        // The sheet as the format says it, and as three writers write it: the row's number
        // with an exponent and each cell's reference in digits; no reference on any cell;
        // and the row of each reference with an exponent too.
        let plain: String = (1..=12)
            .map(|r| row(r, &[("A", &number(r)), ("C", &number(r * 10))]))
            .collect();
        let exponent = |r: u32| {
            if r < 10 {
                r.to_string()
            } else {
                format!("{}e1", f64::from(r) / 10.0)
            }
        };
        let rows: String = (1..=12)
            .map(|r| {
                format!(
                    "<row r=\"{}\"><c r=\"A{r}\"><v>{r}</v></c><c r=\"C{r}\"><v>{}</v></c></row>",
                    exponent(r),
                    r * 10
                )
            })
            .collect();
        let alone: String = (1..=12)
            .map(|r| {
                format!(
                    "<row r=\"{}\"><c><v>{r}</v></c><c/><c><v>{}</v></c></row>",
                    exponent(r),
                    r * 10
                )
            })
            .collect();
        let both: String = (1..=12)
            .map(|r| {
                format!(
                    "<row r=\"{0}\"><c r=\"A{0}\"><v>{r}</v></c><c r=\"C{0}\"><v>{1}</v></c></row>",
                    exponent(r),
                    r * 10
                )
            })
            .collect();
        assert!(rows.contains("<row r=\"1e1\">") && rows.contains("<row r=\"1.2e1\">"));
        let wanted = read(&book(&plain), Kind::Xlsx, &ask(None, &[])).unwrap();
        assert_eq!(wanted.facts.by_place, None);
        assert_eq!(wanted.facts.range, "A1:C12");
        for (sheet, rows_by_place, cells_by_place, first_cell) in
            [(&rows, 3, 0, ""), (&alone, 3, 0, ""), (&both, 3, 6, "A1e1")]
        {
            let read = read(&book(sheet), Kind::Xlsx, &ask(None, &[])).unwrap();
            assert_eq!(cells(&read.table), cells(&wanted.table));
            assert_eq!(read.facts.range, "A1:C12");
            assert_eq!(
                read.facts.by_place,
                Some(ByPlace {
                    rows: rows_by_place,
                    cells: cells_by_place,
                    first_row: "1e1".to_owned(),
                    first_cell: first_cell.to_owned(),
                })
            );
            // A range and a header are read from the sheet so numbered.
            let part = super::read(
                &book(sheet),
                Kind::Xlsx,
                &Ask {
                    header: true,
                    ..ask(Some("A9:C12"), &[])
                },
            )
            .unwrap();
            assert_eq!(
                part.facts.names,
                Some(vec!["9".to_owned(), String::new(), "90".to_owned()])
            );
            assert_eq!(part.table.rows(), 3);
            assert_eq!(cells(&part.table)[2], cells(&wanted.table)[11]);
            // What the call asks wrongly is still the call's fault.
            assert_eq!(
                super::read(&book(sheet), Kind::Xlsx, &ask(Some("9:"), &[])).unwrap_err(),
                WorkbookError::Range("9:".to_owned())
            );
        }

        // A row with no number after one in digits, and a gap the digits leave, are kept as
        // the spreadsheet crate reads them: the row after row 5 is row 6.
        let gap = "<row r=\"1e0\"><c><v>1</v></c></row><row r=\"5\"><c><v>5</v></c></row><row r=\"6.0\"><c><v>6</v></c></row><row><c><v>7</v></c></row>";
        let read_gap = read(&book(gap), Kind::Xlsx, &ask(None, &[])).unwrap();
        assert_eq!(read_gap.facts.range, "A1:A7");
        assert_eq!(read_gap.facts.by_place.as_ref().map(|b| b.rows), Some(2));
        assert_eq!(
            cells(&read_gap.table).concat(),
            [
                "Some(Int(1))",
                "Some(Na)",
                "Some(Na)",
                "Some(Na)",
                "Some(Int(5))",
                "Some(Int(6))",
                "Some(Int(7))"
            ]
        );

        // The formulas of such a sheet are found, and its merged area.
        let formulas = "<row r=\"1e0\"><c r=\"A1\"><v>2</v></c><c r=\"B1\"><f>A1*2</f><v>4</v></c></row><row r=\"2e0\"><c r=\"A2\"><v>3</v></c><c r=\"B2\"><f>A2*2</f></c></row>";
        let read_formulas = read(&book(formulas), Kind::Xlsx, &ask(None, &[])).unwrap();
        assert_eq!(read_formulas.facts.formulas, 2);
        assert_eq!(read_formulas.facts.formulas_without_value, 1);

        // A sheet that cannot be read by place either is refused for what stops the second
        // reading: a reference with a `$` (24 in hexadecimal), which is no row's number,
        // and not for the `e` (65) of the row's number, which is read by its place.
        let dollar = "<row r=\"1e0\"><c r=\"$A$1\"><v>1</v></c></row>";
        let refused = read(&book(dollar), Kind::Xlsx, &ask(None, &[])).unwrap_err();
        assert_eq!(
            refused,
            WorkbookError::Damaged(
                "Xlsx error: Expecting alphanumeric character, got 24".to_owned()
            )
        );
        // And a sheet stopped at such a reference with every row in digits is not rewritten.
        let dollar = "<row r=\"1\"><c r=\"$A$1\"><v>1</v></c></row>";
        assert!(matches!(
            read(&book(dollar), Kind::Xlsx, &ask(None, &[])).unwrap_err(),
            WorkbookError::Damaged(_)
        ));
    }

    #[test]
    fn the_sheet_read_by_place_is_the_one_asked_for_whatever_the_order_of_the_parts() {
        let good = row(1, &[("A", "<v>1</v>")]);
        let four = "<row r=\"1e0\"><c r=\"A1\"><v>40</v></c></row><row r=\"2e0\"><c r=\"A2e0\"><v>41</v></c></row>";
        let nine = "<row r=\"1e0\"><c r=\"A1\"><v>90</v></c></row><row r=\"2e0\"><c r=\"A2\"><v>91</v></c></row><row r=\"3e0\"><c r=\"A3\"><v>92</v></c></row>";
        // The sheets' parts are named against their order, one with a path from the root of
        // the archive, and stand in the archive in another order again.
        let sheets = [
            ("first", "worksheets/sheet3.xml", good.as_str()),
            ("second", "worksheets/sheet1.xml", four),
            ("third", "/xl/worksheets/sheet2.xml", nine),
        ];
        for order in [[0, 1, 2], [2, 0, 1], [1, 2, 0]] {
            let file = book_of(&sheets, &order);
            for (sheet, values, by_place) in [
                (Sheet::Name("first".to_owned()), vec![1], None),
                (Sheet::Number(2), vec![40, 41], Some((2, 1))),
                (
                    Sheet::Name("third".to_owned()),
                    vec![90, 91, 92],
                    Some((3, 0)),
                ),
                (Sheet::Number(3), vec![90, 91, 92], Some((3, 0))),
            ] {
                let read = read(
                    &file,
                    Kind::Xlsx,
                    &Ask {
                        sheet: Some(sheet.clone()),
                        ..ask(None, &[])
                    },
                )
                .unwrap_or_else(|e| panic!("{sheet:?} in {order:?}: {e}"));
                let column = read.table.column("v1").unwrap();
                let got: Vec<i64> = (0..column.len())
                    .map(|row| match column.get(row) {
                        Some(Value::Int(v)) => v,
                        other => panic!("{other:?}"),
                    })
                    .collect();
                assert_eq!(got, values, "{sheet:?} in {order:?}");
                assert_eq!(
                    read.facts.by_place.map(|b| (b.rows, b.cells)),
                    by_place,
                    "{sheet:?} in {order:?}"
                );
                assert_eq!(read.facts.sheets, ["first", "second", "third"]);
            }
            // A sheet that is not there is still the call's fault.
            assert!(matches!(
                read(
                    &file,
                    Kind::Xlsx,
                    &Ask {
                        sheet: Some(Sheet::Number(4)),
                        ..ask(None, &[])
                    }
                ),
                Err(WorkbookError::NoSheet { .. })
            ));
        }
    }

    #[test]
    fn the_rectangle_read_is_that_of_the_cells_with_a_value() {
        let number = |n: &str| format!("<v>{n}</v>");
        let empty_text = "<is><t></t></is>";
        // Values in B2:D3, and a cell of empty text far to the right and below, which is no
        // value and does not widen the rectangle.
        let rows = [
            row(
                2,
                &[
                    ("B", &number("1")),
                    ("C", &number("5")),
                    ("D", &number("-99")),
                ],
            ),
            row(
                3,
                &[
                    ("B", &number("2")),
                    ("C", &number("6")),
                    ("D", &number("4")),
                ],
            ),
        ]
        .concat()
            + "<row r=\"9\"><c r=\"H9\" t=\"inlineStr\">"
            + empty_text
            + "</c></row>";
        let got = read(&book(&rows), Kind::Xlsx, &ask(None, &["-99"])).unwrap();
        assert_eq!(got.facts.range, "B2:D3");
        assert_eq!((got.table.rows(), got.table.names().len()), (2, 3));
        // A value read as missing is counted for its variable, the third of the rectangle,
        // whose first column is the sheet's second.
        assert_eq!(got.facts.na_cells, [(2, 1)]);
        // A sheet of no values has no rectangle, no variables and no rows.
        let nothing = read(&book(""), Kind::Xlsx, &ask(None, &[])).unwrap();
        assert_eq!(nothing.facts.range, "");
        assert_eq!((nothing.table.rows(), nothing.table.names().len()), (0, 0));
    }

    #[test]
    fn the_formulas_counted_are_those_of_the_cells_read() {
        let formula = |value: &str| format!("<f>1+1</f><v>{value}</v>");
        let plain = "<v>7</v>";
        // The rectangle asked for is B2:C3. A formula stands in two of its corners, and in
        // four cells outside it: above, below, to the left and to the right.
        let rows = [
            row(1, &[("A", plain), ("B", &formula("2")), ("C", plain)]),
            row(
                2,
                &[
                    ("A", &formula("2")),
                    ("B", &formula("2")),
                    ("C", plain),
                    ("D", &formula("2")),
                ],
            ),
            row(3, &[("A", plain), ("B", plain), ("C", &formula("2"))]),
            row(4, &[("B", &formula("2")), ("C", plain)]),
        ]
        .concat();
        let file = book(&rows);
        let got = read(&file, Kind::Xlsx, &ask(Some("B2:C3"), &[])).unwrap();
        assert_eq!(got.facts.range, "B2:C3");
        assert_eq!(got.facts.formulas, 2);
        assert_eq!(got.facts.formulas_without_value, 0);
        // The whole sheet has its six.
        let whole = read(&file, Kind::Xlsx, &ask(None, &[])).unwrap();
        assert_eq!(whole.facts.range, "A1:D4");
        assert_eq!(whole.facts.formulas, 6);
    }
}
