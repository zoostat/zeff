//! Two runs compared: `zeff runs diff` (Engine and Project Specification, section 2.1; open
//! decision #229, point 3; release 0.11.0, step 32a). Each kind of difference is made by a
//! pair of runs that differ in it alone, or in it and what follows from it.

use std::path::Path;
use zeff_engine::VERSION;
use zeff_engine::fs::{FileSystem, MemoryFileSystem};
use zeff_engine::project::Project;
use zeff_engine::result_schema::json::Json;
use zeff_engine::run::{RunOptions, run_script_with};
use zeff_engine::run_record::{Build, Record, keep};
use zeff_engine::runs::{RunRecord, keep_provisional};
use zeff_engine::runs_diff::{diff_json, diff_text, differences, pair};
use zeff_engine::runs_read::{Run, all};

/// 22 November 2026, 14:03:22, as the clock gives it: microseconds since 1970.
const A_SUNDAY: i64 = 1_795_356_202_000_000;
const MINUTE: i64 = 60_000_000;
const DAY: i64 = 24 * 60 * MINUTE;
const MAIN: &str = "scripts/main.zeff";
const WAGES: &str = "id,wage,educ\n1,10.5,12\n2,12.0,14\n3,,16\n4,20.0,18\n5,15.5,16\n6,9.0,10\n";
const SCRIPT: &str = "let w = import(\"data/wages.csv\")\n\
let m = w.mean(wage)\n\
print(m)\n\
w.save(\"output/wages.csv\")\n";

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

    /// Run `text` as `script` under `options` on the engine `build` and keep its record, as
    /// `zeff run` does; the clock then goes on a minute.
    fn run_built(&self, script: &str, text: &str, options: &RunOptions, build: Build) {
        let project = Project::open(&self.fs, Path::new("/p")).expect("the project opens");
        let registry = zeff_engine::registry::registry().expect("the registry builds");
        let outcome = run_script_with(&self.fs, &project, script, text, options);
        let (mut record, _) = Record::with_facts(
            &self.fs, &project, script, text, &outcome, options, build, registry,
        );
        keep(&self.fs, &project.root, &mut record).expect("the record is kept");
        let now = self.fs.now().expect("the clock is set");
        self.fs.set_clock(now + MINUTE);
    }

    fn run_under(&self, script: &str, text: &str, options: &RunOptions) {
        self.run_built(script, text, options, Build::plain("source"));
    }

    fn run(&self, script: &str, text: &str) {
        self.run_under(script, text, &options());
    }

    fn runs(&self) -> Vec<Run> {
        all(&self.fs, Path::new("/p"))
    }

    /// The text of `zeff runs diff` with no run named, its versions made still.
    fn diff(&self) -> String {
        let runs = self.runs();
        let (first, second) = pair(&runs, &[]).expect("two runs");
        diff_text(first, second).replace(VERSION, "<version>")
    }

    /// The sentences of the differences between the latest two runs.
    fn sentences(&self) -> Vec<String> {
        let runs = self.runs();
        let (first, second) = pair(&runs, &[]).expect("two runs");
        differences(record(first), record(second))
            .into_iter()
            .map(|difference| difference.sentence)
            .collect()
    }
}

fn options() -> RunOptions {
    RunOptions {
        hash_results: true,
        result_keys: true,
        ..RunOptions::default()
    }
}

fn record(run: &Run) -> &Record {
    match &run.kept {
        zeff_engine::runs_read::Kept::Record(record) => record,
        zeff_engine::runs_read::Kept::Early(_) => panic!("an early record"),
    }
}

#[test]
fn two_runs_of_the_same_script_on_the_same_data_agree() {
    let lab = Lab::new();
    lab.run(MAIN, SCRIPT);
    lab.run(MAIN, SCRIPT);
    assert_eq!(lab.sentences(), Vec::<String>::new());
    let text = lab.diff();
    assert!(
        text.ends_with("\nThe two runs agree: the same engine, script, options, seeds, readings of the clock, files, results and messages.\n"),
        "{text}"
    );
    assert!(
        text.starts_with(
            "run 2026-11-22T14-03-22 against run 2026-11-22T14-04-22, both of scripts/main.zeff\n"
        ),
        "{text}"
    );
    // The latest named, of two runs: the one before it, then it.
    let runs = lab.runs();
    let (first, second) = pair(&runs, &["last"]).expect("two runs");
    assert_eq!(
        (first.name.as_str(), second.name.as_str()),
        ("2026-11-22T14-03-22", "2026-11-22T14-04-22")
    );
    // The memory each run's program held is a fact of one run on one machine, as the times
    // are, and is not compared.
    let (mut one, mut other) = (record(first).clone(), record(second).clone());
    one.set_peak_memory(1_000_000);
    other.set_peak_memory(9_000_000);
    assert!(zeff_engine::runs_diff::differences(&one, &other).is_empty());
}

