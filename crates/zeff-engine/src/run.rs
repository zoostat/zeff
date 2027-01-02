//! Running a script of a project: parse, check, interpret (Engine and Project Specification,
//! section 2, `zeff run`). What the script prints goes to standard output; diagnostics go to
//! standard error; the exit code follows Language Reference section 3.8.

use crate::fs::FileSystem;
use crate::interpreter::{Interpreter, Output};
use crate::paths::PathProblem;
use crate::pragmas::{Allowed, Allows};
use crate::project::Project;
use crate::registry::{self, Bodies, ZeffBodies};
use std::path::{Path, PathBuf};
use zeff_core::runtime::{Fail, Files, Replay, fail};
use zeff_diagnostics::{Diagnostic, Severity, Source, Sources, Span};
use zeff_registry::Registry;

mod changes;

/// The files of a project, as a running script may read them: by the path rules of section 2.
/// With the schema cache given, a data root's file is hashed as it is read and a change since
/// the last run is warned about (W0701) after the statement that read it.
///
/// The run remembers what it has read and written (open decision #231, L1 and L3). A file it
/// has read is never overwritten, nor one that a recorded run read and no run wrote (Z0718). A
/// file read where scripts write is warned about unless this run wrote it (W0704).
pub struct ProjectFiles<'a> {
    pub fs: &'a dyn FileSystem,
    pub project: &'a Project,
    pub schemas: Option<&'a crate::schemas::SchemaCache<'a>>,
    pub pending: std::cell::RefCell<Vec<Diagnostic>>,
    pub seen: std::cell::RefCell<FilesSeen>,
    /// The memory budget of the run, in bytes, where it has one (section 8.3, point 7), from
    /// which the most a packed file may unpack to is worked out.
    pub budget: Option<u64>,
    /// The hashes of the files earlier runs read (section 8.7, "Hashing"), loaded when first
    /// asked for, where this file system keeps working copies.
    hashes: std::cell::OnceCell<crate::hashes::Hashes>,
    /// The hash of each file this run has read, by the path the script wrote.
    sources: std::cell::RefCell<std::collections::HashMap<String, String>>,
    /// The imports taken from a copy of the import cache, by the path the script wrote.
    pub from_copies: std::cell::RefCell<Vec<String>>,
    /// The frames imports gave whose Arrow file is a copy kept, each with that copy's hash,
    /// until the run takes them (`Files::tables_hashed`).
    tables_hashed: std::cell::RefCell<Vec<(zeff_columns::Table, String)>>,
    /// Where the imports of the statement at hand are judged against the memory budget
    /// (`crate::budget::ImportRoom`), in a run that has a budget and keeps copies.
    pub room: Option<&'a crate::budget::ImportRoom>,
    /// The files a copy is kept of, by the path a script writes, read from the cache when
    /// the memory budget first asks and added to as this run keeps copies.
    paths_kept: std::cell::OnceCell<std::cell::RefCell<std::collections::HashSet<String>>>,
    /// The last import a copy was looked for and not found: its path, options and the hash
    /// of its file, so that the same question is not asked twice of one import.
    looked: std::cell::RefCell<Option<(String, String, String)>>,
    /// What the statement at hand has met of the world outside its values, until the run
    /// takes it ([`ProjectFiles::take_met`]).
    met: std::cell::RefCell<Met>,
    /// The readings of the clock a replayed run gives again, and how many have been asked
    /// for.
    pub replay: Option<&'a Replaying>,
    replayed: std::cell::Cell<usize>,
    /// The readings of the clock scripts were given since they were last taken.
    readings: std::cell::RefCell<Vec<(String, String)>>,
    /// The files read since they were last taken, each with the hash of its bytes.
    file_reads: std::cell::RefCell<Vec<(String, String)>>,
    /// `zeff run --fresh` (section 8.7, "Hashing"): nothing earlier runs kept is taken. Each
    /// file is hashed again the first time the run meets it, each import parsed again and
    /// its copy written again, and only what this run kept serves it from there on.
    pub fresh: bool,
    /// The copies of the import cache this run wrote, by path and options.
    kept_now: std::cell::RefCell<std::collections::HashSet<(String, String)>>,
    /// What this run took from the cache or put into it, as the cache's room counts it
    /// (`crate::cache_space`).
    used: std::cell::RefCell<crate::cache_space::Used>,
}

/// What a statement met as it ran, of what lies outside the values it was given (Engine and
/// Project Specification, section 8.3, point 4): the result cache keeps a result only with
/// this, and looks at it again before the result is used.
#[derive(Debug, Default, Clone)]
pub struct Met {
    /// Each file of the project or of a data root it read, in the order read: the path as
    /// the script wrote it, the hash of the bytes read, and where the read was written, the
    /// file and the place in it. A file that ships with Zeff is not among them, since it is
    /// the same for as long as the engine is.
    pub reads: Vec<FileRead>,
    /// Whether it wrote a file, or tried to.
    pub wrote: bool,
    /// Whether it asked the time: `now()`, `today()` or `timer`.
    pub clock: bool,
    /// The frames its imports gave that the import cache holds a copy of, kept just now or
    /// read from one: a statement that binds such a frame as it is leaves it to that cache.
    pub imported: Vec<zeff_columns::Table>,
    /// Whether it asked the files for anything at all, a read that failed among them.
    pub asked: bool,
    /// Whether it asked which files and folders are there (open decision #393): the answer
    /// rests on the folders as they stood, which no hash of a file holds.
    pub listed: bool,
}

/// One file a statement read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRead {
    pub written: String,
    pub hash: String,
    pub script: String,
    pub span: Span,
}

/// What a run has read and written so far, each file by its path from the project folder as
/// the file system really has it, so that two paths to one file through a link are one file.
#[derive(Debug, Default)]
pub struct FilesSeen {
    /// Every file read, and every file written, once each, in the order met.
    pub read: Vec<String>,
    pub written: Vec<String>,
    /// For the run's record: the hash and the size of each file read, as it was when first
    /// read, and of each file written, as last written; and each file of a data root that
    /// was read, by the path the script writes, in the order met.
    pub hashes_read: std::collections::BTreeMap<String, (String, u64)>,
    pub hashes_written: std::collections::BTreeMap<String, (String, u64)>,
    pub roots_read: Vec<(String, String, u64)>,
    /// The files read before this run had written them: what it found, not what it made.
    found: std::collections::BTreeSet<String>,
    /// The files W0704 has been raised for, so that each is warned about once.
    warned: std::collections::BTreeSet<String>,
    /// For the run's record: each file read that an earlier recorded run wrote and this run
    /// had not written first, with that run's name and its script (open decision #231, L10);
    /// the files read that this run had written first; and the files of data roots that
    /// were not the files the last run read (W0701; L12), by the path the script writes.
    pub written_by: std::collections::BTreeMap<String, (String, String)>,
    pub read_own: std::collections::BTreeSet<String>,
    pub roots_changed: Vec<String>,
    /// The texts of the records of earlier runs, each with its run's name, read from
    /// `.zeff/runs/` when first needed.
    records: Option<Vec<(String, String)>>,
    /// Each change a script made to the files of the project, in the order made (open
    /// decision #393, point 3).
    pub changes: Vec<FileChanged>,
    /// The folders this run made, as the project knows them, with no `/` at the end.
    pub folders_made: std::collections::BTreeSet<String>,
}

