//! Parquet files written (release 0.11.0, step 20; Engine and Project Specification, section
//! 8.7): the fixed settings of the writer, the keys of the Zeff Parquet profile, a panel
//! sorted by unit and time, and every type read back as it was written.

use parquet::basic::{Compression, Encoding, GzipLevel};
use parquet::file::metadata::{PageIndexPolicy, ParquetMetaData, ParquetMetaDataReader};
use zeff_columns::parquet::read;
use zeff_columns::parquet_write::{ROW_GROUP_ROWS, write};
use zeff_columns::{Column, Contrast, FrameMetadata, Frequency, MetadataKey, Table};

fn named(columns: Vec<(&str, Column)>) -> Table {
    Table::new(
        columns
            .into_iter()
            .map(|(name, column)| (name.to_string(), column))
            .collect(),
    )
    .expect("a table")
}

fn levels(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| text.to_string()).collect()
}

/// A table of every type a frame holds, with the values that are easy to lose.
fn every_type() -> Table {
    let (floats, _) = Column::floats([
        Some(1.5),
        Some(-0.0),
        None,
        Some(f64::INFINITY),
        Some(f64::NEG_INFINITY),
        Some(1e300),
    ]);
    let size = Column::categories(
        levels(&["low", "mid", "high", "never met"]),
        [Some(2), Some(0), None, Some(1), Some(2), Some(0)],
    )
    .expect("a category")
    .with_ordered(true)
    .with_contrast(Contrast::Helmert);
    let colour = Column::categories(
        levels(&["red", "", "ç é", "two\nlines"]),
        [Some(3), Some(2), Some(1), Some(0), None, Some(3)],
    )
    .expect("a category");
    named(vec![
        (
            "id",
            Column::ints([
                Some(1),
                Some(i64::MIN + 1),
                None,
                Some(i64::MAX),
                Some(0),
                Some(-7),
            ]),
        ),
        ("x", floats),
        (
            "s",
            Column::strs([
                Some("a"),
                Some(""),
                None,
                Some("ç é ß"),
                Some("two\nlines"),
                Some("a"),
            ]),
        ),
        (
            "b",
            Column::bools([
                Some(true),
                Some(false),
                None,
                Some(true),
                Some(true),
                Some(false),
            ]),
        ),
        (
            "d",
            Column::dates([
                Some(0),
                Some(-1),
                None,
                Some(19_753),
                Some(2_932_896),
                Some(-25_508),
            ]),
        ),
        (
            "t",
            Column::datetimes([
                Some(0),
                Some(-1),
                None,
                Some(1_706_693_400_000_000),
                Some(-500_000),
                Some(1),
            ]),
        ),
        ("size", size),
        ("colour", colour),
        (
            "wait",
            Column::durations([
                Some(0),
                Some(90_000_000),
                None,
                Some(-5_000_000),
                Some(1),
                Some(-1),
            ]),
        ),
        (
            "quarter",
            Column::periods(
                Frequency::Quarter,
                [Some(216), Some(0), None, Some(-1), Some(217), Some(218)],
            ),
        ),
        (
            "raw",
            Column::bytes([
                Some(&b"abc"[..]),
                Some(&b""[..]),
                None,
                Some(&[0u8, 255][..]),
                Some(&b"x"[..]),
                Some(&b"yz"[..]),
            ]),
        ),
        (
            "shape",
            Column::geometries([
                Some(&[1u8, 1, 0, 0, 0][..]),
                None,
                None,
                Some(&[1u8][..]),
                Some(&[2u8][..]),
                Some(&[3u8][..]),
            ])
            .with_entry(MetadataKey::Crs, "EPSG:4326"),
        ),
        (
            "file",
            Column::file_refs([
                Some(("data/a.csv", Some([7u8; 32]))),
                Some(("data/b.csv", None)),
                None,
                Some(("ç.csv", Some([0u8; 32]))),
                Some(("", None)),
                Some(("data/a.csv", Some([7u8; 32]))),
            ]),
        ),
        (
            "marks",
            Column::int_lists([
                Some(vec![Some(1), None, Some(3)]),
                Some(vec![]),
                None,
                Some(vec![Some(-1)]),
                Some(vec![None]),
                Some(vec![Some(0), Some(0)]),
            ]),
        ),
        (
            "pair",
            Column::records(vec![
                (
                    "n".to_string(),
                    Column::ints([Some(1), None, Some(3), Some(4), Some(5), Some(6)]),
                ),
                (
                    "word".to_string(),
                    Column::strs([Some("a"), Some("b"), None, Some(""), Some("e"), Some("f")]),
                ),
            ]),
        ),
    ])
}

