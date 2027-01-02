//! `import(path, ...)`: read a data file into a frame (Language Reference, section 6.1).

use crate::csv::{CsvOptions, NameRule, TypeSpec};
use crate::packed::Packing;
use crate::reader::{
    Asked, CatalogFile, FixedOptions, JsonOptions, Place, ReadOptions, Refused, SasOptions,
    WorkbookOptions, choose, format_named, import_params, not_taken,
};
use zeff_columns::workbook::Sheet;
use zeff_core::runtime::{Args, CallContext, Fail, fail};
use zeff_core::value::{Frame, Value};
use zeff_dates::DateFormat;
use zeff_diagnostics::{Diagnostic, count};

/// The positions of `import`'s parameters, which `reader::import_params` puts together from
/// the readers' options (a test below holds the two to one another).
const PATH: usize = 0;
pub(crate) const FORMAT: usize = 1;
pub(crate) const FILE: usize = 2;
const DELIM: usize = 3;
const QUOTE: usize = 4;
const DECIMAL: usize = 5;
const HEADER: usize = 6;
const SKIP: usize = 7;
const WIDTHS: usize = 8;
const POSITIONS: usize = 9;
const SHEET: usize = 10;
const RANGE: usize = 11;
const COLUMNS: usize = 12;
const RECORDS: usize = 13;
const CATALOG: usize = 14;
const TABLE: usize = 15;
const ENCODING: usize = 16;
const NA_VALUES: usize = 17;
const TYPES: usize = 18;
const NAMES: usize = 19;
const THOUSANDS: usize = 20;
pub(crate) const MAX_FILES: usize = 21;

/// The frame an earlier import of the file `path` with the same options left as a copy, with
/// what that import said, said again at the places of this call. `read` says that the file
/// has just been read (see `Files::import_kept`).
fn from_copy(
    ctx: &mut CallContext<'_>,
    path: &str,
    options_key: &str,
    path_span: zeff_diagnostics::Span,
    read: bool,
) -> Option<FileRead> {
    let (table, said) = ctx
        .files
        .import_kept(path, options_key, path_span, ctx.script, read)?;
    let said = crate::kept::decode(
        &said,
        |role| match role.strip_prefix("arg") {
            Some(at) => ctx
                .arg_spans
                .get(at.parse::<usize>().ok()?)
                .copied()
                .flatten(),
            None => (role == "call").then_some(ctx.callee_span),
        },
        ctx.script,
    )?;
    Some(FileRead {
        reader: crate::many::reader_said(&said.note),
        table,
        note: said.note,
        messages: said.messages,
    })
}

/// One file as `import` read it: its table, the note that names its format, what its reader
/// said after that, and the reader, where it is known.
pub(crate) struct FileRead {
    pub table: zeff_columns::Table,
    pub note: String,
    pub messages: Vec<Diagnostic>,
    pub reader: Option<&'static dyn crate::reader::Reader>,
}

pub fn import(ctx: &mut CallContext<'_>, mut args: Args) -> Result<Value, Fail> {
    match crate::many::named(ctx, &mut args)? {
        crate::many::Named::One(path) => {
            let read = import_file(ctx, path, &args, false, None)?;
            ctx.message(Diagnostic::plain_note(read.note));
            for message in read.messages {
                ctx.message(message);
            }
            Ok(Value::Frame(Frame::new(read.table)))
        }
        crate::many::Named::Many(files) => crate::many::stacked(ctx, files, &args),
    }
}

