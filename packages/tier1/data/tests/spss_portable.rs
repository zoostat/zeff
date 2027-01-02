//! SPSS portable files read by `import` (release 0.12.0, step 8c; Language Reference, sections
//! 4.3 and 6.1; testing handbook, section 1.1, "Storage round trips").
//!
//! The files `tests/reference/por_build.py` lays out character by character are read here,
//! and each reading is held to three descriptions made without the engine. No SPSS wrote or
//! read any of them.
//!
//! 1. `por/built.json`, which says what a reader must find, each value written out beside
//!    the stored one and each number checked against the text of the file by exact
//!    arithmetic.
//! 2. `r/por_read.json`, as R's `haven` reads the files.
//! 3. The same, as R's `foreign` reads those it opens, with code of its own.
//!
//! Where a package gives something other than the file holds, or other than `import` gives
//! by a rule of its own, the place is named in a `Departure` with the reason, and the test
//! holds R to the departure, so that a later version that changes is seen here.
//!
//! The last tests are of files that are not whole: one cut short at any byte, or with any one
//! byte changed, is refused or read, and never stops the engine.

mod spss_common;

use serde_json::Value as Json;
use spss_common::*;
use zeff_columns::{ColumnType, MetadataKey};
use zeff_data::csv::NameRule;
use zeff_data::reader::{FileRead, Reader, Sniff};
use zeff_data::spss_read::SpssFile;
use zeff_testkit::run_with;

const FILES: [&str; 7] = [
    "built.por",
    "built_1252.por",
    "built_cut.por",
    "built_ebcdic.por",
    "built_newer.por",
    "built_notes.por",
    "built_odd.por",
];

#[test]
fn a_file_laid_out_by_hand_is_read_as_it_was_built() {
    let built = json("por/built.json");
    let files = built["files"].as_object().unwrap();
    assert_eq!(files.keys().collect::<Vec<_>>(), FILES);
    let mut seen = std::collections::BTreeSet::new();
    for (name, described) in files {
        let content = file(name);
        let FileRead {
            table,
            note,
            messages,
            ..
        } = read(&content, None);
        seen.insert((
            described["line_ends"].as_str().unwrap().to_owned(),
            described["lines"].as_str().unwrap().to_owned(),
            described["characters"].as_str().unwrap().to_owned(),
        ));
        let names = strings(&described["names"]);
        assert_eq!(table.names(), names, "{name}");
        let rows = described["rows"].as_u64().unwrap();
        assert_eq!(table.rows() as u64, rows, "{name}");
        assert!(
            note.starts_with(&format!(
                "data/file.sav read as SPSS: {rows} rows × {} variables. The file carries ",
                names.len()
            )),
            "{name}: {note}"
        );
        // A portable file has no label of its data.
        assert!(!note.contains("Its data are labelled"), "{name}: {note}");
        let said = |part: &str| messages.iter().any(|m| m.message.contains(part));
        // The weight and the documents, each in a note of its own or in none. A portable
        // file names no encoding, so no note speaks of one.
        let weight = described["weight"].as_str().unwrap();
        assert_eq!(
            said(&format!("as in `weights: {weight}`")),
            !weight.is_empty(),
            "{name}"
        );
        assert_eq!(
            said("the variable its cases are weighted by"),
            !weight.is_empty()
        );
        let documents = described["documents"].as_u64().unwrap();
        assert_eq!(
            said(&format!(
                "the file holds {documents} {} of documents",
                if documents == 1 { "line" } else { "lines" }
            )),
            documents > 0,
            "{name}"
        );
        assert_eq!(said("of documents"), documents > 0, "{name}");
        assert!(!said("the encoding"), "{name}");

        let mut compared = 0;
        for column in &names {
            let expected = &described["variables"][column];
            let at = format!("{name}, {column}");
            let ty = expected["type"].as_str().unwrap();
            assert_eq!(type_name(&table, column), ty, "{at}");
            assert_eq!(
                entry(&table, column, MetadataKey::Format),
                expected["format"].as_str().unwrap(),
                "{at}"
            );
            assert_eq!(
                entry(&table, column, MetadataKey::Label),
                expected["label"].as_str().unwrap(),
                "{at}"
            );
            // A portable file gives no measurement level, and so no variable is a category.
            assert_eq!(entry(&table, column, MetadataKey::Measure), "", "{at}");
            assert!(levels(&table, column).is_empty(), "{at}");
            assert_eq!(
                value_labels(&table, column),
                pairs(&expected["labels"]),
                "{at}"
            );
            assert_eq!(
                missing_codes(&table, column),
                strings(&expected["missing_codes"]),
                "{at}"
            );
            let values = expected["values"].as_array().unwrap();
            assert_eq!(values.len(), table.rows(), "{at}");
            for (row, value) in values.iter().enumerate() {
                let wanted = match value.as_str() {
                    None => Held::Missing,
                    Some(text) => match ty {
                        "Int" | "Float" => Held::Number(text.parse::<f64>().unwrap().to_bits()),
                        "Str" => Held::Text(text.to_owned()),
                        "Date" => Held::Days(text.parse().unwrap()),
                        "DateTime" => Held::Micros(text.parse::<i64>().unwrap() * 1000),
                        "Duration" => Held::Span(micros_of(text)),
                        "Period:month" | "Period:quarter" => Held::Count(text.parse().unwrap()),
                        other => panic!("{at}: no variable of a portable file is {other}"),
                    },
                };
                assert_eq!(held(&table, column, row), wanted, "{at}, row {}", row + 1);
            }
            compared += values.len() + 5;
        }

        // The columns without the data are those of the reading.
        let schema = SpssFile.schema(&content, &options(None), &PLACE).unwrap();
        let read_as: Vec<(String, ColumnType)> = table
            .columns()
            .map(|(name, column)| (name.to_owned(), column.ty()))
            .collect();
        assert_eq!(schema.columns, read_as, "{name}");

        zeff_validation::check("import", "por/built.json", name).agreed(
            "an SPSS portable file laid out character by character from the description of its format: each number the double nearest to what the file writes in base 30, bit for bit, text, dates to the day, times to the millisecond, spans of time, periods, print formats, labels of variables and of values, and the values declared missing",
            compared,
        );
    }
    // Lines ended in either way, whole and cut, in ASCII and in EBCDIC.
    assert_eq!(seen.len(), 3, "{seen:?}");
}

