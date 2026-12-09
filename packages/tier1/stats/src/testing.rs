//! What every test of `stats` shares (release 0.7.0, step 7; Language Reference, sections 4 and
//! 6; open decision #91): the shared arguments `level:` and `alternative:`, the refusal of
//! sampling weights (Z0411), the rule of two groups (Z0412), the complete rows of the tested
//! variables with the note on the rows dropped, and the pieces of a `TestResult` that every
//! test fills the same way: the hypothesis block, the decision line's α, the intervals' level.

use zeff_columns::{Column, Groups, Value as Cell, WeightError, WeightType, Weights};
use zeff_core::display::labelled_cell;
use zeff_core::runtime::{Args, CallContext, Fail, fail};
use zeff_core::value::{Alternative, Frame, Value};
use zeff_diagnostics::messages::no_variable;
use zeff_diagnostics::{Diagnostic, count};
use zeff_numeric::order::{WeightKind, weighted_mean, weighted_variance};

/// `level:` of a test: 0.95 unless given; outside (0, 1) is Z0401.
pub fn level(ctx: &CallContext<'_>, args: &Args, slot: usize, name: &str) -> Result<f64, Fail> {
    match args.get(slot) {
        None | Some(Value::Na) => Ok(0.95),
        Some(given) => {
            let l = match given {
                Value::Float(l) => *l,
                Value::Int(i) => *i as f64,
                _ => return Err(internal(ctx, "a level that is not a number")),
            };
            if !(l > 0.0 && l < 1.0) {
                return Err(fail(
                    Diagnostic::error(
                        "Z0401",
                        format!("`level:` of `{name}` is a confidence level between 0 and 1, but this is {l}"),
                    )
                    .in_file(ctx.script)
                    .primary(ctx.span_of(slot), "outside (0, 1)")
                    .help("write a level such as 0.95 or 0.99"),
                ));
            }
            Ok(l)
        }
    }
}

/// `alternative:` of a test: two-sided unless given.
pub fn alternative(ctx: &CallContext<'_>, args: &Args, slot: usize) -> Result<Alternative, Fail> {
    match args.get(slot) {
        None | Some(Value::Na) => Ok(Alternative::TwoSided),
        Some(Value::Word(w)) if w == "two_sided" => Ok(Alternative::TwoSided),
        Some(Value::Word(w)) if w == "less" => Ok(Alternative::Less),
        Some(Value::Word(w)) if w == "greater" => Ok(Alternative::Greater),
        Some(_) => Err(internal(
            ctx,
            "an alternative that is not one of the three words",
        )),
    }
}

/// The α of the decision line: `1 − level`, written free of the rounding of the subtraction.
pub fn alpha(level: f64) -> f64 {
    ((1.0 - level) * 1e10).round() / 1e10
}

/// The weights of a test with what its note says of them (Language Reference, section 4.1,
/// "Weights"): the variable they were read from, and the rows whose weight is `NA`, which are
/// dropped and counted with the rows that have `NA` in a variable tested. It reads as the
/// weights themselves wherever a weight is asked for.
#[derive(Debug, Clone, PartialEq)]
pub struct TestWeights {
    weights: Weights,
    name: String,
    /// One mark for every row of the frame: the weight of the row is `NA`.
    missing: Vec<bool>,
}

impl TestWeights {
    /// The variable named in `weights:`.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether the weight of `row` is `NA`.
    pub fn is_missing(&self, row: usize) -> bool {
        self.missing.get(row).copied().unwrap_or(false)
    }

    /// Whether the weight of `row` is zero: present, and counting for nothing.
    pub fn is_zero(&self, row: usize) -> bool {
        !self.is_missing(row) && !self.weights.counts(row)
    }
}

impl std::ops::Deref for TestWeights {
    type Target = Weights;

    fn deref(&self) -> &Weights {
        &self.weights
    }
}

