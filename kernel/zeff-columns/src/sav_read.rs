//! An SPSS system file, `.sav` or `.zsav`, read as a table (Language Reference, sections 4.3
//! and 6.1; release 0.12.0, step 8a).
//!
//! A system file is a dictionary and then the data. The dictionary is a header of 176 bytes
//! and a run of records, each beginning with a number that says what it is: a variable, a set
//! of value labels and the variables it belongs to, the documents, or an extension, which is
//! how the format grew (long names, text wider than 255 bytes, the measurement level, the
//! encoding). The data are the cases one after another, every value in eight bytes or a
//! multiple of eight. They are written plainly, or packed by a code of one byte for each
//! eight (a small whole number, a blank, a missing value, or "the eight bytes follow"), or so
//! packed and then packed again by zlib in blocks, which is a `.zsav`.
//!
//! A file says by its numbers whether the least or the most significant byte comes first, and
//! by name or by the number of a code page how its text is written. UTF-8 and Windows-1252
//! are read here. For any other the caller gives the decoder, which [`encoding`] lets it
//! choose.
//!
//! A variable is read by its width and its print format:
//!
//! | In the file | In Zeff |
//! | --- | --- |
//! | text of any width | Str, the blanks at its end left off |
//! | a number shown without decimals, every value whole | Int |
//! | any other number | Float |
//! | `DATE`, `ADATE`, `EDATE`, `JDATE`, `SDATE` | Date |
//! | `WKYR` | Date: the day the value holds |
//! | `DATETIME`, `YMDHMS` | DateTime |
//! | `TIME`, `DTIME`, `MTIME` | Duration |
//! | `MOYR` | Period, of months |
//! | `QYR` | Period, of quarters |
//!
//! A variable whose measurement level is nominal or ordinal, which has value labels, and
//! whose every value in the file has one, is read as a Category with the labels as its
//! levels in the order of their codes, ordered where the level is ordinal. The system-missing
//! value is `NA`. So is every value the dictionary declares missing, and what it declares is
//! kept in `missing_codes`.
//!
//! Every length the file gives is held to the bytes that are there before anything is taken,
//! so a file cut at any byte, or with any byte changed, is refused or read and never stops
//! the engine. [`read`] gives the table with what the reading met, and [`schema`] the columns
//! and their types. Nothing here opens a file.

use crate::column::{Column, ColumnType, Missing};
use crate::declaration::Frequency;
use crate::dta_read::{Decode, from_windows_1252};
use crate::metadata::{MetadataKey, format_json_strings, format_value_labels};
use crate::table::Table;
use std::collections::HashMap;
use std::io::Read as _;

/// The bytes of the header.
const HEADER: usize = 176;

/// The days from 14 October 1582, where SPSS counts its seconds from, to 1970.
const DAYS_TO_1970: i64 = 141_428;

/// The seconds of a day.
const DAY: f64 = 86_400.0;

/// The most a block of a `.zsav` may say it unpacks to. SPSS writes blocks of four megabytes.
pub const BLOCK_MOST: usize = 64 << 20;

/// The most value labels a file may give its variables, each label counted once for each
/// variable it is given to. One set of labels may be given to any number of variables, so a
/// file of a megabyte could otherwise ask for thousands of millions of them.
pub const LABELS_MOST: usize = 2_000_000;

/// The part of a file a text stands in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// The label of the file.
    FileLabel,
    /// The name of the variable at this position, from 0.
    Name(usize),
    /// The label of a variable.
    Label(String),
    /// A label of a value of this variable.
    ValueLabel(String),
    /// A value this variable declares missing.
    MissingCode(String),
    /// The value of a variable in a row, from 0.
    Value { column: String, row: usize },
}

/// Why a file is not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavError {
    /// The first bytes are not those of an SPSS system file.
    NotSpss,
    /// A system file of a kind that is not read, in words: one written in EBCDIC, with
    /// numbers that are not IEEE doubles, or with more value labels than [`LABELS_MOST`].
    Unread(&'static str),
    /// The file ends inside the part named.
    Cut(&'static str),
    /// A part of the file is not as the format lays it out, in words.
    Damaged(String),
    /// A text whose bytes are not of the encoding the file is read in.
    Text(Place),
    /// The file's text is in the encoding named, which is read only with a decoder.
    Encoding(String),
    /// Two variables have one name.
    RepeatedName(String),
}

/// How the data of a file are packed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Packing {
    /// Every value in its eight bytes.
    Plain,
    /// A code of one byte for each eight.
    Codes,
    /// The codes, packed again by zlib in blocks: a `.zsav`.
    Zlib,
    /// Not packed at all: a portable file, whose numbers are written out as text.
    Portable,
}

/// Why a variable with value labels and a nominal or ordinal level is not a Category.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeptAsCodes {
    /// Some value in the file has no label.
    Unlabelled,
    /// Two codes have one label.
    RepeatedLabel,
}

/// What the reading of one variable met.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Met {
    /// The values the dictionary declares missing, read as `NA`.
    pub declared_missing: usize,
    /// The dates, times and periods beyond what their type holds, read as `NA`.
    pub beyond: usize,
    /// The dates and periods that hold more than their format shows, read as the day or the
    /// period they lie in: a date with a time of day, and a month or a quarter that is not
    /// the first midnight of a month.
    pub not_whole: usize,
    /// The variable has value labels and is read as a date, a time, a span or a period, which
    /// hold none.
    pub labels_dropped: bool,
    /// The variable counts weeks of a year, by its format `WKYR`, and is read as the day.
    pub week_as_day: bool,
    /// The variable has value labels and a nominal or ordinal level and is not a Category.
    pub kept_as_codes: Option<KeptAsCodes>,
}

/// What the reading of a file met.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    /// The program that wrote the file, as the file names it.
    pub product: String,
    /// The label of the file, or the empty text.
    pub label: String,
    pub packing: Packing,
    /// The most significant byte of a number comes first.
    pub big_endian: bool,
    /// The encoding of the text as the file names it; `None` where it names none.
    pub encoding: Option<String>,
    /// The lines of documents the file holds. None is read.
    pub documents: usize,
    /// The variable the file's cases are weighted by.
    pub weight: Option<String>,
    /// One entry for each variable, in the file's order.
    pub met: Vec<Met>,
}

/// A file read.
#[derive(Debug, Clone)]
pub struct Read {
    pub table: Table,
    pub facts: Facts,
}

/// Whether the bytes begin as a system file does.
pub fn begins(bytes: &[u8]) -> bool {
    bytes.starts_with(b"$FL2") || bytes.starts_with(b"$FL3")
}

// ----- the bytes -----

/// The bytes of a file, read from the front.
struct Bytes<'a> {
    all: &'a [u8],
    at: usize,
    big: bool,
}

impl<'a> Bytes<'a> {
    fn left(&self) -> usize {
        self.all.len() - self.at
    }

