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
        /// Whether this thread is the one being measured. The tests of the program run
        /// side by side, and what another of them asks for meanwhile is not the reader's.
        static MEASURED: Cell<bool> = const { Cell::new(false) };
    }

    fn asked(bytes: usize) {
        if !MEASURED.with(Cell::get) {
            return;
        }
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

    /// Forget what was noted, and note from here on what this thread asks for.
    pub fn begin() {
        LARGEST.store(0, Ordering::Relaxed);
        *WHO.lock().unwrap_or_else(PoisonError::into_inner) = None;
        MEASURED.with(|measured| measured.set(true));
    }

    /// The largest block this thread asked for since [`begin`], and who asked where it was
    /// large. Nothing more is noted.
    pub fn largest() -> (usize, Option<String>) {
        MEASURED.with(|measured| measured.set(false));
        (
            LARGEST.load(Ordering::Relaxed),
            WHO.lock().unwrap_or_else(PoisonError::into_inner).clone(),
        )
    }
}

#[global_allocator]
static HEAP: counted::Counted = counted::Counted;

/// One measurement at a time: the notes of the allocator are the program's, and they are
/// taken of the measuring thread alone. The readers do their work on the thread that calls
/// them.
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
    ColumnChunkMetaData, KeyValue, ParquetMetaData, ParquetMetaDataReader, ParquetMetaDataWriter,
    SortingColumn,
};
use parquet::file::properties::{WriterProperties, WriterVersion};
use std::sync::Arc;
use zeff_columns::parquet::{
    COLUMN_NOT_AS_TYPED, FOOTER_VAST, HEAD_VAST, PAGE_VAST, SCHEMA_DEEP, TEXT_NOT_UTF8, read,
};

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
    #![proptest_config(proptest::prelude::ProptestConfig {
        cases: property_cases(512),
        // A case that fails may be one that takes seconds: it is made smaller a few times
        // and no more.
        max_shrink_iters: 32,
        ..proptest::prelude::ProptestConfig::default()
    })]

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

// The footer, read as the Parquet crate reads it (step 7c).

/// The longest a small damaged file may take to be refused or read. A list of 2,147,483,647
/// truth values kept the Parquet crate at work for longer than this in a test build, and a
/// small file is read in a thousandth of it.
const AT_ONCE: std::time::Duration = std::time::Duration::from_secs(3);

/// What `reading` gives, with the largest block it asked for and the time it took.
fn timed<T>(reading: impl FnOnce() -> T) -> (T, usize, std::time::Duration) {
    let begun = std::time::Instant::now();
    let (given, largest, _) = measured(reading);
    (given, largest, begun.elapsed())
}

/// Where the footer of a file begins and ends.
fn footer_of(whole: &[u8]) -> (usize, usize) {
    let ends = whole.len() - 8;
    let length = u32::from_le_bytes(whole[ends..ends + 4].try_into().unwrap()) as usize;
    (ends - length, ends)
}

/// The file with the `over` bytes at `at` of its footer, a place counted from where the
/// footer begins, replaced by `new`, and the length of the footer written again.
fn with_footer(whole: &[u8], at: usize, over: usize, new: &[u8]) -> Vec<u8> {
    let (begins, ends) = footer_of(whole);
    let mut footer = whole[begins..ends].to_vec();
    footer.splice(at..at + over, new.iter().copied());
    let mut out = whole[..begins].to_vec();
    out.extend(&footer);
    out.extend((footer.len() as u32).to_le_bytes());
    out.extend(b"PAR1");
    out
}

/// Two files whose footers have every part a writer gives one: statistics of each column,
/// the ways its pages are written, the columns the rows are sorted by, pairs of key and
/// value, who wrote the file and the order of each column. The second has pages of the
/// second form and is not packed.
fn full_footers() -> &'static [Vec<u8>] {
    static FILES: std::sync::OnceLock<Vec<Vec<u8>>> = std::sync::OnceLock::new();
    FILES.get_or_init(|| {
        let with = |version, packing| {
            WriterProperties::builder()
                .set_writer_version(version)
                .set_compression(packing)
                .set_sorting_columns(Some(vec![SortingColumn {
                    column_idx: 0,
                    descending: false,
                    nulls_first: true,
                }]))
                .set_key_value_metadata(Some(vec![
                    KeyValue::new("a key".to_owned(), "its value".to_owned()),
                    KeyValue::new("alone".to_owned(), None),
                ]))
                .build()
        };
        vec![
            written(
                600,
                some_numbers,
                with(WriterVersion::PARQUET_1_0, Compression::SNAPPY),
            ),
            written(
                40,
                some_numbers,
                with(WriterVersion::PARQUET_2_0, Compression::UNCOMPRESSED),
            ),
        ]
    })
}

