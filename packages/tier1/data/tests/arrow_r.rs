//! Arrow files against R's `arrow` (testing handbook, section 1.1, "Storage round trips";
//! release 0.11.0, step 18): R reads what Zeff wrote, and Zeff reads what R wrote.
//!
//! `tests/reference/r/arrow_files.R` describes every column the same way whichever side wrote
//! it: the Zeff type, and the values as text (numbers to 15 significant digits, a timestamp
//! and a duration as whole microseconds, a list and a binary value by their lengths, a record
//! by the number of its fields). This file describes Zeff's frame the same way and compares
//! value by value. The files R wrote are the kept copies of `tests/reference/r/arrow_files/`.

use serde_json::Value as Json;
use zeff_columns::{Column, ColumnType, Opaque, Table, Value};
use zeff_data::arrow::{ArrowFile, arrow_bytes, opaque_edge, sample};
use zeff_data::reader::{FileRead, Place, ReadOptions, Reader};
use zeff_diagnostics::Span;
use zeff_testkit::root;

/// The reference file of this file, as the validation record names it.
const REFERENCE: &str = "r/arrow_files.json";

fn r_reference() -> Json {
    let path = root().join("tests/reference/r/arrow_files.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

/// A file R wrote, read as `import` reads it.
fn read(name: &str) -> FileRead {
    let path = root().join("tests/reference/r/arrow_files").join(name);
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let place = Place {
        path: name,
        span: Span::new(0, 0),
        file: "scripts/main.zeff",
    };
    ArrowFile
        .read(&bytes, &ReadOptions::default(), &place)
        .unwrap_or_else(|d| panic!("{name}: {}", d.message))
}

/// The length a summary of an opaque value prints, as the reference writes it.
fn bytes_summary(length: u64) -> String {
    if length < 1000 {
        format!("<bytes {length} B>")
    } else {
        format!("<bytes {:.1} kB>", length as f64 / 1000.0)
    }
}

/// Holds one column of a frame to its description, and gives the number of values compared.
fn compare_column(file: &str, column: &Column, described: &Json) -> usize {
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
    let mut compared = values.len();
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

/// Holds a frame to its description, column by column, and gives the values compared.
fn compare_table(file: &str, table: &Table, described: &Json) -> usize {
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

#[test]
fn r_reads_the_frames_zeff_wrote() {
    let reference = r_reference();
    for (name, table, file) in [
        ("sample", sample(), "tests/reference/exports/sample.arrow"),
        ("opaque", opaque_edge(), "tests/datasets/opaque.arrow"),
    ] {
        // The file R read is the frame as `save` writes it.
        let kept = std::fs::read(root().join(file)).unwrap();
        assert_eq!(arrow_bytes(&table).unwrap(), kept, "{file}");
        let described = &reference["from_zeff"][name];
        let compared = compare_table(file, &table, described);
        // The panel declaration is in the file's own metadata, where R finds it.
        let panel: Vec<&str> = described["panel"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p.as_str().unwrap())
            .collect();
        match &table.metadata().panel {
            Some((unit, time)) => assert_eq!(panel, [unit.as_str(), time.as_str()], "{file}"),
            None => assert!(panel.is_empty(), "{file}"),
        }
        zeff_validation::check("save", REFERENCE, name).agreed(
            "the values, types, levels and panel declaration R's arrow reads from an Arrow file Zeff wrote",
            compared + panel.len(),
        );
    }
}

#[test]
fn zeff_reads_the_frame_r_wrote_packed_plain_and_as_a_stream() {
    let reference = r_reference();
    let described = &reference["frame"];
    for file in reference["frame_files"].as_array().unwrap() {
        let file = file.as_str().unwrap();
        let read = read(file);
        let compared = compare_table(file, &read.table, described);
        let notes: Vec<&str> = read.messages.iter().map(|m| m.message.as_str()).collect();
        // What R holds beside the values is what the notes say: the `NaN` of a column, which
        // Zeff reads as `NA`, and a time zone that is not UTC.
        let mut expected: Vec<String> = Vec::new();
        for column in described["columns"].as_array().unwrap() {
            let name = column["name"].as_str().unwrap();
            match column.get("nan").and_then(Json::as_u64) {
                None | Some(0) => {}
                Some(1) => expected.push(format!("1 value of {name} read as NA from NaN")),
                Some(n) => expected.push(format!("{n} values of {name} read as NA from NaN")),
            }
            if let Some(zone) = column.get("zone").and_then(Json::as_str)
                && zone != "UTC"
            {
                expected.push(format!(
                    "{name} holds times of the zone {zone}. The instants are kept, and are shown in UTC"
                ));
            }
        }
        assert_eq!(notes, expected, "{file}");
        assert_eq!(
            read.note,
            format!(
                "{file} read as Arrow: 7 rows × 13 variables, types as the file gives them. The file carries 2 categories"
            )
        );
        zeff_validation::check("import", REFERENCE, file).agreed(
            "the values, types and levels of a data frame of every R type, written by R's arrow",
            compared + expected.len(),
        );
    }
}

#[test]
fn zeff_reads_the_arrow_types_r_has_no_vector_for() {
    let reference = r_reference();
    let described = &reference["types"];
    let read = read("r_types.arrow");
    let compared = compare_table("r_types.arrow", &read.table, described);
    let notes: Vec<&str> = read.messages.iter().map(|m| m.message.as_str()).collect();
    assert_eq!(
        notes,
        [
            "dec is a fixed-point decimal in the file and is read as Float, each value as the nearest one",
            "tod is a time of day, which is read as text such as \"09:30:00\"",
        ]
    );
    zeff_validation::check("import", REFERENCE, "r_types.arrow").agreed(
        "the values of fifteen Arrow types made by casting in R, each read as its Zeff type",
        compared,
    );
}

#[test]
fn zeff_reads_a_file_of_several_record_batches() {
    let reference = r_reference();
    let chunks = &reference["chunks"];
    let table = read("r_chunks.arrow").table;
    assert_eq!(table.rows() as u64, chunks["rows"].as_u64().unwrap());
    let ids: Vec<i64> = table
        .column("id")
        .unwrap()
        .as_ints()
        .unwrap()
        .map(Option::unwrap)
        .collect();
    assert_eq!(ids.iter().sum::<i64>(), chunks["sum_id"].as_i64().unwrap());
    // The rows are in the file's order across the batches.
    assert!(ids.iter().enumerate().all(|(i, id)| *id == i as i64 + 1));
    let x: Vec<f64> = table
        .column("x")
        .unwrap()
        .as_floats()
        .unwrap()
        .map(Option::unwrap)
        .collect();
    let mean = x.iter().sum::<f64>() / x.len() as f64;
    let r_mean: f64 = chunks["mean_x"].as_str().unwrap().parse().unwrap();
    assert!(
        ((mean - r_mean) / r_mean).abs() < 1e-13,
        "{mean} and {r_mean}"
    );
    // The levels are one set for the whole column, the level no row has among them.
    let g = table.column("g").unwrap();
    let levels: Vec<&str> = chunks["levels"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l.as_str().unwrap())
        .collect();
    assert_eq!(g.levels(), Some(levels.clone()));
    let mut counts = vec![0u64; levels.len()];
    for code in g.as_codes().unwrap().flatten() {
        counts[code as usize] += 1;
    }
    let r_counts: Vec<u64> = chunks["counts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_u64().unwrap())
        .collect();
    assert_eq!(counts, r_counts);
    let w = table.column("w").unwrap();
    assert_eq!(
        w.get(w.len() - 1),
        Some(Value::Str(chunks["last_w"].as_str().unwrap()))
    );
    zeff_validation::check("import", REFERENCE, "r_chunks.arrow").agreed(
        "the rows, their order, a sum, a mean and the counts by level of a file R wrote in four record batches",
        4 + levels.len() + counts.len(),
    );
}