    fn take(&mut self, length: usize, part: &'static str) -> Result<&'a [u8], SavError> {
        if length > self.left() {
            return Err(SavError::Cut(part));
        }
        let taken = &self.all[self.at..self.at + length];
        self.at += length;
        Ok(taken)
    }

    fn i32(&mut self, part: &'static str) -> Result<i32, SavError> {
        let four: [u8; 4] = self.take(4, part)?.try_into().expect("four bytes");
        Ok(if self.big {
            i32::from_be_bytes(four)
        } else {
            i32::from_le_bytes(four)
        })
    }

    fn eight(&mut self, part: &'static str) -> Result<[u8; 8], SavError> {
        Ok(self.take(8, part)?.try_into().expect("eight bytes"))
    }

    fn i64(&mut self, part: &'static str) -> Result<i64, SavError> {
        let eight = self.eight(part)?;
        Ok(if self.big {
            i64::from_be_bytes(eight)
        } else {
            i64::from_le_bytes(eight)
        })
    }

    /// A count that the file gives, never negative.
    fn count(&mut self, part: &'static str) -> Result<usize, SavError> {
        usize::try_from(self.i32(part)?)
            .map_err(|_| SavError::Damaged(format!("{part} gives a count below zero")))
    }
}

fn double(eight: [u8; 8], big: bool) -> f64 {
    if big {
        f64::from_be_bytes(eight)
    } else {
        f64::from_le_bytes(eight)
    }
}

/// A text without the blanks and the zero bytes at its end.
fn trimmed(bytes: &[u8]) -> &[u8] {
    let end = bytes
        .iter()
        .rposition(|byte| *byte != b' ' && *byte != 0)
        .map_or(0, |last| last + 1);
    &bytes[..end]
}

/// A value of text without the blanks at its end, as SPSS pads one.
pub(crate) fn unpadded(bytes: &[u8]) -> &[u8] {
    let end = bytes
        .iter()
        .rposition(|byte| *byte != b' ')
        .map_or(0, |last| last + 1);
    &bytes[..end]
}

// ----- the dictionary as the file holds it -----

/// The kinds of format and the names SPSS gives them.
const FORMATS: [(u8, &str); 37] = [
    (1, "A"),
    (2, "AHEX"),
    (3, "COMMA"),
    (4, "DOLLAR"),
    (5, "F"),
    (6, "IB"),
    (7, "PIBHEX"),
    (8, "P"),
    (9, "PIB"),
    (10, "PK"),
    (11, "RB"),
    (12, "RBHEX"),
    (15, "Z"),
    (16, "N"),
    (17, "E"),
    (20, "DATE"),
    (21, "TIME"),
    (22, "DATETIME"),
    (23, "ADATE"),
    (24, "JDATE"),
    (25, "DTIME"),
    (26, "WKDAY"),
    (27, "MONTH"),
    (28, "MOYR"),
    (29, "QYR"),
    (30, "WKYR"),
    (31, "PCT"),
    (32, "DOT"),
    (33, "CCA"),
    (34, "CCB"),
    (35, "CCC"),
    (36, "CCD"),
    (37, "CCE"),
    (38, "EDATE"),
    (39, "SDATE"),
    (40, "MTIME"),
    (41, "YMDHMS"),
];

/// A print format: what it shows, in how many places, with how many decimals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Format {
    pub(crate) kind: u8,
    pub(crate) width: u8,
    pub(crate) decimals: u8,
}

impl Format {
    fn of(packed: i32) -> Format {
        Format {
            kind: (packed >> 16) as u8,
            width: (packed >> 8) as u8,
            decimals: packed as u8,
        }
    }

    /// The name SPSS gives the kind.
    fn name(self) -> Option<&'static str> {
        FORMATS
            .iter()
            .find(|(kind, _)| *kind == self.kind)
            .map(|(_, name)| *name)
    }

    /// The format a text names, as [`Format::text`] writes one.
    pub(crate) fn parse(text: &str) -> Option<Format> {
        let digits = text.find(|c: char| c.is_ascii_digit())?;
        let (name, size) = text.split_at(digits);
        let (kind, _) = FORMATS.iter().find(|(_, known)| *known == name)?;
        let (width, decimals) = size.split_once('.').unwrap_or((size, "0"));
        Some(Format {
            kind: *kind,
            width: width.parse().ok()?,
            decimals: decimals.parse().ok()?,
        })
    }

    /// The format as SPSS writes it: `F8.2`, `A12`, `DATE11`.
    fn text(self) -> Option<String> {
        let name = self.name()?;
        Some(if self.decimals > 0 {
            format!("{name}{}.{}", self.width, self.decimals)
        } else {
            format!("{name}{}", self.width)
        })
    }
}

/// What a number counts, by its print format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Counts {
    /// A number and nothing more.
    Plain,
    /// Seconds from 14 October 1582, shown as a day.
    Day,
    /// The same, shown as a week of a year.
    Week,
    /// The same, shown as a moment.
    Moment,
    /// Seconds, shown as a span of time.
    Span,
    /// Seconds from 14 October 1582, shown as a month or a quarter.
    Period(Frequency),
}

pub(crate) fn counts(format: Format) -> Counts {
    match format.kind {
        20 | 23 | 24 | 38 | 39 => Counts::Day,
        30 => Counts::Week,
        22 | 41 => Counts::Moment,
        21 | 25 | 40 => Counts::Span,
        28 => Counts::Period(Frequency::Month),
        29 => Counts::Period(Frequency::Quarter),
        _ => Counts::Plain,
    }
}

/// A variable record: one for each variable, and one for each text wider than 255 bytes for
/// each 255 of them.
struct Record<'a> {
    /// The place of its first eight bytes in a case, counted in eights.
    slot: usize,
    /// The bytes of its text; 0 for a number.
    width: usize,
    /// The eights of a case the dictionary gives it: its own, and one for each record that
    /// continues it.
    eights: usize,
    name: &'a [u8],
    label: Option<&'a [u8]>,
    print: Format,
    /// The values declared missing, and whether the first two are the ends of a range.
    missing: Vec<[u8; 8]>,
    range: bool,
}

/// The labels of some values, and the variables they belong to by the places of their first
/// eight bytes, counted from 1.
struct LabelSet<'a> {
    labels: Vec<([u8; 8], &'a [u8])>,
    slots: Vec<usize>,
}

/// The dictionary of a file, with its texts still as bytes.
struct Dictionary<'a> {
    big: bool,
    packing: Packing,
    bias: f64,
    /// The cases the file says it holds.
    rows: Option<u64>,
    product: &'a [u8],
    label: &'a [u8],
    /// The place of the weight variable's first eight bytes, counted from 1; 0 for none.
    weight: usize,
    records: Vec<Record<'a>>,
    /// The eights of a case, and for each whether it holds text.
    slots: Vec<bool>,
    label_sets: Vec<LabelSet<'a>>,
    documents: usize,
    /// The number of the code page.
    code_page: Option<i32>,
    /// The system-missing value.
    sysmis: f64,
    lowest: f64,
    highest: f64,
    display: Option<Vec<i32>>,
    long_names: Option<&'a [u8]>,
    very_long: Option<&'a [u8]>,
    encoding: Option<&'a [u8]>,
    long_labels: Option<&'a [u8]>,
    long_missing: Option<&'a [u8]>,
    /// Where the data begin.
    data: usize,
}

