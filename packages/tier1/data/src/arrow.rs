//! Arrow files in `import` and `save` (Language Reference, section 6.1; Engine and Project
//! Specification, section 8.7; release 0.11.0, step 18): `.arrow` and `.feather`, Arrow's file
//! layout, which is the engine's own layout of a frame in memory written to disk.
//!
//! A file Zeff wrote comes back as the frame that was saved: every type, the opaque kinds
//! among them, each column's labels and the rest of its metadata store, a category's levels
//! with their order and contrast, and the panel declaration. A file another tool wrote is read
//! too, each column by the type the file gives it (the table is in the kernel, `foreign.rs`),
//! and whatever the reading changed is said in a note: `NaN` read as `NA`, a time zone, a
//! timestamp finer than a microsecond, a decimal or a time of day that has no type in Zeff.
//!
//! Nothing here touches Arrow. The kernel reads and writes the bytes. This module is the
//! reader's place behind the interface of `reader.rs`, its notes and its refusals.

use crate::csv::{listed, name_columns, shown};
use crate::reader::{FileRead, FileSchema, Format, Kind, OptionSpec, Place, ReadOptions, Reader};
use crate::reader::{Sniff, format, kind_of_bytes};
use zeff_columns::{
    Change, ColumnType, ForeignError, FrameMetadata, IpcError, MetadataKey, Table,
    arrow_file_schema, read_arrow_file, write_arrow_file,
};
use zeff_diagnostics::{Diagnostic, count};

/// The reader of Arrow files.
pub struct ArrowFile;

/// `1 value`, `3 values`.
fn values(n: usize) -> String {
    format!(
        "{} {}",
        count(n as u64),
        if n == 1 { "value" } else { "values" }
    )
}

/// The refusal of a file the kernel could not read as an Arrow file.
/// A file that does not begin as an Arrow file or an Arrow stream does is refused for what
/// it is, before the Arrow reader is asked and answers in its own terms.
fn begins_as_arrow(bytes: &[u8], place: &Place<'_>) -> Result<(), Box<Diagnostic>> {
    let path = place.path;
    if bytes.is_empty() {
        return Err(Box::new(
            Diagnostic::error("Z0612", format!("`{path}` is an empty file"))
                .in_file(place.file)
                .primary(place.span, "a file of no bytes")
                .help("write the file again from the program that made it"),
        ));
    }
    if kind_of_bytes(bytes).is_some() {
        return Ok(());
    }
    Err(Box::new(
        Diagnostic::error("Z0612", format!("`{path}` is not an Arrow file"))
            .in_file(place.file)
            .primary(place.span, "it does not begin as an Arrow file does")
            .help("a file of delimited text is read with `format: \"csv\"`, whatever its name. An Arrow file is written by `save`, or by R's `arrow::write_feather`"),
    ))
}

