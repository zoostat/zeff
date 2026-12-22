//! The files an engine can see.
//!
//! The engine never calls `std::fs` directly. It reads and writes through this interface, so the
//! same code runs on a desktop folder (`StdFileSystem`), on a folder the user has granted to the
//! browser (a file system supplied from JavaScript) and on an in-memory project in tests
//! (`MemoryFileSystem`). Paths here are real paths of the file system in question; the
//! project-relative paths a script writes, with `/`, are resolved against a project root by
//! [`crate::project::Project`].

pub use bytes::Bytes;
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

/// What a file system says about a file without reading it: its size, and when it was last
/// written as microseconds since 1970-01-01 00:00:00 when the file system keeps a time (the
/// schema cache of section 11 keeps a schema while both are unchanged).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileInfo {
    pub size: u64,
    pub modified: Option<i64>,
    /// When the file or what the file system records of it last changed, where the file
    /// system keeps such a time: the change time of Unix, which no program can set back, so
    /// that an edit which keeps the size and puts the modification time back is still seen
    /// (open decision #231, L8). The unit is the file system's own, and only whether two
    /// values are equal is asked.
    pub changed: Option<i64>,
}

/// How a file system keeps the working copies of the import cache (Engine and Project
/// Specification, section 8.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Copies {
    /// It keeps none: its files are held in memory, where a copy would only take room.
    None,
    /// Packed with LZ4, read whole: a file system that cannot map a file, as a browser's.
    Packed,
    /// As the columns lie in memory, and mapped: the copy is read only where it is used.
    Mapped,
}

pub trait FileSystem {
    /// The bytes of a file.
    fn read(&self, path: &Path) -> io::Result<Vec<u8>>;

    /// The size and modification time of a file; an error if it does not exist.
    fn metadata(&self, path: &Path) -> io::Result<FileInfo>;

    /// The text of a UTF-8 file.
    fn read_to_string(&self, path: &Path) -> io::Result<String> {
        String::from_utf8(self.read(path)?)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "the file is not valid UTF-8"))
    }

    /// The names (not paths) of the entries of a folder, in the case the file system keeps.
    fn list(&self, dir: &Path) -> io::Result<Vec<String>>;

    fn is_file(&self, path: &Path) -> bool;

    fn is_dir(&self, path: &Path) -> bool;

    /// The path with every `.`, `..` and symbolic link resolved; an error if it does not exist.
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf>;

    /// Create one folder; an error if it exists or its parent does not.
    fn create_dir(&self, path: &Path) -> io::Result<()>;

    /// Make sure of a folder that may be there already: it is created when it is not, and
    /// it is no error that another program made it after it was looked for, as two runs of
    /// one project at the same time do with `output/` and `.zeff/`. Its parent must exist.
    fn ensure_dir(&self, path: &Path) -> io::Result<()> {
        if self.is_dir(path) {
            return Ok(());
        }
        match self.create_dir(path) {
            Err(_) if self.is_dir(path) => Ok(()),
            made => made,
        }
    }

    /// Create a file, or replace its contents; the folder must exist.
    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()>;

    /// Remove a folder and everything in it.
    fn remove_dir_all(&self, path: &Path) -> io::Result<()>;

    /// Remove one file; an error if there is none.
    fn remove_file(&self, path: &Path) -> io::Result<()>;

    /// How this file system keeps working copies; none unless it says otherwise.
    fn copies(&self) -> Copies {
        Copies::None
    }

    /// The bytes of a file for reading alone, mapped into memory where the file system can,
    /// so that only the parts used are read; read whole otherwise.
    fn map(&self, path: &Path) -> io::Result<bytes::Bytes> {
        self.read(path).map(bytes::Bytes::from)
    }

    /// Create a file or put new contents in its place, at once: a reader of the file finds
    /// the old contents or the new, never a part of either, and a program that has the old
    /// file mapped keeps it. The folder must exist.
    fn replace(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.write(path, bytes)
    }

    /// [`FileSystem::replace`] for contents that are made as they are written, so that a large
    /// file need not be held whole in memory beside what it is made from: `write` is called
    /// once and writes the contents in order. Where it fails, the file is as it was. A file
    /// system that keeps its files in memory gathers the contents and replaces the file.
    fn replace_with(
        &self,
        path: &Path,
        write: &mut dyn FnMut(&mut dyn io::Write) -> io::Result<()>,
    ) -> io::Result<()> {
        let mut bytes = Vec::new();
        write(&mut bytes)?;
        self.replace(path, &bytes)
    }

    /// The machine's local wall-clock time as microseconds since 1970-01-01 00:00:00, with no
    /// zone, for `today()` and `now()`; `None` when this file system has no clock. The plain
    /// file system has none: the command line wraps it with the machine's clock, so that the
    /// engine itself never reads one.
    fn now(&self) -> Option<i64> {
        None
    }
}

