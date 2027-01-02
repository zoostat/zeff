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
    Change, ColumnType, FileContents, ForeignError, FrameMetadata, IpcError, MetadataKey, Table,
    arrow_file_names, arrow_file_schema, arrow_file_schema_columns, read_arrow_file_columns,
};
use zeff_diagnostics::{Diagnostic, count, did_you_mean};

/// The reader of Arrow files.
pub struct ArrowFile;

/// `columns:`, the one option of the readers of Parquet and Arrow files, which store each
/// column apart and so can read some without unpacking the rest.
pub(crate) const COLUMNS_OPTION: &[OptionSpec] = &[OptionSpec::new("columns", "Vars")];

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

/// The refusal of a file whose bytes are not a whole file of the format, in the words of the
/// crate that read it.
pub(crate) fn damaged(label: &str, detail: &str, place: &Place<'_>) -> Diagnostic {
    let path = place.path;
    let article = if matches!(label, "Arrow" | "SPSS") {
        "an"
    } else {
        "a"
    };
    Diagnostic::error("Z0612", format!("`{path}` is not a whole {label} file"))
        .primary(
            place.span,
            format!("the file is damaged, cut short, or not {article} {label} file"),
        )
        .help("write the file again from the program that made it")
        // The reader's own words, with its colons taken out of the sentence.
        .help(format!(
            "the {label} reader says: {}",
            detail.replace(": ", ", ")
        ))
}

/// The refusal of a file the kernel could not read into columns. `label` is the format's
/// name, Arrow or Parquet, and `asked` the place of `columns:` where the call has it.
pub(crate) fn refusal(
    label: &str,
    error: &IpcError,
    options: &ReadOptions,
    place: &Place<'_>,
) -> Box<Diagnostic> {
    let path = place.path;
    let damaged = |detail: &str| damaged(label, detail, place);
    let d = match error {
        IpcError::FeatherV1 => Diagnostic::error(
            "Z0612",
            format!("`{path}` is a Feather file of the first version, which `import` does not read"),
        )
        .primary(place.span, "written before Feather became Arrow's file layout")
        .help("write it again as an Arrow file. In R, `arrow::write_feather(d, path)` writes the second version"),
        IpcError::Compression(how) => Diagnostic::error(
            "Z0612",
            format!("`{path}` is packed with {how}, which this build of Zeff does not unpack"),
        )
        .primary(place.span, format!("packed with {how}"))
        .help("write it packed with LZ4, or not packed. In R, `arrow::write_feather(d, path, compression = \"lz4\")`"),
        IpcError::NoColumn { name, names } => {
            let span = options.columns.as_ref().map_or(place.span, |asked| asked.span);
            let d = Diagnostic::error("Z0101", format!("no column `{name}` in `{path}`"))
                .primary(span, "named in `columns:`, but not in the file");
            match did_you_mean(name, names.iter().map(String::as_str)) {
                Some(near) => d.help(format!("did you mean `{near}`?")),
                None => d.help(format!("the file has: {}", some_names(names))),
            }
        }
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
        IpcError::NoReaders => Diagnostic::error(
            "Z0723",
            format!(
                "the reader of {} has not arrived yet",
                match label {
                    "Arrow" => "Arrow files",
                    _ => "Parquet files",
                }
            ),
        )
        .primary(place.span, "read by the readers' file, which is fetched after the start")
        .help("the readers of some formats travel apart from the engine, and are fetched the first time such a file is imported. Run the script again when they are here"),
        IpcError::NoRoom => Diagnostic::error(
            "Z0612",
            format!("`{path}` could not be read, as the reader ran out of memory"),
        )
        .primary(place.span, "too large to read here")
        .help("read fewer of its columns with `columns:`, or read the file with the `zeff` program on a computer"),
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
        Change::LevelsNotKept => format!(
            "the file keeps the values of {name} without its levels. The levels are the values met, in the order they are met"
        ),
    })
}

