//! `data.suggest_kinds()` (open decision #305; release 0.11.0, step 41): the statistical kind of
//! each variable as its values suggest it, with what was seen and the statement that would make
//! it so. A plain text file carries no labels, value labels or categories, so a 0/1 code, a
//! category held as text or the unit and time of a panel come in as bare numbers and text; this
//! reads the values and says what they look like. It prints and changes nothing: a suggestion
//! becomes a kind only when its statement is written into the script and run.
//!
//! The rules are point 2 of the entry, and Zemp Lite's Variables view takes its suggestions from
//! this function, so the two never differ:
//!
//! - **yes / no**: an Int or Float variable whose values are 0 and 1 and nothing else but `NA`;
//! - **category**: a text variable of at most 50 distinct values;
//! - **a code**: a whole-number variable of more than 50 distinct values that are exactly the
//!   whole numbers from 1, or from 0, up to their count, with no gap;
//! - **a panel**: two variables that together pick out every row once, the first repeating (a
//!   unit: whole numbers or text) and the second a `Date` or whole numbers from 1800 to 2100 (a
//!   time), neither with `NA`;
//! - **a date**: a text variable whose every value is a date written `YYYY-MM-DD`, the form
//!   `to(x, Date)` reads.
//!
//! A variable with a label, value labels or a measurement level, one of a declared panel, and
//! one already of another type than Int, Float or Str, is given none; so is a variable with no
//! values or with one value only. Every other number reads as a measurement. The closing lines
//! name the variables not suggested and why.

use std::collections::BTreeSet;

use zeff_columns::{Column, ColumnType, Groups, MetadataKey, Value as Cell};
use zeff_core::dag::written_name;
use zeff_core::display::cell;
use zeff_core::runtime::{Args, CallContext, Fail};
use zeff_core::value::{Align, Behind, Frame, Table, Value};
use zeff_diagnostics::count;

use crate::verbs::the_frame;

/// The most distinct values a text variable may have to be suggested as a category; a
/// whole-number variable needs more than this to be suggested as a code (open decision #305,
/// point 2, the owner's default).
pub const MOST_LEVELS: usize = 50;

/// The years a whole-number variable's values must lie within to be a panel's time.
const YEARS: std::ops::RangeInclusive<i64> = 1800..=2100;

/// The most names a closing line lists before it gives the count of the rest.
const NAMES_LISTED: usize = 20;

/// The distinct values of a variable other than `NA`, by its type.
enum Values<'a> {
    Ints(BTreeSet<i64>),
    /// The bits of each value, `-0.0` taken as `0.0`.
    Floats(BTreeSet<u64>),
    Texts(BTreeSet<&'a str>),
    Dates(BTreeSet<i32>),
    /// A type whose values are not read here.
    Other,
}

impl Values<'_> {
    fn of(column: &Column) -> Values<'_> {
        let present = (0..column.len()).filter_map(|r| match column.get(r) {
            Some(Cell::Na) | None => None,
            Some(value) => Some(value),
        });
        match column.ty() {
            ColumnType::Int => Values::Ints(
                present
                    .filter_map(|v| if let Cell::Int(i) = v { Some(i) } else { None })
                    .collect(),
            ),
            ColumnType::Float => Values::Floats(
                present
                    .filter_map(|v| match v {
                        // `-0.0` is the same value as `0.0`, and is counted with it.
                        Cell::Float(x) => Some(if x == 0.0 { 0.0 } else { x }.to_bits()),
                        _ => None,
                    })
                    .collect(),
            ),
            ColumnType::Str => Values::Texts(
                present
                    .filter_map(|v| if let Cell::Str(s) = v { Some(s) } else { None })
                    .collect(),
            ),
            ColumnType::Date => Values::Dates(
                present
                    .filter_map(|v| if let Cell::Date(d) = v { Some(d) } else { None })
                    .collect(),
            ),
            _ => Values::Other,
        }
    }

    /// The number of distinct values, `None` for a type not read.
    fn distinct(&self) -> Option<usize> {
        match self {
            Values::Ints(set) => Some(set.len()),
            Values::Floats(set) => Some(set.len()),
            Values::Texts(set) => Some(set.len()),
            Values::Dates(set) => Some(set.len()),
            Values::Other => None,
        }
    }

    /// Whether the values are exactly 0 and 1.
    fn zero_and_one(&self) -> bool {
        match self {
            Values::Ints(set) => set.len() == 2 && set.contains(&0) && set.contains(&1),
            Values::Floats(set) => {
                set.len() == 2
                    && set.contains(&0.0_f64.to_bits())
                    && set.contains(&1.0_f64.to_bits())
            }
            _ => false,
        }
    }
}