#[test]
fn a_file_is_read_as_haven_reads_it_but_for_the_places_named() {
    use Departure::{BeyondADate, LabelsOnADate, LettersLost, SecondsSince1582};
    let described = json("r/por_read.json");
    assert_eq!(described["reference"]["haven"], "2.5.5");
    let files = described["files"].as_object().unwrap();
    let mut met = Vec::new();
    for (name, description) in files {
        let (departures, compared) = as_r_reads(name, &description["haven"]);
        assert!(compared > 0, "{name}");
        zeff_validation::check("import", "r/por_read.json", &format!("{name}, as haven reads it")).agreed(
            "an SPSS portable file as R's haven reads it: each number bit for bit, text, dates to the day, times to the millisecond, spans of time, print formats, labels of variables and of values, and the values declared missing. haven gives a week, a month, a quarter and a YMDHMS time as seconds since 1582, and a letter that is not ASCII as the mark of a character it could not read",
            compared,
        );
        met.push((name.as_str(), departures));
    }
    assert_eq!(
        met,
        vec![
            ("built.por", vec![SecondsSince1582]),
            ("built_1252.por", vec![SecondsSince1582, LettersLost]),
            ("built_cut.por", vec![SecondsSince1582]),
            ("built_ebcdic.por", vec![SecondsSince1582]),
            ("built_newer.por", vec![SecondsSince1582]),
            ("built_notes.por", vec![LabelsOnADate, BeyondADate]),
            ("built_odd.por", vec![]),
        ]
    );
}

