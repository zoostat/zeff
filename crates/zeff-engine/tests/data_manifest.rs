//! The data manifest, and the run behind each file read (open decision #231, L10 to L12;
//! release 0.11.0, step 28c). The manifest that the runs of two scripts leave, held as a
//! snapshot; a copy of the project with the manifest and no data, which says what is missing
//! and checks each file supplied; the manifest following the scripts as they change; and in
//! the run's record, the run that wrote each file read and a data root's file that changed.

use std::path::Path;
use zeff_engine::data_manifest::{DataManifest, FILE, keep, warnings};
use zeff_engine::fs::{FileSystem, MemoryFileSystem};
use zeff_engine::project::Project;
use zeff_engine::run::{Outcome, RunOptions, run_script_with};
use zeff_engine::run_record::{self, Build, Record};
use zeff_engine::runs::{RunRecord, keep_provisional};

/// 22 November 2026, 14:03:22, as the clock gives it: microseconds since 1970.
const A_SUNDAY: i64 = 1_795_356_202_000_000;

const WAGES: &str =
    "id,wage,educ\n1,12.5,10\n2,14.0,12\n3,9.75,8\n4,21.0,16\n5,17.25,14\n6,11.0,9\n";

const MORE: &str = "id,bonus\n1,2.5\n2,3.5\n4,1.0\n";

/// The first script reads the data that is given and writes a cleaned file.
const CLEAN: &str =
    "let w = import(\"data/wages.csv\")\nw.where(wage > 10).save(\"output/clean.csv\")\n";

/// The second reads the cleaned file and a file of a data root.
const MAIN: &str = "let c = import(\"output/clean.csv\")\nlet more = import(\"lfs:more.csv\")\nprint(c.merge(more, on: id).mean(bonus))\n";

fn toml() -> String {
    format!(
        "[project]\nname = \"p\"\nzeff = \"{}\"\nedition = \"preview\"\n\n[data]\nlfs = {{ path = \"../roots/lfs\" }}\n",
        zeff_engine::VERSION
    )
}

/// A project in memory with its two scripts, a data file, and a data root beside it.
fn a_project() -> (MemoryFileSystem, Project) {
    let fs = MemoryFileSystem::new();
    fs.add_file("/p/zeff.toml", toml());
    fs.add_file("/p/scripts/clean.zeff", CLEAN);
    fs.add_file("/p/scripts/main.zeff", MAIN);
    fs.add_file("/p/data/wages.csv", WAGES);
    fs.add_file("/roots/lfs/more.csv", MORE);
    fs.set_clock(A_SUNDAY);
    let project = Project::open(&fs, Path::new("/p")).expect("the project opens");
    (fs, project)
}

/// Run the script `name`, whose text is `text`, as `zeff run` does: the record is kept, and
/// the manifest follows it.
fn run(fs: &MemoryFileSystem, project: &Project, name: &str, text: &str) -> (Outcome, Record) {
    let registry = zeff_engine::registry::registry().expect("the registry builds");
    let options = RunOptions {
        hash_results: true,
        ..RunOptions::default()
    };
    let outcome = run_script_with(fs, project, name, text, &options);
    let build = Build {
        version: "0.11.0".to_string(),
        build: "source".to_string(),
        target: None,
        commit: None,
        toolchain: None,
        launcher: None,
    };
    let mut record = Record::of(fs, project, name, text, &outcome, &options, build, registry);
    run_record::keep(fs, &project.root, &mut record).expect("the record is kept");
    keep(fs, project, &record).expect("the manifest is kept");
    (outcome, record)
}

fn manifest(fs: &MemoryFileSystem) -> String {
    fs.read_to_string(Path::new("/p").join(FILE).as_path())
        .expect("the manifest is there")
}

/// What `zeff check` says of the data, each warning with its help under it.
fn said(fs: &MemoryFileSystem, project: &Project) -> String {
    warnings(fs, project)
        .iter()
        .map(|warning| {
            format!(
                "{}: {}\n  help: {}\n",
                warning.code,
                warning.message,
                warning.help.join(" | ")
            )
        })
        .collect()
}

