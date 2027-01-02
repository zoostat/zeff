//! The run record, version 1 (Engine and Project Specification, section 2, "Recorded runs";
//! release 0.11.0, step 28): what a run keeps of itself, held as a snapshot; the record read
//! back as it was written; its members against the published page,
//! `docs/spec/zeff_run_record.md`, on the record of every section of the sample script; the
//! names records are kept under; and the records of releases 0.9.0 and 0.10.0 read beside
//! the new ones by `zeff audit` and by the rules on the files of a project. And the hash of
//! each statement's result (step 28b): of the value by hand, the same on a second run,
//! changed where the data a statement reads changed and nowhere else, and taken once of a
//! frame however many statements give it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use zeff_core::value::Value;
use zeff_engine::audit::audit;
use zeff_engine::fs::{FileSystem, MemoryFileSystem};
use zeff_engine::known_issues;
use zeff_engine::project::Project;
use zeff_engine::result_schema::json::Json;
use zeff_engine::run::{Outcome, RunOptions, run_script_with};
use zeff_engine::run_record::{Build, FILE, RESERVED, Record, VERSION, hash_of, keep};
use zeff_engine::runs::{CallMade, RunRecord, earlier, keep_provisional, kept, kept_texts};

/// 22 November 2026, 14:03:22, as the clock gives it: microseconds since 1970.
const A_SUNDAY: i64 = 1_795_356_202_000_000;

const WAGES: &str = "id,wage,educ,hours\n1,10.5,12,40\n2,12.0,14,38\n3,,16,45\n4,20.0,18,50\n5,15.5,16,40\n6,9.0,10,35\n";

const MORE: &str = "id,bonus\n1,2.5\n2,3.5\n3,1.0\n";

/// A script that touches every part of a record: a seed, a file of the project and one of a
/// data root, a fit and what is done with it, a draw, the clock read twice, once under a
/// pragma, a file written, a loop that warns, and an error that stops the run before its
/// last statement.
const SCRIPT: &str = r#"seed(7)
let w = import("data/wages.csv")
let more = import("lfs:more.csv")
let fit = w.reg(wage ~ educ + hours)
print(fit)
print(fit.vif())
let res = fit.residuals()
let some = w.sample(n: 3)
// zeff: allow(W0703) the day stamps the table
let stamp = today()
let moment = now()
w.merge(more, on: id).save("output/joined.csv")
for k in [1, 2] {
    print(w.mean(wage) * k)
}
assert(w.n_rows() == 7, "seven rows")
print("not reached")
"#;

/// A project in memory with a data file, a data root beside it and, where `now` is given, a
/// clock that stands at that reading.
fn a_project(now: Option<i64>) -> (MemoryFileSystem, Project) {
    let fs = MemoryFileSystem::new();
    fs.add_file(
        "/p/zeff.toml",
        format!(
            "[project]\nname = \"p\"\nzeff = \"{}\"\nedition = \"preview\"\n\n[data]\nlfs = {{ path = \"../roots/lfs\" }}\n",
            zeff_engine::VERSION
        ),
    );
    fs.add_file("/p/data/wages.csv", WAGES);
    fs.add_file("/roots/lfs/more.csv", MORE);
    if let Some(now) = now {
        fs.set_clock(now);
    }
    let project = Project::open(&fs, Path::new("/p")).expect("the project opens");
    (fs, project)
}

/// A build as a host hands it over, with nothing of the machine the tests run on.
fn build() -> Build {
    Build {
        version: "0.11.0".to_string(),
        build: "source".to_string(),
        target: Some("macos-arm64".to_string()),
        commit: Some("0123456789ab".to_string()),
        toolchain: Some("rustc 1.99.1".to_string()),
        launcher: None,
    }
}

/// Run `text` as `scripts/main.zeff` and make the run's record.
fn recorded(fs: &MemoryFileSystem, project: &Project, text: &str) -> (Outcome, Record) {
    let registry = zeff_engine::registry::registry().expect("the registry builds");
    // As `zeff run` runs a script: the hash of each statement's result is taken.
    let options = RunOptions {
        hash_results: true,
        ..RunOptions::default()
    };
    let outcome = run_script_with(fs, project, "scripts/main.zeff", text, &options);
    let record = Record::of(
        fs,
        project,
        "scripts/main.zeff",
        text,
        &outcome,
        &options,
        build(),
        registry,
    );
    (outcome, record)
}

// ----- the published page -----

/// The members the page gives each object of a record, by the object's path: `""` for the
/// record itself, `engine`, `statements.calls`. Read from the lines `*Members of ...*` and
/// the table under each.
fn members_of_the_page() -> BTreeMap<String, BTreeSet<String>> {
    let page = include_str!("../../../docs/spec/zeff_run_record.md");
    let mut found = BTreeMap::new();
    let mut lines = page.lines();
    while let Some(line) = lines.next() {
        let Some(rest) = line.strip_prefix("*Members of ") else {
            continue;
        };
        let path = match rest.split('`').nth(1) {
            Some(path) => path.to_string(),
            None => {
                assert_eq!(rest, "the record.*", "{line}");
                String::new()
            }
        };
        let mut members = BTreeSet::new();
        // A blank line, the table's two heading lines, then a row to a member.
        for row in lines.by_ref().skip(3) {
            let Some(cell) = row.strip_prefix("| `") else {
                break;
            };
            let name = cell.split('`').next().expect("a name");
            assert!(members.insert(name.to_string()), "{name} twice in `{path}`");
        }
        assert!(!members.is_empty(), "no member under {line}");
        assert!(
            found.insert(path.clone(), members).is_none(),
            "{path} twice"
        );
    }
    found
}

/// Every object of a record with its members, by the object's path, as the page names it.
fn objects_of(json: &Json, path: &str, into: &mut Vec<(String, BTreeSet<String>)>) {
    let Json::Object(members) = json else {
        return;
    };
    into.push((
        path.to_string(),
        members.iter().map(|(name, _)| name.clone()).collect(),
    ));
    for (name, value) in members {
        let below = if path.is_empty() {
            name.clone()
        } else {
            format!("{path}.{name}")
        };
        match value {
            Json::Object(_) => objects_of(value, &below, into),
            Json::Array(items) => {
                for item in items {
                    objects_of(item, &below, into);
                }
            }
            _ => {}
        }
    }
}

