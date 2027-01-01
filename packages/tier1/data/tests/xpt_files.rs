//! SAS transport files, held to their descriptions and to what R reads from them (release
//! 0.12.0, step 9b; Language Reference, sections 4.3 and 6.1; testing handbook, section 1.1,
//! "Storage round trips").
//!
//! `tests/reference/xpt/` holds transport files laid out byte by byte by
//! `tests/reference/xpt_build.py`, with `built.json`, which says what each holds; and two
//! files `haven` wrote. `tests/reference/r/xpt_read.json` says what R's `haven` reads from
//! every one. The reader of the kernel is held to both, value by value, and each place where
//! `haven` gives something other than the file holds is named.

mod spss_common;

use serde_json::Value as Json;
use spss_common::{
    Held, bytes, entry, held, json, micros_of, missing_codes, strings, type_name, year_and_month,
};
use std::collections::{BTreeMap, BTreeSet};
use zeff_columns::MetadataKey;
use zeff_columns::sas_read::Met;
use zeff_columns::xpt_read;

fn read(name: &str) -> xpt_read::Read {
    use zeff_data::reader::Reader;
    let content = bytes(&format!("xpt/{name}"));
    let mut read = xpt_read::read(&content, None, None).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    // The table `import`'s reader hands back, which is the one the kernel reads: every
    // comparison below is of this table (step 9c).
    let through = zeff_data::sas_read::SasFile
        .read(&content, &spss_common::options(None), &spss_common::PLACE)
        .unwrap_or_else(|e| panic!("{name}: {}", e.message));
    assert_eq!(
        format!("{:?}", through.table),
        format!("{:?}", read.table),
        "{name}"
    );
    read.table = through.table;
    read
}

/// The days from 1 January 1960, where SAS counts from, to 1970.
const DAYS_TO_1970: f64 = 3_653.0;

#[test]
fn every_built_file_is_read_as_it_was_built() {
    let built = json("xpt/built.json");
    let files = built["files"].as_object().unwrap();
    assert_eq!(files.len(), 10);
    let mut compared = 0;
    for (name, described) in files {
        let before = compared;
        let xpt_read::Read { table, facts } = read(name);
        assert_eq!(u64::from(facts.version), described["version"], "{name}");
        assert_eq!(
            facts.encoding.as_deref(),
            described["encoding"].as_str(),
            "{name}"
        );
        assert_eq!(facts.table, described["table"], "{name}");
        assert_eq!(facts.label, described["label"], "{name}");
        assert_eq!(facts.tables, strings(&described["tables"]), "{name}");
        assert_eq!(facts.release, "9.4", "{name}");
        let names = strings(&described["names"]);
        assert_eq!(table.names(), names, "{name}");
        assert_eq!(
            table.rows() as u64,
            described["rows"].as_u64().unwrap(),
            "{name}"
        );
        assert_eq!(facts.met.len(), names.len(), "{name}");
        for column in &names {
            let wanted = &described["variables"][column];
            let at = format!("{name}, {column}");
            let ty = type_name(&table, column);
            assert_eq!(ty, wanted["type"], "{at}");
            assert_eq!(
                entry(&table, column, MetadataKey::Format),
                wanted["format"],
                "{at}"
            );
            assert_eq!(
                entry(&table, column, MetadataKey::Label),
                wanted["label"],
                "{at}"
            );
            assert_eq!(
                missing_codes(&table, column),
                strings(&wanted["missing_codes"]),
                "{at}"
            );
            let values = wanted["values"].as_array().unwrap();
            assert_eq!(values.len(), table.rows(), "{at}");
            for (row, value) in values.iter().enumerate() {
                let whole = |text: &str| text.parse::<i64>().unwrap();
                let wanted = match value.as_str() {
                    None => Held::Missing,
                    Some(text) => match ty.as_str() {
                        "Int" | "Float" => Held::Number(text.parse::<f64>().unwrap().to_bits()),
                        "Str" => Held::Text(text.to_owned()),
                        "Date" => Held::Days(whole(text)),
                        "DateTime" => Held::Micros(whole(text) * 1000),
                        "Duration" => Held::Span(micros_of(text)),
                        _ => Held::Count(whole(text)),
                    },
                };
                assert_eq!(held(&table, column, row), wanted, "{at}, row {}", row + 1);
            }
            compared += values.len() + 4;
        }
        zeff_validation::check("import", "xpt/built.json", name).agreed(
            "a SAS transport file laid out byte by byte from what is known of its format: each number the nearest double to the one stored, text, dates to the day, times to the millisecond, spans of time, periods, the format each variable is shown in, its label, and the special missing values it holds",
            compared - before,
        );
    }
    assert_eq!(compared, 1_994);
}