#[test]
fn the_runs_of_two_scripts_leave_the_manifest_of_their_data() {
    let (fs, project) = a_project();
    // A project whose runs have read no file has no manifest.
    run(&fs, &project, "scripts/none.zeff", "print(1 + 1)\n");
    assert!(!fs.is_file(&Path::new("/p").join(FILE)));
    let (clean, _) = run(&fs, &project, "scripts/clean.zeff", CLEAN);
    assert_eq!(clean.exit_code, 0, "{}", clean.output.stderr);
    let (main, _) = run(&fs, &project, "scripts/main.zeff", MAIN);
    assert_eq!(main.exit_code, 0, "{}", main.output.stderr);
    let text = manifest(&fs);
    // The data given, the file one script writes for the other, and the root's file: each
    // with its hash and its readers, in the order of the paths, and no time anywhere.
    insta::assert_snapshot!("manifest", text);
    let read = DataManifest::read(&text).expect("the manifest reads");
    assert_eq!(read.text(), text);
    let hash = |bytes: &[u8]| run_record::named(&zeff_hash::hash_hex(bytes));
    assert_eq!(
        read.file("data/wages.csv").unwrap().hash,
        hash(WAGES.as_bytes())
    );
    assert_eq!(
        read.file("lfs:more.csv").unwrap().hash,
        hash(MORE.as_bytes())
    );
    assert_eq!(
        read.file("output/clean.csv").unwrap().hash,
        hash(&fs.read(Path::new("/p/output/clean.csv")).unwrap())
    );
    // The same runs again read the same files: the manifest is not written again, and the
    // data is as the manifest lists it.
    let before = fs.metadata(&Path::new("/p").join(FILE)).unwrap();
    fs.set_clock(A_SUNDAY + 60_000_000);
    let (_, record) = run(&fs, &project, "scripts/main.zeff", MAIN);
    assert!(!keep(&fs, &project, &record).unwrap());
    assert_eq!(manifest(&fs), text);
    assert_eq!(fs.metadata(&Path::new("/p").join(FILE)).unwrap(), before);
    assert_eq!(said(&fs, &project), "");
}

#[test]
fn a_copy_with_no_data_says_what_is_missing_and_checks_a_file_supplied() {
    let (fs, project) = a_project();
    run(&fs, &project, "scripts/clean.zeff", CLEAN);
    run(&fs, &project, "scripts/main.zeff", MAIN);
    // What a repository carries of the project: its scripts, `zeff.toml` and the manifest.
    let copy = MemoryFileSystem::new();
    copy.add_file("/p/zeff.toml", toml());
    copy.add_file("/p/scripts/clean.zeff", CLEAN);
    copy.add_file("/p/scripts/main.zeff", MAIN);
    copy.add_file(Path::new("/p").join(FILE), manifest(&fs));
    copy.set_clock(A_SUNDAY + 3_600_000_000);
    let there = Project::open(&copy, Path::new("/p")).expect("the copy opens");
    // Every file the scripts need is named: the data to supply, the root's file, and the
    // file a script makes, with the script that makes it.
    let nothing = said(&copy, &there);
    insta::assert_snapshot!("missing", nothing);
    assert_eq!(nothing.matches("W0707").count(), 3, "{nothing}");
    // A run that meets a missing file says what the manifest knows of it.
    let (failed, _) = run(&copy, &there, "scripts/main.zeff", MAIN);
    assert_eq!(failed.exit_code, 1);
    assert!(
        failed.output.stderr.contains(
            "help: `scripts/clean.zeff` writes this file. Run it first, with `zeff run scripts/clean.zeff`"
        ),
        "{}",
        failed.output.stderr
    );
    let (failed, _) = run(&copy, &there, "scripts/clean.zeff", CLEAN);
    assert!(
        failed.output.stderr.contains(
            "help: the data manifest lists this file, 72 B: put the file at `data/wages.csv`"
        ),
        "{}",
        failed.output.stderr
    );
    // The runs that failed took nothing from the manifest.
    assert_eq!(manifest(&copy), manifest(&fs));
    // A file supplied that is not the file listed is told apart by its hash.
    copy.add_file("/p/data/wages.csv", WAGES.replace("11.0", "11.5"));
    copy.add_file("/roots/lfs/more.csv", MORE);
    let wrong = said(&copy, &there);
    insta::assert_snapshot!("not_the_file", wrong);
    assert_eq!(wrong.matches("W0708").count(), 1, "{wrong}");
    assert_eq!(wrong.matches("W0707").count(), 1, "{wrong}");
    // The file itself supplied, and the script that makes the other run: nothing is said,
    // and the manifest is the author's to the byte.
    copy.add_file("/p/data/wages.csv", WAGES);
    assert_eq!(said(&copy, &there).matches("W07").count(), 1);
    let (clean, _) = run(&copy, &there, "scripts/clean.zeff", CLEAN);
    assert_eq!(clean.exit_code, 0, "{}", clean.output.stderr);
    assert_eq!(said(&copy, &there), "");
    let (main, _) = run(&copy, &there, "scripts/main.zeff", MAIN);
    assert_eq!(main.exit_code, 0, "{}", main.output.stderr);
    assert_eq!(manifest(&copy), manifest(&fs));
}

