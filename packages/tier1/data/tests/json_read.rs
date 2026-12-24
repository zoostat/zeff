//! JSON files read by `import` (release 0.11.0, step 23; Language Reference, section 6.1;
//! zeff_open_decisions.md, #413; testing handbook, section 1.1).
//!
//! The files of `tests/reference/json/` are written by hand. `tests/reference/r/json_read.R`
//! reads each with `jsonlite` and describes what it found, in `r/json_read.json`; the first
//! test holds what `import` reads to that description, value by value. Where Zeff reads
//! otherwise on purpose, the place is named in [`departs`] with the reason, and the test holds
//! R to what it gives there, so that a later `jsonlite` that changes is seen here.
//!
//! Each file is read as `import` reads it, its reader chosen by its name and told what the
//! name says: `one.jsonl` and `unended.jsonl` hold one record each, and are files of JSON
//! Lines by their names alone (step 55a5; #450).
//!
//! The later tests are of the order of the variables, which `jsonlite` does not keep, of files
//! that are not whole (cut short at any byte, or with any byte changed, a file is refused or
//! read, and never stops the engine), and of every message the reader writes.

use serde_json::Value as Json;
use zeff_columns::{Column, ColumnType, Opaque, Table, Value as Cell};
use zeff_data::json::JsonFile;
use zeff_data::reader::{FileRead, JsonOptions, Place, ReadOptions, Reader, choose};
use zeff_diagnostics::Span;
use zeff_testkit::{root, run_with};

fn reference(path: &str) -> std::path::PathBuf {
    root().join("tests/reference").join(path)
}

fn place(path: &str) -> Place<'_> {
    Place {
        path,
        span: Span { start: 0, end: 0 },
        file: "main.zeff",
    }
}

fn options(records: Option<&str>) -> ReadOptions {
    ReadOptions {
        json: JsonOptions {
            records: records.map(str::to_owned),
            ..JsonOptions::default()
        },
        ..ReadOptions::default()
    }
}

fn try_read(bytes: &[u8], records: Option<&str>) -> Result<FileRead, String> {
    JsonFile
        .read(bytes, &options(records), &place("data/file.json"))
        .map_err(|e| e.message.clone())
}

/// A file read as `import` reads it: its reader chosen by its name, and told what the name
/// says of the file.
fn read_named(name: &str, bytes: &[u8], records: Option<&str>) -> Result<FileRead, String> {
    let chosen = choose(name, None, bytes).map_err(|r| format!("{r:?}"))?;
    let mut options = options(records);
    chosen.settle(&mut options);
    chosen
        .reader
        .read(bytes, &options, &place(name))
        .map_err(|e| e.message.clone())
}

/// A control character as the R script writes it, `<09>`.
fn visible(text: &str) -> String {
    text.chars()
        .map(|c| {
            if (c as u32) < 32 && c != '\n' {
                format!("<{:02X}>", c as u32)
            } else {
                c.to_string()
            }
        })
        .collect()
}

/// A value as `jsonlite` would write it: a logical as `TRUE`, a number as itself.
#[derive(Debug, PartialEq, Clone)]
enum Held {
    Missing,
    Number(u64),
    Text(String),
}

/// A value of R's description: a number where it parses as one and the variable is numeric.
fn held_r(value: &Json, numeric: bool) -> Held {
    match value {
        Json::Null => Held::Missing,
        Json::String(text) if numeric => Held::Number(
            text.parse::<f64>()
                .unwrap_or_else(|_| panic!("{text}: not a number"))
                .to_bits(),
        ),
        Json::String(text) if text == "NA" => Held::Missing,
        Json::String(text) => Held::Text(text.clone()),
        other => panic!("{other}: no value of the description"),
    }
}

