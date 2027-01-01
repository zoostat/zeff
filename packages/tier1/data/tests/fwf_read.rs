//! Fixed-width text read by `import` (release 0.11.0, step 23b; Language Reference, section
//! 6.1; zeff_open_decisions.md, #414; testing handbook, section 1.1).
//!
//! The files of `tests/reference/fwf/` are written by hand. `tests/reference/r/fwf_read.R`
//! reads each with `readr::read_fwf` and with base R's `read.fwf`, and describes what it found,
//! in `r/fwf_read.json`; the first test holds what `import` reads to both, value by value.
//! Where Zeff reads otherwise on purpose, the place is named in [`Departure`] with the reason,
//! and the test holds R to what it gives there, so that a later R that changes is seen here.
//!
//! The later tests are of files that are not whole (cut short at any byte, or with any byte
//! changed, a file is read or refused, and never stops the engine), and of every message.

use serde_json::Value as Json;
use zeff_columns::{ColumnType, Table, Value as Cell};
use zeff_data::fixed::FixedWidth;
use zeff_data::reader::{FileRead, FixedOptions, Place, ReadOptions, Reader};
use zeff_diagnostics::Span;
use zeff_testkit::{root, run_with};

fn reference(path: &str) -> std::path::PathBuf {
    root().join("tests/reference").join(path)
}

/// Each file with its fields, as the R script gives them: the first and last character of
/// each, counted from 1, their names, and the lines skipped.
fn spec(file: &str) -> (Vec<(usize, usize)>, Vec<&'static str>, usize) {
    match file {
        "people.fwf" => (
            vec![(1, 5), (6, 8), (9, 20), (21, 29), (31, 40), (41, 46)],
            vec!["id", "age", "town", "pay", "day", "flag"],
            0,
        ),
        "skipped.txt" => (
            vec![(1, 3), (5, 10), (13, 13)],
            vec!["id", "score", "group"],
            2,
        ),
        "positions.fwf" => (
            vec![(1, 10), (1, 4), (11, 11), (12, 14)],
            vec!["day", "year", "wave", "n"],
            0,
        ),
        "utf8.fwf" => (
            vec![(1, 8), (9, 10), (11, 14)],
            vec!["name", "n", "drink"],
            0,
        ),
        other => panic!("{other}: no file of the reference"),
    }
}

/// The widths the positions make where the fields follow one another, a gap a negative
/// width: the same fields, given the other way.
fn widths(positions: &[(usize, usize)]) -> Option<Vec<i64>> {
    let mut at = 1;
    let mut widths = Vec::new();
    for &(first, last) in positions {
        if first < at {
            return None;
        }
        if first > at {
            widths.push(-((first - at) as i64));
        }
        widths.push((last - first + 1) as i64);
        at = last + 1;
    }
    Some(widths)
}

fn options(
    widths: Option<Vec<i64>>,
    positions: Option<Vec<(usize, usize)>>,
    names: &[&str],
    skip: usize,
) -> ReadOptions {
    let mut options = ReadOptions {
        fixed: FixedOptions {
            widths,
            positions,
            names: Some(names.iter().map(|n| (*n).to_owned()).collect()),
            names_span: None,
        },
        ..ReadOptions::default()
    };
    options.text.skip = skip;
    options
}

fn try_read(bytes: &[u8], options: &ReadOptions) -> Result<FileRead, String> {
    let place = Place {
        path: "data/file.fwf",
        span: Span { start: 0, end: 0 },
        file: "main.zeff",
    };
    FixedWidth
        .read(bytes, options, &place)
        .map_err(|e| e.message.clone())
}

