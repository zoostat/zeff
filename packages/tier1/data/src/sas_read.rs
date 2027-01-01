//! SAS files in `import` (Language Reference, sections 4.3 and 6.1; release 0.12.0, step 9c):
//! the data files, `.sas7bdat`, and the transport files, `.xpt`.
//!
//! The kernel reads the file (`zeff_columns::sas_read` for a data file and
//! `zeff_columns::xpt_read` for a transport file), each column by its kind and the name of
//! its format, and says what it met on the way: the special missing values, dates beyond
//! what a Date holds, a day that holds a time of day too. This module is the readers' place
//! behind the interface of `reader.rs`: the cleaning options `encoding:` and `names:`, the
//! decoder of a data file that names an encoding the kernel does not read by itself, the one
//! note of the import, the further notes and the refusals.
//!
//! A file is known by its first bytes, whatever its name. A transport file names no
//! encoding: its text is read as UTF-8 where all of it is UTF-8 and as Windows-1252
//! otherwise, or in the encoding the call names. Where it holds several tables the first is
//! read, and a note names them all.
//!
//! The rows of a data file may be packed, and a packed file of a few bytes may say it holds
//! rows without end. Before the rows are read, what they unpack to is held to the most a
//! packed file may unpack to in the run, as a file packed with gzip is (#415).

use crate::arrow::damaged;
use crate::csv::{listed, name_columns, shown};
use crate::packed::{CEILING, size_text};
use crate::reader::{FileRead, FileSchema, Format, Kind, OptionSpec, Place, ReadOptions, Reader};
use crate::reader::{Sniff, format, kind_of_bytes};
use crate::spss_read::{of_name, values, variables, with_decoder};
use encoding_rs::Encoding;
use zeff_columns::sas_read::{self, Met, SasError};
use zeff_columns::xpt_read;
use zeff_columns::{ColumnType, MetadataKey, Opaque, Table};
use zeff_diagnostics::{Diagnostic, count};

/// The reader of SAS files: data files and transport files.
pub struct SasFile;

/// Of the cleaning options, a SAS file takes `encoding:`, for a file that names no encoding
/// or the wrong one, and `names:`. Its values have their types and their missing values, so
/// the options that read text have nothing to act on.
const CLEANING: &[&str] = &["encoding", "names"];

