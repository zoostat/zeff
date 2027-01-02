//! The replication package (Engine and Project Specification, section 2.1; open decisions
//! #229, point 2, and #231, L4, L8 and L10; release 0.11.0, step 33): what it holds, what is
//! refused, the first page, and the identity of its bytes.

use std::io::Read;
use std::path::Path;
use zeff_engine::VERSION;
use zeff_engine::fs::{FileSystem, MemoryFileSystem};
use zeff_engine::project::Project;
use zeff_engine::replication::{
    Data, FIRST_PAGE, LEFT_OUT, Messages, Package, Quote, Written, git_commit, is_without_words,
    package, warnings, without_words, write,
};
use zeff_engine::run::{RunOptions, run_script_with};
use zeff_engine::run_record::{Build, Record, keep};

/// 22 November 2026, 14:03:22, as the clock gives it: microseconds since 1970.
const A_SUNDAY: i64 = 1_795_356_202_000_000;
const MINUTE: i64 = 60_000_000;
const WAGES: &str = "id,wage,educ\n1,10.5,12\n2,12.0,14\n3,,16\n4,20.0,18\n5,15.5,16\n6,9.0,10\n";
const MORE: &str = "id,bonus\n1,2.0\n2,0.5\n";
const CLEAN: &str = "scripts/clean.zeff";
const REPORT: &str = "scripts/report.zeff";
const CLEAN_TEXT: &str = "let w = import(\"data/wages.csv\")\nlet kept = w.where(!is_missing(wage))\nkept.save(\"output/clean.csv\")\n";
const REPORT_TEXT: &str = "let c = import(\"output/clean.csv\")\nprint(c.mean(wage))\n";
const COMMIT: &str = "3f2a9c41d07b5e8846a1c2d3e4f5061728394a5b";

struct Lab {
    fs: MemoryFileSystem,
}

impl Lab {
    fn with(project_file: &str) -> Lab {
        let fs = MemoryFileSystem::new();
        fs.add_file("/p/zeff.toml", project_file);
        fs.add_file("/p/data/wages.csv", WAGES);
        fs.set_clock(A_SUNDAY);
        Lab { fs }
    }

    fn new() -> Lab {
        Lab::with(&format!(
            "[project]\nname = \"p\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\n"
        ))
    }

    /// A project that reads a data root beside it.
    fn with_root() -> Lab {
        let lab = Lab::with(&format!(
            "[project]\nname = \"p\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\n\n[data]\nlfs = {{ path = \"../roots/lfs\" }}\n"
        ));
        lab.fs.add_file("/roots/lfs/wave1/more.csv", MORE);
        lab
    }

    fn project(&self) -> Project {
        Project::open(&self.fs, Path::new("/p")).expect("the project opens")
    }

    /// Write `text` as `script` and run it under `options`, keeping its record as `zeff run`
    /// does; the clock then goes on a minute.
    fn run_under(&self, script: &str, text: &str, options: &RunOptions) {
        self.fs.add_file(Path::new("/p").join(script), text);
        let project = self.project();
        let registry = zeff_engine::registry::registry().expect("the registry builds");
        let outcome = run_script_with(&self.fs, &project, script, text, options);
        let (mut record, _) = Record::with_facts(
            &self.fs,
            &project,
            script,
            text,
            &outcome,
            options,
            Build::plain("source"),
            registry,
        );
        keep(&self.fs, &project.root, &mut record).expect("the record is kept");
        zeff_engine::data_manifest::keep(&self.fs, &project, &record).expect("the manifest");
        let now = self.fs.now().expect("the clock is set");
        self.fs.set_clock(now + MINUTE);
    }

    /// A whole run, with the hash of each result taken as `zeff run` takes it.
    fn run(&self, script: &str, text: &str) {
        self.run_under(
            script,
            text,
            &RunOptions {
                hash_results: true,
                ..RunOptions::default()
            },
        );
    }

    /// The two scripts of the tests, the second reading what the first writes.
    fn joined() -> Lab {
        let lab = Lab::new();
        lab.run(CLEAN, CLEAN_TEXT);
        lab.run(REPORT, REPORT_TEXT);
        lab
    }

    fn package(&self, data: Data) -> Result<Package, Vec<String>> {
        package(&self.fs, &self.project(), data, Messages::Full)
    }