fn held_cell(cell: Cell<'_>) -> Held {
    match cell {
        Cell::Na => Held::Missing,
        Cell::Int(i) => Held::Number((i as f64).to_bits()),
        Cell::Float(x) => Held::Number(x.to_bits()),
        Cell::Bool(b) => Held::Text(if b { "TRUE" } else { "FALSE" }.to_owned()),
        Cell::Str(text) => Held::Text(visible(text)),
        other => panic!("{other:?}: no value of a JSON file"),
    }
}

/// The class R gives the type Zeff reads.
fn class_of(ty: ColumnType) -> &'static str {
    match ty {
        ColumnType::Int => "integer",
        ColumnType::Float => "numeric",
        ColumnType::Bool => "logical",
        ColumnType::Str => "character",
        ColumnType::Opaque(Opaque::List) => "list",
        other => panic!("{other:?}: no type of a JSON file"),
    }
}

/// Where Zeff reads a variable otherwise than `jsonlite`, on purpose.
#[derive(Debug, PartialEq, Clone, Copy)]
enum Departure {
    /// Whole numbers beyond R's integers, which have 32 bits: R reads the variable as numeric
    /// and Zeff as Int, which holds 64 bits, each number exactly. Every value R gives is the
    /// nearest double to Zeff's.
    WideWhole,
    /// Numbers with true and false: `jsonlite` reads true as 1 and the variable as integer;
    /// Zeff reads it as Str, each value as the file writes it.
    NumbersWithLogicals,
    /// Text with true and false, in a variable or in a list: `jsonlite` writes `TRUE`, and
    /// Zeff `true`, as the file does.
    LogicalsAsText,
    /// A variable of nothing but `null`: logical in R, Str in Zeff, every value `NA`.
    OnlyNull,
}

fn departs(file: &str, variable: &str) -> Option<Departure> {
    Some(match (file, variable) {
        ("numbers.json", "large" | "beyond") => Departure::WideWhole,
        ("identifiers.json", "snowflake" | "edge") => Departure::WideWhole,
        ("mixed.json", "num_bool") => Departure::NumbersWithLogicals,
        ("mixed.json", "text_bool") | ("lists.json", "mixed") => Departure::LogicalsAsText,
        ("mixed.json", "nulls") => Departure::OnlyNull,
        _ => return None,
    })
}

/// The items of a list as `jsonlite`'s description writes them, or `None` for `NA`.
fn items_of(column: &Column, row: usize) -> Option<Vec<Held>> {
    let items = column.list_items(row)?;
    let numeric = matches!(items.ty(), ColumnType::Int | ColumnType::Float);
    Some(
        (0..items.len())
            .map(|i| {
                let held = held_cell(items.get(i).unwrap());
                match held {
                    // R's description writes the items of a list as text, numbers too.
                    Held::Number(bits) if numeric => Held::Number(bits),
                    other => other,
                }
            })
            .collect(),
    )
}

fn r_items(value: &Json, numeric: bool) -> Option<Vec<Held>> {
    match value {
        Json::Null => None,
        Json::Array(items) => Some(items.iter().map(|i| held_r(i, numeric)).collect()),
        other => panic!("{other}: no list of the description"),
    }
}

/// `TRUE` and `FALSE` as Zeff keeps them in text, `true` and `false`.
fn as_file_writes(held: &Held) -> Held {
    match held {
        Held::Text(t) if t == "TRUE" => Held::Text("true".into()),
        Held::Text(t) if t == "FALSE" => Held::Text("false".into()),
        other => other.clone(),
    }
}

