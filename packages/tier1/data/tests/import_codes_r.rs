//! The messages and notes of `import` against R's `read.csv` (testing handbook, section 1.1;
//! release 0.11.0, step 17; open decisions #326 and #327): the files of
//! `tests/reference/r/import_codes.R`, read by Zeff, give the counts R gives. The cells read as
//! missing by the default codes, code by code; the rows and columns of a file whose first name
//! is empty, which R's `write.csv` writes from row names; the shape of a file separated by
//! spaces, read with `delim: " "` as the warning says; and the rows that hold the replacement
//! character. Every value is a count, so the comparison is exact.

use serde_json::Value as Json;
use zeff_testkit::{root, run_with};

/// The reference file of this file, as the validation record names it.
const REFERENCE: &str = "r/import_codes.json";

fn r_reference() -> Json {
    let path = root().join("tests/reference/r/import_codes.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

/// A file of the reference, as the R script wrote it.
fn file(name: &str) -> Vec<u8> {
    let path = root().join("tests/reference/r/import_codes").join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// What a script that imports `name` from the reference prints, and its messages.
fn read(name: &str, call: &str, rest: &str) -> (String, String) {
    let bytes = file(name);
    let outcome = run_with(
        &[(&format!("data/{name}"), &bytes)],
        &format!("let d = {call}\n{rest}"),
    );
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    (outcome.output.stdout, outcome.output.stderr)
}

fn count(value: &Json) -> usize {
    value.as_u64().unwrap() as usize
}

#[test]
fn the_missing_codes_are_counted_as_r_counts_them() {
    let reference = r_reference();
    let codes = &reference["codes"];
    let name = codes["file"].as_str().unwrap();
    let columns = codes["columns"].as_array().unwrap();
    let checks: Vec<String> = columns
        .iter()
        .map(|c| format!("n_missing(d[\"{}\"])", c["name"].as_str().unwrap()))
        .collect();
    let (stdout, stderr) = read(
        name,
        &format!("import(\"data/{name}\")"),
        &format!("{}\n", checks.join("\n")),
    );
    let printed: Vec<usize> = stdout.lines().map(|l| l.parse().unwrap()).collect();
    let mut compared = 0;
    for (c, column) in columns.iter().enumerate() {
        let col = column["name"].as_str().unwrap();
        let missing = count(&column["missing"]);
        // The rows read as NA: R's `is.na` with the same three codes.
        assert_eq!(printed[c], missing, "{col}");
        // The note, code by code, as R counts the trimmed cells.
        let each: Vec<usize> = column["each"]
            .as_array()
            .unwrap()
            .iter()
            .map(count)
            .collect();
        let words = ["empty", "\"NA\"", "\".\""];
        let parts: Vec<String> = each
            .iter()
            .zip(words)
            .filter(|(n, _)| **n > 0)
            .map(|(n, word)| match (*n, word) {
                (1, "empty") => "1 empty cell".to_string(),
                (n, "empty") => format!("{n} empty cells"),
                (n, word) => format!("{n} {word}"),
            })
            .collect();
        let note = format!(
            "note: {missing} {} of {col} read as NA: {}",
            if missing == 1 { "value" } else { "values" },
            parts.join(", ")
        );
        if missing == 0 {
            assert!(
                !stderr.contains(&format!(" of {col} read as NA")),
                "{stderr}"
            );
        } else {
            assert!(stderr.contains(&note), "{note}\n{stderr}");
        }
        compared += 2;
    }
    zeff_validation::check("import", REFERENCE, "codes").agreed(
        "the cells of each column read as NA, and the count of each code in the note",
        compared,
    );
}

#[test]
fn a_file_with_row_names_is_read_with_the_shape_r_gives() {
    let reference = r_reference();
    let case = &reference["row_names"];
    let name = case["file"].as_str().unwrap();
    let (stdout, stderr) = read(
        name,
        &format!("import(\"data/{name}\")"),
        "d.n_rows()\nd.n_cols()\nd.variables()\n",
    );
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines[0], case["rows"].as_u64().unwrap().to_string());
    assert_eq!(lines[1], case["columns"].as_u64().unwrap().to_string());
    // R names the column `X`, Zeff `v1`, as `header: false` would; the others are the same.
    let r_names: Vec<&str> = case["names"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_str().unwrap())
        .collect();
    assert_eq!(r_names[0], "X");
    assert!(stdout.contains("v1"), "{stdout}");
    for other in &r_names[1..] {
        assert!(stdout.contains(other), "{other}: {stdout}");
    }
    assert!(
        stderr.contains("column 1 has no name in the file and is read as v1"),
        "{stderr}"
    );
    zeff_validation::check("import", REFERENCE, "row_names").agreed(
        "the rows and columns of a file written by write.csv with row names, and the names of the columns after the first",
        2 + r_names.len() - 1,
    );
}

#[test]
fn a_file_separated_by_spaces_is_warned_of_and_read_as_r_reads_it() {
    let reference = r_reference();
    let case = &reference["spaced"];
    let name = case["file"].as_str().unwrap();
    let (stdout, stderr) = read(name, &format!("import(\"data/{name}\")"), "d.n_cols()\n");
    assert_eq!(stdout, "1\n");
    assert!(stderr.contains("warning[W0603]"), "{stderr}");
    let (stdout, stderr) = read(
        name,
        &format!("import(\"data/{name}\", delim: \" \")"),
        "d.n_rows()\nd.n_cols()\n",
    );
    assert_eq!(
        stdout,
        format!("{}\n{}\n", count(&case["rows"]), count(&case["columns"]))
    );
    assert!(!stderr.contains("W0603"), "{stderr}");
    zeff_validation::check("import", REFERENCE, "spaced").agreed(
        "the rows and columns of a file separated by spaces, read with the delimiter the warning names, as read.table reads it",
        2,
    );
}

#[test]
fn the_rows_with_the_replacement_character_are_counted_as_r_counts_them() {
    let reference = r_reference();
    let case = &reference["replacement"];
    let name = case["file"].as_str().unwrap();
    let (_, stderr) = read(name, &format!("import(\"data/{name}\")"), "d.n_rows()\n");
    let (rows, first) = (count(&case["rows"]), count(&case["first"]));
    // The file has no line break inside a value, so the line is the row after the header.
    let expected = format!(
        "warning[W0604]: {rows} rows hold the replacement character U+FFFD, the first of them data row {first} (line {}) of the file",
        first + 1
    );
    assert!(stderr.contains(&expected), "{expected}\n{stderr}");
    zeff_validation::check("import", REFERENCE, "replacement")
        .agreed("the rows holding U+FFFD and the first of them", 2);
}
