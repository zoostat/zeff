//! The reader of release 0.10.0, kept as the reference the chunked reader is held to (release
//! 0.11.0, step 16). It is the plainest reading of the rules: every field of the file copied
//! into its own text, then each column built by a walk over every row. It is slow and takes
//! ten times the file in memory, which is why it was replaced (open decision #339), and it is
//! easy to see right, which is why it is kept: the tests below read the same bytes with both
//! and ask for the same frame, bit for bit, the same notes, and the same refusal.
//!
//! Nothing here is used outside the tests, and what the new reader changed has its copy here
//! as it was, so that the two share only what neither changed.
//!
//! Step 17 changed what a reading says, and this reader says it too, the plain way: the count
//! of each missing code is taken where each cell is classified, every column is built so that
//! each one that does not fit is named, and the rows with the replacement character are found
//! by a look at every record. The naming of a column without a name, and the wording of the
//! notes and warnings, are shared.

use super::*;
use zeff_columns::{Column, Table};

/// A record with its two numbers (open decision #326). Its line is numbered as a text editor
/// numbers lines: the first line of the file is line 1, a skipped line counts, the header
/// counts, and a record with a quoted line break is numbered by its first line. Its row is the
/// data row, as everywhere else in Zeff: the first record after the header is row 1, a blank
/// line is no row, and a value that spans lines makes one row of them. The two come far apart
/// in a file of text fields, so a message gives both.
struct Record {
    line: usize,
    row: usize,
    fields: Vec<String>,
}

struct Split {
    records: Vec<Record>,
    blank_rows: usize,
}

/// A line with nothing on it but white space. A quoted empty value, `""`, is a value.
fn is_blank(fields: &[String], saw_quote: bool) -> bool {
    !saw_quote && fields.len() == 1 && fields[0].trim().is_empty()
}

/// Split the body of a file into records. Delimiters and quotes are ASCII, and no byte of a
/// multi-byte UTF-8 character is ASCII, so the bytes can be scanned before the text is decoded.
fn split_records(
    bytes: &[u8],
    delim: u8,
    quote: Option<u8>,
    first_row: usize,
) -> Result<Split, CsvError> {
    let mut records = Vec::new();
    let mut blank_rows = 0;
    let n = bytes.len();
    let mut i = 0;
    let mut row = first_row;
    let at_line_end = |i: usize| {
        i >= n || bytes[i] == b'\n' || (bytes[i] == b'\r' && i + 1 < n && bytes[i + 1] == b'\n')
    };
    while i < n {
        let start_row = row;
        let mut fields: Vec<String> = Vec::new();
        let mut saw_quote = false;
        loop {
            let mut field: Vec<u8> = Vec::new();
            if i < n && quote == Some(bytes[i]) {
                let q = bytes[i];
                saw_quote = true;
                i += 1;
                loop {
                    if i >= n {
                        return Err(CsvError::UnclosedQuote { line: start_row });
                    }
                    match bytes[i] {
                        b if b == q && i + 1 < n && bytes[i + 1] == q => {
                            field.push(q);
                            i += 2;
                        }
                        b if b == q => {
                            i += 1;
                            break;
                        }
                        b => {
                            if b == b'\n' {
                                row += 1;
                            }
                            field.push(b);
                            i += 1;
                        }
                    }
                }
                // Text after the closing quote is kept, as most readers keep it.
                while i < n && bytes[i] != delim && !at_line_end(i) {
                    field.push(bytes[i]);
                    i += 1;
                }
            } else {
                while i < n && bytes[i] != delim && !at_line_end(i) {
                    field.push(bytes[i]);
                    i += 1;
                }
            }
            fields
                .push(String::from_utf8(field).map_err(|_| CsvError::NotUtf8 { line: start_row })?);
            if i < n && bytes[i] == delim {
                i += 1;
                if i >= n || at_line_end(i) {
                    // A delimiter at the end of the line ends an empty last field.
                    fields.push(String::new());
                    break;
                }
                continue;
            }
            break;
        }
        if i < n && bytes[i] == b'\r' {
            i += 1;
        }
        if i < n && bytes[i] == b'\n' {
            i += 1;
        }
        row += 1;
        if is_blank(&fields, saw_quote) {
            blank_rows += 1;
        } else {
            records.push(Record {
                line: start_row,
                row: records.len() + 1,
                fields,
            });
        }
    }
    Ok(Split {
        records,
        blank_rows,
    })
}

struct NaValue {
    text: String,
    number: Option<f64>,
    /// The whole number the code is written as, where it is written as one (step 55a4).
    whole: Option<(bool, String)>,
}

/// A text written as a whole number, the plain way: the text as Zeff writes numbers, a
/// sign or none, and digits alone. It gives whether the number is below zero and its digits
/// without the zeros in front. Zero has no digits left and no sign.
fn whole_number(text: &str, fmt: &NumberFormat) -> Option<(bool, String)> {
    let text = fmt.normalise(text)?;
    let digits = text.strip_prefix(['-', '+']).unwrap_or(&text);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let digits = digits.trim_start_matches('0');
    Some((
        text.starts_with('-') && !digits.is_empty(),
        digits.to_string(),
    ))
}

enum Cell<'a> {
    /// Empty, `NA` or `.`, by position in [`MISSING_CODES`].
    Missing(usize),
    /// One of the `na_values:`, by position in the option.
    NaValue(usize),
    /// A value; the text trimmed of white space, for numbers, dates and words.
    Value(&'a str),
}

fn classify<'a>(raw: &'a str, na_values: &[NaValue], fmt: &NumberFormat) -> Cell<'a> {
    let trimmed = raw.trim();
    if let Some(code) = ["", "NA", "."].iter().position(|code| *code == trimmed) {
        return Cell::Missing(code);
    }
    let number = parse_float(trimmed, fmt);
    let whole = whole_number(trimmed, fmt);
    for (i, na) in na_values.iter().enumerate() {
        // Two whole numbers are the same by their digits, any other two numbers as Floats.
        let same_number = match (&na.whole, &whole) {
            (Some(code), Some(cell)) => code == cell,
            _ => na.number.is_some() && na.number == number,
        };
        if na.text == trimmed || same_number {
            return Cell::NaValue(i);
        }
    }
    Cell::Value(trimmed)
}

fn parse_bool(text: &str) -> Option<bool> {
    if text.eq_ignore_ascii_case("true") {
        Some(true)
    } else if text.eq_ignore_ascii_case("false") {
        Some(false)
    } else {
        None
    }
}

/// A whole decimal number with an optional minus sign, within 64 bits (section 3.7), grouped
/// digits allowed where `fmt` has a separator.
fn parse_int(text: &str, fmt: &NumberFormat) -> Option<i64> {
    let text = fmt.normalise(text)?;
    let digits = text.strip_prefix('-').unwrap_or(&text);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// A decimal or scientific number (`4.2e1`, `.5`, `-1e-6`), or the words `Inf`, `-Inf` and
/// `NaN` in any case, as R and Python write them; the decimal mark and grouped digits as `fmt`
/// says (`decimal:` and `thousands:`), so that `1,5` and `1.234,5` are numbers in a file with a
/// decimal comma and a `.` separator.
fn parse_float(text: &str, fmt: &NumberFormat) -> Option<f64> {
    let normalised = fmt.normalise(text)?;
    let text = normalised.as_ref();
    let unsigned = text.strip_prefix(['-', '+']).unwrap_or(text);
    if unsigned.eq_ignore_ascii_case("inf") || unsigned.eq_ignore_ascii_case("infinity") {
        return Some(if text.starts_with('-') {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        });
    }
    if unsigned.eq_ignore_ascii_case("nan") {
        return Some(f64::NAN);
    }
    let numeric = text
        .bytes()
        .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'-' | b'+' | b'e' | b'E'));
    if numeric { text.parse().ok() } else { None }
}

/// The type the first rows of a column suggest.
fn guess<'a>(values: impl Iterator<Item = &'a str>, fmt: &NumberFormat) -> ColumnType {
    let (mut bool_ok, mut int_ok, mut float_ok, mut date_ok, mut datetime_ok) =
        (true, true, true, true, true);
    let mut any = false;
    for value in values {
        any = true;
        bool_ok = bool_ok && parse_bool(value).is_some();
        int_ok = int_ok && parse_int(value, fmt).is_some();
        float_ok = float_ok && parse_float(value, fmt).is_some();
        date_ok = date_ok && parse_iso_date(value).is_some();
        datetime_ok = datetime_ok && parse_iso_datetime(value).is_some();
        if !(bool_ok || int_ok || float_ok || date_ok || datetime_ok) {
            return ColumnType::Str;
        }
    }
    if !any {
        return ColumnType::Str;
    }
    if bool_ok {
        ColumnType::Bool
    } else if int_ok {
        ColumnType::Int
    } else if float_ok {
        ColumnType::Float
    } else if date_ok {
        ColumnType::Date
    } else if datetime_ok {
        ColumnType::DateTime
    } else {
        ColumnType::Str
    }
}

