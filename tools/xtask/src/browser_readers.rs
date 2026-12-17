//! What `cargo run -p xtask -- browser-files <folder> --readers <module>` writes for the
//! readers' file of the browser's build (release 0.11.0, step 19b).
//!
//! The readers' file itself, finished from the module the compiler wrote and named as the
//! engine asks for it. The same module as the file of another build, which the tests give to
//! be refused. And the proof the tests need: every Parquet file R wrote for the reference
//! (`tests/reference/r/parquet_files`), an Arrow file packed with zstd, a Parquet file
//! with a damaged page, and two workbooks of `tests/reference/r/workbooks`, each with what this build prints of it and the frame it reads, as the
//! Arrow stream the host gives an interface. This build has its readers inside. The worker's
//! tests read the same files through the readers' file and must be given the same, byte for
//! byte.

use serde_json::{Value, json};
use std::path::Path;
use zeff_columns::parquet::ReadError;

/// The name the file of another build is written under.
const OTHER_BUILD: &str = "zeff-readers-of-another-build.wasm";

/// One file read by a script, as the tests put it into a project and run it.
struct Case {
    /// The file's name in the project's `data/` and in the folder written.
    name: String,
    bytes: Vec<u8>,
    /// The script, which binds the frame it reads to `d`.
    script: String,
    /// The Parquet file or workbook the script saves, by its path from the project's folder.
    saves: Option<&'static str>,
}

fn whole(name: &str) -> String {
    format!("let d = import(\"data/{name}\")\nd\n")
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|error| format!("cannot read {}: {error}", path.display()))
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)
            .map_err(|error| format!("cannot make {}: {error}", folder.display()))?;
    }
    std::fs::write(path, bytes).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

/// What the Parquet crate says where it stops on a damaged page, in every build. A stop that
/// only a build with its debugging checks on makes is not among them: the engine built for
/// release, as the browser's is, reads such a file on. They were found by changing each byte
/// of the reference files in both kinds of build (release 0.11.0, step 19b).
const STOPS_IN_EVERY_BUILD: [&str; 3] = [
    "column start and length should not be negative",
    "offset + len out of bounds",
    "Decoder for dict should have been set",
];

/// What the reader last said as it stopped.
static LAST_STOP: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// A Parquet file with one byte changed so that a reader stops on a page of it, in every
/// build: the first such change of `bytes`, looking from its start. The native reader catches
/// the stop and says the page is not as the format says. The readers' file ends there, and
/// the host tells the engine, which must say the same.
fn with_a_damaged_page(bytes: &[u8]) -> Option<Vec<u8>> {
    let stopped = ReadError::Damaged("a page of the file is not as the format says".to_owned());
    for place in 4..bytes.len().saturating_sub(8) {
        for change in [0x01u8, 0xff] {
            let mut damaged = bytes.to_vec();
            damaged[place] ^= change;
            LAST_STOP.lock().ok()?.clear();
            if zeff_columns::parquet::read(&damaged, None).as_ref().err() != Some(&stopped) {
                continue;
            }
            let said = LAST_STOP.lock().ok()?.clone();
            if STOPS_IN_EVERY_BUILD
                .iter()
                .any(|known| said.contains(known))
            {
                return Some(damaged);
            }
        }
    }
    None
}

/// A reader that stops on a damaged page is caught by the engine, as it is in `zeff`, which
/// prints nothing of a stop either. Here what it said is kept, for the choice above.
fn keep_stops_quiet() {
    std::panic::set_hook(Box::new(|stop| {
        let payload = stop.payload();
        let said = payload
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| {
                payload
                    .downcast_ref::<&str>()
                    .map(|said| (*said).to_owned())
            })
            .unwrap_or_default();
        if let Ok(mut last) = LAST_STOP.lock() {
            *last = said;
        }
    }));
}