/// A list, a set or a map of 2,147,483,647 truth values in a field of its own: at place
/// 100, which no struct of the format has, and at the place after the field before it,
/// which the struct it lands in may know or not.
const TRUTHS: [&[u8]; 5] = [
    &[0x09, 0xc8, 0x01, 0xf1, 0xff, 0xff, 0xff, 0xff, 0x07],
    &[0x19, 0xf1, 0xff, 0xff, 0xff, 0xff, 0x07],
    &[0x1a, 0xf2, 0xff, 0xff, 0xff, 0xff, 0x07],
    &[0x1b, 0xff, 0xff, 0xff, 0xff, 0x07, 0x12],
    &[0xfb, 0xff, 0xff, 0xff, 0xff, 0x07, 0x21],
];

/// The file of 496 bytes that the fuzzing of 25 December 2026 kept on this machine. Its
/// footer writes the number of rows as a map, which the Parquet crate reads as a number
/// all the same, and the bytes after it then hold a list of 1,850 million truth values in
/// a field the crate does not know. The crate passed over them one at a time: 5.5 seconds
/// in the released engine, 25 in the fuzzer's build. The footer is refused before the
/// crate reads it. So are the four files that the fuzzing of the evening of 31 December
/// 2026 kept, on the code of step 7a, the third of them as past the 20 seconds a reading
/// may take there: between 1.5 and 4.1 seconds in the released engine.
#[test]
fn the_slow_footers_the_fuzzing_kept_are_refused_at_once() {
    for (name, length) in [
        ("local_2026_12_25.parquet", 496),
        ("local_2026_12_31_a.parquet", 4_636),
        ("local_2026_12_31_b.parquet", 4_636),
        ("local_2026_12_31_c.parquet", 3_361),
        ("local_2026_12_31_d.parquet", 3_359),
    ] {
        let bytes = kept(name);
        assert_eq!(bytes.len(), length, "{name}");
        let (refused, largest, took) = timed(|| read(&bytes, None).err());
        assert_eq!(
            refused,
            Some(ReadError::Damaged(FOOTER_VAST.to_owned())),
            "{name}"
        );
        assert!(took < AT_ONCE, "{name}: refused after {took:?}");
        assert!(largest < 1 << 20, "{name}: {largest} bytes");
        // What `zeff check` asks of the file is refused the same.
        let (refused, _, took) = timed(|| {
            (
                zeff_columns::parquet::facts(&bytes).err(),
                zeff_columns::parquet::names(&bytes).err(),
            )
        });
        let said = Some(ReadError::Damaged(FOOTER_VAST.to_owned()));
        assert_eq!(refused, (said.clone(), said), "{name}");
        assert!(took < AT_ONCE, "{name}: refused after {took:?}");
    }
}

/// A list of truth values that take no byte, put at every place of a whole footer in turn,
/// in place of the bytes there and between them. Where it lands as a field the Parquet
/// crate passes over, in whichever struct, the footer is refused before the crate reads
/// it; where it lands inside a text or a number the footer is read or refused by the crate
/// in its own words. Wherever it lands, the answer comes at once: the walk meets every
/// list the crate would have gone through.
#[test]
fn a_list_of_truth_values_anywhere_in_a_footer_is_refused_at_once() {
    for (file, whole) in full_footers().iter().enumerate() {
        assert_eq!(
            read(whole, None).unwrap().contents.table.columns().count(),
            3
        );
        let (begins, ends) = footer_of(whole);
        let length = ends - begins;
        assert!(length > 300, "{length}");
        let (mut vast, mut read_whole) = (0, 0);
        for at in 0..=length {
            for (form, truths) in TRUTHS.iter().enumerate() {
                for over in [0, 1, truths.len()] {
                    if at + over > length {
                        continue;
                    }
                    let damaged = with_footer(whole, at, over, truths);
                    let (given, largest, took) = timed(|| read(&damaged, None).map(|_| ()));
                    assert!(
                        took < AT_ONCE,
                        "file {file}, at {at} of {length}, form {form} over {over}: {took:?}"
                    );
                    assert!(
                        largest <= ROOM,
                        "file {file}, at {at}, form {form} over {over}: {largest} bytes"
                    );
                    match given {
                        Ok(()) => read_whole += 1,
                        Err(ReadError::Damaged(said)) if said == FOOTER_VAST => vast += 1,
                        Err(_) => {}
                    }
                }
            }
        }
        // The list is met in many places, and in some it is the value of a text.
        assert!(vast > 100, "file {file}: {vast}");
        assert!(read_whole > 0, "file {file}");
    }
}