/// The one note of the import: what was read, and what the file carried beyond values.
/// `in_file` is the number of columns the file has, where `columns:` chose among them.
fn note(label: &str, path: &str, table: &Table, in_file: Option<usize>) -> String {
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
    let chosen = match in_file {
        Some(all) => format!(" of the file's {}", count(all as u64)),
        None => String::new(),
    };
    format!(
        "{path} read as {label}: {} {} × {} {}{chosen}, types as the file gives them. {} {}",
        count(table.rows() as u64),
        if table.rows() == 1 { "row" } else { "rows" },
        count(table.n_cols() as u64),
        variables(table.n_cols()),
        if in_file.is_some() {
            "These carry"
        } else {
            "The file carries"
        },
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
        COLUMNS_OPTION
    }

    /// The engine built for the browser reads an Arrow file through its readers' file, so
    /// that a stop of the Arrow crate on a damaged batch ends the readers and not the engine
    /// (release 0.12.0, step 11; open decision #454).
    fn apart(&self) -> bool {
        true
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
        let refused = |e: IpcError| refusal("Arrow", &e, options, place);
        let columns = match asked(bytes, options, place)? {
            None => arrow_file_schema(bytes).map_err(refused)?,
            Some((names, _)) => arrow_file_schema_columns(bytes, &names).map_err(refused)?,
        };
        schema_of_columns("Arrow", columns, options, place)
    }

    fn read(
        &self,
        bytes: &[u8],
        options: &ReadOptions,
        place: &Place<'_>,
    ) -> Result<FileRead, Box<Diagnostic>> {
        begins_as_arrow(bytes, place)?;
        let (names, in_file) = asked(bytes, options, place)?.unzip();
        let contents = read_arrow_file_columns(bytes, names.as_deref())
            .map_err(|e| refusal("Arrow", &e, options, place))?;
        finished("Arrow", contents, in_file, options, place)
    }
}

/// The columns `columns:` names in an Arrow file, as [`asked_columns`] gives them, with the
/// number of columns the file has. `None` where the call has no `columns:`.
fn asked(
    bytes: &[u8],
    options: &ReadOptions,
    place: &Place<'_>,
) -> Result<Option<(Vec<String>, usize)>, Box<Diagnostic>> {
    if options.columns.is_none() {
        return Ok(None);
    }
    let in_file = arrow_file_names(bytes).map_err(|e| refusal("Arrow", &e, options, place))?;
    let names = asked_columns("Arrow", &in_file, options, place)?;
    Ok(names.map(|names| (names, in_file.len())))
}

/// The columns `columns:` names, as names of the file, each once and in the order asked.
/// `None` where the call has no `columns:`.
///
/// A range, `[educ..age]`, names the columns from the first to the last by their place in
/// the file, as a range of variables does in a frame (Language Reference, section 6, "Names
/// inside a frame's methods"). A column whose own name holds two dots is found by its name
/// first. A name the file does not have is refused with the nearest one.
pub(crate) fn asked_columns(
    label: &str,
    in_file: &[String],
    options: &ReadOptions,
    place: &Place<'_>,
) -> Result<Option<Vec<String>>, Box<Diagnostic>> {
    let Some(asked) = &options.columns else {
        return Ok(None);
    };
    let place_of = |name: &str| in_file.iter().position(|n| n == name);
    let missing = |name: &str| {
        refusal(
            label,
            &IpcError::NoColumn {
                name: name.to_owned(),
                names: in_file.to_vec(),
            },
            options,
            place,
        )
    };
    let mut places: Vec<usize> = Vec::new();
    let mut take = |at: usize| {
        if !places.contains(&at) {
            places.push(at);
        }
    };
    for name in &asked.names {
        if let Some(at) = place_of(name) {
            take(at);
            continue;
        }
        let Some((first, last)) = name.split_once("..") else {
            return Err(missing(name));
        };
        let from = place_of(first).ok_or_else(|| missing(first))?;
        let to = place_of(last).ok_or_else(|| missing(last))?;
        if to < from {
            return Err(Box::new(
                Diagnostic::error(
                    "Z0401",
                    format!(
                        "the range `{name}` runs backwards: `{last}` comes before `{first}` in `{}`",
                        place.path
                    ),
                )
                .in_file(place.file)
                .primary(asked.span, "a range runs from an earlier column to a later one")
                .help(format!("the file has: {}", some_names(in_file))),
            ));
        }
        (from..=to).for_each(&mut take);
    }
    Ok(Some(
        places.into_iter().map(|at| in_file[at].clone()).collect(),
    ))
}

