//! SAS data files read by the kernel (release 0.12.0, step 9a; Language Reference, sections
//! 4.3 and 6.1; testing handbook, section 1.1, "Storage round trips").
//!
//! Small files are laid out here byte by byte, as the format describes them and without the
//! reader, in 32 bits and in 64 and in either order of bytes, and each reading is held to
//! what was laid out: the types the formats give, the numbers that are whole, the special
//! missing values, the encodings, every command of the two packings, and where on its pages
//! a file keeps its rows. Then come the files that are not as the format lays them out, each
//! refused in its own words. The files of `tests/reference/sas/`, which hold one table
//! written seven ways, are held to one another; the tests of `import` hold them to their
//! descriptions and to what R reads. The last tests are of files that are not whole: one cut
//! short at any byte, or with any one byte changed, is refused or read, and never stops the
//! engine.

use proptest::prelude::*;
use std::fmt::Write as _;
use zeff_columns::sas_read::{self, Met, Packing, Place, Read, SasError};
use zeff_columns::{ColumnType, Frequency, MetadataKey, Opaque, Value};

// ----- a file laid out by hand -----

/// How a file writes its numbers: in 64 bits or 32, the most significant byte first or
/// last, and with four bytes more in its header or without.
#[derive(Clone, Copy)]
struct Lay {
    wide: bool,
    big: bool,
    gap: usize,
}

const SMALL: Lay = Lay {
    wide: false,
    big: false,
    gap: 0,
};

/// The four ways a file writes its numbers.
const LAYS: [Lay; 4] = [
    SMALL,
    Lay {
        wide: true,
        big: false,
        gap: 4,
    },
    Lay {
        wide: false,
        big: true,
        gap: 4,
    },
    Lay {
        wide: true,
        big: true,
        gap: 0,
    },
];

impl Lay {
    fn word(self) -> usize {
        if self.wide { 8 } else { 4 }
    }

    /// A whole number in `size` bytes.
    fn int(self, value: u64, size: usize) -> Vec<u8> {
        let mut bytes = value.to_be_bytes()[8 - size..].to_vec();
        if !self.big {
            bytes.reverse();
        }
        bytes
    }

    /// The number a subheader begins with, its sign carried to 64 bits.
    fn signature(self, value: u32) -> Vec<u8> {
        self.int(i64::from(value as i32) as u64, self.word())
    }

    /// A number given by its eight bytes, the most significant first, in the bytes a column
    /// of this width keeps.
    fn stored(self, eight: [u8; 8], width: usize) -> Vec<u8> {
        let mut bytes = eight[..width].to_vec();
        if !self.big {
            bytes.reverse();
        }
        bytes
    }

    /// Where a text stands, as six bytes.
    fn reference(self, (block, at, length): (u16, u16, u16)) -> Vec<u8> {
        [block, at, length]
            .iter()
            .flat_map(|part| self.int(u64::from(*part), 2))
            .collect()
    }
}

/// A value of a row.
#[derive(Clone, Copy)]
enum V<'a> {
    N(f64),
    /// A number by its eight bytes, the most significant first.
    B([u8; 8]),
    T(&'a [u8]),
}

/// The missing value of SAS: `.`.
const MISSING: V<'static> = V::B([0xFF, 0xFF, 0xFE, 0, 0, 0, 0, 0]);

/// A missing number with this byte third from its most significant.
fn missing(third: u8) -> V<'static> {
    V::B([0xFF, 0xFF, third, 0, 0, 0, 0, 0])
}

struct Col {
    name: Vec<u8>,
    width: usize,
    text: bool,
    format: Vec<u8>,
    shown: (u16, u16),
    label: Vec<u8>,
}

/// A file as it is laid out.
struct Build {
    lay: Lay,
    page: usize,
    /// The number the file gives its encoding by.
    code: u8,
    label: Vec<u8>,
    /// The name of the packing, or nothing.
    packing: &'static [u8],
    columns: Vec<Col>,
    /// The rows written plainly.
    rows: Vec<Vec<u8>>,
    /// Subheaders after those of the description: their bytes, how they are packed and
    /// their kind.
    subs: Vec<(Vec<u8>, u8, u8)>,
    /// How many of `subs` are rows.
    sub_rows: u64,
    /// Whole pages put between the first page and the pages of rows.
    between: Vec<Vec<u8>>,
    /// The formats and labels stand on a page of their own, after the rows.
    formats_last: bool,
    /// The number of rows the file says it has, where that is not the number it holds.
    said: Option<u64>,
    /// The number of columns the file says it has, where that is not the number it names.
    said_columns: Option<u64>,
    /// Bits more in the kind of the first page.
    first_kind: u16,
}

impl Build {
    fn new(lay: Lay) -> Build {
        Build {
            lay,
            page: 4096,
            code: 20,
            label: Vec::new(),
            packing: b"",
            columns: Vec::new(),
            rows: Vec::new(),
            subs: Vec::new(),
            sub_rows: 0,
            between: Vec::new(),
            formats_last: false,
            said: None,
            said_columns: None,
            first_kind: 0,
        }
    }

    fn column(
        mut self,
        name: &[u8],
        width: usize,
        text: bool,
        (format, shown): (&[u8], (u16, u16)),
        label: &[u8],
    ) -> Build {
        self.columns.push(Col {
            name: name.to_vec(),
            width,
            text,
            format: format.to_vec(),
            shown,
            label: label.to_vec(),
        });
        self
    }

    /// A number of eight bytes with this format.
    fn number(self, name: &str, format: &str) -> Build {
        self.column(name.as_bytes(), 8, false, (format.as_bytes(), (0, 0)), b"")
    }

    /// A text of this width.
    fn text(self, name: &str, width: usize) -> Build {
        self.column(name.as_bytes(), width, true, (b"", (0, 0)), b"")
    }

    fn row_length(&self) -> usize {
        self.columns.iter().map(|column| column.width).sum()
    }