fn refusal(error: &IpcError, place: &Place<'_>) -> Box<Diagnostic> {
    let path = place.path;
    let damaged = |detail: &str| {
        Diagnostic::error("Z0612", format!("`{path}` is not a whole Arrow file"))
            .primary(
                place.span,
                "the file is damaged, cut short, or not an Arrow file",
            )
            .help("write the file again from the program that made it")
            // The reader's own words, with its colons taken out of the sentence.
            .help(format!(
                "the Arrow reader says: {}",
                detail.replace(": ", ", ")
            ))
    };
    let d = match error {
        IpcError::FeatherV1 => Diagnostic::error(
            "Z0612",
            format!("`{path}` is a Feather file of the first version, which `import` does not read"),
        )
        .primary(place.span, "written before Feather became Arrow's file layout")
        .help("write it again as an Arrow file. In R, `arrow::write_feather(d, path)` writes the second version"),
        IpcError::Compression(how) => Diagnostic::error(
            "Z0612",
            format!("`{path}` is packed with {how}, which this release does not unpack"),
        )
        .primary(place.span, "an Arrow file with packed buffers")
        .help("write it packed with LZ4, or not packed. In R, `arrow::write_feather(d, path, compression = \"lz4\")`"),
        IpcError::RepeatedName(name) => Diagnostic::error(
            "Z0605",
            format!("`{path}` has two columns called `{name}`"),
        )
        .primary(place.span, "column names must be distinct")
        .help("rename one of them in the program that made the file"),
        IpcError::Foreign {
            field,
            error: ForeignError::NoType(found),
        } => Diagnostic::error(
            "Z0613",
            format!("column `{field}` of `{path}` is of a type Zeff has none for: {found}"),
        )
        .primary(place.span, "a column that cannot be read")
        .help("write the file without the column, or turn it into numbers or text in the program that made the file"),
        IpcError::Foreign {
            field,
            error: ForeignError::OutOfRange { row, value, ty },
        } => Diagnostic::error(
            "Z0606",
            format!(
                "row {} of `{path}` holds {value} in column `{field}`, which is beyond {}",
                count(*row as u64 + 1),
                match *ty {
                    "Int" => "an Int",
                    "Date" => "a Date",
                    "DateTime" => "a DateTime",
                    _ => "a Duration",
                }
            ),
        )
        .primary(place.span, format!("column `{field}` is read as {ty}"))
        .help(match *ty {
            "Int" => "an Int holds whole numbers up to 9,223,372,036,854,775,807. Write the column as a decimal number or as text in the program that made the file",
            _ => "check the value in the program that made the file, or write the column as text",
        }),
        IpcError::Malformed(detail) => damaged(detail),
        other => damaged(&other.to_string()),
    };
    Box::new(d.in_file(place.file))
}

/// The note on one thing the reading changed in a column another tool wrote.
fn change_note(name: &str, change: &Change) -> Diagnostic {
    let name = shown(name);
    Diagnostic::plain_note(match change {
        Change::NanAsNa(n) => format!("{} of {name} read as NA from NaN", values(*n)),
        Change::TimeZone(zone) => format!(
            "{name} holds times of the zone {zone}. The instants are kept, and are shown in UTC"
        ),
        Change::FinerThanMicroseconds(n) => format!(
            "{} of {name} finer than a microsecond {} cut to the microsecond",
            values(*n),
            if *n == 1 { "was" } else { "were" }
        ),
        Change::DecimalAsFloat => format!(
            "{name} is a fixed-point decimal in the file and is read as Float, each value as the nearest one"
        ),
        Change::TimeOfDayAsText => {
            format!("{name} is a time of day, which is read as text such as \"09:30:00\"")
        }
    })
}

/// The one note of the import: what was read, and what the file carried beyond values.
fn note(path: &str, table: &Table) -> String {
    let with = |key: MetadataKey| {
        table
            .columns()
            .filter(|(_, c)| c.metadata().get(key).is_some())
            .count()
    };
    let categories = table
        .columns()
        .filter(|(_, c)| c.ty() == ColumnType::Category)
        .count();
    let variables = |n: usize| if n == 1 { "variable" } else { "variables" };
    let mut carried = Vec::new();
    match with(MetadataKey::Label) {
        0 => {}
        n => carried.push(format!("labels for {} {}", count(n as u64), variables(n))),
    }
    match with(MetadataKey::ValueLabels) {
        0 => {}
        n => carried.push(format!(
            "value labels for {} {}",
            count(n as u64),
            variables(n)
        )),
    }
    match categories {
        0 => {}
        1 => carried.push("1 category".to_string()),
        n => carried.push(format!("{} categories", count(n as u64))),
    }
    if let Some((unit, time)) = &table.metadata().panel {
        carried.push(format!("a panel declaration ({unit}, {time})"));
    }
    format!(
        "{path} read as Arrow: {} {} × {} {}, types as the file gives them. The file carries {}",
        count(table.rows() as u64),
        if table.rows() == 1 { "row" } else { "rows" },
        count(table.n_cols() as u64),
        variables(table.n_cols()),
        if carried.is_empty() {
            "no labels, value labels or categories".to_string()
        } else {
            listed(&carried)
        }
    )
}

