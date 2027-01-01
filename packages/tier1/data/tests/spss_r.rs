//! What R reads from the SPSS files Zeff writes (testing handbook, section 1.1, "Storage
//! round trips"; Language Reference, section 6.1, "Saving"; release 0.12.0, step 10a).
//!
//! `tests/reference/r/sav_save.R` reads each kept file with two packages that share no code
//! for the format, `haven` and `foreign`, and writes what each finds of every variable. This
//! file holds the frame that was written to both descriptions: a number to the same double,
//! bit for bit, a text as it was but for the blanks at its end, a day, a moment and a span
//! of time as the seconds SPSS counts, a category as its codes with its levels as labels,
//! and with them each variable's label, the labels of its values, the values it declares
//! missing and its display format. The reader of step 8 then reads each file, and what it
//! reads is held to the same frame, its measurement levels too, which neither package
//! gives. No SPSS wrote or read any of these files.
//!
//! One habit of `haven` 2.5.5 is read here as it is: it takes the largest number a double
//! holds, and the lowest but one, for missing values, as the ends of a range of missing
//! values are written with them. `foreign` and the reader of step 8 read both as numbers.

use serde_json::Value as Json;
use zeff_columns::sav_read;
use zeff_columns::sav_write::{Departures, check, spss_names};
use zeff_columns::{ColumnType, Frequency, MetadataKey, Opaque, Table, Value as Cell};
use zeff_data::spss::{reference_files, sav_bytes};
use zeff_testkit::root;

