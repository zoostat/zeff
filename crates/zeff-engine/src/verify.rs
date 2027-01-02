//! Verifying a replication package: `zeff verify` (Engine and Project Specification, section
//! 2.1; open decisions #229, points 1 and 3, and #231, L10; release 0.11.0, step 34).
//!
//! A package is unpacked into a folder of its own, never into the folder it was given in, and
//! each script that has a record is run again from nothing, in the order the records give:
//! a script after every script that writes a file it reads. Each new run is compared with
//! the author's record of that script: how it ended, the text of the script, the files it
//! read and wrote by their hashes, the hash of each statement's result and of what it
//! printed, the seeds, the readings of the clock and the messages. The times are never
//! compared, nor the machine the engine was built for.
//!
//! Four verdicts (open decision #229, point 1): *identical*; *identical, external steps not
//! verified*, where a record lists steps made outside the engine; *partly verified, data not
//! available*, where a script reads a data root whose files are neither in the package nor
//! named with `--data`; and *differs*, with each difference in a sentence.
//!
//! The clock is given to a new run as the author's run read it, so a script that prints
//! today's date is compared on the date its author saw. A script that draws without setting
//! its seed cannot be run again to the same numbers, and is said to differ.

use crate::data_manifest;
use crate::fs::FileSystem;
use crate::project::{MANIFEST, Machine, OpenError, Project, script_files};
use crate::registry::{Bodies, ZeffBodies};
use crate::replication::{self, ROOTS, Recorded};
use crate::result_schema::json::Json;
use crate::run::{Replaying, RunOptions, run_script_in};
use crate::run_record::{self, Build, Record};
use crate::runs_diff::{Difference, Sides, differences_of};
use crate::runs_read::{self, Kept};
use std::io::Read;
use std::path::{Path, PathBuf};
use zeff_diagnostics::count;

/// What a verification found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Identical,
    ExternalNotVerified,
    PartlyVerified,
    Differs,
}

impl Verdict {
    /// The verdict's words, as the owner settled them (open decision #229).
    pub fn words(self) -> &'static str {
        match self {
            Verdict::Identical => "identical",
            Verdict::ExternalNotVerified => "identical, external steps not verified",
            Verdict::PartlyVerified => "partly verified, data not available",
            Verdict::Differs => "differs",
        }
    }

    /// 0 for *identical* and 1 for *differs*, as the specification has it; 5 and 6 for the
    /// two verdicts that are neither, so that a script can tell them apart. 2, 3 and 4 have
    /// their meanings already (section 3 of the Language Reference), and 4, an engine that
    /// is not installed, can end `zeff verify` too.
    pub fn exit_code(self) -> i32 {
        match self {
            Verdict::Identical => 0,
            Verdict::Differs => 1,
            Verdict::ExternalNotVerified => 5,
            Verdict::PartlyVerified => 6,
        }
    }
}

/// What became of one script of the package.
#[derive(Debug, Clone, PartialEq)]
pub enum Checked {
    /// Run again and compared with the author's record: what differs, and what was compared.
    Ran {
        differences: Vec<Difference>,
        results: usize,
        files: usize,
        messages: usize,
    },
    /// Not run, and why.
    NotRun { why: String },
}

/// A script of the package that has a record, with the author's run.
#[derive(Debug, Clone, PartialEq)]
pub struct Script {
    pub script: String,
    pub run: String,
    pub checked: Checked,
    /// What the user can do about a difference, where the engine knows: the seed to write
    /// in a script that drew with one the engine chose.
    pub advice: Vec<String>,
}

/// A verification.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub verdict: Verdict,
    /// The engine version the package pins, and the version that ran it.
    pub pinned: String,
    pub engine: String,
    /// The scripts, in the order they run.
    pub scripts: Vec<Script>,
    /// The scripts the package holds no record of, which are not verified.
    pub unrecorded: Vec<String>,
    /// The steps made outside the engine that the records list.
    pub external: usize,
    /// Whether a record came without the words of its messages (`--messages codes`).
    pub without_words: bool,
}

