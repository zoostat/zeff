//! The mark of a build's readers is worked out from the right sources (release 0.11.0, step
//! 19b).
//!
//! The build script of this crate hashes the lock file, the compiler's version and the
//! sources of the workspace's crates the readers' file is built from, and it names those
//! crates by hand, since a build script reads no lock file. Here the list is held to the lock
//! file: a crate the readers come to be built on, and that the list lacks, fails this test
//! and not the first user whose browser keeps an old readers' file.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use zeff_columns::readers::{MARK, MARK_CRATES, MARK_SOURCES};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A package of the lock file: whether it comes from outside, and what it is built on.
#[derive(Default)]
struct Package {
    outside: bool,
    built_on: Vec<String>,
}

/// The packages of the lock file by name. A workspace's own crates have one version each.
fn locked() -> BTreeMap<String, Package> {
    let text = std::fs::read_to_string(root().join("Cargo.lock")).expect("the lock file");
    let mut packages: BTreeMap<String, Package> = BTreeMap::new();
    let mut name = String::new();
    let mut listing = false;
    for line in text.lines() {
        let line = line.trim();
        if line == "[[package]]" {
            name.clear();
            listing = false;
        } else if let Some(given) = line.strip_prefix("name = ") {
            name = given.trim_matches('"').to_owned();
            packages.entry(name.clone()).or_default();
        } else if line.starts_with("source = ") {
            packages.entry(name.clone()).or_default().outside = true;
        } else if line == "dependencies = [" {
            listing = true;
        } else if line == "]" {
            listing = false;
        } else if listing {
            // `"name"`, or `"name version"` where the lock file holds several versions.
            let on = line.trim_matches(['"', ',']);
            let on = on.split(' ').next().unwrap_or_default().to_owned();
            packages.entry(name.clone()).or_default().built_on.push(on);
        }
    }
    packages
}

fn manifest_of(folder: &str) -> String {
    let manifest = root().join(folder).join("Cargo.toml");
    std::fs::read_to_string(&manifest)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", manifest.display()))
}

/// The name a crate's own `Cargo.toml` gives it.
fn name_of(folder: &str) -> String {
    manifest_of(folder)
        .lines()
        .find_map(|line| line.trim().strip_prefix("name = "))
        .map(|name| name.trim_matches('"').to_owned())
        .unwrap_or_else(|| panic!("the crate in {folder} has no name"))
}

/// The folders of the workspace's crates, by the names of the crates.
fn members() -> BTreeMap<String, String> {
    let text = manifest_of("");
    let mut folders = BTreeMap::new();
    let mut listing = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with("members = [") {
            listing = true;
        } else if listing && line == "]" {
            break;
        } else if listing && line.starts_with('"') {
            let folder = line.trim_matches(['"', ',']);
            folders.insert(name_of(folder), folder.to_owned());
        }
    }
    folders
}

/// What a crate of the workspace is built on, by its own `Cargo.toml`: the crates it names
/// outside the section of those only its tests use. The lock file does not tell these apart.
fn built_on(folder: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut counts = false;
    for line in manifest_of(folder).lines() {
        let line = line.trim();
        if let Some(section) = line.strip_prefix('[') {
            let section = section.trim_end_matches(']');
            counts = section != "dev-dependencies"
                && !section.ends_with(".dev-dependencies")
                && (section.ends_with("dependencies") || section.contains("dependencies."));
        } else if counts && !line.is_empty() && !line.starts_with('#') {
            let renamed = line
                .split("package = \"")
                .nth(1)
                .and_then(|rest| rest.split('"').next());
            let key = line.split(['=', '.']).next().unwrap_or_default().trim();
            names.insert(renamed.unwrap_or(key).to_owned());
        }
    }
    names
}

#[test]
fn the_mark_is_of_every_crate_of_the_workspace_the_readers_are_built_on() {
    let packages = locked();
    let members = members();
    assert!(
        members.len() > 20,
        "{} crates in the workspace",
        members.len()
    );
    // Every crate of the workspace that the readers' file is built on, itself among them. An
    // outside crate may be built on one of the workspace's, as Parquet's is on `zstd`, so the
    // way goes through the outside crates too.
    let mut of_workspace: BTreeSet<String> = BTreeSet::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut waiting = vec!["zeff-readers".to_owned()];
    while let Some(name) = waiting.pop() {
        if !seen.insert(name.clone()) {
            continue;
        }
        let package = packages
            .get(&name)
            .unwrap_or_else(|| panic!("the lock file has no `{name}`"));
        match members.get(&name) {
            Some(folder) => {
                assert!(!package.outside, "`{name}` is a crate of the workspace");
                let named = built_on(folder);
                waiting.extend(
                    package
                        .built_on
                        .iter()
                        .filter(|on| named.contains(*on))
                        .cloned(),
                );
                of_workspace.insert(name);
            }
            None => waiting.extend(package.built_on.iter().cloned()),
        }
    }
    assert!(seen.contains("parquet") && seen.contains("ruzstd"));
    let marked: BTreeSet<String> = MARK_CRATES.split(',').map(name_of).collect();
    assert_eq!(
        marked, of_workspace,
        "the build script of zeff-columns lists other crates than the lock file says the readers are built on"
    );
    assert_eq!(marked.len(), MARK_CRATES.split(',').count());
}

#[test]
fn the_mark_is_thirty_two_digits_from_many_sources() {
    assert_eq!(MARK.len(), 32);
    assert!(
        MARK.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    );
    // The lock file, the compiler's version, and for each crate its manifest and its sources.
    let sources: usize = MARK_SOURCES.parse().expect("a count");
    assert!(
        sources >= 2 + 2 * MARK_CRATES.split(',').count(),
        "{sources} sources"
    );
}

/// Every file the build script asks cargo to watch is there. Cargo takes a watched file
/// that is missing for one that has changed: it then runs the script on every build and
/// compiles this crate and every crate above it again, whatever was built before (found on
/// 19 December 2026). What the script printed is kept by cargo beside its output folder.
#[test]
fn the_build_script_watches_only_files_that_are_there() {
    let printed = Path::new(env!("OUT_DIR"))
        .parent()
        .expect("the folder of the build script's run")
        .join("output");
    let printed = std::fs::read_to_string(&printed)
        .unwrap_or_else(|e| panic!("what the build script printed, {}: {e}", printed.display()));
    let watched: Vec<&str> = printed
        .lines()
        .filter_map(|line| line.strip_prefix("cargo:rerun-if-changed="))
        .collect();
    // The two files of the root, and for each crate its manifest and its sources.
    assert!(
        watched.len() >= 2 + 2 * MARK_CRATES.split(',').count(),
        "{watched:?}"
    );
    for path in watched {
        assert!(
            Path::new(path).exists(),
            "`{path}` is watched and is not there"
        );
    }
}
