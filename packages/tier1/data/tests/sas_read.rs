//! SAS files read by `import` (release 0.12.0, step 9c; Language Reference, sections 4.3 and
//! 6.1; testing handbook, section 1.1, "Storage round trips").
//!
//! The readers of the kernel are held, in `sas_files.rs` and `xpt_files.rs`, to files laid
//! out byte by byte and to what R's `haven` reads from them. Here every one of those files is
//! read through `import`'s reader, which must hand back the table the kernel reads with the
//! one note of the import; then come what the reader adds: the files it knows for its own,
//! the encoding of the text, the rule for the names, the limit on what packed rows unpack
//! to, every message, and files that are not whole, which are refused or read and never stop
//! the engine. No SAS wrote or read any file here but `iris.sas7bdat`.

mod spss_common;

use spss_common::{Held, bytes, held, json, options, strings};
use zeff_columns::{sas_read, xpt_read};
use zeff_data::csv::NameRule;
use zeff_data::reader::{FileRead, Place, ReadOptions, Reader, Sniff};
use zeff_data::sas_read::SasFile;
use zeff_diagnostics::{Diagnostic, Span};
use zeff_testkit::run_with;

const PLACE: Place<'static> = Place {
    path: "data/file.sas7bdat",
    span: Span { start: 0, end: 0 },
    file: "main.zeff",
};

fn data(name: &str) -> Vec<u8> {
    bytes(&format!("sas/{name}"))
}

fn transport(name: &str) -> Vec<u8> {
    bytes(&format!("xpt/{name}"))
}

fn try_read(content: &[u8], options: &ReadOptions) -> Result<FileRead, Box<Diagnostic>> {
    SasFile.read(content, options, &PLACE)
}

fn read(content: &[u8], encoding: Option<&str>) -> FileRead {
    try_read(content, &options(encoding)).unwrap_or_else(|e| panic!("{}", e.message))
}

fn said(read: &FileRead, part: &str) -> bool {
    read.messages.iter().any(|m| m.message.contains(part))
}

/// The table the kernel reads from a data file, with the decoder of the encoding the file
/// names where the kernel asks for one.
fn by_the_kernel(content: &[u8]) -> zeff_columns::Table {
    let read = match sas_read::encoding(content).unwrap() {
        Some(label) => {
            let encoding = encoding_rs::Encoding::for_label(label.as_bytes()).unwrap();
            let decode = move |bytes: &[u8]| {
                encoding
                    .decode_without_bom_handling_and_without_replacement(bytes)
                    .map(std::borrow::Cow::into_owned)
            };
            sas_read::read(content, Some(&decode))
        }
        None => sas_read::read(content, None),
    };
    read.unwrap().table
}