fn dictionary(all: &[u8]) -> Result<Dictionary<'_>, SavError> {
    if !begins(all) {
        return Err(if all.starts_with(&[0x5b, 0xc6, 0xd3, 0xf2]) {
            SavError::Unread("written in EBCDIC")
        } else {
            SavError::NotSpss
        });
    }
    if all.len() < HEADER {
        return Err(SavError::Cut("the header"));
    }
    // The layout code is 2 or 3, read in the order of bytes the file is written in.
    let code: [u8; 4] = all[64..68].try_into().expect("four bytes");
    let big = match (i32::from_le_bytes(code), i32::from_be_bytes(code)) {
        (2 | 3, _) => false,
        (_, 2 | 3) => true,
        _ => {
            return Err(SavError::Damaged(
                "the header does not say in which order the bytes of a number come".to_owned(),
            ));
        }
    };
    let mut bytes = Bytes { all, at: 4, big };
    let product = bytes.take(60, "the header")?;
    bytes.take(8, "the header")?;
    let packing = match bytes.i32("the header")? {
        0 => Packing::Plain,
        1 => Packing::Codes,
        2 => Packing::Zlib,
        other => {
            return Err(SavError::Damaged(format!(
                "the header names a packing of the data that there is not, {other}"
            )));
        }
    };
    let weight = usize::try_from(bytes.i32("the header")?).unwrap_or(0);
    let rows = u64::try_from(bytes.i32("the header")?).ok();
    let bias = double(bytes.eight("the header")?, big);
    bytes.take(17, "the header")?;
    let label = bytes.take(64, "the header")?;
    bytes.take(3, "the header")?;

    let mut d = Dictionary {
        big,
        packing,
        bias,
        rows,
        product,
        label,
        weight,
        records: Vec::new(),
        slots: Vec::new(),
        label_sets: Vec::new(),
        documents: 0,
        code_page: None,
        sysmis: -f64::MAX,
        lowest: f64::from_bits((-f64::MAX).to_bits() - 1),
        highest: f64::MAX,
        display: None,
        long_names: None,
        very_long: None,
        encoding: None,
        long_labels: None,
        long_missing: None,
        data: 0,
    };
    loop {
        match bytes.i32("the dictionary")? {
            2 => variable(&mut bytes, &mut d)?,
            3 => labels(&mut bytes, &mut d)?,
            6 => {
                let lines = bytes.count("the documents")?;
                let length = lines
                    .checked_mul(80)
                    .ok_or(SavError::Cut("the documents"))?;
                bytes.take(length, "the documents")?;
                d.documents += lines;
            }
            7 => extension(&mut bytes, &mut d)?,
            999 => {
                bytes.take(4, "the dictionary")?;
                break;
            }
            other => {
                return Err(SavError::Damaged(format!(
                    "the dictionary holds a record of a kind there is not, {other}"
                )));
            }
        }
    }
    // A text has an eight for each eight bytes of its width, and a number has one.
    if d.records
        .iter()
        .any(|record| record.eights != record.width.div_ceil(8).max(1))
    {
        return Err(SavError::Damaged(
            "a text of the dictionary does not have the eights its width asks for".to_owned(),
        ));
    }
    d.data = bytes.at;
    Ok(d)
}

fn variable<'a>(bytes: &mut Bytes<'a>, d: &mut Dictionary<'a>) -> Result<(), SavError> {
    const PART: &str = "a variable";
    let width = bytes.i32(PART)?;
    let has_label = bytes.i32(PART)?;
    let missing = bytes.i32(PART)?;
    let print = Format::of(bytes.i32(PART)?);
    bytes.i32(PART)?;
    let name = bytes.take(8, PART)?;
    let label = match has_label {
        0 => None,
        1 => {
            let length = bytes.count("the label of a variable")?;
            // The label is padded to a multiple of four bytes.
            let padded = length
                .checked_next_multiple_of(4)
                .ok_or(SavError::Cut("the label of a variable"))?;
            Some(&bytes.take(padded, "the label of a variable")?[..length])
        }
        other => {
            return Err(SavError::Damaged(format!(
                "a variable says neither that it has a label nor that it has none, but {other}"
            )));
        }
    };
    // Up to three values, or a range, which has two ends, with one value beside it or none.
    if !matches!(missing, -3 | -2 | 0..=3) || (width != 0 && missing < 0) {
        return Err(SavError::Damaged(format!(
            "a variable declares its missing values in a way there is not, {missing}"
        )));
    }
    let mut declared = Vec::new();
    for _ in 0..missing.unsigned_abs() {
        declared.push(bytes.eight("the missing values of a variable")?);
    }
    match width {
        // The eights after the first of a text wider than eight bytes.
        -1 => {
            let continued = d.records.last_mut().filter(|record| record.width != 0);
            let Some(continued) = continued else {
                return Err(SavError::Damaged(
                    "the dictionary continues a text where none begins".to_owned(),
                ));
            };
            continued.eights += 1;
            d.slots.push(true);
        }
        0..=255 => {
            d.records.push(Record {
                slot: d.slots.len(),
                width: width as usize,
                eights: 1,
                name,
                label,
                print,
                missing: declared,
                range: missing < 0,
            });
            d.slots.push(width != 0);
        }
        other => {
            return Err(SavError::Damaged(format!(
                "a variable has a width there is not, {other}"
            )));
        }
    }
    Ok(())
}

fn labels<'a>(bytes: &mut Bytes<'a>, d: &mut Dictionary<'a>) -> Result<(), SavError> {
    const PART: &str = "the value labels";
    let count = bytes.count(PART)?;
    let mut labels = Vec::new();
    for _ in 0..count {
        let value = bytes.eight(PART)?;
        let length = usize::from(bytes.take(1, PART)?[0]);
        // The length and the text together are padded to a multiple of eight bytes.
        let padded = (length + 1).next_multiple_of(8) - 1;
        labels.push((value, &bytes.take(padded, PART)?[..length]));
    }
    if bytes.i32(PART)? != 4 {
        return Err(SavError::Damaged(
            "value labels are not followed by the variables they belong to".to_owned(),
        ));
    }
    let count = bytes.count(PART)?;
    let mut slots = Vec::new();
    for _ in 0..count {
        slots.push(bytes.count(PART)?);
    }
    d.label_sets.push(LabelSet { labels, slots });
    Ok(())
}

fn extension<'a>(bytes: &mut Bytes<'a>, d: &mut Dictionary<'a>) -> Result<(), SavError> {
    const PART: &str = "an extension of the dictionary";
    let kind = bytes.i32(PART)?;
    let size = bytes.count(PART)?;
    let count = bytes.count(PART)?;
    let length = size.checked_mul(count).ok_or(SavError::Cut(PART))?;
    let big = bytes.big;
    let content = bytes.take(length, PART)?;
    let mut inner = Bytes {
        all: content,
        at: 0,
        big,
    };
    match kind {
        // What the machine that wrote the file is: its numbers and its characters.
        3 if size == 4 && count >= 8 => {
            let mut numbers = [0i32; 8];
            for number in &mut numbers {
                *number = inner.i32(PART)?;
            }
            if numbers[4] != 1 {
                return Err(SavError::Unread("with numbers that are not IEEE doubles"));
            }
            d.code_page = Some(numbers[7]);
        }
        // The system-missing value, and the highest and the lowest number.
        4 if size == 8 && count >= 3 => {
            d.sysmis = double(inner.eight(PART)?, big);
            d.highest = double(inner.eight(PART)?, big);
            d.lowest = double(inner.eight(PART)?, big);
        }
        // How each variable is shown: its measurement level among the rest.
        11 if size == 4 => {
            let mut numbers = Vec::new();
            for _ in 0..count {
                numbers.push(inner.i32(PART)?);
            }
            d.display = Some(numbers);
        }
        13 if size == 1 => d.long_names = Some(content),
        14 if size == 1 => d.very_long = Some(content),
        // The number of cases, where 32 bits do not hold it.
        16 if size == 8 && count >= 2 => {
            inner.i64(PART)?;
            if let Ok(rows) = u64::try_from(inner.i64(PART)?) {
                d.rows = Some(rows);
            }
        }
        20 if size == 1 => d.encoding = Some(content),
        21 if size == 1 => d.long_labels = Some(content),
        22 if size == 1 => d.long_missing = Some(content),
        _ => {}
    }
    Ok(())
}

// ----- the text -----

/// How the file's text is written.
enum Written {
    Utf8,
    /// Windows-1252, which ISO 8859-1 and ASCII are read as.
    Latin,
    /// Another encoding, by the name the file gives or the number of its code page.
    Other(String),
}

