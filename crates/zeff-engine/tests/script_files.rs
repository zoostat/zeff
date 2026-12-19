//! Where a script writes and reads (Engine and Project Specification, section 2, "Writes" and
//! "Paths from the root"; open decision #231, L1 to L3 and L15; release 0.11.0, step 11).
//!
//! Each loophole the decision marks as seen is tried here as it was tried then, and a few more
//! ways round the rules beside them: capitals, a path that climbs back out of `output/`, a link
//! inside the project. A script writes into `output/` and the folders `zeff.toml` declares
//! writable, never into `scripts/`, `functions/`, `.zeff/` or `.zemp/` and never beside
//! `zeff.toml`. A file a run has read is not overwritten. Nothing of `.zeff/` or `.zemp/` is
//! read, and a file read from where scripts write is warned about unless this run wrote it.

use std::path::Path;
use zeff_engine::VERSION;
use zeff_engine::fs::{FileSystem, MemoryFileSystem};
use zeff_engine::paths::PathProblem;
use zeff_engine::project::Project;
use zeff_engine::run::{Outcome, run_script};
use zeff_engine::runs::{RunRecord, earlier, keep_provisional, kept_texts};

const WAGES: &str = "id,wage\n1,23.4\n2,19.0\n";

/// 22 November 2026, 14:03:22, as the clock gives it: microseconds since 1970.
const A_SUNDAY: i64 = 1_795_356_202_000_000;

fn manifest(more: &str) -> String {
    format!("[project]\nname = \"p\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\n{more}")
}

/// A project in memory with `data/wages.csv`; `more` is added to `[project]`.
fn a_project(more: &str) -> (MemoryFileSystem, Project) {
    let fs = MemoryFileSystem::new();
    fs.add_file("/p/zeff.toml", manifest(more));
    fs.add_file("/p/zeff.lock", "# the lock\n");
    fs.add_file("/p/data/wages.csv", WAGES);
    fs.add_file("/p/scripts/main.zeff", "1\n");
    fs.add_file("/p/functions/helpers.zeff", "");
    fs.add_file("/p/.zeff/runs/fake.csv", "a\n1\n");
    fs.add_file("/p/.zemp/views.json", "{}\n");
    let project = Project::open(&fs, Path::new("/p")).expect("the project opens");
    (fs, project)
}

/// What a run says, without the note of each import and each save.
fn said(outcome: &Outcome) -> String {
    outcome
        .output
        .stderr
        .lines()
        .filter(|l| !l.contains(" read as CSV: ") && !l.starts_with("note: saved "))
        .map(|l| format!("{l}\n"))
        .collect()
}

/// Run `text` as the script `script` and keep its record as `zeff run` does, with what the
/// run read and wrote, the clock moved on by a minute for the next run.
fn run_kept(fs: &MemoryFileSystem, project: &Project, script: &str, text: &str) -> Outcome {
    let outcome = run_script(fs, project, script, text);
    let registry = zeff_engine::registry::registry().expect("the registry builds");
    let mut record = RunRecord::of(
        fs,
        project,
        script,
        text,
        outcome.exit_code,
        "source",
        registry,
    );
    record.read = outcome.output.files_read.clone();
    record.wrote = outcome.output.files_written.clone();
    keep_provisional(fs, &project.root, &record).expect("the record is kept");
    if let Some(now) = fs.now() {
        fs.set_clock(now + 60_000_000);
    }
    outcome
}

const READ: &str = "let w = import(\"data/wages.csv\")\n";

// ----- writes -----

