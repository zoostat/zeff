//! The reader of SAS transport files, `.xpt` (release 0.12.0, step 9b), on files laid out
//! in the test record by record, and on the files `tests/reference/xpt_build.py` lays out.
//!
//! A file is built here from its parts, so that each rule of the reader is held on a file
//! that differs from a plain one in that rule alone: the two versions, the two lengths of
//! the description of a column, the number of columns in four digits and in six, the long
//! labels in both of their forms, the number of rows said and not said, and several
//! tables in one file. A number is written from a double, exactly, or as its eight bytes.

use proptest::prelude::*;
use std::fmt::Write as _;
use zeff_columns::sas_read::{Met, Place, SasError};
use zeff_columns::xpt_read::{self, Read};
use zeff_columns::{ColumnType, MetadataKey, Value};

// ----- a file, built from its parts -----

fn heading(kind: &str, numbers: &str) -> Vec<u8> {
    let record = format!("HEADER RECORD*******{kind:<8}HEADER RECORD!!!!!!!{numbers}  ");
    assert_eq!(record.len(), 80, "{kind}");
    record.into_bytes()
}

fn filled(mut bytes: Vec<u8>) -> Vec<u8> {
    let more = (80 - bytes.len() % 80) % 80;
    bytes.resize(bytes.len() + more, b' ');
    bytes
}

fn wide(text: &[u8], width: usize) -> Vec<u8> {
    assert!(text.len() <= width, "{text:?}");
    let mut held = text.to_vec();
    held.resize(width, b' ');
    held
}

/// The IBM number that is the double, exactly: a double has 53 bits and the form 56.
fn ibm(value: f64) -> [u8; 8] {
    if value == 0.0 {
        return [0; 8];
    }
    let bits = value.abs().to_bits();
    let (mut fraction, mut power) = (
        (bits & ((1 << 52) - 1)) | (1 << 52),
        ((bits >> 52) as i64) - 1075,
    );
    assert!(bits >> 52 != 0, "{value}");
    // The value is `fraction` times two to the `power`. Sixteen to the `sixteens` is the
    // least power of sixteen above it.
    let top = 53 + power;
    let sixteens = top.div_euclid(4) + i64::from(top.rem_euclid(4) != 0);
    let shift = power - 4 * sixteens + 56;
    assert!((0..=3).contains(&shift), "{value}");
    fraction <<= shift;
    power = sixteens + 64;
    assert!((0..=127).contains(&power) && fraction < 1 << 56, "{value}");
    let mut eight = fraction.to_be_bytes();
    eight[0] = power as u8 | if value < 0.0 { 0x80 } else { 0 };
    eight
}

/// A value of a row.
#[derive(Clone, Copy)]
enum V<'a> {
    /// A number, written exactly.
    N(f64),
    /// The bytes of a number.
    B([u8; 8]),
    /// A missing value, by its first byte.
    M(u8),
    T(&'a [u8]),
}

#[derive(Clone)]
struct Col {
    name: Vec<u8>,
    text: bool,
    width: usize,
    format: Vec<u8>,
    shown: (u16, u16),
    label: Vec<u8>,
    /// The number the file gives the column, where it is not its place from 1.
    number: Option<u16>,
    /// The kind the file gives the column, where it is not 1 or 2.
    kind: Option<u16>,
}

#[derive(Clone)]
struct Build {
    eight: bool,
    /// The length of the description of a column.
    size: usize,
    name: Vec<u8>,
    label: Vec<u8>,
    columns: Vec<Col>,
    rows: Vec<Vec<u8>>,
    /// The number of columns in six digits and not in four.
    six: bool,
    /// The number of rows the file says it has.
    said: Option<usize>,
    /// The long labels in the fuller form, which also holds the names of formats.
    fuller: bool,
    /// The number of columns the file says it has, where that is not the number it holds.
    said_columns: Option<usize>,
    /// Bytes after the rows and the blanks that fill their last record.
    after: Vec<u8>,
}

impl Build {
    fn new(eight: bool) -> Build {
        Build {
            eight,
            size: 140,
            name: b"T".to_vec(),
            label: Vec::new(),
            columns: Vec::new(),
            rows: Vec::new(),
            six: false,
            said: None,
            fuller: false,
            said_columns: None,
            after: Vec::new(),
        }
    }

    fn column(
        mut self,
        name: &[u8],
        width: usize,
        text: bool,
        format: (&[u8], (u16, u16)),
        label: &[u8],
    ) -> Build {
        self.columns.push(Col {
            name: name.to_vec(),
            text,
            width,
            format: format.0.to_vec(),
            shown: format.1,
            label: label.to_vec(),
            number: None,
            kind: None,
        });
        self
    }

    fn number(self, name: &str, format: &str) -> Build {
        self.column(name.as_bytes(), 8, false, (format.as_bytes(), (0, 0)), b"")
    }

    fn text(self, name: &str, width: usize) -> Build {
        self.column(name.as_bytes(), width, true, (b"", (0, 0)), b"")
    }

    fn bytes_of(&self, values: &[V]) -> Vec<u8> {
        assert_eq!(values.len(), self.columns.len());
        let mut row = Vec::new();
        for (column, value) in self.columns.iter().zip(values) {
            match value {
                V::N(value) => row.extend(&ibm(*value)[..column.width]),
                V::B(eight) => row.extend(&eight[..column.width]),
                V::M(first) => {
                    let mut eight = [0u8; 8];
                    eight[0] = *first;
                    row.extend(&eight[..column.width]);
                }
                V::T(text) => row.extend(wide(text, column.width)),
            }
        }
        row
    }

    fn row(mut self, values: &[V]) -> Build {
        let row = self.bytes_of(values);
        self.rows.push(row);
        self
    }

    fn row_length(&self) -> usize {
        self.columns.iter().map(|column| column.width).sum()
    }

    /// The description of the columns, filled to whole records.
    fn described(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let mut at = 0u32;
        for (index, column) in self.columns.iter().enumerate() {
            let mut one = Vec::new();
            let kind = column.kind.unwrap_or(if column.text { 2 } else { 1 });
            one.extend(kind.to_be_bytes());
            one.extend(0u16.to_be_bytes());
            one.extend((column.width as u16).to_be_bytes());
            one.extend(column.number.unwrap_or(index as u16 + 1).to_be_bytes());
            let short = |text: &[u8], width: usize| wide(&text[..text.len().min(width)], width);
            one.extend(short(&column.name, 8));
            one.extend(short(&column.label, 40));
            one.extend(short(&column.format, 8));
            one.extend(column.shown.0.to_be_bytes());
            one.extend(column.shown.1.to_be_bytes());
            one.extend([0, 0, 0, 0]);
            one.extend([b' '; 8]);
            one.extend([0, 0, 0, 0]);
            one.extend(at.to_be_bytes());
            if self.eight {
                one.extend(wide(&column.name, 32));
                one.extend((column.label.len() as u16).to_be_bytes());
            }
            one.resize(self.size, 0);
            out.extend(one);
            at += column.width as u32;
        }
        filled(out)
    }

    /// The labels and the names of formats too long for the description of a column.
    fn long(&self) -> Vec<u8> {
        let mut entries = Vec::new();
        let mut count = 0;
        for (index, column) in self.columns.iter().enumerate() {
            if !self.eight || (column.label.len() <= 40 && column.format.len() <= 8) {
                continue;
            }
            count += 1;
            entries.extend(column.number.unwrap_or(index as u16 + 1).to_be_bytes());
            entries.extend((column.name.len() as u16).to_be_bytes());
            entries.extend((column.label.len() as u16).to_be_bytes());
            if self.fuller {
                entries.extend((column.format.len() as u16).to_be_bytes());
                entries.extend(3u16.to_be_bytes());
            }
            entries.extend(&column.name);
            entries.extend(&column.label);
            if self.fuller {
                entries.extend(&column.format);
                entries.extend(b"INF");
            }
        }
        if count == 0 {
            return Vec::new();
        }
        let kind = if self.fuller { "LABELV9" } else { "LABELV8" };
        let mut out = heading(kind, &format!("{count:>15}{:>15}", 0));
        out.extend(filled(entries));
        out
    }