/// What a variable is suggested as.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// The unit of a panel, with the position of its time.
    Unit(usize),
    /// The time of a panel, with the position of its unit.
    Time(usize),
    YesNo,
    Category,
    Code,
    Date,
}

/// Why a variable is given no suggestion, in the order the closing lines give them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Reason {
    Measurement,
    LongText,
    OneValue,
    NoValues,
    OfAKind,
    Labelled,
    Panel,
}

impl Reason {
    fn words(self) -> String {
        match self {
            Reason::Measurement => "read as measurements".to_string(),
            Reason::LongText => format!("text of more than {MOST_LEVELS} values"),
            Reason::OneValue => "with one value".to_string(),
            Reason::NoValues => "with no values".to_string(),
            Reason::OfAKind => "already of a kind".to_string(),
            Reason::Labelled => "already labelled".to_string(),
            Reason::Panel => "already the declared panel".to_string(),
        }
    }
}

/// A variable with a label, value labels or a measurement level: what the file or the script
/// has said of it is not second-guessed.
fn labelled(column: &Column) -> bool {
    let metadata = column.metadata();
    [
        MetadataKey::Label,
        MetadataKey::ValueLabels,
        MetadataKey::Measure,
    ]
    .into_iter()
    .any(|key| metadata.get(key).is_some_and(|text| !text.is_empty()))
}

