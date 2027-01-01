//! A table written as an SPSS system file, `.sav` or `.zsav` (Language Reference, section
//! 6.1, "Saving"; release 0.12.0, step 10a).
//!
//! The file is the one [`crate::sav_read`] reads: a header, the dictionary, and the cases.
//! A `.sav` holds its cases packed by a code of one byte for each eight, and a `.zsav` holds
//! the same packed again by zlib, in blocks. Every setting is fixed here, so that the same
//! table gives the same bytes on every machine: the least significant byte first, text in
//! UTF-8, one day and time of writing, no label of the file, zlib at level 6.
//!
//! | In Zeff | In the file |
//! | --- | --- |
//! | Int, Bool | a number shown without decimals |
//! | Float | a number shown with decimals |
//! | Str | text as wide as its longest value, in records of 255 bytes where it is wider |
//! | Category | its codes with the levels as their labels, nominal or ordinal |
//! | Date | `DATE` |
//! | DateTime | `DATETIME` |
//! | Duration | `TIME` |
//! | Period, of months or quarters | `MOYR` or `QYR` |
//! | Period, of days | `DATE` |
//! | Period, of years | the number of the year |
//!
//! A variable's label, the labels of its values, the values it declares missing
//! (`missing_codes`) and its measurement level go into the dictionary, so a file that was
//! read and is written again says of each variable what it said.
//!
//! [`check`] says what the file cannot hold before anything is written, and what it holds
//! otherwise than the frame does. [`write`] gives the bytes. Nothing here writes a file.

use crate::column::{Column, ColumnType};
use crate::declaration::{Frequency, Opaque};
use crate::metadata::{MetadataKey, parse_json_strings};
use crate::sav_read::{Counts, Declared, Format, counts, micros_of};
use crate::table::Table;
use std::collections::HashSet;
use std::io::Write as _;

/// The most bytes of a variable's name.
pub const MAX_NAME: usize = 64;
/// The most bytes of a variable's label.
pub const MAX_LABEL: usize = 255;
/// The most bytes of the label of a value.
pub const MAX_VALUE_LABEL: usize = 255;
/// The most bytes of a text.
pub const MAX_TEXT: usize = 32_767;
/// The most eights of bytes the values of one row take: they are counted in 32 bits.
pub const MAX_EIGHTS: usize = i32::MAX as usize;

/// The days from 14 October 1582, where SPSS counts its seconds from, to 1970.
const DAYS_TO_1970: i64 = 141_428;
/// The largest whole number a double holds exactly, 2^53.
const EXACT: i64 = 1 << 53;
/// The value that stands for a missing number.
const SYSMIS: f64 = -f64::MAX;
/// The bytes a block of a `.zsav` unpacks to, as SPSS writes them.
const BLOCK: usize = 0x3f_f000;
/// What the codes of the packing are counted from.
const BIAS: f64 = 100.0;

/// How the cases are packed: by codes, a `.sav`, or by codes and then zlib, a `.zsav`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Packing {
    Codes,
    Zlib,
}

/// Why an SPSS file cannot hold a table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// A column of a kind the format has no type for: a list, a record, bytes and the other
    /// opaque kinds, among them a Period by week or by fiscal year.
    Kind { column: String, kind: String },
    /// A row wider than a file holds: the eights of bytes its values take, and the most.
    Wide { eights: usize, max: usize },
    /// A text longer than the format holds: the column, the row (from 1) and its length in
    /// bytes.
    Text {
        column: String,
        row: usize,
        length: usize,
    },
    /// A text with a NUL character, which no program that reads the file keeps.
    Nul { column: String, row: usize },
    /// The label of a value longer than the format holds, in bytes.
    ValueLabel { column: String, length: usize },
}

/// What the file holds otherwise than the frame, by column, in the order of the columns.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Departures {
    /// The names SPSS cannot hold, each with the name written in its place.
    pub renamed: Vec<(String, String)>,
    /// Numbers the file cannot hold, written as missing: an infinity, and the one number
    /// that stands for a missing value.
    pub not_held: Vec<(String, usize)>,
    /// Whole numbers beyond 2^53 in size, written as the nearest double. A column with one
    /// that is still beyond 2^53 as a double is read back as Float.
    pub inexact: Vec<(String, usize)>,
    /// Missing texts, written as blank texts: an SPSS text has no missing value.
    pub missing_text: Vec<(String, usize)>,
    /// Texts that end in blanks, which a text padded with blanks cannot keep.
    pub blanks_lost: Vec<(String, usize)>,
    /// The columns of datetimes, written as clock times in UTC: SPSS keeps no time zone.
    pub datetimes: Vec<String>,
    /// Datetimes and durations with more digits than a double of seconds holds, written as
    /// the nearest one.
    pub moments_inexact: Vec<(String, usize)>,
    /// Days before 14 October 1582, where SPSS begins to count.
    pub out_of_calendar: Vec<(String, usize)>,
    /// Periods of days, written as dates.
    pub period_days: Vec<String>,
    /// Periods of years, written as the numbers of the years.
    pub period_years: Vec<String>,
    /// The variable labels cut to the 255 bytes the format holds.
    pub labels_cut: Vec<String>,
    /// The columns some or all of whose value labels are not written.
    pub value_labels_dropped: Vec<String>,
    /// The categories with contrasts, which the format does not keep.
    pub category_settings: Vec<String>,
    /// The categories whose levels the frame carries text codes for and which have a missing
    /// value: a text of SPSS has none, so the levels are written as numbers from 1.
    pub recoded: Vec<String>,
    /// The categories with no level, written as numbers with no labels.
    pub no_levels: Vec<String>,
    /// The columns whose `missing_codes` the dictionary cannot declare, or does not since
    /// a value of the column is among them.
    pub missing_codes: Vec<String>,
    /// Numbers and texts whose level is nominal or ordinal and whose every value has a
    /// label: SPSS holds such a variable as a category, and it is read back as one.
    pub read_as_category: Vec<String>,
    /// Whether the frame is a panel, which the file does not say.
    pub panel: bool,
}