fn read(bytes: &[u8], options: &CsvOptions, full: bool) -> Result<CsvRead, CsvError> {
    let mut messages: Vec<Diagnostic> = Vec::new();

    let decoded = decode(bytes, options)?;
    let bytes: &[u8] = &decoded;
    let body = match bytes.strip_prefix(b"\xEF\xBB\xBF") {
        Some(rest) => {
            messages.push(Diagnostic::plain_note(
                "a byte-order mark at the start of the file was removed",
            ));
            rest
        }
        None => bytes,
    };
    // The Ctrl-Z characters that end a file of DOS, counted from the end by a walk of this
    // reader's own.
    let mut end = body.len();
    while end > 0 && body[end - 1] == 0x1A {
        end -= 1;
    }
    if end < body.len() {
        messages.push(super::dos_end_note(body.len() - end));
    }
    let body = &body[..end];
    let body = &body[skip_lines(body, options.skip)..];

    // With a decimal comma the comma cannot be the delimiter: `;` is the default then.
    let usual = if options.numbers.decimal == b',' {
        b';'
    } else {
        b','
    };
    let delim = match options.delim {
        Some(d) => d,
        None => match detect_delimiter(body, options.quote) {
            Some(b'\t') => {
                messages.push(Diagnostic::plain_note(
                    "delimiter tab detected from the first line",
                ));
                b'\t'
            }
            Some(d) => {
                messages.push(Diagnostic::plain_note(format!(
                    "delimiter `{}` detected from the first line",
                    d as char
                )));
                d
            }
            None => usual,
        },
    };

    let Split {
        mut records,
        blank_rows,
    } = split_records(body, delim, options.quote, options.skip + 1)?;
    // The header is no data row: the record after it is row 1.
    if options.header {
        for record in &mut records {
            record.row -= 1;
        }
    }
    if blank_rows > 0 {
        messages.push(Diagnostic::plain_note(format!(
            "{} blank {} skipped",
            count(blank_rows as u64),
            if blank_rows == 1 { "line" } else { "lines" }
        )));
    }

    // The header and the names.
    let (originals, data): (Vec<String>, &[Record]) = if options.header {
        let Some((header, data)) = records.split_first() else {
            return Err(CsvError::NoHeader);
        };
        (header.fields.clone(), data)
    } else {
        let width = records.first().map_or(0, |r| r.fields.len());
        ((1..=width).map(|i| format!("v{i}")).collect(), &records[..])
    };
    // The names `names:` gives, where it gives a list (open decision #466).
    let originals = match &options.given {
        Some(given) if given.len() != originals.len() => {
            return Err(CsvError::NamesCount {
                given: given.len(),
                found: originals.len(),
            });
        }
        Some(given) => given.clone(),
        None => originals,
    };
    let names = name_columns(&originals, options, &mut messages)?;

    for record in data {
        if record.fields.len() != names.len() {
            return Err(CsvError::FieldCount {
                row: record.row,
                line: record.line,
                found: record.fields.len(),
                expected: names.len(),
            });
        }
    }

    // Declared types.
    let mut declared: BTreeMap<usize, TypeSpec> = BTreeMap::new();
    for (name, spec) in &options.types {
        // By the name the script will use, or by the header as the file writes it.
        let Some(position) = names
            .iter()
            .position(|n| n == name)
            .or_else(|| originals.iter().position(|n| n == name))
        else {
            return Err(CsvError::NoSuchColumn {
                name: name.clone(),
                candidates: names.clone(),
            });
        };
        declared.insert(position, spec.clone());
    }

    let na_values: Vec<NaValue> = options
        .na_values
        .iter()
        .map(|t| NaValue {
            text: t.trim().to_string(),
            number: parse_float(t.trim(), &options.numbers),
            whole: whole_number(t.trim(), &options.numbers),
        })
        .collect();

    // Guessed types, from the first rows. A column with no value in them is guessed from its
    // first values, wherever they stand (open decision #458; release 0.12.0, step 12a).
    let mut specs: Vec<TypeSpec> = Vec::with_capacity(names.len());
    let mut late: Vec<Late> = vec![Late::No; names.len()];
    for (c, _) in names.iter().enumerate() {
        let spec = match declared.get(&c) {
            Some(spec) => spec.clone(),
            None => {
                let na = na_values.as_slice();
                let fmt = &options.numbers;
                if data
                    .iter()
                    .take(GUESS_ROWS)
                    .any(|r| value_of(r, c, na, fmt).is_some())
                {
                    let sample = data
                        .iter()
                        .take(GUESS_ROWS)
                        .filter_map(|r| value_of(r, c, na, fmt));
                    TypeSpec::guessed(guess(sample, fmt))
                } else {
                    late[c] = match data.iter().find(|r| value_of(r, c, na, fmt).is_some()) {
                        Some(first) => Late::From {
                            row: first.row,
                            line: first.line,
                        },
                        None if data.is_empty() => Late::No,
                        None => Late::Never,
                    };
                    let sample = data
                        .iter()
                        .filter_map(|r| value_of(r, c, na, fmt))
                        .take(GUESS_ROWS);
                    TypeSpec::guessed(guess(sample, fmt))
                }
            }
        };
        specs.push(spec);
    }
    let mut schema = Schema {
        names: names.clone(),
        types: specs.iter().map(TypeSpec::column_type).collect(),
    };

    if !full {
        return Ok(CsvRead {
            delim,
            table: Table::new(Vec::new()).unwrap_or_else(|_| unreachable!()),
            schema,
            messages,
        });
    }

    let mut columns: Vec<(String, Column)> = Vec::with_capacity(names.len());
    let mut misfits: Vec<NotFitting> = Vec::new();
    for (c, name) in names.iter().enumerate() {
        let built = build_column(
            data,
            c,
            name,
            &specs[c],
            declared.contains_key(&c),
            matches!(late[c], Late::From { .. }),
            &na_values,
            options,
            &mut messages,
        );
        let column = match built {
            Ok(column) => column,
            // Every column that does not fit is named (step 17).
            Err(CsvError::DoesNotFit {
                row,
                line,
                column,
                value,
                ty,
                declared,
                late,
                ..
            }) => {
                misfits.push(NotFitting {
                    row,
                    line,
                    column,
                    value,
                    ty,
                    declared,
                    late,
                });
                continue;
            }
            Err(error) => return Err(error),
        };
        // The type the column was read as: a guessed `Int` may have been widened to `Float`
        // by a decimal beyond the rows the guess looked at (open decision #169).
        schema.types[c] = column.ty();
        columns.push((name.clone(), column));
    }
    if !misfits.is_empty() {
        let first = misfits.remove(0);
        return Err(CsvError::DoesNotFit {
            row: first.row,
            line: first.line,
            column: first.column,
            value: first.value,
            ty: first.ty,
            declared: first.declared,
            late: first.late,
            others: misfits,
        });
    }
    late_notes(&names, &late, &schema.types, &mut messages);
    let table = Table::new(columns).map_err(|e| match e {
        zeff_columns::TableError::DuplicateName(name) => CsvError::RepeatedName {
            name,
            positions: (0, 0),
        },
        zeff_columns::TableError::LengthMismatch { .. } => CsvError::NoHeader,
    })?;
    // The warnings on the whole file (step 17): one column of spaced values, and the rows
    // whose text holds the replacement character.
    let header = originals
        .first()
        .filter(|_| options.header)
        .map(String::as_str);
    messages.extend(spaced_values_warning(
        &table,
        header,
        options.delim.is_some(),
    ));
    let replaced: Vec<&Record> = data
        .iter()
        .filter(|record| {
            specs.iter().enumerate().any(|(c, spec)| {
                *spec == TypeSpec::Str
                    && matches!(
                        classify(&record.fields[c], &na_values, &options.numbers),
                        Cell::Value(_)
                    )
                    && record.fields[c].contains('\u{FFFD}')
            })
        })
        .collect();
    if let Some(first) = replaced.first() {
        messages.push(replacement_warning(replaced.len(), first.row, first.line));
    }
    Ok(CsvRead {
        delim,
        table,
        schema,
        messages,
    })
}

/// The value a record has in a column, where it has one: not a missing code, and not one of
/// the `na_values:`.
fn value_of<'a>(
    record: &'a Record,
    c: usize,
    na_values: &[NaValue],
    fmt: &NumberFormat,
) -> Option<&'a str> {
    match classify(&record.fields[c], na_values, fmt) {
        Cell::Value(v) => Some(v),
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
fn build_column(
    data: &[Record],
    c: usize,
    name: &str,
    spec: &TypeSpec,
    declared: bool,
    late: bool,
    na_values: &[NaValue],
    options: &CsvOptions,
    messages: &mut Vec<Diagnostic>,
) -> Result<Column, CsvError> {
    let ty = spec.column_type();
    let mut na_hits: BTreeMap<usize, usize> = BTreeMap::new();
    let mut codes = [0usize; 3];
    let mut nan_count = 0usize;
    let (mut utc, mut moved) = (0usize, 0usize);
    let does_not_fit = |record: &Record, value: &str| CsvError::DoesNotFit {
        row: record.row,
        line: record.line,
        column: name.to_string(),
        value: value.to_string(),
        ty,
        declared,
        late,
        others: Vec::new(),
    };

    // Each cell as either a value to parse or a missing value.
    let mut cells: Vec<Option<&str>> = Vec::with_capacity(data.len());
    for record in data {
        cells.push(
            match classify(&record.fields[c], na_values, &options.numbers) {
                Cell::Missing(code) => {
                    codes[code] += 1;
                    None
                }
                Cell::NaValue(i) => {
                    *na_hits.entry(i).or_insert(0) += 1;
                    None
                }
                Cell::Value(v) => Some(v),
            },
        );
    }

    let column = match spec {
        TypeSpec::Bool => {
            let mut out = Vec::with_capacity(data.len());
            for (record, cell) in data.iter().zip(&cells) {
                out.push(match cell {
                    None => None,
                    Some(v) => Some(parse_bool(v).ok_or_else(|| does_not_fit(record, v))?),
                });
            }
            Column::bools(out)
        }
        TypeSpec::Int => {
            let mut out: Vec<Option<i64>> = Vec::with_capacity(data.len());
            // A column guessed as whole numbers from its first rows may hold a decimal further
            // down: it is then the column of Floats it would have been guessed as had that
            // value stood among the first rows, and a note names the row (open decision #169;
            // release 0.9.0, step 32b). A declared `Int` is kept to: there a decimal stops
            // the import, as text does in any numeric column.
            let mut widened_at: Option<usize> = None;
            for (at, (record, cell)) in data.iter().zip(&cells).enumerate() {
                match cell {
                    None => out.push(None),
                    Some(v) => match parse_int(v, &options.numbers) {
                        Some(k) => out.push(Some(k)),
                        None if !declared && parse_float(v, &options.numbers).is_some() => {
                            widened_at = Some(at);
                            break;
                        }
                        None => return Err(does_not_fit(record, v)),
                    },
                }
            }
            match widened_at {
                None => Column::ints(out),
                Some(at) => {
                    let mut floats: Vec<Option<f64>> =
                        out.into_iter().map(|k| k.map(|k| k as f64)).collect();
                    for (record, cell) in data[at..].iter().zip(&cells[at..]) {
                        floats.push(match cell {
                            None => None,
                            Some(v) => {
                                let x = parse_float(v, &options.numbers)
                                    .ok_or_else(|| does_not_fit(record, v))?;
                                if x.is_nan() {
                                    nan_count += 1;
                                    None
                                } else {
                                    Some(x)
                                }
                            }
                        });
                    }
                    messages.push(Diagnostic::plain_note(format!(
                        "{} read as Float: its first {} {} hold whole numbers, and {} holds {}",
                        shown(name),
                        count(GUESS_ROWS as u64),
                        if late { "values" } else { "rows" },
                        row_and_line(data[at].row, data[at].line),
                        cells[at].unwrap_or_default().trim()
                    )));
                    Column::floats(floats).0
                }
            }
        }
        TypeSpec::Float => {
            let mut out = Vec::with_capacity(data.len());
            for (record, cell) in data.iter().zip(&cells) {
                out.push(match cell {
                    None => None,
                    Some(v) => {
                        let x = parse_float(v, &options.numbers)
                            .ok_or_else(|| does_not_fit(record, v))?;
                        if x.is_nan() {
                            nan_count += 1;
                            None
                        } else {
                            Some(x)
                        }
                    }
                });
            }
            Column::floats(out).0
        }
        TypeSpec::Str => {
            // Text keeps its spaces; only the missing markers are recognised trimmed.
            let values: Vec<Option<&str>> = data
                .iter()
                .zip(&cells)
                .map(|(r, cell)| cell.map(|_| r.fields[c].as_str()))
                .collect();
            if !declared {
                date_like_note(name, cells.iter().flatten().copied(), messages);
            }
            normalisation_warning(name, values.iter().flatten().copied(), messages);
            Column::strs(values)
        }
        TypeSpec::Date(format) => {
            let mut out = Vec::with_capacity(data.len());
            for (record, cell) in data.iter().zip(&cells) {
                out.push(match cell {
                    None => None,
                    Some(v) => {
                        let days = match format {
                            Some(f) => f.parse_date(v),
                            None => parse_iso_date(v),
                        };
                        Some(days.ok_or_else(|| does_not_fit(record, v))?)
                    }
                });
            }
            Column::dates(out)
        }
        TypeSpec::DateTime(format) => {
            let mut out = Vec::with_capacity(data.len());
            for (record, cell) in data.iter().zip(&cells) {
                out.push(match cell {
                    None => None,
                    Some(v) => {
                        let micros = match format {
                            Some(f) => f.parse_datetime(v),
                            None => parse_iso_datetime(v).map(|p| {
                                // Marked as UTC, or moved to it (open decision #459).
                                if p.moved {
                                    moved += 1;
                                } else if p.had_offset {
                                    utc += 1;
                                }
                                p.micros
                            }),
                        };
                        Some(micros.ok_or_else(|| does_not_fit(record, v))?)
                    }
                });
            }
            Column::datetimes(out)
        }
    };

    messages.extend(missing_codes_note(name, codes));
    if !na_hits.is_empty() {
        let total: usize = na_hits.values().sum();
        // A code with a line break in it is written on the note's one line.
        let which: Vec<String> = na_hits
            .keys()
            .map(|i| escaped(options.na_values[*i].as_str()))
            .collect();
        messages.push(Diagnostic::plain_note(format!(
            "{} {} of {} read as NA from na_values {}",
            count(total as u64),
            if total == 1 { "value" } else { "values" },
            shown(name),
            which.join(", ")
        )));
    }
    if nan_count > 0 {
        messages.push(Diagnostic::plain_note(format!(
            "{} {} of {} read as NA from NaN",
            count(nan_count as u64),
            if nan_count == 1 { "value" } else { "values" },
            shown(name)
        )));
    }
    offset_notes(name, Offsets { utc, moved }, messages);
    Ok(column)
}

/// Read a file in full, as release 0.10.0 read it.
pub(super) fn read_csv(bytes: &[u8], options: &CsvOptions) -> Result<CsvRead, CsvError> {
    read(bytes, options, true)
}

/// The names and types of a file's columns, as release 0.10.0 found them.
pub(super) fn csv_schema(
    bytes: &[u8],
    options: &CsvOptions,
) -> Result<(Schema, Vec<Diagnostic>), CsvError> {
    let CsvRead {
        schema, messages, ..
    } = read(bytes, options, false)?;
    Ok((schema, messages))
}

/// The records of a file as text, as release 0.10.0 split them.
pub(super) fn parse_records_with(
    bytes: &[u8],
    options: &CsvOptions,
) -> Result<Vec<Vec<String>>, CsvError> {
    let decoded = decode(bytes, options)?;
    let body = decoded.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&decoded);
    let mut end = body.len();
    while end > 0 && body[end - 1] == 0x1A {
        end -= 1;
    }
    let body = &body[..end];
    let delim = options
        .delim
        .or_else(|| detect_delimiter(body, options.quote))
        .unwrap_or(b',');
    Ok(split_records(body, delim, options.quote, 1)?
        .records
        .into_iter()
        .map(|r| r.fields)
        .collect())
}

