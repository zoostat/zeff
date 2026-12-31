//! The display interface (Engine and Project Specification, section 8.1, rule 5): how any value
//! prints, by the rules of Language Reference section 3.8, "Printing".
//!
//! | Value | Printed as |
//! | --- | --- |
//! | `Int`, `Float` | An Int in full; a Float to seven significant digits with trailing zeros dropped, in exponent form below 1e-4 and from 1e15; `-0.0` as `0`; `NA`, `Inf`, `-Inf` as written |
//! | `Str`, `Bool` | The value itself |
//! | List | In brackets with commas, `[1, 2, 3]`, on one line where it fits the page; otherwise over several lines as the formatter writes a long list, up to 100 items of plain values or 20 of any other kind, then the count of the rest |
//! | Record, Mapping | One line per field or `key => value` entry, up to 20, then the count of the rest |
//! | `Nothing` | Nothing |
//! | Frame | Its `describe` header, a blank line, and its first ten rows with their numbers, the columns aligned as a table's are; then the count of the rows left |
//! | Table | Its title, a blank line, and its rows under their headings: two spaces in, three between columns, numbers to the right and text to the left |
//! | `Column<T>` | Its type and length on one line, then its values across the line as R prints a vector: the position of each line's first value in brackets, numbers to the right in one width, the Floats to one number of decimals, text in quotes; up to 100 values, then the count of the rest |
//!
//! A table wider than the page (118 characters, the width of a help page) prints its columns in
//! blocks, as R does, every value shown; a frame repeats the row numbers at the start of each block.

use crate::value::{Align, Distribution, Estimate, Frame, Statistic, Table, TestResult, Value};
use zeff_columns::{ColumnType, MetadataKey, Value as Cell};
use zeff_dates::{format_iso_date, format_iso_datetime};
use zeff_diagnostics::count;

/// The most items of a list or fields of a record that print; the rest is counted.
pub const LIST_LIMIT: usize = 20;

/// The most values of a column, and items of a list of plain values, that print; the rest is
/// counted (open decision #253).
pub const ACROSS_LIMIT: usize = 100;

/// The most significant digits a Float is written with where a column sets its numbers to one
/// number of decimals: the digits a Float holds of any decimal number.
const HELD_DIGITS: usize = 15;

/// The rows of a frame that print (section 3.1).
pub const FRAME_ROWS: usize = 10;

/// The width of a page, in characters: a table wider than this prints in blocks of columns.
pub const PAGE_WIDTH: usize = 118;

/// The significant digits of a printed Float: R's default (open decision #334, item 1; six
/// until release 0.11.0, when 697308.7 printed as 697309).
pub const FLOAT_DIGITS: usize = 7;

/// A Float as section 3.8 prints it. Seven significant digits, as R prints with its default; a
/// value of ten million or more keeps every digit before the point and rounds to a whole
/// number, as R does, rather than losing digits before the point.
pub fn format_float(x: f64) -> String {
    if x.is_nan() {
        return "NA".to_string();
    }
    if x.is_infinite() {
        return if x > 0.0 {
            "Inf".to_string()
        } else {
            "-Inf".to_string()
        };
    }
    if x == 0.0 {
        return "0".to_string();
    }
    // The significant digits in scientific form give the decimal exponent exactly, rounding
    // included, so that 9999999.5 is seen as 1e7.
    let after = FLOAT_DIGITS - 1;
    let scientific = format!("{x:.after$e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    if !(-4..15).contains(&exponent) {
        let mantissa = trim_zeros(mantissa);
        let sign = if exponent < 0 { "-" } else { "+" };
        return format!("{mantissa}e{sign}{:02}", exponent.abs());
    }
    let decimals = (after as i32 - exponent).max(0) as usize;
    trim_zeros(&format!("{x:.decimals$}"))
}

