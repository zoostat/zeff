//! The readers' file of the browser's build (Engine and Project Specification, section 2.1,
//! the WebAssembly row; risk R4; release 0.11.0, step 19b).
//!
//! The engine built for the browser leaves its heavy readers out of its own file (the feature
//! `readers-apart`). They are a second WebAssembly file of the same build, which the host
//! fetches the first time a file of such a format is imported. This module is both sides of
//! what passes between the two. The engine asks a question and gives the bytes of the file to
//! read. The readers' file answers with what the kernel's reader gives: the facts of the file
//! and its table, as the Arrow stream this crate writes and reads, or a refusal.
//!
//! The readers' file is compiled from this crate, so the code that reads a file there is the
//! code the native engine runs, and the answer read back is the value the native engine holds.
//! Both sides are of one build, by the mark below, so the layout of a question and of an
//! answer has no version of its own.
//!
//! A stop inside a reader ends the readers' own instance and not the engine: the host starts
//! a new one and tells the engine, which reports a damaged file as the native engine does.

use crate::column::{ColumnError, ColumnType};
use crate::declaration::Opaque;
use crate::foreign::{Change, ForeignError};
use crate::ipc::{self, FileContents, IpcError};
use crate::parquet::{self, Contents, FileFacts, ReadError};
use crate::table::Table;
use std::sync::{PoisonError, RwLock};

/// The mark of this build's readers: 32 hexadecimal digits that the build script works out
/// from everything that decides what a reader gives. The engine and the readers' file of one
/// build have the same mark, and the engine refuses a file of another.
pub const MARK: &str = env!("ZEFF_READERS_MARK");

/// How many files the mark was worked out from, for the test that holds the list whole.
pub const MARK_SOURCES: &str = env!("ZEFF_READERS_SOURCES");

/// The folders of the crates whose sources the mark was worked out from, with a comma between
/// two, for the test that holds the list to the lock file.
pub const MARK_CRATES: &str = env!("ZEFF_READERS_CRATES");

/// How a question to the readers' file ended, as the host tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Crossing {
    /// The answer, as [`answer`] wrote it.
    Answered(Vec<u8>),
    /// A reader stopped on what the file holds. The host has started the readers afresh.
    Stopped,
    /// The readers ended without a stop of their own, as they do where memory runs out.
    NoRoom,
}

/// The way to the readers' file: the host is given the question and the bytes of the file to
/// read, apart, so that the file is not copied to be joined to the question.
pub type Host = fn(question: &[u8], file: &[u8]) -> Crossing;

static HOST: RwLock<Option<Host>> = RwLock::new(None);

/// Give the engine the way to the readers' file, once the host holds the file of this build,
/// or take it away with `None`.
pub fn connect(host: Option<Host>) {
    *HOST.write().unwrap_or_else(PoisonError::into_inner) = host;
}

fn host() -> Option<Host> {
    *HOST.read().unwrap_or_else(PoisonError::into_inner)
}

/// Whether the engine is still without its readers: never in a build that has them inside,
/// and not once the way to the readers' file has been given.
pub fn waiting() -> bool {
    cfg!(feature = "readers-apart") && host().is_none()
}

/// What is asked. The numbers are the first byte of a question.
const PARQUET_NAMES: u8 = 1;
const PARQUET_FACTS: u8 = 2;
const PARQUET_SCHEMA: u8 = 3;
const PARQUET_READ: u8 = 4;
const ARROW_READ: u8 = 5;
/// A Parquet file written. What is given as the file is the table, as the Arrow stream this
/// crate writes, and the question ends with the engine's version where the file names it.
const PARQUET_WRITE: u8 = 6;
/// An Excel workbook written (release 0.11.0, step 21). What is given as the file is the
/// table, as for a Parquet file, and the question ends with one byte, 1 when a category is
/// written as its codes.
const WORKBOOK_WRITE: u8 = 7;
/// One sheet of an Excel or OpenDocument workbook read (step 21b). The question ends with the
/// kind of workbook and what is asked; the answer is a byte, 0 when the sheet was read, then
/// the facts and the table, or the refusal.
const WORKBOOK_READ: u8 = 8;

/// The names of the columns of an Arrow file, and the names and types of all of them or of
/// those asked for (release 0.12.0, step 11): with [`ARROW_READ`], what `import` asks of an
/// Arrow file, each answered by the readers' file so that a stop ends there.
const ARROW_NAMES: u8 = 9;
const ARROW_SCHEMA: u8 = 10;

/// The first byte of an answer.
const GIVEN: u8 = 0;
const REFUSED: u8 = 1;

/// What a reader says when it stops on a damaged page, in the native engine and here.
pub(crate) const STOPPED: &str = "a page of the file is not as the format says";

/// The same of an Arrow file, whose rows lie in batches.
pub(crate) const STOPPED_BATCH: &str = "a batch of the file is not as the format says";

/// The words an error names a packing or a type by. An error holds them as words of the
/// program, so an answer names one and the engine finds its own.
const WORDS: [&str; 10] = [
    "Snappy", "gzip", "LZO", "Brotli", "LZ4", "zstd", "Int", "Date", "DateTime", "Duration",
];

fn word(text: &str) -> Option<&'static str> {
    WORDS.iter().copied().find(|word| *word == text)
}

/// What is written: counts as eight bytes, the low byte first, and text as its length and its
/// bytes.
struct Out(Vec<u8>);

impl Out {
    fn byte(&mut self, byte: u8) {
        self.0.push(byte);
    }

    fn count(&mut self, n: usize) {
        self.0.extend_from_slice(&(n as u64).to_le_bytes());
    }

    fn text(&mut self, text: &str) {
        self.count(text.len());
        self.0.extend_from_slice(text.as_bytes());
    }

    fn texts<S: AsRef<str>>(&mut self, texts: &[S]) {
        self.count(texts.len());
        for text in texts {
            self.text(text.as_ref());
        }
    }

    fn maybe(&mut self, text: Option<&str>) {
        match text {
            None => self.byte(0),
            Some(text) => {
                self.byte(1);
                self.text(text);
            }
        }
    }

