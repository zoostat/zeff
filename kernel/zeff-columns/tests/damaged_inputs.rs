//! The damaged files the nightly fuzzing of the readers kept after release 0.11.0, as tests
//! (release 0.12.0, step 7a; testing handbook, section 3). On the nights of 27, 29 and 30
//! December 2026 the Parquet target ended three times on a file of a few thousand bytes for
//! which the reader asked for some two gigabytes of memory in one block before it refused the
//! file, and on 29 December the Arrow target ended on a file the reader gave as a table that
//! could not then be kept. The four files are in `tests/damaged/`, as the fuzzer left them
//! with the first byte, the target's own, taken off. They were made by the fuzzer from the
//! seeds `fuzz/reader_seeds.py` writes and hold no data of anyone's.
//!
//! This program has an allocator of its own, which notes the largest block asked for and who
//! asked, so that "a damaged file is refused without room being made for what it claims" is
//! held as a number. Every test here takes the lock of [`measured`], since the note is one
//! for the program.

use std::sync::{Mutex, MutexGuard, PoisonError};
use zeff_columns::parquet::ReadError;
use zeff_columns::{IpcError, Table};

/// The allocator of this test program: the system's, with the largest block asked for noted
/// and, for a block above [`counted::TELL`], the calls it was asked through.
#[allow(unsafe_code)]
mod counted {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Mutex, PoisonError};

    /// The largest block asked for since the last [`begin`].
    static LARGEST: AtomicUsize = AtomicUsize::new(0);
    /// Who asked for the first block above [`TELL`] since the last [`begin`].
    static WHO: Mutex<Option<String>> = Mutex::new(None);
    /// A block above this is told with the calls it came through: 16 MB.
    pub const TELL: usize = 16 << 20;

    thread_local! {
        /// Whether this thread is writing down who asked, which itself asks for memory.
        static TELLING: Cell<bool> = const { Cell::new(false) };
    }

    fn asked(bytes: usize) {
        LARGEST.fetch_max(bytes, Ordering::Relaxed);
        if bytes > TELL && !TELLING.with(|telling| telling.replace(true)) {
            let through = std::backtrace::Backtrace::force_capture().to_string();
            let mut who = WHO.lock().unwrap_or_else(PoisonError::into_inner);
            if who.is_none() {
                *who = Some(format!("{bytes} bytes, asked for through:\n{through}"));
            }
            drop(who);
            TELLING.with(|telling| telling.set(false));
        }
    }

    pub struct Counted;

    // SAFETY: every request is passed to the system's allocator unchanged, and what the
    // system's allocator answers is given back as it is, so its own guarantees are this
    // one's. The notes are taken beside the request and bear on no pointer.
    unsafe impl GlobalAlloc for Counted {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            asked(layout.size());
            // SAFETY: the caller's guarantees for `alloc` are those the system's needs.
            unsafe { System.alloc(layout) }
        }

        unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
            asked(layout.size());
            // SAFETY: as for `alloc`.
            unsafe { System.alloc_zeroed(layout) }
        }

        unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
            // SAFETY: the block came from this allocator, which is to say from the system's,
            // with this layout.
            unsafe { System.dealloc(block, layout) }
        }

        unsafe fn realloc(&self, block: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
            asked(new_size);
            // SAFETY: the block came from the system's allocator with this layout, and the
            // caller guarantees the new size as the system's needs it.
            unsafe { System.realloc(block, layout, new_size) }
        }
    }

    /// Forget what was noted.
    pub fn begin() {
        LARGEST.store(0, Ordering::Relaxed);
        *WHO.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// The largest block asked for since [`begin`], and who asked where it was large.
    pub fn largest() -> (usize, Option<String>) {
        (
            LARGEST.load(Ordering::Relaxed),
            WHO.lock().unwrap_or_else(PoisonError::into_inner).clone(),
        )
    }
}

#[global_allocator]
static HEAP: counted::Counted = counted::Counted;

/// One measurement at a time: the notes of the allocator are the program's.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// What `reading` gives, with the largest block it asked for and who asked for it.
fn measured<T>(reading: impl FnOnce() -> T) -> (T, usize, Option<String>) {
    let _one: MutexGuard<'_, ()> = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    counted::begin();
    let given = reading();
    let (largest, who) = counted::largest();
    (given, largest, who)
}

