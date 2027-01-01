//! `save` (catalogue row 124; Language Reference, section 6.1, "Saving"; section 3.8, "CSV
//! writing", "Exports" and "Paths"; section 4.3; Engine and Project Specification, section 2,
//! "Writes"; release 0.6.0, step 15): a frame written as CSV or TSV where scripts write,
//! the format chosen by the extension or `format:`. The writing rules of section 3.8: UTF-8
//! without a byte-order mark unless `bom: true`, LF line endings, fields quoted only when they
//! hold the delimiter, a quote or a line break, `NA` as an empty cell, `Inf` as `Inf`, Floats as
//! the shortest text that reads back to the same number (with a point or an exponent, so that
//! the column reads back as Float), dates and datetimes in ISO 8601, categories as labels unless
//! `codes: true`. An Arrow file, `.arrow` or `.feather`, is the frame as it is, every type and
//! all its metadata (release 0.11.0, step 18; `arrow.rs`). A Parquet file, `.parquet` or `.pq`,
//! is the same frame packed small, with the fixed settings and the keys of the Zeff Parquet
//! profile, and a panel by unit and time (step 20; Engine and Project Specification, section
//! 8.7). An Excel workbook, `.xlsx`, is one sheet with the names in its first row, and a note
//! says what it holds otherwise than the frame (step 21; `excel.rs`). A Stata file, `.dta`, is
//! written in the version `version:` names, 118 unless given, with its labels, and a note
//! says what it holds otherwise than the frame (step 22; `stata.rs`). An SPSS file, `.sav` or
//! `.zsav`, is written with its labels, its missing codes and its measurement levels, and a
//! note says what it holds otherwise than the frame (release 0.12.0, step 10b; `spss.rs`). The
//! bytes written are the same on every target: the conformance report carries them.

use std::sync::Arc;
use zeff_columns::{Column, ColumnType, Table, Value as Cell};
use zeff_core::runtime::{Args, CallContext, Fail, fail};
use zeff_core::value::Value;
use zeff_diagnostics::{Diagnostic, count};

use crate::verbs::the_frame;

/// The text of one cell as the file holds it, before quoting; `None` for `NA`.
fn cell_text(column: &Column, row: usize, codes: bool) -> Option<String> {
    match column.get(row)? {
        Cell::Na => None,
        Cell::Bool(b) => Some(if b { "true" } else { "false" }.to_string()),
        Cell::Int(i) => Some(i.to_string()),
        Cell::Float(x) => Some(float_text(x)),
        Cell::Str(s) => Some(s.to_string()),
        Cell::Date(d) => Some(zeff_dates::format_iso_date(d)),
        Cell::DateTime(t) => Some(zeff_dates::format_iso_datetime(t)),
        Cell::Category(label) => {
            if codes {
                // The level's position, 1-based, as `to(x, Int)` gives it.
                column
                    .as_codes()
                    .and_then(|mut it| it.nth(row))
                    .flatten()
                    .map(|code| (code + 1).to_string())
            } else {
                Some(label.to_string())
            }
        }
        Cell::Opaque(_) => None,
    }
}

/// A Float as the shortest text that reads back to the same number, always with a point or an
/// exponent so that the column reads back as Float: `120.0`, `0.1`, `1e300`; `Inf` and `-Inf`;
/// both zeros as `0.0` (section 4.1: `-0.0` equals `0.0`).
pub fn float_text(x: f64) -> String {
    if x.is_infinite() {
        return if x > 0.0 { "Inf" } else { "-Inf" }.to_string();
    }
    if x == 0.0 {
        return "0.0".to_string();
    }
    format!("{x:?}")
}

/// A field quoted when it holds the delimiter, a quote, a line break, or leading or trailing
/// blanks, a quote inside doubled (RFC 4180).
fn quoted(text: &str, delim: u8) -> String {
    let needs = text
        .bytes()
        .any(|b| b == delim || b == b'"' || b == b'\n' || b == b'\r')
        || text.starts_with(' ')
        || text.ends_with(' ');
    if needs {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_string()
    }
}

