//! Excel and OpenDocument workbooks in `import` (Language Reference, section 6.1; release
//! 0.11.0, step 21b): `.xlsx`, `.xlsm`, `.xls` and `.ods`, one sheet at a time.
//!
//! The kernel reads the cells (`zeff_columns::workbook`), each column by the type its cells
//! have, and says what it met on the way: formulas, merged areas, errors of Excel, columns of
//! more than one kind. This module is the reader's place behind the interface of `reader.rs`:
//! the options `sheet:`, `range:` and `header:`, the cleaning options `na_values:`, `types:`
//! and `names:`, the notes and the refusals.

use crate::csv::{TypeSpec, listed, name_columns, originals_or_given, shown};
use crate::reader::{FileRead, FileSchema, Format, Kind, OptionSpec, Place, ReadOptions, Reader};
use crate::reader::{Sniff, format, holds, kind_of_bytes};
use zeff_columns::workbook::{self, Ask, Facts, Read, Sheet, WorkbookError};
use zeff_columns::{Column, ColumnType, IpcError, Table, Value};
use zeff_diagnostics::{Diagnostic, count, did_you_mean};

/// The reader of Excel workbooks: `.xlsx`, `.xlsm` and `.xls`.
pub struct ExcelFile;

/// The reader of OpenDocument spreadsheets: `.ods`.
pub struct OdsFile;

/// The options of both readers, in the order of their usage line.
const OPTIONS: &[OptionSpec] = &[
    OptionSpec::new("sheet", "Str | Int"),
    OptionSpec::new("range", "Str"),
    OptionSpec::with_default("header", "Bool", "true"),
];

/// Of the cleaning options, a workbook takes those that act on cells. Its text is Unicode
/// already, and a number in it is a number, so `encoding:` and `thousands:` have nothing to
/// act on.
const CLEANING: &[&str] = &["na_values", "types", "names"];

/// The mark of the container the Office programs wrote before 2007.
const OLD_OFFICE: &[u8] = b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1";

fn sniff(reader: &dyn Reader, extension: Option<&str>, bytes: &[u8]) -> Sniff {
    match kind_of_bytes(bytes) {
        Some(Kind::Format(found)) if found == reader.format() => Sniff::Yes,
        Some(_) => Sniff::No,
        None if extension.is_some_and(|e| reader.format().extensions.contains(&e)) => Sniff::Yes,
        None => Sniff::No,
    }
}

impl Reader for ExcelFile {
    fn format(&self) -> &'static Format {
        format("xlsx").expect("Excel is a format of the table")
    }

    fn sniff(&self, extension: Option<&str>, bytes: &[u8]) -> Sniff {
        sniff(self, extension, bytes)
    }

    fn options(&self) -> &'static [OptionSpec] {
        OPTIONS
    }

    fn cleaning(&self) -> &'static [&'static str] {
        CLEANING
    }

    fn apart(&self) -> bool {
        true
    }

    fn schema(
        &self,
        bytes: &[u8],
        options: &ReadOptions,
        place: &Place<'_>,
    ) -> Result<FileSchema, Box<Diagnostic>> {
        schema(self.read(bytes, options, place)?)
    }

    fn read(
        &self,
        bytes: &[u8],
        options: &ReadOptions,
        place: &Place<'_>,
    ) -> Result<FileRead, Box<Diagnostic>> {
        let kind = if bytes.starts_with(OLD_OFFICE) {
            workbook::Kind::Xls
        } else if holds(bytes, b"xl/workbook.bin") {
            workbook::Kind::Xlsb
        } else {
            workbook::Kind::Xlsx
        };
        read(bytes, kind, self.format(), options, place)
    }
}

