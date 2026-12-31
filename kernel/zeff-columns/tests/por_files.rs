//! SPSS portable files read by the kernel (release 0.12.0, step 8c; Language Reference,
//! sections 4.3 and 6.1; testing handbook, section 1.1, "Storage round trips").
//!
//! A portable file writes its numbers in base 30, and the reader gives each as the double
//! nearest to what is written. `tests/reference/por/numbers.json` holds some 1,600 numbers so
//! written, each with its nearest double as exact arithmetic on fractions finds it, and the
//! reader is held to every one; two properties hold it to numbers a double holds exactly and
//! to the ties between two doubles.
//!
//! Small files are laid out here character by character, as the format describes them and
//! without the reader, and each reading is held to what was laid out. The files of
//! `tests/reference/por/`, which hold one table written three ways, are held to one another.
//! The last tests are of files that are not whole: one cut short at any byte, or with any
//! one byte changed, is refused or read, and never stops the engine.

use proptest::prelude::*;
use std::fmt::Write as _;
use zeff_columns::sav_read::{Met, Packing, Place, Read, SavError};
use zeff_columns::{ColumnType, MetadataKey, Value, por_read};

// ----- the numbers -----

fn reference(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/reference/por")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The value of `"key": "value"` on a line of the reference file, which is written one
/// entry to a line.
fn entry<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.trim()
        .strip_prefix(&format!("\"{key}\": \""))?
        .trim_end_matches(',')
        .strip_suffix('"')
}

#[test]
fn every_number_is_read_as_the_double_nearest_to_what_is_written() {
    let text = String::from_utf8(reference("numbers.json")).unwrap();
    let mut written = None;
    let (mut held, mut beyond, mut nothing) = (0, 0, 0);
    for line in text.lines() {
        if let Some(text) = entry(line, "text") {
            written = Some(text);
        } else if let Some(double) = entry(line, "double") {
            let text = written.take().expect("a text before its double");
            let read = por_read::number_of(text);
            if double == "beyond" {
                assert_eq!(read, None, "{text}");
                beyond += 1;
            } else {
                let wanted = u64::from_str_radix(double, 16).unwrap();
                let read = read.unwrap_or_else(|| panic!("{text} is not read"));
                assert_eq!(
                    read.to_bits(),
                    wanted,
                    "{text}: {read:e} and {:e}",
                    f64::from_bits(wanted)
                );
                nothing += usize::from(read == 0.0);
                held += 1;
            }
        }
    }
    // The file is the whole of it: numbers a double holds, some beyond the largest, and
    // some below the smallest.
    assert_eq!((held, beyond), (1575, 29));
    assert!(nothing > 50, "{nothing}");
}

/// A whole number in base 30.
fn base_30(mut n: u128) -> String {
    let mut digits = Vec::new();
    loop {
        digits.push(b"0123456789ABCDEFGHIJKLMNOPQRST"[(n % 30) as usize]);
        n /= 30;
        if n == 0 {
            break;
        }
    }
    digits.reverse();
    String::from_utf8(digits).unwrap()
}

#[test]
fn a_number_is_read_whatever_way_it_is_written() {
    let read = |text: &str| por_read::number_of(text);
    assert_eq!(read("0"), Some(0.0));
    assert_eq!(read("-0").map(f64::to_bits), Some((-0.0f64).to_bits()));
    assert_eq!(read("T"), Some(29.0));
    assert_eq!(read("10"), Some(30.0));
    assert_eq!(read(".F"), Some(0.5));
    assert_eq!(read("-1.F"), Some(-1.5));
    assert_eq!(read("1F.O"), Some(45.8));
    assert_eq!(read("1+2"), Some(900.0));
    assert_eq!(read("F-1"), Some(0.5));
    assert_eq!(read("1+10"), Some(30f64.powi(30)));
    assert_eq!(read("  7"), Some(7.0));
    assert_eq!(read("1."), Some(1.0));
    assert_eq!(read("0.0+T"), Some(0.0));
    // What is no number.
    for text in [
        "",
        "-",
        ".",
        "+1",
        "1+",
        "1-",
        "1+-1",
        "1..2",
        "1.2.3",
        "U",
        "a",
        "1 2",
        "1/",
        "--1",
        "1+1111111",
        "1-1111111",
        "*",
        "1e5",
        "1,5",
    ] {
        assert_eq!(read(text), None, "{text:?}");
    }
    // As many digits as are read, and one more.
    assert!(read(&"1".repeat(por_read::DIGITS_MOST)).is_some());
    assert_eq!(read(&"1".repeat(por_read::DIGITS_MOST + 1)), None);
    assert_eq!(
        read(&format!(".{}", "0".repeat(por_read::DIGITS_MOST))),
        Some(0.0)
    );
    assert_eq!(
        read(&format!(".{}", "0".repeat(por_read::DIGITS_MOST + 1))),
        None
    );
    // The largest double, and the first number that rounds beyond it.
    assert_eq!(
        read(&base_30(f64::MAX as u128)),
        Some(f64::MAX as u128 as f64)
    );
    assert_eq!(read("1+6S"), Some(30f64.powi(208)));
    assert_eq!(read("1+6T"), None);
    assert_eq!(read("1+TTTTTT"), None);
    assert_eq!(read("1-TTTTTT"), Some(0.0));
}

// ----- a file laid out by hand -----