/// L1 and L2 as they were seen on the engine of 0.9.0, and the ways round the remedy: every
/// one is refused, the file that was there is as it was, and nothing new is written.
#[test]
fn a_script_writes_only_where_scripts_write() {
    let cases: &[(&str, &str)] = &[
        // L1, as seen: the input read and then replaced.
        ("the_input_replaced", "w.save(\"data/wages.csv\")\n"),
        ("a_new_file_in_data", "w.save(\"data/clean.csv\")\n"),
        // L2, as seen.
        ("into_scripts", "w.save(\"scripts/evil.csv\")\n"),
        ("into_the_runs", "w.save(\".zeff/runs/fake.csv\")\n"),
        ("into_functions", "w.save(\"functions/helpers.csv\")\n"),
        ("into_zemp", "w.save(\".zemp/views.csv\")\n"),
        ("into_the_cache", "w.save(\".zeff/cache/result.csv\")\n"),
        ("capitals", "w.save(\"Scripts/evil.csv\")\n"),
        (
            "capitals_of_the_engine",
            "w.save(\".ZEFF/runs/fake.csv\")\n",
        ),
        (
            "out_of_output_and_back",
            "w.save(\"output/../scripts/evil.csv\")\n",
        ),
        ("beside_the_project_file", "w.save(\"./wages.csv\")\n"),
        ("a_folder_not_declared", "w.save(\"results/wages.csv\")\n"),
        ("an_export", "w.describe().export(\"scripts/table.tex\")\n"),
        (
            "an_export_into_data",
            "w.describe().export(\"data/table.tex\")\n",
        ),
    ];
    let mut text = String::new();
    for (name, script) in cases {
        let (fs, project) = a_project("");
        fs.add_dir("/p/results");
        fs.add_dir("/p/.zeff/cache");
        let outcome = run_script(
            &fs,
            &project,
            "scripts/main.zeff",
            &format!("{READ}{script}"),
        );
        let stderr = said(&outcome);
        assert_eq!(outcome.exit_code, 1, "{name}: {stderr}");
        assert!(stderr.contains("error[Z0707]"), "{name}: {stderr}");
        assert!(outcome.output.files_written.is_empty(), "{name}");
        // Nothing was changed and nothing was added.
        for (file, held) in [
            ("/p/data/wages.csv", WAGES),
            ("/p/scripts/main.zeff", "1\n"),
            ("/p/zeff.lock", "# the lock\n"),
            ("/p/.zeff/runs/fake.csv", "a\n1\n"),
        ] {
            assert_eq!(
                fs.read_to_string(Path::new(file)).unwrap(),
                held,
                "{name}: {file}"
            );
        }
        assert_eq!(
            fs.read_to_string(Path::new("/p/zeff.toml")).unwrap(),
            manifest("")
        );
        for added in [
            "/p/data/clean.csv",
            "/p/scripts/evil.csv",
            "/p/Scripts/evil.csv",
            "/p/functions/helpers.csv",
            "/p/.zemp/views.csv",
            "/p/.zeff/cache/result.csv",
            "/p/.ZEFF/runs/fake.csv",
            "/p/wages.csv",
            "/p/results/wages.csv",
            "/p/scripts/table.tex",
            "/p/data/table.tex",
        ] {
            assert!(!fs.is_file(Path::new(added)), "{name}: {added} was written");
        }
        text.push_str(&format!("--- {name} ---\n{script}\n{stderr}\n"));
    }
    insta::assert_snapshot!("every_write_refused", text);
}