#[test]
fn the_manifest_follows_the_scripts() {
    let (fs, project) = a_project();
    fs.add_file("/p/scripts/extra/both.zeff", "");
    run(&fs, &project, "scripts/clean.zeff", CLEAN);
    run(&fs, &project, "scripts/main.zeff", MAIN);
    let both = "let w = import(\"data/wages.csv\")\nlet more = import(\"lfs:more.csv\")\n";
    run(&fs, &project, "scripts/extra/both.zeff", both);
    let readers = |path: &str| -> Vec<String> {
        DataManifest::read(&manifest(&fs))
            .unwrap()
            .file(path)
            .map(|file| file.read_by.clone())
            .unwrap_or_default()
    };
    assert_eq!(
        readers("data/wages.csv"),
        ["scripts/clean.zeff", "scripts/extra/both.zeff"]
    );
    assert_eq!(
        readers("lfs:more.csv"),
        ["scripts/extra/both.zeff", "scripts/main.zeff"]
    );
    // A run that failed before a read takes nothing away: the script may still read it.
    let stopped = "assert(1 == 2, \"stop\")\nlet more = import(\"lfs:more.csv\")\n";
    let (failed, _) = run(&fs, &project, "scripts/main.zeff", stopped);
    assert_eq!(failed.exit_code, 1);
    assert_eq!(readers("output/clean.csv"), ["scripts/main.zeff"]);
    assert_eq!(readers("lfs:more.csv").len(), 2);
    // A script that no longer reads a file, and ends well, is no longer its reader; a file
    // with no reader left is no longer listed.
    let (ok, _) = run(&fs, &project, "scripts/main.zeff", "print(1)\n");
    assert_eq!(ok.exit_code, 0);
    assert_eq!(readers("output/clean.csv"), Vec::<String>::new());
    assert_eq!(readers("lfs:more.csv"), ["scripts/extra/both.zeff"]);
    // A script that is no longer in the project reads nothing.
    fs.remove_dir_all(Path::new("/p/scripts/extra")).unwrap();
    run(&fs, &project, "scripts/main.zeff", "print(1)\n");
    assert_eq!(readers("lfs:more.csv"), Vec::<String>::new());
    assert_eq!(readers("data/wages.csv"), ["scripts/clean.zeff"]);
    // A file changed and read again is listed as it now is.
    let longer = format!("{WAGES}7,30.0,18\n");
    fs.add_file("/p/data/wages.csv", &longer);
    assert!(said(&fs, &project).contains("W0708"));
    run(&fs, &project, "scripts/clean.zeff", CLEAN);
    let listed = DataManifest::read(&manifest(&fs)).unwrap();
    let wages = listed.file("data/wages.csv").unwrap();
    assert_eq!(wages.bytes, longer.len() as u64);
    assert_eq!(
        wages.hash,
        run_record::named(&zeff_hash::hash_hex(longer.as_bytes()))
    );
    assert_eq!(said(&fs, &project), "");
    // A manifest that cannot be read, as one left by a merge that failed, is no manifest:
    // nothing is said of it, and the next run writes it anew.
    fs.add_file(Path::new("/p").join(FILE), "<<<<<<< HEAD\n{}\n");
    assert_eq!(said(&fs, &project), "");
    run(&fs, &project, "scripts/clean.zeff", CLEAN);
    assert_eq!(DataManifest::read(&manifest(&fs)).unwrap().files.len(), 1);
}

