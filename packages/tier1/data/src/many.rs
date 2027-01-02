//! Several files read by one `import` (open decision #421; Language Reference, section 6.1).
//!
//! The path of an `import` names one file, or several: a pattern, with `*` and `?` in the
//! name of the file, matched in one folder and read in the order of the names; or a list of
//! paths, read in its own order. Each file is read as one file is, by the reader its name or
//! its first bytes choose, so the formats may differ. The frames are stacked with their
//! variables matched by name, under a first variable `file` that holds each row's file.
//!
//! - A variable that some files lack is `NA` in the rows of those files, and a note names
//!   them.
//! - Whole numbers and decimals stack as decimals. A variable read as any other two types is
//!   refused, naming the files of each (Z0609), and is never turned into text silently. A
//!   file in which the variable holds no value at all takes the type of the others: nothing
//!   of it is converted.
//! - A variable's label is that of the first file that gives one, with a note where two
//!   files differ. Value labels are put together, and one code labelled in two ways is
//!   refused (Z0609).
//! - One call reads at most 1,000 files unless `max_files:` says otherwise (Z0704).
//! - `file:` of a zip archive takes a pattern in the same way: the files of the archive that
//!   it names are stacked under the same rules, each known in `file` by the archive's path and
//!   its own (`data/2025.zip/jan.csv`).

use crate::import::{FILE as FILE_OPTION, FORMAT, FileRead, MAX_FILES, import_file};
use crate::reader::{Reader, import_params, not_taken, readers};
use zeff_columns::{Column, ColumnType, MetadataKey, Table, Value as Cell};
use zeff_core::runtime::{Args, CallContext, Fail, fail};
use zeff_core::value::{Frame, Value};
use zeff_diagnostics::{Diagnostic, count};

/// The most files one call reads where `max_files:` is not given.
pub(crate) const LIMIT: usize = 1_000;
/// The most files, variables or notes that a message lists before it counts the rest.
const SHOWN: usize = 20;
/// The variable that holds each row's file.
const FILE: &str = "file";

/// What the path of an `import` names.
pub(crate) enum Named {
    One(String),
    Many(Files),
}

/// The files of one call, in the order they are read.
pub(crate) struct Files {
    /// Each file as the stack names it: its path, and for a file of a zip archive the
    /// archive's path and the file's own in it, joined by `/` (`data/2025.zip/jan.csv`).
    pub paths: Vec<String>,
    /// The pattern the path of the call is, or none for a list or for one archive.
    pub pattern: Option<String>,
    /// The lock files of an open workbook that the pattern matched and that are not read.
    pub passed: Vec<String>,
    /// Where `file:` is a pattern: the files of archives that it names.
    pub inside: Option<Inside>,
}

/// The files of zip archives that a pattern in `file:` names.
pub(crate) struct Inside {
    /// The pattern of `file:`.
    pub pattern: String,
    /// The archives in words, as a message says where the pattern was matched: one archive
    /// in backticks, or the archives of a pattern or of a list.
    pub within: String,
    /// What the path of the call named, as the frame's source says it.
    pub asked: String,
    /// The archives in the order read, each with its bytes, which are read once.
    pub archives: Vec<(String, Vec<u8>)>,
    /// For each file of the stack, its archive by its place among them and its name there.
    pub of: Vec<(usize, String)>,
}

impl Files {
    /// The words that say what found the files, as in "one of the 3 files that ...": none
    /// for a list, whose files the script names itself.
    fn found_by(&self) -> Option<String> {
        match (&self.inside, &self.pattern) {
            (Some(inside), _) => Some(format!("`{}` matches in {}", inside.pattern, inside.within)),
            (None, Some(pattern)) => Some(format!("`{pattern}` matches")),
            (None, None) => None,
        }
    }

    /// The words that open the refusal of more files than the limit.
    fn counted(&self) -> String {
        let files = files_counted(self.paths.len());
        match (&self.inside, &self.pattern) {
            (Some(inside), _) => {
                format!("`{}` matches {files} in {}", inside.pattern, inside.within)
            }
            (None, Some(pattern)) => format!("`{pattern}` matches {files}"),
            (None, None) => format!("the list of paths names {files}"),
        }
    }

    /// What was asked for, as the frame's source says it.
    fn asked(&self) -> String {
        match (&self.inside, &self.pattern) {
            (Some(inside), _) => format!("{}, file: {}", inside.asked, inside.pattern),
            (None, Some(pattern)) => pattern.clone(),
            (None, None) => "a list of paths".to_string(),
        }
    }
}

/// Whether a file of an archive is named by the pattern of `file:`. A pattern with no `/` is
/// matched against the name of the file, in whichever folder of the archive it lies. A
/// pattern with one is matched against the whole path, folder by folder, and a `*` or a `?`
/// never stands for a `/`.
pub(crate) fn member_matches(pattern: &str, name: &str) -> bool {
    if !pattern.contains('/') {
        return matches(pattern, name.rsplit('/').next().unwrap_or(name));
    }
    let (wanted, parts): (Vec<&str>, Vec<&str>) =
        (pattern.split('/').collect(), name.split('/').collect());
    wanted.len() == parts.len()
        && wanted
            .iter()
            .zip(&parts)
            .all(|(pattern, part)| matches(pattern, part))
}

/// What the memory budget knows an archive by whose files are read by a pattern: no copy is
/// kept of the archive itself, so it is always judged as a file to be read.
const ARCHIVE: &str = "the files of an archive\n";

/// The most that files read together may take of a memory budget, as a part of it: each is
/// kept as text while its columns are built, which is at most five times its size (rule 1 of
/// the budget), and the frames of all stand while the stack is built beside them, which is
/// at most the columns once more, four times.
pub const PARTS_OF_BUDGET: u64 = 9;

/// Whether `name` is matched by `pattern`, in which `*` stands for any run of characters,
/// none among them, and `?` for one. Every other character stands for itself, letter for
/// letter. A name that begins with a dot is matched only by a pattern that begins with one.
pub(crate) fn matches(pattern: &str, name: &str) -> bool {
    (!name.starts_with('.') || pattern.starts_with('.')) && fits(pattern, name)
}