/// The weights of a test, read from `weights:` and `weight_type:`: frequency or analytic
/// weights are taken, sampling weights, the default kind, are refused (Z0411, section 6), since a
/// test's p-value rests on a distribution that a design weight does not give; `None` without
/// `weights:`.
pub fn weights(
    ctx: &CallContext<'_>,
    frame: &Frame,
    args: &Args,
    weights_slot: usize,
    weight_type_slot: usize,
    name: &str,
) -> Result<Option<TestWeights>, Fail> {
    let Some(Value::Var(var)) = args.get(weights_slot) else {
        return Ok(None);
    };
    let span = ctx.span_of(weights_slot);
    let kind = match args.get(weight_type_slot) {
        Some(Value::Word(w)) if w == "frequency" => WeightType::Frequency,
        Some(Value::Word(w)) if w == "analytic" => WeightType::Analytic,
        _ => {
            return Err(fail(
                Diagnostic::error(
                    "Z0411",
                    format!("`weights:` of `{name}` are sampling weights, which a test cannot use"),
                )
                .in_file(ctx.script)
                .primary(span, "sampling weights")
                .help(format!(
                    "a regression with robust standard errors gives design-based inference, `reg(y ~ 1, weights: {var}, se: robust)`; frequency or analytic weights are taken with `weight_type: frequency` or `weight_type: analytic`"
                )),
            ));
        }
    };
    let columns: Vec<&str> = frame.table.names().iter().map(String::as_str).collect();
    let Some(column) = frame.table.column(var) else {
        return Err(fail(no_variable(
            ctx.script,
            span,
            &frame.shown_name(),
            var,
            &columns,
        )));
    };
    let missing: Vec<bool> = (0..column.len())
        .map(|row| matches!(column.get(row), None | Some(Cell::Na)))
        .collect();
    let read = Weights::from_column(column, kind).map(|weights| {
        Some(TestWeights {
            weights,
            name: var.clone(),
            missing,
        })
    });
    read.map_err(|e| {
        // The rows named, 1-based, the first twenty at most, as the reducers name them.
        let listed = |rows: &[usize], total: usize| -> String {
            let shown: Vec<String> = rows.iter().map(|r| count(*r as u64)).collect();
            if total > rows.len() {
                format!("{}, …", shown.join(", "))
            } else {
                shown.join(", ")
            }
        };
        let rows_word = |n: usize| if n == 1 { "row" } else { "rows" };
        let diagnostic = match e {
            WeightError::NotNumeric(ty) => Diagnostic::error(
                "Z0401",
                format!(
                    "`weights:` of `{name}` must be a numeric variable, but `{var}` is a {}",
                    ty.name()
                ),
            )
            .primary(span, "not numbers")
            .help("name a Bool, Int or Float variable of the frame"),
            WeightError::Negative { rows, count: n } => Diagnostic::error(
                "Z0401",
                format!(
                    "`weights:` of `{name}` has {} negative {} in {} {}",
                    count(n as u64),
                    if n == 1 { "value" } else { "values" },
                    rows_word(n),
                    listed(&rows, n)
                ),
            )
            .primary(span, "a weight is never negative")
            .help(format!(
                "`where({var} >= 0)` keeps the rows with a usable weight; a zero weight leaves its row out"
            )),
            WeightError::Infinite { rows, count: n } => Diagnostic::error(
                "Z0401",
                format!(
                    "`weights:` of `{name}` has {} infinite {} in {} {}",
                    count(n as u64),
                    if n == 1 { "value" } else { "values" },
                    rows_word(n),
                    listed(&rows, n)
                ),
            )
            .primary(span, "a weight must be finite")
            .help(format!("`where(is_finite({var}))` keeps the rows with a usable weight")),
            WeightError::NotWhole { rows, count: n } => Diagnostic::error(
                "Z0401",
                format!(
                    "frequency weights are whole numbers, but `{var}` has {} {} in {} {}",
                    count(n as u64),
                    if n == 1 { "fraction" } else { "fractions" },
                    rows_word(n),
                    listed(&rows, n)
                ),
            )
            .primary(span, "a frequency weight counts rows")
            .help("a weight with fractions is an analytic or a sampling weight: `weight_type: analytic`"),
            WeightError::Uncountable { total } => Diagnostic::error(
                "Z0401",
                format!(
                    "`{var}` holds frequency weights that sum to {}, more observations than can be counted exactly (above 9,007,199,254,740,992)",
                    zeff_core::display::format_float(total)
                ),
            )
            .primary(span, "more observations than a count can hold")
            .help("frequency weights count the observations each row stands for; check that `weights:` names the count and not a measurement"),
        };
        fail(diagnostic.in_file(ctx.script))
    })
}

