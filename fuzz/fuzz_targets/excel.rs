//! Any bytes go to the reader of Excel workbooks (release 0.11.0, step 21b), which must
//! answer with a table or a refusal, never a stop: `.xlsx` and `.xlsm`, the binary `.xlsb`,
//! and `.xls` of Excel 97 to 2003, each cut short or with parts that are not what their names
//! say. The first byte chooses `sheet:` (none, a number, a name), `range:` (none, one cell, a
//! rectangle, any text), `header:`, the missing codes, and how the file is given: as it is,
//! or as the parts of an `.xlsx` workbook, which are packed here (`shared/reading.rs`, which
//! also says what every target of a reader holds besides).
#![no_main]

#[path = "shared/reading.rs"]
mod reading;

use libfuzzer_sys::fuzz_target;
use zeff_columns::workbook::Sheet;
use zeff_data::reader::ReadOptions;

/// The parts of a workbook of one sheet, in the order the pieces are given.
const PARTS: [&str; 7] = [
    "[Content_Types].xml",
    "_rels/.rels",
    "xl/workbook.xml",
    "xl/_rels/workbook.xml.rels",
    "xl/worksheets/sheet1.xml",
    "xl/sharedStrings.xml",
    "xl/styles.xml",
];

fuzz_target!(|data: &[u8]| {
    let [how, rest @ ..] = data else {
        return;
    };
    let mut options = ReadOptions::default();
    let mut file = rest;
    options.workbook.sheet = match how >> 1 & 3 {
        1 => Some(Sheet::Number(usize::from(how >> 6))),
        2 => Some(Sheet::Name("Sheet1".to_string())),
        3 => {
            let (name, after) = reading::line(file);
            file = after;
            Some(Sheet::Name(name))
        }
        _ => None,
    };
    options.workbook.range = match how >> 3 & 3 {
        1 => Some("B2".to_string()),
        2 => Some("A1:C4".to_string()),
        3 => {
            let (range, after) = reading::line(file);
            file = after;
            Some(range)
        }
        _ => None,
    };
    options.text.header = how & 0b0010_0000 == 0;
    if how >> 6 == 3 {
        options.text.na_values = vec!["-99".to_string(), "x".to_string()];
    }
    if how & 1 == 0 {
        reading::ask(reading::reader("xlsx"), "data/file.xlsx", file, &options);
    } else {
        let packed = reading::archive(&PARTS, file);
        reading::ask(reading::reader("xlsx"), "data/file.xlsx", &packed, &options);
    }
});