    /// The package written to `/p/replication.zip`: what was written, and its bytes.
    fn written(&self, data: Data) -> (Written, Vec<u8>) {
        let package = self.package(data).expect("the package is made");
        let out = Path::new("/p/replication.zip");
        let written = write(&self.fs, &package, out).expect("the package is written");
        (written, self.fs.read(out).expect("the package is there"))
    }
}

/// The entries of an archive, each with its bytes, in the archive's order.
fn entries(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("an archive");
    let names: Vec<String> = archive
        .file_names_raw()
        .map(|name| String::from_utf8(name.to_vec()).expect("a name in UTF-8"))
        .collect();
    names
        .into_iter()
        .map(|name| {
            let mut file = archive
                .by_name_with_options(&name, Default::default())
                .expect("the entry opens");
            let mut data = Vec::new();
            file.read_to_end(&mut data).expect("the entry reads");
            (name, data)
        })
        .collect()
}

#[test]
fn a_package_holds_the_project_its_data_and_the_latest_record_of_each_script() {
    let lab = Lab::joined();
    // An earlier run of a script, a partial run after its latest whole run, a function and
    // an output are in the project too.
    lab.run(REPORT, REPORT_TEXT);
    lab.run_under(
        REPORT,
        REPORT_TEXT,
        &RunOptions {
            statements: Some(vec![1]),
            ..RunOptions::default()
        },
    );
    lab.fs.add_file(
        "/p/functions/half.zeff",
        "fn half(x: Float) -> Float {\n    x / 2\n}\n",
    );
    lab.fs.add_file("/p/notes.txt", "not part of the package");
    let (written, bytes) = lab.written(Data::Checksums);
    let entries = entries(&bytes);
    let names: Vec<&str> = entries.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        [
            "REPLICATION.md",
            ".zeff/data.json",
            ".zeff/runs/2026-11-22T14-03-22/run.json",
            ".zeff/runs/2026-11-22T14-05-22/run.json",
            "data/wages.csv",
            "functions/half.zeff",
            "scripts/clean.zeff",
            "scripts/report.zeff",
            "zeff.toml",
        ]
    );
    assert_eq!(written.files, 9);
    assert_eq!(written.bytes, bytes.len() as u64);
    // Each file is carried as it is in the project.
    for (name, data) in &entries {
        if name == FIRST_PAGE || name == ".zeff/data.json" {
            continue;
        }
        let kept = lab.fs.read(&Path::new("/p").join(name)).expect("the file");
        assert_eq!(*data, kept, "{name}");
    }
    // The manifest is the one the two records give: the data alone, read by the script
    // that reads it.
    let manifest = String::from_utf8(entries[1].1.clone()).unwrap();
    let manifest = zeff_engine::data_manifest::DataManifest::read(&manifest).expect("a manifest");
    let listed: Vec<(&str, &[String])> = manifest
        .files
        .iter()
        .map(|file| (file.path.as_str(), file.read_by.as_slice()))
        .collect();
    assert_eq!(
        listed,
        [
            ("data/wages.csv", &[CLEAN.to_string()][..]),
            ("output/clean.csv", &[REPORT.to_string()][..]),
        ]
    );
    let page = String::from_utf8(entries[0].1.clone()).unwrap();
    insta::assert_snapshot!("first_page", page.replace(VERSION, "<version>"));
}

#[test]
fn the_same_project_gives_the_same_bytes() {
    let (_, first) = Lab::joined().written(Data::Checksums);
    let lab = Lab::joined();
    let (_, second) = lab.written(Data::Checksums);
    assert_eq!(first, second, "two projects made the same way");
    // The package written before is no part of the next one.
    let (_, third) = lab.written(Data::Checksums);
    assert_eq!(second, third, "the same project twice");
    // Without a data root the two choices of `--data` carry the same files, and the first
    // page says nothing of the choice.
    let (_, copied) = lab.written(Data::Copy);
    assert_eq!(second, copied);
}

