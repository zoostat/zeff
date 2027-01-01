//! Reading delimited text (Language Reference, section 3.8, "CSV reading"; section 4.1,
//! "Import"; section 6.1).
//!
//! The rules, in short: RFC 4180 with `,` unless `delim:` is given and `;` or a tab is detected
//! from the first line; `"` quotes with doubled quotes inside and line breaks allowed inside them;
//! CRLF and LF; a last line without a line break; the first row is the header unless
//! `header: false`; the file is UTF-8; a column's type is guessed from its first 1,000 rows and
//! every later value must fit it; empty cells, `NA`, `.` and the `na_values:` are missing;
//! `Inf` and `-Inf` are infinity; `NaN` becomes `NA` with a note; dates are read only in ISO 8601
//! form or with the format `types:` gives.
//!
//! The reader returns what happened as diagnostics without a position (the `import` function adds
//! the position of the call), and refuses a file with a [`CsvError`], whose [`CsvError::diagnostic`]
//! is the message the specification prints.
//!
//! How it is read (open decisions #51 and #339; release 0.11.0, step 16). The header and the
//! first 1,000 rows settle the names and the types. The data are then read in chunks of whole
//! records: `scan` walks the bytes and hands over each field as a slice of the file, and
//! `chunk` parses each value once, straight into a buffer of its column's type, and joins the
//! chunks in the order of the file. Where a chunk ends is fixed by the bytes alone: at the
//! first record that starts at or after each multiple of [`CHUNK_BYTES`], line breaks inside
//! quotes followed from the start of the file. The frame does not depend on that size, and
//! the chunks run one after another until release 1.1 gives them threads.

mod chunk;
#[cfg(test)]
mod plain;
mod scan;

use crate::names::{is_plain_name, nfc, snake_name};
use chunk::{Chunk, Join, Progress, Rules, Uneven};
use scan::{Fatal, Input, Records, ascii_space, scan};
use std::collections::BTreeMap;
use zeff_columns::{ColumnType, Table};
use zeff_dates::{DateFormat, parse_iso_date, parse_iso_datetime};
use zeff_diagnostics::{Diagnostic, Span, count, did_you_mean};

/// How many data rows a column's type is guessed from.
pub const GUESS_ROWS: usize = 1_000;

/// The bytes of a chunk: the data are parsed in runs of whole records, each ending at the
/// first record that starts at or after a multiple of this many bytes (open decision #51).
pub const CHUNK_BYTES: usize = 1 << 20;

/// The type a column is read as: guessed, or declared with `types:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeSpec {
    Bool,
    Int,
    Float,
    Str,
    /// ISO 8601, or the format given.
    Date(Option<DateFormat>),
    /// ISO 8601, or the format given.
    DateTime(Option<DateFormat>),
}

impl TypeSpec {
    pub fn column_type(&self) -> ColumnType {
        match self {
            TypeSpec::Bool => ColumnType::Bool,
            TypeSpec::Int => ColumnType::Int,
            TypeSpec::Float => ColumnType::Float,
            TypeSpec::Str => ColumnType::Str,
            TypeSpec::Date(_) => ColumnType::Date,
            TypeSpec::DateTime(_) => ColumnType::DateTime,
        }
    }

    fn guessed(ty: ColumnType) -> TypeSpec {
        match ty {
            ColumnType::Bool => TypeSpec::Bool,
            ColumnType::Int => TypeSpec::Int,
            ColumnType::Float => TypeSpec::Float,
            ColumnType::Date => TypeSpec::Date(None),
            ColumnType::DateTime => TypeSpec::DateTime(None),
            // A CSV file carries no opaque kind; its text is text.
            ColumnType::Str | ColumnType::Category | ColumnType::Opaque(_) => TypeSpec::Str,
        }
    }
}

/// What to do with the names the file brings (section 3.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NameRule {
    /// Keep them as they are; a name that is not a plain Zeff name is written in backticks.
    #[default]
    Keep,
    /// Turn each into a valid snake_case name, and say which changed.
    Snake,
}

/// The options of `import` that reach the reader in this release.
#[derive(Debug, Clone)]
pub struct CsvOptions {
    /// The delimiter, as one ASCII character; detected when `None`.
    pub delim: Option<u8>,
    /// Whether the first row names the columns (`v1`, `v2`, … otherwise).
    pub header: bool,
    /// Lines to skip at the top of the file, before the header.
    pub skip: usize,
    /// Texts read as missing, besides the empty cell, `NA` and `.`; a number is given as its text.
    pub na_values: Vec<String>,
    /// Types declared for columns, by name.
    pub types: Vec<(String, TypeSpec)>,
    pub names: NameRule,
    /// The names `names:` gives as a list, one for each column: they replace the names of
    /// the header, or name the columns of a file read with `header: false` (open decision
    /// #466).
    pub given: Option<Vec<String>>,
    /// The quote character, as one ASCII character; `None` reads every character literally.
    pub quote: Option<u8>,
    /// The decimal mark (`.`), and the digit-grouping separator a number may carry (none).
    pub numbers: NumberFormat,
    /// The file's encoding when it is not UTF-8, from the WHATWG list.
    pub encoding: Option<&'static encoding_rs::Encoding>,
}

impl Default for CsvOptions {
    fn default() -> Self {
        CsvOptions {
            delim: None,
            header: true,
            skip: 0,
            na_values: Vec::new(),
            types: Vec::new(),
            names: NameRule::Keep,
            given: None,
            quote: Some(b'"'),
            numbers: NumberFormat::default(),
            encoding: None,
        }
    }
}

/// How numbers are written in a file (`decimal:` and `thousands:`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NumberFormat {
    pub decimal: u8,
    pub thousands: Option<u8>,
}

impl Default for NumberFormat {
    fn default() -> Self {
        NumberFormat {
            decimal: b'.',
            thousands: None,
        }
    }
}

impl NumberFormat {
    /// The format Zeff itself writes numbers in: a `.` decimal mark and no grouping.
    #[inline]
    fn is_plain(&self) -> bool {
        self.decimal == b'.' && self.thousands.is_none()
    }

    /// Whether a run of digits, with or without a minus sign before it, is the whole number
    /// it spells. It is in every format a file has. It is not where the decimal mark or the
    /// separator is itself a digit, which `import` does not accept and this type can express.
    #[inline]
    fn digits_stand(&self) -> bool {
        !self.decimal.is_ascii_digit() && !self.thousands.is_some_and(|t| t.is_ascii_digit())
    }

    /// `text` as a number is written in Zeff (a `.` decimal mark, no grouping), or `None` when it
    /// is not a number under this format: a grouping separator must stand between groups of three
    /// digits after the first group, and only before the decimal mark.
    fn normalise<'a>(&self, text: &'a str) -> Option<std::borrow::Cow<'a, str>> {
        if self.is_plain() {
            return Some(std::borrow::Cow::Borrowed(text));
        }
        let decimal = self.decimal as char;
        let (sign, unsigned) = match text.strip_prefix(['-', '+']) {
            Some(rest) => (&text[..1], rest),
            None => ("", text),
        };
        // The words `Inf`, `Infinity` and `NaN` are numbers in every format.
        if unsigned.bytes().all(|b| b.is_ascii_alphabetic()) {
            return Some(std::borrow::Cow::Borrowed(text));
        }
        // The integer part ends at the decimal mark or the exponent.
        let end = unsigned.find([decimal, 'e', 'E']).unwrap_or(unsigned.len());
        let (integer, rest) = unsigned.split_at(end);
        let integer = match self.thousands {
            Some(sep) if integer.contains(sep as char) => {
                let groups: Vec<&str> = integer.split(sep as char).collect();
                let first_ok = !groups[0].is_empty()
                    && groups[0].len() <= 3
                    && groups[0].bytes().all(|b| b.is_ascii_digit());
                let rest_ok = groups[1..]
                    .iter()
                    .all(|g| g.len() == 3 && g.bytes().all(|b| b.is_ascii_digit()));
                if !(first_ok && rest_ok) {
                    return None;
                }
                groups.concat()
            }
            _ => integer.to_string(),
        };
        // The digits before the decimal mark are digits alone: a `.` that is not the decimal
        // mark, or a separator where none was declared, is not part of a number.
        if !integer.bytes().all(|b| b.is_ascii_digit()) || (decimal != '.' && rest.contains('.')) {
            return None;
        }
        let rest = rest.replacen(decimal, ".", 1);
        Some(std::borrow::Cow::Owned(format!("{sign}{integer}{rest}")))
    }
}