/// One change a script made to a file or a folder of the project (open decision #393, point
/// 3). A folder's path ends with `/`, and a folder has no hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChanged {
    /// `move`, `copy`, `remove` or `make_folder`.
    pub what: &'static str,
    /// The file or folder moved, copied, removed or made, as the project knows it; a source
    /// outside the project, in a data root, as the script wrote it.
    pub path: String,
    /// Where a move or a copy put it.
    pub to: Option<String>,
    /// The hash of the file that was there before: at `to` for a move or a copy, which
    /// replaced it, and at `path` for a removal.
    pub before: Option<String>,
    /// The hash of the file that is there after: at `to`, the file moved or copied.
    pub after: Option<String>,
    /// Whether what the change took away or met was there before the run and was not of its
    /// making: the file removed, the file replaced, the folder removed, or a folder asked
    /// for that was there already. A run from nothing does not meet it.
    pub earlier: bool,
}

impl FilesSeen {
    /// What the records of earlier runs say of the file `name`.
    fn earlier(&mut self, fs: &dyn FileSystem, root: &Path, name: &str) -> crate::runs::Earlier {
        let texts = self
            .records
            .get_or_insert_with(|| crate::runs::kept_texts(fs, root));
        crate::runs::earlier(texts, name)
    }
}

impl<'a> ProjectFiles<'a> {
    pub fn new(fs: &'a dyn FileSystem, project: &'a Project) -> ProjectFiles<'a> {
        ProjectFiles {
            fs,
            project,
            schemas: None,
            pending: std::cell::RefCell::new(Vec::new()),
            seen: std::cell::RefCell::new(FilesSeen::default()),
            budget: None,
            hashes: std::cell::OnceCell::new(),
            sources: std::cell::RefCell::new(std::collections::HashMap::new()),
            from_copies: std::cell::RefCell::new(Vec::new()),
            tables_hashed: std::cell::RefCell::new(Vec::new()),
            looked: std::cell::RefCell::new(None),
            paths_kept: std::cell::OnceCell::new(),
            room: None,
            met: std::cell::RefCell::new(Met::default()),
            replay: None,
            replayed: std::cell::Cell::new(0),
            readings: std::cell::RefCell::new(Vec::new()),
            file_reads: std::cell::RefCell::new(Vec::new()),
            fresh: false,
            kept_now: std::cell::RefCell::default(),
            used: std::cell::RefCell::default(),
        }
    }

    /// The run took the item `item` from the cache.
    pub fn used(&self, item: String) {
        self.used.borrow_mut().used.insert(item);
    }

    /// The run put the item `item` into the cache.
    pub fn put(&self, item: String) {
        let mut used = self.used.borrow_mut();
        used.used.insert(item.clone());
        used.put.insert(item);
    }

    /// Whether the run has taken the item from the cache or put it there.
    pub fn has_used(&self, item: &str) -> bool {
        self.used.borrow().used.contains(item)
    }

    /// Whether a copy that is in the cache may be taken: any in a run that takes what
    /// earlier runs kept, and in a fresh run one that it wrote itself.
    fn has_copy_to_take(&self, written: &str, options: &str) -> bool {
        !self.fresh
            || self
                .kept_now
                .borrow()
                .contains(&(written.to_string(), options.to_string()))
    }

    /// Whether a copy of this import that the run may take is in the cache.
    fn has_copy(&self, written: &str, options: &str) -> bool {
        self.has_copy_to_take(written, options)
            && crate::imports::has_copy(self.fs, &self.project.root, written, options)
    }

    /// What the statements have met since this was last asked.
    pub fn take_met(&self) -> Met {
        std::mem::take(&mut self.met.borrow_mut())
    }

    /// The hash of the bytes the file a script writes as `written` holds now, with its path.
    /// The hash kept of a file whose size and times stand is taken as it is (section 8.7,
    /// "Hashing"); any other file is read and hashed, and that hash is kept.
    fn hash_now(&self, written: &str) -> Option<(PathBuf, String)> {
        let path = self.project.resolve_script_read(self.fs, written).ok()?;
        if !self.fs.is_file(&path) {
            return None;
        }
        let keeps = self.keeps_copies();
        let before = self.fs.metadata(&path).ok()?;
        if keeps && let Some(kept) = self.hashes().kept(&self.hash_name(&path), &before) {
            return Some((path, kept));
        }
        let bytes = self.fs.read(&path).ok()?;
        let hash = zeff_hash::hash_hex(&bytes);
        if keeps && self.fs.metadata(&path).ok() == Some(before) {
            self.hashes().keep(&self.hash_name(&path), &before, &hash);
        }
        Some((path, hash))
    }

    /// Whether the file a script writes as `written` holds the bytes whose hash is `hash`:
    /// what the result cache asks of each file a kept result was computed from.
    pub fn holds(&self, written: &str, hash: &str) -> bool {
        self.hash_now(written).is_some_and(|(_, now)| now == hash)
    }

    /// A result taken from the result cache was computed from the file `written`, which
    /// [`ProjectFiles::holds`] the same bytes: the run has then read the file, in all that
    /// it remembers of its reads and all that it warns of (W0701, W0704), as if the read
    /// written at `span` of `script` had been made.
    pub fn read_again(&self, written: &str, hash: &str, span: Span, script: &str) {
        let Ok(path) = self.project.resolve_script_read(self.fs, written) else {
            return;
        };
        if self.keeps_copies() {
            self.sources
                .borrow_mut()
                .insert(written.to_string(), hash.to_string());
        }
        self.has_read(written, &path, || hash.to_string(), span, script);
    }

    /// Whether this run keeps the copies of the import cache, and with them the hashes of
    /// the files it reads.
    fn keeps_copies(&self) -> bool {
        self.fs.copies() != crate::fs::Copies::None
    }

    fn paths_kept(&self) -> &std::cell::RefCell<std::collections::HashSet<String>> {
        self.paths_kept.get_or_init(|| {
            std::cell::RefCell::new(if self.fresh {
                std::collections::HashSet::new()
            } else {
                crate::imports::paths_kept(self.fs, &self.project.root)
            })
        })
    }

    fn hashes(&self) -> &crate::hashes::Hashes {
        self.hashes.get_or_init(|| {
            if self.fresh {
                crate::hashes::Hashes::afresh(self.fs, &self.project.root)
            } else {
                crate::hashes::Hashes::load(self.fs, &self.project.root)
            }
        })
    }

    /// The name a file's hash is kept under: its path in the project, or its whole path for
    /// a file of a data root outside it.
    fn hash_name(&self, path: &Path) -> String {
        self.project
            .known_as(self.fs, path)
            .unwrap_or_else(|| path.to_string_lossy().into_owned())
    }

    /// Write what the run learnt of its files, for the next run: the hashes. A failure is
    /// passed over, since nothing rests on them but time. Then, where the cache has a limit
    /// of `room` bytes, note what the run used of it and bring it within the limit
    /// (`crate::cache_space`).
    pub fn finish(&self, room: Option<u64>) {
        if let Some(hashes) = self.hashes.get() {
            let _ = hashes.save(self.fs, &self.project.root);
        }
        if let Some(limit) = room {
            crate::cache_space::tidy(self.fs, &self.project.root, &self.used.borrow(), limit);
        }
    }

    /// What a run does with a file it has read, whether from its bytes or from a copy of the
    /// import cache: a data root's file is compared with what the last run read (section 2,
    /// "Data roots"; W0701 after the statement), and a file of the project is remembered and
    /// warned about where it lies among the files scripts write and this run did not write
    /// it (open decision #231, L3).
    fn has_read(
        &self,
        written: &str,
        path: &Path,
        hash: impl FnOnce() -> String,
        span: Span,
        script: &str,
    ) {
        // The record of the run keeps the hash of every file read (section 8.7, "Hashing").
        let hash = hash();
        {
            let mut reads = self.file_reads.borrow_mut();
            if !reads.iter().any(|(name, _)| name == written) {
                reads.push((written.to_string(), hash.clone()));
            }
        }
        self.met.borrow_mut().reads.push(FileRead {
            written: written.to_string(),
            hash: hash.clone(),
            script: script.to_string(),
            span,
        });
        let info = self.fs.metadata(path).ok();
        let size = info.as_ref().map_or(0, |info| info.size);
        if crate::paths::split_root(written).is_some() {
            let mut seen = self.seen.borrow_mut();
            if !seen.roots_read.iter().any(|(name, ..)| name == written) {
                seen.roots_read
                    .push((written.to_string(), hash.clone(), size));
            }
        }
        if let Some(schemas) = self.schemas
            && crate::paths::split_root(written).is_some()
        {
            let modified = info.as_ref().and_then(|m| m.modified);
            if let Some((_, previous)) = schemas.root_read(written, &hash, modified) {
                self.seen
                    .borrow_mut()
                    .roots_changed
                    .push(written.to_string());
                // The time to the second, as a clock on the wall shows it.
                let when = |t: Option<i64>| -> String {
                    t.map_or("an unknown time".to_string(), |t| {
                        let iso = zeff_core::display::cell(zeff_columns::Value::DateTime(t));
                        iso.split('.').next().unwrap_or(&iso).replace('T', " ")
                    })
                };
                self.pending.borrow_mut().push(
                    Diagnostic::warning(
                        "W0701",
                        format!(
                            "`{written}` has changed since the last run: it was read on {}, and the file is now from {}",
                            when(previous),
                            when(modified)
                        ),
                    )
                    .in_file(script)
                    .primary(span, "not the file the last run read")
                    .help("the results may differ from the last run's. The run records of release 0.11.0 will show how"),
                );
            }
        }
        if let Some(name) = self.project.known_as(self.fs, path) {
            let mut seen = self.seen.borrow_mut();
            if !seen.read.contains(&name) {
                seen.read.push(name.clone());
                seen.hashes_read.insert(name.clone(), (hash, size));
                if seen.written.contains(&name) {
                    seen.read_own.insert(name.clone());
                }
            }
            if !seen.written.contains(&name) {
                seen.found.insert(name.clone());
                if self.project.where_scripts_write(&name) && seen.warned.insert(name.clone()) {
                    let earlier = seen.earlier(self.fs, &self.project.root, &name);
                    if let Some(wrote) = earlier.wrote.clone() {
                        seen.written_by.insert(name.clone(), wrote);
                    }
                    let in_output = name.starts_with("output/");
                    let warning = match earlier.wrote_by {
                        Some(run) => Some(
                            Diagnostic::warning(
                                "W0704",
                                format!("`{written}` was written by an earlier run, {run}"),
                            )
                            .help("the result rests on that run. Run it again first if the file may be out of date, or write the file and read it in one script"),
                        ),
                        None if in_output => Some(
                            Diagnostic::warning(
                                "W0704",
                                format!("`{written}` was not written by this run, and no recorded run wrote it"),
                            )
                            .help("the result rests on a file that no script is known to make. Keep a file that is given in `data/`, or write the file and read it in one script"),
                        ),
                        None => None,
                    };
                    if let Some(warning) = warning {
                        self.pending.borrow_mut().push(
                            warning
                                .in_file(script)
                                .primary(span, "not written by this run"),
                        );
                    }
                }
            }
        }
    }
}

