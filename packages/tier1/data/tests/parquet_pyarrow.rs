//! Parquet files as `pyarrow` writes them (testing handbook, section 1.1, "Storage round
//! trips"; release 0.11.0, step 19): Zeff reads each file to the frame `pyarrow` itself reads.
//!
//! `tests/reference/pyarrow_files.py` writes the files and describes what `pyarrow` reads
//! from each, as `tests/described` says. `pyarrow` is not among the tools of the machine the
//! other references are made on, so the files are written in the test job of the continuous
//! integration, which then runs this test by name with `ZEFF_PYARROW_FILES` set to their
//! folder. Anywhere else the test is passed over, and says so in the count of ignored tests.
//!
//! From step 20 the script also describes what `pyarrow` reads from the Arrow and Parquet
//! files Zeff wrote, and the second test holds Zeff's frames and the keys of the Zeff Parquet
//! profile to that: the file's own keys, and each field's, where `pyarrow` shows them.

mod described;

use described::{compare_column, compare_keys, compare_table, compare_values, levels_met, texts};
use serde_json::Value as Json;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use zeff_columns::ColumnType;
use zeff_data::arrow::{REFERENCE_ENGINE, opaque_edge, sample};
use zeff_data::parquet::ParquetFile;
use zeff_data::reader::{Place, ReadOptions, Reader};
use zeff_diagnostics::Span;

#[test]
#[ignore = "reads the files pyarrow writes in the test job of the continuous integration"]
fn zeff_reads_each_file_pyarrow_wrote_to_the_frame_pyarrow_reads() {
    let folder = std::env::var("ZEFF_PYARROW_FILES")
        .expect("ZEFF_PYARROW_FILES names the folder tests/reference/pyarrow_files.py wrote");
    let folder = Path::new(&folder);
    let text = std::fs::read_to_string(folder.join("described.json")).unwrap();
    let reference: Json = serde_json::from_str(&text).unwrap();
    println!(
        "{} with pyarrow {}",
        reference["reference"]["software"].as_str().unwrap(),
        reference["reference"]["pyarrow"].as_str().unwrap()
    );
    let files = reference["files"].as_object().unwrap();
    // The frame in fourteen ways, and three edge cases.
    assert_eq!(files.len(), 17);
    // Every file is read before the test fails, so one run shows every disagreement.
    let mut disagreed = Vec::new();
    for (file, described) in files {
        let read = catch_unwind(AssertUnwindSafe(|| {
            let bytes = std::fs::read(folder.join(file)).unwrap();
            let place = Place {
                path: file,
                span: Span::new(0, 0),
                file: "scripts/main.zeff",
            };
            let read = ParquetFile
                .read(&bytes, &ReadOptions::default(), &place)
                .unwrap_or_else(|d| panic!("{file}: {}", d.message));
            let compared = compare_table(file, &read.table, described);
            let notes: Vec<&str> = read.messages.iter().map(|m| m.message.as_str()).collect();
            println!("{file}: {compared} values agree. {}", read.note);
            for note in notes {
                println!("  note: {note}");
            }
        }));
        if read.is_err() {
            disagreed.push(file.as_str());
        }
    }
    assert!(
        disagreed.is_empty(),
        "not read as pyarrow reads them: {disagreed:?}"
    );
}

