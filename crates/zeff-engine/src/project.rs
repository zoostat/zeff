//! Finding and opening a project (Engine and Project Specification, section 2).
//!
//! `zeff` walks up from the current folder to the nearest `zeff.toml`, as Cargo and Git do. Before
//! 0.9.0 launcher and engine are one binary, so a project that pins another engine version cannot
//! be run and is refused with Z0710.

use crate::VERSION;
use crate::fs::FileSystem;
use crate::manifest::{Manifest, parse_manifest};
use std::path::{Path, PathBuf};
use zeff_diagnostics::{Diagnostic, Diagnostics};

/// The name of the project file.
pub const MANIFEST: &str = "zeff.toml";

/// An open project: its folder and its settings.
#[derive(Debug, Clone)]
pub struct Project {
    pub root: PathBuf,
    pub manifest: Manifest,
    /// The text of `zeff.toml`, which the messages about it quote.
    pub manifest_text: String,
    /// What the machine it runs on says of its data roots. Empty unless the caller reads it
    /// ([`Machine::from_env`]), as the command line and the language server do.
    pub machine: Machine,
}

/// What a machine says of the data roots, which the project file does not (Engine and Project
/// Specification, section 2, "Data roots"; open decision #231, L5 and L7).
///
/// A project names its data roots, and each machine says where they lie on it, under `[roots]`
/// in `config.toml` of the engine's own folder: `lfs = "D:/surveys/lfs"`. Collaborators then
/// share one `zeff.toml`. The two folders a root may never be or hold are kept here too.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Machine {
    /// The user's home folder.
    pub home: Option<PathBuf>,
    /// The engine's own folder: `ZEFF_HOME`, or `.zeff` in the home folder.
    pub zeff_home: Option<PathBuf>,
    /// Each root of `[roots]`: its name, and its folder as written or why it cannot be used.
    pub roots: Vec<(String, Result<String, String>)>,
}

/// The name of the user's settings file in the engine's own folder.
pub const CONFIG: &str = "config.toml";

impl Machine {
    /// The machine this process runs on: the home folder and `ZEFF_HOME` from the environment,
    /// and the roots from `config.toml`. In the browser there is neither, and no root has a
    /// folder until the page grants one.
    pub fn from_env(fs: &dyn FileSystem) -> Machine {
        let variable = |name: &str| {
            std::env::var_os(name)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        let home = variable(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
        let zeff_home = variable("ZEFF_HOME").or_else(|| home.as_ref().map(|h| h.join(".zeff")));
        Machine::read(fs, home, zeff_home)
    }

    /// The machine with this home folder and engine folder, its roots read from the settings
    /// file there. A file that cannot be read gives no roots, and one that is not valid TOML
    /// gives none either: the settings of the launcher report it.
    pub fn read(fs: &dyn FileSystem, home: Option<PathBuf>, zeff_home: Option<PathBuf>) -> Machine {
        let mut roots = Vec::new();
        let text = zeff_home
            .as_ref()
            .and_then(|folder| fs.read_to_string(&folder.join(CONFIG)).ok());
        if let Some(text) = text
            && let Ok(document) = toml::de::DeTable::parse(&text)
            && let Some(table) = document.get_ref().get("roots")
            && let toml::de::DeValue::Table(table) = table.get_ref()
        {
            for (key, value) in table.iter() {
                let folder = match value.get_ref() {
                    toml::de::DeValue::String(text) if !text.trim().is_empty() => {
                        Ok(text.to_string())
                    }
                    toml::de::DeValue::String(_) => {
                        Err("its folder in ~/.zeff/config.toml is empty".to_string())
                    }
                    _ => {
                        Err("its folder in ~/.zeff/config.toml is not written as text".to_string())
                    }
                };
                roots.push((key.get_ref().to_string(), folder));
            }
        }
        Machine {
            home,
            zeff_home,
            roots,
        }
    }

    /// The folder this machine gives the root `name`, if it gives one.
    pub fn root(&self, name: &str) -> Option<&Result<String, String>> {
        self.roots
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, folder)| folder)
    }
}

/// Why a project could not be opened.
#[derive(Debug)]
pub enum OpenError {
    /// There is no `zeff.toml` in the folder or above it (Z0709).
    NotInProject,
    /// The project file exists but could not be read.
    Unreadable { path: PathBuf, message: String },
    /// The project file is not valid; `diagnostics` refer to `text`.
    Invalid {
        text: String,
        diagnostics: Diagnostics,
    },
}