#[test]
fn the_record_names_the_run_that_wrote_each_file_read() {
    let (fs, project) = a_project();
    let (_, clean) = run(&fs, &project, "scripts/clean.zeff", CLEAN);
    // Data that is given was written by no run.
    assert_eq!(clean.read.len(), 1);
    assert_eq!(clean.read[0].written_by, None);
    fs.set_clock(A_SUNDAY + 60_000_000);
    let (_, main) = run(&fs, &project, "scripts/main.zeff", MAIN);
    let by = |record: &Record, path: &str| {
        record
            .read
            .iter()
            .find(|file| file.path == path)
            .unwrap_or_else(|| panic!("{path} was read"))
            .written_by
            .clone()
    };
    assert_eq!(
        by(&main, "output/clean.csv"),
        Some((clean.id.clone(), "scripts/clean.zeff".to_string()))
    );
    assert_eq!(by(&main, "lfs:more.csv"), None);
    // The record says so as its page gives it, and reads back.
    let text = main.text();
    assert!(
        text.contains(&format!(
            "\"written_by\": {{\n        \"run\": \"{}\",\n        \"script\": \"scripts/clean.zeff\"\n      }}",
            clean.id
        )),
        "{text}"
    );
    assert_eq!(Record::read(&text).as_ref(), Some(&main));
    // The latest run that wrote the file is the one named.
    fs.set_clock(A_SUNDAY + 120_000_000);
    let (_, again) = run(&fs, &project, "scripts/clean.zeff", CLEAN);
    assert_ne!(again.id, clean.id);
    fs.set_clock(A_SUNDAY + 180_000_000);
    let (_, main) = run(&fs, &project, "scripts/main.zeff", MAIN);
    assert_eq!(
        by(&main, "output/clean.csv"),
        Some((again.id.clone(), "scripts/clean.zeff".to_string()))
    );
    // A file the run wrote before reading it was written by the run itself, under the name
    // the record is kept by, and is no data of the project's.
    let own = "let w = import(\"data/wages.csv\")\nw.save(\"output/own.csv\")\nlet back = import(\"output/own.csv\")\n";
    fs.add_file("/p/scripts/own.zeff", own);
    fs.set_clock(A_SUNDAY + 240_000_000);
    let (outcome, record) = run(&fs, &project, "scripts/own.zeff", own);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert!(!record.id.is_empty());
    assert_eq!(
        by(&record, "output/own.csv"),
        Some((record.id.clone(), "scripts/own.zeff".to_string()))
    );
    let listed = DataManifest::read(&manifest(&fs)).unwrap();
    assert!(listed.file("output/own.csv").is_none());
    assert!(
        listed
            .file("data/wages.csv")
            .unwrap()
            .read_by
            .contains(&"scripts/own.zeff".to_string())
    );
}

#[test]
fn a_run_recorded_by_an_earlier_release_is_named_as_the_writer() {
    let (fs, project) = a_project();
    fs.add_file("/p/output/clean.csv", "id,wage,educ\n1,12.5,10\n");
    let old = RunRecord {
        engine: "0.10.0".to_string(),
        build: "official".to_string(),
        on: Some("2026-11-20".to_string()),
        at: Some("09:15:00".to_string()),
        script: "scripts/old.zeff".to_string(),
        exit_code: 0,
        calls: Vec::new(),
        read: Vec::new(),
        wrote: vec!["output/clean.csv".to_string()],
    };
    keep_provisional(&fs, &project.root, &old).unwrap();
    let (_, main) = run(&fs, &project, "scripts/main.zeff", MAIN);
    let clean = main
        .read
        .iter()
        .find(|file| file.path == "output/clean.csv")
        .unwrap();
    assert_eq!(
        clean.written_by,
        Some((
            "20261120-091500".to_string(),
            "scripts/old.zeff".to_string()
        ))
    );
    assert_eq!(
        DataManifest::read(&manifest(&fs))
            .unwrap()
            .file("output/clean.csv")
            .unwrap()
            .written_by
            .as_deref(),
        Some("scripts/old.zeff")
    );
}

