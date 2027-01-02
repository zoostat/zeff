//! A table as Arrow IPC bytes and back (Engine and Project Specification, section 8.3, point 5:
//! frames leave the engine as Arrow IPC whose fields carry each column type's extension name and
//! version and the column's metadata). The cache of 0.11.0 uses the stream of [`write`] and
//! [`read`], which holds only what an engine wrote.
//!
//! An Arrow file, `.arrow` or `.feather`, is the same content in Arrow's file layout, which
//! begins and ends with `ARROW1` and has a footer that says where each part lies
//! ([`write_file`], [`read_file`]; Language Reference, section 6.1). A file another tool wrote
//! is read too. Its columns have no extension name of Zeff's, so each is read by its Arrow type
//! (`foreign`), and the file may hold several record batches, which are joined, with their
//! buffers packed by LZ4 or by zstd.

use crate::column::{CategoryInfo, Column, ColumnError, ColumnType, Contrast};
use crate::declaration::Opaque;
use crate::foreign::{Change, ForeignError, column_from, type_of};
use crate::metadata::{
    FrameMetadata, Metadata, MetadataKey, format_json_string, format_json_strings,
    format_value_labels, parse_json_string, parse_json_strings, parse_value_labels,
};
use crate::table::Table;
use arrow_array::cast::AsArray;
use arrow_array::types::Int32Type;
use arrow_array::{Array, ArrayRef, DictionaryArray, Int32Array, RecordBatch};
use arrow_buffer::{ArrowNativeType, BooleanBuffer, NullBuffer};
use arrow_data::ArrayData;
use arrow_ipc::reader::{FileReader, StreamReader};
use arrow_ipc::writer::{FileWriter, StreamWriter};
use arrow_schema::{ArrowError, DataType, Field, FieldRef, Schema, SchemaRef};
use std::collections::HashMap;
use std::io::Cursor;
use std::sync::Arc;

/// Why IPC bytes could not become a table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IpcError {
    /// The bytes are not an Arrow IPC stream, or the stream is damaged.
    Malformed(String),
    /// A field has an extension name no engine wrote, or a storage type Zeff has no type for.
    UnknownType { field: String, found: String },
    /// A field's array does not hold what its type declares.
    Storage { field: String, error: ColumnError },
    /// The stream holds several record batches; a Zeff frame is written as one.
    SeveralBatches(usize),
    /// A column of another tool's file has no type in Zeff, or a value no Zeff type holds.
    Foreign { field: String, error: ForeignError },
    /// The file's buffers are packed in a way this engine does not unpack: `zstd`.
    Compression(&'static str),
    /// A Feather file of the first version, which is not Arrow's file layout.
    FeatherV1,
    /// Two columns of the file have one name.
    RepeatedName(String),
    /// A column asked for by name is not in the file. The file's columns follow.
    NoColumn { name: String, names: Vec<String> },
    /// The file is read by the readers' file of the browser's build, which the engine has not
    /// been given yet (`crate::readers`).
    NoReaders,
    /// The readers' file ended while it read the file, as it does where memory runs out.
    NoRoom,
}

impl std::fmt::Display for IpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IpcError::Malformed(e) => write!(f, "not an Arrow IPC stream: {e}"),
            IpcError::UnknownType { field, found } => {
                write!(
                    f,
                    "the field `{field}` has a type Zeff does not know: {found}"
                )
            }
            IpcError::Storage { field, error } => {
                write!(
                    f,
                    "the field `{field}` does not hold its declared type: {error}"
                )
            }
            IpcError::SeveralBatches(n) => {
                write!(f, "the stream holds {n} record batches; a frame is one")
            }
            IpcError::Foreign { field, error } => write!(f, "the field `{field}`: {error}"),
            IpcError::Compression(how) => write!(f, "the buffers are packed with {how}"),
            IpcError::FeatherV1 => write!(f, "a Feather file of the first version"),
            IpcError::RepeatedName(name) => write!(f, "two fields are called `{name}`"),
            IpcError::NoColumn { name, .. } => write!(f, "the file has no column `{name}`"),
            IpcError::NoReaders => write!(f, "the readers' file has not been given"),
            IpcError::NoRoom => write!(f, "the readers' file ran out of memory"),
        }
    }
}

impl std::error::Error for IpcError {}

const EXTENSION_NAME: &str = "ARROW:extension:name";
const EXTENSION_METADATA: &str = "ARROW:extension:metadata";
// The keys of the Zeff Parquet profile, version 1 (Engine and Project Specification, section
// 8.7; `docs/spec/zeff_parquet_profile.md`). Every Arrow stream, Arrow file and Parquet file
// the engine writes has them, and a reader that does not know a key passes it by.

/// The key of the file's metadata that says the file follows the profile.
pub const PROFILE: &str = "zeff.profile";
/// The profile's version, which changes only with an edition.
pub const PROFILE_VERSION: &str = "1";
/// The version of the engine that wrote a kept file.
pub const ENGINE: &str = "zeff.engine";
const SOURCE: &str = "zeff.source";
/// The panel declaration: a JSON object of `unit` and `time`, each a variable's name.
const PANEL: &str = "zeff.panel";
const FREQUENCY: &str = "zeff.frequency";
const ORDERED: &str = "zeff.ordered";
const CONTRAST: &str = "zeff.contrast";
/// The levels of a category, in their order, as a JSON array of texts. A Parquet file has
/// it, since such a file keeps only the levels its rows hold. An Arrow file keeps the levels
/// themselves, as the column's dictionary.
pub(crate) const LEVELS: &str = "zeff.levels";
/// Every column's keys once more, as one JSON object by the column's name, in the file's own
/// metadata. A kept file has it, for the tools that show a file's keys and not a field's:
/// R's `arrow` is one (zeff_open_decisions.md, #407). The engine reads the fields' keys.
pub const COLUMNS: &str = "zeff.columns";
/// What every key of a column's store begins with: `zeff.label`, `zeff.value_labels`.
const STORE: &str = "zeff.";

/// What a file is written with beyond its table.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Layout<'a> {
    /// The engine's version, in a file `save` writes.
    pub engine: Option<&'a str>,
    /// Whether each category's levels are written as a key of its field, as a Parquet file
    /// needs.
    pub levels: bool,
    /// Whether the columns' keys are repeated in the file's own metadata, as a kept file
    /// has them.
    pub columns: bool,
    /// Whether the table is only looked at, as for a hash of it: it is then left as it was
    /// (`Table::columns_looked_at`). The bytes are the same either way.
    pub looked_at: bool,
}

/// Whether a key of the store may be kept as the JSON its text already is: an object of
/// codes to labels, an array of codes. Every other key is a text, kept as one JSON string.
fn kept_as_written(key: MetadataKey) -> bool {
    matches!(key, MetadataKey::ValueLabels | MetadataKey::MissingCodes)
}

/// An entry of the store as the JSON the profile keeps: the entry itself where it is a JSON
/// object or array already and its key is of that kind, and one JSON string otherwise.
fn entry_json(key: MetadataKey, value: &str) -> String {
    if kept_as_written(key)
        && (parse_value_labels(value).is_some() || parse_json_strings(value).is_some())
    {
        value.to_string()
    } else {
        format_json_string(value)
    }
}

/// The key `zeff.columns`: one JSON object of every column by its name, each with the name
/// of its type and what its field says, a text as a JSON string, the levels as an array and
/// the order of a category as `true` or `false`.
fn columns_json(table: &Table) -> String {
    let mut out = String::from("{");
    for (at, (name, column)) in table.columns().enumerate() {
        if at > 0 {
            out.push_str(", ");
        }
        let declaration = column.ty().declaration();
        out.push_str(&format_json_string(name));
        out.push_str(": {\"type\": ");
        out.push_str(&format_json_string(declaration.extension_name));
        let mut entry = |key: &str, json: &str| {
            out.push_str(", ");
            out.push_str(&format_json_string(key));
            out.push_str(": ");
            out.push_str(json);
        };
        if let ColumnType::Opaque(Opaque::Period(frequency)) = column.ty() {
            entry("frequency", &format_json_string(&frequency.as_str()));
        }
        if let Some(levels) = column.levels() {
            entry("levels", &format_json_strings(&levels));
        }
        if let Some(info) = column.category_info() {
            entry("ordered", &info.ordered.to_string());
            entry("contrast", &format_json_string(info.contrast.as_str()));
        }
        for (key, value) in column.metadata().iter() {
            entry(key.as_str(), &entry_json(key, value));
        }
        out.push('}');
    }
    out.push('}');
    out
}