impl Reader for OdsFile {
    fn format(&self) -> &'static Format {
        format("ods").expect("OpenDocument is a format of the table")
    }

    fn sniff(&self, extension: Option<&str>, bytes: &[u8]) -> Sniff {
        sniff(self, extension, bytes)
    }

    fn options(&self) -> &'static [OptionSpec] {
        OPTIONS
    }

    fn cleaning(&self) -> &'static [&'static str] {
        CLEANING
    }

    fn apart(&self) -> bool {
        true
    }

    fn schema(
        &self,
        bytes: &[u8],
        options: &ReadOptions,
        place: &Place<'_>,
    ) -> Result<FileSchema, Box<Diagnostic>> {
        schema(self.read(bytes, options, place)?)
    }

    fn read(
        &self,
        bytes: &[u8],
        options: &ReadOptions,
        place: &Place<'_>,
    ) -> Result<FileRead, Box<Diagnostic>> {
        read(bytes, workbook::Kind::Ods, self.format(), options, place)
    }
}

/// A workbook's columns are known only from its cells, so its schema is its reading.
fn schema(read: FileRead) -> Result<FileSchema, Box<Diagnostic>> {
    Ok(FileSchema {
        columns: read
            .table
            .columns()
            .map(|(name, column)| (name.to_string(), column.ty()))
            .collect(),
        messages: read.messages,
    })
}

fn read(
    bytes: &[u8],
    kind: workbook::Kind,
    format: &Format,
    options: &ReadOptions,
    place: &Place<'_>,
) -> Result<FileRead, Box<Diagnostic>> {
    let path = place.path;
    if bytes.is_empty() {
        return Err(Box::new(
            Diagnostic::error("Z0612", format!("`{path}` is an empty file"))
                .in_file(place.file)
                .primary(place.span, "a file of no bytes")
                .help("write the file again from the program that made it"),
        ));
    }
    let ask = Ask {
        sheet: options.workbook.sheet.clone(),
        range: options.workbook.range.clone(),
        header: options.text.header,
        na: options.text.na_values.clone(),
    };
    let Read { table, facts } =
        workbook::read(bytes, kind, &ask).map_err(|e| refused(&e, format, options, place))?;
    let mut messages = Vec::new();

    // The names: the first row's, or v1, v2 and so on, unless `names:` gives a list, which
    // stands in their place when it has a name for each column and is refused when it has
    // not (open decision #491). A first row that names two columns alike is refused only
    // where its names are the ones used.
    let originals: Vec<String> = match &facts.names {
        Some(names) => names.clone(),
        None => table.names().to_vec(),
    };
    let originals = originals_or_given(originals, &options.text)
        .map_err(|e| Box::new(crate::reader::text_refusal(&e, bytes, options, place)))?;
    if let Some((first, second)) = repeated(&originals) {
        let (row, column) = corner(&facts);
        let below = workbook::reference(row + 1, column);
        return Err(Box::new(
            Diagnostic::error(
                "Z0605",
                format!(
                    "`{path}` has two columns called `{}`, in cells {} and {}",
                    originals[first],
                    workbook::reference(row, column + first as u32),
                    workbook::reference(row, column + second as u32)
                ),
            )
            .in_file(place.file)
            .primary(place.span, "column names must be distinct")
            .help("rename one of them in the workbook, or name the columns in the call: `names: [\"a\", \"b\"]`, with a name for each column, replaces the names of the first row")
            .help(format!("for a sheet of many columns, `header: false, range: \"{below}\"` passes over the row of names and reads the columns as `v1`, `v2`, …")),
        ));
    }
    let names = name_columns(&originals, &options.text, &mut messages)
        .map_err(|e| Box::new(e.diagnostic(path, place.span, place.file)))?;

    // The declared types, by the name in the workbook or the name the frame has.
    let mut columns: Vec<Column> = table.columns().map(|(_, c)| c.clone()).collect();
    for (name, spec) in &options.text.types {
        let Some(at) = originals
            .iter()
            .position(|o| o == name)
            .or_else(|| names.iter().position(|n| n == name))
        else {
            let span = options.workbook.types_span.unwrap_or(place.span);
            let d = Diagnostic::error("Z0101", format!("no column `{name}` in `{path}`"))
                .in_file(place.file)
                .primary(span, "named in `types:`, but not in the sheet");
            let d = match did_you_mean(name, names.iter().map(String::as_str)) {
                Some(near) => d.help(format!("did you mean `{near}`?")),
                None => d.help(format!("the sheet has: {}", listed(&names))),
            };
            return Err(Box::new(d));
        };
        columns[at] = declare(&columns[at], spec).map_err(|(row, value)| {
            let (first_row, first_column) = corner(&facts);
            let cell = workbook::reference(
                first_row + u32::from(facts.names.is_some()) + row as u32,
                first_column + at as u32,
            );
            let ty = spec.column_type();
            let span = options.workbook.types_span.unwrap_or(place.span);
            Box::new(
                Diagnostic::error(
                    "Z0606",
                    format!(
                        "cell {cell} of `{path}` holds {value}, which is not {}",
                        what_fits(ty)
                    ),
                )
                .in_file(place.file)
                .primary(span, format!("{} declared as {} by `types:`", shown(&names[at]), ty.name()))
                .help(if value.starts_with('"') {
                    format!(
                        "declare another type for {}, add {value} to `na_values:`, or mend the cell in the workbook",
                        shown(&names[at])
                    )
                } else {
                    format!(
                        "declare another type for {}, or mend the cell in the workbook",
                        shown(&names[at])
                    )
                }),
            )
        })?;
    }
    let declared = |at: usize| {
        options
            .text
            .types
            .iter()
            .any(|(n, _)| *n == originals[at] || *n == names[at])
    };

    messages.extend(notes(&facts, &names, &options.text.na_values, &declared));
    let table = Table::new(names.iter().cloned().zip(columns).collect())
        .expect("names the rule made distinct");
    Ok(FileRead {
        note: note(&facts, format, path, &table),
        table,
        messages,
        engine: None,
    })
}

