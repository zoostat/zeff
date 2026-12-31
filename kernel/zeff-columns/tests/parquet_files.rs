//! The Parquet reader on files made here by the Parquet crate's own writer (release 0.11.0,
//! step 19): each packing, a file with no Arrow schema in it, several row groups, pages of
//! the second version, columns without dictionaries, `columns`, and files that are not
//! whole. The files of R's `arrow` are read in `packages/tier1/data/tests/parquet_r.rs`.

use arrow_array::types::Int32Type;
use arrow_array::{
    ArrayRef, BooleanArray, DictionaryArray, Float64Array, Int32Array, Int64Array, RecordBatch,
    StringArray,
};
use arrow_schema::{DataType, Field, Schema};
use parquet::arrow::ArrowWriter;
use parquet::arrow::arrow_writer::ArrowWriterOptions;
use parquet::basic::{BrotliLevel, Compression, GzipLevel, ZstdLevel};
use parquet::data_type::{ByteArray, FixedLenByteArray, FixedLenByteArrayType, Int96, Int96Type};
use parquet::file::metadata::{
    ColumnChunkMetaData, ParquetMetaData, ParquetMetaDataBuilder, ParquetMetaDataReader,
    ParquetMetaDataWriter, RowGroupMetaData,
};
use parquet::file::properties::{WriterProperties, WriterVersion};
use parquet::file::writer::SerializedFileWriter;
use parquet::schema::parser::parse_message_type;
use std::sync::Arc;
use zeff_columns::parquet::{ReadError, facts, names, read, schema_columns_asked};
use zeff_columns::{Change, IpcError, Table, Value};

/// A dictionary column of these labels, each row by its place among them.
fn labelled(labels: &[&str], rows: &[Option<i32>]) -> ArrayRef {
    Arc::new(
        DictionaryArray::<Int32Type>::try_new(
            Int32Array::from(rows.to_vec()),
            Arc::new(StringArray::from(labels.to_vec())),
        )
        .unwrap(),
    )
}

/// A batch of five columns and `n` rows, starting at row `from`: whole numbers, numbers with
/// one missing in seven, text with one missing in five, truth values, and a dictionary.
fn batch(from: usize, n: usize, labels: &[&str]) -> RecordBatch {
    let rows = from..from + n;
    let id: Int64Array = rows.clone().map(|i| Some(i as i64 + 1)).collect();
    let x: Float64Array = rows
        .clone()
        .map(|i| (i % 7 != 3).then(|| i as f64 / 8.0))
        .collect();
    let s: StringArray = rows
        .clone()
        .map(|i| (i % 5 != 4).then(|| format!("ç{}", i % 11)))
        .collect();
    let b: BooleanArray = rows.clone().map(|i| Some(i % 3 == 0)).collect();
    let g = labelled(
        labels,
        &rows
            .map(|i| (i % 6 != 5).then_some((i % 2) as i32))
            .collect::<Vec<_>>(),
    );
    let schema = Schema::new(vec![
        Field::new("id", DataType::Int64, true),
        Field::new("x", DataType::Float64, true),
        Field::new("s", DataType::Utf8, true),
        Field::new("b", DataType::Boolean, true),
        Field::new(
            "g",
            DataType::Dictionary(Box::new(DataType::Int32), Box::new(DataType::Utf8)),
            true,
        ),
    ]);
    RecordBatch::try_new(
        Arc::new(schema),
        vec![Arc::new(id), Arc::new(x), Arc::new(s), Arc::new(b), g],
    )
    .unwrap()
}

/// The batches as a Parquet file, each batch a row group of its own.
fn file(batches: &[RecordBatch], properties: WriterProperties, with_schema: bool) -> Vec<u8> {
    let options = ArrowWriterOptions::new()
        .with_properties(properties)
        .with_skip_arrow_metadata(!with_schema);
    let mut writer =
        ArrowWriter::try_new_with_options(Vec::new(), batches[0].schema(), options).unwrap();
    for batch in batches {
        writer.write(batch).unwrap();
        writer.flush().unwrap();
    }
    writer.into_inner().unwrap()
}

fn packed(compression: Compression) -> WriterProperties {
    WriterProperties::builder()
        .set_compression(compression)
        .build()
}

/// Every value of a table, column by column, for comparing two readings.
fn values(table: &Table) -> Vec<(String, &'static str, Vec<String>)> {
    table
        .columns()
        .map(|(name, column)| {
            let cells = (0..column.len())
                .map(|row| format!("{:?}", column.get(row).unwrap()))
                .collect();
            (name.to_owned(), column.ty().name(), cells)
        })
        .collect()
}

