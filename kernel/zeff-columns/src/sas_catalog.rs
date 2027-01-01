//! The value labels of a SAS catalogue of formats, `.sas7bcat` (Language Reference,
//! section 6.1; release 0.12.0, step 9d).
//!
//! SAS keeps the formats a user defines apart from the data. A format is a table of values,
//! each with the label shown for it, and a data file names the format of a column and holds
//! no more of it. The formats lie in a catalogue, a file of its own.
//!
//! A catalogue begins with the header of a data file, which says it is a catalogue, and
//! goes on in pages of one size. The second page holds an index, and a later page that
//! begins as the index does carries it on. An entry of the index gives the page and the
//! place where a block begins. A block is a chain of pieces: each piece says where the next
//! lies and how long it is itself, and the pieces joined are one format. A format holds its
//! name, a count of the values it has room for and of those it has, an entry for each value
//! that says which label is its own, and then the labels one after another.
//!
//! A number stands as eight bytes, the most significant first whatever the file, changed so
//! that the bytes sort as the numbers do: a number of nought or more has its sign bit set,
//! and a number below nought has every bit turned over. A missing value is among those
//! below nought, `._` first, then `.`, then `.A` to `.Z`. A text stands in sixteen bytes,
//! padded with blanks.
//!
//! SAS publishes nothing of this layout. It is read here as R's `haven` reads it, and the
//! tests hold the reading to `haven` on catalogues a script lays out
//! (`tests/reference/sas_build.py`). A format that gives one label to a range of values is
//! read as `haven` reads it, as the label of one value.
//!
//! Every length and place the file gives is held to the bytes that are there before anything
//! is taken, and all the formats together may take no more room than the file has, so a
//! file cut at any byte, or with any byte changed, is refused or read and never stops the
//! engine. Nothing here opens a file.

use crate::dta_read::Decode;
use crate::sas_read::{self, File, Place, SasError, Text, Written, damaged, unpadded};

/// The place in a file of the eight bytes that say what the file holds.
const KIND: std::ops::Range<usize> = 156..164;

/// The page that holds the index, counted from 0.
const INDEX_PAGE: usize = 1;

/// The first of the later pages that may carry the index on.
const LATER_PAGES: usize = 3;

/// Where the entries begin on a page that carries the index on.
const LATER_ENTRIES: usize = 16;

/// The bytes a format has before its values, at the least.
const FORMAT_LEAST: usize = 106;

/// The bytes of a text value.
const TEXT_VALUE: usize = 16;

/// A value that has a label.
#[derive(Debug, Clone, PartialEq)]
pub enum Code {
    Number(f64),
    /// A missing value: `None` for `.`, 0 for `._`, and 1 to 26 for `.A` to `.Z`.
    Missing(Option<u32>),
    Text(String),
}

impl Code {
    /// The code as `value_labels` keeps it: `1`, `-2.5`, `.`, `._`, `.A`, or the text.
    pub fn text(&self) -> String {
        match self {
            Code::Number(number) if *number == 0.0 => "0".to_owned(),
            Code::Number(number) => format!("{number}"),
            Code::Missing(None) => ".".to_owned(),
            Code::Missing(Some(0)) => "._".to_owned(),
            Code::Missing(Some(letter)) => {
                format!(".{}", char::from(b'A' + (*letter as u8).clamp(1, 26) - 1))
            }
            Code::Text(text) => text.clone(),
        }
    }
}

/// A format: its name, which begins with `$` where its values are text, and each value
/// with its label, in the order the format numbers them.
#[derive(Debug, Clone, PartialEq)]
pub struct Format {
    pub name: String,
    pub labels: Vec<(Code, String)>,
}

/// A catalogue read.
#[derive(Debug, Clone, PartialEq)]
pub struct Catalogue {
    /// The formats, in the order their blocks lie in the file.
    pub formats: Vec<Format>,
    /// The encoding of the text, by the number the file gives; `None` where the number is
    /// not known.
    pub encoding: Option<String>,
}

impl Catalogue {
    /// The format of the name given, whatever the case of its letters. `text` says that
    /// the column that names it holds text: some files leave the `$` off the name of such
    /// a column's format.
    pub fn format(&self, name: &str, text: bool) -> Option<&Format> {
        let find = |name: &str| {
            self.formats
                .iter()
                .find(|format| format.name.eq_ignore_ascii_case(name))
        };
        if text && !name.starts_with('$') {
            return find(&format!("${name}"));
        }
        find(name)
    }
}