/// The project of the frozen package: its files as they were when its records were made,
/// so that the bytes of its package are held as written here on every target, whatever
/// engine builds the test.
fn frozen() -> MemoryFileSystem {
    let fs = MemoryFileSystem::new();
    fs.add_file(
        "/p/zeff.toml",
        "[project]\nname = \"p\"\nzeff = \"0.11.0\"\nedition = \"preview\"\n",
    );
    fs.add_file("/p/data/wages.csv", WAGES);
    fs.add_file("/p/scripts/clean.zeff", CLEAN_TEXT);
    fs.add_file("/p/scripts/report.zeff", REPORT_TEXT);
    fs.add_file(
        "/p/.zeff/runs/2026-11-22T14-03-22/run.json",
        include_str!("replication/clean.json"),
    );
    fs.add_file(
        "/p/.zeff/runs/2026-11-22T14-04-22/run.json",
        include_str!("replication/report.json"),
    );
    fs
}

#[test]
fn the_bytes_of_a_package_are_the_same_on_every_target() {
    let fs = frozen();
    let project = Project::open(&fs, Path::new("/p")).expect("the project opens");
    let package =
        package(&fs, &project, Data::Checksums, Messages::Full).expect("the package is made");
    let out = Path::new("/p/replication.zip");
    write(&fs, &package, out).expect("the package is written");
    let bytes = fs.read(out).unwrap();
    // The frozen records hold the memory each run's program held, and the page gives the
    // larger with its script.
    assert!(
        package.first_page.contains(
            "## Time and memory\n\nThe author's runs together took 2.3 s, on `aarch64-apple-darwin`.\nThe most memory the program used in one run was 41.3 MB, for `scripts/report.zeff`.\n"
        ),
        "{}",
        package.first_page
    );
    assert_eq!(
        (bytes.len(), zeff_hash::hash_hex(&bytes).as_str()),
        (FROZEN_BYTES, FROZEN_HASH),
        "the bytes of the frozen package changed: where the first page or the archive was meant to change, the two constants are these"
    );
}

const FROZEN_BYTES: usize = 5102;
const FROZEN_HASH: &str = "b7a04b0c538ab0634d15ce7e05ae3975dbd5867f4accca1e74d9d1dc0c018ff1";

#[test]
fn a_package_that_would_not_agree_with_its_records_is_refused() {
    // No record at all.
    let lab = Lab::new();
    lab.fs.add_file("/p/scripts/main.zeff", "print(1)\n");
    insta::assert_snapshot!(
        "no_record",
        lab.package(Data::Checksums).unwrap_err().join("\n")
    );

    // A script changed, a data file changed without a change of size, and both at once
    // are each named.
    let lab = Lab::joined();
    lab.fs
        .add_file("/p/scripts/report.zeff", format!("{REPORT_TEXT}print(2)\n"));
    lab.fs
        .add_file("/p/data/wages.csv", WAGES.replace("10.5", "10.6"));
    insta::assert_snapshot!(
        "changed",
        lab.package(Data::Checksums).unwrap_err().join("\n")
    );

    // A data file that is gone.
    let lab = Lab::joined();
    lab.fs.remove_file(Path::new("/p/data/wages.csv")).unwrap();
    insta::assert_snapshot!("gone", lab.package(Data::Checksums).unwrap_err().join("\n"));

    // The first script run again with another result: the second read what the earlier
    // run wrote.
    let lab = Lab::joined();
    lab.run(
        CLEAN,
        "let w = import(\"data/wages.csv\")\nlet kept = w.where(wage > 10)\nkept.save(\"output/clean.csv\")\n",
    );
    insta::assert_snapshot!(
        "stale_join",
        lab.package(Data::Checksums).unwrap_err().join("\n")
    );
    // Run again, the second script agrees with it and the package is made.
    lab.run(REPORT, REPORT_TEXT);
    assert!(lab.package(Data::Checksums).is_ok());

    // The script that wrote the file is no longer in the project.
    let lab = Lab::joined();
    lab.fs
        .remove_file(Path::new("/p/scripts/clean.zeff"))
        .unwrap();
    insta::assert_snapshot!(
        "writer_gone",
        lab.package(Data::Checksums).unwrap_err().join("\n")
    );

    // A record of another engine than the one the project pins.
    let lab = Lab::joined();
    lab.fs.add_file(
        "/p/zeff.toml",
        "[project]\nname = \"p\"\nzeff = \"0.10.0\"\nedition = \"preview\"\n",
    );
    let refused = lab.package(Data::Checksums).unwrap_err();
    assert_eq!(refused.len(), 2);
    assert_eq!(
        refused[0],
        format!(
            "the run `2026-11-22T14-03-22` of `scripts/clean.zeff` was made by Zeff {VERSION}, and the project pins Zeff 0.10.0. Run the script again, then export"
        )
    );
}