/// One file read, with what is to be said of it left to the caller. Where the file is one
/// of `many`, an option that its reader does not take is passed over for this file, as it
/// is meant for the files of another format (open decision #421, point 2).
pub(crate) fn import_file(
    ctx: &mut CallContext<'_>,
    path: String,
    args: &Args,
    many: bool,
    held: Option<&[u8]>,
) -> Result<FileRead, Fail> {
    let mut options = CsvOptions::default();

    if let Some(Value::Str(delim)) = args.get(DELIM) {
        let mut chars = delim.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) if c.is_ascii() && c != '"' && c != '\n' && c != '\r' => {
                options.delim = Some(c as u8)
            }
            _ => {
                return Err(fail(
                    Diagnostic::error("Z0401", format!("`delim:` takes one character, not \"{delim}\""))
                        .in_file(ctx.script)
                        .primary(ctx.span_of(DELIM), "not a delimiter")
                        .help("write the one character between the fields, as in `delim: \";\"` or `delim: \"\\t\"`"),
                ));
            }
        }
    }
    if let Some(Value::Bool(header)) = args.get(HEADER) {
        options.header = *header;
    }
    if let Some(Value::Int(skip)) = args.get(SKIP) {
        options.skip = usize::try_from(*skip).map_err(|_| {
            fail(
                Diagnostic::error("Z0401", format!("`skip:` cannot be {skip}"))
                    .in_file(ctx.script)
                    .primary(ctx.span_of(SKIP), "a count of lines")
                    .help("write the number of lines to skip at the top of the file, 0 or more"),
            )
        })?;
    }
    if let Some(Value::List(values)) = args.get(NA_VALUES) {
        for value in values {
            options.na_values.push(match value {
                Value::Int(i) => i.to_string(),
                // The code as text is what a reader parses to match a cell: every digit of it.
                Value::Float(x) => zeff_core::types::float_text(*x),
                Value::Str(s) => s.clone(),
                Value::Na => continue,
                other => {
                    return Err(fail(
                        Diagnostic::error("Z0401", format!("`na_values:` takes numbers and text, not {}", article(other.type_name())))
                            .in_file(ctx.script)
                            .primary(ctx.span_of(NA_VALUES), "not a missing-value code")
                            .help("write the codes as they appear in the file: `na_values: [-99, \"varies\"]`"),
                    ));
                }
            });
        }
    }
    if let Some(Value::Record(fields)) = args.get(TYPES) {
        for (name, value) in fields {
            let Value::Type(ty) = value else {
                return Err(fail(
                    Diagnostic::error("Z0401", format!("`types:` takes type names, but `{name}` is {}", article(value.type_name())))
                        .in_file(ctx.script)
                        .primary(ctx.span_of(TYPES), "not a type")
                        .help("write a type for each column, as in `types: {hours: Str, sold: Date(\"%d/%m/%Y\")}`"),
                ));
            };
            let format = ty
                .format
                .as_deref()
                .map(DateFormat::new)
                .transpose()
                .map_err(|e| internal(ctx, &format!("a checked format failed to parse: {e}")))?;
            let spec = match (ty.name.as_str(), format) {
                ("Bool", _) => TypeSpec::Bool,
                ("Int", _) => TypeSpec::Int,
                ("Float", _) => TypeSpec::Float,
                ("Str", _) => TypeSpec::Str,
                ("Date", f) => TypeSpec::Date(f),
                ("DateTime", f) => TypeSpec::DateTime(f),
                (other, _) => {
                    return Err(fail(
                        Diagnostic::error(
                            "Z0401",
                            format!("`{other}` is not a type a column can have"),
                        )
                        .in_file(ctx.script)
                        .primary(ctx.span_of(TYPES), "not a column type")
                        .help("a column is Bool, Int, Float, Str, Date or DateTime"),
                    ));
                }
            };
            options.types.push((name.clone(), spec));
        }
    }
    if let Some(Value::Word(word)) = args.get(NAMES) {
        options.names = if word == "snake" {
            NameRule::Snake
        } else {
            NameRule::Keep
        };
    }

    // One ASCII character, or none for `quote: ""`.
    let one_char = |ctx: &CallContext<'_>,
                    at: usize,
                    name: &str,
                    empty_allowed: bool|
     -> Result<Option<u8>, Fail> {
        match args.get(at) {
            None | Some(Value::Na) => Ok(None),
            Some(Value::Str(s)) if s.is_empty() && empty_allowed => Ok(Some(0)),
            Some(Value::Str(s))
                if s.len() == 1
                    && s.is_ascii()
                    && !s.as_bytes()[0].is_ascii_digit()
                    && s != "\n"
                    && s != "\r" =>
            {
                Ok(Some(s.as_bytes()[0]))
            }
            Some(other) => Err(fail(
                Diagnostic::error(
                    "Z0401",
                    format!(
                        "`{name}:` must be one character, but this is {}",
                        match other {
                            Value::Str(s) => format!("`{s}`"),
                            other => article(other.type_name()),
                        }
                    ),
                )
                .in_file(ctx.script)
                .primary(ctx.span_of(at), "not one character")
                .help(format!(
                    "write the character the file uses, as in `{name}: \"{}\"`",
                    if name == "quote" {
                        "'"
                    } else if name == "decimal" {
                        ","
                    } else {
                        "."
                    }
                )),
            )),
        }
    };
    if let Some(q) = one_char(ctx, QUOTE, "quote", true)? {
        options.quote = if q == 0 { None } else { Some(q) };
    }
    if let Some(d) = one_char(ctx, DECIMAL, "decimal", false)? {
        options.numbers.decimal = d;
    }
    if let Some(s) = one_char(ctx, THOUSANDS, "thousands", false)? {
        options.numbers.thousands = Some(s);
    }
    if options.numbers.thousands == Some(options.numbers.decimal) {
        return Err(fail(
            Diagnostic::error("Z0401", format!("`decimal:` and `thousands:` are both `{}`", options.numbers.decimal as char))
                .in_file(ctx.script)
                .primary(ctx.span_of(THOUSANDS), "the same character twice")
                .help("a file with a decimal comma groups digits with `.` or a space: `decimal: \",\", thousands: \".\"`"),
        ));
    }
    if options.delim == Some(options.numbers.decimal) {
        return Err(fail(
            Diagnostic::error("Z0401", format!("`delim:` and `decimal:` are both `{}`", options.numbers.decimal as char))
                .in_file(ctx.script)
                .primary(ctx.span_of(DECIMAL), "the delimiter cannot also be the decimal mark")
                .help("a file with a decimal comma is usually delimited by `;`: `import(path, decimal: \",\")` detects it"),
        ));
    }
    if let Some(Value::Str(label)) = args.get(ENCODING) {
        match encoding_rs::Encoding::for_label(label.trim().as_bytes()) {
            Some(encoding) => options.encoding = Some(encoding),
            None => {
                return Err(fail(
                    Diagnostic::error("Z0401", format!("`encoding: \"{label}\"` is not an encoding"))
                        .in_file(ctx.script)
                        .primary(ctx.span_of(ENCODING), "not on the WHATWG list")
                        .help("write a name from the WHATWG encoding list, such as `utf-8`, `windows-1252`, `iso-8859-15`, `utf-16le` or `shift_jis`"),
                ));
            }
        }
    }

    let path_span = ctx.span_of(PATH);
    let given = match args.get(FORMAT) {
        Some(Value::Str(word)) => Some(word.clone()),
        _ => None,
    };
    let refused = |ctx: &CallContext<'_>, refused: Refused| {
        let format_span = given.as_ref().map(|_| ctx.span_of(FORMAT));
        fail(refused.diagnostic(&path, path_span, format_span, ctx.script))
    };
    // A word that is no format's is refused before the file is looked for.
    if let Some(word) = &given
        && format_named(word).is_none()
    {
        return Err(refused(
            ctx,
            Refused::UnknownFormat {
                given: word.clone(),
            },
        ));
    }
    // The import cache (Engine and Project Specification, section 8.7): where an earlier
    // import of this file with these options left a copy of its frame, and the file is as it
    // was, the copy is the frame, and the import says what that one said. The options are
    // known by what the call gives for each, in the order of the parameters.
    let mut options_key: String = import_params()
        .iter()
        .enumerate()
        .skip(PATH + 1)
        .filter_map(|(at, param)| {
            args.get(at)
                .map(|value| format!("{}={value:?}\n", param.name))
        })
        .collect();
    // A file read as one of many passes over the options of other formats, which a file
    // read alone refuses: the two are not one import, and keep their copies apart.
    if many {
        options_key.push_str("one of many\n");
    }
    // The catalogue of formats a SAS file is read with is a second file. It is read before
    // a copy is looked for, and the copy is known by the catalogue's bytes too, so a
    // catalogue that has changed is read again with the data.
    let catalog = match args.get(CATALOG) {
        Some(Value::Str(written)) => {
            let span = ctx.span_of(CATALOG);
            let bytes = ctx.files.read(written, span, ctx.script)?;
            let hash = match ctx.files.hash_read(written) {
                Some(hash) => format!("{}:{hash}", zeff_hash::ALGORITHM),
                None => zeff_hash::labelled(&bytes),
            };
            options_key.push_str(&format!("catalog holds {hash}\n"));
            Some(CatalogFile {
                path: written.clone(),
                bytes,
                span,
            })
        }
        _ => None,
    };
    if let Some(frame) = from_copy(ctx, &path, &options_key, path_span, false) {
        return Ok(frame);
    }
    // An archive read for several of its files has been judged against the memory budget
    // already, once.
    if held.is_none() {
        ctx.files.before_parse(&path, &options_key, false)?;
    }
    // An archive whose files are read one after another has been read once, and its bytes
    // are in hand for each of them.
    let packed_bytes: std::borrow::Cow<'_, [u8]> = match held {
        Some(bytes) => std::borrow::Cow::Borrowed(bytes),
        None => std::borrow::Cow::Owned(ctx.files.read(&path, path_span, ctx.script)?),
    };
    // Asked again of the bytes that were read: a file whose times have changed and whose
    // bytes have not is known only now, and its copy still spares the parse.
    if let Some(frame) = from_copy(ctx, &path, &options_key, path_span, true) {
        return Ok(frame);
    }
    if held.is_none() {
        ctx.files.before_parse(&path, &options_key, true)?;
    }
    // A file packed with gzip, or a zip archive of files, is unpacked first, and its reader
    // chosen by the name of the file inside (#117, #415).
    let member = match args.get(FILE) {
        Some(Value::Str(name)) => Some(name.as_str()),
        _ => None,
    };
    let limit = ctx.files.unpack_limit();
    let opened = crate::packed::open(&path, &packed_bytes, given.as_deref(), member, limit)
        .map_err(|unpack| {
            let file_span = member.map(|_| ctx.span_of(FILE));
            fail(unpack.diagnostic(&path, path_span, file_span, ctx.script, limit))
        })?;
    let bytes = &opened.bytes;
    let mut chosen = choose(&opened.name, given.as_deref(), bytes).map_err(|r| refused(ctx, r))?;
    // A file to be read as text that holds a byte no text holds is of another kind (#464).
    crate::reader::refuse_what_is_not_text(&chosen, given.as_deref(), options.encoding, bytes)
        .map_err(|r| refused(ctx, r))?;
    // A text file read with `widths:` or `positions:` is fixed-width text, whatever its
    // extension, unless `format:` names another format (#414).
    if given.is_none()
        && chosen.reader.format().name == crate::reader::DELIMITED
        && (args.get(WIDTHS).is_some() || args.get(POSITIONS).is_some())
    {
        chosen.reader = &crate::fixed::FixedWidth;
    }
    // `names:` as a list names the columns of delimited text, the fields of fixed-width
    // text and the columns of a sheet, whose first row gives its names as a header does, and
    // no other file's columns (open decisions #466 and #491).
    let listed_names = matches!(args.get(NAMES), Some(Value::List(_)));
    let delimited = chosen.reader.format().name == crate::reader::DELIMITED;
    let of_sheet = crate::reader::is_workbook(chosen.reader.format());
    if listed_names && !many && !delimited && !of_sheet && chosen.reader.format().name != "fwf" {
        return Err(fail(
            Diagnostic::error(
                "Z0401",
                format!("`names:` takes a list of names for delimited and fixed-width text and for a workbook, not for {}", chosen.reader.format().what),
            )
            .in_file(ctx.script)
            .primary(ctx.span_of(NAMES), "names for the columns of a text file or a sheet")
            .help("write `names: keep` or `names: snake`, and rename columns after the import with `rename`"),
        ));
    }
    // An option the reader chosen does not take is refused by name, never passed over.
    for (at, param) in import_params().iter().enumerate().skip(FILE + 1) {
        if args.get(at).is_none() || many {
            continue;
        }
        if let Some(owners) = not_taken(chosen.reader, param.name) {
            let format = chosen.reader.format();
            let name = param.name;
            return Err(fail(
                Diagnostic::error(
                    "Z0401",
                    format!("`{name}:` does not apply to {}", format.what),
                )
                .in_file(ctx.script)
                .primary(
                    ctx.span_of(at),
                    if owners.is_empty() {
                        format!("not applied to {} files", format.label)
                    } else {
                        format!("an option for {}", owners.join(" and "))
                    },
                )
                .help(if name == "columns" {
                    let whole = match format.what.strip_prefix("a ").or_else(|| format.what.strip_prefix("an ")) {
                        Some(_) => {
                            let mut chars = format.what.chars();
                            chars.next().map_or(String::new(), |first| first.to_uppercase().chain(chars).collect())
                        }
                        None => format!("A file of {}", format.what),
                    };
                    format!(
                        "leave `columns:` out, and keep the columns wanted with `select`. {whole} is read whole"
                    )
                } else if name == "widths" || name == "positions" {
                    format!(
                        "leave `{name}:` out. It cuts the fields of fixed-width text, and {} is read without it",
                        if format.name == "csv" { "a file of delimited text" } else { format.what }
                    )
                } else if format.name == "fwf" && name == "header" {
                    "leave `header:` out, and name the fields with `names:`. A line of names at the top of the file is passed over with `skip: 1`".to_string()
                } else if format.name == "fwf" && matches!(name, "delim" | "quote" | "decimal") {
                    format!(
                        "leave `{name}:` out. The fields of fixed-width text are cut at `widths:` or `positions:`, with no delimiter or quote between them"
                    )
                } else if name == "catalog" {
                    format!(
                        "leave `catalog:` out. It names the catalogue of formats a SAS file is read with, and {} holds its own value labels or none",
                        if format.name == "csv" { "a file of delimited text" } else { format.what }
                    )
                } else if name == "table" {
                    format!(
                        "leave `table:` out. It names one of the tables a SAS transport file holds, and {} has none to name{}",
                        if format.name == "csv" { "a file of delimited text" } else { format.what },
                        if matches!(format.name, "xlsx" | "ods") { ". A sheet of a workbook is named with `sheet:`" } else { "" }
                    )
                } else if name == "sheet" || name == "range" {
                    format!(
                        "leave `{name}:` out. It chooses the cells of a workbook, and {} has no sheets",
                        if format.name == "csv" { "a file of delimited text" } else { format.what }
                    )
                } else {
                    format!(
                        "leave `{name}:` out. {} files hold each value with its type and its missing values, so the options for reading text have nothing to act on",
                        format.label
                    )
                }),
            ));
        }
    }
    // The columns asked for, as the file names them. The reader finds them in the file, a
    // range among them by the order of the file's columns, and takes each once.
    let columns = match crate::verbs::vars_of(args, COLUMNS) {
        names if names.is_empty() && args.get(COLUMNS).is_none() => None,
        names => {
            let span = ctx.span_of(COLUMNS);
            if names.is_empty() {
                return Err(fail(
                    Diagnostic::error("Z0401", "`columns:` names no column")
                        .in_file(ctx.script)
                        .primary(span, "an empty list")
                        .help("name the columns to read, as in `columns: [id, wage]`, or leave `columns:` out to read them all"),
                ));
            }
            Some(Asked { names, span })
        }
    };
    // The sheet, by its name or its number from 1, and the rectangle of cells.
    let sheet = match args.get(SHEET) {
        Some(Value::Str(name)) => Some(Sheet::Name(name.clone())),
        Some(Value::Int(n)) if *n >= 1 => Some(Sheet::Number(*n as usize)),
        Some(Value::Int(n)) => {
            return Err(fail(
                Diagnostic::error("Z0401", format!("`sheet:` cannot be {n}"))
                    .in_file(ctx.script)
                    .primary(ctx.span_of(SHEET), "sheets are counted from 1")
                    .help("write the sheet's name, as in `sheet: \"Wages\"`, or its number from 1, as in `sheet: 2`"),
            ));
        }
        _ => None,
    };
    let range = match args.get(RANGE) {
        Some(Value::Str(text)) => {
            if zeff_columns::workbook::parse_range(text).is_none() {
                return Err(fail(
                    Diagnostic::error("Z0401", format!("`range: \"{text}\"` is not a range of cells"))
                        .in_file(ctx.script)
                        .primary(ctx.span_of(RANGE), "not a range")
                        .help("write the first and last cells as the spreadsheet does, as in `range: \"A2:F500\"`, or the first cell alone, `range: \"B3\"`"),
                ));
            }
            Some(text.trim().to_owned())
        }
        _ => None,
    };
    let given_at = |at: usize| args.get(at).is_some().then(|| ctx.span_of(at));
    let workbook = WorkbookOptions {
        sheet,
        range,
        sheet_span: given_at(SHEET),
        range_span: given_at(RANGE),
        types_span: given_at(TYPES),
    };
    // The path to the array of records of a JSON file: keys joined by dots.
    let json = match args.get(RECORDS) {
        Some(Value::Str(path)) => {
            let path = path.trim();
            if path.is_empty() || path.split('.').any(str::is_empty) {
                return Err(fail(
                    Diagnostic::error("Z0401", format!("`records: \"{path}\"` is not a path to an array"))
                        .in_file(ctx.script)
                        .primary(ctx.span_of(RECORDS), "not a path")
                        .help("write the keys that lead to the array of records, joined by dots, as in `records: \"data.items\"`"),
                ));
            }
            JsonOptions {
                records: Some(path.to_owned()),
                records_span: Some(ctx.span_of(RECORDS)),
                ..JsonOptions::default()
            }
        }
        _ => JsonOptions::default(),
    };
    let fixed = fixed_options(ctx, args)?;
    // For delimited text and for a workbook the list of `names:` goes to the reader itself.
    if delimited || of_sheet {
        options.given = fixed.names.clone();
    }
    let mut options = ReadOptions {
        text: options,
        columns,
        workbook,
        json,
        fixed,
        sas: SasOptions {
            catalog,
            // The table of a SAS transport file, by its name.
            table: match args.get(TABLE) {
                Some(Value::Str(name)) => Some(name.trim().to_owned()),
                _ => None,
            },
            table_span: given_at(TABLE),
        },
        unpack_limit: limit,
    };
    chosen.settle(&mut options);
    let place = Place {
        path: &path,
        span: ctx.callee_span,
        file: ctx.script,
    };
    let read = chosen
        .reader
        .read(bytes, &options, &place)
        .map_err(|d| fail(*d))?;
    // The note names the file as the script does, and how it was packed.
    let note = match (&opened.packing, read.note.strip_prefix(path.as_str())) {
        (Some(Packing::Gzip), Some(rest)) => format!("{path}, unpacked,{rest}"),
        (Some(Packing::Zip(member)), Some(rest)) => format!("{path}, file {member},{rest}"),
        _ => read.note,
    };
    // What the import says, in the form it is kept in beside a copy of the frame. A Parquet
    // or an Arrow file is read in place and has no copy.
    let said = match chosen.reader.format().name {
        "parquet" | "arrow" => None,
        _ => crate::kept::encode(&note, &read.messages, |span| {
            if span == ctx.callee_span {
                return Some("call".to_string());
            }
            ctx.arg_spans
                .iter()
                .position(|arg| *arg == Some(span))
                .map(|at| format!("arg{at}"))
        }),
    };
    debug_assert!(
        crate::many::reader_said(&note)
            .is_some_and(|said| said.format().name == chosen.reader.format().name),
        "the note does not name its reader: {note}"
    );
    // Every reader fills the `source` key (section 4.3, rule 3) with the path and the BLAKE3 hash
    // of the file's bytes, the hash the run record will carry (Engine Specification, section 8.3,
    // point 10).
    // A file of a zip archive is known by the archive's hash and its own (#117). Where the
    // files hashed the bytes as they read them, that hash is the one written, so that a large
    // file is hashed once.
    // A file that `save` wrote names the engine that wrote it, so its bytes and their hash
    // change with the engine. Its frame is known by the path alone, and equal frames have
    // equal hashes under every engine (open decision #475). The run record has the hash of
    // the file, as of every file read.
    let of_the_file = || match ctx.files.hash_read(&path) {
        Some(hash) => format!("{}:{hash}", zeff_hash::ALGORITHM),
        None => zeff_hash::labelled(&packed_bytes),
    };
    let source = match (&opened.packing, &read.engine) {
        (Some(Packing::Zip(member)), Some(_)) => format!("{path}, file {member}"),
        (Some(Packing::Zip(member)), None) => format!(
            "{path} {}, file {member} {}",
            of_the_file(),
            zeff_hash::labelled(bytes)
        ),
        (_, Some(_)) => path.clone(),
        (_, None) => format!("{path} {}", of_the_file()),
    };
    let table = read.table.with_source(&source);
    // The file's bytes are let go before the copy is kept: the frame holds nothing of them,
    // and the two together with the copy on its way out are more than an import need hold.
    drop(opened);
    drop(packed_bytes);
    if let Some(said) = said {
        ctx.files.keep_import(&path, &options_key, &table, &said);
    }
    Ok(FileRead {
        table,
        note,
        messages: read.messages,
        reader: Some(chosen.reader),
    })
}

