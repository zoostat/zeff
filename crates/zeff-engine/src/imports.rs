//! The import cache (Engine and Project Specification, section 8.7): the frame an `import`
//! gave, kept as an Arrow file under `.zeff/cache/imports/`, so that the next import of the
//! same file with the same options reads the copy and parses nothing.
//!
//! A copy has a place for each path and set of options, named by a hash of the two. Beside it
//! lies a small file that says what the copy is of: the engine that wrote it, the hash of the
//! file it was read from, and what the import said. A copy is read only where all of that is
//! as the import at hand has it, so a changed file, a changed option or another engine parses
//! again and puts its copy in the same place, and the folder holds one copy for each import
//! a project's scripts write, however often its files change.
//!
//! The cache is never needed for a right answer. Whatever fails here, a file that cannot be
//! written, a copy that is damaged, is passed over in silence and the file is parsed.

use crate::fs::{Copies, FileSystem};
use crate::hashes::{ensure_folder, whole};
use crate::schemas::{Fields, Json};
use std::path::{Path, PathBuf};
use zeff_columns::Table;
use zeff_diagnostics::json_string;

/// The folder of the copies, under the project.
pub const IMPORTS_FOLDER: &str = ".zeff/cache/imports";

/// The version of the small file beside a copy. Version 2 says that the copy holds nothing
/// under its missing values (release 0.11.0, step 30d): a copy of version 1 may hold what a
/// Parquet file's reader left there, and with it another hash than the frame has now, so it
/// is passed over and written again.
const VERSION: i64 = 2;

/// What the small file beside a copy says.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    engine: String,
    path: String,
    options: String,
    /// The hash of the file the copy was read from, as it lay in the project.
    source: String,
    /// What the import said, in the form the function gave it.
    said: String,
    rows: u64,
    packed: bool,
    /// The memory that reading the copy takes: nothing for a copy that is mapped, and for a
    /// packed one its own bytes and what they unpack to.
    memory: u64,
    /// The copy as it was when written: its size, its times and its hash.
    size: u64,
    modified: Option<i64>,
    changed: Option<i64>,
    hash: String,
}

/// The place of the copy of `written` read with `options`: the same for every version of the
/// file, so that a newer copy takes the place of an older one.
/// The name of the copy of the file a script writes as `written`, read with `options`.
fn stem(written: &str, options: &str) -> String {
    let name = zeff_hash::hash_hex(format!("{written}\n{options}").as_bytes());
    name[..32.min(name.len())].to_string()
}

/// The copy as the cache's room counts it (`crate::cache_space`).
pub fn item(written: &str, options: &str) -> String {
    format!("imports/{}", stem(written, options))
}

fn place(root: &Path, written: &str, options: &str) -> (PathBuf, PathBuf) {
    let folder = root.join(IMPORTS_FOLDER);
    let stem = stem(written, options);
    (
        folder.join(format!("{stem}.arrow")),
        folder.join(format!("{stem}.json")),
    )
}

/// A copy found: the frame, what its import said, and the hash of the frame's Arrow file
/// where the copy is that file, which a copy that is not packed is. A run that takes the
/// hash of each result then has the hash of this one without reading the frame.
#[derive(Debug, PartialEq)]
pub struct Kept {
    pub table: Table,
    pub said: String,
    pub file_hash: Option<String>,
}

