//! `zeff new <name>`: a new project folder, and `zeff init [name]`: the folder it is run in made
//! a project (Engine and Project Specification, section 2; open decision #231, L16 and L17).

use crate::VERSION;
use crate::fs::FileSystem;
use crate::project::MANIFEST;
use std::path::{Path, PathBuf};

/// Why a project could not be created.
#[derive(Debug, PartialEq, Eq)]
pub enum NewError {
    /// The name is not a project name; the text says what to write instead.
    BadName { name: String, advice: String },
    /// The folder is already there; `zeff new` never changes an existing folder.
    Exists(PathBuf),
    /// A file or folder could not be created.
    Io(String),
    /// The folder lies inside another project, whose `zeff.toml` is given (open decision #231,
    /// L17): the outer project would read every file of the inner one as its own.
    InsideProject(PathBuf),
}

/// A project name: lowercase letters and digits, with `_` or `-` between words (the naming
/// convention of Language Reference section 3.6, "Projects").
pub fn check_name(name: &str) -> Result<(), NewError> {
    check_name_for(name, "new")
}

/// The same, with the advice written for `zeff <command>`.
fn check_name_for(name: &str, command: &str) -> Result<(), NewError> {
    let bad = |advice: String| {
        Err(NewError::BadName {
            name: name.to_string(),
            advice,
        })
    };
    if name.is_empty() {
        return bad(format!(
            "give the project a name, as in `zeff {command} schooling`"
        ));
    }
    let tidy: String = name
        .chars()
        .map(|c| {
            if c.is_whitespace() {
                '_'
            } else {
                c.to_ascii_lowercase()
            }
        })
        .collect();
    let ok = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-';
    let starts = name
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    if name.chars().all(ok) && starts && name.len() <= 64 {
        return Ok(());
    }
    if tidy != name
        && tidy.chars().all(ok)
        && tidy
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    {
        return bad(format!(
            "write it in lowercase with `_` or `-` between words: `zeff {command} {tidy}`"
        ));
    }
    bad("use lowercase letters and digits, with `_` or `-` between words, starting with a letter or a digit, in at most 64 characters".into())
}

/// The text of the new project's `zeff.toml`.
pub fn manifest_text(name: &str) -> String {
    let line = |setting: String, comment: &str| format!("{setting:<26}# {comment}\n");
    format!(
        "[project]\n{}{}{}",
        line(format!("name = \"{name}\""), "the project's name"),
        line(
            format!("zeff = \"{VERSION}\""),
            "the engine this project runs on, exactly"
        ),
        line(
            "edition = \"preview\"".to_string(),
            "\"2027\" from Zeff 1.0.0"
        ),
    )
}

/// The text of the new project's `.gitignore`: what is rebuilt is left out, and so is the data
/// unless the user adds it on purpose (section 2, `zeff new`).
pub const GITIGNORE: &str = "# Rebuilt on every run, so not shared.\n.zeff/cache/\n.zeff/fetched/\n.zeff/runs/\n.zeff/schemas/\n.zeff/open.lock\n.zeff/session.zeff\n.zemp/views.json\n\n# Data stays out of Git unless you add it on purpose.\ndata/\n";

/// The text of the new project's `scripts/main.zeff`.
pub const MAIN_SCRIPT: &str = "// scripts/main.zeff — the script `zeff run` starts from.\n// Put your data in data/ and read it with import(\"data/yourfile.csv\").\n";

