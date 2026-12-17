//! How the tests against R's `arrow` hold a frame of Zeff to R's description of it (release
//! 0.11.0, steps 18 and 19). `tests/reference/r/arrow_describe.R` describes every column the
//! same way, whichever side wrote the file and whether it is an Arrow or a Parquet file: the
//! Zeff type, and the values as text (numbers to 15 significant digits, a timestamp and a
//! duration as whole microseconds, a list and a binary value by their lengths, a record by
//! the number of its fields). The functions here describe Zeff's frame the same way and
//! compare value by value.

use serde_json::Value as Json;
use zeff_columns::{Column, ColumnType, Opaque, Table, Value};

/// The length a summary of an opaque value prints, as the reference writes it.
fn bytes_summary(length: u64) -> String {
    if length < 1000 {
        format!("<bytes {length} B>")
    } else {
        format!("<bytes {:.1} kB>", length as f64 / 1000.0)
    }
}

/// Holds one column of a frame to its description, and gives the number of values compared.
pub fn compare_column(file: &str, column: &Column, described: &Json) -> usize {
    let name = described["name"].as_str().unwrap();
    let mut compared = compare_values(file, column, described);
    if let Some(levels) = described.get("levels") {
        let levels: Vec<&str> = levels
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l.as_str().unwrap())
            .collect();
        assert_eq!(column.levels(), Some(levels.clone()), "{file}, {name}");
        assert_eq!(
            column.is_ordered(),
            described["ordered"].as_bool().unwrap(),
            "{file}, {name}"
        );
        compared += levels.len() + 1;
    }
    compared
}

/// Holds the type and the values of one column to its description, and gives the number of
/// values compared. The levels of a category are left to the caller.
#[allow(dead_code)] // Each test program compiles this file, and not every one calls it.
pub fn compare_values(file: &str, column: &Column, described: &Json) -> usize {
    let name = described["name"].as_str().unwrap();
    let at = |row: usize| format!("{file}, column {name}, row {}", row + 1);
    let kind = described["kind"].as_str().unwrap();
    assert_eq!(column.ty().name(), kind, "{file}, column {name}");
    let values = described["values"].as_array().unwrap();
    assert_eq!(column.len(), values.len(), "{file}, column {name}");
    let durations: Option<Vec<Option<i64>>> = column.as_durations().map(Iterator::collect);
    for (row, expected) in values.iter().enumerate() {
        let actual = column.get(row).unwrap();
        let Some(expected) = expected.as_str() else {
            assert_eq!(actual, Value::Na, "{}", at(row));
            continue;
        };
        match actual {
            Value::Na => panic!("{}: NA, and R holds {expected}", at(row)),
            Value::Bool(b) => assert_eq!(b.to_string(), expected, "{}", at(row)),
            Value::Int(i) => assert_eq!(i.to_string(), expected, "{}", at(row)),
            Value::Float(x) => {
                let r: f64 = match expected {
                    "Inf" => f64::INFINITY,
                    "-Inf" => f64::NEG_INFINITY,
                    text => text.parse().unwrap(),
                };
                // The reference holds 15 significant digits.
                assert!(
                    x == r || ((x - r) / r).abs() < 1e-14,
                    "{}: {x} and {r}",
                    at(row)
                );
            }
            Value::Str(s) => assert_eq!(s, expected, "{}", at(row)),
            Value::Category(label) => assert_eq!(label, expected, "{}", at(row)),
            Value::Date(d) => {
                assert_eq!(zeff_dates::format_iso_date(d), expected, "{}", at(row))
            }
            Value::DateTime(t) => assert_eq!(t.to_string(), expected, "{}", at(row)),
            Value::Opaque(summary) => match column.ty() {
                ColumnType::Opaque(Opaque::Duration) => {
                    let micros = durations.as_ref().unwrap()[row].unwrap();
                    assert_eq!(micros.to_string(), expected, "{}", at(row));
                }
                ColumnType::Opaque(Opaque::List) => {
                    assert_eq!(summary, format!("<list {expected}>"), "{}", at(row))
                }
                ColumnType::Opaque(Opaque::Record) => {
                    assert_eq!(summary, format!("<record {expected}>"), "{}", at(row))
                }
                ColumnType::Opaque(Opaque::Bytes) => assert_eq!(
                    summary,
                    bytes_summary(expected.parse().unwrap()),
                    "{}",
                    at(row)
                ),
                other => panic!("{}: no description of {}", at(row), other.name()),
            },
        }
    }
    values.len()
}