/// One group of `group:` (step 12): its label, by the variable's value labels where it has them
/// and as `var=value` otherwise (open decision #91, rule R5), and its rows, `NA` rows left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub label: String,
    pub rows: Vec<usize>,
}

/// The groups of `group:` (section 6), in the order of section 3.7 (codes ascending, texts by
/// code point, a category's levels in their order), `NA` rows left out. A variable that is not
/// Bool, Int, Float, Str or Category is Z0401.
pub fn groups(
    ctx: &CallContext<'_>,
    column: &Column,
    var: &str,
    slot: usize,
    name: &str,
) -> Result<Vec<Group>, Fail> {
    let not_grouping = |what: &str| {
        fail(
            Diagnostic::error(
                "Z0401",
                format!("`group:` of `{name}` must be a Bool, Int, Str or Category variable, but `{var}` is a {what}"),
            )
            .in_file(ctx.script)
            .primary(ctx.span_of(slot), "not a grouping variable")
            .help("a group is a value shared by its rows; `bin` makes groups from a number, by breaks or by quantiles"),
        )
    };
    if matches!(
        column.ty(),
        zeff_columns::ColumnType::Date
            | zeff_columns::ColumnType::DateTime
            | zeff_columns::ColumnType::Opaque(_)
    ) {
        return Err(not_grouping(column.ty().name()));
    }
    let grouped = Groups::by(&[column]).map_err(|e| internal(ctx, &format!("{e:?}")))?;
    let labels = column.metadata().value_labels();
    let mut out = Vec::with_capacity(grouped.len());
    for g in 0..grouped.len() {
        let rows = grouped.rows(g).to_vec();
        let (text, plain) = match column.get(rows[0]) {
            None | Some(Cell::Na) => continue,
            Some(Cell::Int(i)) => (i.to_string(), false),
            Some(Cell::Bool(b)) => (b.to_string(), false),
            Some(Cell::Float(x)) => (format!("{x}"), false),
            Some(Cell::Str(s)) | Some(Cell::Category(s)) => (s.to_string(), true),
            Some(other) => return Err(not_grouping(&format!("{other:?}"))),
        };
        let label = labels
            .as_ref()
            .and_then(|ls| ls.iter().find(|(code, _)| *code == text))
            .map(|(_, l)| l.clone())
            .unwrap_or_else(|| {
                if plain {
                    text.clone()
                } else {
                    format!("{var}={text}")
                }
            });
        out.push(Group { label, rows });
    }
    Ok(out)
}

/// The two groups of `group:` (section 6; Z0412 for one level or more than two): the groups of
/// `groups`, which must be exactly two.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TwoGroups {
    pub labels: [String; 2],
    pub rows: [Vec<usize>; 2],
}

pub fn two_groups(
    ctx: &CallContext<'_>,
    column: &Column,
    var: &str,
    slot: usize,
    name: &str,
) -> Result<TwoGroups, Fail> {
    let found = groups(ctx, column, var, slot, name)?;
    if found.len() != 2 {
        let levels = found.len();
        return Err(fail(
            Diagnostic::error(
                "Z0412",
                format!(
                    "`group:` of `{name}` has {}, but a two-group test compares two",
                    match levels {
                        0 => "no value".to_string(),
                        1 => "one level".to_string(),
                        n => format!("{} levels", count(n as u64)),
                    }
                ),
            )
            .in_file(ctx.script)
            .primary(ctx.span_of(slot), format!("`{var}`"))
            .help(if levels > 2 {
                "`anova` compares several groups and `kruskal_test` ranks them; `where` keeps two of them for this test"
            } else {
                "a two-group test needs rows of two values of the variable; `where` or `recode` may give them"
            }),
        ));
    }
    let mut it = found.into_iter();
    let (g1, g2) = (it.next().unwrap(), it.next().unwrap());
    Ok(TwoGroups {
        labels: [g1.label, g2.label],
        rows: [g1.rows, g2.rows],
    })
}

