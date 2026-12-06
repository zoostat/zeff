//! `cargo run -p xtask -- validation`: the validation record (Engine and Project
//! Specification, section 13; release 0.10.0, step 45). One entry for every function the
//! engine implements: its accuracy class, and for each reference file it was compared with,
//! the program that made the file and its version, the datasets, the number of comparisons
//! and the largest deviation; the edge cases with what the function does on each; and the
//! gaps, which are what the entry still lacks; and the references the catalogue names for it
//! that were not run (step 46i): Stata, whose scripts are written and wait for a licence
//! (`tests/reference/stata/`), and any package of R that no reference file of the function
//! names. A reference that was not run is said to be so, never left blank.
//!
//! The record is measured, not written: the reference tests say what they compare through
//! the recorder (`tools/zeff-validation`) and the routine of a step runs them with the
//! folder `target/validation` named, a file to a test program. This command gathers those
//! files with the catalogue and the reference files into `docs/validation/record.json`;
//! with `--check` it writes nothing and fails if the file kept differs from what the last
//! run of the tests measured, which is a part of the routine.
//!
//! `docs/validation/gaps.txt` names the functions whose entry has a gap. It is kept by
//! hand and only grows shorter: a function with a gap that the list lacks fails the tests,
//! and so does a function of the list with no gap left.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::Value as Json;
use zeff_engine::help::called_on;
use zeff_engine::registry::registry;

/// One line a test wrote: a comparison, or the outcome of an edge case.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub function: String,
    pub reference: String,
    pub dataset: String,
    pub what: String,
    pub kind: Kind,
    /// How many comparisons the line stands for: one, or the number a test gives for a run
    /// of comparisons it made and asserted without a line for each.
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// Within a tolerance, this far from the reference.
    Close(f64),
    /// The reference's value exactly.
    Same,
    /// An edge case and what the function does on it.
    Edge(String),
    /// A stated limit of the function: this far from the reference, within this bound, for
    /// this reason.
    Limit {
        deviation: f64,
        bound: f64,
        why: String,
    },
}

/// A function the engine implements, as the record names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Function {
    /// Its name, with what it is called on where another function shares the name
    /// (`max of a frame`), as a help page is asked for.
    pub key: String,
    pub package: String,
    /// The accuracy class of the catalogue.
    pub class: String,
    /// How many examples its help page has. Every one is run in the conformance case
    /// `help/examples`, whose result is compared bit for bit on every target, so this is
    /// what the function has in the run on the four targets.
    pub examples: usize,
    /// What the catalogue says R and Stata call it (the column `equivalent`).
    pub equivalent: String,
}

/// The tolerance of an accuracy class against the reference (section 13): the relative
/// deviation allowed, or the words of the class where it is no number.
pub fn tolerance(class: &str) -> &'static str {
    match class {
        "closed_form" => "1e-6",
        "distribution" => "1e-12",
        "iterative" => "1e-4",
        "exact" => "identical",
        "stochastic" => "reproduces itself with the same seed",
        _ => "outside the guarantees",
    }
}

/// What one reference file says of one function.
#[derive(Debug, Clone, PartialEq)]
pub struct Checked {
    pub reference: String,
    /// The program that made the file, with its version, as the file names it.
    pub software: String,
    /// The packages of that program the file names, each with its version.
    pub packages: Vec<(String, String)>,
    pub datasets: Vec<String>,
    /// How many comparisons were made.
    pub cases: usize,
    /// The largest deviation of a number from the reference; `None` when every comparison
    /// was of values that must be the same.
    pub largest: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub function: Function,
    pub checks: Vec<Checked>,
    /// The edge cases: the dataset, the case, the outcome.
    pub edges: Vec<(String, String, String)>,
    /// The stated limits: places where the function is known not to meet its class.
    pub limits: Vec<Limit>,
    /// The references the catalogue names for the function that were not run.
    pub not_run: Vec<NotRun>,
    pub gaps: Vec<&'static str>,
}

/// A reference the catalogue names for a function and that no comparison of the record was
/// made with: the program (`Stata`, or a package of R), what the catalogue calls the
/// function there, the script that is written for it where there is one, and its status,
/// `not run`, or `nothing to compare` for a construct of the language with no value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotRun {
    pub program: String,
    pub named: String,
    pub script: Option<String>,
    pub status: String,
}

/// The statuses a line of `tests/reference/stata/scripts.csv` may have until the script is
/// run; after that the line holds the version of Stata that ran it, which begins `Stata `.
pub const NOT_RUN: &str = "not run";
pub const NOTHING_TO_COMPARE: &str = "nothing to compare";
/// A package of R that a reference script calls only if it finds it (`requireNamespace`): the
/// script's own figures are then checked against the package's, on the machines that have it.
pub const WHERE_INSTALLED: &str = "checked where it is installed";

/// What a reference script does with a package of R.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Use {
    /// It does not call it.
    None,
    /// It calls it where it is installed, and runs without it.
    WhereInstalled,
    /// It loads it: the reference was made with it.
    Loaded,
}

/// What the text of an R script does with a package: `library(package)` loads it, whatever
/// stands around the call; `requireNamespace("package"` calls it where it is installed; and
/// a call written `package::name(` outside a comment needs it as loading does.
pub fn use_of(script: &str, package: &str) -> Use {
    let called = format!("{package}::");
    let in_code = script.lines().any(|line| {
        let code = line.split('#').next().unwrap_or("");
        code.match_indices(&called).any(|(at, _)| {
            // The package's own name, not the end of a longer one.
            !code[..at].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '.')
        })
    });
    if script.contains(&format!("library({package})")) {
        Use::Loaded
    } else if script.contains(&format!("requireNamespace(\"{package}\"")) {
        Use::WhereInstalled
    } else if in_code {
        Use::Loaded
    } else {
        Use::None
    }
}

/// A line of the list of Stata scripts: the script that holds the function, none for a
/// construct with no value, and the status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StataLine {
    pub script: Option<String>,
    pub status: String,
}

