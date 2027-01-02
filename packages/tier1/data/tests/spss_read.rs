//! SPSS files read by `import` (release 0.12.0, step 8b; Language Reference, sections 4.3 and
//! 6.1; zeff_open_decisions.md, #485; testing handbook, section 1.1, "Storage round trips").
//!
//! Two sets of files are read here, and each reading is held to a description made without
//! the engine. No SPSS wrote or read any of them.
//!
//! 1. The files `tests/reference/sav_build.py` lays out byte by byte: one table in either
//!    order of bytes and each of the three packings, three files in another encoding, and one
//!    that holds what `import` has a note for. `sav/built.json` says what a reader must find,
//!    each value written out beside the stored one.
//! 2. The same files, and the three R's `haven` wrote, as `haven` reads them, in
//!    `r/sav_read.json`.
//!
//! Where `haven` gives something other than the file holds, or other than `import` gives by
//! a rule of its own, the place is named in [`Departure`] with the reason, and the test holds
//! R to the departure, so that a later version of `haven` that changes is seen here.
//!
//! The last tests are of files that are not whole: one cut short at any byte, or with any one
//! byte changed, is refused or read, and never stops the engine.

mod spss_common;

use spss_common::*;
use zeff_columns::{ColumnType, MetadataKey};
use zeff_data::csv::NameRule;
use zeff_data::reader::{FileRead, Reader};
use zeff_data::spss_read::SpssFile;
use zeff_testkit::run_with;

#[test]
fn a_file_laid_out_by_hand_is_read_as_it_was_built() {
    let built = json("sav/built.json");
    let files = built["files"].as_object().unwrap();
    assert_eq!(files.len(), 11);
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
            described["most_significant_byte_first"].as_bool().unwrap(),
            described["packing"].as_str().unwrap().to_owned(),
        ));
        let names = strings(&described["names"]);
        assert_eq!(table.names(), names, "{name}");
        let rows = described["rows"].as_u64().unwrap();
        assert_eq!(table.rows() as u64, rows, "{name}");
        assert!(
            note.starts_with(&format!(
                "data/file.sav read as SPSS: {rows} {} × {} variables. The file carries ",
                if rows == 1 { "row" } else { "rows" },
                names.len()
            )),
            "{name}: {note}"
        );
        let label = described["label"].as_str().unwrap();
        assert_eq!(
            note.ends_with(&format!(". Its data are labelled \"{label}\"")),
            !label.is_empty(),
            "{name}: {note}"
        );
        let said = |part: &str| messages.iter().any(|m| m.message.contains(part));
        // The weight, the documents and the encoding, each in a note of its own or in none.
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
        // A file that names an encoding other than UTF-8, or gives the number of a code
        // page, is read in it, and a note says so.
        let encoding = match name.as_str() {
            "built_1251.sav" | "built_1251_name.sav" => Some("windows-1251"),
            "built_cp1250.sav" => Some("cp1250"),
            _ => None,
        };
        assert_eq!(
            encoding.is_some(),
            described["encoding"].as_str().unwrap() != "UTF-8",
            "{name}"
        );
        assert_eq!(
            said("the file says its text is in the encoding"),
            encoding.is_some(),
            "{name}"
        );
        if let Some(encoding) = encoding {
            assert!(
                said(&format!(
                    "the file says its text is in the encoding {encoding}, and it is read so"
                )),
                "{name}"
            );
        }

        let mut compared = 0;
        for column in &names {
            let expected = &described["variables"][column];
            let at = format!("{name}, {column}");
            let ty = expected["type"].as_str().unwrap();
            assert_eq!(type_name(&table, column), ty, "{at}");
            // A format without decimals is written without them.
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
            assert_eq!(
                entry(&table, column, MetadataKey::Measure),
                expected["measure"].as_str().unwrap(),
                "{at}"
            );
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
            assert_eq!(levels(&table, column), strings(&expected["levels"]), "{at}");
            let values = expected["values"].as_array().unwrap();
            assert_eq!(values.len(), table.rows(), "{at}");
            for (row, value) in values.iter().enumerate() {
                let wanted = match value.as_str() {
                    None => Held::Missing,
                    Some(text) => match ty {
                        "Int" | "Float" => Held::Number(text.parse::<f64>().unwrap().to_bits()),
                        "Str" => Held::Text(text.to_owned()),
                        "Category" | "Category:ordered" => Held::Level(text.to_owned()),
                        "Date" => Held::Days(text.parse().unwrap()),
                        "DateTime" => Held::Micros(text.parse::<i64>().unwrap() * 1000),
                        "Duration" => Held::Span(micros_of(text)),
                        _ => Held::Count(text.parse().unwrap()),
                    },
                };
                assert_eq!(held(&table, column, row), wanted, "{at}, row {}", row + 1);
            }
            compared += values.len() + 7;
        }

        // The columns without the data are those of the reading.
        let schema = SpssFile.schema(&content, &options(None), &PLACE).unwrap();
        let read_as: Vec<(String, ColumnType)> = table
            .columns()
            .map(|(name, column)| (name.to_owned(), column.ty()))
            .collect();
        assert_eq!(schema.columns, read_as, "{name}");

        zeff_validation::check("import", "sav/built.json", name).agreed(
            "an SPSS system file laid out byte by byte from the description of its format: each number bit for bit, text, dates to the day, times to the millisecond, spans of time, periods, print formats, measurement levels, labels of variables and of values, the values declared missing, and the levels of each category",
            compared,
        );
    }
    // Either order of bytes, in each of the three packings.
    assert_eq!(seen.len(), 6, "{seen:?}");
}