/// The columns of a file: names and types, without the data (what `zeff check` caches).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schema {
    pub names: Vec<String>,
    pub types: Vec<ColumnType>,
}

/// A file read in full.
#[derive(Debug, Clone)]
pub struct CsvRead {
    pub table: Table,
    pub schema: Schema,
    /// Notes and warnings about the file, without a position: delimiter and byte-order mark,
    /// blank lines, names changed, values read as missing, dates read as text, offsets applied
    /// (W0702), text that differs only in normalisation (W0601).
    pub messages: Vec<Diagnostic>,
    /// The delimiter the file was read with: given, detected, or the usual one. The note of
    /// `import` names the format by it.
    pub delim: u8,
}

/// Why a file could not be read.
#[derive(Debug, Clone, PartialEq)]
pub enum CsvError {
    /// A line of the file is not valid UTF-8 (Z0608).
    NotUtf8 { line: usize },
    /// A line holds a byte the encoding named by `encoding:` cannot decode (Z0608).
    Undecodable { line: usize, encoding: String },
    /// The file has no header line (Z0605).
    NoHeader,
    /// Two columns have the same name (Z0605).
    RepeatedName {
        name: String,
        positions: (usize, usize),
    },
    /// Two columns differ only in case (Z0605).
    CaseClash { first: String, second: String },
    /// `names:` gives a list of another length than the file has columns (Z0401).
    NamesCount { given: usize, found: usize },
    /// `names: snake` would give two columns one name (Z0605).
    SnakeClash {
        first: String,
        second: String,
        snake: String,
    },
    /// A row has another number of fields than the header (Z0607): the data row, and the line
    /// of the file it begins on.
    FieldCount {
        row: usize,
        line: usize,
        found: usize,
        expected: usize,
    },
    /// A quote opened on a line is never closed (Z0607).
    UnclosedQuote { line: usize },
    /// A value after the first 1,000 rows, or anywhere in a declared column, does not fit the
    /// column's type (Z0606): the first such value of the leftmost column, and the first of
    /// each other column with one, so that one run again with `types:` reads the file (open
    /// decision #326, item 7).
    DoesNotFit {
        row: usize,
        line: usize,
        column: String,
        value: String,
        ty: ColumnType,
        declared: bool,
        /// Whether the type was guessed from the column's first values further down, its
        /// first 1,000 rows holding none (open decision #458).
        late: bool,
        others: Vec<NotFitting>,
    },
    /// `types:` names a column the file does not have (Z0101).
    NoSuchColumn {
        name: String,
        candidates: Vec<String>,
    },
}

/// The first value of a column that does not fit its type, beside the one a refusal (Z0606)
/// names first.
#[derive(Debug, Clone, PartialEq)]
pub struct NotFitting {
    pub row: usize,
    pub line: usize,
    pub column: String,
    pub value: String,
    pub ty: ColumnType,
    pub declared: bool,
    /// Whether the type was guessed from the column's first values further down.
    pub late: bool,
}

/// Where the type of a column that is guessed was taken from when its first [`GUESS_ROWS`]
/// rows hold no value (open decision #458; release 0.12.0, step 12a). Such a column was read
/// as text whatever stood further down, and is now guessed from its first values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Late {
    /// The column has a value among the first rows, or its type was declared.
    No,
    /// Its first value stands further down, in this data row, counted from 1, on this line
    /// of the file. Its type is guessed from its first [`GUESS_ROWS`] values.
    From { row: usize, line: usize },
    /// It has no value in any row, and is read as `Str`.
    Never,
}

/// The notes on the columns whose first [`GUESS_ROWS`] rows hold no value: one for each
/// whose type was guessed from values further down, in the file's order, and one for those
/// with no value in any row. `types` are the types the columns were read as.
pub(crate) fn late_notes(
    names: &[String],
    late: &[Late],
    types: &[ColumnType],
    messages: &mut Vec<Diagnostic>,
) {
    for ((name, late), ty) in names.iter().zip(late).zip(types) {
        if let Late::From { row, line } = late {
            messages.push(Diagnostic::plain_note(format!(
                "{} read as {}: its first {} rows hold no value, and its type is guessed from the values that begin at {}",
                shown(name),
                ty.name(),
                count(GUESS_ROWS as u64),
                row_and_line(*row, *line)
            )));
        }
    }
    let never: Vec<String> = names
        .iter()
        .zip(late)
        .filter(|(_, late)| **late == Late::Never)
        .map(|(name, _)| shown(name))
        .collect();
    match never.as_slice() {
        [] => {}
        [one] => messages.push(Diagnostic::plain_note(format!(
            "{one} read as Str: it holds no value in any row"
        ))),
        many => messages.push(Diagnostic::plain_note(format!(
            "{} columns read as Str, as they hold no value in any row: {}",
            count(many.len() as u64),
            listed(many)
        ))),
    }
}

/// How many values of a column of dates and times wrote their zone: those marked as UTC, by
/// `Z` or an offset of zero, which are read as they stand, and those with another offset,
/// whose clock was moved to reach UTC (open decision #459).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Offsets {
    pub(crate) utc: usize,
    pub(crate) moved: usize,
}

impl Offsets {
    pub(crate) fn see(&mut self, parsed: &zeff_dates::ParsedDateTime) {
        if parsed.moved {
            self.moved += 1;
        } else if parsed.had_offset {
            self.utc += 1;
        }
    }

    pub(crate) fn add(&mut self, more: Offsets) {
        self.utc += more.utc;
        self.moved += more.moved;
    }
}

/// What is said of the zones a column's values wrote: a note counting those marked as UTC,
/// and the warning W0702 counting those whose clock was moved, and those alone.
pub(crate) fn offset_notes(name: &str, offsets: Offsets, messages: &mut Vec<Diagnostic>) {
    let Offsets { utc, moved } = offsets;
    if utc > 0 {
        messages.push(Diagnostic::plain_note(if utc == 1 {
            format!(
                "1 value of {} is marked as UTC, by `Z` or an offset of zero, and is read as it stands",
                shown(name)
            )
        } else {
            format!(
                "{} values of {} are marked as UTC, by `Z` or an offset of zero, and are read as they stand",
                count(utc as u64),
                shown(name)
            )
        }));
    }
    if moved > 0 {
        messages.push(Diagnostic::warning(
            "W0702",
            format!(
                "{} {} of {} had a time-zone offset and {} converted to UTC",
                count(moved as u64),
                if moved == 1 { "value" } else { "values" },
                shown(name),
                if moved == 1 { "was" } else { "were" }
            ),
        ));
    }
}

/// A file without the Ctrl-Z characters that end it, and their count. A text file of DOS
/// ends with one, and a file of CP/M is filled with them to a whole block: they are the end
/// of the file and no part of its last value (open decision #492).
pub(crate) fn without_dos_end(body: &[u8]) -> (&[u8], usize) {
    let kept = body.iter().rposition(|&b| b != 0x1A).map_or(0, |at| at + 1);
    (&body[..kept], body.len() - kept)
}

/// The note of the Ctrl-Z characters passed over at the end of a file.
pub(crate) fn dos_end_note(passed: usize) -> Diagnostic {
    Diagnostic::plain_note(match passed {
        1 => "the file ends with a Ctrl-Z character, which ends a text file of DOS and is not read"
            .to_string(),
        n => format!(
            "the file ends with {} Ctrl-Z characters, which end a text file of DOS and are not read",
            count(n as u64)
        ),
    })
}

/// The records of a file as text, for the reference tests and for tools: the byte-order mark is
/// removed, blank lines are skipped, and the fields of every row are returned in order.
pub fn parse_records(bytes: &[u8], delim: u8) -> Result<Vec<Vec<String>>, CsvError> {
    parse_records_with(
        bytes,
        &CsvOptions {
            delim: Some(delim),
            ..CsvOptions::default()
        },
    )
}

/// The records of a file, each a list of its fields as text.
#[derive(Default)]
struct Texts {
    records: Vec<Vec<String>>,
    fields: Vec<String>,
}

impl Records for Texts {
    fn field(&mut self, _at: usize, raw: &str, _line: usize) {
        self.fields.push(raw.to_string());
    }

    fn end(&mut self, _fields: usize, _line: usize) -> bool {
        self.records.push(std::mem::take(&mut self.fields));
        true
    }
}