/// The files of the machine the engine runs on.
#[derive(Debug, Clone, Copy, Default)]
pub struct StdFileSystem;

impl FileSystem for StdFileSystem {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        std::fs::read(path)
    }

    fn metadata(&self, path: &Path) -> io::Result<FileInfo> {
        let metadata = std::fs::metadata(path)?;
        if !metadata.is_file() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "not a file"));
        }
        let modified = metadata.modified().ok().and_then(|t| {
            t.duration_since(std::time::UNIX_EPOCH)
                .ok()
                .and_then(|d| i64::try_from(d.as_micros()).ok())
        });
        Ok(FileInfo {
            size: metadata.len(),
            modified,
            changed: change_time(&metadata),
        })
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn copies(&self) -> Copies {
        Copies::Mapped
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn map(&self, path: &Path) -> io::Result<bytes::Bytes> {
        crate::mapped::map(path)
    }

    /// The new contents are written beside the file under a name of this process's own, and
    /// moved into its place, which the systems the engine runs on do at once.
    fn replace(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        let mut name = path.file_name().unwrap_or_default().to_os_string();
        name.push(format!(".{}.part", std::process::id()));
        let part = path.with_file_name(name);
        std::fs::write(&part, bytes)?;
        std::fs::rename(&part, path).inspect_err(|_| {
            let _ = std::fs::remove_file(&part);
        })
    }

    /// The contents go to the file beside as they are made, and the file is moved into place
    /// once all of them are written. A part that could not be finished is removed.
    fn replace_with(
        &self,
        path: &Path,
        write: &mut dyn FnMut(&mut dyn io::Write) -> io::Result<()>,
    ) -> io::Result<()> {
        let mut name = path.file_name().unwrap_or_default().to_os_string();
        name.push(format!(".{}.part", std::process::id()));
        let part = path.with_file_name(name);
        let made = (|| {
            let mut out = io::BufWriter::with_capacity(1 << 20, std::fs::File::create(&part)?);
            write(&mut out)?;
            io::Write::flush(&mut out)
        })();
        made.and_then(|()| std::fs::rename(&part, path))
            .inspect_err(|_| {
                let _ = std::fs::remove_file(&part);
            })
    }

    fn list(&self, dir: &Path) -> io::Result<Vec<String>> {
        let mut names = Vec::new();
        for entry in std::fs::read_dir(dir)? {
            names.push(entry?.file_name().to_string_lossy().into_owned());
        }
        Ok(names)
    }

    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }

    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        std::fs::canonicalize(path)
    }

    fn create_dir(&self, path: &Path) -> io::Result<()> {
        std::fs::create_dir(path)
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        std::fs::write(path, bytes)
    }

    fn remove_dir_all(&self, path: &Path) -> io::Result<()> {
        std::fs::remove_dir_all(path)
    }

    fn remove_file(&self, path: &Path) -> io::Result<()> {
        std::fs::remove_file(path)
    }
}

/// The change time of a file, in microseconds, on the systems that keep one.
#[cfg(unix)]
fn change_time(metadata: &std::fs::Metadata) -> Option<i64> {
    use std::os::unix::fs::MetadataExt;
    metadata
        .ctime()
        .checked_mul(1_000_000)?
        .checked_add(metadata.ctime_nsec() / 1_000)
}

/// Windows keeps a change time that the standard library does not give: none is compared.
#[cfg(not(unix))]
fn change_time(_metadata: &std::fs::Metadata) -> Option<i64> {
    None
}

/// Files held in memory, for tests and for the browser. Paths are absolute and use `/`; case
/// matters, as on Linux.
#[derive(Debug, Default)]
pub struct MemoryFileSystem {
    state: Mutex<MemoryState>,
}

#[derive(Debug, Default, Clone)]
struct MemoryState {
    files: BTreeMap<PathBuf, Vec<u8>>,
    dirs: BTreeSet<PathBuf>,
    /// A fixed clock, set by `set_clock`.
    clock: Option<i64>,
    /// A clock that runs, set by `read_clock_from`: what `now` asks first.
    source: Option<fn() -> Option<i64>>,
    /// When each file was last written: the clock when one is set, else a count of writes.
    times: BTreeMap<PathBuf, i64>,
    writes: i64,
    /// The count of writes at which each file was last written, whatever the clock says: the
    /// change time of this file system.
    changes: BTreeMap<PathBuf, i64>,
    /// How many files were read, for the tests of what a cache spares.
    reads: usize,
    /// Whether working copies are kept, packed (`keep_copies`).
    copies: bool,
}

