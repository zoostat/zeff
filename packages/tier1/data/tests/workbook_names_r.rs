//! `names:` with a list for a workbook, against R's `readxl` (testing handbook, section 1.1;
//! release 0.12.0, step 12d; open decision #491): the cases of
//! `tests/reference/r/workbook_names.R`, each a call of `read_excel` with `col_names` given,
//! read by Zeff with the same names given in the call, give the same names, the same count of
//! rows and the same cells. Every value is text or a whole number, so the comparison is exact.
//!
//! `readxl` reads the row of names as data when names are given, unless `skip` or the range
//! passes over it. Zeff reads the first row as names and replaces them, or reads no row of
//! names with `header: false`: each case says which of the two reads the cells R read.

use serde_json::Value as Json;
use zeff_columns::workbook::Sheet;
use zeff_columns::{ColumnType, Value as Cell};
use zeff_data::reader::{FileRead, Place, ReadOptions, Reader, WorkbookOptions};
use zeff_data::workbook::{ExcelFile, OdsFile};
use zeff_diagnostics::{Diagnostic, Span};
use zeff_testkit::{root, run_with};

/// The reference file of this file, as the validation record names it.
const REFERENCE: &str = "r/workbook_names.json";

fn r_reference() -> Json {
    let path = root().join("tests/reference/r/workbook_names.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

fn workbook(name: &str) -> Vec<u8> {
    let path = root().join("tests/reference/r/workbooks").join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn texts(value: &Json) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect()
}

/// A sheet read as `import` reads it, with names given in the call.
fn read(
    file: &str,
    sheet: Option<&str>,
    header: bool,
    range: Option<&str>,
    given: &[String],
) -> Result<FileRead, Box<Diagnostic>> {
    let mut options = ReadOptions::default();
    options.text.header = header;
    options.text.given = Some(given.to_vec());
    options.workbook = WorkbookOptions {
        sheet: sheet.map(|name| Sheet::Name(name.to_owned())),
        range: range.map(str::to_owned),
        ..WorkbookOptions::default()
    };
    let place = Place {
        path: file,
        span: Span { start: 0, end: 0 },
        file: "",
    };
    let reader: &dyn Reader = if file.ends_with(".ods") {
        &OdsFile
    } else {
        &ExcelFile
    };
    reader.read(&workbook(file), &options, &place)
}

/// A column as the R script wrote it: its class, and every cell as text.
fn column(read: &FileRead, name: &str) -> (&'static str, Vec<String>) {
    let column = read.table.column(name).unwrap();
    let class = match column.ty() {
        ColumnType::Int | ColumnType::Float => "number",
        ColumnType::Str => "text",
        other => panic!("{name}: a column of {other:?}"),
    };
    let cells = (0..column.len())
        .map(|row| match column.get(row) {
            Some(Cell::Int(v)) => v.to_string(),
            Some(Cell::Float(v)) if v == v.round() => format!("{}", v as i64),
            Some(Cell::Str(text)) => text.to_string(),
            other => panic!("{name}, row {}: {other:?}", row + 1),
        })
        .collect();
    (class, cells)
}

#[test]
fn a_sheet_read_with_names_given_in_the_call_is_what_readxl_reads() {
    let reference = r_reference();
    let cases = reference["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 9);
    for case in cases {
        let what = case["name"].as_str().unwrap();
        let file = case["file"].as_str().unwrap();
        let sheet = case["sheet"].as_str();
        let given = texts(&case["given"]);
        let header = case["zeff"]["header"].as_bool().unwrap();
        let range = case["zeff"]["range"].as_str();
        let read = read(file, sheet, header, range, &given)
            .unwrap_or_else(|d| panic!("{what}: {}", d.message));
        let mut compared = 0;
        let names: Vec<String> = read.table.columns().map(|(n, _)| n.clone()).collect();
        assert_eq!(names, texts(&case["names"]), "{what}");
        assert_eq!(names, given, "{what}");
        compared += names.len();
        assert_eq!(
            read.table.rows() as u64,
            case["rows"].as_u64().unwrap(),
            "{what}"
        );
        compared += 1;
        for (name, theirs) in names.iter().zip(case["columns"].as_array().unwrap()) {
            let (class, cells) = column(&read, name);
            assert_eq!(class, theirs["class"].as_str().unwrap(), "{what}: {name}");
            assert_eq!(cells, texts(&theirs["cells"]), "{what}: {name}");
            compared += cells.len() + 1;
        }
        zeff_validation::check("import", REFERENCE, what).agreed(
            "a sheet read with `names:` given as a list, as readxl reads it with `col_names`: the names, the count of rows, the kind of each column and every cell",
            compared,
        );

        // The OpenDocument file that twins a workbook reads to the same table with the same
        // names given.
        if file == "ods_twin.xlsx" {
            let twin = self::read("book.ods", sheet, header, range, &given)
                .unwrap_or_else(|d| panic!("{what}, book.ods: {}", d.message));
            let twin_names: Vec<String> = twin.table.columns().map(|(n, _)| n.clone()).collect();
            assert_eq!(twin_names, names, "{what}");
            for name in &names {
                assert_eq!(column(&twin, name), column(&read, name), "{what}: {name}");
            }
        }
    }

    // A list with another number of names than the sheet has columns is refused, by
    // `readxl` and by Zeff (Z0401, with both counts), with a header and without.
    assert_eq!(reference["too_few"], Json::Bool(true));
    assert_eq!(reference["too_many"], Json::Bool(true));
    let given = texts(&reference["given"]);
    let mut more = given.clone();
    more.push("more".to_owned());
    for (names, said) in [
        (
            &given[..3],
            "`names:` gives 3 names, and `names.xlsx` has 4 columns",
        ),
        (
            &more[..],
            "`names:` gives 5 names, and `names.xlsx` has 4 columns",
        ),
        (
            &given[..1],
            "`names:` gives 1 name, and `names.xlsx` has 4 columns",
        ),
    ] {
        for (sheet, header) in [("items", true), ("bare", false), ("offset", true)] {
            let refused = read("names.xlsx", Some(sheet), header, None, names).unwrap_err();
            assert_eq!(refused.code, "Z0401", "{sheet}");
            assert_eq!(refused.message, said, "{sheet}");
        }
    }
    // The count is that of the range where one is given.
    let refused = read("names.xlsx", Some("items"), true, Some("B1:C6"), &given).unwrap_err();
    assert_eq!(
        refused.message,
        "`names:` gives 4 names, and `names.xlsx` has 2 columns"
    );
    zeff_validation::check("import", REFERENCE, "edge cases").edge(
        "`names:` with fewer or more names than the sheet, or the range, has columns",
        "refused, Z0401, with both counts, as readxl refuses `col_names` of another length",
    );

    // Without names in the call `readxl` makes the two names distinct, `RA1...1` and
    // `RA1...2`. Zeff refuses (Z0605), and its help writes the list that reads the sheet.
    assert_eq!(
        texts(&reference["unnamed"]),
        ["RA1...1", "RA1...2", "RA3", "firm"]
    );
    let mut options = ReadOptions::default();
    options.workbook.sheet = Some(Sheet::Name("items".to_owned()));
    let place = Place {
        path: "names.xlsx",
        span: Span { start: 0, end: 0 },
        file: "",
    };
    let refused = ExcelFile
        .read(&workbook("names.xlsx"), &options, &place)
        .unwrap_err();
    assert_eq!(refused.code, "Z0605");
    assert_eq!(
        refused.message,
        "`names.xlsx` has two columns called `RA1`, in cells A1 and B1"
    );
    zeff_validation::check("import", REFERENCE, "edge cases").edge(
        "a sheet whose first row names two columns alike, read without names in the call",
        "refused, Z0605, naming the two cells, where readxl renames them `RA1...1` and `RA1...2`; the help writes the list of `names:` that reads the sheet",
    );
}

/// The same through `import`, in scripts: what is read, what is refused and in which words,
/// at the list where the fault is the list's.
#[test]
fn names_given_in_the_call_name_the_columns_of_a_sheet() {
    let files: Vec<(&str, Vec<u8>)> = vec![
        ("data/names.xlsx", workbook("names.xlsx")),
        ("data/book.ods", workbook("book.ods")),
        ("data/twin.xlsx", workbook("ods_twin.xlsx")),
    ];
    let files: Vec<(&str, &[u8])> = files.iter().map(|(p, b)| (*p, b.as_slice())).collect();
    let scripts = [
        // The refusal of a repeated name, whose help writes the list and the range that
        // passes over the row of names.
        "import(\"data/names.xlsx\")\n",
        "import(\"data/names.xlsx\", sheet: \"offset\")\n",
        // The advice followed, each way.
        "let d = import(\"data/names.xlsx\", names: [\"RA1\", \"RA2\", \"RA3\", \"firm\"])\nd.print()\nd.mean(RA2)\n",
        "import(\"data/names.xlsx\", header: false, range: \"A2\").describe()\n",
        // A sheet without a row of names, a table away from the corner, and a range.
        "import(\"data/names.xlsx\", sheet: \"bare\", header: false, names: [\"a\", \"b\", \"c\", \"firm\"]).sum(b)\n",
        "import(\"data/names.xlsx\", sheet: \"offset\", names: [\"a\", \"b\", \"c\", \"firm\"]).sum(c)\n",
        "import(\"data/names.xlsx\", range: \"B1:C6\", names: [\"x\", \"y\"]).print()\n",
        // `types:` by a name of the call, and `na_values:` beside the list.
        "import(\"data/names.xlsx\", names: [\"a\", \"b\", \"c\", \"firm\"], types: {b: Float}, na_values: [\"west\"]).describe()\n",
        // An OpenDocument sheet, and its twin.
        "import(\"data/book.ods\", range: \"A1:B4\", names: [\"key\", \"value\"]).sum(key)\n",
        "import(\"data/twin.xlsx\", range: \"A1:B4\", names: [\"key\", \"value\"]).sum(key)\n",
        // Another number of names than the sheet, or the range, has columns.
        "import(\"data/names.xlsx\", names: [\"a\", \"b\", \"c\"])\n",
        "import(\"data/names.xlsx\", names: [\"a\", \"b\", \"c\", \"d\", \"e\"])\n",
        "import(\"data/names.xlsx\", range: \"B1:C6\", names: [\"x\"])\n",
        "import(\"data/book.ods\", names: [\"key\"])\n",
        // The refusals of the list itself, as for text: a name twice, two that differ only
        // in case, and an empty name.
        "import(\"data/names.xlsx\", names: [\"a\", \"b\", \"a\", \"d\"])\n",
        "import(\"data/names.xlsx\", names: [\"a\", \"b\", \"A\", \"d\"])\n",
        "import(\"data/names.xlsx\", names: [\"a\", \"\", \"c\", \"d\"])\n",
        // A name of the first row is no longer a column's once the list replaces it.
        "import(\"data/names.xlsx\", names: [\"a\", \"b\", \"c\", \"d\"]).mean(RA3)\n",
        "import(\"data/names.xlsx\", names: [\"a\", \"b\", \"c\", \"d\"], types: {RA3: Float})\n",
        // Every other file carries its own names.
        "import(\"zeff:sleep.dta\", names: [\"a\", \"b\", \"c\"])\n",
        "import(\"zeff:sleep.sav\", names: [\"a\", \"b\", \"c\"])\n",
    ];
    let mut all = String::new();
    for script in scripts {
        let outcome = run_with(&files, script);
        all.push_str(&format!(
            "{script}--- exit {}\n{}{}\n",
            outcome.exit_code, outcome.output.stdout, outcome.output.stderr
        ));
    }
    insta::assert_snapshot!("names_given_for_a_sheet", all);
}