/// The programs the catalogue's column of equivalents names for a function, each with the
/// words of the catalogue: `Stata` for the part that begins with that word, and every
/// package of R written before `::`. R itself is not among them: it is what the reference
/// files are made with.
pub fn named_programs(equivalent: &str) -> Vec<(String, String)> {
    let mut named: Vec<(String, String)> = Vec::new();
    for part in equivalent.split(';') {
        let part = part.trim();
        if let Some(commands) = part.strip_prefix("Stata ") {
            named.push(("Stata".to_string(), commands.trim().to_string()));
            continue;
        }
        // Stata named after another program in one part: `moments::skewness() and Stata
        // summarize, detail`.
        let part = match part.split_once(" and Stata ") {
            Some((before, commands)) => {
                named.push(("Stata".to_string(), commands.trim().to_string()));
                before
            }
            None => part,
        };
        let mut rest = part;
        while let Some(at) = rest.find("::") {
            let before = &rest[..at];
            let start = before
                .rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '.'))
                .map_or(0, |i| i + 1);
            let package = &before[start..];
            if !package.is_empty() && !named.iter().any(|(program, _)| program == package) {
                named.push((package.to_string(), part.to_string()));
            }
            rest = &rest[at + 2..];
        }
    }
    named
}

/// The list of Stata scripts as its file keeps it: a heading, then `function,script,status`
/// to a line, the script empty for a construct with no value to compare.
pub fn stata_lines(text: &str) -> Result<BTreeMap<String, StataLine>, String> {
    let mut lines = BTreeMap::new();
    for (at, line) in text.lines().enumerate().skip(1) {
        if line.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split(',').map(str::trim).collect();
        let [function, script, status] = fields[..] else {
            return Err(format!(
                "line {}: three fields are wanted, `{line}`",
                at + 1
            ));
        };
        let line = StataLine {
            script: (!script.is_empty()).then(|| script.to_string()),
            status: status.to_string(),
        };
        if lines.insert(function.to_string(), line).is_some() {
            return Err(format!("line {}: `{function}` is listed twice", at + 1));
        }
    }
    Ok(lines)
}

/// Whether a script holds a function's section: the words of its opening line, none when it
/// has no such section, or why the script could not be read.
pub type Section<'a> = dyn Fn(&str, &str) -> Result<Option<String>, String> + 'a;

/// Give every entry the references its function names that were not run, and say what is
/// wrong with the list of Stata scripts: a function that names Stata and has no line, a
/// line for no function, a status that is none of the two, a script that is missing or does
/// not hold the function's section (`has_section` says whether a script does). A package of
/// R was run when a reference file of the function names it or the script that writes the
/// file loads it (`uses` says what the script of a reference file does with a package); a
/// reference file does not always name every package its script loads.
pub fn mark_not_run(
    entries: &mut [Entry],
    stata: &BTreeMap<String, StataLine>,
    has_section: &Section<'_>,
    uses: &dyn Fn(&str, &str) -> Use,
) -> Vec<String> {
    let mut problems = Vec::new();
    let known: BTreeSet<&str> = entries.iter().map(|e| e.function.key.as_str()).collect();
    for function in stata.keys() {
        if !known.contains(function.as_str()) {
            problems.push(format!(
                "tests/reference/stata/scripts.csv lists `{function}`, which is no function of the engine as the record names them"
            ));
        }
    }
    for entry in entries.iter_mut() {
        let key = entry.function.key.clone();
        let used: BTreeSet<&str> = entry
            .checks
            .iter()
            .flat_map(|c| c.packages.iter().map(|(name, _)| name.as_str()))
            .collect();
        let mut not_run = Vec::new();
        let mut named = named_programs(&entry.function.equivalent);
        // A function the scripts hold though the catalogue names no command for it.
        if stata.contains_key(&key) && !named.iter().any(|(program, _)| program == "Stata") {
            named.push(("Stata".to_string(), String::new()));
        }
        for (program, words) in named {
            if program != "Stata" {
                let by_a_script = entry
                    .checks
                    .iter()
                    .map(|c| uses(&c.reference, &program))
                    .max()
                    .unwrap_or(Use::None);
                let status = match by_a_script {
                    _ if used.contains(program.as_str()) => continue,
                    Use::Loaded => continue,
                    Use::WhereInstalled => WHERE_INSTALLED,
                    Use::None => NOT_RUN,
                };
                not_run.push(NotRun {
                    program,
                    named: words,
                    script: None,
                    status: status.to_string(),
                });
                continue;
            }
            let Some(line) = stata.get(&key) else {
                problems.push(format!(
                    "`{key}` names Stata's `{words}` in the catalogue, and tests/reference/stata/scripts.csv has no line for it"
                ));
                continue;
            };
            let mut words = words;
            match (&line.script, line.status.as_str()) {
                (None, NOTHING_TO_COMPARE) => {}
                (Some(script), NOT_RUN) => match has_section(script, &key) {
                    Ok(Some(of_the_script)) => {
                        if words.is_empty() {
                            words = of_the_script;
                        }
                    }
                    Ok(None) => problems.push(format!(
                        "tests/reference/stata/{script} has no section `* == {key} ==`, which scripts.csv says it holds"
                    )),
                    Err(problem) => {
                        problems.push(format!("tests/reference/stata/{script}: {problem}"));
                    }
                },
                // A script that has been run: its line holds the version, and the function
                // is then compared by a test, not named here.
                (Some(_), status) if status.starts_with("Stata ") => continue,
                _ => problems.push(format!(
                    "tests/reference/stata/scripts.csv: `{key}` has the status `{}`{}, which is neither `{NOT_RUN}` with a script nor `{NOTHING_TO_COMPARE}` without one",
                    line.status,
                    if line.script.is_some() { " and a script" } else { " and no script" }
                )),
            }
            not_run.push(NotRun {
                program,
                named: words,
                script: line
                    .script
                    .as_ref()
                    .map(|s| format!("tests/reference/stata/{s}")),
                status: line.status.clone(),
            });
        }
        entry.not_run = not_run;
    }
    problems
}

/// The words after `Stata:` on the line that opens a function's section of a script,
/// `* == t_test == Stata: ttest`; `None` when the script has no such section.
pub fn section_of(script: &str, function: &str) -> Option<String> {
    let opening = format!("* == {function} ==");
    script.lines().find_map(|line| {
        let rest = line.trim().strip_prefix(&opening)?;
        Some(
            rest.trim()
                .strip_prefix("Stata:")
                .unwrap_or(rest)
                .trim()
                .to_string(),
        )
    })
}

/// A limit of a function, stated by its tests and measured by them: the reference file, the
/// reason, how many comparisons, the largest deviation among them and the bound they are
/// held to. A limit is no gap: it is known, said and kept from growing.
#[derive(Debug, Clone, PartialEq)]
pub struct Limit {
    pub reference: String,
    pub why: String,
    pub cases: usize,
    pub largest: f64,
    pub bound: f64,
}