// ----- the chunked reader held to this one -----

mod held {
    use super::super::{
        CHUNK_BYTES, CsvError, CsvOptions, CsvRead, Guess, NaValues, NameRule, NumberFormat,
        Schema, TypeSpec, read,
    };
    use proptest::prelude::*;
    use zeff_columns::{Column, ColumnType, Value};
    use zeff_dates::DateFormat;
    use zeff_diagnostics::Diagnostic;

    /// The number of cases of a property run: the usual number, multiplied by
    /// `ZEFF_PROPERTY_MULTIPLIER` when the nightly job sets it (testing handbook, section 2.2).
    fn property_cases(usual: u32) -> u32 {
        std::env::var("ZEFF_PROPERTY_MULTIPLIER")
            .ok()
            .and_then(|m| m.parse::<u32>().ok())
            .map_or(usual, |m| usual.saturating_mul(m))
    }

    /// Everything a reading gives, in a form two readings are compared in: the frame as the
    /// bytes of the Arrow file written from it, and cell by cell with the bits of every
    /// Float; the columns' names and types; the notes; the delimiter.
    #[derive(Debug, PartialEq)]
    struct Frame {
        file: Option<Vec<u8>>,
        columns: Vec<(String, Column)>,
        floats: Vec<Option<Vec<Option<u64>>>>,
        schema: Schema,
        messages: Vec<Diagnostic>,
        delim: u8,
    }

    fn frame(read: Result<CsvRead, CsvError>) -> Result<Frame, CsvError> {
        read.map(|read| Frame {
            file: zeff_columns::write_ipc(&read.table).ok(),
            columns: read
                .table
                .columns()
                .map(|(name, column)| (name.clone(), column.clone()))
                .collect(),
            floats: read
                .table
                .columns()
                .map(|(_, column)| {
                    column
                        .as_floats()
                        .map(|values| values.map(|x| x.map(f64::to_bits)).collect())
                })
                .collect(),
            schema: read.schema,
            messages: read.messages,
            delim: read.delim,
        })
    }

    /// The chunk sizes a file of `len` bytes is read at: every size for a short file, so that
    /// a chunk ends at every byte it can end at, and a spread of sizes for a longer one.
    fn chunk_sizes(len: usize) -> Vec<usize> {
        let mut sizes: Vec<usize> = if len <= 80 {
            (1..=len + 1).collect()
        } else {
            vec![1, 2, 3, 5, 8, 13, 31, 64, 257, 1000, 4096, len - 1, len]
        };
        sizes.push(CHUNK_BYTES);
        sizes
    }

    /// `bytes` read with `options` by the reader of 0.10.0 and by the chunked reader at each
    /// of `sizes`: the same frame or the same refusal, the same names and types from the
    /// reading that stops at them, and the same records as text.
    fn agree(bytes: &[u8], options: &CsvOptions, sizes: &[usize]) -> Result<(), String> {
        let shown = || {
            format!(
                "the file {:?} with {options:?}",
                String::from_utf8_lossy(bytes)
            )
        };
        let before = frame(super::read_csv(bytes, options));
        for &size in sizes {
            let now = frame(read(bytes, options, true, size));
            if now != before {
                return Err(format!(
                    "{} in chunks of {size} bytes\nbefore: {before:?}\n   now: {now:?}",
                    shown()
                ));
            }
        }
        let before = super::csv_schema(bytes, options);
        for &size in sizes.iter().take(3) {
            let now = read(bytes, options, false, size).map(|read| (read.schema, read.messages));
            if now != before {
                return Err(format!(
                    "the names and types of {}\nbefore: {before:?}\n   now: {now:?}",
                    shown()
                ));
            }
        }
        let before = super::parse_records_with(bytes, options);
        let now = super::super::parse_records_with(bytes, options);
        if now != before {
            return Err(format!(
                "the records of {}\nbefore: {before:?}\n   now: {now:?}",
                shown()
            ));
        }
        Ok(())
    }

    /// The options a hand-written case is read with, besides the defaults.
    fn variants() -> Vec<CsvOptions> {
        let base = CsvOptions::default;
        vec![
            base(),
            CsvOptions {
                header: false,
                ..base()
            },
            CsvOptions { skip: 1, ..base() },
            CsvOptions {
                quote: None,
                ..base()
            },
            CsvOptions {
                quote: Some(b'\''),
                delim: Some(b';'),
                ..base()
            },
            CsvOptions {
                na_values: vec!["-99".to_string(), "x".to_string(), " 7 ".to_string()],
                ..base()
            },
            CsvOptions {
                na_values: vec!["NaN".to_string(), "0".to_string()],
                names: NameRule::Snake,
                ..base()
            },
            CsvOptions {
                types: vec![("a".to_string(), TypeSpec::Int)],
                ..base()
            },
            CsvOptions {
                types: vec![
                    ("b".to_string(), TypeSpec::Float),
                    ("a".to_string(), TypeSpec::Str),
                ],
                ..base()
            },
            CsvOptions {
                types: vec![("a".to_string(), TypeSpec::Bool)],
                ..base()
            },
            CsvOptions {
                types: vec![
                    ("a".to_string(), TypeSpec::Date(None)),
                    ("b".to_string(), TypeSpec::DateTime(None)),
                ],
                ..base()
            },
            CsvOptions {
                types: vec![(
                    "a".to_string(),
                    TypeSpec::Date(DateFormat::new("%d/%m/%Y").ok()),
                )],
                ..base()
            },
            CsvOptions {
                types: vec![("no_such".to_string(), TypeSpec::Int)],
                ..base()
            },
            CsvOptions {
                delim: Some(b';'),
                numbers: NumberFormat {
                    decimal: b',',
                    thousands: Some(b'.'),
                },
                ..base()
            },
            CsvOptions {
                numbers: NumberFormat {
                    decimal: b'.',
                    thousands: Some(b' '),
                },
                ..base()
            },
            CsvOptions {
                encoding: Some(encoding_rs::WINDOWS_1252),
                ..base()
            },
            // Characters no file should be given as its delimiter or its quote: the walk over
            // the records does with them what it always did.
            CsvOptions {
                delim: Some(b'\n'),
                ..base()
            },
            CsvOptions {
                delim: Some(b'\r'),
                ..base()
            },
            CsvOptions {
                delim: Some(b'"'),
                ..base()
            },
            CsvOptions {
                delim: Some(0xC3),
                ..base()
            },
            CsvOptions {
                quote: Some(b'\n'),
                ..base()
            },
            CsvOptions {
                quote: Some(0xA9),
                ..base()
            },
        ]
    }

    /// A column of `rows` whole numbers under the name `a`, beside a column `b` of text, with
    /// the rows named in `changed` holding something else: a file long enough for a value to
    /// stand beyond the rows a type is guessed from.
    fn long_file(rows: usize, changed: &[(usize, &str)]) -> Vec<u8> {
        let mut text = String::from("a,b\n");
        for row in 1..=rows {
            match changed.iter().find(|(at, _)| *at == row) {
                Some((_, line)) => text.push_str(line),
                None => text.push_str(&format!("{row},w{}", row % 7)),
            }
            text.push('\n');
        }
        text.into_bytes()
    }

