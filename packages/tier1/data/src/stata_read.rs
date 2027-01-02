//! Stata files in `import` (Language Reference, section 6.1; release 0.11.0, step 22b;
//! zeff_open_decisions.md, #412): `.dta` of the versions 102 to 119.
//!
//! The kernel reads the file (`zeff_columns::dta_read`), each variable by its storage type and
//! its display format, and says what it met on the way: missing values with a letter, numbers
//! outside a type's range, dates outside Stata's calendar, formats that count what no type of
//! Zeff does. This module is the reader's place behind the interface of `reader.rs`: the
//! cleaning options `encoding:` and `names:`, the one note of the import, the further notes
//! and the refusals.

use crate::arrow::damaged;
use crate::csv::{listed, name_columns, shown};
use crate::reader::{FileRead, FileSchema, Format, Kind, OptionSpec, Place, ReadOptions, Reader};
use crate::reader::{Sniff, format, kind_of_bytes};
use zeff_columns::dta_read::{self, Decode, DtaError, Facts, Met};
use zeff_columns::{ColumnType, MetadataKey, Opaque, Table};
use zeff_diagnostics::{Diagnostic, count};

/// The reader of Stata files.
pub struct StataFile;

/// Of the cleaning options, a Stata file takes `encoding:`, for the text of a file before
/// version 118, which does not name its encoding, and `names:`. Its values have their types
/// and their missing values, so the options that read text have nothing to act on.
const CLEANING: &[&str] = &["encoding", "names"];

/// The versions read, as a message lists them.
fn versions() -> String {
    let all: Vec<String> = dta_read::VERSIONS.iter().map(u16::to_string).collect();
    listed(&all)
}

impl Reader for StataFile {
    fn format(&self) -> &'static Format {
        format("dta").expect("Stata is a format of the table")
    }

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

    fn cleaning(&self) -> &'static [&'static str] {
        CLEANING
    }

    fn schema(
        &self,
        bytes: &[u8],
        options: &ReadOptions,
        place: &Place<'_>,
    ) -> Result<FileSchema, Box<Diagnostic>> {
        let columns = with_decoder(options, |decode| dta_read::schema(bytes, decode))
            .map_err(|e| refusal(&e, bytes, options, place))?;
        let originals: Vec<String> = columns.iter().map(|(name, _)| name.clone()).collect();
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
        let dta_read::Read { table, facts } =
            with_decoder(options, |decode| dta_read::read(bytes, decode))
                .map_err(|e| refusal(&e, bytes, options, place))?;
        let originals: Vec<String> = table.names().to_vec();
        let mut messages = Vec::new();
        let names = name_columns(&originals, &options.text, &mut messages)
            .map_err(|e| Box::new(e.diagnostic(place.path, place.span, place.file)))?;
        let table = if names == originals {
            table
        } else {
            let columns = names
                .iter()
                .cloned()
                .zip(table.columns().map(|(_, c)| c.clone()))
                .collect();
            Table::new(columns).expect("names the rule made distinct")
        };
        messages.extend(notes(&facts, &names));
        Ok(FileRead {
            note: note(&facts, place.path, &table),
            table,
            messages,
            engine: None,
        })
    }
}