/// The field metadata of a column: its type's extension name and version, and its store.
fn field_metadata(column: &Column, layout: Layout<'_>) -> HashMap<String, String> {
    let declaration = column.ty().declaration();
    let mut metadata = HashMap::new();
    metadata.insert(
        EXTENSION_NAME.to_string(),
        declaration.extension_name.to_string(),
    );
    metadata.insert(
        EXTENSION_METADATA.to_string(),
        match column.ty() {
            // GeoArrow keeps a JSON object beside its name, with the coordinate reference
            // system where one is known.
            ColumnType::Opaque(Opaque::Geometry) => match column.metadata().get(MetadataKey::Crs) {
                Some(crs) => format!("{{\"crs\": {}}}", format_json_string(crs)),
                None => "{}".to_string(),
            },
            _ => format!("version={}", declaration.extension_version),
        },
    );
    if let ColumnType::Opaque(Opaque::Period(frequency)) = column.ty() {
        metadata.insert(FREQUENCY.to_string(), frequency.as_str());
    }
    if let Some(info) = column.category_info() {
        metadata.insert(ORDERED.to_string(), info.ordered.to_string());
        metadata.insert(CONTRAST.to_string(), info.contrast.as_str().to_string());
    }
    if layout.levels
        && let Some(levels) = column.levels()
    {
        metadata.insert(LEVELS.to_string(), format_json_strings(&levels));
    }
    for (key, value) in column.metadata().iter() {
        metadata.insert(format!("{STORE}{}", key.as_str()), entry_json(key, value));
    }
    metadata
}

/// The metadata of the file: the profile's mark, and the frame's own store.
pub(crate) fn file_metadata(table: &Table, layout: Layout<'_>) -> Vec<(String, String)> {
    let mut metadata = Vec::new();
    if layout.columns {
        metadata.push((COLUMNS.to_string(), columns_json(table)));
    }
    if let Some(engine) = layout.engine {
        metadata.push((ENGINE.to_string(), engine.to_string()));
    }
    if let Some((unit, time)) = &table.metadata().panel {
        metadata.push((
            PANEL.to_string(),
            format_value_labels(&[("unit", unit), ("time", time)]),
        ));
    }
    metadata.push((PROFILE.to_string(), PROFILE_VERSION.to_string()));
    if let Some(source) = &table.metadata().source {
        metadata.push((SOURCE.to_string(), source.clone()));
    }
    metadata
}

/// Whether the bits past the last of `len` bits that start at `offset` share its byte and
/// are set: bits of other rows, which the Arrow writer would copy with that byte.
fn spare_bits_are_set(bytes: &[u8], offset: usize, len: usize) -> bool {
    let end = offset + len;
    len > 0
        && !end.is_multiple_of(8)
        && bytes
            .get(end / 8)
            .is_some_and(|last| last >> (end % 8) != 0)
}

/// Whether a list somewhere in the array is a part of a longer one: its rows do not use the
/// whole of the values it holds.
fn holds_part_of_a_list(array: &dyn Array) -> bool {
    fn part<O: arrow_array::OffsetSizeTrait>(list: &arrow_array::GenericListArray<O>) -> bool {
        let offsets = list.value_offsets();
        offsets.first().is_some_and(|first| first.as_usize() != 0)
            || offsets
                .last()
                .is_some_and(|last| last.as_usize() != list.values().len())
            || holds_part_of_a_list(list.values().as_ref())
    }
    match array.data_type() {
        DataType::List(_) => part(array.as_list::<i32>()),
        DataType::LargeList(_) => part(array.as_list::<i64>()),
        DataType::FixedSizeList(..) => {
            holds_part_of_a_list(array.as_fixed_size_list().values().as_ref())
        }
        DataType::Struct(_) => array
            .as_struct()
            .columns()
            .iter()
            .any(|column| holds_part_of_a_list(column.as_ref())),
        // No column of the engine is a map, a union or a run of equal values. One that came
        // from another tool's file is gathered afresh.
        DataType::Map(..) | DataType::Union(..) | DataType::RunEndEncoded(..) => true,
        _ => false,
    }
}

/// Whether the array would be written with bits that say nothing of its rows: marks of
/// rows past its end, or marks where no value is missing, which a reader does not keep.
fn is_unsettled(data: &ArrayData) -> bool {
    if let Some(nulls) = data.nulls() {
        let bits = nulls.inner();
        if nulls.null_count() == 0 || spare_bits_are_set(bits.values(), bits.offset(), bits.len()) {
            return true;
        }
    }
    if *data.data_type() == DataType::Boolean
        && spare_bits_are_set(data.buffers()[0].as_slice(), data.offset(), data.len())
    {
        return true;
    }
    data.child_data().iter().any(is_unsettled)
}

/// The array with its marks of missing values, and the values of a Bool array, held as its
/// own rows alone say, and no marks at all where no value is missing.
fn settle(data: ArrayData) -> ArrayData {
    let nulls = data
        .nulls()
        .filter(|nulls| nulls.null_count() > 0)
        .map(|nulls| {
            NullBuffer::new(BooleanBuffer::collect_bool(nulls.len(), |i| {
                nulls.is_valid(i)
            }))
        });
    let children: Vec<ArrayData> = data.child_data().iter().cloned().map(settle).collect();
    let values = (*data.data_type() == DataType::Boolean).then(|| {
        let bits = BooleanBuffer::new(data.buffers()[0].clone(), data.offset(), data.len());
        BooleanBuffer::collect_bool(bits.len(), |i| bits.value(i)).into_inner()
    });
    let mut builder = data.into_builder().nulls(nulls).child_data(children);
    if let Some(values) = values {
        builder = builder.offset(0).buffers(vec![values]);
    }
    builder
        .build()
        .expect("the array with its own marks is the array")
}

/// The rows of the array that hold no value: its own missing rows, and the rows `hidden`
/// under a missing row of the list or the record that holds it. `None` where every row holds
/// a value.
fn rows_without_a_value(
    array: &dyn Array,
    hidden: Option<&BooleanBuffer>,
) -> Option<BooleanBuffer> {
    let own = array
        .nulls()
        .filter(|nulls| nulls.null_count() > 0)
        .map(|nulls| !nulls.inner());
    let missing = match (own, hidden) {
        (Some(own), Some(hidden)) => &own | hidden,
        (Some(own), None) => own,
        (None, Some(hidden)) => hidden.clone(),
        (None, None) => return None,
    };
    (missing.count_set_bits() > 0).then_some(missing)
}

/// A number, a date or a time with nothing but zeros under the rows `missing`, and those
/// rows marked. `None` where the array is so already.
fn zeros_under_missing<T: arrow_array::ArrowPrimitiveType>(
    array: &arrow_array::PrimitiveArray<T>,
    missing: Option<&BooleanBuffer>,
    marked: bool,
) -> Option<arrow_array::PrimitiveArray<T>> {
    let missing = missing?;
    let width = std::mem::size_of::<T::Native>();
    // Compared as bytes: a negative zero is equal to zero and is other bytes.
    let bytes = array.values().inner().as_slice();
    let zeros = |row: usize| {
        bytes[row * width..(row + 1) * width]
            .iter()
            .all(|b| *b == 0)
    };
    if marked && missing.set_indices().all(zeros) {
        return None;
    }
    let mut values: Vec<T::Native> = array.values().to_vec();
    for row in missing.set_indices() {
        values[row] = T::Native::default();
    }
    Some(
        arrow_array::PrimitiveArray::<T>::new(values.into(), Some(NullBuffer::new(!missing)))
            .with_data_type(array.data_type().clone()),
    )
}

/// A text or binary array with no bytes under the rows `missing`, and those rows marked.
fn nothing_under_missing<T: arrow_array::types::ByteArrayType>(
    array: &arrow_array::GenericByteArray<T>,
    missing: Option<&BooleanBuffer>,
    marked: bool,
) -> Option<ArrayRef> {
    let missing = missing?;
    let offsets = array.value_offsets();
    if marked
        && missing
            .set_indices()
            .all(|row| offsets[row] == offsets[row + 1])
    {
        return None;
    }
    let held = offsets[array.len()].as_usize() - offsets[0].as_usize();
    let mut builder =
        arrow_array::builder::GenericByteBuilder::<T>::with_capacity(array.len(), held);
    for row in 0..array.len() {
        if missing.value(row) {
            builder.append_null();
        } else {
            builder.append_value(array.value(row));
        }
    }
    Some(Arc::new(builder.finish()))
}

/// A list with no items under the rows `missing`, those rows marked, and its items settled
/// in their turn.
fn no_items_under_missing<O: arrow_array::OffsetSizeTrait>(
    list: &arrow_array::GenericListArray<O>,
    missing: Option<&BooleanBuffer>,
    marked: bool,
) -> Option<ArrayRef> {
    let (DataType::List(field) | DataType::LargeList(field)) = list.data_type() else {
        return None;
    };
    let offsets = list.value_offsets();
    let lengths = |row: usize| offsets[row + 1].as_usize() - offsets[row].as_usize();
    let nulls = missing.map(|missing| NullBuffer::new(!missing));
    let empty = missing.is_none_or(|missing| missing.set_indices().all(|row| lengths(row) == 0));
    let (items, lengths): (ArrayRef, Vec<usize>) = if marked && empty {
        // The rows are as they should be: only what lies in the items can be amiss.
        let first = offsets[0].as_usize();
        let held = list
            .values()
            .slice(first, offsets[list.len()].as_usize() - first);
        let items = without_bytes_under_missing(&held, None)?;
        (items, (0..list.len()).map(lengths).collect())
    } else {
        let gone = |row: usize| missing.is_some_and(|missing| missing.value(row));
        let kept = (0..list.len())
            .filter(|row| !gone(*row))
            .flat_map(|row| offsets[row].as_usize() as u64..offsets[row + 1].as_usize() as u64);
        let kept = arrow_array::UInt64Array::from_iter_values(kept);
        let items = arrow_select::take::take(list.values().as_ref(), &kept, None)
            .expect("items of the list");
        let items = without_bytes_under_missing(&items, None).unwrap_or(items);
        let lengths = (0..list.len())
            .map(|row| if gone(row) { 0 } else { lengths(row) })
            .collect();
        (items, lengths)
    };
    Some(Arc::new(arrow_array::GenericListArray::<O>::new(
        field.clone(),
        arrow_buffer::OffsetBuffer::from_lengths(lengths),
        items,
        nulls,
    )))
}