/// `output/` and a folder declared writable take a file; a folder under one of the kept four
/// cannot be declared, so the declaration is no way round the rule.
#[test]
fn output_and_the_folders_declared_writable_take_a_file() {
    let (fs, project) = a_project("writable = [\"data/derived\", \"paper/tables/\"]\n");
    fs.add_dir("/p/data/derived");
    fs.add_dir("/p/paper/tables");
    let script = format!(
        "{READ}w.save(\"wages.csv\")\nw.save(\"output/again.csv\")\nw.save(\"data/derived/clean.csv\")\n\
         w.describe().export(\"paper/tables/wages.tex\")\n"
    );
    let outcome = run_script(&fs, &project, "scripts/main.zeff", &script);
    assert_eq!(outcome.exit_code, 0, "{}", said(&outcome));
    assert_eq!(said(&outcome), "");
    for file in [
        "/p/output/wages.csv",
        "/p/output/again.csv",
        "/p/data/derived/clean.csv",
        "/p/paper/tables/wages.tex",
    ] {
        assert!(fs.is_file(Path::new(file)), "{file}");
    }
    assert_eq!(outcome.output.files_read, ["data/wages.csv"]);
    assert_eq!(
        outcome.output.files_written,
        [
            "output/wages.csv",
            "output/again.csv",
            "data/derived/clean.csv",
            "paper/tables/wages.tex"
        ]
    );
    // The folder declared is writable, and no more of `data/` than that.
    let outcome = run_script(
        &fs,
        &project,
        "scripts/main.zeff",
        &format!("{READ}w.save(\"data/clean.csv\")\n"),
    );
    assert_eq!(outcome.exit_code, 1);
    assert!(
        said(&outcome).contains("`data/` is not a folder that scripts write into"),
        "{}",
        said(&outcome)
    );
    // A folder declared writable is not made for the script: only `output/` is.
    let (fs, project) = a_project("writable = [\"derived\"]\n");
    let outcome = run_script(
        &fs,
        &project,
        "scripts/main.zeff",
        &format!("{READ}w.save(\"derived/clean.csv\")\n"),
    );
    assert_eq!(outcome.exit_code, 1);
    assert!(
        said(&outcome).contains("the folder `derived/` does not exist"),
        "{}",
        said(&outcome)
    );
}

/// What `writable` may hold, each refusal with its words.
#[test]
fn the_declaration_of_writable_folders() {
    let cases: &[(&str, &str)] = &[
        ("not_a_list", "writable = \"data\"\n"),
        ("not_text", "writable = [3]\n"),
        ("scripts", "writable = [\"scripts\"]\n"),
        ("under_functions", "writable = [\"Functions/made\"]\n"),
        ("the_engines_folder", "writable = [\".zeff/cache\"]\n"),
        ("zemps_folder", "writable = [\".zemp\"]\n"),
        ("the_project_folder", "writable = [\".\"]\n"),
        ("outside", "writable = [\"/tmp/out\"]\n"),
        ("a_data_root", "writable = [\"lfs:out\"]\n"),
        ("climbing", "writable = [\"data/../scripts\"]\n"),
        ("a_backslash", "writable = [\"data\\\\derived\"]\n"),
        ("empty", "writable = [\"\"]\n"),
        (
            "several_at_once",
            "writable = [\"data\", \"scripts\", \"..\"]\n",
        ),
    ];
    let mut text = String::new();
    for (name, more) in cases {
        let fs = MemoryFileSystem::new();
        let written = manifest(more);
        fs.add_file("/p/zeff.toml", &written);
        let Err(zeff_engine::project::OpenError::Invalid { diagnostics, .. }) =
            Project::open(&fs, Path::new("/p"))
        else {
            panic!("{name}: the project opened");
        };
        let mut sources = zeff_diagnostics::Sources::new();
        sources.add(zeff_diagnostics::Source::new("zeff.toml", &written));
        let shown: String = diagnostics.iter().map(|d| d.render(&sources)).collect();
        assert!(shown.contains("error[Z0713]"), "{name}: {shown}");
        text.push_str(&format!("--- {name} ---\n{more}\n{shown}\n"));
    }
    insta::assert_snapshot!("every_writable_refused", text);
    // What is sound is kept as written, once, without a `/` at its end.
    let (_, project) = a_project("writable = [\"data/derived/\", \"paper\", \"data/derived\"]\n");
    assert_eq!(project.manifest.writable, ["data/derived", "paper"]);
    let (_, project) = a_project("");
    assert!(project.manifest.writable.is_empty());
}

// ----- a file a run has read -----