/// The record holds every member the page gives and no other, in every object; the paths
/// met are returned.
fn agrees_with_the_page(record: &Record, page: &BTreeMap<String, BTreeSet<String>>) -> Vec<String> {
    let mut objects = Vec::new();
    objects_of(&record.json(), "", &mut objects);
    for (path, members) in &objects {
        let mut published = page
            .get(path)
            .unwrap_or_else(|| panic!("the page has no table for `{path}`"))
            .clone();
        // `order` is the one member that only some records have: those of a project that
        // lists its scripts (open decision #395).
        if path.is_empty() && record.order.is_empty() {
            assert!(published.remove("order"), "the page names `order`");
        }
        assert_eq!(members, &published, "the members of `{path}`");
    }
    // And it reads back as itself, which a member of the wrong type would not.
    assert_eq!(Record::read(&record.text()).as_ref(), Some(record));
    objects.into_iter().map(|(path, _)| path).collect()
}

/// The record of a project that lists its scripts has every member the page names, `order`
/// among them, and a record without the list has every member but that one.
#[test]
fn the_record_of_a_project_that_lists_its_scripts_agrees_with_the_page() {
    let (fs, project) = a_project(Some(A_SUNDAY));
    let page = members_of_the_page();
    let (_, plain) = recorded(&fs, &project, "print(1)\n");
    assert!(plain.order.is_empty());
    assert!(!plain.text().contains("\"order\""));
    agrees_with_the_page(&plain, &page);
    let toml = fs
        .read_to_string(Path::new("/p/zeff.toml"))
        .expect("the project file");
    fs.add_file(
        "/p/zeff.toml",
        toml.replacen(
            "edition = \"preview\"\n",
            "edition = \"preview\"\nrun = [\"scripts/main.zeff\", \"scripts/second.zeff\"]\n",
            1,
        ),
    );
    let project = Project::open(&fs, Path::new("/p")).expect("the project opens");
    let (_, listed) = recorded(&fs, &project, "print(1)\n");
    assert_eq!(listed.order, ["scripts/main.zeff", "scripts/second.zeff"]);
    assert!(
        listed
            .text()
            .contains("  \"order\": [\"scripts/main.zeff\", \"scripts/second.zeff\"],\n")
    );
    agrees_with_the_page(&listed, &page);
}

