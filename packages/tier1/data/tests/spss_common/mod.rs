//! What the tests of the SPSS readers share (release 0.12.0, steps 8b and 8c): the reading of
//! a file through `import`'s reader, a value as the descriptions hold one, and a file held to
//! what R's `haven` reads from it.
#![allow(dead_code)]

use serde_json::Value as Json;
use zeff_columns::{ColumnType, Frequency, MetadataKey, Opaque, Table, Value as Cell};
use zeff_data::reader::{FileRead, Place, ReadOptions, Reader};
use zeff_data::spss_read::SpssFile;
use zeff_diagnostics::Span;
use zeff_testkit::root;

pub fn json(path: &str) -> Json {
    let path = root().join("tests/reference").join(path);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

pub fn bytes(path: &str) -> Vec<u8> {
    let path = root().join("tests/reference").join(path);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The bytes of a file of either set, by its name.
pub fn file(name: &str) -> Vec<u8> {
    if name.starts_with("haven_") {
        bytes(&format!("r/sav_files/{name}"))
    } else if name.ends_with(".por") {
        bytes(&format!("por/{name}"))
    } else {
        bytes(&format!("sav/{name}"))
    }
}

pub fn options(encoding: Option<&str>) -> ReadOptions {
    let mut options = ReadOptions::default();
    options.text.encoding =
        encoding.map(|label| encoding_rs::Encoding::for_label(label.as_bytes()).unwrap());
    options
}

pub const PLACE: Place<'static> = Place {
    path: "data/file.sav",
    span: Span { start: 0, end: 0 },
    file: "main.zeff",
};

pub fn try_read(bytes: &[u8], encoding: Option<&str>) -> Result<FileRead, String> {
    SpssFile
        .read(bytes, &options(encoding), &PLACE)
        .map_err(|e| e.message.clone())
}

pub fn read(bytes: &[u8], encoding: Option<&str>) -> FileRead {
    try_read(bytes, encoding).unwrap_or_else(|e| panic!("{e}"))
}

/// A value as the descriptions hold one. A number is held by its bits, so that `-0` is `-0`.
#[derive(Debug, PartialEq, Clone)]
pub enum Held {
    Missing,
    Number(u64),
    Text(String),
    /// The label of a level.
    Level(String),
    Days(i64),
    /// A time, in microseconds since 1970.
    Micros(i64),
    /// A span of time, in microseconds.
    Span(i64),
    /// A period, counted from 1970.
    Count(i64),
}

pub fn held(table: &Table, column: &str, row: usize) -> Held {
    let data = table.column(column).unwrap();
    match data.ty() {
        ColumnType::Opaque(Opaque::Period(_)) => {
            return match data.as_periods().unwrap().nth(row).unwrap() {
                Some(count) => Held::Count(count),
                None => Held::Missing,
            };
        }
        ColumnType::Opaque(Opaque::Duration) => {
            return match data.as_durations().unwrap().nth(row).unwrap() {
                Some(micros) => Held::Span(micros),
                None => Held::Missing,
            };
        }
        _ => {}
    }
    match data.get(row).unwrap() {
        Cell::Na => Held::Missing,
        Cell::Int(i) => Held::Number((i as f64).to_bits()),
        Cell::Float(x) => Held::Number(x.to_bits()),
        Cell::Str(text) => Held::Text(text.to_owned()),
        Cell::Category(level) => Held::Level(level.to_owned()),
        Cell::Date(d) => Held::Days(i64::from(d)),
        Cell::DateTime(t) => Held::Micros(t),
        other => panic!("{column}: {other:?} is no value of an SPSS file"),
    }
}

/// The type of a column as `built.json` names it.
pub fn type_name(table: &Table, column: &str) -> String {
    let data = table.column(column).unwrap();
    match data.ty() {
        ColumnType::Opaque(Opaque::Period(frequency)) => format!(
            "Period:{}",
            match frequency {
                Frequency::Quarter => "quarter",
                Frequency::Month => "month",
                other => panic!("{column}: no period by {other:?} is read"),
            }
        ),
        ColumnType::Opaque(Opaque::Duration) => "Duration".to_owned(),
        ColumnType::Category if data.is_ordered() => "Category:ordered".to_owned(),
        other => other.name().to_owned(),
    }
}

pub fn entry<'a>(table: &'a Table, column: &str, key: MetadataKey) -> &'a str {
    table
        .column(column)
        .unwrap()
        .metadata()
        .get(key)
        .unwrap_or("")
}

pub fn value_labels(table: &Table, column: &str) -> Vec<(String, String)> {
    table
        .column(column)
        .unwrap()
        .metadata()
        .value_labels()
        .unwrap_or_default()
}

