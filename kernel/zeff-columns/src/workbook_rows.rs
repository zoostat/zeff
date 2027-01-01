//! A workbook whose rows are not numbered as the format says, read by the place of its rows
//! (open decision #471; release 0.12.0, step 12d).
//!
//! The format of `.xlsx` gives each row of a sheet its number, `<row r="7">`, and each cell
//! its reference, `<c r="B7">`, and says that the number is a whole number written in digits.
//! Some writers print a large number as a number with a decimal point is printed, so that row
//! 1,000,000 is `r="1e6"` and the cell beside it `r="A1e+06"`. The sheet is sound: the number
//! is optional, and a reader that meets a row without one numbers it one more than the row
//! before. R's `readxl` never reads the number of a row, and reads such a sheet. The
//! spreadsheet crate stops at the first such number.
//!
//! This module rewrites the sheets of such a workbook so that the spreadsheet crate reads
//! them: every row number that is not written in digits becomes the number one more than
//! that of the row before it, and the row part of a cell reference that is not written in
//! digits becomes the number of the row the cell is written in, with its column letters kept.
//! Everything else in the archive is carried over byte for byte. A sheet in which every
//! number is written in digits comes through unchanged, so that a workbook the crate refused
//! for another reason is still refused for that reason.

use std::io::{Cursor, Read};

/// What was read by its place, over the sheets of a workbook.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ByPlace {
    /// Rows whose number is not written in digits.
    pub rows: usize,
    /// Cells whose reference has a row part that is not written in digits.
    pub cells: usize,
    /// The first such row number as the workbook writes it, and the first such reference.
    pub first_row: String,
    pub first_cell: String,
}

/// The most a workbook may unpack to and still be rewritten: the size a zip archive of 32
/// bits holds.
const MOST: u64 = u32::MAX as u64;

/// Where the start tag that begins at `lt` ends: the place of its `>`, outside any quoted
/// value.
fn tag_end(xml: &[u8], lt: usize) -> Option<usize> {
    let mut quote = 0u8;
    for (at, &byte) in xml.iter().enumerate().skip(lt + 1) {
        if quote != 0 {
            if byte == quote {
                quote = 0;
            }
        } else if byte == b'"' || byte == b'\'' {
            quote = byte;
        } else if byte == b'>' {
            return Some(at);
        }
    }
    None
}

/// Where `mark` first stands in `xml` at or after `from`.
fn find(xml: &[u8], from: usize, mark: &[u8]) -> Option<usize> {
    let rest = xml.get(from..)?;
    let at = match mark {
        [one] => rest.iter().position(|byte| byte == one),
        _ => rest.windows(mark.len()).position(|window| window == mark),
    };
    at.map(|at| from + at)
}

/// A start tag's name without its prefix, and where its attributes begin.
fn local_name(xml: &[u8], lt: usize, end: usize) -> (&[u8], usize) {
    let name_end = (lt + 1..end)
        .find(|&at| xml[at].is_ascii_whitespace() || xml[at] == b'/')
        .unwrap_or(end);
    let name = &xml[lt + 1..name_end];
    let local = match name.iter().rposition(|&byte| byte == b':') {
        Some(colon) => &name[colon + 1..],
        None => name,
    };
    (local, name_end)
}

/// Where the value of the attribute `r` of a start tag stands, between its quotes. The
/// attributes are those between `from` and `end`.
fn r_value(xml: &[u8], from: usize, end: usize) -> Option<(usize, usize)> {
    let mut at = from;
    loop {
        while at < end && xml[at].is_ascii_whitespace() {
            at += 1;
        }
        if at >= end || xml[at] == b'/' {
            return None;
        }
        let name_start = at;
        while at < end && xml[at] != b'=' && !xml[at].is_ascii_whitespace() {
            at += 1;
        }
        let name = &xml[name_start..at];
        while at < end && xml[at].is_ascii_whitespace() {
            at += 1;
        }
        if at >= end || xml[at] != b'=' {
            return None;
        }
        at += 1;
        while at < end && xml[at].is_ascii_whitespace() {
            at += 1;
        }
        let quote = *xml.get(at).filter(|_| at < end)?;
        if quote != b'"' && quote != b'\'' {
            return None;
        }
        let value_start = at + 1;
        let value_end = (value_start..end).find(|&at| xml[at] == quote)?;
        if name == b"r" {
            return Some((value_start, value_end));
        }
        at = value_end + 1;
    }
}