/// [`parse_records`] with every option: the delimiter (detected when none is given), the quote
/// character and the encoding.
pub fn parse_records_with(
    bytes: &[u8],
    options: &CsvOptions,
) -> Result<Vec<Vec<String>>, CsvError> {
    let decoded = decode(bytes, options)?;
    let body = decoded.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&decoded);
    let (body, _) = without_dos_end(body);
    let delim = options
        .delim
        .or_else(|| detect_delimiter(body, options.quote))
        .unwrap_or(b',');
    let input = Input::new(body, delim, options.quote);
    let mut texts = Texts::default();
    match scan(&input, 0, usize::MAX, &mut texts).fatal {
        Some((kind, line)) => Err(fatal(kind, 1 + line)),
        None => Ok(texts.records),
    }
}

/// The fault that stops a walk over the records, with the line of the file its record began
/// on.
fn fatal(kind: Fatal, line: usize) -> CsvError {
    match kind {
        Fatal::NotUtf8 => CsvError::NotUtf8 { line },
        Fatal::UnclosedQuote => CsvError::UnclosedQuote { line },
    }
}

/// The file's bytes as UTF-8: as they are for a UTF-8 file, or decoded from `encoding:`; a byte
/// the encoding cannot decode is Z0608 naming its row.
pub(crate) fn decode<'a>(
    bytes: &'a [u8],
    options: &CsvOptions,
) -> Result<std::borrow::Cow<'a, [u8]>, CsvError> {
    let Some(encoding) = options.encoding else {
        return Ok(std::borrow::Cow::Borrowed(bytes));
    };
    if encoding == encoding_rs::UTF_8 {
        return Ok(std::borrow::Cow::Borrowed(bytes));
    }
    let (text, had_errors) = encoding.decode_without_bom_handling(bytes);
    if had_errors {
        // The row of the first byte the encoding cannot decode. In UTF-16 a line break is two
        // bytes and the lines cannot be decoded apart, so the row is not named there.
        let utf16 = encoding.name().starts_with("UTF-16");
        for (number, line) in (1..).zip(bytes.split(|&b| b == b'\n' && !utf16)) {
            if encoding
                .decode_without_bom_handling_and_without_replacement(line)
                .is_none()
            {
                return Err(CsvError::Undecodable {
                    line: number,
                    encoding: encoding.name().to_string(),
                });
            }
        }
        return Err(CsvError::Undecodable {
            line: 1,
            encoding: encoding.name().to_string(),
        });
    }
    Ok(std::borrow::Cow::Owned(text.into_owned().into_bytes()))
}

/// The first `lines` lines of `bytes`, as a byte offset past them.
fn skip_lines(bytes: &[u8], lines: usize) -> usize {
    let mut at = 0;
    for _ in 0..lines {
        match bytes[at..].iter().position(|&b| b == b'\n') {
            Some(p) => at += p + 1,
            None => return bytes.len(),
        }
    }
    at
}

/// The delimiter the first line suggests: `;` or a tab when the line has them and no comma.
fn detect_delimiter(body: &[u8], quote: Option<u8>) -> Option<u8> {
    let end = body.iter().position(|&b| b == b'\n').unwrap_or(body.len());
    let (mut commas, mut semicolons, mut tabs) = (0, 0, 0);
    let mut quoted = false;
    for &b in &body[..end] {
        match b {
            b if quote == Some(b) => quoted = !quoted,
            b',' if !quoted => commas += 1,
            b';' if !quoted => semicolons += 1,
            b'\t' if !quoted => tabs += 1,
            _ => {}
        }
    }
    if commas > 0 || (semicolons == 0 && tabs == 0) {
        None
    } else if tabs > semicolons {
        Some(b'\t')
    } else {
        Some(b';')
    }
}

// ----- values -----

/// One of the `na_values:`: its text, the number it is when it is one, and the whole number
/// it is written as when it is written as one.
struct NaValue {
    text: String,
    number: Option<f64>,
    whole: Option<(bool, String)>,
}

/// The `na_values:` of a call.
pub(crate) struct NaValues {
    values: Vec<NaValue>,
    /// Whether one of them is a number, so that a cell must be read as a number to be compared
    /// with it: `-99` is then also `-99.0`.
    any_number: bool,
    /// Whether one of them is written as a whole number, so that a cell written as one is
    /// compared with it digit by digit.
    any_whole: bool,
}

/// A text written as a whole number, digits with or without a sign before them and grouped
/// where `fmt` has a separator: whether it is below zero, and its digits without the zeros in
/// front. Zero has no digits left and no sign, so that `0`, `-0`, `+0` and `000` are one
/// number. The digits may be more than an Int or a Float holds. A plus sign is read here as
/// it is in a Float, though a column of whole numbers written with one is no column of Int.
///
/// A missing-value code and a cell that are both written so are compared by these, and not
/// as Floats (release 0.11.0, step 55a4): 9007199254740993 and 9007199254740992 are one
/// Float and two whole numbers, and until then the code made both cells missing.
#[inline]
fn whole_number<'a>(
    text: &'a str,
    fmt: &NumberFormat,
) -> Option<(bool, std::borrow::Cow<'a, str>)> {
    fn parts(text: &str) -> Option<(bool, &str)> {
        let (negative, digits) = match text.as_bytes().first() {
            Some(b'-') => (true, &text[1..]),
            Some(b'+') => (false, &text[1..]),
            _ => (false, text),
        };
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let digits = digits.trim_start_matches('0');
        Some((negative && !digits.is_empty(), digits))
    }
    if fmt.digits_stand()
        && let Some((negative, digits)) = parts(text)
    {
        return Some((negative, std::borrow::Cow::Borrowed(digits)));
    }
    if fmt.is_plain() {
        return None;
    }
    let normalised = fmt.normalise(text)?;
    let (negative, digits) = parts(&normalised)?;
    Some((negative, std::borrow::Cow::Owned(digits.to_string())))
}

impl NaValues {
    fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    fn new(options: &CsvOptions) -> NaValues {
        let values: Vec<NaValue> = options
            .na_values
            .iter()
            .map(|t| NaValue {
                text: t.trim().to_string(),
                number: parse_float(t.trim(), &options.numbers),
                whole: whole_number(t.trim(), &options.numbers)
                    .map(|(negative, digits)| (negative, digits.into_owned())),
            })
            .collect();
        NaValues {
            any_number: values.iter().any(|v| v.number.is_some()),
            any_whole: values.iter().any(|v| v.whole.is_some()),
            values,
        }
    }
}

enum Cell<'a> {
    /// Empty, `NA` or `.`: the position of the code in [`MISSING_CODES`].
    Missing(usize),
    /// One of the `na_values:`, by position in the option.
    NaValue(usize),
    /// A value: its text trimmed of white space, for numbers, dates and words, and the number
    /// it reads as where the `na_values:` needed that, so that no value is parsed twice.
    Value(&'a str, Option<Option<f64>>),
}

/// `raw` without the white space at its ends, as `str::trim` gives it. Nearly every cell of a
/// file starts and ends with a character that is plainly none, and is returned as it is.
#[inline]
fn trimmed(raw: &str) -> &str {
    let bytes = raw.as_bytes();
    match (bytes.first(), bytes.last()) {
        (Some(&first), Some(&last))
            if first.is_ascii() && last.is_ascii() && !ascii_space(first) && !ascii_space(last) =>
        {
            raw
        }
        _ => raw.trim(),
    }
}

#[inline]
fn classify<'a>(raw: &'a str, na: &NaValues, fmt: &NumberFormat) -> Cell<'a> {
    let trimmed = trimmed(raw);
    match trimmed {
        "" => return Cell::Missing(0),
        "NA" => return Cell::Missing(1),
        "." => return Cell::Missing(2),
        _ => {}
    }
    if na.values.is_empty() {
        return Cell::Value(trimmed, None);
    }
    let number = na.any_number.then(|| parse_float(trimmed, fmt));
    let whole = if na.any_whole {
        whole_number(trimmed, fmt)
    } else {
        None
    };
    for (i, value) in na.values.iter().enumerate() {
        // Two whole numbers are the same by their digits, and any other two numbers as
        // Floats: `-99` is also `-99.0`, and 9007199254740993 is not 9007199254740992.
        let same_number = match (&value.whole, &whole) {
            (Some((code_negative, code)), Some((negative, digits))) => {
                code_negative == negative && code.as_str() == digits.as_ref()
            }
            _ => value.number.is_some() && value.number == number.flatten(),
        };
        if value.text == trimmed || same_number {
            return Cell::NaValue(i);
        }
    }
    Cell::Value(trimmed, number)
}

fn parse_bool(text: &str) -> Option<bool> {
    if text.eq_ignore_ascii_case("true") {
        Some(true)
    } else if text.eq_ignore_ascii_case("false") {
        Some(false)
    } else {
        None
    }
}

