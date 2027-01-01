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
    /// A script would make a `zeff.toml`, which makes the folder it lies in a project of
    /// its own (Z0707).
    Manifest,
    /// A data root that cannot be read through (Z0720): its name, why, and what to do.
    Root {
        name: String,
        why: String,
        help: String,
    },
    /// A read by a script from a folder of the project that holds its own `zeff.toml` (Z0701):
    /// the folder, from the project folder.
    Nested(String),
    /// A part of the path differs from the file's real name only in how its accented letters
    /// are stored (Z0702): the path as written and as the file's name has it, and how they differ.
    FormMismatch {
        written: String,
        actual: String,
        how: String,
    },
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
            PathProblem::Root { name, why, help } => Diagnostic::error("Z0720", format!("the data root `{name}` cannot be read: {why}"))
                .primary(span, "a data root is a folder of data outside the project")
                .help(help.replace("{last}", last)),
            PathProblem::Nested(folder) => Diagnostic::error("Z0701", format!("path `{written}` is in `{folder}/`, another project with its own zeff.toml"))
                .primary(span, "projects read only their own files and declared data roots")
                .help(format!("copy the file into this project's `data/`, as `data/{last}`, or move the other project out of this one")),
            PathProblem::FormMismatch { written: shown, actual, how } => {
                Diagnostic::error("Z0702", format!("path `{shown}` differs from `{actual}` only in how its accented letters are stored"))
                    .primary(span, "the file is called differently")
                    .help(format!("{how}. Copy the name from the folder, so that the script also works on Linux, which tells the two apart"))
            }
            PathProblem::Manifest => return PathProblem::Manifest.diagnostic_of_change("write", written, span, file),
            PathProblem::Engines(folder) => Diagnostic::error("Z0719", format!("path `{written}` is in `{folder}/`, which scripts do not read"))
                .primary(span, if folder == ".zemp" { "Zemp keeps this folder for itself" } else { "the engine keeps this folder for itself" })
                .help(format!(
                    "a result that rests on what an earlier run left there cannot be repeated from the scripts and the data. Read a file of the project, as in `data/{last}`"
                )),
        };
        d.in_file(file)
    }
}

impl PathProblem {
    /// [`PathProblem::diagnostic`] for a change to a file other than the writing of one (open
    /// decision #393): `doing` says what was asked, as in "move" or "copy to".
    pub fn diagnostic_of_change(
        &self,
        doing: &str,
        written: &str,
        span: Span,
        file: &str,
    ) -> Diagnostic {
        let last = written
            .rsplit(['/', '\\', ':'])
            .next()
            .filter(|s| !s.is_empty() && !matches!(*s, "." | ".."))
            .unwrap_or("file");
        match self {
            PathProblem::Unwritable(why) => {
                Diagnostic::error("Z0707", format!("cannot {doing} `{written}`: {why}"))
                    .primary(span, "files are changed only under the project folder")
                    .help(format!(
                        "give a path under the project, as in `output/{last}`"
                    ))
                    .in_file(file)
            }
            PathProblem::NotForScripts { why, .. } => {
                // What is moved or removed is there already.
                let why = if matches!(doing, "move" | "remove") {
                    why.replace(
                        "it would lie in the project folder itself, beside `zeff.toml`",
                        "it lies in the project folder itself, where a script changes nothing",
                    )
                } else {
                    why.clone()
                };
                Diagnostic::error("Z0707", format!("cannot {doing} `{written}`: {why}"))
                    .primary(
                        span,
                        "scripts change files only in `output/` and the folders declared writable",
                    )
                    .help(format!(
                        "a script moves, copies to, removes and makes folders only there, as in `output/{last}`. Any other folder is declared in zeff.toml with `writable = [...]` under [project]"
                    ))
                    .in_file(file)
            }
            PathProblem::Manifest => Diagnostic::error(
                "Z0707",
                format!("cannot {doing} `{written}`: a `zeff.toml` makes the folder it lies in a project of its own"),
            )
            .primary(span, "no script makes a `zeff.toml`")
            .help("give the file another name, as in `output/zeff_copy.toml`. A project is made by `zeff new`")
            .in_file(file),
            other => other.diagnostic(written, span, file),
        }
    }

