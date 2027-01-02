//! The readers of `import` behind one interface (Language Reference, section 6.1, "Readers").
//!
//! `import` reads many formats and looks the same for each. What differs is a reader, and
//! every reader answers the same four questions:
//!
//! - `sniff`: is this file mine, by its extension and its first bytes?
//! - `schema`: which columns does it hold, of which types, without reading the data? This is
//!   what `zeff check` asks, and caches.
//! - `read`: the file as a table, with what the reader has to say about it.
//! - `options`: which options of `import` are mine, each with its type? The signature of
//!   `import`, and so its help page and Zemp's import pane, are put together from these.
//!
//! The formats of section 6.1 are one table here, [`FORMATS`], each with the release that
//! reads it, so that a file of a format that has no reader yet is answered by name. What a
//! file is, by its first bytes, is one function, [`kind_of_bytes`], so that a workbook named
//! `wages.csv` is called a workbook and not a file that "is not valid UTF-8" (open decision
//! #326, item 3).
//!
//! Choosing a reader, [`choose`]: `format:` when it is given; or else the extension; or else,
//! for an extension that says nothing, the first bytes, and delimited text when they say
//! nothing either, as before this interface. A file whose first bytes are of another kind
//! than the one chosen is refused (Z0612) and never guessed at.

use crate::csv::{CsvError, CsvOptions, csv_schema, read_csv};
use zeff_columns::{ColumnType, Table};
use zeff_diagnostics::{Diagnostic, Span, did_you_mean};
use zeff_registry::ParamSpec;

/// A format of section 6.1.
#[derive(Debug, PartialEq, Eq)]
pub struct Format {
    /// The name `format:` takes first: the format's usual extension.
    pub name: &'static str,
    /// The format as a message names its files: `Excel` in "`import` reads Excel files".
    pub label: &'static str,
    /// A file of the format, with its article: `an Excel workbook`.
    pub what: &'static str,
    /// The extensions that choose it, in lowercase and without the dot. Each is also a name
    /// `format:` takes.
    pub extensions: &'static [&'static str],
    /// Further names `format:` takes: `excel`, `stata`.
    pub words: &'static [&'static str],
    /// The release that reads it: `0.11.0`, `1.1`, or `after 1.1`.
    pub release: &'static str,
}

/// Delimited text, the format an extension that says nothing is read as.
pub const DELIMITED: &str = "csv";

/// The formats of the table of section 6.1, in its order.
pub const FORMATS: &[Format] = &[
    Format {
        name: DELIMITED,
        label: "delimited text",
        what: "delimited text",
        extensions: &["csv", "tsv", "txt", "dat"],
        words: &[],
        release: "0.1.0",
    },
    Format {
        name: "fwf",
        label: "fixed-width text",
        what: "fixed-width text",
        extensions: &["fwf"],
        words: &[],
        release: "0.11.0",
    },
    Format {
        name: "xlsx",
        label: "Excel",
        what: "an Excel workbook",
        extensions: &["xlsx", "xlsm", "xls"],
        words: &["excel"],
        release: "0.11.0",
    },
    Format {
        name: "ods",
        label: "OpenDocument",
        what: "an OpenDocument spreadsheet",
        extensions: &["ods"],
        words: &[],
        release: "0.11.0",
    },
    Format {
        name: "parquet",
        label: "Parquet",
        what: "a Parquet file",
        extensions: &["parquet"],
        words: &[],
        release: "0.11.0",
    },
    Format {
        name: "arrow",
        label: "Arrow",
        what: "an Arrow file",
        extensions: &["arrow", "feather"],
        words: &[],
        release: "0.11.0",
    },
    Format {
        name: "dta",
        label: "Stata",
        what: "a Stata file",
        extensions: &["dta"],
        words: &["stata"],
        release: "0.11.0",
    },
    Format {
        name: "json",
        label: "JSON",
        what: "a JSON file",
        extensions: &["json", "jsonl", "ndjson"],
        words: &[],
        release: "0.11.0",
    },
    Format {
        name: "sav",
        label: "SPSS",
        what: "an SPSS file",
        extensions: &["sav", "zsav", "por"],
        words: &["spss"],
        release: "0.12.0",
    },
    Format {
        name: "sas7bdat",
        label: "SAS",
        what: "a SAS file",
        extensions: &["sas7bdat", "xpt"],
        words: &["sas"],
        release: "0.12.0",
    },
    Format {
        name: "rds",
        label: "R data",
        what: "an R data file",
        extensions: &["rds", "rdata", "rda"],
        words: &[],
        release: "after 1.0",
    },
    Format {
        name: "html",
        label: "HTML",
        what: "an HTML page",
        extensions: &["html", "htm"],
        words: &[],
        release: "none",
    },
    Format {
        name: "sqlite",
        label: "SQLite",
        what: "an SQLite database",
        extensions: &["sqlite"],
        words: &[],
        release: "2.1",
    },
    Format {
        name: "duckdb",
        label: "DuckDB",
        what: "a DuckDB database",
        extensions: &["duckdb"],
        words: &[],
        release: "2.1",
    },
];

/// The format called `name`, by its first name.
pub fn format(name: &str) -> Option<&'static Format> {
    FORMATS.iter().find(|f| f.name == name)
}

/// The format a word of `format:` names: an extension of the table or one of its other names,
/// in any case, with or without a dot before it.
pub fn format_named(word: &str) -> Option<&'static Format> {
    let word = word.trim().trim_start_matches('.').to_lowercase();
    FORMATS
        .iter()
        .find(|f| f.extensions.contains(&word.as_str()) || f.words.contains(&word.as_str()))
}

/// The extension of a path as written: what follows the last dot of its last part, in
/// lowercase. A name that begins with its only dot (`.csv`) has none.
pub fn extension_of(path: &str) -> Option<String> {
    let name = path.rsplit(['/', ':']).next().unwrap_or(path);
    match name.rsplit_once('.') {
        Some((before, extension)) if !before.is_empty() && !extension.is_empty() => {
            Some(extension.to_lowercase())
        }
        _ => None,
    }
}

/// What a file is, by its first bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A file of a format of section 6.1.
    Format(&'static Format),
    /// A file that holds no table `import` reads: what it is, with its article, what to do
    /// about it, whether it is a packed file, which may hold a data file, and whether it is
    /// a file of data of a kind that `import` does not read (open decision #464).
    Other {
        what: &'static str,
        advice: &'static str,
        packed: bool,
        data: bool,
    },
}

impl Kind {
    /// The file with its article: `an Excel workbook`, `a PDF document`.
    pub fn what(&self) -> &'static str {
        match self {
            Kind::Format(format) => format.what,
            Kind::Other { what, .. } => what,
        }
    }
}

const UNPACK: &str = "unpack it and import the file inside";
const NO_TABLE: &str =
    "`import` reads tables of data. Export the table as CSV from the program that made the file";
/// The advice for files of data that `import` does not read (open decision #464).
const GRIDDED: &str = "`import` does not read gridded data in this release. Write the values wanted as a CSV table with a program that reads the file";
const DBASE: &str =
    "`import` does not read dBase tables. A spreadsheet program opens one and saves it as CSV";
const SHAPEFILE: &str = "`import` reads shapefiles from release 2.4. The table of its attributes is the `.dbf` file beside it, which a spreadsheet program opens and saves as CSV";
const PROGRAM: &str = "a program holds no table of data. Check the path";
const EXCEL_2003_XML: &str = "`import` does not read the XML spreadsheets of Excel 2003, whatever the file is called. Open it in Excel, or in another spreadsheet program, and save it as `.xlsx`";

/// The bytes at the start of a file that are looked at to tell text from a file of another
/// kind (open decision #464).
pub const TEXT_BLOCK: usize = 64 * 1024;

/// A byte that no text holds, met in the first block of a file: the byte, and its place in
/// the file counted from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotText {
    pub byte: u8,
    pub at: usize,
}

/// The first byte of the first block of a file that no text holds: a NUL byte, or a control
/// character other than tab, line feed, carriage return and form feed. `None` for a file
/// that may be text. A file that begins with the byte-order mark of UTF-16 is text in which
/// every other byte may be nothing, and is not judged. A text file of DOS ends with Ctrl-Z,
/// and the Ctrl-Z characters that end the file are the reader's to pass over (open decision
/// #492).
pub fn not_text(bytes: &[u8]) -> Option<NotText> {
    if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        return None;
    }
    let block = &bytes[..bytes.len().min(TEXT_BLOCK)];
    let at = block
        .iter()
        .position(|&byte| byte < 0x20 && !matches!(byte, b'\t' | b'\n' | b'\r' | 0x0C))?;
    if bytes[at..].iter().all(|&byte| byte == 0x1A) {
        return None;
    }
    Some(NotText {
        byte: block[at],
        at: at + 1,
    })
}

/// Whether a file begins as a dBase table does: the number of the version, the day it was
/// last changed (the year from 1900, the month and the day), the count of its records, the
/// lengths of its header and of one record, and two bytes kept for later that are nothing,
/// which no text holds. In the versions whose header ends where the fields do, the header
/// is 32 bytes, 32 for each field and a closing byte.
fn begins_dbase(bytes: &[u8]) -> bool {
    if bytes.len() < 32 {
        return false;
    }
    let plain = matches!(bytes[0], 0x03 | 0x83 | 0x8B | 0xCB | 0xF5 | 0xFB);
    let other = matches!(
        bytes[0],
        0x04 | 0x05 | 0x30 | 0x31 | 0x32 | 0x43 | 0x63 | 0x8C
    );
    let header = usize::from(u16::from_le_bytes([bytes[8], bytes[9]]));
    let record = usize::from(u16::from_le_bytes([bytes[10], bytes[11]]));
    (plain || other)
        && (1..=12).contains(&bytes[2])
        && (1..=31).contains(&bytes[3])
        && header >= 65
        && record >= 2
        && bytes[12] == 0
        && bytes[13] == 0
        && (!plain || (header % 32 == 1 && bytes.get(header - 1).is_none_or(|&end| end == 0x0D)))
}

/// Whether a file begins as a program does: a Windows program (`MZ`, and `PE` where its
/// header says the newer header stands), a program of Linux (ELF), or one of macOS (Mach-O,
/// of either order of bytes, or several in one file).
fn begins_program(bytes: &[u8]) -> bool {
    let windows = bytes.len() >= 64 && bytes.starts_with(b"MZ") && {
        let at = u32::from_le_bytes([bytes[60], bytes[61], bytes[62], bytes[63]]) as usize;
        bytes.get(at..at.saturating_add(4)) == Some(b"PE\0\0".as_slice())
    };
    let marks: [&[u8]; 6] = [
        b"\x7FELF",
        b"\xCF\xFA\xED\xFE",
        b"\xCE\xFA\xED\xFE",
        b"\xFE\xED\xFA\xCF",
        b"\xFE\xED\xFA\xCE",
        b"\xCA\xFE\xBA\xBE",
    ];
    windows || marks.iter().any(|mark| bytes.starts_with(mark))
}

