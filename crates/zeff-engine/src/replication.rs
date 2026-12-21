//! The replication package of a project (Engine and Project Specification, section 2.1;
//! Language Reference, section 11.1; open decisions #229, point 2, and #231, L4, L8 and L10;
//! release 0.11.0, step 33).
//!
//! A package is one zip archive that holds what a reader needs to run the analysis again and
//! to check it against the author's runs: the project file, the scripts and the functions,
//! every file the scripts read that no script writes, the record of the latest whole run of
//! each script, the data manifest those records give, and a first page written here. It is
//! made only when the user asks (`zeff export replication`).
//!
//! **What is checked before anything is written.** A package that does not agree with its
//! own records could never be verified, so each is refused with what to do about it: a
//! script that has changed since its latest whole run; a file whose bytes are not those the
//! run read, every file being read again in full and hashed (L8); a file one script reads
//! as an earlier run of another wrote it, and not as that script's latest run did (L10);
//! scripts that write for each other in a circle; and a record made by an engine other than
//! the one the project pins.
//!
//! **Data roots.** A file of the project is always in the package, wherever it lies in the
//! project (L4). A file of a data root lies outside the project and may be large or may not
//! be shared, so by default (`--data checksums`) it is left out, and its size and hash in
//! the records and on the first page stand in for it. `--data copy` puts those files in the
//! package too, under `.zeff/roots/<root>/`, a folder no script can name.
//!
//! **The same bytes.** The package is a function of the project's files alone: the entries
//! in a fixed order, packed by the engine's one implementation of deflate, each dated
//! 1 January 1980, and a first page that names no time and no folder of the machine it was
//! made on. The same project gives the same bytes on every target.

use crate::budget::size_text;
use crate::data_manifest::{self, DataManifest};
use crate::fs::FileSystem;
use crate::project::{Project, script_files};
use crate::run_record::{self, Record};
use crate::runs_read::{self, Kept};
use std::path::{Path, PathBuf};

/// The first page's name in the package.
pub const FIRST_PAGE: &str = "REPLICATION.md";

/// The folder of a package that holds the files of the data roots, each root under its name.
pub const ROOTS: &str = ".zeff/roots";

/// The package's name where `--out` gives none, in the project folder.
pub const DEFAULT_OUT: &str = "replication.zip";

/// `--data`: whether the files of the data roots are in the package.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Data {
    Copy,
    Checksums,
}

impl Data {
    /// The word of `--data`.
    pub fn read(word: &str) -> Option<Data> {
        match word {
            "copy" => Some(Data::Copy),
            "checksums" => Some(Data::Checksums),
            _ => None,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Data::Copy => "copy",
            Data::Checksums => "checksums",
        }
    }
}

/// A script with the record of its latest whole run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorded {
    pub script: String,
    /// The run's name, which is its folder's.
    pub run: String,
    pub record: Record,
    /// The scripts it runs after, each with a file that script writes for it.
    pub after: Vec<(String, String)>,
}

/// A file the scripts read that no script writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    /// As the records name it: its path from the project folder, or `root:path`.
    pub path: String,
    pub hash: String,
    pub bytes: u64,
    pub root: Option<String>,
    /// Its name in the package, where it is in it.
    pub entry: Option<String>,
    /// Where it lies on this machine.
    real: PathBuf,
}

/// Where an entry's bytes come from.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Source {
    Text(String),
    File(PathBuf),
    /// A file whose bytes must still be those of the hash.
    Checked(PathBuf, String),
}

/// A package ready to be written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    /// The scripts that have a record, in the order they run.
    pub scripts: Vec<Recorded>,
    /// The scripts that have none, which are in the package and are not verified.
    pub unrecorded: Vec<String>,
    pub inputs: Vec<Input>,
    pub data: Data,
    /// The Git commit the project folder is at, where it is kept in Git.
    pub git: Option<String>,
    /// What the user is told beside the package.
    pub notes: Vec<String>,
    pub first_page: String,
    entries: Vec<(String, Source)>,
}

