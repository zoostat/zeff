//! What `zeff check` says of the project's folder beside its scripts (Engine and Project
//! Specification, section 2; open decision #231, L17 and L18): a project inside this one
//! (W0706), whose files this project cannot read, and a conflicted copy that a sync service
//! left in `scripts/`, `functions/` or `data/` (W0705).

use crate::fs::FileSystem;
use crate::project::{MANIFEST, projects_below};
use std::path::Path;
use zeff_diagnostics::Diagnostic;

/// The folders of a project where a conflicted copy is looked for: the ones a run reads.
const LOOKED_INTO: [&str; 3] = ["scripts", "functions", "data"];

/// The warnings of the project's folder, in order: the projects inside it, sorted, then the
/// conflicted copies, folder by folder in the order of `LOOKED_INTO`.
pub fn folder_warnings(fs: &dyn FileSystem, root: &Path) -> Vec<Diagnostic> {
    let from_root = |path: &Path| {
        path.strip_prefix(root)
            .unwrap_or(path)
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/")
    };
    let mut warnings = Vec::new();
    let inner = projects_below(fs, root);
    for folder in &inner {
        let folder = from_root(folder);
        warnings.push(
            Diagnostic::warning(
                "W0706",
                format!("`{folder}/` holds a project of its own, whose files this project cannot read"),
            )
            .help(format!(
                "a project inside another is not part of it. Move `{folder}/` out of this project, or delete its {MANIFEST} if its files belong to this one"
            )),
        );
    }
    for top in LOOKED_INTO {
        let mut stack = vec![root.join(top)];
        while let Some(folder) = stack.pop() {
            let Ok(mut names) = fs.list(&folder) else {
                continue;
            };
            names.sort();
            for name in names.into_iter().rev() {
                let path = folder.join(&name);
                if name.starts_with('.') {
                    continue;
                }
                if fs.is_dir(&path) {
                    if !inner.contains(&path) {
                        stack.push(path);
                    }
                    continue;
                }
                let Some(original) = conflicted(&name) else {
                    continue;
                };
                let copy = from_root(&path);
                let beside = folder.join(&original);
                let message = if fs.is_file(&beside) {
                    format!(
                        "`{copy}` is a conflicted copy that a sync service left beside `{}`",
                        from_root(&beside)
                    )
                } else {
                    format!("`{copy}` is a conflicted copy that a sync service left")
                };
                warnings.push(
                    Diagnostic::warning("W0705", message).help(format!(
                        "a sync makes one when a file changes on two machines at once. Compare it with `{}`, keep what you need there, and delete the copy",
                        from_root(&beside)
                    )),
                );
            }
        }
    }
    warnings
}

/// The name of the file a conflicted copy was made of, when `name` is one: the copies of
/// Dropbox, Nextcloud, ownCloud and Box, which put a note holding "conflict" in brackets
/// before the extension (`wages (conflicted copy 2026-12-15).csv`), and those of Syncthing,
/// which put `.sync-conflict-` and a date (`wages.sync-conflict-20261215-140203-ABCDEFG.csv`).
/// The copies that iCloud and OneDrive make carry only a number or a machine's name, which
/// cannot be told from a name chosen on purpose, and are not recognised.
pub fn conflicted(name: &str) -> Option<String> {
    let lower = name.to_lowercase();
    if let Some(at) = lower.find(".sync-conflict-") {
        let rest = &name[at + ".sync-conflict-".len()..];
        let extension = rest.find('.').map_or("", |dot| &rest[dot..]);
        return Some(format!("{}{extension}", &name[..at]));
    }
    let open = lower.rfind(" (")?;
    let close = open + lower[open..].find(')')?;
    if !lower[open..close].contains("conflict") {
        return None;
    }
    let extension = &name[close + 1..];
    (extension.is_empty() || extension.starts_with('.'))
        .then(|| format!("{}{extension}", &name[..open]))
}

#[cfg(test)]
mod tests {
    use super::conflicted;

    #[test]
    fn the_copies_of_each_sync_service_are_known_and_named_after_their_file() {
        let cases = [
            ("wages (conflicted copy 2026-12-15).csv", Some("wages.csv")),
            (
                "main (Sabya's conflicted copy 2026-12-15).zeff",
                Some("main.zeff"),
            ),
            (
                "main (conflicted copy 2026-12-15 140203).zeff",
                Some("main.zeff"),
            ),
            ("Survey Data (Conflict).xlsx", Some("Survey Data.xlsx")),
            (
                "wages.sync-conflict-20261215-140203-ABCDEFG.csv",
                Some("wages.csv"),
            ),
            ("notes.sync-conflict-20261215-140203-ABCDEFG", Some("notes")),
            ("README (conflicted copy)", Some("README")),
            // Names chosen on purpose.
            ("wages (2019).csv", None),
            ("wages 2.csv", None),
            ("conflict_data.csv", None),
            ("armed conflict.csv", None),
            ("wages (conflict) final.csv", None),
            ("wages-DESKTOP-4FQ2.csv", None),
        ];
        for (name, original) in cases {
            assert_eq!(conflicted(name).as_deref(), original, "{name}");
        }
    }
}