    /// The table: its records, its columns and its rows.
    fn member(&self) -> Vec<u8> {
        let v = self.eight;
        let mut out = heading(
            if v { "MEMBV8" } else { "MEMBER" },
            &format!("00000000000000000160000000{:04}", self.size),
        );
        out.extend(heading(
            if v { "DSCPTV8" } else { "DSCRPTR" },
            &"0".repeat(30),
        ));
        out.extend(b"SAS     ");
        out.extend(wide(&self.name, if v { 32 } else { 8 }));
        out.extend(b"SASDATA 9.4     X64_10PR");
        if !v {
            out.extend([b' '; 24]);
        }
        out.extend(b"01JAN27:00:00:00");
        out.extend(b"01JAN27:00:00:00");
        out.extend([b' '; 16]);
        out.extend(wide(&self.label, 40));
        out.extend([b' '; 8]);
        assert_eq!(out.len(), 320);
        let count = self.said_columns.unwrap_or(self.columns.len());
        let numbers = if self.six {
            format!("000000{count:06}{}", "0".repeat(18))
        } else {
            format!("000000{count:04}{}", "0".repeat(20))
        };
        out.extend(heading(if v { "NAMSTV8" } else { "NAMESTR" }, &numbers));
        out.extend(self.described());
        out.extend(self.long());
        out.extend(match self.said {
            Some(said) => heading("OBSV8", &format!("{said:>15}{:>15}", 0)),
            None => heading(if v { "OBSV8" } else { "OBS" }, &"0".repeat(30)),
        });
        out.extend(filled(self.rows.concat()));
        out.extend(&self.after);
        out
    }

    fn library(eight: bool) -> Vec<u8> {
        let mut out = heading(if eight { "LIBV8" } else { "LIBRARY" }, &"0".repeat(30));
        out.extend(b"SAS     SAS     SASLIB  9.4     X64_10PR");
        out.extend([b' '; 24]);
        out.extend(b"01JAN27:00:00:00");
        out.extend(b"01JAN27:00:00:00");
        out.extend([b' '; 64]);
        assert_eq!(out.len(), 240);
        out
    }

    fn file(&self) -> Vec<u8> {
        let mut out = Build::library(self.eight);
        out.extend(self.member());
        out
    }

    /// Where the rows begin in the file.
    fn rows_at(&self) -> usize {
        self.file().len() - filled(self.rows.concat()).len() - self.after.len()
    }
}

fn read(bytes: &[u8]) -> Read {
    xpt_read::read(bytes, None, None).unwrap_or_else(|e| panic!("{e:?}"))
}

fn refused(bytes: &[u8]) -> SasError {
    match xpt_read::read(bytes, None, None) {
        Ok(_) => panic!("the file is read"),
        Err(e) => e,
    }
}

fn damage(bytes: &[u8]) -> String {
    match refused(bytes) {
        SasError::Damaged(what) => what,
        other => panic!("{other:?}"),
    }
}

/// The values of a column, each in words.
fn cells(read: &Read, name: &str) -> Vec<String> {
    let column = read.table.column(name).unwrap();
    if let Some(counts) = column.as_periods() {
        return counts
            .map(|count| count.map_or("NA".to_owned(), |count| format!("period {count}")))
            .collect();
    }
    if let Some(spans) = column.as_durations() {
        return spans
            .map(|span| span.map_or("NA".to_owned(), |span| format!("span {span}")))
            .collect();
    }
    (0..column.len())
        .map(|row| match column.get(row) {
            Some(Value::Na) | None => "NA".to_owned(),
            Some(Value::Int(value)) => value.to_string(),
            Some(Value::Float(value)) => format!("{value:?}"),
            Some(Value::Str(value)) => format!("{value:?}"),
            Some(Value::Date(value)) => format!("day {value}"),
            Some(Value::DateTime(value)) => format!("at {value}"),
            Some(other) => format!("{other:?}"),
        })
        .collect()
}

/// What a reading gave, in words: each column with its type, its entries and its values,
/// and what the reading met.
fn shown(read: &Read) -> String {
    let mut text = String::new();
    for ((name, column), met) in read.table.columns().zip(&read.facts.met) {
        write!(text, "{name}: {:?}", column.ty()).unwrap();
        for (key, entry) in column.metadata().iter() {
            write!(text, " | {key:?} {entry}").unwrap();
        }
        writeln!(text, "\n    {}", cells(read, name).join(" ")).unwrap();
        if *met != Met::default() {
            writeln!(text, "    {met:?}").unwrap();
        }
    }
    text
}

/// A small table: a number, a date in four bytes and a text.
fn small(eight: bool) -> Build {
    Build::new(eight)
        .column(b"N", 8, false, (b"", (0, 0)), b"A number")
        .column(b"D", 4, false, (b"DATE", (9, 0)), b"")
        .column(b"S", 5, true, (b"$", (5, 0)), b"A text")
        .row(&[V::N(1.5), V::N(0.0), V::T(b"one")])
        .row(&[V::N(-2.0), V::N(366.0), V::T(b"")])
        .row(&[V::M(b'.'), V::M(b'.'), V::T(b"three")])
}

const SMALL: &str = concat!(
    "N: Float | Label A number\n    1.5 -2.0 NA\n",
    "D: Date | Format DATE9.\n    day -3653 day -3287 NA\n",
    "S: Str | Label A text | Format $5.\n    \"one\" \"\" \"three\"\n",
);

// ----- the layout -----

#[test]
fn a_file_laid_out_by_hand_is_read_as_it_was_laid_out() {
    for eight in [false, true] {
        for size in [140, 136] {
            let mut build = small(eight);
            build.size = size;
            build.name = b"SMALL".to_vec();
            build.label = b"A small table".to_vec();
            let file = build.file();
            assert_eq!(file.len() % 80, 0);
            assert!(xpt_read::begins(&file));
            let read = read(&file);
            assert_eq!(shown(&read), SMALL, "{eight} {size}");
            let facts = &read.facts;
            assert_eq!(facts.table, "SMALL");
            assert_eq!(facts.label, "A small table");
            assert_eq!(facts.version, if eight { 8 } else { 5 });
            assert_eq!(facts.release, "9.4");
            assert_eq!(facts.tables, ["SMALL"]);
            assert_eq!(facts.encoding.as_deref(), Some("utf-8"));
            assert_eq!(
                xpt_read::schema(&file, None, None).unwrap(),
                [
                    ("N".to_owned(), ColumnType::Float),
                    ("D".to_owned(), ColumnType::Date),
                    ("S".to_owned(), ColumnType::Str),
                ]
            );
        }
    }
    // Any other beginning is no transport file.
    let file = small(false).file();
    for at in [0, 19, 20, 27, 28, 47] {
        let mut other = file.clone();
        other[at] ^= 1;
        assert!(!xpt_read::begins(&other), "{at}");
        assert_eq!(refused(&other), SasError::NotSas, "{at}");
    }
    // The numbers of the first record and the two blanks that end it are not looked at.
    for at in [48, 77, 78, 79] {
        let mut other = file.clone();
        other[at] ^= 1;
        assert_eq!(shown(&read(&other)), SMALL, "{at}");
    }
    assert!(!xpt_read::begins(&file[..79]));
    assert!(!xpt_read::begins(b""));
}

#[test]
fn the_name_of_a_table_and_of_a_column_is_as_long_as_the_version_allows() {
    // Version 5: eight characters.
    let mut build = Build::new(false).number("EIGHTCHR", "").row(&[V::N(1.0)]);
    build.name = b"TABLE678".to_vec();
    let read5 = read(&build.file());
    assert_eq!(read5.facts.table, "TABLE678");
    assert_eq!(read5.table.names(), ["EIGHTCHR"]);
    // Version 8: thirty-two, in a place of their own.
    let long = "A_NAME_OF_THIRTY_TWO_CHARACTERS_";
    assert_eq!(long.len(), 32);
    let mut build = Build::new(true)
        .number(long, "")
        .number("b", "")
        .row(&[V::N(1.0); 2]);
    build.name = long.as_bytes().to_vec();
    let read8 = read(&build.file());
    assert_eq!(read8.facts.table, long);
    assert_eq!(read8.table.names(), [long, "b"]);
    // Where a file of version 8 leaves the longer place empty, the eight characters are
    // the name.
    let build = Build::new(true).number("SHORT", "").row(&[V::N(1.0)]);
    let mut file = build.file();
    let at = 640 + 88;
    assert_eq!(&file[at..at + 5], b"SHORT");
    file[at..at + 32].fill(b' ');
    assert_eq!(read(&file).table.names(), ["SHORT"]);
    // A file of version 5 has no longer place: what stands there is not looked at.
    let build = Build::new(false).number("SHORT", "").row(&[V::N(1.0)]);
    let mut file = build.file();
    file[at..at + 5].copy_from_slice(b"OTHER");
    assert_eq!(read(&file).table.names(), ["SHORT"]);
}

