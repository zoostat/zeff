//! Columns: the seven types of Zeff 1.0 on Arrow (Language Reference, section 3.8, "Zeff type /
//! Arrow type").
//!
//! | Zeff       | Arrow                       | Note                                        |
//! | ---------- | --------------------------- | ------------------------------------------- |
//! | `Bool`     | Boolean                     | the validity bitmap carries `NA` for all    |
//! | `Int`      | Int64                       |                                             |
//! | `Float`    | Float64                     | `NaN` is never stored (section 4.1)         |
//! | `Str`      | LargeUtf8                   | 64-bit offsets: one column may pass 2 GB    |
//! | `Date`     | Date32                      | days since 1970-01-01                       |
//! | `DateTime` | Timestamp(microsecond, UTC) |                                             |
//! | `Category` | Dictionary(Int32 → Utf8)    | levels in order                             |
//!
//! Columns are immutable. Cloning one is cheap: the buffers are shared.

use crate::declaration::{Frequency, Opaque};
use crate::metadata::{Metadata, MetadataKey};
use arrow_array::cast::AsArray;
use arrow_array::types::Int32Type;
use arrow_array::{
    Array, ArrayRef, BooleanArray, Date32Array, DictionaryArray, DurationMicrosecondArray,
    Float64Array, Int32Array, Int64Array, LargeBinaryArray, LargeStringArray, StringArray,
    StructArray, TimestampMicrosecondArray,
};
use arrow_buffer::{Buffer, NullBuffer, NullBufferBuilder, OffsetBuffer, ScalarBuffer};
use arrow_schema::{DataType, Field, TimeUnit};
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// The rows of a column under construction that are `NA`: what a reader keeps beside the
/// values it gathers in one buffer, and hands with them to [`Column::ints_from_parts`] and its
/// siblings. Nothing is stored until the first `NA`, so a column without one costs nothing
/// here and has no validity bitmap, as a column built value by value has none.
#[derive(Debug)]
pub struct Missing {
    rows: NullBufferBuilder,
}

impl Default for Missing {
    fn default() -> Missing {
        Missing::new()
    }
}

impl Missing {
    pub fn new() -> Missing {
        Missing {
            rows: NullBufferBuilder::new(0),
        }
    }

    /// `rows` more rows, of which those at the positions `missing` are `NA`. The positions
    /// count from the first of these rows and rise; one that does not is passed over.
    pub fn append(&mut self, rows: usize, missing: &[usize]) {
        let mut done = 0usize;
        for &at in missing {
            if at < done || at >= rows {
                continue;
            }
            self.rows.append_n_non_nulls(at - done);
            self.rows.append_null();
            done = at + 1;
        }
        self.rows.append_n_non_nulls(rows - done);
    }

    /// How many rows have been appended.
    pub fn rows(&self) -> usize {
        self.rows.len()
    }

    /// The validity of a column of `rows` rows: none when no row is `NA`. Rows never appended
    /// hold values, and rows beyond the column are dropped, so that the buffers of a column
    /// always agree in length.
    fn validity(mut self, rows: usize) -> Option<NullBuffer> {
        let have = self.rows.len();
        if have < rows {
            self.rows.append_n_non_nulls(rows - have);
        } else {
            self.rows.truncate(rows);
        }
        self.rows.finish().filter(|nulls| nulls.null_count() > 0)
    }
}

/// The type of a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColumnType {
    Bool,
    Int,
    Float,
    Str,
    Date,
    DateTime,
    Category,
    /// A kind the engine stores and carries but does not compute on (section 4.3, rule 2).
    Opaque(Opaque),
}

impl ColumnType {
    /// The name the language uses for the type.
    pub fn name(self) -> &'static str {
        match self {
            ColumnType::Bool => "Bool",
            ColumnType::Int => "Int",
            ColumnType::Float => "Float",
            ColumnType::Str => "Str",
            ColumnType::Date => "Date",
            ColumnType::DateTime => "DateTime",
            ColumnType::Category => "Category",
            ColumnType::Opaque(kind) => kind.name(),
        }
    }

    /// The Arrow type that stores it, as the Arrow and Parquet files record it.
    pub fn arrow_type(self) -> DataType {
        match self {
            ColumnType::Bool => DataType::Boolean,
            ColumnType::Int => DataType::Int64,
            ColumnType::Float => DataType::Float64,
            ColumnType::Str => DataType::LargeUtf8,
            ColumnType::Date => DataType::Date32,
            ColumnType::DateTime => DataType::Timestamp(TimeUnit::Microsecond, Some("UTC".into())),
            ColumnType::Category => {
                DataType::Dictionary(Box::new(DataType::Int32), Box::new(DataType::Utf8))
            }
            ColumnType::Opaque(kind) => kind.storage(),
        }
    }
}

/// One value of a column, as a Rust value borrowed from it.
#[derive(Debug, Clone, PartialEq)]
pub enum Value<'a> {
    /// Missing.
    Na,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(&'a str),
    /// Days since 1970-01-01.
    Date(i32),
    /// Microseconds since 1970-01-01 00:00:00 UTC.
    DateTime(i64),
    /// The label of the level.
    Category(&'a str),
    /// The printed summary of an opaque value (section 4.3's table): `<list 3>`, `<bytes 2.1 kB>`.
    Opaque(String),
}

/// How a category's indicator columns are coded in a model matrix (Language Reference, section
/// 4.2): `treatment` against the base level, `sum` as deviations from the mean, `helmert` as
/// each level against the mean of those before it, `poly` as orthogonal polynomial trends over
/// ordered levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Contrast {
    #[default]
    Treatment,
    Sum,
    Helmert,
    Poly,
}

impl Contrast {
    pub const ALL: [Contrast; 4] = [
        Contrast::Treatment,
        Contrast::Sum,
        Contrast::Helmert,
        Contrast::Poly,
    ];

    /// The contrast as the language writes it.
    pub fn as_str(self) -> &'static str {
        match self {
            Contrast::Treatment => "treatment",
            Contrast::Sum => "sum",
            Contrast::Helmert => "helmert",
            Contrast::Poly => "poly",
        }
    }

    pub fn parse(text: &str) -> Option<Contrast> {
        Contrast::ALL.into_iter().find(|c| c.as_str() == text)
    }
}

/// What a category carries beside its levels (section 3.8's table: "the ordered flag and the
/// contrast in field metadata"): whether its levels are ordered, so that `<` compares them by
/// position, and how its indicators are coded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CategoryInfo {
    pub ordered: bool,
    pub contrast: Contrast,
}

/// Why a column could not be made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColumnError {
    /// Two levels of a category have the same label.
    DuplicateLevel(String),
    /// A category code is negative or beyond the last level.
    CodeOutOfRange { code: i32, levels: usize },
    /// An Arrow array does not hold what the column type declares.
    WrongStorage { expected: String, found: String },
}

impl std::fmt::Display for ColumnError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ColumnError::DuplicateLevel(level) => write!(f, "the level `{level}` appears twice"),
            ColumnError::CodeOutOfRange { code, levels } => {
                write!(f, "the code {code} is not one of the {levels} levels")
            }
            ColumnError::WrongStorage { expected, found } => {
                write!(f, "a {expected} column cannot be held in {found}")
            }
        }
    }
}