/// The same with no rule for a first dot.
fn fits(pattern: &str, name: &str) -> bool {
    let (pattern, name): (Vec<char>, Vec<char>) =
        (pattern.chars().collect(), name.chars().collect());
    // Where the last `*` stood and the place in the name it was tried at, to go back to.
    let (mut p, mut n) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while n < name.len() {
        if p < pattern.len() && (pattern[p] == '?' || pattern[p] == name[n]) && pattern[p] != '*' {
            p += 1;
            n += 1;
        } else if p < pattern.len() && pattern[p] == '*' {
            star = Some((p, n));
            p += 1;
        } else if let Some((at, tried)) = star {
            p = at + 1;
            n = tried + 1;
            star = Some((at, tried + 1));
        } else {
            return false;
        }
    }
    pattern[p..].iter().all(|c| *c == '*')
}

/// The last part of a path: what follows its last `/`, or the name of its data root.
fn last_part(path: &str) -> &str {
    path.rsplit(['/', ':']).next().unwrap_or(path)
}

fn files_counted(n: usize) -> String {
    format!(
        "{} {}",
        count(n as u64),
        if n == 1 { "file" } else { "files" }
    )
}

fn rows_counted(n: usize) -> String {
    format!(
        "{} {}",
        count(n as u64),
        if n == 1 { "row" } else { "rows" }
    )
}

/// `a`, `a` and `b`, or `a`, `b` and `c`, each in backticks; beyond `most`, the first of
/// them and a count of the rest.
fn listed(names: &[&str], most: usize) -> String {
    let quoted: Vec<String> = names.iter().take(most).map(|n| format!("`{n}`")).collect();
    let more = names.len().saturating_sub(most);
    match (quoted.as_slice(), more) {
        ([], _) => String::new(),
        ([one], 0) => one.clone(),
        ([first @ .., last], 0) => format!("{} and {last}", first.join(", ")),
        (all, more) => format!("{} and {} more", all.join(", "), count(more as u64)),
    }
}

