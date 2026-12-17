//! A table written as a Stata file, `.dta` (Language Reference, section 6.1, "Saving";
//! release 0.11.0, step 22; zeff_open_decisions.md, #411).
//!
//! Six versions of the format are written, the six R's `haven` writes: 113 (Stata 8 and 9),
//! 114 (Stata 10 and 11), 115 (Stata 12), 117 (Stata 13), 118 (Stata 14 and later, the
//! default) and 119 (Stata 15 and later, for more than 32,767 variables). The first three
//! are one layout of fixed fields, the last three one layout of named sections. Versions
//! before 118 hold text in Windows-1252, the later ones in UTF-8.
//!
//! Every setting is fixed here, so that the same table gives the same bytes on every machine:
//! the least significant byte first, no time stamp, no data label, each column in the
//! smallest storage type that holds its values.
//!
//! [`check`] says what the file cannot hold before anything is written, and what it holds
//! otherwise than the frame does. [`write`] gives the bytes. Nothing here writes a file.

use crate::column::{Column, ColumnType};
use crate::declaration::{Frequency, Opaque};
use crate::metadata::MetadataKey;
use crate::table::Table;
use std::collections::HashSet;

/// The versions of the format that are written.
pub const VERSIONS: [u16; 6] = [113, 114, 115, 117, 118, 119];
/// The version written when none is asked for.
pub const DEFAULT_VERSION: u16 = 118;
/// The characters of a variable's name.
pub const MAX_NAME: usize = 32;
/// The characters of a variable's label.
pub const MAX_LABEL: usize = 80;
/// The bytes of the text of one value label.
pub const MAX_VALUE_LABEL: usize = 32_000;

/// The days from 1 January 1960, where Stata begins its count, to 1 January 1970.
const DAYS_1960: i64 = 3_653;
const MILLIS_1960: i64 = DAYS_1960 * 86_400_000;
/// The first and the last day of the calendar Stata's dates cover, years 100 to 9999, in days
/// since 1970.
const FIRST_DAY: i64 = -683_003;
const LAST_DAY: i64 = 2_932_896;
/// The largest whole number a double holds exactly, 2^53.
const EXACT: i64 = 1 << 53;
/// The smallest double that Stata reads as a missing value, 2^1023, which is also the bits of
/// its `.`. Every double from it upwards is a missing value of some letter.
const MISSING_DOUBLE: u64 = 0x7FE0_0000_0000_0000;
/// The ranges of the three whole-number types, and the value of `.` in each.
const BYTE: (i64, i64, i64) = (-127, 100, 101);
const INT: (i64, i64, i64) = (-32_767, 32_740, 32_741);
const LONG: (i64, i64, i64) = (-2_147_483_647, 2_147_483_620, 2_147_483_621);

/// Why a Stata file cannot hold a table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// A column of a kind the format has no type for: a list, a record, bytes and the other
    /// opaque kinds, among them a Period by ISO week or by fiscal year.
    Kind { column: String, kind: String },
    /// More variables than the version holds.
    Columns { n: usize, max: usize },
    /// More rows than the version counts.
    Rows { n: usize, max: usize },
    /// A text longer than a version before 117 holds: the column, the row (from 1) and its
    /// length in bytes.
    Text {
        column: String,
        row: usize,
        length: usize,
        max: usize,
    },
    /// A text with a NUL character, where a Stata text ends.
    Nul { column: String, row: usize },
    /// A character that Windows-1252 lacks, in a version before 118: in a value (the row,
    /// from 1), in a variable's label or in the label of a value (no row).
    Character {
        column: String,
        row: Option<usize>,
        character: char,
    },
    /// The label of a value longer than the format holds, in bytes.
    ValueLabel { column: String, length: usize },
}

/// What the file holds otherwise than the frame, by column, in the order of the columns.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Departures {
    /// The names Stata cannot hold, each with the name written in its place.
    pub renamed: Vec<(String, String)>,
    /// Numbers a Stata double cannot hold, written as `.`: an infinity, and a number from
    /// 2^1023 upwards, where Stata keeps its missing values.
    pub not_held: Vec<(String, usize)>,
    /// Whole numbers beyond 2^53 in size, written as the nearest double.
    pub inexact: Vec<(String, usize)>,
    /// Missing texts, written as empty texts: a Stata text has no missing value.
    pub missing_text: Vec<(String, usize)>,
    /// The columns of datetimes, written as clock times in UTC: Stata keeps no time zone.
    pub datetimes: Vec<String>,
    /// Datetimes with a part finer than a millisecond, rounded to the millisecond.
    pub rounded: Vec<(String, usize)>,
    /// Days outside the years 100 to 9999, the calendar Stata's dates cover, written as the
    /// day counts they are.
    pub out_of_calendar: Vec<(String, usize)>,
    /// The variable labels cut to the 80 characters the format holds.
    pub labels_cut: Vec<String>,
    /// The columns some or all of whose value labels are not written: Stata labels whole
    /// numbers alone.
    pub value_labels_dropped: Vec<String>,
    /// The ordered categories and those with contrasts, neither of which the format keeps.
    pub category_settings: Vec<String>,
    /// The columns whose missing values had codes when they were read (`missing_codes`): each
    /// is written as `.`.
    pub missing_codes: Vec<String>,
    /// Whether the frame is a panel, which the file does not say.
    pub panel: bool,
}

