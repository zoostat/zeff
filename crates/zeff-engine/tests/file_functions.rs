//! A function that looks at the files, or changes them, inside a run (release 0.12.0, step
//! 13a; open decision #393, point 2; Engine and Project Specification, section 8.3, point 4).
//!
//! The functions of the decision are catalogued at later steps of the release. Until then
//! the engine's side is tried through functions this test registers, which only pass their
//! arguments on to the engine: a count of what a folder holds, whether a path is there, and
//! a copy. A statement that calls one of them is run again at every run and never taken from
//! the result cache, since the folders as they stood are in no statement's key.
//!
//! Step 13b: each change is a line of the run's record (open decision #393, point 3). The
//! fixtures gain a move, a removal and the making of a folder, and the record is read by
//! `zeff runs show`, `zeff runs diff`, the replication package and `zeff verify`.

use std::path::Path;
use std::sync::OnceLock;
use zeff_core::runtime::{Args, CallContext, Fail, FileChange, Function, Written};
use zeff_core::value::Value;
use zeff_engine::VERSION;
use zeff_engine::fixture::catalogue_with;
use zeff_engine::fs::{FileSystem, MemoryFileSystem};
use zeff_engine::project::Project;
use zeff_engine::registry::{self, Bodies, Built};
use zeff_engine::replication::{Data, Messages, package, write};
use zeff_engine::result_schema::json::Json;
use zeff_engine::run::{Outcome, ResultUse, RunOptions, run_script_in};
use zeff_engine::run_record::{Build, Record, keep};
use zeff_engine::runs_diff::{diff_text, pair};
use zeff_engine::runs_read::{all, show_text};
use zeff_engine::verify::{Asked, Checked, Report, Verdict, verify_with};
use zeff_registry::{FunctionSpec, ParamSpec};

const COUNT: &str = "# fixture_count

## Summary
Count what a folder holds, as a fixture

## Description
Gives the number of files and folders in a folder of the project, at every depth: the
fixture of a function that lists the files.

## Arguments
- path: The folder.

## Value
The count.

## See also
abs