#[test]
fn a_file_of_a_data_root_that_changed_is_marked_in_the_record() {
    let (fs, project) = a_project();
    fs.add_file("/p/output/clean.csv", "id,wage,educ\n1,12.5,10\n");
    let (first, record) = run(&fs, &project, "scripts/main.zeff", MAIN);
    assert!(first.output.roots_changed.is_empty());
    assert!(record.read.iter().all(|file| !file.changed));
    // The root's file is another file at the next run: the warning, the run's own list, and
    // the record's mark on that file and on no other.
    fs.set_clock(A_SUNDAY + 60_000_000);
    fs.add_file("/roots/lfs/more.csv", format!("{MORE}5,4.0\n"));
    let (second, record) = run(&fs, &project, "scripts/main.zeff", MAIN);
    assert!(
        second.output.stderr.contains("warning[W0701]"),
        "{}",
        second.output.stderr
    );
    assert_eq!(second.output.roots_changed, ["lfs:more.csv"]);
    let changed: Vec<&str> = record
        .read
        .iter()
        .filter(|file| file.changed)
        .map(|file| file.path.as_str())
        .collect();
    assert_eq!(changed, ["lfs:more.csv"]);
    assert!(record.text().contains("\"changed\": true"));
    assert_eq!(Record::read(&record.text()).as_ref(), Some(&record));
    // The run after that reads the file the last run read.
    fs.set_clock(A_SUNDAY + 120_000_000);
    let (third, record) = run(&fs, &project, "scripts/main.zeff", MAIN);
    assert!(third.output.roots_changed.is_empty());
    assert!(record.read.iter().all(|file| !file.changed));
}