/// The frame kept for the import of `written` with `options`, and what that import said,
/// where a copy is kept of the file whose hash is `source`, by this engine.
pub fn kept(
    fs: &dyn FileSystem,
    root: &Path,
    written: &str,
    options: &str,
    source: &str,
    room: &dyn Fn(u64) -> bool,
) -> Option<Kept> {
    let copies = fs.copies();
    if copies == Copies::None {
        return None;
    }
    let (copy, beside) = place(root, written, options);
    if !fs.is_file(&beside) {
        return None;
    }
    let entry = parse(&fs.read_to_string(&beside).ok()?)?;
    if entry.engine != crate::VERSION
        || entry.path != written
        || entry.options != options
        || entry.source != source
        || entry.packed != (copies == Copies::Packed)
    {
        return None;
    }
    let info = fs.metadata(&copy).ok()?;
    // A packed copy is read whole and unpacked beside itself, which the memory budget may
    // have no room for. A mapped one takes nothing until its columns are read.
    if entry.packed && !room(entry.memory) {
        return None;
    }
    // A mapped copy whose size and times are those it was written with is the copy that was
    // written, by the rule of the hashes (`crate::hashes`). Any other is read whole and
    // hashed: a packed copy always, since it is read whole to be unpacked in any case.
    let as_written = copies == Copies::Mapped
        && info.size == entry.size
        && info.modified.is_some()
        && info.modified == entry.modified
        && info.changed == entry.changed;
    let bytes = if as_written {
        fs.map(&copy).ok()?
    } else {
        let bytes = fs.read(&copy).ok()?;
        if zeff_hash::hash_hex(&bytes) != entry.hash {
            return None;
        }
        // The copy stands under other times, as after the project was copied to another
        // folder: they are noted, so that the next run maps it without reading it through.
        if copies == Copies::Mapped && info.modified.is_some() {
            let noted = Entry {
                size: info.size,
                modified: info.modified,
                changed: info.changed,
                ..entry.clone()
            };
            let _ = fs.replace(&beside, write(&noted).as_bytes());
        }
        // The copy is the copy that was written: on the desktop it is mapped now, as it
        // will be from the next run on, and the bytes read to hash it are let go.
        if copies == Copies::Mapped {
            drop(bytes);
            fs.map(&copy).ok()?
        } else {
            bytes::Bytes::from(bytes)
        }
    };
    let table = zeff_columns::read_copy(bytes, copies == Copies::Mapped).ok()?;
    (table.rows() as u64 == entry.rows).then_some(Kept {
        table,
        said: entry.said,
        file_hash: (!entry.packed).then_some(entry.hash),
    })
}

/// The paths, as scripts write them, of the files a copy is kept of by this engine, with
/// whatever options.
pub fn paths_kept(fs: &dyn FileSystem, root: &Path) -> std::collections::HashSet<String> {
    let folder = root.join(IMPORTS_FOLDER);
    if fs.copies() == Copies::None || !fs.is_dir(&folder) {
        return std::collections::HashSet::new();
    }
    fs.list(&folder)
        .unwrap_or_default()
        .iter()
        .filter(|name| name.ends_with(".json"))
        .filter_map(|name| parse(&fs.read_to_string(&folder.join(name)).ok()?))
        .filter(|entry| entry.engine == crate::VERSION)
        .map(|entry| entry.path)
        .collect()
}

/// Whether a copy is kept for the import of `written` with `options`, of whatever bytes the
/// file then had: what the memory budget asks before the file is read, since such a copy may
/// serve once the file's hash is known.
pub fn has_copy(fs: &dyn FileSystem, root: &Path, written: &str, options: &str) -> bool {
    let (copy, beside) = place(root, written, options);
    fs.copies() != Copies::None
        && fs.is_file(&copy)
        && fs
            .read_to_string(&beside)
            .ok()
            .and_then(|text| parse(&text))
            .is_some_and(|entry| {
                entry.engine == crate::VERSION && entry.path == written && entry.options == options
            })
}

/// An import whose frame is kept: the path a script wrote, the options it was read with,
/// and the hash of the file.
#[derive(Debug, Clone, Copy)]
pub struct Import<'a> {
    pub written: &'a str,
    pub options: &'a str,
    pub source: &'a str,
}