#[test]
fn a_long_label_and_a_long_format_are_read_from_the_list_after_the_columns() {
    let label = "A label of more than forty characters, which only version 8 holds whole";
    let other = "Another label of more than forty characters, for the last of the columns";
    for fuller in [false, true] {
        let mut build = Build::new(true)
            .column(b"A", 8, false, (b"", (0, 0)), label.as_bytes())
            .column(b"B", 8, false, (b"DATE", (9, 0)), b"A short label")
            .column(b"C", 8, false, (b"", (0, 0)), other.as_bytes())
            .row(&[V::N(1.0), V::N(2.0), V::N(3.0)]);
        build.fuller = fuller;
        if fuller {
            build.columns[1].format = b"A_FORMAT_OF_THE_USER".to_vec();
            build.columns[1].shown = (12, 3);
        }
        let format = if fuller {
            "A_FORMAT_OF_THE_USER12.3"
        } else {
            "DATE9."
        };
        let kind = if fuller { "Float" } else { "Date" };
        let value = if fuller { "2.0" } else { "day -3651" };
        let wanted = format!(
            "A: Int | Label {label}\n    1\nB: {kind} | Label A short label | Format {format}\n    {value}\nC: Int | Label {other}\n    3\n"
        );
        let file = build.file();
        assert_eq!(shown(&read(&file)), wanted, "{fuller}");
        // The list names a column by its number, in any order.
        let mut turned = build.clone();
        turned.columns[0].number = Some(7);
        turned.columns[2].number = Some(1);
        assert_eq!(shown(&read(&turned.file())), wanted, "{fuller}");
        // Without the list the first forty characters are the label.
        let mut file5 = build.clone();
        file5.eight = false;
        file5.columns[1].format = b"DATE".to_vec();
        let read5 = read(&file5.file());
        assert_eq!(
            read5
                .table
                .column("A")
                .unwrap()
                .metadata()
                .get(MetadataKey::Label),
            Some(&label[..40])
        );
        // A number no column has.
        let listed = file.len() - 80 - 80 - build.long().len() + 80;
        let mut bad = file.clone();
        assert_eq!(bad[listed..listed + 2], [0, 1]);
        bad[listed + 1] = 9;
        assert_eq!(
            damage(&bad),
            "a long label is given for a column the file does not have (number 9)"
        );
        // The list cut short.
        let mut cut = file[..listed + 40].to_vec();
        assert_eq!(refused(&cut), SasError::Cut("labels"));
        cut.truncate(listed + 3);
        assert_eq!(refused(&cut), SasError::Cut("labels"));
    }
}

#[test]
fn the_number_of_columns_stands_in_four_digits_or_in_six() {
    for count in [0usize, 1, 7, 12, 99, 100, 123] {
        for (eight, six) in [(false, false), (true, false), (true, true)] {
            let mut build = Build::new(eight);
            for index in 0..count {
                build = build.column(format!("C{index}").as_bytes(), 2, false, (b"", (0, 0)), b"");
            }
            if count > 0 {
                build = build.row(&vec![V::N(3.0); count]);
            }
            build.six = six;
            let read = read(&build.file());
            assert_eq!(read.table.columns().count(), count, "{count} {eight} {six}");
            assert_eq!(read.table.rows(), usize::from(count > 0));
        }
    }
    // A file of version 5 has four digits and no more.
    let mut build = small(false);
    build.six = true;
    assert_eq!(
        damage(&build.file()),
        "the number of columns the file gives does not lead to its rows"
    );
    // A number that leads nowhere, and one the file is too short for.
    let mut build = small(true);
    build.said_columns = Some(2);
    assert_eq!(
        damage(&build.file()),
        "the number of columns the file gives does not lead to its rows"
    );
    build.said_columns = Some(4);
    assert_eq!(
        damage(&build.file()),
        "the number of columns the file gives does not lead to its rows"
    );
    build.said_columns = Some(6);
    assert_eq!(refused(&build.file()), SasError::Cut("columns"));
    build.said_columns = Some(9999);
    assert_eq!(refused(&build.file()), SasError::Cut("columns"));
    // No number at all.
    let mut file = small(false).file();
    file[560 + 54..560 + 58].copy_from_slice(b"00 3");
    assert_eq!(
        damage(&file),
        "the number of columns the file gives does not lead to its rows"
    );
}

#[test]
fn several_tables_are_named_and_the_first_is_read() {
    for eight in [false, true] {
        let mut first = small(eight);
        first.name = b"FIRST".to_vec();
        let mut empty = Build::new(eight);
        empty.name = b"EMPTY".to_vec();
        let mut third = Build::new(eight).number("OTHER", "").row(&[V::N(9.0)]);
        third.name = b"THIRD".to_vec();
        let mut file = first.file();
        file.extend(empty.member());
        file.extend(third.member());
        let read = read(&file);
        assert_eq!(shown(&read), SMALL);
        assert_eq!(read.facts.tables, ["FIRST", "EMPTY", "THIRD"]);
        // A table of the other version after the first is named as well.
        let mut other = Build::new(!eight).number("X", "").row(&[V::N(1.0)]);
        other.name = b"OTHER".to_vec();
        let mut file = first.file();
        file.extend(other.member());
        assert_eq!(
            xpt_read::read(&file, None, None).unwrap().facts.tables,
            ["FIRST", "OTHER"]
        );
        // A table that begins and is cut before its name.
        let mut file = first.file();
        file.extend(&third.member()[..160]);
        assert_eq!(refused(&file), SasError::Cut("table"));
    }
}

#[test]
fn a_table_is_read_by_its_name() {
    for eight in [false, true] {
        let mut first = small(eight);
        first.name = b"FIRST".to_vec();
        let mut empty = Build::new(eight);
        empty.name = b"EMPTY".to_vec();
        let mut third = Build::new(eight)
            .number("OTHER", "")
            .text("S", 3)
            .row(&[V::N(9.0), V::T(b"x")])
            .row(&[V::N(8.0), V::T(b"")]);
        third.name = b"Third".to_vec();
        third.label = b"The third table".to_vec();
        let mut file = first.file();
        file.extend(empty.member());
        file.extend(third.member());
        let by = |name: &str| xpt_read::read(&file, Some(name), None);
        // The first, by its name and without one.
        assert_eq!(shown(&by("FIRST").unwrap()), SMALL);
        assert_eq!(shown(&read(&file)), SMALL);
        // A table with no columns.
        let read = by("EMPTY").unwrap();
        assert_eq!((read.table.rows(), read.table.columns().count()), (0, 0));
        assert_eq!(read.facts.table, "EMPTY");
        // The last, whatever the case of the letters of its name. Its rows end with the
        // file.
        for name in ["Third", "THIRD", "third"] {
            let read = by(name).unwrap();
            assert_eq!(
                shown(&read),
                "OTHER: Int\n    9 8\nS: Str\n    \"x\" \"\"\n"
            );
            assert_eq!(read.facts.table, "Third");
            assert_eq!(read.facts.label, "The third table");
            assert_eq!(read.facts.tables, ["FIRST", "EMPTY", "Third"]);
        }
        assert_eq!(
            xpt_read::schema(&file, Some("third"), None).unwrap(),
            [
                ("OTHER".to_owned(), ColumnType::Int),
                ("S".to_owned(), ColumnType::Str),
            ]
        );
        // A name the file does not hold: the names it holds are given.
        for name in ["FOURTH", "", "FIRS", "FIRST ", "T"] {
            assert_eq!(
                by(name).unwrap_err(),
                SasError::NoTable {
                    wanted: name.to_owned(),
                    held: vec!["FIRST".to_owned(), "EMPTY".to_owned(), "Third".to_owned()],
                },
                "{name}"
            );
        }
        // The rows of a table end where the next begins: the first has its three rows
        // though more records follow, and damage to a later table leaves it as it was.
        let mut damaged = file.clone();
        let last = damaged.len() - 1;
        damaged[last - 200] = 0xFF;
        assert_eq!(
            shown(&xpt_read::read(&damaged, Some("FIRST"), None).unwrap()),
            SMALL
        );
        // Two tables of one name: the first of them is read.
        let mut file = third.file();
        file.extend(first.member());
        let mut again = small(eight);
        again.name = b"THIRD".to_vec();
        file.extend(again.member());
        let read = xpt_read::read(&file, Some("THIRD"), None).unwrap();
        assert_eq!(read.table.names(), ["OTHER", "S"]);
        assert_eq!(read.facts.tables, ["Third", "FIRST", "THIRD"]);
    }
}

#[test]
fn a_number_of_the_layout_is_written_in_digits_alone() {
    for eight in [false, true] {
        let file = small(eight).file();
        assert_eq!(shown(&read(&file)), SMALL);
        // The number of columns, after six of the numbers of its record.
        let counted = 240 + 4 * 80 + 48 + 6;
        assert_eq!(&file[counted..counted + 4], b"0003");
        for written in [&b"+003"[..], b"   3", b"3   ", b"    ", b"-003", b"0x03"] {
            let mut other = file.clone();
            other[counted..counted + 4].copy_from_slice(written);
            assert_eq!(
                damage(&other),
                "the number of columns the file gives does not lead to its rows",
                "{written:?}"
            );
        }
        // The length of the description of a column, the last of the numbers of the
        // record that begins the table.
        let size = 240 + 48 + 25;
        assert_eq!(&file[size..size + 5], b"00140");
        for written in [&b"+0140"[..], b"  140", b"140  ", b"     "] {
            let mut other = file.clone();
            other[size..size + 5].copy_from_slice(written);
            assert_eq!(
                damage(&other),
                "the description of a column has a length that is not known (0 bytes)",
                "{written:?}"
            );
        }
    }
    // The number of rows: with a sign before it, it is no number, and the rows are those
    // the records hold.
    let mut build = small(true);
    build.said = Some(3);
    let file = build.file();
    let said = build.rows_at() - 80 + 48;
    assert_eq!(&file[said..said + 15], b"              3");
    let mut other = file.clone();
    other[said..said + 15].copy_from_slice(b"             +2");
    assert_eq!(shown(&read(&other)), SMALL);
    other[said..said + 15].copy_from_slice(b"              2");
    assert_eq!(damage(&other), "the file says it has 2 rows and holds 3");
}