/// The numbers at the edge of what a double holds, in a file of one variable: `import`
/// gives each as the double nearest to what the file writes, which exact arithmetic on
/// fractions found.
#[test]
fn the_numbers_of_a_file_are_the_doubles_nearest_to_what_it_writes() {
    let listed = json("por/numbers.json");
    let wanted: Vec<u64> = listed["numbers"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|case| u64::from_str_radix(case["double"].as_str().unwrap(), 16).ok())
        .collect();
    let table = read(&bytes("por/numbers.por"), None).table;
    assert_eq!(table.names(), ["N"]);
    assert_eq!(type_name(&table, "N"), "Float");
    assert_eq!(table.rows(), wanted.len());
    assert_eq!(wanted.len(), 1575);
    let column = table.column("N").unwrap();
    for (row, bits) in wanted.iter().enumerate() {
        let here = match column.get(row).unwrap() {
            zeff_columns::Value::Float(x) => x.to_bits(),
            other => panic!("row {}: {other:?}", row + 1),
        };
        assert_eq!(here, *bits, "row {}", row + 1);
    }
    zeff_validation::check("import", "por/numbers.json", "numbers.por").agreed(
        "numbers as an SPSS portable file writes them, in base 30 with up to a hundred digits and powers of thirty to the edges of what a double holds, each read as the double nearest to it, a tie to the even one, bit for bit, as exact arithmetic on fractions finds it",
        wanted.len(),
    );
}

/// Where `foreign` 0.8.91 gives something other than `import` does, with the reason. Each is
/// held in [`as_foreign_reads`] to what R gives instead.
#[derive(Debug, PartialEq, Clone, Copy)]
enum Foreign {
    /// `foreign` does not open a file that holds documents, one of the two print formats
    /// SPSS added last, lines that have lost the blanks at their ends, or a set of value
    /// labels that names what is no variable.
    Refused,
    /// `foreign` gives every date, time and span of time as the seconds SPSS holds. Here
    /// each is a Date, a DateTime, a Duration or a Period.
    SecondsSince1582,
    /// `foreign` leaves a text as it is where the variable declares it missing. Here it is
    /// `NA`, as a number declared missing is.
    TextDeclaredMissingKept,
    /// `foreign` cuts a text at its first letter that is not ASCII. Here the text is read as
    /// Windows-1252, or in the encoding the call names.
    CutAtALetter,
}

/// What a column declares missing, as `foreign` says it.
fn declared_by_foreign(described: &Json) -> Vec<String> {
    let values = strings(&described["missing_values"]);
    let kind = described["missing_type"].as_str().unwrap();
    let (range, rest) = match kind {
        "none" | "one" | "two" | "three" => (None, &values[..]),
        "range" | "range+1" => (Some(format!("{}..{}", values[0], values[1])), &values[2..]),
        "low" | "low+1" => (Some(format!("lowest..{}", values[0])), &values[1..]),
        "high" | "high+1" => (Some(format!("{}..highest", values[0])), &values[1..]),
        other => panic!("{other} is no way `foreign` says a missing value"),
    };
    assert_eq!(
        rest.len(),
        kind.ends_with("+1") as usize
            + match kind {
                "one" => 1,
                "two" => 2,
                "three" => 3,
                _ => 0,
            }
    );
    range.into_iter().chain(rest.iter().cloned()).collect()
}