impl Reader for SasFile {
    fn format(&self) -> &'static Format {
        format("sas7bdat").expect("SAS is a format of the table")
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
        let (table, _, _) = kernel(bytes, options, place)?;
        let originals: Vec<String> = table.names().to_vec();
        let mut messages = Vec::new();
        let names = name_columns(&originals, &options.text, &mut messages)
            .map_err(|e| Box::new(e.diagnostic(place.path, place.span, place.file)))?;
        Ok(FileSchema {
            columns: names
                .into_iter()
                .zip(table.columns().map(|(_, column)| column.ty()))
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
        let (table, said, named) = kernel(bytes, options, place)?;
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
        messages.extend(notes(&said, &names, named));
        Ok(FileRead {
            note: note(&said, place.path, &table),
            table,
            messages,
        })
    }
}

// ----- the reading -----

/// What the kernel says of a file beyond its table, whichever of the two kinds it is.
struct Said {
    /// The label of the table, or the empty text.
    label: String,
    /// One entry for each column, in the file's order.
    met: Vec<Met>,
    /// A transport file: the names of its tables, the one read, and whether its text was
    /// taken for Windows-1252 since it names no encoding and is not UTF-8.
    transport: Option<Transport>,
}

struct Transport {
    tables: Vec<String>,
    read: String,
    taken_for_windows_1252: bool,
}

/// The table of a file and what the kernel said of it, or the refusal; and the name the
/// file gives its encoding, where that name chose the decoder.
fn kernel(
    bytes: &[u8],
    options: &ReadOptions,
    place: &Place<'_>,
) -> Result<(Table, Said, Option<String>), Box<Diagnostic>> {
    let refuse = |error: &SasError| refusal(error, bytes, options, place);
    if xpt_read::begins(bytes) {
        let xpt_read::Read { table, facts } = with_decoder(options.text.encoding, |decode| {
            xpt_read::read(bytes, None, decode)
        })
        .map_err(|e| refuse(&e))?;
        let said = Said {
            label: facts.label,
            met: facts.met,
            transport: Some(Transport {
                read: facts.table,
                tables: facts.tables,
                taken_for_windows_1252: facts.encoding.as_deref() == Some("windows-1252"),
            }),
        };
        return Ok((table, said, None));
    }
    let how = decoder(bytes, options).map_err(|e| refuse(&e))?;
    // What the rows unpack to, before they are read. Rows that are not packed take no more
    // than the file does.
    let unpacked = sas_read::row_bytes(bytes).map_err(|e| refuse(&e))?;
    let most = options.unpack_limit.unwrap_or(CEILING);
    if unpacked > bytes.len() as u64 && unpacked > most {
        let path = place.path;
        let d = match options.unpack_limit {
            Some(limit) => Diagnostic::error(
                "Z0704",
                format!(
                    "the rows of `{path}` unpack to more than {}, a fifth of this run's memory budget of {}",
                    size_text(limit),
                    size_text(limit.saturating_mul(5))
                ),
            )
            .primary(place.span, "unpacked past the limit")
            .help("a SAS data file written with `COMPRESS=` holds its rows packed, and a file may need five times the size of its rows while its columns are built. Raise the budget with `--memory` or with `memory =` in `zeff.toml`, or import a smaller file"),
            None => Diagnostic::error(
                "Z0612",
                format!(
                    "the rows of `{path}` unpack to more than {}, the most `import` unpacks",
                    size_text(CEILING)
                ),
            )
            .primary(place.span, "unpacked past the limit")
            .help("a SAS data file written with `COMPRESS=` holds its rows packed. Write the file again in parts from the program that made it, and import each"),
        };
        return Err(Box::new(d.in_file(place.file)));
    }
    let sas_read::Read { table, facts } =
        with_decoder(how.encoding, |decode| sas_read::read(bytes, decode))
            .map_err(|e| refuse(&e))?;
    let said = Said {
        label: facts.label,
        met: facts.met,
        transport: None,
    };
    Ok((table, said, how.named))
}

// ----- the encoding -----

/// How the text of a data file is decoded.
struct Decoder {
    /// The encoding the kernel is given a decoder of; `None` where it reads the text itself.
    encoding: Option<&'static Encoding>,
    /// The name the file gives its encoding, where that name chose the decoder.
    named: Option<String>,
}

/// The decoder of a data file: that of `encoding:` where the call has it; or that of the
/// encoding the file names, where it is not one the kernel reads by itself; or none.
fn decoder(bytes: &[u8], options: &ReadOptions) -> Result<Decoder, SasError> {
    if let Some(encoding) = options.text.encoding {
        return Ok(Decoder {
            encoding: Some(encoding),
            named: None,
        });
    }
    match sas_read::encoding(bytes)? {
        None => Ok(Decoder {
            encoding: None,
            named: None,
        }),
        // A name no decoder is known by gives none, and the kernel, which has none
        // either, refuses the file by that name.
        Some(name) => Ok(Decoder {
            encoding: of_name(&name),
            named: Some(name),
        }),
    }
}

// ----- the notes -----

/// The one note of the import: what was read, and what the file carried beyond values.
fn note(said: &Said, path: &str, table: &Table) -> String {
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
        (with(MetadataKey::MissingCodes), "missing codes for"),
        (of_type(|ty| ty == ColumnType::Date), "dates in"),
        (of_type(|ty| ty == ColumnType::DateTime), "times in"),
        (
            of_type(|ty| ty == ColumnType::Opaque(Opaque::Duration)),
            "spans of time in",
        ),
        (
            of_type(|ty| matches!(ty, ColumnType::Opaque(Opaque::Period(_)))),
            "periods in",
        ),
    ] {
        if n > 0 {
            carried.push(format!("{what} {}", variables(n)));
        }
    }
    let labelled = if said.label.is_empty() {
        String::new()
    } else {
        format!(". Its data are labelled \"{}\"", said.label)
    };
    format!(
        "{path} read as SAS: {} {} × {}. The file carries {}{labelled}",
        count(table.rows() as u64),
        if table.rows() == 1 { "row" } else { "rows" },
        variables(table.n_cols()),
        if carried.is_empty() {
            "no labels, missing codes or dates".to_string()
        } else {
            listed(&carried)
        }
    )
}

