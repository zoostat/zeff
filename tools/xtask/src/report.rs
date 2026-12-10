//! The validation report of a release and the Accuracy part of every help page (Engine and
//! Project Specification, sections 9.1 and 13; release 0.10.0, step 47; the planning of
//! 0.10.0, question 7). Both are printed from the validation record and from nothing else:
//!
//! - `docs/validation/accuracy.txt`, a line for each function: the sentence its help page
//!   prints under Accuracy, which the registry compiles in;
//! - `docs/validation/<release>.md`, the report a reader opens: for every function its
//!   accuracy class and tolerance, the programs it was compared with and their versions, the
//!   datasets, the comparisons, the largest deviation, the edge cases, the references named
//!   and not run, and how each of the four targets is held;
//! - `docs/validation/<release>.json`, the same as data.
//!
//! The three are written by `cargo run -p xtask -- validation` beside the record and held to
//! it by `validation --check`. A copy is the same on every target but for the one line that
//! says where it was written, which the check passes over.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Not;

use crate::validation::{Entry, NOT_RUN, NOTHING_TO_COMPARE, WHERE_INSTALLED, tolerance};

/// How a target is held. On a measured target the reference tests themselves run and the
/// record they give is held to the one kept: the machine the record is written on, and
/// continuous integration's test job. On the others the conformance cases, every example of
/// every help page among them, are held bit for bit to the committed report (continuous
/// integration's identity job, and `zeff selftest` on an installed engine), which is what the
/// determinism contract promises (section 8.3, point 3).
pub const MEASURED: &str = "measured";
pub const IDENTICAL: &str = "identical";

/// The four targets and how each is held.
pub const TARGETS: [(&str, &str); 4] = [
    ("linux-x86-64", MEASURED),
    ("linux-arm64", IDENTICAL),
    ("macos-arm64", MEASURED),
    ("wasm32", IDENTICAL),
];

/// The release a version belongs to: the version itself, or what it is the development of.
pub fn release(version: &str) -> &str {
    version.strip_suffix("-dev").unwrap_or(version)
}

/// The target this build runs on, as the report names targets.
pub fn this_target() -> String {
    let os = std::env::consts::OS;
    let arch = match std::env::consts::ARCH {
        "aarch64" => "arm64",
        "x86_64" => "x86-64",
        other => other,
    };
    format!("{os}-{arch}")
}

/// A whole number with a comma between its thousands.
pub fn count(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// A deviation to two digits: `3.6e-13`, or `0` for none at all.
pub fn deviation(d: f64) -> String {
    if d == 0.0 {
        "0".to_string()
    } else {
        // `1e-7`, not `1.0e-7`.
        format!("{d:.1e}").replace(".0e", "e")
    }
}

/// `1 dataset`, `4 datasets`.
fn some(n: usize, one: &str, many: &str) -> String {
    format!("{} {}", count(n), if n == 1 { one } else { many })
}

/// What kind of reference a check was made with.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Held {
    /// A program other than Zeff, by its short name and version: `R 4.6.0`, `Python 3.14.8`.
    Program(String),
    /// The output stored with the function's tests.
    Stored,
    /// The definition, by a second algorithm that tries every case.
    Definition,
    /// The definition, worked by hand.
    ByHand,
    /// The engine itself, run again with the same seed.
    Itself,
}

/// The kind of a check, from the name of its reference and what the file says made it.
pub fn held(reference: &str, software: &str) -> Held {
    match reference {
        r if r == zeff_validation::STORED => Held::Stored,
        r if r == zeff_validation::DEFINITION => Held::Definition,
        r if r == zeff_validation::BY_HAND => Held::ByHand,
        r if r == zeff_validation::ITSELF => Held::Itself,
        _ => Held::Program(program(software)),
    }
}

/// The short name of a program with its version, from what a reference file says of itself:
/// `R version 4.6.0 (2026-04-24)` and `R 4.6.0` are `R 4.6.0`; a line that names Python
/// anywhere with a version is `Python 3.14.8`.
pub fn program(software: &str) -> String {
    let version_after = |word: &str| -> Option<String> {
        let mut found = None;
        let mut rest = software;
        while let Some(at) = rest.find(word) {
            let after = rest[at + word.len()..].trim_start();
            let after = after.strip_prefix("version ").unwrap_or(after);
            let version: String = after
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect();
            let version = version.trim_end_matches('.').to_string();
            if version.contains('.') {
                found = Some(version);
            }
            rest = &rest[at + word.len()..];
        }
        found
    };
    if software.starts_with("R ")
        && let Some(version) = version_after("R ")
    {
        return format!("R {version}");
    }
    if software.contains("Python") {
        return match version_after("Python ") {
            Some(version) => format!("Python {version}"),
            None => "Python".to_string(),
        };
    }
    software.to_string()
}

