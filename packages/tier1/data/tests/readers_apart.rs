//! The readers as the browser's build has them (release 0.11.0, steps 19 and 19b; open
//! decision #384): with the feature `readers-apart` the Parquet reader and the unpacking of
//! zstd are left out of the engine's file, and the engine asks the readers' file of the same
//! build for them, and for the writer of Parquet files (step 20). Here are the engine's
//! words on its side of that asking: before the readers have arrived (Z0723), once they are
//! there, and where they stop or end. The
//! readers' file itself is built for the browser alone, so here its answers are made in this
//! program. The tests of the browser's build read every reference file through the real one
//! (`crates/zeff-web/js/worker.test.mjs`). The routine and the test job run this file with
//! the feature on. Without it there is nothing here to run.
#![cfg(feature = "readers-apart")]

use zeff_columns::readers::{Crossing, answer, connect};
use zeff_testkit::{root, run_with};

fn r_file(folder: &str, name: &str) -> Vec<u8> {
    let path = root().join("tests/reference/r").join(folder).join(name);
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

/// The readers' file in this very program: what it would answer, with nothing between.
fn within(question: &[u8], file: &[u8]) -> Crossing {
    Crossing::Answered(answer(question, file))
}

fn stops(_: &[u8], _: &[u8]) -> Crossing {
    Crossing::Stopped
}

fn ends(_: &[u8], _: &[u8]) -> Crossing {
    Crossing::NoRoom
}

/// The way to the readers is one for the whole program, so this is one test.
#[test]
fn the_engine_without_its_readers_with_them_and_where_they_fail() {
    let files = [
        (
            "data/r.parquet",
            r_file("parquet_files", "r_frame_snappy.parquet"),
        ),
        ("data/z.arrow", r_file("arrow_files", "r_frame_zstd.arrow")),
        ("data/l.arrow", r_file("arrow_files", "r_frame.arrow")),
        ("data/m.xlsx", r_file("workbooks", "made.xlsx")),
        ("data/b.ods", r_file("workbooks", "book.ods")),
    ];
    let before = [
        (
            "a Parquet file before the readers: the check passes, the run says so",
            "print(\"before\")\nlet d = import(\"data/r.parquet\")\nprint(d.n_rows())\n",
        ),
        (
            "with columns:, which asks the file's names",
            "let d = import(\"data/r.parquet\", columns: [i, s])\n",
        ),
        (
            "an Arrow file packed with zstd",
            "print(\"before\")\nlet d = import(\"data/z.arrow\")\n",
        ),
        (
            "its names and types are known all the same, from its footer",
            "let d = import(\"data/z.arrow\")\nprint(d.mean(eye))\n",
        ),
        (
            "an Arrow file packed with LZ4 needs no readers",
            "let d = import(\"data/l.arrow\", columns: [i, s])\nprint(d.n_rows())\n",
        ),
        (
            "a Parquet file saved before the writer has come: nothing is written",
            "print(\"before\")\ndataset(sleep).save(\"s.parquet\")\nprint(\"after\")\n",
        ),
        (
            "an Excel workbook saved before the writer has come: nothing is written",
            "print(\"before\")\ndataset(sleep).save(\"s.xlsx\")\nprint(\"after\")\n",
        ),
        (
            "an Excel workbook before the readers: the check passes, the run says so",
            "print(\"before\")\nlet d = import(\"data/m.xlsx\", sheet: \"offset\")\nprint(d.n_rows())\n",
        ),
        (
            "an OpenDocument spreadsheet before the readers",
            "let d = import(\"data/b.ods\")\n",
        ),
        (
            "an Arrow file is written by the engine itself",
            "dataset(sleep).save(\"s.arrow\")\nimport(\"output/s.arrow\").n_rows()\n",
        ),
    ];
    connect(None);
    let mut all = String::from("##### before the readers have arrived\n");
    all.push_str(&shown(&files, &before));

    connect(Some(within));
    all.push_str("##### with the readers\n");
    all.push_str(&shown(
        &files,
        &[
            (
                "a Parquet file",
                "let d = import(\"data/r.parquet\")\nprint(d.n_rows())\nd.describe()\n",
            ),
            (
                "some of its columns, by a range of the file's order",
                "import(\"data/r.parquet\", columns: [s, x..i])\n",
            ),
            (
                "a column it has not",
                "let d = import(\"data/r.parquet\", columns: [i, ss])\n",
            ),
            (
                "a variable it has not, which the check knows from the readers",
                "let d = import(\"data/r.parquet\")\nprint(d.mean(eye))\n",
            ),
            (
                "a Parquet file saved and read back, a panel by unit and time",
                "dataset(sleep).panel(id, group).save(\"s.parquet\")\nimport(\"output/s.parquet\").head(3)\n",
            ),
            (
                "an Excel workbook saved, with its note",
                "dataset(sleep).panel(id, group).save(\"s.xlsx\")\n",
            ),
            (
                "an Excel workbook, a sheet and a range, with its notes",
                "import(\"data/m.xlsx\", sheet: \"extras\", range: \"A1:D3\", na_values: [\"first\"])\n",
            ),
            (
                "a sheet the workbook has not",
                "let d = import(\"data/m.xlsx\", sheet: \"kind\")\n",
            ),
            (
                "a variable it has not, which the check knows from the readers",
                "let d = import(\"data/m.xlsx\", sheet: 2)\nprint(d.mean(c))\n",
            ),
            (
                "an OpenDocument spreadsheet",
                "import(\"data/b.ods\").select([id, span])\n",
            ),
            (
                "an Excel workbook saved and read back",
                "dataset(sleep).save(\"s.xlsx\")\nimport(\"output/s.xlsx\").head(2)\n",
            ),
        ],
    ));

    let read = [
        (
            "a Parquet file",
            "print(\"before\")\nlet d = import(\"data/r.parquet\")\n",
        ),
        (
            "a Parquet file saved",
            "print(\"before\")\ndataset(sleep).save(\"s.parquet\")\n",
        ),
        (
            "an Excel workbook saved",
            "print(\"before\")\ndataset(sleep).save(\"s.xlsx\")\n",
        ),
        (
            "an Excel workbook read",
            "print(\"before\")\nlet d = import(\"data/m.xlsx\")\n",
        ),
    ];
    connect(Some(stops));
    all.push_str("##### where a reader stops on what the file holds\n");
    all.push_str(&shown(&files, &read));
    connect(Some(ends));
    all.push_str("##### where the readers run out of memory\n");
    all.push_str(&shown(&files, &read));
    connect(None);
    insta::assert_snapshot!(all);
}
