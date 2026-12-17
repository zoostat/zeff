//! What R's `arrow` reads from the Arrow and Parquet files Zeff writes (testing handbook,
//! section 1.1, "Storage round trips"; Engine and Project Specification, section 8.7, "The
//! Zeff Parquet profile"; release 0.11.0, step 20).
//!
//! `tests/reference/r/profile_files.R` reads the four kept files (the sample of every type and
//! the opaque edge-case dataset, each as an Arrow and as a Parquet file) and writes what R
//! holds: every column described as `arrow_describe.R` says, the file's keys, and the columns'
//! keys as R parses them from `zeff.columns`. This file holds Zeff's frame to that, value by
//! value and key by key.
//!
//! R's `arrow` shows no key of a field, so the labels and the levels reach R through the
//! file's key alone. In a Parquet file R's factor has the levels the rows hold, in the order
//! they are met, and is not marked as ordered. The profile's keys have the levels in their
//! order and say whether they are ordered.

mod described;

use described::{compare_column, compare_keys, compare_values, levels_met, texts};
use serde_json::Value as Json;
use zeff_columns::ColumnType;
use zeff_data::arrow::{REFERENCE_ENGINE, arrow_bytes, opaque_edge, sample};
use zeff_data::parquet::parquet_bytes;
use zeff_testkit::root;

/// The reference file of this file, as the validation record names it.
const REFERENCE: &str = "r/profile_files.json";

fn r_reference() -> Json {
    let path = root().join("tests/reference/r/profile_files.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

#[test]
fn r_reads_the_frames_zeff_wrote_and_the_keys_of_the_profile() {
    let reference = r_reference();
    for (file, table, path) in [
        (
            "sample.arrow",
            sample(),
            "tests/reference/exports/sample.arrow",
        ),
        ("opaque.arrow", opaque_edge(), "tests/datasets/opaque.arrow"),
        (
            "sample.parquet",
            sample(),
            "tests/reference/exports/sample.parquet",
        ),
        (
            "opaque.parquet",
            opaque_edge(),
            "tests/datasets/opaque.parquet",
        ),
    ] {
        let parquet = file.ends_with(".parquet");
        // The file R read is the frame as `save` writes it.
        let kept = std::fs::read(root().join(path)).unwrap();
        let written = if parquet {
            parquet_bytes(&table, REFERENCE_ENGINE)
        } else {
            arrow_bytes(&table, REFERENCE_ENGINE)
        };
        assert!(
            written.unwrap() == kept,
            "{path} is not what `save` writes now"
        );
        // A Parquet file has a panel's rows by unit and time. An Arrow file has the frame's.
        let expected = match table.panel_index() {
            Some(order) if parquet => table.take_rows(&order),
            _ => table.clone(),
        };
        let read = if parquet {
            zeff_columns::parquet::read(&kept, None)
                .unwrap()
                .contents
                .table
        } else {
            zeff_columns::read_arrow_file(&kept).unwrap().table
        };
        assert!(read == expected, "{file}: the frame came back changed");

        let described = &reference["files"][file];
        assert_eq!(
            expected.rows() as u64,
            described["rows"].as_u64().unwrap(),
            "{file}"
        );
        let columns = described["columns"].as_array().unwrap();
        let names: Vec<&str> = columns
            .iter()
            .map(|c| c["name"].as_str().unwrap())
            .collect();
        assert_eq!(expected.names(), names, "{file}");
        let mut compared = 0;
        for described in columns {
            let name = described["name"].as_str().unwrap();
            let column = expected.column(name).unwrap();
            if parquet && column.ty() == ColumnType::Category {
                compared += compare_values(file, column, described);
                assert_eq!(
                    texts(&described["levels"]),
                    levels_met(column),
                    "{file}, {name}"
                );
                assert_eq!(
                    described["ordered"].as_bool(),
                    Some(false),
                    "{file}, {name}"
                );
                compared += levels_met(column).len() + 1;
            } else {
                compared += compare_column(file, column, described);
            }
        }

        // The file's keys, where R finds them.
        let mut keys = vec!["zeff.columns", "zeff.engine", "zeff.profile"];
        if expected.metadata().panel.is_some() {
            keys.insert(2, "zeff.panel");
        }
        assert_eq!(texts(&described["keys"]), keys, "{file}");
        // And where `open_dataset` finds them, which is the way Python's `read_table` takes.
        assert_eq!(texts(&described["dataset_keys"]), keys, "{file}");
        assert_eq!(described["profile"].as_str(), Some("1"), "{file}");
        assert_eq!(
            described["engine"].as_str(),
            Some(REFERENCE_ENGINE),
            "{file}"
        );
        let panel = texts(&described["panel"]);
        match &expected.metadata().panel {
            Some((unit, time)) => assert_eq!(panel, [unit.as_str(), time.as_str()], "{file}"),
            None => assert!(panel.is_empty(), "{file}"),
        }
        compared += keys.len() + panel.len();
        compared += compare_keys(file, &expected, &described["by_column"]);
        zeff_validation::check("save", REFERENCE, file).agreed(
            if parquet {
                "the values and types R's arrow reads from a Parquet file Zeff wrote, and the profile's keys: the labels, the levels in their order and the panel declaration"
            } else {
                "the values, types and levels R's arrow reads from an Arrow file Zeff wrote, and the profile's keys: the labels and the panel declaration"
            },
            compared,
        );
    }
}
