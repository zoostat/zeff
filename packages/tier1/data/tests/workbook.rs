//! Excel and OpenDocument workbooks through `import` (release 0.11.0, step 21b; Language
//! Reference, section 6.1): every message a workbook can meet, `sheet:`, `range:` and
//! `header:`, and the cleaning options a workbook takes. The values read are held to R's in
//! `excel_read_r.rs`, and the cells to the types the kernel gives them in
//! `kernel/zeff-columns/src/workbook.rs`.

use zeff_testkit::{root, run_with};

/// A workbook of `tests/reference/r/workbooks/`.
fn workbook(name: &str) -> Vec<u8> {
    let path = root().join("tests/reference/r/workbooks").join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Runs each script on a project holding the files, and shows what each printed.
fn shown(files: &[(&str, Vec<u8>)], cases: &[(&str, &str)]) -> String {
    let files: Vec<(&str, &[u8])> = files.iter().map(|(p, b)| (*p, b.as_slice())).collect();
    let mut shown = String::new();
    for (name, script) in cases {
        let outcome = run_with(&files, script);
        shown.push_str(&format!(
            "=== {name} (exit {}) ===\n{}--- stderr ---\n{}\n",
            outcome.exit_code, outcome.output.stdout, outcome.output.stderr
        ));
    }
    shown
}

#[test]
fn every_message_of_a_workbook() {
    let made = workbook("made.xlsx");
    let files = vec![
        ("data/made.xlsx", made.clone()),
        ("data/made_1904.xlsx", workbook("made_1904.xlsx")),
        ("data/cached.xlsx", workbook("cached.xlsx")),
        ("data/deaths.xls", workbook("deaths.xls")),
        ("data/book.ods", workbook("book.ods")),
        ("data/cut.xlsx", made[..made.len() / 2].to_vec()),
        ("data/text.xlsx", b"x,y\n1,2\n".to_vec()),
        ("data/empty.xlsx", Vec::new()),
        ("data/renamed.csv", made.clone()),
        ("data/wages.csv", b"id,wage\n1,10.5\n".to_vec()),
    ];
    let cases = [
        ("read_with_its_notes", "import(\"data/made.xlsx\")\n"),
        (
            "the_cells_the_notes_name",
            "import(\"data/made.xlsx\", sheet: \"extras\")\n",
        ),
        ("formulas_and_errors", "import(\"data/cached.xlsx\")\n"),
        (
            "dates_counted_from_1904",
            "import(\"data/made_1904.xlsx\").select([day, at])\n",
        ),
        (
            "a_sheet_by_its_number",
            "import(\"data/made.xlsx\", sheet: 2)\n",
        ),
        (
            "a_sheet_beyond_the_last",
            "let n = 9\nimport(\"data/made.xlsx\", sheet: n)\n",
        ),
        (
            "a_sheet_counted_from_zero",
            "import(\"data/made.xlsx\", sheet: 0)\n",
        ),
        (
            "a_sheet_misspelt",
            "let s = \"extra\"\nimport(\"data/made.xlsx\", sheet: s)\n",
        ),
        (
            "a_range_with_its_header",
            "import(\"data/deaths.xls\", range: \"A5:F15\").head(3)\n",
        ),
        (
            "a_range_from_one_cell_to_the_end",
            "import(\"data/made.xlsx\", sheet: \"offset\", range: \"D4\")\n",
        ),
        (
            "a_range_without_a_header",
            "import(\"data/made.xlsx\", range: \"B2:D4\", header: false)\n",
        ),
        (
            "a_range_that_is_not_one",
            "import(\"data/made.xlsx\", range: \"A0:B2\")\n",
        ),
        (
            "two_columns_with_one_name",
            "import(\"data/made.xlsx\", range: \"A2:H3\")\n",
        ),
        (
            "texts_read_as_missing",
            "import(\"data/made.xlsx\", na_values: [\"-99\", \"n/a\"]).select([whole, text, mixed])\n",
        ),
        (
            "types_declared",
            "import(\"data/made.xlsx\", types: {whole: Float, day: Str, mixed: Str, flag: Str}).describe()\n",
        ),
        (
            "a_type_a_cell_does_not_fit",
            "import(\"data/made.xlsx\", types: {decimal: Int})\n",
        ),
        (
            "a_datetime_declared_a_date",
            "import(\"data/made.xlsx\", types: {at: Date})\n",
        ),
        (
            "text_declared_a_number",
            "import(\"data/made.xlsx\", sheet: \"offset\", types: {b: Float})\n",
        ),
        (
            "a_type_for_a_column_the_sheet_lacks",
            "import(\"data/made.xlsx\", types: {wholes: Int})\n",
        ),
        (
            "names_in_snake_case",
            "import(\"data/deaths.xls\", range: \"A5:F15\", names: snake).n_cols()\n",
        ),
        ("an_opendocument_spreadsheet", "import(\"data/book.ods\")\n"),
        (
            "its_second_sheet",
            "import(\"data/book.ods\", sheet: \"Notes\", header: false)\n",
        ),
        ("cut_short", "import(\"data/cut.xlsx\")\n"),
        ("text_named_xlsx", "import(\"data/text.xlsx\")\n"),
        ("an_empty_file", "import(\"data/empty.xlsx\")\n"),
        (
            "a_workbook_named_csv",
            "import(\"data/renamed.csv\").n_rows()\n",
        ),
        (
            "a_workbook_given_as_excel",
            "import(\"data/renamed.csv\", format: \"excel\").n_rows()\n",
        ),
        (
            "text_given_as_excel",
            "import(\"data/wages.csv\", format: \"xlsx\")\n",
        ),
        (
            "an_option_of_text_files",
            "import(\"data/made.xlsx\", delim: \";\")\n",
        ),
        (
            "a_cleaning_option_not_applied",
            "import(\"data/made.xlsx\", thousands: \",\")\n",
        ),
        (
            "an_option_of_parquet_files",
            "import(\"data/made.xlsx\", columns: [whole])\n",
        ),
        (
            "a_sheet_for_a_text_file",
            "import(\"data/wages.csv\", sheet: 1)\n",
        ),
        (
            "written_and_read_back",
            "dataset(firms).save(\"f.xlsx\")\nimport(\"output/f.xlsx\").describe()\n",
        ),
    ];
    insta::assert_snapshot!(shown(&files, &cases));
}
