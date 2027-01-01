//! A SAS data file, `.sas7bdat`, read as a table (Language Reference, sections 4.3 and 6.1;
//! release 0.12.0, step 9a).
//!
//! A data file is a header and then pages of one size. The header says how the file writes
//! its numbers (in 32 bits or 64, the least or the most significant byte first), how its
//! text is written, how long the header and a page are, and how many pages follow. A page
//! begins with its kind and two counts, and holds pieces called subheaders, rows, or both.
//! The subheaders stand at the end of a page and a list of their places at its start. They
//! describe the table: the length of a row and the number of rows, the number of columns,
//! blocks of text that everything else points into, and for each column its name, its place
//! and width in a row, its format and its label.
//!
//! The rows are written plainly, one after another on the pages, or packed. A packed row is a
//! subheader of its own, packed by run lengths or by the scheme of Ross, and a row that
//! packing would not shorten stands among them as it is.
//!
//! A number is an IEEE double, of which a column narrower than eight bytes keeps the most
//! significant. Text is padded with blanks. UTF-8, Windows-1252, ISO-8859-1 and ASCII are
//! read here. For any other encoding the caller gives the decoder, which [`encoding`] lets
//! it choose.
//!
//! A column is read by its kind and the name of its format:
//!
//! | In the file | In Zeff |
//! | --- | --- |
//! | text | Str, the blanks at its end left off |
//! | a number shown without decimals, every value whole | Int |
//! | any other number | Float |
//! | a format of days, as `DATE`, `MMDDYY`, `YYMMDD`, `E8601DA`, `WEEKDATE` | Date |
//! | a format of months, as `MONYY`, `YYMM` | Period, of months |
//! | a format of quarters, as `YYQ` | Period, of quarters |
//! | a format of moments, as `DATETIME`, `E8601DT` | DateTime |
//! | a format of times, as `TIME`, `HHMM` | Duration |
//!
//! SAS counts its days and its seconds from 1 January 1960. A missing number is `NA`. So is
//! each of the special missing values SAS has, `._` and `.A` to `.Z`, and those a column
//! holds are kept in `missing_codes`.
//!
//! Every length and place the file gives is held to the bytes that are there before anything
//! is taken, so a file cut at any byte, or with any byte changed, is refused or read and
//! never stops the engine. [`read`] gives the table with what the reading met, and
//! [`schema`] the columns and their types. Nothing here opens a file.

use crate::column::{Column, ColumnType, Missing};
use crate::declaration::Frequency;
use crate::dta_read::{Decode, from_windows_1252};
use crate::metadata::{MetadataKey, format_json_strings};
use crate::table::Table;

/// The 32 bytes every data file begins with.
const MAGIC: [u8; 32] = [
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xc2, 0xea, 0x81, 0x60,
    0xb3, 0x14, 0x11, 0xcf, 0xbd, 0x92, 0x08, 0x00, 0x09, 0xc7, 0x31, 0x8c, 0x18, 0x1f, 0x10, 0x11,
];

/// The bytes of a header that are read.
const HEADER_LEAST: usize = 288;

/// The least a page may be: its first bytes, its kind and counts, and the place of one
/// subheader.
const PAGE_LEAST: usize = 64;

/// The days from 1 January 1960, where SAS counts from, to 1970.
const DAYS_TO_1970: i64 = 3_653;

/// The seconds of a day.
const DAY: f64 = 86_400.0;

/// The largest whole number a double counts without a gap.
const WHOLE_MOST: f64 = 9_007_199_254_740_992.0;

/// The part of a file a text stands in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// The name of the table.
    TableName,
    /// The label of the table.
    TableLabel,
    /// The name of the column at this position, from 0.
    Name(usize),
    /// The label of a column.
    Label(String),
    /// The name of the format of a column.
    Format(String),
    /// The value of a column in a row, from 0.
    Value { column: String, row: usize },
    /// The name of the format of a catalogue at this position, from 0.
    CatalogueFormat(usize),
    /// A value of the format named, in a catalogue.
    CatalogueValue(String),
    /// A label of the format named, in a catalogue.
    CatalogueLabel(String),
}

/// Why a file is not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SasError {
    /// The first bytes are not those of a SAS data file.
    NotSas,
    /// The file ends inside the part named.
    Cut(&'static str),
    /// A part of the file is not as the format lays it out, in words.
    Damaged(String),
    /// A text whose bytes are not of the encoding the file is read in.
    Text(Place),
    /// The file's text is in the encoding named, which is read only with a decoder.
    Encoding(String),
    /// The file gives its encoding by a number that is not known, so its text is read only
    /// with a decoder.
    UnknownEncoding(u8),
    /// Two columns have one name.
    RepeatedName(String),
    /// A transport file holds no table of the name asked for; `held` names those it holds.
    NoTable { wanted: String, held: Vec<String> },
    /// The file is a SAS file and not a catalogue of formats, where a catalogue is asked for.
    NotACatalogue,
}

/// How the rows of a file are packed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Packing {
    /// Every row as it is.
    Plain,
    /// By run lengths, which SAS calls `COMPRESS=CHAR`.
    RunLength,
    /// By the scheme of Ross, which SAS calls `COMPRESS=BINARY`.
    Ross,
}

/// What the reading of one column met.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Met {
    /// The special missing values, `._` and `.A` to `.Z`, read as `NA`.
    pub special: usize,
    /// The dates, times and periods beyond what their type holds, read as `NA`.
    pub beyond: usize,
    /// The dates and periods that hold more than their format shows, read as the day or the
    /// period they lie in: a day with a part of a day, and a month or a quarter that is not
    /// the first day of a month.
    pub not_whole: usize,
    /// The column shows the week of a year, by a format such as `WEEKU`, and is read as the
    /// day it holds.
    pub week_as_day: bool,
}