/// The first cell of the rectangle read, as (row, column) from 0.
fn corner(facts: &Facts) -> (u32, u32) {
    facts
        .range
        .split(':')
        .next()
        .and_then(workbook::parse_range)
        .map_or((0, 0), |(first, _)| first)
}

/// The first two positions of a name two columns have; an empty name is no name.
fn repeated(names: &[String]) -> Option<(usize, usize)> {
    for (second, name) in names.iter().enumerate() {
        if name.is_empty() {
            continue;
        }
        if let Some(first) = names[..second].iter().position(|n| n == name) {
            return Some((first, second));
        }
    }
    None
}

/// The one note every import prints.
fn note(facts: &Facts, format: &Format, path: &str, table: &Table) -> String {
    let rows = table.rows();
    let cols = table.n_cols();
    let sheet = if facts.sheets.len() == 1 {
        format!("its one sheet `{}`", facts.sheet)
    } else {
        format!(
            "sheet `{}`, {} of {}",
            facts.sheet,
            facts.position,
            count(facts.sheets.len() as u64)
        )
    };
    let cells = if facts.range.is_empty() {
        "which holds no values".to_owned()
    } else {
        format!("cells {}", facts.range)
    };
    format!(
        "{path} read as {}: {} {} × {} {} from {sheet}, {cells}{}. {} carries no labels, value labels or categories",
        format.label,
        count(rows as u64),
        if rows == 1 { "row" } else { "rows" },
        count(cols as u64),
        if cols == 1 { "variable" } else { "variables" },
        if facts.from_1904 {
            ", its dates counted from 1904"
        } else {
            ""
        },
        if format.name == "ods" {
            "A spreadsheet"
        } else {
            "A workbook"
        }
    )
}

