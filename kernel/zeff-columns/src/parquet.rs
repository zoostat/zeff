//! Parquet files read into the column store (Language Reference, section 6.1; Engine and
//! Project Specification, section 8.7).
//!
//! The Parquet crate gives a file's columns as Arrow arrays with an Arrow schema, the one the
//! writer left in the file where it left one (R's `arrow`, `pyarrow` and Zeff do) and one made
//! from the Parquet types otherwise. From there a Parquet file is read as an Arrow file is,
//! by the same code of this crate (`ipc`, `foreign`): a column Zeff wrote comes back as it was,
//! and a column of another tool is read by its Arrow type. The Parquet crate is used here and
//! nowhere else, as Arrow is (risk R6).
//!
//! The file's bytes are given, and nothing here opens a file. Only the columns asked for are
//! unpacked.

use crate::column::ColumnType;
use crate::foreign::Change;
use crate::ipc::{
    FileContents, IpcError, chosen_columns, contents_from_batches, places_of, schema_columns,
    schema_names,
};
use crate::readers;
use arrow_array::cast::AsArray;
use arrow_array::types::Int32Type;
use arrow_array::{
    Array, ArrayRef, DictionaryArray, Int32Array, RecordBatch, RecordBatchReader, StringArray,
};
use arrow_schema::{DataType, Field, FieldRef, Schema, SchemaRef};
use bytes::Bytes;
use parquet::arrow::ProjectionMask;
use parquet::arrow::arrow_reader::{
    ArrowReaderMetadata, ArrowReaderOptions, ParquetRecordBatchReaderBuilder,
};
use parquet::basic::{Compression, Encoding, Type as PhysicalType};
use parquet::column::page::{Page, PageReader};
use parquet::errors::ParquetError;
use parquet::file::metadata::{ColumnChunkMetaData, ParquetMetaData, ParquetMetaDataReader};
use parquet::file::reader::{ChunkReader, Length};
use parquet::file::serialized_reader::SerializedPageReader;
use std::collections::HashMap;
use std::sync::Arc;

/// The bytes of a file as the Parquet crate is given them: a read that asks for bytes past
/// the end of the file fails, where a read from plain bytes gives none and goes on.
///
/// The crate reads the head of a page from the place the footer names to the end of the
/// file. Where a damaged head says that a list of 2,147,483,647 values follows, the crate
/// passes over them one at a time, and takes a read that gives nothing for a value passed
/// over: the fuzz target of the reader met a file of 15,008 bytes that kept the engine at
/// work for 52 seconds before it was refused (release 0.11.0, step 66). No head of a whole
/// file reaches past the end of the file, so the first such read is the refusal.
#[derive(Clone)]
struct Whole(Bytes);

/// What [`Whole`] is read through.
struct ToTheEnd(bytes::buf::Reader<Bytes>);

impl std::io::Read for ToTheEnd {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        match self.0.read(buffer)? {
            0 if !buffer.is_empty() => Err(std::io::ErrorKind::UnexpectedEof.into()),
            read => Ok(read),
        }
    }
}

impl Length for Whole {
    fn len(&self) -> u64 {
        self.0.len() as u64
    }
}

impl ChunkReader for Whole {
    type T = ToTheEnd;

    fn get_read(&self, start: u64) -> parquet::errors::Result<ToTheEnd> {
        self.0.get_read(start).map(ToTheEnd)
    }

    fn get_bytes(&self, start: u64, length: usize) -> parquet::errors::Result<Bytes> {
        self.0.get_bytes(start, length)
    }
}

/// A Parquet file begins and ends with these four bytes.
const MARK: &[u8; 4] = b"PAR1";
/// A file whose footer is encrypted begins and ends with these.
const ENCRYPTED_MARK: &[u8; 4] = b"PARE";
/// After the footer come its length, in four bytes, and the mark.
const TAIL: usize = 8;