/// The characters of the portable set from its number 64, as ASCII has them; a blank where
/// the set has a character ASCII has not, or none.
const SET: &str = concat!(
    "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz .<(+ &[]!$*);^-/|,%_>?`:#@'=\"",
    "      ~                     {}\\"
);

/// The table of characters of a file that writes each as ASCII does.
fn ascii_table() -> [u8; 256] {
    let mut table = [b'0'; 256];
    for (at, char) in SET.bytes().enumerate() {
        if char != b' ' || at == 62 {
            table[64 + at] = char;
        }
    }
    table
}

/// The lines of a file: 80 characters and the end of a line.
fn lines(content: &[u8]) -> Vec<u8> {
    assert_eq!(content.len() % 80, 0);
    content
        .chunks(80)
        .flat_map(|line| line.iter().copied().chain(*b"\r\n"))
        .collect()
}

/// A file with this table of characters and these records, the data ended as SPSS ends
/// them.
fn file_with(table: &[u8; 256], records: &str) -> Vec<u8> {
    let mut content = Vec::new();
    for _ in 0..5 {
        content.extend(format!("{:<40}", "ASCII SPSS PORT FILE").bytes());
    }
    content.extend(table);
    content.extend(b"SPSSPORT");
    content.extend(records.bytes());
    let fill = 80 - content.len() % 80;
    content.extend(std::iter::repeat_n(b'Z', fill));
    lines(&content)
}

/// The records every file below begins with: the version, the day and the time.
const BEGUN: &str = "A8/202701016/120000";

fn file(records: &str) -> Vec<u8> {
    file_with(&ascii_table(), &format!("{BEGUN}{records}"))
}

fn read(bytes: &[u8]) -> Read {
    por_read::read(bytes, None).unwrap_or_else(|e| panic!("{e:?}"))
}

fn refused(bytes: &[u8]) -> SavError {
    match por_read::read(bytes, None) {
        Ok(_) => panic!("the file is read"),
        Err(e) => e,
    }
}

fn damage(bytes: &[u8]) -> String {
    match refused(bytes) {
        SavError::Damaged(what) => what,
        other => panic!("{other:?}"),
    }
}