impl Reader for ArrowFile {
    fn format(&self) -> &'static Format {
        format("arrow").expect("Arrow is a format of the table")
    }

    /// An Arrow file is known by its mark. A stream kept in a file has none, and is this
    /// reader's by its extension alone.
    fn sniff(&self, extension: Option<&str>, bytes: &[u8]) -> Sniff {
        match kind_of_bytes(bytes) {
            Some(Kind::Format(found)) if found == self.format() => Sniff::Yes,
            Some(_) => Sniff::No,
            None if extension.is_some_and(|e| self.format().extensions.contains(&e)) => Sniff::Yes,
            None => Sniff::No,
        }
    }

    fn options(&self) -> &'static [OptionSpec] {
        &[]
    }

    /// Of the cleaning options, an Arrow file takes `names:`. Its values have their types and
    /// their missing values, so the options that read text have nothing to act on.
    fn cleaning(&self) -> &'static [&'static str] {
        &["names"]
    }

    fn schema(
        &self,
        bytes: &[u8],
        options: &ReadOptions,
        place: &Place<'_>,
    ) -> Result<FileSchema, Box<Diagnostic>> {
        begins_as_arrow(bytes, place)?;
        let columns = arrow_file_schema(bytes).map_err(|e| refusal(&e, place))?;
        let originals: Vec<String> = columns.iter().map(|(name, _)| name.clone()).collect();
        if let Some(name) = repeated(&originals) {
            return Err(refusal(&IpcError::RepeatedName(name), place));
        }
        let mut messages = Vec::new();
        let names = name_columns(&originals, &options.text, &mut messages)
            .map_err(|e| Box::new(e.diagnostic(place.path, place.span, place.file)))?;
        Ok(FileSchema {
            columns: names
                .into_iter()
                .zip(columns.into_iter().map(|(_, ty)| ty))
                .collect(),
            messages,
        })
    }

    fn read(
        &self,
        bytes: &[u8],
        options: &ReadOptions,
        place: &Place<'_>,
    ) -> Result<FileRead, Box<Diagnostic>> {
        begins_as_arrow(bytes, place)?;
        let contents = read_arrow_file(bytes).map_err(|e| refusal(&e, place))?;
        let originals: Vec<String> = contents.table.names().to_vec();
        let mut messages = Vec::new();
        let names = name_columns(&originals, &options.text, &mut messages)
            .map_err(|e| Box::new(e.diagnostic(place.path, place.span, place.file)))?;
        let renamed = |name: &String| {
            originals
                .iter()
                .position(|o| o == name)
                .map_or_else(|| name.clone(), |i| names[i].clone())
        };
        let table = if names == originals {
            contents.table
        } else {
            // The columns under the names the rule gives, and the panel declaration with them.
            let metadata = contents.table.metadata();
            let frame = FrameMetadata {
                source: metadata.source.clone(),
                panel: metadata
                    .panel
                    .as_ref()
                    .map(|(unit, time)| (renamed(unit), renamed(time))),
            };
            let columns = names
                .iter()
                .cloned()
                .zip(contents.table.columns().map(|(_, c)| c.clone()))
                .collect();
            Table::new(columns)
                .expect("names the rule made distinct")
                .with_metadata(frame)
        };
        for (column, change) in &contents.changes {
            messages.push(change_note(&renamed(column), change));
        }
        Ok(FileRead {
            note: note(place.path, &table),
            table,
            messages,
        })
    }
}

/// A name two columns have.
fn repeated(names: &[String]) -> Option<String> {
    let mut seen = std::collections::HashSet::new();
    names
        .iter()
        .find(|name| !seen.insert(name.as_str()))
        .cloned()
}

/// The bytes of a table as an Arrow file, the same on every machine.
pub fn arrow_bytes(table: &Table) -> Result<Vec<u8>, String> {
    table.compact();
    write_arrow_file(table).map_err(|e| e.to_string())
}