/// A footer with the parts that a file of statistics seldom has, written by the Parquet
/// crate's own writer: decimals, times, whole numbers of a width, shapes with the box they
/// lie in, a column kept in another file, the places of an index and of a filter, and the
/// sizes of a column's values. No pages go with it: only the footer is read.
fn rare_footer() -> Vec<u8> {
    use parquet::basic::{
        ColumnOrder, DecimalType, Encoding, GeographyType, GeometryType, IntType, LogicalType,
        PageType, Repetition, SortOrder, TimeType, TimeUnit, TimestampType, Type as PhysicalType,
    };
    use parquet::file::metadata::{FileMetaData, PageEncodingStats, RowGroupMetaData};
    use parquet::geospatial::bounding_box::BoundingBox;
    use parquet::geospatial::statistics::GeospatialStatistics;
    use parquet::schema::types::{SchemaDescriptor, Type};

    let leaf = |name: &str, physical, logical, sized: (i32, i32, i32)| {
        let (length, precision, scale) = sized;
        Arc::new(
            Type::primitive_type_builder(name, physical)
                .with_repetition(Repetition::REQUIRED)
                .with_logical_type(Some(logical))
                .with_length(length)
                .with_precision(precision)
                .with_scale(scale)
                .with_id(Some(7))
                .build()
                .unwrap(),
        )
    };
    let plain = (-1, -1, -1);
    let fields = vec![
        leaf(
            "a",
            PhysicalType::FIXED_LEN_BYTE_ARRAY,
            LogicalType::Decimal(DecimalType {
                scale: 2,
                precision: 5,
            }),
            (4, 5, 2),
        ),
        leaf(
            "b",
            PhysicalType::INT64,
            LogicalType::Timestamp(TimestampType {
                is_adjusted_to_u_t_c: true,
                unit: TimeUnit::MICROS,
            }),
            plain,
        ),
        leaf(
            "c",
            PhysicalType::INT32,
            LogicalType::Time(TimeType {
                is_adjusted_to_u_t_c: false,
                unit: TimeUnit::MILLIS,
            }),
            plain,
        ),
        leaf(
            "d",
            PhysicalType::INT32,
            LogicalType::Integer(IntType {
                bit_width: 8,
                is_signed: true,
            }),
            plain,
        ),
        leaf(
            "e",
            PhysicalType::BYTE_ARRAY,
            LogicalType::Geometry(GeometryType {
                crs: Some("a system".to_owned()),
            }),
            plain,
        ),
        leaf(
            "f",
            PhysicalType::BYTE_ARRAY,
            LogicalType::Geography(GeographyType {
                crs: Some("a system".to_owned()),
                algorithm: Some(parquet::basic::EdgeInterpolationAlgorithm::VINCENTY),
            }),
            plain,
        ),
    ];
    let root = Type::group_type_builder("m")
        .with_fields(fields)
        .build()
        .unwrap();
    let schema = Arc::new(SchemaDescriptor::new(Arc::new(root)));
    let columns: Vec<ColumnChunkMetaData> = (0..schema.num_columns())
        .map(|leaf| {
            let shapes = GeospatialStatistics::new(
                Some(
                    BoundingBox::new(0.0, 1.0, 2.0, 3.0)
                        .with_zrange(4.0, 5.0)
                        .with_mrange(6.0, 7.0),
                ),
                Some(vec![1, 2]),
            );
            ColumnChunkMetaData::builder(schema.column(leaf))
                .set_encodings(vec![Encoding::PLAIN, Encoding::RLE])
                .set_file_path("elsewhere".to_owned())
                .set_num_values(1)
                .set_compression(Compression::UNCOMPRESSED)
                .set_total_compressed_size(10)
                .set_total_uncompressed_size(10)
                .set_data_page_offset(4)
                .set_index_page_offset(Some(4))
                .set_dictionary_page_offset(Some(4))
                .set_bloom_filter_offset(Some(4))
                .set_bloom_filter_length(Some(4))
                .set_offset_index_offset(Some(4))
                .set_offset_index_length(Some(4))
                .set_column_index_offset(Some(4))
                .set_column_index_length(Some(4))
                .set_unencoded_byte_array_data_bytes(Some(3))
                .set_repetition_level_histogram(Some(vec![1, 2].into()))
                .set_definition_level_histogram(Some(vec![3].into()))
                .set_geo_statistics(Box::new(shapes))
                .set_page_encoding_stats(vec![PageEncodingStats {
                    page_type: PageType::DATA_PAGE,
                    encoding: Encoding::PLAIN,
                    count: 1,
                }])
                .build()
                .unwrap()
        })
        .collect();
    let orders = vec![ColumnOrder::TYPE_DEFINED_ORDER(SortOrder::SIGNED); columns.len()];
    let group = RowGroupMetaData::builder(schema.clone())
        .set_num_rows(1)
        .set_total_byte_size(60)
        .set_column_metadata(columns)
        .set_sorting_columns(Some(vec![SortingColumn {
            column_idx: 1,
            descending: true,
            nulls_first: false,
        }]))
        .set_ordinal(0)
        .set_file_offset(4)
        .build()
        .unwrap();
    let file = FileMetaData::new(
        2,
        1,
        Some("a writer".to_owned()),
        Some(vec![KeyValue::new("k".to_owned(), "v".to_owned())]),
        schema,
        Some(orders),
    );
    let mut whole = b"PAR1".to_vec();
    ParquetMetaDataWriter::new(&mut whole, &ParquetMetaData::new(file, vec![group]))
        .finish()
        .unwrap();
    whole
}

