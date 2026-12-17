//! What R's `haven` reads from the Stata files Zeff writes (testing handbook, section 1.1,
//! "Storage round trips"; Language Reference, section 6.1, "Saving"; release 0.11.0, step 22).
//!
//! `tests/reference/r/dta_save.R` reads each kept file, in every version of the format that
//! `save` writes, and writes each variable's class in R, its display format, its label, the
//! labels of its values and every value. This file holds the frame `save` wrote to that:
//! a number to the same double, bit for bit, a text as it was, a date to the day and a
//! datetime to the millisecond, a category as its codes with its levels as labels, a period
//! as Stata counts it, and each departure the note of `save` names. No Stata wrote or read
//! any of these files.
//!
//! Two habits of `haven` 2.5.5 are read here as they are. It takes the blanks off the end of
//! a text of fixed width, which the file holds, and leaves them on a long text. And it gives
//! a long text of a file before version 118 as the file's bytes, without converting them from
//! Windows-1252: the R script converts those and lists their rows.

use serde_json::Value as Json;
use zeff_columns::dta_write::{check, stata_names, windows_1252};
use zeff_columns::{ColumnType, Frequency, MetadataKey, Opaque, Table, Value as Cell};
use zeff_data::stata::{LONG_TEXT_119, departures_said, dta_bytes, long_text_119, reference_files};
use zeff_testkit::root;

/// The reference file of this file, as the validation record names it.
const REFERENCE: &str = "r/dta_save.json";

