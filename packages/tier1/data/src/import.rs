//! `import(path, ...)`: read a data file into a frame (Language Reference, section 6.1).

use crate::csv::{CsvOptions, NameRule, TypeSpec};
use crate::reader::{
    Asked, JsonOptions, Place, ReadOptions, Refused, WorkbookOptions, choose, format_named,
    import_params, not_taken,
};
use zeff_columns::workbook::Sheet;
use zeff_core::display::format_float;
use zeff_core::runtime::{Args, CallContext, Fail, fail};
use zeff_core::value::{Frame, Value};
use zeff_dates::DateFormat;
use zeff_diagnostics::{Diagnostic, count};

/// The positions of `import`'s parameters, which `reader::import_params` puts together from
/// the readers' options (a test below holds the two to one another).
const PATH: usize = 0;
const FORMAT: usize = 1;
const DELIM: usize = 2;
const QUOTE: usize = 3;
const DECIMAL: usize = 4;
const HEADER: usize = 5;
const SKIP: usize = 6;
const SHEET: usize = 7;
const RANGE: usize = 8;
const COLUMNS: usize = 9;
const RECORDS: usize = 10;
const ENCODING: usize = 11;
const NA_VALUES: usize = 12;
const TYPES: usize = 13;
const NAMES: usize = 14;
const THOUSANDS: usize = 15;

pub fn import(ctx: &mut CallContext<'_>, mut args: Args) -> Result<Value, Fail> {
    let Some(Value::Str(path)) = args.take(PATH) else {
        return Err(internal(ctx, "import was called without a path"));
    };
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
                Value::Float(x) => shortest(*x),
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
    let bytes = ctx.files.read(&path, path_span, ctx.script)?;
    let chosen = choose(&path, given.as_deref(), &bytes).map_err(|r| refused(ctx, r))?;
    // An option the reader chosen does not take is refused by name, never passed over.
    for (at, param) in import_params().iter().enumerate().skip(FORMAT + 1) {
        if args.get(at).is_none() {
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
    let columns = match crate::verbs::vars_of(&args, COLUMNS) {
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
            }
        }
        _ => JsonOptions::default(),
    };
    let mut options = ReadOptions {
        text: options,
        columns,
        workbook,
        json,
    };
    chosen.settle(&mut options);
    let place = Place {
        path: &path,
        span: ctx.callee_span,
        file: ctx.script,
    };
    let read = chosen
        .reader
        .read(&bytes, &options, &place)
        .map_err(|d| fail(*d))?;
    ctx.message(Diagnostic::plain_note(read.note));
    for message in read.messages {
        ctx.message(message);
    }
    // Every reader fills the `source` key (section 4.3, rule 3) with the path and the BLAKE3 hash
    // of the file's bytes, the hash the run record will carry (Engine Specification, section 8.3,
    // point 10).
    let source = format!("{path} {}", zeff_hash::labelled(&bytes));
    Ok(Value::Frame(Frame::new(read.table.with_source(&source))))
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

/// The shortest text that reads back to the same number, for a code given as a Float.
fn shortest(x: f64) -> String {
    if x.fract() == 0.0 && x.abs() < 1e15 {
        format!("{x:.0}")
    } else {
        format_float(x)
    }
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
            ("delim", DELIM),
            ("quote", QUOTE),
            ("decimal", DECIMAL),
            ("header", HEADER),
            ("skip", SKIP),
            ("sheet", SHEET),
            ("range", RANGE),
            ("columns", COLUMNS),
            ("records", RECORDS),
            ("encoding", ENCODING),
            ("na_values", NA_VALUES),
            ("types", TYPES),
            ("names", NAMES),
            ("thousands", THOUSANDS),
        ] {
            assert_eq!(position(name), at, "{name}");
        }
        assert_eq!(crate::reader::import_params().len(), 16);
    }
}