/// How a column is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Storage {
    Byte,
    Int,
    Long,
    Double,
    /// A text of at most so many bytes.
    Str(u16),
    /// A text of any length, kept after the data (from version 117).
    StrL,
}

/// The values of a column as they are written.
enum Values {
    Whole(Vec<Option<i64>>),
    Real(Vec<Option<f64>>),
    Text(Vec<Vec<u8>>),
}

/// A column as it is written.
struct Planned {
    name: String,
    storage: Storage,
    format: String,
    label: Vec<u8>,
    /// The labels of its values, by code, in the order of the codes.
    value_labels: Vec<(i32, Vec<u8>)>,
    values: Values,
}

/// The sizes of a version's fields.
#[derive(Clone, Copy)]
struct Layout {
    version: u16,
}

impl Layout {
    /// Named sections, from version 117.
    fn tagged(self) -> bool {
        self.version >= 117
    }
    fn utf8(self) -> bool {
        self.version >= 118
    }
    fn name_field(self) -> usize {
        if self.utf8() { 129 } else { 33 }
    }
    fn format_field(self) -> usize {
        match self.version {
            113 => 12,
            114 | 115 | 117 => 49,
            _ => 57,
        }
    }
    fn label_field(self) -> usize {
        if self.utf8() { 321 } else { 81 }
    }
    fn max_str(self) -> usize {
        if self.tagged() { 2_045 } else { 244 }
    }
    fn max_columns(self) -> usize {
        if self.version == 119 { 120_000 } else { 32_767 }
    }
    fn max_rows(self) -> usize {
        if self.version >= 118 {
            usize::MAX
        } else {
            2_147_483_647
        }
    }
}

/// The bytes of Windows-1252 from 0x80 to 0x9F, as code points; 0 where the page has none.
pub(crate) const HIGH_1252: [u32; 32] = [
    0x20AC, 0, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039,
    0x0152, 0, 0x017D, 0, 0, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x02DC,
    0x2122, 0x0161, 0x203A, 0x0153, 0, 0x017E, 0x0178,
];

/// A character as its byte of Windows-1252, or `None` where the page lacks it. The five bytes
/// the page leaves without a character (0x81, 0x8D, 0x8F, 0x90 and 0x9D) stand for none.
pub fn windows_1252(c: char) -> Option<u8> {
    let code = c as u32;
    match code {
        0..=0x7F | 0xA0..=0xFF => Some(code as u8),
        _ => HIGH_1252
            .iter()
            .position(|&high| high == code)
            .map(|at| 0x80 + at as u8),
    }
}

/// A text as the version holds it: UTF-8 from 118, Windows-1252 before. The error is the
/// first character Windows-1252 lacks.
fn encoded(text: &str, layout: Layout) -> Result<Vec<u8>, char> {
    if layout.utf8() {
        return Ok(text.as_bytes().to_vec());
    }
    text.chars().map(|c| windows_1252(c).ok_or(c)).collect()
}

/// The words Stata keeps for itself, which no variable may be named.
const RESERVED: [&str; 20] = [
    "_all", "_b", "byte", "_coef", "_cons", "double", "float", "if", "in", "int", "long", "_n",
    "_N", "_pi", "_pred", "_rc", "_skip", "strL", "using", "with",
];

fn reserved(name: &str) -> bool {
    RESERVED.contains(&name)
        || name
            .strip_prefix("str")
            .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
}

/// Whether Stata takes a character in a name: a letter, a digit or `_`. Before version 118
/// the letters are the 26 of ASCII.
fn name_character(c: char, utf8: bool) -> bool {
    c == '_' || c.is_ascii_alphanumeric() || (utf8 && c.is_alphanumeric())
}

/// The name as Stata takes it, before it is made unlike the others: every character it does
/// not take is `_`, a first digit and a reserved word have `_` before them, and it is cut to
/// 32 characters.
fn valid_name(name: &str, utf8: bool) -> String {
    let mut out: String = name
        .chars()
        .map(|c| if name_character(c, utf8) { c } else { '_' })
        .collect();
    if out.chars().next().is_none_or(char::is_numeric) {
        out.insert(0, '_');
    }
    let mut out: String = out.chars().take(MAX_NAME).collect();
    if reserved(&out) {
        out.insert(0, '_');
        out = out.chars().take(MAX_NAME).collect();
    }
    out
}

/// The names of the variables as the file has them, each unlike the others. A name Stata
/// takes as it is keeps it. Another is changed, and where the change gives a name already
/// there it ends in `_2`, `_3` and so on.
pub fn stata_names(names: &[String], version: u16) -> Vec<String> {
    let utf8 = version >= 118;
    let valid: Vec<String> = names.iter().map(|name| valid_name(name, utf8)).collect();
    let mut taken: HashSet<String> = names
        .iter()
        .zip(&valid)
        .filter(|(name, valid)| name == valid)
        .map(|(name, _)| name.clone())
        .collect();
    let mut out = Vec::with_capacity(names.len());
    for (name, valid) in names.iter().zip(valid) {
        if *name == valid {
            out.push(valid);
            continue;
        }
        let mut candidate = valid.clone();
        let mut n = 1_usize;
        while taken.contains(&candidate) {
            n += 1;
            let suffix = format!("_{n}");
            let kept = MAX_NAME - suffix.len();
            candidate = valid.chars().take(kept).collect::<String>() + &suffix;
        }
        taken.insert(candidate.clone());
        out.push(candidate);
    }
    out
}

