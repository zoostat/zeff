//! A file's values, parsed chunk by chunk and joined in the order of the file (open decisions
//! #51 and #339).
//!
//! A chunk is a run of whole records. It is parsed on its own: each value once, straight into
//! a buffer of its column's type, by rules settled before the first chunk is read (the names,
//! the types guessed from the first 1,000 rows or declared, the `na_values:`). A chunk knows
//! nothing of the chunks before it, so it counts its rows and lines from 0, and what it cannot
//! settle alone it only records: the first value that does not fit a column, and the first
//! decimal in a column guessed as whole numbers. The join puts the chunks' buffers one after
//! another and settles those for the whole column, so that the frame is the same whatever the
//! size of a chunk, and will be the same when the chunks are parsed side by side.

use super::scan::Records;
use super::{
    Cell, CsvError, CsvOptions, GUESS_ROWS, NaValues, NotFitting, NumberFormat, TypeSpec, classify,
    date_like_note, digits, escaped, missing_codes_note, normalisation_warning, parse_bool,
    parse_float, parse_int, plain_decimal, row_and_line, shown,
};
use zeff_columns::{Column, Missing};
use zeff_dates::{DateFormat, parse_iso_date, parse_iso_datetime};
use zeff_diagnostics::{Diagnostic, count};

/// What every chunk is read by, settled once for the file.
pub(super) struct Rules<'a> {
    /// The type of each column: declared with `types:`, or guessed from the first rows.
    pub(super) specs: &'a [TypeSpec],
    /// Whether each column's type was declared.
    pub(super) declared: &'a [bool],
    /// Whether each column's type was guessed from its first values further down, its first
    /// rows holding none (open decision #458).
    pub(super) late: &'a [bool],
    pub(super) na: &'a NaValues,
    pub(super) numbers: NumberFormat,
    /// Whether a cell that is a run of digits is the whole number it spells and nothing
    /// else: there are no `na_values:` it might be one of, and the number format leaves
    /// digits as they are. Such a cell is read without the general rules being asked.
    short_ints: bool,
    /// The same for a cell that is digits with a point among them, in the format with a
    /// `.` decimal mark and no grouping.
    short_decimals: bool,
}

impl<'a> Rules<'a> {
    pub(super) fn new(
        specs: &'a [TypeSpec],
        declared: &'a [bool],
        late: &'a [bool],
        na: &'a NaValues,
        numbers: NumberFormat,
    ) -> Rules<'a> {
        Rules {
            specs,
            declared,
            late,
            na,
            numbers,
            short_ints: na.is_empty() && numbers.digits_stand(),
            short_decimals: na.is_empty() && numbers.is_plain(),
        }
    }
}

/// A value that does not fit its column: where it stands and what it is.
pub(super) struct Misfit {
    row: usize,
    line: usize,
    value: String,
}

/// A record with another number of fields than the header: where it stands and how many it
/// has.
#[derive(Clone, Copy)]
pub(super) struct Uneven {
    pub(super) row: usize,
    pub(super) line: usize,
    pub(super) found: usize,
}

/// The values of a column guessed or declared as whole numbers. A guessed column may hold a
/// decimal beyond the rows the guess looked at (open decision #169): from the first one the
/// chunk meets, it reads Floats.
#[derive(Default)]
struct Ints {
    declared: bool,
    /// The rows before the first decimal.
    ints: Vec<i64>,
    /// The rows from the first decimal on.
    floats: Vec<f64>,
    /// The rows among `ints` written as a zero with a minus sign. As a whole number that is
    /// 0, and as a Float it is -0.0: the join needs to know which rows they are when an
    /// earlier chunk has already made the column one of Floats.
    negative_zeros: Vec<usize>,
    /// The first decimal: its row and line in the chunk, and its text.
    widened: Option<Misfit>,
    /// How many of `floats` were `NaN`, which is read as `NA`.
    nan: usize,
}

