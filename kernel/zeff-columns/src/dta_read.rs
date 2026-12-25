//! A Stata file, `.dta`, read as a table (Language Reference, section 6.1; release 0.11.0,
//! step 22b; zeff_open_decisions.md, #412).
//!
//! Thirteen versions of the format are read, every one Stata has released from 102 to 119:
//! 102, 103, 104, 105, 108, 110, 111, 113, 114 and 115 are one layout of fixed fields, whose
//! sizes grew from version to version, and 117, 118 and 119 one layout of named sections. A
//! file says in its first bytes which it is, and whether its numbers have the least or the
//! most significant byte first. Versions before 118 hold text in an encoding the file does
//! not name, read as Windows-1252 unless the caller names another, and the later ones in
//! UTF-8.
//!
//! A variable is read by its storage type and its display format. A `byte`, an `int` and a
//! `long` are whole numbers, a `float` and a `double` are numbers, a `str` and a `strL` are
//! text. A display format of dates (`%td`, and `%d` of the oldest versions) makes the numbers
//! a Date, one of times (`%tc`, `%tC`) a DateTime, and one of years, quarters or months
//! (`%ty`, `%tq`, `%tm`) a Period. Stata's missing values, `.` and `.a` to `.z`, are read as
//! `NA`, and the letters met are kept in the column's `missing_codes`.
//!
//! [`schema`] gives the columns without reading the data, and [`read`] the table, with what
//! the reading met on the way. Nothing here opens a file.

use crate::column::{Column, ColumnType, Missing};
use crate::declaration::{Frequency, Opaque};
use crate::dta_write::HIGH_1252;
use crate::metadata::{MetadataKey, format_json_strings, format_value_labels};
use crate::table::{Table, TableError};
use std::collections::HashMap;

/// The versions of the format that are read.
pub const VERSIONS: [u16; 13] = [
    102, 103, 104, 105, 108, 110, 111, 113, 114, 115, 117, 118, 119,
];

/// The days from 1 January 1960, where Stata begins its count, to 1 January 1970.
const DAYS_1960: i64 = 3_653;
const MILLIS_DAY: i64 = 86_400_000;
const MILLIS_1960: i64 = DAYS_1960 * MILLIS_DAY;
/// The first and the last day of the calendar Stata's dates cover, years 100 to 9999, in days
/// since 1970.
const FIRST_DAY: i64 = -683_003;
const LAST_DAY: i64 = 2_932_896;
/// The first and the last year of that calendar.
const FIRST_YEAR: i64 = 100;
const LAST_YEAR: i64 = 9_999;
/// The bits of the smallest float and the smallest double that are missing values, 2^127 and
/// 2^1023, which are also the bits of `.` in each. Every positive number from them upwards is
/// a missing value.
const MISSING_FLOAT: u32 = 0x7F00_0000;
const MISSING_DOUBLE: u64 = 0x7FE0_0000_0000_0000;
/// The double that the versions up to 105 may hold for a missing value, 2^333.
const OLD_MISSING_DOUBLE: u64 = 0x54C0_0000_0000_0000;
/// The largest long that is a value from version 113: the 27 above it are `.` and `.a` to
/// `.z`.
const LONG_MAX: i64 = 2_147_483_620;

/// The days, since 1970, at whose end a leap second was added: the 27 from 1972 to 2016. A
/// time in `%tC` counts them, and one in `%tc` does not.
const LEAP_DAYS: [i64; 27] = [
    911, 1_095, 1_460, 1_825, 2_190, 2_556, 2_921, 3_286, 3_651, 4_198, 4_563, 4_928, 5_659, 6_573,
    7_304, 7_669, 8_216, 8_581, 8_946, 9_495, 10_042, 10_591, 13_148, 14_244, 15_521, 16_616,
    17_166,
];

/// How the bytes of a text are read, where the caller names the file's encoding: the text, or
/// `None` where the bytes are not of the encoding.
pub type Decode<'a> = &'a dyn Fn(&[u8]) -> Option<String>;

/// The part of a file a text stands in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// The label of the data.
    DataLabel,
    /// The name of the variable at this position, from 0.
    Name(usize),
    /// The display format of a variable.
    Format(String),
    /// The label of a variable.
    Label(String),
    /// A label of the set of value labels of this name.
    ValueLabel(String),
    /// The value of a variable in a row, from 0.
    Value { column: String, row: usize },
}

/// Why a file is not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DtaError {
    /// The first bytes are not those of a Stata file of any version.
    NotStata,
    /// A Stata file of a version that is none of [`VERSIONS`].
    Version(u32),
    /// The file ends inside the part named.
    Cut(&'static str),
    /// A part of the file is not as its version lays it out, in words.
    Damaged(String),
    /// A text whose bytes are not of the encoding the file is read in.
    Text(Place),
    /// A variable has a storage type the version does not have.
    Type { column: String, code: u16 },
    /// Two variables have one name.
    RepeatedName(String),
}

/// What the reading of one variable met.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Met {
    /// The letters of the missing values `.a` to `.z` among its values, each once and in
    /// their order.
    pub letters: Vec<char>,
    /// The values that are `.a` to `.z`, read as `NA`.
    pub extended: usize,
    /// The values outside the range Stata gives the variable's type, read as `NA`.
    pub outside: usize,
    /// The dates, times or periods outside the calendar of the years 100 to 9999, which Stata
    /// shows as missing. Each is read as the day, the time or the period it counts, as `save`
    /// writes one.
    pub out_of_calendar: usize,
    /// The dates and times beyond what a Date or a DateTime holds, read as `NA`.
    pub beyond: usize,
    /// The dates, times or periods that are not whole numbers, read as the day, millisecond
    /// or period they lie in.
    pub not_whole: usize,
    /// The variable counts time with leap seconds, by its format `%tC`.
    pub leap_seconds: bool,
    /// The variable counts weeks, half-years or days of a business calendar, by the letters
    /// of its format given here (`tw`, `th` or `tb`), and is kept as the count.
    pub count_kept: Option<&'static str>,
    /// The set of value labels the variable names, where the file does not hold it.
    pub labels_absent: Option<String>,
    /// The variable has value labels and is read as text, dates, times or periods, which
    /// hold none.
    pub labels_dropped: bool,
    /// The long texts that are marked as binary and are not text, read as `NA`.
    pub binary: usize,
}

/// What the reading of a file met.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    /// The version of the format.
    pub version: u16,
    /// The label of the data, or the empty text.
    pub label: String,
    /// The characteristics the file holds, which are where Stata keeps its notes. None is
    /// read.
    pub characteristics: usize,
    /// A file of version 119 refers to its long texts as version 118 does, as R's `haven`
    /// writes one.
    pub long_text_as_118: bool,
    /// One entry for each variable, in the file's order.
    pub met: Vec<Met>,
}

/// A file read.
#[derive(Debug, Clone)]
pub struct Read {
    pub table: Table,
    pub facts: Facts,
}

// ----- the sizes of each version -----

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
    /// The bytes of the number of rows in the fixed header.
    fn rows_field(self) -> usize {
        if self.version == 102 { 2 } else { 4 }
    }
    /// The bytes of the label of the data in the fixed header.
    fn data_label_field(self) -> usize {
        if self.version < 108 { 32 } else { 81 }
    }
    /// The bytes of the time stamp in the fixed header.
    fn time_stamp_field(self) -> usize {
        if self.version < 105 { 0 } else { 18 }
    }
    /// The bytes of a name, of a variable or of a set of value labels.
    fn name_field(self) -> usize {
        match self.version {
            ..110 => 9,
            110..118 => 33,
            _ => 129,
        }
    }
    fn format_field(self) -> usize {
        match self.version {
            ..105 => 7,
            105..114 => 12,
            114..118 => 49,
            _ => 57,
        }
    }
    fn label_field(self) -> usize {
        match self.version {
            ..108 => 32,
            108..118 => 81,
            _ => 321,
        }
    }
    /// The bytes of the length of a characteristic in the fixed layout, or none where the
    /// version has no characteristics.
    fn characteristic_length(self) -> usize {
        match self.version {
            ..105 => 0,
            105..110 => 2,
            _ => 4,
        }
    }
    /// The types are letters, before version 111.
    fn letter_types(self) -> bool {
        self.version < 111
    }
    /// One missing value for each type, the largest number it holds, before version 113.
    fn one_missing(self) -> bool {
        self.version < 113
    }
    /// A set of value labels is a list of codes and texts of eight bytes, before version 108.
    fn short_value_labels(self) -> bool {
        self.version < 108
    }
}

/// How a variable is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Storage {
    Byte,
    Int,
    Long,
    Float,
    Double,
    /// A text of so many bytes.
    Str(usize),
    /// A text of any length, kept after the data (from version 117).
    StrL,
}

