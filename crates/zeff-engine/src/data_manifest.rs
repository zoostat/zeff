//! The data manifest (open decision #231, L11; `docs/spec/zeff_run_record.md`, section 16;
//! release 0.11.0, step 28c). The `.gitignore` of `zeff new` rightly leaves `data/` out of a
//! repository, so a clone holds no data and, without this, nothing that says which files
//! belong there. The manifest is that list: every file the project's scripts read that the
//! reading run did not make itself, each with its hash, its size, the scripts that read it
//! and, where a recorded run wrote it, that run's script. It is one small JSON file,
//! `.zeff/data.json`, which a repository carries and every `zeff run` brings up to date, and
//! it holds no time, so that a run which reads the same files leaves it as it was.
//!
//! `zeff check` reads it: a file it lists that is not there is named (W0707), and a file that
//! is there and is not the file listed is named too (W0708). A clone with no data therefore
//! says what is missing, and checks each file as it is supplied.

use crate::fs::FileSystem;
use crate::project::Project;
use crate::result_schema::json::Json;
use crate::run_record::Record;
use std::path::Path;
use zeff_diagnostics::Diagnostic;

/// The manifest's file, from the project folder.
pub const FILE: &str = ".zeff/data.json";

/// The version of the manifest's form.
pub const VERSION: i64 = 1;

/// One file of data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataFile {
    /// A file of the project by its path from the project folder, a file of a data root by
    /// the path a script writes (`lfs:wages.parquet`): as the run record names it.
    pub path: String,
    /// `blake3:` and 64 hexadecimal digits: the bytes as the latest run that read it found
    /// them.
    pub hash: String,
    pub bytes: u64,
    /// The data root's name, for a file of one.
    pub root: Option<String>,
    /// The script of the recorded run that wrote the file, where one did: the file is then
    /// made by running that script, and is not one to be supplied.
    pub written_by: Option<String>,
    /// The scripts whose latest runs read the file, sorted.
    pub read_by: Vec<String>,
}

/// The manifest: its files in the order of their paths.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DataManifest {
    pub files: Vec<DataFile>,
}

impl DataManifest {
    /// The manifest a text holds; `None` for a text that is no manifest of this version.
    pub fn read(text: &str) -> Option<DataManifest> {
        let json = Json::parse(text)?;
        if json.get("zeff_data")?.as_int()? != VERSION {
            return None;
        }
        let files = json
            .get("files")?
            .as_array()?
            .iter()
            .map(|file| {
                let text = |name: &str| Some(file.get(name)?.as_str()?.to_string());
                let optional = |name: &str| match file.get(name)? {
                    Json::Null => Some(None),
                    other => Some(Some(other.as_str()?.to_string())),
                };
                Some(DataFile {
                    path: text("path")?,
                    hash: text("hash")?,
                    bytes: u64::try_from(file.get("bytes")?.as_int()?).ok()?,
                    root: optional("root")?,
                    written_by: optional("written_by")?,
                    read_by: file
                        .get("read_by")?
                        .as_array()?
                        .iter()
                        .map(|script| Some(script.as_str()?.to_string()))
                        .collect::<Option<Vec<String>>>()?,
                })
            })
            .collect::<Option<Vec<DataFile>>>()?;
        Some(DataManifest { files })
    }

    /// The manifest as its file holds it.
    pub fn text(&self) -> String {
        Json::object(vec![
            ("zeff_data", Json::int(VERSION)),
            (
                "files",
                Json::Array(
                    self.files
                        .iter()
                        .map(|file| {
                            Json::object(vec![
                                ("path", Json::text(&file.path)),
                                ("hash", Json::text(&file.hash)),
                                (
                                    "bytes",
                                    Json::int(i64::try_from(file.bytes).unwrap_or(i64::MAX)),
                                ),
                                ("root", Json::optional_text(file.root.as_deref())),
                                (
                                    "written_by",
                                    Json::optional_text(file.written_by.as_deref()),
                                ),
                                ("read_by", Json::texts(&file.read_by)),
                            ])
                        })
                        .collect(),
                ),
            ),
        ])
        .write()
    }

    /// The manifest of the project at `root`, and whether its file is there. A file that is
    /// missing, damaged or of another version is an empty manifest, written anew by the next
    /// run.
    pub fn load(fs: &dyn FileSystem, root: &Path) -> (DataManifest, Option<String>) {
        let text = fs.read_to_string(&root.join(FILE)).ok();
        let manifest = text
            .as_deref()
            .and_then(DataManifest::read)
            .unwrap_or_default();
        (manifest, text)
    }

    /// The file listed under `path`.
    pub fn file(&self, path: &str) -> Option<&DataFile> {
        self.files.iter().find(|file| file.path == path)
    }

