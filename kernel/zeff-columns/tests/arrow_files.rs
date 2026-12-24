//! Arrow files another tool wrote (Language Reference, section 6.1): every Arrow type such a
//! file may hold is read as the Zeff type the table of `foreign.rs` gives, across several
//! record batches and through LZ4, with what the reading changed reported and nothing else
//! touched. The files here are built with the Arrow crate itself, type by type. The files R
//! writes are read in the data package's tests.

use arrow_array::builder::{
    BinaryViewBuilder, FixedSizeBinaryBuilder, StringDictionaryBuilder, StringViewBuilder,
};
use arrow_array::types::{Int8Type, Int16Type, UInt8Type};
use arrow_array::{
    Array, ArrayRef, BinaryArray, BooleanArray, Date32Array, Date64Array, Decimal128Array,
    DictionaryArray, DurationNanosecondArray, DurationSecondArray, Float16Array, Float32Array,
    Float64Array, Int8Array, Int16Array, Int32Array, Int64Array, LargeStringArray, ListArray,
    NullArray, RecordBatch, StringArray, StructArray, Time32SecondArray, Time64MicrosecondArray,
    TimestampMillisecondArray, TimestampNanosecondArray, TimestampSecondArray, UInt8Array,
    UInt16Array, UInt32Array, UInt64Array,
};
use arrow_ipc::CompressionType;
use arrow_ipc::writer::{FileWriter, IpcWriteOptions, StreamWriter};
use arrow_schema::{DataType, Field, IntervalUnit, Schema};
use std::sync::Arc;
use zeff_columns::{
    Change, Column, ColumnType, ForeignError, IpcError, Opaque, Table, Value, arrow_file_schema,
    read_arrow_file,
};

/// An Arrow file of the batches given, each a list of named arrays, as another tool would
/// write it: no extension names, any types.
fn file_of(batches: &[Vec<(&str, ArrayRef)>], compression: Option<CompressionType>) -> Vec<u8> {
    let schema = Arc::new(Schema::new(
        batches[0]
            .iter()
            .map(|(name, array)| Field::new(*name, array.data_type().clone(), true))
            .collect::<Vec<_>>(),
    ));
    let options = IpcWriteOptions::default()
        .try_with_compression(compression)
        .unwrap();
    let mut bytes = Vec::new();
    {
        let mut writer = FileWriter::try_new_with_options(&mut bytes, &schema, options).unwrap();
        for batch in batches {
            let arrays: Vec<ArrayRef> = batch.iter().map(|(_, array)| array.clone()).collect();
            writer
                .write(&RecordBatch::try_new(schema.clone(), arrays).unwrap())
                .unwrap();
        }
        writer.finish().unwrap();
    }
    bytes
}

fn one(name: &str, array: ArrayRef) -> Vec<u8> {
    file_of(&[vec![(name, array)]], None)
}

/// The column of a file of one column, with what reading it changed.
fn read_one(array: ArrayRef) -> (Column, Vec<Change>) {
    let ty = array.data_type().clone();
    let bytes = one("x", array);
    let contents = read_arrow_file(&bytes).unwrap_or_else(|e| panic!("{ty}: {e}"));
    let column = contents.table.column("x").unwrap().clone();
    // The schema alone gives the type the reading gives.
    assert_eq!(
        arrow_file_schema(&bytes).unwrap(),
        [("x".to_string(), column.ty())],
        "{ty}"
    );
    let changes = contents.changes.into_iter().map(|(_, c)| c).collect();
    (column, changes)
}

fn values(column: &Column) -> Vec<String> {
    (0..column.len())
        .map(|row| match column.get(row).unwrap() {
            Value::Na => "NA".to_string(),
            Value::Bool(b) => b.to_string(),
            Value::Int(i) => i.to_string(),
            Value::Float(x) => format!("{x:?}"),
            Value::Str(s) => format!("{s:?}"),
            Value::Date(d) => format!("day {d}"),
            Value::DateTime(t) => format!("{t} us"),
            Value::Category(label) => format!("<{label}>"),
            Value::Opaque(summary) => summary,
        })
        .collect()
}