    fn rest(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
}

/// What is read back. Every reading is `None` where the bytes are not what was written.
struct In<'a>(&'a [u8]);

impl<'a> In<'a> {
    fn byte(&mut self) -> Option<u8> {
        let (&byte, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(byte)
    }

    fn count(&mut self) -> Option<usize> {
        let (head, rest) = self.0.split_first_chunk::<8>()?;
        self.0 = rest;
        usize::try_from(u64::from_le_bytes(*head)).ok()
    }

    fn text(&mut self) -> Option<String> {
        let length = self.count()?;
        if length > self.0.len() {
            return None;
        }
        let (head, rest) = self.0.split_at(length);
        self.0 = rest;
        String::from_utf8(head.to_vec()).ok()
    }

    fn texts(&mut self) -> Option<Vec<String>> {
        let n = self.count()?;
        (0..n).map(|_| self.text()).collect()
    }

    fn maybe(&mut self) -> Option<Option<String>> {
        match self.byte()? {
            0 => Some(None),
            1 => Some(Some(self.text()?)),
            _ => None,
        }
    }

    fn word(&mut self) -> Option<&'static str> {
        word(&self.text()?)
    }

    fn rest(self) -> &'a [u8] {
        self.0
    }
}

fn put_type(out: &mut Out, ty: ColumnType) {
    out.text(ty.declaration().extension_name);
    match ty {
        ColumnType::Opaque(Opaque::Period(frequency)) => out.maybe(Some(&frequency.as_str())),
        _ => out.maybe(None),
    }
}

fn take_type(input: &mut In<'_>) -> Option<ColumnType> {
    let name = input.text()?;
    let frequency = input.maybe()?;
    ColumnType::from_extension_name(&name, frequency.as_deref())
}

fn put_columns(out: &mut Out, columns: &[(String, ColumnType)]) {
    out.count(columns.len());
    for (name, ty) in columns {
        out.text(name);
        put_type(out, *ty);
    }
}

fn take_columns(input: &mut In<'_>) -> Option<Vec<(String, ColumnType)>> {
    let n = input.count()?;
    (0..n)
        .map(|_| Some((input.text()?, take_type(input)?)))
        .collect()
}

fn put_changes(out: &mut Out, changes: &[(String, Change)]) {
    out.count(changes.len());
    for (name, change) in changes {
        out.text(name);
        match change {
            Change::NanAsNa(n) => {
                out.byte(0);
                out.count(*n);
            }
            Change::TimeZone(zone) => {
                out.byte(1);
                out.text(zone);
            }
            Change::FinerThanMicroseconds(n) => {
                out.byte(2);
                out.count(*n);
            }
            Change::DecimalAsFloat => out.byte(3),
            Change::TimeOfDayAsText => out.byte(4),
            Change::LevelsNotKept => out.byte(5),
        }
    }
}

fn take_changes(input: &mut In<'_>) -> Option<Vec<(String, Change)>> {
    let n = input.count()?;
    (0..n)
        .map(|_| {
            let name = input.text()?;
            let change = match input.byte()? {
                0 => Change::NanAsNa(input.count()?),
                1 => Change::TimeZone(input.text()?),
                2 => Change::FinerThanMicroseconds(input.count()?),
                3 => Change::DecimalAsFloat,
                4 => Change::TimeOfDayAsText,
                5 => Change::LevelsNotKept,
                _ => return None,
            };
            Some((name, change))
        })
        .collect()
}

fn put_column_error(out: &mut Out, error: &ColumnError) {
    match error {
        ColumnError::DuplicateLevel(level) => {
            out.byte(0);
            out.text(level);
        }
        ColumnError::CodeOutOfRange { code, levels } => {
            out.byte(1);
            out.0.extend_from_slice(&code.to_le_bytes());
            out.count(*levels);
        }
        ColumnError::WrongStorage { expected, found } => {
            out.byte(2);
            out.text(expected);
            out.text(found);
        }
    }
}

fn take_column_error(input: &mut In<'_>) -> Option<ColumnError> {
    Some(match input.byte()? {
        0 => ColumnError::DuplicateLevel(input.text()?),
        1 => {
            let (head, rest) = input.0.split_first_chunk::<4>()?;
            input.0 = rest;
            ColumnError::CodeOutOfRange {
                code: i32::from_le_bytes(*head),
                levels: input.count()?,
            }
        }
        2 => ColumnError::WrongStorage {
            expected: input.text()?,
            found: input.text()?,
        },
        _ => return None,
    })
}

fn put_columns_error(out: &mut Out, error: &IpcError) {
    match error {
        IpcError::Malformed(detail) => {
            out.byte(0);
            out.text(detail);
        }
        IpcError::UnknownType { field, found } => {
            out.byte(1);
            out.text(field);
            out.text(found);
        }
        IpcError::Storage { field, error } => {
            out.byte(2);
            out.text(field);
            put_column_error(out, error);
        }
        IpcError::SeveralBatches(n) => {
            out.byte(3);
            out.count(*n);
        }
        IpcError::Foreign {
            field,
            error: ForeignError::NoType(found),
        } => {
            out.byte(4);
            out.text(field);
            out.text(found);
        }
        IpcError::Foreign {
            field,
            error: ForeignError::OutOfRange { row, value, ty },
        } => {
            out.byte(5);
            out.text(field);
            out.count(*row);
            out.text(value);
            out.text(ty);
        }
        IpcError::Compression(how) => {
            out.byte(6);
            out.text(how);
        }
        IpcError::FeatherV1 => out.byte(7),
        IpcError::RepeatedName(name) => {
            out.byte(8);
            out.text(name);
        }
        IpcError::NoColumn { name, names } => {
            out.byte(9);
            out.text(name);
            out.texts(names);
        }
        IpcError::NoReaders => out.byte(10),
        IpcError::NoRoom => out.byte(11),
    }
}

