//! Engine kernel: column store, selection vectors and the rules for missing values.
//!
//! A column holds one type of value and a validity bitmap: a value is either there or it is `NA`
//! (Language Reference, sections 4 and 4.1). The storage is Apache Arrow, so that a frame is the
//! same bytes in memory, in the cache and in Parquet and Arrow files. This crate is the only
//! place that touches the Arrow API (risk R6, dependency churn): everything else sees
//! [`Column`], [`Table`] and ordinary Rust values, and the Arrow version can change here alone.
//!
//! Every column type is declared through one interface (`declaration`), carries a metadata store
//! (`metadata`), and round-trips through Arrow IPC with both (`ipc`); a table made by a row selection
//! shares its parent's columns and gathers each on first read (`table`; Language Reference,
//! section 6, "Memory"). Grouping by keys in key order (`grouping`) and the weight rules
//! (`weights`) serve `by:` and `weights:` on every statistic.

mod column;
mod declaration;
pub mod dta_read;
pub mod dta_write;
mod foreign;
mod grouping;
mod identity;
mod ipc;
pub mod json_read;
mod logic;
mod metadata;
pub mod packed;
pub mod parquet;
pub mod parquet_write;
pub mod por_read;
pub mod readers;
pub mod sas_catalog;
pub mod sas_read;
pub mod sav_read;
pub mod sav_write;
mod table;
mod thrift;
mod weights;
pub mod workbook;
pub mod workbook_rows;
pub mod workbook_write;
pub mod xpt_read;

pub use column::{
    CategoryInfo, Column, ColumnError, ColumnType, Contrast, Missing, NumericValues, Value,
    float_text,
};
pub use declaration::{Frequency, Opaque, Relations, TypeDeclaration};
pub use foreign::{Change, ForeignError};
pub use grouping::{GroupError, Groups, Key, sort_rows};
pub use ipc::{
    FileContents, IpcError, copy_unpacks_to, file_names as arrow_file_names,
    file_schema as arrow_file_schema, file_schema_columns as arrow_file_schema_columns,
    look_at_file as look_at_arrow_file, read as read_ipc, read_copy, read_file as read_arrow_file,
    read_file_columns as read_arrow_file_columns, write as write_ipc, write_copy, write_copy_to,
    write_file as write_arrow_file, write_file_by as write_arrow_file_by,
};
pub use logic::{and, not, or};
pub use metadata::{
    FrameMetadata, Metadata, MetadataKey, format_json_string, format_json_strings,
    format_value_labels, parse_json_string, parse_json_strings, parse_value_labels,
};
pub use table::{Table, TableError};
pub use weights::{WeightError, WeightType, Weights};