/// Drop trailing zeros after a decimal point, and the point itself when nothing follows it.
fn trim_zeros(text: &str) -> String {
    if !text.contains('.') {
        return text.to_string();
    }
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    if trimmed == "-0" {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

/// An item of a list on one line. A list of variables that is itself an item is a set, and is
/// written in braces, `{ age, region }`, so that where one set ends and the next begins is
/// seen; the set of no variables is `{}` (`adjustment_sets`: "adjust for nothing"). Text is
/// written in double quotes as a script writes it, `["a, b", "c"]`, so that a comma or a
/// bracket inside an item is not read as the end of it (open decision #451).
fn item(value: &Value) -> String {
    match value {
        Value::Str(text) => quoted(text),
        Value::Vars(names) if names.is_empty() => "{}".to_string(),
        Value::Vars(names) => format!("{{ {} }}", names.join(", ")),
        other => inline(other),
    }
}

/// Text in double quotes, as a script writes it: a quote, a backslash, a line break, a tab and
/// a carriage return written with a backslash, and every other character as it is.
fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A value on one line, as it appears inside a list or a record.
fn inline(value: &Value) -> String {
    match value {
        Value::Nothing => String::new(),
        Value::Na => "NA".to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Int(i) => i.to_string(),
        Value::Float(x) => format_float(*x),
        Value::Str(s) => s.clone(),
        Value::Date(days) => format_iso_date(*days),
        Value::DateTime(micros) => format_iso_datetime(*micros),
        Value::Frame(f) => frame_header(f),
        Value::Table(t) => {
            if t.title.is_empty() {
                "table".to_string()
            } else {
                t.title.clone()
            }
        }
        Value::Column(c) => column_header(c),
        Value::Distribution(d) => distribution_text(d),
        Value::Formula(formula) => formula.to_string(),
        Value::Dag(graph) => graph.to_string(),
        Value::Terms(terms) => crate::value::terms_text(terms),
        Value::Instruments {
            endogenous,
            excluded,
            ..
        } => format!(
            "{} ~ {}",
            crate::value::terms_text(endogenous),
            crate::value::terms_text(excluded)
        ),
        Value::Fit(fit) => format!("{}: {}", fit.kind, as_a_fact(&fit.summary.title)),
        Value::TestResult(result) => format!("TestResult: {}", as_a_fact(&result.title)),
        Value::Plot(plot) => plot.summary.title.clone(),
        Value::Failed(failure) => failure.text(),
        Value::Function(function) => function.signature.clone(),
        Value::Term(name) => name.clone(),
        Value::TermExpr { text, .. } | Value::Expr { text, .. } => text.clone(),
        Value::List(items) => format!(
            "[{}]",
            items.iter().map(item).collect::<Vec<_>>().join(", ")
        ),
        // A range on one line is its two ends, as it is written. It is printed as the list of
        // its items, which is what a statement shows of it.
        Value::Range(from, to) => format!("{from}..{to}"),
        Value::Record(fields) => {
            format!(
                "{{{}}}",
                fields
                    .iter()
                    .map(|(n, v)| format!("{n}: {}", inline(v)))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        }
        Value::Mapping(entries) => format!(
            "[{}]",
            entries
                .iter()
                .map(|(k, v)| format!("{} => {}", inline(k), inline(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Value::Var(name) | Value::Word(name) => name.clone(),
        Value::Vars(names) => names.join(", "),
        Value::Type(t) => match &t.format {
            Some(f) => format!("{}(\"{f}\")", t.name),
            None => t.name.clone(),
        },
    }
}

/// A heading set after another name: its own name becomes the first of the facts, so that the
/// line keeps one colon (`RegFit: reg, wage ~ educ`, from the fit's `reg: wage ~ educ`).
fn as_a_fact(title: &str) -> String {
    title.replacen(": ", ", ", 1)
}

/// The first line of a printed column: `Column<Float>: 5 values` (section 3.8).
pub fn column_header(column: &zeff_columns::Column) -> String {
    format!(
        "Column<{}>: {} {}",
        column.ty().name(),
        count(column.len() as u64),
        if column.len() == 1 { "value" } else { "values" }
    )
}

/// The header line of a frame: `wages: 18,412 rows × 13 variables`, and after it
/// `, panel worker × year` for a panel (open decision #386: a colon after the name, commas
/// between the facts).
pub fn frame_header(frame: &Frame) -> String {
    let rows = frame.table.rows();
    let cols = frame.table.n_cols();
    let panel = match &frame.table.metadata().panel {
        Some((unit, time)) => format!(", panel {unit} × {time}"),
        None => String::new(),
    };
    format!(
        "{}: {} {} × {} {}{panel}",
        frame.name.as_deref().unwrap_or("frame"),
        count(rows as u64),
        if rows == 1 { "row" } else { "rows" },
        count(cols as u64),
        if cols == 1 { "variable" } else { "variables" }
    )
}

/// One cell of a column as it prints: the same rule as a scalar of its type, a date in ISO form,
/// a category by its label.
pub fn cell(value: Cell<'_>) -> String {
    match value {
        Cell::Na => "NA".to_string(),
        Cell::Bool(b) => b.to_string(),
        Cell::Int(i) => i.to_string(),
        Cell::Float(x) => format_float(x),
        Cell::Str(s) | Cell::Category(s) => s.to_string(),
        Cell::Date(days) => format_iso_date(days),
        Cell::DateTime(micros) => format_iso_datetime(micros),
        Cell::Opaque(summary) => summary,
    }
}

/// A cell of `column` as it prints, a labelled value by its label (section 10.2: a variable with
/// value labels, `female` with 0 male and 1 female, prints the labels).
pub fn labelled_cell(column: &zeff_columns::Column, row: usize) -> String {
    let value = column.get(row).unwrap_or(Cell::Na);
    if let Some(labels) = column.metadata().value_labels()
        && let Some(label) = value_label(&labels, &value)
    {
        return label;
    }
    cell(value)
}

/// The label of `value` among the value labels of the store (the code as text, read by the one
/// reader of the column kernel), or `None` when the value has no label.
fn value_label(labels: &[(String, String)], value: &Cell<'_>) -> Option<String> {
    let key = match value {
        Cell::Int(i) => i.to_string(),
        Cell::Float(x) => format_float(*x),
        Cell::Str(s) => (*s).to_string(),
        Cell::Bool(b) => b.to_string(),
        _ => return None,
    };
    labels
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, v)| v.clone())
}

/// How a column's cells line up: numbers to the right, everything else to the left.
pub fn alignment(ty: ColumnType) -> Align {
    match ty {
        ColumnType::Int | ColumnType::Float => Align::Right,
        _ => Align::Left,
    }
}

/// The alignment of a column as printed: a labelled number prints as text.
pub fn column_alignment(column: &zeff_columns::Column) -> Align {
    if column.metadata().get(MetadataKey::ValueLabels).is_some() {
        Align::Left
    } else {
        alignment(column.ty())
    }
}

/// A frame as a statement prints it: the header, a blank line, the first ten rows numbered, and
/// the count of the rows left.
fn frame_text(frame: &Frame, width: usize) -> String {
    let table = &frame.table;
    let shown = table.rows().min(FRAME_ROWS);
    let mut columns = vec![(String::new(), Align::Right)];
    for (i, name) in table.names().iter().enumerate() {
        let align = table.column_at(i).map_or(Align::Left, column_alignment);
        columns.push((name.clone(), align));
    }
    let rows: Vec<Vec<String>> = (0..shown)
        .map(|r| {
            let mut row = vec![(r + 1).to_string()];
            for i in 0..table.n_cols() {
                row.push(match table.column_at(i) {
                    Some(column) => labelled_cell(column, r),
                    None => "NA".to_string(),
                });
            }
            row
        })
        .collect();
    let mut out = format!("{}\n\n", frame_header(frame));
    out.push_str(&grid(&columns, &rows, &[], true, width));
    if table.rows() > shown {
        let rest = table.rows() - shown;
        out.push_str(&format!(
            "  … and {} more {}\n",
            count(rest as u64),
            if rest == 1 { "row" } else { "rows" }
        ));
    }
    out
}

/// A test's result in the shape of section 10.2's tests (question 3 (b) of release 0.4.0): the
/// title, the header lines, the table when there is one, the statistic line and the lines after
/// it.
pub fn test_result_text(result: &TestResult, width: usize) -> String {
    let mut text = format!("{}\n", result.title);
    for line in test_result_before(result) {
        text.push_str(&line);
        text.push('\n');
    }
    if let Some(table) = &result.table {
        text.push('\n');
        text.push_str(&grid(
            &table.columns,
            &table.rows,
            &table.rules,
            false,
            width,
        ));
        // A further table of the test (the sums of squares of a classical `anova`) follows the
        // first after a blank line, with its title when it has one.
        for further in &table.more {
            text.push('\n');
            if !further.title.is_empty() {
                text.push_str(&further.title);
                text.push('\n');
            }
            text.push_str(&grid(
                &further.columns,
                &further.rows,
                &further.rules,
                false,
                width,
            ));
        }
        // A blank line sets the table apart from the lines under it; a result with none (the
        // effects of `margins` with nothing to say of them) ends with its table.
        if !test_result_after(result).is_empty() {
            text.push('\n');
        }
    }
    for line in test_result_after(result) {
        text.push_str(&line);
        text.push('\n');
    }
    text
}

/// The lines a test prints between its title and its table: the hypothesis block of open
/// decision #91 when the test has one (indented two spaces, `H0:` then `H1:`, each sentence
/// followed by its symbolic form in one column), then the header lines.
pub fn test_result_before(result: &TestResult) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(h) = &result.hypotheses {
        match &h.symbols {
            Some((s0, s1)) => {
                let width = h.h0.chars().count().max(h.h1.chars().count());
                // Beside the words where both fit the page; where they do not (long names
                // of groups, as a Bool group's `female=false`), each symbolic form goes on
                // a line of its own under its words (open decision #171; release 0.9.0,
                // step 34), so that no line of the block runs to twice the page.
                let widest = 6 + width + 6 + s0.chars().count().max(s1.chars().count());
                if widest <= PAGE_WIDTH {
                    lines.push(format!("  H0: {:<width$}      {s0}", h.h0));
                    lines.push(format!("  H1: {:<width$}      {s1}", h.h1));
                } else {
                    lines.push(format!("  H0: {}", h.h0));
                    lines.push(format!("      {s0}"));
                    lines.push(format!("  H1: {}", h.h1));
                    lines.push(format!("      {s1}"));
                }
            }
            None => {
                lines.push(format!("  H0: {}", h.h0));
                lines.push(format!("  H1: {}", h.h1));
            }
        }
    }
    // A blank line separates the block from the header lines, as it does from a table.
    if result.hypotheses.is_some() && !result.header.is_empty() {
        lines.push(String::new());
    }
    lines.extend(result.header.iter().cloned());
    lines
}

/// The lines a test prints after its table: the estimate with its interval, the statistic
/// line, the effect size with its interval, the decision line, and the lines after.
pub fn test_result_after(result: &TestResult) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(estimate) = &result.estimate {
        lines.push(estimate_line(estimate, result.level));
    }
    // The Shapiro–Wilk W and the Kolmogorov–Smirnov D lie in (0, 1] and carry their meaning in
    // the third and fourth decimals, so their lines carry four where every other statistic
    // carries two.
    let decimals = if matches!(result.method.as_str(), "shapiro_test" | "ks_test") {
        4
    } else {
        2
    };
    // A test of several rows (a factorial `anova`) prints each statistic in its table; a curve
    // has an area and no test, and prints the area as its estimate; the independencies a graph
    // implies are a list and no test, whose count is in its title. The rows of a calibration
    // table are its groups, and its one statistic is printed under the table.
    if (result.terms.is_empty() || result.method == "calibration")
        && !matches!(
            result.method.as_str(),
            "curve" | "implied_independencies" | "check" | "exclusion_check" | "instruments"
        )
    {
        lines.push(statistic_line_to(
            &result.statistic,
            result.p_value,
            decimals,
        ));
    }
    if let Some(effect) = &result.effect {
        lines.push(estimate_line(effect, result.level));
    }
    if let Some(alpha) = result.alpha {
        lines.push(decision_line(alpha, result.p_value));
    }
    lines.extend(result.after.iter().cloned());
    lines
}

/// A number that is not zero to two significant digits, and the number of decimals that
/// took: written plainly down to one in a million, `0.00045`, and with an exponent below
/// that, `2.4e-9`, where there is no number of decimals to give.
pub fn two_significant(value: f64) -> (String, Option<usize>) {
    // The exponent of the value so rounded says how many decimals two digits take.
    let rounded = format!("{value:.1e}");
    let exponent: i32 = rounded
        .split_once('e')
        .and_then(|(_, e)| e.parse().ok())
        .unwrap_or(0);
    if exponent < -6 {
        return (rounded, None);
    }
    let decimals = (1 - exponent).max(0) as usize;
    (format!("{value:.decimals$}"), Some(decimals))
}

/// An estimate as a table prints it, with what stands beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EstimateCells {
    pub estimate: String,
    pub std_error: Option<String>,
    pub limits: Option<(String, String)>,
}

/// The cells of an estimate in a table of estimates (open decisions #171 and #212): to
/// `decimals` decimals where the estimate shows at them. An estimate that is not zero and
/// would print as zeros, `0.0000` for a coefficient of 0.000012, is written to two
/// significant digits with its sign, and its standard error and the limits of its interval
/// follow its decimals; below one in a million the estimate is written with an exponent,
/// and what stands beside it at the table's decimals. A standard error or a limit that is
/// not zero and would print as zeros is given its own two digits, under an estimate that
/// shows as under one that does not (open decision #319): `(0.000)` under a coefficient of
/// 0.022 read as no uncertainty at all, where the standard error was 0.00046. A number no
/// larger than the rounding of the arithmetic on the largest number of its row is that
/// rounding and nothing more, and prints as the zeros it is: the standard error of an
/// essentially perfect fit, 3.6e-17 beside a coefficient of 5, and the end of an interval
/// a solver finds at -2.2e-16 where it is 0.
pub fn estimate_cells(
    value: f64,
    std_error: Option<f64>,
    limits: Option<(f64, f64)>,
    decimals: usize,
) -> EstimateCells {
    let plain = fixed(value, decimals);
    // The largest number of the row, for what is rounding beside it.
    let scale = [Some(value), std_error]
        .into_iter()
        .flatten()
        .chain(limits.into_iter().flat_map(|(lower, upper)| [lower, upper]))
        .filter(|x| x.is_finite())
        .fold(0.0_f64, |most, x| most.max(x.abs()));
    let written = |x: f64, text: String| -> String { beside_its_row(x, text, scale) };
    let shows =
        value == 0.0 || !value.is_finite() || plain.chars().any(|c| ('1'..='9').contains(&c));
    if shows {
        let beside = |x: f64| written(x, fixed(x, decimals));
        return EstimateCells {
            estimate: plain,
            std_error: std_error.map(beside),
            limits: limits.map(|(lower, upper)| (beside(lower), beside(upper))),
        };
    }
    let (estimate, taken) = two_significant(value);
    // What stands beside it: at the estimate's decimals where the estimate is written
    // plainly, and at the table's own where it has an exponent; a number that would be
    // zeros again there is given its own two digits.
    let beside = |x: f64| written(x, fixed(x, taken.unwrap_or(decimals)));
    EstimateCells {
        estimate,
        std_error: std_error.map(beside),
        limits: limits.map(|(lower, upper)| (beside(lower), beside(upper))),
    }
}

/// A number of a table to `decimals` decimals, or to two significant digits where those would
/// print it as zeros and it is not zero (open decisions #319 and #334, item 3); a number no
/// larger than the rounding of the arithmetic on `scale`, the largest number of its row,
/// prints as the zeros it is: the mean of a centred variable, 1.2e-16 beside a maximum of 6.5.
/// `NA`, `Inf` and `-Inf` as written.
pub fn decimals_or_digits(x: f64, decimals: usize, scale: f64) -> String {
    beside_its_row(x, fixed(x, decimals), scale)
}

/// `text`, the number `x` as a table writes it, or `x` to two significant digits where `text`
/// is zeros and `x` is more than the rounding of the arithmetic on `scale`.
fn beside_its_row(x: f64, text: String, scale: f64) -> String {
    if x.abs() <= ROUNDING * scale {
        text
    } else {
        never_zeros(x, text)
    }
}

/// The part of the largest number of a row below which a number beside it is the rounding of
/// the arithmetic and nothing more: 64 times the spacing of Floats at one, about 1.4e-14.
const ROUNDING: f64 = 64.0 * f64::EPSILON;

/// A number as `text` writes it, or to two significant digits where it is not zero and `text`
/// is zeros: `0.000` for 0.00046 is written `0.00046`, and `-0.000` for -0.0002 `-0.00020`.
fn never_zeros(x: f64, text: String) -> String {
    if x != 0.0 && x.is_finite() && !text.chars().any(|c| ('1'..='9').contains(&c)) {
        two_significant(x).0
    } else {
        text
    }
}

/// The cells of a column of numbers set so that their decimal points stand one under another
/// when the column is set to the right: a cell with fewer decimals than the longest is given
/// spaces after it, and a whole number one more for the point it has not, so that its units
/// stand under the units of the others (open decision #307). A column whose numbers all have
/// as many decimals is left as it is, and so is a cell that is no number (`NA`, `Inf`, `-Inf`,
/// `(omitted)`, an empty cell) or is written with an exponent.
pub fn align_points<'a>(cells: impl IntoIterator<Item = &'a mut String>) {
    let mut cells: Vec<&mut String> = cells.into_iter().collect();
    // The characters a number has after its units: the point and its decimals.
    let tail = |cell: &str| -> Option<usize> {
        let number = cell.trim_end();
        let digits = number.strip_prefix('-').unwrap_or(number);
        if !digits.starts_with(|c: char| c.is_ascii_digit()) || number.contains('e') {
            return None;
        }
        Some(
            number
                .split_once('.')
                .map_or(0, |(_, after)| after.chars().count() + 1),
        )
    };
    let longest = cells.iter().filter_map(|c| tail(c)).max().unwrap_or(0);
    for cell in cells.iter_mut() {
        if let Some(has) = tail(cell)
            && has < longest
        {
            cell.push_str(&" ".repeat(longest - has));
        }
    }
}

/// `difference (male − female) = 0.153   95% CI [0.138, 0.168]`: an estimate to its decimals,
/// with its interval at the level when it has one; an estimate too small for its decimals
/// as [`estimate_cells`] writes it.
pub fn estimate_line(estimate: &Estimate, level: f64) -> String {
    let cells = estimate_cells(estimate.value, None, estimate.ci, estimate.decimals);
    let value = cells.estimate;
    // A one-sided interval is open at its infinite end: `[0.136, Inf)`, `(-Inf, 0.2]`.
    match estimate.ci {
        Some((lower, upper)) => format!(
            "{} = {value}   {} CI {}{}, {}{}",
            estimate.label,
            estimate
                .reached
                .map_or_else(|| level_text(level), reached_text),
            if lower.is_infinite() { "(" } else { "[" },
            cells.limits.as_ref().map_or(String::new(), |l| l.0.clone()),
            cells.limits.as_ref().map_or(String::new(), |l| l.1.clone()),
            if upper.is_infinite() { ")" } else { "]" }
        ),
        None => format!("{} = {value}", estimate.label),
    }
}

/// `decision at α = 0.05: reject H0 (p < 0.001)` or `… fail to reject H0 (p = 0.231)` (open
/// decision #91, rule R8): the p-value printed as the statistic line prints it.
pub fn decision_line(alpha: f64, p: f64) -> String {
    let verdict = if p < alpha {
        "reject H0"
    } else {
        "fail to reject H0"
    };
    format!(
        "decision at α = {}: {verdict} ({})",
        alpha_text(alpha),
        p_part(p)
    )
}

/// α as the decision line writes it: `0.05`, `0.01`, `0.1`, free of the rounding of `1 − level`.
pub fn alpha_text(alpha: f64) -> String {
    format_float((alpha * 1e10).round() / 1e10)
}

/// `95%` for a level of 0.95.
/// A span of time as `timer` notes it, from microseconds: `0.012 s` under a minute,
/// `2 min 3.4 s` under an hour, `1 h 2 min 3 s` from an hour on; nought for a clock that went
/// backwards.
pub fn elapsed_text(micros: i64) -> String {
    let micros = micros.max(0);
    let seconds = micros as f64 / 1e6;
    if micros < 60_000_000 {
        return format!("{} s", fixed(seconds, 3));
    }
    let whole_minutes = micros / 60_000_000;
    let rest = (micros % 60_000_000) as f64 / 1e6;
    if whole_minutes < 60 {
        return format!("{whole_minutes} min {} s", fixed(rest, 1));
    }
    format!(
        "{} h {} min {} s",
        whole_minutes / 60,
        whole_minutes % 60,
        fixed(rest, 0)
    )
}

pub fn level_text(level: f64) -> String {
    format!("{}%", format_float((level * 1e12).round() / 1e10))
}

/// The level an interval reaches, as its label writes it: to a tenth of a per cent, `95.1%`,
/// and `100%` only where it is the whole of it, so that 99.96% is not written as certainty.
pub fn reached_text(reached: f64) -> String {
    let tenths = (reached * 1000.0).round() / 10.0;
    let percent = if reached < 1.0 {
        tenths.min(99.9)
    } else {
        100.0
    };
    format!("{}%", format_float(percent))
}

/// `p < 0.001` or `p = 0.040`.
fn p_part(p: f64) -> String {
    let p_text = p_value_text(p);
    match p_text.strip_prefix('<') {
        Some(below) => format!("p < {below}"),
        None => format!("p = {p_text}"),
    }
}

/// The statistic line of a test: `F(1, 18,179) = 4.21   p = 0.040`, with the statistic to two
/// decimals (section 3.8), whole degrees of freedom as counts and fractional ones to one decimal,
/// and p to three decimals, `p < 0.001` below; `p = 0.486` alone for a test without a statistic.
pub fn statistic_line(statistic: &Statistic, p: f64) -> String {
    statistic_line_to(statistic, p, 2)
}

/// The statistic line with the statistic to `decimals` places.
pub fn statistic_line_to(statistic: &Statistic, p: f64, decimals: usize) -> String {
    // A test with no statistic of its own (Fisher's exact test) prints its p-value alone.
    if statistic.name.is_empty() && statistic.df.is_empty() {
        return p_part(p);
    }
    let df: Vec<String> = statistic.df.iter().map(|&d| degrees_text(d)).collect();
    // A t statistic writes its one degree of freedom as `df = …` after the value, as the
    // examples of section 10.2 print it; the others write theirs in brackets, `F(1, 18,179)`.
    if statistic.name == "t" && df.len() == 1 {
        return format!(
            "t = {}   df = {}   {}",
            fixed(statistic.value, decimals),
            df[0],
            p_part(p)
        );
    }
    let head = if df.is_empty() {
        statistic.name.clone()
    } else {
        format!("{}({})", statistic.name, df.join(", "))
    };
    format!(
        "{head} = {}   {}",
        fixed(statistic.value, decimals),
        p_part(p)
    )
}

/// Degrees of freedom as a test line writes them: a whole number as a count, `18,179`; otherwise
/// to one decimal, `18,074.2`.
pub fn degrees_text(df: f64) -> String {
    if df.fract() == 0.0 && df.abs() < 1e15 {
        fixed_grouped(df, 0)
    } else {
        fixed_grouped(df, 1)
    }
}

/// A number to `decimals` places with thousands separators in its whole part: `-12,034.2`,
/// `24,078.4`; `NA`, `Inf` and the exponent form pass through.
pub fn fixed_grouped(x: f64, decimals: usize) -> String {
    let text = fixed(x, decimals);
    let (sign, rest) = match text.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", text.as_str()),
    };
    let (whole, fraction) = match rest.split_once('.') {
        Some((w, f)) => (w, Some(f)),
        None => (rest, None),
    };
    if !whole.chars().all(|c| c.is_ascii_digit()) {
        return text.clone();
    }
    let mut grouped = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(c);
    }
    match fraction {
        Some(f) => format!("{sign}{grouped}.{f}"),
        None => format!("{sign}{grouped}"),
    }
}

