//! Packed files opened for `import` (Language Reference, section 6.1; open decisions #117 and
//! #415; release 0.11.0, step 23c). A file packed with gzip, and a zip archive of files that is
//! not a workbook, are known by their first bytes and unpacked before a reader is chosen. The
//! reader is then chosen by the name of the file inside: `wages.csv.gz` and a zip holding
//! `wages.csv` are read as CSV. A zip of several files is read one file at a time, the one that
//! `file:` names.

use crate::reader::{Kind, extension_of, format_named, kind_of_bytes};
use std::borrow::Cow;
use zeff_columns::packed::{self, PackError};
use zeff_diagnostics::{Diagnostic, Span, did_you_mean};

/// The most bytes a packed file unpacks to where the run has no memory budget: 2^32 − 1, about
/// 4.3 GB, the largest size a file packed with gzip records of itself and a zip archive of 32
/// bits holds.
pub const CEILING: u64 = u32::MAX as u64;

const GZIP: &str = "a gzip-compressed file";
const ZIP: &str = "a zip archive";
const AS_WORKBOOK: &str = "read as a workbook, by its name or by `format:`";

/// How a file was packed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Packing {
    Gzip,
    /// A zip archive, and the name of the file read from it.
    Zip(String),
}

/// A file as a reader is given it: the name the reader is chosen by, the bytes, unpacked where
/// they were packed, and how they were packed.
#[derive(Debug)]
pub struct Opened<'a> {
    pub name: String,
    pub bytes: Cow<'a, [u8]>,
    pub packing: Option<Packing>,
}

