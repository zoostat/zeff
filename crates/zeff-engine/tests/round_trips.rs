//! Storage round trips (testing handbook, section 1, "Storage round trips"; release 0.6.0, step
//! 23b): every frame this release added to the suite, saved as Arrow IPC and read again, with its
//! metadata store and its panel declaration compared, and the bytes the same when written twice.
//! The frames are the shipped `firms` (a category and a date), the three generated files of the
//! panel sample (the wide sales, the staggered policy and the two-period counties, the last two
//! declared as panels), the Wooldridge `wagepan` panel and the event panel of the reference
//! tests (declared as panels, the event panel with its date columns), and the `wide` file of
//! the reference tests. Parquet and the other file formats of `save` arrive with 0.11.0.
//!
//! From release 0.12.0, step 10b, each of these frames and each shipped dataset is also
//! written as an SPSS file, `.sav` and `.zsav`, and read back: every value, the labels, the
//! value labels and the missing codes are held to the frame, but for what the writer names
//! as held otherwise, which is held to its list.

use zeff_columns::sav_write::{self, Departures, Packing};
use zeff_columns::{ColumnType, MetadataKey, Table, Value as Cell, sav_read};
use zeff_columns::{read_ipc as read, write_ipc as write};
use zeff_data::csv::{CsvOptions, read_csv};
use zeff_testkit::root;