/// What a display format is for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Family {
    Number,
    Text,
    /// A format of dates and times that begins so: `%td`, `%tc`, `%ty`, `%tq`, `%tm`.
    Time(&'static str),
}

/// Whether a format written `%9.2f`, `%-12.0gc` or `%05.1e` is one of numbers.
fn number_format(format: &str) -> bool {
    let Some(rest) = format.strip_prefix('%') else {
        return false;
    };
    let rest = rest.strip_prefix('-').unwrap_or(rest);
    let rest = rest.strip_suffix('c').unwrap_or(rest);
    let Some(body) = rest
        .strip_suffix('g')
        .or_else(|| rest.strip_suffix('f'))
        .or_else(|| rest.strip_suffix('e'))
    else {
        return false;
    };
    let (width, decimals) = match body.split_once(['.', ',']) {
        Some((width, decimals)) => (width, decimals),
        None => return false,
    };
    !width.is_empty()
        && !decimals.is_empty()
        && width.bytes().all(|b| b.is_ascii_digit())
        && decimals.bytes().all(|b| b.is_ascii_digit())
}

/// Whether a format written `%9s`, `%-20s` or `%~12s` is one of text.
fn text_format(format: &str) -> bool {
    let Some(rest) = format.strip_prefix('%') else {
        return false;
    };
    let rest = rest.strip_prefix(['-', '~']).unwrap_or(rest);
    rest.strip_suffix('s')
        .is_some_and(|width| !width.is_empty() && width.bytes().all(|b| b.is_ascii_digit()))
}

/// The display format a column carries (`format`, from the Stata or SPSS file it was read
/// from), where it is one of the family the column is written in and the version's field
/// holds it.
fn carried_format(column: &Column, family: Family, layout: Layout) -> Option<String> {
    let format = column.metadata().get(MetadataKey::Format)?;
    let fits = format.is_ascii()
        && format.len() < layout.format_field()
        && !format.bytes().any(|b| b < 0x20)
        && match family {
            Family::Number => number_format(format),
            Family::Text => text_format(format),
            Family::Time(prefix) => format.starts_with(prefix),
        };
    fits.then(|| format.to_owned())
}

/// The smallest whole-number type that holds every value, or a double where one is beyond a
/// long.
fn whole_storage(values: &[Option<i64>]) -> Storage {
    let mut low = 0_i64;
    let mut high = 0_i64;
    for value in values.iter().flatten() {
        low = low.min(*value);
        high = high.max(*value);
    }
    let within = |(least, most, _): (i64, i64, i64)| low >= least && high <= most;
    if within(BYTE) {
        Storage::Byte
    } else if within(INT) {
        Storage::Int
    } else if within(LONG) {
        Storage::Long
    } else {
        Storage::Double
    }
}

fn default_format(storage: Storage) -> String {
    match storage {
        Storage::Byte | Storage::Int => "%8.0g".to_owned(),
        Storage::Long => "%12.0g".to_owned(),
        Storage::Double => "%10.0g".to_owned(),
        Storage::Str(width) => format!("%{}s", width.max(9)),
        Storage::StrL => "%9s".to_owned(),
    }
}

/// The code of a value label as the frame writes it: a whole number a long holds, or `.` and
/// `.a` to `.z`, the missing values Stata labels too.
fn label_code(code: &str) -> Option<i32> {
    let code = code.trim();
    if let Ok(whole) = code.parse::<i64>() {
        return (LONG.0..=LONG.1).contains(&whole).then_some(whole as i32);
    }
    match code.as_bytes() {
        [b'.'] => Some(LONG.2 as i32),
        [b'.', letter @ b'a'..=b'z'] => Some(LONG.2 as i32 + 1 + i32::from(letter - b'a')),
        _ => None,
    }
}

/// Milliseconds from microseconds, the half rounded away from zero, and whether anything was
/// rounded.
fn millis(micros: i64) -> (i64, bool) {
    let whole = micros.div_euclid(1000);
    let part = micros.rem_euclid(1000);
    let up = if micros >= 0 { part >= 500 } else { part > 500 };
    (whole + i64::from(up), part != 0)
}