impl Ints {
    /// A value of the column. `false` when it is no number the column can take.
    #[inline]
    fn push(
        &mut self,
        value: &str,
        number: Option<Option<f64>>,
        (row, line): (usize, usize),
        fmt: &NumberFormat,
        missing: &mut Vec<usize>,
    ) -> bool {
        if self.widened.is_none() {
            if let Some(k) = parse_int(value, fmt) {
                if k == 0 && !self.declared && value.as_bytes().first() == Some(&b'-') {
                    self.negative_zeros.push(row);
                }
                self.ints.push(k);
                return true;
            }
            if self.declared {
                self.ints.push(0);
                return false;
            }
            return match number.unwrap_or_else(|| parse_float(value, fmt)) {
                Some(x) => {
                    self.widened = Some(Misfit {
                        row,
                        line,
                        value: value.to_string(),
                    });
                    self.float(x, row, missing);
                    true
                }
                None => {
                    self.ints.push(0);
                    false
                }
            };
        }
        match number.unwrap_or_else(|| parse_float(value, fmt)) {
            Some(x) => {
                self.float(x, row, missing);
                true
            }
            None => {
                self.floats.push(0.0);
                false
            }
        }
    }

    fn float(&mut self, x: f64, row: usize, missing: &mut Vec<usize>) {
        if x.is_nan() {
            self.nan += 1;
            missing.push(row);
            self.floats.push(0.0);
        } else {
            self.floats.push(x);
        }
    }

    fn clear(&mut self) {
        self.ints.clear();
        self.floats.clear();
        self.negative_zeros.clear();
        self.widened = None;
        self.nan = 0;
    }
}

/// The values of one column in one chunk. A row that is `NA` holds the type's zero.
enum Values<'a> {
    Bool(Vec<Option<bool>>),
    Int(Ints),
    Float {
        values: Vec<f64>,
        nan: usize,
    },
    /// The text of the values one after another, and where each ends. Text keeps its spaces:
    /// only the missing markers are recognised trimmed.
    Str {
        text: String,
        ends: Vec<usize>,
    },
    Date {
        format: Option<&'a DateFormat>,
        values: Vec<i32>,
    },
    DateTime {
        format: Option<&'a DateFormat>,
        values: Vec<i64>,
        /// How many values had a time-zone offset (W0702).
        offsets: usize,
    },
}

/// One column in one chunk.
pub(super) struct Piece<'a> {
    values: Values<'a>,
    /// The rows of the chunk that are `NA`, in rising order.
    missing: Vec<usize>,
    /// How many values each of the `na_values:` took, by its position in the option; empty
    /// until one does.
    na_hits: Vec<usize>,
    /// How many cells were empty, `NA` and `.`.
    codes: [usize; 3],
    /// The first value that does not fit the column.
    misfit: Option<Misfit>,
}