    /// [`PathProblem::diagnostic`] for a look at the files, which reads none of them: a
    /// listing of a folder, or the question whether a path is there (open decision #393).
    pub fn diagnostic_of_look(&self, written: &str, span: Span, file: &str) -> Diagnostic {
        let looks = "a script looks only at the project's own files and its declared data roots";
        match self {
            PathProblem::Outside => {
                Diagnostic::error("Z0701", format!("path `{written}` is outside the project"))
                    .primary(span, looks)
                    .help("a folder outside the project is declared under [data] in zeff.toml, as `shared = { path = \"...\" }`, and is then written `shared:`")
                    .in_file(file)
            }
            PathProblem::Nested(folder) => Diagnostic::error(
                "Z0701",
                format!("path `{written}` is in `{folder}/`, another project with its own zeff.toml"),
            )
            .primary(span, looks)
            .help("the files of another project are looked at from its own scripts. A folder is part of this project when it has no zeff.toml of its own")
            .in_file(file),
            PathProblem::Engines(folder) => Diagnostic::error(
                "Z0719",
                format!("path `{written}` is in `{folder}/`, which scripts do not read"),
            )
            .primary(
                span,
                if folder == ".zemp" {
                    "Zemp keeps this folder for itself"
                } else {
                    "the engine keeps this folder for itself"
                },
            )
            .help("what an earlier run left there is no part of the project's files, and a result that rests on it cannot be repeated from the scripts and the data")
            .in_file(file),
            other => other.diagnostic(written, span, file),
        }
    }
}