/// The programs a function was compared with, each with the packages its reference files
/// name; the datasets of those comparisons; how many; and the largest deviation, if any
/// number was measured.
pub struct Compared {
    pub programs: BTreeMap<String, BTreeSet<String>>,
    pub datasets: BTreeSet<String>,
    pub cases: usize,
    pub largest: Option<f64>,
}

pub fn compared(entry: &Entry) -> Compared {
    let mut out = Compared {
        programs: BTreeMap::new(),
        datasets: BTreeSet::new(),
        cases: 0,
        largest: None,
    };
    for check in &entry.checks {
        let Held::Program(name) = held(&check.reference, &check.software) else {
            continue;
        };
        let packages = out.programs.entry(name).or_default();
        for (package, version) in &check.packages {
            packages.insert(format!("{package} {version}"));
        }
        out.datasets.extend(check.datasets.iter().cloned());
        out.cases += check.cases;
        if let Some(d) = check.largest {
            out.largest = Some(out.largest.map_or(d, |m: f64| m.max(d)));
        }
    }
    out
}

/// `R 4.6.0 (car 3.1-5, fixest 0.14.2) and Python 3.14.8`.
fn programs_in_words(programs: &BTreeMap<String, BTreeSet<String>>) -> String {
    let named: Vec<String> = programs
        .iter()
        .map(|(program, packages)| {
            if packages.is_empty() {
                program.clone()
            } else {
                format!(
                    "{program} ({})",
                    packages.iter().cloned().collect::<Vec<_>>().join(", ")
                )
            }
        })
        .collect();
    match named.len() {
        0 => String::new(),
        1 => named[0].clone(),
        n => format!("{} and {}", named[..n - 1].join(", "), named[n - 1]),
    }
}

/// How many comparisons of a kind a function has.
fn cases_of(entry: &Entry, kind: &Held) -> usize {
    entry
        .checks
        .iter()
        .filter(|c| held(&c.reference, &c.software) == *kind)
        .map(|c| c.cases)
        .sum()
}

/// The references named for a function and not run, in words: `Stata's ttest (the script is
/// written), dplyr`; and those checked only where they are installed.
fn not_run_in_words(entry: &Entry) -> (Vec<String>, Vec<String>) {
    let mut not_run = Vec::new();
    let mut where_installed = Vec::new();
    for named in &entry.not_run {
        match named.status.as_str() {
            NOTHING_TO_COMPARE => {}
            WHERE_INSTALLED => where_installed.push(named.program.clone()),
            _ if named.program == "Stata" => not_run.push(format!(
                "Stata ({}{})",
                named.named,
                if named.script.is_some() && named.status == NOT_RUN {
                    "; its script is written"
                } else {
                    ""
                }
            )),
            _ => not_run.push(named.program.clone()),
        }
    }
    (not_run, where_installed)
}

/// The tolerance of the closed-form class, as a number: what a computed figure is held to.
const CARRIED_WITHIN: f64 = 1e-6;

/// The largest deviation of a function of the class exact whose comparisons with a program
/// measured one. Such a function is exact in what it selects and arranges (which figures of
/// a result, which rows, which statements, which marks) and carries numbers that arithmetic
/// made: the estimates of a fit, a mean by group, a residual, a partial correlation. The
/// deviation is of those numbers, and the page and the report say so, since "exact" beside a
/// deviation would otherwise read as a contradiction.
pub fn carries(entry: &Entry) -> Option<f64> {
    (entry.function.class == "exact")
        .then(|| compared(entry).largest)
        .flatten()
        .filter(|d| *d > 0.0)
}