/// The gaps an entry can have. The first, the third and the fourth are those of the planning
/// of release 0.10.0 (ruling 6). The second follows from what the record is for: a function
/// whose class allows a deviation (closed form, distribution, iterative) has been held to
/// that class only when a deviation was measured, and a comparison of printed figures, which
/// agree or do not, measures none.
pub const NOT_COMPARED: &str = "not compared with a reference";
pub const NO_DEVIATION: &str = "no deviation measured";
pub const ONE_DATASET: &str = "one dataset only";
pub const NO_EDGE_CASE: &str = "no edge case";

/// Whether the tolerance of a class is a number, so that a deviation is owed.
pub fn measured_class(class: &str) -> bool {
    tolerance(class).parse::<f64>().is_ok()
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the workspace root")
}

/// The folder the routine names for the recorder.
pub fn measured_folder(root: &Path) -> PathBuf {
    root.join("target/validation")
}

/// The functions of the engine, in the catalogue's order.
pub fn functions() -> Result<Vec<Function>, String> {
    let registry = registry().map_err(|e| format!("{e:?}"))?;
    Ok(registry
        .functions()
        .iter()
        .map(|f| {
            let key = if registry.named(f.spec.name).len() > 1 {
                format!("{} {}", f.spec.name, called_on(&f.spec))
            } else {
                f.spec.name.to_string()
            };
            Function {
                key,
                package: f.spec.package.to_string(),
                class: f.row.accuracy.clone(),
                examples: f.doc.examples.len(),
                equivalent: f.row.equivalent.clone(),
            }
        })
        .collect())
}

/// One line of a test program's file.
pub fn parse_line(text: &str) -> Result<Line, String> {
    let json: Json = serde_json::from_str(text).map_err(|e| format!("{e}: {text}"))?;
    let field = |name: &str| -> Result<String, String> {
        json[name]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| format!("no `{name}` in {text}"))
    };
    let kind = match field("kind")?.as_str() {
        "close" => Kind::Close(
            field("deviation")?
                .parse()
                .map_err(|e| format!("{e}: {text}"))?,
        ),
        "same" => Kind::Same,
        "edge" => Kind::Edge(field("outcome")?),
        "limit" => Kind::Limit {
            deviation: field("deviation")?
                .parse()
                .map_err(|e| format!("{e}: {text}"))?,
            bound: field("bound")?
                .parse()
                .map_err(|e| format!("{e}: {text}"))?,
            why: field("why")?,
        },
        other => return Err(format!("a line of kind `{other}`: {text}")),
    };
    let count = match &json["count"] {
        Json::Null => 1,
        given => given
            .as_u64()
            .filter(|n| *n > 0)
            .ok_or_else(|| format!("a count that is no number above nought: {text}"))?
            as usize,
    };
    Ok(Line {
        count,
        function: field("function")?,
        reference: field("reference")?,
        dataset: field("dataset")?,
        what: field("what")?,
        kind,
    })
}

/// Every line of every file of the folder, the files in the order of their names.
pub fn read_measured(folder: &Path) -> Result<Vec<Line>, String> {
    let entries = std::fs::read_dir(folder).map_err(|e| {
        format!(
            "{}: {e}; the routine of a step writes it (`cargo run --locked -p xtask -- routine`)",
            folder.display()
        )
    })?;
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == "jsonl"))
        .collect();
    files.sort();
    let mut lines = Vec::new();
    for file in files {
        let text =
            std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            lines.push(parse_line(line).map_err(|e| format!("{}: {e}", file.display()))?);
        }
    }
    Ok(lines)
}

/// The program that made a reference file, with its version, and the packages of it that the
/// file names, each with its version.
pub type Software = (String, Vec<(String, String)>);

/// The program that made a reference file and the packages it names, read from the file's
/// own account of itself: its `reference` record, or `software` at its top.
pub fn software_of(text: &str) -> Result<Software, String> {
    let json: Json = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let block = if json["reference"].is_object() {
        &json["reference"]
    } else {
        &json
    };
    let mut software = block["software"]
        .as_str()
        .ok_or("the file does not name the program that made it")?
        .to_string();
    // The version of Python, where the file gives it apart from the words on the program:
    // a release names the exact version of every reference (section 13).
    if let Some(python) = block["python"].as_str()
        && !software.contains(python)
    {
        software = format!("{software} (Python {python})");
    }
    let mut packages = Vec::new();
    if let Some(fields) = json["reference"].as_object() {
        for (name, value) in fields {
            // `python` is the version of the program, taken into `software` above.
            if !["software", "note", "python"].contains(&name.as_str())
                && let Some(version) = value.as_str()
            {
                packages.push((name.clone(), version.to_string()));
            }
        }
    }
    packages.sort();
    Ok((software, packages))
}