impl ProjectFiles<'_> {
    /// The run that found and read the file known as `name`, and whether it is this run: this
    /// run, where it read the file before writing it, or a recorded run, where no run is
    /// recorded as having written the file. Such a file is an input and stays as it was (open
    /// decision #231, L1).
    fn read_as_input(&self, name: &str) -> Option<(String, bool)> {
        let mut seen = self.seen.borrow_mut();
        if seen.found.contains(name) {
            Some(("this run".to_string(), true))
        } else if seen.written.iter().any(|written| written == name) {
            None
        } else {
            let earlier = seen.earlier(self.fs, &self.project.root, name);
            match (earlier.read_by, earlier.wrote_by) {
                (Some(run), None) => Some((run, false)),
                _ => None,
            }
        }
    }
}

impl Files for ProjectFiles<'_> {
    fn list(
        &self,
        written: &str,
        recursive: bool,
        span: Span,
        script: &str,
    ) -> Result<Vec<zeff_core::runtime::Listed>, Fail> {
        self.list_for_script(written, recursive, span, script)
    }

    fn exists(&self, written: &str, span: Span, script: &str) -> Result<bool, Fail> {
        self.exists_for_script(written, span, script)
    }

    fn change(&self, change: zeff_core::runtime::FileChange<'_>, script: &str) -> Result<(), Fail> {
        self.change_for_script(change, script)
    }

    fn now(&self) -> Option<i64> {
        self.met.borrow_mut().clock = true;
        self.fs.now()
    }

    fn clock(&self) -> Option<i64> {
        self.fs.now()
    }

    fn reading_made(&self, function: &str, value: &str) {
        self.readings
            .borrow_mut()
            .push((function.to_string(), value.to_string()));
    }

    fn take_readings(&self) -> Vec<(String, String)> {
        std::mem::take(&mut self.readings.borrow_mut())
    }

    fn take_file_reads(&self) -> Vec<(String, String)> {
        std::mem::take(&mut self.file_reads.borrow_mut())
    }

    fn replayed(&self, function: &str) -> Replay {
        let Some(replay) = self.replay else {
            return Replay::NotAsked;
        };
        // A value given again rests on the record and not on the statement's inputs: such
        // a statement is kept out of the result cache as one that read the clock is.
        self.met.borrow_mut().clock = true;
        let at = self.replayed.get();
        self.replayed.set(at + 1);
        let Some(run) = &replay.run else {
            return Replay::Absent("no run of this script is recorded".to_string());
        };
        let Some((of, value)) = replay.readings.get(at) else {
            let made = match replay.readings.len() {
                0 => "did not read the clock".to_string(),
                1 => "read the clock once, and this is the second reading".to_string(),
                n => format!("read the clock {n} times, and this is reading {}", at + 1),
            };
            return Replay::Absent(format!("the run {run} {made}"));
        };
        if of != function {
            return Replay::Absent(format!(
                "reading {} of the run {run} was made by `{of}()`",
                at + 1
            ));
        }
        let micros = match function {
            "today" => {
                zeff_dates::parse_iso_date(value).map(|days| i64::from(days) * 86_400_000_000)
            }
            _ => zeff_dates::parse_iso_datetime(value)
                .filter(|parsed| !parsed.had_offset)
                .map(|parsed| parsed.micros),
        };
        match micros {
            Some(micros) => Replay::Recorded {
                micros,
                run: run.clone(),
            },
            None => Replay::Absent(format!(
                "reading {} of the run {run} is `{value}`, which is no value of `{function}()`",
                at + 1
            )),
        }
    }

    fn take_messages(&self) -> Vec<Diagnostic> {
        std::mem::take(&mut self.pending.borrow_mut())
    }

    fn unpack_limit(&self) -> Option<u64> {
        self.budget
            .map(|budget| budget / crate::budget::IMPORT_FACTOR)
    }

    fn needed_by(&self, script: &str) -> Vec<zeff_core::runtime::Needed> {
        let (manifest, _) = crate::data_manifest::DataManifest::load(self.fs, &self.project.root);
        manifest
            .files
            .iter()
            .filter(|file| file.read_by.iter().any(|reader| reader == script))
            .map(|file| zeff_core::runtime::Needed {
                path: file.path.clone(),
                size: file.bytes,
                help: crate::data_manifest::missing_help(file, false),
            })
            .collect()
    }

    fn size(&self, written: &str) -> Option<u64> {
        if let Some(name) = written.strip_prefix("zeff:") {
            return zeff_datasets::file(name).map(|bytes| bytes.len() as u64);
        }
        let path = self.project.resolve_script_read(self.fs, written).ok()?;
        self.fs.metadata(&path).ok().map(|info| info.size)
    }

    fn import_kept(
        &self,
        written: &str,
        options: &str,
        span: Span,
        script: &str,
        read: bool,
    ) -> Option<(zeff_columns::Table, String)> {
        self.met.borrow_mut().asked = true;
        if !self.keeps_copies() {
            return None;
        }
        // The copy of this file, read with these options, where one is kept of the file
        // whose hash is `source`. A question that has just been answered with no is not
        // asked again.
        let copy_of = |source: &str| {
            if !self.has_copy_to_take(written, options) {
                return None;
            }
            let asked = (written.to_string(), options.to_string(), source.to_string());
            if self.looked.borrow().as_ref() == Some(&asked) {
                return None;
            }
            let kept = crate::imports::kept(
                self.fs,
                &self.project.root,
                written,
                options,
                source,
                &|memory| self.room.is_none_or(|room| room.copy(written, memory)),
            );
            if kept.is_none() {
                *self.looked.borrow_mut() = Some(asked);
            }
            kept.map(|kept| {
                if let Some(hash) = kept.file_hash {
                    self.tables_hashed
                        .borrow_mut()
                        .push((kept.table.clone(), hash));
                }
                self.met.borrow_mut().imported.push(kept.table.clone());
                self.used(crate::imports::item(written, options));
                (kept.table, kept.said)
            })
        };
        if read {
            // The file has just been read: its hash is that of the bytes read, and the read
            // has done what a read does.
            let source = self.sources.borrow().get(written).cloned()?;
            let kept = copy_of(&source)?;
            self.from_copies.borrow_mut().push(written.to_string());
            return Some(kept);
        }
        // A file that ships with Zeff is in the engine, and hashed as it lies there.
        if let Some(name) = written.strip_prefix("zeff:") {
            let source = zeff_hash::hash_hex(zeff_datasets::file(name)?);
            let kept = copy_of(&source)?;
            self.from_copies.borrow_mut().push(written.to_string());
            return Some(kept);
        }
        // A file of the project, where it is as it was when it was last hashed. Any other,
        // and any path the read would refuse, is the read's.
        let path = self.project.resolve_script_read(self.fs, written).ok()?;
        let info = self.fs.metadata(&path).ok()?;
        let source = self.hashes().kept(&self.hash_name(&path), &info)?;
        let kept = copy_of(&source)?;
        self.sources
            .borrow_mut()
            .insert(written.to_string(), source.clone());
        self.has_read(written, &path, || source, span, script);
        self.from_copies.borrow_mut().push(written.to_string());
        Some(kept)
    }

    fn import_may_be_kept(&self, written: &str) -> bool {
        self.keeps_copies() && self.paths_kept().borrow().contains(written)
    }

    fn before_parse(&self, written: &str, options: &str, read: bool) -> Result<(), Fail> {
        self.met.borrow_mut().asked = true;
        let Some(room) = self.room.filter(|room| room.waits_for(written)) else {
            return Ok(());
        };
        // A copy kept for this import, of whatever bytes the file then had, may serve once
        // the file is read and its hash known. The import is then judged after the read, if
        // the copy did not serve, and otherwise before it.
        let may_serve = self.has_copy(written, options);
        if may_serve != read {
            return Ok(());
        }
        room.parse(written, self.size(written))
    }

    fn hash_read(&self, written: &str) -> Option<String> {
        self.sources.borrow().get(written).cloned()
    }

    fn keep_import(&self, written: &str, options: &str, table: &zeff_columns::Table, said: &str) {
        let Some(source) = self.sources.borrow().get(written).cloned() else {
            return;
        };
        let kept = crate::imports::keep(
            self.fs,
            &self.project.root,
            crate::imports::Import {
                written,
                options,
                source: &source,
            },
            table,
            said,
            !self.has_copy_to_take(written, options),
        );
        let Some(file_hash) = kept else {
            return;
        };
        self.kept_now
            .borrow_mut()
            .insert((written.to_string(), options.to_string()));
        // The copy that was looked for and not found is there now.
        *self.looked.borrow_mut() = None;
        self.put(crate::imports::item(written, options));
        if let Some(hash) = file_hash {
            self.tables_hashed.borrow_mut().push((table.clone(), hash));
        }
        self.met.borrow_mut().imported.push(table.clone());
        // A later import of the file in this run may be served by the copy.
        if let Some(paths) = self.paths_kept.get() {
            paths.borrow_mut().insert(written.to_string());
        }
    }

    fn tables_hashed(&self) -> Vec<(zeff_columns::Table, String)> {
        std::mem::take(&mut self.tables_hashed.borrow_mut())
    }

    fn read(&self, written: &str, span: Span, script: &str) -> Result<Vec<u8>, Fail> {
        self.met.borrow_mut().asked = true;
        // The `zeff:` data root: the files of the shipped datasets (section 8.5).
        if let Some(name) = written.strip_prefix("zeff:") {
            if self.keeps_copies()
                && let Some(bytes) = zeff_datasets::file(name)
            {
                self.sources
                    .borrow_mut()
                    .insert(written.to_string(), zeff_hash::hash_hex(bytes));
            }
            return zeff_datasets::file(name)
                .map(<[u8]>::to_vec)
                .ok_or_else(|| {
                    let files = zeff_datasets::files();
                    // A build that keeps the sample data apart, before they have arrived.
                    if zeff_datasets::waiting() && files.iter().any(|file| file == name) {
                        return fail(zeff_datasets::not_arrived(
                            &format!("file `zeff:{name}`"),
                            script,
                            span,
                        ));
                    }
                    let mut d = Diagnostic::error(
                        "Z0715",
                        format!("no file `zeff:{name}` ships with Zeff"),
                    )
                    .in_file(script)
                    .primary(span, "not a built-in dataset file");
                    d = match zeff_diagnostics::did_you_mean(name, files.iter().map(String::as_str))
                    {
                        Some(near) => d.help(format!("did you mean `zeff:{near}`?")),
                        None => d.help(format!(
                            "the `zeff:` root holds: {}. `datasets()` lists the datasets",
                            files.join(", ")
                        )),
                    };
                    fail(d)
                });
        }
        let path = self
            .project
            .resolve_script_read(self.fs, written)
            .map_err(|p| fail(p.diagnostic(written, span, script)))?;
        if self.fs.is_dir(&path) {
            return Err(fail(
                Diagnostic::error("Z0715", format!("`{written}` is a folder, not a file"))
                    .in_file(script)
                    .primary(span, "a folder")
                    .help(format!(
                        "write the path of a file inside it, as in `{}/wages.csv`",
                        written.trim_end_matches('/')
                    )),
            ));
        }
        if !self.fs.is_file(&path) {
            return Err(fail(
                Diagnostic::error("Z0715", format!("no file `{written}` in the project"))
                    .in_file(script)
                    .primary(span, "the file is not there")
                    .help(
                        // A file the data manifest lists is one the project is known to
                        // need, and is named as `zeff check` names it (#231, L11).
                        match crate::data_manifest::DataManifest::load(self.fs, &self.project.root).0.file(written) {
                            Some(listed) => crate::data_manifest::missing_help(listed, true),
                            None => format!("put the file in the project and write its path from the project folder, as in `data/{}`", Path::new(written).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_else(|| "wages.csv".into())),
                        },
                    ),
            ));
        }
        // The file as it is before it is read, to keep its hash by (section 8.7, "Hashing").
        let keeps = self.keeps_copies();
        let before = keeps.then(|| self.fs.metadata(&path).ok()).flatten();
        let bytes = self.fs.read(&path).map_err(|e| {
            fail(
                Diagnostic::error("Z0715", format!("cannot read `{written}`: {e}"))
                    .in_file(script)
                    .primary(span, "the file could not be read"),
            )
        })?;
        let hash = std::cell::OnceCell::new();
        let hashed = || hash.get_or_init(|| zeff_hash::hash_hex(&bytes)).clone();
        if keeps {
            // The hash is kept where the file was the same before and after the read, and
            // not for a file that was being written meanwhile.
            if let Some(before) = before
                && self.fs.metadata(&path).ok() == Some(before)
            {
                self.hashes()
                    .keep(&self.hash_name(&path), &before, &hashed());
            }
            self.sources
                .borrow_mut()
                .insert(written.to_string(), hashed());
        }
        self.has_read(written, &path, hashed, span, script);
        Ok(bytes)
    }

    /// Only where scripts write (section 2, "Writes"): into `output/`, which is created as
    /// needed, and into a folder declared writable, which must exist. A path outside the
    /// project, in a data root, through a link, or in a folder scripts do not write into is
    /// Z0707. A file a run has read is not overwritten (Z0718).
    fn write(&self, written: &str, bytes: &[u8], span: Span, script: &str) -> Result<(), Fail> {
        self.met.borrow_mut().wrote = true;
        let (path, name) = self
            .project
            .resolve_script_write(self.fs, written)
            .map_err(|p| fail(p.diagnostic(written, span, script)))?;
        // A file that a run found and read is an input, and stays as it was (open decision
        // #231, L1): one this run read before writing it, or one a recorded run read that no
        // run is recorded as having written.
        if self.fs.is_file(&path)
            && let Some((reader, this_run)) = self.read_as_input(&name)
        {
            let last = written.rsplit('/').next().unwrap_or(written);
            let (stem, extension) = match last.rsplit_once('.') {
                Some((stem, extension)) if !stem.is_empty() => (stem, format!(".{extension}")),
                _ => (last, String::new()),
            };
            let another = format!("save under another name, as in `output/{stem}_new{extension}`");
            let help = if this_run {
                format!(
                    "{another}. The file that was read stays as it was, so that the run can be repeated"
                )
            } else {
                format!(
                    "{another}. If a script makes this file, remove the file and run that script again"
                )
            };
            return Err(fail(
                Diagnostic::error(
                    "Z0718",
                    format!("cannot overwrite `{written}`: {reader} read it"),
                )
                .in_file(script)
                .primary(span, "a file that a run has read is never overwritten")
                .help(help),
            ));
        }
        let unwritable =
            |why: String| fail(PathProblem::Unwritable(why).diagnostic(written, span, script));
        if let Some(folder) = path.parent()
            && !self.fs.is_dir(folder)
        {
            if folder == self.project.root.join("output") {
                self.fs
                    .ensure_dir(folder)
                    .map_err(|e| unwritable(format!("`output/` could not be created ({e})")))?;
                self.seen
                    .borrow_mut()
                    .folders_made
                    .insert("output".to_string());
            } else {
                let name = written.rsplit_once('/').map_or("", |(f, _)| f);
                return Err(unwritable(format!(
                    "the folder `{name}/` does not exist. `output/` is created as needed, another folder you create first"
                )));
            }
        }
        self.fs
            .write(&path, bytes)
            .map_err(|e| unwritable(e.to_string()))?;
        let mut seen = self.seen.borrow_mut();
        seen.hashes_written.insert(
            name.clone(),
            (zeff_hash::hash_hex(bytes), bytes.len() as u64),
        );
        if !seen.written.contains(&name) {
            seen.written.push(name);
        }
        Ok(())
    }
}

