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

/// The rows `from..from + len` of the table, each column a cut that shares the buffers of
/// the whole.
fn cut(table: &Table, from: usize, len: usize) -> Table {
    Table::new(
        table
            .columns()
            .map(|(name, column)| (name.clone(), column.slice(from, len)))
            .collect(),
    )
    .unwrap()
    .with_metadata(table.metadata().clone())
}

/// A cut of a table is written as its own rows alone say (release 0.11.0, step 27): the same
/// bytes as those rows gathered afresh, and as the table read back from the file. Before, the
/// last byte of a column's marks of missing values was copied whole, with the marks of up to
/// seven rows past the cut, so that the first rows of a frame saved said something of the
/// next, and a frame read back was written as other bytes than the frame it was.
#[test]
fn a_cut_of_a_table_is_written_as_its_own_rows_and_nothing_of_the_rest() {
    let whole = every_type(101);
    let all_present = Table::new(vec![
        (
            "b".to_string(),
            Column::bools((0..101).map(|i| Some(i % 3 == 0))),
        ),
        ("i".to_string(), Column::ints((0..101).map(Some))),
        (
            "s".to_string(),
            Column::strs((0..101).map(|i| Some(["a", "bc"][i % 2]))),
        ),
    ])
    .unwrap();
    let mut cuts = 0;
    for table in [&whole, &all_present] {
        for from in [0, 1, 7, 8, 16, 33, 64, 96] {
            for len in [0, 1, 3, 4, 5, 8, 9, 16, 37] {
                if from + len > table.rows() {
                    continue;
                }
                let part = cut(table, from, len);
                let rows: Vec<usize> = (from..from + len).collect();
                let afresh = table.take_rows(&rows);
                let file = zeff_columns::write_arrow_file(&part).unwrap();
                let at = format!("rows {from} to {}", from + len);
                assert!(
                    file == zeff_columns::write_arrow_file(&afresh).unwrap(),
                    "{at}"
                );
                let back = zeff_columns::read_arrow_file(&file).unwrap();
                assert!(back.changes.is_empty());
                assert!(back.table == part, "{at}");
                assert!(
                    file == zeff_columns::write_arrow_file(&back.table).unwrap(),
                    "{at}"
                );
                // The stream and the working copy are written from the same arrays.
                assert!(
                    zeff_columns::write_ipc(&part).unwrap()
                        == zeff_columns::write_ipc(&afresh).unwrap(),
                    "{at}"
                );
                assert!(
                    write_copy(&part, false).unwrap() == write_copy(&back.table, false).unwrap(),
                    "{at}"
                );
                cuts += 1;
            }
        }
    }
    assert!(cuts > 100, "{cuts} cuts");
    // A whole table is written as it always was: its arrays are passed on untouched.
    let file = zeff_columns::write_arrow_file(&whole).unwrap();
    let back = zeff_columns::read_arrow_file(&file).unwrap().table;
    assert!(file == zeff_columns::write_arrow_file(&back).unwrap());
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
            let back = read_copy(bytes::Bytes::from(bytes.clone()), false).unwrap();
            assert_eq!(back, table, "{rows} rows, packed: {packed}");
            assert_eq!(back.metadata(), table.metadata());
            // The same table gives the same copy, and the copy of the copy is the copy.
            assert_eq!(write_copy(&back, packed).unwrap(), bytes);
        }
    }
}

/// A writer that takes a few bytes at each call, as a file or a pipe may.
struct Trickle(Vec<u8>, usize);