/// A number to `decimals` places, half to even on an exact tie, as the tables of section 3.8
/// round; a negative zero prints without its sign.
pub fn fixed(x: f64, decimals: usize) -> String {
    if x.is_nan() {
        return "NA".to_string();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Inf" } else { "-Inf" }.to_string();
    }
    // Beyond the Float rule's 1e15 the plain form is all digits: the exponent form instead.
    let text = if x.abs() >= 1e15 {
        format!("{x:.decimals$e}")
    } else {
        format!("{x:.decimals$}")
    };
    if text.starts_with('-') && text[1..].chars().all(|c| c == '0' || c == '.') {
        text[1..].to_string()
    } else {
        text
    }
}

/// A p-value to three places, `<0.001` below (section 3.8).
pub fn p_value_text(p: f64) -> String {
    if p.is_nan() {
        return "NA".to_string();
    }
    let text = fixed(p, 3);
    if text == "0.000" {
        "<0.001".to_string()
    } else {
        text
    }
}

/// A table as it prints (sections 3.8 and 10.2): the title, the lines before the grid, a blank
/// line, the grid, and the lines after it under a blank line; a result's summary is one.
fn table_text(table: &Table, width: usize) -> String {
    // A table without a title (a `report` table, section 10.2) starts at its grid.
    let mut text = String::new();
    if !table.title.is_empty() {
        text.push_str(&table.title);
        text.push('\n');
    }
    for line in &table.before {
        text.push_str(line);
        text.push('\n');
    }
    // A table without columns (a test's summary) is its lines alone, with no grid between.
    if !table.columns.is_empty() {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(&grid(
            &table.columns,
            &table.rows,
            &table.rules,
            false,
            width,
        ));
        if !table.after.is_empty() {
            text.push('\n');
        }
    }
    for line in &table.after {
        text.push_str(line);
        text.push('\n');
    }
    for further in &table.more {
        text.push('\n');
        text.push_str(&table_text(further, width));
    }
    text
}