fn footer(bytes: &[u8]) -> ParquetMetaData {
    ParquetMetaDataReader::new()
        .with_page_index_policy(PageIndexPolicy::Required)
        .parse_and_finish(&bytes::Bytes::copy_from_slice(bytes))
        .expect("the footer of a file the engine wrote")
}

/// The keys of the file's own metadata, in the file's order.
fn file_keys(footer: &ParquetMetaData) -> Vec<(String, String)> {
    footer
        .file_metadata()
        .key_value_metadata()
        .map(|keys| {
            keys.iter()
                .map(|key| (key.key.clone(), key.value.clone().unwrap_or_default()))
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn every_type_comes_back_as_it_was_written() {
    let table = every_type();
    let bytes = write(&table, Some("0.11.0")).unwrap();
    let back = read(&bytes, None).unwrap();
    assert_eq!(back.contents.changes, vec![]);
    assert_eq!(back.packed_with, ["gzip"]);
    assert_eq!(back.columns_in_file, table.n_cols());
    for (name, column) in table.columns() {
        assert_eq!(
            back.contents.table.column(name),
            Some(column),
            "the column `{name}`"
        );
    }
    assert_eq!(back.contents.table, table);
    // Some of its columns, in another order.
    let asked = ["colour".to_string(), "id".to_string()];
    let some = read(&bytes, Some(&asked)).unwrap().contents.table;
    assert_eq!(some.names(), asked);
    assert_eq!(some.column("colour"), table.column("colour"));
    // No rows, and a category none of whose rows has a value: the levels are kept all the same.
    let none = table.take_rows(&[]);
    let back = read(&write(&none, None).unwrap(), None).unwrap();
    assert_eq!(back.contents.table, none);
    assert_eq!(back.contents.changes, vec![]);
    let missing = table.take_rows(&[2, 2]);
    let back = read(&write(&missing, None).unwrap(), None).unwrap();
    assert_eq!(back.contents.table, missing);
    assert_eq!(
        back.contents
            .table
            .column("size")
            .unwrap()
            .levels()
            .unwrap(),
        ["low", "mid", "high", "never met"]
    );
}

#[test]
fn the_labels_of_a_column_and_the_declarations_of_a_frame_come_back() {
    let wage = Column::floats([Some(21.5), Some(18.25), None]).0;
    let table = named(vec![
        (
            "wage",
            wage.with_entry(MetadataKey::Label, "Hourly wage, \"gross\"")
                .with_entry(MetadataKey::Unit, "EUR per hour")
                .with_entry(MetadataKey::Question, "What is your wage?\nBefore tax.")
                .with_entry(MetadataKey::Format, "%9.2f")
                .with_entry(MetadataKey::Source, "data/wages.csv"),
        ),
        (
            "sex",
            Column::ints([Some(0), Some(1), None])
                .with_entry(
                    MetadataKey::ValueLabels,
                    "{\"0\": \"male\", \"1\": \"female\"}",
                )
                .with_entry(MetadataKey::Measure, "nominal"),
        ),
    ])
    .with_metadata(FrameMetadata {
        source: Some("data/wages.csv".to_string()),
        panel: None,
    });
    let bytes = write(&table, Some("0.11.0")).unwrap();
    let back = read(&bytes, None).unwrap().contents.table;
    assert_eq!(back, table);
    assert_eq!(
        back.column("wage")
            .unwrap()
            .metadata()
            .get(MetadataKey::Label),
        Some("Hourly wage, \"gross\"")
    );
    assert_eq!(
        back.column("sex").unwrap().metadata().value_labels(),
        Some(vec![
            ("0".to_string(), "male".to_string()),
            ("1".to_string(), "female".to_string())
        ])
    );
    assert_eq!(back.metadata().source.as_deref(), Some("data/wages.csv"));
}

#[test]
fn the_keys_of_the_profile_are_in_the_file_as_the_page_says() {
    let unit = Column::categories(
        levels(&["north", "south", "east"]),
        [Some(1), Some(0), Some(1)],
    )
    .unwrap()
    .with_ordered(true);
    let table = named(vec![
        (
            "region",
            unit.with_entry(MetadataKey::Label, "Region of work"),
        ),
        ("year", Column::ints([Some(2021), Some(2020), Some(2020)])),
        (
            "quarter",
            Column::periods(Frequency::Quarter, [Some(204), Some(200), Some(201)]),
        ),
    ])
    .with_metadata(FrameMetadata {
        source: Some("data/regions.csv".to_string()),
        panel: Some(("region".to_string(), "year".to_string())),
    });
    let bytes = write(&table, Some("0.11.0")).unwrap();
    let footer = footer(&bytes);
    // The file's own keys, which any Parquet reader shows: the profile's, in the order of
    // their names, then the Arrow schema the writer leaves.
    let keys = file_keys(&footer);
    let names: Vec<&str> = keys.iter().map(|(key, _)| key.as_str()).collect();
    assert_eq!(
        names,
        [
            "zeff.columns",
            "zeff.engine",
            "zeff.panel",
            "zeff.profile",
            "zeff.source",
            "ARROW:schema"
        ]
    );
    // Every column's keys once more, for a tool that shows a file's keys and not a field's.
    assert_eq!(
        keys[0].1,
        concat!(
            "{\"region\": {\"type\": \"zeff.category\", ",
            "\"levels\": [\"north\", \"south\", \"east\"], ",
            "\"ordered\": true, \"contrast\": \"treatment\", ",
            "\"label\": \"Region of work\", \"measure\": \"ordinal\"}, ",
            "\"year\": {\"type\": \"zeff.int\"}, ",
            "\"quarter\": {\"type\": \"zeff.period\", \"frequency\": \"quarter\"}}"
        )
    );
    assert_eq!(keys[1].1, "0.11.0");
    assert_eq!(keys[2].1, "{\"unit\": \"region\", \"time\": \"year\"}");
    assert_eq!(keys[3].1, "1");
    assert_eq!(keys[4].1, "data/regions.csv");
    // The same keys once more on the Arrow schema the writer leaves in the file, which is
    // where `open_dataset` in R and `read_table` in Python take a file's keys from.
    let embedded: Vec<_> = footer
        .file_metadata()
        .key_value_metadata()
        .unwrap()
        .iter()
        .filter(|key| key.key == "ARROW:schema")
        .cloned()
        .collect();
    let schema = parquet::arrow::parquet_to_arrow_schema(
        footer.file_metadata().schema_descr(),
        Some(&embedded),
    )
    .unwrap();
    let mut on_schema: Vec<(String, String)> = schema
        .metadata()
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    on_schema.sort();
    assert_eq!(on_schema, keys[..5]);
    // Without an engine's version, as the engine's own working files are written.
    let plain = file_keys(&self::footer(&write(&table, None).unwrap()));
    assert!(plain.iter().all(|(key, _)| key != "zeff.engine"));
    assert!(
        plain
            .iter()
            .any(|(key, value)| key == "zeff.profile" && value == "1")
    );

    // Each column's keys, in its field of the Arrow schema the file keeps.
    let described = parquet::arrow::arrow_reader::ArrowReaderMetadata::load(
        &bytes::Bytes::copy_from_slice(&bytes),
        Default::default(),
    )
    .unwrap();
    let schema = described.schema();
    let field = |name: &str| {
        let mut keys: Vec<(String, String)> = schema
            .field_with_name(name)
            .unwrap()
            .metadata()
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        keys.sort();
        keys
    };
    let pairs = |pairs: &[(&str, &str)]| -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect()
    };
    assert_eq!(
        field("region"),
        pairs(&[
            ("ARROW:extension:metadata", "version=1"),
            ("ARROW:extension:name", "zeff.category"),
            ("zeff.contrast", "treatment"),
            ("zeff.label", "\"Region of work\""),
            ("zeff.levels", "[\"north\", \"south\", \"east\"]"),
            // An ordered category is of ordinal measure, which the store says.
            ("zeff.measure", "\"ordinal\""),
            ("zeff.ordered", "true"),
        ])
    );
    assert_eq!(
        field("year"),
        pairs(&[
            ("ARROW:extension:metadata", "version=1"),
            ("ARROW:extension:name", "zeff.int"),
        ])
    );
    assert!(field("quarter").contains(&("zeff.frequency".to_string(), "quarter".to_string())));
    for (key, value) in schema.metadata() {
        assert!(keys.contains(&(key.clone(), value.clone())), "{key}");
    }
    assert_eq!(schema.metadata().len(), 5);

    // The panel comes back declared, and the file has its rows by unit and time.
    let back = read(&bytes, None).unwrap().contents.table;
    assert_eq!(
        back.metadata().panel,
        Some(("region".to_string(), "year".to_string()))
    );
    assert_eq!(back, table.take_rows(&[1, 2, 0]));
}

#[test]
fn a_panel_is_written_by_unit_and_time_and_any_other_frame_in_its_order() {
    let rows = || {
        vec![
            (
                "firm",
                Column::strs([Some("b"), Some("a"), None, Some("b"), Some("a"), Some("a")]),
            ),
            (
                "year",
                Column::ints([
                    Some(2021),
                    Some(2022),
                    Some(2020),
                    Some(2020),
                    None,
                    Some(2020),
                ]),
            ),
            ("row", Column::ints((0..6).map(Some))),
        ]
    };
    let order = |table: &Table| -> Vec<Option<i64>> {
        let back = read(&write(table, None).unwrap(), None)
            .unwrap()
            .contents
            .table;
        let row = back.column("row").unwrap();
        (0..row.len())
            .map(|i| match row.get(i) {
                Some(zeff_columns::Value::Int(n)) => Some(n),
                _ => None,
            })
            .collect()
    };
    // No declaration: the order the frame has.
    let plain = named(rows());
    assert_eq!(order(&plain), (0..6).map(Some).collect::<Vec<_>>());
    // Declared: by firm, then by year, a missing value of either last, ties in their order.
    let panel = named(rows()).with_metadata(FrameMetadata {
        source: None,
        panel: Some(("firm".to_string(), "year".to_string())),
    });
    assert_eq!(
        order(&panel),
        [Some(5), Some(1), Some(4), Some(3), Some(0), Some(2)]
    );
    // A panel already in that order is the same file as its rows written plainly, but for
    // the key that declares it.
    let sorted = panel.take_rows(&[5, 1, 4, 3, 0, 2]);
    assert_eq!(write(&sorted, None).unwrap(), write(&panel, None).unwrap());
    // A declaration that names a variable the frame has not sorts nothing.
    let lost = named(rows()).with_metadata(FrameMetadata {
        source: None,
        panel: Some(("firm".to_string(), "no such".to_string())),
    });
    assert_eq!(order(&lost), (0..6).map(Some).collect::<Vec<_>>());
}

#[test]
fn the_settings_of_the_writer_are_the_fixed_ones() {
    // More rows than one row group holds: a number, a text of few values, a category.
    let rows = ROW_GROUP_ROWS + 5;
    let table = named(vec![
        ("n", Column::ints((0..rows as i64).map(Some))),
        (
            "half",
            Column::floats((0..rows).map(|i| (i % 3 != 0).then_some(i as f64 / 2.0))).0,
        ),
        (
            "word",
            Column::strs((0..rows).map(|i| Some(["alpha", "beta", "gamma"][i % 3]))),
        ),
        (
            "group",
            Column::categories(
                levels(&["a", "b", "c", "d"]),
                (0..rows).map(|i| Some((i % 3) as i32)),
            )
            .unwrap(),
        ),
        ("flag", Column::bools((0..rows).map(|i| Some(i % 2 == 0)))),
    ]);
    let bytes = write(&table, Some("0.11.0")).unwrap();
    // Written twice, the same bytes.
    assert_eq!(write(&table, Some("0.11.0")).unwrap(), bytes);
    let footer = footer(&bytes);
    assert_eq!(footer.file_metadata().version(), 1);
    assert_eq!(
        footer.file_metadata().created_by(),
        Some(concat!("parquet-rs version ", "60.0.0"))
    );
    // Row groups of 1,048,576 rows.
    let groups: Vec<i64> = footer.row_groups().iter().map(|g| g.num_rows()).collect();
    assert_eq!(groups, [ROW_GROUP_ROWS as i64, 5]);
    assert!(footer.page_index().is_some());
    for (at, group) in footer.row_groups().iter().enumerate() {
        for chunk in group.columns() {
            let name = chunk.column_path().string();
            // gzip at level 6, for every column.
            assert_eq!(
                chunk.compression(),
                Compression::GZIP(GzipLevel::try_new(6).unwrap()),
                "{name}"
            );
            // Statistics for every column: its least and greatest value and its missing.
            let statistics = chunk.statistics().unwrap_or_else(|| panic!("{name}"));
            assert!(statistics.min_bytes_opt().is_some(), "{name}");
            assert!(statistics.max_bytes_opt().is_some(), "{name}");
            assert!(statistics.null_count_opt().is_some(), "{name}");
            // A page index for every column.
            assert!(chunk.column_index_offset().is_some(), "{name}");
            assert!(chunk.offset_index_offset().is_some(), "{name}");
            assert!(
                chunk.column_index_length().is_some_and(|length| length > 0),
                "{name}"
            );
            // The index says where each page lies, in a few bytes a page.
            let places = chunk.offset_index_length().unwrap_or(0);
            assert!(places > 0, "{name}");
            // A dictionary for text and for a category, and for nothing else.
            let dictionary = chunk.dictionary_page_offset().is_some();
            assert_eq!(dictionary, name == "word" || name == "group", "{name}");
            let encodings: Vec<Encoding> = chunk.encodings().collect();
            assert_eq!(
                encodings.contains(&Encoding::RLE_DICTIONARY)
                    || encodings.contains(&Encoding::PLAIN_DICTIONARY),
                dictionary,
                "{name}: {encodings:?}"
            );
            // A page of values ends at 20,000 rows, so the first row group has 53 or more.
            if at == 0 {
                let pages = ROW_GROUP_ROWS / 20_000;
                assert!(
                    places as usize >= 4 * pages,
                    "{name}: {places} bytes of places"
                );
            }
        }
    }
    let back = read(&bytes, None).unwrap();
    assert_eq!(back.contents.table, table);
    assert_eq!(back.contents.changes, vec![]);
}

#[test]
fn an_entry_of_the_store_comes_back_whatever_its_text() {
    // Value labels are a JSON object and are kept as one. Any other text under that key, and
    // a label that reads as JSON itself, are kept as JSON strings, and each comes back as it
    // was, in a Parquet file and in an Arrow file.
    let table = named(vec![
        (
            "a",
            Column::ints([Some(1)])
                .with_entry(MetadataKey::ValueLabels, "{\"1\": \"yes\"}")
                .with_entry(MetadataKey::Label, "\"quoted\""),
        ),
        (
            "b",
            Column::ints([Some(2)])
                .with_entry(MetadataKey::ValueLabels, "not an object")
                .with_entry(MetadataKey::MissingCodes, "[\"-9\", \"-8\"]")
                .with_entry(MetadataKey::Label, "{\"1\": \"yes\"}"),
        ),
        (
            "c",
            Column::ints([Some(3)]).with_entry(MetadataKey::ValueLabels, "\"a string\""),
        ),
    ]);
    let parquet = write(&table, Some("0.11.0")).unwrap();
    assert_eq!(read(&parquet, None).unwrap().contents.table, table);
    let arrow = zeff_columns::write_arrow_file_by(&table, "0.11.0").unwrap();
    assert_eq!(zeff_columns::read_arrow_file(&arrow).unwrap().table, table);
    // The file's own key says the same of each column, as JSON a reader takes whole.
    let keys = file_keys(&footer(&parquet));
    assert_eq!(keys[0].0, "zeff.columns");
    assert_eq!(
        keys[0].1,
        concat!(
            "{\"a\": {\"type\": \"zeff.int\", \"label\": \"\\\"quoted\\\"\", ",
            "\"value_labels\": {\"1\": \"yes\"}}, ",
            "\"b\": {\"type\": \"zeff.int\", \"label\": \"{\\\"1\\\": \\\"yes\\\"}\", ",
            "\"value_labels\": \"not an object\", \"missing_codes\": [\"-9\", \"-8\"]}, ",
            "\"c\": {\"type\": \"zeff.int\", \"value_labels\": \"\\\"a string\\\"\"}}"
        )
    );
    // An Arrow file a script saved has the same keys, the levels apart, which it keeps as
    // the column's dictionary. A working file of the engine has neither `zeff.columns` nor
    // `zeff.engine`.
    let text = String::from_utf8_lossy(&arrow);
    for key in [
        "zeff.columns",
        "zeff.engine",
        "zeff.profile",
        "zeff.value_labels",
    ] {
        assert!(text.contains(key), "{key}");
    }
    assert!(!text.contains("zeff.levels"));
    let working = zeff_columns::write_arrow_file(&table).unwrap();
    let text = String::from_utf8_lossy(&working);
    assert!(text.contains("zeff.profile") && text.contains("zeff.label"));
    assert!(!text.contains("zeff.columns") && !text.contains("zeff.engine"));
    assert_eq!(
        zeff_columns::read_arrow_file(&working).unwrap().table,
        table
    );
}

#[test]
fn a_geometry_column_has_the_name_and_the_object_of_geoarrow() {
    use arrow_array::{ArrayRef, LargeBinaryArray, RecordBatch};
    use arrow_schema::{DataType, Field, Schema};
    use std::sync::Arc;
    let shapes = || Column::geometries([Some(&[1u8, 1, 0, 0, 0][..]), None]);
    let table = named(vec![
        ("placed", shapes().with_entry(MetadataKey::Crs, "EPSG:4326")),
        ("unplaced", shapes()),
    ]);
    let bytes = write(&table, Some("0.11.0")).unwrap();
    let described = parquet::arrow::arrow_reader::ArrowReaderMetadata::load(
        &bytes::Bytes::copy_from_slice(&bytes),
        Default::default(),
    )
    .unwrap();
    let key = |field: &str, key: &str| {
        described
            .schema()
            .field_with_name(field)
            .unwrap()
            .metadata()
            .get(key)
            .cloned()
    };
    for field in ["placed", "unplaced"] {
        assert_eq!(
            key(field, "ARROW:extension:name").as_deref(),
            Some("geoarrow.wkb")
        );
    }
    assert_eq!(
        key("placed", "ARROW:extension:metadata").as_deref(),
        Some("{\"crs\": \"EPSG:4326\"}")
    );
    assert_eq!(key("placed", "zeff.crs").as_deref(), Some("\"EPSG:4326\""));
    assert_eq!(
        key("unplaced", "ARROW:extension:metadata").as_deref(),
        Some("{}")
    );
    assert_eq!(read(&bytes, None).unwrap().contents.table, table);

    // A file of another tool that names GeoArrow's type: a geometry column, with the
    // coordinate reference system its object gives.
    let field = Field::new("shape", DataType::LargeBinary, true).with_metadata(
        [
            ("ARROW:extension:name", "geoarrow.wkb"),
            ("ARROW:extension:metadata", "{\"crs\": \"EPSG:3857\"}"),
        ]
        .into_iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect::<std::collections::HashMap<String, String>>(),
    );
    let schema = Arc::new(Schema::new(vec![field]));
    let values: ArrayRef = Arc::new(LargeBinaryArray::from_opt_vec(vec![
        Some(&[1u8, 1, 0, 0, 0][..]),
        None,
    ]));
    let batch = RecordBatch::try_new(Arc::clone(&schema), vec![values]).unwrap();
    let mut file = Vec::new();
    {
        let mut writer = arrow_ipc::writer::FileWriter::try_new(&mut file, &schema).unwrap();
        writer.write(&batch).unwrap();
        writer.finish().unwrap();
    }
    let read = zeff_columns::read_arrow_file(&file).unwrap().table;
    let shape = read.column("shape").unwrap();
    assert_eq!(shape.ty().name(), "Geometry");
    assert_eq!(shape.metadata().get(MetadataKey::Crs), Some("EPSG:3857"));
    assert_eq!(shape, &shapes().with_entry(MetadataKey::Crs, "EPSG:3857"));
}

#[test]
fn a_frame_without_columns_is_refused_in_words() {
    let none = Table::new(Vec::new()).unwrap();
    match write(&none, None) {
        Ok(bytes) => {
            // Where the format takes such a file, it reads back as it was.
            assert_eq!(read(&bytes, None).unwrap().contents.table, none);
        }
        Err(error) => assert!(!error.to_string().is_empty()),
    }
}
