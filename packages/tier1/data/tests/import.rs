//! `import`: the format note of section 6.1, the reference on every dataset through the function,
//! the edge-case datasets with the outcome each must give, every option, the path rules, a
//! property on random tables, and a snapshot of every message the function can give.
//!
//! What is compared with the reference file, what a stored output holds and what is asserted
//! at a boundary is entered in the validation record as it is asserted (release 0.10.0, step
//! 45). The fields of a file against Python's `csv` module are entered by `csv.rs`.

use proptest::prelude::*;
use zeff_core::display::format_float;
use zeff_diagnostics::count;
use zeff_testkit::{Accuracy, assert_prints, reference, root, run, run_with};

/// The reference file of this file, as the validation record names it.
const REFERENCE: &str = "functions.json";

/// An edge case of `import`, entered under `dataset`: one of the edge-case files, or
/// "edge cases".
fn edge(dataset: &str, case: &str, outcome: &str) {
    zeff_validation::check("import", REFERENCE, dataset).edge(case, outcome);
}

/// Exit code, standard output and messages of a script run in the project of every dataset.
fn go(script: &str) -> (i32, String, String) {
    let outcome = run(script);
    (
        outcome.exit_code,
        outcome.output.stdout,
        outcome.output.stderr,
    )
}

/// The same, with files added to the project.
fn go_with(files: &[(&str, &[u8])], script: &str) -> (i32, String, String) {
    let outcome = run_with(files, script);
    (
        outcome.exit_code,
        outcome.output.stdout,
        outcome.output.stderr,
    )
}

/// The messages without the one note every import prints.
fn without_format_notes(stderr: &str) -> String {
    stderr
        .lines()
        .filter(|l| !(l.contains(" read as ") && l.contains(", types guessed. ")))
        .map(|l| format!("{l}\n"))
        .collect()
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{} {}", count(n as u64), if n == 1 { one } else { many })
}

/// The note of section 6.1 for a CSV file of `rows` rows and `cols` variables.
fn format_note(path: &str, rows: usize, cols: usize, line: usize) -> String {
    format!(
        "note: {path} read as CSV: {} × {}, types guessed. CSV carries no labels, value labels or categories (line {line})\n",
        plural(rows, "row", "rows"),
        plural(cols, "variable", "variables")
    )
}

/// What `n_rows()` and `n_cols()` print, one under the other.
fn shape(rows: usize, cols: usize) -> String {
    format!("{rows}\n{cols}\n")
}

// ----- the reference: every dataset through the function -----

#[test]
fn every_dataset_imports_and_the_note_gives_its_rows_and_variables() {
    let reference = reference();
    assert!(reference.datasets.len() >= 2, "the handbook asks for two");
    for (name, dataset) in &reference.datasets {
        let file = root().join(&dataset.file);
        let text = std::fs::read_to_string(&file).unwrap();
        let cols = text.lines().next().unwrap().split(',').count();
        let script = format!(
            "let d = {}\nd.n_rows()\nd.n_cols()\n",
            dataset.import_call("")
        );
        let (code, stdout, stderr) = go(&script);
        assert_eq!(code, 0, "{name}:\n{stderr}");
        assert_eq!(stdout, shape(dataset.rows, cols), "{name}");
        assert!(
            stderr.starts_with(&format_note(&dataset.script_path(), dataset.rows, cols, 1)),
            "{name}: the format note comes first:\n{stderr}"
        );
        // For the validation record: the rows are the reference's, and so is each mean below.
        let mut compared = 1;
        // The reference means through `import` itself, for every numeric column a script can name.
        for (column, stats) in &dataset.columns {
            let Some(written) = zeff_testkit::in_code(column) else {
                continue;
            };
            // A column with no value is text at import; the reference declares it Float.
            let types = if stats.n == 0 {
                format!(", types: {{{written}: Float}}")
            } else {
                String::new()
            };
            let script = format!(
                "let d = {}\nd.mean({written})\n",
                dataset.import_call(&types)
            );
            let outcome = run(&script);
            assert_eq!(
                outcome.exit_code, 0,
                "{name}.{column}:\n{}",
                outcome.output.stderr
            );
            assert_prints(
                &format!("mean of {name}.{column} after import"),
                &outcome.output.statements[1].stdout,
                &stats.mean,
                Accuracy::ClosedForm,
            );
            compared += 1;
        }
        zeff_validation::check("import", REFERENCE, name).agreed(
            "the rows of the file, and the mean of every numeric column after import, as printed",
            compared,
        );
    }
}

#[test]
fn the_note_prints_once_per_import_under_the_statement_that_imports() {
    let (code, stdout, stderr) = go("print(import(\"data/wages.csv\"))\n");
    assert_eq!(code, 0, "{stderr}");
    insta::assert_snapshot!("printed_import", stdout);
    // With the count of the empty cell (open decision #326, item 5).
    assert_eq!(
        stderr,
        format!(
            "{}note: 1 value of hours read as NA: 1 empty cell (line 1)\n",
            format_note("data/wages.csv", 3, 4, 1)
        )
    );
    // For the validation record: the frame as printed, and the note that every import of a
    // CSV file prints, are the engine's own words, held character for character.
    zeff_validation::check("import", zeff_validation::STORED, "wages").agreed(
        "the imported frame as printed, and the format note of section 6.1",
        2,
    );
    // The same file read twice is two imports and two notes; a bound frame used twice is one.
    let (_, _, stderr) = go(
        "import(\"data/wages.csv\").mean(wage)\nlet w = import(\"data/wages.csv\")\nw.mean(wage)\nw.mean(id)\n",
    );
    assert_eq!(
        stderr,
        format!(
            "{}note: 1 value of hours read as NA: 1 empty cell (line 1)\n{}note: 1 value of hours read as NA: 1 empty cell (line 2)\n",
            format_note("data/wages.csv", 3, 4, 1),
            format_note("data/wages.csv", 3, 4, 2)
        )
    );
}

// ----- the edge-case datasets -----

#[test]
fn a_file_of_one_row_and_a_file_of_none() {
    let (code, stdout, stderr) = go(
        "let d = import(\"data/one_row.csv\")\nd.n_rows()\nd.n_cols()\nd.mean(x)\nd.mean(flag)\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, format!("{}42\n1\n", shape(1, 3)));
    assert_eq!(stderr, format_note("data/one_row.csv", 1, 3, 1));
    edge(
        "one_row",
        "a file of one row",
        "a frame of one row and three variables, with the format note alone",
    );
    // A header alone is a frame of no rows; its columns have no values to type, so they are text.
    let (code, stdout, stderr) =
        go("let d = import(\"data/empty.csv\")\nd.n_rows()\nd.n_cols()\nd.mean(x)\n");
    assert_eq!(code, 1);
    assert_eq!(stdout, shape(0, 2));
    assert!(
        without_format_notes(&stderr)
            .starts_with("error[Z0401]: `mean` needs a Bool, Int or Float, but `x` is Str"),
        "{stderr}"
    );
    edge(
        "empty",
        "a file with a header and no rows",
        "a frame of no rows and two variables, which are Str for want of a value to guess a type from",
    );
    insta::assert_snapshot!("empty_file", stderr);
}

#[test]
fn a_file_whose_columns_hold_only_missing_values() {
    let (code, stdout, stderr) =
        go("let d = import(\"data/all_na.csv\")\nd.n_rows()\nd.n_cols()\nd.mean(y)\n");
    assert_eq!(code, 1);
    assert_eq!(stdout, shape(3, 3));
    // Each code is counted, column by column (open decision #326, item 5).
    assert!(
        without_format_notes(&stderr).starts_with(concat!(
            "note: 3 values of x read as NA: 1 empty cell, 1 \"NA\", 1 \".\" (line 1)\n",
            "note: 3 values of y read as NA: 1 empty cell, 2 \"NA\" (line 1)\n",
            "note: 3 values of z read as NA: 1 empty cell, 2 \".\" (line 1)\n",
            // A column with no value in any row stays Str, and a note says so (#458).
            "note: 3 columns read as Str, as they hold no value in any row: x, y and z (line 1)\n",
            "error[Z0401]: `mean` needs a Bool, Int or Float, but `y` is Str"
        )),
        "{stderr}"
    );
    // Declared Float, the column reads and its mean is NA with the warning.
    let (code, stdout, stderr) =
        go("let d = import(\"data/all_na.csv\", types: {y: Float})\nd.mean(y)\n");
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, "NA\n");
    assert_eq!(
        without_format_notes(&stderr),
        concat!(
            "note: 3 values of x read as NA: 1 empty cell, 1 \"NA\", 1 \".\" (line 1)\n",
            "note: 3 values of y read as NA: 1 empty cell, 2 \"NA\" (line 1)\n",
            "note: 3 values of z read as NA: 1 empty cell, 2 \".\" (line 1)\n",
            "note: 2 columns read as Str, as they hold no value in any row: x and z (line 1)\n",
            "warning[W0201]: all 3 rows have NA in y: the result is NA (line 2)\n"
        )
    );
    edge(
        "all_na",
        "every value missing (empty, NA and .)",
        "three rows, with a note counting each missing code in each column; y is Str, and declared Float by `types:` its mean is NA, with W0201",
    );
}