fn r_reference() -> Json {
    let path = root().join("tests/reference/r/sav_save.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

fn kept(file: &str) -> Vec<u8> {
    let path = root().join("tests/reference/exports").join(file);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// A control character as the R script writes it, `<09>`.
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

/// What a file holds of a value. A number is compared by its bits, so that `-0` is `-0`.
#[derive(Debug, Clone, PartialEq)]
enum Held {
    Missing,
    Number(u64),
    Text(String),
}

fn number(x: f64) -> Held {
    Held::Number(x.to_bits())
}

/// The days from 14 October 1582 to 1970, and the seconds.
const DAYS: i64 = 141_428;
const SECONDS: f64 = 12_219_379_200.0;

/// The number that stands for a missing value in a file, and the lowest number beside it.
const SYSMIS: f64 = -f64::MAX;

fn lowest() -> f64 {
    f64::from_bits(SYSMIS.to_bits() - 1)
}

/// The double nearest to so many microseconds, in seconds.
fn seconds(micros: i128) -> f64 {
    let sign = if micros < 0 { "-" } else { "" };
    let size = micros.unsigned_abs();
    format!("{sign}{}.{:06}", size / 1_000_000, size % 1_000_000)
        .parse()
        .unwrap()
}

/// The days from 1970 to the first day of a month counted from January 1970, by the count of
/// the days of each year and each month.
fn first_day(months: i64) -> i64 {
    let year = 1970 + months.div_euclid(12);
    let month = months.rem_euclid(12) as usize;
    let leap = |y: i64| (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let before = |y: i64| {
        365 * (y - 1) + (y - 1).div_euclid(4) - (y - 1).div_euclid(100) + (y - 1).div_euclid(400)
    };
    let in_year: i64 = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][..month]
        .iter()
        .sum::<i64>()
        + i64::from(month > 1 && leap(year));
    before(year) + in_year - before(1970)
}

/// The code of a level of a category: the code the frame carries for it among the labels of
/// its values, and its place from 1 where the frame carries none.
fn code_of_level(table: &Table, column: &str, level: &str) -> Held {
    let data = table.column(column).unwrap();
    let levels = data.levels().unwrap();
    let carried = labels(table, column);
    match carried.iter().find(|(_, label)| label == level) {
        Some((code, _)) => code.clone(),
        None => number((levels.iter().position(|l| *l == level).unwrap() + 1) as f64),
    }
}

/// What the file holds of a value of the frame.
fn held(table: &Table, column: &str, row: usize) -> Held {
    let data = table.column(column).unwrap();
    let day = |days: i64| number(((days + DAYS) * 86_400) as f64);
    match data.ty() {
        ColumnType::Opaque(Opaque::Period(frequency)) => {
            let Some(count) = data.as_periods().unwrap().nth(row).unwrap() else {
                return Held::Missing;
            };
            return match frequency {
                Frequency::Year => number((count + 1970) as f64),
                Frequency::Quarter => day(first_day(3 * count)),
                Frequency::Month => day(first_day(count)),
                Frequency::Day => day(count),
                other => panic!("no period by {other:?} is written"),
            };
        }
        ColumnType::Opaque(Opaque::Duration) => {
            return match data.as_durations().unwrap().nth(row).unwrap() {
                Some(span) => number(seconds(i128::from(span))),
                None => Held::Missing,
            };
        }
        _ => {}
    }
    match data.get(row).unwrap() {
        Cell::Na if data.ty() == ColumnType::Str => Held::Text(String::new()),
        Cell::Na => Held::Missing,
        Cell::Bool(b) => number(f64::from(u8::from(b))),
        Cell::Int(i) => number(i as f64),
        Cell::Float(x) if x.is_finite() && x != SYSMIS => number(x),
        Cell::Float(_) => Held::Missing,
        Cell::Str(text) => Held::Text(visible(text.trim_end_matches(' '))),
        Cell::Category(level) => code_of_level(table, column, level),
        Cell::Date(d) => day(i64::from(d)),
        Cell::DateTime(t) => number(seconds(i128::from(t) + i128::from(DAYS) * 86_400_000_000)),
        Cell::Opaque(_) => panic!("no other opaque column is written"),
    }
}

/// A code as the frame's metadata writes one: a number where it is one.
fn code(text: &str, as_text: bool) -> Option<Held> {
    if as_text {
        return Some(Held::Text(visible(text.trim_end_matches(' '))));
    }
    text.trim().parse::<f64>().ok().map(number)
}

fn in_order(mut pairs: Vec<(Held, String)>) -> Vec<(Held, String)> {
    pairs.sort_by(|(a, _), (b, _)| match (a, b) {
        (Held::Number(a), Held::Number(b)) => f64::from_bits(*a).total_cmp(&f64::from_bits(*b)),
        (Held::Text(a), Held::Text(b)) => a.cmp(b),
        _ => std::cmp::Ordering::Equal,
    });
    pairs.dedup_by(|(a, _), (b, _)| a == b);
    pairs
}

/// Whether a column is written as text: a text, and a category whose codes the frame carries
/// as texts, by the format it was read with.
fn as_text(table: &Table, column: &str) -> bool {
    let data = table.column(column).unwrap();
    match data.ty() {
        ColumnType::Str => true,
        ColumnType::Category => {
            data.metadata()
                .get(MetadataKey::Format)
                .is_some_and(|format| format.starts_with('A'))
                && data.n_missing() == 0
        }
        _ => false,
    }
}

/// The labels of a column's values as the file should hold them, in the order of their
/// codes: of a category the labels the frame carries where those not declared missing are
/// its levels, and its levels from 1 otherwise; of true and false 1 and 0; of numbers the
/// labels whose codes are numbers; of texts every label; of days and times none.
fn labels(table: &Table, column: &str) -> Vec<(Held, String)> {
    let data = table.column(column).unwrap();
    let pairs = data.metadata().value_labels().unwrap_or_default();
    let text = as_text(table, column);
    let carried: Vec<(Held, String)> = pairs
        .iter()
        .filter_map(|(key, label)| {
            let key = match (data.ty(), key.as_str()) {
                (ColumnType::Bool, "true") => "1",
                (ColumnType::Bool, "false") => "0",
                (_, key) => key,
            };
            code(key, text).map(|code| (code, label.clone()))
        })
        .collect();
    match data.ty() {
        ColumnType::Bool | ColumnType::Int | ColumnType::Float | ColumnType::Str => {
            in_order(carried)
        }
        ColumnType::Category => {
            let levels = data.levels().unwrap();
            let carried = in_order(carried);
            let declared = declared_of(table, column);
            let kept: Vec<&str> = carried
                .iter()
                .filter(|(code, _)| !declared.holds(code))
                .map(|(_, label)| label.as_str())
                .collect();
            if carried.len() == pairs.len() && kept == levels {
                carried
            } else {
                levels
                    .iter()
                    .enumerate()
                    .map(|(at, level)| (number((at + 1) as f64), (*level).to_owned()))
                    .collect()
            }
        }
        _ => Vec::new(),
    }
}

/// What a variable declares missing: values one by one, and the two ends of a range.
#[derive(Debug, Clone, Default, PartialEq)]
struct Declared {
    values: Vec<Held>,
    range: Option<(f64, f64)>,
}

impl Declared {
    fn holds(&self, code: &Held) -> bool {
        self.values.contains(code)
            || matches!((code, self.range), (Held::Number(bits), Some((low, high)))
                if low <= f64::from_bits(*bits) && f64::from_bits(*bits) <= high)
    }
}

/// What the frame's `missing_codes` declare, read as the dictionary can say it. The open end
/// of a range is an infinity here, as `haven` gives it.
fn declared_of(table: &Table, column: &str) -> Declared {
    let data = table.column(column).unwrap();
    let text = as_text(table, column);
    let Some(codes) = data
        .metadata()
        .get(MetadataKey::MissingCodes)
        .and_then(zeff_columns::parse_json_strings)
    else {
        return Declared::default();
    };
    let mut declared = Declared::default();
    for written in &codes {
        match written.split_once("..").filter(|_| !text) {
            Some((low, high)) => {
                let end = |end: &str| match end {
                    "lowest" => Some(f64::NEG_INFINITY),
                    "highest" => Some(f64::INFINITY),
                    end => end.parse().ok(),
                };
                let (Some(low), Some(high)) = (end(low), end(high)) else {
                    return Declared::default();
                };
                declared.range = Some((low, high));
            }
            None => match code(written, text) {
                Some(code) => declared.values.push(code),
                None => return Declared::default(),
            },
        }
    }
    declared
}

/// What the file declares missing for a column: what the frame declares, unless the writer
/// says the dictionary does not hold it.
fn declared(table: &Table, column: &str, said: &Departures) -> Declared {
    if said.missing_codes.iter().any(|name| name == column) {
        Declared::default()
    } else {
        declared_of(table, column)
    }
}

/// A label as the file holds it: its first 255 bytes, to the end of a character.
fn label_of(table: &Table, column: &str) -> String {
    let label = table
        .column(column)
        .unwrap()
        .metadata()
        .get(MetadataKey::Label)
        .unwrap_or("");
    let mut end = label.len().min(255);
    while !label.is_char_boundary(end) {
        end -= 1;
    }
    label[..end].to_owned()
}

/// The display format of each variable of a file, as SPSS names it.
fn formats(file: &str) -> Vec<&'static str> {
    match file.split('.').next().unwrap() {
        "sample" => vec!["F8", "F8.2", "F8", "A13", "DATE11", "DATETIME27.6", "F8"],
        "described" => vec![
            "F8",
            "F8.2",
            "F8",
            "A13",
            "DATE11",
            "DATETIME27.6",
            "F8",
            "TIME12.3",
        ],
        "empty" => vec!["F8", "A1"],
        "survey" => vec![
            "COMMA9", "F6.2", "F1", "F2", "F1", "A1", "A30", "A3", "EDATE10",
        ],
        "edges" => vec![
            "F17",
            "F20",
            "F8.2",
            "F8.2",
            "A8",
            "A9",
            "A255",
            "A256",
            "A600",
            "DATE11",
            "DATETIME24.3",
            "DATETIME20",
            "DATETIME27.6",
            "TIME13.3",
            "MOYR8",
            "QYR8",
            "F8",
            "DATE11",
            "F8",
            "F8",
            "F8",
            "F8",
            "F8",
            "F8",
            "DATE11",
            "F8",
            "F8",
            "F8",
            "F8",
            "F8",
            "F8",
            "F8",
        ],
        other => panic!("no formats are listed for {other}"),
    }
}

/// The level of each variable as the file should name it: of a category by its order, of
/// any other column the level it carries, and otherwise nominal for a text and scale for a
/// number.
fn measure_of(table: &Table, column: &str) -> &'static str {
    let data = table.column(column).unwrap();
    match (data.ty(), data.metadata().get(MetadataKey::Measure)) {
        (ColumnType::Category, _) if data.is_ordered() => "ordinal",
        (ColumnType::Category, _) => "nominal",
        (_, Some("nominal")) => "nominal",
        (_, Some("ordinal")) => "ordinal",
        (_, Some("scale")) => "scale",
        (ColumnType::Str, _) => "nominal",
        _ => "scale",
    }
}

/// What a file holds otherwise than its frame, as the writer says it.
fn said(table: &Table) -> Departures {
    check(table).unwrap()
}

fn found_number(text: &str) -> f64 {
    match text {
        "Inf" => f64::INFINITY,
        "-Inf" => f64::NEG_INFINITY,
        text => text.parse().unwrap(),
    }
}

/// A value as `haven` gives it, as what the file holds: a day in days since 1970, and a
/// moment in seconds since 1970.
fn found_by_haven(class: &str, text: bool, value: &Json) -> Held {
    let Some(value) = value.as_str() else {
        return Held::Missing;
    };
    if text {
        return Held::Text(value.to_owned());
    }
    let x = found_number(value);
    match class {
        "Date" => number((x + DAYS as f64) * 86_400.0),
        "POSIXct" => number(x + SECONDS),
        "hms" | "numeric" | "haven_labelled" | "haven_labelled_spss" => number(x),
        other => panic!("a variable of class {other}"),
    }
}

fn found_plain(text: bool, value: &Json) -> Held {
    match value.as_str() {
        None => Held::Missing,
        Some(value) if text => Held::Text(value.to_owned()),
        Some(value) => number(found_number(value)),
    }
}

fn texts(list: &Json) -> Vec<&str> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect()
}