#[test]
fn an_empty_byte_is_not_a_blank_that_fills_a_record() {
    // Nought is eight empty bytes, so a row of nought at the end of a table is a row, and
    // the blanks after it fill the record.
    let build = Build::new(false)
        .number("X", "")
        .row(&[V::N(1.0)])
        .row(&[V::N(0.0)])
        .row(&[V::N(0.0)]);
    assert_eq!(cells(&read_of(&build), "X"), ["1", "0", "0"]);
    // What is left after the last whole row is blanks, and empty bytes are not.
    let build = Build::new(false)
        .text("S", 30)
        .row(&[V::T(b"x")])
        .row(&[V::T(b"y")]);
    let mut file = build.file();
    let end = file.len();
    assert_eq!(read(&file).table.rows(), 2);
    file[end - 20..].fill(0);
    assert_eq!(refused(&file), SasError::Cut("rows"));
    // Nor are they after the rows a file says it has.
    let mut build = Build::new(true)
        .number("X", "")
        .row(&[V::N(1.0)])
        .row(&[V::N(2.0)])
        .row(&[V::N(0.0)]);
    build.said = Some(2);
    assert_eq!(
        damage(&build.file()),
        "the file says it has 2 rows and holds 3"
    );
    build.said = Some(3);
    assert_eq!(cells(&read_of(&build), "X"), ["1", "2", "0"]);
    // Nor in the list of long labels, where the blanks that fill its last record are
    // passed over and anything else is an entry of the list.
    let label = "A label of fifty characters, as long as this one..";
    assert_eq!(label.len(), 50);
    for fuller in [false, true] {
        let mut build = Build::new(true)
            .column(b"A", 8, false, (b"", (0, 0)), label.as_bytes())
            .row(&[V::N(1.0)]);
        build.fuller = fuller;
        let mut file = build.file();
        assert_eq!(read(&file).table.rows(), 1);
        let heads = build.rows_at() - 80;
        let filling = file[..heads]
            .iter()
            .rev()
            .take_while(|byte| **byte == b' ')
            .count();
        assert!((10..80).contains(&filling), "{filling}");
        file[heads - filling..heads].fill(0);
        assert_eq!(
            damage(&file),
            "a long label is given for a column the file does not have (number 0)",
            "{fuller}"
        );
        // The record that heads the rows begins a record: one that follows the list at
        // once, with no blanks to fill the record, is taken for an entry of the list.
        let whole = build.file();
        let mut close = whole[..heads - filling].to_vec();
        close.extend(&whole[heads..]);
        assert_eq!(refused(&close), SasError::Cut("labels"), "{fuller}");
    }
}

#[test]
fn the_number_of_columns_is_tried_in_four_digits_first() {
    // One column of 80 bytes: the four digits say 1, and the six that begin with them say
    // 100. A hundred descriptions would end where row 173 begins, and that row holds the
    // text of a record that heads rows. The four digits lead to the rows, so they stand.
    let heads = heading("OBSV8", &"0".repeat(30));
    let mut build = Build::new(true).text("S", 80);
    for _ in 0..172 {
        build = build.row(&[V::T(b"x")]);
    }
    build = build.row(&[V::T(&heads)]).row(&[V::T(b"y")]);
    let file = build.file();
    let described = 240 + 5 * 80;
    assert_eq!(
        &file[described + 100 * 140..described + 100 * 140 + 80],
        &heads[..]
    );
    let read = read(&file);
    assert_eq!(read.table.rows(), 174);
    let texts = cells(&read, "S");
    assert!(
        texts[172].starts_with("\"HEADER RECORD*******OBSV8"),
        "{}",
        texts[172]
    );
    assert_eq!(texts[173], "\"y\"");
}

/// A file of two tables cut anywhere inside the record that begins the second is not read:
/// what is left of that record would otherwise be a row of the first table wherever it
/// fills one (step 9c, found by the cuts of `built_three.xpt`).
#[test]
fn a_file_that_ends_inside_the_record_that_begins_a_table_is_cut() {
    for eight in [false, true] {
        for width in [1usize, 3, 8, 16] {
            // One column of text, so that a row is `width` bytes and a piece of the record
            // fills a whole number of rows at many cuts.
            let mut first = Build::new(eight)
                .text("S", width)
                .row(&[V::T(b"a")])
                .row(&[V::T(b"b")]);
            first.name = b"FIRST".to_vec();
            let mut second = Build::new(eight).number("N", "").row(&[V::N(1.0)]);
            second.name = b"SECOND".to_vec();
            let mut file = first.file();
            let begins = file.len();
            assert_eq!(begins % 80, 0);
            file.extend(second.member());
            let whole = read(&file);
            assert_eq!(whole.table.rows(), 2);
            assert_eq!(whole.facts.tables, ["FIRST", "SECOND"]);
            // The first table alone, and with the blanks that fill its last record.
            assert_eq!(read(&file[..begins]).table.rows(), 2);
            for end in begins + 1..begins + 80 {
                assert_eq!(
                    refused(&file[..end]),
                    SasError::Cut("table"),
                    "{eight} {width} {end}"
                );
            }
            // No cut anywhere gives a row the first table does not hold.
            for end in 0..file.len() {
                if let Ok(read) = xpt_read::read(&file[..end], None, None) {
                    assert!(read.table.rows() <= 2, "{eight} {width} {end}");
                }
            }
        }
    }
    // A piece that does not begin as that record does is what it was before: rows, where
    // it fills them, in a table that does not count its rows.
    let mut first = Build::new(false).text("S", 4).row(&[V::T(b"a")]);
    first.name = b"FIRST".to_vec();
    let mut file = first.file();
    file.extend(b"HEADER RECORD*******MEMBEX  ");
    assert_eq!(file.len() % 80, 28);
    assert_eq!(read(&file).table.rows(), 20 + 7);
}

#[test]
fn a_table_that_ends_before_its_rows_are_headed_is_cut() {
    for eight in [false, true] {
        let build = small(eight);
        let file = build.file();
        let described = 240 + 5 * 80;
        let heads = build.rows_at() - 80;
        assert_eq!(heads, described + 480);
        // Anywhere in the descriptions of the columns, and anywhere in the record that
        // heads the rows.
        for end in described..heads + 80 {
            assert_eq!(refused(&file[..end]), SasError::Cut("columns"), "{end}");
        }
        assert_eq!(read(&file[..heads + 80]).table.rows(), 0);
    }
}

