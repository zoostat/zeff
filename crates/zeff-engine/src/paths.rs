//! The path rules (Engine and Project Specification, section 2, "Paths from the root" and
//! "Writes"; Language Reference, section 3.8, "Paths").
//!
//! A script writes paths with `/` on every system, relative to the project folder. Other paths are
//! refused unless they sit under a data root, written `root:file`. Each path's case is compared
//! with the folder listing, so a script that works on Windows or macOS does not fail on Linux.
//! A command's writes go only under the project folder.
//!
//! A script is bound more closely than a command (open decision #231, L1 to L3, decided on 13
//! December 2026). It writes into `output/` and into the folders `zeff.toml` declares writable,
//! and nowhere else: never into `scripts/`, `functions/`, `.zeff/` or `.zemp/`, and never
//! beside `zeff.toml`. It reads nothing of `.zeff/` or `.zemp/`. Both rules are applied to the
//! path as written and to where it really leads, so that a link inside the project is no way
//! round them.

use crate::fs::FileSystem;
use crate::manifest::KEPT_FOLDERS;
use crate::project::Project;
use std::path::{Path, PathBuf};
use zeff_diagnostics::{Diagnostic, Span};

/// What is wrong with a path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathProblem {
    /// The path is empty (Z0701).
    Empty,
    /// The path uses `\` (Z0701).
    Backslash,
    /// The path is absolute, climbs out of the project with `..`, or leaves it through a symbolic
    /// link (Z0701).
    Outside,
    /// `name:file` where no data root `name` is declared (Z0701).
    UnknownRoot(String),
    /// A part of the path differs from the file's real name only in case (Z0702).
    CaseMismatch { written: String, actual: String },
    /// A write outside the project folder (Z0707).
    Unwritable(String),
    /// A write by a script inside the project, but not where scripts write (Z0707): the reason,
    /// and what to do.
    NotForScripts { why: String, help: String },
    /// A read by a script from `.zeff/` or `.zemp/` (Z0719): the folder.
    Engines(String),
}

impl PathProblem {
    /// The message for the string `written` at `span` in the file `file`.
    pub fn diagnostic(&self, written: &str, span: Span, file: &str) -> Diagnostic {
        // The file's own name, for the suggestion: after any folder or data-root prefix.
        let last = written
            .rsplit(['/', '\\', ':'])
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or("file");
        let d = match self {
            PathProblem::Empty => Diagnostic::error("Z0701", "the path is empty")
                .primary(span, "no path")
                .help("write a path from the project folder, such as `data/wages.csv`"),
            PathProblem::Backslash => Diagnostic::error("Z0701", format!("path `{written}` uses `\\`"))
                .primary(span, "paths are written with `/` on every system")
                .help("write `/` between folders. `\\` is neither a separator nor a valid escape in a string"),
            PathProblem::Outside => Diagnostic::error("Z0701", format!("path `{written}` is outside the project"))
                .primary(span, "projects read only their own files and declared data roots")
                .help(format!(
                    "declare the folder under [data] in zeff.toml and write `import(\"shared:{last}\")`, or copy the file into data/"
                )),
            PathProblem::UnknownRoot(name) => {
                Diagnostic::error("Z0701", format!("path `{written}` is outside the project: there is no data root `{name}`"))
                    .primary(span, "unknown data root")
                    .help(format!("declare it under [data] in zeff.toml, as `{name} = {{ path = \"...\" }}`"))
            }
            PathProblem::CaseMismatch { written: shown, actual } => {
                Diagnostic::error("Z0702", format!("path `{shown}` differs only in case from `{actual}`"))
                    .primary(span, "the file is called differently")
                    .help(format!("write `{actual}`, so that the script also works on systems that tell upper and lower case apart"))
            }
            PathProblem::Unwritable(why) => Diagnostic::error("Z0707", format!("cannot write `{written}`: {why}"))
                .primary(span, "files are written only under the project folder")
                .help(format!("write under the project, as in `output/{last}`")),
            PathProblem::NotForScripts { why, help } => Diagnostic::error("Z0707", format!("cannot write `{written}`: {why}"))
                .primary(span, "scripts write into `output/` and the folders declared writable")
                .help(help.replace("{last}", last)),
            PathProblem::Engines(folder) => Diagnostic::error("Z0719", format!("path `{written}` is in `{folder}/`, which scripts do not read"))
                .primary(span, if folder == ".zemp" { "Zemp keeps this folder for itself" } else { "the engine keeps this folder for itself" })
                .help(format!(
                    "a result that rests on what an earlier run left there cannot be repeated from the scripts and the data. Read a file of the project, as in `data/{last}`"
                )),
        };
        d.in_file(file)
    }
}

