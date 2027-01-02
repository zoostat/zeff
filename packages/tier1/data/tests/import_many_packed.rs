//! The files of a zip archive read by one `import`, named by a pattern in `file:` (release
//! 0.12.0, step 14b; open decision #421, point 7; Language Reference, section 6.1).
//!
//! - The stack of an archive's files is the stack of the same files unpacked, but for the
//!   variable `file`, which holds the archive's path and the file's own.
//! - Which files of an archive a pattern names, and in what order.
//! - The archives of a pattern or of a list, each with its files.
//! - Every message of the step.
//!
//! The memory budget over the files together, and the archive judged once, are in the
//! engine's `budget.rs`; the copies kept of each file in its `import_cache.rs`.

use std::path::Path;
use zeff_columns::packed::zip_of;
use zeff_columns::{Table, Value as Cell, read_arrow_file};
use zeff_testkit::{FileSystem, project, run_script};

const JAN: &[u8] = b"id,sales,region\n1,10,north\n2,20,south\n";
const FEB: &[u8] = b"id,sales,region\n3,30.5,north\n4,40,east\n";
const MAR: &[u8] = b"id;sales;bonus\n5;50;1\n6;60;0\n";
const APR: &[u8] = b"id\tsales\tregion\n7\t70\twest\n";

/// How a script ended, what it printed, what it said, and the frame it saved as
/// `output/stack.arrow`, where it saved one.
struct Ran {
    exit_code: i32,
    stdout: String,
    stderr: String,
    table: Option<Table>,
}

fn go(files: &[(&str, &[u8])], script: &str) -> Ran {
    let (fs, project) = project();
    for (path, bytes) in files {
        fs.add_file(format!("/t/{path}"), bytes);
    }
    let outcome = run_script(&fs, &project, "scripts/main.zeff", script);
    Ran {
        exit_code: outcome.exit_code,
        stdout: outcome.output.stdout,
        stderr: outcome.output.stderr,
        table: fs
            .read(Path::new("/t/output/stack.arrow"))
            .ok()
            .map(|bytes| read_arrow_file(&bytes).unwrap().table),
    }
}

/// The frame a call gives, saved and read back.
fn frame_of(files: &[(&str, &[u8])], call: &str) -> (Table, String) {
    let ran = go(files, &format!("{call}.save(\"stack.arrow\")\n"));
    assert_eq!(ran.exit_code, 0, "{call}: {}", ran.stderr);
    (ran.table.unwrap(), ran.stderr)
}

/// The files each row came from, one entry for each run of rows.
fn files_in_order(table: &Table) -> Vec<String> {
    let column = table.column("file").unwrap();
    let mut files: Vec<String> = (0..column.len())
        .map(|row| match column.get(row).unwrap() {
            Cell::Str(text) => text.to_string(),
            other => panic!("row {}: {other:?}", row + 1),
        })
        .collect();
    files.dedup();
    files
}

/// A file packed with gzip in one stored block, laid out here so that the test needs no
/// packer: the header, the block, the CRC-32 of the content and its length.
fn gzip_stored(content: &[u8]) -> Vec<u8> {
    let mut out = vec![0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 0xFF, 1];
    let n = content.len() as u16;
    out.extend(n.to_le_bytes());
    out.extend((!n).to_le_bytes());
    out.extend(content);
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

/// A file that ships with Zeff, as the datasets package keeps it.
fn shipped(name: &str) -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../datasets/data")
            .join(name),
    )
    .unwrap()
}

