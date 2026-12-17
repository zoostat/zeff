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
use crate::metadata::{FrameMetadata, Metadata, MetadataKey};
use crate::table::Table;
use arrow_array::cast::AsArray;
use arrow_array::types::Int32Type;
use arrow_array::{Array, ArrayRef, DictionaryArray, Int32Array, RecordBatch};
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
const FREQUENCY: &str = "zeff:frequency";
const ORDERED: &str = "zeff:ordered";
const CONTRAST: &str = "zeff:contrast";
const SOURCE: &str = "zeff:source";
const PANEL_UNIT: &str = "zeff:panel_unit";
const PANEL_TIME: &str = "zeff:panel_time";

/// The field metadata of a column: its type's extension name and version, and its store.
fn field_metadata(column: &Column) -> HashMap<String, String> {
    let declaration = column.ty().declaration();
    let mut metadata = HashMap::new();
    metadata.insert(
        EXTENSION_NAME.to_string(),
        declaration.extension_name.to_string(),
    );
    metadata.insert(
        EXTENSION_METADATA.to_string(),
        format!("version={}", declaration.extension_version),
    );
    if let ColumnType::Opaque(Opaque::Period(frequency)) = column.ty() {
        metadata.insert(FREQUENCY.to_string(), frequency.as_str());
    }
    if let Some(info) = column.category_info() {
        metadata.insert(ORDERED.to_string(), info.ordered.to_string());
        metadata.insert(CONTRAST.to_string(), info.contrast.as_str().to_string());
    }
    for (key, value) in column.metadata().iter() {
        metadata.insert(format!("zeff:{}", key.as_str()), value.to_string());
    }
    metadata
}

/// The schema and the one record batch of a table, as both layouts write them.
fn schema_and_batch(table: &Table) -> Result<(SchemaRef, RecordBatch), IpcError> {
    let mut fields = Vec::with_capacity(table.n_cols());
    let mut arrays: Vec<ArrayRef> = Vec::with_capacity(table.n_cols());
    for (name, column) in table.columns() {
        let array = column.to_arrow();
        let mut field =
            Field::new(name, array.data_type().clone(), true).with_metadata(field_metadata(column));
        // Arrow keeps the order of a dictionary beside its type, where R and Python look for
        // it. Only an ordered category sets it, so every other field is written as before.
        if column.is_ordered() {
            field = field.with_dict_is_ordered(true);
        }
        fields.push(field);
        arrays.push(array);
    }
    let mut schema_metadata = HashMap::new();
    if let Some(source) = &table.metadata().source {
        schema_metadata.insert(SOURCE.to_string(), source.clone());
    }
    if let Some((unit, time)) = &table.metadata().panel {
        schema_metadata.insert(PANEL_UNIT.to_string(), unit.clone());
        schema_metadata.insert(PANEL_TIME.to_string(), time.clone());
    }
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
    let (schema, batch) = schema_and_batch(table)?;
    let mut bytes = Vec::new();
    {
        let mut writer = StreamWriter::try_new(&mut bytes, &schema).map_err(malformed)?;
        writer.write(&batch).map_err(malformed)?;
        writer.finish().map_err(malformed)?;
    }
    Ok(bytes)
}

/// The table as an Arrow file: one record batch, its buffers not packed, so that the bytes are
/// the same on every machine and the file can be mapped into memory as it lies.
pub fn write_file(table: &Table) -> Result<Vec<u8>, IpcError> {
    let (schema, batch) = schema_and_batch(table)?;
    let mut bytes = Vec::new();
    {
        let mut writer = FileWriter::try_new(&mut bytes, &schema).map_err(malformed)?;
        writer.write(&batch).map_err(malformed)?;
        writer.finish().map_err(malformed)?;
    }
    Ok(bytes)
}

/// An Arrow file read: the table, and what reading changed in the columns another tool wrote,
/// each with its column's name.
#[derive(Debug, Clone, PartialEq)]
pub struct FileContents {
    pub table: Table,
    pub changes: Vec<(String, Change)>,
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

/// The names and types of the columns of an Arrow file, from its schema alone.
pub fn file_schema(bytes: &[u8]) -> Result<Vec<(String, ColumnType)>, IpcError> {
    schema_columns(schema_of(bytes)?.as_ref())
}

/// The names of the columns of an Arrow file, in its order. A column of a type Zeff has none
/// for is named like any other, since it is only refused when it is read.
pub fn file_names(bytes: &[u8]) -> Result<Vec<String>, IpcError> {
    Ok(schema_names(schema_of(bytes)?.as_ref()))
}

/// The names and types of the columns `columns` names, in the order it names them.
pub fn file_schema_columns(
    bytes: &[u8],
    columns: &[String],
) -> Result<Vec<(String, ColumnType)>, IpcError> {
    chosen_columns(schema_of(bytes)?.as_ref(), columns)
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

/// A table from an Arrow file, whoever wrote it. A column an engine wrote comes back as it
/// was, with its metadata. A column of another tool is read by its Arrow type.
pub fn read_file(bytes: &[u8]) -> Result<FileContents, IpcError> {
    read_file_columns(bytes, None)
}

/// As [`read_file`], with every column or only those `columns` names, in the order it names
/// them.
///
/// The engine built for the browser does not unpack zstd in its own file. A file packed with
/// it is read there by the readers' file of the build (`crate::readers`).
pub fn read_file_columns(
    bytes: &[u8],
    columns: Option<&[String]>,
) -> Result<FileContents, IpcError> {
    match read_file_columns_here(bytes, columns) {
        Err(IpcError::Compression(_)) if cfg!(feature = "readers-apart") => {
            crate::readers::arrow_read(bytes, columns)
        }
        read => read,
    }
}

/// [`read_file_columns`] by the reader of this file: what the native engine and the readers'
/// file run.
pub(crate) fn read_file_columns_here(
    bytes: &[u8],
    columns: Option<&[String]>,
) -> Result<FileContents, IpcError> {
    let (schema, batches) = schema_and_batches(bytes, columns)?;
    contents_from_batches(&schema, batches)
}

/// A table from the record batches of one schema, as [`read_file`] reads an Arrow file's. It
/// is public for the kernel's Parquet reader, whose batches the Parquet crate gives.
pub(crate) fn contents_from_batches(
    schema: &SchemaRef,
    batches: Vec<RecordBatch>,
) -> Result<FileContents, IpcError> {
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
    for (key, value) in metadata {
        if let Some(key) = key.strip_prefix("zeff:").and_then(MetadataKey::parse) {
            store.set(key, value.clone());
        }
    }
    Ok(column.with_metadata(store))
}

/// The frame's own metadata, from the schema's.
fn frame_metadata(schema: &Schema) -> FrameMetadata {
    let metadata = schema.metadata();
    FrameMetadata {
        source: metadata.get(SOURCE).cloned(),
        panel: match (metadata.get(PANEL_UNIT), metadata.get(PANEL_TIME)) {
            (Some(unit), Some(time)) => Some((unit.clone(), time.clone())),
            _ => None,
        },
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
        let array: ArrayRef = match batches.first() {
            Some(batch) => batch.column(i).clone(),
            None => arrow_array::new_empty_array(field.data_type()),
        };
        let column = Column::from_arrow(array, ty).map_err(|error| IpcError::Storage {
            field: field.name().clone(),
            error,
        })?;
        columns.push((field.name().clone(), restored(column, field)?));
    }
    let table = Table::new(columns).map_err(|e| IpcError::Malformed(e.to_string()))?;
    Ok(table.with_metadata(frame_metadata(&schema)))
}