/// The array with nothing under its missing values (section 8.7; release 0.11.0, step 30d):
/// zeros under a missing number, date, time or true-or-false value, no bytes under a missing
/// text, the first code under a missing category, no items under a missing list, and every
/// field of a missing record missing. What lies there is no part of the frame, and it
/// depends on how the frame was made: a column read from a Parquet file keeps a neighbouring
/// value where a column built by a script has a zero. Written as it lay, two equal frames
/// were two files with two hashes. `hidden` are the rows under a missing row of the list or
/// the record that holds the array. `None` where the array is so already, which nearly every
/// array is: it is then passed on, and nothing is copied.
fn without_bytes_under_missing(
    array: &ArrayRef,
    hidden: Option<&BooleanBuffer>,
) -> Option<ArrayRef> {
    let missing = rows_without_a_value(array.as_ref(), hidden);
    let missing = missing.as_ref();
    // Whether the array's own marks already say every row that holds no value.
    let marked = missing.map_or(0, BooleanBuffer::count_set_bits)
        == array.nulls().map_or(0, NullBuffer::null_count);
    let nulls = || missing.map(|missing| NullBuffer::new(!missing));
    let array: &dyn Array = array.as_ref();
    match array.data_type() {
        DataType::Boolean => {
            let missing = missing?;
            let values = array.as_boolean().values();
            if marked && (values & missing).count_set_bits() == 0 {
                return None;
            }
            Some(Arc::new(arrow_array::BooleanArray::new(
                values & &!missing,
                nulls(),
            )))
        }
        DataType::Utf8 => nothing_under_missing(array.as_string::<i32>(), missing, marked),
        DataType::LargeUtf8 => nothing_under_missing(array.as_string::<i64>(), missing, marked),
        DataType::Binary => nothing_under_missing(array.as_binary::<i32>(), missing, marked),
        DataType::LargeBinary => nothing_under_missing(array.as_binary::<i64>(), missing, marked),
        DataType::FixedSizeBinary(width) => {
            let missing = missing?;
            let fixed = array.as_fixed_size_binary();
            let zeros = |row: usize| fixed.value(row).iter().all(|b| *b == 0);
            if marked && missing.set_indices().all(zeros) {
                return None;
            }
            let mut bytes = Vec::with_capacity(fixed.len() * *width as usize);
            for row in 0..fixed.len() {
                if missing.value(row) {
                    bytes.extend(std::iter::repeat_n(0u8, *width as usize));
                } else {
                    bytes.extend_from_slice(fixed.value(row));
                }
            }
            Some(Arc::new(arrow_array::FixedSizeBinaryArray::new(
                *width,
                bytes.into(),
                nulls(),
            )))
        }
        DataType::List(_) => no_items_under_missing(array.as_list::<i32>(), missing, marked),
        DataType::LargeList(_) => no_items_under_missing(array.as_list::<i64>(), missing, marked),
        DataType::FixedSizeList(field, size) => {
            let list = array.as_fixed_size_list();
            let each = *size as usize;
            let below = missing.map(|missing| {
                BooleanBuffer::collect_bool(missing.len() * each, |item| missing.value(item / each))
            });
            let items = without_bytes_under_missing(list.values(), below.as_ref());
            if marked && items.is_none() {
                return None;
            }
            Some(Arc::new(arrow_array::FixedSizeListArray::new(
                field.clone(),
                *size,
                items.unwrap_or_else(|| list.values().clone()),
                nulls(),
            )))
        }
        DataType::Struct(fields) => {
            let record = array.as_struct();
            let settled: Vec<Option<ArrayRef>> = record
                .columns()
                .iter()
                .map(|column| without_bytes_under_missing(column, missing))
                .collect();
            if marked && settled.iter().all(Option::is_none) {
                return None;
            }
            if fields.is_empty() {
                return Some(Arc::new(arrow_array::StructArray::new_empty_fields(
                    record.len(),
                    nulls(),
                )));
            }
            let columns = settled
                .into_iter()
                .zip(record.columns())
                .map(|(settled, column)| settled.unwrap_or_else(|| column.clone()))
                .collect();
            Some(Arc::new(arrow_array::StructArray::new(
                fields.clone(),
                columns,
                nulls(),
            )))
        }
        DataType::Dictionary(..) => arrow_array::downcast_dictionary_array!(
            array => {
                // The first code, which is the zeros of every other type. The levels are
                // text and may hold a missing one where another tool wrote the file.
                let keys = zeros_under_missing(array.keys(), missing, marked);
                let levels = without_bytes_under_missing(array.values(), None);
                if keys.is_none() && levels.is_none() {
                    return None;
                }
                Some(Arc::new(DictionaryArray::new(
                    keys.unwrap_or_else(|| array.keys().clone()),
                    levels.unwrap_or_else(|| array.values().clone()),
                )))
            }
            _ => None
        ),
        // A layout that no column of the engine has (a view, a map, a union, a run of
        // equal values) is written as it lies.
        _ => arrow_array::downcast_primitive_array!(
            array => zeros_under_missing(array, missing, marked)
                .map(|settled| Arc::new(settled) as ArrayRef),
            _ => None
        ),
    }
}

/// The array as it is written: what its rows hold and nothing of any other row. A column cut
/// from a longer one shares that column's buffers, and the Arrow writer copies the last byte
/// of its marks whole, so the file of the first rows of a frame would say which of the next
/// rows are missing, and a frame read back from its file would be written as other bytes
/// than the frame it was. Nor is anything written of what lies under a missing value
/// ([`without_bytes_under_missing`]). A column that holds only its own rows, with nothing
/// under its missing values, which is nearly every column written, is passed on as it is.
fn as_written(array: ArrayRef) -> ArrayRef {
    let array = if holds_part_of_a_list(array.as_ref()) {
        let rows = arrow_array::UInt64Array::from_iter_values(0..array.len() as u64);
        arrow_select::take::take(array.as_ref(), &rows, None).expect("every row of the array")
    } else {
        array
    };
    let array = without_bytes_under_missing(&array, None).unwrap_or(array);
    let data = array.to_data();
    if is_unsettled(&data) {
        arrow_array::make_array(settle(data))
    } else {
        array
    }
}

/// The schema and the one record batch of a table, as every layout writes them.
pub(crate) fn schema_and_batch(
    table: &Table,
    layout: Layout<'_>,
) -> Result<(SchemaRef, RecordBatch), IpcError> {
    let mut fields = Vec::with_capacity(table.n_cols());
    let mut arrays: Vec<ArrayRef> = Vec::with_capacity(table.n_cols());
    let columns: Vec<(&String, std::borrow::Cow<'_, Column>)> = if layout.looked_at {
        table
            .columns_looked_at()
            .map(|(name, column)| (name, std::borrow::Cow::Owned(column)))
            .collect()
    } else {
        table
            .columns()
            .map(|(name, column)| (name, std::borrow::Cow::Borrowed(column)))
            .collect()
    };
    for (name, column) in &columns {
        let (name, column): (&String, &Column) = (name, column);
        let array = as_written(column.to_arrow());
        let mut field = Field::new(name, array.data_type().clone(), true)
            .with_metadata(field_metadata(column, layout));
        // Arrow keeps the order of a dictionary beside its type, where R and Python look for
        // it. Only an ordered category sets it, so every other field is written as before.
        // A Parquet file does not set it. Its dictionary has the levels its rows hold, in
        // the order they are met, and a reader that knows nothing of the profile would take
        // that order for the category's. The profile's keys say the order and the levels.
        if column.is_ordered() && !layout.levels {
            field = field.with_dict_is_ordered(true);
        }
        fields.push(field);
        arrays.push(array);
    }
    let schema_metadata: HashMap<String, String> =
        file_metadata(table, layout).into_iter().collect();
    let schema = Arc::new(Schema::new_with_metadata(fields, schema_metadata));
    let batch = RecordBatch::try_new_with_options(
        schema.clone(),
        arrays,
        &arrow_array::RecordBatchOptions::new().with_row_count(Some(table.rows())),
    )
    .map_err(malformed)?;
    Ok((schema, batch))
}

fn malformed(error: ArrowError) -> IpcError {
    IpcError::Malformed(error.to_string())
}

/// The table as one Arrow IPC stream.
pub fn write(table: &Table) -> Result<Vec<u8>, IpcError> {
    let (schema, batch) = schema_and_batch(table, Layout::default())?;
    let mut bytes = Vec::new();
    {
        let mut writer = StreamWriter::try_new(&mut bytes, &schema).map_err(malformed)?;
        writer.write(&batch).map_err(malformed)?;
        writer.finish().map_err(malformed)?;
    }
    Ok(bytes)
}

