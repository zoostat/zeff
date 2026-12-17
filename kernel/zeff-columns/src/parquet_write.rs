//! A table written as a Parquet file (Engine and Project Specification, section 8.7, "Parquet
//! writing" and "The Zeff Parquet profile"; Language Reference, section 6.1, "Saving").
//!
//! Every setting of the writer is fixed here and named, so that the same frame gives the same
//! bytes on every machine, and so that a default the Parquet crate changes cannot change a
//! file unseen. The file follows the Zeff Parquet profile, version 1: the frame's keys in the
//! file's own metadata, and each column's in its field of the Arrow schema the file keeps
//! (`ipc`). The engine's own reader gives the frame back as it was (`parquet`).
//!
//! The file's bytes are returned, and nothing here writes a file.

use crate::column::ColumnType;
use crate::ipc::{self, IpcError, Layout};
use crate::readers;
use crate::table::Table;
use arrow_array::{RecordBatch, RecordBatchOptions};
use arrow_schema::Schema;
use parquet::arrow::ArrowWriter;
use parquet::basic::{Compression, GzipLevel};
use parquet::errors::ParquetError;
use parquet::file::metadata::KeyValue;
use parquet::file::properties::{
    DEFAULT_CREATED_BY, EnabledStatistics, WriterProperties, WriterVersion,
};
use parquet::schema::types::ColumnPath;
use std::sync::Arc;

/// The rows of a row group: 1,048,576 (section 8.7).
pub const ROW_GROUP_ROWS: usize = 1_048_576;
/// The level gzip packs at (open decision #406).
pub const GZIP_LEVEL: u32 = 6;
/// A page of values ends at this size before packing, or at this many rows.
const PAGE_BYTES: usize = 1024 * 1024;
const PAGE_ROWS: usize = 20_000;
/// A dictionary that outgrows this is given up for the rest of its row group.
const DICTIONARY_BYTES: usize = 1024 * 1024;
/// How many values the writer takes at a time.
const BATCH_ROWS: usize = 1024;
/// The length at which a least or greatest value of text is cut in the statistics.
const STATISTICS_TEXT: usize = 64;

fn refused(error: ParquetError) -> IpcError {
    IpcError::Malformed(error.to_string())
}

/// The table as a Parquet file of the Zeff Parquet profile. `engine` is the version of the
/// engine, which a file that `save` writes names under `zeff.engine`.
///
/// A panel is written sorted by unit and time, and any other frame in the order it has. The
/// engine built for the browser asks the readers' file of the build for the file.
pub fn write(table: &Table, engine: Option<&str>) -> Result<Vec<u8>, IpcError> {
    if cfg!(feature = "readers-apart") {
        return readers::parquet_write(table, engine);
    }
    write_here(table, engine)
}

/// Whether [`write`] gives the file its rows in another order than the table has them: a
/// declared panel whose rows are not yet by unit and time.
pub fn sorts(table: &Table) -> bool {
    table
        .panel_index()
        .is_some_and(|order| order.iter().enumerate().any(|(at, row)| at != *row))
}

/// [`write`] by the writer of this file: what the native engine and the readers' file run.
pub(crate) fn write_here(table: &Table, engine: Option<&str>) -> Result<Vec<u8>, IpcError> {
    // A panel sorted by unit and time lets a reader pass over the row groups that a
    // condition on either rules out. The order is the panel index's: stable, `NA` last.
    let sorted;
    let table = match table.panel_index() {
        Some(order) if sorts(table) => {
            sorted = table.take_rows(&order);
            &sorted
        }
        _ => table,
    };
    let layout = Layout {
        engine,
        levels: true,
        columns: true,
    };
    let (schema, batch) = ipc::schema_and_batch(table, layout)?;
    let keys = ipc::file_metadata(table, layout)
        .into_iter()
        .map(|(key, value)| KeyValue::new(key, value))
        .collect();
    let mut settings = WriterProperties::builder()
        .set_writer_version(WriterVersion::PARQUET_1_0)
        .set_created_by(DEFAULT_CREATED_BY.to_string())
        .set_compression(Compression::GZIP(
            GzipLevel::try_new(GZIP_LEVEL).map_err(refused)?,
        ))
        .set_max_row_group_row_count(Some(ROW_GROUP_ROWS))
        .set_max_row_group_bytes(None)
        .set_data_page_size_limit(PAGE_BYTES)
        .set_data_page_row_count_limit(PAGE_ROWS)
        .set_dictionary_page_size_limit(DICTIONARY_BYTES)
        .set_write_batch_size(BATCH_ROWS)
        .set_statistics_enabled(EnabledStatistics::Page)
        .set_write_page_header_statistics(false)
        .set_statistics_truncate_length(Some(STATISTICS_TEXT))
        .set_column_index_truncate_length(Some(STATISTICS_TEXT))
        .set_offset_index_disabled(false)
        .set_bloom_filter_enabled(false)
        .set_coerce_types(false)
        .set_content_defined_chunking(None)
        .set_sorting_columns(None)
        .set_key_value_metadata(Some(keys))
        // A dictionary for text and for categories, and for no other column.
        .set_dictionary_enabled(false);
    for (name, column) in table.columns() {
        if matches!(column.ty(), ColumnType::Str | ColumnType::Category) {
            settings =
                settings.set_column_dictionary_enabled(ColumnPath::new(vec![name.clone()]), true);
        }
    }
    // The file's own keys are in its key-value metadata, where every tool reads them. The
    // Arrow schema the writer leaves beside them has the fields and their keys, and not the
    // file's keys a second time.
    let schema = Arc::new(Schema::new(schema.fields().clone()));
    let batch = RecordBatch::try_new_with_options(
        Arc::clone(&schema),
        batch.columns().to_vec(),
        &RecordBatchOptions::new().with_row_count(Some(batch.num_rows())),
    )
    .map_err(|e| IpcError::Malformed(format!("the frame could not be written as Parquet: {e}")))?;
    let mut bytes = Vec::new();
    let mut writer =
        ArrowWriter::try_new(&mut bytes, schema, Some(settings.build())).map_err(refused)?;
    writer.write(&batch).map_err(refused)?;
    writer.close().map_err(refused)?;
    Ok(bytes)
}