const LABELS: &[&str] = &["low", "high", "never"];

#[test]
fn every_packing_reads_to_the_same_table() {
    let rows = batch(0, 300, LABELS);
    let plain = read(
        &file(
            std::slice::from_ref(&rows),
            packed(Compression::UNCOMPRESSED),
            true,
        ),
        None,
    )
    .unwrap();
    assert!(plain.packed_with.is_empty());
    assert_eq!(plain.columns_in_file, 5);
    assert!(
        plain
            .written_by
            .as_deref()
            .unwrap()
            .starts_with("parquet-rs")
    );
    let table = &plain.contents.table;
    assert_eq!((table.rows(), table.n_cols()), (300, 5));
    let types: Vec<&str> = table.columns().map(|(_, c)| c.ty().name()).collect();
    assert_eq!(types, ["Int", "Float", "Str", "Bool", "Category"]);
    assert_eq!(table.column("id").unwrap().get(299), Some(Value::Int(300)));
    assert_eq!(table.column("x").unwrap().get(3), Some(Value::Na));
    assert_eq!(table.column("s").unwrap().get(12), Some(Value::Str("ç1")));
    // The levels are the dictionary the file has. The Parquet crate's writer puts in it
    // the values the rows hold, so the label no row has is not in the file.
    assert_eq!(
        table.column("g").unwrap().levels(),
        Some(vec!["low", "high"])
    );
    assert!(plain.contents.changes.is_empty());
    for (compression, name) in [
        (Compression::SNAPPY, "Snappy"),
        (Compression::GZIP(GzipLevel::default()), "gzip"),
        (Compression::LZ4, "LZ4"),
        (Compression::LZ4_RAW, "LZ4"),
        (Compression::BROTLI(BrotliLevel::default()), "Brotli"),
        (Compression::ZSTD(ZstdLevel::default()), "zstd"),
    ] {
        let bytes = file(std::slice::from_ref(&rows), packed(compression), true);
        assert_eq!(facts(&bytes).unwrap().packed_with, [name], "{name}");
        let read = read(&bytes, None).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(read.packed_with, [name]);
        assert_eq!(values(&read.contents.table), values(table), "{name}");
    }
}

#[test]
fn a_file_with_no_arrow_schema_is_read_by_its_parquet_types() {
    let bytes = file(&[batch(0, 40, LABELS)], packed(Compression::SNAPPY), false);
    let described = facts(&bytes).unwrap();
    assert_eq!(described.rows, 40);
    let types: Vec<&str> = described.columns.iter().map(|(_, ty)| ty.name()).collect();
    // Nothing in the file says that `g` was a dictionary, so it is the text it holds.
    assert_eq!(types, ["Int", "Float", "Str", "Bool", "Str"]);
    let read = read(&bytes, None).unwrap();
    let g = read.contents.table.column("g").unwrap();
    assert_eq!(g.get(0), Some(Value::Str("low")));
    assert_eq!(g.get(1), Some(Value::Str("high")));
    assert_eq!(g.get(5), Some(Value::Na));
    assert!(read.contents.changes.is_empty());
}

#[test]
fn the_dictionaries_of_the_row_groups_are_joined_as_levels() {
    // Three row groups, each with a dictionary of its own: low and high, then high and
    // low, then other and low.
    let groups = [
        batch(0, 50, &["low", "high"]),
        batch(50, 50, &["high", "low", "spare"]),
        batch(100, 50, &["other", "low"]),
    ];
    let bytes = file(
        &groups,
        packed(Compression::ZSTD(ZstdLevel::default())),
        true,
    );
    let joined = read(&bytes, None).unwrap();
    let table = &joined.contents.table;
    assert_eq!(table.rows(), 150);
    let g = table.column("g").unwrap();
    // The first group's levels in its order, then each new one of a later group.
    assert_eq!(g.levels(), Some(vec!["low", "high", "other"]));
    let label = |row: usize| match g.get(row).unwrap() {
        Value::Category(label) => label.to_owned(),
        other => format!("{other:?}"),
    };
    assert_eq!((label(0), label(1)), ("low".to_owned(), "high".to_owned()));
    assert_eq!(
        (label(50), label(51)),
        ("high".to_owned(), "low".to_owned())
    );
    assert_eq!(
        (label(100), label(103)),
        ("other".to_owned(), "low".to_owned())
    );
    assert_eq!(g.get(5), Some(Value::Na));
    // The rows are in the file's order across the groups.
    let ids: Vec<i64> = table
        .column("id")
        .unwrap()
        .as_ints()
        .unwrap()
        .map(Option::unwrap)
        .collect();
    assert!(ids.iter().enumerate().all(|(i, id)| *id == i as i64 + 1));
    assert!(joined.contents.changes.is_empty());
    // The other columns are those of the same rows in one group.
    let whole = file(&[batch(0, 150, LABELS)], packed(Compression::SNAPPY), true);
    let whole = read(&whole, None).unwrap();
    assert_eq!(
        values(&whole.contents.table)[..4],
        values(table)[..4],
        "the columns that are not the dictionary"
    );
}