/// A list of three items of a kind the format has not got, in a field at place 100. Where
/// the Parquet crate comes to pass over it, it refuses the footer in words that name the
/// kind, which is how a test can tell that the crate met a field at that byte.
const MARK: [u8; 4] = [0x09, 0xc8, 0x01, 0x3e];

/// Whether the Parquet crate, reading a footer, comes to pass over the [`MARK`] in it.
fn the_crate_meets_the_mark(footer: &[u8]) -> bool {
    ParquetMetaDataReader::decode_metadata(footer)
        .is_err_and(|refusal| refusal.to_string().contains("list/set element type 14"))
}

/// The reader beside the Parquet crate, place by place. The crate reads a field it knows by
/// its place whatever kind the file says it is, so each byte of a footer in turn has its
/// kind changed to another, and a field the crate does not know is put at each of the next
/// places where a field begins, and before the end of the footer. Wherever the crate comes
/// to pass over that field, a list of 2,147,483,647 truth values in the same place is
/// refused before the crate reads the footer. A walk that trusted the kinds would lose its
/// place at the changed byte and let the list through.
///
/// The crate's words can name the kind for another reason: bytes that the mark has moved
/// may be read as a list of that kind themselves, or the mark may land where the crate
/// reads a list it knows, and refuses one of truth values. So where the reader does not
/// refuse the long list, the crate is given the footer alone and must answer at once.
#[test]
fn the_reader_meets_every_list_the_parquet_crate_would_go_through() {
    let mut footers: Vec<Vec<u8>> = full_footers().to_vec();
    footers.push(rare_footer());
    for (file, whole) in footers.iter().enumerate() {
        let (begins, ends) = footer_of(whole);
        let footer = &whole[begins..ends];
        ParquetMetaDataReader::decode_metadata(footer).unwrap();
        let with = |footer: &[u8], at: usize, put: &[u8]| {
            let mut with = footer.to_vec();
            with.splice(at..at, put.iter().copied());
            with
        };
        // The places where the crate reads a field, in the footer as it was written.
        let fields: Vec<usize> = (0..footer.len())
            .filter(|at| the_crate_meets_the_mark(&with(footer, *at, &MARK)))
            .collect();
        assert!(fields.len() > 60, "file {file}: {}", fields.len());
        let (mut met, mut refused_first) = (0, 0);
        for at in 0..footer.len() {
            // As it was written, and as a byte, a number, a number of eight bytes, a text,
            // a list and a struct.
            for kind in [0, 3, 5, 7, 8, 9, 12] {
                let mut changed = footer.to_vec();
                if kind != 0 {
                    if changed[at] & 0x0f == kind {
                        continue;
                    }
                    changed[at] = (changed[at] & 0xf0) | kind;
                }
                // The changed byte alone may bring the crate to the same words.
                if the_crate_meets_the_mark(&changed) {
                    continue;
                }
                let next = fields.iter().copied().filter(|field| *field > at);
                let places: Vec<usize> = if kind == 0 {
                    if fields.contains(&at) {
                        vec![at]
                    } else {
                        vec![]
                    }
                } else {
                    next.take(3).chain(fields.last().copied()).collect()
                };
                for place in places {
                    if !the_crate_meets_the_mark(&with(&changed, place, &MARK)) {
                        continue;
                    }
                    met += 1;
                    let mut vast = whole[..begins].to_vec();
                    let damaged = with(&changed, place, TRUTHS[0]);
                    vast.extend(&damaged);
                    vast.extend((damaged.len() as u32).to_le_bytes());
                    vast.extend(b"PAR1");
                    let (refused, _, took) = timed(|| read(&vast, None).err());
                    assert!(
                        took < AT_ONCE,
                        "file {file}: byte {at} as kind {kind}, the list at {place}: {took:?}"
                    );
                    if refused == Some(ReadError::Damaged(FOOTER_VAST.to_owned())) {
                        refused_first += 1;
                        continue;
                    }
                    let begun = std::time::Instant::now();
                    let alone = ParquetMetaDataReader::decode_metadata(&damaged);
                    let took = begun.elapsed();
                    assert!(
                        took < AT_ONCE,
                        "file {file}: byte {at} as kind {kind}, the list at {place}: \
                         the crate alone took {took:?} and said {:?}",
                        alone.map(|_| "read").map_err(|refusal| refusal.to_string())
                    );
                }
            }
        }
        // Nearly every place where the crate meets the mark is one where the reader refuses
        // the long list before the crate reads it.
        assert!(
            refused_first * 100 > met * 99,
            "file {file}: {refused_first} of {met}"
        );
        assert!(met > 10_000, "file {file}: {met}");
    }
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig {
        cases: property_cases(512),
        // A case that fails may be one that takes seconds: it is made smaller a few times
        // and no more.
        max_shrink_iters: 32,
        ..proptest::prelude::ProptestConfig::default()
    })]

    /// Whatever one to four bytes of a footer are changed to, with or without a list of
    /// truth values put in it somewhere, the file is refused or read at once and no vast
    /// block is asked for.
    #[test]
    fn a_damaged_footer_is_answered_at_once_and_in_little_room(
        file in 0usize..2,
        edits in proptest::collection::vec(
            (proptest::prelude::any::<proptest::sample::Index>(), proptest::prelude::any::<u8>()),
            1..5,
        ),
        put in proptest::option::of((proptest::prelude::any::<proptest::sample::Index>(), 0usize..5)),
    ) {
        let whole = &full_footers()[file];
        let (begins, ends) = footer_of(whole);
        let mut damaged = whole.clone();
        for (at, byte) in &edits {
            damaged[begins + at.index(ends - begins)] = *byte;
        }
        if let Some((at, form)) = put {
            damaged = with_footer(&damaged, at.index(ends - begins + 1), 0, TRUTHS[form]);
        }
        let (_, largest, took) = timed(|| read(&damaged, None).map(|_| ()));
        proptest::prop_assert!(took < AT_ONCE, "{took:?}");
        proptest::prop_assert!(largest <= ROOM, "{largest} bytes");
    }
}