/// The files the tests read through the readers' file, each with its script.
fn cases(root: &Path) -> Result<Vec<Case>, String> {
    let folder = root.join("tests/reference/r/parquet_files");
    let mut names: Vec<String> = std::fs::read_dir(&folder)
        .map_err(|error| format!("cannot read {}: {error}", folder.display()))?
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".parquet"))
        .collect();
    names.sort();
    let mut cases = Vec::new();
    for name in &names {
        cases.push(Case {
            name: name.clone(),
            bytes: read(&folder.join(name))?,
            script: whole(name),
            saves: None,
        });
    }
    let file = |name: &str| read(&folder.join(name));
    // `columns:` asks the readers' file for the names, and reads only the columns named.
    cases.push(Case {
        name: "r_wide.parquet".to_owned(),
        bytes: file("r_wide.parquet")?,
        script: "let d = import(\"data/r_wide.parquet\", columns: [label, c003..c005, c120])\nd\n"
            .to_owned(),
        saves: None,
    });
    cases.push(Case {
        name: "r_wide.parquet".to_owned(),
        bytes: file("r_wide.parquet")?,
        script: "let d = import(\"data/r_wide.parquet\", columns: [label, c999])\n".to_owned(),
        saves: None,
    });
    cases.push(Case {
        name: "r_no_type.parquet".to_owned(),
        bytes: file("r_no_type.parquet")?,
        script: "let d = import(\"data/r_no_type.parquet\", columns: [id])\nd\n".to_owned(),
        saves: None,
    });
    // What the checker asks before a run: the file's schema, with a variable it lacks.
    cases.push(Case {
        name: "r_frame_snappy.parquet".to_owned(),
        bytes: file("r_frame_snappy.parquet")?,
        script: "let d = import(\"data/r_frame_snappy.parquet\")\nd.mean(eye)\n".to_owned(),
        saves: None,
    });
    // An Arrow file packed with zstd, which the engine's own file for the browser does not
    // unpack.
    let arrow = "r_frame_zstd.arrow";
    cases.push(Case {
        name: arrow.to_owned(),
        bytes: read(&root.join("tests/reference/r/arrow_files").join(arrow))?,
        script: whole(arrow),
        saves: None,
    });
    cases.push(Case {
        name: arrow.to_owned(),
        bytes: read(&root.join("tests/reference/r/arrow_files").join(arrow))?,
        script: format!("let d = import(\"data/{arrow}\", columns: [s, i])\nd\n"),
        saves: None,
    });
    // Parquet files written (step 20): the writer travels in the readers' file too. A file
    // R wrote is read, saved and read back, and a panel a script builds is saved by unit and
    // time. The file each run writes must be the native engine's, byte for byte.
    cases.push(Case {
        name: "r_frame_snappy.parquet".to_owned(),
        bytes: file("r_frame_snappy.parquet")?,
        script: "import(\"data/r_frame_snappy.parquet\").save(\"again.parquet\")\nlet d = import(\"output/again.parquet\")\nd\n".to_owned(),
        saves: Some("output/again.parquet"),
    });
    cases.push(Case {
        name: "r_factors.parquet".to_owned(),
        bytes: file("r_factors.parquet")?,
        script: "let p = frame(firm = [\"b\", \"a\", \"b\", \"a\"], year = [2002, 2002, 2001, 2001], sales = [4.0, NA, 3.0, 1.0], size = [\"mid\", \"low\", \"mid\", NA]).add(size = category(size, levels: [\"low\", \"mid\", \"high\"], ordered: true)).label(sales, \"Net sales\").panel(firm, year)\np.save(\"panel.pq\")\nlet d = import(\"output/panel.pq\")\nd\nd.describe()\n".to_owned(),
        saves: Some("output/panel.pq"),
    });
    // An Excel workbook written (step 21): its writer travels in the readers' file too, and
    // the workbook must be the native engine's, byte for byte.
    cases.push(Case {
        name: "r_factors.parquet".to_owned(),
        bytes: file("r_factors.parquet")?,
        script: "let d = frame(firm = [\"b\", \"a\", \"b\"], when = [date(\"2001-05-02\"), NA, date(\"1890-01-01\")], at = [datetime(\"2024-01-01T09:30:00.25\"), NA, NA], x = [1.5, Inf, 0.1], size = [\"mid\", NA, \"low\"]).add(size = category(size, levels: [\"low\", \"mid\"]))\nd.save(\"book.xlsx\")\nd\n".to_owned(),
        saves: Some("output/book.xlsx"),
    });
    // Workbooks read through the readers' file: a sheet, a range and the notes, and an
    // OpenDocument spreadsheet with its length of time.
    let workbook = |name: &str| read(&root.join("tests/reference/r/workbooks").join(name));
    cases.push(Case {
        name: "made.xlsx".to_owned(),
        bytes: workbook("made.xlsx")?,
        script: "let d = import(\"data/made.xlsx\", sheet: \"extras\", range: \"A1:D4\", na_values: [\"third\"])\nd\n".to_owned(),
        saves: None,
    });
    cases.push(Case {
        name: "book.ods".to_owned(),
        bytes: workbook("book.ods")?,
        script: whole("book.ods"),
        saves: None,
    });
    // A page on which a reader stops.
    let damaged = [
        "r_frame_plain.parquet",
        "r_frame_snappy.parquet",
        "r_groups.parquet",
    ]
    .iter()
    .find_map(|name| with_a_damaged_page(&file(name).ok()?))
    .ok_or("no change of one byte makes a reader stop on a page of the reference files")?;
    cases.push(Case {
        name: "damaged_page.parquet".to_owned(),
        bytes: damaged,
        script: whole("damaged_page.parquet"),
        saves: None,
    });
    Ok(cases)
}