/// The nearest folder at or above `start` that holds a `zeff.toml`.
pub fn find_root(fs: &dyn FileSystem, start: &Path) -> Option<PathBuf> {
    let mut folder = Some(start);
    while let Some(dir) = folder {
        if fs.is_file(&dir.join(MANIFEST)) {
            return Some(dir.to_path_buf());
        }
        folder = dir.parent();
    }
    None
}

/// Z0709: a command that needs a project was run outside one.
pub fn not_in_project() -> Diagnostic {
    Diagnostic::error(
        "Z0709",
        "not inside a Zeff project. `zeff new <name>` creates one, and `zeff init` makes this folder one",
    )
}

/// The folders below `root` that hold a `zeff.toml` of their own: projects inside this one
/// (open decision #231, L17), sorted. A folder whose name begins with `.` is not looked into,
/// nor is a project found below, and a folder reached twice through a link is looked into once.
pub fn projects_below(fs: &dyn FileSystem, root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(folder) = stack.pop() {
        let Ok(mut names) = fs.list(&folder) else {
            continue;
        };
        names.sort();
        for name in names.into_iter().rev() {
            let path = folder.join(&name);
            if name.starts_with('.') || !fs.is_dir(&path) {
                continue;
            }
            if !seen.insert(fs.canonicalize(&path).unwrap_or_else(|_| path.clone())) {
                continue;
            }
            if fs.is_file(&path.join(MANIFEST)) {
                found.push(path);
            } else {
                stack.push(path);
            }
        }
    }
    found.sort();
    found
}

/// The exit code a diagnostic leads to (Language Reference, section 3.8): 4 when the engine, the
/// edition or the lock does not match the project, 1 for any other error in the project or script.
pub fn exit_code(diagnostics: &[&Diagnostic]) -> i32 {
    let mismatch = |d: &&Diagnostic| matches!(d.code.as_str(), "Z0706" | "Z0710" | "Z0703");
    if diagnostics.iter().any(mismatch) {
        4
    } else {
        1
    }
}

impl Project {
    /// Find the project that holds `start` and read its `zeff.toml`.
    pub fn open(fs: &dyn FileSystem, start: &Path) -> Result<Project, OpenError> {
        let root = find_root(fs, start).ok_or(OpenError::NotInProject)?;
        let path = root.join(MANIFEST);
        let text = fs
            .read_to_string(&path)
            .map_err(|error| OpenError::Unreadable {
                path: path.clone(),
                message: error.to_string(),
            })?;
        match parse_manifest(MANIFEST, &text) {
            Ok(manifest) => Ok(Project {
                root,
                manifest,
                manifest_text: text,
                machine: Machine::default(),
            }),
            Err(diagnostics) => Err(OpenError::Invalid { text, diagnostics }),
        }
    }

    /// The project must run on exactly the engine it pins (Z0710, exit code 4).
    pub fn check_pin(&self) -> Result<(), Box<Diagnostic>> {
        if self.manifest.zeff == VERSION {
            return Ok(());
        }
        let pinned = &self.manifest.zeff;
        Err(Box::new(Diagnostic::error("Z0710", format!("this project needs Zeff {pinned}, but this is Zeff {VERSION}"))
            .in_file(MANIFEST)
            .primary(self.manifest.zeff_span, "the engine the project pins")
            .help(format!(
                "run it with Zeff {pinned}, which `zeff engine install {pinned}` installs, or move the project to this engine with `zeff engine use {VERSION}`"
            ))))
    }
}

/// The scripts of a project, as their paths from its root with `/` between the parts, in
/// order: every `.zeff` file of the folders named (`scripts`, `functions`), at any depth. A
/// folder the project does not have holds none.
pub fn script_files(
    fs: &dyn FileSystem,
    project: &Project,
    folders: &[&str],
) -> std::io::Result<Vec<String>> {
    fn walk(
        fs: &dyn FileSystem,
        root: &Path,
        folder: &str,
        found: &mut Vec<String>,
    ) -> std::io::Result<()> {
        let mut names = fs.list(&root.join(folder))?;
        names.sort();
        for name in names {
            let shown = format!("{folder}/{name}");
            let path = root.join(&shown);
            if fs.is_dir(&path) {
                walk(fs, root, &shown, found)?;
            } else if name.ends_with(".zeff") && fs.is_file(&path) {
                found.push(shown);
            }
        }
        Ok(())
    }
    let mut found = Vec::new();
    for folder in folders {
        if fs.is_dir(&project.root.join(folder)) {
            walk(fs, &project.root, folder, &mut found)?;
        }
    }
    Ok(found)
}