/// A file with no rows, written by hand: a schema of a root and one column of whole numbers,
/// the root saying it has `children` columns.
fn with_children(children: i64) -> Vec<u8> {
    let mut footer = vec![0x15, 0x02, 0x19, 0x2c, 0x48, 0x01, b'r', 0x15];
    footer.extend(as_written(children));
    footer.extend([0x00, 0x15, 0x02, 0x25, 0x00, 0x18, 0x01, b'x', 0x00]);
    footer.extend([0x16, 0x00, 0x19, 0x0c, 0x00]);
    let mut whole = b"PAR1".to_vec();
    whole.extend(&footer);
    whole.extend((footer.len() as u32).to_le_bytes());
    whole.extend(b"PAR1");
    whole
}

/// A group of the schema says how many of the elements after it are its children, and the
/// Parquet crate makes room for as many before it looks for the first: eight gigabytes for
/// a root that says 1,000,000,000 in a file of 38 bytes. A group that says more children
/// than the schema has elements after it is refused before the crate reads the footer.
#[test]
fn a_group_that_says_it_has_more_columns_than_the_schema_holds_is_refused() {
    let whole = with_children(1);
    let table = read(&whole, None).unwrap().contents.table;
    assert_eq!((table.rows(), table.columns().count()), (0, 1));
    for said in [2, 1_000, 1_000_000_000, i64::from(i32::MAX)] {
        let vast = with_children(said);
        let (refused, largest, took) = timed(|| read(&vast, None).err());
        assert_eq!(
            refused,
            Some(ReadError::Damaged(FOOTER_VAST.to_owned())),
            "{said}"
        );
        assert!(largest < 1 << 20, "{said}: {largest} bytes");
        assert!(took < AT_ONCE, "{said}: {took:?}");
    }
    // No children at the root is a table of no columns, which the reader has its own words
    // for, and a negative number is the crate's to refuse.
    for said in [0, -1] {
        let (refused, largest, _) = timed(|| read(&with_children(said), None).err());
        assert!(
            matches!(&refused, Some(ReadError::Damaged(words)) if words != FOOTER_VAST),
            "{said}: {refused:?}"
        );
        assert!(largest < 1 << 20, "{said}: {largest} bytes");
    }
}

/// A file with no rows, written by hand: `depth` groups one inside the other below the
/// root, and `columns` columns of whole numbers in the innermost.
fn nested(depth: usize, columns: usize) -> Vec<u8> {
    let count = |count: usize| as_written(count as i64);
    let mut elements = 1;
    let mut schema = vec![0x48, 0x01, b'r', 0x15];
    schema.extend(count(if depth == 0 { columns } else { 1 }));
    schema.push(0x00);
    for group in 0..depth {
        // A group that must be there: its repetition, its name and its children.
        schema.extend([0x35, 0x00, 0x18, 0x01, b'g', 0x15]);
        schema.extend(count(if group + 1 == depth { columns } else { 1 }));
        schema.push(0x00);
        elements += 1;
    }
    for column in 0..columns {
        // A column that must be there: its type, its repetition and its name.
        let name = format!("x{column}");
        schema.extend([0x15, 0x02, 0x25, 0x00, 0x18, name.len() as u8]);
        schema.extend(name.as_bytes());
        schema.push(0x00);
        elements += 1;
    }
    let mut footer = vec![0x15, 0x02, 0x19, 0xfc];
    // The number of a list's items is written without a sign.
    let mut left = elements;
    while left >= 0x80 {
        footer.push((left & 0x7f) as u8 | 0x80);
        left >>= 7;
    }
    footer.push(left as u8);
    footer.extend(&schema);
    footer.extend([0x16, 0x00, 0x19, 0x0c, 0x00]);
    let mut whole = b"PAR1".to_vec();
    whole.extend(&footer);
    whole.extend((footer.len() as u32).to_le_bytes());
    whole.extend(b"PAR1");
    whole
}