/// Whether the bytes begin as a SAS catalogue does.
pub fn begins(bytes: &[u8]) -> bool {
    sas_read::begins(bytes) && bytes.get(KIND) == Some(b"CATALOG ".as_slice())
}

/// The name of the encoding a catalogue gives by a number, where the number is known.
pub fn encoding_named(bytes: &[u8]) -> Option<&'static str> {
    sas_read::encoding_named(bytes)
}

/// A catalogue read: its formats. `decode` reads the file's text where the caller names
/// its encoding or the file names one that is not read here.
pub fn read(bytes: &[u8], decode: Option<Decode<'_>>) -> Result<Catalogue, SasError> {
    let file = sas_read::open(bytes)?;
    if !begins(bytes) {
        return Err(SasError::NotACatalogue);
    }
    let how = sas_read::written(file.code);
    if decode.is_none() {
        match how {
            Written::Other(name) => return Err(SasError::Encoding(name.to_owned())),
            Written::Unknown(code) => return Err(SasError::UnknownEncoding(code)),
            Written::Utf8 | Written::Latin | Written::Latin1 | Written::Ascii => {}
        }
    }
    let text = Text { decode, how };
    let mut begin = Vec::new();
    let wide = if file.shape.wide { 144 } else { 0 };
    if let Some(page) = page(&file, INDEX_PAGE) {
        let from = 856 + wide + 2 * file.gap;
        index(&file, page.get(from..).unwrap_or(&[]), &mut begin);
    }
    for at in LATER_PAGES..file.pages {
        let Some(page) = page(&file, at) else { break };
        if page[LATER_ENTRIES..].starts_with(b"XLSR") {
            index(&file, &page[LATER_ENTRIES..], &mut begin);
        }
    }
    begin.sort_unstable();
    begin.dedup();
    let mut formats = Vec::new();
    // The room left for the formats: together they take no more than the file has.
    let mut room = bytes.len();
    for (page, place) in begin {
        let block = block(&file, page, place, &mut room)?;
        if let Some(format) = format(&file, &block, &text, formats.len())? {
            formats.push(format);
        }
    }
    Ok(Catalogue {
        formats,
        encoding: how.name().map(str::to_owned),
    })
}

/// The page at the position given, from 0. A page is at least 64 bytes long.
fn page<'a>(file: &File<'a>, at: usize) -> Option<&'a [u8]> {
    let from = at.checked_mul(file.page)?.checked_add(file.header)?;
    file.bytes.get(from..from.checked_add(file.page)?)
}

/// The entries of a piece of the index, each added to `begin` as the page, counted from 1,
/// and the place on it where a block begins.
fn index(file: &File<'_>, mut entries: &[u8], begin: &mut Vec<(u64, u16)>) {
    let shape = file.shape;
    let (more, kind_more) = if shape.wide { (72, 24) } else { (0, 0) };
    let length = 212 + more + file.gap;
    let kind = 50 + kind_more + file.gap;
    while entries.len() >= length {
        // Some entries stand eight bytes further on than the last one ended.
        if !entries.starts_with(b"XLSR") {
            entries = &entries[8..];
        }
        if !entries.starts_with(b"XLSR") {
            return;
        }
        // An entry of this kind is one that holds a format.
        if entries[kind] == b'O' {
            let found = if shape.wide {
                shape.count(entries, 8).zip(shape.u16(entries, 16))
            } else {
                shape
                    .u32(entries, 4)
                    .map(u64::from)
                    .zip(shape.u16(entries, 8))
            };
            if let Some(found) = found {
                begin.push(found);
            }
        }
        entries = entries.get(length..).unwrap_or(&[]);
    }
}