/// Whether a number is written in digits alone, as the format says a row's number is.
fn in_digits(text: &[u8]) -> bool {
    !text.is_empty() && text.iter().all(u8::is_ascii_digit)
}

/// The number digits write, or the largest there is where they write a larger one.
fn number(digits: &[u8]) -> u64 {
    digits.iter().fold(0u64, |n, &digit| {
        n.saturating_mul(10).saturating_add(u64::from(digit - b'0'))
    })
}

/// Whether a part of the archive is a sheet of cells: its first element is `worksheet`.
/// The beginning of the part is enough.
fn is_sheet(xml: &[u8]) -> bool {
    let mut at = 0;
    while let Some(lt) = find(xml, at, b"<") {
        let rest = &xml[lt..];
        let skip = if rest.starts_with(b"<?") {
            (b"?>".as_slice(), 2)
        } else if rest.starts_with(b"<!--") {
            (b"-->".as_slice(), 3)
        } else if rest.starts_with(b"<!") {
            (b">".as_slice(), 1)
        } else {
            // The first element: its name, which ends at a blank, a `/` or the `>`.
            let Some(end) = (lt + 1..xml.len())
                .find(|&at| xml[at].is_ascii_whitespace() || xml[at] == b'/' || xml[at] == b'>')
            else {
                return false;
            };
            return local_name(xml, lt, end).0 == b"worksheet";
        };
        let Some(end) = find(xml, lt, skip.0) else {
            return false;
        };
        at = end + skip.1;
    }
    false
}

/// A sheet with its rows numbered by their place wherever the number, or the row part of a
/// cell's reference, is not written in digits; `None` where nothing is to change. What was
/// changed is counted in `found`.
///
/// A row that is one empty element, `<row r="7"/>`, is passed over as the spreadsheet crate
/// passes it: it holds no cell and moves no count.
pub(crate) fn sheet_by_place(xml: &[u8], found: &mut ByPlace) -> Option<Vec<u8>> {
    // What is written so far, begun at the first change, and how far `xml` is copied to it.
    let mut out: Option<Vec<u8>> = None;
    let mut copied = 0usize;
    // The number of the row last begun, from 1; 0 before the first.
    let mut row = 0u64;
    let mut at = 0usize;
    while let Some(lt) = find(xml, at, b"<") {
        let rest = &xml[lt..];
        // What is not a start tag is passed over whole, so that nothing in a comment or in
        // text kept as it is reads as a row.
        let skip = if rest.starts_with(b"<!--") {
            Some((b"-->".as_slice(), 3))
        } else if rest.starts_with(b"<![CDATA[") {
            Some((b"]]>".as_slice(), 3))
        } else if rest.starts_with(b"<?") {
            Some((b"?>".as_slice(), 2))
        } else if rest.starts_with(b"</") || rest.starts_with(b"<!") {
            Some((b">".as_slice(), 1))
        } else {
            None
        };
        if let Some((mark, length)) = skip {
            let Some(end) = find(xml, lt, mark) else {
                break;
            };
            at = end + length;
            continue;
        }
        let Some(end) = tag_end(xml, lt) else {
            break;
        };
        at = end + 1;
        let (name, attributes) = local_name(xml, lt, end);
        let empty_element = end > lt + 1 && xml[end - 1] == b'/';
        let replacement: Option<(usize, usize, String)> = match name {
            b"row" if !empty_element => match r_value(xml, attributes, end) {
                Some((start, stop)) if in_digits(&xml[start..stop]) => {
                    row = number(&xml[start..stop]);
                    None
                }
                Some((start, stop)) => {
                    row = row.saturating_add(1);
                    if found.rows == 0 {
                        found.first_row = String::from_utf8_lossy(&xml[start..stop]).into_owned();
                    }
                    found.rows += 1;
                    Some((start, stop, row.to_string()))
                }
                None => {
                    row = row.saturating_add(1);
                    None
                }
            },
            b"c" if row > 0 => match r_value(xml, attributes, end) {
                Some((start, stop)) => {
                    let value = &xml[start..stop];
                    let letters = value
                        .iter()
                        .position(|byte| !byte.is_ascii_alphabetic())
                        .unwrap_or(value.len());
                    let rest = &value[letters..];
                    if letters == 0 || rest.is_empty() || in_digits(rest) {
                        None
                    } else {
                        if found.cells == 0 {
                            found.first_cell = String::from_utf8_lossy(value).into_owned();
                        }
                        found.cells += 1;
                        let column = String::from_utf8_lossy(&value[..letters]);
                        Some((start, stop, format!("{column}{row}")))
                    }
                }
                None => None,
            },
            _ => None,
        };
        if let Some((start, stop, text)) = replacement {
            let out = out.get_or_insert_with(|| Vec::with_capacity(xml.len() + 64));
            out.extend_from_slice(&xml[copied..start]);
            out.extend_from_slice(text.as_bytes());
            copied = stop;
        }
    }
    out.map(|mut out| {
        out.extend_from_slice(&xml[copied..]);
        out
    })
}