impl std::io::Write for Trickle {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let taken = bytes.len().min(self.1);
        self.0.extend_from_slice(&bytes[..taken]);
        Ok(taken)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A copy written as a stream is the copy written whole, byte for byte, however few bytes
/// the writer takes at a time, and a writer that fails is reported.
#[test]
fn a_copy_written_as_a_stream_is_the_copy_written_whole() {
    let table = every_type(3_000);
    for packed in [false, true] {
        let whole = write_copy(&table, packed).unwrap();
        for at_a_time in [1usize, 7, 4_096, usize::MAX] {
            let mut out = Trickle(Vec::new(), at_a_time);
            zeff_columns::write_copy_to(&table, packed, &mut out).unwrap();
            assert!(
                out.0 == whole,
                "packed {packed}, {at_a_time} bytes at a time"
            );
        }
    }
    struct Full;
    impl std::io::Write for Full {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("no room"))
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    assert!(zeff_columns::write_copy_to(&table, false, &mut Full).is_err());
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
    let back = read_copy(plain.clone(), false).unwrap();
    for name in ["i", "f", "s", "d", "t", "dur", "per"] {
        let column = back.column(name).unwrap();
        assert!(lies_in(column, &plain), "`{name}` was copied out");
    }
    // The copy read from packed bytes holds none of them.
    let packed = bytes::Bytes::from(packed);
    let back = read_copy(packed.clone(), false).unwrap();
    assert!(!lies_in(back.column("f").unwrap(), &packed));
    assert_eq!(back, table);
}

#[test]
fn the_table_keeps_the_bytes_of_its_copy_alive() {
    let table = every_type(500);
    let back = {
        let bytes = bytes::Bytes::from(write_copy(&table, false).unwrap());
        read_copy(bytes, false).unwrap()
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
        assert!(read_copy(bytes::Bytes::from(bytes), false).is_err());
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
        let _ = read_copy(bytes::Bytes::from(short), false);
        let mut changed = bytes.clone();
        let at = place.index(changed.len());
        changed[at] = byte;
        let _ = read_copy(bytes::Bytes::from(changed), false);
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

// ----- a copy mapped into memory counts by what is read of it (section 8.3, point 7) -----

/// The table of a copy that is not packed, read as a mapped file is.
fn mapped(table: &Table) -> Table {
    read_copy(bytes::Bytes::from(write_copy(table, false).unwrap()), true).unwrap()
}

#[test]
fn a_mapped_copy_is_the_same_table_and_counts_nothing_until_it_is_read() {
    let table = every_type(5_000);
    let back = mapped(&table);
    assert_eq!(back, table);
    assert_eq!(table, back);
    for (name, column) in back.columns() {
        assert!(column.lies_in_a_file(), "{name}");
        assert!(!table.column(name).unwrap().lies_in_a_file(), "{name}");
        // What a column prints of itself does not say where it lies.
        assert_eq!(
            format!("{column:?}"),
            format!("{:?}", table.column(name).unwrap()),
            "{name}"
        );
        // Its type, its length, its count of missing values and its store are known
        // without a value being read.
        let _ = (
            column.ty(),
            column.len(),
            column.n_missing(),
            column.metadata(),
        );
        let _ = (column.levels(), column.is_ordered(), column.arrow_type());
        let counted = column.byte_size();
        if name == "c" {
            // The levels of a category are taken out of the file, and count from the first.
            assert!(counted > 0 && counted < 4_096, "{name}: {counted}");
        } else {
            assert_eq!(counted, 0, "{name}");
        }
    }
    // The whole frame counts as its levels alone, where the fresh one counts in full.
    assert!(back.byte_size().own < 4_096);
    assert!(table.byte_size().own > 500_000);
}

#[test]
fn a_mapped_column_counts_by_the_blocks_of_rows_read() {
    let table = every_type(5_000);
    let back = mapped(&table);
    let ints = back.column("i").unwrap();
    // 5,000 rows are five blocks of 1,024. One value read is one block.
    assert_eq!(ints.get(0), table.column("i").unwrap().get(0));
    let one = ints.byte_size();
    assert!(one > 0);
    let _ = ints.get(1_023);
    assert_eq!(ints.byte_size(), one, "the same block");
    let _ = ints.is_na(1_024);
    let two = ints.byte_size();
    assert!(two > one && two <= 2 * one, "{one} then {two}");
    // Every value read is the whole column: its values and the bits of its missing values.
    assert_eq!(ints.as_ints().unwrap().count(), 5_000);
    let whole = ints.byte_size();
    assert!(
        (40_000..40_000 + 5_000 / 8 + 64).contains(&whole),
        "{whole}"
    );
    assert_eq!(one, whole.div_ceil(5));
    // Nothing more is counted, whatever is read again.
    let _ = ints.numeric_values();
    let _ = ints.to_arrow();
    assert_eq!(ints.byte_size(), whole);
    // The other columns are as they were.
    assert_eq!(back.column("f").unwrap().byte_size(), 0);
    // Each way of reading a whole column counts the whole of it.
    let fresh = mapped(&table);
    let all = |name: &str, read: &dyn Fn(&Column)| {
        let column = fresh.column(name).unwrap();
        assert_eq!(column.byte_size(), 0, "{name}");
        read(column);
        let counted = column.byte_size();
        let _ = column.to_arrow();
        assert_eq!(column.byte_size(), counted, "{name}");
        assert!(counted > 0, "{name}");
    };
    all("b", &|c| {
        let _ = c.as_bools().unwrap().count();
    });
    all("f", &|c| {
        let _ = c.numeric_values();
    });
    all("s", &|c| {
        let _ = c.as_strs().unwrap().count();
    });
    all("d", &|c| {
        let _ = c.as_dates().unwrap().count();
    });
    all("t", &|c| {
        let _ = c.as_datetimes().unwrap().count();
    });
    all("dur", &|c| {
        let _ = c.as_durations().unwrap().count();
    });
    all("per", &|c| {
        let _ = c.as_periods().unwrap().count();
    });
    all("lst", &|c| {
        let _ = c.to_arrow();
    });
    // A way of reading that the column's type does not answer reads nothing.
    let other = mapped(&table);
    let floats = other.column("f").unwrap();
    assert!(floats.as_ints().is_none() && floats.as_strs().is_none());
    assert!(floats.as_codes().is_none() && floats.as_labels().is_none());
    assert_eq!(floats.byte_size(), 0);
    let category = other.column("c").unwrap();
    let before = category.byte_size();
    assert_eq!(category.as_codes().unwrap().count(), 5_000);
    assert!(category.byte_size() >= before + 20_000);
}

#[test]
fn a_cut_of_a_mapped_column_lies_in_the_file_and_a_choice_of_rows_does_not() {
    let table = every_type(5_000);
    let back = mapped(&table);
    let floats = back.column("f").unwrap();
    // A cut shares what is read with the column it is cut from, and is counted with it.
    let cut = floats.slice(2_048, 10);
    assert!(cut.lies_in_a_file());
    assert_eq!(cut.identity(), floats.identity());
    assert_eq!(cut.byte_size(), 0);
    assert_eq!(cut.get(0), table.column("f").unwrap().get(2_048));
    let one = floats.byte_size();
    assert!(one > 0);
    assert_eq!(cut.byte_size(), one);
    let _ = cut.as_floats().unwrap().count();
    assert_eq!(floats.byte_size(), one, "the ten rows are in one block");
    // A cut of a cut begins where both say.
    let inner = floats.slice(1_000, 3_000).slice(30, 5);
    assert_eq!(inner.get(0), table.column("f").unwrap().get(1_030));
    assert_eq!(floats.byte_size(), 2 * one, "block 1 beside block 2");
    // A copy of the column is the column.
    let copy = floats.clone();
    let _ = copy.get(4_999);
    assert_eq!(floats.byte_size(), 3 * one);
    // The head of the table reads nothing, and reading it reads the first block.
    let head = back.head(5);
    assert_eq!(back.column("i").unwrap().byte_size(), 0);
    let _ = head.column("i").unwrap().get(4);
    assert!(back.column("i").unwrap().byte_size() > 0);
    // A choice of rows is a new column in memory of its own. It reads the rows it takes.
    let strs = back.column("s").unwrap();
    let chosen = strs.take(&[4_000, 4_001, 12]);
    assert!(!chosen.lies_in_a_file());
    assert_eq!(chosen, table.column("s").unwrap().take(&[4_000, 4_001, 12]));
    assert_ne!(chosen.identity(), strs.identity());
    let two_blocks = strs.byte_size();
    assert!(two_blocks > 0);
    let _ = strs.take_optional(&[Some(4_002), None, Some(13)]);
    assert_eq!(strs.byte_size(), two_blocks);
    // The levels of a category chosen from are not the file's: the new column is small.
    let category = back.column("c").unwrap().take(&[1, 2, 3]);
    assert!(!category.lies_in_a_file());
    assert!(category.byte_size() < 8_192, "{}", category.byte_size());
    assert_eq!(category, table.column("c").unwrap().take(&[1, 2, 3]));
}

#[test]
fn a_mapped_copy_read_whole_counts_as_the_bytes_of_its_columns() {
    // Arrow's own count of a column cut from one allocation is the room of the allocation,
    // which for a copy is the whole file, once for each buffer. A mapped column counts the
    // bytes of its own buffers and no more: read whole, a little under the fresh frame,
    // whose buffers have room to spare.
    let table = every_type(5_000);
    let back = mapped(&table);
    for (_, column) in back.columns() {
        let _ = column.to_arrow();
    }
    let (whole, fresh) = (back.byte_size().own, table.byte_size().own);
    assert!(
        whole <= fresh && whole * 10 > fresh * 7,
        "{whole} against {fresh}"
    );
    // The same copy read as bytes in memory counts each column as Arrow does.
    let plain = read_copy(
        bytes::Bytes::from(write_copy(&table, false).unwrap()),
        false,
    )
    .unwrap();
    assert!(plain.byte_size().own > 10 * fresh);
}

#[test]
fn the_frames_of_a_run_count_a_mapped_column_once() {
    let table = every_type(5_000);
    let back = mapped(&table);
    let head = back.head(100);
    let _ = back.column("f").unwrap().numeric_values();
    let floats = back.column("f").unwrap().byte_size();
    let levels = back.column("c").unwrap().byte_size();
    let mut seen = std::collections::HashSet::new();
    assert_eq!(back.bytes_not_in(&mut seen), floats + levels);
    assert_eq!(head.bytes_not_in(&mut seen), 0);
    let mut seen = std::collections::HashSet::new();
    assert_eq!(head.bytes_not_in(&mut seen), floats + levels);
    assert_eq!(back.bytes_not_in(&mut seen), 0);
}

#[test]
fn what_a_packed_copy_unpacks_to_is_read_from_its_lengths() {
    let table = every_type(20_000);
    let plain = write_copy(&table, false).unwrap();
    let packed = write_copy(&table, true).unwrap();
    assert_eq!(zeff_columns::copy_unpacks_to(&plain), Some(0));
    let unpacked = zeff_columns::copy_unpacks_to(&packed).unwrap();
    // Nearly the plain copy, whose buffers are the same bytes not packed.
    assert!(
        unpacked as usize > plain.len() / 2 && (unpacked as usize) < plain.len() * 2,
        "{unpacked} against {}",
        plain.len()
    );
    assert_eq!(zeff_columns::copy_unpacks_to(b"not a copy"), Some(0));
    assert_eq!(zeff_columns::copy_unpacks_to(b""), Some(0));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(64)))]