/// The record: an entry for every function, from the lines the tests wrote. A line that
/// names a function the engine has not, or a reference file that is not there, is a fault
/// of the test that wrote it and is returned as a problem.
pub fn build(
    functions: &[Function],
    lines: &[Line],
    software: &dyn Fn(&str) -> Result<Software, String>,
) -> (Vec<Entry>, Vec<String>) {
    let mut problems: BTreeSet<String> = BTreeSet::new();
    let known: BTreeSet<&str> = functions.iter().map(|f| f.key.as_str()).collect();
    for line in lines {
        if !known.contains(line.function.as_str()) {
            problems.insert(format!(
                "a test checks `{}`, which is no function of the engine as the record names them",
                line.function
            ));
        }
    }
    let mut entries = Vec::new();
    for function in functions {
        let own: Vec<&Line> = lines
            .iter()
            .filter(|l| l.function == function.key)
            .collect();
        let mut by_reference: BTreeMap<&str, Vec<&Line>> = BTreeMap::new();
        let mut edges: BTreeSet<(String, String, String)> = BTreeSet::new();
        let mut limits: BTreeMap<(&str, &str), Limit> = BTreeMap::new();
        for line in &own {
            match &line.kind {
                Kind::Edge(outcome) => {
                    edges.insert((line.dataset.clone(), line.what.clone(), outcome.clone()));
                }
                Kind::Limit {
                    deviation,
                    bound,
                    why,
                } => {
                    let limit = limits
                        .entry((line.reference.as_str(), why.as_str()))
                        .or_insert_with(|| Limit {
                            reference: line.reference.clone(),
                            why: why.clone(),
                            cases: 0,
                            largest: 0.0,
                            bound: 0.0,
                        });
                    limit.cases += 1;
                    limit.largest = limit.largest.max(*deviation);
                    limit.bound = limit.bound.max(*bound);
                }
                _ => by_reference.entry(&line.reference).or_default().push(line),
            }
        }
        let mut checks = Vec::new();
        let mut datasets_of_all: BTreeSet<&str> = BTreeSet::new();
        for (reference, compared) in by_reference {
            let (program, packages) = match software(reference) {
                Ok(found) => found,
                Err(problem) => {
                    problems.insert(format!("tests/reference/{reference}: {problem}"));
                    continue;
                }
            };
            let datasets: BTreeSet<&str> = compared.iter().map(|l| l.dataset.as_str()).collect();
            datasets_of_all.extend(&datasets);
            let largest = compared
                .iter()
                .filter_map(|l| match l.kind {
                    Kind::Close(deviation) => Some(deviation),
                    _ => None,
                })
                .fold(None, |most: Option<f64>, d| {
                    Some(most.map_or(d, |m| m.max(d)))
                });
            checks.push(Checked {
                reference: reference.to_string(),
                software: program,
                packages,
                datasets: datasets.into_iter().map(str::to_string).collect(),
                cases: compared.iter().map(|l| l.count).sum(),
                largest,
            });
        }
        let mut gaps = Vec::new();
        if checks.is_empty() {
            gaps.push(NOT_COMPARED);
        } else {
            if measured_class(&function.class) && checks.iter().all(|c| c.largest.is_none()) {
                gaps.push(NO_DEVIATION);
            }
            if datasets_of_all.len() < 2 {
                gaps.push(ONE_DATASET);
            }
        }
        if edges.is_empty() {
            gaps.push(NO_EDGE_CASE);
        }
        entries.push(Entry {
            function: function.clone(),
            checks,
            edges: edges.into_iter().collect(),
            limits: limits.into_values().collect(),
            not_run: Vec::new(),
            gaps,
        });
    }
    (entries, problems.into_iter().collect())
}

fn json(text: &str) -> String {
    Json::String(text.to_string()).to_string()
}

fn list(items: impl IntoIterator<Item = String>) -> String {
    items.into_iter().collect::<Vec<_>>().join(", ")
}

/// The record as the file keeps it: one function to a line, so that a change reads as the
/// lines of the functions it touches. A deviation is written in the shortest form that
/// reads back to the same number; `tolerance` is that of the function's class, and
/// `examples` the examples of its page, which the conformance suite runs on every target;
/// `limits` are the places where the function is known not to meet its class, each with what
/// was measured there and the bound it is held to.
pub fn render(entries: &[Entry]) -> String {
    let mut out = String::from("{\"type\": \"validation\", \"functions\": [\n");
    for (at, entry) in entries.iter().enumerate() {
        let checks = list(entry.checks.iter().map(|c| {
            let packages = list(
                c.packages
                    .iter()
                    .map(|(name, version)| format!("{}: {}", json(name), json(version))),
            );
            format!(
                "{{\"reference\": {}, \"software\": {}, \"packages\": {{{packages}}}, \"datasets\": [{}], \"cases\": {}, \"largest_deviation\": {}}}",
                json(&c.reference),
                json(&c.software),
                list(c.datasets.iter().map(|d| json(d))),
                c.cases,
                c.largest
                    .map_or("null".to_string(), |d| json(&format!("{d:e}"))),
            )
        }));
        let edges = list(entry.edges.iter().map(|(dataset, case, outcome)| {
            format!(
                "{{\"dataset\": {}, \"case\": {}, \"outcome\": {}}}",
                json(dataset),
                json(case),
                json(outcome)
            )
        }));
        let limits = list(entry.limits.iter().map(|l| {
            format!(
                "{{\"reference\": {}, \"limit\": {}, \"cases\": {}, \"largest_deviation\": {}, \"bound\": {}}}",
                json(&l.reference),
                json(&l.why),
                l.cases,
                json(&format!("{:e}", l.largest)),
                json(&format!("{:e}", l.bound)),
            )
        }));
        let not_run = list(entry.not_run.iter().map(|n| {
            format!(
                "{{\"program\": {}, \"named\": {}, \"script\": {}, \"status\": {}}}",
                json(&n.program),
                json(&n.named),
                n.script.as_ref().map_or("null".to_string(), |s| json(s)),
                json(&n.status)
            )
        }));
        out.push_str(&format!(
            "{{\"function\": {}, \"package\": {}, \"class\": {}, \"tolerance\": {}, \"examples\": {}, \"checks\": [{checks}], \"edge_cases\": [{edges}], \"limits\": [{limits}], \"not_run\": [{not_run}], \"gaps\": [{}]}}{}\n",
            json(&entry.function.key),
            json(&entry.function.package),
            json(&entry.function.class),
            json(tolerance(&entry.function.class)),
            entry.function.examples,
            list(entry.gaps.iter().map(|g| json(g))),
            if at + 1 < entries.len() { "," } else { "" },
        ));
    }
    out.push_str("]}\n");
    out
}

/// The record's file, and the list of the functions with a gap.
pub fn record_path(root: &Path) -> PathBuf {
    root.join("docs/validation/record.json")
}

pub fn gaps_path(root: &Path) -> PathBuf {
    root.join("docs/validation/gaps.txt")
}

/// The functions `gaps.txt` names: a name to a line, `#` beginning a comment.
pub fn listed_gaps(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_string)
        .collect()
}

/// What the list and the record disagree on: a function with a gap that the list lacks, a
/// function of the list with no gap, a name of the list that is no function.
pub fn list_against_record(listed: &[String], entries: &[Entry]) -> Vec<String> {
    let mut problems = Vec::new();
    for entry in entries {
        let is_listed = listed.contains(&entry.function.key);
        if !entry.gaps.is_empty() && !is_listed {
            problems.push(format!(
                "`{}` has a gap ({}) and docs/validation/gaps.txt does not name it",
                entry.function.key,
                entry.gaps.join("; ")
            ));
        }
        if entry.gaps.is_empty() && is_listed {
            problems.push(format!(
                "`{}` has no gap left: take its line out of docs/validation/gaps.txt",
                entry.function.key
            ));
        }
    }
    for name in listed {
        if !entries.iter().any(|e| &e.function.key == name) {
            problems.push(format!(
                "docs/validation/gaps.txt names `{name}`, which is no function of the engine"
            ));
        }
    }
    problems
}