fn r_reference() -> Json {
    let path = root().join("tests/reference/r/dta_save.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

/// A control character as the R script writes it, `<07>`.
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

/// Whole milliseconds, the half away from zero.
fn millis(micros: i64) -> i64 {
    let whole = micros.div_euclid(1000);
    let part = micros.rem_euclid(1000);
    whole + i64::from(if micros >= 0 { part >= 500 } else { part > 500 })
}

/// What R should find in a value. A number is compared by its bits, so that `-0` is `-0`.
#[derive(Debug, PartialEq)]
enum Expected {
    Missing,
    Number(u64),
    Text(String),
    Days(i64),
    Millis(i64),
}

fn number(x: f64) -> Expected {
    Expected::Number(x.to_bits())
}

/// The largest double a Stata file holds is the one before 2^1023.
fn held(x: f64) -> bool {
    x.is_finite() && x < 8.988_465_674_311_58e307
}

/// Whether a column is written as a long text: its longest text is over 2,045 bytes as the
/// version holds it.
fn long_text(table: &Table, column: &str, version: u16) -> bool {
    table
        .column(column)
        .unwrap()
        .as_strs()
        .into_iter()
        .flatten()
        .flatten()
        .map(|text| {
            if version >= 118 {
                text.len()
            } else {
                text.chars().count()
            }
        })
        .max()
        .unwrap_or(0)
        > 2_045
}

fn expected(table: &Table, column: &str, row: usize, version: u16) -> Expected {
    let data = table.column(column).unwrap();
    if let ColumnType::Opaque(Opaque::Period(frequency)) = data.ty() {
        let Some(count) = data.as_periods().unwrap().nth(row).unwrap() else {
            return Expected::Missing;
        };
        return match frequency {
            Frequency::Year => number((count + 1970) as f64),
            Frequency::Quarter => number((count + 40) as f64),
            Frequency::Month => number((count + 120) as f64),
            Frequency::Day => Expected::Days(count),
            other => panic!("no period by {other:?} is written"),
        };
    }
    match data.get(row).unwrap() {
        Cell::Na if data.ty() == ColumnType::Str => Expected::Text(String::new()),
        Cell::Na => Expected::Missing,
        Cell::Bool(b) => number(f64::from(u8::from(b))),
        Cell::Int(i) => number(i as f64),
        Cell::Float(x) if held(x) => number(x),
        Cell::Float(_) => Expected::Missing,
        Cell::Str(text) if long_text(table, column, version) => Expected::Text(visible(text)),
        Cell::Str(text) => Expected::Text(visible(text.trim_end_matches(' '))),
        Cell::Category(_) => {
            let code = data.as_codes().unwrap().nth(row).unwrap().unwrap();
            number(f64::from(code + 1))
        }
        Cell::Date(d) => Expected::Days(i64::from(d)),
        Cell::DateTime(t) => Expected::Millis(millis(t)),
        Cell::Opaque(_) => panic!("no other opaque column is written"),
    }
}

fn found(class: &str, value: &Json) -> Expected {
    let Some(text) = value.as_str() else {
        return Expected::Missing;
    };
    match class {
        "numeric" | "haven_labelled" => number(text.parse().unwrap()),
        "character" => Expected::Text(text.to_owned()),
        "Date" => Expected::Days(text.parse().unwrap()),
        "POSIXct" => Expected::Millis(text.parse().unwrap()),
        other => panic!("a variable of class {other}"),
    }
}

/// The labels of a column's values as R should find them, by code: of a category its
/// levels from 1, of true and false 1 and 0, of whole numbers the labels whose codes are
/// whole numbers or missing values.
fn labels(table: &Table, column: &str) -> Vec<(String, String)> {
    let data = table.column(column).unwrap();
    if let Some(levels) = data.levels() {
        return levels
            .iter()
            .enumerate()
            .map(|(at, level)| ((at + 1).to_string(), level.to_string()))
            .collect();
    }
    let Some(pairs) = data.metadata().value_labels() else {
        return Vec::new();
    };
    let mut out: Vec<(f64, String, String)> = pairs
        .into_iter()
        .filter_map(|(code, label)| match (data.ty(), code.as_str()) {
            (ColumnType::Bool, "true") => Some((1.0, "1".to_owned(), label)),
            (ColumnType::Bool, "false") => Some((0.0, "0".to_owned(), label)),
            (ColumnType::Int, ".a") => Some((f64::MAX, code, label)),
            (ColumnType::Int, code) => code
                .parse::<i32>()
                .ok()
                .map(|whole| (f64::from(whole), code.to_owned(), label)),
            _ => None,
        })
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.into_iter()
        .map(|(_, code, label)| (code, label))
        .collect()
}

/// The class R gives a variable.
fn class_of(table: &Table, column: &str) -> &'static str {
    let data = table.column(column).unwrap();
    match data.ty() {
        _ if !labels(table, column).is_empty() => "haven_labelled",
        ColumnType::Category => "haven_labelled",
        ColumnType::Bool | ColumnType::Int | ColumnType::Float => "numeric",
        ColumnType::Str => "character",
        ColumnType::Date | ColumnType::Opaque(Opaque::Period(Frequency::Day)) => "Date",
        ColumnType::DateTime => "POSIXct",
        ColumnType::Opaque(_) => "numeric",
    }
}

/// The display format of each variable, written out here by hand: the one the column
/// carries where it is of the family the variable is written in, and Stata's own for the
/// storage type otherwise.
fn format_of(file: &str, column: &str) -> &'static str {
    let edges = file.starts_with("edges");
    match column {
        // A format of text on a number is not carried, and one of numbers is.
        "whole_byte"
        | "id"
        | "flag"
        | "level"
        | "group"
        | "rated"
        | "if"
        | "2019"
        | "gross sales (total)" => "%8.0g",
        "whole_int" => "%5.0f",
        "whole_long" => "%12.0g",
        "whole_big" | "x" | "größe" => "%10.0g",
        "real" => "%12.3f",
        "text" if file == "edges.dta" || file == "edges_119.dta" => "%-20s",
        "text" if file == "edges_117.dta" => "%2045s",
        "text" => "%244s",
        "long_text" | "name" => "%9s",
        "note" => "%13s",
        // The field of a format in version 113 is 12 bytes, and this one is 13 characters.
        "day" if file == "edges_113.dta" => "%td",
        "day" if edges => "%tdDD/NN/CCYY",
        "day" | "daily" => "%td",
        "at" => "%tc",
        "year" => "%ty",
        "quarter" => "%tq",
        "month" => "%tm",
        other => panic!("no format written down for `{other}`"),
    }
}