    /// Whatever rows are read, one at a time, a mapped column counts the share of its bytes
    /// that the blocks of those rows are of its blocks, and never less than before.
    #[test]
    fn a_mapped_column_counts_the_blocks_of_the_rows_read(
        rows in 1usize..6_000,
        read in prop::collection::vec(0usize..6_000, 0..40),
    ) {
        let table = Table::new(vec![(
            "x".to_string(),
            Column::ints((0..rows).map(|i| Some(i as i64))),
        )])
        .unwrap();
        let back = mapped(&table);
        let column = back.column("x").unwrap();
        let blocks = rows.div_ceil(1_024);
        let mut met = std::collections::BTreeSet::new();
        let mut before = 0;
        for row in read {
            let value = column.get(row);
            prop_assert_eq!(value.is_some(), row < rows);
            if row < rows {
                met.insert(row / 1_024);
            }
            let counted = column.byte_size();
            prop_assert!(counted >= before);
            prop_assert_eq!(counted, (8 * rows * met.len()).div_ceil(blocks));
            before = counted;
        }
    }
}

// ----- a table looked at for its hash (release 0.11.0, step 28b) -----

/// The bytes a table is looked at as.
fn looked_at(table: &Table) -> Vec<u8> {
    let mut bytes = Vec::new();
    zeff_columns::look_at_arrow_file(table, &mut bytes).unwrap();
    bytes
}