/// A script checked with its project's modules (section 5.3, "Modules"): the lowered program
/// and every diagnostic, the modules' sources for rendering them.
pub struct CheckedInProject {
    pub checked: zeff_ir::Checked,
    pub module_sources: Vec<Source>,
    /// The warnings the pragmas of the script and the modules allow (section 11.1).
    pub allows: Allows,
    /// The warnings of the check that a pragma silenced; they are not among the diagnostics.
    pub allowed: Vec<Allowed>,
}

/// Parse and check `text` as `script`, with the modules of `functions/`; the diagnostics come
/// in the order of the files (the modules first, by name, then the script), each file's by
/// position.
pub fn check_in_project(
    fs: &dyn FileSystem,
    project: &Project,
    script: &str,
    text: &str,
    registry: &Registry,
) -> CheckedInProject {
    check_in_project_as(fs, project, script, text, registry, false)
}

/// [`check_in_project`], and for a run that reads everything again (`fresh`), with the
/// columns of every file read from the file and not taken from the schema cache.
fn check_in_project_as(
    fs: &dyn FileSystem,
    project: &Project,
    script: &str,
    text: &str,
    registry: &Registry,
    fresh: bool,
) -> CheckedInProject {
    let loaded = crate::modules::load(fs, project);
    let parsed = zeff_syntax::parse(script, text);
    // The schema pass (section 11, "Checking before running"): the schemas of the files the
    // script imports, from the cache or read now, so that variables are checked before the run.
    let schemas = crate::schemas::SchemaCache::new(fs, project);
    let schemas = if fresh { schemas.afresh() } else { schemas };
    let mut checked = zeff_ir::check_project_with(
        script,
        &parsed.script,
        registry,
        Some(text),
        &loaded.modules,
        Some(&schemas),
    );
    let _ = schemas.save();
    let module_sources = loaded.sources();
    // The pragmas (section 11.1): a code no warning has is Z0317; a warning of the check that
    // points inside a statement whose pragma allows it is taken out and recorded.
    let mut allows = Allows::default();
    for (file, module_allows) in loaded.allows {
        allows.add(&file, module_allows);
    }
    let unknown = crate::pragmas::unknown_codes(script, &parsed.allows);
    allows.add(script, parsed.allows);
    let mut all: Vec<Diagnostic> = loaded.diagnostics;
    all.extend(parsed.diagnostics.into_vec());
    all.extend(unknown);
    all.extend(checked.diagnostics.into_vec());
    let mut allowed = Vec::new();
    if !allows.is_empty() {
        let script_source = Source::new(script, text);
        all.retain(|d| {
            if !crate::pragmas::allowable(d) {
                return true;
            }
            let file = d.file.as_deref().unwrap_or(script);
            let Some(at) = d.labels.first().map(|l| l.span.start) else {
                return true;
            };
            let Some(allow) = allows.covering(file, at, &d.code) else {
                return true;
            };
            let source = module_sources
                .iter()
                .find(|s| s.name() == file)
                .unwrap_or(&script_source);
            allowed.push(Allowed::new(allow, file, source, d));
            false
        });
    }
    let order_of = |d: &Diagnostic| -> (usize, usize) {
        let file = d.file.clone().unwrap_or_default();
        let position = loaded
            .modules
            .iter()
            .position(|m| m.file == file)
            .unwrap_or(loaded.modules.len());
        (
            position,
            d.labels.first().map_or(usize::MAX, |l| l.span.start),
        )
    };
    all.sort_by_key(order_of);
    let mut diagnostics = zeff_diagnostics::Diagnostics::new();
    for d in all {
        diagnostics.push(d);
    }
    checked.diagnostics = diagnostics;
    CheckedInProject {
        checked,
        module_sources,
        allows,
        allowed,
    }
}

