//! What `output/` holds against what the scripts' latest runs wrote: stale outputs (W0709),
//! scripts joined through files (W0710) and `zeff run --clean-output` (open decision #231,
//! L9 and L10; release 0.11.0, step 32b).

use std::path::Path;
use zeff_engine::VERSION;
use zeff_engine::fs::{FileSystem, MemoryFileSystem};
use zeff_engine::outputs::{Stale, clean, current, files, stale, warnings};
use zeff_engine::project::Project;
use zeff_engine::run::{RunOptions, run_script_with};
use zeff_engine::run_record::{Build, Record, keep};
use zeff_engine::runs::{RunRecord, keep_provisional};
use zeff_engine::runs_read::all;

/// 22 November 2026, 14:03:22, as the clock gives it: microseconds since 1970.
const A_SUNDAY: i64 = 1_795_356_202_000_000;
const MINUTE: i64 = 60_000_000;
const WAGES: &str = "id,wage,educ\n1,10.5,12\n2,12.0,14\n3,,16\n4,20.0,18\n5,15.5,16\n6,9.0,10\n";
const CLEAN: &str = "scripts/clean.zeff";
const REPORT: &str = "scripts/report.zeff";

struct Lab {
    fs: MemoryFileSystem,
}

impl Lab {
    fn new() -> Lab {
        let fs = MemoryFileSystem::new();
        fs.add_file(
            "/p/zeff.toml",
            format!("[project]\nname = \"p\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\n"),
        );
        fs.add_file("/p/data/wages.csv", WAGES);
        fs.set_clock(A_SUNDAY);
        Lab { fs }
    }

    fn project(&self) -> Project {
        Project::open(&self.fs, Path::new("/p")).expect("the project opens")
    }

    /// Write `text` as `script` and run it under `options`, keeping its record and the data
    /// manifest as `zeff run` does; the clock then goes on a minute.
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

    fn run(&self, script: &str, text: &str) {
        self.run_under(script, text, &RunOptions::default());
    }

    fn current(&self) -> Vec<String> {
        current(&self.fs, Path::new("/p"), &all(&self.fs, Path::new("/p")))
    }

    fn stale(&self) -> Vec<String> {
        stale(&self.fs, Path::new("/p"))
            .into_iter()
            .map(|file| file.path)
            .collect()
    }

    /// Each warning of `zeff check` on the outputs: its code, message and help.
    fn warnings(&self) -> Vec<String> {
        warnings(&self.fs, &self.project())
            .iter()
            .map(|warning| {
                format!(
                    "{}: {} | {}",
                    warning.code,
                    warning.message,
                    warning.help.join(" | ")
                )
            })
            .collect()
    }
}

fn saving(names: &[&str]) -> String {
    let mut text = "let w = import(\"data/wages.csv\")\n".to_string();
    for name in names {
        text.push_str(&format!("w.save(\"output/{name}\")\n"));
    }
    text
}

#[test]
fn the_files_of_output_are_listed_below_it_without_those_named_with_a_dot() {
    let lab = Lab::new();
    assert_eq!(files(&lab.fs, Path::new("/p")), Vec::<String>::new());
    lab.fs.add_file("/p/output/b.csv", "b");
    lab.fs.add_file("/p/output/tables/a.csv", "a");
    lab.fs.add_file("/p/output/.gitkeep", "");
    lab.fs.add_file("/p/output/.hidden/c.csv", "c");
    lab.fs.add_file("/p/data/d.csv", "d");
    assert_eq!(
        files(&lab.fs, Path::new("/p")),
        ["output/b.csv", "output/tables/a.csv"]
    );
}

#[test]
fn the_latest_whole_run_of_each_script_and_the_partial_runs_after_it_are_current() {
    let lab = Lab::new();
    lab.run(CLEAN, &saving(&["a.csv", "b.csv"]));
    assert_eq!(lab.current(), ["output/a.csv", "output/b.csv"]);
    // A later whole run of the script replaces what it wrote before.
    lab.run(CLEAN, &saving(&["b.csv", "c.csv"]));
    assert_eq!(lab.current(), ["output/b.csv", "output/c.csv"]);
    assert_eq!(lab.stale(), ["output/a.csv"]);
    // A partial run after it adds what it wrote, and replaces nothing.
    lab.run_under(
        CLEAN,
        &saving(&["b.csv", "c.csv", "d.csv"]),
        &RunOptions {
            statements: Some(vec![4]),
            ..RunOptions::default()
        },
    );
    assert_eq!(
        lab.current(),
        ["output/b.csv", "output/c.csv", "output/d.csv"]
    );
    // Another script's runs count beside it.
    lab.run(REPORT, &saving(&["e.csv"]));
    assert_eq!(
        lab.current(),
        [
            "output/b.csv",
            "output/c.csv",
            "output/d.csv",
            "output/e.csv"
        ]
    );
    // A script no longer in the project makes nothing.
    lab.fs
        .remove_file(Path::new("/p/scripts/report.zeff"))
        .expect("removed");
    assert_eq!(
        lab.current(),
        ["output/b.csv", "output/c.csv", "output/d.csv"]
    );
    assert_eq!(lab.stale(), ["output/a.csv", "output/e.csv"]);
}