/// What `zeff verify` was asked.
#[derive(Debug, Clone)]
pub struct Asked<'a> {
    /// The package: a zip file, or a folder a package was unpacked into.
    pub source: &'a Path,
    /// The package as the user named it.
    pub shown: &'a str,
    /// A folder that is there and empty, for the package's files and the new runs. Nothing is
    /// written outside it.
    pub work: &'a Path,
    /// `--data <root>=<folder>`: the folder of a data root on this machine.
    pub data: &'a [(String, PathBuf)],
    /// `--engine`: run on this engine whatever version the package pins.
    pub any_engine: bool,
    pub build: Build,
}

/// The folder of the unpacked project in the working folder, and that of its data roots,
/// which may not lie inside a project (Z0720).
const PROJECT: &str = "project";
const DATA_ROOTS: &str = "roots";

const SIDES: Sides = Sides {
    first: "author's",
    second: "new",
    first_script: "the author's script",
    second_script: "the package's script",
};

/// Make `folder`, and the folders above it that are not there.
pub fn make_folders(fs: &dyn FileSystem, folder: &Path) -> std::io::Result<()> {
    if fs.is_dir(folder) {
        return Ok(());
    }
    if let Some(parent) = folder.parent() {
        make_folders(fs, parent)?;
    }
    fs.ensure_dir(folder)
}

/// Where the entry `name` of a package goes: under the project, or under the data roots.
/// `None` for a name that would leave both.
fn place(name: &str, project: &Path, roots: &Path) -> Option<PathBuf> {
    if !replication::can_be_named(name) {
        return None;
    }
    let (under, rest) = match name
        .strip_prefix(ROOTS)
        .and_then(|rest| rest.strip_prefix('/'))
    {
        Some(rest) => (roots, rest),
        None => (project, name),
    };
    let mut path = under.to_path_buf();
    for part in rest.split('/') {
        path.push(part);
    }
    Some(path)
}

fn put(fs: &dyn FileSystem, to: &Path, bytes: &[u8], name: &str) -> Result<(), String> {
    let made = match to.parent() {
        Some(parent) => make_folders(fs, parent),
        None => Ok(()),
    };
    made.and_then(|()| fs.write(to, bytes))
        .map_err(|error| format!("cannot unpack `{name}`: {error}"))
}

/// The most a file of a package may unpack to: what one file of a zip archive of 32 bits
/// holds, the archive that `zeff export replication` writes. A file that says it unpacks to
/// more was written by no engine, and the package is refused before anything is unpacked.
pub const FILE_CEILING: u64 = u32::MAX as u64;

/// The bytes of a file of a package that are in memory at a time while it is unpacked.
const AT_A_TIME: usize = 1 << 16;