    /// The bytes of a row.
    fn bytes_of(&self, values: &[V<'_>]) -> Vec<u8> {
        assert_eq!(values.len(), self.columns.len());
        let mut row = Vec::new();
        for (column, value) in self.columns.iter().zip(values) {
            match value {
                V::N(number) => row.extend(self.lay.stored(number.to_be_bytes(), column.width)),
                V::B(eight) => row.extend(self.lay.stored(*eight, column.width)),
                V::T(text) => {
                    assert!(text.len() <= column.width);
                    row.extend(*text);
                    row.resize(row.len() + column.width - text.len(), b' ');
                }
            }
        }
        row
    }

    fn row(mut self, values: &[V<'_>]) -> Build {
        let row = self.bytes_of(values);
        self.rows.push(row);
        self
    }

    /// A row as a subheader of its own: packed (4) or as it is (0).
    fn row_sub(mut self, bytes: Vec<u8>, packed: u8) -> Build {
        self.subs.push((bytes, packed, 1));
        self.sub_rows += 1;
        self
    }

    /// One page: its kind, its subheaders from its end backwards with their places at its
    /// start, and then rows. A subheader of the kind 255 is one cut short, which ends a
    /// list.
    fn page_of(&self, kind: u16, subs: &[(Vec<u8>, u8, u8)], rows: &[Vec<u8>]) -> Vec<u8> {
        let lay = self.lay;
        let word = lay.word();
        let (before, pointer) = if lay.wide { (32, 24) } else { (16, 12) };
        let mut page = vec![0u8; self.page];
        let mut end = self.page;
        let mut at = before + 8;
        for (data, packed, kind) in subs {
            end -= data.len().next_multiple_of(4);
            page[end..end + data.len()].copy_from_slice(data);
            let mut place = lay.int(end as u64, word);
            place.extend(lay.int(data.len() as u64, word));
            place.extend([*packed, *kind]);
            page[at..at + place.len()].copy_from_slice(&place);
            at += pointer;
        }
        let blocks = subs.len() + rows.len();
        let mut head = lay.int(u64::from(kind), 2);
        head.extend(lay.int(blocks as u64, 2));
        head.extend(lay.int(subs.len() as u64, 2));
        page[before..before + 6].copy_from_slice(&head);
        assert!(at <= end, "the page is too small for its subheaders");
        at += at % 8;
        for row in rows {
            assert!(at + row.len() <= end, "the page is too small for its rows");
            page[at..at + row.len()].copy_from_slice(row);
            at += row.len();
        }
        page
    }

    /// The subheaders of the description, without those of the formats, and those of the
    /// formats.
    #[allow(clippy::type_complexity)]
    fn described(&self, mixed: usize) -> (Vec<(Vec<u8>, u8, u8)>, Vec<(Vec<u8>, u8, u8)>) {
        let lay = self.lay;
        let word = lay.word();
        // The text: the name of the packing, eight blanks, the step that made the file, and
        // then what the columns point at.
        let mut text = Vec::new();
        text.extend(if self.packing.is_empty() {
            b"        "
        } else {
            self.packing
        });
        text.extend(b"        DATASTEP");
        let mut place = |what: &[u8]| -> (u16, u16, u16) {
            if what.is_empty() {
                return (0, 0, 0);
            }
            text.resize(text.len().next_multiple_of(4), 0);
            let at = 12 + text.len();
            text.extend(what);
            (0, at as u16, what.len() as u16)
        };
        let label = place(&self.label);
        let placed: Vec<_> = self
            .columns
            .iter()
            .map(|c| (place(&c.name), place(&c.format), place(&c.label)))
            .collect();
        text.resize(text.len().next_multiple_of(4), 0);

        let mut size = vec![0u8; if lay.wide { 808 } else { 480 }];
        let mut put =
            |at: usize, bytes: Vec<u8>| size[at..at + bytes.len()].copy_from_slice(&bytes);
        put(0, lay.signature(0xF7F7_F7F7));
        put(5 * word, lay.int(self.row_length() as u64, word));
        let rows = self.rows.len() as u64 + self.sub_rows;
        put(6 * word, lay.int(self.said.unwrap_or(rows), word));
        put(9 * word, lay.int(self.columns.len() as u64, word));
        put(15 * word, lay.int(mixed as u64, word));
        let (label_at, packing_at) = if lay.wide { (678, 690) } else { (350, 362) };
        put(label_at, lay.reference(label));
        if !self.packing.is_empty() {
            put(packing_at, lay.reference((0, 12, 8)));
        }

        let mut columns = lay.signature(0xF6F6_F6F6);
        let count = self.said_columns.unwrap_or(self.columns.len() as u64);
        columns.extend(lay.int(count, word));
        columns.extend(lay.int(0, word));

        // A subheader of the kind a row has carries its own length.
        let carried = |signature: u32, content: Vec<u8>, after: usize| {
            let total = word + 2 + content.len() + after;
            let mut sub = lay.signature(signature);
            sub.extend(lay.int((total - 4 - 2 * word) as u64, 2));
            sub.extend(content);
            sub.resize(total, 0);
            sub
        };
        let mut blocks = vec![0u8; 10];
        blocks.extend(&text);
        let mut names = vec![0u8; 6];
        let mut attributes = vec![0u8; 6];
        let mut at = 0;
        for (column, (name, _, _)) in self.columns.iter().zip(&placed) {
            names.extend(lay.reference(*name));
            names.extend([0, 0]);
            attributes.extend(lay.int(at as u64, word));
            attributes.extend(lay.int(column.width as u64, 4));
            attributes.extend(lay.int(if column.text { 0x0400 } else { 0x0800 }, 2));
            attributes.extend([if column.text { 2 } else { 1 }, 0]);
            at += column.width;
        }
        let mut subs = vec![
            (size, 0, 0),
            (columns, 0, 0),
            // The counts of the subheaders, which no reader needs.
            (
                [lay.signature(0xFFFF_FC00), vec![0; 300 - word]].concat(),
                0,
                0,
            ),
            (carried(0xFFFF_FFFD, blocks, 0), 0, 1),
            (carried(0xFFFF_FFFF, names, word + 4), 0, 1),
            (carried(0xFFFF_FFFC, attributes, word + 4), 0, 1),
            // The list of the columns, which no reader needs.
            (carried(0xFFFF_FFFE, vec![0; 30], 0), 0, 1),
        ];
        let mut formats = Vec::new();
        for (column, (_, format, label)) in self.columns.iter().zip(&placed) {
            let mut sub = vec![0u8; if lay.wide { 64 } else { 52 }];
            let mut put =
                |at: usize, bytes: Vec<u8>| sub[at..at + bytes.len()].copy_from_slice(&bytes);
            put(0, lay.signature(0xFFFF_FBFE));
            put(3 * word, lay.int(u64::from(column.shown.0), 2));
            put(3 * word + 2, lay.int(u64::from(column.shown.1), 2));
            put(22 + 3 * word, lay.reference(*format));
            put(28 + 3 * word, lay.reference(*label));
            formats.push((sub, 0, 0));
        }
        if !self.formats_last {
            subs.append(&mut formats);
        }
        (subs, formats)
    }

    /// The pages of the file: the description with as many rows as the page has room for,
    /// the pages put between, the pages of the other rows, and the formats where they come
    /// last.
    fn pages(&self) -> Vec<Vec<u8>> {
        let (before, pointer) = if self.lay.wide { (32, 24) } else { (16, 12) };
        let length = self.row_length().max(1);
        let (mut subs, formats) = self.described(0);
        subs.extend(self.subs.iter().cloned());
        let listed = before + 8 + subs.len() * pointer;
        let taken: usize = subs.iter().map(|sub| sub.0.len().next_multiple_of(4)).sum();
        let room = (self.page - taken).saturating_sub(listed + listed % 8);
        let mixed = (room / length).min(self.rows.len());
        // The description again, now that it is known how many rows stand with it.
        let (mut subs, _) = self.described(mixed);
        subs.extend(self.subs.iter().cloned());
        let kind = self.first_kind | if mixed > 0 { 0x0200 } else { 0 };
        let mut pages = vec![self.page_of(kind, &subs, &self.rows[..mixed])];
        pages.extend(self.between.iter().cloned());
        let most = (self.page - before - 8) / length;
        for rows in self.rows[mixed..].chunks(most.max(1)) {
            pages.push(self.page_of(0x0100, &[], rows));
        }
        if self.formats_last {
            pages.push(self.page_of(0x0400, &formats, &[]));
        }
        pages
    }

    fn file(&self) -> Vec<u8> {
        let lay = self.lay;
        let pages = self.pages();
        let mut head = vec![0u8; 1024];
        let mut put = |at: usize, bytes: &[u8]| head[at..at + bytes.len()].copy_from_slice(bytes);
        put(
            0,
            &[
                0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xc2, 0xea, 0x81, 0x60, 0xb3, 0x14, 0x11, 0xcf,
                0xbd, 0x92, 0x08, 0x00, 0x09, 0xc7, 0x31, 0x8c, 0x18, 0x1f, 0x10, 0x11,
            ],
        );
        put(32, &[if lay.wide { 0x33 } else { 0x22 }, 0x22, 0x00]);
        put(35, &[if lay.gap == 4 { 0x33 } else { 0x32 }, 0x01]);
        put(37, &[u8::from(!lay.big), 0x02, b'2']);
        put(70, &[self.code]);
        put(84, b"SAS FILE");
        put(92, format!("{:<64}", "HAND").as_bytes());
        put(156, b"DATA    ");
        put(196 + lay.gap, &lay.int(1024, 4));
        put(200 + lay.gap, &lay.int(self.page as u64, 4));
        put(204 + lay.gap, &lay.int(pages.len() as u64, lay.word()));
        let more = if lay.wide { 4 } else { 0 };
        put(216 + lay.gap + more, b"9.0401M2");
        head.extend(pages.concat());
        head
    }

    /// The least page that holds the description, the places of its subheaders, and no row.
    fn least_page(&self) -> usize {
        let (before, pointer) = if self.lay.wide { (32, 24) } else { (16, 12) };
        let (subs, _) = self.described(0);
        let taken: usize = subs.iter().map(|sub| sub.0.len().next_multiple_of(4)).sum();
        (before + 8 + subs.len() * pointer + taken).next_multiple_of(8)
    }

    /// Where the first page begins, and in it the subheader that gives the length of a row,
    /// which is the first laid on the page and so the last of its bytes.
    fn row_size_at(&self) -> usize {
        1024 + self.page - if self.lay.wide { 808 } else { 480 }
    }
}

fn read(bytes: &[u8]) -> Read {
    sas_read::read(bytes, None).unwrap_or_else(|e| panic!("{e:?}"))
}

fn refused(bytes: &[u8]) -> SasError {
    match sas_read::read(bytes, None) {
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

/// A small file with a number, a date in four bytes and a text.
fn small(lay: Lay) -> Build {
    let mut build = Build::new(lay)
        .column(b"N", 8, false, (b"", (0, 0)), b"A number")
        .column(b"D", 4, false, (b"DATE", (9, 0)), b"")
        .column(b"S", 6, true, (b"$", (6, 0)), b"Text")
        .row(&[V::N(1.0), V::N(3653.0), V::T(b"ab")])
        .row(&[V::N(2.5), V::N(0.0), V::T(b"")])
        .row(&[MISSING, MISSING, V::T(b"xyz")]);
    build.label = b"A table".to_vec();
    build
}

#[test]
fn a_file_laid_out_by_hand_is_read_as_it_was_laid_out() {
    for lay in LAYS {
        let read = read(&small(lay).file());
        assert_eq!(
            shown(&read),
            concat!(
                "N: Float | Label A number\n",
                "    1.0 2.5 NA\n",
                "D: Date | Format DATE9.\n",
                "    day 0 day -3653 NA\n",
                "S: Str | Label Text | Format $6.\n",
                "    \"ab\" \"\" \"xyz\"\n",
            )
        );
        let facts = read.facts;
        assert_eq!(
            (
                facts.table.as_str(),
                facts.label.as_str(),
                facts.release.as_str()
            ),
            ("HAND", "A table", "9.0401M2")
        );
        assert_eq!(
            (facts.packing, facts.big_endian, facts.wide),
            (Packing::Plain, lay.big, lay.wide)
        );
        assert_eq!(facts.encoding.as_deref(), Some("utf-8"));
        let file = small(lay).file();
        assert!(sas_read::begins(&file));
        assert_eq!(sas_read::encoding(&file), Ok(None));
        assert_eq!(
            sas_read::schema(&file, None).unwrap(),
            [
                ("N".to_owned(), ColumnType::Float),
                ("D".to_owned(), ColumnType::Date),
                ("S".to_owned(), ColumnType::Str),
            ]
        );
    }
}

// ----- what a format shows -----

/// The type a number with this format is read as, from a file of one row.
fn type_by(format: &str) -> (ColumnType, Met) {
    let read = read(
        &Build::new(SMALL)
            .number("X", format)
            .row(&[V::N(366.0)])
            .file(),
    );
    let ty = read.table.column("X").unwrap().ty();
    (ty, read.facts.met[0].clone())
}

#[test]
fn a_number_is_read_by_the_name_of_its_format() {
    let plain = Met::default();
    for format in [
        "DATE", "date", "Date", "DAY", "DDMMYY", "DDMMYYB", "DDMMYYC", "DDMMYYD", "DDMMYYN",
        "DDMMYYP", "DDMMYYS", "MMDDYY", "MMDDYYB", "MMDDYYS", "YYMMDD", "YYMMDDN", "yymmddp",
        "E8601DA", "B8601DA", "JULIAN", "JULDAY", "WEEKDATE", "WEEKDATX", "WORDDATE", "WORDDATX",
        "WEEKDAY", "DOWNAME", "MONNAME", "MONTH", "QTR", "QTRR", "YEAR", "MINGUO", "NENGO",
        "PDJULG", "PDJULI", "EURDFDD", "EURDFDE", "EURDFDN", "EURDFDWN", "EURDFMN", "EURDFWDX",
        "EURDFWKX", "NLDATE", "NLDATEL", "NLDATEM", "NLDATEMD", "NLDATEMN", "NLDATES", "NLDATEW",
        "NLDATEWN", "NLDATEYR", "NLDATEYW",
    ] {
        assert_eq!(
            type_by(format),
            (ColumnType::Date, plain.clone()),
            "{format}"
        );
    }
    for format in ["WEEKU", "WEEKV", "weekw"] {
        let (ty, met) = type_by(format);
        assert_eq!(ty, ColumnType::Date, "{format}");
        assert_eq!(
            met,
            Met {
                week_as_day: true,
                ..Met::default()
            },
            "{format}"
        );
    }
    // 366 days from 1960 are 1 January 1961, the first day of a month and of a quarter.
    let month = ColumnType::Opaque(Opaque::Period(Frequency::Month));
    for format in [
        "MONYY", "monyy", "YYMON", "MMYY", "MMYYC", "MMYYD", "MMYYN", "MMYYP", "MMYYS", "YYMM",
        "YYMMC", "YYMMD", "YYMMN", "YYMMP", "YYMMS", "EURDFMY", "NLDATEYM",
    ] {
        assert_eq!(type_by(format), (month, plain.clone()), "{format}");
    }
    let quarter = ColumnType::Opaque(Opaque::Period(Frequency::Quarter));
    for format in [
        "YYQ", "YYQC", "YYQD", "YYQN", "YYQP", "YYQS", "YYQR", "YYQRC", "YYQRD", "YYQRN", "YYQRP",
        "yyqrs", "NLDATEYQ",
    ] {
        assert_eq!(type_by(format), (quarter, plain.clone()), "{format}");
    }
    for format in [
        "DATETIME", "datetime", "DATEAMPM", "MDYAMPM", "E8601DT", "E8601DN", "E8601DX", "E8601DZ",
        "E8601LX", "B8601DT", "B8601DN", "B8601DX", "B8601DZ", "B8601LX", "DTDATE", "DTMONYY",
        "DTWKDATX", "DTYEAR", "DTYYQC", "EURDFDT", "NLDATM", "NLDATMAP", "NLDATMDT", "NLDATML",
        "NLDATMM", "NLDATMMD", "NLDATMMN", "NLDATMS", "NLDATMTM", "NLDATMTZ", "NLDATMW",
        "NLDATMWN", "NLDATMWZ", "NLDATMYM", "NLDATMYQ", "NLDATMYR", "NLDATMYW", "NLDATMZ",
    ] {
        assert_eq!(
            type_by(format),
            (ColumnType::DateTime, plain.clone()),
            "{format}"
        );
    }
    let span = ColumnType::Opaque(Opaque::Duration);
    for format in [
        "TIME", "time", "TIMEAMPM", "TOD", "HHMM", "HOUR", "MMSS", "E8601TM", "E8601TZ", "E8601TX",
        "E8601LZ", "B8601TM", "B8601TZ", "B8601TX", "B8601LZ", "NLTIME", "NLTIMAP", "STIMER",
    ] {
        assert_eq!(type_by(format), (span, plain.clone()), "{format}");
    }
    // Any other name shows a number as a number: the formats of numbers, a name that only
    // begins as one of a date does, and a mark its family has not.
    for format in [
        "",
        "F",
        "BEST",
        "COMMA",
        "DOLLAR",
        "PERCENT",
        "Z",
        "E",
        "HEX",
        "ROMAN",
        "DATEX",
        "XDATE",
        "DAT",
        "DDMMYYX",
        "DDMMYYBB",
        "MMDDYYY",
        "YYMMDDQ",
        "MMYYB",
        "YYMMB",
        "YYQB",
        "YYQRB",
        "YYQX",
        "MONYYY",
        "TIMES",
        "DATETIMES",
        "E8601",
        "WEEK",
        "WEEKX",
        "NLDAT",
        "$",
        "$CHAR",
    ] {
        assert_eq!(
            type_by(format),
            (ColumnType::Int, plain.clone()),
            "{format}"
        );
    }
}

/// One column with this format and these values.
fn one(format: &str, values: &[f64]) -> Read {
    let mut build = Build::new(SMALL).number("X", format);
    for value in values {
        build = build.row(&[V::N(*value)]);
    }
    build = build.row(&[MISSING]);
    read(&build.file())
}

fn met(beyond: usize, not_whole: usize) -> Met {
    Met {
        beyond,
        not_whole,
        ..Met::default()
    }
}

#[test]
fn days_and_seconds_are_counted_from_1960() {
    // 3,653 days lie between 1 January 1960 and 1970.
    let days = one(
        "DATE",
        &[
            0.0,
            3653.0,
            3653.5,
            -0.5,
            2_147_487_300.0,
            2_147_487_301.0,
            -2_147_479_995.0,
            -2_147_479_996.0,
            1e300,
            f64::INFINITY,
        ],
    );
    assert_eq!(
        cells(&days, "X"),
        [
            "day -3653",
            "day 0",
            "day 0",
            "day -3654",
            "day 2147483647",
            "NA",
            "day -2147483648",
            "NA",
            "NA",
            "NA",
            "NA"
        ]
    );
    assert_eq!(days.facts.met, [met(4, 2)]);

    let moments = one(
        "DATETIME",
        &[
            0.0,
            315_619_200.0,
            315_619_200.5,
            -0.25,
            1.000_001,
            9.2e12,
            1e19,
            -1e19,
            f64::NEG_INFINITY,
        ],
    );
    assert_eq!(
        cells(&moments, "X"),
        [
            "at -315619200000000",
            "at 0",
            "at 500000",
            "at -315619200250000",
            "at -315619198999999",
            "at 9199684380800000000",
            "NA",
            "NA",
            "NA",
            "NA"
        ]
    );
    assert_eq!(moments.facts.met, [met(3, 0)]);

    let spans = one(
        "TIME",
        &[0.0, 1.5, -1.5, 86_400.0, 9.1e12, 9.2e12, -9.2e12, 1e300],
    );
    assert_eq!(
        cells(&spans, "X"),
        [
            "span 0",
            "span 1500000",
            "span -1500000",
            "span 86400000000",
            "span 9100000000000000000",
            "NA",
            "NA",
            "NA",
            "NA"
        ]
    );
    assert_eq!(spans.facts.met, [met(3, 0)]);

    // A month and a quarter are the ones a day lies in. 1960 is a leap year: 31 days to
    // February, 91 to April.
    let months = one("MONYY", &[0.0, 31.0, 45.0, 3653.0, 3653.25, -1.0, 1e12]);
    assert_eq!(
        cells(&months, "X"),
        [
            "period -120",
            "period -119",
            "period -119",
            "period 0",
            "period 0",
            "period -121",
            "NA",
            "NA"
        ]
    );
    assert_eq!(months.facts.met, [met(1, 3)]);
    let quarters = one("YYQ", &[0.0, 90.0, 91.0, 3653.0, -1.0]);
    assert_eq!(
        cells(&quarters, "X"),
        [
            "period -40",
            "period -40",
            "period -39",
            "period 0",
            "period -41",
            "NA"
        ]
    );
    assert_eq!(quarters.facts.met, [met(0, 2)]);
}

#[test]
fn a_number_is_whole_where_every_value_is_and_its_format_shows_no_decimals() {
    let of = |shown: (u16, u16), values: &[f64]| {
        let mut build = Build::new(SMALL).column(b"X", 8, false, (b"F", shown), b"");
        for value in values {
            build = build.row(&[V::N(*value)]);
        }
        let read = read(&build.row(&[MISSING]).file());
        (
            read.table.column("X").unwrap().ty(),
            cells(&read, "X").join(" "),
        )
    };
    assert_eq!(
        of((8, 0), &[1.0, -2.0, 0.0]),
        (ColumnType::Int, "1 -2 0 NA".to_owned())
    );
    assert_eq!(
        of((8, 2), &[1.0, -2.0]),
        (ColumnType::Float, "1.0 -2.0 NA".to_owned())
    );
    assert_eq!(
        of((8, 0), &[1.0, 2.5]),
        (ColumnType::Float, "1.0 2.5 NA".to_owned())
    );
    // The largest whole number a double counts without a gap, and the next double.
    assert_eq!(
        of((0, 0), &[9_007_199_254_740_992.0, -9_007_199_254_740_992.0]),
        (
            ColumnType::Int,
            "9007199254740992 -9007199254740992 NA".to_owned()
        )
    );
    assert_eq!(of((0, 0), &[9_007_199_254_740_994.0]).0, ColumnType::Float);
    assert_eq!(of((0, 0), &[f64::INFINITY]).0, ColumnType::Float);
    assert_eq!(of((0, 0), &[]), (ColumnType::Int, "NA".to_owned()));
}

#[test]
fn a_narrow_number_keeps_the_most_significant_bytes() {
    for lay in LAYS {
        let mut build = Build::new(lay);
        for width in 1..=8 {
            build = build.column(
                format!("W{width}").as_bytes(),
                width,
                false,
                (b"", (0, 0)),
                b"",
            );
        }
        // 1/3 is cut to the bytes a column keeps; the others are whole in three bytes.
        for value in [1.0, -2.0, 8192.0, 1.0 / 3.0] {
            build = build.row(&[V::N(value); 8]);
        }
        let read = read(&build.row(&[MISSING; 8]).file());
        for width in 3..=8usize {
            let mut third = (1.0f64 / 3.0).to_be_bytes();
            third[width..].fill(0);
            assert_eq!(
                cells(&read, &format!("W{width}")),
                [
                    "1.0".to_owned(),
                    "-2.0".to_owned(),
                    "8192.0".to_owned(),
                    format!("{:?}", f64::from_be_bytes(third)),
                    "NA".to_owned()
                ],
                "{width}"
            );
        }
        // Two bytes hold the sign, the exponent and four bits: 1, -2 and 8192 still, 21/64
        // for a third, and a missing value. One byte holds no whole exponent.
        assert_eq!(
            cells(&read, "W2"),
            ["1.0", "-2.0", "8192.0", "0.328125", "NA"].map(str::to_owned)
        );
        assert_eq!(read.table.column("W1").unwrap().len(), 5);
    }
}

// ----- the missing values -----

#[test]
fn the_special_missing_values_are_read_as_na_and_kept() {
    for lay in LAYS {
        for width in [3, 8] {
            let mut build = Build::new(lay)
                .column(b"ALL", width, false, (b"", (0, 0)), b"")
                .column(b"SOME", width, false, (b"", (0, 0)), b"")
                .column(b"NONE", width, false, (b"", (0, 0)), b"")
                .column(b"OTHER", width, false, (b"", (0, 0)), b"");
            // `._` and `.A` to `.Z` as SAS writes them, and as the complement of the
            // character.
            let sas: Vec<u8> = std::iter::once(0xFF).chain((0xE4..=0xFD).rev()).collect();
            let other: Vec<u8> = std::iter::once(0xA0).chain((0xA5..=0xBE).rev()).collect();
            // The missing value itself, and bytes that name no special one.
            let plain = [0xFE, 0x00, 0x7F, 0xE3, 0xBF, 0xA4, 0xA1, 0x9F];
            for row in 0..27 {
                let some = if row % 9 == 2 { other[row] } else { 0xFE };
                build = build.row(&[
                    missing(sas[row]),
                    missing(some),
                    missing(plain[row % plain.len()]),
                    missing(other[row]),
                ]);
            }
            let read = read(&build.row(&[V::N(1.0); 4]).file());
            for name in ["ALL", "SOME", "NONE", "OTHER"] {
                let column = read.table.column(name).unwrap();
                assert_eq!(column.ty(), ColumnType::Int);
                let mut wanted = vec!["NA".to_owned(); 27];
                wanted.push("1".to_owned());
                assert_eq!(cells(&read, name), wanted);
            }
            let codes = |name: &str| {
                read.table
                    .column(name)
                    .unwrap()
                    .metadata()
                    .get(MetadataKey::MissingCodes)
                    .map(str::to_owned)
            };
            let letters: Vec<String> = (b'A'..=b'Z')
                .map(|c| format!("\".{}\"", c as char))
                .collect();
            assert_eq!(
                codes("ALL"),
                Some(format!("[\"._\", {}]", letters.join(", ")))
            );
            // Rows 2, 11 and 20: `.B`, `.K` and `.T`.
            assert_eq!(codes("SOME").as_deref(), Some("[\".B\", \".K\", \".T\"]"));
            assert_eq!(codes("NONE"), None);
            assert_eq!(codes("OTHER"), codes("ALL"));
            let special = |count| Met {
                special: count,
                ..Met::default()
            };
            assert_eq!(
                read.facts.met,
                [special(27), special(3), special(0), special(27)]
            );
        }
    }
}

#[test]
fn a_missing_date_or_time_is_na_whatever_missing_value_it_is() {
    let mut build = Build::new(SMALL)
        .number("D", "DATE")
        .number("T", "DATETIME")
        .number("S", "TIME")
        .number("M", "MONYY");
    for third in [0xFE, 0xFF, 0xFD, 0xE4] {
        build = build.row(&[missing(third); 4]);
    }
    let read = read(&build.file());
    for name in ["D", "T", "S", "M"] {
        assert_eq!(cells(&read, name), ["NA"; 4], "{name}");
        assert_eq!(
            read.table
                .column(name)
                .unwrap()
                .metadata()
                .get(MetadataKey::MissingCodes),
            Some("[\"._\", \".A\", \".Z\"]")
        );
    }
    assert_eq!(read.facts.met[0].special, 3);
}

// ----- the text -----

/// A file with a name, a label, a format and a value that are these bytes, in the encoding
/// of this number.
fn worded(code: u8, bytes: &[u8]) -> Vec<u8> {
    let mut build = Build::new(SMALL)
        .column(bytes, 8, true, (bytes, (0, 0)), bytes)
        .row(&[V::T(bytes)])
        .row(&[V::T(b"plain")]);
    build.code = code;
    build.label = bytes.to_vec();
    build.file()
}

#[test]
fn the_text_is_read_in_the_encoding_the_file_names() {
    let said = |read: &Read| {
        let (name, column) = read.table.columns().next().unwrap();
        (
            name.to_owned(),
            column
                .metadata()
                .get(MetadataKey::Label)
                .unwrap()
                .to_owned(),
            column
                .metadata()
                .get(MetadataKey::Format)
                .unwrap()
                .to_owned(),
            cells(read, name)[0].clone(),
            read.facts.label.clone(),
            read.facts.encoding.clone().unwrap(),
        )
    };
    let all = |text: &str, encoding: &str| {
        (
            text.to_owned(),
            text.to_owned(),
            format!("{text}."),
            format!("{text:?}"),
            text.to_owned(),
            encoding.to_owned(),
        )
    };
    // UTF-8.
    assert_eq!(
        said(&read(&worded(20, "né€".as_bytes()))),
        all("né€", "utf-8")
    );
    // Windows-1252, by its number and by the two that name no encoding.
    for code in [62, 0, 204] {
        assert_eq!(
            said(&read(&worded(code, b"n\xe9\x80"))),
            all("né€", "windows-1252"),
            "{code}"
        );
    }
    // ISO-8859-1, where the byte 0x80 is a control character.
    assert_eq!(
        said(&read(&worded(29, b"n\xe9\x80"))),
        all("né\u{80}", "iso-8859-1")
    );
    // ASCII.
    assert_eq!(said(&read(&worded(28, b"nea"))), all("nea", "us-ascii"));
    assert_eq!(sas_read::encoding(&worded(28, b"nea")), Ok(None));

    // An encoding that is read only with a decoder: refused with its name, and read with
    // the decoder.
    let file = worded(61, b"n\xe9");
    assert_eq!(
        refused(&file),
        SasError::Encoding("windows-1251".to_owned())
    );
    assert_eq!(
        sas_read::encoding(&file),
        Ok(Some("windows-1251".to_owned()))
    );
    assert_eq!(
        sas_read::schema(&file, None),
        Err(SasError::Encoding("windows-1251".to_owned()))
    );
    let upper = |bytes: &[u8]| Some(String::from_utf8_lossy(bytes).to_uppercase());
    let with = sas_read::read(&file, Some(&upper)).unwrap();
    let wanted = "N\u{FFFD}";
    assert_eq!(
        said(&with),
        (
            wanted.to_owned(),
            wanted.to_owned(),
            format!("{wanted}."),
            format!("{wanted:?}"),
            wanted.to_owned(),
            "windows-1251".to_owned()
        )
    );
    assert_eq!(cells(&with, wanted)[1], "\"PLAIN\"");
    // The decoder of the call is used whatever the file names.
    let with = sas_read::read(&worded(20, b"abc"), Some(&upper)).unwrap();
    assert_eq!(with.table.names(), ["ABC"]);
    assert_eq!(with.facts.table, "HAND");

    // A number that is not known: refused with the number, and read with a decoder.
    let file = worded(99, b"abc");
    assert_eq!(refused(&file), SasError::UnknownEncoding(99));
    assert_eq!(
        sas_read::encoding(&file),
        Err(SasError::UnknownEncoding(99))
    );
    let with = sas_read::read(&file, Some(&upper)).unwrap();
    assert_eq!(with.table.names(), ["ABC"]);
    assert_eq!(with.facts.encoding, None);
}

#[test]
fn every_number_of_an_encoding_has_its_name() {
    let named = |code: u8| sas_read::encoding(&worded(code, b"a"));
    for (code, name) in [
        (30, "iso-8859-2"),
        (31, "iso-8859-3"),
        (32, "iso-8859-4"),
        (33, "iso-8859-5"),
        (34, "iso-8859-6"),
        (35, "iso-8859-7"),
        (36, "iso-8859-8"),
        (37, "iso-8859-9"),
        (39, "iso-8859-11"),
        (40, "iso-8859-15"),
        (41, "cp437"),
        (42, "cp850"),
        (43, "cp852"),
        (44, "cp857"),
        (45, "cp858"),
        (46, "cp862"),
        (49, "cp866"),
        (56, "cp737"),
        (57, "cp775"),
        (58, "cp860"),
        (59, "cp863"),
        (60, "windows-1250"),
        (61, "windows-1251"),
        (63, "windows-1253"),
        (64, "windows-1254"),
        (65, "windows-1255"),
        (66, "windows-1256"),
        (67, "windows-1257"),
        (68, "windows-1258"),
        (69, "macintosh"),
        (72, "x-mac-greek"),
        (76, "x-mac-cyrillic"),
        (123, "big5"),
        (125, "gb18030"),
        (126, "gbk"),
        (134, "euc-jp"),
        (138, "shift_jis"),
        (140, "euc-kr"),
        (163, "x-mac-icelandic"),
        (205, "gb18030"),
        (227, "iso-8859-14"),
        (242, "iso-8859-13"),
    ] {
        assert_eq!(named(code), Ok(Some(name.to_owned())), "{code}");
    }
    for code in [20, 28, 29, 62, 0, 204] {
        assert_eq!(named(code), Ok(None), "{code}");
    }
    let unknown = (0..=255u8).filter(|code| named(*code) == Err(SasError::UnknownEncoding(*code)));
    assert_eq!(unknown.count(), 256 - 42 - 6);
}

#[test]
fn a_text_that_is_not_of_its_encoding_names_its_place() {
    let bad: &[u8] = b"a\xff";
    let with = |change: &dyn Fn(&mut Build)| {
        let mut build = Build::new(SMALL)
            .column(b"A", 4, true, (b"$", (4, 0)), b"first")
            .column(b"B", 4, true, (b"$", (4, 0)), b"second")
            .row(&[V::T(b"x"), V::T(b"y")])
            .row(&[V::T(b"x"), V::T(b"y")]);
        change(&mut build);
        refused(&build.file())
    };
    assert_eq!(
        with(&|b| b.label = bad.to_vec()),
        SasError::Text(Place::TableLabel)
    );
    assert_eq!(
        with(&|b| b.columns[1].name = bad.to_vec()),
        SasError::Text(Place::Name(1))
    );
    assert_eq!(
        with(&|b| b.columns[1].label = bad.to_vec()),
        SasError::Text(Place::Label("B".to_owned()))
    );
    assert_eq!(
        with(&|b| b.columns[0].format = bad.to_vec()),
        SasError::Text(Place::Format("A".to_owned()))
    );
    assert_eq!(
        with(&|b| b.rows[1][4..6].copy_from_slice(bad)),
        SasError::Text(Place::Value {
            column: "B".to_owned(),
            row: 1
        })
    );
    // ASCII holds no byte above 127.
    assert_eq!(
        with(&|b| {
            b.code = 28;
            b.rows[0][0] = 0xE9;
        }),
        SasError::Text(Place::Value {
            column: "A".to_owned(),
            row: 0
        })
    );
    // The name of the table, in the header.
    let mut file = small(SMALL).file();
    file[92] = 0xFF;
    assert_eq!(refused(&file), SasError::Text(Place::TableName));
    // A decoder that reads nothing refuses the first text it is given.
    let nothing = |_: &[u8]| None;
    assert_eq!(
        sas_read::read(&small(SMALL).file(), Some(&nothing)).unwrap_err(),
        SasError::Text(Place::Name(0))
    );
}

#[test]
fn a_text_loses_the_blanks_and_the_empty_bytes_at_its_end_only() {
    let read = read(
        &Build::new(SMALL)
            .text("S", 6)
            .row(&[V::T(b"  a b ")])
            .row(&[V::T(b"a\0\0\0\0\0")])
            .row(&[V::T(b"a \0 \0 ")])
            .row(&[V::T(b"\0\0\0\0\0\0")])
            .row(&[V::T(b"      ")])
            .row(&[V::T(b"\0a")])
            .file(),
    );
    assert_eq!(
        cells(&read, "S"),
        ["\"  a b\"", "\"a\"", "\"a\"", "\"\"", "\"\"", "\"\\0a\""]
    );
}

// ----- the two packings -----

/// A file of one text column of this width, its rows given as subheaders.
fn packed(lay: Lay, packing: &'static [u8], width: usize, rows: &[(Vec<u8>, u8)]) -> Vec<u8> {
    let mut build = Build::new(lay).text("S", width);
    build.page = 16384;
    build.packing = packing;
    for (bytes, how) in rows {
        build = build.row_sub(bytes.clone(), *how);
    }
    build.file()
}

/// Letters that do not repeat.
fn letters(count: usize, from: usize) -> Vec<u8> {
    (0..count)
        .map(|at| b'a' + ((from + at) % 23) as u8)
        .collect()
}

/// A row that uses every command of the packing by run lengths, with what it unpacks to.
fn every_run_length() -> (Vec<u8>, Vec<u8>) {
    let mut packed = Vec::new();
    let mut whole = Vec::new();
    let mut copy = |packed: &mut Vec<u8>, command: &[u8], count: usize, from: usize| {
        packed.extend(command);
        packed.extend(letters(count, from));
        whole.extend(letters(count, from));
    };
    // The commands that copy: 1 and 16 bytes, 17 and 32, 33 and 48, 49 and 64, 64 and 319,
    // 96 and 111, and 4,160.
    copy(&mut packed, &[0x80], 1, 0);
    copy(&mut packed, &[0x8F], 16, 1);
    copy(&mut packed, &[0x90], 17, 2);
    copy(&mut packed, &[0x9F], 32, 3);
    copy(&mut packed, &[0xA0], 33, 4);
    copy(&mut packed, &[0xAF], 48, 5);
    copy(&mut packed, &[0xB0], 49, 6);
    copy(&mut packed, &[0xBF], 64, 7);
    copy(&mut packed, &[0x00, 0x00], 64, 8);
    copy(&mut packed, &[0x00, 0xFF], 319, 9);
    copy(&mut packed, &[0x01, 0x02], 322, 10);
    copy(&mut packed, &[0x20], 96, 11);
    copy(&mut packed, &[0x2F], 111, 12);
    copy(&mut packed, &[0x10, 0x00], 4160, 13);
    copy(&mut packed, &[0x10, 0x03], 4163, 14);
    let mut insert = |packed: &mut Vec<u8>, command: &[u8], count: usize, byte: u8| {
        packed.extend(command);
        whole.extend(std::iter::repeat_n(byte, count));
        // A letter between two runs.
        packed.extend([0x80, b'|']);
        whole.push(b'|');
    };
    // The commands that write one byte many times: the byte that follows, a `@`, a blank
    // and an empty byte, each with a short count and a long one.
    insert(&mut packed, &[0xC0, b'x'], 3, b'x');
    insert(&mut packed, &[0xCF, b'y'], 18, b'y');
    insert(&mut packed, &[0x40, 0x00, b'z'], 18, b'z');
    insert(&mut packed, &[0x41, 0x05, b'w'], 279, b'w');
    insert(&mut packed, &[0xD0], 2, b'@');
    insert(&mut packed, &[0xDF], 17, b'@');
    insert(&mut packed, &[0x50, 0x00], 17, b'@');
    insert(&mut packed, &[0x51, 0x01], 274, b'@');
    insert(&mut packed, &[0xE0], 2, b' ');
    insert(&mut packed, &[0xEF], 17, b' ');
    insert(&mut packed, &[0x60, 0x02], 19, b' ');
    insert(&mut packed, &[0x61, 0x04], 277, b' ');
    insert(&mut packed, &[0xF0], 2, 0);
    insert(&mut packed, &[0xFF], 17, 0);
    insert(&mut packed, &[0x70, 0x03], 20, 0);
    insert(&mut packed, &[0x72, 0x01], 530, 0);
    (packed, whole)
}

#[test]
fn a_row_packed_by_run_lengths_is_unpacked() {
    let (row, whole) = every_run_length();
    let text = String::from_utf8(whole.clone()).unwrap();
    for lay in LAYS {
        let file = packed(lay, b"SASYZCRL", whole.len(), &[(row.clone(), 4)]);
        let read = read(&file);
        assert_eq!(cells(&read, "S"), [format!("{text:?}")]);
        assert_eq!(read.facts.packing, Packing::RunLength);
    }
    // A packed row in a file that names no packing is packed by run lengths.
    let read = read(&packed(SMALL, b"", whole.len(), &[(row.clone(), 4)]));
    assert_eq!(cells(&read, "S"), [format!("{text:?}")]);
    assert_eq!(read.facts.packing, Packing::RunLength);
    // A file that names a packing and has no row.
    let none = read_packing(&packed(SMALL, b"SASYZCRL", 4, &[]));
    assert_eq!(none, (0, Packing::RunLength));
    assert_eq!(
        read_packing(&packed(SMALL, b"SASYZCR2", 4, &[])),
        (0, Packing::Ross)
    );
    assert_eq!(
        read_packing(&packed(SMALL, b"", 4, &[])),
        (0, Packing::Plain)
    );
}

fn read_packing(bytes: &[u8]) -> (usize, Packing) {
    let read = read(bytes);
    (read.table.rows(), read.facts.packing)
}

#[test]
fn a_row_among_the_packed_rows_may_stand_as_it_is() {
    for lay in LAYS {
        for packing in [&b"SASYZCRL"[..], b"SASYZCR2"] {
            let rows = [
                (vec![0xE2], 4),
                (b"abcd".to_vec(), 0),
                (vec![0xC1, b'q'], 4),
                // A row that begins as the subheaders of the description do, and does not
                // carry its length as they do.
                (vec![0xFF, 0xFF, 0xFF, 0xFD], 0),
                (vec![0xFD, 0xFF, 0xFF, 0xFF], 0),
                (vec![0xFF; 4], 0),
            ];
            let file = match packing {
                b"SASYZCRL" => packed(lay, b"SASYZCRL", 4, &rows),
                // The same rows by the scheme of Ross: four blanks and four letters.
                _ => {
                    let mut rows = rows.clone();
                    rows[0].0 = vec![0x80, 0x00, 0x01, b' '];
                    rows[2].0 = vec![0x80, 0x00, 0x01, b'q'];
                    packed(lay, b"SASYZCR2", 4, &rows)
                }
            };
            let latin = |bytes: &[u8]| Some(bytes.iter().map(|b| char::from(*b)).collect());
            let read = sas_read::read(&file, Some(&latin)).unwrap();
            assert_eq!(
                cells(&read, "S"),
                [
                    "\"\"",
                    "\"abcd\"",
                    "\"qqqq\"",
                    "\"ÿÿÿý\"",
                    "\"ýÿÿÿ\"",
                    "\"ÿÿÿÿ\""
                ]
            );
        }
    }
    // Such a row is of the length of a row.
    let file = packed(SMALL, b"SASYZCRL", 4, &[(b"abcde".to_vec(), 0)]);
    assert_eq!(
        damage(&file),
        "a row among the packed rows is not of the length of a row"
    );
}

#[test]
fn a_row_packed_by_run_lengths_that_is_not_whole_is_refused() {
    let of = |row: &[u8]| damage(&packed(SMALL, b"SASYZCRL", 8, &[(row.to_vec(), 4)]));
    assert_eq!(
        of(&[0x30]),
        "a packed row holds a command that is not known"
    );
    assert_eq!(
        of(&[0x3F, 0, 0]),
        "a packed row holds a command that is not known"
    );
    let cut = "a packed row ends inside one of its commands";
    // A count, a byte to write, or the bytes to copy are not there.
    assert_eq!(of(&[0x00]), cut);
    assert_eq!(of(&[0x10]), cut);
    assert_eq!(of(&[0x40]), cut);
    assert_eq!(of(&[0x40, 0x00]), cut);
    assert_eq!(of(&[0x50]), cut);
    assert_eq!(of(&[0x60]), cut);
    assert_eq!(of(&[0x70]), cut);
    assert_eq!(of(&[0xC0]), cut);
    assert_eq!(of(&[0x87, b'a']), cut);
    let more = "a packed row unpacks to more than a row";
    assert_eq!(of(&[0xE7]), more);
    assert_eq!(of(&[0xE6, 0x80, b'a']), more);
    assert_eq!(of(&[0x88, 1, 2, 3, 4, 5, 6, 7, 8, 9]), more);
    assert_eq!(of(&[0x60, 0x00]), more);
    let less = "a packed row unpacks to less than a row";
    assert_eq!(of(&[0xE5]), less);
    // A subheader of no bytes ends a list, and is no row.
    assert_eq!(of(&[]), "the file says it has 1 rows and holds 0");
    // Eight bytes are a row.
    let file = packed(SMALL, b"SASYZCRL", 8, &[(vec![0xE6], 4)]);
    assert_eq!(read(&file).table.rows(), 1);
}

/// A row that uses every command of the scheme of Ross, with what it unpacks to.
fn every_ross() -> (Vec<u8>, Vec<u8>) {
    // Each item with whether it is a command, and what it adds to the row.
    let mut items: Vec<(bool, Vec<u8>)> = Vec::new();
    let mut whole: Vec<u8> = Vec::new();
    let literal = |items: &mut Vec<(bool, Vec<u8>)>, whole: &mut Vec<u8>, text: &[u8]| {
        for byte in text {
            items.push((false, vec![*byte]));
            whole.push(*byte);
        }
    };
    literal(&mut items, &mut whole, b"abcdefgh");
    // One byte 3 times and 18 times.
    items.push((true, vec![0x00, b'x']));
    whole.extend([b'x'; 3]);
    items.push((true, vec![0x0F, b'y']));
    whole.extend([b'y'; 18]);
    // One byte 19 times, and 19 + 15 + 16 × 255 times.
    items.push((true, vec![0x10, 0x00, b'z']));
    whole.extend([b'z'; 19]);
    items.push((true, vec![0x1F, 0xFF, b'w']));
    whole.extend(std::iter::repeat_n(b'w', 4114));
    literal(
        &mut items,
        &mut whole,
        b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ",
    );
    let copy = |items: &mut Vec<(bool, Vec<u8>)>,
                whole: &mut Vec<u8>,
                command: &[u8],
                count: usize,
                back: usize| {
        items.push((true, command.to_vec()));
        for _ in 0..count {
            whole.push(whole[whole.len() - back]);
        }
    };
    // A stretch of 3 bytes and of 15, from 3 bytes back and from 36.
    copy(&mut items, &mut whole, &[0x30, 0x00], 3, 3);
    copy(&mut items, &mut whole, &[0xF1, 0x02], 15, 36);
    // A stretch of 16 bytes and of 271, from 20 bytes back and from 4,098.
    copy(&mut items, &mut whole, &[0x21, 0x01, 0x00], 16, 20);
    copy(&mut items, &mut whole, &[0x2F, 0xFF, 0xFF], 271, 4098);
    // A stretch that runs on into what it is writing: 9 bytes from 3 back, and 40 from 5.
    literal(&mut items, &mut whole, b"<=>");
    copy(&mut items, &mut whole, &[0x90, 0x00], 9, 3);
    literal(&mut items, &mut whole, b"!?");
    copy(&mut items, &mut whole, &[0x22, 0x00, 24], 40, 5);
    literal(&mut items, &mut whole, b".");
    let mut packed = Vec::new();
    for group in items.chunks(16) {
        let bits = group.iter().enumerate().fold(0u16, |bits, (at, item)| {
            bits | (u16::from(item.0) << (15 - at))
        });
        packed.extend(bits.to_be_bytes());
        for (_, bytes) in group {
            packed.extend(bytes);
        }
    }
    (packed, whole)
}

#[test]
fn a_row_packed_by_the_scheme_of_ross_is_unpacked() {
    let (row, whole) = every_ross();
    assert!(whole.ends_with(b"<=><=><=><=>!?<=>!?<=>!?<=>!?<=>!?<=>!?<=>!?<=>!?<=>!?."));
    let text = String::from_utf8(whole.clone()).unwrap();
    for lay in LAYS {
        let file = packed(lay, b"SASYZCR2", whole.len(), &[(row.clone(), 4)]);
        let read = read(&file);
        assert_eq!(cells(&read, "S"), [format!("{text:?}")]);
        assert_eq!(read.facts.packing, Packing::Ross);
    }
    // The packing is named where the first subheader points, or in the first text alone.
    let build = {
        let mut build = Build::new(SMALL).text("S", whole.len());
        build.page = 16384;
        build.packing = b"SASYZCR2";
        build.row_sub(row.clone(), 4)
    };
    let mut file = build.file();
    let at = build.row_size_at() + 362;
    assert_eq!(file[at..at + 6], [0, 0, 12, 0, 8, 0]);
    file[at..at + 6].fill(0);
    assert_eq!(cells(&read(&file), "S"), [format!("{text:?}")]);
}

#[test]
fn a_row_packed_by_the_scheme_of_ross_that_is_not_whole_is_refused() {
    let of = |row: &[u8]| damage(&packed(SMALL, b"SASYZCR2", 8, &[(row.to_vec(), 4)]));
    let cut = "a packed row ends inside one of its commands";
    // A command of one byte, and those that want a third.
    assert_eq!(of(&[0x80, 0x00, 0x05]), cut);
    assert_eq!(of(&[0x80, 0x00, 0x10, 0x00]), cut);
    assert_eq!(of(&[0x08, 0x00, b'a', b'b', b'c', b'd', 0x20, 0x00]), cut);
    let before = "a packed row copies from before the start of the row";
    assert_eq!(of(&[0x80, 0x00, 0x30, 0x00]), before);
    assert_eq!(of(&[0x20, 0x00, b'a', b'b', 0x30, 0x00]), before);
    assert_eq!(of(&[0x10, 0x00, b'a', b'b', b'c', 0x31, 0x00]), before);
    let more = "a packed row unpacks to more than a row";
    assert_eq!(of(&[0x80, 0x00, 0x06, b'a']), more);
    assert_eq!(of(&[0x80, 0x00, 0x10, 0x00, b'a']), more);
    assert_eq!(of(&[0x00, 0x00, 1, 2, 3, 4, 5, 6, 7, 8, 9]), more);
    assert_eq!(of(&[0x10, 0x00, b'a', b'b', b'c', 0x60, 0x00]), more);
    let less = "a packed row unpacks to less than a row";
    assert_eq!(of(&[0x80, 0x00, 0x04, b'a']), less);
    assert_eq!(of(&[0x00]), less);
    // The sixteen bits before a group stand for the items that follow them, as many as
    // there are: one command and three letters make a row of eight.
    let of = |width: usize, row: &[u8]| {
        cells(
            &read(&packed(SMALL, b"SASYZCR2", width, &[(row.to_vec(), 4)])),
            "S",
        )
    };
    assert_eq!(
        of(8, &[0x80, 0x00, 0x02, b'a', b'b', b'c', b'd']),
        ["\"aaaaabcd\""]
    );
    // After a whole group, sixteen bits with no item after them, or one byte alone, add
    // nothing.
    let group: Vec<u8> = [0, 0].into_iter().chain(*b"0123456789abcdef").collect();
    assert_eq!(of(16, &group), ["\"0123456789abcdef\""]);
    assert_eq!(
        of(16, &[&group[..], &[0xFF, 0xFF]].concat()),
        ["\"0123456789abcdef\""]
    );
    assert_eq!(
        of(16, &[&group[..], &[0xFF]].concat()),
        ["\"0123456789abcdef\""]
    );
}

// ----- where a file keeps its rows -----

/// A file of two columns and this many rows, the first column counting the rows.
fn counted(lay: Lay, rows: usize, page: usize) -> Build {
    let mut build = Build::new(lay).number("N", "").text("S", 3);
    build.page = page;
    for row in 0..rows {
        build = build.row(&[
            V::N(row as f64),
            V::T(format!("{:03}", row % 1000).as_bytes()),
        ]);
    }
    build
}

fn counts_its_rows(read: &Read, rows: usize) {
    assert_eq!(read.table.rows(), rows);
    let wanted: Vec<String> = (0..rows).map(|row| row.to_string()).collect();
    assert_eq!(cells(read, "N"), wanted);
    let wanted: Vec<String> = (0..rows)
        .map(|row| format!("\"{:03}\"", row % 1000))
        .collect();
    assert_eq!(cells(read, "S"), wanted);
}

#[test]
fn the_rows_lie_on_the_page_of_the_description_and_on_pages_of_their_own() {
    for lay in LAYS {
        // A page that holds the description and some rows, and pages of rows after it.
        for rows in [0, 1, 7, 200, 1000] {
            let build = counted(lay, rows, 2048);
            counts_its_rows(&read(&build.file()), rows);
        }
        // A page too small to hold a row with the description.
        let least = counted(lay, 40, 4096).least_page();
        let build = counted(lay, 40, least + 8);
        assert_eq!(
            build.pages()[0][if lay.wide { 32 } else { 16 }..][..2],
            [0, 0]
        );
        counts_its_rows(&read(&build.file()), 40);
    }
    // In 32 bits the rows begin at a multiple of eight bytes: after an even number of
    // subheaders four bytes are passed over. Nine subheaders, and with one more, ten.
    let build = counted(SMALL, 3, 2048);
    assert_eq!(build.pages()[0][20..22], [9, 0]);
    counts_its_rows(&read(&build.file()), 3);
    let mut build = counted(SMALL, 3, 2048);
    build.subs.push((vec![0x11; 16], 0, 0));
    assert_eq!(build.pages()[0][20..22], [10, 0]);
    counts_its_rows(&read(&build.file()), 3);
}

#[test]
fn a_file_says_how_many_rows_it_has() {
    // Fewer rows than the pages hold: the rest is passed over.
    for said in [0, 1, 5, 150, 199] {
        let mut build = counted(SMALL, 200, 2048);
        build.said = Some(said);
        counts_its_rows(&read(&build.file()), said as usize);
    }
    // More rows than the pages hold.
    let mut build = counted(SMALL, 200, 2048);
    build.said = Some(201);
    assert_eq!(
        damage(&build.file()),
        "the file says it has 201 rows and holds 200"
    );
    build.said = Some(u64::from(u32::MAX));
    assert_eq!(
        damage(&build.file()),
        "the file says it has 4294967295 rows and holds 200"
    );
    let mut build = counted(LAYS[1], 3, 2048);
    build.said = Some(u64::MAX);
    assert_eq!(
        damage(&build.file()),
        "the file says it has 18446744073709551615 rows and holds 3"
    );
    // A page that says it holds more rows than it has room for.
    let mut build = counted(SMALL, 200, 2048);
    build.said = Some(5000);
    let mut file = build.file();
    let second = 1024 + 2048;
    assert_eq!(file[second + 16..second + 18], [0, 1]);
    file[second + 18..second + 20].copy_from_slice(&1000u16.to_le_bytes());
    assert_eq!(
        damage(&file),
        "a page says it holds more rows than it has room for"
    );
    // The first page says how many rows stand with the description.
    let build = counted(SMALL, 20, 2048);
    let mut file = build.file();
    let at = build.row_size_at() + 15 * 4;
    assert_eq!(file[at..at + 4], [20, 0, 0, 0]);
    file[at..at + 4].copy_from_slice(&300u32.to_le_bytes());
    counts_its_rows(&read(&file), 20);
    let mut build = counted(SMALL, 20, 2048);
    build.said = Some(400);
    let mut file = build.file();
    file[at..at + 4].copy_from_slice(&300u32.to_le_bytes());
    assert_eq!(
        damage(&file),
        "a page says it holds more rows than it has room for"
    );
}

#[test]
fn what_a_file_holds_beyond_the_format_is_passed_over() {
    for lay in LAYS {
        let whole = shown(&read(&counted(lay, 150, 2048).file()));
        let same = |build: &Build| assert_eq!(shown(&read(&build.file())), whole);
        let before = if lay.wide { 32 } else { 16 };
        // Subheaders that are none of the description, and one cut short.
        let mut build = counted(lay, 150, 2048);
        build.subs = vec![
            (vec![0x55; 24], 0, 0),
            ([lay.signature(0xFFFF_FBFF), vec![0; 20]].concat(), 0, 0),
            (vec![0x77; 3], 0, 0),
            (vec![0x66; 40], 1, 0),
            (Vec::new(), 0, 0),
        ];
        same(&build);
        // Pages of the kinds SAS keeps for itself, of a kind that is not known, and of no
        // subheaders and no rows.
        let mut build = counted(lay, 150, 2048);
        for kind in [0x9000u16, 0x8000, 0x1000, 0x0800, 0x0300, 0x9100, 0x9200] {
            let mut page = vec![0xAB; 2048];
            page[before..before + 2].copy_from_slice(&lay.int(u64::from(kind), 2));
            build.between.push(page);
        }
        build.between.push(build.page_of(0, &[], &[]));
        build.between.push(build.page_of(0x0100, &[], &[]));
        build.between.push(build.page_of(0x4000, &[], &[]));
        same(&build);
        // The formats and labels on a page of their own, after the rows.
        let mut build = small(lay);
        let whole = shown(&read(&build.file()));
        build.formats_last = true;
        assert_eq!(build.pages().len(), 2);
        assert_eq!(shown(&read(&build.file())), whole);
        // More names and widths than the file says it has columns: the first are its
        // columns.
        let mut build = small(lay);
        build.said_columns = Some(2);
        build.rows.clear();
        let read_two = read(&build.file());
        assert_eq!(read_two.table.names(), ["N", "D"]);
        // Bytes after the last page.
        let mut file = small(lay).file();
        file.extend([0xEE; 100]);
        assert_eq!(shown(&read(&file)), whole);
        // In 64 bits the number a subheader begins with has its sign above it or nothing.
        if lay.wide {
            let build = small(lay);
            let mut file = build.file();
            let at = build.row_size_at() + if lay.big { 0 } else { 4 };
            assert_eq!(file[at..at + 4], [0xFF; 4]);
            file[at..at + 4].fill(0);
            assert_eq!(shown(&read(&file)), whole);
            file[at..at + 4].fill(0x01);
            assert_eq!(damage(&file), "no subheader gives the length of a row");
        }
    }
}

#[test]
fn a_table_without_columns_or_without_rows_is_read() {
    for lay in LAYS {
        let read_none = read(&Build::new(lay).file());
        assert_eq!(
            (read_none.table.rows(), read_none.table.names().len()),
            (0, 0)
        );
        assert_eq!(read_none.facts.met, []);
        let mut build = small(lay);
        build.rows.clear();
        let none = read(&build.file());
        assert_eq!(
            shown(&none),
            concat!(
                "N: Int | Label A number\n    \n",
                "D: Date | Format DATE9.\n    \n",
                "S: Str | Label Text | Format $6.\n    \n",
            )
        );
    }
}

// ----- files that are not as the format lays them out -----

#[test]
fn a_file_that_is_not_as_the_format_lays_it_out_is_refused() {
    let build = small(SMALL);
    let whole = build.file();
    let with = |change: &dyn Fn(&mut Vec<u8>)| {
        let mut file = whole.clone();
        change(&mut file);
        refused(&file)
    };
    let damaged = |change: &dyn Fn(&mut Vec<u8>)| match with(change) {
        SasError::Damaged(what) => what,
        other => panic!("{other:?}"),
    };
    // The first bytes.
    assert_eq!(with(&|f| f[0] = 1), SasError::NotSas);
    assert_eq!(with(&|f| f[31] = 0), SasError::NotSas);
    assert_eq!(refused(b""), SasError::NotSas);
    assert_eq!(refused(&whole[..31]), SasError::NotSas);
    assert!(!sas_read::begins(&whole[..31]));
    assert!(sas_read::begins(&whole[..32]));
    // The header.
    assert_eq!(refused(&whole[..32]), SasError::Cut("header"));
    assert_eq!(refused(&whole[..287]), SasError::Cut("header"));
    assert_eq!(refused(&whole[..1023]), SasError::Cut("header"));
    assert_eq!(refused(&whole[..1024]), SasError::Cut("pages"));
    assert_eq!(refused(&whole[..whole.len() - 1]), SasError::Cut("pages"));
    assert_eq!(
        damaged(&|f| f[37] = 2),
        "the header does not say which byte of a number comes first"
    );
    let int = |f: &mut Vec<u8>, at: usize, value: u32| {
        f[at..at + 4].copy_from_slice(&value.to_le_bytes())
    };
    assert_eq!(
        damaged(&|f| int(f, 196, 287)),
        "the header gives itself a length it cannot have"
    );
    assert_eq!(
        damaged(&|f| int(f, 200, 63)),
        "the header gives a page a length it cannot have"
    );
    assert_eq!(with(&|f| int(f, 196, 6000)), SasError::Cut("header"));
    assert_eq!(with(&|f| int(f, 200, 4097)), SasError::Cut("pages"));
    assert_eq!(with(&|f| int(f, 204, 2)), SasError::Cut("pages"));
    assert_eq!(with(&|f| int(f, 204, u32::MAX)), SasError::Cut("pages"));
    // A file of no pages has no description.
    assert_eq!(
        damaged(&|f| int(f, 204, 0)),
        "no subheader gives the length of a row"
    );
    // A page.
    let page = 1024;
    assert_eq!(
        damaged(&|f| f[page + 20..page + 22].copy_from_slice(&400u16.to_le_bytes())),
        "a page is too short for what it says it holds"
    );
    // The place of the first subheader: where it lies, its length, how it is packed.
    let first = page + 24;
    assert_eq!(
        damaged(&|f| int(f, first, 4000)),
        "a subheader lies beyond its page"
    );
    assert_eq!(
        damaged(&|f| int(f, first + 4, 481)),
        "a subheader lies beyond its page"
    );
    assert_eq!(
        damaged(&|f| int(f, first, u32::MAX)),
        "a subheader lies beyond its page"
    );
    for packing in [2, 3, 5, 255] {
        assert_eq!(
            damaged(&|f| f[first + 8] = packing),
            format!("a subheader is packed in a way that is not known (number {packing})")
        );
    }
    // The description.
    let size = build.row_size_at();
    assert_eq!(
        damaged(&|f| f[size] = 0),
        "no subheader gives the length of a row"
    );
    assert_eq!(
        damaged(&|f| int(f, first + 4, 60)),
        "the subheader that gives the length of a row is too short"
    );
    assert_eq!(
        damaged(&|f| int(f, size + 20, 4073)),
        "a row is longer than a page"
    );
    assert_eq!(
        damaged(&|f| int(f, size + 20, 4072)),
        "a page says it holds more rows than it has room for"
    );
    assert_eq!(
        damaged(&|f| int(f, size + 20, 17)),
        "the column S lies beyond the end of a row"
    );
    assert_eq!(
        damaged(&|f| int(f, size + 20, 1400)),
        "a page says it holds more rows than it has room for"
    );
    let columns = size - 12;
    assert_eq!(
        damaged(&|f| f[columns] = 0),
        "no subheader gives the number of columns"
    );
    assert_eq!(
        damaged(&|f| int(f, first + 12 + 4, 7)),
        "the subheader that gives the number of columns is too short"
    );
    assert_eq!(
        damaged(&|f| int(f, columns + 4, 4)),
        "the file says it has 4 columns, and gives names for 3 and widths for 3"
    );
    // Fewer columns than there are names, widths and formats: the first are its columns.
    let mut file = whole.clone();
    int(&mut file, columns + 4, 2);
    int(&mut file, size + 20, 12);
    assert_eq!(read(&file).table.names(), ["N", "D"]);
}

#[test]
fn a_description_that_does_not_hold_together_is_refused() {
    let with = |change: &dyn Fn(&mut Build)| {
        let mut build = small(SMALL);
        change(&mut build);
        refused(&build.file())
    };
    let damaged = |change: &dyn Fn(&mut Build)| match with(change) {
        SasError::Damaged(what) => what,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        with(&|b| b.columns[2].name = b"N".to_vec()),
        SasError::RepeatedName("N".to_owned())
    );
    // A second subheader that gives the length of a row.
    assert_eq!(
        damaged(&|b| {
            let again = b.described(0).0.swap_remove(0);
            b.subs.push(again);
        }),
        "two subheaders give the length of a row"
    );
    // A subheader of a format that is cut short.
    assert_eq!(
        damaged(&|b| b.subs.push((SMALL.signature(0xFFFF_FBFE), 0, 0))),
        "a subheader that gives a format and a label is too short"
    );
    assert_eq!(
        damaged(&|b| {
            let mut sub = SMALL.signature(0xFFFF_FBFE);
            sub.resize(45, 0);
            b.subs.push((sub, 0, 0));
        }),
        "a subheader that gives a format and a label is too short"
    );
    // A format more than there are columns is passed over.
    let mut build = small(SMALL);
    let mut sub = SMALL.signature(0xFFFF_FBFE);
    sub.resize(46, 0);
    build.subs.push((sub, 0, 0));
    assert_eq!(read(&build.file()).table.names(), ["N", "D", "S"]);
    // A width a column cannot have.
    assert_eq!(
        damaged(&|b| b.columns[0].width = 9),
        "the column N has a width it cannot have (9 bytes)"
    );
    assert_eq!(
        damaged(&|b| {
            b.columns[2].width = 0;
            b.rows.clear();
        }),
        "the column S has a width it cannot have (0 bytes)"
    );
}

#[test]
fn a_description_changed_in_the_file_is_refused() {
    let build = small(SMALL);
    let whole = build.file();
    // The subheaders lie from the end of the first page backwards: the length of a row
    // (480 bytes), the number of columns (12), the counts (300), the text, the names, and
    // the places and widths.
    let end = 1024 + 4096;
    let text_length = {
        let at = 1024 + 24 + 3 * 12;
        u32::from_le_bytes(whole[at + 4..at + 8].try_into().unwrap()) as usize
    };
    let text = end - 480 - 12 - 300 - text_length;
    let names = text - (20 + 3 * 8);
    let attributes = names - (20 + 3 * 12);
    assert_eq!(whole[text..text + 4], [0xFD, 0xFF, 0xFF, 0xFF]);
    assert_eq!(whole[names..names + 4], [0xFF; 4]);
    assert_eq!(whole[attributes..attributes + 4], [0xFC, 0xFF, 0xFF, 0xFF]);
    let damaged = |change: &dyn Fn(&mut Vec<u8>)| {
        let mut file = whole.clone();
        change(&mut file);
        damage(&file)
    };
    // The name of the second column: in a block of text there is not, and beyond the end
    // of the text.
    let second = names + 12 + 8;
    let beyond = "a name, a format or a label lies beyond the file's text";
    assert_eq!(damaged(&|f| f[second] = 1), beyond);
    assert_eq!(
        damaged(&|f| f[second + 2..second + 4].copy_from_slice(&60000u16.to_le_bytes())),
        beyond
    );
    assert_eq!(
        damaged(&|f| f[second + 4..second + 6].copy_from_slice(&60000u16.to_le_bytes())),
        beyond
    );
    // The kind of the second column, its place and its width.
    let second = attributes + 12 + 12;
    assert_eq!(whole[second + 4..second + 8], [4, 0, 0, 0]);
    assert_eq!(whole[second + 10], 1);
    assert_eq!(
        damaged(&|f| f[second + 10] = 3),
        "a column is of a kind that is not known (number 3)"
    );
    assert_eq!(
        damaged(&|f| f[second + 10] = 0),
        "a column is of a kind that is not known (number 0)"
    );
    assert_eq!(
        damaged(&|f| f[second..second + 4].copy_from_slice(&u32::MAX.to_le_bytes())),
        "the column D lies beyond the end of a row"
    );
    assert_eq!(
        damaged(&|f| f[second..second + 4].copy_from_slice(&15u32.to_le_bytes())),
        "the column D lies beyond the end of a row"
    );
    assert_eq!(
        damaged(&|f| f[second + 4..second + 8].copy_from_slice(&u32::MAX.to_le_bytes())),
        "the column D has a width it cannot have (4294967295 bytes)"
    );
    // A subheader of names that no longer carries its length is no part of the
    // description, and is taken for a row.
    assert_eq!(
        damaged(&|f| f[names + 4] ^= 1),
        "the file says it has 3 columns, and gives names for 0 and widths for 3"
    );
    assert_eq!(
        damaged(&|f| f[attributes + 4] ^= 1),
        "the file says it has 3 columns, and gives names for 3 and widths for 0"
    );
    assert_eq!(damaged(&|f| f[text + 4] ^= 1), beyond);
}

// ----- the files of the reference folder -----

fn reference(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/reference/sas")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn one_table_written_seven_ways_is_read_alike() {
    let first = read(&reference("built.sas7bdat"));
    assert_eq!((first.table.rows(), first.table.names().len()), (12, 28));
    assert_eq!(first.facts.packing, Packing::Plain);
    let whole = shown(&first);
    for (name, packing, big, wide) in [
        ("built_64.sas7bdat", Packing::Plain, false, true),
        ("built_big.sas7bdat", Packing::Plain, true, false),
        ("built_big64.sas7bdat", Packing::Plain, true, true),
        ("built_rle.sas7bdat", Packing::RunLength, false, false),
        ("built_rdc.sas7bdat", Packing::Ross, true, true),
        ("built_overlap.sas7bdat", Packing::Ross, false, false),
    ] {
        let read = read(&reference(name));
        assert_eq!(shown(&read), whole, "{name}");
        assert_eq!(
            (read.facts.packing, read.facts.big_endian, read.facts.wide),
            (packing, big, wide),
            "{name}"
        );
    }
    // The same table without its rows, on one page and on several.
    let none = shown(&read(&reference("built_none.sas7bdat")));
    assert_eq!(shown(&read(&reference("built_none_paged.sas7bdat"))), none);
    assert_eq!(none.lines().count(), 56);
}

// ----- files that are not whole -----

/// The files the damage is done to: one laid out here in each of the four ways, one of each
/// packing, and four of the reference folder.
fn wholes() -> Vec<Vec<u8>> {
    let page = |lay: Lay| {
        let mut build = small(lay);
        build.page = if lay.wide { 2048 } else { 1536 };
        build.file()
    };
    let (run_lengths, _) = every_run_length();
    let (ross, whole) = every_ross();
    vec![
        page(LAYS[0]),
        page(LAYS[1]),
        page(LAYS[2]),
        page(LAYS[3]),
        packed(
            SMALL,
            b"SASYZCRL",
            4,
            &[(vec![0xE2], 4), (b"abcd".to_vec(), 0)],
        ),
        packed(LAYS[3], b"SASYZCR2", whole.len(), &[(ross, 4)]),
        packed(
            SMALL,
            b"SASYZCRL",
            every_run_length().1.len(),
            &[(run_lengths, 4)],
        ),
        reference("built_utf8.sas7bdat"),
        reference("built_notes.sas7bdat"),
        reference("built_rle.sas7bdat"),
        reference("built_overlap.sas7bdat"),
    ]
}

/// A file cut short at any byte is refused, and never stops the reader.
#[test]
fn a_file_cut_short_at_any_byte_is_refused() {
    for (file, whole) in wholes().iter().enumerate() {
        assert!(sas_read::read(whole, None).is_ok(), "file {file}");
        // Every length near the start and the end, and every seventh between.
        let lengths =
            (0..whole.len()).filter(|at| *at < 1400 || *at % 7 == 0 || *at + 300 > whole.len());
        for length in lengths {
            assert!(
                sas_read::read(&whole[..length], None).is_err(),
                "file {file} cut at {length} of {}",
                whole.len()
            );
            let _ = sas_read::schema(&whole[..length], None);
            let _ = sas_read::encoding(&whole[..length]);
        }
    }
}

/// A file with any one byte changed is refused or read, and never stops the reader.
#[test]
fn a_file_with_any_byte_changed_is_refused_or_read() {
    for whole in wholes() {
        let mut changed = whole.clone();
        // Every byte of the header that is read and of the first pages, and every fifth
        // after them.
        let places =
            (0..whole.len()).filter(|at| *at < 300 || (1024..6200).contains(at) || *at % 5 == 0);
        for at in places {
            for mask in [0x01, 0x80, 0xff] {
                changed[at] = whole[at] ^ mask;
                if let Ok(read) = sas_read::read(&changed, None) {
                    // No more rows than the bytes of the file can hold.
                    assert!(read.table.rows() <= whole.len());
                }
            }
            changed[at] = whole[at];
        }
    }
}

/// The cases of a property test: the usual number for every push, multiplied by
/// `ZEFF_PROPERTY_MULTIPLIER` when the nightly job sets it (testing handbook, section 2.2).
fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

/// A row packed by run lengths as a writer might pack it: each run of a byte by the shortest
/// command for it, and what lies between runs copied.
fn pack_run_lengths(row: &[u8]) -> Vec<u8> {
    let mut packed = Vec::new();
    let mut literal: Vec<u8> = Vec::new();
    let flush = |literal: &mut Vec<u8>, packed: &mut Vec<u8>| {
        for part in literal.chunks(16) {
            packed.push(0x80 | (part.len() - 1) as u8);
            packed.extend(part);
        }
        literal.clear();
    };
    let mut at = 0;
    while at < row.len() {
        let byte = row[at];
        let run = row[at..].iter().take_while(|b| **b == byte).count().min(17);
        let command = match byte {
            b'@' => Some(0xD0),
            b' ' => Some(0xE0),
            0 => Some(0xF0),
            _ => None,
        };
        match command {
            Some(command) if run >= 2 => {
                flush(&mut literal, &mut packed);
                packed.push(command | (run - 2) as u8);
                at += run;
            }
            None if run >= 3 => {
                flush(&mut literal, &mut packed);
                packed.extend([0xC0 | (run - 3) as u8, byte]);
                at += run;
            }
            _ => {
                literal.push(byte);
                at += 1;
            }
        }
    }
    flush(&mut literal, &mut packed);
    packed
}

/// A row packed by the scheme of Ross as a writer might pack it: runs of a byte, stretches
/// seen three bytes or more back, and single bytes.
fn pack_ross(row: &[u8]) -> Vec<u8> {
    let mut items: Vec<(bool, Vec<u8>)> = Vec::new();
    let mut at = 0;
    while at < row.len() {
        let run = row[at..]
            .iter()
            .take_while(|b| **b == row[at])
            .count()
            .min(18);
        let mut best = (0, 0);
        for start in at.saturating_sub(40)..at.saturating_sub(2) {
            let length = (0..15.min(row.len() - at))
                .take_while(|k| row[start + k] == row[at + k])
                .count();
            if length > best.0 {
                best = (length, at - start);
            }
        }
        if run >= 3 && run >= best.0 {
            items.push((true, vec![(run - 3) as u8, row[at]]));
            at += run;
        } else if best.0 >= 3 {
            let back = best.1 - 3;
            items.push((
                true,
                vec![((best.0 as u8) << 4) | (back & 15) as u8, (back >> 4) as u8],
            ));
            at += best.0;
        } else {
            items.push((false, vec![row[at]]));
            at += 1;
        }
    }
    let mut packed = Vec::new();
    for group in items.chunks(16) {
        let bits = group.iter().enumerate().fold(0u16, |bits, (at, item)| {
            bits | (u16::from(item.0) << (15 - at))
        });
        packed.extend(bits.to_be_bytes());
        for (_, bytes) in group {
            packed.extend(bytes);
        }
    }
    packed
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: property_cases(256),
        max_shrink_iters: 64,
        ..ProptestConfig::default()
    })]

    /// Any few bytes changed, any bytes cut away or put in: refused or read.
    #[test]
    fn a_damaged_file_is_refused_or_read(
        file in 0usize..11,
        changes in proptest::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 0..6),
        cut in proptest::option::of(any::<prop::sample::Index>()),
        put in proptest::option::of((any::<prop::sample::Index>(), proptest::collection::vec(any::<u8>(), 1..40))),
    ) {
        let mut bytes = wholes().swap_remove(file);
        for (at, byte) in changes {
            let at = at.index(bytes.len());
            bytes[at] = byte;
        }
        if let Some((at, more)) = put {
            let at = at.index(bytes.len());
            bytes.splice(at..at, more);
        }
        if let Some(at) = cut {
            bytes.truncate(at.index(bytes.len()));
        }
        if let Ok(read) = sas_read::read(&bytes, None) {
            prop_assert!(read.table.rows() <= bytes.len());
        }
    }