/// A whole number written as one to eighteen digits with or without a minus sign before
/// them: the commonest cell of a large file, summed as it stands. Eighteen digits cannot pass
/// 64 bits, so the sum is the number the general rule of [`parse_int`] gives for the same
/// text, without its checks. `None` for any other text, whether or not it is a number.
#[inline]
fn digits(bytes: &[u8]) -> Option<i64> {
    let (negative, digits) = match bytes.split_first() {
        Some((b'-', rest)) => (true, rest),
        _ => (false, bytes),
    };
    if !(1..=18).contains(&digits.len()) {
        return None;
    }
    let mut k: i64 = 0;
    for &b in digits {
        let digit = b.wrapping_sub(b'0');
        if digit > 9 {
            return None;
        }
        k = k * 10 + i64::from(digit);
    }
    Some(if negative { -k } else { k })
}

/// A whole decimal number with an optional minus sign, within 64 bits (section 3.7), grouped
/// digits allowed where `fmt` has a separator.
#[inline]
fn parse_int(text: &str, fmt: &NumberFormat) -> Option<i64> {
    if fmt.digits_stand()
        && let Some(k) = digits(text.as_bytes())
    {
        return Some(k);
    }
    let text = fmt.normalise(text)?;
    let digits = text.strip_prefix('-').unwrap_or(&text);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// The powers of ten a Float holds exactly.
const POWERS_OF_TEN: [f64; 16] = [
    1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15,
];

/// A number written as digits with at most one point among them and with or without a minus
/// sign before them, fifteen digits at most: `12`, `-0.5`, `3.`, `.25`. Nearly every decimal
/// of a file is written so. Fifteen digits are a whole number a Float holds exactly, and so
/// is the power of ten they are divided by, so the one division gives the Float nearest to
/// the number written: the same bits the general rule of [`parse_float`] gives, which reads
/// such a number by the same division. `None` for any other text, whether or not it is a
/// number.
#[inline]
fn plain_decimal(bytes: &[u8]) -> Option<f64> {
    let (negative, written) = match bytes.split_first() {
        Some((b'-', rest)) => (true, rest),
        _ => (false, bytes),
    };
    if written.len() > 16 {
        return None;
    }
    let mut digits = 0usize;
    let mut after_point: Option<usize> = None;
    let mut whole: u64 = 0;
    for &b in written {
        let digit = b.wrapping_sub(b'0');
        if digit <= 9 {
            whole = whole * 10 + u64::from(digit);
            digits += 1;
            if let Some(places) = &mut after_point {
                *places += 1;
            }
        } else if b == b'.' && after_point.is_none() {
            after_point = Some(0);
        } else {
            return None;
        }
    }
    if digits == 0 || digits > 15 {
        return None;
    }
    let value = whole as f64 / POWERS_OF_TEN[after_point.unwrap_or(0)];
    Some(if negative { -value } else { value })
}

/// A decimal or scientific number (`4.2e1`, `.5`, `-1e-6`), or the words `Inf`, `-Inf` and
/// `NaN` in any case, as R and Python write them; the decimal mark and grouped digits as `fmt`
/// says (`decimal:` and `thousands:`), so that `1,5` and `1.234,5` are numbers in a file with a
/// decimal comma and a `.` separator.
#[inline]
fn parse_float(text: &str, fmt: &NumberFormat) -> Option<f64> {
    if fmt.is_plain()
        && let Some(x) = plain_decimal(text.as_bytes())
    {
        return Some(x);
    }
    parse_float_by_rule(text, fmt)
}

/// [`parse_float`] for every text: the rule itself.
fn parse_float_by_rule(text: &str, fmt: &NumberFormat) -> Option<f64> {
    let normalised = fmt.normalise(text)?;
    let text = normalised.as_ref();
    let unsigned = text.strip_prefix(['-', '+']).unwrap_or(text);
    if unsigned.eq_ignore_ascii_case("inf") || unsigned.eq_ignore_ascii_case("infinity") {
        return Some(if text.starts_with('-') {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        });
    }
    if unsigned.eq_ignore_ascii_case("nan") {
        return Some(f64::NAN);
    }
    let numeric = text
        .bytes()
        .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'-' | b'+' | b'e' | b'E'));
    if numeric { text.parse().ok() } else { None }
}

/// What the first rows of a column say about its type, one value at a time.
#[derive(Clone, Copy)]
struct Guess {
    bool_ok: bool,
    int_ok: bool,
    float_ok: bool,
    date_ok: bool,
    datetime_ok: bool,
    any: bool,
}

impl Guess {
    fn new() -> Guess {
        Guess {
            bool_ok: true,
            int_ok: true,
            float_ok: true,
            date_ok: true,
            datetime_ok: true,
            any: false,
        }
    }

    /// Whether a value could still change the guess: not once the column can only be text.
    fn open(&self) -> bool {
        !self.any
            || self.bool_ok
            || self.int_ok
            || self.float_ok
            || self.date_ok
            || self.datetime_ok
    }

    fn see(&mut self, value: &str, fmt: &NumberFormat) {
        if !self.open() {
            return;
        }
        self.any = true;
        self.bool_ok = self.bool_ok && parse_bool(value).is_some();
        self.int_ok = self.int_ok && parse_int(value, fmt).is_some();
        // A whole number is a number: its text is not parsed a second time to learn that.
        self.float_ok = self.float_ok && (self.int_ok || parse_float(value, fmt).is_some());
        self.date_ok = self.date_ok && parse_iso_date(value).is_some();
        self.datetime_ok = self.datetime_ok && parse_iso_datetime(value).is_some();
    }

    /// The type the values seen suggest.
    fn settle(&self) -> ColumnType {
        if !self.any {
            ColumnType::Str
        } else if self.bool_ok {
            ColumnType::Bool
        } else if self.int_ok {
            ColumnType::Int
        } else if self.float_ok {
            ColumnType::Float
        } else if self.date_ok {
            ColumnType::Date
        } else if self.datetime_ok {
            ColumnType::DateTime
        } else {
            ColumnType::Str
        }
    }
}

/// The shape of a value that looks like a date in a form Zeff does not guess: three numbers
/// between one separator, with a four-digit year first or last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DateShape {
    separator: char,
    year_first: bool,
    first: u32,
    second: u32,
}

fn date_shape(value: &str) -> Option<DateShape> {
    let separator = ['/', '.', '-']
        .into_iter()
        .find(|s| value.matches(*s).count() == 2)?;
    let parts: Vec<&str> = value.split(separator).collect();
    if parts.len() != 3
        || !parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    let short = |p: &str| p.len() <= 2;
    let year_first = parts[0].len() == 4 && short(parts[1]) && short(parts[2]);
    let year_last = parts[2].len() == 4 && short(parts[0]) && short(parts[1]);
    if !(year_first || year_last) {
        return None;
    }
    let (a, b) = if year_first {
        (parts[1], parts[2])
    } else {
        (parts[0], parts[1])
    };
    Some(DateShape {
        separator,
        year_first,
        first: a.parse().ok()?,
        second: b.parse().ok()?,
    })
}

/// How a column name is written in code: plain, or in backticks.
/// The cells read as `NA` without being asked: an empty cell, `NA` and `.`, as a note names
/// them.
const MISSING_CODES: [&str; 3] = ["empty", "\"NA\"", "\".\""];

/// The note on the cells of a column read as `NA` by the default codes, with the count of
/// each (open decision #326, item 5): `.` is Stata's missing value, and a column of them is
/// better seen than taken in silence.
fn missing_codes_note(name: &str, codes: [usize; 3]) -> Option<Diagnostic> {
    let total: usize = codes.iter().sum();
    if total == 0 {
        return None;
    }
    let each: Vec<String> = codes
        .iter()
        .zip(MISSING_CODES)
        .filter(|(n, _)| **n > 0)
        .map(|(n, code)| match (code, *n) {
            ("empty", 1) => "1 empty cell".to_string(),
            ("empty", n) => format!("{} empty cells", count(n as u64)),
            (code, n) => format!("{} {code}", count(n as u64)),
        })
        .collect();
    Some(Diagnostic::plain_note(format!(
        "{} {} of {} read as NA: {}",
        count(total as u64),
        if total == 1 { "value" } else { "values" },
        shown(name),
        each.join(", ")
    )))
}