/// Unpack the archive `source` under `project` and `roots`. An entry whose name would leave
/// them, that is there twice, or that says it unpacks to more than `limit` bytes stops the
/// unpacking before a file is written. A file is written as it is unpacked, so that a
/// package never asks for the memory of its largest file. The engine's limit is
/// [`FILE_CEILING`]. The function and its limit are public for the fuzz target of the
/// unpacking, which gives a small one (release 0.11.0, step 66).
pub fn unpack_archive(
    fs: &dyn FileSystem,
    source: &Path,
    shown: &str,
    project: &Path,
    roots: &Path,
    limit: u64,
) -> Result<(), String> {
    let not_one =
        || format!("`{shown}` is not a replication package: it cannot be read as a zip archive");
    let bytes = fs
        .map(source)
        .map_err(|error| format!("cannot read `{shown}`: {error}"))?;
    let mut archive =
        zip::ZipArchive::new(std::io::Cursor::new(&bytes[..])).map_err(|_| not_one())?;
    let mut names: Vec<String> = Vec::new();
    for raw in archive.file_names_raw() {
        match std::str::from_utf8(raw) {
            Ok(name) => names.push(name.to_string()),
            Err(_) => {
                return Err(format!(
                    "`{shown}` holds a file whose name is not written in UTF-8, as a replication package writes every name"
                ));
            }
        }
    }
    // Every name is looked at before any file is written.
    let mut files: Vec<(&String, PathBuf)> = Vec::new();
    for name in &names {
        // A folder is an entry of its own in archives made by other programs.
        let file = name.strip_suffix('/');
        let Some(to) = place(file.unwrap_or(name), project, roots) else {
            return Err(format!(
                "`{shown}` holds a file named `{name}`, which would be written outside the folder the package is unpacked into. Nothing was run"
            ));
        };
        if file.is_none() {
            files.push((name, to));
        }
    }
    let mut sorted: Vec<&String> = files.iter().map(|(name, _)| *name).collect();
    sorted.sort();
    if let Some(twice) = sorted.windows(2).find(|pair| pair[0] == pair[1]) {
        return Err(format!(
            "`{shown}` holds two files named `{}`. Nothing was run",
            twice[0]
        ));
    }
    // The size the archive gives for each file, which the reader of the archive never
    // unpacks past.
    for (name, _) in &files {
        let size = archive
            .by_name_with_options(name, Default::default())
            .map_err(|_| not_one())?
            .size();
        if size > limit {
            return Err(format!(
                "`{shown}` holds a file named `{name}` that says it unpacks to {} bytes. A file of a replication package unpacks to {} bytes at most. Nothing was run",
                count(size),
                count(limit)
            ));
        }
    }
    let mut buffer = vec![0u8; AT_A_TIME];
    for (name, to) in files {
        let mut entry = archive
            .by_name_with_options(name, Default::default())
            .map_err(|_| not_one())?;
        if let Some(parent) = to.parent() {
            make_folders(fs, parent).map_err(|error| format!("cannot unpack `{name}`: {error}"))?;
        }
        // Whether the archive failed, and not the writing.
        let mut damaged = false;
        let written = fs.replace_with(&to, &mut |out| {
            loop {
                match entry.read(&mut buffer) {
                    Ok(0) => return Ok(()),
                    Ok(read) => out.write_all(&buffer[..read])?,
                    Err(error) => {
                        damaged = true;
                        return Err(error);
                    }
                }
            }
        });
        written.map_err(|error| match damaged {
            true => format!("`{shown}` is damaged: `{name}` cannot be read from it"),
            false => format!("cannot unpack `{name}`: {error}"),
        })?;
    }
    Ok(())
}

/// Copy what a package holds from the folder `source`: every file but those the engine
/// keeps for itself under `.zeff/`, of which the records, the data manifest and the copied
/// data roots are taken.
fn unpack_folder(
    fs: &dyn FileSystem,
    source: &Path,
    project: &Path,
    roots: &Path,
) -> Result<(), String> {
    fn walk(
        fs: &dyn FileSystem,
        folder: &Path,
        name: &str,
        found: &mut Vec<String>,
    ) -> std::io::Result<()> {
        let mut entries = fs.list(folder)?;
        entries.sort();
        for entry in entries {
            let path = folder.join(&entry);
            let named = if name.is_empty() {
                entry.clone()
            } else {
                format!("{name}/{entry}")
            };
            if fs.is_dir(&path) {
                walk(fs, &path, &named, found)?;
            } else {
                found.push(named);
            }
        }
        Ok(())
    }
    let mut found = Vec::new();
    walk(fs, source, "", &mut found).map_err(|error| format!("cannot read the folder: {error}"))?;
    let record = format!("/{}", run_record::FILE);
    for name in found {
        let ours = match name.strip_prefix(".zeff/") {
            None => true,
            Some(rest) => {
                name == data_manifest::FILE
                    || rest.starts_with("roots/")
                    || (rest.starts_with("runs/") && rest.ends_with(&record))
            }
        };
        if !ours {
            continue;
        }
        let Some(to) = place(&name, project, roots) else {
            return Err(format!(
                "the folder holds a file named `{name}`, which a package cannot name. Nothing was run"
            ));
        };
        let mut from = source.to_path_buf();
        for part in name.split('/') {
            from.push(part);
        }
        let bytes = fs
            .map(&from)
            .map_err(|error| format!("cannot read `{name}`: {error}"))?;
        put(fs, &to, &bytes, &name)?;
    }
    Ok(())
}