/// What the reading of a file met.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    /// The name of the table, as the file gives it.
    pub table: String,
    /// The label of the table, or the empty text.
    pub label: String,
    /// The release of SAS that wrote the file, as the file gives it.
    pub release: String,
    pub packing: Packing,
    /// The most significant byte of a number comes first.
    pub big_endian: bool,
    /// The file counts in 64 bits and not in 32.
    pub wide: bool,
    /// The encoding of the text, by the number the file gives; `None` where the number is not
    /// known.
    pub encoding: Option<String>,
    /// One entry for each column, in the file's order.
    pub met: Vec<Met>,
    /// The name of the format of each column, as the file gives it, or the empty text: a
    /// catalogue of formats is asked for the labels of each (see [`crate::sas_catalog`]).
    pub formats: Vec<String>,
}

/// A file read.
#[derive(Debug, Clone)]
pub struct Read {
    pub table: Table,
    pub facts: Facts,
}

/// Whether the bytes begin as a SAS data file does.
pub fn begins(bytes: &[u8]) -> bool {
    bytes.starts_with(&MAGIC)
}

pub(crate) fn damaged(what: &str) -> SasError {
    SasError::Damaged(what.to_owned())
}

// ----- the numbers of a file -----

/// How a file writes its numbers.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Shape {
    pub(crate) wide: bool,
    pub(crate) big: bool,
}

impl Shape {
    /// The bytes of a count: 8 in a file of 64 bits, else 4.
    fn word(self) -> usize {
        if self.wide { 8 } else { 4 }
    }

    pub(crate) fn u16(self, bytes: &[u8], at: usize) -> Option<u16> {
        let two: [u8; 2] = bytes.get(at..at.checked_add(2)?)?.try_into().ok()?;
        Some(if self.big {
            u16::from_be_bytes(two)
        } else {
            u16::from_le_bytes(two)
        })
    }

    pub(crate) fn u32(self, bytes: &[u8], at: usize) -> Option<u32> {
        let four: [u8; 4] = bytes.get(at..at.checked_add(4)?)?.try_into().ok()?;
        Some(if self.big {
            u32::from_be_bytes(four)
        } else {
            u32::from_le_bytes(four)
        })
    }

    pub(crate) fn count(self, bytes: &[u8], at: usize) -> Option<u64> {
        if !self.wide {
            return self.u32(bytes, at).map(u64::from);
        }
        let eight: [u8; 8] = bytes.get(at..at.checked_add(8)?)?.try_into().ok()?;
        Some(if self.big {
            u64::from_be_bytes(eight)
        } else {
            u64::from_le_bytes(eight)
        })
    }

    /// A count that is a place or a length in the file.
    fn place(self, bytes: &[u8], at: usize) -> Option<usize> {
        usize::try_from(self.count(bytes, at)?).ok()
    }
}

/// A text without the blanks and the empty bytes at its end.
pub(crate) fn unpadded(bytes: &[u8]) -> &[u8] {
    let kept = bytes
        .iter()
        .rposition(|byte| *byte != b' ' && *byte != 0)
        .map_or(0, |last| last + 1);
    &bytes[..kept]
}

// ----- the header -----

/// A file, with what its header says.
pub(crate) struct File<'a> {
    pub(crate) bytes: &'a [u8],
    pub(crate) shape: Shape,
    /// The four bytes more that files of some machines leave before the dates of the
    /// header, or 0.
    pub(crate) gap: usize,
    /// The length of the header.
    pub(crate) header: usize,
    /// The length of a page.
    pub(crate) page: usize,
    pub(crate) pages: usize,
    /// The number the file gives its encoding by.
    pub(crate) code: u8,
    name: &'a [u8],
    release: &'a [u8],
}

pub(crate) fn open(bytes: &[u8]) -> Result<File<'_>, SasError> {
    if !begins(bytes) {
        return Err(SasError::NotSas);
    }
    if bytes.len() < HEADER_LEAST {
        return Err(SasError::Cut("header"));
    }
    let wide = bytes[32] == 0x33;
    // Four bytes more before the dates of the header, in files of some machines.
    let gap = if bytes[35] == 0x33 { 4 } else { 0 };
    let big = match bytes[37] {
        0 => true,
        1 => false,
        _ => {
            return Err(damaged(
                "the header does not say which byte of a number comes first",
            ));
        }
    };
    let shape = Shape { wide, big };
    let more = if wide { 4 } else { 0 };
    let length = |at: usize| shape.u32(bytes, at).map_or(0, |n| n as usize);
    let header = length(196 + gap);
    let page = length(200 + gap);
    if header < HEADER_LEAST {
        return Err(damaged("the header gives itself a length it cannot have"));
    }
    if page < PAGE_LEAST {
        return Err(damaged("the header gives a page a length it cannot have"));
    }
    if header > bytes.len() {
        return Err(SasError::Cut("header"));
    }
    let pages = shape
        .place(bytes, 204 + gap)
        .ok_or_else(|| damaged("the header gives a number of pages no file holds"))?;
    let end = pages
        .checked_mul(page)
        .and_then(|all| all.checked_add(header));
    if end.is_none_or(|end| end > bytes.len()) {
        return Err(SasError::Cut("pages"));
    }
    Ok(File {
        bytes,
        shape,
        gap,
        header,
        page,
        pages,
        code: bytes[70],
        name: unpadded(&bytes[92..156]),
        release: unpadded(&bytes[216 + gap + more..224 + gap + more]),
    })
}

// ----- the text -----

/// How a file's text is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Written {
    Utf8,
    /// Windows-1252.
    Latin,
    /// ISO-8859-1.
    Latin1,
    Ascii,
    /// An encoding that is read only with a decoder, by its name.
    Other(&'static str),
    /// A number that is not known.
    Unknown(u8),
}