/// A file read as one column of text whose every value holds a space, or every value a
/// tab, and whose name does too where the file has a header: most likely a file whose
/// values are separated by spaces (open decision #326, item 4). Not when `delim:` was given.
fn spaced_values_warning(
    table: &Table,
    header: Option<&str>,
    delim_given: bool,
) -> Option<Diagnostic> {
    if delim_given || table.n_cols() != 1 {
        return None;
    }
    let (_, column) = table.columns().next()?;
    let mut values = column.as_strs()?.flatten().peekable();
    values.peek()?;
    let (mut spaces, mut tabs) = (true, true);
    for value in values {
        spaces &= value.contains(' ');
        tabs &= value.contains('\t');
        if !spaces && !tabs {
            return None;
        }
    }
    let (holds, delim) = if tabs {
        ("a tab", "\\t")
    } else {
        ("a space", " ")
    };
    if header.is_some_and(|name| !name.contains(if tabs { '\t' } else { ' ' })) {
        return None;
    }
    Some(
        Diagnostic::warning(
            "W0603",
            format!("the file was read as one column, and every value in it holds {holds}"),
        )
        .help(format!(
            "if the values are separated by {}, read the file with `delim: \"{delim}\"`",
            if tabs { "tabs" } else { "spaces" }
        )),
    )
}

/// The warning on values that hold the replacement character U+FFFD (open decision #326,
/// item 6): `rows` data rows hold it, the first of them data row `row`, on line `line`.
fn replacement_warning(rows: usize, row: usize, line: usize) -> Diagnostic {
    let message = if rows == 1 {
        format!(
            "1 row holds the replacement character U+FFFD, {} of the file",
            row_and_line(row, line)
        )
    } else {
        format!(
            "{} rows hold the replacement character U+FFFD, the first of them {} of the file",
            count(rows as u64),
            row_and_line(row, line)
        )
    };
    Diagnostic::warning("W0604", message).help(
        "the character stands for letters lost when the file was once decoded in the wrong encoding. They cannot be recovered from this copy, so read the original with its encoding named, as in `encoding: \"windows-1252\"`",
    )
}

/// The line, counted from the walk's first line, on which the record `target` of a walk
/// begins, counted from 0.
struct LineOf {
    target: usize,
    records: usize,
    line: usize,
}

impl Records for LineOf {
    fn field(&mut self, _: usize, _: &str, _: usize) {}

    fn end(&mut self, _: usize, line: usize) -> bool {
        if self.records == self.target {
            self.line = line;
            return false;
        }
        self.records += 1;
        true
    }
}

/// Words joined as a sentence lists them: "a", "a and b", "a, b and c".
pub(crate) fn listed(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

pub(crate) fn shown(name: &str) -> String {
    if is_plain_name(name) {
        name.to_string()
    } else {
        format!("`{name}`")
    }
}

// ----- reading -----

/// The first record of the file: the header, or in a file without one the row that says how
/// many columns there are.
#[derive(Default)]
struct Head {
    fields: Vec<String>,
    found: bool,
    blank: usize,
}

impl Records for Head {
    fn field(&mut self, _at: usize, raw: &str, _line: usize) {
        self.fields.push(raw.to_string());
    }

    fn end(&mut self, _fields: usize, _line: usize) -> bool {
        self.found = true;
        false
    }

    fn blank(&mut self) {
        self.blank += 1;
    }
}

/// What a walk has seen, past the rows every type is guessed from, of a column that had no
/// value in them (open decision #458).
#[derive(Clone, Copy, Default)]
struct Seen {
    /// Whether the column still waits for values: fewer than [`GUESS_ROWS`] so far, and its
    /// guess not yet settled as text.
    waiting: bool,
    values: usize,
    /// The record its first value stands in, counted from 0, and the line that record
    /// begins on, counted from the first line of the data as line 0.
    first: Option<(usize, usize)>,
}

/// The records of the data counted, with the first whose number of fields is not the
/// header's. The first [`GUESS_ROWS`] of them are also looked at for the types of their
/// columns, and the walk can stop there, unless a column that is guessed had no value in
/// them: the walk then goes on until each such column has shown its first [`GUESS_ROWS`]
/// values, or to the end of the file.
struct Survey<'a> {
    guesses: Vec<Guess>,
    /// Whether each column's type is declared, so that nothing is guessed for it.
    declared: Vec<bool>,
    /// Empty until the first [`GUESS_ROWS`] records are passed.
    late: Vec<Seen>,
    /// How many columns of `late` still wait.
    waiting: usize,
    na: &'a NaValues,
    numbers: NumberFormat,
    /// Whether to go on past the rows the types are guessed from.
    whole_file: bool,
    records: usize,
    blank: usize,
    /// The lines of the file passed by the walks before this one.
    lines_before: usize,
    uneven: Option<Uneven>,
}

impl Survey<'_> {
    /// The first [`GUESS_ROWS`] records are passed: every column that is guessed and had no
    /// value in them waits for its first values further down.
    fn begin_late(&mut self) {
        self.late = self
            .guesses
            .iter()
            .enumerate()
            .map(|(c, guess)| Seen {
                waiting: !guess.any && !self.declared.get(c).copied().unwrap_or(false),
                values: 0,
                first: None,
            })
            .collect();
        self.waiting = self.late.iter().filter(|seen| seen.waiting).count();
    }

    /// A field past the first records, looked at only for a column that still waits.
    fn late_field(&mut self, at: usize, raw: &str, line: usize) {
        let Some(seen) = self.late.get_mut(at) else {
            return;
        };
        if !seen.waiting {
            return;
        }
        let Cell::Value(value, _) = classify(raw, self.na, &self.numbers) else {
            return;
        };
        if seen.first.is_none() {
            seen.first = Some((self.records, self.lines_before + line));
        }
        let guess = &mut self.guesses[at];
        guess.see(value, &self.numbers);
        seen.values += 1;
        // A column that can only be text is settled whatever else it holds.
        if seen.values == GUESS_ROWS || !guess.open() {
            seen.waiting = false;
            self.waiting -= 1;
        }
    }
}

impl Records for Survey<'_> {
    #[inline]
    fn field(&mut self, at: usize, raw: &str, line: usize) {
        if self.records >= GUESS_ROWS {
            if self.waiting > 0 {
                self.late_field(at, raw, line);
            }
            return;
        }
        if let Some(guess) = self.guesses.get_mut(at)
            && guess.open()
            && let Cell::Value(value, _) = classify(raw, self.na, &self.numbers)
        {
            guess.see(value, &self.numbers);
        }
    }

    #[inline]
    fn end(&mut self, fields: usize, line: usize) -> bool {
        if fields != self.guesses.len() && self.uneven.is_none() {
            self.uneven = Some(Uneven {
                row: self.records,
                line: self.lines_before + line,
                found: fields,
            });
        }
        self.records += 1;
        if self.records == GUESS_ROWS {
            self.begin_late();
        }
        self.whole_file || self.records < GUESS_ROWS || self.waiting > 0
    }

    fn blank(&mut self) {
        self.blank += 1;
    }
}

fn read(
    bytes: &[u8],
    options: &CsvOptions,
    full: bool,
    chunk_bytes: usize,
) -> Result<CsvRead, CsvError> {
    read_numbered(bytes, options, full, chunk_bytes, None)
}

/// The fields of a fixed-width file, cut and written as delimited text with a header of their
/// names, read by the rules of delimited text (release 0.11.0, step 23b; #414). `header_line`
/// is the line of the file the header stands for, the last line skipped or 0, so that each
/// message names a line of the file that was cut.
pub(crate) fn read_cut(
    bytes: &[u8],
    options: &CsvOptions,
    full: bool,
    header_line: usize,
) -> Result<CsvRead, CsvError> {
    read_numbered(bytes, options, full, CHUNK_BYTES, Some(header_line))
}