/// L1 where `data/` is declared writable: the input a run has read is still not replaced, by
/// the run that read it or by a later one, and the error names the run.
#[test]
fn a_file_a_run_has_read_is_never_overwritten() {
    let (fs, project) = a_project("writable = [\"data\"]\n");
    fs.set_clock(A_SUNDAY);
    let mut text = String::new();
    // By the run that read it.
    let script = format!("{READ}w.where(wage > 20).save(\"data/wages.csv\")\n");
    let outcome = run_kept(&fs, &project, "scripts/main.zeff", &script);
    assert_eq!(outcome.exit_code, 1);
    text.push_str(&format!(
        "--- by_the_run_that_read_it ---\n{}\n",
        said(&outcome)
    ));
    // By a later run, of another script: the record of the first names it.
    let script = "frame(id = [9], wage = [0.0]).save(\"data/wages.csv\")\n";
    let outcome = run_kept(&fs, &project, "scripts/other.zeff", script);
    assert_eq!(outcome.exit_code, 1);
    assert!(
        said(&outcome).contains(
            "cannot overwrite `data/wages.csv`: the run of `scripts/main.zeff` on 2026-11-22 at 14:03:22 read it"
        ),
        "{}",
        said(&outcome)
    );
    text.push_str(&format!("--- by_a_later_run ---\n{}\n", said(&outcome)));
    assert_eq!(
        fs.read_to_string(Path::new("/p/data/wages.csv")).unwrap(),
        WAGES
    );
    // Another name for the same file changes nothing: `./data/x/../wages.csv` is that file.
    let outcome = run_script(
        &fs,
        &project,
        "scripts/main.zeff",
        &format!("{READ}w.save(\"./data/x/../wages.csv\")\n"),
    );
    assert_eq!(outcome.exit_code, 1);
    assert!(
        said(&outcome).contains("error[Z0718]"),
        "{}",
        said(&outcome)
    );
    // A file no run has read is written, and written again.
    let script = "frame(a = [1]).save(\"data/new.csv\")\nframe(a = [2]).save(\"data/new.csv\")\n";
    let outcome = run_kept(&fs, &project, "scripts/other.zeff", script);
    assert_eq!(outcome.exit_code, 0, "{}", said(&outcome));
    assert_eq!(
        fs.read_to_string(Path::new("/p/data/new.csv")).unwrap(),
        "a\n2\n"
    );
    insta::assert_snapshot!("a_file_that_was_read", text);
}

/// A file a script makes is not an input: the script that wrote it writes it again, though
/// another script has read it in between (the decision's L10 keeps scripts joined through
/// files), and a run may read back what it wrote and write it once more.
#[test]
fn a_file_a_script_makes_is_written_again() {
    let (fs, project) = a_project("writable = [\"data/derived\"]\n");
    fs.add_dir("/p/data/derived");
    fs.set_clock(A_SUNDAY);
    let make = format!("{READ}w.save(\"data/derived/clean.csv\")\nw.save(\"output/clean.csv\")\n");
    let read = "let c = import(\"data/derived/clean.csv\")\nlet o = import(\"output/clean.csv\")\n";
    assert_eq!(
        run_kept(&fs, &project, "scripts/make.zeff", &make).exit_code,
        0
    );
    assert_eq!(
        run_kept(&fs, &project, "scripts/main.zeff", read).exit_code,
        0
    );
    let outcome = run_kept(&fs, &project, "scripts/make.zeff", &make);
    assert_eq!(outcome.exit_code, 0, "{}", said(&outcome));
    // Within one run: written, read back, written again.
    let script = "frame(a = [1]).save(\"output/a.csv\")\nlet t = import(\"output/a.csv\")\nt.add(b = a + 1).save(\"output/a.csv\")\n";
    let outcome = run_script(&fs, &project, "scripts/main.zeff", script);
    assert_eq!(outcome.exit_code, 0, "{}", said(&outcome));
    assert_eq!(said(&outcome), "");
    assert_eq!(
        fs.read_to_string(Path::new("/p/output/a.csv")).unwrap(),
        "a,b\n1,2\n"
    );
    // Read first and then written: the run found the file, and does not replace it.
    let script = "let a = import(\"output/a.csv\")\na.save(\"output/a.csv\")\n";
    let outcome = run_script(&fs, &project, "scripts/main.zeff", script);
    assert_eq!(outcome.exit_code, 1);
    assert!(
        said(&outcome).contains("cannot overwrite `output/a.csv`: this run read it"),
        "{}",
        said(&outcome)
    );
}

// ----- reads -----

