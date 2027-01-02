//! The import cache (release 0.11.0, step 25; Engine and Project Specification, section 8.7;
//! open decision #231, L8): an `import` leaves a copy of its frame under `.zeff/cache/`, and
//! the next import of the same file with the same options takes the copy. Whatever the cache
//! does, a run prints what a run without it prints.

use proptest::prelude::*;
use std::path::{Path, PathBuf};
use zeff_engine::VERSION;
use zeff_engine::fs::{Copies, FileSystem, MemoryFileSystem, StdFileSystem};
use zeff_engine::project::Project;
use zeff_engine::run::{Outcome, RunOptions, run_script_with};

const MANIFEST: &str = "[project]\nname = \"p\"\nedition = \"preview\"\n";

fn manifest() -> String {
    format!("{MANIFEST}zeff = \"{VERSION}\"\n")
}

fn reference() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/reference")
}

/// The files of one folder of the reference files, by name, in the order of their names.
fn files_of(folder: &str) -> Vec<(String, Vec<u8>)> {
    let mut files: Vec<(String, Vec<u8>)> = std::fs::read_dir(reference().join(folder))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_file())
        .map(|path| {
            (
                path.file_name().unwrap().to_string_lossy().into_owned(),
                std::fs::read(&path).unwrap(),
            )
        })
        .collect();
    files.sort();
    files
}

/// The folders of edge-case files, and the folder of the project each is put in.
const FOLDERS: [(&str, &str); 11] = [
    ("csv", "csv"),
    ("json", "json"),
    ("fwf", "fwf"),
    ("dta", "dta"),
    ("packed", "packed"),
    ("r/workbooks", "workbooks"),
    ("sav", "sav"),
    ("r/sav_files", "sav_files"),
    ("por", "por"),
    ("sas", "sas"),
    ("xpt", "xpt"),
];

/// A project in memory that holds every edge-case file, and keeps copies where asked.
fn project(copies: bool) -> (MemoryFileSystem, Project) {
    let fs = MemoryFileSystem::new();
    fs.add_file("/p/zeff.toml", manifest());
    for (from, to) in FOLDERS {
        for (name, bytes) in files_of(from) {
            fs.add_file(format!("/p/data/{to}/{name}"), bytes);
        }
    }
    if copies {
        fs.keep_copies();
    }
    let project = Project::open(&fs, Path::new("/p")).unwrap();
    (fs, project)
}

fn run(fs: &dyn FileSystem, project: &Project, script: &str) -> Outcome {
    run_script_with(
        fs,
        project,
        "scripts/main.zeff",
        script,
        &RunOptions::default(),
    )
}

/// What a run printed, and how it ended.
fn printed(outcome: &Outcome) -> (String, String, i32) {
    (
        outcome.output.stdout.clone(),
        outcome.output.stderr.clone(),
        outcome.exit_code,
    )
}

/// Every edge-case file imported as it is, and those that need an option with theirs.
fn calls() -> Vec<(String, String)> {
    let mut calls: Vec<(String, String)> = Vec::new();
    for (from, to) in FOLDERS {
        for (name, _) in files_of(from) {
            let path = format!("data/{to}/{name}");
            calls.push((path.clone(), format!("import(\"{path}\")")));
        }
    }
    for (path, options) in [
        ("data/csv/latin1.csv", "encoding: \"windows-1252\""),
        ("data/csv/decimal_comma.csv", "decimal: \",\""),
        ("data/csv/semicolon.csv", "delim: \";\""),
        ("data/csv/thousands.csv", "thousands: \",\""),
        ("data/csv/single_quotes.csv", "quote: \"'\""),
        ("data/csv/plain.csv", "header: false"),
        ("data/csv/plain.csv", "skip: 1, header: false"),
        ("data/csv/plain.csv", "names: snake"),
        ("data/csv/plain.csv", "na_values: [\"1\", \"a\"]"),
        ("data/csv/tab.tsv", "format: \"tsv\""),
        ("data/fwf/people.fwf", "widths: [5, 3, 12]"),
        (
            "data/fwf/people.fwf",
            "positions: [[1, 5], [9, 20]], names: [\"id\", \"town\"]",
        ),
        ("data/json/path.json", "records: \"data.items\""),
        ("data/json/records.json", "types: {id: Str}"),
        ("data/workbooks/made.xlsx", "sheet: 2"),
        ("data/workbooks/made.xlsx", "range: \"A1:B3\""),
        ("data/workbooks/book.ods", "sheet: 2"),
        ("data/packed/several.zip", "file: \"firms.csv\""),
        ("data/packed/several.zip", "file: \"scores.json\""),
        ("data/packed/semicolon.csv.gz", "decimal: \",\""),
        ("zeff:wages.csv", "types: {female: Bool}"),
        ("zeff:firms.xlsx", "sheet: 1"),
        ("zeff:sleep.dta", "names: keep"),
        ("data/sav/built_cp1250.sav", "encoding: \"windows-1250\""),
        ("data/sav/built_1251.sav", "encoding: \"koi8-r\""),
        ("data/sav/built_notes.sav", "names: snake"),
        ("data/por/built_1252.por", "encoding: \"windows-1251\""),
        ("data/por/built_notes.por", "names: snake"),
        ("data/sas/built_1251.sas7bdat", "encoding: \"koi8-r\""),
        ("data/sas/built_notes.sas7bdat", "names: snake"),
        ("data/sas/built_rle.sas7bdat", "format: \"sas\""),
        ("data/xpt/built.xpt", "encoding: \"windows-1250\""),
        ("data/xpt/built_notes.xpt", "names: snake"),
        ("zeff:sleep.json", "records: \"rows\""),
        ("zeff:sleep.zip", "file: \"sleep.csv\""),
        ("zeff:sleep.sas7bdat", "catalog: \"zeff:sleep.sas7bcat\""),
    ] {
        calls.push((path.to_string(), format!("import(\"{path}\", {options})")));
    }
    calls
}

#[test]
fn the_copy_of_every_edge_case_file_is_the_frame_a_fresh_parse_gives() {
    let (fs, project) = project(true);
    let saved = Path::new("/p/output/frame.arrow");
    let mut from_copies = 0;
    let mut refused = Vec::new();
    for (path, call) in calls() {
        // The frame printed whole, described, and written out as an Arrow file, which holds
        // every value, type, label and key of it.
        let script = format!("let d = {call}\nd\nd.describe()\nd.save(\"frame.arrow\")\n");
        let first = run(&fs, &project, &script);
        let first_frame = fs.read(saved).ok();
        let second = run(&fs, &project, &script);
        assert_eq!(printed(&second), printed(&first), "{call}");
        assert!(first.output.imports_from_copies.is_empty(), "{call}");
        if first.exit_code != 0 {
            // A file that needs an option it was not given: refused both times, nothing kept.
            assert!(second.output.imports_from_copies.is_empty(), "{call}");
            refused.push(call);
            continue;
        }
        let second_frame = fs.read(saved).ok();
        assert!(first_frame.is_some(), "{call}");
        let table = |bytes: &Option<Vec<u8>>| {
            zeff_columns::read_arrow_file(bytes.as_ref().unwrap())
                .unwrap()
                .table
        };
        assert_eq!(table(&second_frame), table(&first_frame), "{call}");
        assert_eq!(second_frame, first_frame, "{call}: the bytes of the frame");
        // A Parquet or an Arrow file is read in place. Every other file came from its copy.
        let in_place = [".parquet", ".arrow", ".feather"]
            .iter()
            .any(|end| path.ends_with(end));
        if in_place {
            assert!(second.output.imports_from_copies.is_empty(), "{call}");
        } else {
            assert_eq!(second.output.imports_from_copies, [path.as_str()], "{call}");
            from_copies += 1;
        }
    }
    // Most files are read as they are. The count is held so that the test cannot come to
    // pass by refusing everything.
    assert!(
        from_copies >= 80,
        "{from_copies} read from copies; refused: {refused:#?}"
    );
}