## Examples
// The folder of the data holds one file.
> fixture_count(\"data\")
1
";

const THERE: &str = "# fixture_there

## Summary
Say whether a path is there, as a fixture

## Description
Gives `true` where a file or a folder is at the path: the fixture of a function that asks
whether a path is there.

## Arguments
- path: The path.

## Value
`true` or `false`.

## See also
abs

## Examples
// The folder of the data is there.
> fixture_there(\"data\")
true
";

const COPY: &str = "# fixture_copy

## Summary
Copy a file, as a fixture

## Description
Copies a file to a path where scripts write, in place of a file that is there: the fixture
of a function that changes the files.

## Arguments
- from: The file.
- to: The path of the copy.

## Value
The text `copied`.

## See also
abs

## Examples
// A copy of the wages among the output.
> fixture_copy(\"data/wages.csv\", \"output/wages.csv\")
copied
";

const MOVE: &str = "# fixture_move

## Summary
Move a file or a folder, as a fixture

## Description
Moves a file or a folder to a path where scripts write, in place of a file that is there:
the fixture of a function that moves.

## Arguments
- from: The file or the folder.
- to: Its new path.

## Value
The text `moved`.

## See also
abs

## Examples
// A copy of the wages among the output.
> fixture_copy(\"data/wages.csv\", \"output/wages.csv\")
copied
// The copy under another name.
> fixture_move(\"output/wages.csv\", \"output/pay.csv\")
moved
";

const REMOVE: &str = "# fixture_remove

## Summary
Remove a file or a folder, as a fixture

## Description
Removes a file, or a folder with everything it holds, where scripts write: the fixture of a
function that removes.

## Arguments
- path: The file or the folder.

## Value
The text `removed`.

## See also
abs

## Examples
// A copy of the wages among the output.
> fixture_copy(\"data/wages.csv\", \"output/wages.csv\")
copied
// The copy is taken away.
> fixture_remove(\"output/wages.csv\")
removed
";

const MAKE: &str = "# fixture_make

## Summary
Make a folder, as a fixture

## Description
Makes a folder where scripts write, and is content where the folder is there: the fixture
of a function that makes a folder.

## Arguments
- path: The folder.

## Value
The text `made`.

## See also
abs

## Examples
// A folder for the tables.
> fixture_make(\"output/tables\")
made
";

fn text(args: &Args, i: usize) -> &str {
    match args.get(i) {
        Some(Value::Str(text)) => text,
        other => panic!("a text was expected, and {other:?} came"),
    }
}

fn count(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    let listed = ctx
        .files
        .list(text(&args, 0), true, ctx.span_of(0), ctx.script)?;
    Ok(Value::Int(listed.len() as i64))
}

fn there(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    ctx.files
        .exists(text(&args, 0), ctx.span_of(0), ctx.script)
        .map(Value::Bool)
}

fn copy(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    let change = FileChange::Copy {
        from: Written {
            path: text(&args, 0),
            span: ctx.span_of(0),
        },
        to: Written {
            path: text(&args, 1),
            span: ctx.span_of(1),
        },
        replace: true,
    };
    ctx.files.change(change, ctx.script)?;
    Ok(Value::Str("copied".to_string()))
}

fn moved(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    let change = FileChange::Move {
        from: Written {
            path: text(&args, 0),
            span: ctx.span_of(0),
        },
        to: Written {
            path: text(&args, 1),
            span: ctx.span_of(1),
        },
        replace: true,
    };
    ctx.files.change(change, ctx.script)?;
    Ok(Value::Str("moved".to_string()))
}

fn removed(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    let change = FileChange::Remove {
        path: Written {
            path: text(&args, 0),
            span: ctx.span_of(0),
        },
        recursive: true,
    };
    ctx.files.change(change, ctx.script)?;
    Ok(Value::Str("removed".to_string()))
}

fn made(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    let change = FileChange::MakeFolder {
        path: Written {
            path: text(&args, 0),
            span: ctx.span_of(0),
        },
    };
    ctx.files.change(change, ctx.script)?;
    Ok(Value::Str("made".to_string()))
}

fn fixtures() -> Vec<Function> {
    let spec = |name, params, returns, help| FunctionSpec {
        name,
        package: "core",
        method: false,
        params,
        rest: None,
        returns,
        diagnostics: Vec::new(),
        help,
        accuracy: None,
    };
    vec![
        Function {
            spec: spec(
                "fixture_count",
                vec![ParamSpec::required("path", "Str")],
                "Int",
                COUNT,
            ),
            body: count,
        },
        Function {
            spec: spec(
                "fixture_there",
                vec![ParamSpec::required("path", "Str")],
                "Bool",
                THERE,
            ),
            body: there,
        },
        Function {
            spec: spec(
                "fixture_copy",
                vec![
                    ParamSpec::required("from", "Str"),
                    ParamSpec::required("to", "Str"),
                ],
                "Str",
                COPY,
            ),
            body: copy,
        },
        Function {
            spec: spec(
                "fixture_move",
                vec![
                    ParamSpec::required("from", "Str"),
                    ParamSpec::required("to", "Str"),
                ],
                "Str",
                MOVE,
            ),
            body: moved,
        },
        Function {
            spec: spec(
                "fixture_remove",
                vec![ParamSpec::required("path", "Str")],
                "Str",
                REMOVE,
            ),
            body: removed,
        },
        Function {
            spec: spec(
                "fixture_make",
                vec![ParamSpec::required("path", "Str")],
                "Str",
                MAKE,
            ),
            body: made,
        },
    ]
}

fn row(id: u32, name: &str, usage: &str) -> String {
    format!(
        "{id},{name},core,0,1,Maths,function,\"{usage}\",Look at the files (a fixture of the engine's tests),None,general,0.12.0,planned,exact,Rust,a fixture of the tests; not shipped"
    )
}

/// The engine with the fixtures: its registry, and the bodies with theirs among them.
fn built() -> &'static (Built, Bodies) {
    static BUILT: OnceLock<(Built, Bodies)> = OnceLock::new();
    BUILT.get_or_init(|| {
        let mut functions = registry::functions();
        functions.extend(fixtures());
        let built = registry::build(
            &functions,
            &registry::zeff_sources(),
            catalogue_with(&[
                &row(9031, "fixture_count", "fixture_count(path)"),
                &row(9032, "fixture_there", "fixture_there(path)"),
                &row(9033, "fixture_copy", "fixture_copy(from, to)"),
                &row(9034, "fixture_move", "fixture_move(from, to)"),
                &row(9035, "fixture_remove", "fixture_remove(path)"),
                &row(9036, "fixture_make", "fixture_make(path)"),
            ]),
            zeff_datasets::dataset_specs(),
        )
        .unwrap_or_else(|errors| {
            let text: Vec<String> = errors.iter().map(ToString::to_string).collect();
            panic!("the fixtures do not build:\n{}", text.join("\n"))
        });
        let mut bodies: Bodies = registry::bodies().clone();
        for f in fixtures() {
            bodies.insert(
                (
                    f.spec.package.to_string(),
                    f.spec.name.to_string(),
                    f.spec.on().to_string(),
                ),
                f.body,
            );
        }
        (built, bodies)
    })
}

/// A project in memory that stands from one run to the next, with its cache of results.
fn project(fs: &MemoryFileSystem) -> Project {
    fs.add_file(
        "/p/zeff.toml",
        format!("[project]\nname = \"p\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\n"),
    );
    fs.add_file("/p/data/wages.csv", "id,wage\n1,23.4\n2,19.0\n");
    // 22 November 2026, 14:03:22, as the clock gives it.
    fs.set_clock(1_795_356_202_000_000);
    Project::open(fs, Path::new("/p")).expect("the project opens")
}

/// A run that keeps every result it may and takes what is kept.
fn run(fs: &MemoryFileSystem, project: &Project, script: &str) -> Outcome {
    let (built, bodies) = built();
    let options = RunOptions {
        hash_results: true,
        results: Some(ResultUse {
            fresh: false,
            from_us: 0,
        }),
        ..RunOptions::default()
    };
    let outcome = run_script_in(
        fs,
        project,
        "scripts/main.zeff",
        script,
        &options,
        &built.registry,
        bodies,
        &built.zeff,
    );
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    outcome
}

/// Which statements of a run took their result from the cache, as a row of `c` and `.`.
fn cached(outcome: &Outcome) -> String {
    outcome
        .output
        .statements
        .iter()
        .map(|statement| if statement.cached { 'c' } else { '.' })
        .collect()
}

const SCRIPT: &str = "print(1 + 1)\n\
print(fixture_count(\"data\"))\n\
print(fixture_there(\"data/more.csv\"))\n\
print(fixture_copy(\"data/wages.csv\", \"output/wages.csv\"))\n\
print(2 + 2)\n";

#[test]
fn a_statement_that_looks_at_the_files_or_changes_them_is_run_at_every_run() {
    let fs = MemoryFileSystem::new();
    let project = project(&fs);
    let first = run(&fs, &project, SCRIPT);
    assert_eq!(cached(&first), ".....");
    assert_eq!(first.output.stdout, "2\n1\nfalse\ncopied\n4\n");
    assert_eq!(first.output.files_written, ["output/wages.csv"]);
    // Nothing changed: the sums are taken from the cache, and the three that look at the
    // files or change them are run.
    let second = run(&fs, &project, SCRIPT);
    assert_eq!(cached(&second), "c...c");
    assert_eq!(second.output.stdout, first.output.stdout);
    assert_eq!(second.output.files_written, ["output/wages.csv"]);
    // A file arrives, and the copy is taken away: the third run sees the one and makes the
    // other again, with no word of the script changed.
    fs.add_file("/p/data/more.csv", "a\n1\n");
    fs.remove_file(Path::new("/p/output/wages.csv")).unwrap();
    let third = run(&fs, &project, SCRIPT);
    assert_eq!(cached(&third), "c...c");
    assert_eq!(third.output.stdout, "2\n2\ntrue\ncopied\n4\n");
    assert!(fs.is_file(Path::new("/p/output/wages.csv")));
    // The copy read its source, which the run records as a file read.
    assert_eq!(third.output.files_read, ["data/wages.csv"]);
}

/// A refusal of the engine reaches the script as the function's own, at the argument.
#[test]
fn a_refusal_is_shown_at_the_argument() {
    let fs = MemoryFileSystem::new();
    let project = project(&fs);
    let (built, bodies) = built();
    let outcome = run_script_in(
        &fs,
        &project,
        "scripts/main.zeff",
        "fixture_copy(\"data/wages.csv\", \"data/copy.csv\")\n",
        &RunOptions::default(),
        &built.registry,
        bodies,
        &built.zeff,
    );
    assert_eq!(outcome.exit_code, 1);
    insta::assert_snapshot!("a_refusal_at_the_argument", outcome.output.stderr);
    assert!(!fs.is_file(Path::new("/p/data/copy.csv")));
}

const MINUTE: i64 = 60_000_000;
const DAY: i64 = 86_400_000_000;
const TIDY: &str = "scripts/tidy.zeff";
/// A script that clears away what its last run left and makes it again.
const TIDY_TEXT: &str = "if fixture_there(\"output/tables\") { fixture_remove(\"output/tables\") }\n\
fixture_make(\"output/tables\")\n\
fixture_copy(\"data/wages.csv\", \"output/tables/wages.csv\")\n\
fixture_copy(\"data/wages.csv\", \"output/spare.csv\")\n\
fixture_move(\"output/spare.csv\", \"output/tables/second.csv\")\n\
fixture_copy(\"zeff:sleep.csv\", \"output/latest.csv\")\n\
fixture_make(\"output/tables\")\n\
print(import(\"output/tables/second.csv\").mean(wage))\n";

/// A whole run of `script` with its record and the manifest kept, as `zeff run` keeps
/// them; the clock then goes on a minute.
fn recorded(fs: &MemoryFileSystem, script: &str, text: &str) -> (Outcome, Record) {
    fs.add_file(Path::new("/p").join(script), text);
    let project = Project::open(fs, Path::new("/p")).expect("the project opens");
    let (built, bodies) = built();
    let options = RunOptions {
        hash_results: true,
        ..RunOptions::default()
    };
    let outcome = run_script_in(
        fs,
        &project,
        script,
        text,
        &options,
        &built.registry,
        bodies,
        &built.zeff,
    );
    let (mut record, _) = Record::with_facts(
        fs,
        &project,
        script,
        text,
        &outcome,
        &options,
        Build::plain("source"),
        &built.registry,
    );
    keep(fs, &project.root, &mut record).expect("the record is kept");
    zeff_engine::data_manifest::keep(fs, &project, &record).expect("the manifest");
    let now = fs.now().expect("the clock is set");
    fs.set_clock(now + MINUTE);
    (outcome, record)
}

/// The changes of a record, a line to each, with the first digits of each hash.
fn changes_of(record: &Record) -> String {
    let short = |hash: &Option<String>| match hash {
        Some(hash) => hash[..19].to_string(),
        None => "-".to_string(),
    };
    record
        .changes
        .iter()
        .map(|change| {
            format!(
                "{} {}{} | before {} | after {}{}\n",
                change.what,
                change.path,
                change
                    .to
                    .as_ref()
                    .map_or(String::new(), |to| format!(" -> {to}")),
                short(&change.before),
                short(&change.after),
                if change.earlier { " | earlier" } else { "" },
            )
        })
        .collect()
}

/// What `zeff runs show` says of the changes of the run `id`.
fn shown(fs: &MemoryFileSystem, id: &str) -> String {
    let runs = all(fs, Path::new("/p"));
    let run = runs.iter().find(|run| run.name == id).expect("the run");
    let text = show_text(run, None);
    let from = text.find("\nchanged (").expect("the changes are shown");
    let rest = &text[from + 1..];
    rest[..rest.find("\n\n").unwrap_or(rest.len())].to_string()
}

/// What `zeff runs diff` says of the two runs.
fn differing(fs: &MemoryFileSystem, first: &str, second: &str) -> String {
    let runs = all(fs, Path::new("/p"));
    let (a, b) = pair(&runs, &[first, second]).expect("the two runs");
    diff_text(a, b)
}

/// The members the record's page gives a line of `changes`.
fn members_of_a_change() -> Vec<String> {
    let page = include_str!("../../../docs/spec/zeff_run_record.md");
    let from = page
        .find("*Members of `changes`.*")
        .expect("the page has the table");
    page[from..]
        .lines()
        .skip(4)
        .map_while(|row| row.strip_prefix("| `"))
        .map(|cell| cell.split('`').next().expect("a name").to_string())
        .collect()
}

/// Each change a script makes is a line of its run's record, as the record's page has it;
/// a second run, which clears away what the first left, is the first run again to `zeff
/// runs diff`; and `zeff runs show` says every line.
#[test]
fn each_change_is_a_line_of_the_record() {
    let fs = MemoryFileSystem::new();
    project(&fs);
    let (first_run, first) = recorded(&fs, TIDY, TIDY_TEXT);
    assert_eq!(first_run.exit_code, 0, "{}", first_run.output.stderr);
    let (second_run, second) = recorded(&fs, TIDY, TIDY_TEXT);
    assert_eq!(second_run.exit_code, 0, "{}", second_run.output.stderr);
    assert_eq!(first_run.output.stdout, second_run.output.stdout);
    // The lines are written with the members of the page, in its order, and read back.
    let json = first.json();
    let lines = json
        .get("changes")
        .and_then(Json::as_array)
        .expect("a list");
    assert_eq!(lines.len(), first.changes.len());
    for line in lines {
        let Json::Object(members) = line else {
            panic!("a line of `changes` is an object");
        };
        let names: Vec<String> = members.iter().map(|(name, _)| name.clone()).collect();
        assert_eq!(names, members_of_a_change());
    }
    for record in [&first, &second] {
        assert_eq!(Record::read(&record.text()).as_ref(), Some(record));
    }
    // A file moved away is no longer among the files the run wrote.
    let wrote: Vec<&str> = first.wrote.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(
        wrote,
        [
            "output/tables/wages.csv",
            "output/tables/second.csv",
            "output/latest.csv"
        ]
    );
    let all = format!(
        "===== the first run, from nothing\n{}\n{}\n\n===== the second run\n{}\n{}\n\n===== the two runs compared\n{}",
        changes_of(&first),
        shown(&fs, &first.id),
        changes_of(&second),
        shown(&fs, &second.id),
        differing(&fs, &first.id, &second.id),
    );
    insta::assert_snapshot!("each_change_in_the_record", all);
}

/// Two runs that did other things to the files are said to differ, a sentence to each.
#[test]
fn two_runs_that_changed_other_files_differ() {
    let fs = MemoryFileSystem::new();
    project(&fs);
    let script = "scripts/main.zeff";
    let (_, first) = recorded(
        &fs,
        script,
        "fixture_copy(\"data/wages.csv\", \"output/a.csv\")\n\
         fixture_make(\"output/tables\")\n\
         fixture_copy(\"data/wages.csv\", \"output/c.csv\")\n\
         fixture_remove(\"output/c.csv\")\n",
    );
    // The data change by hand, and the script is written anew.
    fs.add_file("/p/data/wages.csv", "id,wage\n1,23.4\n2,19.5\n");
    let (_, second) = recorded(
        &fs,
        script,
        "fixture_copy(\"data/wages.csv\", \"output/a.csv\")\n\
         fixture_move(\"output/a.csv\", \"output/b.csv\")\n\
         fixture_copy(\"data/wages.csv\", \"output/c.csv\")\n\
         fixture_remove(\"output/c.csv\")\n",
    );
    assert_eq!((first.exit_code, second.exit_code), (0, 0));
    insta::assert_snapshot!(
        "two_runs_that_changed_other_files",
        differing(&fs, &first.id, &second.id)
    );
}

/// The changes of two runs are paired by what was done, to which path and where it went,
/// whatever the order each run made them in: a copy is no move, and a copy to one path is
/// no copy to another.
#[test]
fn changes_are_paired_by_what_was_done_and_where() {
    let fs = MemoryFileSystem::new();
    project(&fs);
    let script = "scripts/main.zeff";
    let (_, first) = recorded(
        &fs,
        script,
        "fixture_copy(\"data/wages.csv\", \"output/d.csv\")\n\
         fixture_copy(\"data/wages.csv\", \"output/a.csv\")\n\
         fixture_copy(\"zeff:sleep.csv\", \"output/c.csv\")\n\
         fixture_copy(\"output/a.csv\", \"output/b.csv\")\n",
    );
    let (_, second) = recorded(
        &fs,
        script,
        "fixture_copy(\"zeff:sleep.csv\", \"output/c.csv\")\n\
         fixture_copy(\"data/wages.csv\", \"output/a.csv\")\n\
         fixture_move(\"output/a.csv\", \"output/b.csv\")\n",
    );
    assert_eq!((first.exit_code, second.exit_code), (0, 0));
    let said = differing(&fs, &first.id, &second.id);
    let from = said.find("\nchanged\n").expect("the changes differ");
    let rest = &said[from + 1..];
    let changed = &rest[..rest.find("\n\n").unwrap_or(rest.len())];
    assert_eq!(
        changed,
        "changed\n  \
         data/wages.csv was copied to output/d.csv by the first run alone.\n  \
         output/a.csv was copied to output/b.csv by the first run alone.\n  \
         output/a.csv was moved to output/b.csv by the second run alone."
    );
}

/// The package of the project as `/p/replication.zip`, or why none is made, with what the
/// user is told beside it; the clock then goes on a day.
fn exported(fs: &MemoryFileSystem) -> Result<Vec<String>, Vec<String>> {
    let project = Project::open(fs, Path::new("/p")).expect("the project opens");
    let package = package(fs, &project, Data::Copy, Messages::Full)?;
    write(fs, &package, Path::new("/p/replication.zip")).expect("written");
    let now = fs.now().expect("the clock is set");
    fs.set_clock(now + DAY);
    Ok(package.notes.clone())
}

/// `zeff verify` of the package, with the fixtures among the engine's functions.
fn verified(fs: &MemoryFileSystem) -> Report {
    let work = Path::new("/work");
    fs.create_dir(work).expect("the working folder is made");
    let (built, bodies) = built();
    verify_with(
        fs,
        &Asked {
            source: Path::new("/p/replication.zip"),
            shown: "replication.zip",
            work,
            data: &[],
            any_engine: false,
            build: Build::plain("source"),
        },
        &built.registry,
        bodies,
        &built.zeff,
    )
    .expect("verified")
}

/// A script that moves, copies and removes files and makes folders is verified from its
/// package: the new run, in a folder with nothing of an earlier run, makes the changes the
/// author's run made, but for what that run cleared away of the run before it.
#[test]
fn a_package_whose_script_changes_files_is_verified() {
    let fs = MemoryFileSystem::new();
    project(&fs);
    recorded(&fs, TIDY, TIDY_TEXT);
    let (_, author) = recorded(&fs, TIDY, TIDY_TEXT);
    assert!(author.changes.iter().any(|change| change.earlier));
    let notes = exported(&fs).expect("a package is made");
    insta::assert_snapshot!("the_notes_of_a_package", notes.join("\n"));
    let package = Project::open(&fs, Path::new("/p")).expect("the project opens");
    let page = zeff_engine::replication::package(&fs, &package, Data::Copy, Messages::Full)
        .expect("made")
        .first_page;
    assert!(
        page.contains("wrote 3 files, made 9 changes to its files and folders and gave"),
        "{page}"
    );
    let report = verified(&fs);
    assert_eq!(report.verdict, Verdict::Identical, "{report:?}");
    // The new run made its changes in the unpacked project, and left the author's alone.
    assert!(fs.is_file(Path::new("/work/project/output/tables/second.csv")));
    assert!(!fs.is_file(Path::new("/work/project/output/spare.csv")));
}

/// A script that removes a file it was given runs once, and its package says what a new
/// run will not find; `zeff verify` then says the package differs, by how the run ended.
#[test]
fn a_file_that_was_given_and_is_removed_is_told_at_the_export() {
    let fs = MemoryFileSystem::new();
    project(&fs);
    fs.add_file("/p/output/by_hand.csv", "a\n1\n");
    let (run, record) = recorded(
        &fs,
        "scripts/main.zeff",
        "fixture_remove(\"output/by_hand.csv\")\nprint(1)\n",
    );
    assert_eq!(run.exit_code, 0, "{}", run.output.stderr);
    assert_eq!(changes_of(&record).matches(" | earlier").count(), 1);
    let notes = exported(&fs).expect("a package is made");
    let report = verified(&fs);
    assert_eq!(report.verdict, Verdict::Differs);
    let differences: Vec<String> = report
        .scripts
        .iter()
        .flat_map(|script| match &script.checked {
            Checked::Ran { differences, .. } => differences.clone(),
            Checked::NotRun { why } => panic!("not run: {why}"),
        })
        .map(|difference| difference.sentence)
        .collect();
    insta::assert_snapshot!(
        "a_given_file_removed",
        format!("{}\n\n{}", notes.join("\n"), differences.join("\n"))
    );
}

/// A file the run itself made and then removed is no matter for a note: a new run makes
/// it and removes it alike.
#[test]
fn a_file_of_its_own_that_a_run_removes_needs_no_note() {
    let fs = MemoryFileSystem::new();
    project(&fs);
    let (run, record) = recorded(
        &fs,
        "scripts/main.zeff",
        "fixture_copy(\"data/wages.csv\", \"output/t.csv\")\nfixture_remove(\"output/t.csv\")\n",
    );
    assert_eq!(run.exit_code, 0, "{}", run.output.stderr);
    assert_eq!(record.changes.len(), 2);
    assert!(record.wrote.is_empty());
    let notes = exported(&fs).expect("a package is made");
    assert!(
        notes.iter().all(|note| !note.contains("removed")),
        "{notes:?}"
    );
    assert_eq!(verified(&fs).verdict, Verdict::Identical);
}

/// A script that moves away a file it was given cannot be run again, and no package is
/// made of it: the export says where the file went.
#[test]
fn a_file_that_was_given_and_is_moved_away_stops_the_export() {
    let fs = MemoryFileSystem::new();
    project(&fs);
    fs.add_file("/p/output/by_hand.csv", "a\n1\n");
    let (run, _) = recorded(
        &fs,
        "scripts/main.zeff",
        "fixture_move(\"output/by_hand.csv\", \"output/kept.csv\")\n",
    );
    assert_eq!(run.exit_code, 0, "{}", run.output.stderr);
    let errors = exported(&fs).expect_err("no package");
    insta::assert_snapshot!("a_given_file_moved_away", errors.join("\n"));
    // A file that a run copied, and that a hand has since taken away, is only missing.
    let fs = MemoryFileSystem::new();
    project(&fs);
    fs.add_file("/p/output/by_hand.csv", "a\n1\n");
    let (run, _) = recorded(
        &fs,
        "scripts/main.zeff",
        "fixture_copy(\"output/by_hand.csv\", \"output/kept.csv\")\n",
    );
    assert_eq!(run.exit_code, 0, "{}", run.output.stderr);
    fs.remove_file(Path::new("/p/output/by_hand.csv")).unwrap();
    let errors = exported(&fs).expect_err("no package");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0]
            .ends_with("is no longer there. Put it back, or run the script again, then export"),
        "{errors:?}"
    );
}