/// What the path of the call names: one file, or the files of a pattern or of a list, with
/// the limit on their count kept.
pub(crate) fn named(ctx: &mut CallContext<'_>, args: &mut Args) -> Result<Named, Fail> {
    let span = ctx.span_of(0);
    let script = ctx.script;
    let refuse = |code: &str, message: String, label: &str, help: String| {
        fail(
            Diagnostic::error(code, message)
                .in_file(script)
                .primary(span, label)
                .help(help),
        )
    };
    let most = match args.get(MAX_FILES) {
        Some(Value::Int(n)) if *n >= 1 => Some(*n as usize),
        Some(Value::Int(n)) => {
            return Err(fail(
                Diagnostic::error("Z0401", format!("`max_files:` cannot be {n}"))
                    .in_file(ctx.script)
                    .primary(ctx.span_of(MAX_FILES), "a count of files")
                    .help("write the most files the call may read, 1 or more, as in `max_files: 5000`"),
            ));
        }
        _ => None,
    };
    // `file:` as a pattern names several files of each archive.
    let inside = match args.get(FILE_OPTION) {
        Some(Value::Str(member)) if is_pattern(member) => Some(member.clone()),
        _ => None,
    };
    let mut one_archive = false;
    let mut files = match args.take(0) {
        Some(Value::Str(path)) => {
            let name = last_part(&path);
            let folder = &path[..path.len() - name.len()];
            if folder.contains(['*', '?']) {
                return Err(refuse(
                    "Z0401",
                    format!("the pattern `{path}` has a `*` or a `?` in the name of a folder"),
                    "a pattern in a folder's name",
                    "a pattern stands in the name of the file, and is matched in one folder. Give the files of several folders as a list of paths".to_string(),
                ));
            }
            if !name.contains(['*', '?']) {
                if inside.is_none() {
                    if most.is_some() {
                        return Err(fail(
                            Diagnostic::error(
                                "Z0401",
                                "`max_files:` does not apply to an import of one file",
                            )
                            .in_file(ctx.script)
                            .primary(ctx.span_of(MAX_FILES), "a limit on several files")
                            .help("leave `max_files:` out. It raises the count of files that a pattern or a list of paths may name"),
                        ));
                    }
                    return Ok(Named::One(path));
                }
                // One archive, whose files `file:` names by a pattern.
                one_archive = true;
                Files {
                    paths: vec![path],
                    pattern: None,
                    passed: Vec::new(),
                    inside: None,
                }
            } else {
                // The folder is listed as a script may list it, and its files matched by name.
                let held = ctx
                .files
                .list(
                    folder.strip_suffix('/').unwrap_or(folder),
                    false,
                    span,
                    ctx.script,
                )
                .map_err(|mut failed| {
                    // The help of a listing speaks of a folder to list, and here a folder
                    // is named only as the place of the files.
                    if failed.code == "Z0715" {
                        failed.help = vec![format!(
                            "the pattern `{name}` is matched against the files of `{}`, and no such folder is there",
                            folder.strip_suffix('/').unwrap_or(folder)
                        )];
                    }
                    failed
                })?;
                let names: Vec<&str> = held
                    .iter()
                    .filter(|entry| !entry.folder)
                    .map(|entry| entry.path.as_str())
                    .collect();
                let (paths, passed) = matched(&names, name);
                // The files that the pattern matched when the script last ran, by the data
                // manifest, and that are not there now. A pattern reads what is there, so a
                // file that has gone would otherwise go unsaid.
                let gone: Vec<zeff_core::runtime::Needed> = ctx
                    .files
                    .needed_by(ctx.script)
                    .into_iter()
                    .filter(|needed| {
                        let theirs = last_part(&needed.path);
                        needed.path[..needed.path.len() - theirs.len()] == *folder
                            && matches(name, theirs)
                            && !names.contains(&needed.path.as_str())
                    })
                    .collect();
                if paths.is_empty() {
                    // What is nearest to the pattern among the files of the folder says why
                    // nothing was found: a lock file, a first dot, or the case of a letter.
                    let lower = name.to_lowercase();
                    let dotted: Vec<&str> = names
                        .iter()
                        .copied()
                        .filter(|found| fits(name, last_part(found)))
                        .collect();
                    let but_for_case: Vec<&str> = names
                        .iter()
                        .copied()
                        .filter(|found| matches(&lower, &last_part(found).to_lowercase()))
                        .collect();
                    let so_many = |found: &[&str]| {
                        if found.len() == 1 {
                            "1 file matches".to_string()
                        } else {
                            format!("{} match", files_counted(found.len()))
                        }
                    };
                    let help = if let Some(first) = passed.first() {
                        format!(
                            "`{first}` fits the pattern and is not read, since a name that begins with `~$` is the file Excel keeps beside a workbook that is open"
                        )
                    } else if let Some(first) = dotted.first() {
                        format!(
                            "{} the pattern but for a first dot, as `{first}` does. A name that begins with a dot is matched only by a pattern that begins with one",
                            so_many(&dotted)
                        )
                    } else if let Some(first) = but_for_case.first() {
                        format!(
                            "{} the pattern but for the case of letters, as `{first}` does. A pattern matches a name letter for letter",
                            so_many(&but_for_case)
                        )
                    } else {
                        match names.as_slice() {
                            [] => "the folder holds no file".to_string(),
                            [one] => {
                                format!(
                                    "the folder holds 1 file, `{one}`, and its name does not fit"
                                )
                            }
                            [first, ..] => format!(
                                "the folder holds {}, such as `{first}`, and none of them has such a name",
                                files_counted(names.len())
                            ),
                        }
                    };
                    let mut failed = refuse(
                        "Z0715",
                        format!("no file matches `{path}`"),
                        "a pattern that matches no file",
                        help,
                    );
                    if let Some(first) = gone.first() {
                        failed.help.push(format!(
                            "the data manifest lists {} that the pattern matched when `{}` last ran, {}. `zeff check` says of each what to do about it",
                            files_counted(gone.len()),
                            ctx.script,
                            if gone.len() == 1 {
                                format!("`{}`", first.path)
                            } else {
                                format!("such as `{}`", first.path)
                            }
                        ));
                    }
                    return Err(failed);
                }
                match gone.as_slice() {
                    [] => {}
                    [one] => ctx.message(
                        Diagnostic::warning(
                            "W0707",
                            format!(
                                "`{}` is missing: the data manifest lists it, {}, and `{path}` matched it when `{}` last ran",
                                one.path,
                                crate::packed::size_text(one.size),
                                ctx.script
                            ),
                        )
                        .in_file(ctx.script)
                        .primary(span, "a pattern that matches fewer files than before")
                        .help(one.help.clone())
                        .help("a pattern reads the files that are there, so the run goes on without this one"),
                    ),
                    several => {
                        let named: Vec<&str> = several.iter().map(|n| n.path.as_str()).collect();
                        ctx.message(
                            Diagnostic::warning(
                                "W0707",
                                format!(
                                    "{} that `{path}` matched when `{}` last ran are missing: {}",
                                    files_counted(several.len()),
                                    ctx.script,
                                    listed(&named, 3)
                                ),
                            )
                            .in_file(ctx.script)
                            .primary(span, "a pattern that matches fewer files than before")
                            .help("the data manifest lists each with its size and its hash, and `zeff check` names them one by one")
                            .help("a pattern reads the files that are there, so the run goes on without these"),
                        );
                    }
                }
                Files {
                    paths,
                    pattern: Some(path),
                    passed,
                    inside: None,
                }
            }
        }
        Some(list @ (Value::List(_) | Value::Column(_))) => {
            let mut paths: Vec<String> = Vec::new();
            let not_text = |what: String| {
                refuse(
                    "Z0401",
                    format!("the list of paths holds {what}"),
                    "not a path",
                    "write each file's path as text, as in `import([\"data/a.csv\", \"data/b.csv\"])`".to_string(),
                )
            };
            match &list {
                Value::List(items) => {
                    for item in items {
                        match item {
                            Value::Str(path) => paths.push(path.clone()),
                            Value::Na => return Err(not_text("an NA".to_string())),
                            other => {
                                return Err(not_text(format!(
                                    "a value of type {}",
                                    other.type_name()
                                )));
                            }
                        }
                    }
                }
                Value::Column(column) => {
                    for row in 0..column.len() {
                        match column.get(row) {
                            Some(Cell::Str(path)) | Some(Cell::Category(path)) => {
                                paths.push(path.to_string());
                            }
                            Some(Cell::Na) | None => return Err(not_text("an NA".to_string())),
                            Some(_) => {
                                return Err(not_text(format!(
                                    "values of type {}",
                                    column.ty().name()
                                )));
                            }
                        }
                    }
                }
                _ => {}
            }
            if paths.is_empty() {
                return Err(refuse(
                    "Z0401",
                    "the list of paths is empty".to_string(),
                    "no file to read",
                    "name at least one file, as in `import([\"data/a.csv\", \"data/b.csv\"])`"
                        .to_string(),
                ));
            }
            for (at, path) in paths.iter().enumerate() {
                if paths[..at].contains(path) {
                    return Err(refuse(
                        "Z0401",
                        format!("the list of paths names `{path}` twice"),
                        "one file twice",
                        "each file is read once. To stack a frame on itself, `append` it"
                            .to_string(),
                    ));
                }
                if last_part(path).contains(['*', '?']) {
                    return Err(refuse(
                        "Z0401",
                        format!("`{path}`, in the list of paths, is a pattern"),
                        "a pattern inside a list",
                        "a list names each file in full. Give the pattern by itself, as in `import(\"data/*.csv\")`".to_string(),
                    ));
                }
            }
            Files {
                paths,
                pattern: None,
                passed: Vec::new(),
                inside: None,
            }
        }
        _ => {
            return Err(fail(
                Diagnostic::error(
                    "Z9001",
                    "internal error: this is a bug in Zeff, not in your script (import was called without a path)",
                )
                .in_file(ctx.script)
                .primary(ctx.callee_span, "the call that failed"),
            ));
        }
    };
    let limit = most.unwrap_or(LIMIT);
    let too_many = |files: &Files| {
        refuse(
            "Z0704",
            format!(
                "{}, and this `import` reads at most {}",
                files.counted(),
                count(limit as u64)
            ),
            "more files than one call reads",
            format!(
                "`max_files: {}` lets the call read them all. The frames of all the files are in memory together",
                files.paths.len()
            ),
        )
    };
    if files.paths.len() > limit {
        return Err(too_many(&files));
    }
    // A pattern in `file:` names the files of each archive, in the order of their names
    // there. Each archive is read once, here, and its bytes serve every file of it.
    if let Some(pattern) = inside {
        let file_span = ctx.span_of(FILE_OPTION);
        let given = match args.get(FORMAT) {
            Some(Value::Str(word)) => Some(word.clone()),
            _ => None,
        };
        let budget = ctx.files.unpack_limit();
        let mut found = Inside {
            within: match (&files.pattern, one_archive) {
                (Some(pattern), _) => format!("the archives that `{pattern}` matches"),
                (None, true) => format!("`{}`", files.paths[0]),
                (None, false) => "the archives of the list".to_string(),
            },
            asked: match (&files.pattern, one_archive) {
                (Some(pattern), _) => pattern.clone(),
                (None, true) => files.paths[0].clone(),
                (None, false) => "a list of paths".to_string(),
            },
            pattern,
            archives: Vec::with_capacity(files.paths.len()),
            of: Vec::new(),
        };
        let mut shown: Vec<String> = Vec::new();
        let mut unpacked: u64 = 0;
        for (at, path) in files.paths.iter().enumerate() {
            // The archive is judged against the memory budget once, here, and not again
            // for each of its files.
            ctx.files.before_parse(path, ARCHIVE, false)?;
            let bytes = ctx.files.read(path, span, ctx.script)?;
            let mut members =
                crate::packed::members_of(path, &bytes, given.as_deref()).map_err(|unpack| {
                    fail(unpack.diagnostic(path, span, Some(file_span), ctx.script, budget))
                })?;
            members.sort_by(|a, b| a.name.cmp(&b.name));
            let before = shown.len();
            for member in members
                .iter()
                .filter(|member| member_matches(&found.pattern, &member.name))
            {
                shown.push(format!("{path}/{}", member.name));
                found.of.push((at, member.name.clone()));
                unpacked = unpacked.saturating_add(member.size);
            }
            if shown.len() == before {
                let names: Vec<String> = members.into_iter().map(|m| m.name).collect();
                return Err(fail(
                    Diagnostic::error(
                        "Z0715",
                        format!("no file in `{path}` matches `{}`", found.pattern),
                    )
                    .in_file(ctx.script)
                    .primary(file_span, "a pattern that matches no file of the archive")
                    .help(if names.is_empty() {
                        "the archive holds no file".to_string()
                    } else {
                        format!(
                            "the archive holds {}. A pattern matches a name letter for letter, and a name that begins with a dot only where the pattern begins with one",
                            crate::packed::listed(&names)
                        )
                    }),
                ));
            }
            found.archives.push((path.clone(), bytes));
        }
        files.paths = shown;
        files.inside = Some(found);
        if files.paths.len() > limit {
            return Err(too_many(&files));
        }
        // The files unpacked together stay under the memory budget, as one file unpacked
        // does (#415, #421 point 6).
        if let Some(fifth) = budget {
            let budget = fifth.saturating_mul(5);
            let room = budget / PARTS_OF_BUDGET;
            if unpacked > room {
                // Two sizes that print alike are given to the byte.
                let size_text = crate::packed::size_text;
                let (needed, allowed) = if size_text(unpacked) == size_text(room) {
                    (format!("{unpacked} bytes"), format!("{room} bytes"))
                } else {
                    (size_text(unpacked), size_text(room))
                };
                return Err(fail(
                    Diagnostic::error(
                        "Z0704",
                        format!(
                            "the {} that {} unpack to {needed} together, more than {allowed}, a ninth of this run's memory budget of {}",
                            files_counted(files.paths.len()),
                            files.found_by().unwrap_or_default(),
                            size_text(budget)
                        ),
                    )
                    .in_file(ctx.script)
                    .primary(file_span, "unpacked past the limit")
                    .help("files read together may need nine times their size, five while each is read and four more for the stack of their frames. Raise the budget with `--memory` or with `memory =` in `zeff.toml`, or name fewer files"),
                ));
            }
        }
    }
    Ok(Named::Many(files))
}

