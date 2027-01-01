//! A workbook whose rows are not numbered in digits, against R's `readxl` (testing handbook,
//! section 1.1; release 0.12.0, step 12d; open decision #471).
//!
//! `tests/reference/r/workbooks/row_numbers.xlsx` holds one table in five sheets: numbered as
//! the format says, and as four writers that print a row's number with an exponent write it.
//! `tests/reference/r/workbook_rows.R` reads the three sheets `readxl` reads. This file reads
//! the same cells with Zeff and compares the names, the count of rows, the kind of each column
//! and every cell, and then holds the two sheets `readxl` stops at to the table of the sheet
//! numbered in digits. Every value is text or a whole number, so the comparison is exact.

use serde_json::Value as Json;
use zeff_columns::workbook::Sheet;
use zeff_columns::{ColumnType, Value as Cell};
use zeff_data::reader::{FileRead, Place, ReadOptions, Reader, WorkbookOptions};
use zeff_data::workbook::ExcelFile;
use zeff_diagnostics::Span;
use zeff_testkit::{root, run_with};

/// The reference file of this file, as the validation record names it.
const REFERENCE: &str = "r/workbook_rows.json";

const FILE: &str = "row_numbers.xlsx";

fn r_reference() -> Json {
    let path = root().join("tests/reference/r/workbook_rows.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

fn workbook(name: &str) -> Vec<u8> {
    let path = root().join("tests/reference/r/workbooks").join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// A sheet of the workbook read as `import` reads it.
fn read(sheet: &str, header: bool, range: Option<&str>) -> FileRead {
    let mut options = ReadOptions::default();
    options.text.header = header;
    options.workbook = WorkbookOptions {
        sheet: Some(Sheet::Name(sheet.to_owned())),
        range: range.map(str::to_owned),
        ..WorkbookOptions::default()
    };
    let place = Place {
        path: FILE,
        span: Span { start: 0, end: 0 },
        file: "",
    };
    ExcelFile
        .read(&workbook(FILE), &options, &place)
        .unwrap_or_else(|d| panic!("{sheet}: {}", d.message))
}

/// A table as the R script wrote it: its names, and each column's class and cells, a
/// missing cell as `None`.
type Described = (Vec<String>, Vec<(&'static str, Vec<Option<String>>)>);

fn described(read: &FileRead) -> Described {
    let names: Vec<String> = read.table.columns().map(|(n, _)| n.clone()).collect();
    let columns = read
        .table
        .columns()
        .map(|(name, column)| {
            let class = match column.ty() {
                ColumnType::Int | ColumnType::Float => "number",
                ColumnType::Str => "text",
                other => panic!("{name}: a column of {other:?}"),
            };
            let cells = (0..column.len())
                .map(|row| match column.get(row) {
                    Some(Cell::Int(v)) => Some(v.to_string()),
                    Some(Cell::Str(text)) => Some(text.to_string()),
                    Some(Cell::Na) | None => None,
                    other => panic!("{name}, row {}: {other:?}", row + 1),
                })
                .collect();
            (class, cells)
        })
        .collect();
    (names, columns)
}

/// The notes of a reading, but for the one every reading has, which says what was read.
fn notes(read: &FileRead) -> Vec<String> {
    read.messages.iter().map(|d| d.message.clone()).collect()
}

const FORMULAS: &str = "12 formulas are read as the values the spreadsheet saved with them";

#[test]
fn rows_not_numbered_in_digits_are_read_as_readxl_reads_them() {
    let reference = r_reference();
    let sheets: Vec<&str> = reference["sheets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap())
        .collect();
    assert_eq!(sheets, ["plain", "rows", "rows_alone", "cells", "late"]);
    let cases = reference["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 5);
    for case in cases {
        let what = case["name"].as_str().unwrap();
        let sheet = case["sheet"].as_str().unwrap();
        let header = case["zeff"]["header"].as_bool().unwrap();
        let range = case["zeff"]["range"].as_str();
        let read = read(sheet, header, range);
        let (names, columns) = described(&read);
        let theirs: Vec<String> = case["names"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_str().unwrap().to_owned())
            .collect();
        assert_eq!(names, theirs, "{what}");
        assert_eq!(
            read.table.rows() as u64,
            case["rows"].as_u64().unwrap(),
            "{what}"
        );
        let mut compared = names.len() + 1;
        for ((name, (class, cells)), theirs) in names
            .iter()
            .zip(&columns)
            .zip(case["columns"].as_array().unwrap())
        {
            assert_eq!(*class, theirs["class"].as_str().unwrap(), "{what}: {name}");
            let their_cells: Vec<Option<String>> = theirs["cells"]
                .as_array()
                .unwrap()
                .iter()
                .map(|cell| cell.as_str().map(str::to_owned))
                .collect();
            assert_eq!(cells, &their_cells, "{what}: {name}");
            compared += cells.len() + 1;
        }
        zeff_validation::check("import", REFERENCE, what).agreed(
            "a sheet whose rows are numbered with an exponent, as readxl reads it: the names, the count of rows, the kind of each column and every cell",
            compared,
        );
    }

    // The notes: none for the sheet numbered in digits, and for each of the others the
    // count of its own rows, with the first number as the workbook writes it.
    assert_eq!(notes(&read("plain", true, None)), [FORMULAS]);
    assert_eq!(
        notes(&read("rows", true, None)),
        [
            "4 rows of the sheet have a number that is not written in digits, the first `1e1`, and are read by their place among the rows",
            FORMULAS
        ]
    );
    assert_eq!(
        notes(&read("late", true, None)),
        [
            "13 rows of the sheet have a number that is not written in digits, the first `3e0`, and are read by their place among the rows",
            FORMULAS
        ]
    );

    // The two sheets `readxl` stops at are read to the table of the sheet numbered in
    // digits: the rows with no reference on any cell, and the cells whose reference writes
    // its row with an exponent.
    assert_eq!(reference["rows_alone_read"], Json::Bool(false));
    assert_eq!(reference["cells_read"], Json::Bool(false));
    let plain = read("plain", true, None);
    for (sheet, said) in [
        (
            "rows_alone",
            vec![
                "4 rows of the sheet have a number that is not written in digits, the first `1e1`, and are read by their place among the rows",
                FORMULAS,
            ],
        ),
        (
            "cells",
            vec![
                "4 rows of the sheet have a number that is not written in digits, the first `1e+01`, and are read by their place among the rows",
                "16 cells of the sheet have a reference whose row is not written in digits, the first `A1e+01`, and are read in the row they are written in",
                FORMULAS,
            ],
        ),
    ] {
        let read = read(sheet, true, None);
        assert_eq!(described(&read), described(&plain), "{sheet}");
        assert_eq!(
            read.note,
            plain.note.replace(
                "`plain`, 1 of 5",
                &format!("`{sheet}`, {} of 5", if sheet == "cells" { 4 } else { 3 })
            ),
            "{sheet}"
        );
        assert_eq!(notes(&read), said, "{sheet}");
        // A range of such a sheet, and the sheet without a header.
        assert_eq!(
            described(&self::read(sheet, false, Some("A10:D13"))),
            described(&self::read("plain", false, Some("A10:D13"))),
            "{sheet}"
        );
        assert_eq!(
            described(&self::read(sheet, false, None)).1,
            described(&self::read("plain", false, None)).1,
            "{sheet}"
        );
    }
    zeff_validation::check("import", REFERENCE, "edge cases").edge(
        "a sheet whose rows are numbered with an exponent and whose cells carry no reference, at which readxl stops",
        "read by the place of its rows to the table of the same sheet numbered in digits, with a note that counts the rows",
    );
    zeff_validation::check("import", REFERENCE, "edge cases").edge(
        "a sheet whose cell references write their row with an exponent, `A1e+01`, at which readxl stops",
        "read in the row each cell is written in, its column letters kept, to the table of the same sheet numbered in digits, with a note that counts the cells",
    );
}

/// The same through `import`, in scripts, with what is still refused and in which words: a
/// cell that cannot be placed, a workbook cut short, a file of another kind under a
/// workbook's name, and an XML spreadsheet of Excel 2003 under any name.
#[test]
fn a_workbook_is_called_damaged_only_when_it_is() {
    let book = workbook(FILE);
    // An XML spreadsheet of Excel 2003, as Excel writes its first lines.
    let xml_2003 = b"<?xml version=\"1.0\"?>\n<?mso-application progid=\"Excel.Sheet\"?>\n<Workbook xmlns=\"urn:schemas-microsoft-com:office:spreadsheet\"\n xmlns:ss=\"urn:schemas-microsoft-com:office:spreadsheet\">\n <Worksheet ss:Name=\"Sheet1\">\n  <Table>\n   <Row><Cell><Data ss:Type=\"String\">state</Data></Cell><Cell><Data ss:Type=\"Number\">29</Data></Cell></Row>\n  </Table>\n </Worksheet>\n</Workbook>\n".to_vec();
    // The same written by a program that leaves the instruction for Excel out.
    let xml_plain = String::from_utf8(xml_2003.clone())
        .unwrap()
        .replace("<?mso-application progid=\"Excel.Sheet\"?>\n", "")
        .into_bytes();
    let mut with_mark = vec![0xEF, 0xBB, 0xBF];
    with_mark.extend_from_slice(&xml_2003);
    // A workbook with a cell that no reading places, a sheet that ends early, one with an
    // attribute not in quotes, and one with a single row to read by its place.
    let dollar = zeff_columns::packed::zip_of(&[
        ("[Content_Types].xml", b"<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/></Types>".as_slice()),
        ("_rels/.rels", b"<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>"),
        ("xl/workbook.xml", b"<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets><sheet name=\"s\" sheetId=\"1\" r:id=\"rId1\"/><sheet name=\"early\" sheetId=\"2\" r:id=\"rId2\"/><sheet name=\"torn\" sheetId=\"3\" r:id=\"rId3\"/><sheet name=\"one\" sheetId=\"4\" r:id=\"rId4\"/><sheet name=\"lone\" sheetId=\"5\" r:id=\"rId5\"/><sheet name=\"entity\" sheetId=\"6\" r:id=\"rId6\"/></sheets></workbook>"),
        ("xl/_rels/workbook.xml.rels", b"<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet1.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet2.xml\"/><Relationship Id=\"rId3\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet3.xml\"/><Relationship Id=\"rId4\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet4.xml\"/><Relationship Id=\"rId5\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet5.xml\"/><Relationship Id=\"rId6\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet6.xml\"/></Relationships>"),
        ("xl/worksheets/sheet1.xml", b"<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData><row r=\"1e0\"><c r=\"$A$1\"><v>1</v></c></row></sheetData></worksheet>"),
        ("xl/worksheets/sheet2.xml", b"<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData><row r=\"1\"><c r=\"A1\"><v>1</v>"),
        ("xl/worksheets/sheet3.xml", b"<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData><row r=\"1\"><c r=\"A1\" t=s><v>1</v></c></row></sheetData></worksheet>"),
        // One row and one cell to read by place, the row's number between single quotes.
        ("xl/worksheets/sheet4.xml", b"<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData><row r=\"1\"><c r=\"A1\" t=\"inlineStr\"><is><t>x</t></is></c><c r=\"B1\" t=\"inlineStr\"><is><t>y</t></is></c></row><row r='2e0'><c r=\"A2\"><v>5</v></c><c r=\"B2e0\"><v>7</v></c></row><row r=\"3\"><c r=\"A3\"><v>6</v></c><c r=\"B3\"><v>9</v></c></row></sheetData></worksheet>"),
        // Every row numbered in digits, and one cell whose own reference is not.
        ("xl/worksheets/sheet5.xml", b"<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData><row r=\"1\"><c r=\"A1\" t=\"inlineStr\"><is><t>x</t></is></c><c r=\"B1\" t=\"inlineStr\"><is><t>y</t></is></c></row><row r=\"2\"><c r=\"A2\"><v>5</v></c><c r=\"B2e0\"><v>7</v></c></row></sheetData></worksheet>"),
        // A name for a character that XML does not know.
        ("xl/worksheets/sheet6.xml", b"<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData><row r=\"1\"><c r=\"A1\" t=\"str\"><v>&nope;</v></c></row></sheetData></worksheet>"),
    ])
    .unwrap();
    // An archive with a sheet and no workbook to say which sheet it is.
    let lacking = zeff_columns::packed::zip_of(&[(
        "xl/worksheets/sheet1.xml",
        b"<worksheet><sheetData/></worksheet>".as_slice(),
    )])
    .unwrap();
    // The first bytes of a workbook of Excel 97 to 2003, and no more.
    let old = b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1 and no more".to_vec();
    let ods = workbook("book.ods");
    // The workbook with a byte of its first sheet's packed data changed.
    let mut spoiled = book.clone();
    let at = spoiled
        .windows(24)
        .position(|w| w == b"xl/worksheets/sheet1.xml")
        .expect("the first sheet's own header");
    spoiled[at + 24 + 60] ^= 0x55;
    // And with the mark that begins that sheet's entry changed.
    let mut headless = book.clone();
    headless[at - 30] ^= 0x55;
    let files: Vec<(&str, &[u8])> = vec![
        ("data/row_numbers.xlsx", &book),
        ("data/cut.xlsx", &book[..book.len() / 2]),
        ("data/directory.xls", &xml_2003),
        ("data/directory.xml", &xml_2003),
        ("data/directory.csv", &xml_plain),
        ("data/marked.xlsx", &with_mark),
        ("data/dollar.xlsx", &dollar),
        ("data/lacking.xlsx", &lacking),
        ("data/spoiled.xlsx", &spoiled),
        ("data/headless.xlsx", &headless),
        ("data/old.xls", &old),
        ("data/cut.ods", &ods[..ods.len() / 2]),
        ("data/table.xls", b"state,code\nKarnataka,29\n"),
        (
            "data/page.xml",
            b"<?xml version=\"1.0\"?>\n<Workbook><Sheet/></Workbook>\n",
        ),
    ];
    let scripts = [
        // Each sheet read, with the notes of the rows and cells read by their place.
        "import(\"data/row_numbers.xlsx\").sum(tenfold)\n",
        "import(\"data/row_numbers.xlsx\", sheet: \"rows\").sum(tenfold)\n",
        "import(\"data/row_numbers.xlsx\", sheet: 3).tail(4)\n",
        "import(\"data/row_numbers.xlsx\", sheet: \"cells\", range: \"A10:D13\", header: false).print()\n",
        "import(\"data/row_numbers.xlsx\", sheet: \"late\", names: [\"n\", \"firm\", \"units\", \"tenfold\"]).mean(units)\n",
        // What the call asks wrongly of such a sheet is the call's fault.
        "import(\"data/row_numbers.xlsx\", sheet: \"row\")\n",
        "import(\"data/row_numbers.xlsx\", sheet: \"rows\", range: \"10:13\")\n",
        // An XML spreadsheet of Excel 2003, whatever it is called and whatever the call says.
        "import(\"data/directory.xls\")\n",
        "import(\"data/directory.xml\")\n",
        "import(\"data/directory.csv\")\n",
        "import(\"data/marked.xlsx\", sheet: 1)\n",
        "import(\"data/directory.xls\", format: \"csv\")\n",
        "import(\"data/directory.xls\", format: \"excel\")\n",
        // A workbook that is damaged, and the meaning of the reader's words.
        "import(\"data/cut.xlsx\")\n",
        "import(\"data/dollar.xlsx\")\n",
        "import(\"data/dollar.xlsx\", sheet: \"early\")\n",
        "import(\"data/dollar.xlsx\", sheet: \"torn\")\n",
        // One row and one cell of a sheet read by place: the notes say "row" and "cell".
        "import(\"data/dollar.xlsx\", sheet: \"one\").print()\n",
        // A cell alone read so: nothing is said of rows.
        "import(\"data/dollar.xlsx\", sheet: \"lone\").print()\n",
        // A part that is not XML, in the reader's plainest words.
        "import(\"data/dollar.xlsx\", sheet: \"entity\")\n",
        "import(\"data/lacking.xlsx\")\n",
        "import(\"data/spoiled.xlsx\")\n",
        "import(\"data/headless.xlsx\")\n",
        "import(\"data/old.xls\")\n",
        "import(\"data/cut.ods\")\n",
        "import(\"data/table.xls\")\n",
        // XML that is no spreadsheet of Excel is not named as one.
        "import(\"data/page.xml\")\n",
    ];
    let mut all = String::new();
    for script in scripts {
        let outcome = run_with(&files, script);
        all.push_str(&format!(
            "{script}--- exit {}\n{}{}\n",
            outcome.exit_code, outcome.output.stdout, outcome.output.stderr
        ));
    }
    insta::assert_snapshot!("rows_by_place_and_what_is_damaged", all);
}