/// What this build makes of a case: the outcome of its run, the frame it bound, and the
/// file it saved.
type Outcome = (Value, Option<Vec<u8>>, Option<Vec<u8>>);

fn outcome(case: &Case) -> Result<Outcome, String> {
    fn never() -> bool {
        false
    }
    let host = zeff_web::Host::new("demo");
    host.add_file(&format!("data/{}", case.name), &case.bytes);
    let done = host.run("scripts/main.zeff", &case.script, None, never, &|_| {});
    let done: Value = serde_json::from_str(&done)
        .map_err(|error| format!("the outcome of {} is not JSON: {error}", case.name))?;
    let saved = match case.saves {
        None => None,
        Some(path) => Some(
            host.file(path)
                .ok_or_else(|| format!("the script of {} did not write {path}", case.name))?,
        ),
    };
    Ok((done, host.frame("d"), saved))
}

/// Write the readers' file and what the tests need beside it into `folder`. What comes back
/// goes into `printed.json` under `readers`.
pub fn write(folder: &Path, module: &Path) -> Result<Value, String> {
    let compiled = read(module)?;
    let said = |refused: zeff_engine::readers_file::Refused| {
        format!(
            "{} is not the readers' file of this build: {refused}. Build the crate `zeff-readers` for WebAssembly from the same sources",
            module.display()
        )
    };
    let file = zeff_engine::readers_file::file(&compiled).map_err(said)?;
    let other = zeff_engine::readers_file::file_of_another_build(&compiled).map_err(said)?;
    let name = zeff_engine::readers_file::name();
    write_file(&folder.join(&name), &file)?;
    write_file(&folder.join(OTHER_BUILD), &other)?;

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    keep_stops_quiet();
    let mut written = Vec::new();
    for (number, case) in cases(&root)?.iter().enumerate() {
        let (done, frame, saved) = outcome(case)?;
        let saved = match (case.saves, saved) {
            (Some(path), Some(bytes)) => {
                let kept = format!("readers/written/{number:02}-{}", path.replace('/', "-"));
                write_file(&folder.join(&kept), &bytes)?;
                json!({ "path": path, "file": kept })
            }
            _ => Value::Null,
        };
        write_file(&folder.join("readers/files").join(&case.name), &case.bytes)?;
        let frame = match frame {
            None => Value::Null,
            Some(stream) => {
                let kept = format!("readers/frames/{number:02}-{}.arrows", case.name);
                write_file(&folder.join(&kept), &stream)?;
                Value::String(kept)
            }
        };
        written.push(json!({
            "name": case.name,
            "script": case.script,
            "exit_code": done["exit_code"],
            "stdout": done["stdout"],
            "stderr": done["stderr"],
            "frame": frame,
            "written": saved,
        }));
    }
    Ok(json!({
        "file": name,
        "bytes": file.len(),
        "other": OTHER_BUILD,
        "cases": written,
    }))
}