    /// The edge cases of the walk over the records and of the join of the chunks: each is read
    /// at every chunk size there is, with every set of options above, and must give what the
    /// reader of 0.10.0 gives.
    #[test]
    fn edge_cases_read_as_before() {
        let short: Vec<&[u8]> = vec![
            b"",
            b"\n",
            b"\r\n",
            b"\r",
            b" ",
            b"a",
            b"a\n",
            b"a,b",
            b"a,b\n",
            b"a,b\r\n1,2\r\n",
            b"a,b\n1,2",
            b"a,b\n1,2\r",
            b"a,b\r1,2\r",
            b"a,b\n1,\n,2\n,\n",
            b"a,b\n\n1,2\n \n\t\n3,4\n\n",
            b"\n\na,b\n1,2\n",
            b"skipped line\na,b\n1,2\n",
            b"a,b\n\"1\",\"2\"\n",
            b"a,b\n\"x\ny\",2\n3,4\n",
            b"a,b\n\"x\r\ny\",2\n3,4\n",
            b"a,b\n\"x\"\"y\",\"\"\n",
            b"a,b\n\"x\"tail,2\n",
            b"a,b\n\"x\"\"y\"tail\"more,2\n",
            b"a,b\nx\"y,\"z\n",
            b"a,b\n1,\"open\n2,3\n",
            b"a,b\n\"\"\n",
            b"a\n\"\"\n \n\" \"\n",
            b"a,b\n1,2,3\n",
            b"a,b\n1\n",
            b"a,b\n1,2\n3\n4,\"open\n",
            b"a,b\n1,2\n3\n4,\xff\n",
            b"a,b\n\xff,2\n",
            b"a,b\n1,2\n\"\xc3\"\xa9,2\n",
            b"a,b\n\xc3,\xa9\n",
            b"\xef\xbb\xbfa,b\n1,2\n",
            b"a;b\n1,5;2\n",
            b"a\tb\n1\t2\n",
            b"a,a\n1,2\n",
            b"a,A\n1,2\n",
            b"a,\n1,2\n",
            b"A b,a b\n1,2\n",
            b"a,b\n1,x\n2,y\n",
            b"a,b\n-0,0\n-0.0,1e3\n",
            b"a,b\nNA,.\n , \n1,2\n",
            b"a,b\n-99,x\n 7 ,7\n0,0.0\n",
            b"a,b\nNaN,nan\n1.5,Inf\n-inf,2\n",
            b"a,b\ntrue,FALSE\nTrue,false\n",
            b"a,b\ntrue,1\nmaybe,2\n",
            b"a,b\n2024-02-29,2024-03-01T10:00:00+02:00\n2024-03-01,2024-03-01 10:00:00\n",
            b"a,b\n03/04/2024,1\n13/04/2024,2\n",
            b"a,b\n04/13/2024,1\n2024/04/13,2\n",
            b"a,b\n caf\xc3\xa9 ,1\ncafe\xcc\x81,2\ncaf\xc3\xa9,3\n",
            b"a,b\n\xc2\xa0,\xe2\x80\x83\n\xc2\xa05\xc2\xa0,6\n",
            b"a,b\n1.234,5\n1 234,5 678\n",
            b"a,b\n9223372036854775807,-9223372036854775808\n9223372036854775808,007\n",
            b"a,b\n+5,5\n1e400,-1e400\n",
            b"a,b\ncaf\xe9,1\n",
            b"a|b\n1|2\n",
            b"'a';'b'\n'x;y';'it''s'\n",
            // The names, codes and warnings of step 17.
            b",,c,\n1,2,3,4\n",
            b"v2,,c\n1,2,3\n",
            b"a,b,c\nNA,.,\n.,NA,x\n ., NA ,  \n",
            b"a b\nx y\nz w\n",
            b"a b\nx y\nz\n",
            b"a\tb c\nx\ty z\n",
            b"a\nx\ty\n",
            b"a,b\n\xef\xbf\xbd,1\n\"x\ny\",2\n\"\xef\xbf\xbd\",3\n",
            b"a,b\n1,\"\xef\xbf\xbd\"\nNA,\xef\xbf\xbd\n",
        ];
        for bytes in short {
            for options in variants() {
                if let Err(what) = agree(bytes, &options, &chunk_sizes(bytes.len())) {
                    panic!("{what}");
                }
            }
        }
    }

    /// Times that write their zone (open decision #459): the values marked as UTC and the
    /// A file that ends with the Ctrl-Z characters of DOS (open decision #492) reads, by both
    /// readers and at every chunk size, as the file without them reads, with one note more:
    /// the same frame or the same refusal, whatever the file ends with before them. A Ctrl-Z
    /// anywhere else is a character of the value it stands in.
    #[test]
    fn a_file_that_ends_with_ctrl_z_reads_as_the_file_without_it() {
        let files: Vec<&[u8]> = vec![
            b"id,wage\n1,2\n",
            b"id,wage\r\n1,2\r\n",
            b"id,wage\n1,2",
            b"id,wage\n1,2\n\n\n",
            b"id,wage\n",
            b"id,wage",
            b"",
            b"\n",
            b"\xEF\xBB\xBFid,wage\n1,2\n",
            b"\xEF\xBB\xBF",
            b"id;wage\n1;2,5\n3;x\n",
            b"id,name\n1,\"a\nb\"\n2,\"c\"",
            b"id,name\n1,\"never closed\n",
            b"id,name\n1,\"closed\"x\n",
            b"id,wage\n1,2,3\n",
            b"a,a\n1,2\n",
            b"at\n2026-10-16T11:45:30Z\n2026-10-16T11:45:30+02:00",
            b"name\nJ\xF6rg\n",
            b"id\twage\n1\t2\n",
        ];
        let without_note = |read: Result<CsvRead, CsvError>, passed: usize| {
            read.map(|mut read| {
                let note = super::super::dos_end_note(passed).message;
                let at = read
                    .messages
                    .iter()
                    .position(|m| m.message == note)
                    .unwrap_or_else(|| panic!("no note of {passed} Ctrl-Z"));
                read.messages.remove(at);
                assert!(read.messages.iter().all(|m| !m.message.contains("Ctrl-Z")));
                read
            })
        };
        for base in files {
            for passed in 1..=3usize {
                let mut bytes = base.to_vec();
                bytes.resize(base.len() + passed, 0x1A);
                for options in variants() {
                    if let Err(what) = agree(&bytes, &options, &chunk_sizes(bytes.len())) {
                        panic!("{what}");
                    }
                    let plain = frame(super::read_csv(base, &options));
                    let ended = super::read_csv(&bytes, &options);
                    let ended = match plain {
                        Ok(_) => frame(without_note(ended, passed)),
                        Err(_) => frame(ended),
                    };
                    assert_eq!(ended, plain, "{:?}", String::from_utf8_lossy(&bytes));
                    assert_eq!(
                        super::parse_records_with(&bytes, &options),
                        super::parse_records_with(base, &options)
                    );
                }
            }
        }
        // The count in the note, and its two forms.
        assert_eq!(
            super::super::dos_end_note(1).message,
            "the file ends with a Ctrl-Z character, which ends a text file of DOS and is not read"
        );
        assert_eq!(
            super::super::dos_end_note(1_200).message,
            "the file ends with 1,200 Ctrl-Z characters, which end a text file of DOS and are not read"
        );
        assert_eq!(super::super::without_dos_end(b""), (&b""[..], 0));
        assert_eq!(super::super::without_dos_end(b"\x1A"), (&b""[..], 1));
        assert_eq!(super::super::without_dos_end(b"\x1A\x1A"), (&b""[..], 2));
        assert_eq!(super::super::without_dos_end(b"a\x1A"), (&b"a"[..], 1));
        assert_eq!(super::super::without_dos_end(b"\x1Aa"), (&b"\x1Aa"[..], 0));
        assert_eq!(
            super::super::without_dos_end(b"a\x1Ab\x1A\x1A"),
            (&b"a\x1Ab"[..], 2)
        );
        // A Ctrl-Z before the end is kept in its value, by both readers: before a line
        // break, inside quotes, and between values.
        for bytes in [
            &b"id,name\n1,a\x1A\n"[..],
            b"id,name\n1,\"a\x1A\"\n",
            b"name\n\x1A\n",
            b"id,name\n1,a\x1Ab\n2,c\x1A",
        ] {
            for options in variants() {
                if let Err(what) = agree(bytes, &options, &chunk_sizes(bytes.len())) {
                    panic!("{what}");
                }
            }
            let read = super::read_csv(bytes, &CsvOptions::default()).unwrap();
            let text = format!("{:?}", read.table.columns().collect::<Vec<_>>());
            assert!(text.contains("\\u{1a}"), "{text}");
        }
    }

    /// values moved are counted alike by both readers, in one chunk or many, in short files
    /// and in files whose marks lie beyond the rows a type is guessed from.
    #[test]
    fn times_that_write_their_zone_read_alike() {
        let short: Vec<&[u8]> = vec![
            b"at\n2026-10-16T11:45:30Z\n",
            b"at\n2026-10-16T11:45:30+00:00\n2026-10-16T11:45:30-00:00\n",
            b"at\n2026-10-16T11:45:30+02:00\n",
            b"at\n2026-10-16T13:45:30+02:00\n2026-10-16T11:45:30\n2026-10-16T11:45:30Z\n",
            b"at,to\n2026-10-16T11:45:30Z,2026-10-16T11:45:30-05:30\n2026-10-16 11:45:30z,2026-10-16T11:45:30+0000\nNA,\n",
            b"at\n2026-10-16T11:45:30Z\n2026-10-16T11:45:30+00:01\nnot a time\n",
            b"at\n2026-10-16T11:45:30+00\n2026-10-16T11:45:30-00\n2026-10-16T11:45:30-01\n",
        ];
        for bytes in short {
            for options in variants() {
                if let Err(what) = agree(bytes, &options, &chunk_sizes(bytes.len())) {
                    panic!("{what}");
                }
            }
        }
        // 1,300 rows, the mark changing with the row, so that every chunk and the rows
        // after the guess hold each kind, and a last row that moves the clock alone.
        for marks in [
            &["Z", "+00:00", "", "+02:00", "-00:00", "-05:30", "+0000"][..],
            &["Z", "+00:00", "-00:00"][..],
            &["+01:00"][..],
            &["", "", "", "Z"][..],
        ] {
            let mut text = String::from("id,at\n");
            for row in 0..1_300usize {
                text.push_str(&format!(
                    "{row},2026-03-{:02}T{:02}:15:00{}\n",
                    1 + row % 28,
                    row % 24,
                    marks[row % marks.len()]
                ));
            }
            text.push_str("1300,2026-03-01T00:00:00+09:30\n");
            let bytes = text.as_bytes();
            let sizes = [1, 7, 64, 257, 4096, 30_000, bytes.len(), CHUNK_BYTES];
            if let Err(what) = agree(bytes, &CsvOptions::default(), &sizes) {
                panic!("{what}");
            }
            // The counts are those of the text: a mark of UTC, or an offset that moves.
            let read = super::super::read_csv(bytes, &CsvOptions::default()).unwrap();
            let utc = (0..1_300)
                .filter(|row| {
                    matches!(
                        marks[row % marks.len()],
                        "Z" | "+00:00" | "-00:00" | "+0000"
                    )
                })
                .count();
            let moved = 1
                + (0..1_300)
                    .filter(|row| {
                        matches!(marks[row % marks.len()], "+02:00" | "-05:30" | "+01:00")
                    })
                    .count();
            let said: Vec<&str> = read.messages.iter().map(|m| m.message.as_str()).collect();
            let mut expected = Vec::new();
            if utc > 0 {
                expected.push(format!(
                    "{} values of at are marked as UTC, by `Z` or an offset of zero, and are read as they stand",
                    zeff_diagnostics::count(utc as u64)
                ));
            }
            expected.push(format!(
                "{} {} of at had a time-zone offset and {} converted to UTC",
                zeff_diagnostics::count(moved as u64),
                if moved == 1 { "value" } else { "values" },
                if moved == 1 { "was" } else { "were" }
            ));
            assert_eq!(said, expected);
        }
    }