/// Why a file was not opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unpack {
    /// `file:` was given for a file that is not a zip archive: what the file is, where its
    /// first bytes say.
    NotAnArchive(Option<&'static str>),
    /// A zip archive of several files, and no `file:`: their names.
    Several(Vec<String>),
    /// A zip archive with no file in it.
    Empty,
    /// `file:` names no file of the archive: the name given, and the archive's files.
    NoSuchFile { wanted: String, held: Vec<String> },
    /// The unpacking failed: what the packed file is, the file of the archive where there is
    /// one, and why.
    Failed {
        what: &'static str,
        member: Option<String>,
        error: PackError,
    },
    /// The file inside is packed too: its name, and what it is.
    Nested { inner: String, what: &'static str },
    /// A workbook whose parts unpack past the limit, as its own directory says: the file of
    /// the archive where the workbook is inside one.
    Workbook { member: Option<String> },
}

/// Whether a file's first bytes say it is a zip archive of files: neither a workbook nor a
/// document, which are zip archives too.
fn is_archive(bytes: &[u8]) -> bool {
    matches!(kind_of_bytes(bytes), Some(Kind::Other { what: ZIP, .. }))
}

/// The name a file packed with gzip had before it was packed: `wages.csv` for `wages.csv.gz`
/// and for `wages.csv.gzip`. A name without the extension is kept, so that the first bytes of
/// the content choose its reader.
fn unpacked_name(path: &str) -> String {
    let lower = path.to_ascii_lowercase();
    for extension in [".gz", ".gzip"] {
        if lower.ends_with(extension) && path.len() > extension.len() {
            return path[..path.len() - extension.len()].to_string();
        }
    }
    path.to_string()
}

/// The content of a file unpacked is not packed again: a file packed twice, as a tar archive
/// packed with gzip, is refused by name.
fn not_nested(inner: &str, bytes: &[u8]) -> Result<(), Unpack> {
    let what = if packed::is_gzip(bytes) {
        Some(GZIP)
    } else {
        match kind_of_bytes(bytes) {
            Some(Kind::Other {
                packed: true, what, ..
            }) => Some(what),
            _ => None,
        }
    };
    match what {
        Some(what) => Err(Unpack::Nested {
            inner: inner.to_string(),
            what,
        }),
        None => Ok(()),
    }
}

/// Whether `format:`, or else the extension, names a workbook, which is a zip archive too: one
/// whose names are lost, as a workbook cut short, goes to the workbook's reader, which says what
/// is wrong with it.
fn names_a_workbook(path: &str, given: Option<&str>) -> bool {
    let named = match given {
        Some(word) => format_named(word),
        None => extension_of(path).and_then(|e| format_named(&e)),
    };
    named.is_some_and(|format| matches!(format.name, "xlsx" | "ods"))
}

/// Refuses a workbook whose parts unpack to more than `limit` bytes (release 0.11.0, step
/// 66). A workbook of Excel or OpenDocument is a zip archive of parts, which its reader
/// unpacks as it reads them, so the limit of a packed file is the limit of a workbook too: a
/// workbook of a megabyte can hold a sheet of a gigabyte. The sizes are the ones the
/// workbook's directory gives, and the engine's zip reader unpacks no part past the size
/// given for it, so nothing is unpacked to learn them. The parts counted are the ones a
/// reader opens: the XML parts, their relationships and the binary parts of a `.xlsb`
/// workbook, and not the pictures and other files a workbook keeps beside them. Bytes that
/// are no zip archive, and an archive whose directory cannot be read, are left to the
/// reader, which says what is wrong with them.
fn workbook_within(bytes: &[u8], limit: u64, member: Option<&str>) -> Result<(), Unpack> {
    if !bytes.starts_with(b"PK\x03\x04") {
        return Ok(());
    }
    let Ok(parts) = packed::members(bytes) else {
        return Ok(());
    };
    let read = |name: &str| {
        let name = name.to_ascii_lowercase();
        [".xml", ".rels", ".bin"]
            .iter()
            .any(|ending| name.ends_with(ending))
    };
    let unpacked = parts
        .iter()
        .filter(|part| read(&part.name))
        .fold(0u64, |sum, part| sum.saturating_add(part.size));
    if unpacked > limit {
        return Err(Unpack::Workbook {
            member: member.map(str::to_owned),
        });
    }
    Ok(())
}

/// The file at `path`, whose bytes are `bytes`, opened for its reader: unpacked where it is
/// packed with gzip or is a zip archive of files, with `given` the format `format:` names,
/// `member` the file of the archive that `file:` names, and `limit` the most bytes it may
/// unpack to ([`CEILING`] where `None`).
pub fn open<'a>(
    path: &str,
    bytes: &'a [u8],
    given: Option<&str>,
    member: Option<&str>,
    limit: Option<u64>,
) -> Result<Opened<'a>, Unpack> {
    let limit = limit.unwrap_or(CEILING);
    if packed::is_gzip(bytes) {
        if member.is_some() {
            return Err(Unpack::NotAnArchive(Some(GZIP)));
        }
        let content = packed::gunzip(bytes, limit).map_err(|error| Unpack::Failed {
            what: GZIP,
            member: None,
            error,
        })?;
        let name = unpacked_name(path);
        not_nested(name.rsplit('/').next().unwrap_or(&name), &content)?;
        workbook_within(&content, limit, None)?;
        return Ok(Opened {
            name,
            bytes: Cow::Owned(content),
            packing: Some(Packing::Gzip),
        });
    }
    if is_archive(bytes) && !names_a_workbook(path, given) {
        let files = packed::members(bytes).map_err(|error| Unpack::Failed {
            what: ZIP,
            member: None,
            error,
        })?;
        let names = || files.iter().map(|m| m.name.clone()).collect::<Vec<_>>();
        let chosen = match member {
            None => match files.as_slice() {
                [] => return Err(Unpack::Empty),
                [one] => one,
                _ => return Err(Unpack::Several(names())),
            },
            // The name as the archive holds it, or the name of a file in one of its folders,
            // where no other file of the archive has that name.
            Some(wanted) => {
                let exact = files.iter().find(|m| m.name == wanted);
                let mut in_folder = files
                    .iter()
                    .filter(|m| m.name.rsplit('/').next() == Some(wanted));
                match (exact, in_folder.next(), in_folder.next()) {
                    (Some(m), _, _) | (None, Some(m), None) => m,
                    _ => {
                        return Err(Unpack::NoSuchFile {
                            wanted: wanted.to_string(),
                            held: names(),
                        });
                    }
                }
            }
        };
        let content =
            packed::unzip(bytes, chosen.index, limit).map_err(|error| Unpack::Failed {
                what: ZIP,
                member: Some(chosen.name.clone()),
                error,
            })?;
        not_nested(&chosen.name, &content)?;
        workbook_within(&content, limit, Some(&chosen.name))?;
        return Ok(Opened {
            name: chosen.name.clone(),
            bytes: Cow::Owned(content),
            packing: Some(Packing::Zip(chosen.name.clone())),
        });
    }
    if member.is_some() {
        return Err(not_an_archive(path, bytes, given));
    }
    workbook_within(bytes, limit, None)?;
    Ok(Opened {
        name: path.to_string(),
        bytes: Cow::Borrowed(bytes),
        packing: None,
    })
}