/// L3 as it was seen, and the ways round the remedy: nothing of `.zeff/` or `.zemp/` is read,
/// by a run or by the check before it.
#[test]
fn the_engines_folders_are_not_read() {
    let cases: &[(&str, &str)] = &[
        // L3, as seen.
        ("a_file_of_the_runs", "import(\".zeff/runs/fake.csv\")\n"),
        ("a_file_of_zemp", "import(\".zemp/views.json\")\n"),
        ("with_a_dot", "import(\"./.zeff/runs/fake.csv\")\n"),
        (
            "out_of_data_and_back",
            "import(\"data/../.zeff/runs/fake.csv\")\n",
        ),
        ("capitals", "import(\".ZEFF/runs/fake.csv\")\n"),
        (
            "a_file_that_is_not_there",
            "import(\".zeff/cache/none.csv\")\n",
        ),
    ];
    let mut text = String::new();
    for (name, script) in cases {
        let (fs, project) = a_project("");
        let outcome = run_script(&fs, &project, "scripts/main.zeff", script);
        let stderr = said(&outcome);
        assert_eq!(outcome.exit_code, 1, "{name}: {stderr}");
        assert!(stderr.contains("error[Z0719]"), "{name}: {stderr}");
        assert!(outcome.output.files_read.is_empty(), "{name}");
        // The check says so before any run.
        let registry = zeff_engine::registry::registry().expect("the registry builds");
        let checked = zeff_engine::run::check_in_project(
            &fs,
            &project,
            "scripts/main.zeff",
            script,
            registry,
        );
        assert!(
            checked
                .checked
                .diagnostics
                .iter()
                .any(|d| d.code == "Z0719"),
            "{name}: the check passed it"
        );
        text.push_str(&format!("--- {name} ---\n{script}\n{stderr}\n"));
    }
    insta::assert_snapshot!("every_read_refused", text);
    // The project's other files are read as before: a script, the project file.
    let (fs, project) = a_project("");
    fs.add_file("/p/scripts/table.csv", "a\n1\n");
    let outcome = run_script(
        &fs,
        &project,
        "scripts/main.zeff",
        "import(\"scripts/table.csv\")\n",
    );
    assert_eq!(outcome.exit_code, 0, "{}", said(&outcome));
}

/// A file of `output/` read by a run that did not write it (question 7 (b)): a warning that
/// names the run that wrote it, once for each file, and the run goes on.
#[test]
fn a_file_of_an_earlier_run_is_read_with_a_warning() {
    let (fs, project) = a_project("writable = [\"data/derived\"]\n");
    fs.add_dir("/p/data/derived");
    fs.set_clock(A_SUNDAY);
    let make = format!("{READ}w.save(\"output/clean.csv\")\nw.save(\"data/derived/clean.csv\")\n");
    assert_eq!(
        run_kept(&fs, &project, "scripts/make.zeff", &make).exit_code,
        0
    );
    let mut text = String::new();
    // Read twice: warned about once.
    let script = "let a = import(\"output/clean.csv\")\nlet b = import(\"output/clean.csv\")\nlet c = import(\"data/derived/clean.csv\")\na.n_rows()\n";
    let outcome = run_kept(&fs, &project, "scripts/main.zeff", script);
    assert_eq!(outcome.exit_code, 0, "{}", said(&outcome));
    assert_eq!(outcome.output.stdout, "2\n");
    assert_eq!(said(&outcome).matches("warning[W0704]").count(), 2);
    assert!(
        said(&outcome).contains(
            "`output/clean.csv` was written by an earlier run, the run of `scripts/make.zeff` on 2026-11-22 at 14:03:22"
        ),
        "{}",
        said(&outcome)
    );
    text.push_str(&format!(
        "--- written_by_a_recorded_run ---\n{}\n",
        said(&outcome)
    ));
    // A file put into `output/` by hand: no run can be named, and the warning says so.
    fs.add_file("/p/output/given.csv", "a\n1\n");
    fs.add_file("/p/data/derived/given.csv", "a\n1\n");
    let script =
        "let g = import(\"output/given.csv\")\nlet d = import(\"data/derived/given.csv\")\n";
    let outcome = run_kept(&fs, &project, "scripts/main.zeff", script);
    assert_eq!(outcome.exit_code, 0);
    // In a folder declared writable a file no run wrote may be data that was given: no word.
    assert_eq!(said(&outcome).matches("warning[W0704]").count(), 1);
    text.push_str(&format!(
        "--- written_by_no_recorded_run ---\n{}\n",
        said(&outcome)
    ));
    // The data of the project is read without a word, whatever the records say.
    let outcome = run_kept(&fs, &project, "scripts/main.zeff", READ);
    assert_eq!(said(&outcome), "");
    insta::assert_snapshot!("a_file_of_an_earlier_run", text);
}