/// What the reading met, a note for each kind.
fn notes(
    facts: &Facts,
    names: &[String],
    na_values: &[String],
    declared: &dyn Fn(usize) -> bool,
) -> Vec<Diagnostic> {
    let mut notes = Vec::new();
    // Rows the workbook numbers otherwise than in digits, read by their place (open decision
    // #471): the sheet is read as it would be were they numbered as the format says.
    if let Some(by_place) = &facts.by_place {
        let first = |n: usize, text: &str| {
            if n == 1 {
                format!("`{text}`")
            } else {
                format!("the first `{text}`")
            }
        };
        if by_place.rows > 0 {
            let n = by_place.rows;
            notes.push(Diagnostic::plain_note(format!(
                "{} {} of the sheet {} a number that is not written in digits, {}, and {} read by {} place among the rows",
                count(n as u64),
                if n == 1 { "row" } else { "rows" },
                if n == 1 { "has" } else { "have" },
                first(n, &by_place.first_row),
                if n == 1 { "is" } else { "are" },
                if n == 1 { "its" } else { "their" }
            )));
        }
        if by_place.cells > 0 {
            let n = by_place.cells;
            notes.push(Diagnostic::plain_note(format!(
                "{} {} of the sheet {} a reference whose row is not written in digits, {}, and {} read in the row {} written in",
                count(n as u64),
                if n == 1 { "cell" } else { "cells" },
                if n == 1 { "has" } else { "have" },
                first(n, &by_place.first_cell),
                if n == 1 { "is" } else { "are" },
                if n == 1 { "it is" } else { "they are" }
            )));
        }
    }
    let named = |columns: &[usize]| -> Vec<String> {
        columns
            .iter()
            .map(|at| format!("`{}`", names[*at]))
            .collect()
    };
    let mixed: Vec<usize> = facts
        .mixed
        .iter()
        .copied()
        .filter(|at| !declared(*at))
        .collect();
    if !mixed.is_empty() {
        let (which, verb) = if mixed.len() == 1 {
            (format!("{} is", named(&mixed)[0]), "its")
        } else {
            (format!("{} are", named(&mixed).join(", ")), "their")
        };
        notes.push(Diagnostic::plain_note(format!(
            "{which} read as Str, as {verb} cells hold values of more than one kind, such as numbers and text. Declare a type with `types:` to read {} otherwise",
            if mixed.len() == 1 { "it" } else { "them" }
        )));
    }
    let times: Vec<usize> = facts
        .times_of_day
        .iter()
        .copied()
        .filter(|at| !declared(*at))
        .collect();
    if !times.is_empty() {
        notes.push(Diagnostic::plain_note(format!(
            "{} read as Str, as text such as `09:30:00`. {} hold times of day, and a frame has no type for a time of day",
            named(&times).join(", "),
            if times.len() == 1 { "Its cells" } else { "Their cells" }
        )));
    }
    if facts.impossible_days > 0 {
        let n = facts.impossible_days;
        notes.push(Diagnostic::plain_note(format!(
            "{} {} read as NA. {} 29 February 1900, a day Excel counts and the calendar never had",
            count(n as u64),
            if n == 1 { "date is" } else { "dates are" },
            if n == 1 { "It is" } else { "Each is" }
        )));
    }
    if facts.outside_days > 0 {
        let n = facts.outside_days;
        notes.push(Diagnostic::plain_note(format!(
            "{} {} read as NA. {} a number below zero or past 31 December 9999, which Excel shows as no date",
            count(n as u64),
            if n == 1 { "date is" } else { "dates are" },
            if n == 1 { "It holds" } else { "Each holds" }
        )));
    }
    for (at, n) in &facts.na_cells {
        let values: Vec<String> = na_values.iter().map(|v| format!("\"{v}\"")).collect();
        notes.push(Diagnostic::plain_note(format!(
            "{} {} of {} read as NA from na_values {}",
            count(*n as u64),
            if *n == 1 { "value" } else { "values" },
            shown(&names[*at]),
            values.join(", ")
        )));
    }
    for (at, n) in &facts.errors {
        notes.push(Diagnostic::plain_note(format!(
            "{} {} of {} read as NA from cells holding an error of the spreadsheet, such as `#N/A` or `#DIV/0!`",
            count(*n as u64),
            if *n == 1 { "value" } else { "values" },
            shown(&names[*at])
        )));
    }
    if facts.formulas > 0 {
        let n = facts.formulas;
        let mut text = format!(
            "{} {} read as the {} the spreadsheet saved with {}",
            count(n as u64),
            if n == 1 { "formula is" } else { "formulas are" },
            if n == 1 { "value" } else { "values" },
            if n == 1 { "it" } else { "them" }
        );
        let without = facts.formulas_without_value;
        if without > 0 {
            text.push_str(&format!(
                ". {} {} no value saved and {} read as NA. Open the file in the spreadsheet and save it again to keep {}",
                count(without as u64),
                if without == 1 { "has" } else { "have" },
                if without == 1 { "is" } else { "are" },
                if without == 1 { "its value" } else { "their values" }
            ));
        }
        notes.push(Diagnostic::plain_note(text));
    }
    if !facts.merged.is_empty() {
        let n = facts.merged.len();
        let shown_areas: Vec<&str> = facts.merged.iter().take(4).map(String::as_str).collect();
        let more = if n > 4 {
            format!(" and {} more", count((n - 4) as u64))
        } else {
            String::new()
        };
        notes.push(Diagnostic::plain_note(format!(
            "{} merged {} ({}{more}) read as the value of {} first cell, the other cells NA",
            count(n as u64),
            if n == 1 { "area" } else { "areas" },
            shown_areas.join(", "),
            if n == 1 { "its" } else { "each one's" }
        )));
    }
    notes
}

