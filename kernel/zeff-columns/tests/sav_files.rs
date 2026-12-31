//! SPSS system files read by the kernel (release 0.12.0, step 8a; Language Reference, sections
//! 4.3 and 6.1; testing handbook, section 1.1, "Storage round trips").
//!
//! The files are laid out here byte by byte, as the format describes them and without the
//! reader, in either order of bytes and in each of the three packings, and each reading is
//! held to what was laid out. Three files that R's `haven` 2.5.5 wrote from one table, plain,
//! packed by codes and packed by zlib, are read too, and are held to one another and to the
//! table. The last tests are of files that are not whole: one cut short at any byte, or with
//! any one byte changed, is refused or read, and never stops the engine.

use proptest::prelude::*;
use std::fmt::Write as _;
use std::io::Write as _;
use zeff_columns::sav_read::{self, KeptAsCodes, Met, Packing, Place, SavError};
use zeff_columns::{ColumnType, Value};

// ----- a file laid out by hand -----

/// A file under construction.
struct Build {
    big: bool,
    out: Vec<u8>,
}

/// One eight of a case as the packing by codes writes it.
#[derive(Clone, Copy)]
enum E {
    Code(u8),
    Raw([u8; 8]),
}

/// The system-missing value, the highest number and the lowest.
const SYSMIS: f64 = -f64::MAX;
const HIGHEST: f64 = f64::MAX;

fn lowest() -> f64 {
    f64::from_bits(SYSMIS.to_bits() - 1)
}

/// The formats used below, by the numbers SPSS gives them.
const A: u8 = 1;
const F: u8 = 5;

impl Build {
    fn new(big: bool) -> Build {
        Build {
            big,
            out: Vec::new(),
        }
    }

    fn i32(&mut self, value: i32) {
        if self.big {
            self.out.extend(value.to_be_bytes());
        } else {
            self.out.extend(value.to_le_bytes());
        }
    }

    fn i64(&mut self, value: i64) {
        if self.big {
            self.out.extend(value.to_be_bytes());
        } else {
            self.out.extend(value.to_le_bytes());
        }
    }

    fn num(&self, value: f64) -> [u8; 8] {
        if self.big {
            value.to_be_bytes()
        } else {
            value.to_le_bytes()
        }
    }

    /// A text padded with blanks to `width` bytes.
    fn text(&mut self, text: &[u8], width: usize) {
        assert!(text.len() <= width);
        self.out.extend(text);
        self.out
            .extend(std::iter::repeat_n(b' ', width - text.len()));
    }

    fn header(&mut self, packing: i32, weight: i32, rows: i32, label: &[u8]) {
        self.out
            .extend(if packing == 2 { b"$FL3" } else { b"$FL2" });
        self.text(b"@(#) SPSS DATA FILE laid out by hand", 60);
        self.i32(if packing == 2 { 3 } else { 2 });
        self.i32(-1);
        self.i32(packing);
        self.i32(weight);
        self.i32(rows);
        let bias = self.num(100.0);
        self.out.extend(bias);
        self.text(b"01 Jan 26", 9);
        self.text(b"00:00:00", 8);
        self.text(label, 64);
        self.out.extend([0; 3]);
    }

    fn variable(
        &mut self,
        width: i32,
        name: &[u8],
        label: Option<&[u8]>,
        format: (u8, u8, u8),
        missing: i32,
        values: &[[u8; 8]],
    ) {
        self.i32(2);
        self.i32(width);
        self.i32(i32::from(label.is_some()));
        self.i32(missing);
        let packed = i32::from(format.0) << 16 | i32::from(format.1) << 8 | i32::from(format.2);
        self.i32(packed);
        self.i32(packed);
        self.text(name, 8);
        if let Some(label) = label {
            self.i32(label.len() as i32);
            self.text(label, label.len().next_multiple_of(4));
        }
        for value in values {
            self.out.extend(value);
        }
    }

    /// A number, with the values it declares missing: the first two the ends of a range
    /// where `range` says so.
    fn number(
        &mut self,
        name: &[u8],
        label: Option<&[u8]>,
        format: (u8, u8, u8),
        missing: &[f64],
        range: bool,
    ) {
        let values: Vec<[u8; 8]> = missing.iter().map(|value| self.num(*value)).collect();
        let count = missing.len() as i32;
        self.variable(
            0,
            name,
            label,
            format,
            if range { -count } else { count },
            &values,
        );
    }

    /// A text of `width` bytes, with the records that continue it.
    fn string(&mut self, name: &[u8], width: usize, label: Option<&[u8]>, missing: &[&[u8]]) {
        let values: Vec<[u8; 8]> = missing.iter().map(|value| eight(value)).collect();
        self.variable(
            width as i32,
            name,
            label,
            (A, width as u8, 0),
            missing.len() as i32,
            &values,
        );
        for _ in 1..width.div_ceil(8) {
            self.variable(-1, b"", None, (0, 0, 0), 0, &[]);
        }
    }

    /// Labels of values, for the variables at the places given, counted from 1 in eights.
    fn labels(&mut self, labels: &[([u8; 8], &[u8])], slots: &[i32]) {
        self.i32(3);
        self.i32(labels.len() as i32);
        for (value, label) in labels {
            self.out.extend(value);
            self.out.push(label.len() as u8);
            self.text(label, (label.len() + 1).next_multiple_of(8) - 1);
        }
        self.i32(4);
        self.i32(slots.len() as i32);
        for slot in slots {
            self.i32(*slot);
        }
    }

    fn extension(&mut self, kind: i32, size: usize, content: &[u8]) {
        assert_eq!(content.len() % size, 0);
        self.i32(7);
        self.i32(kind);
        self.i32(size as i32);
        self.i32((content.len() / size) as i32);
        self.out.extend(content);
    }

    /// Numbers as the content of an extension.
    fn i32s(&self, numbers: &[i32]) -> Vec<u8> {
        let mut inner = Build::new(self.big);
        for number in numbers {
            inner.i32(*number);
        }
        inner.out
    }

    fn end(&mut self) {
        self.i32(999);
        self.i32(0);
    }

    /// The data, in the packing given: 0 plain, 1 by codes, 2 by codes and then zlib in
    /// blocks of `block` bytes.
    fn data(&mut self, packing: i32, elements: &[E], block: usize) {
        if packing == 0 {
            for element in elements {
                let raw = match element {
                    E::Raw(raw) => *raw,
                    E::Code(254) => [b' '; 8],
                    E::Code(255) => self.num(SYSMIS),
                    E::Code(code) => self.num(f64::from(*code) - 100.0),
                };
                self.out.extend(raw);
            }
            return;
        }
        let coded = coded(elements);
        if packing == 1 {
            self.out.extend(coded);
            return;
        }
        let head = self.out.len();
        let mut packed = Vec::new();
        let mut list = Vec::new();
        let mut unpacked_at = head;
        for piece in coded.chunks(block) {
            let mut packer =
                flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
            packer.write_all(piece).unwrap();
            let bytes = packer.finish().unwrap();
            list.push((
                unpacked_at,
                head + 24 + packed.len(),
                piece.len(),
                bytes.len(),
            ));
            unpacked_at += piece.len();
            packed.extend(bytes);
        }
        let trailer = head + 24 + packed.len();
        self.i64(head as i64);
        self.i64(trailer as i64);
        self.i64(24 + 24 * list.len() as i64);
        self.out.extend(packed);
        self.i64(-100);
        self.i64(0);
        self.i32(0x3f_f000);
        self.i32(list.len() as i32);
        for (unpacked_at, at, unpacks_to, bytes) in list {
            self.i64(unpacked_at as i64);
            self.i64(at as i64);
            self.i32(unpacks_to as i32);
            self.i32(bytes as i32);
        }
    }
}

/// A text of at most eight bytes, padded with blanks.
fn eight(text: &[u8]) -> [u8; 8] {
    let mut padded = [b' '; 8];
    padded[..text.len()].copy_from_slice(text);
    padded
}

/// The eights of a case packed by codes: eight codes, then the eights that the codes say
/// follow.
fn coded(elements: &[E]) -> Vec<u8> {
    let mut out = Vec::new();
    for group in elements.chunks(8) {
        let mut codes = [0u8; 8];
        for (code, element) in codes.iter_mut().zip(group) {
            *code = match element {
                E::Code(code) => *code,
                E::Raw(_) => 253,
            };
        }
        out.extend(codes);
        for element in group {
            if let E::Raw(raw) = element {
                out.extend(raw);
            }
        }
    }
    out
}