    /// Any numbers and any text, written plainly and packed both ways in each of the four
    /// layouts, are read back as they were written.
    #[test]
    fn what_is_written_is_read_back(
        lay in 0usize..4,
        rows in proptest::collection::vec(
            (
                any::<f64>(),
                -4_000_000i64..4_000_000,
                proptest::collection::vec(prop_oneof![Just(b' '), Just(b'@'), Just(0u8), 97u8..101], 0..40),
            ),
            0..30,
        ),
    ) {
        let lay = LAYS[lay];
        let plain = || Build::new(lay).number("X", "F").number("N", "").text("S", 40);
        let mut build = plain();
        let mut by_run_lengths = plain();
        by_run_lengths.packing = b"SASYZCRL";
        let mut by_ross = plain();
        by_ross.packing = b"SASYZCR2";
        for (x, n, text) in &rows {
            let values = [V::N(*x), V::N(*n as f64), V::T(text)];
            let row = build.bytes_of(&values);
            by_run_lengths = by_run_lengths.row_sub(pack_run_lengths(&row), 4);
            by_ross = by_ross.row_sub(pack_ross(&row), 4);
            build = build.row(&values);
        }
        let read = read(&build.file());
        prop_assert_eq!(read.table.rows(), rows.len());
        let whole = shown(&read);
        prop_assert_eq!(shown(&self::read(&by_run_lengths.file())), whole.clone());
        prop_assert_eq!(shown(&self::read(&by_ross.file())), whole);
        let x = read.table.column("X").unwrap();
        let n = read.table.column("N").unwrap();
        let s = read.table.column("S").unwrap();
        for (row, (wanted_x, wanted_n, text)) in rows.iter().enumerate() {
            match x.get(row).unwrap() {
                Value::Na => prop_assert!(wanted_x.is_nan()),
                Value::Float(got) => prop_assert_eq!(got.to_bits(), wanted_x.to_bits()),
                Value::Int(got) => prop_assert_eq!(got as f64, *wanted_x),
                other => prop_assert!(false, "{:?}", other),
            }
            prop_assert_eq!(n.get(row).unwrap(), Value::Int(*wanted_n));
            let kept = text.iter().rposition(|b| *b != b' ' && *b != 0).map_or(0, |last| last + 1);
            let wanted = String::from_utf8(text[..kept].to_vec()).unwrap();
            prop_assert_eq!(s.get(row).unwrap(), Value::Str(&wanted));
        }
    }
}