impl std::error::Error for ColumnError {}

/// The valid values of a numeric column as Floats, and how many were missing.
#[derive(Debug, Clone, PartialEq)]
pub struct NumericValues {
    pub values: Vec<f64>,
    pub missing: usize,
}

#[derive(Debug, Clone, PartialEq)]
enum Data {
    Bool(BooleanArray),
    Int(Int64Array),
    Float(Float64Array),
    Str(LargeStringArray),
    Date(Date32Array),
    DateTime(TimestampMicrosecondArray),
    Category(DictionaryArray<Int32Type>, CategoryInfo),
    /// An opaque kind, held as the Arrow array its storage declares.
    Opaque(Opaque, ArrayRef),
}

/// A column of one type, with `NA` where a value is missing, and its metadata store (section
/// 4.3, rule 3).
#[derive(Clone)]
pub struct Column {
    data: Data,
    metadata: Metadata,
    /// For a column whose values lie in a file mapped into memory: what of them has been
    /// read (Engine and Project Specification, section 8.3, point 7).
    lying: Option<Lying>,
}

/// Two columns are equal when their values and their stores are, wherever the values lie.
impl PartialEq for Column {
    fn eq(&self, other: &Column) -> bool {
        self.data == other.data && self.metadata == other.metadata
    }
}

impl std::fmt::Debug for Column {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Column")
            .field("data", &self.data)
            .field("metadata", &self.metadata)
            .finish()
    }
}

/// The rows of one block of a column that lies in a file: what is read of a column is kept
/// block by block, so that the first rows a print shows do not count as the column.
const BLOCK_ROWS: usize = 1024;

/// What has been read of the values of a column that lies in a file mapped into memory. The
/// memory budget counts such a column by this and not by its size (section 8.3, point 7: "a
/// memory-mapped file counts by the pages a step has touched"). The pages themselves are the
/// system's to know, and differ from one machine and one run to the next. The blocks of rows
/// the engine has read are the same on every machine, so a run is refused on one exactly when
/// it is refused on another.
#[derive(Debug)]
struct Read {
    /// A bit for each block of the column's rows, set once a value of the block is read.
    blocks: Vec<AtomicU64>,
    /// The rows of the column as it lies in the file.
    rows: usize,
    /// The bytes of the column's buffers in the file.
    bytes: usize,
    /// Bytes the column holds outside the file, which count whatever is read: the levels of
    /// a category.
    beside: usize,
}

impl Read {
    fn new(rows: usize, bytes: usize, beside: usize) -> Read {
        let words = rows.div_ceil(BLOCK_ROWS).div_ceil(64);
        Read {
            blocks: (0..words).map(|_| AtomicU64::new(0)).collect(),
            rows,
            bytes,
            beside,
        }
    }

    fn row(&self, row: usize) {
        let block = row / BLOCK_ROWS;
        if let Some(word) = self.blocks.get(block / 64) {
            let bit = 1u64 << (block % 64);
            if word.load(Ordering::Relaxed) & bit == 0 {
                word.fetch_or(bit, Ordering::Relaxed);
            }
        }
    }

    /// Rows `from..to` are read.
    fn rows(&self, from: usize, to: usize) {
        if from >= to {
            return;
        }
        let (first, last) = (from / BLOCK_ROWS, (to - 1) / BLOCK_ROWS);
        for at in first / 64..=last / 64 {
            let low = if at == first / 64 { first % 64 } else { 0 };
            let high = if at == last / 64 { last % 64 } else { 63 };
            let mask = (u64::MAX >> (63 - high)) & (u64::MAX << low);
            if let Some(word) = self.blocks.get(at)
                && word.load(Ordering::Relaxed) & mask != mask
            {
                word.fetch_or(mask, Ordering::Relaxed);
            }
        }
    }

    /// The bytes that count: the share of the column's bytes that its read blocks are of its
    /// blocks, rounded up, and what it holds beside the file.
    fn counted(&self) -> usize {
        let blocks = self.rows.div_ceil(BLOCK_ROWS);
        let read: usize = self
            .blocks
            .iter()
            .map(|word| word.load(Ordering::Relaxed).count_ones() as usize)
            .sum();
        if blocks == 0 || read == 0 {
            return self.beside;
        }
        let share = (self.bytes as u128 * read.min(blocks) as u128).div_ceil(blocks as u128);
        self.beside + share as usize
    }
}

/// A column's place in what lies in a file: the record of what is read, shared with every
/// column cut from the same one, and the row of the file's column at which this one begins.
#[derive(Debug, Clone)]
struct Lying {
    read: Arc<Read>,
    offset: usize,
}

/// The bytes of an array's buffers as they lie: their lengths, where Arrow's own count gives
/// the room of the allocation each is cut from, which for a mapped file is the whole file.
fn bytes_lying(data: &arrow_data::ArrayData) -> usize {
    data.buffers().iter().map(Buffer::len).sum::<usize>()
        + data.nulls().map_or(0, |nulls| nulls.buffer().len())
        + data.child_data().iter().map(bytes_lying).sum::<usize>()
}

/// A column from its data, with an empty store.
fn column(data: Data) -> Column {
    Column {
        data,
        metadata: Metadata::new(),
        lying: None,
    }
}

impl Column {
    // ----- building -----

    pub fn bools(values: impl IntoIterator<Item = Option<bool>>) -> Column {
        column(Data::Bool(values.into_iter().collect()))
    }

    pub fn ints(values: impl IntoIterator<Item = Option<i64>>) -> Column {
        column(Data::Int(values.into_iter().collect()))
    }

    /// A Float column. A `NaN` is never stored: it becomes `NA`, and the second number says how
    /// many did, so that the caller can report the count once with the cause (section 4.1).
    /// `Inf` and `-Inf` are values.
    pub fn floats(values: impl IntoIterator<Item = Option<f64>>) -> (Column, usize) {
        let mut converted = 0usize;
        let array: Float64Array = values
            .into_iter()
            .map(|v| match v {
                Some(x) if x.is_nan() => {
                    converted += 1;
                    None
                }
                other => other,
            })
            .collect();
        (column(Data::Float(array)), converted)
    }

    pub fn strs<S: AsRef<str>>(values: impl IntoIterator<Item = Option<S>>) -> Column {
        column(Data::Str(values.into_iter().collect()))
    }

    /// Days since 1970-01-01.
    pub fn dates(values: impl IntoIterator<Item = Option<i32>>) -> Column {
        column(Data::Date(values.into_iter().collect()))
    }

    /// Microseconds since 1970-01-01 00:00:00 UTC.
    pub fn datetimes(values: impl IntoIterator<Item = Option<i64>>) -> Column {
        let array: TimestampMicrosecondArray = values.into_iter().collect();
        column(Data::DateTime(array.with_timezone("UTC")))
    }

    // ----- building from whole buffers -----
    //
    // A reader of a large file gathers each column's values in one buffer and the rows that
    // are `NA` in a [`Missing`] (release 0.11.0, step 16). The buffer becomes the column
    // without a copy, and the column is the one the constructors above would have built from
    // the same values one at a time: a row that is `NA` holds the type's zero (`0`, `0.0`, the
    // empty text), and there is no validity bitmap when no row is `NA`.

