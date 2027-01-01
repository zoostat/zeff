//! SAS data files, held to their descriptions and to what R reads from them (release 0.12.0,
//! step 9a; Language Reference, sections 4.3 and 6.1; testing handbook, section 1.1,
//! "Storage round trips").
//!
//! `tests/reference/sas/` holds data files laid out byte by byte by
//! `tests/reference/sas_build.py`, with `built.json`, which says what each holds; and the one
//! file here that SAS wrote, `iris.sas7bdat`. `tests/reference/r/sas_read.json` says what R's
//! `haven` reads from every one. The reader of the kernel is held to both, value by value,
//! and each place where `haven` gives something other than the file holds is named.

mod spss_common;

use serde_json::Value as Json;
use spss_common::{
    Held, bytes, entry, held, json, micros_of, missing_codes, strings, type_name, year_and_month,
};
use std::collections::BTreeSet;
use zeff_columns::MetadataKey;
use zeff_columns::sas_read::{self, Met, Packing, SasError};

/// A file read, with the decoder of its encoding where the kernel asks for one.
fn try_read(name: &str) -> Result<sas_read::Read, SasError> {
    let content = bytes(&format!("sas/{name}"));
    match sas_read::encoding(&content)? {
        Some(label) => {
            let encoding = encoding_rs::Encoding::for_label(label.as_bytes())
                .unwrap_or_else(|| panic!("{name}: no decoder of {label}"));
            let decode = move |bytes: &[u8]| {
                encoding
                    .decode_without_bom_handling_and_without_replacement(bytes)
                    .map(std::borrow::Cow::into_owned)
            };
            sas_read::read(&content, Some(&decode))
        }
        None => sas_read::read(&content, None),
    }
}

fn read(name: &str) -> sas_read::Read {
    let mut read = try_read(name).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    read.table = through_import(&bytes(&format!("sas/{name}")), &read.table, name);
    read
}

/// The table `import`'s reader hands back, which is the one the kernel reads: every
/// comparison below is of this table (step 9c).
fn through_import(content: &[u8], kernel: &zeff_columns::Table, name: &str) -> zeff_columns::Table {
    use zeff_data::reader::Reader;
    let read = zeff_data::sas_read::SasFile
        .read(content, &spss_common::options(None), &spss_common::PLACE)
        .unwrap_or_else(|e| panic!("{name}: {}", e.message));
    assert_eq!(format!("{:?}", read.table), format!("{kernel:?}"), "{name}");
    read.table
}

/// The days from 1 January 1960, where SAS counts from, to 1970.
const DAYS_TO_1970: f64 = 3_653.0;

#[test]
fn every_built_file_is_read_as_it_was_built() {
    let built = json("sas/built.json");
    let files = built["files"].as_object().unwrap();
    assert_eq!(files.len(), 17);
    let mut compared = 0;
    for (name, described) in files {
        let before = compared;
        let sas_read::Read { table, facts } = read(name);
        assert_eq!(facts.wide, described["bits"] == 64, "{name}");
        assert_eq!(
            facts.big_endian,
            described["first_byte"] == "most",
            "{name}"
        );
        let packing = match facts.packing {
            Packing::Plain => "none",
            Packing::RunLength => "run length",
            Packing::Ross => "Ross",
        };
        assert_eq!(packing, described["packing"], "{name}");
        assert_eq!(
            facts.encoding.as_deref(),
            described["encoding"].as_str(),
            "{name}"
        );
        assert_eq!(facts.table, described["table"], "{name}");
        assert_eq!(facts.label, described["label"], "{name}");
        assert_eq!(facts.release, "9.0401M2", "{name}");
        let names = strings(&described["names"]);
        assert_eq!(table.names(), names, "{name}");
        assert_eq!(table.rows() as u64, described["rows"].as_u64().unwrap());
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
        zeff_validation::check("import", "sas/built.json", name).agreed(
            "a SAS data file laid out byte by byte from what is known of its format: each number bit for bit, text, dates to the day, times to the millisecond, spans of time, periods, the format each variable is shown in, its label, and the special missing values it holds",
            compared - before,
        );
    }
    assert_eq!(compared, 6_511);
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
        met("built_notes.sas7bdat"),
        [
            ("DAY".to_owned(), of(0, 2, 2)),
            ("STAMP".to_owned(), of(0, 2, 0)),
            ("SPAN".to_owned(), of(0, 1, 0)),
            ("MONTH".to_owned(), of(0, 1, 2)),
            ("MISS".to_owned(), of(3, 0, 0)),
            ("CODE".to_owned(), of(2, 0, 0)),
        ]
    );
    // The table written six ways meets the same every time: its special missing values.
    for name in [
        "built.sas7bdat",
        "built_64.sas7bdat",
        "built_big.sas7bdat",
        "built_big64.sas7bdat",
        "built_rle.sas7bdat",
        "built_rdc.sas7bdat",
        "built_overlap.sas7bdat",
    ] {
        assert_eq!(met(name), [("MISS".to_owned(), of(6, 0, 0))], "{name}");
    }
}