#[test]
fn scripts_that_write_for_each_other_in_a_circle_are_refused() {
    let lab = Lab::new();
    let first = "scripts/a.zeff";
    let second = "scripts/b.zeff";
    // `b` first writes without reading, so that `a` has its file; then it reads what `a`
    // writes and writes the same bytes again.
    lab.run(
        second,
        "let w = import(\"data/wages.csv\")\nw.save(\"output/b.csv\")\n",
    );
    lab.run(
        first,
        "let b = import(\"output/b.csv\")\nb.save(\"output/a.csv\")\n",
    );
    lab.run(
        second,
        "let a = import(\"output/a.csv\")\nlet w = import(\"data/wages.csv\")\nw.save(\"output/b.csv\")\n",
    );
    insta::assert_snapshot!(
        "circle",
        lab.package(Data::Checksums).unwrap_err().join("\n")
    );
}

#[test]
fn a_script_with_no_record_and_a_run_that_failed_are_said() {
    let lab = Lab::joined();
    lab.fs.add_file("/p/scripts/draft.zeff", "print(1)\n");
    lab.run("scripts/broken.zeff", "print(1)\nprint(nothing_here)\n");
    let package = lab.package(Data::Checksums).expect("the package is made");
    insta::assert_snapshot!("notes", package.notes.join("\n"));
    assert_eq!(package.unrecorded, ["scripts/draft.zeff"]);
    let order: Vec<&str> = package.scripts.iter().map(|s| s.script.as_str()).collect();
    assert_eq!(order, ["scripts/broken.zeff", CLEAN, REPORT]);
    assert!(package.names().contains(&"scripts/draft.zeff"));
    insta::assert_snapshot!(
        "first_page_with_notes",
        package.first_page.replace(VERSION, "<version>")
    );
}

#[test]
fn the_scripts_run_in_the_order_the_files_join_them() {
    // The names alone would run `a_report` before `z_clean`.
    let lab = Lab::new();
    lab.run(
        "scripts/z_clean.zeff",
        "let w = import(\"data/wages.csv\")\nw.save(\"output/clean.csv\")\n",
    );
    lab.run("scripts/a_report.zeff", REPORT_TEXT);
    lab.run("scripts/m_alone.zeff", "print(1)\n");
    let package = lab.package(Data::Checksums).expect("the package is made");
    let order: Vec<&str> = package.scripts.iter().map(|s| s.script.as_str()).collect();
    assert_eq!(
        order,
        [
            "scripts/m_alone.zeff",
            "scripts/z_clean.zeff",
            "scripts/a_report.zeff"
        ]
    );
    assert_eq!(
        package.scripts[2].after,
        [(
            "scripts/z_clean.zeff".to_string(),
            "output/clean.csv".to_string()
        )]
    );
}

const WITH_ROOT: &str = "let w = import(\"data/wages.csv\")\nlet m = import(\"lfs:wave1/more.csv\")\nprint(w.n_rows() + m.n_rows())\n";

#[test]
fn the_files_of_a_data_root_are_left_out_unless_copies_are_asked_for() {
    let lab = Lab::with_root();
    lab.run("scripts/main.zeff", WITH_ROOT);
    let (_, bytes) = lab.written(Data::Checksums);
    let entries_of = entries(&bytes);
    let names: Vec<&str> = entries_of.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        [
            "REPLICATION.md",
            ".zeff/data.json",
            ".zeff/runs/2026-11-22T14-03-22/run.json",
            "data/wages.csv",
            "scripts/main.zeff",
            "zeff.toml",
        ]
    );
    insta::assert_snapshot!(
        "first_page_checksums",
        String::from_utf8(entries_of[0].1.clone())
            .unwrap()
            .replace(VERSION, "<version>")
    );
    let (_, bytes) = lab.written(Data::Copy);
    let entries_of = entries(&bytes);
    let copied = entries_of
        .iter()
        .find(|(name, _)| name == ".zeff/roots/lfs/wave1/more.csv")
        .expect("the file of the data root is in the package");
    assert_eq!(copied.1, MORE.as_bytes());
    assert_eq!(entries_of.len(), 7);
    insta::assert_snapshot!(
        "first_page_copy",
        String::from_utf8(entries_of[0].1.clone())
            .unwrap()
            .replace(VERSION, "<version>")
    );
    // A file of the root is read again in full too, and a root that is not at hand stops
    // the export under either choice.
    lab.fs
        .add_file("/roots/lfs/wave1/more.csv", MORE.replace("2.0", "2.1"));
    insta::assert_snapshot!(
        "root_changed",
        lab.package(Data::Checksums).unwrap_err().join("\n")
    );
    lab.fs
        .remove_file(Path::new("/roots/lfs/wave1/more.csv"))
        .unwrap();
    insta::assert_snapshot!(
        "root_gone",
        lab.package(Data::Checksums).unwrap_err().join("\n")
    );
}