#[test]
fn every_file_is_read_as_the_kernel_reads_it_with_its_note() {
    let mut files = 0usize;
    let built = json("sas/built.json");
    let mut names: Vec<String> = built["files"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    names.push("iris.sas7bdat".to_owned());
    for name in &names {
        let content = data(name);
        let read = read(&content, None);
        let kernel = by_the_kernel(&content);
        assert_eq!(format!("{:?}", read.table), format!("{kernel:?}"), "{name}");
        assert!(
            read.note.starts_with(&format!(
                "data/file.sas7bdat read as SAS: {} × {}. The file carries ",
                rows(kernel.rows()),
                variables(kernel.n_cols())
            )),
            "{name}: {}",
            read.note
        );
        // The columns without the data are those of the table.
        let schema = SasFile.schema(&content, &options(None), &PLACE).unwrap();
        let columns: Vec<_> = kernel
            .columns()
            .map(|(name, column)| (name.to_owned(), column.ty()))
            .collect();
        assert_eq!(schema.columns, columns, "{name}");
        files += 1;
    }
    let built = json("xpt/built.json");
    let mut names: Vec<String> = built["files"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    names.extend(["haven_5.xpt".to_owned(), "haven_8.xpt".to_owned()]);
    for name in &names {
        let content = transport(name);
        let read = read(&content, None);
        let kernel = xpt_read::read(&content, None, None).unwrap().table;
        assert_eq!(format!("{:?}", read.table), format!("{kernel:?}"), "{name}");
        assert!(
            read.note.starts_with(&format!(
                "data/file.sas7bdat read as SAS: {} × {}. The file carries ",
                rows(kernel.rows()),
                variables(kernel.n_cols())
            )),
            "{name}: {}",
            read.note
        );
        let schema = SasFile.schema(&content, &options(None), &PLACE).unwrap();
        let columns: Vec<_> = kernel
            .columns()
            .map(|(name, column)| (name.to_owned(), column.ty()))
            .collect();
        assert_eq!(schema.columns, columns, "{name}");
        files += 1;
    }
    assert_eq!(files, 18 + 12);
}

fn rows(n: usize) -> String {
    if n == 1 {
        "1 row".to_owned()
    } else {
        format!("{n} rows")
    }
}

fn variables(n: usize) -> String {
    if n == 1 {
        "1 variable".to_owned()
    } else {
        format!("{n} variables")
    }
}

#[test]
fn the_reader_knows_its_files_by_their_first_bytes_and_by_their_names() {
    for content in [
        data("built.sas7bdat"),
        data("built_big64.sas7bdat"),
        data("built_rdc.sas7bdat"),
        data("iris.sas7bdat"),
        transport("built.xpt"),
        transport("built_8.xpt"),
        transport("haven_5.xpt"),
        transport("haven_8.xpt"),
    ] {
        for extension in [
            Some("sas7bdat"),
            Some("xpt"),
            Some("csv"),
            Some("sav"),
            None,
        ] {
            assert_eq!(SasFile.sniff(extension, &content), Sniff::Yes);
        }
    }
    let text: &[u8] = b"id,wage\n1,23.5\n";
    assert_eq!(SasFile.sniff(Some("sas7bdat"), text), Sniff::Yes);
    assert_eq!(SasFile.sniff(Some("xpt"), text), Sniff::Yes);
    assert_eq!(SasFile.sniff(Some("xpt"), b""), Sniff::Yes);
    assert_eq!(SasFile.sniff(Some("csv"), text), Sniff::No);
    assert_eq!(SasFile.sniff(Some("sav"), text), Sniff::No);
    assert_eq!(SasFile.sniff(None, text), Sniff::No);
    // Another kind by its first bytes, under the name of a SAS file.
    let workbook: &[u8] = b"PK\x03\x04\x14\0\0\0\x08\0[Content_Types].xml\xAB\xCDxl/workbook.xml";
    assert_eq!(SasFile.sniff(Some("sas7bdat"), workbook), Sniff::No);
    let spss = bytes("sav/built_codes.sav");
    assert_eq!(SasFile.sniff(Some("xpt"), &spss), Sniff::No);
    // The reader's own option, the catalogue of formats (step 9d), and two of the
    // cleaning options.
    let own: Vec<(&str, &str)> = SasFile
        .options()
        .iter()
        .map(|option| (option.name, option.ty))
        .collect();
    assert_eq!(own, [("catalog", "Str"), ("table", "Str")]);
    assert_eq!(SasFile.cleaning(), ["encoding", "names"]);
    assert_eq!(SasFile.format().name, "sas7bdat");
}

#[test]
fn the_text_is_read_in_the_encoding_named() {
    // A data file names its encoding, and is read in it with a note that says so where the
    // kernel does not read that encoding by itself.
    let cyrillic = data("built_1251.sas7bdat");
    let read_so = read(&cyrillic, None);
    assert_eq!(read_so.table.names(), ["ID", "Рост", "Год", "NAME"]);
    assert!(said(
        &read_so,
        "the file says its text is in the encoding windows-1251, and it is read so"
    ));
    assert!(read_so.note.ends_with("Its data are labelled \"Таблица\""));
    // The three encodings the kernel reads by itself: no note.
    for name in [
        "built.sas7bdat",
        "built_utf8.sas7bdat",
        "built_latin1.sas7bdat",
    ] {
        let read = read(&data(name), None);
        assert!(!said(&read, "the file says its text"), "{name}");
    }
    assert_eq!(
        read(&data("built_utf8.sas7bdat"), None).table.names(),
        ["ID", "Größe", "年", "NAME"]
    );
    // `encoding:` is put before what the file names, with no note of the file's own.
    let other = read(&cyrillic, Some("koi8-r"));
    assert_ne!(other.table.names()[1], "Рост");
    assert!(!said(&other, "the file says its text"));
    let same = read(&cyrillic, Some("windows-1251"));
    assert_eq!(format!("{:?}", same.table), format!("{:?}", read_so.table));
    // Bytes the encoding does not have are refused, with the place and the encoding.
    let refused = try_read(&cyrillic, &options(Some("utf-8"))).unwrap_err();
    assert_eq!(refused.code, "Z0608");
    assert_eq!(
        refused.message,
        "the name of variable 2 in `data/file.sas7bdat` cannot be decoded as UTF-8"
    );
    // An encoding with no decoder is refused by its name, and read once another is named.
    let mut dos = cyrillic.clone();
    dos[70] = 41;
    let refused = try_read(&dos, &options(None)).unwrap_err();
    assert_eq!(refused.code, "Z0608");
    assert_eq!(
        refused.message,
        "`data/file.sas7bdat` says its text is in the encoding cp437, which `import` cannot decode"
    );
    assert_eq!(read(&dos, Some("ibm866")).table.rows(), 6);
    // The code page of DOS that has a decoder is read by the name the file gives.
    dos[70] = 49;
    assert!(said(
        &read(&dos, None),
        "the file says its text is in the encoding cp866, and it is read so"
    ));
    // A file that names an encoding of two bytes a character and holds text that is not of
    // it: every byte is a character of an encoding of one byte, so only such a file is
    // refused for its text. The refusal names the encoding the file names.
    let mut not_big5 = cyrillic.clone();
    not_big5[70] = 123;
    let refused = try_read(&not_big5, &options(None)).unwrap_err();
    assert_eq!(refused.code, "Z0608");
    assert!(
        refused
            .message
            .ends_with(" in `data/file.sas7bdat` cannot be decoded as big5"),
        "{}",
        refused.message
    );
    // A file that names UTF-8 and holds bytes that are not.
    let mut not_utf8 = data("built_utf8.sas7bdat");
    let at = not_utf8
        .windows(7)
        .position(|w| w == "Größe".as_bytes())
        .unwrap();
    not_utf8[at + 3] = 0xFF;
    let refused = try_read(&not_utf8, &options(None)).unwrap_err();
    assert_eq!(
        (&*refused.code, refused.message.as_str()),
        (
            "Z0608",
            "the name of variable 2 in `data/file.sas7bdat` cannot be decoded as UTF-8"
        )
    );
    let mut unknown = cyrillic.clone();
    unknown[70] = 250;
    let refused = try_read(&unknown, &options(None)).unwrap_err();
    assert_eq!(refused.code, "Z0608");
    assert_eq!(
        refused.message,
        "`data/file.sas7bdat` gives the encoding of its text by a number `import` does not know, 250"
    );
    assert_eq!(read(&unknown, Some("windows-1251")).table.rows(), 6);

    // A transport file names no encoding: UTF-8 where its text is UTF-8, and Windows-1252
    // otherwise, with a note.
    let latin = read(&transport("built.xpt"), None);
    assert!(said(
        &latin,
        "a SAS transport file names no encoding. The text of this one is not UTF-8, and is read as Windows-1252"
    ));
    let utf8 = read(&transport("built_8.xpt"), None);
    assert!(!said(&utf8, "names no encoding"));
    // Every byte is a character of Windows-1252 as the web reads it, the five it leaves
    // unnamed among them, so a transport file without `encoding:` is never refused for its
    // text.
    let mut odd = transport("built.xpt");
    let at = odd.windows(4).position(|w| w == b"caf\xE9").unwrap();
    for byte in [0x81, 0x8D, 0x8F, 0x90, 0x9D, 0x80, 0xFF] {
        odd[at + 3] = byte;
        let read = read(&odd, None);
        assert!(said(&read, "is read as Windows-1252"), "{byte:#x}");
    }
    // Under `encoding:` it is read in that one, with no note.
    let named = read(&transport("built.xpt"), Some("windows-1250"));
    assert!(!said(&named, "names no encoding"));
    assert_eq!(named.table.rows(), latin.table.rows());
    let refused = try_read(&transport("built.xpt"), &options(Some("utf-8"))).unwrap_err();
    assert_eq!(refused.code, "Z0608");
    assert!(
        refused
            .message
            .ends_with(" in `data/file.sas7bdat` cannot be decoded as UTF-8"),
        "{}",
        refused.message
    );
}

#[test]
fn the_names_are_made_as_the_call_asks() {
    for content in [data("built_notes.sas7bdat"), transport("built_notes.xpt")] {
        let kept = read(&content, None);
        let mut options = options(None);
        options.text.names = NameRule::Snake;
        let snake = try_read(&content, &options).unwrap();
        let lower: Vec<String> = kept
            .table
            .names()
            .iter()
            .map(|n| n.to_lowercase())
            .collect();
        assert_eq!(snake.table.names(), lower);
        assert_ne!(snake.table.names(), kept.table.names());
        // So is every variable a note names.
        assert!(said(&kept, " of MISS "));
        assert!(said(&snake, " of miss "));
        assert!(said(&kept, " of DAY, STAMP, SPAN and MONTH are beyond"));
        assert!(said(&snake, " of day, stamp, span and month are beyond"));
        assert!(said(
            &kept,
            " of DAY and MONTH hold more than the format shows"
        ));
        assert!(said(
            &snake,
            " of day and month hold more than the format shows"
        ));
        assert!(
            !snake
                .messages
                .iter()
                .any(|m| !m.message.contains("renamed") && m.message.contains("MONTH"))
        );
        // The columns without the data are named alike.
        let schema = SasFile.schema(&content, &options, &PLACE).unwrap();
        let names: Vec<&str> = schema.columns.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, snake.table.names());
        // The values are those of the file under either rule.
        for (kept, snake) in kept.table.columns().zip(snake.table.columns()) {
            assert_eq!(format!("{:?}", kept.1), format!("{:?}", snake.1));
        }
    }
}

#[test]
fn a_file_of_several_tables_gives_its_first_and_names_them_all() {
    let three = read(&transport("built_three.xpt"), None);
    assert_eq!(three.table.rows(), 12);
    assert!(said(
        &three,
        "the file holds 3 tables: FIRST, EMPTY and THIRD. The first, FIRST, is read. `table:` names another"
    ));
    assert!(
        three
            .note
            .ends_with("Its data are labelled \"The first of three\"")
    );
    let one = read(&transport("built.xpt"), None);
    assert!(!said(&one, "the file holds"));
    // A table of one row, which a file of version 5 cut at the end of its first row is.
    let notes = transport("built_notes.xpt");
    let first_row = (0..notes.len())
        .find(|&end| {
            try_read(&notes[..end], &options(None)).is_ok_and(|read| read.table.rows() == 1)
        })
        .unwrap();
    let one_row = read(&notes[..first_row], None);
    assert!(
        one_row
            .note
            .starts_with("data/file.sas7bdat read as SAS: 1 row × 7 variables. The file carries "),
        "{}",
        one_row.note
    );
}

/// The options of a call that names a table, with the place of `table:` in the call.
const AT_TABLE: Span = Span { start: 31, end: 38 };

fn naming(table: &str) -> ReadOptions {
    let mut options = options(None);
    options.sas.table = Some(table.to_owned());
    options.sas.table_span = Some(AT_TABLE);
    options
}

fn table_named(content: &[u8], table: &str) -> FileRead {
    try_read(content, &naming(table)).unwrap_or_else(|e| panic!("{table}: {}", e.message))
}

/// A name in small letters, in capitals, and with the case of each letter turned about.
fn cases_of(name: &str) -> [String; 3] {
    let mixed = name
        .chars()
        .enumerate()
        .map(|(at, c)| {
            if at % 2 == 0 {
                c.to_ascii_lowercase()
            } else {
                c.to_ascii_uppercase()
            }
        })
        .collect();
    [name.to_lowercase(), name.to_uppercase(), mixed]
}

#[test]
fn each_table_of_a_file_is_read_by_its_name_as_r_reads_it() {
    // `foreign::read.xport` gives every table of a file by its name
    // (`tests/reference/r/xpt_read.R`, which writes `r/xpt_tables.json`). Each is read here
    // with `table:`, whatever the case of the letters of the name, and held to R's: the
    // names of its variables, its rows and every value.
    let reference = json("r/xpt_tables.json");
    let shipped = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../datasets/data/sleep.xpt"
    ))
    .unwrap();
    let mut tables = 0usize;
    let mut comparisons = 0usize;
    for (file, content) in [
        ("built_three.xpt", transport("built_three.xpt")),
        ("sleep.xpt", shipped),
    ] {
        let described = &reference["files"][file];
        let names = strings(&described["tables"]);
        for name in &names {
            let by_r = &described["read"][name];
            let mut agreed = 0usize;
            for written in cases_of(name) {
                let read = table_named(&content, &written);
                let table = &read.table;
                assert_eq!(table.names(), strings(&by_r["names"]), "{file} {written}");
                assert_eq!(
                    table.rows() as u64,
                    by_r["rows"].as_u64().unwrap(),
                    "{file} {written}"
                );
                agreed += 2;
                for column in table.names() {
                    let values = by_r["variables"][column]["values"].as_array().unwrap();
                    assert_eq!(values.len(), table.rows(), "{file} {written} {column}");
                    for (row, value) in values.iter().enumerate() {
                        let wanted = match value.as_str() {
                            None => Held::Missing,
                            Some(text) if by_r["variables"][column]["class"] == "character" => {
                                Held::Text(text.to_owned())
                            }
                            Some(number) => Held::Number(number.parse::<f64>().unwrap().to_bits()),
                        };
                        assert_eq!(
                            held(table, column, row),
                            wanted,
                            "{file} {written} {column} row {row}"
                        );
                        agreed += 1;
                    }
                }
                // The note names every table and the one read, as the file writes it.
                assert!(
                    said(&read, &format!("{name} is read, as `table:` names it")),
                    "{file} {written}: {:?}",
                    read.messages
                );
                // The columns without the data are those of the table named.
                let schema = SasFile.schema(&content, &naming(&written), &PLACE).unwrap();
                let columns: Vec<_> = table
                    .columns()
                    .map(|(name, column)| (name.to_owned(), column.ty()))
                    .collect();
                assert_eq!(schema.columns, columns, "{file} {written}");
            }
            zeff_validation::check("import", "r/xpt_tables.json", &format!("{file} {name}")).agreed(
                "one table of a SAS transport file of several, read by its name with `table:` in three spellings of the name, as R's foreign::read.xport gives the table of that name: the names of its variables, its rows and every value, a number bit for bit",
                agreed,
            );
            comparisons += agreed;
            tables += 1;
        }
        // With no table named, the first is read.
        let first = read(&content, None);
        assert_eq!(
            format!("{:?}", first.table),
            format!("{:?}", table_named(&content, &names[0]).table),
            "{file}"
        );
    }
    assert_eq!(tables, 5);
    // Three spellings of each name: two facts of a table, and every value.
    assert_eq!(
        comparisons,
        3 * ((2 + 12 * 4) + 2 + (2 + 3) + (2 + 20 * 3) + (2 + 2 * 2))
    );
}