impl Project {
    /// The real path of `written` where it names, exactly, a folder scripts write into:
    /// `output`, or a folder declared writable. Such a folder may be made by a script, and
    /// nothing else may be done to the folder itself.
    pub fn writable_folder(&self, fs: &dyn FileSystem, written: &str) -> Option<PathBuf> {
        // A path from the top of the disk, or into a data root, is none of them, and the
        // rule of what a script writes says so.
        let path = self.resolve_write(fs, written).ok()?;
        let joined = normalise(written)?.join("/");
        (joined == "output" || self.manifest.writable.contains(&joined)).then_some(path)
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
pub(crate) fn normalise(text: &str) -> Option<Vec<&str>> {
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
            Some((name, rest)) => (self.root_folder(fs, name)?, rest),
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
pub(crate) fn engines_folder(part: &str) -> Option<&'static str> {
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
        if let Some(real) = self.within(fs, &path) {
            if let Some(folder) = real.first().and_then(|part| engines_folder(part)) {
                return Err(PathProblem::Engines(folder.to_string()));
            }
            if let Some(folder) = self.nested(fs, &real) {
                return Err(PathProblem::Nested(folder));
            }
        }
        Ok(path)
    }

    /// The first folder of `parts`, a path from the project folder, that holds a `zeff.toml` of
    /// its own: another project inside this one (open decision #231, L17). The file itself,
    /// the last part, is no folder.
    pub fn nested(&self, fs: &dyn FileSystem, parts: &[String]) -> Option<String> {
        let mut folder = self.root.clone();
        for (i, part) in parts.iter().enumerate().take(parts.len().saturating_sub(1)) {
            folder.push(part);
            if fs.is_file(&folder.join(crate::project::MANIFEST)) {
                return Some(parts[..=i].join("/"));
            }
        }
        None
    }

    /// The folder of the data root `name` on this machine (section 2, "Data roots"; open
    /// decision #231, L5 to L7). The machine's own folder for it comes first, from `[roots]` in
    /// its `config.toml`, then a relative `path` of the project file. A root that is the whole
    /// disk, the home folder or the engine's own folder, or that holds the project or lies in
    /// it, is refused (Z0720): through it a script could read anything, or this project's
    /// files under a second name that the read-only rule does not cover.
    fn root_folder(&self, fs: &dyn FileSystem, name: &str) -> Result<PathBuf, PathProblem> {
        let root = self
            .manifest
            .data_roots
            .iter()
            .find(|r| r.name == name)
            .ok_or_else(|| PathProblem::UnknownRoot(name.to_string()))?;
        let refuse = |why: String, help: String| PathProblem::Root {
            name: name.to_string(),
            why,
            help,
        };
        let elsewhere = format!(
            "name the folder that holds the data alone, as `{name} = \"D:/surveys/{name}\"` under [roots] in ~/.zeff/config.toml"
        );
        let folder = match self.machine.root(name) {
            Some(Ok(written)) => {
                let expanded = match (written.strip_prefix("~/"), &self.machine.home) {
                    (Some(rest), Some(home)) => home.join(rest),
                    _ => PathBuf::from(written),
                };
                // A whole path as this machine writes one. A path of another system, such as
                // `D:/surveys` on Linux, would be read from wherever the command is run.
                if !expanded.is_absolute() {
                    return Err(refuse(
                        format!(
                            "its folder in ~/.zeff/config.toml, `{written}`, is not a whole path on this machine"
                        ),
                        "write the whole path of the folder as this machine gives it, or begin it with `~/` for a folder in your home folder".to_string(),
                    ));
                }
                expanded
            }
            Some(Err(why)) => {
                return Err(refuse(
                    why.clone(),
                    format!("write it as `{name} = \"D:/surveys/{name}\"` under [roots]"),
                ));
            }
            None => match &root.path {
                Some(path) => self.root.join(path),
                None => {
                    return Err(refuse(
                        "it has no folder on this machine".to_string(),
                        format!(
                            "add `{name} = \"D:/surveys/{name}\"` under [roots] in ~/.zeff/config.toml, with the folder where the data lie on this machine"
                        ),
                    ));
                }
            },
        };
        // A folder is judged by where it really lies: through its links where it exists, and
        // with its `..` applied where it does not.
        let folder = lexical(&folder);
        let real_of = |path: &Path| fs.canonicalize(path).unwrap_or_else(|_| lexical(path));
        let real = real_of(&folder);
        let shown = real.display();
        if real.parent().is_none() {
            return Err(refuse(
                format!("its folder `{shown}` is the whole disk"),
                elsewhere,
            ));
        }
        if let Some(home) = &self.machine.home {
            let home = real_of(home);
            if real == home {
                return Err(refuse(
                    format!("its folder `{shown}` is your home folder"),
                    elsewhere,
                ));
            }
            if home.starts_with(&real) {
                return Err(refuse(
                    format!("its folder `{shown}` holds your home folder"),
                    elsewhere,
                ));
            }
        }
        if let Some(zeff_home) = &self.machine.zeff_home {
            let zeff_home = real_of(zeff_home);
            let why = if real == zeff_home {
                Some("is Zeff's own folder, with its settings and keys")
            } else if zeff_home.starts_with(&real) {
                Some("holds Zeff's own folder, with its settings and keys")
            } else if real.starts_with(&zeff_home) {
                Some("lies in Zeff's own folder, with its settings and keys")
            } else {
                None
            };
            if let Some(why) = why {
                return Err(refuse(format!("its folder `{shown}` {why}"), elsewhere));
            }
        }
        let project = real_of(&self.root);
        if project.starts_with(&real) {
            return Err(refuse(
                format!("its folder `{shown}` holds this project"),
                elsewhere,
            ));
        }
        if real.starts_with(&project) {
            return Err(refuse(
                format!("its folder `{shown}` lies inside this project"),
                format!(
                    "read the files by their paths in the project, as `data/{{last}}`, and take `{name}` out of [data] in zeff.toml"
                ),
            ));
        }
        Ok(folder)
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
        if let Some(folder) = self.nested(fs, &real) {
            return Err(PathProblem::NotForScripts {
                why: format!("`{folder}/` is another project, with its own zeff.toml"),
                help: "write into this project's `output/`, as in `output/{last}`".to_string(),
            });
        }
        // A `zeff.toml` makes the folder it lies in a project of its own, which this
        // project's scripts then neither read nor write: no script makes one.
        if parts
            .last()
            .is_some_and(|last| last.eq_ignore_ascii_case(crate::project::MANIFEST))
        {
            return Err(PathProblem::Manifest);
        }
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
        } else if let Some(real) = names
            .iter()
            .find(|n| composed(&n.to_lowercase()) == composed(&part.to_lowercase()))
        {
            // One name, its accented letters stored in another form (open decision #231, L14):
            // macOS opens either, and Linux only the one the file has.
            let how = how_stored(part, real);
            actual.push(real.clone());
            actual.extend(parts[i + 1..].iter().map(|p| (*p).to_string()));
            return Err(PathProblem::FormMismatch {
                written: parts.join("/"),
                actual: actual.join("/"),
                how,
            });
        } else {
            return Ok(());
        }
        folder.push(part);
    }
    Ok(())
}

/// `path` with its `.` parts dropped and each `..` applied to the part before it, by the text
/// alone; a `..` above the start is kept.
fn lexical(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// `text` with every accented letter in its composed form (Unicode's NFC).
fn composed(text: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    text.nfc().collect()
}

/// How a name as written and the file's name store their accented letters, said for the help.
fn how_stored(written: &str, real: &str) -> String {
    let count = |text: &str| text.chars().count();
    let whole = "each accented letter as one character";
    let parted = "a letter followed by a separate accent";
    if count(written) < count(real) {
        format!("the script writes {whole}, and the file's name has {parted}")
    } else if count(written) > count(real) {
        format!("the script writes {parted}, and the file's name has {whole}")
    } else {
        "the script and the file's name store the accented letters in different forms".to_string()
    }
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