#[test]
fn a_file_read_outside_data_is_carried_wherever_it_lies() {
    let lab = Lab::new();
    lab.fs.add_file("/p/other/deep/more.csv", MORE);
    lab.run(
        "scripts/main.zeff",
        "let m = import(\"other/deep/more.csv\")\nprint(m.n_rows())\n",
    );
    let package = lab.package(Data::Checksums).expect("the package is made");
    assert!(package.names().contains(&"other/deep/more.csv"));
    // The data file no run read is not carried.
    assert!(!package.names().contains(&"data/wages.csv"));
}

#[test]
fn the_first_page_gives_each_silenced_warning_with_its_reason() {
    let lab = Lab::new();
    lab.run(
        "scripts/main.zeff",
        "// zeff: allow(W0205) the counts are known to be small\nwarn(\"small counts\", code: W0205)\nwarn(\"another\", code: W0205)\nprint(1)\n",
    );
    let package = lab.package(Data::Checksums).expect("the package is made");
    insta::assert_snapshot!(
        "first_page_silenced",
        package.first_page.replace(VERSION, "<version>")
    );
}

#[test]
fn the_git_commit_is_read_from_the_files_of_the_repository() {
    let root = Path::new("/p");
    let lab = Lab::new();
    assert_eq!(git_commit(&lab.fs, root), None);
    // A branch whose reference is a file.
    lab.fs.add_file("/p/.git/HEAD", "ref: refs/heads/main\n");
    assert_eq!(
        git_commit(&lab.fs, root),
        None,
        "a branch with no commit yet"
    );
    lab.fs
        .add_file("/p/.git/refs/heads/main", format!("{COMMIT}\n"));
    assert_eq!(git_commit(&lab.fs, root).as_deref(), Some(COMMIT));
    // A commit checked out by itself.
    lab.fs
        .add_file("/p/.git/HEAD", format!("{}\n", COMMIT.to_uppercase()));
    assert_eq!(git_commit(&lab.fs, root).as_deref(), Some(COMMIT));
    lab.fs.add_file("/p/.git/HEAD", "not a commit\n");
    assert_eq!(git_commit(&lab.fs, root), None);
    lab.fs.add_file("/p/.git/HEAD", "ref: ../../elsewhere\n");
    assert_eq!(git_commit(&lab.fs, root), None);

    // A repository above the project, its references packed.
    let above = MemoryFileSystem::new();
    above.add_file("/work/.git/HEAD", "ref: refs/heads/paper\n");
    above.add_file(
        "/work/.git/packed-refs",
        format!(
            "# pack-refs with: peeled fully-peeled sorted\n{} refs/heads/main\n{COMMIT} refs/heads/paper\n",
            "0".repeat(40)
        ),
    );
    above.add_file("/work/analysis/p/zeff.toml", "");
    assert_eq!(
        git_commit(&above, Path::new("/work/analysis/p")).as_deref(),
        Some(COMMIT)
    );

    // A work tree beside its repository.
    let tree = MemoryFileSystem::new();
    tree.add_file("/p/.git", "gitdir: ../repo/.git/worktrees/p\n");
    tree.add_file("/repo/.git/worktrees/p/HEAD", "ref: refs/heads/paper\n");
    tree.add_file("/repo/.git/worktrees/p/commondir", "../..\n");
    tree.add_file("/repo/.git/refs/heads/paper", format!("{COMMIT}\n"));
    assert_eq!(git_commit(&tree, Path::new("/p")).as_deref(), Some(COMMIT));

    // The first page names it.
    let lab = Lab::joined();
    lab.fs.add_file("/p/.git/HEAD", format!("{COMMIT}\n"));
    let package = lab.package(Data::Checksums).expect("the package is made");
    assert_eq!(package.git.as_deref(), Some(COMMIT));
    assert!(package.first_page.contains(&format!(
        "## Git\n\nThe project folder was at the Git commit `{COMMIT}` when the package was made. Zeff read the commit's name alone and did not compare the files with it.\n"
    )));
}