/// The table as a working copy of the import cache (Engine and Project Specification, section
/// 8.7): an Arrow file of one record batch that holds the table whole, each column under its
/// type's extension name with its store. Not `packed`, the buffers lie in the file as they lie
/// in memory, each at a multiple of 64 bytes, so that the file can be mapped and read where it
/// is. `packed`, each buffer is packed with LZ4, for a machine that cannot map a file and
/// keeps its files in little room, as a browser does.
pub fn write_copy(table: &Table, packed: bool) -> Result<Vec<u8>, IpcError> {
    let mut bytes = Vec::new();
    write_copy_to(table, packed, &mut bytes)?;
    Ok(bytes)
}

/// [`write_copy`] into `out` as the bytes are made, so that a copy written to a file is never
/// held whole in memory beside the table: the same bytes, in the same order.
pub fn write_copy_to(
    table: &Table,
    packed: bool,
    out: &mut dyn std::io::Write,
) -> Result<(), IpcError> {
    let (schema, batch) = schema_and_batch(table, Layout::default())?;
    let options = arrow_ipc::writer::IpcWriteOptions::default()
        .try_with_compression(packed.then_some(arrow_ipc::CompressionType::LZ4_FRAME))
        .map_err(malformed)?;
    let mut writer = FileWriter::try_new_with_options(out, &schema, options).map_err(malformed)?;
    writer.write(&batch).map_err(malformed)?;
    writer.finish().map_err(malformed)?;
    Ok(())
}

/// The table of a working copy [`write_copy`] wrote. Nothing is copied out of `bytes` where
/// the copy is not packed: each column's buffers are parts of `bytes`, which the table keeps
/// alive, so that a file mapped into memory is read only where a column is used.
///
/// A copy that is damaged is refused. The Arrow crate refuses most such files and stops at a
/// few, at a count that points outside a buffer. The stop is caught here, as the Parquet
/// reader catches its own, and nothing outlives the reading but its result. The engine reads
/// a copy only after its hash or its size and times were found unchanged, so that a damaged
/// copy does not come this far, in the browser's build either, where a stop cannot be caught.
///
/// `mapped` says that `bytes` are a file mapped into memory. Each column then knows that its
/// values lie in the file and keeps what is read of them, which is what the memory budget
/// counts it by (section 8.3, point 7). It is for a copy that is not packed: the columns of
/// a packed copy are unpacked into memory of their own and count as any column does.
pub fn read_copy(bytes: bytes::Bytes, mapped: bool) -> Result<Table, IpcError> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| copy_read(bytes, mapped)))
        .unwrap_or_else(|_| {
            Err(IpcError::Malformed(
                "the working copy is damaged".to_owned(),
            ))
        })
}

/// Refuses Arrow bytes in which a packed buffer says it unpacks to more than its packing can
/// give. Each packed buffer begins with the length it unpacks to, and the Arrow crate asks
/// for that much memory before it unpacks. A damaged length can be more than any machine
/// has, which ends the program where it stands, a stop that cannot be caught. LZ4 gives at
/// most 255 bytes for each byte it is given. zstd gives at most a block of 131,072 bytes for
/// the three bytes that head a block. A length within these bounds is left to the Arrow
/// crate, which then unpacks or refuses in its own words, as it does for everything else
/// this walk cannot follow. A batch that the footer of an Arrow file places outside the file
/// is refused too, for the same reason (release 0.11.0, step 66).
///
/// The walk gives the bytes that the packed buffers it met say they unpack to, with the 64
/// bytes to which the room of each is rounded: the memory the unpacking will ask for.
fn packed_lengths(bytes: &[u8]) -> Result<u64, IpcError> {
    let mut unpacked: u64 = 0;
    if bytes.starts_with(b"ARROW1") {
        // An Arrow file: each block where the footer says it lies, as the reader finds it.
        let Some(trailer_at) = bytes.len().checked_sub(10) else {
            return Ok(unpacked);
        };
        let Some(footer) = <[u8; 10]>::try_from(&bytes[trailer_at..])
            .ok()
            .and_then(|trailer| arrow_ipc::reader::read_footer_length(trailer).ok())
            .and_then(|length| trailer_at.checked_sub(length))
            .and_then(|footer_at| arrow_ipc::root_as_footer(&bytes[footer_at..trailer_at]).ok())
        else {
            return Ok(unpacked);
        };
        let blocks = footer
            .dictionaries()
            .into_iter()
            .flatten()
            .chain(footer.recordBatches().into_iter().flatten());
        // A block the footer places outside the file is refused here. The Arrow crate asks
        // for the memory of a block, by the lengths its footer gives, before it reads the
        // block, so that one damaged length would ask for more than any machine has.
        let outside =
            || IpcError::Malformed("the footer places a batch outside the file".to_owned());
        for block in blocks {
            let (Ok(at), Ok(head), Ok(body)) = (
                usize::try_from(block.offset()),
                usize::try_from(block.metaDataLength()),
                usize::try_from(block.bodyLength()),
            ) else {
                return Err(outside());
            };
            let Some(whole) = at
                .checked_add(head)
                .and_then(|end| end.checked_add(body))
                .and_then(|end| bytes.get(at..end))
            else {
                return Err(outside());
            };
            let skip = if whole.get(..4) == Some(&[0xff; 4][..]) {
                8
            } else {
                4
            };
            if let Some(message) = whole
                .get(skip..)
                .and_then(|rest| arrow_ipc::root_as_message(rest).ok())
            {
                unpacked = unpacked.saturating_add(message_lengths(&message, &whole[head..])?);
            }
        }
        return Ok(unpacked);
    }
    // A stream: a message after a message, each an optional mark, the length of its head, the
    // head, and its body.
    let mut at: usize = 0;
    loop {
        let mut length_at = at;
        if bytes.get(at..at.saturating_add(4)) == Some(&[0xff; 4][..]) {
            length_at += 4;
        }
        let Some(head_length) = bytes
            .get(length_at..length_at.saturating_add(4))
            .and_then(|four| <[u8; 4]>::try_from(four).ok())
            .map(i32::from_le_bytes)
            .and_then(|length| usize::try_from(length).ok())
            .filter(|length| *length > 0)
        else {
            return Ok(unpacked);
        };
        let head_at = length_at + 4;
        let Some(head) = bytes.get(head_at..head_at.saturating_add(head_length)) else {
            return Ok(unpacked);
        };
        let Ok(message) = arrow_ipc::root_as_message(head) else {
            return Ok(unpacked);
        };
        let body_at = head_at + head_length;
        let Some(body) = usize::try_from(message.bodyLength())
            .ok()
            .and_then(|length| bytes.get(body_at..body_at.saturating_add(length)))
        else {
            return Ok(unpacked);
        };
        unpacked = unpacked.saturating_add(message_lengths(&message, body)?);
        at = body_at + body.len();
    }
}

/// [`packed_lengths`] for one message and its body.
fn message_lengths(message: &arrow_ipc::Message<'_>, body: &[u8]) -> Result<u64, IpcError> {
    const BLOCK: u128 = 131_072;
    let mut unpacked: u64 = 0;
    let batch = match message.header_type() {
        arrow_ipc::MessageHeader::RecordBatch => message.header_as_record_batch(),
        arrow_ipc::MessageHeader::DictionaryBatch => message
            .header_as_dictionary_batch()
            .and_then(|dictionary| dictionary.data()),
        _ => None,
    };
    let Some(batch) = batch else {
        return Ok(unpacked);
    };
    let most: u128 = match batch.compression().map(|compression| compression.codec()) {
        Some(arrow_ipc::CompressionType::LZ4_FRAME) => 255,
        Some(arrow_ipc::CompressionType::ZSTD) => BLOCK / 3 + 1,
        _ => return Ok(unpacked),
    };
    for buffer in batch.buffers().into_iter().flatten() {
        let (Ok(offset), Ok(length)) = (
            usize::try_from(buffer.offset()),
            usize::try_from(buffer.length()),
        ) else {
            continue;
        };
        if length < 8 {
            continue;
        }
        let Some(stated) = body
            .get(offset..offset.saturating_add(8))
            .and_then(|eight| <[u8; 8]>::try_from(eight).ok())
            .map(i64::from_le_bytes)
        else {
            continue;
        };
        // -1 marks a buffer left as it was, and 0 an empty one.
        if stated == -1 || stated == 0 {
            continue;
        }
        let possible = (length as u128 - 8) * most + BLOCK;
        if stated < 0 || stated as u128 > possible {
            return Err(IpcError::Malformed(
                "a packed buffer says it unpacks to more than it can hold".to_owned(),
            ));
        }
        unpacked = unpacked.saturating_add(stated as u64).saturating_add(64);
    }
    Ok(unpacked)
}

/// The memory that reading a working copy asks for beyond its own bytes: what its packed
/// buffers unpack to, and nothing for a copy that is not packed, whose columns are read where
/// they lie. `None` for bytes that are no copy.
pub fn copy_unpacks_to(bytes: &[u8]) -> Option<u64> {
    packed_lengths(bytes).ok()
}

/// [`Column::from_arrow_kept`] for a column of a copy mapped into memory.
fn kept_in_a_file(array: ArrayRef, ty: ColumnType) -> Result<Column, ColumnError> {
    Column::from_arrow_kept(array, ty).map(Column::lying_in_a_file)
}