#[test]
fn whole_numbers_of_every_width_are_ints() {
    let cases: Vec<(ArrayRef, Vec<&str>)> = vec![
        (
            Arc::new(Int8Array::from(vec![Some(-128), None, Some(127)])),
            vec!["-128", "NA", "127"],
        ),
        (
            Arc::new(Int16Array::from(vec![Some(-32_768), None, Some(32_767)])),
            vec!["-32768", "NA", "32767"],
        ),
        (
            Arc::new(Int32Array::from(vec![Some(i32::MIN), None, Some(i32::MAX)])),
            vec!["-2147483648", "NA", "2147483647"],
        ),
        (
            Arc::new(Int64Array::from(vec![Some(i64::MIN), None, Some(i64::MAX)])),
            vec!["-9223372036854775808", "NA", "9223372036854775807"],
        ),
        (
            Arc::new(UInt8Array::from(vec![Some(0), None, Some(255)])),
            vec!["0", "NA", "255"],
        ),
        (
            Arc::new(UInt16Array::from(vec![Some(0), None, Some(65_535)])),
            vec!["0", "NA", "65535"],
        ),
        (
            Arc::new(UInt32Array::from(vec![Some(0), None, Some(u32::MAX)])),
            vec!["0", "NA", "4294967295"],
        ),
        (
            Arc::new(UInt64Array::from(vec![
                Some(0),
                None,
                Some(i64::MAX as u64),
            ])),
            vec!["0", "NA", "9223372036854775807"],
        ),
    ];
    for (array, expected) in cases {
        let ty = array.data_type().clone();
        let (column, changes) = read_one(array);
        assert_eq!(column.ty(), ColumnType::Int, "{ty}");
        assert_eq!(values(&column), expected, "{ty}");
        assert_eq!(changes, [], "{ty}");
    }
    // A whole number beyond 64 signed bits is no Int, and is not made a Float in silence.
    let beyond = one(
        "n",
        Arc::new(UInt64Array::from(vec![Some(1), Some(u64::MAX)])),
    );
    assert_eq!(
        read_arrow_file(&beyond),
        Err(IpcError::Foreign {
            field: "n".to_string(),
            error: ForeignError::OutOfRange {
                row: 1,
                value: "18446744073709551615".to_string(),
                ty: "Int"
            }
        })
    );
}

#[test]
fn decimal_numbers_are_floats_and_nan_is_na() {
    let (column, changes) = read_one(Arc::new(Float64Array::from(vec![
        Some(1.5),
        None,
        Some(f64::NAN),
        Some(f64::NEG_INFINITY),
        Some(-0.0),
        Some(f64::NAN),
    ])));
    assert_eq!(column.ty(), ColumnType::Float);
    assert_eq!(values(&column), ["1.5", "NA", "NA", "-inf", "-0.0", "NA"]);
    assert_eq!(changes, [Change::NanAsNa(2)]);

    // 32 bits widen exactly: 0.1 as 32 bits is not 0.1 as 64, and is kept as it was.
    let (column, changes) = read_one(Arc::new(Float32Array::from(vec![
        Some(0.1_f32),
        None,
        Some(f32::NAN),
        Some(16_777_217.0),
    ])));
    assert_eq!(
        values(&column),
        ["0.10000000149011612", "NA", "NA", "16777216.0"]
    );
    assert_eq!(changes, [Change::NanAsNa(1)]);

    let (column, changes) = read_one(Arc::new(Float16Array::from(vec![
        Some(half_of(0.5)),
        None,
        Some(half_of(-2.0)),
    ])));
    assert_eq!(values(&column), ["0.5", "NA", "-2.0"]);
    assert_eq!(changes, []);

    // A fixed-point decimal is the nearest Float, and the reader is told.
    let decimal = Decimal128Array::from(vec![Some(12_345), None, Some(-5), Some(10)])
        .with_precision_and_scale(10, 2)
        .unwrap();
    let (column, changes) = read_one(Arc::new(decimal));
    assert_eq!(column.ty(), ColumnType::Float);
    assert_eq!(values(&column), ["123.45", "NA", "-0.05", "0.1"]);
    assert_eq!(changes, [Change::DecimalAsFloat]);
}

