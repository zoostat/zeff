//! What lies under a missing value is no part of a frame (Engine and Project Specification,
//! section 8.7; release 0.11.0, step 30d). A column read from a Parquet file keeps a
//! neighbouring value under a missing one, where a column a script built has a zero. The
//! two frames are equal, so they must be one Arrow file, with one hash, whichever way they
//! were made: every way of writing a frame writes zeros under a missing number, date, time
//! or true-or-false value, no bytes under a missing text, the first code under a missing
//! category, no items under a missing list, and missing fields under a missing record.

use arrow_array::cast::AsArray;
use arrow_array::{Array, ArrayRef, make_array};
use arrow_buffer::NullBuffer;
use arrow_schema::{DataType, Field};
use proptest::prelude::*;
use std::sync::Arc;
use zeff_columns::{Column, ColumnType, Frequency, Opaque, Table, read_copy, write_copy};

/// Which rows hold no value: of the row `i` of the column `c`.
type Gone = Box<dyn Fn(usize, usize) -> bool>;

/// The number of columns of [`every_type`].
const COLUMNS: usize = 12;

/// A table with a column of every type. The row `i` of the column `c` holds no value where
/// `gone(i, c)`, and a value that is never the zero of its type elsewhere.
fn every_type(rows: usize, gone: &dyn Fn(usize, usize) -> bool) -> Table {
    let at = |i: usize, c: usize| (!gone(i, c)).then_some(i);
    Table::new(vec![
        (
            "b".to_string(),
            Column::bools((0..rows).map(|i| at(i, 0).map(|i| i % 3 != 1))),
        ),
        (
            "i".to_string(),
            Column::ints((0..rows).map(|i| at(i, 1).map(|i| i as i64 + 40))),
        ),
        (
            "f".to_string(),
            Column::floats((0..rows).map(|i| {
                at(i, 2).map(|i| match i % 5 {
                    1 => f64::INFINITY,
                    // Equal to zero, and other bytes than zero.
                    2 => -0.0,
                    _ => i as f64 / 7.0 + 1.0,
                })
            }))
            .0,
        ),
        (
            "s".to_string(),
            Column::strs((0..rows).map(|i| at(i, 3).map(|i| format!("né {i}")))),
        ),
        (
            "d".to_string(),
            Column::dates((0..rows).map(|i| at(i, 4).map(|i| i as i32 + 9))),
        ),
        (
            "t".to_string(),
            Column::datetimes((0..rows).map(|i| at(i, 5).map(|i| i as i64 * 1_000_003 + 1))),
        ),
        (
            "c".to_string(),
            Column::categories(
                vec!["low".into(), "mid".into(), "high".into(), "never".into()],
                (0..rows).map(|i| at(i, 6).map(|i| (i % 3) as i32 + 1)),
            )
            .unwrap(),
        ),
        (
            "bytes".to_string(),
            Column::bytes(
                (0..rows).map(|i| at(i, 7).map(|i| vec![(i % 250) as u8 + 1; i % 3 + 1])),
            ),
        ),
        (
            "dur".to_string(),
            Column::durations((0..rows).map(|i| at(i, 8).map(|i| i as i64 + 1))),
        ),
        (
            "per".to_string(),
            Column::periods(
                Frequency::Quarter,
                (0..rows).map(|i| at(i, 9).map(|i| i as i64 + 1)),
            ),
        ),
        (
            "file".to_string(),
            Column::file_refs((0..rows).map(|i| {
                at(i, 10).map(|i| {
                    (
                        format!("p{i}.jpg"),
                        (i % 4 != 2).then_some([(i % 250) as u8 + 1; 32]),
                    )
                })
            })),
        ),
        (
            "lst".to_string(),
            Column::float_lists(
                (0..rows).map(|i| at(i, 11).map(|i| vec![Some(i as f64 + 1.0), None, Some(0.5)])),
            ),
        ),
    ])
    .unwrap()
}

