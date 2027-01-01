//! A SAS transport file, `.xpt`, read as a table (Language Reference, sections 4.3 and 6.1;
//! release 0.12.0, step 9b).
//!
//! A transport file is written in records of 80 characters. Three records say it is a
//! library, and the tables follow one after another. A table is two records that head it,
//! two that give its name, its label and when it was written, a record that says how many
//! columns it has, the description of each column in 140 bytes (136 where a VAX wrote the
//! file), a record that heads the rows, and the rows with nothing between them. Each part
//! is filled with blanks to a whole record.
//!
//! Version 5 holds names of 8 characters and labels of 40. Version 8 holds a name of 32
//! characters in a place of its own, and after the columns a list of the labels longer
//! than 40 characters and of the formats whose names are longer than 8.
//!
//! A number is written as the IBM mainframes wrote it: a sign, a power of sixteen and 56
//! bits of fraction, the most significant byte first, of which a column narrower than
//! eight bytes keeps the first, two at the least. A double has room for 53 bits, so a number is read as the
//! double nearest to it, a tie going to the even one. A missing value is a first byte
//! that is `.`, `_` or a capital letter, with nothing after it.
//!
//! The file names no encoding. Its text is read as UTF-8 where all of it is UTF-8, and as
//! Windows-1252 otherwise; the caller may give a decoder.
//!
//! The first table is read, or the one the caller names, and the names of all are given. A column is read by its kind
//! and the name of its format, as [`crate::sas_read`] reads a data file. A file of version
//! 5 does not say how many rows it has, so the empty rows at its end that the blanks
//! filling the last record could be are not rows.
//!
//! Every length and place the file gives is held to the bytes that are there before
//! anything is taken, so a file cut at any byte, or with any byte changed, is refused or
//! read and never stops the engine. Nothing here opens a file.

use crate::column::ColumnType;
use crate::dta_read::Decode;
use crate::sas_read::{
    Gathered, Met, Place, SasError, Text, Variable, Written, column, damaged, unpadded,
};
use crate::table::Table;

/// The length of a record.
const RECORD: usize = 80;

/// What the reading of a file met.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    /// The name of the table read, as the file gives it.
    pub table: String,
    /// The label of the table, or the empty text.
    pub label: String,
    /// The version of the format: 5 or 8.
    pub version: u8,
    /// The release of SAS that wrote the table, as the file gives it.
    pub release: String,
    /// The names of the tables the file holds, in the file's order.
    pub tables: Vec<String>,
    /// The encoding the text was read in, where no decoder was given: `utf-8` or
    /// `windows-1252`.
    pub encoding: Option<String>,
    /// One entry for each column, in the file's order.
    pub met: Vec<Met>,
    /// The name of the format of each column, as the file gives it, or the empty text.
    pub formats: Vec<String>,
}

/// A file read.
#[derive(Debug, Clone)]
pub struct Read {
    pub table: Table,
    pub facts: Facts,
}

/// The kind of a record that heads a part of the file, and the thirty characters of
/// numbers that follow it.
fn heading(record: &[u8]) -> Option<(&[u8], &[u8])> {
    (record.len() >= RECORD
        && record.starts_with(b"HEADER RECORD*******")
        && &record[28..48] == b"HEADER RECORD!!!!!!!")
        .then(|| (&record[20..28], &record[48..78]))
}

fn record(bytes: &[u8], at: usize) -> Option<&[u8]> {
    bytes.get(at..at.checked_add(RECORD)?)
}

/// Whether the bytes begin as a SAS transport file does.
pub fn begins(bytes: &[u8]) -> bool {
    record(bytes, 0)
        .and_then(heading)
        .is_some_and(|(kind, _)| kind == b"LIBRARY " || kind == b"LIBV8   ")
}

/// A whole number written in digits, with nothing else.
fn digits(text: &[u8]) -> Option<usize> {
    if text.is_empty() || !text.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(text).ok()?.parse().ok()
}

fn blank(bytes: &[u8]) -> bool {
    bytes.iter().all(|byte| *byte == b' ')
}

fn be16(bytes: &[u8], at: usize) -> usize {
    usize::from(u16::from_be_bytes([bytes[at], bytes[at + 1]]))
}