    /// Bring the manifest up to date with the run `record`. Each file the run read and had
    /// not itself written is listed as the run found it, with the run's script among its
    /// readers. A run that ended well read every file its script reads, so its script is
    /// taken from the readers of every other file; a run that failed may have stopped before
    /// a read, and takes nothing away. A reader whose script is no longer in the project,
    /// by `there`, is taken away too, and a file left with no reader is no longer listed.
    pub fn after(&mut self, record: &Record, there: &dyn Fn(&str) -> bool) {
        let script = &record.script;
        let mut read: Vec<&str> = Vec::new();
        for file in &record.read {
            // A file this run wrote before reading it is one it made.
            if file
                .written_by
                .as_ref()
                .is_some_and(|(run, _)| *run == record.id || run.is_empty())
            {
                continue;
            }
            read.push(&file.path);
            let written_by = file.written_by.as_ref().map(|(_, script)| script.clone());
            match self.files.iter_mut().find(|kept| kept.path == file.path) {
                Some(kept) => {
                    kept.hash.clone_from(&file.hash);
                    kept.bytes = file.bytes;
                    kept.root.clone_from(&file.root);
                    kept.written_by = written_by;
                    if !kept.read_by.contains(script) {
                        kept.read_by.push(script.clone());
                    }
                }
                None => self.files.push(DataFile {
                    path: file.path.clone(),
                    hash: file.hash.clone(),
                    bytes: file.bytes,
                    root: file.root.clone(),
                    written_by,
                    read_by: vec![script.clone()],
                }),
            }
        }
        for kept in &mut self.files {
            if record.exit_code == 0 && !read.contains(&kept.path.as_str()) {
                kept.read_by.retain(|reader| reader != script);
            }
            kept.read_by.retain(|reader| there(reader));
            kept.read_by.sort();
            kept.read_by.dedup();
        }
        self.files.retain(|kept| !kept.read_by.is_empty());
        self.files.sort_by(|a, b| a.path.cmp(&b.path));
    }
}

/// Bring the manifest of `project` up to date with the run `record` and write it where it
/// has changed; whether it was written. A project whose runs have read no file has no
/// manifest until one does.
pub fn keep(fs: &dyn FileSystem, project: &Project, record: &Record) -> std::io::Result<bool> {
    let root = &project.root;
    let (mut manifest, kept) = DataManifest::load(fs, root);
    manifest.after(record, &|script| fs.is_file(&root.join(script)));
    let text = manifest.text();
    if kept.as_deref() == Some(text.as_str()) || (kept.is_none() && manifest.files.is_empty()) {
        return Ok(false);
    }
    crate::hashes::ensure_folder(fs, root, ".zeff")?;
    fs.replace(&root.join(FILE), text.as_bytes())?;
    Ok(true)
}