/// The refusal of a workbook the kernel could not read.
fn refused(
    error: &WorkbookError,
    format: &Format,
    options: &ReadOptions,
    place: &Place<'_>,
) -> Box<Diagnostic> {
    let path = place.path;
    let d = match error {
        WorkbookError::NotWorkbook(why) | WorkbookError::Damaged(why) => {
            let d = Diagnostic::error(
                "Z0612",
                format!("`{path}` is not a whole file of {}", format.what),
            )
            .primary(place.span, "the file is damaged, cut short, or of another kind")
            .help("save the file again from the program that made it");
            // What the reader's words mean, where they are words of its own trade (open
            // decision #471), and then the words, which name the fault exactly.
            let d = match meaning(why, format) {
                Some(meaning) => d.help(meaning),
                None => d,
            };
            d.help(format!(
                "the {} reader says: {}",
                format.label,
                why.replace(": ", ", ")
            ))
        }
        WorkbookError::Password => Diagnostic::error(
            "Z0612",
            format!("`{path}` is protected by a password, and `import` does not read it"),
        )
        .primary(place.span, "its cells cannot be read without the password")
        .help("open it in the spreadsheet with the password, and save a copy without one"),
        WorkbookError::NoSheet { asked, sheets } => {
            let span = options.workbook.sheet_span.unwrap_or(place.span);
            match asked {
                Sheet::Name(name) => {
                    let d = Diagnostic::error("Z0101", format!("no sheet `{name}` in `{path}`"))
                        .primary(span, "named in `sheet:`, but not in the file");
                    match did_you_mean(name, sheets.iter().map(String::as_str)) {
                        Some(near) => d.help(format!("did you mean `{near}`?")),
                        None => d.help(format!("the sheets are: {}", listed(sheets))),
                    }
                }
                Sheet::Number(n) => Diagnostic::error(
                    "Z0101",
                    format!(
                        "`{path}` has {} {}, so it has no sheet {n}",
                        count(sheets.len() as u64),
                        if sheets.len() == 1 { "sheet" } else { "sheets" }
                    ),
                )
                .primary(span, "beyond the last sheet")
                .help(format!("the sheets are: {}", listed(sheets))),
            }
        }
        WorkbookError::Range(range) => Diagnostic::error(
            "Z0401",
            format!("`range: \"{range}\"` is not a range of cells"),
        )
        .primary(options.workbook.range_span.unwrap_or(place.span), "not a range")
        .help("write the first and last cells as the spreadsheet does, as in `range: \"A2:F500\"`, or the first cell alone, `range: \"B3\"`"),
        WorkbookError::Transport(IpcError::NoReaders) => Diagnostic::error(
            "Z0723",
            format!("the reader of {} files has not arrived yet", format.label),
        )
        .primary(place.span, "read by the readers' file, which is fetched after the start")
        .help("the readers of some formats travel apart from the engine, and are fetched the first time such a file is imported. Run the script again when they are here"),
        WorkbookError::Transport(IpcError::NoRoom) => Diagnostic::error(
            "Z0612",
            format!("`{path}` could not be read, as the reader ran out of memory"),
        )
        .primary(place.span, "too large to read here")
        .help("read part of the sheet with `range:`, or read the file with the `zeff` program on a computer"),
        WorkbookError::Transport(other) => crate::arrow::damaged(format.label, &other.to_string(), place),
    };
    Box::new(d.in_file(place.file))
}