/// What a reading gave, in words: each column with its type, its entries and its values,
/// and what the reading met.
fn shown(read: &sav_read::Read) -> String {
    let mut text = String::new();
    for ((name, column), met) in read.table.columns().zip(&read.facts.met) {
        write!(text, "{name}: {:?}", column.ty()).unwrap();
        if column.is_ordered() {
            text.push_str(", ordered");
        }
        for (key, entry) in column.metadata().iter() {
            write!(text, " | {key:?} {entry}").unwrap();
        }
        if let Some(levels) = column.levels() {
            write!(text, " | levels {}", levels.join(", ")).unwrap();
        }
        text.push_str("\n   ");
        for row in 0..column.len() {
            let value = match column.get(row) {
                Some(Value::Na) | None => "NA".to_owned(),
                Some(Value::Int(value)) => value.to_string(),
                Some(Value::Float(value)) => format!("{value:?}"),
                Some(Value::Str(value)) => format!("{value:?}"),
                Some(Value::Category(value)) => format!("<{value}>"),
                Some(Value::Date(value)) => format!("day {value}"),
                Some(Value::DateTime(value)) => format!("at {value}"),
                Some(other) => format!("{other:?}"),
            };
            write!(text, " {value}").unwrap();
        }
        text.push('\n');
        if *met != Met::default() {
            writeln!(text, "    {met:?}").unwrap();
        }
    }
    text
}

fn table_of(bytes: &[u8]) -> String {
    shown(&sav_read::read(bytes, None).unwrap())
}

/// One file with a variable of each kind, five cases, in the order of bytes and the packing
/// given. `rows` is the number of cases the header says: -1 where it says none.
fn sink(big: bool, packing: i32, rows: i32, block: usize) -> Vec<u8> {
    let mut b = Build::new(big);
    b.header(packing, 8, rows, b"Laid out by hand");
    // A count, with three codes declared missing and three labels.
    b.number(
        b"n",
        Some(b"A count"),
        (F, 4, 0),
        &[9.0, 99.0, 999.0],
        false,
    );
    // A number with a range declared missing, open below, and one value more.
    b.number(b"x", None, (F, 8, 2), &[lowest(), -1.0, 99.5], true);
    // A text of six bytes, every value labelled or declared missing.
    b.string(b"t", 6, None, &[b"zz"]);
    // A text of twelve bytes, whose label has a letter beyond ASCII in Windows-1252.
    b.string(b"s", 12, Some(b"A text with \xe9"), &[]);
    // An ordinal level with three labels.
    b.number(b"g", None, (F, 1, 0), &[9.0], false);
    // A number shown without decimals that holds a fraction, under a long name.
    b.number(b"V6_A", None, (F, 8, 0), &[], false);
    // The weights.
    b.number(b"w", Some(b"The weight"), (F, 8, 3), &[], false);
    let (one, two, three, nine) = (b.num(1.0), b.num(2.0), b.num(3.0), b.num(9.0));
    b.labels(&[(one, b"one"), (two, b"two"), (nine, b"none")], &[1]);
    // The labels of a set come in any order, and one may be of a value declared missing.
    b.labels(
        &[
            (eight(b"b"), b"Beta"),
            (eight(b"zz"), b"None given"),
            (eight(b"a"), b"Alpha"),
        ],
        &[3],
    );
    b.labels(
        &[
            (three, b"high"),
            (nine, b"refused"),
            (one, b"low"),
            (two, b"mid"),
        ],
        &[6],
    );
    b.i32(6);
    b.i32(2);
    b.text(b"The first line of the documents.", 80);
    b.text(b"The second.", 80);
    let machine = b.i32s(&[23, 0, 0, 720, 1, 1, if big { 1 } else { 2 }, 1252]);
    b.extension(3, 4, &machine);
    let mut numbers = Vec::new();
    for number in [SYSMIS, HIGHEST, lowest()] {
        numbers.extend(b.num(number));
    }
    b.extension(4, 8, &numbers);
    // The level, the width and the alignment of each of the seven variables.
    let mut display = Vec::new();
    for level in [3, 3, 1, 1, 2, 3, 3] {
        display.extend(b.i32s(&[level, 8, 1]));
    }
    b.extension(11, 4, &display);
    b.extension(13, 1, b"V6_A=a_much_longer_name\tn=n");
    // The number of cases again, in 64 bits, where the header gives it.
    if rows >= 0 {
        let mut cases = Build::new(big);
        cases.i64(1);
        cases.i64(i64::from(rows));
        b.extension(16, 8, &cases.out);
    }
    b.extension(20, 1, b"windows-1252");
    // An extension no reader knows.
    b.extension(99, 2, b"abcd");
    b.end();
    let raw = |value: f64| E::Raw(b.num(value));
    let word = |text: &[u8]| E::Raw(eight(text));
    let blank = E::Code(254);
    let missing = E::Code(255);
    // A small whole number, as the code that stands for it.
    let small = |value: i32| E::Code((value + 100) as u8);
    #[rustfmt::skip]
    let elements = [
        small(1), raw(0.5), word(b"a"), word(b"hello wo"), word(b"rld!"), small(1), small(1), small(1),
        small(2), small(-1), word(b"b"), blank, blank, small(2), small(2), small(1),
        small(9), raw(99.5), word(b"zz"), word(b"\xe9"), blank, small(3), raw(2.5), small(2),
        missing, small(151), word(b"a"), word(b"x"), blank, missing, small(4), raw(0.5),
        raw(1000.0), small(-99), word(b"b"), word(b"abcdefgh"), blank, small(9), small(5), raw(SYSMIS),
    ];
    b.data(packing, &elements, block);
    b.out
}

/// What the file of [`sink`] holds.
const SINK: &str = "\
n: Int | Label A count | ValueLabels {\"1\": \"one\", \"2\": \"two\", \"9\": \"none\"} | MissingCodes [\"9\", \"99\", \"999\"] | Measure scale | Format F4
    1 2 NA NA 1000
    Met { declared_missing: 1, beyond: 0, not_whole: 0, labels_dropped: false, week_as_day: false, kept_as_codes: None }