fn written(d: &Dictionary<'_>) -> Result<(Option<String>, Written), SavError> {
    if let Some(name) = d.encoding {
        let name: String = trimmed(name).iter().map(|b| char::from(*b)).collect();
        let how = match name.to_ascii_uppercase().as_str() {
            "UTF-8" | "UTF8" => Written::Utf8,
            "WINDOWS-1252" | "CP1252" | "ISO-8859-1" | "ISO8859-1" | "LATIN1" | "US-ASCII"
            | "ASCII" | "ANSI_X3.4-1968" => Written::Latin,
            _ => Written::Other(name.clone()),
        };
        return Ok((Some(name), how));
    }
    Ok(match d.code_page {
        None => (None, Written::Latin),
        Some(1) => return Err(SavError::Unread("written in EBCDIC")),
        // 2 and 3 are 7-bit and 8-bit ASCII, as the oldest files say.
        Some(2 | 3 | 1252 | 20_127 | 28_591) => (None, Written::Latin),
        Some(65_001) => (Some("UTF-8".to_owned()), Written::Utf8),
        Some(page) => {
            let name = format!("cp{page}");
            (Some(name.clone()), Written::Other(name))
        }
    })
}

/// The encoding a file's text is in, where it is one that is read only with a decoder: the
/// name the file gives, or `cp` and the number of its code page. `None` for UTF-8 and
/// Windows-1252, which are read without one.
pub fn encoding(bytes: &[u8]) -> Result<Option<String>, SavError> {
    Ok(match written(&dictionary(bytes)?)?.1 {
        Written::Other(name) => Some(name),
        Written::Utf8 | Written::Latin => None,
    })
}

/// The reader of the file's text.
pub(crate) struct Text<'a> {
    pub(crate) decode: Option<Decode<'a>>,
    pub(crate) utf8: bool,
}

impl Text<'_> {
    pub(crate) fn read(
        &self,
        bytes: &[u8],
        place: impl FnOnce() -> Place,
    ) -> Result<String, SavError> {
        match self.decode {
            Some(decode) => decode(bytes).ok_or_else(|| SavError::Text(place())),
            None if self.utf8 => std::str::from_utf8(bytes)
                .map(str::to_owned)
                .map_err(|_| SavError::Text(place())),
            None => Ok(bytes.iter().map(|byte| from_windows_1252(*byte)).collect()),
        }
    }
}

// ----- the variables -----

/// What a variable declares missing.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Declared {
    Nothing,
    Numbers {
        values: Vec<f64>,
        range: Option<(f64, f64)>,
    },
    Texts(Vec<String>),
}

/// A variable, a text wider than 255 bytes put together from its records.
pub(crate) struct Variable {
    pub(crate) name: String,
    pub(crate) label: String,
    /// The bytes of its text; 0 for a number.
    pub(crate) width: usize,
    /// Where its bytes lie in a case: the first eight of each piece, and the bytes of it
    /// that are the variable's.
    pub(crate) pieces: Vec<(usize, usize)>,
    pub(crate) print: Format,
    pub(crate) declared: Declared,
    pub(crate) measure: i32,
    /// The labels of its values, in the order of their codes and each code once: of
    /// numbers, or of texts.
    pub(crate) number_labels: Vec<(f64, String)>,
    pub(crate) text_labels: Vec<(String, String)>,
}

/// The pairs of an extension that maps names: `KEY=value`, one after another, tabs between.
fn pairs(content: &[u8]) -> impl Iterator<Item = (&[u8], &[u8])> {
    content.split(|byte| *byte == b'\t').filter_map(|pair| {
        let at = pair.iter().position(|byte| *byte == b'=')?;
        Some((trimmed(&pair[..at]), trimmed(&pair[at + 1..])))
    })
}

/// The first variable of each name, whatever the case of its ASCII letters, which SPSS does
/// not tell apart.
fn by_name<'a>(names: impl Iterator<Item = &'a str>) -> HashMap<String, usize> {
    let mut by_name = HashMap::new();
    for (index, name) in names.enumerate() {
        by_name.entry(name.to_ascii_uppercase()).or_insert(index);
    }
    by_name
}