#[test]
fn a_file_is_read_as_haven_reads_it_but_for_the_places_named() {
    use Departure::{BeyondADate, CodesForACategory, LabelsOnADate, Refused, SecondsSince1582};
    let described = json("r/sav_read.json");
    assert_eq!(described["reference"]["haven"], "2.5.5");
    let files = described["files"].as_object().unwrap();
    let mut met = Vec::new();
    for (name, description) in files {
        let (departures, compared) = as_r_reads(name, description);
        if compared > 0 {
            zeff_validation::check("import", "r/sav_read.json", name).agreed(
                "an SPSS system file as R's haven reads it: each number bit for bit, text, dates to the day, times to the millisecond, spans of time, print formats, labels of variables and of values, and the values declared missing. haven gives a labelled variable as its codes where import gives a category, and a week, a month, a quarter and a YMDHMS time as seconds since 1582",
                compared,
            );
        }
        met.push((name.as_str(), departures));
    }
    let larger = vec![CodesForACategory, SecondsSince1582];
    assert_eq!(
        met,
        vec![
            ("built_1251.sav", vec![CodesForACategory]),
            ("built_1251_name.sav", vec![Refused]),
            ("built_codes.sav", larger.clone()),
            ("built_codes_msf.sav", larger.clone()),
            ("built_cp1250.sav", vec![CodesForACategory]),
            ("built_notes.sav", vec![LabelsOnADate, BeyondADate]),
            ("built_one.sav", vec![]),
            ("built_plain.sav", larger.clone()),
            ("built_plain_msf.sav", larger.clone()),
            ("built_zlib.zsav", larger.clone()),
            ("built_zlib_msf.zsav", larger),
            // `haven` writes no measurement level, so no variable of its files is a category.
            ("haven_codes.sav", vec![]),
            ("haven_plain.sav", vec![]),
            ("haven_zlib.zsav", vec![]),
        ]
    );
}