/// The result of a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub output: Output,
    /// 0 for success, 1 for an error in the script, 2 for an internal error, 3 for a warning
    /// that `--deny-warnings` made an error (Language Reference, section 3.8, "Exit codes").
    pub exit_code: i32,
}

/// Run the text of a script called `script` (a project-relative name) in `project`.
/// How a run is made; the defaults are what `zeff run` does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunOptions {
    /// The page width frames and tables wrap at (`--width`; 118 by default).
    pub width: usize,
    /// Whether a binding is freed after its last use in the script (section 6, "Memory"): so in
    /// `zeff run`; a session keeps its bindings.
    pub free_bindings: bool,
    /// A test hook: the statement at this line panics before it runs (see `Interpreter`).
    #[doc(hidden)]
    pub panic_at_line: Option<u32>,
    /// Whether column expressions inside frame methods run as fused passes (Engine and Project
    /// Specification, section 8.3, point 10): so by default; with the environment variable
    /// `ZEFF_UNFUSED` set they run through the tree-walking evaluation, the oracle the fused
    /// passes are tested against, which gives the same bits and messages.
    pub fused: bool,
    /// `--deny-warnings` (Language Reference, section 11.1): a warning that no pragma allows
    /// is an error; the run stops at the first, with exit code 3.
    pub deny_warnings: bool,
    /// `zeff test`: a failed `assert` is kept among the output's checks and the script
    /// carries on, so that every check is reported.
    pub collect_checks: bool,
    /// Take the hash of each statement's result, for the run's record (`zeff run` does).
    /// Off by default: a run that keeps no record has no use for the hashes, and the hash
    /// of a large frame costs the time of writing it.
    pub hash_results: bool,
    /// `--memory`: the memory budget of the run, in bytes (section 8.3, point 7). `None`
    /// leaves the budget to the project's `memory`, and a project that sets none has none.
    pub memory: Option<u64>,
    /// A partial run (C12 of open decision #175): the statements asked for, by their places
    /// from 1. The run runs them with every statement they need (`Graph::needed_for`), in the
    /// script's order, and leaves out the rest. `None` runs the whole script.
    pub statements: Option<Vec<usize>>,
    /// Take the key of each statement's result (Engine and Project Specification, section
    /// 8.3, point 4; `crate::result_cache`): what the result cache keeps a result under. Off
    /// by default, since a key asks for the identity of every value a `let` binds.
    pub result_keys: bool,
    /// What the host says of its build beyond the engine's version, for the keys: a build
    /// from source names itself here, since its code changes while its version stands.
    pub build: Option<String>,
    /// Keep each statement's result in the result cache of the project, and take from it
    /// what is kept and still stands (Engine and Project Specification, section 8.3, point
    /// 4; `crate::result_store`): `zeff run` does. `None` keeps and takes nothing. The cache
    /// is for a run of a whole script that is asked for its output alone: a run that also
    /// gives its frames, plots, printed values or checks, and a partial run, computes every
    /// statement.
    pub results: Option<ResultUse>,
    /// `zeff run --replay` (Language Reference, section 3.8): `today()` and `now()` give the
    /// values a recorded run of the script read, call by call. `None` reads the clock.
    pub replay: Option<Replaying>,
    /// `zeff run --fresh` (section 8.7, "Hashing"): every file is hashed again, every import
    /// parsed again and its columns read again, whatever earlier runs kept of them. A run
    /// whose [`ResultUse`] is fresh is fresh in this too.
    pub fresh: bool,
    /// The room the project's cache may take on disk, in bytes (section 8.3, point 7; open
    /// decision #422): at its end the run notes what it used of the cache and removes the
    /// least recently used of the rest until the cache fits (`crate::cache_space`). `None`
    /// leaves the cache as it is: `zeff run` gives the project's limit.
    pub cache: Option<u64>,
}