#[test]
fn the_files_of_an_archive_stack_as_the_same_files_unpacked() {
    // Delimited text of three kinds and a Stata file, as an archive of a year's files is.
    let dta = shipped("sleep.dta");
    let members: Vec<(&str, &[u8])> = vec![
        ("jan.csv", JAN),
        ("feb.csv", FEB),
        ("mar.csv", MAR),
        ("apr.tsv", APR),
        ("sleep.dta", &dta),
    ];
    let archive = zip_of(&members).unwrap();
    let mut files: Vec<(String, &[u8])> = members
        .iter()
        .map(|(name, bytes)| (format!("data/year/{name}"), *bytes))
        .collect();
    files.push(("data/year.zip".to_string(), &archive));
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(path, bytes)| (path.as_str(), *bytes))
        .collect();
    let (packed, said) = frame_of(&files, "import(\"data/year.zip\", file: \"*\")");
    let (unpacked, said_unpacked) = frame_of(&files, "import(\"data/year/*\")");
    // The variable `file` holds the archive's path and the file's own, in the order of the
    // names, which is the order of the files unpacked.
    assert_eq!(
        files_in_order(&packed),
        [
            "data/year.zip/apr.tsv",
            "data/year.zip/feb.csv",
            "data/year.zip/jan.csv",
            "data/year.zip/mar.csv",
            "data/year.zip/sleep.dta"
        ]
    );
    assert_eq!(
        files_in_order(&packed)
            .iter()
            .map(|file| file.replace("year.zip/", "year/"))
            .collect::<Vec<_>>(),
        files_in_order(&unpacked)
    );
    // Every other variable is the same column, with what the files say of it. A column
    // carries the source of its frame, which says what was asked, and is compared apart.
    let names = |table: &Table| -> Vec<String> { table.names().to_vec() };
    assert_eq!(names(&packed), names(&unpacked));
    assert_eq!(packed.rows(), 27);
    let (plain, plain_unpacked) = (
        packed.clone().with_source(""),
        unpacked.clone().with_source(""),
    );
    for name in names(&packed).iter().filter(|name| *name != "file") {
        assert!(
            plain.column(name).unwrap() == plain_unpacked.column(name).unwrap(),
            "{name}"
        );
    }
    assert_eq!(
        plain
            .column("id")
            .unwrap()
            .metadata()
            .get(zeff_columns::MetadataKey::Label),
        Some("Patient")
    );
    // And what is said is the same, but for the names of the files.
    assert_eq!(said.replace("year.zip/", "year/"), said_unpacked);
    assert!(
        said.starts_with(
            "note: 5 files stacked into 27 rows × 7 variables, the first of them `file`: `data/year.zip/apr.tsv` (TSV, 1 row), `data/year.zip/feb.csv` (CSV, 2 rows), `data/year.zip/jan.csv` (CSV, 2 rows), `data/year.zip/mar.csv` (text delimited by `;`, 2 rows), `data/year.zip/sleep.dta` (Stata, version 118, 20 rows) (line 1)\n"
        ),
        "{said}"
    );
    // An option of one format is given to the files of the archive that take it.
    let (typed, _) = frame_of(
        &files,
        "import(\"data/year.zip\", file: \"*.csv\", types: {id: Str})",
    );
    assert_eq!(
        typed.column("id").unwrap().ty(),
        zeff_columns::ColumnType::Str
    );
    // The frame is known by what was asked and by the files that answered.
    let source = packed.metadata().source.clone().unwrap();
    assert!(
        source.starts_with("data/year.zip, file: *, 5 files blake3:"),
        "{source}"
    );
    assert_ne!(
        source.rsplit(' ').next(),
        unpacked
            .metadata()
            .source
            .clone()
            .unwrap()
            .rsplit(' ')
            .next()
    );
}