impl MemoryState {
    fn touch(&mut self, path: PathBuf) {
        self.writes += 1;
        let time = self.clock.unwrap_or(self.writes);
        self.changes.insert(path.clone(), self.writes);
        self.times.insert(path, time);
    }
}

fn not_found(path: &Path) -> io::Error {
    io::Error::new(
        io::ErrorKind::NotFound,
        format!("{} does not exist", path.display()),
    )
}

/// The path with `.` and `..` resolved by text alone.
fn normal(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

impl MemoryFileSystem {
    pub fn new() -> Self {
        let fs = MemoryFileSystem::default();
        if let Ok(mut state) = fs.state.lock() {
            state.dirs.insert(PathBuf::from("/"));
        }
        fs
    }

    /// Add a file, creating the folders above it.
    pub fn add_file(&self, path: impl AsRef<Path>, contents: impl AsRef<[u8]>) {
        let path = normal(path.as_ref());
        if let Ok(mut state) = self.state.lock() {
            let mut parent = path.parent();
            while let Some(dir) = parent {
                state.dirs.insert(dir.to_path_buf());
                parent = dir.parent();
            }
            state.files.insert(path.clone(), contents.as_ref().to_vec());
            state.touch(path);
        }
    }

    /// A file system that holds what this one holds now, and goes its own way from here.
    pub fn copy(&self) -> MemoryFileSystem {
        MemoryFileSystem {
            state: Mutex::new(self.with(|s| Ok(s.clone())).unwrap_or_default()),
        }
    }

    /// How many files have been read so far.
    pub fn reads(&self) -> usize {
        self.with(|s| Ok(s.reads)).unwrap_or(0)
    }

    /// Keep working copies in this file system, packed, as a browser with a file system of
    /// its own does. Without it none is kept, since the files here are held in memory.
    pub fn keep_copies(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.copies = true;
        }
    }

    /// Fix the clock `today()` and `now()` read: microseconds since 1970-01-01 00:00:00.
    pub fn set_clock(&self, micros: i64) {
        if let Ok(mut state) = self.state.lock() {
            state.clock = Some(micros);
        }
    }

    /// Read the time from `source` whenever it is asked for: a clock that runs, as the
    /// device's does in a browser, where a fixed clock would have every statement of a run
    /// begin at one instant and take no time. Where the source has no answer, the fixed
    /// clock is read. The times of the files are not the source's: they stay the fixed
    /// clock's, or the count of writes.
    pub fn read_clock_from(&self, source: fn() -> Option<i64>) {
        if let Ok(mut state) = self.state.lock() {
            state.source = Some(source);
        }
    }

    /// Add an empty folder, and the folders above it.
    pub fn add_dir(&self, path: impl AsRef<Path>) {
        let path = normal(path.as_ref());
        if let Ok(mut state) = self.state.lock() {
            let mut current = Some(path.as_path());
            while let Some(dir) = current {
                state.dirs.insert(dir.to_path_buf());
                current = dir.parent();
            }
        }
    }

    fn with<T>(&self, work: impl FnOnce(&mut MemoryState) -> io::Result<T>) -> io::Result<T> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| io::Error::other("the in-memory file system was poisoned"))?;
        work(&mut state)
    }
}

impl FileSystem for MemoryFileSystem {
    fn now(&self) -> Option<i64> {
        self.with(|s| Ok(s.source.and_then(|read| read()).or(s.clock)))
            .unwrap_or(None)
    }