/// The first eight names of a file, and how many more it has.
fn some_names(names: &[String]) -> String {
    let shown: Vec<&str> = names.iter().take(8).map(String::as_str).collect();
    let more = if names.len() > 8 {
        format!(" and {} more", names.len() - 8)
    } else {
        String::new()
    };
    format!("{}{more}", shown.join(", "))
}

/// The schema a reader of typed columns gives: the columns it was given, which are those
/// `columns:` chose where the call has it, under the names `names:` gives them.
pub(crate) fn schema_of_columns(
    label: &str,
    columns: Vec<(String, ColumnType)>,
    options: &ReadOptions,
    place: &Place<'_>,
) -> Result<FileSchema, Box<Diagnostic>> {
    let originals: Vec<String> = columns.iter().map(|(name, _)| name.clone()).collect();
    if let Some(name) = repeated(&originals) {
        return Err(refusal(
            label,
            &IpcError::RepeatedName(name),
            options,
            place,
        ));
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

/// What a reader of typed columns does once the kernel has read them: the names `names:`
/// gives, the panel declaration under them, a note for each thing the reading changed, and
/// the one note of the import. `in_file` is the number of columns the file has, where
/// `columns:` chose among them.
pub(crate) fn finished(
    label: &str,
    contents: FileContents,
    in_file: Option<usize>,
    options: &ReadOptions,
    place: &Place<'_>,
) -> Result<FileRead, Box<Diagnostic>> {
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
    // A panel is declared on two variables. Where `columns:` left one of them in the file,
    // the declaration goes with it, and a note says so, as `select` says it.
    let metadata = contents.table.metadata();
    let left_out = metadata.panel.as_ref().and_then(|(unit, time)| {
        [unit, time]
            .into_iter()
            .find(|name| !originals.contains(name))
            .map(|name| (unit.clone(), time.clone(), name.clone()))
    });
    if let Some((unit, time, name)) = &left_out {
        messages.push(Diagnostic::plain_note(format!(
            "the panel declaration `{unit} × {time}` dropped: `columns:` left out `{name}`"
        )));
    }
    let table = if names == originals && left_out.is_none() {
        contents.table
    } else {
        // The columns under the names the rule gives, and the panel declaration with them.
        let frame = FrameMetadata {
            source: metadata.source.clone(),
            panel: match left_out {
                Some(_) => None,
                None => metadata
                    .panel
                    .as_ref()
                    .map(|(unit, time)| (renamed(unit), renamed(time))),
            },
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
        note: note(label, place.path, &table, in_file),
        table,
        messages,
        engine: contents.engine,
    })
}

/// A name two columns have.
fn repeated(names: &[String]) -> Option<String> {
    let mut seen = std::collections::HashSet::new();
    names
        .iter()
        .find(|name| !seen.insert(name.as_str()))
        .cloned()
}

/// The engine the kept reference files name under `zeff.engine`: the release whose engine
/// first wrote the Zeff Parquet profile. A file `save` writes names the engine that wrote
/// it. The kept files name this one, so that they do not change with every version.
pub const REFERENCE_ENGINE: &str = "0.11.0";

/// The bytes of a table as an Arrow file, as `save` writes one for the engine of this
/// version, the same on every machine.
pub fn arrow_bytes(table: &Table, engine: &str) -> Result<Vec<u8>, String> {
    table.compact();
    zeff_columns::write_arrow_file_by(table, engine).map_err(|e| e.to_string())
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