/// Create the folder `parent/name` with `zeff.toml`, `scripts/main.zeff`, `data/` and a
/// `.gitignore`. Returns the new project folder. If something goes wrong half-way, what was made
/// is removed again.
pub fn create_project(fs: &dyn FileSystem, parent: &Path, name: &str) -> Result<PathBuf, NewError> {
    check_name(name)?;
    if let Some(outer) = crate::project::find_root(fs, parent) {
        return Err(NewError::InsideProject(outer.join(MANIFEST)));
    }
    let root = parent.join(name);
    if fs.is_dir(&root) || fs.is_file(&root) {
        return Err(NewError::Exists(root));
    }
    let io = |e: std::io::Error| NewError::Io(e.to_string());
    fs.create_dir(&root).map_err(io)?;
    let build = || -> std::io::Result<()> {
        fs.write(&root.join(MANIFEST), manifest_text(name).as_bytes())?;
        fs.write(&root.join(".gitignore"), GITIGNORE.as_bytes())?;
        fs.create_dir(&root.join("scripts"))?;
        fs.write(
            &root.join("scripts").join("main.zeff"),
            MAIN_SCRIPT.as_bytes(),
        )?;
        fs.create_dir(&root.join("data"))
    };
    if let Err(error) = build() {
        let _ = fs.remove_dir_all(&root);
        return Err(io(error));
    }
    Ok(root)
}

/// Why a folder could not be made a project by `zeff init`.
#[derive(Debug, PartialEq, Eq)]
pub enum InitError {
    /// The folder is a project already; its `zeff.toml` is given.
    AlreadyProject(PathBuf),
    /// The name given, or the folder's, is not a project name; the text says what to write.
    BadName { name: String, advice: String },
    /// No project name can be made of the folder's name, and none was given.
    NoName(String),
    /// The folder lies inside another project, whose `zeff.toml` is given (L17).
    InsideProject(PathBuf),
    /// A folder below holds a project of its own, whose `zeff.toml` is given: the new project
    /// would hold it (L17).
    HoldsProject(PathBuf),
    /// The folder is one no project may be made of: the home folder or one holding it, a
    /// whole disk, or the engine's own folder. The text says which.
    TooWide { folder: PathBuf, what: &'static str },
    /// A file or folder could not be created.
    Io(String),
}

/// What `zeff init` adds to a folder, worked out before anything is written, so that it can
/// be listed first (open decision #231, L16).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitPlan {
    /// The folder made a project.
    pub root: PathBuf,
    /// The project's name.
    pub name: String,
    /// Whether the name was made from the folder's name, which was not one as it stood.
    pub renamed: bool,
    /// What is added, as paths from the folder, a folder ending in `/`, in the order written.
    pub adds: Vec<String>,
    /// Whether a `.gitignore` was there already, which is kept as it is.
    pub kept_gitignore: bool,
    /// Whether `data/` was there already with something in it, which the new `.gitignore`
    /// leaves out of Git.
    pub data_left_out: bool,
    /// The scripts that lie beside `zeff.toml` rather than in `scripts/`, which are not moved.
    pub loose_scripts: Vec<String>,
}

/// The name a folder's name gives a project: the name itself when it is one, or else the
/// name in lowercase with every other character `_` (`My Thesis` gives `my_thesis`).
fn name_of_folder(folder: &str) -> Option<String> {
    if check_name(folder).is_ok() {
        return Some(folder.to_string());
    }
    let mut tidy = String::new();
    for c in folder.chars() {
        let c = c.to_ascii_lowercase();
        if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' {
            tidy.push(c);
        } else if !tidy.ends_with('_') {
            tidy.push('_');
        }
    }
    let tidy = tidy.trim_matches(|c| c == '_' || c == '-').to_string();
    check_name(&tidy).is_ok().then_some(tidy)
}