/// The record measured by the last run of the tests, or what stands in its way.
fn measured(root: &Path) -> Result<Vec<Entry>, Vec<String>> {
    let functions = functions().map_err(|e| vec![e])?;
    let lines = read_measured(&measured_folder(root)).map_err(|e| vec![e])?;
    let software = |reference: &str| -> Result<Software, String> {
        // The stochastic class is held to itself, and has no file.
        if reference == zeff_validation::ITSELF {
            return Ok((
                "the engine itself, run again with the same seed".to_string(),
                Vec::new(),
            ));
        }
        if reference == zeff_validation::STORED {
            return Ok((
                "the output stored with the test, read when it was stored".to_string(),
                Vec::new(),
            ));
        }
        if reference == zeff_validation::BY_HAND {
            return Ok((
                "the definition, worked by hand on the graphs of the textbooks".to_string(),
                Vec::new(),
            ));
        }
        // A function its definition fixes, held to a second algorithm that tries every case.
        if reference == zeff_validation::DEFINITION {
            return Ok((
                "the definition, by a second algorithm that tries every case".to_string(),
                Vec::new(),
            ));
        }
        let path = root.join("tests/reference").join(reference);
        let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        software_of(&text)
    };
    let (mut entries, mut problems) = build(&functions, &lines, &software);
    // The references named and not run: the list of Stata scripts, and each script's text.
    let folder = root.join("tests/reference/stata");
    match std::fs::read_to_string(folder.join("scripts.csv"))
        .map_err(|e| e.to_string())
        .and_then(|text| stata_lines(&text))
    {
        Ok(stata) => {
            let has_section = |script: &str, function: &str| -> Result<Option<String>, String> {
                let text =
                    std::fs::read_to_string(folder.join(script)).map_err(|e| e.to_string())?;
                Ok(section_of(&text, function))
            };
            // The script that writes a reference file stands beside it under the same name.
            let uses = |reference: &str, package: &str| -> Use {
                let Some(name) = reference.strip_suffix(".json") else {
                    return Use::None;
                };
                std::fs::read_to_string(root.join("tests/reference").join(format!("{name}.R")))
                    .map_or(Use::None, |script| use_of(&script, package))
            };
            problems.extend(mark_not_run(&mut entries, &stata, &has_section, &uses));
        }
        Err(problem) => problems.push(format!("tests/reference/stata/scripts.csv: {problem}")),
    }
    if problems.is_empty() {
        Ok(entries)
    } else {
        Err(problems)
    }
}

/// The files printed from the record, each with its text and whether it holds the line that
/// names the target it was written on: the Accuracy parts, the report of this release and
/// the report's data.
pub fn printed_from(root: &Path, entries: &[Entry]) -> Vec<(PathBuf, String, bool)> {
    let folder = root.join("docs/validation");
    let release = crate::report::release(zeff_engine::VERSION);
    let target = crate::report::this_target();
    let pinned = std::fs::read_to_string(root.join("tests/reference/r/install.R"))
        .map(|text| crate::report::pinned_packages(&text))
        .unwrap_or_default();
    vec![
        (
            folder.join("accuracy.txt"),
            crate::report::accuracy_file(entries),
            false,
        ),
        (
            folder.join(format!("{release}.md")),
            crate::report::report(entries, release, &target, &pinned),
            true,
        ),
        (
            folder.join(format!("{release}.json")),
            crate::report::data(entries, release, &target),
            true,
        ),
    ]
}

/// The files printed from the record that are not what the record prints now. A report is
/// the same on every target but for the line that says where it was written, which is
/// passed over.
pub fn stale_prints(printed: &[(PathBuf, String, bool)]) -> Vec<PathBuf> {
    printed
        .iter()
        .filter(|(file, text, names_its_target)| {
            let kept = std::fs::read_to_string(file).unwrap_or_default();
            if *names_its_target {
                crate::report::without_its_target(&kept) != crate::report::without_its_target(text)
            } else {
                kept != *text
            }
        })
        .map(|(file, _, _)| file.clone())
        .collect()
}

