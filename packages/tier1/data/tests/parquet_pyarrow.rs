//! Parquet files as `pyarrow` writes them (testing handbook, section 1.1, "Storage round
//! trips"; release 0.11.0, step 19): Zeff reads each file to the frame `pyarrow` itself reads.
//!
//! `tests/reference/pyarrow_files.py` writes the files and describes what `pyarrow` reads
//! from each, as `tests/described` says. `pyarrow` is not among the tools of the machine the
//! other references are made on, so the files are written in the test job of the continuous
//! integration, which then runs this test by name with `ZEFF_PYARROW_FILES` set to their
//! folder. Anywhere else the test is passed over, and says so in the count of ignored tests.

mod described;

use described::compare_table;
use serde_json::Value as Json;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use zeff_data::parquet::ParquetFile;
use zeff_data::reader::{Place, ReadOptions, Reader};
use zeff_diagnostics::Span;

#[test]
#[ignore = "reads the files pyarrow writes in the test job of the continuous integration"]
fn zeff_reads_each_file_pyarrow_wrote_to_the_frame_pyarrow_reads() {
    let folder = std::env::var("ZEFF_PYARROW_FILES")
        .expect("ZEFF_PYARROW_FILES names the folder tests/reference/pyarrow_files.py wrote");
    let folder = Path::new(&folder);
    let text = std::fs::read_to_string(folder.join("described.json")).unwrap();
    let reference: Json = serde_json::from_str(&text).unwrap();
    println!(
        "{} with pyarrow {}",
        reference["reference"]["software"].as_str().unwrap(),
        reference["reference"]["pyarrow"].as_str().unwrap()
    );
    let files = reference["files"].as_object().unwrap();
    // The frame in fourteen ways, and three edge cases.
    assert_eq!(files.len(), 17);
    // Every file is read before the test fails, so one run shows every disagreement.
    let mut disagreed = Vec::new();
    for (file, described) in files {
        let read = catch_unwind(AssertUnwindSafe(|| {
            let bytes = std::fs::read(folder.join(file)).unwrap();
            let place = Place {
                path: file,
                span: Span::new(0, 0),
                file: "scripts/main.zeff",
            };
            let read = ParquetFile
                .read(&bytes, &ReadOptions::default(), &place)
                .unwrap_or_else(|d| panic!("{file}: {}", d.message));
            let compared = compare_table(file, &read.table, described);
            let notes: Vec<&str> = read.messages.iter().map(|m| m.message.as_str()).collect();
            println!("{file}: {compared} values agree. {}", read.note);
            for note in notes {
                println!("  note: {note}");
            }
        }));
        if read.is_err() {
            disagreed.push(file.as_str());
        }
    }
    assert!(
        disagreed.is_empty(),
        "not read as pyarrow reads them: {disagreed:?}"
    );
}
