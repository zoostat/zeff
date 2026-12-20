//! The runs of a project read for a person: `zeff runs list` and `zeff runs show` (Engine and
//! Project Specification, section 2.1; release 0.11.0, step 32).

use std::path::Path;
use zeff_engine::VERSION;
use zeff_engine::fs::{FileSystem, MemoryFileSystem};
use zeff_engine::project::Project;
use zeff_engine::result_schema::json::Json;
use zeff_engine::run::{RunOptions, run_script_with};
use zeff_engine::run_record::{Build, Record, keep};
use zeff_engine::runs::{CallMade, RunRecord, keep_provisional};
use zeff_engine::runs_read::{all, find, list_json, list_text, show_json, show_text};

/// 22 November 2026, 14:03:22, as the clock gives it: microseconds since 1970.
const A_SUNDAY: i64 = 1_795_356_202_000_000;
const MINUTE: i64 = 60_000_000;
const MAIN: &str = "scripts/main.zeff";
const WAGES: &str = "id,wage,educ\n1,10.5,12\n2,12.0,14\n3,,16\n4,20.0,18\n5,15.5,16\n6,9.0,10\n";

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

    /// Run `text` as `script` under `options` and keep its record, as `zeff run` does; the
    /// clock then goes on a minute.
    fn run_under(&self, script: &str, text: &str, options: &RunOptions) -> Record {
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
        let now = self.fs.now().expect("the clock is set");
        self.fs.set_clock(now + MINUTE);
        record
    }

    fn run(&self, script: &str, text: &str) -> Record {
        self.run_under(
            script,
            text,
            &RunOptions {
                hash_results: true,
                result_keys: true,
                ..RunOptions::default()
            },
        )
    }
}

/// The version of the engine in a text, written as `<version>` so that a snapshot holds for
/// every build of the release.
fn versionless(text: &str) -> String {
    text.replace(VERSION, "<version>")
}

const SCRIPT: &str = "let w = import(\"data/wages.csv\")\n\
let m = w.mean(wage)\n\
print(m)\n\
w.save(\"output/wages.csv\")\n";

/// Six runs of the project: one that ran to its end, one stopped by an error, one refused
/// by the check, a partial one stopped by a warning refused, one that drew random numbers,
/// read the clock and ran a loop under a memory budget, and a partial one that ran to the
/// end of what it was asked; and before them an early record of release 0.9.0.
fn four_runs() -> Lab {
    let lab = Lab::new();
    keep_provisional(
        &lab.fs,
        Path::new("/p"),
        &RunRecord {
            engine: "0.9.0".to_string(),
            build: "official".to_string(),
            on: Some("2026-10-12".to_string()),
            at: Some("09:30:00".to_string()),
            script: MAIN.to_string(),
            exit_code: 0,
            calls: vec![CallMade {
                function: "mad".to_string(),
                package: "stats".to_string(),
                options: Vec::new(),
            }],
            read: vec!["data/wages.csv".to_string()],
            wrote: Vec::new(),
        },
    )
    .expect("the early record is kept");
    lab.run(MAIN, SCRIPT);
    lab.run(
        MAIN,
        "let w = import(\"data/wages.csv\")\nlet m = w.mean(wage)\nerror(\"no further\")\nprint(m)\n",
    );
    lab.run("scripts/other.zeff", "let x = 1\nprint(y)\n");
    lab.run_under(
        MAIN,
        SCRIPT,
        &RunOptions {
            hash_results: true,
            result_keys: true,
            statements: Some(vec![2, 3]),
            width: 60,
            deny_warnings: true,
            ..RunOptions::default()
        },
    );
    lab.run_under(
        MAIN,
        "seed(7)\nlet a = dist.normal().draw(n: 3)\nlet d = today()\nfor k in 1..3 { print(k) }\n",
        &RunOptions {
            hash_results: true,
            result_keys: true,
            memory: Some(2_000_000_000),
            ..RunOptions::default()
        },
    );
    lab.run_under(
        MAIN,
        SCRIPT,
        &RunOptions {
            hash_results: true,
            result_keys: true,
            statements: Some(vec![1]),
            ..RunOptions::default()
        },
    );
    lab
}

#[test]
fn the_runs_are_listed_the_latest_first_each_with_how_it_ended() {
    let lab = four_runs();
    let runs = all(&lab.fs, Path::new("/p"));
    assert_eq!(runs.len(), 7);
    insta::assert_snapshot!("list", versionless(&list_text(&runs, None)));
    insta::assert_snapshot!(
        "list_of_one_script",
        versionless(&list_text(&runs, Some("scripts/other.zeff")))
    );
    assert_eq!(
        list_text(&runs, Some("scripts/none.zeff")),
        "no run of `scripts/none.zeff` is recorded in this project\n"
    );
    assert_eq!(
        list_text(&[], None),
        "this project has no recorded run: `zeff run` records each run\n"
    );
}

