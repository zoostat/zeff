//! Stata files read by `import` (release 0.11.0, step 22b; Language Reference, section 6.1;
//! zeff_open_decisions.md, #412; testing handbook, section 1.1, "Storage round trips").
//!
//! Four sets of files are read here, and each reading is held to a description made without
//! the engine. No Stata wrote or read any of them.
//!
//! 1. The files `tests/reference/dta_build.py` lays out byte by byte in each of the thirteen
//!    versions, 102 to 119, with either order of bytes. `dta/built.json` says what a reader
//!    must find, each value written out beside the stored one.
//! 2. The same files as R reads them, with `haven` (versions from 104) and with `foreign`
//!    (versions 105 to 115), in `r/dta_read.json`.
//! 3. The files `haven` wrote in each of the six versions it writes and `foreign` in each of
//!    its four, as each of the two reads them, in the same description.
//! 4. The files `save` wrote at step 22, as `haven` reads them, in `r/dta_save.json`.
//!
//! Where a reader of R departs from the format, the place is named in [`departs`] with the
//! reason, and the test holds R to the departure, so that a later version of R that mends it
//! is seen here.
//!
//! The last tests are of files that are not whole: one cut short at any byte, or with any one
//! byte changed, is refused or read, and never stops the engine.

use serde_json::Value as Json;
use zeff_columns::{ColumnType, Frequency, MetadataKey, Opaque, Table, Value as Cell};
use zeff_data::reader::{FileRead, Place, ReadOptions, Reader};
use zeff_data::stata_read::StataFile;
use zeff_diagnostics::Span;
use zeff_testkit::{root, run_with};

fn json(path: &str) -> Json {
    let path = root().join("tests/reference").join(path);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

fn bytes(path: &str) -> Vec<u8> {
    let path = root().join("tests/reference").join(path);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn options(encoding: Option<&str>) -> ReadOptions {
    let mut options = ReadOptions::default();
    options.text.encoding =
        encoding.map(|label| encoding_rs::Encoding::for_label(label.as_bytes()).unwrap());
    options
}

fn try_read(bytes: &[u8], encoding: Option<&str>) -> Result<FileRead, String> {
    let place = Place {
        path: "data/file.dta",
        span: Span { start: 0, end: 0 },
        file: "main.zeff",
    };
    StataFile
        .read(bytes, &options(encoding), &place)
        .map_err(|e| e.message.clone())
}

fn read(bytes: &[u8], encoding: Option<&str>) -> FileRead {
    try_read(bytes, encoding).unwrap_or_else(|e| panic!("{e}"))
}

/// A control character as the R scripts write it, `<07>`.
fn visible(text: &str) -> String {
    text.chars()
        .map(|c| {
            if (c as u32) < 32 && c != '\n' {
                format!("<{:02X}>", c as u32)
            } else {
                c.to_string()
            }
        })
        .collect()
}

/// A value as the descriptions hold one. A number is held by its bits, so that `-0` is `-0`.
#[derive(Debug, PartialEq, Clone)]
enum Held {
    Missing,
    Number(u64),
    Text(String),
    Days(i64),
    Millis(i64),
    /// A period, counted from 1970.
    Count(i64),
}

fn held(table: &Table, column: &str, row: usize) -> Held {
    let data = table.column(column).unwrap();
    if let ColumnType::Opaque(Opaque::Period(_)) = data.ty() {
        return match data.as_periods().unwrap().nth(row).unwrap() {
            Some(count) => Held::Count(count),
            None => Held::Missing,
        };
    }
    match data.get(row).unwrap() {
        Cell::Na => Held::Missing,
        Cell::Int(i) => Held::Number((i as f64).to_bits()),
        Cell::Float(x) => Held::Number(x.to_bits()),
        Cell::Str(text) => Held::Text(text.to_owned()),
        Cell::Date(d) => Held::Days(i64::from(d)),
        Cell::DateTime(t) => {
            assert_eq!(
                t.rem_euclid(1000),
                0,
                "{column}: a time finer than a millisecond"
            );
            Held::Millis(t.div_euclid(1000))
        }
        other => panic!("{column}: {other:?} is no value of a Stata file"),
    }
}

/// The type of a column as `built.json` names it.
fn type_name(table: &Table, column: &str) -> String {
    match table.column(column).unwrap().ty() {
        ColumnType::Opaque(Opaque::Period(frequency)) => format!(
            "Period:{}",
            match frequency {
                Frequency::Year => "year",
                Frequency::Quarter => "quarter",
                Frequency::Month => "month",
                other => panic!("{column}: no period by {other:?} is read"),
            }
        ),
        other => other.name().to_owned(),
    }
}

fn entry<'a>(table: &'a Table, column: &str, key: MetadataKey) -> &'a str {
    table
        .column(column)
        .unwrap()
        .metadata()
        .get(key)
        .unwrap_or("")
}