// ----- what the planted faults showed was not tested -----

#[test]
fn a_header_and_a_page_may_be_as_short_as_they_can_be() {
    // A header of 288 bytes, the least that holds what is read.
    let whole = small(SMALL).file();
    let mut file = whole[..288].to_vec();
    file[196..200].copy_from_slice(&288u32.to_le_bytes());
    file.extend(&whole[1024..]);
    assert_eq!(shown(&read(&file)), shown(&read(&whole)));
    // A page of 64 bytes is a page, though it holds no description.
    let mut file = whole.clone();
    file[200..204].copy_from_slice(&64u32.to_le_bytes());
    assert_eq!(
        damage(&file),
        "a page is too short for what it says it holds"
    );
    // A row may be as long as a page has room for: 4,096 bytes less the 24 before the rows.
    let mut build = Build::new(SMALL).text("S", 4072);
    let long = "x".repeat(4072);
    build = build.row(&[V::T(long.as_bytes())]);
    assert_eq!(cells(&read(&build.file()), "S"), [format!("{long:?}")]);
    let wide = LAYS[1];
    let mut build = Build::new(wide).text("S", 4056);
    build = build.row(&[V::T(&long.as_bytes()[..4056])]);
    assert_eq!(read(&build.file()).table.rows(), 1);
    let build = Build::new(wide).text("S", 4057);
    assert_eq!(damage(&build.file()), "a row is longer than a page");
}