/// Whether the names of the files in a zip archive hold `needle`. The names stand in each
/// file's own header, the first of them at the start of the archive, and in the directory at
/// its end, so only the two ends are read, whatever the size of the archive.
pub(crate) fn holds(bytes: &[u8], needle: &[u8]) -> bool {
    const START: usize = 4 * 1024;
    const END: usize = 128 * 1024;
    let found = |part: &[u8]| part.windows(needle.len()).any(|window| window == needle);
    if bytes.len() <= START + END {
        return found(bytes);
    }
    found(&bytes[..START]) || found(&bytes[bytes.len() - END..])
}

/// What the first bytes of a file say it is, or `None` where they say nothing, as those of a
/// text file do. Only marks that no text file can begin with are read, so that no CSV file is
/// taken for something else. A file whose first column is called `PAR1` begins as a Parquet
/// file does, and so a Parquet file is known by the same mark at its end too. The mark of an
/// uncompressed R file is the one letter `X`, and is not read at all.
pub fn kind_of_bytes(bytes: &[u8]) -> Option<Kind> {
    let of = |name: &str| format(name).map(Kind::Format);
    let other = |what, advice| {
        Some(Kind::Other {
            what,
            advice,
            packed: advice == UNPACK,
            data: matches!(advice, GRIDDED | DBASE | SHAPEFILE | EXCEL_2003_XML),
        })
    };
    if bytes.starts_with(b"PK\x03\x04") {
        // A zip archive: a workbook, a spreadsheet or a document is one, named by what it
        // holds. The names of its files are in the directory at its end and in each file's
        // own header.
        return if holds(bytes, b"xl/workbook") || holds(bytes, b"xl/worksheets") {
            of("xlsx")
        } else if holds(bytes, b"application/vnd.oasis.opendocument.spreadsheet") {
            of("ods")
        } else if holds(bytes, b"word/document") {
            other("a Word document", NO_TABLE)
        } else if holds(bytes, b"ppt/presentation") {
            other("a PowerPoint presentation", NO_TABLE)
        } else {
            other("a zip archive", UNPACK)
        };
    }
    if bytes.starts_with(b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1") {
        // The container of the Office programs before 2007: an `.xls` workbook, most often.
        return of("xlsx");
    }
    // A mark that is also text is taken only with what follows it in every file of the
    // format. A Parquet file and a Feather file of the first kind end as they begin, with the
    // mark, and before it the length of the description of the file as four bytes. That
    // length is less than the file's, and one of its bytes is one no text holds.
    let both_ends = |mark: &[u8]| {
        let n = bytes.len();
        n >= 12
            && bytes.starts_with(mark)
            && bytes.ends_with(mark)
            && bytes[n - 8..n - 4].iter().any(|&b| b < 0x09)
            && u32::from_le_bytes([bytes[n - 8], bytes[n - 7], bytes[n - 6], bytes[n - 5]]) as usize
                <= n - 12
    };
    if both_ends(b"PAR1") || both_ends(b"PARE") {
        return of("parquet");
    }
    // An Arrow file, a Feather file of the first kind, and an Arrow stream kept in a file,
    // which begins with four bytes that no text in UTF-8, and no byte-order mark, holds.
    if bytes.starts_with(b"ARROW1\0\0")
        || both_ends(b"FEA1")
        || bytes.starts_with(&[0xFF, 0xFF, 0xFF, 0xFF])
    {
        return of("arrow");
    }
    // A Stata file: the mark of the layout of named sections, or the first bytes of the layout
    // of fixed fields, which are the version, the order of the bytes and a 1.
    if zeff_columns::dta_read::begins_tagged(bytes) || zeff_columns::dta_read::begins_fixed(bytes) {
        return of("dta");
    }
    // An SPSS system file: the mark of its header, `$FL2`, or `$FL3` for one packed by zlib,
    // and the first of the words that follow in every file.
    if zeff_columns::sav_read::begins(bytes) && bytes[4..].starts_with(b"@(#)") {
        return of("sav");
    }
    // An SPSS portable file is text, and its mark, `SPSSPORT`, stands after the 456
    // characters that begin it, of which the last 256 are the table of its characters.
    if zeff_columns::por_read::begins(bytes) {
        return of("sav");
    }
    // A SAS data file: the first sixteen of the 32 bytes every one begins with, so that a
    // file damaged in the rest of them is still called a SAS file, and refused as one.
    if bytes.len() >= 32
        && bytes[..12].iter().all(|&b| b == 0)
        && bytes[12..16] == [0xC2, 0xEA, 0x81, 0x60]
    {
        return of("sas7bdat");
    }
    // A SAS transport file is text in records of 80 characters, and the first of them is
    // the record that heads a library, which no table of text begins with.
    if zeff_columns::xpt_read::begins(bytes) {
        return of("sas7bdat");
    }
    if bytes.starts_with(b"RDX2\nX\n") || bytes.starts_with(b"RDX3\nX\n") {
        return of("rds");
    }
    if bytes.starts_with(b"SQLite format 3\0") {
        return of("sqlite");
    }
    // A DuckDB file: a checksum of eight bytes, the mark, and the number of its storage
    // version as eight bytes, of which the upper six are nothing.
    if bytes.len() >= 20 && &bytes[8..12] == b"DUCK" && bytes[14..20].iter().all(|&b| b == 0) {
        return of("duckdb");
    }
    // A bzip2 file: the mark, the size of its blocks as a digit, and the mark of a block.
    if bytes.len() >= 10
        && bytes.starts_with(b"BZh")
        && (b'1'..=b'9').contains(&bytes[3])
        && bytes[4..10] == [0x31, 0x41, 0x59, 0x26, 0x53, 0x59]
    {
        return other("a bzip2-compressed file", UNPACK);
    }
    // A tar archive: the mark of the POSIX layout, after the name, mode, owners, size, time,
    // checksum and kind of its first file, and the name of the file it links to.
    if bytes.len() >= 262 && &bytes[257..262] == b"ustar" {
        return other("a tar archive", UNPACK);
    }
    // A shapefile, or the index beside it: the number 9994 with its high byte first, five
    // numbers that are nothing, the length of the file, and the version, 1000, low byte first.
    if bytes.len() >= 32
        && bytes.starts_with(&[0, 0, 0x27, 0x0A])
        && bytes[4..24].iter().all(|&b| b == 0)
        && bytes[28..32] == [0xE8, 0x03, 0, 0]
    {
        return other("a shapefile", SHAPEFILE);
    }
    if begins_dbase(bytes) {
        return other("a dBase table", DBASE);
    }
    // A netCDF file of the classic kind: the mark and the number of its layout, 1, 2 or 5.
    // One of the fourth version is an HDF5 file, and is named as that.
    if bytes.len() >= 4 && bytes.starts_with(b"CDF") && matches!(bytes[3], 1 | 2 | 5) {
        return other("a netCDF file", GRIDDED);
    }
    if begins_program(bytes) {
        return other("a program", PROGRAM);
    }
    if begins_excel_2003_xml(bytes) {
        return other("an Excel 2003 XML spreadsheet", EXCEL_2003_XML);
    }
    let marks: [(&[u8], &str, &str); 11] = [
        (b"\x1F\x8B", "a gzip-compressed file", UNPACK),
        (b"\xFD7zXZ\0", "an xz-compressed file", UNPACK),
        (b"\x28\xB5\x2F\xFD", "a zstd-compressed file", UNPACK),
        (b"7z\xBC\xAF\x27\x1C", "a 7-Zip archive", UNPACK),
        (b"Rar!\x1A\x07", "a RAR archive", UNPACK),
        (b"%PDF-", "a PDF document", NO_TABLE),
        (b"\xFF\xD8\xFF", "a JPEG image", NO_TABLE),
        (b"\x89PNG\r\n\x1A\n", "a PNG image", NO_TABLE),
        (b"GIF87a", "a GIF image", NO_TABLE),
        (b"GIF89a", "a GIF image", NO_TABLE),
        (b"\x89HDF\r\n\x1A\n", "an HDF5 file", GRIDDED),
    ];
    marks
        .iter()
        .find(|(mark, _, _)| bytes.starts_with(mark))
        .and_then(|(_, what, advice)| other(what, advice))
}

/// A reader's answer to "is this file yours?".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sniff {
    /// Its extension is this reader's and its first bytes agree, or say nothing.
    Yes,
    /// Its first bytes are another kind's.
    No,
    /// Its extension is no reader's and its bytes say nothing: text of some kind.
    Maybe,
}

/// One option of a reader: a parameter of `import`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OptionSpec {
    pub name: &'static str,
    /// The type as the language writes it.
    pub ty: &'static str,
    /// The default as the language writes it, where there is one.
    pub default: Option<&'static str>,
}

impl OptionSpec {
    pub(crate) const fn new(name: &'static str, ty: &'static str) -> OptionSpec {
        OptionSpec {
            name,
            ty,
            default: None,
        }
    }

    pub(crate) const fn with_default(
        name: &'static str,
        ty: &'static str,
        default: &'static str,
    ) -> Self {
        OptionSpec {
            name,
            ty,
            default: Some(default),
        }
    }

    fn param(&self) -> ParamSpec {
        match self.default {
            Some(default) => ParamSpec::option_with_default(self.name, self.ty, default),
            None => ParamSpec::option(self.name, self.ty),
        }
    }
}

/// The cleaning options every reader applies (section 6.1): the last parameters of `import`.
pub const SHARED_OPTIONS: &[OptionSpec] = &[
    OptionSpec::with_default("encoding", "Str", "\"utf-8\""),
    OptionSpec::new("na_values", "List"),
    OptionSpec::new("types", "Record"),
    OptionSpec::with_default("names", "keep | snake | List<Str>", "keep"),
    OptionSpec::new("thousands", "Str"),
];

/// The options of `import` as a call gives them: those of the delimited reader and the
/// cleaning options every reader shares. Each reader that arrives adds its own part.
#[derive(Debug, Clone, Default)]
pub struct ReadOptions {
    pub text: CsvOptions,
    /// The columns `columns:` asks for, where a call has it.
    pub columns: Option<Asked>,
    /// The options of the readers of workbooks.
    pub workbook: WorkbookOptions,
    /// The options of the reader of JSON files.
    pub json: JsonOptions,
    /// The options of the reader of fixed-width text.
    pub fixed: FixedOptions,
    /// The option of the reader of SAS files.
    pub sas: SasOptions,
    /// The most bytes a file's packed rows may unpack to in this run, where the run has a
    /// memory budget (open decision #415): what a packed file may unpack to.
    pub unpack_limit: Option<u64>,
}

