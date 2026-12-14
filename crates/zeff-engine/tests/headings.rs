//! The headings of printed results (open decision #386, point 1; release 0.11.0, step 7): a
//! colon after the name and commas between the facts, where a raised dot stood until then.
//!
//! The four forms the owner approved are printed by the engine and held here. And no stored
//! output of the repository keeps a raised dot between two facts: the outputs the tests store,
//! the examples of the help pages, and what the sample projects are expected to print. The
//! places that keep the dot are listed with their reasons. The head line of every page of help
//! (step 9a) takes the same form, with no long dash after the name.

use std::path::{Path, PathBuf};
use zeff_testkit::run;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// What keeps a raised dot between spaces, by a text its line holds (after `^`, a text it
/// begins with), and why.
const KEPT: [(&str, &str); 4] = [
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

/// Whether a head line keeps the old marks: a long dash after the name or a raised dot
/// between facts.
fn old_marks(line: &str) -> bool {
    line.contains(" — ") || line.contains(" · ")
}

#[test]
fn every_head_line_of_help_takes_a_colon_and_commas() {
    let registry = zeff_engine::registry::registry().expect("the registry builds");
    let mut heads: Vec<String> = Vec::new();
    let first = |page: &str| page.lines().next().unwrap_or_default().to_string();
    for f in registry.functions() {
        // A name of two functions answers with its chooser; each of its entries is a head too.
        let page = zeff_engine::help::help_text(registry, f.spec.name).expect("a page");
        heads.push(first(&page));
        heads.extend(
            page.lines()
                .filter(|line| line.starts_with(f.spec.name) && line.contains(" of "))
                .map(str::to_string),
        );
    }
    for dataset in registry.datasets() {
        let page = zeff_engine::help::help_text(registry, dataset.spec.name).expect("a page");
        heads.push(first(&page));
    }
    for package in registry.packages_shipped() {
        let page = zeff_engine::help::help_text(registry, package).expect("a list");
        heads.push(first(&page));
    }
    let topics = zeff_engine::methods::index().expect("the methods");
    heads.push(first(&zeff_engine::methods::render_index(&topics)));
    for topic in &topics {
        for method in &topic.methods {
            heads.push(first(&zeff_engine::methods::render(
                topic, method, registry,
            )));
        }
    }
    let pages = zeff_engine::language_pages::index().expect("the language pages");
    heads.push(first(&zeff_engine::language_pages::render_index(&pages)));
    for page in &pages {
        heads.push(first(&zeff_engine::language_pages::render(page, registry)));
    }
    for code in zeff_engine::explain::codes() {
        let page = zeff_engine::explain::explain(code).expect("a page");
        heads.push(first(&zeff_engine::explain::render(&page)));
    }
    assert!(heads.len() > 600, "{} head lines", heads.len());
    let old: Vec<&String> = heads.iter().filter(|line| old_marks(line)).collect();
    assert!(
        old.is_empty(),
        "\n{}",
        old.iter()
            .map(|l| l.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    );
    // The chooser of a name of two functions opens with a sentence, not a head.
    let bare: Vec<&String> = heads
        .iter()
        .filter(|line| !line.contains(": ") && !line.ends_with('.'))
        .collect();
    assert!(bare.is_empty(), "a head with no colon:\n{bare:?}");
}