/// A value as R's description writes it.
fn held(table: &Table, name: &str, row: usize) -> Option<String> {
    match table.column(name).unwrap().get(row).unwrap() {
        Cell::Na => None,
        Cell::Int(i) => Some(i.to_string()),
        Cell::Float(x) => Some(format!("{x}")),
        Cell::Bool(b) => Some(if b { "TRUE" } else { "FALSE" }.to_owned()),
        Cell::Str(text) => Some(text.to_owned()),
        Cell::Date(days) => {
            let (y, m, d) = zeff_dates::civil_from_days(days);
            Some(format!("{y:04}-{m:02}-{d:02}"))
        }
        other => panic!("{name}: {other:?} is no value of fixed-width text"),
    }
}

/// The same value, where both are numbers, by the double each names.
fn same(got: &Option<String>, want: &Option<String>) -> bool {
    match (got, want) {
        (Some(g), Some(w)) => match (g.parse::<f64>(), w.parse::<f64>()) {
            (Ok(a), Ok(b)) => a.to_bits() == b.to_bits(),
            _ => g == w,
        },
        (g, w) => g == w,
    }
}

/// The classes of R that the type Zeff reads may stand for: `readr` reads every number as a
/// double, and `read.fwf` guesses no dates and no logicals.
fn classes(ty: ColumnType, reader: &str) -> &'static [&'static str] {
    match (ty, reader) {
        (ColumnType::Int, "readr") => &["numeric"],
        (ColumnType::Int, _) => &["integer"],
        (ColumnType::Float, _) => &["numeric"],
        (ColumnType::Str, _) => &["character"],
        (ColumnType::Date, "readr") => &["Date"],
        (ColumnType::Bool, "readr") => &["logical"],
        (ColumnType::Date | ColumnType::Bool, _) => &["character"],
        (other, _) => panic!("{other:?}: no type of fixed-width text"),
    }
}

/// Where Zeff reads otherwise than R, on purpose.
#[derive(Debug, PartialEq, Clone, Copy)]
enum Departure {
    /// A blank line: both readers of R give a row of nothing but `NA`; Zeff passes over it
    /// with a note, as it does in delimited text.
    BlankLine,
    /// `readr` keeps a number written with leading zeros, `001`, as text; Zeff reads it as
    /// the number, as it does in delimited text.
    LeadingZeros,
    /// `readr` counts bytes, not characters, and cuts a letter of two bytes in half; Zeff and
    /// `read.fwf` count characters.
    Bytes,
    /// `read.fwf` guesses no dates and no logicals: they stay text there.
    TextForDatesAndLogicals,
}