impl Storage {
    fn of(code: u16, layout: Layout) -> Option<Storage> {
        if layout.tagged() {
            return match code {
                65_530 => Some(Storage::Byte),
                65_529 => Some(Storage::Int),
                65_528 => Some(Storage::Long),
                65_527 => Some(Storage::Float),
                65_526 => Some(Storage::Double),
                32_768 => Some(Storage::StrL),
                1..=2_045 => Some(Storage::Str(usize::from(code))),
                _ => None,
            };
        }
        if layout.letter_types() {
            return match code {
                0x62 => Some(Storage::Byte),
                0x69 => Some(Storage::Int),
                0x6C => Some(Storage::Long),
                0x66 => Some(Storage::Float),
                0x64 => Some(Storage::Double),
                128..=255 => Some(Storage::Str(usize::from(code) - 127)),
                _ => None,
            };
        }
        match code {
            251 => Some(Storage::Byte),
            252 => Some(Storage::Int),
            253 => Some(Storage::Long),
            254 => Some(Storage::Float),
            255 => Some(Storage::Double),
            1..=244 => Some(Storage::Str(usize::from(code))),
            _ => None,
        }
    }

    fn width(self) -> usize {
        match self {
            Storage::Byte => 1,
            Storage::Int => 2,
            Storage::Long | Storage::Float => 4,
            Storage::Double | Storage::StrL => 8,
            Storage::Str(width) => width,
        }
    }

    fn text(self) -> bool {
        matches!(self, Storage::Str(_) | Storage::StrL)
    }
}

/// What a variable is read as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Int,
    Float,
    Str,
    Date,
    /// A time, counted with leap seconds or without.
    DateTime {
        leap: bool,
    },
    Period(Frequency),
}

impl Kind {
    fn column_type(self) -> ColumnType {
        match self {
            Kind::Int => ColumnType::Int,
            Kind::Float => ColumnType::Float,
            Kind::Str => ColumnType::Str,
            Kind::Date => ColumnType::Date,
            Kind::DateTime { .. } => ColumnType::DateTime,
            Kind::Period(frequency) => ColumnType::Opaque(Opaque::Period(frequency)),
        }
    }
}

/// The letters of a display format of dates and times that say what it counts: `td` of
/// `%tdDD/NN/CCYY`, `tc` of `%-tc`. The oldest versions write `%d` for `%td`.
fn time_letters(format: &str) -> Option<&'static str> {
    let rest = format.strip_prefix('%')?;
    let rest = rest.strip_prefix('-').unwrap_or(rest);
    if rest.starts_with('d') {
        return Some("td");
    }
    ["td", "tc", "tC", "ty", "tq", "tm", "tw", "th", "tb"]
        .into_iter()
        .find(|letters| rest.starts_with(letters))
}

/// What a variable of this storage and display format is read as, and the letters of a
/// format that counts what no type of Zeff does.
fn kind_of(storage: Storage, format: &str) -> (Kind, Option<&'static str>) {
    if storage.text() {
        return (Kind::Str, None);
    }
    let plain = match storage {
        Storage::Float | Storage::Double => Kind::Float,
        _ => Kind::Int,
    };
    match time_letters(format) {
        Some("td") => (Kind::Date, None),
        Some("tc") => (Kind::DateTime { leap: false }, None),
        Some("tC") => (Kind::DateTime { leap: true }, None),
        Some("ty") => (Kind::Period(Frequency::Year), None),
        Some("tq") => (Kind::Period(Frequency::Quarter), None),
        Some("tm") => (Kind::Period(Frequency::Month), None),
        Some(kept) => (plain, Some(kept)),
        None => (plain, None),
    }
}

// ----- text -----

/// A byte of Windows-1252 as its character. The five bytes the page leaves without a
/// character (0x81, 0x8D, 0x8F, 0x90 and 0x9D) are read as the control characters of the
/// same numbers, as the WHATWG's table of the encoding reads them.
pub fn from_windows_1252(byte: u8) -> char {
    match byte {
        0x80..=0x9F => match HIGH_1252[usize::from(byte - 0x80)] {
            0 => char::from(byte),
            code => char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER),
        },
        _ => char::from(byte),
    }
}

/// How the text of a file is read.
#[derive(Clone, Copy)]
struct Text<'a> {
    utf8: bool,
    decode: Option<Decode<'a>>,
}

impl Text<'_> {
    fn read(&self, bytes: &[u8]) -> Option<String> {
        match self.decode {
            Some(decode) => decode(bytes),
            None if self.utf8 => std::str::from_utf8(bytes).ok().map(str::to_owned),
            None => Some(bytes.iter().map(|&b| from_windows_1252(b)).collect()),
        }
    }

    /// The text of a field, which ends at its first zero byte or fills the field.
    fn field(&self, field: &[u8], place: impl FnOnce() -> Place) -> Result<String, DtaError> {
        self.read(until_nul(field))
            .ok_or_else(|| DtaError::Text(place()))
    }
}

fn until_nul(field: &[u8]) -> &[u8] {
    let end = field.iter().position(|&b| b == 0).unwrap_or(field.len());
    &field[..end]
}

// ----- bytes -----

struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
    /// The most significant byte of a number comes first.
    big: bool,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize, what: &'static str) -> Result<&'a [u8], DtaError> {
        let end = self
            .at
            .checked_add(n)
            .filter(|&end| end <= self.bytes.len())
            .ok_or(DtaError::Cut(what))?;
        let part = &self.bytes[self.at..end];
        self.at = end;
        Ok(part)
    }

    /// `count` fields of `size` bytes each.
    fn fields(
        &mut self,
        count: usize,
        size: usize,
        what: &'static str,
    ) -> Result<&'a [u8], DtaError> {
        let n = count.checked_mul(size).ok_or(DtaError::Cut(what))?;
        self.take(n, what)
    }

    /// A whole number of `width` bytes, at most eight, without a sign.
    fn uint(&mut self, width: usize, what: &'static str) -> Result<u64, DtaError> {
        Ok(unsigned(self.take(width, what)?, self.big))
    }

    fn size(&mut self, width: usize, what: &'static str) -> Result<usize, DtaError> {
        usize::try_from(self.uint(width, what)?).map_err(|_| DtaError::Cut(what))
    }

    /// The next bytes are this tag of the layout of named sections.
    fn tag(&mut self, tag: &'static str) -> Result<(), DtaError> {
        if self.bytes[self.at..].starts_with(tag.as_bytes()) {
            self.at += tag.len();
            return Ok(());
        }
        if self.bytes.len() - self.at < tag.len() {
            return Err(DtaError::Cut(tag));
        }
        Err(DtaError::Damaged(format!(
            "the section `{tag}` is not at byte {}, where the sections before it end",
            self.at
        )))
    }

    fn at_tag(&self, tag: &str) -> bool {
        self.bytes[self.at..].starts_with(tag.as_bytes())
    }

    fn left(&self) -> usize {
        self.bytes.len() - self.at
    }
}

/// A whole number without a sign from at most eight bytes.
fn unsigned(bytes: &[u8], big: bool) -> u64 {
    let mut value = 0u64;
    if big {
        for &b in bytes {
            value = (value << 8) | u64::from(b);
        }
    } else {
        for &b in bytes.iter().rev() {
            value = (value << 8) | u64::from(b);
        }
    }
    value
}

fn signed_16(bytes: &[u8], big: bool) -> i64 {
    i64::from(unsigned(bytes, big) as u16 as i16)
}

fn signed_32(bytes: &[u8], big: bool) -> i64 {
    i64::from(unsigned(bytes, big) as u32 as i32)
}

// ----- the description of a file -----

struct Variable {
    name: String,
    storage: Storage,
    format: String,
    /// The name of its set of value labels, or the empty text.
    label_set: String,
    label: String,
}

/// A file up to its data.
struct Described {
    layout: Layout,
    big: bool,
    label: String,
    rows: usize,
    variables: Vec<Variable>,
    characteristics: usize,
    /// Where the data begin.
    data_at: usize,
}

/// Whether the first bytes are those of a Stata file of the fixed layout: the version, the
/// order of the bytes as 1 or 2, and a 1. No text begins so. The oldest version may hold a 0
/// for the order of the bytes.
pub fn begins_fixed(bytes: &[u8]) -> bool {
    bytes.len() >= 4
        && (102..=115).contains(&bytes[0])
        && (matches!(bytes[1], 1 | 2) || (bytes[0] == 102 && bytes[1] == 0))
        && bytes[2] == 1
}

/// Whether the first bytes are those of a Stata file of the layout of named sections.
pub fn begins_tagged(bytes: &[u8]) -> bool {
    bytes.starts_with(b"<stata_dta>")
}

/// The version a file says it is, whether or not it is one that is read, or `None` where the
/// first bytes are not those of a Stata file.
pub fn version_of(bytes: &[u8]) -> Option<u32> {
    if begins_tagged(bytes) {
        let digits = bytes
            .strip_prefix(b"<stata_dta><header><release>")?
            .get(..3)?;
        return std::str::from_utf8(digits).ok()?.parse().ok();
    }
    begins_fixed(bytes).then(|| u32::from(bytes[0]))
}

fn describe(bytes: &[u8], decode: Option<Decode<'_>>) -> Result<Described, DtaError> {
    let version = version_of(bytes).ok_or(DtaError::NotStata)?;
    let version = u16::try_from(version)
        .ok()
        .filter(|v| VERSIONS.contains(v))
        .ok_or(DtaError::Version(version))?;
    let layout = Layout { version };
    let text = Text {
        utf8: layout.utf8(),
        decode,
    };
    if layout.tagged() {
        describe_tagged(bytes, layout, text)
    } else {
        describe_fixed(bytes, layout, text)
    }
}