impl<'a> Piece<'a> {
    fn new(spec: &'a TypeSpec, declared: bool) -> Piece<'a> {
        let values = match spec {
            TypeSpec::Bool => Values::Bool(Vec::new()),
            TypeSpec::Int => Values::Int(Ints {
                declared,
                ..Ints::default()
            }),
            TypeSpec::Float => Values::Float {
                values: Vec::new(),
                nan: 0,
            },
            TypeSpec::Str => Values::Str {
                text: String::new(),
                ends: Vec::new(),
            },
            TypeSpec::Date(format) => Values::Date {
                format: format.as_ref(),
                values: Vec::new(),
            },
            TypeSpec::DateTime(format) => Values::DateTime {
                format: format.as_ref(),
                values: Vec::new(),
                offsets: 0,
            },
        };
        Piece {
            values,
            missing: Vec::new(),
            na_hits: Vec::new(),
            codes: [0; 3],
            misfit: None,
        }
    }

    /// The cell of row `row`, which began on line `line`: parsed once, into the column.
    #[inline]
    fn push(&mut self, raw: &str, row: usize, line: usize, rules: &Rules<'_>) {
        // The commonest cells of a large file, a whole number in a column of whole numbers
        // and a decimal in a column of decimals, are the numbers they spell: no white space
        // to trim, no missing marker, and what the rules below would find, found at once.
        match &mut self.values {
            Values::Int(ints) if rules.short_ints && ints.widened.is_none() => {
                if let Some(k) = digits(raw.as_bytes()) {
                    if k == 0 && !ints.declared && raw.as_bytes().first() == Some(&b'-') {
                        ints.negative_zeros.push(row);
                    }
                    ints.ints.push(k);
                    return;
                }
            }
            Values::Float { values, .. } if rules.short_decimals => {
                if let Some(x) = plain_decimal(raw.as_bytes()) {
                    values.push(x);
                    return;
                }
            }
            _ => {}
        }
        let fmt = &rules.numbers;
        let (value, number) = match classify(raw, rules.na, fmt) {
            Cell::Value(value, number) => (value, number),
            Cell::Missing(code) => {
                self.codes[code] += 1;
                return self.skip(row);
            }
            Cell::NaValue(i) => {
                if self.na_hits.len() <= i {
                    self.na_hits.resize(i + 1, 0);
                }
                self.na_hits[i] += 1;
                return self.skip(row);
            }
        };
        let fits = match &mut self.values {
            Values::Bool(values) => {
                let parsed = parse_bool(value);
                values.push(parsed);
                parsed.is_some()
            }
            Values::Int(ints) => ints.push(value, number, (row, line), fmt, &mut self.missing),
            Values::Float { values, nan } => {
                match number.unwrap_or_else(|| parse_float(value, fmt)) {
                    Some(x) if x.is_nan() => {
                        *nan += 1;
                        self.missing.push(row);
                        values.push(0.0);
                        true
                    }
                    Some(x) => {
                        values.push(x);
                        true
                    }
                    None => {
                        values.push(0.0);
                        false
                    }
                }
            }
            Values::Str { text, ends } => {
                text.push_str(raw);
                ends.push(text.len());
                true
            }
            Values::Date { format, values } => {
                let days = match format {
                    Some(f) => f.parse_date(value),
                    None => parse_iso_date(value),
                };
                values.push(days.unwrap_or(0));
                days.is_some()
            }
            Values::DateTime {
                format,
                values,
                offsets,
            } => {
                let micros = match format {
                    Some(f) => f.parse_datetime(value),
                    None => parse_iso_datetime(value).map(|p| {
                        if p.had_offset {
                            *offsets += 1;
                        }
                        p.micros
                    }),
                };
                values.push(micros.unwrap_or(0));
                micros.is_some()
            }
        };
        if !fits && self.misfit.is_none() {
            self.misfit = Some(Misfit {
                row,
                line,
                value: value.to_string(),
            });
        }
    }

    /// A cell that is `NA`.
    fn skip(&mut self, row: usize) {
        self.missing.push(row);
        match &mut self.values {
            Values::Bool(values) => values.push(None),
            Values::Int(ints) if ints.widened.is_none() => ints.ints.push(0),
            Values::Int(ints) => ints.floats.push(0.0),
            Values::Float { values, .. } => values.push(0.0),
            Values::Str { text, ends } => ends.push(text.len()),
            Values::Date { values, .. } => values.push(0),
            Values::DateTime { values, .. } => values.push(0),
        }
    }

    fn clear(&mut self) {
        self.missing.clear();
        self.na_hits.clear();
        self.codes = [0; 3];
        self.misfit = None;
        match &mut self.values {
            Values::Bool(values) => values.clear(),
            Values::Int(ints) => ints.clear(),
            Values::Float { values, nan } => {
                values.clear();
                *nan = 0;
            }
            Values::Str { text, ends } => {
                text.clear();
                ends.clear();
            }
            Values::Date { values, .. } => values.clear(),
            Values::DateTime {
                values, offsets, ..
            } => {
                values.clear();
                *offsets = 0;
            }
        }
    }
}

/// One chunk: what the walk over its records fills, and the join empties.
pub(super) struct Chunk<'a> {
    rules: &'a Rules<'a>,
    pieces: Vec<Piece<'a>>,
    /// The records read: the rows of the chunk.
    pub(super) records: usize,
    /// The blank lines passed.
    pub(super) blank: usize,
    /// The first record with another number of fields than the header. The file cannot be
    /// read, so nothing after it is parsed.
    pub(super) uneven: Option<Uneven>,
}

impl<'a> Chunk<'a> {
    pub(super) fn new(rules: &'a Rules<'a>) -> Chunk<'a> {
        Chunk {
            rules,
            pieces: rules
                .specs
                .iter()
                .zip(rules.declared)
                .map(|(spec, declared)| Piece::new(spec, *declared))
                .collect(),
            records: 0,
            blank: 0,
            uneven: None,
        }
    }

    fn clear(&mut self) {
        for piece in &mut self.pieces {
            piece.clear();
        }
        self.records = 0;
        self.blank = 0;
        self.uneven = None;
    }
}