/// A 16-bit float of the value given.
fn half_of(x: f32) -> <arrow_array::types::Float16Type as arrow_array::ArrowPrimitiveType>::Native {
    <arrow_array::types::Float16Type as arrow_array::ArrowPrimitiveType>::Native::from_f32(x)
}

#[test]
fn text_and_booleans_and_a_column_of_nothing() {
    let (column, changes) = read_one(Arc::new(BooleanArray::from(vec![
        Some(true),
        None,
        Some(false),
    ])));
    assert_eq!(column.ty(), ColumnType::Bool);
    assert_eq!(values(&column), ["true", "NA", "false"]);
    assert_eq!(changes, []);

    let expected = ["\"a\"", "NA", "\"\"", "\"naïve café\""];
    let text = vec![Some("a"), None, Some(""), Some("naïve café")];
    let mut view = StringViewBuilder::new();
    for value in &text {
        view.append_option(*value);
    }
    let arrays: Vec<ArrayRef> = vec![
        Arc::new(StringArray::from(text.clone())),
        Arc::new(LargeStringArray::from(text.clone())),
        Arc::new(view.finish()),
    ];
    for array in arrays {
        let ty = array.data_type().clone();
        let (column, changes) = read_one(array);
        assert_eq!(column.ty(), ColumnType::Str, "{ty}");
        assert_eq!(values(&column), expected, "{ty}");
        assert_eq!(changes, [], "{ty}");
    }

    // A column of Arrow's null type holds nothing: text, every value missing.
    let (column, changes) = read_one(Arc::new(NullArray::new(3)));
    assert_eq!(column.ty(), ColumnType::Str);
    assert_eq!(values(&column), ["NA", "NA", "NA"]);
    assert_eq!(changes, []);
}