/// The width of a cell in characters.
fn width(text: &str) -> usize {
    text.chars().count()
}

/// The spaces before each line of a list too long for one line, as the formatter indents the
/// members of a list written over several lines.
const LIST_INDENT: &str = "    ";

/// A list as a statement prints it (open decision #334, item 2): in brackets with commas, on one
/// line where the whole list fits the page, `[1, 2, 3]`, so that it reads as one value. A list
/// too long for that is written as the formatter writes such a list in a script: the opening
/// bracket, its items four spaces in with a comma after each, and the closing bracket on a line
/// of its own; an item written over several lines, as a causal graph is, has each of its lines
/// four spaces in. Items without parts (numbers, text, names, true and false, dates, `NA`) fill
/// each line as far as the page allows, and other items take a line each. Up to 20 items
/// print, then the count of the rest.
fn list_text(items: &[Value], page: usize) -> String {
    if items.is_empty() {
        return "[]\n".to_string();
    }
    // The one line is built only as far as the page, so that a long list is not written out.
    let mut one_line = String::from("[");
    let mut fits = true;
    for (at, value) in items.iter().enumerate() {
        if at > 0 {
            one_line.push_str(", ");
        }
        let text = item(value);
        // An item written over several lines, as a causal graph is, never shares a line, nor
        // does one whose text has a comma of its own, as a fit's has, which would be read as
        // the end of the item.
        if text.contains('\n') || has_a_comma_of_its_own(&text) {
            fits = false;
            break;
        }
        one_line.push_str(&text);
        if width(&one_line) + 1 > page {
            fits = false;
            break;
        }
    }
    if fits {
        one_line.push_str("]\n");
        return one_line;
    }
    // Plain values share their lines, so a hundred of them take few; any other item takes a
    // line or more, and twenty are shown (open decision #253, with #483).
    let plain = items.iter().all(without_parts);
    let limit = if plain { ACROSS_LIMIT } else { LIST_LIMIT };
    let shown: Vec<String> = items.iter().take(limit).map(item).collect();
    let mut out = String::from("[\n");
    if plain {
        // As many to a line as fit, the comma after each counted in.
        let mut line = String::new();
        for text in &shown {
            let next = if line.is_empty() {
                format!("{LIST_INDENT}{text},")
            } else {
                format!("{line} {text},")
            };
            if !line.is_empty() && width(&next) > page {
                out.push_str(&line);
                out.push('\n');
                line = format!("{LIST_INDENT}{text},");
            } else {
                line = next;
            }
        }
        out.push_str(&line);
        out.push('\n');
    } else {
        // Each item on its own lines, every line of it four spaces in.
        for text in &shown {
            for (at, line) in text.split('\n').enumerate() {
                if at > 0 {
                    out.push('\n');
                }
                out.push_str(LIST_INDENT);
                out.push_str(line);
            }
            out.push_str(",\n");
        }
    }
    if items.len() > limit {
        let rest = items.len() - limit;
        out.push_str(&format!(
            "{LIST_INDENT}… and {} more {}\n",
            count(rest as u64),
            if rest == 1 { "item" } else { "items" }
        ));
    }
    out.push_str("]\n");
    out
}

/// Whether a text has a comma followed by a space outside brackets and quotes, which a reader
/// of a list on one line would take for the end of an item: `RegFit: reg, wage ~ educ` has
/// one, and `[1, 2]`, `{a: 1, b: 2}` and `"a, b"` have none.
fn has_a_comma_of_its_own(text: &str) -> bool {
    let mut depth = 0usize;
    let mut in_text = false;
    let mut escaped = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if in_text {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_text = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_text = true,
            '[' | '{' | '(' => depth += 1,
            ']' | '}' | ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 && chars.peek() == Some(&' ') => return true,
            _ => {}
        }
    }
    false
}

/// Whether an item of a list is a single value with no parts, which shares its line with
/// others when the list is written over several lines: the names, numbers and texts the
/// formatter fills a line with, and the other values written as one word.
fn without_parts(value: &Value) -> bool {
    matches!(
        value,
        Value::Na
            | Value::Var(_)
            | Value::Word(_)
            | Value::Bool(_)
            | Value::Int(_)
            | Value::Float(_)
            | Value::Str(_)
            | Value::Date(_)
            | Value::DateTime(_)
    )
}