/// Work out what `zeff init` would add to `folder`, refusing a folder that cannot be made a
/// project. `home` and `zeff_home` are the user's home folder and the engine's own folder.
pub fn plan_init(
    fs: &dyn FileSystem,
    folder: &Path,
    name: Option<&str>,
    home: Option<&Path>,
    zeff_home: Option<&Path>,
) -> Result<InitPlan, InitError> {
    if fs.is_file(&folder.join(MANIFEST)) {
        return Err(InitError::AlreadyProject(folder.join(MANIFEST)));
    }
    if let Some(outer) = folder
        .parent()
        .and_then(|parent| crate::project::find_root(fs, parent))
    {
        return Err(InitError::InsideProject(outer.join(MANIFEST)));
    }
    let real = |path: &Path| fs.canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let here = real(folder);
    let too_wide = |what| {
        Err(InitError::TooWide {
            folder: folder.to_path_buf(),
            what,
        })
    };
    if here.parent().is_none() {
        return too_wide("a whole disk");
    }
    if let Some(home) = home.map(real) {
        if here == home {
            return too_wide("your home folder");
        }
        if home.starts_with(&here) {
            return too_wide("a folder that holds your home folder");
        }
    }
    if let Some(zeff_home) = zeff_home.map(real)
        && (here.starts_with(&zeff_home) || zeff_home.starts_with(&here))
    {
        return too_wide("the Zeff folder, or a folder in it or above it");
    }
    if let Some(inner) = crate::project::projects_below(fs, folder)
        .into_iter()
        .next()
    {
        return Err(InitError::HoldsProject(inner.join(MANIFEST)));
    }
    let folder_name = folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let (name, renamed) = match name {
        Some(name) => match check_name_for(name, "init") {
            Ok(()) => (name.to_string(), false),
            Err(NewError::BadName { name, advice }) => {
                return Err(InitError::BadName { name, advice });
            }
            Err(_) => unreachable!("a name is refused only as a bad name"),
        },
        None => match name_of_folder(&folder_name) {
            Some(name) => {
                let renamed = name != folder_name;
                (name, renamed)
            }
            None => return Err(InitError::NoName(folder_name)),
        },
    };
    let scripts = folder.join("scripts");
    let data = folder.join("data");
    let has_script = fs.list(&scripts).is_ok_and(|names| {
        names
            .iter()
            .any(|n| n.ends_with(".zeff") && fs.is_file(&scripts.join(n)))
    });
    let mut adds = vec![MANIFEST.to_string()];
    if !fs.is_dir(&scripts) {
        adds.push("scripts/".to_string());
    }
    if !has_script {
        adds.push("scripts/main.zeff".to_string());
    }
    let data_there = fs.is_dir(&data);
    if !data_there {
        adds.push("data/".to_string());
    }
    let kept_gitignore = fs.is_file(&folder.join(".gitignore"));
    if !kept_gitignore {
        adds.push(".gitignore".to_string());
    }
    let mut loose_scripts: Vec<String> = fs
        .list(folder)
        .unwrap_or_default()
        .into_iter()
        .filter(|n| n.ends_with(".zeff") && fs.is_file(&folder.join(n)))
        .collect();
    loose_scripts.sort();
    Ok(InitPlan {
        root: folder.to_path_buf(),
        name,
        renamed,
        adds,
        kept_gitignore,
        data_left_out: !kept_gitignore
            && data_there
            && fs.list(&data).is_ok_and(|names| !names.is_empty()),
        loose_scripts,
    })
}

/// Add what the plan lists, and nothing else: the folders first, then the files, `zeff.toml`
/// last, so that a folder where something failed is not left a project. The folders made are
/// removed again on a failure.
pub fn apply_init(fs: &dyn FileSystem, plan: &InitPlan) -> Result<(), InitError> {
    let io = |e: std::io::Error| InitError::Io(e.to_string());
    let mut made: Vec<PathBuf> = Vec::new();
    let mut build = || -> std::io::Result<()> {
        for folder in plan.adds.iter().filter(|a| a.ends_with('/')) {
            let path = plan.root.join(folder.trim_end_matches('/'));
            fs.create_dir(&path)?;
            made.push(path);
        }
        for file in plan.adds.iter().filter(|a| !a.ends_with('/')) {
            let path = plan.root.join(file);
            match file.as_str() {
                "scripts/main.zeff" => fs.write(&path, MAIN_SCRIPT.as_bytes())?,
                ".gitignore" => fs.write(&path, GITIGNORE.as_bytes())?,
                _ => {}
            }
        }
        fs.write(
            &plan.root.join(MANIFEST),
            manifest_text(&plan.name).as_bytes(),
        )
    };
    if let Err(error) = build() {
        for folder in made.iter().rev() {
            let _ = fs.remove_dir_all(folder);
        }
        return Err(io(error));
    }
    Ok(())
}