/// `widths:`, `positions:` and `names:` given as a list, for fixed-width text (#414): each
/// width a whole number other than 0, each position two whole numbers, the first character
/// and the last, counted from 1, and each name text, given once.
fn fixed_options(ctx: &CallContext<'_>, args: &Args) -> Result<FixedOptions, Fail> {
    let refuse = |at: usize, message: String, label: &str, help: &str| {
        fail(
            Diagnostic::error("Z0401", message)
                .in_file(ctx.script)
                .primary(ctx.span_of(at), label)
                .help(help),
        )
    };
    let mut fixed = FixedOptions::default();
    if args.get(WIDTHS).is_some() && args.get(POSITIONS).is_some() {
        return Err(refuse(
            POSITIONS,
            "`widths:` and `positions:` are both given".to_string(),
            "the fields placed twice",
            "give either the width of each field, `widths:`, or the first and last character of each, `positions:`",
        ));
    }
    const WIDTHS_HELP: &str = "give the width of each field in characters, as in `widths: [4, 10, 8]`. A negative width passes over that many characters";
    if let Some(value) = args.get(WIDTHS) {
        let Value::List(items) = value else {
            return Err(refuse(
                WIDTHS,
                format!(
                    "`widths:` takes a list of whole numbers, not {}",
                    article(value.type_name())
                ),
                "not a list of widths",
                WIDTHS_HELP,
            ));
        };
        let mut widths = Vec::with_capacity(items.len());
        for item in items {
            match item {
                Value::Int(0) => {
                    return Err(refuse(
                        WIDTHS,
                        "`widths:` holds a width of 0".to_string(),
                        "a field of no characters",
                        WIDTHS_HELP,
                    ));
                }
                Value::Int(w) if w.unsigned_abs() <= 1 << 30 => widths.push(*w),
                Value::Int(w) => {
                    return Err(refuse(
                        WIDTHS,
                        format!("`widths:` holds a width of {w}, wider than any line"),
                        "too wide",
                        WIDTHS_HELP,
                    ));
                }
                other => {
                    return Err(refuse(
                        WIDTHS,
                        format!(
                            "`widths:` takes whole numbers, not {}",
                            article(other.type_name())
                        ),
                        "not a width",
                        WIDTHS_HELP,
                    ));
                }
            }
        }
        if !widths.iter().any(|&w| w > 0) {
            return Err(refuse(
                WIDTHS,
                "`widths:` gives no field to read".to_string(),
                "no positive width",
                WIDTHS_HELP,
            ));
        }
        fixed.widths = Some(widths);
    }
    const POSITIONS_HELP: &str = "give the first and last character of each field, counted from 1, as in `positions: [[1, 4], [5, 14]]`";
    if let Some(value) = args.get(POSITIONS) {
        let pairs = match value {
            Value::List(items) if !items.is_empty() => items,
            other => {
                return Err(refuse(
                    POSITIONS,
                    match other {
                        Value::List(_) => "`positions:` gives no field to read".to_string(),
                        other => format!(
                            "`positions:` takes a list of pairs, not {}",
                            article(other.type_name())
                        ),
                    },
                    "not a list of positions",
                    POSITIONS_HELP,
                ));
            }
        };
        let mut positions = Vec::with_capacity(pairs.len());
        for (i, pair) in pairs.iter().enumerate() {
            let field = format!("field {}", count((i + 1) as u64));
            let (first, last) = match pair {
                Value::List(two) => match two.as_slice() {
                    [Value::Int(first), Value::Int(last)] => (*first, *last),
                    _ => {
                        return Err(refuse(
                            POSITIONS,
                            format!("{field} of `positions:` is not two whole numbers"),
                            "a first and a last character for each field",
                            POSITIONS_HELP,
                        ));
                    }
                },
                other => {
                    return Err(refuse(
                        POSITIONS,
                        format!(
                            "{field} of `positions:` is {}, not a pair",
                            article(other.type_name())
                        ),
                        "a first and a last character for each field",
                        POSITIONS_HELP,
                    ));
                }
            };
            if first < 1 || last < first || last > 1 << 30 {
                return Err(refuse(
                    POSITIONS,
                    format!("{field} of `positions:` runs from character {first} to {last}"),
                    "not a run of characters",
                    if first < 1 {
                        "characters are counted from 1, the first of the line"
                    } else {
                        "the last character of a field is at or after its first"
                    },
                ));
            }
            positions.push((first as usize, last as usize));
        }
        fixed.positions = Some(positions);
    }
    if let Some(Value::List(items)) = args.get(NAMES) {
        let mut names: Vec<String> = Vec::with_capacity(items.len());
        for item in items {
            let Value::Str(name) = item else {
                return Err(refuse(
                    NAMES,
                    format!(
                        "`names:` takes names as text, not {}",
                        article(item.type_name())
                    ),
                    "not a name",
                    "write each name in quotes, as in `names: [\"id\", \"wage\"]`",
                ));
            };
            if name.trim().is_empty() {
                return Err(refuse(
                    NAMES,
                    "`names:` holds an empty name".to_string(),
                    "a name of no characters",
                    "give each column a name",
                ));
            }
            if names.contains(name) {
                return Err(refuse(
                    NAMES,
                    format!("`names:` gives `{name}` twice"),
                    "each name once",
                    "give each column a name of its own",
                ));
            }
            // Two names that differ only in case would be confused, as two of a header's
            // would (Z0605): the list is the call's, so it is refused here, as the call's.
            if let Some(other) = names
                .iter()
                .find(|other| other.to_lowercase() == name.to_lowercase())
            {
                return Err(refuse(
                    NAMES,
                    format!("`names:` gives `{other}` and `{name}`, which differ only in case"),
                    "two names that would be confused",
                    "names are case-sensitive, so give each a name that differs by more than its case",
                ));
            }
            names.push(name.clone());
        }
        fixed.names = Some(names);
        fixed.names_span = Some(ctx.span_of(NAMES));
    }
    Ok(fixed)
}