/// One file as `import` reads it, held to `foreign`'s description of it. Gives the
/// departures met and the number of things compared.
fn as_foreign_reads(name: &str, described: &Json) -> (Vec<Foreign>, usize) {
    let content = file(name);
    let table = read(&content, None).table;
    if described["refused"].as_bool() == Some(true) {
        // `import` reads it.
        assert!(table.rows() > 0, "{name}");
        return (vec![Foreign::Refused], 0);
    }
    let cut = std::cell::Cell::new(false);
    let as_r = |text: &str| -> String {
        match text.find(|c: char| !c.is_ascii()) {
            None => text.to_owned(),
            Some(at) => {
                cut.set(true);
                text[..at].trim_end_matches(' ').to_owned()
            }
        }
    };
    let names = strings(&described["names"]);
    assert_eq!(table.names(), names, "{name}");
    assert_eq!(table.rows() as u64, described["rows"].as_u64().unwrap());
    let mut departures = Vec::new();
    let mut compared = 0;
    for column in &names {
        let r = &described["variables"][column];
        let at = format!("{name}, {column}");
        let ty = type_name(&table, column);
        assert_eq!(
            as_r(entry(&table, column, MetadataKey::Label)),
            r["label"].as_str().unwrap(),
            "{at}"
        );
        let declared = declared_by_foreign(r);
        assert_eq!(missing_codes(&table, column), declared, "{at}");
        let timed = !matches!(ty.as_str(), "Int" | "Float" | "Str");
        if timed {
            assert_eq!(r["class"], "numeric", "{at}");
            departures.push(Foreign::SecondsSince1582);
        }
        let values = r["values"].as_array().unwrap();
        assert_eq!(values.len(), table.rows(), "{at}");
        for (row, value) in values.iter().enumerate() {
            let here = held(&table, column, row);
            let at = format!("{at}, row {}", row + 1);
            let Some(text) = value.as_str() else {
                assert_eq!(here, Held::Missing, "{at}");
                continue;
            };
            let number = || text.parse::<f64>().unwrap();
            match (&here, ty.as_str()) {
                (Held::Number(bits), _) => assert_eq!(*bits, number().to_bits(), "{at}"),
                (Held::Text(here), _) => assert_eq!(as_r(here), text, "{at}"),
                (Held::Days(days), _) => {
                    assert_eq!((*days as f64 + DAYS_TO_1970) * DAY, number(), "{at}");
                }
                (Held::Micros(micros), _) => {
                    assert_eq!(*micros as f64 / 1e6 + DAYS_TO_1970 * DAY, number(), "{at}");
                }
                (Held::Span(micros), _) => assert_eq!(*micros as f64 / 1e6, number(), "{at}"),
                (Held::Count(count), period) => {
                    // The seconds are a whole day, and the day lies in the period.
                    let days = number() / DAY - DAYS_TO_1970;
                    assert_eq!(days, days.round(), "{at}");
                    let (year, month) = year_and_month(days as i64);
                    let months = (year - 1970) * 12 + month - 1;
                    let wanted = if period == "Period:month" {
                        months
                    } else {
                        months.div_euclid(3)
                    };
                    assert_eq!(*count, wanted, "{at}");
                }
                (Held::Missing, "Str") => {
                    assert!(declared.iter().any(|code| code == text), "{at}");
                    departures.push(Foreign::TextDeclaredMissingKept);
                }
                (other, _) => panic!("{at}: {other:?} here, {text} in R"),
            }
        }
        compared += values.len() + 2;
    }
    if cut.get() {
        departures.push(Foreign::CutAtALetter);
    }
    departures.sort_by_key(|d| *d as u8);
    departures.dedup();
    (departures, compared)
}

#[test]
fn a_file_is_read_as_foreign_reads_it_but_for_the_places_named() {
    use Foreign::{CutAtALetter, Refused, SecondsSince1582, TextDeclaredMissingKept};
    let described = json("r/por_read.json");
    assert_eq!(described["reference"]["foreign"], "0.8.91");
    let files = described["files"].as_object().unwrap();
    let mut met = Vec::new();
    for (name, description) in files {
        let (departures, compared) = as_foreign_reads(name, &description["foreign"]);
        if compared > 0 {
            zeff_validation::check("import", "r/por_read.json", &format!("{name}, as foreign reads it")).agreed(
                "an SPSS portable file as R's foreign reads it: each number bit for bit, text, labels of variables, and the values declared missing. foreign gives every date, time and span of time as seconds since 1582, leaves a text that is declared missing as it is, and cuts a text at a letter that is not ASCII",
                compared,
            );
        }
        met.push((name.as_str(), departures));
    }
    let whole = vec![SecondsSince1582, TextDeclaredMissingKept];
    assert_eq!(
        met,
        vec![
            ("built.por", whole.clone()),
            (
                "built_1252.por",
                vec![SecondsSince1582, TextDeclaredMissingKept, CutAtALetter]
            ),
            ("built_cut.por", vec![Refused]),
            ("built_ebcdic.por", whole),
            ("built_newer.por", vec![Refused]),
            ("built_notes.por", vec![Refused]),
            ("built_odd.por", vec![Refused]),
        ]
    );
}