/// The record of the script that touches every part, as its file holds it.
#[test]
fn the_record_of_a_run() {
    let (fs, project) = a_project(Some(A_SUNDAY));
    let (outcome, mut record) = recorded(&fs, &project, SCRIPT);
    assert_eq!(outcome.exit_code, 1, "{}", outcome.output.stderr);
    let path = keep(&fs, &project.root, &mut record).expect("kept");
    assert_eq!(path, ".zeff/runs/2026-11-22T14-03-22");
    let text = fs
        .read_to_string(Path::new("/p/.zeff/runs/2026-11-22T14-03-22/run.json"))
        .expect("the record's file");
    assert_eq!(text, record.text());
    insta::assert_snapshot!("record", text);
    // What the snapshot shows, said: the seed the script set; the clock read twice, once
    // under a pragma; two files read and one written, each with the hash of its bytes.
    assert_eq!(
        record
            .seeds
            .iter()
            .map(|s| (s.statement, s.seed, s.chosen))
            .collect::<Vec<_>>(),
        [(1, 7, false)]
    );
    // Both readings are kept, the one whose note a pragma silenced among them: a replay
    // gives each call its value (`zeff run --replay`).
    assert_eq!(
        record
            .clock
            .iter()
            .map(|read| (read.statement, read.function.as_str(), read.value.as_str()))
            .collect::<Vec<_>>(),
        [
            (9, "today", "2026-11-22"),
            (10, "now", "2026-11-22T14:03:22")
        ]
    );
    assert_eq!(record.silenced.len(), 1);
    assert_eq!(
        (
            record.silenced[0].code.as_str(),
            record.silenced[0].reason.as_str(),
            record.silenced[0].message.as_str()
        ),
        (
            "W0703",
            "the day stamps the table",
            "today() read the clock: 2026-11-22"
        )
    );
    let read: Vec<_> = record
        .read
        .iter()
        .map(|file| {
            (
                file.path.as_str(),
                file.hash.clone(),
                file.bytes,
                file.root.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            (
                "data/wages.csv",
                hash_of(WAGES.as_bytes()),
                WAGES.len() as u64,
                None
            ),
            (
                "lfs:more.csv",
                hash_of(MORE.as_bytes()),
                MORE.len() as u64,
                Some("lfs")
            ),
        ]
    );
    let written = fs
        .read(Path::new("/p/output/joined.csv"))
        .expect("the file written");
    assert_eq!(record.wrote.len(), 1);
    assert_eq!(
        (
            record.wrote[0].path.as_str(),
            &record.wrote[0].hash,
            record.wrote[0].bytes
        ),
        (
            "output/joined.csv",
            &hash_of(&written),
            written.len() as u64
        )
    );
    // A hash names its algorithm and is that of the bytes: BLAKE3 of the empty text is
    // known from the algorithm's own test vectors.
    assert_eq!(
        hash_of(b""),
        "blake3:af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262"
    );
    // The statements: thirteen, of which the last did not run and the one before it failed.
    let ran: Vec<bool> = record.statements.iter().map(|s| s.ran).collect();
    assert_eq!(ran.len(), 14);
    assert!(ran[..13].iter().all(|ran| *ran) && !ran[13]);
    assert!(record.statements[12].failed);
    assert_eq!(record.statements.iter().filter(|s| s.failed).count(), 1);
    // What was printed is hashed where something was printed.
    let printed: Vec<usize> = record
        .statements
        .iter()
        .filter(|s| s.printed.is_some())
        .map(|s| s.index)
        .collect();
    assert_eq!(printed, [5, 6, 12]);
    assert_eq!(
        record.statements[11].printed,
        Some(hash_of(outcome.output.statements[11].stdout.as_bytes()))
    );
    // The fit, and what the script did with it: printed, its variance inflation taken, its
    // residuals bound.
    assert_eq!(record.fits.len(), 1);
    let fit = &record.fits[0];
    assert_eq!(
        (fit.statement, fit.name.as_str(), fit.ty.as_str()),
        (4, "fit", "RegFit")
    );
    let applied: Vec<(usize, &str)> = fit
        .applied
        .iter()
        .map(|(statement, call)| (*statement, call.function.as_str()))
        .collect();
    assert_eq!(
        applied,
        [(5, "print"), (6, "print"), (6, "vif"), (7, "residuals")]
    );
    // Every member the page gives, and no other. The run that wrote a file read is met in
    // the record of a second run, which reads the file this one wrote (step 28c).
    let page = members_of_the_page();
    let mut met: BTreeSet<String> = agrees_with_the_page(&record, &page).into_iter().collect();
    let (_, mut second) = recorded(
        &fs,
        &project,
        "let back = import(\"output/joined.csv\")\nlet known = dataset(wages)\n",
    );
    keep(&fs, &project.root, &mut second).expect("kept");
    assert_eq!(
        second.read[0].written_by,
        Some((record.id.clone(), "scripts/main.zeff".to_string()))
    );
    met.extend(agrees_with_the_page(&second, &page));
    // The steps of a pass and the states of `iterate` are met in a run of a third script
    // (step 29).
    let (_, third) = recorded(
        &fs,
        &project,
        "let w = import(\"data/wages.csv\")\nfor c in [10] {\n    let k = w.where(educ > c)\n}\n/// Halve.\nfn halve(s: Record) -> Record { {x: s.x / 2} }\n/// Near.\nfn near(old: Record, new: Record) -> Bool { new.x < 1 }\nlet h = iterate(start: {x: 4.0}, step: halve, done: near)\n",
    );
    met.extend(agrees_with_the_page(&third, &page));
    // A line of `changes` is made by the functions that move, copy and remove files, which
    // the catalogue has from steps 56 and 57 of release 0.12.0. Until then its table is
    // held by `file_functions.rs`, through functions that test registers.
    met.insert("changes".to_string());
    let published: BTreeSet<String> = page.keys().cloned().collect();
    assert_eq!(
        met, published,
        "every table of the page is met in this record"
    );
}

/// The members kept for later commands are written empty, each as the page says.
#[test]
fn the_members_kept_for_later_are_written_empty() {
    let (fs, project) = a_project(Some(A_SUNDAY));
    let (_, record) = recorded(&fs, &project, "print(1)\n");
    let json = record.json();
    let page = include_str!("../../../docs/spec/zeff_run_record.md");
    for (name, empty) in RESERVED {
        assert_eq!(json.get(name), Some(&empty), "{name}");
        let said = match empty {
            Json::Null => "null",
            Json::Bool(false) => "false",
            Json::Array(_) => "empty list",
            other => panic!("{other:?}"),
        };
        assert!(
            page.contains(&format!("| `{name}` | {said} | ")),
            "section 12 of the page on `{name}`"
        );
    }
    assert_eq!(json.get("zeff_run").and_then(Json::as_int), Some(VERSION));
}

/// The most memory the program held is written as the host gave it and read back, null
/// where no host counted (open decision #229, point 2). No hash holds it: two records that
/// differ only there have the same results.
#[test]
fn the_most_memory_held_is_kept_as_the_host_gives_it() {
    let (fs, project) = a_project(Some(A_SUNDAY));
    let (_, mut record) = recorded(&fs, &project, "print(1)\n");
    assert_eq!(record.peak_memory(), None);
    let without = record.json().write();
    assert!(without.contains("\"peak_memory_bytes\": null"), "{without}");
    assert_eq!(
        Record::read(&without).expect("a record").peak_memory(),
        None
    );
    record.set_peak_memory(28_412_000);
    let with = record.json().write();
    assert!(with.contains("\"peak_memory_bytes\": 28412000"), "{with}");
    let read = Record::read(&with).expect("a record");
    assert_eq!(read.peak_memory(), Some(28_412_000));
    assert_eq!(read, record);
    // Nothing else of the record moved.
    assert_eq!(
        with.replace(
            "\"peak_memory_bytes\": 28412000",
            "\"peak_memory_bytes\": null"
        ),
        without
    );
    // The page gives the member among the record's own, and no longer among those kept.
    let page = include_str!("../../../docs/spec/zeff_run_record.md");
    assert!(page.contains("| `peak_memory_bytes` | number or null | "));
    assert!(!page.contains("| `peak_memory_bytes` | null | "));
}

/// A record is read back as it was written; a text that is not a record of this version is
/// not read; and a member this engine does not know is passed over.
#[test]
fn a_record_is_read_back_as_it_was_written() {
    let (fs, project) = a_project(Some(A_SUNDAY));
    let (_, mut record) = recorded(&fs, &project, SCRIPT);
    record.id = "2026-11-22T14-03-22".to_string();
    let text = record.text();
    assert_eq!(Record::read(&text), Some(record.clone()));
    // The same record gives the same bytes.
    assert_eq!(record.text(), text);
    // A run with no clock: no day, no time, no durations.
    let (plain, plain_project) = a_project(None);
    let (_, undated) = recorded(&plain, &plain_project, SCRIPT);
    assert_eq!(
        (&undated.on, &undated.at, undated.duration_us),
        (&None, &None, None)
    );
    assert!(
        undated
            .statements
            .iter()
            .all(|s| s.began.is_none() && s.duration_us.is_none())
    );
    assert_eq!(Record::read(&undated.text()), Some(undated));
    // Another version, a member left out, a member of the wrong type, and no JSON at all.
    for not in [
        text.replacen("\"zeff_run\": 1,", "\"zeff_run\": 2,", 1),
        text.replacen("  \"exit_code\": 1,\n", "", 1),
        text.replacen("\"exit_code\": 1,", "\"exit_code\": \"one\",", 1),
        text.replacen("  \"anonymous\": false,\n", "", 1),
        text.replacen("\"chosen\": false", "\"chosen\": 0", 1),
        text[..text.len() / 2].to_string(),
        "format = 0\n".to_string(),
        String::new(),
    ] {
        assert_ne!(not, text);
        assert_eq!(Record::read(&not), None, "{}", &not[..not.len().min(80)]);
    }
    // A record made before release 0.12.0 has no list of changes, and is one with none.
    assert!(record.changes.is_empty());
    let before = text.replacen("  \"changes\": [],\n", "", 1);
    assert_ne!(before, text);
    assert_eq!(Record::read(&before), Some(record.clone()));
    // A later engine may add a member, and may fill one kept for later.
    let more = text
        .replacen(
            "  \"zeff_run\": 1,\n",
            "  \"zeff_run\": 1,\n  \"added_later\": [1, 2],\n",
            1,
        )
        .replacen(
            "\"git\": null",
            "\"git\": {\"commit\": \"abc\", \"dirty\": false}",
            1,
        );
    let read = Record::read(&more).expect("still a record");
    assert_eq!(read.statements, record.statements);
    assert_eq!(
        read.reserved
            .iter()
            .find(|(name, _)| name == "git")
            .map(|(_, git)| git.get("commit")),
        Some(Some(&Json::text("abc")))
    );
}

/// A run the check refuses is a run: no statement ran, and the check's messages are kept
/// with the file and the line each points at.
#[test]
fn a_run_the_check_refuses_is_recorded() {
    let (fs, project) = a_project(Some(A_SUNDAY));
    let text = "let day = 3\nprint(day(today()))\nprint(no_such)\n";
    let (outcome, record) = recorded(&fs, &project, text);
    assert_eq!((outcome.exit_code, record.exit_code), (1, 1));
    assert!(record.statements.iter().all(|s| !s.ran && !s.failed));
    assert_eq!(record.statements.len(), 3);
    let said: Vec<_> = record
        .messages
        .iter()
        .map(|m| {
            (
                m.statement,
                m.file.as_deref(),
                m.line,
                m.code.as_str(),
                m.severity.as_str(),
            )
        })
        .collect();
    assert_eq!(
        said,
        [
            (None, Some("scripts/main.zeff"), Some(2), "W0101", "warning"),
            (None, Some("scripts/main.zeff"), Some(3), "Z0101", "error"),
        ],
        "{}",
        outcome.output.stderr
    );
    agrees_with_the_page(&record, &members_of_the_page());
}

/// A script that sets no seed and draws: the seed the engine chose is kept, at the statement
/// that first drew. (A script sets its seed once, Z0111: the record of the script that
/// touches every part holds a seed the script gave.)
#[test]
fn a_seed_the_engine_chose_is_kept() {
    let (fs, project) = a_project(Some(A_SUNDAY));
    let text = "let w = import(\"data/wages.csv\")\nlet some = w.sample(n: 2)\nlet others = w.sample(n: 2)\nprint(some.n_rows())\n";
    let (outcome, record) = recorded(&fs, &project, text);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let seeds: Vec<_> = record
        .seeds
        .iter()
        .map(|s| (s.statement, s.chosen))
        .collect();
    assert_eq!(seeds, [(2, true)]);
    // The note that says which seed was chosen names the same one.
    let chosen = record.seeds[0].seed;
    assert!(
        record
            .messages
            .iter()
            .any(|m| m.statement == Some(2) && m.message.contains(&format!("{chosen} was chosen"))),
        "{:?}",
        record.messages
    );
    let drew: Vec<usize> = record
        .statements
        .iter()
        .filter(|s| s.drew)
        .map(|s| s.index)
        .collect();
    assert_eq!(drew, [2, 3]);
}

/// The record of every section of the specification's sample script, whether the section
/// runs whole on the shipped data or stops at a file the tests do not have: each holds the
/// members the page gives and no other, and is read back as it was written.
#[test]
fn the_record_of_every_sample_agrees_with_the_published_page() {
    let script = include_str!("../../../docs/spec/zeff_samples.zeff");
    let starts: Vec<usize> = script
        .match_indices("\n// # ")
        .map(|(at, _)| at + 1)
        .filter(|at| script[*at + 5..].starts_with(|c: char| c.is_ascii_digit()))
        .collect();
    assert!(starts.len() >= 15, "{} sections", starts.len());
    let page = members_of_the_page();
    let (fs, project) = a_project(Some(A_SUNDAY));
    fs.add_file(
        "/p/data/card.csv",
        include_bytes!("../../../tests/reference/data/card.csv").as_slice(),
    );
    let mut whole = 0;
    let mut fits = 0;
    for (k, start) in starts.iter().enumerate() {
        let end = starts.get(k + 1).copied().unwrap_or(script.len());
        // The sections that run whole on the shipped data, as the tests of the result
        // schema run them.
        let text = script[*start..end]
            .replace("import(\"data/engagement.csv\")", "dataset(engagement)")
            .replace(
                "import(\"data/staff.csv\")",
                "dataset(staff).add(firm = site)",
            );
        let text = if text.starts_with("// # 10.") {
            format!("let wages = dataset(wages)\n{text}")
        } else {
            text
        };
        let (outcome, record) = recorded(&fs, &project, &text);
        agrees_with_the_page(&record, &page);
        assert_eq!(record.exit_code, outcome.exit_code);
        assert_eq!(
            record.statements.iter().filter(|s| s.ran).count(),
            outcome.output.statements.len(),
            "section {}",
            k + 1
        );
        whole += usize::from(outcome.exit_code == 0);
        fits += record.fits.len();
    }
    assert!(
        whole >= 4 && fits >= 4,
        "{whole} sections ran whole, {fits} fits"
    );
}

// ----- the names records are kept under -----

/// A record is kept in a folder of its own, called by the day and the time the run began;
/// runs within one second are numbered, and a run with no clock is undated.
#[test]
fn records_are_kept_under_the_day_and_the_time_of_the_run() {
    let (fs, project) = a_project(Some(A_SUNDAY));
    let (_, record) = recorded(&fs, &project, "print(1)\n");
    let mut first = record.clone();
    assert_eq!(
        keep(&fs, &project.root, &mut first).unwrap(),
        ".zeff/runs/2026-11-22T14-03-22"
    );
    assert_eq!(first.id, "2026-11-22T14-03-22");
    let mut second = record.clone();
    assert_eq!(
        keep(&fs, &project.root, &mut second).unwrap(),
        ".zeff/runs/2026-11-22T14-03-22-2"
    );
    let mut third = record.clone();
    keep(&fs, &project.root, &mut third).unwrap();
    assert_eq!(third.id, "2026-11-22T14-03-22-3");
    let (plain, plain_project) = a_project(None);
    let (_, undated) = recorded(&plain, &plain_project, "print(1)\n");
    let mut a = undated.clone();
    let mut b = undated.clone();
    assert_eq!(
        keep(&plain, &plain_project.root, &mut a).unwrap(),
        ".zeff/runs/undated"
    );
    assert_eq!(
        keep(&plain, &plain_project.root, &mut b).unwrap(),
        ".zeff/runs/undated-2"
    );
    // Each file holds its record, with its name.
    for id in [
        "2026-11-22T14-03-22",
        "2026-11-22T14-03-22-2",
        "2026-11-22T14-03-22-3",
    ] {
        let text = fs
            .read_to_string(&Path::new("/p/.zeff/runs").join(id).join(FILE))
            .unwrap();
        assert_eq!(Record::read(&text).expect("a record").id, id);
    }
}

// ----- records of both forms -----

/// A record as releases 0.9.0 and 0.10.0 wrote it.
fn provisional(engine: &str, on: &str, at: &str, calls: &[CallMade]) -> RunRecord {
    RunRecord {
        engine: engine.to_string(),
        build: "source".to_string(),
        on: Some(on.to_string()),
        at: Some(at.to_string()),
        script: "scripts/main.zeff".to_string(),
        exit_code: 0,
        calls: calls.to_vec(),
        read: vec!["data/wages.csv".to_string()],
        wrote: vec!["output/old.csv".to_string()],
    }
}

/// `zeff audit` reads the records of both forms, in the order of the runs, and finds in each
/// the call a known issue affects.
#[test]
fn audit_reads_the_records_of_both_forms() {
    let (fs, project) = a_project(Some(A_SUNDAY));
    let mad = CallMade {
        function: "mad".to_string(),
        package: "data".to_string(),
        options: Vec::new(),
    };
    // A run of 21 November 2026 on Zeff 0.6.0, as that day's record would be; one of the
    // day before; and a run of today's form, on 22 November, which says it was made on 0.6.0.
    keep_provisional(
        &fs,
        &project.root,
        &provisional(
            "0.6.0",
            "2026-11-21",
            "09:30:00",
            std::slice::from_ref(&mad),
        ),
    )
    .unwrap();
    keep_provisional(
        &fs,
        &project.root,
        &provisional("0.9.0", "2026-11-20", "09:30:00", &[]),
    )
    .unwrap();
    let (outcome, mut record) = recorded(
        &fs,
        &project,
        "print(import(\"data/wages.csv\").mad(wage))\n",
    );
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    record.engine.version = "0.6.0".to_string();
    keep(&fs, &project.root, &mut record).unwrap();
    // A folder that holds no record, and a file that is none, are passed over.
    fs.add_dir("/p/.zeff/runs/2026-11-23T00-00-00");
    fs.add_file("/p/.zeff/runs/notes.txt", "mine\n");
    let found = kept(&fs, &project.root);
    let names: Vec<&str> = found.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        [
            "20261120-093000.toml",
            "20261121-093000.toml",
            "2026-11-22T14-03-22",
        ]
    );
    // What the audit needs of the new record is what it holds.
    let read = &found[2].1;
    assert_eq!(
        (read.engine.as_str(), read.build.as_str(), read.exit_code),
        ("0.6.0", "source", 0)
    );
    assert_eq!(
        (read.on.as_deref(), read.at.as_deref(), read.script.as_str()),
        (Some("2026-11-22"), Some("14:03:22"), "scripts/main.zeff")
    );
    assert!(read.calls.contains(&mad), "{:?}", read.calls);
    assert_eq!(read.read, ["data/wages.csv"]);
    let records: Vec<RunRecord> = found.into_iter().map(|(_, record)| record).collect();
    let report = audit(&records, &known_issues::shipped(), zeff_engine::VERSION);
    assert_eq!(report.runs, 3);
    // Issue 1 (`mad`, corrected in 0.7.0) affects the two runs made on 0.6.0, one of each
    // form, and not the run on 0.9.0.
    let affected: Vec<_> = report
        .affected
        .iter()
        .filter(|affected| affected.issue == 1)
        .map(|affected| {
            (
                affected.function.as_str(),
                affected.runs,
                affected.first.as_deref(),
                affected.last.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        affected,
        [("mad", 2, Some("2026-11-21"), Some("2026-11-22"))],
        "{:?}",
        report.affected
    );
}

/// A file an earlier run wrote or read is named with that run from a record of either form,
/// and a file of a data root is no file a script writes.
#[test]
fn an_earlier_run_is_named_from_a_record_of_either_form() {
    let (fs, project) = a_project(Some(A_SUNDAY));
    keep_provisional(
        &fs,
        &project.root,
        &provisional("0.10.0", "2026-11-21", "09:30:00", &[]),
    )
    .unwrap();
    let (outcome, mut record) = recorded(
        &fs,
        &project,
        "let w = import(\"data/wages.csv\")\nlet more = import(\"lfs:more.csv\")\nw.save(\"output/new.csv\")\n",
    );
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    keep(&fs, &project.root, &mut record).unwrap();
    let texts = kept_texts(&fs, &project.root);
    assert_eq!(texts.len(), 2);
    let old = earlier(&texts, "output/old.csv");
    assert_eq!(
        (old.wrote_by.as_deref(), old.read_by),
        (
            Some("the run of `scripts/main.zeff` on 2026-11-21 at 09:30:00"),
            None
        )
    );
    let new = earlier(&texts, "output/new.csv");
    assert_eq!(
        (new.wrote_by.as_deref(), new.read_by),
        (
            Some("the run of `scripts/main.zeff` on 2026-11-22 at 14:03:22"),
            None
        )
    );
    // Each by its run's name too: a provisional record's file without its ending, and the
    // folder of a record of this release.
    let script = "scripts/main.zeff".to_string();
    assert_eq!(
        old.wrote,
        Some(("20261121-093000".to_string(), script.clone()))
    );
    assert_eq!(new.wrote, Some((record.id.clone(), script)));
    assert_eq!(record.id, "2026-11-22T14-03-22");
    // The later of the runs that read a file is the one named.
    assert_eq!(
        earlier(&texts, "data/wages.csv").read_by.as_deref(),
        Some("the run of `scripts/main.zeff` on 2026-11-22 at 14:03:22")
    );
    let root = earlier(&texts, "lfs:more.csv");
    assert_eq!((root.read_by, root.wrote_by), (None, None));
    // A later run that reads the file the new record's run wrote is warned with that run
    // (W0704), as it was from a provisional record.
    let later = run_script_with(
        &fs,
        &project,
        "scripts/other.zeff",
        "print(import(\"output/new.csv\").n_rows())\n",
        &RunOptions::default(),
    );
    assert!(
        later.output.stderr.contains(
            "warning[W0704]: `output/new.csv` was written by an earlier run, the run of `scripts/main.zeff` on 2026-11-22 at 14:03:22"
        ),
        "{}",
        later.output.stderr
    );
}

// ----- the hash of each statement's result (step 28b) -----

/// The hash of a value as a record names it.
fn hash_of_value(value: &Value) -> Option<String> {
    Some(format!(
        "blake3:{}",
        zeff_engine::result_schema::hash(value).expect("a value of the schema")
    ))
}

/// The result of each statement of `record`, in order.
fn results(record: &Record) -> Vec<Option<String>> {
    record
        .statements
        .iter()
        .map(|statement| statement.result.clone())
        .collect()
}

/// The result of a statement is the hash of the value a `let` binds or an expression gives,
/// and of what a statement that gives nothing printed: the value, or the list of the values
/// where they are several. A statement that gives and prints nothing has none.
#[test]
fn each_statement_has_the_hash_of_its_result() {
    let (fs, project) = a_project(None);
    let script = "let a = 2.5\nlet b = [1.5, 3.0]\nprint(1.5)\nprint(\"a\", 2)\nfor k in [1, 2] {\n    print(k * 1.5)\n}\nlet t = true\nb\nlet w = import(\"data/wages.csv\")\nw.save(\"w.csv\")\nseed(3)\n";
    let (outcome, record) = recorded(&fs, &project, script);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let pair = Value::List(vec![Value::Float(1.5), Value::Float(3.0)]);
    let expected = [
        hash_of_value(&Value::Float(2.5)),
        hash_of_value(&pair),
        hash_of_value(&Value::Float(1.5)),
        hash_of_value(&Value::List(vec![
            Value::Str("a".to_string()),
            Value::Int(2),
        ])),
        hash_of_value(&pair),
        hash_of_value(&Value::Bool(true)),
        hash_of_value(&pair),
    ];
    let found = results(&record);
    assert_eq!(found[..7], expected);
    // A frame has a hash, of 64 hexadecimal digits under the algorithm's name, and the
    // statements that give nothing and print nothing have none.
    let frame = found[7].as_deref().expect("the frame's hash");
    assert_eq!(frame.len(), "blake3:".len() + 64);
    assert!(
        frame["blake3:".len()..]
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    );
    assert_eq!(found[8..], [None, None]);
    // The record's file names them, and they are read back.
    let text = record.text();
    assert!(text.contains(&format!("\"result\": \"{frame}\"")), "{text}");
    assert_eq!(results(&Record::read(&text).expect("read back")), found);
}

/// A statement that failed, and one that did not run, have no result. A value printed
/// again has the hash it had when it was bound.
#[test]
fn a_statement_that_failed_or_did_not_run_has_no_result() {
    let (fs, project) = a_project(Some(A_SUNDAY));
    let (outcome, record) = recorded(&fs, &project, SCRIPT);
    assert_eq!(outcome.exit_code, 1);
    let found = results(&record);
    let has: Vec<bool> = found.iter().map(Option::is_some).collect();
    // seed; w; more; fit; print(fit); print(fit.vif()); res; some; stamp; moment; a file
    // saved; the loop that prints; the assert that fails; the statement after it.
    assert_eq!(
        has,
        [
            false, true, true, true, true, true, true, true, true, true, false, true, false, false
        ]
    );
    assert_eq!(found[4], found[3], "`print(fit)` and `let fit`");
    let distinct: BTreeSet<&Option<String>> = found.iter().filter(|r| r.is_some()).collect();
    assert_eq!(distinct.len(), 9);
}

/// A second run of the same script on the same files gives every statement the same hash. A
/// changed value in a data file changes the hash of each statement that reads the frame, and
/// of no other.
#[test]
fn the_hashes_are_the_same_on_a_second_run_and_change_with_the_data() {
    let (fs, project) = a_project(Some(A_SUNDAY));
    let (_, first) = recorded(&fs, &project, SCRIPT);
    let (_, second) = recorded(&fs, &project, SCRIPT);
    assert_eq!(results(&second), results(&first));
    assert_eq!(second.text(), first.text());
    // Another project with one wage changed, 10.5 to 10.25.
    let (other_fs, other_project) = a_project(Some(A_SUNDAY));
    other_fs.add_file("/p/data/wages.csv", WAGES.replacen("10.5", "10.25", 1));
    let (_, other) = recorded(&other_fs, &other_project, SCRIPT);
    let changed: Vec<usize> = results(&first)
        .iter()
        .zip(results(&other))
        .enumerate()
        .filter(|(_, (one, two))| *one != two)
        .map(|(at, _)| at + 1)
        .collect();
    // The frame, the fit and its print, its residuals, the draw from the frame and the
    // loop that prints its mean. Not the variance inflation factors, which the wage has no
    // part in, nor the other file's frame, nor the clock.
    assert_eq!(changed, [2, 4, 5, 7, 8, 12]);
}

/// A frame is hashed once, however many statements give it: bound again, printed, given as
/// an expression. The bytes made are those of one file. A frame bound to another name is
/// another result, since a frame is printed under its name, with the same table.
#[test]
fn a_frame_given_again_is_not_hashed_again() {
    let (fs, project) = a_project(None);
    let once = "let w = import(\"data/wages.csv\")\n";
    let (first, record) = recorded(&fs, &project, once);
    let frame = results(&record)[0].clone();
    let bytes = first.output.hashed_bytes;
    assert!(frame.is_some() && bytes > 500, "{bytes}");
    let often = "let w = import(\"data/wages.csv\")\nlet v = w\nprint(w)\nw\nprint(v)\n";
    let (again, record) = recorded(&fs, &project, often);
    assert_eq!(again.exit_code, 0, "{}", again.output.stderr);
    let found = results(&record);
    assert_eq!(
        [&found[0], &found[2], &found[3]],
        [&frame, &frame, &frame],
        "`w`, each time"
    );
    assert!(found[1].is_some() && found[1] != frame, "`let v = w`");
    assert_eq!(found[4], found[1], "`print(v)`");
    assert_eq!(again.output.hashed_bytes, bytes);
    // A frame made from it is another, and is hashed.
    let (more, record) = recorded(
        &fs,
        &project,
        "let w = import(\"data/wages.csv\")\nlet part = w.select([id, wage])\n",
    );
    assert_eq!(more.exit_code, 0, "{}", more.output.stderr);
    assert_ne!(results(&record)[1], results(&record)[0]);
    assert!(more.output.hashed_bytes > bytes);
    // A run that keeps no record takes no hash.
    let plain = run_script_with(
        &fs,
        &project,
        "scripts/main.zeff",
        often,
        &RunOptions::default(),
    );
    assert_eq!(plain.output.hashed_bytes, 0);
    assert!(plain.output.statements.iter().all(|s| s.hash.is_none()));
}

// ----- each pass, and partial runs (step 29) -----

/// The loops of each statement that ran one, as the record writes them: the statement's
/// place and its `loops`.
fn loops_of(record: &Record) -> String {
    let json = record.json();
    let statements = json
        .get("statements")
        .and_then(Json::as_array)
        .expect("statements");
    Json::Array(
        statements
            .iter()
            .filter(|statement| {
                statement
                    .get("loops")
                    .and_then(Json::as_array)
                    .is_some_and(|loops| !loops.is_empty())
            })
            .map(|statement| {
                Json::object(vec![
                    ("index", statement.get("index").expect("index").clone()),
                    ("loops", statement.get("loops").expect("loops").clone()),
                ])
            })
            .collect(),
    )
    .write()
}

/// A loop over a frame, a list made by `[for ...]`, a loop that leaves passes early, and
/// `iterate`: each pass with what the loop variable held, the rows each `let` of the body
/// kept, the value a pass of `[for ...]` gave, how the pass ended and what it said; each
/// state of `iterate` and what `done` gave. The clock stands still, so each pass took no time.
#[test]
fn each_pass_of_a_loop_is_in_the_record() {
    let (fs, project) = a_project(Some(A_SUNDAY));
    let text = r#"let w = import("data/wages.csv")
for cut in [10, 14, 99] {
    let kept = w.where(educ > cut)
    let hours = kept.select(hours)
    print(n_rows(kept))
}
let means = [for y in vars(wage, educ) { w.mean(y) }]
for k in [1, 2, 3] {
    if k == 2 { continue }
    if k == 3 { break }
    print(k)
}
/// Newton's step for the square root of `a`.
fn newton(s: Record, a: Float) -> Record { {x: (s.x + a / s.x) / 2} }
/// Whether two states are as good as equal.
fn close(old: Record, new: Record) -> Bool { abs(new.x - old.x) < 1e-12 }
let root = iterate(start: {x: 1.0}, step: newton, args: {a: 2.0}, done: close)
"#;
    let (outcome, record) = recorded(&fs, &project, text);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    insta::assert_snapshot!("passes", loops_of(&record));
    // Read back as written.
    assert_eq!(Record::read(&record.text()).as_ref(), Some(&record));
}

/// A statement prints one line for each kind of warning or note it raised (open decision #420,
/// point 6; release 0.12.0, step 7), and the record keeps every message the statement raised,
/// each as it was raised, with the pass that raised it. A note inside a project function is
/// kept too, with the function. The record still has the form its page gives.
#[test]
fn the_record_keeps_every_message_a_statement_printed_as_one_line() {
    let (fs, project) = a_project(Some(A_SUNDAY));
    let text = r#"let d = frame(x = [1.0, NA, 3.0, NA, 5.0, NA, 7.0, 8.0])
let m = [for k in [2, 4, 6, 8] { d.head(k).sample(n: 2, seed: k).n_rows() + d.head(k).mean(x) }]
/// The mean of the first rows of a sample.
fn part(d: Frame, k: Int) -> Float { d.sample(n: 8, seed: k).head(k).mean(x) }
let p = [for k in [2, 4, 6] { part(d, k) }]
"#;
    let (outcome, record) = recorded(&fs, &project, text);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let printed: Vec<&str> = outcome.output.stderr.lines().collect();
    assert_eq!(
        printed[..2],
        [
            "note: 2 of 2 to 8 rows sampled with seed 2 to 8, 4 times (line 2)",
            "warning[W0201]: 1 to 3 rows with NA in x were skipped, 4 times in 4 passes (line 2)",
        ],
        "{}",
        outcome.output.stderr
    );
    let of = |statement: usize| -> Vec<(&str, &str, Option<&str>)> {
        record
            .messages
            .iter()
            .filter(|m| m.statement == Some(statement))
            .map(|m| (m.severity.as_str(), m.message.as_str(), m.inside.as_deref()))
            .collect()
    };
    assert_eq!(
        of(2),
        [
            ("note", "2 of 2 rows sampled with seed 2", None),
            ("warning", "1 row with NA in x was skipped", None),
            ("note", "2 of 4 rows sampled with seed 4", None),
            ("warning", "2 rows with NA in x were skipped", None),
            ("note", "2 of 6 rows sampled with seed 6", None),
            (
                "warning",
                "3 rows with NA in x were skipped, in 2 of 4 passes",
                None
            ),
            ("note", "2 of 8 rows sampled with seed 8", None),
        ]
    );
    // The function's notes are in the record with the function and were not printed; its
    // warnings were printed, as lines of the statement that called it.
    let inside = of(3);
    let notes: Vec<_> = inside.iter().filter(|m| m.2 == Some("part")).collect();
    assert_eq!(notes.len(), 3, "{inside:?}");
    assert!(
        notes
            .iter()
            .all(|m| m.0 == "note" && m.1.starts_with("8 of 8 rows sampled with seed ")),
        "{inside:?}"
    );
    assert!(
        !printed[2..].iter().any(|l| l.contains("sampled")),
        "{}",
        outcome.output.stderr
    );
    // Each pass keeps what it said, and the record has the form of its page and is read
    // back as written.
    insta::assert_snapshot!("passes_of_one_line", loops_of(&record));
    let met = agrees_with_the_page(&record, &members_of_the_page());
    assert!(
        met.iter()
            .any(|path| path == "statements.loops.kept.messages"),
        "{met:?}"
    );
}

/// A pass that fails ends the loop and the run: it is kept with its error, and the passes
/// before it with theirs. A loop inside a pass, or inside a function of the project, is part
/// of that pass or of that call and has no record of its own.
#[test]
fn a_failed_pass_and_loops_within_loops() {
    let (fs, project) = a_project(Some(A_SUNDAY));
    let text = r#"let w = import("data/wages.csv")
/// The mean wage, times each of two.
fn twice(data: Frame) -> List { [for k in [1, 2] { data.mean(wage) * k }] }
let t = twice(w)
for a in [1, 2] {
    for b in [3, 4] {
        print(a * b)
    }
}
for k in [2, 1, 0] {
    assert(k > 0, "k is positive")
}
"#;
    let (outcome, record) = recorded(&fs, &project, text);
    assert_eq!(outcome.exit_code, 1);
    insta::assert_snapshot!("passes_failed", loops_of(&record));
    let loops: Vec<usize> = record.statements.iter().map(|s| s.loops.len()).collect();
    assert_eq!(loops, [0, 0, 1, 1]);
    let failed = &record.statements[3].loops[0];
    assert_eq!((failed.passes, failed.kept.len()), (3, 3));
    assert_eq!(failed.kept[2].ended, "failed");
    assert_eq!(failed.kept[2].messages.len(), 1);
    assert_eq!(failed.kept[2].messages[0].severity, "error");
}

/// However many passes a loop makes, the record keeps at most 300: the first 100, the last
/// 100, and up to 100 between that failed, warned or kept no rows, with the count of those
/// left out. A loop of 200 passes or fewer is kept whole.
#[test]
fn a_long_loop_is_kept_in_part() {
    let (fs, project) = a_project(Some(A_SUNDAY));
    let text = r#"let w = import("data/wages.csv")
for i in 1..20000 {
    let kept = if i == 2500 || i == 7000 { w.where(educ > 99) } else { w }
}
for i in 1..200 {
    let kept = w
}
"#;
    let (outcome, record) = recorded(&fs, &project, text);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let long = &record.statements[1].loops[0];
    let kept: Vec<u64> = long.kept.iter().map(|pass| pass.pass).collect();
    let mut expected: Vec<u64> = (1..=100).collect();
    expected.extend([2500, 7000]);
    expected.extend(19901..=20000);
    assert_eq!((long.passes, kept), (20000, expected));
    let whole = &record.statements[2].loops[0];
    assert_eq!((whole.passes, whole.kept.len()), (200, 200));
    // A record does not grow with the passes: twice as many give the same size, but for
    // the digits of the passes' numbers.
    let (_, twice) = recorded(&fs, &project, &text.replacen("1..20000", "1..40000", 1));
    let (size, twice) = (record.text().len(), twice.text().len());
    assert!(twice.abs_diff(size) < 1_000, "{size} and {twice} bytes");
    assert!(size < 300_000, "{size} bytes");
    let json = record.json();
    let omitted = json
        .get("statements")
        .and_then(Json::as_array)
        .and_then(|statements| statements[1].get("loops"))
        .and_then(Json::as_array)
        .and_then(|loops| loops[0].get("omitted"))
        .and_then(Json::as_count);
    assert_eq!(omitted, Some(20000 - 202));
}

/// A partial run runs the statements asked for with what they need: the statements whose
/// bindings they read, a seed set before them, and every statement before them that draws,
/// so that each draw is the one a run of the whole script makes. The others are left out and
/// the record says which were asked.
#[test]
fn a_partial_run_runs_what_it_needs_and_draws_the_same() {
    let (fs, project) = a_project(Some(A_SUNDAY));
    let text = r#"seed(3)
let w = import("data/wages.csv")
let one = w.sample(n: 2)
let m = w.mean(wage)
let second = w.sample(n: 2)
print(second)
"#;
    let registry = zeff_engine::registry::registry().expect("the registry builds");
    let run = |asked: Option<Vec<usize>>| {
        let options = RunOptions {
            hash_results: true,
            statements: asked,
            ..RunOptions::default()
        };
        let outcome = run_script_with(&fs, &project, "scripts/main.zeff", text, &options);
        let record = Record::of(
            &fs,
            &project,
            "scripts/main.zeff",
            text,
            &outcome,
            &options,
            build(),
            registry,
        );
        (outcome, record)
    };
    let (_, whole) = run(None);
    let (outcome, part) = run(Some(vec![6]));
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let ran: Vec<bool> = part.statements.iter().map(|s| s.ran).collect();
    assert_eq!(ran, [true, true, true, false, true, true]);
    assert_eq!(part.asked, Some(vec![6]));
    assert_eq!(whole.asked, None);
    // The second draw is the one the whole script makes.
    assert_eq!(part.statements[4].result, whole.statements[4].result);
    assert!(part.statements[4].result.is_some());
    assert_eq!(part.statements[5].printed, whole.statements[5].printed);
    // A statement left out has nothing of a run.
    let left_out = &part.statements[3];
    assert_eq!(
        (&left_out.ty, &left_out.result, left_out.duration_us),
        (&None, &None, None)
    );
    // A statement that draws nothing needs no draw before it; one asked twice, or out of
    // the script, is asked once or not at all.
    let (_, mean_only) = run(Some(vec![4, 4, 99]));
    let ran: Vec<bool> = mean_only.statements.iter().map(|s| s.ran).collect();
    assert_eq!(ran, [true, true, false, true, false, false]);
    assert_eq!(mean_only.asked, Some(vec![4]));
    assert_eq!(Record::read(&mean_only.text()).as_ref(), Some(&mean_only));
    let json = mean_only.json();
    insta::assert_snapshot!("partial_asked", json.get("asked").expect("asked").write());
}