/// What the reading met, a note for each kind.
fn notes(said: &Said, names: &[String], named: Option<String>) -> Vec<Diagnostic> {
    let mut notes = Vec::new();
    let each = said.met.iter().zip(names);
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

    if let Some(name) = named {
        notes.push(Diagnostic::plain_note(format!(
            "the file says its text is in the encoding {name}, and it is read so"
        )));
    }
    if let Some(transport) = &said.transport {
        if transport.taken_for_windows_1252 {
            notes.push(Diagnostic::plain_note(
                "a SAS transport file names no encoding. The text of this one is not UTF-8, and is read as Windows-1252. Another encoding is named with `encoding:`",
            ));
        }
        if transport.tables.len() > 1 {
            notes.push(Diagnostic::plain_note(format!(
                "the file holds {} tables: {}. The first, {}, is read",
                count(transport.tables.len() as u64),
                listed(&transport.tables),
                transport.read
            )));
        }
    }
    let (n, columns) = total(|m| m.special);
    if n > 0 {
        notes.push(Diagnostic::plain_note(format!(
            "{} of {} {} among the special missing values of SAS, `._` and `.A` to `.Z`, and {} read as NA. Those each variable holds are kept in its `missing_codes`",
            values(n),
            some(&columns),
            are(n),
            are(n)
        )));
    }
    let (n, columns) = total(|m| m.beyond);
    if n > 0 {
        notes.push(Diagnostic::plain_note(format!(
            "{} of {} {} beyond what a Date, a DateTime, a Duration or a Period holds, and {} read as NA",
            values(n),
            some(&columns),
            are(n),
            are(n)
        )));
    }
    let (n, columns) = total(|m| m.not_whole);
    if n > 0 {
        notes.push(Diagnostic::plain_note(format!(
            "{} of {} {} more than the format shows, a time of day or a day within the month, and {} read as the day or the period {} in",
            values(n),
            some(&columns),
            if n == 1 { "holds" } else { "hold" },
            are(n),
            if n == 1 { "it lies" } else { "they lie" }
        )));
    }
    let weeks: Vec<String> = each
        .clone()
        .filter(|(m, _)| m.week_as_day)
        .map(|(_, name)| shown(name))
        .collect();
    if !weeks.is_empty() {
        notes.push(Diagnostic::plain_note(format!(
            "{} {} shown by SAS as a week of a year, by a format such as `WEEKU`. Zeff has no period of weeks, and each value is read as the day it holds",
            some(&weeks),
            are(weeks.len())
        )));
    }
    notes
}

// ----- the refusals -----

/// The part of a file as a message names it.
fn part(place: &sas_read::Place) -> String {
    match place {
        sas_read::Place::TableName => "the name of the table".to_owned(),
        sas_read::Place::TableLabel => "the label of the table".to_owned(),
        sas_read::Place::Name(at) => format!("the name of variable {}", count(*at as u64 + 1)),
        sas_read::Place::Label(column) => format!("the label of `{column}`"),
        sas_read::Place::Format(column) => format!("the name of the format of `{column}`"),
        sas_read::Place::Value { column, row } => {
            format!("row {} of `{column}`", count(*row as u64 + 1))
        }
    }
}

/// Where a file ends, by the part the kernel names.
fn cut(what: &str) -> String {
    match what {
        "header" => "the file ends inside its header".to_owned(),
        "pages" => "the file ends before the last of the pages its header counts".to_owned(),
        "table" => "the file ends inside the records that begin a table".to_owned(),
        "columns" => "the file ends inside the descriptions of its columns".to_owned(),
        "labels" => "the file ends inside the list of its long labels".to_owned(),
        "rows" => "the file ends inside a row, or holds more after its last row".to_owned(),
        other => format!("the file ends inside {other}"),
    }
}

