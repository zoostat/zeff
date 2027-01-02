//! What `output/` holds against what the scripts' latest runs wrote (open decision #231, L9
//! and L10; Engine and Project Specification, sections 2 and 2.1; release 0.11.0, step 32b).
//!
//! A file of `output/` is current where the latest run of a script still in the project
//! wrote it: its latest whole run, or a partial run after that. Any other file of `output/`
//! is stale: a table or figure that no script makes as the scripts now stand, which a paper
//! or a package could carry out of date. `zeff check` names each stale file (W0709), and
//! `zeff run --clean-output` removes them before the run and, where the run reaches its end,
//! those that it then left stale.
//!
//! A script that reads a file another script writes is joined to it through the file: it
//! has to run after the other, which nothing in `scripts/` says. `zeff check` names each such
//! pair from the data manifest (W0710), but for a pair that `run` of `zeff.toml` lists with
//! the writer first (open decision #395).
//!
//! The files of `output/` whose names begin with a dot (`.gitkeep`, `.DS_Store`) are no
//! output and are passed over.

use crate::data_manifest::DataManifest;
use crate::fs::FileSystem;
use crate::project::Project;
use crate::runs_read::{Kept, Run};
use std::path::Path;
use zeff_diagnostics::Diagnostic;

/// The folder of outputs, from the project folder.
pub const FOLDER: &str = "output";

/// A run's script, whether it was a whole run, and the files it wrote.
fn writes(run: &Run) -> (&str, bool, Vec<&str>) {
    match &run.kept {
        Kept::Record(record) => (
            &record.script,
            record.asked.is_none(),
            record.wrote.iter().map(|file| file.path.as_str()).collect(),
        ),
        Kept::Early(early) => (
            &early.script,
            true,
            early.wrote.iter().map(String::as_str).collect(),
        ),
    }
}

/// The files the latest runs of the scripts still in the project at `root` wrote: for each
/// script, its runs from the latest back to its latest whole run.
pub fn current(fs: &dyn FileSystem, root: &Path, runs: &[Run]) -> Vec<String> {
    let mut done: Vec<&str> = Vec::new();
    let mut written: Vec<String> = Vec::new();
    for run in runs.iter().rev() {
        let (script, whole, wrote) = writes(run);
        if done.contains(&script) || !fs.is_file(&root.join(script)) {
            continue;
        }
        for path in wrote {
            if !written.iter().any(|seen| seen == path) {
                written.push(path.to_string());
            }
        }
        if whole {
            done.push(script);
        }
    }
    written.sort();
    written
}

/// The files of `output/` by their paths from the project folder, sorted; a name that
/// begins with a dot is passed over, and so is what lies below it.
pub fn files(fs: &dyn FileSystem, root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut folders = vec![FOLDER.to_string()];
    while let Some(folder) = folders.pop() {
        let Ok(names) = fs.list(&root.join(&folder)) else {
            continue;
        };
        for name in names {
            if name.starts_with('.') {
                continue;
            }
            let path = format!("{folder}/{name}");
            let real = root.join(&path);
            if fs.is_dir(&real) {
                folders.push(path);
            } else if fs.is_file(&real) {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// A stale file of `output/`, with the latest recorded run that wrote it, if one did: the
/// run's name and its script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stale {
    pub path: String,
    pub written_by: Option<(String, String)>,
}

/// The stale files of `output/` in the project at `root`, in the order of their paths.
pub fn stale(fs: &dyn FileSystem, root: &Path) -> Vec<Stale> {
    let runs = crate::runs_read::all(fs, root);
    let current = current(fs, root, &runs);
    files(fs, root)
        .into_iter()
        .filter(|path| !current.contains(path))
        .map(|path| {
            let written_by = runs.iter().rev().find_map(|run| {
                let (script, _, wrote) = writes(run);
                wrote
                    .contains(&path.as_str())
                    .then(|| (run.name.clone(), script.to_string()))
            });
            Stale { path, written_by }
        })
        .collect()
}

/// Remove the stale files of `output/` (`zeff run --clean-output`), and give their paths. A
/// file that cannot be removed is left, and not given.
pub fn clean(fs: &dyn FileSystem, root: &Path) -> Vec<String> {
    stale(fs, root)
        .into_iter()
        .filter(|file| fs.remove_file(&root.join(&file.path)).is_ok())
        .map(|file| file.path)
        .collect()
}

/// What `zeff check` says of the project's outputs: each stale file of `output/` (W0709),
/// in the order of their paths, then each script that reads a file another script writes
/// (W0710), in the order of the data manifest.
pub fn warnings(fs: &dyn FileSystem, project: &Project) -> Vec<Diagnostic> {
    let root = &project.root;
    let mut warnings = Vec::new();
    for file in stale(fs, root) {
        let path = &file.path;
        let why = match &file.written_by {
            Some((run, script)) if fs.is_file(&root.join(script)) => {
                format!("`{script}` wrote it in the run {run}, and its latest run did not")
            }
            Some((run, script)) => {
                format!("`{script}` wrote it in the run {run}, and is no longer in the project")
            }
            None => "no recorded run wrote it".to_string(),
        };
        warnings.push(
            Diagnostic::warning(
                "W0709",
                format!("`{path}` was not written by the latest run of any script: {why}"),
            )
            .help(
                "the file may be out of date. `zeff run --clean-output` removes such files before it runs. Delete it if it is no longer needed, or run the script that makes it",
            ),
        );
    }
    // The order the project lists in `zeff.toml` (open decision #395): two scripts listed
    // with the writer first are run in that order by `zeff run`, and nothing is said of them.
    let listed = &project.manifest.run;
    let place = |script: &str| listed.iter().position(|s| s == script);
    let (manifest, _) = DataManifest::load(fs, root);
    for file in &manifest.files {
        let Some(writer) = &file.written_by else {
            continue;
        };
        for reader in file.read_by.iter().filter(|reader| *reader != writer) {
            let message = format!("`{reader}` reads `{}`, which `{writer}` writes", file.path);
            let joined = format!(
                "the two scripts are joined through the file: run `{writer}` before `{reader}`, so that `{reader}` reads what `{writer}` makes now"
            );
            let help = match (place(writer), place(reader)) {
                (Some(writes), Some(reads)) if writes < reads => continue,
                (Some(_), Some(_)) => format!(
                    "`run` in `zeff.toml` lists `{reader}` before `{writer}`, so `zeff run` runs it before its file is made. List `{writer}` first"
                ),
                _ if listed.is_empty() => joined,
                _ => format!(
                    "{joined}. List both under `run` in `zeff.toml`, `{writer}` first, and `zeff run` runs them in that order"
                ),
            };
            warnings.push(Diagnostic::warning("W0710", message).help(help));
        }
    }
    warnings
}