/// A column as the file describes it, its texts not yet read.
struct Raw<'a> {
    /// The number the file gives the column, by which a longer label finds it.
    number: usize,
    text: bool,
    width: usize,
    name: &'a [u8],
    label: &'a [u8],
    format: &'a [u8],
    format_width: u16,
    decimals: u16,
}

/// A table of a file, as the file lays it out.
struct Member<'a> {
    eight: bool,
    label: &'a [u8],
    release: &'a [u8],
    columns: Vec<Raw<'a>>,
    /// The bytes from the first row to the end of the table.
    rows: &'a [u8],
    /// The number of rows, where the file says it.
    said: Option<usize>,
}

/// The name of a table, from the first of the two records that describe it.
fn name_of(described: &[u8], eight: bool) -> &[u8] {
    if eight {
        &described[8..40]
    } else {
        &described[8..16]
    }
}

/// Where each table of the file begins, and its name. A table begins at every record that
/// says so, and the first stands after the three records of the library.
fn tables(bytes: &[u8]) -> Result<Vec<(usize, &[u8])>, SasError> {
    if !begins(bytes) {
        return Err(SasError::NotSas);
    }
    let first = 3 * RECORD;
    if bytes.len() < first {
        return Err(SasError::Cut("header"));
    }
    if bytes.len() == first {
        return Err(damaged("the file holds no table"));
    }
    let mut found = Vec::new();
    let mut at = first;
    while let Some(here) = record(bytes, at) {
        match heading(here) {
            Some((kind @ (b"MEMBER  " | b"MEMBV8  "), _)) => {
                let described = record(bytes, at + 2 * RECORD).ok_or(SasError::Cut("table"))?;
                found.push((at, name_of(described, kind == b"MEMBV8  ")));
            }
            _ if at == first => {
                return Err(damaged("the record that begins a table is not there"));
            }
            _ => {}
        }
        at += RECORD;
    }
    if found.is_empty() {
        return Err(SasError::Cut("table"));
    }
    Ok(found)
}

/// Whether a piece of less than a record is the beginning of the record that begins a
/// table, in either version.
fn begins_a_table(piece: &[u8]) -> bool {
    const BEGINNINGS: [&[u8]; 2] = [
        b"HEADER RECORD*******MEMBER  HEADER RECORD!!!!!!!",
        b"HEADER RECORD*******MEMBV8  HEADER RECORD!!!!!!!",
    ];
    !piece.is_empty()
        && BEGINNINGS
            .iter()
            .any(|whole| whole.starts_with(piece) || piece.starts_with(whole))
}