#[test]
fn what_a_reading_meets_is_counted() {
    let met = |name: &str| -> Vec<(String, Met)> {
        let read = read(name);
        read.table
            .names()
            .iter()
            .map(|name| (*name).to_owned())
            .zip(read.facts.met)
            .filter(|(_, met)| *met != Met::default())
            .collect()
    };
    let of = |special, beyond, not_whole| Met {
        special,
        beyond,
        not_whole,
        week_as_day: false,
    };
    assert_eq!(
        met("built_notes.xpt"),
        [
            ("DAY".to_owned(), of(0, 2, 2)),
            ("STAMP".to_owned(), of(0, 2, 0)),
            ("SPAN".to_owned(), of(0, 1, 0)),
            ("MONTH".to_owned(), of(0, 1, 2)),
            (
                "WEEK".to_owned(),
                Met {
                    week_as_day: true,
                    ..Met::default()
                }
            ),
            ("MISS".to_owned(), of(3, 0, 0)),
        ]
    );
    // The table written four ways meets the same every time: its special missing values.
    for name in [
        "built.xpt",
        "built_136.xpt",
        "built_8.xpt",
        "built_8_six.xpt",
    ] {
        assert_eq!(
            met(name),
            [
                ("TAG".to_owned(), of(6, 0, 0)),
                ("W2".to_owned(), of(1, 0, 0)),
                ("W3".to_owned(), of(1, 0, 0)),
            ],
            "{name}"
        );
    }
}

/// Where `haven` 2.5.5 gives something other than the reader does, with the reason.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
enum Departure {
    /// `haven` does not read a file in which a column is described in 136 bytes, as a VAX
    /// wrote it.
    ShortDescriptionRefused,
    /// `haven` does not read a file of version 8 that gives its number of columns in six
    /// digits.
    SixDigitsRefused,
    /// `haven` reads the tables after the first as rows of the first.
    TablesReadAsRows,
    /// `haven` takes the empty rows at the end of a table for the blanks that fill the last
    /// record, though the file says how many rows it has.
    CountedRowsDropped,
    /// `haven` gives every value of a number kept in two bytes as missing.
    TwoBytesAsMissing,
    /// `haven` gives a text that is not UTF-8 as its bytes, of no encoding. Here it is read
    /// as Windows-1252.
    TextAsBytes,
    /// `haven` cuts a number of more than 53 bits where the nearest double lies above it.
    Cut,
    /// `haven` gives the greatest numbers the form holds as infinite. A double holds them.
    Infinite,
    /// `haven` misreads a number whose first digit of sixteen is nought.
    FirstDigitNought,
    /// `haven` gives nought with a power of sixteen as missing. Only the 28 first bytes SAS
    /// writes are missing values here.
    NoughtAsMissing,
    /// `haven` knows a date by fewer formats than SAS has, and gives one shown by another
    /// as its days since 1960. Here it is a Date.
    DaysSince1960,
    /// `haven` gives a month or a quarter as the days SAS holds, since 1960. Here it is a
    /// Period.
    DaysForAPeriod,
    /// `haven` keeps the part of a day a date holds. A Date here is the day, with a note.
    PartOfADay,
    /// `haven` gives a day, a time or a span beyond what the type of Zeff holds as a number
    /// far beyond any calendar. Here it is `NA`, with a note.
    BeyondItsType,
}