/// What the words of the spreadsheet reader mean, for the faults a reader of data meets: a
/// file of another kind under a workbook's name, a workbook cut short, and a sheet whose
/// cells are not placed as the format says.
fn meaning(why: &str, format: &Format) -> Option<&'static str> {
    // A file that does not begin as a workbook of Excel 97 to 2003 does is read as one of
    // Excel 2007 or later, which is a zip archive, so that "no zip archive" is said of both.
    let no_archive = if format.name == "ods" {
        "an OpenDocument spreadsheet is a zip archive of its parts, and this file is not a whole one: it is cut short, or it is a file of another kind under a spreadsheet's name"
    } else {
        "a workbook of Excel 2007 or later is a zip archive of its sheets, and one of Excel 97 to 2003 begins with a table of its parts. This file is neither: it is cut short, or it is a file of another kind under a workbook's name"
    };
    let not_xml =
        "a part of the workbook is not written as XML is, so that it cannot be read to its end";
    let not_unpacked = "a part of the workbook does not unpack to what the archive says it holds: the file is damaged";
    let meanings: [(&str, &str); 9] = [
        ("no end record", no_archive),
        ("I/O error", not_unpacked),
        (
            "Zip error",
            "the zip archive that holds the parts of the file cannot be read to its end: the file is cut short or damaged",
        ),
        (
            "Cfb error",
            "a workbook of Excel 97 to 2003 begins with a table of its parts, and the table of this file cannot be read: the file is cut short, or it is a file of another kind under a workbook's name",
        ),
        (
            "Expecting alphanumeric character",
            "a cell of the sheet has a reference that is not a column's letters and a row's number, so that the cell cannot be placed",
        ),
        (
            "Unexpected end of xml",
            "a part of the workbook ends before it is complete",
        ),
        ("Xml attribute error", not_xml),
        ("Xml error", not_xml),
        (
            "File not found",
            "the archive lacks a part that every workbook has",
        ),
    ];
    meanings
        .iter()
        .find(|(words, _)| why.contains(words))
        .map(|(_, meaning)| *meaning)
}

/// What a value of the type is, for the message on a value that is not one.
pub(crate) fn what_fits(ty: ColumnType) -> &'static str {
    match ty {
        ColumnType::Bool => "true or false",
        ColumnType::Int => "a whole number",
        ColumnType::Float => "a number",
        ColumnType::Date => "a date",
        ColumnType::DateTime => "a date and time",
        _ => "text",
    }
}