/// The encoding a file names by a number.
pub(crate) fn written(code: u8) -> Written {
    Written::Other(match code {
        20 => return Written::Utf8,
        // Windows-1252 by its number, and the two numbers that say "any" or name none.
        0 | 62 | 204 => return Written::Latin,
        28 => return Written::Ascii,
        29 => return Written::Latin1,
        30 => "iso-8859-2",
        31 => "iso-8859-3",
        32 => "iso-8859-4",
        33 => "iso-8859-5",
        34 => "iso-8859-6",
        35 => "iso-8859-7",
        36 => "iso-8859-8",
        37 => "iso-8859-9",
        39 => "iso-8859-11",
        40 => "iso-8859-15",
        41 => "cp437",
        42 => "cp850",
        43 => "cp852",
        44 => "cp857",
        45 => "cp858",
        46 => "cp862",
        49 => "cp866",
        56 => "cp737",
        57 => "cp775",
        58 => "cp860",
        59 => "cp863",
        60 => "windows-1250",
        61 => "windows-1251",
        63 => "windows-1253",
        64 => "windows-1254",
        65 => "windows-1255",
        66 => "windows-1256",
        67 => "windows-1257",
        68 => "windows-1258",
        69 => "macintosh",
        72 => "x-mac-greek",
        76 => "x-mac-cyrillic",
        123 => "big5",
        125 | 205 => "gb18030",
        126 => "gbk",
        134 => "euc-jp",
        138 => "shift_jis",
        140 => "euc-kr",
        163 => "x-mac-icelandic",
        227 => "iso-8859-14",
        242 => "iso-8859-13",
        other => return Written::Unknown(other),
    })
}

impl Written {
    pub(crate) fn name(self) -> Option<&'static str> {
        match self {
            Written::Utf8 => Some("utf-8"),
            Written::Latin => Some("windows-1252"),
            Written::Latin1 => Some("iso-8859-1"),
            Written::Ascii => Some("us-ascii"),
            Written::Other(name) => Some(name),
            Written::Unknown(_) => None,
        }
    }
}

/// The encoding a file's text is in, where it is one that is read only with a decoder.
/// `None` for UTF-8, Windows-1252, ISO-8859-1 and ASCII, which are read without one. A file
/// that gives its encoding by a number that is not known is refused, with the number.
pub fn encoding(bytes: &[u8]) -> Result<Option<String>, SasError> {
    match written(open(bytes)?.code) {
        Written::Other(name) => Ok(Some(name.to_owned())),
        Written::Unknown(code) => Err(SasError::UnknownEncoding(code)),
        Written::Utf8 | Written::Latin | Written::Latin1 | Written::Ascii => Ok(None),
    }
}

/// The name of the encoding a file says its text is in, whichever it is; `None` where the
/// file is not read so far, or gives a number that is not known.
pub fn encoding_named(bytes: &[u8]) -> Option<&'static str> {
    written(open(bytes).ok()?.code).name()
}

/// The name of the encoding a file gives by the number `code`, where the number is known.
pub fn encoding_of(code: u8) -> Option<&'static str> {
    written(code).name()
}

/// The reader of the file's text.
pub(crate) struct Text<'a> {
    pub(crate) decode: Option<Decode<'a>>,
    pub(crate) how: Written,
}

impl Text<'_> {
    /// The text added to `into`, or `false` where the bytes are not of the encoding.
    pub(crate) fn push(&self, bytes: &[u8], into: &mut String) -> bool {
        if let Some(decode) = self.decode {
            return match decode(bytes) {
                Some(text) => {
                    into.push_str(&text);
                    true
                }
                None => false,
            };
        }
        match self.how {
            Written::Latin => into.extend(bytes.iter().map(|byte| from_windows_1252(*byte))),
            Written::Latin1 => into.extend(bytes.iter().map(|byte| char::from(*byte))),
            Written::Ascii if !bytes.is_ascii() => return false,
            // Without a decoder nothing else comes here: `read` refuses first.
            _ => match std::str::from_utf8(bytes) {
                Ok(text) => into.push_str(text),
                Err(_) => return false,
            },
        }
        true
    }

    pub(crate) fn read(
        &self,
        bytes: &[u8],
        place: impl FnOnce() -> Place,
    ) -> Result<String, SasError> {
        let mut text = String::new();
        if self.push(bytes, &mut text) {
            Ok(text)
        } else {
            Err(SasError::Text(place()))
        }
    }
}

// ----- the pages -----

/// A part of a page.
enum Part<'a> {
    /// A subheader: its bytes, how it is packed (0 not at all, 4 as a packed row) and its
    /// kind (1 where it may be a row).
    Sub {
        data: &'a [u8],
        packed: u8,
        kind: u8,
    },
    /// The rows of a page: the bytes from the first row to the end of the page, whether the
    /// page holds subheaders too, and the number of blocks the page says it holds.
    Rows {
        data: &'a [u8],
        mixed: bool,
        blocks: usize,
    },
}

/// Every part of every page, in the file's order, until `each` says to stop.
fn walk<'a>(
    file: &File<'a>,
    mut each: impl FnMut(Part<'a>) -> Result<bool, SasError>,
) -> Result<(), SasError> {
    let shape = file.shape;
    let word = shape.word();
    // The bytes before the kind of a page, and the bytes that give the place of a subheader.
    let (before, pointer) = if shape.wide { (32, 24) } else { (16, 12) };
    for index in 0..file.pages {
        let start = file.header + index * file.page;
        let page = &file.bytes[start..start + file.page];
        let short = || damaged("a page is too short for what it says it holds");
        let kind = shape.u16(page, before).ok_or_else(short)?;
        let blocks = usize::from(shape.u16(page, before + 2).ok_or_else(short)?);
        let subs = usize::from(shape.u16(page, before + 4).ok_or_else(short)?);
        // A page of the kinds SAS keeps for itself holds nothing of the table.
        if kind & 0x9000 != 0 {
            continue;
        }
        let rows_at = match kind & 0x0F00 {
            0x0100 => {
                if !each(Part::Rows {
                    data: &page[before + 8..],
                    mixed: false,
                    blocks,
                })? {
                    return Ok(());
                }
                continue;
            }
            0x0000 | 0x0400 => None,
            0x0200 => Some(()),
            _ => continue,
        };
        let listed = before + 8 + subs * pointer;
        if listed > page.len() {
            return Err(short());
        }
        for sub in 0..subs {
            let at = before + 8 + sub * pointer;
            let (Some(offset), Some(length)) =
                (shape.place(page, at), shape.place(page, at + word))
            else {
                return Err(short());
            };
            let packed = page[at + 2 * word];
            let kind = page[at + 2 * word + 1];
            // A place with no length, or one marked as cut short, ends a list.
            if length == 0 || packed == 1 {
                continue;
            }
            if packed != 0 && packed != 4 {
                return Err(SasError::Damaged(format!(
                    "a subheader is packed in a way that is not known (number {packed})"
                )));
            }
            let data = offset
                .checked_add(length)
                .and_then(|end| page.get(offset..end))
                .ok_or_else(|| damaged("a subheader lies beyond its page"))?;
            if !each(Part::Sub { data, packed, kind })? {
                return Ok(());
            }
        }
        if rows_at.is_some() {
            // The rows begin at a multiple of eight bytes.
            let from = (listed + listed % 8).min(page.len());
            if !each(Part::Rows {
                data: &page[from..],
                mixed: true,
                blocks,
            })? {
                return Ok(());
            }
        }
    }
    Ok(())
}