/// One file as the reader gives it, held to `haven`'s description of it. Gives the
/// departures met, each with the number of places it was met in, and the number of things
/// compared.
fn as_r_reads(name: &str, described: &Json) -> (BTreeMap<Departure, usize>, usize) {
    let mut departures = BTreeMap::new();
    let mut met = |departure: Departure| *departures.entry(departure).or_insert(0) += 1;
    if described["refused"].as_bool() == Some(true) {
        // It is read here.
        let read = read(name);
        met(match (read.facts.version, read.table.rows()) {
            (5, 12) => Departure::ShortDescriptionRefused,
            (8, 12) => Departure::SixDigitsRefused,
            other => panic!("{name}: {other:?}"),
        });
        return (departures, 0);
    }
    let xpt_read::Read { table, facts } = read(name);
    assert_eq!(facts.label, described["label"], "{name}");
    let names = strings(&described["names"]);
    assert_eq!(table.names(), names, "{name}");
    // The rows: `haven` may read more or fewer, and the rows both read are compared.
    let r_rows = described["rows"].as_u64().unwrap() as usize;
    let rows = match r_rows.cmp(&table.rows()) {
        std::cmp::Ordering::Equal => r_rows,
        std::cmp::Ordering::Greater => {
            assert!(facts.tables.len() > 1, "{name}");
            met(Departure::TablesReadAsRows);
            table.rows()
        }
        std::cmp::Ordering::Less => {
            assert_eq!(facts.version, 8, "{name}");
            for row in r_rows..table.rows() {
                for column in &names {
                    assert_eq!(held(&table, column, row), Held::Text(String::new()));
                }
            }
            met(Departure::CountedRowsDropped);
            r_rows
        }
    };
    let mut compared = 0;
    for column in &names {
        let r = &described["variables"][column];
        let at = format!("{name}, {column}");
        let ty = type_name(&table, column);
        let class = r["class"].as_str().unwrap();
        // The format: `haven` leaves off the point that ends one without decimals.
        let format = entry(&table, column, MetadataKey::Format);
        let r_format = r["format"].as_str().unwrap();
        assert!(
            format == r_format || format.trim_end_matches('.') == r_format,
            "{at}: {format} and {r_format}"
        );
        assert_eq!(
            entry(&table, column, MetadataKey::Label),
            r["label"].as_str().unwrap(),
            "{at}"
        );
        if r["not_utf8"].as_bool() == Some(true) {
            assert_eq!(facts.encoding.as_deref(), Some("windows-1252"), "{at}");
            met(Departure::TextAsBytes);
        }
        let values = &r["values"].as_array().unwrap()[..rows];
        if ty == "Int"
            && rows > 0
            && values.iter().all(Json::is_null)
            && (0..rows).any(|row| held(&table, column, row) != Held::Missing)
        {
            met(Departure::TwoBytesAsMissing);
            continue;
        }
        // The special missing values: `haven` gives the letter of each.
        let tags: BTreeSet<String> = r["tags"]
            .as_array()
            .unwrap()
            .iter()
            .take(rows)
            .filter_map(|tag| tag.as_str().map(|letter| format!(".{letter}")))
            .collect();
        let codes: BTreeSet<String> = missing_codes(&table, column).into_iter().collect();
        assert_eq!(codes, tags, "{at}");
        let days_kept = class == "numeric" && ty != "Int" && ty != "Float";
        match (days_kept, ty.as_str()) {
            (false, _) => {}
            (true, "Date") => met(Departure::DaysSince1960),
            (true, "Period:month" | "Period:quarter") => met(Departure::DaysForAPeriod),
            (true, other) => panic!("{at}: {other} here, a number in R"),
        }
        for (row, value) in values.iter().enumerate() {
            let here = held(&table, column, row);
            let at = format!("{at}, row {}", row + 1);
            let Some(text) = value.as_str() else {
                match here {
                    Held::Missing => {}
                    // Nought with a power of sixteen.
                    Held::Number(0) => met(Departure::NoughtAsMissing),
                    other => panic!("{at}: {other:?}, missing in R"),
                }
                continue;
            };
            let number = || text.parse::<f64>().unwrap();
            match here {
                Held::Number(bits) => {
                    let (here, r) = (f64::from_bits(bits), number());
                    if here == r {
                    } else if r.is_infinite() {
                        assert!(here.is_finite() && here.abs() > 1e75, "{at}");
                        met(Departure::Infinite);
                    } else if f64::from_bits(r.abs().to_bits() + 1) == here.abs()
                        && r.is_sign_negative() == here.is_sign_negative()
                    {
                        // The double next above the one `haven` gives.
                        met(Departure::Cut);
                    } else {
                        met(Departure::FirstDigitNought);
                    }
                }
                Held::Text(here) => assert_eq!(here, text, "{at}"),
                Held::Days(days) => {
                    let r_days = if days_kept {
                        number() - DAYS_TO_1970
                    } else {
                        number()
                    };
                    if r_days.fract() != 0.0 {
                        met(Departure::PartOfADay);
                    }
                    assert_eq!(days as f64, r_days.floor(), "{at}");
                }
                // `haven` writes a time in milliseconds.
                Held::Micros(micros) => assert_eq!(micros as f64 / 1e3, number(), "{at}"),
                Held::Span(micros) => assert_eq!(micros as f64 / 1e6, number(), "{at}"),
                Held::Count(count) => {
                    let days = number() - DAYS_TO_1970;
                    if days.fract() != 0.0 {
                        met(Departure::PartOfADay);
                    }
                    let (year, month) = year_and_month(days.floor() as i64);
                    let months = (year - 1970) * 12 + month - 1;
                    let wanted = if ty == "Period:month" {
                        months
                    } else {
                        months.div_euclid(3)
                    };
                    assert_eq!(count, wanted, "{at}");
                }
                Held::Missing => {
                    assert!(
                        ty != "Int" && ty != "Float" && ty != "Str",
                        "{at}: {text} in R"
                    );
                    assert!(number().abs() >= 9.2e11, "{at}: {text} in R");
                    met(Departure::BeyondItsType);
                }
                Held::Level(_) => panic!("{at}: a category"),
            }
        }
        compared += values.len() + 3;
    }
    (departures, compared)
}