#[test]
fn dates_and_times_of_every_unit() {
    let (column, _) = read_one(Arc::new(Date32Array::from(vec![Some(0), None, Some(-1)])));
    assert_eq!(values(&column), ["day 0", "NA", "day -1"]);
    // Milliseconds: the day they fall in, before 1970 too.
    let (column, changes) = read_one(Arc::new(Date64Array::from(vec![
        Some(86_400_000),
        None,
        Some(-1),
        Some(-86_400_000),
        Some(86_399_999),
    ])));
    assert_eq!(column.ty(), ColumnType::Date);
    assert_eq!(
        values(&column),
        ["day 1", "NA", "day -1", "day -1", "day 0"]
    );
    assert_eq!(changes, []);

    // Seconds and milliseconds are multiplied. No zone, or UTC, says nothing.
    let (column, changes) = read_one(Arc::new(TimestampSecondArray::from(vec![
        Some(1),
        None,
        Some(-1),
    ])));
    assert_eq!(column.ty(), ColumnType::DateTime);
    assert_eq!(values(&column), ["1000000 us", "NA", "-1000000 us"]);
    assert_eq!(changes, []);
    let (column, changes) = read_one(Arc::new(
        TimestampMillisecondArray::from(vec![Some(1_500), None]).with_timezone("UTC"),
    ));
    assert_eq!(values(&column), ["1500000 us", "NA"]);
    assert_eq!(changes, []);

    // A zone is named, and the instants are kept. Nanoseconds are cut to the microsecond
    // below, before 1970 too, and the values that lost digits are counted.
    let (column, changes) = read_one(Arc::new(
        TimestampNanosecondArray::from(vec![Some(1_000), Some(1_999), None, Some(-1), Some(2_000)])
            .with_timezone("Europe/Paris"),
    ));
    assert_eq!(values(&column), ["1 us", "1 us", "NA", "-1 us", "2 us"]);
    assert_eq!(
        changes,
        [
            Change::TimeZone("Europe/Paris".to_string()),
            Change::FinerThanMicroseconds(2)
        ]
    );

    // A count of seconds too large for microseconds in 64 bits is refused with its row.
    let beyond = one(
        "at",
        Arc::new(TimestampSecondArray::from(vec![
            Some(0),
            Some(i64::MAX / 1000),
        ])),
    );
    assert_eq!(
        read_arrow_file(&beyond),
        Err(IpcError::Foreign {
            field: "at".to_string(),
            error: ForeignError::OutOfRange {
                row: 1,
                value: format!("{} s", i64::MAX / 1000),
                ty: "DateTime"
            }
        })
    );

    // A time of day has no type in Zeff: text, said.
    let (column, changes) = read_one(Arc::new(Time32SecondArray::from(vec![
        Some(34_200),
        None,
        Some(0),
    ])));
    assert_eq!(column.ty(), ColumnType::Str);
    assert_eq!(values(&column), ["\"09:30:00\"", "NA", "\"00:00:00\""]);
    assert_eq!(changes, [Change::TimeOfDayAsText]);
    let (column, _) = read_one(Arc::new(Time64MicrosecondArray::from(vec![Some(
        86_399_500_000,
    )])));
    assert_eq!(values(&column), ["\"23:59:59.5\""]);

    // A duration of any unit is a Duration, in microseconds.
    let (column, changes) = read_one(Arc::new(DurationSecondArray::from(vec![
        Some(90),
        None,
        Some(3_600),
        Some(-86_400 * 3 - 4 * 3_600),
    ])));
    assert_eq!(column.ty(), ColumnType::Opaque(Opaque::Duration));
    assert_eq!(values(&column), ["00:01:30", "NA", "01:00", "-3d 04:00"]);
    assert_eq!(changes, []);
    let (column, changes) = read_one(Arc::new(DurationNanosecondArray::from(vec![
        Some(7_500_000_000),
        Some(1),
    ])));
    assert_eq!(values(&column), ["00:00:07.5", "00:00"]);
    assert_eq!(changes, [Change::FinerThanMicroseconds(1)]);
}

#[test]
fn a_dictionary_of_text_is_a_category_and_any_other_is_its_values() {
    // R writes a factor with 8-bit codes. The levels are the dictionary, in its order, with
    // the level no row has.
    let levels = StringArray::from(vec!["lo", "mid", "hi"]);
    let keys = Int8Array::from(vec![Some(0), Some(2), None, Some(0)]);
    let factor = DictionaryArray::<Int8Type>::try_new(keys, Arc::new(levels)).unwrap();
    let (column, changes) = read_one(Arc::new(factor));
    assert_eq!(column.ty(), ColumnType::Category);
    assert_eq!(column.levels(), Some(vec!["lo", "mid", "hi"]));
    assert_eq!(values(&column), ["<lo>", "<hi>", "NA", "<lo>"]);
    assert!(!column.is_ordered());
    assert_eq!(changes, []);

    // Arrow allows a value twice in a dictionary, and a missing one. A category has each
    // level once, and `NA` is no level.
    let levels = LargeStringArray::from(vec![Some("a"), Some("b"), Some("a"), None]);
    let keys = UInt8Array::from(vec![Some(0), Some(1), Some(2), Some(3), None]);
    let untidy = DictionaryArray::<UInt8Type>::try_new(keys, Arc::new(levels)).unwrap();
    let (column, _) = read_one(Arc::new(untidy));
    assert_eq!(column.levels(), Some(vec!["a", "b"]));
    assert_eq!(values(&column), ["<a>", "<b>", "<a>", "NA", "NA"]);

    // A dictionary of numbers is a way of packing them: the numbers.
    let numbers = Float64Array::from(vec![2.5, 10.0]);
    let keys = Int16Array::from(vec![Some(1), None, Some(0), Some(1)]);
    let packed = DictionaryArray::<Int16Type>::try_new(keys, Arc::new(numbers)).unwrap();
    let (column, changes) = read_one(Arc::new(packed));
    assert_eq!(column.ty(), ColumnType::Float);
    assert_eq!(values(&column), ["10.0", "NA", "2.5", "10.0"]);
    assert_eq!(changes, []);
}