#[test]
fn fixed_width_files_are_read_as_r_reads_them_but_where_named() {
    let text = std::fs::read_to_string(reference("r/fwf_read.json")).unwrap();
    let description: Json = serde_json::from_str(&text).unwrap();
    assert!(
        description["reference"]["software"]
            .as_str()
            .unwrap()
            .starts_with("R version 4.6.0")
    );
    assert_eq!(description["reference"]["readr"], "2.2.0");
    let files = description["files"].as_object().unwrap();
    assert_eq!(files.len(), 4);
    let mut met = Vec::new();
    for (file, readings) in files {
        let bytes = std::fs::read(reference(&format!("fwf/{file}"))).unwrap();
        let (positions, names, skip) = spec(file);
        // Read by the positions, and, where the fields follow one another, by the widths too:
        // the two give one frame.
        let by_positions = try_read(
            &bytes,
            &options(None, Some(positions.clone()), &names, skip),
        )
        .unwrap_or_else(|e| panic!("{file}: {e}"));
        if let Some(widths) = widths(&positions) {
            let by_widths = try_read(&bytes, &options(Some(widths), None, &names, skip)).unwrap();
            assert_eq!(
                by_widths.table, by_positions.table,
                "{file}: widths and positions"
            );
            assert_eq!(by_widths.messages, by_positions.messages, "{file}");
        }
        let table = &by_positions.table;
        assert_eq!(table.names(), names.as_slice(), "{file}");
        for (reader, want) in readings.as_object().unwrap() {
            let mut compared = 0;
            let mut rows: Vec<usize> = (0..want["rows"].as_u64().unwrap() as usize).collect();
            if file == "people.fwf" {
                // The sixth line of the file is blank.
                met.push(Departure::BlankLine);
                for variable in want["variables"].as_object().unwrap().values() {
                    assert!(variable["values"][5].is_null(), "{file} {reader}");
                }
                rows.remove(5);
            }
            assert_eq!(rows.len(), table.rows(), "{file} {reader}");
            for (name, variable) in want["variables"].as_object().unwrap() {
                let class = variable["class"].as_str().unwrap();
                let ty = table.column(name).unwrap().ty();
                let values = variable["values"].as_array().unwrap();
                let r: Vec<Option<String>> = rows
                    .iter()
                    .map(|&row| values[row].as_str().map(str::to_owned))
                    .collect();
                let ours: Vec<Option<String>> = (0..table.rows())
                    .map(|row| held(table, name, row))
                    .collect();
                if reader == "readr" && file == "utf8.fwf" {
                    met.push(Departure::Bytes);
                    if name == "drink" {
                        assert_eq!(r[0].as_deref(), Some("2caf"));
                        assert_eq!(r[2].as_deref(), Some("5na<c3>"));
                    }
                    continue;
                }
                if reader == "readr" && file == "positions.fwf" && name == "n" {
                    met.push(Departure::LeadingZeros);
                    assert_eq!(class, "character");
                    assert_eq!(
                        r,
                        [Some("001".into()), Some("002".into()), Some("003".into())]
                    );
                    assert_eq!(ours, [Some("1".into()), Some("2".into()), Some("3".into())]);
                    compared += 3;
                    continue;
                }
                assert!(
                    classes(ty, reader).contains(&class),
                    "{file} {reader} {name}: {class} and {ty:?}"
                );
                if reader == "read.fwf" && matches!(ty, ColumnType::Date | ColumnType::Bool) {
                    met.push(Departure::TextForDatesAndLogicals);
                    // The text R keeps is what the file writes, which Zeff read as the value:
                    // the same day, and `true` or `TRUE` as TRUE.
                    for (got, want) in ours.iter().zip(&r) {
                        let want = want.as_ref().map(|w| w.to_uppercase());
                        assert_eq!(got, &want, "{file} {name}");
                    }
                    continue;
                }
                for (row, (got, want)) in ours.iter().zip(&r).enumerate() {
                    assert!(
                        same(got, want),
                        "{file} {reader} {name} row {}: {got:?} and {want:?}",
                        row + 1
                    );
                    compared += 1;
                }
            }
            if compared > 0 {
                zeff_validation::check("import", "r/fwf_read.json", &format!("{file} ({reader})")).agreed(
                    "a fixed-width file written by hand, as R reads it: the fields cut, each type, each number bit for bit, each text and each date, apart from the departures named",
                    compared,
                );
            }
        }
    }
    met.sort_by_key(|d| format!("{d:?}"));
    met.dedup();
    assert_eq!(met.len(), 4, "every departure is met: {met:?}");
}

#[test]
fn the_schema_is_the_types_the_reading_gives() {
    let bytes = std::fs::read(reference("fwf/people.fwf")).unwrap();
    let (positions, names, skip) = spec("people.fwf");
    let options = options(None, Some(positions), &names, skip);
    let read = try_read(&bytes, &options).unwrap();
    let place = Place {
        path: "data/file.fwf",
        span: Span { start: 0, end: 0 },
        file: "main.zeff",
    };
    let schema = FixedWidth.schema(&bytes, &options, &place).unwrap();
    let read_as: Vec<(String, ColumnType)> = read
        .table
        .columns()
        .map(|(name, column)| (name.to_owned(), column.ty()))
        .collect();
    assert_eq!(schema.columns, read_as);
}