/// Where `haven` 2.5.5 gives something other than the reader does, with the reason.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
enum Departure {
    /// `haven` does not read a row packed by the scheme of Ross in which a copied stretch
    /// runs on into what it is writing. The scheme allows it, and it is read here.
    OverlapRefused,
    /// `haven` does not read a file of no rows whose description runs over several pages.
    NoRowsRefused,
    /// `haven` gives the width and the decimals of a format only from a file of 64 bits, and
    /// from one of 32 bits the name alone.
    NameOfAFormatAlone,
    /// `haven` knows a date by fewer formats than SAS has, and gives one shown by `JULIAN`
    /// or `WORDDATE` as its days since 1960. Here it is a Date.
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
/// departures met and the number of things compared.
fn as_r_reads(name: &str, described: &Json) -> (BTreeSet<Departure>, usize) {
    let mut departures = BTreeSet::new();
    if described["refused"].as_bool() == Some(true) {
        // It is read here.
        let rows = read(name).table.rows();
        departures.insert(match rows {
            0 => Departure::NoRowsRefused,
            12 => Departure::OverlapRefused,
            _ => panic!("{name}: {rows} rows"),
        });
        return (departures, 0);
    }
    let sas_read::Read { table, facts } = read(name);
    assert_eq!(facts.label, described["label"], "{name}");
    let names = strings(&described["names"]);
    assert_eq!(table.names(), names, "{name}");
    assert_eq!(table.rows() as u64, described["rows"].as_u64().unwrap());
    let mut compared = 0;
    for column in &names {
        let r = &described["variables"][column];
        let at = format!("{name}, {column}");
        let ty = type_name(&table, column);
        let class = r["class"].as_str().unwrap();
        // The format: `haven` leaves off the point that ends one without decimals.
        let format = entry(&table, column, MetadataKey::Format);
        let r_format = r["format"].as_str().unwrap();
        if format != r_format && format.trim_end_matches('.') != r_format {
            let rest = format
                .strip_prefix(r_format)
                .unwrap_or_else(|| panic!("{at}: {format} and {r_format}"));
            assert!(
                !facts.wide && rest.chars().all(|c| c.is_ascii_digit() || c == '.'),
                "{at}: {format} and {r_format}"
            );
            departures.insert(Departure::NameOfAFormatAlone);
        }
        assert_eq!(
            entry(&table, column, MetadataKey::Label),
            r["label"].as_str().unwrap(),
            "{at}"
        );
        // The special missing values: `haven` gives the letter of each.
        let tags: BTreeSet<String> = r["tags"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|tag| tag.as_str().map(|letter| format!(".{letter}")))
            .collect();
        let codes: BTreeSet<String> = missing_codes(&table, column).into_iter().collect();
        assert_eq!(codes, tags, "{at}");
        let days_kept = class == "numeric" && ty != "Int" && ty != "Float";
        match (days_kept, ty.as_str()) {
            (false, _) => {}
            (true, "Date") => {
                departures.insert(Departure::DaysSince1960);
            }
            (true, "Period:month" | "Period:quarter") => {
                departures.insert(Departure::DaysForAPeriod);
            }
            (true, other) => panic!("{at}: {other} here, a number in R"),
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
            match here {
                Held::Number(bits) => assert_eq!(bits, number().to_bits(), "{at}"),
                Held::Text(here) => assert_eq!(here, text, "{at}"),
                Held::Days(days) => {
                    let r_days = if days_kept {
                        number() - DAYS_TO_1970
                    } else {
                        number()
                    };
                    if r_days.fract() != 0.0 {
                        departures.insert(Departure::PartOfADay);
                    }
                    assert_eq!(days as f64, r_days.floor(), "{at}");
                }
                // `haven` writes a time in milliseconds.
                Held::Micros(micros) => assert_eq!(micros as f64 / 1e3, number(), "{at}"),
                Held::Span(micros) => assert_eq!(micros as f64 / 1e6, number(), "{at}"),
                Held::Count(count) => {
                    let days = number() - DAYS_TO_1970;
                    if days.fract() != 0.0 {
                        departures.insert(Departure::PartOfADay);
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
                    departures.insert(Departure::BeyondItsType);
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
    use Departure::{
        BeyondItsType, DaysForAPeriod, DaysSince1960, NameOfAFormatAlone, NoRowsRefused,
        OverlapRefused, PartOfADay,
    };
    let r = json("r/sas_read.json");
    assert_eq!(r["reference"]["haven"], "2.5.5");
    let files = r["files"].as_object().unwrap();
    assert_eq!(files.len(), 18);
    // The table written six ways: the formats `haven` does not know, and from a file of 32
    // bits the names of the formats alone.
    let narrow = [NameOfAFormatAlone, DaysSince1960, DaysForAPeriod];
    let wide = [DaysSince1960, DaysForAPeriod];
    let wanted: &[(&str, &[Departure])] = &[
        ("built.sas7bdat", &narrow),
        ("built_1251.sas7bdat", &[NameOfAFormatAlone]),
        ("built_64.sas7bdat", &wide),
        ("built_big.sas7bdat", &narrow),
        ("built_big64.sas7bdat", &wide),
        ("built_latin1.sas7bdat", &[NameOfAFormatAlone]),
        ("built_many.sas7bdat", &[NameOfAFormatAlone]),
        ("built_none.sas7bdat", &narrow),
        ("built_none_paged.sas7bdat", &[NoRowsRefused]),
        (
            "built_notes.sas7bdat",
            &[
                NameOfAFormatAlone,
                DaysForAPeriod,
                PartOfADay,
                BeyondItsType,
            ],
        ),
        ("built_overlap.sas7bdat", &[OverlapRefused]),
        ("built_packed.sas7bdat", &[]),
        ("built_rdc.sas7bdat", &wide),
        ("built_rle.sas7bdat", &narrow),
        ("built_utf8.sas7bdat", &[NameOfAFormatAlone]),
        ("built_wide_rdc.sas7bdat", &[]),
        ("built_wide_rle.sas7bdat", &[]),
        ("iris.sas7bdat", &[NameOfAFormatAlone]),
    ];
    let mut compared = 0;
    for ((name, described), (wanted_name, wanted)) in files.iter().zip(wanted) {
        assert_eq!(name, wanted_name);
        let (departures, count) = as_r_reads(name, described);
        assert_eq!(
            departures,
            wanted.iter().copied().collect::<BTreeSet<_>>(),
            "{name}"
        );
        if count > 0 {
            zeff_validation::check("import", "r/sas_read.json", name).agreed(
                "a SAS data file as R's haven reads it: each number bit for bit, text, dates to the day, times to the millisecond, labels and the special missing values. haven gives a date in a format it does not know as days since 1960, and a month or a quarter as days",
                count,
            );
        }
        compared += count;
    }
    assert_eq!(compared, 6_189);
}

#[test]
fn the_file_sas_wrote_is_read() {
    let sas_read::Read { table, facts } = read("iris.sas7bdat");
    assert_eq!(
        (
            facts.table.as_str(),
            facts.label.as_str(),
            facts.release.as_str()
        ),
        ("IRIS", "", "9.0401M2")
    );
    assert_eq!(
        (facts.packing, facts.big_endian, facts.wide),
        (Packing::Plain, false, false)
    );
    assert_eq!(facts.encoding.as_deref(), Some("windows-1252"));
    assert_eq!((table.rows(), table.names().len()), (150, 5));
    assert_eq!(type_name(&table, "Sepal_Length"), "Float");
    assert_eq!(
        entry(&table, "Sepal_Length", MetadataKey::Format),
        "BEST12."
    );
    assert_eq!(type_name(&table, "Species"), "Str");
    assert_eq!(entry(&table, "Species", MetadataKey::Format), "$6.");
    assert_eq!(
        held(&table, "Sepal_Length", 0),
        Held::Number(5.1f64.to_bits())
    );
    assert_eq!(held(&table, "Species", 0), Held::Text("setosa".to_owned()));
    assert_eq!(
        held(&table, "Petal_Width", 149),
        Held::Number(1.8f64.to_bits())
    );
    // The file keeps six bytes of a species.
    assert_eq!(
        held(&table, "Species", 149),
        Held::Text("virgin".to_owned())
    );
}