x: Float | MissingCodes [\"lowest..-1\", \"99.5\"] | Measure scale | Format F8.2
    0.5 NA NA 151.0 NA
    Met { declared_missing: 3, beyond: 0, not_whole: 0, labels_dropped: false, week_as_day: false, kept_as_codes: None }
t: Category | ValueLabels {\"a\": \"Alpha\", \"b\": \"Beta\", \"zz\": \"None given\"} | MissingCodes [\"zz\"] | Measure nominal | Format A6 | levels Alpha, Beta
    <Alpha> <Beta> NA <Alpha> <Beta>
    Met { declared_missing: 1, beyond: 0, not_whole: 0, labels_dropped: false, week_as_day: false, kept_as_codes: None }
s: Str | Label A text with é | Measure nominal | Format A12
    \"hello world!\" \"\" \"é\" \"x\" \"abcdefgh\"
g: Category, ordered | ValueLabels {\"1\": \"low\", \"2\": \"mid\", \"3\": \"high\", \"9\": \"refused\"} | MissingCodes [\"9\"] | Measure ordinal | Format F1 | levels low, mid, high
    <low> <mid> <high> NA NA
    Met { declared_missing: 1, beyond: 0, not_whole: 0, labels_dropped: false, week_as_day: false, kept_as_codes: None }
a_much_longer_name: Float | Measure scale | Format F8
    1.0 2.0 2.5 4.0 5.0
w: Float | Label The weight | Measure scale | Format F8.3
    1.0 1.0 2.0 0.5 NA
";

#[test]
fn a_file_laid_out_by_hand_is_read_as_it_was_laid_out() {
    let read = sav_read::read(&sink(false, 1, 5, 0), None).unwrap();
    assert_eq!(shown(&read), SINK);
    let facts = &read.facts;
    assert_eq!(facts.product, "@(#) SPSS DATA FILE laid out by hand");
    assert_eq!(facts.label, "Laid out by hand");
    assert_eq!(facts.packing, Packing::Codes);
    assert!(!facts.big_endian);
    assert_eq!(facts.encoding.as_deref(), Some("windows-1252"));
    assert_eq!(facts.documents, 2);
    assert_eq!(facts.weight.as_deref(), Some("w"));
    assert_eq!(sav_read::encoding(&sink(false, 1, 5, 0)), Ok(None));
    let schema = sav_read::schema(&sink(false, 1, 5, 0), None).unwrap();
    let types: Vec<(&str, ColumnType)> = schema.iter().map(|(n, ty)| (n.as_str(), *ty)).collect();
    assert_eq!(types[0], ("n", ColumnType::Int));
    assert_eq!(types[2], ("t", ColumnType::Category));
    assert_eq!(types[5], ("a_much_longer_name", ColumnType::Float));
}

/// The same table whichever byte comes first and however the data are packed, whether the
/// header counts the cases or not, and wherever the blocks of the zlib packing are cut.
#[test]
fn the_order_of_bytes_and_the_packing_change_nothing() {
    for big in [false, true] {
        for (packing, rows, block) in [
            (0, 5, 0),
            (0, -1, 0),
            (1, 5, 0),
            (1, -1, 0),
            (2, 5, 1 << 20),
            (2, -1, 1 << 20),
            (2, 5, 7),
            (2, 5, 1),
        ] {
            let bytes = sink(big, packing, rows, block);
            let read = sav_read::read(&bytes, None).unwrap();
            assert_eq!(shown(&read), SINK, "{big} {packing} {rows} {block}");
            assert_eq!(read.facts.big_endian, big);
            let packed = [Packing::Plain, Packing::Codes, Packing::Zlib][packing as usize];
            assert_eq!(read.facts.packing, packed);
        }
    }
}

/// Seconds counted from 14 October 1582 for a day counted from 1970 and a time into it.
fn seconds(day: i64, into: f64) -> f64 {
    (day + 141_428) as f64 * 86_400.0 + into
}

/// A file of one number in each of the formats given, with the values given in each.
fn formats(kinds: &[u8], values: &[f64]) -> Vec<u8> {
    let mut b = Build::new(false);
    b.header(0, 0, values.len() as i32, b"");
    for (at, kind) in kinds.iter().enumerate() {
        b.number(
            format!("v{at}").as_bytes(),
            None,
            (*kind, 20, 0),
            &[],
            false,
        );
    }
    b.end();
    for value in values {
        for _ in kinds {
            let raw = b.num(*value);
            b.out.extend(raw);
        }
    }
    b.out
}

#[test]
fn a_number_is_read_by_what_its_format_shows() {
    // Noon of 15 March 2020, the first second of 1970, a day before 1970 at its last
    // second, a missing value, and a number beyond every calendar.
    let values = [
        seconds(18_336, 43_200.0),
        seconds(0, 0.0),
        seconds(-1, 86_399.0),
        SYSMIS,
        1e300,
    ];
    // DATE, ADATE, JDATE, EDATE, SDATE and WKYR are days.
    let read = sav_read::read(&formats(&[20, 23, 24, 38, 39, 30], &values), None).unwrap();
    for (at, (_, column)) in read.table.columns().enumerate() {
        assert_eq!(column.ty(), ColumnType::Date);
        let days: Vec<Option<i32>> = (0..5)
            .map(|row| match column.get(row) {
                Some(Value::Date(day)) => Some(day),
                _ => None,
            })
            .collect();
        assert_eq!(days, [Some(18_336), Some(0), Some(-1), None, None]);
        let met = &read.facts.met[at];
        assert_eq!(
            (met.not_whole, met.beyond, met.week_as_day),
            (2, 1, at == 5)
        );
    }
    // DATETIME and YMDHMS are moments, to the microsecond.
    let read = sav_read::read(&formats(&[22, 41], &values), None).unwrap();
    for (_, column) in read.table.columns() {
        assert_eq!(column.ty(), ColumnType::DateTime);
        let moments: Vec<Option<i64>> = (0..5)
            .map(|row| match column.get(row) {
                Some(Value::DateTime(at)) => Some(at),
                _ => None,
            })
            .collect();
        assert_eq!(
            moments,
            [
                Some((18_336 * 86_400 + 43_200) * 1_000_000),
                Some(0),
                Some(-1_000_000),
                None,
                None
            ]
        );
    }
    let half = sav_read::read(
        &formats(&[22], &[seconds(0, 0.5), seconds(-1, 86_399.25)]),
        None,
    )
    .unwrap();
    let column = half.table.columns().next().unwrap().1;
    assert_eq!(column.get(0), Some(Value::DateTime(500_000)));
    assert_eq!(column.get(1), Some(Value::DateTime(-750_000)));
    // TIME, DTIME and MTIME are spans of time.
    let read = sav_read::read(
        &formats(&[21, 25, 40], &[90_000.0, 1.5, -2.0, SYSMIS, 1e300]),
        None,
    )
    .unwrap();
    for (at, (_, column)) in read.table.columns().enumerate() {
        assert_eq!(
            column.ty(),
            ColumnType::Opaque(zeff_columns::Opaque::Duration)
        );
        let spans: Vec<String> = (0..5).map(|row| format!("{:?}", column.get(row))).collect();
        assert_eq!(
            spans,
            [
                "Some(Opaque(\"1d 01:00\"))",
                "Some(Opaque(\"00:00:01.5\"))",
                "Some(Opaque(\"-00:00:02\"))",
                "Some(Na)",
                "Some(Na)"
            ]
        );
        assert_eq!(read.facts.met[at].beyond, 1);
    }
    // MOYR is a month and QYR a quarter, counted from 1970.
    let firsts = [
        seconds(18_322, 0.0),
        seconds(0, 0.0),
        seconds(-31, 0.0),
        SYSMIS,
        1e300,
    ];
    let read = sav_read::read(&formats(&[28, 29], &firsts), None).unwrap();
    let periods: Vec<Vec<String>> = read
        .table
        .columns()
        .map(|(_, column)| (0..5).map(|row| format!("{:?}", column.get(row))).collect())
        .collect();
    assert_eq!(
        periods[0],
        [
            "Some(Opaque(\"2020-03\"))",
            "Some(Opaque(\"1970-01\"))",
            "Some(Opaque(\"1969-12\"))",
            "Some(Na)",
            "Some(Na)"
        ]
    );
    assert_eq!(
        periods[1],
        [
            "Some(Opaque(\"2020Q1\"))",
            "Some(Opaque(\"1970Q1\"))",
            "Some(Opaque(\"1969Q4\"))",
            "Some(Na)",
            "Some(Na)"
        ]
    );
    assert_eq!(read.facts.met[0].not_whole, 0);
    // A day inside the month is read as the month, and counted.
    let read = sav_read::read(&formats(&[28], &values), None).unwrap();
    assert_eq!(read.facts.met[0].not_whole, 2);
    let read = sav_read::read(&formats(&[28], &[seconds(18_336, 0.0)]), None).unwrap();
    assert_eq!(read.facts.met[0].not_whole, 1);
    // Before 14 October 1582 the seconds are below zero, and still lie in the day and the
    // second before.
    let read = sav_read::read(&formats(&[20, 22, 21], &[-1.5]), None).unwrap();
    let before: Vec<Option<Value<'_>>> = read.table.columns().map(|(_, c)| c.get(0)).collect();
    assert_eq!(before[0], Some(Value::Date(-141_429)));
    assert_eq!(
        before[1],
        Some(Value::DateTime(-141_428 * 86_400 * 1_000_000 - 1_500_000))
    );
    assert_eq!(format!("{:?}", before[2]), "Some(Opaque(\"-00:00:01.5\"))");
    // The part of a second is rounded to the microsecond: the smallest step a double takes
    // after 1970 is a little under two of them.
    let step = sav_read::read(&formats(&[22], &[seconds(0, 0.0) + 1.0 / 524_288.0]), None).unwrap();
    assert_eq!(
        step.table.columns().next().unwrap().1.get(0),
        Some(Value::DateTime(2))
    );
    // WKDAY and MONTH are numbers, and so is every format that shows a number.
    let read = sav_read::read(&formats(&[26, 27, 5, 3, 17, 31], &[3.0]), None).unwrap();
    for (_, column) in read.table.columns() {
        assert_eq!(column.ty(), ColumnType::Int);
        assert_eq!(column.get(0), Some(Value::Int(3)));
    }
    let formats_kept: Vec<&str> = read
        .table
        .columns()
        .map(|(_, column)| {
            column
                .metadata()
                .get(zeff_columns::MetadataKey::Format)
                .unwrap()
        })
        .collect();
    assert_eq!(
        formats_kept,
        ["WKDAY20", "MONTH20", "F20", "COMMA20", "E20", "PCT20"]
    );
}

/// A whole number is an Int only where it is shown without decimals and every value is
/// whole and within what a double counts without a gap.
#[test]
fn a_number_is_whole_where_every_value_is() {
    let one = |format: (u8, u8, u8), values: &[f64]| {
        let mut b = Build::new(false);
        b.header(0, 0, -1, b"");
        b.number(b"v", None, format, &[], false);
        b.end();
        for value in values {
            let raw = b.num(*value);
            b.out.extend(raw);
        }
        let read = sav_read::read(&b.out, None).unwrap();
        read.table.columns().next().unwrap().1.ty()
    };
    assert_eq!(one((F, 8, 0), &[1.0, -2.0, SYSMIS]), ColumnType::Int);
    assert_eq!(one((F, 8, 0), &[]), ColumnType::Int);
    assert_eq!(one((F, 8, 0), &[9_007_199_254_740_992.0]), ColumnType::Int);
    assert_eq!(one((F, 8, 0), &[1.8e16]), ColumnType::Float);
    assert_eq!(one((F, 8, 0), &[1.0, 2.5]), ColumnType::Float);
    assert_eq!(one((F, 8, 2), &[1.0, 2.0]), ColumnType::Float);
    assert_eq!(one((F, 8, 0), &[f64::INFINITY]), ColumnType::Float);
}

/// A text wider than 255 bytes is cut into records of 255 bytes, one for each 252 of its
/// width, and the dictionary says in an extension how wide the whole is.
fn wide(width: usize, values: &[&[u8]]) -> Vec<u8> {
    let mut b = Build::new(false);
    b.header(1, 0, values.len() as i32, b"");
    let records = width.div_ceil(252);
    let mut widths = vec![255; records];
    widths[records - 1] = width - 252 * (records - 1);
    for (at, width) in widths.iter().enumerate() {
        let name = if at == 0 {
            "WIDE".to_owned()
        } else {
            format!("WIDE{at}")
        };
        b.string(name.as_bytes(), *width, None, &[]);
    }
    b.number(b"after", None, (F, 8, 0), &[], false);
    let mut measures = Vec::new();
    for _ in 0..=records {
        measures.extend(b.i32s(&[1, 8, 0]));
    }
    b.extension(11, 4, &measures);
    b.extension(14, 1, format!("WIDE={width:05}\0\t").as_bytes());
    b.extension(13, 1, b"WIDE=wide_text");
    b.end();
    let mut elements = Vec::new();
    for (row, value) in values.iter().enumerate() {
        // Each record but the last holds 255 bytes of the text, in 256.
        let mut left: &[u8] = value;
        for width in &widths {
            let here = left.len().min(*width);
            let mut held = left[..here].to_vec();
            left = &left[here..];
            held.resize(width.next_multiple_of(8), b' ');
            for piece in held.chunks(8) {
                elements.push(E::Raw(eight(piece)));
            }
        }
        assert!(left.is_empty());
        elements.push(E::Code(100 + row as u8));
    }
    b.out.extend(coded(&elements));
    b.out
}

#[test]
fn a_text_wider_than_255_bytes_is_put_together() {
    for width in [256, 300, 504, 505, 1_000, 32_767] {
        let full: Vec<u8> = (0..width).map(|at| b'a' + (at % 26) as u8).collect();
        let read =
            sav_read::read(&wide(width, &[&full, b"", b"short", &full[..255]]), None).unwrap();
        assert_eq!(read.table.names(), ["wide_text", "after"], "{width}");
        let column = read.table.columns().next().unwrap().1;
        assert_eq!(column.ty(), ColumnType::Str);
        assert_eq!(
            column.metadata().get(zeff_columns::MetadataKey::Format),
            Some(format!("A{width}").as_str())
        );
        let texts: Vec<String> = (0..4)
            .map(|row| match column.get(row) {
                Some(Value::Str(text)) => text.to_owned(),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(texts[0].as_bytes(), full, "{width}");
        assert_eq!(texts[1], "");
        assert_eq!(texts[2], "short");
        assert_eq!(texts[3].as_bytes(), &full[..255]);
        let after = read.table.columns().nth(1).unwrap().1;
        assert_eq!(after.get(3), Some(Value::Int(3)));
    }
    // A dictionary that says a text is wider than its records hold is damaged.
    let mut short = wide(300, &[]);
    let at = short.windows(10).position(|w| w == b"WIDE=00300").unwrap();
    short[at + 5..at + 10].copy_from_slice(b"09000");
    assert!(matches!(
        sav_read::read(&short, None),
        Err(SavError::Damaged(_))
    ));
    short[at + 5..at + 10].copy_from_slice(b"00012");
    assert!(matches!(
        sav_read::read(&short, None),
        Err(SavError::Damaged(_))
    ));
}

/// The labels and the missing values of a text wider than eight bytes stand in extensions
/// of their own, by the name of the variable.
#[test]
fn the_labels_and_missing_values_of_a_longer_text_are_read() {
    let file = |level: i32, values: &[&[u8]]| {
        let mut b = Build::new(true);
        b.header(1, 0, -1, b"");
        b.string(b"town", 12, None, &[]);
        let level = b.i32s(&[level, 12, 0]);
        b.extension(11, 4, &level);
        let mut labels = Build::new(true);
        labels.i32(4);
        labels.out.extend(b"town");
        labels.i32(12);
        labels.i32(2);
        for (value, label) in [
            (&b"Northampton "[..], &b"A town of the Midlands"[..]),
            (b"York        ", b"A city"),
        ] {
            labels.i32(value.len() as i32);
            labels.out.extend(value);
            labels.i32(label.len() as i32);
            labels.out.extend(label);
        }
        b.extension(21, 1, &labels.out);
        let mut missing = Build::new(true);
        missing.i32(4);
        missing.out.extend(b"town");
        missing.out.push(1);
        missing.i32(8);
        missing.out.extend(b"unknown ");
        b.extension(22, 1, &missing.out);
        b.end();
        let mut elements = Vec::new();
        for value in values {
            let mut padded = value.to_vec();
            padded.resize(16, b' ');
            elements.push(E::Raw(eight(&padded[..8])));
            elements.push(E::Raw(eight(&padded[8..])));
        }
        b.out.extend(coded(&elements));
        b.out
    };
    let labelled = file(1, &[b"York", b"Northampton", b"unknown", b"York"]);
    assert_eq!(
        table_of(&labelled),
        "town: Category | ValueLabels {\"Northampton\": \"A town of the Midlands\", \"York\": \"A city\"} | MissingCodes [\"unknown\"] | Measure nominal | Format A12 | levels A town of the Midlands, A city
    <A city> <A town of the Midlands> NA <A city>
    Met { declared_missing: 1, beyond: 0, not_whole: 0, labels_dropped: false, week_as_day: false, kept_as_codes: None }
"
    );
    // A value without a label keeps the variable as text, and the reading says why.
    let read = sav_read::read(&file(1, &[b"York", b"Leeds"]), None).unwrap();
    let column = read.table.columns().next().unwrap().1;
    assert_eq!(column.ty(), ColumnType::Str);
    assert_eq!(
        read.facts.met[0].kept_as_codes,
        Some(KeptAsCodes::Unlabelled)
    );
    // A level that is scale, or not known, makes no Category.
    for level in [0, 3] {
        let read = sav_read::read(&file(level, &[b"York"]), None).unwrap();
        assert_eq!(read.table.columns().next().unwrap().1.ty(), ColumnType::Str);
        assert_eq!(read.facts.met[0].kept_as_codes, None);
    }
}

/// A small file of one number and one text, with the extensions given before its end.
fn small(extensions: impl FnOnce(&mut Build), text: &[u8]) -> Vec<u8> {
    let mut b = Build::new(false);
    b.header(1, 0, 1, b"");
    b.number(b"n", None, (F, 8, 0), &[], false);
    b.string(b"s", 8, Some(text), &[]);
    extensions(&mut b);
    b.end();
    b.out.extend(coded(&[E::Code(101), E::Raw(eight(text))]));
    b.out
}

#[test]
fn the_text_is_read_in_the_encoding_the_file_names() {
    // No encoding named: Windows-1252.
    assert!(table_of(&small(|_| {}, b"caf\xe9")).contains("\"café\""));
    // UTF-8 by name, and by the number of its code page.
    let utf8 = small(|b| b.extension(20, 1, b"UTF-8"), "café".as_bytes());
    assert!(table_of(&utf8).contains("\"café\""));
    let page = |page: i32| {
        move |b: &mut Build| {
            let machine = b.i32s(&[20, 0, 0, 720, 1, 1, 2, page]);
            b.extension(3, 4, &machine);
        }
    };
    assert!(table_of(&small(page(65_001), "café".as_bytes())).contains("\"café\""));
    assert!(table_of(&small(page(1252), b"caf\xe9")).contains("\"café\""));
    for latin in [2, 3, 1252, 20_127, 28_591] {
        assert!(table_of(&small(page(latin), b"caf\xe9")).contains("\"café\""));
    }
    for name in [
        &b"windows-1252"[..],
        b"CP1252",
        b"ISO-8859-1",
        b"iso8859-1",
        b"latin1",
        b"US-ASCII",
        b"ascii",
        b"ANSI_X3.4-1968",
        b"WINDOWS-1252   ",
    ] {
        let file = small(|b| b.extension(20, 1, name), b"caf\xe9");
        assert!(table_of(&file).contains("\"café\""));
        assert_eq!(sav_read::encoding(&file), Ok(None));
    }
    let lower = small(|b| b.extension(20, 1, b"utf8"), "café".as_bytes());
    assert!(table_of(&lower).contains("\"café\""));
    // Bytes that are not UTF-8 in a file that says it is: refused, with the place.
    let not_utf8 = small(|b| b.extension(20, 1, b"UTF-8"), b"caf\xe9");
    assert_eq!(
        sav_read::read(&not_utf8, None).err(),
        Some(SavError::Text(Place::Label("s".to_owned())))
    );
    // Another encoding, by name or by code page, is read with the caller's decoder alone.
    let greek = |bytes: &[u8]| -> Option<String> {
        Some(
            bytes
                .iter()
                .map(|b| if *b == 0xe1 { 'α' } else { char::from(*b) })
                .collect(),
        )
    };
    for (file, name) in [
        (small(page(1253), b"\xe1"), "cp1253"),
        (
            small(|b| b.extension(20, 1, b"windows-1253"), b"\xe1"),
            "windows-1253",
        ),
    ] {
        assert_eq!(sav_read::encoding(&file), Ok(Some(name.to_owned())));
        assert_eq!(
            sav_read::read(&file, None).err(),
            Some(SavError::Encoding(name.to_owned()))
        );
        let read = sav_read::read(&file, Some(&greek)).unwrap();
        assert!(shown(&read).contains("\"α\""));
        assert_eq!(read.facts.encoding.as_deref(), Some(name));
    }
    // The name wins over the code page, as in the files SPSS writes.
    let both = small(
        |b| {
            page(1253)(b);
            b.extension(20, 1, b"UTF-8");
        },
        "café".as_bytes(),
    );
    assert!(table_of(&both).contains("\"café\""));
    // A file written in EBCDIC is not read, and says so.
    assert_eq!(
        sav_read::read(&small(page(1), b"x"), None).err(),
        Some(SavError::Unread("written in EBCDIC"))
    );
    assert_eq!(
        sav_read::read(&[0x5b, 0xc6, 0xd3, 0xf2, 0x40], None).err(),
        Some(SavError::Unread("written in EBCDIC"))
    );
}

/// What a file that is not as the format lays it out is refused with.
fn refused(bytes: &[u8]) -> SavError {
    sav_read::read(bytes, None).expect_err("a file that is not whole")
}

#[test]
fn a_file_that_is_not_as_the_format_lays_it_out_is_refused() {
    assert_eq!(refused(b""), SavError::NotSpss);
    assert_eq!(refused(b"PAR1 and then more"), SavError::NotSpss);
    assert_eq!(refused(b"$FL2"), SavError::Cut("the header"));
    let whole = sink(false, 1, 5, 0);
    // Where each part of the header lies.
    let with = |at: usize, bytes: &[u8]| {
        let mut changed = whole.clone();
        changed[at..at + bytes.len()].copy_from_slice(bytes);
        changed
    };
    assert!(matches!(
        refused(&with(64, &[9, 9, 9, 9])),
        SavError::Damaged(_)
    ));
    assert!(matches!(
        refused(&with(72, &[3, 0, 0, 0])),
        SavError::Damaged(_)
    ));
    // A record of a kind there is not, where the first variable stands.
    assert!(matches!(
        refused(&with(176, &[5, 0, 0, 0])),
        SavError::Damaged(_)
    ));
    // A width, a mark of a label and a count of missing values that there are not.
    assert!(matches!(
        refused(&with(180, &[0, 1, 0, 0])),
        SavError::Damaged(_)
    ));
    assert!(matches!(
        refused(&with(184, &[2, 0, 0, 0])),
        SavError::Damaged(_)
    ));
    assert!(matches!(
        refused(&with(188, &[4, 0, 0, 0])),
        SavError::Damaged(_)
    ));
    // A range of missing values has two ends, with one value beside them or none: a count
    // of -1 would be a range of one end (step 8b, found by the fuzzing).
    for count in [-1_i32, -4] {
        assert_eq!(
            refused(&with(188, &count.to_le_bytes())),
            SavError::Damaged(format!(
                "a variable declares its missing values in a way there is not, {count}"
            ))
        );
    }
    // The header says six cases and the data hold five.
    assert_eq!(refused(&sink(false, 1, 6, 0)), SavError::Cut("the data"));
    assert_eq!(refused(&sink(false, 0, 6, 0)), SavError::Cut("the data"));
    assert_eq!(refused(&sink(true, 2, 6, 64)), SavError::Cut("the data"));
    // The data end inside a case.
    let plain = sink(false, 0, -1, 0);
    assert_eq!(
        refused(&plain[..plain.len() - 3]),
        SavError::Cut("the data")
    );
    let cut = &whole[..whole.len() - 9];
    assert_eq!(refused(cut), SavError::Cut("the data"));

    // A text that continues where none begins, labels without their variables, a text with
    // a range of missing values, two variables of one name.
    let made = |make: &dyn Fn(&mut Build)| {
        let mut b = Build::new(false);
        b.header(1, 0, 0, b"");
        make(&mut b);
        b.end();
        b.out
    };
    let damaged: [&dyn Fn(&mut Build); 7] = [
        // A text of twelve bytes with one eight, with three, and one of eight bytes with two.
        &|b| {
            b.variable(12, b"s", None, (A, 12, 0), 0, &[]);
            b.number(b"n", None, (F, 8, 0), &[], false);
        },
        &|b| {
            b.string(b"s", 12, None, &[]);
            b.variable(-1, b"", None, (0, 0, 0), 0, &[]);
        },
        &|b| {
            b.string(b"s", 8, None, &[]);
            b.variable(-1, b"", None, (0, 0, 0), 0, &[]);
        },
        &|b| b.variable(-1, b"", None, (0, 0, 0), 0, &[]),
        &|b| {
            b.number(b"n", None, (F, 8, 0), &[], false);
            b.variable(-1, b"", None, (0, 0, 0), 0, &[]);
        },
        &|b| {
            b.number(b"n", None, (F, 8, 0), &[], false);
            b.i32(3);
            b.i32(0);
            b.i32(7);
        },
        &|b| b.variable(4, b"s", None, (A, 4, 0), -2, &[[b' '; 8], [b' '; 8]]),
    ];
    for make in damaged {
        assert!(matches!(refused(&made(make)), SavError::Damaged(_)));
    }
    let twice = made(&|b| {
        b.number(b"n", None, (F, 8, 0), &[], false);
        b.number(b"n", None, (F, 8, 0), &[], false);
    });
    assert_eq!(refused(&twice), SavError::RepeatedName("n".to_owned()));
    let renamed = made(&|b| {
        b.number(b"a", None, (F, 8, 0), &[], false);
        b.number(b"b", None, (F, 8, 0), &[], false);
        b.extension(13, 1, b"a=same\tb=same");
    });
    assert_eq!(refused(&renamed), SavError::RepeatedName("same".to_owned()));
    // Numbers that are not IEEE doubles.
    let vax = made(&|b| {
        let machine = b.i32s(&[20, 0, 0, 720, 2, 1, 2, 1252]);
        b.extension(3, 4, &machine);
    });
    assert_eq!(
        refused(&vax),
        SavError::Unread("with numbers that are not IEEE doubles")
    );

    // In the data: blanks where a number stands, a number where a text stands.
    let data = |elements: &[E]| {
        let mut b = Build::new(false);
        b.header(1, 0, -1, b"");
        b.number(b"n", None, (F, 8, 0), &[], false);
        b.string(b"s", 4, None, &[]);
        b.end();
        b.out.extend(coded(elements));
        b.out
    };
    assert!(sav_read::read(&data(&[E::Code(101), E::Code(254)]), None).is_ok());
    assert!(matches!(
        refused(&data(&[E::Code(254), E::Code(254)])),
        SavError::Damaged(_)
    ));
    assert!(matches!(
        refused(&data(&[E::Code(101), E::Code(101)])),
        SavError::Damaged(_)
    ));
    assert!(matches!(
        refused(&data(&[E::Code(101), E::Code(255)])),
        SavError::Damaged(_)
    ));
    // The code that ends the data, at the end of a case and inside one.
    let ended = sav_read::read(
        &data(&[E::Code(101), E::Code(254), E::Code(252), E::Code(101)]),
        None,
    );
    assert_eq!(ended.unwrap().table.rows(), 1);
    assert_eq!(
        refused(&data(&[E::Code(101), E::Code(252)])),
        SavError::Cut("the data")
    );
}

#[test]
fn what_a_dictionary_holds_beyond_the_format_is_passed_over() {
    let made = |make: &dyn Fn(&mut Build)| {
        let mut b = Build::new(false);
        b.header(1, 0, -1, b"");
        b.number(b"n", None, (F, 8, 0), &[], false);
        b.string(b"s", 12, None, &[]);
        make(&mut b);
        b.end();
        b.out
            .extend(coded(&[E::Code(101), E::Code(254), E::Code(254)]));
        b.out
    };
    let plain = table_of(&made(&|_| {}));
    assert_eq!(
        plain,
        "n: Int | Format F8\n    1\ns: Str | Format A12\n    \"\"\n"
    );
    let passed: [&dyn Fn(&mut Build); 6] = [
        // Labels for a place that is no variable's: the second eight of the text, and
        // places beyond the case.
        &|b| {
            let one = b.num(1.0);
            b.labels(&[(one, b"one")], &[3, 0, 9, 1_000_000, 1, 1]);
        },
        // Levels for another number of variables than the file has.
        &|b| {
            let levels = b.i32s(&[1, 8, 0]);
            b.extension(11, 4, &levels);
        },
        // A long name, a wide text, labels and missing values for variables there are not.
        &|b| b.extension(13, 1, b"zz=other\t=\tnothing"),
        &|b| {
            let mut labels = Build::new(false);
            labels.i32(2);
            labels.out.extend(b"zz");
            labels.i32(12);
            labels.i32(1);
            labels.i32(1);
            labels.out.extend(b"a");
            labels.i32(1);
            labels.out.extend(b"b");
            b.extension(21, 1, &labels.out);
        },
        &|b| {
            let mut missing = Build::new(false);
            missing.i32(2);
            missing.out.extend(b"zz");
            missing.out.push(1);
            missing.i32(8);
            missing.out.extend(b"unknown ");
            b.extension(22, 1, &missing.out);
        },
        // Extensions of kinds and sizes the reader does not know.
        &|b| {
            b.extension(3, 2, b"abcd");
            b.extension(4, 4, b"abcd");
            b.extension(17, 1, b"attributes");
            b.extension(1_000, 8, &[0; 16]);
        },
    ];
    for (at, make) in passed.iter().enumerate() {
        let expected = if at == 0 {
            plain.replace("n: Int |", "n: Int | ValueLabels {\"1\": \"one\"} |")
        } else {
            plain.clone()
        };
        assert_eq!(table_of(&made(make)), expected, "{at}");
    }
    // A file without variables is a table without columns.
    let mut none = Build::new(false);
    none.header(1, 0, -1, b"");
    none.end();
    none.out.extend([101, 0, 0, 0, 0, 0, 0, 0]);
    let read = sav_read::read(&none.out, None).unwrap();
    assert_eq!((read.table.rows(), read.table.n_cols()), (0, 0));
}

/// What the header and the extensions say of the numbers of a file.
#[test]
fn the_header_and_the_extensions_say_how_the_numbers_are_read() {
    // The variable the cases are weighted by: a number, by the place of its eight.
    let whole = sink(false, 1, 5, 0);
    let weight = |place: i32| {
        let mut changed = whole.clone();
        changed[76..80].copy_from_slice(&place.to_le_bytes());
        sav_read::read(&changed, None).unwrap().facts.weight
    };
    assert_eq!(weight(8).as_deref(), Some("w"));
    assert_eq!(weight(1).as_deref(), Some("n"));
    assert_eq!(weight(7).as_deref(), Some("a_much_longer_name"));
    for none in [0, -1, 3, 4, 5, 9, 100] {
        assert_eq!(weight(none), None, "{none}");
    }
    // The number a code stands above: 101 is 1 above 100 and 11 above 90.
    let mut biased = small(|_| {}, b"x");
    assert!(table_of(&biased).starts_with("n: Int | Format F8\n    1\n"));
    biased[84..92].copy_from_slice(&90.0f64.to_le_bytes());
    assert!(table_of(&biased).starts_with("n: Int | Format F8\n    11\n"));
    // The cases the header counts, and the count an extension gives in its place.
    let three = formats(&[F], &[1.0, 2.0, 3.0]);
    let said = |rows: i32| {
        let mut changed = three.clone();
        changed[80..84].copy_from_slice(&rows.to_le_bytes());
        sav_read::read(&changed, None).map(|read| read.table.rows())
    };
    assert_eq!(said(3), Ok(3));
    assert_eq!(said(2), Ok(2));
    assert_eq!(said(0), Ok(0));
    assert_eq!(said(-1), Ok(3));
    assert_eq!(said(4), Err(SavError::Cut("the data")));
    let mut more = small(|_| {}, b"x");
    more[80..84].copy_from_slice(&2i32.to_le_bytes());
    assert_eq!(refused(&more), SavError::Cut("the data"));
    let counted = |rows: i64| {
        small(
            |b| {
                let mut cases = Build::new(false);
                cases.i64(1);
                cases.i64(rows);
                b.extension(16, 8, &cases.out);
            },
            b"x",
        )
    };
    assert_eq!(sav_read::read(&counted(1), None).unwrap().table.rows(), 1);
    assert_eq!(sav_read::read(&counted(0), None).unwrap().table.rows(), 0);
    assert_eq!(refused(&counted(2)), SavError::Cut("the data"));
    // A count below zero is none, and the header's stands.
    assert_eq!(sav_read::read(&counted(-1), None).unwrap().table.rows(), 1);

    // The value that is missing, and the ends of the numbers, as the file names them.
    let mut b = Build::new(false);
    b.header(0, 0, 5, b"");
    b.number(b"low", None, (F, 8, 0), &[-1_000.0, -5.0], true);
    b.number(b"high", None, (F, 8, 0), &[5.0, 1_000.0], true);
    b.number(b"both", None, (F, 8, 0), &[-1_000.0, 1_000.0], true);
    b.number(b"inside", None, (F, 8, 0), &[-999.0, 999.0], true);
    let mut ends = Vec::new();
    for number in [-1.0, 1_000.0, -1_000.0] {
        ends.extend(b.num(number));
    }
    b.extension(4, 8, &ends);
    b.end();
    for value in [-1.0, 2.0, -1_000.0, 1_000.0, 7.0] {
        for _ in 0..4 {
            let raw = b.num(value);
            b.out.extend(raw);
        }
    }
    let met = |declared: usize| {
        format!(
            "    Met {{ declared_missing: {declared}, beyond: 0, not_whole: 0, labels_dropped: false, \
             week_as_day: false, kept_as_codes: None }}\n"
        )
    };
    let expected = [
        "low: Int | MissingCodes [\"lowest..-5\"] | Format F8\n    NA 2 NA 1000 7\n",
        &met(1),
        "high: Int | MissingCodes [\"5..highest\"] | Format F8\n    NA 2 -1000 NA NA\n",
        &met(2),
        "both: Int | MissingCodes [\"lowest..highest\"] | Format F8\n    NA NA NA NA NA\n",
        &met(4),
        "inside: Int | MissingCodes [\"-999..999\"] | Format F8\n    NA NA -1000 1000 NA\n",
        &met(2),
    ];
    assert_eq!(table_of(&b.out), expected.concat());
}

/// The level of each variable stands in an extension, as two numbers or as three.
#[test]
fn the_level_and_the_labels_say_what_is_a_category() {
    let file = |each: usize, levels: [i32; 3], labels: &[(f64, &[u8])], kind: u8| {
        let mut b = Build::new(false);
        b.header(1, 0, -1, b"");
        b.number(b"a", None, (kind, 8, 0), &[], false);
        b.number(b"b", None, (F, 8, 0), &[], false);
        b.number(b"c", None, (F, 8, 0), &[], false);
        let labels: Vec<([u8; 8], &[u8])> = labels
            .iter()
            .map(|(value, label)| (b.num(*value), *label))
            .collect();
        b.labels(&labels, &[1, 2]);
        let mut display = Vec::new();
        for level in levels {
            display.extend(b.i32s(&[level, 8, 0][..each]));
        }
        b.extension(11, 4, &display);
        b.end();
        b.out
            .extend(coded(&[E::Code(101), E::Code(102), E::Code(103)]));
        b.out
    };
    let two: &[(f64, &[u8])] = &[(1.0, b"one"), (2.0, b"two")];
    for each in [2, 3] {
        let read = sav_read::read(&file(each, [1, 2, 3], two, F), None).unwrap();
        assert_eq!(
            shown(&read),
            "a: Category | ValueLabels {\"1\": \"one\", \"2\": \"two\"} | Measure nominal | Format F8 | levels one, two
    <one>
b: Category, ordered | ValueLabels {\"1\": \"one\", \"2\": \"two\"} | Measure ordinal | Format F8 | levels one, two
    <two>
c: Int | Measure scale | Format F8
    3
"
        );
    }
    // Another number of numbers for each variable says nothing of any.
    let read = sav_read::read(&file(1, [1, 2, 3], two, F), None).unwrap();
    assert!(
        read.table
            .columns()
            .all(|(_, column)| column.ty() == ColumnType::Int)
    );
    // Two codes with one label: the codes are kept, and the reading says why.
    let same: &[(f64, &[u8])] = &[(1.0, b"yes"), (2.0, b"yes")];
    let read = sav_read::read(&file(3, [1, 1, 1], same, F), None).unwrap();
    assert_eq!(read.table.columns().next().unwrap().1.ty(), ColumnType::Int);
    assert_eq!(
        read.facts.met[0].kept_as_codes,
        Some(KeptAsCodes::RepeatedLabel)
    );
    assert_eq!(
        read.facts.met[1].kept_as_codes,
        Some(KeptAsCodes::RepeatedLabel)
    );
    assert_eq!(read.facts.met[2].kept_as_codes, None);
    // A date holds no labels: they are left out, and the reading says so.
    let read = sav_read::read(&file(3, [1, 1, 1], two, 20), None).unwrap();
    let date = read.table.columns().next().unwrap().1;
    assert_eq!(date.ty(), ColumnType::Date);
    assert!(
        date.metadata()
            .get(zeff_columns::MetadataKey::ValueLabels)
            .is_none()
    );
    assert!(read.facts.met[0].labels_dropped);
    assert!(!read.facts.met[1].labels_dropped);
    assert_eq!(
        read.table.columns().nth(1).unwrap().1.ty(),
        ColumnType::Category
    );
}

/// A set of labels may be given to any number of variables, so the labels are counted for
/// each variable they are given to and held to two million.
#[test]
fn the_labels_of_a_file_are_held_to_two_million() {
    let file = |variables: usize, labels: usize, slots: &[i32]| {
        let mut b = Build::new(false);
        b.header(1, 0, 0, b"");
        for at in 0..variables {
            b.number(format!("v{at}").as_bytes(), None, (F, 8, 0), &[], false);
        }
        let values: Vec<[u8; 8]> = (0..labels).map(|at| b.num(at as f64)).collect();
        let labels: Vec<([u8; 8], &[u8])> =
            values.iter().map(|value| (*value, &b"l"[..])).collect();
        b.labels(&labels, slots);
        b.end();
        b.out
    };
    let all = |variables: i32| (1..=variables).collect::<Vec<i32>>();
    let read = sav_read::read(&file(2_000, 1_000, &all(2_000)), None).unwrap();
    assert_eq!(read.table.n_cols(), 2_000);
    assert_eq!(
        refused(&file(2_001, 1_000, &all(2_001))),
        SavError::Unread("with more than two million value labels over its variables")
    );
    // A set gives a variable its labels once, however often it names it.
    let read = sav_read::read(&file(2, 1_000, &[1; 100_000]), None).unwrap();
    let labels = read
        .table
        .columns()
        .next()
        .unwrap()
        .1
        .metadata()
        .get(zeff_columns::MetadataKey::ValueLabels);
    assert_eq!(labels.unwrap().matches(": \"l\"").count(), 1_000);
    assert!(
        read.table
            .columns()
            .nth(1)
            .unwrap()
            .1
            .metadata()
            .get(zeff_columns::MetadataKey::ValueLabels)
            .is_none()
    );
    // The labels of a longer text are counted with the rest.
    let mut b = Build::new(false);
    b.header(1, 0, 0, b"");
    b.string(b"town", 12, None, &[]);
    for at in 0..2_000 {
        b.number(format!("v{at}").as_bytes(), None, (F, 8, 0), &[], false);
    }
    let values: Vec<[u8; 8]> = (0..1_000).map(|at| b.num(f64::from(at))).collect();
    let labels: Vec<([u8; 8], &[u8])> = values.iter().map(|value| (*value, &b"l"[..])).collect();
    let slots: Vec<i32> = (3..=2_002).collect();
    b.labels(&labels, &slots);
    let mut long = Build::new(false);
    long.i32(4);
    long.out.extend(b"town");
    long.i32(12);
    long.i32(1);
    long.i32(1);
    long.out.extend(b"a");
    long.i32(1);
    long.out.extend(b"b");
    b.extension(21, 1, &long.out);
    b.end();
    assert_eq!(
        refused(&b.out),
        SavError::Unread("with more than two million value labels over its variables")
    );
}

/// The blocks of a `.zsav` are held to the file before one is unpacked.
#[test]
fn the_blocks_of_a_zsav_are_held_to_the_file() {
    let whole = sink(false, 2, 5, 64);
    assert_eq!(table_of(&whole), SINK);
    let d = whole.len();
    // The list of blocks ends the file: 24 bytes, then 24 for each block. The data here
    // make three blocks of at most 64 bytes.
    let list = d - 24 - 3 * 24;
    let number = |at: usize| i32::from_le_bytes(whole[at..at + 4].try_into().unwrap());
    assert_eq!(number(list + 20), 3);
    let with = |at: usize, bytes: &[u8]| {
        let mut changed = whole.clone();
        changed[at..at + bytes.len()].copy_from_slice(bytes);
        changed
    };
    let first = list + 24;
    // More blocks than the list holds.
    assert_eq!(
        refused(&with(list + 20, &[4, 0, 0, 0])),
        SavError::Cut("the list of the packed blocks")
    );
    assert_eq!(
        refused(&with(list + 20, &[0xff, 0xff, 0xff, 0x7f])),
        SavError::Cut("the list of the packed blocks")
    );
    // A block that lies outside the data, before it or after it, or says it unpacks to more
    // than 64 megabytes, or to another number of bytes than it does.
    let damaged = |bytes: Vec<u8>, words: &str| {
        assert_eq!(refused(&bytes), SavError::Damaged(words.to_owned()));
    };
    let outside = "a block of the data lies outside the data";
    damaged(with(first + 8, &[0; 8]), outside);
    damaged(with(first + 8, &[0xb0, 0, 0, 0, 0, 0, 0, 0]), outside);
    damaged(with(first + 20, &[0xff, 0xff, 0, 0]), outside);
    damaged(
        with(first + 16, &[1, 0, 0, 4]),
        "a block of the data says it unpacks to more than 64 megabytes",
    );
    let other = "a block of the data does not unpack to the bytes the file says";
    damaged(with(first + 16, &[0, 0, 0, 4]), other);
    damaged(with(first + 16, &[63, 0, 0, 0]), other);
    damaged(with(first + 16, &[65, 0, 0, 0]), other);
    // Bytes that zlib did not pack.
    let at = number(first + 8) as usize;
    damaged(
        with(at, &[0xff; 6]),
        "a block of the data is not as zlib packs it",
    );
    // A list that lies outside the file.
    let head = whole
        .windows(8)
        .position(|w| w == (list as i64).to_le_bytes())
        .unwrap();
    assert!(matches!(
        refused(&with(head, &[0xff; 4])),
        SavError::Damaged(_)
    ));
    assert!(matches!(
        refused(&with(head, &[0; 8])),
        SavError::Damaged(_)
    ));
}

// ----- the files R wrote -----

fn kept(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/reference/r/sav_files")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The table R's `haven` 2.5.5 wrote three times: with the data plain, packed by codes, and
/// packed by zlib. `tests/reference/r/sav_read.R` writes the files and says what `haven`
/// reads back from them.
const HAVEN: &str = "\
id: Int | Label Identifier | Measure scale | Format F8
    1 2 3 4 5 6
x: Float | Measure scale | Format F8.2
    1.5 -2.25 NA 10000000000.0 0.0 3.0
sex: Float | Label Sex of the respondent | ValueLabels {\"1\": \"Male\", \"2\": \"Female\"} | Measure scale | Format F8.2
    1.0 2.0 2.0 1.0 NA 2.0
agree: Float | Label Agreement | ValueLabels {\"1\": \"Strongly disagree\", \"5\": \"Strongly agree\", \"9\": \"Refused\"} | MissingCodes [\"9\"] | Measure scale | Format F8.2
    1.0 2.0 3.0 NA 5.0 4.0
    Met { declared_missing: 1, beyond: 0, not_whole: 0, labels_dropped: false, week_as_day: false, kept_as_codes: None }
income: Float | ValueLabels {\"998\": \"DK\", \"999\": \"NA_\"} | MissingCodes [\"998..999\", \"-1\"] | Measure scale | Format F8.2
    100.0 200.0 NA 400.0 NA NA
    Met { declared_missing: 3, beyond: 0, not_whole: 0, labels_dropped: false, week_as_day: false, kept_as_codes: None }
name: Str | Measure nominal | Format A25
    \"Ann\" \"Bé\" \"\" \"a rather longer name here\" \"x\" \"Zoë\"
day: Date | Measure scale | Format DATE11
    day 18262 day -1 NA day -141428 day 47540 day 11016
when: DateTime | Measure scale | Format DATETIME20
    at 1577882096000000 at -1000000 NA at 1000000000000000 at 2147483648000000 at 500000
span: Opaque(Duration) | Measure scale | Format TIME8
    Opaque(\"00:00\") Opaque(\"01:00\") NA Opaque(\"23:59:59\") Opaque(\"1d 01:00\") Opaque(\"00:00:01.5\")
";

#[test]
fn the_files_haven_wrote_are_read_alike() {
    let codes = sav_read::read(&kept("haven_codes.sav"), None).unwrap();
    let all = shown(&codes);
    assert!(all.starts_with(HAVEN), "{all}");
    assert_eq!(codes.facts.packing, Packing::Codes);
    assert_eq!(codes.facts.encoding.as_deref(), Some("UTF-8"));
    // The texts of 1,000 bytes: 300, 255, none, 256, 1,000 and one.
    let long = codes.table.columns().nth(9).unwrap();
    assert_eq!(long.0, "long");
    assert_eq!(
        long.1.metadata().get(zeff_columns::MetadataKey::Format),
        Some("A1000")
    );
    let lengths: Vec<(usize, char)> = (0..6)
        .map(|row| match long.1.get(row) {
            Some(Value::Str(text)) => {
                let first = text.chars().next().unwrap_or(' ');
                assert!(text.chars().all(|c| c == first));
                (text.len(), first)
            }
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        lengths,
        [
            (300, 'a'),
            (255, 'b'),
            (0, ' '),
            (256, 'c'),
            (1_000, 'd'),
            (1, 'e')
        ]
    );
    assert_eq!(
        codes.table.names()[10..],
        [
            "code".to_owned(),
            "a_long_variable_name_of_more_than_eight".to_owned()
        ]
    );
    // A text with labels and a value that has none stays text.
    assert_eq!(
        codes.facts.met[10].kept_as_codes,
        Some(KeptAsCodes::Unlabelled)
    );
    for (name, packing) in [
        ("haven_plain.sav", Packing::Plain),
        ("haven_zlib.zsav", Packing::Zlib),
    ] {
        let other = sav_read::read(&kept(name), None).unwrap();
        assert_eq!(shown(&other), all, "{name}");
        assert_eq!(other.facts.packing, packing);
    }
}

// ----- files that are not whole -----

/// The files the damage is done to: one of each packing and order of bytes, the wide text,
/// the longer text with its extensions, and the three of R.
fn wholes() -> Vec<Vec<u8>> {
    vec![
        sink(false, 1, 5, 0),
        sink(true, 0, -1, 0),
        sink(false, 2, 5, 64),
        wide(300, &[b"abc", b""]),
        formats(&[20, 22, 21, 28, 29, 30, 5], &[1.0, SYSMIS]),
        kept("haven_codes.sav"),
        kept("haven_zlib.zsav"),
    ]
}

/// The file the fuzzing of the reader kept on 31 December 2026 (release 0.12.0, step 8b), as
/// the fuzzer left it with the first byte, the target's own, taken off: a variable declares
/// a range of missing values with one end, and the reader stopped where it took the second.
/// The fuzzer made it from the files of the reference folder, and it holds no data of
/// anyone's.
#[test]
fn the_file_the_fuzzing_kept_is_refused() {
    let path = format!(
        "{}/tests/damaged/local_2026_12_31_f.sav",
        env!("CARGO_MANIFEST_DIR")
    );
    let file = std::fs::read(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
    let said = SavError::Damaged(
        "a variable declares its missing values in a way there is not, -1".to_owned(),
    );
    assert_eq!(refused(&file), said);
    assert_eq!(sav_read::schema(&file, None).unwrap_err(), said);
}

/// A file cut short at any byte is refused, and never stops the reader.
#[test]
fn a_file_cut_short_at_any_byte_is_refused() {
    for (file, whole) in wholes().iter().enumerate() {
        let read = sav_read::read(whole, None).unwrap();
        for length in 0..whole.len() {
            match sav_read::read(&whole[..length], None) {
                Err(_) => {}
                // A file whose header does not count its cases may end at any case, and a
                // file may end in the bytes that pad its last codes.
                Ok(cut) => assert!(
                    cut.table.rows() <= read.table.rows(),
                    "file {file} cut at {length} of {}",
                    whole.len()
                ),
            }
            let _ = sav_read::schema(&whole[..length], None);
            let _ = sav_read::encoding(&whole[..length]);
        }
    }
}

/// A file with any one byte changed is refused or read, and never stops the reader.
#[test]
fn a_file_with_any_byte_changed_is_refused_or_read() {
    for whole in wholes() {
        let mut changed = whole.clone();
        for at in 0..whole.len() {
            for mask in [0x01, 0x80, 0xff] {
                changed[at] = whole[at] ^ mask;
                if let Ok(read) = sav_read::read(&changed, None) {
                    // No more rows than the bytes of the file can hold as codes.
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

proptest! {
    #![proptest_config(ProptestConfig {
        cases: property_cases(256),
        max_shrink_iters: 64,
        ..ProptestConfig::default()
    })]

    /// Any few bytes changed, any bytes cut away or put in: refused or read.
    #[test]
    fn a_damaged_file_is_refused_or_read(
        file in 0usize..7,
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
        if let Ok(read) = sav_read::read(&bytes, None) {
            prop_assert!(read.table.rows() <= bytes.len());
        }
    }
}