#[test]
fn a_file_system_that_keeps_no_copies_runs_as_before() {
    let (fs, project) = project(false);
    let script = "let d = import(\"data/csv/plain.csv\")\nd\n";
    let first = run(&fs, &project, script);
    let reads = fs.reads();
    let second = run(&fs, &project, script);
    assert_eq!(printed(&second), printed(&first));
    assert_eq!(first.exit_code, 0);
    assert!(second.output.imports_from_copies.is_empty());
    assert!(!fs.is_dir(Path::new("/p/.zeff/cache")));
    assert!(fs.reads() > reads, "the file is read again");
}

/// The frame names its source by the hash of the file's bytes, whether the files took the
/// hash as they read (where copies are kept) or the import took it (where none are): the
/// Arrow file saved from the frame is the same bytes, and holds the hash.
#[test]
fn the_source_of_a_frame_is_the_hash_of_its_file_wherever_it_is_taken() {
    let script = "let d = import(\"data/csv/plain.csv\")\nd.save(\"output/d.arrow\")\n";
    let saved = |copies: bool| -> Vec<u8> {
        let (fs, project) = project(copies);
        let outcome = run(&fs, &project, script);
        assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
        fs.read(Path::new("/p/output/d.arrow")).unwrap()
    };
    let (kept, plain) = (saved(true), saved(false));
    assert_eq!(kept, plain);
    let (fs, _) = project(false);
    let bytes = fs.read(Path::new("/p/data/csv/plain.csv")).unwrap();
    let named = format!("data/csv/plain.csv blake3:{}", zeff_hash::hash_hex(&bytes));
    assert!(
        kept.windows(named.len()).any(|w| w == named.as_bytes()),
        "the saved file names its source by the hash of the file"
    );
}

#[test]
fn the_file_is_not_read_when_its_copy_is() {
    let (fs, project) = project(true);
    // A large enough file that reading it is the cost: a thousand rows.
    let mut text = String::from("id,x,name\n");
    for i in 0..1_000 {
        text.push_str(&format!("{i},{}.5,n{i}\n", i * 3));
    }
    fs.add_file("/p/data/big.csv", &text);
    let script = "let d = import(\"data/big.csv\")\nprint(d.sum(x))\n";
    let first = run(&fs, &project, script);
    assert_eq!(first.exit_code, 0, "{}", first.output.stderr);
    // From here on the file itself is unreadable as text: were it read, the sum would change
    // or the import fail. Its size and times are put back by nothing, so the memory file
    // system is asked instead how the copy is used: by the files read.
    let before = fs.reads();
    let second = run(&fs, &project, script);
    assert_eq!(printed(&second), printed(&first));
    assert_eq!(second.output.imports_from_copies, ["data/big.csv"]);
    // The run reads its manifest's neighbours, the hashes, the small file and the copy, and
    // not the 16 kB of text: the files read hold no `big.csv`.
    assert_eq!(
        second.output.files_read,
        ["data/big.csv"],
        "it counts as read"
    );
    assert!(
        fs.reads() - before <= 8,
        "{} files read",
        fs.reads() - before
    );
}

#[test]
fn an_edit_that_keeps_the_size_and_the_modification_time_is_seen() {
    // L8 of open decision #231. The clock stands still, so every write has the same
    // modification time, and the two files have the same size.
    let (fs, project) = project(true);
    fs.set_clock(1_800_000_000_000_000);
    fs.add_file("/p/data/w.csv", "id,wage\n1,10\n2,20\n");
    let script = "let d = import(\"data/w.csv\")\nprint(d.sum(wage))\n";
    let first = run(&fs, &project, script);
    assert_eq!(first.output.stdout, "30\n", "{}", first.output.stderr);
    let again = run(&fs, &project, script);
    assert_eq!(again.output.imports_from_copies, ["data/w.csv"]);
    let info = fs.metadata(Path::new("/p/data/w.csv")).unwrap();
    fs.add_file("/p/data/w.csv", "id,wage\n1,11\n2,22\n");
    let now = fs.metadata(Path::new("/p/data/w.csv")).unwrap();
    assert_eq!((now.size, now.modified), (info.size, info.modified));
    assert_ne!(now.changed, info.changed);
    let edited = run(&fs, &project, script);
    assert_eq!(edited.output.stdout, "33\n", "{}", edited.output.stderr);
    assert!(edited.output.imports_from_copies.is_empty());
    // The copy of the edited file has taken the place of the first.
    let last = run(&fs, &project, script);
    assert_eq!(last.output.stdout, "33\n");
    assert_eq!(last.output.imports_from_copies, ["data/w.csv"]);
    assert_eq!(
        fs.list(Path::new("/p/.zeff/cache/imports")).unwrap().len(),
        2,
        "one copy and its small file"
    );
}

#[test]
fn each_table_of_a_transport_file_has_its_own_copy() {
    // A SAS transport file may hold several tables, and `table:` names the one to read
    // (release 0.12.0, step 9e). The copy of a frame is kept under the options of its
    // import, so the copy of one table never serves the import of another.
    let (fs, project) = project(true);
    fs.set_clock(1_800_000_000_000_000);
    fs.add_file(
        "/p/data/sleep.xpt",
        std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../packages/tier1/datasets/data/sleep.xpt"
        ))
        .unwrap(),
    );
    let first_table = "import(\"data/sleep.xpt\").head(2)\n";
    let sleep = "import(\"data/sleep.xpt\", table: \"SLEEP\").head(2)\n";
    let drugs = "import(\"data/sleep.xpt\", table: \"DRUGS\").head(2)\n";
    let by_first = run(&fs, &project, first_table);
    assert_eq!(by_first.exit_code, 0, "{}", by_first.output.stderr);
    assert!(by_first.output.imports_from_copies.is_empty());
    assert!(
        by_first.output.stdout.contains("extra   group   id"),
        "{}",
        by_first.output.stdout
    );
    // The second table is read from the file, not from the copy of the first.
    let by_drugs = run(&fs, &project, drugs);
    assert_eq!(by_drugs.exit_code, 0, "{}", by_drugs.output.stderr);
    assert!(by_drugs.output.imports_from_copies.is_empty());
    assert!(
        by_drugs.output.stdout.contains("dextro-hyoscyamine")
            && !by_drugs.output.stdout.contains("extra"),
        "{}",
        by_drugs.output.stdout
    );
    // Each is served by its own copy the next time, with the note it gave.
    for (script, earlier) in [(first_table, &by_first), (drugs, &by_drugs)] {
        let again = run(&fs, &project, script);
        assert_eq!(printed(&again), printed(earlier), "{script}");
        assert_eq!(
            again.output.imports_from_copies,
            ["data/sleep.xpt"],
            "{script}"
        );
    }
    // The first table by its name is another import, with a note of its own.
    let by_name = run(&fs, &project, sleep);
    assert_eq!(by_name.exit_code, 0, "{}", by_name.output.stderr);
    assert!(by_name.output.imports_from_copies.is_empty());
    assert_eq!(by_name.output.stdout, by_first.output.stdout);
    assert!(
        by_name
            .output
            .stderr
            .contains("SLEEP is read, as `table:` names it"),
        "{}",
        by_name.output.stderr
    );
    // A table the file does not hold is refused, and leaves no copy that answers for it.
    let absent = "import(\"data/sleep.xpt\", table: \"ADVERSE\")\n";
    for _ in 0..2 {
        let refused = run(&fs, &project, absent);
        assert_ne!(refused.exit_code, 0);
        assert!(
            refused
                .output
                .stderr
                .contains("error[Z0101]: no table `ADVERSE`"),
            "{}",
            refused.output.stderr
        );
        assert!(refused.output.imports_from_copies.is_empty());
    }
}