/// Why a Parquet file was not read.
#[derive(Debug, Clone, PartialEq)]
pub enum ReadError {
    /// The bytes do not begin and end as a Parquet file does.
    NotParquet,
    /// The file is encrypted, in its footer or in a column asked for.
    Encrypted,
    /// The file breaks off, or its footer or a page is not what the format says. The text is
    /// the Parquet crate's.
    Damaged(String),
    /// A column asked for is packed in a way this engine does not unpack.
    Compression(&'static str),
    /// What the kernel's reader of Arrow columns refuses: a type with no home in Zeff, a
    /// value out of range, a name twice, a column asked for that the file does not have.
    Columns(IpcError),
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotParquet => f.write_str("not a Parquet file"),
            Self::Encrypted => f.write_str("the file is encrypted"),
            Self::Damaged(detail) => write!(f, "not a whole Parquet file: {detail}"),
            Self::Compression(name) => write!(f, "packed with {name}, which is not unpacked"),
            Self::Columns(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for ReadError {}

/// What a Parquet file says of itself in its footer, without its data.
#[derive(Debug, Clone, PartialEq)]
pub struct FileFacts {
    /// Every column of the file, in the file's order, with the Zeff type it is read as.
    pub columns: Vec<(String, ColumnType)>,
    /// The rows of the file.
    pub rows: usize,
    /// The program that wrote the file, in its own words.
    pub written_by: Option<String>,
    /// The ways the file's columns are packed, each once, in the order first met.
    pub packed_with: Vec<&'static str>,
}

/// A Parquet file read: the table of the columns asked for, what reading changed in them, and
/// what the file says of itself.
#[derive(Debug, Clone, PartialEq)]
pub struct Contents {
    pub contents: FileContents,
    /// The number of columns the file has, of which the table holds those asked for.
    pub columns_in_file: usize,
    pub written_by: Option<String>,
    pub packed_with: Vec<&'static str>,
}

/// The name of a way of packing, as its own tools write it.
fn packing(compression: Compression) -> Option<&'static str> {
    match compression {
        Compression::UNCOMPRESSED => None,
        Compression::SNAPPY => Some("Snappy"),
        Compression::GZIP(_) => Some("gzip"),
        Compression::LZO => Some("LZO"),
        Compression::BROTLI(_) => Some("Brotli"),
        Compression::LZ4 | Compression::LZ4_RAW => Some("LZ4"),
        Compression::ZSTD(_) => Some("zstd"),
    }
}

/// An error of the Parquet crate, told apart where the crate's own words allow.
fn refusal(error: &ParquetError) -> ReadError {
    let text = error.to_string();
    if text.contains("ncrypt") {
        ReadError::Encrypted
    } else {
        ReadError::Damaged(text)
    }
}

/// Whether the bytes begin and end as a Parquet file does. It costs nothing, so the engine
/// built for the browser asks it before it asks the readers' file anything.
fn marked(bytes: &[u8]) -> Result<(), ReadError> {
    let begins = bytes.get(..MARK.len());
    let ends = bytes
        .len()
        .checked_sub(MARK.len())
        .and_then(|at| bytes.get(at..));
    if begins == Some(ENCRYPTED_MARK) || ends == Some(ENCRYPTED_MARK) {
        return Err(ReadError::Encrypted);
    }
    if begins != Some(MARK) {
        return Err(ReadError::NotParquet);
    }
    if ends != Some(MARK) || bytes.len() < MARK.len() + TAIL {
        return Err(ReadError::Damaged(
            "the file does not end as a Parquet file does".to_owned(),
        ));
    }
    Ok(())
}

/// The footer of the file, decoded from the file's last bytes alone.
fn footer(bytes: &[u8]) -> Result<ParquetMetaData, ReadError> {
    marked(bytes)?;
    let length_at = bytes.len() - TAIL;
    let mut four = [0u8; 4];
    four.copy_from_slice(&bytes[length_at..length_at + 4]);
    let length = u32::from_le_bytes(four) as usize;
    let start = length_at
        .checked_sub(length)
        .filter(|start| *start >= MARK.len())
        .ok_or_else(|| {
            ReadError::Damaged(format!(
                "the footer is said to be {length} bytes long, which is more than the file holds"
            ))
        })?;
    let footer = &bytes[start..length_at];
    // The Parquet crate makes room for as many row groups as the footer says before it
    // reads one, and for as many children as a group of the schema says, and it passes over
    // a list of truth values one at a time with no byte read. The footer is walked first as
    // the crate will read it, and each of these is held to the bytes of the footer. The
    // crate builds the schema by a function that calls itself for each level of nesting, to
    // no limit, so the walk counts the levels too.
    match crate::thrift::footer_stops(footer) {
        Some(crate::thrift::Stop::Vast) => {
            return Err(ReadError::Damaged(FOOTER_VAST.to_owned()));
        }
        Some(crate::thrift::Stop::Deep) => {
            return Err(ReadError::Damaged(SCHEMA_DEEP.to_owned()));
        }
        Some(crate::thrift::Stop::Unreadable) | None => {}
    }
    ParquetMetaDataReader::decode_metadata(footer).map_err(|e| refusal(&e))
}

/// What a file is refused with where its footer says it holds more than its bytes can be: a
/// list of more items than the bytes after it, a group of more columns than the schema has
/// left, or more truth values than the footer has bytes.
pub const FOOTER_VAST: &str = "the footer says it holds more than its bytes can be";

/// What a file is refused with where its schema nests columns in more than 64 groups, one
/// inside the other. The Parquet crate builds a schema with no limit to its depth, and a
/// schema thousands of levels deep stopped the engine where it stood (step 7d).
pub const SCHEMA_DEEP: &str = "the schema nests its columns more than 64 groups deep";

/// What a file is refused with where a text column holds a value that is not UTF-8. The
/// Parquet crate checks the text of a column only where the Parquet schema marks it as text;
/// where the mark is gone and the Arrow schema the file carries still says text, the crate
/// gives the bytes as text, unchecked in a release build (in a test build it checks them and
/// stops, and the stop is caught and reported as a damaged page).
pub const TEXT_NOT_UTF8: &str = "a text column holds bytes that are not UTF-8";

/// What a file is refused with where a column the Parquet crate gave is not as its type
/// lays it out in any other way: a dictionary whose values are bytes where its type says
/// text, which is what the crate makes of a column of levels that the Parquet schema no
/// longer marks as text. A file so damaged was read, a level of a category was two bytes
/// that are no character, and the working copy of the table could not be read back (step
/// 7e).
pub const COLUMN_NOT_AS_TYPED: &str =
    "a column holds values that are not of the type the file gives it";

/// Holds a batch the Parquet crate gave to what Arrow asks of one: every value of every
/// column, at any depth and in the values of a dictionary, is as its type lays it out, and a
/// text is UTF-8 value by value. It is the check a working copy meets when it is read back,
/// so a table that passes can be kept. On a file of five million rows with two columns of
/// text it adds about a quarter to the time the crate takes, less than the copy that is
/// then made of each text.
fn held_as_arrow(batch: &RecordBatch) -> Result<(), ReadError> {
    for column in batch.columns() {
        column.to_data().validate_full().map_err(|error| {
            // Arrow names a type in its words, `Utf8` among them, so the fault is told by
            // the words Rust has for bytes that are no text, which Arrow passes on in each
            // of its own.
            let no_text = error.to_string().contains("utf-8");
            ReadError::Damaged(
                if no_text {
                    TEXT_NOT_UTF8
                } else {
                    COLUMN_NOT_AS_TYPED
                }
                .to_owned(),
            )
        })?;
    }
    Ok(())
}

/// The footer with the Arrow schema the columns are read by.
fn described(bytes: &[u8]) -> Result<ArrowReaderMetadata, ReadError> {
    let metadata = Arc::new(footer(bytes)?);
    ArrowReaderMetadata::try_new(metadata, ArrowReaderOptions::new()).map_err(|e| refusal(&e))
}

/// The ways the chosen columns of the file are packed. `roots` holds, for each root column of
/// the file, whether it is read; `None` reads all.
fn packed_with(metadata: &ParquetMetaData, roots: Option<&[bool]>) -> Vec<&'static str> {
    let schema = metadata.file_metadata().schema_descr();
    let mut names = Vec::new();
    for group in metadata.row_groups() {
        for (leaf, chunk) in group.columns().iter().enumerate() {
            let read = roots.is_none_or(|roots| {
                roots
                    .get(schema.get_column_root_idx(leaf))
                    .copied()
                    .unwrap_or(false)
            });
            if let Some(name) = packing(chunk.compression()).filter(|_| read)
                && !names.contains(&name)
            {
                names.push(name);
            }
        }
    }
    names
}

/// The rows a footer counts.
fn rows(metadata: &ParquetMetaData) -> Result<usize, ReadError> {
    usize::try_from(metadata.file_metadata().num_rows()).map_err(|_| {
        ReadError::Damaged("the footer gives a number of rows that no file has".to_owned())
    })
}

/// The result of `reading`, with a stop inside the Parquet crate turned into a refusal.
///
/// The crate refuses nearly every file that is not as the format says. On a few damaged
/// pages it stops instead, at a count that points outside a buffer (the kernel's own test
/// changes one byte of a file at every place and meets it). A damaged file is the user's to
/// hear of as a damaged file, and not as a fault of the engine, so the stop is caught here.
/// Nothing outlives the reading but its result, so nothing is left half done. In the
/// browser's build a stop cannot be caught. There the readers are a file of their own, which
/// ends at the stop, and the host tells the engine, which says the same words
/// (`crate::readers`).
fn or_damaged<T>(reading: impl FnOnce() -> Result<T, ReadError>) -> Result<T, ReadError> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(reading))
        .unwrap_or_else(|_| Err(ReadError::Damaged(readers::STOPPED.to_owned())))
}