/// The names of the variables a `.sav` is asked of `foreign` for: every one but the texts
/// wider than 255 bytes.
fn narrow(file: &str, names: &[String]) -> Vec<String> {
    names
        .iter()
        .zip(formats(file))
        .filter(|(_, format)| {
            format
                .strip_prefix('A')
                .and_then(|width| width.parse::<usize>().ok())
                .is_none_or(|width| width <= 255)
        })
        .map(|(name, _)| name.clone())
        .collect()
}

#[test]
fn each_kept_file_is_the_bytes_the_writer_gives_now() {
    for (file, table) in reference_files() {
        let now = sav_bytes(&table, file.ends_with(".zsav")).unwrap();
        assert!(
            now == kept(file),
            "{file} is not what is written now: run `cargo run -p xtask -- export-samples`"
        );
    }
}

#[test]
fn haven_reads_each_spss_file_zeff_wrote_value_by_value() {
    let reference = r_reference();
    let mut compared = 0usize;
    for (file, table) in reference_files() {
        let before = compared;
        let read = &reference["files"][file]["haven"];
        let said = said(&table);
        let names = spss_names(table.names());
        assert_eq!(texts(&read["names"]), names, "{file}");
        assert_eq!(
            read["rows"].as_u64().unwrap() as usize,
            table.rows(),
            "{file}"
        );
        for ((column, name), format) in table.names().iter().zip(&names).zip(formats(file)) {
            let variable = &read["variables"][name];
            let at = format!("{file}, {column}");
            let text = as_text(&table, column);
            assert_eq!(variable["text"].as_bool().unwrap(), text, "{at}");
            // `haven` writes the decimals of a format of whole numbers.
            let their_format = variable["format"].as_str().unwrap();
            assert_eq!(
                their_format.strip_suffix(".0").unwrap_or(their_format),
                format,
                "{at}"
            );
            assert_eq!(
                variable["label"].as_str().unwrap(),
                label_of(&table, column),
                "{at}"
            );
            let expected_labels = labels(&table, column);
            let their_labels: Vec<(Held, String)> = variable["labels"]
                .as_array()
                .unwrap()
                .iter()
                .map(|pair| {
                    (
                        found_plain(text, &pair["code"]),
                        pair["label"].as_str().unwrap().to_owned(),
                    )
                })
                .collect();
            assert_eq!(their_labels, expected_labels, "{at}");
            let expected_declared = declared(&table, column, &said);
            let their_declared = Declared {
                values: variable["missing_values"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|value| found_plain(text, value))
                    .collect(),
                range: match texts(&variable["missing_range"])[..] {
                    [] => None,
                    [low, high] => Some((found_number(low), found_number(high))),
                    _ => panic!("{at}: a range of other than two ends"),
                },
            };
            assert_eq!(their_declared, expected_declared, "{at}");
            let class = variable["class"].as_str().unwrap();
            let expected_class = if format.starts_with("DATETIME") {
                "POSIXct"
            } else if format.contains("DATE") {
                "Date"
            } else if format.starts_with("TIME") {
                "hms"
            } else if expected_declared != Declared::default() {
                "haven_labelled_spss"
            } else if !expected_labels.is_empty() {
                "haven_labelled"
            } else if text {
                "character"
            } else {
                "numeric"
            };
            assert_eq!(class, expected_class, "{at}");
            let values = variable["values"].as_array().unwrap();
            assert_eq!(values.len(), table.rows(), "{at}");
            for (row, value) in values.iter().enumerate() {
                let expected = held(&table, column, row);
                // The largest number and the lowest are missing values to `haven`.
                let expected = if expected == number(f64::MAX) || expected == number(lowest()) {
                    Held::Missing
                } else {
                    expected
                };
                assert_eq!(
                    found_by_haven(class, text, value),
                    expected,
                    "{at}, row {}",
                    row + 1
                );
            }
            compared += 5 + values.len();
        }
        if compared > before {
            zeff_validation::check("save", "r/sav_save.json", &format!("{file}, as haven reads it")).agreed(
                "what R's haven reads from an SPSS file Zeff wrote: each number bit for bit, text, dates, times and spans of time, the display formats, the labels of variables and of values, the values and the range declared missing, and the departures the note names",
                compared - before,
            );
        }
    }
    assert_eq!(compared, 1_336, "the comparisons with haven");
}