#[test]
fn pages_of_the_second_version_read_the_same() {
    let rows = batch(0, 120, LABELS);
    let first = read(
        &file(
            std::slice::from_ref(&rows),
            packed(Compression::SNAPPY),
            true,
        ),
        None,
    )
    .unwrap();
    let second = WriterProperties::builder()
        .set_writer_version(WriterVersion::PARQUET_2_0)
        .set_compression(Compression::SNAPPY)
        .build();
    let second = read(&file(&[rows], second, true), None).unwrap();
    assert_eq!(
        values(&second.contents.table),
        values(&first.contents.table)
    );
}

#[test]
fn a_column_written_without_a_dictionary_has_the_levels_met_and_says_so() {
    let plain = WriterProperties::builder()
        .set_dictionary_enabled(false)
        .build();
    // The dictionary is high, low, never, and the rows hold low first.
    let rows = batch(0, 30, &["low", "high", "never"]);
    let bytes = file(
        &[rows.clone(), batch(30, 30, &["again", "low"])],
        plain,
        true,
    );
    let read_plain = read(&bytes, None).unwrap();
    let g = read_plain.contents.table.column("g").unwrap();
    // The levels are the values met in the order met. The level no row has is not in the
    // file, and a missing value is no level, empty or otherwise.
    assert_eq!(g.levels(), Some(vec!["low", "high", "again"]));
    assert_eq!(g.get(5), Some(Value::Na));
    assert_eq!(g.get(30), Some(Value::Category("again")));
    assert_eq!(
        read_plain.contents.changes,
        [("g".to_owned(), Change::LevelsNotKept)]
    );
    // An empty label that a row does hold is a level like another.
    let empty = WriterProperties::builder()
        .set_dictionary_enabled(false)
        .build();
    let with_empty = read(&file(&[batch(0, 12, &["", "full"])], empty, true), None).unwrap();
    let g = with_empty.contents.table.column("g").unwrap();
    assert_eq!(g.levels(), Some(vec!["", "full"]));
    assert_eq!(g.get(0), Some(Value::Category("")));
    assert_eq!(g.get(5), Some(Value::Na));
    // The column left out, nothing is said of it.
    let without = read(&bytes, Some(&["id".to_owned(), "x".to_owned()])).unwrap();
    assert!(without.contents.changes.is_empty());
}

#[test]
fn columns_are_read_in_the_order_asked_and_the_rest_left_packed() {
    let bytes = file(&[batch(0, 60, LABELS)], packed(Compression::SNAPPY), true);
    let whole = read(&bytes, None).unwrap();
    let asked = ["g".to_owned(), "id".to_owned()];
    let some = read(&bytes, Some(&asked)).unwrap();
    assert_eq!(some.contents.table.names(), ["g", "id"]);
    assert_eq!(some.columns_in_file, 5);
    for name in ["g", "id"] {
        assert_eq!(
            some.contents.table.column(name),
            whole.contents.table.column(name),
            "{name}"
        );
    }
    // The names and the types of the columns asked for come from the footer alone, and are
    // those the read gives.
    assert_eq!(names(&bytes).unwrap(), ["id", "x", "s", "b", "g"]);
    let schema = schema_columns_asked(&bytes, &asked).unwrap();
    assert_eq!(
        schema,
        some.contents
            .table
            .names()
            .iter()
            .map(|name| (name.clone(), some.contents.table.column(name).unwrap().ty()))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        schema_columns_asked(&bytes, &["gg".to_owned()]).unwrap_err(),
        read(&bytes, Some(&["gg".to_owned()])).unwrap_err()
    );
    assert_eq!(
        names(b"ARROW1\0\0 and more").unwrap_err(),
        ReadError::NotParquet
    );
    // A name the file does not have is refused with the names it has.
    let missing = read(&bytes, Some(&["id".to_owned(), "gg".to_owned()])).unwrap_err();
    assert_eq!(
        missing,
        ReadError::Columns(IpcError::NoColumn {
            name: "gg".to_owned(),
            names: ["id", "x", "s", "b", "g"].map(str::to_owned).to_vec(),
        })
    );
}