impl Records for Chunk<'_> {
    #[inline]
    fn field(&mut self, at: usize, raw: &str, line: usize) {
        if self.uneven.is_some() {
            return;
        }
        if let Some(piece) = self.pieces.get_mut(at) {
            piece.push(raw, self.records, line, self.rules);
        }
    }

    #[inline]
    fn end(&mut self, fields: usize, line: usize) -> bool {
        if fields != self.pieces.len() && self.uneven.is_none() {
            self.uneven = Some(Uneven {
                row: self.records,
                line,
                found: fields,
            });
        }
        self.records += 1;
        true
    }

    fn blank(&mut self) {
        self.blank += 1;
    }
}

/// The values of a whole column, as far as the chunks have been joined.
enum Store {
    Bool(Vec<Option<bool>>),
    Int(Vec<i64>),
    Float(Vec<f64>),
    /// The text of the values one after another, and the offset each starts at, with the
    /// length of the text as the last.
    Str {
        text: String,
        offsets: Vec<i64>,
    },
    Date(Vec<i32>),
    DateTime(Vec<i64>),
}

/// A whole column, as far as the chunks have been joined.
struct Whole {
    store: Store,
    missing: Missing,
    na_hits: Vec<usize>,
    codes: [usize; 3],
    nan: usize,
    offsets: usize,
    /// The first decimal of a column guessed as whole numbers: its row and line in the data,
    /// counted from 0, and its text.
    widened: Option<Misfit>,
    /// The first value that does not fit: its row and line in the data, counted from 0.
    misfit: Option<Misfit>,
}

/// How far the file has been read, for a guess at how large a column will be: the bytes of
/// data read so far and in all.
#[derive(Clone, Copy)]
pub(super) struct Progress {
    pub(super) read: usize,
    pub(super) total: usize,
}

/// Room in `values` for `extra` more. A column grows by a chunk at a time and its final size
/// is not known, so the room asked for is what the column will need if the rest of the file
/// goes on as the part read: one allocation for a regular file, in place of the doublings
/// that would each copy the column. Where that much cannot be had, the column grows as any
/// vector grows.
fn room<T>(values: &mut Vec<T>, extra: usize, progress: Progress) {
    let needed = values.len() + extra;
    if needed <= values.capacity() {
        return;
    }
    let hoped = expected(needed, progress) - values.len();
    if values.try_reserve_exact(hoped).is_err() {
        values.reserve(extra);
    }
}

/// The size a buffer that now needs `needed` will have reached at the end of the file, if the
/// rest of the file goes on as the part read. Whatever the part read was like, a byte still to
/// read adds one row at most to a column and one byte at most to its text, which bounds the
/// guess.
fn expected(needed: usize, progress: Progress) -> usize {
    let read = progress.read.max(1) as u128;
    let total = progress.total.max(progress.read);
    let scaled = needed as u128 * total as u128 / read;
    // Two in a hundred over, for rows a little shorter further down.
    let scaled = scaled + scaled / 50 + 16;
    let scaled = usize::try_from(scaled).unwrap_or(usize::MAX);
    scaled.clamp(
        needed,
        needed.saturating_add(total - progress.read).max(needed),
    )
}

/// The chunks of a file, joined in order.
pub(super) struct Join {
    columns: Vec<Whole>,
    /// The rows joined so far.
    pub(super) rows: usize,
    /// The lines of the file the joined chunks took.
    pub(super) lines: usize,
    /// The blank lines they passed.
    pub(super) blank: usize,
}

impl Join {
    pub(super) fn new(rules: &Rules<'_>) -> Join {
        let columns = rules
            .specs
            .iter()
            .map(|spec| Whole {
                store: match spec {
                    TypeSpec::Bool => Store::Bool(Vec::new()),
                    TypeSpec::Int => Store::Int(Vec::new()),
                    TypeSpec::Float => Store::Float(Vec::new()),
                    TypeSpec::Str => Store::Str {
                        text: String::new(),
                        offsets: vec![0],
                    },
                    TypeSpec::Date(_) => Store::Date(Vec::new()),
                    TypeSpec::DateTime(_) => Store::DateTime(Vec::new()),
                },
                missing: Missing::new(),
                na_hits: Vec::new(),
                codes: [0; 3],
                nan: 0,
                offsets: 0,
                widened: None,
                misfit: None,
            })
            .collect();
        Join {
            columns,
            rows: 0,
            lines: 0,
            blank: 0,
        }
    }

