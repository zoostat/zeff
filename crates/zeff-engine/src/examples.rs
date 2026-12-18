//! The example runner (Engine and Project Specification, section 9.1, "Examples"): every example
//! of every registered function is run, and what it prints is compared with what its page says,
//! so that the help can never go stale.
//!
//! The examples of one page run as one script, in order, because later examples use the bindings
//! of earlier ones; each example is compared with the output of its own statements, their
//! warnings and notes included, in the order printed. They run in a fixture project that holds the
//! small files the pages read (`data/wages.csv`); the `zeff:` data root of the shipped datasets
//! arrives with release 0.2.0.

use crate::fs::MemoryFileSystem;
use crate::project::Project;
use crate::run::{RunOptions, run_script_in};
use std::fmt;
use std::path::Path;
use zeff_registry::Registry;

/// The files every example may read, as `data/<name>` in the fixture project: the small wages
/// file, and the same kind of file as a German spreadsheet writes it (`;` between fields, a
/// decimal comma, `.` between groups of digits, Windows-1252 for the accented letters).
pub const FIXTURE_FILES: [(&str, &[u8]); 3] = [
    (
        "wages.csv",
        b"id,wage,hours\n1,23.4,40\n2,19.0,35\n3,31.2,\n",
    ),
    (
        "staff.csv",
        b"name,dept,grade\nAnn,Sales,2\nBob,IT,1\nCy,Sales,3\nDee,HR,2\n",
    ),
    (
        "wages_de.csv",
        b"id;name;wage;hours\n1;J\xf6rg;1.234,5;40\n2;Aim\xe9e;987,25;35\n",
    ),
];

/// The instant the examples' clock shows, as microseconds since 1970-01-01 00:00:00:
/// 2026-11-01 09:30:00.
pub const EXAMPLES_CLOCK: i64 =
    20_758 * 86_400 * 1_000_000 + 9 * 3_600 * 1_000_000 + 30 * 60 * 1_000_000;

/// The fixture project, in memory.
pub fn fixture_project() -> (MemoryFileSystem, Project) {
    let fs = MemoryFileSystem::new();
    // The clock of the examples: 2026-11-01 09:30:00, so that the pages of `today` and `now`
    // print one value on every machine.
    fs.set_clock(EXAMPLES_CLOCK);
    fs.add_file(
        "/examples/zeff.toml",
        format!(
            "[project]\nname = \"examples\"\nzeff = \"{}\"\nedition = \"preview\"\n",
            crate::VERSION
        ),
    );
    for (name, text) in FIXTURE_FILES {
        fs.add_file(format!("/examples/data/{name}"), text);
    }
    let project = Project::open(&fs, Path::new("/examples")).expect("the fixture project opens");
    (fs, project)
}

/// An example that printed something other than its page says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExampleFailure {
    pub package: String,
    pub function: String,
    /// 1-based, within the page.
    pub example: usize,
    pub code: Vec<String>,
    pub expected: Vec<String>,
    pub found: Vec<String>,
}

impl fmt::Display for ExampleFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "example {} of {}::{} prints something else than its page says",
            self.example, self.package, self.function
        )?;
        for line in &self.code {
            writeln!(f, "    > {line}")?;
        }
        writeln!(f, "  the page says:")?;
        for line in &self.expected {
            writeln!(f, "    {line}")?;
        }
        writeln!(f, "  it printed:")?;
        for line in &self.found {
            writeln!(f, "    {line}")?;
        }
        Ok(())
    }
}

/// Run every example of every function in `registry`; the failures, if any.
pub fn run_examples(registry: &Registry) -> Vec<ExampleFailure> {
    run_examples_with(
        registry,
        crate::registry::bodies(),
        crate::registry::zeff_bodies(),
    )
}