#[test]
fn a_pattern_names_the_files_of_an_archive_by_name_or_by_their_whole_path() {
    let one: &[u8] = b"n\n1\n";
    // The archive keeps its files in the order they were packed, which is not the order
    // they are read in.
    let archive = zip_of(&[
        ("b.csv", one),
        ("a.csv", one),
        ("in/c.csv", one),
        ("in/deep/d.csv", one),
        ("Zebra.csv", one),
        ("__MACOSX/._a.csv", b"not data"),
        (".hidden.csv", one),
        ("in/.hidden.csv", one),
        ("notes.txt", b"not data"),
        ("a.CSV", one),
    ])
    .unwrap();
    let files: Vec<(&str, &[u8])> = vec![("data/x.zip", &archive)];
    let found = |pattern: &str| -> Vec<String> {
        let (table, _) = frame_of(
            &files,
            &format!("import(\"data/x.zip\", file: \"{pattern}\")"),
        );
        files_in_order(&table)
            .into_iter()
            .map(|file| file.strip_prefix("data/x.zip/").unwrap().to_string())
            .collect()
    };
    // With no `/`, the pattern is matched against the name of each file, in whichever
    // folder of the archive it lies, and the files are read in the order of their paths.
    assert_eq!(
        found("*.csv"),
        ["Zebra.csv", "a.csv", "b.csv", "in/c.csv", "in/deep/d.csv"]
    );
    assert_eq!(
        found("?.csv"),
        ["a.csv", "b.csv", "in/c.csv", "in/deep/d.csv"]
    );
    assert_eq!(found("*.CSV"), ["a.CSV"]);
    // With one, it is matched against the whole path, folder by folder, and neither mark
    // stands for a `/`.
    assert_eq!(found("in/*.csv"), ["in/c.csv"]);
    assert_eq!(found("*/c.csv"), ["in/c.csv"]);
    assert_eq!(found("*/*/*.csv"), ["in/deep/d.csv"]);
    assert_eq!(found("i?/deep/?.csv"), ["in/deep/d.csv"]);
    // A name that begins with a dot is matched only by a pattern that begins with one, and
    // the folder the Mac's packer adds is never among the files.
    assert_eq!(found(".*.csv"), [".hidden.csv", "in/.hidden.csv"]);
    assert_eq!(found("in/.*"), ["in/.hidden.csv"]);
    // One file named by a pattern is a stack of one, with the variable `file`.
    let (table, _) = frame_of(&files, "import(\"data/x.zip\", file: \"Z*\")");
    assert_eq!(table.names(), ["file", "n"]);
    // A name with no mark is one file, as before, with no such variable.
    let (table, _) = frame_of(&files, "import(\"data/x.zip\", file: \"in/c.csv\")");
    assert_eq!(table.names(), ["n"]);
    // `max_files:` is the limit on the files of one archive too.
    let (table, _) = frame_of(
        &files,
        "import(\"data/x.zip\", file: \"?.csv\", max_files: 4)",
    );
    assert_eq!(table.rows(), 4);
}

#[test]
fn the_archives_of_a_pattern_or_of_a_list_give_each_its_files() {
    let first = zip_of(&[("jan.csv", JAN), ("notes.txt", b"x")]).unwrap();
    let second = zip_of(&[("mar.csv", MAR), ("feb.csv", FEB)]).unwrap();
    let files: Vec<(&str, &[u8])> = vec![("data/q1.zip", &first), ("data/q2.zip", &second)];
    // The archives in the order of their names, and in each its files in theirs.
    let (table, said) = frame_of(&files, "import(\"data/q?.zip\", file: \"*.csv\")");
    assert_eq!(
        files_in_order(&table),
        [
            "data/q1.zip/jan.csv",
            "data/q2.zip/feb.csv",
            "data/q2.zip/mar.csv"
        ]
    );
    assert_eq!(table.rows(), 6);
    assert!(
        said.starts_with("note: 3 files stacked into 6 rows × 5 variables"),
        "{said}"
    );
    assert!(
        table
            .metadata()
            .source
            .clone()
            .unwrap()
            .starts_with("data/q?.zip, file: *.csv, 3 files blake3:")
    );
    // A list of archives is read in its own order.
    let (table, _) = frame_of(
        &files,
        "import([\"data/q2.zip\", \"data/q1.zip\"], file: \"*.csv\")",
    );
    assert_eq!(
        files_in_order(&table),
        [
            "data/q2.zip/feb.csv",
            "data/q2.zip/mar.csv",
            "data/q1.zip/jan.csv"
        ]
    );
    assert!(
        table
            .metadata()
            .source
            .clone()
            .unwrap()
            .starts_with("a list of paths, file: *.csv, 3 files blake3:")
    );
    // The limit is on the files, whatever the count of archives.
    let ran = go(
        &files,
        "import(\"data/q?.zip\", file: \"*.csv\", max_files: 2)\n",
    );
    assert_eq!(ran.exit_code, 1);
    assert!(
        ran.stderr.starts_with(
            "error[Z0704]: `*.csv` matches 3 files in the archives that `data/q?.zip` matches, and this `import` reads at most 2\n"
        ),
        "{}",
        ran.stderr
    );
    let ran = go(
        &files,
        "import(\"data/q?.zip\", file: \"*.csv\", max_files: 1)\n",
    );
    assert!(
        ran.stderr.starts_with(
            "error[Z0704]: `data/q?.zip` matches 2 files, and this `import` reads at most 1\n"
        ),
        "{}",
        ran.stderr
    );
}