/// Whether this build has its readers apart, in the readers' file of the browser's build.
/// The four questions below are then asked of that file, and none of the reader is linked
/// into the engine's own file.
const APART: bool = cfg!(feature = "readers-apart");

/// What the file says of itself, from its footer alone. None of the data is touched.
pub fn facts(bytes: &[u8]) -> Result<FileFacts, ReadError> {
    if APART {
        marked(bytes)?;
        return readers::parquet_facts(bytes);
    }
    facts_here(bytes)
}

/// The names of the file's columns, in its order, from its footer alone. A column of a type
/// Zeff has none for is named like any other, since it is only refused when it is read.
pub fn names(bytes: &[u8]) -> Result<Vec<String>, ReadError> {
    if APART {
        marked(bytes)?;
        return readers::parquet_names(bytes);
    }
    names_here(bytes)
}

/// The names and types of the columns `columns` names, in the order it names them, from the
/// footer alone.
pub fn schema_columns_asked(
    bytes: &[u8],
    columns: &[String],
) -> Result<Vec<(String, ColumnType)>, ReadError> {
    if APART {
        marked(bytes)?;
        return readers::parquet_schema(bytes, columns);
    }
    schema_columns_asked_here(bytes, columns)
}

/// [`facts`] by the reader of this file: what the native engine and the readers' file run.
pub(crate) fn facts_here(bytes: &[u8]) -> Result<FileFacts, ReadError> {
    or_damaged(|| facts_of(bytes))
}