/// Run a reading with the decoder of the encoding `encoding:` names, or with none where the
/// call does not have the option.
fn with_decoder<T>(options: &ReadOptions, run: impl FnOnce(Option<Decode<'_>>) -> T) -> T {
    match options.text.encoding {
        None => run(None),
        Some(encoding) => {
            let decode = move |bytes: &[u8]| {
                let (text, had_errors) = encoding.decode_without_bom_handling(bytes);
                (!had_errors).then(|| text.into_owned())
            };
            run(Some(&decode))
        }
    }
}

/// `1 value`, `3 values`.
fn values(n: usize) -> String {
    format!(
        "{} {}",
        count(n as u64),
        if n == 1 { "value" } else { "values" }
    )
}

/// `1 variable`, `3 variables`.
fn variables(n: usize) -> String {
    format!(
        "{} {}",
        count(n as u64),
        if n == 1 { "variable" } else { "variables" }
    )
}

/// The one note of the import: what was read, and what the file carried beyond values.
fn note(facts: &Facts, path: &str, table: &Table) -> String {
    let with = |key: MetadataKey| {
        table
            .columns()
            .filter(|(_, c)| c.metadata().get(key).is_some())
            .count()
    };
    let of_type =
        |wanted: fn(ColumnType) -> bool| table.columns().filter(|(_, c)| wanted(c.ty())).count();
    let mut carried = Vec::new();
    for (n, what) in [
        (with(MetadataKey::Label), "labels for"),
        (with(MetadataKey::ValueLabels), "value labels for"),
        (with(MetadataKey::MissingCodes), "missing codes for"),
        (of_type(|ty| ty == ColumnType::Date), "dates in"),
        (of_type(|ty| ty == ColumnType::DateTime), "times in"),
        (
            of_type(|ty| matches!(ty, ColumnType::Opaque(Opaque::Period(_)))),
            "periods in",
        ),
    ] {
        if n > 0 {
            carried.push(format!("{what} {}", variables(n)));
        }
    }
    let labelled = if facts.label.is_empty() {
        String::new()
    } else {
        format!(". Its data are labelled \"{}\"", facts.label)
    };
    format!(
        "{path} read as Stata, version {}: {} {} × {}. The file carries {}{labelled}",
        facts.version,
        count(table.rows() as u64),
        if table.rows() == 1 { "row" } else { "rows" },
        variables(table.n_cols()),
        if carried.is_empty() {
            "no labels, value labels, missing codes or dates".to_string()
        } else {
            listed(&carried)
        }
    )
}

/// What the reading met, a note for each kind.
fn notes(facts: &Facts, names: &[String]) -> Vec<Diagnostic> {
    let mut notes = Vec::new();
    let each = facts.met.iter().zip(names);
    let total = |of: fn(&Met) -> usize| -> (usize, Vec<String>) {
        let met: Vec<(&Met, &String)> = each.clone().filter(|(m, _)| of(m) > 0).collect();
        (
            met.iter().map(|(m, _)| of(m)).sum(),
            met.iter().map(|(_, name)| shown(name)).collect(),
        )
    };
    let some = |names: &[String]| {
        const SHOWN: usize = 6;
        if names.len() <= SHOWN {
            listed(names)
        } else {
            format!(
                "{} and {} more",
                names[..SHOWN].join(", "),
                count((names.len() - SHOWN) as u64)
            )
        }
    };
    let are = |n: usize| if n == 1 { "is" } else { "are" };

    let (n, columns) = total(|m| m.extended);
    if n > 0 {
        notes.push(Diagnostic::plain_note(format!(
            "{} of {} {} missing with a letter in Stata, from `.a` to `.z`, and {} read as NA. The letters met are kept in `missing_codes` of each variable",
            values(n),
            some(&columns),
            are(n),
            are(n)
        )));
    }
    let (n, columns) = total(|m| m.outside);
    if n > 0 {
        notes.push(Diagnostic::plain_note(format!(
            "{} of {} {} outside the range Stata gives the type of the variable, and {} read as NA",
            values(n),
            some(&columns),
            are(n),
            are(n)
        )));
    }
    let (n, columns) = total(|m| m.out_of_calendar);
    if n > 0 {
        notes.push(Diagnostic::plain_note(format!(
            "{} of {} {} outside the years 100 to 9999, where Stata shows a missing value. {} read as the {} counted",
            values(n),
            some(&columns),
            are(n),
            if n == 1 { "It is" } else { "They are" },
            if n == 1 { "day, time or period" } else { "days, times or periods" }
        )));
    }
    let (n, columns) = total(|m| m.beyond);
    if n > 0 {
        notes.push(Diagnostic::plain_note(format!(
            "{} of {} {} beyond what a Date or a DateTime holds, and {} read as NA",
            values(n),
            some(&columns),
            are(n),
            are(n)
        )));
    }
    let (n, columns) = total(|m| m.not_whole);
    if n > 0 {
        notes.push(Diagnostic::plain_note(format!(
            "{} of {} {} not whole, and {} read as the day, the millisecond or the period the value lies in",
            values(n),
            some(&columns),
            are(n),
            are(n)
        )));
    }
    let (n, columns) = total(|m| m.binary);
    if n > 0 {
        notes.push(Diagnostic::plain_note(format!(
            "{} of {} {} binary data and not text, and {} read as NA",
            values(n),
            some(&columns),
            are(n),
            are(n)
        )));
    }
    let named = |of: fn(&Met) -> bool| -> Vec<String> {
        each.clone()
            .filter(|(m, _)| of(m))
            .map(|(_, name)| shown(name))
            .collect()
    };
    let leap = named(|m| m.leap_seconds);
    if !leap.is_empty() {
        notes.push(Diagnostic::plain_note(format!(
            "{} {} time with leap seconds, by the format `%tC`. Each time is read as the time of day it names in UTC, which a DateTime holds",
            some(&leap),
            if leap.len() == 1 { "counts" } else { "count" }
        )));
    }
    for (letters, what) in [
        ("tw", "weeks, 52 to a year from the first week of 1960"),
        ("th", "half-years from the first half of 1960"),
        ("tb", "the days of a business calendar"),
    ] {
        let kept = each
            .clone()
            .filter(|(m, _)| m.count_kept == Some(letters))
            .map(|(_, name)| shown(name))
            .collect::<Vec<_>>();
        if !kept.is_empty() {
            notes.push(Diagnostic::plain_note(format!(
                "{} {} {what}, by the format `%{letters}`. Zeff has no type for that count, and it is kept as the numbers Stata holds",
                some(&kept),
                if kept.len() == 1 { "counts" } else { "count" }
            )));
        }
    }
    let dropped = named(|m| m.labels_dropped);
    if !dropped.is_empty() {
        notes.push(Diagnostic::plain_note(format!(
            "the value labels of {} are not kept, as text, dates, times and periods hold none",
            some(&dropped)
        )));
    }
    let absent = named(|m| m.labels_absent.is_some());
    if !absent.is_empty() {
        notes.push(Diagnostic::plain_note(format!(
            "{} {} value labels that the file does not hold, and {} read without them",
            some(&absent),
            if absent.len() == 1 { "names" } else { "name" },
            are(absent.len())
        )));
    }
    if facts.long_text_as_118 {
        notes.push(Diagnostic::plain_note(
            "the file refers to its long texts as version 118 does, as R's `haven` writes a file of version 119, and they are read so",
        ));
    }
    if facts.characteristics > 0 {
        notes.push(Diagnostic::plain_note(format!(
            "the file holds {} {}, where Stata keeps its notes among other things. {} not read",
            count(facts.characteristics as u64),
            if facts.characteristics == 1 {
                "characteristic"
            } else {
                "characteristics"
            },
            if facts.characteristics == 1 {
                "It is"
            } else {
                "They are"
            }
        )));
    }
    notes
}

/// The part of a file as a message names it.
fn part(place: &dta_read::Place) -> String {
    match place {
        dta_read::Place::DataLabel => "the label of the data".to_owned(),
        dta_read::Place::Name(at) => format!("the name of variable {}", count(*at as u64 + 1)),
        dta_read::Place::Format(column) => format!("the display format of `{column}`"),
        dta_read::Place::Label(column) => format!("the label of `{column}`"),
        dta_read::Place::ValueLabel(set) if set.is_empty() => {
            "the name of a set of value labels".to_owned()
        }
        dta_read::Place::ValueLabel(set) => format!("the value labels `{set}`"),
        dta_read::Place::Value { column, row } => {
            format!("row {} of `{column}`", count(*row as u64 + 1))
        }
    }
}

/// The refusal of a file the kernel could not read as a Stata file.
fn refusal(
    error: &DtaError,
    bytes: &[u8],
    options: &ReadOptions,
    place: &Place<'_>,
) -> Box<Diagnostic> {
    let path = place.path;
    let d = match error {
        DtaError::NotStata if bytes.is_empty() => {
            Diagnostic::error("Z0612", format!("`{path}` is an empty file"))
                .primary(place.span, "a file of no bytes")
                .help("write the file again from the program that made it")
        }
        DtaError::NotStata => Diagnostic::error("Z0612", format!("`{path}` is not a Stata file"))
            .primary(place.span, "it does not begin as a Stata file does")
            .help("a file of delimited text is read with `format: \"csv\"`, whatever its name. A Stata file is written by Stata, by `save`, or by R's `haven::write_dta`"),
        DtaError::Version(version) => Diagnostic::error(
            "Z0612",
            format!("`{path}` is a Stata file of version {version}, which `import` does not read"),
        )
        .primary(place.span, format!("the versions read are {}", versions()))
        .help(if *version > 119 {
            "write the file again in Stata with `saveold`, which writes an earlier version, and import that"
        } else {
            "no Stata that was released writes this version. Write the file again from the program that made it"
        }),
        DtaError::Text(at) => {
            let version = dta_read::version_of(bytes).unwrap_or(0);
            let (encoding, help) = match options.text.encoding {
                Some(encoding) => (
                    encoding.name().to_owned(),
                    if version >= 118 {
                        "a Stata file from version 118 holds UTF-8, and is read so without `encoding:`"
                    } else {
                        "name the encoding the file was written in. Without `encoding:` a Stata file before version 118 is read as Windows-1252, which has a character for almost every byte"
                    },
                ),
                None => (
                    "UTF-8".to_owned(),
                    "a Stata file from version 118 holds UTF-8. This one holds bytes that are not, so name the encoding they are in, as in `encoding: \"windows-1252\"`",
                ),
            };
            Diagnostic::error(
                "Z0608",
                format!("{} in `{path}` cannot be decoded as {encoding}", part(at)),
            )
            .primary(place.span, "bytes the encoding does not have")
            .help(help)
        }
        DtaError::RepeatedName(name) => Diagnostic::error(
            "Z0605",
            format!("`{path}` has two variables called `{name}`"),
        )
        .primary(place.span, "column names must be distinct")
        .help("rename one of them in the program that made the file"),
        DtaError::Cut(what) => damaged(
            "Stata",
            &format!(
                "the file ends inside {}",
                if what.starts_with('<') {
                    format!("the section `{what}`")
                } else {
                    (*what).to_owned()
                }
            ),
            place,
        ),
        DtaError::Type { column, code } => damaged(
            "Stata",
            &format!(
                "variable `{column}` has the storage type {code}, which version {} does not have",
                dta_read::version_of(bytes).unwrap_or(0)
            ),
            place,
        ),
        DtaError::Damaged(detail) => damaged("Stata", detail, place),
    };
    Box::new(d.in_file(place.file))
}