/// The one note every import prints (Language Reference, section 6.1): the format read, and
/// what it carried and could not. The format is named by the delimiter the file was read with
/// (open decision #325): commas are CSV, tabs TSV, and anything else delimited text with its
/// delimiter, as a semicolon or a space. Each carries values alone.
pub fn format_note(path: &str, rows: usize, cols: usize, delim: u8) -> String {
    let (read_as, format) = match delim {
        b',' => ("CSV".to_string(), "CSV"),
        b'\t' => ("TSV".to_string(), "TSV"),
        b' ' => ("text delimited by spaces".to_string(), "delimited text"),
        other => (
            format!("text delimited by `{}`", other as char),
            "delimited text",
        ),
    };
    format!(
        "{path} read as {read_as}: {} {} × {} {}, types guessed. {} carries no labels, value labels or categories",
        count(rows as u64),
        if rows == 1 { "row" } else { "rows" },
        count(cols as u64),
        if cols == 1 { "variable" } else { "variables" },
        // The second sentence opens with the format's name: `CSV`, or `Delimited text`.
        {
            let mut chars = format.chars();
            chars.next().map_or(String::new(), |first| {
                first.to_uppercase().chain(chars).collect()
            })
        }
    )
}

fn article(type_name: &str) -> String {
    // `NA` is said letter by letter, so it takes `an`.
    let vowel = type_name == "NA"
        || type_name.starts_with(['A', 'E', 'I', 'O', 'U', 'a', 'e', 'i', 'o', 'u']);
    format!("{} {type_name}", if vowel { "an" } else { "a" })
}