    /// An Int column from its values and the rows that are `NA`, which hold `0`.
    pub fn ints_from_parts(values: Vec<i64>, missing: Missing) -> Column {
        let nulls = missing.validity(values.len());
        column(Data::Int(Int64Array::new(
            ScalarBuffer::from(values),
            nulls,
        )))
    }

    /// A Float column from its values and the rows that are `NA`, which hold `0.0`. A `NaN`
    /// is never stored (section 4.1): the caller has marked its row `NA`, and where one is
    /// left among the values the column is built as [`Column::floats`] builds it, which makes
    /// it `NA`; the second number says how many were.
    pub fn floats_from_parts(values: Vec<f64>, missing: Missing) -> (Column, usize) {
        let nulls = missing.validity(values.len());
        if values.iter().any(|x| x.is_nan()) {
            let rows = values.iter().enumerate().map(|(i, x)| match &nulls {
                Some(nulls) if nulls.is_null(i) => None,
                _ => Some(*x),
            });
            return Column::floats(rows);
        }
        let array = Float64Array::new(ScalarBuffer::from(values), nulls);
        (column(Data::Float(array)), 0)
    }

    /// A Str column from the text of its values written one after another, where each value
    /// ends, and the rows that are `NA`, which are empty. `offsets` has one entry more than
    /// the column has rows: it starts at 0, never falls, and ends at the length of `text`.
    /// `None` when it does not, or when a value would begin inside a character.
    pub fn strs_from_parts(text: String, offsets: Vec<i64>, missing: Missing) -> Option<Column> {
        let rises = offsets.first() == Some(&0) && offsets.windows(2).all(|w| w[0] <= w[1]);
        let ends = offsets.last().and_then(|last| usize::try_from(*last).ok());
        if !rises || ends != Some(text.len()) {
            return None;
        }
        let nulls = missing.validity(offsets.len() - 1);
        let offsets = OffsetBuffer::new(ScalarBuffer::from(offsets));
        let array =
            LargeStringArray::try_new(offsets, Buffer::from_vec(text.into_bytes()), nulls).ok()?;
        Some(column(Data::Str(array)))
    }

    /// A Date column from days since 1970-01-01 and the rows that are `NA`, which hold `0`.
    pub fn dates_from_parts(values: Vec<i32>, missing: Missing) -> Column {
        let nulls = missing.validity(values.len());
        column(Data::Date(Date32Array::new(
            ScalarBuffer::from(values),
            nulls,
        )))
    }

    /// A DateTime column from microseconds since 1970-01-01 00:00:00 UTC and the rows that
    /// are `NA`, which hold `0`.
    pub fn datetimes_from_parts(values: Vec<i64>, missing: Missing) -> Column {
        let nulls = missing.validity(values.len());
        let array = TimestampMicrosecondArray::new(ScalarBuffer::from(values), nulls);
        column(Data::DateTime(array.with_timezone("UTC")))
    }

    /// A category column: the `levels` in order and, for each row, the 0-based position of its
    /// level (`None` for `NA`).
    pub fn categories(
        levels: Vec<String>,
        codes: impl IntoIterator<Item = Option<i32>>,
    ) -> Result<Column, ColumnError> {
        let mut seen = HashSet::new();
        for level in &levels {
            if !seen.insert(level.as_str()) {
                return Err(ColumnError::DuplicateLevel(level.clone()));
            }
        }
        let codes: Vec<Option<i32>> = codes.into_iter().collect();
        for code in codes.iter().flatten() {
            if usize::try_from(*code).map_or(true, |c| c >= levels.len()) {
                return Err(ColumnError::CodeOutOfRange {
                    code: *code,
                    levels: levels.len(),
                });
            }
        }
        let values = Arc::new(StringArray::from_iter_values(levels));
        let keys: Int32Array = codes.into_iter().collect();
        // Every code was checked against the levels above, so the keys are valid.
        Ok(column(Data::Category(
            DictionaryArray::<Int32Type>::new(keys, values),
            CategoryInfo::default(),
        )))
    }

    /// A column of `len` missing values of the given type (a category has no levels).
    pub fn missing(ty: ColumnType, len: usize) -> Column {
        match ty {
            ColumnType::Bool => Column::bools(std::iter::repeat_n(None, len)),
            ColumnType::Int => Column::ints(std::iter::repeat_n(None, len)),
            ColumnType::Float => Column::floats(std::iter::repeat_n(None, len)).0,
            ColumnType::Str => Column::strs(std::iter::repeat_n(None::<&str>, len)),
            ColumnType::Date => Column::dates(std::iter::repeat_n(None, len)),
            ColumnType::DateTime => Column::datetimes(std::iter::repeat_n(None, len)),
            ColumnType::Category => {
                let keys: Int32Array = std::iter::repeat_n(None, len).collect();
                let values = Arc::new(StringArray::from_iter_values(Vec::<String>::new()));
                column(Data::Category(
                    DictionaryArray::<Int32Type>::new(keys, values),
                    CategoryInfo::default(),
                ))
            }
            ColumnType::Opaque(kind) => column(Data::Opaque(
                kind,
                arrow_array::new_null_array(&kind.storage(), len),
            )),
        }
    }

    /// Opaque columns of one kind one below another, for `append`: each part is a column, or
    /// no column and the number of rows it stands for, which are `NA`. `None` where no part
    /// holds a column, where one is not opaque or of another kind, and where two are stored
    /// as different things (a list of whole numbers below a list of text), which no one
    /// column can hold.
    pub fn stacked_opaque(parts: &[(Option<&Column>, usize)]) -> Option<Column> {
        let mut found: Option<(Opaque, DataType)> = None;
        for (column, _) in parts {
            let Some(column) = column else { continue };
            let Data::Opaque(kind, array) = &column.data else {
                return None;
            };
            match &found {
                None => found = Some((*kind, array.data_type().clone())),
                Some((first, storage)) => {
                    if first != kind || storage != array.data_type() {
                        return None;
                    }
                }
            }
        }
        let (kind, storage) = found?;
        let arrays: Vec<ArrayRef> = parts
            .iter()
            .map(|(column, rows)| match column {
                Some(column) => column.to_arrow(),
                None => arrow_array::new_null_array(&storage, *rows),
            })
            .collect();
        let borrowed: Vec<&dyn Array> = arrays.iter().map(|a| a.as_ref()).collect();
        let joined = arrow_select::concat::concat(&borrowed).ok()?;
        Some(column(Data::Opaque(kind, joined)))
    }

    // ----- asking -----

    pub fn ty(&self) -> ColumnType {
        match &self.data {
            Data::Bool(_) => ColumnType::Bool,
            Data::Int(_) => ColumnType::Int,
            Data::Float(_) => ColumnType::Float,
            Data::Str(_) => ColumnType::Str,
            Data::Date(_) => ColumnType::Date,
            Data::DateTime(_) => ColumnType::DateTime,
            Data::Category(_, _) => ColumnType::Category,
            Data::Opaque(kind, _) => ColumnType::Opaque(*kind),
        }
    }

