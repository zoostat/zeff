//! The order of a project's scripts (open decision #395; Engine and Project Specification,
//! section 2): `run` of `[project]` in `zeff.toml` lists the scripts once, in the order they
//! run. Here: what the list may hold, and how a run's record keeps it, shows it and compares
//! it. The package and `zeff verify` follow the list in `replication.rs` and `verify.rs`, and
//! `zeff run` in the tests of the command line.

use std::path::Path;
use zeff_engine::VERSION;
use zeff_engine::fs::MemoryFileSystem;
use zeff_engine::project::{OpenError, Project};
use zeff_engine::run::{RunOptions, run_script_with};
use zeff_engine::run_record::{Build, Record, keep};
use zeff_engine::runs_diff::differences;
use zeff_engine::runs_read::{self, Kept};

/// 22 November 2026, 14:03:22, as the clock gives it: microseconds since 1970.
const A_SUNDAY: i64 = 1_795_356_202_000_000;

fn manifest(more: &str) -> String {
    format!("[project]\nname = \"p\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\n{more}")
}

const THREE: &str =
    "run = [\"scripts/clean.zeff\", \"scripts/fit.zeff\", \"scripts/report.zeff\"]\n";

fn a_project(more: &str) -> (MemoryFileSystem, Project) {
    let fs = MemoryFileSystem::new();
    fs.add_file("/p/zeff.toml", manifest(more));
    fs.set_clock(A_SUNDAY);
    let project = Project::open(&fs, Path::new("/p")).expect("the project opens");
    (fs, project)
}

/// Run `text` as `script` and keep the record, as `zeff run` does.
fn run(fs: &MemoryFileSystem, project: &Project, script: &str, text: &str) -> Record {
    fs.add_file(Path::new("/p").join(script), text);
    let options = RunOptions {
        hash_results: true,
        ..RunOptions::default()
    };
    let registry = zeff_engine::registry::registry().expect("the registry builds");
    let outcome = run_script_with(fs, project, script, text, &options);
    let (mut record, _) = Record::with_facts(
        fs,
        project,
        script,
        text,
        &outcome,
        &options,
        Build::plain("source"),
        registry,
    );
    keep(fs, &project.root, &mut record).expect("the record is kept");
    record
}