/// The scripts in the order they run: a script after every script whose record wrote a file
/// its own record read, and among those free to run the first of `recorded`, which has the
/// scripts the project lists in their order and then the rest by name. `Err` with the
/// scripts of a circle.
fn in_order(recorded: Vec<Recorded>) -> Result<Vec<Recorded>, Vec<String>> {
    let mut waiting = recorded;
    for at in 0..waiting.len() {
        let mut after: Vec<(String, String)> = Vec::new();
        for read in &waiting[at].record.read {
            for (other, writer) in waiting.iter().enumerate() {
                let writes = writer
                    .record
                    .wrote
                    .iter()
                    .any(|wrote| wrote.path == read.path);
                if other != at
                    && writes
                    && !after.iter().any(|(script, _)| *script == writer.script)
                {
                    after.push((writer.script.clone(), read.path.clone()));
                }
            }
        }
        waiting[at].after = after;
    }
    let mut ordered: Vec<Recorded> = Vec::new();
    while !waiting.is_empty() {
        let free = waiting.iter().position(|kept| {
            kept.after
                .iter()
                .all(|(writer, _)| ordered.iter().any(|done| done.script == *writer))
        });
        match free {
            Some(at) => ordered.push(waiting.remove(at)),
            None => return Err(waiting.into_iter().map(|kept| kept.script).collect()),
        }
    }
    Ok(ordered)
}

/// `record` as two runs on two days and two machines are compared: a message that names a
/// run by its day and time (W0704) without them, and a reading of the clock (W0703) said
/// the same whether the clock was read or the author's reading was given again.
fn comparable(record: &Record) -> Record {
    let mut plain = record.clone();
    for message in &mut plain.messages {
        match message.code.as_str() {
            "W0704" => {
                if let Some(at) = message.message.rfind("` on ") {
                    message.message.truncate(at + 1);
                }
            }
            "W0703" => {
                message.message = message.message.replacen(
                    "() took the recorded value: ",
                    "() read the clock: ",
                    1,
                );
            }
            _ => {}
        }
    }
    plain
}

fn external_steps(record: &Record) -> usize {
    record
        .reserved
        .iter()
        .find(|(name, _)| name == "external")
        .and_then(|(_, steps)| steps.as_array())
        .map_or(0, <[Json]>::len)
}

/// Verify the package `asked` names; or why it cannot be verified at all.
pub fn verify(fs: &dyn FileSystem, asked: &Asked<'_>) -> Result<Report, Vec<String>> {
    let registry = crate::registry::registry()
        .map_err(|_| vec!["the engine's own functions could not be read".to_string()])?;
    verify_with(
        fs,
        asked,
        registry,
        crate::registry::bodies(),
        crate::registry::zeff_bodies(),
    )
}