#[test]
fn foreign_reads_each_sav_file_zeff_wrote_value_by_value() {
    let reference = r_reference();
    let mut compared = 0usize;
    for (file, table) in reference_files() {
        let before = compared;
        let read = &reference["files"][file]["foreign"];
        if file.ends_with(".zsav") {
            assert!(read.is_null(), "{file}: foreign reads no .zsav");
            continue;
        }
        let said = said(&table);
        let names = spss_names(table.names());
        assert_eq!(
            read["rows"].as_u64().unwrap() as usize,
            table.rows(),
            "{file}"
        );
        // Every variable is among those `foreign` finds, a wide text as its first piece.
        let found = texts(&read["names"]);
        for name in &names {
            assert!(found.contains(&name.as_str()), "{file}: {name}");
        }
        let asked = narrow(file, &names);
        assert_eq!(
            read["variables"].as_object().unwrap().len(),
            asked.len(),
            "{file}"
        );
        for (column, name) in table.names().iter().zip(&names) {
            if !asked.contains(name) {
                continue;
            }
            let variable = &read["variables"][name];
            let at = format!("{file}, {column}");
            let text = as_text(&table, column);
            assert_eq!(
                variable["label"].as_str().unwrap(),
                label_of(&table, column),
                "{at}"
            );
            // What a text wider than eight bytes declares missing, `foreign` leaves unread.
            let wide = text
                && table
                    .column(column)
                    .unwrap()
                    .as_strs()
                    .into_iter()
                    .flatten()
                    .flatten()
                    .any(|value| value.len() > 8);
            let declared = if wide {
                Declared::default()
            } else {
                declared(&table, column, &said)
            };
            let ends = |low: f64, high: f64| match (low.is_finite(), high.is_finite()) {
                (true, true) => ("range", vec![number(low), number(high)]),
                (false, true) => ("low", vec![number(high)]),
                (true, false) => ("high", vec![number(low)]),
                (false, false) => panic!("{at}: a range with no end"),
            };
            let (kind, values) = match (declared.range, declared.values.len()) {
                (None, 0) => ("none".to_owned(), Vec::new()),
                (None, n) => (["one", "two", "three"][n - 1].to_owned(), declared.values),
                (Some((low, high)), 0) => {
                    let (kind, ends) = ends(low, high);
                    (kind.to_owned(), ends)
                }
                (Some((low, high)), _) => {
                    let (kind, mut ends) = ends(low, high);
                    ends.extend(declared.values);
                    (format!("{kind}+1"), ends)
                }
            };
            assert_eq!(variable["missing_type"].as_str().unwrap(), kind, "{at}");
            let theirs: Vec<Held> = variable["missing_values"]
                .as_array()
                .unwrap()
                .iter()
                .map(|value| found_plain(text, value))
                .collect();
            assert_eq!(theirs, values, "{at}");
            let values = variable["values"].as_array().unwrap();
            assert_eq!(values.len(), table.rows(), "{at}");
            for (row, value) in values.iter().enumerate() {
                assert_eq!(
                    found_plain(text, value),
                    held(&table, column, row),
                    "{at}, row {}",
                    row + 1
                );
            }
            compared += 3 + values.len();
        }
        if compared > before {
            zeff_validation::check("save", "r/sav_save.json", &format!("{file}, as foreign reads it")).agreed(
                "what R's foreign, a reader written apart from haven's, reads from an SPSS file Zeff wrote: each number bit for bit, text of up to 255 bytes, the labels of variables, and what each variable declares missing",
                compared - before,
            );
        }
    }
    assert_eq!(compared, 582, "the comparisons with foreign");
}