#[test]
fn an_entry_of_the_list_gives_what_it_holds_and_leaves_the_rest() {
    let label = "A label of fifty characters, as long as this one..";
    let described = 240 + 5 * 80;
    let named = |file: &mut [u8], short: &[u8], long: &[u8]| {
        file[described + 8..described + 16].copy_from_slice(&wide(short, 8));
        file[described + 88..described + 120].copy_from_slice(&wide(long, 32));
    };
    for fuller in [false, true] {
        // The name an entry gives is the name of the column, whatever its description
        // says: R's `haven` reads it so.
        let mut build = Build::new(true)
            .column(b"FROM_THE_LIST", 8, false, (b"", (0, 0)), label.as_bytes())
            .row(&[V::N(1.0)]);
        build.fuller = fuller;
        let mut file = build.file();
        named(&mut file, b"SHORT", b"IN_THE_DESCRIPTION");
        assert_eq!(read(&file).table.names(), ["FROM_THE_LIST"], "{fuller}");
        // An entry with no name leaves the name of the description, and gives its label.
        let mut build = Build::new(true)
            .column(b"", 8, false, (b"", (0, 0)), label.as_bytes())
            .row(&[V::N(1.0)]);
        build.fuller = fuller;
        let mut file = build.file();
        named(&mut file, b"KEPT", b"KEPT_IN_THE_DESCRIPTION");
        let read = read(&file);
        assert_eq!(read.table.names(), ["KEPT_IN_THE_DESCRIPTION"], "{fuller}");
        assert_eq!(
            read.table
                .column("KEPT_IN_THE_DESCRIPTION")
                .unwrap()
                .metadata()
                .get(MetadataKey::Label),
            Some(label)
        );
    }
    // An entry with no label leaves the label of the description, and gives the name of
    // its format.
    let mut build = Build::new(true)
        .column(b"B", 8, false, (b"A_FORMAT_OF_THE_USER", (12, 3)), b"")
        .row(&[V::N(1.0)]);
    build.fuller = true;
    let mut file = build.file();
    file[described + 16..described + 56].copy_from_slice(&wide(b"A label of the description", 40));
    assert_eq!(
        shown(&read(&file)),
        "B: Float | Label A label of the description | Format A_FORMAT_OF_THE_USER12.3\n    1.0\n"
    );
    // An entry with no name of a format leaves that of the description.
    let mut build = Build::new(true)
        .column(b"B", 8, false, (b"DATE", (9, 0)), label.as_bytes())
        .row(&[V::N(1.0)]);
    build.fuller = true;
    let mut file = build.file();
    let listed = file.len() - 80 - 80 - build.long().len() + 80;
    assert_eq!(file[listed..listed + 8], [0, 1, 0, 1, 0, 50, 0, 4]);
    let mut without = file[..listed + 6].to_vec();
    without.extend([0, 0, 0, 3]);
    without.extend(b"B");
    without.extend(label.as_bytes());
    without.extend(b"INF");
    let entry = 10 + 1 + 50 + 3;
    without.resize(listed + 80, b' ');
    assert!(entry < 80);
    without.extend(&file[listed + 80..]);
    assert_eq!(without.len(), file.len());
    file = without;
    assert_eq!(
        shown(&read(&file)),
        format!("B: Date | Label {label} | Format DATE9.\n    day -3652\n")
    );
}

#[test]
fn the_label_of_a_table_is_forty_characters_at_the_most() {
    let label = "A label of a table, forty characters long";
    let label = &label[..40];
    for eight in [false, true] {
        let mut build = small(eight);
        build.label = label.as_bytes().to_vec();
        let read = read(&build.file());
        assert_eq!(read.facts.label, label);
        assert_eq!(shown(&read), SMALL);
    }
}

// ----- the numbers -----

#[test]
fn a_number_is_the_double_nearest_to_what_is_written() {
    let one = |eight: [u8; 8]| -> f64 {
        let build = Build::new(false).number("X", "").row(&[V::B(eight)]);
        let read = read(&build.file());
        match read.table.column("X").unwrap().get(0) {
            Some(Value::Float(value)) => value,
            Some(Value::Int(value)) => value as f64,
            other => panic!("{other:?}"),
        }
    };
    let b = |first: u8, fraction: u64| {
        let mut eight = fraction.to_be_bytes();
        assert_eq!(eight[0], 0);
        eight[0] = first;
        eight
    };
    // A double written exactly is read exactly.
    for value in [
        1.0,
        -1.0,
        0.1,
        -0.1,
        1.0 / 3.0,
        255.0,
        1e10,
        -2.25,
        f64::from_bits(0x3FF0_0000_0000_0001),
        f64::from_bits(0x3FFF_FFFF_FFFF_FFFF),
        9_007_199_254_740_993.0,
        7.2e75,
        5.4e-79,
        1e-70,
        123_456.789,
    ] {
        assert_eq!(one(ibm(value)).to_bits(), value.to_bits(), "{value}");
    }
    // One is 0x41 and a first digit of one.
    assert_eq!(ibm(1.0), [0x41, 0x10, 0, 0, 0, 0, 0, 0]);
    assert_eq!(ibm(-118.625), [0xC2, 0x76, 0xA0, 0, 0, 0, 0, 0]);
    // 56 bits with a first digit of eight: three bits more than a double holds. Eight and
    // a little: the double below, the double above, and at the half the even one.
    let eight = 0x0080_0000_0000_0000u64;
    let step = f64::EPSILON * 8.0;
    for (beyond, wanted) in [
        (0u64, 8.0),
        (1, 8.0),
        (3, 8.0),
        (4, 8.0),
        (5, 8.0 + step),
        (7, 8.0 + step),
        (8, 8.0 + step),
        (9, 8.0 + step),
        (11, 8.0 + step),
        (12, 8.0 + 2.0 * step),
        (13, 8.0 + 2.0 * step),
        (16, 8.0 + 2.0 * step),
        (20, 8.0 + 2.0 * step),
        (28, 8.0 + 4.0 * step),
    ] {
        assert_eq!(one(b(0x41, eight | beyond)), wanted, "{beyond}");
        assert_eq!(one(b(0xC1, eight | beyond)), -wanted, "{beyond}");
    }
    // A first digit of four has two bits more, of two one bit, of one none.
    let four = 0x0040_0000_0000_0000u64;
    let step = f64::EPSILON * 4.0;
    assert_eq!(one(b(0x41, four | 1)), 4.0);
    assert_eq!(one(b(0x41, four | 2)), 4.0);
    assert_eq!(one(b(0x41, four | 3)), 4.0 + step);
    assert_eq!(one(b(0x41, four | 6)), 4.0 + 2.0 * step);
    let two = 0x0020_0000_0000_0000u64;
    assert_eq!(one(b(0x41, two | 1)), 2.0);
    assert_eq!(one(b(0x41, two | 3)), 2.0 + 2.0 * f64::EPSILON * 2.0);
    let unit = 0x0010_0000_0000_0000u64;
    assert_eq!(one(b(0x41, unit | 1)), 1.0 + f64::EPSILON);
    // Every bit set rounds up to the power of sixteen.
    let all = 0x00FF_FFFF_FFFF_FFFFu64;
    assert_eq!(one(b(0x40, all)), 1.0);
    assert_eq!(one(b(0x41, all)), 16.0);
    // The greatest and the least the form writes are numbers a double holds.
    assert_eq!(one(b(0x7F, all)), 2f64.powi(252));
    assert_eq!(one(b(0xFF, all)), -(2f64.powi(252)));
    assert_eq!(
        one(b(0x7F, all - 7)),
        2f64.powi(252) * (1.0 - f64::EPSILON / 2.0)
    );
    assert_eq!(one(b(0x00, 1)), 2f64.powi(-312));
    assert_eq!(one(b(0x80, 1)), -(2f64.powi(-312)));
    assert_eq!(one(b(0x00, unit)), 2f64.powi(-260));
    // A first digit of nought is allowed.
    assert_eq!(one(b(0x42, 0x0000_1000_0000_0000)), 0.0625);
    assert_eq!(one(b(0x48, 1)), 2f64.powi(-24));
    assert_eq!(one(b(0x47, 0xFF)), 255.0 * 2f64.powi(-28));
    // Nought with a power is nought, where its first byte is not that of a missing value.
    for first in [
        0x00, 0x40, 0x80, 0x7F, 0x30, 0x2F, 0x5B, 0x60, 0x61, 0x7A, 0xC1,
    ] {
        let value = one(b(first, 0));
        assert!(value == 0.0 && value.is_sign_positive(), "{first}");
    }
}

#[test]
fn a_narrow_number_keeps_the_first_bytes() {
    for width in 2..=8usize {
        let mut build = Build::new(false).column(b"X", width, false, (b"", (0, 0)), b"");
        let values = [1.0, 255.0, -16.0, 4096.5, 0.0, 1.0 / 3.0];
        for value in values {
            build = build.row(&[V::N(value)]);
        }
        build = build.row(&[V::M(b'.')]).row(&[V::M(b'Q')]);
        let file = build.file();
        assert_eq!(build.row_length(), width);
        let read = read(&file);
        let column = read.table.column("X").unwrap();
        for (row, value) in values.iter().enumerate() {
            // What is left of the number when the bytes it leaves out are nought.
            let mut eight = ibm(*value);
            eight[width..].fill(0);
            let kept = if eight[1..].iter().all(|byte| *byte == 0) {
                0.0
            } else {
                let fraction = u64::from_be_bytes(eight) & 0x00FF_FFFF_FFFF_FFFF;
                let power = 4 * (i32::from(eight[0] & 0x7F) - 64) - 56;
                let size = fraction as f64 * 2f64.powi(power);
                if eight[0] & 0x80 != 0 { -size } else { size }
            };
            let got = match column.get(row) {
                Some(Value::Float(got)) => got,
                Some(Value::Int(got)) => got as f64,
                other => panic!("{width} {value} {other:?}"),
            };
            assert_eq!(got, kept, "{width} {value}");
            if width >= 4 && *value != 1.0 / 3.0 {
                assert_eq!(got, *value, "{width} {value}");
            }
        }
        assert_eq!(column.get(6), Some(Value::Na), "{width}");
        assert_eq!(column.get(7), Some(Value::Na), "{width}");
        assert_eq!(read.facts.met[0].special, 1, "{width}");
    }
    // A number of one byte could not be told from a missing value: one is `.A`.
    assert_eq!(ibm(1.0)[0], b'A');
    for width in [0usize, 1, 9, 16] {
        let build = Build::new(false).column(b"X", width, false, (b"", (0, 0)), b"");
        assert_eq!(
            damage(&build.file()),
            format!("the column X has a width it cannot have ({width} bytes)")
        );
    }
    let build = Build::new(false).column(b"S", 0, true, (b"", (0, 0)), b"");
    assert_eq!(
        damage(&build.file()),
        "the column S has a width it cannot have (0 bytes)"
    );
}