    /// Names given in the call (open decision #466): they stand in place of the header's
    /// names, or name the columns of a file without a header, alike in both readers; a list
    /// of another length, a name twice and two names that differ in case are refused alike,
    /// and so is every fault of the file met with them.
    #[test]
    fn names_given_in_the_call_read_alike() {
        let files: Vec<&[u8]> = vec![
            b"",
            b"\n",
            b"a",
            b"a,b\n",
            b"a,b\n1,2\n",
            b"a,a\n1,2\n3,4\n",
            b"a,A\n1,2\n",
            b",\n1,2\n",
            b"a,b,c\n1,2,3\n4,5,6\n",
            b"RA1\tRA1\tRA3\n1\t2\t3\n4\t5\t6\n",
            b"a,b\n1,2\n3\n",
            b"a,b\n1,2,3\n",
            b"First Name,Last Name\nx,y\n",
            b"1,2\n3,4\n",
            b"a;b\n1,5;2\n",
            b"a,b\n\"x\ny\",2\n",
            b"a,b\n1,north\n2,\n",
        ];
        let lists: Vec<Vec<&str>> = vec![
            vec!["p"],
            vec!["p", "q"],
            vec!["p", "q", "r"],
            vec!["p", "p"],
            vec!["p", "P"],
            vec!["b", "a"],
            vec!["First Name", "last"],
            vec!["v2", "v1"],
            vec!["", "q"],
            vec![],
        ];
        for bytes in files {
            for list in &lists {
                for options in variants() {
                    let options = CsvOptions {
                        given: Some(list.iter().map(|name| name.to_string()).collect()),
                        ..options
                    };
                    if let Err(what) = agree(bytes, &options, &chunk_sizes(bytes.len())) {
                        panic!("{what}");
                    }
                }
            }
        }
        // What the list does, said once outright.
        let names = |bytes: &[u8], list: &[&str], header: bool| {
            let options = CsvOptions {
                header,
                given: Some(list.iter().map(|name| name.to_string()).collect()),
                ..CsvOptions::default()
            };
            super::super::read_csv(bytes, &options)
                .map(|read| (read.schema.names, read.table.rows()))
        };
        let words = |list: &[&str]| list.iter().map(|name| name.to_string()).collect::<Vec<_>>();
        assert_eq!(
            names(b"a,a\n1,2\n3,4\n", &["p", "q"], true),
            Ok((words(&["p", "q"]), 2))
        );
        assert_eq!(
            names(b"a,a\n1,2\n3,4\n", &["p", "q"], false),
            Ok((words(&["p", "q"]), 3))
        );
        assert_eq!(
            names(b"a,a\n1,2\n", &["p"], true),
            Err(CsvError::NamesCount { given: 1, found: 2 })
        );
        assert_eq!(
            names(b"a,a\n1,2\n", &["p", "q", "r"], false),
            Err(CsvError::NamesCount { given: 3, found: 2 })
        );
        assert_eq!(
            names(b"a,b\n1,2\n", &["p", "p"], true),
            Err(CsvError::RepeatedName {
                name: "p".into(),
                positions: (1, 2)
            })
        );
        assert_eq!(
            names(b"a,b\n1,2\n", &["p", "P"], true),
            Err(CsvError::CaseClash {
                first: "p".into(),
                second: "P".into()
            })
        );
        // An empty file has no columns to name: it is refused as an empty file is.
        assert_eq!(names(b"", &["p"], true), Err(CsvError::NoHeader));
        // The list's length is a fault of the names, and is reported before a fault of the
        // rows, as a name given twice by the header is.
        assert_eq!(
            names(b"a,b\n1,2\n3\n", &["p"], true),
            Err(CsvError::NamesCount { given: 1, found: 2 })
        );
        assert!(matches!(
            names(b"a,b\n1,2\n3\n", &["p", "q"], true),
            Err(CsvError::FieldCount { .. })
        ));
    }

    /// Values beyond the 1,000 rows a type is guessed from, where the join has work to do: a
    /// decimal in a column of whole numbers, zeros with a minus sign before and after it, a
    /// `NaN`, text, rows of the wrong width, and faults that are reported before others.
    #[test]
    fn late_values_read_as_before() {
        let files: Vec<Vec<u8>> = vec![
            long_file(1_000, &[]),
            long_file(1_001, &[]),
            long_file(1_040, &[(1_020, "1.5,w")]),
            long_file(
                1_040,
                &[
                    (5, "-0,w"),
                    (1_010, "-0,w"),
                    (1_020, "2.5,w"),
                    (1_030, "-0,w"),
                    (1_035, "-00,w"),
                ],
            ),
            long_file(
                1_040,
                &[(1_001, "NaN,w"), (1_030, "-0,w"), (1_031, "nan,w")],
            ),
            long_file(1_040, &[(1_010, "1e3,w"), (1_020, "9223372036854775808,w")]),
            long_file(1_040, &[(1_010, "9223372036854775808,w"), (1_020, "-0,w")]),
            long_file(1_040, &[(1_015, "x,w")]),
            long_file(1_040, &[(1_010, "1.5,w"), (1_015, "x,w")]),
            long_file(1_040, &[(1_010, "x,w"), (1_015, "1.5,w")]),
            long_file(1_040, &[(1_010, ",w"), (1_015, "NA,"), (1_020, " 7 ,-99")]),
            long_file(1_040, &[(1_020, "1,2,3")]),
            long_file(1_040, &[(1_020, "1")]),
            long_file(1_040, &[(1_010, "x,w"), (1_020, "1")]),
            long_file(1_040, &[(1_010, "1"), (1_020, "1,\"open")]),
            long_file(1_040, &[(1_010, "x,w"), (1_030, "\u{ff},w")]),
            long_file(1_040, &[(1_020, "1,\"two\nlines\""), (1_030, "x,w")]),
            long_file(1_040, &[(1_020, ""), (1_021, "   "), (1_030, "1.5,w")]),
            long_file(1_040, &[(1_020, "1,\u{e9}"), (1_030, "1,e\u{301}")]),
            long_file(20, &[(3, "1.5,w"), (9, "-0,w")]),
            long_file(20, &[(3, "x,w")]),
            // A column that fails in a later chunk, and one to its left that fails further
            // down: the leftmost column is the one reported.
            long_file(1_040, &[(1_010, "1,\"\"")]),
            // Every column that does not fit is named (step 17): three columns of whole
            // numbers, two of which meet text in different chunks, the right one first.
            {
                let mut text = String::from("a,b,c\n");
                for row in 1..=1_040 {
                    match row {
                        1_005 => text.push_str("1,2,late"),
                        1_030 => text.push_str("y,2,3"),
                        1_035 => text.push_str("1.5,2,z"),
                        _ => text.push_str(&format!("{row},{row},{row}")),
                    }
                    text.push('\n');
                }
                text.into_bytes()
            },
            long_file(1_040, &[(1_010, "x,\u{fffd}"), (1_020, "1,\u{fffd}w")]),
            long_file(1_040, &[(1_010, ".,."), (1_020, "NA,"), (1_030, ",NA")]),
        ];
        let mut all = variants();
        all.truncate(13);
        all.push(CsvOptions {
            types: vec![("b".to_string(), TypeSpec::Int)],
            ..CsvOptions::default()
        });
        for bytes in &files {
            for options in &all {
                let mut sizes = vec![1, 2, 3, 7, 16, 100, 1000, 4096, 6_000, bytes.len() + 1];
                sizes.push(CHUNK_BYTES);
                if let Err(what) = agree(bytes, options, &sizes) {
                    panic!("{what}");
                }
            }
        }
    }

    /// What the join does with a column guessed as whole numbers that turns out to hold a
    /// decimal, said outright and not only by comparison: the rows before the decimal are the
    /// whole numbers as Floats, so a zero with a minus sign is 0.0 there, and the rows after it
    /// are read as Floats, so it is -0.0 there, whatever chunk each row falls in.
    #[test]
    fn a_late_decimal_makes_the_column_float_from_its_row_on() {
        let bytes = long_file(
            1_040,
            &[
                (5, "-0,w"),
                (1_010, "-0,w"),
                (1_020, "2.5,w"),
                (1_030, "-0,w"),
            ],
        );
        for size in [1, 9, 64, 5_000, CHUNK_BYTES] {
            let read = read(&bytes, &CsvOptions::default(), true, size).unwrap();
            let a = read.table.column("a").unwrap();
            assert_eq!(a.ty(), ColumnType::Float);
            let bits = |row: usize| match a.get(row - 1) {
                Some(Value::Float(x)) => x.to_bits(),
                other => panic!("row {row} holds {other:?}"),
            };
            assert_eq!(bits(4), 4.0f64.to_bits());
            assert_eq!(bits(5), 0.0f64.to_bits(), "chunks of {size}");
            assert_eq!(bits(1_010), 0.0f64.to_bits(), "chunks of {size}");
            assert_eq!(bits(1_020), 2.5f64.to_bits());
            assert_eq!(bits(1_030), (-0.0f64).to_bits(), "chunks of {size}");
            assert_eq!(bits(1_040), 1_040.0f64.to_bits());
            let notes: Vec<&str> = read.messages.iter().map(|m| m.message.as_str()).collect();
            assert_eq!(
                notes,
                [
                    "a read as Float: its first 1,000 rows hold whole numbers, and data row 1,020 (line 1,021) holds 2.5"
                ]
            );
        }
    }

    /// A file of `rows` rows with the row number under `a` and a column `b` that holds
    /// nothing before data row `first`, and from there what `value` gives for the row, with
    /// the rows named in `changed` written whole: a file whose second column has no value in
    /// the rows a type is guessed from (open decision #458; release 0.12.0, step 12a).
    fn late_file(
        rows: usize,
        first: usize,
        value: impl Fn(usize) -> String,
        changed: &[(usize, &str)],
    ) -> Vec<u8> {
        let mut text = String::from("a,b\n");
        for row in 1..=rows {
            match changed.iter().find(|(at, _)| *at == row) {
                Some((_, line)) => text.push_str(line),
                None if row < first => text.push_str(&format!("{row},")),
                None => text.push_str(&format!("{row},{}", value(row))),
            }
            text.push('\n');
        }
        text.into_bytes()
    }