/// A pattern reads the files that are there (open decision #421, point 8). The record keeps
/// each file it read by its hash, and so does the manifest. A file that the pattern matched
/// when the script last ran and that has gone is named by `zeff check`, as any file the
/// manifest lists is, and by the run itself, which would otherwise read fewer rows and say
/// nothing.
#[test]
fn a_file_of_a_pattern_that_has_gone_is_said_by_the_run() {
    const SALES: &str = "scripts/sales.zeff";
    const TEXT: &str = "let d = import(\"data/sales/*.csv\")\nprint(d.n_rows())\n";
    let (fs, project) = a_project();
    fs.add_file("/p/scripts/sales.zeff", TEXT);
    let months = [
        ("jan", "id,sales\n1,10\n2,20\n"),
        ("feb", "id,sales\n3,30\n"),
        ("mar", "id,sales\n4,40\n5,50\n"),
    ];
    let put = |name: &str| {
        let text = months.iter().find(|(month, _)| *month == name).unwrap().1;
        fs.add_file(format!("/p/data/sales/{name}.csv"), text);
    };
    let take = |name: &str| {
        fs.remove_file(Path::new(&format!("/p/data/sales/{name}.csv")))
            .expect("the file goes");
    };
    for (name, _) in months {
        put(name);
    }
    // A file of the folder that the pattern does not match is none of its files.
    fs.add_file("/p/data/sales/notes.txt", "not data\n");

    // The first run: nothing is missing, the record has each file with its hash, in the
    // order read, and the manifest lists them.
    let (outcome, record) = run(&fs, &project, SALES, TEXT);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert_eq!(outcome.output.stdout, "5\n");
    assert!(
        !outcome.output.stderr.contains("W0707"),
        "{}",
        outcome.output.stderr
    );
    let read: Vec<(&str, u64)> = record
        .read
        .iter()
        .map(|file| (file.path.as_str(), file.bytes))
        .collect();
    assert_eq!(
        read,
        [
            ("data/sales/feb.csv", 14),
            ("data/sales/jan.csv", 19),
            ("data/sales/mar.csv", 19)
        ]
    );
    let mut hashes: Vec<&str> = record.read.iter().map(|file| file.hash.as_str()).collect();
    assert!(
        hashes
            .iter()
            .all(|hash| hash.starts_with("blake3:") && hash.len() == 71)
    );
    hashes.dedup();
    assert_eq!(hashes.len(), 3);
    let listed = |fs: &MemoryFileSystem| -> Vec<String> {
        DataManifest::read(&manifest(fs))
            .expect("a manifest")
            .files
            .iter()
            .filter(|file| file.read_by.iter().any(|reader| reader == SALES))
            .map(|file| file.path.clone())
            .collect()
    };
    assert_eq!(
        listed(&fs),
        [
            "data/sales/feb.csv",
            "data/sales/jan.csv",
            "data/sales/mar.csv"
        ]
    );

    // One file gone. `zeff check` names it, and so does the run, which goes on.
    take("mar");
    assert!(
        said(&fs, &project).contains(
            "W0707: `data/sales/mar.csv` is missing: the data manifest lists it, 19 B, read by `scripts/sales.zeff`\n"
        ),
        "{}",
        said(&fs, &project)
    );
    let (outcome, _) = run(&fs, &project, SALES, TEXT);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert_eq!(outcome.output.stdout, "3\n");
    insta::assert_snapshot!("a_file_of_a_pattern_gone", outcome.output.stderr);
    // The run ended well, so the manifest follows it, and the next run has nothing to say.
    assert_eq!(listed(&fs), ["data/sales/feb.csv", "data/sales/jan.csv"]);
    let (outcome, _) = run(&fs, &project, SALES, TEXT);
    assert!(
        !outcome.output.stderr.contains("W0707"),
        "{}",
        outcome.output.stderr
    );

    // Two files gone are said together. A file that came to the folder is read without a
    // word, as it is the pattern's to find.
    put("mar");
    fs.add_file("/p/data/sales/apr.csv", "id,sales\n6,60\n");
    let (outcome, _) = run(&fs, &project, SALES, TEXT);
    assert_eq!(outcome.output.stdout, "6\n");
    assert!(
        !outcome.output.stderr.contains("W0707"),
        "{}",
        outcome.output.stderr
    );
    take("jan");
    take("mar");
    let (outcome, _) = run(&fs, &project, SALES, TEXT);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert_eq!(outcome.output.stdout, "2\n");
    insta::assert_snapshot!("two_files_of_a_pattern_gone", outcome.output.stderr);

    // Every file gone: the pattern matches nothing, which stops the run, and the help says
    // what the manifest knows. A run that failed takes nothing from the manifest.
    take("apr");
    take("feb");
    let (outcome, _) = run(&fs, &project, SALES, TEXT);
    assert_eq!(outcome.exit_code, 1);
    insta::assert_snapshot!("every_file_of_a_pattern_gone", outcome.output.stderr);
    assert_eq!(listed(&fs), ["data/sales/apr.csv", "data/sales/feb.csv"]);

    // A file that another pattern of the same folder read is not this pattern's to miss,
    // and a script that has not run before has nothing to miss.
    put("jan");
    put("feb");
    let other = "let d = import(\"data/sales/j*.csv\")\nprint(d.n_rows())\n";
    fs.add_file("/p/scripts/other.zeff", other);
    let (outcome, _) = run(&fs, &project, "scripts/other.zeff", other);
    assert_eq!(outcome.output.stdout, "2\n");
    assert!(
        !outcome.output.stderr.contains("W0707"),
        "{}",
        outcome.output.stderr
    );
    let (outcome, _) = run(
        &fs,
        &project,
        SALES,
        "let d = import(\"data/sales/j*.csv\")\nprint(d.n_rows())\n",
    );
    assert_eq!(outcome.output.stdout, "2\n");
    assert!(
        !outcome.output.stderr.contains("W0707"),
        "{}",
        outcome.output.stderr
    );

    // A file of another folder that this script read, and reads no longer, is not the
    // pattern's to miss, though its name fits.
    fs.add_file("/p/data/other/extra.csv", "id,sales\n9,90\n");
    let both = "let a = import(\"data/other/extra.csv\")\nlet d = import(\"data/sales/*.csv\")\nprint(d.n_rows())\n";
    let (outcome, _) = run(&fs, &project, SALES, both);
    assert_eq!(outcome.output.stdout, "3\n", "{}", outcome.output.stderr);
    fs.remove_file(Path::new("/p/data/other/extra.csv"))
        .expect("the file goes");
    let (outcome, _) = run(&fs, &project, SALES, TEXT);
    assert_eq!(outcome.output.stdout, "3\n");
    assert!(
        !outcome.output.stderr.contains("W0707"),
        "{}",
        outcome.output.stderr
    );

    // A file of the folder that another script read alone is that script's to miss, and
    // `zeff check` names it. This script never read it.
    fs.add_file("/p/data/sales/once.csv", "id,sales\n8,80\n");
    let once = "let d = import(\"data/sales/once.csv\")\nprint(d.n_rows())\n";
    let (outcome, _) = run(&fs, &project, "scripts/other.zeff", once);
    assert_eq!(outcome.output.stdout, "1\n", "{}", outcome.output.stderr);
    take("once");
    let (outcome, _) = run(&fs, &project, SALES, TEXT);
    assert_eq!(outcome.output.stdout, "3\n");
    assert!(
        !outcome.output.stderr.contains("W0707"),
        "{}",
        outcome.output.stderr
    );
    assert!(
        said(&fs, &project).contains("W0707: `data/sales/once.csv` is missing"),
        "{}",
        said(&fs, &project)
    );
}