/// What a subheader is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    RowSize,
    ColumnSize,
    Text,
    Names,
    Attributes,
    Format,
    /// A subheader that says nothing a reader needs.
    Other,
    /// A row that packing would not shorten.
    Row,
}

/// What a subheader that is not packed is, by the number it begins with. Four of the numbers
/// begin subheaders of the kind a row has, and those carry their own length, by which a row
/// that happens to begin as they do is told from them. The subheader of counts, which begins
/// with 0xFFFFFC00, is of the other kind and says nothing a reader needs, so a subheader of
/// the kind a row has that begins so is a row: one whose first number is the missing value
/// `.B`, the most significant byte first.
fn kind_of(shape: Shape, data: &[u8], kind: u8) -> Kind {
    let word = shape.word();
    let signature = shape.count(data, 0).and_then(|whole| {
        // In 64 bits the number has nothing above it or its sign.
        let high = (whole >> 32) as u32;
        (!shape.wide || high == 0 || high == u32::MAX).then_some(whole as u32)
    });
    let says_its_length = || {
        let carried = shape.u16(data, word).map(usize::from);
        carried.is_some() && carried == data.len().checked_sub(4 + 2 * word)
    };
    match signature {
        Some(0xF7F7_F7F7) => Kind::RowSize,
        Some(0xF6F6_F6F6) => Kind::ColumnSize,
        Some(0xFFFF_FBFE) => Kind::Format,
        Some(0xFFFF_FFFD) if says_its_length() => Kind::Text,
        Some(0xFFFF_FFFF) if says_its_length() => Kind::Names,
        Some(0xFFFF_FFFC) if says_its_length() => Kind::Attributes,
        Some(0xFFFF_FFFE) if says_its_length() => Kind::Other,
        _ if kind == 1 => Kind::Row,
        _ => Kind::Other,
    }
}

// ----- the description of the table -----

/// Where a text stands: the block of text it is in, how far in, and its length.
#[derive(Debug, Clone, Copy, Default)]
struct Reference {
    block: usize,
    at: usize,
    length: usize,
}

fn reference(shape: Shape, data: &[u8], at: usize) -> Option<Reference> {
    Some(Reference {
        block: usize::from(shape.u16(data, at)?),
        at: usize::from(shape.u16(data, at + 2)?),
        length: usize::from(shape.u16(data, at + 4)?),
    })
}

/// What a file says of a column's format and label.
#[derive(Debug, Clone, Copy, Default)]
struct Shown {
    width: u16,
    decimals: u16,
    format: Reference,
    label: Reference,
}

/// The description of a table, as its subheaders give it.
#[derive(Default)]
struct Described<'a> {
    sized: bool,
    row_length: usize,
    rows: u64,
    /// The rows on the page that holds both subheaders and rows.
    mixed: u64,
    label: Reference,
    /// The name of the packing.
    packing: Reference,
    columns: Option<u64>,
    blocks: Vec<&'a [u8]>,
    names: Vec<Reference>,
    /// For each column its place in a row, its width, and whether it is text.
    attributes: Vec<(usize, usize, bool)>,
    shown: Vec<Shown>,
}

impl<'a> Described<'a> {
    /// The text a reference points at.
    fn text(&self, shape: Shape, reference: Reference) -> Result<&'a [u8], SasError> {
        if reference.length == 0 {
            return Ok(&[]);
        }
        let start = reference.at + shape.word();
        self.blocks
            .get(reference.block)
            .and_then(|block| block.get(start..start + reference.length))
            .ok_or_else(|| damaged("a name, a format or a label lies beyond the file's text"))
    }
}

fn described<'a>(file: &File<'a>) -> Result<Described<'a>, SasError> {
    let shape = file.shape;
    let word = shape.word();
    let mut d = Described::default();
    walk(file, |part| {
        let Part::Sub {
            data,
            packed: 0,
            kind,
        } = part
        else {
            return Ok(true);
        };
        match kind_of(shape, data, kind) {
            Kind::RowSize => {
                let short = || damaged("the subheader that gives the length of a row is too short");
                if d.sized {
                    return Err(damaged("two subheaders give the length of a row"));
                }
                d.sized = true;
                d.row_length = shape.place(data, 5 * word).ok_or_else(short)?;
                d.rows = shape.count(data, 6 * word).ok_or_else(short)?;
                d.mixed = shape.count(data, 15 * word).ok_or_else(short)?;
                // The label of the table and the name of the packing, where the subheader
                // is long enough to hold them.
                let (label, packing) = if shape.wide { (678, 690) } else { (350, 362) };
                d.label = reference(shape, data, label).unwrap_or_default();
                d.packing = reference(shape, data, packing).unwrap_or_default();
            }
            Kind::ColumnSize => {
                d.columns = Some(shape.count(data, word).ok_or_else(|| {
                    damaged("the subheader that gives the number of columns is too short")
                })?);
            }
            Kind::Text => d.blocks.push(data),
            Kind::Names => {
                let end = data.len() - (word + 4);
                let mut at = word + 8;
                while at + 8 <= end {
                    d.names.push(reference(shape, data, at).unwrap_or_default());
                    at += 8;
                }
            }
            Kind::Attributes => {
                let end = data.len() - (word + 4);
                let mut at = word + 8;
                while at + word + 8 <= end {
                    let (Some(offset), Some(width)) =
                        (shape.place(data, at), shape.u32(data, at + word))
                    else {
                        break;
                    };
                    let text = match data[at + word + 6] {
                        1 => false,
                        2 => true,
                        other => {
                            return Err(SasError::Damaged(format!(
                                "a column is of a kind that is not known (number {other})"
                            )));
                        }
                    };
                    d.attributes.push((offset, width as usize, text));
                    at += word + 8;
                }
            }
            Kind::Format => {
                let short = || damaged("a subheader that gives a format and a label is too short");
                d.shown.push(Shown {
                    width: shape.u16(data, 3 * word).ok_or_else(short)?,
                    decimals: shape.u16(data, 3 * word + 2).ok_or_else(short)?,
                    format: reference(shape, data, 22 + 3 * word).ok_or_else(short)?,
                    label: reference(shape, data, 28 + 3 * word).ok_or_else(short)?,
                });
            }
            Kind::Other | Kind::Row => {}
        }
        Ok(true)
    })?;
    Ok(d)
}

