//! SPSS files in `import` (Language Reference, sections 4.3 and 6.1; release 0.12.0, steps 8b
//! and 8c; zeff_open_decisions.md, #485): the system files, `.sav` and `.zsav`, and the
//! portable files, `.por`.
//!
//! The kernel reads the file (`zeff_columns::sav_read`, and `zeff_columns::por_read` for a
//! portable file), each variable by its width, its print format and its measurement level,
//! and says what it met on the way: values the dictionary declares missing, dates beyond what
//! a Date holds, variables with value labels that stay their codes. This module is the
//! reader's place behind the interface of `reader.rs`: the cleaning options `encoding:` and
//! `names:`, the decoder of a file that names an encoding other than UTF-8 and Windows-1252,
//! the one note of the import, the further notes and the refusals.
//!
//! A portable file is known by its mark, whatever its name. It names no encoding: its text
//! is read as Windows-1252, or in the encoding the call names, and a file from a machine
//! with another character set is read through the table of characters it carries.

use crate::arrow::damaged;
use crate::csv::{listed, name_columns, shown};
use crate::reader::{FileRead, FileSchema, Format, Kind, OptionSpec, Place, ReadOptions, Reader};
use crate::reader::{Sniff, format, kind_of_bytes};
use encoding_rs::Encoding;
use zeff_columns::dta_read::Decode;
use zeff_columns::por_read;
use zeff_columns::sav_read::{self, Facts, KeptAsCodes, Met, SavError};
use zeff_columns::{ColumnType, MetadataKey, Opaque, Table};
use zeff_diagnostics::{Diagnostic, count};

/// The reader of SPSS files: system files and portable files.
pub struct SpssFile;

/// Of the cleaning options, an SPSS file takes `encoding:`, for a file that names no encoding
/// or the wrong one, and `names:`. Its values have their types and their missing values, so
/// the options that read text have nothing to act on.
const CLEANING: &[&str] = &["encoding", "names"];

impl Reader for SpssFile {
    fn format(&self) -> &'static Format {
        format("sav").expect("SPSS is a format of the table")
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
        let how = decoder(bytes, options).map_err(|e| refusal(&e, bytes, options, place))?;
        let columns = with_decoder(how.encoding, |decode| {
            if por_read::begins(bytes) {
                por_read::schema(bytes, decode)
            } else {
                sav_read::schema(bytes, decode)
            }
        })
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
        let how = decoder(bytes, options).map_err(|e| refusal(&e, bytes, options, place))?;
        let sav_read::Read { table, facts } = with_decoder(how.encoding, |decode| {
            if por_read::begins(bytes) {
                por_read::read(bytes, decode)
            } else {
                sav_read::read(bytes, decode)
            }
        })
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
        // The weight is named as the frame names the variable.
        let weight = facts.weight.as_ref().and_then(|weight| {
            originals
                .iter()
                .position(|name| name == weight)
                .map(|at| names[at].clone())
        });
        messages.extend(notes(&facts, &names, weight.as_deref(), how.named));
        Ok(FileRead {
            note: note(&facts, place.path, &table),
            table,
            messages,
            engine: None,
        })
    }
}

// ----- the encoding -----

/// How the text of a file is decoded.
struct Decoder {
    /// The encoding the kernel is given a decoder of; `None` where it reads the text itself,
    /// as UTF-8 or as Windows-1252.
    encoding: Option<&'static Encoding>,
    /// The name the file gives its encoding, where that name chose the decoder.
    named: Option<String>,
}