#[test]
fn a_file_that_changes_after_the_check_stops_the_writing() {
    let lab = Lab::joined();
    let package = lab.package(Data::Checksums).expect("the package is made");
    let out = Path::new("/p/replication.zip");
    lab.fs.add_file(out, "what was there");
    lab.fs
        .add_file("/p/data/wages.csv", WAGES.replace("10.5", "10.6"));
    assert_eq!(
        write(&lab.fs, &package, out).unwrap_err(),
        "`data/wages.csv` changed while the package was being written. Run the scripts again, then export"
    );
    assert_eq!(lab.fs.read(out).unwrap(), b"what was there");
}

const STAFF: &str = "id,wage,grade\n1,12.5,A\n2,oops,B\n3,20,B\n4,9,A\n";
const PAY: &str = "scripts/pay.zeff";
const PAY_TEXT: &str = "let staff = import(\"lfs:staff.csv\")\nlet paid = staff.add(w = to(wage, Float))\nfor g in [\"A\", \"B\"] {\n    print(paid.where(grade == g).mean(w))\n}\npaid.save(\"output/paid.csv\")\n";
const AFTER: &str = "scripts/tables.zeff";
const AFTER_TEXT: &str = "let paid = import(\"output/paid.csv\")\nprint(paid.mean(w))\n";
const APART: &str = "scripts/wages.zeff";
const APART_TEXT: &str = "let w = import(\"data/wages.csv\")\nprint(w.mean(wage))\n";

/// A project with a data root: one script reads a file of the root, a second reads what the
/// first writes, and a third reads a file of the project alone.
fn on_a_root() -> Lab {
    let lab = Lab::with_root();
    lab.fs.add_file("/roots/lfs/staff.csv", STAFF);
    lab.run(PAY, PAY_TEXT);
    lab.run(AFTER, AFTER_TEXT);
    lab.run(APART, APART_TEXT);
    lab
}

fn said(package: &Package) -> String {
    warnings(package)
        .iter()
        .map(|warning| {
            let mut text = format!("warning[{}]: {}\n", warning.code, warning.message);
            for help in &warning.help {
                text.push_str(&format!("  = help: {help}\n"));
            }
            text
        })
        .collect()
}

/// Open decision #229, point 5: a package that leaves data out names each message, each
/// silenced warning and each loop of a run on that data, since a record keeps their words.
/// A script that reads what such a script writes is on that data too. A script on the
/// project's own files is not, and nothing is named where the data go with the package.
#[test]
fn the_words_of_a_run_on_data_left_out_are_named() {
    let lab = on_a_root();
    let package = lab.package(Data::Checksums).expect("the package is made");
    let scripts: Vec<&str> = package
        .quoted
        .iter()
        .map(|quoted| quoted.script.as_str())
        .collect();
    assert!(
        scripts.contains(&PAY) && scripts.contains(&AFTER),
        "{scripts:?}"
    );
    assert!(!scripts.contains(&APART), "{scripts:?}");
    assert!(package.quoted.iter().any(|quoted| matches!(
        &quoted.what,
        Quote::Message { code, message, .. } if code == "W0203" && message.contains("\"oops\"")
    )));
    assert!(package.quoted.iter().any(|quoted| matches!(
        &quoted.what,
        Quote::Loop { kind, variable: Some(variable), passes: 2 } if kind == "for" && variable == "g"
    )));
    insta::assert_snapshot!("quoted", said(&package));
    // Every warning has the code, and the last says what to do.
    let all = warnings(&package);
    assert_eq!(all.len(), package.quoted.len());
    assert!(all.iter().all(|warning| warning.code == "W0711"));
    assert!(
        all[..all.len() - 1]
            .iter()
            .all(|warning| warning.help.is_empty())
    );
    // The first page of a package that keeps the words is the page it was.
    assert!(!package.first_page.contains("--messages"));
    // With the data in the package nothing is left out, and nothing is named.
    let whole = lab.package(Data::Copy).expect("the package is made");
    assert!(whole.quoted.is_empty());
    assert!(warnings(&whole).is_empty());
    // Nor in a project that reads no data root.
    let plain = Lab::joined().package(Data::Checksums).expect("made");
    assert!(plain.quoted.is_empty());
}