/// How each column is written, and what the file holds otherwise than the frame.
fn plan(table: &Table, version: u16) -> Result<(Vec<Planned>, Departures), Refusal> {
    let layout = Layout { version };
    if table.n_cols() > layout.max_columns() {
        return Err(Refusal::Columns {
            n: table.n_cols(),
            max: layout.max_columns(),
        });
    }
    if table.rows() > layout.max_rows() {
        return Err(Refusal::Rows {
            n: table.rows(),
            max: layout.max_rows(),
        });
    }
    let mut out = Departures {
        panel: table.metadata().panel.is_some(),
        ..Departures::default()
    };
    let names = stata_names(table.names(), version);
    let mut planned = Vec::with_capacity(table.n_cols());
    for ((name, column), stata_name) in table.columns().zip(names) {
        if *name != stata_name {
            out.renamed.push((name.clone(), stata_name.clone()));
        }
        let character = |row: Option<usize>, character: char| Refusal::Character {
            column: name.clone(),
            row,
            character,
        };
        let mut value_labels: Vec<(i32, Vec<u8>)> = Vec::new();
        let mut labelled = false;
        let (values, family) = match column.ty() {
            ColumnType::Bool => (
                Values::Whole(
                    column
                        .as_bools()
                        .into_iter()
                        .flatten()
                        .map(|b| b.map(i64::from))
                        .collect(),
                ),
                Family::Number,
            ),
            ColumnType::Int => (
                Values::Whole(column.as_ints().into_iter().flatten().collect()),
                Family::Number,
            ),
            ColumnType::Float => {
                let mut not_held = 0;
                let values = column
                    .as_floats()
                    .into_iter()
                    .flatten()
                    .map(|x| {
                        x.filter(|x| {
                            let held = x.is_finite() && (*x <= 0.0 || x.to_bits() < MISSING_DOUBLE);
                            not_held += usize::from(!held);
                            held
                        })
                    })
                    .collect();
                if not_held > 0 {
                    out.not_held.push((name.clone(), not_held));
                }
                (Values::Real(values), Family::Number)
            }
            ColumnType::Date => {
                let mut outside = 0;
                let values = column
                    .as_dates()
                    .into_iter()
                    .flatten()
                    .map(|d| {
                        d.map(|d| {
                            let d = i64::from(d);
                            outside += usize::from(!(FIRST_DAY..=LAST_DAY).contains(&d));
                            d + DAYS_1960
                        })
                    })
                    .collect();
                if outside > 0 {
                    out.out_of_calendar.push((name.clone(), outside));
                }
                (Values::Whole(values), Family::Time("%td"))
            }
            ColumnType::DateTime => {
                let mut rounded = 0;
                let mut outside = 0;
                let values = column
                    .as_datetimes()
                    .into_iter()
                    .flatten()
                    .map(|t| {
                        t.map(|t| {
                            let (ms, cut) = millis(t);
                            rounded += usize::from(cut);
                            let day = ms.div_euclid(86_400_000);
                            outside += usize::from(!(FIRST_DAY..=LAST_DAY).contains(&day));
                            (ms + MILLIS_1960) as f64
                        })
                    })
                    .collect();
                out.datetimes.push(name.clone());
                if rounded > 0 {
                    out.rounded.push((name.clone(), rounded));
                }
                if outside > 0 {
                    out.out_of_calendar.push((name.clone(), outside));
                }
                (Values::Real(values), Family::Time("%tc"))
            }
            ColumnType::Category => {
                for (at, level) in column.levels().unwrap_or_default().iter().enumerate() {
                    value_labels.push((
                        at as i32 + 1,
                        encoded(level, layout).map_err(|c| character(None, c))?,
                    ));
                }
                labelled = true;
                if column.is_ordered() || column.contrast() != Some(crate::Contrast::default()) {
                    out.category_settings.push(name.clone());
                }
                (
                    Values::Whole(
                        column
                            .as_codes()
                            .into_iter()
                            .flatten()
                            .map(|code| code.map(|code| i64::from(code) + 1))
                            .collect(),
                    ),
                    Family::Number,
                )
            }
            ColumnType::Str => {
                let mut texts = Vec::with_capacity(column.len());
                let mut missing = 0;
                for (row, text) in column.as_strs().into_iter().flatten().enumerate() {
                    let text = text.unwrap_or_else(|| {
                        missing += 1;
                        ""
                    });
                    if text.contains('\0') {
                        return Err(Refusal::Nul {
                            column: name.clone(),
                            row: row + 1,
                        });
                    }
                    texts.push(encoded(text, layout).map_err(|c| character(Some(row + 1), c))?);
                }
                if missing > 0 {
                    out.missing_text.push((name.clone(), missing));
                }
                (Values::Text(texts), Family::Text)
            }
            ColumnType::Opaque(Opaque::Period(frequency)) => {
                let (shift, prefix) = match frequency {
                    Frequency::Year => (1_970, "%ty"),
                    Frequency::Quarter => (40, "%tq"),
                    Frequency::Month => (120, "%tm"),
                    Frequency::Day => (DAYS_1960, "%td"),
                    Frequency::Week => {
                        return Err(Refusal::Kind {
                            column: name.clone(),
                            kind: "Period by week".to_owned(),
                        });
                    }
                    Frequency::FiscalYear { .. } => {
                        return Err(Refusal::Kind {
                            column: name.clone(),
                            kind: "Period by fiscal year".to_owned(),
                        });
                    }
                };
                (
                    Values::Whole(
                        column
                            .as_periods()
                            .into_iter()
                            .flatten()
                            .map(|count| count.map(|count| count.saturating_add(shift)))
                            .collect(),
                    ),
                    Family::Time(prefix),
                )
            }
            ColumnType::Opaque(kind) => {
                return Err(Refusal::Kind {
                    column: name.clone(),
                    kind: kind.name().to_owned(),
                });
            }
        };
        let storage = match &values {
            Values::Whole(values) => whole_storage(values),
            Values::Real(_) => Storage::Double,
            Values::Text(texts) => {
                let longest = texts.iter().map(Vec::len).max().unwrap_or(0);
                if longest <= layout.max_str() {
                    Storage::Str(longest.max(1) as u16)
                } else if layout.tagged() {
                    Storage::StrL
                } else {
                    let row = texts
                        .iter()
                        .position(|t| t.len() > layout.max_str())
                        .unwrap_or(0);
                    return Err(Refusal::Text {
                        column: name.clone(),
                        row: row + 1,
                        length: longest,
                        max: layout.max_str(),
                    });
                }
            }
        };
        // A whole number beyond a long is written as a double, the nearest one where it is
        // beyond 2^53.
        let values = match values {
            Values::Whole(whole) if storage == Storage::Double => {
                let inexact = whole
                    .iter()
                    .flatten()
                    .filter(|v| !(-EXACT..=EXACT).contains(*v))
                    .count();
                if inexact > 0 {
                    out.inexact.push((name.clone(), inexact));
                }
                Values::Real(whole.into_iter().map(|v| v.map(|v| v as f64)).collect())
            }
            other => other,
        };
        // The labels of values: of a category its levels, of whole numbers those the frame
        // carries, each code a whole number.
        if let Some(pairs) = column.metadata().value_labels()
            && !labelled
        {
            let whole = matches!(column.ty(), ColumnType::Int | ColumnType::Bool)
                && matches!(storage, Storage::Byte | Storage::Int | Storage::Long);
            let mut dropped = !whole && !pairs.is_empty();
            if whole {
                let truth = column.ty() == ColumnType::Bool;
                for (code, text) in &pairs {
                    // True and false are written as 1 and 0, and their labels with them.
                    let code = match code.trim() {
                        "true" if truth => Some(1),
                        "false" if truth => Some(0),
                        code => label_code(code),
                    };
                    match code {
                        Some(code) if !value_labels.iter().any(|(c, _)| *c == code) => {
                            value_labels.push((
                                code,
                                encoded(text, layout).map_err(|c| character(None, c))?,
                            ));
                        }
                        Some(_) => {}
                        None => dropped = true,
                    }
                }
                value_labels.sort_by_key(|(code, _)| *code);
            }
            if dropped {
                out.value_labels_dropped.push(name.clone());
            }
        }
        if let Some((_, text)) = value_labels
            .iter()
            .find(|(_, text)| text.len() > MAX_VALUE_LABEL)
        {
            return Err(Refusal::ValueLabel {
                column: name.clone(),
                length: text.len(),
            });
        }
        let label = column.metadata().get(MetadataKey::Label).unwrap_or("");
        if label.chars().count() > MAX_LABEL {
            out.labels_cut.push(name.clone());
        }
        let label: String = label.chars().take(MAX_LABEL).collect();
        let label = encoded(&label, layout).map_err(|c| character(None, c))?;
        if column.metadata().get(MetadataKey::MissingCodes).is_some() && column.n_missing() > 0 {
            out.missing_codes.push(name.clone());
        }
        let format = carried_format(column, family, layout).unwrap_or_else(|| match family {
            Family::Time(prefix) => prefix.to_owned(),
            _ => default_format(storage),
        });
        planned.push(Planned {
            name: stata_name,
            storage,
            format,
            label,
            value_labels,
            values,
        });
    }
    Ok((planned, out))
}