#[test]
fn an_ordered_dictionary_is_an_ordered_category() {
    let mut builder = StringDictionaryBuilder::<Int8Type>::new();
    builder.append_value("lo");
    builder.append_value("hi");
    builder.append_null();
    let array: ArrayRef = Arc::new(builder.finish());
    let schema = Arc::new(Schema::new(vec![
        Field::new("o", array.data_type().clone(), true).with_dict_is_ordered(true),
    ]));
    let mut bytes = Vec::new();
    {
        let mut writer = FileWriter::try_new(&mut bytes, &schema).unwrap();
        writer
            .write(&RecordBatch::try_new(schema.clone(), vec![array]).unwrap())
            .unwrap();
        writer.finish().unwrap();
    }
    let table = read_arrow_file(&bytes).unwrap().table;
    let column = table.column("o").unwrap();
    assert!(column.is_ordered());
    assert_eq!(column.levels(), Some(vec!["lo", "hi"]));
}

#[test]
fn lists_records_and_binary_are_carried_as_opaque_columns() {
    let list = ListArray::from_iter_primitive::<arrow_array::types::Float64Type, _, _>(vec![
        Some(vec![Some(1.0), Some(2.0), Some(3.0)]),
        None,
        Some(vec![]),
    ]);
    let (column, changes) = read_one(Arc::new(list));
    assert_eq!(column.ty(), ColumnType::Opaque(Opaque::List));
    assert_eq!(values(&column), ["<list 3>", "NA", "<list 0>"]);
    assert_eq!(changes, []);

    let record = StructArray::from(vec![
        (
            Arc::new(Field::new("a", DataType::Int32, true)),
            Arc::new(Int32Array::from(vec![1, 2, 3])) as ArrayRef,
        ),
        (
            Arc::new(Field::new("z", DataType::Utf8, true)),
            Arc::new(StringArray::from(vec![Some("u"), None, Some("w")])) as ArrayRef,
        ),
    ]);
    let (column, _) = read_one(Arc::new(record));
    assert_eq!(column.ty(), ColumnType::Opaque(Opaque::Record));
    assert_eq!(values(&column), ["<record 2>", "<record 2>", "<record 2>"]);

    let expected = ["<bytes 3 B>", "NA", "<bytes 0 B>"];
    let raw: Vec<Option<&[u8]>> = vec![Some(&[1, 2, 3]), None, Some(&[])];
    let mut view = BinaryViewBuilder::new();
    for value in &raw {
        view.append_option(*value);
    }
    let (column, _) = read_one(Arc::new(BinaryArray::from(raw.clone())));
    assert_eq!(column.ty(), ColumnType::Opaque(Opaque::Bytes));
    assert_eq!(values(&column), expected);
    let (column, _) = read_one(Arc::new(view.finish()));
    assert_eq!(values(&column), expected);
    let mut fixed = FixedSizeBinaryBuilder::new(2);
    fixed.append_value([1, 2]).unwrap();
    fixed.append_null();
    let (column, _) = read_one(Arc::new(fixed.finish()));
    assert_eq!(column.ty(), ColumnType::Opaque(Opaque::Bytes));
    assert_eq!(values(&column), ["<bytes 2 B>", "NA"]);
}

#[test]
fn a_type_zeff_has_none_for_is_refused_with_its_column() {
    let interval = arrow_array::IntervalYearMonthArray::from(vec![Some(14), None]);
    assert_eq!(
        interval.data_type(),
        &DataType::Interval(IntervalUnit::YearMonth)
    );
    let bytes = one("gap", Arc::new(interval));
    let expected = Err(IpcError::Foreign {
        field: "gap".to_string(),
        error: ForeignError::NoType("Interval(YearMonth)".to_string()),
    });
    assert_eq!(read_arrow_file(&bytes), expected);
    assert_eq!(
        arrow_file_schema(&bytes).map(|_| ()),
        expected.map(|_: zeff_columns::FileContents| ())
    );
}