/// How much of a part is read to see whether it is a sheet.
const HEAD: u64 = 64 * 1024;

/// A part of the archive: a sheet, left in the archive until it is wanted, or any other
/// part, held as it is.
enum Part {
    Sheet,
    Other(Vec<u8>),
}

/// A sheet of one cell, A1, that holds the position of its part in the archive.
fn marker(index: usize) -> Vec<u8> {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData><row r=\"1\"><c r=\"A1\"><v>{index}</v></c></row></sheetData></worksheet>"
    )
    .into_bytes()
}

/// The entry at `index` unpacked whole, within what is left of [`MOST`].
fn whole<R: Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
    index: usize,
    unpacked: &mut u64,
) -> Option<Vec<u8>> {
    let entry = archive
        .by_index_with_options(index, Default::default())
        .ok()?;
    *unpacked = unpacked.checked_add(entry.size())?;
    if *unpacked > MOST {
        return None;
    }
    let size = usize::try_from(entry.size()).ok()?;
    let mut data = Vec::new();
    data.try_reserve_exact(size).ok()?;
    // One byte past what the directory says, so that a longer entry is an error.
    entry.take(size as u64 + 1).read_to_end(&mut data).ok()?;
    Some(data)
}

/// The archive of the parts, each kept unpacked: a sheet is its marker, but for the one
/// given in `sheet`.
fn archive_of(names: &[&str], parts: &[Part], sheet: Option<(usize, &[u8])>) -> Option<Vec<u8>> {
    let mut writer = zip::pack::Writer::new(Vec::new());
    for (index, (name, part)) in names.iter().zip(parts).enumerate() {
        match (part, sheet) {
            (Part::Other(data), _) => writer.add_stored(name, data).ok()?,
            (Part::Sheet, Some((at, data))) if at == index => writer.add_stored(name, data).ok()?,
            (Part::Sheet, _) => writer.add_stored(name, &marker(index)).ok()?,
        }
    }
    writer.finish().ok()
}