fn copy_read(bytes: bytes::Bytes, mapped: bool) -> Result<Table, IpcError> {
    packed_lengths(&bytes)?;
    let buffer = arrow_buffer::Buffer::from(bytes);
    let short = || IpcError::Malformed("the working copy has no footer".to_owned());
    let trailer_at = buffer.len().checked_sub(10).ok_or_else(short)?;
    if !buffer.starts_with(b"ARROW1") {
        return Err(short());
    }
    let trailer: [u8; 10] = buffer[trailer_at..].try_into().map_err(|_| short())?;
    let length = arrow_ipc::reader::read_footer_length(trailer).map_err(malformed)?;
    let footer_at = trailer_at.checked_sub(length).ok_or_else(short)?;
    let footer = arrow_ipc::root_as_footer(&buffer[footer_at..trailer_at])
        .map_err(|error| IpcError::Malformed(format!("the footer cannot be read: {error:?}")))?;
    let schema: SchemaRef = Arc::new(
        arrow_ipc::convert::try_fb_to_schema(footer.schema().ok_or_else(short)?)
            .map_err(malformed)?,
    );
    // A part of the buffer, where the footer says a block lies. A block that runs past the
    // end is a damaged file, not a reason to stop the engine.
    let part = |block: &arrow_ipc::Block| -> Result<arrow_buffer::Buffer, IpcError> {
        let at = usize::try_from(block.offset()).map_err(|_| short())?;
        let length = usize::try_from(block.bodyLength())
            .ok()
            .zip(usize::try_from(block.metaDataLength()).ok())
            .and_then(|(body, head)| body.checked_add(head))
            .ok_or_else(short)?;
        match at.checked_add(length) {
            Some(end) if end <= footer_at => Ok(buffer.slice_with_length(at, length)),
            _ => Err(short()),
        }
    };
    let mut decoder = arrow_ipc::reader::FileDecoder::new(schema.clone(), footer.version());
    for block in footer.dictionaries().iter().flatten() {
        decoder
            .read_dictionary(block, &part(block)?)
            .map_err(read_error)?;
    }
    let mut batches = Vec::new();
    for block in footer.recordBatches().iter().flatten() {
        if let Some(batch) = decoder
            .read_record_batch(block, &part(block)?)
            .map_err(read_error)?
        {
            batches.push(batch);
        }
    }
    if batches.len() > 1 {
        return Err(IpcError::SeveralBatches(batches.len()));
    }
    table_of(
        &schema,
        batches.first(),
        if mapped {
            kept_in_a_file
        } else {
            Column::from_arrow_kept
        },
    )
}

/// The table as an Arrow file: one record batch, its buffers not packed, so that the bytes are
/// the same on every machine and the file can be mapped into memory as it lies.
pub fn write_file(table: &Table) -> Result<Vec<u8>, IpcError> {
    file_of(table, Layout::default())
}

/// [`write_file`] for a file that is kept, as `save` writes one: it says which engine wrote
/// it, under the profile's key `zeff.engine`, and repeats the columns' keys under
/// `zeff.columns`.
pub fn write_file_by(table: &Table, engine: &str) -> Result<Vec<u8>, IpcError> {
    file_of(
        table,
        Layout {
            engine: Some(engine),
            levels: false,
            columns: true,
            looked_at: false,
        },
    )
}

/// The bytes of [`write_file`] given to `out` and not kept, for a hash of the table. The
/// table is left as it was: no pending column is gathered into it, and no column that lies
/// in a file is counted as read, so that taking the hash changes nothing a run would
/// otherwise do or be refused.
pub fn look_at_file(table: &Table, out: &mut dyn std::io::Write) -> Result<(), IpcError> {
    file_to(
        table,
        Layout {
            looked_at: true,
            ..Layout::default()
        },
        out,
    )
}

fn file_to(
    table: &Table,
    layout: Layout<'_>,
    out: &mut dyn std::io::Write,
) -> Result<(), IpcError> {
    let (schema, batch) = schema_and_batch(table, layout)?;
    let mut writer = FileWriter::try_new(out, &schema).map_err(malformed)?;
    writer.write(&batch).map_err(malformed)?;
    writer.finish().map_err(malformed)?;
    Ok(())
}

fn file_of(table: &Table, layout: Layout<'_>) -> Result<Vec<u8>, IpcError> {
    let mut bytes = Vec::new();
    file_to(table, layout, &mut bytes)?;
    Ok(bytes)
}

/// An Arrow file read: the table, and what reading changed in the columns another tool wrote,
/// each with its column's name.
#[derive(Debug, Clone, PartialEq)]
pub struct FileContents {
    pub table: Table,
    pub changes: Vec<(String, Change)>,
    /// The engine the file names as its writer, under the profile's key `zeff.engine`: a file
    /// that `save` wrote names one, and a file of another tool names none.
    pub engine: Option<String>,
}

/// An error of the Arrow crate while reading a file. What it says of buffers it was not built
/// to unpack is told apart from a damaged file.
fn read_error(error: ArrowError) -> IpcError {
    let text = error.to_string();
    if text.contains("zstd") {
        IpcError::Compression("zstd")
    } else {
        IpcError::Malformed(text)
    }
}

/// The place in a file of each column asked for by name, in the order asked. A name the file
/// does not have is an error that lists the file's names, and so is a name two columns have.
/// It is public for the kernel's Parquet reader, which chooses columns the same way.
pub(crate) fn places_of(names: &[&String], asked: &[String]) -> Result<Vec<usize>, IpcError> {
    let mut places = Vec::with_capacity(asked.len());
    for name in asked {
        let mut found = names.iter().enumerate().filter(|(_, n)| **n == name);
        let Some((place, _)) = found.next() else {
            return Err(IpcError::NoColumn {
                name: name.clone(),
                names: names.iter().map(|n| (*n).clone()).collect(),
            });
        };
        if found.next().is_some() {
            return Err(IpcError::RepeatedName(name.clone()));
        }
        places.push(place);
    }
    Ok(places)
}

/// The schema of an Arrow file, or of a stream kept in a file, from its head alone.
fn schema_of(bytes: &[u8]) -> Result<SchemaRef, IpcError> {
    if bytes.starts_with(b"FEA1") {
        Err(IpcError::FeatherV1)
    } else if bytes.starts_with(b"ARROW1") {
        footer_schema(bytes).map_err(read_error)
    } else {
        Ok(StreamReader::try_new(Cursor::new(bytes), None)
            .map_err(read_error)?
            .schema())
    }
}

/// The schema an Arrow file keeps in its footer, read as the Arrow crate's own reader reads
/// it and with its words for a footer that is not one. Nothing else of the file is opened: no
/// dictionary and no batch, so that a file's names and types are told without unpacking it.
fn footer_schema(bytes: &[u8]) -> Result<SchemaRef, ArrowError> {
    let short = || ArrowError::ParseError("Arrow file does not contain correct footer".to_owned());
    let trailer_at = bytes.len().checked_sub(10).ok_or_else(short)?;
    let trailer: [u8; 10] = bytes[trailer_at..].try_into().map_err(|_| short())?;
    let length = arrow_ipc::reader::read_footer_length(trailer)?;
    let footer_at = trailer_at.checked_sub(length).ok_or_else(short)?;
    let footer = arrow_ipc::root_as_footer(&bytes[footer_at..trailer_at]).map_err(|error| {
        ArrowError::ParseError(format!("Unable to get root as footer: {error:?}"))
    })?;
    let schema = footer
        .schema()
        .ok_or_else(|| ArrowError::ParseError("Unable to get schema from IPC Footer".to_owned()))?;
    if !schema.endianness().equals_to_target_endianness() {
        return Err(ArrowError::IpcError(
            "the endianness of the source system does not match the endianness of the target system."
                .to_owned(),
        ));
    }
    Ok(Arc::new(arrow_ipc::convert::try_fb_to_schema(schema)?))
}

/// The schema and the record batches of an Arrow file, or of a stream kept in a file: every
/// column, or those `columns` names, in the order it names them. A column not asked for is
/// not unpacked.
fn schema_and_batches(
    bytes: &[u8],
    columns: Option<&[String]>,
) -> Result<(SchemaRef, Vec<RecordBatch>), IpcError> {
    let places = match columns {
        None => None,
        Some(asked) => {
            let schema = schema_of(bytes)?;
            let names: Vec<&String> = schema.fields().iter().map(|f| f.name()).collect();
            Some(places_of(&names, asked)?)
        }
    };
    if bytes.starts_with(b"FEA1") {
        return Err(IpcError::FeatherV1);
    }
    packed_lengths(bytes)?;
    let (schema, batches): (SchemaRef, Vec<RecordBatch>) = if bytes.starts_with(b"ARROW1") {
        let reader = FileReader::try_new(Cursor::new(bytes), places.clone()).map_err(read_error)?;
        let schema = reader.schema();
        (
            schema,
            reader.collect::<Result<_, _>>().map_err(read_error)?,
        )
    } else {
        let reader =
            StreamReader::try_new(Cursor::new(bytes), places.clone()).map_err(read_error)?;
        let schema = reader.schema();
        (
            schema,
            reader.collect::<Result<_, _>>().map_err(read_error)?,
        )
    };
    Ok((schema, batches))
}