    pub fn len(&self) -> usize {
        match &self.data {
            Data::Bool(a) => a.len(),
            Data::Int(a) => a.len(),
            Data::Float(a) => a.len(),
            Data::Str(a) => a.len(),
            Data::Date(a) => a.len(),
            Data::DateTime(a) => a.len(),
            Data::Category(a, _) => a.len(),
            Data::Opaque(_, a) => a.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// How many values are missing.
    pub fn n_missing(&self) -> usize {
        match &self.data {
            Data::Bool(a) => a.null_count(),
            Data::Int(a) => a.null_count(),
            Data::Float(a) => a.null_count(),
            Data::Str(a) => a.null_count(),
            Data::Date(a) => a.null_count(),
            Data::DateTime(a) => a.null_count(),
            Data::Category(a, _) => a.null_count(),
            Data::Opaque(_, a) => a.null_count(),
        }
    }

    /// How many values are there.
    pub fn n_valid(&self) -> usize {
        self.len() - self.n_missing()
    }

    /// Whether row `row` (0-based) is missing; `false` beyond the end.
    pub fn is_na(&self, row: usize) -> bool {
        row < self.len()
            && match self.at(row) {
                Data::Bool(a) => a.is_null(row),
                Data::Int(a) => a.is_null(row),
                Data::Float(a) => a.is_null(row),
                Data::Str(a) => a.is_null(row),
                Data::Date(a) => a.is_null(row),
                Data::DateTime(a) => a.is_null(row),
                Data::Category(a, _) => a.is_null(row),
                Data::Opaque(_, a) => a.is_null(row),
            }
    }

    /// The value of row `row` (0-based); `None` beyond the end, `Some(Value::Na)` where missing.
    pub fn get(&self, row: usize) -> Option<Value<'_>> {
        if row >= self.len() {
            return None;
        }
        if self.is_na(row) {
            return Some(Value::Na);
        }
        Some(match self.at(row) {
            Data::Bool(a) => Value::Bool(a.value(row)),
            Data::Int(a) => Value::Int(a.value(row)),
            Data::Float(a) => Value::Float(a.value(row)),
            Data::Str(a) => Value::Str(a.value(row)),
            Data::Date(a) => Value::Date(a.value(row)),
            Data::DateTime(a) => Value::DateTime(a.value(row)),
            Data::Category(a, _) => Value::Category(category_label(a, row)),
            Data::Opaque(kind, a) => Value::Opaque(opaque_summary(*kind, a, row)),
        })
    }

    /// Rows `offset..offset + len` as a column of their own, sharing the buffers. The range is
    /// cut to the column's end.
    pub fn slice(&self, offset: usize, len: usize) -> Column {
        let offset = offset.min(self.len());
        let len = len.min(self.len() - offset);
        let data = match &self.data {
            Data::Bool(a) => Data::Bool(a.slice(offset, len)),
            Data::Int(a) => Data::Int(a.slice(offset, len)),
            Data::Float(a) => Data::Float(a.slice(offset, len)),
            Data::Str(a) => Data::Str(a.slice(offset, len)),
            Data::Date(a) => Data::Date(a.slice(offset, len)),
            Data::DateTime(a) => Data::DateTime(a.slice(offset, len)),
            Data::Category(a, info) => Data::Category(a.slice(offset, len), *info),
            Data::Opaque(kind, a) => Data::Opaque(*kind, a.slice(offset, len)),
        };
        Column {
            data,
            metadata: self.metadata.clone(),
            // A cut of a column that lies in a file lies there too, further on.
            lying: self.lying.as_ref().map(|lying| Lying {
                read: lying.read.clone(),
                offset: lying.offset + offset,
            }),
        }
    }

    /// The rows at `rows`, in that order, as a column of their own (a selection: `where`, `sort`,
    /// `head` of a non-contiguous choice). A row may appear more than once or not at all.
    pub fn take(&self, rows: &[usize]) -> Column {
        if let Some(lying) = &self.lying {
            for &row in rows {
                lying.read.row(lying.offset + row);
            }
        }
        let indices = arrow_array::UInt64Array::from_iter_values(rows.iter().map(|&r| r as u64));
        let taken = arrow_select::take::take(self.arrow().as_ref(), &indices, None)
            .expect("row positions within the column");
        let data = match &self.data {
            Data::Opaque(kind, _) => Data::Opaque(*kind, taken),
            // The codes are gathered by hand: Arrow's `take` of no rows gives an empty
            // dictionary, and a category keeps its levels when no row is left (section 4.2:
            // a level with no rows is still a level).
            Data::Category(a, info) => {
                let keys: Int32Array = rows
                    .iter()
                    .map(|&r| (!a.is_null(r)).then(|| a.keys().value(r)))
                    .collect();
                Data::Category(
                    DictionaryArray::<Int32Type>::new(keys, a.values().clone()),
                    *info,
                )
            }
            _ => {
                Column::from_arrow(taken, self.ty())
                    .expect("the taken array has the column's type")
                    .data
            }
        };
        Column {
            data,
            metadata: self.metadata.clone(),
            lying: None,
        }
    }

    /// The rows at `rows`, in that order, with `NA` where a position is `None`: what `lag`,
    /// `lead` and `fill_missing` build, each row taking its value from another row or none.
    pub fn take_optional(&self, rows: &[Option<usize>]) -> Column {
        if let Some(lying) = &self.lying {
            for row in rows.iter().flatten() {
                lying.read.row(lying.offset + row);
            }
        }
        let indices: arrow_array::UInt64Array = rows.iter().map(|r| r.map(|r| r as u64)).collect();
        let data = match &self.data {
            Data::Category(a, info) => {
                let keys: Int32Array = rows
                    .iter()
                    .map(|r| r.and_then(|r| (!a.is_null(r)).then(|| a.keys().value(r))))
                    .collect();
                Data::Category(
                    DictionaryArray::<Int32Type>::new(keys, a.values().clone()),
                    *info,
                )
            }
            Data::Opaque(kind, a) => Data::Opaque(
                *kind,
                arrow_select::take::take(a.as_ref(), &indices, None)
                    .expect("row positions within the column"),
            ),
            _ => {
                let taken = arrow_select::take::take(self.arrow().as_ref(), &indices, None)
                    .expect("row positions within the column");
                Column::from_arrow(taken, self.ty())
                    .expect("the taken array has the column's type")
                    .data
            }
        };
        Column {
            data,
            metadata: self.metadata.clone(),
            lying: None,
        }
    }

    // ----- typed access: `None` when the column is of another type -----

    pub fn as_bools(&self) -> Option<impl Iterator<Item = Option<bool>> + '_> {
        match &self.data {
            Data::Bool(a) => Some(self.whole(a).iter()),
            _ => None,
        }
    }

