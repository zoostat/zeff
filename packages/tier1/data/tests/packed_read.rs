//! Packed files read by `import` (release 0.11.0, step 23c; Language Reference, section 6.1;
//! zeff_open_decisions.md, #117 and #415; testing handbook, section 1.1).
//!
//! The files of `tests/reference/packed/` are packed by `tests/reference/packed_build.py`.
//! `tests/reference/r/packed_read.R` reads the tables in them through R's `gzfile` and `unz` and
//! describes what it found, in `r/packed_read.json`; the first test holds what `import` reads
//! to that, value by value. The later tests are of every shipped file packed both ways, of files
//! that are not whole (cut short at any byte, or with any byte changed, a packed file is read or
//! refused, and never stops the engine), and of every message.

use serde_json::Value as Json;
use zeff_columns::{ColumnType, Table, Value as Cell};
use zeff_data::packed::{Unpack, open};
use zeff_data::reader::{Place, ReadOptions, choose};
use zeff_diagnostics::Span;
use zeff_testkit::{root, run_with};

fn reference(path: &str) -> std::path::PathBuf {
    root().join("tests/reference").join(path)
}

fn place() -> Place<'static> {
    Place {
        path: "data/file",
        span: Span { start: 0, end: 0 },
        file: "main.zeff",
    }
}

/// A packed file read as `import` reads it, with the options given: unpacked, its reader chosen
/// by the name inside, and read.
fn read(
    path: &str,
    bytes: &[u8],
    member: Option<&str>,
    mut options: ReadOptions,
) -> Result<Table, String> {
    let opened = open(path, bytes, None, member, None).map_err(|u| format!("{u:?}"))?;
    let chosen = choose(&opened.name, None, &opened.bytes).map_err(|r| format!("{r:?}"))?;
    chosen.settle(&mut options);
    chosen
        .reader
        .read(&opened.bytes, &options, &place())
        .map(|read| read.table)
        .map_err(|d| d.message.clone())
}

/// A value as R's description writes it.
fn held(table: &Table, name: &str, row: usize) -> Option<String> {
    match table.column(name).unwrap().get(row).unwrap() {
        Cell::Na => None,
        Cell::Int(i) => Some(i.to_string()),
        Cell::Float(x) => Some(format!("{x}")),
        Cell::Str(text) => Some(text.to_owned()),
        Cell::Date(days) => {
            let (y, m, d) = zeff_dates::civil_from_days(days);
            Some(format!("{y:04}-{m:02}-{d:02}"))
        }
        other => panic!("{name}: {other:?} is no value of these files"),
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

/// The class R gives the values of a type Zeff reads.
fn class(ty: ColumnType) -> &'static str {
    match ty {
        ColumnType::Int => "integer",
        ColumnType::Float => "numeric",
        ColumnType::Str => "character",
        ColumnType::Date => "Date",
        other => panic!("{other:?}: no type of these files"),
    }
}

#[test]
fn each_packed_file_is_read_as_r_reads_it_through_gzfile_and_unz() {
    let text = std::fs::read_to_string(reference("r/packed_read.json")).unwrap();
    let json: Json = serde_json::from_str(&text).unwrap();
    let described = json["files"].as_object().unwrap();
    assert_eq!(described.len(), 7);
    for (key, r) in described {
        let (file, member) = match key.split_once(", ") {
            Some((file, member)) => (file, Some(member)),
            None => (key.as_str(), None),
        };
        let bytes = std::fs::read(reference(&format!("packed/{file}"))).unwrap();
        let mut options = ReadOptions::default();
        if file == "semicolon.csv.gz" {
            // R's `read.csv2`: a decimal comma, and so `;` between the values.
            options.text.numbers.decimal = b',';
        }
        let table = read(&format!("data/{file}"), &bytes, member, options)
            .unwrap_or_else(|e| panic!("{key}: {e}"));
        assert_eq!(table.rows() as u64, r["rows"].as_u64().unwrap(), "{key}");
        let names: Vec<&str> = r["names"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_str().unwrap())
            .collect();
        assert_eq!(table.names(), names.as_slice(), "{key}");
        let mut compared = 0;
        for name in names {
            let variable = &r["variables"][name];
            let ty = table.column(name).unwrap().ty();
            assert_eq!(class(ty), variable["class"], "{key} {name}");
            for (row, want) in variable["values"].as_array().unwrap().iter().enumerate() {
                let want = want.as_str().map(str::to_owned);
                let got = held(&table, name, row);
                assert!(
                    same(&got, &want),
                    "{key} {name} row {}: {got:?} and {want:?}",
                    row + 1
                );
                compared += 1;
            }
        }
        zeff_validation::check("import", "r/packed_read.json", key).agreed(
            "a packed file, as R reads it through gzfile or unz: unpacked, each type, each number bit for bit, each text and each date",
            compared,
        );
    }
    // The files of an archive `file:` may name, as R lists them, without the folders and the
    // folder of the Mac's properties.
    for (file, kept) in [
        (
            "several.zip",
            vec!["firms.csv", "people.csv", "scores.json", "notes.txt"],
        ),
        ("folder.zip", vec!["data/people.csv"]),
    ] {
        let listed: Vec<&str> = json["listed"][file]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_str().unwrap())
            .collect();
        let bytes = std::fs::read(reference(&format!("packed/{file}"))).unwrap();
        let ours: Vec<String> = zeff_columns::packed::members(&bytes)
            .unwrap()
            .into_iter()
            .map(|m| m.name)
            .collect();
        assert_eq!(ours, kept, "{file}");
        let r_kept: Vec<&str> = listed
            .into_iter()
            .filter(|n| !n.ends_with('/') && !n.starts_with("__MACOSX/"))
            .collect();
        assert_eq!(ours, r_kept, "{file}");
    }
}