#[test]
fn a_file_of_no_rows_and_a_column_of_no_values_read() {
    let none = read(
        &file(&[batch(0, 0, LABELS)], packed(Compression::SNAPPY), true),
        None,
    )
    .unwrap();
    assert_eq!(
        (none.contents.table.rows(), none.contents.table.n_cols()),
        (0, 5)
    );
    // A dictionary of no values, with every row missing.
    let schema = Schema::new(vec![Field::new(
        "g",
        DataType::Dictionary(Box::new(DataType::Int32), Box::new(DataType::Utf8)),
        true,
    )]);
    let empty =
        RecordBatch::try_new(Arc::new(schema), vec![labelled(&[], &[None, None, None])]).unwrap();
    let read_empty = read(&file(&[empty], packed(Compression::SNAPPY), true), None).unwrap();
    let g = read_empty.contents.table.column("g").unwrap();
    assert_eq!(g.ty().name(), "Category");
    assert_eq!(g.levels(), Some(Vec::<&str>::new()));
    // A column that begins with a page of missing values has the dictionary it was written
    // with all the same.
    let late = WriterProperties::builder()
        .set_data_page_row_count_limit(4)
        .set_write_batch_size(4)
        .build();
    let schema = read_empty_schema();
    let rows: Vec<Option<i32>> = (0..12).map(|i| (i >= 8).then_some(i % 2)).collect();
    let begins_missing =
        RecordBatch::try_new(schema, vec![labelled(&["zeta", "alpha"], &rows)]).unwrap();
    let read_late = read(&file(&[begins_missing], late, true), None).unwrap();
    let g = read_late.contents.table.column("g").unwrap();
    assert_eq!(g.levels(), Some(vec!["zeta", "alpha"]));
    assert_eq!(g.get(7), Some(Value::Na));
    assert_eq!(g.get(8), Some(Value::Category("zeta")));
    assert!(read_late.contents.changes.is_empty());
    assert!((0..3).all(|row| g.get(row) == Some(Value::Na)));
}

#[test]
fn what_is_not_a_parquet_file_is_refused_by_what_it_is() {
    assert_eq!(read(b"", None).unwrap_err(), ReadError::NotParquet);
    // It begins as a Parquet file and does not end as one: a file cut short.
    assert!(matches!(
        read(b"PAR1", None).unwrap_err(),
        ReadError::Damaged(_)
    ));
    assert_eq!(
        read(b"id,x\n1,2\n3,4\n5,6\n", None).unwrap_err(),
        ReadError::NotParquet
    );
    assert_eq!(
        facts(b"ARROW1\0\0 and more").unwrap_err(),
        ReadError::NotParquet
    );
    // A file whose footer is encrypted begins and ends with its own mark.
    assert_eq!(
        read(b"PARE\x08\0\0\0rest\x04\0\0\0PARE", None).unwrap_err(),
        ReadError::Encrypted
    );
    // The marks alone, with a footer length that points before the file.
    assert!(matches!(
        read(b"PAR1\xff\xff\xff\x7fPAR1", None).unwrap_err(),
        ReadError::Damaged(_)
    ));
}

#[test]
fn a_column_packed_with_lzo_is_refused_by_name_unless_left_out() {
    // No writer here makes LZO, so the footer of a plain file is written again to say that
    // the column `s` is packed with it.
    let bytes = file(
        &[batch(0, 20, LABELS)],
        packed(Compression::UNCOMPRESSED),
        false,
    );
    let footer_length =
        u32::from_le_bytes(bytes[bytes.len() - 8..bytes.len() - 4].try_into().unwrap());
    let data = &bytes[..bytes.len() - 8 - footer_length as usize];
    let metadata = ParquetMetaDataReader::new()
        .parse_and_finish(&bytes::Bytes::from(bytes.clone()))
        .unwrap();
    let group = metadata.row_group(0).clone();
    let columns: Vec<_> = group
        .columns()
        .iter()
        .enumerate()
        .map(|(at, column)| {
            let builder = column.clone().into_builder();
            if at == 2 {
                builder.set_compression(Compression::LZO).build().unwrap()
            } else {
                builder.build().unwrap()
            }
        })
        .collect();
    let group = group
        .into_builder()
        .set_column_metadata(columns)
        .build()
        .unwrap();
    let said = ParquetMetaDataBuilder::new(metadata.file_metadata().clone())
        .add_row_group(group)
        .build();
    let mut lzo = data.to_vec();
    ParquetMetaDataWriter::new(&mut lzo, &said)
        .finish()
        .unwrap();
    assert_eq!(facts(&lzo).unwrap().packed_with, ["LZO"]);
    assert_eq!(read(&lzo, None).unwrap_err(), ReadError::Compression("LZO"));
    // The other columns are read all the same.
    let others = read(&lzo, Some(&["id".to_owned(), "g".to_owned()])).unwrap();
    assert_eq!(others.contents.table.rows(), 20);
    assert!(others.packed_with.is_empty());
}