/// The options of the reader of SAS files: `catalog:`, the catalogue of formats a file is
/// read with (release 0.12.0, step 9d), and `table:`, the table of a transport file to
/// read, by its name, with the place of the option in the call (step 9e).
#[derive(Debug, Clone, Default)]
pub struct SasOptions {
    pub catalog: Option<CatalogFile>,
    pub table: Option<String>,
    pub table_span: Option<Span>,
}

/// The file `catalog:` names: its path as the call writes it, its bytes, and the place of
/// the option in the call.
#[derive(Debug, Clone)]
pub struct CatalogFile {
    pub path: String,
    pub bytes: Vec<u8>,
    pub span: Span,
}

/// Where the fields of a fixed-width file stand, and their names: `widths:`, a negative width
/// passing over characters; or `positions:`, the first and last character of each field,
/// counted from 1; and `names:` given as a list.
#[derive(Debug, Clone, Default)]
pub struct FixedOptions {
    pub widths: Option<Vec<i64>>,
    pub positions: Option<Vec<(usize, usize)>>,
    pub names: Option<Vec<String>>,
    pub names_span: Option<Span>,
}

/// `records:`, the path to the array of records in a JSON file, and its place in the call;
/// and what the name of the file says of it.
#[derive(Debug, Clone, Default)]
pub struct JsonOptions {
    pub records: Option<String>,
    pub records_span: Option<Span>,
    /// Whether the file is named as JSON Lines: by its extension, `.jsonl` or `.ndjson`, or
    /// by either word in `format:` ([`Chosen::settle`]). One object in a file so named is
    /// its one record (open decision #450).
    pub lines: bool,
}

/// `sheet:` and `range:`, and the places in the call of the options a workbook's messages
/// point at.
#[derive(Debug, Clone, Default)]
pub struct WorkbookOptions {
    pub sheet: Option<zeff_columns::workbook::Sheet>,
    pub range: Option<String>,
    pub sheet_span: Option<Span>,
    pub range_span: Option<Span>,
    pub types_span: Option<Span>,
}

/// The columns `columns:` asks for, as the file names them and in the order asked, and the
/// place of the option in the call.
#[derive(Debug, Clone)]
pub struct Asked {
    pub names: Vec<String>,
    pub span: Span,
}

/// Where a file is read from, for the messages about it: its path as the script writes it,
/// the place of the call and the script.
#[derive(Debug, Clone, Copy)]
pub struct Place<'a> {
    pub path: &'a str,
    pub span: Span,
    pub file: &'a str,
}

/// The columns of a file, without its data.
#[derive(Debug, Clone)]
pub struct FileSchema {
    pub columns: Vec<(String, ColumnType)>,
    /// What the reader has to say, without a position.
    pub messages: Vec<Diagnostic>,
}

/// A file read.
#[derive(Debug, Clone)]
pub struct FileRead {
    pub table: Table,
    /// The one note every import prints: what was read and what the format carries.
    pub note: String,
    /// Further notes and warnings, without a position.
    pub messages: Vec<Diagnostic>,
    /// The engine the file names as its writer, which an Arrow or a Parquet file that `save`
    /// wrote does. The bytes of such a file change with the engine that writes them, and so
    /// does their hash (open decision #475).
    pub engine: Option<String>,
}

/// A reader of one format (section 6.1, "Readers"). It is given the file's bytes and never
/// opens a file itself, which is also how a reader of a third-party package will be given
/// them. A refusal is the message to print, boxed because a message is large beside
/// what a reader returns when all is well.
pub trait Reader: Sync {
    /// The format read, by its name in [`FORMATS`].
    fn format(&self) -> &'static Format;

    /// Whether a file with this extension, in lowercase and without its dot, and these bytes
    /// is this reader's.
    fn sniff(&self, extension: Option<&str>, bytes: &[u8]) -> Sniff;

    /// The reader's own options, each a parameter of `import`, in the order of its usage line.
    fn options(&self) -> &'static [OptionSpec];

    /// The cleaning options of [`SHARED_OPTIONS`] that the reader applies, by name: all of
    /// them, unless the reader says otherwise. An option a call writes that the reader chosen
    /// neither has nor applies is refused, and never passed over in silence.
    fn cleaning(&self) -> &'static [&'static str] {
        &["encoding", "na_values", "types", "names", "thousands"]
    }

    /// Whether the reader's work is in the readers' file of the browser's build, and not in
    /// the engine's own file there (Engine and Project Specification, section 2.1). A host
    /// that is given such a file to keep fetches the readers' file before a script asks.
    fn apart(&self) -> bool {
        false
    }

    /// The file's columns, with their types, without reading its data.
    fn schema(
        &self,
        bytes: &[u8],
        options: &ReadOptions,
        place: &Place<'_>,
    ) -> Result<FileSchema, Box<Diagnostic>>;

    /// The file as a table. A reader of a format that stores columns apart reads only those
    /// asked for, from the release that brings `columns:`.
    fn read(
        &self,
        bytes: &[u8],
        options: &ReadOptions,
        place: &Place<'_>,
    ) -> Result<FileRead, Box<Diagnostic>>;
}

/// The reader of delimited text: CSV, TSV and text files (section 3.8, "CSV reading").
pub struct Delimited;

/// A refusal of delimited text as a message. A list of names of the wrong length is shown
/// at `names:`, where the call writes it, and every other at the call.
pub(crate) fn text_refusal(
    error: &CsvError,
    bytes: &[u8],
    options: &ReadOptions,
    place: &Place<'_>,
) -> Diagnostic {
    let span = match (error, options.fixed.names_span) {
        (CsvError::NamesCount { .. }, Some(span)) => span,
        _ => place.span,
    };
    let said = error.diagnostic(place.path, span, place.file);
    // The advice to name an encoding is for a file that may be text. One that holds a byte
    // no text holds, read as text because `format:` says so, is told that instead (open
    // decision #464): named an encoding, it would be read as a table of junk.
    match (error, not_text(bytes)) {
        (CsvError::NotUtf8 { .. }, Some(found)) => {
            Diagnostic::error("Z0608", said.message.clone())
                .in_file(place.file)
                .primary(span, "the file is not text")
                .help(format!(
                    "byte {} of the file is {}, which text does not hold: it is a file of another kind, and naming an encoding does not read it",
                    zeff_diagnostics::count(found.at as u64),
                    byte_named(found.byte)
                ))
        }
        // A file that begins with the byte-order mark of UTF-16 is told its encoding: read
        // as Windows-1252, as the usual advice proposes, it would be a table of junk.
        (CsvError::NotUtf8 { .. }, None) => {
            let sixteen = if bytes.starts_with(&[0xFF, 0xFE]) {
                "utf-16le"
            } else if bytes.starts_with(&[0xFE, 0xFF]) {
                "utf-16be"
            } else {
                return said;
            };
            Diagnostic::error("Z0608", said.message.clone())
                .in_file(place.file)
                .primary(span, "the file must be UTF-8, or name its encoding")
                .help(format!(
                    "the file begins with the byte-order mark of UTF-16: read it with `encoding: \"{sixteen}\"`, or save it as UTF-8 from the program that made it"
                ))
        }
        _ => said,
    }
}

impl Reader for Delimited {
    fn format(&self) -> &'static Format {
        &FORMATS[0]
    }

    fn sniff(&self, extension: Option<&str>, bytes: &[u8]) -> Sniff {
        if kind_of_bytes(bytes).is_some() {
            Sniff::No
        } else if extension.is_some_and(|e| self.format().extensions.contains(&e)) {
            Sniff::Yes
        } else {
            Sniff::Maybe
        }
    }

    fn options(&self) -> &'static [OptionSpec] {
        const OWN: &[OptionSpec] = &[
            OptionSpec::new("delim", "Str"),
            OptionSpec::new("quote", "Str"),
            OptionSpec::new("decimal", "Str"),
            OptionSpec::with_default("header", "Bool", "true"),
            OptionSpec::with_default("skip", "Int", "0"),
        ];
        OWN
    }

    fn schema(
        &self,
        bytes: &[u8],
        options: &ReadOptions,
        place: &Place<'_>,
    ) -> Result<FileSchema, Box<Diagnostic>> {
        let (schema, messages) = csv_schema(bytes, &options.text)
            .map_err(|e| Box::new(text_refusal(&e, bytes, options, place)))?;
        Ok(FileSchema {
            columns: schema.names.into_iter().zip(schema.types).collect(),
            messages,
        })
    }

    fn read(
        &self,
        bytes: &[u8],
        options: &ReadOptions,
        place: &Place<'_>,
    ) -> Result<FileRead, Box<Diagnostic>> {
        let read = read_csv(bytes, &options.text)
            .map_err(|e| Box::new(text_refusal(&e, bytes, options, place)))?;
        let mut messages = read.messages;
        messages.extend(read_all_the_same(bytes, options));
        Ok(FileRead {
            note: crate::import::format_note(
                place.path,
                read.table.rows(),
                read.table.n_cols(),
                read.delim,
            ),
            table: read.table,
            messages,
            engine: None,
        })
    }
}

/// The readers of this release, in the order of the table of section 6.1.
pub fn readers() -> &'static [&'static dyn Reader] {
    &[
        &Delimited,
        &crate::fixed::FixedWidth,
        &crate::workbook::ExcelFile,
        &crate::workbook::OdsFile,
        &crate::parquet::ParquetFile,
        &crate::arrow::ArrowFile,
        &crate::stata_read::StataFile,
        &crate::json::JsonFile,
        &crate::spss_read::SpssFile,
        &crate::sas_read::SasFile,
    ]
}

/// The option of `import` called `name`, written by a call that the reader chosen does not
/// take: the labels of the formats whose readers have it as their own, or none where it is a
/// cleaning option the reader does not apply. `None` where the reader takes the option.
pub fn not_taken(reader: &dyn Reader, name: &str) -> Option<Vec<&'static str>> {
    if reader.options().iter().any(|o| o.name == name) || reader.cleaning().contains(&name) {
        return None;
    }
    Some(
        readers()
            .iter()
            .filter(|r| r.options().iter().any(|o| o.name == name))
            .map(|r| r.format().label)
            .collect(),
    )
}

/// The reader of a format, where this release has one.
pub fn reader_of(format: &Format) -> Option<&'static dyn Reader> {
    readers().iter().copied().find(|r| r.format() == format)
}

/// The parameters of `import`: the path, `format:`, each reader's own options in the order of
/// the readers, and the cleaning options every reader shares. An option two readers take is
/// one parameter.
pub fn import_params() -> Vec<ParamSpec> {
    let mut params = vec![
        // One file, a pattern, or a list of paths (open decision #421).
        ParamSpec::required("path", "Str | List<Str> | Column<Str>"),
        ParamSpec::option("format", "Str"),
        // The file of a zip archive to read, for every reader (#117, #415).
        ParamSpec::option("file", "Str"),
    ];
    let own = readers().iter().flat_map(|r| r.options().iter());
    for option in own.chain(SHARED_OPTIONS) {
        if params.iter().all(|p| p.name != option.name) {
            params.push(option.param());
        }
    }
    // The most files one call reads, where the path names several (open decision #421).
    params.push(ParamSpec::option("max_files", "Int"));
    params
}