/// A portable file is known by its mark whatever its name, and a file named as one is the
/// reader's where its bytes say nothing.
#[test]
fn the_reader_knows_a_portable_file_by_its_mark_and_by_its_name() {
    for name in FILES {
        let file = file(name);
        for extension in [Some("por"), Some("sav"), Some("csv"), Some("txt"), None] {
            assert_eq!(SpssFile.sniff(extension, &file), Sniff::Yes, "{name}");
        }
    }
    let text: &[u8] = b"id,wage\n1,23.5\n";
    assert_eq!(SpssFile.sniff(Some("por"), text), Sniff::Yes);
    assert_eq!(SpssFile.sniff(Some("por"), b""), Sniff::Yes);
    assert_eq!(
        try_read(text, None).unwrap_err(),
        "`data/file.sav` is not an SPSS file"
    );
    // A file that ends before its mark is no portable file yet.
    let whole = file("built.por");
    assert_eq!(SpssFile.sniff(None, &whole[..400]), Sniff::No);
    assert_eq!(SpssFile.sniff(Some("por"), &whole[..400]), Sniff::Yes);
    assert_eq!(
        try_read(&whole[..400], None).unwrap_err(),
        "`data/file.sav` is not an SPSS file"
    );
    // Another kind by its first bytes, under the name of a portable file.
    let system = file("built_codes.sav");
    assert_eq!(SpssFile.sniff(Some("por"), &system), Sniff::Yes);
    assert_eq!(read(&system, None).table.rows(), 6);
    let stata = bytes("r/dta_files/haven_118.dta");
    assert_eq!(SpssFile.sniff(Some("por"), &stata), Sniff::No);
}

#[test]
fn the_text_is_read_as_windows_1252_or_in_the_encoding_named() {
    let text = |name: &str, encoding: Option<&str>, column: &str, row: usize| {
        held(&read(&file(name), encoding).table, column, row)
    };
    // Without `encoding:` the text is Windows-1252.
    let accents = read(&file("built_1252.por"), None).table;
    assert_eq!(held(&accents, "NAME", 1), Held::Text("Bé".to_owned()));
    assert_eq!(held(&accents, "NAME", 5), Held::Text("Zoë".to_owned()));
    assert_eq!(held(&accents, "TOWN", 0), Held::Text("Orléans".to_owned()));
    assert_eq!(
        entry(&accents, "NAME", MetadataKey::Label),
        "Name, as given: prénom"
    );
    assert_eq!(
        value_labels(&accents, "TOWN"),
        [
            (
                "Northampton".to_owned(),
                "A town of the Midlands".to_owned()
            ),
            ("Orléans".to_owned(), "Une ville".to_owned())
        ]
    );
    // In the encoding the call names: the same bytes are other letters.
    assert_eq!(
        text("built_1252.por", Some("windows-1252"), "NAME", 1),
        Held::Text("Bé".to_owned())
    );
    assert_eq!(
        text("built_1252.por", Some("windows-1251"), "NAME", 1),
        Held::Text("Bй".to_owned())
    );
    assert_eq!(
        text("built_1252.por", Some("iso-8859-7"), "NAME", 5),
        Held::Text("Zoλ".to_owned())
    );
    // Bytes the encoding named does not have are refused, by the place they stand in.
    assert_eq!(
        try_read(&file("built_1252.por"), Some("utf-8")).unwrap_err(),
        "the label of `NAME` in `data/file.sav` cannot be decoded as UTF-8"
    );
    // A file in another character set is read through its own table, whatever the call
    // names.
    for encoding in [None, Some("utf-8"), Some("shift_jis")] {
        let ebcdic = read(&file("built_ebcdic.por"), encoding).table;
        let plain = read(&file("built.por"), None).table;
        for ((name, here), (_, there)) in ebcdic.columns().zip(plain.columns()) {
            assert_eq!(format!("{here:?}"), format!("{there:?}"), "{name}");
        }
    }
    // The blanks at the end of a text are left off.
    assert_eq!(
        text("built.por", None, "NAME", 0),
        Held::Text("Ann".to_owned())
    );
    assert_eq!(
        text("built.por", None, "NAME", 2),
        Held::Text(String::new())
    );
}

