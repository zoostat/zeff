//! Files and folders from a script (open decision #393, points 1, 2 and 4): what a function
//! asks of the engine to list a folder, to say whether a path is there, and to move, copy or
//! remove a file or a folder or make a folder.
//!
//! **What may be looked at.** Whatever a script may read: the project and its data roots, by
//! the path rules of a read (Engine and Project Specification, section 2). `.zeff/` and
//! `.zemp/` are left out of every listing without a word, and a path into them is refused as
//! a read of them is (Z0719). A folder that is another project, with its own `zeff.toml`, is
//! listed and not gone into, since nothing in it can be read; and so is a link to a folder,
//! which may lead out of the project or back to a folder above it.
//!
//! **What may be changed.** Only where scripts write: under `output/` and the folders that
//! `zeff.toml` declares writable (Z0707 elsewhere). Never a file that a run found and read
//! (Z0718), by the rule the writing of a file keeps. A copy reads its source, which may be any
//! file a script may read, and writes its destination; a move does both and takes the source
//! away, so the source is read by the run as the source of any other file it makes is. A link
//! is never moved or removed, alone or in a folder: what it leads to is changed under its own
//! path.
//!
//! **The same on every computer.** Names are given in the order in which the language sorts
//! text, by code point, a folder's contents directly after the folder. A listing holds no
//! time and no owner. A path that differs from a file's name only in case is not that file:
//! the question whether it is there is answered no, on a system that tells the two apart and
//! on one that does not.
//!
//! Every change is kept, in the order made, for the run's record (point 3).

use super::{FileChanged, ProjectFiles};
use crate::paths::{PathProblem, engines_folder};
use std::path::{Path, PathBuf};
use zeff_core::runtime::{Fail, FileChange, Files, Listed, Written, fail};
use zeff_diagnostics::{Diagnostic, Span};

/// The real places a listing is held to.
struct Bounds {
    /// The project folder.
    root: Option<PathBuf>,
    /// The folder scripts read the listed paths from: the project folder, or a data root.
    base: Option<PathBuf>,
    /// Whether that is the project folder, where a folder with a `zeff.toml` of its own is
    /// another project. In a data root it is a folder like any other, as it is for a read.
    project: bool,
}

impl Bounds {
    /// Whether `real` lies in a folder the engine or Zemp keeps for itself.
    fn engines(&self, real: &Path) -> bool {
        self.root
            .as_ref()
            .and_then(|root| real.strip_prefix(root).ok())
            .and_then(|rest| rest.components().next())
            .is_some_and(|first| engines_folder(&first.as_os_str().to_string_lossy()).is_some())
    }

    /// Whether `real` lies where scripts read the listed paths from.
    fn holds(&self, real: &Path) -> bool {
        self.base
            .as_ref()
            .is_some_and(|base| real.starts_with(base))
    }
}

/// A folder that could not be walked: it could not be read, or it holds a link.
enum NotWalked {
    Unread(std::io::Error),
    Link(String),
}

/// One file or folder inside a folder that is moved, copied or removed: its path from that
/// folder, with `/`, and whether it is a folder.
struct Inside {
    rest: String,
    folder: bool,
}

/// A path as a script wrote it with nothing after its last name: `output/run/` is
/// `output/run`. A path of nothing but `/` is left, and is refused as the path from the top
/// of the disk that it is.
fn trimmed(written: &str) -> &str {
    match written.trim_end_matches('/') {
        "" => written,
        trimmed => trimmed,
    }
}

/// A folder's name with the mark of a folder after it: `output/run/`, and `lfs:` as it is.
fn as_folder(name: &str) -> String {
    if name.ends_with(':') {
        name.to_string()
    } else {
        format!("{name}/")
    }
}

/// The path of what lies at `rest` inside the folder a script wrote as `folder`.
fn inside(folder: &str, rest: &str) -> String {
    if folder.is_empty() || folder.ends_with(':') {
        format!("{folder}{rest}")
    } else {
        format!("{folder}/{rest}")
    }
}