fn variables(d: &Dictionary<'_>, text: &Text<'_>) -> Result<Vec<Variable>, SavError> {
    // The measurement levels, one set of numbers for each record: two or three to a set.
    let mut measures = vec![0i32; d.records.len()];
    if let Some(display) = &d.display
        && !d.records.is_empty()
    {
        let each = display.len() / d.records.len();
        if matches!(each, 2 | 3) && each * d.records.len() == display.len() {
            for (measure, set) in measures.iter_mut().zip(display.chunks(each)) {
                *measure = set[0];
            }
        }
    }
    // The texts wider than 255 bytes: the name of the first record of each, and its width.
    let mut wide: HashMap<String, usize> = HashMap::new();
    if let Some(content) = d.very_long {
        for (name, width) in pairs(content) {
            let name = text.read(name, || Place::Name(0))?;
            let width = std::str::from_utf8(width)
                .ok()
                .and_then(|digits| digits.parse::<usize>().ok())
                .filter(|width| (256..=32_767).contains(width))
                .ok_or_else(|| {
                    SavError::Damaged(format!(
                        "the dictionary gives the wide text `{name}` a width there is not"
                    ))
                })?;
            wide.insert(name.to_ascii_uppercase(), width);
        }
    }
    // The long names by the short ones, for the place a refusal names: a variable is known
    // to its reader by its long name. A name that cannot be read is refused below, in its
    // turn.
    let mut longer: HashMap<String, String> = HashMap::new();
    if let Some(content) = d.long_names {
        for (short, long) in pairs(content) {
            if let (Ok(short), Ok(long)) = (
                text.read(short, || Place::Name(0)),
                text.read(long, || Place::Name(0)),
            ) {
                longer.entry(short.to_ascii_uppercase()).or_insert(long);
            }
        }
    }
    let known_as = |short: &str| {
        longer
            .get(&short.to_ascii_uppercase())
            .cloned()
            .unwrap_or_else(|| short.to_owned())
    };
    let mut made: Vec<(String, Variable)> = Vec::new();
    let mut at = 0;
    while at < d.records.len() {
        let record = &d.records[at];
        let short = text.read(trimmed(record.name), || Place::Name(made.len()))?;
        let label = match record.label {
            Some(label) => text.read(trimmed(label), || Place::Label(known_as(&short)))?,
            None => String::new(),
        };
        let eights = |width: usize| width.div_ceil(8).max(1);
        let mut pieces = vec![(
            record.slot,
            record.width.max(8).min(eights(record.width) * 8),
        )];
        let mut width = record.width;
        let mut records = 1;
        if record.width > 0 {
            pieces[0].1 = record.width;
            if let Some(&whole) = wide.get(&short.to_ascii_uppercase()) {
                // A wide text is cut into records of 255 bytes, one for each 252 of its
                // width, and the last holds what is left.
                records = whole.div_ceil(252);
                let segments = d.records.get(at..at + records).ok_or_else(|| {
                    SavError::Damaged(format!(
                        "the dictionary does not hold the whole of the wide text `{short}`"
                    ))
                })?;
                pieces.clear();
                let mut left = whole;
                for segment in segments {
                    if segment.width == 0 {
                        return Err(SavError::Damaged(format!(
                            "a number stands where the wide text `{short}` goes on"
                        )));
                    }
                    let here = segment.width.min(left);
                    pieces.push((segment.slot, here));
                    left -= here;
                }
                if left > 0 {
                    return Err(SavError::Damaged(format!(
                        "the dictionary does not hold the whole of the wide text `{short}`"
                    )));
                }
                width = whole;
            }
        }
        for (slot, bytes) in &pieces {
            if slot + bytes.div_ceil(8).max(1) > d.slots.len() {
                return Err(SavError::Damaged(format!(
                    "the dictionary does not hold the whole of the text `{short}`"
                )));
            }
        }
        let declared = if record.missing.is_empty() {
            Declared::Nothing
        } else if record.width == 0 {
            let numbers: Vec<f64> = record
                .missing
                .iter()
                .map(|eight| double(*eight, d.big))
                .collect();
            if record.range {
                Declared::Numbers {
                    range: Some((numbers[0], numbers[1])),
                    values: numbers[2..].to_vec(),
                }
            } else {
                Declared::Numbers {
                    range: None,
                    values: numbers,
                }
            }
        } else {
            let mut texts = Vec::new();
            for eight in &record.missing {
                let code = unpadded(&eight[..record.width.min(8)]);
                texts.push(text.read(code, || Place::MissingCode(known_as(&short)))?);
            }
            Declared::Texts(texts)
        };
        made.push((
            short.clone(),
            Variable {
                name: short,
                label,
                width,
                pieces,
                print: record.print,
                declared,
                measure: measures[at],
                number_labels: Vec::new(),
                text_labels: Vec::new(),
            },
        ));
        at += records;
    }
    // The long names, by the short ones.
    if let Some(content) = d.long_names {
        let by_short = by_name(made.iter().map(|(name, _)| name.as_str()));
        for (short, long) in pairs(content) {
            let short = text.read(short, || Place::Name(0))?;
            if let Some(&index) = by_short.get(&short.to_ascii_uppercase()) {
                made[index].1.name = text.read(long, || Place::Name(index))?;
            }
        }
    }
    // The labels of values, by the places of the variables in a case.
    let by_slot: HashMap<usize, usize> = made
        .iter()
        .enumerate()
        .map(|(index, (_, variable))| (variable.pieces[0].0, index))
        .collect();
    // The labels given so far, each counted once for each variable it is given to.
    let mut given = 0usize;
    let mut give = |labels: usize| {
        given = given.saturating_add(labels);
        if given > LABELS_MOST {
            return Err(SavError::Unread(
                "with more than two million value labels over its variables",
            ));
        }
        Ok(())
    };
    let mut named = std::collections::HashSet::new();
    for set in &d.label_sets {
        // A set gives a variable its labels once, however often it names it.
        named.clear();
        for slot in &set.slots {
            // A place that is no variable's is passed over, as SPSS and R pass over it.
            let Some(&index) = slot.checked_sub(1).and_then(|slot| by_slot.get(&slot)) else {
                continue;
            };
            let variable = &mut made[index].1;
            if variable.width > 8 || !named.insert(index) {
                continue;
            }
            give(set.labels.len())?;
            for (value, label) in &set.labels {
                let label = text.read(label, || Place::ValueLabel(variable.name.clone()))?;
                if variable.width == 0 {
                    variable.number_labels.push((double(*value, d.big), label));
                } else {
                    let code = unpadded(&value[..variable.width]);
                    let code = text.read(code, || Place::ValueLabel(variable.name.clone()))?;
                    variable.text_labels.push((code, label));
                }
            }
        }
    }
    let mut variables: Vec<Variable> = made.into_iter().map(|(_, variable)| variable).collect();
    let by_long = by_name(variables.iter().map(|variable| variable.name.as_str()));
    let index_of = |name: &str| by_long.get(&name.to_ascii_uppercase()).copied();
    // The labels of the values of texts wider than eight bytes.
    if let Some(content) = d.long_labels {
        const PART: &str = "the value labels of a text";
        let mut inner = Bytes {
            all: content,
            at: 0,
            big: d.big,
        };
        while inner.left() > 0 {
            let length = inner.count(PART)?;
            let name = text.read(inner.take(length, PART)?, || Place::Name(0))?;
            inner.i32(PART)?;
            let index = index_of(&name);
            for _ in 0..inner.count(PART)? {
                let length = inner.count(PART)?;
                let code = unpadded(inner.take(length, PART)?);
                let length = inner.count(PART)?;
                let label = inner.take(length, PART)?;
                if let Some(index) = index
                    && variables[index].width > 0
                {
                    give(1)?;
                    let code = text.read(code, || Place::ValueLabel(name.clone()))?;
                    let label = text.read(label, || Place::ValueLabel(name.clone()))?;
                    variables[index].text_labels.push((code, label));
                }
            }
        }
    }
    // The missing values of texts wider than eight bytes.
    if let Some(content) = d.long_missing {
        const PART: &str = "the missing values of a text";
        let mut inner = Bytes {
            all: content,
            at: 0,
            big: d.big,
        };
        while inner.left() > 0 {
            let length = inner.count(PART)?;
            let name = text.read(inner.take(length, PART)?, || Place::Name(0))?;
            let index = index_of(&name);
            let mut texts = Vec::new();
            for _ in 0..inner.take(1, PART)?[0] {
                let length = inner.count(PART)?;
                let code = unpadded(inner.take(length, PART)?);
                texts.push(text.read(code, || Place::MissingCode(name.clone()))?);
            }
            if let Some(index) = index
                && variables[index].width > 0
                && !texts.is_empty()
            {
                variables[index].declared = Declared::Texts(texts);
            }
        }
    }
    let mut names = std::collections::HashSet::new();
    for variable in &variables {
        if !names.insert(variable.name.as_str()) {
            return Err(SavError::RepeatedName(variable.name.clone()));
        }
    }
    drop(names);
    for variable in &mut variables {
        variable
            .number_labels
            .sort_by(|(a, _), (b, _)| a.total_cmp(b));
        variable.number_labels.dedup_by(|(a, _), (b, _)| a == b);
        variable.text_labels.sort_by(|(a, _), (b, _)| a.cmp(b));
        variable.text_labels.dedup_by(|(a, _), (b, _)| a == b);
    }
    Ok(variables)
}

// ----- the data -----

/// One eight of a case as the data give it.
enum Got {
    /// A code of the packing: a small number, a blank or a missing value.
    Code(u8),
    Eight([u8; 8]),
    End,
}

/// The data of a file, read eight by eight.
struct Cases<'a> {
    /// The bytes of the data as the file holds them.
    file: &'a [u8],
    at: usize,
    coded: bool,
    /// The codes of the eights now being read, and the next of them.
    block: [u8; 8],
    next: usize,
    ended: bool,
    /// The blocks of a `.zsav` still to be unpacked: where each lies in the file and what
    /// it unpacks to.
    blocks: std::vec::IntoIter<(usize, usize, usize)>,
    whole: &'a [u8],
    /// What is unpacked and not yet read.
    unpacked: Vec<u8>,
    unpacked_at: usize,
    zlib: bool,
}