/// The encoding of a code page of Windows, by its number, among those `encoding_rs` decodes.
fn of_code_page(page: u32) -> Option<&'static Encoding> {
    let label = match page {
        866 => "ibm866",
        874 => "windows-874",
        932 => "shift_jis",
        936 => "gbk",
        949 | 51_949 => "euc-kr",
        950 => "big5",
        1250 => "windows-1250",
        1251 => "windows-1251",
        1253 => "windows-1253",
        1254 => "windows-1254",
        1255 => "windows-1255",
        1256 => "windows-1256",
        1257 => "windows-1257",
        1258 => "windows-1258",
        10_000 => "macintosh",
        10_007 => "x-mac-cyrillic",
        20_866 => "koi8-r",
        21_866 => "koi8-u",
        20_932 | 51_932 => "euc-jp",
        28_592 => "iso-8859-2",
        28_593 => "iso-8859-3",
        28_594 => "iso-8859-4",
        28_595 => "iso-8859-5",
        28_596 => "iso-8859-6",
        28_597 => "iso-8859-7",
        28_598 => "iso-8859-8",
        28_599 => "iso-8859-9",
        28_603 => "iso-8859-13",
        28_605 => "iso-8859-15",
        50_220 => "iso-2022-jp",
        54_936 => "gb18030",
        _ => return None,
    };
    Encoding::for_label(label.as_bytes())
}

/// The encoding of the name a file gives: a name of the WHATWG list, or `cp` and the number
/// of a code page.
pub(crate) fn of_name(name: &str) -> Option<&'static Encoding> {
    let lower = name.trim().to_ascii_lowercase();
    if let Some(page) = lower
        .strip_prefix("cp")
        .and_then(|digits| digits.parse::<u32>().ok())
        && let Some(encoding) = of_code_page(page)
    {
        return Some(encoding);
    }
    Encoding::for_label(lower.as_bytes())
}