#[test]
fn r_reads_each_stata_file_zeff_wrote_value_by_value() {
    let reference = r_reference();
    assert_eq!(reference["reference"]["haven"], "2.5.5");
    for (file, table, version) in reference_files() {
        // The file R read is the frame as `save` writes it.
        let kept = std::fs::read(root().join("tests/reference/exports").join(file)).unwrap();
        assert!(
            dta_bytes(&table, version).unwrap() == kept,
            "{file} is not what `save` writes now"
        );
        let described = &reference["files"][file];
        assert_eq!(
            described["rows"].as_u64(),
            Some(table.rows() as u64),
            "{file}"
        );
        let names: Vec<&str> = described["names"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_str().unwrap())
            .collect();
        let written = stata_names(table.names(), version);
        assert_eq!(names, written, "{file}");
        let mut compared = names.len() + 1;
        for (name, written) in table.names().iter().zip(&written) {
            let variable = &described["variables"][written.as_str()];
            let class = variable["class"].as_str().unwrap();
            assert_eq!(
                class,
                class_of(&table, name),
                "{file}, the class of `{name}`"
            );
            assert_eq!(
                variable["format"].as_str().unwrap(),
                format_of(file, name),
                "{file}, the format of `{name}`"
            );
            let label = table
                .column(name)
                .unwrap()
                .metadata()
                .get(MetadataKey::Label);
            let label: String = label.unwrap_or("").chars().take(80).collect();
            assert_eq!(
                variable["label"].as_str().unwrap(),
                label,
                "{file}, the label of `{name}`"
            );
            let read: Vec<(String, String)> = variable["labels"]
                .as_array()
                .unwrap()
                .iter()
                .map(|pair| {
                    (
                        pair["code"].as_str().unwrap().to_owned(),
                        pair["label"].as_str().unwrap().to_owned(),
                    )
                })
                .collect();
            assert_eq!(
                read,
                labels(&table, name),
                "{file}, the value labels of `{name}`"
            );
            // The R script converted a text only where `haven` does not: a long text with a
            // character outside ASCII, in a file before version 118.
            let converted: Vec<u64> = variable["converted"]
                .as_array()
                .unwrap()
                .iter()
                .map(|row| row.as_u64().unwrap())
                .collect();
            let unconverted: Vec<u64> =
                if version < 118 && class == "character" && long_text(&table, name, version) {
                    table
                        .column(name)
                        .unwrap()
                        .as_strs()
                        .unwrap()
                        .enumerate()
                        .filter(|(_, text)| text.is_some_and(|text| !text.is_ascii()))
                        .map(|(row, _)| row as u64 + 1)
                        .collect()
                } else {
                    Vec::new()
                };
            assert_eq!(converted, unconverted, "{file}, `{name}`");
            let values = variable["values"].as_array().unwrap();
            assert_eq!(values.len(), table.rows(), "{file}, `{name}`");
            for (row, value) in values.iter().enumerate() {
                assert_eq!(
                    found(class, value),
                    expected(&table, name, row, version),
                    "{file}, `{name}`, row {}",
                    row + 1
                );
            }
            compared += values.len() + 4 + read.len();
        }
        zeff_validation::check("save", REFERENCE, file).agreed(
            "what R's haven reads from a Stata file Zeff wrote: each number bit for bit, text, dates to the day and datetimes to the millisecond, the display formats, the labels of variables and of values, and the departures the note names",
            compared,
        );
    }
}

#[test]
fn the_kept_file_of_long_text_in_version_119_is_what_save_writes() {
    let kept = std::fs::read(root().join("tests/reference/exports").join(LONG_TEXT_119)).unwrap();
    assert!(dta_bytes(&long_text_119(), 119).unwrap() == kept);
}