/// `--messages codes` (open decision #427): the records of those scripts go without the words,
/// and without what their loops held. Codes, places and hashes stay. The other records are
/// the project's files, byte for byte, and the project's own records are not touched.
#[test]
fn the_words_are_left_out_of_the_records_on_request() {
    let lab = on_a_root();
    let project = lab.project();
    let package = package(&lab.fs, &project, Data::Checksums, Messages::Codes).expect("made");
    assert!(!package.quoted.is_empty());
    assert!(warnings(&package).is_empty());
    assert!(package.first_page.contains(
        "\nThe records in this package leave out the words of 8 messages and the values of 1 loop at each pass (`--messages codes`), since a message can quote values of the data that are not here. Each message keeps its code and its place, and `zeff verify` compares those.\n"
    ), "{}", package.first_page);
    let out = Path::new("/p/replication.zip");
    write(&lab.fs, &package, out).expect("written");
    let first = lab.fs.read(out).unwrap();
    let inside = entries(&first);
    for kept in &package.scripts {
        let name = format!(".zeff/runs/{}/run.json", kept.run);
        let carried = &inside
            .iter()
            .find(|(entry, _)| *entry == name)
            .unwrap_or_else(|| panic!("{name} is in the package"))
            .1;
        let own = lab.fs.read(&Path::new("/p").join(&name)).unwrap();
        // The project's own record holds the run as it was.
        assert_eq!(
            Record::read(&String::from_utf8(own.clone()).unwrap()),
            Some(kept.record.clone())
        );
        if kept.script == APART {
            assert_eq!(*carried, own, "{name}");
            assert!(!is_without_words(&kept.record));
            continue;
        }
        let text = String::from_utf8(carried.clone()).unwrap();
        assert!(!text.contains("became NA"), "{text}");
        let read = Record::read(&text).expect("a record");
        assert!(is_without_words(&read));
        assert_eq!(read, without_words(&kept.record));
        // Done twice it is the same record.
        assert_eq!(without_words(&read), read);
        // What a rerun is compared on is all there.
        assert_eq!(read.messages.len(), kept.record.messages.len());
        for (bare, full) in read.messages.iter().zip(&kept.record.messages) {
            assert_eq!(
                (&bare.code, &bare.severity, bare.line, bare.statement),
                (&full.code, &full.severity, full.line, full.statement)
            );
            assert_eq!(bare.message, LEFT_OUT);
        }
        for (bare, full) in read.statements.iter().zip(&kept.record.statements) {
            assert_eq!((&bare.result, &bare.printed), (&full.result, &full.printed));
            for (bare, full) in bare.loops.iter().zip(&full.loops) {
                assert_eq!(
                    (bare.passes, bare.kept.len()),
                    (full.passes, full.kept.len())
                );
                assert!(bare.kept.iter().all(|pass| pass.value.is_none()));
                assert!(full.kept.iter().all(|pass| pass.value.is_some()));
            }
        }
    }
    // The same package twice.
    write(&lab.fs, &package, out).expect("written");
    assert_eq!(lab.fs.read(out).unwrap(), first);
    // A message of the check is about the script's text, and keeps its words.
    let mut record = package.scripts[0].record.clone();
    let mut of_the_check = record.messages[0].clone();
    of_the_check.statement = None;
    of_the_check.message = "a name is never read".to_string();
    record.messages.insert(0, of_the_check.clone());
    assert_eq!(without_words(&record).messages[0], of_the_check);
    // Where nothing can quote the data, the option changes nothing.
    let joined = Lab::joined();
    let project = joined.project();
    let full = package_bytes(&joined, &project, Messages::Full);
    assert_eq!(package_bytes(&joined, &project, Messages::Codes), full);
}