/// The reader of step 8 reads each file Zeff wrote: every value, label, value label, missing
/// code, format and level is what was written, a `.zsav` gives the table its `.sav` gives,
/// and what is read is written again as the same bytes.
#[test]
fn the_reader_reads_each_file_zeff_wrote_as_it_was_written() {
    let mut tables: std::collections::HashMap<String, Table> = std::collections::HashMap::new();
    for (file, table) in reference_files() {
        let bytes = kept(file);
        let read = sav_read::read(&bytes, None)
            .unwrap_or_else(|e| panic!("{file}: {e:?}"))
            .table;
        let said = said(&table);
        let names = spss_names(table.names());
        assert_eq!(read.names(), names, "{file}");
        assert_eq!(read.rows(), table.rows(), "{file}");
        for ((column, name), format) in table.names().iter().zip(&names).zip(formats(file)) {
            let at = format!("{file}, {column}");
            let back = read.column(name).unwrap();
            for row in 0..table.rows() {
                assert_eq!(
                    held(&read, name, row),
                    held(&table, column, row),
                    "{at}, row {}",
                    row + 1
                );
            }
            assert_eq!(label_of(&read, name), label_of(&table, column), "{at}");
            assert_eq!(labels(&read, name), labels(&table, column), "{at}");
            assert_eq!(
                declared_of(&read, name),
                declared(&table, column, &said),
                "{at}"
            );
            assert_eq!(
                back.metadata().get(MetadataKey::Format),
                Some(format),
                "{at}"
            );
            assert_eq!(
                back.metadata().get(MetadataKey::Measure),
                Some(measure_of(&table, column)),
                "{at}"
            );
            // The kind of the column read: the kind written, but for those the writer or
            // the format names otherwise.
            let written = table.column(column).unwrap().ty();
            let expected = match written {
                _ if said.read_as_category.contains(column) => ColumnType::Category,
                _ if said.no_levels.contains(column) => ColumnType::Int,
                ColumnType::Bool => ColumnType::Int,
                ColumnType::Int if column == "beyond" => ColumnType::Float,
                ColumnType::Opaque(Opaque::Period(Frequency::Year)) => ColumnType::Int,
                ColumnType::Opaque(Opaque::Period(Frequency::Day)) => ColumnType::Date,
                kind => kind,
            };
            assert_eq!(back.ty(), expected, "{at}");
            if written == ColumnType::Category && back.ty() == ColumnType::Category {
                let before = table.column(column).unwrap();
                assert_eq!(back.levels(), before.levels(), "{at}");
                assert_eq!(back.is_ordered(), before.is_ordered(), "{at}");
            }
        }
        let again = sav_bytes(&read, file.ends_with(".zsav")).unwrap();
        assert!(
            again == bytes,
            "{file}: a second writing differs from the first"
        );
        let (stem, _) = file.split_once('.').unwrap();
        if let Some(other) = tables.insert(stem.to_owned(), read.clone()) {
            for ((name, a), (_, b)) in other.columns().zip(read.columns()) {
                assert_eq!(
                    a, b,
                    "{stem}: {name} differs between the .sav and the .zsav"
                );
            }
        }
    }
    // The table of a survey is read back as it was written, whole.
    let survey = zeff_data::spss::survey();
    for ((name, before), (_, after)) in survey.columns().zip(tables["survey"].columns()) {
        assert_eq!(before, after, "survey, {name}");
    }
}