/// A table as text: each column with its type, what it carries, and its values.
fn shown(read: &Read) -> String {
    let mut text = String::new();
    for ((name, column), met) in read.table.columns().zip(&read.facts.met) {
        write!(text, "{name}: {:?}", column.ty()).unwrap();
        for (key, entry) in column.metadata().iter() {
            write!(text, " | {key:?} {entry}").unwrap();
        }
        text.push_str("\n   ");
        for row in 0..column.len() {
            let value = match column.get(row) {
                Some(Value::Na) | None => "NA".to_owned(),
                Some(Value::Int(value)) => value.to_string(),
                Some(Value::Float(value)) => format!("{value:?}"),
                Some(Value::Str(value)) => format!("{value:?}"),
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

/// Two variables, a number and a text, and three rows.
const SMALL: &str = concat!(
    "15/Zeff!",
    "42/",
    "5B/",
    "70/2/ID5/8/0/5/8/0/",
    "74/4/NAME1/4/0/1/4/0/",
    "F",
    "1/3/Ann",
    "2/2/Bo",
    "*.0/",
);

#[test]
fn a_small_file_is_read() {
    let read = read(&file(SMALL));
    assert_eq!(
        shown(&read),
        "\
ID: Int | Format F8
    1 2 NA
NAME: Str | Format A4
    \"Ann\" \"Bo\" \"\"
"
    );
    assert_eq!(read.facts.product, "Zeff!");
    assert_eq!(read.facts.label, "");
    assert_eq!(read.facts.packing, Packing::Portable);
    assert!(!read.facts.big_endian);
    assert_eq!(read.facts.encoding, None);
    assert_eq!(read.facts.documents, 0);
    assert_eq!(read.facts.weight, None);
    assert_eq!(
        por_read::schema(&file(SMALL), None).unwrap(),
        vec![
            ("ID".to_owned(), ColumnType::Int),
            ("NAME".to_owned(), ColumnType::Str)
        ]
    );
}

#[test]
fn the_dictionary_is_read_record_by_record() {
    // Labels, missing values of each kind, value labels in another order than that of their
    // codes, one set given to two variables, a weight and documents.
    let records = concat!(
        "19/by a test",
        "21/x",
        "31/y",
        "46/",
        "5B/",
        "61/W",
        "70/1/A5/8/2/5/8/2/",
        "81/82/83/",
        "C7/A label",
        "70/1/B5/8/2/5/8/2/",
        "B5/7/89/",
        "70/1/C5/8/2/5/8/2/",
        "90/",
        "70/1/D5/8/2/5/8/2/",
        "AA/8-1/",
        "72/1/T1/2/0/1/2/0/",
        "82/no80/82/  ",
        // The format SPSS writes the variable by is another than the one it prints it by,
        // which is the one kept.
        "70/1/W5/8/3/5/A/4/",
        "D2/1/A1/B2/2/3/two1/3/one",
        "D1/1/T2/1/n2/No1/y3/Yes",
        "E2/5/Line.6/Line 2",
        "F",
        "1/6/.F/A/1/y.F/",
        "4/9/0/B/2/no1/",
        "5/3/1/-1/0/2/",
        "*.*.*.*.1/n*.",
    );
    let read = read(&file(records));
    assert_eq!(
        shown(&read),
        "\
A: Float | Label A label | ValueLabels {\"1\": \"one\", \"2\": \"two\"} | MissingCodes [\"1\", \"2\", \"3\"] | Format F8.2
    NA 4.0 5.0 NA
    Met { declared_missing: 1, beyond: 0, not_whole: 0, labels_dropped: false, week_as_day: false, kept_as_codes: None }
B: Float | ValueLabels {\"1\": \"one\", \"2\": \"two\"} | MissingCodes [\"5..7\", \"9\"] | Format F8.2
    NA NA 3.0 NA
    Met { declared_missing: 2, beyond: 0, not_whole: 0, labels_dropped: false, week_as_day: false, kept_as_codes: None }
C: Float | MissingCodes [\"lowest..0\"] | Format F8.2
    0.5 NA 1.0 NA
    Met { declared_missing: 1, beyond: 0, not_whole: 0, labels_dropped: false, week_as_day: false, kept_as_codes: None }
D: Float | MissingCodes [\"10..highest\", \"-1\"] | Format F8.2
    NA NA NA NA
    Met { declared_missing: 3, beyond: 0, not_whole: 0, labels_dropped: false, week_as_day: false, kept_as_codes: None }
T: Str | ValueLabels {\"n\": \"No\", \"y\": \"Yes\"} | MissingCodes [\"no\", \"\", \"\"] | Format A2
    \"y\" NA NA \"n\"
    Met { declared_missing: 2, beyond: 0, not_whole: 0, labels_dropped: false, week_as_day: false, kept_as_codes: None }
W: Float | Format F8.3
    0.5 1.0 2.0 NA
"
    );
    assert_eq!(read.facts.product, "by a test");
    assert_eq!(read.facts.documents, 2);
    assert_eq!(read.facts.weight.as_deref(), Some("W"));
    // A range that ends at the largest double is the range of two numbers it was written
    // as, and no open one.
    let numbers = String::from_utf8(reference("numbers.json")).unwrap();
    let largest = numbers
        .lines()
        .zip(numbers.lines().skip(1))
        .find_map(|(text, double)| {
            (entry(double, "double") == Some("7fefffffffffffff")).then(|| entry(text, "text"))?
        })
        .unwrap();
    assert_eq!(por_read::number_of(largest), Some(f64::MAX));
    for (range, shown_as) in [
        (
            format!("B5/{largest}/"),
            "MissingCodes [\"5..17976931348623157",
        ),
        (
            format!("B-{largest}/5/"),
            "MissingCodes [\"-17976931348623157",
        ),
    ] {
        let closed =
            shown(&por_read::read(&file(&records.replace("B5/7/89/", &range)), None).unwrap());
        assert!(closed.contains(shown_as), "{closed}");
        assert!(
            !closed.contains("highest\"]") && !closed.contains("[\"lowest..5"),
            "{closed}"
        );
    }
    // A weight that is no variable of the file, or is a text, is none.
    for weight in ["61/Q", "61/T"] {
        let records = records.replace("61/W", weight);
        assert_eq!(read_facts(&records).weight, None, "{weight}");
    }
}

fn read_facts(records: &str) -> zeff_columns::sav_read::Facts {
    read(&file(records)).facts
}

#[test]
fn a_file_is_known_by_its_mark() {
    let small = file(SMALL);
    assert!(por_read::begins(&small));
    assert!(!por_read::through_its_table(&small));
    for name in [
        "built.por",
        "built_cut.por",
        "built_ebcdic.por",
        "built_1252.por",
    ] {
        let bytes = reference(name);
        assert!(por_read::begins(&bytes), "{name}");
        assert_eq!(
            por_read::through_its_table(&bytes),
            name == "built_ebcdic.por",
            "{name}"
        );
    }
    // The mark stands after 456 characters, and nothing shorter is a portable file.
    let mark = small.windows(8).position(|w| w == b"SPSSPORT").unwrap();
    for end in 0..mark + 8 {
        assert!(!por_read::begins(&small[..end]), "{end}");
        assert_eq!(refused(&small[..end]), SavError::NotSpss, "{end}");
    }
    assert!(por_read::begins(&small[..mark + 8]));
    for at in mark..mark + 8 {
        let mut changed = small.clone();
        changed[at] ^= 0x20;
        assert!(!por_read::begins(&changed), "{at}");
        assert_eq!(refused(&changed), SavError::NotSpss, "{at}");
    }
    assert!(!por_read::begins(b""));
    assert!(!por_read::begins(b"id,wage\n1,2.5\n"));
    assert!(!por_read::begins(&b"id,wage\n1,2.5\n".repeat(400)));
    assert!(!por_read::begins(b"$FL2@(#) IBM SPSS STATISTICS"));
    // A table of characters in which two digits have one byte is no table.
    let mut table = ascii_table();
    table[64 + 7] = b'3';
    assert_eq!(refused(&file_with(&table, SMALL)), SavError::NotSpss);
    table = ascii_table();
    table[64 + 30] = b'A';
    assert_eq!(refused(&file_with(&table, SMALL)), SavError::NotSpss);
}

/// The lines of a file may end in either way, may have lost the blanks at their ends, and
/// may be written in another character set: the table is the same.
#[test]
fn one_table_written_three_ways_is_read_alike() {
    let plain = read(&reference("built.por"));
    assert_eq!(plain.table.rows(), 6);
    assert_eq!(plain.table.n_cols(), 26);
    assert_eq!(plain.facts.weight.as_deref(), Some("WT"));
    assert_eq!(plain.facts.documents, 0);
    assert_eq!(plain.facts.product, "Built by hand, character by character");
    for name in ["built_cut.por", "built_ebcdic.por"] {
        let other = read(&reference(name));
        assert_eq!(shown(&other), shown(&plain), "{name}");
        assert_eq!(other.facts.product, plain.facts.product, "{name}");
        assert_eq!(other.facts.weight, plain.facts.weight, "{name}");
        assert_eq!(
            other.facts.documents,
            if name == "built_cut.por" { 2 } else { 0 },
            "{name}"
        );
    }
    // A line feed alone, a carriage return alone, and no ends of lines at all.
    let whole = reference("built.por");
    let text = String::from_utf8(whole.clone()).unwrap();
    for end in ["\n", "\r", ""] {
        let other = read(text.replace("\r\n", end).as_bytes());
        assert_eq!(shown(&other), shown(&plain), "{end:?}");
    }
    // The blanks at the end of each line cut off, and the lines ended by a carriage return
    // and a line feed.
    let cut: String = text
        .split("\r\n")
        .map(|line| format!("{}\r\n", line.trim_end_matches(' ')))
        .collect();
    assert!(cut.len() < text.len());
    assert_eq!(shown(&read(cut.as_bytes())), shown(&plain));
    // The same of the file in EBCDIC, whose blank is another byte.
    let ebcdic = reference("built_ebcdic.por");
    let mut cut = Vec::new();
    for line in ebcdic.chunks(82) {
        let (line, end) = line.split_at(80);
        assert_eq!(end, b"\r\n");
        let kept = line.iter().rposition(|b| *b != 0x40).map_or(0, |at| at + 1);
        cut.extend(&line[..kept]);
        cut.extend(end);
    }
    assert!(cut.len() < ebcdic.len());
    assert_eq!(shown(&read(&cut)), shown(&plain));
    // A line of blanks alone, cut to a line of nothing, in each character set.
    let wide = format!(
        "13/Zef70/1/N5/8/0/5/8/0/78A/1/T1/8A/0/1/8A/0/F1/8A/a{}bZ",
        " ".repeat(248)
    );
    let whole = read(&file(&wide));
    assert!(shown(&whole).contains(&format!("a{}b", " ".repeat(248))));
    for (bytes, blank) in [(file(&wide), b' '), (in_ebcdic(&file(&wide)), 0x40)] {
        assert_eq!(shown(&read(&bytes)), shown(&whole));
        let mut cut = Vec::new();
        let mut empty = 0;
        for line in bytes.chunks(82) {
            let kept = line[..80]
                .iter()
                .rposition(|b| *b != blank)
                .map_or(0, |at| at + 1);
            empty += usize::from(kept == 0);
            cut.extend(&line[..kept]);
            cut.extend(b"\r\n");
        }
        assert!(empty >= 2, "{empty}");
        assert_eq!(shown(&read(&cut)), shown(&whole));
    }
}

/// A file that `file` laid out, written again in the character set of the reference file in
/// EBCDIC, with that file's table of characters.
fn in_ebcdic(ascii: &[u8]) -> Vec<u8> {
    let run = |bytes: &[u8]| -> Vec<u8> {
        bytes
            .iter()
            .copied()
            .filter(|b| !b"\r\n".contains(b))
            .collect()
    };
    let table = run(&reference("built_ebcdic.por"))[200..456].to_vec();
    let from = ascii_table();
    let mut to = [0u8; 256];
    for at in 64..256 {
        if to[usize::from(from[at])] == 0 {
            to[usize::from(from[at])] = table[at];
        }
    }
    let mut content = run(ascii);
    for byte in &mut content[456..] {
        *byte = to[usize::from(*byte)];
        assert_ne!(*byte, 0);
    }
    content[200..456].copy_from_slice(&table);
    lines(&content)
}

#[test]
fn the_text_is_read_as_windows_1252_or_as_the_caller_decodes_it() {
    let bytes = reference("built_1252.por");
    let name = |read: &Read, row: usize| match read.table.column("NAME").unwrap().get(row) {
        Some(Value::Str(text)) => text.to_owned(),
        other => panic!("{other:?}"),
    };
    let plain = read(&bytes);
    assert_eq!(name(&plain, 1), "Bé");
    assert_eq!(name(&plain, 5), "Zoë");
    // A decoder of the caller's reads every text of the file.
    let upper = |bytes: &[u8]| Some(String::from_utf8_lossy(bytes).to_uppercase());
    let other = por_read::read(&bytes, Some(&upper)).unwrap();
    assert_eq!(name(&other, 0), "ANN");
    assert_eq!(name(&other, 1), "B\u{FFFD}");
    assert_eq!(other.table.names()[0], "ID");
    // One that refuses a text names the place.
    let ascii = |bytes: &[u8]| {
        bytes
            .is_ascii()
            .then(|| String::from_utf8_lossy(bytes).into_owned())
    };
    assert_eq!(
        por_read::read(&bytes, Some(&ascii)).unwrap_err(),
        SavError::Text(Place::Label("NAME".to_owned()))
    );
    // A file that cannot write some character, and says so in its table by the byte of the
    // digit nought, writes the others as ASCII does all the same.
    let mut table = ascii_table();
    let tilde = table.iter().position(|b| *b == b'~').unwrap();
    table[tilde] = b'0';
    let lacking = file_with(&table, &format!("{BEGUN}{SMALL}"));
    assert_eq!(shown(&read(&lacking)), shown(&read(&file(SMALL))));
    assert!(!por_read::through_its_table(&lacking));
    assert!(!por_read::through_its_table(&bytes));
    // A file in another character set is read through its table, whatever the decoder, and
    // a byte the table has no character for is refused.
    let ebcdic = reference("built_ebcdic.por");
    assert!(por_read::through_its_table(&ebcdic));
    let never = |_: &[u8]| None;
    assert_eq!(
        shown(&por_read::read(&ebcdic, Some(&never)).unwrap()),
        shown(&read(&ebcdic))
    );
    let mut changed = ebcdic.clone();
    // `Identifier`, the label of the first variable, in EBCDIC: found in the file without
    // the ends of its lines, of which each takes two bytes after 80.
    let label = [0xC9, 0x84, 0x85, 0x95, 0xA3, 0x89, 0x86, 0x89, 0x85, 0x99];
    let run: Vec<u8> = ebcdic
        .iter()
        .copied()
        .filter(|b| !b"\r\n".contains(b))
        .collect();
    let at = run.windows(10).position(|w| w == label).unwrap();
    changed[at + 2 * (at / 80)] = 0xFF;
    assert_eq!(
        refused(&changed),
        SavError::Text(Place::Label("ID".to_owned()))
    );
}

/// A text the decoder refuses is named by where it stands.
#[test]
fn a_text_that_is_not_read_names_its_place() {
    let ascii = |bytes: &[u8]| {
        bytes
            .is_ascii()
            .then(|| String::from_utf8_lossy(bytes).into_owned())
    };
    let place = |records: &str| match por_read::read(&file(records), Some(&ascii)) {
        Err(SavError::Text(place)) => place,
        other => panic!("{:?}", other.map(|read| shown(&read))),
    };
    // Two variables, a number and a text of two bytes, and two rows.
    let whole = "13/Zef70/1/N5/8/0/5/8/0/72/1/T1/2/0/1/2/0/F1/1/a2/1/bZ";
    assert_eq!(read(&file(whole)).table.rows(), 2);
    let with = |from: &str, to: &str| {
        assert!(whole.contains(from), "{from}");
        place(&whole.replacen(from, to, 1))
    };
    assert_eq!(with("13/Zef", "13/Z\u{e9}"), Place::FileLabel);
    assert_eq!(with("70/1/N", "70/2/\u{e9}"), Place::Name(0));
    assert_eq!(with("72/1/T", "72/2/\u{e9}"), Place::Name(1));
    assert_eq!(
        with("70/1/N5/8/0/5/8/0/", "70/1/N5/8/0/5/8/0/C2/\u{e9}"),
        Place::Label("N".to_owned())
    );
    assert_eq!(
        with("F1/", "82/\u{e9}F1/"),
        Place::MissingCode("T".to_owned())
    );
    assert_eq!(
        with("F1/", "D1/1/T1/1/a2/\u{e9}F1/"),
        Place::ValueLabel("T".to_owned())
    );
    assert_eq!(
        with("F1/", "D1/1/T1/2/\u{e9}1/aF1/"),
        Place::ValueLabel("T".to_owned())
    );
    assert_eq!(
        with("F1/", "D2/1/N1/Q1/1/2/\u{e9}F1/"),
        Place::ValueLabel("N".to_owned())
    );
    assert_eq!(
        with("1/a2/", "2/\u{e9}2/"),
        Place::Value {
            column: "T".to_owned(),
            row: 0
        }
    );
    assert_eq!(
        with("1/bZ", "2/\u{e9}Z"),
        Place::Value {
            column: "T".to_owned(),
            row: 1
        }
    );
    // A label of a set given to two variables is named by the first the set names.
    assert_eq!(
        place("13/Zef70/1/N5/8/0/5/8/0/70/1/M5/8/0/5/8/0/D2/1/M1/N1/1/2/\u{e9}F1/2/Z"),
        Place::ValueLabel("M".to_owned())
    );
    // The weight is a name, and has no place of its own.
    assert_eq!(with("70/1/N", "62/\u{e9}70/1/N"), Place::Name(0));
}

// ----- files that are not as the format lays them out -----

#[test]
fn a_dictionary_that_is_not_as_the_format_lays_it_out_is_refused() {
    let with = |from: &str, to: &str| {
        assert!(SMALL.contains(from), "{from}");
        file(&SMALL.replacen(from, to, 1))
    };
    // The version of the format comes first.
    assert_eq!(
        damage(&file_with(
            &ascii_table(),
            &format!("B8/202701016/120000{SMALL}")
        )),
        "the dictionary does not begin with the version of the format"
    );
    // A record of no kind.
    assert_eq!(
        damage(&with("42/", "G2/")),
        "the dictionary holds a record of a kind there is not, 71"
    );
    // The count of the variables is not that of the records.
    for count in ["41/", "43/"] {
        assert_eq!(
            damage(&with("42/", count)),
            "the dictionary does not hold as many variables as it says"
        );
    }
    // Without the count the file is read.
    assert_eq!(read(&with("42/", "")).table.n_cols(), 2);
    // What describes a variable, before there is one.
    for record in ["81/", "90/", "A0/", "B0/1/", "C1/x"] {
        assert_eq!(
            damage(&with("70/2/ID", &format!("{record}70/2/ID"))),
            "the dictionary describes a variable before it has one",
            "{record}"
        );
    }
    // Missing values SPSS does not let a variable declare: four values, a range and two
    // values in either order, two ranges, and a range of a text.
    for records in [
        "81/82/83/84/",
        "B1/2/83/84/",
        "83/84/B1/2/",
        "90/A1/",
        "B1/2/B3/4/",
    ] {
        assert_eq!(
            damage(&with("74/4/NAME", &format!("{records}74/4/NAME"))),
            "a variable declares its missing values in a way there is not",
            "{records}"
        );
    }
    for records in ["90/", "A0/", "B0/1/"] {
        assert_eq!(
            damage(&with("F1/", &format!("{records}F1/"))),
            "a variable declares its missing values in a way there is not",
            "{records}"
        );
    }
    // Three values, and a range with one value, are read.
    for (records, codes) in [
        ("81/82/83/", "[\"1\", \"2\", \"3\"]"),
        ("B1/2/83/", "[\"1..2\", \"3\"]"),
        ("83/B1/2/", "[\"1..2\", \"3\"]"),
    ] {
        let read = read(&with("74/4/NAME", &format!("{records}74/4/NAME")));
        assert!(
            shown(&read).contains(&format!("MissingCodes {codes}")),
            "{records}"
        );
    }
    // The system-missing value is no value of the dictionary.
    assert_eq!(
        damage(&with("74/4/NAME", "8*.74/4/NAME")),
        "the dictionary gives the system-missing value where a value stands"
    );
    // A set of value labels for a number and a text, and one for no variable of the file.
    assert_eq!(
        damage(&with("F1/", "D2/2/ID4/NAME1/1/1/aF1/")),
        "one set of value labels is given to a number and to a text"
    );
    assert_eq!(
        damage(&with("F1/", "D1/1/Q1/1/1/aF1/")),
        "a set of value labels names no variable of the file"
    );
    // A name that is no variable's among those that are is passed over, and a variable
    // named twice is given the labels once.
    let read_over = read(&with("F1/", "D4/1/Q2/ID2/ID1/Q1/1/1/aF1/"));
    assert!(shown(&read_over).contains("ID: Int | ValueLabels {\"1\": \"a\"} | Format F8"));
    // A code given two labels keeps the first.
    let twice = read(&with("F1/", "D1/2/ID3/2/1/b1/1/a1/1/cF1/"));
    assert!(
        shown(&twice).contains("ID: Int | ValueLabels {\"1\": \"a\", \"2\": \"b\"} | Format F8")
    );
    // Two variables of one name, a number and a text, and a set of labels that names it
    // beside a number: the file is refused for the name.
    assert_eq!(
        refused(&file(concat!(
            "15/Zeff!",
            "70/1/N5/8/0/5/8/0/",
            "70/1/M5/8/0/5/8/0/",
            "71/1/N1/1/0/1/1/0/",
            "D2/1/N1/M1/1/1/aF"
        ))),
        SavError::RepeatedName("N".to_owned())
    );
    // Two variables of one name.
    assert_eq!(
        refused(&with("74/4/NAME", "74/2/ID")),
        SavError::RepeatedName("ID".to_owned())
    );
    // A width, a count and a number that are not.
    assert_eq!(
        damage(&with("74/4/NAME", "78G/4/NAME")),
        "the dictionary gives a count beyond the 255 it may"
    );
    assert_eq!(
        damage(&with("70/2/ID", "7-1/2/ID")),
        "the dictionary holds what is not a count"
    );
    assert_eq!(
        damage(&with("70/2/ID", "70.5/2/ID")),
        "the dictionary holds what is not a count"
    );
    assert_eq!(
        damage(&with("70/2/ID", "7/2/ID")),
        "the dictionary holds what is not a count"
    );
    // A count ends with a stroke, and may have blanks before it, as a number may.
    assert_eq!(
        damage(&with("42/", "42 ")),
        "the dictionary holds what is not a count"
    );
    assert_eq!(
        shown(&read(&with("42/", "4  2/"))),
        shown(&read(&file(SMALL)))
    );
    assert_eq!(
        shown(&read(&with("74/4/NAME", "74/ 4/NAME"))),
        shown(&read(&file(SMALL)))
    );
    // The widest text there is.
    let widest = read(&with("74/4/NAME1/4/0/1/4/0/", "78F/4/NAME1/8F/0/1/8F/0/"));
    assert!(shown(&widest).contains("NAME: Str | Format A255\n"));
    assert_eq!(
        damage(&with("5/8/0/5/8/0/74", "5/8/0/5/8G/0/74")),
        "the dictionary gives a count beyond the 255 it may"
    );
    assert_eq!(
        damage(&with("74/4/NAME", "81+70/74/4/NAME")),
        "the dictionary holds a number beyond what a double holds"
    );
    assert_eq!(
        damage(&with("74/4/NAME", "8x/74/4/NAME")),
        "the dictionary holds what is not a number"
    );
    // A text longer than any SPSS writes.
    assert_eq!(
        damage(&with("15/Zeff!", "12000/Zeff!")),
        "the dictionary gives a count beyond the 32767 it may"
    );
}

#[test]
fn data_that_are_not_as_the_format_lays_them_out_are_refused() {
    let with = |from: &str, to: &str| {
        assert!(SMALL.contains(from), "{from}");
        file(&SMALL.replacen(from, to, 1))
    };
    assert_eq!(
        damage(&with("2/2/Bo", "2+70/2/Bo")),
        "the data holds a number beyond what a double holds"
    );
    assert_eq!(
        damage(&with("2/2/Bo", "x/2/Bo")),
        "the data holds what is not a number"
    );
    assert_eq!(
        damage(&with("2/2/Bo", "*/2/Bo")),
        "the data holds what is not a number"
    );
    // The system-missing value is an asterisk and a point, and nothing else after it.
    assert_eq!(
        damage(&with("*.0/", "*A0/")),
        "the data holds what is not a number"
    );
    // A number ends with a stroke.
    assert_eq!(
        damage(&with("2/2/Bo", "2 2/Bo")),
        "the data holds what is not a number"
    );
    // Blanks may stand before a number or a count of the data.
    assert_eq!(
        shown(&read(&with("2/2/Bo", " 2/ 2/Bo"))),
        shown(&read(&file(SMALL)))
    );
    assert_eq!(
        damage(&with("2/2/Bo", "2/8G/Bo")),
        "the data gives a count beyond the 255 it may"
    );
    assert_eq!(
        damage(&with("2/2/Bo", "2/*.")),
        "the data holds what is not a count"
    );
    // A file with data and no variable.
    assert_eq!(
        damage(&file("40/F1/")),
        "the file holds data and no variable"
    );
    // One with neither is a table of nothing.
    let nothing = read(&file("40/F"));
    assert_eq!((nothing.table.rows(), nothing.table.n_cols()), (0, 0));
    // Variables and no data.
    let no_rows = read(&with("1/3/Ann2/2/Bo*.0/", ""));
    assert_eq!((no_rows.table.rows(), no_rows.table.n_cols()), (0, 2));
    // The data end where a case begins: an end inside a case is a number that is none.
    assert_eq!(
        damage(&with("*.0/", "*.")),
        "the data holds what is not a count"
    );
    // A file without the mark of its end is cut.
    let whole = file(SMALL);
    let end = whole.iter().rposition(|b| !b"Z\r\n".contains(b)).unwrap() + 1;
    assert_eq!(refused(&whole[..end]), SavError::Cut("the data"));
    let mark = whole.windows(8).position(|w| w == b"SPSSPORT").unwrap();
    assert_eq!(refused(&whole[..mark + 9]), SavError::Cut("the dictionary"));
}

#[test]
fn value_labels_that_would_take_too_much_room_are_refused() {
    // A set of long labels given to many variables: each variable would keep the labels for
    // itself, 4 megabytes from a file of 70 kilobytes.
    let variables = 2_000;
    let mut records = String::from("15/Zeff!");
    let name = |at: usize| format!("V{}", base_30(at as u128));
    for at in 0..variables {
        let name = name(at);
        write!(
            records,
            "70/{}/{name}5/8/0/5/8/0/",
            base_30(name.len() as u128)
        )
        .unwrap();
    }
    write!(records, "D{}/", base_30(variables as u128)).unwrap();
    for at in 0..variables {
        let name = name(at);
        write!(records, "{}/{name}", base_30(name.len() as u128)).unwrap();
    }
    let label = "x".repeat(250);
    let labels = 10;
    write!(records, "{}/", base_30(labels)).unwrap();
    for code in 0..labels {
        write!(records, "{}/8A/{label}", base_30(code)).unwrap();
    }
    records.push('F');
    let bytes = file(&records);
    assert!(bytes.len() < 80_000, "{}", bytes.len());
    assert_eq!(
        refused(&bytes),
        SavError::Unread(
            "whose value labels, each given to many variables, take many times the room of the file"
        )
    );
    // Given to few enough of the variables, the labels are kept: 2.5 megabytes over a
    // thousand variables.
    let given = 1_000;
    let mut few = String::from("15/Zeff!");
    for at in 0..variables {
        let name = name(at);
        write!(few, "70/{}/{name}5/8/0/5/8/0/", base_30(name.len() as u128)).unwrap();
    }
    write!(few, "D{}/", base_30(given as u128)).unwrap();
    for at in 0..given {
        let name = name(at);
        write!(few, "{}/{name}", base_30(name.len() as u128)).unwrap();
    }
    write!(few, "{}/", base_30(labels)).unwrap();
    for code in 0..labels {
        write!(few, "{}/8A/{label}", base_30(code)).unwrap();
    }
    few.push('F');
    let kept = read(&file(&few));
    assert_eq!(kept.table.n_cols(), variables);
    let carried = |name: &str| {
        kept.table
            .column(name)
            .unwrap()
            .metadata()
            .get(MetadataKey::ValueLabels)
            .is_some()
    };
    assert!(carried("V0") && carried(&name(given - 1)) && !carried(&name(given)));
    // More labels over the variables than are read at all.
    let mut many = String::from("15/Zeff!");
    for at in 0..variables {
        let name = name(at);
        write!(
            many,
            "70/{}/{name}5/8/0/5/8/0/",
            base_30(name.len() as u128)
        )
        .unwrap();
    }
    write!(many, "D{}/", base_30(variables as u128)).unwrap();
    for at in 0..variables {
        let name = name(at);
        write!(many, "{}/{name}", base_30(name.len() as u128)).unwrap();
    }
    let labels = 1_001;
    write!(many, "{}/", base_30(labels)).unwrap();
    for code in 0..labels {
        write!(many, "{}/0/", base_30(code)).unwrap();
    }
    many.push('F');
    assert_eq!(
        refused(&file(&many)),
        SavError::Unread("with more than two million value labels over its variables")
    );
}

/// The whole files the tests of damage begin from.
fn wholes() -> Vec<Vec<u8>> {
    vec![
        file(SMALL),
        reference("built.por"),
        reference("built_cut.por"),
        reference("built_ebcdic.por"),
        reference("built_1252.por"),
        reference("built_newer.por"),
        reference("built_notes.por"),
        reference("built_odd.por"),
    ]
}

#[test]
fn a_file_cut_short_is_refused_and_one_with_a_byte_changed_is_refused_or_read() {
    let ascii = |bytes: &[u8]| {
        bytes
            .is_ascii()
            .then(|| String::from_utf8_lossy(bytes).into_owned())
    };
    for (at, whole) in wholes().into_iter().enumerate() {
        let rows = read(&whole).table.rows();
        // The mark of the end fills the last line, and a file cut after the first of it is
        // read whole.
        // A file in another character set writes the mark with another byte.
        let mark = *whole.iter().rev().find(|b| !b"\r\n".contains(b)).unwrap();
        let end = whole
            .iter()
            .rposition(|b| *b != mark && !b"\r\n".contains(b))
            .unwrap()
            + 1;
        for cut in 0..whole.len() {
            let ended = whole[end.min(cut)..cut].contains(&mark);
            match por_read::read(&whole[..cut], None) {
                Ok(read) => {
                    assert!(ended, "file {at} cut at {cut}");
                    assert_eq!(read.table.rows(), rows, "file {at} cut at {cut}");
                }
                Err(_) => assert!(!ended, "file {at} cut at {cut}"),
            }
        }
        for place in 0..whole.len() {
            let mut changed = whole.clone();
            for change in [0x00, 0xFF, b'/', b'T', b'*', whole[place] ^ 0x01] {
                changed[place] = change;
                let _ = por_read::read(&changed, None);
                let _ = por_read::read(&changed, Some(&ascii));
                let _ = por_read::schema(&changed, None);
            }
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

    /// A double whose last binary place is no finer than 2 to the -18 is written exactly
    /// in base 30, with as many digits after the point as it has binary places, and is
    /// read back as itself.
    #[test]
    fn a_number_a_double_holds_is_read_exactly(
        whole in 1u64..(1 << 53),
        places in 0u32..=18,
        negative in any::<bool>(),
    ) {
        // `whole` over 2 to the `places` is `whole` times 15 to the `places` over 30 to
        // the `places`.
        let digits = base_30(u128::from(whole) * 15u128.pow(places));
        let text = format!(
            "{}{digits}-{}",
            if negative { "-" } else { "" },
            base_30(u128::from(places))
        );
        let wanted = whole as f64 / f64::from(1u32 << places);
        let wanted = if negative { -wanted } else { wanted };
        prop_assert_eq!(por_read::number_of(&text).map(f64::to_bits), Some(wanted.to_bits()), "{}", text);
        // The same with a point among the digits and no exponent.
        if digits.len() > places as usize {
            let (before, after) = digits.split_at(digits.len() - places as usize);
            let text = format!("{}{before}.{after}", if negative { "-" } else { "" });
            prop_assert_eq!(por_read::number_of(&text).map(f64::to_bits), Some(wanted.to_bits()), "{}", text);
        }
    }

    /// A number half way between two doubles is read as the one whose last bit is nought,
    /// and one a little to either side as the nearer.
    #[test]
    fn a_tie_goes_to_the_even_double(
        whole in (1u64 << 52)..(1 << 53),
        places in 0u32..=16,
        thirties in 1u32..=8,
    ) {
        // The odd number `2 whole + 1` over 2 to the `places + 1` lies half way between
        // `whole` and `whole + 1` over 2 to the `places`.
        let scale = 15u128.pow(places + 1);
        let half = (2 * u128::from(whole) + 1) * scale;
        let below = whole as f64 / f64::from(1u32 << places);
        let above = (whole + 1) as f64 / f64::from(1u32 << places);
        let even = if whole % 2 == 0 { below } else { above };
        let power = base_30(u128::from(places + 1));
        let tie = format!("{}-{power}", base_30(half));
        prop_assert_eq!(por_read::number_of(&tie), Some(even), "{}", tie);
        // A little more and a little less, written with further digits after the point.
        if let Some(finer) = half.checked_mul(30u128.pow(thirties)) {
            let power = base_30(u128::from(places + 1 + thirties));
            let more = format!("{}-{power}", base_30(finer + 1));
            let less = format!("{}-{power}", base_30(finer - 1));
            prop_assert_eq!(por_read::number_of(&more), Some(above), "{}", more);
            prop_assert_eq!(por_read::number_of(&less), Some(below), "{}", less);
        }
    }

    /// Whatever stands where a number should: read or not, and never a stop.
    #[test]
    fn any_text_is_a_number_or_is_none(text in "[-+.*/ 0-9A-Ua-b]{0,40}") {
        let _ = por_read::number_of(&text);
    }

    /// Any records at all after the header: refused or read.
    #[test]
    fn any_records_are_refused_or_read(
        records in "[-+.*/ 0-9A-Za-c]{0,200}",
        begun in any::<bool>(),
    ) {
        let records = if begun { format!("{BEGUN}{records}") } else { records };
        let bytes = file_with(&ascii_table(), &records);
        let _ = por_read::read(&bytes, None);
        let _ = por_read::schema(&bytes, None);
    }

    /// Any few bytes changed, any bytes cut away or put in: refused or read.
    #[test]
    fn a_damaged_file_is_refused_or_read(
        file in 0usize..8,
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
        if let Some(cut) = cut {
            bytes.truncate(cut.index(bytes.len()));
        }
        let _ = por_read::begins(&bytes);
        let _ = por_read::through_its_table(&bytes);
        let _ = por_read::read(&bytes, None);
    }
}