/// The first unit and time, in the frame's order, that together pick out every row once: the
/// unit whole numbers or text that repeat, the time a `Date` or whole numbers from 1800 to
/// 2100, neither with `NA` nor of one value.
fn panel_of(columns: &[&Column], values: &[Values<'_>], free: &[bool]) -> Option<(usize, usize)> {
    let rows = columns.first().map_or(0, |c| c.len());
    let whole = |i: usize| columns[i].n_missing() == 0 && free[i];
    let distinct = |i: usize| values[i].distinct().unwrap_or(0);
    let units: Vec<usize> = (0..columns.len())
        .filter(|&i| {
            whole(i)
                && matches!(columns[i].ty(), ColumnType::Int | ColumnType::Str)
                && distinct(i) >= 2
                && distinct(i) < rows
        })
        .collect();
    let times: Vec<usize> = (0..columns.len())
        .filter(|&i| {
            whole(i)
                && distinct(i) >= 2
                && match &values[i] {
                    Values::Dates(_) => true,
                    Values::Ints(set) => set.iter().all(|year| YEARS.contains(year)),
                    _ => false,
                }
        })
        .collect();
    for &unit in &units {
        for &time in &times {
            if unit == time || distinct(unit).saturating_mul(distinct(time)) < rows {
                continue;
            }
            let once = Groups::by(&[columns[unit], columns[time]]).is_ok_and(|g| g.len() == rows);
            if once {
                return Some((unit, time));
            }
        }
    }
    None
}

/// The names of a closing line: up to twenty, then the count of the rest.
fn listed(names: &[&str]) -> String {
    if names.len() <= NAMES_LISTED {
        return names.join(", ");
    }
    format!(
        "{}, and {} more",
        names[..NAMES_LISTED].join(", "),
        count((names.len() - NAMES_LISTED) as u64)
    )
}

/// `data.suggest_kinds()`: a table of one row per variable suggested a kind (the variable, its
/// type, what was seen, the kind and the statement that makes it so) and closing lines naming
/// the rest; the frame is not changed.
pub fn suggest_kinds(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    let frame = the_frame(ctx, "suggest_kinds", &args)?;
    let table = &frame.table;
    let names = table.names();
    let columns: Vec<&Column> = (0..table.n_cols())
        .filter_map(|i| table.column_at(i))
        .collect();
    let values: Vec<Values<'_>> = columns.iter().map(|c| Values::of(c)).collect();
    let declared = table.metadata().panel.clone();
    let in_declared = |name: &str| {
        declared
            .as_ref()
            .is_some_and(|(u, t)| name == u || name == t)
    };
    let free: Vec<bool> = columns
        .iter()
        .zip(names)
        .map(|(c, name)| declared.is_none() && !labelled(c) && !in_declared(name))
        .collect();
    let panel = panel_of(&columns, &values, &free);

    let mut verdicts: Vec<Result<Kind, Reason>> = Vec::with_capacity(columns.len());
    for (i, column) in columns.iter().enumerate() {
        let distinct = values[i].distinct();
        let verdict = if labelled(column) {
            Err(Reason::Labelled)
        } else if in_declared(&names[i]) {
            Err(Reason::Panel)
        } else if let Some((unit, time)) = panel.filter(|(u, t)| *u == i || *t == i) {
            Ok(if unit == i {
                Kind::Unit(time)
            } else {
                Kind::Time(unit)
            })
        } else if column.n_valid() == 0 {
            Err(Reason::NoValues)
        } else {
            match &values[i] {
                Values::Other | Values::Dates(_) => Err(Reason::OfAKind),
                _ if distinct == Some(1) => Err(Reason::OneValue),
                v if v.zero_and_one() => Ok(Kind::YesNo),
                Values::Ints(set) => {
                    let first = set.first().copied().unwrap_or(0);
                    let last = set.last().copied().unwrap_or(0);
                    let no_gap = last.checked_sub(first).and_then(|span| span.checked_add(1))
                        == Some(set.len() as i64);
                    if set.len() > MOST_LEVELS && (first == 0 || first == 1) && no_gap {
                        Ok(Kind::Code)
                    } else {
                        Err(Reason::Measurement)
                    }
                }
                Values::Floats(_) => Err(Reason::Measurement),
                Values::Texts(set) => {
                    if set
                        .iter()
                        .all(|s| zeff_dates::parse_iso_date(s.trim()).is_some())
                    {
                        Ok(Kind::Date)
                    } else if set.len() <= MOST_LEVELS {
                        Ok(Kind::Category)
                    } else {
                        Err(Reason::LongText)
                    }
                }
            }
        };
        verdicts.push(verdict);
    }

    let mut rows: Vec<Vec<String>> = Vec::new();
    for (i, verdict) in verdicts.iter().enumerate() {
        let Ok(kind) = verdict else { continue };
        let name = written_name(&names[i]);
        let n = count(values[i].distinct().unwrap_or(0) as u64);
        let (seen, kind_words, statement) = match *kind {
            Kind::Unit(time) => (
                format!("{n} values"),
                "panel unit",
                format!(".panel(unit: {name}, time: {})", written_name(&names[time])),
            ),
            Kind::Time(unit) => {
                let ends = match &values[i] {
                    Values::Ints(set) => set
                        .first()
                        .zip(set.last())
                        .map(|(a, b)| (a.to_string(), b.to_string())),
                    Values::Dates(set) => set
                        .first()
                        .zip(set.last())
                        .map(|(a, b)| (cell(Cell::Date(*a)), cell(Cell::Date(*b)))),
                    _ => None,
                };
                let (from, to) = ends.unwrap_or_default();
                (
                    format!("{n} values, {from} to {to}"),
                    "panel time",
                    format!("(with {})", names[unit]),
                )
            }
            Kind::YesNo => (
                "2 values, 0 and 1".to_string(),
                "yes / no",
                match columns[i].ty() {
                    ColumnType::Float => format!(
                        ".add({name} = to({name}, Int)).label({name}, [0 => \"no\", 1 => \"yes\"])"
                    ),
                    _ => format!(".label({name}, [0 => \"no\", 1 => \"yes\"])"),
                },
            ),
            Kind::Category => (
                format!("{n} values of text"),
                "category",
                format!(".add({name} = category({name}))"),
            ),
            Kind::Code => {
                let (first, last) = match &values[i] {
                    Values::Ints(set) => (
                        set.first().copied().unwrap_or(0),
                        set.last().copied().unwrap_or(0),
                    ),
                    _ => (0, 0),
                };
                (
                    format!("{n} values, {first} to {} with no gap", count(last as u64)),
                    "a code",
                    format!("category({name}) in a model"),
                )
            }
            Kind::Date => (
                format!("{n} values, every one a date"),
                "a date",
                format!(".add({name} = to({name}, Date))"),
            ),
        };
        rows.push(vec![
            names[i].clone(),
            columns[i].ty().name().to_string(),
            seen,
            kind_words.to_string(),
            statement,
        ]);
    }

    let mut after: Vec<String> = Vec::new();
    if columns.is_empty() {
        let shown = frame.shown_name();
        // A frame without a binding is `the frame`, which opens the line with a capital.
        let shown = match shown.strip_prefix("the ") {
            Some(rest) => format!("The {rest}"),
            None => shown,
        };
        after.push(format!("{shown} has no variables."));
    }
    let mut reasons: Vec<Reason> = verdicts.iter().filter_map(|v| v.err()).collect();
    reasons.sort();
    reasons.dedup();
    for reason in reasons {
        let of: Vec<&str> = verdicts
            .iter()
            .zip(names)
            .filter(|(v, _)| **v == Err(reason))
            .map(|(_, name)| name.as_str())
            .collect();
        after.push(format!(
            "Not suggested, {}: {}.",
            reason.words(),
            listed(&of)
        ));
    }
    // The fact behind a panel goes under the grid, which keeps the unit's row short enough
    // for the statement to stay beside its variable on the page.
    if let Some((unit, time)) = panel {
        after.push(format!(
            "{} and {} together pick out every row once, as a panel's unit and time do.",
            names[unit], names[time]
        ));
    }
    if verdicts.contains(&Ok(Kind::YesNo)) {
        after.push(
            "The words no and yes are placeholders: the data do not say what 1 means.".to_string(),
        );
    }
    if let Some(code) = verdicts.iter().position(|v| *v == Ok(Kind::Code)) {
        after.push(format!(
            "A code's mean has no meaning: a model takes it as category({}).",
            written_name(&names[code])
        ));
    }
    if !columns.is_empty() {
        after.push("Nothing is changed until a statement is run.".to_string());
    }

    const HEADERS: [&str; 5] = ["variable", "type", "seen", "kind", "statement"];
    let behind = zeff_columns::Table::new(
        HEADERS
            .iter()
            .enumerate()
            .map(|(c, header)| {
                (
                    header.to_string(),
                    Column::strs(rows.iter().map(|row| Some(row[c].as_str()))),
                )
            })
            .collect(),
    )
    .ok()
    .map(|t| Box::new(Behind(Frame::new(t))));
    Ok(Value::Table(Table {
        behind,
        title: format!(
            "suggested kinds: {}, read from the values alone",
            frame.shown_name()
        ),
        columns: HEADERS
            .iter()
            .map(|h| (h.to_string(), Align::Left))
            .collect(),
        rows,
        more: Vec::new(),
        rules: Vec::new(),
        before: Vec::new(),
        after,
    }))
}