/// Keep the frame the import `of` gave, and what it said, as the copy of the file whose
/// hash is `of.source`. Whether it was kept: `None` where this file system keeps no copies
/// or the copy could not be written, which changes nothing but the time of the next import.
/// Where it was kept, the hash of the frame's Arrow file where the copy is that file, as
/// [`Kept`] has it. A copy that is in place and as its small file describes it is left,
/// unless it is to be written `again` (`zeff run --fresh`).
pub fn keep(
    fs: &dyn FileSystem,
    root: &Path,
    of: Import<'_>,
    table: &Table,
    said: &str,
    again: bool,
) -> Option<Option<String>> {
    let Import {
        written,
        options,
        source,
    } = of;
    let copies = fs.copies();
    if copies == Copies::None {
        return None;
    }
    let packed = copies == Copies::Packed;
    let (copy, beside) = place(root, written, options);
    // The copy may be in place already, where the run could not use it: its import found
    // the copy and could not say what it had said. A copy that is as its small file
    // describes it is left as it is.
    if !again
        && let Some(entry) = fs
            .read_to_string(&beside)
            .ok()
            .and_then(|text| parse(&text))
        && let Ok(info) = fs.metadata(&copy)
        && entry.engine == crate::VERSION
        && (entry.path.as_str(), entry.options.as_str()) == (written, options)
        && (entry.source.as_str(), entry.said.as_str()) == (source, said)
        && entry.packed == packed
        && info.modified.is_some()
        && (info.size, info.modified, info.changed) == (entry.size, entry.modified, entry.changed)
    {
        return Some((!packed).then_some(entry.hash));
    }
    let written_out = || -> std::io::Result<Option<String>> {
        ensure_folder(fs, root, IMPORTS_FOLDER)?;
        // A packed copy is made whole, since what it unpacks to is read from it. A copy to
        // be mapped is as large as the frame, and goes to its file as it is made, hashed on
        // the way, so that a run holds the frame once while it keeps the copy.
        let (memory, hash) = if packed {
            let bytes = zeff_columns::write_copy(table, true).map_err(std::io::Error::other)?;
            fs.replace(&copy, &bytes)?;
            let unpacked = zeff_columns::copy_unpacks_to(&bytes).unwrap_or(u64::MAX);
            (
                (bytes.len() as u64).saturating_add(unpacked),
                zeff_hash::hash_hex(&bytes),
            )
        } else {
            let mut hash = String::new();
            fs.replace_with(&copy, &mut |out| {
                let mut passing = Passing {
                    out,
                    hasher: zeff_hash::Hasher::new(),
                };
                zeff_columns::write_copy_to(table, false, &mut passing)
                    .map_err(std::io::Error::other)?;
                hash = passing.hasher.finish_hex();
                Ok(())
            })?;
            (0, hash)
        };
        let info = fs.metadata(&copy)?;
        let entry = Entry {
            engine: crate::VERSION.to_string(),
            path: written.to_string(),
            options: options.to_string(),
            source: source.to_string(),
            said: said.to_string(),
            rows: table.rows() as u64,
            packed,
            memory,
            size: info.size,
            modified: info.modified,
            changed: info.changed,
            hash: hash.clone(),
        };
        fs.replace(&beside, write(&entry).as_bytes())?;
        Ok((!packed).then_some(hash))
    };
    written_out().ok()
}

/// The bytes of a copy on their way to its file, hashed as they pass.
pub(crate) struct Passing<'a> {
    pub(crate) out: &'a mut dyn std::io::Write,
    pub(crate) hasher: zeff_hash::Hasher,
}

impl std::io::Write for Passing<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let written = self.out.write(bytes)?;
        self.hasher.update(&bytes[..written]);
        Ok(written)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.out.flush()
    }
}

fn write(entry: &Entry) -> String {
    let time = |t: Option<i64>| t.map_or_else(|| "null".to_string(), |t| t.to_string());
    format!(
        "{{\n  \"version\": {VERSION},\n  \"engine\": {},\n  \"path\": {},\n  \"options\": {},\n  \"source\": {},\n  \"said\": {},\n  \"rows\": {},\n  \"copy\": {{\"packed\": {}, \"memory\": {}, \"size\": {}, \"modified\": {}, \"changed\": {}, \"hash\": {}}}\n}}\n",
        json_string(&entry.engine),
        json_string(&entry.path),
        json_string(&entry.options),
        json_string(&entry.source),
        json_string(&entry.said),
        entry.rows,
        entry.packed,
        entry.memory,
        entry.size,
        time(entry.modified),
        time(entry.changed),
        json_string(&entry.hash),
    )
}