/// The reader that the note of an import names, where it names one: the words between
/// `read as` and the colon are the label of a format, or say how the text was delimited.
pub(crate) fn reader_said(note: &str) -> Option<&'static dyn Reader> {
    let label = note.split_once(" read as ")?.1.split(':').next()?;
    let delimited = label == "CSV" || label == "TSV" || label.starts_with("text delimited by ");
    readers().iter().copied().find(|reader| {
        let format = reader.format();
        if format.name == crate::reader::DELIMITED {
            delimited
        } else {
            !delimited
                && (label == format.label
                    || label
                        .strip_prefix(format.label)
                        .is_some_and(|rest| rest.starts_with([' ', ','])))
        }
    })
}

/// The format a note names, in its own words: `CSV`, `Excel`, `Stata`.
fn format_said(note: &str) -> &str {
    note.split_once(" read as ")
        .and_then(|(_, rest)| rest.split(':').next())
        .unwrap_or("a file")
}

/// The files among `names` that the pattern `name` matches, and the lock files of an open
/// workbook among them, which are passed over unless the pattern asks for such a name.
fn matched(names: &[&str], name: &str) -> (Vec<String>, Vec<String>) {
    let (mut paths, mut passed) = (Vec::new(), Vec::new());
    for found in names.iter().filter(|found| matches(name, last_part(found))) {
        // The file Excel keeps beside a workbook that is open is no workbook.
        if last_part(found).starts_with("~$") && !name.starts_with("~$") {
            passed.push(found.to_string());
        } else {
            paths.push(found.to_string());
        }
    }
    (paths, passed)
}

/// The files that the pattern `path` names as its folder stands, in the order they are read,
/// for a caller that only asks, as the memory budget does before the call. Nothing is
/// refused here: a pattern that cannot be matched names no file, and the call says why.
pub fn files_now(files: &dyn zeff_core::runtime::Files, path: &str) -> Vec<String> {
    let name = last_part(path);
    let folder = &path[..path.len() - name.len()];
    let Ok(held) = files.list(
        folder.strip_suffix('/').unwrap_or(folder),
        false,
        zeff_diagnostics::Span::new(0, 0),
        "",
    ) else {
        return Vec::new();
    };
    let names: Vec<&str> = held
        .iter()
        .filter(|entry| !entry.folder)
        .map(|entry| entry.path.as_str())
        .collect();
    matched(&names, name).0
}

/// Whether a path is a pattern and not the name of one file: it holds a `*` or a `?`. What
/// a pattern names is known only from the folder as it stands when the call runs.
pub fn is_pattern(path: &str) -> bool {
    path.contains(['*', '?'])
}

/// One code of a variable that two files label in two ways.
#[derive(Debug, PartialEq)]
struct TwoLabels {
    code: String,
    kept: String,
    /// The file that gave the label kept, by its place among the files.
    first: usize,
    other: String,
    at: usize,
}

/// A label kept, the file that gave it, the first other label, and its file.
type OtherLabel = (String, usize, String, usize);