// ----- the record -----

/// The record keeps what the run read and wrote, and a record of before this step, which has
/// neither list, is read as before and refuses nothing.
#[test]
fn the_record_keeps_what_a_run_read_and_wrote() {
    let (fs, project) = a_project("");
    fs.set_clock(A_SUNDAY);
    let script = format!("{READ}w.save(\"wages.csv\")\n");
    let outcome = run_kept(&fs, &project, "scripts/main.zeff", &script);
    assert_eq!(outcome.exit_code, 0);
    let texts = kept_texts(&fs, &project.root);
    assert_eq!(texts.len(), 1);
    // Each record's text comes with its run's name.
    let (name, text) = &texts[0];
    assert_eq!(name, "20261122-140322");
    assert!(
        text.contains("read = [\"data/wages.csv\"]\nwrote = [\"output/wages.csv\"]\n"),
        "{text}"
    );
    let record = RunRecord::read(text).expect("the record reads back");
    assert_eq!(record.read, ["data/wages.csv"]);
    assert_eq!(record.wrote, ["output/wages.csv"]);
    assert_eq!(RunRecord::read(&record.text()), Some(record.clone()));
    let run = "the run of `scripts/main.zeff` on 2026-11-22 at 14:03:22";
    assert_eq!(
        earlier(&texts, "data/wages.csv").read_by.as_deref(),
        Some(run)
    );
    assert_eq!(earlier(&texts, "data/wages.csv").wrote_by, None);
    assert_eq!(earlier(&texts, "data/wages.csv").wrote, None);
    assert_eq!(
        earlier(&texts, "output/wages.csv").wrote_by.as_deref(),
        Some(run)
    );
    // The run that wrote a file is also given by its name and its script (L10).
    assert_eq!(
        earlier(&texts, "output/wages.csv").wrote,
        Some((name.clone(), "scripts/main.zeff".to_string()))
    );
    // A name that is part of another is not that file.
    assert_eq!(earlier(&texts, "wages.csv"), Default::default());
    assert_eq!(earlier(&texts, "data/wages.cs"), Default::default());
    // A record without the lists.
    let old = RunRecord {
        read: Vec::new(),
        wrote: Vec::new(),
        ..record
    };
    assert!(!old.text().contains("read = ") && !old.text().contains("wrote = "));
    assert_eq!(RunRecord::read(&old.text()), Some(old.clone()));
    assert_eq!(old.described(), run);
    let undated = RunRecord {
        on: None,
        at: None,
        ..old
    };
    assert_eq!(undated.described(), "an undated run of `scripts/main.zeff`");
}

// ----- the rules, asked directly -----