fn take_columns_error(input: &mut In<'_>) -> Option<IpcError> {
    Some(match input.byte()? {
        0 => IpcError::Malformed(input.text()?),
        1 => IpcError::UnknownType {
            field: input.text()?,
            found: input.text()?,
        },
        2 => IpcError::Storage {
            field: input.text()?,
            error: take_column_error(input)?,
        },
        3 => IpcError::SeveralBatches(input.count()?),
        4 => IpcError::Foreign {
            field: input.text()?,
            error: ForeignError::NoType(input.text()?),
        },
        5 => IpcError::Foreign {
            field: input.text()?,
            error: ForeignError::OutOfRange {
                row: input.count()?,
                value: input.text()?,
                ty: input.word()?,
            },
        },
        6 => IpcError::Compression(input.word()?),
        7 => IpcError::FeatherV1,
        8 => IpcError::RepeatedName(input.text()?),
        9 => IpcError::NoColumn {
            name: input.text()?,
            names: input.texts()?,
        },
        10 => IpcError::NoReaders,
        11 => IpcError::NoRoom,
        _ => return None,
    })
}

fn put_error(out: &mut Out, error: &ReadError) {
    match error {
        ReadError::NotParquet => out.byte(0),
        ReadError::Encrypted => out.byte(1),
        ReadError::Damaged(detail) => {
            out.byte(2);
            out.text(detail);
        }
        ReadError::Compression(how) => {
            out.byte(3);
            out.text(how);
        }
        ReadError::Columns(error) => {
            out.byte(4);
            put_columns_error(out, error);
        }
    }
}

fn take_error(input: &mut In<'_>) -> Option<ReadError> {
    Some(match input.byte()? {
        0 => ReadError::NotParquet,
        1 => ReadError::Encrypted,
        2 => ReadError::Damaged(input.text()?),
        3 => ReadError::Compression(input.word()?),
        4 => ReadError::Columns(take_columns_error(input)?),
        _ => return None,
    })
}

/// The columns a question asks for: none named, or these.
fn put_asked(out: &mut Out, columns: Option<&[String]>) {
    match columns {
        None => out.byte(0),
        Some(names) => {
            out.byte(1);
            out.texts(names);
        }
    }
}

fn take_asked(input: &mut In<'_>) -> Option<Option<Vec<String>>> {
    match input.byte()? {
        0 => Some(None),
        1 => Some(Some(input.texts()?)),
        _ => None,
    }
}

/// A table and what reading changed in it, the table last, as the Arrow stream this crate
/// writes.
fn put_contents(out: &mut Out, contents: &FileContents) -> Result<(), IpcError> {
    put_changes(out, &contents.changes);
    out.maybe(contents.engine.as_deref());
    out.rest(&ipc::write(&contents.table)?);
    Ok(())
}

fn take_contents(mut input: In<'_>) -> Option<Result<FileContents, IpcError>> {
    let changes = take_changes(&mut input)?;
    let engine = input.maybe()?;
    Some(ipc::read(input.rest()).map(|table| FileContents {
        table,
        changes,
        engine,
    }))
}

/// An answer that was begun and then met a refusal is written again from its start.
fn given(write: impl FnOnce(&mut Out) -> Result<(), ReadError>) -> Vec<u8> {
    let mut out = Out(vec![GIVEN]);
    match write(&mut out) {
        Ok(()) => out.0,
        Err(error) => refused(&error),
    }
}

fn refused(error: &ReadError) -> Vec<u8> {
    let mut out = Out(vec![REFUSED]);
    put_error(&mut out, error);
    out.0
}

/// The answer of the readers' file to a question of the engine about `file`.
///
/// This is all the readers' file does. It is public so that the file's own crate can call
/// it, and so that a native test can stand in for the file.
pub fn answer(question: &[u8], file: &[u8]) -> Vec<u8> {
    let mut input = In(question);
    let asked = (|| Some((input.byte()?, take_asked(&mut input)?)))();
    let Some((what, columns)) = asked else {
        return refused(&unreadable("question"));
    };
    let columns = columns.as_deref();
    match what {
        PARQUET_NAMES => given(|out| {
            out.texts(&parquet::names_here(file)?);
            Ok(())
        }),
        PARQUET_FACTS => given(|out| {
            let facts = parquet::facts_here(file)?;
            put_columns(out, &facts.columns);
            out.count(facts.rows);
            out.maybe(facts.written_by.as_deref());
            out.texts(&facts.packed_with);
            Ok(())
        }),
        PARQUET_SCHEMA => given(|out| {
            let columns = parquet::schema_columns_asked_here(file, columns.unwrap_or(&[]))?;
            put_columns(out, &columns);
            Ok(())
        }),
        PARQUET_READ => given(|out| {
            let read = parquet::read_here(file, columns)?;
            out.count(read.columns_in_file);
            out.maybe(read.written_by.as_deref());
            out.texts(&read.packed_with);
            put_contents(out, &read.contents).map_err(ReadError::Columns)
        }),
        ARROW_READ => given(|out| {
            let contents =
                ipc::read_file_columns_here(file, columns).map_err(ReadError::Columns)?;
            put_contents(out, &contents).map_err(ReadError::Columns)
        }),
        ARROW_NAMES => given(|out| {
            out.texts(&ipc::file_names_here(file).map_err(ReadError::Columns)?);
            Ok(())
        }),
        ARROW_SCHEMA => given(|out| {
            let columns = match columns {
                None => ipc::file_schema_here(file),
                Some(asked) => ipc::file_schema_columns_here(file, asked),
            }
            .map_err(ReadError::Columns)?;
            put_columns(out, &columns);
            Ok(())
        }),
        PARQUET_WRITE => {
            let Some(engine) = input.maybe() else {
                return refused(&unreadable("question"));
            };
            given(|out| {
                let table = ipc::read(file).map_err(ReadError::Columns)?;
                let written = crate::parquet_write::write_here(&table, engine.as_deref())
                    .map_err(ReadError::Columns)?;
                out.rest(&written);
                Ok(())
            })
        }
        WORKBOOK_WRITE => {
            let codes = match input.byte() {
                Some(0) => false,
                Some(1) => true,
                _ => return refused(&unreadable("question")),
            };
            given(|out| {
                let table = ipc::read(file).map_err(ReadError::Columns)?;
                let written =
                    crate::workbook_write::write_here(&table, codes).map_err(ReadError::Columns)?;
                out.rest(&written);
                Ok(())
            })
        }
        WORKBOOK_READ => {
            let Some((kind, ask)) = take_ask(&mut input) else {
                return refused(&unreadable("question"));
            };
            let mut out = Out(vec![GIVEN]);
            match crate::workbook::read_here(file, kind, &ask) {
                Ok(read) => match ipc::write(&read.table) {
                    Ok(stream) => {
                        out.byte(0);
                        put_facts(&mut out, &read.facts);
                        out.rest(&stream);
                    }
                    Err(error) => put_workbook_error(
                        &mut out,
                        &crate::workbook::WorkbookError::Transport(error),
                    ),
                },
                Err(error) => put_workbook_error(&mut out, &error),
            }
            out.0
        }
        _ => refused(&unreadable("question")),
    }
}