/// The workbook with the rows of one sheet numbered by their place, and what was changed in
/// it; `None` where that sheet has no row to number so, or where the archive cannot be read
/// and written again whole.
///
/// Which part of the archive holds the sheet is for the spreadsheet crate to say, by its own
/// reading of the workbook's parts: `part_of` is given the workbook with every sheet put in
/// the place of a sheet of one cell, which holds the position of its part, and answers with
/// the number it reads from the sheet wanted. The workbook given back holds that sheet
/// rewritten, every other sheet as its sheet of one cell, and every other part as it was:
/// it is read once, for that sheet, and thrown away, so that a workbook of many large sheets
/// costs the work of one. Every entry is kept unpacked.
pub(crate) fn by_place(
    file: &[u8],
    part_of: impl FnOnce(&[u8]) -> Option<usize>,
) -> Option<(Vec<u8>, ByPlace)> {
    let mut archive = zip::ZipArchive::new(Cursor::new(file)).ok()?;
    let names: Vec<Vec<u8>> = archive.file_names_raw().map(<[u8]>::to_vec).collect();
    let names: Vec<&str> = names
        .iter()
        .map(|name| std::str::from_utf8(name).ok())
        .collect::<Option<_>>()?;
    let mut unpacked = 0u64;
    let mut parts = Vec::with_capacity(names.len());
    for index in 0..names.len() {
        let mut head = Vec::new();
        archive
            .by_index_with_options(index, Default::default())
            .ok()?
            .take(HEAD)
            .read_to_end(&mut head)
            .ok()?;
        parts.push(if is_sheet(&head) {
            Part::Sheet
        } else {
            Part::Other(whole(&mut archive, index, &mut unpacked)?)
        });
    }
    let index = part_of(&archive_of(&names, &parts, None)?)?;
    if !matches!(parts.get(index)?, Part::Sheet) {
        return None;
    }
    let mut found = ByPlace::default();
    let rewritten = {
        let sheet = whole(&mut archive, index, &mut unpacked)?;
        sheet_by_place(&sheet, &mut found)?
    };
    let archive = archive_of(&names, &parts, Some((index, &rewritten)))?;
    Some((archive, found))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rewritten(xml: &str) -> (Option<String>, ByPlace) {
        let mut found = ByPlace::default();
        let out = sheet_by_place(xml.as_bytes(), &mut found);
        (out.map(|bytes| String::from_utf8(bytes).unwrap()), found)
    }

    #[test]
    fn a_sheet_numbered_in_digits_is_not_changed() {
        for xml in [
            "",
            "<worksheet><sheetData/></worksheet>",
            "<worksheet><sheetData><row r=\"1\"><c r=\"A1\"><v>1</v></c></row><row r=\"07\"><c r=\"b7\" t=\"s\"><v>0</v></c></row></sheetData></worksheet>",
            // Rows and cells with no number: the spreadsheet crate numbers them by place.
            "<worksheet><sheetData><row><c><v>1</v></c></row><row spans=\"1:2\"><c t=\"n\"><v>2</v></c></row></sheetData></worksheet>",
            // What this module leaves for the spreadsheet crate to refuse: a reference with
            // no letters, with no row, or with a sign of Excel's formulas.
            "<worksheet><sheetData><row r=\"1\"><c r=\"1\"/><c r=\"A\"/><c r=\"$A$1\"/><c r=\"\"/></row></sheetData></worksheet>",
            // A row of one empty element holds no cell and is passed over, whatever its number.
            "<worksheet><sheetData><row r=\"1e6\"/><row r=\"x\" /></sheetData></worksheet>",
            // A cell outside any row.
            "<worksheet><c r=\"A1e6\"/></worksheet>",
            // Other attributes called `r` with a prefix, and other elements.
            "<worksheet><sheetData><row x:r=\"1e6\" r=\"3\"><c x:r=\"A1e6\" r=\"A3\"/><x:f r=\"1e6\"/></row></sheetData></worksheet>",
        ] {
            let (out, found) = rewritten(xml);
            assert_eq!(out, None, "{xml}");
            assert_eq!(found, ByPlace::default(), "{xml}");
        }
    }

    #[test]
    fn a_row_not_numbered_in_digits_takes_the_number_after_the_row_before() {
        // The rows of a writer that prints a large number with an exponent: row 999,999 in
        // digits, then 1e6 and 1.000001e6.
        let (out, found) = rewritten(
            "<worksheet><sheetData><row r=\"999999\"><c r=\"A999999\"><v>1</v></c></row><row r=\"1e6\"><c r=\"A1000000\"><v>2</v></c></row><row r=\"1.000001e6\" spans=\"1:1\"><c><v>3</v></c></row></sheetData></worksheet>",
        );
        assert_eq!(
            out.as_deref(),
            Some(
                "<worksheet><sheetData><row r=\"999999\"><c r=\"A999999\"><v>1</v></c></row><row r=\"1000000\"><c r=\"A1000000\"><v>2</v></c></row><row r=\"1000001\" spans=\"1:1\"><c><v>3</v></c></row></sheetData></worksheet>"
            )
        );
        assert_eq!(
            found,
            ByPlace {
                rows: 2,
                cells: 0,
                first_row: "1e6".to_owned(),
                first_cell: String::new()
            }
        );

        // The first row of the sheet is row 1; a row in digits sets the count, and a row
        // with no number moves it by one, as the spreadsheet crate counts.
        let (out, found) = rewritten(
            "<x:worksheet><x:sheetData><x:row r='1e0'><x:c r='B1'/></x:row><x:row r = \"5\"/><x:row r=\"5\"><x:c/></x:row><x:row><x:c/></x:row><x:row  ht=\"12\"\n r=\"7.0\" ><x:c r=\"A7\"/></x:row><x:row r=\"\"><x:c/></x:row></x:sheetData></x:worksheet>",
        );
        assert_eq!(
            out.as_deref(),
            Some(
                "<x:worksheet><x:sheetData><x:row r='1'><x:c r='B1'/></x:row><x:row r = \"5\"/><x:row r=\"5\"><x:c/></x:row><x:row><x:c/></x:row><x:row  ht=\"12\"\n r=\"7\" ><x:c r=\"A7\"/></x:row><x:row r=\"8\"><x:c/></x:row></x:sheetData></x:worksheet>"
            )
        );
        assert_eq!(found.rows, 3);
        assert_eq!(found.first_row, "1e0");
    }

    #[test]
    fn the_row_of_a_cell_reference_not_written_in_digits_is_the_row_the_cell_is_in() {
        let (out, found) = rewritten(
            "<worksheet><sheetData><row r=\"99999\"><c r=\"A99999\"/></row><row r=\"1e+05\"><c r=\"A1e+05\"><v>1</v></c><c r=\"xfd1e+05\" s=\"2\"><v>2</v></c><c r=\"C100000\"/></row><row r=\"100001\"><c r=\"B1.00001e5\"/></row></sheetData></worksheet>",
        );
        assert_eq!(
            out.as_deref(),
            Some(
                "<worksheet><sheetData><row r=\"99999\"><c r=\"A99999\"/></row><row r=\"100000\"><c r=\"A100000\"><v>1</v></c><c r=\"xfd100000\" s=\"2\"><v>2</v></c><c r=\"C100000\"/></row><row r=\"100001\"><c r=\"B100001\"/></row></sheetData></worksheet>"
            )
        );
        assert_eq!(
            found,
            ByPlace {
                rows: 1,
                cells: 3,
                first_row: "1e+05".to_owned(),
                first_cell: "A1e+05".to_owned()
            }
        );
    }

    #[test]
    fn what_is_not_a_start_tag_is_passed_over() {
        // A comment, text kept as it is, a processing instruction and a declaration hold
        // what reads as a row, and a quoted value holds a `>`.
        let xml = "<?xml version=\"1.0\"?><!DOCTYPE worksheet><!-- <row r=\"1e6\"><c r=\"A1e6\"/> --><worksheet a=\"x>y\"><sheetData><row r=\"2\"><c r=\"A2\" t=\"str\"><v><![CDATA[<row r=\"1e6\">]]></v></c></row><?note <row r=\"1e6\"> ?></sheetData></worksheet>";
        assert_eq!(rewritten(xml).0, None);
        assert!(is_sheet(xml.as_bytes()));
        // A `>` does not end a comment or text kept as it is, so a row written after one
        // inside them is no row.
        let xml = "<worksheet><sheetData><row r=\"1\"><c r=\"A1\"/></row><!-- > <row r=\"x\"><c r=\"Ax\"/> --><row r=\"2\"><c r=\"A2\" t=\"str\"><v><![CDATA[ > <row r=\"y\"><c r=\"Ay\"/> ]]></v></c></row></sheetData></worksheet>";
        assert_eq!(rewritten(xml), (None, ByPlace::default()));
        // Nor does a `>` inside a value end its tag, whichever quote the value is between.
        for quote in ['"', '\''] {
            let sheet = |row: &str, cell: &str| {
                format!(
                    "<worksheet><sheetData><row spans={quote}1>2{quote} r={quote}{row}{quote}><c s={quote}>{quote} r={quote}{cell}{quote}/></row></sheetData></worksheet>"
                )
            };
            let (out, found) = rewritten(&sheet("1e6", "B1e6"));
            assert_eq!(out, Some(sheet("1", "B1")), "{quote}");
            assert_eq!((found.rows, found.cells), (1, 1), "{quote}");
        }
        // A tag that never ends stops the reading where it stands: what came before is
        // rewritten and the rest is carried over.
        for tail in [
            "<row r=\"1e7",
            "<!-- open",
            "<![CDATA[ open",
            "<? open",
            "</row",
        ] {
            let xml = format!("<worksheet><sheetData><row r=\"1e0\"><c/></row>{tail}");
            let (out, found) = rewritten(&xml);
            assert_eq!(
                out,
                Some(format!(
                    "<worksheet><sheetData><row r=\"1\"><c/></row>{tail}"
                )),
                "{tail}"
            );
            assert_eq!(found.rows, 1);
        }
        // An attribute that is not written as one ends the reading of its tag alone.
        for row in [
            "<row r>",
            "<row r=1e6>",
            "<row r=\"1e6>",
            "<row 'r'=\"1e6\">",
            "<row r =>",
        ] {
            let xml = format!("<worksheet><sheetData>{row}<c/></row></sheetData></worksheet>");
            assert_eq!(rewritten(&xml).0, None, "{row}");
        }
    }

    #[test]
    fn a_sheet_is_known_by_its_first_element() {
        assert!(is_sheet(b"<worksheet/>"));
        assert!(is_sheet(b"<worksheet>"));
        // The beginning of a part is enough: its first element need not be whole.
        assert!(is_sheet(
            b"<worksheet xmlns=\"http://schemas.openxmlformats.org/spread"
        ));
        assert!(is_sheet(
            b"\xEF\xBB\xBF<?xml version=\"1.0\"?>\n<!-- made --><x:worksheet xmlns:x=\"u\">"
        ));
        for other in [
            "".as_bytes(),
            b"plain text",
            b"<sst><si><t>worksheet</t></si></sst>",
            b"<workbook><sheets/></workbook>",
            b"<chartsheet/>",
            b"<?xml version=\"1.0\"",
            b"<!-- never closed <worksheet>",
            b"<!DOCTYPE worksheet",
            b"<worksheet",
            b"<x:worksheet",
        ] {
            assert!(!is_sheet(other), "{}", String::from_utf8_lossy(other));
        }
    }

    #[test]
    fn numbers_are_read_from_digits_without_overflow() {
        assert_eq!(number(b"0"), 0);
        assert_eq!(number(b"007"), 7);
        assert_eq!(number(b"1048576"), 1_048_576);
        assert_eq!(number(b"99999999999999999999999999"), u64::MAX);
        assert!(in_digits(b"10"));
        for not in ["", "1e6", "1.0", "+1", " 1", "1 ", "١"] {
            assert!(!in_digits(not.as_bytes()), "{not}");
        }
    }

    /// An archive of parts, packed.
    fn workbook(parts: &[(&str, &[u8])]) -> Vec<u8> {
        zip::pack::archive(parts).unwrap()
    }

    fn parts_of(archive: &[u8]) -> Vec<(String, Vec<u8>)> {
        let mut archive = zip::ZipArchive::new(Cursor::new(archive)).unwrap();
        let names: Vec<String> = archive
            .file_names_raw()
            .map(|raw| String::from_utf8(raw.to_vec()).unwrap())
            .collect();
        names
            .into_iter()
            .enumerate()
            .map(|(index, name)| {
                let mut data = Vec::new();
                archive
                    .by_index_with_options(index, Default::default())
                    .unwrap()
                    .read_to_end(&mut data)
                    .unwrap();
                (name, data)
            })
            .collect()
    }

    #[test]
    fn one_sheet_of_a_workbook_is_rewritten_and_the_rest_carried_over() {
        let good =
            b"<worksheet><sheetData><row r=\"1\"><c r=\"A1\"/></row></sheetData></worksheet>";
        let bad = b"<worksheet><sheetData><row r=\"1e0\"><c r=\"A1e0\"/></row><row r=\"2e0\"><c r=\"A2\"/></row></sheetData></worksheet>";
        let worse =
            b"<worksheet><sheetData><row r=\"x\"><c r=\"B#\"/></row></sheetData></worksheet>";
        // A part that is not a sheet is carried over whatever it holds.
        let strings = b"<sst><si><row r=\"1e6\"><c r=\"A1e6\"/></row></si></sst>";
        let given = workbook(&[
            ("[Content_Types].xml", b"<Types/>"),
            ("xl/sharedStrings.xml", strings),
            ("xl/worksheets/sheet1.xml", good),
            ("xl/worksheets/sheet2.xml", bad),
            ("xl/worksheets/", b""),
            ("xl/worksheets/sheet3.xml", worse),
            (
                "xl/media/image1.png",
                &[0x89, b'P', b'N', b'G', 0, 1, 2, 255],
            ),
        ]);
        let before = parts_of(&given);
        // What the spreadsheet crate is asked: every sheet a sheet of one cell that holds
        // the position of its part, every other part as it was.
        let mut asked = Vec::new();
        let (archive, found) = by_place(&given, |probe| {
            asked = parts_of(probe);
            Some(3)
        })
        .unwrap();
        assert_eq!(asked.len(), before.len());
        for (index, ((name, was), (name_now, is))) in before.iter().zip(&asked).enumerate() {
            assert_eq!(name, name_now);
            if [2, 3, 5].contains(&index) {
                assert_eq!(is, &marker(index), "{name}");
                assert!(is_sheet(is));
                let text = String::from_utf8(is.clone()).unwrap();
                assert!(
                    text.contains(&format!("<c r=\"A1\"><v>{index}</v></c>")),
                    "{text}"
                );
            } else {
                assert_eq!(is, was, "{name}");
            }
        }
        assert_eq!(
            found,
            ByPlace {
                rows: 2,
                cells: 1,
                first_row: "1e0".to_owned(),
                first_cell: "A1e0".to_owned()
            }
        );
        let rewritten: &[u8] = b"<worksheet><sheetData><row r=\"1\"><c r=\"A1\"/></row><row r=\"2\"><c r=\"A2\"/></row></sheetData></worksheet>";
        let after = parts_of(&archive);
        assert_eq!(after.len(), before.len());
        for (index, ((name, was), (name_now, is))) in before.iter().zip(&after).enumerate() {
            assert_eq!(name, name_now);
            match index {
                3 => assert_eq!(is, rewritten, "{name}"),
                2 | 5 => assert_eq!(is, &marker(index), "{name}"),
                _ => assert_eq!(is, was, "{name}"),
            }
        }
        // The other sheet with such rows, by its own part.
        let (archive, found) = by_place(&given, |_| Some(5)).unwrap();
        assert_eq!((found.rows, found.cells), (1, 1));
        assert_eq!(
            (found.first_row.as_str(), found.first_cell.as_str()),
            ("x", "B#")
        );
        assert_eq!(
            parts_of(&archive)[5].1,
            b"<worksheet><sheetData><row r=\"1\"><c r=\"B1\"/></row></sheetData></worksheet>"
        );
        assert_eq!(parts_of(&archive)[3].1, marker(3));

        // No archive is made of a sheet with nothing to number, of a part that is not a
        // sheet, of a position the archive does not have, or where the sheet is not found.
        assert_eq!(by_place(&given, |_| Some(2)), None);
        assert_eq!(by_place(&given, |_| Some(1)), None);
        assert_eq!(by_place(&given, |_| Some(4)), None);
        assert_eq!(by_place(&given, |_| Some(7)), None);
        assert_eq!(by_place(&given, |_| None), None);
        // Nor from what is no archive, from an archive with a part that cannot be read, or
        // from a name that is not text. The spreadsheet crate is not asked.
        let unasked = |_: &[u8]| -> Option<usize> { panic!("asked of an archive not read") };
        assert_eq!(by_place(b"not an archive", unasked), None);
        let mut spoiled = given.clone();
        let first = spoiled.windows(4).position(|w| w == b"PK\x03\x04").unwrap();
        let second = first
            + 1
            + spoiled[first + 1..]
                .windows(4)
                .position(|w| w == b"PK\x03\x04")
                .unwrap();
        // The data of the second entry, the shared strings: its checksum no longer holds.
        let data = second + 30 + "xl/sharedStrings.xml".len();
        spoiled[data + 2] ^= 0xFF;
        assert_eq!(by_place(&spoiled, unasked), None);
        let mut unnamed = given.clone();
        for at in 0..unnamed.len() - 8 {
            if &unnamed[at..at + 8] == b"xl/media" {
                unnamed[at] = 0xFF;
            }
        }
        assert_eq!(by_place(&unnamed, unasked), None);
        // The sheet wanted cannot be read whole.
        let mut spoiled = given.clone();
        let at = spoiled
            .windows(24)
            .position(|w| w == b"xl/worksheets/sheet2.xml")
            .unwrap();
        let last = spoiled.len() - 1;
        spoiled[(at + 24 + 40).min(last)] ^= 0xFF;
        assert_eq!(by_place(&spoiled, |_| Some(3)), None);
    }
}