#[test]
fn a_changed_file_is_said_with_each_result_and_output_it_changed() {
    let lab = Lab::new();
    lab.run(MAIN, SCRIPT);
    lab.fs
        .add_file("/p/data/wages.csv", WAGES.replace("9.0,10", "19.0,10"));
    lab.run(MAIN, SCRIPT);
    insta::assert_snapshot!("changed_file", lab.diff());
}

#[test]
fn a_changed_script_pairs_its_statements_by_their_names() {
    let lab = Lab::new();
    lab.run(MAIN, SCRIPT);
    lab.run(
        MAIN,
        &format!(
            "let k = 1\n{}print(k + 1)\n",
            SCRIPT.replace("print(m)\n", "")
        ),
    );
    insta::assert_snapshot!("changed_script", lab.diff());
}

#[test]
fn the_options_and_how_the_runs_ended_are_said() {
    let lab = Lab::new();
    lab.run(MAIN, SCRIPT);
    lab.run_under(
        MAIN,
        SCRIPT,
        &RunOptions {
            width: 60,
            deny_warnings: true,
            memory: Some(2_000_000_000),
            statements: Some(vec![2, 3]),
            ..options()
        },
    );
    insta::assert_snapshot!("options", lab.diff());
}

#[test]
fn the_seeds_and_the_readings_of_the_clock_are_said() {
    let lab = Lab::new();
    let drawing = |seed: i64| {
        format!("seed({seed})\nlet a = dist.normal().draw(n: 3)\nlet d = today()\nprint(a)\n")
    };
    lab.run(MAIN, &drawing(7));
    lab.fs.set_clock(lab.fs.now().expect("a clock") + DAY);
    lab.run(MAIN, &drawing(8));
    insta::assert_snapshot!("seeds_and_clock", lab.diff());
    // A reading the second run does not make, and a seed the engine chooses.
    lab.run(MAIN, "let a = dist.normal().draw(n: 3)\nprint(a)\n");
    let sentences = lab.sentences();
    assert!(
        sentences
            .iter()
            .any(|s| s.starts_with("The clock was read by today() at statement 3, which gave 2026-11-23, in the first run alone.")),
        "{sentences:#?}"
    );
    assert!(
        sentences.iter().any(
            |s| s.starts_with("The seeds were 8 (set at statement 1), then ")
                && s.contains("(chosen by the engine at statement 1)")
        ),
        "{sentences:#?}"
    );
    // The clock read by another function, and at another statement.
    lab.run(MAIN, "let d = today()\nprint(d)\n");
    lab.run(MAIN, "let t = now()\nprint(t)\n");
    let sentences = lab.sentences();
    assert!(
        sentences.iter().any(|s| s.starts_with(
            "The clock was read by today() at statement 1 and gave 2026-11-23, then by now() at statement 1 and gave 2026-11-23"
        )),
        "{sentences:#?}"
    );
    lab.run(MAIN, "let k = 1\nlet t = now()\nprint(t)\n");
    let sentences = lab.sentences();
    assert!(
        sentences.iter().any(|s| s
            .starts_with("The clock was read by now() at statement 1 and gave 2026-11-23")
            && s.contains(", then by now() at statement 2 and gave 2026-11-23")),
        "{sentences:#?}"
    );
}

#[test]
fn a_statement_left_out_and_a_print_made_a_value_are_said() {
    let lab = Lab::new();
    lab.run(MAIN, SCRIPT);
    lab.run(
        MAIN,
        "let w = import(\"data/wages.csv\")\nw.n_rows() + 1\nw.save(\"output/wages.csv\")\n",
    );
    let sentences = lab.sentences();
    assert!(
        sentences.contains(&"`m` (line 2) is in the first run's script alone.".to_string()),
        "{sentences:#?}"
    );
    assert!(
        sentences.iter().any(|s| s.starts_with(
            "The result of the statement at line 3, then 2 differs: printed (blake3:"
        ) && s.contains("), then Int (blake3:")),
        "{sentences:#?}"
    );
}