#[test]
fn a_changed_catalogue_of_formats_is_read_again() {
    // The value labels of a SAS file come from a second file, the catalogue `catalog:`
    // names (release 0.12.0, step 9d). The copy of the frame is kept under the bytes of
    // both, so that a catalogue that changes is not served by the copy made with the old.
    let (fs, project) = project(true);
    fs.set_clock(1_800_000_000_000_000);
    let held = |name: &str| std::fs::read(reference().join("sascat").join(name)).unwrap();
    fs.add_file("/p/data/labelled.sas7bdat", held("labelled.sas7bdat"));
    fs.add_file("/p/data/formats.sas7bcat", held("formats.sas7bcat"));
    let script = "let d = import(\"data/labelled.sas7bdat\", catalog: \"data/formats.sas7bcat\")\nd.select([SEX, ANSWER]).head(2)\n";
    let first = run(&fs, &project, script);
    assert_eq!(first.exit_code, 0, "{}", first.output.stderr);
    assert!(
        first.output.stdout.contains("Female   No"),
        "{}",
        first.output.stdout
    );
    assert!(first.output.imports_from_copies.is_empty());
    // Both files count as read, parsed or from the copy.
    assert_eq!(
        first.output.files_read,
        ["data/formats.sas7bcat", "data/labelled.sas7bdat"]
    );
    let second = run(&fs, &project, script);
    assert_eq!(printed(&second), printed(&first));
    assert_eq!(
        second.output.imports_from_copies,
        ["data/labelled.sas7bdat"]
    );
    assert_eq!(second.output.files_read, first.output.files_read);
    // The catalogue changes, and the data file does not.
    fs.add_file("/p/data/formats.sas7bcat", held("formats_1251.sas7bcat"));
    let changed = run(&fs, &project, script);
    assert_eq!(changed.exit_code, 0, "{}", changed.output.stderr);
    assert!(changed.output.imports_from_copies.is_empty());
    assert!(
        changed.output.stdout.contains("Женщина   нет"),
        "{}",
        changed.output.stdout
    );
    let again = run(&fs, &project, script);
    assert_eq!(printed(&again), printed(&changed));
    assert_eq!(again.output.imports_from_copies, ["data/labelled.sas7bdat"]);
    // Without the catalogue the file is another import, with no value labels, and the
    // copy made with the catalogue does not serve it.
    let plain = "let d = import(\"data/labelled.sas7bdat\")\nd.select([SEX, ANSWER]).head(2)\n";
    let bare = run(&fs, &project, plain);
    assert!(bare.output.imports_from_copies.is_empty());
    assert!(
        !bare.output.stdout.contains("Женщина") && bare.output.stdout.contains("  2     2   N"),
        "{}",
        bare.output.stdout
    );
    assert_eq!(bare.output.files_read, ["data/labelled.sas7bdat"]);
    // A catalogue that is not one is refused from the copy's side too: nothing is served.
    fs.add_file("/p/data/formats.sas7bcat", "id,wage\n1,2\n");
    let refused = run(&fs, &project, script);
    assert_ne!(refused.exit_code, 0);
    assert!(
        refused
            .output
            .stderr
            .contains("`data/formats.sas7bcat` is not a SAS catalogue of formats"),
        "{}",
        refused.output.stderr
    );
    assert!(refused.output.imports_from_copies.is_empty());
}

#[test]
fn a_file_under_new_times_with_the_same_bytes_keeps_its_copy() {
    // A file written again as it was, as a restore from a backup or a copy of the project
    // folder leaves it: its times are new, so it is read and hashed, found to be the file
    // the copy is of, and not parsed.
    let (fs, project) = project(true);
    fs.set_clock(1_800_000_000_000_000);
    let text = "id,wage\n1,10\n2,20\n";
    fs.add_file("/p/data/w.csv", text);
    let script = "let d = import(\"data/w.csv\")\nd\n";
    let first = run(&fs, &project, script);
    let copy = || {
        let folder = Path::new("/p/.zeff/cache/imports");
        let mut names = fs.list(folder).unwrap();
        names.retain(|name| name.ends_with(".arrow"));
        fs.metadata(&folder.join(&names[0])).unwrap()
    };
    let kept = copy();
    fs.set_clock(1_800_000_000_000_500);
    fs.add_file("/p/data/w.csv", text);
    let touched = run(&fs, &project, script);
    assert_eq!(printed(&touched), printed(&first));
    assert_eq!(touched.output.imports_from_copies, ["data/w.csv"]);
    assert_eq!(copy(), kept, "the copy is not written again");
    // The hash is kept under the new times, so the next run reads one file fewer: the copy
    // and not the file.
    let before = fs.reads();
    let next = run(&fs, &project, script);
    assert_eq!(next.output.imports_from_copies, ["data/w.csv"]);
    let from_copy = fs.reads() - before;
    fs.set_clock(1_800_000_000_000_900);
    fs.add_file("/p/data/w.csv", text);
    let before = fs.reads();
    let again = run(&fs, &project, script);
    assert_eq!(again.output.imports_from_copies, ["data/w.csv"]);
    // The file is read by the check before the run, for its columns, and by the import.
    assert_eq!(fs.reads() - before, from_copy + 2);
}

#[test]
fn a_run_says_the_same_from_a_copy_wherever_the_import_stands() {
    // The messages of an import point at the call and its options. Kept with the copy, they
    // are found again in another script, at another line, with the options in another order.
    let (fs, project) = project(true);
    fs.add_file(
        "/p/data/w.csv",
        "id,wage,day,town\n1,10,05/01/2024,Caf\u{e9}\n2,n/a,06/01/2024,Cafe\u{301}\n3,,n/a,\u{fffd}\n",
    );
    let one =
        "let d = import(\"data/w.csv\", types: {wage: Float, id: Str}, na_values: [\"n/a\"])\nd\n";
    let other = "print(\"first\")\n\nlet later =\n    import(\"data/w.csv\", na_values: [\"n/a\"], types: {wage: Float, id: Str})\nlater\n";
    let (plain, plain_project) = self::project(false);
    plain.add_file(
        "/p/data/w.csv",
        "id,wage,day,town\n1,10,05/01/2024,Caf\u{e9}\n2,n/a,06/01/2024,Cafe\u{301}\n3,,n/a,\u{fffd}\n",
    );
    let kept = run(&fs, &project, one);
    assert!(kept.output.imports_from_copies.is_empty());
    let moved = run(&fs, &project, other);
    assert_eq!(moved.output.imports_from_copies, ["data/w.csv"]);
    assert_eq!(
        printed(&moved),
        printed(&run(&plain, &plain_project, other))
    );
    assert_eq!(printed(&kept), printed(&run(&plain, &plain_project, one)));
    // What is said: the notes of the missing values and of the dates read as text, and the
    // warnings of the normalisation forms and of the replacement character, each with its
    // help, at the line the import now stands on.
    let said = &moved.output.stderr;
    for part in [
        "(line 4)",
        "looks like dates",
        "warning[W0601]",
        "warning[W0604]",
        "= help:",
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }
}