/// A reference or sample file read as the engine reads it, declared as a panel when asked.
fn frame(path: &str, panel: Option<(&str, &str)>) -> Table {
    let bytes = std::fs::read(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    let table = read_csv(&bytes, &CsvOptions::default())
        .unwrap_or_else(|e| panic!("{path}: {e:?}"))
        .table;
    match panel {
        Some((unit, time)) => {
            let mut metadata = table.metadata().clone();
            metadata.source = Some(path.to_string());
            metadata.panel = Some((unit.to_string(), time.to_string()));
            table.with_metadata(metadata)
        }
        None => table,
    }
}

fn round_trip(name: &str, table: &Table) {
    let bytes = write(table).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let back = read(&bytes).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    assert_eq!(&back, table, "{name}: the frame comes back different");
    assert_eq!(
        back.metadata(),
        table.metadata(),
        "{name}: the metadata store"
    );
    for (column, original) in back.columns().zip(table.columns()) {
        assert_eq!(column.0, original.0, "{name}: the column names");
        assert_eq!(
            column.1.ty(),
            original.1.ty(),
            "{name}: the type of {}",
            column.0
        );
        assert_eq!(
            column.1.metadata(),
            original.1.metadata(),
            "{name}: the metadata of {}",
            column.0
        );
    }
    assert_eq!(
        back.panel_index().map(|i| (*i).clone()),
        table.panel_index().map(|i| (*i).clone()),
        "{name}: the panel index"
    );
    assert_eq!(
        write(&back).unwrap(),
        bytes,
        "{name}: the bytes differ when written twice"
    );
}

/// What a cell holds once an SPSS file has held it: true and false are 1 and 0, a missing
/// text is an empty one, and a number is compared by its bits.
fn through_spss(cell: Cell<'_>, text: bool) -> String {
    match cell {
        Cell::Na if text => "text ".to_owned(),
        Cell::Na => "missing".to_owned(),
        Cell::Bool(b) => format!("whole {}", i64::from(b)),
        Cell::Int(i) => format!("whole {i}"),
        Cell::Float(x) => format!("real {:016x}", x.to_bits()),
        Cell::Str(s) => format!("text {s}"),
        Cell::Date(d) => format!("day {d}"),
        Cell::DateTime(t) => format!("moment {t}"),
        Cell::Category(label) => format!("level {label}"),
        Cell::Opaque(summary) => format!("opaque {summary}"),
    }
}

/// A frame written as an SPSS file in both packings and read back: what the writer says the
/// file holds otherwise is `said`, and everything else comes back as it was.
fn spss_round_trip(name: &str, table: &Table, said: Departures) {
    assert_eq!(
        sav_write::check(table).unwrap_or_else(|e| panic!("{name}: {e:?}")),
        said,
        "{name}: what the file holds otherwise"
    );
    let sav = sav_write::write(table, Packing::Codes).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let zsav = sav_write::write(table, Packing::Zlib).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let back = sav_read::read(&sav, None)
        .unwrap_or_else(|e| panic!("{name}: {e:?}"))
        .table;
    let packed = sav_read::read(&zsav, None)
        .unwrap_or_else(|e| panic!("{name}: {e:?}"))
        .table;
    assert_eq!(back.names(), table.names(), "{name}: the names");
    assert_eq!(back.rows(), table.rows(), "{name}: the rows");
    for ((column, written), (_, read)) in table.columns().zip(back.columns()) {
        let at = format!("{name}, {column}");
        assert_eq!(packed.column(column), Some(read), "{at}: the .zsav");
        let kind = match written.ty() {
            ColumnType::Bool => ColumnType::Int,
            kind => kind,
        };
        assert_eq!(read.ty(), kind, "{at}: the type");
        let text = written.ty() == ColumnType::Str;
        for row in 0..table.rows() {
            assert_eq!(
                through_spss(read.get(row).expect("a row"), text),
                through_spss(written.get(row).expect("a row"), text),
                "{at}, row {}",
                row + 1
            );
        }
        for key in [MetadataKey::Label, MetadataKey::MissingCodes] {
            assert_eq!(
                read.metadata().get(key),
                written.metadata().get(key),
                "{at}: {key:?}"
            );
        }
        // A category comes back with its levels in their order, which the file keeps as
        // the labels of its codes; any other column with the value labels it had.
        if written.ty() == ColumnType::Category {
            assert_eq!(read.levels(), written.levels(), "{at}: the levels");
            assert_eq!(read.is_ordered(), written.is_ordered(), "{at}: the order");
        } else {
            assert_eq!(
                read.metadata().value_labels(),
                written.metadata().value_labels(),
                "{at}: the value labels"
            );
        }
    }
    assert!(
        sav_write::write(&back, Packing::Codes).unwrap() == sav,
        "{name}: the bytes differ when what was read is written again"
    );
}

#[test]
fn every_shipped_dataset_round_trips_through_an_spss_file() {
    for shipped in &zeff_datasets::SHIPPED {
        let table = zeff_datasets::table(shipped.name).expect("a shipped dataset");
        let said = Departures {
            panel: table.metadata().panel.is_some(),
            ..Departures::default()
        };
        spss_round_trip(shipped.name, &table, said);
    }
}

#[test]
fn the_shipped_firms_round_trip_with_their_category_and_date() {
    let firms = zeff_datasets::table("firms").expect("the firms dataset");
    assert_eq!(
        firms.column("industry").map(|c| c.ty()),
        Some(zeff_columns::ColumnType::Category)
    );
    assert_eq!(
        firms.column("founded").map(|c| c.ty()),
        Some(zeff_columns::ColumnType::Date)
    );
    round_trip("firms", &firms);
}

#[test]
fn the_files_of_the_suite_round_trip_through_an_spss_file() {
    let panel = || Departures {
        panel: true,
        ..Departures::default()
    };
    for (path, declared) in [
        ("samples/panel/data/sales_wide.csv", None),
        ("samples/panel/data/policy.csv", Some(("unit", "year"))),
        ("samples/panel/data/counties.csv", Some(("county", "year"))),
        ("tests/reference/data/wagepan.csv", Some(("nr", "year"))),
        (
            "tests/reference/data/event_panel.csv",
            Some(("unit", "year")),
        ),
        ("tests/reference/data/wide.csv", None),
    ] {
        let said = if declared.is_some() {
            panel()
        } else {
            Departures::default()
        };
        spss_round_trip(path, &frame(path, declared), said);
    }
}

#[test]
fn the_panel_samples_files_round_trip_with_their_declarations() {
    round_trip(
        "sales_wide",
        &frame("samples/panel/data/sales_wide.csv", None),
    );
    let policy = frame("samples/panel/data/policy.csv", Some(("unit", "year")));
    assert!(policy.panel_index().is_some());
    round_trip("policy", &policy);
    round_trip(
        "counties",
        &frame("samples/panel/data/counties.csv", Some(("county", "year"))),
    );
}

#[test]
fn the_reference_panels_round_trip_with_their_declarations_and_dates() {
    round_trip(
        "wagepan",
        &frame("tests/reference/data/wagepan.csv", Some(("nr", "year"))),
    );
    let events = frame(
        "tests/reference/data/event_panel.csv",
        Some(("unit", "year")),
    );
    assert_eq!(
        events.column("day").map(|c| c.ty()),
        Some(zeff_columns::ColumnType::Date),
        "the day column is read as a date"
    );
    round_trip("event_panel", &events);
    round_trip("wide", &frame("tests/reference/data/wide.csv", None));
}