impl<'a> Cases<'a> {
    fn of(all: &'a [u8], d: &Dictionary<'_>) -> Result<Cases<'a>, SavError> {
        let mut cases = Cases {
            file: &all[d.data..],
            at: 0,
            coded: d.packing != Packing::Plain,
            block: [0; 8],
            next: 8,
            ended: false,
            blocks: Vec::new().into_iter(),
            whole: all,
            unpacked: Vec::new(),
            unpacked_at: 0,
            zlib: d.packing == Packing::Zlib,
        };
        if cases.zlib {
            cases.blocks = blocks(all, d)?.into_iter();
        }
        Ok(cases)
    }

    /// Up to `wanted` bytes of the data, fewer only where the data end.
    fn bytes(&mut self, wanted: usize) -> Result<&[u8], SavError> {
        if !self.zlib {
            let end = (self.at + wanted).min(self.file.len());
            let taken = &self.file[self.at..end];
            self.at = end;
            return Ok(taken);
        }
        while self.unpacked.len() - self.unpacked_at < wanted {
            let Some((at, packed, unpacks_to)) = self.blocks.next() else {
                break;
            };
            self.unpacked.drain(..self.unpacked_at);
            self.unpacked_at = 0;
            let before = self.unpacked.len();
            let damaged =
                || SavError::Damaged("a block of the data is not as zlib packs it".to_owned());
            flate2::read::ZlibDecoder::new(&self.whole[at..at + packed])
                .take(unpacks_to as u64 + 1)
                .read_to_end(&mut self.unpacked)
                .map_err(|_| damaged())?;
            if self.unpacked.len() - before != unpacks_to {
                return Err(SavError::Damaged(
                    "a block of the data does not unpack to the bytes the file says".to_owned(),
                ));
            }
        }
        let end = (self.unpacked_at + wanted).min(self.unpacked.len());
        let taken = &self.unpacked[self.unpacked_at..end];
        self.unpacked_at = end;
        Ok(taken)
    }

    fn eight(&mut self) -> Result<Option<[u8; 8]>, SavError> {
        let taken = self.bytes(8)?;
        match taken.len() {
            0 => Ok(None),
            8 => Ok(Some(taken.try_into().expect("eight bytes"))),
            _ => Err(SavError::Cut("the data")),
        }
    }

    fn got(&mut self) -> Result<Got, SavError> {
        if self.ended {
            return Ok(Got::End);
        }
        if !self.coded {
            return Ok(self.eight()?.map_or(Got::End, Got::Eight));
        }
        loop {
            if self.next == 8 {
                let taken = self.bytes(8)?;
                if taken.is_empty() {
                    self.ended = true;
                    return Ok(Got::End);
                }
                // The last codes of a file may be fewer than eight.
                let mut block = [0u8; 8];
                block[..taken.len()].copy_from_slice(taken);
                self.block = block;
                self.next = 0;
            }
            let code = self.block[self.next];
            self.next += 1;
            match code {
                // Nothing: the codes are padded to eight with it.
                0 => {}
                252 => {
                    self.ended = true;
                    return Ok(Got::End);
                }
                253 => {
                    return self
                        .eight()?
                        .map(Got::Eight)
                        .ok_or(SavError::Cut("the data"));
                }
                code => return Ok(Got::Code(code)),
            }
        }
    }
}

/// The blocks of a `.zsav`: where each lies in the file, its bytes there, and the bytes it
/// unpacks to.
fn blocks(all: &[u8], d: &Dictionary<'_>) -> Result<Vec<(usize, usize, usize)>, SavError> {
    const PART: &str = "the list of the packed blocks";
    let mut head = Bytes {
        all,
        at: d.data,
        big: d.big,
    };
    head.i64(PART)?;
    let damaged =
        || SavError::Damaged("the list of the packed blocks lies outside the file".to_owned());
    let trailer = usize::try_from(head.i64(PART)?).map_err(|_| damaged())?;
    head.i64(PART)?;
    let first = head.at;
    if trailer < first || trailer > all.len() {
        return Err(damaged());
    }
    let mut list = Bytes {
        all,
        at: trailer,
        big: d.big,
    };
    list.i64(PART)?;
    list.i64(PART)?;
    list.i32(PART)?;
    let count = list.count(PART)?;
    if count > list.left() / 24 {
        return Err(SavError::Cut(PART));
    }
    let mut blocks = Vec::with_capacity(count);
    for _ in 0..count {
        list.i64(PART)?;
        let at = usize::try_from(list.i64(PART)?).map_err(|_| damaged())?;
        let unpacks_to = list.count(PART)?;
        let packed = list.count(PART)?;
        if at < first || at.checked_add(packed).is_none_or(|end| end > trailer) {
            return Err(SavError::Damaged(
                "a block of the data lies outside the data".to_owned(),
            ));
        }
        if unpacks_to > BLOCK_MOST {
            return Err(SavError::Damaged(
                "a block of the data says it unpacks to more than 64 megabytes".to_owned(),
            ));
        }
        blocks.push((at, packed, unpacks_to));
    }
    Ok(blocks)
}

/// The values of a variable as they are gathered.
pub(crate) enum Gathered {
    /// Numbers, `NaN` where the value is missing.
    Numbers(Vec<f64>),
    Texts {
        all: String,
        ends: Vec<i64>,
        missing: Vec<usize>,
    },
}

impl Declared {
    pub(crate) fn number(&self, value: f64) -> bool {
        match self {
            Declared::Numbers { values, range } => {
                values.contains(&value)
                    || range.is_some_and(|(low, high)| low <= value && value <= high)
            }
            _ => false,
        }
    }

    pub(crate) fn text(&self, value: &str) -> bool {
        matches!(self, Declared::Texts(texts) if texts.iter().any(|text| text == value))
    }
}

fn gather(
    all: &[u8],
    d: &Dictionary<'_>,
    variables: &[Variable],
    text: &Text<'_>,
    met: &mut [Met],
) -> Result<Vec<Gathered>, SavError> {
    let mut gathered: Vec<Gathered> = variables
        .iter()
        .map(|variable| {
            if variable.width == 0 {
                Gathered::Numbers(Vec::new())
            } else {
                Gathered::Texts {
                    all: String::new(),
                    ends: vec![0],
                    missing: Vec::new(),
                }
            }
        })
        .collect();
    // A file without variables has no cases to tell apart.
    if d.slots.is_empty() {
        return Ok(gathered);
    }
    let mut cases = Cases::of(all, d)?;
    if !cases.coded
        && let Some(rows) = d.rows
    {
        // Held to the bytes before a case is read.
        let held = cases.file.len() / (8 * d.slots.len());
        if usize::try_from(rows).map_or(true, |rows| rows > held) {
            return Err(SavError::Cut("the data"));
        }
    }
    let mut numbers = vec![f64::NAN; d.slots.len()];
    let mut eights = vec![[b' '; 8]; d.slots.len()];
    let mut value = Vec::new();
    let mut rows = 0usize;
    'cases: loop {
        if d.rows.is_some_and(|said| rows as u64 >= said) {
            break;
        }
        for (slot, is_text) in d.slots.iter().enumerate() {
            let got = match cases.got()? {
                Got::End if slot == 0 => break 'cases,
                Got::End => return Err(SavError::Cut("the data")),
                got => got,
            };
            if *is_text {
                eights[slot] = match got {
                    Got::Eight(eight) => eight,
                    Got::Code(254) => [b' '; 8],
                    _ => {
                        return Err(SavError::Damaged(
                            "the data hold a number where a text stands".to_owned(),
                        ));
                    }
                };
            } else {
                numbers[slot] = match got {
                    Got::Eight(eight) => {
                        let number = double(eight, d.big);
                        if number == d.sysmis { f64::NAN } else { number }
                    }
                    Got::Code(255) => f64::NAN,
                    Got::Code(254) => {
                        return Err(SavError::Damaged(
                            "the data hold blanks where a number stands".to_owned(),
                        ));
                    }
                    Got::Code(code) => f64::from(code) - d.bias,
                    Got::End => unreachable!("met above"),
                };
            }
        }
        for ((variable, gathered), met) in variables.iter().zip(&mut gathered).zip(met.iter_mut()) {
            match gathered {
                Gathered::Numbers(values) => {
                    let mut number = numbers[variable.pieces[0].0];
                    if variable.declared.number(number) {
                        met.declared_missing += 1;
                        number = f64::NAN;
                    }
                    values.push(number);
                }
                Gathered::Texts { all, ends, missing } => {
                    value.clear();
                    for (slot, bytes) in &variable.pieces {
                        let mut left = *bytes;
                        let mut slot = *slot;
                        while left > 0 {
                            let here = left.min(8);
                            value.extend_from_slice(&eights[slot][..here]);
                            left -= here;
                            slot += 1;
                        }
                    }
                    let read = text.read(unpadded(&value), || Place::Value {
                        column: variable.name.clone(),
                        row: rows,
                    })?;
                    if variable.declared.text(&read) {
                        met.declared_missing += 1;
                        missing.push(rows);
                    } else {
                        all.push_str(&read);
                    }
                    ends.push(all.len() as i64);
                }
            }
        }
        rows += 1;
    }
    if d.rows.is_some_and(|said| (rows as u64) < said) {
        return Err(SavError::Cut("the data"));
    }
    Ok(gathered)
}