/// [`names`] by the reader of this file.
pub(crate) fn names_here(bytes: &[u8]) -> Result<Vec<String>, ReadError> {
    or_damaged(|| Ok(schema_names(described(bytes)?.schema())))
}

/// [`schema_columns_asked`] by the reader of this file.
pub(crate) fn schema_columns_asked_here(
    bytes: &[u8],
    columns: &[String],
) -> Result<Vec<(String, ColumnType)>, ReadError> {
    or_damaged(|| chosen_columns(described(bytes)?.schema(), columns).map_err(ReadError::Columns))
}

fn facts_of(bytes: &[u8]) -> Result<FileFacts, ReadError> {
    let described = described(bytes)?;
    let metadata = described.metadata();
    Ok(FileFacts {
        columns: schema_columns(described.schema()).map_err(ReadError::Columns)?,
        rows: rows(metadata)?,
        written_by: metadata.file_metadata().created_by().map(str::to_owned),
        packed_with: packed_with(metadata, None),
    })
}

/// Whether an encoding is that of values written as places in a dictionary.
fn of_dictionary(encoding: Encoding) -> bool {
    matches!(
        encoding,
        Encoding::PLAIN_DICTIONARY | Encoding::RLE_DICTIONARY
    )
}

/// The dictionary one row group keeps for a column of text: the values of its dictionary
/// page, in the page's order, or `None` where the column has no such page there. Only that
/// page is unpacked.
fn dictionary_of(
    file: &Arc<Whole>,
    chunk: &ColumnChunkMetaData,
    rows: usize,
) -> Result<Option<Vec<String>>, ReadError> {
    if chunk.dictionary_page_offset().is_none() && !chunk.encodings().any(of_dictionary) {
        return Ok(None);
    }
    let mut pages =
        SerializedPageReader::new(file.clone(), chunk, rows, None).map_err(|e| refusal(&e))?;
    let Some(Page::DictionaryPage {
        buf, num_values, ..
    }) = pages.get_next_page().map_err(|e| refusal(&e))?
    else {
        return Ok(None);
    };
    // Each value is its length, in four bytes, and then its bytes.
    let damaged = || ReadError::Damaged("a dictionary page is not as the format says".to_owned());
    let mut values = Vec::new();
    let mut rest: &[u8] = &buf;
    for _ in 0..num_values {
        let (length, after) = rest.split_first_chunk::<4>().ok_or_else(damaged)?;
        let length = u32::from_le_bytes(*length) as usize;
        let (value, after) = after.split_at_checked(length).ok_or_else(damaged)?;
        values.push(
            std::str::from_utf8(value)
                .map_err(|_| damaged())?
                .to_owned(),
        );
        rest = after;
    }
    Ok(Some(values))
}

/// Refuses a file one of whose dictionary pages says it holds more values than its bytes
/// can be (release 0.11.0, step 66). The Parquet crate makes room for as many values as
/// the head of the page says before it reads one, so a damaged number there, which can be
/// up to 4,294,967,295, asked for tens of gigabytes: the fuzz target of the reader met a
/// file of a few thousand bytes that asked for 14. Each value of a dictionary takes a
/// known least number of bytes, so the page's own length bounds the number. Only the
/// dictionary pages of the columns read are unpacked here, and they are small beside the
/// values that follow them.
fn dictionaries_fit(
    file: &Arc<Whole>,
    metadata: &ParquetMetaData,
    roots: Option<&[bool]>,
) -> Result<(), ReadError> {
    let schema = metadata.file_metadata().schema_descr();
    for group in metadata.row_groups() {
        let rows = usize::try_from(group.num_rows()).unwrap_or(0);
        for (leaf, chunk) in group.columns().iter().enumerate() {
            let read = roots.is_none_or(|roots| {
                roots
                    .get(schema.get_column_root_idx(leaf))
                    .copied()
                    .unwrap_or(false)
            });
            if !read
                || (chunk.dictionary_page_offset().is_none()
                    && !chunk.encodings().any(of_dictionary))
            {
                continue;
            }
            let mut pages = SerializedPageReader::new(file.clone(), chunk, rows, None)
                .map_err(|e| refusal(&e))?;
            let Some(Page::DictionaryPage {
                buf, num_values, ..
            }) = pages.get_next_page().map_err(|e| refusal(&e))?
            else {
                continue;
            };
            // The most values the bytes of the page can be: a Boolean is a bit, a number its
            // width, text and bytes four bytes of length at least, and bytes of a fixed
            // length that length.
            let bytes = buf.len() as u64;
            let most = match chunk.column_descr().physical_type() {
                PhysicalType::BOOLEAN => bytes.saturating_mul(8),
                PhysicalType::INT32 | PhysicalType::FLOAT | PhysicalType::BYTE_ARRAY => bytes / 4,
                PhysicalType::INT64 | PhysicalType::DOUBLE => bytes / 8,
                PhysicalType::INT96 => bytes / 12,
                PhysicalType::FIXED_LEN_BYTE_ARRAY => {
                    match u64::try_from(chunk.column_descr().type_length()) {
                        Ok(length) if length > 0 => bytes / length,
                        // Values of no bytes: one value is all a dictionary of them has.
                        _ => bytes.saturating_add(1),
                    }
                }
            };
            if u64::from(num_values) > most {
                return Err(ReadError::Damaged(DICTIONARY_SHORT.to_owned()));
            }
        }
    }
    Ok(())
}

