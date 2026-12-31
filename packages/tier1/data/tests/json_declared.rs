//! What `types:` declares of the numbers of a JSON file (release 0.11.0, step 55a3; Language
//! Reference, section 6.1).
//!
//! A number of JSON is text, with as many digits as its writer chose, and a Float holds about
//! seventeen of them. Until this step a declared type was applied to the column the reader
//! had made, so a number went through a Float on its way to the type the script asked for.
//! Declared `Str`, the identifier `9007199254740993` beside one of twenty digits was read as
//! the text `9007199254740992`, and `1.50` as `1.5`. Declared `Int`, the same identifier
//! beside a number written `1.0` was read as the Int `9007199254740992`. Neither printed a
//! word. Now a variable declared `Str` holds each value as the file writes it, as a variable
//! of more than one kind always has and as a column of a CSV file declared `Str` does, and a
//! variable declared `Int` holds the whole number the digits of each number name, or is
//! refused at the first that names none.
//!
//! `jsonlite` reads whole numbers beyond R's integers as text with `bigint_as_char = TRUE`.
//! `tests/reference/r/json_read.R` describes `identifiers.json` read so, and the last test
//! but one holds `import` to it, naming the two places where `jsonlite` gives other text than
//! the file has.

use proptest::prelude::*;
use serde_json::Value as Json;
use zeff_testkit::{root, run_with};

/// The reference file of what `jsonlite` reads, as the validation record names it.
const REFERENCE: &str = "r/json_read.json";

/// What a script prints, each line a value: the script ends in a column, which prints its
/// heading and then a value a line.
fn column(files: &[(&str, &[u8])], script: &str) -> Vec<String> {
    let outcome = run_with(files, script);
    assert_eq!(outcome.exit_code, 0, "{script}\n{}", outcome.output.stderr);
    // The values the column holds, whatever the layout it prints in.
    let mut lines = zeff_testkit::spread(&outcome.output.stdout).into_iter();
    let heading = lines.next().unwrap_or_default();
    assert!(heading.starts_with("Column<"), "{script}\n{heading}");
    lines.collect()
}

/// The variables of the files below, each with its four values as JSON writes them.
const VARIABLES: [(&str, [&str; 4]); 7] = [
    (
        "id",
        [
            "12345678901234567890",
            "9007199254740993",
            "null",
            "18446744073709551617",
        ],
    ),
    ("rate", ["0.1234567890123456789", "1.50", "2.0", "0.10"]),
    ("power", ["1E3", "1e+3", "2.5E-3", "1000"]),
    ("zero", ["-0", "0", "-0.0", "0.00"]),
    ("huge", ["1e400", "-1E+400", "5e-324", "1e-400"]),
    ("flag", ["true", "false", "null", "true"]),
    ("label", ["\"007\"", "\"1.50\"", "\"x y\"", "null"]),
];

/// The value of a variable as text: what the file writes, `NA` for `null`, and text without
/// its quotes.
fn as_written(value: &str) -> String {
    match value {
        "null" => "NA".to_owned(),
        text => text.trim_matches('"').to_owned(),
    }
}

/// The four records, as a JSON file and as JSON Lines.
fn records() -> (String, String) {
    let records: Vec<String> = (0..4)
        .map(|row| {
            let fields: Vec<String> = VARIABLES
                .iter()
                .map(|(name, values)| format!("\"{name}\": {}", values[row]))
                .collect();
            format!("{{{}}}", fields.join(", "))
        })
        .collect();
    (
        format!("[\n  {}\n]\n", records.join(",\n  ")),
        records.join("\n") + "\n",
    )
}

/// `types:` declaring every variable `Str`.
fn all_text() -> String {
    let declared: Vec<String> = VARIABLES
        .iter()
        .map(|(name, _)| format!("{name}: Str"))
        .collect();
    format!("types: {{{}}}", declared.join(", "))
}

