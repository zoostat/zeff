//! Times that write their zone, and names given in the call, against R's readers (testing
//! handbook, section 1.1; release 0.12.0, step 12b; open decisions #459 and #466): the files
//! of `tests/reference/r/import_zones_names.R`, read by Zeff, give the instants `readr` gives
//! in UTC, and the names, rows and sums that `fread`, base R and `readr` give when the names
//! come from the call. Every value is text or a whole number, so the comparison is exact.

use serde_json::Value as Json;
use zeff_columns::{ColumnType, Value as Cell};
use zeff_data::csv::{CsvError, CsvOptions, CsvRead, TypeSpec, csv_schema, read_csv};
use zeff_dates::format_iso_datetime;
use zeff_diagnostics::Severity;
use zeff_testkit::root;

/// The reference file of this file, as the validation record names it.
const REFERENCE: &str = "r/import_zones_names.json";

fn r_reference() -> Json {
    let path = root().join("tests/reference/r/import_zones_names.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

/// A file of the reference, as the R script wrote it.
fn file(name: &str) -> Vec<u8> {
    let path = root()
        .join("tests/reference/r/import_zones_names")
        .join(name);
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

/// The notes and warnings of a reading, a warning with its code before it.
fn said(read: &CsvRead) -> Vec<String> {
    read.messages
        .iter()
        .map(|m| match m.severity {
            Severity::Warning => format!("{} {}", m.code, m.message),
            _ => m.message.clone(),
        })
        .collect()
}

fn counted(n: u64, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

#[test]
fn times_that_write_their_zone_are_the_instants_readr_reads() {
    let reference = r_reference();
    let times = &reference["times"];
    let bytes = file(times["file"].as_str().unwrap());
    let read = read_csv(&bytes, &CsvOptions::default()).unwrap();
    assert_eq!(read.table.rows() as u64, times["rows"].as_u64().unwrap());
    let mut compared = 0;
    let mut with_fread = 0;
    let mut expected: Vec<String> = Vec::new();
    for theirs in times["columns"].as_array().unwrap() {
        let name = theirs["name"].as_str().unwrap();
        let column = read.table.column(name).unwrap();
        assert_eq!(column.ty(), ColumnType::DateTime, "{name}");
        let mine: Vec<String> = (0..column.len())
            .map(|row| match column.get(row) {
                Some(Cell::DateTime(micros)) => format_iso_datetime(micros),
                other => panic!("{name}, row {}: {other:?}", row + 1),
            })
            .collect();
        assert_eq!(mine, texts(&theirs["utc"]), "{name}: as readr reads it");
        compared += mine.len();
        // `fread` is recorded where the offsets are whole hours or none.
        if theirs["fread"].is_array() {
            assert_eq!(mine, texts(&theirs["fread"]), "{name}: as fread reads it");
            with_fread += mine.len();
        }
        // What is said: a note counting the values marked as UTC, and the warning counting
        // the values whose clock was moved, and those alone. The counts are the R script's,
        // made from the text of the file.
        let utc = theirs["marked_utc"].as_u64().unwrap();
        let moved = theirs["moved"].as_u64().unwrap();
        if utc > 0 {
            expected.push(format!(
                "{} of {name} {} marked as UTC, by `Z` or an offset of zero, and {} read as {}",
                counted(utc, "value", "values"),
                if utc == 1 { "is" } else { "are" },
                if utc == 1 { "is" } else { "are" },
                if utc == 1 { "it stands" } else { "they stand" },
            ));
        }
        if moved > 0 {
            expected.push(format!(
                "W0702 {} of {name} had a time-zone offset and {} converted to UTC",
                counted(moved, "value", "values"),
                if moved == 1 { "was" } else { "were" },
            ));
        }
        compared += 2;
    }
    assert_eq!(said(&read), expected);
    // The columns `z` and `zero` draw no warning: every one is a note.
    let warnings: Vec<&str> = read
        .messages
        .iter()
        .filter(|m| m.severity == Severity::Warning)
        .map(|m| m.message.as_str())
        .collect();
    assert_eq!(
        warnings,
        [
            "6 values of hours had a time-zone offset and were converted to UTC",
            "6 values of halves had a time-zone offset and were converted to UTC",
            "2 values of mixed had a time-zone offset and were converted to UTC",
        ]
    );

    let record = zeff_validation::check("import", REFERENCE, "times.csv");
    record.agreed(
        "times written with `Z`, an offset of zero, offsets east and west, a mark in some rows only, and none: each instant in UTC as readr reads it, and the counts of values marked as UTC and of values moved",
        compared,
    );
    record.agreed(
        "the same instants as fread reads them, in the columns whose offsets are whole hours or none",
        with_fread,
    );
    record.edge(
        "a column of times that all end in `Z` or an offset of zero",
        "read as they stand with a note and no warning: W0702 is for an offset that moves the clock",
    );
}

/// The names, the count of rows and the sum of each column of a reading, held to what one
/// of R's readers gives; the count of comparisons.
fn held_to(read: &CsvRead, theirs: &Json, reader: &str) -> usize {
    let names = texts(&theirs["names"]);
    assert_eq!(read.schema.names, names, "{reader}: the names");
    assert_eq!(
        read.table.rows() as u64,
        theirs["rows"].as_u64().unwrap(),
        "{reader}: the rows"
    );
    let sums: Vec<i64> = theirs["sums"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_i64().unwrap())
        .collect();
    for (name, theirs) in names.iter().zip(&sums) {
        let column = read.table.column(name).unwrap();
        assert_eq!(column.ty(), ColumnType::Int, "{reader}: {name}");
        let sum: i64 = (0..column.len())
            .map(|row| match column.get(row) {
                Some(Cell::Int(k)) => k,
                other => panic!("{name}, row {}: {other:?}", row + 1),
            })
            .sum();
        assert_eq!(sum, *theirs, "{reader}: the sum of {name}");
    }
    names.len() + 1 + sums.len()
}

#[test]
fn names_given_in_the_call_name_the_columns_as_r_names_them() {
    let reference = r_reference();
    let names = &reference["names"];
    let given = texts(&names["given"]);
    let with_header = file(names["file"].as_str().unwrap());
    let without = file(names["no_header"].as_str().unwrap());

    // The file as it stands: its header names two columns alike, and it is refused, where
    // each of R's readers goes on in its own way. R is held to what is said of it here.
    match read_csv(&with_header, &CsvOptions::default()) {
        Err(CsvError::RepeatedName { name, positions }) => {
            assert_eq!((name.as_str(), positions), ("RA1", (1, 2)));
        }
        other => panic!("{:?}", other.map(|read| read.schema)),
    }
    assert_eq!(
        texts(&names["unnamed"]["fread"])[..2],
        ["RA1", "RA1"],
        "fread keeps both"
    );
    assert_eq!(
        texts(&names["unnamed"]["base"])[..2],
        ["RA1", "RA1.1"],
        "base R adds a number"
    );
    assert_eq!(
        texts(&names["unnamed"]["readr"])[..2],
        ["RA1...1", "RA1...2"],
        "readr adds the positions"
    );

    // With the names of the call, the header is read and its names are replaced.
    let options = CsvOptions {
        given: Some(given.clone()),
        ..CsvOptions::default()
    };
    let read = read_csv(&with_header, &options).unwrap();
    assert_eq!(read.delim, b'\t');
    // Nothing is said beyond the delimiter: the names are the call's own.
    assert!(
        said(&read).iter().all(|note| !note.contains("RA")),
        "{:?}",
        said(&read)
    );
    let mut compared = 0;
    for reader in ["fread", "base", "readr"] {
        compared += held_to(&read, &names["with_header"][reader], reader);
    }
    // The check of a script reads the same names.
    let (schema, _) = csv_schema(&with_header, &options).unwrap();
    assert_eq!(schema.names, given);
    // A type is declared by a name of the call.
    let typed = CsvOptions {
        types: vec![("RA2".to_owned(), TypeSpec::Float)],
        ..options.clone()
    };
    let read = read_csv(&with_header, &typed).unwrap();
    assert_eq!(read.table.column("RA2").unwrap().ty(), ColumnType::Float);
    assert_eq!(read.table.column("RA1").unwrap().ty(), ColumnType::Int);

    // A file with no line of names, read with `header: false` and the names of the call.
    let options = CsvOptions {
        header: false,
        ..options
    };
    let read = read_csv(&without, &options).unwrap();
    let mut without_header = 0;
    for reader in ["fread", "base", "readr"] {
        without_header += held_to(&read, &names["without_header"][reader], reader);
    }

    // A list of another length is refused, with both counts, whether or not the file has a
    // line of names.
    for (bytes, header) in [(&with_header, true), (&without, false)] {
        for count in [1usize, 5, 7] {
            let list: Vec<String> = (1..=count).map(|i| format!("n{i}")).collect();
            let options = CsvOptions {
                header,
                given: Some(list),
                ..CsvOptions::default()
            };
            match read_csv(bytes, &options) {
                Err(CsvError::NamesCount { given, found }) => {
                    assert_eq!((given, found), (count, 6));
                }
                other => panic!("{:?}", other.map(|read| read.schema)),
            }
            assert!(matches!(
                csv_schema(bytes, &options),
                Err(CsvError::NamesCount { given, found: 6 }) if given == count
            ));
        }
    }

    let record = zeff_validation::check("import", REFERENCE, "items.txt");
    record.agreed(
        "a tab-separated file whose header names two columns alike, read with the names of the call: the names, the rows and the sum of each column as fread(col.names =), read.delim(col.names =) and read_tsv(col_names =, skip = 1) give them",
        compared,
    );
    record.edge(
        "a header that names two columns alike, with no names in the call",
        "Z0605, whose help writes `names: [...]`: fread keeps both names, base R and readr change them",
    );
    record.edge(
        "a list of names of another length than the file has columns",
        "Z0401 with both counts",
    );
    let record = zeff_validation::check("import", REFERENCE, "items_no_header.txt");
    record.agreed(
        "a file with no line of names, read with `header: false` and the names of the call: the names, the rows and the sums as the three readers of R give them",
        without_header,
    );
}