#[test]
fn the_missing_values_are_read_as_na_and_the_special_ones_kept() {
    let mut build = Build::new(false)
        .number("ALL", "")
        .number("SOME", "")
        .number("NONE", "")
        .number("NOT", "");
    let firsts: Vec<u8> = std::iter::once(b'_').chain(b'A'..=b'Z').collect();
    for (row, first) in firsts.iter().enumerate() {
        // A first byte of a missing value with anything after it is a number.
        let mut number = [0u8; 8];
        number[0] = *first;
        number[1 + row % 7] = 0x10;
        build = build.row(&[
            V::M(*first),
            V::M(b".C_."[row % 4]),
            V::M(b'.'),
            V::B(number),
        ]);
    }
    let read = read(&build.row(&[V::N(1.0); 4]).file());
    for name in ["ALL", "SOME", "NONE"] {
        let wanted: Vec<String> = (0..27)
            .map(|_| "NA".to_owned())
            .chain(["1".to_owned()])
            .collect();
        assert_eq!(cells(&read, name), wanted, "{name}");
    }
    let codes = |name: &str| {
        read.table
            .column(name)
            .unwrap()
            .metadata()
            .get(MetadataKey::MissingCodes)
            .map(str::to_owned)
    };
    let letters: Vec<String> = std::iter::once("\"._\"".to_owned())
        .chain((b'A'..=b'Z').map(|letter| format!("\".{}\"", char::from(letter))))
        .collect();
    assert_eq!(codes("ALL"), Some(format!("[{}]", letters.join(", "))));
    assert_eq!(codes("SOME").as_deref(), Some("[\"._\", \".C\"]"));
    assert_eq!(codes("NONE"), None);
    assert_eq!(codes("NOT"), None);
    assert!(cells(&read, "NOT").iter().all(|cell| cell != "NA"));
    let special = |count: usize| Met {
        special: count,
        ..Met::default()
    };
    assert_eq!(
        read.facts.met,
        [special(27), special(14), special(0), special(0)]
    );
    // A small letter, and the characters beside the capitals, are no missing values.
    for first in *b"az@[-/^`" {
        let build = Build::new(false).number("X", "").row(&[V::M(first)]);
        assert_eq!(cells(&read_of(&build), "X"), ["0"], "{first}");
    }
}

fn read_of(build: &Build) -> Read {
    read(&build.file())
}

#[test]
fn a_number_is_read_by_the_name_of_its_format() {
    let build = Build::new(false)
        .number("DAY", "DATE")
        .number("MONTH", "MONYY")
        .number("QUARTER", "YYQ")
        .number("WHEN", "DATETIME")
        .number("SPAN", "TIME")
        .number("WEEK", "WEEKU")
        .number("PLAIN", "BEST")
        .number("OWN", "MYFMT")
        .row(&[
            V::N(3653.0),
            V::N(3653.0 + 31.0),
            V::N(3653.0 + 90.0),
            V::N(3653.0 * 86400.0 + 1.5),
            V::N(3661.25),
            V::N(3654.0),
            V::N(2.5),
            V::N(3.0),
        ])
        .row(&[
            V::N(0.5),
            V::N(14.0),
            V::N(1e12),
            V::N(1e18),
            V::N(1e15),
            V::M(b'A'),
            V::M(b'.'),
            V::M(b'Z'),
        ]);
    assert_eq!(
        shown(&read_of(&build)),
        concat!(
            "DAY: Date | Format DATE.\n    day 0 day -3653\n",
            "    Met { special: 0, beyond: 0, not_whole: 1, week_as_day: false }\n",
            "MONTH: Opaque(Period(Month)) | Format MONYY.\n    period 1 period -120\n",
            "    Met { special: 0, beyond: 0, not_whole: 1, week_as_day: false }\n",
            "QUARTER: Opaque(Period(Quarter)) | Format YYQ.\n    period 1 NA\n",
            "    Met { special: 0, beyond: 1, not_whole: 0, week_as_day: false }\n",
            "WHEN: DateTime | Format DATETIME.\n    at 1500000 NA\n",
            "    Met { special: 0, beyond: 1, not_whole: 0, week_as_day: false }\n",
            "SPAN: Opaque(Duration) | Format TIME.\n    span 3661250000 NA\n",
            "    Met { special: 0, beyond: 1, not_whole: 0, week_as_day: false }\n",
            "WEEK: Date | MissingCodes [\".A\"] | Format WEEKU.\n    day 1 NA\n",
            "    Met { special: 1, beyond: 0, not_whole: 0, week_as_day: true }\n",
            "PLAIN: Float | Format BEST.\n    2.5 NA\n",
            "OWN: Int | MissingCodes [\".Z\"] | Format MYFMT.\n    3 NA\n",
            "    Met { special: 1, beyond: 0, not_whole: 0, week_as_day: false }\n",
        )
    );
    // A number shown with decimals is a Float though every value is whole.
    let build = Build::new(false)
        .column(b"X", 8, false, (b"", (8, 2)), b"")
        .column(b"Y", 8, false, (b"", (8, 0)), b"")
        .row(&[V::N(1.0), V::N(1.0)]);
    assert_eq!(
        shown(&read_of(&build)),
        "X: Float | Format 8.2\n    1.0\nY: Int | Format 8.\n    1\n"
    );
}

// ----- the text -----

#[test]
fn the_text_is_utf_8_where_all_of_it_is_and_windows_1252_otherwise() {
    let utf8 = "café €".as_bytes();
    let latin = b"caf\xE9 \x80";
    for (label, name, cell, wanted, encoding) in [
        (&b"plain"[..], &b"T"[..], &b"abc"[..], "abc", "utf-8"),
        (utf8, b"T", utf8, "café €", "utf-8"),
        (latin, b"T", b"abc", "abc", "windows-1252"),
        (b"plain", latin, b"abc", "abc", "windows-1252"),
        (b"plain", b"T", latin, "café €", "windows-1252"),
        // One text that is not UTF-8 makes the whole file Windows-1252.
        (utf8, b"T", latin, "café €", "windows-1252"),
    ] {
        let mut build = Build::new(false)
            .column(b"S", 10, true, (b"", (0, 0)), label)
            .column(b"U", 10, true, (b"", (0, 0)), b"")
            .row(&[V::T(cell), V::T(b"x")]);
        build.name = name.to_vec();
        let read = read(&build.file());
        assert_eq!(read.facts.encoding.as_deref(), Some(encoding));
        assert_eq!(cells(&read, "S"), [format!("{wanted:?}")]);
    }
    // Every text of the file is looked at: the name of a column, the name of its format
    // and the label of the table too.
    for which in 0..3 {
        let name = if which == 0 { &b"N\xE9"[..] } else { b"N" };
        let format = if which == 1 { &b"$F\xE9"[..] } else { b"$F" };
        let mut build = Build::new(false)
            .column(name, 10, true, (format, (0, 0)), b"")
            .row(&[V::T(b"abc")]);
        if which == 2 {
            build.label = latin.to_vec();
        }
        let read = read(&build.file());
        assert_eq!(
            read.facts.encoding.as_deref(),
            Some("windows-1252"),
            "{which}"
        );
        assert_eq!(
            read.table.names(),
            [if which == 0 { "N\u{e9}" } else { "N" }]
        );
        assert_eq!(
            read.table
                .columns()
                .next()
                .unwrap()
                .1
                .metadata()
                .get(MetadataKey::Format),
            Some(if which == 1 { "$F\u{e9}." } else { "$F." })
        );
        assert_eq!(
            read.facts.label,
            if which == 2 { "caf\u{e9} \u{20ac}" } else { "" }
        );
    }
    // A text cut in the middle of a character of UTF-8 is not UTF-8.
    let build = Build::new(false)
        .text("S", 4)
        .row(&[V::T(&"café".as_bytes()[..4])]);
    let read = read(&build.file());
    assert_eq!(read.facts.encoding.as_deref(), Some("windows-1252"));
    assert_eq!(cells(&read, "S"), ["\"caf\u{c3}\""]);
    // The caller's decoder reads every text, and no encoding is said.
    let build = Build::new(false)
        .column(b"S", 4, true, (b"F\xE9", (0, 0)), b"L\xE9")
        .row(&[V::T(b"\xE9")]);
    let upper = |bytes: &[u8]| -> Option<String> {
        if bytes.contains(&b'!') {
            return None;
        }
        Some(
            bytes
                .iter()
                .map(|byte| {
                    if *byte == 0xE9 {
                        'E'
                    } else {
                        char::from(*byte)
                    }
                })
                .collect(),
        )
    };
    let read = xpt_read::read(&build.file(), None, Some(&upper)).unwrap();
    assert_eq!(read.facts.encoding, None);
    assert_eq!(
        shown_of(&read),
        "S: Str | Label LE | Format FE.\n    \"E\"\n"
    );
    // A text the decoder refuses is named by its place.
    let place = |build: &Build| match xpt_read::read(&build.file(), None, Some(&upper)) {
        Err(SasError::Text(place)) => place,
        other => panic!("{other:?}"),
    };
    let mut build = Build::new(false)
        .text("S", 4)
        .row(&[V::T(b"a")])
        .row(&[V::T(b"!")]);
    assert_eq!(
        place(&build),
        Place::Value {
            column: "S".to_owned(),
            row: 1
        }
    );
    build.rows.pop();
    build.name = b"!".to_vec();
    assert_eq!(place(&build), Place::TableName);
    build.name = b"T".to_vec();
    build.label = b"!".to_vec();
    assert_eq!(place(&build), Place::TableLabel);
    build.label.clear();
    build.columns[0].label = b"!".to_vec();
    assert_eq!(place(&build), Place::Label("S".to_owned()));
    build.columns[0].label.clear();
    build.columns[0].format = b"!".to_vec();
    assert_eq!(place(&build), Place::Format("S".to_owned()));
    build.columns[0].format.clear();
    build = build.text("!", 1);
    build.rows[0].push(b' ');
    assert_eq!(place(&build), Place::Name(1));
}

