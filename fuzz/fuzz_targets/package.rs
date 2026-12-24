//! Any bytes go to the unpacking of a replication package, as `zeff verify` unpacks one
//! (Engine and Project Specification, section 2.1; release 0.11.0, steps 34 and 66). A
//! package comes from another person, so its archive is the least trusted file the engine
//! opens. Four things are held, whatever the archive says:
//!
//! - nothing stops;
//! - no file is written outside the two folders the package is unpacked into, whatever an
//!   entry is named: the file system is looked through after the unpacking, and every other
//!   file of it is as it was;
//! - no file is unpacked past the limit, which is small here so that the bytes can reach it:
//!   an entry that says it unpacks to more is refused, and one that says less than it holds
//!   is cut at what it says;
//! - a package refused for a name or a size has had none of its files written.
//!
//! The first byte says how the bytes are given: as the archive, or as its files, each a name
//! on a line and then the content, which are packed here (`shared/reading.rs`). Bytes changed
//! at random seldom make an archive whose directory can be read, and packed here they try the
//! names.
#![no_main]

#[path = "shared/reading.rs"]
mod reading;

use libfuzzer_sys::fuzz_target;
use std::path::Path;
use zeff_engine::fs::{FileSystem, MemoryFileSystem};
use zeff_engine::verify::unpack_archive;

/// The most a file of a package may unpack to here: 16 KiB.
const LIMIT: u64 = 1 << 14;

/// The files beside the package, and what each holds.
const PACKAGE: &str = "/p/package.zip";
const BESIDE: [&str; 3] = ["/p/zeff.toml", "/keep.txt", "/work.txt"];
const KEPT: &[u8] = b"a file the package may not touch";

/// Every file of the file system under `folder`, with its bytes.
fn walk(fs: &MemoryFileSystem, folder: &Path, found: &mut Vec<(String, Vec<u8>)>) {
    let mut names = fs.list(folder).unwrap_or_default();
    names.sort();
    for name in names {
        let path = folder.join(&name);
        if fs.is_dir(&path) {
            walk(fs, &path, found);
        } else {
            found.push((
                path.to_string_lossy().into_owned(),
                fs.read(&path).expect("a file of the file system reads"),
            ));
        }
    }
}

fuzz_target!(|data: &[u8]| {
    let [how, rest @ ..] = data else {
        return;
    };
    let archive: Vec<u8> = if how & 1 == 0 {
        rest.to_vec()
    } else {
        let named: Vec<(String, &[u8])> = reading::pieces(rest)
            .into_iter()
            .map(reading::line)
            .collect();
        let files: Vec<(&str, &[u8])> = named
            .iter()
            .map(|(name, content)| (name.as_str(), *content))
            .collect();
        match zeff_columns::packed::zip_of(&files) {
            Ok(archive) => archive,
            Err(_) => return,
        }
    };
    let fs = MemoryFileSystem::new();
    fs.add_file(PACKAGE, &archive);
    for beside in BESIDE {
        fs.add_file(beside, KEPT);
    }
    fs.add_dir("/work");
    let unpacked = unpack_archive(
        &fs,
        Path::new(PACKAGE),
        "package.zip",
        Path::new("/work/project"),
        Path::new("/work/roots"),
        LIMIT,
    );
    let mut found = Vec::new();
    walk(&fs, Path::new("/"), &mut found);
    let mut beside = 0;
    let mut written = 0;
    for (path, bytes) in &found {
        if path == PACKAGE {
            assert!(*bytes == archive, "the package was changed");
            beside += 1;
        } else if BESIDE.contains(&path.as_str()) {
            assert!(bytes == KEPT, "`{path}` was changed");
            beside += 1;
        } else {
            assert!(
                path.starts_with("/work/project/") || path.starts_with("/work/roots/"),
                "`{path}` was written outside the folders of the package"
            );
            // What another system reads as a folder or a drive.
            assert!(
                !path.contains(['\\', ':']),
                "`{path}` is no name of a file of a package"
            );
            assert!(
                bytes.len() as u64 <= LIMIT,
                "`{path}` was unpacked to {} bytes, past the limit of {LIMIT}",
                bytes.len()
            );
            written += 1;
        }
    }
    assert!(
        beside == 1 + BESIDE.len(),
        "a file beside the package is gone"
    );
    if let Err(said) = &unpacked
        && said.ends_with("Nothing was run")
    {
        assert!(
            written == 0,
            "refused, and {written} files were written: {said}"
        );
    }
});