/// The files of the zip archive at `path`, whose bytes are `bytes`, for a `file:` that names
/// several of them by a pattern (open decision #421, point 7). A file that is no zip archive
/// of files is refused as [`open`] refuses it for a `file:` that names one.
pub(crate) fn members_of(
    path: &str,
    bytes: &[u8],
    given: Option<&str>,
) -> Result<Vec<packed::Member>, Unpack> {
    if is_archive(bytes) && !names_a_workbook(path, given) {
        return packed::members(bytes).map_err(|error| Unpack::Failed {
            what: ZIP,
            member: None,
            error,
        });
    }
    Err(not_an_archive(path, bytes, given))
}

/// What a file is that `file:` cannot look into. A zip archive that its name or `format:`
/// calls a workbook is read as one, and is said to be.
fn not_an_archive(path: &str, bytes: &[u8], given: Option<&str>) -> Unpack {
    Unpack::NotAnArchive(if is_archive(bytes) && names_a_workbook(path, given) {
        Some(AS_WORKBOOK)
    } else {
        kind_of_bytes(bytes).map(|k| k.what())
    })
}

/// A number of bytes as a message prints it: `842 B`, `2.1 kB`, `3.0 MB`, `1.5 GB`, as the
/// messages of the memory budget print it.
pub(crate) fn size_text(bytes: u64) -> String {
    if bytes < 1000 {
        format!("{bytes} B")
    } else if bytes < 1_000_000 {
        format!("{:.1} kB", bytes as f64 / 1e3)
    } else if bytes < 1_000_000_000 {
        format!("{:.1} MB", bytes as f64 / 1e6)
    } else {
        format!("{:.1} GB", bytes as f64 / 1e9)
    }
}

/// The names of an archive's files as a message lists them: each in backticks, the first
/// twelve, then how many more.
pub(crate) fn listed(names: &[String]) -> String {
    const SHOWN: usize = 12;
    let shown: Vec<String> = names.iter().take(SHOWN).map(|n| format!("`{n}`")).collect();
    let mut text = match shown.as_slice() {
        [one] => one.clone(),
        [rest @ .., last] if names.len() <= SHOWN => format!("{} and {last}", rest.join(", ")),
        _ => shown.join(", "),
    };
    if names.len() > SHOWN {
        text.push_str(&format!(", and {} more", names.len() - SHOWN));
    }
    text
}