/// What the files say of one variable beyond its values, each file's column in the order
/// read and `None` where a file lacks the variable. The label is that of the first file
/// that gives one, and the first file that labels the variable otherwise is told. The value
/// labels are those of every file, in the order first met, and so are the codes that stand
/// for a missing value. Of anything else, the word of the first file that says it is kept.
fn said_of(
    held: &[Option<&Column>],
) -> Result<(zeff_columns::Metadata, Option<OtherLabel>), TwoLabels> {
    let mut metadata = zeff_columns::Metadata::new();
    let mut label: Option<(&str, usize)> = None;
    let mut other_label: Option<OtherLabel> = None;
    let mut value_labels: Vec<(String, String, usize)> = Vec::new();
    let mut missing_codes: Vec<String> = Vec::new();
    for (at, column) in held.iter().enumerate() {
        let Some(column) = column else {
            continue;
        };
        let theirs = column.metadata();
        for (key, value) in theirs.iter() {
            match key {
                MetadataKey::Label => match label {
                    None => label = Some((value, at)),
                    Some((kept, first)) if kept != value && other_label.is_none() => {
                        other_label = Some((kept.to_string(), first, value.to_string(), at));
                    }
                    Some(_) => {}
                },
                MetadataKey::ValueLabels => {
                    for (code, text) in theirs.value_labels().unwrap_or_default() {
                        match value_labels.iter().find(|(kept, _, _)| *kept == code) {
                            None => value_labels.push((code, text, at)),
                            Some((_, kept, first)) if *kept != text => {
                                return Err(TwoLabels {
                                    code,
                                    kept: kept.clone(),
                                    first: *first,
                                    other: text,
                                    at,
                                });
                            }
                            Some(_) => {}
                        }
                    }
                }
                MetadataKey::MissingCodes => {
                    for code in zeff_columns::parse_json_strings(value).unwrap_or_default() {
                        if !missing_codes.contains(&code) {
                            missing_codes.push(code);
                        }
                    }
                }
                key => {
                    if metadata.get(key).is_none() {
                        metadata.set(key, value);
                    }
                }
            }
        }
    }
    if let Some((label, _)) = label {
        metadata.set(MetadataKey::Label, label);
    }
    if !value_labels.is_empty() {
        let pairs: Vec<(&str, &str)> = value_labels
            .iter()
            .map(|(code, text, _)| (code.as_str(), text.as_str()))
            .collect();
        metadata.set(
            MetadataKey::ValueLabels,
            zeff_columns::format_value_labels(&pairs),
        );
    }
    if !missing_codes.is_empty() {
        metadata.set(
            MetadataKey::MissingCodes,
            zeff_columns::format_json_strings(&missing_codes),
        );
    }
    Ok((metadata, other_label))
}