#[test]
fn several_batches_are_joined_and_lz4_and_zstd_are_unpacked() {
    let batch = |from: i32, words: [&str; 2], keys: [i8; 2]| -> Vec<(&'static str, ArrayRef)> {
        let levels = StringArray::from(vec!["lo", "mid", "hi"]);
        let factor =
            DictionaryArray::<Int8Type>::try_new(Int8Array::from(keys.to_vec()), Arc::new(levels))
                .unwrap();
        vec![
            (
                "id",
                Arc::new(Int32Array::from(vec![from, from + 1])) as ArrayRef,
            ),
            (
                "word",
                Arc::new(StringArray::from(words.to_vec())) as ArrayRef,
            ),
            ("level", Arc::new(factor) as ArrayRef),
        ]
    };
    let batches = [
        batch(1, ["a", "b"], [0, 2]),
        batch(3, ["c", "d"], [1, 1]),
        batch(5, ["e", "f"], [2, 0]),
    ];
    let expected = Table::new(vec![
        ("id".to_string(), Column::ints((1..=6).map(Some))),
        (
            "word".to_string(),
            Column::strs(["a", "b", "c", "d", "e", "f"].map(Some)),
        ),
        (
            "level".to_string(),
            Column::categories(
                vec!["lo".into(), "mid".into(), "hi".into()],
                [0, 2, 1, 1, 2, 0].map(Some),
            )
            .unwrap(),
        ),
    ])
    .unwrap();
    for compression in [
        None,
        Some(CompressionType::LZ4_FRAME),
        Some(CompressionType::ZSTD),
    ] {
        let bytes = file_of(&batches, compression);
        let contents = read_arrow_file(&bytes).unwrap();
        assert_eq!(contents.table, expected, "{compression:?}");
        assert_eq!(contents.changes, []);
    }
    // A file of no batch has its columns and no rows.
    let schema = Arc::new(Schema::new(vec![
        Field::new("id", DataType::Int32, true),
        Field::new("word", DataType::Utf8, true),
    ]));
    let mut bytes = Vec::new();
    {
        let mut writer = FileWriter::try_new(&mut bytes, &schema).unwrap();
        writer.finish().unwrap();
    }
    let table = read_arrow_file(&bytes).unwrap().table;
    assert_eq!(table.names(), ["id", "word"]);
    assert_eq!(table.rows(), 0);
    assert_eq!(table.column("id").unwrap().ty(), ColumnType::Int);
    // A stream of several batches, as `write_ipc_stream` of R writes it, is read the same way.
    let schema = Arc::new(Schema::new(
        batches[0]
            .iter()
            .map(|(name, array)| Field::new(*name, array.data_type().clone(), true))
            .collect::<Vec<_>>(),
    ));
    let mut stream = Vec::new();
    {
        let mut writer = StreamWriter::try_new(&mut stream, &schema).unwrap();
        for batch in &batches {
            let arrays: Vec<ArrayRef> = batch.iter().map(|(_, array)| array.clone()).collect();
            writer
                .write(&RecordBatch::try_new(schema.clone(), arrays).unwrap())
                .unwrap();
        }
        writer.finish().unwrap();
    }
    assert_eq!(read_arrow_file(&stream).unwrap().table, expected);
}