    /// Put a chunk after the chunks joined so far, and leave it empty for the next. `lines`
    /// is how many lines of the file the chunk took.
    pub(super) fn append(&mut self, chunk: &mut Chunk<'_>, lines: usize, progress: Progress) {
        let rows = chunk.records;
        let (rows_before, lines_before) = (self.rows, self.lines);
        // A place in the chunk as a place in the data.
        let placed = |found: Misfit| Misfit {
            row: rows_before + found.row,
            line: lines_before + found.line,
            value: found.value,
        };
        for (whole, piece) in self.columns.iter_mut().zip(&mut chunk.pieces) {
            if whole.misfit.is_none() {
                whole.misfit = piece.misfit.take().map(placed);
            }
            for (all, these) in whole.codes.iter_mut().zip(piece.codes) {
                *all += these;
            }
            for (i, hits) in piece.na_hits.iter().enumerate() {
                if whole.na_hits.len() <= i {
                    whole.na_hits.resize(i + 1, 0);
                }
                whole.na_hits[i] += hits;
            }
            if !matches!(whole.store, Store::Bool(_)) {
                whole.missing.append(rows, &piece.missing);
            }
            match (&mut whole.store, &mut piece.values) {
                (Store::Bool(all), Values::Bool(values)) => {
                    room(all, values.len(), progress);
                    all.extend_from_slice(values);
                }
                (Store::Int(all), Values::Int(ints)) => match ints.widened.take() {
                    None => {
                        room(all, ints.ints.len(), progress);
                        all.extend_from_slice(&ints.ints);
                    }
                    // The column's first decimal: the whole numbers before it become the
                    // Floats they are, and the column is one of Floats from here on.
                    Some(first) => {
                        let mut floats: Vec<f64> =
                            std::mem::take(all).into_iter().map(|k| k as f64).collect();
                        room(&mut floats, rows, progress);
                        floats.extend(ints.ints.iter().map(|&k| k as f64));
                        floats.extend_from_slice(&ints.floats);
                        whole.widened = Some(placed(first));
                        whole.nan += ints.nan;
                        whole.store = Store::Float(floats);
                    }
                },
                // A chunk of a column that an earlier chunk made one of Floats. Its whole
                // numbers are the Floats their text reads as, which differs from the number
                // converted only for a zero with a minus sign.
                (Store::Float(all), Values::Int(ints)) => {
                    room(all, rows, progress);
                    let base = all.len();
                    all.extend(ints.ints.iter().map(|&k| k as f64));
                    for &row in &ints.negative_zeros {
                        if let Some(zero) = all.get_mut(base + row) {
                            *zero = -0.0;
                        }
                    }
                    all.extend_from_slice(&ints.floats);
                    whole.nan += ints.nan;
                }
                (Store::Float(all), Values::Float { values, nan }) => {
                    room(all, values.len(), progress);
                    all.extend_from_slice(values);
                    whole.nan += *nan;
                }
                (Store::Str { text, offsets }, Values::Str { text: more, ends }) => {
                    let needed = text.len() + more.len();
                    if needed > text.capacity() {
                        let hoped = expected(needed, progress) - text.len();
                        if text.try_reserve_exact(hoped).is_err() {
                            text.reserve(more.len());
                        }
                    }
                    room(offsets, ends.len(), progress);
                    let base = text.len();
                    text.push_str(more);
                    offsets.extend(ends.iter().map(|end| (base + end) as i64));
                }
                (Store::Date(all), Values::Date { values, .. }) => {
                    room(all, values.len(), progress);
                    all.extend_from_slice(values);
                }
                (
                    Store::DateTime(all),
                    Values::DateTime {
                        values, offsets, ..
                    },
                ) => {
                    room(all, values.len(), progress);
                    all.extend_from_slice(values);
                    whole.offsets += *offsets;
                }
                // A column's chunks are of the column's type.
                _ => {}
            }
        }
        self.rows += rows;
        self.lines += lines;
        self.blank += chunk.blank;
        chunk.clear();
    }