/// What a file is refused with where a dictionary page says it holds more values than its
/// bytes can be.
pub const DICTIONARY_SHORT: &str = "a dictionary page says it holds more values than it has";

/// What a file is refused with where a page says it unpacks to more bytes than its packing
/// can give.
pub const PAGE_VAST: &str = "a page says it unpacks to more than it can hold";

/// What a file is refused with where the head of a page holds a list or a text that says it
/// is longer than the rest of the file.
pub const HEAD_VAST: &str = "the head of a page says it holds more than the file has";

/// The ratio past which a page packed with Brotli is unpacked once to be counted: the most
/// that the deflate of gzip gives for a byte, which data seldom reaches.
const COUNTED_FROM: u64 = 1_032;

/// The most bytes that `packed` bytes can unpack to, by the way they are packed, and `None`
/// for Brotli, whose form sets no bound of use: a few of its bytes can stand for 16
/// megabytes.
///
/// Snappy gives at most 64 bytes for one of its copies, deflate at most 1,032 bytes for a
/// byte, LZ4 at most 255, and zstd at most a block of 131,072 bytes for the three bytes
/// that head a block and the byte it repeats, as the reader of Arrow files counts it
/// (`ipc`).
fn most_unpacked(compression: Compression, packed: u64) -> Option<u64> {
    const BLOCK: u64 = 131_072;
    let most = |each: u64| Some(packed.saturating_mul(each));
    match compression {
        Compression::UNCOMPRESSED => Some(packed),
        Compression::SNAPPY => most(64),
        Compression::GZIP(_) => most(COUNTED_FROM),
        Compression::LZ4 | Compression::LZ4_RAW => most(255),
        Compression::ZSTD(_) => most(BLOCK / 3 + 1).map(|most| most.saturating_add(BLOCK)),
        Compression::BROTLI(_) => None,
        // Refused by name before any page is read.
        Compression::LZO => Some(u64::MAX),
    }
}