/// Whether a Stata file of the version can hold the table, and what it holds otherwise.
pub fn check(table: &Table, version: u16) -> Result<Departures, Refusal> {
    plan(table, version).map(|(_, departures)| departures)
}

/// Bytes in a field of a fixed size, the rest of it zeros. The text is shorter than the
/// field by construction.
fn field(out: &mut Vec<u8>, bytes: &[u8], size: usize) {
    let kept = bytes.len().min(size - 1);
    out.extend_from_slice(&bytes[..kept]);
    out.resize(out.len() + size - kept, 0);
}

/// The code of a storage type in the list of types.
fn type_code(storage: Storage, layout: Layout) -> u16 {
    match (storage, layout.tagged()) {
        (Storage::Byte, false) => 251,
        (Storage::Int, false) => 252,
        (Storage::Long, false) => 253,
        (Storage::Double, false) => 255,
        (Storage::Byte, true) => 65_530,
        (Storage::Int, true) => 65_529,
        (Storage::Long, true) => 65_528,
        (Storage::Double, true) => 65_526,
        (Storage::Str(width), _) => width,
        (Storage::StrL, _) => 32_768,
    }
}

/// The table of one set of value labels: the count, the length of the text, where each label
/// begins in it, the codes, and the labels each ended by a zero byte.
fn label_table(labels: &[(i32, Vec<u8>)]) -> Vec<u8> {
    let text_len: usize = labels.iter().map(|(_, text)| text.len() + 1).sum();
    let mut out = Vec::with_capacity(8 + 8 * labels.len() + text_len);
    out.extend_from_slice(&(labels.len() as i32).to_le_bytes());
    out.extend_from_slice(&(text_len as i32).to_le_bytes());
    let mut at = 0_i32;
    for (_, text) in labels {
        out.extend_from_slice(&at.to_le_bytes());
        at += text.len() as i32 + 1;
    }
    for (code, _) in labels {
        out.extend_from_slice(&code.to_le_bytes());
    }
    for (_, text) in labels {
        out.extend_from_slice(text);
        out.push(0);
    }
    out
}