fn parse(text: &str) -> Option<Entry> {
    let value = Json::parse(text)?;
    let object = value.object()?;
    if whole(object.field("version")?)? != VERSION {
        return None;
    }
    let text_of = |key: &str| Some(object.field(key)?.string()?.to_string());
    let copy = object.field("copy")?.object()?;
    let time = |key: &str| match copy.field(key)? {
        Json::Null => Some(None),
        other => Some(Some(whole(other)?)),
    };
    Some(Entry {
        engine: text_of("engine")?,
        path: text_of("path")?,
        options: text_of("options")?,
        source: text_of("source")?,
        said: text_of("said")?,
        rows: u64::try_from(whole(object.field("rows")?)?).ok()?,
        packed: match copy.field("packed")? {
            Json::Bool(packed) => *packed,
            _ => return None,
        },
        memory: u64::try_from(whole(copy.field("memory")?)?).ok()?,
        size: u64::try_from(whole(copy.field("size")?)?).ok()?,
        modified: time("modified")?,
        changed: time("changed")?,
        hash: copy.field("hash")?.string()?.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::MemoryFileSystem;
    use zeff_columns::Column;

    fn table() -> Table {
        Table::new(vec![
            ("id".to_string(), Column::ints([Some(1), Some(2), None])),
            (
                "wage".to_string(),
                Column::floats([Some(12.5), None, Some(-0.0)]).0,
            ),
            (
                "town".to_string(),
                Column::strs([Some("Agra"), None, Some("")]),
            ),
        ])
        .unwrap()
        .with_source("data/w.csv blake3:ab")
    }

    #[test]
    fn the_small_file_reads_back_as_it_was_written() {
        let entry = Entry {
            engine: "0.11.0".to_string(),
            path: "data/a \"b\".csv".to_string(),
            options: "delim=Some(Str(\";\"))\nskip=None".to_string(),
            source: "ab12".to_string(),
            said: "note\tread as CSV\nline two".to_string(),
            rows: 3,
            packed: true,
            memory: 77,
            size: 4_294_967_297,
            modified: Some(1_766_000_000_000_001),
            changed: None,
            hash: "cd34".to_string(),
        };
        assert_eq!(parse(&write(&entry)), Some(entry.clone()));
        let dated = Entry {
            changed: Some(9),
            packed: false,
            ..entry
        };
        assert_eq!(parse(&write(&dated)), Some(dated.clone()));
        for bad in ["", "{}", "{\"version\": 2}", "[1]"] {
            assert_eq!(parse(bad), None, "{bad}");
        }
        // A small file of another version is not read, whatever else it says.
        let text = write(&dated);
        assert!(text.contains("\"version\": 2,"));
        for other in [1, 3] {
            let other = text.replace("\"version\": 2,", &format!("\"version\": {other},"));
            assert_eq!(parse(&other), None);
        }
    }

    #[test]
    fn a_file_system_that_keeps_no_copies_keeps_none() {
        let fs = MemoryFileSystem::new();
        fs.add_dir("/p");
        let root = Path::new("/p");
        assert_eq!(
            keep(
                &fs,
                root,
                Import {
                    written: "data/w.csv",
                    options: "o",
                    source: "ab"
                },
                &table(),
                "said",
                false
            ),
            None
        );
        assert!(!fs.is_dir(Path::new("/p/.zeff")));
        assert_eq!(kept(&fs, root, "data/w.csv", "o", "ab", &|_| true), None);
    }

    #[test]
    fn a_copy_is_given_back_only_for_the_import_it_was_kept_for() {
        let fs = MemoryFileSystem::new();
        fs.add_dir("/p");
        fs.keep_copies();
        let root = Path::new("/p");
        // A packed copy is no Arrow file of the frame's, and has no hash to give for it.
        assert_eq!(
            keep(
                &fs,
                root,
                Import {
                    written: "data/w.csv",
                    options: "o",
                    source: "ab"
                },
                &table(),
                "said so",
                false
            ),
            Some(None)
        );
        let found = |table: Table, said: &str| {
            Some(Kept {
                table,
                said: said.to_string(),
                file_hash: None,
            })
        };
        assert_eq!(
            kept(&fs, root, "data/w.csv", "o", "ab", &|_| true),
            found(table(), "said so")
        );
        // The copy is known by its path, and by its path and options.
        assert_eq!(
            paths_kept(&fs, root),
            std::collections::HashSet::from(["data/w.csv".to_string()])
        );
        assert!(has_copy(&fs, root, "data/w.csv", "o"));
        assert!(!has_copy(&fs, root, "data/w.csv", "p"));
        assert!(!has_copy(&fs, root, "data/v.csv", "o"));
        // A packed copy is read only where there is room for it and what it unpacks to.
        let (copy, _) = place(root, "data/w.csv", "o");
        let size = fs.metadata(&copy).unwrap().size;
        let asked = std::cell::Cell::new(0);
        let no_room = |memory: u64| {
            asked.set(memory);
            false
        };
        assert_eq!(kept(&fs, root, "data/w.csv", "o", "ab", &no_room), None);
        assert!(
            asked.get() >= size && asked.get() < size + 4_096,
            "{}",
            asked.get()
        );
        // Another file, other options, a changed file: each has no copy.
        assert_eq!(kept(&fs, root, "data/v.csv", "o", "ab", &|_| true), None);
        assert_eq!(kept(&fs, root, "data/w.csv", "p", "ab", &|_| true), None);
        assert_eq!(kept(&fs, root, "data/w.csv", "o", "cd", &|_| true), None);
        // A copy of the changed file takes the place of the first.
        let other = table().head(1).with_source("data/w.csv blake3:cd");
        assert_eq!(
            keep(
                &fs,
                root,
                Import {
                    written: "data/w.csv",
                    options: "o",
                    source: "cd"
                },
                &other,
                "again",
                false
            ),
            Some(None)
        );
        assert_eq!(kept(&fs, root, "data/w.csv", "o", "ab", &|_| true), None);
        assert_eq!(
            kept(&fs, root, "data/w.csv", "o", "cd", &|_| true),
            found(other, "again")
        );
        assert_eq!(fs.list(&root.join(IMPORTS_FOLDER)).unwrap().len(), 2);
    }

    #[test]
    fn a_damaged_copy_is_passed_over() {
        let fs = MemoryFileSystem::new();
        fs.add_dir("/p");
        fs.keep_copies();
        let root = Path::new("/p");
        assert!(
            keep(
                &fs,
                root,
                Import {
                    written: "data/w.csv",
                    options: "o",
                    source: "ab"
                },
                &table(),
                "said",
                false
            )
            .is_some()
        );
        let (copy, beside) = place(root, "data/w.csv", "o");
        let good = fs.read(&copy).unwrap();
        // One byte of the copy changed, the copy cut short, and the copy gone.
        let mut changed = good.clone();
        let middle = changed.len() / 2;
        changed[middle] ^= 0x40;
        for bytes in [changed, good[..good.len() - 9].to_vec(), Vec::new()] {
            fs.write(&copy, &bytes).unwrap();
            assert_eq!(kept(&fs, root, "data/w.csv", "o", "ab", &|_| true), None);
        }
        fs.write(&copy, &good).unwrap();
        assert!(kept(&fs, root, "data/w.csv", "o", "ab", &|_| true).is_some());
        // The small file damaged, or written by another engine.
        let text = fs.read_to_string(&beside).unwrap();
        fs.write(&beside, b"{").unwrap();
        assert_eq!(kept(&fs, root, "data/w.csv", "o", "ab", &|_| true), None);
        let other = text.replace(
            &format!("\"engine\": \"{}\"", crate::VERSION),
            "\"engine\": \"0.0.1\"",
        );
        assert_ne!(other, text);
        fs.write(&beside, other.as_bytes()).unwrap();
        assert_eq!(kept(&fs, root, "data/w.csv", "o", "ab", &|_| true), None);
    }
}