/// The reader's own answer to "is this file yours": by its first bytes whatever its name, by
/// its name where the bytes say nothing, and never where the bytes say another kind.
#[test]
fn the_reader_knows_its_files_by_their_first_bytes_and_by_their_names() {
    use zeff_data::reader::Sniff;
    for name in [
        "built_codes.sav",
        "built_plain_msf.sav",
        "built_zlib.zsav",
        "built_zlib_msf.zsav",
        "built_cp1250.sav",
        "haven_codes.sav",
        "haven_zlib.zsav",
    ] {
        let file = file(name);
        for extension in [Some("sav"), Some("zsav"), Some("csv"), Some("dta"), None] {
            assert_eq!(SpssFile.sniff(extension, &file), Sniff::Yes, "{name}");
        }
    }
    let text: &[u8] = b"id,wage\n1,23.5\n";
    assert_eq!(SpssFile.sniff(Some("sav"), text), Sniff::Yes);
    assert_eq!(SpssFile.sniff(Some("zsav"), text), Sniff::Yes);
    assert_eq!(SpssFile.sniff(Some("sav"), b""), Sniff::Yes);
    assert_eq!(SpssFile.sniff(Some("csv"), text), Sniff::No);
    assert_eq!(SpssFile.sniff(None, text), Sniff::No);
    // Another kind by its first bytes, under the name of an SPSS file.
    let workbook: &[u8] = b"PK\x03\x04\x14\0\0\0\x08\0[Content_Types].xml\xAB\xCDxl/workbook.xml";
    assert_eq!(SpssFile.sniff(Some("sav"), workbook), Sniff::No);
    let stata = bytes("r/dta_files/haven_118.dta");
    assert_eq!(SpssFile.sniff(Some("sav"), &stata), Sniff::No);
}

#[test]
fn the_days_of_the_test_are_counted_as_the_calendar_counts_them() {
    for (days, wanted) in [
        (0, (1970, 1)),
        (-1, (1969, 12)),
        (18_262, (2020, 1)),
        (11_016, (2000, 2)),
        (11_017, (2000, 3)),
        (47_540, (2100, 2)),
        (47_541, (2100, 3)),
        (-141_428, (1582, 10)),
    ] {
        assert_eq!(year_and_month(days), wanted, "{days}");
    }
}

#[test]
fn the_text_is_read_in_the_encoding_named() {
    let text = |name: &str, encoding: Option<&str>, column: &str, row: usize| {
        held(&read(&file(name), encoding).table, column, row)
    };
    // A file that says UTF-8 is read so, and in another encoding where the call names one.
    assert_eq!(
        text("built_codes.sav", None, "name", 1),
        Held::Text("Bé".to_owned())
    );
    assert_eq!(
        text("built_codes.sav", Some("windows-1252"), "name", 1),
        Held::Text("BÃ©".to_owned())
    );
    // A file in Windows-1251, by its name and by the call, and read as another.
    assert_eq!(
        text("built_1251.sav", None, "name", 1),
        Held::Text("Борис Петрович".to_owned())
    );
    assert_eq!(
        text("built_1251.sav", Some("windows-1251"), "name", 1),
        text("built_1251.sav", None, "name", 1)
    );
    assert_eq!(
        text("built_1251.sav", Some("koi8-r"), "name", 0),
        Held::Text("юММЮ".to_owned())
    );
    // The name of a variable is in the encoding too.
    assert_eq!(
        read(&file("built_1251_name.sav"), None).table.names(),
        ["id", "имя", "kind"]
    );
    // The number of a code page alone.
    assert_eq!(
        text("built_cp1250.sav", None, "name", 1),
        Held::Text("žluťoučký kůň".to_owned())
    );
    assert_eq!(
        text("built_cp1250.sav", None, "kind", 0),
        Held::Level("město".to_owned())
    );
    // Bytes the encoding named does not have are refused, by the place they stand in.
    assert_eq!(
        try_read(&file("built_cp1250.sav"), Some("utf-8")).unwrap_err(),
        "the label of `name` in `data/file.sav` cannot be decoded as UTF-8"
    );
    assert_eq!(
        try_read(&file("built_1251.sav"), Some("utf-8")).unwrap_err(),
        "the label of `name` in `data/file.sav` cannot be decoded as UTF-8"
    );
    // The blanks at the end of a text are left off, as SPSS pads every text to its width.
    assert_eq!(
        text("built_codes.sav", None, "name", 0),
        Held::Text("Ann".to_owned())
    );
    assert_eq!(
        text("built_codes.sav", None, "name", 2),
        Held::Text(String::new())
    );
}