    pub fn as_ints(&self) -> Option<impl Iterator<Item = Option<i64>> + '_> {
        match &self.data {
            Data::Int(a) => Some(self.whole(a).iter()),
            _ => None,
        }
    }

    pub fn as_floats(&self) -> Option<impl Iterator<Item = Option<f64>> + '_> {
        match &self.data {
            Data::Float(a) => Some(self.whole(a).iter()),
            _ => None,
        }
    }

    pub fn as_strs(&self) -> Option<impl Iterator<Item = Option<&str>> + '_> {
        match &self.data {
            Data::Str(a) => Some(self.whole(a).iter()),
            _ => None,
        }
    }

    pub fn as_dates(&self) -> Option<impl Iterator<Item = Option<i32>> + '_> {
        match &self.data {
            Data::Date(a) => Some(self.whole(a).iter()),
            _ => None,
        }
    }

    pub fn as_datetimes(&self) -> Option<impl Iterator<Item = Option<i64>> + '_> {
        match &self.data {
            Data::DateTime(a) => Some(self.whole(a).iter()),
            _ => None,
        }
    }

    /// The spans of a Duration column in microseconds, the unit the engine keeps; `None` for
    /// any other column.
    pub fn as_durations(&self) -> Option<impl Iterator<Item = Option<i64>> + '_> {
        match &self.data {
            Data::Opaque(Opaque::Duration, a) => self
                .whole(a)
                .as_primitive_opt::<arrow_array::types::DurationMicrosecondType>()
                .map(|a| a.iter()),
            _ => None,
        }
    }

    /// The counts of a column of periods, each from 1970 in the column's frequency.
    pub fn as_periods(&self) -> Option<impl Iterator<Item = Option<i64>> + '_> {
        match &self.data {
            Data::Opaque(Opaque::Period(_), a) => self
                .whole(a)
                .as_primitive_opt::<arrow_array::types::Int64Type>()
                .map(|a| a.iter()),
            _ => None,
        }
    }

    /// The labels of a category column's levels, in order.
    pub fn levels(&self) -> Option<Vec<&str>> {
        match &self.data {
            Data::Category(a, _) => {
                let values = a.values().as_string::<i32>();
                Some((0..values.len()).map(|i| values.value(i)).collect())
            }
            _ => None,
        }
    }

    /// The 0-based level position of each row of a category column.
    pub fn as_codes(&self) -> Option<impl Iterator<Item = Option<i32>> + '_> {
        match &self.data {
            Data::Category(a, _) => Some(self.whole(a).keys().iter()),
            _ => None,
        }
    }

    /// The label of each row of a category column.
    pub fn as_labels(&self) -> Option<impl Iterator<Item = Option<&str>> + '_> {
        match &self.data {
            Data::Category(a, _) => {
                let a = self.whole(a);
                Some((0..a.len()).map(move |row| (!a.is_null(row)).then(|| category_label(a, row))))
            }
            _ => None,
        }
    }

    /// The valid values of a numeric column as Floats, with the number missing: an `Int` is
    /// converted (exactly up to 2^53, section 3.7), a `Bool` becomes 0 or 1 (the reducers `mean`
    /// and `sum` accept it, section 3.7). `None` for any other type.
    pub fn numeric_values(&self) -> Option<NumericValues> {
        let missing = self.n_missing();
        let values: Vec<f64> = match &self.data {
            Data::Float(a) => a.iter().flatten().collect(),
            Data::Int(a) => a.iter().flatten().map(|v| v as f64).collect(),
            Data::Bool(a) => a
                .iter()
                .flatten()
                .map(|v| if v { 1.0 } else { 0.0 })
                .collect(),
            _ => return None,
        };
        self.reads_all();
        Some(NumericValues { values, missing })
    }

    /// The Arrow type that stores this column; the same as `self.ty().arrow_type()`.
    pub fn arrow_type(&self) -> DataType {
        self.ty().arrow_type()
    }

    /// The Arrow type that actually holds the data, for tests of the layer itself.
    #[doc(hidden)]
    pub fn stored_arrow_type(&self) -> DataType {
        match &self.data {
            Data::Bool(a) => a.data_type().clone(),
            Data::Int(a) => a.data_type().clone(),
            Data::Float(a) => a.data_type().clone(),
            Data::Str(a) => a.data_type().clone(),
            Data::Date(a) => a.data_type().clone(),
            Data::DateTime(a) => a.data_type().clone(),
            Data::Category(a, _) => a.data_type().clone(),
            Data::Opaque(_, a) => a.data_type().clone(),
        }
    }

    // ----- metadata (section 4.3, rule 3) -----

    /// A category's ordered flag and contrast; `None` for any other type.
    pub fn category_info(&self) -> Option<CategoryInfo> {
        match &self.data {
            Data::Category(_, info) => Some(*info),
            _ => None,
        }
    }

    /// Whether this is a category whose levels are ordered.
    pub fn is_ordered(&self) -> bool {
        self.category_info().is_some_and(|info| info.ordered)
    }

    /// A category's contrast; `None` for any other type.
    pub fn contrast(&self) -> Option<Contrast> {
        self.category_info().map(|info| info.contrast)
    }

    /// The category with these fields; any other column is returned unchanged.
    pub fn with_category_info(mut self, info: CategoryInfo) -> Column {
        if let Data::Category(_, current) = &mut self.data {
            *current = info;
        }
        self
    }

    /// The category with its levels ordered or not. Ordering a category sets its `measure` to
    /// `ordinal` (section 4.3's table: `category(ordered: true)` sets it), and removing the order
    /// removes that entry when it says `ordinal`.
    pub fn with_ordered(mut self, ordered: bool) -> Column {
        if let Data::Category(_, info) = &mut self.data {
            info.ordered = ordered;
            if ordered {
                self.metadata.set(MetadataKey::Measure, "ordinal");
            } else if self.metadata.get(MetadataKey::Measure) == Some("ordinal") {
                self.metadata.remove(MetadataKey::Measure);
            }
        }
        self
    }

    /// The category with this contrast; any other column is returned unchanged.
    pub fn with_contrast(mut self, contrast: Contrast) -> Column {
        if let Data::Category(_, info) = &mut self.data {
            info.contrast = contrast;
        }
        self
    }

    pub fn metadata(&self) -> &Metadata {
        &self.metadata
    }

    pub fn with_metadata(mut self, metadata: Metadata) -> Column {
        self.metadata = metadata;
        self
    }

    /// The column with one key set (an empty value removes the key).
    pub fn with_entry(mut self, key: MetadataKey, value: impl Into<String>) -> Column {
        self.metadata.set(key, value);
        self
    }

    // ----- Arrow, for the IPC round trip and the files -----

    /// The column's array, shared.
    /// The bytes of the column's buffers, as Arrow counts them (Engine and Project
    /// Specification, section 8.3, point 7: a frame's reported size).
    ///
    /// A column that lies in a file mapped into memory counts by what has been read of it:
    /// the share of its bytes that the blocks of rows read are of all its blocks.
    pub fn byte_size(&self) -> usize {
        match &self.lying {
            Some(lying) => lying.read.counted(),
            None => self.arrow().get_array_memory_size(),
        }
    }

    /// The column for what looks at its values without being the run's own work, as a hash
    /// of a result is: the same values in the same buffers, and nothing read of them is
    /// counted where they lie in a file.
    pub(crate) fn looked_at(&self) -> Column {
        Column {
            data: self.data.clone(),
            metadata: self.metadata.clone(),
            lying: None,
        }
    }

    /// Whether the column's values lie in a file mapped into memory.
    pub fn lies_in_a_file(&self) -> bool {
        self.lying.is_some()
    }

    /// The column as one whose values lie in a file mapped into memory, of which nothing has
    /// been read yet: what the reader of a working copy makes of each column it finds there
    /// (Engine and Project Specification, section 8.7). The levels of a category are taken
    /// out of the file, since columns made from this one share them, and a column made from
    /// it is not in the file.
    pub fn lying_in_a_file(mut self) -> Column {
        let mut beside = 0;
        if let Data::Category(array, _) = &mut self.data {
            let levels: StringArray = array.values().as_string::<i32>().iter().collect();
            beside = levels.get_array_memory_size();
            *array = DictionaryArray::<Int32Type>::new(array.keys().clone(), Arc::new(levels));
        }
        let bytes = match &self.data {
            Data::Category(array, _) => bytes_lying(&array.keys().to_data()),
            _ => bytes_lying(&self.arrow().to_data()),
        };
        self.lying = Some(Lying {
            read: Arc::new(Read::new(self.len(), bytes, beside)),
            offset: 0,
        });
        self
    }

    /// Every value of the column is read.
    fn reads_all(&self) {
        if let Some(lying) = &self.lying {
            lying.read.rows(lying.offset, lying.offset + self.len());
        }
    }

    /// `array`, of this column, whose every value is about to be read.
    fn whole<'a, A>(&self, array: &'a A) -> &'a A {
        self.reads_all();
        array
    }

    /// The column's data, of which row `row` is about to be read.
    fn at(&self, row: usize) -> &Data {
        if let Some(lying) = &self.lying {
            lying.read.row(lying.offset + row);
        }
        &self.data
    }

    /// A number that two columns share exactly when they share their buffers: where the first
    /// buffer of the column's array lies. A frame made from another keeps the columns it did
    /// not change, so the memory budget counts such a column once (section 8.3, point 7). A
    /// column with no buffer gives 0.
    ///
    /// A column that lies in a file is known by its record of what is read, which every
    /// column cut from it shares.
    pub fn identity(&self) -> usize {
        if let Some(lying) = &self.lying {
            return Arc::as_ptr(&lying.read) as usize;
        }
        self.arrow()
            .to_data()
            .buffers()
            .first()
            .map_or(0, |buffer| buffer.as_ptr() as usize)
    }

    /// The identity of the opaque value at `row` (section 4.3, rule 2), as bytes that two
    /// values of the column share exactly when they are the same value. `None` for a column
    /// that is not opaque, and for a stored layout that has no identity.
    pub fn opaque_identity(&self, row: usize) -> Option<Vec<u8>> {
        let Data::Opaque(_, array) = self.at(row) else {
            return None;
        };
        let mut out = Vec::new();
        (row < array.len() && crate::identity::identity_bytes(array.as_ref(), row, &mut out))
            .then_some(out)
    }

    pub fn to_arrow(&self) -> ArrayRef {
        self.reads_all();
        self.arrow()
    }

    /// The column's array, shared, for what does not read its values.
    fn arrow(&self) -> ArrayRef {
        match &self.data {
            Data::Bool(a) => Arc::new(a.clone()),
            Data::Int(a) => Arc::new(a.clone()),
            Data::Float(a) => Arc::new(a.clone()),
            Data::Str(a) => Arc::new(a.clone()),
            Data::Date(a) => Arc::new(a.clone()),
            Data::DateTime(a) => Arc::new(a.clone()),
            Data::Category(a, _) => Arc::new(a.clone()),
            Data::Opaque(_, a) => a.clone(),
        }
    }

    /// A column of type `ty` from an Arrow array of its storage; a Float array's NaN become `NA`,
    /// a `Utf8` array is widened to the 64-bit offsets Zeff keeps.
    pub fn from_arrow(array: ArrayRef, ty: ColumnType) -> Result<Column, ColumnError> {
        let wrong = || ColumnError::WrongStorage {
            expected: ty.name().to_string(),
            found: array.data_type().to_string(),
        };
        Ok(match ty {
            ColumnType::Bool => column(Data::Bool(
                array.as_boolean_opt().ok_or_else(wrong)?.clone(),
            )),
            ColumnType::Int => column(Data::Int(
                array
                    .as_primitive_opt::<arrow_array::types::Int64Type>()
                    .ok_or_else(wrong)?
                    .clone(),
            )),
            ColumnType::Float => {
                Column::floats(
                    array
                        .as_primitive_opt::<arrow_array::types::Float64Type>()
                        .ok_or_else(wrong)?
                        .iter(),
                )
                .0
            }
            ColumnType::Str => {
                if let Some(a) = array.as_string_opt::<i64>() {
                    column(Data::Str(a.clone()))
                } else if let Some(a) = array.as_string_opt::<i32>() {
                    Column::strs(a.iter())
                } else {
                    return Err(wrong());
                }
            }
            ColumnType::Date => column(Data::Date(
                array
                    .as_primitive_opt::<arrow_array::types::Date32Type>()
                    .ok_or_else(wrong)?
                    .clone(),
            )),
            ColumnType::DateTime => column(Data::DateTime(
                array
                    .as_primitive_opt::<arrow_array::types::TimestampMicrosecondType>()
                    .ok_or_else(wrong)?
                    .clone()
                    .with_timezone("UTC"),
            )),
            ColumnType::Category => {
                let a = array.as_dictionary_opt::<Int32Type>().ok_or_else(wrong)?;
                if a.values().as_string_opt::<i32>().is_none() {
                    return Err(wrong());
                }
                column(Data::Category(a.clone(), CategoryInfo::default()))
            }
            ColumnType::Opaque(kind) => Column::opaque(kind, array)?,
        })
    }

    /// [`Column::from_arrow`] for an array this engine wrote from a column and has kept
    /// unchanged, as a working copy of the import cache is (Engine and Project Specification,
    /// section 8.7): a Float array is taken as it lies, with no pass over its values, since a
    /// column never holds a `NaN` and so never wrote one. The array's buffers stay where they
    /// are, which for a copy mapped into memory is the file itself.
    pub fn from_arrow_kept(array: ArrayRef, ty: ColumnType) -> Result<Column, ColumnError> {
        match ty {
            ColumnType::Float => array
                .as_primitive_opt::<arrow_array::types::Float64Type>()
                .map(|a| column(Data::Float(a.clone())))
                .ok_or_else(|| ColumnError::WrongStorage {
                    expected: ty.name().to_string(),
                    found: array.data_type().to_string(),
                }),
            _ => Column::from_arrow(array, ty),
        }
    }

    // ----- the opaque kinds (section 4.3, rule 2) -----

    /// An opaque column from an Arrow array of a storage its kind accepts.
    pub fn opaque(kind: Opaque, array: ArrayRef) -> Result<Column, ColumnError> {
        if !kind.accepts_storage(array.data_type()) {
            return Err(ColumnError::WrongStorage {
                expected: kind.name().to_string(),
                found: array.data_type().to_string(),
            });
        }
        Ok(column(Data::Opaque(kind, array)))
    }

    /// Binary values.
    pub fn bytes<B: AsRef<[u8]>>(values: impl IntoIterator<Item = Option<B>>) -> Column {
        let array = LargeBinaryArray::from_iter(values);
        column(Data::Opaque(Opaque::Bytes, Arc::new(array)))
    }

    /// Geometries in well-known binary.
    pub fn geometries<B: AsRef<[u8]>>(values: impl IntoIterator<Item = Option<B>>) -> Column {
        let array = LargeBinaryArray::from_iter(values);
        column(Data::Opaque(Opaque::Geometry, Arc::new(array)))
    }

    /// Spans of time in microseconds.
    pub fn durations(micros: impl IntoIterator<Item = Option<i64>>) -> Column {
        let array: DurationMicrosecondArray = micros.into_iter().collect();
        column(Data::Opaque(Opaque::Duration, Arc::new(array)))
    }

    /// Periods of one frequency, counted from 1970.
    pub fn periods(frequency: Frequency, counts: impl IntoIterator<Item = Option<i64>>) -> Column {
        let array: Int64Array = counts.into_iter().collect();
        column(Data::Opaque(Opaque::Period(frequency), Arc::new(array)))
    }

    /// File references: a path and, where known, the file's 32-byte content hash.
    pub fn file_refs<S: AsRef<str>, H: AsRef<[u8]>>(
        values: impl IntoIterator<Item = Option<(S, Option<H>)>>,
    ) -> Column {
        let values: Vec<Option<(S, Option<H>)>> = values.into_iter().collect();
        let paths = LargeStringArray::from_iter(
            values
                .iter()
                .map(|v| v.as_ref().map(|(p, _)| p.as_ref().to_string())),
        );
        let hashes = arrow_array::FixedSizeBinaryArray::try_from_sparse_iter_with_size(
            values.iter().map(|v| {
                v.as_ref()
                    .and_then(|(_, h)| h.as_ref().map(|h| h.as_ref().to_vec()))
            }),
            32,
        )
        .unwrap_or_else(|_| {
            arrow_array::FixedSizeBinaryArray::try_from_sparse_iter_with_size(
                std::iter::repeat_n(None::<Vec<u8>>, values.len()),
                32,
            )
            .unwrap_or_else(|_| unreachable!("an all-null fixed-size binary array"))
        });
        let validity: Option<arrow_buffer::NullBuffer> = Some(
            values
                .iter()
                .map(Option::is_some)
                .collect::<Vec<bool>>()
                .into(),
        );
        let fields: arrow_schema::Fields = vec![
            Field::new("path", DataType::LargeUtf8, false),
            Field::new("hash", DataType::FixedSizeBinary(32), true),
        ]
        .into();
        let array = StructArray::new(
            fields,
            vec![Arc::new(paths) as ArrayRef, Arc::new(hashes) as ArrayRef],
            validity,
        );
        column(Data::Opaque(Opaque::FileRef, Arc::new(array)))
    }

    /// Lists of Ints, one list per row (`None` for `NA`).
    pub fn int_lists(values: impl IntoIterator<Item = Option<Vec<Option<i64>>>>) -> Column {
        let array = arrow_array::LargeListArray::from_iter_primitive::<
            arrow_array::types::Int64Type,
            _,
            _,
        >(values);
        column(Data::Opaque(Opaque::List, Arc::new(array)))
    }

    /// Lists of Floats, one list per row (`None` for `NA`).
    pub fn float_lists(values: impl IntoIterator<Item = Option<Vec<Option<f64>>>>) -> Column {
        let array = arrow_array::LargeListArray::from_iter_primitive::<
            arrow_array::types::Float64Type,
            _,
            _,
        >(values);
        column(Data::Opaque(Opaque::List, Arc::new(array)))
    }

    /// Lists of Bools, one list per row (`None` for `NA`).
    pub fn bool_lists(values: impl IntoIterator<Item = Option<Vec<Option<bool>>>>) -> Column {
        let mut builder = arrow_array::builder::LargeListBuilder::new(
            arrow_array::builder::BooleanBuilder::new(),
        );
        for list in values {
            match list {
                Some(items) => {
                    for item in items {
                        builder.values().append_option(item);
                    }
                    builder.append(true);
                }
                None => builder.append(false),
            }
        }
        column(Data::Opaque(Opaque::List, Arc::new(builder.finish())))
    }

    /// Lists of texts, one list per row (`None` for `NA`).
    pub fn str_lists(values: impl IntoIterator<Item = Option<Vec<Option<String>>>>) -> Column {
        let mut builder = arrow_array::builder::LargeListBuilder::new(
            arrow_array::builder::LargeStringBuilder::new(),
        );
        for list in values {
            match list {
                Some(items) => {
                    for item in items {
                        builder.values().append_option(item);
                    }
                    builder.append(true);
                }
                None => builder.append(false),
            }
        }
        column(Data::Opaque(Opaque::List, Arc::new(builder.finish())))
    }

    /// The items of one row of a column of lists, as a column of the type they have: `None`
    /// where the row is `NA` or the column holds no lists. Lists of Ints, Floats, Bools and
    /// texts are read; a list of another kind gives `None`.
    pub fn list_items(&self, row: usize) -> Option<Column> {
        let Data::Opaque(Opaque::List, array) = self.at(row) else {
            return None;
        };
        if row >= array.len() || array.is_null(row) {
            return None;
        }
        let items = match array.data_type() {
            DataType::LargeList(_) => array.as_list::<i64>().value(row),
            DataType::List(_) => array.as_list::<i32>().value(row),
            _ => return None,
        };
        let ty = match items.data_type() {
            DataType::Int64 => ColumnType::Int,
            DataType::Float64 => ColumnType::Float,
            DataType::Boolean => ColumnType::Bool,
            DataType::LargeUtf8 => ColumnType::Str,
            _ => return None,
        };
        Column::from_arrow(items, ty).ok()
    }

    /// Records from named columns of one length.
    pub fn records(fields: Vec<(String, Column)>) -> Column {
        let arrow_fields: arrow_schema::Fields = fields
            .iter()
            .map(|(name, c)| Field::new(name, c.to_arrow().data_type().clone(), true))
            .collect::<Vec<_>>()
            .into();
        let arrays: Vec<ArrayRef> = fields.iter().map(|(_, c)| c.to_arrow()).collect();
        let array = StructArray::new(arrow_fields, arrays, None);
        column(Data::Opaque(Opaque::Record, Arc::new(array)))
    }
}