    fn copies(&self) -> Copies {
        match self.with(|s| Ok(s.copies)) {
            Ok(true) => Copies::Packed,
            _ => Copies::None,
        }
    }

    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        let path = normal(path);
        self.with(|s| {
            let bytes = s
                .files
                .get(&path)
                .cloned()
                .ok_or_else(|| not_found(&path))?;
            s.reads += 1;
            Ok(bytes)
        })
    }

    fn metadata(&self, path: &Path) -> io::Result<FileInfo> {
        let path = normal(path);
        self.with(|s| {
            let bytes = s.files.get(&path).ok_or_else(|| not_found(&path))?;
            Ok(FileInfo {
                size: bytes.len() as u64,
                modified: s.times.get(&path).copied(),
                changed: s.changes.get(&path).copied(),
            })
        })
    }

    fn list(&self, dir: &Path) -> io::Result<Vec<String>> {
        let dir = normal(dir);
        self.with(|s| {
            if !s.dirs.contains(&dir) {
                return Err(not_found(&dir));
            }
            let mut names = BTreeSet::new();
            for path in s.files.keys().chain(s.dirs.iter()) {
                if path.parent() == Some(dir.as_path())
                    && let Some(name) = path.file_name()
                {
                    names.insert(name.to_string_lossy().into_owned());
                }
            }
            Ok(names.into_iter().collect())
        })
    }

    fn is_file(&self, path: &Path) -> bool {
        let path = normal(path);
        self.with(|s| Ok(s.files.contains_key(&path)))
            .unwrap_or(false)
    }

    fn is_dir(&self, path: &Path) -> bool {
        let path = normal(path);
        self.with(|s| Ok(s.dirs.contains(&path))).unwrap_or(false)
    }

    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        let path = normal(path);
        self.with(|s| {
            if s.files.contains_key(&path) || s.dirs.contains(&path) {
                Ok(path.clone())
            } else {
                Err(not_found(&path))
            }
        })
    }

    fn create_dir(&self, path: &Path) -> io::Result<()> {
        let path = normal(path);
        self.with(|s| {
            if s.dirs.contains(&path) || s.files.contains_key(&path) {
                return Err(io::Error::new(io::ErrorKind::AlreadyExists, "it exists"));
            }
            match path.parent() {
                Some(parent) if s.dirs.contains(parent) => {
                    s.dirs.insert(path.clone());
                    Ok(())
                }
                _ => Err(not_found(&path)),
            }
        })
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        let path = normal(path);
        self.with(|s| match path.parent() {
            Some(parent) if s.dirs.contains(parent) => {
                s.files.insert(path.clone(), bytes.to_vec());
                s.touch(path.clone());
                Ok(())
            }
            _ => Err(not_found(&path)),
        })
    }

    fn remove_dir_all(&self, path: &Path) -> io::Result<()> {
        let path = normal(path);
        self.with(|s| {
            if !s.dirs.contains(&path) {
                return Err(not_found(&path));
            }
            s.files.retain(|file, _| !file.starts_with(&path));
            s.dirs.retain(|dir| !dir.starts_with(&path));
            Ok(())
        })
    }

    fn remove_file(&self, path: &Path) -> io::Result<()> {
        let path = normal(path);
        self.with(|s| match s.files.remove(&path) {
            Some(_) => Ok(()),
            None => Err(not_found(&path)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_memory_file_system_behaves_like_folders_and_files() {
        let fs = MemoryFileSystem::new();
        fs.add_file("/p/data/wages.csv", "a,b\n1,2\n");
        assert!(fs.is_dir(Path::new("/p/data")));
        assert!(fs.is_file(Path::new("/p/data/wages.csv")));
        assert!(!fs.is_file(Path::new("/p/data")));
        assert_eq!(fs.list(Path::new("/p")).unwrap(), ["data"]);
        assert_eq!(
            fs.read_to_string(Path::new("/p/data/wages.csv")).unwrap(),
            "a,b\n1,2\n"
        );
        assert_eq!(
            fs.canonicalize(Path::new("/p/data/../data/wages.csv"))
                .unwrap(),
            Path::new("/p/data/wages.csv")
        );
        assert!(fs.canonicalize(Path::new("/p/nope")).is_err());
        assert!(fs.read(Path::new("/p/nope")).is_err());
    }

    #[test]
    fn creating_and_removing() {
        let fs = MemoryFileSystem::new();
        fs.add_dir("/w");
        fs.create_dir(Path::new("/w/new")).unwrap();
        assert!(fs.create_dir(Path::new("/w/new")).is_err(), "it exists");
        assert!(
            fs.create_dir(Path::new("/w/missing/new")).is_err(),
            "no parent"
        );
        fs.write(Path::new("/w/new/a.txt"), b"hi").unwrap();
        assert!(fs.write(Path::new("/w/none/a.txt"), b"hi").is_err());
        fs.remove_dir_all(Path::new("/w/new")).unwrap();
        assert!(!fs.is_dir(Path::new("/w/new")) && !fs.is_file(Path::new("/w/new/a.txt")));
    }

    #[test]
    fn invalid_utf8_is_an_error_not_a_panic() {
        let fs = MemoryFileSystem::new();
        fs.add_file("/p/bad", [0xff, 0xfe]);
        assert_eq!(
            fs.read_to_string(Path::new("/p/bad")).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }
}