/// What `run` may hold, each refusal with its words.
#[test]
fn the_declaration_of_the_order() {
    let cases: &[(&str, &str)] = &[
        ("not_a_list", "run = \"scripts/main.zeff\"\n"),
        ("not_text", "run = [\"scripts/a.zeff\", 2]\n"),
        ("an_empty_list", "run = []\n"),
        ("an_empty_name", "run = [\"\"]\n"),
        (
            "twice",
            "run = [\"scripts/a.zeff\", \"scripts/b.zeff\", \"scripts//a.zeff\"]\n",
        ),
        ("not_a_script", "run = [\"scripts/a.R\"]\n"),
        ("a_name_of_the_ending_alone", "run = [\"scripts/.zeff\"]\n"),
        ("a_folder", "run = [\"scripts/\"]\n"),
        ("not_in_scripts", "run = [\"main.zeff\"]\n"),
        ("in_another_folder", "run = [\"functions/a.zeff\"]\n"),
        (
            "in_a_folder_of_another_case",
            "run = [\"Scripts/a.zeff\"]\n",
        ),
        ("climbing", "run = [\"scripts/../other/a.zeff\"]\n"),
        ("a_dot_among_the_parts", "run = [\"scripts/./a.zeff\"]\n"),
        ("from_the_disk", "run = [\"/p/scripts/a.zeff\"]\n"),
        ("from_the_home_folder", "run = [\"~/p/scripts/a.zeff\"]\n"),
        ("a_data_root", "run = [\"lfs:scripts/a.zeff\"]\n"),
        ("a_backslash", "run = [\"scripts\\\\a.zeff\"]\n"),
        (
            "several_at_once",
            "run = [\"scripts/a.zeff\", \"a.zeff\", 3, \"scripts/a.zeff\"]\n",
        ),
        ("a_key_near_it", "runs = [\"scripts/a.zeff\"]\n"),
    ];
    let mut text = String::new();
    for (name, more) in cases {
        let fs = MemoryFileSystem::new();
        let written = manifest(more);
        fs.add_file("/p/zeff.toml", &written);
        let Err(OpenError::Invalid { diagnostics, .. }) = Project::open(&fs, Path::new("/p"))
        else {
            panic!("{name}: the project opened");
        };
        let mut sources = zeff_diagnostics::Sources::new();
        sources.add(zeff_diagnostics::Source::new("zeff.toml", &written));
        let shown: String = diagnostics.iter().map(|d| d.render(&sources)).collect();
        assert!(shown.contains("error[Z0713]"), "{name}: {shown}");
        text.push_str(&format!("--- {name} ---\n{more}\n{shown}\n"));
    }
    insta::assert_snapshot!("every_order_refused", text);
    // What is sound is kept in the order written, each script by its path from the project
    // folder. A script in a folder of `scripts/` is one, and a script need not be there yet:
    // `zeff run` says which is missing.
    let (_, project) = a_project(
        "run = [\"scripts/z.zeff\", \"scripts//a.zeff\", \"scripts/wave 2/m.zeff\", \"scripts/a.zeff.zeff\"]\n",
    );
    assert_eq!(
        project.manifest.run,
        [
            "scripts/z.zeff",
            "scripts/a.zeff",
            "scripts/wave 2/m.zeff",
            "scripts/a.zeff.zeff"
        ]
    );
    let (_, project) = a_project("run = [\"scripts/main.zeff\"]\n");
    assert_eq!(project.manifest.run, ["scripts/main.zeff"]);
    // A project that lists none has none, as every project had before.
    let (_, project) = a_project("");
    assert!(project.manifest.run.is_empty());
}

/// The record of a run keeps the order the project listed when the run was made, and reads
/// it back. The record of a project that lists none has no such member, to the byte as
/// before, and a record without the member reads.
#[test]
fn the_record_of_a_run_keeps_the_order() {
    let (fs, project) = a_project(THREE);
    let record = run(&fs, &project, "scripts/fit.zeff", "print(1)\n");
    assert_eq!(
        record.order,
        [
            "scripts/clean.zeff",
            "scripts/fit.zeff",
            "scripts/report.zeff"
        ]
    );
    let text = record.text();
    assert!(
        text.contains(
            "\n  \"order\": [\"scripts/clean.zeff\", \"scripts/fit.zeff\", \"scripts/report.zeff\"],\n"
        ),
        "{text}"
    );
    let back = Record::read(&text).expect("the record reads");
    assert_eq!(back, record);
    assert_eq!(back.text(), text);

    let (plain_fs, plain_project) = a_project("");
    let plain = run(&plain_fs, &plain_project, "scripts/fit.zeff", "print(1)\n");
    assert!(plain.order.is_empty());
    let plain_text = plain.text();
    assert!(!plain_text.contains("\"order\""), "{plain_text}");
    assert_eq!(Record::read(&plain_text).expect("it reads"), plain);
    // But for the order, the two records are one: the same script and text, the same engine
    // and options, at the same moment.
    let mut without = record.clone();
    without.order.clear();
    assert_eq!(without.text(), plain_text);
}