/// A Float as text that is a value and not a display: the shortest text that reads back to the
/// same number (Language Reference, section 3.7), `0` for a zero of either sign, and the words
/// for the infinities. It is what `to(x, Str)` gives, the name of a level made from a number,
/// the text of a number in a workbook column read as text, and the text a missing-value code
/// given as a number is matched by. The printed form of section 3.8 rounds to seven digits
/// and is for a reader's eye alone.
pub fn float_text(x: f64) -> String {
    if x == 0.0 {
        return "0".to_string();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Inf" } else { "-Inf" }.to_string();
    }
    let text = format!("{x:?}");
    text.strip_suffix(".0").map_or(text.clone(), str::to_string)
}

/// The printed summary of one opaque value (section 4.3's table).
fn opaque_summary(kind: Opaque, array: &ArrayRef, row: usize) -> String {
    match kind {
        Opaque::List => {
            let n = if let Some(a) = array.as_list_opt::<i32>() {
                i64::from(a.value_length(row))
            } else if let Some(a) = array.as_list_opt::<i64>() {
                a.value_length(row)
            } else if let Some(a) = array.as_fixed_size_list_opt() {
                i64::from(a.value_length())
            } else {
                0
            };
            format!("<list {n}>")
        }
        Opaque::Record => {
            let n = array.as_struct_opt().map_or(0, |s| s.num_columns());
            format!("<record {n}>")
        }
        Opaque::Bytes => format!("<bytes {}>", size_text(binary_len(array, row))),
        Opaque::FileRef => {
            let path = array
                .as_struct_opt()
                .and_then(|s| s.column_by_name("path"))
                .map(|p| {
                    if let Some(a) = p.as_string_opt::<i64>() {
                        a.value(row).to_string()
                    } else if let Some(a) = p.as_string_opt::<i32>() {
                        a.value(row).to_string()
                    } else {
                        String::new()
                    }
                })
                .unwrap_or_default();
            format!("<file {path}>")
        }
        Opaque::Geometry => {
            let bytes: Vec<u8> = if let Some(a) = array.as_binary_opt::<i64>() {
                a.value(row).to_vec()
            } else if let Some(a) = array.as_binary_opt::<i32>() {
                a.value(row).to_vec()
            } else {
                Vec::new()
            };
            format!("<{}>", wkb_kind(&bytes))
        }
        Opaque::Duration => {
            let micros = array
                .as_primitive_opt::<arrow_array::types::DurationMicrosecondType>()
                .map_or(0, |a| a.value(row));
            duration_text(micros)
        }
        Opaque::Period(frequency) => {
            let count = array
                .as_primitive_opt::<arrow_array::types::Int64Type>()
                .map_or(0, |a| a.value(row));
            period_text(frequency, count)
        }
    }
}