#[test]
fn the_list_in_json_gives_each_run_with_its_members() {
    let lab = four_runs();
    let runs = all(&lab.fs, Path::new("/p"));
    let listed = Json::parse(&list_json(&runs, None)).expect("one line of JSON");
    assert_eq!(listed.get("type").and_then(Json::as_str), Some("runs"));
    let shown = listed
        .get("runs")
        .and_then(Json::as_array)
        .expect("the runs");
    let names: Vec<&str> = shown
        .iter()
        .map(|run| run.get("run").and_then(Json::as_str).expect("a name"))
        .collect();
    assert_eq!(
        names,
        [
            "2026-11-22T14-08-22",
            "2026-11-22T14-07-22",
            "2026-11-22T14-06-22",
            "2026-11-22T14-05-22",
            "2026-11-22T14-04-22",
            "2026-11-22T14-03-22",
            "20261012-093000"
        ]
    );
    let stopped = &shown[4];
    assert_eq!(stopped.get("exit_code"), Some(&Json::int(1)));
    assert_eq!(
        stopped.get("error").map(Json::line).as_deref(),
        Some(r#"{"code": "Z0001", "line": 3}"#)
    );
    assert_eq!(stopped.get("ran"), Some(&Json::count(3)));
    assert_eq!(stopped.get("statements"), Some(&Json::count(4)));
    let partial = &shown[2];
    assert_eq!(
        partial.get("asked").map(Json::line).as_deref(),
        Some("[2, 3]")
    );
    let early = &shown[6];
    assert_eq!(early.get("form"), Some(&Json::int(0)));
    assert_eq!(early.get("statements"), Some(&Json::Null));
    assert_eq!(early.get("engine").and_then(Json::as_str), Some("0.9.0"));
    let of_other = Json::parse(&list_json(&runs, Some("scripts/other.zeff"))).expect("JSON");
    assert_eq!(
        of_other
            .get("runs")
            .and_then(Json::as_array)
            .map(<[Json]>::len),
        Some(1)
    );
}

#[test]
fn a_run_is_named_by_last_by_its_name_or_by_the_beginning_of_it() {
    let lab = four_runs();
    let runs = all(&lab.fs, Path::new("/p"));
    assert_eq!(
        find(&runs, "last").map(|run| run.name.as_str()),
        Ok("2026-11-22T14-08-22")
    );
    assert_eq!(
        find(&runs, "2026-11-22T14-04-22").map(|run| run.name.as_str()),
        Ok("2026-11-22T14-04-22")
    );
    assert_eq!(
        find(&runs, "2026-11-22T14-05").map(|run| run.name.as_str()),
        Ok("2026-11-22T14-05-22")
    );
    assert_eq!(
        find(&runs, "2026").map(|run| run.name.as_str()),
        Err("`2026` begins the names of 7 runs: 20261012-093000, 2026-11-22T14-03-22, 2026-11-22T14-04-22, 2026-11-22T14-05-22, 2026-11-22T14-06-22, 2026-11-22T14-07-22, 2026-11-22T14-08-22; give more of the name".to_string())
    );
    assert_eq!(
        find(&runs, "2025").map(|run| run.name.as_str()),
        Err("no recorded run is named `2025`: `zeff runs list` lists them".to_string())
    );
    assert_eq!(
        find(&[], "last").map(|run| run.name.as_str()),
        Err("this project has no recorded run: `zeff run` records each run".to_string())
    );
}

#[test]
fn a_run_is_shown_in_plain_words() {
    let lab = four_runs();
    let runs = all(&lab.fs, Path::new("/p"));
    let shown = |name: &str| {
        versionless(&show_text(
            find(&runs, name).expect("the run"),
            Some("2026"),
        ))
    };
    insta::assert_snapshot!("show_whole", shown("2026-11-22T14-03-22"));
    insta::assert_snapshot!("show_stopped", shown("2026-11-22T14-04-22"));
    insta::assert_snapshot!("show_refused", shown("2026-11-22T14-05-22"));
    insta::assert_snapshot!("show_partial", shown("2026-11-22T14-06-22"));
    insta::assert_snapshot!("show_drew", shown("2026-11-22T14-07-22"));
    insta::assert_snapshot!("show_asked", shown("2026-11-22T14-08-22"));
    insta::assert_snapshot!("show_early", shown("20261012-093000"));
    // Another year is said with the day.
    assert!(
        show_text(find(&runs, "last").expect("the run"), Some("2027"))
            .contains("22 November 2026 at 14:08:22")
    );
}

#[test]
fn a_run_shown_in_json_is_its_record() {
    let lab = four_runs();
    let runs = all(&lab.fs, Path::new("/p"));
    let run = find(&runs, "2026-11-22T14-03-22").expect("the run");
    let file = lab
        .fs
        .read_to_string(Path::new("/p/.zeff/runs/2026-11-22T14-03-22/run.json"))
        .expect("the record");
    assert_eq!(
        Json::parse(&show_json(run)),
        Json::parse(&file),
        "the members of the file, in one line"
    );
    assert!(!show_json(run).contains('\n'));
    let early =
        Json::parse(&show_json(find(&runs, "20261012").expect("the early run"))).expect("JSON");
    assert_eq!(early.get("zeff_run"), Some(&Json::int(0)));
    assert_eq!(
        early.get("calls").map(Json::line).as_deref(),
        Some(r#"[{"function": "mad", "package": "stats", "options": []}]"#)
    );
    assert_eq!(
        early.get("read").map(Json::line).as_deref(),
        Some(r#"["data/wages.csv"]"#)
    );
}

#[test]
fn a_file_of_the_folder_of_runs_that_is_no_record_is_passed_over() {
    let lab = four_runs();
    lab.fs.add_file("/p/.zeff/runs/notes.txt", "my notes");
    lab.fs
        .add_file("/p/.zeff/runs/2026-11-23T10-00-00/run.json", "not a record");
    assert_eq!(all(&lab.fs, Path::new("/p")).len(), 7);
}