/// What a column declares missing, as its `missing_codes` keeps it.
pub fn missing_codes(table: &Table, column: &str) -> Vec<String> {
    match entry(table, column, MetadataKey::MissingCodes) {
        "" => Vec::new(),
        codes => serde_json::from_str(codes).unwrap(),
    }
}

pub fn levels(table: &Table, column: &str) -> Vec<String> {
    table
        .column(column)
        .unwrap()
        .levels()
        .unwrap_or_default()
        .into_iter()
        .map(str::to_owned)
        .collect()
}

pub fn strings(list: &Json) -> Vec<String> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_owned())
        .collect()
}

pub fn pairs(list: &Json) -> Vec<(String, String)> {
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

/// A span of time or a time of day written in seconds, in microseconds.
pub fn micros_of(seconds: &str) -> i64 {
    let seconds: f64 = seconds.parse().unwrap();
    let micros = seconds * 1e6;
    assert_eq!(
        micros,
        micros.round(),
        "{seconds} is finer than a microsecond"
    );
    micros as i64
}

/// Where `haven` 2.5.5 gives something other than `import` does, with the reason. Each is held
/// in [`as_r_reads`] to what R gives instead.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Departure {
    /// `haven` does not open a file that has a variable whose name is not ASCII in an encoding
    /// other than UTF-8.
    Refused,
    /// `haven` gives a variable with value labels as its codes with the labels beside them,
    /// whatever its level. Here it is a category where the file says it is nominal or
    /// ordinal and every value has a label (#485).
    CodesForACategory,
    /// `haven` gives a count of months, of quarters or of weeks, and a time by `YMDHMS`, as
    /// the seconds SPSS holds, since 14 October 1582. Here each is a Period, a Date or a
    /// DateTime.
    SecondsSince1582,
    /// `haven` keeps the value labels of a date. A Date here holds none, and a note says so.
    LabelsOnADate,
    /// `haven` gives a number of seconds beyond what a Date of Zeff holds as a day far beyond
    /// any calendar. Here it is `NA`, with a note.
    BeyondADate,
    /// `haven` gives each letter of a portable file that is not ASCII as the mark that stands
    /// for a character that could not be read, U+FFFD. Here the text is read as
    /// Windows-1252, or in the encoding the call names.
    LettersLost,
}

/// The days from 14 October 1582 to 1970, and the seconds of a day.
pub const DAYS_TO_1970: f64 = 141_428.0;
pub const DAY: f64 = 86_400.0;

/// The year and the month, from 1, of a day counted from 1970, by the proleptic Gregorian
/// calendar.
pub fn year_and_month(days: i64) -> (i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month)
}

/// What a column declares missing, as `haven` says it: the range first, then the values.
pub fn declared_by_r(described: &Json) -> Vec<String> {
    let end = |text: &str| match text {
        "-Inf" => "lowest".to_owned(),
        "Inf" => "highest".to_owned(),
        other => other.to_owned(),
    };
    let mut out = Vec::new();
    let range = strings(&described["missing_range"]);
    if let [low, high] = range.as_slice() {
        out.push(format!("{}..{}", end(low), end(high)));
    }
    out.extend(strings(&described["missing_values"]));
    out
}