/// A file of `rows` rows: the row number, a price that begins at data row 1,201, a time of
/// sale that begins at row 1,101, a column with no value, and a town in every row.
fn late_file(rows: usize, change: impl Fn(usize) -> Option<&'static str>) -> String {
    let mut text = String::from("id,price,sold,bids,town\n");
    for row in 1..=rows {
        let price = match change(row) {
            Some(other) => other.to_string(),
            None if row > 1_200 => format!("{}", row * 5),
            None => String::new(),
        };
        let sold = if row > 1_100 {
            format!("2026-03-{:02}T14:{:02}:00", row % 28 + 1, row % 60)
        } else {
            "NA".to_string()
        };
        let town = ["Leeds", "York", "Hull"][row % 3];
        text.push_str(&format!("{row},{price},{sold},,{town}\n"));
    }
    text
}

/// A column with no value in its first 1,000 rows is guessed from its first 1,000 values, and
/// a note names the column and the row of its first value (open decision #458). At 0.11.0
/// such a column was text, with no note, and the fault showed only where a mean was asked.
#[test]
fn a_column_with_no_value_in_its_first_rows_is_guessed_from_its_values() {
    let text = late_file(1_500, |_| None);
    let files: [(&str, &[u8]); 1] = [("data/sales.csv", text.as_bytes())];
    let (code, stdout, stderr) = go_with(
        &files,
        "let d = import(\"data/sales.csv\")\nd.describe()\nd.mean(price)\nd.min(sold)\nn_missing(d[\"bids\"])\n",
    );
    assert_eq!(code, 0, "{stderr}");
    // The mean of the 300 prices, 5 times the mean of the rows 1,201 to 1,500.
    assert!(stdout.contains("\n6752.5\n"), "{stdout}");
    insta::assert_snapshot!("late_columns", format!("{stdout}---\n{stderr}"));

    // Declared, a column is not guessed, and nothing is said of where its values begin; its
    // values are the values the guess read.
    let (code, declared, stderr) = go_with(
        &files,
        "let d = import(\"data/sales.csv\", types: {price: Int, sold: DateTime, bids: Str})\nd.describe()\nd.mean(price)\nd.min(sold)\nn_missing(d[\"bids\"])\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(declared, stdout);
    assert!(!stderr.contains("hold no value"), "{stderr}");
    assert!(!stderr.contains("holds no value"), "{stderr}");

    // Text among the first 1,000 values makes the column text, and the refusal of a mean
    // does not say that its values read as numbers, since one does not.
    let text = late_file(1_500, |row| (row == 1_400).then_some("withdrawn"));
    let files: [(&str, &[u8]); 1] = [("data/sales.csv", text.as_bytes())];
    let (code, _, stderr) = go_with(
        &files,
        "let d = import(\"data/sales.csv\")\nd.mean(price)\n",
    );
    assert_eq!(code, 1);
    assert!(
        stderr.contains("note: price read as Str: its first 1,000 rows hold no value, and its type is guessed from the values that begin at data row 1,201 (line 1,202) (line 1)\n"),
        "{stderr}"
    );
    assert!(!stderr.contains("reads as a number"), "{stderr}");

    // Text after the first 1,000 values stops the import, as text after the first 1,000
    // rows of any column does, and the message says what the type was guessed from.
    let text = late_file(2_300, |row| (row == 2_250).then_some("withdrawn"));
    let files: [(&str, &[u8]); 1] = [("data/sales.csv", text.as_bytes())];
    let (code, stdout, stderr) = go_with(
        &files,
        "let d = import(\"data/sales.csv\")\nd.mean(price)\n",
    );
    assert_eq!(code, 1);
    assert_eq!(stdout, "");
    insta::assert_snapshot!("text_after_the_values_of_a_late_column", stderr);
    // A decimal there makes the column Float from its row on, with the note of any column.
    let text = late_file(2_300, |row| (row == 2_250).then_some("99.5"));
    let files: [(&str, &[u8]); 1] = [("data/sales.csv", text.as_bytes())];
    let (code, stdout, stderr) = go_with(
        &files,
        "let d = import(\"data/sales.csv\")\nd.max(price)\nd.min(price)\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, "11500\n99.5\n");
    assert!(
        stderr.contains("note: price read as Float: its first 1,000 values hold whole numbers, and data row 2,250 (line 2,251) holds 99.5 (line 1)\n"),
        "{stderr}"
    );
    edge(
        "edge cases",
        "a column with no value in its first 1,000 rows",
        "guessed from its first 1,000 values, with a note naming the column and the row of its first value; a column with no value in any row is Str, with a note; text after those values is refused, Z0606",
    );
}

/// Times that write their zone (open decision #459): a value ending in `Z` or in an offset of
/// zero is UTC already and is read as it stands, with a note, and W0702 counts the values
/// whose clock was moved, and those alone. A file whose times all end in `Z` runs clean
/// under `--deny-warnings`' rule: it gives no warning.
#[test]
fn times_marked_as_utc_are_noted_and_only_a_moved_clock_is_warned_of() {
    let text = "id,z,zero,east,mixed,plain\n\
1,2026-03-01T10:00:00Z,2026-03-01T10:00:00+00:00,2026-03-01T10:00:00+02:00,2026-03-01T10:00:00Z,2026-03-01T10:00:00\n\
2,2026-03-02T11:30:00Z,2026-03-02T11:30:00-00:00,2026-03-02T11:30:00-05:30,2026-03-02T11:30:00+01:00,2026-03-02T11:30:00\n\
3,2026-03-03T12:00:00z,2026-03-03T12:00:00+0000,2026-03-03T12:00:00+0530,2026-03-03T12:00:00,2026-03-03T12:00:00\n";
    let files: [(&str, &[u8]); 2] = [
        ("data/times.csv", text.as_bytes()),
        (
            "data/utc.csv",
            b"id,at\n1,2026-03-01T10:00:00Z\n2,2026-03-02T11:30:00Z\n",
        ),
    ];
    let (code, stdout, stderr) = go_with(
        &files,
        "let d = import(\"data/times.csv\")\nd.print()\nto(\"2026-03-01T10:00:00Z\", DateTime)\nto(\"2026-03-01T10:00:00+00:00\", DateTime)\nto(\"2026-03-01T10:00:00+02:00\", DateTime)\ndatetime(\"2026-03-01T10:00:00-00:00\")\ndatetime(\"2026-03-01T10:00:00-03:00\")\n",
    );
    assert_eq!(code, 0, "{stderr}");
    insta::assert_snapshot!(
        "times_that_write_their_zone",
        format!("{stdout}---\n{stderr}")
    );
    // The warning is given for the columns with an offset that moves the clock, for the one
    // text `to` moved and the one `datetime` moved, and for nothing marked as UTC.
    assert_eq!(stderr.matches("warning[W0702]").count(), 4, "{stderr}");
    assert!(!stderr.contains("of z had"), "{stderr}");
    assert!(!stderr.contains("of zero had"), "{stderr}");

    // A file whose times all end in `Z`: a note, and no warning at all.
    let (code, stdout, stderr) = go_with(&files, "let d = import(\"data/utc.csv\")\nd.max(at)\n");
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, "2026-03-02T11:30:00\n");
    assert!(!stderr.contains("warning"), "{stderr}");
    assert!(
        stderr.contains("note: 2 values of at are marked as UTC, by `Z` or an offset of zero, and are read as they stand (line 1)\n"),
        "{stderr}"
    );
    edge(
        "edge cases",
        "times ending in `Z` or in an offset of zero",
        "read as they stand with a note; W0702 counts only the values an offset other than zero moved, in import, `to` and `datetime`",
    );
}

/// Names given in the call (open decision #466): a list of `names:` replaces the names of a
/// header, which may then name two columns alike, or names the columns of a file read with
/// `header: false`; the check before the run knows the names; a list of another length is
/// refused with both counts.
#[test]
fn names_given_in_the_call_name_the_columns_of_delimited_text() {
    let files: [(&str, &[u8]); 3] = [
        ("data/items.txt", b"RA1\tRA1\tRA3\n1\t2\t3\n4\t5\t6\n"),
        ("data/bare.csv", b"1,2,3\n4,5,6\n"),
        ("data/one.csv", b"score\n4\n5\n"),
    ];
    let mut said = String::new();
    for script in [
        // The file of the decision: refused as it stands, with the way out in the help.
        "import(\"data/items.txt\")\n",
        "let d = import(\"data/items.txt\", names: [\"RA1\", \"RA2\", \"RA3\"])\nd.print()\nd.mean(RA2)\n",
        // The other way out that the help writes.
        "import(\"data/items.txt\", header: false, skip: 1)\n",
        // A file with no line of names.
        "let d = import(\"data/bare.csv\", header: false, names: [\"low\", \"mid\", \"high\"])\nd.print()\n",
        // With `types:`: the names of the call are the names a type is declared by.
        "import(\"data/items.txt\", names: [\"RA1\", \"RA2\", \"RA3\"], types: {RA2: Float}).describe()\n",
        // The check before the run knows the names, so a wrong one stops the script before
        // anything is printed.
        "print(\"before\")\nlet d = import(\"data/items.txt\", names: [\"p\", \"q\", \"r\"])\nd.mean(RA1)\n",
        // Refusals: a list too short and too long, with and without a header, a name twice,
        // two that differ in case, a name of the header no longer there, and a list for a
        // file that is no text.
        "import(\"data/items.txt\", names: [\"RA1\", \"RA2\"])\n",
        "import(\"data/items.txt\", names: [\"a\", \"b\", \"c\", \"d\"])\n",
        "import(\"data/bare.csv\", header: false, names: [\"only\"])\n",
        "import(\"data/one.csv\", names: [\"a\", \"b\"])\n",
        "import(\"data/one.csv\", names: [\"mark\"]).sum(mark)\n",
        "import(\"data/bare.csv\", names: [\"a\", \"b\", \"a\"])\n",
        "import(\"data/bare.csv\", names: [\"a\", \"b\", \"A\"])\n",
        "import(\"data/bare.csv\", names: [\"a\", \"\", \"c\"])\n",
        "import(\"data/items.txt\", names: [\"p\", \"q\", \"r\"], types: {RA3: Float})\n",
        "import(\"zeff:sleep.dta\", names: [\"a\", \"b\", \"c\"])\n",
    ] {
        let (code, stdout, stderr) = go_with(&files, script);
        said.push_str(&format!(
            "{script}--- exit {code}\n{stdout}{}\n",
            without_format_notes(&stderr)
        ));
    }
    insta::assert_snapshot!("names_given_in_the_call", said);
    edge(
        "edge cases",
        "`names:` with a list for delimited text",
        "replaces the names of the header, or names the columns of a file read with `header: false`; a list of another length is refused, Z0401, with both counts",
    );
}

#[test]
fn the_guess_boundary_file_needs_its_declaration() {
    let (code, stdout, stderr) = go("let d = import(\"data/guess_boundary.csv\")\n");
    assert_eq!(code, 1);
    assert_eq!(stdout, "");
    assert!(
        stderr.starts_with(
            "error[Z0606]: data row 1,001 (line 1,002) of `data/guess_boundary.csv` has text in a numeric column"
        ),
        "{stderr}"
    );
    insta::assert_snapshot!("guess_boundary_undeclared", stderr);
    let (code, stdout, stderr) = go(
        "let d = import(\"data/guess_boundary.csv\", types: {hours: Str})\nd.n_rows()\nd.n_cols()\nd.mean(id)\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, format!("{}501\n", shape(1001, 2)));
    assert_eq!(stderr, format_note("data/guess_boundary.csv", 1001, 2, 1));
    edge(
        "edge cases",
        "text after the first 1,000 rows of a column guessed numeric (guess_boundary.csv)",
        "refused, Z0606: row 1,002 has text in a numeric column; with `types: {hours: Str}` the 1,001 rows read",
    );
}

#[test]
fn infinities_and_nan_in_a_file() {
    let (code, stdout, stderr) = go(
        "let d = import(\"data/infinities.csv\")\nd.mean(plus)\nd.mean(minus)\nd.mean(both)\nd.mean(nan_mixed)\nd.mean(finite)\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, "Inf\n-Inf\nNA\n1.5\n2\n");
    edge(
        "infinities",
        "Inf, -Inf and NaN written in a file",
        "the infinities are values: the means are Inf, -Inf, and NA where both stand in one column; the mean of the column with NaN is of its numbers",
    );
    insta::assert_snapshot!("infinities_messages", stderr);
}

#[test]
fn bool_columns_in_every_spelling() {
    let (code, stdout, stderr) = go(
        "let d = import(\"data/bools.csv\")\nd.mean(treated)\nd.mean(mixed_case)\nd.mean(with_na)\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, "0.75\n0.5\n0.5\n");
    assert_eq!(
        without_format_notes(&stderr),
        concat!(
            "note: 2 values of with_na read as NA: 1 empty cell, 1 \"NA\" (line 1)\n",
            "warning[W0201]: 2 rows with NA in with_na were skipped (line 4)\n"
        )
    );
}

#[test]
fn unicode_text_and_awkward_names_are_kept_as_the_file_has_them() {
    let (code, stdout, stderr) =
        go("let d = import(\"data/unicode_labels.csv\")\nd.n_rows()\nd.n_cols()\nd.mean(n)\n");
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, format!("{}2.5\n", shape(4, 3)));
    // The file holds "café" in both normalisation forms on purpose: the warning of section 3.8.
    assert!(
        without_format_notes(&stderr).starts_with(
            "warning[W0601]: city holds values that differ only in their Unicode normalisation form"
        ),
        "{stderr}"
    );
    insta::assert_snapshot!("unicode_labels", stderr);
    let (code, stdout, stderr) = go(
        "let d = import(\"data/awkward_names.csv\")\nd.n_rows()\nd.n_cols()\nd.mean(`Gross Sales (total)`)\nd.mean(`x y`)\nd.mean(`1st`)\nd.mean(`日本語`)\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, format!("{}1226.917\n2\n5\n4\n", shape(3, 7)));
    assert_eq!(stderr, format_note("data/awkward_names.csv", 3, 7, 1));
    // `names: snake` makes every name plain and says what it changed.
    let (code, stdout, stderr) =
        go("let d = import(\"data/awkward_names.csv\", names: snake)\nd.mean(gross_sales_total)\n");
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, "1226.917\n");
    insta::assert_snapshot!("awkward_names_snake", stderr);
}

#[test]
fn the_large_and_the_degenerate_datasets_read_with_the_note_alone() {
    // The large dataset has empty cells, which a note counts (open decision #326, item 5).
    for (file, rows, cols, more) in [
        (
            "wages_large.csv",
            1200,
            6,
            "note: 61 values of hours read as NA: 61 empty cells (line 1)\n",
        ),
        ("magnitudes.csv", 500, 3, ""),
        (
            "zero_variance.csv",
            4,
            3,
            "note: 1 value of constant_with_na read as NA: 1 empty cell (line 1)\n",
        ),
    ] {
        let (code, stdout, stderr) = go(&format!(
            "let d = import(\"data/{file}\")\nd.n_rows()\nd.n_cols()\n"
        ));
        assert_eq!(code, 0, "{file}: {stderr}");
        assert_eq!(stdout, shape(rows, cols), "{file}");
        assert_eq!(
            stderr,
            format!(
                "{}{more}",
                format_note(&format!("data/{file}"), rows, cols, 1)
            ),
            "{file}"
        );
    }
    edge(
        "magnitudes",
        "numbers of very different sizes",
        "500 rows and 3 variables, with the format note alone",
    );
    edge(
        "zero_variance",
        "columns that do not vary",
        "4 rows and 3 variables, with the format note alone",
    );
}

// ----- the options, each on its own -----

#[test]
fn every_option_of_this_release() {
    let csv = b"# produced 2026\nID;Gross Wage;Sold;flag\n1;-99;16/10/2026;true\n2;19,5;04/05/2026;false\n3;31;;true\n";
    let files: &[(&str, &[u8])] = &[("data/odd.csv", csv)];
    // The delimiter is detected from the header and noted; `delim:` declares it.
    let (code, _, stderr) = go_with(
        files,
        "let d = import(\"data/odd.csv\", skip: 1)\nd.mean(ID)\n",
    );
    assert_eq!(code, 0, "{stderr}");
    insta::assert_snapshot!("delimiter_detected", stderr);
    let (code, stdout, stderr) = go_with(
        files,
        "let d = import(\"data/odd.csv\", delim: \";\", skip: 1, na_values: [-99], types: {Sold: Date(\"%d/%m/%Y\"), flag: Bool}, names: snake)\nd.n_rows()\nd.n_cols()\nd.mean(flag)\nd.mean(gross_wage)\n",
    );
    // `19,5` is text, so the column is Str and its mean stops the run.
    assert_eq!(code, 1, "{stderr}");
    assert_eq!(stdout, format!("{}0.6666667\n", shape(3, 4)));
    assert!(
        without_format_notes(&stderr)
            .contains("error[Z0401]: `mean` needs a Bool, Int or Float, but `gross_wage` is Str"),
        "{stderr}"
    );
    insta::assert_snapshot!("every_option", stderr);
    // `header: false` names the columns v1, v2, ...
    let plain: &[(&str, &[u8])] = &[("data/plain.csv", b"1,2\n3,4\n")];
    let (code, stdout, stderr) = go_with(
        plain,
        "let d = import(\"data/plain.csv\", header: false)\nd.n_rows()\nd.n_cols()\nd.mean(v1)\nd.mean(v2)\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, format!("{}2\n3\n", shape(2, 2)));
    edge(
        "edge cases",
        "a file with no header line, read with `header: false`",
        "its first line is a row, and the variables are named v1 and v2",
    );
    // `na_values:` takes numbers or text, one type per list (section 3.7).
    let coded: &[(&str, &[u8])] = &[("data/coded.csv", b"x,y\n1,a\n-99,none\n3,c\n")];
    let (code, stdout, stderr) = go_with(
        coded,
        "let d = import(\"data/coded.csv\", na_values: [-99])\nd.mean(x)\nlet e = import(\"data/coded.csv\", na_values: [\"none\"])\ne.mean(x)\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, "2\n-31.66667\n");
    insta::assert_snapshot!("na_values", stderr);
}

// ----- paths -----

#[test]
fn paths_are_resolved_from_the_project_root_and_stay_inside_it() {
    let cases = [
        ("missing", "let d = import(\"data/missing.csv\")\n", "Z0715"),
        (
            "outside",
            "let d = import(\"../shared/wages.csv\")\n",
            "Z0701",
        ),
        ("absolute", "let d = import(\"/etc/passwd\")\n", "Z0701"),
        ("case", "let d = import(\"data/Wages.csv\")\n", "Z0702"),
        ("folder", "let d = import(\"data\")\n", "Z0715"),
    ];
    let mut all = String::new();
    for (name, script, code) in cases {
        let (exit, stdout, stderr) = go(script);
        assert_eq!(exit, 1, "{name}");
        assert_eq!(stdout, "", "{name}");
        assert!(
            stderr.starts_with(&format!("error[{code}]")),
            "{name}:\n{stderr}"
        );
        let case = match name {
            "missing" => "a file that is not there",
            "outside" => "a path outside the project (../shared/wages.csv)",
            "absolute" => "an absolute path (/etc/passwd)",
            "case" => "a path that differs from the file's only in case (data/Wages.csv)",
            _ => "a folder where a file is asked for",
        };
        edge("edge cases", case, &format!("refused, {code}"));
        all.push_str(&format!("## {name}\n{stderr}\n"));
    }
    insta::assert_snapshot!("path_errors", all);
}

// ----- every message -----

#[test]
fn every_message_import_can_give() {
    let cases: Vec<(&str, &[u8], &str)> = vec![
        (
            "bom_removed",
            b"\xEF\xBB\xBFx,y\n1,2\n",
            "let d = import(\"data/f.csv\")\nd.mean(x)\n",
        ),
        (
            "blank_lines_skipped",
            b"x,y\n1,2\n\n\n3,4\n",
            "let d = import(\"data/f.csv\")\nd.n_rows()\nd.n_cols()\n",
        ),
        (
            "nan_becomes_na",
            b"x\n1\nNaN\nnan\n",
            "let d = import(\"data/f.csv\")\nd.mean(x)\n",
        ),
        (
            "date_like_text_proposes_types",
            b"sold\n16/10/2026\n04/05/2026\n01/01/2026\n",
            "let d = import(\"data/f.csv\")\nd.n_rows()\nd.n_cols()\n",
        ),
        (
            "datetime_offsets_to_utc",
            b"at\n2026-10-16T10:00:00+02:00\n2026-10-16T09:00:00Z\n",
            "let d = import(\"data/f.csv\")\nd.n_rows()\nd.n_cols()\n",
        ),
        (
            "normalisation_differs",
            "x\ncaf\u{e9}\ncafe\u{301}\n".as_bytes(),
            "let d = import(\"data/f.csv\")\nd.n_rows()\nd.n_cols()\n",
        ),
        ("no_header", b"", "let d = import(\"data/f.csv\")\n"),
        (
            "empty_name",
            b"x,,z\n1,2,3\n",
            "let d = import(\"data/f.csv\")\n",
        ),
        (
            "repeated_name",
            b"x,y,x\n1,2,3\n",
            "let d = import(\"data/f.csv\")\n",
        ),
        (
            "case_clash",
            b"Wage,wage\n1,2\n",
            "let d = import(\"data/f.csv\")\n",
        ),
        (
            "snake_clash",
            b"Gross Sales,gross_sales\n1,2\n",
            "let d = import(\"data/f.csv\", names: snake)\n",
        ),
        (
            "field_count",
            b"x,y\n1,2\n3\n",
            "let d = import(\"data/f.csv\")\n",
        ),
        (
            "unclosed_quote",
            b"x,y\n1,\"two\n3,4\n",
            "let d = import(\"data/f.csv\")\n",
        ),
        (
            "not_utf8",
            b"x,y\n1,2\n3,\xFF\n",
            "let d = import(\"data/f.csv\")\n",
        ),
        (
            "declared_type_does_not_fit",
            b"x\n1\ntwo\n",
            "let d = import(\"data/f.csv\", types: {x: Int})\n",
        ),
        (
            "types_names_a_missing_column",
            b"x\n1\n",
            "let d = import(\"data/f.csv\", types: {y: Int})\n",
        ),
        (
            "bad_delim",
            b"x\n1\n",
            "let d = import(\"data/f.csv\", delim: \"ab\")\n",
        ),
        (
            "bad_skip",
            b"x\n1\n",
            "let d = import(\"data/f.csv\", skip: -1)\n",
        ),
        (
            "bad_types_value",
            b"x\n1\n",
            "let d = import(\"data/f.csv\", types: {x: 1})\n",
        ),
        (
            "bad_na_values",
            b"x\n1\n",
            "let d = import(\"data/f.csv\", na_values: [true])\n",
        ),
        (
            "bad_date_format",
            b"x\n1\n",
            "let d = import(\"data/f.csv\", types: {x: Date(\"%Q\")})\n",
        ),
        // Release 0.11.0, step 17 (open decisions #326 and #327).
        (
            "row_names_from_r",
            b"\"\",\"wage\"\n\"1\",12.5\n\"2\",9.75\n",
            "let d = import(\"data/f.csv\")\nd.mean(wage)\n",
        ),
        (
            "missing_codes_counted",
            b"x,y\n1,.\n,.\nNA,2\n",
            "let d = import(\"data/f.csv\")\nd.n_rows()\n",
        ),
        (
            "one_column_of_spaced_values",
            b"id name age\n1 Ann 34\n2 Bob 51\n",
            "let d = import(\"data/f.csv\")\nd.n_cols()\n",
        ),
        (
            "replacement_character",
            "country,n\nC\u{FFFD}te d'Ivoire,1\nChile,2\nC\u{FFFD}te d'Ivoire,3\n".as_bytes(),
            "let d = import(\"data/f.csv\")\nd.n_rows()\n",
        ),
        (
            "several_columns_do_not_fit",
            b"x,y,z\n1,2,3\n4,5,6\n",
            "let d = import(\"data/f.csv\", types: {x: Bool, z: Date})\n",
        ),
    ];
    let mut all = String::new();
    for (name, bytes, script) in cases {
        let (code, stdout, stderr) = go_with(&[("data/f.csv", bytes)], script);
        all.push_str(&format!("## {name} (exit {code})\n{stdout}{stderr}\n"));
    }
    insta::assert_snapshot!("every_message", all);
}

// ----- a property: random tables come back with their shape and their means -----

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(64)))]
    #[test]
    fn a_random_table_of_integers_imports_with_its_shape_and_means(
        // Two columns at least: a one-column row with no value is a blank line, which is skipped.
        table in (2usize..6).prop_flat_map(|cols| {
            (Just(cols), prop::collection::vec(prop::collection::vec(prop::option::weighted(0.8, -1000i64..1000), cols), 1..40))
        })
    ) {
        let (cols, rows) = table;
        let mut csv = (0..cols).map(|c| format!("c{c}")).collect::<Vec<_>>().join(",");
        csv.push('\n');
        for row in &rows {
            let line: Vec<String> = row.iter().map(|v| v.map(|x| x.to_string()).unwrap_or_default()).collect();
            csv.push_str(&line.join(","));
            csv.push('\n');
        }
        // A column with no value at all is text at import (section 3.8), so only the others have a mean.
        let numeric: Vec<usize> = (0..cols).filter(|&c| rows.iter().any(|r| r[c].is_some())).collect();
        let mut script = String::from("let d = import(\"data/r.csv\")\nd.n_rows()\nd.n_cols()\n");
        for c in &numeric {
            script.push_str(&format!("d.mean(c{c})\n"));
        }
        let outcome = run_with(&[("data/r.csv", csv.as_bytes())], &script);
        prop_assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
        let statements = &outcome.output.statements;
        prop_assert_eq!(format!("{}{}", statements[1].stdout, statements[2].stdout), shape(rows.len(), cols));
        for (i, &c) in numeric.iter().enumerate() {
            let present: Vec<i64> = rows.iter().filter_map(|r| r[c]).collect();
            let want = format_float(present.iter().sum::<i64>() as f64 / present.len() as f64);
            prop_assert_eq!(statements[3 + i].stdout.trim(), want.as_str(), "column c{}", c);
            let skipped = rows.len() - present.len();
            if skipped > 0 {
                prop_assert!(
                    statements[3 + i].stderr.contains(&format!("{} with NA in c{c}", plural(skipped, "row", "rows"))),
                    "{}", statements[3 + i].stderr
                );
            } else {
                prop_assert_eq!(statements[3 + i].stderr.as_str(), "");
            }
        }
    }
}

/// The number of cases of a property run: the usual number, multiplied by `ZEFF_PROPERTY_MULTIPLIER`
/// when the nightly job sets it (testing handbook, section 2.2).
fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

// ----- the options of release 0.2.0 -----

const GERMAN: &[u8] = b"id;name;wage;hours\n1;J\xf6rg;1.234,5;40\n2;Aim\xe9e;987,25;35\n";

#[test]
fn quote_decimal_thousands_and_encoding_read_a_german_file() {
    let (code, stdout, stderr) = go_with(
        &[("data/wages_de.csv", GERMAN)],
        "let d = import(\"data/wages_de.csv\", decimal: \",\", thousands: \".\", encoding: \"windows-1252\")\nd\nd.mean(wage)\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        stdout,
        "d: 2 rows × 4 variables\n\n      id   name      wage   hours\n  1    1   Jörg    1234.5      40\n  2    2   Aimée   987.25      35\n1110.875\n"
    );
    assert_eq!(
        without_format_notes(&stderr),
        "note: delimiter `;` detected from the first line (line 1)\n"
    );
    // With the plain reader the file is refused as not UTF-8, naming its row.
    let (code, _, stderr) = go_with(
        &[("data/wages_de.csv", GERMAN)],
        "import(\"data/wages_de.csv\")\n",
    );
    assert_eq!(code, 1);
    assert!(
        stderr.starts_with("error[Z0608]: line 2 of `data/wages_de.csv` is not valid UTF-8"),
        "{stderr}"
    );
    edge(
        "edge cases",
        "a windows-1252 file read with no `encoding:`",
        "refused, Z0608: row 2 is not valid UTF-8; with `encoding: \"windows-1252\"` it reads, ö and é whole",
    );
    // Another quote character, and none. A mistake in the file's first rows is found by the
    // schema pass before anything runs (release 0.6.0, step 20), so the two imports are two
    // scripts.
    let (code, stdout, stderr) = go_with(
        &[("data/q.csv", b"name,n\n'Smith, John',1\n")],
        "import(\"data/q.csv\", quote: \"'\")\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.contains("Smith, John"), "{stdout}");
    let (code, _, stderr) = go_with(
        &[("data/q.csv", b"name,n\n'Smith, John',1\n")],
        "import(\"data/q.csv\", quote: \"\")\n",
    );
    assert_eq!(code, 1, "{stderr}");
    assert!(
        stderr.contains(
            "error[Z0607]: data row 1 (line 2) of `data/q.csv` has 3 fields, but the header has 2"
        ),
        "{stderr}"
    );
    edge(
        "edge cases",
        "a row that has a field too many (a quoted comma read with `quote: \"\"`)",
        "refused, Z0607: row 2 has 3 fields, but the header has 2",
    );
}

#[test]
fn the_option_values_are_checked() {
    let mut all = String::new();
    for script in [
        "import(\"data/wages.csv\", quote: \"ab\")\n",
        "import(\"data/wages.csv\", decimal: \"\")\n",
        "import(\"data/wages.csv\", thousands: 5)\n",
        "import(\"data/wages.csv\", decimal: \",\", thousands: \",\")\n",
        "import(\"data/wages.csv\", delim: \",\", decimal: \",\")\n",
        "import(\"data/wages.csv\", encoding: \"latin-9000\")\n",
    ] {
        let (code, _, stderr) = go(script);
        assert_eq!(code, 1, "{script}");
        all.push_str(&stderr);
        all.push('\n');
    }
    assert_eq!(all.matches("error[Z0401]").count(), 6, "{all}");
    edge(
        "edge cases",
        "an option value that cannot be: a quote of two characters, an empty or numeric mark, one mark for two uses, an encoding that is none",
        "refused, Z0401, each of the six",
    );
    insta::assert_snapshot!("option_values_checked", all);
}

// ----- the reader chosen: `format:`, the extension and the first bytes (release 0.11.0, step 15) -----

#[test]
fn format_names_the_reader_where_the_extension_does_not() {
    let tabs: &[u8] = b"id\twage\n1\t23.5\n2\t19\n";
    let commas: &[u8] = b"id,wage\n1,23.5\n2,19\n";
    let bars: &[u8] = b"id|wage\n1|23.5\n2|19\n";
    let files: &[(&str, &[u8])] = &[
        ("data/tabs.txt", tabs),
        ("data/tabs.tsv", tabs),
        ("data/commas.dat", commas),
        ("data/commas", commas),
        ("data/commas.v2", commas),
        ("data/bars.txt", bars),
    ];
    // An extension chooses the reader and says nothing of the delimiter: the tabs of a `.tsv`
    // file are detected and noted, as before. `format: "tsv"` says tabs, so nothing is detected.
    // A file with no extension, or one that is no format's, is delimited text.
    let script = "import(\"data/tabs.tsv\").mean(wage)
import(\"data/tabs.txt\", format: \"tsv\").mean(wage)
import(\"data/tabs.txt\", format: \"TSV\").mean(wage)
import(\"data/commas.dat\").mean(wage)
import(\"data/commas.dat\", format: \"csv\").mean(wage)
import(\"data/commas\").mean(wage)
import(\"data/commas.v2\").mean(wage)
import(\"data/tabs.tsv\", format: \"csv\").mean(wage)
import(\"data/bars.txt\", format: \"tsv\", delim: \"|\").mean(wage)
import(\"data/bars.txt\", format: \"txt\", delim: \"|\").mean(wage)
";
    let (code, stdout, stderr) = go_with(files, script);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, "21.25\n".repeat(10));
    assert_eq!(
        stderr
            .matches("delimiter tab detected from the first line")
            .count(),
        2,
        "the `.tsv` file read by its extension, and read with `format: \"csv\"`: {stderr}"
    );
    edge(
        "edge cases",
        "`format:` where the extension does not say: \"tsv\" on a `.txt` file of tabs, \"csv\" on a `.dat` file, a file with no extension",
        "each reads, the mean 21.25; `format: \"tsv\"` reads tabs without detecting them, and `delim:` overrides it",
    );
    insta::assert_snapshot!("format_named", stderr);
    // `format: "tsv"` on a file of commas reads one variable of whole lines, as `delim: "\t"` does.
    let (code, stdout, stderr) = go_with(
        files,
        "import(\"data/commas.dat\", format: \"tsv\").n_cols()\nimport(\"data/commas.dat\", delim: \"\\t\").n_cols()\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, "1\n1\n");
}

/// The first bytes of a file of each kind, enough for the kind to be known.
fn first_bytes() -> Vec<(&'static str, Vec<u8>)> {
    let zip_of = |inside: &[u8]| [b"PK\x03\x04\x14\0\0\0\x08\0".as_slice(), inside].concat();
    vec![
        (
            "workbook",
            zip_of(b"[Content_Types].xml\xAB\xCDxl/workbook.xml"),
        ),
        (
            "old_workbook",
            b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1\0\0\0\0".to_vec(),
        ),
        (
            "spreadsheet",
            zip_of(b"mimetypeapplication/vnd.oasis.opendocument.spreadsheet"),
        ),
        ("document", zip_of(b"word/document.xml\xFF")),
        ("archive", zip_of(b"wages.csv\xFF\xFE")),
        ("gzip", b"\x1F\x8B\x08\0\0\0\0\0\0\x03\xFF".to_vec()),
        ("parquet", b"PAR1\x15\x04\x15\xFF\x04\0\0\0PAR1".to_vec()),
        (
            "stata",
            b"<stata_dta><header><release>118</release>\xFF".to_vec(),
        ),
        ("spss", b"$FL2@(#) IBM SPSS STATISTICS 64-bit\xFF".to_vec()),
        (
            "sas",
            [
                &[0u8; 12][..],
                &[0xC2, 0xEA, 0x81, 0x60, 0xB3, 0x14, 0x11, 0xCF],
                &[0xBD, 0x92, 0x08, 0x00, 0x09, 0xC7, 0x31, 0x8C],
                &[0x18, 0x1F, 0x10, 0x11, 0xFF],
            ]
            .concat(),
        ),
        (
            "transport",
            b"HEADER RECORD*******LIBRARY HEADER RECORD!!!!!!!000000000000000000000000000000  \xFF"
                .to_vec(),
        ),
        ("pdf", b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec()),
        ("jpeg", b"\xFF\xD8\xFF\xE0\0\x10JFIF\0".to_vec()),
        ("xz", b"\xFD7zXZ\0\0\x04".to_vec()),
    ]
}

/// A file that is not text is named by what its first bytes say it is, whatever it is called
/// (open decision #326, item 3): before release 0.11.0 each of these was "not valid UTF-8".
#[test]
fn a_file_that_is_not_text_is_named_by_its_first_bytes() {
    let kinds = first_bytes();
    let mut files: Vec<(String, &[u8])> = Vec::new();
    for (name, bytes) in &kinds {
        files.push((format!("data/{name}.csv"), bytes.as_slice()));
    }
    let bytes_of = |name: &str| kinds.iter().find(|(n, _)| *n == name).unwrap().1.as_slice();
    files.push(("data/wages.xlsx".to_string(), bytes_of("workbook")));
    files.push(("data/wages.xls".to_string(), bytes_of("old_workbook")));
    files.push(("data/wages.sav".to_string(), bytes_of("spss")));
    files.push(("data/wages.parquet".to_string(), bytes_of("parquet")));
    files.push(("data/wages.csv.gz".to_string(), bytes_of("gzip")));
    files.push(("data/wages.zip".to_string(), bytes_of("archive")));
    files.push(("data/report.pdf".to_string(), bytes_of("pdf")));
    files.push(("data/wages".to_string(), bytes_of("workbook")));
    files.push(("data/text.xlsx".to_string(), b"id,wage\n1,23.5\n"));
    files.push(("data/text.sav".to_string(), b"id,wage\n1,23.5\n"));
    files.push(("data/text.xpt".to_string(), b"id,wage\n1,23.5\n"));
    files.push(("data/text.rds".to_string(), b"id,wage\n1,23.5\n"));
    files.push(("data/wages.sas7bdat".to_string(), bytes_of("sas")));
    files.push(("data/wages.xpt".to_string(), bytes_of("transport")));
    let files: Vec<(&str, &[u8])> = files.iter().map(|(n, b)| (n.as_str(), *b)).collect();
    let mut all = String::new();
    let mut scripts: Vec<String> = kinds
        .iter()
        .map(|(name, _)| format!("import(\"data/{name}.csv\")\n"))
        .collect();
    for script in [
        // The file under its own extension: a format of this release's later steps, a format
        // of release 1.1, and a file that is no data file.
        "import(\"data/wages.xlsx\")\n",
        "import(\"data/wages.xls\")\n",
        "import(\"data/wages.sav\")\n",
        "import(\"data/wages.sas7bdat\")\n",
        "import(\"data/wages.xpt\")\n",
        "import(\"data/wages.parquet\")\n",
        "import(\"data/wages.csv.gz\")\n",
        "import(\"data/wages.zip\")\n",
        "import(\"data/report.pdf\")\n",
        // No extension: the first bytes choose.
        "import(\"data/wages\")\n",
        // `format:` naming the kind the file is, another kind, and text.
        "import(\"data/workbook.csv\", format: \"xlsx\")\n",
        "import(\"data/workbook.csv\", format: \"parquet\")\n",
        "import(\"data/workbook.csv\", format: \"csv\")\n",
        "import(\"data/workbook.csv\", encoding: \"windows-1252\")\n",
        // Text under the extension of a format it is not, of one with no reader yet, and
        // `format:` to read it.
        "import(\"data/text.xlsx\")\n",
        "import(\"data/text.sav\")\n",
        "import(\"data/text.xpt\")\n",
        "import(\"data/text.rds\")\n",
        // A path that is computed is refused by the run in the same words as by the check.
        "let path = \"data/workbook.csv\"\nimport(path)\n",
        "let kind = \"spss\"\nimport(\"data/text.sav\", format: kind)\n",
        "let kind = \"sas\"\nimport(\"data/text.sav\", format: kind)\n",
        "let kind = \"rds\"\nimport(\"data/text.sav\", format: kind)\n",
    ] {
        scripts.push(script.to_string());
    }
    for script in &scripts {
        let (code, stdout, stderr) = go_with(&files, script);
        assert_eq!(code, 1, "{script}{stderr}");
        assert_eq!(stdout, "", "{script}");
        assert!(stderr.starts_with("error[Z0612]: "), "{script}{stderr}");
        assert!(!stderr.contains("UTF-8"), "{script}{stderr}");
        all.push_str(&format!(
            "> {}{stderr}\n",
            script.replace('\n', "\n> ").trim_end_matches("> ")
        ));
    }
    edge(
        "edge cases",
        "a file that is not text under the name of a CSV file: an Excel workbook of either kind, an OpenDocument spreadsheet, Parquet, Stata, SPSS, a Word document, a PDF, a JPEG, a zip, gzip and xz",
        "refused, Z0612, by what its first bytes say it is; never Z0608, \"not valid UTF-8\"",
    );
    edge(
        "edge cases",
        "a file of a format that a later release reads, by its extension or by `format:`",
        "refused, Z0612, with the release that reads it",
    );
    insta::assert_snapshot!("not_text_files", all);
    // Text under a wrong extension reads once `format:` says what it is.
    let (code, stdout, stderr) = go_with(
        &files,
        "import(\"data/text.xlsx\", format: \"csv\").mean(wage)\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, "23.5\n");
    // A word that is no format's, with the nearest one offered, before the file is looked for.
    let mut all = String::new();
    for script in [
        "import(\"data/text.xlsx\", format: \"exel\")\n",
        "import(\"data/text.xlsx\", format: \"spreadsheet\")\n",
        "import(\"data/nowhere.csv\", format: \"\")\n",
        "let kind = \"paquet\"\nimport(\"data/nowhere.csv\", format: kind)\n",
    ] {
        let (code, _, stderr) = go_with(&files, script);
        assert_eq!(code, 1, "{script}");
        assert!(stderr.starts_with("error[Z0401]: "), "{script}{stderr}");
        all.push_str(&format!(
            "> {}{stderr}\n",
            script.replace('\n', "\n> ").trim_end_matches("> ")
        ));
    }
    edge(
        "edge cases",
        "`format:` with a word that is no format's",
        "refused, Z0401, with the nearest format's name where one is near",
    );
    insta::assert_snapshot!("format_unknown", all);
}

/// A file of data of a kind that `import` does not read, and a program, are named by their
/// first bytes, and a file of no kind the reader knows that holds a byte no text holds is
/// not read as text (open decision #464). Before release 0.12.0 each of these was read as
/// delimited text, and gave a table of junk or "not valid UTF-8" with the advice to name an
/// encoding. The files of `tests/reference/kinds` were written by R's packages, and the
/// program is the test itself.
#[test]
fn a_file_of_data_that_is_not_read_and_a_file_that_is_not_text_are_refused() {
    let kept = |name: &str| std::fs::read(root().join("tests/reference/kinds").join(name)).unwrap();
    let program = std::fs::read(std::env::current_exe().unwrap()).unwrap();
    let mut windows = b"MZ\x90\0\x03\0\0\0\x04\0\0\0\xFF\xFF\0\0".to_vec();
    windows.resize(60, 0);
    windows.extend(128u32.to_le_bytes());
    windows.resize(128, 0);
    windows.extend(b"PE\0\0\x64\x86\x06\0");
    let mut late = b"id,wage\n".to_vec();
    late.extend(b"1,23.5\n".repeat(9_500));
    late.extend(b"2,\x0019\n");
    assert!(late.len() > 65_536 + 100);
    let mut early = late.clone();
    early[65_535] = 0x01;
    let owned: Vec<(&str, Vec<u8>)> = vec![
        ("data/table.dbf", kept("table.dbf")),
        ("data/points.shp", kept("points.shp")),
        ("data/points.shx", kept("points.shx")),
        ("data/points.dbf", kept("points.dbf")),
        ("data/grid_classic.nc", kept("grid_classic.nc")),
        ("data/grid_hdf5.nc", kept("grid_hdf5.nc")),
        ("data/wide.nc", b"CDF\x02\0\0\0\0\0\0\0\x0A".to_vec()),
        ("data/zeff", program.clone()),
        ("data/setup.exe", windows),
        // Each under the name of a CSV file, and with no extension at all.
        ("data/table.csv", kept("table.dbf")),
        ("data/points.csv", kept("points.shp")),
        ("data/grid.csv", kept("grid_classic.nc")),
        ("data/program.csv", program),
        ("data/grid", kept("grid_classic.nc")),
        // Files of no kind the reader knows.
        ("data/nul.csv", b"id,wage\n1,2\x003\n".to_vec()),
        ("data/escape.txt", b"id,wage\n1,\x1B[1m23\n".to_vec()),
        ("data/bell.dat", b"\x07id wage\n".to_vec()),
        ("data/noext", b"\0\0\0\x0Cabc\n".to_vec()),
        ("data/fixed.txt", b"1\x00023.5\n2 19.0\n".to_vec()),
        ("data/not_utf8.dat", b"id,wage\n1,\x00\xFF\n".to_vec()),
        ("data/early.csv", early),
        // Text: a byte that no text holds past the first 64 KB, a form feed, the Ctrl-Z
        // that ends a file of DOS, text in another encoding, and UTF-16.
        ("data/late.csv", late),
        ("data/form_feed.csv", b"id,wage\n1,2\n\x0C".to_vec()),
        ("data/dos.csv", b"id,wage\r\n1,2\r\n\x1A".to_vec()),
        (
            "data/dos_block.csv",
            b"id,wage\n1,2\n3,4\x1A\x1A\x1A".to_vec(),
        ),
        ("data/dos_fixed.txt", b"12\r\n34\r\n\x1A".to_vec()),
        ("data/ctrl_z_inside.csv", b"id,name\n1,a\x1Ab\n".to_vec()),
        ("data/ctrl_z_line.csv", b"id,wage\n1,2\n\x1A\n".to_vec()),
        ("data/latin.csv", b"name,wage\nJ\xF6rg,23.5\n".to_vec()),
        ("data/utf16le.csv", b"\xFF\xFEx\0\n\x001\0\n\0".to_vec()),
        ("data/utf16be.csv", b"\xFE\xFF\0x\0\n\x001\0\n".to_vec()),
        // UTF-16 without its mark, which only `encoding:` tells from a file that is not text.
        ("data/utf16_bare.csv", b"x\0\n\x001\0\n\x003\0\n\0".to_vec()),
        (
            "data/utf16_fixed.txt",
            b"\xFF\xFE1\x002\0\n\x003\x004\0\n\0".to_vec(),
        ),
        ("data/not_utf8_fixed.dat", b"1\x00\xFF\n2 3\n".to_vec()),
        ("data/dos_fixed_block.txt", b"12\n34\n\x1A\x1A\x1A".to_vec()),
    ];
    let files: Vec<(&str, &[u8])> = owned.iter().map(|(n, b)| (*n, b.as_slice())).collect();
    let mut all = String::new();
    // Refused, Z0612, by the check before the run: nothing is printed but the refusal.
    for script in [
        "import(\"data/table.dbf\")\n",
        "import(\"data/points.shp\")\n",
        "import(\"data/points.shx\")\n",
        "import(\"data/points.dbf\")\n",
        "import(\"data/grid_classic.nc\")\n",
        "import(\"data/grid_hdf5.nc\")\n",
        "import(\"data/wide.nc\")\n",
        "import(\"data/zeff\")\n",
        "import(\"data/setup.exe\")\n",
        "import(\"data/table.csv\")\n",
        "import(\"data/points.csv\")\n",
        "import(\"data/grid.csv\")\n",
        "import(\"data/program.csv\")\n",
        "import(\"data/grid\")\n",
        // Neither `format:` nor an encoding reads a file of a kind that is known.
        "import(\"data/table.dbf\", format: \"csv\")\n",
        "import(\"data/grid.csv\", encoding: \"windows-1252\")\n",
        "import(\"data/points.shp\", format: \"parquet\")\n",
        "import(\"data/grid\", widths: [2, 2])\n",
        // A path that is computed is refused by the run in the same words as by the check.
        "let path = \"data/table.dbf\"\nimport(path)\n",
        // No kind the reader knows, and not text: the byte is named.
        "import(\"data/nul.csv\")\n",
        "import(\"data/escape.txt\")\n",
        "import(\"data/bell.dat\")\n",
        "import(\"data/noext\")\n",
        "import(\"data/early.csv\")\n",
        "import(\"data/fixed.txt\", widths: [1, 5])\n",
        "import(\"data/nul.csv\", encoding: \"windows-1252\")\n",
        "import(\"data/nul.csv\", delim: \",\")\n",
        "let path = \"data/nul.csv\"\nimport(path)\n",
        // A Ctrl-Z that does not end the file is a control character as another is.
        "import(\"data/ctrl_z_inside.csv\")\n",
        "import(\"data/ctrl_z_line.csv\")\n",
        // UTF-16 without its mark and without its encoding.
        "import(\"data/utf16_bare.csv\")\n",
    ] {
        let (code, stdout, stderr) = go_with(&files, script);
        assert_eq!(code, 1, "{script}{stderr}");
        assert_eq!(stdout, "", "{script}");
        assert!(stderr.starts_with("error[Z0612]: "), "{script}{stderr}");
        assert!(!stderr.contains("UTF-8"), "{script}{stderr}");
        let advice = stderr.lines().filter(|l| l.contains("= help: "));
        assert!(advice.clone().count() >= 1, "{script}{stderr}");
        assert!(
            advice.into_iter().all(|l| !l.contains("encoding")),
            "{script}{stderr}"
        );
        all.push_str(&format!(
            "> {}{stderr}\n",
            script.replace('\n', "\n> ").trim_end_matches("> ")
        ));
    }
    // The program is named the same whatever the machine the test runs on.
    assert!(all.contains("error[Z0612]: `data/zeff` is a program, not a data file\n"));
    edge(
        "edge cases",
        "a file of data of a kind that is not read, under its own name, the name of a CSV file and no extension: a dBase table, a shapefile and its index, a netCDF file of each layout, an HDF5 file, as R's packages wrote them; a program of this machine and one of Windows",
        "refused, Z0612, named by its first bytes, with the release that reads it where one is planned; never read as text, whatever `format:` or `encoding:` says",
    );
    edge(
        "edge cases",
        "a file of no kind the reader knows whose first 64 KB hold a NUL byte or a control character other than tab, line feed, carriage return and form feed",
        "refused, Z0612, \"is not a text file\", naming the byte and its place; never Z0608 with the advice to name an encoding",
    );
    // `format:` says that a file is text, and it is read with a note of the byte. Where it
    // is not UTF-8 either, Z0608 says that it is not text, and names no encoding.
    for script in [
        "import(\"data/nul.csv\", format: \"csv\").print()\n",
        "import(\"data/escape.txt\", format: \"csv\").n_rows()\n",
        "import(\"data/fixed.txt\", format: \"fwf\", widths: [1, 5]).n_rows()\n",
        "import(\"data/not_utf8.dat\", format: \"csv\")\n",
        "import(\"data/not_utf8.dat\", format: \"csv\", encoding: \"utf-8\")\n",
        "import(\"data/not_utf8_fixed.dat\", format: \"fwf\", widths: [1, 2])\n",
        // Text, which the rule leaves alone.
        "import(\"data/late.csv\").n_rows()\n",
        "import(\"data/form_feed.csv\").n_rows()\n",
        "import(\"data/dos.csv\").print()\n",
        "import(\"data/dos_block.csv\").sum(wage)\n",
        "import(\"data/dos_fixed.txt\", widths: [1, 1]).sum(v2)\n",
        "import(\"data/ctrl_z_inside.csv\", format: \"csv\").n_rows()\n",
        "import(\"data/latin.csv\")\n",
        "import(\"data/latin.csv\", encoding: \"windows-1252\").n_rows()\n",
        "import(\"data/utf16le.csv\")\n",
        "import(\"data/utf16be.csv\")\n",
        "import(\"data/utf16le.csv\", encoding: \"utf-16le\").mean(x)\n",
        "import(\"data/utf16be.csv\", encoding: \"utf-16be\").mean(x)\n",
        "import(\"data/utf16le.csv\", encoding: \"utf-16be\")\n",
        // The mark says what the file is, whatever encoding the call names wrongly, and in
        // fixed-width text as in delimited.
        "import(\"data/utf16le.csv\", encoding: \"utf-8\")\n",
        "import(\"data/utf16_fixed.txt\", widths: [1, 1])\n",
        "import(\"data/utf16_fixed.txt\", widths: [1, 1], encoding: \"utf-16le\").sum(v2)\n",
        // UTF-16 without its mark is read where `encoding:` names it, and nothing is said of
        // the bytes its letters hold. Without the encoding it is not text.
        "import(\"data/utf16_bare.csv\", encoding: \"utf-16le\").sum(x)\n",
        "import(\"data/dos_fixed_block.txt\", widths: [1, 1]).sum(v2)\n",
    ] {
        let (_, stdout, stderr) = go_with(&files, script);
        assert!(!stderr.contains("Z0612"), "{script}{stderr}");
        all.push_str(&format!(
            "> {}{stdout}{stderr}\n",
            script.replace('\n', "\n> ").trim_end_matches("> ")
        ));
    }
    edge(
        "edge cases",
        "a file that holds a byte no text holds, read with `format: \"csv\"` or `format: \"fwf\"`",
        "read as text, with a note of the byte and its place; where it is not UTF-8 either, Z0608 says it is not text and does not advise an encoding",
    );
    edge(
        "edge cases",
        "text with such a byte past its first 64 KB, a form feed, text in Windows-1252, and UTF-16 of either order of bytes with its mark",
        "read as text, or Z0608 as before: UTF-16 is advised its own encoding, by the mark the file begins with",
    );
    edge(
        "edge cases",
        "a text file that ends with the Ctrl-Z characters of DOS, one or several, after a line break or after the last value, delimited or of fixed width (open decision #492)",
        "read as the file without them, with a note of their count; a Ctrl-Z anywhere else is a control character, and the file is not text unless `format:` names it so",
    );
    // UTF-16 read by its encoding says nothing of a byte that text does not hold.
    let (code, stdout, stderr) = go_with(
        &files,
        "import(\"data/utf16_bare.csv\", encoding: \"utf-16le\").sum(x)\n",
    );
    assert_eq!((code, stdout.as_str()), (0, "4\n"), "{stderr}");
    assert!(!stderr.contains("does not hold"), "{stderr}");
    insta::assert_snapshot!("kinds_not_read_and_not_text", all);
}

/// Text that is not UTF-8 is still what it was: Z0608, with the encoding to name.
#[test]
fn text_in_another_encoding_is_not_taken_for_another_kind_of_file() {
    let latin: &[u8] = b"name,wage\nJ\xF6rg,23.5\nRen\xE9,19\n";
    let utf16: &[u8] = b"\xFF\xFEx\0\n\x001\0\n\0";
    let files: &[(&str, &[u8])] = &[("data/latin.csv", latin), ("data/utf16.csv", utf16)];
    for path in ["data/latin.csv", "data/utf16.csv"] {
        let (code, _, stderr) = go_with(files, &format!("import(\"{path}\")\n"));
        assert_eq!(code, 1);
        assert!(stderr.starts_with("error[Z0608]: "), "{stderr}");
    }
    let (code, stdout, stderr) = go_with(
        files,
        "import(\"data/latin.csv\", encoding: \"windows-1252\").mean(wage)\nimport(\"data/utf16.csv\", encoding: \"utf-16le\").mean(x)\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, "21.25\n1\n");
}

// ----- a guessed Int widened by a later decimal (open decision #169; release 0.9.0, step 32b) -----

/// A file made like the review's (the bank-marketing file, whose `nr.employed` holds whole
/// numbers for 7,763 rows and then 5228.1): 8,000 rows, four variables, the first decimal of
/// `nr.employed` on line 7,765.
fn bank_like() -> String {
    let mut text = String::from("age,job,nr.employed,calls\n");
    for i in 1..=8000 {
        let employed = if i < 7764 {
            "5191"
        } else if i % 2 == 0 {
            "5228.1"
        } else {
            "5228"
        };
        let job = if i % 3 == 0 { "technician" } else { "admin" };
        text.push_str(&format!("{},{job},{employed},{}\n", 20 + i % 40, i % 7));
    }
    text
}

#[test]
fn the_file_of_the_review_imports_whole() {
    let text = bank_like();
    assert_eq!(text.lines().nth(7764), Some("24,technician,5228.1,1"));
    let files: [(&str, &[u8]); 1] = [("data/bank.csv", text.as_bytes())];
    let (code, stdout, stderr) = go_with(
        &files,
        "let b = import(\"data/bank.csv\")\nprint(b.n_rows(), b.n_cols())\nprint(type_of(b[\"nr.employed\"]), type_of(b[\"age\"]), type_of(b[\"calls\"]))\nprint(b.min(`nr.employed`), b.max(`nr.employed`))\nprint(b.where(`nr.employed` > 5228).n_rows())\nprint(b[\"nr.employed\"][7763], b[\"nr.employed\"][7764], last(b[\"nr.employed\"]))\nprint(b.add(half = `nr.employed` / 2)[\"half\"][7764])\n",
    );
    assert_eq!(code, 0, "{stderr}");
    // The file is read whole, and the one thing said beside the format is the widening,
    // with the row a text editor shows.
    assert_eq!(
        stderr,
        format!(
            "{}note: `nr.employed` read as Float: its first 1,000 rows hold whole numbers, and data row 7,764 (line 7,765) holds 5228.1 (line 1)\n",
            format_note("data/bank.csv", 8000, 4, 1)
        )
    );
    edge(
        "edge cases",
        "a decimal after the first 1,000 rows of a column of whole numbers (row 7,764 of 8,000)",
        "the column is read whole as Float, and a note names the row and its value",
    );
    // 7,763 rows of 5191, then 5228.1 on every second row of the 237 that follow.
    assert_eq!(
        stdout,
        "8000 4\nColumn<Float> Column<Int> Column<Int>\n5191 5228.1\n119\n5191 5228.1 5228.1\n2614.05\n"
    );
    // A column declared `Int` is kept to: the decimal stops the import, as before.
    let (code, _, stderr) = go_with(
        &files,
        "let b = import(\"data/bank.csv\", types: {`nr.employed`: Int})\n",
    );
    assert_eq!(code, 1);
    insta::assert_snapshot!("a_declared_int_with_a_decimal", stderr);
    // Declared `Float`, nothing is guessed and nothing is said of it.
    let (code, stdout, stderr) = go_with(
        &files,
        "let b = import(\"data/bank.csv\", types: {`nr.employed`: Float})\nprint(b.max(`nr.employed`))\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, "5228.1\n");
    assert!(!stderr.contains("read as Float"), "{stderr}");
    // Text after the first rows still stops the import, widened or not.
    let broken = text.replacen("\n25,admin,5228,2\n", "\n25,admin,varies,2\n", 1);
    assert_ne!(broken, text);
    let files: [(&str, &[u8]); 1] = [("data/bank.csv", broken.as_bytes())];
    let (code, _, stderr) = go_with(&files, "let b = import(\"data/bank.csv\")\n");
    assert_eq!(code, 1);
    insta::assert_snapshot!("text_after_the_widening", stderr);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// Wherever the first decimal stands after the first 1,000 rows, the column read whole is
    /// the column the same file gives with the type declared: the same values in every row,
    /// and the note names the row of that first decimal.
    #[test]
    fn a_widened_column_is_the_column_declared_float(
        after in 1usize..400,
        later in prop::collection::vec((0u32..5000, prop::bool::ANY), 0..40),
    ) {
        let mut text = String::from("id,n\n");
        let mut row = 0usize;
        let mut push = |text: &mut String, value: String| {
            row += 1;
            text.push_str(&format!("{row},{value}\n"));
        };
        for i in 0..1000 + after - 1 {
            push(&mut text, (i % 97).to_string());
        }
        push(&mut text, "12.75".to_string());
        for (k, decimal) in &later {
            push(&mut text, if *decimal { format!("{k}.5") } else { k.to_string() });
        }
        let files: [(&str, &[u8]); 1] = [("data/late.csv", text.as_bytes())];
        let script = |types: &str| format!(
            "let d = import(\"data/late.csv\"{types})\nprint(type_of(d[\"n\"]), d.n_rows())\nprint(d.sum(n), d.max(n), d.min(n), last(d[\"n\"]))\n"
        );
        let (code, guessed, stderr) = go_with(&files, &script(""));
        prop_assert_eq!(code, 0, "{}", stderr);
        let expected_note = format!(
            "note: n read as Float: its first 1,000 rows hold whole numbers, and data row {} (line {}) holds 12.75 (line 1)",
            count((1000 + after) as u64),
            count((1000 + after + 1) as u64)
        );
        prop_assert!(stderr.lines().any(|line| line == expected_note), "{}", stderr);
        let (code, declared, stderr) = go_with(&files, &script(", types: {n: Float}"));
        prop_assert_eq!(code, 0, "{}", stderr);
        prop_assert!(!stderr.contains("read as Float"), "{}", stderr);
        prop_assert_eq!(guessed, declared);
    }
}

/// A file of a format a later release reads names the release the register gives it, and a
/// web page, which no release reads, says so (open decisions #357, #358 and #370; release
/// 0.11.0, step 64f).
#[test]
fn a_later_format_names_the_release_that_reads_it() {
    let text: &[u8] = b"id,wage\n1,23.5\n";
    for (name, says, label) in [
        (
            "data/wages.rds",
            "`import` reads R data files in a release after 1.0. This release reads ",
            "R data is not read yet",
        ),
        (
            "data/wages.sqlite",
            "`import` reads SQLite files from release 2.1. This release reads ",
            "SQLite is not read yet",
        ),
        (
            "data/wages.html",
            "`import` reads no HTML files, and no release is planned to read them. This release reads ",
            "HTML is not read\n",
        ),
    ] {
        let (code, stdout, stderr) = go_with(&[(name, text)], &format!("import(\"{name}\")\n"));
        assert_eq!(code, 1, "{name}{stderr}");
        assert_eq!(stdout, "", "{name}");
        assert!(
            stderr.starts_with(&format!("error[Z0612]: {says}")),
            "{name}\n{stderr}"
        );
        assert!(stderr.contains(label), "{name}\n{stderr}");
    }
}