/// The variable named in `slot`, with its column, or `None` when the slot is empty; a name the
/// frame does not have is Z0101.
pub fn variable<'a>(
    ctx: &CallContext<'_>,
    frame: &'a Frame,
    args: &Args,
    slot: usize,
) -> Result<Option<(String, &'a Column)>, Fail> {
    let Some(Value::Var(name)) = args.get(slot) else {
        return Ok(None);
    };
    let columns: Vec<&str> = frame.table.names().iter().map(String::as_str).collect();
    match frame.table.column(name) {
        Some(column) => Ok(Some((name.clone(), column))),
        None => Err(fail(no_variable(
            ctx.script,
            ctx.span_of(slot),
            &frame.shown_name(),
            name,
            &columns,
        ))),
    }
}

/// The largest size a value may have where a test squares it: beyond it the square is more
/// than the arithmetic holds, and a variance, a sum of squares or a product of two deviations
/// comes out infinite or as nothing. `reg` and the factorial `anova` refuse the same sizes.
pub const OVERSIZED: f64 = 1e150;

/// Z0803: a variable with a value above 1e150 in size among `rows`, or with every value below
/// 1e-150 in size, which a test that squares its values cannot compute with. Without the refusal the standard deviation is infinite, t
/// is 0 and p is 1 whatever the data, and a group of an `anova` whose variance overflows is
/// left out of the pooled variance (found by a surviving mutant at step 40a of release 0.7.0).
pub fn not_oversized(
    ctx: &CallContext<'_>,
    name: &str,
    column: &Column,
    rows: &[usize],
    slot: usize,
) -> Result<(), Fail> {
    // An infinite value is said to be one, with its rows, as a model says it (Z0223; open
    // decision #325): it is not a value too large, and no power of ten brings it back.
    let infinite: Vec<usize> = rows
        .iter()
        .copied()
        .filter(|&row| number(column, row).is_infinite())
        .collect();
    if !infinite.is_empty() {
        return Err(holds_infinity(ctx, name, &infinite, slot));
    }
    if !rows.iter().all(|&row| {
        let value = number(column, row);
        value.is_nan() || value.abs() <= OVERSIZED
    }) {
        return Err(oversized(ctx, name, slot));
    }
    // The other end of the scale (release 0.10.0, step 48a; open decision #362): values that
    // differ and whose squares are less than the arithmetic holds.
    let largest = rows
        .iter()
        .map(|&row| number(column, row).abs())
        .filter(|size| size.is_finite())
        .fold(0.0f64, f64::max);
    if largest > 0.0 && largest < UNDERSIZED {
        return Err(undersized(ctx, name, slot));
    }
    Ok(())
}

/// Z0223 for a variable that holds `Inf` or `-Inf` in `rows` (row indices from nought), in the
/// words of a model's refusal: the rows are listed, the first ten of them.
pub fn holds_infinity(ctx: &CallContext<'_>, name: &str, rows: &[usize], slot: usize) -> Fail {
    let listed = rows
        .iter()
        .take(10)
        .map(|row| count(*row as u64 + 1))
        .collect::<Vec<_>>()
        .join(", ");
    let more = if rows.len() > 10 {
        format!(" and {} more", count((rows.len() - 10) as u64))
    } else {
        String::new()
    };
    fail(
        Diagnostic::error(
            "Z0223",
            format!(
                "`{name}` holds an infinite value in {} {listed}{more}",
                if rows.len() == 1 { "row" } else { "rows" }
            ),
        )
        .in_file(ctx.script)
        .primary(ctx.span_of(slot), "a variable with Inf")
        .help(format!(
            "an infinite value cannot be computed with; `where({name} != Inf && {name} != -Inf)` drops the rows, or recode them"
        )),
    )
}

/// The smallest size the largest value of a variable may have where a test squares it, noughts
/// apart: below it every square is less than the arithmetic holds, so that a variance comes
/// out as nought and values that differ are taken for values that are all equal. A variable
/// of noughts, or one with a value of ordinary size among smaller ones, is not too small.
pub const UNDERSIZED: f64 = 1e-150;

