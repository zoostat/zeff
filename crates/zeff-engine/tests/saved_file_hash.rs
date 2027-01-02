//! The hash of a frame read from a file that `save` wrote (open decision #475). Such a file
//! names the engine that wrote it under the profile's key `zeff.engine`, so its bytes and
//! their hash change with the engine. The frame read from it does not: equal frames have equal
//! hashes under every engine.
//!
//! An engine writes its own version and no other, so the tests write the files themselves,
//! as `save` would under another version's name, and read them with `import`.

use zeff_engine::fs::{FileSystem, MemoryFileSystem};
use zeff_engine::project::Project;
use zeff_engine::run::{RunOptions, run_script_with};
use zeff_engine::run_record::{Build, Record};

/// The sample project `samples/replication`, which reads back the Parquet file it saves.
const SAMPLE: &str = include_str!("../../../samples/replication/scripts/main.zeff");

const SAMPLE_FILES: [(&str, &[u8]); 3] = [
    (
        "data/survey.dta",
        include_bytes!("../../../samples/replication/data/survey.dta"),
    ),
    (
        "data/firms.parquet",
        include_bytes!("../../../samples/replication/data/firms.parquet"),
    ),
    (
        "data/regions.xlsx",
        include_bytes!("../../../samples/replication/data/regions.xlsx"),
    ),
];

/// Three names of an engine: the one the kept reference files name, this engine's own, and
/// one of another length, which moves every byte that follows it in a file.
const ENGINES: [&str; 3] = ["0.11.0", zeff_engine::VERSION, "12.0.0-rc.1"];

/// Run `text` as `script` and give the hash of the result of each statement that binds a
/// name, by the name.
fn hashes(
    fs: &MemoryFileSystem,
    project: &Project,
    script: &str,
    text: &str,
) -> Vec<(String, String)> {
    let options = RunOptions {
        hash_results: true,
        ..RunOptions::default()
    };
    let outcome = run_script_with(fs, project, script, text, &options);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let registry = zeff_engine::registry::registry().expect("the registry builds");
    let record = Record::of(
        fs,
        project,
        script,
        text,
        &outcome,
        &options,
        Build {
            version: zeff_engine::VERSION.to_string(),
            build: "source".to_string(),
            target: None,
            commit: None,
            toolchain: None,
            launcher: None,
        },
        registry,
    );
    record
        .statements
        .iter()
        .filter_map(|s| Some((s.name.clone()?, s.result.clone()?)))
        .collect()
}

fn hash_of(hashes: &[(String, String)], name: &str) -> String {
    hashes
        .iter()
        .find(|(n, _)| n == name)
        .unwrap_or_else(|| panic!("no statement binds `{name}`: {hashes:?}"))
        .1
        .clone()
}

/// The frame of a saved file, as the kernel reads it: with the source the file itself
/// carries, which is the source of the frame that was saved.
fn table_of(format: &str, bytes: &[u8]) -> zeff_columns::Table {
    match format {
        "parquet" => {
            zeff_columns::parquet::read(bytes, None)
                .expect("the Parquet file reads")
                .contents
                .table
        }
        _ => {
            zeff_columns::read_arrow_file(bytes)
                .expect("the Arrow file reads")
                .table
        }
    }
}

/// The file `save` would write for `table` under the engine named.
fn written(format: &str, table: &zeff_columns::Table, engine: &str) -> Vec<u8> {
    match format {
        "parquet" => zeff_data::parquet::parquet_bytes(table, engine),
        _ => zeff_data::arrow::arrow_bytes(table, engine),
    }
    .expect("the file is written")
}

