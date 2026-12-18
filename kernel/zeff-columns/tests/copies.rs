//! The working copies of the import cache (Engine and Project Specification, section 8.7):
//! a table written as a copy and read back is the same table, packed or not, and a copy that
//! is not packed is read where it lies, with nothing copied out of it.

use arrow_array::Array;
use proptest::prelude::*;
use zeff_columns::{
    Column, Contrast, Frequency, Metadata, MetadataKey, Table, read_copy, write_copy,
};

fn every_type(rows: usize) -> Table {
    let mut label = Metadata::new();
    label.set(MetadataKey::Label, "Hourly wage");
    label.set(MetadataKey::Unit, "USD");
    label.set(MetadataKey::ValueLabels, "{\"1\":\"low\",\"2\":\"high\"}");
    let at = |i: usize, k: usize| (!i.is_multiple_of(k)).then_some(i);
    let table = Table::new(vec![
        (
            "b".to_string(),
            Column::bools((0..rows).map(|i| at(i, 5).map(|i| i % 2 == 0))),
        ),
        (
            "i".to_string(),
            Column::ints((0..rows).map(|i| at(i, 7).map(|i| i as i64 - 40))).with_metadata(label),
        ),
        (
            "f".to_string(),
            Column::floats((0..rows).map(|i| {
                at(i, 3).map(|i| match i % 11 {
                    1 => f64::INFINITY,
                    2 => f64::NEG_INFINITY,
                    4 => -0.0,
                    _ => i as f64 / 7.0,
                })
            }))
            .0,
        ),
        (
            "s".to_string(),
            Column::strs((0..rows).map(|i| at(i, 4).map(|i| format!("né {i}")))),
        ),
        (
            "d".to_string(),
            Column::dates((0..rows).map(|i| at(i, 6).map(|i| i as i32 - 9))),
        ),
        (
            "t".to_string(),
            Column::datetimes((0..rows).map(|i| at(i, 6).map(|i| i as i64 * 1_000_003))),
        ),
        (
            "c".to_string(),
            Column::categories(
                vec!["low".into(), "mid".into(), "high".into(), "never".into()],
                (0..rows).map(|i| at(i, 5).map(|i| (i % 3) as i32)),
            )
            .unwrap()
            .with_ordered(true)
            .with_contrast(Contrast::parse("helmert").unwrap()),
        ),
        (
            "bytes".to_string(),
            Column::bytes((0..rows).map(|i| at(i, 4).map(|i| vec![i as u8; i % 3]))),
        ),
        (
            "dur".to_string(),
            Column::durations((0..rows).map(|i| at(i, 9).map(|i| i as i64))),
        ),
        (
            "per".to_string(),
            Column::periods(
                Frequency::Quarter,
                (0..rows).map(|i| at(i, 8).map(|i| i as i64)),
            ),
        ),
        (
            "file".to_string(),
            Column::file_refs(
                (0..rows).map(|i| at(i, 4).map(|i| (format!("p{i}.jpg"), Some([i as u8; 32])))),
            ),
        ),
        (
            "lst".to_string(),
            Column::float_lists(
                (0..rows).map(|i| at(i, 5).map(|i| vec![Some(i as f64), None, Some(0.5)])),
            ),
        ),
    ])
    .unwrap();
    let table = table.with_source("data/every.csv blake3:00");
    let mut metadata = table.metadata().clone();
    metadata.panel = Some(("i".to_string(), "d".to_string()));
    table.with_metadata(metadata)
}

/// Whether every buffer of the column's array lies inside `bytes`.
fn lies_in(column: &Column, bytes: &bytes::Bytes) -> bool {
    let range = bytes.as_ptr_range();
    let data = column.to_arrow().to_data();
    !data.buffers().is_empty()
        && data
            .buffers()
            .iter()
            .all(|buffer| buffer.is_empty() || range.contains(&buffer.as_ptr()))
}

#[test]
fn a_copy_gives_the_table_back_packed_or_not() {
    for rows in [0, 1, 3, 1_000] {
        let table = every_type(rows);
        for packed in [false, true] {
            let bytes = write_copy(&table, packed).unwrap();
            let back = read_copy(bytes::Bytes::from(bytes.clone())).unwrap();
            assert_eq!(back, table, "{rows} rows, packed: {packed}");
            assert_eq!(back.metadata(), table.metadata());
            // The same table gives the same copy, and the copy of the copy is the copy.
            assert_eq!(write_copy(&back, packed).unwrap(), bytes);
        }
    }
}

#[test]
fn a_packed_copy_is_smaller_and_a_plain_one_is_read_where_it_lies() {
    let table = every_type(20_000);
    let plain = bytes::Bytes::from(write_copy(&table, false).unwrap());
    let packed = write_copy(&table, true).unwrap();
    assert!(
        packed.len() * 2 < plain.len(),
        "{} against {}",
        packed.len(),
        plain.len()
    );
    // A vector's bytes begin where the allocator puts them, as a mapped file begins at a
    // page: the buffers of the copy are then at multiples of 8 bytes at the least, and no
    // column is moved to be read.
    assert_eq!(plain.as_ptr() as usize % 8, 0, "the test's own bytes");
    let back = read_copy(plain.clone()).unwrap();
    for name in ["i", "f", "s", "d", "t", "dur", "per"] {
        let column = back.column(name).unwrap();
        assert!(lies_in(column, &plain), "`{name}` was copied out");
    }
    // The copy read from packed bytes holds none of them.
    let packed = bytes::Bytes::from(packed);
    let back = read_copy(packed.clone()).unwrap();
    assert!(!lies_in(back.column("f").unwrap(), &packed));
    assert_eq!(back, table);
}

#[test]
fn the_table_keeps_the_bytes_of_its_copy_alive() {
    let table = every_type(500);
    let back = {
        let bytes = bytes::Bytes::from(write_copy(&table, false).unwrap());
        read_copy(bytes).unwrap()
    };
    assert_eq!(back, table);
    let floats: Vec<Option<f64>> = back.column("f").unwrap().as_floats().unwrap().collect();
    assert_eq!(floats.len(), 500);
    assert!(floats.iter().flatten().all(|x| !x.is_nan()));
}

#[test]
fn bytes_that_are_no_copy_are_refused() {
    for bytes in [
        Vec::new(),
        b"ARROW1".to_vec(),
        b"not an Arrow file at all, however long it is".to_vec(),
        zeff_columns::write_ipc(&every_type(3)).unwrap(),
    ] {
        assert!(read_copy(bytes::Bytes::from(bytes)).is_err());
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(48)))]

    /// A copy cut short, or with a byte changed, is refused or read as some table: it never
    /// stops the engine. (A changed byte among the values reads as another table, which the
    /// engine's hash of the copy is there to catch.)
    #[test]
    fn a_damaged_copy_never_stops_the_engine(
        rows in 0usize..40,
        packed in any::<bool>(),
        cut in any::<prop::sample::Index>(),
        place in any::<prop::sample::Index>(),
        byte in any::<u8>(),
    ) {
        let bytes = write_copy(&every_type(rows), packed).unwrap();
        let short = bytes[..cut.index(bytes.len())].to_vec();
        let _ = read_copy(bytes::Bytes::from(short));
        let mut changed = bytes.clone();
        let at = place.index(changed.len());
        changed[at] = byte;
        let _ = read_copy(bytes::Bytes::from(changed));
    }
}

/// The number of cases of a property run: the usual number, multiplied by
/// `ZEFF_PROPERTY_MULTIPLIER` when the nightly job sets it (testing handbook, section 2.2).
fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}