#[test]
fn two_runs_stopped_at_two_lines_are_said() {
    let lab = Lab::new();
    lab.run(MAIN, "let a = 1\nerror(\"here\")\nlet b = 2\n");
    lab.run(MAIN, "let a = 1\nlet b = 2\nerror(\"here\")\n");
    let sentences = lab.sentences();
    assert_eq!(
        sentences[0],
        "How the run ended: stopped at line 2 (Z0001) (exit code 1), then stopped at line 3 (Z0001) (exit code 1)."
    );
}

#[test]
fn the_engine_and_the_script_are_said() {
    let lab = Lab::new();
    lab.run(MAIN, SCRIPT);
    let mut other = Build::plain("official");
    other.version = "0.11.9".to_string();
    other.target = Some("x86_64-unknown-linux-gnu".to_string());
    lab.run_built(MAIN, SCRIPT, &options(), other);
    let sentences = lab.sentences();
    assert_eq!(
        sentences,
        vec![format!(
            "The engine was Zeff {VERSION}, built from source, then Zeff 0.11.9, an official build for x86_64-unknown-linux-gnu."
        )]
    );
    // Two scripts compared, named.
    lab.run("scripts/other.zeff", SCRIPT);
    let runs = lab.runs();
    let (first, second) = pair(&runs, &[&runs[0].name, &runs[2].name]).expect("two runs");
    let text = diff_text(first, second);
    assert!(
        text.starts_with(
            "run 2026-11-22T14-03-22 of scripts/main.zeff against run 2026-11-22T14-05-22 of scripts/other.zeff\n"
        ),
        "{text}"
    );
    assert!(
        text.contains("\nscript\n  The script was scripts/main.zeff, then scripts/other.zeff.\n"),
        "{text}"
    );
    // The text is the same, so its hash is too.
    assert!(!text.contains("The script's text changed"), "{text}");
}

#[test]
fn a_statement_that_stops_a_run_and_one_left_unrun_are_said() {
    let lab = Lab::new();
    lab.run(MAIN, SCRIPT);
    lab.run(MAIN, &SCRIPT.replace("print(m)", "error(\"no further\")"));
    insta::assert_snapshot!("stopped", lab.diff());
}

#[test]
fn the_two_runs_are_chosen_as_the_command_names_them() {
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
            calls: Vec::new(),
            read: Vec::new(),
            wrote: Vec::new(),
        },
    )
    .expect("the early record is kept");
    let runs = lab.runs();
    // An early record alone: nothing to compare.
    assert_eq!(
        pair(&runs, &[]).map(|_| ()),
        Err("`20261012-093000` is the only recorded run of `scripts/main.zeff`: name two runs, as in `zeff runs diff 20261012-093000 <run>`".to_string())
    );
    lab.run(MAIN, SCRIPT);
    lab.run("scripts/other.zeff", SCRIPT);
    lab.run(MAIN, SCRIPT);
    lab.run(MAIN, SCRIPT);
    let runs = lab.runs();
    let names =
        |pair: Result<(&Run, &Run), String>| pair.map(|(a, b)| (a.name.clone(), b.name.clone()));
    // None named: the latest, and the run of its script before it.
    assert_eq!(
        names(pair(&runs, &[])),
        Ok((
            "2026-11-22T14-05-22".to_string(),
            "2026-11-22T14-06-22".to_string()
        ))
    );
    // One named: it, and the latest of its script; the latest, and the run before it.
    assert_eq!(
        names(pair(&runs, &["2026-11-22T14-03"])),
        Ok((
            "2026-11-22T14-03-22".to_string(),
            "2026-11-22T14-06-22".to_string()
        ))
    );
    assert_eq!(
        names(pair(&runs, &["last"])),
        Ok((
            "2026-11-22T14-05-22".to_string(),
            "2026-11-22T14-06-22".to_string()
        ))
    );
    assert_eq!(
        names(pair(&runs, &["2026-11-22T14-04"])),
        Err("`2026-11-22T14-04-22` is the only recorded run of `scripts/other.zeff`: name two runs, as in `zeff runs diff 2026-11-22T14-04-22 <run>`".to_string())
    );
    // Two named: in the order given.
    assert_eq!(
        names(pair(&runs, &["last", "2026-11-22T14-03"])),
        Ok((
            "2026-11-22T14-06-22".to_string(),
            "2026-11-22T14-03-22".to_string()
        ))
    );
    assert_eq!(
        names(pair(&runs, &["last", "2026-11-22T14-06"])),
        Err("`last` and `2026-11-22T14-06` name the same run, `2026-11-22T14-06-22`".to_string())
    );
    assert_eq!(
        names(pair(&runs, &["2026-11-22T14-03", "2026101"])),
        Err("`20261012-093000` is a record of Zeff 0.9.0, which keeps no hash of a result to compare: `zeff runs diff` compares runs of 0.11.0 and later".to_string())
    );
    assert_eq!(
        names(pair(&runs, &["1999"])),
        Err("no recorded run is named `1999`: `zeff runs list` lists them".to_string())
    );
}

