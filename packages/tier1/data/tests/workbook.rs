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

/// A workbook of one sheet whose column `day` holds these numbers in cells of a date, written
/// part by part as Excel writes one.
fn workbook_of_dates(numbers: &[&str]) -> Vec<u8> {
    let mut rows =
        String::from("<row r=\"1\"><c r=\"A1\" t=\"inlineStr\"><is><t>day</t></is></c></row>");
    for (i, number) in numbers.iter().enumerate() {
        let r = i + 2;
        rows.push_str(&format!(
            "<row r=\"{r}\"><c r=\"A{r}\" s=\"1\"><v>{number}</v></c></row>"
        ));
    }
    let sheet = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData>{rows}</sheetData></worksheet>"
    );
    let parts: [(&str, &str); 6] = [
        (
            "[Content_Types].xml",
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/worksheets/sheet1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/></Types>",
        ),
        (
            "_rels/.rels",
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>",
        ),
        (
            "xl/workbook.xml",
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets><sheet name=\"Sheet1\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>",
        ),
        (
            "xl/_rels/workbook.xml.rels",
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet1.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/></Relationships>",
        ),
        ("xl/worksheets/sheet1.xml", &sheet),
        (
            "xl/styles.xml",
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><fonts count=\"1\"><font/></fonts><fills count=\"1\"><fill/></fills><borders count=\"1\"><border/></borders><cellStyleXfs count=\"1\"><xf/></cellStyleXfs><cellXfs count=\"2\"><xf numFmtId=\"0\"/><xf numFmtId=\"14\" applyNumberFormat=\"1\"/></cellXfs></styleSheet>",
        ),
    ];
    let files: Vec<(&str, &[u8])> = parts
        .iter()
        .map(|(name, text)| (*name, text.as_bytes()))
        .collect();
    zeff_columns::packed::zip_of(&files).expect("a small workbook")
}

/// A cell of a date whose number is no day of the calendar is read as NA, and a note counts
/// such cells by why: Excel's 29 February 1900, and a number below zero or past 31 December
/// 9999, which Excel shows as no date (release 0.11.0, step 66). The largest of them is
/// more than can be counted in milliseconds, and stopped the engine before.
#[test]
fn a_date_that_is_no_day_is_read_as_missing_with_a_note() {
    let files = vec![(
        "data/days.xlsx",
        workbook_of_dates(&["45000", "60", "-5", "2958465", "2958466", "1e15", "1e300"]),
    )];
    let outcome = shown(&files, &[("read", "import(\"data/days.xlsx\")\n")]);
    assert!(outcome.contains("=== read (exit 0) ==="), "{outcome}");
    // Each line with one space between its words, whatever the width of the column.
    let lines: Vec<String> = outcome
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect();
    for row in [
        "1 2023-03-15",
        "2 NA",
        "3 NA",
        "4 9999-12-31",
        "5 NA",
        "6 NA",
        "7 NA",
    ] {
        assert!(
            lines.iter().any(|line| line == row),
            "no row `{row}` in\n{outcome}"
        );
    }
    for note in [
        "1 date is read as NA. It is 29 February 1900, a day Excel counts and the calendar never had",
        "4 dates are read as NA. Each holds a number below zero or past 31 December 9999, which Excel shows as no date",
    ] {
        assert!(outcome.contains(note), "no note `{note}` in\n{outcome}");
    }
    assert!(!outcome.contains("Z9001"), "{outcome}");
    zeff_validation::check("import", "edge cases", "days.xlsx").edge(
        "a cell shown as a date whose number is below zero or past 31 December 9999",
        "read as NA, and a note counts such cells",
    );
}