/// Holds a frame to its description, column by column, and gives the values compared.
#[allow(dead_code)] // Each test program compiles this file, and not every one calls it.
pub fn compare_table(file: &str, table: &Table, described: &Json) -> usize {
    assert_eq!(
        table.rows() as u64,
        described["rows"].as_u64().unwrap(),
        "{file}"
    );
    let columns = described["columns"].as_array().unwrap();
    let names: Vec<&str> = columns
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(table.names(), names, "{file}");
    columns
        .iter()
        .map(|c| compare_column(file, table.column(c["name"].as_str().unwrap()).unwrap(), c))
        .sum()
}

#[allow(dead_code)] // Each test program compiles this file, and not every one calls it.
pub fn texts(json: &Json) -> Vec<&str> {
    json.as_array()
        .unwrap_or_else(|| panic!("{json} is not an array"))
        .iter()
        .map(|text| text.as_str().unwrap())
        .collect()
}

/// The levels the rows of a category hold, in the order they are met: what a Parquet file's
/// own dictionary has.
#[allow(dead_code)]
pub fn levels_met(column: &Column) -> Vec<&str> {
    let levels = column.levels().unwrap();
    let mut met: Vec<i32> = Vec::new();
    for code in column.as_codes().unwrap().flatten() {
        if !met.contains(&code) {
            met.push(code);
        }
    }
    met.iter().map(|code| levels[*code as usize]).collect()
}

/// Holds what a reader parsed from the file's key `zeff.columns` to the columns of the frame,
/// and gives the number of keys compared.
#[allow(dead_code)]
pub fn compare_keys(file: &str, table: &Table, by_column: &Json) -> usize {
    let by_column = by_column.as_object().unwrap();
    let names: Vec<&str> = by_column.keys().map(String::as_str).collect();
    let mut expected = table.names().to_vec();
    // `serde_json` gives an object's keys in the order of their text.
    expected.sort();
    assert_eq!(names, expected, "{file}");
    let mut compared = 0;
    for (name, column) in table.columns() {
        let keys = by_column[name].as_object().unwrap();
        let mut expected: Vec<(String, Json)> = vec![(
            "type".to_string(),
            Json::from(column.ty().declaration().extension_name),
        )];
        if let Some(levels) = column.levels() {
            expected.push(("levels".to_string(), Json::from(levels)));
        }
        if let Some(info) = column.category_info() {
            expected.push(("ordered".to_string(), Json::from(info.ordered)));
            expected.push(("contrast".to_string(), Json::from(info.contrast.as_str())));
        }
        for (key, value) in column.metadata().iter() {
            let value = match column.metadata().value_labels() {
                // Value labels are an object of code to label.
                Some(pairs) if key.as_str() == "value_labels" => Json::Object(
                    pairs
                        .into_iter()
                        .map(|(code, label)| (code, Json::from(label)))
                        .collect(),
                ),
                _ => Json::from(value),
            };
            expected.push((key.as_str().to_string(), value));
        }
        assert_eq!(
            keys.len(),
            expected.len(),
            "{file}, column {name}: {keys:?}"
        );
        for (key, value) in expected {
            assert_eq!(keys.get(&key), Some(&value), "{file}, column {name}, {key}");
            compared += 1;
        }
    }
    compared
}