#[test]
fn json_files_are_read_as_jsonlite_reads_them_but_where_named() {
    let text = std::fs::read_to_string(reference("r/json_read.json")).unwrap();
    let description: Json = serde_json::from_str(&text).unwrap();
    assert!(
        description["reference"]["software"]
            .as_str()
            .unwrap()
            .starts_with("R version 4.6.0")
    );
    assert_eq!(description["reference"]["jsonlite"], "2.0.0");
    let files = description["files"].as_object().unwrap();
    assert_eq!(files.len(), 10);
    let mut seen_departures = Vec::new();
    for (file, want) in files {
        let bytes = std::fs::read(reference(&format!("json/{file}"))).unwrap();
        let records = (file == "path.json").then_some("data.items");
        let read = read_named(file, &bytes, records).unwrap_or_else(|e| panic!("{file}: {e}"));
        let table: &Table = &read.table;
        let mut compared = 0;
        // A file of one record is a file of JSON Lines by its name, and by nothing in it:
        // read without the name, it is an object that holds no records.
        if matches!(file.as_str(), "one.jsonl" | "unended.jsonl") {
            assert_eq!(table.rows(), 1, "{file}");
            assert!(
                read.note
                    .contains("read as JSON Lines: 1 row × 7 variables")
            );
            let unnamed = try_read(&bytes, None).unwrap_err();
            assert!(unnamed.contains("holds an object, not an array of records"));
        }
        assert_eq!(
            table.rows() as u64,
            want["rows"].as_u64().unwrap(),
            "{file}"
        );
        let mut names: Vec<&str> = table.names().iter().map(String::as_str).collect();
        let mut r_names: Vec<&str> = want["names"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_str().unwrap())
            .collect();
        names.sort_unstable();
        r_names.sort_unstable();
        assert_eq!(names, r_names, "{file}: the variables");
        for (name, variable) in want["variables"].as_object().unwrap() {
            let column = table.column(name).unwrap();
            let class = variable["class"].as_str().unwrap();
            let values = variable["values"].as_array().unwrap();
            let departure = departs(file, name);
            if let Some(d) = departure {
                seen_departures.push(d);
            }
            let ours = class_of(column.ty());
            match departure {
                Some(Departure::WideWhole) => {
                    assert_eq!((class, ours), ("numeric", "integer"), "{file} {name}")
                }
                Some(Departure::NumbersWithLogicals) => {
                    assert_eq!((class, ours), ("integer", "character"), "{file} {name}")
                }
                Some(Departure::OnlyNull) => {
                    assert_eq!((class, ours), ("logical", "character"), "{file} {name}")
                }
                _ => assert_eq!(class, ours, "{file} {name}: the type"),
            }
            if class == "list" {
                let numeric = matches!(
                    column.list_items(0).map(|c| c.ty()),
                    Some(ColumnType::Int | ColumnType::Float)
                ) || (0..table.rows()).any(|row| {
                    matches!(
                        column.list_items(row).map(|c| c.ty()),
                        Some(ColumnType::Int | ColumnType::Float)
                    )
                });
                for (row, value) in values.iter().enumerate() {
                    let mut want = r_items(value, numeric);
                    let got = items_of(column, row);
                    if departure == Some(Departure::LogicalsAsText)
                        && column.list_items(0).unwrap().ty() == ColumnType::Str
                    {
                        // A list of Str holds `true` as the file writes it; a list of Bools
                        // is written `TRUE`, as R writes it.
                        let bools = column
                            .list_items(row)
                            .is_some_and(|c| c.ty() == ColumnType::Bool);
                        if !bools {
                            want = want.map(|w| w.iter().map(as_file_writes).collect());
                        }
                    }
                    assert_eq!(got, want, "{file} {name} row {}", row + 1);
                    compared += 1;
                }
                continue;
            }
            let numeric = matches!(class, "integer" | "numeric")
                && departure != Some(Departure::NumbersWithLogicals);
            for (row, value) in values.iter().enumerate() {
                let got = held_cell(column.get(row).unwrap());
                let want = held_r(value, numeric);
                match departure {
                    Some(Departure::NumbersWithLogicals) => {
                        // R counts true as 1, where Zeff keeps `true`.
                        let r: Vec<Option<&str>> = values.iter().map(|v| v.as_str()).collect();
                        assert_eq!(r, [Some("1"), Some("1"), None, Some("0")]);
                        let ours: Vec<Held> = (0..4)
                            .map(|row| held_cell(column.get(row).unwrap()))
                            .collect();
                        assert_eq!(
                            ours,
                            [
                                Held::Text("1".into()),
                                Held::Text("true".into()),
                                Held::Missing,
                                Held::Text("0".into())
                            ]
                        );
                        compared += 4;
                        break;
                    }
                    Some(Departure::LogicalsAsText) => {
                        assert_eq!(got, as_file_writes(&want), "{file} {name} row {}", row + 1)
                    }
                    _ => assert_eq!(got, want, "{file} {name} row {}", row + 1),
                }
                compared += 1;
            }
        }
        zeff_validation::check("import", "r/json_read.json", file).agreed(
            "a JSON file written by hand, as jsonlite reads it: the variables, each type, each number bit for bit, each text, and each list item by item, apart from the departures named",
            compared,
        );
    }
    seen_departures.sort_by_key(|d| format!("{d:?}"));
    seen_departures.dedup();
    assert_eq!(seen_departures.len(), 4, "every departure is met");
}