/// The Parquet crate builds the schema of a file, and the readers of its columns, by
/// functions that call themselves once for each level of nesting, with no limit. A schema
/// of 12,000 groups one inside the other, in a file of 100 kilobytes, overflowed the stack
/// and stopped the released engine where it stood; one of 3,000 groups with 3,000 columns
/// in the last, in 48 kilobytes, took 500 megabytes for the paths of its columns. A schema
/// nested in more than 64 groups is refused before the crate reads the footer.
#[test]
fn a_schema_nested_too_deep_is_refused_before_it_is_built() {
    for (depth, columns) in [(65, 1), (500, 1), (12_000, 1), (200_000, 1), (3_000, 3_000)] {
        let deep = nested(depth, columns);
        let (refused, largest, took) = timed(|| read(&deep, None).err());
        assert_eq!(
            refused,
            Some(ReadError::Damaged(SCHEMA_DEEP.to_owned())),
            "{depth} deep, {columns} columns"
        );
        assert!(largest < 1 << 20, "{depth} deep: {largest} bytes");
        assert!(took < AT_ONCE, "{depth} deep: {took:?}");
        // What `zeff check` asks of the file is refused the same.
        let said = Some(ReadError::Damaged(SCHEMA_DEEP.to_owned()));
        assert_eq!(zeff_columns::parquet::facts(&deep).err(), said, "{depth}");
        assert_eq!(zeff_columns::parquet::names(&deep).err(), said, "{depth}");
    }
}

/// A schema as deep as may be is read, on a stack of four megabytes: half of what the
/// engine has in a browser, and a sixteenth of what it runs on elsewhere. This is a test
/// build, whose calls take more stack than the released engine's.
#[test]
fn a_schema_as_deep_as_may_be_is_read_on_a_small_stack() {
    for (depth, columns) in [(0, 1), (1, 3), (64, 1), (64, 200)] {
        let whole = nested(depth, columns);
        let read = std::thread::Builder::new()
            .stack_size(4 << 20)
            .spawn(move || {
                let table = read(&whole, None).unwrap().contents.table;
                (table.rows(), table.columns().count())
            })
            .unwrap()
            .join()
            .unwrap();
        // Columns under the root are the table's; a group is one column of records.
        let variables = if depth == 0 { columns } else { 1 };
        assert_eq!(read, (0, variables), "{depth} deep, {columns} columns");
    }
}

/// The truth values that the heads of a column's pages hold where they take no byte are
/// held to the bytes of the column: as many as the column has bytes are passed over, and
/// one more is refused. Without that, a list in each head of a long column, each within
/// the bytes of the file, kept the Parquet crate at work as one vast list did.
#[test]
fn the_truth_values_in_the_heads_of_a_column_are_held_to_its_bytes() {
    let whole = written(600, some_numbers, WriterProperties::builder().build());
    let page = first_page(&whole);
    let column = described(&whole).row_group(0).column(2).compressed_size() as usize;
    // Field 9 of the head, its place written whole: a list of truth values, their number
    // written after in two bytes. The head grows by 6 bytes.
    let with = |truths: usize| {
        assert!((128..16_384).contains(&truths), "{truths}");
        let said = [(truths & 0x7f) as u8 | 0x80, (truths >> 7) as u8];
        spliced(
            &whole,
            &page,
            page.ends_at,
            page.ends_at,
            &[0x09, 0x12, 0xf1, said[0], said[1]],
        )
    };
    let held = with(column + 5);
    assert_eq!(
        described(&held).row_group(0).column(2).compressed_size() as usize,
        column + 5
    );
    assert_eq!(values(&held), values(&whole));
    assert_eq!(
        read(&with(column + 6), None).err(),
        Some(ReadError::Damaged(HEAD_VAST.to_owned()))
    );
}