/// The pieces of the block that begins on `page`, counted from 1, at `place`, joined. A
/// block that begins nowhere is empty.
fn block(
    file: &File<'_>,
    mut page: u64,
    mut place: u16,
    room: &mut usize,
) -> Result<Vec<u8>, SasError> {
    let shape = file.shape;
    let (head, next_place, length) = if shape.wide { (32, 8, 10) } else { (16, 4, 6) };
    let beyond = || damaged("a piece of a format lies beyond the end of the catalogue");
    let mut all = Vec::new();
    // A chain that comes back on itself would never end: each piece has bytes of its own
    // before what it holds, so a file has no more pieces than it has room for those.
    let mut pieces = 0usize;
    while page > 0 && place > 0 && page <= file.pages as u64 {
        pieces += 1;
        if pieces > file.bytes.len() / head {
            return Err(damaged("the pieces of a format go round in a ring"));
        }
        let at = usize::try_from(page - 1)
            .ok()
            .and_then(|page| page.checked_mul(file.page))
            .and_then(|at| at.checked_add(file.header))
            .and_then(|at| at.checked_add(usize::from(place)))
            .ok_or_else(beyond)?;
        let link = file.bytes.get(at..).ok_or_else(beyond)?;
        let (Some(next), Some(next_at), Some(held)) = (
            shape.u32(link, 0),
            shape.u16(link, next_place),
            shape.u16(link, length),
        ) else {
            return Err(beyond());
        };
        let piece = link
            .get(head..head + usize::from(held))
            .ok_or_else(beyond)?;
        if piece.len() > *room {
            return Err(damaged(
                "the formats of the catalogue take more room than the file has",
            ));
        }
        *room -= piece.len();
        all.extend_from_slice(piece);
        page = u64::from(next);
        place = next_at;
    }
    Ok(all)
}

/// The format a block holds, or `None` where the block is too short to hold one. `at` is
/// the position the format would have among those read.
fn format(
    file: &File<'_>,
    block: &[u8],
    text: &Text<'_>,
    at: usize,
) -> Result<Option<Format>, SasError> {
    if block.len() < FORMAT_LEAST {
        return Ok(None);
    }
    let shape = file.shape;
    let flags = shape.u16(block, 2).unwrap_or(0);
    // Four bytes more before the counts, and twenty before the values, in some formats.
    let mut pad = if flags & 0x08 != 0 { 4 } else { 0 };
    let (room, held, values, long_name) = if shape.wide {
        (
            shape.count(block, 42 + pad),
            shape.count(block, 50 + pad),
            FORMAT_LEAST + 32,
            0x20,
        )
    } else {
        (
            shape.u32(block, 38 + pad).map(u64::from),
            shape.u32(block, 42 + pad).map(u64::from),
            FORMAT_LEAST,
            0x80,
        )
    };
    let mut name = text.read(unpadded(&block[8..16]), || Place::CatalogueFormat(at))?;
    let none = |name: String| {
        Ok(Some(Format {
            name,
            labels: Vec::new(),
        }))
    };
    if pad != 0 {
        pad += 16;
    }
    // A name longer than eight characters stands whole before the values.
    if flags & long_name != 0 {
        let Some(long) = block.get(values + pad..values + pad + 32) else {
            return none(name);
        };
        name = text.read(unpadded(long), || Place::CatalogueFormat(at))?;
        pad += 32;
    }
    let (Some(values), Some(room), Some(held)) = (block.get(values + pad..), room, held) else {
        return none(name);
    };
    if held == 0 {
        return none(name);
    }
    let labels = labels(file, values, room, held, text, &name)?;
    Ok(Some(Format { name, labels }))
}

/// The values of a format with their labels. `values` begins at the first entry; the
/// format has room for `room` values and holds `held`.
fn labels(
    file: &File<'_>,
    values: &[u8],
    room: u64,
    held: u64,
    text: &Text<'_>,
    name: &str,
) -> Result<Vec<(Code, String)>, SasError> {
    let shape = file.shape;
    let short = || damaged("the values of a format run beyond the format");
    // An entry is six bytes at the least, so a count beyond these is of no format.
    let most = (values.len() / 6) as u64;
    if room > most {
        return Err(short());
    }
    if held > room {
        return Err(damaged("a format counts more values than it has room for"));
    }
    let (room, held) = (room as usize, held as usize);
    // Where the entry of each label begins: the entries stand in the order of their values,
    // and each says which label is its own.
    let mut entries = vec![0usize; held];
    let mut at = 0usize;
    for entry in 0..room {
        let length = usize::from(shape.u16(values, at + 2).ok_or_else(short)?);
        if entry < held {
            let label = shape.u32(values, at + 10 + file.gap).ok_or_else(short)? as usize;
            *entries.get_mut(label).ok_or_else(|| {
                damaged("a value of a format names a label beyond those the format has")
            })? = at;
        }
        at += 6 + length;
    }
    let is_text = name.starts_with('$');
    let mut labels = Vec::with_capacity(held);
    // The labels follow the entries, one after another.
    let mut label_at = at;
    for entry in entries {
        let code = if is_text {
            let length = 6 + usize::from(shape.u16(values, entry + 2).ok_or_else(short)?);
            let end = entry + length;
            let value = end
                .checked_sub(TEXT_VALUE)
                .filter(|from| *from >= entry)
                .and_then(|from| values.get(from..end))
                .ok_or_else(short)?;
            Code::Text(text.read(unpadded(value), || Place::CatalogueValue(name.to_owned()))?)
        } else {
            let eight: [u8; 8] = values
                .get(entry + 22..entry + 30)
                .and_then(|eight| eight.try_into().ok())
                .ok_or_else(short)?;
            number(eight)
        };
        let length = usize::from(shape.u16(values, label_at + 8).ok_or_else(short)?);
        let label = values
            .get(label_at + 10..label_at + 10 + length)
            .ok_or_else(short)?;
        let label = text.read(unpadded(label), || Place::CatalogueLabel(name.to_owned()))?;
        labels.push((code, label));
        label_at += 11 + length;
    }
    Ok(labels)
}