fn is_absolute(text: &str) -> bool {
    let bytes = text.as_bytes();
    text.starts_with('/')
        || (bytes.len() >= 2
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && bytes.get(2).is_none_or(|b| *b == b'/'))
}

/// The folders and file of `text` with `.` and empty parts dropped and `..` applied; `None` if
/// a `..` would climb above the start.
fn normalise(text: &str) -> Option<Vec<&str>> {
    let mut parts: Vec<&str> = Vec::new();
    for part in text.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(parts)
}

/// `root:file` split into the root name and the file, if `text` has that form (and is not a
/// drive letter such as `C:/x`).
pub(crate) fn split_root(text: &str) -> Option<(&str, &str)> {
    let (name, rest) = text.split_once(':')?;
    let identifier =
        !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    let drive = name.len() == 1 && name.as_bytes()[0].is_ascii_alphabetic();
    if identifier && !drive {
        Some((name, rest))
    } else {
        None
    }
}

impl Project {
    /// The real path of a file a script reads: `written` is the string in the script.
    pub fn resolve_read(&self, fs: &dyn FileSystem, written: &str) -> Result<PathBuf, PathProblem> {
        if written.is_empty() {
            return Err(PathProblem::Empty);
        }
        if written.contains('\\') {
            return Err(PathProblem::Backslash);
        }
        if is_absolute(written) {
            return Err(PathProblem::Outside);
        }
        let (base, rest) = match split_root(written) {
            Some((name, rest)) => {
                let root = self
                    .manifest
                    .data_roots
                    .iter()
                    .find(|r| r.name == name)
                    .ok_or_else(|| PathProblem::UnknownRoot(name.to_string()))?;
                let path = Path::new(&root.path);
                let base = if path.is_absolute() {
                    path.to_path_buf()
                } else {
                    self.root.join(path)
                };
                (base, rest)
            }
            None => (self.root.clone(), written),
        };
        // After a data root's name the path is relative to that root; an absolute one is a mistake.
        if is_absolute(rest) {
            return Err(PathProblem::Outside);
        }
        let parts = normalise(rest).ok_or(PathProblem::Outside)?;
        let mut path = base.clone();
        path.extend(&parts);
        check_case(fs, &base, &parts)?;
        check_links(fs, &base, &path)?;
        Ok(path)
    }

    /// The real path of a file a script writes (`save`, `export`): only under the project folder.
    pub fn resolve_write(
        &self,
        fs: &dyn FileSystem,
        written: &str,
    ) -> Result<PathBuf, PathProblem> {
        let unwritable = |why: &str| PathProblem::Unwritable(why.to_string());
        if written.is_empty() {
            return Err(unwritable("the path is empty"));
        }
        if written.contains('\\') {
            return Err(unwritable("paths are written with `/`, not `\\`"));
        }
        if let Some((name, _)) = split_root(written)
            && self.manifest.data_roots.iter().any(|r| r.name == name)
        {
            return Err(unwritable(&format!("the data root `{name}` is read-only")));
        }
        if is_absolute(written) || split_root(written).is_some() {
            return Err(unwritable("it is outside the project"));
        }
        let parts = normalise(written).ok_or_else(|| unwritable("it is outside the project"))?;
        if parts.is_empty() {
            return Err(unwritable("it names the project folder itself"));
        }
        let mut path = self.root.clone();
        path.extend(&parts);
        check_links(fs, &self.root, &path)
            .map_err(|_| unwritable("it leaves the project through a link"))?;
        Ok(path)
    }
}