/// The position of a parameter of `import` among its arguments.
pub fn position(name: &str) -> usize {
    import_params()
        .iter()
        .position(|p| p.name == name)
        .unwrap_or(usize::MAX)
}

/// A reader chosen for a file.
pub struct Chosen {
    pub reader: &'static dyn Reader,
    /// The name of `format:` that chose it, in lowercase, where one was given.
    pub named: Option<String>,
    /// The extension of the name the reader was chosen by, in lowercase, where it has one:
    /// for a packed file, that of the file inside.
    pub extension: Option<String>,
}

impl Chosen {
    /// What the names say beyond the reader. `format: "tsv"` reads tabs, unless `delim:` says
    /// otherwise. An extension says no such thing, and the delimiter of a file called `.tsv`
    /// is detected as that of any other. `jsonl` and `ndjson` name a file of JSON Lines, as
    /// the extension or in `format:`, either of them (open decision #450): a file of one
    /// object is one record under those names, and under no other.
    pub fn settle(&self, options: &mut ReadOptions) {
        if self.named.as_deref() == Some("tsv") && options.text.delim.is_none() {
            options.text.delim = Some(b'\t');
        }
        let lines = |name: &Option<String>| matches!(name.as_deref(), Some("jsonl" | "ndjson"));
        if lines(&self.named) || lines(&self.extension) {
            options.json.lines = true;
        }
    }
}

/// Why no reader reads a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// `format:` holds a word that is no format's (Z0401).
    UnknownFormat { given: String },
    /// The format, by `format:` or the extension, has no reader in this release (Z0612).
    NotYet { format: &'static Format },
    /// The first bytes are of another kind than the one chosen (Z0612). `chosen` is the
    /// format that `format:` or the extension names, or delimited text where neither does.
    IsAnother {
        found: Kind,
        chosen: &'static Format,
    },
    /// The file is to be read as text, and its first block holds a byte that no text holds
    /// (Z0612; open decision #464). Its first bytes are of no kind the reader knows.
    NotText { found: NotText },
}

/// Choose the reader of a file: `format:` when it is given, or else the extension, or else,
/// where the extension is no format's, the first bytes, and delimited text when they say
/// nothing. A file whose first bytes are of another kind than the one chosen is refused.
pub fn choose(path: &str, given: Option<&str>, bytes: &[u8]) -> Result<Chosen, Refused> {
    let kind = kind_of_bytes(bytes);
    let named = match given {
        Some(word) => Some(format_named(word).ok_or_else(|| Refused::UnknownFormat {
            given: word.to_string(),
        })?),
        None => extension_of(path).and_then(|e| format_named(&e)),
    };
    let chosen = match (named, kind) {
        (Some(format), _) => format,
        (None, Some(Kind::Format(format))) => format,
        (None, _) => &FORMATS[0],
    };
    // A workbook is a zip archive, and one cut short or damaged has lost the names that make
    // it known as one. Named a workbook, it goes to the reader, which says what is wrong with it.
    let damaged_workbook = matches!(
        kind,
        Some(Kind::Other {
            what: "a zip archive",
            ..
        })
    ) && matches!(chosen.name, "xlsx" | "ods");
    if let Some(found) = kind
        && found != Kind::Format(chosen)
        && !damaged_workbook
    {
        return Err(Refused::IsAnother { found, chosen });
    }
    let reader = reader_of(chosen).ok_or(Refused::NotYet { format: chosen })?;
    Ok(Chosen {
        reader,
        named: given.map(|word| word.trim().trim_start_matches('.').to_lowercase()),
        extension: extension_of(path),
    })
}

/// The refusal of a file that is to be read as text and is not text (open decision #464):
/// asked where no `format:` names the reader, so that `format: "csv"` reads a file of text
/// that holds such a byte, and not of a file in UTF-16, in which every other byte may be
/// nothing. The kinds the reader knows by their first bytes were refused before this is asked.
pub fn refuse_what_is_not_text(
    chosen: &Chosen,
    given: Option<&str>,
    encoding: Option<&'static encoding_rs::Encoding>,
    bytes: &[u8],
) -> Result<(), Refused> {
    let sixteen = encoding.is_some_and(|encoding| {
        encoding == encoding_rs::UTF_16LE || encoding == encoding_rs::UTF_16BE
    });
    if given.is_some() || sixteen || !matches!(chosen.reader.format().name, DELIMITED | "fwf") {
        return Ok(());
    }
    match not_text(bytes) {
        Some(found) => Err(Refused::NotText { found }),
        None => Ok(()),
    }
}

/// How much of a file is read for the lines that begin an XML spreadsheet of Excel 2003.
const XML_HEAD: usize = 2048;

/// Whether a file begins as an XML spreadsheet of Excel 2003 does (SpreadsheetML, open
/// decision #471): the declaration of XML, and in the lines that follow it the instruction
/// that hands the file to Excel, `<?mso-application progid="Excel.Sheet"?>`, or the first
/// element, a `Workbook` of the spreadsheet's own namespace. Such a file is often named
/// `.xls`, and is text, which no reader of workbooks reads.
fn begins_excel_2003_xml(bytes: &[u8]) -> bool {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let head = &bytes[..bytes.len().min(XML_HEAD)];
    let holds = |mark: &[u8]| head.windows(mark.len()).any(|window| window == mark);
    head.trim_ascii_start().starts_with(b"<?xml")
        && ((holds(b"<?mso-application") && holds(b"Excel.Sheet"))
            || (holds(b"<Workbook") && holds(b"urn:schemas-microsoft-com:office:spreadsheet")))
}

/// Whether a format is a workbook's, whose sheets give their names in a first row as the
/// header of delimited text does, so that `names:` takes a list for it (open decision #491).
pub fn is_workbook(format: &Format) -> bool {
    matches!(format.name, "xlsx" | "ods")
}

/// The note of a file read as text that holds a byte no text holds (open decision #464):
/// such a file reaches a reader of text only where `format:` names it text. A file in
/// UTF-16 holds such bytes in its letters, and nothing is said of it.
pub(crate) fn read_all_the_same(bytes: &[u8], options: &ReadOptions) -> Option<Diagnostic> {
    let sixteen = options.text.encoding.is_some_and(|encoding| {
        encoding == encoding_rs::UTF_16LE || encoding == encoding_rs::UTF_16BE
    });
    let found = not_text(bytes).filter(|_| !sixteen)?;
    Some(Diagnostic::plain_note(format!(
        "byte {} of the file is {}, which text does not hold. The file is read as text because `format:` names it so",
        zeff_diagnostics::count(found.at as u64),
        byte_named(found.byte)
    )))
}

/// A byte that no text holds, as a message names it.
pub(crate) fn byte_named(byte: u8) -> String {
    match byte {
        0 => "a NUL byte".to_string(),
        byte => format!("the control character 0x{byte:02X}"),
    }
}

/// The formats this release reads, as a message lists them: `delimited text`, then the labels
/// of the others.
fn read_now() -> String {
    let labels: Vec<&str> = readers().iter().map(|r| r.format().label).collect();
    match labels.as_slice() {
        [one] => (*one).to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
        [] => String::new(),
    }
}

/// What `import` says of a format that a later release reads, or that none does (the
/// releases of open decisions #357, #358 and #370): `reads SPSS files from release 0.12.0`,
/// `reads R data files in a release after 1.0`, `reads no HTML files, and no release is
/// planned to read them`.
fn reads_later(format: &Format) -> String {
    let label = format.label;
    match format.release {
        NO_RELEASE => format!("reads no {label} files, and no release is planned to read them"),
        release => match release.strip_prefix("after ") {
            Some(release) => format!("reads {label} files in a release after {release}"),
            None => format!("reads {label} files from release {release}"),
        },
    }
}

/// The release of a format that no release is planned to read.
const NO_RELEASE: &str = "none";