    /// A column with no value in its first 1,000 rows is guessed from its first 1,000 values,
    /// by both readers alike, at every chunk size and with every set of options: the types,
    /// the values, the notes and the refusals.
    #[test]
    fn a_column_with_no_value_in_its_first_rows_reads_alike() {
        let whole = |row: usize| row.to_string();
        let files: Vec<Vec<u8>> = vec![
            // The first value in the last row a type is guessed from, and in the first
            // past it.
            late_file(1_040, 1_000, whole, &[]),
            late_file(1_040, 1_001, whole, &[]),
            late_file(1_040, 1_001, whole, &[(1_020, "1020,2.5")]),
            // No value in any row: of a file of exactly the rows guessed from, of one row
            // more, and of a short file.
            late_file(1_000, usize::MAX, whole, &[]),
            late_file(1_001, usize::MAX, whole, &[]),
            late_file(999, usize::MAX, whole, &[]),
            late_file(7, usize::MAX, whole, &[]),
            late_file(0, usize::MAX, whole, &[]),
            // Its only value in the last row, and missing codes of every kind before it.
            late_file(1_001, 1_001, whole, &[]),
            late_file(
                1_010,
                1_005,
                whole,
                &[
                    (3, "3,NA"),
                    (4, "4,."),
                    (5, "5, "),
                    (6, "6,-99"),
                    (1_003, "1003,NA"),
                ],
            ),
            // Text, dates, moments and truth values.
            late_file(1_040, 1_010, |row| format!("w{}", row % 7), &[]),
            late_file(
                1_040,
                1_010,
                |row| format!("2026-01-{:02}", row % 28 + 1),
                &[],
            ),
            late_file(
                1_040,
                1_010,
                |row| format!("2026-01-{:02}T10:30:00", row % 28 + 1),
                &[],
            ),
            late_file(1_040, 1_010, |row| (row % 3 == 0).to_string(), &[]),
            // Whole numbers and then a decimal, text, a NaN, a zero with a minus sign, a
            // number too large for an Int: all among its first 1,000 values.
            late_file(
                1_060,
                1_005,
                whole,
                &[
                    (1_010, "1010,-0"),
                    (1_020, "1020,2.5"),
                    (1_030, "1030,-0"),
                    (1_040, "1040,NaN"),
                    (1_050, "1050,9223372036854775808"),
                ],
            ),
            late_file(1_060, 1_005, whole, &[(1_030, "1030,x")]),
            // More than 1,000 values, and then what the guess did not see: a decimal, which
            // makes the column Float from its row on, and text, which stops the import.
            late_file(
                2_100,
                1_001,
                whole,
                &[(1_500, "1500,-0"), (2_001, "2001,2.5"), (2_050, "2050,-0")],
            ),
            late_file(2_100, 1_001, whole, &[(2_000, "2000,2.5")]),
            late_file(2_100, 1_001, whole, &[(2_001, "2001,x")]),
            late_file(2_100, 1_001, whole, &[(2_000, "2000,x")]),
            late_file(2_100, 1_050, whole, &[(2_050, "2050,x"), (2_060, "x,2060")]),
            late_file(
                2_100,
                1_001,
                |row| format!("2026-01-{:02}", row % 28 + 1),
                &[(2_050, "2050,2026-02-30")],
            ),
            // The rows are counted past blank lines and values of two lines, before and
            // after the rows guessed from.
            late_file(
                1_040,
                1_010,
                whole,
                &[
                    (5, "5,\"\""),
                    (7, ""),
                    (9, "\"two\nlines\","),
                    (1_005, "   "),
                ],
            ),
            // A row of the wrong width, a quote never closed and a byte that is no text,
            // past the rows guessed from: before the column's first value and after it.
            late_file(1_040, 1_020, whole, &[(1_010, "1010")]),
            late_file(1_040, 1_010, whole, &[(1_020, "1,2,3")]),
            late_file(1_040, 1_020, whole, &[(1_010, "1010,\"open")]),
            late_file(1_040, 1_010, whole, &[(1_030, "\u{ff},1030")]),
            late_file(2_100, 1_001, whole, &[(2_050, "2050")]),
            // Two late columns that begin in different rows, one with no value, and one
            // that is not late.
            {
                let mut text = String::from("a,b,c,d,e\n");
                for row in 1..=1_300 {
                    let b = if row > 1_100 {
                        format!("{}.5", row)
                    } else {
                        String::new()
                    };
                    let c = if row > 1_200 { "north" } else { "NA" };
                    let e = if row == 1_000 { "1" } else { "" };
                    text.push_str(&format!("{row},{b},{c},.,{e}\n"));
                }
                text.into_bytes()
            },
        ];
        let mut all = variants();
        all.truncate(13);
        all.push(CsvOptions {
            types: vec![("b".to_string(), TypeSpec::Int)],
            ..CsvOptions::default()
        });
        all.push(CsvOptions {
            na_values: vec!["-99".to_string(), "1001".to_string()],
            ..CsvOptions::default()
        });
        for bytes in &files {
            for options in &all {
                let sizes = [1, 7, 100, 4096, 6_000, bytes.len() + 1, CHUNK_BYTES];
                if let Err(what) = agree(bytes, options, &sizes) {
                    panic!("{}", &what[..what.len().min(4_000)]);
                }
            }
        }
    }

    /// What the rule gives, said outright and not only by comparison, at several chunk
    /// sizes.
    #[test]
    fn a_late_column_is_guessed_from_its_first_thousand_values() {
        let whole = |row: usize| row.to_string();
        let read_at = |bytes: &[u8], size: usize| read(bytes, &CsvOptions::default(), true, size);
        let notes = |read: &CsvRead| -> Vec<String> {
            read.messages
                .iter()
                .map(|m| m.message.clone())
                .filter(|m| !m.contains(" read as NA: "))
                .collect()
        };
        for size in [1, 64, 5_000, CHUNK_BYTES] {
            // The first value in the last of the first 1,000 rows: the old rule, and no note.
            let read = read_at(&late_file(1_040, 1_000, whole, &[]), size).unwrap();
            assert_eq!(read.schema.types, [ColumnType::Int, ColumnType::Int]);
            assert_eq!(notes(&read), [] as [&str; 0]);
            // In the row after them: guessed from its values, and the note names the row.
            let read = read_at(&late_file(1_040, 1_001, whole, &[]), size).unwrap();
            assert_eq!(read.schema.types, [ColumnType::Int, ColumnType::Int]);
            assert_eq!(
                notes(&read),
                [
                    "b read as Int: its first 1,000 rows hold no value, and its type is guessed from the values that begin at data row 1,001 (line 1,002)"
                ]
            );
            let b = read.table.column("b").unwrap();
            assert_eq!(b.get(999), Some(Value::Na));
            assert_eq!(b.get(1_000), Some(Value::Int(1_001)));
            // A decimal among its first 1,000 values makes it a Float outright: every value
            // is read as a Float, so a zero with a minus sign keeps its sign before the
            // decimal as after it.
            let bytes = late_file(
                1_060,
                1_005,
                whole,
                &[(1_010, "1010,-0"), (1_020, "1020,2.5")],
            );
            let read = read_at(&bytes, size).unwrap();
            assert_eq!(read.schema.types[1], ColumnType::Float);
            assert_eq!(
                notes(&read),
                [
                    "b read as Float: its first 1,000 rows hold no value, and its type is guessed from the values that begin at data row 1,005 (line 1,006)"
                ]
            );
            let b = read.table.column("b").unwrap();
            match b.get(1_009) {
                Some(Value::Float(x)) => assert_eq!(x.to_bits(), (-0.0f64).to_bits()),
                other => panic!("{other:?}"),
            }
            // A decimal after its first 1,000 values makes it a Float from that row on, as
            // for any column, and the note counts values where it counted rows.
            let bytes = late_file(
                2_100,
                1_001,
                whole,
                &[(1_500, "1500,-0"), (2_001, "2001,2.5"), (2_050, "2050,-0")],
            );
            let read = read_at(&bytes, size).unwrap();
            assert_eq!(read.schema.types[1], ColumnType::Float);
            assert_eq!(
                notes(&read),
                [
                    "b read as Float: its first 1,000 values hold whole numbers, and data row 2,001 (line 2,002) holds 2.5",
                    "b read as Float: its first 1,000 rows hold no value, and its type is guessed from the values that begin at data row 1,001 (line 1,002)",
                ]
            );
            let b = read.table.column("b").unwrap();
            let bits = |row: usize| match b.get(row - 1) {
                Some(Value::Float(x)) => x.to_bits(),
                other => panic!("row {row} holds {other:?}"),
            };
            assert_eq!(bits(1_500), 0.0f64.to_bits(), "chunks of {size}");
            assert_eq!(bits(2_050), (-0.0f64).to_bits(), "chunks of {size}");
            // The 1,000th value is still seen by the guess, and the 1,001st is not.
            let seen = late_file(2_100, 1_001, whole, &[(2_000, "2000,x")]);
            let read = read_at(&seen, size).unwrap();
            assert_eq!(read.schema.types[1], ColumnType::Str);
            let unseen = late_file(2_100, 1_001, whole, &[(2_001, "2001,x")]);
            match read_at(&unseen, size) {
                Err(CsvError::DoesNotFit {
                    row,
                    line,
                    column,
                    value,
                    ty,
                    declared,
                    late,
                    others,
                }) => {
                    assert_eq!((row, line), (2_001, 2_002));
                    assert_eq!((column.as_str(), value.as_str()), ("b", "x"));
                    assert_eq!((ty, declared, late), (ColumnType::Int, false, true));
                    assert!(others.is_empty());
                }
                other => panic!("{:?}", other.map(|read| read.schema)),
            }
            // No value in any row: Str, and one note for the column. A declared column and
            // a file of no rows have none.
            let read = read_at(&late_file(1_001, usize::MAX, whole, &[]), size).unwrap();
            assert_eq!(read.schema.types[1], ColumnType::Str);
            assert_eq!(
                notes(&read),
                ["b read as Str: it holds no value in any row"]
            );
            let read = read_at(&late_file(0, usize::MAX, whole, &[]), size).unwrap();
            assert_eq!(notes(&read), [] as [&str; 0]);
            let declared = CsvOptions {
                types: vec![("b".to_string(), TypeSpec::Float)],
                ..CsvOptions::default()
            };
            for first in [1_001, usize::MAX] {
                let bytes = late_file(1_040, first, whole, &[]);
                let given = super::super::read(&bytes, &declared, true, size).unwrap();
                assert_eq!(given.schema.types[1], ColumnType::Float);
                assert_eq!(notes(&given), [] as [&str; 0]);
            }
        }
        // Several columns with no value in any row are named in one note.
        let read = read_at(b"a,b,c,d e\n1,,NA,.\n2,,,\n", 64).unwrap();
        assert_eq!(
            notes(&read),
            ["3 columns read as Str, as they hold no value in any row: b, c and `d e`"]
        );
    }

