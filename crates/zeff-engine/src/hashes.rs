//! The hashes of the files a project's runs have read, kept between runs (Engine and Project
//! Specification, section 8.7, "Hashing"): a file whose size and times are unchanged since it
//! was last hashed keeps its hash, so that a run need not read a large file through only to
//! learn that it is the file it was.
//!
//! Three things are compared (open decision #231, L8): the size, the modification time, and
//! the change time where the file system keeps one. A program can put a file's modification
//! time back after an edit, by accident or on purpose. The change time is the file system's
//! own and moves at every write, so an edit that keeps the size and the modification time is
//! still seen. A file system that keeps no modification time has nothing to go by, and its
//! files are hashed every time.
//!
//! The hashes are in `.zeff/cache/hashes.json`, a working file: it can be removed at any
//! time, and nothing rests on it but time.

use crate::fs::{FileInfo, FileSystem};
use crate::schemas::{Fields, Json};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::Path;
use zeff_diagnostics::json_string;

/// The file of the hashes, under the project.
pub const HASHES_FILE: &str = ".zeff/cache/hashes.json";

/// A file as it was when it was hashed.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Kept {
    size: u64,
    modified: i64,
    changed: Option<i64>,
    hash: String,
}

/// The hashes kept, by each file's name: its path from the project folder, or its whole path
/// for a file of a data root outside the project.
#[derive(Debug, Default)]
pub struct Hashes {
    files: RefCell<BTreeMap<String, Kept>>,
    dirty: Cell<bool>,
    /// In a run that hashes everything again (`zeff run --fresh`): the files it has hashed
    /// so far, which alone keep their hash.
    again: Option<RefCell<BTreeSet<String>>>,
}

/// Create a folder of the project's working files, and those above it under the project.
pub(crate) fn ensure_folder(fs: &dyn FileSystem, root: &Path, folder: &str) -> io::Result<()> {
    let mut path = root.to_path_buf();
    for part in folder.split('/') {
        path.push(part);
        if !fs.is_dir(&path) {
            fs.create_dir(&path)?;
        }
    }
    Ok(())
}

impl Hashes {
    /// The hashes of the project at `root`. A file that is missing or cannot be read as the
    /// hashes' file is no hashes, and is written anew at the next save.
    pub fn load(fs: &dyn FileSystem, root: &Path) -> Hashes {
        let files = fs
            .read_to_string(&root.join(HASHES_FILE))
            .ok()
            .and_then(|text| parse(&text))
            .unwrap_or_default();
        Hashes {
            files: RefCell::new(files),
            dirty: Cell::new(false),
            again: None,
        }
    }

    /// The hashes of the project at `root` for a run that hashes everything again (section
    /// 8.7, "Hashing": "`zeff run --fresh` and `zeff verify` hash everything again"): a hash
    /// earlier runs kept is not given, and stands until the file is hashed, so that the
    /// hashes of the files this run does not read are there for the next.
    pub fn afresh(fs: &dyn FileSystem, root: &Path) -> Hashes {
        Hashes {
            again: Some(RefCell::default()),
            ..Hashes::load(fs, root)
        }
    }

    /// The hash of the file `name`, where it is as it was when it was hashed.
    pub fn kept(&self, name: &str, info: &FileInfo) -> Option<String> {
        if let Some(again) = &self.again
            && !again.borrow().contains(name)
        {
            return None;
        }
        let files = self.files.borrow();
        let kept = files.get(name)?;
        (info.size == kept.size
            && info.modified == Some(kept.modified)
            && info.changed == kept.changed)
            .then(|| kept.hash.clone())
    }

    /// Keep the hash of the file `name`, which was `info` when its bytes were read.
    pub fn keep(&self, name: &str, info: &FileInfo, hash: &str) {
        let Some(modified) = info.modified else {
            return;
        };
        let kept = Kept {
            size: info.size,
            modified,
            changed: info.changed,
            hash: hash.to_string(),
        };
        if let Some(again) = &self.again {
            again.borrow_mut().insert(name.to_string());
        }
        let mut files = self.files.borrow_mut();
        if files.get(name) != Some(&kept) {
            files.insert(name.to_string(), kept);
            self.dirty.set(true);
        }
    }

    /// Write the hashes where any was added or changed; nothing otherwise.
    pub fn save(&self, fs: &dyn FileSystem, root: &Path) -> io::Result<()> {
        if !self.dirty.get() {
            return Ok(());
        }
        ensure_folder(fs, root, ".zeff/cache")?;
        fs.replace(
            &root.join(HASHES_FILE),
            write(&self.files.borrow()).as_bytes(),
        )?;
        self.dirty.set(false);
        Ok(())
    }
}

fn write(files: &BTreeMap<String, Kept>) -> String {
    let mut out = String::from("{\n  \"version\": 1,\n  \"files\": [");
    for (i, (name, kept)) in files.iter().enumerate() {
        out.push_str(if i == 0 { "\n" } else { ",\n" });
        out.push_str(&format!(
            "    {{\"name\": {}, \"size\": {}, \"modified\": {}, \"changed\": {}, \"hash\": {}}}",
            json_string(name),
            kept.size,
            kept.modified,
            kept.changed
                .map_or_else(|| "null".to_string(), |t| t.to_string()),
            json_string(&kept.hash)
        ));
    }
    out.push_str(if files.is_empty() {
        "]\n}\n"
    } else {
        "\n  ]\n}\n"
    });
    out
}