/// A copy that is not packed is the Arrow file of its table, byte for byte, and so is what
/// the table read back from the copy is looked at as, read whole or where the copy lies. The
/// hash of the copy is then the hash of the table's Arrow file, which a run needs of each
/// frame it gives, and an imported frame has it without being read.
#[test]
fn a_copy_that_is_not_packed_is_the_arrow_file_of_its_table() {
    for rows in [0usize, 1, 7, 64, 1_000] {
        let table = every_type(rows);
        let copy = write_copy(&table, false).unwrap();
        assert!(
            copy == zeff_columns::write_arrow_file(&table).unwrap(),
            "{rows} rows"
        );
        assert!(copy == looked_at(&table), "{rows} rows, looked at");
        for mapped in [false, true] {
            let back = read_copy(bytes::Bytes::from(copy.clone()), mapped).unwrap();
            assert!(
                copy == looked_at(&back),
                "{rows} rows, read back, mapped {mapped}"
            );
            assert!(
                copy == zeff_columns::write_arrow_file(&back).unwrap(),
                "{rows} rows, read back and written, mapped {mapped}"
            );
        }
        // A packed copy is other bytes, and no file of the table's.
        if rows > 0 {
            assert!(write_copy(&table, true).unwrap() != copy);
        }
    }
}