fn kind_byte(kind: crate::workbook::Kind) -> u8 {
    use crate::workbook::Kind;
    match kind {
        Kind::Xlsx => 0,
        Kind::Xls => 1,
        Kind::Xlsb => 2,
        Kind::Ods => 3,
    }
}

fn kind_of(byte: u8) -> Option<crate::workbook::Kind> {
    use crate::workbook::Kind;
    Some(match byte {
        0 => Kind::Xlsx,
        1 => Kind::Xls,
        2 => Kind::Xlsb,
        3 => Kind::Ods,
        _ => return None,
    })
}

fn put_sheet(out: &mut Out, sheet: Option<&crate::workbook::Sheet>) {
    use crate::workbook::Sheet;
    match sheet {
        None => out.byte(0),
        Some(Sheet::Name(name)) => {
            out.byte(1);
            out.text(name);
        }
        Some(Sheet::Number(n)) => {
            out.byte(2);
            out.count(*n);
        }
    }
}

fn take_sheet(input: &mut In<'_>) -> Option<Option<crate::workbook::Sheet>> {
    use crate::workbook::Sheet;
    Some(match input.byte()? {
        0 => None,
        1 => Some(Sheet::Name(input.text()?)),
        2 => Some(Sheet::Number(input.count()?)),
        _ => return None,
    })
}

fn take_ask(input: &mut In<'_>) -> Option<(crate::workbook::Kind, crate::workbook::Ask)> {
    let kind = kind_of(input.byte()?)?;
    let sheet = take_sheet(input)?;
    let range = input.maybe()?;
    let header = input.byte()? == 1;
    let na = input.texts()?;
    Some((
        kind,
        crate::workbook::Ask {
            sheet,
            range,
            header,
            na,
        },
    ))
}

fn put_counts(out: &mut Out, counts: &[usize]) {
    out.count(counts.len());
    for n in counts {
        out.count(*n);
    }
}

fn take_counts(input: &mut In<'_>) -> Option<Vec<usize>> {
    let n = input.count()?;
    (0..n).map(|_| input.count()).collect()
}

fn put_facts(out: &mut Out, facts: &crate::workbook::Facts) {
    out.byte(kind_byte(facts.kind));
    out.text(&facts.sheet);
    out.count(facts.position);
    out.texts(&facts.sheets);
    out.text(&facts.range);
    match &facts.names {
        None => out.byte(0),
        Some(names) => {
            out.byte(1);
            out.texts(names);
        }
    }
    put_counts(out, &facts.mixed);
    put_counts(out, &facts.times_of_day);
    out.count(facts.impossible_days);
    out.count(facts.outside_days);
    let errors: Vec<usize> = facts.errors.iter().flat_map(|(a, b)| [*a, *b]).collect();
    put_counts(out, &errors);
    let na_cells: Vec<usize> = facts.na_cells.iter().flat_map(|(a, b)| [*a, *b]).collect();
    put_counts(out, &na_cells);
    out.count(facts.formulas);
    out.count(facts.formulas_without_value);
    out.texts(&facts.merged);
    out.byte(u8::from(facts.from_1904));
    match &facts.by_place {
        None => out.byte(0),
        Some(by_place) => {
            out.byte(1);
            out.count(by_place.rows);
            out.count(by_place.cells);
            out.text(&by_place.first_row);
            out.text(&by_place.first_cell);
        }
    }
}

fn take_facts(input: &mut In<'_>) -> Option<crate::workbook::Facts> {
    let kind = kind_of(input.byte()?)?;
    let sheet = input.text()?;
    let position = input.count()?;
    let sheets = input.texts()?;
    let range = input.text()?;
    let names = match input.byte()? {
        0 => None,
        1 => Some(input.texts()?),
        _ => return None,
    };
    let mixed = take_counts(input)?;
    let times_of_day = take_counts(input)?;
    let impossible_days = input.count()?;
    let outside_days = input.count()?;
    let errors = take_counts(input)?;
    let errors = errors
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&[a, b]| (a, b))
        .collect();
    let na_cells = take_counts(input)?;
    let na_cells = na_cells
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&[a, b]| (a, b))
        .collect();
    let formulas = input.count()?;
    let formulas_without_value = input.count()?;
    let merged = input.texts()?;
    let from_1904 = input.byte()? == 1;
    let by_place = match input.byte()? {
        0 => None,
        1 => Some(crate::workbook::ByPlace {
            rows: input.count()?,
            cells: input.count()?,
            first_row: input.text()?,
            first_cell: input.text()?,
        }),
        _ => return None,
    };
    Some(crate::workbook::Facts {
        kind,
        sheet,
        position,
        sheets,
        range,
        names,
        mixed,
        times_of_day,
        impossible_days,
        outside_days,
        errors,
        na_cells,
        formulas,
        formulas_without_value,
        merged,
        from_1904,
        by_place,
    })
}