#[test]
fn the_variables_stand_in_the_order_they_first_appear() {
    let read = |file: &str, records: Option<&str>| {
        let bytes = std::fs::read(reference(&format!("json/{file}"))).unwrap();
        try_read(&bytes, records).unwrap().table.names().to_vec()
    };
    // `jsonlite` puts the variables from objects after the others; Zeff keeps each where it
    // first appears in the file.
    assert_eq!(
        read("records.json", None),
        [
            "id",
            "name",
            "address.city",
            "address.post.code",
            "address.post.zone",
            "score",
            "member",
            "joined"
        ]
    );
    assert_eq!(
        read("lines.jsonl", None),
        ["id", "text", "place.x", "place.y", "tags"]
    );
    assert_eq!(
        read("path.json", Some("data.items")),
        ["k", "v", "w.a", "w.b"]
    );
}

#[test]
fn the_schema_is_the_types_the_reading_gives() {
    for file in ["records.json", "lists.json", "lines.jsonl"] {
        let bytes = std::fs::read(reference(&format!("json/{file}"))).unwrap();
        let read = try_read(&bytes, None).unwrap();
        let schema = JsonFile
            .schema(&bytes, &options(None), &place("data/file.json"))
            .unwrap();
        let read_as: Vec<(String, ColumnType)> = read
            .table
            .columns()
            .map(|(name, column)| (name.to_owned(), column.ty()))
            .collect();
        assert_eq!(schema.columns, read_as, "{file}");
    }
}

#[test]
fn a_file_cut_short_or_with_a_byte_changed_never_stops_the_engine() {
    let whole = std::fs::read(reference("json/records.json")).unwrap();
    let mut refused = 0;
    for end in 0..whole.len() {
        if try_read(&whole[..end], None).is_err() {
            refused += 1;
        }
    }
    // Only a cut after the closing bracket, in the white space that ends the file, reads.
    assert!(refused >= whole.len() - 2, "{refused} of {}", whole.len());
    for at in 0..whole.len() {
        for byte in [b'"', b'{', b'[', b'\\', b'0', b'-', 0xff, b'\n'] {
            let mut changed = whole.clone();
            changed[at] = byte;
            let _ = try_read(&changed, None);
        }
    }
    let deep = format!("[{{\"a\": {}1{}}}]", "[".repeat(5000), "]".repeat(5000));
    let refused = try_read(deep.as_bytes(), None).unwrap_err();
    assert!(refused.contains("more than 256 levels deep"), "{refused}");
    zeff_validation::check("import", "edge cases", "records.json").edge(
        "a JSON file cut short at any byte, or with any one byte changed",
        "read or refused (Z0612), never a stop",
    );
}