#[test]
#[ignore = "reads what pyarrow reads from Zeff's files in the test job of the continuous integration"]
fn pyarrow_reads_the_frames_zeff_wrote_and_the_keys_of_the_profile() {
    let folder = std::env::var("ZEFF_PYARROW_FILES")
        .expect("ZEFF_PYARROW_FILES names the folder tests/reference/pyarrow_files.py wrote");
    let text = std::fs::read_to_string(Path::new(&folder).join("from_zeff.json")).unwrap();
    let reference: Json = serde_json::from_str(&text).unwrap();
    let files = reference["files"].as_object().unwrap();
    assert_eq!(files.len(), 4);
    for (file, table) in [
        ("sample.arrow", sample()),
        ("opaque.arrow", opaque_edge()),
        ("sample.parquet", sample()),
        ("opaque.parquet", opaque_edge()),
    ] {
        let parquet = file.ends_with(".parquet");
        // A Parquet file has a panel's rows by unit and time. An Arrow file has the frame's.
        let expected = match table.panel_index() {
            Some(order) if parquet => table.take_rows(&order),
            _ => table.clone(),
        };
        let described = &files[file];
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
                // The file's own dictionary: the levels the rows hold, in the order met,
                // and never marked as ordered.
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
            } else {
                compared += compare_column(file, column, described);
            }
        }

        // The file's own keys.
        let keys = described["keys"].as_object().unwrap();
        assert_eq!(keys["zeff.profile"].as_str(), Some("1"), "{file}");
        assert_eq!(
            keys["zeff.engine"].as_str(),
            Some(REFERENCE_ENGINE),
            "{file}"
        );
        let panel = expected
            .metadata()
            .panel
            .as_ref()
            .map(|(unit, time)| format!("{{\"unit\": \"{unit}\", \"time\": \"{time}\"}}"));
        assert_eq!(
            keys.get("zeff.panel").and_then(Json::as_str),
            panel.as_deref(),
            "{file}"
        );
        assert_eq!(
            keys.len(),
            3 + usize::from(panel.is_some()),
            "{file}: {keys:?}"
        );
        let by_column: Json = serde_json::from_str(keys["zeff.columns"].as_str().unwrap())
            .unwrap_or_else(|e| panic!("{file}: `zeff.columns` is not JSON: {e}"));
        compared += keys.len() + compare_keys(file, &expected, &by_column);

        // Each field's keys, which `pyarrow` shows.
        let fields = described["fields"].as_object().unwrap();
        for (name, column) in expected.columns() {
            let field = fields[name].as_object().unwrap();
            let at = |key: &str| format!("{file}, field {name}, {key}");
            let text = |key: &str| {
                field
                    .get(key)
                    .and_then(Json::as_str)
                    .unwrap_or_else(|| panic!("{}: not there", at(key)))
            };
            let json = |key: &str| -> Json {
                serde_json::from_str(text(key))
                    .unwrap_or_else(|e| panic!("{}: not JSON: {e}", at(key)))
            };
            let declaration = column.ty().declaration();
            assert_eq!(
                text("ARROW:extension:name"),
                declaration.extension_name,
                "{file}, {name}"
            );
            assert_eq!(
                text("ARROW:extension:metadata"),
                format!("version={}", declaration.extension_version),
                "{file}, {name}"
            );
            let mut expected_keys = 2;
            if let Some(info) = column.category_info() {
                assert_eq!(
                    text("zeff.ordered"),
                    info.ordered.to_string(),
                    "{file}, {name}"
                );
                assert_eq!(
                    text("zeff.contrast"),
                    info.contrast.as_str(),
                    "{file}, {name}"
                );
                expected_keys += 2;
                // A Parquet file names the levels in their order, a level no row has among
                // them. An Arrow file keeps them as the column's dictionary.
                if parquet {
                    assert_eq!(
                        json("zeff.levels"),
                        Json::from(column.levels().unwrap()),
                        "{file}, {name}"
                    );
                    expected_keys += 1;
                }
            }
            for (key, value) in column.metadata().iter() {
                let stored = json(&format!("zeff.{}", key.as_str()));
                let wanted = match column.metadata().value_labels() {
                    Some(pairs) if key.as_str() == "value_labels" => Json::Object(
                        pairs
                            .into_iter()
                            .map(|(code, label)| (code, Json::from(label)))
                            .collect(),
                    ),
                    _ => Json::from(value),
                };
                assert_eq!(stored, wanted, "{}", at(key.as_str()));
                expected_keys += 1;
            }
            assert_eq!(field.len(), expected_keys, "{file}, {name}: {field:?}");
            compared += expected_keys;
        }
        println!("{file}: {compared} values and keys agree");
    }
}