impl ProjectFiles<'_> {
    /// A refusal to change a file (Z0707), said of the path `written`.
    fn refused(
        doing: &str,
        written: Written<'_>,
        why: &str,
        label: &str,
        help: &str,
        script: &str,
    ) -> Fail {
        fail(
            Diagnostic::error("Z0707", format!("cannot {doing} `{}`: {why}", written.path))
                .in_file(script)
                .primary(written.span, label)
                .help(help),
        )
    }

    /// The names in the folder at `path`, in the order in which the language sorts text: by
    /// code point, which is the order of their bytes.
    fn names(&self, path: &Path) -> std::io::Result<Vec<String>> {
        let mut names = self.fs.list(path)?;
        names.sort();
        Ok(names)
    }

    /// Whether `path` is a link: its real place is not its name in the real place of the
    /// folder it is in.
    fn is_link(&self, path: &Path) -> bool {
        let (Some(above), Some(name)) = (path.parent(), path.file_name()) else {
            return false;
        };
        match (self.fs.canonicalize(path), self.fs.canonicalize(above)) {
            (Ok(real), Ok(real_above)) => real != real_above.join(name),
            _ => false,
        }
    }

    /// The listing of the folder at `path`, whose real place is `real` and which a script
    /// writes as `written`. One look at each entry, so that a folder of many files is
    /// listed as fast as it is read.
    fn list_into(
        &self,
        path: &Path,
        real: Option<&Path>,
        written: &str,
        recursive: bool,
        bounds: &Bounds,
        out: &mut Vec<Listed>,
    ) -> std::io::Result<()> {
        for name in self.names(path)? {
            let child = path.join(&name);
            let child_written = inside(written, &name);
            let real_child = self.fs.canonicalize(&child).ok();
            // What the engine and Zemp keep for themselves is left out without a word, and
            // so is a link that leads there, since a read follows a link.
            if real_child
                .as_deref()
                .is_some_and(|real| bounds.engines(real))
            {
                continue;
            }
            // A file that a link leads to outside what scripts read has its name here and
            // nothing more.
            let link = real_child.as_deref() != real.map(|real| real.join(&name)).as_deref();
            let readable = !link || real_child.as_deref().is_some_and(|real| bounds.holds(real));
            if self.fs.is_dir(&child) {
                out.push(Listed {
                    path: child_written.clone(),
                    folder: true,
                    size: None,
                });
                // A link to a folder is not gone into: it may lead out of the project, or
                // back to a folder above it. Nor is another project, with its own zeff.toml.
                let another =
                    bounds.project && self.fs.is_file(&child.join(crate::project::MANIFEST));
                if recursive && !link && !another {
                    self.list_into(
                        &child,
                        real_child.as_deref(),
                        &child_written,
                        recursive,
                        bounds,
                        out,
                    )?;
                }
            } else if self.fs.is_file(&child) {
                out.push(Listed {
                    path: child_written,
                    folder: false,
                    size: readable
                        .then(|| self.fs.metadata(&child).ok().map(|info| info.size))
                        .flatten(),
                });
            }
        }
        Ok(())
    }

    /// [`Files::list`] for a script of this project.
    pub(super) fn list_for_script(
        &self,
        written: &str,
        recursive: bool,
        span: Span,
        script: &str,
    ) -> Result<Vec<Listed>, Fail> {
        {
            let mut met = self.met.borrow_mut();
            met.asked = true;
            met.listed = true;
        }
        // The files that ship with Zeff, which lie in no folder.
        if let Some(rest) = written.strip_prefix("zeff:") {
            if !rest.trim_matches('/').is_empty() {
                return Err(fail(
                    Diagnostic::error("Z0715", format!("no folder `{written}` ships with Zeff"))
                        .in_file(script)
                        .primary(span, "the `zeff:` root has no folders")
                        .help("`zeff:` alone lists the files that ship with Zeff"),
                ));
            }
            let mut names = zeff_datasets::files();
            names.sort();
            return Ok(names
                .into_iter()
                .map(|name| Listed {
                    size: zeff_datasets::file(&name).map(|bytes| bytes.len() as u64),
                    path: format!("zeff:{name}"),
                    folder: false,
                })
                .collect());
        }
        let written = trimmed(written);
        let path = if written.is_empty() {
            self.project.root.clone()
        } else {
            let path = self
                .project
                .resolve_script_read(self.fs, written)
                .map_err(|p| fail(p.diagnostic_of_look(written, span, script)))?;
            if self.fs.is_file(&path) {
                return Err(fail(
                    Diagnostic::error("Z0715", format!("`{written}` is a file, not a folder"))
                        .in_file(script)
                        .primary(span, "a file")
                        .help("give the folder whose files are wanted, or leave the path out for the whole project"),
                ));
            }
            if !self.fs.is_dir(&path) {
                return Err(fail(
                    Diagnostic::error("Z0715", format!("no folder `{written}` in the project"))
                        .in_file(script)
                        .primary(span, "the folder is not there")
                        .help("write the folder's path from the project folder, as in `data`, or leave the path out for the whole project"),
                ));
            }
            // Another project inside this one is not looked into, as it is not read.
            if path != self.project.root
                && crate::paths::split_root(written).is_none()
                && self.fs.is_file(&path.join(crate::project::MANIFEST))
            {
                return Err(fail(
                    PathProblem::Nested(written.to_string())
                        .diagnostic_of_look(written, span, script),
                ));
            }
            path
        };
        // The folder as the listing says it: from the project folder or the data root, with
        // no `.` and no `..`.
        let parts = |text: &str| crate::paths::normalise(text).unwrap_or_default().join("/");
        let said = match crate::paths::split_root(written) {
            Some((name, rest)) => format!("{name}:{}", parts(rest)),
            None => parts(written),
        };
        let canonical = |path: &Path| self.fs.canonicalize(path).ok();
        let root = canonical(&self.project.root);
        let bounds = Bounds {
            base: match crate::paths::split_root(written) {
                Some((name, _)) => self
                    .project
                    .resolve_read(self.fs, &format!("{name}:"))
                    .ok()
                    .and_then(|folder| canonical(&folder)),
                None => root.clone(),
            },
            project: crate::paths::split_root(written).is_none(),
            root,
        };
        let mut out = Vec::new();
        self.list_into(
            &path,
            canonical(&path).as_deref(),
            &said,
            recursive,
            &bounds,
            &mut out,
        )
        .map_err(|e| {
            fail(
                Diagnostic::error("Z0715", format!("cannot list `{written}`: {e}"))
                    .in_file(script)
                    .primary(span, "the folder could not be read"),
            )
        })?;
        Ok(out)
    }

    /// [`Files::exists`] for a script of this project.
    pub(super) fn exists_for_script(
        &self,
        written: &str,
        span: Span,
        script: &str,
    ) -> Result<bool, Fail> {
        {
            let mut met = self.met.borrow_mut();
            met.asked = true;
            met.listed = true;
        }
        if let Some(name) = written.strip_prefix("zeff:") {
            return Ok(zeff_datasets::files().iter().any(|file| file == name));
        }
        let written = trimmed(written);
        match self.project.resolve_script_read(self.fs, written) {
            Ok(path) => Ok(self.fs.is_file(&path) || self.fs.is_dir(&path)),
            // A name that differs from the file's only in its case, or in how its accents
            // are stored, is not the file's name on every computer.
            Err(PathProblem::CaseMismatch { .. } | PathProblem::FormMismatch { .. }) => Ok(false),
            Err(problem) => Err(fail(problem.diagnostic_of_look(written, span, script))),
        }
    }

    /// Where a script may change `written`: its real path and the name the project knows it
    /// by. `doing` says what was asked, for the refusal.
    fn changed_at(
        &self,
        doing: &str,
        written: Written<'_>,
        script: &str,
    ) -> Result<(PathBuf, String), Fail> {
        let shown = trimmed(written.path);
        if self.project.writable_folder(self.fs, shown).is_some() {
            return Err(Self::refused(
                doing,
                written,
                &format!("`{shown}/` is a folder that scripts write into, and stays where it is"),
                "the folder itself",
                &format!(
                    "a script changes what the folder holds, as in `{shown}/tables`, and never the folder"
                ),
                script,
            ));
        }
        self.project
            .resolve_script_write(self.fs, shown)
            .map_err(|p| fail(p.diagnostic_of_change(doing, written.path, written.span, script)))
    }

    /// A file that a run found and read is not changed (Z0718): `name` is the file as the
    /// project knows it, `shown` the path to say it by.
    fn keep_input(
        &self,
        doing: &str,
        name: &str,
        shown: &str,
        span: Span,
        script: &str,
    ) -> Result<(), Fail> {
        let Some((reader, this_run)) = self.read_as_input(name) else {
            return Ok(());
        };
        let help = if this_run {
            "the file that was read stays as it was, so that the run can be repeated. Copy it, and change the copy"
        } else {
            "a file that a run found and read is an input of the project, and no script changes it. Copy it, and change the copy. To be rid of it, remove it by hand"
        };
        Err(fail(
            Diagnostic::error(
                "Z0718",
                format!("cannot {doing} `{shown}`: {reader} read it"),
            )
            .in_file(script)
            .primary(span, "a file that a run has read is never changed")
            .help(help),
        ))
    }

    /// What the folder at `path` holds, at every depth, each folder before its contents. A
    /// link among it stops the walk: what a link leads to is not the folder's own.
    fn held(&self, path: &Path, rest: &str, out: &mut Vec<Inside>) -> Result<(), NotWalked> {
        for name in self.names(path).map_err(NotWalked::Unread)? {
            let child = path.join(&name);
            let child_rest = inside(rest, &name);
            if self.is_link(&child) {
                return Err(NotWalked::Link(child_rest));
            }
            let folder = self.fs.is_dir(&child);
            out.push(Inside {
                rest: child_rest.clone(),
                folder,
            });
            if folder {
                self.held(&child, &child_rest, out)?;
            }
        }
        Ok(())
    }

    /// The refusal of a folder that could not be walked.
    fn not_walked(doing: &str, written: Written<'_>, why: NotWalked, script: &str) -> Fail {
        match why {
            NotWalked::Unread(e) => Self::refused(
                doing,
                written,
                &e.to_string(),
                "the folder could not be read",
                "see that the folder can be opened",
                script,
            ),
            NotWalked::Link(rest) => Self::refused(
                doing,
                written,
                &format!(
                    "it holds a link, `{}`",
                    inside(trimmed(written.path), &rest)
                ),
                "a folder that holds a link",
                "a script moves, copies and removes files and folders, and never a link. Take the link away by hand",
                script,
            ),
        }
    }

    /// A link is not moved or removed: the refusal, where `path` is one.
    fn no_link(
        &self,
        doing: &str,
        written: Written<'_>,
        path: &Path,
        script: &str,
    ) -> Result<(), Fail> {
        if !self.is_link(path) {
            return Ok(());
        }
        Err(Self::refused(
            doing,
            written,
            "it is a link",
            "a link",
            "a script changes the file or folder a link leads to, under its own path, and never the link",
            script,
        ))
    }

    /// The hash of the file at `path` as it is now.
    fn hash_of(&self, path: &Path) -> Option<String> {
        self.fs
            .read(path)
            .ok()
            .map(|bytes| zeff_hash::hash_hex(&bytes))
    }

    /// The file known as `name` is no longer there: the run wrote it no more, and a file of
    /// that name written from here on is not the one the run found.
    fn gone(&self, name: &str) {
        let mut seen = self.seen.borrow_mut();
        seen.found.remove(name);
        seen.written.retain(|written| written != name);
        seen.hashes_written.remove(name);
    }

    fn keep_change(
        &self,
        what: &'static str,
        path: String,
        to: Option<String>,
        before: Option<String>,
        after: Option<String>,
        earlier: bool,
    ) {
        self.seen.borrow_mut().changes.push(FileChanged {
            what,
            path,
            to,
            before,
            after,
            earlier,
        });
    }

    /// Whether this run wrote the file `name`, so that it is the run's own to take away.
    fn own_file(&self, name: &str) -> bool {
        self.seen.borrow().written.iter().any(|own| own == name)
    }

    /// [`Files::change`] for a script of this project.
    pub(super) fn change_for_script(
        &self,
        change: FileChange<'_>,
        script: &str,
    ) -> Result<(), Fail> {
        {
            let mut met = self.met.borrow_mut();
            met.asked = true;
            met.wrote = true;
        }
        match change {
            FileChange::MakeFolder { path } => self.make_folder(path, script),
            FileChange::Remove { path, recursive } => self.remove(path, recursive, script),
            FileChange::Copy { from, to, replace } => self.carry(from, to, replace, false, script),
            FileChange::Move { from, to, replace } => self.carry(from, to, replace, true, script),
        }
    }

    fn make_folder(&self, written: Written<'_>, script: &str) -> Result<(), Fail> {
        let doing = "make the folder";
        let shown = trimmed(written.path);
        let (path, name) = match self.project.writable_folder(self.fs, shown) {
            Some(path) => {
                let name = self
                    .project
                    .known_as(self.fs, &path)
                    .unwrap_or_else(|| shown.to_string());
                (path, name)
            }
            None => self.changed_at(doing, written, script)?,
        };
        if self.fs.is_dir(&path) {
            // The line is kept all the same, so that the record of a second run holds what
            // the record of the first holds.
            let earlier = !self.seen.borrow().folders_made.contains(&name);
            self.keep_change("make_folder", format!("{name}/"), None, None, None, earlier);
            return Ok(());
        }
        if self.fs.is_file(&path) {
            return Err(Self::refused(
                doing,
                written,
                "a file of that name is there",
                "a file, where a folder was asked for",
                "give the folder another name, or remove the file first",
                script,
            ));
        }
        // Each folder above that is missing, from the project folder down.
        let mut missing = Vec::new();
        let mut probe = path.clone();
        while !self.fs.is_dir(&probe) && probe.starts_with(&self.project.root) {
            missing.push(probe.clone());
            if !probe.pop() {
                break;
            }
        }
        // A file among the folders above: nothing is made inside a file, and the words are
        // the engine's own, since a system's differ from one system to the next.
        if let Some(file) = missing.iter().rev().find(|above| self.fs.is_file(above)) {
            let file = self
                .project
                .known_as(self.fs, file)
                .unwrap_or_else(|| shown.to_string());
            return Err(Self::refused(
                doing,
                written,
                &format!("`{file}` is a file"),
                "a folder inside a file",
                "a folder is made inside folders. Give a path whose every part but the last is a folder",
                script,
            ));
        }
        for folder in missing.iter().rev() {
            self.fs.ensure_dir(folder).map_err(|e| {
                Self::refused(
                    doing,
                    written,
                    &e.to_string(),
                    "the folder could not be made",
                    "a folder is made inside folders, not inside a file",
                    script,
                )
            })?;
        }
        {
            let mut seen = self.seen.borrow_mut();
            let mut made = name.as_str();
            for _ in &missing {
                if made.is_empty() {
                    break;
                }
                seen.folders_made.insert(made.to_string());
                made = made.rsplit_once('/').map_or("", |(above, _)| above);
            }
        }
        self.keep_change("make_folder", format!("{name}/"), None, None, None, false);
        Ok(())
    }

    fn remove(&self, written: Written<'_>, recursive: bool, script: &str) -> Result<(), Fail> {
        let doing = "remove";
        let shown = trimmed(written.path);
        let (path, name) = self.changed_at(doing, written, script)?;
        self.no_link(doing, written, &path, script)?;
        if self.fs.is_file(&path) {
            self.keep_input(doing, &name, shown, written.span, script)?;
            let before = self.hash_of(&path);
            self.fs.remove_file(&path).map_err(|e| {
                Self::refused(
                    doing,
                    written,
                    &e.to_string(),
                    "the file could not be removed",
                    "see that no other program holds the file open",
                    script,
                )
            })?;
            let earlier = !self.own_file(&name);
            self.gone(&name);
            self.keep_change("remove", name, None, before, None, earlier);
            return Ok(());
        }
        if !self.fs.is_dir(&path) {
            return Err(fail(
                Diagnostic::error(
                    "Z0715",
                    format!("no file or folder `{shown}` in the project"),
                )
                .in_file(script)
                .primary(written.span, "nothing is there to remove")
                .help("write its path from the project folder, as in `output/old.csv`"),
            ));
        }
        let mut held = Vec::new();
        self.held(&path, "", &mut held)
            .map_err(|why| Self::not_walked(doing, written, why, script))?;
        if !held.is_empty() && !recursive {
            let files = held.iter().filter(|inside| !inside.folder).count();
            let folders = held.len() - files;
            let counted = |n: usize, one: &str, many: &str| {
                format!(
                    "{} {}",
                    zeff_diagnostics::count(n as u64),
                    if n == 1 { one } else { many }
                )
            };
            return Err(Self::refused(
                doing,
                written,
                &format!(
                    "the folder holds {} and {}",
                    counted(files, "file", "files"),
                    counted(folders, "folder", "folders")
                ),
                "a folder that holds something",
                "`recursive: true` removes a folder with everything it holds",
                script,
            ));
        }
        // Every file it holds is one a script may remove, or nothing is removed.
        let mut removed = Vec::new();
        for inside_it in held.iter().filter(|inside| !inside.folder) {
            let child_shown = inside(shown, &inside_it.rest);
            let child = Written {
                path: &child_shown,
                span: written.span,
            };
            let (child_path, child_name) = self.changed_at(doing, child, script)?;
            self.keep_input(doing, &child_name, &child_shown, written.span, script)?;
            removed.push((child_name.clone(), self.hash_of(&child_path)));
        }
        self.fs.remove_dir_all(&path).map_err(|e| {
            Self::refused(
                doing,
                written,
                &e.to_string(),
                "the folder could not be removed",
                "see that no other program holds a file of it open",
                script,
            )
        })?;
        for (child_name, before) in removed {
            let earlier = !self.own_file(&child_name);
            self.gone(&child_name);
            self.keep_change("remove", child_name, None, before, None, earlier);
        }
        // A folder is there again only when this run makes it again, so a folder taken away
        // is not struck from the run's own.
        let earlier = !self.seen.borrow().folders_made.contains(&name);
        self.keep_change("remove", format!("{name}/"), None, None, None, earlier);
        Ok(())
    }

    /// A copy, and a move, which is a copy that takes its source away.
    fn carry(
        &self,
        from: Written<'_>,
        to: Written<'_>,
        replace: bool,
        moving: bool,
        script: &str,
    ) -> Result<(), Fail> {
        let (doing, doing_to, what) = if moving {
            ("move", "move to", "move")
        } else {
            ("copy", "copy to", "copy")
        };
        let from_shown = trimmed(from.path);
        let to_shown = trimmed(to.path);
        // The source: a move changes it, so it lies where scripts write, which no shipped
        // file does; a copy reads it.
        let shipped = from_shown.starts_with("zeff:");
        let (from_path, from_name) = if moving {
            let (path, name) = self.changed_at(doing, from, script)?;
            self.no_link(doing, from, &path, script)?;
            (Some(path), name)
        } else if shipped {
            (None, from_shown.to_string())
        } else {
            let path = self
                .project
                .resolve_script_read(self.fs, from_shown)
                .map_err(|p| fail(p.diagnostic(from_shown, from.span, script)))?;
            let name = self
                .project
                .known_as(self.fs, &path)
                .unwrap_or_else(|| from_shown.to_string());
            (Some(path), name)
        };
        if from_path.as_ref() == Some(&self.project.root) {
            return Err(Self::refused(
                doing,
                from,
                "it names the project folder itself",
                "the whole project",
                "give a folder of the project, as in `data`",
                script,
            ));
        }
        let folder = from_path.as_ref().is_some_and(|path| self.fs.is_dir(path));
        if let Some(path) = &from_path
            && !folder
            && !self.fs.is_file(path)
        {
            return Err(fail(
                Diagnostic::error(
                    "Z0715",
                    format!("no file or folder `{from_shown}` in the project"),
                )
                .in_file(script)
                .primary(from.span, format!("nothing is there to {doing}"))
                .help("write its path from the project folder, as in `output/table.csv`"),
            ));
        }
        // The destination.
        let (to_path, to_name) = self.changed_at(doing_to, to, script)?;
        if to_name == from_name {
            return Err(Self::refused(
                doing_to,
                to,
                "it is the file itself",
                "the same path as the source",
                "give the copy another name",
                script,
            ));
        }
        if folder && to_name.starts_with(&format!("{from_name}/")) {
            return Err(Self::refused(
                doing_to,
                to,
                &format!("it lies inside `{from_shown}/`, the folder itself"),
                "inside the folder that is the source",
                "give a folder that is not inside the source",
                script,
            ));
        }
        let last = from_shown.rsplit(['/', ':']).next().unwrap_or(from_shown);
        if self.fs.is_dir(&to_path) {
            return Err(Self::refused(
                doing_to,
                to,
                "a folder of that name is there",
                "a folder",
                &format!(
                    "give the new path in full, as in `{to_shown}/{last}`. A folder is never replaced: remove it first"
                ),
                script,
            ));
        }
        let mut before = None;
        if self.fs.is_file(&to_path) {
            if folder {
                return Err(Self::refused(
                    doing_to,
                    to,
                    "a file of that name is there",
                    "a file, where the folder would go",
                    "give the folder another name, or remove the file first",
                    script,
                ));
            }
            if !replace {
                return Err(Self::refused(
                    doing_to,
                    to,
                    "a file is there",
                    "this file would be replaced",
                    "`replace: true` replaces it, or give another name",
                    script,
                ));
            }
            self.keep_input(doing_to, &to_name, to_shown, to.span, script)?;
            before = self.hash_of(&to_path);
        }
        // The folder above the new path is there, or is `output/`, which is made as needed.
        if let Some(above) = to_path.parent()
            && !self.fs.is_dir(above)
        {
            if above == self.project.root.join("output") {
                self.fs.ensure_dir(above).map_err(|e| {
                    Self::refused(
                        doing_to,
                        to,
                        &e.to_string(),
                        "the folder could not be made",
                        "see that the project folder can be written to",
                        script,
                    )
                })?;
                self.seen
                    .borrow_mut()
                    .folders_made
                    .insert("output".to_string());
            } else {
                let above_shown = to_shown.rsplit_once('/').map_or("", |(folder, _)| folder);
                if self.fs.is_file(above) {
                    return Err(Self::refused(
                        doing_to,
                        to,
                        &format!("`{above_shown}` is a file, not a folder"),
                        "a path inside a file",
                        "give a path whose every part but the last is a folder",
                        script,
                    ));
                }
                return Err(Self::refused(
                    doing_to,
                    to,
                    &format!("the folder `{above_shown}/` does not exist"),
                    "the folder above it is not there",
                    "`output/` is made as needed. Any other folder is made first",
                    script,
                ));
            }
        }
        if !folder {
            if moving {
                self.keep_input(doing, &from_name, from_shown, from.span, script)?;
            }
            let bytes = self.read(from_shown, from.span, script)?;
            // A file of an earlier run's, or of a hand's, is replaced: a run from nothing
            // finds none.
            let earlier = before.is_some() && !self.own_file(&to_name);
            self.write(to_shown, &bytes, to.span, script)?;
            if let (true, Some(path)) = (moving, &from_path) {
                self.fs.remove_file(path).map_err(|e| {
                    Self::refused(
                        doing,
                        from,
                        &format!("it was copied to `{to_shown}` and could not be taken away ({e})"),
                        "the file is still here",
                        "see that no other program holds the file open, and remove it by hand",
                        script,
                    )
                })?;
                self.gone(&from_name);
            }
            let after = Some(zeff_hash::hash_hex(&bytes));
            self.keep_change(what, from_name, Some(to_name), before, after, earlier);
            return Ok(());
        }
        // A folder: every file it holds is checked before anything is made.
        let from_path = from_path.unwrap_or_default();
        let mut held = Vec::new();
        self.held(&from_path, "", &mut held)
            .map_err(|why| Self::not_walked(doing, from, why, script))?;
        for inside_it in held.iter().filter(|inside| !inside.folder) {
            let child_from = inside(from_shown, &inside_it.rest);
            if moving {
                let child = Written {
                    path: &child_from,
                    span: from.span,
                };
                let (_, child_name) = self.changed_at(doing, child, script)?;
                self.keep_input(doing, &child_name, &child_from, from.span, script)?;
            } else {
                self.project
                    .resolve_script_read(self.fs, &child_from)
                    .map_err(|p| fail(p.diagnostic(&child_from, from.span, script)))?;
            }
            let child_to = inside(to_shown, &inside_it.rest);
            let child = Written {
                path: &child_to,
                span: to.span,
            };
            self.changed_at(doing_to, child, script)?;
        }
        let could_not = |e: std::io::Error| {
            Self::refused(
                doing_to,
                to,
                &e.to_string(),
                "the folder could not be made",
                "see that the folder above it is there",
                script,
            )
        };
        self.fs.ensure_dir(&to_path).map_err(could_not)?;
        self.seen.borrow_mut().folders_made.insert(to_name.clone());
        self.keep_change(
            what,
            as_folder(&from_name),
            Some(as_folder(&to_name)),
            None,
            None,
            false,
        );
        let mut moved = Vec::new();
        for inside_it in &held {
            let child_to = inside(to_shown, &inside_it.rest);
            if inside_it.folder {
                self.fs
                    .ensure_dir(&to_path.join(&inside_it.rest))
                    .map_err(could_not)?;
                self.seen
                    .borrow_mut()
                    .folders_made
                    .insert(inside(&to_name, &inside_it.rest));
                continue;
            }
            let child_from = inside(from_shown, &inside_it.rest);
            let bytes = self.read(&child_from, from.span, script)?;
            self.write(&child_to, &bytes, to.span, script)?;
            let child_name = inside(&from_name, &inside_it.rest);
            self.keep_change(
                what,
                child_name.clone(),
                Some(inside(&to_name, &inside_it.rest)),
                None,
                Some(zeff_hash::hash_hex(&bytes)),
                false,
            );
            moved.push(child_name);
        }
        if moving {
            self.fs.remove_dir_all(&from_path).map_err(|e| {
                Self::refused(
                    doing,
                    from,
                    &format!("it was copied to `{to_shown}` and could not be taken away ({e})"),
                    "the folder is still here",
                    "see that no other program holds a file of it open, and remove it by hand",
                    script,
                )
            })?;
            for child_name in moved {
                self.gone(&child_name);
            }
        }
        Ok(())
    }
}