/// The table that begins at `at`, in a file that ends where the table does.
fn member(bytes: &[u8], at: usize) -> Result<Member<'_>, SasError> {
    let part = |k: usize| record(bytes, at + k * RECORD).ok_or(SasError::Cut("table"));
    let (eight, numbers) = match heading(part(0)?) {
        Some((b"MEMBER  ", numbers)) => (false, numbers),
        Some((b"MEMBV8  ", numbers)) => (true, numbers),
        _ => return Err(damaged("the record that begins a table is not there")),
    };
    let size = match digits(&numbers[25..30]) {
        Some(size @ (136 | 140)) => size,
        other => {
            return Err(SasError::Damaged(format!(
                "the description of a column has a length that is not known ({} bytes)",
                other.unwrap_or(0)
            )));
        }
    };
    if !matches!(heading(part(1)?), Some((b"DSCRPTR " | b"DSCPTV8 ", _))) {
        return Err(damaged(
            "the record that begins the description of a table is not there",
        ));
    }
    let first = part(2)?;
    let second = part(3)?;
    let release = if eight {
        &first[48..56]
    } else {
        &first[24..32]
    };
    let counted = match heading(part(4)?) {
        Some((b"NAMESTR " | b"NAMSTV8 ", numbers)) => numbers,
        _ => {
            return Err(damaged(
                "the record that says how many columns a table has is not there",
            ));
        }
    };
    // The number of columns stands in four digits. A file of version 8 may give it in six,
    // and nothing in the record says which; the right one leads to a record that heads the
    // long labels or the rows.
    let described = at + 5 * RECORD;
    let leads = |count: usize| -> Option<usize> {
        let end =
            described.checked_add(count.checked_mul(size)?.checked_next_multiple_of(RECORD)?)?;
        matches!(
            heading(record(bytes, end)?),
            Some((b"OBS     " | b"OBSV8   " | b"LABELV8 " | b"LABELV9 ", _))
        )
        .then_some(end)
    };
    let four = digits(&counted[6..10]);
    let six = if eight { digits(&counted[6..12]) } else { None };
    let Some((count, mut at)) = [four, six]
        .into_iter()
        .flatten()
        .find_map(|count| Some((count, leads(count)?)))
    else {
        // Too few bytes for the columns the record gives and the record that heads what
        // follows them, or a number that leads nowhere.
        let fits = four.is_some_and(|count| {
            count
                .checked_mul(size)
                .and_then(|all| all.checked_next_multiple_of(RECORD))
                .and_then(|all| all.checked_add(described + RECORD))
                .is_some_and(|end| end <= bytes.len())
        });
        return Err(if four.is_some() && !fits {
            SasError::Cut("columns")
        } else {
            damaged("the number of columns the file gives does not lead to its rows")
        });
    };
    let mut columns = Vec::with_capacity(count);
    for index in 0..count {
        let d = &bytes[described + index * size..described + (index + 1) * size];
        let text = match be16(d, 0) {
            1 => false,
            2 => true,
            other => {
                return Err(SasError::Damaged(format!(
                    "a column is of a kind that is not known (number {other})"
                )));
            }
        };
        let long = unpadded(&d[88..120]);
        columns.push(Raw {
            number: be16(d, 6),
            text,
            width: be16(d, 4),
            name: if eight && !long.is_empty() {
                long
            } else {
                &d[8..16]
            },
            label: &d[16..56],
            format: &d[56..64],
            format_width: be16(d, 64) as u16,
            decimals: be16(d, 66) as u16,
        });
    }
    // The labels too long for the description of a column, and in the fuller form the
    // names of formats too long for it: one after another, the last record filled with
    // blanks.
    let fuller = match heading(&bytes[at..at + RECORD]) {
        Some((b"LABELV8 ", _)) => Some(false),
        Some((b"LABELV9 ", _)) => Some(true),
        _ => None,
    };
    if let Some(fuller) = fuller {
        at += RECORD;
        loop {
            let whole = at % RECORD == 0;
            if whole
                && matches!(
                    record(bytes, at).and_then(heading),
                    Some((b"OBS     " | b"OBSV8   ", _))
                )
            {
                break;
            }
            let boundary = at.next_multiple_of(RECORD);
            if !whole && bytes.get(at..boundary).is_some_and(blank) {
                at = boundary;
                continue;
            }
            let head = if fuller { 10 } else { 6 };
            let lengths = bytes.get(at..at + head).ok_or(SasError::Cut("labels"))?;
            let number = be16(lengths, 0);
            let mut texts = [&bytes[..0]; 3];
            let mut from = at + head;
            for (which, text) in texts.iter_mut().enumerate() {
                if which == 2 && !fuller {
                    break;
                }
                let length = be16(lengths, 2 + 2 * which);
                *text = bytes
                    .get(from..from + length)
                    .ok_or(SasError::Cut("labels"))?;
                from += length;
            }
            if fuller {
                // The name of the format the column is read by, which is not kept.
                from += be16(lengths, 8);
            }
            let Some(column) = columns.iter_mut().find(|column| column.number == number) else {
                return Err(SasError::Damaged(format!(
                    "a long label is given for a column the file does not have (number {number})"
                )));
            };
            let [name, label, format] = texts;
            if !name.is_empty() {
                column.name = name;
            }
            if !label.is_empty() {
                column.label = label;
            }
            if !format.is_empty() {
                column.format = format;
            }
            at = from;
        }
    }
    // The record that heads the rows. Where its numbers are written with blanks before
    // them, the first is the number of rows.
    let numbers = heading(&bytes[at..at + RECORD]).map_or(&[b'0'; 30][..], |(_, numbers)| numbers);
    let rows_said = &numbers[..15];
    let said = if rows_said.contains(&b' ') {
        digits(rows_said.trim_ascii_start())
    } else {
        None
    };
    let from = at + RECORD;
    Ok(Member {
        eight,
        label: &second[32..72],
        release,
        columns,
        rows: &bytes[from..],
        said,
    })
}