#[test]
fn the_writer_names_what_each_file_holds_otherwise() {
    let own = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
    let counted = |pairs: &[(&str, usize)]| {
        pairs
            .iter()
            .map(|(name, n)| ((*name).to_owned(), *n))
            .collect::<Vec<_>>()
    };
    let files = reference_files();
    let of = |file: &str| said(&files.iter().find(|(name, _)| *name == file).unwrap().1);
    assert_eq!(of("survey.sav"), Departures::default());
    assert_eq!(of("empty.sav"), Departures::default());
    let sample = Departures {
        not_held: counted(&[("x", 1)]),
        missing_text: counted(&[("note", 1)]),
        blanks_lost: counted(&[("note", 1)]),
        datetimes: own(&["at"]),
        moments_inexact: counted(&[("at", 3)]),
        ..Departures::default()
    };
    assert_eq!(of("sample.sav"), sample);
    assert_eq!(
        of("described.sav"),
        Departures {
            category_settings: own(&["level"]),
            panel: true,
            ..sample
        }
    );
    let long_name = format!("a_name_of_seventy_bytes_{}", "é".repeat(23));
    assert_eq!(
        of("edges.sav"),
        Departures {
            renamed: vec![
                ("by".to_owned(), "by_".to_owned()),
                ("a name".to_owned(), "a_name".to_owned()),
                ("A_NAME".to_owned(), "A_NAME_2".to_owned()),
                ("1st".to_owned(), "v1st".to_owned()),
                (
                    long_name.clone(),
                    format!("a_name_of_seventy_bytes_{}", "é".repeat(20))
                ),
            ],
            not_held: counted(&[("real", 3)]),
            inexact: counted(&[("beyond", 4)]),
            missing_text: counted(&[("text_8", 1), ("text_255", 1)]),
            blanks_lost: counted(&[("text_8", 1)]),
            datetimes: own(&["moment", "second", "micro"]),
            moments_inexact: counted(&[("micro", 5)]),
            out_of_calendar: counted(&[("day", 1)]),
            period_days: own(&["daily"]),
            period_years: own(&["year"]),
            labels_cut: own(&["rated"]),
            value_labels_dropped: own(&["rated", "dated"]),
            category_settings: own(&["contrasted"]),
            recoded: Vec::new(),
            no_levels: own(&["levelless"]),
            missing_codes: own(&["four_codes", "code_in_use"]),
            read_as_category: own(&["every_value_labelled"]),
            panel: false,
        }
    );
}