#[test]
fn every_file_is_read_as_r_reads_it_but_for_what_is_named() {
    use Departure::*;
    let r = json("r/xpt_read.json");
    assert_eq!(r["reference"]["haven"], "2.5.5");
    let files = r["files"].as_object().unwrap();
    assert_eq!(files.len(), 12);
    let wanted: &[(&str, &[(Departure, usize)])] = &[
        // The months and quarters, which `haven` gives as days; the number kept in two
        // bytes; and in the file of version 5 the one text that is not UTF-8.
        (
            "built.xpt",
            &[
                (TwoBytesAsMissing, 1),
                (TextAsBytes, 1),
                (DaysForAPeriod, 3),
            ],
        ),
        ("built_136.xpt", &[(ShortDescriptionRefused, 1)]),
        (
            "built_8.xpt",
            &[(TwoBytesAsMissing, 1), (DaysForAPeriod, 3)],
        ),
        ("built_8_six.xpt", &[(SixDigitsRefused, 1)]),
        ("built_blank.xpt", &[]),
        ("built_blank_8.xpt", &[(CountedRowsDropped, 1)]),
        (
            "built_hard.xpt",
            &[
                (Cut, 18),
                (Infinite, 2),
                (FirstDigitNought, 5),
                (NoughtAsMissing, 4),
            ],
        ),
        ("built_none.xpt", &[(DaysForAPeriod, 3)]),
        (
            "built_notes.xpt",
            &[
                (DaysSince1960, 1),
                (DaysForAPeriod, 1),
                (PartOfADay, 3),
                (BeyondItsType, 6),
            ],
        ),
        ("built_three.xpt", &[(TablesReadAsRows, 1)]),
        ("haven_5.xpt", &[]),
        ("haven_8.xpt", &[]),
    ];
    let mut compared = 0;
    for ((name, described), (wanted_name, wanted)) in files.iter().zip(wanted) {
        assert_eq!(name, wanted_name);
        let (departures, count) = as_r_reads(name, described);
        assert_eq!(
            departures,
            wanted.iter().copied().collect::<BTreeMap<_, _>>(),
            "{name}"
        );
        if count > 0 {
            zeff_validation::check("import", "r/xpt_read.json", name).agreed(
                "a SAS transport file as R's haven reads it: each number, text, dates to the day, times to the millisecond, labels and the special missing values. haven cuts a number short where import rounds to the nearest double, gives a date in a format it does not know as days since 1960, and reads the later tables of a file as rows of the first",
                count,
            );
        }
        compared += count;
    }
    assert_eq!(compared, 1_203);
}

#[test]
fn the_files_haven_wrote_are_read() {
    let xpt_read::Read { table, facts } = read("haven_5.xpt");
    assert_eq!(
        (facts.table.as_str(), facts.label.as_str(), facts.version),
        ("SMALL", "A small table", 5)
    );
    assert_eq!(facts.encoding.as_deref(), Some("utf-8"));
    assert_eq!((table.rows(), table.names().len()), (6, 7));
    // Version 5 keeps forty characters of a label.
    assert_eq!(
        entry(&table, "NAME", MetadataKey::Label),
        "A name that is given a label of more tha"
    );
    assert_eq!(type_name(&table, "ID"), "Int");
    assert_eq!(held(&table, "X", 4), Held::Number(0.1f64.to_bits()));
    assert_eq!(held(&table, "X", 5), Held::Number((1.0f64 / 3.0).to_bits()));
    assert_eq!(held(&table, "NAME", 4), Held::Text("café".to_owned()));
    assert_eq!(held(&table, "NAME", 5), Held::Text(" lead".to_owned()));
    assert_eq!(missing_codes(&table, "TAG"), ["._", ".A", ".Z"]);

    let xpt_read::Read { table, facts } = read("haven_8.xpt");
    assert_eq!(
        (facts.table.as_str(), facts.label.as_str(), facts.version),
        ("A_LONGER_TABLE_NAME", "A small table", 8)
    );
    assert_eq!((table.rows(), table.names().len()), (6, 8));
    assert_eq!(table.names()[7], "A_LONG_NAME_OF_A_VARIABLE");
    assert_eq!(
        entry(&table, "NAME", MetadataKey::Label),
        "A name that is given a label of more than forty characters in all"
    );
    assert_eq!(
        entry(&table, "TAG", MetadataKey::Label),
        "A second label of more than forty characters, so that the list holds two"
    );
    assert_eq!(type_name(&table, "DAY"), "Date");
    assert_eq!(held(&table, "DAY", 1), Held::Days(18_321));
    assert_eq!(type_name(&table, "WHEN"), "DateTime");
    assert_eq!(type_name(&table, "SPAN"), "Duration");
    assert_eq!(held(&table, "SPAN", 5), Held::Span(45_296_000_000));
}