// ----- the columns -----

/// A number as a code is written: `1`, `-9`, `99.5`.
fn code(number: f64) -> String {
    format!("{number}")
}

/// What a variable declares missing, as `missing_codes` keeps it: each value, and a range as
/// `97..99`, an open end as `lowest` or `highest`.
fn missing_codes(variable: &Variable, lowest: f64, highest: f64) -> Vec<String> {
    match &variable.declared {
        Declared::Nothing => Vec::new(),
        Declared::Texts(texts) => texts.clone(),
        Declared::Numbers { values, range } => {
            let mut codes = Vec::new();
            if let Some((low, high)) = range {
                let low = if *low <= lowest {
                    "lowest".to_owned()
                } else {
                    code(*low)
                };
                let high = if *high >= highest {
                    "highest".to_owned()
                } else {
                    code(*high)
                };
                codes.push(format!("{low}..{high}"));
            }
            codes.extend(values.iter().map(|value| code(*value)));
            codes
        }
    }
}

/// The largest whole number a double counts without a gap.
const WHOLE_MOST: f64 = 9_007_199_254_740_992.0;

/// The whole days and the seconds into the day of seconds counted from 14 October 1582.
fn day_of(seconds: f64) -> Option<(i32, f64)> {
    let days = (seconds / DAY).floor();
    let day = days - DAYS_TO_1970 as f64;
    if !(f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&day) {
        return None;
    }
    Some((day as i32, seconds - days * DAY))
}

/// The microseconds of so many seconds, `None` beyond what a count of microseconds holds.
/// The seconds are taken as the shortest decimal number that gives their double, rounded to
/// the microsecond. A moment of today has a double for each two microseconds or so, and
/// 0.123 of a second is written as the double nearest to it, which may lie nearer to the
/// microsecond after: read by its shortest decimal number, it is 0.123 again.
pub(crate) fn micros_of(seconds: f64) -> Option<i128> {
    if !seconds.is_finite() || seconds.abs() >= 9.2e12 {
        return None;
    }
    if seconds.fract() == 0.0 {
        return Some(seconds as i128 * 1_000_000);
    }
    let text = format!("{}", seconds.abs());
    let (whole, part) = text.split_once('.')?;
    let mut micros = whole.parse::<i128>().ok()?;
    let mut digits = part.bytes().map(|digit| i128::from(digit - b'0'));
    for _ in 0..6 {
        micros = micros * 10 + digits.next().unwrap_or(0);
    }
    if digits.next().is_some_and(|digit| digit >= 5) {
        micros += 1;
    }
    Some(if seconds < 0.0 { -micros } else { micros })
}

fn numbers_column(variable: &Variable, values: Vec<f64>, met: &mut Met) -> Column {
    let rows = values.len();
    let missing_of = |values: &[f64]| {
        let mut missing = Missing::new();
        let at: Vec<usize> = (0..values.len())
            .filter(|row| values[*row].is_nan())
            .collect();
        missing.append(values.len(), &at);
        missing
    };
    match counts(variable.print) {
        Counts::Plain => {
            let whole = variable.print.decimals == 0
                && values
                    .iter()
                    .all(|v| v.is_nan() || (v.fract() == 0.0 && v.abs() <= WHOLE_MOST));
            let missing = missing_of(&values);
            if whole {
                let values = values
                    .iter()
                    .map(|v| if v.is_nan() { 0 } else { *v as i64 })
                    .collect();
                Column::ints_from_parts(values, missing)
            } else {
                let values = values
                    .iter()
                    .map(|v| if v.is_nan() { 0.0 } else { *v })
                    .collect();
                Column::floats_from_parts(values, missing).0
            }
        }
        Counts::Day | Counts::Week => {
            met.week_as_day = counts(variable.print) == Counts::Week;
            Column::dates(values.iter().map(|seconds| {
                if seconds.is_nan() {
                    return None;
                }
                let Some((day, into)) = day_of(*seconds) else {
                    met.beyond += 1;
                    return None;
                };
                if into != 0.0 {
                    met.not_whole += 1;
                }
                Some(day)
            }))
        }
        Counts::Moment => Column::datetimes(values.iter().map(|seconds| {
            if seconds.is_nan() {
                return None;
            }
            let moment = micros_of(*seconds)
                .map(|micros| micros - i128::from(DAYS_TO_1970) * 86_400_000_000)
                .and_then(|micros| i64::try_from(micros).ok());
            if moment.is_none() {
                met.beyond += 1;
            }
            moment
        })),
        Counts::Span => Column::durations(values.iter().map(|seconds| {
            if seconds.is_nan() {
                return None;
            }
            let span = micros_of(*seconds).and_then(|micros| i64::try_from(micros).ok());
            if span.is_none() {
                met.beyond += 1;
            }
            span
        })),
        Counts::Period(frequency) => {
            let counts: Vec<Option<i64>> = (0..rows)
                .map(|row| {
                    let seconds = values[row];
                    if seconds.is_nan() {
                        return None;
                    }
                    let Some((day, into)) = day_of(seconds) else {
                        met.beyond += 1;
                        return None;
                    };
                    let (year, month, of_month) = zeff_dates::civil_from_days(day);
                    if into != 0.0 || of_month != 1 {
                        met.not_whole += 1;
                    }
                    let months = (i64::from(year) - 1970) * 12 + i64::from(month) - 1;
                    Some(match frequency {
                        Frequency::Quarter => months.div_euclid(3),
                        _ => months,
                    })
                })
                .collect();
            Column::periods(frequency, counts)
        }
    }
}

/// The Category a variable with a nominal or ordinal level and value labels is read as, or
/// why it is none: `codes` gives for each row the place of its value among the `labelled`
/// codes, `None` for a missing value, and stops at a value without a label.
fn category(
    labels: Vec<String>,
    codes: impl Iterator<Item = Option<Option<usize>>>,
    ordinal: bool,
) -> Result<Column, KeptAsCodes> {
    let mut seen = std::collections::HashSet::new();
    if !labels.iter().all(|label| seen.insert(label.as_str())) {
        return Err(KeptAsCodes::RepeatedLabel);
    }
    let codes: Option<Vec<Option<i32>>> = codes
        .map(|code| code.map(|code| code.map(|at| at as i32)))
        .collect();
    let codes = codes.ok_or(KeptAsCodes::Unlabelled)?;
    let column = Column::categories(labels, codes).map_err(|_| KeptAsCodes::Unlabelled)?;
    Ok(column.with_ordered(ordinal))
}