impl Package {
    /// The names of the entries, in the order they are written.
    pub fn names(&self) -> Vec<&str> {
        self.entries.iter().map(|(name, _)| name.as_str()).collect()
    }
}

/// What was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Written {
    pub files: usize,
    pub bytes: u64,
}

/// Names as a sentence lists them: `a`, `a` and `b`, or `a`, `b` and `c`.
fn listed(names: &[String]) -> String {
    let quoted: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    match quoted.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// `1 file`, `3 files`, `no warning`.
fn counted(n: usize, one: &str, many: &str) -> String {
    match n {
        0 => format!("no {one}"),
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    }
}

/// Whether a path can be an entry's name: parts with `/` between them, none empty, `.` or
/// `..`, and no backslash, which another system would read as a folder.
fn can_be_named(name: &str) -> bool {
    !name.contains('\\')
        && name
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

/// The latest whole run of each script of `scripts`, as this release records one.
fn latest(fs: &dyn FileSystem, root: &Path, scripts: &[String]) -> Vec<Recorded> {
    let runs = runs_read::all(fs, root);
    scripts
        .iter()
        .filter_map(|script| {
            runs.iter().rev().find_map(|run| match &run.kept {
                Kept::Record(record) if record.script == *script && record.asked.is_none() => {
                    Some(Recorded {
                        script: script.clone(),
                        run: run.name.clone(),
                        record: (**record).clone(),
                        after: Vec::new(),
                    })
                }
                _ => None,
            })
        })
        .collect()
}

/// The Git commit the folder `root`, or the nearest folder above it that is kept in Git, is
/// at: read from the files of `.git` alone, without Git itself. `None` where the folder is not
/// kept in Git or the commit cannot be read so.
pub fn git_commit(fs: &dyn FileSystem, root: &Path) -> Option<String> {
    let is_commit = |text: &str| {
        (text.len() == 40 || text.len() == 64) && text.bytes().all(|b| b.is_ascii_hexdigit())
    };
    let folder = root.ancestors().find_map(|folder| {
        let git = folder.join(".git");
        if fs.is_dir(&git) {
            return Some(git);
        }
        // A work tree beside its repository: `.git` is a file that names the folder.
        let text = fs.read_to_string(&git).ok()?;
        let named = text.trim().strip_prefix("gitdir:")?.trim();
        Some(folder.join(named))
    })?;
    // The references of a work tree are kept by the repository it belongs to.
    let common = match fs.read_to_string(&folder.join("commondir")) {
        Ok(text) => folder.join(text.trim()),
        Err(_) => folder.clone(),
    };
    let head = fs.read_to_string(&folder.join("HEAD")).ok()?;
    let head = head.trim();
    let Some(reference) = head.strip_prefix("ref:").map(str::trim) else {
        return is_commit(head).then(|| head.to_ascii_lowercase());
    };
    if !can_be_named(reference) {
        return None;
    }
    for place in [&folder, &common] {
        if let Ok(text) = fs.read_to_string(&place.join(reference)) {
            let text = text.trim();
            return is_commit(text).then(|| text.to_ascii_lowercase());
        }
    }
    let packed = fs.read_to_string(&common.join("packed-refs")).ok()?;
    packed.lines().find_map(|line| {
        let (commit, name) = line.split_once(' ')?;
        (name.trim() == reference && is_commit(commit)).then(|| commit.to_ascii_lowercase())
    })
}

/// The package of `project`, checked against its records; or every reason it cannot be made.
pub fn package(fs: &dyn FileSystem, project: &Project, data: Data) -> Result<Package, Vec<String>> {
    let root = &project.root;
    let mut errors: Vec<String> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let scripts = script_files(fs, project, &["scripts"]).unwrap_or_default();
    let carried = script_files(fs, project, &["functions", "scripts"]).unwrap_or_default();
    let mut recorded = latest(fs, root, &scripts);
    if recorded.is_empty() {
        return Err(vec![
            "no script of the project has a recorded whole run, and a package is made from the records. Run each script with `zeff run`, then export".to_string(),
        ]);
    }
    let unrecorded: Vec<String> = scripts
        .iter()
        .filter(|script| recorded.iter().all(|kept| kept.script != **script))
        .cloned()
        .collect();
    for script in &unrecorded {
        notes.push(format!(
            "`{script}` has no recorded whole run: it is in the package, and `zeff verify` does not run it"
        ));
    }
    // Each record against the project file and its own script.
    for kept in &recorded {
        let (script, run, record) = (&kept.script, &kept.run, &kept.record);
        if record.engine.version != project.manifest.zeff {
            errors.push(format!(
                "the run `{run}` of `{script}` was made by Zeff {}, and the project pins Zeff {}. Run the script again, then export",
                record.engine.version, project.manifest.zeff
            ));
        }
        match fs.read(&root.join(script)) {
            Ok(bytes) if run_record::hash_of(&bytes) == record.script_hash => {}
            Ok(_) => errors.push(format!(
                "`{script}` has changed since its latest whole run, `{run}`. Run it again, then export"
            )),
            Err(error) => errors.push(format!("cannot read `{script}`: {error}")),
        }
        if record.exit_code != 0 {
            notes.push(format!(
                "the latest whole run of `{script}` did not reach its end: {}, exit code {}. The package records that, and `zeff verify` expects the same",
                runs_read::ended(&Kept::Record(Box::new(record.clone()))),
                record.exit_code
            ));
        }
    }
    // The files read: those no run wrote are the data, and those another script wrote say
    // which script runs first.
    let mut inputs: Vec<Input> = Vec::new();
    let mut joins: Vec<(usize, String, String)> = Vec::new();
    for (at, kept) in recorded.iter().enumerate() {
        let (script, run, record) = (&kept.script, &kept.run, &kept.record);
        for read in &record.read {
            let path = &read.path;
            let Some((writing_run, writer)) = &read.written_by else {
                if inputs
                    .iter()
                    .any(|input| input.path == *path && input.hash == read.hash)
                {
                    continue;
                }
                let real = match project.resolve_read(fs, path) {
                    Ok(real) => real,
                    Err(problem) => {
                        let why = problem
                            .diagnostic(path, zeff_diagnostics::Span::new(0, 0), script)
                            .message;
                        errors.push(format!(
                            "`{path}`, which the run `{run}` of `{script}` read, cannot be read here ({why}). Export on a machine that holds the file"
                        ));
                        continue;
                    }
                };
                // Read again in full: a hash kept by a file's size and times is not taken.
                match fs.map(&real) {
                    Ok(bytes) if run_record::hash_of(&bytes) == read.hash => {}
                    Ok(_) => {
                        errors.push(format!(
                            "`{path}` is not the file the run `{run}` of `{script}` read: its bytes have changed since. Run the script again, then export"
                        ));
                        continue;
                    }
                    Err(_) => {
                        errors.push(format!(
                            "`{path}`, which the run `{run}` of `{script}` read, is no longer there. Put it back, or run the script again, then export"
                        ));
                        continue;
                    }
                }
                let entry = match &read.root {
                    None => Some(path.clone()),
                    Some(name) if data == Data::Copy => {
                        let rest = path.split_once(':').map_or(path.as_str(), |(_, rest)| rest);
                        Some(format!("{ROOTS}/{name}/{rest}"))
                    }
                    Some(_) => None,
                };
                inputs.push(Input {
                    path: path.clone(),
                    hash: read.hash.clone(),
                    bytes: read.bytes,
                    root: read.root.clone(),
                    entry,
                    real,
                });
                continue;
            };
            // A file this run wrote before it read it is its own.
            if writing_run.is_empty() || writing_run == run {
                continue;
            }
            if writer == script {
                errors.push(format!(
                    "`{script}` read `{path}` as an earlier run of itself left it, which a run from nothing cannot do. Run it again, then export"
                ));
                continue;
            }
            let Some(writing) = recorded.iter().find(|other| other.script == *writer) else {
                errors.push(format!(
                    "`{script}` read `{path}`, which a run of `{writer}` wrote, and `{writer}` is not a script of the project with a recorded whole run. Run `{writer}` and then `{script}`, then export"
                ));
                continue;
            };
            let as_latest = writing
                .record
                .wrote
                .iter()
                .any(|wrote| wrote.path == *path && wrote.hash == read.hash);
            if !as_latest {
                errors.push(format!(
                    "`{script}` read `{path}` as an earlier run of `{writer}` wrote it, and not as its latest whole run, `{}`, did. Run `{script}` again, then export",
                    writing.run
                ));
                continue;
            }
            if !joins
                .iter()
                .any(|(reader, by, _)| *reader == at && by == writer)
            {
                joins.push((at, writer.clone(), path.clone()));
            }
        }
    }
    for (reader, writer, file) in joins {
        recorded[reader].after.push((writer, file));
    }
    // The order the scripts run in: a script after every script that writes for it, and by
    // name among those free to run.
    let mut ordered: Vec<Recorded> = Vec::new();
    let mut waiting = recorded;
    while !waiting.is_empty() {
        let free = waiting.iter().position(|kept| {
            kept.after
                .iter()
                .all(|(writer, _)| ordered.iter().any(|done| done.script == *writer))
        });
        match free {
            Some(at) => ordered.push(waiting.remove(at)),
            None => {
                let names: Vec<String> = waiting.iter().map(|kept| kept.script.clone()).collect();
                errors.push(format!(
                    "{} each read a file another of them writes, in a circle, so no order runs them from nothing. Make one of them the first, run them in order, then export",
                    listed(&names)
                ));
                ordered.append(&mut waiting);
            }
        }
    }
    inputs.sort_by(|a, b| a.path.cmp(&b.path));
    // The entries: the first page, then the rest by name.
    let mut entries: Vec<(String, Source)> = Vec::new();
    entries.push((
        crate::project::MANIFEST.to_string(),
        Source::File(root.join(crate::project::MANIFEST)),
    ));
    if fs.is_file(&root.join(LOCK)) {
        entries.push((LOCK.to_string(), Source::File(root.join(LOCK))));
    }
    for path in &carried {
        entries.push((path.clone(), Source::File(root.join(path))));
    }
    for input in &inputs {
        if let Some(entry) = &input.entry {
            entries.push((
                entry.clone(),
                Source::Checked(input.real.clone(), input.hash.clone()),
            ));
        }
    }
    let mut manifest = DataManifest::default();
    for kept in &ordered {
        manifest.after(&kept.record, &|script| {
            ordered.iter().any(|other| other.script == script)
        });
    }
    if !manifest.files.is_empty() {
        entries.push((
            data_manifest::FILE.to_string(),
            Source::Text(manifest.text()),
        ));
    }
    for kept in &ordered {
        let folder = format!("{}/{}", crate::runs::FOLDER, kept.run);
        entries.push((
            format!("{folder}/{}", run_record::FILE),
            Source::File(root.join(&folder).join(run_record::FILE)),
        ));
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    // One file read under two names is carried once.
    entries.dedup_by(|b, a| a.0 == b.0);
    for (name, _) in &entries {
        if !can_be_named(name) {
            errors.push(format!(
                "`{name}` cannot be carried under its name: a package names a file by its folders and its name, with `/` between them and no `\\`"
            ));
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let mut package = Package {
        scripts: ordered,
        unrecorded,
        inputs,
        data,
        git: git_commit(fs, root),
        notes,
        first_page: String::new(),
        entries,
    };
    package.first_page = first_page(project, &package);
    package.entries.insert(
        0,
        (
            FIRST_PAGE.to_string(),
            Source::Text(package.first_page.clone()),
        ),
    );
    Ok(package)
}

/// The lock file of third-party packages, which no project has before 2.0.
const LOCK: &str = "zeff.lock";

/// A time a run took: `420 ms`, `1.2 s`, `4 min 12 s`.
fn took(us: i64) -> String {
    let us = us.max(0);
    if us < 1_000_000 {
        format!("{} ms", us / 1_000)
    } else if us < 60_000_000 {
        format!("{:.1} s", us as f64 / 1e6)
    } else {
        let seconds = us / 1_000_000;
        format!("{} min {} s", seconds / 60, seconds % 60)
    }
}

/// The first page of the package: what a reader needs before running anything.
fn first_page(project: &Project, package: &Package) -> String {
    let name = &project.manifest.name;
    let version = &project.manifest.zeff;
    let mut page = format!("# Replication package of `{name}`\n\n");
    page.push_str(&format!(
        "This package holds what is needed to run the analysis of the project `{name}` again and to check that it gives what its author's runs gave: the project file, the scripts and functions, the data, and the record of the author's latest run of each script. The command `zeff export replication` made it from the project. No part of it was written by hand.\n\n"
    ));
    page.push_str("## Engine\n\n");
    page.push_str(&format!(
        "Zeff {version}, edition `{}`. The project file `zeff.toml` pins this version, and the `zeff` command installs it beside any other version where it is missing.\n\n",
        project.manifest.edition.name()
    ));
    page.push_str("## How to run\n\n    zeff verify <this file>\n\n");
    page.push_str(
        "`zeff verify` unpacks the package into a temporary folder and runs each script from nothing: no result is taken from an earlier run and no request is made over the network. It then compares every result, every output file and every warning with the author's records, and prints one of four verdicts: *identical*, *identical, external steps not verified*, *partly verified, data not available*, or *differs* with each difference.\n\n",
    );
    page.push_str(
        "To run the scripts by hand, unpack the package and give these commands in its folder, in this order:\n\n",
    );
    for kept in &package.scripts {
        page.push_str(&format!("    zeff run {}\n", kept.script));
    }
    page.push_str("\n## Scripts\n\n");
    for (at, kept) in package.scripts.iter().enumerate() {
        let record = &kept.record;
        let began = match (&record.on, &record.at) {
            (Some(on), Some(at)) => {
                format!("on {} at {at}", crate::audit::day_said(on, None))
            }
            _ => "on a machine with no clock".to_string(),
        };
        let time = record.duration_us.map(took);
        let ending = match (record.exit_code, time) {
            (0, Some(time)) => format!("The run reached its end in {time}"),
            (0, None) => "The run reached its end".to_string(),
            (code, time) => format!(
                "The run did not reach its end: {}, exit code {code}{}",
                runs_read::ended(&Kept::Record(Box::new(record.clone()))),
                time.map_or(String::new(), |time| format!(", after {time}"))
            ),
        };
        let warnings = record
            .messages
            .iter()
            .filter(|message| message.severity == "warning")
            .count();
        page.push_str(&format!(
            "{}. `{}`, run by its author {began} (run `{}`). {ending}. The script has {}, and the run read {}, wrote {} and gave {}.",
            at + 1,
            kept.script,
            kept.run,
            counted(record.statements.len(), "statement", "statements"),
            counted(record.read.len(), "file", "files"),
            counted(record.wrote.len(), "file", "files"),
            counted(warnings, "warning", "warnings"),
        ));
        for (writer, file) in &kept.after {
            page.push_str(&format!(
                " It runs after `{writer}`, which writes `{file}` for it."
            ));
        }
        page.push('\n');
    }
    if !package.unrecorded.is_empty() {
        page.push_str(&format!(
            "\n{} in the package and {} no recorded run, so `zeff verify` does not run {}: {}.\n",
            if package.unrecorded.len() == 1 {
                "One script is"
            } else {
                "These scripts are"
            },
            if package.unrecorded.len() == 1 {
                "has"
            } else {
                "have"
            },
            if package.unrecorded.len() == 1 {
                "it"
            } else {
                "them"
            },
            listed(&package.unrecorded)
        ));
    }
    page.push_str("\n## Data\n\n");
    if package.inputs.is_empty() {
        page.push_str("The scripts read no file.\n");
    } else {
        page.push_str(&format!(
            "The scripts read {} that no script writes. When the package was made, each was read again in full and its hash compared with the hash in the records.\n\n",
            counted(package.inputs.len(), "file", "files")
        ));
        for input in &package.inputs {
            let place = match (&input.root, &input.entry) {
                (None, _) => "in the package".to_string(),
                (Some(root), Some(entry)) => {
                    format!("of the data root `{root}`, in the package as `{entry}`")
                }
                (Some(root), None) => format!("of the data root `{root}`, not in the package"),
            };
            page.push_str(&format!(
                "- `{}`, {}, {place}. `{}`\n",
                input.path,
                size_text(input.bytes),
                input.hash
            ));
        }
        let mut roots: Vec<String> = package
            .inputs
            .iter()
            .filter_map(|input| input.root.clone())
            .collect();
        roots.sort();
        roots.dedup();
        for root in &roots {
            match package.data {
                Data::Checksums => page.push_str(&format!(
                    "\nThe files of the data root `{root}` lie outside the project and were left out (`--data {}`): their sizes and hashes stand in for them. With the files at hand, name their folder, as in `zeff verify <this file> --data {root}=<folder>`. Without them, `zeff verify` runs the scripts that do not need them and says *partly verified, data not available*.\n",
                    package.data.word()
                )),
                Data::Copy => page.push_str(&format!(
                    "\nThe files of the data root `{root}` lie outside the project and were copied into the package (`--data {}`), under `{ROOTS}/{root}/`. `zeff verify` reads them from there.\n",
                    package.data.word()
                )),
            }
        }
    }
    page.push_str(
        "\nA dataset that comes with the engine, read by `dataset` or under a path that begins `zeff:`, is part of the engine and is no file of the package.\n",
    );
    page.push_str(
        "\n## External steps\n\nNone. The engine computes every result itself.\n\n## Silenced warnings\n\n",
    );
    let silenced: Vec<&run_record::Silenced> = package
        .scripts
        .iter()
        .flat_map(|kept| kept.record.silenced.iter())
        .collect();
    if silenced.is_empty() {
        page.push_str("None.\n");
    } else {
        page.push_str(&format!(
            "{}, with the reason its author wrote:\n\n",
            match silenced.len() {
                1 => "1 warning was silenced, on one statement".to_string(),
                n => format!("{n} warnings were silenced, each on one statement"),
            }
        ));
        for warning in silenced {
            page.push_str(&format!(
                "- `{}`, line {}, {}: {}\n",
                warning.file, warning.line, warning.code, warning.reason
            ));
        }
    }
    page.push_str("\n## Time and memory\n\n");
    let times: Vec<i64> = package
        .scripts
        .iter()
        .filter_map(|kept| kept.record.duration_us)
        .collect();
    let mut machines: Vec<String> = package
        .scripts
        .iter()
        .filter_map(|kept| kept.record.engine.target.clone())
        .collect();
    machines.sort();
    machines.dedup();
    let on = if machines.is_empty() {
        String::new()
    } else {
        format!(", on {}", listed(&machines))
    };
    if times.len() == package.scripts.len() {
        page.push_str(&format!(
            "The author's {} took {}{on}.\n",
            if times.len() == 1 {
                "run"
            } else {
                "runs together"
            },
            took(times.iter().sum())
        ));
    } else {
        page.push_str(&format!(
            "The records hold no time for every run{on}: a machine with no clock made one of them.\n"
        ));
    }
    // The most memory a run held, with the script where there are several.
    let held: Option<(u64, &str)> = package
        .scripts
        .iter()
        .filter_map(|kept| Some((kept.record.peak_memory()?, kept.script.as_str())))
        .max();
    match held {
        Some((bytes, _)) if package.scripts.len() == 1 => page.push_str(&format!(
            "The program held {} of memory at most.\n",
            size_text(bytes)
        )),
        Some((bytes, script)) => page.push_str(&format!(
            "The most memory the program held in one run was {}, for `{script}`.\n",
            size_text(bytes)
        )),
        None => page.push_str(
            "The records hold no figure of memory: the program that made them did not count it.\n",
        ),
    }
    page.push_str("\n## Git\n\n");
    match &package.git {
        Some(commit) => page.push_str(&format!(
            "The project folder was at the Git commit `{commit}` when the package was made. Zeff read the commit's name alone and did not compare the files with it.\n"
        )),
        None => page.push_str(
            "The project folder is not kept in Git, or its commit could not be read.\n",
        ),
    }
    page.push_str(
        "\n## What is left out\n\nThe files of `output/`, which `zeff verify` makes again and compares with the records. The caches and the earlier runs that the project keeps under `.zeff/`. Every other file of the project folder.\n",
    );
    page
}

/// Counts the bytes that pass through to what it writes to.
struct Counting<'w> {
    to: &'w mut dyn std::io::Write,
    bytes: u64,
}

impl std::io::Write for Counting<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let written = self.to.write(bytes)?;
        self.bytes += written as u64;
        Ok(written)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.to.flush()
    }
}

/// Write `package` as the file `out`, whose folder must be there. A file that changed since
/// the package was checked stops the writing, and `out` is then as it was.
pub fn write(fs: &dyn FileSystem, package: &Package, out: &Path) -> Result<Written, String> {
    let mut failed: Option<String> = None;
    let mut bytes = 0;
    let done = fs.replace_with(out, &mut |to| {
        let mut writer = zip::pack::Writer::new(Counting { to, bytes: 0 });
        for (name, source) in &package.entries {
            let added = match source {
                Source::Text(text) => writer.add(name, text.as_bytes()),
                Source::File(path) => match fs.map(path) {
                    Ok(data) => writer.add(name, &data),
                    Err(error) => {
                        failed = Some(format!("cannot read `{name}`: {error}"));
                        return Err(std::io::Error::other("a file could not be read"));
                    }
                },
                Source::Checked(path, hash) => match fs.map(path) {
                    Ok(data) if run_record::hash_of(&data) == *hash => writer.add(name, &data),
                    _ => {
                        failed = Some(format!(
                            "`{name}` changed while the package was being written. Run the scripts again, then export"
                        ));
                        return Err(std::io::Error::other("a file changed"));
                    }
                },
            };
            if let Err(failure) = added {
                failed = Some(match failure {
                    zip::pack::Failure::TooLarge => format!(
                        "the package would pass 4 GB with `{name}`, the most an archive of this kind holds. Keep large data in a data root, which `--data checksums` leaves out"
                    ),
                    zip::pack::Failure::Io(error) => format!("cannot write the package: {error}"),
                });
                return Err(std::io::Error::other("the archive could not be written"));
            }
        }
        match writer.finish() {
            Ok(counting) => {
                bytes = counting.bytes;
                Ok(())
            }
            Err(zip::pack::Failure::Io(error)) => Err(error),
            Err(zip::pack::Failure::TooLarge) => {
                failed = Some(
                    "the package would pass 4 GB, the most an archive of this kind holds. Keep large data in a data root, which `--data checksums` leaves out".to_string(),
                );
                Err(std::io::Error::other("the archive is too large"))
            }
        }
    });
    match (done, failed) {
        (Ok(()), _) => Ok(Written {
            files: package.entries.len(),
            bytes,
        }),
        (Err(_), Some(why)) => Err(why),
        (Err(error), None) => Err(format!("cannot write the package: {error}")),
    }
}