/// The values of a variable as they are written: numbers, `NaN` for a missing one, or the
/// bytes of texts without their padding.
enum Cells {
    Numbers(Vec<f64>),
    Texts(Vec<Vec<u8>>),
}

/// A variable as it is written.
struct Planned {
    name: String,
    /// The bytes of its text; 0 for a number.
    width: usize,
    print: Format,
    label: Vec<u8>,
    /// 1 nominal, 2 ordinal, 3 scale.
    measure: i32,
    number_labels: Vec<(f64, Vec<u8>)>,
    text_labels: Vec<(Vec<u8>, Vec<u8>)>,
    declared: Declared,
    cells: Cells,
}

// ----- the names -----

/// The words of the SPSS command language, which no variable may be called.
const RESERVED: [&str; 13] = [
    "ALL", "AND", "BY", "EQ", "GE", "GT", "LE", "LT", "NE", "NOT", "OR", "TO", "WITH",
];

fn cut_to(text: &str, bytes: usize) -> &str {
    let mut end = text.len().min(bytes);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// The names the variables are written under. SPSS takes a name of up to 64 bytes that
/// begins with a letter or `@` and goes on with letters, digits and `.`, `_`, `$`, `#`,
/// `@`, does not end in a full stop, is no word of its command language, and differs from
/// every other name by more than the case of its letters. A name that is all of that is
/// kept; any other is changed the least that makes it so.
pub fn spss_names(names: &[String]) -> Vec<String> {
    let mut taken: HashSet<String> = HashSet::new();
    let mut written = Vec::with_capacity(names.len());
    for name in names {
        let mut made: String = name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || matches!(c, '.' | '_' | '$' | '#' | '@') {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        if !made
            .chars()
            .next()
            .is_some_and(|c| c.is_alphabetic() || c == '@')
        {
            made.insert(0, 'v');
        }
        made = cut_to(&made, MAX_NAME).to_owned();
        if made.ends_with('.') {
            made.pop();
            made.push('_');
        }
        if RESERVED.contains(&made.to_uppercase().as_str()) {
            made.push('_');
        }
        let base = made.clone();
        let mut n = 1usize;
        while !taken.insert(made.to_uppercase()) {
            n += 1;
            let suffix = format!("_{n}");
            made = format!("{}{suffix}", cut_to(&base, MAX_NAME - suffix.len()));
        }
        written.push(made);
    }
    written
}

/// The names of eight bytes the records of the dictionary carry, one for each record: the
/// name itself in capitals where it is such a name, and `V1`, `V2` and so on otherwise.
/// `records` gives for each variable how many records it has.
fn short_names(names: &[String], records: &[usize]) -> Vec<Vec<String>> {
    let short =
        |name: &str| (name.len() <= 8 && name.is_ascii()).then(|| name.to_ascii_uppercase());
    let mut taken: HashSet<String> = names.iter().filter_map(|name| short(name)).collect();
    let mut next = 0usize;
    let mut made = |taken: &mut HashSet<String>| loop {
        next += 1;
        let name = format!("V{next}");
        if taken.insert(name.clone()) {
            return name;
        }
    };
    names
        .iter()
        .zip(records)
        .map(|(name, records)| {
            (0..*records)
                .map(|record| match short(name) {
                    Some(short) if record == 0 => short,
                    _ => made(&mut taken),
                })
                .collect()
        })
        .collect()
}

// ----- the formats -----

fn format_of(kind: u8, width: usize, decimals: usize) -> Format {
    Format {
        kind,
        width: width.min(255) as u8,
        decimals: decimals.min(255) as u8,
    }
}

/// The display format a column carries (`format`, from the SPSS file it was read from),
/// where it shows what the column is written as.
fn carried_format(column: &Column, wanted: Counts) -> Option<Format> {
    let format = Format::parse(column.metadata().get(MetadataKey::Format)?)?;
    (format.kind != 1 && format.kind != 2 && counts(format) == wanted).then_some(format)
}

/// The width of the text a column was read as (`format`, `A24`), where it names one that a
/// file holds.
fn carried_width(column: &Column) -> Option<usize> {
    column
        .metadata()
        .get(MetadataKey::Format)?
        .strip_prefix('A')?
        .parse()
        .ok()
        .filter(|width| (1..=MAX_TEXT).contains(width))
}

/// The places a whole number takes when it is written out, its sign among them.
fn places(value: i64) -> usize {
    value.to_string().len()
}

// ----- the numbers -----

/// The double nearest to so many microseconds, in seconds, and whether the reader takes
/// the same microseconds from it. A double holds fifteen digits whatever they are, so the
/// milliseconds of any moment SPSS can show are held, and the microseconds of a moment of
/// today are not.
fn seconds_of(micros: i128) -> (f64, bool) {
    let sign = if micros < 0 { "-" } else { "" };
    let size = micros.unsigned_abs();
    let seconds = format!("{sign}{}.{:06}", size / 1_000_000, size % 1_000_000)
        .parse::<f64>()
        .expect("a decimal number");
    (seconds, micros_of(seconds) == Some(micros))
}

/// The decimals the parts of a second of some microsecond counts need: 0, 3 or 6.
fn decimals_of(micros: impl Iterator<Item = i64>) -> usize {
    let mut decimals = 0;
    for value in micros {
        if value % 1_000 != 0 {
            return 6;
        }
        if value % 1_000_000 != 0 {
            decimals = 3;
        }
    }
    decimals
}

/// The first day of a month counted from January 1970, in days since 1970.
fn first_day(months: i64) -> Option<i64> {
    let year = i32::try_from(1970 + months.div_euclid(12)).ok()?;
    let month = months.rem_euclid(12) as u32 + 1;
    zeff_dates::days_from_civil(year, month, 1).map(i64::from)
}

/// A code of `missing_codes` or of `value_labels` as a number.
fn number_of(code: &str) -> Option<f64> {
    code.trim()
        .parse::<f64>()
        .ok()
        .filter(|x| x.is_finite() && *x != SYSMIS)
}

/// The lowest and the highest number, the open ends of a range of missing values.
fn lowest() -> f64 {
    f64::from_bits(SYSMIS.to_bits() - 1)
}
const HIGHEST: f64 = f64::MAX;

/// What `missing_codes` declares, for a number or for a text, where the dictionary can say
/// it: up to three values, or a range with one value beside it or none; of a text, up to
/// three values of eight bytes at most. `Err` where what there is cannot be declared.
fn declared(column: &Column, text: bool) -> Result<Declared, ()> {
    let Some(codes) = column.metadata().get(MetadataKey::MissingCodes) else {
        return Ok(Declared::Nothing);
    };
    let codes = parse_json_strings(codes).ok_or(())?;
    if codes.is_empty() {
        return Ok(Declared::Nothing);
    }
    if text {
        let fits = codes.len() <= 3
            && codes
                .iter()
                .all(|code| code.len() <= 8 && !code.contains('\0') && !code.ends_with(' '));
        return if fits {
            Ok(Declared::Texts(codes))
        } else {
            Err(())
        };
    }
    let mut range = None;
    let mut values = Vec::new();
    for code in &codes {
        match code.split_once("..") {
            Some((low, high)) => {
                let low = match low.trim() {
                    "lowest" => lowest(),
                    low => number_of(low).ok_or(())?,
                };
                let high = match high.trim() {
                    "highest" => HIGHEST,
                    high => number_of(high).ok_or(())?,
                };
                if range.is_some() || low > high {
                    return Err(());
                }
                range = Some((low, high));
            }
            None => values.push(number_of(code).ok_or(())?),
        }
    }
    let most = if range.is_some() { 1 } else { 3 };
    if values.len() > most {
        return Err(());
    }
    Ok(Declared::Numbers { values, range })
}

// ----- the plan -----

/// The labels of a column's values as the frame carries them, for a number: those whose
/// code is a number, in the order of the codes and each code once, and whether a code is
/// none.
fn number_labels(pairs: &[(String, String)], truth: bool) -> (Vec<(f64, String)>, bool) {
    let mut labels = Vec::with_capacity(pairs.len());
    let mut dropped = false;
    for (code, label) in pairs {
        let code = match code.trim() {
            "true" if truth => Some(1.0),
            "false" if truth => Some(0.0),
            code => number_of(code),
        };
        match code {
            Some(code) => labels.push((code, label.clone())),
            None => dropped = true,
        }
    }
    // Two codes that are one number, `1` and `1.0`: the first is kept.
    labels.sort_by(|(a, _), (b, _)| a.total_cmp(b));
    let written = labels.len();
    labels.dedup_by(|(a, _), (b, _)| a == b);
    dropped |= labels.len() < written;
    (labels, dropped)
}

fn text_labels(pairs: &[(String, String)]) -> Vec<(String, String)> {
    let mut labels: Vec<(String, String)> = pairs
        .iter()
        .map(|(code, label)| (code.trim_end_matches(' ').to_owned(), label.clone()))
        .collect();
    labels.sort_by(|(a, _), (b, _)| a.cmp(b));
    labels.dedup_by(|(a, _), (b, _)| a == b);
    labels
}

/// How each column is written, and what the file holds otherwise than the frame.
fn plan(table: &Table) -> Result<(Vec<Planned>, Departures), Refusal> {
    let mut out = Departures {
        panel: table.metadata().panel.is_some(),
        ..Departures::default()
    };
    let names = spss_names(table.names());
    let mut planned = Vec::with_capacity(table.n_cols());
    let mut eights = 0usize;
    for ((name, column), spss_name) in table.columns().zip(names) {
        if *name != spss_name {
            out.renamed.push((name.clone(), spss_name.clone()));
        }
        let pairs = column.metadata().value_labels().unwrap_or_default();
        let mut number_labelled: Vec<(f64, String)> = Vec::new();
        let mut text_labelled: Vec<(String, String)> = Vec::new();
        let mut labels_dropped = false;
        // A category says its own level; any other column the one it carries.
        let mut measure = match column.metadata().get(MetadataKey::Measure) {
            Some("nominal") => 1,
            Some("ordinal") => 2,
            // Scale is what a number is without a word, and a text is never scale.
            _ => 0,
        };
        let mut wanted = declared(column, column.ty() == ColumnType::Str);
        let numbers = |values: Vec<Option<f64>>| {
            Cells::Numbers(values.into_iter().map(|v| v.unwrap_or(f64::NAN)).collect())
        };
        let whole = |values: Vec<Option<i64>>, out: &mut Departures| {
            let inexact = values
                .iter()
                .flatten()
                .filter(|v| !(-EXACT..=EXACT).contains(*v))
                .count();
            if inexact > 0 {
                out.inexact.push((name.clone(), inexact));
            }
            let widest = values.iter().flatten().map(|v| places(*v)).max();
            (
                Cells::Numbers(
                    values
                        .into_iter()
                        .map(|v| v.map_or(f64::NAN, |v| v as f64))
                        .collect(),
                ),
                widest.unwrap_or(1),
            )
        };
        let (cells, print) = match column.ty() {
            ColumnType::Bool | ColumnType::Int => {
                let values: Vec<Option<i64>> = match column.ty() {
                    ColumnType::Bool => column
                        .as_bools()
                        .into_iter()
                        .flatten()
                        .map(|b| b.map(i64::from))
                        .collect(),
                    _ => column.as_ints().into_iter().flatten().collect(),
                };
                let (cells, widest) = whole(values, &mut out);
                (number_labelled, labels_dropped) =
                    number_labels(&pairs, column.ty() == ColumnType::Bool);
                let print = carried_format(column, Counts::Plain)
                    .filter(|format| format.decimals == 0)
                    .unwrap_or_else(|| format_of(5, widest.max(8), 0));
                (cells, print)
            }
            ColumnType::Float => {
                // An infinity, and the number that stands for a missing value, are not held.
                let held = |x: &f64| x.is_finite() && *x != SYSMIS;
                let values: Vec<Option<f64>> = column
                    .as_floats()
                    .into_iter()
                    .flatten()
                    .map(|x| x.filter(held))
                    .collect();
                let not_held = column.len() - column.n_missing() - values.iter().flatten().count();
                let read_as_float = values
                    .iter()
                    .flatten()
                    .any(|x| x.fract() != 0.0 || x.abs() > EXACT as f64);
                if not_held > 0 {
                    out.not_held.push((name.clone(), not_held));
                }
                (number_labelled, labels_dropped) = number_labels(&pairs, false);
                // A number shown without decimals is read as a whole number where every
                // value is one that a double counts without a gap, so a Float is shown
                // with decimals unless a value of it is none.
                let print = carried_format(column, Counts::Plain)
                    .filter(|format| format.decimals > 0 || read_as_float)
                    .unwrap_or_else(|| format_of(5, 8, 2));
                (numbers(values), print)
            }
            ColumnType::Date => {
                let mut outside = 0;
                let values = column
                    .as_dates()
                    .into_iter()
                    .flatten()
                    .map(|d| {
                        d.map(|d| {
                            let days = i64::from(d) + DAYS_TO_1970;
                            outside += usize::from(days < 0);
                            (days * 86_400) as f64
                        })
                    })
                    .collect();
                if outside > 0 {
                    out.out_of_calendar.push((name.clone(), outside));
                }
                labels_dropped = !pairs.is_empty();
                let print =
                    carried_format(column, Counts::Day).unwrap_or_else(|| format_of(20, 11, 0));
                (numbers(values), print)
            }
            ColumnType::DateTime => {
                let moments: Vec<Option<i64>> =
                    column.as_datetimes().into_iter().flatten().collect();
                let mut inexact = 0;
                let mut outside = 0;
                let values = moments
                    .iter()
                    .map(|t| {
                        t.map(|t| {
                            let micros = i128::from(t) + i128::from(DAYS_TO_1970) * 86_400_000_000;
                            outside += usize::from(micros < 0);
                            let (seconds, exact) = seconds_of(micros);
                            inexact += usize::from(!exact);
                            seconds
                        })
                    })
                    .collect();
                out.datetimes.push(name.clone());
                if inexact > 0 {
                    out.moments_inexact.push((name.clone(), inexact));
                }
                if outside > 0 {
                    out.out_of_calendar.push((name.clone(), outside));
                }
                labels_dropped = !pairs.is_empty();
                let decimals = decimals_of(moments.iter().flatten().copied());
                let print = carried_format(column, Counts::Moment)
                    .filter(|format| usize::from(format.decimals) >= decimals)
                    .unwrap_or_else(|| match decimals {
                        0 => format_of(22, 20, 0),
                        decimals => format_of(22, 21 + decimals, decimals),
                    });
                (numbers(values), print)
            }
            ColumnType::Opaque(Opaque::Duration) => {
                let spans: Vec<Option<i64>> = column.as_durations().into_iter().flatten().collect();
                let mut inexact = 0;
                let values = spans
                    .iter()
                    .map(|span| {
                        span.map(|span| {
                            let (seconds, exact) = seconds_of(i128::from(span));
                            inexact += usize::from(!exact);
                            seconds
                        })
                    })
                    .collect();
                if inexact > 0 {
                    out.moments_inexact.push((name.clone(), inexact));
                }
                labels_dropped = !pairs.is_empty();
                let decimals = decimals_of(spans.iter().flatten().copied());
                // As wide as the longest span: its hours, the minutes and the seconds, and
                // a minus sign where one is before nought.
                let hours = spans
                    .iter()
                    .flatten()
                    .map(|span| places(span.abs() / 3_600_000_000).max(2) + usize::from(*span < 0))
                    .max()
                    .unwrap_or(2);
                let width = hours + 6 + if decimals > 0 { decimals + 1 } else { 0 };
                let print = carried_format(column, Counts::Span)
                    .filter(|format| usize::from(format.decimals) >= decimals)
                    .unwrap_or_else(|| format_of(21, width.min(40), decimals));
                (numbers(values), print)
            }
            ColumnType::Opaque(Opaque::Period(frequency)) => {
                let counted: Vec<Option<i64>> = column.as_periods().into_iter().flatten().collect();
                labels_dropped = !pairs.is_empty();
                let seconds =
                    |days: Option<i64>| days.map(|days| ((days + DAYS_TO_1970) * 86_400) as f64);
                match frequency {
                    Frequency::Month | Frequency::Quarter => {
                        let each = if frequency == Frequency::Quarter {
                            3
                        } else {
                            1
                        };
                        // The first day of each period, where the calendar has one.
                        let days: Vec<Option<i64>> = counted
                            .iter()
                            .map(|count| {
                                count.and_then(|count| first_day(count.checked_mul(each)?))
                            })
                            .collect();
                        let beyond = days.iter().flatten().count();
                        let beyond = counted.iter().flatten().count() - beyond;
                        if beyond > 0 {
                            out.not_held.push((name.clone(), beyond));
                        }
                        let early = days
                            .iter()
                            .flatten()
                            .filter(|d| **d < -DAYS_TO_1970)
                            .count();
                        if early > 0 {
                            out.out_of_calendar.push((name.clone(), early));
                        }
                        let values = days.into_iter().map(seconds).collect();
                        let kind = if frequency == Frequency::Quarter {
                            29
                        } else {
                            28
                        };
                        let print = carried_format(column, Counts::Period(frequency))
                            .unwrap_or_else(|| format_of(kind, 8, 0));
                        (numbers(values), print)
                    }
                    Frequency::Day => {
                        out.period_days.push(name.clone());
                        let early = counted
                            .iter()
                            .flatten()
                            .filter(|d| **d < -DAYS_TO_1970)
                            .count();
                        if early > 0 {
                            out.out_of_calendar.push((name.clone(), early));
                        }
                        let values = counted.iter().map(|count| seconds(*count)).collect();
                        (numbers(values), format_of(20, 11, 0))
                    }
                    Frequency::Year => {
                        out.period_years.push(name.clone());
                        let years = counted
                            .iter()
                            .map(|count| count.map(|count| count.saturating_add(1970)))
                            .collect();
                        let (cells, widest) = whole(years, &mut out);
                        (cells, format_of(5, widest.max(8), 0))
                    }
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
                }
            }
            ColumnType::Category => {
                let levels: Vec<String> = column
                    .levels()
                    .unwrap_or_default()
                    .into_iter()
                    .map(str::to_owned)
                    .collect();
                let codes: Vec<Option<i32>> = column.as_codes().into_iter().flatten().collect();
                measure = if column.is_ordered() { 2 } else { 1 };
                if column.contrast() != Some(crate::Contrast::default()) {
                    out.category_settings.push(name.clone());
                }
                if levels.is_empty() {
                    out.no_levels.push(name.clone());
                }
                // The codes the frame carries for the levels, where it carries them: the
                // labels of the values that are not declared missing, in the order of
                // their codes, are the levels. A category made in Zeff carries none, and
                // its levels are counted from 1.
                let as_text = column
                    .metadata()
                    .get(MetadataKey::Format)
                    .and_then(Format::parse)
                    .is_some_and(|format| matches!(format.kind, 1 | 2));
                let texts_declared = declared(column, true);
                let numbers_declared = declared(column, false);
                let text_kept =
                    |code: &str| !matches!(&texts_declared, Ok(missing) if missing.text(code));
                let number_kept =
                    |code: f64| !matches!(&numbers_declared, Ok(missing) if missing.number(code));
                let text_codes = Some(text_labels(&pairs)).filter(|labels| {
                    let kept = labels.iter().filter(|(code, _)| text_kept(code));
                    as_text
                        && labels.iter().all(|(code, _)| code.len() <= MAX_TEXT)
                        && kept.map(|(_, label)| label).eq(levels.iter())
                });
                // Text codes are written only where no value is missing: a blank text
                // has no label, and the variable would be read back as texts.
                let complete = codes.iter().all(Option::is_some);
                if text_codes.is_some() && !complete {
                    out.recoded.push(name.clone());
                }
                if let Some(labels) = text_codes.filter(|_| complete) {
                    let kept: Vec<&[u8]> = labels
                        .iter()
                        .filter(|(code, _)| text_kept(code))
                        .map(|(code, _)| code.as_bytes())
                        .collect();
                    let cells = codes
                        .iter()
                        .flatten()
                        .map(|at| kept[*at as usize].to_vec())
                        .collect();
                    wanted = texts_declared;
                    text_labelled = labels;
                    (Cells::Texts(cells), format_of(1, 1, 0))
                } else {
                    let (labels, some_not_numbers) = number_labels(&pairs, false);
                    let carried = Some(labels).filter(|labels| {
                        let kept = labels.iter().filter(|(code, _)| number_kept(*code));
                        kept.map(|(_, label)| label).eq(levels.iter())
                    });
                    // A label beside them whose code is no number is not written.
                    labels_dropped = carried.is_some() && some_not_numbers;
                    let of_level: Vec<f64> = match &carried {
                        Some(labels) => labels
                            .iter()
                            .map(|(code, _)| *code)
                            .filter(|code| number_kept(*code))
                            .collect(),
                        None => (1..=levels.len()).map(|at| at as f64).collect(),
                    };
                    number_labelled = carried.unwrap_or_else(|| {
                        levels
                            .iter()
                            .enumerate()
                            .map(|(at, level)| ((at + 1) as f64, level.clone()))
                            .collect()
                    });
                    let values: Vec<Option<f64>> = codes
                        .iter()
                        .map(|code| code.map(|at| of_level[at as usize]))
                        .collect();
                    let print =
                        carried_format(column, Counts::Plain).unwrap_or_else(|| format_of(5, 8, 0));
                    (numbers(values), print)
                }
            }
            ColumnType::Str => {
                let mut texts = Vec::with_capacity(column.len());
                let mut missing = 0;
                let mut blanks = 0;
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
                    if text.len() > MAX_TEXT {
                        return Err(Refusal::Text {
                            column: name.clone(),
                            row: row + 1,
                            length: text.len(),
                        });
                    }
                    blanks += usize::from(text.ends_with(' '));
                    texts.push(text.trim_end_matches(' ').as_bytes().to_vec());
                }
                if missing > 0 {
                    out.missing_text.push((name.clone(), missing));
                }
                if blanks > 0 {
                    out.blanks_lost.push((name.clone(), blanks));
                }
                // A code longer than any text of a file is the code of none.
                text_labelled = text_labels(&pairs);
                let before = text_labelled.len();
                text_labelled.retain(|(code, _)| code.len() <= MAX_TEXT);
                labels_dropped = text_labelled.len() < before;
                (Cells::Texts(texts), format_of(1, 1, 0))
            }
            ColumnType::Opaque(kind) => {
                return Err(Refusal::Kind {
                    column: name.clone(),
                    kind: kind.name().to_owned(),
                });
            }
        };
        // A text is as wide as its longest value, or the longest code that has a label or
        // is declared missing, or the width it was read with where that is wider.
        let (width, print) = match &cells {
            Cells::Numbers(_) => (0, print),
            Cells::Texts(texts) => {
                let longest = texts
                    .iter()
                    .map(Vec::len)
                    .chain(text_labelled.iter().map(|(code, _)| code.len()))
                    .chain(match &wanted {
                        Ok(Declared::Texts(codes)) => codes.iter().map(String::len).max(),
                        _ => None,
                    })
                    .chain(carried_width(column))
                    .max()
                    .unwrap_or(0)
                    .max(1);
                (longest, format_of(1, longest.min(255), 0))
            }
        };
        if labels_dropped {
            out.value_labels_dropped.push(name.clone());
        }
        let longest_label = number_labelled
            .iter()
            .map(|(_, label)| label.len())
            .chain(text_labelled.iter().map(|(_, label)| label.len()))
            .max()
            .unwrap_or(0);
        if longest_label > MAX_VALUE_LABEL {
            return Err(Refusal::ValueLabel {
                column: name.clone(),
                length: longest_label,
            });
        }
        // What is declared missing is declared only where no value of the column is among
        // it: a value written there would be read back as missing.
        let declared = match wanted {
            Ok(declared) => {
                let among = match (&cells, &declared) {
                    (_, Declared::Nothing) => false,
                    (Cells::Numbers(values), declared) => {
                        values.iter().any(|v| declared.number(*v))
                    }
                    (Cells::Texts(texts), declared) => texts.iter().any(|text| {
                        std::str::from_utf8(text).is_ok_and(|text| declared.text(text))
                    }),
                };
                if among {
                    out.missing_codes.push(name.clone());
                    Declared::Nothing
                } else {
                    declared
                }
            }
            Err(()) => {
                out.missing_codes.push(name.clone());
                Declared::Nothing
            }
        };
        if measure == 0 {
            measure = if width > 0 { 1 } else { 3 };
        }
        // A variable that is no category here and is one to SPSS.
        if column.ty() != ColumnType::Category && matches!(measure, 1 | 2) {
            let becomes = match &cells {
                Cells::Numbers(values) => {
                    let labelled: Vec<f64> = number_labelled
                        .iter()
                        .filter(|(code, _)| !declared.number(*code))
                        .map(|(code, _)| *code)
                        .collect();
                    let labels: HashSet<&str> = number_labelled
                        .iter()
                        .filter(|(code, _)| !declared.number(*code))
                        .map(|(_, label)| label.as_str())
                        .collect();
                    !labelled.is_empty()
                        && labels.len() == labelled.len()
                        && values
                            .iter()
                            .all(|v| v.is_nan() || labelled.iter().any(|code| code == v))
                }
                Cells::Texts(texts) => {
                    let labelled: Vec<&(String, String)> = text_labelled
                        .iter()
                        .filter(|(code, _)| !declared.text(code))
                        .collect();
                    let labels: HashSet<&str> =
                        labelled.iter().map(|(_, label)| label.as_str()).collect();
                    !labelled.is_empty()
                        && labels.len() == labelled.len()
                        && texts
                            .iter()
                            .all(|text| labelled.iter().any(|(code, _)| code.as_bytes() == text))
                }
            };
            if becomes {
                out.read_as_category.push(name.clone());
            }
        }
        eights = eights.saturating_add(
            record_widths(width)
                .iter()
                .map(|width| width.div_ceil(8).max(1))
                .sum(),
        );
        if eights > MAX_EIGHTS {
            return Err(Refusal::Wide {
                eights,
                max: MAX_EIGHTS,
            });
        }
        let label = column.metadata().get(MetadataKey::Label).unwrap_or("");
        if label.len() > MAX_LABEL {
            out.labels_cut.push(name.clone());
        }
        planned.push(Planned {
            name: spss_name,
            width,
            print,
            label: cut_to(label, MAX_LABEL).as_bytes().to_vec(),
            measure,
            number_labels: number_labelled
                .into_iter()
                .map(|(code, label)| (code, label.into_bytes()))
                .collect(),
            text_labels: text_labelled
                .into_iter()
                .map(|(code, label)| (code.into_bytes(), label.into_bytes()))
                .collect(),
            declared,
            cells,
        });
    }
    Ok((planned, out))
}

/// What an SPSS file cannot hold of a table, or what it holds otherwise than the frame.
pub fn check(table: &Table) -> Result<Departures, Refusal> {
    plan(table).map(|(_, departures)| departures)
}

// ----- the bytes -----

fn int(out: &mut Vec<u8>, value: i32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn long(out: &mut Vec<u8>, value: i64) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn double(out: &mut Vec<u8>, value: f64) {
    out.extend_from_slice(&value.to_le_bytes());
}

/// Text in a field of so many bytes, filled with blanks.
fn field(out: &mut Vec<u8>, text: &[u8], width: usize) {
    out.extend_from_slice(&text[..text.len().min(width)]);
    out.resize(out.len() + width.saturating_sub(text.len()), b' ');
}

/// An extension of the dictionary: its kind, the size of one of its items, and the items.
fn extension(out: &mut Vec<u8>, kind: i32, size: usize, content: &[u8]) {
    int(out, 7);
    int(out, kind);
    int(out, size as i32);
    int(out, (content.len() / size) as i32);
    out.extend_from_slice(content);
}

/// The widths of the records of a text: one of its own width up to 255 bytes, and for a
/// wider text one of 255 bytes for each 252 of its width, the last with what is left.
fn record_widths(width: usize) -> Vec<usize> {
    if width <= 255 {
        return vec![width];
    }
    let records = width.div_ceil(252);
    let mut widths = vec![255; records - 1];
    widths.push(width - 252 * (records - 1));
    widths
}

/// One eight of a case: a number, or eight bytes of a text.
enum Eight {
    Number(f64),
    Text([u8; 8]),
}

/// The cases packed by codes: eight codes, then the eights the codes say follow.
struct Packed {
    out: Vec<u8>,
    codes: [u8; 8],
    next: usize,
    follow: Vec<u8>,
}

impl Packed {
    fn put(&mut self, eight: Eight) {
        let code = match eight {
            Eight::Number(x) if x.is_nan() => 255,
            // A small whole number is its own code, but for a nought with a minus sign.
            Eight::Number(x)
                if x.fract() == 0.0
                    && (1.0 - BIAS..=251.0 - BIAS).contains(&x)
                    && (x != 0.0 || x.is_sign_positive()) =>
            {
                (x + BIAS) as u8
            }
            Eight::Number(x) => {
                self.follow.extend_from_slice(&x.to_le_bytes());
                253
            }
            Eight::Text(text) if text == [b' '; 8] => 254,
            Eight::Text(text) => {
                self.follow.extend_from_slice(&text);
                253
            }
        };
        self.codes[self.next] = code;
        self.next += 1;
        if self.next == 8 {
            self.flush();
        }
    }

    fn flush(&mut self) {
        if self.next == 0 {
            return;
        }
        self.codes[self.next..].fill(0);
        self.out.extend_from_slice(&self.codes);
        self.out.append(&mut self.follow);
        self.next = 0;
    }
}

/// The bytes of the file: a `.sav` packed by codes, or a `.zsav`.
pub fn write(table: &Table, packing: Packing) -> Result<Vec<u8>, Refusal> {
    let (planned, _) = plan(table)?;
    let rows = table.rows();
    let widths: Vec<Vec<usize>> = planned
        .iter()
        .map(|variable| record_widths(variable.width))
        .collect();
    let names: Vec<String> = planned.iter().map(|v| v.name.clone()).collect();
    let short = short_names(&names, &widths.iter().map(Vec::len).collect::<Vec<_>>());
    // The place of each variable's first eight in a case, counted in eights.
    let mut slots = Vec::with_capacity(planned.len());
    let mut eights = 0usize;
    for widths in &widths {
        slots.push(eights);
        eights += widths.iter().map(|w| w.div_ceil(8).max(1)).sum::<usize>();
    }

    let mut out = Vec::new();
    // The header.
    out.extend_from_slice(if packing == Packing::Zlib {
        b"$FL3"
    } else {
        b"$FL2"
    });
    field(&mut out, b"@(#) SPSS DATA FILE - Zeff", 60);
    int(&mut out, if packing == Packing::Zlib { 3 } else { 2 });
    int(&mut out, eights as i32);
    int(&mut out, if packing == Packing::Zlib { 2 } else { 1 });
    int(&mut out, 0);
    int(&mut out, i32::try_from(rows).unwrap_or(-1));
    double(&mut out, BIAS);
    out.extend_from_slice(b"01 Jan 70");
    out.extend_from_slice(b"00:00:00");
    field(&mut out, b"", 64);
    out.extend_from_slice(&[0; 3]);

    // The variables.
    for ((variable, widths), short) in planned.iter().zip(&widths).zip(&short) {
        for (record, (width, short)) in widths.iter().zip(short).enumerate() {
            let first = record == 0;
            int(&mut out, 2);
            int(&mut out, *width as i32);
            let labelled = first && !variable.label.is_empty();
            int(&mut out, i32::from(labelled));
            // What is declared missing stands in the record where it is a number or a text
            // of eight bytes at most; of a wider text it stands in an extension.
            let in_record: Vec<[u8; 8]> = match &variable.declared {
                Declared::Numbers { values, range } => range
                    .iter()
                    .flat_map(|(low, high)| [*low, *high])
                    .chain(values.iter().copied())
                    .map(f64::to_le_bytes)
                    .collect(),
                Declared::Texts(texts) if variable.width <= 8 => texts
                    .iter()
                    .map(|text| {
                        let mut eight = [b' '; 8];
                        eight[..text.len()].copy_from_slice(text.as_bytes());
                        eight
                    })
                    .collect(),
                _ => Vec::new(),
            };
            let ranged = matches!(&variable.declared, Declared::Numbers { range: Some(_), .. });
            int(
                &mut out,
                if ranged {
                    -(in_record.len() as i32)
                } else {
                    in_record.len() as i32
                },
            );
            let print = if *width == 0 {
                variable.print
            } else {
                format_of(1, *width, 0)
            };
            let packed = (i32::from(print.kind) << 16)
                | (i32::from(print.width) << 8)
                | i32::from(print.decimals);
            int(&mut out, packed);
            int(&mut out, packed);
            field(&mut out, short.as_bytes(), 8);
            if labelled {
                int(&mut out, variable.label.len() as i32);
                field(
                    &mut out,
                    &variable.label,
                    variable.label.len().next_multiple_of(4),
                );
            }
            for eight in in_record {
                out.extend_from_slice(&eight);
            }
            // The eights after the first of a text wider than eight bytes.
            for _ in 1..width.div_ceil(8).max(1) {
                int(&mut out, 2);
                int(&mut out, -1);
                int(&mut out, 0);
                int(&mut out, 0);
                int(&mut out, 0);
                int(&mut out, 0);
                field(&mut out, b"", 8);
            }
        }
    }

    // The labels of values: of numbers, and of texts of eight bytes at most.
    for (variable, slot) in planned.iter().zip(&slots) {
        let labels: Vec<([u8; 8], &[u8])> = if variable.width == 0 {
            variable
                .number_labels
                .iter()
                .map(|(code, label)| (code.to_le_bytes(), label.as_slice()))
                .collect()
        } else if variable.width <= 8 {
            variable
                .text_labels
                .iter()
                .map(|(code, label)| {
                    let mut eight = [b' '; 8];
                    eight[..code.len()].copy_from_slice(code);
                    (eight, label.as_slice())
                })
                .collect()
        } else {
            Vec::new()
        };
        if labels.is_empty() {
            continue;
        }
        int(&mut out, 3);
        int(&mut out, labels.len() as i32);
        for (value, label) in labels {
            out.extend_from_slice(&value);
            out.push(label.len() as u8);
            // The length and the label together fill a multiple of eight bytes.
            field(&mut out, label, (label.len() + 1).next_multiple_of(8) - 1);
        }
        int(&mut out, 4);
        int(&mut out, 1);
        int(&mut out, *slot as i32 + 1);
    }

    // The machine: its numbers and its characters.
    let mut machine = Vec::new();
    for number in [1, 0, 0, -1, 1, 1, 2, 65_001] {
        int(&mut machine, number);
    }
    extension(&mut out, 3, 4, &machine);
    let mut floats = Vec::new();
    double(&mut floats, SYSMIS);
    double(&mut floats, HIGHEST);
    double(&mut floats, lowest());
    extension(&mut out, 4, 8, &floats);
    let mut cases = Vec::new();
    long(&mut cases, 1);
    long(&mut cases, rows as i64);
    extension(&mut out, 16, 8, &cases);
    // How each record is shown: its level, its width on the screen and its side.
    let mut display = Vec::new();
    for (variable, widths) in planned.iter().zip(&widths) {
        for _ in widths {
            int(&mut display, variable.measure);
            int(
                &mut display,
                if variable.width == 0 {
                    i32::from(variable.print.width)
                } else {
                    variable.width.min(40) as i32
                },
            );
            int(&mut display, i32::from(variable.width == 0));
        }
    }
    if !display.is_empty() {
        extension(&mut out, 11, 4, &display);
    }
    // The names, by the names of eight bytes.
    let long_names: Vec<String> = planned
        .iter()
        .zip(&short)
        .map(|(variable, short)| format!("{}={}", short[0], variable.name))
        .collect();
    if !long_names.is_empty() {
        extension(&mut out, 13, 1, long_names.join("\t").as_bytes());
    }
    // The texts wider than 255 bytes, with their widths.
    let mut very_long = Vec::new();
    for (variable, short) in planned.iter().zip(&short) {
        if variable.width > 255 {
            very_long.extend_from_slice(format!("{}={:05}", short[0], variable.width).as_bytes());
            very_long.extend_from_slice(b"\0\t");
        }
    }
    if !very_long.is_empty() {
        extension(&mut out, 14, 1, &very_long);
    }
    extension(&mut out, 20, 1, b"UTF-8");
    // The labels of the values of texts wider than eight bytes.
    let mut long_labels = Vec::new();
    for variable in &planned {
        if variable.width > 8 && !variable.text_labels.is_empty() {
            int(&mut long_labels, variable.name.len() as i32);
            long_labels.extend_from_slice(variable.name.as_bytes());
            int(&mut long_labels, variable.width as i32);
            int(&mut long_labels, variable.text_labels.len() as i32);
            for (code, label) in &variable.text_labels {
                int(&mut long_labels, variable.width as i32);
                field(&mut long_labels, code, variable.width);
                int(&mut long_labels, label.len() as i32);
                long_labels.extend_from_slice(label);
            }
        }
    }
    if !long_labels.is_empty() {
        extension(&mut out, 21, 1, &long_labels);
    }
    // What texts wider than eight bytes declare missing.
    let mut long_missing = Vec::new();
    for variable in &planned {
        if let Declared::Texts(texts) = &variable.declared
            && variable.width > 8
        {
            int(&mut long_missing, variable.name.len() as i32);
            long_missing.extend_from_slice(variable.name.as_bytes());
            long_missing.push(texts.len() as u8);
            for text in texts {
                int(&mut long_missing, 8);
                field(&mut long_missing, text.as_bytes(), 8);
            }
        }
    }
    if !long_missing.is_empty() {
        extension(&mut out, 22, 1, &long_missing);
    }
    int(&mut out, 999);
    int(&mut out, 0);

    // The cases, packed by codes.
    let mut packed = Packed {
        out: Vec::new(),
        codes: [0; 8],
        next: 0,
        follow: Vec::new(),
    };
    let mut chunk = Vec::new();
    for row in 0..rows {
        for (variable, widths) in planned.iter().zip(&widths) {
            match &variable.cells {
                Cells::Numbers(values) => packed.put(Eight::Number(values[row])),
                Cells::Texts(texts) => {
                    // A text goes into its records 255 bytes at a time, each record
                    // filled with blanks to its eights. The last record is wider than what
                    // is left of the longest text.
                    let text = &texts[row];
                    let mut at = 0;
                    for width in widths {
                        let here = (text.len() - at).min(*width);
                        chunk.clear();
                        chunk.extend_from_slice(&text[at..at + here]);
                        chunk.resize(width.div_ceil(8).max(1) * 8, b' ');
                        at += here;
                        for eight in chunk.as_chunks::<8>().0 {
                            packed.put(Eight::Text(*eight));
                        }
                    }
                }
            }
        }
    }
    packed.flush();
    if packing == Packing::Codes {
        out.extend_from_slice(&packed.out);
        return Ok(out);
    }

    // The same packed again by zlib, block by block, with the list of the blocks after
    // them.
    let head = out.len() as i64;
    let mut blocks = Vec::new();
    let mut listed = Vec::new();
    let mut unpacked_at = head;
    let mut packed_at = head + 24;
    for block in packed.out.chunks(BLOCK) {
        let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(6));
        encoder.write_all(block).expect("writing to memory");
        let bytes = encoder.finish().expect("writing to memory");
        listed.push((
            unpacked_at,
            packed_at,
            block.len() as i32,
            bytes.len() as i32,
        ));
        unpacked_at += block.len() as i64;
        packed_at += bytes.len() as i64;
        blocks.extend_from_slice(&bytes);
    }
    long(&mut out, head);
    long(&mut out, packed_at);
    long(&mut out, 24 + 24 * listed.len() as i64);
    out.extend_from_slice(&blocks);
    long(&mut out, -(BIAS as i64));
    long(&mut out, 0);
    int(&mut out, BLOCK as i32);
    int(&mut out, listed.len() as i32);
    for (unpacked_at, packed_at, unpacked, packed) in listed {
        long(&mut out, unpacked_at);
        long(&mut out, packed_at);
        int(&mut out, unpacked);
        int(&mut out, packed);
    }
    Ok(out)
}