impl Unpack {
    /// The message, for the file `path` named at `path_span`, with `file:` written at
    /// `file_span` where it was, in the script `script`; `limit` is the most the run lets a
    /// packed file unpack to, where it has a memory budget.
    pub fn diagnostic(
        &self,
        path: &str,
        path_span: Span,
        file_span: Option<Span>,
        script: &str,
        limit: Option<u64>,
    ) -> Diagnostic {
        let at_file = file_span.unwrap_or(path_span);
        let d = match self {
            Unpack::NotAnArchive(what) => Diagnostic::error(
                "Z0401",
                match what {
                    Some(what) => format!(
                        "`file:` names a file inside a zip archive, and `{path}` is {what}"
                    ),
                    None => format!(
                        "`file:` names a file inside a zip archive, and `{path}` is not one"
                    ),
                },
            )
            .primary(at_file, "not a zip archive of files")
            .help(match *what {
                Some(GZIP) => {
                    "leave `file:` out. A gzip-compressed file holds one file, which is read without it"
                }
                Some("an Excel workbook" | "an OpenDocument spreadsheet") => {
                    "leave `file:` out, and choose a sheet with `sheet:`"
                }
                _ => "leave `file:` out",
            }),
            Unpack::Several(names) => Diagnostic::error(
                "Z0612",
                format!(
                    "`{path}` is a zip archive of {} files, and `import` reads one at a time",
                    names.len()
                ),
            )
            .primary(path_span, "several files")
            .help(format!(
                "name the one to read with `file:`, as in `file: \"{}\"`. The archive holds {}",
                names[0],
                listed(names)
            )),
            Unpack::Empty => Diagnostic::error(
                "Z0612",
                format!("`{path}` is a zip archive that holds no file"),
            )
            .primary(path_span, "an empty archive")
            .help("put the data file in the archive, or import the data file itself"),
            Unpack::NoSuchFile { wanted, held } => {
                let near = did_you_mean(wanted, held.iter().map(String::as_str));
                Diagnostic::error("Z0401", format!("`{path}` holds no file `{wanted}`"))
                    .primary(at_file, "not in the archive")
                    .help(match (near, held.is_empty()) {
                        (_, true) => "the archive holds no file".to_string(),
                        (Some(near), false) => format!(
                            "did you mean `{near}`? The archive holds {}",
                            listed(held)
                        ),
                        (None, false) => format!("the archive holds {}", listed(held)),
                    })
            }
            Unpack::Failed {
                what,
                member,
                error,
            } => {
                let shown = match member {
                    Some(member) => format!("`{member}` in `{path}`"),
                    None => format!("`{path}`"),
                };
                match error {
                    PackError::PastLimit => match limit {
                        Some(limit) => Diagnostic::error(
                            "Z0704",
                            format!(
                                "{shown} unpacks to more than {}, a fifth of this run's memory budget of {}",
                                size_text(limit),
                                size_text(limit.saturating_mul(5))
                            ),
                        )
                        .primary(path_span, "unpacked past the limit")
                        .help("a file read as text may need five times its size while its columns are built. Raise the budget with `--memory` or with `memory =` in `zeff.toml`, or import a smaller file"),
                        None => Diagnostic::error(
                            "Z0612",
                            format!(
                                "{shown} unpacks to more than {}, the most `import` unpacks",
                                size_text(CEILING)
                            ),
                        )
                        .primary(path_span, "unpacked past the limit")
                        .help("unpack it, and import the file inside"),
                    },
                    PackError::Damaged(why) => {
                        let title = match member {
                            Some(_) => format!("{shown} {why}"),
                            None => format!("{shown} is {what} that {why}"),
                        };
                        Diagnostic::error("Z0612", title)
                            .primary(path_span, "damaged")
                            .help("the file was cut short or changed after it was packed. Copy it again from where it came, or import the file before it was packed")
                    }
                    PackError::Encrypted => {
                        Diagnostic::error("Z0612", format!("{shown} is encrypted"))
                            .primary(path_span, "a file with a password")
                            .help("unpack it with its password, and import the file inside")
                    }
                    PackError::OtherMethod => Diagnostic::error(
                        "Z0612",
                        format!("{shown} is packed by a method `import` does not unpack"),
                    )
                    .primary(path_span, "another method of packing")
                    .help("unpack it, and import the file inside. `import` unpacks deflate, the method zip archives most often use"),
                }
            }
            Unpack::Workbook { member } => {
                let shown = match member {
                    Some(member) => format!("`{member}` in `{path}`"),
                    None => format!("`{path}`"),
                };
                match limit {
                    Some(limit) => Diagnostic::error(
                        "Z0704",
                        format!(
                            "{shown} is a workbook whose parts unpack to more than {}, a fifth of this run's memory budget of {}",
                            size_text(limit),
                            size_text(limit.saturating_mul(5))
                        ),
                    )
                    .primary(path_span, "unpacks past the limit")
                    .help("a workbook is a packed file, and its sheets are unpacked to be read. Raise the budget with `--memory` or with `memory =` in `zeff.toml`, or save the sheet as a CSV file and import that"),
                    None => Diagnostic::error(
                        "Z0612",
                        format!(
                            "{shown} is a workbook whose parts unpack to more than {}, the most `import` unpacks",
                            size_text(CEILING)
                        ),
                    )
                    .primary(path_span, "unpacks past the limit")
                    .help("save the sheet as a CSV file, and import that"),
                }
            }
            Unpack::Nested { inner, what } => Diagnostic::error(
                "Z0612",
                format!("`{inner}` inside `{path}` is {what}, a packed file inside a packed one"),
            )
            .primary(path_span, "packed twice")
            .help("unpack both, and import the file inside"),
        };
        d.in_file(script)
    }
}
