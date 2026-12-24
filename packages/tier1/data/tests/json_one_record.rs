//! A file of JSON Lines that holds one record (release 0.11.0, step 55a5; Language Reference,
//! section 6.1; zeff_open_decisions.md, #450; testing handbook, section 1.1).
//!
//! The reader knows a file of JSON Lines by its holding more than one value (#413), and a file
//! of one line holds one. Until this step such a file was taken for a JSON file that holds an
//! object, and refused (Z0612): one row of a frame written as JSON Lines by another program,
//! for one. A file named as JSON Lines, by its extension or by `format:`, that holds one object
//! is now one record. Under another name the same file is refused as before, since an object
//! in a JSON file more often holds the records than is one.
//!
//! The tests read each file as `import` does (unpacked where it is packed, its reader chosen
//! by the name inside and by `format:`, and told what the names say) and through whole
//! scripts, which the checker reads before they run. What `jsonlite::stream_in` gives for the
//! two files of one record in `tests/reference/json/` is held by `json_read.rs`.

use proptest::prelude::*;
use zeff_columns::{ColumnType, Opaque, Table, Value as Cell};
use zeff_data::packed::open;
use zeff_data::reader::{FileRead, JsonOptions, Place, ReadOptions, choose};
use zeff_diagnostics::Span;
use zeff_testkit::run_with;

/// One record: a whole number, a text, a number with a point, an object, an array, a Bool.
const RECORD: &str = r#"{"id": 7, "name": "Ann", "score": 1.5, "place": {"x": 2.5, "y": -1}, "tags": ["p", "q"], "member": true}"#;

/// What `RECORD` is as a row: each variable, its type and its value.
const ROW: [(&str, &str, &str); 7] = [
    ("id", "Int", "7"),
    ("name", "Str", "\"Ann\""),
    ("score", "Float", "1.5"),
    ("place.x", "Float", "2.5"),
    ("place.y", "Int", "-1"),
    ("tags", "list", "[\"p\", \"q\"]"),
    ("member", "Bool", "true"),
];

/// A file read as `import` reads it: unpacked where it is packed, its reader chosen by the name
/// inside and by `format:`, and told what the names say.
fn read(
    path: &str,
    bytes: &[u8],
    format: Option<&str>,
    member: Option<&str>,
    records: Option<&str>,
) -> Result<FileRead, String> {
    let opened = open(path, bytes, format, member, None).map_err(|u| format!("{u:?}"))?;
    let chosen = choose(&opened.name, format, &opened.bytes).map_err(|r| format!("{r:?}"))?;
    let mut options = ReadOptions {
        json: JsonOptions {
            records: records.map(str::to_owned),
            ..JsonOptions::default()
        },
        ..ReadOptions::default()
    };
    chosen.settle(&mut options);
    let place = Place {
        path,
        span: Span { start: 0, end: 0 },
        file: "main.zeff",
    };
    chosen
        .reader
        .read(&opened.bytes, &options, &place)
        .map_err(|d| d.message.clone())
}

/// A file read by its name alone.
fn named(path: &str, text: &str) -> Result<FileRead, String> {
    read(path, text.as_bytes(), None, None, None)
}

fn shown(cell: Cell<'_>) -> String {
    match cell {
        Cell::Na => "NA".to_owned(),
        Cell::Int(i) => i.to_string(),
        Cell::Float(x) => format!("{x:?}"),
        Cell::Bool(b) => b.to_string(),
        Cell::Str(text) => format!("{text:?}"),
        other => format!("{other:?}"),
    }
}