fn read_numbered(
    bytes: &[u8],
    options: &CsvOptions,
    full: bool,
    chunk_bytes: usize,
    header_line: Option<usize>,
) -> Result<CsvRead, CsvError> {
    let mut messages: Vec<Diagnostic> = Vec::new();

    let decoded = decode(bytes, options)?;
    let bytes: &[u8] = &decoded;
    let body = match bytes.strip_prefix(b"\xEF\xBB\xBF") {
        Some(rest) => {
            messages.push(Diagnostic::plain_note(
                "a byte-order mark at the start of the file was removed",
            ));
            rest
        }
        None => bytes,
    };
    let (body, passed) = without_dos_end(body);
    if passed > 0 {
        messages.push(dos_end_note(passed));
    }
    let body = &body[skip_lines(body, options.skip)..];

    // With a decimal comma the comma cannot be the delimiter: `;` is the default then.
    let usual = if options.numbers.decimal == b',' {
        b';'
    } else {
        b','
    };
    let delim = match options.delim {
        Some(d) => d,
        None => match detect_delimiter(body, options.quote) {
            Some(b'\t') => {
                messages.push(Diagnostic::plain_note(
                    "delimiter tab detected from the first line",
                ));
                b'\t'
            }
            Some(d) => {
                messages.push(Diagnostic::plain_note(format!(
                    "delimiter `{}` detected from the first line",
                    d as char
                )));
                d
            }
            None => usual,
        },
    };

    // A fault in the walk over the records stops the reading whatever else is wrong with the
    // file, the first one in the file first: every walk below is over a part no earlier walk
    // found one in, so the first it meets is the file's first. Lines are numbered as a text
    // editor numbers them: the first line of the file is line 1, and a skipped line counts.
    let input = Input::new(body, delim, options.quote);
    let first_line = header_line.unwrap_or(options.skip + 1);

    // The header and the names. In a file without a header the first record is data, and
    // only says how many columns there are.
    let mut head = Head::default();
    let headed = scan(&input, 0, usize::MAX, &mut head);
    if let Some((kind, line)) = headed.fatal {
        return Err(fatal(kind, first_line + line));
    }
    let (originals, data_start, data_line, blank_before) = if options.header {
        if !head.found {
            return Err(CsvError::NoHeader);
        }
        (
            head.fields,
            headed.end,
            first_line + headed.lines,
            head.blank,
        )
    } else {
        let width = if head.found { head.fields.len() } else { 0 };
        (
            (1..=width).map(|i| format!("v{i}")).collect(),
            0,
            first_line,
            0,
        )
    };
    let mut renamed: Vec<Diagnostic> = Vec::new();
    // The names `names:` gives stand in place of the header's, which may then hold a name
    // twice; a list of the wrong length is refused after any fault of the walk.
    let (originals, names) = match originals_or_given(originals.clone(), options) {
        Ok(originals) => {
            let names = name_columns(&originals, options, &mut renamed);
            (originals, names)
        }
        Err(refusal) => (originals, Err(refusal)),
    };

    // Declared types.
    let mut declared: BTreeMap<usize, TypeSpec> = BTreeMap::new();
    let mut no_such_column = None;
    if let Ok(names) = &names {
        for (name, spec) in &options.types {
            // By the name the script will use, or by the header as the file writes it.
            let Some(position) = names
                .iter()
                .position(|n| n == name)
                .or_else(|| originals.iter().position(|n| n == name))
            else {
                no_such_column = Some(CsvError::NoSuchColumn {
                    name: name.clone(),
                    candidates: names.clone(),
                });
                break;
            };
            declared.insert(position, spec.clone());
        }
    }

    // The first rows, for the types that are guessed. The whole file is walked here when
    // something is already wrong, since a fault further down may be the one to report, and
    // when only the names and types are wanted: the walk is then the whole reading.
    let na_values = NaValues::new(options);
    let whole_file = !full || names.is_err() || no_such_column.is_some();
    let mut survey = Survey {
        guesses: vec![Guess::new(); originals.len()],
        declared: (0..originals.len())
            .map(|c| declared.contains_key(&c))
            .collect(),
        late: Vec::new(),
        waiting: 0,
        na: &na_values,
        numbers: options.numbers,
        whole_file,
        records: 0,
        blank: 0,
        lines_before: 0,
        uneven: None,
    };
    let mut surveyed = scan(&input, data_start, usize::MAX, &mut survey);
    if surveyed.fatal.is_none() && survey.uneven.is_some() && surveyed.end < input.len() {
        // A row of the wrong width among the first rows: the rest of the file is walked for
        // a fault that is reported before it.
        survey.whole_file = true;
        survey.lines_before = surveyed.lines;
        let rest = scan(&input, surveyed.end, usize::MAX, &mut survey);
        surveyed.fatal = rest.fatal.map(|(kind, line)| (kind, surveyed.lines + line));
    }
    if let Some((kind, line)) = surveyed.fatal {
        return Err(fatal(kind, data_line + line));
    }
    let names = names?;
    if let Some(uneven) = survey.uneven {
        return Err(CsvError::FieldCount {
            row: uneven.row + 1,
            line: data_line + uneven.line,
            found: uneven.found,
            expected: names.len(),
        });
    }
    if let Some(error) = no_such_column {
        return Err(error);
    }

    // A column that is guessed and had no value in the first rows: where its first value
    // stands, or that it has none in any row. The walk went on to its values, or to the end
    // of the file, so a guess that saw nothing saw every row. A file of no rows has no
    // column to say it of.
    let late: Vec<Late> = survey
        .guesses
        .iter()
        .enumerate()
        .map(|(c, guess)| {
            if declared.contains_key(&c) || survey.records == 0 {
                Late::No
            } else if !guess.any {
                Late::Never
            } else {
                match survey.late.get(c).and_then(|seen| seen.first) {
                    Some((record, line)) => Late::From {
                        row: record + 1,
                        line: data_line + line,
                    },
                    None => Late::No,
                }
            }
        })
        .collect();

    // The types: declared, or guessed from the first rows, or from the first values of a
    // column whose first rows hold none.
    let specs: Vec<TypeSpec> = survey
        .guesses
        .iter()
        .enumerate()
        .map(|(c, guess)| match declared.get(&c) {
            Some(spec) => spec.clone(),
            None => TypeSpec::guessed(guess.settle()),
        })
        .collect();
    let mut schema = Schema {
        names: names.clone(),
        types: specs.iter().map(TypeSpec::column_type).collect(),
    };
    let blank_note = |blank_rows: usize| {
        Diagnostic::plain_note(format!(
            "{} blank {} skipped",
            count(blank_rows as u64),
            if blank_rows == 1 { "line" } else { "lines" }
        ))
    };

    if !full {
        if blank_before + survey.blank > 0 {
            messages.push(blank_note(blank_before + survey.blank));
        }
        messages.extend(renamed);
        return Ok(CsvRead {
            delim,
            table: Table::new(Vec::new()).unwrap_or_else(|_| unreachable!()),
            schema,
            messages,
        });
    }

    // The data, a chunk at a time.
    let is_declared: Vec<bool> = (0..specs.len())
        .map(|c| declared.contains_key(&c))
        .collect();
    let is_late: Vec<bool> = late
        .iter()
        .map(|late| matches!(late, Late::From { .. }))
        .collect();
    let rules = Rules::new(&specs, &is_declared, &is_late, &na_values, options.numbers);
    let chunk_bytes = chunk_bytes.max(1);
    let total = input.len() - data_start;
    let mut chunk = Chunk::new(&rules);
    let mut join = Join::new(&rules);
    let mut at = data_start;
    while at < input.len() {
        let limit = (at / chunk_bytes + 1).saturating_mul(chunk_bytes);
        let scanned = scan(&input, at, limit, &mut chunk);
        if let Some((kind, line)) = scanned.fatal {
            return Err(fatal(kind, data_line + join.lines + line));
        }
        if let Some(uneven) = chunk.uneven {
            // A row of the wrong width: the rest of the file is walked for a fault that is
            // reported before it.
            let mut rest = Survey {
                guesses: Vec::new(),
                declared: Vec::new(),
                late: Vec::new(),
                waiting: 0,
                na: &na_values,
                numbers: options.numbers,
                whole_file: true,
                records: GUESS_ROWS,
                blank: 0,
                lines_before: 0,
                uneven: Some(uneven),
            };
            if let Some((kind, line)) = scan(&input, scanned.end, usize::MAX, &mut rest).fatal {
                return Err(fatal(kind, data_line + join.lines + scanned.lines + line));
            }
            return Err(CsvError::FieldCount {
                row: join.rows + uneven.row + 1,
                line: data_line + join.lines + uneven.line,
                found: uneven.found,
                expected: names.len(),
            });
        }
        at = scanned.end;
        let progress = Progress {
            read: at - data_start,
            total,
        };
        join.append(&mut chunk, scanned.lines, progress);
    }

    if blank_before + join.blank > 0 {
        messages.push(blank_note(blank_before + join.blank));
    }
    messages.extend(renamed);
    let mut replaced = Vec::new();
    let columns = join.finish(
        &names,
        &rules,
        options,
        data_line,
        &mut messages,
        &mut replaced,
    )?;
    // The type each column was read as: a guessed `Int` may have been widened to `Float` by
    // a decimal beyond the rows the guess looked at (open decision #169).
    for (ty, (_, column)) in schema.types.iter_mut().zip(&columns) {
        *ty = column.ty();
    }
    late_notes(&names, &late, &schema.types, &mut messages);
    let table = Table::new(columns).map_err(|e| match e {
        zeff_columns::TableError::DuplicateName(name) => CsvError::RepeatedName {
            name,
            positions: (0, 0),
        },
        zeff_columns::TableError::LengthMismatch { .. } => CsvError::NoHeader,
    })?;
    let header = originals
        .first()
        .filter(|_| options.header)
        .map(String::as_str);
    messages.extend(spaced_values_warning(
        &table,
        header,
        options.delim.is_some(),
    ));
    replaced.sort_unstable();
    replaced.dedup();
    if let Some(&first) = replaced.first() {
        let mut line_of = LineOf {
            target: first,
            records: 0,
            line: 0,
        };
        scan(&input, data_start, usize::MAX, &mut line_of);
        messages.push(replacement_warning(
            replaced.len(),
            first + 1,
            data_line + line_of.line,
        ));
    }
    Ok(CsvRead {
        delim,
        table,
        schema,
        messages,
    })
}