/// What a help page prints under Accuracy after the name of the class: how the function is
/// held, what it was compared with and on what, the largest deviation, the edge cases, the
/// examples, any stated limit, and the references named and not run. Sentences, the last
/// without its full stop, which the page adds.
pub fn accuracy(entry: &Entry) -> String {
    let class = entry.function.class.as_str();
    let mut sentences: Vec<String> = Vec::new();
    sentences.push(match class {
        "exact" if carries(entry).is_some_and(|d| d <= CARRIED_WITHIN) => format!(
            "the class is of what it selects and arranges; the numbers it carries are computed ones, and stand within a relative {} of their reference",
            tolerance("closed_form")
        ),
        "exact" => "held to its reference exactly".to_string(),
        "stochastic" => "reproduces itself with the same seed".to_string(),
        _ => format!(
            "held within a relative {} of its reference",
            tolerance(class)
        ),
    });
    let with = compared(entry);
    if !with.programs.is_empty() {
        let mut sentence = format!(
            "Compared with {} on {} in {}",
            programs_in_words(&with.programs),
            some(with.datasets.len(), "dataset", "datasets"),
            some(with.cases, "comparison", "comparisons")
        );
        match with.largest {
            Some(0.0) => sentence.push_str(", every number the same as the reference's"),
            Some(d) => sentence.push_str(&format!(", the largest deviation {}", deviation(d))),
            None if with.cases == 1 => sentence.push_str(", which agrees exactly"),
            None => sentence.push_str(", every one in agreement"),
        }
        sentences.push(sentence);
    }
    for (kind, words) in [
        (
            Held::Definition,
            "Held to its definition by a second algorithm that tries every case, in",
        ),
        (
            Held::ByHand,
            "Held to its definition worked by hand on the graphs of the textbooks, in",
        ),
        (Held::Stored, "Held to the output stored with its tests, in"),
        (Held::Itself, "Run again with the same seed, in"),
    ] {
        let cases = cases_of(entry, &kind);
        if cases > 0 {
            sentences.push(format!("{words} {}", some(cases, "case", "cases")));
        }
    }
    if !entry.edges.is_empty() {
        sentences.push(if entry.edges.len() == 1 {
            "1 edge case is stored with what the function does on it".to_string()
        } else {
            format!(
                "{} edge cases are stored with what the function does on each",
                count(entry.edges.len())
            )
        });
    }
    for limit in &entry.limits {
        sentences.push(format!(
            "A stated limit, {}: the largest deviation there is {}, held within {}",
            limit.why,
            deviation(limit.largest),
            deviation(limit.bound)
        ));
    }
    sentences.push(format!(
        "The {} of this page {} the same output on every target",
        some(entry.function.examples, "example", "examples"),
        if entry.function.examples == 1 {
            "gives"
        } else {
            "give"
        }
    ));
    let (not_run, where_installed) = not_run_in_words(entry);
    if !where_installed.is_empty() {
        sentences.push(format!(
            "Checked where it is installed: {}",
            where_installed.join(", ")
        ));
    }
    if !not_run.is_empty() {
        sentences.push(format!("Not run: {}", not_run.join(", ")));
    }
    sentences.join(". ")
}

/// The file the registry compiles in: a heading, then the function and its sentence to a
/// line, a tab between them.
pub fn accuracy_file(entries: &[Entry]) -> String {
    let mut out = String::from(
        "# What each help page prints under Accuracy, after the name of the class: written from\n# docs/validation/record.json by `cargo run -p xtask -- validation`, never by hand.\n",
    );
    for entry in entries {
        out.push_str(&format!("{}\t{}\n", entry.function.key, accuracy(entry)));
    }
    out
}

/// The line of a report that says where the copy was written: the one line that differs
/// between targets.
pub const WRITTEN_ON: &str = "This copy was written on ";

/// A copy of the report or of its data with the line that names its target left out, for
/// comparing two copies written on two targets.
pub fn without_its_target(text: &str) -> String {
    text.lines()
        .filter(|line| !line.contains(WRITTEN_ON) && !line.contains("\"written_on\""))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The result of a function: every comparison within its tolerance, or within it but for a
/// stated limit. There is no third: a comparison beyond its tolerance fails the tests, and
/// then no record is written.
pub fn result(entry: &Entry) -> &'static str {
    if entry.limits.is_empty() {
        "within"
    } else {
        "within, with a stated limit"
    }
}

/// A cell of a Markdown table: a bar inside it is escaped.
fn cell(text: &str) -> String {
    text.replace('|', "\\|")
}