fn binary_len(array: &ArrayRef, row: usize) -> usize {
    if let Some(a) = array.as_binary_opt::<i64>() {
        a.value_length(row) as usize
    } else if let Some(a) = array.as_binary_opt::<i32>() {
        a.value_length(row) as usize
    } else {
        0
    }
}

/// `842 B`, `2.1 kB`, `3.0 MB`: decimal units, one decimal from a kilobyte.
fn size_text(bytes: usize) -> String {
    if bytes < 1000 {
        format!("{bytes} B")
    } else if bytes < 1_000_000 {
        format!("{:.1} kB", bytes as f64 / 1000.0)
    } else if bytes < 1_000_000_000 {
        format!("{:.1} MB", bytes as f64 / 1_000_000.0)
    } else {
        format!("{:.1} GB", bytes as f64 / 1_000_000_000.0)
    }
}

/// The geometry kind of a well-known-binary value: byte order, then the type code (its last
/// three digits; the thousands mark Z, M and ZM forms).
fn wkb_kind(bytes: &[u8]) -> &'static str {
    if bytes.len() < 5 {
        return "geometry";
    }
    let code = if bytes[0] == 1 {
        u32::from_le_bytes([bytes[1], bytes[2], bytes[3], bytes[4]])
    } else {
        u32::from_be_bytes([bytes[1], bytes[2], bytes[3], bytes[4]])
    };
    match code % 1000 {
        1 => "point",
        2 => "linestring",
        3 => "polygon",
        4 => "multipoint",
        5 => "multilinestring",
        6 => "multipolygon",
        7 => "geometrycollection",
        _ => "geometry",
    }
}