/// The column of a variable and its values. `lowest` and `highest` are the numbers that
/// stand for the open ends of a range of missing values.
pub(crate) fn column(
    variable: &Variable,
    gathered: Gathered,
    (lowest, highest): (f64, f64),
    met: &mut Met,
) -> Column {
    let levelled = matches!(variable.measure, 1 | 2);
    let ordinal = variable.measure == 2;
    let mut value_labels: Vec<(String, &str)> = Vec::new();
    let made = match gathered {
        Gathered::Numbers(values) => {
            let plain = counts(variable.print) == Counts::Plain;
            if !plain {
                met.labels_dropped = !variable.number_labels.is_empty();
            } else {
                value_labels = variable
                    .number_labels
                    .iter()
                    .map(|(value, label)| (code(*value), label.as_str()))
                    .collect();
            }
            let labelled: Vec<&(f64, String)> = variable
                .number_labels
                .iter()
                .filter(|(value, _)| !variable.declared.number(*value))
                .collect();
            let as_category = if plain && levelled && !labelled.is_empty() {
                let made = category(
                    labelled.iter().map(|(_, label)| label.clone()).collect(),
                    values.iter().map(|value| {
                        if value.is_nan() {
                            return Some(None);
                        }
                        labelled
                            .binary_search_by(|(code, _)| code.total_cmp(value))
                            .ok()
                            .map(Some)
                    }),
                    ordinal,
                );
                match made {
                    Ok(column) => Some(column),
                    Err(why) => {
                        met.kept_as_codes = Some(why);
                        None
                    }
                }
            } else {
                None
            };
            as_category.unwrap_or_else(|| numbers_column(variable, values, met))
        }
        Gathered::Texts { all, ends, missing } => {
            value_labels = variable
                .text_labels
                .iter()
                .map(|(code, label)| (code.clone(), label.as_str()))
                .collect();
            let labelled: Vec<&(String, String)> = variable
                .text_labels
                .iter()
                .filter(|(code, _)| !variable.declared.text(code))
                .collect();
            let rows = ends.len() - 1;
            let as_category = if levelled && !labelled.is_empty() {
                let mut gone = missing.iter().copied().peekable();
                let made = category(
                    labelled.iter().map(|(_, label)| label.clone()).collect(),
                    (0..rows).map(|row| {
                        if gone.next_if_eq(&row).is_some() {
                            return Some(None);
                        }
                        let value = &all[ends[row] as usize..ends[row + 1] as usize];
                        labelled
                            .binary_search_by(|(code, _)| code.as_str().cmp(value))
                            .ok()
                            .map(Some)
                    }),
                    ordinal,
                );
                match made {
                    Ok(column) => Some(column),
                    Err(why) => {
                        met.kept_as_codes = Some(why);
                        None
                    }
                }
            } else {
                None
            };
            as_category.unwrap_or_else(|| {
                let mut rows_missing = Missing::new();
                rows_missing.append(rows, &missing);
                Column::strs_from_parts(all, ends, rows_missing)
                    .unwrap_or_else(|| Column::missing(ColumnType::Str, rows))
            })
        }
    };
    let mut made = made;
    if !variable.label.is_empty() {
        made = made.with_entry(MetadataKey::Label, variable.label.as_str());
    }
    // A text wider than 255 bytes is shown by its whole width, which its first record does
    // not give.
    let format = if variable.width > 255 {
        Some(format!("A{}", variable.width))
    } else {
        variable.print.text()
    };
    if let Some(format) = format {
        made = made.with_entry(MetadataKey::Format, format);
    }
    if !value_labels.is_empty() {
        made = made.with_entry(MetadataKey::ValueLabels, format_value_labels(&value_labels));
    }
    let codes = missing_codes(variable, lowest, highest);
    if !codes.is_empty() {
        made = made.with_entry(MetadataKey::MissingCodes, format_json_strings(&codes));
    }
    let measure = match variable.measure {
        1 => Some("nominal"),
        2 => Some("ordinal"),
        3 => Some("scale"),
        _ => None,
    };
    if let Some(measure) = measure {
        made = made.with_entry(MetadataKey::Measure, measure);
    }
    made
}

/// A file read: its table, and what the reading met. `decode` reads the file's text where
/// the caller names its encoding or the file names one that is not read here.
pub fn read(bytes: &[u8], decode: Option<Decode<'_>>) -> Result<Read, SavError> {
    let d = dictionary(bytes)?;
    let (named, how) = written(&d)?;
    if decode.is_none()
        && let Written::Other(name) = &how
    {
        return Err(SavError::Encoding(name.clone()));
    }
    let text = Text {
        decode,
        utf8: matches!(how, Written::Utf8),
    };
    let variables = variables(&d, &text)?;
    let mut met = vec![Met::default(); variables.len()];
    let gathered = gather(bytes, &d, &variables, &text, &mut met)?;
    let weight = d.weight.checked_sub(1).and_then(|slot| {
        variables
            .iter()
            .find(|variable| variable.pieces[0].0 == slot && variable.width == 0)
            .map(|variable| variable.name.clone())
    });
    let mut columns = Vec::with_capacity(variables.len());
    for ((variable, gathered), met) in variables.iter().zip(gathered).zip(&mut met) {
        columns.push((
            variable.name.clone(),
            column(variable, gathered, (d.lowest, d.highest), met),
        ));
    }
    let table = Table::new(columns).map_err(|_| {
        SavError::Damaged("the variables of the file do not make a table".to_owned())
    })?;
    Ok(Read {
        table,
        facts: Facts {
            product: text.read(trimmed(d.product), || Place::FileLabel)?,
            label: text.read(trimmed(d.label), || Place::FileLabel)?,
            packing: d.packing,
            big_endian: d.big,
            encoding: named,
            documents: d.documents,
            weight,
            met,
        },
    })
}

/// The columns of a file and their types. A number is an Int where every value is whole, and
/// a variable is a Category where every value has a label, so the data are read to say which.
pub fn schema(
    bytes: &[u8],
    decode: Option<Decode<'_>>,
) -> Result<Vec<(String, ColumnType)>, SavError> {
    let read = read(bytes, decode)?;
    Ok(read
        .table
        .columns()
        .map(|(name, column)| (name.to_owned(), column.ty()))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::{Format, micros_of};

    #[test]
    fn seconds_are_read_as_their_shortest_decimal_number_to_the_microsecond() {
        assert_eq!(micros_of(0.0), Some(0));
        assert_eq!(micros_of(-0.0), Some(0));
        assert_eq!(micros_of(12.0), Some(12_000_000));
        assert_eq!(micros_of(-12.0), Some(-12_000_000));
        assert_eq!(micros_of(0.5), Some(500_000));
        assert_eq!(micros_of(-1.5), Some(-1_500_000));
        assert_eq!(micros_of(0.000_001), Some(1));
        // The half of a microsecond goes away from nought, and less than the half towards it.
        assert_eq!(micros_of(0.000_001_5), Some(2));
        assert_eq!(micros_of(0.000_001_499), Some(1));
        assert_eq!(micros_of(-0.000_001_5), Some(-2));
        assert_eq!(micros_of(0.000_000_5), Some(1));
        assert_eq!(micros_of(1e-7), Some(0));
        assert_eq!(micros_of(0.999_999_5), Some(1_000_000));
        // The double nearest to 14,018,186,096.002 seconds lies nearer to the microsecond
        // after, and is read as the number it was written from.
        let written = 14_018_186_096.002_f64;
        assert_eq!(((written - written.floor()) * 1e6).round(), 2_001.0);
        assert_eq!(micros_of(written), Some(14_018_186_096_002_000));
        // The largest count a span of microseconds holds, and beyond it.
        assert_eq!(micros_of(9.1e12), Some(9_100_000_000_000_000_000));
        assert_eq!(micros_of(9.2e12), None);
        assert_eq!(micros_of(-9.2e12), None);
        assert_eq!(micros_of(f64::INFINITY), None);
        assert_eq!(micros_of(f64::NAN), None);
    }

    #[test]
    fn a_format_is_read_from_the_text_it_is_written_as() {
        for (text, kind, width, decimals) in [
            ("F8.2", 5, 8, 2),
            ("F8", 5, 8, 0),
            ("A12", 1, 12, 0),
            ("DATE11", 20, 11, 0),
            ("DATETIME23.2", 22, 23, 2),
            ("YMDHMS19", 41, 19, 0),
            ("COMMA9", 3, 9, 0),
        ] {
            let format = Format {
                kind,
                width,
                decimals,
            };
            assert_eq!(Format::parse(text), Some(format), "{text}");
            assert_eq!(format.text().as_deref(), Some(text));
        }
        for text in [
            "", "F", "8", "f8", "F8.", "F.2", "F8.2.1", "WIDE9", "A256", "F-8", "F 8", "A12 ",
        ] {
            assert_eq!(Format::parse(text), None, "{text:?}");
        }
    }
}
