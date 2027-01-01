//! Text files that end with the Ctrl-Z characters of DOS, against R's `fread` (testing
//! handbook, section 1.1; release 0.12.0, step 12c; open decision #492): the files of
//! `tests/reference/r/import_text_end.R`, read by Zeff, give the names, the count of rows, the
//! sums and the text that `data.table::fread` gives, which passes over every Ctrl-Z that ends
//! a file. Every value is text or a whole number, so the comparison is exact.

use serde_json::Value as Json;
use zeff_columns::{ColumnType, Value as Cell};
use zeff_data::csv::{CsvOptions, csv_schema, read_csv};
use zeff_data::reader::not_text;
use zeff_testkit::{root, run_with};

/// The reference file of this file, as the validation record names it.
const REFERENCE: &str = "r/import_text_end.json";

fn r_reference() -> Json {
    let path = root().join("tests/reference/r/import_text_end.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

/// A file of the reference, as the R script wrote it.
fn file(name: &str) -> Vec<u8> {
    let path = root().join("tests/reference/r/import_text_end").join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The note of `ended` Ctrl-Z characters passed over.
fn note(ended: u64) -> String {
    match ended {
        1 => "the file ends with a Ctrl-Z character, which ends a text file of DOS and is not read"
            .to_string(),
        n => format!(
            "the file ends with {n} Ctrl-Z characters, which end a text file of DOS and are not read"
        ),
    }
}

#[test]
fn a_file_that_ends_with_ctrl_z_reads_as_fread_reads_it() {
    let reference = r_reference();
    let files = reference["files"].as_array().unwrap();
    assert_eq!(files.len(), 7);
    for theirs in files {
        let name = theirs["file"].as_str().unwrap();
        let ended = theirs["ended"].as_u64().unwrap();
        let bytes = file(name);
        // The file ends with as many Ctrl-Z characters as the script says it wrote, and is
        // text by the rule of open decision #464.
        let closing = bytes.iter().rev().take_while(|&&b| b == 0x1A).count() as u64;
        assert_eq!(closing, ended, "{name}");
        assert_eq!(not_text(&bytes), None, "{name}");

        let read = read_csv(&bytes, &CsvOptions::default()).unwrap();
        let mut compared = 0;
        let names: Vec<&str> = read.table.columns().map(|(n, _)| n.as_str()).collect();
        let their_names: Vec<&str> = theirs["names"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_str().unwrap())
            .collect();
        assert_eq!(names, their_names, "{name}");
        compared += names.len();
        assert_eq!(
            read.table.rows() as u64,
            theirs["rows"].as_u64().unwrap(),
            "{name}"
        );
        compared += 1;
        for column in ["id", "wage"] {
            let values = read.table.column(column).unwrap();
            assert_eq!(values.ty(), ColumnType::Int, "{name} {column}");
            let sum: i64 = (0..values.len())
                .map(|row| match values.get(row) {
                    Some(Cell::Int(v)) => v,
                    other => panic!("{name} {column}, row {}: {other:?}", row + 1),
                })
                .sum();
            assert_eq!(sum, theirs[column].as_i64().unwrap(), "{name} {column}");
            compared += 1;
        }
        let firm = read.table.column("firm").unwrap();
        let firms: Vec<String> = (0..firm.len())
            .map(|row| match firm.get(row) {
                Some(Cell::Str(text)) => text.to_string(),
                other => panic!("{name} firm, row {}: {other:?}", row + 1),
            })
            .collect();
        let their_firms: Vec<&str> = theirs["firm"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_str().unwrap())
            .collect();
        assert_eq!(firms, their_firms, "{name}");
        compared += firms.len();

        // What is said: one note where the file ended with Ctrl-Z, and nothing otherwise.
        let said: Vec<String> = read.messages.iter().map(|m| m.message.clone()).collect();
        let expected: Vec<String> = if ended > 0 {
            vec![note(ended)]
        } else {
            Vec::new()
        };
        assert_eq!(said, expected, "{name}");
        // The reading that stops at the names and types says the same.
        let (schema, messages) = csv_schema(&bytes, &CsvOptions::default()).unwrap();
        assert_eq!(
            schema.names.iter().map(String::as_str).collect::<Vec<_>>(),
            their_names,
            "{name}"
        );
        let said: Vec<String> = messages.iter().map(|m| m.message.clone()).collect();
        assert_eq!(said, expected, "{name}");

        zeff_validation::check("import", REFERENCE, name).agreed(
            "a text file that ends with the Ctrl-Z characters of DOS, as fread reads it: the names, the count of rows, the sum of each whole-number column and each text",
            compared,
        );
    }
}

/// The same files through `import`, in a script: each gives the mean of the plain file, and
/// the note of the characters passed over.
#[test]
fn import_reads_each_file_that_ends_with_ctrl_z() {
    let reference = r_reference();
    let files = reference["files"].as_array().unwrap();
    let owned: Vec<(String, Vec<u8>, u64)> = files
        .iter()
        .map(|f| {
            let name = f["file"].as_str().unwrap();
            (
                format!("data/{name}"),
                file(name),
                f["ended"].as_u64().unwrap(),
            )
        })
        .collect();
    let given: Vec<(&str, &[u8])> = owned
        .iter()
        .map(|(path, bytes, _)| (path.as_str(), bytes.as_slice()))
        .collect();
    for (path, _, ended) in &owned {
        let outcome = run_with(
            &given,
            &format!("let d = import(\"{path}\")\nd.n_rows()\nd.sum(wage)\nd.values(firm)\n"),
        );
        assert_eq!(outcome.exit_code, 0, "{path}{}", outcome.output.stderr);
        assert_eq!(
            outcome.output.stdout,
            "3\n775\nColumn<Str>: 3 values\n[1] \"north\"  \"south\"  \"east\"\n",
            "{path}"
        );
        let noted = outcome.output.stderr.matches("Ctrl-Z").count();
        assert_eq!(
            noted,
            usize::from(*ended > 0),
            "{path}{}",
            outcome.output.stderr
        );
        if *ended > 0 {
            assert!(
                outcome
                    .output
                    .stderr
                    .contains(&format!("note: {} (line 1)\n", note(*ended))),
                "{path}{}",
                outcome.output.stderr
            );
        }
    }
}