/// Several files read by one `import` (release 0.12.0, step 14a; open decision #421): each
/// file keeps its own copy, and a run that takes every file from its copy says what a run
/// that parses them says, the refusals among it.
#[test]
fn the_files_of_one_import_are_each_kept_and_say_the_same_from_their_copies() {
    let files: [(&str, &str); 4] = [
        (
            "/p/data/sales/jan.csv",
            "id,sales,region\n1,10,north\n2,NaN,south\n",
        ),
        ("/p/data/sales/feb.csv", "id;sales;region\n3;30,5;north\n"),
        ("/p/data/sales/mar.csv", "id,sales,bonus\n5,50,1\n6,60,0\n"),
        (
            "/p/data/sales/notes.json",
            "{\"rows\": [{\"id\": 7, \"sales\": 1.5}]}",
        ),
    ];
    let (fs, project) = project(true);
    let (plain, plain_project) = self::project(false);
    for (path, text) in files {
        fs.add_file(path, text);
        plain.add_file(path, text);
    }
    let stack = "let d = import(\"data/sales/*\", decimal: \",\", records: \"rows\")\nprint(d)\nd.describe()\n";
    let first = run(&fs, &project, stack);
    assert_eq!(first.exit_code, 0, "{}", first.output.stderr);
    assert!(first.output.imports_from_copies.is_empty());
    let second = run(&fs, &project, stack);
    assert_eq!(
        second.output.imports_from_copies,
        [
            "data/sales/feb.csv",
            "data/sales/jan.csv",
            "data/sales/mar.csv",
            "data/sales/notes.json"
        ]
    );
    let fresh = run(&plain, &plain_project, stack);
    assert_eq!(printed(&first), printed(&fresh));
    assert_eq!(printed(&second), printed(&fresh));
    // The same files at another line, as a list in another order: the copies serve, and
    // the notes of each file stand under its name at the new line.
    let listed = "print(1)\nlet d = import([\"data/sales/mar.csv\", \"data/sales/jan.csv\", \"data/sales/feb.csv\", \"data/sales/notes.json\"], records: \"rows\", decimal: \",\")\nprint(d)\n";
    let third = run(&fs, &project, listed);
    assert_eq!(third.output.imports_from_copies.len(), 4);
    assert_eq!(
        printed(&third),
        printed(&run(&plain, &plain_project, listed))
    );
    assert!(
        third.output.stderr.contains(
            "note: `data/sales/feb.csv`, delimiter `;` detected from the first line (line 2)"
        ),
        "{}",
        third.output.stderr
    );
    // A file read alone is another import than the same file read as one of several, which
    // passes over the options of other formats: neither serves the other.
    let alone = "let d = import(\"data/sales/mar.csv\", decimal: \",\")\nprint(d)\n";
    let by_itself = run(&fs, &project, alone);
    assert!(by_itself.output.imports_from_copies.is_empty());
    assert_eq!(
        run(&fs, &project, alone).output.imports_from_copies,
        ["data/sales/mar.csv"]
    );
    // The copy kept of a file of the stack was read with `records:` passed over. The same
    // call for that file alone is refused, as it is without a copy.
    let with_another = "import(\"data/sales/mar.csv\", decimal: \",\", records: \"rows\")\n";
    let refused = run(&fs, &project, with_another);
    assert_eq!(refused.exit_code, 1);
    assert!(refused.output.imports_from_copies.is_empty());
    assert_eq!(
        printed(&refused),
        printed(&run(&plain, &plain_project, with_another))
    );
    // An option that no file takes is refused from the copies as from the files, and so is
    // a variable of two types.
    for refused in [
        "import(\"data/sales/*.csv\", decimal: \",\", sheet: 2)\n",
        "import(\"data/sales/*\", records: \"rows\")\n",
    ] {
        let parsed = run(&fs, &project, refused);
        assert_eq!(parsed.exit_code, 1, "{refused}");
        let again = run(&fs, &project, refused);
        assert_eq!(printed(&again), printed(&parsed), "{refused}");
        assert_eq!(
            printed(&again),
            printed(&run(&plain, &plain_project, refused)),
            "{refused}"
        );
    }
    // One file changes: it alone is parsed again, and the stack holds its new rows.
    fs.add_file(
        "/p/data/sales/mar.csv",
        "id,sales,bonus\n5,50,1\n6,60,0\n8,80,1\n",
    );
    plain.add_file(
        "/p/data/sales/mar.csv",
        "id,sales,bonus\n5,50,1\n6,60,0\n8,80,1\n",
    );
    let changed = run(&fs, &project, stack);
    assert_eq!(
        changed.output.imports_from_copies,
        [
            "data/sales/feb.csv",
            "data/sales/jan.csv",
            "data/sales/notes.json"
        ]
    );
    assert_eq!(
        printed(&changed),
        printed(&run(&plain, &plain_project, stack))
    );
    assert!(
        changed.output.stdout.contains("d: 7 rows × 6 variables"),
        "{}",
        changed.output.stdout
    );
}