/// A whole number a JSON file holds, where it is one.
pub(crate) fn whole(value: &Json) -> Option<i64> {
    let number = value.number()?;
    (number.fract() == 0.0 && number.abs() < 9.0e15).then_some(number as i64)
}

fn parse(text: &str) -> Option<BTreeMap<String, Kept>> {
    let value = Json::parse(text)?;
    let object = value.object()?;
    if whole(object.field("version")?)? != 1 {
        return None;
    }
    let mut files = BTreeMap::new();
    for item in object.field("files")?.array()? {
        let fields = item.object()?;
        files.insert(
            fields.field("name")?.string()?.to_string(),
            Kept {
                size: u64::try_from(whole(fields.field("size")?)?).ok()?,
                modified: whole(fields.field("modified")?)?,
                changed: match fields.field("changed")? {
                    Json::Null => None,
                    other => Some(whole(other)?),
                },
                hash: fields.field("hash")?.string()?.to_string(),
            },
        );
    }
    Some(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(size: u64, modified: Option<i64>, changed: Option<i64>) -> FileInfo {
        FileInfo {
            size,
            modified,
            changed,
        }
    }

    #[test]
    fn a_hash_is_kept_while_size_and_both_times_stand() {
        let hashes = Hashes::default();
        let was = info(10, Some(100), Some(7));
        hashes.keep("data/a.csv", &was, "aa");
        assert_eq!(hashes.kept("data/a.csv", &was), Some("aa".to_string()));
        // Another size, another modification time, and the change time alone: each is a file
        // to hash again.
        for now in [
            info(11, Some(100), Some(7)),
            info(10, Some(101), Some(7)),
            info(10, Some(100), Some(8)),
            info(10, Some(100), None),
            info(10, None, Some(7)),
        ] {
            assert_eq!(hashes.kept("data/a.csv", &now), None, "{now:?}");
        }
        assert_eq!(hashes.kept("data/b.csv", &was), None);
    }

    #[test]
    fn a_run_that_hashes_everything_again_takes_only_the_hashes_it_kept_itself() {
        let fs = crate::fs::MemoryFileSystem::new();
        fs.add_dir("/p");
        let root = Path::new("/p");
        let was = info(10, Some(100), Some(7));
        let earlier = Hashes::load(&fs, root);
        earlier.keep("data/a.csv", &was, "aa");
        earlier.keep("data/b.csv", &was, "bb");
        earlier.save(&fs, root).unwrap();
        // What the earlier run kept is not given, though the file is as it was.
        let again = Hashes::afresh(&fs, root);
        assert_eq!(again.kept("data/a.csv", &was), None);
        // Once the run has hashed the file, its hash is kept as in any run.
        again.keep("data/a.csv", &was, "cc");
        assert_eq!(again.kept("data/a.csv", &was), Some("cc".to_string()));
        assert_eq!(again.kept("data/b.csv", &was), None);
        // The hash of the file it did not read stands for the runs after it.
        again.save(&fs, root).unwrap();
        let later = Hashes::load(&fs, root);
        assert_eq!(later.kept("data/a.csv", &was), Some("cc".to_string()));
        assert_eq!(later.kept("data/b.csv", &was), Some("bb".to_string()));
        // A hash the run found as it was kept is taken from there on too.
        let once_more = Hashes::afresh(&fs, root);
        once_more.keep("data/b.csv", &was, "bb");
        assert_eq!(once_more.kept("data/b.csv", &was), Some("bb".to_string()));
    }

    #[test]
    fn a_file_system_without_times_keeps_no_hash() {
        let hashes = Hashes::default();
        let timeless = info(10, None, None);
        hashes.keep("a", &timeless, "aa");
        assert_eq!(hashes.kept("a", &timeless), None);
        assert!(!hashes.dirty.get());
        // One that keeps a modification time and no change time is compared by what it keeps.
        let dated = info(10, Some(5), None);
        hashes.keep("a", &dated, "aa");
        assert_eq!(hashes.kept("a", &dated), Some("aa".to_string()));
    }

    #[test]
    fn the_file_reads_back_as_it_was_written() {
        let mut files = BTreeMap::new();
        for (name, changed) in [
            ("data/a \"b\".csv", Some(1_766_000_000_123_456)),
            ("z", None),
        ] {
            files.insert(
                name.to_string(),
                Kept {
                    size: 4_294_967_297,
                    modified: 1_766_000_000_000_001,
                    changed,
                    hash: "ab12".to_string(),
                },
            );
        }
        let text = write(&files);
        assert_eq!(parse(&text), Some(files));
        assert_eq!(parse(&write(&BTreeMap::new())), Some(BTreeMap::new()));
        for bad in [
            "",
            "{}",
            "[]",
            "{\"version\": 2, \"files\": []}",
            "{\"version\": 1}",
        ] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }
}