/// Rows of cells under their headings: two spaces in, three between columns, each column as wide
/// as its widest cell or heading, aligned as the column says, and a rule across the block above
/// each row listed in `rules`. Columns that do not fit the page (`page_width` characters) go into
/// further blocks separated by a blank line; with `repeat_first`, the first column (a frame's
/// row numbers) starts every block.
fn grid(
    columns: &[(String, Align)],
    rows: &[Vec<String>],
    rules: &[usize],
    repeat_first: bool,
    page_width: usize,
) -> String {
    let widths: Vec<usize> = columns
        .iter()
        .enumerate()
        .map(|(i, (heading, _))| {
            rows.iter()
                .filter_map(|row| row.get(i))
                .map(|c| width(c))
                .chain(std::iter::once(width(heading)))
                .max()
                .unwrap_or(0)
        })
        .collect();
    let fixed: Vec<usize> = if repeat_first && !columns.is_empty() {
        vec![0]
    } else {
        Vec::new()
    };
    let line_width = |block: &[usize]| -> usize {
        2 + block.iter().map(|&i| widths[i]).sum::<usize>() + 3 * block.len().saturating_sub(1)
    };
    let mut blocks: Vec<Vec<usize>> = Vec::new();
    let mut block = fixed.clone();
    for i in fixed.len()..columns.len() {
        let mut candidate = block.clone();
        candidate.push(i);
        if line_width(&candidate) > page_width && block.len() > fixed.len() {
            blocks.push(block);
            block = fixed.clone();
            block.push(i);
        } else {
            block = candidate;
        }
    }
    if block.len() > fixed.len() || blocks.is_empty() {
        blocks.push(block);
    }
    let mut out = String::new();
    for (b, block) in blocks.iter().enumerate() {
        if b > 0 {
            out.push('\n');
        }
        let line = |cells: &dyn Fn(usize) -> String| -> String {
            let mut text = String::from("  ");
            for (k, &i) in block.iter().enumerate() {
                if k > 0 {
                    text.push_str("   ");
                }
                let value = cells(i);
                let pad = widths[i].saturating_sub(width(&value));
                match columns[i].1 {
                    Align::Right => {
                        text.push_str(&" ".repeat(pad));
                        text.push_str(&value);
                    }
                    Align::Left => {
                        text.push_str(&value);
                        text.push_str(&" ".repeat(pad));
                    }
                }
            }
            format!("{}\n", text.trim_end())
        };
        out.push_str(&line(&|i| columns[i].0.clone()));
        let rule = format!("  {}\n", "─".repeat(line_width(block).saturating_sub(2)));
        for (r, row) in rows.iter().enumerate() {
            if rules.contains(&r) {
                out.push_str(&rule);
            }
            out.push_str(&line(&|i| row.get(i).cloned().unwrap_or_default()));
        }
    }
    out
}

/// What a statement that is not a `let` prints for its value: the text, ending in a line break,
/// or nothing at all for `Nothing`; frames and tables wrap at the default page width.
pub fn show(value: &Value) -> String {
    show_width(value, PAGE_WIDTH)
}

/// [`show`] with the page width `width` (`--width`, Engine and Project Specification, section
/// 2.1): a frame or table wider than it prints in blocks of columns.
pub fn show_width(value: &Value, width: usize) -> String {
    match value {
        Value::Nothing => String::new(),
        Value::List(items) => list_text(items, width),
        Value::Record(fields) => lines(
            fields.iter().map(|(n, v)| format!("{n}: {}", inline(v))),
            fields.len(),
            "field",
        ),
        Value::Mapping(entries) => lines(
            entries
                .iter()
                .map(|(k, v)| format!("{} => {}", inline(k), inline(v))),
            entries.len(),
            "entry",
        ),
        Value::Frame(f) => frame_text(f, width),
        Value::Table(t) => table_text(t, width),
        Value::Fit(fit) => {
            // A fit by instrumental variables asked for its first stages prints them above.
            let mut text = String::new();
            for table in fit.instrumented.iter().flat_map(|i| &i.first) {
                text.push_str(&table_text(table, width));
                text.push('\n');
            }
            text.push_str(&table_text(&fit.summary, width));
            text
        }
        Value::TestResult(result) => test_result_text(result, width),
        Value::Plot(plot) => table_text(&plot.summary, width),
        Value::Failed(failure) => format!("{}\n", failure.text()),
        Value::Function(function) => format!("{}\n", function.signature),
        Value::Column(c) => column_text(c, width),
        other => format!("{}\n", inline(other)),
    }
}

/// A column as a statement prints it (open decision #253): its type and length on one line,
/// then its values across the line as R prints a vector, up to [`ACROSS_LIMIT`] of them, and
/// the count of the rest. The values of an opaque column, each a summary such as `<list 3>`,
/// keep a line each, up to [`LIST_LIMIT`].
fn column_text(column: &zeff_columns::Column, page: usize) -> String {
    let mut out = format!("{}\n", column_header(column));
    let total = column.len();
    let at = |row: usize| column.get(row).unwrap_or(Cell::Na);
    if matches!(column.ty(), ColumnType::Opaque(_)) {
        if total > 0 {
            out.push_str(&lines((0..total).map(|r| cell(at(r))), total, "value"));
        }
        return out;
    }
    let shown = total.min(ACROSS_LIMIT);
    let cells: Vec<String> = match column.ty() {
        ColumnType::Float => floats_of_one_block(
            &(0..shown)
                .map(|r| match at(r) {
                    Cell::Float(x) => Some(x),
                    _ => None,
                })
                .collect::<Vec<_>>(),
        ),
        _ => (0..shown)
            .map(|r| match at(r) {
                Cell::Str(text) => quoted(text),
                Cell::Category(label) => on_one_line(label),
                other => cell(other),
            })
            .collect(),
    };
    out.push_str(&across(&cells, alignment(column.ty()), page));
    if total > shown {
        let rest = total - shown;
        out.push_str(&format!(
            "… and {} more {}\n",
            count(rest as u64),
            if rest == 1 { "value" } else { "values" }
        ));
    }
    out
}

/// The label of a category as it stands among others on a line: itself, as R prints a level,
/// with a line break, a tab and a carriage return written with a backslash so that the label
/// keeps to its line.
fn on_one_line(label: &str) -> String {
    if !label.contains(['\n', '\t', '\r']) {
        return label.to_string();
    }
    label
        .replace('\n', "\\n")
        .replace('\t', "\\t")
        .replace('\r', "\\r")
}

/// The Floats of one block, each as it prints among the others (open decision #253): to one
/// number of decimals, the most that any of them needs at its seven significant digits, so that
/// the decimal points stand one under another, as R prints a vector: `18.08` and `22.2` print
/// `18.08` and `22.20`, and `18412.5` beside `3.14159` prints `18412.50000`. The digits a number
/// gains are those of the value it holds, never a rounding of its shorter text. `None` is a
/// missing value, `NA`. A number that prints with an exponent (below 1e-4 and from 1e15), `Inf`
/// and `-Inf` keep their own text and take no part in the count of decimals, and no number is
/// written with more than fifteen significant digits, the digits a Float holds: beyond them a
/// number has spaces where the others have decimals.
pub fn floats_of_one_block(values: &[Option<f64>]) -> Vec<String> {
    let own: Vec<String> = values
        .iter()
        .map(|x| x.map_or_else(|| "NA".to_string(), format_float))
        .collect();
    // The digits before the point and the decimals of a number written plainly.
    let plain = |text: &str| -> Option<(usize, usize)> {
        let digits = text.strip_prefix('-').unwrap_or(text);
        if !digits.starts_with(|c: char| c.is_ascii_digit()) || digits.contains('e') {
            return None;
        }
        let (whole, decimals) = digits.split_once('.').unwrap_or((digits, ""));
        Some((whole.len(), decimals.len()))
    };
    let most = own
        .iter()
        .filter_map(|text| plain(text))
        .map(|(_, decimals)| decimals)
        .max()
        .unwrap_or(0);
    own.iter()
        .zip(values)
        .map(|(text, value)| {
            let (Some((whole, _)), Some(x)) = (plain(text), value) else {
                return text.clone();
            };
            // A number below one has no digit that counts before its point.
            let counted = if x.abs() < 1.0 { 0 } else { whole };
            let decimals = most.min(HELD_DIGITS.saturating_sub(counted));
            let mut text = fixed(*x, decimals);
            if decimals < most {
                // Spaces where the others have decimals, and one for the point it has not.
                text.push_str(&" ".repeat(most - decimals + usize::from(decimals == 0)));
            }
            text
        })
        .collect()
}

/// Cells across the line, as R prints a vector (open decision #253): each line begins with the
/// position of its first cell in brackets, set to the right in the width the position of the
/// last cell takes, and holds as many cells as fit the page, every cell in the width of the
/// widest. Numbers are set to the right, one space apart; anything else to the left, two
/// spaces apart. A cell wider than the page has a line to itself.
fn across(cells: &[String], align: Align, page: usize) -> String {
    let Some(widest) = cells.iter().map(|c| width(c)).max() else {
        return String::new();
    };
    let marker = format!("[{}]", cells.len()).len();
    let each = match align {
        Align::Right => page.saturating_sub(marker) / (widest + 1),
        Align::Left => (page + 1).saturating_sub(marker) / (widest + 2),
    }
    .max(1);
    let mut out = String::new();
    for (line, cells) in cells.chunks(each).enumerate() {
        let mut text = format!("{:>marker$}", format!("[{}]", line * each + 1));
        for (at, cell) in cells.iter().enumerate() {
            let pad = " ".repeat(widest - width(cell));
            match align {
                Align::Right => {
                    text.push(' ');
                    text.push_str(&pad);
                    text.push_str(cell);
                }
                Align::Left => {
                    text.push_str(if at == 0 { " " } else { "  " });
                    text.push_str(cell);
                    text.push_str(&pad);
                }
            }
        }
        out.push_str(text.trim_end());
        out.push('\n');
    }
    out
}