#[test]
fn every_message_of_a_json_file_that_is_read() {
    let owned: Vec<(&str, Vec<u8>)> = vec![
        (
            "data/people.json",
            br#"[
  {"id": 1, "name": "Ann", "address": {"city": "Leeds", "zip": "LS1"}, "tags": ["a", "b"], "score": 1.5, "member": true},
  {"id": 2, "name": "Bo", "address": {"city": "York"}, "tags": [], "score": 2, "member": false, "note": "x"},
  {"id": 3, "name": null, "tags": null, "score": null, "member": null, "note": 7}
]"#
            .to_vec(),
        ),
        (
            "data/lines.jsonl",
            b"{\"a\": 1, \"b\": \"x\"}\n{\"a\": 2, \"b\": \"y\", \"c\": [1, 2]}\n".to_vec(),
        ),
        (
            "data/api.json",
            br#"{"meta": {"n": 2}, "data": {"items": [{"k": 1}, {"k": 2}], "more": {"rows": [{"a": 1}]}}, "last": [{"z": 0}]}"#
                .to_vec(),
        ),
        ("data/one.json", br#"{"data": {"items": [{"k": 1}]}}"#.to_vec()),
        (
            "data/edges.json",
            br#"[{"wide": 9223372036854775808, "big": 1e400, "both": 1, "lists": [1, "a"], "single": [1], "code": -99},
                 {"wide": 1, "big": 2.5, "both": {"inner": true}, "lists": [[1]], "single": 2, "code": 4}]"#
                .to_vec(),
        ),
        ("data/dates.json", br#"[{"day": "2024-01-31"}, {"day": "x"}]"#.to_vec()),
        ("data/nan.json", br#"[{"x": NaN}]"#.to_vec()),
        ("data/comma.json", b"[{\"x\": 1},\n {\"x\": 2},\n]".to_vec()),
        ("data/open.json", br#"[{"x": "never closed}]"#.to_vec()),
        ("data/lone.json", br#"[{"x": "\ud800"}]"#.to_vec()),
        ("data/scalar.json", b"42".to_vec()),
        ("data/numbers.json", b"[1, 2, 3]".to_vec()),
        ("data/empty.json", Vec::new()),
        ("data/blank.json", b"  \n ".to_vec()),
        ("data/twice.json", br#"[{"a": 1, "a": 2}]"#.to_vec()),
        ("data/dotted.json", br#"[{"a.b": 1, "a": {"b": 2}}]"#.to_vec()),
        ("data/bad_line.jsonl", b"{\"a\": 1}\n[2]\n".to_vec()),
        ("data/two.json", br#"{"a": 1} {"a": 2}"#.to_vec()),
        ("data/latin.json", b"[{\"name\": \"caf\xe9\"}]".to_vec()),
        ("data/bom.json", b"\xef\xbb\xbf[{\"a\": 1}]".to_vec()),
        ("data/deep.json", format!("{}{}", "[".repeat(300), "]".repeat(300)).into_bytes()),
        ("data/no_records.json", br#"{"a": 1, "b": {"c": 2}}"#.to_vec()),
        // A file of JSON Lines of one record, with and without its line end (step 55a5).
        ("data/single.jsonl", b"{\"a\": 1, \"b\": {\"c\": \"x\"}}\n".to_vec()),
        ("data/single.ndjson", br#"{"a": 1, "b": {"c": "x"}}"#.to_vec()),
        ("data/wrapped.jsonl", b"{\"n\": 1, \"data\": {\"items\": [{\"k\": 1}]}}\n".to_vec()),
        (
            "data/wrapped_twice.jsonl",
            b"{\"data\": {\"items\": [{\"k\": 1}], \"more\": [{\"a\": 1}]}}\n".to_vec(),
        ),
        ("data/scalar.jsonl", b"42\n".to_vec()),
    ];
    let files: Vec<(&str, &[u8])> = owned
        .iter()
        .map(|(path, content)| (*path, content.as_slice()))
        .collect();
    let scripts = [
        "import(\"data/people.json\").print()\n",
        "import(\"data/people.json\").describe().print()\n",
        "import(\"data/people.json\", names: snake, na_values: [\"Bo\"]).print()\n",
        "import(\"data/lines.jsonl\").print()\n",
        "import(\"data/api.json\", records: \"data.items\").print()\n",
        "import(\"data/api.json\")\n",
        "import(\"data/one.json\")\n",
        "import(\"data/api.json\", records: \"data.itms\")\n",
        "import(\"data/api.json\", records: \"meta.n\")\n",
        "import(\"data/api.json\", records: \"meta.n.deeper\")\n",
        "import(\"data/api.json\", records: \"data.\")\n",
        "import(\"data/lines.jsonl\", records: \"a\")\n",
        "import(\"data/edges.json\", na_values: [\"-99\"]).print()\n",
        "import(\"data/dates.json\", types: {day: Date})\n",
        "import(\"data/dates.json\", types: {dya: Date})\n",
        "import(\"data/people.json\", types: {tags: Str})\n",
        "import(\"data/people.json\", types: {note: Int})\n",
        "import(\"data/nan.json\")\n",
        "import(\"data/comma.json\")\n",
        "import(\"data/open.json\")\n",
        "import(\"data/lone.json\")\n",
        "import(\"data/scalar.json\")\n",
        "import(\"data/numbers.json\")\n",
        "import(\"data/empty.json\")\n",
        "import(\"data/blank.json\")\n",
        "import(\"data/twice.json\")\n",
        "import(\"data/dotted.json\")\n",
        "import(\"data/bad_line.jsonl\")\n",
        "import(\"data/two.json\")\n",
        "import(\"data/latin.json\")\n",
        "import(\"data/latin.json\", encoding: \"latin1\").print()\n",
        "import(\"data/bom.json\").print()\n",
        "import(\"data/deep.json\")\n",
        "import(\"data/no_records.json\")\n",
        "import(\"data/people.json\", delim: \";\")\n",
        "import(\"data/people.json\", sheet: 1)\n",
        "import(\"data/people.json\", thousands: \",\")\n",
        "import(\"data/people.json\", columns: [id])\n",
        "import(\"zeff:sleep.json\", records: \"rows\").head(3).print()\n",
        // A declared type is applied to the numbers as the file writes them (step 55a3).
        "import(\"data/edges.json\", types: {wide: Str, big: Str}).print()\n",
        "import(\"data/edges.json\", types: {wide: Int})\n",
        "import(\"data/edges.json\", types: {big: Int})\n",
        "import(\"data/people.json\", types: {score: Int})\n",
        "import(\"data/edges.json\", types: {code: Int, wide: Float}).print()\n",
        // Declared `Float`, a number is the nearest Float, and one beyond a Float is Inf.
        "import(\"data/edges.json\", types: {big: Float}).print()\n",
        // One object is one record in a file named as JSON Lines, by its extension or by
        // `format:`, and under another name is refused as before (step 55a5; #450).
        "import(\"data/single.jsonl\").print()\n",
        "import(\"data/single.ndjson\").print()\n",
        "import(\"data/no_records.json\", format: \"jsonl\").print()\n",
        "import(\"data/single.jsonl\", format: \"json\").print()\n",
        "import(\"data/no_records.json\", format: \"json\")\n",
        "import(\"data/wrapped.jsonl\").print()\n",
        "import(\"data/wrapped.jsonl\", records: \"data.items\").print()\n",
        "import(\"data/wrapped.jsonl\", records: \"data.itms\")\n",
        "import(\"data/wrapped_twice.jsonl\").print()\n",
        "import(\"data/single.jsonl\", records: \"a\")\n",
        "import(\"data/scalar.jsonl\")\n",
        "import(\"data/one.json\", format: \"jsonl\").print()\n",
    ];
    let mut out = String::new();
    for script in scripts {
        let outcome = run_with(&files, script);
        out.push_str(&format!(
            "{script}---\n{}{}\n",
            outcome.output.stdout, outcome.output.stderr
        ));
    }
    insta::assert_snapshot!("every_message_of_a_json_file_that_is_read", out);
}