/// Whether bytes packed with Brotli unpack to the number of bytes said, counted by unpacking
/// them into no room at all. The Parquet crate refuses a page of any other length, after it
/// has made the room.
fn brotli_unpacks_to(packed: &[u8], said: u64) -> bool {
    use std::io::Read as _;
    let mut unpacker = brotli::Decompressor::new(packed, 4_096);
    let mut some = [0u8; 4_096];
    let mut unpacked: u64 = 0;
    loop {
        match unpacker.read(&mut some) {
            Ok(0) => return unpacked == said,
            Ok(read) => {
                unpacked += read as u64;
                if unpacked > said {
                    return false;
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return false,
        }
    }
}

/// Refuses a file one of whose pages says it unpacks to more bytes than its packing can
/// give, or whose head holds a list or a text that says it is longer than the rest of the
/// file (release 0.12.0, step 7a). The Parquet crate makes room for the bytes a page says it unpacks to before it
/// unpacks one, and that number can be up to 2,147,483,647: the nightly fuzzing of the
/// reader met files of four to six thousand bytes that asked for two gigabytes each. Every
/// way of packing gives at most so many bytes for each byte it is given, so the length of
/// the packed page bounds what it can say. Brotli alone has no bound of use, and a page of
/// its that says more than 1,032 times its bytes is unpacked once and counted.
///
/// A list in a field of the head that the crate does not know is passed over by it one item
/// at a time. A truth value takes no byte there, so a list that says it holds 2,147,483,647
/// of them keeps the crate at work for seconds with nothing read, and nothing to stop it.
/// Each item of a list is a byte or more as the format writes it, so a list of more items
/// than the file has bytes left is damage, and is refused here. So are the heads of a
/// column's pages that hold, between them, more such truth values than the column has bytes
/// (step 7c): without that, many short lists do what one long list did.
///
/// Only the heads of the pages are read here, each where the one before says the next
/// begins, as the Parquet crate finds them. A head or a column that the walk cannot follow
/// is left to the crate, which refuses it before it makes room. Every page of a column is
/// walked, also one after the last value the column is said to hold, which the crate would
/// not reach: a page that says what it cannot hold is damage wherever it lies.
fn pages_fit(
    bytes: &[u8],
    metadata: &ParquetMetaData,
    roots: Option<&[bool]>,
) -> Result<(), ReadError> {
    use crate::thrift::{Stop, page_head};
    /// The kind of a page that holds an index, which the Parquet crate passes over.
    const INDEX: i64 = 1;
    let schema = metadata.file_metadata().schema_descr();
    for group in metadata.row_groups() {
        for (leaf, chunk) in group.columns().iter().enumerate() {
            let read = roots.is_none_or(|roots| {
                roots
                    .get(schema.get_column_root_idx(leaf))
                    .copied()
                    .unwrap_or(false)
            });
            if !read {
                continue;
            }
            // Where the pages of the column begin and how many bytes they take, as the
            // Parquet crate finds them. A negative number there is the crate's to refuse.
            let start = chunk
                .dictionary_page_offset()
                .unwrap_or_else(|| chunk.data_page_offset());
            let (Ok(mut at), Ok(mut left)) = (
                usize::try_from(start),
                usize::try_from(chunk.compressed_size()),
            ) else {
                continue;
            };
            if at.checked_add(left).is_none_or(|end| end > bytes.len()) {
                continue;
            }
            // The truth values the heads of the column's pages may hold where they take no
            // byte: as many as the column has bytes.
            let mut free = left;
            while left > 0 {
                let head = match page_head(&bytes[at..]) {
                    Ok(head) => head,
                    // A list or a text that says it is longer than the rest of the file.
                    Err(Stop::Vast) => return Err(ReadError::Damaged(HEAD_VAST.to_owned())),
                    Err(Stop::Unreadable | Stop::Deep) => break,
                };
                if head.length > left {
                    break;
                }
                free = match free.checked_sub(head.passed) {
                    Some(free) => free,
                    None => return Err(ReadError::Damaged(HEAD_VAST.to_owned())),
                };
                at += head.length;
                left -= head.length;
                let (Ok(packed), Ok(unpacked)) =
                    (usize::try_from(head.packed), u64::try_from(head.unpacked))
                else {
                    break;
                };
                if packed > left {
                    break;
                }
                let page = &bytes[at..at + packed];
                at += packed;
                left -= packed;
                match head.kind {
                    INDEX => continue,
                    0 | 2 | 3 => {}
                    // A kind of page there is not: the crate refuses the head.
                    _ => break,
                }
                // The levels of a page of the second form are never packed, and the page
                // says whether the values after them are.
                let (levels, is_packed) = match head.second {
                    Some(second) => {
                        let levels = second
                            .definition
                            .checked_add(second.repetition)
                            .filter(|_| second.definition >= 0 && second.repetition >= 0)
                            .and_then(|levels| u64::try_from(levels).ok());
                        match levels {
                            Some(levels) => (levels, second.packed),
                            None => break,
                        }
                    }
                    None => (0, true),
                };
                if !is_packed || chunk.compression() == Compression::UNCOMPRESSED {
                    continue;
                }
                if levels > unpacked || levels > packed as u64 {
                    break;
                }
                let said = unpacked - levels;
                let values = &page[levels as usize..];
                let fits = match most_unpacked(chunk.compression(), values.len() as u64) {
                    Some(most) => said <= most,
                    None => {
                        said <= (values.len() as u64).saturating_mul(COUNTED_FROM)
                            || said == 0
                            || brotli_unpacks_to(values, said)
                    }
                };
                if !fits {
                    return Err(ReadError::Damaged(PAGE_VAST.to_owned()));
                }
            }
        }
    }
    Ok(())
}

/// Whether a field is a dictionary of text, which is how a file keeps a category.
fn text_dictionary(field: &Field) -> bool {
    matches!(field.data_type(), DataType::Dictionary(_, values)
        if matches!(**values, DataType::Utf8 | DataType::LargeUtf8))
}

/// The text each row of a dictionary column holds, `None` where the row is missing.
fn texts_of(array: &ArrayRef) -> Vec<Option<&str>> {
    let dictionary = array.as_any_dictionary();
    let values = dictionary.values();
    let rows = dictionary.keys();
    if values.is_empty() {
        return vec![None; rows.len()];
    }
    let places = dictionary.normalized_keys();
    let small = values.as_string_opt::<i32>();
    let large = values.as_string_opt::<i64>();
    (0..rows.len())
        .map(|row| {
            let place = places[row];
            if rows.is_null(row) || values.is_null(place) {
                return None;
            }
            small
                .map(|texts| texts.value(place))
                .or_else(|| large.map(|texts| texts.value(place)))
        })
        .collect()
}

/// The place of a level among the levels, which a category counts in 32 bits.
fn place_at(levels: usize) -> Result<i32, ReadError> {
    i32::try_from(levels)
        .map_err(|_| ReadError::Damaged("a column has more levels than a category holds".into()))
}

/// The batches with each category's levels as the file keeps them, and for each column read
/// whether the file keeps it without levels. `roots` is the place in the file of each column
/// read.
///
/// A Parquet file has no type for a category. A writer that has one keeps the column as a
/// dictionary of text and says so in the Arrow schema it leaves in the file, and the levels
/// are the dictionary each row group has for the column. The Parquet crate does not give
/// those dictionaries as they are written: it makes one of the values it meets, with the
/// empty text where a value is missing, whenever a column's pages do not all begin with
/// values from the dictionary. So the dictionary pages are read here, and the levels are
/// their values, each once: those of the first row group in its order, then each value of a
/// later one that the earlier ones lack. A writer that gives every row group the whole
/// dictionary, as R's `arrow` and `pyarrow` do, so gets back the levels it wrote, in their
/// order, with the levels no row has.
///
/// Where a row group has the column without a dictionary, or a row holds a value that no
/// dictionary has, the file does not keep the levels: such values follow as levels in the
/// order met, and the column is said to be without levels.
fn with_file_levels(
    file: &Arc<Whole>,
    described: &ArrowReaderMetadata,
    schema: &SchemaRef,
    batches: Vec<RecordBatch>,
    roots: &[usize],
) -> Result<(SchemaRef, Vec<RecordBatch>, Vec<bool>), ReadError> {
    let mut without = vec![false; roots.len()];
    if !schema.fields().iter().any(|f| text_dictionary(f)) {
        return Ok((schema.clone(), batches, without));
    }
    let damaged = |e: arrow_schema::ArrowError| ReadError::Damaged(e.to_string());
    let metadata = described.metadata();
    let leaves = metadata.file_metadata().schema_descr();
    let mut fields: Vec<FieldRef> = schema.fields().iter().cloned().collect();
    let mut columns: Vec<Vec<ArrayRef>> = batches.iter().map(|b| b.columns().to_vec()).collect();
    for (at, field) in schema.fields().iter().enumerate() {
        if !text_dictionary(field) {
            continue;
        }
        let Some(leaf) =
            (0..leaves.num_columns()).find(|leaf| leaves.get_column_root_idx(*leaf) == roots[at])
        else {
            continue;
        };
        let mut levels: Vec<String> = Vec::new();
        let mut place_of: HashMap<String, i32> = HashMap::new();
        let mut kept = true;
        // A file of the Zeff Parquet profile says the levels itself, in their order and with
        // those no row has (`zeff.levels`). Its dictionary pages, which hold only the levels
        // met, are then not asked.
        let declared = field
            .metadata()
            .get(crate::ipc::LEVELS)
            .and_then(|text| crate::metadata::parse_json_strings(text));
        if let Some(declared) = &declared {
            for level in declared {
                if !place_of.contains_key(level) {
                    place_of.insert(level.clone(), place_at(levels.len())?);
                    levels.push(level.clone());
                }
            }
        }
        for group in metadata.row_groups() {
            if declared.is_some() {
                break;
            }
            let chunk = group.column(leaf);
            if chunk.num_values() == 0 {
                continue;
            }
            let rows = usize::try_from(group.num_rows()).unwrap_or(0);
            let Some(dictionary) = dictionary_of(file, chunk, rows)? else {
                kept = false;
                continue;
            };
            for level in dictionary {
                if !place_of.contains_key(&level) {
                    place_of.insert(level.clone(), place_at(levels.len())?);
                    levels.push(level);
                }
            }
        }
        let mut keys: Vec<Int32Array> = Vec::with_capacity(columns.len());
        for arrays in &columns {
            let mut places = Vec::with_capacity(arrays[at].len());
            for text in texts_of(&arrays[at]) {
                places.push(match text {
                    None => None,
                    Some(text) => Some(match place_of.get(text) {
                        Some(place) => *place,
                        None => {
                            kept = false;
                            let place = place_at(levels.len())?;
                            place_of.insert(text.to_owned(), place);
                            levels.push(text.to_owned());
                            place
                        }
                    }),
                });
            }
            keys.push(Int32Array::from(places));
        }
        let values: ArrayRef = Arc::new(StringArray::from_iter_values(&levels));
        for (arrays, keys) in columns.iter_mut().zip(keys) {
            arrays[at] = Arc::new(
                DictionaryArray::<Int32Type>::try_new(keys, values.clone()).map_err(damaged)?,
            );
        }
        fields[at] = Arc::new(field.as_ref().clone().with_data_type(DataType::Dictionary(
            Box::new(DataType::Int32),
            Box::new(DataType::Utf8),
        )));
        without[at] = !kept;
    }
    let schema: SchemaRef = Arc::new(Schema::new_with_metadata(fields, schema.metadata().clone()));
    let batches = columns
        .into_iter()
        .map(|arrays| RecordBatch::try_new(schema.clone(), arrays))
        .collect::<Result<Vec<_>, _>>()
        .map_err(damaged)?;
    Ok((schema, batches, without))
}

/// What [`batch`] reads: the schema and the batches of the columns asked for, in the order
/// asked, the file's description, how its columns are packed, and for each column read
/// whether the file keeps it without levels.
struct Read {
    schema: SchemaRef,
    batches: Vec<RecordBatch>,
    described: ArrowReaderMetadata,
    packed: Vec<&'static str>,
    without_levels: Vec<bool>,
}

fn batch(bytes: &[u8], columns: Option<&[String]>) -> Result<Read, ReadError> {
    let described = described(bytes)?;
    let names: Vec<&String> = described
        .schema()
        .fields()
        .iter()
        .map(|f| f.name())
        .collect();
    // The place in the file of each column asked for, in the order asked.
    let chosen: Option<Vec<usize>> = match columns {
        None => None,
        Some(asked) => Some(places_of(&names, asked).map_err(ReadError::Columns)?),
    };
    let roots: Option<Vec<bool>> = chosen.as_ref().map(|places| {
        let mut roots = vec![false; names.len()];
        for place in places {
            roots[*place] = true;
        }
        roots
    });
    let packed = packed_with(described.metadata(), roots.as_deref());
    if packed.contains(&"LZO") {
        return Err(ReadError::Compression("LZO"));
    }
    let rows = rows(described.metadata())?;
    // The Parquet crate reads from bytes it owns, so the file is copied once here, packed as
    // it is. The copy is dropped when the columns are read.
    pages_fit(bytes, described.metadata(), roots.as_deref())?;
    let file = Arc::new(Whole(Bytes::copy_from_slice(bytes)));
    dictionaries_fit(&file, described.metadata(), roots.as_deref())?;
    let mut builder =
        ParquetRecordBatchReaderBuilder::new_with_metadata(Whole::clone(&file), described.clone())
            .with_batch_size(rows.max(1));
    if let Some(places) = &chosen {
        builder = builder.with_projection(ProjectionMask::roots(
            described.metadata().file_metadata().schema_descr(),
            places.iter().copied(),
        ));
    }
    let reader = builder.build().map_err(|e| refusal(&e))?;
    // The reader's schema has the fields read and not the file's own keys, which hold the
    // frame's declarations in a file of the Zeff Parquet profile. They are put back.
    let schema: SchemaRef = Arc::new(Schema::new_with_metadata(
        reader.schema().fields().clone(),
        described.schema().metadata().clone(),
    ));
    let mut batches = Vec::new();
    for batch in reader {
        let batch = batch.map_err(|e| ReadError::Damaged(e.to_string()))?;
        held_as_arrow(&batch)?;
        batches.push(batch);
    }
    // The reader gives the columns in the file's order.
    let in_file_order: Vec<usize> = match &chosen {
        None => (0..names.len()).collect(),
        Some(places) => {
            let mut places = places.clone();
            places.sort_unstable();
            places
        }
    };
    let (schema, batches, without) =
        with_file_levels(&file, &described, &schema, batches, &in_file_order)?;
    // They are put in the order asked.
    let Some(places) = chosen else {
        return Ok(Read {
            schema,
            batches,
            described,
            packed,
            without_levels: without,
        });
    };
    let order: Vec<usize> = places
        .iter()
        .map(|place| in_file_order.binary_search(place).unwrap_or(0))
        .collect();
    let damaged = |e: arrow_schema::ArrowError| ReadError::Damaged(e.to_string());
    let schema = Arc::new(schema.project(&order).map_err(damaged)?);
    let batches = batches
        .iter()
        .map(|batch| batch.project(&order))
        .collect::<Result<Vec<_>, _>>()
        .map_err(damaged)?;
    Ok(Read {
        schema,
        batches,
        described,
        packed,
        without_levels: order.iter().map(|place| without[*place]).collect(),
    })
}

/// The file as a table: every column, or those `columns` names, in the order it names them.
pub fn read(bytes: &[u8], columns: Option<&[String]>) -> Result<Contents, ReadError> {
    if APART {
        marked(bytes)?;
        return readers::parquet_read(bytes, columns);
    }
    read_here(bytes, columns)
}

/// [`read`] by the reader of this file.
pub(crate) fn read_here(bytes: &[u8], columns: Option<&[String]>) -> Result<Contents, ReadError> {
    or_damaged(|| read_of(bytes, columns))
}

fn read_of(bytes: &[u8], columns: Option<&[String]>) -> Result<Contents, ReadError> {
    let Read {
        schema,
        batches,
        described,
        packed: packed_with,
        without_levels,
    } = batch(bytes, columns)?;
    let mut contents = contents_from_batches(&schema, batches).map_err(ReadError::Columns)?;
    // A category the file keeps without levels is said to be so, among the other things the
    // reading changed, in the order of the columns.
    let names: Vec<String> = schema.fields().iter().map(|f| f.name().clone()).collect();
    for (name, without) in names.iter().zip(&without_levels) {
        let category = contents
            .table
            .column(name)
            .is_some_and(|c| matches!(c.ty(), ColumnType::Category));
        if *without && category {
            contents.changes.push((name.clone(), Change::LevelsNotKept));
        }
    }
    let place = |name: &String| names.iter().position(|n| n == name);
    contents.changes.sort_by_key(|(name, _)| place(name));
    Ok(Contents {
        contents,
        columns_in_file: described.schema().fields().len(),
        written_by: described
            .metadata()
            .file_metadata()
            .created_by()
            .map(str::to_owned),
        packed_with,
    })
}