/// The rows of the data, one after another, each value in its column's storage. A long text
/// is a reference to its place after the data, the variable and the row both counted from 1,
/// and an empty one is the reference of zeros.
fn data(planned: &[Planned], rows: usize, layout: Layout, out: &mut Vec<u8>) {
    for row in 0..rows {
        for (at, column) in planned.iter().enumerate() {
            match (&column.values, column.storage) {
                (Values::Whole(values), Storage::Byte) => {
                    out.push(values[row].unwrap_or(BYTE.2) as i8 as u8);
                }
                (Values::Whole(values), Storage::Int) => {
                    out.extend_from_slice(&(values[row].unwrap_or(INT.2) as i16).to_le_bytes());
                }
                (Values::Whole(values), Storage::Long) => {
                    out.extend_from_slice(&(values[row].unwrap_or(LONG.2) as i32).to_le_bytes());
                }
                (Values::Real(values), _) => {
                    let bits = values[row].map_or(MISSING_DOUBLE, f64::to_bits);
                    out.extend_from_slice(&bits.to_le_bytes());
                }
                (Values::Text(texts), Storage::Str(width)) => {
                    let text = &texts[row];
                    out.extend_from_slice(text);
                    out.resize(out.len() + usize::from(width) - text.len(), 0);
                }
                (Values::Text(texts), _) => {
                    let (v, o) = if texts[row].is_empty() {
                        (0_u64, 0_u64)
                    } else {
                        (at as u64 + 1, row as u64 + 1)
                    };
                    match layout.version {
                        117 => {
                            out.extend_from_slice(&(v as u32).to_le_bytes());
                            out.extend_from_slice(&(o as u32).to_le_bytes());
                        }
                        118 => {
                            out.extend_from_slice(&(v as u16).to_le_bytes());
                            out.extend_from_slice(&o.to_le_bytes()[..6]);
                        }
                        _ => {
                            out.extend_from_slice(&v.to_le_bytes()[..3]);
                            out.extend_from_slice(&o.to_le_bytes()[..5]);
                        }
                    }
                }
                // A plan gives whole numbers one of the three whole-number types.
                (Values::Whole(_), _) => {}
            }
        }
    }
}

/// The long texts, after the data: each with its variable and its row, in the order of the
/// rows and within a row of the variables, as text ended by a zero byte.
fn long_texts(planned: &[Planned], rows: usize, layout: Layout, out: &mut Vec<u8>) {
    for row in 0..rows {
        for (at, column) in planned.iter().enumerate() {
            let (Values::Text(texts), Storage::StrL) = (&column.values, column.storage) else {
                continue;
            };
            let text = &texts[row];
            if text.is_empty() {
                continue;
            }
            out.extend_from_slice(b"GSO");
            out.extend_from_slice(&(at as u32 + 1).to_le_bytes());
            if layout.version == 117 {
                out.extend_from_slice(&(row as u32 + 1).to_le_bytes());
            } else {
                out.extend_from_slice(&(row as u64 + 1).to_le_bytes());
            }
            out.push(130);
            out.extend_from_slice(&(text.len() as u32 + 1).to_le_bytes());
            out.extend_from_slice(text);
            out.push(0);
        }
    }
}

/// The layout of versions 113 to 115: fixed fields one after another.
fn fixed(planned: &[Planned], rows: usize, layout: Layout) -> Vec<u8> {
    let mut out = Vec::new();
    // The version, the byte order (2: the least significant byte first), the file type, and a
    // byte not used.
    out.extend_from_slice(&[layout.version as u8, 2, 1, 0]);
    out.extend_from_slice(&(planned.len() as u16).to_le_bytes());
    out.extend_from_slice(&(rows as u32).to_le_bytes());
    // No data label and no time stamp: 81 and 18 bytes of zeros.
    out.resize(out.len() + 81 + 18, 0);
    for column in planned {
        out.push(type_code(column.storage, layout) as u8);
    }
    for column in planned {
        field(&mut out, column.name.as_bytes(), 33);
    }
    // The sort order: none.
    out.resize(out.len() + 2 * (planned.len() + 1), 0);
    for column in planned {
        field(&mut out, column.format.as_bytes(), layout.format_field());
    }
    for column in planned {
        let set = if column.value_labels.is_empty() {
            ""
        } else {
            &column.name
        };
        field(&mut out, set.as_bytes(), 33);
    }
    for column in planned {
        field(&mut out, &column.label, 81);
    }
    // No characteristics: the record that ends them.
    out.extend_from_slice(&[0; 5]);
    data(planned, rows, layout, &mut out);
    for column in planned.iter().filter(|c| !c.value_labels.is_empty()) {
        let table = label_table(&column.value_labels);
        out.extend_from_slice(&(table.len() as i32).to_le_bytes());
        field(&mut out, column.name.as_bytes(), 33);
        out.extend_from_slice(&[0; 3]);
        out.extend_from_slice(&table);
    }
    out
}