/// The result of `reading` an Arrow file, with a stop inside the Arrow crate turned into a
/// refusal, as the Parquet reader's is (`crate::parquet`).
///
/// The crate refuses nearly every file that is not as the format says. On some damaged
/// batches it stops instead, as where a batch gives a column fewer bytes than its rows need
/// (the fuzz target of the reader met it at once, release 0.11.0, step 66). A damaged file is
/// the user's to hear of as a damaged file, and not as a fault of the engine, so the stop is
/// caught here. Nothing outlives the reading but its result, so nothing is left half done.
///
/// In the browser's build a stop cannot be caught. There the files a script imports are read
/// by the readers' file of the build, whose stop the engine is told of ([`APART`]; release
/// 0.12.0, step 11; open decision #454).
fn or_damaged<T>(reading: impl FnOnce() -> Result<T, IpcError>) -> Result<T, IpcError> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(reading)).unwrap_or_else(|_| {
        Err(IpcError::Malformed(
            crate::readers::STOPPED_BATCH.to_owned(),
        ))
    })
}

/// Whether the Arrow files a script imports are read by the readers' file of the build, and
/// not by the engine's own file (Engine and Project Specification, section 2.1; open decision
/// #454; release 0.12.0, step 11). The engine built for the browser cannot catch a stop of the
/// Arrow crate on a damaged batch, and the readers' file can be stopped without the engine
/// ending. So there [`file_schema`], [`file_names`], [`file_schema_columns`] and
/// [`read_file_columns`], which are what `import` asks of an Arrow file, are each a question
/// to the readers' file. The copies the engine keeps of its own frames are read by
/// [`read_copy`] and [`read`], and the tables of a stored result by [`read_file`]: those are
/// files the engine wrote, and they stay with the engine.
const APART: bool = cfg!(feature = "readers-apart");

/// The names and types of the columns of an Arrow file, from its schema alone.
pub fn file_schema(bytes: &[u8]) -> Result<Vec<(String, ColumnType)>, IpcError> {
    if APART {
        return crate::readers::arrow_schema(bytes, None);
    }
    file_schema_here(bytes)
}

/// [`file_schema`] by the reader of this file: what the native engine and the readers' file
/// run.
pub(crate) fn file_schema_here(bytes: &[u8]) -> Result<Vec<(String, ColumnType)>, IpcError> {
    or_damaged(|| schema_columns(schema_of(bytes)?.as_ref()))
}

/// The names of the columns of an Arrow file, in its order. A column of a type Zeff has none
/// for is named like any other, since it is only refused when it is read.
pub fn file_names(bytes: &[u8]) -> Result<Vec<String>, IpcError> {
    if APART {
        return crate::readers::arrow_names(bytes);
    }
    file_names_here(bytes)
}

/// [`file_names`] by the reader of this file.
pub(crate) fn file_names_here(bytes: &[u8]) -> Result<Vec<String>, IpcError> {
    or_damaged(|| Ok(schema_names(schema_of(bytes)?.as_ref())))
}

/// The names and types of the columns `columns` names, in the order it names them.
pub fn file_schema_columns(
    bytes: &[u8],
    columns: &[String],
) -> Result<Vec<(String, ColumnType)>, IpcError> {
    if APART {
        return crate::readers::arrow_schema(bytes, Some(columns));
    }
    file_schema_columns_here(bytes, columns)
}

/// [`file_schema_columns`] by the reader of this file.
pub(crate) fn file_schema_columns_here(
    bytes: &[u8],
    columns: &[String],
) -> Result<Vec<(String, ColumnType)>, IpcError> {
    or_damaged(|| chosen_columns(schema_of(bytes)?.as_ref(), columns))
}

/// The names of the fields of a schema.
pub(crate) fn schema_names(schema: &Schema) -> Vec<String> {
    schema.fields().iter().map(|f| f.name().clone()).collect()
}

/// The names and Zeff types of the fields of a schema that `columns` names, in its order.
pub(crate) fn chosen_columns(
    schema: &Schema,
    columns: &[String],
) -> Result<Vec<(String, ColumnType)>, IpcError> {
    let names: Vec<&String> = schema.fields().iter().map(|f| f.name()).collect();
    let places = places_of(&names, columns)?;
    let chosen = schema.project(&places).map_err(malformed)?;
    schema_columns(&chosen)
}

/// The names and Zeff types of the columns an Arrow schema describes. It is public for the
/// kernel's Parquet reader, which is given an Arrow schema by the Parquet crate.
pub(crate) fn schema_columns(schema: &Schema) -> Result<Vec<(String, ColumnType)>, IpcError> {
    sizes_stand(schema)?;
    let mut columns = Vec::with_capacity(schema.fields().len());
    for field in schema.fields() {
        let ty = match declared_type(field) {
            Some(ty) => ty,
            None => type_of(field.data_type()).ok_or_else(|| IpcError::Foreign {
                field: field.name().clone(),
                error: ForeignError::NoType(field.data_type().to_string()),
            })?,
        };
        columns.push((field.name().clone(), ty));
    }
    Ok(columns)
}

/// Refuses a schema in which a list or bytes of a fixed size have a negative size (release
/// 0.12.0, step 7a). The Arrow crate holds the size against the values of a column, so a
/// file with no values at all passed: the nightly fuzzing of the reader met one that was
/// read as a table of no rows, kept as a working copy, and then refused as that copy. The
/// schema is held to the rule here, where the schema of a file is asked for and where the
/// file is read alike, so that `zeff check` and `zeff run` refuse the same file.
fn sizes_stand(schema: &Schema) -> Result<(), IpcError> {
    fn stands(ty: &DataType) -> bool {
        match ty {
            DataType::FixedSizeBinary(size) => *size >= 0,
            DataType::FixedSizeList(item, size) => *size >= 0 && stands(item.data_type()),
            DataType::List(item)
            | DataType::LargeList(item)
            | DataType::ListView(item)
            | DataType::LargeListView(item)
            | DataType::Map(item, _) => stands(item.data_type()),
            DataType::Struct(fields) => fields.iter().all(|field| stands(field.data_type())),
            DataType::Union(fields, _) => fields.iter().all(|(_, field)| stands(field.data_type())),
            DataType::Dictionary(_, values) => stands(values),
            DataType::RunEndEncoded(_, values) => stands(values.data_type()),
            _ => true,
        }
    }
    match schema
        .fields()
        .iter()
        .find(|field| !stands(field.data_type()))
    {
        Some(field) => Err(IpcError::Malformed(format!(
            "the column `{}` has values of a negative fixed size",
            field.name()
        ))),
        None => Ok(()),
    }
}

/// The type a field declares by an extension name of Zeff's, where it has one that this engine
/// knows and its storage is the one the type keeps. Any other field is read by its Arrow type.
fn declared_type(field: &Field) -> Option<ColumnType> {
    let metadata = field.metadata();
    let name = metadata.get(EXTENSION_NAME)?;
    let ty = ColumnType::from_extension_name(name, metadata.get(FREQUENCY).map(String::as_str))?;
    let fits = match ty {
        ColumnType::Opaque(kind) => kind.accepts_storage(field.data_type()),
        // A Period is whole numbers with a frequency, which only its name tells from an Int.
        _ => type_of(field.data_type()) == Some(ty),
    };
    fits.then_some(ty)
}

/// A table from an Arrow file the engine wrote, as the tables of a stored result are: a
/// column an engine wrote comes back as it was, with its metadata. It is read by the engine's
/// own file in every build. A file a script imports is read by [`read_file_columns`].
///
/// The engine built for the browser does not unpack zstd in its own file. A file packed with
/// it, which no engine writes, is read there by the readers' file of the build
/// (`crate::readers`).
pub fn read_file(bytes: &[u8]) -> Result<FileContents, IpcError> {
    match read_file_columns_here(bytes, None) {
        Err(IpcError::Compression(_)) if APART => crate::readers::arrow_read(bytes, None),
        read => read,
    }
}

/// A table from an Arrow file a script imports, whoever wrote it, with every column or only
/// those `columns` names, in the order it names them. A column an engine wrote comes back as
/// it was, with its metadata. A column of another tool is read by its Arrow type.
///
/// In the engine built for the browser the file is read by the readers' file of the build
/// ([`APART`]), so that a stop on a damaged batch ends the readers and not the engine.
pub fn read_file_columns(
    bytes: &[u8],
    columns: Option<&[String]>,
) -> Result<FileContents, IpcError> {
    if APART {
        return crate::readers::arrow_read(bytes, columns);
    }
    read_file_columns_here(bytes, columns)
}

/// [`read_file_columns`] by the reader of this file: what the native engine and the readers'
/// file run.
pub(crate) fn read_file_columns_here(
    bytes: &[u8],
    columns: Option<&[String]>,
) -> Result<FileContents, IpcError> {
    or_damaged(|| {
        let (schema, batches) = schema_and_batches(bytes, columns)?;
        contents_from_batches(&schema, batches)
    })
}

