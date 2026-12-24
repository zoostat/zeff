//! What the target of each reader of `import` does with the bytes it is given (release 0.11.0,
//! step 66; Language Reference, section 6.1, "Readers"; testing handbook, section 1).
//!
//! A reader is given any bytes and answers the questions of its interface: whether the file
//! is its own, which columns it holds, and the file as a table. It must answer each with a
//! value or a refusal and never stop. Three things are held besides:
//!
//! - what `schema` says without reading the data is what `read` gives: the names and the
//!   types of the columns, in their order, so that `zeff check` and `zeff run` see one file.
//!   One difference is the rule of the language: the type of a column of text is guessed
//!   from its first 1,000 rows, and a column guessed as Int is read as Float where a later
//!   row holds a decimal (Language Reference, section 6.1);
//! - a file whose columns `schema` cannot say is not then read;
//! - the table read can be kept as the engine keeps it: written as a working copy and read
//!   back, it is written again to the same bytes.
#![allow(dead_code)]

use zeff_columns::ColumnType;
use zeff_data::reader::{Place, ReadOptions, Reader, extension_of, readers};
use zeff_diagnostics::Span;

/// The reader of the format `name`, as the table of formats names it.
pub fn reader(name: &str) -> &'static dyn Reader {
    readers()
        .iter()
        .copied()
        .find(|reader| reader.format().name == name)
        .unwrap_or_else(|| panic!("no reader of `{name}`"))
}

/// Put the questions of the interface to `reader` for the file `path` of these bytes.
pub fn ask(reader: &dyn Reader, path: &str, bytes: &[u8], options: &ReadOptions) {
    let place = Place {
        path,
        span: Span::new(0, 0),
        file: "scripts/main.zeff",
    };
    let _ = reader.sniff(extension_of(path).as_deref(), bytes);
    let schema = reader.schema(bytes, options, &place);
    let read = reader.read(bytes, options, &place);
    let Ok(read) = read else {
        return;
    };
    let columns: Vec<(String, ColumnType)> = read
        .table
        .columns()
        .map(|(name, column)| (name.clone(), column.ty()))
        .collect();
    // The formats whose types are guessed from the first rows.
    let guessed = matches!(reader.format().name, "csv" | "fwf");
    match schema {
        Ok(schema) => {
            let same = schema.columns.len() == columns.len()
                && schema.columns.iter().zip(&columns).all(|(said, read)| {
                    said == read
                        || (guessed
                            && said.0 == read.0
                            && said.1 == ColumnType::Int
                            && read.1 == ColumnType::Float)
                });
            assert!(
                same,
                "the schema of the file is not that of the table read from it: {:?} and {columns:?}",
                schema.columns
            );
        }
        Err(refusal) => panic!(
            "the file is read, and its schema is refused: {}",
            refusal.message
        ),
    }
    for (name, column) in read.table.columns() {
        assert_eq!(column.len(), read.table.rows(), "the column `{name}`");
    }
    // The working copy (Engine and Project Specification, section 8.7): a table read from any
    // file is one the engine can keep.
    let copy = zeff_columns::write_copy(&read.table, false)
        .unwrap_or_else(|error| panic!("the table read cannot be kept: {error:?}"));
    let back = zeff_columns::read_copy(copy.clone().into(), false)
        .unwrap_or_else(|error| panic!("the working copy cannot be read back: {error:?}"));
    let again = zeff_columns::write_copy(&back, false)
        .unwrap_or_else(|error| panic!("the table read back cannot be kept: {error:?}"));
    assert!(
        copy == again,
        "the working copy is not written twice to the same bytes"
    );
}

/// A stop inside a reader that the engine itself catches and reports as a damaged file is not
/// a fault (`zeff_columns::parquet`, on a few damaged pages of the Parquet crate). The fuzzing
/// library ends the run at any stop, caught or not, so a target of such a reader calls this
/// first: a stop the engine catches then passes, and one that reaches the target ends the run
/// with what was said.
pub fn stops_caught_by_the_engine_pass(reading: impl FnOnce()) {
    use std::sync::{Mutex, Once, PoisonError};
    static SAID: Mutex<String> = Mutex::new(String::new());
    static HOOK: Once = Once::new();
    HOOK.call_once(|| {
        std::panic::set_hook(Box::new(|info| {
            *SAID.lock().unwrap_or_else(PoisonError::into_inner) = info.to_string();
        }));
    });
    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(reading)).is_err() {
        eprintln!(
            "a stop reached the target: {}",
            SAID.lock().unwrap_or_else(PoisonError::into_inner)
        );
        std::process::abort();
    }
}

/// The bytes up to the first line break, as text, and the bytes after it: an option that is a
/// text, written before the file.
pub fn line(bytes: &[u8]) -> (String, &[u8]) {
    match bytes.iter().position(|&byte| byte == b'\n') {
        Some(at) => (
            String::from_utf8_lossy(&bytes[..at]).into_owned(),
            &bytes[at + 1..],
        ),
        None => (String::new(), bytes),
    }
}

/// The line that parts of a file are written between, where a target packs them itself.
pub const BETWEEN: &[u8] = b"\n--part--\n";

/// The pieces of `bytes` between the lines of [`BETWEEN`], in order.
pub fn pieces(bytes: &[u8]) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let mut rest = bytes;
    while let Some(at) = rest
        .windows(BETWEEN.len())
        .position(|window| window == BETWEEN)
    {
        out.push(&rest[..at]);
        rest = &rest[at + BETWEEN.len()..];
    }
    out.push(rest);
    out
}

/// A zip archive of the pieces of `bytes`, each under the name of `names` at its place. A
/// workbook is a zip archive of parts, and bytes changed at random seldom unpack, so a target
/// of a workbook is given its parts unpacked and packs them here: what is tried is then the
/// reading of the parts. A piece past the last name is left out, and so is a part whose
/// piece is not there.
pub fn archive(names: &[&str], bytes: &[u8]) -> Vec<u8> {
    let files: Vec<(&str, &[u8])> = names.iter().copied().zip(pieces(bytes)).collect();
    zeff_columns::packed::zip_of(&files).expect("a small archive is written")
}