#[test]
fn the_rules_asked_directly() {
    let (fs, project) = a_project("writable = [\"data/derived\"]\n");
    let not_for_scripts = |written: &str| {
        matches!(
            project.resolve_script_write(&fs, written),
            Err(PathProblem::NotForScripts { .. })
        )
    };
    for refused in [
        "data/x.csv",
        "data/derived",
        "data/derivedx/x.csv",
        "scripts/x.csv",
        "SCRIPTS/x.csv",
        "functions/a/b.csv",
        ".zeff/x",
        ".zemp/x",
        "zeff.toml",
        "./zeff.lock",
        "output/../zeff.toml",
        "output",
        "outputs/x.csv",
        "output/../x.csv",
    ] {
        assert!(not_for_scripts(refused), "{refused}");
    }
    for (taken, name) in [
        ("output/x.csv", "output/x.csv"),
        ("./output//a/../x.csv", "output/x.csv"),
        ("data/derived/x.csv", "data/derived/x.csv"),
        ("output/scripts/x.csv", "output/scripts/x.csv"),
        ("output/.zeff/x.csv", "output/.zeff/x.csv"),
    ] {
        let (_, known) = project
            .resolve_script_write(&fs, taken)
            .unwrap_or_else(|problem| panic!("{taken}: {problem:?}"));
        assert_eq!(known, name, "{taken}");
    }
    // What was refused before is refused as before.
    for (outside, why) in [
        ("../x.csv", "it is outside the project"),
        ("/tmp/x.csv", "it is outside the project"),
        ("", "the path is empty"),
    ] {
        assert_eq!(
            project.resolve_script_write(&fs, outside),
            Err(PathProblem::Unwritable(why.to_string())),
            "{outside}"
        );
    }
    // A path that differs in case from the file that is there (Z0702), for a write as for a read.
    fs.add_file("/p/output/Table.csv", "a\n");
    assert!(matches!(
        project.resolve_script_write(&fs, "output/table.csv"),
        Err(PathProblem::CaseMismatch { .. })
    ));
    // Reads.
    for refused in [
        ".zeff/runs/fake.csv",
        ".zemp/views.json",
        ".Zeff/x.csv",
        "a/../.zeff/x",
    ] {
        assert_eq!(
            project
                .resolve_script_read(&fs, refused)
                .map_err(|problem| matches!(problem, PathProblem::Engines(_))),
            Err(true),
            "{refused}"
        );
    }
    for read in [
        "data/wages.csv",
        "scripts/main.zeff",
        "zeff.toml",
        "output/.zeff/x.csv",
    ] {
        assert!(project.resolve_script_read(&fs, read).is_ok(), "{read}");
    }
    assert!(project.where_scripts_write("output/x.csv"));
    assert!(project.where_scripts_write("data/derived/a/x.csv"));
    assert!(!project.where_scripts_write("data/x.csv"));
    assert!(!project.where_scripts_write("outputs/x.csv"));
    assert!(!project.where_scripts_write("output"));
}

// ----- links, on a real disk -----

#[cfg(unix)]
mod links {
    use super::*;
    use std::os::unix::fs::symlink;
    use zeff_engine::fs::StdFileSystem;