/// The table of every type and every awkward value of `save::sample`, with what only an
/// Arrow file keeps: labels, value labels and a unit, an ordered category with its contrast,
/// a panel declaration, and the opaque kinds. `tests/reference/exports/sample.arrow` is this
/// table as `save` writes it, which R's `arrow` reads back in the reference checks.
pub fn sample() -> Table {
    use zeff_columns::{Column, Contrast, format_value_labels};
    let plain = crate::save::sample();
    let rows = plain.rows();
    let mut columns: Vec<(String, Column)> = plain
        .columns()
        .map(|(name, column)| {
            let column = match name.as_str() {
                "id" => column.clone().with_entry(MetadataKey::Label, "Respondent"),
                "x" => column
                    .clone()
                    .with_entry(MetadataKey::Label, "Hourly wage, with \"quotes\" and é")
                    .with_entry(MetadataKey::Unit, "USD"),
                "flag" => column.clone().with_entry(
                    MetadataKey::ValueLabels,
                    format_value_labels(&[("true", "yes"), ("false", "no")]),
                ),
                "level" => column
                    .clone()
                    .with_ordered(true)
                    .with_contrast(Contrast::Poly)
                    .with_entry(MetadataKey::Measure, "ordinal"),
                _ => column.clone(),
            };
            (name.clone(), column)
        })
        .collect();
    let lists: Vec<Option<Vec<Option<i64>>>> = (0..rows)
        .map(|row| match row % 4 {
            0 => Some(vec![Some(1), Some(2), Some(3)]),
            1 => None,
            2 => Some(Vec::new()),
            _ => Some(vec![None, Some(row as i64)]),
        })
        .collect();
    let bytes: Vec<Option<Vec<u8>>> = (0..rows)
        .map(|row| match row % 4 {
            0 => Some(vec![0, 1, 2]),
            1 => None,
            2 => Some(Vec::new()),
            _ => Some(vec![255; 2100]),
        })
        .collect();
    columns.push(("tags".to_string(), Column::int_lists(lists)));
    columns.push((
        "info".to_string(),
        Column::records(vec![
            (
                "n".to_string(),
                Column::ints((0..rows).map(|row| (row % 3 != 1).then_some(row as i64 * 10))),
            ),
            (
                "word".to_string(),
                Column::strs((0..rows).map(|row| (row % 3 != 2).then(|| format!("w{row}")))),
            ),
        ]),
    ));
    columns.push(("blob".to_string(), Column::bytes(bytes)));
    columns.push((
        "span".to_string(),
        Column::durations((0..rows).map(|row| {
            (row % 4 != 1).then_some(row as i64 * 3_600_000_000 + row as i64 * 1_500_000)
        })),
    ));
    Table::new(columns)
        .expect("the sample table builds")
        .with_metadata(FrameMetadata {
            source: None,
            panel: Some(("id".to_string(), "day".to_string())),
        })
}

/// The opaque edge-case dataset (testing handbook, section 1.1, "Edge-case datasets"): three
/// computable columns and a list, a record and a binary column, each with a missing value and
/// an empty one. `tests/datasets/opaque.arrow` is this table as `save` writes it.
pub fn opaque_edge() -> Table {
    use zeff_columns::Column;
    Table::new(vec![
        ("id".to_string(), Column::ints((1..=6).map(Some))),
        (
            "group".to_string(),
            Column::strs([Some("a"), Some("a"), Some("b"), Some("b"), Some("c"), None]),
        ),
        (
            "score".to_string(),
            Column::floats([Some(2.5), Some(1.0), None, Some(4.0), Some(1.0), Some(3.5)]).0,
        ),
        (
            "tags".to_string(),
            Column::int_lists([
                Some(vec![Some(1), Some(2), Some(3)]),
                None,
                Some(Vec::new()),
                Some(vec![Some(7)]),
                Some(vec![None, Some(5)]),
                Some(vec![Some(1), Some(2), Some(3)]),
            ]),
        ),
        (
            "info".to_string(),
            Column::records(vec![
                (
                    "n".to_string(),
                    Column::ints([Some(10), None, Some(30), Some(40), Some(50), Some(10)]),
                ),
                (
                    "word".to_string(),
                    Column::strs([Some("x"), Some("y"), None, Some("z"), Some(""), Some("x")]),
                ),
            ]),
        ),
        (
            "blob".to_string(),
            Column::bytes([
                Some(vec![1u8, 2, 3]),
                None,
                Some(Vec::new()),
                Some(vec![255u8; 2100]),
                Some(vec![0u8]),
                Some(vec![1u8, 2, 3]),
            ]),
        ),
    ])
    .expect("the opaque edge-case table builds")
}