/// How a file whose header names two columns alike is read, in the two help lines of Z0605
/// (open decision #466).
const NAMES_IN_THE_CALL: &str = "rename one of them in the file, or name the columns in the call: `names: [\"a\", \"b\"]`, with a name for each column, replaces the names of the header";
const NAMES_PASSED_OVER: &str = "for a file of many columns, `header: false, skip: 1` passes over the line of names and reads the columns as `v1`, `v2`, …";

/// The names the columns start from: those of the header, or `v1`, `v2`, … in a file without
/// one, unless `names:` gives a list, which stands in their place when it has a name for
/// each column and is refused when it has not.
pub(crate) fn originals_or_given(
    originals: Vec<String>,
    options: &CsvOptions,
) -> Result<Vec<String>, CsvError> {
    match &options.given {
        None => Ok(originals),
        Some(given) if given.len() == originals.len() => Ok(given.clone()),
        Some(given) => Err(CsvError::NamesCount {
            given: given.len(),
            found: originals.len(),
        }),
    }
}

/// The column names after the name rule, checked for emptiness, repeats and case clashes.
pub(crate) fn name_columns(
    originals: &[String],
    options: &CsvOptions,
    messages: &mut Vec<Diagnostic>,
) -> Result<Vec<String>, CsvError> {
    let names: Vec<String> = match options.names {
        // A column with no name is named by its position, as in a file read with
        // `header: false`, and noted (open decision #327). R writes such a column whenever it
        // keeps row names, which `write.csv` does unless told not to.
        NameRule::Keep => {
            let unnamed: Vec<usize> = (0..originals.len())
                .filter(|&i| originals[i].is_empty())
                .collect();
            if !unnamed.is_empty() {
                let positions: Vec<String> = unnamed.iter().map(|i| (i + 1).to_string()).collect();
                let names: Vec<String> = unnamed.iter().map(|i| format!("v{}", i + 1)).collect();
                messages.push(Diagnostic::plain_note(if unnamed.len() == 1 {
                    format!(
                        "column {} has no name in the file and is read as {}",
                        positions[0], names[0]
                    )
                } else {
                    format!(
                        "columns {} have no name in the file and are read as {}",
                        listed(&positions),
                        listed(&names)
                    )
                }));
            }
            originals
                .iter()
                .enumerate()
                .map(|(i, n)| {
                    if n.is_empty() {
                        format!("v{}", i + 1)
                    } else {
                        n.clone()
                    }
                })
                .collect()
        }
        NameRule::Snake => originals
            .iter()
            .enumerate()
            .map(|(i, n)| snake_name(n, i + 1))
            .collect(),
    };
    if options.names == NameRule::Snake {
        let changed: Vec<String> = originals
            .iter()
            .zip(&names)
            .filter(|(o, n)| o != n)
            .map(|(o, n)| format!("`{o}` to `{n}`"))
            .collect();
        if !changed.is_empty() {
            messages.push(Diagnostic::plain_note(format!(
                "`names: snake` renamed {} {}: {}",
                count(changed.len() as u64),
                if changed.len() == 1 {
                    "column"
                } else {
                    "columns"
                },
                changed.join(", ")
            )));
        }
    }
    // The first earlier column whose name is the same, ignoring case, is the one reported: an
    // exact repeat or a case clash. A map from the lower-case name to its first position finds it
    // in one step, so that a header of tens of thousands of names is not compared in pairs.
    let mut first_at: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for (i, name) in names.iter().enumerate() {
        let lower = name.to_lowercase();
        if let Some(&j) = first_at.get(&lower) {
            let earlier = &names[j];
            return Err(if earlier == name {
                if options.names == NameRule::Snake && originals[j] != originals[i] {
                    CsvError::SnakeClash {
                        first: originals[j].clone(),
                        second: originals[i].clone(),
                        snake: name.clone(),
                    }
                } else {
                    CsvError::RepeatedName {
                        name: name.clone(),
                        positions: (j + 1, i + 1),
                    }
                }
            } else {
                CsvError::CaseClash {
                    first: earlier.clone(),
                    second: name.clone(),
                }
            });
        }
        first_at.insert(lower, i);
    }
    Ok(names)
}

/// A text column whose values all look like dates in a form Zeff does not guess (section 4.1).
fn date_like_note<'a>(
    name: &str,
    values: impl Iterator<Item = &'a str>,
    messages: &mut Vec<Diagnostic>,
) {
    let mut shape: Option<DateShape> = None;
    let mut examples: Vec<&str> = Vec::new();
    let (mut day_first, mut month_first) = (false, false);
    let mut any = false;
    for value in values {
        any = true;
        let Some(s) = date_shape(value) else {
            return;
        };
        match shape {
            None => shape = Some(s),
            Some(first) if first.separator != s.separator || first.year_first != s.year_first => {
                return;
            }
            Some(_) => {}
        }
        if !s.year_first {
            day_first |= s.first > 12;
            month_first |= s.second > 12;
        }
        if examples.len() < 3 {
            examples.push(value);
        }
    }
    let (Some(shape), true) = (shape, any) else {
        return;
    };
    let sep = shape.separator;
    let column = shown(name);
    let help = if shape.year_first {
        format!("declare `types: {{{column}: Date(\"%Y{sep}%m{sep}%d\")}}`")
    } else if day_first && !month_first {
        format!("declare `types: {{{column}: Date(\"%d{sep}%m{sep}%Y\")}}`")
    } else if month_first && !day_first {
        format!("declare `types: {{{column}: Date(\"%m{sep}%d{sep}%Y\")}}`")
    } else {
        format!(
            "if the day comes first, declare `types: {{{column}: Date(\"%d{sep}%m{sep}%Y\")}}`. If the month does, declare `\"%m{sep}%d{sep}%Y\"`"
        )
    };
    messages.push(
        Diagnostic::plain_note(format!(
            "{column} looks like dates ({}) and was read as text",
            examples.join(", ")
        ))
        .help(help),
    );
}

/// W0601: two values of a text column that differ only in their Unicode normalisation form.
fn normalisation_warning<'a>(
    name: &str,
    values: impl Iterator<Item = &'a str>,
    messages: &mut Vec<Diagnostic>,
) {
    let mut seen: BTreeMap<String, &str> = BTreeMap::new();
    for value in values.filter(|v| !v.is_ascii()) {
        let normalised = nfc(value);
        match seen.get(&normalised) {
            Some(other) if *other != value => {
                messages.push(
                    Diagnostic::warning(
                        "W0601",
                        format!(
                            "{} holds values that differ only in their Unicode normalisation form, such as \"{other}\" and \"{value}\"",
                            shown(name)
                        ),
                    )
                    .help("Zeff treats them as different values. Normalise the text in the file so that `==` and grouping treat them as one"),
                );
                return;
            }
            Some(_) => {}
            None => {
                seen.insert(normalised, value);
            }
        }
    }
}

/// Read a file in full.
pub fn read_csv(bytes: &[u8], options: &CsvOptions) -> Result<CsvRead, CsvError> {
    read(bytes, options, true, CHUNK_BYTES)
}

/// The names and types of a file's columns, from its header and first rows, without reading the
/// data: what `zeff check` will cache in `.zeff/schemas/`.
pub fn csv_schema(
    bytes: &[u8],
    options: &CsvOptions,
) -> Result<(Schema, Vec<Diagnostic>), CsvError> {
    let CsvRead {
        schema, messages, ..
    } = read(bytes, options, false, CHUNK_BYTES)?;
    Ok((schema, messages))
}