#[test]
fn a_file_cut_short_or_with_a_byte_changed_never_stops_the_engine() {
    let whole = std::fs::read(reference("fwf/people.fwf")).unwrap();
    let (positions, names, skip) = spec("people.fwf");
    let options = options(None, Some(positions), &names, skip);
    for end in 0..=whole.len() {
        let _ = try_read(&whole[..end], &options);
    }
    for at in 0..whole.len() {
        for byte in [b'"', b',', b'\n', b'\r', 0xff, 0xc3, b' ', b'x'] {
            let mut changed = whole.clone();
            changed[at] = byte;
            let _ = try_read(&changed, &options);
        }
    }
    zeff_validation::check("import", "edge cases", "people.fwf").edge(
        "a fixed-width file cut short at any byte, or with any one byte changed",
        "read or refused, never a stop",
    );
}

#[test]
fn every_message_of_fixed_width_text_that_is_read() {
    let people = std::fs::read(reference("fwf/people.fwf")).unwrap();
    let owned: Vec<(&str, Vec<u8>)> = vec![
        ("data/people.fwf", people.clone()),
        ("data/people.txt", people),
        (
            "data/comma.fwf",
            b"  1Cafe, Bath\n  2\"Q\" Inn   \n".to_vec(),
        ),
        ("data/latin.fwf", b"  1caf\xe9\n".to_vec()),
        ("data/bom.fwf", b"\xef\xbb\xbf  1  2\n".to_vec()),
        ("data/crlf.fwf", b"  1  2\r\n  3  4\r\n".to_vec()),
        ("data/empty.fwf", Vec::new()),
        ("data/codes.fwf", b"  1 -99\n  2  15\n  3 -99\n".to_vec()),
        ("data/grouped.fwf", b"  1 1,250\n  2   980\n".to_vec()),
        ("data/misfit.fwf", b"  1  12\n  2  x\n".to_vec()),
    ];
    let files: Vec<(&str, &[u8])> = owned
        .iter()
        .map(|(path, content)| (*path, content.as_slice()))
        .collect();
    let all = "names: [\"id\", \"age\", \"town\", \"pay\", \"day\", \"flag\"]";
    let scripts = [
        format!("import(\"data/people.fwf\", widths: [5, 3, 12, 9, -1, 10, 6], {all}).print()\n"),
        format!("import(\"data/people.fwf\", positions: [[1, 5], [6, 8], [9, 20], [21, 29], [31, 40], [41, 46]], {all}).describe().print()\n"),
        "import(\"data/people.txt\", widths: [5, 3, 12]).print()\n".to_string(),
        "import(\"data/people.txt\", positions: [[31, 40], [31, 34]], names: [\"day\", \"year\"], skip: 2).print()\n".to_string(),
        "import(\"data/comma.fwf\", widths: [3, 10], names: [\"id\", \"inn\"]).print()\n".to_string(),
        "import(\"data/latin.fwf\", widths: [3, 4])\n".to_string(),
        "import(\"data/latin.fwf\", widths: [3, 4], encoding: \"latin1\").print()\n".to_string(),
        "import(\"data/bom.fwf\", widths: [3, 3]).print()\n".to_string(),
        "import(\"data/crlf.fwf\", widths: [3, 3]).print()\n".to_string(),
        "import(\"data/empty.fwf\", widths: [3, 3]).print()\n".to_string(),
        "import(\"data/codes.fwf\", widths: [3, 4], names: [\"id\", \"score\"], na_values: [-99]).print()\n".to_string(),
        "import(\"data/grouped.fwf\", widths: [3, 6], names: [\"id\", \"pay\"], thousands: \",\").print()\n".to_string(),
        "import(\"data/misfit.fwf\", widths: [3, 4], names: [\"id\", \"n\"], types: {n: Int})\n".to_string(),
        "import(\"data/people.txt\", widths: [5, 3], names: [\"id\", \"age\"], types: {agee: Int})\n".to_string(),
        "import(\"data/people.fwf\", widths: [5, 3], names: [\"id snake\", \"Age\"], names: snake)\n".to_string(),
        "import(\"data/people.fwf\")\n".to_string(),
        "import(\"data/people.txt\", format: \"fwf\")\n".to_string(),
        "import(\"data/people.txt\", format: \"csv\", widths: [5])\n".to_string(),
        "import(\"data/people.fwf\", widths: [5, 3], names: [\"a\"])\n".to_string(),
        "import(\"data/people.fwf\", widths: [5, -3], names: [\"a\", \"b\"])\n".to_string(),
        "import(\"data/people.fwf\", widths: [5, 0])\n".to_string(),
        "import(\"data/people.fwf\", widths: [-5])\n".to_string(),
        "import(\"data/people.fwf\", widths: [5, \"3\"])\n".to_string(),
        "import(\"data/people.fwf\", widths: 5)\n".to_string(),
        "import(\"data/people.fwf\", positions: [[0, 5]])\n".to_string(),
        "import(\"data/people.fwf\", positions: [[5, 1]])\n".to_string(),
        "import(\"data/people.fwf\", positions: [[1, 5], 6])\n".to_string(),
        "import(\"data/people.fwf\", positions: [[1, 5, 6]])\n".to_string(),
        "import(\"data/people.fwf\", positions: [])\n".to_string(),
        "import(\"data/people.fwf\", widths: [5], positions: [[1, 5]])\n".to_string(),
        "import(\"data/people.fwf\", widths: [5], names: [\"a\", 1])\n".to_string(),
        "import(\"data/people.fwf\", widths: [5, 3], names: [\"a\", \"a\"])\n".to_string(),
        "import(\"data/people.fwf\", widths: [5], names: [\" \"])\n".to_string(),
        "import(\"data/people.fwf\", widths: [5], header: false)\n".to_string(),
        "import(\"data/people.fwf\", widths: [5], delim: \";\")\n".to_string(),
        "import(\"data/people.fwf\", widths: [5], sheet: 1)\n".to_string(),
        // A list of names is for text, delimited or fixed-width, and no other file (#466).
        "import(\"zeff:sleep.dta\", names: [\"a\", \"b\", \"c\"])\n".to_string(),
        "import(\"data/people.fwf\", widths: [5, 3], names: [\"id\", \"Id\"])\n".to_string(),
        "import(\"zeff:sleep.fwf\", widths: [6, 6, 6], names: [\"extra\", \"group\", \"id\"]).head(3).print()\n".to_string(),
    ];
    let mut out = String::new();
    for script in &scripts {
        let outcome = run_with(&files, script);
        out.push_str(&format!(
            "{script}---\n{}{}\n",
            outcome.output.stdout, outcome.output.stderr
        ));
    }
    insta::assert_snapshot!("every_message_of_fixed_width_text_that_is_read", out);
}