/// The decoder of a file: that of `encoding:` where the call has it; or that of the encoding
/// the file names, where it is not one the kernel reads by itself; or none. A portable file
/// names none.
fn decoder(bytes: &[u8], options: &ReadOptions) -> Result<Decoder, SavError> {
    if let Some(encoding) = options.text.encoding {
        return Ok(Decoder {
            encoding: Some(encoding),
            named: None,
        });
    }
    if por_read::begins(bytes) {
        return Ok(Decoder {
            encoding: None,
            named: None,
        });
    }
    match sav_read::encoding(bytes)? {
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

/// Run a reading with the decoder of an encoding, or with none.
pub(crate) fn with_decoder<T>(
    encoding: Option<&'static Encoding>,
    run: impl FnOnce(Option<Decode<'_>>) -> T,
) -> T {
    match encoding {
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

// ----- the notes -----

/// `1 value`, `3 values`.
pub(crate) fn values(n: usize) -> String {
    format!(
        "{} {}",
        count(n as u64),
        if n == 1 { "value" } else { "values" }
    )
}

/// `1 variable`, `3 variables`.
pub(crate) fn variables(n: usize) -> String {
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
    ] {
        if n > 0 {
            carried.push(format!("{what} {}", variables(n)));
        }
    }
    match of_type(|ty| ty == ColumnType::Category) {
        0 => {}
        1 => carried.push("1 category".to_string()),
        n => carried.push(format!("{} categories", count(n as u64))),
    }
    for (n, what) in [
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
    let labelled = if facts.label.is_empty() {
        String::new()
    } else {
        format!(". Its data are labelled \"{}\"", facts.label)
    };
    format!(
        "{path} read as SPSS: {} {} × {}. The file carries {}{labelled}",
        count(table.rows() as u64),
        if table.rows() == 1 { "row" } else { "rows" },
        variables(table.n_cols()),
        if carried.is_empty() {
            "no labels, value labels, missing codes, categories or dates".to_string()
        } else {
            listed(&carried)
        }
    )
}

/// What the reading met, a note for each kind.
fn notes(
    facts: &Facts,
    names: &[String],
    weight: Option<&str>,
    named: Option<String>,
) -> Vec<Diagnostic> {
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
    let named_by = |of: fn(&Met) -> bool| -> Vec<String> {
        each.clone()
            .filter(|(m, _)| of(m))
            .map(|(_, name)| shown(name))
            .collect()
    };

    if let Some(name) = named {
        notes.push(Diagnostic::plain_note(format!(
            "the file says its text is in the encoding {name}, and it is read so"
        )));
    }
    let (n, columns) = total(|m| m.declared_missing);
    if n > 0 {
        notes.push(Diagnostic::plain_note(format!(
            "{} of {} {} declared missing by the file, and {} read as NA. What each variable declares is kept in its `missing_codes`",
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
    let weeks = named_by(|m| m.week_as_day);
    if !weeks.is_empty() {
        notes.push(Diagnostic::plain_note(format!(
            "{} {} shown by SPSS as a week of a year, by the format `WKYR`. Zeff has no period of weeks, and each value is read as the day it holds",
            some(&weeks),
            are(weeks.len())
        )));
    }
    for (why, of_one, of_several) in [
        (
            KeptAsCodes::Unlabelled,
            "some value of it has no label",
            "some value of each has no label",
        ),
        (
            KeptAsCodes::RepeatedLabel,
            "two of its codes have one label",
            "two codes of each have one label",
        ),
    ] {
        let kept: Vec<String> = each
            .clone()
            .filter(|(m, _)| m.kept_as_codes == Some(why))
            .map(|(_, name)| shown(name))
            .collect();
        match kept.as_slice() {
            [] => {}
            [one] => notes.push(Diagnostic::plain_note(format!(
                "{one} is nominal or ordinal in the file and is read as its codes with its value labels and not as a category, since {of_one}"
            ))),
            several => notes.push(Diagnostic::plain_note(format!(
                "{} are nominal or ordinal in the file and are read as their codes with their value labels and not as categories, since {of_several}",
                some(several)
            ))),
        }
    }
    let dropped = named_by(|m| m.labels_dropped);
    if !dropped.is_empty() {
        notes.push(Diagnostic::plain_note(format!(
            "the value labels of {} are not kept, as dates, times, spans of time and periods hold none",
            some(&dropped)
        )));
    }
    if let Some(weight) = weight {
        notes.push(Diagnostic::plain_note(format!(
            "the file names {} as the variable its cases are weighted by. Nothing is weighted here until a function is given it, as in `weights: {weight}`",
            shown(weight)
        )));
    }
    if facts.documents > 0 {
        notes.push(Diagnostic::plain_note(format!(
            "the file holds {} {} of documents, the notes SPSS keeps with a file. {} not read",
            count(facts.documents as u64),
            if facts.documents == 1 {
                "line"
            } else {
                "lines"
            },
            if facts.documents == 1 {
                "It is"
            } else {
                "They are"
            }
        )));
    }
    notes
}

// ----- the refusals -----

/// The part of a file as a message names it.
fn part(place: &sav_read::Place) -> String {
    match place {
        sav_read::Place::FileLabel => "the label of the file".to_owned(),
        sav_read::Place::Name(at) => format!("the name of variable {}", count(*at as u64 + 1)),
        sav_read::Place::Label(column) => format!("the label of `{column}`"),
        sav_read::Place::ValueLabel(column) => format!("a value label of `{column}`"),
        sav_read::Place::MissingCode(column) => {
            format!("a value `{column}` declares missing")
        }
        sav_read::Place::Value { column, row } => {
            format!("row {} of `{column}`", count(*row as u64 + 1))
        }
    }
}

/// The refusal of a file the kernel could not read as an SPSS file.
fn refusal(
    error: &SavError,
    bytes: &[u8],
    options: &ReadOptions,
    place: &Place<'_>,
) -> Box<Diagnostic> {
    let path = place.path;
    let d = match error {
        SavError::NotSpss if bytes.is_empty() => {
            Diagnostic::error("Z0612", format!("`{path}` is an empty file"))
                .primary(place.span, "a file of no bytes")
                .help("write the file again from the program that made it")
        }
        SavError::NotSpss => Diagnostic::error("Z0612", format!("`{path}` is not an SPSS file"))
            .primary(
                place.span,
                "it begins neither as an SPSS system file nor as a portable file does",
            )
            .help("a file of delimited text is read with `format: \"csv\"`, whatever its name. An SPSS system file, `.sav` or `.zsav`, is written by SPSS, by PSPP, or by R's `haven::write_sav`, and a portable file, `.por`, by SPSS or by PSPP"),
        SavError::Unread(kind) => Diagnostic::error(
            "Z0612",
            format!("`{path}` is an SPSS file {kind}, which `import` does not read"),
        )
        .primary(place.span, "an SPSS file of a kind that is not read")
        .help("write the file again from the program that made it, as a system file of today or as delimited text, and import that"),
        SavError::Text(at) if por_read::through_its_table(bytes) => {
            Diagnostic::error(
                "Z0608",
                format!(
                    "{} in `{path}` holds a byte that is no character of the file's own table of characters",
                    part(at)
                ),
            )
            .primary(place.span, "a byte the file's table of characters does not have")
            .help("a portable file begins with a table of the characters it is written in, and this one is not written as ASCII is, so its text is read through the table. Write the file again from the program that made it, as a system file, `.sav`, and import that")
        }
        SavError::Text(at) => {
            let (encoding, help) = match (options.text.encoding, sav_read::encoding(bytes)) {
                (Some(encoding), _) => (
                    encoding.name().to_owned(),
                    "name the encoding the file was written in. Without `encoding:` an SPSS file is read in the encoding it names, and as Windows-1252 where it names none",
                ),
                (None, Ok(Some(name))) => (
                    name,
                    "the file names this encoding and holds bytes that are not of it. Name the encoding it was written in, as in `encoding: \"windows-1252\"`",
                ),
                (None, _) => (
                    "UTF-8".to_owned(),
                    "the file says its text is UTF-8 and holds bytes that are not. Name the encoding they are in, as in `encoding: \"windows-1252\"`",
                ),
            };
            Diagnostic::error(
                "Z0608",
                format!("{} in `{path}` cannot be decoded as {encoding}", part(at)),
            )
            .primary(place.span, "bytes the encoding does not have")
            .help(help)
        }
        SavError::Encoding(name) => Diagnostic::error(
            "Z0608",
            format!("`{path}` says its text is in the encoding {name}, which `import` cannot decode"),
        )
        .primary(place.span, "an encoding that is not on the WHATWG list")
        .help("name the encoding with `encoding:`, by a name of the WHATWG list such as `windows-1250` or `shift_jis`. A file saved from SPSS in Unicode mode holds UTF-8, and is read without it"),
        SavError::RepeatedName(name) => Diagnostic::error(
            "Z0605",
            format!("`{path}` has two variables called `{name}`"),
        )
        .primary(place.span, "column names must be distinct")
        .help("rename one of them in the program that made the file"),
        SavError::Cut(what) => damaged("SPSS", &format!("the file ends inside {what}"), place),
        SavError::Damaged(detail) => damaged("SPSS", detail, place),
    };
    Box::new(d.in_file(place.file))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_names_the_part_of_the_file_it_could_not_read() {
        use sav_read::Place;
        assert_eq!(part(&Place::FileLabel), "the label of the file");
        assert_eq!(part(&Place::Name(0)), "the name of variable 1");
        assert_eq!(part(&Place::Name(11)), "the name of variable 12");
        assert_eq!(part(&Place::Label("wage".into())), "the label of `wage`");
        assert_eq!(
            part(&Place::ValueLabel("sex".into())),
            "a value label of `sex`"
        );
        assert_eq!(
            part(&Place::MissingCode("town".into())),
            "a value `town` declares missing"
        );
        assert_eq!(
            part(&Place::Value {
                column: "name".into(),
                row: 0
            }),
            "row 1 of `name`"
        );
    }

    #[test]
    fn a_file_names_its_encoding_by_a_name_or_by_a_code_page() {
        let name = |label: &str| of_name(label).map(Encoding::name);
        // Names as SPSS and other programs write them, in any case.
        assert_eq!(name("windows-1251"), Some("windows-1251"));
        assert_eq!(name("WINDOWS-1250"), Some("windows-1250"));
        assert_eq!(name("ISO-8859-2"), Some("ISO-8859-2"));
        assert_eq!(name("Shift_JIS"), Some("Shift_JIS"));
        assert_eq!(name(" GBK "), Some("GBK"));
        assert_eq!(name("Big5"), Some("Big5"));
        assert_eq!(name("EUC-KR"), Some("EUC-KR"));
        assert_eq!(name("macintosh"), Some("macintosh"));
        // A code page, as the kernel names one the header gives by its number, and as a
        // file may name one itself.
        assert_eq!(name("cp1251"), Some("windows-1251"));
        assert_eq!(name("CP1250"), Some("windows-1250"));
        assert_eq!(name("CP20866"), Some("KOI8-R"));
        assert_eq!(name(" Cp10007 "), Some("x-mac-cyrillic"));
        assert_eq!(name("cp932"), Some("Shift_JIS"));
        assert_eq!(name("cp936"), Some("GBK"));
        assert_eq!(name("cp949"), Some("EUC-KR"));
        assert_eq!(name("cp950"), Some("Big5"));
        assert_eq!(name("cp866"), Some("IBM866"));
        assert_eq!(name("cp874"), Some("windows-874"));
        assert_eq!(name("cp10000"), Some("macintosh"));
        assert_eq!(name("cp20866"), Some("KOI8-R"));
        assert_eq!(name("cp28592"), Some("ISO-8859-2"));
        assert_eq!(name("cp28605"), Some("ISO-8859-15"));
        assert_eq!(name("cp54936"), Some("gb18030"));
        // Every page of the table, by the encoding Windows gives the number, and no other.
        let pages = [
            (866, encoding_rs::IBM866),
            (874, encoding_rs::WINDOWS_874),
            (932, encoding_rs::SHIFT_JIS),
            (936, encoding_rs::GBK),
            (949, encoding_rs::EUC_KR),
            (950, encoding_rs::BIG5),
            (1250, encoding_rs::WINDOWS_1250),
            (1251, encoding_rs::WINDOWS_1251),
            (1253, encoding_rs::WINDOWS_1253),
            (1254, encoding_rs::WINDOWS_1254),
            (1255, encoding_rs::WINDOWS_1255),
            (1256, encoding_rs::WINDOWS_1256),
            (1257, encoding_rs::WINDOWS_1257),
            (1258, encoding_rs::WINDOWS_1258),
            (10_000, encoding_rs::MACINTOSH),
            (10_007, encoding_rs::X_MAC_CYRILLIC),
            (20_866, encoding_rs::KOI8_R),
            (20_932, encoding_rs::EUC_JP),
            (21_866, encoding_rs::KOI8_U),
            (28_592, encoding_rs::ISO_8859_2),
            (28_593, encoding_rs::ISO_8859_3),
            (28_594, encoding_rs::ISO_8859_4),
            (28_595, encoding_rs::ISO_8859_5),
            (28_596, encoding_rs::ISO_8859_6),
            (28_597, encoding_rs::ISO_8859_7),
            (28_598, encoding_rs::ISO_8859_8),
            // The WHATWG list reads ISO 8859-9 as Windows-1254, which holds all of it.
            (28_599, encoding_rs::WINDOWS_1254),
            (28_603, encoding_rs::ISO_8859_13),
            (28_605, encoding_rs::ISO_8859_15),
            (50_220, encoding_rs::ISO_2022_JP),
            (51_932, encoding_rs::EUC_JP),
            (51_949, encoding_rs::EUC_KR),
            (54_936, encoding_rs::GB18030),
        ];
        let mut found = 0;
        for page in 0..70_000 {
            let expected = pages.iter().find(|(p, _)| *p == page).map(|(_, e)| *e);
            assert_eq!(of_code_page(page), expected, "{page}");
            assert_eq!(
                of_name(&format!("cp{page}")),
                expected.or_else(|| Encoding::for_label(format!("cp{page}").as_bytes())),
                "{page}"
            );
            found += usize::from(expected.is_some());
        }
        assert_eq!(found, pages.len());
        // The pages of DOS and of mainframes have no decoder.
        for label in [
            "cp437", "cp850", "IBM850", "cp37", "cp1047", "cp0", "cp", "nothing",
        ] {
            assert_eq!(name(label), None, "{label}");
        }
    }
}