/// Looking at a table changes nothing a run would see of it. A column that lies in a mapped
/// file is not counted as read, and a column a selection has not gathered stays as it was.
/// The bytes are those the table is written as.
#[test]
fn a_table_looked_at_is_left_as_it_was() {
    let table = every_type(5_000);
    let copy = bytes::Bytes::from(write_copy(&table, false).unwrap());
    let mapped = read_copy(copy.clone(), true).unwrap();
    assert!(mapped.lies_in_a_file());
    let before = mapped.byte_size();
    let seen = looked_at(&mapped);
    assert_eq!(mapped.byte_size(), before, "a mapped table looked at");
    assert!(seen == copy);
    // A selection of most rows is pending: its columns are gathered when first read.
    let rows: Vec<usize> = (0..5_000).filter(|row| row % 5 != 0).collect();
    let chosen = mapped.select_rows(rows.clone(), mapped.token());
    let pending = chosen.byte_size();
    let seen = looked_at(&chosen);
    assert_eq!(chosen.byte_size(), pending, "a selection looked at");
    assert_eq!(mapped.byte_size(), before, "the table it was selected from");
    // The same bytes as the rows gathered, which reading the selection then does.
    assert!(seen == zeff_columns::write_arrow_file(&table.take_rows(&rows)).unwrap());
    assert!(seen == zeff_columns::write_arrow_file(&chosen).unwrap());
    assert_ne!(chosen.byte_size(), pending, "the selection written");
    assert_ne!(mapped.byte_size(), before, "the table read");
}

/// A table is itself and each copy of itself, found without reading a value. A table made
/// apart is another, equal though it is, and so is one with a column, a name or a key of
/// the store changed.
#[test]
fn a_table_is_the_table_its_copies_are_and_no_other() {
    let table = every_type(100);
    let copy = table.clone();
    assert!(table.is_the_table(&copy) && copy.is_the_table(&table));
    let apart = every_type(100);
    assert_eq!(apart, table);
    assert!(!table.is_the_table(&apart));
    let all: Vec<usize> = (0..table.n_cols()).collect();
    assert!(table.is_the_table(&table.select(&all)));
    assert!(!table.is_the_table(&table.select(&all[1..])));
    let mut turned = all.clone();
    turned.swap(0, 1);
    assert!(!table.is_the_table(&table.select(&turned)));
    assert!(!table.is_the_table(&table.rename(0, "other").unwrap()));
    assert!(!table.is_the_table(&table.clone().with_source("data/other.csv blake3:11")));
    let mut metadata = table.metadata().clone();
    metadata.panel = None;
    assert!(!table.is_the_table(&table.clone().with_metadata(metadata)));
    assert!(!table.is_the_table(&table.take_rows(&(0..100).collect::<Vec<_>>())));
}