/// The files of a zip archive that `file:` names by a pattern (release 0.12.0, step 14b):
/// each is kept as a copy of its own, and a later run says of each what the first said.
#[test]
fn the_files_of_an_archive_are_each_kept_and_say_the_same_from_their_copies() {
    let archive = |mar: &[u8]| {
        zeff_columns::packed::zip_of(&[
            ("jan.csv", b"id,sales,region\n1,10,north\n2,NaN,south\n"),
            ("feb.csv", b"id;sales;region\n3;30,5;north\n"),
            ("mar.csv", mar),
            ("notes.json", b"{\"rows\": [{\"id\": 7, \"sales\": 1.5}]}"),
        ])
        .unwrap()
    };
    let first_archive = archive(b"id,sales,bonus\n5,50,1\n6,60,0\n");
    let (fs, project) = project(true);
    let (plain, plain_project) = self::project(false);
    fs.add_file("/p/data/year.zip", &first_archive);
    plain.add_file("/p/data/year.zip", &first_archive);
    let stack = "let d = import(\"data/year.zip\", file: \"*\", decimal: \",\", records: \"rows\")\nprint(d)\nd.describe()\n";
    let first = run(&fs, &project, stack);
    assert_eq!(first.exit_code, 0, "{}", first.output.stderr);
    assert!(first.output.imports_from_copies.is_empty());
    assert!(
        first.output.stdout.contains("d: 6 rows × 6 variables"),
        "{}",
        first.output.stdout
    );
    let second = run(&fs, &project, stack);
    // The run's record knows a copy by the file of the project it was made from, which is
    // the archive for each of its files.
    assert_eq!(second.output.imports_from_copies, ["data/year.zip"; 4]);
    let fresh = run(&plain, &plain_project, stack);
    assert_eq!(printed(&first), printed(&fresh));
    assert_eq!(printed(&second), printed(&fresh));
    assert!(
        second.output.stderr.contains(
            "note: `data/year.zip/feb.csv`, delimiter `;` detected from the first line (line 1)"
        ),
        "{}",
        second.output.stderr
    );
    // One file of the archive alone, by its name: another import than the same file as one
    // of several, so neither serves the other, and each says the same with and without.
    let alone = "print(1)\nlet d = import(\"data/year.zip\", file: \"mar.csv\")\nprint(d)\n";
    let by_itself = run(&fs, &project, alone);
    assert!(by_itself.output.imports_from_copies.is_empty());
    assert_eq!(
        printed(&by_itself),
        printed(&run(&plain, &plain_project, alone))
    );
    // Fewer files of the archive: the copies serve.
    let fewer = "let d = import(\"data/year.zip\", file: \"*.csv\", decimal: \",\", records: \"rows\")\nprint(d)\n";
    let some = run(&fs, &project, fewer);
    assert_eq!(some.output.imports_from_copies.len(), 3);
    assert_eq!(printed(&some), printed(&run(&plain, &plain_project, fewer)));
    // A refusal is the same from the copies as from the files.
    for refused in [
        "import(\"data/year.zip\", file: \"*\", records: \"rows\")\n",
        "import(\"data/year.zip\", file: \"*.csv\", decimal: \",\", sheet: 2)\n",
    ] {
        let parsed = run(&fs, &project, refused);
        assert_eq!(parsed.exit_code, 1, "{refused}");
        let again = run(&fs, &project, refused);
        assert_eq!(printed(&again), printed(&parsed), "{refused}");
        assert_eq!(
            printed(&again),
            printed(&run(&plain, &plain_project, refused)),
            "{refused}"
        );
    }
    // The archive packed again with one file changed: the stack holds its new rows, as a
    // run with no copies gives it.
    let second_archive = archive(b"id,sales,bonus\n5,50,1\n6,60,0\n8,80,1\n");
    fs.add_file("/p/data/year.zip", &second_archive);
    plain.add_file("/p/data/year.zip", &second_archive);
    let changed = run(&fs, &project, stack);
    assert_eq!(
        printed(&changed),
        printed(&run(&plain, &plain_project, stack))
    );
    assert!(
        changed.output.stdout.contains("d: 7 rows × 6 variables"),
        "{}",
        changed.output.stdout
    );
    // A copy is known by the archive it came out of, so none served this time, and the
    // next run has the four again.
    assert!(changed.output.imports_from_copies.is_empty());
    assert_eq!(
        run(&fs, &project, stack).output.imports_from_copies.len(),
        4
    );
}

/// The texts a property's file may hold, and the options an import of it may be given.
const TEXTS: [&str; 4] = [
    "id,wage,town\n1,12.5,Agra\n2,,Pune\n3,7,\n",
    "id;wage;town\n1;12,5;Agra\n2;;Pune\n3;7;\n",
    "id,wage,town\n1,12.5,Agra\n2,NA,Pune\n3,7,-\n",
    "a b c\n1 2 3\n4 5 6\n",
];
const OPTIONS: [&str; 14] = [
    "",
    ", delim: \";\"",
    ", delim: \",\"",
    ", decimal: \",\"",
    ", header: false",
    ", skip: 1",
    ", skip: 1, header: false",
    ", na_values: [\"-\", \"7\"]",
    ", types: {id: Str}",
    ", types: {wage: Str, id: Float}",
    ", names: snake",
    ", format: \"tsv\"",
    ", widths: [2, 3]",
    ", quote: \"'\"",
];

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(24)))]

    /// Any run of imports, with any option changed or the file changed between them, prints
    /// with the cache what it prints without it: a changed option or file is parsed again,
    /// and an import that comes back to what was kept is served what a fresh parse gives.
    #[test]
    fn any_change_of_option_or_file_gives_what_a_fresh_parse_gives(
        steps in prop::collection::vec((0..TEXTS.len(), 0..OPTIONS.len()), 1..7),
    ) {
        let (fs, project) = project(true);
        for (text, options) in steps {
            fs.add_file("/p/data/w.csv", TEXTS[text]);
            let script = format!(
                "let d = import(\"data/w.csv\"{})\nd\nd.describe()\n",
                OPTIONS[options]
            );
            let (plain, plain_project) = self::project(false);
            plain.add_file("/p/data/w.csv", TEXTS[text]);
            let fresh = run(&plain, &plain_project, &script);
            let cached = run(&fs, &project, &script);
            prop_assert_eq!(printed(&cached), printed(&fresh), "{}", script);
            // And once more, now from the copy where the import gave a frame.
            let again = run(&fs, &project, &script);
            prop_assert_eq!(printed(&again), printed(&fresh), "{}", script);
            prop_assert_eq!(
                again.output.imports_from_copies.len(),
                usize::from(fresh.exit_code == 0),
                "{}", script
            );
        }
    }
}

/// The number of cases of a property run: the usual number, multiplied by
/// `ZEFF_PROPERTY_MULTIPLIER` when the nightly job sets it (testing handbook, section 2.2).
fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

// ----- on the files of the machine, where a copy is mapped -----

/// A project in a folder of the machine, with a file of a thousand rows.
fn on_disk() -> (tempfile::TempDir, StdFileSystem, Project) {
    on_disk_of(1_000)
}

/// The same, with a file of `rows` rows.
fn on_disk_of(rows: usize) -> (tempfile::TempDir, StdFileSystem, Project) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("zeff.toml"), manifest()).unwrap();
    std::fs::create_dir(dir.path().join("data")).unwrap();
    let mut text = String::from("id,x,name,day\n");
    for i in 0..rows {
        text.push_str(&format!(
            "{i},{}.25,n{i},2024-01-{:02}\n",
            i * 3,
            i % 28 + 1
        ));
    }
    std::fs::write(dir.path().join("data/big.csv"), text).unwrap();
    let fs = StdFileSystem;
    let project = Project::open(&fs, dir.path()).unwrap();
    (dir, fs, project)
}

/// The one copy in the project's cache, and the small file beside it.
fn the_copy(root: &Path) -> (PathBuf, PathBuf) {
    let folder = root.join(".zeff/cache/imports");
    let mut copies: Vec<PathBuf> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "arrow"))
        .collect();
    assert_eq!(copies.len(), 1, "{copies:?}");
    let copy = copies.remove(0);
    let beside = copy.with_extension("json");
    (copy, beside)
}

const BIG: &str = "let d = import(\"data/big.csv\")\nprint(d.sum(x))\nd.tail(2)\nd.describe()\n";

