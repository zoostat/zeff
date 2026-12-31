//! The messages and notes of `import` against R's `read.csv` (testing handbook, section 1.1;
//! release 0.11.0, step 17; open decisions #326 and #327): the files of
//! `tests/reference/r/import_codes.R`, read by Zeff, give the counts R gives. The cells read as
//! missing by the default codes, code by code; the rows and columns of a file whose first name
//! is empty, which R's `write.csv` writes from row names; the shape of a file separated by
//! spaces, read with `delim: " "` as the warning says; and the rows that hold the replacement
//! character. Every value is a count, so the comparison is exact.
//!
//! From step 55a4 it also holds the cells read as missing under codes that are long whole
//! numbers, beside whole numbers of the same Float, to what `read.csv` reads as missing.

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
    let spread = zeff_testkit::spread(&stdout);
    let lines: Vec<&str> = spread.iter().map(String::as_str).collect();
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

/// Where Zeff and `read.csv` part on a missing-value code, on purpose.
#[derive(Debug, PartialEq, Clone, Copy)]
enum Departure {
    /// `read.csv` compares a code with a cell as text, and keeps as a value a cell that
    /// writes the code's number another way: beside the code `-99` it reads `-99.0` and
    /// `-9.9e1` as the number -99. Zeff reads each as the code, since 0.1.0.
    WrittenAnotherWay,
}

/// The departure a cell is, if it is one: no code to the letter, and the number of a code.
fn departs(cell: &str, codes: &[&str]) -> Option<Departure> {
    let number = |text: &str| text.parse::<f64>().ok();
    let another_way = !codes.contains(&cell)
        && codes
            .iter()
            .any(|code| number(code).is_some() && number(code) == number(cell))
        && cell.contains(['.', 'e']);
    another_way.then_some(Departure::WrittenAnotherWay)
}

#[test]
fn a_long_whole_code_takes_the_cells_read_csv_takes() {
    let reference = r_reference();
    assert!(
        reference["reference"]["software"]
            .as_str()
            .unwrap()
            .starts_with("R version 4.6.0")
    );
    let case = &reference["long_codes"];
    let name = case["file"].as_str().unwrap();
    let codes: Vec<&str> = case["codes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|code| code.as_str().unwrap())
        .collect();
    let quoted: Vec<String> = codes.iter().map(|code| format!("\"{code}\"")).collect();
    let columns = case["columns"].as_array().unwrap();
    let names: Vec<&str> = columns
        .iter()
        .map(|column| column["name"].as_str().unwrap())
        .collect();
    let record = zeff_validation::check("import", REFERENCE, "long_codes.csv");
    let mut met = 0;
    // The columns as their values make them, as `read.csv` guesses them, and every column
    // read as text, as `colClasses = "character"` reads them.
    let declared: Vec<String> = names.iter().map(|name| format!("{name}: Str")).collect();
    for (types, theirs, how) in [
        (String::new(), "missing_as_guessed", "types guessed"),
        (
            format!("types: {{{}}}, ", declared.join(", ")),
            "missing_as_text",
            "read as text",
        ),
    ] {
        for column in columns {
            let variable = column["name"].as_str().unwrap();
            let (stdout, _) = read(
                name,
                &format!(
                    "import(\"data/{name}\", {types}na_values: [{}])",
                    quoted.join(", ")
                ),
                &format!("d.add(m = is_missing({variable}))[\"m\"]\n"),
            );
            let ours: Vec<bool> = zeff_testkit::spread(&stdout)
                .iter()
                .skip(1)
                .map(|line| line.parse().unwrap())
                .collect();
            let cells = column["cells"].as_array().unwrap();
            let theirs = column[theirs].as_array().unwrap();
            assert_eq!(ours.len(), theirs.len(), "{variable}");
            for (row, ((ours, theirs), cell)) in ours.iter().zip(theirs).zip(cells).enumerate() {
                let (theirs, cell) = (theirs.as_bool().unwrap(), cell.as_str().unwrap());
                let what = format!("{variable}, row {}, {how}", row + 1);
                match departs(cell, &codes) {
                    None => record.same(&what, ours, &theirs),
                    Some(Departure::WrittenAnotherWay) => {
                        met += 1;
                        assert!(*ours && !theirs, "{what}: {cell}");
                    }
                }
            }
        }
    }
    // The two cells that write -99 another way, in each of the two readings.
    assert_eq!(met, 4, "every departure is met");
    // The file's own cells, so that the test does not lean on R alone: the neighbours of
    // each long code keep their digits.
    let (stdout, _) = read(
        name,
        &format!(
            "import(\"data/{name}\", types: {{account: Str}}, na_values: [{}])",
            quoted.join(", ")
        ),
        "d[\"id\"]\nd[\"account\"]\n",
    );
    let spread = zeff_testkit::spread(&stdout);
    let lines: Vec<&str> = spread
        .iter()
        .map(String::as_str)
        .filter(|l| !l.starts_with("Column<"))
        .collect();
    assert_eq!(
        lines,
        [
            "9007199254740992",
            "NA",
            "9007199254740994",
            "-9007199254740993",
            "NA",
            "12345678901234567891",
            "NA",
            "12345678901234567168",
        ]
    );
    record.edge(
        "the code -99 beside cells written -99.0 and -9.9e1, which read.csv keeps as the number -99",
        "each is NA in Zeff, which compares a code with a cell as numbers, and a value in R, which compares them as text",
    );
}