/// The recorded run a run replays the clock of.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Replaying {
    /// The name of the recorded run; none where no run of the script is recorded.
    pub run: Option<String>,
    /// Its readings of the clock in the order made: the function, `today` or `now`, and
    /// the value as the record writes it.
    pub readings: Vec<(String, String)>,
}

impl Replaying {
    /// The clock of the last whole run of `script` recorded in the project at `root`.
    pub fn of_the_last_run(fs: &dyn FileSystem, root: &Path, script: &str) -> Replaying {
        match crate::run_record::last_of(fs, root, script) {
            Some(record) => Replaying {
                run: Some(record.id),
                readings: record
                    .clock
                    .into_iter()
                    .map(|read| (read.function, read.value))
                    .collect(),
            },
            None => Replaying::default(),
        }
    }
}

/// What every key of a run of `script` under `options` rests on beyond its statement: the
/// engine and its build, the edition, the script and how the run was asked for.
pub fn setting_of(
    project: &Project,
    script: &str,
    options: &RunOptions,
) -> crate::result_cache::Setting {
    crate::result_cache::Setting {
        engine: crate::result_cache::Setting::engine_of(options.build.as_deref()),
        edition: project.manifest.edition.name().to_string(),
        script: script.to_string(),
        width: options.width,
        fused: options.fused,
        checks: options.collect_checks,
    }
}

/// How a run uses the result cache.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ResultUse {
    /// `zeff run --fresh`: no kept result is read. What the run computes is kept, in the
    /// place of what was kept before.
    pub fresh: bool,
    /// A statement that took less than this many microseconds is not kept, since it is
    /// computed again sooner than its entry is read. A run with no clock times nothing, and
    /// keeps a statement only where this is 0.
    pub from_us: i64,
}