fn put_workbook_error(out: &mut Out, error: &crate::workbook::WorkbookError) {
    use crate::workbook::WorkbookError;
    match error {
        WorkbookError::NotWorkbook(why) => {
            out.byte(1);
            out.text(why);
        }
        WorkbookError::Password => out.byte(2),
        WorkbookError::NoSheet { asked, sheets } => {
            out.byte(3);
            put_sheet(out, Some(asked));
            out.texts(sheets);
        }
        WorkbookError::Range(range) => {
            out.byte(4);
            out.text(range);
        }
        WorkbookError::Damaged(why) => {
            out.byte(5);
            out.text(why);
        }
        WorkbookError::Transport(error) => {
            out.byte(6);
            out.text(&error.to_string());
        }
    }
}

fn take_workbook_answer(
    mut input: In<'_>,
) -> Option<Result<crate::workbook::Read, crate::workbook::WorkbookError>> {
    use crate::workbook::WorkbookError;
    Some(match input.byte()? {
        0 => {
            let facts = take_facts(&mut input)?;
            match ipc::read(input.rest()) {
                Ok(table) => Ok(crate::workbook::Read { table, facts }),
                Err(error) => Err(WorkbookError::Transport(error)),
            }
        }
        1 => Err(WorkbookError::NotWorkbook(input.text()?)),
        2 => Err(WorkbookError::Password),
        3 => Err(WorkbookError::NoSheet {
            asked: take_sheet(&mut input)??,
            sheets: input.texts()?,
        }),
        4 => Err(WorkbookError::Range(input.text()?)),
        5 => Err(WorkbookError::Damaged(input.text()?)),
        6 => Err(WorkbookError::Transport(IpcError::Malformed(input.text()?))),
        _ => return None,
    })
}

/// What is said where one side cannot read the other, which two files of one build never meet.
fn unreadable(what: &str) -> ReadError {
    ReadError::Columns(IpcError::Malformed(format!(
        "the readers' file and the engine do not agree on the layout of {}",
        match what {
            "question" => "a question",
            _ => "an answer",
        }
    )))
}