/// The layout of versions 117 to 119: named sections, and a map of where each begins.
fn tagged(planned: &[Planned], rows: usize, layout: Layout) -> Vec<u8> {
    let wide = layout.version == 119;
    let mut out = Vec::new();
    let mut map = [0_u64; 14];
    out.extend_from_slice(b"<stata_dta><header><release>");
    out.extend_from_slice(layout.version.to_string().as_bytes());
    out.extend_from_slice(b"</release><byteorder>LSF</byteorder><K>");
    if wide {
        out.extend_from_slice(&(planned.len() as u32).to_le_bytes());
    } else {
        out.extend_from_slice(&(planned.len() as u16).to_le_bytes());
    }
    out.extend_from_slice(b"</K><N>");
    if layout.version == 117 {
        out.extend_from_slice(&(rows as u32).to_le_bytes());
    } else {
        out.extend_from_slice(&(rows as u64).to_le_bytes());
    }
    // No data label, its length in one byte or two, and no time stamp.
    out.extend_from_slice(b"</N><label>");
    out.resize(out.len() + if layout.version == 117 { 1 } else { 2 }, 0);
    out.extend_from_slice(b"</label><timestamp>\0</timestamp></header>");
    map[1] = out.len() as u64;
    out.extend_from_slice(b"<map>");
    let map_at = out.len();
    out.resize(out.len() + 14 * 8, 0);
    out.extend_from_slice(b"</map>");
    map[2] = out.len() as u64;
    out.extend_from_slice(b"<variable_types>");
    for column in planned {
        out.extend_from_slice(&type_code(column.storage, layout).to_le_bytes());
    }
    out.extend_from_slice(b"</variable_types>");
    map[3] = out.len() as u64;
    out.extend_from_slice(b"<varnames>");
    for column in planned {
        field(&mut out, column.name.as_bytes(), layout.name_field());
    }
    out.extend_from_slice(b"</varnames>");
    map[4] = out.len() as u64;
    out.extend_from_slice(b"<sortlist>");
    let sort_field = if wide { 4 } else { 2 };
    out.resize(out.len() + sort_field * (planned.len() + 1), 0);
    out.extend_from_slice(b"</sortlist>");
    map[5] = out.len() as u64;
    out.extend_from_slice(b"<formats>");
    for column in planned {
        field(&mut out, column.format.as_bytes(), layout.format_field());
    }
    out.extend_from_slice(b"</formats>");
    map[6] = out.len() as u64;
    out.extend_from_slice(b"<value_label_names>");
    for column in planned {
        let set = if column.value_labels.is_empty() {
            ""
        } else {
            &column.name
        };
        field(&mut out, set.as_bytes(), layout.name_field());
    }
    out.extend_from_slice(b"</value_label_names>");
    map[7] = out.len() as u64;
    out.extend_from_slice(b"<variable_labels>");
    for column in planned {
        field(&mut out, &column.label, layout.label_field());
    }
    out.extend_from_slice(b"</variable_labels>");
    map[8] = out.len() as u64;
    out.extend_from_slice(b"<characteristics></characteristics>");
    map[9] = out.len() as u64;
    out.extend_from_slice(b"<data>");
    data(planned, rows, layout, &mut out);
    out.extend_from_slice(b"</data>");
    map[10] = out.len() as u64;
    out.extend_from_slice(b"<strls>");
    long_texts(planned, rows, layout, &mut out);
    out.extend_from_slice(b"</strls>");
    map[11] = out.len() as u64;
    out.extend_from_slice(b"<value_labels>");
    for column in planned.iter().filter(|c| !c.value_labels.is_empty()) {
        let table = label_table(&column.value_labels);
        out.extend_from_slice(b"<lbl>");
        out.extend_from_slice(&(table.len() as i32).to_le_bytes());
        field(&mut out, column.name.as_bytes(), layout.name_field());
        out.extend_from_slice(&[0; 3]);
        out.extend_from_slice(&table);
        out.extend_from_slice(b"</lbl>");
    }
    out.extend_from_slice(b"</value_labels>");
    map[12] = out.len() as u64;
    out.extend_from_slice(b"</stata_dta>");
    map[13] = out.len() as u64;
    for (at, offset) in map.iter().enumerate() {
        out[map_at + 8 * at..map_at + 8 * at + 8].copy_from_slice(&offset.to_le_bytes());
    }
    out
}