/// Z0803 for a variable whose every value is below 1e-150 in size, noughts apart: the mirror
/// of [`oversized`]. Until release 0.10.0 such a variable was refused as "all equal", or its
/// test printed a standard error of nought.
pub fn undersized(ctx: &CallContext<'_>, name: &str, slot: usize) -> Fail {
    fail(
        Diagnostic::error(
            "Z0803",
            format!("`{name}` has values too small to compute with (below 1e-150 in size)"),
        )
        .in_file(ctx.script)
        .primary(ctx.span_of(slot), "a variable too small to square")
        .help(format!(
            "multiply the variable by a power of ten first, `add({name}_u = {name} * 1e150)`, and read the result in those units; no p-value changes"
        )),
    )
}

/// The error of [`not_oversized`], for a function that holds its values in another form.
pub fn oversized(ctx: &CallContext<'_>, name: &str, slot: usize) -> Fail {
    fail(
        Diagnostic::error(
            "Z0803",
            format!("`{name}` has values too large to compute with (above 1e150 in size)"),
        )
        .in_file(ctx.script)
        .primary(ctx.span_of(slot), "a variable too large to square")
        .help(format!(
            "divide the variable by a power of ten first, `add({name}_m = {name} / 1e6)`, and read the result in those units; no p-value changes"
        )),
    )
}

/// A Bool, Int or Float cell as a number; anything else `NaN`.
pub fn number(column: &Column, row: usize) -> f64 {
    match column.get(row) {
        Some(Cell::Float(x)) => x,
        Some(Cell::Int(i)) => i as f64,
        Some(Cell::Bool(b)) => f64::from(u8::from(b)),
        _ => f64::NAN,
    }
}

/// A sample as a test of means sees it (steps 9 and 16): its values with their weights, one
/// weight per value, and the kind of the weights.
pub struct Sample {
    pub values: Vec<f64>,
    pub weights: Vec<f64>,
    pub kind: WeightKind,
}

impl Sample {
    /// The values of `column` in `rows`, weighted by `weights` (one for every row of the frame).
    pub fn of(column: &Column, rows: &[usize], weights: Option<&TestWeights>) -> Sample {
        let mut values = Vec::with_capacity(rows.len());
        let mut ws = Vec::with_capacity(rows.len());
        for &row in rows {
            if let Some(w) = weights
                && !w.counts(row)
            {
                continue;
            }
            values.push(number(column, row));
            ws.push(weights.map_or(1.0, |w| w.of(row)));
        }
        let kind = match weights.map(|w| w.kind()) {
            Some(WeightType::Frequency) => WeightKind::Frequency,
            Some(WeightType::Analytic) => WeightKind::Analytic,
            Some(WeightType::Sampling) => WeightKind::Sampling,
            None => WeightKind::Frequency,
        };
        Sample {
            values,
            weights: ws,
            kind,
        }
    }

    /// The differences of two columns, row by row.
    pub fn differences(
        a: &Column,
        b: &Column,
        rows: &[usize],
        weights: Option<&TestWeights>,
    ) -> Sample {
        let mut sample = Sample::of(a, rows, weights);
        let second = Sample::of(b, rows, weights);
        for (x, y) in sample.values.iter_mut().zip(&second.values) {
            *x -= y;
        }
        sample
    }

    /// N as the test counts it: the rows under analytic weights or none, the weight sum under
    /// frequency weights.
    pub fn n(&self) -> f64 {
        match self.kind {
            WeightKind::Frequency => zeff_numeric::sum(&self.weights),
            _ => self.values.len() as f64,
        }
    }

    pub fn mean(&self) -> f64 {
        weighted_mean(&self.values, &self.weights).unwrap_or(f64::NAN)
    }

    /// The mean of the values less `constant`. Where the values share their leading digits,
    /// as 1000000000000.4 and its neighbours do, the mean itself is stored at the size of
    /// the values and keeps few digits of the part that varies; the differences from a
    /// constant of the same size are exact, and their mean keeps all the values hold.
    pub fn mean_about(&self, constant: f64) -> f64 {
        let moved: Vec<f64> = self.values.iter().map(|v| v - constant).collect();
        weighted_mean(&moved, &self.weights).unwrap_or(f64::NAN)
    }

    pub fn variance(&self) -> f64 {
        weighted_variance(&self.values, &self.weights, self.kind).unwrap_or(f64::NAN)
    }
}