#[test]
fn a_frame_read_from_a_saved_file_has_one_hash_under_every_engine() {
    for format in ["arrow", "parquet"] {
        let (fs, project) = zeff_testkit::project();
        let path = format!("output/sleep.{format}");
        // The engine saves the frame under its own name.
        let save = format!("dataset(sleep).where(extra > 0).save(\"sleep.{format}\")\n");
        assert!(hashes(&fs, &project, "scripts/save.zeff", &save).is_empty());
        let saved = fs
            .read(&project.root.join(&path))
            .expect("the file is saved");
        let table = table_of(format, &saved);
        assert_eq!(
            written(format, &table, zeff_engine::VERSION),
            saved,
            "{format}: the test does not write the file as `save` does"
        );
        // Read back under each engine's name, the frame has one hash, though no two of the
        // files have the same bytes.
        let read = format!("let back = import(\"{path}\")\nlet mean = back.mean(extra)\n");
        let mut files: Vec<Vec<u8>> = Vec::new();
        let mut of_the_frame: Vec<String> = Vec::new();
        let mut of_the_mean: Vec<String> = Vec::new();
        for (at, engine) in ENGINES.iter().enumerate() {
            let bytes = written(format, &table, engine);
            fs.add_file(format!("/t/{path}"), &bytes);
            // Each run is a script of its own, so that none is served the result of another.
            let found = hashes(&fs, &project, &format!("scripts/read{at}.zeff"), &read);
            of_the_frame.push(hash_of(&found, "back"));
            of_the_mean.push(hash_of(&found, "mean"));
            files.push(bytes);
        }
        assert_ne!(files[0], files[1], "{format}");
        assert_ne!(files[1], files[2], "{format}");
        assert_ne!(files[0], files[2], "{format}");
        assert_eq!(of_the_frame[0], of_the_frame[1], "{format}");
        assert_eq!(of_the_frame[1], of_the_frame[2], "{format}");
        assert_eq!(of_the_mean[0], of_the_mean[1], "{format}");
        assert_eq!(of_the_mean[1], of_the_mean[2], "{format}");
        // A frame of other values has another hash: the hash is of the frame, as before.
        let other = table_of(format, &{
            let save = format!("dataset(sleep).where(extra > 1).save(\"sleep.{format}\")\n");
            hashes(&fs, &project, "scripts/save_other.zeff", &save);
            fs.read(&project.root.join(&path))
                .expect("the file is saved")
        });
        fs.add_file(format!("/t/{path}"), written(format, &other, ENGINES[0]));
        let found = hashes(&fs, &project, "scripts/read_other.zeff", &read);
        assert_ne!(hash_of(&found, "back"), of_the_frame[0], "{format}");
    }
}

/// A file that names no engine is known by its bytes, as every file of another tool is: the
/// same frame from two files of different bytes has two hashes, as it had.
#[test]
fn a_frame_read_from_a_file_of_another_tool_is_known_by_the_bytes_of_the_file() {
    let (fs, project) = zeff_testkit::project();
    let read = "let back = import(\"data/d.csv\")\n";
    fs.add_file("/t/data/d.csv", "a,b\n1,2\n");
    let first = hashes(&fs, &project, "scripts/one.zeff", read);
    // The same values, with a line ending of another kind.
    fs.add_file("/t/data/d.csv", "a,b\r\n1,2\r\n");
    let second = hashes(&fs, &project, "scripts/two.zeff", read);
    assert_ne!(hash_of(&first, "back"), hash_of(&second, "back"));
    // An Arrow file written without the engine's name, as a file of another tool is.
    hashes(
        &fs,
        &project,
        "scripts/save.zeff",
        "dataset(sleep).save(\"d.arrow\")\n",
    );
    let saved = fs
        .read(&project.root.join("output/d.arrow"))
        .expect("the file is saved");
    let table = table_of("arrow", &saved);
    let plain = zeff_columns::write_arrow_file(&table).expect("the file is written");
    let named = zeff_data::arrow::arrow_bytes(&table, "0.11.0").unwrap();
    let read = "let back = import(\"data/d.arrow\")\n";
    fs.add_file("/t/data/d.arrow", &plain);
    let of_plain = hashes(&fs, &project, "scripts/plain.zeff", read);
    fs.add_file("/t/data/d.arrow", &named);
    let of_named = hashes(&fs, &project, "scripts/named.zeff", read);
    assert_ne!(hash_of(&of_plain, "back"), hash_of(&of_named, "back"));
}