    /// The columns, with what is said about each: the first value that fits no column stops
    /// the import, as it always has, the leftmost column first. `first_line` is the line of
    /// the file the data begin on.
    pub(super) fn finish(
        self,
        names: &[String],
        rules: &Rules<'_>,
        options: &CsvOptions,
        first_line: usize,
        messages: &mut Vec<Diagnostic>,
        replaced: &mut Vec<usize>,
    ) -> Result<Vec<(String, Column)>, CsvError> {
        // Every column with a value that does not fit, from the left (open decision #326,
        // item 7).
        let mut misfits = self.columns.iter().enumerate().filter_map(|(c, whole)| {
            whole.misfit.as_ref().map(|misfit| NotFitting {
                row: misfit.row + 1,
                line: first_line + misfit.line,
                column: names[c].clone(),
                value: misfit.value.clone(),
                ty: rules.specs[c].column_type(),
                declared: rules.declared[c],
                late: rules.late[c],
            })
        });
        if let Some(first) = misfits.next() {
            return Err(CsvError::DoesNotFit {
                row: first.row,
                line: first.line,
                column: first.column,
                value: first.value,
                ty: first.ty,
                declared: first.declared,
                late: first.late,
                others: misfits.collect(),
            });
        }
        let mut columns = Vec::with_capacity(self.columns.len());
        for (((whole, name), declared), late) in self
            .columns
            .into_iter()
            .zip(names)
            .zip(rules.declared)
            .zip(rules.late)
        {
            let Whole {
                store,
                missing,
                na_hits,
                codes,
                nan,
                offsets,
                widened,
                ..
            } = whole;
            let column = match store {
                Store::Bool(values) => Column::bools(values),
                Store::Int(mut values) => {
                    values.shrink_to_fit();
                    Column::ints_from_parts(values, missing)
                }
                Store::Float(mut values) => {
                    if let Some(first) = widened {
                        messages.push(Diagnostic::plain_note(format!(
                            "{} read as Float: its first {} {} hold whole numbers, and {} holds {}",
                            shown(name),
                            count(GUESS_ROWS as u64),
                            if *late { "values" } else { "rows" },
                            row_and_line(first.row + 1, first_line + first.line),
                            first.value
                        )));
                    }
                    values.shrink_to_fit();
                    Column::floats_from_parts(values, missing).0
                }
                Store::Str {
                    mut text,
                    mut offsets,
                } => {
                    let values = || {
                        offsets
                            .windows(2)
                            .filter(|w| w[1] > w[0])
                            .filter_map(|w| text.get(w[0] as usize..w[1] as usize))
                    };
                    if !declared {
                        date_like_note(name, values().map(str::trim), messages);
                    }
                    if !text.is_ascii() {
                        normalisation_warning(name, values(), messages);
                        // The rows whose text holds the replacement character (open decision
                        // #326, item 6), counted from 0.
                        if text.contains('\u{FFFD}') {
                            replaced.extend(
                                offsets
                                    .windows(2)
                                    .enumerate()
                                    .filter(|(_, w)| {
                                        text[w[0] as usize..w[1] as usize].contains('\u{FFFD}')
                                    })
                                    .map(|(row, _)| row),
                            );
                        }
                    }
                    text.shrink_to_fit();
                    offsets.shrink_to_fit();
                    // The text was put together from whole values, so the offsets are theirs.
                    Column::strs_from_parts(text, offsets, missing)
                        .unwrap_or_else(|| unreachable!())
                }
                Store::Date(mut values) => {
                    values.shrink_to_fit();
                    Column::dates_from_parts(values, missing)
                }
                Store::DateTime(mut values) => {
                    values.shrink_to_fit();
                    Column::datetimes_from_parts(values, missing)
                }
            };
            messages.extend(missing_codes_note(name, codes));
            let total: usize = na_hits.iter().sum();
            if total > 0 {
                // A code with a line break in it is written on the note's one line.
                let which: Vec<String> = na_hits
                    .iter()
                    .zip(&options.na_values)
                    .filter(|(hits, _)| **hits > 0)
                    .map(|(_, value)| escaped(value))
                    .collect();
                messages.push(Diagnostic::plain_note(format!(
                    "{} {} of {} read as NA from na_values {}",
                    count(total as u64),
                    if total == 1 { "value" } else { "values" },
                    shown(name),
                    which.join(", ")
                )));
            }
            if nan > 0 {
                messages.push(Diagnostic::plain_note(format!(
                    "{} {} of {} read as NA from NaN",
                    count(nan as u64),
                    if nan == 1 { "value" } else { "values" },
                    shown(name)
                )));
            }
            if offsets > 0 {
                messages.push(Diagnostic::warning(
                    "W0702",
                    format!(
                        "{} {} of {} had a time-zone offset and {} converted to UTC",
                        count(offsets as u64),
                        if offsets == 1 { "value" } else { "values" },
                        shown(name),
                        if offsets == 1 { "was" } else { "were" }
                    ),
                ));
            }
            columns.push((name.clone(), column));
        }
        Ok(columns)
    }
}