/// Whether `part`, the first part of a path from the project folder, names one of the two
/// folders the engine keeps for itself, in any case: on a system that does not tell `.ZEFF`
/// from `.zeff` they are one folder.
fn engines_folder(part: &str) -> Option<&'static str> {
    [".zeff", ".zemp"]
        .into_iter()
        .find(|kept| part.eq_ignore_ascii_case(kept))
}

impl Project {
    /// The parts of `path` from the project folder, as the file system really has them: the
    /// deepest part of `path` that exists is resolved through every link, and what does not
    /// exist yet is added as written. `None` for a path that does not lie in the project, and
    /// where the file system cannot say.
    pub fn within(&self, fs: &dyn FileSystem, path: &Path) -> Option<Vec<String>> {
        let real_root = fs.canonicalize(&self.root).ok()?;
        let mut probe = path.to_path_buf();
        let mut rest: Vec<String> = Vec::new();
        let real = loop {
            if let Ok(real) = fs.canonicalize(&probe) {
                break real;
            }
            let name = probe.file_name()?.to_string_lossy().into_owned();
            rest.push(name);
            if !probe.pop() || probe.as_os_str().is_empty() {
                return None;
            }
        };
        let inside = real.strip_prefix(&real_root).ok()?;
        let mut parts: Vec<String> = inside
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect();
        parts.extend(rest.into_iter().rev());
        Some(parts)
    }

    /// The real path of a file a script reads (`import`, and whatever else reads a file for a
    /// script): as [`Project::resolve_read`], and nothing of `.zeff/` or `.zemp/` (open
    /// decision #231, L3; Z0719), by the path as written or through a link or a data root.
    pub fn resolve_script_read(
        &self,
        fs: &dyn FileSystem,
        written: &str,
    ) -> Result<PathBuf, PathProblem> {
        if split_root(written).is_none()
            && !is_absolute(written)
            && let Some(parts) = normalise(written)
            && let Some(folder) = parts.first().and_then(|part| engines_folder(part))
        {
            return Err(PathProblem::Engines(folder.to_string()));
        }
        let path = self.resolve_read(fs, written)?;
        if let Some(real) = self.within(fs, &path)
            && let Some(folder) = real.first().and_then(|part| engines_folder(part))
        {
            return Err(PathProblem::Engines(folder.to_string()));
        }
        Ok(path)
    }

    /// Why a script does not write at `parts`, a path from the project folder; `None` where it
    /// does: under `output/`, or under a folder `zeff.toml` declares writable.
    fn not_for_scripts(&self, parts: &[String]) -> Option<PathProblem> {
        let refuse = |why: String, help: &str| {
            Some(PathProblem::NotForScripts {
                why,
                help: help.to_string(),
            })
        };
        let kept = "write `output/{last}`. No script writes into `scripts/`, `functions/`, `.zeff/` or `.zemp/`";
        let first = parts.first()?;
        if let Some(folder) = KEPT_FOLDERS
            .iter()
            .find(|kept| first.eq_ignore_ascii_case(kept))
        {
            let why = match *folder {
                "scripts" => "`scripts/` holds the project's scripts",
                "functions" => "`functions/` holds the project's functions",
                ".zeff" => "the engine keeps `.zeff/` for itself",
                _ => "Zemp keeps `.zemp/` for itself",
            };
            return refuse(why.to_string(), kept);
        }
        if parts.len() == 1 {
            return refuse(
                "it would lie in the project folder itself, beside `zeff.toml`".to_string(),
                "write `output/{last}`. A bare name, `{last}`, goes there too",
            );
        }
        let under = |folder: &str| {
            let folder: Vec<&str> = folder.split('/').collect();
            parts.len() > folder.len() && folder.iter().zip(parts).all(|(a, b)| a == b)
        };
        if under("output") || self.manifest.writable.iter().any(|folder| under(folder)) {
            return None;
        }
        let folder = parts[..parts.len() - 1].join("/");
        refuse(
            format!("`{folder}/` is not a folder that scripts write into"),
            &format!(
                "write `output/{{last}}`, or declare the folder in zeff.toml with `writable = [\"{folder}\"]` under [project]"
            ),
        )
    }

