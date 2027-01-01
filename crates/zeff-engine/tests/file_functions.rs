//! A function that looks at the files, or changes them, inside a run (release 0.12.0, step
//! 13a; open decision #393, point 2; Engine and Project Specification, section 8.3, point 4).
//!
//! The functions of the decision are catalogued at later steps of the release. Until then
//! the engine's side is tried through functions this test registers, which only pass their
//! arguments on to the engine: a count of what a folder holds, whether a path is there, and
//! a copy. A statement that calls one of them is run again at every run and never taken from
//! the result cache, since the folders as they stood are in no statement's key.

use std::path::Path;
use std::sync::OnceLock;
use zeff_core::runtime::{Args, CallContext, Fail, FileChange, Function, Written};
use zeff_core::value::Value;
use zeff_engine::VERSION;
use zeff_engine::fixture::catalogue_with;
use zeff_engine::fs::{FileSystem, MemoryFileSystem};
use zeff_engine::project::Project;
use zeff_engine::registry::{self, Bodies, Built};
use zeff_engine::run::{Outcome, ResultUse, RunOptions, run_script_in};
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
