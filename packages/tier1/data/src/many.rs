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

use crate::import::{FileRead, MAX_FILES, import_file};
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
    pub paths: Vec<String>,
    /// The pattern they were found by, or none for a list.
    pub pattern: Option<String>,
    /// The lock files of an open workbook that the pattern matched and that are not read.
    pub passed: Vec<String>,
}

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
    let refuse = |code: &str, message: String, label: &str, help: String| {
        fail(
            Diagnostic::error(code, message)
                .in_file(ctx.script)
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
    let files = match args.take(0) {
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
            let (mut paths, mut passed) = (Vec::new(), Vec::new());
            for found in names.iter().filter(|found| matches(name, last_part(found))) {
                // The file Excel keeps beside a workbook that is open is no workbook.
                if last_part(found).starts_with("~$") && !name.starts_with("~$") {
                    passed.push(found.to_string());
                } else {
                    paths.push(found.to_string());
                }
            }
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
                            format!("the folder holds 1 file, `{one}`, and its name does not fit")
                        }
                        [first, ..] => format!(
                            "the folder holds {}, such as `{first}`, and none of them has such a name",
                            files_counted(names.len())
                        ),
                    }
                };
                return Err(refuse(
                    "Z0715",
                    format!("no file matches `{path}`"),
                    "a pattern that matches no file",
                    help,
                ));
            }
            Files {
                paths,
                pattern: Some(path),
                passed,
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
    if files.paths.len() > limit {
        let named = match &files.pattern {
            Some(pattern) => format!("`{pattern}` matches"),
            None => "the list of paths names".to_string(),
        };
        return Err(refuse(
            "Z0704",
            format!(
                "{named} {}, and this `import` reads at most {}",
                files_counted(files.paths.len()),
                count(limit as u64)
            ),
            "more files than one call reads",
            format!(
                "`max_files: {}` lets the call read them all. The frames of all the files are in memory together",
                files.paths.len()
            ),
        ));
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
    for path in &files.paths {
        let read = import_file(ctx, path.clone(), args, true).map_err(|mut failed| {
            // A file that the script does not name is said to be one the pattern found.
            if let Some(pattern) = &files.pattern {
                failed.help.push(format!(
                    "`{path}` is one of the {} that `{pattern}` matches",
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
        files.pattern.as_deref().unwrap_or("a list of paths"),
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