#[test]
fn a_table_of_a_file_built_here_is_the_table_of_its_own_file() {
    // Three files of one table each, set one after another under the first one's heading:
    // a file of three tables. Each read by its name is the table its own file gives.
    let parts = ["built.xpt", "built_notes.xpt", "built_blank.xpt"];
    let mut joined = transport(parts[0]);
    for part in &parts[1..] {
        // The heading of a library is three records of 80 characters.
        joined.extend_from_slice(&transport(part)[240..]);
    }
    for (part, name) in parts.iter().zip(["BUILT", "NOTES", "BLANK"]) {
        let alone = read(&transport(part), None);
        for written in cases_of(name) {
            let read = table_named(&joined, &written);
            assert_eq!(
                format!("{:?}", read.table),
                format!("{:?}", alone.table),
                "{written}"
            );
            assert!(
                said(
                    &read,
                    &format!(
                        "the file holds 3 tables: BUILT, NOTES and BLANK. {name} is read, as `table:` names it"
                    )
                ),
                "{written}: {:?}",
                read.messages
            );
        }
    }
    assert_eq!(
        format!("{:?}", read(&joined, None).table),
        format!("{:?}", read(&transport("built.xpt"), None).table)
    );
    // The one table of a file, named: read, and no note of several.
    let one = table_named(&transport("built_notes.xpt"), "notes");
    assert_eq!(one.table.rows(), 6);
    assert!(!said(&one, "the file holds"));
}