    /// Every delimited file of the repository (the reference files, the sample data, the
    /// test datasets, the catalogue) reads as it did.
    #[test]
    fn every_file_of_the_suite_reads_as_before() {
        fn walk(folder: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
            let Ok(entries) = std::fs::read_dir(folder) else {
                return;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if path.is_dir() {
                    if !matches!(name.as_ref(), "target" | "node_modules" | ".git") {
                        walk(&path, found);
                    }
                } else if ["csv", "tsv", "tab", "psv"]
                    .iter()
                    .any(|e| path.extension().is_some_and(|x| x == *e))
                {
                    found.push(path);
                }
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let mut files = Vec::new();
        walk(&root, &mut files);
        files.sort();
        assert!(files.len() >= 60, "only {} files found", files.len());
        let options = [
            CsvOptions::default(),
            CsvOptions {
                header: false,
                ..CsvOptions::default()
            },
            CsvOptions {
                names: NameRule::Snake,
                na_values: vec!["0".to_string(), "-99".to_string()],
                ..CsvOptions::default()
            },
            CsvOptions {
                delim: Some(b'\t'),
                skip: 2,
                ..CsvOptions::default()
            },
        ];
        for path in &files {
            let bytes = std::fs::read(path).unwrap();
            for options in &options {
                let sizes = [1, 7, 100, 4096, 65_536, CHUNK_BYTES];
                if let Err(what) = agree(&bytes, options, &sizes) {
                    panic!("{}: {}", path.display(), &what[..what.len().min(4_000)]);
                }
            }
        }
    }

    /// Decimals of every length the short way takes, with the point at every place, against
    /// the standard library's reading of the same text: the same bits, for a quarter of a
    /// million of them, and for the ones at the edge of what the short way takes.
    #[test]
    fn short_decimals_are_the_nearest_floats() {
        let fmt = NumberFormat::default();
        let check = |text: &str| {
            let rule: Option<f64> = text.parse().ok();
            assert_eq!(
                super::super::parse_float(text, &fmt).map(f64::to_bits),
                rule.map(f64::to_bits),
                "{text}"
            );
            assert_eq!(
                super::super::parse_float(text, &fmt).map(f64::to_bits),
                super::parse_float(text, &fmt).map(f64::to_bits),
                "{text}"
            );
        };
        let mut draw = Draw(20_261_217);
        for _ in 0..250_000 {
            let digits = 1 + draw.below(17) as usize;
            let mut text: String = (0..digits)
                .map(|_| char::from(b'0' + draw.below(10) as u8))
                .collect();
            if draw.below(8) != 0 {
                text.insert(draw.below(digits as u64 + 1) as usize, '.');
            }
            if draw.below(3) == 0 {
                text.insert(0, '-');
            }
            check(&text);
        }
        for text in [
            "0",
            "-0",
            "0.0",
            "-0.0",
            ".0",
            "0.",
            "-.0",
            "-0.",
            "5.",
            ".5",
            "-.5",
            "999999999999999",
            "9999999999999999",
            "0.999999999999999",
            ".999999999999999",
            "0.0000000000000001",
            "000000000000001",
            "0000000000000001",
            "9007199254740993",
            "900719925474099.3",
            "0.3",
            "0.1",
            "2.675",
            "1.005",
            "8.41",
            "4.35",
            "0.000000000000005",
            "123456789012.345",
        ] {
            check(text);
        }
        // What is no number is none the short way either.
        for text in [
            "", "-", ".", "-.", "..", "1.2.3", "--1", "1-", "+1", "1e3", " 1", "1 ", "٣",
        ] {
            let rule = super::parse_float(text, &fmt).map(f64::to_bits);
            assert_eq!(
                super::super::parse_float(text, &fmt).map(f64::to_bits),
                rule,
                "{text}"
            );
        }
    }

    // ----- generated files -----

    /// A small generator of whole numbers, so that a file of a thousand rows is drawn from
    /// one seed and a failing case is two numbers, not a thousand strings.
    struct Draw(u64);

    impl Draw {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }

        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }

        fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
            from[self.below(from.len() as u64) as usize]
        }
    }

    /// Cells that are something other than their column's kind.
    const ODD: [&str; 52] = [
        "",
        "NA",
        ".",
        " ",
        "x",
        "-99",
        "0",
        "-0",
        "-00",
        "1.5",
        "-0.0",
        "1e3",
        "NaN",
        "nan",
        "Inf",
        "-inf",
        "+5",
        "007",
        " 7 ",
        "\t8",
        "9223372036854775807",
        "9223372036854775808",
        "1e400",
        "0x10",
        "true",
        "FALSE",
        "2024-02-29",
        "2024-02-30",
        "2024-03-01T10:00:00+02:00",
        "2024-03-01 10:00:00",
        "03/04/2024",
        "13/04/2024",
        "caf\u{e9}",
        "cafe\u{301}",
        "\u{a0}",
        "\u{2003}5",
        "1,234",
        "1.234,5",
        "a b",
        "it's",
        // Whole numbers that share a Float with a neighbour, which a missing-value code
        // tells apart by its digits (step 55a4).
        "9007199254740992",
        "9007199254740993",
        "-9007199254740993",
        "9007199254740993.0",
        "12345678901234567890",
        "12345678901234567891",
        "9,007,199,254,740,993",
        "9.007.199.254.740.992",
        "00",
        "+9007199254740992",
        "+9007199254740993",
        "+12345678901234567891",
    ];

    /// One cell of a column of the given kind. `odd` is how rarely the cell is something
    /// else: one in so many.
    fn cell(kind: u8, odd: u64, draw: &mut Draw) -> String {
        if draw.below(odd) == 0 {
            return draw.pick(&ODD).to_string();
        }
        match kind % 9 {
            0 => (draw.below(41) as i64 - 20).to_string(),
            1 => {
                let k = draw.below(2_000) as i64 - 1_000;
                if draw.below(odd) == 0 {
                    format!("{}.{}", k, draw.below(10))
                } else {
                    k.to_string()
                }
            }
            2 => format!("{}.{:02}", draw.below(500) as i64 - 250, draw.below(100)),
            3 => draw
                .pick(&[
                    "north",
                    "south",
                    " east",
                    "west ",
                    "caf\u{e9}",
                    "a b",
                    "it's",
                    "x",
                ])
                .to_string(),
            4 => draw.pick(&["true", "false", "TRUE", "False"]).to_string(),
            5 => format!(
                "20{:02}-{:02}-{:02}",
                draw.below(30),
                1 + draw.below(12),
                1 + draw.below(28)
            ),
            6 => format!(
                "2024-03-{:02}T{:02}:30:00{}",
                1 + draw.below(28),
                draw.below(24),
                // No mark, a mark of UTC in each way it is written, and offsets that move
                // the clock (open decision #459).
                draw.pick(&[
                    "", "", "", "Z", "Z", "+02:00", "+00:00", "-00:00", "+0000", "-05:30", "+00",
                ])
            ),
            7 => format!(
                "{:02}/{:02}/20{:02}",
                1 + draw.below(28),
                1 + draw.below(12),
                draw.below(30)
            ),
            _ => draw.pick(&["", "", "", "NA", ".", "1"]).to_string(),
        }
    }

    /// A cell as a file writes it: quoted when it must be and sometimes when it need not be,
    /// and now and then left unquoted where it must be, which makes a row of the wrong width.
    fn written(value: &str, delim: char, draw: &mut Draw) -> String {
        let must = value.contains(delim) || value.contains('"') || value.contains('\n');
        let careless = draw.below(40) == 0;
        if (must && !careless) || draw.below(25) == 0 {
            format!("\"{}\"", value.replace('"', "\"\""))
        } else {
            value.to_string()
        }
    }

    /// A file of `rows` rows whose columns are of the kinds given, from one seed, with the
    /// accidents a file has: a row of the wrong width, a blank line, a line break inside a
    /// quoted value, text after a closing quote, a byte that is not UTF-8, a quote never
    /// closed, a byte-order mark, a last line without a line break.
    fn generated(kinds: &[u8], rows: usize, seed: u64, delim: char) -> Vec<u8> {
        let mut draw = Draw(seed);
        let mut text: Vec<u8> = Vec::new();
        if draw.below(20) == 0 {
            text.extend_from_slice(b"\xEF\xBB\xBF");
        }
        let line_end: &[u8] = if draw.below(4) == 0 { b"\r\n" } else { b"\n" };
        let header: Vec<&str> = match draw.below(12) {
            0 => vec!["a", "a", "c", "d"],
            1 => vec!["a", "A", "c", "d"],
            2 => vec!["A b", "", "c", "d"],
            3 => vec!["First Name", "first_name", "c", "d"],
            4 => vec!["Wage (USD)", "b", "C c", "d"],
            _ => vec!["a", "b", "c", "d"],
        };
        let header: Vec<String> = header[..kinds.len()]
            .iter()
            .map(|name| written(name, delim, &mut draw))
            .collect();
        text.extend_from_slice(header.join(&delim.to_string()).as_bytes());
        text.extend_from_slice(line_end);
        // An accident is rare in a long file and common in a short one, so that both the
        // files that read and the files that are refused are many. A long file keeps to its
        // kinds for the 1,000 rows its types are guessed from and has its odd cells after
        // them, where a value meets a type already settled: a decimal among whole numbers,
        // text among numbers, a `NaN`.
        let rare = (rows as u64 * 12).max(8);
        for row in 0..rows {
            let odd = match (rows >= 990, row >= 1_000) {
                (false, _) => 60,
                (true, false) => 40_000,
                (true, true) => 25,
            };
            let mut cells: Vec<String> = kinds
                .iter()
                .map(|kind| {
                    let value = cell(*kind, odd, &mut draw);
                    written(&value, delim, &mut draw)
                })
                .collect();
            match draw.below(rare * 2) {
                0 => {
                    cells.pop();
                }
                1 => cells.push("9".to_string()),
                2 => cells[0] = "\"two\nlines\"".to_string(),
                3 => cells[0] = "\"closed\"and more".to_string(),
                4 => cells[0] = "\"never closed".to_string(),
                5 => cells[0] = "\u{0}".to_string(),
                6 => {
                    text.extend_from_slice(b"\xff");
                }
                7 => text.extend_from_slice(line_end),
                8 => {
                    text.extend_from_slice(b"  \t");
                    text.extend_from_slice(line_end);
                }
                9 => cells[0].push('\r'),
                10 => cells.push(String::new()),
                _ => {}
            }
            text.extend_from_slice(cells.join(&delim.to_string()).as_bytes());
            text.extend_from_slice(line_end);
        }
        if draw.below(5) == 0 {
            let cut = text.len() - line_end.len();
            text.truncate(cut);
        }
        // The Ctrl-Z characters that end a file of DOS, after a line break or a value.
        if draw.below(12) == 0 {
            text.resize(text.len() + 1 + draw.below(3) as usize, 0x1A);
        }
        text
    }

    /// A file of `rows` rows with the row number first and then a column of each kind and
    /// first row given: before its first row a column holds one of the missing codes, or
    /// rarely the code `-99` that some of the drawn options name, and from it on the cells
    /// of its kind, odd ones rare among its first 1,000 values and common after them. A
    /// blank line, a value of two lines and a row of the wrong width come rarely.
    fn generated_late(columns: &[(u8, usize)], rows: usize, seed: u64) -> Vec<u8> {
        let mut draw = Draw(seed);
        let mut text = String::new();
        let names = ["a", "b", "c", "d"];
        text.push_str(&names[..=columns.len()].join(","));
        text.push('\n');
        let mut values = vec![0usize; columns.len()];
        for row in 0..rows {
            let mut cells = vec![row.to_string()];
            for (at, (kind, first)) in columns.iter().enumerate() {
                if row < *first {
                    let code = match draw.below(400) {
                        0 => "-99",
                        1..=40 => "NA",
                        41..=60 => ".",
                        61..=70 => " ",
                        _ => "",
                    };
                    cells.push(code.to_string());
                } else {
                    let odd = if values[at] < 1_000 { 40_000 } else { 25 };
                    let value = cell(*kind, odd, &mut draw);
                    if !matches!(value.trim(), "" | "NA" | ".") {
                        values[at] += 1;
                    }
                    cells.push(written(&value, ',', &mut draw));
                }
            }
            match draw.below(rows as u64 * 6) {
                0 => {
                    cells.pop();
                }
                1 => text.push('\n'),
                2 => cells[0] = format!("\"{row}\ntwo\""),
                _ => {}
            }
            text.push_str(&cells.join(","));
            text.push('\n');
        }
        text.into_bytes()
    }

    /// The options a file of `columns` columns is read with, from one number.
    fn drawn_options(seed: u64, delim: char, columns: usize) -> CsvOptions {
        let mut draw = Draw(seed);
        let delim = match draw.below(4) {
            0 => None,
            1 => Some(b','),
            _ => Some(delim as u8),
        };
        let quote = match draw.below(8) {
            0 => None,
            1 => Some(b'\''),
            _ => Some(b'"'),
        };
        let header = draw.below(5) != 0;
        let skip = [0, 0, 0, 0, 1, 2][draw.below(6) as usize];
        let na_values = match draw.below(8) {
            0 => vec!["-99".to_string()],
            1 => vec!["x".to_string(), "-99".to_string(), "0".to_string()],
            2 => vec!["NaN".to_string()],
            3 => vec![" 7 ".to_string(), "north".to_string(), "1e3".to_string()],
            4 => vec![
                "9007199254740993".to_string(),
                "12345678901234567890".to_string(),
                "-0".to_string(),
            ],
            5 => vec![
                "9,007,199,254,740,993".to_string(),
                "007".to_string(),
                " +12345678901234567891 ".to_string(),
            ],
            _ => Vec::new(),
        };
        let names = if draw.below(5) == 0 {
            NameRule::Snake
        } else {
            NameRule::Keep
        };
        let numbers = match draw.below(8) {
            0 => NumberFormat {
                decimal: b',',
                thousands: Some(b'.'),
            },
            1 => NumberFormat {
                decimal: b'.',
                thousands: Some(b','),
            },
            _ => NumberFormat::default(),
        };
        let spec = |draw: &mut Draw| match draw.below(8) {
            0 => TypeSpec::Int,
            1 => TypeSpec::Float,
            2 => TypeSpec::Bool,
            3 => TypeSpec::Str,
            4 => TypeSpec::Date(None),
            5 => TypeSpec::DateTime(None),
            6 => TypeSpec::Date(DateFormat::new("%d/%m/%Y").ok()),
            _ => TypeSpec::DateTime(DateFormat::new("%Y-%m-%dT%H:%M:%S").ok()),
        };
        // Names given in the call, now and then (open decision #466): mostly a name for
        // each column, at times one too many, a name twice, or two that differ in case.
        let given: Option<Vec<String>> = match draw.below(14) {
            0 | 1 => Some(&["p", "q", "r", "s"][..columns]),
            2 => Some(&["p", "q", "r", "s", "t"][..columns + 1]),
            3 => Some(&["p", "p", "r", "s"][..columns]),
            4 => Some(&["p", "P", "r", "s"][..columns]),
            _ => None,
        }
        .map(|names| names.iter().map(|name| name.to_string()).collect());
        // The columns a type is declared for: mostly ones the file has.
        let named = if given.is_some() {
            ["p", "q", "r"]
        } else if header {
            ["a", "b", "c"]
        } else {
            ["v1", "v2", "v3"]
        };
        let named = named.into_iter().take(columns).zip([5, 5, 9]);
        let mut types = Vec::new();
        for (name, rarely) in named.chain([("no_such", 40)]) {
            if draw.below(rarely) == 0 {
                let spec = spec(&mut draw);
                types.push((name.to_string(), spec));
            }
        }
        CsvOptions {
            delim,
            header,
            skip,
            na_values,
            types,
            names,
            given,
            quote,
            numbers,
            encoding: None,
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(property_cases(600)))]

        /// A generated file, short or just past the rows a type is guessed from, reads as it
        /// did at any chunk size.
        #[test]
        fn generated_files_read_as_before(
            kinds in prop::collection::vec(0u8..9, 1..=4),
            rows in prop_oneof![0usize..40, 990usize..1_060],
            seed in any::<u64>(),
            chosen in any::<u64>(),
            delim in prop::sample::select(vec![',', ',', ';', '\t', '|']),
            size in 1usize..400,
        ) {
            let bytes = generated(&kinds, rows, seed, delim);
            let options = drawn_options(chosen, delim, kinds.len());
            let sizes = [size, 1, 61, 4096, bytes.len() + 1, CHUNK_BYTES];
            if let Err(what) = agree(&bytes, &options, &sizes) {
                prop_assert!(false, "{}", &what[..what.len().min(6_000)]);
            }
        }

        /// A generated file whose columns begin in any row, before the 1,000th, just past
        /// it, far past it, or never, reads alike by both readers at any chunk size (open
        /// decision #458).
        #[test]
        fn generated_files_with_late_columns_read_alike(
            columns in prop::collection::vec(
                (0u8..9, prop_oneof![
                    Just(0usize),
                    985usize..1_015,
                    1_000usize..1_300,
                    Just(usize::MAX),
                ]),
                1..=3,
            ),
            rows in prop_oneof![995usize..1_010, 1_000usize..2_450],
            seed in any::<u64>(),
            chosen in any::<u64>(),
            size in 1usize..4_000,
        ) {
            let bytes = generated_late(&columns, rows, seed);
            let options = drawn_options(chosen, ',', columns.len() + 1);
            let sizes = [size, 4096, CHUNK_BYTES];
            if let Err(what) = agree(&bytes, &options, &sizes) {
                prop_assert!(false, "{}", &what[..what.len().min(6_000)]);
            }
        }

        /// The pieces a delimited file is made of, in any order: delimiters, quotes, line
        /// breaks, numbers, missing markers, a character of two bytes, a byte of none.
        #[test]
        fn any_order_of_the_pieces_reads_as_before(
            pieces in prop::collection::vec(
                prop::sample::select(vec![
                    &b","[..], b",", b";", b"\t", b"\"", b"\"", b"\"\"", b"\n", b"\n", b"\r\n",
                    b"\r", b" ", b"a", b"b", b"1", b"-0", b"1.5", b"NA", b".", b"x", b"-99",
                    b"\xc3\xa9", b"e\xcc\x81", b"\xff", b"'", b"|", b"true", b"2024-01-02", b"NaN",
                    b"\xc2\xa0",
                ]),
                0..40,
            ),
            chosen in any::<u64>(),
        ) {
            let bytes: Vec<u8> = pieces.concat();
            let options = drawn_options(chosen, ';', 2);
            if let Err(what) = agree(&bytes, &options, &chunk_sizes(bytes.len())) {
                prop_assert!(false, "{}", what);
            }
        }

        /// Any bytes at all read as they did, or are refused as they were.
        #[test]
        fn any_bytes_read_as_before(
            bytes in prop::collection::vec(any::<u8>(), 0..200),
            chosen in any::<u64>(),
        ) {
            let options = drawn_options(chosen, ',', 2);
            if let Err(what) = agree(&bytes, &options, &chunk_sizes(bytes.len())) {
                prop_assert!(false, "{}", what);
            }
        }

        /// A number read the short way is the number the rule reads, to the bit, in every
        /// number format the options can express, the absurd ones included: a decimal mark
        /// or a separator that is itself a digit or a minus sign.
        #[test]
        fn numbers_read_the_short_way_are_the_numbers_of_the_rule(
            text in prop_oneof![
                prop::string::string_regex("[-+]?[0-9]{0,19}").unwrap(),
                prop::string::string_regex("-?[0-9]{0,16}[.,]?[0-9]{0,16}").unwrap(),
                prop::string::string_regex("[-+]?[0-9]{0,4}[.,]?[0-9]{0,4}([eE][-+]?[0-9]{0,3})?").unwrap(),
                prop::string::string_regex("[-+.,0-9eE ]{0,12}").unwrap(),
            ],
            decimal in prop::sample::select(vec![b'.', b'.', b',', b'5', b'-']),
            thousands in prop::sample::select(vec![None, None, Some(b','), Some(b'.'), Some(b' '), Some(b'1'), Some(b'-')]),
        ) {
            let fmt = &NumberFormat { decimal, thousands };
            prop_assert_eq!(super::super::parse_int(&text, fmt), super::parse_int(&text, fmt));
            prop_assert_eq!(
                super::super::parse_float(&text, fmt).map(f64::to_bits),
                super::parse_float(&text, fmt).map(f64::to_bits)
            );
            // The digits of a whole number, by which a missing-value code is compared.
            prop_assert_eq!(
                super::super::whole_number(&text, fmt).map(|(negative, digits)| (negative, digits.into_owned())),
                super::whole_number(&text, fmt)
            );
            // A text that is an Int is written as a whole number, and its digits are its own.
            if let Some(k) = super::parse_int(&text, fmt) {
                let (negative, digits) = super::whole_number(&text, fmt).expect("an Int is a whole number");
                prop_assert_eq!(negative, k < 0);
                prop_assert_eq!(digits.parse::<u64>().unwrap_or(0), k.unsigned_abs());
            }
        }

        /// The short ways taken for the commonest cells give what the general rules give: a
        /// whole number of up to eighteen digits, a cell with no white space at its ends, a
        /// cell compared with the `na_values:`, and the type guessed from values seen one at
        /// a time.
        #[test]
        fn the_short_ways_give_what_the_rules_give(
            texts in prop::collection::vec(
                prop_oneof![
                    prop::string::string_regex("[-+]?[0-9]{0,21}").unwrap(),
                    prop::string::string_regex("[ \t\u{a0}\u{2003}\u{b}\u{c}\u{1c}\u{85}]{0,2}[-0-9a.NAen]{0,6}[ \n\r\u{a0}\u{1f}]{0,2}").unwrap(),
                    prop::sample::select(ODD.to_vec()).prop_map(str::to_string),
                    any::<String>(),
                ],
                0..12,
            ),
            chosen in any::<u64>(),
        ) {
            let options = drawn_options(chosen, ',', 3);
            let fmt = &options.numbers;
            let na = NaValues::new(&options);
            let before: Vec<super::NaValue> = options
                .na_values
                .iter()
                .map(|t| super::NaValue {
                    text: t.trim().to_string(),
                    number: super::parse_float(t.trim(), fmt),
                    whole: super::whole_number(t.trim(), fmt),
                })
                .collect();
            let mut guess = Guess::new();
            let mut values: Vec<&str> = Vec::new();
            for text in &texts {
                prop_assert_eq!(super::super::parse_int(text, fmt), super::parse_int(text, fmt));
                prop_assert_eq!(
                    super::super::parse_float(text, fmt).map(f64::to_bits),
                    super::parse_float(text, fmt).map(f64::to_bits)
                );
                prop_assert_eq!(super::super::trimmed(text), text.trim());
                let now = match super::super::classify(text, &na, fmt) {
                    super::super::Cell::Missing(_) => (0, 0, ""),
                    super::super::Cell::NaValue(i) => (1, i, ""),
                    super::super::Cell::Value(value, number) => {
                        if let Some(number) = number {
                            let again = super::parse_float(value, fmt);
                            prop_assert_eq!(number.map(f64::to_bits), again.map(f64::to_bits));
                        }
                        guess.see(value, fmt);
                        values.push(value);
                        (2, 0, value)
                    }
                };
                let was = match super::classify(text, &before, fmt) {
                    super::Cell::Missing(_) => (0, 0, ""),
                    super::Cell::NaValue(i) => (1, i, ""),
                    super::Cell::Value(value) => (2, 0, value),
                };
                prop_assert_eq!(now, was);
            }
            prop_assert_eq!(guess.settle(), super::guess(values.into_iter(), fmt));
        }
    }
}