#[test]
fn the_names_are_made_as_the_call_asks_and_the_weight_follows() {
    let content = file("built_notes.sav");
    let kept = read(&content, None);
    assert_eq!(kept.table.names().last().unwrap(), "CaseWeight");
    let said = |read: &FileRead, part: &str| read.messages.iter().any(|m| m.message.contains(part));
    assert!(said(
        &kept,
        "the file names CaseWeight as the variable its cases are weighted by"
    ));
    assert!(said(&kept, "as in `weights: CaseWeight`"));
    let mut options = options(None);
    options.text.names = NameRule::Snake;
    let snake = SpssFile.read(&content, &options, &PLACE).unwrap();
    assert_eq!(snake.table.names().last().unwrap(), "case_weight");
    assert!(said(&snake, "the file names case_weight as the variable"));
    assert!(said(&snake, "as in `weights: case_weight`"));
    assert!(!said(&snake, "CaseWeight as the variable"));
    // So is every variable a note names.
    assert!(said(&kept, "Rank1 and Rank2 are nominal or ordinal"));
    assert!(said(&snake, "rank1 and rank2 are nominal or ordinal"));
    assert!(!said(&snake, "Rank1 and Rank2 are"));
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
    for name in [
        "built_1251.sav",
        "built_1251_name.sav",
        "built_cp1250.sav",
        "built_notes.sav",
        "built_codes_msf.sav",
        "built_zlib.zsav",
    ] {
        let whole = file(name);
        let rows = read(&whole, None).table.rows();
        // Cut short at every byte: refused, with the path in the message. The data of a
        // file packed by codes end with the codes that fill their last eight, which stand
        // for nothing, so a file cut inside them is read whole.
        let step = if whole.len() > 4_000 { 7 } else { 1 };
        for end in (0..whole.len()).step_by(step) {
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
                    assert!(whole.len() - end < 8, "{name} cut at {end}");
                    read_whole += 1;
                }
            }
        }
        // Any one byte changed: read or refused, under the file's encoding and under one
        // the call names.
        for at in (0..whole.len()).step_by(step) {
            for change in [0x00, 0xFF, whole[at] ^ 0x55] {
                let mut changed = whole.clone();
                changed[at] = change;
                let _ = try_read(&changed, None);
                let _ = try_read(&changed, Some("shift_jis"));
            }
        }
    }
    assert!(refused > 4_000, "{refused} cut files refused");
    assert!(read_whole < 16, "{read_whole} cut files read");
}