impl CsvError {
    /// The message the specification prints, for the file `path` read by the call at `span` in
    /// the script `file`.
    pub fn diagnostic(&self, path: &str, span: Span, file: &str) -> Diagnostic {
        let d = match self {
            CsvError::NotUtf8 { line } => Diagnostic::error("Z0608", format!("line {} of `{path}` is not valid UTF-8", count(*line as u64)))
                .primary(span, "the file must be UTF-8, or name its encoding")
                .help("name the file's encoding, as in `encoding: \"windows-1252\"` (the names of the WHATWG list), or save it as UTF-8 from the program that made it"),
            CsvError::Undecodable { line, encoding } => Diagnostic::error("Z0608", format!("line {} of `{path}` cannot be decoded as {encoding}", count(*line as u64)))
                .primary(span, "a byte the encoding does not have")
                .help("check the file's encoding in the program that made it. The names of the WHATWG list are accepted, such as `windows-1252`, `iso-8859-15` or `utf-16le`"),
            CsvError::NoHeader => Diagnostic::error("Z0605", format!("`{path}` has no header line"))
                .primary(span, "the file is empty")
                .help("the first row names the columns. A file without one is read with `header: false`"),
            CsvError::RepeatedName { name, positions } => Diagnostic::error("Z0605", format!("`{path}` has two columns called `{name}` (positions {} and {})", positions.0, positions.1))
                .primary(span, "column names must be distinct")
                .help(NAMES_IN_THE_CALL)
                .help(NAMES_PASSED_OVER),
            CsvError::CaseClash { first, second } => Diagnostic::error("Z0605", format!("`{path}` has columns `{first}` and `{second}`, which differ only in case"))
                .primary(span, "names are case-sensitive, so these would be confused")
                .help(NAMES_IN_THE_CALL),
            CsvError::NamesCount { given, found } => Diagnostic::error("Z0401", format!("`names:` gives {} {}, and `{path}` has {} {}", count(*given as u64), if *given == 1 { "name" } else { "names" }, count(*found as u64), if *found == 1 { "column" } else { "columns" }))
                .primary(span, "a name for each column")
                .help("give one name for each column, in the order of the columns. `header: false` reads them as `v1`, `v2`, … where the names are not wanted"),
            CsvError::SnakeClash { first, second, snake } => Diagnostic::error("Z0605", format!("`names: snake` would give both `{first}` and `{second}` the name `{snake}`"))
                .primary(span, "two columns, one name")
                .help("rename one of them in the file, or keep the original names with `names: keep`"),
            CsvError::FieldCount { row, line, found, expected } => Diagnostic::error("Z0607", format!("{} of `{path}` has {found} {}, but the header has {expected}", row_and_line(*row, *line), if *found == 1 { "field" } else { "fields" }))
                .primary(span, "every row must have the same number of fields")
                .help("a delimiter inside a value must be in quotes, as in \"Smith, John\". Otherwise fix the row"),
            CsvError::UnclosedQuote { line } => Diagnostic::error("Z0607", format!("line {} of `{path}` opens a quote that is never closed", count(*line as u64)))
                .primary(span, "the rest of the file was read as one value")
                .help("a quotation mark inside a quoted value is written twice: \"5\"\" tall\""),
            CsvError::DoesNotFit { row, line, column, value, ty, declared, late, others } => {
                let first = NotFitting { row: *row, line: *line, column: column.clone(), value: value.clone(), ty: *ty, declared: *declared, late: *late };
                does_not_fit(path, span, &first, others)
            }
            CsvError::NoSuchColumn { name, candidates } => {
                let mut d = Diagnostic::error("Z0101", format!("no column `{name}` in `{path}`"))
                    .primary(span, "named in `types:`, but not in the file");
                d = match did_you_mean(name, candidates.iter().map(String::as_str)) {
                    Some(near) => d.help(format!("did you mean `{near}`?")),
                    None => {
                        let shown: Vec<&str> = candidates.iter().take(8).map(String::as_str).collect();
                        let more = if candidates.len() > 8 { format!(" and {} more", candidates.len() - 8) } else { String::new() };
                        d.help(format!("the file has: {}{more}", shown.join(", ")))
                    }
                };
                d
            }
        };
        d.in_file(file)
    }
}

/// `data row 138,883 (line 187,495)`: the row as the frame would number it, and where the
/// file holds it (open decision #326).
fn row_and_line(row: usize, line: usize) -> String {
    format!(
        "data row {} (line {})",
        count(row as u64),
        count(line as u64)
    )
}

/// A value as a message quotes it: on one line, its line breaks and tabs written as the
/// escapes a Zeff string takes, so that `na_values:` can be given what the message shows.
fn escaped(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

fn does_not_fit(path: &str, span: Span, first: &NotFitting, others: &[NotFitting]) -> Diagnostic {
    let at = row_and_line(first.row, first.line);
    let message = match first.ty {
        ColumnType::Int if decimal_in_int(first) => {
            format!("{at} of `{path}` has a decimal in a whole-number column")
        }
        ColumnType::Int | ColumnType::Float => {
            format!("{at} of `{path}` has text in a numeric column")
        }
        ColumnType::Bool => {
            format!("{at} of `{path}` has a value that is not true or false in a Bool column")
        }
        ColumnType::Date => {
            format!("{at} of `{path}` has a value that is not a date in a Date column")
        }
        ColumnType::DateTime => {
            format!("{at} of `{path}` has a value that is not a date and time in a DateTime column")
        }
        ColumnType::Str | ColumnType::Category | ColumnType::Opaque(_) => {
            format!("{at} of `{path}` has a value that does not fit its column")
        }
    };
    let row_text = |misfit: &NotFitting| format!("data row {}", count(misfit.row as u64));
    let how_read = |misfit: &NotFitting| {
        if misfit.declared {
            format!("declared as {} by `types:`", misfit.ty.name())
        } else if misfit.late {
            format!(
                "read as {} from its first {} values",
                misfit.ty.name(),
                count(GUESS_ROWS as u64)
            )
        } else {
            format!(
                "read as {} from the first {} rows",
                misfit.ty.name(),
                count(GUESS_ROWS as u64)
            )
        }
    };
    let label = format!(
        "column `{}` {}, and {} holds \"{}\"",
        first.column,
        how_read(first),
        row_text(first),
        escaped(&first.value)
    );
    let mut d = Diagnostic::error("Z0606", message).primary(span, label);
    if others.is_empty() {
        let col = shown(&first.column);
        let value = escaped(&first.value);
        let help = if decimal_in_int(first) {
            format!("declare it with `types: {{{col}: Float}}`, or fix the file")
        } else if first.declared {
            format!("add \"{value}\" to `na_values:`, or fix the file")
        } else {
            format!(
                "declare it with `types: {{{col}: Str}}`, add \"{value}\" to `na_values:`, or fix the file"
            )
        };
        return d.help(help);
    }
    // Every column that will not fit, so that one run again reads the file (open decision
    // #326, item 7). Each is named with its first value, up to a screenful of them.
    const SHOWN: usize = 9;
    for other in others.iter().take(SHOWN) {
        d = d.help(format!(
            "column `{}`, {}, has \"{}\" in {}",
            other.column,
            how_read(other),
            escaped(&other.value),
            row_and_line(other.row, other.line)
        ));
    }
    if others.len() > SHOWN {
        let more = others.len() - SHOWN;
        d = d.help(format!(
            "{} more {} values that do not fit",
            count(more as u64),
            if more == 1 {
                "column holds"
            } else {
                "columns hold"
            }
        ));
    }
    let all = std::iter::once(first).chain(others);
    let types: Vec<String> = all
        .clone()
        .filter(|misfit| !misfit.declared || decimal_in_int(misfit))
        .map(|misfit| {
            let ty = if decimal_in_int(misfit) {
                "Float"
            } else {
                "Str"
            };
            format!("{}: {ty}", shown(&misfit.column))
        })
        .collect();
    let help = if types.is_empty() {
        "add the values to `na_values:`, or fix the file".to_string()
    } else if all.clone().all(decimal_in_int) {
        format!(
            "declare them with `types: {{{}}}`, or fix the file",
            types.join(", ")
        )
    } else {
        format!(
            "declare them with `types: {{{}}}`, add the values to `na_values:`, or fix the file",
            types.join(", ")
        )
    };
    d.help(help)
}

/// A decimal in a column of whole numbers: `types:` declares the column a Float.
fn decimal_in_int(misfit: &NotFitting) -> bool {
    misfit.ty == ColumnType::Int && parse_float(&misfit.value, &NumberFormat::default()).is_some()
}