#[test]
fn the_names_are_made_as_the_call_asks_and_the_weight_follows() {
    let content = file("built_notes.por");
    let kept = read(&content, None);
    assert_eq!(kept.table.names().last().unwrap(), "CASEWT");
    let said = |read: &FileRead, part: &str| read.messages.iter().any(|m| m.message.contains(part));
    assert!(said(
        &kept,
        "the file names CASEWT as the variable its cases are weighted by"
    ));
    assert!(said(&kept, "as in `weights: CASEWT`"));
    assert!(said(&kept, "M1, M2, M3, M4, M5, M6 and 1 more"));
    let mut options = options(None);
    options.text.names = NameRule::Snake;
    let snake = SpssFile.read(&content, &options, &PLACE).unwrap();
    assert_eq!(snake.table.names().last().unwrap(), "casewt");
    assert!(said(&snake, "the file names casewt as the variable"));
    assert!(said(&snake, "as in `weights: casewt`"));
    assert!(!said(&snake, "CASEWT as the variable"));
    assert!(said(&snake, "m1, m2, m3, m4, m5, m6 and 1 more"));
    // The columns without the data are named alike.
    let schema = SpssFile.schema(&content, &options, &PLACE).unwrap();
    let names: Vec<&str> = schema
        .columns
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(names, snake.table.names());
    // The values are those of the file under either rule.
    for (kept, snake) in kept.table.columns().zip(snake.table.columns()) {
        assert_eq!(format!("{:?}", kept.1), format!("{:?}", snake.1));
    }
}

#[test]
fn a_file_that_is_not_whole_is_refused_and_never_stops_the_engine() {
    let mut refused = 0usize;
    let mut read_whole = 0usize;
    for name in FILES {
        let whole = file(name);
        let rows = read(&whole, None).table.rows();
        // Cut short at every byte: refused, with the path in the message. The mark of the
        // end of the data fills the last line, so a file cut inside the mark is read whole.
        for end in 0..whole.len() {
            match try_read(&whole[..end], None) {
                Err(message) => {
                    assert!(
                        message.contains("`data/file.sav`"),
                        "{name} cut at {end}: {message}"
                    );
                    refused += 1;
                }
                Ok(read) => {
                    assert_eq!(read.table.rows(), rows, "{name} cut at {end}");
                    assert!(whole.len() - end < 82, "{name} cut at {end}");
                    read_whole += 1;
                }
            }
        }
        // Any one byte changed: read or refused, as Windows-1252 and under an encoding the
        // call names.
        for at in 0..whole.len() {
            for change in [0x00, 0xFF, b'/', whole[at] ^ 0x55] {
                let mut changed = whole.clone();
                changed[at] = change;
                let _ = try_read(&changed, None);
                let _ = try_read(&changed, Some("shift_jis"));
            }
        }
    }
    assert!(refused > 11_000, "{refused} cut files refused");
    assert!(read_whole < 7 * 82, "{read_whole} cut files read");
}

/// A file with one run of its characters put for another of the same length. The lines of
/// a portable file are 80 characters long, so the run is looked for in the file without the
/// ends of its lines.
fn rewritten(whole: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    assert_eq!(from.len(), to.len());
    let mut run: Vec<u8> = whole
        .iter()
        .copied()
        .filter(|b| !b"\r\n".contains(b))
        .collect();
    let found: Vec<usize> = run
        .windows(from.len())
        .enumerate()
        .filter(|(_, w)| *w == from)
        .map(|(at, _)| at)
        .collect();
    assert_eq!(found.len(), 1, "{}", String::from_utf8_lossy(from));
    run[found[0]..found[0] + to.len()].copy_from_slice(to);
    run.chunks(80)
        .flat_map(|line| line.iter().copied().chain(*b"\r\n"))
        .collect()
}

