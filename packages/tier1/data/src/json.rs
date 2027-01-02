//! JSON files in `import` (Language Reference, section 6.1; release 0.11.0, step 23; open
//! decision #413): `.json`, `.jsonl` and `.ndjson`.
//!
//! The kernel reads the records (`zeff_columns::json_read`), each variable by the type its
//! values have, and says what it met. A variable that `types:` declares `Str` or `Int` is
//! the exception: a number of JSON may have more digits than a Float holds, so the first is
//! kept as the file writes it and the second read from its digits, neither through a Float
//! (step 55a3). This module is the reader's place behind the interface
//! of `reader.rs`: the option `records:`, the cleaning options `encoding:`, `na_values:`,
//! `types:` and `names:`, the one note of the import, the further notes and the refusals.

use crate::csv::{CsvError, TypeSpec, decode, listed, name_columns, shown};
use crate::reader::{FileRead, FileSchema, Format, OptionSpec, Place, ReadOptions, Reader};
use crate::reader::{Sniff, format, kind_of_bytes};
use crate::workbook::{declare, what_fits};
use zeff_columns::json_read::{self, Ask, Declared, Facts, JsonError, Read};
use zeff_columns::{Column, Table};
use zeff_diagnostics::{Diagnostic, count, did_you_mean};

/// The reader of JSON files.
pub struct JsonFile;

/// Of the cleaning options, a JSON file takes all but `thousands:`: a number in it is a
/// number, written without groups of digits.
const CLEANING: &[&str] = &["encoding", "na_values", "types", "names"];