/// What a column's values count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Counts {
    Plain,
    /// Days from 1960.
    Day,
    /// Days from 1960, shown as the week of a year.
    Week,
    /// Seconds from 1960.
    Moment,
    /// Seconds.
    Span,
    /// Days from 1960, shown as the month or the quarter they lie in.
    Period(Frequency),
}

/// What a format shows a number as, by its name. The width of a format is kept apart from
/// its name, so `DATE9.` and `DATE11.` are both `DATE`.
fn counts(format: &str) -> Counts {
    let name = format.to_ascii_uppercase();
    let name = name.as_str();
    // A family of formats takes one letter more for the mark between the parts of a date.
    let family = |stem: &str, marks: &str| {
        name.strip_prefix(stem)
            .is_some_and(|rest| rest.is_empty() || (rest.len() == 1 && marks.contains(rest)))
    };
    if family("DDMMYY", "BCDNPS") || family("MMDDYY", "BCDNPS") || family("YYMMDD", "BCDNPS") {
        return Counts::Day;
    }
    if family("MMYY", "CDNPS") || family("YYMM", "CDNPS") {
        return Counts::Period(Frequency::Month);
    }
    if family("YYQ", "CDNPS") || family("YYQR", "CDNPS") {
        return Counts::Period(Frequency::Quarter);
    }
    match name {
        "DATE" | "DAY" | "DOWNAME" | "E8601DA" | "B8601DA" | "JULDAY" | "JULIAN" | "MONNAME"
        | "MONTH" | "QTR" | "QTRR" | "YEAR" | "WEEKDATE" | "WEEKDATX" | "WEEKDAY" | "WORDDATE"
        | "WORDDATX" | "MINGUO" | "NENGO" | "PDJULG" | "PDJULI" | "EURDFDD" | "EURDFDE"
        | "EURDFDN" | "EURDFDWN" | "EURDFMN" | "EURDFWDX" | "EURDFWKX" | "NLDATE" | "NLDATEL"
        | "NLDATEM" | "NLDATEMD" | "NLDATEMN" | "NLDATES" | "NLDATEW" | "NLDATEWN" | "NLDATEYR"
        | "NLDATEYW" => Counts::Day,
        "WEEKU" | "WEEKV" | "WEEKW" => Counts::Week,
        "MONYY" | "YYMON" | "EURDFMY" | "NLDATEYM" => Counts::Period(Frequency::Month),
        "NLDATEYQ" => Counts::Period(Frequency::Quarter),
        "DATETIME" | "DATEAMPM" | "MDYAMPM" | "E8601DT" | "E8601DN" | "E8601DX" | "E8601DZ"
        | "E8601LX" | "B8601DT" | "B8601DN" | "B8601DX" | "B8601DZ" | "B8601LX" | "DTDATE"
        | "DTMONYY" | "DTWKDATX" | "DTYEAR" | "DTYYQC" | "EURDFDT" | "NLDATM" | "NLDATMAP"
        | "NLDATMDT" | "NLDATML" | "NLDATMM" | "NLDATMMD" | "NLDATMMN" | "NLDATMS" | "NLDATMTM"
        | "NLDATMTZ" | "NLDATMW" | "NLDATMWN" | "NLDATMWZ" | "NLDATMYM" | "NLDATMYQ"
        | "NLDATMYR" | "NLDATMYW" | "NLDATMZ" => Counts::Moment,
        "TIME" | "TIMEAMPM" | "TOD" | "HHMM" | "HOUR" | "MMSS" | "E8601TM" | "E8601TZ"
        | "E8601TX" | "E8601LZ" | "B8601TM" | "B8601TZ" | "B8601TX" | "B8601LZ" | "NLTIME"
        | "NLTIMAP" | "STIMER" => Counts::Span,
        _ => Counts::Plain,
    }
}

/// A column, as the file describes it.
pub(crate) struct Variable {
    pub(crate) name: String,
    /// Its place in a row.
    pub(crate) offset: usize,
    pub(crate) width: usize,
    pub(crate) text: bool,
    /// The name of its format, or the empty text.
    pub(crate) format: String,
    pub(crate) format_width: u16,
    pub(crate) decimals: u16,
    pub(crate) label: String,
}

impl Variable {
    /// The format as SAS writes it: `DATE9.`, `F8.2`, `$12.`.
    fn format_text(&self) -> Option<String> {
        if self.format.is_empty() && self.format_width == 0 {
            return None;
        }
        let mut text = self.format.clone();
        if self.format_width != 0 {
            text.push_str(&self.format_width.to_string());
        }
        text.push('.');
        if self.decimals != 0 {
            text.push_str(&self.decimals.to_string());
        }
        Some(text)
    }
}