    /// A project on the disk, with `data/wages.csv` and the folders of a project.
    fn on_disk(more: &str) -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("proj");
        for folder in ["data", "scripts", "output", ".zeff/runs"] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
        std::fs::write(root.join("zeff.toml"), manifest(more)).unwrap();
        std::fs::write(root.join("data/wages.csv"), WAGES).unwrap();
        std::fs::write(root.join(".zeff/runs/fake.csv"), "a\n1\n").unwrap();
        (dir, root)
    }

    fn run(root: &Path, script: &str) -> Outcome {
        let fs = StdFileSystem;
        let project = Project::open(&fs, root).unwrap();
        run_script(&fs, &project, "scripts/main.zeff", script)
    }

    /// A link inside the project is no way round the rules: a write through one that leads
    /// out of `output/` is refused, and so is a read through one into `.zeff/`.
    #[test]
    fn a_link_inside_the_project_is_no_way_round() {
        let (_dir, root) = on_disk("");
        // A folder of `output/` that is a link to `data/`.
        symlink(root.join("data"), root.join("output/raw")).unwrap();
        let outcome = run(&root, &format!("{READ}w.save(\"output/raw/wages.csv\")\n"));
        assert_eq!(outcome.exit_code, 1);
        assert!(
            said(&outcome).contains(
                "cannot write `output/raw/wages.csv`: `output/raw/` leads through a link to `data/wages.csv`, where scripts do not write"
            ),
            "{}",
            said(&outcome)
        );
        // A folder of `output/` that is a link to `scripts/`.
        symlink(root.join("scripts"), root.join("output/code")).unwrap();
        let outcome = run(&root, &format!("{READ}w.save(\"output/code/evil.csv\")\n"));
        assert_eq!(outcome.exit_code, 1);
        assert!(
            said(&outcome).contains("error[Z0707]"),
            "{}",
            said(&outcome)
        );
        assert!(!root.join("scripts/evil.csv").exists());
        // A folder of `data/` that is a link to the engine's runs.
        symlink(root.join(".zeff/runs"), root.join("data/peek")).unwrap();
        let outcome = run(&root, "import(\"data/peek/fake.csv\")\n");
        assert_eq!(outcome.exit_code, 1);
        assert!(
            said(&outcome)
                .contains("path `data/peek/fake.csv` is in `.zeff/`, which scripts do not read"),
            "{}",
            said(&outcome)
        );
        assert_eq!(
            std::fs::read_to_string(root.join("data/wages.csv")).unwrap(),
            WAGES
        );
        // A link that stays inside `output/` is followed.
        std::fs::create_dir_all(root.join("output/2026")).unwrap();
        symlink(root.join("output/2026"), root.join("output/latest")).unwrap();
        let outcome = run(
            &root,
            &format!("{READ}w.save(\"output/latest/wages.csv\")\n"),
        );
        assert_eq!(outcome.exit_code, 0, "{}", said(&outcome));
        assert_eq!(outcome.output.files_written, ["output/2026/wages.csv"]);
    }

    /// `output/` itself a link to another folder of the project.
    #[test]
    fn output_that_is_a_link_is_not_written_through() {
        let (_dir, root) = on_disk("");
        std::fs::remove_dir(root.join("output")).unwrap();
        symlink(root.join("data"), root.join("output")).unwrap();
        let outcome = run(&root, &format!("{READ}w.save(\"clean.csv\")\n"));
        assert_eq!(outcome.exit_code, 1);
        assert!(
            said(&outcome).contains("error[Z0707]"),
            "{}",
            said(&outcome)
        );
        assert!(!root.join("data/clean.csv").exists());
    }

    /// One file under two names, by a link to the file (and L15, by a hard link to a file
    /// outside): the run knows the file it read by where it really is, and does not replace
    /// it under its other name.
    #[test]
    fn a_file_read_is_known_under_its_other_names() {
        let (dir, root) = on_disk("writable = [\"data\"]\n");
        symlink(root.join("data/wages.csv"), root.join("data/alias.csv")).unwrap();
        let outcome = run(&root, &format!("{READ}w.save(\"data/alias.csv\")\n"));
        assert_eq!(outcome.exit_code, 1);
        assert!(
            said(&outcome).contains("cannot overwrite `data/alias.csv`: this run read it"),
            "{}",
            said(&outcome)
        );
        // L15: a hard link in `data/` to a file outside the project. The file is read under
        // the name it has in the project, and is not replaced once it has been read.
        let outside = dir.path().join("outside.csv");
        std::fs::write(&outside, WAGES).unwrap();
        std::fs::hard_link(&outside, root.join("data/linked.csv")).unwrap();
        let script =
            "let l = import(\"data/linked.csv\")\nl.where(wage > 20).save(\"data/linked.csv\")\n";
        let outcome = run(&root, script);
        assert_eq!(outcome.exit_code, 1);
        assert!(
            said(&outcome).contains("error[Z0718]"),
            "{}",
            said(&outcome)
        );
        assert_eq!(std::fs::read_to_string(&outside).unwrap(), WAGES);
        // And where `data/` is not declared writable, as in any project that does not say
        // otherwise, it is not written at all.
        let (dir, root) = on_disk("");
        let outside = dir.path().join("outside.csv");
        std::fs::write(&outside, WAGES).unwrap();
        std::fs::hard_link(&outside, root.join("data/linked.csv")).unwrap();
        let outcome = run(
            &root,
            &format!("{READ}w.where(wage > 20).save(\"data/linked.csv\")\n"),
        );
        assert_eq!(outcome.exit_code, 1);
        assert!(
            said(&outcome).contains("error[Z0707]"),
            "{}",
            said(&outcome)
        );
        assert_eq!(std::fs::read_to_string(&outside).unwrap(), WAGES);
    }
}