#[test]
fn the_dictionaries_of_a_stream_are_joined_as_levels() {
    // A stream may give a column a new dictionary with each batch. The levels are those of
    // the first, in its order, then each value of a later one that the earlier ones lack,
    // with the values no row has.
    let batch = |levels: &[&str], keys: &[Option<i8>]| -> ArrayRef {
        Arc::new(
            DictionaryArray::<Int8Type>::try_new(
                Int8Array::from(keys.to_vec()),
                Arc::new(StringArray::from(levels.to_vec())),
            )
            .unwrap(),
        )
    };
    let batches = [
        batch(&["b", "a"], &[Some(1), Some(0), None]),
        batch(&["a", "c", "spare"], &[Some(1), Some(0)]),
        batch(&[], &[None, None]),
        batch(&["spare", "b", "d"], &[Some(2), None, Some(1)]),
    ];
    let schema = Arc::new(Schema::new(vec![Field::new(
        "g",
        batches[0].data_type().clone(),
        true,
    )]));
    let mut stream = Vec::new();
    {
        let mut writer = StreamWriter::try_new(&mut stream, &schema).unwrap();
        for batch in &batches {
            writer
                .write(&RecordBatch::try_new(schema.clone(), vec![batch.clone()]).unwrap())
                .unwrap();
        }
        writer.finish().unwrap();
    }
    let table = read_arrow_file(&stream).unwrap().table;
    let g = table.column("g").unwrap();
    assert_eq!(g.levels(), Some(vec!["b", "a", "c", "spare", "d"]));
    assert_eq!(
        values(g),
        [
            "<a>", "<b>", "NA", "<c>", "<a>", "NA", "NA", "<d>", "NA", "<b>"
        ]
    );
}

#[test]
fn a_dictionary_of_no_values_is_a_category_of_missing_values() {
    let none = DictionaryArray::<Int8Type>::try_new(
        Int8Array::from(vec![None, None, None]),
        Arc::new(StringArray::from(Vec::<&str>::new())),
    )
    .unwrap();
    let (column, changes) = read_one(Arc::new(none));
    assert_eq!(column.ty(), ColumnType::Category);
    assert_eq!(column.levels(), Some(vec![]));
    assert_eq!(values(&column), ["NA", "NA", "NA"]);
    assert_eq!(changes, []);
}

#[test]
fn the_columns_asked_for_are_read_in_the_order_asked() {
    let bytes = file_of(
        &[vec![
            ("id", Arc::new(Int32Array::from(vec![1, 2])) as ArrayRef),
            (
                "word",
                Arc::new(StringArray::from(vec!["a", "b"])) as ArrayRef,
            ),
            (
                "x",
                Arc::new(Float64Array::from(vec![0.5, 1.5])) as ArrayRef,
            ),
        ]],
        None,
    );
    let whole = read_arrow_file(&bytes).unwrap().table;
    let asked = ["x".to_owned(), "id".to_owned()];
    let some = zeff_columns::read_arrow_file_columns(&bytes, Some(&asked))
        .unwrap()
        .table;
    assert_eq!(some.names(), ["x", "id"]);
    assert_eq!(some.column("x"), whole.column("x"));
    assert_eq!(some.column("id"), whole.column("id"));
    assert_eq!(
        zeff_columns::read_arrow_file_columns(&bytes, None)
            .unwrap()
            .table,
        whole
    );
    // The names and the types of the columns asked for come from the schema alone, and are
    // those the read gives.
    assert_eq!(
        zeff_columns::arrow_file_names(&bytes).unwrap(),
        ["id", "word", "x"]
    );
    assert_eq!(
        zeff_columns::arrow_file_schema_columns(&bytes, &asked).unwrap(),
        [
            ("x".to_owned(), ColumnType::Float),
            ("id".to_owned(), ColumnType::Int)
        ]
    );
    assert_eq!(
        zeff_columns::arrow_file_schema_columns(&bytes, &["X".to_owned()]).unwrap_err(),
        zeff_columns::read_arrow_file_columns(&bytes, Some(&["X".to_owned()])).unwrap_err()
    );
    let missing = zeff_columns::read_arrow_file_columns(&bytes, Some(&["X".to_owned()]));
    assert_eq!(
        missing.unwrap_err(),
        IpcError::NoColumn {
            name: "X".to_owned(),
            names: ["id", "word", "x"].map(str::to_owned).to_vec(),
        }
    );
}

#[test]
fn two_columns_of_one_name_are_refused() {
    let bytes = file_of(
        &[vec![
            ("x", Arc::new(Int32Array::from(vec![1])) as ArrayRef),
            ("x", Arc::new(Int32Array::from(vec![2])) as ArrayRef),
        ]],
        None,
    );
    assert_eq!(
        read_arrow_file(&bytes),
        Err(IpcError::RepeatedName("x".to_string()))
    );
}