/// `3d 04:00`, `04:30`, `00:00:07.5`: days when there are any, then hours and minutes, seconds
/// when they are not whole minutes.
fn duration_text(micros: i64) -> String {
    let sign = if micros < 0 { "-" } else { "" };
    let total = micros.unsigned_abs();
    let days = total / 86_400_000_000;
    let hours = (total / 3_600_000_000) % 24;
    let minutes = (total / 60_000_000) % 60;
    let seconds_micros = total % 60_000_000;
    let mut text = sign.to_string();
    if days > 0 {
        text.push_str(&format!("{days}d "));
    }
    text.push_str(&format!("{hours:02}:{minutes:02}"));
    if seconds_micros > 0 {
        let seconds = seconds_micros as f64 / 1_000_000.0;
        text.push_str(&format!(":{}", trim_seconds(seconds)));
    }
    text
}

fn trim_seconds(seconds: f64) -> String {
    let text = format!("{seconds:09.6}");
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    trimmed.to_string()
}

/// `2019`, `2019Q4`, `2019-03`, `2019w05`, `2019-03-05`, `FY2019-20`: a period from its count
/// since 1970 at its frequency.
fn period_text(frequency: Frequency, count: i64) -> String {
    match frequency {
        Frequency::Year => format!("{}", 1970 + count),
        Frequency::Quarter => format!("{}Q{}", 1970 + count.div_euclid(4), count.rem_euclid(4) + 1),
        Frequency::Month => format!(
            "{}-{:02}",
            1970 + count.div_euclid(12),
            count.rem_euclid(12) + 1
        ),
        Frequency::Day => match i32::try_from(count) {
            Ok(days) => zeff_dates::format_iso_date(days),
            Err(_) => format!("day {count}"),
        },
        Frequency::Week => {
            // Week 0 begins on Monday 5 January 1970; the ISO week-year and week of its Monday.
            let monday_days = 4 + count * 7;
            match i32::try_from(monday_days) {
                Ok(days) => {
                    let (year, week) = iso_week(days);
                    format!("{year}w{week:02}")
                }
                Err(_) => format!("week {count}"),
            }
        }
        Frequency::FiscalYear { .. } => {
            let year = 1970 + count;
            format!("FY{year}-{:02}", (year + 1).rem_euclid(100))
        }
    }
}

/// The ISO 8601 week-year and week number of a day given as days since 1970-01-01.
fn iso_week(days: i32) -> (i32, u32) {
    let (year, _, _) = zeff_dates::civil_from_days(days);
    // 1970-01-01 was a Thursday: weekday with Monday = 1 ... Sunday = 7.
    let weekday = (days.rem_euclid(7) + 3) % 7 + 1;
    let ordinal = days - zeff_dates::days_from_civil(year, 1, 1).unwrap_or(days) + 1;
    let week = (ordinal - weekday + 10).div_euclid(7);
    if week < 1 {
        let previous = year - 1;
        (previous, weeks_in_year(previous))
    } else if week > weeks_in_year(year) as i32 {
        (year + 1, 1)
    } else {
        (year, week as u32)
    }
}

/// 52 or 53: a year has 53 ISO weeks when it begins on a Thursday, or on a Wednesday in a leap
/// year.
fn weeks_in_year(year: i32) -> u32 {
    let first = zeff_dates::days_from_civil(year, 1, 1).unwrap_or(0);
    let weekday = (first.rem_euclid(7) + 3) % 7 + 1;
    if weekday == 4 || (weekday == 3 && zeff_dates::is_leap_year(year)) {
        53
    } else {
        52
    }
}

fn category_label(array: &DictionaryArray<Int32Type>, row: usize) -> &str {
    let code = array.keys().value(row);
    let values = array.values().as_string::<i32>();
    usize::try_from(code)
        .ok()
        .filter(|c| *c < values.len())
        .map_or("", |c| values.value(c))
}