#[test]
fn a_file_cut_short_or_damaged_is_refused_and_never_stops_the_engine() {
    let bytes = file(&[batch(0, 24, LABELS)], packed(Compression::SNAPPY), true);
    // Cut at every length: never a table of the whole file, never a panic.
    for length in 0..bytes.len() {
        assert!(
            read(&bytes[..length], None).is_err(),
            "cut to {length} bytes"
        );
        assert!(facts(&bytes[..length]).is_err(), "cut to {length} bytes");
    }
    // One byte changed, at every place and in two ways: read or refused, never a panic.
    let mut refused = 0;
    for place in 0..bytes.len() {
        for change in [0x01u8, 0xff] {
            let mut damaged = bytes.clone();
            damaged[place] ^= change;
            if read(&damaged, None).is_err() {
                refused += 1;
            }
            let _ = facts(&damaged);
        }
    }
    assert!(refused > 0);
}

/// A page whose head says that a list of 2,147,483,647 values follows is refused at once
/// (release 0.11.0, step 66). The Parquet crate passes over such a list one value at a time,
/// and took a read that gave nothing for a value passed over, so that a file of a few
/// thousand bytes kept the engine at work for most of a minute before it was refused: the
/// fuzz target of the reader met one. The reader now fails the first read past the end of
/// the file, and the file is refused as soon as it is read that far.
#[test]
fn a_page_that_says_a_vast_list_follows_is_refused_at_once() {
    let whole = file(
        &[batch(0, 24, LABELS)],
        packed(Compression::UNCOMPRESSED),
        true,
    );
    let metadata = ParquetMetaDataReader::new()
        .parse_and_finish(&bytes::Bytes::from(whole.clone()))
        .unwrap();
    // The head of the first page of the first column: a field the format does not have,
    // number 9, a list (0x99), of doubles and of more than 14 values (0xF7), their number
    // as it is written, 2,147,483,647.
    let column = metadata.row_group(0).column(0);
    let page = column
        .dictionary_page_offset()
        .unwrap_or(column.data_page_offset()) as usize;
    let mut damaged = whole.clone();
    damaged[page..page + 7].copy_from_slice(&[0x99, 0xF7, 0xFF, 0xFF, 0xFF, 0xFF, 0x07]);
    let begun = std::time::Instant::now();
    let refused = read(&damaged, None).unwrap_err();
    let took = begun.elapsed();
    // From 0.12.0 the list is held against the bytes the file has left before the Parquet
    // crate reads the head (step 7a). Before, the crate refused it at the end of the file.
    assert_eq!(
        refused,
        ReadError::Damaged(zeff_columns::parquet::HEAD_VAST.to_owned())
    );
    // Thousands of times the time it takes, and a small part of the time it took before.
    assert!(took.as_secs() < 20, "refused after {took:?}");
    // The other columns are read all the same, since each is read from its own pages.
    let others = read(&damaged, Some(&["x".to_owned(), "g".to_owned()])).unwrap();
    assert_eq!(others.contents.table.rows(), 24);
}