    /// The real path of a file a script writes (`save`, `export`), and the file's name in the
    /// project as the file system really has it, which is what the run knows it by. As
    /// [`Project::resolve_write`], and only where scripts write (open decision #231, L1 and
    /// L2): the rule is put to the path as written and to where it leads.
    pub fn resolve_script_write(
        &self,
        fs: &dyn FileSystem,
        written: &str,
    ) -> Result<(PathBuf, String), PathProblem> {
        let path = self.resolve_write(fs, written)?;
        let parts: Vec<String> = normalise(written)
            .unwrap_or_default()
            .into_iter()
            .map(str::to_string)
            .collect();
        let as_written: Vec<&str> = parts.iter().map(String::as_str).collect();
        // A folder no script writes into is refused before its case is looked at, so that
        // `Scripts/x.csv` is not answered with the advice to write `scripts/x.csv`.
        if let Some(problem) = self.not_for_scripts(&parts)
            && parts.first().is_some_and(|first| {
                KEPT_FOLDERS
                    .iter()
                    .any(|kept| first.eq_ignore_ascii_case(kept))
            })
        {
            return Err(problem);
        }
        check_case(fs, &self.root, &as_written)?;
        if let Some(problem) = self.not_for_scripts(&parts) {
            return Err(problem);
        }
        let real = self.within(fs, &path).unwrap_or_else(|| parts.clone());
        if real != parts && self.not_for_scripts(&real).is_some() {
            let folder = parts[..parts.len() - 1].join("/");
            return Err(PathProblem::NotForScripts {
                why: format!(
                    "`{folder}/` leads through a link to `{}`, where scripts do not write",
                    real.join("/")
                ),
                help: "write into a folder that is no link, as in `output/{last}`".to_string(),
            });
        }
        Ok((path, real.join("/")))
    }

    /// A file's name in the project as the file system really has it, for a file a script has
    /// read at `path`; `None` for a file of a data root outside the project.
    pub fn known_as(&self, fs: &dyn FileSystem, path: &Path) -> Option<String> {
        self.within(fs, path).map(|parts| parts.join("/"))
    }

    /// Whether the file known as `name` lies where scripts write: under `output/`, or under a
    /// folder declared writable.
    pub fn where_scripts_write(&self, name: &str) -> bool {
        let under = |folder: &str| {
            name.strip_prefix(folder)
                .is_some_and(|rest| rest.starts_with('/'))
        };
        under("output") || self.manifest.writable.iter().any(|folder| under(folder))
    }
}

/// Compare each part of the path with the folder listing (Z0702). A part that does not exist ends
/// the check: a missing file is for the reader to report.
fn check_case(fs: &dyn FileSystem, base: &Path, parts: &[&str]) -> Result<(), PathProblem> {
    let mut folder = base.to_path_buf();
    let mut actual: Vec<String> = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        let Ok(names) = fs.list(&folder) else {
            return Ok(());
        };
        if names.iter().any(|n| n == part) {
            actual.push((*part).to_string());
        } else if let Some(real) = names
            .iter()
            .find(|n| n.to_lowercase() == part.to_lowercase())
        {
            actual.push(real.clone());
            actual.extend(parts[i + 1..].iter().map(|p| (*p).to_string()));
            return Err(PathProblem::CaseMismatch {
                written: parts.join("/"),
                actual: actual.join("/"),
            });
        } else {
            return Ok(());
        }
        folder.push(part);
    }
    Ok(())
}

/// A symbolic link must not lead out of `base`: the deepest part of `path` that exists is resolved
/// and must still be inside it.
fn check_links(fs: &dyn FileSystem, base: &Path, path: &Path) -> Result<(), PathProblem> {
    let Ok(real_base) = fs.canonicalize(base) else {
        return Ok(());
    };
    let mut probe = path.to_path_buf();
    loop {
        if let Ok(real) = fs.canonicalize(&probe) {
            return if real.starts_with(&real_base) {
                Ok(())
            } else {
                Err(PathProblem::Outside)
            };
        }
        if !probe.pop() || probe.as_os_str().is_empty() {
            return Ok(());
        }
    }
}