/// The variables from the lists of a file, each list `count` fields long.
fn variables(
    layout: Layout,
    text: Text<'_>,
    types: &[u16],
    names: &[u8],
    formats: &[u8],
    label_sets: &[u8],
    labels: &[u8],
) -> Result<Vec<Variable>, DtaError> {
    let name_field = layout.name_field();
    let mut variables: Vec<Variable> = Vec::with_capacity(types.len());
    for (at, &code) in types.iter().enumerate() {
        let name = text.field(&names[at * name_field..][..name_field], || Place::Name(at))?;
        if name.is_empty() {
            return Err(DtaError::Damaged(format!(
                "variable {} has no name",
                at + 1
            )));
        }
        let storage = Storage::of(code, layout).ok_or_else(|| DtaError::Type {
            column: name.clone(),
            code,
        })?;
        let format = text.field(
            &formats[at * layout.format_field()..][..layout.format_field()],
            || Place::Format(name.clone()),
        )?;
        let label_set = text.field(&label_sets[at * name_field..][..name_field], || {
            Place::ValueLabel(name.clone())
        })?;
        let label = text.field(
            &labels[at * layout.label_field()..][..layout.label_field()],
            || Place::Label(name.clone()),
        )?;
        if variables.iter().any(|v| v.name == name) {
            return Err(DtaError::RepeatedName(name));
        }
        variables.push(Variable {
            name,
            storage,
            format,
            label_set,
            label,
        });
    }
    Ok(variables)
}

fn describe_fixed(bytes: &[u8], layout: Layout, text: Text<'_>) -> Result<Described, DtaError> {
    let mut c = Cursor {
        bytes,
        at: 0,
        big: bytes[1] == 1,
    };
    c.take(4, "the header")?;
    let count = c.size(2, "the header")?;
    let rows = c.size(layout.rows_field(), "the header")?;
    let label = text.field(c.take(layout.data_label_field(), "the header")?, || {
        Place::DataLabel
    })?;
    c.take(layout.time_stamp_field(), "the header")?;
    let types: Vec<u16> = c
        .fields(count, 1, "the types of the variables")?
        .iter()
        .map(|&b| u16::from(b))
        .collect();
    let names = c.fields(count, layout.name_field(), "the names of the variables")?;
    c.fields(count + 1, 2, "the order of the rows")?;
    let formats = c.fields(count, layout.format_field(), "the display formats")?;
    let label_sets = c.fields(count, layout.name_field(), "the names of the value labels")?;
    let labels = c.fields(count, layout.label_field(), "the labels of the variables")?;
    let variables = variables(layout, text, &types, names, formats, label_sets, labels)?;
    // The characteristics: each a kind of one byte and a length, and the last of kind 0.
    let mut characteristics = 0;
    let width = layout.characteristic_length();
    if width > 0 {
        loop {
            let kind = c.uint(1, "the characteristics")?;
            let length = c.size(width, "the characteristics")?;
            if kind == 0 {
                break;
            }
            c.take(length, "the characteristics")?;
            characteristics += 1;
        }
    }
    Ok(Described {
        layout,
        big: c.big,
        label,
        rows,
        variables,
        characteristics,
        data_at: c.at,
    })
}

fn describe_tagged(bytes: &[u8], layout: Layout, text: Text<'_>) -> Result<Described, DtaError> {
    let mut c = Cursor {
        bytes,
        at: 0,
        big: false,
    };
    c.tag("<stata_dta>")?;
    c.tag("<header>")?;
    c.tag("<release>")?;
    c.take(3, "the header")?;
    c.tag("</release>")?;
    c.tag("<byteorder>")?;
    c.big = match c.take(3, "the header")? {
        b"MSF" => true,
        b"LSF" => false,
        other => {
            return Err(DtaError::Damaged(format!(
                "the order of the bytes is given as `{}`, which is neither `LSF` nor `MSF`",
                String::from_utf8_lossy(other)
            )));
        }
    };
    c.tag("</byteorder>")?;
    c.tag("<K>")?;
    let count = c.size(if layout.version == 119 { 4 } else { 2 }, "the header")?;
    c.tag("</K>")?;
    c.tag("<N>")?;
    let rows = c.size(if layout.version == 117 { 4 } else { 8 }, "the header")?;
    c.tag("</N>")?;
    c.tag("<label>")?;
    let length = c.size(if layout.version == 117 { 1 } else { 2 }, "the header")?;
    let label = text
        .read(c.take(length, "the header")?)
        .ok_or(DtaError::Text(Place::DataLabel))?;
    c.tag("</label>")?;
    c.tag("<timestamp>")?;
    let length = c.size(1, "the header")?;
    c.take(length, "the header")?;
    c.tag("</timestamp>")?;
    c.tag("</header>")?;
    c.tag("<map>")?;
    c.fields(14, 8, "the map of the sections")?;
    c.tag("</map>")?;
    c.tag("<variable_types>")?;
    let big = c.big;
    let types: Vec<u16> = c
        .fields(count, 2, "the types of the variables")?
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| unsigned(pair, big) as u16)
        .collect();
    c.tag("</variable_types>")?;
    c.tag("<varnames>")?;
    let names = c.fields(count, layout.name_field(), "the names of the variables")?;
    c.tag("</varnames>")?;
    c.tag("<sortlist>")?;
    let entry = if layout.version == 119 { 4 } else { 2 };
    let entries = count.checked_add(1).ok_or(DtaError::Cut("the header"))?;
    c.fields(entries, entry, "the order of the rows")?;
    c.tag("</sortlist>")?;
    c.tag("<formats>")?;
    let formats = c.fields(count, layout.format_field(), "the display formats")?;
    c.tag("</formats>")?;
    c.tag("<value_label_names>")?;
    let label_sets = c.fields(count, layout.name_field(), "the names of the value labels")?;
    c.tag("</value_label_names>")?;
    c.tag("<variable_labels>")?;
    let labels = c.fields(count, layout.label_field(), "the labels of the variables")?;
    c.tag("</variable_labels>")?;
    let variables = variables(layout, text, &types, names, formats, label_sets, labels)?;
    c.tag("<characteristics>")?;
    let mut characteristics = 0;
    while c.at_tag("<ch>") {
        c.tag("<ch>")?;
        let length = c.size(4, "the characteristics")?;
        c.take(length, "the characteristics")?;
        c.tag("</ch>")?;
        characteristics += 1;
    }
    c.tag("</characteristics>")?;
    c.tag("<data>")?;
    Ok(Described {
        layout,
        big: c.big,
        label,
        rows,
        variables,
        characteristics,
        data_at: c.at,
    })
}

/// The columns of a file, by name and type, without reading its data.
pub fn schema(
    bytes: &[u8],
    decode: Option<Decode<'_>>,
) -> Result<Vec<(String, ColumnType)>, DtaError> {
    let described = describe(bytes, decode)?;
    Ok(described
        .variables
        .into_iter()
        .map(|v| {
            let (kind, _) = kind_of(v.storage, &v.format);
            (v.name, kind.column_type())
        })
        .collect())
}

// ----- values -----

/// A number of a file.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Cell {
    Whole(i64),
    Real(f64),
    /// A missing value: 0 for `.`, and 1 to 26 for `.a` to `.z`.
    Missing(u8),
    /// A number outside the range the type has in Stata.
    Outside,
}

/// A whole number of a type whose values run from `least` to `most`, and whose largest number
/// is `top`.
fn whole(value: i64, least: i64, most: i64, top: i64, layout: Layout) -> Cell {
    if layout.one_missing() {
        return if value == top {
            Cell::Missing(0)
        } else {
            Cell::Whole(value)
        };
    }
    if value > most {
        Cell::Missing((value - most - 1) as u8)
    } else if value < least {
        Cell::Outside
    } else {
        Cell::Whole(value)
    }
}

fn float(bits: u32, layout: Layout) -> Cell {
    let size = bits & 0x7FFF_FFFF;
    if size < MISSING_FLOAT {
        return Cell::Real(f64::from(f32::from_bits(bits)));
    }
    if bits != size {
        return Cell::Outside;
    }
    let above = bits - MISSING_FLOAT;
    let letter = above >> 11;
    if layout.one_missing() || above & 0x7FF != 0 || letter > 26 {
        Cell::Missing(0)
    } else {
        Cell::Missing(letter as u8)
    }
}

fn double(bits: u64, layout: Layout) -> Cell {
    if bits >> 63 == 1 {
        let value = f64::from_bits(bits);
        return if value.is_finite() {
            Cell::Real(value)
        } else {
            Cell::Outside
        };
    }
    if bits < MISSING_DOUBLE {
        return if layout.version <= 105 && bits == OLD_MISSING_DOUBLE {
            Cell::Missing(0)
        } else {
            Cell::Real(f64::from_bits(bits))
        };
    }
    let above = bits - MISSING_DOUBLE;
    let letter = above >> 40;
    if layout.one_missing() || above & 0xFF_FFFF_FFFF != 0 || letter > 26 {
        Cell::Missing(0)
    } else {
        Cell::Missing(letter as u8)
    }
}

