//! The headings of printed results (open decision #386, point 1; release 0.11.0, step 7): a
//! colon after the name and commas between the facts, where a raised dot stood until then.
//!
//! The four forms the owner approved are printed by the engine and held here. And no stored
//! output of the repository keeps a raised dot between two facts: the outputs the tests store,
//! the examples of the help pages, and what the sample projects are expected to print. The
//! places that keep the dot are listed with their reasons.

use std::path::{Path, PathBuf};
use zeff_testkit::run;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// What keeps a raised dot between spaces, by a text its line holds (after `^`, a text it
/// begins with), and why.
const KEPT: [(&str, &str); 8] = [
    (
        " · tier ",
        "the head line of a help page and of a package's list, which step 9 takes",
    ),
    (
        " · a function of this project",
        "the head line of the page of a project's own function, which step 9 takes",
    ),
    (
        "Index of methods · ",
        "the front line of the methods, which step 9 takes",
    ),
    (
        "The language · ",
        "the front line of the language pages, which step 9 takes",
    ),
    (
        "^==== ",
        "a label a test writes above each of its cases, not a printed result",
    ),
    (
        "^## ",
        "a heading of the record of the NIST datasets, not a printed result",
    ),
    (
        "G/(G − 1) · ",
        "a product: the adjustment of the clustered variance",
    ),
    (
        "G / (G − 1) · ",
        "a product: the adjustment of the clustered variance",
    ),
];

fn holds(line: &str, mark: &str) -> bool {
    match mark.strip_prefix('^') {
        Some(start) => line.starts_with(start),
        None => line.contains(mark),
    }
}

fn kept(line: &str) -> bool {
    KEPT.iter().any(|(mark, _)| holds(line, mark))
}

/// Every file under `folder` whose name ends in one of `endings`, the build folders aside.
fn files(folder: &Path, endings: &[&str], found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if name != "target" && name != "node_modules" && !name.starts_with('.') {
                files(&path, endings, found);
            }
        } else if endings.iter().any(|e| name.ends_with(e)) {
            found.push(path);
        }
    }
}

/// The lines of `paths` that hold a raised dot between spaces and are not among the kept.
fn dotted(paths: &[PathBuf]) -> Vec<String> {
    let mut lines = Vec::new();
    for path in paths {
        let text = std::fs::read_to_string(path).unwrap();
        for (at, line) in text.lines().enumerate() {
            if line.contains(" · ") && !kept(line) {
                lines.push(format!("{}:{}: {line}", path.display(), at + 1));
            }
        }
    }
    lines
}

#[test]
fn the_four_headings_the_owner_approved() {
    let outcome = run(
        "let w = dataset(wages)\nw\nw.t_test(wage, group: union)\nw.reg(log(wage) ~ educ + exper)\nw.plot(x: educ, y: wage).points()\n",
    );
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let printed = outcome.output.stdout;
    for heading in [
        "w: 18,412 rows × 11 variables, panel worker × year\n",
        "t_test: Welch two-sample, wage by union\n",
        "reg: log(wage) ~ educ + exper\n",
        "plot: w, wage against educ\n",
    ] {
        assert!(printed.contains(heading), "{heading}{printed}");
    }
    let facts = printed
        .lines()
        .find(|line| line.starts_with("R² "))
        .unwrap_or_default();
    assert!(facts.contains(", adjusted R² "), "{printed}");
    assert!(!printed.contains('·'), "{printed}");
    insta::assert_snapshot!("the_four_headings", printed);
}

#[test]
fn no_stored_output_keeps_a_raised_dot_between_two_facts() {
    let mut stored = Vec::new();
    for folder in ["crates", "packages", "kernel", "tools"] {
        files(&root().join(folder), &[".snap"], &mut stored);
    }
    files(&root().join("samples"), &[".txt"], &mut stored);
    assert!(stored.len() > 400, "{} stored outputs", stored.len());
    let lines = dotted(&stored);
    assert!(lines.is_empty(), "\n{}", lines.join("\n"));
}

#[test]
fn no_page_keeps_a_raised_dot_between_two_facts() {
    let mut pages = Vec::new();
    files(&root().join("packages"), &[".md", ".zeff"], &mut pages);
    for folder in ["methods", "language_pages", "codes"] {
        files(
            &root().join("crates/zeff-engine").join(folder),
            &[".md"],
            &mut pages,
        );
    }
    files(&root().join("samples"), &[".zeff"], &mut pages);
    assert!(pages.len() > 500, "{} pages", pages.len());
    let lines = dotted(&pages);
    assert!(lines.is_empty(), "\n{}", lines.join("\n"));
}

#[test]
fn what_is_kept_is_still_met() {
    // A reason that no line needs any more is taken off the list, so the list stays honest.
    let mut all = Vec::new();
    for folder in ["crates", "packages", "kernel", "tools"] {
        files(&root().join(folder), &[".snap", ".md"], &mut all);
    }
    let mut text = String::new();
    for path in &all {
        text.push_str(&std::fs::read_to_string(path).unwrap());
    }
    for (mark, why) in KEPT {
        let met = text
            .lines()
            .any(|line| line.contains(" · ") && holds(line, mark));
        assert!(met, "nothing keeps a raised dot for this reason: {why}");
    }
}