/// A dictionary page that says it holds more values than its bytes can be is refused before
/// room is made for them (release 0.11.0, step 66). The Parquet crate makes room for as many
/// values as the head of the page says, up to 4,294,967,295 of them, before it reads one:
/// the fuzz target of the reader met a file of a few thousand bytes that asked for 14
/// gigabytes so. The number here is one more than the page has, so that the bound is held
/// to the value.
#[test]
fn a_dictionary_that_says_it_holds_more_than_its_bytes_is_refused() {
    let whole = file(
        &[batch(0, 24, LABELS)],
        packed(Compression::UNCOMPRESSED),
        true,
    );
    let metadata = ParquetMetaDataReader::new()
        .parse_and_finish(&bytes::Bytes::from(whole.clone()))
        .unwrap();
    // The dictionary of `x`, 21 numbers of eight bytes each.
    let column = metadata.row_group(0).column(1);
    assert_eq!(column.column_path().string(), "x");
    let mut at = column.dictionary_page_offset().unwrap() as usize;
    // The head of the page, as the format writes it: the kind of the page, its two
    // lengths and perhaps a sum, each a field of one byte and a number that ends at the
    // first byte below 128, then the dictionary's own head, whose first field is the
    // number of its values.
    while whole[at] == 0x15 {
        at += 1;
        while whole[at] >= 0x80 {
            at += 1;
        }
        at += 1;
    }
    assert_eq!(whole[at] & 0x0F, 0x0C, "the dictionary's head");
    assert_eq!(whole[at + 1], 0x15, "the number of its values");
    assert_eq!(
        whole[at + 2],
        2 * 21,
        "21 values, as the format writes a number"
    );
    let mut damaged = whole.clone();
    damaged[at + 2] = 2 * 22;
    let refused = read(&damaged, None).unwrap_err();
    assert_eq!(
        refused,
        ReadError::Damaged(zeff_columns::parquet::DICTIONARY_SHORT.to_owned())
    );
    // A column whose dictionary is whole is read from the same file, and the dictionary
    // of the damaged one is not looked at.
    let others = read(&damaged, Some(&["id".to_owned(), "g".to_owned()])).unwrap();
    assert_eq!(others.contents.table.rows(), 24);
    assert!(read(&damaged, Some(&["x".to_owned()])).is_err());
    assert!(read(&whole, None).is_ok());
}

/// Where a file writes the number of values of the dictionary of one column of one row
/// group, with the number: the byte to change to make the dictionary say another number.
fn dictionary_count(whole: &[u8], group: usize, leaf: usize) -> (usize, u8) {
    let metadata = ParquetMetaDataReader::new()
        .parse_and_finish(&bytes::Bytes::from(whole.to_vec()))
        .unwrap();
    let column = metadata.row_group(group).column(leaf);
    let mut at = column
        .dictionary_page_offset()
        .unwrap_or_else(|| column.data_page_offset()) as usize;
    // The head of the page, as in the test above.
    while whole[at] == 0x15 {
        at += 1;
        while whole[at] >= 0x80 {
            at += 1;
        }
        at += 1;
    }
    assert_eq!(
        whole[at], 0x4C,
        "the head of a dictionary and of no other page"
    );
    assert_eq!(whole[at + 1], 0x15, "the number of its values");
    assert!(whole[at + 2] < 0x7E, "a number of one byte");
    (at + 2, whole[at + 2] / 2)
}