#[test]
fn a_page_of_the_description_may_carry_bits_more_in_its_kind() {
    for lay in LAYS {
        let whole = shown(&read(&counted(lay, 150, 2048).file()));
        let mut build = counted(lay, 150, 2048);
        build.first_kind = 0x4000;
        let before = if lay.wide { 32 } else { 16 };
        assert_eq!(build.pages()[0][before..before + 2], lay.int(0x4200, 2)[..]);
        assert_eq!(shown(&read(&build.file())), whole);
        // And with no rows beside the description.
        let mut build = small(lay);
        let whole = shown(&read(&build.file()));
        build.formats_last = true;
        build.first_kind = 0x4000;
        assert_eq!(shown(&read(&build.file())), whole);
    }
}

#[test]
fn ascii_holds_no_character_of_two_bytes() {
    // The bytes of `é` in UTF-8, in a file that says it is ASCII.
    let mut build = Build::new(SMALL).text("S", 4).row(&[V::T("é".as_bytes())]);
    build.code = 28;
    assert_eq!(
        refused(&build.file()),
        SasError::Text(Place::Value {
            column: "S".to_owned(),
            row: 0
        })
    );
}

#[test]
fn a_format_a_label_and_the_label_of_the_table_lose_the_blanks_at_their_ends() {
    let mut build = Build::new(SMALL)
        .column(b"D", 8, false, (b"DATE  ", (9, 0)), b"A day  \0")
        .column(b"W", 8, false, (b"", (8, 2)), b"")
        .column(b"P", 8, false, (b"", (0, 0)), b"")
        .row(&[V::N(0.0), V::N(1.0), V::N(2.0)]);
    build.label = b"A table \0 ".to_vec();
    let read = read(&build.file());
    assert_eq!(read.facts.label, "A table");
    assert_eq!(
        shown(&read),
        concat!(
            "D: Date | Label A day | Format DATE9.\n    day -3653\n",
            // A format of a width and decimals alone, and a column of no format.
            "W: Float | Format 8.2\n    1.0\n",
            "P: Int\n    2\n",
        )
    );
}