/// The most rows a rank test repeats under frequency weights. A test of ranks sorts the
/// observations themselves, so a row of weight `w` is written out `w` times, some 32 bytes
/// each: ten million are 320 megabytes, which every target has, the browser among them.
pub const MOST_REPEATED_ROWS: f64 = 10_000_000.0;

/// Refuse frequency weights that stand for more rows than a rank test can write out (Z0401).
/// (Until release 0.10.0, step 46h, the rows were written out whatever their number: three
/// hundred million took ten gigabytes, and more ended the run without a word.)
pub fn few_enough_to_repeat(
    ctx: &CallContext<'_>,
    weights: Option<&TestWeights>,
    slot: usize,
    name: &str,
) -> Result<(), Fail> {
    let Some(w) = weights else {
        return Ok(());
    };
    let total = w.total();
    if total <= MOST_REPEATED_ROWS {
        return Ok(());
    }
    Err(fail(
        Diagnostic::error(
            "Z0401",
            format!(
                "`{name}` ranks every observation, and the frequency weights in `{}` stand for {} of them, more than the 10,000,000 it takes",
                w.name(),
                // Within the largest exact count, or the weights would have been refused.
                count(total as u64)
            ),
        )
        .in_file(ctx.script)
        .primary(ctx.span_of(slot), "too many observations to rank")
        .help("a test of means takes counts of any size (`t_test`, `anova`); or rank a sample of the rows"),
    ))
}

/// The values of `column` in `rows`, each repeated by its frequency weight.
pub fn replicated(column: &Column, rows: &[usize], weights: Option<&TestWeights>) -> Vec<f64> {
    let mut out = Vec::with_capacity(rows.len());
    for &row in rows {
        let copies = match weights {
            Some(w) if !w.counts(row) => 0,
            Some(w) => w.of(row).round() as usize,
            None => 1,
        };
        for _ in 0..copies {
            out.push(number(column, row));
        }
    }
    out
}

/// The rows with a value in every one of `columns`, in order, and the note on the rows dropped
/// (section 4.1): `228 rows with NA in educ or exper dropped`, nothing when none was. The note
/// names the variables that had a missing value and no other.
///
/// Under `weights:` the note also says what the weights leave out, as the section's "Weights"
/// has it: a row whose weight is `NA` is counted with the rows dropped, the weight named after
/// the variables, and the rows a zero weight leaves out are given beside them, `29 rows with NA
/// in wage, female or hours dropped; 2 rows with zero weight left out`. The rows returned are
/// those complete in `columns`; a row without a weight that counts is among them and is passed
/// over where the weights are read (`Sample::of`, `replicated`, `cross_table`), so that a value
/// all of whose rows the weights leave out is still a value of the variable.
pub fn complete_rows(
    ctx: &mut CallContext<'_>,
    frame: &Frame,
    columns: &[(&str, &Column)],
    weights: Option<&TestWeights>,
) -> (Vec<usize>, usize) {
    let total = frame.table.rows();
    let kept: Vec<usize> = (0..total)
        .filter(|&row| {
            columns
                .iter()
                .all(|(_, c)| !matches!(c.get(row), None | Some(Cell::Na)))
        })
        .collect();
    let without_weight = weights.map_or(0, |w| kept.iter().filter(|&&r| w.is_missing(r)).count());
    let zero_weight = weights.map_or(0, |w| kept.iter().filter(|&&r| w.is_zero(r)).count());
    let dropped = total - kept.len() + without_weight;
    let rows = |n: usize| {
        format!(
            "{} {}",
            count(n as u64),
            if n == 1 { "row" } else { "rows" }
        )
    };
    let mut parts: Vec<String> = Vec::new();
    if dropped > 0 {
        // Only the variables that had a missing value are named (open decision #325): a
        // grouping variable with none is not where the rows went.
        let mut names: Vec<&str> = columns
            .iter()
            .filter(|(_, c)| (0..total).any(|row| matches!(c.get(row), None | Some(Cell::Na))))
            .map(|(n, _)| *n)
            .collect();
        if let Some(w) = weights
            && w.missing() > 0
            && !names.contains(&w.name())
        {
            names.push(w.name());
        }
        let listed = match names.len() {
            0 => String::new(),
            1 => names[0].to_string(),
            n => format!("{} or {}", names[..n - 1].join(", "), names[n - 1]),
        };
        parts.push(format!("{} with NA in {listed} dropped", rows(dropped)));
    }
    if zero_weight > 0 {
        parts.push(format!("{} with zero weight left out", rows(zero_weight)));
    }
    if !parts.is_empty() {
        ctx.message(Diagnostic::plain_note(parts.join("; ")));
    }
    (kept, dropped)
}