#[test]
fn a_table_the_file_does_not_hold_is_refused_with_those_it_holds() {
    let three = transport("built_three.xpt");
    let refused = |content: &[u8], table: &str| {
        try_read(content, &naming(table)).expect_err("a table the file does not hold")
    };
    // A name near one of the file's.
    let near = refused(&three, "thirds");
    assert_eq!(near.code, "Z0101");
    assert_eq!(near.message, "no table `thirds` in `data/file.sas7bdat`");
    assert_eq!(near.labels.len(), 1);
    assert_eq!(near.labels[0].span, AT_TABLE);
    assert_eq!(
        near.labels[0].text,
        "named in `table:`, but not in the file"
    );
    assert_eq!(
        near.help,
        [
            "did you mean `THIRD`?",
            "the tables of the file are: FIRST, EMPTY and THIRD"
        ]
    );
    // A name near none.
    let far = refused(&three, "ADVERSE");
    assert_eq!(far.code, "Z0101");
    assert_eq!(
        far.help,
        ["the tables of the file are: FIRST, EMPTY and THIRD"]
    );
    // A part of a name and two names together are not names.
    for part in ["FIRS", "FIRST EMPTY", "FIRSTEMPTY", "IRST"] {
        assert_eq!(refused(&three, part).code, "Z0101", "{part:?}");
    }
    // A name of no letters is no table's, and is refused as a value the option cannot take.
    let empty = refused(&three, "");
    assert_eq!(empty.code, "Z0401");
    assert_eq!(empty.message, "`table:` is given a name of no letters");
    assert_eq!(empty.labels[0].span, AT_TABLE);
    assert_eq!(
        empty.help,
        ["the tables of the file are: FIRST, EMPTY and THIRD"]
    );
    // A file of one table.
    let one = refused(&transport("built.xpt"), "ADVERSE");
    assert_eq!(one.message, "no table `ADVERSE` in `data/file.sas7bdat`");
    assert_eq!(one.help, ["the file holds one table, BUILT"]);
    // The schema refuses as the reading does.
    let schema = SasFile
        .schema(&three, &naming("ADVERSE"), &PLACE)
        .expect_err("a table the file does not hold");
    assert_eq!((schema.code, &schema.message), (far.code, &far.message));
    // A data file holds one table, and has none to name: the option does not apply.
    for content in [data("built.sas7bdat"), data("iris.sas7bdat")] {
        let not_taken = refused(&content, "BUILT");
        assert_eq!(not_taken.code, "Z0401");
        assert_eq!(
            not_taken.message,
            "`table:` does not apply to `data/file.sas7bdat`, a SAS data file"
        );
        assert_eq!(not_taken.labels[0].span, AT_TABLE);
        assert_eq!(
            SasFile
                .schema(&content, &naming("BUILT"), &PLACE)
                .expect_err("no table to name")
                .code,
            "Z0401"
        );
    }
}