#[test]
fn a_value_declared_text_is_the_text_the_file_writes() {
    let (json, lines) = records();
    for (format, path, bytes) in [
        ("JSON", "data/v.json", json.as_bytes()),
        ("JSON Lines", "data/v.jsonl", lines.as_bytes()),
    ] {
        let files: &[(&str, &[u8])] = &[(path, bytes)];
        for (name, values) in VARIABLES {
            // Every variable declared, and this one alone: the same texts.
            for types in [all_text(), format!("types: {{{name}: Str}}")] {
                let got = column(files, &format!("import(\"{path}\", {types})[\"{name}\"]\n"));
                assert_eq!(got, values.map(as_written), "{format}, {name}, {types}");
            }
        }
        let edge = |case: &str, holds: &str| {
            zeff_validation::check(
                "import",
                zeff_validation::STORED,
                "numbers declared as text",
            )
            .on(format)
            .edge(case, holds);
        };
        edge(
            "identifiers of twenty digits declared `Str`, beside 9007199254740993, which no Float holds",
            "every digit the file has, in every row",
        );
        edge(
            "a decimal of nineteen digits, and 1.50, 2.0 and 0.10, declared `Str`",
            "each as the file writes it, with its zeros",
        );
        edge(
            "numbers written with an exponent, 1E3, 1e+3 and 2.5E-3, declared `Str`",
            "each as the file writes it",
        );
        edge(
            "zero written -0, 0, -0.0 and 0.00, declared `Str`",
            "each as the file writes it",
        );
        edge(
            "numbers beyond a Float, 1e400 and -1E+400, and below the smallest, 1e-400, declared `Str`",
            "each as the file writes it, where a Float would hold Inf, -Inf and 0",
        );
        edge(
            "true and false declared `Str`",
            "`true` and `false`, as the file writes them",
        );
    }
}

#[test]
fn undeclared_the_same_values_are_the_nearest_floats_and_the_note_names_the_remedy() {
    // What the declaration is for: undeclared, the identifiers are Floats, and the Float of
    // 9007199254740993 is its neighbour.
    let (json, _) = records();
    let files: &[(&str, &[u8])] = &[("data/v.json", json.as_bytes())];
    assert_eq!(
        column(
            files,
            "import(\"data/v.json\").add(t = to(id, Str))[\"t\"]\n"
        ),
        [
            "1.2345678901234567e19",
            "9007199254740992",
            "NA",
            "1.8446744073709552e19"
        ]
    );
    let outcome = run_with(files, "import(\"data/v.json\").select(id).print()\n");
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert!(
        outcome.output.stderr.contains(
            "`id` holds whole numbers beyond what an Int holds, and is read as Float, each the nearest number a Float holds. Declare it as Str with `types:` to keep every digit the file has"
        ),
        "{}",
        outcome.output.stderr
    );
    // Declared, there is nothing to say of the variable.
    let outcome = run_with(
        files,
        "import(\"data/v.json\", types: {id: Str, huge: Str}).select(id).print()\n",
    );
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    for word in ["beyond", "nearest", "Inf"] {
        assert!(
            !outcome.output.stderr.contains(word),
            "{word}: {}",
            outcome.output.stderr
        );
    }
}

#[test]
fn the_same_values_in_a_csv_file_declared_text_are_the_same_texts() {
    // A CSV cell is text already, and a column declared `Str` has always kept it. The two
    // readers now agree cell for cell.
    let (json, _) = records();
    let numbers: Vec<(&str, [&str; 4])> = VARIABLES
        .into_iter()
        .filter(|(name, _)| *name != "label")
        .collect();
    let mut csv = numbers
        .iter()
        .map(|(name, _)| *name)
        .collect::<Vec<_>>()
        .join(",");
    csv.push('\n');
    for row in 0..4 {
        let cells: Vec<&str> = numbers
            .iter()
            .map(|(_, values)| match values[row] {
                "null" => "",
                value => value,
            })
            .collect();
        csv.push_str(&cells.join(","));
        csv.push('\n');
    }
    let files: &[(&str, &[u8])] = &[
        ("data/v.json", json.as_bytes()),
        ("data/v.csv", csv.as_bytes()),
    ];
    let declared: Vec<String> = numbers
        .iter()
        .map(|(name, _)| format!("{name}: Str"))
        .collect();
    let types = format!("types: {{{}}}", declared.join(", "));
    for (name, values) in &numbers {
        let from_json = column(
            files,
            &format!("import(\"data/v.json\", {types})[\"{name}\"]\n"),
        );
        let from_csv = column(
            files,
            &format!("import(\"data/v.csv\", {types})[\"{name}\"]\n"),
        );
        assert_eq!(from_json, from_csv, "{name}");
        assert_eq!(from_csv, values.map(as_written), "{name}");
    }
    zeff_validation::check(
        "import",
        zeff_validation::STORED,
        "numbers declared as text",
    )
    .on("JSON")
    .edge(
        "the same numbers, with true and false, in a CSV file and in a JSON file, each variable declared `Str`",
        "the two files give the same text, cell for cell",
    );
}