/// A table from the record batches of one schema, as [`read_file`] reads an Arrow file's. It
/// is public for the kernel's Parquet reader, whose batches the Parquet crate gives.
pub(crate) fn contents_from_batches(
    schema: &SchemaRef,
    batches: Vec<RecordBatch>,
) -> Result<FileContents, IpcError> {
    sizes_stand(schema)?;
    let (schema, batches) = &one_dictionary_each(schema, batches)?;
    let batch = match batches.len() {
        1 => batches.first().cloned(),
        0 => None,
        _ => Some(arrow_select::concat::concat_batches(schema, batches).map_err(malformed)?),
    };
    let mut columns: Vec<(String, Column)> = Vec::with_capacity(schema.fields().len());
    let mut changes = Vec::new();
    for (i, field) in schema.fields().iter().enumerate() {
        if columns.iter().any(|(name, _)| name == field.name()) {
            return Err(IpcError::RepeatedName(field.name().clone()));
        }
        let array: ArrayRef = match &batch {
            Some(batch) => batch.column(i).clone(),
            None => arrow_array::new_empty_array(field.data_type()),
        };
        let foreign = |error| IpcError::Foreign {
            field: field.name().clone(),
            error,
        };
        let column = match declared_type(field) {
            // A period keeps its whole numbers. Every other declared type is read as its Arrow
            // type is, which brings a narrower storage to the one Zeff keeps.
            Some(ty @ ColumnType::Opaque(Opaque::Period(_))) => Column::from_arrow(array, ty)
                .map_err(|error| IpcError::Storage {
                    field: field.name().clone(),
                    error,
                })?,
            Some(ColumnType::Opaque(kind @ (Opaque::Geometry | Opaque::FileRef))) => {
                Column::opaque(kind, array).map_err(|error| IpcError::Storage {
                    field: field.name().clone(),
                    error,
                })?
            }
            _ => {
                let ordered = field.dict_is_ordered().unwrap_or(false);
                let (column, changed) = column_from(&array, ordered).map_err(foreign)?;
                changes.extend(changed.into_iter().map(|c| (field.name().clone(), c)));
                column
            }
        };
        columns.push((field.name().clone(), restored(column, field)?));
    }
    let table = Table::new(columns).map_err(|e| IpcError::Malformed(e.to_string()))?;
    Ok(FileContents {
        table: table.with_metadata(frame_metadata(schema)),
        changes,
        engine: schema.metadata().get(ENGINE).cloned(),
    })
}

/// The batches with one dictionary for each dictionary column, where the batches came with
/// several. An Arrow file has one dictionary for a column, which its batches share. A Parquet
/// file has one in each row group, and the Parquet crate gives each as it is written. Joined by
/// the Arrow crate, such dictionaries lose the values no row has, or come out twice over, and
/// a category's levels are neither. Here the dictionaries are joined as levels are: the values
/// of the first, in its order, then each value of a later one that the earlier ones lack.
/// Writers that give every row group the whole dictionary, as R's `arrow` and `pyarrow` do,
/// so get back the levels they wrote, in their order, with the levels no row has.
fn one_dictionary_each(
    schema: &SchemaRef,
    batches: Vec<RecordBatch>,
) -> Result<(SchemaRef, Vec<RecordBatch>), IpcError> {
    if batches.len() < 2 {
        return Ok((schema.clone(), batches));
    }
    let mut fields: Vec<FieldRef> = schema.fields().iter().cloned().collect();
    let mut columns: Vec<Vec<ArrayRef>> = batches.iter().map(|b| b.columns().to_vec()).collect();
    let mut changed = false;
    for (at, field) in schema.fields().iter().enumerate() {
        let DataType::Dictionary(_, value_type) = field.data_type() else {
            continue;
        };
        let first = columns[0][at].as_any_dictionary().values().to_data();
        if columns
            .iter()
            .all(|c| c[at].as_any_dictionary().values().to_data().ptr_eq(&first))
        {
            continue;
        }
        // Each value once, by what it holds: where it stands among the joined values, and
        // the batch and place it is taken from.
        let mut seen: HashMap<Vec<u8>, i32> = HashMap::new();
        let mut taken: Vec<(usize, usize)> = Vec::new();
        let mut keys: Vec<Int32Array> = Vec::with_capacity(columns.len());
        let mut comparable = true;
        for (batch, arrays) in columns.iter().enumerate() {
            let dictionary = arrays[at].as_any_dictionary();
            let values = dictionary.values();
            let mut place_of = Vec::with_capacity(values.len());
            for value in 0..values.len() {
                let mut bytes = Vec::new();
                comparable &= crate::identity::identity_bytes(values.as_ref(), value, &mut bytes);
                let next = i32::try_from(taken.len()).map_err(|_| {
                    IpcError::Malformed(format!(
                        "the field `{}` has more distinct values than a dictionary holds",
                        field.name()
                    ))
                })?;
                place_of.push(*seen.entry(bytes).or_insert_with(|| {
                    taken.push((batch, value));
                    next
                }));
            }
            let rows = dictionary.keys();
            keys.push(if values.is_empty() {
                Int32Array::new_null(rows.len())
            } else {
                let old = dictionary.normalized_keys();
                (0..rows.len())
                    .map(|row| (!rows.is_null(row)).then(|| place_of[old[row]]))
                    .collect()
            });
        }
        if !comparable {
            // Values of a kind that has no identity are left as the file gives them.
            continue;
        }
        let parts: Vec<&dyn Array> = columns
            .iter()
            .map(|c| c[at].as_any_dictionary().values().as_ref())
            .collect();
        let values = if taken.is_empty() {
            arrow_array::new_empty_array(value_type)
        } else {
            arrow_select::interleave::interleave(&parts, &taken).map_err(malformed)?
        };
        for (arrays, keys) in columns.iter_mut().zip(keys) {
            arrays[at] = Arc::new(
                DictionaryArray::<Int32Type>::try_new(keys, values.clone()).map_err(malformed)?,
            );
        }
        fields[at] = Arc::new(field.as_ref().clone().with_data_type(DataType::Dictionary(
            Box::new(DataType::Int32),
            value_type.clone(),
        )));
        changed = true;
    }
    if !changed {
        return Ok((schema.clone(), batches));
    }
    let schema: SchemaRef = Arc::new(Schema::new_with_metadata(fields, schema.metadata().clone()));
    let batches = columns
        .into_iter()
        .map(|arrays| RecordBatch::try_new(schema.clone(), arrays))
        .collect::<Result<Vec<_>, _>>()
        .map_err(malformed)?;
    Ok((schema, batches))
}

/// A column with the category flags and the metadata store its field carries.
fn restored(mut column: Column, field: &Field) -> Result<Column, IpcError> {
    let metadata = field.metadata();
    if column.ty() == ColumnType::Category {
        let ordered = match metadata.get(ORDERED).map(String::as_str) {
            None => column.is_ordered(),
            Some("false") => false,
            Some("true") => true,
            Some(other) => {
                return Err(IpcError::Malformed(format!(
                    "the field `{}` has `{ORDERED}` = {other:?}; it is true or false",
                    field.name()
                )));
            }
        };
        let contrast = match metadata.get(CONTRAST) {
            None => Contrast::default(),
            Some(text) => Contrast::parse(text).ok_or_else(|| {
                IpcError::Malformed(format!(
                    "the field `{}` has `{CONTRAST}` = {text:?}; it is treatment, sum, helmert or poly",
                    field.name()
                ))
            })?,
        };
        column = column.with_category_info(CategoryInfo { ordered, contrast });
    }
    let mut store = Metadata::new();
    for (name, value) in metadata {
        let Some(key) = name.strip_prefix(STORE).and_then(MetadataKey::parse) else {
            continue;
        };
        match parse_json_string(value) {
            Some(text) => store.set(key, text),
            // An object or an array, which the entry itself is.
            None if kept_as_written(key) => store.set(key, value.clone()),
            None => {
                return Err(IpcError::Malformed(format!(
                    "the field `{}` has `{name}` = {value:?}; it is one JSON string",
                    field.name()
                )));
            }
        }
    }
    // A geometry column of another tool says its coordinate reference system in GeoArrow's
    // own object. It is taken where the column's store names none and the object gives it
    // as a text.
    if column.ty() == ColumnType::Opaque(Opaque::Geometry)
        && store.get(MetadataKey::Crs).is_none()
        && let Some(crs) = metadata
            .get(EXTENSION_METADATA)
            .and_then(|text| parse_value_labels(text))
            .and_then(|entries| entries.into_iter().find(|(key, _)| key == "crs"))
    {
        store.set(MetadataKey::Crs, crs.1);
    }
    Ok(column.with_metadata(store))
}

/// The frame's own metadata, from the schema's.
fn frame_metadata(schema: &Schema) -> FrameMetadata {
    let metadata = schema.metadata();
    FrameMetadata {
        source: metadata.get(SOURCE).cloned(),
        // An object of `unit` and `time`. One that does not read as such declares no panel.
        panel: metadata
            .get(PANEL)
            .and_then(|text| parse_value_labels(text))
            .and_then(|pairs| {
                let named = |name: &str| {
                    pairs
                        .iter()
                        .find(|(key, _)| key == name)
                        .map(|(_, variable)| variable.clone())
                };
                Some((named("unit")?, named("time")?))
            }),
    }
}

/// A table from one Arrow IPC stream, its types read from the extension names (or implied by the
/// storage for a plain Arrow file) and its metadata restored.
pub fn read(bytes: &[u8]) -> Result<Table, IpcError> {
    let reader = StreamReader::try_new(Cursor::new(bytes), None)
        .map_err(|e| IpcError::Malformed(e.to_string()))?;
    let schema = reader.schema();
    let batches: Vec<RecordBatch> = reader
        .collect::<Result<_, _>>()
        .map_err(|e| IpcError::Malformed(e.to_string()))?;
    if batches.len() > 1 {
        return Err(IpcError::SeveralBatches(batches.len()));
    }
    table_of(&schema, batches.first(), Column::from_arrow)
}