/// The table as a Stata file of the version, or why the file cannot hold it.
pub fn write(table: &Table, version: u16) -> Result<Vec<u8>, Refusal> {
    let (planned, _) = plan(table, version)?;
    let layout = Layout { version };
    Ok(if layout.tagged() {
        tagged(&planned, table.rows(), layout)
    } else {
        fixed(&planned, table.rows(), layout)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(given: &[&str], version: u16) -> Vec<String> {
        stata_names(
            &given.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>(),
            version,
        )
    }

    #[test]
    fn a_name_stata_cannot_hold_is_changed_and_stays_unlike_the_others() {
        assert_eq!(
            names(&["wage", "Wage", "_x1"], 118),
            ["wage", "Wage", "_x1"]
        );
        assert_eq!(
            names(
                &[
                    "gross sales (total)",
                    "2019",
                    "if",
                    "str12",
                    "strL",
                    "",
                    "long"
                ],
                118
            ),
            [
                "gross_sales__total_",
                "_2019",
                "_if",
                "_str12",
                "_strL",
                "_",
                "_long"
            ]
        );
        // A change that gives a name already there, before or after it, ends in a number.
        assert_eq!(
            names(&["a b", "a_b", "a.b", "a-b"], 118),
            ["a_b_2", "a_b", "a_b_3", "a_b_4"]
        );
        // 32 characters are kept, and a letter outside ASCII only from version 118.
        let long = "x".repeat(40);
        assert_eq!(
            names(&[&long, &long[..32]], 118),
            [format!("{}_2", "x".repeat(30)), "x".repeat(32)]
        );
        assert_eq!(names(&["größe", "年"], 118), ["größe", "年"]);
        assert_eq!(names(&["größe", "年"], 117), ["gr__e", "_"]);
    }

    #[test]
    fn windows_1252_has_its_own_characters_and_no_others() {
        assert_eq!(windows_1252('A'), Some(0x41));
        assert_eq!(windows_1252('é'), Some(0xE9));
        assert_eq!(windows_1252('€'), Some(0x80));
        assert_eq!(windows_1252('Ÿ'), Some(0x9F));
        assert_eq!(windows_1252('\u{A0}'), Some(0xA0));
        assert_eq!(windows_1252('\u{81}'), None);
        assert_eq!(windows_1252('λ'), None);
        assert_eq!(windows_1252('\0'), Some(0));
        let layout = Layout { version: 114 };
        assert_eq!(
            encoded("naïve €", layout),
            Ok(vec![b'n', b'a', 0xEF, b'v', b'e', b' ', 0x80])
        );
        assert_eq!(encoded("λ", layout), Err('λ'));
        assert_eq!(
            encoded("λ", Layout { version: 118 }),
            Ok("λ".as_bytes().to_vec())
        );
    }

    #[test]
    fn the_smallest_type_that_holds_the_values_is_chosen() {
        assert_eq!(whole_storage(&[]), Storage::Byte);
        assert_eq!(whole_storage(&[None, None]), Storage::Byte);
        assert_eq!(whole_storage(&[Some(-127), Some(100)]), Storage::Byte);
        assert_eq!(whole_storage(&[Some(101)]), Storage::Int);
        assert_eq!(whole_storage(&[Some(-128)]), Storage::Int);
        assert_eq!(whole_storage(&[Some(32_740), Some(-32_767)]), Storage::Int);
        assert_eq!(whole_storage(&[Some(32_741)]), Storage::Long);
        assert_eq!(
            whole_storage(&[Some(2_147_483_620), Some(-2_147_483_647)]),
            Storage::Long
        );
        assert_eq!(whole_storage(&[Some(2_147_483_621)]), Storage::Double);
        assert_eq!(whole_storage(&[Some(-2_147_483_648)]), Storage::Double);
    }

    #[test]
    fn a_format_is_known_by_its_family() {
        for format in ["%9.2f", "%-12.0gc", "%05.1e", "%10.0g", "%9,2f"] {
            assert!(number_format(format), "{format}");
        }
        for format in ["%9s", "%td", "9.2f", "%9.2", "%.2f", "%9.f", "%tc", "%9.2x"] {
            assert!(!number_format(format), "{format}");
        }
        for format in ["%9s", "%-20s", "%~12s"] {
            assert!(text_format(format), "{format}");
        }
        for format in ["%s", "%9.2f", "%-s", "9s"] {
            assert!(!text_format(format), "{format}");
        }
    }

    #[test]
    fn a_label_s_code_is_a_whole_number_or_a_missing_value() {
        assert_eq!(label_code("1"), Some(1));
        assert_eq!(label_code(" -7 "), Some(-7));
        assert_eq!(label_code("."), Some(2_147_483_621));
        assert_eq!(label_code(".a"), Some(2_147_483_622));
        assert_eq!(label_code(".z"), Some(2_147_483_647));
        assert_eq!(label_code("1.5"), None);
        assert_eq!(label_code("yes"), None);
        assert_eq!(label_code("2147483621"), None);
    }

    #[test]
    fn the_calendar_runs_from_the_year_100_to_the_year_9999() {
        assert_eq!(
            zeff_dates::days_from_civil(100, 1, 1).map(i64::from),
            Some(FIRST_DAY)
        );
        assert_eq!(
            zeff_dates::days_from_civil(9999, 12, 31).map(i64::from),
            Some(LAST_DAY)
        );
        assert_eq!(
            zeff_dates::days_from_civil(1960, 1, 1).map(i64::from),
            Some(-DAYS_1960)
        );
    }

    #[test]
    fn a_datetime_is_rounded_to_the_millisecond_half_away_from_zero() {
        assert_eq!(millis(1_500), (2, true));
        assert_eq!(millis(1_499), (1, true));
        assert_eq!(millis(2_000), (2, false));
        assert_eq!(millis(-1_500), (-2, true));
        assert_eq!(millis(-1_499), (-1, true));
        assert_eq!(millis(-2_000), (-2, false));
    }
}