fn variables(
    file: &File<'_>,
    d: &Described<'_>,
    text: &Text<'_>,
) -> Result<Vec<Variable>, SasError> {
    let shape = file.shape;
    if !d.sized {
        return Err(damaged("no subheader gives the length of a row"));
    }
    // A page of rows holds them after its first bytes, its kind and its counts.
    let before = if shape.wide { 40 } else { 24 };
    if d.row_length > file.page - before {
        return Err(damaged("a row is longer than a page"));
    }
    let count = d
        .columns
        .ok_or_else(|| damaged("no subheader gives the number of columns"))?;
    let fewer = |held: usize| u64::try_from(held).is_ok_and(|held| held < count);
    if fewer(d.names.len()) || fewer(d.attributes.len()) {
        return Err(SasError::Damaged(format!(
            "the file says it has {count} columns, and gives names for {} and widths for {}",
            d.names.len(),
            d.attributes.len()
        )));
    }
    // The count is no more than the names, which the file holds.
    let count = count as usize;
    let mut variables: Vec<Variable> = Vec::with_capacity(count);
    let mut taken = std::collections::HashSet::with_capacity(count);
    for index in 0..count {
        let name = text.read(d.text(shape, d.names[index])?, || Place::Name(index))?;
        if !taken.insert(name.clone()) {
            return Err(SasError::RepeatedName(name));
        }
        let (offset, width, is_text) = d.attributes[index];
        if width == 0 || (!is_text && width > 8) {
            return Err(SasError::Damaged(format!(
                "the column {name} has a width it cannot have ({width} bytes)"
            )));
        }
        if offset
            .checked_add(width)
            .is_none_or(|end| end > d.row_length)
        {
            return Err(SasError::Damaged(format!(
                "the column {name} lies beyond the end of a row"
            )));
        }
        let shown = d.shown.get(index).copied().unwrap_or_default();
        let format = text.read(unpadded(d.text(shape, shown.format)?), || {
            Place::Format(name.clone())
        })?;
        let label = text.read(unpadded(d.text(shape, shown.label)?), || {
            Place::Label(name.clone())
        })?;
        variables.push(Variable {
            name,
            offset,
            width,
            text: is_text,
            format,
            format_width: shown.width,
            decimals: shown.decimals,
            label,
        });
    }
    Ok(variables)
}

// ----- the two packings -----

/// The bytes of a packed row, read from the front.
struct Packed<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Packed<'a> {
    fn left(&self) -> usize {
        self.bytes.len() - self.at
    }

    fn take(&mut self, length: usize) -> Result<&'a [u8], SasError> {
        if length > self.left() {
            return Err(damaged("a packed row ends inside one of its commands"));
        }
        let taken = &self.bytes[self.at..self.at + length];
        self.at += length;
        Ok(taken)
    }

    fn byte(&mut self) -> Result<usize, SasError> {
        Ok(usize::from(self.take(1)?[0]))
    }
}

/// Room in a row for `more` bytes, or the refusal.
fn room(into: &[u8], more: usize, length: usize) -> Result<(), SasError> {
    if more > length - into.len() {
        return Err(damaged("a packed row unpacks to more than a row"));
    }
    Ok(())
}

fn whole(into: &[u8], length: usize) -> Result<(), SasError> {
    if into.len() != length {
        return Err(damaged("a packed row unpacks to less than a row"));
    }
    Ok(())
}

/// A row packed by run lengths, unpacked into `into`. A command is one byte: its higher
/// half says what to do and its lower half is part of a count. It copies the bytes that
/// follow it, or writes one byte many times: a `@`, a blank, a zero, or the byte that
/// follows.
fn run_lengths(packed: &[u8], into: &mut Vec<u8>, length: usize) -> Result<(), SasError> {
    into.clear();
    let mut packed = Packed {
        bytes: packed,
        at: 0,
    };
    while packed.left() > 0 {
        let first = packed.byte()?;
        let low = first & 15;
        let (copy, insert, byte) = match first >> 4 {
            0 => ((low << 8) + packed.byte()? + 64, 0, 0),
            1 => ((low << 8) + packed.byte()? + 64 + 4096, 0, 0),
            2 => (low + 96, 0, 0),
            4 => {
                let count = (low << 8) + packed.byte()? + 18;
                (0, count, packed.byte()? as u8)
            }
            5 => (0, (low << 8) + packed.byte()? + 17, b'@'),
            6 => (0, (low << 8) + packed.byte()? + 17, b' '),
            7 => (0, (low << 8) + packed.byte()? + 17, 0),
            8 => (low + 1, 0, 0),
            9 => (low + 17, 0, 0),
            10 => (low + 33, 0, 0),
            11 => (low + 49, 0, 0),
            12 => (0, low + 3, packed.byte()? as u8),
            13 => (0, low + 2, b'@'),
            14 => (0, low + 2, b' '),
            15 => (0, low + 2, 0),
            _ => return Err(damaged("a packed row holds a command that is not known")),
        };
        room(into, copy + insert, length)?;
        into.extend_from_slice(packed.take(copy)?);
        into.resize(into.len() + insert, byte);
    }
    whole(into, length)
}

/// A row packed by the scheme of Ross, unpacked into `into`. Sixteen bits come before each
/// sixteen items and say of each whether it is one byte as it stands or a command. A command
/// writes one byte many times, or copies a stretch from earlier in the row, which may run on
/// into what it is writing.
fn ross(packed: &[u8], into: &mut Vec<u8>, length: usize) -> Result<(), SasError> {
    into.clear();
    let mut packed = Packed {
        bytes: packed,
        at: 0,
    };
    while packed.left() >= 2 {
        let bits = (packed.byte()? << 8) + packed.byte()?;
        for item in 0..16 {
            if packed.left() == 0 {
                break;
            }
            if bits & (0x8000 >> item) == 0 {
                room(into, 1, length)?;
                into.push(packed.byte()? as u8);
                continue;
            }
            let marker = packed.byte()?;
            let after = packed.byte()?;
            let low = marker & 15;
            match marker >> 4 {
                0 => {
                    room(into, 3 + low, length)?;
                    into.resize(into.len() + 3 + low, after as u8);
                }
                1 => {
                    let count = 19 + low + after * 16;
                    let byte = packed.byte()? as u8;
                    room(into, count, length)?;
                    into.resize(into.len() + count, byte);
                }
                high => {
                    let count = if high == 2 { 16 + packed.byte()? } else { high };
                    let back = 3 + low + after * 16;
                    if back > into.len() {
                        return Err(damaged(
                            "a packed row copies from before the start of the row",
                        ));
                    }
                    room(into, count, length)?;
                    for _ in 0..count {
                        into.push(into[into.len() - back]);
                    }
                }
            }
        }
    }
    whole(into, length)
}