#[test]
fn a_text_of_no_length_is_looked_up_nowhere() {
    // The label of the table: no bytes, in a block of text there is not.
    let build = small(SMALL);
    let mut file = build.file();
    let at = build.row_size_at() + 350;
    assert_eq!(file[at..at + 6], [0, 0, 36, 0, 7, 0]);
    file[at..at + 6].copy_from_slice(&[9, 0, 36, 0, 0, 0]);
    assert_eq!(read(&file).facts.label, "");
    file[at..at + 6].copy_from_slice(&[9, 0, 36, 0, 1, 0]);
    assert_eq!(
        damage(&file),
        "a name, a format or a label lies beyond the file's text"
    );
}

#[test]
fn a_packed_row_is_no_part_of_the_description() {
    // Packed by run lengths, 48 empty bytes are six commands of the byte 0xF6, and four
    // of that byte begin the subheader that gives the number of columns.
    let file = packed(SMALL, b"SASYZCRL", 48, &[(vec![0xF6; 6], 4)]);
    assert_eq!(cells(&read(&file), "S"), ["\"\""]);
}

#[test]
fn a_row_that_begins_as_the_counts_do_is_a_row() {
    // The missing value `.B`, the most significant byte first, begins with 0xFFFFFC00.
    let lay = LAYS[2];
    let mut build = Build::new(lay).number("N", "").text("S", 4);
    build.packing = b"SASYZCRL";
    let row = build.bytes_of(&[missing(0xFC), V::T(b"abcd")]);
    assert_eq!(row[..4], [0xFF, 0xFF, 0xFC, 0x00]);
    let read = read(&build.row_sub(row, 0).file());
    assert_eq!(cells(&read, "N"), ["NA"]);
    assert_eq!(cells(&read, "S"), ["\"abcd\""]);
    assert_eq!(read.facts.met[0].special, 1);
}