/// `validation` writes the record from the last run of the tests; `validation --check`
/// compares and writes nothing.
pub fn run(check: bool) -> ExitCode {
    let root = root();
    let entries = match measured(&root) {
        Ok(entries) => entries,
        Err(problems) => {
            for problem in problems {
                eprintln!("validation: {problem}");
            }
            return ExitCode::FAILURE;
        }
    };
    let fresh = render(&entries);
    let path = record_path(&root);
    // What is printed from the record (step 47): the Accuracy part of every help page, and
    // the report of the release with its data.
    let printed = printed_from(&root, &entries);
    let functions = entries.len();
    let with_gaps = entries.iter().filter(|e| !e.gaps.is_empty()).count();
    // The list of gaps, kept by hand, against what was measured.
    let listed = listed_gaps(&std::fs::read_to_string(gaps_path(&root)).unwrap_or_default());
    let of_the_list = list_against_record(&listed, &entries);
    if check {
        let kept = std::fs::read_to_string(&path).unwrap_or_default();
        let stale = stale_prints(&printed);
        if kept == fresh && of_the_list.is_empty() && stale.is_empty() {
            println!(
                "validation: the record is what the tests measured: {functions} functions, {with_gaps} with a gap"
            );
            return ExitCode::SUCCESS;
        }
        for problem in &of_the_list {
            eprintln!("validation: {problem}");
        }
        for path in &stale {
            eprintln!(
                "validation: {} is not what the record prints; `cargo run --locked -p xtask -- validation` writes it",
                path.strip_prefix(&root).unwrap_or(path).display()
            );
        }
        if kept == fresh {
            return ExitCode::FAILURE;
        }
        let kept_lines: BTreeSet<&str> = kept.lines().collect();
        let differing: Vec<&str> = fresh
            .lines()
            .filter(|l| !kept_lines.contains(l))
            .take(5)
            .collect();
        eprintln!(
            "validation: docs/validation/record.json is not what the tests of the last run measured; `cargo run --locked -p xtask -- validation` writes it. The first lines that differ:"
        );
        for line in differing {
            let shown: String = line.chars().take(200).collect();
            eprintln!("  {shown}");
        }
        return ExitCode::FAILURE;
    }
    if let Some(folder) = path.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    for (file, text, _) in &printed {
        if let Err(error) = std::fs::write(file, text) {
            eprintln!("validation: {}: {error}", file.display());
            return ExitCode::FAILURE;
        }
    }
    match std::fs::write(&path, &fresh) {
        Ok(()) => {
            println!(
                "validation: wrote docs/validation/record.json: {functions} functions, {with_gaps} with a gap"
            );
            // The list is not written here: it is kept by hand, so that a gap never enters
            // it unseen.
            for problem in &of_the_list {
                println!("validation: {problem}");
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("validation: {}: {error}", path.display());
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn function(key: &str, class: &str) -> Function {
        Function {
            key: key.to_string(),
            package: "stats".to_string(),
            class: class.to_string(),
            examples: 3,
            equivalent: String::new(),
        }
    }

    fn line(function: &str, reference: &str, dataset: &str, kind: Kind) -> Line {
        Line {
            function: function.to_string(),
            reference: reference.to_string(),
            dataset: dataset.to_string(),
            what: "p".to_string(),
            kind,
            count: 1,
        }
    }

    fn software(reference: &str) -> Result<Software, String> {
        match reference {
            "r/a.json" => Ok(("R 4.6.0".to_string(), Vec::new())),
            "b.json" => Ok((
                "Python 3.14.8".to_string(),
                vec![("pkg".to_string(), "1.0".to_string())],
            )),
            _ => Err("no such file".to_string()),
        }
    }

    #[test]
    fn the_programs_a_function_is_named_in() {
        assert_eq!(
            named_programs("R t.test(); Stata ttest"),
            [("Stata".to_string(), "ttest".to_string())]
        );
        assert_eq!(
            named_programs("pROC::roc(); Stata lroc"),
            [
                ("pROC".to_string(), "pROC::roc()".to_string()),
                ("Stata".to_string(), "lroc".to_string())
            ]
        );
        // A package named twice is one program; R alone names none.
        assert_eq!(
            named_programs("dagitty::impliedConditionalIndependencies(), dagitty::localTests()"),
            [(
                "dagitty".to_string(),
                "dagitty::impliedConditionalIndependencies(), dagitty::localTests()".to_string()
            )]
        );
        assert_eq!(
            named_programs(
                "SPSS and Excel (default); moments::skewness() and Stata summarize, detail = adjusted: false"
            ),
            [
                (
                    "Stata".to_string(),
                    "summarize, detail = adjusted: false".to_string()
                ),
                ("moments".to_string(), "moments::skewness()".to_string())
            ]
        );
        assert!(named_programs("R mean()").is_empty());
        assert!(named_programs("").is_empty());
    }

    #[test]
    fn the_list_of_stata_scripts_is_read_and_held_to_the_scripts() {
        let stata = stata_lines(
            "function,script,status\nt_test,stats.do,not run\nprint,,nothing to compare\nfisher_test,stats.do,not run\n",
        )
        .unwrap();
        assert_eq!(stata.len(), 3);
        assert_eq!(stata["print"].script, None);
        assert!(stata_lines("function,script,status\nt_test,stats.do\n").is_err());
        assert!(stata_lines("h\na,b.do,not run\na,b.do,not run\n").is_err());
        assert_eq!(
            section_of("* a\n* == t_test == Stata: ttest\nttest wage\n", "t_test"),
            Some("ttest".to_string())
        );
        assert_eq!(section_of("* == t_test2 == Stata: x\n", "t_test"), None);

        let named = |key: &str, equivalent: &str| Function {
            equivalent: equivalent.to_string(),
            ..function(key, "closed_form")
        };
        let entry = |function: Function, packages: &[&str]| Entry {
            function,
            checks: vec![Checked {
                reference: "r/a.json".to_string(),
                software: "R 4.6.0".to_string(),
                packages: packages
                    .iter()
                    .map(|p| (p.to_string(), "1.0".to_string()))
                    .collect(),
                datasets: vec!["wages".to_string()],
                cases: 1,
                largest: Some(0.0),
            }],
            edges: Vec::new(),
            limits: Vec::new(),
            not_run: Vec::new(),
            gaps: Vec::new(),
        };
        let script = "* == t_test == Stata: ttest\n* == fisher_test == Stata: tabulate, exact\n";
        let has_section = |name: &str, function: &str| -> Result<Option<String>, String> {
            if name == "stats.do" {
                Ok(section_of(script, function))
            } else {
                Err("no such file".to_string())
            }
        };
        let mut entries = vec![
            entry(named("t_test", "R t.test(); Stata ttest"), &[]),
            entry(named("print", "R print(); Stata display"), &[]),
            entry(named("fisher_test", "R fisher.test()"), &[]),
            entry(named("curve", "pROC::roc()"), &["pROC"]),
            entry(named("vif", "car::vif()"), &[]),
            entry(named("mean", "R mean()"), &[]),
            entry(named("reliability", "psych::alpha()"), &[]),
            entry(named("confusion", "pROC::coords()"), &[]),
        ];
        // The script of `r/a.json` loads `psych` and calls `pROC` where it is installed.
        let uses = |reference: &str, package: &str| -> Use {
            assert_eq!(reference, "r/a.json");
            use_of(
                "suppressPackageStartupMessages(library(psych))\nif (requireNamespace(\"pROC\", quietly = TRUE)) {}\n",
                package,
            )
        };
        assert_eq!(
            mark_not_run(&mut entries, &stata, &has_section, &uses),
            Vec::<String>::new()
        );
        assert_eq!(
            entries[0].not_run,
            [NotRun {
                program: "Stata".to_string(),
                named: "ttest".to_string(),
                script: Some("tests/reference/stata/stats.do".to_string()),
                status: "not run".to_string(),
            }]
        );
        assert_eq!(entries[1].not_run[0].status, "nothing to compare");
        assert_eq!(entries[1].not_run[0].script, None);
        // A function the scripts hold though the catalogue names no command: the words are
        // those of the script.
        assert_eq!(entries[2].not_run[0].named, "tabulate, exact");
        // A package a reference file of the function names was run; one it does not, was not.
        assert!(entries[3].not_run.is_empty());
        assert_eq!(entries[4].not_run[0].program, "car");
        assert_eq!(entries[4].not_run[0].status, "not run");
        assert!(entries[5].not_run.is_empty());
        // A package the script of a reference file loads was run, though the file does not
        // name it; one the script calls only where it finds it is said to be so.
        assert!(entries[6].not_run.is_empty());
        assert_eq!(
            entries[7].not_run[0].status,
            "checked where it is installed"
        );
        assert!(render(&entries).contains(
            r#""not_run": [{"program": "Stata", "named": "ttest", "script": "tests/reference/stata/stats.do", "status": "not run"}]"#
        ));

        assert_eq!(
            use_of("h <- car::linearHypothesis(m, h)\n", "car"),
            Use::Loaded
        );
        assert_eq!(
            use_of("# as car::vif gives\nx <- 1 # car::vif\n", "car"),
            Use::None
        );
        assert_eq!(use_of("x <- oscar::f()\n", "car"), Use::None);

        // What is wrong with the list is said: no line, a line for no function, a section
        // that is missing, a status that is neither.
        let mut entries = vec![
            entry(named("anova", "R aov(); Stata oneway"), &[]),
            entry(named("t_test", "Stata ttest"), &[]),
            entry(named("print", "Stata display"), &[]),
        ];
        let stata = stata_lines(
            "function,script,status\nt_test,other.do,not run\nprint,stats.do,nothing to compare\nnope,stats.do,not run\n",
        )
        .unwrap();
        let problems = mark_not_run(&mut entries, &stata, &has_section, &|_, _| Use::None);
        assert_eq!(problems.len(), 4, "{problems:?}");
        assert!(
            problems
                .iter()
                .any(|p| p.contains("`nope`, which is no function"))
        );
        assert!(
            problems
                .iter()
                .any(|p| p.contains("`anova` names Stata's `oneway`"))
        );
        assert!(
            problems
                .iter()
                .any(|p| p.contains("other.do: no such file"))
        );
        assert!(
            problems
                .iter()
                .any(|p| p.contains("`print` has the status"))
        );
    }

    #[test]
    fn a_line_is_read_as_the_recorder_writes_it() {
        let close = r#"{"function": "mean", "reference": "descriptive.json", "dataset": "wages", "kind": "close", "what": "mean of wage", "deviation": "3.25e-13", "relative": "1e-12", "absolute": "0e0"}"#;
        assert_eq!(
            parse_line(close).unwrap(),
            Line {
                function: "mean".to_string(),
                reference: "descriptive.json".to_string(),
                dataset: "wages".to_string(),
                what: "mean of wage".to_string(),
                kind: Kind::Close(3.25e-13),
                count: 1,
            }
        );
        let edge = r#"{"function": "mean", "reference": "descriptive.json", "dataset": "all_na.csv", "kind": "edge", "what": "every value missing", "outcome": "NA"}"#;
        assert_eq!(parse_line(edge).unwrap().kind, Kind::Edge("NA".to_string()));
        let limit = r#"{"function": "dist.beta", "reference": "far_tails.json", "dataset": "a = 1e8", "kind": "limit", "what": "lower", "deviation": "8.7e-9", "bound": "1e-7", "why": "a parameter above 100,000"}"#;
        assert_eq!(
            parse_line(limit).unwrap().kind,
            Kind::Limit {
                deviation: 8.7e-9,
                bound: 1e-7,
                why: "a parameter above 100,000".to_string(),
            }
        );
        let same = r#"{"function": "n", "reference": "r/a.json", "dataset": "d", "kind": "same", "what": "rows"}"#;
        assert_eq!(parse_line(same).unwrap().kind, Kind::Same);
        // A run of comparisons in one line, as `agreed` writes it.
        let many = r#"{"function": "dag", "reference": "definition", "dataset": "d", "kind": "same", "what": "q", "count": 24000}"#;
        assert_eq!(parse_line(many).unwrap().count, 24000);
        assert!(parse_line(&many.replace("24000", "0")).is_err());
        assert!(parse_line(r#"{"function": "n", "kind": "other"}"#).is_err());
        assert!(parse_line("not json").is_err());
        // The recorder's own words, written and read back.
        assert_eq!(zeff_validation::FOLDER, "ZEFF_VALIDATION");
    }

    #[test]
    fn the_record_has_an_entry_for_every_function_with_its_gaps() {
        let functions = [
            function("fisher_test", "closed_form"),
            function("upper", "exact"),
            function("mean", "closed_form"),
            function("sd", "closed_form"),
            function("cdf", "distribution"),
        ];
        let lines = [
            line("fisher_test", "r/a.json", "basic", Kind::Close(1e-13)),
            line("fisher_test", "r/a.json", "basic", Kind::Close(4e-12)),
            line("fisher_test", "r/a.json", "large", Kind::Same),
            line("fisher_test", "b.json", "tables", Kind::Close(2e-10)),
            line(
                "fisher_test",
                "r/a.json",
                "empty cell",
                Kind::Edge("p = 1".to_string()),
            ),
            line("upper", "r/a.json", "words", Kind::Same),
            line(
                "mean",
                "r/a.json",
                "all_na.csv",
                Kind::Edge("NA".to_string()),
            ),
            // A stated limit: two comparisons at a place where the class is not met, which
            // are no part of the checks and no gap.
            line(
                "fisher_test",
                "b.json",
                "huge",
                Kind::Limit {
                    deviation: 3e-9,
                    bound: 1e-7,
                    why: "a large parameter".to_string(),
                },
            ),
            line(
                "fisher_test",
                "b.json",
                "huge",
                Kind::Limit {
                    deviation: 1e-10,
                    bound: 1e-8,
                    why: "a large parameter".to_string(),
                },
            ),
            // Printed figures that agree, on two datasets: compared, and no deviation measured.
            line("cdf", "r/a.json", "normal", Kind::Same),
            line("cdf", "r/a.json", "chi2", Kind::Same),
            line("cdf", "r/a.json", "edge cases", Kind::Edge("0".to_string())),
        ];
        let (entries, problems) = build(&functions, &lines, &software);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(entries.len(), 5);
        // Two reference files, in the order of their names; the largest deviation of each.
        let fisher = &entries[0];
        assert_eq!(fisher.checks.len(), 2);
        assert_eq!(fisher.checks[0].reference, "b.json");
        assert_eq!(fisher.checks[0].software, "Python 3.14.8");
        assert_eq!(fisher.checks[0].largest, Some(2e-10));
        assert_eq!(fisher.checks[1].datasets, ["basic", "large"]);
        assert_eq!(fisher.checks[1].cases, 3);
        assert_eq!(fisher.checks[1].largest, Some(4e-12));
        assert_eq!(fisher.edges.len(), 1);
        assert_eq!(
            fisher.limits,
            [Limit {
                reference: "b.json".to_string(),
                why: "a large parameter".to_string(),
                cases: 2,
                largest: 3e-9,
                bound: 1e-7,
            }]
        );
        assert!(fisher.gaps.is_empty());
        // One dataset and no edge case; an edge case is no dataset; nothing at all.
        assert_eq!(entries[1].gaps, [ONE_DATASET, NO_EDGE_CASE]);
        assert_eq!(entries[1].checks[0].largest, None);
        assert_eq!(entries[2].gaps, [NOT_COMPARED]);
        assert_eq!(entries[3].gaps, [NOT_COMPARED, NO_EDGE_CASE]);
        // A class with a tolerance owes a deviation; the exact class, above, does not.
        assert_eq!(entries[4].gaps, [NO_DEVIATION]);
        assert!(measured_class("iterative") && !measured_class("exact"));
        assert!(!measured_class("stochastic"));

        let printed = render(&entries[..4]);
        assert_eq!(printed.lines().count(), 6);
        assert!(printed.starts_with("{\"type\": \"validation\", \"functions\": [\n{\"function\": \"fisher_test\", \"package\": \"stats\", \"class\": \"closed_form\", \"tolerance\": \"1e-6\", \"examples\": 3, \"checks\": [{\"reference\": \"b.json\", \"software\": \"Python 3.14.8\", \"packages\": {\"pkg\": \"1.0\"}, \"datasets\": [\"tables\"], \"cases\": 1, \"largest_deviation\": \"2e-10\"}, "), "{printed}");
        assert!(printed.contains("\"edge_cases\": [{\"dataset\": \"empty cell\", \"case\": \"p\", \"outcome\": \"p = 1\"}], \"limits\": [{\"reference\": \"b.json\", \"limit\": \"a large parameter\", \"cases\": 2, \"largest_deviation\": \"3e-9\", \"bound\": \"1e-7\"}], \"not_run\": [], \"gaps\": []},\n"));
        assert!(printed.ends_with("\"checks\": [], \"edge_cases\": [], \"limits\": [], \"not_run\": [], \"gaps\": [\"not compared with a reference\", \"no edge case\"]}\n]}\n"));
        let read: Json = serde_json::from_str(&printed).unwrap();
        assert_eq!(read["functions"].as_array().unwrap().len(), 4);
        assert_eq!(read["functions"][1]["tolerance"], "identical");
        assert_eq!(tolerance("distribution"), "1e-12");
        assert_eq!(tolerance("iterative"), "1e-4");
    }

    #[test]
    fn a_function_the_engine_has_not_and_a_file_that_is_not_there_are_problems() {
        let functions = [function("mean", "closed_form")];
        let lines = [
            line("meen", "r/a.json", "d", Kind::Same),
            line("mean", "r/none.json", "d", Kind::Same),
        ];
        let (_, problems) = build(&functions, &lines, &software);
        assert_eq!(
            problems,
            [
                "a test checks `meen`, which is no function of the engine as the record names them",
                "tests/reference/r/none.json: no such file",
            ]
        );
    }

    #[test]
    fn a_reference_file_names_its_program_and_its_packages() {
        let (program, packages) = software_of(
            r#"{"reference": {"software": "R version 4.6.0 (2026-04-24)", "note": "base R", "fixest": "0.13.2", "car": "3.1-3"}, "cases": []}"#,
        )
        .unwrap();
        assert_eq!(program, "R version 4.6.0 (2026-04-24)");
        assert_eq!(
            packages,
            [
                ("car".to_string(), "3.1-3".to_string()),
                ("fixest".to_string(), "0.13.2".to_string())
            ]
        );
        let (program, packages) = software_of(r#"{"software": "R 4.6.0", "cases": []}"#).unwrap();
        assert_eq!((program.as_str(), packages.len()), ("R 4.6.0", 0));
        assert!(software_of(r#"{"cases": []}"#).is_err());
    }

    #[test]
    fn the_list_of_gaps_and_the_record_must_agree() {
        let functions = [
            function("fisher_test", "closed_form"),
            function("mean", "closed_form"),
        ];
        let lines = [
            line("fisher_test", "r/a.json", "basic", Kind::Close(1e-13)),
            line("fisher_test", "r/a.json", "large", Kind::Same),
            line(
                "fisher_test",
                "r/a.json",
                "empty cell",
                Kind::Edge("p = 1".to_string()),
            ),
        ];
        let (entries, _) = build(&functions, &lines, &software);
        let listed = listed_gaps("# the functions with a gap\nmean\n\n");
        assert!(list_against_record(&listed, &entries).is_empty());
        let problems =
            list_against_record(&["fisher_test".to_string(), "sd".to_string()], &entries);
        assert_eq!(problems.len(), 3, "{problems:?}");
        assert!(problems[0].contains("`fisher_test` has no gap left"));
        assert!(
            problems[1].contains("`mean` has a gap (not compared with a reference; no edge case)")
        );
        assert!(problems[2].contains("names `sd`, which is no function"));
    }

    #[test]
    fn every_function_of_the_engine_has_its_entry_in_the_record_kept() {
        // The file kept in the repository, held to the engine and to the list of gaps. That
        // it is what the tests measure is the routine's check, `validation --check`.
        let root = root();
        let kept =
            std::fs::read_to_string(record_path(&root)).expect("docs/validation/record.json");
        let record: Json = serde_json::from_str(&kept).unwrap();
        let entries = record["functions"].as_array().unwrap();
        let functions = functions().unwrap();
        let named: Vec<&str> = entries
            .iter()
            .map(|e| e["function"].as_str().unwrap())
            .collect();
        let wanted: Vec<&str> = functions.iter().map(|f| f.key.as_str()).collect();
        assert_eq!(
            named, wanted,
            "an entry for every function, in the catalogue's order"
        );
        for (entry, function) in entries.iter().zip(&functions) {
            assert_eq!(entry["class"], function.class.as_str(), "{}", function.key);
            assert_eq!(
                entry["package"],
                function.package.as_str(),
                "{}",
                function.key
            );
            assert_eq!(
                entry["tolerance"],
                tolerance(&function.class),
                "{}",
                function.key
            );
            assert_eq!(entry["examples"], function.examples, "{}", function.key);
            // A function is in the run on the four targets by the examples of its page.
            assert!(function.examples > 0, "{} has no example", function.key);
        }
        // The list of gaps names the functions with a gap and no other.
        let listed = listed_gaps(
            &std::fs::read_to_string(gaps_path(&root)).expect("docs/validation/gaps.txt"),
        );
        let with_gap: Vec<&str> = entries
            .iter()
            .filter(|e| !e["gaps"].as_array().unwrap().is_empty())
            .map(|e| e["function"].as_str().unwrap())
            .collect();
        let listed: Vec<&str> = listed.iter().map(String::as_str).collect();
        assert_eq!(
            listed, with_gap,
            "docs/validation/gaps.txt against the record"
        );
    }
}