#[test]
fn every_message_of_an_spss_file_that_is_read() {
    let codes = file("built_codes.sav");
    let cp1250 = file("built_cp1250.sav");
    // The number of the code page is one of the eight numbers of the machine: 1250 becomes
    // the code page of DOS, which has no decoder, and the number that says EBCDIC.
    let page = |to: [u8; 4]| {
        let mut bytes = cp1250.clone();
        let at = bytes
            .windows(8)
            .position(|w| w == [0, 0, 0, 1, 0, 0, 4, 0xE2])
            .unwrap();
        bytes[at + 4..at + 8].copy_from_slice(&to);
        bytes
    };
    let not_utf8 = {
        let mut bytes = codes.clone();
        let at = bytes.windows(3).position(|w| w == "Bé".as_bytes()).unwrap();
        bytes[at + 2] = 0xFF;
        bytes
    };
    let twice = {
        let mut bytes = cp1250.clone();
        let at = bytes.windows(9).position(|w| w == b"KIND=kind").unwrap();
        bytes[at + 5..at + 9].copy_from_slice(b"name");
        bytes
    };
    let no_record = {
        let mut bytes = cp1250.clone();
        // The first record of the dictionary, after the header of 176 bytes.
        bytes[176..180].copy_from_slice(&[0, 0, 0, 5]);
        bytes
    };
    let owned: Vec<(&str, Vec<u8>)> = vec![
        ("data/built.sav", codes.clone()),
        ("data/built.zsav", file("built_zlib_msf.zsav")),
        ("data/notes.sav", file("built_notes.sav")),
        ("data/cyrillic.sav", file("built_1251_name.sav")),
        ("data/czech.sav", cp1250.clone()),
        ("data/one.sav", file("built_one.sav")),
        ("data/haven.sav", file("haven_codes.sav")),
        ("data/spss.bin", codes.clone()),
        ("data/spss.csv", codes.clone()),
        ("data/dos.sav", page([0, 0, 1, 0xB5])),
        ("data/ebcdic.sav", page([0, 0, 0, 1])),
        ("data/cut.sav", codes[..100].to_vec()),
        ("data/cut_data.sav", cp1250[..cp1250.len() - 20].to_vec()),
        ("data/no_record.sav", no_record),
        ("data/not_utf8.sav", not_utf8),
        ("data/twice.sav", twice),
        ("data/text.sav", b"id,wage\n1,2.5\n".to_vec()),
        ("data/nothing.sav", Vec::new()),
    ];
    let files: Vec<(&str, &[u8])> = owned
        .iter()
        .map(|(path, content)| (*path, content.as_slice()))
        .collect();
    let scripts = [
        "import(\"data/built.sav\").describe().print()\n",
        "import(\"data/built.sav\").select([id, sex, agree, income, town, day, when, span, month, quarter, week]).print()\n",
        "import(\"data/built.zsav\").select([id, x, code]).print()\n",
        "import(\"data/notes.sav\").print()\n",
        "import(\"data/notes.sav\", names: snake).select([case_weight]).print()\n",
        "import(\"data/one.sav\").print()\n",
        "import(\"data/cyrillic.sav\").print()\n",
        "import(\"data/czech.sav\").print()\n",
        "import(\"data/czech.sav\", encoding: \"windows-1250\").print()\n",
        "import(\"data/haven.sav\").describe().print()\n",
        "import(\"data/spss.bin\").select([id]).head(2).print()\n",
        "import(\"data/spss.bin\", format: \"spss\").select([id]).head(2).print()\n",
        "import(\"data/built.sav\", format: \"sav\").select([id]).head(2).print()\n",
        "import(\"data/spss.csv\")\n",
        "import(\"data/dos.sav\")\n",
        "import(\"data/dos.sav\", encoding: \"ibm866\").select([id]).print()\n",
        "import(\"data/ebcdic.sav\")\n",
        "import(\"data/cut.sav\")\n",
        "import(\"data/cut_data.sav\")\n",
        "import(\"data/no_record.sav\")\n",
        "import(\"data/not_utf8.sav\")\n",
        "import(\"data/czech.sav\", encoding: \"utf-8\")\n",
        "import(\"data/cyrillic.sav\", encoding: \"shift_jis\")\n",
        "import(\"data/twice.sav\")\n",
        "import(\"data/text.sav\")\n",
        "import(\"data/nothing.sav\")\n",
        "import(\"data/built.sav\", sheet: 1)\n",
        "import(\"data/built.sav\", na_values: [\"x\"])\n",
        "import(\"data/built.sav\", types: {id: Float})\n",
        "import(\"data/built.sav\", columns: [id])\n",
    ];
    let mut out = String::new();
    for script in scripts {
        let outcome = run_with(&files, script);
        out.push_str(&format!(
            "{script}---\n{}{}\n",
            outcome.output.stdout, outcome.output.stderr
        ));
    }
    insta::assert_snapshot!("every_message_of_an_spss_file_that_is_read", out);
}