#[test]
fn on_a_desktop_the_copy_is_mapped_and_the_run_prints_the_same() {
    let (dir, fs, project) = on_disk();
    assert_eq!(fs.copies(), Copies::Mapped);
    let first = run(&fs, &project, BIG);
    assert_eq!(first.exit_code, 0, "{}", first.output.stderr);
    assert!(first.output.imports_from_copies.is_empty());
    let (copy, beside) = the_copy(dir.path());
    let said = std::fs::read_to_string(&beside).unwrap();
    assert!(said.contains("\"packed\": false"), "{said}");
    // The copy is not packed: larger than the text's numbers, and an Arrow file as it lies.
    let bytes = std::fs::read(&copy).unwrap();
    assert!(bytes.starts_with(b"ARROW1") && bytes.ends_with(b"ARROW1"));
    for _ in 0..3 {
        let next = run(&fs, &project, BIG);
        assert_eq!(printed(&next), printed(&first));
        assert_eq!(next.output.imports_from_copies, ["data/big.csv"]);
    }
    // Nothing of a half-written file is left beside the copies.
    let left: Vec<String> = fs.list(&dir.path().join(".zeff/cache/imports")).unwrap();
    assert!(left.iter().all(|name| !name.ends_with(".part")), "{left:?}");
    assert_eq!(left.len(), 2);
}

#[test]
fn a_copy_cut_short_or_changed_is_passed_over_and_written_anew() {
    let (dir, fs, project) = on_disk();
    let first = run(&fs, &project, BIG);
    let (copy, _) = the_copy(dir.path());
    let good = std::fs::read(&copy).unwrap();
    let mut changed = good.clone();
    let middle = changed.len() / 2;
    changed[middle] ^= 0x10;
    for damaged in [&good[..good.len() / 2], &changed[..], &[][..]] {
        std::fs::write(&copy, damaged).unwrap();
        let next = run(&fs, &project, BIG);
        assert_eq!(printed(&next), printed(&first));
        assert!(next.output.imports_from_copies.is_empty());
        // The parse has put a whole copy back.
        assert_eq!(std::fs::read(&copy).unwrap(), good);
        let after = run(&fs, &project, BIG);
        assert_eq!(after.output.imports_from_copies, ["data/big.csv"]);
        assert_eq!(printed(&after), printed(&first));
    }
}

/// On a desktop the copy goes to its file as it is made and is hashed on the way: the hash
/// kept beside it is the hash of the file, the file is the copy written whole, and nothing
/// is left of the name it was written under.
#[test]
fn the_copy_written_as_a_stream_is_the_file_its_entry_describes() {
    let (dir, fs, project) = on_disk();
    let first = run(&fs, &project, BIG);
    assert_eq!(first.exit_code, 0, "{}", first.output.stderr);
    let (copy, beside) = the_copy(dir.path());
    let bytes = std::fs::read(&copy).unwrap();
    let entry = std::fs::read_to_string(&beside).unwrap();
    assert!(
        entry.contains(&format!("\"hash\": \"{}\"", zeff_hash::hash_hex(&bytes))),
        "{entry}"
    );
    assert!(
        entry.contains(&format!("\"size\": {}", bytes.len())),
        "{entry}"
    );
    let table = zeff_columns::read_copy(bytes.clone().into(), false).unwrap();
    assert_eq!(zeff_columns::write_copy(&table, false).unwrap(), bytes);
    let names: Vec<String> = std::fs::read_dir(copy.parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names.len(), 2, "{names:?}");
    // A copy that cannot be written whole leaves the file that was there, and no part.
    let failed = fs.replace_with(&copy, &mut |out| {
        out.write_all(b"half")?;
        Err(std::io::Error::other("stopped"))
    });
    assert!(failed.is_err());
    assert_eq!(std::fs::read(&copy).unwrap(), bytes);
    assert_eq!(
        std::fs::read_dir(copy.parent().unwrap()).unwrap().count(),
        2
    );
    // A file system that keeps its files in memory gathers the contents first.
    let memory = MemoryFileSystem::new();
    memory.add_file("/p/a.txt", "old");
    let failed = memory.replace_with(Path::new("/p/a.txt"), &mut |out| {
        out.write_all(b"half")?;
        Err(std::io::Error::other("stopped"))
    });
    assert!(failed.is_err());
    assert_eq!(memory.read(Path::new("/p/a.txt")).unwrap(), b"old");
    memory
        .replace_with(Path::new("/p/a.txt"), &mut |out| out.write_all(b"new"))
        .unwrap();
    assert_eq!(memory.read(Path::new("/p/a.txt")).unwrap(), b"new");
}

#[test]
fn a_copy_under_other_times_is_hashed_once_and_mapped_after() {
    // A project copied to another folder, or restored from a backup, has its copies under
    // new times. The copy is then read through and hashed, found to be the copy, and its
    // new times are noted.
    let (dir, fs, project) = on_disk();
    let first = run(&fs, &project, BIG);
    let (copy, beside) = the_copy(dir.path());
    let before = std::fs::read_to_string(&beside).unwrap();
    let bytes = std::fs::read(&copy).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(&copy, &bytes).unwrap();
    let next = run(&fs, &project, BIG);
    assert_eq!(printed(&next), printed(&first));
    assert_eq!(next.output.imports_from_copies, ["data/big.csv"]);
    let after = std::fs::read_to_string(&beside).unwrap();
    assert_ne!(after, before, "the new times are noted");
    let last = run(&fs, &project, BIG);
    assert_eq!(last.output.imports_from_copies, ["data/big.csv"]);
    assert_eq!(std::fs::read_to_string(&beside).unwrap(), after);
}

#[test]
fn a_changed_file_on_disk_is_parsed_again() {
    let (dir, fs, project) = on_disk();
    let first = run(&fs, &project, BIG);
    let path = dir.path().join("data/big.csv");
    let text = std::fs::read_to_string(&path).unwrap();
    // The same size: one digit of one value changed.
    let edited = text.replacen("3.25", "4.25", 1);
    assert_eq!(edited.len(), text.len());
    assert_ne!(edited, text);
    let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(&path, &edited).unwrap();
    // The modification time put back, as a tool that restores a file's time does. Where the
    // file system keeps a change time, the edit is seen all the same (L8).
    let file = std::fs::File::options().write(true).open(&path).unwrap();
    file.set_modified(modified).unwrap();
    drop(file);
    let next = run(&fs, &project, BIG);
    if cfg!(unix) {
        assert!(next.output.imports_from_copies.is_empty());
        assert_ne!(next.output.stdout, first.output.stdout);
        assert!(first.output.stdout.starts_with("1498750\n"));
        assert!(
            next.output.stdout.starts_with("1498751\n"),
            "{}",
            next.output.stdout
        );
    }
}

// ----- the memory budget and a copy (step 25b; section 8.3, point 7) -----

fn run_within(fs: &dyn FileSystem, project: &Project, script: &str, memory: u64) -> Outcome {
    let options = RunOptions {
        memory: Some(memory),
        ..RunOptions::default()
    };
    run_script_with(fs, project, "scripts/main.zeff", script, &options)
}