// ----- the rows -----

/// The values of a column, as they are gathered.
pub(crate) enum Gathered {
    /// A missing number is a NaN.
    Numbers(Vec<f64>),
    /// The text of every row, one after another, and where each ends.
    Texts { all: String, ends: Vec<i64> },
}

/// The special missing value a missing number is, by the third of its bytes from the most
/// significant: 0 for `._`, and 1 to 26 for `.A` to `.Z`. SAS writes the complement of a
/// small number there, and some writers the complement of the character.
pub(crate) fn special(third: u8) -> Option<u32> {
    match third {
        0xFF | 0xA0 => Some(0),
        0xE4..=0xFD => Some(1 + u32::from(0xFD - third)),
        0xA5..=0xBE => Some(1 + u32::from(0xBE - third)),
        _ => None,
    }
}

/// The rows of a file as they are read.
struct Rows<'v> {
    variables: &'v [Variable],
    big: bool,
    columns: Vec<Gathered>,
    met: Vec<Met>,
    /// For each column the special missing values it holds, one bit for each.
    seen: Vec<u32>,
    read: u64,
}

impl Rows<'_> {
    fn take(&mut self, row: &[u8], text: &Text<'_>) -> Result<(), SasError> {
        for (index, variable) in self.variables.iter().enumerate() {
            let stored = &row[variable.offset..variable.offset + variable.width];
            match &mut self.columns[index] {
                Gathered::Numbers(values) => {
                    // A narrow number keeps the most significant bytes of a double.
                    let mut eight = [0u8; 8];
                    let (value, third) = if self.big {
                        eight[..variable.width].copy_from_slice(stored);
                        (f64::from_be_bytes(eight), eight[2])
                    } else {
                        eight[8 - variable.width..].copy_from_slice(stored);
                        (f64::from_le_bytes(eight), eight[5])
                    };
                    if value.is_nan()
                        && let Some(which) = special(third)
                    {
                        self.met[index].special += 1;
                        self.seen[index] |= 1 << which;
                    }
                    values.push(value);
                }
                Gathered::Texts { all, ends } => {
                    if !text.push(unpadded(stored), all) {
                        return Err(SasError::Text(Place::Value {
                            column: variable.name.clone(),
                            row: ends.len() - 1,
                        }));
                    }
                    ends.push(all.len() as i64);
                }
            }
        }
        self.read += 1;
        Ok(())
    }
}

/// Every row of the file, and how the rows were found to be packed.
fn gather<'v>(
    file: &File<'_>,
    d: &Described<'_>,
    variables: &'v [Variable],
    text: &Text<'_>,
) -> Result<(Rows<'v>, Packing), SasError> {
    let shape = file.shape;
    let length = d.row_length;
    // The packing is named where the row size subheader points, or in the first block of
    // text.
    let named = match unpadded(d.text(shape, d.packing).unwrap_or_default()) {
        [] => d
            .blocks
            .first()
            .and_then(|block| block.get(shape.word() + 12..shape.word() + 20))
            .unwrap_or_default(),
        name => name,
    };
    let mut packing = match named {
        b"SASYZCR2" => Packing::Ross,
        b"SASYZCRL" => Packing::RunLength,
        _ => Packing::Plain,
    };
    let mut rows = Rows {
        variables,
        big: shape.big,
        columns: variables
            .iter()
            .map(|variable| {
                if variable.text {
                    Gathered::Texts {
                        all: String::new(),
                        ends: vec![0],
                    }
                } else {
                    Gathered::Numbers(Vec::new())
                }
            })
            .collect(),
        met: vec![Met::default(); variables.len()],
        seen: vec![0; variables.len()],
        read: 0,
    };
    // A table without columns has no rows to read.
    if variables.is_empty() || d.rows == 0 {
        return Ok((rows, packing));
    }
    let mut unpacked = Vec::new();
    walk(file, |part| {
        match part {
            Part::Sub {
                data, packed: 4, ..
            } => {
                if packing == Packing::Ross {
                    ross(data, &mut unpacked, length)?;
                } else {
                    // A packed row in a file that names no packing is packed by run
                    // lengths.
                    packing = Packing::RunLength;
                    run_lengths(data, &mut unpacked, length)?;
                }
                rows.take(&unpacked, text)?;
            }
            Part::Sub { data, kind, .. } => {
                if kind_of(shape, data, kind) != Kind::Row {
                    return Ok(true);
                }
                if data.len() != length {
                    return Err(damaged(
                        "a row among the packed rows is not of the length of a row",
                    ));
                }
                rows.take(data, text)?;
            }
            Part::Rows {
                data,
                mixed,
                blocks,
            } => {
                let held = if mixed { d.mixed } else { blocks as u64 };
                let count = held.min(d.rows - rows.read) as usize;
                if count.checked_mul(length).is_none_or(|all| all > data.len()) {
                    return Err(damaged(
                        "a page says it holds more rows than it has room for",
                    ));
                }
                for row in data.chunks_exact(length).take(count) {
                    rows.take(row, text)?;
                }
            }
        }
        Ok(rows.read < d.rows)
    })?;
    if rows.read != d.rows {
        return Err(SasError::Damaged(format!(
            "the file says it has {} rows and holds {}",
            d.rows, rows.read
        )));
    }
    Ok((rows, packing))
}

// ----- the columns -----

/// The whole days from 1970 and the part of a day of days counted from 1960.
fn day_of(days: f64) -> Option<(i32, f64)> {
    let whole = days.floor();
    let day = whole - DAYS_TO_1970 as f64;
    if !(f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&day) {
        return None;
    }
    Some((day as i32, days - whole))
}