/// [`run_examples`] with the bodies given, Rust and Zeff: what a test with a fixture function
/// beside the engine's own uses.
pub fn run_examples_with(
    registry: &Registry,
    bodies: &crate::registry::Bodies,
    zeff: &crate::registry::ZeffBodies,
) -> Vec<ExampleFailure> {
    let (fs, project) = fixture_project();
    let mut failures = Vec::new();
    // Every page: the functions', then the datasets'. A page carries its own common mistake:
    // two functions may share a name (`histogram` of a frame and of a plot), and each page's
    // wrong call is its own.
    type Page<'a> = (
        &'a str,
        &'a str,
        &'a [zeff_registry::Example],
        Option<&'a zeff_registry::Example>,
    );
    let pages: Vec<Page> = registry
        .functions()
        .iter()
        .map(|f| {
            (
                f.spec.package,
                f.spec.name,
                f.doc.examples.as_slice(),
                f.doc.mistake_example.as_ref(),
            )
        })
        .chain(
            registry
                .datasets()
                .iter()
                .map(|d| ("datasets", d.spec.name, d.doc.examples.as_slice(), None)),
        )
        .collect();
    for (package, name, examples, mistake) in pages {
        let options = RunOptions::default();
        let (found, outcome) = run_page_with(
            &fs,
            &project,
            &[],
            examples,
            &options,
            registry,
            bodies,
            zeff,
        );
        for (i, (example, found_lines)) in examples.iter().zip(found).enumerate() {
            let expected_lines: Vec<String> = example
                .output
                .iter()
                .map(|l| l.trim_end().to_string())
                .collect();
            if found_lines != expected_lines {
                failures.push(ExampleFailure {
                    package: package.to_string(),
                    function: name.to_string(),
                    example: i + 1,
                    code: example.code.clone(),
                    expected: expected_lines,
                    found: found_lines,
                });
            }
        }
        // A warning of the check belongs to no statement of the run: it is shown before the
        // run and so under no example. An example of a shipped page that draws one would hide
        // it from the reader, so it is reported; a page that means to show a warning of the
        // check shows it as its common mistake.
        if outcome.exit_code == 0 {
            let mut line = 1u32;
            for (i, example) in examples.iter().enumerate() {
                let (start, end) = (line, line + example.code.len() as u32 - 1);
                line = end + 1;
                let hidden: Vec<String> = diagnostics_from(&outcome.output.stderr, start)
                    .into_iter()
                    .filter(|(at, _)| at.is_some_and(|at| at <= end))
                    .flat_map(|(_, lines)| lines)
                    .filter(|l| !is_source_excerpt(l))
                    .map(|l| help_line(&l))
                    .collect();
                if !hidden.is_empty() {
                    failures.push(ExampleFailure {
                        package: package.to_string(),
                        function: name.to_string(),
                        example: i + 1,
                        code: example.code.clone(),
                        expected: vec![
                            "(no warning of the check: it would be shown under no example)"
                                .to_string(),
                        ],
                        found: hidden,
                    });
                }
            }
        }
        // The common mistake of the page (section 9.1, the contract of 0.8.0): its wrong call
        // runs in a script of its own after the examples, since a mistake the checker refuses
        // would stop the examples' script before any ran; what the engine prints for it, less
        // the source excerpt, is compared with what the page shows under it.
        if let Some(mistake) = mistake {
            let mut all: Vec<zeff_registry::Example> = examples.to_vec();
            all.push(mistake.clone());
            let (found, outcome) =
                run_page_with(&fs, &project, &[], &all, &options, registry, bodies, zeff);
            let mut printed: Vec<String> = found
                .last()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .filter(|l| !is_source_excerpt(l))
                .map(|l| help_line(&l))
                .collect();
            if printed.is_empty() && outcome.exit_code != 0 {
                // The checker refused the script: what it said of the wrong call, and not what
                // it said of the examples before it.
                let first = 1 + examples.iter().map(|e| e.code.len() as u32).sum::<u32>();
                printed = diagnostics_from(&outcome.output.stderr, first)
                    .into_iter()
                    .flat_map(|(_, lines)| lines)
                    .filter(|l| !is_source_excerpt(l))
                    .map(|l| help_line(l.trim_end()))
                    .collect();
            }
            let expected: Vec<String> = mistake
                .output
                .iter()
                .map(|l| help_line(l.trim_end()))
                .collect();
            if printed != expected {
                failures.push(ExampleFailure {
                    package: package.to_string(),
                    function: name.to_string(),
                    example: examples.len() + 1,
                    code: mistake.code.clone(),
                    expected,
                    found: printed,
                });
            }
        }
        // An error that stopped the script before an example ran shows as that example's output;
        // an error in a statement the ranges do not cover (a page without examples) shows here.
        if outcome.exit_code != 0 && examples.is_empty() {
            failures.push(ExampleFailure {
                package: package.to_string(),
                function: name.to_string(),
                example: 0,
                code: Vec::new(),
                expected: Vec::new(),
                found: outcome.output.stderr.lines().map(str::to_string).collect(),
            });
        }
    }
    failures
}