/// The number eight bytes of a format stand for.
fn number(eight: [u8; 8]) -> Code {
    const SIGN: u64 = 1 << 63;
    let bits = u64::from_be_bytes(eight);
    // A special missing value: the two first bytes empty, the third saying which, and
    // every bit of the rest set.
    if bits | 0x0000_FF00_0000_0000 == 0x0000_FFFF_FFFF_FFFF {
        return Code::Missing(match eight[2] {
            0 => Some(0),
            letter @ 2..=27 => Some(u32::from(letter) - 1),
            _ => None,
        });
    }
    let value = if bits & SIGN != 0 {
        f64::from_bits(bits & !SIGN)
    } else {
        f64::from_bits(!bits)
    };
    if value.is_nan() {
        Code::Missing(None)
    } else {
        Code::Number(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(value: f64) -> [u8; 8] {
        let bits = value.to_bits();
        let bits = if bits >> 63 == 1 {
            !bits
        } else {
            bits | (1 << 63)
        };
        bits.to_be_bytes()
    }

    #[test]
    fn a_number_is_read_back_from_the_bytes_that_sort_as_numbers_do() {
        let numbers = [
            f64::MIN,
            -1e300,
            -100.0,
            -2.0,
            -0.1,
            -1e-300,
            -f64::MIN_POSITIVE,
            0.0,
            f64::MIN_POSITIVE,
            1e-300,
            0.1,
            1.0,
            1.5,
            100.0,
            1e300,
            f64::MAX,
        ];
        for pair in numbers.windows(2) {
            assert!(kept(pair[0]) < kept(pair[1]), "{pair:?}");
        }
        for value in numbers {
            assert_eq!(number(kept(value)), Code::Number(value), "{value}");
        }
        // Nought below nought is nought.
        assert_eq!(number(kept(-0.0)).text(), "0");
        assert_eq!(number(kept(0.0)).text(), "0");
    }

    #[test]
    fn a_missing_value_is_read_by_its_third_byte() {
        let special = |third: u8| number([0, 0, third, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]);
        assert_eq!(special(0), Code::Missing(Some(0)));
        assert_eq!(special(1), Code::Missing(None));
        assert_eq!(special(2), Code::Missing(Some(1)));
        assert_eq!(special(27), Code::Missing(Some(26)));
        assert_eq!(special(28), Code::Missing(None));
        assert_eq!(special(0xFF), Code::Missing(None));
        assert_eq!(special(0).text(), "._");
        assert_eq!(special(1).text(), ".");
        assert_eq!(special(2).text(), ".A");
        assert_eq!(special(27).text(), ".Z");
        // They sort below every number, in the order SAS gives them.
        assert!([0, 0, 27, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF] < kept(f64::MIN));
        // Another pattern that is no number is a missing value.
        assert_eq!(
            number((f64::NAN.to_bits() | (1 << 63)).to_be_bytes()),
            Code::Missing(None)
        );
        assert_eq!(number([0xFF; 8]), Code::Missing(None));
        assert_eq!(
            number([0, 0, 2, 0xFF, 0xFF, 0xFF, 0xFF, 0xFE]),
            Code::Missing(None)
        );
    }

    #[test]
    fn a_code_is_written_as_the_frame_keeps_it() {
        assert_eq!(Code::Number(1.0).text(), "1");
        assert_eq!(Code::Number(-2.5).text(), "-2.5");
        assert_eq!(Code::Number(0.1).text(), "0.1");
        assert_eq!(Code::Text("Y".to_owned()).text(), "Y");
        assert_eq!(Code::Missing(Some(40)).text(), ".Z");
    }
}