fn shown_of(read: &Read) -> String {
    shown(read)
}

#[test]
fn a_text_loses_the_blanks_and_the_empty_bytes_at_its_end_only() {
    let build = Build::new(false)
        .text("S", 8)
        .row(&[V::T(b"  a b  ")])
        .row(&[V::T(b"a\0b\0\0")])
        .row(&[V::T(b"\0\0")])
        .row(&[V::T(b" \0 \0")])
        .row(&[V::T(b"x")]);
    assert_eq!(
        cells(&read_of(&build), "S"),
        ["\"  a b\"", "\"a\\0b\"", "\"\"", "\"\"", "\"x\""]
    );
}

// ----- the rows -----

#[test]
fn a_file_of_version_5_has_the_rows_its_records_hold() {
    // Rows of 8 bytes: ten to a record.
    for count in [0usize, 1, 9, 10, 11, 20, 25] {
        let mut build = Build::new(false).number("X", "");
        for row in 0..count {
            build = build.row(&[V::N(row as f64)]);
        }
        let read = read(&build.file());
        let wanted: Vec<String> = (0..count).map(|row| row.to_string()).collect();
        assert_eq!(cells(&read, "X"), wanted, "{count}");
    }
    // A row longer than a record runs over records.
    let long = "y".repeat(200);
    let mut build = Build::new(false).text("S", 200).number("X", "");
    for row in 0..5 {
        build = build.row(&[V::T(&long.as_bytes()[..40 * row]), V::N(row as f64)]);
    }
    let read = read(&build.file());
    assert_eq!(cells(&read, "X"), ["0", "1", "2", "3", "4"]);
    assert_eq!(cells(&read, "S")[4], format!("{:?}", &long[..160]));
}

#[test]
fn the_empty_rows_that_the_last_record_could_be_filled_with_are_not_rows() {
    let table = |rows: &[&[u8]]| {
        let mut build = Build::new(false).text("A", 5).text("B", 3);
        for row in rows {
            build = build.row(&[V::T(row), V::T(b"")]);
        }
        build
    };
    let texts = |build: &Build| cells(&read_of(build), "A");
    // Empty rows among the others are rows; those at the end are not.
    assert_eq!(
        texts(&table(&[b"one", b"", b"three", b"", b""])),
        ["\"one\"", "\"\"", "\"three\""]
    );
    // A whole record of rows: nothing fills it, and still the empty rows at its end
    // cannot be told from blanks, but for the first row of the record.
    let rows: Vec<&[u8]> = vec![b""; 10];
    assert_eq!(texts(&table(&rows)).len(), 1);
    let mut rows: Vec<&[u8]> = vec![b"x"; 10];
    rows.extend([&b""[..]; 10]);
    assert_eq!(texts(&table(&rows)).len(), 11);
    // Rows of 80 bytes and more are never taken for blanks.
    for width in [80usize, 81, 200] {
        let mut build = Build::new(false).text("S", width);
        build = build.row(&[V::T(b"x")]).row(&[V::T(b"")]).row(&[V::T(b"")]);
        assert_eq!(read_of(&build).table.rows(), 3, "{width}");
    }
    // Rows of 79 bytes: three of them leave three bytes to fill, so the third is a row
    // though it is empty. Seventy-nine of them leave 79 bytes, which may be a row or not.
    let build = Build::new(false)
        .text("S", 79)
        .row(&[V::T(b"x")])
        .row(&[V::T(b"")])
        .row(&[V::T(b"")]);
    assert_eq!(read_of(&build).table.rows(), 3);
    let mut build = Build::new(false).text("S", 79);
    for _ in 0..79 {
        build = build.row(&[V::T(b"x")]);
    }
    assert_eq!(build.file().len() - build.rows_at(), 79 * 80);
    assert_eq!(read_of(&build).table.rows(), 79);
    build = build.row(&[V::T(b"")]);
    assert_eq!(build.file().len() - build.rows_at(), 79 * 80);
    assert_eq!(read_of(&build).table.rows(), 79);
    // A row of numbers that is all blanks at the end is filling as well.
    let mut build = Build::new(false).number("X", "").row(&[V::N(1.0)]);
    build.rows.push(vec![b' '; 8]);
    assert_eq!(cells(&read_of(&build), "X"), ["1"]);
    // What is left after the last whole row is blanks, or the file is cut.
    let build = Build::new(false)
        .text("S", 30)
        .row(&[V::T(b"x")])
        .row(&[V::T(b"y")]);
    let mut file = build.file();
    assert_eq!(file.len() - build.rows_at(), 80);
    assert_eq!(read(&file).table.rows(), 2);
    *file.last_mut().unwrap() = b'z';
    assert_eq!(refused(&file), SasError::Cut("rows"));
    // A file that ends with its last row, with no blanks to fill the record, is read.
    let file = build.file();
    assert_eq!(read(&file[..build.rows_at() + 60]).table.rows(), 2);
    assert_eq!(read(&file[..build.rows_at() + 61]).table.rows(), 2);
    assert_eq!(read(&file[..build.rows_at() + 30]).table.rows(), 1);
    assert_eq!(
        refused(&file[..build.rows_at() + 59]),
        SasError::Cut("rows")
    );
    assert_eq!(
        refused(&file[..build.rows_at() + 31]),
        SasError::Cut("rows")
    );
}

#[test]
fn a_file_that_says_how_many_rows_it_has_is_held_to_it() {
    let table = |said: usize| {
        let mut build = Build::new(true).text("A", 5).text("B", 3);
        for row in [&b"one"[..], b"", b"three", b"", b""] {
            build = build.row(&[V::T(row), V::T(b"")]);
        }
        build.said = Some(said);
        build
    };
    // The empty rows at the end are rows where the file counts them.
    assert_eq!(read_of(&table(5)).table.rows(), 5);
    assert_eq!(read_of(&table(3)).table.rows(), 3);
    // And the blanks that fill the record may be counted as rows, since nothing tells
    // them from rows.
    assert_eq!(read_of(&table(10)).table.rows(), 10);
    assert_eq!(
        damage(&table(11).file()),
        "the file says it has 11 rows and holds 3"
    );
    assert_eq!(
        damage(&table(2).file()),
        "the file says it has 2 rows and holds 3"
    );
    assert_eq!(
        damage(&table(0).file()),
        "the file says it has 0 rows and holds 3"
    );
    // No rows said and none held.
    let mut build = Build::new(true).text("A", 5);
    build.said = Some(0);
    assert_eq!(read_of(&build).table.rows(), 0);
    // A table with no columns has no rows.
    let mut build = Build::new(true);
    build.said = Some(0);
    assert_eq!(read_of(&build).table.rows(), 0);
    build.said = Some(2);
    assert_eq!(
        damage(&build.file()),
        "the file says it has 2 rows and holds 0"
    );
    // A number written without blanks before it is no number of rows: a file of version
    // 5 writes thirty noughts there.
    let build = table(5);
    let mut file = build.file();
    let at = build.rows_at() - 80 + 48;
    assert_eq!(&file[at..at + 15], b"              5");
    file[at..at + 15].copy_from_slice(b"000000000000005");
    assert_eq!(read(&file).table.rows(), 3);
    file[at..at + 15].copy_from_slice(b"            x 5");
    assert_eq!(read(&file).table.rows(), 3);
    file[at..at + 15].copy_from_slice(b"5              ");
    assert_eq!(read(&file).table.rows(), 3);
}