#[test]
fn packed_rows_are_held_to_what_the_run_may_unpack() {
    // 400 rows of 4,008 bytes, 1,603,200 bytes in all, in a file of 17,408 bytes.
    let packed = data("built_packed.sas7bdat");
    assert_eq!(packed.len(), 17_408);
    assert_eq!(sas_read::row_bytes(&packed).unwrap(), 1_603_200);
    let with = |limit: Option<u64>| {
        let mut options = options(None);
        options.unpack_limit = limit;
        try_read(&packed, &options)
    };
    // No budget: the most `import` unpacks is far above.
    assert_eq!(with(None).unwrap().table.rows(), 400);
    // A fifth of the budget at the size of the rows and one byte under it.
    assert_eq!(with(Some(1_603_200)).unwrap().table.rows(), 400);
    let refused = with(Some(1_603_199)).unwrap_err();
    assert_eq!(refused.code, "Z0704");
    assert_eq!(
        refused.message,
        "the rows of `data/file.sas7bdat` unpack to more than 1.6 MB, a fifth of this run's memory budget of 8.0 MB"
    );
    // The columns without the data are held to the same.
    let mut options = options(None);
    options.unpack_limit = Some(1_000);
    assert_eq!(
        SasFile.schema(&packed, &options, &PLACE).unwrap_err().code,
        "Z0704"
    );
    // Rows that are not packed take no more than the file does, and are never refused so;
    // nor is a transport file, whose rows are not packed.
    for content in [data("built.sas7bdat"), transport("built.xpt")] {
        assert!(try_read(&content, &options).is_ok());
    }
    // So are packed rows that unpack to no more than the file holds.
    let wide = data("built_wide_rle.sas7bdat");
    assert!(sas_read::row_bytes(&wide).unwrap() < wide.len() as u64);
    assert!(try_read(&wide, &options).is_ok());
    // With no budget the most `import` unpacks is the limit: a file that says it holds more
    // rows than that is refused before a row is read.
    let mut many = packed.clone();
    let rows = 400u32.to_le_bytes();
    let found: Vec<usize> = (0..many.len() - 4)
        .filter(|&at| many[at..at + 4] == rows)
        .collect();
    let refusals: Vec<(String, String)> = found
        .iter()
        .filter_map(|&at| {
            let mut changed = many.clone();
            changed[at..at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
            try_read(&changed, &spss_common::options(None)).err()
        })
        .map(|e| (e.code.to_string(), e.message.clone()))
        .collect();
    assert!(
        refusals.contains(&(
            "Z0612".to_owned(),
            "the rows of `data/file.sas7bdat` unpack to more than 4.3 GB, the most `import` unpacks"
                .to_owned()
        )),
        "{refusals:?}"
    );
    many.clear();
}

#[test]
fn a_file_that_is_not_whole_is_refused_and_never_stops_the_engine() {
    let mut refused = 0usize;
    let mut read_whole = 0usize;
    for content in [
        data("built_1251.sas7bdat"),
        data("built_notes.sas7bdat"),
        data("built_rle.sas7bdat"),
        data("built_rdc.sas7bdat"),
        transport("built_notes.xpt"),
        transport("built_three.xpt"),
        transport("built_blank_8.xpt"),
    ] {
        // Cut short at every byte: refused, with the path in the message; or read, as a
        // transport file of version 5 is where it ends at the end of a record, since it
        // does not say how many rows it holds.
        let step = if content.len() > 4_000 { 7 } else { 1 };
        let whole = read(&content, None).table;
        for end in (0..content.len()).step_by(step) {
            match try_read(&content[..end], &options(None)) {
                Err(message) => {
                    assert!(
                        message.message.contains("`data/file.sas7bdat`"),
                        "cut at {end}: {}",
                        message.message
                    );
                    assert!(
                        ["Z0612", "Z0608", "Z0605"].contains(&&*message.code),
                        "cut at {end}: {}",
                        message.code
                    );
                    refused += 1;
                }
                Ok(read) => {
                    assert!(xpt_read::begins(&content), "cut at {end}");
                    assert!(read.table.rows() <= whole.rows(), "cut at {end}");
                    assert_eq!(read.table.names(), whole.names(), "cut at {end}");
                    read_whole += 1;
                }
            }
        }
        // Any one byte changed: read or refused, under the file's encoding and under one
        // the call names, with a limit on what is unpacked.
        for at in (0..content.len()).step_by(step) {
            for change in [0x00, 0xFF, content[at] ^ 0x55] {
                let mut changed = content.clone();
                changed[at] = change;
                let mut limited = options(None);
                limited.unpack_limit = Some(1 << 24);
                let _ = try_read(&changed, &limited);
                let _ = try_read(&changed, &options(Some("shift_jis")));
                let _ = SasFile.schema(&changed, &limited, &PLACE);
            }
        }
    }
    // No cut data file is read; a transport file cut in a later table, or at the end of a
    // row of a table that does not count its rows, gives the rows it holds whole.
    assert!(refused > 4_000, "{refused} cut files refused");
    assert!(read_whole < 1_000, "{read_whole} cut files read");
}

#[test]
fn every_message_of_a_sas_file_that_is_read() {
    let built = data("built.sas7bdat");
    let cyrillic = data("built_1251.sas7bdat");
    let code = |to: u8| {
        let mut bytes = cyrillic.clone();
        bytes[70] = to;
        bytes
    };
    let not_utf8 = {
        let mut bytes = data("built_utf8.sas7bdat");
        let at = bytes
            .windows(7)
            .position(|w| w == "Größe".as_bytes())
            .unwrap();
        bytes[at + 3] = 0xFF;
        bytes
    };
    let twice = {
        let mut bytes = built.clone();
        let found: Vec<usize> = (0..bytes.len() - 4)
            .filter(|&at| &bytes[at..at + 4] == b"SEEN")
            .collect();
        assert_eq!(found.len(), 1);
        bytes[found[0]..found[0] + 4].copy_from_slice(b"BORN");
        bytes
    };
    let first = transport("built.xpt");
    let owned: Vec<(&str, Vec<u8>)> = vec![
        ("data/built.sas7bdat", built.clone()),
        ("data/packed.sas7bdat", data("built_rdc.sas7bdat")),
        ("data/notes.sas7bdat", data("built_notes.sas7bdat")),
        ("data/cyrillic.sas7bdat", cyrillic.clone()),
        ("data/greek.sas7bdat", data("built_utf8.sas7bdat")),
        ("data/none.sas7bdat", data("built_none.sas7bdat")),
        ("data/iris.sas7bdat", data("iris.sas7bdat")),
        ("data/built.xpt", first.clone()),
        ("data/long.xpt", transport("built_8.xpt")),
        ("data/notes.xpt", transport("built_notes.xpt")),
        ("data/three.xpt", transport("built_three.xpt")),
        ("data/haven.xpt", transport("haven_8.xpt")),
        ("data/sas.bin", built.clone()),
        ("data/sas.csv", built.clone()),
        ("data/transport.bin", first.clone()),
        ("data/dos.sas7bdat", code(41)),
        ("data/dos_866.sas7bdat", code(49)),
        ("data/unknown.sas7bdat", code(250)),
        ("data/cut.sas7bdat", built[..500].to_vec()),
        (
            "data/cut_pages.sas7bdat",
            built[..built.len() - 100].to_vec(),
        ),
        ("data/cut.xpt", first[..200].to_vec()),
        ("data/cut_rows.xpt", first[..first.len() - 100].to_vec()),
        ("data/no_table.xpt", first[..240].to_vec()),
        ("data/not_utf8.sas7bdat", not_utf8),
        ("data/twice.sas7bdat", twice),
        ("data/text.sas7bdat", b"id,wage\n1,2.5\n".to_vec()),
        ("data/text.xpt", b"id,wage\n1,2.5\n".to_vec()),
        ("data/nothing.sas7bdat", Vec::new()),
        ("data/book.ods", bytes("r/workbooks/book.ods")),
    ];
    let files: Vec<(&str, &[u8])> = owned
        .iter()
        .map(|(path, content)| (*path, content.as_slice()))
        .collect();
    let scripts = [
        "import(\"data/built.sas7bdat\").describe().print()\n",
        "import(\"data/built.sas7bdat\").select([ID, X, BORN, MONTH, QUARTER, STAMP, SPAN, CLOCK, NAME, MISS]).print()\n",
        "import(\"data/packed.sas7bdat\").select([ID, X, NAME]).head(3).print()\n",
        "import(\"data/notes.sas7bdat\").print()\n",
        "import(\"data/notes.sas7bdat\", names: snake).select([miss]).print()\n",
        "import(\"data/cyrillic.sas7bdat\").print()\n",
        "import(\"data/cyrillic.sas7bdat\", encoding: \"windows-1251\").print()\n",
        "import(\"data/greek.sas7bdat\").print()\n",
        "import(\"data/none.sas7bdat\").select([ID, X]).print()\n",
        "import(\"data/iris.sas7bdat\").head(3).print()\n",
        "import(\"data/built.xpt\").describe().print()\n",
        "import(\"data/built.xpt\", encoding: \"windows-1252\").select([N, X, DAY, MONTH, WHEN, SPAN, S]).print()\n",
        "import(\"data/long.xpt\").select([A_WHOLE_NUMBER_WITH_A_LONG_NAME, day_in_small_letters]).head(3).print()\n",
        "import(\"data/notes.xpt\").print()\n",
        "import(\"data/three.xpt\").head(3).print()\n",
        "import(\"data/three.xpt\", table: \"THIRD\").print()\n",
        "import(\"data/three.xpt\", table: \" third \").print()\n",
        "import(\"data/three.xpt\", table: \"EMPTY\").print()\n",
        "import(\"zeff:sleep.xpt\", table: \"drugs\").print()\n",
        "import(\"zeff:sleep.xpt\").head(2).print()\n",
        "import(\"data/notes.xpt\", table: \"NOTES\").select([MISS]).head(1).print()\n",
        "import(\"data/three.xpt\", table: \"THIRDS\")\n",
        "import(\"data/three.xpt\", table: \"ADVERSE\")\n",
        "import(\"data/built.xpt\", table: \"ADVERSE\")\n",
        "import(\"data/three.xpt\", table: \"\")\n",
        "import(\"data/three.xpt\", table: 2)\n",
        "import(\"data/built.sas7bdat\", table: \"BUILT\")\n",
        // A table named by an expression is refused by the run, at the expression.
        "import(\"data/three.xpt\", table: upper(\"adverse\"))\n",
        "import(\"data/three.xpt\", table: lower(\"THIRD\")).print()\n",
        "import(\"data/built.sas7bdat\", table: upper(\"built\"))\n",
        "import(\"zeff:sleep.csv\", table: \"SLEEP\")\n",
        "import(\"zeff:firms.xlsx\", table: \"firms\")\n",
        "import(\"zeff:sleep.dta\", table: \"sleep\")\n",
        "import(\"data/book.ods\", table: \"sleep\")\n",
        "import(\"data/haven.xpt\").describe().print()\n",
        "import(\"data/sas.bin\").select([ID]).head(2).print()\n",
        "import(\"data/sas.bin\", format: \"sas\").select([ID]).head(2).print()\n",
        "import(\"data/transport.bin\", format: \"xpt\").select([N]).head(2).print()\n",
        "import(\"data/built.xpt\", format: \"sas7bdat\").select([N]).head(2).print()\n",
        "import(\"data/sas.csv\")\n",
        "import(\"data/dos.sas7bdat\")\n",
        "import(\"data/dos.sas7bdat\", encoding: \"ibm866\").select([ID]).print()\n",
        "import(\"data/dos_866.sas7bdat\").select([ID]).head(1).print()\n",
        "import(\"data/unknown.sas7bdat\")\n",
        "import(\"data/cut.sas7bdat\")\n",
        "import(\"data/cut_pages.sas7bdat\")\n",
        "import(\"data/cut.xpt\")\n",
        "import(\"data/cut_rows.xpt\")\n",
        "import(\"data/no_table.xpt\")\n",
        "import(\"data/not_utf8.sas7bdat\")\n",
        "import(\"data/cyrillic.sas7bdat\", encoding: \"utf-8\")\n",
        "import(\"data/built.xpt\", encoding: \"utf-8\")\n",
        "import(\"data/twice.sas7bdat\")\n",
        "import(\"data/text.sas7bdat\")\n",
        "import(\"data/text.xpt\")\n",
        "import(\"data/nothing.sas7bdat\")\n",
        "import(\"data/built.sas7bdat\", sheet: 1)\n",
        "import(\"data/built.xpt\", na_values: [\"x\"])\n",
        "import(\"data/built.sas7bdat\", types: {ID: Float})\n",
        "import(\"data/built.xpt\", columns: [N])\n",
    ];
    let mut out = String::new();
    for script in scripts {
        let outcome = run_with(&files, script);
        out.push_str(&format!(
            "{script}---\n{}{}\n",
            outcome.output.stdout, outcome.output.stderr
        ));
    }
    insta::assert_snapshot!("every_message_of_a_sas_file_that_is_read", out);
}