/// Ask the readers' file, and read its answer with `read`.
fn ask<T>(
    what: u8,
    columns: Option<&[String]>,
    file: &[u8],
    read: impl FnOnce(In<'_>) -> Option<Result<T, ReadError>>,
) -> Result<T, ReadError> {
    ask_more(what, columns, |_| {}, file, read)
}

/// [`ask`], with more written at the end of the question.
fn ask_more<T>(
    what: u8,
    columns: Option<&[String]>,
    more: impl FnOnce(&mut Out),
    file: &[u8],
    read: impl FnOnce(In<'_>) -> Option<Result<T, ReadError>>,
) -> Result<T, ReadError> {
    let Some(host) = host() else {
        return Err(ReadError::Columns(IpcError::NoReaders));
    };
    let mut question = Out(vec![what]);
    put_asked(&mut question, columns);
    more(&mut question);
    match host(&question.0, file) {
        Crossing::Stopped => Err(ReadError::Damaged(STOPPED.to_owned())),
        Crossing::NoRoom => Err(ReadError::Columns(IpcError::NoRoom)),
        Crossing::Answered(reply) => {
            let mut input = In(&reply);
            match input.byte() {
                Some(GIVEN) => read(input).unwrap_or_else(|| Err(unreadable("answer"))),
                Some(REFUSED) => {
                    Err(take_error(&mut input).unwrap_or_else(|| unreadable("answer")))
                }
                _ => Err(unreadable("answer")),
            }
        }
    }
}

/// [`parquet::names`], asked of the readers' file.
pub(crate) fn parquet_names(file: &[u8]) -> Result<Vec<String>, ReadError> {
    ask(PARQUET_NAMES, None, file, |mut input| input.texts().map(Ok))
}

/// [`parquet::facts`], asked of the readers' file.
pub(crate) fn parquet_facts(file: &[u8]) -> Result<FileFacts, ReadError> {
    ask(PARQUET_FACTS, None, file, |mut input| {
        Some(Ok(FileFacts {
            columns: take_columns(&mut input)?,
            rows: input.count()?,
            written_by: input.maybe()?,
            packed_with: packings(&mut input)?,
        }))
    })
}

/// [`parquet::schema_columns_asked`], asked of the readers' file.
pub(crate) fn parquet_schema(
    file: &[u8],
    columns: &[String],
) -> Result<Vec<(String, ColumnType)>, ReadError> {
    ask(PARQUET_SCHEMA, Some(columns), file, |mut input| {
        take_columns(&mut input).map(Ok)
    })
}

/// [`parquet::read`], asked of the readers' file.
pub(crate) fn parquet_read(file: &[u8], columns: Option<&[String]>) -> Result<Contents, ReadError> {
    ask(PARQUET_READ, columns, file, |mut input| {
        let columns_in_file = input.count()?;
        let written_by = input.maybe()?;
        let packed_with = packings(&mut input)?;
        Some(
            take_contents(input)?
                .map(|contents| Contents {
                    contents,
                    columns_in_file,
                    written_by,
                    packed_with,
                })
                .map_err(ReadError::Columns),
        )
    })
}

/// [`crate::parquet_write::write`], asked of the readers' file.
pub(crate) fn parquet_write(table: &Table, engine: Option<&str>) -> Result<Vec<u8>, IpcError> {
    if host().is_none() {
        return Err(IpcError::NoReaders);
    }
    let stream = ipc::write(table)?;
    ask_more(
        PARQUET_WRITE,
        None,
        |question| question.maybe(engine),
        &stream,
        |input| Some(Ok(input.rest().to_vec())),
    )
    .map_err(|error| match error {
        ReadError::Columns(error) => error,
        // The writer has no file to blame: a stop is a fault of its own.
        ReadError::Damaged(_) => IpcError::Malformed("the writer of Parquet files stopped".into()),
        other => IpcError::Malformed(other.to_string()),
    })
}

/// [`crate::workbook_write::write`], asked of the readers' file.
pub(crate) fn workbook_write(table: &Table, codes: bool) -> Result<Vec<u8>, IpcError> {
    if host().is_none() {
        return Err(IpcError::NoReaders);
    }
    let stream = ipc::write(table)?;
    ask_more(
        WORKBOOK_WRITE,
        None,
        |question| question.byte(u8::from(codes)),
        &stream,
        |input| Some(Ok(input.rest().to_vec())),
    )
    .map_err(|error| match error {
        ReadError::Columns(error) => error,
        ReadError::Damaged(_) => IpcError::Malformed("the writer of workbooks stopped".into()),
        other => IpcError::Malformed(other.to_string()),
    })
}

/// [`crate::workbook::read`], asked of the readers' file.
pub(crate) fn workbook_read(
    file: &[u8],
    kind: crate::workbook::Kind,
    ask: &crate::workbook::Ask,
) -> Result<crate::workbook::Read, crate::workbook::WorkbookError> {
    use crate::workbook::WorkbookError;
    let Some(host) = host() else {
        return Err(WorkbookError::Transport(IpcError::NoReaders));
    };
    let mut question = Out(vec![WORKBOOK_READ]);
    put_asked(&mut question, None);
    question.byte(kind_byte(kind));
    put_sheet(&mut question, ask.sheet.as_ref());
    question.maybe(ask.range.as_deref());
    question.byte(u8::from(ask.header));
    question.texts(&ask.na);
    let fault = || WorkbookError::Damaged("the readers' file and the engine do not agree".into());
    match host(&question.0, file) {
        Crossing::Stopped => Err(WorkbookError::Damaged(STOPPED.to_owned())),
        Crossing::NoRoom => Err(WorkbookError::Transport(IpcError::NoRoom)),
        Crossing::Answered(reply) => {
            let mut input = In(&reply);
            match input.byte() {
                Some(GIVEN) => take_workbook_answer(input).unwrap_or_else(|| Err(fault())),
                _ => Err(fault()),
            }
        }
    }
}

/// A refusal of the readers' file in the words of the Arrow reader: a stop is a batch that is
/// not as the format says, as the native engine says where it catches one.
fn arrow_refusal(error: ReadError) -> IpcError {
    match error {
        ReadError::Columns(error) => error,
        ReadError::Damaged(detail) if detail == STOPPED => {
            IpcError::Malformed(STOPPED_BATCH.to_owned())
        }
        ReadError::Damaged(detail) => IpcError::Malformed(detail),
        other => IpcError::Malformed(other.to_string()),
    }
}

/// [`ipc::read_file_columns`], asked of the readers' file: every Arrow file a script imports
/// in the browser's build, and a file packed with zstd wherever the engine meets one.
pub(crate) fn arrow_read(
    file: &[u8],
    columns: Option<&[String]>,
) -> Result<FileContents, IpcError> {
    ask(ARROW_READ, columns, file, |input| {
        Some(take_contents(input)?.map_err(ReadError::Columns))
    })
    .map_err(arrow_refusal)
}

/// [`ipc::file_names`], asked of the readers' file.
pub(crate) fn arrow_names(file: &[u8]) -> Result<Vec<String>, IpcError> {
    ask(ARROW_NAMES, None, file, |mut input| input.texts().map(Ok)).map_err(arrow_refusal)
}

/// [`ipc::file_schema`] where `columns` is `None`, and [`ipc::file_schema_columns`] where it
/// names some, asked of the readers' file.
pub(crate) fn arrow_schema(
    file: &[u8],
    columns: Option<&[String]>,
) -> Result<Vec<(String, ColumnType)>, IpcError> {
    ask(ARROW_SCHEMA, columns, file, |mut input| {
        take_columns(&mut input).map(Ok)
    })
    .map_err(arrow_refusal)
}

fn packings(input: &mut In<'_>) -> Option<Vec<&'static str>> {
    let n = input.count()?;
    (0..n).map(|_| input.word()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every refusal comes back from an answer as it went in.
    #[test]
    fn every_refusal_is_read_back_as_it_was_written() {
        let columns = [
            IpcError::Malformed("cut short".to_owned()),
            IpcError::UnknownType {
                field: "x".to_owned(),
                found: "zeff.future".to_owned(),
            },
            IpcError::Storage {
                field: "g".to_owned(),
                error: ColumnError::DuplicateLevel("a".to_owned()),
            },
            IpcError::Storage {
                field: "g".to_owned(),
                error: ColumnError::CodeOutOfRange {
                    code: -3,
                    levels: 2,
                },
            },
            IpcError::Storage {
                field: "g".to_owned(),
                error: ColumnError::WrongStorage {
                    expected: "Int".to_owned(),
                    found: "Utf8".to_owned(),
                },
            },
            IpcError::SeveralBatches(4),
            IpcError::Foreign {
                field: "u".to_owned(),
                error: ForeignError::NoType("Union".to_owned()),
            },
            IpcError::Foreign {
                field: "big".to_owned(),
                error: ForeignError::OutOfRange {
                    row: 6,
                    value: "18446744073709551615".to_owned(),
                    ty: "Int",
                },
            },
            IpcError::Compression("zstd"),
            IpcError::FeatherV1,
            IpcError::RepeatedName("x".to_owned()),
            IpcError::NoColumn {
                name: "wge".to_owned(),
                names: vec!["wage".to_owned(), "ç é".to_owned(), String::new()],
            },
            IpcError::NoReaders,
            IpcError::NoRoom,
        ];
        let mut errors = vec![
            ReadError::NotParquet,
            ReadError::Encrypted,
            ReadError::Damaged("the footer".to_owned()),
            ReadError::Compression("LZO"),
        ];
        errors.extend(columns.into_iter().map(ReadError::Columns));
        for error in errors {
            let written = refused(&error);
            let mut input = In(&written);
            assert_eq!(input.byte(), Some(REFUSED));
            assert_eq!(take_error(&mut input), Some(error.clone()), "{error:?}");
            assert!(input.rest().is_empty());
            // Cut anywhere, it is known not to be whole.
            for length in 1..written.len() {
                let mut input = In(&written[1..length]);
                assert_eq!(take_error(&mut input), None, "{error:?} cut to {length}");
            }
        }
    }

    /// Every word an error can hold is one the engine finds again.
    #[test]
    fn the_words_of_an_error_are_found_again() {
        for name in ["Int", "Date", "DateTime", "Duration", "LZO", "zstd"] {
            assert_eq!(word(name), Some(name));
        }
        assert_eq!(word("int"), None);
    }

    #[test]
    fn every_type_and_every_change_is_read_back() {
        let mut types = vec![
            ColumnType::Bool,
            ColumnType::Int,
            ColumnType::Float,
            ColumnType::Str,
            ColumnType::Date,
            ColumnType::DateTime,
            ColumnType::Category,
        ];
        types.extend(Opaque::ALL.map(ColumnType::Opaque));
        let columns: Vec<(String, ColumnType)> = types
            .iter()
            .enumerate()
            .map(|(i, ty)| (format!("v{i}"), *ty))
            .collect();
        let mut out = Out(Vec::new());
        put_columns(&mut out, &columns);
        assert_eq!(take_columns(&mut In(&out.0)), Some(columns));

        let changes = vec![
            ("x".to_owned(), Change::NanAsNa(3)),
            ("p".to_owned(), Change::TimeZone("Europe/Paris".to_owned())),
            ("t".to_owned(), Change::FinerThanMicroseconds(1)),
            ("d".to_owned(), Change::DecimalAsFloat),
            ("h".to_owned(), Change::TimeOfDayAsText),
            ("f".to_owned(), Change::LevelsNotKept),
        ];
        let mut out = Out(Vec::new());
        put_changes(&mut out, &changes);
        assert_eq!(take_changes(&mut In(&out.0)), Some(changes));
    }

    /// The files R wrote for the reference, of one folder of `tests/reference/r`.
    fn reference_files(folder: &str) -> Vec<(String, Vec<u8>)> {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/reference/r")
            .join(folder);
        let mut files: Vec<(String, Vec<u8>)> = std::fs::read_dir(&folder)
            .expect("the folder of reference files")
            .flatten()
            .map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                (name, std::fs::read(entry.path()).expect("a reference file"))
            })
            .collect();
        files.sort();
        files
    }

    /// The readers' file in this very program: what it would answer, with nothing between.
    fn within(question: &[u8], file: &[u8]) -> Crossing {
        Crossing::Answered(answer(question, file))
    }

    fn stops(_: &[u8], _: &[u8]) -> Crossing {
        Crossing::Stopped
    }

    fn ends(_: &[u8], _: &[u8]) -> Crossing {
        Crossing::NoRoom
    }

    fn garbles(_: &[u8], _: &[u8]) -> Crossing {
        Crossing::Answered(vec![GIVEN, 0xff, 0xff])
    }

    /// Every file R wrote reads through a question and its answer to what it reads directly,
    /// whole and by some of its columns, and is refused in the same words. Then what the
    /// engine says where the readers stop, end, answer what is no answer, or are not there.
    /// The way to the readers is one for the whole program, so this is one test.
    #[test]
    fn a_file_reads_through_the_readers_file_as_it_reads_directly() {
        connect(Some(within));
        let parquet = reference_files("parquet_files");
        assert!(parquet.len() >= 18, "{} Parquet files", parquet.len());
        let mut read_whole = 0;
        for (name, file) in &parquet {
            let names = parquet::names_here(file);
            assert_eq!(parquet_names(file), names, "{name}");
            assert_eq!(parquet_facts(file), parquet::facts_here(file), "{name}");
            let whole = parquet::read_here(file, None);
            assert_eq!(parquet_read(file, None), whole, "{name}");
            read_whole += usize::from(whole.is_ok());
            let Ok(names) = names else { continue };
            // Its last column and its first, in that order, and with a name it has not.
            let mut some = vec![names[names.len() - 1].clone(), names[0].clone()];
            some.dedup();
            assert_eq!(
                parquet_schema(file, &some),
                parquet::schema_columns_asked_here(file, &some),
                "{name}"
            );
            assert_eq!(
                parquet_read(file, Some(&some)),
                parquet::read_here(file, Some(&some)),
                "{name}"
            );
            some.push("no such column".to_owned());
            let refused = parquet::read_here(file, Some(&some));
            assert!(refused.is_err(), "{name}");
            assert_eq!(parquet_read(file, Some(&some)), refused, "{name}");
            assert_eq!(
                parquet_schema(file, &some),
                parquet::schema_columns_asked_here(file, &some),
                "{name}"
            );
        }
        assert!(read_whole >= 14, "{read_whole} files read whole");
        // A file that is no Parquet file, and one cut short.
        for file in [&b"PAR1"[..], b"", &parquet[0].1[..parquet[0].1.len() / 2]] {
            assert_eq!(parquet_read(file, None), parquet::read_here(file, None));
            assert_eq!(parquet_facts(file), parquet::facts_here(file));
            assert!(parquet_read(file, None).is_err());
        }

        // The Arrow files, every one of which the browser's engine sends (release 0.12.0,
        // step 11): the names, the schema whole and of some columns, and the table.
        let arrow = reference_files("arrow_files");
        assert!(arrow.iter().any(|(name, _)| name == "r_frame_zstd.arrow"));
        assert!(arrow.len() >= 10, "{} Arrow files", arrow.len());
        let mut read_whole = 0;
        for (name, file) in &arrow {
            let whole = ipc::read_file_columns_here(file, None);
            assert_eq!(arrow_read(file, None), whole, "{name}");
            assert_eq!(arrow_names(file), ipc::file_names_here(file), "{name}");
            assert_eq!(
                arrow_schema(file, None),
                ipc::file_schema_here(file),
                "{name}"
            );
            let Ok(names) = ipc::file_names_here(file) else {
                continue;
            };
            read_whole += usize::from(whole.is_ok());
            // Its last column and its first, in that order, and with a name it has not.
            let mut some = vec![names[names.len() - 1].clone(), names[0].clone()];
            some.dedup();
            assert_eq!(
                arrow_read(file, Some(&some)),
                ipc::read_file_columns_here(file, Some(&some)),
                "{name}"
            );
            assert_eq!(
                arrow_schema(file, Some(&some)),
                ipc::file_schema_columns_here(file, &some),
                "{name}"
            );
            some.push("no such column".to_owned());
            let refused = ipc::file_schema_columns_here(file, &some);
            assert!(refused.is_err(), "{name}");
            assert_eq!(arrow_schema(file, Some(&some)), refused, "{name}");
            assert_eq!(
                arrow_read(file, Some(&some)),
                ipc::read_file_columns_here(file, Some(&some)),
                "{name}"
            );
        }
        assert!(read_whole >= 6, "{read_whole} files read whole");
        // A file that is no Arrow file, one of no bytes, and one cut short.
        for file in [&b"ARROW1"[..], b"", &arrow[0].1[..arrow[0].1.len() / 2]] {
            assert_eq!(
                arrow_read(file, None),
                ipc::read_file_columns_here(file, None)
            );
            assert_eq!(arrow_names(file), ipc::file_names_here(file));
            assert_eq!(arrow_schema(file, None), ipc::file_schema_here(file));
            assert!(arrow_read(file, None).is_err());
        }

        // The workbooks: every sheet of every one, with its facts, among them a workbook
        // whose rows are read by their place (open decision #471), and the refusals.
        let workbooks = reference_files("workbooks");
        let mut sheets_read = 0;
        let mut by_place = 0;
        for (name, file) in &workbooks {
            use crate::workbook::{Ask, Kind, Sheet, read_here};
            let kind = match name.rsplit('.').next() {
                Some("xlsx") => Kind::Xlsx,
                Some("xls") => Kind::Xls,
                Some("ods") => Kind::Ods,
                _ => continue,
            };
            let ask = |sheet: usize, header: bool| Ask {
                sheet: Some(Sheet::Number(sheet)),
                range: None,
                header,
                na: vec!["n/a".to_owned()],
            };
            let first = read_here(file, kind, &ask(1, true)).expect("a workbook of the tests");
            // One sheet past the last is refused in the same words.
            for sheet in 1..=first.facts.sheets.len() + 1 {
                for header in [true, false] {
                    let direct = read_here(file, kind, &ask(sheet, header));
                    let through = workbook_read(file, kind, &ask(sheet, header));
                    match (direct, through) {
                        (Ok(direct), Ok(through)) => {
                            assert_eq!(through.facts, direct.facts, "{name}, sheet {sheet}");
                            assert_eq!(through.table, direct.table, "{name}, sheet {sheet}");
                            sheets_read += 1;
                            by_place += usize::from(direct.facts.by_place.is_some());
                        }
                        (Err(direct), Err(through)) => {
                            assert_eq!(through, direct, "{name}, sheet {sheet}");
                            assert_eq!(sheet, first.facts.sheets.len() + 1, "{name}");
                        }
                        (direct, through) => panic!(
                            "{name}, sheet {sheet}: {:?} directly, {:?} through the readers' file",
                            direct.map(|read| read.facts),
                            through.map(|read| read.facts)
                        ),
                    }
                }
            }
        }
        assert!(sheets_read >= 40, "{sheets_read} sheets read");
        assert_eq!(
            by_place, 8,
            "the four sheets of `row_numbers.xlsx` read by place"
        );

        // A Parquet file written: the table goes to the readers' file, and the file's bytes
        // come back, those the writer gives directly. A panel is sorted there.
        let table = parquet::read_here(&parquet[0].1, None)
            .unwrap()
            .contents
            .table;
        for engine in [None, Some("0.11.0")] {
            let direct = crate::parquet_write::write_here(&table, engine).unwrap();
            assert_eq!(parquet_write(&table, engine), Ok(direct.clone()));
            assert_eq!(
                parquet::read_here(&direct, None).unwrap().contents.table,
                table
            );
        }

        // A reader stopped on what the file holds: the words of a stop caught in the engine.
        let file = &parquet[0].1;
        connect(Some(stops));
        let stopped = ReadError::Damaged(STOPPED.to_owned());
        assert_eq!(parquet_read(file, None), Err(stopped.clone()));
        assert_eq!(parquet_names(file), Err(stopped));
        let stopped_batch = IpcError::Malformed(STOPPED_BATCH.to_owned());
        assert_eq!(arrow_read(file, None), Err(stopped_batch.clone()));
        assert_eq!(arrow_names(file), Err(stopped_batch.clone()));
        assert_eq!(arrow_schema(file, None), Err(stopped_batch));
        // The readers ended otherwise.
        connect(Some(ends));
        assert_eq!(
            parquet_read(file, None),
            Err(ReadError::Columns(IpcError::NoRoom))
        );
        assert_eq!(arrow_read(file, None), Err(IpcError::NoRoom));
        assert_eq!(arrow_names(file), Err(IpcError::NoRoom));
        assert_eq!(arrow_schema(file, None), Err(IpcError::NoRoom));
        assert_eq!(parquet_write(&table, None), Err(IpcError::NoRoom));
        // An answer that is none is a refusal, and never a table.
        connect(Some(garbles));
        assert_eq!(parquet_read(file, None), Err(unreadable("answer")));
        assert_eq!(parquet_facts(file), Err(unreadable("answer")));
        // No readers.
        connect(None);
        assert_eq!(
            parquet_read(file, None),
            Err(ReadError::Columns(IpcError::NoReaders))
        );
        assert_eq!(arrow_read(file, None), Err(IpcError::NoReaders));
        assert_eq!(arrow_names(file), Err(IpcError::NoReaders));
        assert_eq!(arrow_schema(file, None), Err(IpcError::NoReaders));
        assert_eq!(parquet_write(&table, None), Err(IpcError::NoReaders));
        assert_eq!(waiting(), cfg!(feature = "readers-apart"));
    }

    #[test]
    fn a_question_that_is_none_of_this_build_is_refused() {
        for question in [&[][..], &[99, 0], &[PARQUET_READ], &[PARQUET_READ, 7]] {
            let reply = answer(question, b"PAR1");
            let mut input = In(&reply);
            assert_eq!(input.byte(), Some(REFUSED));
            assert_eq!(take_error(&mut input), Some(unreadable("question")));
        }
    }
}
