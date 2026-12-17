//! Parquet files in `import` (Language Reference, section 6.1; Engine and Project
//! Specification, section 8.7; release 0.11.0, step 19).
//!
//! A Parquet file holds each column apart, with its type, and packed. The kernel's Parquet
//! reader unpacks the columns asked for into the same columns an Arrow file gives, so a file
//! is read by the same table of types (section 6.1, "Arrow files of other tools") and says
//! the same things in its notes. A file R's `arrow` or `pyarrow` wrote keeps its factors and
//! time zones, because those writers leave an Arrow schema in the file. A file of a tool that
//! leaves none is read by its Parquet types.
//!
//! Nothing here touches Arrow or Parquet. This module is the reader's place behind the
//! interface of `reader.rs`, with its refusals.

use crate::arrow::{COLUMNS_OPTION, asked_columns, damaged, finished, refusal, schema_of_columns};
use crate::reader::{FileRead, FileSchema, Format, Kind, OptionSpec, Place, ReadOptions, Reader};
use crate::reader::{Sniff, format, kind_of_bytes};
use zeff_columns::parquet::{self, ReadError};
use zeff_diagnostics::Diagnostic;

/// The reader of Parquet files.
pub struct ParquetFile;

/// The refusal of a file the kernel could not read as a Parquet file.
fn refused(error: &ReadError, options: &ReadOptions, place: &Place<'_>) -> Box<Diagnostic> {
    let path = place.path;
    let d = match error {
        ReadError::NotParquet => Diagnostic::error("Z0612", format!("`{path}` is not a Parquet file"))
            .primary(place.span, "it does not begin as a Parquet file does")
            .help("a file of delimited text is read with `format: \"csv\"`, whatever its name. A Parquet file is written by R's `arrow::write_parquet` or by `pandas.DataFrame.to_parquet`"),
        ReadError::Encrypted => Diagnostic::error(
            "Z0612",
            format!("`{path}` is an encrypted Parquet file, which `import` does not read"),
        )
        .primary(place.span, "its columns cannot be read without the key")
        .help("write the file again without encryption, in the program that holds the key"),
        ReadError::Compression(how) => Diagnostic::error(
            "Z0612",
            format!("`{path}` is packed with {how}, which Zeff does not unpack"),
        )
        .primary(place.span, format!("packed with {how}"))
        .help("write it again packed with zstd, Snappy, gzip, LZ4 or Brotli, or not packed. In R, `arrow::write_parquet(d, path)` packs with Snappy"),
        ReadError::Damaged(detail) => damaged("Parquet", detail, place),
        ReadError::Columns(error) => return refusal("Parquet", error, options, place),
    };
    Box::new(d.in_file(place.file))
}

/// The refusal of a build that leaves the Parquet reader out of the engine's file (the feature
/// `readers-apart`, which the build for the browser has). The kernel's reader is not called
/// there, so none of it is linked.
fn apart(place: &Place<'_>) -> Box<Diagnostic> {
    Box::new(
        Diagnostic::error(
            "Z0612",
            format!(
                "`{}` is a Parquet file, which this build of Zeff does not read",
                place.path
            ),
        )
        .in_file(place.file)
        .primary(place.span, "the Parquet reader is not part of this build")
        .help("read the file with the `zeff` program, or save it there as an Arrow file, which this build reads"),
    )
}

/// The columns `columns:` names in a Parquet file, as [`asked_columns`] gives them. `None`
/// where the call has no `columns:`.
fn asked(
    bytes: &[u8],
    options: &ReadOptions,
    place: &Place<'_>,
) -> Result<Option<Vec<String>>, Box<Diagnostic>> {
    if options.columns.is_none() {
        return Ok(None);
    }
    let in_file = parquet::names(bytes).map_err(|e| refused(&e, options, place))?;
    asked_columns("Parquet", &in_file, options, place)
}

/// A file of no bytes is refused for what it is, before the Parquet reader is asked.
fn not_empty(bytes: &[u8], place: &Place<'_>) -> Result<(), Box<Diagnostic>> {
    if bytes.is_empty() {
        return Err(Box::new(
            Diagnostic::error("Z0612", format!("`{}` is an empty file", place.path))
                .in_file(place.file)
                .primary(place.span, "a file of no bytes")
                .help("write the file again from the program that made it"),
        ));
    }
    Ok(())
}

impl Reader for ParquetFile {
    fn format(&self) -> &'static Format {
        format("parquet").expect("Parquet is a format of the table")
    }

    /// A Parquet file is known by its mark. A file with the extension and no mark of any
    /// kind is this reader's too, and is told that it is not a Parquet file.
    fn sniff(&self, extension: Option<&str>, bytes: &[u8]) -> Sniff {
        match kind_of_bytes(bytes) {
            Some(Kind::Format(found)) if found == self.format() => Sniff::Yes,
            Some(_) => Sniff::No,
            None if extension.is_some_and(|e| self.format().extensions.contains(&e)) => Sniff::Yes,
            None => Sniff::No,
        }
    }

    fn options(&self) -> &'static [OptionSpec] {
        COLUMNS_OPTION
    }

    /// Of the cleaning options, a Parquet file takes `names:`. Its values have their types
    /// and their missing values, so the options that read text have nothing to act on.
    fn cleaning(&self) -> &'static [&'static str] {
        &["names"]
    }

    fn schema(
        &self,
        bytes: &[u8],
        options: &ReadOptions,
        place: &Place<'_>,
    ) -> Result<FileSchema, Box<Diagnostic>> {
        not_empty(bytes, place)?;
        if cfg!(feature = "readers-apart") {
            return Err(apart(place));
        }
        let refused = |e: ReadError| refused(&e, options, place);
        let columns = match asked(bytes, options, place)? {
            None => parquet::facts(bytes).map_err(refused)?.columns,
            Some(names) => parquet::schema_columns_asked(bytes, &names).map_err(refused)?,
        };
        schema_of_columns("Parquet", columns, options, place)
    }

    fn read(
        &self,
        bytes: &[u8],
        options: &ReadOptions,
        place: &Place<'_>,
    ) -> Result<FileRead, Box<Diagnostic>> {
        not_empty(bytes, place)?;
        if cfg!(feature = "readers-apart") {
            return Err(apart(place));
        }
        let asked = asked(bytes, options, place)?;
        let read =
            parquet::read(bytes, asked.as_deref()).map_err(|e| refused(&e, options, place))?;
        let in_file = asked.map(|_| read.columns_in_file);
        finished("Parquet", read.contents, in_file, options, place)
    }
}