/// The bound is held for a column of each physical type a dictionary is written for: the
/// file is read with the number its dictionary has, and refused with one more than its bytes
/// can be.
#[test]
fn the_bound_on_a_dictionary_is_that_of_the_type_of_its_values() {
    let schema = Arc::new(Schema::new(vec![
        Field::new("n", DataType::Int32, false),
        Field::new("f", DataType::Float32, false),
        Field::new("s", DataType::Utf8, false),
        Field::new("u", DataType::FixedSizeBinary(3), false),
    ]));
    let rows = 30usize;
    let texts: Vec<String> = (0..rows).map(|i| format!("t{}", i % 5)).collect();
    let fixed: Vec<[u8; 3]> = (0..rows)
        .map(|i| [b'a' + (i % 7) as u8, b'b', b'c'])
        .collect();
    let batch = RecordBatch::try_new(
        schema,
        vec![
            Arc::new(Int32Array::from(
                (0..rows).map(|i| (i % 6) as i32).collect::<Vec<i32>>(),
            )),
            Arc::new(arrow_array::Float32Array::from(
                (0..rows)
                    .map(|i| (i % 4) as f32 + 0.5)
                    .collect::<Vec<f32>>(),
            )),
            Arc::new(StringArray::from(
                texts.iter().map(String::as_str).collect::<Vec<&str>>(),
            )),
            Arc::new(arrow_array::FixedSizeBinaryArray::try_from_iter(fixed.iter()).unwrap()),
        ],
    )
    .unwrap();
    // Values of a fixed length have a dictionary from the second version of the pages on.
    let second = WriterProperties::builder()
        .set_writer_version(WriterVersion::PARQUET_2_0)
        .build();
    let whole = file(&[batch], second, true);
    // The values each dictionary has, and the most its bytes can be: 6 whole numbers and 4
    // numbers of four bytes, 5 texts of two letters after a length of four bytes, which are
    // 30 bytes and so 7 values at most, and 7 values of three bytes.
    for (leaf, name, has, most) in [
        (0, "n", 6u8, 6u8),
        (1, "f", 4, 4),
        (2, "s", 5, 7),
        (3, "u", 7, 7),
    ] {
        let (at, count) = dictionary_count(&whole, 0, leaf);
        assert_eq!(count, has, "{name}");
        let asked = [name.to_owned()];
        let short = ReadError::Damaged(zeff_columns::parquet::DICTIONARY_SHORT.to_owned());
        for says in has..=most + 1 {
            let mut changed = whole.clone();
            changed[at] = 2 * says;
            let refused = read(&changed, Some(&asked)).err();
            if says > most {
                assert_eq!(refused, Some(short.clone()), "{name} says {says}");
            } else {
                assert_ne!(refused, Some(short.clone()), "{name} says {says}");
            }
        }
    }
    let read_whole = read(
        &whole,
        Some(&["n".to_owned(), "f".to_owned(), "s".to_owned()]),
    )
    .unwrap();
    assert_eq!(read_whole.contents.table.rows(), rows);

    // A time of twelve bytes, as the first writers of the format wrote one: 5 values, which
    // are 60 bytes.
    let schema = Arc::new(parse_message_type("message m { REQUIRED INT96 t; }").unwrap());
    let mut times = Vec::new();
    let mut writer = SerializedFileWriter::new(
        &mut times,
        schema,
        Arc::new(packed(Compression::UNCOMPRESSED)),
    )
    .unwrap();
    let mut group = writer.next_row_group().unwrap();
    let mut column = group.next_column().unwrap().unwrap();
    let values: Vec<Int96> = (0..rows as u32)
        .map(|i| {
            let mut value = Int96::new();
            value.set_data(i % 5, 0, 2_440_588);
            value
        })
        .collect();
    column
        .typed::<Int96Type>()
        .write_batch(&values, None, None)
        .unwrap();
    column.close().unwrap();
    group.close().unwrap();
    writer.close().unwrap();
    let (at, count) = dictionary_count(&times, 0, 0);
    assert_eq!(count, 5);
    let short = ReadError::Damaged(zeff_columns::parquet::DICTIONARY_SHORT.to_owned());
    assert_ne!(read(&times, None).err(), Some(short.clone()));
    let mut changed = times.clone();
    changed[at] = 2 * 6;
    assert_eq!(read(&changed, None).err(), Some(short.clone()));

    // Values of a fixed length of no bytes: the one value there can be, and no second.
    let schema =
        Arc::new(parse_message_type("message m { REQUIRED FIXED_LEN_BYTE_ARRAY (0) z; }").unwrap());
    let second = WriterProperties::builder()
        .set_writer_version(WriterVersion::PARQUET_2_0)
        .build();
    let mut empty = Vec::new();
    let mut writer = SerializedFileWriter::new(&mut empty, schema, Arc::new(second)).unwrap();
    let mut group = writer.next_row_group().unwrap();
    let mut column = group.next_column().unwrap().unwrap();
    let nothing: Vec<FixedLenByteArray> =
        (0..3).map(|_| ByteArray::from(Vec::new()).into()).collect();
    column
        .typed::<FixedLenByteArrayType>()
        .write_batch(&nothing, None, None)
        .unwrap();
    column.close().unwrap();
    group.close().unwrap();
    writer.close().unwrap();
    let (at, count) = dictionary_count(&empty, 0, 0);
    assert_eq!(count, 1);
    assert_ne!(read(&empty, None).err(), Some(short.clone()));
    let mut changed = empty.clone();
    changed[at] = 2 * 2;
    assert_eq!(read(&changed, None).err(), Some(short));
}