impl Refused {
    /// The message, for the file `path` named at `path_span` and, where `format:` was
    /// written, the format named at `format_span`, in the script `file`.
    pub fn diagnostic(
        &self,
        path: &str,
        path_span: Span,
        format_span: Option<Span>,
        file: &str,
    ) -> Diagnostic {
        const AS_CSV: &str = "save it as CSV from the program that made it, and import that";
        let d = match self {
            Refused::UnknownFormat { given } => {
                let names: Vec<&str> = FORMATS
                    .iter()
                    .flat_map(|f| f.extensions.iter().chain(f.words).copied())
                    .collect();
                let d = Diagnostic::error(
                    "Z0401",
                    format!("`format: \"{given}\"` is not a format `import` knows"),
                )
                .primary(format_span.unwrap_or(path_span), "not a format");
                match did_you_mean(&given.to_lowercase(), names.iter().copied()) {
                    Some(near) => d.help(format!("did you mean `format: \"{near}\"`?")),
                    None => d.help(
                        "write the format as the extension its files usually have, as in `format: \"csv\"` or `format: \"tsv\"`",
                    ),
                }
            }
            Refused::NotYet { format } => Diagnostic::error(
                "Z0612",
                format!(
                    "`import` {}. This release reads {}",
                    reads_later(format),
                    read_now()
                ),
            )
            .primary(
                format_span.unwrap_or(path_span),
                if format.release == NO_RELEASE {
                    format!("{} is not read", format.label)
                } else {
                    format!("{} is not read yet", format.label)
                },
            )
            .help(AS_CSV),
            Refused::IsAnother { found, chosen } => {
                let title = match (found, chosen.name == DELIMITED) {
                    (
                        Kind::Other {
                            packed: true, what, ..
                        },
                        _,
                    ) => {
                        format!("`{path}` is {what}, which `import` does not unpack")
                    }
                    (
                        Kind::Other {
                            data: true, what, ..
                        },
                        _,
                    ) => {
                        format!("`{path}` is {what}, which `import` does not read")
                    }
                    (Kind::Other { what, .. }, true) => {
                        format!("`{path}` is {what}, not a data file")
                    }
                    (Kind::Format(_), true) => {
                        format!("`{path}` is {}, not delimited text", found.what())
                    }
                    (_, false) => format!("`{path}` is {}, not {}", found.what(), chosen.what),
                };
                let d = Diagnostic::error("Z0612", title)
                    .primary(path_span, "its first bytes say what it is");
                match found {
                    Kind::Format(format) if reader_of(format).is_some() => d.help(format!(
                        "read it with `format: \"{}\"`, or give the file the extension `.{}`",
                        format.name, format.name
                    )),
                    Kind::Format(format) => d.help(format!(
                        "`import` {}. Until then, {AS_CSV}",
                        reads_later(format)
                    )),
                    Kind::Other { advice, .. } => d.help(*advice),
                }
            }
            Refused::NotText { found } => Diagnostic::error(
                "Z0612",
                format!("`{path}` is not a text file"),
            )
            .primary(
                path_span,
                format!(
                    "byte {} is {}, which text does not hold",
                    zeff_diagnostics::count(found.at as u64),
                    byte_named(found.byte)
                ),
            )
            .help(format!(
                "its first bytes are of no kind `import` knows. This release reads {}",
                read_now()
            ))
            .help("if the file is text all the same, name its format: `format: \"csv\"`, or `format: \"fwf\"` for fixed-width text"),
        };
        d.in_file(file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name_of(bytes: &[u8]) -> Option<&'static str> {
        kind_of_bytes(bytes).map(|kind| kind.what())
    }

    /// The names in a large zip archive are looked for at its two ends only.
    #[test]
    fn a_large_archive_is_known_by_its_ends() {
        let filler = vec![0xA5u8; 600 * 1024];
        let head = b"PK\x03\x04\x14\0\0\0\x08\0[Content_Types].xml";
        let at_end = [head.as_slice(), &filler, b"PK\x01\x02xl/workbook.xml"].concat();
        assert_eq!(name_of(&at_end), Some("an Excel workbook"));
        let in_the_middle = [head.as_slice(), &filler, b"xl/workbook.xml", &filler].concat();
        assert_eq!(name_of(&in_the_middle), Some("a zip archive"));
        let at_start = [b"PK\x03\x04word/document.xml".as_slice(), &filler].concat();
        assert_eq!(name_of(&at_start), Some("a Word document"));
    }

    /// The beginning of a portable SPSS file: 200 characters that say what it is, the table
    /// of its characters, as ASCII has them, and what stands where the mark does.
    fn portable(mark: &[u8]) -> Vec<u8> {
        let mut bytes = b"ASCII SPSS PORT FILE                    ".repeat(5);
        let mut table = [b'0'; 256];
        let set = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz .";
        table[64..64 + set.len()].copy_from_slice(set);
        bytes.extend(table);
        bytes.extend(mark);
        bytes
    }

    #[test]
    fn the_first_bytes_of_each_kind_of_file_are_known() {
        let mut sas = vec![0u8; 12];
        sas.extend([0xC2, 0xEA, 0x81, 0x60, 0xB3, 0x14, 0x11, 0xCF]);
        sas.extend([0u8; 16]);
        let zip_of = |inside: &[u8]| [b"PK\x03\x04\x14\0\0\0\x08\0".as_slice(), inside].concat();
        let cases: Vec<(Vec<u8>, &str)> = vec![
            (
                zip_of(b"[Content_Types].xml...xl/workbook.xml"),
                "an Excel workbook",
            ),
            (zip_of(b"xl/worksheets/sheet1.xml"), "an Excel workbook"),
            (
                zip_of(b"mimetypeapplication/vnd.oasis.opendocument.spreadsheet"),
                "an OpenDocument spreadsheet",
            ),
            (zip_of(b"word/document.xml"), "a Word document"),
            (zip_of(b"ppt/presentation.xml"), "a PowerPoint presentation"),
            (zip_of(b"wages.csv"), "a zip archive"),
            (
                b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1\0\0".to_vec(),
                "an Excel workbook",
            ),
            (
                b"PAR1\x15\x04\x15\0\x04\0\0\0PAR1".to_vec(),
                "a Parquet file",
            ),
            (
                b"PARE\x15\x04\x15\0\x04\0\0\0PARE".to_vec(),
                "a Parquet file",
            ),
            (b"ARROW1\0\0\xFF\xFF\xFF\xFF".to_vec(), "an Arrow file"),
            (b"FEA1\0\0\0\0\x04\0\0\0FEA1".to_vec(), "an Arrow file"),
            (b"<stata_dta><header><release>118".to_vec(), "a Stata file"),
            // The versions before 117: the version, the order of the bytes, and a 1.
            (b"\x71\x02\x01\x00\x03\x00".to_vec(), "a Stata file"),
            (b"\x69\x01\x01\x00\x00\x03".to_vec(), "a Stata file"),
            (b"\x66\x00\x01\x00\x03\x00".to_vec(), "a Stata file"),
            (b"$FL2@(#) IBM SPSS STATISTICS".to_vec(), "an SPSS file"),
            (b"$FL3@(#) IBM SPSS STATISTICS".to_vec(), "an SPSS file"),
            (portable(b"SPSSPORT"), "an SPSS file"),
            (sas, "a SAS file"),
            (
                b"HEADER RECORD*******LIBRARY HEADER RECORD!!!!!!!000000000000000000000000000000  "
                    .to_vec(),
                "a SAS file",
            ),
            (
                b"HEADER RECORD*******LIBV8   HEADER RECORD!!!!!!!000000000000000000000000000000  "
                    .to_vec(),
                "a SAS file",
            ),
            (b"RDX3\nX\n".to_vec(), "an R data file"),
            (b"SQLite format 3\0\x10\0".to_vec(), "an SQLite database"),
            (
                b"\x12\x34\x56\x78\x9A\xBC\xDE\xF0DUCK\x40\0\0\0\0\0\0\0".to_vec(),
                "a DuckDB database",
            ),
            (b"\x1F\x8B\x08\0".to_vec(), "a gzip-compressed file"),
            (b"BZh91AY&SY\x12".to_vec(), "a bzip2-compressed file"),
            (b"\xFD7zXZ\0\0".to_vec(), "an xz-compressed file"),
            (b"\x28\xB5\x2F\xFD\x04".to_vec(), "a zstd-compressed file"),
            (b"7z\xBC\xAF\x27\x1C\0".to_vec(), "a 7-Zip archive"),
            (b"Rar!\x1A\x07\0".to_vec(), "a RAR archive"),
            (b"%PDF-1.7\n".to_vec(), "a PDF document"),
            (b"\xFF\xD8\xFF\xE0\0\x10JFIF".to_vec(), "a JPEG image"),
            (b"\x89PNG\r\n\x1A\n\0\0".to_vec(), "a PNG image"),
            (b"GIF89a".to_vec(), "a GIF image"),
            (b"GIF87a\x01".to_vec(), "a GIF image"),
            (b"\x89HDF\r\n\x1A\n".to_vec(), "an HDF5 file"),
        ];
        for (bytes, what) in &cases {
            assert_eq!(name_of(bytes), Some(*what), "{what}");
            // No such file is the delimited reader's, whatever it is called.
            assert_eq!(Delimited.sniff(Some("csv"), bytes), Sniff::No, "{what}");
        }
    }

    /// The first bytes of a dBase table of one field: the version, 31 December 2026, two
    /// records, the lengths of the header and of a record, the field, and the closing byte.
    /// `extra` bytes stand between the field and the first record, as Visual FoxPro has them.
    fn dbase(version: u8, extra: usize) -> Vec<u8> {
        let header = 32 + 32 + 1 + extra;
        let mut bytes = vec![version, 126, 12, 31, 2, 0, 0, 0];
        bytes.extend((header as u16).to_le_bytes());
        bytes.extend(9u16.to_le_bytes());
        bytes.resize(32, 0);
        bytes.extend(b"RAIN\0\0\0\0\0\0\0N\0\0\0\0\x08\x02");
        bytes.resize(64, 0);
        bytes.push(0x0D);
        bytes.resize(header, 0);
        bytes.extend(b"    2.50   11.25\x1A");
        bytes
    }

    /// The hundred bytes a shapefile begins with: the number 9994, five numbers that are
    /// nothing, the length of the file in words, the version, the kind of shape and its box.
    fn shapefile() -> Vec<u8> {
        let mut bytes = vec![0, 0, 0x27, 0x0A];
        bytes.resize(24, 0);
        bytes.extend(50u32.to_be_bytes());
        bytes.extend(1000u32.to_le_bytes());
        bytes.extend(1u32.to_le_bytes());
        bytes.resize(100, 0);
        bytes
    }

    /// A Windows program: the old header, which says where the new one stands, and the new.
    fn windows_program(new_header: &[u8]) -> Vec<u8> {
        let mut bytes = b"MZ\x90\0\x03\0\0\0\x04\0\0\0\xFF\xFF\0\0".to_vec();
        bytes.resize(60, 0);
        bytes.extend(128u32.to_le_bytes());
        bytes.resize(128, 0);
        bytes.extend(new_header);
        bytes
    }

    /// The kinds of file that open decision #464 met, each read as text before it: a dBase
    /// table, a shapefile, a netCDF file and a program are named by their first bytes.
    #[test]
    fn an_xml_spreadsheet_of_excel_2003_is_known_by_its_first_lines() {
        let excel = "<?xml version=\"1.0\"?>\n<?mso-application progid=\"Excel.Sheet\"?>\n<Workbook xmlns=\"urn:schemas-microsoft-com:office:spreadsheet\">\n<Worksheet/></Workbook>\n";
        // As Excel writes it; with a byte-order mark and blank lines before it; from a
        // program that leaves the instruction for Excel out; and from one that writes the
        // instruction and another first element.
        let without_instruction = excel.replace("<?mso-application progid=\"Excel.Sheet\"?>\n", "");
        let other_element = excel.replace(
            "<Workbook xmlns=\"urn:schemas-microsoft-com:office:spreadsheet\">",
            "<ss:Workbook>",
        );
        let long_comment = excel.replace(
            "?>\n<?mso",
            &format!("?>\n<!--{}-->\n<?mso", "-".repeat(1500)),
        );
        let is: Vec<Vec<u8>> = vec![
            excel.as_bytes().to_vec(),
            [b"\xEF\xBB\xBF".as_slice(), excel.as_bytes()].concat(),
            format!("\r\n \t\n{excel}").into_bytes(),
            without_instruction.clone().into_bytes(),
            other_element.clone().into_bytes(),
            long_comment.into_bytes(),
            excel.replace("\n", "\r\n").into_bytes(),
        ];
        for bytes in &is {
            match kind_of_bytes(bytes) {
                Some(Kind::Other {
                    what,
                    advice,
                    packed: false,
                    data: true,
                }) => {
                    assert_eq!(what, "an Excel 2003 XML spreadsheet");
                    assert!(advice.contains("save it as `.xlsx`"), "{advice}");
                }
                other => panic!("{:?}: {other:?}", String::from_utf8_lossy(bytes)),
            }
            assert!(begins_excel_2003_xml(bytes));
        }
        // What is nearly one and is not: XML with neither mark, with half of either, with
        // the marks past the lines that are read, a Word document of the same years, text
        // that holds the marks and is not XML, and a byte-order mark that is not UTF-8's.
        let late = excel.replace(
            "?>\n<?mso",
            &format!("?>\n<!--{}-->\n<?mso", "-".repeat(2100)),
        );
        let not: Vec<Vec<u8>> = vec![
            Vec::new(),
            b"<?xml version=\"1.0\"?>\n".to_vec(),
            b"<?xml version=\"1.0\"?>\n<Workbook><Sheet/></Workbook>\n".to_vec(),
            b"<?xml version=\"1.0\"?>\n<?mso-application progid=\"Word.Document\"?>\n<w:wordDocument/>\n".to_vec(),
            b"<?xml version=\"1.0\"?>\n<data note=\"Excel.Sheet\"/>\n".to_vec(),
            b"<?xml version=\"1.0\"?>\n<?mso-application progid=\"Word\"?>\n".to_vec(),
            b"<?xml version=\"1.0\"?>\n<table xmlns=\"urn:schemas-microsoft-com:office:spreadsheet\"/>\n".to_vec(),
            late.into_bytes(),
            excel.trim_start_matches("<?xml version=\"1.0\"?>\n").as_bytes().to_vec(),
            format!("note,text\n1,\"{}\"\n", excel.replace('"', "\"\"")).into_bytes(),
            [b"\xFF\xFE".as_slice(), excel.as_bytes()].concat(),
            [b"x".as_slice(), excel.as_bytes()].concat(),
        ];
        for bytes in &not {
            assert!(
                !begins_excel_2003_xml(bytes),
                "{:?}",
                String::from_utf8_lossy(bytes)
            );
            assert!(
                !matches!(kind_of_bytes(bytes), Some(Kind::Other { what, .. }) if what.contains("Excel")),
                "{:?}",
                String::from_utf8_lossy(bytes)
            );
        }
        assert!(is_workbook(format("xlsx").unwrap()) && is_workbook(format("ods").unwrap()));
        for name in ["csv", "fwf", "dta", "sav", "parquet", "arrow", "json"] {
            assert!(!is_workbook(format(name).unwrap()), "{name}");
        }
    }

    #[test]
    fn files_of_data_that_import_does_not_read_and_programs_are_known() {
        let cases: Vec<(Vec<u8>, &str, bool)> = vec![
            (dbase(0x03, 0), "a dBase table", true),
            (dbase(0x83, 0), "a dBase table", true),
            (dbase(0x8B, 0), "a dBase table", true),
            (dbase(0xF5, 0), "a dBase table", true),
            // Visual FoxPro, whose header holds 263 bytes more.
            (dbase(0x30, 263), "a dBase table", true),
            (dbase(0x31, 263), "a dBase table", true),
            // A header alone, cut before its closing byte.
            (dbase(0x03, 0)[..40].to_vec(), "a dBase table", true),
            // The shortest record there is: the mark of a deleted row and one character.
            (
                {
                    let mut short = dbase(0x03, 0);
                    short[10] = 2;
                    short
                },
                "a dBase table",
                true,
            ),
            // The shortest header of Visual FoxPro's kind that the rule takes.
            (
                {
                    let mut short = dbase(0x30, 263);
                    short[8..10].copy_from_slice(&65u16.to_le_bytes());
                    short
                },
                "a dBase table",
                true,
            ),
            (shapefile(), "a shapefile", true),
            (shapefile()[..32].to_vec(), "a shapefile", true),
            (b"CDF\x01\0\0\0\0".to_vec(), "a netCDF file", true),
            (b"CDF\x02\0\0\0\0".to_vec(), "a netCDF file", true),
            (b"CDF\x05\0\0\0\0".to_vec(), "a netCDF file", true),
            (b"CDF\x01".to_vec(), "a netCDF file", true),
            (b"\x89HDF\r\n\x1A\n\0".to_vec(), "an HDF5 file", true),
            (windows_program(b"PE\0\0\x64\x86"), "a program", false),
            (b"\x7FELF\x02\x01\x01\0".to_vec(), "a program", false),
            (b"\xCF\xFA\xED\xFE\x0C\0\0\x01".to_vec(), "a program", false),
            (b"\xCE\xFA\xED\xFE\x07\0\0\0".to_vec(), "a program", false),
            (b"\xFE\xED\xFA\xCF\x01\0\0\x0C".to_vec(), "a program", false),
            (b"\xFE\xED\xFA\xCE\0\0\0\x12".to_vec(), "a program", false),
            (b"\xCA\xFE\xBA\xBE\0\0\0\x02".to_vec(), "a program", false),
        ];
        for (bytes, what, is_data) in &cases {
            match kind_of_bytes(bytes) {
                Some(Kind::Other {
                    what: found,
                    packed,
                    data,
                    ..
                }) => {
                    assert_eq!((found, packed, data), (*what, false, *is_data), "{bytes:?}");
                }
                other => panic!("{what}: {other:?}"),
            }
            assert_eq!(Delimited.sniff(Some("csv"), bytes), Sniff::No, "{what}");
        }
        // A packed file is not a file of data, and a picture holds no table.
        assert!(matches!(
            kind_of_bytes(b"\x1F\x8B\x08\0"),
            Some(Kind::Other {
                packed: true,
                data: false,
                ..
            })
        ));
        assert!(matches!(
            kind_of_bytes(b"%PDF-1.7\n"),
            Some(Kind::Other {
                packed: false,
                data: false,
                ..
            })
        ));

        // What is nearly one of them, and is not.
        let mut near: Vec<(Vec<u8>, &str)> = Vec::new();
        for (at, byte, why) in [
            (0usize, 0x01u8, "a version no dBase has"),
            (0, 0x02, "dBase II, whose header is another"),
            (2, 0, "month 0"),
            (2, 13, "month 13"),
            (3, 0, "day 0"),
            (3, 32, "day 32"),
            (8, 64, "a header too short for one field"),
            (8, 66, "a header that is not 32 bytes a field and one more"),
            (10, 1, "a record of one byte, which has no field"),
            (12, 1, "a byte kept for later that is not nothing"),
            (13, 0x20, "the other such byte"),
            (64, 0x20, "no closing byte where the header ends"),
        ] {
            let mut bytes = dbase(0x03, 0);
            bytes[at] = byte;
            near.push((bytes, why));
        }
        near.push((dbase(0x03, 0)[..31].to_vec(), "31 bytes of a dBase header"));
        {
            // A header of Visual FoxPro's kind too short for one field.
            let mut short = dbase(0x30, 263);
            short[8..10].copy_from_slice(&64u16.to_le_bytes());
            near.push((short, "a header of 64 bytes in a version with a longer one"));
            // A header cut short, whose length is not 32 bytes a field and one more: there
            // is no closing byte to look at, and the length alone says it is none.
            let mut cut = dbase(0x03, 0)[..40].to_vec();
            cut[8] = 66;
            near.push((
                cut,
                "a header cut short whose length is not one more than 32s",
            ));
            let mut cut = dbase(0x03, 0)[..40].to_vec();
            cut[8] = 96;
            near.push((cut, "a header cut short of a whole number of 32s"));
        }
        for (at, byte, why) in [
            (3usize, 0x0Bu8, "9995"),
            (2, 0x0A, "9994 with its low byte first"),
            (10, 1, "a number that should be nothing"),
            (28, 0xE9, "version 1001"),
            (31, 1, "a version past 1000"),
        ] {
            let mut bytes = shapefile();
            bytes[at] = byte;
            near.push((bytes, why));
        }
        near.push((shapefile()[..31].to_vec(), "31 bytes of a shapefile"));
        near.push((b"CDF".to_vec(), "the mark of netCDF alone"));
        near.push((b"CDF\x03\0\0".to_vec(), "a layout netCDF does not have"));
        near.push((b"CDF\0\0\0".to_vec(), "layout 0"));
        near.push((b"CDF\x04\0\0".to_vec(), "layout 4"));
        near.push((b"CDF\x06\0\0".to_vec(), "layout 6"));
        near.push((
            windows_program(b"NE\0\0"),
            "a program of DOS, with no new header",
        ));
        near.push((windows_program(b"PE\0\x01"), "a new header that is not one"));
        near.push((
            windows_program(b"PE\0\0")[..63].to_vec(),
            "63 bytes of a program",
        ));
        near.push((
            windows_program(b"PE\0\0")[..130].to_vec(),
            "a program cut in its new header",
        ));
        {
            // The place of the new header past the end of the file, and at the largest number.
            let mut far = windows_program(b"PE\0\0");
            far[60..64].copy_from_slice(&u32::MAX.to_le_bytes());
            near.push((far, "a new header placed past the file"));
        }
        near.push((b"\x7FELG".to_vec(), "not ELF"));
        near.push((b"\xCF\xFA\xED".to_vec(), "three bytes of Mach-O"));
        for (bytes, why) in &near {
            assert_eq!(kind_of_bytes(bytes), None, "{why}");
        }

        // Text that begins as each does: no text file is taken for one of them.
        let texts: [&[u8]; 12] = [
            b"MZ,x\n1,2\n",
            b"MZ\n1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n16\n17\n18\n19\n20\n21\n22\n23\n24\n",
            b"CDF,x\n1,2\n",
            b"CDF\n1\n2\n",
            b"CDF\t1\n2\t3\n",
            b"CDF\r\n1\r\n",
            // A name of two characters and an empty line, which begin as a dBase table's
            // version, year, month and day do.
            b"c1\n\nvalue one,value two\nthree,four\nfive,six\nseven,eight\n",
            b"0a\n\n1234567890123456789012345678901234567890\n",
            b"Ca\t\t1234567890123456789012345678901234567890\n",
            b"\x7FELF is how a program of Linux begins".as_slice().split_at(1).1,
            b"ELF,x\n1,2\n",
            b"PE,MZ\n1,2\n",
        ];
        for text in texts {
            assert_eq!(
                kind_of_bytes(text),
                None,
                "{:?}",
                String::from_utf8_lossy(text)
            );
            assert_eq!(not_text(text), None);
        }
    }

    /// The rule of open decision #464: a NUL byte, or a control character other than tab,
    /// line feed, carriage return and form feed, in the first 64 KB says that a file is not
    /// text, unless it begins with a byte-order mark of UTF-16.
    #[test]
    fn a_byte_that_no_text_holds_in_the_first_block_says_the_file_is_not_text() {
        // Each byte below a space, after eight bytes of text.
        for byte in 0u8..0x20 {
            let mut bytes = b"id,wage\n".to_vec();
            bytes.push(byte);
            bytes.extend(b"1,2\n");
            let found = not_text(&bytes);
            if matches!(byte, b'\t' | b'\n' | b'\r' | 0x0C) {
                assert_eq!(found, None, "{byte:#04x}");
            } else {
                assert_eq!(found, Some(NotText { byte, at: 9 }), "{byte:#04x}");
            }
        }
        // Every other byte may stand in text: letters, the bytes of UTF-8 and of the
        // one-byte encodings, and DEL.
        let rest: Vec<u8> = (0x20u8..=0xFF).collect();
        assert_eq!(not_text(&rest), None);
        assert_eq!(not_text(b""), None);
        assert_eq!(not_text(b"\xEF\xBB\xBFid,wage\n1,2\n"), None);
        // The first such byte is the one named, counted from 1.
        assert_eq!(not_text(b"\0"), Some(NotText { byte: 0, at: 1 }));
        assert_eq!(
            not_text(b"ab\x1B\0\x01"),
            Some(NotText { byte: 0x1B, at: 3 })
        );
        // A file that begins with a byte-order mark of UTF-16 is not judged, in either order
        // of bytes, and a mark anywhere else changes nothing.
        assert_eq!(not_text(b"\xFF\xFEi\0d\0\n\0"), None);
        assert_eq!(not_text(b"\xFE\xFF\0i\0d\0\n"), None);
        assert_eq!(not_text(b"i\xFF\xFE\0d"), Some(NotText { byte: 0, at: 4 }));
        assert_eq!(not_text(b"\xFFi\0"), Some(NotText { byte: 0, at: 3 }));
        assert_eq!(not_text(b"\xFEi\0"), Some(NotText { byte: 0, at: 3 }));
        // The Ctrl-Z characters that end the file are how a text file of DOS ends, and are
        // the reader's to pass over (#492). Anywhere else Ctrl-Z is a control character as
        // another is.
        assert_eq!(not_text(b"a,b\n1,2\n\x1A"), None);
        assert_eq!(not_text(b"a,b\n1,2\x1A"), None);
        assert_eq!(not_text(b"\x1A"), None);
        assert_eq!(not_text(b"a,b\n\x1A\x1A"), None);
        assert_eq!(not_text(b"a,b\n\x1A\x1A\x1A\x1A"), None);
        assert_eq!(
            not_text(b"a,b\n\x1A1,2\n"),
            Some(NotText { byte: 0x1A, at: 5 })
        );
        assert_eq!(
            not_text(b"a,b\n\x1A\x1A1"),
            Some(NotText { byte: 0x1A, at: 5 })
        );
        assert_eq!(
            not_text(b"a,b\n\x1A\0\x1A"),
            Some(NotText { byte: 0x1A, at: 5 })
        );
        assert_eq!(
            not_text(b"a,b\n\x1A\x1A\0"),
            Some(NotText { byte: 0x1A, at: 5 })
        );
        assert_eq!(
            not_text(b"a,b\n\x1A\n"),
            Some(NotText { byte: 0x1A, at: 5 })
        );
        assert_eq!(not_text(b"a,b\n\0"), Some(NotText { byte: 0, at: 5 }));
        // The first block is 64 KB: its last byte is looked at, and the byte after it is not.
        let mut long = vec![b'x'; TEXT_BLOCK + 10];
        assert_eq!(not_text(&long), None);
        long[TEXT_BLOCK] = 0;
        assert_eq!(not_text(&long), None);
        long[TEXT_BLOCK - 1] = 0;
        assert_eq!(
            not_text(&long),
            Some(NotText {
                byte: 0,
                at: TEXT_BLOCK
            })
        );
        // A Ctrl-Z that ends the first block of a longer file does not end the file, unless
        // every byte after it is one too.
        let mut long = vec![b'x'; TEXT_BLOCK + 10];
        long[TEXT_BLOCK - 1] = 0x1A;
        assert_eq!(
            not_text(&long),
            Some(NotText {
                byte: 0x1A,
                at: TEXT_BLOCK
            })
        );
        long[TEXT_BLOCK..].fill(0x1A);
        assert_eq!(not_text(&long), None);
        long[TEXT_BLOCK + 9] = b'x';
        assert_eq!(
            not_text(&long),
            Some(NotText {
                byte: 0x1A,
                at: TEXT_BLOCK
            })
        );
        long.truncate(TEXT_BLOCK);
        assert_eq!(not_text(&long), None);
        assert_eq!(TEXT_BLOCK, 65_536);
    }

    /// The rule is asked of a file that is to be read as text with no `format:` to say so,
    /// and not of a file in UTF-16 or of a file another reader reads.
    #[test]
    fn what_is_not_text_is_refused_unless_the_call_says_it_is_text() {
        let binary: &[u8] = b"id,wage\n1,\x002\n";
        let asked = |path: &str, given: Option<&str>, encoding: Option<&str>, bytes: &[u8]| {
            let chosen = choose(path, given, bytes).unwrap();
            let encoding =
                encoding.map(|label| encoding_rs::Encoding::for_label(label.as_bytes()).unwrap());
            refuse_what_is_not_text(&chosen, given, encoding, bytes)
        };
        let refused = Err(Refused::NotText {
            found: NotText { byte: 0, at: 11 },
        });
        // Read as text by the extension, by an extension that is no format's, by none at
        // all, and as fixed-width text.
        for path in [
            "f.csv", "f.tsv", "f.txt", "f.dat", "f", "f.fwf", "f.nc", "f.dbf",
        ] {
            assert_eq!(asked(path, None, None, binary), refused, "{path}");
            assert_eq!(asked(path, None, None, b"id,wage\n1,2\n"), Ok(()), "{path}");
        }
        // An encoding is no way out, since a file that is not text would be read as junk,
        // but for UTF-16, whose letters hold such bytes.
        for encoding in ["windows-1252", "utf-8", "iso-8859-15", "shift_jis"] {
            assert_eq!(
                asked("f.csv", None, Some(encoding), binary),
                refused,
                "{encoding}"
            );
        }
        for encoding in ["utf-16le", "utf-16be", "utf-16"] {
            assert_eq!(
                asked("f.csv", None, Some(encoding), binary),
                Ok(()),
                "{encoding}"
            );
        }
        // `format:` says the file is text, and it is read as text.
        for given in ["csv", "tsv", "fwf", "txt"] {
            assert_eq!(asked("f.dat", Some(given), None, binary), Ok(()), "{given}");
        }
        // A file another reader reads is that reader's to judge.
        assert_eq!(asked("f.json", None, None, binary), Ok(()));
        assert_eq!(asked("f.csv", Some("json"), None, binary), Ok(()));
        // The message.
        let said = Refused::NotText {
            found: NotText {
                byte: 0x1B,
                at: 1_234,
            },
        }
        .diagnostic("data/f.dat", Span::new(0, 6), None, "scripts/main.zeff");
        assert_eq!(said.code, "Z0612");
        assert_eq!(said.message, "`data/f.dat` is not a text file");
        assert_eq!(byte_named(0), "a NUL byte");
        assert_eq!(byte_named(0x1B), "the control character 0x1B");
        assert_eq!(byte_named(0x07), "the control character 0x07");
    }

    #[test]
    fn text_says_nothing_of_itself_whatever_it_begins_with() {
        // A file whose first column, or first value, is the mark of a format.
        // The mark of a portable SPSS file anywhere but after its 456 characters, and after
        // them where the characters before it are no table of characters.
        assert_eq!(kind_of_bytes(b"SPSSPORT,x\n1,2\n"), None);
        assert_eq!(kind_of_bytes(&portable(b"SPSSPORt")), None);
        assert_eq!(kind_of_bytes(&portable(b"")), None);
        let mut shifted = portable(b"SPSSPORT");
        shifted.remove(0);
        assert_eq!(kind_of_bytes(&shifted), None);
        let mut text = b"id,note\n".to_vec();
        text.resize(456, b'x');
        text.extend(b"SPSSPORT\n");
        assert_eq!(kind_of_bytes(&text), None);
        let marks_as_names: [&[u8]; 18] = [
            // A name that begins with the letter a version of Stata's format is the number of.
            b"q,r\n1,2\n",
            b"f\n1\n",
            b"s\t\x01\n",
            b"PAR1,PAR2\n1,2\n",
            b"PAR1\n1\n2\nPAR1",
            b"PAR1\n1\n2\n\n\n\nPAR1",
            b"PAR1\t\t\t\tPAR1",
            b"PAR1\x15\x04\x15\0\x05\0\0\0PAR1",
            b"PAR1",
            b"FEA1,FEA2\n1,2\n",
            b"ARROW1,ARROW2\n1,2\n",
            b"id,name\nDUCK,1\nGOOSE,2\n",
            b"BZhang,BZhou\n1,2\n",
            b"BZh9\n1\n2\n3\n4\n",
            b"$FL2,$FL3\n1,2\n",
            b"GIF8,GIF9\n1,2\n",
            b"RDX3\n1\n2\n",
            b"SQLite format 3\n1\n",
        ];
        for text in marks_as_names {
            assert_eq!(
                kind_of_bytes(text),
                None,
                "{:?}",
                String::from_utf8_lossy(text)
            );
        }
        let texts: [&[u8]; 14] = [
            b"",
            b"x",
            b"id,wage\n1,23.4\n",
            b"\xEF\xBB\xBFid,wage\n",
            b"\xFF\xFEi\0d\0",
            b"X\n1\n2\n",
            b"A\n1\n",
            b"PK\n1\n",
            b"PAR\n1\n",
            b"RDX\n1\n",
            b"GIF\n8\n",
            b"%PDF\n1\n",
            b"$FL\n2\n",
            b"\0\0\0\0\0\0\0\0\0\0\0\0",
        ];
        for text in texts {
            assert_eq!(kind_of_bytes(text), None, "{text:?}");
            assert_eq!(Delimited.sniff(Some("csv"), text), Sniff::Yes);
            assert_eq!(Delimited.sniff(Some("tsv"), text), Sniff::Yes);
            assert_eq!(Delimited.sniff(Some("log"), text), Sniff::Maybe);
            assert_eq!(Delimited.sniff(None, text), Sniff::Maybe);
        }
    }

    #[test]
    fn a_format_is_named_by_any_of_its_extensions_and_words() {
        for (word, name) in [
            ("csv", "csv"),
            ("TSV", "csv"),
            (".txt", "csv"),
            (" dat ", "csv"),
            ("fwf", "fwf"),
            ("xls", "xlsx"),
            ("xlsm", "xlsx"),
            ("Excel", "xlsx"),
            ("ods", "ods"),
            ("parquet", "parquet"),
            ("feather", "arrow"),
            ("stata", "dta"),
            ("ndjson", "json"),
            ("zsav", "sav"),
            ("spss", "sav"),
            ("xpt", "sas7bdat"),
            ("RData", "rds"),
            ("htm", "html"),
            ("sqlite", "sqlite"),
            ("duckdb", "duckdb"),
        ] {
            assert_eq!(format_named(word).map(|f| f.name), Some(name), "{word}");
        }
        for word in ["", "docx", "text", "excel file", "c.sv"] {
            assert_eq!(format_named(word), None, "{word}");
        }
        // No extension or word names two formats, and each format is found by its name.
        let mut seen = std::collections::BTreeSet::new();
        for f in FORMATS {
            assert_eq!(format(f.name), Some(f));
            assert!(f.extensions.contains(&f.name), "{}", f.name);
            for word in f.extensions.iter().chain(f.words) {
                assert!(seen.insert(*word), "{word} names two formats");
                assert_eq!(*word, word.to_lowercase());
            }
        }
    }

    #[test]
    fn the_extension_is_what_follows_the_last_dot_of_the_file_name() {
        for (path, extension) in [
            ("data/wages.csv", Some("csv")),
            ("data/wages.CSV", Some("csv")),
            ("data/wages.2024.tsv", Some("tsv")),
            ("lfs:wages.parquet", Some("parquet")),
            ("zeff:wages.csv", Some("csv")),
            ("data.v2/wages", None),
            ("data/wages", None),
            ("data/wages.", None),
            ("data/.csv", None),
            ("", None),
        ] {
            assert_eq!(extension_of(path).as_deref(), extension, "{path}");
        }
    }

    fn chosen(path: &str, given: Option<&str>, bytes: &[u8]) -> Result<&'static str, Refused> {
        choose(path, given, bytes).map(|c| c.reader.format().name)
    }