/// Fixed-width text is read by the reader of delimited text once its fields are cut, so a
/// field that is empty in the first 1,000 lines is guessed from its first values as a column
/// of a CSV file is (open decision #458). A file has no line of names, so the line of a row
/// is its row.
#[test]
fn a_field_empty_in_its_first_lines_is_guessed_from_its_values() {
    let mut text = String::new();
    for row in 1..=1_300usize {
        let late = if row > 1_100 {
            format!("{:6}", row * 2)
        } else {
            " ".repeat(6)
        };
        text.push_str(&format!("{row:5}{late}      \n"));
    }
    let outcome = run_with(
        &[("data/late.txt", text.as_bytes())],
        "let d = import(\"data/late.txt\", widths: [5, 6, 6], names: [\"id\", \"late\", \"never\"])\nd.mean(late)\n",
    );
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    // The mean of twice the rows 1,101 to 1,300.
    assert_eq!(outcome.output.stdout, "2401\n");
    let stderr = &outcome.output.stderr;
    assert!(
        stderr.contains("note: late read as Int: its first 1,000 rows hold no value, and its type is guessed from the values that begin at data row 1,101 (line 1,101) (line 1)\n"),
        "{stderr}"
    );
    assert!(
        stderr.contains("note: never read as Str: it holds no value in any row (line 1)\n"),
        "{stderr}"
    );
}