/// An argument the checker should have refused: a bug in Zeff, not in the script (Z9001).
fn internal(ctx: &CallContext<'_>, what: &str) -> Fail {
    fail(
        Diagnostic::error(
            "Z9001",
            format!("internal error: this is a bug in Zeff, not in your script ({what})"),
        )
        .in_file(ctx.script)
        .primary(ctx.callee_span, "the call that failed"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reader::position;

    #[test]
    fn the_positions_are_those_of_the_parameters_the_readers_give() {
        for (name, at) in [
            ("path", PATH),
            ("format", FORMAT),
            ("file", FILE),
            ("delim", DELIM),
            ("quote", QUOTE),
            ("decimal", DECIMAL),
            ("header", HEADER),
            ("skip", SKIP),
            ("sheet", SHEET),
            ("range", RANGE),
            ("widths", WIDTHS),
            ("positions", POSITIONS),
            ("columns", COLUMNS),
            ("records", RECORDS),
            ("catalog", CATALOG),
            ("table", TABLE),
            ("encoding", ENCODING),
            ("na_values", NA_VALUES),
            ("types", TYPES),
            ("names", NAMES),
            ("thousands", THOUSANDS),
            ("max_files", MAX_FILES),
        ] {
            assert_eq!(position(name), at, "{name}");
        }
        assert_eq!(crate::reader::import_params().len(), 22);
    }
}