    #[test]
    fn the_reader_is_chosen_by_format_then_extension_then_bytes() {
        let text = b"id,wage\n1,23.4\n";
        let workbook = b"PK\x03\x04....xl/workbook.xml";
        let parquet = format("parquet").unwrap();
        let excel = format("xlsx").unwrap();
        let stata = format("dta").unwrap();
        let spss = format("sav").unwrap();
        // A Stata file of version 114, the least significant byte first.
        let old_stata = b"\x72\x02\x01\x00\x03\x00";
        let delimited = format("csv").unwrap();
        // Text: by its extension, by `format:`, and by default where the extension says nothing.
        for path in [
            "data/w.csv",
            "data/w.tsv",
            "data/w.txt",
            "data/w.dat",
            "data/w.log",
            "data/w",
        ] {
            assert_eq!(chosen(path, None, text), Ok("csv"), "{path}");
        }
        assert_eq!(chosen("data/w.parquet", Some("csv"), text), Ok("csv"));
        let by_word = choose("data/w.txt", Some(" .TSV"), text).ok().unwrap();
        assert_eq!(by_word.named.as_deref(), Some("tsv"));
        // `format: "tsv"` reads tabs unless `delim:` is given, and no other name says a thing.
        let mut options = ReadOptions::default();
        by_word.settle(&mut options);
        assert_eq!(options.text.delim, Some(b'\t'));
        options.text.delim = Some(b'|');
        by_word.settle(&mut options);
        assert_eq!(options.text.delim, Some(b'|'));
        let mut options = ReadOptions::default();
        let by_extension = choose("data/w.tsv", None, text).ok().unwrap();
        by_extension.settle(&mut options);
        choose("data/w.tsv", Some("csv"), text)
            .ok()
            .unwrap()
            .settle(&mut options);
        assert_eq!(options.text.delim, None);
        assert!(
            choose("data/w.tsv", None, text)
                .ok()
                .unwrap()
                .named
                .is_none()
        );
        // `jsonl` and `ndjson` name a file of JSON Lines, as the extension or in `format:`,
        // either of them, and no other name does (#450).
        let lines = |path: &str, given: Option<&str>| {
            let mut options = ReadOptions::default();
            choose(path, given, b"{}")
                .ok()
                .unwrap()
                .settle(&mut options);
            options.json.lines
        };
        for (path, given) in [
            ("data/w.jsonl", None),
            ("data/w.NDJSON", None),
            ("zeff:w.ndjson", None),
            ("data/w.json", Some("jsonl")),
            ("data/w.json", Some(" .NdJson")),
            ("data/w", Some("ndjson")),
            ("data/w.jsonl", Some("json")),
        ] {
            assert!(lines(path, given), "{path} {given:?}");
        }
        for (path, given) in [
            ("data/w.json", None),
            ("data/w.json", Some("json")),
            ("data/w.txt", Some("json")),
            ("data/w.csv", None),
            ("data/jsonl", None),
            ("data/w.jsonl.txt", None),
            ("data/jsonl.d/w.json", None),
            ("data/.jsonl", None),
        ] {
            assert!(!lines(path, given), "{path} {given:?}");
        }
        let chosen_by = choose("data/W.JsonL", Some("JSON"), b"{}").ok().unwrap();
        assert_eq!(chosen_by.extension.as_deref(), Some("jsonl"));
        assert_eq!(chosen_by.named.as_deref(), Some("json"));
        assert_eq!(choose("data/w", None, b"{}").ok().unwrap().extension, None);
        // A format with a reader of its own, and one with no reader yet, by its extension or
        // by `format:`.
        assert_eq!(chosen("data/w.parquet", None, text), Ok("parquet"));
        assert_eq!(chosen("data/w.xlsx", None, workbook), Ok("xlsx"));
        assert_eq!(chosen("data/w.csv", Some("stata"), text), Ok("dta"));
        assert_eq!(chosen("data/w.dta", None, old_stata), Ok("dta"));
        let system_file = b"$FL2@(#) IBM SPSS STATISTICS";
        assert_eq!(chosen("data/w.csv", Some("spss"), text), Ok("sav"));
        assert_eq!(chosen("data/w.sav", None, system_file), Ok("sav"));
        assert_eq!(chosen("data/w.zsav", None, b"$FL3@(#) IBM SPSS"), Ok("sav"));
        assert_eq!(chosen("data/w", None, system_file), Ok("sav"));
        assert_eq!(
            chosen("data/w.csv", None, system_file),
            Err(Refused::IsAnother {
                found: Kind::Format(spss),
                chosen: delimited
            })
        );
        // A SAS data file and a transport file are one format, each known by its bytes.
        let sas = format("sas7bdat").unwrap();
        let mut data_file = vec![0u8; 12];
        data_file.extend([0xC2, 0xEA, 0x81, 0x60, 0xB3, 0x14, 0x11, 0xCF]);
        data_file.extend([0u8; 16]);
        let transport_file =
            b"HEADER RECORD*******LIBRARY HEADER RECORD!!!!!!!000000000000000000000000000000  ";
        assert_eq!(transport_file.len(), 80);
        assert_eq!(chosen("data/w.csv", Some("sas"), text), Ok("sas7bdat"));
        assert_eq!(chosen("data/w.xpt", None, text), Ok("sas7bdat"));
        assert_eq!(chosen("data/w.sas7bdat", None, &data_file), Ok("sas7bdat"));
        assert_eq!(chosen("data/w.xpt", None, transport_file), Ok("sas7bdat"));
        assert_eq!(chosen("data/w.xpt", None, &data_file), Ok("sas7bdat"));
        assert_eq!(chosen("data/w", None, transport_file), Ok("sas7bdat"));
        assert_eq!(
            chosen("data/w.csv", None, transport_file),
            Err(Refused::IsAnother {
                found: Kind::Format(sas),
                chosen: delimited
            })
        );
        assert_eq!(
            chosen("data/w.sav", None, &data_file),
            Err(Refused::IsAnother {
                found: Kind::Format(sas),
                chosen: spss
            })
        );
        // A format with no reader yet.
        let r_data = format("rds").unwrap();
        assert_eq!(
            chosen("data/w.csv", Some("rds"), text),
            Err(Refused::NotYet { format: r_data })
        );
        assert_eq!(
            chosen("data/w.RData", None, text),
            Err(Refused::NotYet { format: r_data })
        );
        // An extension that says nothing: the bytes choose.
        assert_eq!(chosen("data/w", None, workbook), Ok("xlsx"));
        assert_eq!(chosen("data/w", None, old_stata), Ok("dta"));
        assert_eq!(
            chosen("data/w.bin", None, b"<stata_dta><header>"),
            Ok("dta")
        );
        assert_eq!(
            chosen("data/w.csv", None, old_stata),
            Err(Refused::IsAnother {
                found: Kind::Format(stata),
                chosen: delimited
            })
        );
        // The bytes against the extension, against `format:`, and a file that is no data file.
        assert_eq!(
            chosen("data/w.csv", None, workbook),
            Err(Refused::IsAnother {
                found: Kind::Format(excel),
                chosen: delimited
            })
        );
        assert_eq!(
            chosen("data/w.xlsx", Some("parquet"), workbook),
            Err(Refused::IsAnother {
                found: Kind::Format(excel),
                chosen: parquet
            })
        );
        let pdf = kind_of_bytes(b"%PDF-1.7").unwrap();
        assert!(matches!(pdf, Kind::Other { packed: false, .. }));
        assert!(matches!(
            kind_of_bytes(b"\x1F\x8B\x08"),
            Some(Kind::Other { packed: true, .. })
        ));
        for path in ["data/w.csv", "data/w", "data/w.pdf"] {
            assert_eq!(
                chosen(path, None, b"%PDF-1.7"),
                Err(Refused::IsAnother {
                    found: pdf,
                    chosen: delimited
                }),
                "{path}"
            );
        }
        assert_eq!(
            chosen("data/w.csv", Some("docx"), text),
            Err(Refused::UnknownFormat {
                given: "docx".to_string()
            })
        );
    }

