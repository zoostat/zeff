//! Parquet files against R's `arrow` (testing handbook, section 1.1, "Storage round trips";
//! release 0.11.0, step 19): Zeff reads what R wrote, to the frame R itself reads.
//!
//! `tests/reference/r/parquet_files.R` writes the files, which are the kept copies of
//! `tests/reference/r/parquet_files/`, and describes what R reads from each as
//! `tests/described` says. Each test reads a file as `import` reads it and compares value by
//! value.

mod described;

use described::compare_table;
use serde_json::Value as Json;
use zeff_columns::Value;
use zeff_data::parquet::ParquetFile;
use zeff_data::reader::{Asked, FileRead, Place, ReadOptions, Reader};
use zeff_diagnostics::{Diagnostic, Span};
use zeff_testkit::root;

/// The reference file of this file, as the validation record names it.
const REFERENCE: &str = "r/parquet_files.json";

fn r_reference() -> Json {
    let path = root().join("tests/reference/r/parquet_files.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

fn bytes_of(name: &str) -> Vec<u8> {
    let path = root().join("tests/reference/r/parquet_files").join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// A file R wrote, read as `import` reads it, or the refusal.
fn try_read(name: &str, columns: Option<&[&str]>) -> Result<FileRead, Box<Diagnostic>> {
    let place = Place {
        path: name,
        span: Span::new(0, 0),
        file: "scripts/main.zeff",
    };
    let options = ReadOptions {
        columns: columns.map(|names| Asked {
            names: names.iter().map(|n| (*n).to_owned()).collect(),
            span: Span::new(0, 0),
        }),
        ..ReadOptions::default()
    };
    ParquetFile.read(&bytes_of(name), &options, &place)
}

fn read(name: &str) -> FileRead {
    try_read(name, None).unwrap_or_else(|d| panic!("{name}: {}", d.message))
}

/// The notes R's description of a frame leads one to expect: the `NaN` of a column, which
/// Zeff reads as `NA`, and a time zone that is not UTC.
fn notes_expected(described: &Json) -> Vec<String> {
    let mut expected = Vec::new();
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
    expected
}

#[test]
fn zeff_reads_the_frame_r_wrote_in_each_packing_and_both_versions() {
    let reference = r_reference();
    let frames = reference["frames"].as_object().unwrap();
    // The five packings R's arrow writes, the first version of the format, values without
    // dictionaries, and the old 96-bit timestamps.
    assert_eq!(frames.len(), 8);
    for (file, described) in frames {
        let read = read(file);
        let compared = compare_table(file, &read.table, described);
        let notes: Vec<&str> = read.messages.iter().map(|m| m.message.as_str()).collect();
        // A 96-bit timestamp has no zone of its own, and R reads the column back without
        // one. Zeff reads the zone from the Arrow schema the writer kept in the file, as it
        // does for the other files, so its notes are those of the frame as R wrote it.
        let mut expected = notes_expected(if file == "r_frame_int96.parquet" {
            &frames["r_frame_snappy.parquet"]
        } else {
            described
        });
        // Written without dictionaries, the file has no levels for its two factors. R reads
        // back the values met in the order met, and says nothing: `f` has lost the level
        // `mid`, and `o` is ordered lo < hi < mid. Zeff reads the same levels, which
        // `compare_table` has held it to, and says so of each column.
        if file == "r_frame_no_dictionary.parquet" {
            for (at, name) in [(1, "f"), (2, "o")] {
                expected.insert(
                    at,
                    format!(
                        "the file keeps the values of {name} without its levels. The levels are the values met, in the order they are met"
                    ),
                );
            }
        }
        assert_eq!(notes, expected, "{file}");
        assert_eq!(
            read.note,
            format!(
                "{file} read as Parquet: 7 rows × 13 variables, types as the file gives them. The file carries 2 categories"
            )
        );
        zeff_validation::check("import", REFERENCE, file).agreed(
            "the values, types and levels of a data frame of every R type, written as Parquet by R's arrow",
            compared + expected.len(),
        );
    }
    // Each file is packed as its name says, which the footer tells without the data.
    for (file, packing) in [
        ("r_frame_snappy.parquet", vec!["Snappy"]),
        ("r_frame_gzip.parquet", vec!["gzip"]),
        ("r_frame_zstd.parquet", vec!["zstd"]),
        ("r_frame_lz4.parquet", vec!["LZ4"]),
        ("r_frame_plain.parquet", vec![]),
    ] {
        let facts = zeff_columns::parquet::facts(&bytes_of(file)).unwrap();
        assert_eq!(facts.packed_with, packing, "{file}");
        assert_eq!(facts.rows, 7, "{file}");
        assert_eq!(facts.columns.len(), 13, "{file}");
        assert!(
            facts
                .written_by
                .as_deref()
                .is_some_and(|by| by.starts_with("parquet-cpp-arrow")),
            "{file}: {:?}",
            facts.written_by
        );
    }
}

#[test]
fn zeff_reads_the_parquet_types_r_has_no_vector_for() {
    let reference = r_reference();
    let described = &reference["types"];
    let read = read("r_types.parquet");
    let compared = compare_table("r_types.parquet", &read.table, described);
    let notes: Vec<&str> = read.messages.iter().map(|m| m.message.as_str()).collect();
    assert_eq!(
        notes,
        [
            "dec is a fixed-point decimal in the file and is read as Float, each value as the nearest one",
            "tod is a time of day, which is read as text such as \"09:30:00\"",
        ]
    );
    zeff_validation::check("import", REFERENCE, "r_types.parquet").agreed(
        "the values of fourteen Arrow types made by casting in R and written as Parquet, each read as its Zeff type",
        compared,
    );
}

#[test]
fn zeff_reads_a_file_of_several_row_groups() {
    let reference = r_reference();
    let groups = &reference["groups"];
    assert_eq!(groups["row_groups"].as_u64(), Some(4));
    let table = read("r_groups.parquet").table;
    assert_eq!(table.rows() as u64, groups["rows"].as_u64().unwrap());
    let ids: Vec<i64> = table
        .column("id")
        .unwrap()
        .as_ints()
        .unwrap()
        .map(Option::unwrap)
        .collect();
    assert_eq!(ids.iter().sum::<i64>(), groups["sum_id"].as_i64().unwrap());
    // The rows are in the file's order across the row groups.
    assert!(ids.iter().enumerate().all(|(i, id)| *id == i as i64 + 1));
    let x: Vec<f64> = table
        .column("x")
        .unwrap()
        .as_floats()
        .unwrap()
        .map(Option::unwrap)
        .collect();
    let mean = x.iter().sum::<f64>() / x.len() as f64;
    let r_mean: f64 = groups["mean_x"].as_str().unwrap().parse().unwrap();
    assert!(
        ((mean - r_mean) / r_mean).abs() < 1e-13,
        "{mean} and {r_mean}"
    );
    // The levels are one set for the whole column, the level no row has among them.
    let g = table.column("g").unwrap();
    let levels: Vec<&str> = groups["levels"]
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
    let r_counts: Vec<u64> = groups["counts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_u64().unwrap())
        .collect();
    assert_eq!(counts, r_counts);
    let w = table.column("w").unwrap();
    assert_eq!(
        w.get(w.len() - 1),
        Some(Value::Str(groups["last_w"].as_str().unwrap()))
    );
    zeff_validation::check("import", REFERENCE, "r_groups.parquet").agreed(
        "the rows, their order, a sum, a mean and the counts by level of a file R wrote in four row groups, packed with zstd",
        4 + levels.len() + counts.len(),
    );
}

#[test]
fn the_edge_cases_read_as_r_reads_them() {
    let reference = r_reference();
    let edges = reference["edges"].as_object().unwrap();
    assert_eq!(edges.len(), 4);
    for (file, described) in edges {
        let read = read(file);
        let compared = compare_table(file, &read.table, described);
        zeff_validation::check("import", REFERENCE, file).agreed(
            "an edge case written as Parquet by R's arrow: no rows, every value missing, factors, nested columns",
            compared,
        );
    }
    let edge = zeff_validation::check("import", zeff_validation::STORED, "edge cases");
    // No rows: every column is there with its type.
    let none = read("r_no_rows.parquet").table;
    assert_eq!((none.rows(), none.n_cols()), (0, 13));
    edge.edge(
        "a Parquet file of no rows",
        "the frame has every column with its type, and no rows",
    );
    // Every value missing: the types are the file's, and nothing is guessed.
    let missing = read("r_all_missing.parquet").table;
    let types: Vec<&str> = missing.columns().map(|(_, c)| c.ty().name()).collect();
    assert_eq!(
        types,
        [
            "Int", "Float", "Str", "Bool", "Category", "Date", "DateTime", "List"
        ]
    );
    assert!(
        missing
            .columns()
            .all(|(_, c)| (0..c.len()).all(|row| c.get(row) == Some(Value::Na)))
    );
    edge.edge(
        "a Parquet file whose every value is missing",
        "each column keeps the type the file gives it, and every value is NA",
    );
    // Factors: the level no row has is kept, in the file's order, and text that the writer
    // packed as a dictionary is text.
    let factors = read("r_factors.parquet").table;
    let unused = factors.column("unused").unwrap();
    assert_eq!(unused.levels(), Some(vec!["c", "b", "a"]));
    assert!(!unused.is_ordered());
    assert!(factors.column("ordered").unwrap().is_ordered());
    assert_eq!(factors.column("text").unwrap().ty().name(), "Str");
    // Without dictionaries the file keeps no levels, and the reading says so.
    let plain = read("r_frame_no_dictionary.parquet");
    assert_eq!(
        plain.table.column("o").unwrap().levels(),
        Some(vec!["lo", "hi", "mid"])
    );
    edge.edge(
        "a factor in a Parquet file written without dictionaries, which keeps no levels",
        "a Category of the values met in the order met, as R reads it, with a note that says so",
    );
    edge.edge(
        "a factor with a level no row has, in a Parquet file R wrote",
        "a Category with every level in the file's order. Text the writer packed as a dictionary stays Str",
    );
    // Nested columns are opaque: kept and counted, and not computed on.
    let nested = read("r_nested.parquet").table;
    let types: Vec<&str> = nested.columns().map(|(_, c)| c.ty().name()).collect();
    assert_eq!(types, ["Int", "List", "List", "Record"]);
    edge.edge(
        "nested columns of a Parquet file: lists in lists, records in a list, a list in a record",
        "each is an opaque column, List or Record, printed as a summary",
    );
}

#[test]
fn columns_reads_those_asked_for_in_the_order_asked() {
    let reference = r_reference();
    let wide = &reference["wide"];
    let chosen: Vec<&str> = wide["chosen"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap())
        .collect();
    let read = try_read("r_wide.parquet", Some(&chosen)).unwrap();
    let compared = compare_table("r_wide.parquet", &read.table, &wide["read"]);
    assert_eq!(read.table.names(), chosen);
    assert_eq!(
        read.note,
        "r_wide.parquet read as Parquet: 3 rows × 4 variables of the file's 121, types as the file gives them. These carry no labels, value labels or categories"
    );
    // The same columns of the whole file, to show that the choice changes no value.
    let whole = read_whole_wide();
    for name in &chosen {
        assert_eq!(read.table.column(name), whole.column(name), "{name}");
    }
    zeff_validation::check("import", REFERENCE, "r_wide.parquet").agreed(
        "four of 121 columns of a Parquet file, in the order asked, as R's col_select reads them",
        compared,
    );
    // A name the file does not have is refused, with the nearest name.
    let refused = try_read("r_wide.parquet", Some(&["label", "c12"])).unwrap_err();
    assert_eq!(refused.code, "Z0101");
    assert_eq!(refused.message, "no column `c12` in `r_wide.parquet`");
    let edge = zeff_validation::check("import", zeff_validation::STORED, "edge cases");
    edge.edge(
        "`columns:` names a column the Parquet file does not have",
        "refused, Z0101: no column `c12` in the file, with the nearest name",
    );
}

fn read_whole_wide() -> zeff_columns::Table {
    read("r_wide.parquet").table
}

#[test]
fn the_files_no_frame_can_hold_are_refused_by_what_they_are() {
    let edge = zeff_validation::check("import", zeff_validation::STORED, "edge cases");
    let beyond = try_read("r_beyond.parquet", None).unwrap_err();
    assert_eq!(beyond.code, "Z0606");
    assert_eq!(
        beyond.message,
        "row 2 of `r_beyond.parquet` holds 9223372036854775808 in column `n`, which is beyond an Int"
    );
    edge.edge(
        "a Parquet file with a whole number beyond an Int",
        "refused, Z0606, naming the row, the value and the column",
    );
    let no_type = try_read("r_no_type.parquet", None).unwrap_err();
    assert_eq!(no_type.code, "Z0613");
    assert!(
        no_type.message.starts_with(
            "column `gap` of `r_no_type.parquet` is of a type Zeff has none for: Decimal256"
        ),
        "{}",
        no_type.message
    );
    // The column that cannot be read is left in the file when it is not asked for.
    let without = try_read("r_no_type.parquet", Some(&["id"])).unwrap();
    assert_eq!(without.table.names(), ["id"]);
    edge.edge(
        "a Parquet file with a column of a type Zeff has none for",
        "refused, Z0613, naming the column. With `columns:` naming the others, the file reads",
    );
    // A time finer than a microsecond is cut, so one nanosecond before 1970 stays before it.
    let fine = read("r_fine.parquet");
    let at = fine.table.column("at").unwrap();
    let shown = |row: usize| match at.get(row) {
        Some(Value::DateTime(t)) => zeff_dates::format_iso_datetime(t),
        other => panic!("row {row} is {other:?}"),
    };
    assert_eq!(shown(0), "2024-01-31T09:30:00.123456");
    assert_eq!(at.get(1), Some(Value::Na));
    assert_eq!(shown(2), "1969-12-31T23:59:59.999999");
    let notes: Vec<&str> = fine.messages.iter().map(|m| m.message.as_str()).collect();
    assert_eq!(
        notes,
        ["2 values of at finer than a microsecond were cut to the microsecond"]
    );
    edge.edge(
        "times in nanoseconds in a Parquet file, one of them a nanosecond before 1970",
        "cut to the microsecond with a note: 1969-12-31T23:59:59.999999",
    );
}