/// `zeff runs show` gives the script's place in the order, and says of a script the project
/// does not list that it is not among those listed.
#[test]
fn a_run_is_shown_with_its_place_in_the_order() {
    let (fs, project) = a_project(THREE);
    run(&fs, &project, "scripts/fit.zeff", "print(1)\n");
    run(&fs, &project, "scripts/other.zeff", "print(2)\n");
    let runs = runs_read::all(&fs, &project.root);
    let shown: Vec<String> = runs
        .iter()
        .map(|run| runs_read::show_text(run, None))
        .collect();
    assert!(
        shown[0].contains(
            "\n  order    2 of 3: scripts/clean.zeff, scripts/fit.zeff, scripts/report.zeff\n"
        ),
        "{}",
        shown[0]
    );
    assert!(
        shown[1].contains(
            "\n  order    not among the 3 listed: scripts/clean.zeff, scripts/fit.zeff, scripts/report.zeff\n"
        ),
        "{}",
        shown[1]
    );
    let first = |at: usize| match &runs[at].kept {
        Kept::Record(record) => runs_read::order_text(record),
        Kept::Early(_) => panic!("a record of this release"),
    };
    assert!(first(0).starts_with("2 of 3: "));
    // A project that lists none shows no such line.
    let (fs, project) = a_project("");
    run(&fs, &project, "scripts/fit.zeff", "print(1)\n");
    let runs = runs_read::all(&fs, &project.root);
    let shown = runs_read::show_text(&runs[0], None);
    assert!(!shown.contains("order"), "{shown}");
}

/// Two runs of a script under two orders differ in the order, and in nothing else. Two runs
/// under one order agree.
#[test]
fn two_runs_are_compared_by_their_order() {
    let (fs, project) = a_project(THREE);
    let first = run(&fs, &project, "scripts/fit.zeff", "print(1)\n");
    let again = run(&fs, &project, "scripts/fit.zeff", "print(1)\n");
    assert!(differences(&first, &again).is_empty());
    let (fs, project) = a_project("run = [\"scripts/fit.zeff\", \"scripts/clean.zeff\"]\n");
    let turned = run(&fs, &project, "scripts/fit.zeff", "print(1)\n");
    let (fs, project) = a_project("");
    let unlisted = run(&fs, &project, "scripts/fit.zeff", "print(1)\n");
    let said = |a: &Record, b: &Record| -> Vec<(String, String)> {
        differences(a, b)
            .iter()
            .map(|d| (d.part.to_string(), d.sentence.clone()))
            .collect()
    };
    assert_eq!(
        said(&first, &turned),
        [(
            "script".to_string(),
            "The project listed its scripts in the order scripts/clean.zeff, scripts/fit.zeff, scripts/report.zeff, then in the order scripts/fit.zeff, scripts/clean.zeff.".to_string()
        )]
    );
    assert_eq!(
        said(&unlisted, &turned),
        [(
            "script".to_string(),
            "The project listed its scripts in no order, then in the order scripts/fit.zeff, scripts/clean.zeff.".to_string()
        )]
    );
    assert!(said(&unlisted, &unlisted).is_empty());
    // As data, the difference names what differs and gives each list.
    let (fs, project) = a_project(THREE);
    run(&fs, &project, "scripts/fit.zeff", "print(1)\n");
    fs.add_file("/p/zeff.toml", manifest("run = [\"scripts/fit.zeff\"]\n"));
    let project = Project::open(&fs, Path::new("/p")).expect("the project opens");
    run(&fs, &project, "scripts/fit.zeff", "print(1)\n");
    let runs = runs_read::all(&fs, &project.root);
    let json = zeff_engine::runs_diff::diff_json(&runs[0], &runs[1]);
    assert!(
        json.contains(
            "\"differences\": [{\"part\": \"script\", \"what\": \"order\", \"first\": [\"scripts/clean.zeff\", \"scripts/fit.zeff\", \"scripts/report.zeff\"], \"second\": [\"scripts/fit.zeff\"], \"sentence\": \"The project listed its scripts in the order scripts/clean.zeff, scripts/fit.zeff, scripts/report.zeff, then in the order scripts/fit.zeff.\"}]"
        ),
        "{json}"
    );
    let text = zeff_engine::runs_diff::diff_text(&runs[0], &runs[1]);
    assert!(
        text.contains("The project listed its scripts in the order scripts/clean.zeff, scripts/fit.zeff, scripts/report.zeff, then in the order scripts/fit.zeff."),
        "{text}"
    );
}