/// A file as the writers of the format's first years laid it out: the place of a column's
/// dictionary is not written apart, and its values are said to begin where the dictionary
/// does. The pages are where they were, and the footer alone is written again.
fn as_an_early_writer_wrote(whole: &[u8]) -> Vec<u8> {
    let metadata = ParquetMetaDataReader::new()
        .parse_and_finish(&bytes::Bytes::from(whole.to_vec()))
        .unwrap();
    let footer = u32::from_le_bytes(whole[whole.len() - 8..whole.len() - 4].try_into().unwrap());
    let pages_end = whole.len() - 8 - footer as usize;
    let groups: Vec<RowGroupMetaData> = metadata
        .row_groups()
        .iter()
        .map(|group| {
            let columns: Vec<ColumnChunkMetaData> = group
                .columns()
                .iter()
                .map(|column| match column.dictionary_page_offset() {
                    Some(at) => column
                        .clone()
                        .into_builder()
                        .set_dictionary_page_offset(None)
                        .set_data_page_offset(at)
                        .build()
                        .unwrap(),
                    None => column.clone(),
                })
                .collect();
            group
                .clone()
                .into_builder()
                .set_column_metadata(columns)
                .build()
                .unwrap()
        })
        .collect();
    let rebuilt = ParquetMetaData::new(metadata.file_metadata().clone(), groups);
    let mut out = whole[..pages_end].to_vec();
    ParquetMetaDataWriter::new(&mut out, &rebuilt)
        .finish()
        .unwrap();
    out
}

#[test]
fn a_dictionary_whose_place_the_footer_does_not_give_is_found_and_held_to_its_bytes() {
    let whole = file(
        &[batch(0, 24, LABELS), batch(24, 24, LABELS)],
        packed(Compression::UNCOMPRESSED),
        true,
    );
    let early = as_an_early_writer_wrote(&whole);
    assert_ne!(early, whole);
    let metadata = ParquetMetaDataReader::new()
        .parse_and_finish(&bytes::Bytes::from(early.clone()))
        .unwrap();
    assert!(
        metadata
            .row_groups()
            .iter()
            .flat_map(|group| group.columns())
            .all(|column| column.dictionary_page_offset().is_none())
    );
    // The same table, with the levels of the dictionaries and nothing said of them.
    let (now, then) = (read(&whole, None).unwrap(), read(&early, None).unwrap());
    assert_eq!(values(&then.contents.table), values(&now.contents.table));
    let g = then.contents.table.column("g").unwrap();
    assert_eq!(g.levels(), now.contents.table.column("g").unwrap().levels());
    assert!(g.levels().is_some());
    assert!(now.contents.changes.is_empty());
    assert!(then.contents.changes.is_empty());
    // And a dictionary of it that says it holds more than its bytes is refused as in a file
    // of today, in the second row group as in the first.
    for group in 0..2 {
        let (at, count) = dictionary_count(&early, group, 1);
        let mut damaged = early.clone();
        damaged[at] = 2 * (count + 1);
        assert_eq!(
            read(&damaged, None).unwrap_err(),
            ReadError::Damaged(zeff_columns::parquet::DICTIONARY_SHORT.to_owned()),
            "row group {group}"
        );
        assert!(read(&damaged, Some(&["id".to_owned()])).is_ok());
    }
}

#[test]
fn a_refusal_says_what_the_file_is() {
    // The mark of an encrypted footer at either end is enough.
    assert_eq!(
        read(b"PARE\x08\0\0\0rest\x04\0\0\0PAR1", None).unwrap_err(),
        ReadError::Encrypted
    );
    assert_eq!(
        read(b"PAR1\x08\0\0\0rest\x04\0\0\0PARE", None).unwrap_err(),
        ReadError::Encrypted
    );
    // The shortest file there can be has its two marks and the length of its footer: one
    // byte fewer does not end as a Parquet file does, and that many are read as far as the
    // footer, which is then what is wrong.
    let ends = ReadError::Damaged("the file does not end as a Parquet file does".to_owned());
    assert_eq!(read(b"PAR1\0\0\0PAR1", None).unwrap_err(), ends);
    let shortest = read(b"PAR1\0\0\0\0PAR1", None).unwrap_err();
    assert!(matches!(shortest, ReadError::Damaged(_)));
    assert_ne!(shortest, ends);
    // Each refusal in words.
    assert_eq!(ReadError::NotParquet.to_string(), "not a Parquet file");
    assert_eq!(ReadError::Encrypted.to_string(), "the file is encrypted");
    assert_eq!(
        ReadError::Damaged("a page is short".to_owned()).to_string(),
        "not a whole Parquet file: a page is short"
    );
}

/// The schema of one dictionary column `g`.
fn read_empty_schema() -> Arc<Schema> {
    Arc::new(Schema::new(vec![Field::new(
        "g",
        DataType::Dictionary(Box::new(DataType::Int32), Box::new(DataType::Utf8)),
        true,
    )]))
}