fn cell(field: &[u8], storage: Storage, big: bool, layout: Layout) -> Cell {
    match storage {
        Storage::Byte => whole(i64::from(field[0] as i8), -127, 100, 127, layout),
        Storage::Int => whole(signed_16(field, big), -32_767, 32_740, 32_767, layout),
        Storage::Long => whole(
            signed_32(field, big),
            -2_147_483_647,
            LONG_MAX,
            2_147_483_647,
            layout,
        ),
        Storage::Float => float(unsigned(field, big) as u32, layout),
        _ => double(unsigned(field, big), layout),
    }
}

/// A time counted with leap seconds, in milliseconds from 1960, as the time counted without
/// them. A time inside a leap second is read as the midnight that follows it.
fn without_leap_seconds(millis: i64) -> i64 {
    let mut seconds = 0i64;
    for (before, day) in LEAP_DAYS.iter().enumerate() {
        let midnight = (day + 1 + DAYS_1960) * MILLIS_DAY;
        let begins = midnight + 1_000 * before as i64;
        if millis >= begins + 1_000 {
            seconds = before as i64 + 1;
        } else if millis >= begins {
            return midnight;
        } else {
            break;
        }
    }
    millis.saturating_sub(1_000 * seconds)
}

/// The first and the last count of a period in Stata's calendar, counted as Stata counts it,
/// and what is taken from Stata's count to give the count from 1970.
fn period_range(frequency: Frequency) -> (i64, i64, i64) {
    match frequency {
        Frequency::Quarter => ((FIRST_YEAR - 1960) * 4, (LAST_YEAR - 1960) * 4 + 3, 40),
        Frequency::Month => ((FIRST_YEAR - 1960) * 12, (LAST_YEAR - 1960) * 12 + 11, 120),
        _ => (FIRST_YEAR, LAST_YEAR, 1970),
    }
}

/// The code of a value label as the frame writes it: the number, or `.` and `.a` to `.z`
/// from version 113, where the 27 largest longs are the missing values.
fn label_code(value: i64, layout: Layout) -> String {
    if layout.one_missing() || value <= LONG_MAX {
        return value.to_string();
    }
    match value - LONG_MAX - 1 {
        0 => ".".to_owned(),
        letter => format!(".{}", char::from(b'a' + letter as u8 - 1)),
    }
}

/// The sets of value labels a file holds, by name: each the codes and their texts.
type LabelSets = HashMap<String, Vec<(i64, String)>>;

/// One set of value labels as the versions from 108 write it: the number of labels, the
/// length of the texts, where each text begins, the codes, and the texts.
fn label_table(
    table: &[u8],
    big: bool,
    text: Text<'_>,
    name: &str,
) -> Result<Vec<(i64, String)>, DtaError> {
    let damaged = || {
        DtaError::Damaged(format!(
            "the value labels `{name}` are not laid out as a set of value labels is"
        ))
    };
    if table.len() < 8 {
        return Err(damaged());
    }
    let n = unsigned(&table[..4], big) as usize;
    let length = unsigned(&table[4..8], big) as usize;
    let lists = n.checked_mul(8).ok_or_else(damaged)?;
    let texts_at = lists.checked_add(8).ok_or_else(damaged)?;
    if texts_at.checked_add(length) != Some(table.len()) {
        return Err(damaged());
    }
    let texts = &table[texts_at..];
    let mut labels: Vec<(i64, String)> = Vec::with_capacity(n);
    for at in 0..n {
        let offset = unsigned(&table[8 + 4 * at..][..4], big) as usize;
        let value = signed_32(&table[8 + 4 * n + 4 * at..][..4], big);
        let label = texts.get(offset..).ok_or_else(damaged)?;
        let label = text.field(label, || Place::ValueLabel(name.to_owned()))?;
        if labels.iter().all(|(v, _)| *v != value) {
            labels.push((value, label));
        }
    }
    labels.sort_by_key(|(value, _)| *value);
    Ok(labels)
}

/// The sets of value labels of the fixed layout, which follow the data to the end of the file.
fn label_sets_fixed(
    c: &mut Cursor<'_>,
    layout: Layout,
    text: Text<'_>,
) -> Result<LabelSets, DtaError> {
    const WHAT: &str = "the value labels";
    let mut sets = LabelSets::new();
    let name_field = layout.name_field();
    while c.left() > 0 {
        if layout.short_value_labels() {
            // The number of labels, the name, a byte of nothing, the codes, and the texts in
            // eight bytes each.
            let n = c.size(2, WHAT)?;
            let name = c.take(name_field, WHAT)?;
            let name = text.field(name, || Place::ValueLabel(String::new()))?;
            c.take(1, WHAT)?;
            let codes = c.fields(n, 2, WHAT)?;
            let texts = c.fields(n, 8, WHAT)?;
            let mut labels: Vec<(i64, String)> = Vec::with_capacity(n);
            for at in 0..n {
                let value = signed_16(&codes[2 * at..][..2], c.big);
                let label =
                    text.field(&texts[8 * at..][..8], || Place::ValueLabel(name.clone()))?;
                if labels.iter().all(|(v, _)| *v != value) {
                    labels.push((value, label));
                }
            }
            labels.sort_by_key(|(value, _)| *value);
            sets.entry(name).or_insert(labels);
        } else {
            let length = c.size(4, WHAT)?;
            let name = c.take(name_field, WHAT)?;
            let name = text.field(name, || Place::ValueLabel(String::new()))?;
            c.take(3, WHAT)?;
            let labels = label_table(c.take(length, WHAT)?, c.big, text, &name)?;
            sets.entry(name).or_insert(labels);
        }
    }
    Ok(sets)
}

/// The sets of value labels of the layout of named sections.
fn label_sets_tagged(
    c: &mut Cursor<'_>,
    layout: Layout,
    text: Text<'_>,
) -> Result<LabelSets, DtaError> {
    const WHAT: &str = "the value labels";
    let mut sets = LabelSets::new();
    c.tag("<value_labels>")?;
    while c.at_tag("<lbl>") {
        c.tag("<lbl>")?;
        let length = c.size(4, WHAT)?;
        let name = c.take(layout.name_field(), WHAT)?;
        let name = text.field(name, || Place::ValueLabel(String::new()))?;
        c.take(3, WHAT)?;
        let labels = label_table(c.take(length, WHAT)?, c.big, text, &name)?;
        c.tag("</lbl>")?;
        sets.entry(name).or_insert(labels);
    }
    c.tag("</value_labels>")?;
    c.tag("</stata_dta>")?;
    Ok(sets)
}

/// The long texts of a file, each by the variable and the row it was first written for, with
/// whether it is marked as binary.
type LongTexts<'a> = HashMap<(u64, u64), (bool, &'a [u8])>;

fn long_texts<'a>(c: &mut Cursor<'a>, layout: Layout) -> Result<LongTexts<'a>, DtaError> {
    const WHAT: &str = "the long texts";
    let mut texts = LongTexts::new();
    c.tag("<strls>")?;
    while c.at_tag("GSO") {
        c.take(3, WHAT)?;
        let variable = c.uint(4, WHAT)?;
        let row = c.uint(if layout.version == 117 { 4 } else { 8 }, WHAT)?;
        let kind = c.uint(1, WHAT)?;
        let length = c.size(4, WHAT)?;
        let content = c.take(length, WHAT)?;
        texts.insert((variable, row), (kind == 129, content));
    }
    c.tag("</strls>")?;
    Ok(texts)
}

/// The variable and the row a field of the data refers to for its long text. Version 117
/// writes four bytes for each, version 118 two and six, and version 119 three and five.
fn reference(field: &[u8], big: bool, first: usize) -> (u64, u64) {
    (
        unsigned(&field[..first], big),
        unsigned(&field[first..], big),
    )
}