fn numbers_column(variable: &Variable, values: Vec<f64>, met: &mut Met) -> Column {
    match counts(&variable.format) {
        Counts::Plain => {
            let whole = variable.decimals == 0
                && values
                    .iter()
                    .all(|v| v.is_nan() || (v.fract() == 0.0 && v.abs() <= WHOLE_MOST));
            let mut missing = Missing::new();
            let at: Vec<usize> = (0..values.len())
                .filter(|row| values[*row].is_nan())
                .collect();
            missing.append(values.len(), &at);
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
        shown @ (Counts::Day | Counts::Week) => {
            met.week_as_day = shown == Counts::Week;
            Column::dates(values.iter().map(|days| {
                if days.is_nan() {
                    return None;
                }
                let Some((day, into)) = day_of(*days) else {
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
            // The whole seconds are exact; the part of a second is rounded to the
            // microsecond.
            let whole = seconds.floor();
            let micros = ((seconds - whole) * 1e6).round();
            let from_1970 = whole - DAYS_TO_1970 as f64 * DAY;
            let moment = from_1970 * 1e6 + micros;
            if !moment.is_finite() || moment.abs() >= 9.2e18 {
                met.beyond += 1;
                return None;
            }
            Some(from_1970 as i64 * 1_000_000 + micros as i64)
        })),
        Counts::Span => Column::durations(values.iter().map(|seconds| {
            if seconds.is_nan() {
                return None;
            }
            let whole = seconds.floor();
            let micros = ((seconds - whole) * 1e6).round();
            if !whole.is_finite() || whole.abs() >= 9.2e12 {
                met.beyond += 1;
                return None;
            }
            Some(whole as i64 * 1_000_000 + micros as i64)
        })),
        Counts::Period(frequency) => {
            let counts: Vec<Option<i64>> = values
                .iter()
                .map(|days| {
                    if days.is_nan() {
                        return None;
                    }
                    let Some((day, into)) = day_of(*days) else {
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

/// The special missing values a column holds, as `missing_codes` keeps them: `._` first and
/// then the letters, which is the order SAS sorts them in.
fn missing_codes(seen: u32) -> Vec<String> {
    (0..27u8)
        .filter(|which| seen & (1 << which) != 0)
        .map(|which| match which {
            0 => "._".to_owned(),
            letter => format!(".{}", char::from(b'A' + letter - 1)),
        })
        .collect()
}

pub(crate) fn column(variable: &Variable, gathered: Gathered, seen: u32, met: &mut Met) -> Column {
    let mut made = match gathered {
        Gathered::Numbers(values) => numbers_column(variable, values, met),
        Gathered::Texts { all, ends } => {
            let rows = ends.len() - 1;
            let mut missing = Missing::new();
            missing.append(rows, &[]);
            Column::strs_from_parts(all, ends, missing)
                .unwrap_or_else(|| Column::missing(ColumnType::Str, rows))
        }
    };
    if !variable.label.is_empty() {
        made = made.with_entry(MetadataKey::Label, variable.label.as_str());
    }
    if let Some(format) = variable.format_text() {
        made = made.with_entry(MetadataKey::Format, format);
    }
    let codes = missing_codes(seen);
    if !codes.is_empty() {
        made = made.with_entry(MetadataKey::MissingCodes, format_json_strings(&codes));
    }
    made
}

/// A file read: its table, and what the reading met. `decode` reads the file's text where
/// the caller names its encoding or the file names one that is not read here.
pub fn read(bytes: &[u8], decode: Option<Decode<'_>>) -> Result<Read, SasError> {
    let file = open(bytes)?;
    let how = written(file.code);
    if decode.is_none() {
        match how {
            Written::Other(name) => return Err(SasError::Encoding(name.to_owned())),
            Written::Unknown(code) => return Err(SasError::UnknownEncoding(code)),
            Written::Utf8 | Written::Latin | Written::Latin1 | Written::Ascii => {}
        }
    }
    let text = Text { decode, how };
    let d = described(&file)?;
    let variables = variables(&file, &d, &text)?;
    let (rows, packing) = gather(&file, &d, &variables, &text)?;
    let mut met = rows.met;
    let mut columns = Vec::with_capacity(variables.len());
    for (((variable, gathered), seen), met) in variables
        .iter()
        .zip(rows.columns)
        .zip(rows.seen)
        .zip(&mut met)
    {
        columns.push((variable.name.clone(), column(variable, gathered, seen, met)));
    }
    let table =
        Table::new(columns).map_err(|_| damaged("the columns of the file do not make a table"))?;
    let label = unpadded(d.text(file.shape, d.label)?);
    Ok(Read {
        table,
        facts: Facts {
            table: text.read(file.name, || Place::TableName)?,
            label: text.read(label, || Place::TableLabel)?,
            release: String::from_utf8_lossy(file.release).into_owned(),
            packing,
            big_endian: file.shape.big,
            wide: file.shape.wide,
            encoding: how.name().map(str::to_owned),
            met,
            formats: variables
                .iter()
                .map(|variable| variable.format.clone())
                .collect(),
        },
    })
}

/// The bytes the rows of a file take once they are unpacked: the number of rows the file
/// says it has, times the length of a row. The reading holds a file to both, so its rows
/// take no more. Rows that are not packed take no more than the file does; packed rows
/// may take much more, and a caller with a limit asks this before it reads.
pub fn row_bytes(bytes: &[u8]) -> Result<u64, SasError> {
    let file = open(bytes)?;
    let d = described(&file)?;
    Ok(d.rows.saturating_mul(d.row_length as u64))
}

/// The columns of a file and their types. A number is an Int where every value is whole, so
/// the rows are read to say which.
pub fn schema(
    bytes: &[u8],
    decode: Option<Decode<'_>>,
) -> Result<Vec<(String, ColumnType)>, SasError> {
    let read = read(bytes, decode)?;
    Ok(read
        .table
        .columns()
        .map(|(name, column)| (name.to_owned(), column.ty()))
        .collect())
}