/// The bytes of a table as delimited text under the writing rules; `Err` names an opaque
/// column, which the text formats cannot hold.
pub fn delimited_bytes(
    table: &Table,
    delim: u8,
    bom: bool,
    codes: bool,
) -> Result<Vec<u8>, String> {
    for (name, column) in table.columns() {
        if let ColumnType::Opaque(_) = column.ty() {
            return Err(name.clone());
        }
    }
    table.compact();
    let mut out = String::new();
    if bom {
        out.push('\u{feff}');
    }
    let sep = (delim as char).to_string();
    let header: Vec<String> = table.names().iter().map(|n| quoted(n, delim)).collect();
    out.push_str(&header.join(&sep));
    out.push('\n');
    let columns: Vec<&Column> = table.columns().map(|(_, c)| c).collect();
    for row in 0..table.rows() {
        let mut first = true;
        for column in &columns {
            if !first {
                out.push_str(&sep);
            }
            first = false;
            if let Some(text) = cell_text(column, row, codes) {
                out.push_str(&quoted(&text, delim));
            }
        }
        out.push('\n');
    }
    Ok(out.into_bytes())
}

/// The format a path or `format:` names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Csv,
    Tsv,
    Arrow,
    Parquet,
    Xlsx,
    Dta,
    Sav,
    Zsav,
}

/// The version of the engine, which a kept file names under the profile's key `zeff.engine`.
/// Every crate of the workspace has the engine's version.
const ENGINE: &str = env!("CARGO_PKG_VERSION");

/// A format `import` reads and `save` does not write (open decision #370, item 5).
fn read_only(name: &str) -> Option<&'static str> {
    match name {
        "json" | "jsonl" | "ndjson" => Some("JSON"),
        "ods" | "opendocument" => Some("OpenDocument"),
        "fwf" => Some("fixed-width"),
        "por" => Some("SPSS portable"),
        "sas7bdat" | "sas" => Some("SAS data"),
        "xpt" | "xport" => Some("SAS transport"),
        _ => None,
    }
}

