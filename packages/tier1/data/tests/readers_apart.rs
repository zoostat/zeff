//! The readers as the browser's build has them (release 0.11.0, steps 19 and 19b; open
//! decision #384): with the feature `readers-apart` the Parquet reader and the unpacking of
//! zstd are left out of the engine's file, and the engine asks the readers' file of the same
//! build for them, and for the writer of Parquet files (step 20). From release 0.12.0, step
//! 11, every Arrow file a script imports is read by the readers' file too (open decision
//! #454), so that a stop on a damaged batch ends there. Here are the engine's
//! words on its side of that asking: before the readers have arrived (Z0723), once they are
//! there, and where they stop or end. The
//! readers' file itself is built for the browser alone, so here its answers are made in this
//! program. The tests of the browser's build read every reference file through the real one
//! (`crates/zeff-web/js/worker.test.mjs`). The routine and the test job run this file with
//! the feature on. Without it there is nothing here to run.
#![cfg(feature = "readers-apart")]

use std::sync::Mutex;
use zeff_columns::IpcError;
use zeff_columns::readers::{Crossing, answer, connect};
use zeff_testkit::{project, root, run_script, run_with};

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

/// The first byte of each question the engine asked of its readers, in the order asked.
static ASKED: Mutex<Vec<u8>> = Mutex::new(Vec::new());

/// The readers' file in this program, which notes each question it is asked.
fn noting(question: &[u8], file: &[u8]) -> Crossing {
    ASKED.lock().unwrap().push(question[0]);
    within(question, file)
}

/// What a question asks for, by its first byte (`zeff_columns::readers`).
fn asked_for(question: u8) -> String {
    match question {
        5 => "the table of an Arrow file".to_owned(),
        9 => "the names of an Arrow file".to_owned(),
        10 => "the names and types of an Arrow file".to_owned(),
        other => format!("question {other}"),
    }
}