/// A file packed with gzip by stored blocks of deflate, as a packer that does not compress
/// writes it, laid out here so that the test needs no packer: the header, blocks of at most
/// 65,535 bytes, the CRC-32 of the content and its length.
fn gzip_stored(content: &[u8]) -> Vec<u8> {
    let mut out = vec![0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 0xFF];
    let blocks: Vec<&[u8]> = if content.is_empty() {
        vec![&[]]
    } else {
        content.chunks(65_535).collect()
    };
    for (i, block) in blocks.iter().enumerate() {
        out.push(u8::from(i + 1 == blocks.len()));
        let n = block.len() as u16;
        out.extend(n.to_le_bytes());
        out.extend((!n).to_le_bytes());
        out.extend(*block);
    }
    let mut crc = !0u32;
    for &byte in content {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    out.extend((!crc).to_le_bytes());
    out.extend((content.len() as u32).to_le_bytes());
    out
}

#[test]
fn every_shipped_file_packed_either_way_reads_as_the_file_itself() {
    let mut compared = 0;
    // The shipped files, by their checksums' list, read from the folder they ship from.
    let checksums =
        std::fs::read_to_string(root().join("packages/tier1/datasets/data/CHECKSUMS")).unwrap();
    let shipped: Vec<String> = checksums
        .lines()
        .filter_map(|line| line.split_once("  ").map(|(_, name)| name.to_string()))
        // A catalogue of SAS formats holds no data: it is read beside a data file.
        .filter(|name| !name.ends_with(".zip") && !name.ends_with(".sas7bcat"))
        .collect();
    assert!(shipped.len() >= 15, "{shipped:?}");
    for name in shipped {
        let owned = std::fs::read(root().join("packages/tier1/datasets/data").join(&name)).unwrap();
        let bytes = owned.as_slice();
        // The options the examples of `import` give the files that need them.
        let options = || {
            let mut options = ReadOptions::default();
            if name.ends_with(".json") {
                options.json.records = Some("rows".into());
            }
            if name.ends_with(".fwf") {
                options.fixed.widths = Some(vec![6, 6, 6]);
            }
            options
        };
        let plain = read(&name, bytes, None, options()).unwrap();
        let gz = read(&format!("{name}.gz"), &gzip_stored(bytes), None, options()).unwrap();
        let zip = zeff_columns::packed::zip_of(&[("notes.txt", b"x"), (&name, bytes)]).unwrap();
        let zipped = read("data/tables.zip", &zip, Some(&name), options()).unwrap();
        for table in [&gz, &zipped] {
            assert_eq!(table.names(), plain.names(), "{name}");
            assert_eq!(table.rows(), plain.rows(), "{name}");
            for column in plain.names() {
                let a = plain.column(column).unwrap();
                let b = table.column(column).unwrap();
                assert_eq!(a.ty(), b.ty(), "{name} {column}");
                for row in 0..plain.rows() {
                    assert_eq!(
                        format!("{:?}", a.get(row)),
                        format!("{:?}", b.get(row)),
                        "{name} {column} row {row}"
                    );
                    compared += 1;
                }
            }
        }
    }
    assert!(compared > 100_000, "{compared}");
    zeff_validation::check("import", "edge cases", "the shipped files, packed").edge(
        "every shipped data file packed with gzip and in a zip archive of two files",
        "the same frame as the file itself, value for value",
    );
}

#[test]
fn a_packed_file_cut_short_or_with_a_byte_changed_never_stops_the_engine() {
    for file in ["people.csv.gz", "several.zip", "folder.zip"] {
        let whole = std::fs::read(reference(&format!("packed/{file}"))).unwrap();
        let member = (file == "several.zip").then_some("people.csv");
        for end in 0..=whole.len() {
            let _ = read(file, &whole[..end], member, ReadOptions::default());
        }
        for at in 0..whole.len() {
            for byte in [0x00, 0xFF, 0x08, b'P', b'K', 0x1F, 0x8B] {
                let mut changed = whole.clone();
                changed[at] = byte;
                let _ = read(file, &changed, member, ReadOptions::default());
            }
        }
    }
    zeff_validation::check("import", "edge cases", "people.csv.gz, several.zip").edge(
        "a packed file cut short at any byte, or with any one byte changed",
        "read or refused, never a stop",
    );
}

#[test]
fn a_packed_file_stops_unpacking_at_the_limit() {
    let zeros = std::fs::read(reference("packed/zeros.csv.gz")).unwrap();
    let unpacked = 2 + 2 * 1_000_000;
    assert!(zeros.len() < 4_000);
    assert!(matches!(
        open("zeros.csv.gz", &zeros, None, None, Some(unpacked - 1)),
        Err(Unpack::Failed { .. })
    ));
    let opened = open("zeros.csv.gz", &zeros, None, None, Some(unpacked)).unwrap();
    assert_eq!(opened.bytes.len() as u64, unpacked);
    assert_eq!(opened.name, "zeros.csv");
    zeff_validation::check("import", "edge cases", "zeros.csv.gz").edge(
        "a file that unpacks to 2 MB from 2 kB, with a limit one byte short",
        "refused before more than the limit is held",
    );
}

/// A workbook is a packed file too, and the limit of one is the limit of the other (release
/// 0.11.0, step 66). The parts of a workbook are counted by the sizes its directory gives,
/// before a part is unpacked, on its own and inside an archive, and each of the two refusals
/// says what to do.
#[test]
fn a_workbook_whose_parts_unpack_past_the_limit_is_refused() {
    let book = std::fs::read(root().join("packages/tier1/datasets/data/firms.xlsx")).unwrap();
    // What its parts unpack to. R 4.6.0 lists the same seven parts and the same sum, 57,071
    // bytes from a file of 11,206 (`sum(unzip("firms.xlsx", list = TRUE)$Length)`). Every
    // part of this workbook is one a reader opens.
    let parts = zeff_columns::packed::members(&book).unwrap();
    let unpacked: u64 = parts.iter().map(|part| part.size).sum();
    assert_eq!((parts.len(), unpacked, book.len()), (7, 57_071, 11_206));
    assert!(parts.iter().all(|part| {
        [".xml", ".rels"]
            .iter()
            .any(|ending| part.name.ends_with(ending))
    }));
    assert!(unpacked > book.len() as u64);
    assert_eq!(
        open("firms.xlsx", &book, None, None, Some(unpacked - 1)).unwrap_err(),
        Unpack::Workbook { member: None }
    );
    let opened = open("firms.xlsx", &book, None, None, Some(unpacked)).unwrap();
    assert_eq!(opened.bytes.len(), book.len());
    assert!(open("firms.xlsx", &book, None, None, None).is_ok());
    // Named as another format, it is still the bytes of a workbook that would be unpacked.
    assert_eq!(
        open("firms.bin", &book, Some("xlsx"), None, Some(unpacked - 1)).unwrap_err(),
        Unpack::Workbook { member: None }
    );
    // Inside an archive, and packed with gzip.
    let archive = zeff_columns::packed::zip_of(&[("firms.xlsx", &book)]).unwrap();
    assert_eq!(
        open("firms.zip", &archive, None, None, Some(unpacked - 1)).unwrap_err(),
        Unpack::Workbook {
            member: Some("firms.xlsx".to_owned())
        }
    );
    assert!(open("firms.zip", &archive, None, None, Some(unpacked)).is_ok());
    // A picture beside the parts is not unpacked by a reader, and is not counted.
    let mut with_picture: Vec<(String, Vec<u8>)> = parts
        .iter()
        .map(|part| {
            (
                part.name.clone(),
                zeff_columns::packed::unzip(&book, part.index, unpacked).unwrap(),
            )
        })
        .collect();
    with_picture.push(("xl/media/image1.png".to_owned(), vec![0; 300_000]));
    let files: Vec<(&str, &[u8])> = with_picture
        .iter()
        .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
        .collect();
    let pictured = zeff_columns::packed::zip_of(&files).unwrap();
    assert!(open("pictured.xlsx", &pictured, None, None, Some(unpacked)).is_ok());
    // The two messages: with a memory budget, and without one.
    let span = Span { start: 0, end: 0 };
    let refusal = Unpack::Workbook { member: None };
    let with_budget = refusal.diagnostic("data/firms.xlsx", span, None, "main.zeff", Some(2_000));
    assert_eq!(with_budget.code, "Z0704");
    assert_eq!(
        with_budget.message,
        "`data/firms.xlsx` is a workbook whose parts unpack to more than 2.0 kB, a fifth of this run's memory budget of 10.0 kB"
    );
    let without = refusal.diagnostic("data/firms.xlsx", span, None, "main.zeff", None);
    assert_eq!(without.code, "Z0612");
    assert_eq!(
        without.message,
        "`data/firms.xlsx` is a workbook whose parts unpack to more than 4.3 GB, the most `import` unpacks"
    );
    let inside = Unpack::Workbook {
        member: Some("firms.xlsx".to_owned()),
    }
    .diagnostic("data/firms.zip", span, None, "main.zeff", None);
    assert!(
        inside
            .message
            .starts_with("`firms.xlsx` in `data/firms.zip` is a workbook"),
        "{}",
        inside.message
    );
    zeff_validation::check("import", "edge cases", "firms.xlsx").edge(
        "a workbook whose parts unpack to one byte more than the limit of a packed file",
        "refused from the sizes its directory gives, before a part is unpacked",
    );
}

#[test]
fn every_message_of_packed_files() {
    let owned: Vec<(String, Vec<u8>)> = std::fs::read_dir(reference("packed"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .map(|path| {
            (
                format!("data/{}", path.file_name().unwrap().to_str().unwrap()),
                std::fs::read(&path).unwrap(),
            )
        })
        .chain([
            (
                "data/wages.csv".to_string(),
                std::fs::read(reference("packed/several.zip")).unwrap(),
            ),
            (
                "data/book.xlsx".to_string(),
                std::fs::read(root().join("packages/tier1/datasets/data/firms.xlsx")).unwrap(),
            ),
        ])
        .collect();
    let files: Vec<(&str, &[u8])> = owned
        .iter()
        .map(|(path, content)| (path.as_str(), content.as_slice()))
        .collect();
    let scripts = [
        "import(\"data/people.csv.gz\").print()\n",
        "import(\"data/members.csv.gz\").print()\n",
        "import(\"data/semicolon.csv.gz\", decimal: \",\").print()\n",
        "import(\"data/folder.zip\").print()\n",
        "import(\"data/folder.zip\", file: \"people.csv\").describe().print()\n",
        "import(\"data/several.zip\", file: \"scores.json\").print()\n",
        "import(\"data/several.zip\", file: \"firms.csv\", columns: [firm])\n",
        "import(\"data/several.zip\", file: \"notes.txt\", header: false).print()\n",
        "import(\"data/wages.csv\", file: \"firms.csv\").print()\n",
        "import(\"data/several.zip\")\n",
        "import(\"data/wages.csv\")\n",
        "import(\"data/several.zip\", file: \"firm.csv\")\n",
        "import(\"data/several.zip\", file: \"zzz\")\n",
        "import(\"data/people.csv.gz\", file: \"people.csv\")\n",
        "import(\"data/book.xlsx\", file: \"Sheet1\")\n",
        "import(\"zeff:sleep.csv\", file: \"sleep.csv\")\n",
        "import(\"data/several.zip\", file: 3)\n",
        "import(\"data/nested.tar.gz\")\n",
        "import(\"data/twice.csv.gz.zip\")\n",
        "import(\"data/cut.csv.gz\")\n",
        "import(\"data/empty.zip\")\n",
        "import(\"data/encrypted.zip\")\n",
        "import(\"data/bzip2.zip\")\n",
        "import(\"zeff:sleep.zip\")\n",
        "import(\"zeff:sleep.zip\", file: \"sleep.json\", records: \"rows\").head(3).print()\n",
    ];
    let mut out = String::new();
    for script in scripts {
        let outcome = run_with(&files, script);
        out.push_str(&format!(
            "{script}---\n{}{}\n",
            outcome.output.stdout, outcome.output.stderr
        ));
    }
    insta::assert_snapshot!("every_message_of_packed_files", out);
}