/// The report of a release, for a reader.
pub fn report(
    entries: &[Entry],
    release: &str,
    target: &str,
    pinned: &[(String, String)],
) -> String {
    let functions = entries.len();
    let packages: Vec<&str> = {
        let mut seen = Vec::new();
        for entry in entries {
            if !seen.contains(&entry.function.package.as_str()) {
                seen.push(entry.function.package.as_str());
            }
        }
        seen
    };
    let mut out = String::new();
    out.push_str(&format!("# Zeff {release}: the validation report\n\n"));
    out.push_str(&format!(
        "Every function of Zeff {release}, {} of them, with what it was compared with and how closely it agrees. This file is written by the build from the validation record (`record.json`, beside it), which the tests themselves write as they run: nothing here is typed by hand. {WRITTEN_ON}{target}.\n\n",
        count(functions)
    ));
    out.push_str("## How to read it\n\n");
    out.push_str("A function belongs to an accuracy class, which fixes how far it may stand from its reference (Engine and Project Specification, section 13):\n\n");
    out.push_str("| Class | Tolerance | Functions |\n| --- | --- | --- |\n");
    for class in [
        "exact",
        "closed_form",
        "distribution",
        "iterative",
        "stochastic",
    ] {
        let n = entries.iter().filter(|e| e.function.class == class).count();
        out.push_str(&format!(
            "| {} | {} | {} |\n",
            class.replace('_', " "),
            match tolerance(class) {
                t if t.parse::<f64>().is_ok() => format!("a relative {t}"),
                t => t.to_string(),
            },
            count(n)
        ));
    }
    out.push_str("\nFor each function the tables below give the programs it was compared with, on how many datasets and in how many comparisons, and the largest deviation of any number from its reference. A comparison beyond the tolerance fails the tests, and then no report is written: so every function here is within its class, and the column of deviations says by how much. \"Stored\" is the output kept with the function's tests, for a function that no other program computes (a printed table, a plot, a construct of the language); \"definition\" is a second algorithm that tries every case, for a function its definition fixes. The edge cases are inputs at the boundary (no rows, one row, missing values, a group of one), each stored with what the function does on it: a value, a warning or a refusal.\n\n");

    // The functions of the class exact that carry computed numbers.
    let carrying: Vec<(&Entry, f64)> = entries
        .iter()
        .filter_map(|e| carries(e).map(|d| (e, d)))
        .collect();
    if !carrying.is_empty() {
        let largest = carrying.iter().map(|(_, d)| *d).fold(0.0_f64, f64::max);
        let names: Vec<String> = carrying
            .iter()
            .map(|(e, _)| format!("`{}`", e.function.key))
            .collect();
        out.push_str(&format!(
            "{} of the class exact {} a deviation all the same: {}. Such a function is exact in what it selects and arranges (which figures of a result, which rows, which statements, which marks of a figure), and the numbers it carries are computed ones: the estimates of a fit, a mean by group, a residual, a partial correlation. The deviation in its row is of those numbers. The largest is {}{}.\n\n",
            some(carrying.len(), "function", "functions"),
            if carrying.len() == 1 { "shows" } else { "show" },
            names.join(", "),
            deviation(largest),
            if largest <= CARRIED_WITHIN {
                format!(
                    ", within the relative {} of the closed-form class",
                    tolerance("closed_form")
                )
            } else {
                String::new()
            }
        ));
    }

    // The totals.
    let comparisons: usize = entries
        .iter()
        .flat_map(|e| e.checks.iter())
        .map(|c| c.cases)
        .sum();
    let edges: usize = entries.iter().map(|e| e.edges.len()).sum();
    let examples: usize = entries.iter().map(|e| e.function.examples).sum();
    let limited = entries.iter().filter(|e| !e.limits.is_empty()).count();
    let gaps = entries.iter().filter(|e| !e.gaps.is_empty()).count();
    out.push_str("## In all\n\n");
    out.push_str(&format!(
        "- {} functions; {} comparisons with a reference; {} edge cases; {} examples of the help pages, each run on every target.\n",
        count(functions),
        count(comparisons),
        count(edges),
        count(examples)
    ));
    out.push_str(&format!(
        "- {} with every comparison within its class; {} within it but for a stated limit, set out below.\n",
        count(functions - limited),
        count(limited)
    ));
    out.push_str(&match gaps {
        0 => "- No function lacks a comparison, a second dataset or an edge case.\n".to_string(),
        n => format!(
            "- {} lack a comparison, a second dataset or an edge case; they are marked.\n",
            some(n, "function", "functions")
        ),
    });

    // The programs.
    out.push_str("\n## The reference programs\n\n");
    let mut programs: BTreeMap<String, (BTreeSet<String>, usize)> = BTreeMap::new();
    for entry in entries {
        for (program, packages) in compared(entry).programs {
            let slot = programs.entry(program).or_default();
            slot.0.extend(packages);
            slot.1 += 1;
        }
    }
    out.push_str("| Program | Functions compared with it | Packages its reference files name |\n| --- | --- | --- |\n");
    for (program, (packages, n)) in &programs {
        out.push_str(&format!(
            "| {} | {} | {} |\n",
            cell(program),
            count(*n),
            if packages.is_empty() {
                "none".to_string()
            } else {
                packages.iter().cloned().collect::<Vec<_>>().join(", ")
            }
        ));
    }
    if !pinned.is_empty() {
        out.push_str(&format!(
            "\nThe packages of R are installed at fixed versions by `tests/reference/r/install.R`, for continuous integration, which writes every reference file of R again and compares it with the committed one within its tolerance: {}. Python is used through its standard library alone (`decimal`, `fractions`, `statistics`, `csv`), for exact arithmetic.\n",
            pinned
                .iter()
                .map(|(name, version)| format!("{name} {version}"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
        // A committed file made with a version other than the one installed for continuous
        // integration is said, not hidden behind the pinned list.
        let mut differ: Vec<String> = Vec::new();
        for (packages, _) in programs.values() {
            for package in packages {
                let Some((name, version)) = package.rsplit_once(' ') else {
                    continue;
                };
                if let Some((_, wanted)) = pinned.iter().find(|(p, _)| p == name)
                    && same_version(wanted, version).not()
                {
                    differ.push(format!(
                        "{name}: the committed files were made with {version}, and {wanted} is installed for continuous integration"
                    ));
                }
            }
        }
        if !differ.is_empty() {
            out.push_str(&format!(
                "\nWhere the two differ, both are given; the comparison in continuous integration holds the newer within the file's tolerance. {}.\n",
                differ.join("; ")
            ));
        }
    }

    // What was not run.
    out.push_str("\n## References named and not run\n\n");
    out.push_str("The catalogue names, for many functions, what R and Stata call them. Where a function was not compared with a program so named, it is said here and in the function's own line, never left blank.\n\n");
    let mut by_program: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for entry in entries {
        for named in &entry.not_run {
            by_program
                .entry((named.program.clone(), named.status.clone()))
                .or_default()
                .push(entry.function.key.clone());
        }
    }
    let stata_not_run = by_program
        .get(&("Stata".to_string(), NOT_RUN.to_string()))
        .map_or(0, Vec::len);
    let stata_nothing = by_program
        .get(&("Stata".to_string(), NOTHING_TO_COMPARE.to_string()))
        .map_or(0, Vec::len);
    out.push_str(&format!(
        "**Stata: not run.** No number of this release has been compared with Stata's. The catalogue names a Stata command for {} functions. For {} of them a script is written and waits for a licence (`tests/reference/stata/`, which says how to run it); for the other {} the command is a construct of the language with no value to compare (`display`, `capture`, `while`).\n\n",
        count(stata_not_run + stata_nothing),
        count(stata_not_run),
        count(stata_nothing)
    ));
    out.push_str("**Packages of R.** A function is held to R itself, to a formula written out or to its definition where the package the catalogue names was not used:\n\n");
    out.push_str("| Package | Status | Functions |\n| --- | --- | --- |\n");
    for ((program, status), functions) in &by_program {
        if program == "Stata" {
            continue;
        }
        out.push_str(&format!(
            "| {} | {} | {} |\n",
            cell(program),
            status,
            functions
                .iter()
                .map(|f| format!("`{f}`"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }

    // The targets.
    out.push_str("\n## The four targets\n\n");
    out.push_str("Zeff gives the same result, bit for bit, on every target (section 8.3, point 3), so a function is not measured four times: it is measured where the reference tests run, and held identical everywhere else.\n\n");
    out.push_str("| Target | How it is held |\n| --- | --- |\n");
    for (name, how) in TARGETS {
        out.push_str(&format!(
            "| {name} | {} |\n",
            if how == MEASURED {
                "**measured**: the reference tests run here and give this record, to the last digit"
            } else {
                "**identical**: the conformance cases, every example of every help page among them, give the committed output bit for bit"
            }
        ));
    }
    out.push_str("\nThe measured targets are the machine the record is written on and the test job of continuous integration, which fails unless it measures the same record. The others are held by the identity job of continuous integration on every push, and on any installed engine by `zeff selftest`. The x86-64 target is run at two instruction levels.\n");

    // The limits.
    if limited > 0 {
        out.push_str("\n## Stated limits\n\n");
        out.push_str("A place where a function is known not to meet its class, measured at every build and held within a bound, so that it is said and cannot grow unseen:\n\n");
        out.push_str("| Function | Where | Comparisons | Largest deviation | Held within | Class tolerance |\n| --- | --- | --- | --- | --- | --- |\n");
        for entry in entries {
            for limit in &entry.limits {
                out.push_str(&format!(
                    "| `{}` | {} | {} | {} | {} | {} |\n",
                    entry.function.key,
                    cell(&limit.why),
                    count(limit.cases),
                    deviation(limit.largest),
                    deviation(limit.bound),
                    tolerance(&entry.function.class)
                ));
            }
        }
    }

    // The functions, package by package.
    out.push_str("\n## The functions\n");
    let targets_cell = TARGETS
        .iter()
        .map(|(_, how)| if *how == MEASURED { "M" } else { "I" })
        .collect::<Vec<_>>()
        .join(" ");
    out.push_str(&format!(
        "\nThe last column gives the four targets in the order {}: M for measured, I for identical.\n",
        TARGETS.iter().map(|(name, _)| *name).collect::<Vec<_>>().join(", ")
    ));
    for package in packages {
        let own: Vec<&Entry> = entries
            .iter()
            .filter(|e| e.function.package == package)
            .collect();
        out.push_str(&format!("\n### {package} ({})\n\n", count(own.len())));
        out.push_str("| Function | Class | Compared with | Datasets | Comparisons | Largest deviation | Tolerance | Edge cases | Examples | Not run | Targets |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n");
        for entry in own {
            let with = compared(entry);
            let mut kinds: Vec<String> = Vec::new();
            if !with.programs.is_empty() {
                kinds.push(with.programs.keys().cloned().collect::<Vec<_>>().join(", "));
            }
            for (kind, word) in [
                (Held::Definition, "definition"),
                (Held::ByHand, "by hand"),
                (Held::Stored, "stored"),
                (Held::Itself, "itself"),
            ] {
                if cases_of(entry, &kind) > 0 {
                    kinds.push(word.to_string());
                }
            }
            let datasets: BTreeSet<&str> = entry
                .checks
                .iter()
                .flat_map(|c| c.datasets.iter().map(String::as_str))
                .collect();
            let cases: usize = entry.checks.iter().map(|c| c.cases).sum();
            let largest = match with.largest {
                Some(d) => deviation(d),
                None if entry.function.class == "exact" => "identical".to_string(),
                None => "none measured".to_string(),
            };
            let (not_run, where_installed) = not_run_in_words(entry);
            let mut named = not_run;
            named.extend(
                where_installed
                    .into_iter()
                    .map(|p| format!("{p} (where installed)")),
            );
            out.push_str(&format!(
                "| `{}` | {} | {} | {} | {} | {}{} | {} | {} | {} | {} | {} |\n",
                entry.function.key,
                entry.function.class.replace('_', " "),
                cell(&kinds.join("; ")),
                count(datasets.len()),
                count(cases),
                largest,
                if entry.limits.is_empty() {
                    ""
                } else {
                    " (and a stated limit)"
                },
                tolerance(&entry.function.class),
                count(entry.edges.len()),
                count(entry.function.examples),
                if named.is_empty() {
                    "—".to_string()
                } else {
                    cell(&named.join(", "))
                },
                targets_cell
            ));
        }
    }
    out
}

fn json(text: &str) -> String {
    serde_json::Value::String(text.to_string()).to_string()
}

/// The report as data: the same facts, a function to a line.
pub fn data(entries: &[Entry], release: &str, target: &str) -> String {
    let mut out = String::from("{\"type\": \"validation report\",\n");
    out.push_str(&format!("\"release\": {},\n", json(release)));
    out.push_str(&format!("\"written_on\": {},\n", json(target)));
    out.push_str(&format!(
        "\"targets\": {{{}}},\n",
        TARGETS
            .iter()
            .map(|(name, how)| format!("{}: {}", json(name), json(how)))
            .collect::<Vec<_>>()
            .join(", ")
    ));
    out.push_str("\"functions\": [\n");
    for (at, entry) in entries.iter().enumerate() {
        let with = compared(entry);
        let datasets: BTreeSet<&str> = entry
            .checks
            .iter()
            .flat_map(|c| c.datasets.iter().map(String::as_str))
            .collect();
        let cases: usize = entry.checks.iter().map(|c| c.cases).sum();
        let programs = with
            .programs
            .iter()
            .map(|(program, packages)| {
                format!(
                    "{{\"program\": {}, \"packages\": [{}]}}",
                    json(program),
                    packages
                        .iter()
                        .map(|p| json(p))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        let other: Vec<String> = [
            (Held::Definition, "definition"),
            (Held::ByHand, "by hand"),
            (Held::Stored, "stored"),
            (Held::Itself, "itself"),
        ]
        .iter()
        .filter(|(kind, _)| cases_of(entry, kind) > 0)
        .map(|(_, word)| json(word))
        .collect();
        let not_run = entry
            .not_run
            .iter()
            .map(|n| {
                format!(
                    "{{\"program\": {}, \"status\": {}}}",
                    json(&n.program),
                    json(&n.status)
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        let limits = entry
            .limits
            .iter()
            .map(|l| {
                format!(
                    "{{\"limit\": {}, \"largest_deviation\": {}, \"bound\": {}}}",
                    json(&l.why),
                    json(&format!("{:e}", l.largest)),
                    json(&format!("{:e}", l.bound))
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!(
            "{{\"function\": {}, \"package\": {}, \"class\": {}, \"tolerance\": {}, \"result\": {}, \"programs\": [{programs}], \"held_to\": [{}], \"datasets\": {}, \"comparisons\": {}, \"largest_deviation\": {}, \"edge_cases\": {}, \"examples\": {}, \"limits\": [{limits}], \"not_run\": [{not_run}], \"accuracy\": {}}}{}\n",
            json(&entry.function.key),
            json(&entry.function.package),
            json(&entry.function.class),
            json(tolerance(&entry.function.class)),
            json(result(entry)),
            other.join(", "),
            datasets.len(),
            cases,
            with.largest
                .map_or("null".to_string(), |d| json(&format!("{d:e}"))),
            entry.edges.len(),
            entry.function.examples,
            json(&accuracy(entry)),
            if at + 1 < entries.len() { "," } else { "" }
        ));
    }
    out.push_str("]}\n");
    out
}

/// Two versions of one package, as R writes them in two ways: `3.1-5` and `3.1.5`.
pub fn same_version(a: &str, b: &str) -> bool {
    a.replace('-', ".") == b.replace('-', ".")
}

/// The packages of R and the versions `tests/reference/r/install.R` installs: the pairs of
/// its line `wanted <- c(name = "version", ...)`.
pub fn pinned_packages(install: &str) -> Vec<(String, String)> {
    let Some(start) = install.find("wanted <- c(") else {
        return Vec::new();
    };
    let rest = &install[start + "wanted <- c(".len()..];
    let Some(end) = rest.find(')') else {
        return Vec::new();
    };
    rest[..end]
        .split(',')
        .filter_map(|pair| {
            let (name, version) = pair.split_once('=')?;
            Some((
                name.trim().to_string(),
                version.trim().trim_matches('"').to_string(),
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::validation::{Checked, Function, Limit, NotRun};

    fn entry(key: &str, class: &str) -> Entry {
        Entry {
            function: Function {
                key: key.to_string(),
                package: "stats".to_string(),
                class: class.to_string(),
                examples: 3,
                equivalent: String::new(),
            },
            checks: Vec::new(),
            edges: Vec::new(),
            limits: Vec::new(),
            not_run: Vec::new(),
            gaps: Vec::new(),
        }
    }

    fn check(
        reference: &str,
        software: &str,
        datasets: &[&str],
        cases: usize,
        largest: Option<f64>,
    ) -> Checked {
        Checked {
            reference: reference.to_string(),
            software: software.to_string(),
            packages: Vec::new(),
            datasets: datasets.iter().map(|d| d.to_string()).collect(),
            cases,
            largest,
        }
    }

    #[test]
    fn a_program_is_named_by_its_short_name_and_version() {
        assert_eq!(program("R version 4.6.0 (2026-04-24)"), "R 4.6.0");
        assert_eq!(program("R 4.6.0"), "R 4.6.0");
        assert_eq!(
            program("Python 3.14.8, decimal module at 70 digits"),
            "Python 3.14.8"
        );
        assert_eq!(
            program(
                "Python statistics module (standard library), exact rational arithmetic (Python 3.14.8)"
            ),
            "Python 3.14.8"
        );
        assert_eq!(program("Python csv module (standard library)"), "Python");
        assert_eq!(held(zeff_validation::STORED, "anything"), Held::Stored);
        assert_eq!(
            held("r/t_test.json", "R 4.6.0"),
            Held::Program("R 4.6.0".to_string())
        );
    }

    #[test]
    fn numbers_are_written_for_a_reader() {
        assert_eq!(count(7), "7");
        assert_eq!(count(1245), "1,245");
        assert_eq!(count(3_472_058), "3,472,058");
        assert_eq!(deviation(0.0), "0");
        assert_eq!(deviation(3.6140204867044714e-13), "3.6e-13");
        assert_eq!(deviation(1e-7), "1e-7");
        assert_eq!(release("0.10.0-dev"), "0.10.0");
        assert_eq!(release("0.10.0"), "0.10.0");
        assert!(same_version("3.1-5", "3.1.5"));
        assert!(!same_version("2.0.3", "2.0.4"));
        assert_eq!(
            pinned_packages("x\nwanted <- c(car = \"3.1-5\", psych = \"2.6.9\")\nmore\n"),
            [
                ("car".to_string(), "3.1-5".to_string()),
                ("psych".to_string(), "2.6.9".to_string())
            ]
        );
    }

    #[test]
    fn the_accuracy_part_says_what_was_measured_and_what_was_not_run() {
        let mut t = entry("t_test", "closed_form");
        t.checks = vec![
            check(
                "r/t_test.json",
                "R version 4.6.0 (2026-04-24)",
                &["wages", "sleep"],
                89,
                Some(3.6e-13),
            ),
            check(zeff_validation::STORED, "stored", &["wages"], 8, None),
        ];
        t.edges = vec![("edge cases".into(), "no rows".into(), "Z0401".into())];
        t.not_run = vec![
            NotRun {
                program: "Stata".to_string(),
                named: "ttest".to_string(),
                script: Some("tests/reference/stata/stats.do".to_string()),
                status: crate::validation::NOT_RUN.to_string(),
            },
            NotRun {
                program: "pROC".to_string(),
                named: "pROC::roc()".to_string(),
                script: None,
                status: crate::validation::WHERE_INSTALLED.to_string(),
            },
        ];
        assert_eq!(
            accuracy(&t),
            "held within a relative 1e-6 of its reference. Compared with R 4.6.0 on 2 datasets in 89 comparisons, the largest deviation 3.6e-13. Held to the output stored with its tests, in 8 cases. 1 edge case is stored with what the function does on it. The 3 examples of this page give the same output on every target. Checked where it is installed: pROC. Not run: Stata (ttest; its script is written)"
        );
        // An exact function agrees, and a construct with nothing to compare is not named.
        let mut select = entry("select", "exact");
        select.checks = vec![check("r/frames.json", "R 4.6.0", &["wages"], 14, None)];
        select.not_run = vec![NotRun {
            program: "Stata".to_string(),
            named: "display".to_string(),
            script: None,
            status: crate::validation::NOTHING_TO_COMPARE.to_string(),
        }];
        let text = accuracy(&select);
        assert!(text.starts_with("held to its reference exactly. Compared with R 4.6.0 on 1 dataset in 14 comparisons, every one in agreement."), "{text}");
        assert!(!text.contains("Not run"), "{text}");
        // A stated limit is given with its bound.
        let mut f = entry("dist.f", "distribution");
        f.limits = vec![Limit {
            reference: "far_tails.json".to_string(),
            why: "a parameter above 100,000".to_string(),
            cases: 60,
            largest: 8.7e-9,
            bound: 1e-7,
        }];
        assert!(accuracy(&f).contains("A stated limit, a parameter above 100,000: the largest deviation there is 8.7e-9, held within 1e-7"));
        assert_eq!(result(&f), "within, with a stated limit");
    }

    /// A function of the class exact that carries computed numbers says so, on its page and
    /// in the report: "exact" beside a deviation is not left to read as a contradiction.
    #[test]
    fn a_function_of_the_class_exact_that_carries_numbers_says_so() {
        let mut reads = entry("std_errors", "exact");
        reads.checks = vec![check("r/reg.json", "R 4.6.0", &["wages"], 422, Some(2e-12))];
        let mut same = entry("select", "exact");
        same.checks = vec![check("r/data.json", "R 4.6.0", &["wages"], 9, None)];
        let mut nought = entry("n_obs", "exact");
        nought.checks = vec![check("r/reg.json", "R 4.6.0", &["wages"], 98, Some(0.0))];
        assert_eq!(carries(&reads), Some(2e-12));
        assert_eq!(carries(&same), None);
        assert_eq!(carries(&nought), None);
        assert_eq!(carries(&entry("t_test", "closed_form")), None);
        let page = accuracy(&reads);
        assert!(
            page.starts_with(
                "the class is of what it selects and arranges; the numbers it carries are computed ones, and stand within a relative 1e-6 of their reference. Compared with R 4.6.0 on 1 dataset in 422 comparisons, the largest deviation 2e-12."
            ),
            "{page}"
        );
        assert!(accuracy(&same).starts_with("held to its reference exactly. "));
        assert!(accuracy(&nought).starts_with("held to its reference exactly. "));
        // Beyond the closed-form class the page claims nothing of it.
        let mut far = entry("far", "exact");
        far.checks = vec![check("r/far.json", "R 4.6.0", &["wages"], 3, Some(1e-3))];
        assert!(accuracy(&far).starts_with("held to its reference exactly. "));
        let entries = [reads, same, nought];
        let text = report(&entries, "0.10.0", "macos-arm64", &[]);
        assert!(
            text.contains(
                "1 function of the class exact shows a deviation all the same: `std_errors`. "
            ),
            "{text}"
        );
        assert!(
            text.contains(
                "The largest is 2e-12, within the relative 1e-6 of the closed-form class.\n"
            ),
            "{text}"
        );
        let none = report(&entries[1..], "0.10.0", "macos-arm64", &[]);
        assert!(!none.contains("all the same"), "{none}");
    }

    #[test]
    fn the_report_differs_between_targets_only_in_the_line_that_names_one() {
        let mut t = entry("t_test", "closed_form");
        t.checks = vec![check(
            "r/t_test.json",
            "R 4.6.0",
            &["wages", "sleep"],
            89,
            Some(3.6e-13),
        )];
        let mut stored = Checked {
            packages: vec![("emmeans".to_string(), "2.0.3".to_string())],
            ..check("r/posthoc.json", "R 4.6.0", &["wages"], 4, Some(1e-14))
        };
        stored.datasets.push("firms".to_string());
        let mut p = entry("posthoc", "closed_form");
        p.checks = vec![stored];
        let entries = [t, p];
        let pinned = [("emmeans".to_string(), "2.0.4".to_string())];
        let mac = report(&entries, "0.10.0", "macos-arm64", &pinned);
        let linux = report(&entries, "0.10.0", "linux-x86-64", &pinned);
        assert_ne!(mac, linux);
        assert_eq!(without_its_target(&mac), without_its_target(&linux));
        assert!(mac.contains("| `t_test` | closed form | R 4.6.0 | 2 | 89 | 3.6e-13 | 1e-6 | 0 | 3 | — | M I M I |"), "{mac}");
        assert!(
            mac.contains(
                "emmeans: the committed files were made with 2.0.3, and 2.0.4 is installed"
            ),
            "{mac}"
        );
        assert!(mac.contains("**Stata: not run.**"));
        let data_mac = data(&entries, "0.10.0", "macos-arm64");
        let data_linux = data(&entries, "0.10.0", "linux-x86-64");
        assert_eq!(
            without_its_target(&data_mac),
            without_its_target(&data_linux)
        );
        let parsed: serde_json::Value = serde_json::from_str(&data_mac).unwrap();
        assert_eq!(parsed["functions"][0]["comparisons"], 89);
        assert_eq!(parsed["functions"][0]["result"], "within");
    }
}