/// Runs the scripts one after another on one project, so that a later run finds what an
/// earlier one kept, and shows what each printed and what it asked of the readers.
fn asked(files: &[(&str, Vec<u8>)], cases: &[(&str, &str)]) -> String {
    let (fs, project) = project();
    for (path, bytes) in files {
        fs.add_file(format!("/t/{path}"), bytes);
    }
    let mut shown = String::new();
    for (name, script) in cases {
        ASKED.lock().unwrap().clear();
        let outcome = run_script(&fs, &project, "scripts/main.zeff", script);
        let asked: Vec<String> = ASKED
            .lock()
            .unwrap()
            .iter()
            .map(|q| asked_for(*q))
            .collect();
        shown.push_str(&format!(
            "=== {name} (exit {}) ===\n{}{}--- asked of the readers ---\n{}\n",
            outcome.exit_code,
            outcome.output.stdout,
            outcome
                .output
                .stderr
                .lines()
                .filter(|line| line.starts_with("error"))
                .map(|line| format!("{line}\n"))
                .collect::<String>(),
            if asked.is_empty() {
                "nothing\n".to_owned()
            } else {
                asked.iter().map(|a| format!("{a}\n")).collect()
            }
        ));
    }
    shown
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
        ("data/p.arrow", r_file("arrow_files", "r_frame_plain.arrow")),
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
            "its names and types are not known before the readers either: the check passes",
            "let d = import(\"data/z.arrow\")\nprint(d.mean(eye))\n",
        ),
        (
            "an Arrow file packed with LZ4 waits for the readers too, as every Arrow file does",
            "print(\"before\")\nlet d = import(\"data/l.arrow\", columns: [i, s])\nprint(d.n_rows())\n",
        ),
        (
            "and one that is not packed",
            "print(\"before\")\nlet d = import(\"data/p.arrow\")\nprint(d.n_rows())\n",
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
            "an Arrow file is written by the engine itself, and read back by the readers",
            "dataset(sleep).save(\"s.arrow\")\nprint(\"saved\")\nimport(\"output/s.arrow\").n_rows()\n",
        ),
        (
            "a shipped dataset is the engine's own file, and needs no readers",
            "print(dataset(sleep).n_rows())\n",
        ),
    ];
    connect(None);
    let mut all = String::from("##### before the readers have arrived\n");
    all.push_str(&shown(&files, &before));

    // The readers here are this program, which is built as the engine for the browser is and
    // so unpacks no zstd: an Arrow file packed with it is read through the real readers'
    // file by the tests of the browser's build.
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
            (
                "an Arrow file that is not packed",
                "let d = import(\"data/p.arrow\")\nprint(d.n_rows())\nd.describe()\n",
            ),
            (
                "one packed with LZ4, some of its columns by a range of the file's order",
                "import(\"data/l.arrow\", columns: [s, i..x])\n",
            ),
            (
                "a column an Arrow file has not",
                "let d = import(\"data/p.arrow\", columns: [i, ss])\n",
            ),
            (
                "a variable it has not, which the check knows from the readers",
                "let d = import(\"data/p.arrow\")\nprint(d.mean(eye))\n",
            ),
            (
                "a variable of the file that `columns:` left out, which the check knows too",
                "print(\"before\")\nlet d = import(\"data/p.arrow\", columns: [s, i..x])\nprint(d.mean(x))\nprint(d.mean(b))\n",
            ),
            (
                "an Arrow file saved and read back, with its panel and its labels",
                "dataset(sleep).panel(id, group).save(\"s.arrow\")\nimport(\"output/s.arrow\").describe()\n",
            ),
        ],
    ));

    // What the engine asks of its readers for an Arrow file, and what it never asks: the
    // copy it keeps of an imported frame, the tables of a result it stored, and a sample
    // dataset are its own files, read by its own file (release 0.12.0, step 11).
    connect(Some(noting));
    all.push_str("##### what is asked of the readers for an Arrow file\n");
    let whole = "let d = import(\"data/p.arrow\")\nprint(d.n_rows())\n";
    let fitted = "let m = dataset(sleep).reg(extra ~ group)\nm\n";
    all.push_str(&asked(
        &files,
        &[
            ("an Arrow file, whole", whole),
            ("the same script again", whole),
            (
                "some of its columns",
                "let d = import(\"data/p.arrow\", columns: [s, i..x])\nprint(d.n_cols())\n",
            ),
            (
                "an Arrow file saved and read back",
                "dataset(sleep).save(\"s.arrow\")\nlet b = import(\"output/s.arrow\")\nprint(b.n_rows())\n",
            ),
            ("a fit on a sample dataset", fitted),
            ("the fit again, from the result the engine stored", fitted),
        ],
    ));

    // An Arrow file the engine wrote, as the tables of a stored result are, is read by the
    // engine's own file: with no readers, and asking nothing of them where they are. Only a
    // file packed with zstd, which no engine writes, falls to the readers there.
    let plain = r_file("arrow_files", "r_frame_plain.arrow");
    let packed = r_file("arrow_files", "r_frame_zstd.arrow");
    connect(None);
    let own = zeff_columns::read_arrow_file(&plain).expect("read by the engine's own file");
    assert_eq!(own.table.rows(), 7);
    assert_eq!(
        zeff_columns::read_arrow_file_columns(&plain, None),
        Err(IpcError::NoReaders)
    );
    assert_eq!(
        zeff_columns::read_arrow_file(&packed),
        Err(IpcError::NoReaders)
    );
    connect(Some(noting));
    ASKED.lock().unwrap().clear();
    assert_eq!(zeff_columns::read_arrow_file(&plain).as_ref(), Ok(&own));
    assert_eq!(*ASKED.lock().unwrap(), [] as [u8; 0]);
    assert_eq!(
        zeff_columns::read_arrow_file_columns(&plain, None).as_ref(),
        Ok(&own)
    );
    assert_eq!(*ASKED.lock().unwrap(), [5]);
    // The engine a saved file names comes back from the readers with the table, for an
    // Arrow file and for a Parquet file, so that the frame read in a browser is known as it
    // is elsewhere: by its path alone (open decision #475).
    assert_eq!(own.engine, None);
    let named = zeff_columns::write_arrow_file_by(&own.table, "0.11.0").expect("written");
    let through = zeff_columns::read_arrow_file_columns(&named, None).expect("read");
    assert_eq!(through.engine.as_deref(), Some("0.11.0"));
    assert_eq!(through.table, own.table);
    let as_parquet = zeff_data::parquet::parquet_bytes(&own.table, "0.11.0").expect("written");
    let through = zeff_columns::parquet::read(&as_parquet, None).expect("read");
    assert_eq!(through.contents.engine.as_deref(), Some("0.11.0"));
    let of_r =
        zeff_columns::parquet::read(&r_file("parquet_files", "r_frame_snappy.parquet"), None)
            .expect("read");
    assert_eq!(of_r.contents.engine, None);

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
        (
            "an Arrow file read",
            "print(\"before\")\nlet d = import(\"data/p.arrow\")\n",
        ),
        (
            "some columns of an Arrow file, whose names are asked first",
            "print(\"before\")\nlet d = import(\"data/p.arrow\", columns: [i])\n",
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