#[test]
fn in_json_each_difference_has_its_part_both_values_and_its_sentence() {
    let lab = Lab::new();
    lab.run(MAIN, SCRIPT);
    lab.fs
        .add_file("/p/data/wages.csv", WAGES.replace("9.0,10", "19.0,10"));
    lab.run_under(
        MAIN,
        SCRIPT,
        &RunOptions {
            width: 60,
            ..options()
        },
    );
    let runs = lab.runs();
    let (first, second) = pair(&runs, &[]).expect("two runs");
    let line = diff_json(first, second);
    assert!(!line.contains('\n'), "one line");
    let json = Json::parse(&line).expect("JSON");
    assert_eq!(json.get("type").and_then(Json::as_str), Some("runs_diff"));
    assert_eq!(json.get("agree").and_then(Json::as_bool), Some(false));
    assert_eq!(
        json.get("first")
            .and_then(|run| run.get("run"))
            .and_then(Json::as_str),
        Some("2026-11-22T14-03-22")
    );
    let found = json
        .get("differences")
        .and_then(Json::as_array)
        .expect("differences");
    let texts = differences(record(first), record(second));
    assert_eq!(found.len(), texts.len());
    for (difference, said) in found.iter().zip(&texts) {
        assert_eq!(
            difference.get("part").and_then(Json::as_str),
            Some(said.part)
        );
        assert_eq!(
            difference.get("sentence").and_then(Json::as_str),
            Some(said.sentence.as_str())
        );
        assert!(difference.get("first").is_some() && difference.get("second").is_some());
    }
    let width = found
        .iter()
        .find(|d| d.get("what").and_then(Json::as_str) == Some("width"))
        .expect("the width");
    assert_eq!(width.get("first").and_then(Json::as_count), Some(118));
    assert_eq!(width.get("second").and_then(Json::as_count), Some(60));
    let file = found
        .iter()
        .find(|d| d.get("part").and_then(Json::as_str) == Some("read"))
        .expect("the file read");
    assert_eq!(
        file.get("path").and_then(Json::as_str),
        Some("data/wages.csv")
    );
    let hash = |side: &str| {
        file.get(side)
            .and_then(|f| f.get("hash"))
            .and_then(Json::as_str)
            .map(str::to_string)
    };
    assert!(hash("first").is_some_and(|h| h.starts_with("blake3:") && h.len() > 20));
    assert_ne!(hash("first"), hash("second"));
    let result = found
        .iter()
        .find(|d| d.get("what").and_then(Json::as_str) == Some("result"))
        .expect("a result");
    assert_eq!(result.get("name").and_then(Json::as_str), Some("w"));
    assert_eq!(result.get("first_line").and_then(Json::as_int), Some(1));
    // Two runs that agree.
    lab.run(MAIN, SCRIPT);
    let runs = lab.runs();
    let (first, second) = pair(&runs, &[]).expect("two runs");
    let json = Json::parse(&diff_json(first, second)).expect("JSON");
    assert_eq!(json.get("agree").and_then(Json::as_bool), Some(false));
    lab.run(MAIN, SCRIPT);
    let runs = lab.runs();
    let (first, second) = pair(&runs, &[]).expect("two runs");
    let json = Json::parse(&diff_json(first, second)).expect("JSON");
    assert_eq!(json.get("agree").and_then(Json::as_bool), Some(true));
    assert_eq!(
        json.get("differences")
            .and_then(Json::as_array)
            .map(<[Json]>::len),
        Some(0)
    );
}