#[test]
fn a_name_from_the_file_or_from_the_rule_declares_the_same_variable() {
    let file = b"[{\"Account ID\": 12345678901234567890, \"owner\": {\"id\": 9007199254740993, \"n\": 1.0}}, {\"Account ID\": 1.50, \"owner\": {\"id\": 18446744073709551617, \"n\": 9007199254740993}}]\n";
    let files: &[(&str, &[u8])] = &[("data/n.json", file)];
    // By the names the file has, a key with a space and a key inside an object.
    let by_file =
        "import(\"data/n.json\", types: {`Account ID`: Str, `owner.id`: Str, `owner.n`: Int})";
    assert_eq!(
        column(files, &format!("{by_file}[\"Account ID\"]\n")),
        ["12345678901234567890", "1.50"]
    );
    assert_eq!(
        column(files, &format!("{by_file}[\"owner.id\"]\n")),
        ["9007199254740993", "18446744073709551617"]
    );
    assert_eq!(
        column(files, &format!("{by_file}[\"owner.n\"]\n")),
        ["1", "9007199254740993"]
    );
    // By the names the file has, where `names: snake` gives the frame other names.
    let by_file_renamed = "import(\"data/n.json\", names: snake, types: {`Account ID`: Str, `owner.id`: Str, `owner.n`: Int})";
    assert_eq!(
        column(files, &format!("{by_file_renamed}[\"account_id\"]\n")),
        ["12345678901234567890", "1.50"]
    );
    assert_eq!(
        column(files, &format!("{by_file_renamed}[\"owner_id\"]\n")),
        ["9007199254740993", "18446744073709551617"]
    );
    assert_eq!(
        column(files, &format!("{by_file_renamed}[\"owner_n\"]\n")),
        ["1", "9007199254740993"]
    );
    // By the names `names: snake` gives them.
    let by_rule = "import(\"data/n.json\", names: snake, types: {account_id: Str, owner_id: Str, owner_n: Int})";
    assert_eq!(
        column(files, &format!("{by_rule}[\"account_id\"]\n")),
        ["12345678901234567890", "1.50"]
    );
    assert_eq!(
        column(files, &format!("{by_rule}[\"owner_id\"]\n")),
        ["9007199254740993", "18446744073709551617"]
    );
    assert_eq!(
        column(files, &format!("{by_rule}[\"owner_n\"]\n")),
        ["1", "9007199254740993"]
    );
    zeff_validation::check(
        "import",
        zeff_validation::STORED,
        "numbers declared as text",
    )
    .on("JSON")
    .edge(
        "a variable declared by the name the file gives it, with a space or inside an object, and by the name `names: snake` gives it",
        "the same variable, read from the file's own digits either way",
    );
}

#[test]
fn a_missing_code_is_taken_out_of_a_variable_declared_text() {
    let file = b"[{\"id\": 12345678901234567890}, {\"id\": -99}, {\"id\": -99.0}, {\"id\": \"-99\"}, {\"id\": 99}]\n";
    assert_eq!(
        column(
            &[("data/c.json", file)],
            "import(\"data/c.json\", types: {id: Str}, na_values: [-99])[\"id\"]\n"
        ),
        ["12345678901234567890", "NA", "NA", "NA", "99"]
    );
}