/// The bytes a run noted for the frame it bound to `name`.
fn bound(outcome: &Outcome, name: &str) -> usize {
    use zeff_engine::interpreter::MemoryNote;
    outcome
        .output
        .memory
        .iter()
        .find_map(|note| match note {
            MemoryNote::Bound {
                name: bound, own, ..
            } if bound == name => Some(*own),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no frame bound to `{name}`"))
}

const SUMMED: &str =
    "let d = import(\"data/big.csv\")\nprint(d.sum(x))\nd.save(\"all.arrow\")\nprint(d.n_rows())\n";

#[test]
fn a_frame_larger_than_the_budget_is_summarised_by_one_column_from_its_mapped_copy() {
    let (dir, fs, project) = on_disk_of(20_000);
    let file = std::fs::metadata(dir.path().join("data/big.csv"))
        .unwrap()
        .len();
    // A run with no budget keeps the copy, and says what the frame takes in memory.
    let free = run(&fs, &project, SUMMED);
    assert_eq!(free.exit_code, 0, "{}", free.output.stderr);
    let frame = bound(&free, "d") as u64;
    assert!(frame > 500_000, "{frame}");
    // The budget: six tenths of the frame, and far less than a parse of the file may take.
    let budget = frame * 6 / 10;
    assert!(5 * file > 4 * budget);
    let within = run_within(&fs, &project, SUMMED, budget);
    assert_eq!(within.output.imports_from_copies, ["data/big.csv"]);
    // The import and the sum of one column run. Nothing of the frame counts when it is
    // bound, and one column of four after the sum.
    assert!(bound(&within, "d") < 4_096, "{}", bound(&within, "d"));
    let sum = free.output.stdout.lines().next().unwrap();
    assert_eq!(within.output.stdout, format!("{sum}\n"));
    // `save` reads every column, and the frame then counts in full: the statement after
    // it is not run, and the message says what the run keeps.
    assert_ne!(within.exit_code, 0);
    let said = &within.output.stderr;
    assert!(said.contains("error[Z0704]"), "{said}");
    assert!(said.contains("print(d.n_rows())"), "{said}");
    assert!(
        !within.output.stdout.contains("20000"),
        "{}",
        within.output.stdout
    );
    assert!(!said.contains("to read `data/big.csv`"), "{said}");
    // A run that takes the hash of each result, as `zeff run` does, is refused nothing more
    // and holds nothing more: the frame's hash is its copy's, and no column is read for it.
    let hashing = run_hashing(&fs, &project, SUMMED, Some(budget));
    assert_eq!(printed(&hashing), printed(&within));
    assert_eq!(hashing.output.memory, within.output.memory);
    assert!(hashing.output.statements[0].hash.is_some());
    assert_eq!(hashing.output.hashed_bytes, 0);
    // Frames made from it are hashed by looking at them, which counts no column as read
    // and gathers no selection: the run holds what it held, and says the same.
    let derived = "let d = import(\"data/big.csv\")\nlet part = d.select([id, name])\nlet some = d.where(x > 100.0)\nprint(d.sum(x))\nprint(part.n_rows())\nprint(d.n_rows())\n";
    let plain = run_within(&fs, &project, derived, budget);
    let hashing = run_hashing(&fs, &project, derived, Some(budget));
    assert_eq!(plain.exit_code, 0, "{}", plain.output.stderr);
    assert_eq!(printed(&hashing), printed(&plain));
    assert_eq!(hashing.output.memory, plain.output.memory);
    assert!(hashing.output.hashed_bytes > 100_000);
    assert!(
        hashing.output.statements[..3]
            .iter()
            .all(|s| s.hash.is_some())
    );
    // Without the copy the same run is refused at the import, by the rule of a parse, and
    // nothing is read.
    let (_other_dir, other_fs, other) = on_disk_of(20_000);
    let refused = run_within(&other_fs, &other, SUMMED, budget);
    assert_ne!(refused.exit_code, 0);
    let said = &refused.output.stderr;
    assert!(said.contains("error[Z0704]"), "{said}");
    assert!(said.contains("to read `data/big.csv`, a file of"), "{said}");
    assert_eq!(refused.output.stdout, "");
    // The refusal is, to the letter, what a run that keeps no copies says.
    let plain = MemoryFileSystem::new();
    plain.add_file("/p/zeff.toml", manifest());
    plain.add_file(
        "/p/data/big.csv",
        std::fs::read(dir.path().join("data/big.csv")).unwrap(),
    );
    let plain_project = Project::open(&plain, Path::new("/p")).unwrap();
    let as_before = run_within(&plain, &plain_project, SUMMED, budget);
    assert_eq!(printed(&refused), printed(&as_before));
}

#[test]
fn a_touched_file_is_served_by_its_copy_under_a_budget_that_refuses_a_parse() {
    let (dir, fs, project) = on_disk_of(20_000);
    let script = "let d = import(\"data/big.csv\")\nprint(d.sum(x))\n";
    let free = run(&fs, &project, script);
    let frame = bound(&free, "d") as u64;
    // The file written again as it was: its hash is not known until it is read.
    let path = dir.path().join("data/big.csv");
    let text = std::fs::read(&path).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(&path, &text).unwrap();
    let within = run_within(&fs, &project, script, frame / 2);
    assert_eq!(within.exit_code, 0, "{}", within.output.stderr);
    assert_eq!(within.output.imports_from_copies, ["data/big.csv"]);
    assert_eq!(printed(&within), printed(&free));
    // The file changed: no copy serves, and the parse is refused after the read.
    std::fs::write(&path, [&text[..], b"1,2.5,x,2024-01-01\n"].concat()).unwrap();
    let refused = run_within(&fs, &project, script, frame / 2);
    assert_ne!(refused.exit_code, 0);
    assert!(
        refused
            .output
            .stderr
            .contains("to read `data/big.csv`, a file of"),
        "{}",
        refused.output.stderr
    );
    assert!(refused.output.imports_from_copies.is_empty());
}

#[test]
fn a_packed_copy_is_read_where_the_budget_has_room_for_what_it_unpacks_to() {
    let (fs, project) = project(true);
    let mut text = String::from("id,x,name\n");
    for i in 0..20_000 {
        text.push_str(&format!("{i},{}.5,n{}\n", i * 3, i % 50));
    }
    fs.add_file("/p/data/big.csv", &text);
    let script = "let d = import(\"data/big.csv\")\nprint(d.sum(x))\n";
    let file = text.len() as u64;
    // A budget with room for the parse keeps the copy.
    let first = run_within(&fs, &project, script, 6 * file);
    assert_eq!(first.exit_code, 0, "{}", first.output.stderr);
    let frame = bound(&first, "d") as u64;
    assert!(frame < 4 * file && 2 * frame > file, "{frame} of {file}");
    // A budget that a parse passes, and the copy does not: the copy is read.
    let budget = 3 * file;
    let second = run_within(&fs, &project, script, budget);
    assert_eq!(second.exit_code, 0, "{}", second.output.stderr);
    assert_eq!(second.output.imports_from_copies, ["data/big.csv"]);
    assert_eq!(printed(&second), printed(&first));
    // A packed copy is unpacked into memory of its own, and counts as any frame does.
    assert!(bound(&second, "d") as u64 >= frame / 2);
    // A budget with no room for what the copy unpacks to: the copy is not read, the parse
    // is judged by its rule and refused, in the words of a run that keeps no copies.
    let small = frame / 4;
    let refused = run_within(&fs, &project, script, small);
    assert_ne!(refused.exit_code, 0);
    assert!(refused.output.imports_from_copies.is_empty());
    let (plain, plain_project) = self::project(false);
    plain.add_file("/p/data/big.csv", &text);
    let as_before = run_within(&plain, &plain_project, script, small);
    assert_eq!(printed(&refused), printed(&as_before));
    assert!(
        refused.output.stderr.contains("to read `data/big.csv`"),
        "{}",
        refused.output.stderr
    );
}

#[test]
fn a_fresh_run_under_a_budget_is_judged_as_a_first_run_is() {
    // A project that holds the copy of its file, and one that never kept any.
    let (dir, fs, project) = on_disk_of(20_000);
    let free = run(&fs, &project, SUMMED);
    assert_eq!(free.exit_code, 0, "{}", free.output.stderr);
    let (_other_dir, other, other_project) = on_disk_of(20_000);
    // A budget the mapped copy fits in and a parse of the file does not.
    let budget = bound(&free, "d") as u64 * 6 / 10;
    let first = run_within(&other, &other_project, SUMMED, budget);
    assert_ne!(first.exit_code, 0);
    assert!(first.output.stderr.contains("to read `data/big.csv`"));
    // A fresh run takes no copy, so it is told what the first run is told, and not what a
    // run that takes the copy is told (release 0.11.0, step 30c).
    let options = RunOptions {
        memory: Some(budget),
        fresh: true,
        ..RunOptions::default()
    };
    let fresh = run_script_with(&fs, &project, "scripts/main.zeff", SUMMED, &options);
    assert_eq!(printed(&fresh), printed(&first));
    assert!(fresh.output.imports_from_copies.is_empty());
    let taking = run_within(&fs, &project, SUMMED, budget);
    assert_ne!(printed(&taking), printed(&first));
    let _ = dir;
}

#[test]
fn the_imports_of_one_statement_share_the_budget() {
    let (fs, project) = project(true);
    let mut text = String::from("id,x\n");
    for i in 0..5_000 {
        text.push_str(&format!("{i},{}.5\n", i * 3));
    }
    fs.add_file("/p/data/a.csv", &text);
    fs.add_file("/p/data/b.csv", &text);
    let file = text.len() as u64;
    let script =
        "let d = import(\"data/a.csv\").append(import(\"data/b.csv\"))\nprint(d.n_rows())\n";
    // Room for one parse and not for two: the second is refused, with both in the message,
    // as a run that keeps no copies says it before the statement.
    let (plain, plain_project) = self::project(false);
    plain.add_file("/p/data/a.csv", &text);
    plain.add_file("/p/data/b.csv", &text);
    for budget in [7 * file, 12 * file] {
        let (fresh, fresh_project) = self::project(true);
        fresh.add_file("/p/data/a.csv", &text);
        fresh.add_file("/p/data/b.csv", &text);
        let with_copies = run_within(&fresh, &fresh_project, script, budget);
        let as_before = run_within(&plain, &plain_project, script, budget);
        assert_eq!(printed(&with_copies), printed(&as_before), "{budget}");
        assert_eq!(with_copies.exit_code == 0, budget == 12 * file);
    }
    let _ = (fs, project);
}

// ----- the examples of the help pages -----

#[test]
fn every_help_example_that_imports_prints_the_same_from_its_copies() {
    use zeff_engine::examples::{fixture_project, run_page_with};
    use zeff_engine::registry::{bodies, registry, zeff_bodies};
    let registry = registry().unwrap_or_else(|e| panic!("{e:?}"));
    let mut pages = 0;
    let mut from_copies = 0;
    for function in registry.functions() {
        let examples = function.doc.examples.as_slice();
        let imports = examples
            .iter()
            .flat_map(|example| &example.code)
            .any(|line| line.contains("import("));
        if !imports {
            continue;
        }
        pages += 1;
        let (fs, project) = fixture_project();
        fs.keep_copies();
        let run = || {
            run_page_with(
                &fs,
                &project,
                &[],
                examples,
                &RunOptions::default(),
                registry,
                bodies(),
                zeff_bodies(),
            )
        };
        let (first, first_outcome) = run();
        let (second, second_outcome) = run();
        let name = function.spec.name;
        assert_eq!(second, first, "the page of `{name}`");
        assert_eq!(
            printed(&second_outcome),
            printed(&first_outcome),
            "`{name}`"
        );
        assert!(
            first_outcome.output.imports_from_copies.len()
                <= second_outcome.output.imports_from_copies.len()
        );
        from_copies += second_outcome.output.imports_from_copies.len();
    }
    assert!(pages >= 3, "{pages} pages import a file");
    assert!(from_copies >= 12, "{from_copies} imports came from copies");
}

// ----- the hash of an imported frame (step 28b) -----

/// A run that takes the hash of each statement's result, as `zeff run` does.
fn run_hashing(
    fs: &dyn FileSystem,
    project: &Project,
    script: &str,
    memory: Option<u64>,
) -> Outcome {
    let options = RunOptions {
        hash_results: true,
        memory,
        ..RunOptions::default()
    };
    run_script_with(fs, project, "scripts/main.zeff", script, &options)
}

/// The hash of an imported frame is the same wherever the frame is taken from: parsed in a
/// project that keeps no copies, where it is the hash of the frame's Arrow file made to be
/// hashed; parsed on a desktop, where it is the hash of the copy as it was written; and
/// taken from the copy, where it is the hash the copy was written under, and the frame is
/// not read. Held for every edge-case file.
#[test]
fn the_hash_of_an_imported_frame_is_the_same_parsed_or_from_its_copy() {
    let (plain_fs, plain) = project(false);
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("zeff.toml"), manifest()).unwrap();
    for (from, to) in FOLDERS {
        let folder = dir.path().join("data").join(to);
        std::fs::create_dir_all(&folder).unwrap();
        for (name, bytes) in files_of(from) {
            std::fs::write(folder.join(name), bytes).unwrap();
        }
    }
    let fs = StdFileSystem;
    let on_disk = Project::open(&fs, dir.path()).unwrap();
    assert_eq!(fs.copies(), Copies::Mapped);
    let hash = |outcome: &Outcome| {
        outcome
            .output
            .statements
            .first()
            .and_then(|statement| statement.hash.clone())
    };
    let mut served = 0;
    for (path, call) in calls() {
        let script = format!("let d = {call}\n");
        let parsed = run_hashing(&plain_fs, &plain, &script, None);
        let first = run_hashing(&fs, &on_disk, &script, None);
        let second = run_hashing(&fs, &on_disk, &script, None);
        assert_eq!(first.exit_code, parsed.exit_code, "{call}");
        assert_eq!(second.exit_code, parsed.exit_code, "{call}");
        if parsed.exit_code != 0 {
            assert_eq!(
                (hash(&parsed), hash(&first), hash(&second)),
                (None, None, None)
            );
            continue;
        }
        assert!(hash(&parsed).is_some(), "{call}");
        assert!(parsed.output.hashed_bytes > 0, "{call}");
        assert_eq!(hash(&first), hash(&parsed), "{call}: parsed on disk");
        assert_eq!(hash(&second), hash(&parsed), "{call}: from the copy");
        if second.output.imports_from_copies.is_empty() {
            // A Parquet or an Arrow file is read in place, and its frame hashed each time.
            assert!(second.output.hashed_bytes > 0, "{call}");
            continue;
        }
        assert_eq!(second.output.imports_from_copies, [path.as_str()], "{call}");
        assert_eq!(first.output.hashed_bytes, 0, "{call}: the copy as written");
        assert_eq!(second.output.hashed_bytes, 0, "{call}: the copy kept");
        served += 1;
    }
    assert!(served >= 80, "{served} frames had the hash of their copy");
}