impl Default for RunOptions {
    fn default() -> Self {
        RunOptions {
            width: zeff_core::display::PAGE_WIDTH,
            free_bindings: true,
            panic_at_line: None,
            fused: std::env::var_os("ZEFF_UNFUSED").is_none(),
            deny_warnings: false,
            collect_checks: false,
            hash_results: false,
            memory: None,
            statements: None,
            result_keys: false,
            build: None,
            results: None,
            replay: None,
            fresh: false,
            cache: None,
        }
    }
}

pub fn run_script(fs: &dyn FileSystem, project: &Project, script: &str, text: &str) -> Outcome {
    run_script_with(fs, project, script, text, &RunOptions::default())
}

pub fn run_script_with(
    fs: &dyn FileSystem,
    project: &Project,
    script: &str,
    text: &str,
    options: &RunOptions,
) -> Outcome {
    let registry = match registry::registry() {
        Ok(registry) => registry,
        Err(errors) => {
            let mut output = Output::default();
            output.stderr.push_str(
                "error[Z9001]: internal error: this is a bug in Zeff, not in your script\n",
            );
            for problem in errors {
                output.stderr.push_str(&format!("  {problem}\n"));
            }
            return Outcome {
                output,
                exit_code: 2,
            };
        }
    };
    run_script_in(
        fs,
        project,
        script,
        text,
        options,
        registry,
        registry::bodies(),
        registry::zeff_bodies(),
    )
}

/// [`run_script_with`] under a handle and a listener: the run tells the listener each
/// statement, each pass of a loop and what each statement printed, and stops with Z0705 before
/// its next step once the handle has been cancelled (section 8.3, point 7).
pub fn run_script_under(
    fs: &dyn FileSystem,
    project: &Project,
    script: &str,
    text: &str,
    options: &RunOptions,
    control: &crate::control::Control,
    listener: Option<crate::control::Listener<'_>>,
) -> Outcome {
    let registry = match registry::registry() {
        Ok(registry) => registry,
        Err(_) => return run_script_with(fs, project, script, text, options),
    };
    run_controlled(
        fs,
        project,
        script,
        text,
        options,
        registry,
        registry::bodies(),
        registry::zeff_bodies(),
        Some(control),
        listener,
        None,
        None,
        None,
    )
}

/// The frames a run's bindings held at its end, by name, in the order they were bound.
pub type Frames = Vec<(String, zeff_core::value::Frame)>;

/// The plots the statements of a run made, in the order of the statements (open decision
/// #197): what an interface lists and draws at the size of its pane.
pub type Plots = Vec<crate::interpreter::PlotMade>;

/// The values each statement of a run printed, one list for each statement that ran, each
/// value with its place in the statement's output (open decision #175, C6): what a
/// statement's print is made again from at another width.
pub type Prints = Vec<Vec<zeff_core::runtime::Shown>>;

/// What a run leaves for an interface that shows it: the frames its bindings hold, the plots
/// its statements made, and the values its statements printed.
#[derive(Debug, Default)]
pub struct Showing {
    pub frames: Frames,
    pub plots: Plots,
    pub prints: Prints,
}

/// [`run_script_under`] for a host that shows the frames of a run: no binding is freed after
/// its last use, as in a session, and the frames the bindings hold when the run ends, or
/// where it stops, come back with the outcome (step 33e2).
pub fn run_script_keeping(
    fs: &dyn FileSystem,
    project: &Project,
    script: &str,
    text: &str,
    options: &RunOptions,
    control: &crate::control::Control,
    listener: Option<crate::control::Listener<'_>>,
) -> (Outcome, Frames) {
    let (outcome, showing) =
        run_script_showing(fs, project, script, text, options, control, listener);
    (outcome, showing.frames)
}

/// [`run_script_keeping`] for a host that shows the plots of a run too, and its prints: each
/// plot a statement of the script made, by the `let` that binds it or as the value of the
/// statement, comes back with the line of its statement, to be laid out at any size without a
/// new run; and each value a statement printed, with its place in what the statement printed,
/// to be printed again at any width.
pub fn run_script_showing(
    fs: &dyn FileSystem,
    project: &Project,
    script: &str,
    text: &str,
    options: &RunOptions,
    control: &crate::control::Control,
    listener: Option<crate::control::Listener<'_>>,
) -> (Outcome, Showing) {
    let kept = std::cell::RefCell::new(Vec::new());
    let plots = std::cell::RefCell::new(Vec::new());
    let prints = std::cell::RefCell::new(Vec::new());
    let options = RunOptions {
        free_bindings: false,
        ..options.clone()
    };
    let outcome = match registry::registry() {
        Ok(registry) => run_controlled(
            fs,
            project,
            script,
            text,
            &options,
            registry,
            registry::bodies(),
            registry::zeff_bodies(),
            Some(control),
            listener,
            Some(&kept),
            Some(&plots),
            Some(&prints),
        ),
        Err(_) => run_script_with(fs, project, script, text, &options),
    };
    (
        outcome,
        Showing {
            frames: kept.into_inner(),
            plots: plots.into_inner(),
            prints: prints.into_inner(),
        },
    )
}

/// [`run_script_with`] against a given registry and the bodies that run its functions, Rust and
/// Zeff: what the tests use to run a script with a fixture function beside the engine's own.
#[allow(clippy::too_many_arguments)]
pub fn run_script_in(
    fs: &dyn FileSystem,
    project: &Project,
    script: &str,
    text: &str,
    options: &RunOptions,
    registry: &Registry,
    bodies: &Bodies,
    zeff: &ZeffBodies,
) -> Outcome {
    run_controlled(
        fs, project, script, text, options, registry, bodies, zeff, None, None, None, None, None,
    )
}