/// The same over two pages: the truth values in the heads of the first and of the second
/// page of a column are counted together. Each list alone is within the column's bytes.
#[test]
fn the_truth_values_of_two_heads_of_a_column_are_counted_together() {
    let properties = WriterProperties::builder()
        .set_compression(Compression::SNAPPY)
        .set_dictionary_enabled(false)
        .build();
    let whole = written(100_000, some_numbers, properties);
    let column = described(&whole).row_group(0).column(2).compressed_size() as usize;
    // In each head a list of truth values in field 9, their number written in three bytes:
    // the column grows by 12 bytes.
    let with = |in_first: usize, in_second: usize| {
        let list = |truths: usize| {
            assert!((16_384..2_097_152).contains(&truths), "{truths}");
            [
                0x09,
                0x12,
                0xf1,
                (truths & 0x7f) as u8 | 0x80,
                ((truths >> 7) & 0x7f) as u8 | 0x80,
                (truths >> 14) as u8,
            ]
        };
        let second = second_page(&whole);
        let one = spliced(
            &whole,
            &second,
            second.ends_at,
            second.ends_at,
            &list(in_second),
        );
        let first = first_page(&one);
        spliced(&one, &first, first.ends_at, first.ends_at, &list(in_first))
    };
    let half = (column + 12) / 2;
    let held = with(half, column + 12 - half);
    assert_eq!(
        described(&held).row_group(0).column(2).compressed_size() as usize,
        column + 12
    );
    assert_eq!(read(&held, None).unwrap().contents.table.rows(), 100_000);
    assert_eq!(
        read(&with(half, column + 13 - half), None).err(),
        Some(ReadError::Damaged(HEAD_VAST.to_owned()))
    );
    assert_eq!(
        read(&with(half + 1, column + 12 - half), None).err(),
        Some(ReadError::Damaged(HEAD_VAST.to_owned()))
    );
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

// ----- text that is not text (release 0.12.0, step 7e) -----

/// A Parquet file of one column `s`, written without the Parquet crate's Arrow writer: the
/// Parquet schema is the one given, the Arrow schema the file carries says the column is of
/// the type given, and the values are the bytes given, whatever they are. `levels` are the
/// definition and the repetition levels of a column inside a list.
fn text_file(
    parquet_schema: &str,
    arrow: DataType,
    values: &[&[u8]],
    levels: Option<(&[i16], &[i16])>,
    properties: parquet::file::properties::WriterPropertiesBuilder,
) -> Vec<u8> {
    use parquet::data_type::{ByteArray, ByteArrayType};
    use parquet::file::writer::SerializedFileWriter;
    let schema = Arc::new(parquet::schema::parser::parse_message_type(parquet_schema).unwrap());
    let mut properties = properties.build();
    let said = Schema::new(vec![Field::new("s", arrow, true)]);
    parquet::arrow::add_encoded_arrow_schema_to_metadata(&said, &mut properties);
    let mut writer = SerializedFileWriter::new(Vec::new(), schema, Arc::new(properties)).unwrap();
    let mut group = writer.next_row_group().unwrap();
    let mut column = group.next_column().unwrap().unwrap();
    let values: Vec<ByteArray> = values
        .iter()
        .map(|value| ByteArray::from(value.to_vec()))
        .collect();
    let (definition, repetition) = levels.unzip();
    column
        .typed::<ByteArrayType>()
        .write_batch(&values, definition, repetition)
        .unwrap();
    column.close().unwrap();
    group.close().unwrap();
    writer.into_inner().unwrap()
}

/// The input the fuzzing of 31 December 2026 kept, on the code of step 7d: a file of seven
/// rows and thirteen columns in which one byte of the footer was changed, so that a column
/// of levels is no longer marked as text in the Parquet schema while the Arrow schema the
/// file carries still says it is a dictionary of text. The released 0.11.0 read it, showed a
/// level of a category that is two bytes and no character, counted it in a table and saved
/// it again.
#[test]
fn the_text_the_fuzzing_kept_is_refused() {
    let bytes = kept("local_2026_12_31_e.parquet");
    assert_eq!(bytes.len(), 5_244);
    assert_eq!(
        read(&bytes, None).err(),
        Some(ReadError::Damaged(TEXT_NOT_UTF8.to_owned()))
    );
    // The columns beside it are text and numbers as they were, and are read when asked for
    // alone.
    let beside = read(&bytes, Some(&["i".to_owned(), "s".to_owned()])).unwrap();
    assert_eq!(
        (beside.contents.table.rows(), beside.contents.table.n_cols()),
        (7, 2)
    );
    assert!(can_be_kept(&beside.contents.table).is_ok());
}

/// Whether a file is refused in the words given. In a release build, which is what runs a
/// script, the Parquet crate gives the bytes unchecked and the reader's own check refuses
/// them. In a test build the crate checks most of them itself and stops, and the engine
/// reports the stop it caught as a damaged page.
fn refused_as(file: &[u8], words: &str) -> bool {
    match read(file, None).err() {
        Some(ReadError::Damaged(said)) => {
            said == words
                || (cfg!(debug_assertions)
                    && said == "a page of the file is not as the format says")
        }
        _ => false,
    }
}

/// A column the Parquet schema does not mark as text is given by the Parquet crate as
/// whatever the Arrow schema of the file says, unchecked. Each way a text column is stored,
/// and each type of text, is held to UTF-8 value by value.
#[test]
fn text_is_held_to_utf8_value_by_value_however_it_is_stored() {
    use parquet::basic::Encoding;
    let plain = "message m { required binary s; }";
    let marked = "message m { required binary s (UTF8); }";
    let builder = || WriterProperties::builder();
    let stored: [(&str, parquet::file::properties::WriterPropertiesBuilder); 4] = [
        ("dictionary", builder()),
        ("plain", builder().set_dictionary_enabled(false)),
        (
            "lengths",
            builder()
                .set_dictionary_enabled(false)
                .set_encoding(Encoding::DELTA_LENGTH_BYTE_ARRAY),
        ),
        (
            "front",
            builder()
                .set_dictionary_enabled(false)
                .set_encoding(Encoding::DELTA_BYTE_ARRAY),
        ),
    ];
    let texts = || {
        [
            DataType::Utf8,
            DataType::LargeUtf8,
            DataType::Utf8View,
            DataType::Dictionary(Box::new(DataType::Int32), Box::new(DataType::Utf8)),
        ]
    };
    // A character of two bytes cut between two values, a byte that begins no character, and
    // a character cut by the end of its value.
    let not_text: [&[&[u8]]; 3] = [
        &[b"caf\xc3", b"\xa9", b"x"],
        &[b"a", b"\xff", b"b"],
        &[b"a", b"b\xe2\x82", b"c"],
    ];
    let text: &[&[u8]] = &[b"caf\xc3\xa9", b"", "\u{20ac}".as_bytes(), b"x"];
    let shown = |file: &[u8], what: &str| {
        let read = read(file, None).unwrap_or_else(|e| panic!("{what}: {e:?}"));
        let column = read.contents.table.column("s").unwrap();
        let values: Vec<String> = (0..4).map(|row| format!("{:?}", column.get(row))).collect();
        assert_eq!(values.join(" "), values_shown(column.ty()), "{what}");
        assert!(can_be_kept(&read.contents.table).is_ok(), "{what}");
    };
    for (how, properties) in stored {
        for arrow in texts() {
            let what = format!("{how} as {arrow}");
            // A dictionary of text over a column that is stored with a dictionary and not
            // marked as text comes from the crate with bytes for its values, whatever the
            // bytes are.
            let levels = matches!(arrow, DataType::Dictionary(..)) && how == "dictionary";
            let words = if levels {
                COLUMN_NOT_AS_TYPED
            } else {
                TEXT_NOT_UTF8
            };
            for values in not_text {
                let file = text_file(plain, arrow.clone(), values, None, properties.clone());
                assert!(refused_as(&file, words), "{what}");
                // Marked as text, the Parquet crate refuses it itself, or this check does:
                // refused either way.
                let file = text_file(marked, arrow.clone(), values, None, properties.clone());
                assert!(
                    matches!(read(&file, None), Err(ReadError::Damaged(_))),
                    "{what}, marked"
                );
            }
            // Text is read as it was, marked or not, and can be kept.
            shown(
                &text_file(marked, arrow.clone(), text, None, properties.clone()),
                &what,
            );
            let unmarked = text_file(plain, arrow.clone(), text, None, properties.clone());
            if levels {
                assert!(refused_as(&unmarked, COLUMN_NOT_AS_TYPED), "{what}");
            } else {
                shown(&unmarked, &what);
            }
        }
        // Bytes that the file says are bytes are no text, and are read as they are.
        let file = text_file(
            plain,
            DataType::Binary,
            not_text[1],
            None,
            properties.clone(),
        );
        let read = read(&file, None).unwrap();
        assert!(can_be_kept(&read.contents.table).is_ok(), "{how}");
    }
}

/// The four values of the test above, as a column of text and as a category show them.
fn values_shown(ty: zeff_columns::ColumnType) -> &'static str {
    match ty {
        zeff_columns::ColumnType::Str => {
            "Some(Str(\"café\")) Some(Str(\"\")) Some(Str(\"€\")) Some(Str(\"x\"))"
        }
        _ => {
            "Some(Category(\"café\")) Some(Category(\"\")) Some(Category(\"€\")) Some(Category(\"x\"))"
        }
    }
}

/// The text inside a list is held as the text of a column is.
#[test]
fn text_inside_a_list_is_held_to_utf8() {
    let schema = "message m { optional group s (LIST) { repeated group list { optional binary element; } } }";
    let list = DataType::List(Arc::new(Field::new("element", DataType::Utf8, true)));
    // Two rows: a list of two texts and a list of one.
    let levels: (&[i16], &[i16]) = (&[3, 3, 3], &[0, 1, 0]);
    let file = |values: &[&[u8]]| {
        text_file(
            schema,
            list.clone(),
            values,
            Some(levels),
            WriterProperties::builder(),
        )
    };
    assert!(refused_as(&file(&[b"a", b"\xc3", b"\xa9"]), TEXT_NOT_UTF8));
    let good = read(&file(&[b"a", b"\xc3\xa9", b"b"]), None).unwrap();
    assert_eq!(good.contents.table.rows(), 2);
    assert!(can_be_kept(&good.contents.table).is_ok());
}