/// A value as a cell's text: a number as the shortest text that reads back to it, as
/// `to(x, Str)` gives it, dates in ISO form, true and false as the spreadsheet shows them.
/// The text is a value: a message that quotes it tells the reader what to add to
/// `na_values:`, and the printed form of seven digits would name another number.
fn text_of(value: &Value<'_>) -> Option<String> {
    Some(match value {
        Value::Na => return None,
        Value::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_owned(),
        Value::Int(i) => i.to_string(),
        Value::Float(x) => zeff_core::types::float_text(*x),
        Value::Str(s) | Value::Category(s) => (*s).to_owned(),
        Value::Date(days) => zeff_dates::format_iso_date(*days),
        Value::DateTime(micros) => zeff_dates::format_iso_datetime(*micros),
        Value::Opaque(text) => text.clone(),
    })
}

/// A column as the type `types:` declares: each value converted, or the first that does not
/// fit, by its row from 0 and as the message shows it.
pub(crate) fn declare(column: &Column, spec: &TypeSpec) -> Result<Column, (usize, String)> {
    let target = spec.column_type();
    if column.ty() == target
        && !matches!(spec, TypeSpec::Date(Some(_)) | TypeSpec::DateTime(Some(_)))
    {
        return Ok(column.clone());
    }
    let values: Vec<Value<'_>> = (0..column.len())
        .map(|r| column.get(r).unwrap_or(Value::Na))
        .collect();
    let misfit = |r: usize, value: &Value<'_>| {
        let shown = match value {
            Value::Str(s) => format!("\"{s}\""),
            other => text_of(other).unwrap_or_default(),
        };
        (r, shown)
    };
    macro_rules! each {
        ($convert:expr) => {{
            let mut out = Vec::with_capacity(values.len());
            for (r, value) in values.iter().enumerate() {
                out.push(match value {
                    Value::Na => None,
                    other => Some($convert(other).ok_or_else(|| misfit(r, other))?),
                });
            }
            out
        }};
    }
    Ok(match spec {
        TypeSpec::Str => {
            let texts: Vec<Option<String>> = values.iter().map(text_of).collect();
            Column::strs(texts.iter().map(Option::as_deref))
        }
        TypeSpec::Bool => Column::bools(each!(|v: &Value<'_>| match v {
            Value::Bool(b) => Some(*b),
            Value::Str(s) => {
                let s = s.trim();
                if s.eq_ignore_ascii_case("true") {
                    Some(true)
                } else if s.eq_ignore_ascii_case("false") {
                    Some(false)
                } else {
                    None
                }
            }
            _ => None,
        })),
        TypeSpec::Int => Column::ints(each!(|v: &Value<'_>| match v {
            Value::Int(i) => Some(*i),
            Value::Float(x) if *x == x.trunc() && x.abs() < (1_u64 << 63) as f64 => {
                Some(*x as i64)
            }
            Value::Str(s) => s.trim().parse::<i64>().ok(),
            _ => None,
        })),
        TypeSpec::Float => {
            Column::floats(each!(|v: &Value<'_>| match v {
                Value::Int(i) => Some(*i as f64),
                Value::Float(x) => Some(*x),
                Value::Str(s) => s.trim().parse::<f64>().ok().filter(|x| x.is_finite()),
                _ => None,
            }))
            .0
        }
        TypeSpec::Date(format) => Column::dates(each!(|v: &Value<'_>| match v {
            Value::Date(days) => Some(*days),
            Value::DateTime(micros) if micros.rem_euclid(86_400_000_000) == 0 => {
                i32::try_from(micros.div_euclid(86_400_000_000)).ok()
            }
            Value::Str(s) => match format {
                Some(f) => f.parse_date(s.trim()),
                None => zeff_dates::parse_iso_date(s.trim()),
            },
            _ => None,
        })),
        TypeSpec::DateTime(format) => Column::datetimes(each!(|v: &Value<'_>| match v {
            Value::DateTime(micros) => Some(*micros),
            Value::Date(days) => Some(i64::from(*days) * 86_400_000_000),
            Value::Str(s) => match format {
                Some(f) => f.parse_datetime(s.trim()),
                None => zeff_dates::parse_iso_datetime(s.trim()).map(|p| p.micros),
            },
            _ => None,
        })),
    })
}