/// The number an IBM double names, as the double nearest to it, a tie going to the even
/// one. The fraction is a whole number of 56 bits, which the conversion to a double rounds
/// so, and the power of two it is multiplied by changes nothing: the least is 2 to the
/// power -312 and the greatest 2 to the power 252, both far inside what a double holds.
fn ibm(eight: [u8; 8]) -> f64 {
    let fraction = u64::from_be_bytes(eight) & 0x00FF_FFFF_FFFF_FFFF;
    let power = 4 * (i64::from(eight[0] & 0x7F) - 64) - 56;
    let scale = f64::from_bits(((1023 + power) as u64) << 52);
    let size = fraction as f64 * scale;
    if eight[0] & 0x80 != 0 { -size } else { size }
}

/// What a number of the file is: a number, the missing value, or one of the special
/// missing values, 0 for `._` and 1 to 26 for `.A` to `.Z`.
enum Held {
    Number(f64),
    Missing,
    Special(u32),
}

fn held(stored: &[u8]) -> Held {
    let mut eight = [0u8; 8];
    eight[..stored.len()].copy_from_slice(stored);
    if eight[1..].iter().any(|byte| *byte != 0) {
        return Held::Number(ibm(eight));
    }
    match eight[0] {
        b'.' => Held::Missing,
        b'_' => Held::Special(0),
        letter @ b'A'..=b'Z' => Held::Special(1 + u32::from(letter - b'A')),
        // Nought, whatever power it is given.
        _ => Held::Number(0.0),
    }
}