/// [`verify`] with the functions the scripts may call given, which a test gives with its
/// own among them.
pub fn verify_with(
    fs: &dyn FileSystem,
    asked: &Asked<'_>,
    registry: &zeff_registry::Registry,
    bodies: &Bodies,
    zeff: &ZeffBodies,
) -> Result<Report, Vec<String>> {
    let shown = asked.shown;
    let project_folder = asked.work.join(PROJECT);
    let roots_folder = asked.work.join(DATA_ROOTS);
    let one = |reason: String| vec![reason];
    if fs.is_dir(asked.source) {
        unpack_folder(fs, asked.source, &project_folder, &roots_folder).map_err(one)?;
    } else if fs.is_file(asked.source) {
        unpack_archive(
            fs,
            asked.source,
            shown,
            &project_folder,
            &roots_folder,
            FILE_CEILING,
        )
        .map_err(one)?;
    } else {
        return Err(one(format!(
            "`{shown}` is not there: name a replication package, as `zeff export replication` writes one, or the folder one was unpacked into"
        )));
    }
    if !fs.is_file(&project_folder.join(MANIFEST)) {
        return Err(one(format!(
            "`{shown}` is not a replication package: it holds no `{MANIFEST}`"
        )));
    }
    let mut project = match Project::open(fs, &project_folder) {
        Ok(project) => project,
        Err(OpenError::Invalid { diagnostics, .. }) => {
            let why = diagnostics
                .iter()
                .next()
                .map_or("it is not a project file", |first| first.message.as_str())
                .to_string();
            return Err(one(format!(
                "the `{MANIFEST}` of `{shown}` cannot be used: {why}"
            )));
        }
        Err(_) => {
            return Err(one(format!("the `{MANIFEST}` of `{shown}` cannot be read")));
        }
    };
    let pinned = project.manifest.zeff.clone();
    let engine = asked.build.version.clone();
    if pinned != engine && !asked.any_engine {
        return Err(one(format!(
            "`{shown}` is pinned to Zeff {pinned}, and this is Zeff {engine}. Verify it with Zeff {pinned}. To see whether its results stand on this engine, write `zeff verify {shown} --engine {engine}`"
        )));
    }
    // A data root's folder: the one named here, else the files the package brought. A root
    // with neither has no folder, whatever the project file says of the author's machine.
    let mut unknown: Vec<String> = Vec::new();
    for (name, _) in asked.data {
        if !project
            .manifest
            .data_roots
            .iter()
            .any(|root| root.name == *name)
        {
            unknown.push(format!(
                "`--data {name}=...` names a data root the package does not have. {}",
                match project.manifest.data_roots.len() {
                    0 => "Its project file names none".to_string(),
                    _ => format!(
                        "Its project file names {}",
                        project
                            .manifest
                            .data_roots
                            .iter()
                            .map(|root| format!("`{}`", root.name))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                }
            ));
        }
    }
    if !unknown.is_empty() {
        return Err(unknown);
    }
    let roots: Vec<(String, Result<String, String>)> = project
        .manifest
        .data_roots
        .iter()
        .map(|root| {
            let brought = roots_folder.join(&root.name);
            let folder = match asked.data.iter().find(|(name, _)| *name == root.name) {
                Some((_, folder)) => Ok(folder.to_string_lossy().into_owned()),
                None if fs.is_dir(&brought) => Ok(brought.to_string_lossy().into_owned()),
                None => Err(
                    "its files are not in the package, and no folder was named for it".to_string(),
                ),
            };
            (root.name.clone(), folder)
        })
        .collect();
    project.machine = Machine {
        home: None,
        zeff_home: None,
        roots,
    };
    let scripts = script_files(fs, &project, &["scripts"]).unwrap_or_default();
    // A record names its script, and a script that a record names and the package does not
    // hold is checked too, so that a script taken out of a package is missed.
    let mut named = scripts.clone();
    for run in runs_read::all(fs, &project.root) {
        if let Kept::Record(record) = &run.kept
            && record.asked.is_none()
            && !named.contains(&record.script)
        {
            named.push(record.script.clone());
        }
    }
    named.sort();
    let mut recorded = replication::latest(fs, &project.root, &named);
    // The order the package's `zeff.toml` lists, among the scripts free to run.
    replication::as_listed(&mut recorded, &project.manifest.run);
    if recorded.is_empty() {
        return Err(one(format!(
            "`{shown}` is not a replication package: it holds no record of a whole run of a script"
        )));
    }
    let unrecorded: Vec<String> = scripts
        .iter()
        .filter(|script| recorded.iter().all(|kept| kept.script != **script))
        .cloned()
        .collect();
    let ordered = in_order(recorded).map_err(|circle| {
        one(format!(
            "the records of `{shown}` have {} each reading a file another of them writes, in a circle, so no order runs them from nothing",
            circle
                .iter()
                .map(|script| format!("`{script}`"))
                .collect::<Vec<_>>()
                .join(", ")
        ))
    })?;
    let mut report = Report {
        verdict: Verdict::Identical,
        pinned,
        engine,
        scripts: Vec::new(),
        unrecorded,
        external: ordered
            .iter()
            .map(|kept| external_steps(&kept.record))
            .sum(),
        without_words: ordered
            .iter()
            .any(|kept| replication::is_without_words(&kept.record)),
    };
    let mut not_run: Vec<String> = Vec::new();
    for kept in &ordered {
        let (script, author) = (&kept.script, &kept.record);
        // A file of a data root that is not here, and a file a script that was not run
        // would have written.
        let absent = author.read.iter().find_map(|read| {
            let root = read.root.as_ref()?;
            let here = project
                .resolve_read(fs, &read.path)
                .is_ok_and(|real| fs.is_file(&real));
            if here {
                return None;
            }
            Some(match project.machine.root(root) {
                Some(Ok(_)) => format!(
                    "it reads `{}`, which is not in the folder given for the data root `{root}`",
                    read.path
                ),
                _ => format!(
                    "it reads `{}`, and the files of the data root `{root}` are not here. With the files at hand, name their folder, as in `--data {root}=<folder>`",
                    read.path
                ),
            })
        });
        let waits = kept
            .after
            .iter()
            .find(|(writer, _)| not_run.contains(writer))
            .map(|(writer, file)| {
                format!("it reads `{file}`, which `{writer}` writes, and `{writer}` was not run")
            });
        if let Some(why) = absent.or(waits) {
            not_run.push(script.clone());
            report.scripts.push(Script {
                script: script.clone(),
                run: kept.run.clone(),
                checked: Checked::NotRun { why },
                advice: Vec::new(),
            });
            continue;
        }
        let counts = (
            author
                .statements
                .iter()
                .filter(|statement| statement.result.is_some())
                .count(),
            author.wrote.len(),
            author.messages.len(),
        );
        let differences = match fs.read_to_string(&project.root.join(script)) {
            Err(_) => vec![Difference::said(
                "script",
                "The script is not in the package.".to_string(),
            )],
            Ok(text) => {
                let options = RunOptions {
                    width: author.options.width,
                    deny_warnings: author.options.deny_warnings,
                    memory: author.options.memory,
                    hash_results: true,
                    result_keys: true,
                    fresh: true,
                    replay: Some(Replaying {
                        run: Some(kept.run.clone()),
                        readings: author
                            .clock
                            .iter()
                            .map(|read| (read.function.clone(), read.value.clone()))
                            .collect(),
                    }),
                    ..RunOptions::default()
                };
                let outcome = run_script_in(
                    fs, &project, script, &text, &options, registry, bodies, zeff,
                );
                let (mut new, _) = Record::with_facts(
                    fs,
                    &project,
                    script,
                    &text,
                    &outcome,
                    &options,
                    asked.build.clone(),
                    registry,
                );
                // The new run is kept in the unpacked project as `zeff run` keeps one, so
                // that the next script finds the file this one wrote as its author's did.
                let _ = run_record::keep(fs, &project.root, &mut new);
                let _ = data_manifest::keep(fs, &project, &new);
                let (mut first, mut second) = (comparable(author), comparable(&new));
                if replication::is_without_words(author) {
                    first = replication::without_words(&first);
                    second = replication::without_words(&second);
                }
                differences_of(&first, &second, SIDES)
                    .into_iter()
                    .filter(|difference| difference.part != "engine")
                    .collect()
            }
        };
        // A seed the engine chose is another in each run, so such a script never gives its
        // numbers again as it is written (open decision #428).
        let advice = match author.seeds.iter().find(|seed| seed.chosen) {
            Some(seed) if !differences.is_empty() => vec![format!(
                "The author's run drew with a seed the engine chose, {}, and a new run is given another. With `seed({})` at the top of the script, and the script run and packaged again, every run draws the same",
                seed.seed, seed.seed
            )],
            _ => Vec::new(),
        };
        report.scripts.push(Script {
            script: script.clone(),
            run: kept.run.clone(),
            checked: Checked::Ran {
                differences,
                results: counts.0,
                files: counts.1,
                messages: counts.2,
            },
            advice,
        });
    }
    let differs = report.scripts.iter().any(|script| {
        matches!(&script.checked, Checked::Ran { differences, .. } if !differences.is_empty())
    });
    report.verdict = if differs {
        Verdict::Differs
    } else if !not_run.is_empty() {
        Verdict::PartlyVerified
    } else if report.external > 0 {
        Verdict::ExternalNotVerified
    } else {
        Verdict::Identical
    };
    Ok(report)
}

fn counted(n: usize, one: &str, many: &str) -> String {
    match n {
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    }
}

/// The report in words: the verdict on a line of its own, then the package, each script,
/// and what was not verified.
pub fn text(report: &Report, shown: &str) -> String {
    let mut said = format!("{}\n", report.verdict.words());
    said.push_str(&format!(
        "  package  {shown}, pinned to Zeff {}{}\n",
        report.pinned,
        if report.engine == report.pinned {
            String::new()
        } else {
            format!(", run here by Zeff {} (`--engine`)", report.engine)
        }
    ));
    for script in &report.scripts {
        match &script.checked {
            Checked::Ran {
                differences,
                results,
                files,
                messages,
            } if differences.is_empty() => said.push_str(&format!(
                "  same     {}: {}, {} and {}, as in the author's run {}\n",
                script.script,
                counted(*results, "result", "results"),
                counted(*files, "file written", "files written"),
                counted(*messages, "message", "messages"),
                script.run
            )),
            Checked::Ran { differences, .. } => {
                said.push_str(&format!(
                    "  differs  {}: the author's run {}, then the new run\n",
                    script.script, script.run
                ));
                for difference in differences {
                    said.push_str(&format!("    {}\n", difference.sentence));
                }
                for advice in &script.advice {
                    said.push_str(&format!("    {advice}.\n"));
                }
            }
            Checked::NotRun { why } => {
                said.push_str(&format!("  not run  {}: {why}\n", script.script));
            }
        }
    }
    for script in &report.unrecorded {
        said.push_str(&format!(
            "  not run  {script}: the package holds no record of a run of it\n"
        ));
    }
    if report.external > 0 {
        said.push_str(&format!(
            "  external {} made outside the engine, which no rerun verifies\n",
            counted(report.external, "step was", "steps were")
        ));
    }
    if report.without_words {
        said.push_str(
            "  words    the package's records leave out the words of some messages: those were compared by their codes and places\n",
        );
    }
    said
}

/// The report as data (open decision #229, point 3): each difference with its part, both
/// values and its sentence, as `zeff runs diff` gives one.
pub fn json(report: &Report, shown: &str) -> String {
    let scripts = report
        .scripts
        .iter()
        .map(|script| {
            let mut members = vec![
                ("script", Json::text(&script.script)),
                ("run", Json::text(&script.run)),
            ];
            match &script.checked {
                Checked::Ran {
                    differences,
                    results,
                    files,
                    messages,
                } => {
                    members.push(("ran", Json::Bool(true)));
                    members.push(("results", Json::count(*results)));
                    members.push(("files_written", Json::count(*files)));
                    members.push(("messages", Json::count(*messages)));
                    members.push((
                        "differences",
                        Json::Array(differences.iter().map(Difference::json).collect()),
                    ));
                }
                Checked::NotRun { why } => {
                    members.push(("ran", Json::Bool(false)));
                    members.push(("why", Json::text(why)));
                }
            }
            members.push(("advice", Json::texts(&script.advice)));
            Json::object(members)
        })
        .collect();
    Json::object(vec![
        ("type", Json::text("verify")),
        ("package", Json::text(shown)),
        ("verdict", Json::text(report.verdict.words())),
        (
            "exit_code",
            Json::int(i64::from(report.verdict.exit_code())),
        ),
        ("pinned", Json::text(&report.pinned)),
        ("engine", Json::text(&report.engine)),
        ("scripts", Json::Array(scripts)),
        ("unrecorded", Json::texts(&report.unrecorded)),
        ("external_steps", Json::count(report.external)),
        ("without_words", Json::Bool(report.without_words)),
    ])
    .write()
}