fn package_bytes(lab: &Lab, project: &Project, messages: Messages) -> Vec<u8> {
    let package = package(&lab.fs, project, Data::Checksums, messages).expect("made");
    let out = Path::new("/p/replication.zip");
    write(&lab.fs, &package, out).expect("written");
    lab.fs.read(out).unwrap()
}

/// The project file of a project that lists its scripts in their order.
fn listing(scripts: &[&str]) -> String {
    let listed: Vec<String> = scripts.iter().map(|s| format!("\"{s}\"")).collect();
    format!(
        "[project]\nname = \"p\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\nrun = [{}]\n",
        listed.join(", ")
    )
}

/// A project that lists its scripts in their order (open decision #395): the package gives
/// them in that order, on its first page too, where the names alone would give another. A
/// script the project does not list comes after those it lists.
#[test]
fn the_scripts_of_a_package_are_in_the_order_the_project_lists() {
    const WRITES: &str = "scripts/z_clean.zeff";
    const READS: &str = "scripts/m_report.zeff";
    const ALONE: &str = "scripts/a_alone.zeff";
    const EXTRA: &str = "scripts/0_extra.zeff";
    let made = |project_file: &str| {
        let lab = Lab::with(project_file);
        lab.run(ALONE, "print(1)\n");
        lab.run(EXTRA, "print(2)\n");
        lab.run(
            WRITES,
            "let w = import(\"data/wages.csv\")\nw.save(\"output/clean.csv\")\n",
        );
        lab.run(READS, REPORT_TEXT);
        lab
    };
    let order = |package: &Package| -> Vec<String> {
        package.scripts.iter().map(|s| s.script.clone()).collect()
    };
    let lab = made(&listing(&[WRITES, READS, ALONE]));
    let package = lab.package(Data::Checksums).expect("the package is made");
    assert_eq!(order(&package), [WRITES, READS, ALONE, EXTRA]);
    // The first page gives the commands in the same order.
    let page = &package.first_page;
    let at = |script: &str| {
        page.find(&format!("    zeff run {script}\n"))
            .unwrap_or_else(|| panic!("the page does not name {script}: {page}"))
    };
    assert!(
        at(WRITES) < at(READS) && at(READS) < at(ALONE) && at(ALONE) < at(EXTRA),
        "{page}"
    );
    // The records of the package hold the order.
    assert!(
        package
            .scripts
            .iter()
            .all(|s| s.record.order == [WRITES, READS, ALONE])
    );
    // The same scripts with no list: by name among those free to run.
    let lab = made(&listing(&[WRITES]).replace("run = ", "# run = "));
    let package = lab.package(Data::Checksums).expect("the package is made");
    assert_eq!(order(&package), [EXTRA, ALONE, WRITES, READS]);
    assert!(package.scripts.iter().all(|s| s.record.order.is_empty()));
}

/// A list that puts a script before the script that writes for it cannot be run from
/// nothing by `zeff run`, and no package is made of it. A script that is not listed may
/// write for one that is.
#[test]
fn an_order_that_reads_a_file_before_it_is_written_is_refused() {
    const WRITES: &str = "scripts/clean.zeff";
    const READS: &str = "scripts/report.zeff";
    let made = |scripts: &[&str]| {
        let lab = Lab::with(&listing(scripts));
        lab.run(WRITES, CLEAN_TEXT);
        lab.run(READS, REPORT_TEXT);
        lab
    };
    let refused = made(&[READS, "scripts/other.zeff", WRITES])
        .package(Data::Checksums)
        .unwrap_err();
    assert_eq!(
        refused,
        [
            "`run` in `zeff.toml` lists `scripts/report.zeff` before `scripts/clean.zeff`, and `scripts/report.zeff` read `output/clean.csv`, which `scripts/clean.zeff` wrote. In that order a run from nothing does not find the file. List `scripts/clean.zeff` first, run the scripts with `zeff run`, then export"
        ]
    );
    // In the order that runs, and with the writer or the reader alone listed, it is made.
    for scripts in [&[WRITES, READS][..], &[READS], &[WRITES]] {
        let package = made(scripts)
            .package(Data::Checksums)
            .expect("the package is made");
        let order: Vec<&str> = package.scripts.iter().map(|s| s.script.as_str()).collect();
        assert_eq!(order, [WRITES, READS], "{scripts:?}");
    }
}