/// `data.save(path, format:, bom:, codes:, version:)`.
pub fn save(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    let frame = the_frame(ctx, "save", &args)?.clone();
    let path = match args.get(1) {
        Some(Value::Str(path)) => path.clone(),
        _ => String::new(),
    };
    let span = ctx.span_of(1);
    let name = path.rsplit('/').next().unwrap_or(&path).to_string();
    let extension = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    let format_option = match args.get(2) {
        Some(Value::Str(f)) => Some(f.trim().trim_start_matches('.').to_ascii_lowercase()),
        _ => None,
    };
    if let Some((stem, ext)) = name.rsplit_once('.')
        && stem.is_empty()
        && !ext.is_empty()
    {
        return Err(fail(
            Diagnostic::error(
                "Z0716",
                format!("`{path}` has no name before its extension"),
            )
            .in_file(ctx.script)
            .primary(span, "a name is needed")
            .help(format!(
                "write a name before the extension: `output/data.{ext}`"
            )),
        ));
    }
    let chosen = format_option.clone().unwrap_or_else(|| extension.clone());
    let format = match chosen.as_str() {
        "csv" => Format::Csv,
        "tsv" | "tab" => Format::Tsv,
        "arrow" | "feather" => Format::Arrow,
        "parquet" | "pq" => Format::Parquet,
        "xlsx" | "excel" => Format::Xlsx,
        "dta" | "stata" => Format::Dta,
        "sav" => Format::Sav,
        "zsav" => Format::Zsav,
        // The word for either layout: the extension says which.
        "spss" if extension == "zsav" => Format::Zsav,
        "spss" => Format::Sav,
        other => {
            let d = if let Some(what) = read_only(other) {
                Diagnostic::error(
                    "Z0716",
                    format!("`save` does not write {what} files, which `import` reads. It writes CSV, TSV, Parquet, Arrow, Excel, Stata and SPSS"),
                )
                .primary(
                    if format_option.is_some() { ctx.span_of(2) } else { span },
                    format!("{what} is read, not written"),
                )
                .help("write `.parquet` or `.arrow`, which keep every type and label, `.xlsx` for a spreadsheet, or `.csv` for any program")
            } else if other.is_empty() {
                Diagnostic::error(
                    "Z0716",
                    format!("`{path}` has no extension, so no format is chosen"),
                )
                .primary(span, "which format?")
                .help(format!(
                    "write `.csv`, `.tsv`, `.parquet` or `.arrow`, or give `format: \"csv\"`: `output/{}.csv`",
                    if name.is_empty() {
                        "data"
                    } else {
                        name.trim_end_matches('.')
                    }
                ))
            } else {
                Diagnostic::error(
                    "Z0716",
                    format!("`.{other}` is not a format `save` writes"),
                )
                .primary(
                    if format_option.is_some() { ctx.span_of(2) } else { span },
                    "not a format of `save`",
                )
                .help("`save` writes `.csv`, `.tsv`, `.parquet`, `.arrow`, `.xlsx`, `.dta`, `.sav` and `.zsav`")
            };
            return Err(fail(d.in_file(ctx.script)));
        }
    };
    let bom = matches!(args.get(3), Some(Value::Bool(true)));
    let codes = matches!(args.get(4), Some(Value::Bool(true)));
    // `version:` names a version of a Stata file. No other format has one to choose, and an
    // option that would change nothing is refused (an SPSS file says so in its own words,
    // below). Until release 0.12.0, step 10b, it was taken and did nothing.
    if args.get(5).is_some() {
        let a_file = match format {
            Format::Csv => Some("a CSV file"),
            Format::Tsv => Some("a TSV file"),
            Format::Arrow => Some("an Arrow file"),
            Format::Parquet => Some("a Parquet file"),
            Format::Xlsx => Some("an Excel workbook"),
            Format::Dta | Format::Sav | Format::Zsav => None,
        };
        if let Some(a_file) = a_file {
            return Err(fail(
                Diagnostic::error("Z0401", format!("`version:` does not apply to {a_file}"))
                    .in_file(ctx.script)
                    .primary(ctx.span_of(5), "an option for Stata")
                    .help("leave `version:` out. It names the version of a Stata file, `.dta`, and no other format has one to choose"),
            ));
        }
    }
    let delim = match format {
        Format::Csv => b',',
        Format::Tsv => b'\t',
        Format::Arrow
        | Format::Parquet
        | Format::Xlsx
        | Format::Dta
        | Format::Sav
        | Format::Zsav => 0,
    };
    // Whether the file has its rows in another order than the frame: a panel in a Parquet
    // file, by unit and time.
    let mut by_panel = None;
    // What a workbook holds otherwise than the frame, said after the file is written.
    let mut departures = Vec::new();
    let bytes = if matches!(format, Format::Sav | Format::Zsav) {
        // `bom:` and `codes:` say how text is written, and `version:` names a version of a
        // Stata file. An SPSS file keeps a category as its codes with their labels, and has
        // one layout.
        for (at, name) in [(3, "bom"), (4, "codes"), (5, "version")] {
            if args.get(at).is_some() {
                return Err(fail(
                    Diagnostic::error("Z0401", format!("`{name}:` does not apply to an SPSS file"))
                        .in_file(ctx.script)
                        .primary(
                            ctx.span_of(at),
                            match name {
                                "bom" => "an option for CSV and TSV",
                                "codes" => "an option for CSV, TSV and Excel",
                                _ => "an option for Stata",
                            },
                        )
                        .help(if name == "version" {
                            "leave `version:` out. An SPSS file has one layout, and `.zsav` is the same packed smaller".to_owned()
                        } else {
                            format!(
                                "leave `{name}:` out. An SPSS file keeps each number as it is, and a category as its codes with their labels"
                            )
                        }),
                ));
            }
        }
        frame.table.compact();
        let packing = if let Format::Zsav = format {
            zeff_columns::sav_write::Packing::Zlib
        } else {
            zeff_columns::sav_write::Packing::Codes
        };
        let refused = |refusal: zeff_columns::sav_write::Refusal| {
            let (message, label, help) = crate::spss::refusal_words(&refusal);
            let d = match refusal {
                zeff_columns::sav_write::Refusal::Kind { .. } => {
                    Diagnostic::error("Z0401", message).primary(ctx.span_of(0), label)
                }
                _ => Diagnostic::error("Z0707", format!("cannot write `{path}`: {message}"))
                    .primary(span, label),
            };
            fail(d.help(help).in_file(ctx.script))
        };
        let checked = zeff_columns::sav_write::check(&frame.table).map_err(refused)?;
        departures = crate::spss::departures_said(&checked);
        zeff_columns::sav_write::write(&frame.table, packing).map_err(refused)?
    } else if let Format::Dta = format {
        // `bom:` and `codes:` say how text is written. A Stata file keeps a category as its
        // codes with their labels, and nothing is left to choose.
        for (at, name) in [(3, "bom"), (4, "codes")] {
            if args.get(at).is_some() {
                return Err(fail(
                    Diagnostic::error("Z0401", format!("`{name}:` does not apply to a Stata file"))
                        .in_file(ctx.script)
                        .primary(
                            ctx.span_of(at),
                            if name == "bom" {
                                "an option for CSV and TSV"
                            } else {
                                "an option for CSV, TSV and Excel"
                            },
                        )
                        .help(format!(
                            "leave `{name}:` out. A Stata file keeps each number as it is, and a category as its codes with their labels"
                        )),
                ));
            }
        }
        let version = match args.get(5) {
            Some(Value::Int(version)) => match u16::try_from(*version) {
                Ok(version) if zeff_columns::dta_write::VERSIONS.contains(&version) => version,
                _ => {
                    let asked = *version;
                    let help = match asked {
                        8..=19 => {
                            let format = match asked {
                                8 | 9 => "113",
                                10 | 11 => "114",
                                12 => "115",
                                13 => "117",
                                _ => "118, the default",
                            };
                            format!(
                                "`version:` is the number of the file format, not the release of Stata. Stata {asked} reads version {format}"
                            )
                        }
                        _ => "leave `version:` out for 118, which Stata 14 and later read. 117 is for Stata 13, 115 for Stata 12, 114 for Stata 10 and 11, and 113 for Stata 8 and 9".to_owned(),
                    };
                    return Err(fail(
                        Diagnostic::error(
                            "Z0401",
                            format!("`version: {asked}` is not a version of Stata files that `save` writes"),
                        )
                        .in_file(ctx.script)
                        .primary(ctx.span_of(5), "113, 114, 115, 117, 118 or 119")
                        .help(help),
                    ));
                }
            },
            _ => zeff_columns::dta_write::DEFAULT_VERSION,
        };
        frame.table.compact();
        let refused = |refusal: zeff_columns::dta_write::Refusal| {
            let (message, label, help) = crate::stata::refusal_words(&refusal, version);
            let d = match refusal {
                zeff_columns::dta_write::Refusal::Kind { .. } => {
                    Diagnostic::error("Z0401", message).primary(ctx.span_of(0), label)
                }
                _ => Diagnostic::error("Z0707", format!("cannot write `{path}`: {message}"))
                    .primary(span, label),
            };
            fail(d.help(help).in_file(ctx.script))
        };
        let checked = zeff_columns::dta_write::check(&frame.table, version).map_err(refused)?;
        departures = crate::stata::departures_said(&checked);
        zeff_columns::dta_write::write(&frame.table, version).map_err(refused)?
    } else if let Format::Xlsx = format {
        if args.get(3).is_some() {
            return Err(fail(
                Diagnostic::error("Z0401", "`bom:` does not apply to an Excel workbook")
                    .in_file(ctx.script)
                    .primary(ctx.span_of(3), "an option for CSV and TSV")
                    .help("leave `bom:` out. A workbook holds its text in a form every reader of Excel takes"),
            ));
        }
        frame.table.compact();
        let checked = zeff_columns::workbook_write::check(&frame.table).map_err(|refusal| {
            let (message, label, help) = crate::excel::refusal_words(&refusal);
            let d = match refusal {
                zeff_columns::workbook_write::Refusal::Kind { .. } => {
                    Diagnostic::error("Z0401", message).primary(ctx.span_of(0), label)
                }
                _ => Diagnostic::error("Z0707", format!("cannot write `{path}`: {message}"))
                    .primary(span, label),
            };
            fail(d.help(help).in_file(ctx.script))
        })?;
        departures = crate::excel::departures_said(&frame.table, &checked);
        zeff_columns::workbook_write::write(&frame.table, codes).map_err(|error| {
            let d = match error {
                zeff_columns::IpcError::NoReaders => Diagnostic::error(
                    "Z0723",
                    "the writer of Excel workbooks has not arrived yet",
                )
                .primary(span, "written by the readers' file, which is fetched after the start")
                .help("the readers and writers of some formats travel apart from the engine, and are fetched the first time one is needed. Run the script again when they are here"),
                zeff_columns::IpcError::NoRoom => Diagnostic::error(
                    "Z0707",
                    format!("cannot write `{path}`: the writer ran out of memory"),
                )
                .primary(span, "too large to write here")
                .help("save fewer rows or variables, or run the script with the `zeff` program on a computer"),
                error => {
                    let detail = match error {
                        zeff_columns::IpcError::Malformed(detail) => detail,
                        other => other.to_string(),
                    };
                    Diagnostic::error(
                        "Z9001",
                        format!("internal error: this is a bug in Zeff, not in your script (writing the frame as Excel, {detail})"),
                    )
                    .primary(ctx.callee_span, "the call that failed")
                }
            };
            fail(d.in_file(ctx.script))
        })?
    } else if matches!(format, Format::Arrow | Format::Parquet) {
        let (a_file, kind) = match format {
            Format::Parquet => ("a Parquet file", "Parquet"),
            _ => ("an Arrow file", "Arrow"),
        };
        // `bom:` and `codes:` say how text is written. Such a file is not text: a category
        // is stored as its codes and its levels, and nothing is left to choose.
        for (at, name) in [(3, "bom"), (4, "codes")] {
            if args.get(at).is_some() {
                return Err(fail(
                    Diagnostic::error(
                        "Z0401",
                        format!("`{name}:` does not apply to {a_file}"),
                    )
                    .in_file(ctx.script)
                    .primary(ctx.span_of(at), "an option for CSV and TSV")
                    .help(format!(
                        "leave `{name}:` out. {} keeps each column as it is, a category with its levels and its codes",
                        a_file.replacen('a', "A", 1)
                    )),
                ));
            }
        }
        frame.table.compact();
        let written = match format {
            Format::Parquet => {
                if zeff_columns::parquet_write::sorts(&frame.table) {
                    by_panel = frame.table.metadata().panel.clone();
                }
                zeff_columns::parquet_write::write(&frame.table, Some(ENGINE))
            }
            _ => zeff_columns::write_arrow_file_by(&frame.table, ENGINE),
        };
        written.map_err(|error| {
            let d = match error {
                // The engine built for the browser takes the writer of Parquet files from
                // the readers' file of the build, which may not have come yet.
                zeff_columns::IpcError::NoReaders => Diagnostic::error(
                    "Z0723",
                    "the writer of Parquet files has not arrived yet",
                )
                .primary(span, "written by the readers' file, which is fetched after the start")
                .help("the readers and writers of some formats travel apart from the engine, and are fetched the first time one is needed. Run the script again when they are here"),
                zeff_columns::IpcError::NoRoom => Diagnostic::error(
                    "Z0707",
                    format!("cannot write `{path}`: the writer ran out of memory"),
                )
                .primary(span, "too large to write here")
                .help("save fewer rows or variables, or run the script with the `zeff` program on a computer"),
                error => {
                    let detail = match error {
                        zeff_columns::IpcError::Malformed(detail) => detail,
                        other => other.to_string(),
                    };
                    Diagnostic::error(
                        "Z9001",
                        format!("internal error: this is a bug in Zeff, not in your script (writing the frame as {kind}, {detail})"),
                    )
                    .primary(ctx.callee_span, "the call that failed")
                }
            };
            fail(d.in_file(ctx.script))
        })?
    } else {
        delimited_bytes(&frame.table, delim, bom, codes).map_err(|column| {
            fail(
                Diagnostic::error(
                    "Z0401",
                    format!(
                        "`{column}` is a column of {} that a text file cannot hold",
                        frame
                            .table
                            .column(&column)
                            .map(|c| c.ty().name().to_string())
                            .unwrap_or_default()
                    ),
                )
                .in_file(ctx.script)
                .primary(ctx.span_of(0), "a frame with an opaque column")
                .help(format!(
                    "`drop({column})` before saving, or save as `.parquet` or `.arrow`, which keep every type"
                )),
            )
        })?
    };
    // `output/` by default (section 2, "Writes"): a bare name is written there; a path with a
    // folder, or one of the form `root:file`, goes to the project's rules as written.
    let written = if path.contains('/') || path.contains(':') {
        path
    } else {
        format!("output/{path}")
    };
    ctx.files.write(&written, &bytes, span, ctx.script)?;
    ctx.message(Diagnostic::plain_note(format!(
        "saved {written}, {} × {}{}",
        match frame.table.rows() {
            1 => "1 row".to_string(),
            n => format!("{} rows", count(n as u64)),
        },
        match frame.table.n_cols() {
            1 => "1 variable".to_string(),
            n => format!("{n} variables"),
        },
        match &by_panel {
            Some((unit, time)) =>
                format!(". The file has the rows by {unit} and {time}, as a panel is written"),
            None => String::new(),
        } + &departures
            .iter()
            .map(|sentence| {
                let mut chars = sentence.chars();
                let first = chars.next().map(|c| c.to_uppercase().collect::<String>());
                format!(". {}{}", first.unwrap_or_default(), chars.as_str())
            })
            .collect::<String>()
    )));
    Ok(Value::Nothing)
}