fn lines(items: impl Iterator<Item = String>, total: usize, what: &str) -> String {
    let mut out = String::new();
    for item in items.take(LIST_LIMIT) {
        out.push_str(&item);
        out.push('\n');
    }
    if total > LIST_LIMIT {
        let rest = total - LIST_LIMIT;
        out.push_str(&format!(
            "… and {} more {}\n",
            count(rest as u64),
            if rest == 1 {
                what.to_string()
            } else {
                format!("{what}s")
            }
        ));
    }
    if total == 0 {
        out.push_str("[]\n");
    }
    out
}

/// A distribution on one line, with the parameters of the call that made it, the defaults
/// filled in (the owner's decision of 19 October 2026 on question 1 of 0.3.0, in the marks of
/// open decision #386): `t distribution: df = 24`, `normal distribution: mean = 0, sd = 1`; a
/// truncated distribution adds its bounds and a mixture its components. A parameter is written
/// with `=`, as a test's line writes `df = 24`, so that the line keeps one colon (#386,
/// point A).
pub fn distribution_text(d: &Distribution) -> String {
    match d {
        Distribution::Family { name, params } => {
            let listed: Vec<String> = params
                .iter()
                .map(|(k, v)| format!("{k} = {}", format_float(*v)))
                .collect();
            if listed.is_empty() {
                format!("{name} distribution")
            } else {
                format!("{name} distribution: {}", listed.join(", "))
            }
        }
        Distribution::Truncated {
            inner,
            lower,
            upper,
        } => format!(
            "{}, truncated to [{}, {}]",
            distribution_text(inner),
            format_float(*lower),
            format_float(*upper)
        ),
        Distribution::Mixture { parts } => {
            let listed: Vec<String> = parts
                .iter()
                .map(|(d, p)| format!("{} × ({})", format_float(*p), distribution_text(d)))
                .collect();
            format!("mixture: {}", listed.join(" + "))
        }
    }
}