/// The diagnostics of a run's standard error that point at line `first` of the script or at a
/// later one, each with the line it points at and its own lines; one that points at an earlier
/// line is left out, and one that points at no line (a statement's message in the short form,
/// a line that belongs to no diagnostic) is kept. A diagnostic starts at `error[`, `warning[` or
/// `note:` in the first column and says where it points on its ` --> file:line:column` line.
fn diagnostics_from(stderr: &str, first: u32) -> Vec<(Option<u32>, Vec<String>)> {
    let mut blocks: Vec<(Option<u32>, Vec<String>)> = Vec::new();
    for line in stderr.lines() {
        let starts = line.starts_with("error[")
            || line.starts_with("warning[")
            || line.starts_with("note:")
            || line.starts_with("error:");
        if starts || blocks.is_empty() {
            blocks.push((None, Vec::new()));
        }
        let block = blocks.last_mut().expect("a block was just pushed");
        if block.0.is_none()
            && let Some(place) = line.trim_start().strip_prefix("--> ")
        {
            // `file:line:column`, read from the right, since a path may hold a colon.
            let mut parts = place.rsplitn(3, ':');
            let _column = parts.next();
            block.0 = parts.next().and_then(|l| l.trim().parse().ok());
        }
        block.1.push(line.to_string());
    }
    blocks
        .into_iter()
        .filter(|(at, _)| at.is_none_or(|at| at >= first))
        .collect()
}

/// Run the example of every method of the index (open decision #211, stage 2), each as a
/// script of its own in the fixture project, and report every one that prints something else
/// than its page says: the package of such a failure is `methods`, and its function the file
/// name of the method.
pub fn run_method_examples(
    topics: &[crate::methods::Topic],
    registry: &Registry,
) -> Vec<ExampleFailure> {
    let (fs, project) = fixture_project();
    let options = RunOptions::default();
    let mut failures = Vec::new();
    for method in topics.iter().flat_map(|t| &t.methods) {
        let example = std::slice::from_ref(&method.example);
        let found = run_page(
            &fs,
            &project,
            &[],
            example,
            &options,
            registry,
            crate::registry::bodies(),
            crate::registry::zeff_bodies(),
        );
        let found = found.into_iter().next().unwrap_or_default();
        if found != method.example.output {
            failures.push(ExampleFailure {
                package: "methods".to_string(),
                function: method.slug.clone(),
                example: 1,
                code: method.example.code.clone(),
                expected: method.example.output.clone(),
                found,
            });
        }
    }
    failures
}

/// Runs the example of every page of the language in the fixture project and compares what
/// it prints with what the page says, as [`run_method_examples`] does for the methods. A
/// failure names the page by its file name, with `language` where a function's has its package.
pub fn run_language_examples(
    pages: &[crate::language_pages::LanguagePage],
    registry: &Registry,
) -> Vec<ExampleFailure> {
    let (fs, project) = fixture_project();
    let options = RunOptions::default();
    let mut failures = Vec::new();
    for page in pages {
        let example = std::slice::from_ref(&page.example);
        let found = run_page(
            &fs,
            &project,
            &[],
            example,
            &options,
            registry,
            crate::registry::bodies(),
            crate::registry::zeff_bodies(),
        );
        let found = found.into_iter().next().unwrap_or_default();
        if found != page.example.output {
            failures.push(ExampleFailure {
                package: "language".to_string(),
                function: page.slug.clone(),
                example: 1,
                code: page.example.code.clone(),
                expected: page.example.output.clone(),
                found,
            });
        }
    }
    failures
}