/// The array with the rows `gone` marked as missing and everything else left where it lies:
/// what the rows held is still there, under the marks.
fn marked(array: ArrayRef, gone: &[bool]) -> ArrayRef {
    let marks = NullBuffer::from(gone.iter().map(|gone| !gone).collect::<Vec<bool>>());
    let data = array
        .to_data()
        .into_builder()
        .nulls(Some(marks))
        .build()
        .unwrap();
    make_array(data)
}

/// The table [`every_type`] gives for `gone`, made another way: every row is given a value,
/// and the rows `gone` are then marked as missing over the values they hold.
fn over_other_bytes(rows: usize, gone: &dyn Fn(usize, usize) -> bool) -> Table {
    let whole = every_type(rows, &|_, _| false);
    let columns = whole
        .columns()
        .enumerate()
        .map(|(c, (name, column))| {
            let marks: Vec<bool> = (0..rows).map(|i| gone(i, c)).collect();
            let array = marked(column.to_arrow(), &marks);
            (
                name.clone(),
                Column::from_arrow_kept(array, column.ty()).unwrap(),
            )
        })
        .collect();
    Table::new(columns).unwrap()
}

fn looked_at(table: &Table) -> Vec<u8> {
    let mut bytes = Vec::new();
    zeff_columns::look_at_arrow_file(table, &mut bytes).unwrap();
    bytes
}

/// Every way a frame is written gives the same bytes for both tables, and the file read
/// back is the table.
fn written_as_one(made: &Table, built: &Table, what: &str) {
    assert!(made == built, "{what}: the tables are equal");
    let file = zeff_columns::write_arrow_file(built).unwrap();
    assert!(
        zeff_columns::write_arrow_file(made).unwrap() == file,
        "{what}: the Arrow file"
    );
    assert!(
        zeff_columns::write_ipc(made).unwrap() == zeff_columns::write_ipc(built).unwrap(),
        "{what}: the stream"
    );
    for packed in [false, true] {
        assert!(
            write_copy(made, packed).unwrap() == write_copy(built, packed).unwrap(),
            "{what}: the copy, packed {packed}"
        );
    }
    assert!(looked_at(made) == looked_at(built), "{what}: looked at");
    let back = zeff_columns::read_arrow_file(&file).unwrap();
    assert!(back.changes.is_empty(), "{what}");
    assert!(back.table == *built, "{what}: read back");
    assert!(
        zeff_columns::write_arrow_file(&back.table).unwrap() == file,
        "{what}: written again"
    );
    let copy = write_copy(made, false).unwrap();
    let mapped = read_copy(bytes::Bytes::from(copy.clone()), true).unwrap();
    assert!(mapped == *built, "{what}: the copy read where it lies");
    assert!(
        write_copy(&mapped, false).unwrap() == copy,
        "{what}: the copy written again"
    );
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
}

#[test]
fn a_table_whose_missing_values_lie_over_other_bytes_is_written_as_the_table_built_afresh() {
    let patterns: [(&str, Gone); 5] = [
        ("some", Box::new(|i, c| i.is_multiple_of(c % 4 + 2))),
        ("most", Box::new(|i, c| (i + c) % 5 != 0)),
        ("all", Box::new(|_, _| true)),
        ("none", Box::new(|_, _| false)),
        ("the last", Box::new(|i, _| i % 8 == 7)),
    ];
    for rows in [0usize, 1, 7, 8, 9, 64, 131] {
        for (name, gone) in &patterns {
            let built = every_type(rows, gone);
            let made = over_other_bytes(rows, gone);
            written_as_one(&made, &built, &format!("{rows} rows, {name} missing"));
        }
    }
    // A cut of such a table too, whose arrays begin part of the way into their buffers.
    let gone = |i: usize, c: usize| i.is_multiple_of(c % 4 + 2);
    let (built, made) = (every_type(131, &gone), over_other_bytes(131, &gone));
    for (from, len) in [(0, 9), (1, 8), (7, 64), (33, 17), (64, 67), (130, 1)] {
        written_as_one(
            &cut(&made, from, len),
            &cut(&built, from, len),
            &format!("rows {from} to {}", from + len),
        );
    }
}