    #[test]
    fn the_parameters_of_import_are_the_readers_options_and_the_shared_ones() {
        let names: Vec<&str> = import_params().iter().map(|p| p.name).collect();
        assert_eq!(
            names,
            [
                "path",
                "format",
                "file",
                "delim",
                "quote",
                "decimal",
                "header",
                "skip",
                "widths",
                "positions",
                "sheet",
                "range",
                "columns",
                "records",
                "catalog",
                "table",
                "encoding",
                "na_values",
                "types",
                "names",
                "thousands",
                "max_files"
            ]
        );
        assert_eq!(position("path"), 0);
        assert_eq!(position("file"), 2);
        assert_eq!(position("widths"), 8);
        assert_eq!(position("sheet"), 10);
        assert_eq!(position("catalog"), 14);
        assert_eq!(position("table"), 15);
        assert_eq!(position("thousands"), 20);
        assert_eq!(position("max_files"), 21);
        // Every reader has a format of the table, and no two read one format.
        let mut formats = std::collections::BTreeSet::new();
        for reader in readers() {
            assert!(FORMATS.contains(reader.format()));
            assert!(formats.insert(reader.format().name));
            assert_eq!(
                reader_of(reader.format()).map(|r| r.format()),
                Some(reader.format())
            );
        }
        assert!(reader_of(format("parquet").unwrap()).is_some());
        assert!(reader_of(format("xlsx").unwrap()).is_some());
        assert!(reader_of(format("ods").unwrap()).is_some());
        assert!(reader_of(format("dta").unwrap()).is_some());
        assert!(reader_of(format("sav").unwrap()).is_some());
        assert!(reader_of(format("sas7bdat").unwrap()).is_some());
        assert!(reader_of(format("rds").unwrap()).is_none());
    }
}