/// A row of a frame: each variable, its type and its value, a list as its items.
fn row(table: &Table, at: usize) -> Vec<(String, String, String)> {
    table
        .columns()
        .map(|(name, column)| {
            let (ty, value) = match column.ty() {
                ColumnType::Opaque(Opaque::List) => (
                    "list".to_owned(),
                    match column.list_items(at) {
                        Some(items) => format!(
                            "[{}]",
                            (0..items.len())
                                .map(|i| shown(items.get(i).unwrap()))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                        None => "NA".to_owned(),
                    },
                ),
                ty => (ty.name().to_owned(), shown(column.get(at).unwrap())),
            };
            (name.to_owned(), ty, value)
        })
        .collect()
}

/// Every row of a frame.
fn rows(table: &Table) -> Vec<Vec<(String, String, String)>> {
    (0..table.rows()).map(|at| row(table, at)).collect()
}

fn the_row() -> Vec<(String, String, String)> {
    ROW.iter()
        .map(|(name, ty, value)| ((*name).to_owned(), (*ty).to_owned(), (*value).to_owned()))
        .collect()
}

/// What a script says, on both streams.
fn said(files: &[(&str, &[u8])], script: &str) -> String {
    let outcome = run_with(files, script);
    format!("{}{}", outcome.output.stdout, outcome.output.stderr)
}

/// A file packed with gzip by stored blocks of deflate, laid out here so that the test needs
/// no packer: the header, one block, the CRC-32 of the content and its length.
fn gzip_stored(content: &[u8]) -> Vec<u8> {
    assert!(content.len() < 65_536);
    let mut out = vec![0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 0xFF, 1];
    let n = content.len() as u16;
    out.extend(n.to_le_bytes());
    out.extend((!n).to_le_bytes());
    out.extend(content);
    let mut crc = !0u32;
    for &byte in content {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    out.extend((!crc).to_le_bytes());
    out.extend((content.len() as u32).to_le_bytes());
    out
}

fn edge(case: &str, holds: &str) {
    zeff_validation::check("import", "edge cases", "JSON Lines of one record").edge(case, holds);
}

#[test]
fn a_file_of_json_lines_of_one_record_is_a_frame_of_one_row() {
    // The record is the row it is in a file of two.
    let of_two = named("data/two.jsonl", &format!("{RECORD}\n{RECORD}\n")).unwrap();
    assert_eq!(rows(&of_two.table), [the_row(), the_row()]);
    for path in [
        "data/one.jsonl",
        "data/one.ndjson",
        "data/ONE.JSONL",
        "data/one.NdJson",
        "data/wave.2024.jsonl",
        "zeff:one.jsonl",
    ] {
        // With its line end and without, with the line end of Windows, with empty lines and
        // spaces around it, and after a byte-order mark.
        for before in ["", "\n", " \n\t", "\u{feff}", "\u{feff}\r\n"] {
            for after in ["\n", "", "\r\n", "\n\n\n", " ", "\n \t\n"] {
                let text = format!("{before}{RECORD}{after}");
                let read = named(path, &text)
                    .unwrap_or_else(|e| panic!("{path} {before:?} {after:?}: {e}"));
                assert_eq!(
                    rows(&read.table),
                    [the_row()],
                    "{path} {before:?} {after:?}"
                );
                assert_eq!(
                    read.note,
                    format!(
                        "{path} read as JSON Lines: 1 row × 7 variables, a row for each line, types as the file gives them. JSON carries no labels, value labels or categories"
                    )
                );
            }
        }
    }
    // An object written over several lines is one value, and one record as it is in a file
    // of two such objects.
    let spread = RECORD.replace(", \"", ",\n  \"");
    assert!(spread.lines().count() > 3);
    assert_eq!(
        rows(&named("data/one.jsonl", &spread).unwrap().table),
        [the_row()]
    );
    assert_eq!(
        rows(
            &named("data/two.jsonl", &format!("{spread}\n{spread}"))
                .unwrap()
                .table
        ),
        [the_row(), the_row()]
    );
    // A record of no keys is a record: the file is read as the array of it is.
    let empty = named("data/one.jsonl", "{}\n").unwrap();
    let array = named("data/one.json", "[{}]\n").unwrap();
    assert_eq!(empty.table.n_cols(), 0);
    assert_eq!(empty.table.rows(), array.table.rows());
    edge(
        "a file named .jsonl or .ndjson that holds one object, with its line end and without, with the line end of Windows, empty lines around it or a byte-order mark before it",
        "a frame of one row, the row the record is in a file of two",
    );
}

#[test]
fn the_extension_or_the_word_of_format_names_a_file_of_json_lines() {
    let one = format!("{RECORD}\n");
    // Either of them says it: the extension, or `format:`, whatever the other says.
    for (path, format) in [
        ("data/one.jsonl", None),
        ("data/one.ndjson", None),
        ("data/one.json", Some("jsonl")),
        ("data/one.json", Some("ndjson")),
        ("data/one.json", Some(" .JSONL ")),
        ("data/one.txt", Some("jsonl")),
        ("data/one", Some("NDJSON")),
        ("data/one.jsonl", Some("json")),
        ("data/one.ndjson", Some("json")),
        ("data/one.jsonl", Some("ndjson")),
    ] {
        let read = read(path, one.as_bytes(), format, None, None)
            .unwrap_or_else(|e| panic!("{path} {format:?}: {e}"));
        assert_eq!(rows(&read.table), [the_row()], "{path} {format:?}");
        assert!(
            read.note.contains("read as JSON Lines: 1 row"),
            "{}",
            read.note
        );
    }
    // Under another name the file is an object that holds no records, as before.
    for (path, format) in [
        ("data/one.json", None),
        ("data/one.JSON", None),
        ("data/one.json", Some("json")),
        ("data/one.txt", Some("json")),
        ("data/one", Some("json")),
        ("data/jsonl", Some("json")),
        ("data/one.jsonl.json", None),
        ("data/ndjson.json", None),
    ] {
        let refused = read(path, one.as_bytes(), format, None, None).unwrap_err();
        assert_eq!(
            refused,
            format!("`{path}` holds an object, not an array of records"),
            "{path} {format:?}"
        );
    }
    // A file of two records or more is JSON Lines under every name, as before.
    let two = format!("{RECORD}\n{RECORD}\n");
    for (path, format) in [
        ("data/two.json", None),
        ("data/two.jsonl", None),
        ("data/two.txt", Some("json")),
    ] {
        let read = read(path, two.as_bytes(), format, None, None).unwrap();
        assert_eq!(read.table.rows(), 2, "{path}");
        assert!(read.note.contains("read as JSON Lines: 2 rows"));
    }
    // An array is the records of a JSON file under every name, and a file named as JSON
    // Lines that holds one value which is no object is refused as before.
    let array = format!("[{RECORD}, {RECORD}, {RECORD}]\n");
    for path in ["data/three.json", "data/three.jsonl", "data/three.ndjson"] {
        let read = named(path, &array).unwrap();
        assert_eq!(read.table.rows(), 3, "{path}");
        assert!(read.note.contains("read as JSON: 3 rows"), "{}", read.note);
    }
    for (text, holds) in [
        ("42\n", "a number"),
        ("\"a\"\n", "text"),
        ("null\n", "null"),
        ("true\n", "true or false"),
    ] {
        assert_eq!(
            named("data/one.jsonl", text).unwrap_err(),
            format!("`data/one.jsonl` holds {holds}, not an array of records")
        );
    }
    assert!(
        named("data/one.jsonl", "[1, 2]\n")
            .unwrap_err()
            .contains("is a number, not an object")
    );
    edge(
        "a file of one object read with format: \"jsonl\" or \"ndjson\" under any extension, and a file named .jsonl read with format: \"json\"",
        "a frame of one row: the extension or the word of format: names JSON Lines, either of them",
    );
    edge(
        "a .json file that holds one object, with no format: or with format: \"json\"",
        "refused as before (Z0612), with the arrays of records it has, or with the way to read it as one record",
    );
}

#[test]
fn a_json_file_of_one_object_is_refused_with_the_way_to_read_it() {
    let one = format!("{RECORD}\n");
    let wraps = br#"{"n": 2, "data": {"items": [{"k": 1}, {"k": 2}]}}"#;
    let files: [(&str, &[u8]); 4] = [
        ("data/one.json", one.as_bytes()),
        ("data/api.json", wraps),
        ("data/scalar.json", b"42"),
        ("data/empty.json", b"{}"),
    ];
    // The refusal says how the object is read as a record, and following it reads the row.
    let refused = said(&files, "import(\"data/one.json\")\n");
    assert!(
        refused.contains("error[Z0612]: `data/one.json` holds an object, not an array of records"),
        "{refused}"
    );
    assert!(
        refused.contains(
            "= help: if the object is the one record of the file, read it as JSON Lines with `format: \"jsonl\"`"
        ),
        "{refused}"
    );
    let followed = said(
        &files,
        "import(\"data/one.json\", format: \"jsonl\").print()\n",
    );
    assert!(
        followed.contains("frame: 1 row × 7 variables"),
        "{followed}"
    );
    assert!(!followed.contains("error"), "{followed}");
    // An object that holds arrays of records is told of `records:`, as before, and of that
    // alone. A value that is no object has nothing to read as a record.
    let wrapped = said(&files, "import(\"data/api.json\")\n");
    assert!(
        wrapped.contains("The file has one at `data.items`, read with `records: \"data.items\"`"),
        "{wrapped}"
    );
    assert!(!wrapped.contains("format:"), "{wrapped}");
    let scalar = said(&files, "import(\"data/scalar.json\")\n");
    assert!(
        scalar.contains("`data/scalar.json` holds a number"),
        "{scalar}"
    );
    assert!(!scalar.contains("format:"), "{scalar}");
    // An object of no keys is refused under the name of JSON, and is a record of no
    // variables under the name of JSON Lines.
    let empty = said(&files, "import(\"data/empty.json\")\n");
    assert!(empty.contains("holds an object, not an array"), "{empty}");
}

#[test]
fn records_leads_into_the_one_object_of_a_file_of_one_line() {
    let wraps = "{\"n\": 2, \"data\": {\"items\": [{\"k\": 1}, {\"k\": 2}]}}\n";
    // With `records:`, the one object of the file is read as that of a JSON file is.
    let inside = read(
        "data/api.jsonl",
        wraps.as_bytes(),
        None,
        None,
        Some("data.items"),
    )
    .unwrap();
    assert_eq!(inside.table.rows(), 2);
    assert_eq!(inside.table.names(), ["k"]);
    assert_eq!(
        inside.note,
        "data/api.jsonl read as JSON: 2 rows × 1 variable, a row for each record of `data.items`, types as the file gives them. JSON carries no labels, value labels or categories"
    );
    let same = read(
        "data/api.json",
        wraps.as_bytes(),
        None,
        None,
        Some("data.items"),
    )
    .unwrap();
    assert_eq!(rows(&inside.table), rows(&same.table));
    // Without it the object is the one record, and a note names the array inside it, which
    // the refusal names under the name of JSON.
    let files: [(&str, &[u8]); 3] = [
        ("data/api.jsonl", wraps.as_bytes()),
        ("data/api.json", wraps.as_bytes()),
        ("data/two.jsonl", b"{\"data\": []}\n{\"data\": []}\n"),
    ];
    let record = said(&files, "import(\"data/api.jsonl\").print()\n");
    assert!(record.contains("frame: 1 row × 2 variables"), "{record}");
    assert!(
        record.contains(
            "note: the one record of the file holds an array of records at `data.items`. To read those as the rows, add `records: \"data.items\"`"
        ),
        "{record}"
    );
    let refused = said(&files, "import(\"data/api.json\")\n");
    assert!(
        refused.contains("The file has one at `data.items`, read with `records: \"data.items\"`"),
        "{refused}"
    );
    // Several arrays of records are each named, with the first as the example.
    let several = said(
        &[(
            "data/several.ndjson",
            br#"{"data": {"items": [{"k": 1}], "more": {"rows": [{"a": 1}]}}, "tags": [1, 2], "last": [{"z": 0}]}"#,
        )],
        "import(\"data/several.ndjson\").print()\n",
    );
    assert!(
        several.contains(
            "note: the one record of the file holds arrays of records at `data.items`, `data.more.rows` and `last`. To read one of them as the rows, name it with `records:`, as in `records: \"data.items\"`"
        ),
        "{several}"
    );
    // The note's advice reads the rows.
    let advised = said(
        &files,
        "import(\"data/api.jsonl\", records: \"data.items\").print()\n",
    );
    assert!(advised.contains("frame: 2 rows × 1 variable"), "{advised}");
    assert!(!advised.contains("the one record"), "{advised}");
    // A key that is not there is refused as in a JSON file, and `records:` is not for a file
    // of two lines, as before.
    let no_key = said(&files, "import(\"data/api.jsonl\", records: \"rows\")\n");
    assert!(
        no_key.contains("error[Z0101]: the file's object in `data/api.jsonl` has no key `rows`"),
        "{no_key}"
    );
    let two = said(&files, "import(\"data/two.jsonl\", records: \"data\")\n");
    assert!(
        two.contains(
            "error[Z0401]: `records:` does not apply to `data/two.jsonl`, which holds JSON Lines"
        ),
        "{two}"
    );
    // A record that holds no array of records says nothing of `records:`.
    let plain = said(
        &[("data/one.jsonl", format!("{RECORD}\n").as_bytes())],
        "import(\"data/one.jsonl\").print()\n",
    );
    assert!(plain.contains("frame: 1 row × 7 variables"), "{plain}");
    assert!(!plain.contains("records:"), "{plain}");
    edge(
        "a file named .jsonl of one line, read with records: naming an array inside its object",
        "the array's records as rows, as in a JSON file, and without records: one row with a note that names the array",
    );
}

#[test]
fn a_packed_file_of_json_lines_of_one_record_is_a_frame_of_one_row() {
    let with_end = format!("{RECORD}\n");
    for content in [with_end.as_str(), RECORD] {
        // Packed with gzip, the file is named by its name without `.gz`.
        let gz = gzip_stored(content.as_bytes());
        for path in [
            "data/one.jsonl.gz",
            "data/one.ndjson.gz",
            "data/ONE.JSONL.GZ",
        ] {
            let read = read(path, &gz, None, None, None).unwrap_or_else(|e| panic!("{path}: {e}"));
            assert_eq!(rows(&read.table), [the_row()], "{path}");
        }
        assert_eq!(
            read("data/one.json.gz", &gz, None, None, None).unwrap_err(),
            "`data/one.json.gz` holds an object, not an array of records"
        );
        let by_word = read("data/one.gz", &gz, Some("jsonl"), None, None).unwrap();
        assert_eq!(rows(&by_word.table), [the_row()]);
        // In a zip archive, by the name of the file inside, whatever the archive is called.
        let zip = zeff_columns::packed::zip_of(&[("one.jsonl", content.as_bytes())]).unwrap();
        let alone = read("data/pack.zip", &zip, None, None, None).unwrap();
        assert_eq!(rows(&alone.table), [the_row()]);
        let several = zeff_columns::packed::zip_of(&[
            ("notes.txt", b"x"),
            ("waves/one.ndjson", content.as_bytes()),
            ("one.json", content.as_bytes()),
        ])
        .unwrap();
        let member = read(
            "data/pack.zip",
            &several,
            None,
            Some("waves/one.ndjson"),
            None,
        )
        .unwrap();
        assert_eq!(rows(&member.table), [the_row()]);
        for archive in ["data/pack.zip", "data/one.jsonl.zip"] {
            assert_eq!(
                read(archive, &several, None, Some("one.json"), None).unwrap_err(),
                format!("`{archive}` holds an object, not an array of records"),
            );
        }
        let by_word = read(
            "data/pack.zip",
            &several,
            Some("ndjson"),
            Some("one.json"),
            None,
        )
        .unwrap();
        assert_eq!(rows(&by_word.table), [the_row()]);
    }
    // Through a script, where the note says how the file was packed.
    let gz = gzip_stored(with_end.as_bytes());
    let zip = zeff_columns::packed::zip_of(&[("one.jsonl", with_end.as_bytes())]).unwrap();
    let files: [(&str, &[u8]); 2] = [("data/one.jsonl.gz", &gz), ("data/pack.zip", &zip)];
    let unpacked = said(&files, "import(\"data/one.jsonl.gz\").print()\n");
    assert!(
        unpacked.contains(
            "note: data/one.jsonl.gz, unpacked, read as JSON Lines: 1 row × 7 variables, a row for each line"
        ),
        "{unpacked}"
    );
    let from_zip = said(&files, "import(\"data/pack.zip\").print()\n");
    assert!(
        from_zip.contains(
            "note: data/pack.zip, file one.jsonl, read as JSON Lines: 1 row × 7 variables, a row for each line"
        ),
        "{from_zip}"
    );
    edge(
        "a file of JSON Lines of one record packed with gzip, or in a zip archive alone or among other files",
        "a frame of one row, the file named by its name inside the packing",
    );
}

#[test]
fn the_one_record_is_read_with_the_cleaning_options_as_a_record_of_many_is() {
    let one =
        "{\"id\": 12345678901234567890, \"Score Now\": -99, \"day\": \"2024-01-31\", \"n\": 3.0}\n";
    let two = format!("{one}{one}");
    let files: [(&str, &[u8]); 2] = [
        ("data/one.jsonl", one.as_bytes()),
        ("data/two.jsonl", two.as_bytes()),
    ];
    let options = "types: {id: Str, day: Date, n: Int}, na_values: [\"-99\"], names: snake";
    let of_one = said(
        &files,
        &format!("import(\"data/one.jsonl\", {options}).print()\n"),
    );
    let of_two = said(
        &files,
        &format!("import(\"data/two.jsonl\", {options}).head(1).print()\n"),
    );
    assert!(of_one.contains("frame: 1 row × 4 variables"), "{of_one}");
    // The printed row is the first row of the file of two, value for value.
    let printed = |said: &str| -> Vec<String> {
        said.lines()
            .skip_while(|line| !line.trim_start().starts_with("id"))
            .take(2)
            .map(str::to_owned)
            .collect()
    };
    assert_eq!(printed(&of_one).len(), 2, "{of_one}");
    assert_eq!(printed(&of_one), printed(&of_two), "{of_one}\n{of_two}");
    assert!(
        printed(&of_one)[1].contains("12345678901234567890"),
        "{of_one}"
    );
    assert!(printed(&of_one)[1].contains("2024-01-31"), "{of_one}");
    assert!(
        of_one.contains("1 value of score_now read as NA from na_values \"-99\""),
        "{of_one}"
    );
    // The checker reads the columns of the file before the run, so a misspelt variable of a
    // file of one line is caught there.
    let misspelt = said(
        &files,
        "let d = import(\"data/one.jsonl\")\nd.select(dya)\n",
    );
    assert!(
        misspelt.contains("error[Z0101]: no variable `dya` in `d`"),
        "{misspelt}"
    );
    assert!(misspelt.contains("did you mean `day`?"), "{misspelt}");
}

fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

/// A value of JSON: a number, a text, true, false, null, an object, or an array.
fn a_value() -> impl Strategy<Value = String> {
    prop_oneof![
        "-?[1-9][0-9]{0,3}",
        "-?[0-9]\\.[0-9]{1,3}",
        "\"[a-c ]{0,3}\"",
        Just("true".to_owned()),
        Just("false".to_owned()),
        Just("null".to_owned()),
        Just("{\"p\": 1, \"q\": \"u\"}".to_owned()),
        Just("{\"p\": {\"r\": null}}".to_owned()),
        Just("[1, 2]".to_owned()),
        Just("[\"u\"]".to_owned()),
        Just("[]".to_owned()),
        Just("[{\"k\": 1}]".to_owned()),
    ]
}

/// A record: some of four keys, in any order, each with a value.
fn a_record() -> impl Strategy<Value = String> {
    (
        Just(vec!["a", "b", "c", "d"]).prop_shuffle(),
        prop::collection::vec(a_value(), 0..=4),
    )
        .prop_map(|(keys, values)| {
            let fields: Vec<String> = keys
                .iter()
                .zip(&values)
                .map(|(key, value)| format!("\"{key}\": {value}"))
                .collect();
            format!("{{{}}}", fields.join(", "))
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(96)))]

    /// A file of JSON Lines of any number of records, one among them, is the frame the array
    /// of the same records is: the same variables in the same order, the same types and the
    /// same values. Until step 55a5 this held from two records on, and a file of one was
    /// refused.
    #[test]
    fn json_lines_of_any_number_of_records_is_the_frame_of_their_array(
        records in prop::collection::vec(a_record(), 1..4),
        ended in any::<bool>(),
        ndjson in any::<bool>(),
    ) {
        let lines = format!("{}{}", records.join("\n"), if ended { "\n" } else { "" });
        let array = format!("[{}]\n", records.join(",\n "));
        let path = if ndjson { "data/p.ndjson" } else { "data/p.jsonl" };
        let refused = |e: String| TestCaseError::fail(format!("{lines:?}: {e}"));
        let of_lines = named(path, &lines).map_err(refused)?;
        let of_array = named("data/p.json", &array).map_err(refused)?;
        prop_assert_eq!(of_lines.table.names(), of_array.table.names(), "{}", &lines);
        prop_assert_eq!(rows(&of_lines.table), rows(&of_array.table), "{}", &lines);
        prop_assert!(of_lines.note.contains("read as JSON Lines"), "{}", &of_lines.note);
        prop_assert!(of_array.note.contains("read as JSON:"), "{}", &of_array.note);
        // A table of no variables has no rows to count.
        if of_array.table.n_cols() > 0 {
            prop_assert_eq!(of_lines.table.rows(), records.len());
        }
    }
}