/// The test above would pass on tables that had nothing under their missing values. They
/// have: each column's array holds, under a missing row, bytes its built twin does not.
#[test]
fn the_table_made_the_other_way_does_hold_other_bytes() {
    let gone = |i: usize, _: usize| i.is_multiple_of(2);
    let (built, made) = (every_type(9, &gone), over_other_bytes(9, &gone));
    let values = |table: &Table, name: &str| -> Vec<u8> {
        let data = table.column(name).unwrap().to_arrow().to_data();
        let last = data.buffers().len() - 1;
        data.buffers()[last].as_slice().to_vec()
    };
    for name in ["b", "i", "f", "s", "d", "t", "c", "bytes", "dur", "per"] {
        assert!(values(&made, name) != values(&built, name), "{name}");
    }
    // A record's fields and a list's items are still there under a missing row.
    let file = made.column("file").unwrap().to_arrow();
    assert_eq!(file.as_struct().column(0).null_count(), 0);
    let lists = made.column("lst").unwrap().to_arrow();
    assert_eq!(lists.as_list::<i64>().value_length(0), 3);
    assert_eq!(
        built
            .column("lst")
            .unwrap()
            .to_arrow()
            .as_list::<i64>()
            .value_length(0),
        0
    );
}

/// A frame read from a Parquet file is the frame that was saved, and is written as the same
/// Arrow file, type by type. The Parquet reader leaves a neighbouring value under a missing
/// one, so before step 30d the two files differed under the missing true-or-false values and
/// dates, and with them the hashes of two equal frames.
#[test]
fn a_frame_read_from_parquet_is_written_as_the_frame_that_was_saved() {
    // Rows enough for the reader to fill its buffers several times over, with runs of
    // missing values of every length.
    let gone =
        |i: usize, c: usize| (i * (c + 3) + i / 7).is_multiple_of(c % 5 + 2) || (i / 50) % 9 == c;
    let saved = every_type(3_000, &gone);
    let file = zeff_columns::parquet_write::write(&saved, None).unwrap();
    let read = zeff_columns::parquet::read(&file, None).unwrap().contents;
    assert!(read.changes.is_empty());
    assert!(read.table == saved);
    for (name, column) in saved.columns() {
        let one = |table: &Table| {
            let column = table.column(name).unwrap().clone();
            zeff_columns::write_arrow_file(&Table::new(vec![(name.clone(), column)]).unwrap())
                .unwrap()
        };
        assert!(
            one(&read.table) == one(&saved),
            "the column `{name}`, a {}",
            column.ty().name()
        );
    }
    written_as_one(&read.table, &saved, "read from Parquet");
    // Its first rows, and rows chosen from it, as those of the frame that was saved.
    written_as_one(&cut(&read.table, 0, 1_000), &cut(&saved, 0, 1_000), "a cut");
    let rows: Vec<usize> = (0..3_000).rev().step_by(3).collect();
    written_as_one(
        &read.table.take_rows(&rows),
        &saved.take_rows(&rows),
        "rows chosen",
    );
}

/// A table of one column that the engine carries: the array as another tool may have laid
/// it out.
fn carried(kind: Opaque, array: ArrayRef) -> Table {
    Table::new(vec![(
        "x".to_string(),
        Column::from_arrow(array, ColumnType::Opaque(kind)).unwrap(),
    )])
    .unwrap()
}

#[test]
fn a_list_of_one_length_has_missing_items_under_a_missing_row() {
    use arrow_array::{FixedSizeListArray, Float64Array};
    let field = Arc::new(Field::new("item", DataType::Float64, true));
    let pairs = |items: Vec<Option<f64>>| {
        FixedSizeListArray::new(
            field.clone(),
            2,
            Arc::new(Float64Array::from(items)),
            Some(NullBuffer::from(vec![true, false, true])),
        )
    };
    // Laid out by another tool, the missing pair still holds two numbers.
    let made = pairs(vec![
        Some(1.0),
        None,
        Some(7.5),
        Some(-0.0),
        Some(5.0),
        Some(6.0),
    ]);
    let built = pairs(vec![Some(1.0), None, None, None, Some(5.0), Some(6.0)]);
    written_as_one(
        &carried(Opaque::List, Arc::new(made)),
        &carried(Opaque::List, Arc::new(built)),
        "pairs",
    );
}