/// A table holding every type and every awkward value the writing rules name, for the sample
/// files the reference checks read back (`tests/reference/exports/sample.csv`).
pub fn sample() -> Table {
    let (floats, _) = Column::floats([
        Some(1.5),
        Some(-0.0),
        Some(0.1),
        Some(f64::INFINITY),
        Some(123_456_789.123_456_79),
        None,
        Some(1e300),
        Some(120.0),
    ]);
    let levels = vec!["low".to_string(), "mid".to_string(), "high".to_string()];
    let categories = Column::categories(
        levels,
        [
            Some(0),
            Some(2),
            Some(1),
            None,
            Some(2),
            Some(0),
            Some(1),
            Some(2),
        ],
    )
    .expect("a category with valid codes");
    let _ = Arc::new(());
    Table::new(vec![
        (
            "id".to_string(),
            Column::ints([
                Some(1),
                Some(2),
                Some(3),
                Some(4),
                Some(5),
                Some(6),
                Some(7),
                Some(8),
            ]),
        ),
        ("x".to_string(), floats),
        (
            "flag".to_string(),
            Column::bools([
                Some(true),
                Some(false),
                None,
                Some(true),
                Some(false),
                Some(true),
                None,
                Some(false),
            ]),
        ),
        (
            "note".to_string(),
            Column::strs([
                Some("plain"),
                Some("with, comma"),
                Some("with \"quotes\""),
                Some("two\nlines"),
                Some(""),
                None,
                Some(" padded "),
                Some("naïve café"),
            ]),
        ),
        (
            "day".to_string(),
            Column::dates([
                Some(0),
                Some(19_723),
                None,
                Some(-25_567),
                Some(2_932_896),
                Some(1),
                Some(-1),
                Some(18_000),
            ]),
        ),
        (
            "at".to_string(),
            Column::datetimes([
                Some(0),
                Some(1_704_067_200_000_000),
                None,
                Some(1_704_067_200_123_456),
                Some(-1_000_000),
                Some(86_400_000_000),
                Some(1),
                Some(999_999),
            ]),
        ),
        ("level".to_string(), categories),
    ])
    .expect("the sample table builds")
}