pub fn internal(ctx: &CallContext<'_>, what: &str) -> Fail {
    fail(
        Diagnostic::error(
            "Z9001",
            format!("internal error: this is a bug in Zeff, not in your script ({what})"),
        )
        .in_file(ctx.script)
        .primary(ctx.callee_span, "the call that failed"),
    )
}

/// The cross-table of two variables over their complete rows: the values of each in the order
/// of section 3.7 (`NA` excluded, since rows with `NA` are dropped and counted), the count of
/// rows in each cell (frequency weights summed where given), and the rows dropped.
pub struct CrossTable {
    /// The values of the first variable, down the side.
    pub side: Vec<String>,
    /// The values of the second variable, along the top.
    pub top: Vec<String>,
    /// `observed[i][j]`: the count at the i-th value of the first and the j-th of the second.
    pub observed: Vec<Vec<f64>>,
    pub dropped: usize,
}

/// The cross-table of `a` by `b` for the test `name`, each variable needing at least two values
/// among the rows kept (Z0401) and neither opaque (Z0401); `slots` are the argument slots of
/// the two variables, for the messages.
pub fn cross_table(
    ctx: &mut CallContext<'_>,
    frame: &Frame,
    (a, a_column): (&str, &Column),
    (b, b_column): (&str, &Column),
    slots: (usize, usize),
    weights: Option<&TestWeights>,
    name: &str,
) -> Result<CrossTable, Fail> {
    let (rows, dropped) = complete_rows(ctx, frame, &[(a, a_column), (b, b_column)], weights);
    let kept = frame.table.take_rows(&rows);
    let a_kept = kept
        .column(a)
        .ok_or_else(|| internal(ctx, "a column vanished"))?;
    let b_kept = kept
        .column(b)
        .ok_or_else(|| internal(ctx, "a column vanished"))?;
    let levels = |ctx: &CallContext<'_>, column: &Column, slot: usize| {
        let groups = Groups::by(&[column]).map_err(|e| match e {
            zeff_columns::GroupError::OpaqueKey(ty) => fail(
                Diagnostic::error(
                    "Z0401",
                    format!("a {} variable has no frequencies to test", ty.name()),
                )
                .in_file(ctx.script)
                .primary(ctx.span_of(slot), "an opaque variable")
                .help("test a Bool, Int, Str, Date or Category variable"),
            ),
            other => internal(ctx, &format!("{other:?}")),
        })?;
        let labels: Vec<String> = (0..groups.len())
            .map(|g| labelled_cell(column, groups.rows(g)[0]))
            .collect();
        Ok::<_, Fail>((groups, labels))
    };
    let (ga, side) = levels(ctx, a_kept, slots.0)?;
    let (gb, top) = levels(ctx, b_kept, slots.1)?;
    if side.len() < 2 || top.len() < 2 {
        let (var, k, slot) = if side.len() < 2 {
            (a, side.len(), slots.0)
        } else {
            (b, top.len(), slots.1)
        };
        return Err(fail(
            Diagnostic::error(
                "Z0401",
                format!(
                    "`{name}` needs at least two values of `{var}`, but there {}",
                    if k == 0 { "is none" } else { "is one" }
                ),
            )
            .in_file(ctx.script)
            .primary(ctx.span_of(slot), "too few values")
            .help("a cross-table needs at least two rows and two columns; check the rows kept and the `NA`s dropped"),
        ));
    }
    let mut observed = vec![vec![0.0f64; top.len()]; side.len()];
    let (ra, rb) = (ga.group_of_row(), gb.group_of_row());
    for (i, &row) in rows.iter().enumerate() {
        let w = match weights {
            Some(w) if !w.counts(row) => continue,
            Some(w) => w.of(row),
            None => 1.0,
        };
        observed[ra[i]][rb[i]] += w;
    }
    Ok(CrossTable {
        side,
        top,
        observed,
        dropped,
    })
}