#[test]
fn every_message_of_the_files_of_an_archive() {
    let year = zip_of(&[("jan.csv", JAN), ("feb.csv", FEB), ("mar.csv", MAR)]).unwrap();
    let clash = zip_of(&[("a.csv", b"id,v\n1,1\n"), ("b.csv", b"id,v\nx,2\n")]).unwrap();
    let bad = zip_of(&[("a.csv", JAN), ("b.sav", b"not an SPSS file at all")]).unwrap();
    let none = zip_of(&[]).unwrap();
    let texts = zip_of(&[("notes.txt", b"x"), ("Data.csv", JAN)]).unwrap();
    let cut = &year[..year.len() / 2];
    let gz = gzip_stored(JAN);
    let workbook = shipped("firms.xlsx");
    let files: Vec<(&str, &[u8])> = vec![
        ("data/year.zip", &year),
        ("data/clash.zip", &clash),
        ("data/bad.zip", &bad),
        ("data/none.zip", &none),
        ("data/texts.zip", &texts),
        ("data/cut.zip", cut),
        ("data/sleep.csv.gz", &gz),
        ("data/firms.xlsx", &workbook),
        ("data/jan.csv", JAN),
        ("data/two/q1.zip", &year),
        ("data/two/q2.zip", &texts),
        ("data/named.xlsx", &year),
    ];
    let scripts = [
        "let d = import(\"data/year.zip\", file: \"*.csv\")\nprint(d)\n",
        "import(\"data/year.zip\", file: \"*.xlsx\")\n",
        "import(\"data/texts.zip\", file: \"d*.csv\")\n",
        "import(\"data/none.zip\", file: \"*\")\n",
        "import(\"data/jan.csv\", file: \"*.csv\")\n",
        "import(\"data/sleep.csv.gz\", file: \"*.csv\")\n",
        "import(\"data/firms.xlsx\", file: \"*.xml\")\n",
        "import(\"data/cut.zip\", file: \"*.csv\")\n",
        "import(\"data/year.zip\", file: \"*.csv\", max_files: 2)\n",
        "import(\"data/clash.zip\", file: \"?.csv\")\n",
        "import(\"data/bad.zip\", file: \"*\")\n",
        "import(\"data/two/*.zip\", file: \"*.csv\").n_rows()\n",
        "import(\"data/two/*.zip\", file: \"j*.csv\")\n",
        "import([\"data/year.zip\", \"data/jan.csv\"], file: \"*.csv\")\n",
        "import(\"data/two/*.zip\", file: \"jan.csv\")\n",
        "import(\"data/year.zip\", file: \"*.csv\", sheet: 2)\n",
        "import(\"data/named.xlsx\", file: \"*.csv\")\n",
        "import(\"data/year.zip\", file: \"*.csv\", format: \"xlsx\")\n",
        "import(\"data/named.xlsx\", file: \"jan.csv\")\n",
        "import(\"data/named.xlsx\", file: \"*.csv\", format: \"csv\").n_rows()\n",
    ];
    let mut out = String::new();
    for script in scripts {
        let ran = go(&files, script);
        out.push_str(&format!("{script}---\n{}{}\n", ran.stdout, ran.stderr));
    }
    insta::assert_snapshot!(out);
}