#[test]
fn the_packing_is_named_where_the_first_subheader_points() {
    // The name of the packing stands in the place of the table's label, and nowhere else.
    let (row, whole) = every_ross();
    let text = String::from_utf8(whole.clone()).unwrap();
    for lay in LAYS {
        let mut build = Build::new(lay).text("S", whole.len());
        build.page = 16384;
        build.label = b"SASYZCR2".to_vec();
        let build = build.row_sub(row.clone(), 4);
        let mut file = build.file();
        // Without the reference the row is taken as packed by run lengths.
        assert!(matches!(refused(&file), SasError::Damaged(_)));
        let at = build.row_size_at() + if lay.wide { 690 } else { 362 };
        file[at..at + 6].copy_from_slice(&lay.reference((0, 36, 8)));
        let read = read(&file);
        assert_eq!(cells(&read, "S"), [format!("{text:?}")]);
        assert_eq!(read.facts.packing, Packing::Ross);
    }
}

#[test]
fn a_file_of_packed_rows_says_how_many_rows_it_has() {
    let rows = [
        (vec![0xC1, b'a'], 4),
        (b"bbbb".to_vec(), 0),
        (vec![0xC1, b'c'], 4),
    ];
    for (said, wanted) in [
        (0, vec![]),
        (1, vec!["\"aaaa\""]),
        (2, vec!["\"aaaa\"", "\"bbbb\""]),
        (3, vec!["\"aaaa\"", "\"bbbb\"", "\"cccc\""]),
    ] {
        let mut build = Build::new(SMALL).text("S", 4);
        build.packing = b"SASYZCRL";
        for (bytes, how) in &rows {
            build = build.row_sub(bytes.clone(), *how);
        }
        build.said = Some(said);
        assert_eq!(cells(&read(&build.file()), "S"), wanted, "{said}");
    }
    let mut build = Build::new(SMALL).text("S", 4);
    build.packing = b"SASYZCRL";
    build = build.row_sub(vec![0xC1, b'a'], 4);
    build.said = Some(2);
    assert_eq!(
        damage(&build.file()),
        "the file says it has 2 rows and holds 1"
    );
}

