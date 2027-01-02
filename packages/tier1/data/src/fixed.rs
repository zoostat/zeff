//! Fixed-width text in `import` (Language Reference, section 6.1; release 0.11.0, step 23b;
//! open decision #414): `.fwf`, and any text file read with `widths:` or `positions:`.
//!
//! Each line is a row, and each field stands at the same characters of every line: `widths:`
//! gives their widths in turn, a negative width passing over that many characters, and
//! `positions:` gives the first and last character of each, counted from 1. `names:` names the
//! fields, `v1`, `v2`, … otherwise. The fields are cut from each line and read by the rules of
//! delimited text: the spaces around a value are taken off, an empty field, `NA` and `.` are
//! missing, and each variable's type is guessed from the first 1,000 rows. A line too short for
//! a field leaves it empty; text past the last field is not read, and a note counts the lines
//! that hold some. Characters are counted, not bytes, so that a field of `é` is one wide.

use crate::csv::{CsvError, CsvOptions, decode, read_cut};
use crate::reader::{FileRead, FileSchema, Format, OptionSpec, Place, ReadOptions, Reader};
use crate::reader::{Sniff, format, kind_of_bytes};
use zeff_diagnostics::{Diagnostic, count};

/// The reader of fixed-width text.
pub struct FixedWidth;

/// Of the cleaning options, fixed-width text takes them all.
const CLEANING: &[&str] = &["encoding", "na_values", "types", "names", "thousands"];

impl Reader for FixedWidth {
    fn format(&self) -> &'static Format {
        format("fwf").expect("fixed-width text is a format of the table")
    }

    fn sniff(&self, extension: Option<&str>, bytes: &[u8]) -> Sniff {
        if kind_of_bytes(bytes).is_some() {
            Sniff::No
        } else if extension.is_some_and(|e| self.format().extensions.contains(&e)) {
            Sniff::Yes
        } else {
            Sniff::No
        }
    }

    fn options(&self) -> &'static [OptionSpec] {
        const OWN: &[OptionSpec] = &[
            OptionSpec::with_default("skip", "Int", "0"),
            OptionSpec::new("widths", "List"),
            OptionSpec::new("positions", "List"),
        ];
        OWN
    }

    fn cleaning(&self) -> &'static [&'static str] {
        CLEANING
    }

    fn schema(
        &self,
        bytes: &[u8],
        options: &ReadOptions,
        place: &Place<'_>,
    ) -> Result<FileSchema, Box<Diagnostic>> {
        let (cut, header_line, _) = cut(bytes, options, place)?;
        let read = read_cut(cut.as_bytes(), &text_options(options), false, header_line)
            .map_err(|e| Box::new(e.diagnostic(place.path, place.span, place.file)))?;
        Ok(FileSchema {
            columns: read
                .schema
                .names
                .into_iter()
                .zip(read.schema.types)
                .collect(),
            messages: read.messages,
        })
    }

    fn read(
        &self,
        bytes: &[u8],
        options: &ReadOptions,
        place: &Place<'_>,
    ) -> Result<FileRead, Box<Diagnostic>> {
        let (cut, header_line, facts) = cut(bytes, options, place)?;
        let read = read_cut(cut.as_bytes(), &text_options(options), true, header_line)
            .map_err(|e| Box::new(e.diagnostic(place.path, place.span, place.file)))?;
        let mut messages = facts.notes();
        messages.extend(read.messages);
        messages.extend(crate::reader::read_all_the_same(bytes, options));
        let rows = read.table.rows();
        let cols = read.table.n_cols();
        Ok(FileRead {
            note: format!(
                "{} read as fixed-width text: {} {} × {} {}, the fields cut at the {} given, types guessed. Fixed-width text carries no labels, value labels or categories",
                place.path,
                count(rows as u64),
                if rows == 1 { "row" } else { "rows" },
                count(cols as u64),
                if cols == 1 { "variable" } else { "variables" },
                if options.fixed.positions.is_some() {
                    "positions"
                } else {
                    "widths"
                },
            ),
            table: read.table,
            messages,
            engine: None,
        })
    }
}

/// The options of delimited text the cut file is read with: commas, quotes and a header, as
/// the cut writes them, and the cleaning options of the call.
fn text_options(options: &ReadOptions) -> CsvOptions {
    CsvOptions {
        delim: Some(b','),
        header: true,
        skip: 0,
        quote: Some(b'"'),
        encoding: None,
        ..options.text.clone()
    }
}

/// What the cut met, for the notes of `import`.
#[derive(Debug, Default)]
struct Facts {
    /// The lines with text past the last field, and the first of them.
    beyond: usize,
    first_beyond: usize,
    /// The character after the last field, counted from 1.
    last: usize,
    /// A byte-order mark taken off.
    bom: bool,
    /// The Ctrl-Z characters that end a file of DOS, passed over.
    dos_end: usize,
}

impl Facts {
    fn notes(&self) -> Vec<Diagnostic> {
        let mut notes = Vec::new();
        if self.bom {
            notes.push(Diagnostic::plain_note(
                "a byte-order mark at the start of the file was removed",
            ));
        }
        if self.dos_end > 0 {
            notes.push(crate::csv::dos_end_note(self.dos_end));
        }
        if self.beyond > 0 {
            notes.push(Diagnostic::plain_note(format!(
                "{} {} text past the last field, from character {}, which is not read. The first is line {}",
                count(self.beyond as u64),
                if self.beyond == 1 { "line holds" } else { "lines hold" },
                count(self.last as u64),
                count(self.first_beyond as u64),
            )));
        }
        notes
    }
}