#[test]
fn a_run_that_stopped_is_the_latest_run_all_the_same() {
    let lab = Lab::new();
    lab.run(CLEAN, &saving(&["a.csv", "b.csv"]));
    lab.run(
        CLEAN,
        "let w = import(\"data/wages.csv\")\nw.save(\"output/a.csv\")\nerror(\"no further\")\nw.save(\"output/b.csv\")\n",
    );
    assert_eq!(lab.current(), ["output/a.csv"]);
    assert_eq!(lab.stale(), ["output/b.csv"]);
}

#[test]
fn an_early_record_counts_as_a_whole_run() {
    let lab = Lab::new();
    lab.fs.add_file("/p/scripts/clean.zeff", "print(1)\n");
    lab.fs.add_file("/p/output/old.csv", "old");
    keep_provisional(
        &lab.fs,
        Path::new("/p"),
        &RunRecord {
            engine: "0.10.0".to_string(),
            build: "official".to_string(),
            on: Some("2026-11-20".to_string()),
            at: Some("10:00:00".to_string()),
            script: CLEAN.to_string(),
            exit_code: 0,
            calls: Vec::new(),
            read: Vec::new(),
            wrote: vec!["output/old.csv".to_string()],
        },
    )
    .expect("the early record is kept");
    assert_eq!(lab.current(), ["output/old.csv"]);
    assert_eq!(lab.stale(), Vec::<String>::new());
    lab.run(CLEAN, "print(1)\n");
    assert_eq!(
        stale(&lab.fs, Path::new("/p")),
        [Stale {
            path: "output/old.csv".to_string(),
            written_by: Some(("20261120-100000".to_string(), CLEAN.to_string())),
        }]
    );
}

#[test]
fn check_names_each_stale_file_with_the_run_that_last_wrote_it() {
    let lab = Lab::new();
    lab.run(CLEAN, &saving(&["a.csv", "b.csv"]));
    lab.run(REPORT, &saving(&["r.csv"]));
    lab.run(CLEAN, &saving(&["b.csv"]));
    lab.fs
        .remove_file(Path::new("/p/scripts/report.zeff"))
        .expect("removed");
    lab.fs.add_file("/p/output/hand.txt", "by hand");
    assert_eq!(
        lab.warnings(),
        [
            "W0709: `output/a.csv` was not written by the latest run of any script: `scripts/clean.zeff` wrote it in the run 2026-11-22T14-03-22, and its latest run did not | the file may be out of date. `zeff run --clean-output` removes such files before it runs. Delete it if it is no longer needed, or run the script that makes it",
            "W0709: `output/hand.txt` was not written by the latest run of any script: no recorded run wrote it | the file may be out of date. `zeff run --clean-output` removes such files before it runs. Delete it if it is no longer needed, or run the script that makes it",
            "W0709: `output/r.csv` was not written by the latest run of any script: `scripts/report.zeff` wrote it in the run 2026-11-22T14-04-22, and is no longer in the project | the file may be out of date. `zeff run --clean-output` removes such files before it runs. Delete it if it is no longer needed, or run the script that makes it",
        ]
    );
}

#[test]
fn check_names_a_script_that_reads_what_another_writes() {
    let lab = Lab::new();
    lab.run(CLEAN, &saving(&["clean.csv"]));
    let reading = "let c = import(\"output/clean.csv\")\nprint(c.n_rows())\n";
    lab.run(REPORT, reading);
    lab.run("scripts/plot.zeff", reading);
    // A script that reads what it wrote itself is joined to nothing.
    lab.run(
        "scripts/alone.zeff",
        "let w = import(\"data/wages.csv\")\nw.save(\"output/own.csv\")\nlet o = import(\"output/own.csv\")\nprint(o.n_rows())\n",
    );
    assert_eq!(
        lab.warnings(),
        [
            "W0710: `scripts/plot.zeff` reads `output/clean.csv`, which `scripts/clean.zeff` writes | the two scripts are joined through the file: run `scripts/clean.zeff` before `scripts/plot.zeff`, so that `scripts/plot.zeff` reads what `scripts/clean.zeff` makes now",
            "W0710: `scripts/report.zeff` reads `output/clean.csv`, which `scripts/clean.zeff` writes | the two scripts are joined through the file: run `scripts/clean.zeff` before `scripts/report.zeff`, so that `scripts/report.zeff` reads what `scripts/clean.zeff` makes now",
        ]
    );
}

#[test]
fn clean_removes_the_stale_files_and_says_which() {
    let lab = Lab::new();
    lab.run(CLEAN, &saving(&["a.csv", "b.csv"]));
    lab.run(CLEAN, &saving(&["b.csv"]));
    lab.fs.add_file("/p/output/tables/hand.txt", "by hand");
    lab.fs.add_file("/p/output/.gitkeep", "");
    assert_eq!(
        clean(&lab.fs, Path::new("/p")),
        ["output/a.csv", "output/tables/hand.txt"]
    );
    assert!(!lab.fs.is_file(Path::new("/p/output/a.csv")));
    assert!(!lab.fs.is_file(Path::new("/p/output/tables/hand.txt")));
    assert!(lab.fs.is_file(Path::new("/p/output/b.csv")));
    assert!(lab.fs.is_file(Path::new("/p/output/.gitkeep")));
    assert_eq!(clean(&lab.fs, Path::new("/p")), Vec::<String>::new());
    assert_eq!(lab.warnings(), Vec::<String>::new());
}