/// The most room a reader may ask for in one block for a file of a few thousand bytes: a
/// thousand times the file and more. The three files asked for 1.6 to 2.1 gigabytes.
const ROOM: usize = 64 << 20;

fn kept(name: &str) -> Vec<u8> {
    let path = format!("{}/tests/damaged/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&path).unwrap_or_else(|error| panic!("{path}: {error}"))
}

/// The three Parquet files of the nights of 27, 29 and 30 December 2026: each is refused as
/// a damaged file, as it was, and no longer after room for some two gigabytes was asked for.
#[test]
fn the_parquet_files_of_the_nightly_are_refused_without_a_vast_block() {
    for name in [
        "nightly_2026_12_27.parquet",
        "nightly_2026_12_29.parquet",
        "nightly_2026_12_30.parquet",
    ] {
        let bytes = kept(name);
        assert!(bytes.len() < 8_000, "{name}");
        let (read, largest, who) = measured(|| zeff_columns::parquet::read(&bytes, None));
        assert!(
            matches!(read, Err(ReadError::Damaged(_))),
            "{name}: {:?}",
            read.map(|_| "read")
        );
        assert!(
            largest <= ROOM,
            "{name}: a block of {largest} bytes was asked for, for a file of {} bytes\n{}",
            bytes.len(),
            who.unwrap_or_default()
        );
        // Each column read alone: one that the damage has not reached may be read, and none
        // asks for more room.
        let names = zeff_columns::parquet::names(&bytes).unwrap_or_default();
        assert!(!names.is_empty(), "{name}");
        let mut refused = 0;
        for column in &names {
            let asked = [column.clone()];
            let (read, largest, who) =
                measured(|| zeff_columns::parquet::read(&bytes, Some(&asked)));
            match read {
                Ok(_) => {}
                Err(ReadError::Damaged(_)) => refused += 1,
                Err(other) => panic!("{name}, {column}: {other:?}"),
            }
            assert!(
                largest <= ROOM,
                "{name}, {column}: a block of {largest} bytes was asked for\n{}",
                who.unwrap_or_default()
            );
        }
        assert!(refused > 0, "{name}");
        // What `zeff check` asks of the file takes no more room.
        let (_, largest, who) = measured(|| {
            let _ = zeff_columns::parquet::facts(&bytes);
            let _ = zeff_columns::parquet::names(&bytes);
            let _ = zeff_columns::parquet::schema_columns_asked(&bytes, &["x".to_owned()]);
        });
        assert!(
            largest <= ROOM,
            "{name}, its schema: a block of {largest} bytes\n{}",
            who.unwrap_or_default()
        );
    }
}

/// A table the reader gives can be kept: written as a working copy it is read back.
fn can_be_kept(table: &Table) -> Result<(), IpcError> {
    let copy = zeff_columns::write_copy(table, false)?;
    zeff_columns::read_copy(copy.into(), false).map(|_| ())
}

/// The Arrow file of the night of 29 December 2026: a column of lists of a fixed length
/// whose length is written as -151,060,478, in a file with no rows. The reader gave it as a
/// table of no rows, which no working copy could then hold. It is refused as a damaged file,
/// by the schema and by the reading alike.
#[test]
fn the_arrow_file_of_the_nightly_is_refused() {
    let bytes = kept("nightly_2026_12_29.arrow");
    let (read, largest, who) = measured(|| zeff_columns::read_arrow_file(&bytes));
    match &read {
        Ok(contents) => panic!(
            "the file is read, as {} rows, and can be kept: {:?}",
            contents.table.rows(),
            can_be_kept(&contents.table)
        ),
        Err(IpcError::Malformed(said)) => {
            assert!(said.contains("negative fixed size"), "{said}");
        }
        Err(other) => panic!("{other:?}"),
    }
    assert!(
        largest <= ROOM,
        "{largest} bytes\n{}",
        who.unwrap_or_default()
    );
    assert!(matches!(
        zeff_columns::arrow_file_schema(&bytes),
        Err(IpcError::Malformed(_))
    ));
}

// The causes, each made here from a good file, so that the bound is held to the value.

use arrow_array::{ArrayRef, Float64Array, Int64Array, RecordBatch, StringArray};
use arrow_schema::{DataType, Field, Schema};
use parquet::arrow::ArrowWriter;
use parquet::basic::{BrotliLevel, Compression, GzipLevel, ZstdLevel};
use parquet::file::metadata::{
    ColumnChunkMetaData, ParquetMetaData, ParquetMetaDataReader, ParquetMetaDataWriter,
};
use parquet::file::properties::{WriterProperties, WriterVersion};
use std::sync::Arc;
use zeff_columns::parquet::{FOOTER_VAST, HEAD_VAST, PAGE_VAST, read};

/// A Parquet file of one row group and three columns, `id`, `s` and, last, `x`, whose
/// numbers `x` gives row by row.
fn written(rows: usize, x: impl Fn(usize) -> Option<f64>, properties: WriterProperties) -> Vec<u8> {
    let id: Int64Array = (0..rows).map(|i| Some(i as i64 + 1)).collect();
    let s: StringArray = (0..rows)
        .map(|i| (i % 5 != 4).then(|| format!("ç{}", i % 11)))
        .collect();
    let x: Float64Array = (0..rows).map(x).collect();
    let schema = Schema::new(vec![
        Field::new("id", DataType::Int64, true),
        Field::new("s", DataType::Utf8, true),
        Field::new("x", DataType::Float64, true),
    ]);
    let columns: Vec<ArrayRef> = vec![Arc::new(id), Arc::new(s), Arc::new(x)];
    let batch = RecordBatch::try_new(Arc::new(schema), columns).unwrap();
    let mut writer = ArrowWriter::try_new(Vec::new(), batch.schema(), Some(properties)).unwrap();
    writer.write(&batch).unwrap();
    writer.into_inner().unwrap()
}

/// Numbers with one missing in seven, which a dictionary of 36 values holds.
fn some_numbers(i: usize) -> Option<f64> {
    (i % 7 != 3).then(|| (i % 37) as f64 / 8.0)
}

/// The number the format writes at `at`, and the place after it.
fn number(bytes: &[u8], mut at: usize) -> (u64, usize) {
    let (mut value, mut shift) = (0u64, 0);
    loop {
        let byte = bytes[at];
        at += 1;
        value |= u64::from(byte & 0x7f) << shift;
        if byte < 0x80 {
            return (value, at);
        }
        shift += 7;
    }
}

/// A signed number as the format writes it: the sign folded into the lowest bit, seven bits
/// to a byte.
fn as_written(value: i64) -> Vec<u8> {
    let mut rest = ((value << 1) ^ (value >> 63)) as u64;
    let mut bytes = Vec::new();
    while rest >= 0x80 {
        bytes.push((rest & 0x7f) as u8 | 0x80);
        rest >>= 7;
    }
    bytes.push(rest as u8);
    bytes
}

/// The head of a page of the last column of a file.
struct FirstPage {
    /// Where the head begins.
    at: usize,
    /// Where the head writes the bytes the page unpacks to, and where that number ends.
    unpacked_at: (usize, usize),
    unpacked: i64,
    /// The bytes the page takes in the file.
    packed: u64,
    /// For a page of the second form, the bytes of its levels, which are not packed.
    levels: Option<u64>,
    /// Where the head ends: the byte of nothing after its last field.
    ends_at: usize,
}

/// The place after a struct of a head that begins at `at`, for a head a writer wrote: its
/// fields are numbers, truth values, texts and structs.
fn past_struct(bytes: &[u8], mut at: usize) -> usize {
    loop {
        let head = bytes[at];
        at += 1;
        match head & 0x0f {
            0 => return at,
            1 | 2 => {}
            4..=6 => at = number(bytes, at).1,
            8 => {
                let (length, after) = number(bytes, at);
                at = after + length as usize;
            }
            12 => at = past_struct(bytes, at),
            other => panic!("a field of kind {other} in a head"),
        }
    }
}

fn described(whole: &[u8]) -> ParquetMetaData {
    ParquetMetaDataReader::new()
        .parse_and_finish(&bytes::Bytes::from(whole.to_vec()))
        .unwrap()
}

fn first_page(whole: &[u8]) -> FirstPage {
    let metadata = described(whole);
    let column = metadata.row_group(0).columns().last().unwrap();
    assert_eq!(column.column_path().string(), "x");
    let at = column
        .dictionary_page_offset()
        .unwrap_or_else(|| column.data_page_offset()) as usize;
    page_at(whole, at)
}

/// The second page of the last column, which begins where the bytes of the first end. The
/// head of the first ends within a hundred bytes of its sizes, and the second begins as
/// every page of values does: its kind, 0, and its two sizes, the first of them near that of
/// the first page.
fn second_page(whole: &[u8]) -> FirstPage {
    let first = first_page(whole);
    let sizes_end = first.unpacked_at.1;
    let begins: Vec<usize> = (sizes_end..sizes_end + 100)
        .map(|head_end| head_end + first.packed as usize)
        .filter(|at| {
            // Its kind, and then a size near that of the first page, which holds as many
            // rows.
            let (folded, after) = number(whole, at + 3);
            let unpacked = (folded >> 1) as i64;
            whole[*at..].starts_with(&[0x15, 0x00, 0x15])
                && whole[after] == 0x15
                && unpacked > first.unpacked / 2
                && unpacked < first.unpacked * 2
        })
        .collect();
    assert_eq!(begins.len(), 1, "{begins:?}");
    page_at(whole, begins[0])
}

/// The head that begins at `begins`.
fn page_at(whole: &[u8], begins: usize) -> FirstPage {
    let at = begins;
    // A head begins with three fields, each the byte 0x15 and a number: the kind of the
    // page, the bytes it unpacks to and the bytes it takes.
    let unfolded = |folded: u64| (folded >> 1) as i64 ^ -((folded & 1) as i64);
    assert_eq!(whole[at], 0x15, "the kind of the page");
    let (_, at) = number(whole, at + 1);
    assert_eq!(whole[at], 0x15, "the bytes it unpacks to");
    let (unpacked, end) = number(whole, at + 1);
    let unpacked_at = (at + 1, end);
    assert_eq!(whole[end], 0x15, "the bytes it takes");
    let (packed, mut at) = number(whole, end + 1);
    // Perhaps a sum, and then the head of its own that each kind of page has. That of a
    // page of the second form is field 8: four numbers, and then the bytes of its two
    // kinds of level.
    let mut field = 3;
    if whole[at] == 0x15 {
        (_, at) = number(whole, at + 1);
        field = 4;
    }
    assert_eq!(whole[at] & 0x0f, 0x0c, "the head of its own");
    field += whole[at] >> 4;
    at += 1;
    let ends_at = past_struct(whole, at);
    assert_eq!(whole[ends_at], 0x00, "the end of the head");
    let levels = (field == 8).then(|| {
        let mut levels = 0;
        for inside in 1..=6 {
            assert_eq!(whole[at], 0x15, "field {inside} of the head of its own");
            let (folded, after) = number(whole, at + 1);
            at = after;
            if inside >= 5 {
                levels += unfolded(folded) as u64;
            }
        }
        levels
    });
    FirstPage {
        at: begins,
        unpacked_at,
        unpacked: unfolded(unpacked),
        packed: unfolded(packed) as u64,
        levels,
        ends_at,
    }
}

/// The file with the first page of its last column saying that it unpacks to `said` bytes.
fn saying(whole: &[u8], said: i64) -> Vec<u8> {
    saying_at(whole, &first_page(whole), said)
}

/// The file with a page of its last column saying that it unpacks to `said` bytes.
fn saying_at(whole: &[u8], page: &FirstPage, said: i64) -> Vec<u8> {
    let (from, to) = page.unpacked_at;
    spliced(whole, page, from, to, &as_written(said))
}

/// The file with the bytes `from..to` of the head of a page of its last column replaced by
/// `new`. The head grows or shrinks, so the footer is written again: the column takes as
/// many bytes more, and its values begin as many bytes later where the page is a dictionary
/// that comes before them.
fn spliced(whole: &[u8], page: &FirstPage, from: usize, to: usize, new: &[u8]) -> Vec<u8> {
    let number = new;
    let longer = number.len() as i64 - (to - from) as i64;
    let metadata = described(whole);
    let group = metadata.row_group(0);
    let mut columns: Vec<ColumnChunkMetaData> = group.columns().to_vec();
    let last = columns.pop().unwrap();
    let mut changed = last
        .clone()
        .into_builder()
        .set_total_compressed_size(last.compressed_size() + longer);
    if last.dictionary_page_offset() == Some(page.at as i64) {
        changed = changed.set_data_page_offset(last.data_page_offset() + longer);
    }
    columns.push(changed.build().unwrap());
    let group = group
        .clone()
        .into_builder()
        .set_column_metadata(columns)
        .build()
        .unwrap();
    let footer = u32::from_le_bytes(whole[whole.len() - 8..whole.len() - 4].try_into().unwrap());
    let pages_end = whole.len() - 8 - footer as usize;
    let mut out = whole[..from].to_vec();
    out.extend(number);
    out.extend(&whole[to..pages_end]);
    let rebuilt = ParquetMetaData::new(metadata.file_metadata().clone(), vec![group]);
    ParquetMetaDataWriter::new(&mut out, &rebuilt)
        .finish()
        .unwrap();
    out
}

/// Every value of the table a file is read as.
fn values(whole: &[u8]) -> Vec<String> {
    let table = read(whole, None).unwrap().contents.table;
    table
        .columns()
        .flat_map(|(name, column)| {
            (0..column.len())
                .map(|row| format!("{name} {:?}", column.get(row).unwrap()))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// A page that says it unpacks to one byte more than its packing can give is refused before
/// the Parquet crate makes room for it. One that says exactly as much is the crate's, which
/// makes the room and then unpacks the page, and reads it or refuses it by its own rules:
/// the bound is at the value, and no file that could be whole is turned away by it.
#[test]
fn a_page_is_held_to_what_its_packing_can_give() {
    type Most = fn(u64) -> u64;
    let packings: [(Compression, Most); 5] = [
        (Compression::SNAPPY, |packed| 64 * packed),
        (Compression::GZIP(GzipLevel::default()), |packed| {
            1_032 * packed
        }),
        (Compression::LZ4_RAW, |packed| 255 * packed),
        (Compression::LZ4, |packed| 255 * packed),
        (Compression::ZSTD(ZstdLevel::default()), |packed| {
            43_691 * packed + 131_072
        }),
    ];
    for (packing, most) in packings {
        let properties = WriterProperties::builder().set_compression(packing).build();
        let whole = written(600, some_numbers, properties);
        let page = first_page(&whole);
        assert_eq!(page.levels, None, "{packing}");
        // The footer written again with the number the page had reads as the file did.
        assert_eq!(
            values(&saying(&whole, page.unpacked)),
            values(&whole),
            "{packing}"
        );
        let most = most(page.packed);
        assert!(most < i32::MAX as u64 && most > page.unpacked as u64);

        let over = saying(&whole, most as i64 + 1);
        let (refused, largest, who) = measured(|| read(&over, None).err());
        assert_eq!(
            refused,
            Some(ReadError::Damaged(PAGE_VAST.to_owned())),
            "{packing}"
        );
        assert!(
            largest < 1 << 20,
            "{packing}: {largest} bytes\n{}",
            who.unwrap_or_default()
        );
        // The columns that are whole are read from the same file.
        let others = read(&over, Some(&["id".to_owned(), "s".to_owned()])).unwrap();
        assert_eq!(others.contents.table.rows(), 600, "{packing}");
        assert!(read(&over, Some(&["x".to_owned()])).is_err(), "{packing}");

        let at_most = saying(&whole, most as i64);
        let (refused, largest, _) = measured(|| read(&at_most, None).err());
        assert_ne!(
            refused,
            Some(ReadError::Damaged(PAGE_VAST.to_owned())),
            "{packing}"
        );
        assert!(largest as u64 >= most, "{packing}: {largest} of {most}");

        // The most a head can say, and the number as the file of 27 December wrote it:
        // longer than the 32 bits the Parquet crate keeps of it, which are 2,062,548,992.
        for said in [i64::from(i32::MAX), -2_232_418_304] {
            let vast = saying(&whole, said);
            let (refused, largest, who) = measured(|| read(&vast, None).err());
            assert_eq!(
                refused,
                Some(ReadError::Damaged(PAGE_VAST.to_owned())),
                "{packing}, {said}"
            );
            assert!(
                largest < 1 << 20,
                "{packing}, {said}: {largest} bytes\n{}",
                who.unwrap_or_default()
            );
            // The same size in a field that says it is a truth value, or a list: the
            // Parquet crate knows the field by its place and reads the number all the same.
            for kind in [0x11, 0x19] {
                let mut odd = vast.clone();
                let field = page.unpacked_at.0 - 1;
                assert_eq!(odd[field], 0x15);
                odd[field] = kind;
                let (refused, largest, who) = measured(|| read(&odd, None).err());
                assert_eq!(
                    refused,
                    Some(ReadError::Damaged(PAGE_VAST.to_owned())),
                    "{packing}, {said}, {kind:#x}"
                );
                assert!(
                    largest < 1 << 20,
                    "{packing}, {said}, {kind:#x}: {largest} bytes\n{}",
                    who.unwrap_or_default()
                );
            }
        }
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

/// Four good files, each with the place where the head of the first page of its last column
/// begins: Snappy and gzip with a dictionary, LZ4 with pages of the second form, and Brotli.
fn good_files() -> &'static [(Vec<u8>, usize)] {
    static FILES: std::sync::OnceLock<Vec<(Vec<u8>, usize)>> = std::sync::OnceLock::new();
    FILES.get_or_init(|| {
        let of = |packing| WriterProperties::builder().set_compression(packing);
        let files = [
            written(600, some_numbers, of(Compression::SNAPPY).build()),
            written(
                600,
                some_numbers,
                of(Compression::GZIP(GzipLevel::default())).build(),
            ),
            written(
                600,
                some_numbers,
                of(Compression::LZ4_RAW)
                    .set_writer_version(WriterVersion::PARQUET_2_0)
                    .set_dictionary_enabled(false)
                    .build(),
            ),
            written(
                30_000,
                |_| Some(0.0),
                of(Compression::BROTLI(BrotliLevel::default()))
                    .set_dictionary_enabled(false)
                    .build(),
            ),
        ];
        files
            .into_iter()
            .map(|whole| {
                let at = first_page(&whole).at;
                (whole, at)
            })
            .collect()
    })
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(property_cases(512)))]

    /// Whatever one to four bytes of the head of a page are changed to, the reader asks for
    /// no vast block: the sizes it holds to the bound are the sizes the Parquet crate reads,
    /// whatever the damage makes of the head.
    #[test]
    fn a_damaged_page_head_never_asks_for_a_vast_block(
        which in 0usize..4,
        edits in proptest::collection::vec((0usize..48, proptest::prelude::any::<u8>()), 1..5),
    ) {
        let (whole, at) = &good_files()[which];
        let mut damaged = whole.clone();
        for (offset, byte) in &edits {
            damaged[at + offset] = *byte;
        }
        let (_, largest, who) = measured(|| read(&damaged, None).map(|_| ()));
        proptest::prop_assert!(
            largest <= ROOM,
            "{largest} bytes\n{}",
            who.unwrap_or_default()
        );
    }
}

/// Brotli has no bound of use, so a page of its that says more than 1,032 times its bytes
/// is unpacked once into no room and counted. A page of 20,000 equal numbers is such a
/// page, and is read; the same page saying one byte more or less, or the most a head can
/// say, is refused without room being made for what it says.
#[test]
fn a_page_packed_with_brotli_that_says_much_is_counted() {
    let properties = WriterProperties::builder()
        .set_compression(Compression::BROTLI(BrotliLevel::default()))
        .set_dictionary_enabled(false)
        .build();
    let whole = written(100_000, |_| Some(0.0), properties);
    let page = first_page(&whole);
    assert!(
        page.unpacked as u64 > 1_032 * page.packed,
        "{} bytes from {}",
        page.unpacked,
        page.packed
    );
    let (table, _, _) = measured(|| read(&whole, None).map(|read| read.contents.table.rows()));
    assert_eq!(table.ok(), Some(100_000));
    for said in [page.unpacked + 1, page.unpacked - 1, i64::from(i32::MAX)] {
        let changed = saying(&whole, said);
        let (refused, largest, who) = measured(|| read(&changed, None).err());
        assert_eq!(
            refused,
            Some(ReadError::Damaged(PAGE_VAST.to_owned())),
            "{said}"
        );
        assert!(
            largest <= ROOM,
            "{said}: {largest} bytes\n{}",
            who.unwrap_or_default()
        );
    }
    // A page that says no more than 1,032 times its bytes is not counted, and the Parquet
    // crate refuses what is not its length.
    let properties = WriterProperties::builder()
        .set_compression(Compression::BROTLI(BrotliLevel::default()))
        .build();
    let whole = written(600, some_numbers, properties);
    let page = first_page(&whole);
    let changed = saying(&whole, page.unpacked + 1);
    let refused = read(&changed, None).err();
    assert!(
        matches!(&refused, Some(ReadError::Damaged(said)) if said != PAGE_VAST),
        "{refused:?}"
    );
}

/// The levels of a page of the second form are written as they are, before the packed
/// values, so they count once on each side: the page may say its levels and 64 times the
/// packed bytes after them, and not one byte more.
#[test]
fn the_levels_of_a_page_of_the_second_form_are_not_counted_as_packed() {
    let properties = WriterProperties::builder()
        .set_compression(Compression::SNAPPY)
        .set_writer_version(WriterVersion::PARQUET_2_0)
        .set_dictionary_enabled(false)
        .build();
    let whole = written(600, some_numbers, properties);
    let page = first_page(&whole);
    let levels = page.levels.expect("a page of the second form");
    assert!(levels > 0 && levels < page.packed);
    assert_eq!(values(&saying(&whole, page.unpacked)), values(&whole));
    let most = levels + 64 * (page.packed - levels);
    let over = saying(&whole, most as i64 + 1);
    assert_eq!(
        read(&over, None).err(),
        Some(ReadError::Damaged(PAGE_VAST.to_owned()))
    );
    let at_most = saying(&whole, most as i64);
    let (refused, largest, _) = measured(|| read(&at_most, None).err());
    assert_ne!(refused, Some(ReadError::Damaged(PAGE_VAST.to_owned())));
    assert!(largest as u64 >= most, "{largest} of {most}");
}

/// A list of 2,000,000,000 truth values in a field of a page's head that the Parquet crate
/// does not know. The crate passes over them one at a time, and a truth value takes no byte
/// there, so nothing stopped it before the last: seconds of work for one such list, and as
/// many again for each further one. The file is refused before the crate reads the head. A
/// list of three in the same place is passed over, and the file is read as it was.
#[test]
fn a_page_head_with_a_vast_list_of_truth_values_is_refused_at_once() {
    let whole = written(600, some_numbers, WriterProperties::builder().build());
    let page = first_page(&whole);
    // Before the end of the head, field 9 with its place written whole (0x09, 0x12): a list
    // of more than 14 truth values (0xf1), their number after it.
    let vast = spliced(
        &whole,
        &page,
        page.ends_at,
        page.ends_at,
        &[0x09, 0x12, 0xf1, 0x80, 0xa8, 0xd6, 0xb9, 0x07],
    );
    let begun = std::time::Instant::now();
    let refused = read(&vast, None).err();
    let took = begun.elapsed();
    assert_eq!(refused, Some(ReadError::Damaged(HEAD_VAST.to_owned())));
    assert!(took.as_secs() < 5, "refused after {took:?}");
    let three = spliced(
        &whole,
        &page,
        page.ends_at,
        page.ends_at,
        &[0x09, 0x12, 0x31],
    );
    assert_eq!(values(&three), values(&whole));
}

/// A page of an index among the pages of a column is passed over by the Parquet crate, which
/// never unpacks it, and so by the bound: what it says is room for nothing. The pages after
/// it are held to the bound all the same.
#[test]
fn a_page_of_an_index_is_passed_over_and_the_pages_after_it_are_held() {
    let properties = WriterProperties::builder()
        .set_compression(Compression::SNAPPY)
        .set_dictionary_enabled(false)
        .build();
    let whole = written(100_000, some_numbers, properties);
    let first = first_page(&whole);
    // The kind of the first page, 0 for values, made 1, an index.
    assert_eq!(whole[first.at..first.at + 2], [0x15, 0x00]);
    let mut indexed = whole.clone();
    indexed[first.at + 1] = 0x02;

    let vast_index = saying_at(&indexed, &first, i64::from(i32::MAX));
    let (refused, largest, who) = measured(|| read(&vast_index, None).err());
    assert_ne!(refused, Some(ReadError::Damaged(PAGE_VAST.to_owned())));
    assert!(
        largest <= ROOM,
        "{largest} bytes\n{}",
        who.unwrap_or_default()
    );

    let second = second_page(&indexed);
    assert!(second.packed > 0 && second.unpacked > 100_000);
    let vast_after = saying_at(&indexed, &second, i64::from(i32::MAX));
    let (refused, largest, who) = measured(|| read(&vast_after, None).err());
    assert_eq!(refused, Some(ReadError::Damaged(PAGE_VAST.to_owned())));
    assert!(
        largest < 1 << 20,
        "{largest} bytes\n{}",
        who.unwrap_or_default()
    );
}

/// A footer whose list of row groups says it holds 16,777,216 of them, in a footer of a
/// few hundred bytes, is refused before the Parquet crate makes room for them, which is two
/// gigabytes. What `zeff check` asks of the file is refused the same.
#[test]
fn a_footer_that_says_it_holds_more_row_groups_than_its_bytes_is_refused() {
    let whole = written(600, some_numbers, WriterProperties::builder().build());
    let length_at = whole.len() - 8;
    let length = u32::from_le_bytes(whole[length_at..length_at + 4].try_into().unwrap()) as usize;
    let footer = &whole[length_at - length..length_at];
    // The number of rows, 600, and then the list of row groups: one struct.
    let before = [0x16, 0xb0, 0x09, 0x19, 0x1c];
    let places: Vec<usize> = (0..footer.len() - before.len())
        .filter(|at| footer[*at..].starts_with(&before))
        .collect();
    assert_eq!(places.len(), 1, "{places:?}");
    let at = length_at - length + places[0] + 4;
    let mut vast = whole[..at].to_vec();
    // More than 14 structs, their number written after: 16,777,216.
    vast.extend([0xfc, 0x80, 0x80, 0x80, 0x08]);
    vast.extend(&whole[at + 1..length_at]);
    vast.extend((length as u32 + 4).to_le_bytes());
    vast.extend(b"PAR1");
    let (refused, largest, who) = measured(|| read(&vast, None).err());
    assert_eq!(refused, Some(ReadError::Damaged(FOOTER_VAST.to_owned())));
    assert!(
        largest < 1 << 20,
        "{largest} bytes\n{}",
        who.unwrap_or_default()
    );
    let (refused, largest, who) = measured(|| {
        (
            zeff_columns::parquet::facts(&vast).err(),
            zeff_columns::parquet::names(&vast).err(),
            zeff_columns::parquet::schema_columns_asked(&vast, &["x".to_owned()]).err(),
        )
    });
    let said = Some(ReadError::Damaged(FOOTER_VAST.to_owned()));
    assert_eq!(refused, (said.clone(), said.clone(), said));
    assert!(
        largest < 1 << 20,
        "{largest} bytes\n{}",
        who.unwrap_or_default()
    );
    // As many row groups as the list has is what the file was.
    assert_eq!(read(&whole, None).unwrap().contents.table.rows(), 600);
}

/// An Arrow file with no rows whose schema has a list or bytes of a negative fixed size,
/// alone or inside another type, is refused by the schema and by the reading alike.
#[test]
fn an_arrow_file_with_a_negative_fixed_size_is_refused() {
    let item = || Arc::new(Field::new("item", DataType::Float64, true));
    let fixed = DataType::FixedSizeList(item(), -5);
    let inside = Arc::new(Field::new("item", fixed.clone(), true));
    let types = [
        fixed,
        DataType::FixedSizeBinary(-1),
        DataType::List(inside.clone()),
        DataType::Struct(vec![inside.as_ref().clone()].into()),
    ];
    for ty in types {
        let schema = Schema::new(vec![
            Field::new("id", DataType::Int64, true),
            Field::new("fixed", ty.clone(), true),
        ]);
        let mut writer = arrow_ipc::writer::FileWriter::try_new(Vec::new(), &schema).unwrap();
        writer.finish().unwrap();
        let bytes = writer.into_inner().unwrap();
        for refused in [
            zeff_columns::read_arrow_file(&bytes).err(),
            zeff_columns::arrow_file_schema(&bytes).err(),
        ] {
            assert!(
                matches!(&refused, Some(IpcError::Malformed(said))
                    if said == "the column `fixed` has values of a negative fixed size"),
                "{ty}: {refused:?}"
            );
        }
    }
    // The same schema with sizes that are not negative is read, as a table of no rows.
    let schema = Schema::new(vec![
        Field::new("id", DataType::Int64, true),
        Field::new("fixed", DataType::FixedSizeList(item(), 5), true),
        Field::new("none", DataType::FixedSizeList(item(), 0), true),
    ]);
    let mut writer = arrow_ipc::writer::FileWriter::try_new(Vec::new(), &schema).unwrap();
    writer.finish().unwrap();
    let bytes = writer.into_inner().unwrap();
    let table = zeff_columns::read_arrow_file(&bytes).unwrap().table;
    assert_eq!(table.rows(), 0);
    assert!(can_be_kept(&table).is_ok());
}