/// The files read one by one and stacked under the variable `file`.
pub(crate) fn stacked(ctx: &mut CallContext<'_>, files: Files, args: &Args) -> Result<Value, Fail> {
    let span = ctx.span_of(0);
    let script = ctx.script;
    let refuse = |code: &str, message: String, label: &str, help: String| {
        fail(
            Diagnostic::error(code, message)
                .in_file(script)
                .primary(span, label)
                .help(help),
        )
    };
    let mut reads: Vec<FileRead> = Vec::with_capacity(files.paths.len());
    let found_by = files.found_by();
    for (at, path) in files.paths.iter().enumerate() {
        let read = match &files.inside {
            // A file of an archive is read as `file:` with its name reads it.
            Some(inside) => {
                let (archive, member) = &inside.of[at];
                let (archive, bytes) = &inside.archives[*archive];
                let mut of_one = args.clone();
                of_one.values[FILE_OPTION] = Some(Value::Str(member.clone()));
                import_file(ctx, archive.clone(), &of_one, true, Some(bytes))
            }
            None => import_file(ctx, path.clone(), args, true, None),
        }
        .map_err(|mut failed| {
            // A file that the script does not name is said to be one the pattern found.
            if let Some(found_by) = &found_by {
                failed.help.push(format!(
                    "`{path}` is one of the {} that {found_by}",
                    files_counted(files.paths.len())
                ));
            }
            failed
        })?;
        reads.push(read);
    }
    let paths: Vec<&str> = files.paths.iter().map(String::as_str).collect();

    // An option that no file's reader takes was meant for none of them.
    for (at, param) in import_params().iter().enumerate().skip(3) {
        if args.get(at).is_none() || at == MAX_FILES {
            continue;
        }
        let taken = reads.iter().any(|read| {
            read.reader
                .is_none_or(|reader| not_taken(reader, param.name).is_none())
        });
        if !taken {
            let name = param.name;
            return Err(fail(
                Diagnostic::error(
                    "Z0401",
                    format!(
                        "`{name}:` applies to none of the {}",
                        files_counted(paths.len())
                    ),
                )
                .in_file(script)
                .primary(ctx.span_of(at), "an option for files of another format")
                .help(format!(
                    "leave `{name}:` out. An option that belongs to one format is applied to the files of that format, and no file here is of one that takes it"
                )),
            ));
        }
    }

    // The variable that says which file a row is from is the call's own.
    for (read, path) in reads.iter().zip(&paths) {
        if let Some(theirs) = read
            .table
            .names()
            .iter()
            .find(|name| name.eq_ignore_ascii_case(FILE))
        {
            return Err(refuse(
                "Z0605",
                format!(
                    "`{path}` has a variable called `{theirs}`, and `file` is the variable that says which file each row is from"
                ),
                "a file with a variable of that name",
                "rename the variable in the file, or read that file by itself, `rename` the variable and `append` the frame".to_string(),
            ));
        }
    }

    // The variables, in the order first met, and for each the files that have it.
    let mut names: Vec<String> = Vec::new();
    for read in &reads {
        for name in read.table.names() {
            if let Some(other) = names
                .iter()
                .find(|kept| *kept != name && kept.to_lowercase() == name.to_lowercase())
            {
                let first = reads
                    .iter()
                    .position(|r| r.table.column(other).is_some())
                    .unwrap_or(0);
                let second = reads
                    .iter()
                    .position(|r| r.table.column(name).is_some())
                    .unwrap_or(0);
                return Err(refuse(
                    "Z0605",
                    format!(
                        "`{other}` in `{}` and `{name}` in `{}` differ only in the case of their letters",
                        paths[first], paths[second]
                    ),
                    "two names that differ in case alone",
                    "variables are matched by name, letter for letter. `names: snake` writes the names of every file in small letters".to_string(),
                ));
            }
            if !names.contains(name) {
                names.push(name.clone());
            }
        }
    }
    let rows: Vec<usize> = reads.iter().map(|read| read.table.rows()).collect();
    let total: usize = rows.iter().sum();

    let mut columns: Vec<(String, Column)> = Vec::with_capacity(names.len() + 1);
    let mut file_values: Vec<Value> = Vec::with_capacity(total);
    for (path, n) in paths.iter().zip(&rows) {
        file_values.extend(std::iter::repeat_n(Value::Str(path.to_string()), *n));
    }
    let file_column = zeff_core::lift::collect_column(&file_values)
        .unwrap_or_else(|| Column::missing(ColumnType::Str, total));
    drop(file_values);
    // The frames of the files stand together while the stack is built beside them: their
    // variables once more, and `file`. The sizes are known now, so a stack that is past the
    // run's memory budget by itself is refused here and not found out by the machine.
    if let Some(fifth) = ctx.files.unpack_limit() {
        let budget = fifth.saturating_mul(5);
        let mut seen = std::collections::HashSet::new();
        let frames = reads.iter().fold(0u64, |sum, read| {
            sum.saturating_add(read.table.bytes_not_in(&mut seen) as u64)
        });
        let of_file = Table::new(vec![(FILE.to_string(), file_column.clone())])
            .map(|table| table.bytes_not_in(&mut std::collections::HashSet::new()) as u64)
            .unwrap_or(0);
        let stack = frames.saturating_add(of_file);
        if frames.saturating_add(stack) > budget {
            return Err(refuse(
                "Z0704",
                format!(
                    "the frames of the {} take {} of memory together and their stack {} more, with the variable `file`, and the memory budget of this run is {}",
                    files_counted(paths.len()),
                    crate::packed::size_text(frames),
                    crate::packed::size_text(stack),
                    crate::packed::size_text(budget)
                ),
                "not stacked",
                "the frames of all the files stand in memory while the stack is built beside them. Read fewer columns with `columns:`, name fewer files, or raise the budget with `--memory` or with `memory =` in `zeff.toml`".to_string(),
            ));
        }
    }
    columns.push((FILE.to_string(), file_column));

    let mut lacking: Vec<String> = Vec::new();
    let mut relabelled: Vec<String> = Vec::new();
    for name in &names {
        let held: Vec<Option<&Column>> = reads.iter().map(|read| read.table.column(name)).collect();
        // The files in which the variable has a value say its type. Where it has a value in
        // no file, there is nothing for two files to differ on, and the first file that has
        // the variable says it.
        let with_values: Vec<usize> = (0..held.len())
            .filter(|at| held[*at].is_some_and(|c| c.n_missing() < c.len()))
            .collect();
        let saying: Vec<usize> = if with_values.is_empty() {
            (0..held.len())
                .filter(|at| held[*at].is_some())
                .take(1)
                .collect()
        } else {
            with_values
        };
        let type_of = |at: usize| held[at].map(Column::ty).unwrap_or(ColumnType::Str);
        let mut ty = type_of(saying[0]);
        for at in &saying {
            let other = type_of(*at);
            let numbers = |t: ColumnType| matches!(t, ColumnType::Int | ColumnType::Float);
            if other == ty {
                continue;
            }
            if numbers(other) && numbers(ty) {
                ty = ColumnType::Float;
                continue;
            }
            // Each type with the files that read the variable as it, in the order met.
            let mut kinds: Vec<(ColumnType, Vec<&str>)> = Vec::new();
            for at in &saying {
                let t = type_of(*at);
                match kinds.iter_mut().find(|(kind, _)| *kind == t) {
                    Some((_, of)) => of.push(paths[*at]),
                    None => kinds.push((t, vec![paths[*at]])),
                }
            }
            let said: Vec<String> = kinds
                .iter()
                .map(|(kind, of)| format!("{} in {}", kind.name(), listed(of, 3)))
                .collect();
            return Err(refuse(
                "Z0609",
                format!("`{name}` is read as {}", said.join(" and as ")),
                "files that give one variable two types",
                format!(
                    "the rows of one variable have one type. Declare the type for the text files with `types:`, as in `types: {{{name}: Str}}`, or read the files of each type apart, convert one with `to` and `append` them"
                ),
            ));
        }
        // A file in which the variable holds no value gives rows of NA, whatever type its
        // reader guessed for a column with nothing in it.
        let parts: Vec<(Option<&Column>, usize)> = held
            .iter()
            .zip(&rows)
            .map(|(column, n)| {
                let fits = |c: &&Column| {
                    c.ty() == ty
                        || (matches!(c.ty(), ColumnType::Int | ColumnType::Float)
                            && ty == ColumnType::Float)
                };
                (column.filter(fits), *n)
            })
            .collect();
        let stacked = crate::reshape::stack(&parts, ty).ok_or_else(|| {
            refuse(
                "Z0609",
                format!(
                    "`{name}` is a column of {} in the files, and they do not hold the same kind of items",
                    ty.name()
                ),
                "a column of other items",
                "the rows of one column hold one kind of item, such as lists of whole numbers. Read the files apart and `drop` the column from one".to_string(),
            )
        })?;

        // What the files say of the variable beyond its values.
        let metadata = match said_of(&held) {
            Ok((metadata, other_label)) => {
                if let Some((kept, first, other, at)) = other_label {
                    relabelled.push(format!(
                        "`{name}` (\"{kept}\" in `{}`, \"{other}\" in `{}`)",
                        paths[first], paths[at]
                    ));
                }
                metadata
            }
            Err(TwoLabels {
                code,
                kept,
                first,
                other,
                at,
            }) => {
                return Err(refuse(
                    "Z0609",
                    format!(
                        "the value {code} of `{name}` is labelled \"{kept}\" in `{}` and \"{other}\" in `{}`",
                        paths[first], paths[at]
                    ),
                    "files that label one code in two ways",
                    "the codes of one variable mean one thing in every row. Read the files apart, make the codes of one agree with the other's, and `append` the frames".to_string(),
                ));
            }
        };
        columns.push((name.clone(), stacked.with_metadata(metadata)));

        // Which files lack the variable.
        let without: Vec<&str> = (0..held.len())
            .filter(|at| held[*at].is_none())
            .map(|at| paths[at])
            .collect();
        let with: Vec<&str> = (0..held.len())
            .filter(|at| held[*at].is_some())
            .map(|at| paths[at])
            .collect();
        if !without.is_empty() {
            lacking.push(if with.len() == 1 {
                format!("`{name}` is in `{}` alone", with[0])
            } else if without.len() <= 3 {
                format!("`{name}` is not in {}", listed(&without, 3))
            } else {
                format!(
                    "`{name}` is in {} of the {}",
                    count(with.len() as u64),
                    files_counted(paths.len())
                )
            });
        }
    }

    // What is said: the files with the format and the rows of each, what was passed over,
    // the variables that some files lack, the labels that differ, and what each reader said
    // of its own file, under the file's name.
    let each: Vec<String> = reads
        .iter()
        .zip(&paths)
        .zip(&rows)
        .take(SHOWN)
        .map(|((read, path), n)| {
            format!(
                "`{path}` ({}, {})",
                format_said(&read.note),
                rows_counted(*n)
            )
        })
        .collect();
    let mut note = format!(
        "{} stacked into {} × {} {}, the first of them `file`: {}",
        files_counted(paths.len()),
        rows_counted(total),
        count(columns.len() as u64),
        if columns.len() == 1 {
            "variable"
        } else {
            "variables"
        },
        each.join(", ")
    );
    if paths.len() > SHOWN {
        let rest: usize = rows[SHOWN..].iter().sum();
        let mut formats: Vec<(&str, usize)> = Vec::new();
        for read in &reads[SHOWN..] {
            let format = format_said(&read.note);
            match formats.iter_mut().find(|(kept, _)| *kept == format) {
                Some((_, n)) => *n += 1,
                None => formats.push((format, 1)),
            }
        }
        let of: Vec<String> = formats
            .iter()
            .map(|(format, n)| format!("{} {format}", count(*n as u64)))
            .collect();
        note.push_str(&format!(
            ", and {} more ({}, {})",
            count((paths.len() - SHOWN) as u64),
            of.join(", "),
            rows_counted(rest)
        ));
    }
    ctx.message(Diagnostic::plain_note(note));
    if !files.passed.is_empty() {
        let passed: Vec<&str> = files.passed.iter().map(String::as_str).collect();
        ctx.message(Diagnostic::plain_note(format!(
            "{} not read: a name that begins with `~$` is the file Excel keeps beside a workbook that is open",
            match passed.as_slice() {
                [one] => format!("`{one}` is"),
                many => format!("{} are", listed(many, 3)),
            }
        )));
    }
    if !lacking.is_empty() {
        let more = lacking.len().saturating_sub(SHOWN);
        lacking.truncate(SHOWN);
        ctx.message(Diagnostic::plain_note(format!(
            "a variable that a file lacks is NA in the rows of that file: {}{}",
            lacking.join(", "),
            if more == 0 {
                String::new()
            } else {
                format!(", and {} more", count(more as u64))
            }
        )));
    }
    if !relabelled.is_empty() {
        let more = relabelled.len().saturating_sub(3);
        let n = relabelled.len();
        relabelled.truncate(3);
        ctx.message(Diagnostic::plain_note(format!(
            "{} labelled otherwise in another file, and the label of the first file is kept: {}{}",
            if n == 1 {
                "1 variable is".to_string()
            } else {
                format!("{} variables are", count(n as u64))
            },
            relabelled.join(", "),
            if more == 0 {
                String::new()
            } else {
                format!(", and {} more", count(more as u64))
            }
        )));
    }
    let mut said = 0;
    let mut unsaid = 0;
    let mut sources: Vec<String> = Vec::with_capacity(reads.len());
    for (read, path) in reads.iter_mut().zip(&paths) {
        sources.push(read.table.metadata().source.clone().unwrap_or_default());
        for mut message in std::mem::take(&mut read.messages) {
            // A warning is always said. The notes of the first files are said, and the
            // rest counted.
            if message.severity == zeff_diagnostics::Severity::Note {
                if said >= SHOWN {
                    unsaid += 1;
                    continue;
                }
                said += 1;
            }
            message.message = format!("`{path}`, {}", message.message);
            ctx.message(message);
        }
    }
    if unsaid > 0 {
        ctx.message(Diagnostic::plain_note(format!(
            "{} more {} of the files {} not shown. A file read by itself says all of its own",
            count(unsaid as u64),
            if unsaid == 1 { "note" } else { "notes" },
            if unsaid == 1 { "is" } else { "are" },
        )));
    }

    // The frame is known by the files it was made of: what was asked for, how many files
    // answered, and one hash of what each was.
    let source = format!(
        "{}, {} {}",
        files.asked(),
        files_counted(paths.len()),
        zeff_hash::labelled(sources.join("\n").as_bytes())
    );
    // A panel that every file declares alike is the panel of the stack, as `append` keeps
    // one that both frames declare. Declared otherwise, or in some files only, it is
    // dropped, and said.
    let mut metadata = zeff_columns::FrameMetadata::default();
    let declared: Vec<Option<&(String, String)>> = reads
        .iter()
        .map(|read| read.table.metadata().panel.as_ref())
        .collect();
    if let Some(first) = declared.iter().position(Option::is_some) {
        let panel = declared[first];
        match declared.iter().position(|other| *other != panel) {
            None => metadata.panel = panel.cloned(),
            Some(other) => {
                let (unit, time) = panel.expect("a file that declares a panel");
                ctx.message(Diagnostic::plain_note(format!(
                    "the panel declaration `{unit} × {time}` of `{}` dropped: `{}` has no such declaration",
                    paths[first], paths[other]
                )));
            }
        }
    }
    drop(reads);
    let table = Table::new(columns).map_err(|e| {
        fail(
            Diagnostic::error(
                "Z9001",
                format!("internal error: this is a bug in Zeff, not in your script ({e})"),
            )
            .in_file(script)
            .primary(ctx.callee_span, "the call that failed"),
        )
    })?;
    Ok(Value::Frame(Frame::new(
        table.with_metadata(metadata).with_source(&source),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pattern_matches_a_name_letter_for_letter() {
        for (pattern, name, is) in [
            ("*.csv", "jan.csv", true),
            ("*.csv", ".csv", false),
            (".*", ".csv", true),
            ("*.csv", "jan.CSV", false),
            ("*.csv", "jan.csv.gz", false),
            ("*", "anything", true),
            ("*", "", true),
            ("?", "", false),
            ("sales_????.csv", "sales_2025.csv", true),
            ("sales_????.csv", "sales_25.csv", false),
            ("sales_*_q?.*", "sales_north_east_q3.xlsx", true),
            ("a*b*c", "aXbXbXc", true),
            ("a*b*c", "aXbXbX", false),
            ("**", "x", true),
            ("*é?", "café1", true),
            ("ja[n].csv", "jan.csv", false),
            ("ja[n].csv", "ja[n].csv", true),
            ("jan.csv", "jan.csv", true),
            ("jan*.csv", "jan.csv", true),
            ("*jan.csv*", "jan.csv", true),
            ("j*n.csv", "jn.csv", true),
            ("?an.csv", "an.csv", false),
            ("jan.csv", "jan.csvx", false),
        ] {
            assert_eq!(matches(pattern, name), is, "{pattern} on {name}");
        }
    }

    #[test]
    fn what_the_files_say_of_a_variable_is_put_together() {
        let plain = Column::missing(ColumnType::Int, 2);
        let with = |entries: &[(MetadataKey, &str)]| {
            entries.iter().fold(plain.clone(), |column, (key, value)| {
                column.with_entry(*key, *value)
            })
        };
        let labels = |pairs: &[(&str, &str)]| zeff_columns::format_value_labels(pairs);
        let codes = |codes: &[&str]| zeff_columns::format_json_strings(codes);
        let first = with(&[
            (
                MetadataKey::ValueLabels,
                &labels(&[("1", "yes"), ("0", "no")]),
            ),
            (MetadataKey::MissingCodes, &codes(&["998", "-1"])),
            (MetadataKey::Measure, "nominal"),
        ]);
        let second = with(&[
            (MetadataKey::Label, "Answer"),
            (
                MetadataKey::ValueLabels,
                &labels(&[("9", "refused"), ("1", "yes")]),
            ),
            (MetadataKey::MissingCodes, &codes(&["999", "-1"])),
            (MetadataKey::Measure, "ordinal"),
            (MetadataKey::Unit, "answers"),
        ]);
        let third = with(&[(MetadataKey::Label, "The answer given")]);
        let fourth = with(&[(MetadataKey::Label, "Reply")]);
        let (said, other) = said_of(&[
            Some(&plain),
            Some(&first),
            None,
            Some(&second),
            Some(&third),
            Some(&fourth),
        ])
        .unwrap();
        // The label of the first file that gives one, and the first other label with the
        // place of its file.
        assert_eq!(said.get(MetadataKey::Label), Some("Answer"));
        assert_eq!(
            other,
            Some(("Answer".to_string(), 3, "The answer given".to_string(), 4))
        );
        // The value labels and the missing codes of every file, in the order first met.
        assert_eq!(
            said.value_labels().unwrap(),
            [
                ("1".to_string(), "yes".to_string()),
                ("0".to_string(), "no".to_string()),
                ("9".to_string(), "refused".to_string())
            ]
        );
        assert_eq!(
            zeff_columns::parse_json_strings(said.get(MetadataKey::MissingCodes).unwrap()).unwrap(),
            ["998", "-1", "999"]
        );
        // Of anything else the first word said, whichever file says it.
        assert_eq!(said.get(MetadataKey::Measure), Some("nominal"));
        assert_eq!(said.get(MetadataKey::Unit), Some("answers"));
        // Files that say nothing give a variable of which nothing is said.
        let (said, other) = said_of(&[Some(&plain), None, Some(&plain)]).unwrap();
        assert_eq!(said.iter().count(), 0);
        assert_eq!(other, None);
        // One code with two labels is told with the place of each file.
        let clash = with(&[(
            MetadataKey::ValueLabels,
            &labels(&[("0", "no"), ("1", "agree")]),
        )]);
        assert_eq!(
            said_of(&[None, Some(&first), Some(&plain), Some(&clash)]).unwrap_err(),
            TwoLabels {
                code: "1".to_string(),
                kept: "yes".to_string(),
                first: 1,
                other: "agree".to_string(),
                at: 3
            }
        );
    }

    #[test]
    fn a_pattern_matches_a_file_of_an_archive_by_name_or_by_its_whole_path() {
        for (pattern, name, fits) in [
            // With no `/`, the name alone, in any folder.
            ("*.csv", "jan.csv", true),
            ("*.csv", "2025/jan.csv", true),
            ("*.csv", "a/b/jan.csv", true),
            ("jan.*", "2025/jan.csv", true),
            ("*.csv", "2025/jan.txt", false),
            ("2025*", "2025/jan.csv", false),
            ("*", "2025/jan.csv", true),
            // A first dot, in the name and in a folder.
            ("*.csv", ".jan.csv", false),
            ("*.csv", "2025/.jan.csv", false),
            (".*", "2025/.jan.csv", true),
            // With a `/`, the whole path, folder by folder.
            ("2025/*.csv", "2025/jan.csv", true),
            ("2025/*.csv", "jan.csv", false),
            ("2025/*.csv", "2025/q1/jan.csv", false),
            ("*/*.csv", "2025/jan.csv", true),
            ("*/*.csv", "jan.csv", false),
            ("*/*.csv", "a/b/jan.csv", false),
            ("20??/jan.csv", "2025/jan.csv", true),
            ("20??/jan.csv", "20/25/jan.csv", false),
            ("*/jan.csv", ".old/jan.csv", false),
            (".*/jan.csv", ".old/jan.csv", true),
            ("a/*/c.csv", "a/b/c.csv", true),
            ("a/*/c.csv", "a/c.csv", false),
            ("2025/*", "2025/q1/jan.csv", false),
            ("*/*", "a/b/c.csv", false),
            ("*/*", "a/c.csv", true),
            ("/*.csv", "jan.csv", false),
            ("*.csv/", "jan.csv", false),
        ] {
            assert_eq!(member_matches(pattern, name), fits, "{pattern} {name}");
        }
    }

    #[test]
    fn names_are_listed_as_a_sentence_lists_them() {
        assert_eq!(listed(&["a"], 3), "`a`");
        assert_eq!(listed(&["a", "b"], 3), "`a` and `b`");
        assert_eq!(listed(&["a", "b", "c"], 3), "`a`, `b` and `c`");
        assert_eq!(
            listed(&["a", "b", "c", "d", "e"], 3),
            "`a`, `b`, `c` and 2 more"
        );
    }
}