// ----- what is refused -----

#[test]
fn a_file_that_is_not_as_the_format_lays_it_out_is_refused() {
    let file = small(false).file();
    let with = |at: usize, bytes: &[u8]| {
        let mut other = file.clone();
        other[at..at + bytes.len()].copy_from_slice(bytes);
        other
    };
    // The library alone.
    assert_eq!(damage(&file[..240]), "the file holds no table");
    assert_eq!(refused(&file[..239]), SasError::Cut("header"));
    assert_eq!(refused(&file[..80]), SasError::Cut("header"));
    assert_eq!(refused(&file[..241]), SasError::Cut("table"));
    // The records of a table, each in its place.
    assert_eq!(
        damage(&with(240 + 20, b"MEMBRE  ")),
        "the record that begins a table is not there"
    );
    assert_eq!(
        damage(&with(240, b"header")),
        "the record that begins a table is not there"
    );
    assert_eq!(
        damage(&with(320 + 20, b"DSCRPTX ")),
        "the record that begins the description of a table is not there"
    );
    assert_eq!(
        damage(&with(560 + 20, b"NAMESTX ")),
        "the record that says how many columns a table has is not there"
    );
    // The length of the description of a column.
    for (text, said) in [
        (&b"00141"[..], 141),
        (b"00000", 0),
        (b"0014x", 0),
        (b"00139", 139),
        (b"10140", 10140),
    ] {
        assert_eq!(
            damage(&with(240 + 48 + 25, text)),
            format!("the description of a column has a length that is not known ({said} bytes)")
        );
    }
    // The kind of a column.
    for kind in [0u16, 3, 256, 513] {
        let mut build = small(false);
        build.columns[1].kind = Some(kind);
        assert_eq!(
            damage(&build.file()),
            format!("a column is of a kind that is not known (number {kind})")
        );
    }
    // Two columns of one name.
    let build = Build::new(false).number("X", "").number("X", "");
    assert_eq!(
        refused(&build.file()),
        SasError::RepeatedName("X".to_owned())
    );
    // The record that heads the rows.
    let build = small(false);
    let at = build.rows_at() - 80;
    assert_eq!(
        damage(&with(at + 20, b"OBX     ")),
        "the number of columns the file gives does not lead to its rows"
    );
    // The parts of the two records that describe the table are not held to anything.
    let read_with = |at: usize, bytes: &[u8]| shown(&read(&with(at, bytes)));
    assert_eq!(read_with(400, b"XXX     "), SMALL);
    assert_eq!(read_with(400 + 16, b"XXXXXXXX"), SMALL);
}

#[test]
fn a_file_cut_short_at_any_byte_is_refused() {
    for eight in [false, true] {
        let mut build = small(eight);
        build.columns[0].label =
            b"A label of more than forty characters, to bring the list in".to_vec();
        let file = build.file();
        let rows = build.rows_at();
        for end in 0..rows {
            match xpt_read::read(&file[..end], None, None) {
                Err(_) => {}
                Ok(_) => panic!("{eight} {end}"),
            }
        }
        // Among the rows a cut is a refusal, or fewer rows where it falls between two.
        for end in rows..file.len() {
            if let Ok(read) = xpt_read::read(&file[..end], None, None) {
                assert!(read.table.rows() <= 3, "{eight} {end}");
                assert_eq!(
                    read.table.rows(),
                    ((end - rows) / 17).min(3),
                    "{eight} {end}"
                );
            }
        }
    }
}

#[test]
fn a_file_with_any_byte_changed_is_refused_or_read() {
    for eight in [false, true] {
        let mut build = small(eight);
        build.columns[0].label =
            b"A label of more than forty characters, to bring the list in".to_vec();
        build.said = eight.then_some(3);
        let file = build.file();
        for at in 0..file.len() {
            for with in [0x00, 0x01, 0x20, 0x30, 0x7F, 0x80, 0xFF] {
                let mut other = file.clone();
                other[at] = with;
                let _ = xpt_read::read(&other, None, None);
                let _ = xpt_read::schema(&other, None, None);
            }
        }
    }
}

// ----- the reference files -----

fn reference(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/reference/xpt")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn one_table_written_four_ways_is_read_alike() {
    let first = read(&reference("built.xpt"));
    let plain = read(&reference("built_136.xpt"));
    let six = read(&reference("built_8_six.xpt"));
    assert_eq!(first.table.rows(), 12);
    assert_eq!(first.table.columns().count(), 25);
    assert_eq!(first.facts.encoding.as_deref(), Some("windows-1252"));
    assert_eq!(plain.facts.encoding.as_deref(), Some("utf-8"));
    // But for the one text with an accent, the tables of version 5 are one table.
    let without = |shown: String| shown.replace("café", "cafe");
    assert_eq!(without(shown(&first)), shown(&plain));
    // The file of version 8 with its long formats differs in those alone.
    let with_formats = shown(&plain)
        .replace("X: Float | Label A number | Format F8.2", "X: Float | Label A label of more than forty characters beside a long format, all told | Format A_FORMAT_OF_THE_USER8.2")
        .replace("Format $12.", "Format $A_FORMAT_OF_TEXT12.")
        .replace("TAG: Int | Label Each kind of missing value", "TAG: Int | Label A third label of more than forty characters, with no long format");
    assert_eq!(shown(&six), with_formats);
    assert_eq!(six.facts.version, 8);
}

// ----- properties -----

fn property_cases(usual: u32) -> u32 {
    let multiplier = std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|text| text.parse::<u32>().ok())
        .unwrap_or(1);
    usual.saturating_mul(multiplier)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(256)))]

    /// Any damage to a file is a refusal or a table; never a stop.
    #[test]
    fn a_damaged_file_is_refused_or_read(
        eight in any::<bool>(),
        changes in prop::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 1..6),
        cut in prop::option::of(any::<prop::sample::Index>()),
    ) {
        let mut build = small(eight);
        build.columns[2].label = b"A label of more than forty characters, to bring the list in".to_vec();
        let mut file = build.file();
        for (at, with) in changes {
            let at = at.index(file.len());
            file[at] = with;
        }
        if let Some(cut) = cut {
            file.truncate(cut.index(file.len() + 1));
        }
        if let Ok(read) = xpt_read::read(&file, None, None) {
            for (_, column) in read.table.columns() {
                prop_assert_eq!(column.len(), read.table.rows());
            }
        }
    }

    /// A double written is the double read, whatever its size, in a column of eight bytes;
    /// and a table of numbers and texts is read back as it was written.
    #[test]
    fn what_is_written_is_read_back(
        eight in any::<bool>(),
        size in prop::sample::select(vec![136usize, 140]),
        rows in prop::collection::vec(
            (
                prop::option::weighted(0.9, (any::<i64>(), -250i32..196)),
                "[a-z0-9 é€]{0,6}",
                0u8..28,
            ),
            0..40,
        ),
    ) {
        let mut build = Build::new(eight)
            .number("X", "BEST")
            .text("S", 20)
            .number("M", "");
        build.size = size;
        let mut wanted_x = Vec::new();
        let mut wanted_s = Vec::new();
        let mut wanted_m = Vec::new();
        for (number, text, missing) in &rows {
            // A double of any 53 bits and of a power inside what the form holds.
            let value = number.map(|(mantissa, power)| (mantissa >> 11) as f64 * 2f64.powi(power));
            let first = match missing {
                0 => b'.',
                1 => b'_',
                letter => b'A' + letter - 2,
            };
            build = build.row(&[
                value.map_or(V::M(b'.'), V::N),
                V::T(text.as_bytes()),
                V::M(first),
            ]);
            wanted_x.push(value.map_or("NA".to_owned(), |value| format!("{value:?}")));
            wanted_s.push(format!("{:?}", text.trim_end_matches(' ')));
            wanted_m.push("NA".to_owned());
        }
        // The last row is not empty, so that no row is taken for the blanks at the end.
        build = build.row(&[V::N(0.5), V::T(b"end"), V::N(1.0)]);
        wanted_x.push("0.5".to_owned());
        wanted_s.push("\"end\"".to_owned());
        wanted_m.push("1".to_owned());
        let read = xpt_read::read(&build.file(), None, None).unwrap();
        prop_assert_eq!(cells(&read, "X"), wanted_x);
        prop_assert_eq!(cells(&read, "S"), wanted_s);
        prop_assert_eq!(cells(&read, "M"), wanted_m);
        let special = rows.iter().filter(|(_, _, missing)| *missing > 0).count();
        prop_assert_eq!(read.facts.met[2].special, special);
    }
}