#[test]
fn every_message_of_a_portable_file_that_is_read() {
    let built = file("built.por");
    let ebcdic = file("built_ebcdic.por");
    let odd = file("built_odd.por");
    // `Identifier`, the label of the first variable, in EBCDIC, with a byte that is no
    // character of the file's table.
    let label = [0xC9, 0x84, 0x85, 0x95, 0xA3, 0x89, 0x86, 0x89, 0x85, 0x99];
    let mut off = label;
    off[1] = 0xFF;
    let owned: Vec<(&str, Vec<u8>)> = vec![
        ("data/built.por", built.clone()),
        ("data/cut.por", file("built_cut.por")),
        ("data/ebcdic.por", ebcdic.clone()),
        ("data/accents.por", file("built_1252.por")),
        ("data/newer.por", file("built_newer.por")),
        ("data/notes.por", file("built_notes.por")),
        ("data/odd.por", odd.clone()),
        ("data/portable.bin", built.clone()),
        ("data/portable.csv", built.clone()),
        ("data/portable.sav", built.clone()),
        ("data/cut_short.por", built[..700].to_vec()),
        ("data/cut_data.por", built[..built.len() - 200].to_vec()),
        ("data/text.por", b"id,wage\n1,2.5\n".to_vec()),
        ("data/nothing.por", Vec::new()),
        (
            "data/no_record.por",
            rewritten(&built, b"SPSSPORTA8/2027", b"SPSSPORTa8/2027"),
        ),
        (
            "data/bad_count.por",
            rewritten(&built, b"70/2/ID5/8/0/", b"70/2/ID5/x/0/"),
        ),
        ("data/bad_number.por", rewritten(&built, b"1F.O/", b"1F.U/")),
        ("data/too_large.por", rewritten(&built, b"1+5/", b"1+T0")),
        ("data/fewer.por", rewritten(&built, b"4Q/5B/", b"4P/5B/")),
        ("data/twice.por", rewritten(&odd, b"70/2/R2", b"70/2/R1")),
        ("data/off_table.por", rewritten(&ebcdic, &label, &off)),
    ];
    let files: Vec<(&str, &[u8])> = owned
        .iter()
        .map(|(path, content)| (*path, content.as_slice()))
        .collect();
    let scripts = [
        "import(\"data/built.por\").describe().print()\n",
        "import(\"data/built.por\").select([ID, SEX, AGREE, INCOME, HEIGHT, TOWN, DAY, WHEN, SPAN, MONTH, QUARTER, WEEK, WRITTEN]).print()\n",
        "import(\"data/notes.por\", names: snake).select([id, casewt]).print()\n",
        "import(\"data/odd.por\", names: snake).print()\n",
        "import(\"data/cut.por\").select([ID, X, NAME]).print()\n",
        "import(\"data/ebcdic.por\").select([ID, X, NAME]).print()\n",
        "import(\"data/ebcdic.por\", encoding: \"utf-8\").select([ID]).head(2).print()\n",
        "import(\"data/accents.por\").select([ID, NAME, TOWN]).print()\n",
        "import(\"data/accents.por\", encoding: \"windows-1251\").select([ID, NAME]).print()\n",
        "import(\"data/accents.por\", encoding: \"utf-8\")\n",
        "import(\"data/newer.por\").print()\n",
        "import(\"data/notes.por\").print()\n",
        "import(\"data/odd.por\").describe().print()\n",
        "import(\"data/portable.bin\").select([ID]).head(2).print()\n",
        "import(\"data/portable.bin\", format: \"spss\").select([ID]).head(2).print()\n",
        "import(\"data/portable.sav\").select([ID]).head(2).print()\n",
        "import(\"data/portable.csv\")\n",
        "import(\"data/cut_short.por\")\n",
        "import(\"data/cut_data.por\")\n",
        "import(\"data/text.por\")\n",
        "import(\"data/nothing.por\")\n",
        "import(\"data/no_record.por\")\n",
        "import(\"data/bad_count.por\")\n",
        "import(\"data/bad_number.por\")\n",
        "import(\"data/too_large.por\")\n",
        "import(\"data/fewer.por\")\n",
        "import(\"data/twice.por\")\n",
        "import(\"data/off_table.por\")\n",
        "import(\"data/built.por\", sheet: 1)\n",
        "import(\"data/built.por\", na_values: [\"x\"])\n",
        "import(\"data/built.por\", columns: [ID])\n",
    ];
    let mut out = String::new();
    for script in scripts {
        let outcome = run_with(&files, script);
        out.push_str(&format!(
            "{script}---\n{}{}\n",
            outcome.output.stdout, outcome.output.stderr
        ));
    }
    insta::assert_snapshot!("every_message_of_a_portable_file_that_is_read", out);
}