/// A `= help:` or `= note:` line of a diagnostic with the indentation a page writes it with,
/// two spaces. The engine indents such a line by the width of the excerpt's gutter, which grows
/// with the line number of the statement, and a page's common mistake must not depend on where
/// in the examples' script it happens to stand.
fn help_line(line: &str) -> String {
    let trimmed = line.trim_start();
    if trimmed.starts_with("= ") {
        format!("  {trimmed}")
    } else {
        line.to_string()
    }
}

/// Whether a line of a diagnostic is part of its source excerpt (` --> file:line:column`, the
/// gutter lines and the quoted statement), which a page's common mistake leaves out: it shows
/// the message and the help, which do not depend on where the statement stands.
pub fn is_source_excerpt(line: &str) -> bool {
    let trimmed = line.trim_start();
    if trimmed.starts_with("-->") || trimmed.starts_with('|') {
        return true;
    }
    let mut words = trimmed.splitn(2, ' ');
    let first = words.next().unwrap_or("");
    !first.is_empty()
        && first.chars().all(|c| c.is_ascii_digit())
        && words
            .next()
            .is_some_and(|rest| rest.trim_start().starts_with('|'))
}

/// Run the examples of one page as one script in a project, after the lines of `prelude` (the
/// `use` line of a module, for a function of `functions/`), and give what each example
/// printed, line by line, its warnings and notes included, in the order printed.
#[allow(clippy::too_many_arguments)]
pub fn run_page(
    fs: &dyn crate::fs::FileSystem,
    project: &Project,
    prelude: &[String],
    examples: &[zeff_registry::Example],
    options: &RunOptions,
    registry: &Registry,
    bodies: &crate::registry::Bodies,
    zeff: &crate::registry::ZeffBodies,
) -> Vec<Vec<String>> {
    run_page_with(
        fs, project, prelude, examples, options, registry, bodies, zeff,
    )
    .0
}

#[allow(clippy::too_many_arguments)]
pub fn run_page_with(
    fs: &dyn crate::fs::FileSystem,
    project: &Project,
    prelude: &[String],
    examples: &[zeff_registry::Example],
    options: &RunOptions,
    registry: &Registry,
    bodies: &crate::registry::Bodies,
    zeff: &crate::registry::ZeffBodies,
) -> (Vec<Vec<String>>, crate::run::Outcome) {
    // One script per page; remember which lines belong to which example.
    let mut script = String::new();
    let mut ranges: Vec<(u32, u32)> = Vec::new();
    let mut line = 1u32;
    for written in prelude {
        script.push_str(written);
        script.push('\n');
        line += 1;
    }
    for example in examples {
        let start = line;
        for code in &example.code {
            script.push_str(code);
            script.push('\n');
            line += 1;
        }
        ranges.push((start, line - 1));
    }
    let outcome = run_script_in(
        fs,
        project,
        "examples.zeff",
        &script,
        options,
        registry,
        bodies,
        zeff,
    );
    // An error found before anything ran (a check error) belongs to no statement; it is shown
    // as the output of the first example that produced nothing.
    let no_statement_failed = outcome
        .output
        .statements
        .iter()
        .all(|s| s.stderr.is_empty());
    let mut unplaced_error =
        (outcome.exit_code != 0 && no_statement_failed).then(|| outcome.output.stderr.clone());
    let mut all = Vec::with_capacity(examples.len());
    for (start, end) in &ranges {
        let mut found = String::new();
        for statement in outcome
            .output
            .statements
            .iter()
            .filter(|s| (*start..=*end).contains(&s.line))
        {
            found.push_str(&statement.stdout);
            found.push_str(&statement.stderr);
        }
        if found.is_empty()
            && let Some(error) = unplaced_error.take()
        {
            found = error;
        }
        all.push(found.lines().map(|l| l.trim_end().to_string()).collect());
    }
    (all, outcome)
}