fn value_labels(table: &Table, column: &str) -> Vec<(String, String)> {
    table
        .column(column)
        .unwrap()
        .metadata()
        .value_labels()
        .unwrap_or_default()
}

/// The letters of the missing values a column met, as its `missing_codes` keeps them.
fn missing_codes(table: &Table, column: &str) -> Vec<String> {
    match entry(table, column, MetadataKey::MissingCodes) {
        "" => Vec::new(),
        codes => serde_json::from_str(codes).unwrap(),
    }
}

fn strings(list: &Json) -> Vec<String> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_owned())
        .collect()
}

fn pairs(list: &Json) -> Vec<(String, String)> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|pair| {
            (
                pair["code"].as_str().unwrap().to_owned(),
                pair["label"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn names_of(list: &Json) -> Vec<String> {
    strings(list)
}

#[test]
fn a_file_of_each_version_is_read_as_it_was_built() {
    let built = json("dta/built.json");
    let files = built["files"].as_object().unwrap();
    assert_eq!(files.len(), 18);
    let mut versions = Vec::new();
    for (file, described) in files {
        let content = bytes(&format!("dta/{file}"));
        let FileRead {
            table,
            note,
            messages,
            ..
        } = read(&content, None);
        let version = described["version"].as_u64().unwrap();
        versions.push(version as u16);
        let names = names_of(&described["names"]);
        assert_eq!(table.names(), names, "{file}");
        assert_eq!(
            table.rows() as u64,
            described["rows"].as_u64().unwrap(),
            "{file}"
        );
        assert!(
            note.starts_with(&format!(
                "data/file.dta read as Stata, version {version}: 6 rows × {} variables. The file carries ",
                names.len()
            )),
            "{file}: {note}"
        );
        assert!(
            note.ends_with(". Its data are labelled \"Built by hand\""),
            "{file}: {note}"
        );
        let said = |part: &str| messages.iter().any(|m| m.message.contains(part));
        assert_eq!(
            said("1 characteristic"),
            described["characteristics"].as_u64() == Some(1),
            "{file}"
        );
        assert_eq!(
            said("refers to its long texts as version 118 does"),
            described["long_text_as_118"].as_bool() == Some(true),
            "{file}"
        );
        assert!(
            said("h names value labels that the file does not hold"),
            "{file}"
        );

        let mut compared = 0;
        for column in &names {
            let expected = &described["variables"][column];
            let at = format!("{file}, {column}");
            let ty = expected["type"].as_str().unwrap();
            assert_eq!(type_name(&table, column), ty, "{at}");
            assert_eq!(
                entry(&table, column, MetadataKey::Format),
                expected["format"].as_str().unwrap(),
                "{at}"
            );
            assert_eq!(
                entry(&table, column, MetadataKey::Label),
                expected["label"].as_str().unwrap(),
                "{at}"
            );
            assert_eq!(
                value_labels(&table, column),
                pairs(&expected["labels"]),
                "{at}"
            );
            assert_eq!(
                missing_codes(&table, column),
                strings(&expected["missing_codes"]),
                "{at}"
            );
            let values = expected["values"].as_array().unwrap();
            assert_eq!(values.len(), table.rows(), "{at}");
            for (row, value) in values.iter().enumerate() {
                let wanted = match value.as_str() {
                    None => Held::Missing,
                    Some(text) => match ty {
                        "Int" | "Float" => Held::Number(text.parse::<f64>().unwrap().to_bits()),
                        "Str" => Held::Text(text.to_owned()),
                        "Date" => Held::Days(text.parse().unwrap()),
                        "DateTime" => Held::Millis(text.parse().unwrap()),
                        _ => Held::Count(text.parse().unwrap()),
                    },
                };
                assert_eq!(held(&table, column, row), wanted, "{at}, row {}", row + 1);
            }
            compared += values.len() + 5;
        }

        // The columns without the data are those of the reading.
        let place = Place {
            path: "data/file.dta",
            span: Span { start: 0, end: 0 },
            file: "main.zeff",
        };
        let schema = StataFile.schema(&content, &options(None), &place).unwrap();
        let read_as: Vec<(String, ColumnType)> = table
            .columns()
            .map(|(name, column)| (name.to_owned(), column.ty()))
            .collect();
        assert_eq!(schema.columns, read_as, "{file}");

        zeff_validation::check("import", "dta/built.json", file).agreed(
            "a Stata file laid out byte by byte from the descriptions of its version: each number bit for bit, text, dates to the day, times to the millisecond, periods, display formats, labels of variables and of values, and the letters of the missing values",
            compared,
        );
    }
    versions.sort_unstable();
    versions.dedup();
    assert_eq!(versions, zeff_columns::dta_read::VERSIONS);
}

/// Where a reader of R gives something other than the file holds, by the file, the reader and
/// the variable, with the reason. Each is held in [`compare`] to what R gives instead.
#[derive(Debug, PartialEq, Clone, Copy)]
enum Departure {
    /// `haven` 2.5.5 reads the sets of value labels of the versions up to 108 by the layout of
    /// the later ones, and finds none. `foreign`, which wrote such a file itself, finds them
    /// from version 108, and none in version 105.
    NoValueLabels,
    /// `foreign` gives the label of `.a` under the number that stands for it in the file.
    LabelOfLetterAsNumber,
    /// `haven` reads a time counted with leap seconds (`%tC`) as one counted without them, so
    /// each of its times is late by the leap seconds before it, 27 at most.
    LeapSecondsKept,
    /// `haven` 2.5.5 splits the reference to a long text in version 119 as version 118 does,
    /// and reads each long text of a file laid out as Stata describes as empty.
    LongTextEmpty,
}

fn departs(file: &str, version: u64, reader: &str, column: &str, format: &str) -> Vec<Departure> {
    let mut out = Vec::new();
    let labelled = column == "g";
    if labelled
        && ((reader == "haven" && version <= 108) || (reader == "foreign" && version <= 105))
    {
        out.push(Departure::NoValueLabels);
    }
    if reader == "foreign" && version >= 113 {
        out.push(Departure::LabelOfLetterAsNumber);
    }
    if reader == "haven" && format == "%tC" {
        out.push(Departure::LeapSecondsKept);
    }
    if reader == "haven" && file == "built_119.dta" && column == "ltext" {
        out.push(Departure::LongTextEmpty);
    }
    out
}

/// Hold a table to what a reader of R read from the same file. The count of comparisons made.
fn compare(file: &str, version: u64, reader: &str, table: &Table, described: &Json) -> usize {
    let names = names_of(&described["names"]);
    assert_eq!(table.names(), names, "{file}, {reader}");
    assert_eq!(
        table.rows() as u64,
        described["rows"].as_u64().unwrap(),
        "{file}, {reader}"
    );
    let mut compared = 0;
    for column in &names {
        let r = &described["variables"][column];
        let at = format!("{file}, {reader}, {column}");
        let format = entry(table, column, MetadataKey::Format);
        let departures = departs(file, version, reader, column, format);
        assert_eq!(format, r["format"].as_str().unwrap(), "{at}");
        assert_eq!(
            entry(table, column, MetadataKey::Label),
            r["label"].as_str().unwrap(),
            "{at}"
        );

        let labels = value_labels(table, column);
        let r_labels = pairs(&r["labels"]);
        if departures.contains(&Departure::NoValueLabels) {
            assert!(r_labels.is_empty() && !labels.is_empty(), "{at}");
        } else if departures.contains(&Departure::LabelOfLetterAsNumber) {
            let lettered: Vec<(String, String)> = r_labels
                .into_iter()
                .map(|(code, label)| match code.as_str() {
                    "2147483622" => (".a".to_owned(), label),
                    _ => (code, label),
                })
                .collect();
            assert_eq!(labels, lettered, "{at}");
        } else {
            assert_eq!(labels, r_labels, "{at}");
        }

        let class = r["class"].as_str().unwrap();
        let values = r["values"].as_array().unwrap();
        assert_eq!(values.len(), table.rows(), "{at}");
        for (row, value) in values.iter().enumerate() {
            let at = format!("{at}, row {}", row + 1);
            let read = held(table, column, row);
            let Some(text) = value.as_str() else {
                assert_eq!(read, Held::Missing, "{at}");
                continue;
            };
            let number = || text.parse::<f64>().unwrap();
            match read {
                Held::Missing => panic!("{at}: R reads {text}"),
                Held::Number(bits) => assert_eq!(bits, number().to_bits(), "{at}"),
                // `haven` takes the blanks off the end of a text of fixed width, which the
                // file holds, and `foreign` leaves them.
                Held::Text(read) if departures.contains(&Departure::LongTextEmpty) => {
                    assert!(text.is_empty(), "{at}");
                    assert_eq!(read.is_empty(), row == 1, "{at}");
                }
                Held::Text(read) => {
                    let read = visible(&read);
                    assert!(
                        read == text || (reader == "haven" && read.trim_end_matches(' ') == text),
                        "{at}: {read:?} and {text:?}"
                    );
                }
                // `haven` gives a Date, and `foreign` the days from 1960 the file holds.
                Held::Days(days) if class == "Date" => assert_eq!(days as f64, number(), "{at}"),
                Held::Days(days) => assert_eq!((days + 3_653) as f64, number(), "{at}"),
                Held::Millis(millis) if departures.contains(&Departure::LeapSecondsKept) => {
                    let late = number() - millis as f64;
                    assert!((0.0..=27_000.0).contains(&late), "{at}: late by {late}");
                    // From 1 January 2017 every time is late by all 27.
                    if millis >= 1_483_228_800_000 {
                        assert!(late >= 26_999.0, "{at}: late by {late}");
                    }
                }
                // A time that is not a whole millisecond is read as the one it lies in.
                Held::Millis(millis) if class == "POSIXct" => {
                    assert_eq!(millis as f64, number().floor(), "{at}");
                }
                Held::Millis(millis) => {
                    assert_eq!((millis + 315_619_200_000) as f64, number().floor(), "{at}");
                }
                // R has no periods: it gives the count Stata holds, from 1960.
                Held::Count(count) => {
                    let from_1960 = match format.trim_start_matches("%-").trim_start_matches('%') {
                        f if f.starts_with("ty") => 1_970,
                        f if f.starts_with("tq") => 40,
                        _ => 120,
                    };
                    assert_eq!((count + from_1960) as f64, number(), "{at}");
                }
            }
        }
        compared += values.len() + 3;

        // The letters of the missing values. `foreign` gives `.` for a letter in a variable
        // stored as an `int`, so what it gives is held to be among those read.
        if let Some(missing) = r["missing"].as_array() {
            let mut letters: Vec<String> = missing
                .iter()
                .filter_map(|m| m.as_str())
                .filter(|m| *m != ".")
                .map(str::to_owned)
                .collect();
            letters.sort();
            letters.dedup();
            let codes = missing_codes(table, column);
            if reader == "haven" {
                assert_eq!(codes, letters, "{at}");
            } else {
                assert!(letters.iter().all(|l| codes.contains(l)), "{at}");
            }
            compared += 1;
        }
    }
    compared
}

#[test]
fn r_reads_what_import_reads_from_each_file() {
    let reference = json("r/dta_read.json");
    assert_eq!(reference["reference"]["haven"], "2.5.5");
    let files = reference["files"].as_object().unwrap();
    assert_eq!(files.len(), 28);
    // What each reader of R does not open, and why.
    let mut refused = Vec::new();
    for (file, described) in files {
        let folder = if file.starts_with("built_") {
            "dta"
        } else {
            "r/dta_files"
        };
        let content = bytes(&format!("{folder}/{file}"));
        let version = described["version"].as_u64().unwrap();
        for reader in ["haven", "foreign"] {
            let Some(r) = described.get(reader) else {
                continue;
            };
            if let Some(why) = r.get("refused") {
                refused.push(format!("{file}, {reader}: {}", why.as_str().unwrap()));
                continue;
            }
            // The one file `haven` is not given: it reads the value labels of version 105 by
            // the layout of the later versions, and what follows differs by machine.
            if r.get("not_tried").is_some() {
                assert_eq!((file.as_str(), reader), ("built_105.dta", "haven"));
                continue;
            }
            // `haven` writes UTF-8 into a file for Stata 13 or earlier, and R reads its own
            // files so. `foreign` gives the bytes, which the R script reads as they are.
            let encoding = described["haven_encoding"].as_str();
            let FileRead { table, note, .. } = read(&content, encoding);
            assert!(
                note.contains(&format!("read as Stata, version {version}: ")),
                "{file}: {note}"
            );
            if let Some(label) = r["data_label"].as_str()
                && !label.is_empty()
            {
                assert!(
                    note.ends_with(&format!(". Its data are labelled \"{}\"", label.trim_end())),
                    "{file}: {note}"
                );
            }
            let compared = compare(file, version, reader, &table, r);
            zeff_validation::check("import", "r/dta_read.json", &format!("{file} ({reader})")).agreed(
                "what R reads from the same Stata file: each number bit for bit, text, dates to the day, times to the millisecond, periods as Stata counts them, display formats, labels of variables and of values, and the letters of the missing values",
                compared,
            );
        }
    }
    assert_eq!(
        refused,
        [
            "built_102.dta, haven: This version of the file format is not supported.",
            "built_102.dta, foreign: not a Stata version 5-12 .dta file",
            "built_103.dta, haven: This version of the file format is not supported.",
            "built_103.dta, foreign: not a Stata version 5-12 .dta file",
            "built_104.dta, foreign: not a Stata version 5-12 .dta file",
            // Long texts marked as binary data.
            "built_118_binary.dta, haven: Invalid file, or file has unsupported features.",
        ]
    );
}

#[test]
fn import_reads_the_files_save_wrote_as_r_reads_them() {
    let reference = json("r/dta_save.json");
    let files = reference["files"].as_object().unwrap();
    assert_eq!(files.len(), 13);
    for (file, described) in files {
        let content = bytes(&format!("exports/{file}"));
        let version = u64::from(zeff_columns::dta_read::version_of(&content).unwrap());
        let FileRead { table, .. } = read(&content, None);
        let compared = compare(file, version, "haven", &table, described);
        zeff_validation::check("import", "r/dta_save.json", file).agreed(
            "a Stata file `save` wrote, read back by `import` as R's haven reads it: each number bit for bit, text, dates to the day, times to the millisecond, periods, display formats and labels",
            compared,
        );
    }
    // The long texts of version 119, which `haven` reads as empty, come back as they were saved.
    let saved = zeff_data::stata::long_text_119();
    let FileRead { table, .. } = read(&bytes("exports/long_text_119.dta"), None);
    assert_eq!(table.names(), saved.names());
    for (name, column) in saved.columns() {
        if column.ty() != ColumnType::Str {
            continue;
        }
        for row in 0..saved.rows() {
            let wanted = match column.get(row).unwrap() {
                Cell::Str(text) => text.to_owned(),
                // A missing text is saved as the empty text.
                _ => String::new(),
            };
            assert_eq!(
                held(&table, name, row),
                Held::Text(wanted),
                "{name}, row {}",
                row + 1
            );
        }
    }
}

#[test]
fn a_file_before_version_118_is_read_in_the_encoding_named() {
    // `haven` wrote UTF-8 into a file of version 114. Read as Windows-1252, which is what a
    // Stata of that time wrote, each byte of an accented letter is a letter of its own.
    let content = bytes("r/dta_files/haven_114.dta");
    let text = |encoding: Option<&str>| held(&read(&content, encoding).table, "text", 2);
    assert_eq!(text(None), Held::Text("naÃ¯ve cafÃ©".to_owned()));
    assert_eq!(text(Some("utf-8")), Held::Text("naïve café".to_owned()));
    assert_eq!(text(Some("windows-1252")), text(None));
    // A file built in Windows-1252 is not UTF-8, and is refused when read as such.
    let built = bytes("dta/built_113.dta");
    assert_eq!(
        held(&read(&built, None).table, "s", 2),
        Held::Text("naïve".to_owned())
    );
    assert_eq!(
        try_read(&built, Some("utf-8")).unwrap_err(),
        "the label of `f` in `data/file.dta` cannot be decoded as UTF-8"
    );
    // From version 118 a file holds UTF-8, and another encoding is the caller's to name.
    let later = bytes("dta/built_118.dta");
    assert_eq!(
        held(&read(&later, None).table, "s", 2),
        Held::Text("naïve".to_owned())
    );
    assert_eq!(
        held(&read(&later, Some("windows-1252")).table, "s", 2),
        Held::Text("naÃ¯ve".to_owned())
    );
    // The blanks at the end of a text are kept, and a text that fills its field ends there.
    assert_eq!(
        held(&read(&built, None).table, "s", 3),
        Held::Text("padded ".to_owned())
    );
    assert_eq!(
        held(&read(&built, None).table, "s", 4),
        Held::Text("12345678".to_owned())
    );
}

#[test]
fn a_file_that_is_not_whole_is_refused_and_never_stops_the_engine() {
    let built = json("dta/built.json");
    let mut refused = 0usize;
    for file in built["files"].as_object().unwrap().keys() {
        let whole = bytes(&format!("dta/{file}"));
        // Cut short at every byte: refused, by code Z0612, with the path in the message. A
        // file of fixed fields ends with its value labels, and one cut where a set of them
        // ends is a whole file with fewer.
        let step = if whole.len() > 4_000 { 7 } else { 1 };
        for end in (0..whole.len()).step_by(step) {
            match try_read(&whole[..end], None) {
                Err(message) => {
                    assert!(
                        message.contains("`data/file.dta`"),
                        "{file} cut at {end}: {message}"
                    );
                    refused += 1;
                }
                Ok(read) => {
                    let fixed = whole[0] != b'<';
                    assert!(fixed, "{file} cut at {end} is read");
                    assert_eq!(read.table.rows(), 6, "{file} cut at {end}");
                }
            }
        }
        // Any one byte changed: read or refused.
        for at in (0..whole.len()).step_by(step) {
            for change in [0x00, 0xFF, whole[at] ^ 0x55] {
                let mut changed = whole.clone();
                changed[at] = change;
                let _ = try_read(&changed, None);
            }
        }
    }
    assert!(refused > 20_000, "{refused} cut files refused");
}

#[test]
fn every_message_of_a_stata_file_that_is_read() {
    let built = |name: &str| bytes(&format!("dta/{name}"));
    let v118 = built("built_118.dta");
    let v113 = built("built_113.dta");
    // A file of a version Stata 18 writes, known by its first bytes alone.
    let later = v118
        .iter()
        .copied()
        .take(28)
        .chain(*b"120")
        .chain(v118.iter().copied().skip(31))
        .collect::<Vec<u8>>();
    let never = {
        let mut bytes = v113.clone();
        bytes[0] = 112;
        bytes
    };
    let no_type = {
        let mut bytes = v113.clone();
        // The first type of the list, after the header of 109 bytes.
        bytes[109] = 250;
        bytes
    };
    let not_utf8 = {
        let mut bytes = v118.clone();
        let at = bytes
            .windows(5)
            .position(|w| w == "naïv".as_bytes())
            .unwrap();
        bytes[at + 2] = 0xFF;
        bytes
    };
    let twice = {
        let mut bytes = v113.clone();
        // The names follow the nine types: the second name becomes the first.
        bytes[109 + 9 + 33] = b'b';
        bytes
    };
    let owned: Vec<(&str, Vec<u8>)> = vec![
        ("data/built_102.dta", built("built_102.dta")),
        ("data/built_115.dta", built("built_115.dta")),
        ("data/built_118.dta", v118.clone()),
        ("data/binary.dta", built("built_118_binary.dta")),
        ("data/as_118.dta", built("built_119_as_118.dta")),
        ("data/haven_114.dta", bytes("r/dta_files/haven_114.dta")),
        ("data/edges.dta", bytes("exports/edges.dta")),
        ("data/empty.dta", bytes("exports/empty.dta")),
        ("data/stata.bin", v113.clone()),
        ("data/later.dta", later),
        ("data/never.dta", never),
        ("data/cut.dta", v118[..v118.len() / 2].to_vec()),
        ("data/cut_fixed.dta", v113[..300].to_vec()),
        ("data/no_type.dta", no_type),
        ("data/not_utf8.dta", not_utf8),
        ("data/twice.dta", twice),
        ("data/text.dta", b"id,wage\n1,2.5\n".to_vec()),
        ("data/nothing.dta", Vec::new()),
        ("data/stata.csv", v113.clone()),
    ];
    let files: Vec<(&str, &[u8])> = owned
        .iter()
        .map(|(path, content)| (*path, content.as_slice()))
        .collect();
    let scripts = [
        "import(\"data/built_102.dta\").print()\n",
        "import(\"data/built_115.dta\").describe().print()\n",
        "import(\"data/built_118.dta\").select([g, at, yr, qtr, mon, wk, half, leap]).print()\n",
        "import(\"data/binary.dta\").select([ltext]).describe().print()\n",
        "import(\"data/as_118.dta\").select([b]).print()\n",
        "import(\"data/haven_114.dta\").select([text, level]).print()\n",
        "import(\"data/haven_114.dta\", encoding: \"utf-8\", names: snake).select([text, level]).print()\n",
        "import(\"data/edges.dta\").select([day, year, quarter, month]).print()\n",
        "import(\"data/empty.dta\").print()\n",
        "import(\"data/stata.bin\").select([b]).print()\n",
        "import(\"data/stata.bin\", format: \"stata\").select([b]).print()\n",
        "import(\"data/stata.csv\")\n",
        "import(\"data/later.dta\")\n",
        "import(\"data/never.dta\")\n",
        "import(\"data/cut.dta\")\n",
        "import(\"data/cut_fixed.dta\")\n",
        "import(\"data/no_type.dta\")\n",
        "import(\"data/not_utf8.dta\")\n",
        "import(\"data/built_115.dta\", encoding: \"utf-8\")\n",
        "import(\"data/twice.dta\")\n",
        "import(\"data/text.dta\")\n",
        "import(\"data/nothing.dta\")\n",
        "import(\"data/built_118.dta\", sheet: 1)\n",
        "import(\"data/built_118.dta\", na_values: [\"x\"])\n",
        "import(\"data/built_118.dta\", types: {b: Float})\n",
        "import(\"data/built_118.dta\", columns: [b])\n",
        "import(\"data/built_118.dta\", encoding: \"latin9\").select([s]).print()\n",
    ];
    let mut out = String::new();
    for script in scripts {
        let outcome = run_with(&files, script);
        out.push_str(&format!(
            "{script}---\n{}{}\n",
            outcome.output.stdout, outcome.output.stderr
        ));
    }
    insta::assert_snapshot!("every_message_of_a_stata_file_that_is_read", out);
}