/// What the rows of a file take once unpacked is the number of rows the file says times the
/// length of a row, and stops at the greatest number there is where the file says more
/// rows than any file holds (step 9c).
#[test]
fn the_bytes_of_the_rows_are_counted_without_wrapping_round() {
    let reference = |name: &str| {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/reference/sas")
            .join(name);
        std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    };
    // Twelve rows of one table, in 32 bits and in 64: the same bytes of rows.
    let narrow = reference("built.sas7bdat");
    let wide = reference("built_64.sas7bdat");
    let bytes = sas_read::row_bytes(&narrow).unwrap();
    assert_eq!(bytes % 12, 0);
    assert!(bytes / 12 > 100, "{bytes}");
    assert_eq!(sas_read::row_bytes(&wide).unwrap(), bytes);
    // 400 rows of 4,008 bytes.
    assert_eq!(
        sas_read::row_bytes(&reference("built_packed.sas7bdat")).unwrap(),
        1_603_200
    );
    // The number of rows stands in eight bytes in a file of 64 bits. With every bit set,
    // the product is the greatest number, and not what is left of it after wrapping.
    let twelve = 12u64.to_le_bytes();
    let most: Vec<u64> = (0..wide.len() - 8)
        .filter(|&at| wide[at..at + 8] == twelve)
        .filter_map(|at| {
            let mut changed = wide.clone();
            changed[at..at + 8].copy_from_slice(&[0xFF; 8]);
            sas_read::row_bytes(&changed).ok()
        })
        .filter(|&said| said != bytes)
        .collect();
    assert!(!most.is_empty());
    assert!(most.iter().all(|&said| said == u64::MAX), "{most:?}");
    // A file that is not a SAS data file has no rows to count.
    assert_eq!(sas_read::row_bytes(b"id,wage\n"), Err(SasError::NotSas));
}