/// Variables of whole numbers, each with its four values as JSON writes them and the whole
/// numbers they name.
const WHOLE: [(&str, [&str; 4], [&str; 4]); 3] = [
    (
        "account",
        ["9007199254740993", "1.0", "3", "1e3"],
        ["9007199254740993", "1", "3", "1000"],
    ),
    (
        "moved",
        [
            "9007199254740993.0",
            "900719925474099.3e1",
            "-0",
            "9.223372036854775807e18",
        ],
        [
            "9007199254740993",
            "9007199254740993",
            "0",
            "9223372036854775807",
        ],
    ),
    (
        "least",
        ["-9223372036854775808", "null", "0.0", "10e-1"],
        ["-9223372036854775808", "NA", "0", "1"],
    ),
];

#[test]
fn a_whole_number_declared_int_is_read_from_its_digits() {
    let records: Vec<String> = (0..4)
        .map(|row| {
            let fields: Vec<String> = WHOLE
                .iter()
                .map(|(name, values, _)| format!("\"{name}\": {}", values[row]))
                .collect();
            format!("{{{}}}", fields.join(", "))
        })
        .collect();
    let json = format!("[{}]\n", records.join(", "));
    let lines = records.join("\n") + "\n";
    for (format, path, bytes) in [
        ("JSON", "data/w.json", json.as_bytes()),
        ("JSON Lines", "data/w.jsonl", lines.as_bytes()),
    ] {
        let files: &[(&str, &[u8])] = &[(path, bytes)];
        for (name, _, whole) in WHOLE {
            let got = column(
                files,
                &format!("import(\"{path}\", types: {{{name}: Int}})[\"{name}\"]\n"),
            );
            assert_eq!(got, whole, "{format}, {name}");
        }
        // Undeclared, `account` is a Float, since two of its numbers are not written whole,
        // and the Int made of that Float afterwards is the neighbour of the first.
        assert_eq!(
            column(
                files,
                &format!("import(\"{path}\").add(t = to(account, Int))[\"t\"]\n"),
            ),
            ["9007199254740992", "1", "3", "1000"],
            "{format}"
        );
        let edge = |case: &str, holds: &str| {
            zeff_validation::check(
                "import",
                zeff_validation::STORED,
                "whole numbers declared Int",
            )
            .on(format)
            .edge(case, holds);
        };
        edge(
            "9007199254740993 declared `Int`, beside 1.0 and 1e3, which make the variable a Float when it is not declared",
            "9007199254740993, 1 and 1000, each the whole number its digits name",
        );
        edge(
            "whole numbers written with a point or an exponent, 9007199254740993.0, 900719925474099.3e1 and 9.223372036854775807e18, declared `Int`",
            "each the whole number its digits name, to the last digit",
        );
        edge(
            "the least Int, -9223372036854775808, and zero written -0 and 0.0, declared `Int`",
            "the least Int, and 0",
        );
    }
}

#[test]
fn a_number_that_is_no_whole_number_an_int_holds_is_refused_as_the_file_writes_it() {
    for (value, message, help) in [
        (
            "2.50",
            "record 2 of `data/r.json` holds 2.50 in k, which is not a whole number",
            "declare another type for k",
        ),
        (
            "1e-1",
            "record 2 of `data/r.json` holds 1e-1 in k, which is not a whole number",
            "declare another type for k",
        ),
        (
            "12345678901234567890",
            "record 2 of `data/r.json` holds 12345678901234567890 in k, which is beyond what an Int holds",
            "declare k as Str to keep every digit the file has, or as Float for the nearest number a Float holds",
        ),
        (
            "9223372036854775808",
            "record 2 of `data/r.json` holds 9223372036854775808 in k, which is beyond what an Int holds",
            "declare k as Str to keep every digit the file has, or as Float for the nearest number a Float holds",
        ),
        (
            "1e400",
            "record 2 of `data/r.json` holds 1e400 in k, which is beyond what an Int holds",
            "declare k as Str to keep every digit the file has, or as Float for the nearest number a Float holds",
        ),
    ] {
        let file = format!("[{{\"k\": 9007199254740993}}, {{\"k\": {value}}}, {{\"k\": 0.5}}]\n");
        let outcome = run_with(
            &[("data/r.json", file.as_bytes())],
            "import(\"data/r.json\", types: {k: Int})\n",
        );
        assert_ne!(outcome.exit_code, 0, "{value}");
        let stderr = &outcome.output.stderr;
        assert!(stderr.contains("error[Z0606]"), "{value}: {stderr}");
        assert!(stderr.contains(message), "{value}: {stderr}");
        assert!(stderr.contains(help), "{value}: {stderr}");
    }
    zeff_validation::check(
        "import",
        zeff_validation::STORED,
        "whole numbers declared Int",
    )
    .on("JSON")
    .edge(
        "a variable declared `Int` that holds 2.50, 1e-1, a number of twenty digits, 9223372036854775808 or 1e400",
        "refused (Z0606) at the first such number, named as the file writes it, and never rounded",
    );
}