/// A damaged file is refused and never stops the engine (release 0.11.0, step 66, where the
/// fuzz target of the reader met a stop inside the Arrow crate). One byte is changed at every
/// place of a small file and in two ways, and each file is read or refused. Some of them
/// stop the Arrow crate, which the reader turns into its own words for a damaged file.
#[test]
fn a_file_cut_short_or_damaged_is_refused_and_never_stops_the_engine() {
    let columns = |from: i32| -> Vec<(&str, ArrayRef)> {
        vec![
            (
                "id",
                Arc::new(Int32Array::from(vec![from, from + 1, from + 2])) as ArrayRef,
            ),
            (
                "word",
                Arc::new(StringArray::from(vec![Some("a"), None, Some("ccc")])) as ArrayRef,
            ),
            (
                "flag",
                Arc::new(BooleanArray::from(vec![Some(true), Some(false), None])) as ArrayRef,
            ),
        ]
    };
    let mut stopped = 0;
    let mut refused = 0;
    for packing in [None, Some(CompressionType::LZ4_FRAME)] {
        let bytes = file_of(&[columns(1), columns(4)], packing);
        assert_eq!(read_arrow_file(&bytes).unwrap().table.rows(), 6);
        for length in 0..bytes.len() {
            assert!(
                read_arrow_file(&bytes[..length]).is_err(),
                "cut to {length} bytes"
            );
            let _ = arrow_file_schema(&bytes[..length]);
        }
        for place in 0..bytes.len() {
            for change in [0x01u8, 0xff] {
                let mut damaged = bytes.clone();
                damaged[place] ^= change;
                let _ = arrow_file_schema(&damaged);
                let _ = zeff_columns::arrow_file_names(&damaged);
                match read_arrow_file(&damaged) {
                    Ok(_) => {}
                    Err(IpcError::Malformed(said))
                        if said == "a batch of the file is not as the format says" =>
                    {
                        stopped += 1;
                    }
                    Err(_) => refused += 1,
                }
            }
        }
    }
    assert!(refused > 0);
    assert!(stopped > 0, "no change of a byte stopped the Arrow crate");
}

/// A batch that the footer places outside the file is refused before the Arrow crate is asked
/// for it (release 0.11.0, step 66). The crate asks for the memory of a batch, by the lengths
/// the footer gives, before it reads the batch: with one byte of a length changed, the test
/// above asked for more memory than the machine has, and the system ended it. Each byte of
/// the footer is changed here in turn. The walk over the footer is asked first, and reads no
/// batch, so that this test fails, and does no more, where the walk lets such a file by.
#[test]
fn a_batch_the_footer_places_outside_the_file_is_refused_before_it_is_read() {
    let column = |from: i32| {
        vec![(
            "id",
            Arc::new(Int32Array::from(vec![from, from + 1, from + 2])) as ArrayRef,
        )]
    };
    let bytes = file_of(&[column(1), column(4)], None);
    assert_eq!(zeff_columns::copy_unpacks_to(&bytes), Some(0));
    // The footer lies before the last ten bytes, which give its length and the format's name.
    let trailer_at = bytes.len() - 10;
    let length = i32::from_le_bytes(bytes[trailer_at..trailer_at + 4].try_into().unwrap());
    let footer_at = trailer_at - length as usize;
    let mut outside = 0;
    for place in footer_at..trailer_at {
        let mut damaged = bytes.clone();
        damaged[place] ^= 0x40;
        if zeff_columns::copy_unpacks_to(&damaged).is_some() {
            continue;
        }
        outside += 1;
        assert_eq!(
            read_arrow_file(&damaged).map(|read| read.table.rows()),
            Err(IpcError::Malformed(
                "the footer places a batch outside the file".to_owned()
            )),
            "byte {place} of the file"
        );
    }
    // Two batches, each placed by a position and two lengths, of twenty bytes together.
    assert!(outside >= 20, "{outside} changes were refused");
}