/// A file as a table, with what the reading met. `decode` reads the file's text where the
/// caller names its encoding. Without it a file before version 118 is read as Windows-1252
/// and a later one as UTF-8.
pub fn read(bytes: &[u8], decode: Option<Decode<'_>>) -> Result<Read, DtaError> {
    let described = describe(bytes, decode)?;
    let layout = described.layout;
    let big = described.big;
    let rows = described.rows;
    let text = Text {
        utf8: layout.utf8(),
        decode,
    };
    let record: usize = described.variables.iter().map(|v| v.storage.width()).sum();
    let mut c = Cursor {
        bytes,
        at: described.data_at,
        big,
    };
    let data = c.fields(rows, record, "the data")?;
    let (label_sets, texts) = if layout.tagged() {
        c.tag("</data>")?;
        let texts = long_texts(&mut c, layout)?;
        (label_sets_tagged(&mut c, layout, text)?, texts)
    } else {
        (label_sets_fixed(&mut c, layout, text)?, LongTexts::new())
    };

    // How a reference to a long text is split. A file of version 119 whose references find
    // no text as that version splits them, and find every one as version 118 does, is read
    // as version 118.
    let long: Vec<usize> = {
        let mut at = 0;
        let mut offsets = Vec::new();
        for v in &described.variables {
            if v.storage == Storage::StrL {
                offsets.push(at);
            }
            at += v.storage.width();
        }
        offsets
    };
    let all_found = |first: usize| {
        (0..rows).all(|row| {
            long.iter().all(|&at| {
                let key = reference(&data[row * record + at..][..8], big, first);
                key == (0, 0) || texts.contains_key(&key)
            })
        })
    };
    let (first, long_text_as_118) = match layout.version {
        117 => (4, false),
        118 => (2, false),
        _ if all_found(3) || !all_found(2) => (3, false),
        _ => (2, true),
    };

    let mut columns: Vec<(String, Column)> = Vec::with_capacity(described.variables.len());
    let mut met: Vec<Met> = Vec::with_capacity(described.variables.len());
    let mut at = 0usize;
    for v in &described.variables {
        let width = v.storage.width();
        let field = |row: usize| &data[row * record + at..][..width];
        let (kind, count_kept) = kind_of(v.storage, &v.format);
        let mut m = Met {
            count_kept,
            leap_seconds: kind == (Kind::DateTime { leap: true }),
            ..Met::default()
        };
        let mut letters = [false; 27];
        // A number of the variable, or `None` for a missing value, which is counted.
        let mut number = |row: usize, m: &mut Met| -> Option<Cell> {
            match cell(field(row), v.storage, big, layout) {
                Cell::Missing(0) => None,
                Cell::Missing(letter) => {
                    letters[usize::from(letter)] = true;
                    m.extended += 1;
                    None
                }
                Cell::Outside => {
                    m.outside += 1;
                    None
                }
                value => Some(value),
            }
        };
        // A whole count of time: the number, or the whole number it lies above.
        let whole_count = |value: Cell, m: &mut Met| -> Option<i64> {
            match value {
                Cell::Whole(value) => Some(value),
                Cell::Real(value) => {
                    let floor = value.floor();
                    if floor != value {
                        m.not_whole += 1;
                    }
                    if floor.abs() < 9.0e18 {
                        Some(floor as i64)
                    } else {
                        m.beyond += 1;
                        None
                    }
                }
                _ => None,
            }
        };
        let column = match kind {
            Kind::Int => {
                let mut values = Vec::with_capacity(rows);
                let mut missing = Vec::new();
                for row in 0..rows {
                    match number(row, &mut m) {
                        Some(Cell::Whole(value)) => values.push(value),
                        _ => {
                            values.push(0);
                            missing.push(row);
                        }
                    }
                }
                let mut rows_missing = Missing::new();
                rows_missing.append(rows, &missing);
                Column::ints_from_parts(values, rows_missing)
            }
            Kind::Float => {
                let mut values = Vec::with_capacity(rows);
                let mut missing = Vec::new();
                for row in 0..rows {
                    match number(row, &mut m) {
                        Some(Cell::Real(value)) => values.push(value),
                        _ => {
                            values.push(0.0);
                            missing.push(row);
                        }
                    }
                }
                let mut rows_missing = Missing::new();
                rows_missing.append(rows, &missing);
                Column::floats_from_parts(values, rows_missing).0
            }
            Kind::Date => Column::dates((0..rows).map(|row| {
                let value = number(row, &mut m)?;
                let day = whole_count(value, &mut m)?
                    .checked_sub(DAYS_1960)
                    .and_then(|day| i32::try_from(day).ok());
                match day {
                    Some(day) => {
                        if !(FIRST_DAY..=LAST_DAY).contains(&i64::from(day)) {
                            m.out_of_calendar += 1;
                        }
                        Some(day)
                    }
                    None => {
                        m.beyond += 1;
                        None
                    }
                }
            })),
            Kind::DateTime { leap } => Column::datetimes((0..rows).map(|row| {
                let value = number(row, &mut m)?;
                let millis = whole_count(value, &mut m)?;
                let millis = if leap {
                    without_leap_seconds(millis)
                } else {
                    millis
                };
                let from_1970 = millis.checked_sub(MILLIS_1960);
                match from_1970.and_then(|millis| millis.checked_mul(1_000)) {
                    Some(micros) => {
                        let calendar =
                            FIRST_DAY * MILLIS_DAY * 1_000..(LAST_DAY + 1) * MILLIS_DAY * 1_000;
                        if !calendar.contains(&micros) {
                            m.out_of_calendar += 1;
                        }
                        Some(micros)
                    }
                    None => {
                        m.beyond += 1;
                        None
                    }
                }
            })),
            Kind::Period(frequency) => {
                let (first, last, from_1970) = period_range(frequency);
                let counts: Vec<Option<i64>> = (0..rows)
                    .map(|row| {
                        let value = number(row, &mut m)?;
                        let count = whole_count(value, &mut m)?;
                        if !(first..=last).contains(&count) {
                            m.out_of_calendar += 1;
                        }
                        Some(count - from_1970)
                    })
                    .collect();
                Column::periods(frequency, counts)
            }
            Kind::Str => {
                let mut all = String::new();
                let mut offsets: Vec<i64> = Vec::with_capacity(rows + 1);
                let mut missing = Vec::new();
                offsets.push(0);
                for row in 0..rows {
                    let place = || Place::Value {
                        column: v.name.clone(),
                        row,
                    };
                    if v.storage == Storage::StrL {
                        let key = reference(field(row), big, first);
                        if key != (0, 0) {
                            let (binary, content) = texts.get(&key).ok_or_else(|| {
                                DtaError::Damaged(format!(
                                    "row {} of `{}` refers to a long text that the file does not hold",
                                    row + 1,
                                    v.name
                                ))
                            })?;
                            if *binary {
                                // Bytes of any kind: text where they are text without a
                                // zero byte, and nothing otherwise.
                                match text.read(content).filter(|s| !s.contains('\0')) {
                                    Some(value) => all.push_str(&value),
                                    None => {
                                        m.binary += 1;
                                        missing.push(row);
                                    }
                                }
                            } else {
                                all.push_str(&text.field(content, place)?);
                            }
                        }
                    } else {
                        all.push_str(&text.field(field(row), place)?);
                    }
                    offsets.push(all.len() as i64);
                }
                let mut rows_missing = Missing::new();
                rows_missing.append(rows, &missing);
                Column::strs_from_parts(all, offsets, rows_missing)
                    .unwrap_or_else(|| Column::missing(ColumnType::Str, rows))
            }
        };

        let mut column = column;
        if !v.label.is_empty() {
            column = column.with_entry(MetadataKey::Label, v.label.as_str());
        }
        if !v.format.is_empty() {
            column = column.with_entry(MetadataKey::Format, v.format.as_str());
        }
        if !v.label_set.is_empty() {
            match label_sets.get(&v.label_set) {
                None => m.labels_absent = Some(v.label_set.clone()),
                Some(_) if !matches!(kind, Kind::Int | Kind::Float) => m.labels_dropped = true,
                Some(labels) if labels.is_empty() => {}
                Some(labels) => {
                    let pairs: Vec<(String, &str)> = labels
                        .iter()
                        .map(|(value, label)| (label_code(*value, layout), label.as_str()))
                        .collect();
                    column =
                        column.with_entry(MetadataKey::ValueLabels, format_value_labels(&pairs));
                }
            }
        }
        m.letters = (1..27u8)
            .filter(|&letter| letters[usize::from(letter)])
            .map(|letter| char::from(b'a' + letter - 1))
            .collect();
        if !m.letters.is_empty() {
            let codes: Vec<String> = m
                .letters
                .iter()
                .map(|letter| format!(".{letter}"))
                .collect();
            column = column.with_entry(MetadataKey::MissingCodes, format_json_strings(&codes));
        }
        columns.push((v.name.clone(), column));
        met.push(m);
        at += width;
    }
    let table = Table::new(columns).map_err(|e| match e {
        TableError::DuplicateName(name) => DtaError::RepeatedName(name),
        other => DtaError::Damaged(other.to_string()),
    })?;
    Ok(Read {
        table,
        facts: Facts {
            version: layout.version,
            label: described.label.trim_end().to_owned(),
            characteristics: described.characteristics,
            long_text_as_118,
            met,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Value;

    fn at(version: u16) -> Layout {
        Layout { version }
    }

    #[test]
    fn a_whole_number_above_its_range_is_a_missing_value_with_its_letter() {
        // From version 113 the 27 largest numbers of a type are `.` and `.a` to `.z`.
        let byte = |value: i8| cell(&[value as u8], Storage::Byte, false, at(113));
        assert_eq!(byte(100), Cell::Whole(100));
        assert_eq!(byte(101), Cell::Missing(0));
        assert_eq!(byte(102), Cell::Missing(1));
        assert_eq!(byte(127), Cell::Missing(26));
        assert_eq!(byte(-127), Cell::Whole(-127));
        assert_eq!(byte(-128), Cell::Outside);
        let int = |value: i16| cell(&value.to_le_bytes(), Storage::Int, false, at(118));
        assert_eq!(int(32_740), Cell::Whole(32_740));
        assert_eq!(int(32_741), Cell::Missing(0));
        assert_eq!(int(32_767), Cell::Missing(26));
        assert_eq!(int(-32_768), Cell::Outside);
        let long = |value: i32| cell(&value.to_be_bytes(), Storage::Long, true, at(115));
        assert_eq!(long(2_147_483_620), Cell::Whole(2_147_483_620));
        assert_eq!(long(2_147_483_621), Cell::Missing(0));
        assert_eq!(long(2_147_483_622), Cell::Missing(1));
        assert_eq!(long(i32::MAX), Cell::Missing(26));
        assert_eq!(long(i32::MIN), Cell::Outside);
        assert_eq!(long(-7), Cell::Whole(-7));
    }

    #[test]
    fn before_version_113_the_largest_number_of_a_type_alone_is_missing() {
        let byte = |value: i8| cell(&[value as u8], Storage::Byte, false, at(111));
        assert_eq!(byte(126), Cell::Whole(126));
        assert_eq!(byte(127), Cell::Missing(0));
        assert_eq!(byte(101), Cell::Whole(101));
        assert_eq!(byte(-128), Cell::Whole(-128));
        let int = |value: i16| cell(&value.to_le_bytes(), Storage::Int, false, at(105));
        assert_eq!(int(32_766), Cell::Whole(32_766));
        assert_eq!(int(32_767), Cell::Missing(0));
        let long = |value: i32| cell(&value.to_le_bytes(), Storage::Long, false, at(102));
        assert_eq!(long(i32::MAX - 1), Cell::Whole(i64::from(i32::MAX) - 1));
        assert_eq!(long(i32::MAX), Cell::Missing(0));
    }

    #[test]
    fn a_number_from_two_to_the_1023_upwards_is_a_missing_value() {
        let double = |bits: u64, version: u16| double(bits, at(version));
        assert_eq!(double(MISSING_DOUBLE, 118), Cell::Missing(0));
        assert_eq!(double(MISSING_DOUBLE + (1 << 40), 118), Cell::Missing(1));
        assert_eq!(double(MISSING_DOUBLE + (26 << 40), 118), Cell::Missing(26));
        // A missing value Stata does not write is `.`: one between two letters, one above
        // `.z`, an infinity and a `NaN`.
        assert_eq!(double(MISSING_DOUBLE + 1, 118), Cell::Missing(0));
        assert_eq!(double(MISSING_DOUBLE + (27 << 40), 118), Cell::Missing(0));
        assert_eq!(double(f64::INFINITY.to_bits(), 118), Cell::Missing(0));
        assert_eq!(double(f64::NAN.to_bits(), 118), Cell::Missing(0));
        // The largest value is the double below 2^1023, and every negative number is a value.
        assert_eq!(
            double(MISSING_DOUBLE - 1, 118),
            Cell::Real(f64::from_bits(MISSING_DOUBLE - 1))
        );
        assert_eq!(double(f64::MIN.to_bits(), 118), Cell::Real(f64::MIN));
        assert_eq!(double((-0.0f64).to_bits(), 118), Cell::Real(-0.0));
        assert_eq!(double(f64::NEG_INFINITY.to_bits(), 118), Cell::Outside);
        // Before version 113 there are no letters.
        assert_eq!(double(MISSING_DOUBLE + (1 << 40), 111), Cell::Missing(0));
        // The versions up to 105 may hold 2^333 for a missing value.
        assert_eq!(f64::from_bits(OLD_MISSING_DOUBLE), 2f64.powi(333));
        assert_eq!(double(OLD_MISSING_DOUBLE, 105), Cell::Missing(0));
        assert_eq!(double(OLD_MISSING_DOUBLE, 108), Cell::Real(2f64.powi(333)));
    }

    #[test]
    fn a_float_from_two_to_the_127_upwards_is_a_missing_value() {
        let float = |bits: u32, version: u16| float(bits, at(version));
        assert_eq!(f32::from_bits(MISSING_FLOAT), 2f32.powi(127));
        assert_eq!(float(MISSING_FLOAT, 114), Cell::Missing(0));
        assert_eq!(float(MISSING_FLOAT + 0x800, 114), Cell::Missing(1));
        assert_eq!(float(MISSING_FLOAT + 26 * 0x800, 114), Cell::Missing(26));
        assert_eq!(float(MISSING_FLOAT + 27 * 0x800, 114), Cell::Missing(0));
        assert_eq!(float(MISSING_FLOAT + 1, 114), Cell::Missing(0));
        assert_eq!(float(f32::INFINITY.to_bits(), 114), Cell::Missing(0));
        assert_eq!(float(MISSING_FLOAT + 0x800, 110), Cell::Missing(0));
        // A float is read as the double of the same value.
        assert_eq!(float(0.1f32.to_bits(), 114), Cell::Real(f64::from(0.1f32)));
        assert_eq!(
            float(MISSING_FLOAT - 1, 114),
            Cell::Real(f64::from(f32::from_bits(MISSING_FLOAT - 1)))
        );
        assert_eq!(float((-1.5f32).to_bits(), 114), Cell::Real(-1.5));
        // A negative float is a value down to the one above -2^127.
        assert_eq!(
            float(0xFEFF_FFFF, 114),
            Cell::Real(f64::from(f32::from_bits(0xFEFF_FFFF)))
        );
        assert_eq!(float(0xFF00_0000, 114), Cell::Outside);
        assert_eq!(float(f32::NEG_INFINITY.to_bits(), 114), Cell::Outside);
    }

    #[test]
    fn a_display_format_says_what_a_number_counts() {
        let kind = |format: &str| kind_of(Storage::Double, format);
        assert_eq!(kind("%td"), (Kind::Date, None));
        assert_eq!(kind("%tdDD/NN/CCYY"), (Kind::Date, None));
        assert_eq!(kind("%-td"), (Kind::Date, None));
        assert_eq!(kind("%d"), (Kind::Date, None));
        assert_eq!(kind("%dD_m_Y"), (Kind::Date, None));
        assert_eq!(kind("%tc"), (Kind::DateTime { leap: false }, None));
        assert_eq!(kind("%tcHH:MM"), (Kind::DateTime { leap: false }, None));
        assert_eq!(kind("%tC"), (Kind::DateTime { leap: true }, None));
        assert_eq!(kind("%ty"), (Kind::Period(Frequency::Year), None));
        assert_eq!(kind("%tq"), (Kind::Period(Frequency::Quarter), None));
        assert_eq!(kind("%-tm"), (Kind::Period(Frequency::Month), None));
        assert_eq!(kind("%tw"), (Kind::Float, Some("tw")));
        assert_eq!(kind("%th"), (Kind::Float, Some("th")));
        assert_eq!(kind("%tbsimple"), (Kind::Float, Some("tb")));
        assert_eq!(kind("%10.0g"), (Kind::Float, None));
        assert_eq!(kind("%9.2f"), (Kind::Float, None));
        assert_eq!(kind(""), (Kind::Float, None));
        assert_eq!(kind_of(Storage::Long, "%12.0g"), (Kind::Int, None));
        assert_eq!(kind_of(Storage::Int, "%tw"), (Kind::Int, Some("tw")));
        assert_eq!(kind_of(Storage::Long, "%td"), (Kind::Date, None));
        // A text is text whatever its format says.
        assert_eq!(kind_of(Storage::Str(8), "%td"), (Kind::Str, None));
        assert_eq!(kind_of(Storage::StrL, "%9s"), (Kind::Str, None));
    }

    #[test]
    fn a_time_with_leap_seconds_is_read_as_the_time_without_them() {
        // Before the first leap second, at the end of June 1972, the two counts agree.
        let midnight = |day: i64| (day + DAYS_1960) * MILLIS_DAY;
        let first = midnight(LEAP_DAYS[0] + 1);
        assert_eq!(without_leap_seconds(0), 0);
        assert_eq!(without_leap_seconds(-5_000), -5_000);
        assert_eq!(without_leap_seconds(first - 1), first - 1);
        // The leap second itself is read as the midnight that follows it.
        assert_eq!(without_leap_seconds(first), first);
        assert_eq!(without_leap_seconds(first + 999), first);
        assert_eq!(without_leap_seconds(first + 1_000), first);
        assert_eq!(without_leap_seconds(first + 1_001), first + 1);
        // 1 January 2017 follows the last of the 27, and every later time is 27 seconds on.
        let last = midnight(LEAP_DAYS[26] + 1);
        assert_eq!(LEAP_DAYS[26] + 1, 17_167);
        assert_eq!(without_leap_seconds(last + 26_000 - 1), last - 1);
        assert_eq!(without_leap_seconds(last + 26_000), last);
        assert_eq!(without_leap_seconds(last + 27_000), last);
        assert_eq!(
            without_leap_seconds(last + 27_000 + 86_400_000),
            last + 86_400_000
        );
        // The days rise, each the last of a June or a December.
        assert!(LEAP_DAYS.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn a_label_of_a_missing_value_is_kept_under_its_name() {
        assert_eq!(label_code(3, at(118)), "3");
        assert_eq!(label_code(-1, at(118)), "-1");
        assert_eq!(label_code(2_147_483_620, at(118)), "2147483620");
        assert_eq!(label_code(2_147_483_621, at(118)), ".");
        assert_eq!(label_code(2_147_483_622, at(118)), ".a");
        assert_eq!(label_code(2_147_483_647, at(118)), ".z");
        assert_eq!(label_code(2_147_483_647, at(111)), "2147483647");
    }

    #[test]
    fn the_sizes_of_the_fields_are_those_of_each_version() {
        let sizes = |version: u16| {
            let l = at(version);
            (
                l.rows_field(),
                l.data_label_field(),
                l.time_stamp_field(),
                l.name_field(),
                l.format_field(),
                l.label_field(),
                l.characteristic_length(),
            )
        };
        assert_eq!(sizes(102), (2, 32, 0, 9, 7, 32, 0));
        assert_eq!(sizes(103), (4, 32, 0, 9, 7, 32, 0));
        assert_eq!(sizes(104), (4, 32, 0, 9, 7, 32, 0));
        assert_eq!(sizes(105), (4, 32, 18, 9, 12, 32, 2));
        assert_eq!(sizes(108), (4, 81, 18, 9, 12, 81, 2));
        assert_eq!(sizes(110), (4, 81, 18, 33, 12, 81, 4));
        assert_eq!(sizes(111), (4, 81, 18, 33, 12, 81, 4));
        assert_eq!(sizes(113), (4, 81, 18, 33, 12, 81, 4));
        assert_eq!(sizes(114), (4, 81, 18, 33, 49, 81, 4));
        assert_eq!(sizes(115), (4, 81, 18, 33, 49, 81, 4));
        assert_eq!(sizes(117).3, 33);
        assert_eq!((sizes(117).4, sizes(117).5), (49, 81));
        assert_eq!((sizes(118).3, sizes(118).4, sizes(118).5), (129, 57, 321));
        assert_eq!(sizes(119), sizes(118));
        // The types are letters up to 110, and a text of n bytes is 127 + n.
        assert_eq!(Storage::of(0x62, at(110)), Some(Storage::Byte));
        assert_eq!(Storage::of(0x84, at(108)), Some(Storage::Str(5)));
        assert_eq!(Storage::of(251, at(110)), Some(Storage::Str(124)));
        assert_eq!(Storage::of(251, at(111)), Some(Storage::Byte));
        assert_eq!(Storage::of(254, at(115)), Some(Storage::Float));
        assert_eq!(Storage::of(244, at(115)), Some(Storage::Str(244)));
        assert_eq!(Storage::of(245, at(115)), None);
        assert_eq!(Storage::of(65_527, at(117)), Some(Storage::Float));
        assert_eq!(Storage::of(32_768, at(118)), Some(Storage::StrL));
        assert_eq!(Storage::of(2_045, at(119)), Some(Storage::Str(2_045)));
        assert_eq!(Storage::of(2_046, at(119)), None);
    }

    #[test]
    fn the_first_bytes_say_whether_a_file_is_stata_s_and_of_which_version() {
        assert_eq!(
            version_of(b"<stata_dta><header><release>118</release>"),
            Some(118)
        );
        assert_eq!(
            version_of(b"<stata_dta><header><release>121</release>"),
            Some(121)
        );
        assert_eq!(version_of(&[113, 2, 1, 0, 0, 0]), Some(113));
        assert_eq!(version_of(&[105, 1, 1, 0]), Some(105));
        assert_eq!(version_of(&[102, 0, 1, 0]), Some(102));
        assert_eq!(version_of(&[112, 2, 1, 0]), Some(112));
        assert_eq!(version_of(&[113, 0, 1, 0]), None);
        assert_eq!(version_of(&[113, 3, 1, 0]), None);
        assert_eq!(version_of(&[101, 2, 1, 0]), None);
        assert_eq!(version_of(b"id,wage\n1,2\n"), None);
        assert_eq!(version_of(b"q\x02\x01"), None);
        assert_eq!(
            read(b"id,wage\n1,2\n", None).unwrap_err(),
            DtaError::NotStata
        );
        assert_eq!(
            read(&[112, 2, 1, 0], None).unwrap_err(),
            DtaError::Version(112)
        );
        assert_eq!(
            read(b"<stata_dta><header><release>120</release>", None).unwrap_err(),
            DtaError::Version(120)
        );
        assert_eq!(
            read(&[113, 2, 1, 0], None).unwrap_err(),
            DtaError::Cut("the header")
        );
    }

    #[test]
    fn a_byte_of_windows_1252_is_read_as_its_character() {
        assert_eq!(from_windows_1252(b'a'), 'a');
        assert_eq!(from_windows_1252(0xE9), 'é');
        assert_eq!(from_windows_1252(0x80), '€');
        assert_eq!(from_windows_1252(0x9F), 'Ÿ');
        assert_eq!(from_windows_1252(0x81), '\u{81}');
        // Every character the writer has a byte for is read back from that byte.
        for byte in 0..=255u8 {
            let c = from_windows_1252(byte);
            let back = crate::dta_write::windows_1252(c);
            if matches!(byte, 0x81 | 0x8D | 0x8F | 0x90 | 0x9D) {
                assert_eq!(back, None);
            } else {
                assert_eq!(back, Some(byte));
            }
        }
    }

    /// A file of version 115, low byte first: its variables, each a name, a type, a display
    /// format and the name of its value labels; the bytes of its rows; and its sets of value
    /// labels, each a name and the bytes of its table.
    fn file_115(
        variables: &[(&str, u8, &str, &str)],
        rows: &[Vec<u8>],
        sets: &[(&str, Vec<u8>)],
    ) -> Vec<u8> {
        let field = |text: &str, width: usize| {
            let mut field = text.as_bytes().to_vec();
            field.resize(width, 0);
            field
        };
        let mut out = vec![115, 2, 1, 0];
        out.extend((variables.len() as u16).to_le_bytes());
        out.extend((rows.len() as u32).to_le_bytes());
        out.extend(field("", 81 + 18));
        out.extend(variables.iter().map(|v| v.1));
        for v in variables {
            out.extend(field(v.0, 33));
        }
        out.extend(vec![0; 2 * (variables.len() + 1)]);
        for v in variables {
            out.extend(field(v.2, 49));
        }
        for v in variables {
            out.extend(field(v.3, 33));
        }
        out.extend(field("", 81 * variables.len()));
        out.extend([0u8; 5]);
        for row in rows {
            out.extend(row);
        }
        for (name, table) in sets {
            out.extend((table.len() as u32).to_le_bytes());
            out.extend(field(name, 33));
            out.extend([0u8; 3]);
            out.extend(table);
        }
        out
    }

    /// The table of a set of value labels: the codes and their texts.
    fn labels_115(labels: &[(i32, &str)]) -> Vec<u8> {
        let mut offsets = Vec::new();
        let mut texts = Vec::new();
        for (_, label) in labels {
            offsets.push(texts.len() as u32);
            texts.extend(label.as_bytes());
            texts.push(0);
        }
        let mut out = (labels.len() as u32).to_le_bytes().to_vec();
        out.extend((texts.len() as u32).to_le_bytes());
        for offset in offsets {
            out.extend(offset.to_le_bytes());
        }
        for (code, _) in labels {
            out.extend(code.to_le_bytes());
        }
        out.extend(texts);
        out
    }

    fn cells(read: &Read, name: &str) -> Vec<String> {
        let column = read.table.column(name).expect("a column");
        (0..read.table.rows())
            .map(|row| match column.get(row) {
                None | Some(Value::Na) => "NA".to_owned(),
                Some(Value::Int(i)) => format!("{i}"),
                Some(Value::Date(day)) => format!("day {day}"),
                Some(Value::DateTime(micros)) => format!("micros {micros}"),
                Some(other) => format!("{other:?}"),
            })
            .collect()
    }

    #[test]
    fn a_count_of_time_too_large_not_whole_or_outside_the_calendar_is_counted() {
        // One number in each row, read as a day, a time, a quarter and a month.
        let numbers = [
            0.0, 2.5, 1.0e19, -1.0e19, 9.0e18, -9.0e18, 8.9e18, 1.0e15, 1.0e7,
        ];
        let rows: Vec<Vec<u8>> = numbers
            .iter()
            .map(|x: &f64| x.to_le_bytes().repeat(4))
            .collect();
        let file = file_115(
            &[
                ("day", 255, "%td", ""),
                ("at", 255, "%tc", ""),
                ("qtr", 255, "%tq", ""),
                ("mon", 255, "%tm", ""),
            ],
            &rows,
            &[],
        );
        let read = read(&file, None).unwrap();
        let met = |at: usize| {
            let m = &read.facts.met[at];
            (m.not_whole, m.beyond, m.out_of_calendar)
        };
        // A day: 9.0e18 in size or more is beyond a count, and so is one beyond the days a
        // date can count, where ten million days from 1960 is a day outside the calendar.
        assert_eq!(met(0), (1, 6, 1));
        assert_eq!(
            cells(&read, "day"),
            [
                "day -3653",
                "day -3651",
                "NA",
                "NA",
                "NA",
                "NA",
                "NA",
                "NA",
                "day 9996347"
            ]
        );
        // A time in milliseconds: one whose microseconds are beyond a count is beyond, and
        // 1.0e15 milliseconds from 1960 is a time outside the calendar.
        assert_eq!(met(1), (1, 5, 1));
        assert_eq!(
            cells(&read, "at"),
            [
                "micros -315619200000000",
                "micros -315619199998000",
                "NA",
                "NA",
                "NA",
                "NA",
                "NA",
                "micros 999684380800000000",
                "micros -315609200000000"
            ]
        );
        // A quarter and a month: beyond only at 9.0e18 in size or more, and outside the
        // calendar from there down to the last period of the year 9999.
        assert_eq!(met(2), (1, 4, 3));
        assert_eq!(met(3), (1, 4, 3));
        for name in ["qtr", "mon"] {
            let cells = cells(&read, name);
            assert_eq!(cells[2..6], ["NA", "NA", "NA", "NA"], "{name}");
            assert!(cells[6..].iter().all(|cell| cell != "NA"), "{name}");
        }
    }

    #[test]
    fn the_first_and_the_last_period_of_stata_s_calendar_are_inside_it() {
        // The quarters, months and years of the years 100 to 9999, as Stata counts them from
        // 1960, with the count before the first and the one after the last.
        let counts: [[i32; 3]; 4] = [
            [-7_441, -22_321, 99],
            [-7_440, -22_320, 100],
            [32_159, 96_479, 9_999],
            [32_160, 96_480, 10_000],
        ];
        let rows: Vec<Vec<u8>> = counts
            .iter()
            .map(|row| row.iter().flat_map(|count| count.to_le_bytes()).collect())
            .collect();
        let file = file_115(
            &[
                ("qtr", 253, "%tq", ""),
                ("mon", 253, "%tm", ""),
                ("yr", 253, "%ty", ""),
            ],
            &rows,
            &[],
        );
        let whole = read(&file, None).unwrap();
        for at in 0..3 {
            assert_eq!(whole.facts.met[at].out_of_calendar, 2, "variable {at}");
        }
        // Each row inside alone has nothing outside the calendar.
        for inside in [&rows[1], &rows[2]] {
            let file = file_115(
                &[
                    ("qtr", 253, "%tq", ""),
                    ("mon", 253, "%tm", ""),
                    ("yr", 253, "%ty", ""),
                ],
                std::slice::from_ref(inside),
                &[],
            );
            let one = read(&file, None).unwrap();
            for at in 0..3 {
                assert_eq!(one.facts.met[at].out_of_calendar, 0, "variable {at}");
            }
        }
        // The counts are kept as counts from 1970, 40 quarters and 120 months later, so
        // that each is the period Stata shows for it.
        let shown = |name: &str, row: usize| match whole.table.column(name).unwrap().get(row) {
            Some(Value::Opaque(period)) => period,
            other => panic!("{name}: {other:?}"),
        };
        assert_eq!(
            [shown("qtr", 1), shown("mon", 1), shown("yr", 1)],
            ["100Q1", "100-01", "100"]
        );
        assert_eq!(
            [shown("qtr", 2), shown("mon", 2), shown("yr", 2)],
            ["9999Q4", "9999-12", "9999"]
        );
    }

    #[test]
    fn value_labels_are_kept_on_a_number_and_on_nothing_else() {
        let one = labels_115(&[(1, "one"), (2, "two")]);
        let none = labels_115(&[]);
        assert_eq!(none.len(), 8);
        let row: Vec<u8> = [1i32, 1, 1, 1]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let file = file_115(
            &[
                ("kept", 253, "%9.0g", "one"),
                ("day", 253, "%td", "one"),
                ("empty", 253, "%9.0g", "none"),
                ("absent", 253, "%9.0g", "nowhere"),
            ],
            &[row],
            &[("one", one), ("none", none)],
        );
        let read = read(&file, None).unwrap();
        let labels = |name: &str| {
            read.table
                .column(name)
                .unwrap()
                .metadata()
                .get(MetadataKey::ValueLabels)
                .map(str::to_owned)
        };
        let met = &read.facts.met;
        // On a whole number, the labels are kept.
        assert_eq!(
            labels("kept").as_deref(),
            Some("{\"1\": \"one\", \"2\": \"two\"}")
        );
        assert!(!met[0].labels_dropped);
        // On a date they are dropped, and the reader says so.
        assert_eq!(labels("day"), None);
        assert!(met[1].labels_dropped);
        // A set of no labels is a set, and gives the variable none.
        assert_eq!(labels("empty"), None);
        assert!(!met[2].labels_dropped);
        assert_eq!(met[2].labels_absent, None);
        // A set the file does not hold is named.
        assert_eq!(labels("absent"), None);
        assert_eq!(met[3].labels_absent.as_deref(), Some("nowhere"));
    }

    #[test]
    fn a_section_that_is_not_where_it_should_be_is_damage_and_a_file_that_ends_is_cut() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/reference/dta/built_118.dta");
        let whole = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert!(read(&whole, None).is_ok());
        let find = |tag: &str| {
            whole
                .windows(tag.len())
                .rposition(|w| w == tag.as_bytes())
                .unwrap_or_else(|| panic!("{tag} is in the file"))
        };
        // Cut anywhere inside a section's name, or just before it: the file ends there.
        for tag in [
            "<map>",
            "</varnames>",
            "<data>",
            "</value_labels>",
            "</stata_dta>",
        ] {
            let at = find(tag);
            for end in at..at + tag.len() {
                assert_eq!(
                    read(&whole[..end], None).err(),
                    Some(DtaError::Cut(tag)),
                    "{tag} cut at {end}"
                );
            }
        }
        // A name with a byte changed is damage, said with the byte the name should be at:
        // near the start of the file and at its end, and where the file ends with the name.
        for tag in ["<map>", "</varnames>", "</value_labels>", "</stata_dta>"] {
            let at = find(tag);
            let mut changed = whole.clone();
            changed[at + 1] = b'#';
            let damaged = DtaError::Damaged(format!(
                "the section `{tag}` is not at byte {at}, where the sections before it end"
            ));
            assert_eq!(read(&changed, None).err(), Some(damaged.clone()), "{tag}");
            assert_eq!(
                read(&changed[..at + tag.len()], None).err(),
                Some(damaged),
                "{tag}, and nothing after it"
            );
        }
    }

    #[test]
    fn a_number_below_what_its_type_holds_in_stata_is_counted_and_missing() {
        // A byte, an int and a long, each with the one number below its range, its least
        // number, a number inside, and its first missing value.
        let rows: Vec<Vec<u8>> = [
            (-128i8, -32_768i16, -2_147_483_648i32),
            (-127, -32_767, -2_147_483_647),
            (5, 5, 5),
            (101, 32_741, 2_147_483_621),
        ]
        .iter()
        .map(|(byte, int, long)| {
            let mut row = byte.to_le_bytes().to_vec();
            row.extend(int.to_le_bytes());
            row.extend(long.to_le_bytes());
            row
        })
        .collect();
        let file = file_115(
            &[
                ("b", 251, "%8.0g", ""),
                ("i", 252, "%8.0g", ""),
                ("l", 253, "%12.0g", ""),
            ],
            &rows,
            &[],
        );
        let read = read(&file, None).unwrap();
        for (at, name, least) in [
            (0, "b", "-127"),
            (1, "i", "-32767"),
            (2, "l", "-2147483647"),
        ] {
            let met = &read.facts.met[at];
            assert_eq!((met.outside, met.extended), (1, 0), "{name}");
            assert_eq!(cells(&read, name), ["NA", least, "5", "NA"], "{name}");
        }
    }

    #[test]
    fn a_long_text_laid_out_as_version_118_is_known_from_every_row() {
        // A file of version 119 whose references to its long texts are written as version
        // 118 writes them, as Stata's own files of many variables are: two bytes for the
        // variable and six for the row, where version 119 has three and five. The first
        // row's text is empty, and its reference is the same eight zero bytes either way,
        // so the layout is known from the rows after it.
        let long = |letter: &str| letter.repeat(3_000);
        let table = Table::new(vec![(
            "note".to_owned(),
            Column::strs([Some(String::new()), Some(long("a")), Some(long("b"))]),
        )])
        .unwrap();
        let written = crate::dta_write::write(&table, 119).unwrap();
        let described = describe(&written, None).unwrap();
        assert_eq!(described.variables[0].storage, Storage::StrL);
        let as_119 = read(&written, None).unwrap();
        assert!(!as_119.facts.long_text_as_118);
        let mut as_118 = written.clone();
        for row in 0..3 {
            let field = &mut as_118[described.data_at + 8 * row..][..8];
            let (variable, observation) = reference(field, false, 3);
            field[..2].copy_from_slice(&(variable as u16).to_le_bytes());
            field[2..].copy_from_slice(&observation.to_le_bytes()[..6]);
        }
        assert_ne!(as_118, written);
        let read_118 = read(&as_118, None).unwrap();
        assert!(read_118.facts.long_text_as_118);
        for read in [&as_119, &read_118] {
            let note = read.table.column("note").unwrap();
            assert_eq!(note.get(0), Some(Value::Str("")));
            assert_eq!(note.get(1), Some(Value::Str(&long("a"))));
            assert_eq!(note.get(2), Some(Value::Str(&long("b"))));
        }
    }
}