#[test]
fn the_note_names_what_the_stata_file_holds_otherwise() {
    let files = reference_files();
    let said = |name: &str| {
        let (_, table, version) = files.iter().find(|(file, _, _)| *file == name).unwrap();
        departures_said(&check(table, *version).unwrap())
    };
    assert_eq!(
        said("sample.dta"),
        [
            "Stata keeps no time zone, so `at` is written as clock times in UTC",
            "3 times in `at` are rounded to the millisecond, the finest a time of Stata holds",
            "1 value in `x` is infinite or beyond the largest number Stata holds, and is written as missing",
            "1 missing text in `note` is written as empty text, as a text of Stata has no missing value",
        ]
    );
    // Every version says the same of the sample.
    for name in [
        "sample_113.dta",
        "sample_114.dta",
        "sample_115.dta",
        "sample_117.dta",
        "sample_119.dta",
    ] {
        assert_eq!(said(name), said("sample.dta"), "{name}");
    }
    assert_eq!(
        said("edges.dta"),
        [
            "3 names are written as Stata can hold them: `gross sales (total)` as `gross_sales__total_`, `2019` as `_2019` and `if` as `_if`",
            "Stata keeps no time zone, so `at` is written as clock times in UTC",
            "4 times in `at` are rounded to the millisecond, the finest a time of Stata holds",
            "3 values in `real` are infinite or beyond the largest number Stata holds, and are written as missing",
            "3 whole numbers in `whole_big` are beyond 2^53 in size, which Stata holds only to the nearest number it can",
            "2 missing texts in `text` and `long_text` are written as empty text, as a text of Stata has no missing value",
            "2 days in `day` lie outside the years 100 to 9999, which the calendar of Stata covers, and are written as the count of days or milliseconds they are",
            "the label of `rated` is cut to the 80 characters a label of Stata holds",
            "Stata labels whole numbers alone, so the value labels of `größe` and `rated` that are of anything else are not written",
            "a Stata file keeps the levels of a category as value labels, and not that `group` is ordered or has contrasts",
            "the missing values of `rated` are written as `.`, without the codes they were read with",
        ]
    );
    // Before version 118 a name has the letters of ASCII alone.
    assert_eq!(
        said("edges_117.dta")[0],
        "4 names are written as Stata can hold them: `gross sales (total)` as `gross_sales__total_`, `2019` as `_2019`, `if` as `_if` and `größe` as `gr__e`"
    );
    assert!(said("empty.dta").is_empty());
    assert_eq!(
        said("described.dta"),
        [
            "Stata keeps no time zone, so `at` is written as clock times in UTC",
            "3 times in `at` are rounded to the millisecond, the finest a time of Stata holds",
            "1 value in `x` is infinite or beyond the largest number Stata holds, and is written as missing",
            "1 missing text in `note` is written as empty text, as a text of Stata has no missing value",
            "a Stata file keeps the levels of a category as value labels, and not that `level` is ordered or has contrasts",
            "the panel declaration is not written, and `.parquet` or `.arrow` keep it",
        ]
    );
}

#[test]
fn the_table_of_windows_1252_is_the_one_every_browser_uses() {
    // The engine's own table against the one of `encoding_rs`, character by character. The
    // five bytes Windows-1252 leaves without a character are the one difference: a browser
    // reads them as control characters, and a Stata file is not written with them.
    let mut compared = 0;
    for code in 0..=0xFFFF_u32 {
        let Some(c) = char::from_u32(code) else {
            continue;
        };
        let text = c.to_string();
        let (bytes, _, lacking) = encoding_rs::WINDOWS_1252.encode(&text);
        let theirs = (!lacking).then(|| bytes[0]);
        let ours = windows_1252(c);
        if matches!(code, 0x81 | 0x8D | 0x8F | 0x90 | 0x9D) {
            assert_eq!(ours, None, "U+{code:04X}");
            assert_eq!(theirs, Some(code as u8), "U+{code:04X}");
        } else {
            assert_eq!(ours, theirs, "U+{code:04X}");
        }
        compared += 1;
    }
    assert_eq!(compared, 0x1_0000 - 0x800);
}