#[test]
fn a_record_has_missing_fields_under_a_missing_row_and_a_list_no_items() {
    use arrow_array::{Int64Array, LargeListArray, LargeStringArray, StructArray};
    use arrow_buffer::OffsetBuffer;
    let fields: arrow_schema::Fields = vec![
        Field::new("n", DataType::Int64, true),
        // A field that says it is never missing may be, under a missing record.
        Field::new("name", DataType::LargeUtf8, false),
    ]
    .into();
    let records = |n: Vec<Option<i64>>, names: Vec<Option<&str>>, marks: Vec<bool>| {
        StructArray::new(
            fields.clone(),
            vec![
                Arc::new(Int64Array::from(n)) as ArrayRef,
                Arc::new(LargeStringArray::from(names)) as ArrayRef,
            ],
            Some(NullBuffer::from(marks)),
        )
    };
    let made = records(
        vec![Some(4), Some(9), None],
        vec![Some("a"), Some("left behind"), Some("c")],
        vec![true, false, true],
    );
    let built = records(
        vec![Some(4), None, None],
        vec![Some("a"), None, Some("c")],
        vec![true, false, true],
    );
    written_as_one(
        &carried(Opaque::Record, Arc::new(made.clone())),
        &carried(Opaque::Record, Arc::new(built.clone())),
        "records",
    );
    // A list of such records: the second list is missing and holds two records, and the
    // record of the third is missing over its fields.
    let item = Arc::new(Field::new("item", DataType::Struct(fields.clone()), true));
    let made_lists = LargeListArray::new(
        item.clone(),
        OffsetBuffer::from_lengths([1, 2, 0]),
        Arc::new(made),
        Some(NullBuffer::from(vec![true, false, true])),
    );
    let built_lists = LargeListArray::new(
        item,
        OffsetBuffer::from_lengths([1, 0, 0]),
        Arc::new(built.slice(0, 1)),
        Some(NullBuffer::from(vec![true, false, true])),
    );
    written_as_one(
        &carried(Opaque::List, Arc::new(made_lists)),
        &carried(Opaque::List, Arc::new(built_lists)),
        "lists of records",
    );
    // Inside a list that is all there, a record that is missing over its fields.
    let whole = |records: StructArray| {
        LargeListArray::new(
            Arc::new(Field::new("item", DataType::Struct(fields.clone()), true)),
            OffsetBuffer::from_lengths([2, 1]),
            Arc::new(records),
            None,
        )
    };
    let made = records(
        vec![Some(4), Some(9), None],
        vec![Some("a"), Some("left behind"), Some("c")],
        vec![true, false, true],
    );
    let built = records(
        vec![Some(4), None, None],
        vec![Some("a"), None, Some("c")],
        vec![true, false, true],
    );
    written_as_one(
        &carried(Opaque::List, Arc::new(whole(made))),
        &carried(Opaque::List, Arc::new(whole(built))),
        "records in whole lists",
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// Whatever rows are missing, column by column, and whatever cut is taken.
    #[test]
    fn missing_rows_anywhere_are_written_as_the_table_built_afresh(
        marks in proptest::collection::vec(proptest::collection::vec(any::<bool>(), 41), COLUMNS),
        rows in 0usize..=41,
        from in 0usize..41,
        len in 0usize..41,
    ) {
        let gone = |i: usize, c: usize| marks[c][i];
        let (built, made) = (every_type(rows, &gone), over_other_bytes(rows, &gone));
        written_as_one(&made, &built, "the whole");
        let from = from.min(rows);
        let len = len.min(rows - from);
        written_as_one(&cut(&made, from, len), &cut(&built, from, len), "a cut");
    }
}
