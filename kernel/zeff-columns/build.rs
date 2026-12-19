//! The mark of this build's readers (Engine and Project Specification, section 2.1, the
//! WebAssembly row; release 0.11.0, step 19b).
//!
//! The engine built for the browser takes its heavy readers from a second file of the same
//! build, and refuses a file of another build. Both files are compiled from this crate, so
//! both are given one mark here: a digest of everything that decides what a reader gives. That
//! is the lock file, which pins every outside crate, the compiler's version, and the sources
//! of this crate, of the workspace's crates it is built on and of the readers' file itself.
//! Two builds whose marks agree read a file to the same table.
//!
//! The digest is FNV-1a of 128 bits, written here so that the script needs no crate. A line
//! ending of two bytes is hashed as one, so that a checkout on Windows gives the mark of a
//! checkout elsewhere.

use std::path::{Path, PathBuf};

/// The crates whose sources decide what the readers give, by their folders from the
/// workspace's root. A test of this crate holds the list to the lock file
/// (`tests/readers_file.rs`).
const CRATES: [&str; 8] = [
    "crates/zeff-readers",
    "kernel/zeff-columns",
    "kernel/zeff-dates",
    "kernel/zeff-kernels",
    "kernel/zeff-numeric",
    "kernel/zeff-web-time",
    "kernel/zeff-zip",
    "kernel/zeff-zstd",
];

/// The files of the workspace's root that decide it.
const FILES: [&str; 2] = ["Cargo.lock", "rust-toolchain.toml"];

struct Digest(u128);

impl Digest {
    fn new() -> Digest {
        Digest(0x6c62_272e_07bb_0142_62b8_2175_6295_c58d)
    }

    fn take(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            if byte == b'\r' {
                continue;
            }
            self.0 ^= u128::from(byte);
            self.0 = self
                .0
                .wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b);
        }
        // The end of a piece, so that two pieces never read as one.
        self.take_end();
    }

    fn take_end(&mut self) {
        self.0 ^= 0xff;
        self.0 = self
            .0
            .wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b);
    }
}

/// Every file below `folder`, by its path from `root` with `/` between its parts.
fn files_below(root: &Path, folder: &Path, found: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            files_below(root, &path, found);
        } else if let Ok(inside) = path.strip_prefix(root) {
            let name: Vec<String> = inside
                .components()
                .map(|part| part.as_os_str().to_string_lossy().into_owned())
                .collect();
            found.push((name.join("/"), path));
        }
    }
}

fn main() {
    let here = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let root = here
        .parent()
        .and_then(Path::parent)
        .expect("the crate lies two folders below the workspace's root")
        .to_path_buf();
    let mut found: Vec<(String, PathBuf)> = Vec::new();
    for name in FILES {
        found.push((name.to_string(), root.join(name)));
        println!("cargo:rerun-if-changed={}", root.join(name).display());
    }
    for folder in CRATES {
        let folder = root.join(folder);
        for name in ["Cargo.toml", "build.rs"] {
            let path = folder.join(name);
            // Only a file that is there is watched. Cargo takes a watched file that is
            // missing for one that has changed, runs this script on every build and
            // compiles this crate and all above it again (found on 19 December 2026, when
            // each target of the nightly fuzzing built twice before it ran). Most of these
            // crates have no build script.
            if path.is_file() {
                let inside = path.strip_prefix(&root).expect("below the root");
                found.push((inside.to_string_lossy().replace('\\', "/"), path.clone()));
                println!("cargo:rerun-if-changed={}", path.display());
            }
        }
        files_below(&root, &folder.join("src"), &mut found);
        println!("cargo:rerun-if-changed={}", folder.join("src").display());
    }
    found.sort();
    let mut digest = Digest::new();
    for (name, path) in &found {
        let bytes = std::fs::read(path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
        digest.take(name.as_bytes());
        digest.take(&bytes);
    }
    println!("cargo:rustc-env=ZEFF_READERS_MARK={:032x}", digest.0);
    println!("cargo:rustc-env=ZEFF_READERS_SOURCES={}", found.len());
    println!("cargo:rustc-env=ZEFF_READERS_CRATES={}", CRATES.join(","));
}