/// Up to twelve levels in quotes, then the count of the rest, for a message.
pub fn list_levels(levels: &[String]) -> String {
    let shown: Vec<String> = levels.iter().take(12).map(|l| format!("\"{l}\"")).collect();
    if levels.len() > 12 {
        format!("{} … and {} more", shown.join(", "), levels.len() - 12)
    } else {
        shown.join(", ")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_estimate_too_small_for_its_decimals_is_written_in_two_digits() {
        use super::{align_points, estimate_cells};
        // One that shows prints as it did, its standard error and limits with it.
        let plain = estimate_cells(-0.0011, Some(0.0016), Some((-0.0042, 0.0019)), 4);
        assert_eq!(plain.estimate, "-0.0011");
        assert_eq!(plain.std_error.as_deref(), Some("0.0016"));
        assert_eq!(
            plain.limits,
            Some(("-0.0042".to_string(), "0.0019".to_string()))
        );
        // The row of open decision #212: 0.0000 and [0.0000, 0.0001] said nothing.
        let small = estimate_cells(
            7.340_724_834e-6,
            Some(2.730_222_319e-5),
            Some((-4.621_429_929e-5, 6.089_574_895e-5)),
            4,
        );
        assert_eq!(small.estimate, "0.0000073");
        assert_eq!(small.std_error.as_deref(), Some("0.0000273"));
        assert_eq!(
            small.limits,
            Some(("-0.0000462".to_string(), "0.0000609".to_string()))
        );
        // The sign is kept; below one in a million an exponent; a zero is a zero.
        assert_eq!(
            estimate_cells(-0.000_048_2, None, None, 4).estimate,
            "-0.000048"
        );
        let tiny = estimate_cells(1.04e-8, Some(4.0e-9), Some((2.6e-9, 1.8e-8)), 4);
        assert_eq!(tiny.estimate, "1.0e-8");
        assert_eq!(tiny.std_error.as_deref(), Some("4.0e-9"));
        assert_eq!(
            tiny.limits,
            Some(("2.6e-9".to_string(), "1.8e-8".to_string()))
        );
        assert_eq!(estimate_cells(0.0, Some(0.0), None, 4).estimate, "0.0000");
        // An estimate that is rounding beside a standard error of ordinary size: the
        // standard error and the limits are written as the table writes any other.
        // A standard error or a limit too small for the decimals has two digits of its own
        // under an estimate that shows (open decision #319), down to an exponent; one that is
        // the rounding of the row's arithmetic prints as zeros.
        let small = estimate_cells(0.0223, Some(0.000_455_7), Some((0.0214, 0.0232)), 3);
        assert_eq!(small.std_error.as_deref(), Some("0.00046"));
        assert_eq!(
            small.limits,
            Some(("0.021".to_string(), "0.023".to_string()))
        );
        let limit = estimate_cells(-0.0004, Some(0.0002), Some((-0.0007, -0.000_014)), 4);
        assert_eq!(
            limit.limits,
            Some(("-0.0007".to_string(), "-0.000014".to_string()))
        );
        let tiny = estimate_cells(2.5, Some(3.0e-9), None, 3);
        assert_eq!(tiny.std_error.as_deref(), Some("3.0e-9"));
        let perfect = estimate_cells(5.0, Some(3.6e-17), Some((5.0, 5.0)), 4);
        assert_eq!(perfect.std_error.as_deref(), Some("0.0000"));
        let solver = estimate_cells(-2.0, None, Some((-4.0, -2.2e-16)), 3);
        assert_eq!(
            solver.limits,
            Some(("-4.000".to_string(), "0.000".to_string()))
        );
        // A one-sided interval: its infinite end is no part of the row's size, so the other
        // end keeps its two digits.
        let one_sided = estimate_cells(0.0012, None, Some((0.0002, f64::INFINITY)), 3);
        assert_eq!(
            one_sided.limits,
            Some(("0.00020".to_string(), "Inf".to_string()))
        );
        // The standard error is part of the row's size: beside a standard error of 1, a
        // limit of 1e-15 is its rounding.
        let wide = estimate_cells(0.0005, Some(1.0), Some((1e-15, 0.001)), 3);
        assert_eq!(wide.limits.unwrap().0, "0.000");
        assert_eq!(
            estimate_cells(0.0005, None, Some((1e-15, 0.001)), 3)
                .limits
                .unwrap()
                .0,
            "1.0e-15"
        );
        // At the edge: 64 times the spacing of Floats at one, of the largest number.
        let edge = 64.0 * f64::EPSILON * 4.0;
        assert_eq!(
            estimate_cells(-2.0, None, Some((-4.0, edge)), 3)
                .limits
                .unwrap()
                .1,
            "0.000"
        );
        assert_ne!(
            estimate_cells(-2.0, None, Some((-4.0, edge * 1.01)), 3)
                .limits
                .unwrap()
                .1,
            "0.000"
        );
        let noise = estimate_cells(-3.1e-7, Some(0.043), Some((-0.0842, 0.0842)), 4);
        assert_eq!(noise.estimate, "-3.1e-7");
        assert_eq!(noise.std_error.as_deref(), Some("0.0430"));
        assert_eq!(
            noise.limits,
            Some(("-0.0842".to_string(), "0.0842".to_string()))
        );
        assert_eq!(
            estimate_cells(5.6e-17, Some(0.0), None, 4)
                .std_error
                .as_deref(),
            Some("0.0000")
        );
        // A standard error far below its estimate has two digits of its own; an interval
        // open at one end keeps its end.
        let sharp = estimate_cells(0.000_032, Some(0.000_000_31), None, 4);
        assert_eq!(sharp.estimate, "0.000032");
        assert_eq!(sharp.std_error.as_deref(), Some("3.1e-7"));
        let sharper = estimate_cells(0.000_032, Some(0.000_003_1), None, 4);
        // At the estimate's six decimals this standard error shows, so it follows them.
        assert_eq!(sharper.std_error.as_deref(), Some("0.000003"));
        let open = estimate_cells(0.000_032, None, Some((f64::NEG_INFINITY, 0.000_049)), 4);
        assert_eq!(
            open.limits,
            Some(("-Inf".to_string(), "0.000049".to_string()))
        );
        // One that rounds to a digit shows, and is left as the table's decimals give it.
        assert_eq!(estimate_cells(0.000_052, None, None, 4).estimate, "0.0001");
        // The points of a column one under another: shorter numbers are given room after
        // them; what is no number, and a column all of one length, is left as it is.
        let mut column = vec![
            "1.8572".to_string(),
            "-0.0011".to_string(),
            "0.0000073".to_string(),
            "(omitted)".to_string(),
            "NA".to_string(),
            String::new(),
        ];
        align_points(column.iter_mut());
        assert_eq!(
            column,
            [
                "1.8572   ",
                "-0.0011   ",
                "0.0000073",
                "(omitted)",
                "NA",
                ""
            ]
        );
        let mut even = vec!["1.8572".to_string(), "-0.0011".to_string()];
        align_points(even.iter_mut());
        assert_eq!(even, ["1.8572", "-0.0011"]);
    }

    use super::*;

    #[test]
    fn a_span_of_time_is_written_by_its_size() {
        assert_eq!(elapsed_text(0), "0.000 s");
        assert_eq!(elapsed_text(12_345), "0.012 s");
        assert_eq!(elapsed_text(59_999_499), "59.999 s");
        assert_eq!(elapsed_text(60_000_000), "1 min 0.0 s");
        assert_eq!(elapsed_text(123_400_000), "2 min 3.4 s");
        assert_eq!(elapsed_text(3_599_900_000), "59 min 59.9 s");
        assert_eq!(elapsed_text(3_723_000_000), "1 h 2 min 3 s");
        // A clock put back while the expression ran: no time, not a negative one.
        assert_eq!(elapsed_text(-5_000_000), "0.000 s");
    }

    #[test]
    fn a_list_of_variables_inside_a_list_is_a_set_in_braces() {
        let vars = |names: &[&str]| Value::Vars(names.iter().map(|n| n.to_string()).collect());
        let sets = Value::List(vec![vars(&[]), vars(&["age"]), vars(&["age", "region"])]);
        // On one line, the set of no variables as `{}`.
        assert_eq!(show(&sets), "[{}, { age }, { age, region }]\n");
        // Inside another value, on one line.
        assert_eq!(
            show(&Value::List(vec![sets.clone()])),
            "[[{}, { age }, { age, region }]]\n"
        );
        // A list of variables on its own prints as it did, and an empty list of anything
        // is `[]`.
        assert_eq!(show(&vars(&["age", "region"])), "age, region\n");
        assert_eq!(show(&Value::List(Vec::new())), "[]\n");
        // Names and words have no parts, so a list of them too long for one line fills each
        // line as numbers do.
        let names: Vec<Value> = (1..=12)
            .map(|i| Value::Var(format!("variable_{i:02}")))
            .collect();
        assert_eq!(
            show_width(&Value::List(names), 60),
            "[\n    variable_01, variable_02, variable_03, variable_04,\n    variable_05, variable_06, variable_07, variable_08,\n    variable_09, variable_10, variable_11, variable_12,\n]\n"
        );
        let words: Vec<Value> = ["alpha", "beta", "gamma"]
            .iter()
            .map(|w| Value::Word(w.to_string()))
            .collect();
        assert_eq!(
            show_width(&Value::List(words), 17),
            "[\n    alpha, beta,\n    gamma,\n]\n"
        );
    }

    #[test]
    fn floats_print_as_section_3_8_says() {
        // Each as R 4.6.0 prints it at its default of seven significant digits.
        assert_eq!(format_float(697_308.7), "697308.7");
        assert_eq!(format_float(0.975_002_104_851_779_6), "0.9750021");
        assert_eq!(format_float(4.906_713_927_148_187e-198), "4.906714e-198");
        assert_eq!(format_float(0.975002), "0.975002");
        assert_eq!(format_float(24.533_333_333), "24.53333");
        assert_eq!(format_float(1.0 / 3.0), "0.3333333");
        assert_eq!(format_float(100_000.0 / 3.0), "33333.33");
        assert_eq!(format_float(0.1 + 0.2), "0.3");
        assert_eq!(format_float(0.000_123_456_789_1), "0.0001234568");
        assert_eq!(
            format_float(123_456.75),
            "123456.8",
            "a tie goes to the even digit"
        );
        assert_eq!(format_float(12.345_678_91), "12.34568");
        assert_eq!(format_float(23.4), "23.4");
        assert_eq!(format_float(19.0), "19");
        assert_eq!(format_float(-0.0), "0");
        assert_eq!(format_float(0.0), "0");
        assert_eq!(format_float(100_000.0), "100000");
        assert_eq!(format_float(0.0001), "0.0001", "1e-4 is still fixed");
        assert_eq!(
            format_float(0.00009),
            "9e-05",
            "below 1e-4 is exponent form, as R writes it"
        );
        assert_eq!(format_float(1e15), "1e+15", "from 1e15 is exponent form");
        assert_eq!(
            format_float(999_999_999_999_999.0),
            "1e+15",
            "rounds up to 1e15 at seven digits, as R prints it"
        );
        assert_eq!(
            format_float(1_234_567.891),
            "1234568",
            "seven digits before the point and none after"
        );
        assert_eq!(
            format_float(12_345_678.91),
            "12345679",
            "ten million or more keeps its digits before the point"
        );
        assert_eq!(format_float(-1.23456789), "-1.234568");
        assert_eq!(format_float(2.0 / 3.0), "0.6666667");
        assert_eq!(format_float(1e-5), "1e-05");
        assert_eq!(format_float(1.5e-7), "1.5e-07");
        assert_eq!(format_float(f64::INFINITY), "Inf");
        assert_eq!(format_float(f64::NEG_INFINITY), "-Inf");
        assert_eq!(format_float(f64::NAN), "NA");
        assert_eq!(format_float(999_999.5), "999999.5");
        assert_eq!(
            format_float(9_999_999.5),
            "10000000",
            "rounds up into eight digits"
        );
    }

    #[test]
    fn scalars_and_collections() {
        assert_eq!(show(&Value::Int(42)), "42\n");
        assert_eq!(show(&Value::Int(-7)), "-7\n");
        assert_eq!(show(&Value::Str("hello".into())), "hello\n");
        assert_eq!(show(&Value::Bool(true)), "true\n");
        assert_eq!(show(&Value::Na), "NA\n");
        assert_eq!(show(&Value::Nothing), "");
        assert_eq!(
            show(&Value::List(vec![
                Value::Int(1),
                Value::Float(2.5),
                Value::Na
            ])),
            "[1, 2.5, NA]\n"
        );
        assert_eq!(show(&Value::List(vec![])), "[]\n");
        assert_eq!(
            show(&Value::Record(vec![
                ("se".into(), Value::Word("robust".into())),
                ("n".into(), Value::Int(3))
            ])),
            "se: robust\nn: 3\n"
        );
        // A list that fits the page prints whole on one line, past twenty items too.
        let long = Value::List((1..=25).map(Value::Int).collect());
        let text = show(&long);
        assert_eq!(text.lines().count(), 1);
        assert!(text.starts_with("[1, 2, 3, ") && text.ends_with(", 24, 25]\n"));
        let nested = Value::List(vec![
            Value::List(vec![Value::Int(1), Value::Int(2)]),
            Value::Record(vec![("a".into(), Value::Int(1))]),
        ]);
        assert_eq!(show(&nested), "[[1, 2], {a: 1}]\n");
        assert_eq!(
            show(&Value::Type(crate::value::TypeValue {
                name: "Date".into(),
                format: Some("%d/%m/%Y".into())
            })),
            "Date(\"%d/%m/%Y\")\n"
        );
    }

    #[test]
    fn a_list_too_long_for_the_page_is_written_as_the_formatter_writes_it() {
        // The page decides: the same list on one line, or over several.
        let list = Value::List((1..=12).map(|i| Value::Int(i * 1000)).collect());
        let one_line =
            "[1000, 2000, 3000, 4000, 5000, 6000, 7000, 8000, 9000, 10000, 11000, 12000]\n";
        assert_eq!(show_width(&list, one_line.len() - 1), one_line);
        assert_eq!(
            show_width(&list, one_line.len() - 2),
            "[\n    1000, 2000, 3000, 4000, 5000, 6000, 7000, 8000, 9000, 10000, 11000,\n    12000,\n]\n"
        );
        // Items without parts fill each line as far as the page allows, a comma after each.
        assert_eq!(
            show_width(&list, 40),
            "[\n    1000, 2000, 3000, 4000, 5000, 6000,\n    7000, 8000, 9000, 10000, 11000,\n    12000,\n]\n"
        );
        for line in show_width(&list, 40).lines() {
            assert!(line.chars().count() <= 40, "{line}");
        }
        // A hundred plain items print, then the count of the rest, inside the brackets (open
        // decisions #253 and #483).
        let many = Value::List((1..=1_000_000).map(Value::Int).collect());
        let text = show(&many);
        assert!(text.starts_with("[\n    1, 2, 3, "), "{text}");
        assert!(
            text.ends_with(" 99, 100,\n    … and 999,900 more items\n]\n"),
            "{text}"
        );
        let one_more = Value::List((1..=101).map(Value::Int).collect());
        assert!(show_width(&one_more, 20).ends_with("    … and 1 more item\n]\n"));
        let all = Value::List((1..=100).map(Value::Int).collect());
        assert!(show_width(&all, 20).ends_with(" 100,\n]\n"));
        // An item that takes a line of its own is no plain value: twenty of them, then the
        // count.
        let pairs = Value::List(
            (1..=25)
                .map(|k| Value::List(vec![Value::Int(k), Value::Int(k)]))
                .collect(),
        );
        let text = show_width(&pairs, 30);
        assert!(
            text.ends_with("    [20, 20],\n    … and 5 more items\n]\n"),
            "{text}"
        );
        // Text, true and false, dates and NA share a line too.
        let mixed = Value::List(vec![
            Value::Str("North".into()),
            Value::Bool(false),
            Value::Na,
            Value::Date(0),
            Value::Float(0.5),
        ]);
        assert_eq!(show(&mixed), "[\"North\", false, NA, 1970-01-01, 0.5]\n");
        assert_eq!(
            show_width(&mixed, 30),
            "[\n    \"North\", false, NA,\n    1970-01-01, 0.5,\n]\n"
        );
        // An item with parts takes a line of its own.
        let parts = Value::List(vec![
            Value::List(vec![Value::Int(1), Value::Int(2)]),
            Value::Record(vec![("a".into(), Value::Int(1))]),
            Value::Int(3),
        ]);
        assert_eq!(
            show_width(&parts, 12),
            "[\n    [1, 2],\n    {a: 1},\n    3,\n]\n"
        );
        // An item whose text has a comma of its own takes a line, so that it reads as one.
        let fits = Value::List(vec![
            Value::Word("RegFit: reg, wage ~ educ".into()),
            Value::List(vec![Value::Int(1), Value::Int(2)]),
        ]);
        assert_eq!(
            show(&fits),
            "[\n    RegFit: reg, wage ~ educ,\n    [1, 2],\n]\n"
        );
        assert!(has_a_comma_of_its_own(
            "normal distribution: mean = 0, sd = 1"
        ));
        for none in [
            "[1, 2]",
            "{a: 1, b: 2}",
            "\"a, b\"",
            "\"say \\\", hi\"",
            "1,200 rows",
            "f(a, b)",
        ] {
            assert!(!has_a_comma_of_its_own(none), "{none}");
        }
        // An item wider than the page still prints, alone on its line.
        let wide = Value::List(vec![Value::Str("a".repeat(30)), Value::Int(1)]);
        assert_eq!(
            show_width(&wide, 20),
            format!("[\n    \"{}\",\n    1,\n]\n", "a".repeat(30))
        );
    }

    #[test]
    fn text_in_a_list_is_in_quotes_so_that_each_item_is_seen() {
        let texts = Value::List(vec![
            Value::Str("a, b".into()),
            Value::Str("c".into()),
            Value::Str(String::new()),
            Value::Str("say \"hi\"\\ \n\tend\r".into()),
            Value::Str("é 東京".into()),
        ]);
        assert_eq!(
            show(&texts),
            "[\"a, b\", \"c\", \"\", \"say \\\"hi\\\"\\\\ \\n\\tend\\r\", \"é 東京\"]\n"
        );
        // Inside a list inside a list too, and the text NA is not the missing value.
        let nested = Value::List(vec![
            Value::List(vec![Value::Str("NA".into()), Value::Na]),
            Value::Record(vec![("name".into(), Value::Str("Ann".into()))]),
        ]);
        assert_eq!(show(&nested), "[[\"NA\", NA], {name: Ann}]\n");
        // Text on its own, a record's field and a column's value are written as they are.
        assert_eq!(show(&Value::Str("a, b".into())), "a, b\n");
        assert_eq!(
            show(&Value::Record(vec![(
                "name".into(),
                Value::Str("Ann".into())
            )])),
            "name: Ann\n"
        );
    }

    #[test]
    fn a_frame_prints_its_header_and_its_rows() {
        let table = Table::new(vec![
            ("a".into(), zeff_columns::Column::ints([Some(1), Some(2)])),
            ("b".into(), zeff_columns::Column::ints([None, None])),
        ])
        .unwrap();
        let mut frame = Frame::new(table);
        assert_eq!(
            show(&Value::Frame(frame.clone())),
            "frame: 2 rows × 2 variables\n\n      a    b\n  1   1   NA\n  2   2   NA\n"
        );
        frame.name = Some("wages".into());
        assert_eq!(frame_header(&frame), "wages: 2 rows × 2 variables");
        let one = Frame::new(
            Table::new(vec![("a".into(), zeff_columns::Column::ints([Some(1)]))]).unwrap(),
        );
        assert_eq!(frame_header(&one), "frame: 1 row × 1 variable");
    }

    #[test]
    fn ten_rows_print_then_the_count_and_text_is_left_numbers_right() {
        let table = Table::new(vec![
            (
                "n".into(),
                zeff_columns::Column::ints((1..=12).map(|i| Some(i * 100))),
            ),
            (
                "label".into(),
                zeff_columns::Column::strs((1..=12).map(|i| Some(format!("row {i}")))),
            ),
            (
                "x".into(),
                zeff_columns::Column::floats((1..=12).map(|i| Some(f64::from(i) / 4.0))).0,
            ),
            (
                "when".into(),
                zeff_columns::Column::dates((1..=12).map(|i| Some(20_000 + i))),
            ),
        ])
        .unwrap();
        let text = show(&Value::Frame(Frame::new(table)));
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "frame: 12 rows × 4 variables");
        assert_eq!(lines[1], "");
        assert_eq!(lines[2], "          n   label       x   when");
        assert_eq!(lines[3], "   1    100   row 1    0.25   2024-10-05");
        assert_eq!(lines[12], "  10   1000   row 10    2.5   2024-10-14");
        assert_eq!(lines[13], "  … and 2 more rows");
        assert_eq!(lines.len(), 14);
    }

    #[test]
    fn a_wide_frame_prints_in_blocks_with_the_row_numbers_repeated() {
        let columns: Vec<(String, zeff_columns::Column)> = (1..=30)
            .map(|c| {
                (
                    format!("variable_{c:02}"),
                    zeff_columns::Column::ints([Some(c), Some(c * 2)]),
                )
            })
            .collect();
        let text = show(&Value::Frame(Frame::new(Table::new(columns).unwrap())));
        let blocks: Vec<&str> = text.split("\n\n").collect();
        assert_eq!(blocks[0], "frame: 2 rows × 30 variables");
        assert!(blocks.len() > 2, "more than one block:\n{text}");
        for block in &blocks[1..] {
            for line in block.lines() {
                assert!(width(line) <= PAGE_WIDTH, "{line}");
            }
            let rows: Vec<&str> = block.lines().collect();
            assert_eq!(
                rows.len(),
                3,
                "heading and two rows in every block:\n{block}"
            );
            assert!(
                rows[1].starts_with("  1   ") && rows[2].starts_with("  2   "),
                "{block}"
            );
        }
        let headings: Vec<&str> = text.lines().filter(|l| l.contains("variable_")).collect();
        let named: usize = headings
            .iter()
            .map(|l| l.matches("variable_").count())
            .sum();
        assert_eq!(named, 30, "every column is shown once");
    }

    #[test]
    fn a_table_prints_its_title_and_aligned_columns() {
        let table = crate::value::Table {
            behind: None,
            title: "wages: 3 rows × 3 variables".into(),
            columns: vec![
                ("variable".into(), Align::Left),
                ("non-missing".into(), Align::Right),
                ("example".into(), Align::Left),
            ],
            rows: vec![
                vec!["id".into(), "3".into(), "1".into()],
                vec!["hours".into(), "2".into(), "40".into()],
            ],
            more: Vec::new(),
            rules: Vec::new(),
            before: Vec::new(),
            after: Vec::new(),
        };
        assert_eq!(
            show(&Value::Table(table.clone())),
            "wages: 3 rows × 3 variables\n\n  variable   non-missing   example\n  id                   3   1\n  hours                2   40\n"
        );
        assert_eq!(inline(&Value::Table(table)), "wages: 3 rows × 3 variables");
    }

    #[test]
    fn opaque_columns_print_their_summaries_in_a_frame() {
        let table = Table::new(vec![
            ("id".into(), zeff_columns::Column::ints([Some(1), Some(2)])),
            (
                "scan".into(),
                zeff_columns::Column::file_refs([
                    Some(("scans/0142.jpg", Some([0u8; 32]))),
                    None::<(&str, Option<[u8; 32]>)>,
                ]),
            ),
            (
                "blob".into(),
                zeff_columns::Column::bytes([Some(vec![0u8; 2100]), Some(vec![1u8; 3])]),
            ),
            (
                "shape".into(),
                zeff_columns::Column::geometries([
                    Some(vec![1u8, 3, 0, 0, 0]),
                    Some(vec![1u8, 1, 0, 0, 0]),
                ]),
            ),
            (
                "q".into(),
                zeff_columns::Column::periods(
                    zeff_columns::Frequency::Quarter,
                    [Some(199), Some(200)],
                ),
            ),
        ])
        .unwrap();
        let text = show(&Value::Frame(Frame::new(table)));
        assert_eq!(
            text,
            "frame: 2 rows × 5 variables\n\n      id   scan                    blob             shape       q\n  1    1   <file scans/0142.jpg>   <bytes 2.1 kB>   <polygon>   2019Q4\n  2    2   NA                      <bytes 3 B>      <point>     2020Q1\n"
        );
    }

    use zeff_columns::Table;
}