/// A file read: the table of the name given, or the first, and what the reading met. A
/// name is known whatever the case of its letters. `decode` reads the file's text where the
/// caller names its encoding.
pub fn read(
    bytes: &[u8],
    table: Option<&str>,
    decode: Option<Decode<'_>>,
) -> Result<Read, SasError> {
    let found = tables(bytes)?;
    let which = match table {
        None => 0,
        Some(wanted) => found
            .iter()
            .position(|(_, name)| unpadded(name).eq_ignore_ascii_case(wanted.as_bytes()))
            .ok_or_else(|| SasError::NoTable {
                wanted: wanted.to_owned(),
                held: found
                    .iter()
                    .map(|(_, name)| String::from_utf8_lossy(unpadded(name)).into_owned())
                    .collect(),
            })?,
    };
    let end = found.get(which + 1).map_or(bytes.len(), |(next, _)| *next);
    let member = member(&bytes[..end], found[which].0)?;
    // The columns stand one after another in a row.
    let mut length = 0usize;
    let mut places = Vec::with_capacity(member.columns.len());
    for raw in &member.columns {
        places.push(length);
        length += raw.width;
    }
    // The rows begin at the beginning of a record. Where less than a record is left at
    // the end and it begins as the record that begins a table does, the file ends inside
    // that record, and is not read: the piece would otherwise be rows wherever it fills
    // them.
    let over = member.rows.len() % RECORD;
    if begins_a_table(&member.rows[member.rows.len() - over..]) {
        return Err(SasError::Cut("table"));
    }
    let available = member.rows.len().checked_div(length).unwrap_or(0);
    let row = |index: usize| &member.rows[index * length..(index + 1) * length];
    // Without a number of rows, the empty rows at the end that the blanks filling the last
    // record could be are not rows.
    let mut counted = available;
    while counted > 0
        && (counted - 1) * length + RECORD > member.rows.len()
        && blank(row(counted - 1))
    {
        counted -= 1;
    }
    let count = match member.said {
        None => {
            if !blank(&member.rows[available * length..]) {
                return Err(SasError::Cut("rows"));
            }
            counted
        }
        Some(said) if length == 0 => {
            if said != 0 {
                return Err(SasError::Damaged(format!(
                    "the file says it has {said} rows and holds 0"
                )));
            }
            0
        }
        Some(said) => {
            if said > available || !blank(&member.rows[said * length..]) {
                return Err(SasError::Damaged(format!(
                    "the file says it has {said} rows and holds {counted}"
                )));
            }
            said
        }
    };
    // The file names no encoding: UTF-8 where every text of it is UTF-8.
    let how = if decode.is_some() {
        Written::Latin
    } else {
        let utf8 = |text: &[u8]| std::str::from_utf8(unpadded(text)).is_ok();
        let described = member
            .columns
            .iter()
            .all(|raw| utf8(raw.name) && utf8(raw.label) && utf8(raw.format));
        let cells = || {
            (0..count).all(|index| {
                let row = row(index);
                member
                    .columns
                    .iter()
                    .zip(&places)
                    .filter(|(raw, _)| raw.text)
                    .all(|(raw, place)| utf8(&row[*place..*place + raw.width]))
            })
        };
        let named = found.iter().all(|(_, name)| utf8(name));
        if named && utf8(member.label) && described && cells() {
            Written::Utf8
        } else {
            Written::Latin
        }
    };
    let text = Text { decode, how };
    let mut variables = Vec::with_capacity(member.columns.len());
    let mut taken = std::collections::HashSet::new();
    for (index, (raw, place)) in member.columns.iter().zip(&places).enumerate() {
        let name = text.read(unpadded(raw.name), || Place::Name(index))?;
        if !taken.insert(name.clone()) {
            return Err(SasError::RepeatedName(name));
        }
        // A number of one byte could not be told from a missing value.
        if raw.width == 0 || (!raw.text && !(2..=8).contains(&raw.width)) {
            return Err(SasError::Damaged(format!(
                "the column {name} has a width it cannot have ({} bytes)",
                raw.width
            )));
        }
        let format = text.read(unpadded(raw.format), || Place::Format(name.clone()))?;
        let label = text.read(unpadded(raw.label), || Place::Label(name.clone()))?;
        variables.push(Variable {
            name,
            offset: *place,
            width: raw.width,
            text: raw.text,
            format,
            format_width: raw.format_width,
            decimals: raw.decimals,
            label,
        });
    }
    let mut met = vec![Met::default(); variables.len()];
    let mut seen = vec![0u32; variables.len()];
    let mut gathered: Vec<Gathered> = variables
        .iter()
        .map(|variable| {
            if variable.text {
                Gathered::Texts {
                    all: String::new(),
                    ends: vec![0],
                }
            } else {
                Gathered::Numbers(Vec::with_capacity(count))
            }
        })
        .collect();
    for index in 0..count {
        let row = row(index);
        for (at, variable) in variables.iter().enumerate() {
            let stored = &row[variable.offset..variable.offset + variable.width];
            match &mut gathered[at] {
                Gathered::Numbers(values) => values.push(match held(stored) {
                    Held::Number(value) => value,
                    Held::Missing => f64::NAN,
                    Held::Special(which) => {
                        met[at].special += 1;
                        seen[at] |= 1 << which;
                        f64::NAN
                    }
                }),
                Gathered::Texts { all, ends } => {
                    if !text.push(unpadded(stored), all) {
                        return Err(SasError::Text(Place::Value {
                            column: variable.name.clone(),
                            row: index,
                        }));
                    }
                    ends.push(all.len() as i64);
                }
            }
        }
    }
    let mut columns = Vec::with_capacity(variables.len());
    for (((variable, gathered), seen), met) in
        variables.iter().zip(gathered).zip(seen).zip(&mut met)
    {
        columns.push((variable.name.clone(), column(variable, gathered, seen, met)));
    }
    let table =
        Table::new(columns).map_err(|_| damaged("the columns of the file do not make a table"))?;
    let mut tables = Vec::with_capacity(found.len());
    for (_, name) in &found {
        tables.push(text.read(unpadded(name), || Place::TableName)?);
    }
    Ok(Read {
        table,
        facts: Facts {
            table: tables[which].clone(),
            label: text.read(unpadded(member.label), || Place::TableLabel)?,
            version: if member.eight { 8 } else { 5 },
            release: String::from_utf8_lossy(unpadded(member.release)).into_owned(),
            tables,
            encoding: decode.is_none().then(|| {
                if how == Written::Utf8 {
                    "utf-8".to_owned()
                } else {
                    "windows-1252".to_owned()
                }
            }),
            met,
            formats: variables
                .iter()
                .map(|variable| variable.format.clone())
                .collect(),
        },
    })
}

/// The columns of a table of a file and their types. A number is an Int where every value
/// is whole, so the rows are read to say which.
pub fn schema(
    bytes: &[u8],
    table: Option<&str>,
    decode: Option<Decode<'_>>,
) -> Result<Vec<(String, ColumnType)>, SasError> {
    let read = read(bytes, table, decode)?;
    Ok(read
        .table
        .columns()
        .map(|(name, column)| (name.to_owned(), column.ty()))
        .collect())
}