/// One file as `import` reads it, held to `haven`'s description of it. Gives the departures
/// met and the number of things compared.
pub fn as_r_reads(name: &str, described: &Json) -> (Vec<Departure>, usize) {
    // A text as `haven` gives it from a portable file.
    let lost = std::cell::Cell::new(false);
    let as_r = |text: &str| -> String {
        if !name.ends_with(".por") || text.is_ascii() {
            return text.to_owned();
        }
        lost.set(true);
        text.chars()
            .map(|c| if c.is_ascii() { c } else { '\u{FFFD}' })
            .collect()
    };
    let content = file(name);
    if described["refused"].as_bool() == Some(true) {
        // `import` reads it.
        assert_eq!(read(&content, None).table.rows(), 3, "{name}");
        return (vec![Departure::Refused], 0);
    }
    let table = read(&content, None).table;
    let names = strings(&described["names"]);
    assert_eq!(table.names(), names, "{name}");
    assert_eq!(table.rows() as u64, described["rows"].as_u64().unwrap());
    let mut departures = Vec::new();
    let mut compared = 0;
    for column in &names {
        let r = &described["variables"][column];
        let at = format!("{name}, {column}");
        let ty = type_name(&table, column);
        // The format: `haven` writes the decimals of a number that has none.
        let format = entry(&table, column, MetadataKey::Format);
        let r_format = r["format"].as_str().unwrap();
        assert!(
            format == r_format || format!("{format}.0") == r_format,
            "{at}: {format} and {r_format}"
        );
        assert_eq!(
            as_r(entry(&table, column, MetadataKey::Label)),
            r["label"].as_str().unwrap(),
            "{at}"
        );
        assert_eq!(missing_codes(&table, column), declared_by_r(r), "{at}");
        // The labels of the values: `haven` gives them in the order of the file, `import`
        // in that of their codes.
        let mut r_labels = pairs(&r["labels"]);
        let numeric = matches!(
            r["class"].as_str(),
            Some("haven_labelled" | "numeric" | "Date")
        ) && r_labels.iter().all(|(code, _)| code.parse::<f64>().is_ok())
            && !matches!(r_format.as_bytes().first(), Some(b'A'));
        if numeric {
            r_labels.sort_by(|a, b| {
                let number = |code: &str| code.parse::<f64>().unwrap();
                number(&a.0).total_cmp(&number(&b.0))
            });
        } else {
            r_labels.sort();
        }
        let labels: Vec<(String, String)> = value_labels(&table, column)
            .iter()
            .map(|(code, label)| (as_r(code), as_r(label)))
            .collect();
        if ty == "Date" && !r_labels.is_empty() {
            assert!(labels.is_empty(), "{at}");
            departures.push(Departure::LabelsOnADate);
        } else {
            assert_eq!(labels, r_labels, "{at}");
        }
        let category = ty.starts_with("Category");
        if category {
            assert_eq!(r["class"], "haven_labelled", "{at}");
            departures.push(Departure::CodesForACategory);
        }
        let label_of = |code: &str| {
            r_labels
                .iter()
                .find(|(c, _)| c == code)
                .unwrap_or_else(|| panic!("{at}: no label for {code}"))
                .1
                .clone()
        };
        let seconds_kept = matches!(
            r_format.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.'),
            "MOYR" | "QYR" | "WKYR" | "YMDHMS"
        );
        if seconds_kept {
            assert_eq!(r["class"], "numeric", "{at}");
            departures.push(Departure::SecondsSince1582);
        }
        let values = r["values"].as_array().unwrap();
        assert_eq!(values.len(), table.rows(), "{at}");
        for (row, value) in values.iter().enumerate() {
            let here = held(&table, column, row);
            let at = format!("{at}, row {}", row + 1);
            let Some(text) = value.as_str() else {
                assert_eq!(here, Held::Missing, "{at}");
                continue;
            };
            let number = || text.parse::<f64>().unwrap();
            match (&here, ty.as_str()) {
                (Held::Level(level), _) => assert_eq!(*level, label_of(text), "{at}"),
                (Held::Number(bits), _) => assert_eq!(*bits, number().to_bits(), "{at}"),
                (Held::Text(here), _) => assert_eq!(as_r(here), text, "{at}"),
                (Held::Days(days), _) if seconds_kept => {
                    assert_eq!((*days as f64 + DAYS_TO_1970) * DAY, number(), "{at}");
                }
                (Held::Days(days), _) => assert_eq!(*days as f64, number(), "{at}"),
                (Held::Micros(micros), _) if seconds_kept => {
                    assert_eq!(*micros as f64 / 1e6 + DAYS_TO_1970 * DAY, number(), "{at}");
                }
                // `haven` writes a time in milliseconds.
                (Held::Micros(micros), _) => assert_eq!(*micros as f64 / 1e3, number(), "{at}"),
                (Held::Span(micros), _) => assert_eq!(*micros as f64 / 1e6, number(), "{at}"),
                (Held::Count(count), period) => {
                    // The seconds are a whole day, and the day lies in the period.
                    let days = number() / DAY - DAYS_TO_1970;
                    assert_eq!(days, days.round(), "{at}");
                    let (year, month) = year_and_month(days as i64);
                    let months = (year - 1970) * 12 + month - 1;
                    let wanted = if period == "Period:month" {
                        months
                    } else {
                        months.div_euclid(3)
                    };
                    assert_eq!(*count, wanted, "{at}");
                }
                (Held::Missing, "Date") => {
                    assert!(number().abs() > f64::from(i32::MAX), "{at}");
                    departures.push(Departure::BeyondADate);
                }
                (Held::Missing, _) => panic!("{at}: NA here, {text} in R"),
            }
        }
        compared += values.len() + 4;
    }
    if lost.get() {
        departures.push(Departure::LettersLost);
    }
    departures.sort_by_key(|d| *d as u8);
    departures.dedup();
    (departures, compared)
}