/// The refusal of a file the kernel could not read as a SAS file.
fn refusal(
    error: &SasError,
    bytes: &[u8],
    options: &ReadOptions,
    place: &Place<'_>,
) -> Box<Diagnostic> {
    const NAME_IT: &str = "name the encoding with `encoding:`, by a name of the WHATWG list such as `windows-1250` or `shift_jis`";
    let path = place.path;
    let d = match error {
        SasError::NotSas if bytes.is_empty() => {
            Diagnostic::error("Z0612", format!("`{path}` is an empty file"))
                .primary(place.span, "a file of no bytes")
                .help("write the file again from the program that made it")
        }
        SasError::NotSas => Diagnostic::error("Z0612", format!("`{path}` is not a SAS file"))
            .primary(
                place.span,
                "it begins neither as a SAS data file nor as a transport file does",
            )
            .help("a file of delimited text is read with `format: \"csv\"`, whatever its name. A SAS data file, `.sas7bdat`, is written by SAS, and a transport file, `.xpt`, by SAS or by R's `haven::write_xpt`"),
        SasError::Text(at) => {
            // A transport file read without `encoding:` is never refused for its text:
            // it is read as Windows-1252 where it is not UTF-8, and every byte is a
            // character of that.
            let (encoding, help) = match options.text.encoding {
                Some(encoding) => (
                    encoding.name().to_owned(),
                    "name the encoding the file was written in. Without `encoding:` a SAS data file is read in the encoding it names, and a transport file, which names none, as UTF-8 or as Windows-1252",
                ),
                None => (
                    match sas_read::encoding_named(bytes) {
                        Some("utf-8") | None => "UTF-8".to_owned(),
                        Some(other) => other.to_owned(),
                    },
                    "the file names this encoding and holds bytes that are not of it. Name the encoding it was written in, as in `encoding: \"windows-1252\"`",
                ),
            };
            Diagnostic::error(
                "Z0608",
                format!("{} in `{path}` cannot be decoded as {encoding}", part(at)),
            )
            .primary(place.span, "bytes the encoding does not have")
            .help(help)
        }
        SasError::Encoding(name) => Diagnostic::error(
            "Z0608",
            format!("`{path}` says its text is in the encoding {name}, which `import` cannot decode"),
        )
        .primary(place.span, "an encoding that is not on the WHATWG list")
        .help(format!("{NAME_IT}. A file SAS wrote in a UTF-8 session holds UTF-8, and is read without it")),
        SasError::UnknownEncoding(code) => Diagnostic::error(
            "Z0608",
            format!("`{path}` gives the encoding of its text by a number `import` does not know, {code}"),
        )
        .primary(place.span, "an encoding that is not known")
        .help(NAME_IT),
        SasError::RepeatedName(name) => Diagnostic::error(
            "Z0605",
            format!("`{path}` has two variables called `{name}`"),
        )
        .primary(place.span, "column names must be distinct")
        .help("rename one of them in the program that made the file"),
        // No table is asked for by its name here, so none is missed.
        SasError::NoTable { wanted, .. } => damaged(
            "SAS",
            &format!("the file holds no table called {wanted}"),
            place,
        ),
        SasError::Cut(what) => damaged("SAS", &cut(what), place),
        SasError::Damaged(detail) => damaged("SAS", detail, place),
    };
    Box::new(d.in_file(place.file))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_names_the_part_of_the_file_it_could_not_read() {
        use sas_read::Place;
        assert_eq!(part(&Place::TableName), "the name of the table");
        assert_eq!(part(&Place::TableLabel), "the label of the table");
        assert_eq!(part(&Place::Name(0)), "the name of variable 1");
        assert_eq!(part(&Place::Name(11)), "the name of variable 12");
        assert_eq!(part(&Place::Label("wage".into())), "the label of `wage`");
        assert_eq!(
            part(&Place::Format("day".into())),
            "the name of the format of `day`"
        );
        assert_eq!(
            part(&Place::Value {
                column: "name".into(),
                row: 0
            }),
            "row 1 of `name`"
        );
    }

    fn said(met: Vec<Met>) -> Vec<String> {
        let names: Vec<String> = (0..met.len())
            .map(|at| char::from(b'a' + at as u8).to_string())
            .collect();
        let said = Said {
            label: String::new(),
            met,
            transport: None,
        };
        notes(&said, &names, None)
            .into_iter()
            .map(|note| note.message)
            .collect()
    }

    #[test]
    fn a_note_names_six_variables_and_counts_the_rest() {
        let special = |n: usize| Met {
            special: n,
            ..Met::default()
        };
        assert_eq!(
            said(vec![special(1); 6]),
            [
                "6 values of a, b, c, d, e and f are among the special missing values of SAS, `._` and `.A` to `.Z`, and are read as NA. Those each variable holds are kept in its `missing_codes`"
            ]
        );
        assert_eq!(
            said(vec![special(2); 7]),
            [
                "14 values of a, b, c, d, e, f and 1 more are among the special missing values of SAS, `._` and `.A` to `.Z`, and are read as NA. Those each variable holds are kept in its `missing_codes`"
            ]
        );
        // A variable that met none is not named.
        let mut mixed = vec![special(1); 9];
        mixed[1] = Met::default();
        assert_eq!(
            said(mixed),
            [
                "8 values of a, c, d, e, f, g and 2 more are among the special missing values of SAS, `._` and `.A` to `.Z`, and are read as NA. Those each variable holds are kept in its `missing_codes`"
            ]
        );
    }

    #[test]
    fn a_note_of_one_value_is_written_for_one() {
        let one = Met {
            special: 1,
            beyond: 1,
            not_whole: 1,
            week_as_day: true,
        };
        assert_eq!(
            said(vec![one, Met::default()]),
            [
                "1 value of a is among the special missing values of SAS, `._` and `.A` to `.Z`, and is read as NA. Those each variable holds are kept in its `missing_codes`",
                "1 value of a is beyond what a Date, a DateTime, a Duration or a Period holds, and is read as NA",
                "1 value of a holds more than the format shows, a time of day or a day within the month, and is read as the day or the period it lies in",
                "a is shown by SAS as a week of a year, by a format such as `WEEKU`. Zeff has no period of weeks, and each value is read as the day it holds",
            ]
        );
        let two = Met {
            special: 0,
            beyond: 0,
            not_whole: 2,
            week_as_day: true,
        };
        assert_eq!(
            said(vec![two.clone(), two]),
            [
                "4 values of a and b hold more than the format shows, a time of day or a day within the month, and are read as the day or the period they lie in",
                "a and b are shown by SAS as a week of a year, by a format such as `WEEKU`. Zeff has no period of weeks, and each value is read as the day it holds",
            ]
        );
    }

    #[test]
    fn a_file_cut_short_is_said_to_end_where_it_does() {
        assert_eq!(cut("header"), "the file ends inside its header");
        assert_eq!(
            cut("pages"),
            "the file ends before the last of the pages its header counts"
        );
        assert_eq!(
            cut("table"),
            "the file ends inside the records that begin a table"
        );
        assert_eq!(
            cut("columns"),
            "the file ends inside the descriptions of its columns"
        );
        assert_eq!(
            cut("labels"),
            "the file ends inside the list of its long labels"
        );
        assert_eq!(
            cut("rows"),
            "the file ends inside a row, or holds more after its last row"
        );
        assert_eq!(cut("a part"), "the file ends inside a part");
    }

    #[test]
    fn every_encoding_a_data_file_names_has_a_decoder_or_is_refused_by_name() {
        // The names the kernel gives the encodings a data file names by a number, and
        // whether a decoder is known by each. The pages of DOS and three of the Macintosh
        // have none.
        let without = [
            "cp437",
            "cp850",
            "cp852",
            "cp857",
            "cp858",
            "cp862",
            "cp737",
            "cp775",
            "cp860",
            "cp863",
            "x-mac-greek",
            "x-mac-icelandic",
        ];
        let mut with = 0;
        for code in 0..=255u8 {
            let Some(name) = sas_read::encoding_of(code) else {
                continue;
            };
            match of_name(name) {
                Some(_) => with += 1,
                None => assert!(without.contains(&name), "{code}: {name}"),
            }
        }
        assert!(with >= 25, "{with}");
    }
}