#[allow(clippy::too_many_arguments)]
fn run_controlled(
    fs: &dyn FileSystem,
    project: &Project,
    script: &str,
    text: &str,
    options: &RunOptions,
    registry: &Registry,
    bodies: &Bodies,
    zeff: &ZeffBodies,
    control: Option<&crate::control::Control>,
    listener: Option<crate::control::Listener<'_>>,
    kept: Option<&std::cell::RefCell<Frames>>,
    plots: Option<&std::cell::RefCell<Plots>>,
    prints: Option<&std::cell::RefCell<Prints>>,
) -> Outcome {
    // What the check says before the run starts, and what stops it before it starts, is told
    // as it is said, so that the pieces a listener is given are the whole of the messages.
    let said = |output: &Output| {
        if let Some(listener) = listener
            && !output.stderr.is_empty()
        {
            listener(&crate::control::Event::Output {
                stdout: String::new(),
                stderr: output.stderr.clone(),
            });
        }
    };
    let mut output = Output {
        began: fs.now(),
        ..Output::default()
    };
    // How long the run took by the same clock, for its record.
    let took = |output: &Output| {
        output
            .began
            .zip(fs.now())
            .map(|(began, ended)| (ended - began).max(0))
    };
    // `zeff run --fresh`: nothing that earlier runs kept of the files is taken.
    let fresh = options.fresh || options.results.is_some_and(|results| results.fresh);
    let checked = check_in_project_as(fs, project, script, text, registry, fresh);
    let source = Source::new(script, text);
    // `zeff run` stops at the first error (section 11); warnings from the check are shown.
    let mut sources = Sources::new();
    sources.add(source.clone());
    let module_sources: std::collections::HashMap<String, Source> = checked
        .module_sources
        .iter()
        .map(|s| (s.name().to_string(), s.clone()))
        .collect();
    for module in checked.module_sources.iter() {
        sources.add(module.clone());
    }
    // The pragmas of the built-ins written in Zeff join the script's and the modules', under
    // their own files, so that a warning of a body is silenced where its file says so.
    let mut allows = checked.allows;
    for body in zeff.values() {
        allows.add(body.source.name(), body.allows.clone());
    }
    output.allowed = checked.allowed;
    let checked = checked.checked;
    // A message of the check as the run's record keeps it, with the file and the line it
    // points at.
    let of_the_check = |message: &Diagnostic| {
        let mut said = crate::interpreter::Said::of(message);
        let file = message.file.as_deref().unwrap_or(script);
        let within = if file == script {
            Some(&source)
        } else {
            module_sources.get(file)
        };
        said.file = Some(file.to_string());
        said.line = message
            .labels
            .first()
            .zip(within)
            .map(|(label, source)| source.line_of(label.span.start));
        said
    };
    if let Some(first) = checked
        .diagnostics
        .iter()
        .find(|d| d.severity == Severity::Error)
    {
        for warning in checked
            .diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Warning)
        {
            if warning
                .labels
                .first()
                .is_some_and(|l| l.span.start < first.labels.first().map_or(0, |f| f.span.start))
            {
                output.stderr.push_str(&warning.render(&sources));
                output.checked.push(of_the_check(warning));
            }
        }
        output.stderr.push_str(&first.render(&sources));
        output.checked.push(of_the_check(first));
        said(&output);
        output.took = took(&output);
        let internal = first.code.starts_with("Z9");
        return Outcome {
            output,
            exit_code: if internal { 2 } else { 1 },
        };
    }
    // `--deny-warnings` (section 11.1): a warning of the check that no pragma allows is an
    // error, and as with any error of the check the run does not start.
    if options.deny_warnings
        && let Some(first) = checked
            .diagnostics
            .iter()
            .find(|d| crate::pragmas::deniable(d))
    {
        let denied = crate::pragmas::denied(first);
        output.stderr.push_str(&denied.render(&sources));
        output.checked.push(of_the_check(&denied));
        said(&output);
        output.took = took(&output);
        return Outcome {
            output,
            exit_code: 3,
        };
    }
    // The check's warnings are shown before the run; its notes (the run-time mark of a file
    // that does not exist yet, section 11) are for `zeff check` and the editor, since the run
    // reports such a file itself.
    for warning in checked
        .diagnostics
        .iter()
        .filter(|d| d.severity != Severity::Note)
    {
        output.stderr.push_str(&warning.render(&sources));
        output.checked.push(of_the_check(warning));
    }
    said(&output);
    // The schema cache of the run: the data-root files it reads, and the columns of the
    // statements checked at run time, recorded for the next check (section 11).
    let schemas = crate::schemas::SchemaCache::new(fs, project);
    let schemas = if fresh { schemas.afresh() } else { schemas };
    let budget = options.memory.or_else(|| {
        project
            .manifest
            .memory
            .as_deref()
            .and_then(crate::budget::parse_size)
    });
    // Where the run keeps copies of what it imports, an import is judged against the budget
    // when it is made (`crate::budget::ImportRoom`).
    let room = crate::budget::ImportRoom::default();
    let mut files = ProjectFiles::new(fs, project);
    files.schemas = Some(&schemas);
    files.budget = budget;
    files.replay = options.replay.as_ref();
    files.fresh = fresh;
    let room = (budget.is_some() && files.keeps_copies()).then_some(&room);
    files.room = room;
    // A partial run: the statements asked for, those of the script, and all they need.
    let asked: Option<Vec<usize>> = options.statements.as_ref().map(|asked| {
        let mut asked: Vec<usize> = asked
            .iter()
            .copied()
            .filter(|at| (1..=checked.program.statements.len()).contains(at))
            .collect();
        asked.sort_unstable();
        asked.dedup();
        asked
    });
    output.asked = asked.clone();
    let to_run = asked.map(|asked| {
        let graph = crate::dependencies::graph_in(&checked.program, script, Some(registry));
        let from_zero: Vec<usize> = asked.iter().map(|at| at - 1).collect();
        graph.needed_for(&from_zero)
    });
    let results = options
        .results
        .filter(|_| !options.collect_checks && options.statements.is_none())
        .map(|results| crate::result_store::Results {
            fs,
            root: &project.root,
            files: &files,
            fresh: results.fresh,
            from_us: results.from_us,
            sources: crate::result_store::sources_hash(
                (script, text),
                module_sources
                    .iter()
                    .map(|(name, source)| (name.as_str(), source.text())),
            ),
        });
    let interpreter = Interpreter::new(&checked.program, bodies, &files, script, &source)
        .with_zeff(zeff)
        .with_sources(&module_sources)
        .with_panic_at(options.panic_at_line)
        .with_width(options.width)
        .with_freeing(options.free_bindings)
        .with_fusion(options.fused)
        .with_allows(&allows)
        .with_denied_warnings(options.deny_warnings)
        .with_checks(options.collect_checks)
        .with_result_hashes(options.hash_results)
        .with_results(results.as_ref())
        .with_keys(
            (options.result_keys || results.is_some())
                .then(|| setting_of(project, script, options)),
        )
        .with_statements(to_run)
        .with_control(control)
        .with_listener(listener)
        .with_kept(kept)
        .with_plots(plots)
        .with_prints(prints)
        .with_budget(budget)
        .with_import_room(room);
    let result = interpreter.run(&mut output);
    {
        let mut seen = files.seen.borrow_mut();
        output.files_read = std::mem::take(&mut seen.read);
        output.files_written = std::mem::take(&mut seen.written);
        output.hashes_read = std::mem::take(&mut seen.hashes_read);
        output.hashes_written = std::mem::take(&mut seen.hashes_written);
        output.roots_read = std::mem::take(&mut seen.roots_read);
        output.written_by = std::mem::take(&mut seen.written_by);
        output.read_own = std::mem::take(&mut seen.read_own);
        output.changes = std::mem::take(&mut seen.changes);
        for changed in std::mem::take(&mut seen.roots_changed) {
            if !output.roots_changed.contains(&changed) {
                output.roots_changed.push(changed);
            }
        }
        output.imports_from_copies = std::mem::take(&mut files.from_copies.borrow_mut());
    }
    for (statement, columns) in std::mem::take(&mut output.produced) {
        schemas.record_run(statement, columns);
    }
    for bound in std::mem::take(&mut output.frames) {
        schemas.record_frame(bound);
    }
    let _ = schemas.save();
    files.finish(options.cache);
    output.took = took(&output);
    match result {
        Ok(()) => Outcome {
            output,
            exit_code: 0,
        },
        // A warning that `--deny-warnings` refused comes back as it was raised.
        Err(error) if error.severity != Severity::Error => Outcome {
            output,
            exit_code: 3,
        },
        Err(error) => Outcome {
            output,
            exit_code: if error.code.starts_with("Z9") { 2 } else { 1 },
        },
    }
}