/// The fields of the call, each as its first character and the one after its last, counted
/// from 0.
fn fields(options: &ReadOptions) -> Option<Vec<(usize, usize)>> {
    let fixed = &options.fixed;
    if let Some(positions) = &fixed.positions {
        return Some(
            positions
                .iter()
                .map(|&(first, last)| (first - 1, last))
                .collect(),
        );
    }
    let widths = fixed.widths.as_ref()?;
    let mut at = 0usize;
    let mut fields = Vec::new();
    for &width in widths {
        let wide = width.unsigned_abs() as usize;
        if width > 0 {
            fields.push((at, at + wide));
        }
        at += wide;
    }
    Some(fields)
}

/// A field as delimited text writes it: in quotes where it holds a comma or a quote.
fn quoted(field: &str, out: &mut String) {
    if field.contains([',', '"']) {
        out.push('"');
        out.push_str(&field.replace('"', "\"\""));
        out.push('"');
    } else {
        out.push_str(field);
    }
}

/// The file cut into delimited text: a header of the names, then a line for each line of the
/// file after those skipped, a blank line for a blank one. With it, the line of the file the
/// header stands for.
fn cut(
    bytes: &[u8],
    options: &ReadOptions,
    place: &Place<'_>,
) -> Result<(String, usize, Facts), Box<Diagnostic>> {
    let path = place.path;
    let Some(fields) = fields(options) else {
        return Err(Box::new(
            Diagnostic::error(
                "Z0401",
                format!("`{path}` is read as fixed-width text, which needs `widths:` or `positions:`"),
            )
            .in_file(place.file)
            .primary(place.span, "no places to cut the fields at")
            .help("give the width of each field, as in `widths: [4, 10, 8]`, or the first and last character of each, as in `positions: [[1, 4], [5, 14]]`"),
        ));
    };
    let names: Vec<String> = match &options.fixed.names {
        Some(names) => {
            if names.len() != fields.len() {
                let span = options.fixed.names_span.unwrap_or(place.span);
                return Err(Box::new(
                    Diagnostic::error(
                        "Z0401",
                        format!(
                            "`names:` gives {} {}, and the file is cut into {} {}",
                            count(names.len() as u64),
                            if names.len() == 1 { "name" } else { "names" },
                            count(fields.len() as u64),
                            if fields.len() == 1 { "field" } else { "fields" },
                        ),
                    )
                    .in_file(place.file)
                    .primary(span, "a name for each field")
                    .help(if options.fixed.widths.as_ref().is_some_and(|w| w.iter().any(|&w| w < 0)) {
                        "give one name for each field read. A negative width passes over characters and takes no name"
                    } else {
                        "give one name for each field, in the order of the fields"
                    }),
                ));
            }
            names.clone()
        }
        None => (1..=fields.len()).map(|i| format!("v{i}")).collect(),
    };
    let decoded = decode(bytes, &options.text)
        .map_err(|e| Box::new(crate::reader::text_refusal(&e, bytes, options, place)))?;
    let text = std::str::from_utf8(&decoded).map_err(|e| {
        let line = decoded[..e.valid_up_to()]
            .iter()
            .filter(|&&b| b == b'\n')
            .count()
            + 1;
        Box::new(crate::reader::text_refusal(
            &CsvError::NotUtf8 { line },
            bytes,
            options,
            place,
        ))
    })?;
    let mut facts = Facts::default();
    let text = match text.strip_prefix('\u{feff}') {
        Some(rest) => {
            facts.bom = true;
            rest
        }
        None => text,
    };
    let whole = text.len();
    let text = text.trim_end_matches('\u{1A}');
    facts.dos_end = whole - text.len();
    let last = fields.iter().map(|&(_, end)| end).max().unwrap_or(0);
    facts.last = last + 1;
    let mut out = String::with_capacity(text.len() + text.len() / 4 + 64);
    for (i, name) in names.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        quoted(name, &mut out);
    }
    out.push('\n');
    let skip = options.text.skip;
    let mut starts: Vec<usize> = Vec::new();
    let body = text.strip_suffix('\n').unwrap_or(text);
    let lines = (!body.is_empty())
        .then(|| body.split('\n'))
        .into_iter()
        .flatten();
    for (number, line) in (1..).zip(lines).skip(skip) {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.trim().is_empty() {
            out.push('\n');
            continue;
        }
        // Where each character begins, and the end of the line after the last.
        starts.clear();
        starts.extend(line.char_indices().map(|(at, _)| at));
        starts.push(line.len());
        let chars = starts.len() - 1;
        let byte = |char_at: usize| starts[char_at.min(chars)];
        for (i, &(first, end)) in fields.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            // The spaces and tabs that pad a field are no part of its value.
            let field = line[byte(first)..byte(end)].trim_matches([' ', '\t']);
            quoted(field, &mut out);
        }
        if chars > last && !line[byte(last)..].trim().is_empty() {
            if facts.beyond == 0 {
                facts.first_beyond = number;
            }
            facts.beyond += 1;
        }
        out.push('\n');
    }
    Ok((out, skip, facts))
}