/// The table an engine wrote as one record batch, or as none: each column by the type its
/// field's extension name declares, built from its array by `build`, with its store.
fn table_of(
    schema: &SchemaRef,
    batch: Option<&RecordBatch>,
    build: fn(ArrayRef, ColumnType) -> Result<Column, ColumnError>,
) -> Result<Table, IpcError> {
    sizes_stand(schema)?;
    let mut columns = Vec::with_capacity(schema.fields().len());
    for (i, field) in schema.fields().iter().enumerate() {
        let metadata = field.metadata();
        let ty = match metadata.get(EXTENSION_NAME) {
            Some(name) => {
                ColumnType::from_extension_name(name, metadata.get(FREQUENCY).map(String::as_str))
            }
            None => ColumnType::from_storage(field.data_type()),
        }
        .ok_or_else(|| IpcError::UnknownType {
            field: field.name().clone(),
            found: metadata
                .get(EXTENSION_NAME)
                .cloned()
                .unwrap_or_else(|| field.data_type().to_string()),
        })?;
        let array: ArrayRef = match batch {
            Some(batch) => batch.column(i).clone(),
            None => arrow_array::new_empty_array(field.data_type()),
        };
        let column = build(array, ty).map_err(|error| IpcError::Storage {
            field: field.name().clone(),
            error,
        })?;
        columns.push((field.name().clone(), restored(column, field)?));
    }
    let table = Table::new(columns).map_err(|e| IpcError::Malformed(e.to_string()))?;
    Ok(table.with_metadata(frame_metadata(schema)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use arrow_array::types::{Float64Type, Int64Type};
    use arrow_array::{
        BinaryArray, BooleanArray, Date32Array, FixedSizeBinaryArray, FixedSizeListArray,
        Float64Array, Int64Array, LargeBinaryArray, LargeListArray, LargeStringArray, ListArray,
        StringArray, StructArray, make_array,
    };

    /// The array with the rows `gone` marked as missing over what they hold.
    fn marked(array: ArrayRef, gone: &[bool]) -> ArrayRef {
        let marks = NullBuffer::from(gone.iter().map(|gone| !gone).collect::<Vec<bool>>());
        let data = array.to_data().into_builder().nulls(Some(marks));
        make_array(data.build().unwrap())
    }

    /// The bytes of a stream that holds the one array, as it lies.
    fn stream(array: ArrayRef) -> Vec<u8> {
        let schema = Arc::new(Schema::new(vec![Field::new(
            "x",
            array.data_type().clone(),
            true,
        )]));
        let batch = RecordBatch::try_new(schema.clone(), vec![array]).unwrap();
        let mut writer = StreamWriter::try_new(Vec::new(), &schema).unwrap();
        writer.write(&batch).unwrap();
        writer.into_inner().unwrap()
    }

    fn pairs(rows: Vec<Option<Vec<Option<i64>>>>) -> ListArray {
        ListArray::from_iter_primitive::<Int64Type, _, _>(rows)
    }

    /// Nearly every column written has nothing under its missing values. It is then written
    /// from the buffers it has: nothing is copied, which for a column of a mapped copy would
    /// bring the whole column into memory.
    #[test]
    fn an_array_with_nothing_under_its_missing_values_is_passed_on_as_it_is() {
        let record: arrow_schema::Fields = vec![
            Field::new("n", DataType::Int64, true),
            Field::new("name", DataType::LargeUtf8, true),
        ]
        .into();
        let arrays: Vec<ArrayRef> = vec![
            Arc::new(BooleanArray::from(vec![Some(true), None, Some(false)])),
            Arc::new(Int64Array::from(vec![Some(4), None, Some(-1)])),
            Arc::new(Float64Array::from(vec![Some(-0.0), None, Some(1.5)])),
            Arc::new(Date32Array::from(vec![None, Some(9), None])),
            Arc::new(LargeStringArray::from(vec![Some("a"), None, Some("")])),
            Arc::new(StringArray::from(vec![None, Some("b"), None])),
            Arc::new(LargeBinaryArray::from(vec![Some(&b"a"[..]), None])),
            Arc::new(
                FixedSizeBinaryArray::try_from_sparse_iter_with_size(
                    vec![Some(vec![1u8, 2]), None, Some(vec![0, 0])].into_iter(),
                    2,
                )
                .unwrap(),
            ),
            Arc::new(
                vec![Some("low"), None, Some("high"), Some("low")]
                    .into_iter()
                    .collect::<DictionaryArray<Int32Type>>(),
            ),
            Arc::new(LargeListArray::from_iter_primitive::<Float64Type, _, _>(
                vec![Some(vec![Some(1.0), None]), None, Some(vec![])],
            )),
            Arc::new(pairs(vec![None, Some(vec![Some(1), None])])),
            Arc::new(FixedSizeListArray::from_iter_primitive::<Int64Type, _, _>(
                vec![
                    Some(vec![Some(1), None]),
                    None,
                    Some(vec![Some(0), Some(3)]),
                ],
                2,
            )),
            Arc::new(StructArray::new(
                record,
                vec![
                    Arc::new(Int64Array::from(vec![Some(1), None, None])),
                    Arc::new(LargeStringArray::from(vec![None, None, Some("c")])),
                ],
                Some(NullBuffer::from(vec![true, false, true])),
            )),
        ];
        for array in arrays {
            let written = as_written(array.clone());
            assert!(
                Arc::ptr_eq(&written, &array),
                "{} was copied",
                array.data_type()
            );
        }
    }

    /// The layouts of other tools' files, which a column the engine carries may have: text,
    /// binary data and lists with 32-bit offsets, binary data of one length, and a category
    /// one of whose levels is missing.
    #[test]
    fn the_layouts_of_other_tools_are_written_with_nothing_under_a_missing_value() {
        let gone = [false, true, false];
        let cases: Vec<(&str, ArrayRef, ArrayRef)> = vec![
            (
                "text",
                marked(Arc::new(StringArray::from(vec!["a", "left", "c"])), &gone),
                Arc::new(StringArray::from(vec![Some("a"), None, Some("c")])),
            ),
            (
                "binary data",
                marked(
                    Arc::new(BinaryArray::from(vec![&b"a"[..], &b"left"[..], &b"c"[..]])),
                    &gone,
                ),
                Arc::new(BinaryArray::from(vec![
                    Some(&b"a"[..]),
                    None,
                    Some(&b"c"[..]),
                ])),
            ),
            (
                "lists",
                marked(
                    Arc::new(pairs(vec![
                        Some(vec![Some(1)]),
                        Some(vec![Some(7), Some(8)]),
                        Some(vec![Some(3)]),
                    ])),
                    &gone,
                ),
                Arc::new(pairs(vec![Some(vec![Some(1)]), None, Some(vec![Some(3)])])),
            ),
            (
                // Every byte under the missing value is other than zero.
                "binary data of one length",
                marked(
                    Arc::new(
                        FixedSizeBinaryArray::try_from_iter(
                            vec![vec![1u8, 2], vec![9, 9], vec![5, 6]].into_iter(),
                        )
                        .unwrap(),
                    ),
                    &gone,
                ),
                Arc::new(
                    FixedSizeBinaryArray::try_from_sparse_iter_with_size(
                        vec![Some(vec![1u8, 2]), None, Some(vec![5, 6])].into_iter(),
                        2,
                    )
                    .unwrap(),
                ),
            ),
            (
                "a category with a missing level",
                Arc::new(DictionaryArray::<Int32Type>::new(
                    Int32Array::from(vec![0, 2, 0, 1]),
                    marked(Arc::new(StringArray::from(vec!["a", "left", "c"])), &gone),
                )),
                Arc::new(DictionaryArray::<Int32Type>::new(
                    Int32Array::from(vec![0, 2, 0, 1]),
                    Arc::new(StringArray::from(vec![Some("a"), None, Some("c")])),
                )),
            ),
        ];
        for (what, made, built) in cases {
            assert!(stream(made.clone()) != stream(built.clone()), "{what}");
            assert!(stream(as_written(made)) == stream(built.clone()), "{what}");
            assert!(Arc::ptr_eq(&as_written(built.clone()), &built), "{what}");
        }
    }

    /// A list that begins part of the way into its items, with something under a missing
    /// item: the items its rows hold are settled, and no others are written.
    #[test]
    fn a_cut_of_a_list_is_settled_by_the_items_its_rows_hold() {
        let items = marked(
            Arc::new(Int64Array::from(vec![1, 2, 99, 4, 5])),
            &[false, false, true, false, false],
        );
        let lists = LargeListArray::new(
            Arc::new(Field::new("item", DataType::Int64, true)),
            arrow_buffer::OffsetBuffer::from_lengths([1, 2, 2]),
            items,
            None,
        );
        let cut: ArrayRef = Arc::new(lists.slice(1, 2));
        let settled = without_bytes_under_missing(&cut, None).expect("an item to settle");
        let built: ArrayRef = Arc::new(LargeListArray::from_iter_primitive::<Int64Type, _, _>(
            vec![Some(vec![Some(2), None]), Some(vec![Some(4), Some(5)])],
        ));
        assert!(stream(settled) == stream(built.clone()));
        assert!(stream(as_written(cut)) == stream(built));
    }
}