fn r_reference() -> Json {
    let path = root().join("tests/reference/r/json_read.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

/// R's texts of a variable of the description, `NA` for a missing value.
fn r_texts(described: &Json, name: &str) -> Vec<String> {
    described["variables"][name]["values"]
        .as_array()
        .unwrap_or_else(|| panic!("no variable {name} in the reference"))
        .iter()
        .map(|value| value.as_str().unwrap_or("NA").to_owned())
        .collect()
}

/// Where `jsonlite` gives other text than the file has, on purpose of its own.
#[derive(Debug, PartialEq, Clone, Copy)]
enum Departure {
    /// A whole number beyond 64 bits: `jsonlite` reads it as a double and writes the double
    /// out, every digit of it, which are not the digits of the file. Zeff keeps the file's.
    BeyondSixtyFourBits,
    /// A number written with a point or an exponent among long whole numbers: `jsonlite`
    /// writes it anew, `1.0` as `1` and `1e3` as `1000`. Zeff keeps the file's text.
    WrittenAnew,
}

fn departs(variable: &str, row: usize) -> Option<Departure> {
    match (variable, row) {
        ("id", 0 | 3) => Some(Departure::BeyondSixtyFourBits),
        ("account", 1 | 3) => Some(Departure::WrittenAnew),
        _ => None,
    }
}

#[test]
fn long_identifiers_are_read_as_jsonlite_reads_them_as_text_but_where_named() {
    let r = r_reference();
    assert!(
        r["reference"]["software"]
            .as_str()
            .unwrap()
            .starts_with("R version 4.6.0")
    );
    assert_eq!(r["reference"]["jsonlite"], "2.0.0");
    let described = &r["identifiers_as_text"];
    assert_eq!(described["rows"], 4);
    // With `bigint_as_char`, the four variables of long whole numbers are text in R. The
    // prices stay numbers: `jsonlite` has no way to read 1.50 as text.
    for (name, class) in [
        ("id", "character"),
        ("snowflake", "character"),
        ("edge", "character"),
        ("account", "character"),
        ("price", "numeric"),
        ("label", "character"),
    ] {
        assert_eq!(described["variables"][name]["class"], class, "{name}");
    }
    let path = root().join("tests/reference/json/identifiers.json");
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let files: &[(&str, &[u8])] = &[("data/identifiers.json", &bytes)];
    let record = zeff_validation::check(
        "import",
        REFERENCE,
        "identifiers.json, whole numbers read as text",
    );
    let mut met = Vec::new();
    for name in ["id", "snowflake", "edge", "account"] {
        let ours = column(
            files,
            &format!("import(\"data/identifiers.json\", types: {{{name}: Str}})[\"{name}\"]\n"),
        );
        let theirs = r_texts(described, name);
        assert_eq!(ours.len(), theirs.len(), "{name}");
        for (row, (ours, theirs)) in ours.iter().zip(&theirs).enumerate() {
            let what = format!("{name}, row {}, declared Str", row + 1);
            match departs(name, row) {
                None => record.same(&what, ours.as_str(), theirs.as_str()),
                Some(departure) => {
                    met.push(departure);
                    assert_ne!(ours, theirs, "{what}");
                    let (our_double, their_double): (f64, f64) =
                        (ours.parse().unwrap(), theirs.parse().unwrap());
                    assert_eq!(our_double.to_bits(), their_double.to_bits(), "{what}");
                    if departure == Departure::BeyondSixtyFourBits {
                        // R's text is the double nearest the file's number, written out.
                        assert_eq!(format!("{our_double:.0}"), *theirs, "{what}");
                    }
                }
            }
        }
    }
    met.dedup();
    assert_eq!(
        met,
        [Departure::BeyondSixtyFourBits, Departure::WrittenAnew],
        "every departure is met"
    );
    // The file's own text, so that the test does not lean on R alone.
    assert_eq!(
        column(
            files,
            "import(\"data/identifiers.json\", types: {id: Str})[\"id\"]\n"
        ),
        [
            "12345678901234567890",
            "9007199254740993",
            "NA",
            "18446744073709551617"
        ]
    );
    assert_eq!(
        column(
            files,
            "import(\"data/identifiers.json\", types: {account: Str})[\"account\"]\n"
        ),
        ["9007199254740993", "1.0", "3", "1e3"]
    );
    zeff_validation::check("import", REFERENCE, "edge cases").edge(
        "a whole number beyond 64 bits declared `Str`, where jsonlite with bigint_as_char writes out the nearest double, 12345678901234567168 for 12345678901234567890",
        "the digits the file has, which name the same double",
    );
    zeff_validation::check("import", REFERENCE, "edge cases").edge(
        "1.0 and 1e3 among long whole numbers declared `Str`, where jsonlite with bigint_as_char writes 1 and 1000",
        "the text the file has, 1.0 and 1e3",
    );
    // Declared `Int`, each value is the whole number R's text names, the last of them 1000
    // for the file's 1e3.
    let record = zeff_validation::check(
        "import",
        REFERENCE,
        "identifiers.json, whole numbers declared Int",
    );
    for name in ["snowflake", "edge", "account"] {
        let ours = column(
            files,
            &format!("import(\"data/identifiers.json\", types: {{{name}: Int}})[\"{name}\"]\n"),
        );
        let theirs = r_texts(described, name);
        assert_eq!(ours.len(), theirs.len(), "{name}");
        for (row, (ours, theirs)) in ours.iter().zip(&theirs).enumerate() {
            record.same(
                &format!("{name}, row {}, declared Int", row + 1),
                ours.as_str(),
                theirs.as_str(),
            );
        }
    }
}

fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(12)))]

    /// Identifiers of any length keep every digit when their variable is declared `Str`, in
    /// a JSON file, in JSON Lines and in a CSV file alike, and those an Int holds keep every
    /// digit declared `Int`.
    #[test]
    fn identifiers_keep_every_digit_under_a_declared_type(
        ids in prop::collection::vec(any::<i64>(), 2..6),
        long in "[1-9][0-9]{19,29}",
    ) {
        let digits: Vec<String> = ids.iter().map(i64::to_string).collect();
        let mut longs = digits.clone();
        longs[0] = long;
        let records: Vec<String> = digits
            .iter()
            .zip(&longs)
            .map(|(id, long)| format!("{{\"id\": {id}, \"long\": {long}}}"))
            .collect();
        let json = format!("[{}]\n", records.join(", "));
        let lines = records.join("\n") + "\n";
        let rows: Vec<String> = digits.iter().zip(&longs).map(|(id, long)| format!("{id},{long}")).collect();
        let csv = format!("id,long\n{}\n", rows.join("\n"));
        for (path, bytes) in [
            ("data/p.json", json.as_bytes()),
            ("data/p.jsonl", lines.as_bytes()),
            ("data/p.csv", csv.as_bytes()),
        ] {
            let files: &[(&str, &[u8])] = &[(path, bytes)];
            let text = column(
                files,
                &format!("import(\"{path}\", types: {{id: Str, long: Str}})[\"long\"]\n"),
            );
            prop_assert_eq!(&text, &longs, "{}", path);
            let whole = column(
                files,
                &format!("import(\"{path}\", types: {{id: Int, long: Str}})[\"id\"]\n"),
            );
            prop_assert_eq!(&whole, &digits, "{}", path);
        }
    }
}