/// Scripts as a sentence names them: `a`, `a` and `b`, or `a`, `b` and `c`.
fn named(scripts: &[String]) -> String {
    let quoted: Vec<String> = scripts.iter().map(|script| format!("`{script}`")).collect();
    match quoted.as_slice() {
        [] => "no script".to_string(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// What to do about a file the manifest lists that is not there: run the script that writes
/// it, see to its data root, or put it in its place. `listed` says first that the manifest
/// lists the file and how large it is, for a message that has not said so.
pub fn missing_help(file: &DataFile, listed: bool) -> String {
    let lists = if listed && file.written_by.is_none() {
        format!(
            "the data manifest lists this file, {}: ",
            crate::budget::size_text(file.bytes)
        )
    } else {
        String::new()
    };
    let (path, hash) = (&file.path, begins(&file.hash));
    match (&file.written_by, &file.root) {
        (Some(script), _) => {
            format!("`{script}` writes this file. Run it first, with `zeff run {script}`")
        }
        (None, Some(root)) => format!(
            "{lists}the file belongs to the data root `{root}`. See that the root is declared on this machine and holds the file. `zeff check` then compares it with the hash the manifest holds, {hash}"
        ),
        (None, None) => format!(
            "{lists}put the file at `{path}`. `zeff check` then compares it with the hash the manifest holds, {hash}"
        ),
    }
}

/// The first digits of a hash, with its algorithm's name: enough to tell two files apart by
/// eye.
fn begins(hash: &str) -> String {
    let (name, digits) = hash.split_once(':').unwrap_or(("", hash));
    let shown: String = digits.chars().take(12).collect();
    if name.is_empty() {
        shown
    } else {
        format!("{name}:{shown}")
    }
}

/// The hash of the file at `path` as the manifest writes one, from the hashes the project
/// keeps where the file is as it was when it was hashed, and from its bytes otherwise.
/// Nothing is written: `zeff check` leaves the project as it finds it.
fn hash_now(
    fs: &dyn FileSystem,
    project: &Project,
    hashes: &crate::hashes::Hashes,
    path: &Path,
) -> Option<String> {
    let info = fs.metadata(path).ok()?;
    let name = project
        .known_as(fs, path)
        .unwrap_or_else(|| path.to_string_lossy().into_owned());
    let hash = match hashes.kept(&name, &info) {
        Some(hash) => hash,
        None => zeff_hash::hash_hex(&fs.map(path).ok()?),
    };
    Some(crate::run_record::named(&hash))
}

/// What `zeff check` says of the project's data, file by file in the manifest's order: a
/// file that is not there (W0707), and a file that is there and is not the file the manifest
/// lists (W0708). A project with no manifest says nothing.
pub fn warnings(fs: &dyn FileSystem, project: &Project) -> Vec<Diagnostic> {
    let (manifest, _) = DataManifest::load(fs, &project.root);
    if manifest.files.is_empty() {
        return Vec::new();
    }
    let hashes = crate::hashes::Hashes::load(fs, &project.root);
    let mut warnings = Vec::new();
    for file in &manifest.files {
        let path = &file.path;
        let readers = named(&file.read_by);
        let found = project
            .resolve_read(fs, path)
            .ok()
            .filter(|real| fs.is_file(real));
        let Some(real) = found else {
            let help = missing_help(file, false);
            warnings.push(
                Diagnostic::warning(
                    "W0707",
                    format!(
                        "`{path}` is missing: the data manifest lists it, {}, read by {readers}",
                        crate::budget::size_text(file.bytes)
                    ),
                )
                .help(help),
            );
            continue;
        };
        let Some(now) = hash_now(fs, project, &hashes, &real) else {
            continue;
        };
        if now != file.hash {
            let again = if file.read_by.len() == 1 {
                "run it again"
            } else {
                "run them again"
            };
            let help = match &file.written_by {
                Some(_) => format!(
                    "the file has changed since {readers} last read it: {again}, and the manifest follows"
                ),
                None => format!(
                    "the file has changed since {readers} last read it. If the change was meant, {again} and the manifest follows. In a copy of another's project, this is not the file their results rest on"
                ),
            };
            warnings.push(
                Diagnostic::warning(
                    "W0708",
                    format!(
                        "`{path}` is not the file the data manifest lists: its hash begins {}, and the manifest's begins {}",
                        begins(&now),
                        begins(&file.hash)
                    ),
                )
                .help(help),
            );
        }
    }
    warnings
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, readers: &[&str]) -> DataFile {
        DataFile {
            path: path.to_string(),
            hash: format!("blake3:{}", "ab".repeat(32)),
            bytes: 4_294_967_297,
            root: path.split_once(':').map(|(root, _)| root.to_string()),
            written_by: path
                .starts_with("output/")
                .then(|| "scripts/clean.zeff".to_string()),
            read_by: readers.iter().map(|reader| reader.to_string()).collect(),
        }
    }

    #[test]
    fn the_manifest_reads_back_as_it_was_written() {
        let manifest = DataManifest {
            files: vec![
                file("data/a \"b\".csv", &["scripts/main.zeff"]),
                file("lfs:wages.parquet", &["scripts/a.zeff", "scripts/b.zeff"]),
                file("output/clean.parquet", &["scripts/main.zeff"]),
            ],
        };
        assert_eq!(DataManifest::read(&manifest.text()), Some(manifest));
        let none = DataManifest::default();
        assert_eq!(DataManifest::read(&none.text()), Some(none));
        for bad in [
            "",
            "{}",
            "[1]",
            "{\"zeff_data\": 2, \"files\": []}",
            "{\"zeff_data\": 1, \"files\": [{\"path\": \"data/a.csv\"}]}",
            "<<<<<<< HEAD",
        ] {
            assert_eq!(DataManifest::read(bad), None, "{bad}");
        }
    }

    #[test]
    fn scripts_and_hashes_are_named_as_a_sentence_names_them() {
        let scripts =
            |names: &[&str]| -> Vec<String> { names.iter().map(|name| name.to_string()).collect() };
        assert_eq!(named(&scripts(&["a"])), "`a`");
        assert_eq!(named(&scripts(&["a", "b"])), "`a` and `b`");
        assert_eq!(named(&scripts(&["a", "b", "c"])), "`a`, `b` and `c`");
        assert_eq!(begins("blake3:0123456789abcdef0123"), "blake3:0123456789ab");
        assert_eq!(begins("0123456789abcdef"), "0123456789ab");
    }
}