impl Reader for JsonFile {
    fn format(&self) -> &'static Format {
        format("json").expect("JSON is a format of the table")
    }

    fn sniff(&self, extension: Option<&str>, bytes: &[u8]) -> Sniff {
        if kind_of_bytes(bytes).is_some() {
            Sniff::No
        } else if extension.is_some_and(|e| self.format().extensions.contains(&e)) {
            Sniff::Yes
        } else {
            Sniff::No
        }
    }

    fn options(&self) -> &'static [OptionSpec] {
        const OWN: &[OptionSpec] = &[OptionSpec::new("records", "Str")];
        OWN
    }

    fn cleaning(&self) -> &'static [&'static str] {
        CLEANING
    }

    fn schema(
        &self,
        bytes: &[u8],
        options: &ReadOptions,
        place: &Place<'_>,
    ) -> Result<FileSchema, Box<Diagnostic>> {
        let read = self.read(bytes, options, place)?;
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
        &self,
        bytes: &[u8],
        options: &ReadOptions,
        place: &Place<'_>,
    ) -> Result<FileRead, Box<Diagnostic>> {
        let path = place.path;
        let error = |d: Diagnostic| Box::new(d.in_file(place.file));
        if bytes.is_empty() {
            return Err(error(
                Diagnostic::error("Z0612", format!("`{path}` is an empty file"))
                    .primary(place.span, "a file of no bytes")
                    .help("write the file again from the program that made it"),
            ));
        }
        // The text: UTF-8, as RFC 8259 has it, unless `encoding:` names another.
        let decoded = decode(bytes, &options.text)
            .map_err(|e| Box::new(e.diagnostic(path, place.span, place.file)))?;
        let text = std::str::from_utf8(&decoded).map_err(|e| {
            let line = decoded[..e.valid_up_to()]
                .iter()
                .filter(|&&b| b == b'\n')
                .count()
                + 1;
            Box::new(CsvError::NotUtf8 { line }.diagnostic(path, place.span, place.file))
        })?;
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let ask = Ask {
            records: options.json.records.clone(),
            na: options.text.na_values.clone(),
            lines: options.json.lines,
        };
        let parsed = json_read::parse(text, &ask).map_err(|e| refused(&e, options, place))?;

        let mut messages = Vec::new();
        let originals: Vec<String> = parsed.names().to_vec();
        let names = name_columns(&originals, &options.text, &mut messages)
            .map_err(|e| Box::new(e.diagnostic(path, place.span, place.file)))?;

        // A variable `types:` names, by the name in the file or the name the frame has.
        let position_of = |name: &str| {
            originals
                .iter()
                .position(|o| o == name)
                .or_else(|| names.iter().position(|n| n == name))
        };
        // A variable declared `Str` is read as the file writes it, and one declared `Int`
        // from its digits, neither through a Float: an identifier of twenty digits keeps
        // every one as text, and 9007199254740993 declared `Int` beside 1.0 keeps its last.
        let declared_how: Vec<(usize, Declared)> = options
            .text
            .types
            .iter()
            .filter_map(|(name, spec)| {
                let how = match spec {
                    TypeSpec::Str => Declared::Text,
                    TypeSpec::Int => Declared::Whole,
                    _ => return None,
                };
                Some((position_of(name)?, how))
            })
            .collect();
        let Read { table, facts } = parsed.table(&declared_how);

        // The declared types.
        let mut columns: Vec<Column> = table.columns().map(|(_, c)| c.clone()).collect();
        let types_span = options.workbook.types_span.unwrap_or(place.span);
        if let Some(first) = facts.not_whole.first() {
            // A number of a variable declared `Int` that is no whole number an Int holds,
            // named as the file writes it.
            let name = shown(&names[first.at]);
            return Err(error(
                Diagnostic::error(
                    "Z0606",
                    format!(
                        "record {} of `{path}` holds {} in {name}, which is {}",
                        count((first.row + 1) as u64),
                        first.written,
                        if first.beyond {
                            "beyond what an Int holds"
                        } else {
                            "not a whole number"
                        }
                    ),
                )
                .primary(types_span, format!("{name} declared as Int by `types:`"))
                .help(if first.beyond {
                    format!(
                        "declare {name} as Str to keep every digit the file has, or as Float for the nearest number a Float holds"
                    )
                } else {
                    format!("declare another type for {name}")
                }),
            ));
        }
        for (name, spec) in &options.text.types {
            let Some(at) = position_of(name) else {
                let d = Diagnostic::error("Z0101", format!("no variable `{name}` in `{path}`"))
                    .primary(types_span, "named in `types:`, but not in the records");
                let d = match did_you_mean(name, names.iter().map(String::as_str)) {
                    Some(near) => d.help(format!("did you mean `{near}`?")),
                    None if names.is_empty() => d.help("the records have no variables"),
                    None => d.help(format!("the records have: {}", listed(&names))),
                };
                return Err(error(d));
            };
            if columns[at].ty().name() == "List" {
                return Err(error(
                    Diagnostic::error(
                        "Z0606",
                        format!("{} of `{path}` holds lists, which `types:` cannot convert", shown(&names[at])),
                    )
                    .primary(types_span, format!("{} declared by `types:`", shown(&names[at])))
                    .help(format!("leave {} out of `types:`. A column of lists is opened by `unnest` from release 0.12.0", shown(&names[at]))),
                ));
            }
            columns[at] = declare(&columns[at], spec).map_err(|(row, value)| {
                let ty = spec.column_type();
                error(
                    Diagnostic::error(
                        "Z0606",
                        format!(
                            "record {} of `{path}` holds {value} in {}, which is not {}",
                            count((row + 1) as u64),
                            shown(&names[at]),
                            what_fits(ty)
                        ),
                    )
                    .primary(
                        types_span,
                        format!(
                            "{} declared as {} by `types:`",
                            shown(&names[at]),
                            ty.name()
                        ),
                    )
                    .help(if value.starts_with('"') {
                        format!(
                            "declare another type for {}, or add {value} to `na_values:`",
                            shown(&names[at])
                        )
                    } else {
                        format!("declare another type for {}", shown(&names[at]))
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
            note: note(&facts, path, &table),
            table,
            messages,
            engine: None,
        })
    }
}

/// The one note every import prints.
fn note(facts: &Facts, path: &str, table: &Table) -> String {
    let rows = table.rows();
    let cols = table.n_cols();
    let shape = format!(
        "{} {} × {} {}",
        count(rows as u64),
        if rows == 1 { "row" } else { "rows" },
        count(cols as u64),
        if cols == 1 { "variable" } else { "variables" },
    );
    let (read_as, each) = if facts.lines {
        ("JSON Lines", "a row for each line".to_string())
    } else {
        match &facts.path {
            Some(at) => ("JSON", format!("a row for each record of `{at}`")),
            None => ("JSON", "a row for each record".to_string()),
        }
    };
    format!(
        "{path} read as {read_as}: {shape}, {each}, types as the file gives them. JSON carries no labels, value labels or categories"
    )
}

/// The names of columns, each in backticks, joined.
fn named(names: &[String], columns: &[usize]) -> String {
    let named: Vec<String> = columns
        .iter()
        .map(|at| format!("`{}`", names[*at]))
        .collect();
    listed(&named)
}

/// What the reading met, a note for each kind.
fn notes(
    facts: &Facts,
    names: &[String],
    na_values: &[String],
    declared: &dyn Fn(usize) -> bool,
) -> Vec<Diagnostic> {
    let mut notes = Vec::new();
    // The one record of a file named as JSON Lines may be an object that holds the records,
    // which under another name is refused with the same paths (#450).
    match facts.inside.as_slice() {
        [] => {}
        [one] => notes.push(Diagnostic::plain_note(format!(
            "the one record of the file holds an array of records at `{one}`. To read those as the rows, add `records: \"{one}\"`"
        ))),
        many => {
            let shown: Vec<String> = many.iter().map(|a| format!("`{a}`")).collect();
            notes.push(Diagnostic::plain_note(format!(
                "the one record of the file holds arrays of records at {}. To read one of them as the rows, name it with `records:`, as in `records: \"{}\"`",
                listed(&shown),
                many[0]
            )));
        }
    }
    if !facts.nested.is_empty() {
        let n = facts.nested.len();
        let first = &names[facts.nested[0]];
        notes.push(Diagnostic::plain_note(format!(
            "{} {} from objects inside the records, each named by its path, as `{first}`",
            count(n as u64),
            if n == 1 {
                "variable comes"
            } else {
                "variables come"
            },
        )));
    }
    if !facts.both.is_empty() {
        let n = facts.both.len();
        notes.push(Diagnostic::plain_note(format!(
            "{} {} a value in some records and an object in others. The values are kept under the key, and the fields of the objects under their paths",
            named(names, &facts.both),
            if n == 1 { "holds" } else { "hold" },
        )));
    }
    let mixed: Vec<usize> = facts
        .mixed
        .iter()
        .copied()
        .filter(|at| !declared(*at))
        .collect();
    if !mixed.is_empty() {
        let one = mixed.len() == 1;
        notes.push(Diagnostic::plain_note(format!(
            "{} read as Str, as {} values are of more than one kind, such as numbers and text. Each value is kept as the file writes it. Declare a type with `types:` to read {} otherwise",
            named(names, &mixed) + if one { " is" } else { " are" },
            if one { "its" } else { "their" },
            if one { "it" } else { "them" }
        )));
    }
    if !facts.lists.is_empty() {
        let text = match facts.lists.as_slice() {
            [(at, kind)] => format!(
                "`{}` holds arrays, kept as a column of lists of {kind}",
                names[*at]
            ),
            many => {
                let kinds: Vec<String> = many
                    .iter()
                    .map(|(at, kind)| format!("`{}` of {kind}", names[*at]))
                    .collect();
                format!(
                    "{} hold arrays, kept as columns of lists, {}",
                    named(names, &many.iter().map(|(at, _)| *at).collect::<Vec<_>>()),
                    listed(&kinds)
                )
            }
        };
        notes.push(Diagnostic::plain_note(format!(
            "{text}. `unnest` opens such a column from release 0.12.0"
        )));
    }
    if !facts.mixed_lists.is_empty() {
        notes.push(Diagnostic::plain_note(format!(
            "the lists of {} hold items of more than one kind, and each item is kept as text, an object or an array as the JSON it is",
            named(names, &facts.mixed_lists),
        )));
    }
    for (at, n) in &facts.single_in_lists {
        notes.push(Diagnostic::plain_note(format!(
            "{} {} of `{}` {} a single value among lists, and {} kept as a list of one",
            count(*n as u64),
            if *n == 1 { "value" } else { "values" },
            names[*at],
            if *n == 1 { "is" } else { "are" },
            if *n == 1 { "is" } else { "each is" }
        )));
    }
    let wide: Vec<usize> = facts
        .wide
        .iter()
        .copied()
        .filter(|at| !declared(*at))
        .collect();
    if !wide.is_empty() {
        notes.push(Diagnostic::plain_note(format!(
            "{} {} whole numbers beyond what an Int holds, and {} read as Float, each the nearest number a Float holds. Declare {} as Str with `types:` to keep every digit the file has",
            named(names, &wide),
            if wide.len() == 1 { "holds" } else { "hold" },
            if wide.len() == 1 { "is" } else { "are" },
            if wide.len() == 1 { "it" } else { "them" }
        )));
    }
    for (at, n) in &facts.beyond {
        notes.push(Diagnostic::plain_note(format!(
            "{} {} of `{}` {} beyond the largest number a Float holds, and {} read as Inf or -Inf",
            count(*n as u64),
            if *n == 1 { "value" } else { "values" },
            names[*at],
            if *n == 1 { "is" } else { "are" },
            if *n == 1 { "is" } else { "are" }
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
    notes
}

/// The refusal of a file the kernel could not read.
fn refused(error: &JsonError, options: &ReadOptions, place: &Place<'_>) -> Box<Diagnostic> {
    let path = place.path;
    let records_span = options.json.records_span.unwrap_or(place.span);
    const SHAPE: &str = "a frame is read from an array of objects, one for each row, as `[{\"id\": 1}, {\"id\": 2}]`, or from JSON Lines, one object on each line";
    let d = match error {
        JsonError::Damaged { line, column, what } => Diagnostic::error(
            "Z0612",
            format!("`{path}` is not a whole JSON file"),
        )
        .primary(place.span, format!("not JSON at line {}, column {}", count(*line as u64), count(*column as u64)))
        .help(format!("at line {}, column {}: {what}", count(*line as u64), count(*column as u64)))
        .help("write the file again from the program that made it, or mend it at that place"),
        JsonError::TooDeep { line, column } => Diagnostic::error(
            "Z0612",
            format!("`{path}` nests arrays and objects more than {} levels deep", json_read::DEEPEST),
        )
        .primary(place.span, format!("too deep from line {}, column {}", count(*line as u64), count(*column as u64)))
        .help("a table of data is never nested so deep. Check that the file is the one meant"),
        JsonError::Nothing => Diagnostic::error("Z0612", format!("`{path}` holds no JSON value"))
            .primary(place.span, "nothing but white space")
            .help("write the file again from the program that made it"),
        JsonError::NoRecords { holds, arrays } => {
            let d = Diagnostic::error(
                "Z0612",
                format!("`{path}` holds {holds}, not an array of records"),
            )
            .primary(place.span, "no records to read as rows");
            match arrays.as_slice() {
                // An object that holds no array of records may be a record itself, which a
                // file named as JSON Lines holds on its one line (#450).
                [] if *holds == "an object" => d.help(SHAPE).help(
                    "if the object is the one record of the file, read it as JSON Lines with `format: \"jsonl\"`",
                ),
                [] => d.help(SHAPE),
                [one] => d.help(format!(
                    "name the array of records with `records:`. The file has one at `{one}`, read with `records: \"{one}\"`"
                )),
                many => {
                    let shown: Vec<String> = many.iter().map(|a| format!("`{a}`")).collect();
                    d.help(format!(
                        "name the array of records with `records:`, as in `records: \"{}\"`. The file has arrays of records at {}",
                        many[0],
                        listed(&shown)
                    ))
                }
            }
        }
        JsonError::NoKey { path: at, key, keys } => {
            let whole = if at.is_empty() {
                "the file's object".to_string()
            } else {
                format!("the object at `{at}`")
            };
            let d = Diagnostic::error("Z0101", format!("{whole} in `{path}` has no key `{key}`"))
                .primary(records_span, "named in `records:`");
            match did_you_mean(key, keys.iter().map(String::as_str)) {
                Some(near) => d.help(format!("did you mean `{near}`?")),
                None if keys.is_empty() => d.help("the object there is empty"),
                None => {
                    let shown: Vec<String> = keys.iter().map(|k| format!("`{k}`")).collect();
                    d.help(format!("its keys are {}", listed(&shown)))
                }
            }
        }
        JsonError::NotArray { path: at, holds } => Diagnostic::error(
            "Z0612",
            if at.is_empty() {
                format!("`{path}` holds {holds}, where `records:` looks for an object")
            } else if options.json.records.as_deref() != Some(at.as_str()) {
                format!("`{at}` in `{path}` is {holds}, where `records:` looks for an object")
            } else {
                format!("`{at}` in `{path}` is {holds}, not an array of records")
            },
        )
        .primary(records_span, "named in `records:`")
        .help("name the path to an array of objects, the keys joined by dots, as in `records: \"data.items\"`"),
        JsonError::NotRecord { record, line, holds, lines } => Diagnostic::error(
            "Z0612",
            if *lines {
                format!("line {} of `{path}` holds {holds}, not a record", count(*line as u64))
            } else {
                format!("item {} of the records of `{path}` is {holds}, not an object", count(*record as u64))
            },
        )
        .primary(place.span, "each record must be an object")
        .help(SHAPE),
        JsonError::LinesWithPath => Diagnostic::error(
            "Z0401",
            format!("`records:` does not apply to `{path}`, which holds JSON Lines"),
        )
        .primary(records_span, "each line is a record")
        .help("leave `records:` out. A file of JSON Lines has one record on each line"),
        JsonError::RepeatedKey { record, key } => Diagnostic::error(
            "Z0605",
            format!("record {} of `{path}` gives the key `{key}` twice", count(*record as u64)),
        )
        .primary(place.span, "the keys of a record must be distinct")
        .help("write the file again with one value for each key. Programs differ on which of the two they would keep"),
        JsonError::RepeatedName { record, name } => Diagnostic::error(
            "Z0605",
            format!("record {} of `{path}` gives two values the name `{name}`", count(*record as u64)),
        )
        .primary(place.span, "a key with a dot, and a path through an object, name one variable")
        .help("rename the key with the dot in the program that made the file"),
    };
    Box::new(d.in_file(place.file))
}