/// The sample project reads back the file it saves. Its statement `let saved = …` has one
/// hash whatever the name of the engine that saved the file, which is what
/// `samples/replication/expected/results.txt` rests on from one release to the next.
#[test]
fn the_sample_reads_back_its_saved_file_to_one_hash_under_every_engine() {
    let (fs, project) = zeff_testkit::project();
    for (path, bytes) in SAMPLE_FILES {
        fs.add_file(format!("/t/{path}"), bytes);
    }
    let of_the_sample = hashes(&fs, &project, "scripts/main.zeff", SAMPLE);
    let saved = hash_of(&of_the_sample, "saved");
    let file = fs
        .read(&project.root.join("output/analysis.parquet"))
        .expect("the sample saves its file");
    let table = table_of("parquet", &file);
    assert_eq!(written("parquet", &table, zeff_engine::VERSION), file);
    let read = "let saved = import(\"output/analysis.parquet\")\n";
    for (at, engine) in ENGINES.iter().enumerate() {
        let bytes = written("parquet", &table, engine);
        assert_eq!(bytes == file, *engine == zeff_engine::VERSION, "{engine}");
        fs.add_file("/t/output/analysis.parquet", &bytes);
        let found = hashes(&fs, &project, &format!("scripts/back{at}.zeff"), read);
        assert_eq!(hash_of(&found, "saved"), saved, "{engine}");
    }
}

/// A saved file inside a zip archive: the archive's bytes change with the engine that wrote
/// the file, and the frame read from it has one hash under every engine. An archive of a
/// file that names no engine is known by its bytes.
#[test]
fn a_frame_read_from_a_saved_file_in_a_zip_archive_has_one_hash_under_every_engine() {
    let (fs, project) = zeff_testkit::project();
    hashes(
        &fs,
        &project,
        "scripts/save.zeff",
        "dataset(sleep).save(\"d.arrow\")\n",
    );
    let saved = fs
        .read(&project.root.join("output/d.arrow"))
        .expect("the file is saved");
    let table = table_of("arrow", &saved);
    let read = "let back = import(\"data/d.zip\")\n";
    let packed = |bytes: &[u8]| zip::pack::archive(&[("d.arrow", bytes)]).expect("an archive");
    let mut archives: Vec<Vec<u8>> = Vec::new();
    let mut of_the_frame: Vec<String> = Vec::new();
    for (at, engine) in ENGINES.iter().enumerate() {
        let archive = packed(&written("arrow", &table, engine));
        fs.add_file("/t/data/d.zip", &archive);
        let found = hashes(&fs, &project, &format!("scripts/zip{at}.zeff"), read);
        of_the_frame.push(hash_of(&found, "back"));
        archives.push(archive);
    }
    assert_ne!(archives[0], archives[2]);
    assert_eq!(of_the_frame[0], of_the_frame[1]);
    assert_eq!(of_the_frame[1], of_the_frame[2]);
    // The file's place is still part of the frame: the same file under another name in the
    // archive, and in another archive, is another frame.
    fs.add_file(
        "/t/data/d.zip",
        zip::pack::archive(&[("e.arrow", &written("arrow", &table, ENGINES[0])[..])]).unwrap(),
    );
    let renamed = hashes(&fs, &project, "scripts/renamed.zeff", read);
    assert_ne!(hash_of(&renamed, "back"), of_the_frame[0]);
    fs.add_file("/t/data/e.zip", &archives[0]);
    let elsewhere = hashes(
        &fs,
        &project,
        "scripts/elsewhere.zeff",
        "let back = import(\"data/e.zip\")\n",
    );
    assert_ne!(hash_of(&elsewhere, "back"), of_the_frame[0]);
    // A file of another tool in two archives of different bytes: two hashes, as before.
    let plain = zeff_columns::write_arrow_file(&table).expect("the file is written");
    fs.add_file("/t/data/d.zip", packed(&plain));
    let first = hashes(&fs, &project, "scripts/plain1.zeff", read);
    fs.add_file(
        "/t/data/d.zip",
        zip::pack::archive(&[("d.arrow", &plain[..]), ("note.txt", b"x")]).unwrap(),
    );
    let second = hashes(
        &fs,
        &project,
        "scripts/plain2.zeff",
        "let back = import(\"data/d.zip\", file: \"d.arrow\")\n",
    );
    assert_ne!(hash_of(&first, "back"), hash_of(&second, "back"));
    assert_ne!(hash_of(&first, "back"), of_the_frame[0]);
}
