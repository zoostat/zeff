//! The model matrix (Language Reference, section 7.2; Engine and Project Specification, section
//! 8.3, point 2 `design` and point 10): a formula and a frame become the named columns of the
//! design, produced in row blocks so that no n × k matrix is held, with the rows used, the rows
//! dropped for `NA` and the notes of what was changed on the way.
//!
//! The rules, in the order section 7.2 applies them: expansion of `a * b` and `interact`; a term
//! written twice kept once; the intercept, and the first category fully coded without it; a
//! category's indicator columns by its contrast, the base the first level or `base()`'s, and full
//! coding for a category in an interaction whose margin is absent, as R codes it; arithmetic
//! computed by the column kernels; rows with `NA` dropped and counted, `Inf` refused; and the term
//! names, `industry=Retail`, `educ:female`, `exper^2`, `(intercept)`, with the names of question 5
//! of release 0.4.0 under the `sum`, `helmert` and `poly` contrasts.

use crate::dependence::Origin;
use std::collections::BTreeSet;
use std::rc::Rc;
use zeff_columns::{Column, ColumnType, Contrast, Table};
use zeff_core::display::list_levels;
use zeff_core::lift;
use zeff_core::operators::{self, Op, Operand};
use zeff_core::runtime::{Args, CallContext, Fail, Function, fail};
use zeff_core::value::{
    ColumnExpr, ColumnPart, Formula, Frame, ModelFactor, ModelTerm, Term, TermKind, TypeValue,
    Value,
};
use zeff_diagnostics::messages::{no_variable, numbers_as_text_help};
use zeff_diagnostics::{Diagnostic, count};
use zeff_kernels::Matrix;
use zeff_numeric::order::WeightKind;

/// The rows of one block of the design, at most: the kernels' shape (open decision #48).
pub const BLOCK_ROWS: usize = zeff_kernels::qr::BLOCK_ROWS;

/// A column of the frame, or an expression over its columns, evaluated once: numbers with their
/// missing rows, or the codes of a category with its levels and contrast.
pub(crate) enum Source {
    Numeric {
        values: Vec<f64>,
        na: Vec<bool>,
    },
    Coded {
        codes: Vec<Option<i32>>,
        levels: Vec<String>,
        contrast: Contrast,
        /// The name the indicator columns carry: the variable's.
        var: String,
    },
}

impl Source {
    fn is_na(&self, row: usize) -> bool {
        match self {
            Source::Numeric { na, .. } => na[row],
            Source::Coded { codes, .. } => codes[row].is_none(),
        }
    }
}

/// A part of a design column: a number, or the weight of the row's level.
pub(crate) enum Part {
    Numeric(usize),
    Weighted { source: usize, weights: Vec<f64> },
}

/// One column of the design: its name and the parts whose product it is; no part is the
/// intercept.
pub(crate) struct DesignColumn {
    name: String,
    parts: Vec<Part>,
}

impl DesignColumn {
    pub(crate) fn parts(&self) -> &[Part] {
        &self.parts
    }
}

/// A term after expansion: the sources of its parts, in order.
#[derive(Debug, Clone)]
pub(crate) struct ExpandedTerm {
    sources: Vec<usize>,
}

/// A term of the model as the design holds it (Language Reference, section 7.2): what a table
/// with one row per term, the factorial analysis of variance, reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesignTerm {
    /// The term as a table names it: its parts joined by `:`, a category by its variable
    /// (`dose`, `dose:sex`, `log(income)`).
    pub label: String,
    /// What the term is made of, one entry per part and in no order: two terms are the same
    /// when their parts are, and a term contains another when its parts include the other's.
    pub parts: BTreeSet<String>,
    /// The term's columns among the design's, the intercept counted.
    pub columns: std::ops::Range<usize>,
    /// How many of the parts are categories.
    pub categories: usize,
}

/// The largest ratio of a positive weight to the smallest the design accepts: beyond it the rows
/// with the small weights underflow the arithmetic into noise.
const WEIGHT_SPREAD: f64 = 1e150;
/// The largest observation count held exactly by the arithmetic (2^53): frequency weights whose
/// total exceeds it are refused, since N, the degrees of freedom and every quantity divided by
/// them would be approximate, and the printed count would saturate.
const LARGEST_COUNT: f64 = 9_007_199_254_740_992.0;

/// The model matrix of a formula on a frame.
pub struct Design {
    /// The columns' names, in order (section 7.2, "Term names"; question 5).
    pub names: Vec<String>,
    /// The rows of the frame the design uses, in order: those without `NA` in any model
    /// variable.
    pub rows: Vec<usize>,
    /// How many rows were dropped for `NA`.
    pub dropped: usize,
    /// The rows dropped for `NA` by variable, in the order the variables are used; a row with
    /// `NA` in two variables counts in both.
    pub dropped_in: Vec<(String, usize)>,
    /// What was changed on the way (section 7.2: "Any rule that changes what the user wrote is
    /// reported in a note").
    pub notes: Vec<String>,
    /// Whether `(intercept)` is the first column.
    pub intercept: bool,
    /// The weight of each row used, positive, when the model is weighted (section 6): the blocks
    /// carry each row scaled by the square root of its weight; analytic weights are scaled to
    /// sum to the rows used.
    pub weights: Option<Vec<f64>>,
    /// The kind of the weights, when weighted.
    pub weight_kind: Option<WeightKind>,
    /// Rows left out for a zero weight (section 4.1, "Weights").
    pub zero_weights: usize,
    /// When built on new data with a fit's levels (`predict`): by category variable, the rows
    /// whose label the fit never saw, which count as `NA`.
    pub unseen: Vec<(String, usize)>,
    pub(crate) columns: Vec<DesignColumn>,
    pub(crate) sources: Vec<Source>,
    /// The written form each source stands for, by source index.
    pub(crate) keys: Vec<String>,
    /// What each source was made from, by source index: a variable of the frame or an
    /// expression over its variables, kept so that a derivative can be taken through the
    /// columns (release 0.9.0, step 10; `dependence`). Empty for a transformed design.
    pub(crate) origins: Vec<Origin>,
    /// The frame the design was built on, which the derivative of an expression reads the
    /// values of its variables from; `None` for a transformed design.
    pub(crate) table: Option<Rc<Table>>,
    /// The terms after expansion, in the order of the columns, and how many columns each has;
    /// empty for a transformed design.
    pub(crate) terms: Vec<ExpandedTerm>,
    pub(crate) term_columns: Vec<usize>,
    pub(crate) outcome: Option<usize>,
    /// The outcome's term as written, for messages that name it.
    pub(crate) outcome_text: Option<String>,
    pub(crate) block_rows: usize,
    /// The columns and the outcome held as values per row used, in the order of `rows`, when
    /// the design has been transformed (the fixed effects projected out, `absorb`); the blocks
    /// read them in place of the sources.
    pub(crate) dense: Option<Dense>,
    /// The outcome before the transformation, per row used and unweighted, for the overall R²
    /// and the fitted values that include the effects.
    pub original_outcome: Option<Vec<f64>>,
    /// Whether an observation's leverage in the model is the leverage of this design's own
    /// columns though they are held as values: so for the fitted regressors of an
    /// instrumental-variables fit (`with_columns`), not for a design with effects projected out.
    pub(crate) own_leverage: bool,
    /// With exactly one fixed effect projected out: for each row used, its weight over the
    /// summed weights of its level (one over the level's size without weights). An
    /// observation's leverage in the full design, the effect's indicators among its columns,
    /// is its leverage in these columns plus this share, exactly (release 0.8.0, step 17).
    pub(crate) level_share: Option<Rc<Vec<f64>>>,
}

/// The design's values held per row used: one vector per column of `names`, and the outcome.
#[derive(Debug, Clone)]
pub(crate) struct Dense {
    pub columns: Vec<Rc<Vec<f64>>>,
    pub outcome: Rc<Vec<f64>>,
}

/// One block of the design: the rows of `rows` from `start`, their design as a matrix and their
/// outcome.
pub struct Block {
    pub start: usize,
    pub x: Matrix,
    pub y: Vec<f64>,
}

/// A design as the marginal means of its model read it (release 0.7.0, step 19b): the categories
/// with their levels, the numeric parts with the value each takes when every numeric variable is
/// held at its mean, the terms, and the parts whose product each column is.
#[derive(Debug, Clone, PartialEq)]
pub struct Coding {
    pub factors: Vec<ModelFactor>,
    pub numbers: Vec<(String, f64)>,
    pub terms: Vec<ModelTerm>,
    pub columns: Vec<Vec<ColumnPart>>,
}

impl Design {
    /// The design of `formula` on `frame`, the variables of `extra` (weights, a cluster) joining
    /// the model variables whose `NA` rows are dropped.
    pub fn build(
        ctx: &mut CallContext<'_>,
        frame: &Frame,
        formula: &Formula,
        extra: &[&str],
    ) -> Result<Design, Fail> {
        Design::build_with(ctx, frame, formula, extra, &[])
    }

    /// The design of `formula` on `frame` with the levels of `plan` for its category variables,
    /// each in the plan's order: how `predict` rebuilds a fit's design on new data, so that the
    /// columns are the fit's whatever the new data hold. A label outside the plan is `NA` and
    /// counted in `unseen`; a text variable named in the plan is coded by its labels.
    pub fn build_with(
        ctx: &mut CallContext<'_>,
        frame: &Frame,
        formula: &Formula,
        extra: &[&str],
        plan: &[(String, Vec<String>)],
    ) -> Result<Design, Fail> {
        Design::build_full(ctx, frame, formula, extra, plan, &[], false)
    }

    /// The design of a model whose intercept the fixed effects absorb (section 7.2, "Fixed
    /// effects"): no `(intercept)` column, every category coded by K − 1 indicators as with an
    /// intercept, `- 1` without effect; the variables of `na_only` (the fixed effects, of any
    /// type) join the model variables whose `NA` rows are dropped and counted, without becoming
    /// columns.
    pub fn build_absorbing(
        ctx: &mut CallContext<'_>,
        frame: &Frame,
        formula: &Formula,
        extra: &[&str],
        na_only: &[&str],
    ) -> Result<Design, Fail> {
        Design::build_full(ctx, frame, formula, extra, &[], na_only, true)
    }

    /// The design with every choice: the levels of `plan` for the category variables (`predict`),
    /// the `NA`-only variables, and whether the intercept is absorbed by fixed effects (no
    /// `(intercept)` column, categories coded as with one).
    pub fn build_full(
        ctx: &mut CallContext<'_>,
        frame: &Frame,
        formula: &Formula,
        extra: &[&str],
        plan: &[(String, Vec<String>)],
        na_only: &[&str],
        absorbed_intercept: bool,
    ) -> Result<Design, Fail> {
        let mut builder = Builder {
            ctx,
            frame: &frame.table,
            shown: frame.shown_name(),
            sources: Vec::new(),
            keys: Vec::new(),
            origins: Vec::new(),
            notes: Vec::new(),
            plan,
            unseen: Vec::new(),
        };
        let outcome = match &formula.outcome {
            Some(term) => Some(builder.outcome(term)?),
            None => None,
        };
        let mut terms: Vec<ExpandedTerm> = Vec::new();
        for term in &formula.terms {
            builder.expand(term, &mut terms)?;
        }
        builder.drop_duplicates(&mut terms);
        // A variable beside the model (the weights, a cluster) joins the rows through its
        // `NA`s. One that no column of a model could be made of, text, a date or a time, is
        // read for those alone, as a fixed effect is: it serves as a cluster by the identity
        // of its values (release 0.8.0, step 20h), and as a weight it is refused where the
        // weights are read.
        let mut extra_sources: Vec<usize> = Vec::new();
        let mut masks: Vec<(String, Vec<bool>)> = na_only
            .iter()
            .map(|name| builder.na_mask(name).map(|m| (name.to_string(), m)))
            .collect::<Result<_, _>>()?;
        for name in extra {
            let by_identity = builder.frame.column(name).is_some_and(|column| {
                matches!(
                    column.ty(),
                    ColumnType::Str | ColumnType::Date | ColumnType::DateTime
                )
            });
            if by_identity {
                if !masks.iter().any(|(masked, _)| masked == name) {
                    masks.push((name.to_string(), builder.na_mask(name)?));
                }
            } else {
                extra_sources.push(builder.variable(name)?);
            }
        }
        let intercept = formula.intercept && !absorbed_intercept;
        let (columns, term_columns) = term_columns(
            &builder.sources,
            &builder.keys,
            &mut builder.notes,
            &terms,
            intercept || absorbed_intercept,
        );
        let mut names: Vec<String> = Vec::new();
        if intercept {
            names.push("(intercept)".to_string());
        }
        names.extend(columns.iter().map(|c| c.name.clone()));
        builder.refuse_infinities()?;
        let (rows, dropped, dropped_in) = builder.rows_without_na(&extra_sources, outcome, &masks);
        builder.refuse_infinite_products(&columns, &rows)?;
        Ok(Design {
            names,
            rows,
            dropped,
            dropped_in,
            notes: builder.notes,
            intercept,
            weights: None,
            weight_kind: None,
            zero_weights: 0,
            unseen: builder.unseen,
            columns,
            sources: builder.sources,
            keys: builder.keys,
            origins: builder.origins,
            table: Some(Rc::clone(&frame.table)),
            terms,
            term_columns,
            outcome,
            outcome_text: formula.outcome.as_ref().map(|t| t.text.clone()),
            block_rows: BLOCK_ROWS,
            dense: None,
            original_outcome: None,
            own_leverage: false,
            level_share: None,
        })
    }

    /// The design weighted by the variable `name` of `frame` under `kind` (section 6; section
    /// 4.1, "Weights"): the variable was given among `extra` when the design was built, so its
    /// `NA` rows are already dropped; a row with zero weight is left out and counted; a negative
    /// weight is an error listing the rows; a frequency weight must be a whole number; analytic
    /// and sampling weights are scaled to sum to the rows kept, which changes no estimate and no
    /// standard error (both are invariant to the scale of such weights) and keeps a weight of any
    /// size inside the range the arithmetic can square.
    pub fn weighted(
        mut self,
        ctx: &mut CallContext<'_>,
        frame: &Frame,
        name: &str,
        kind: WeightKind,
    ) -> Result<Design, Fail> {
        let Some(column) = frame.table.column(name) else {
            let columns: Vec<&str> = frame.table.names().iter().map(String::as_str).collect();
            return Err(fail(no_variable(
                ctx.script,
                ctx.callee_span,
                &frame.shown_name(),
                name,
                &columns,
            )));
        };
        let values: Vec<Option<f64>> = match column.ty() {
            ColumnType::Float => column.as_floats().expect("a Float column").collect(),
            ColumnType::Int => column
                .as_ints()
                .expect("an Int column")
                .map(|v| v.map(|i| i as f64))
                .collect(),
            other => {
                return Err(fail(
                    Diagnostic::error(
                        "Z0401",
                        format!("`weights:` needs a numeric variable, but `{name}` is {} variable", article(other.name())),
                    )
                    .in_file(ctx.script)
                    .primary(ctx.callee_span, "not a weight")
                    .help("a weight is a number for each row: a count, a precision or a sampling weight"),
                ));
            }
        };
        let mut negative: Vec<usize> = Vec::new();
        let mut fractional: Vec<usize> = Vec::new();
        for &row in &self.rows {
            let w = values[row].unwrap_or(0.0);
            if w < 0.0 {
                negative.push(row + 1);
            } else if kind == WeightKind::Frequency && w.fract() != 0.0 {
                fractional.push(row + 1);
            }
        }
        if !negative.is_empty() {
            return Err(fail(
                Diagnostic::error(
                    "Z0224",
                    format!(
                        "`{name}` holds a negative weight in {} {}",
                        if negative.len() == 1 { "row" } else { "rows" },
                        list_rows(&negative)
                    ),
                )
                .in_file(ctx.script)
                .primary(ctx.callee_span, "a weight below zero")
                .help(
                    "weights are zero or positive. `where(w >= 0)` drops the rows, or recode them",
                ),
            ));
        }
        if !fractional.is_empty() {
            return Err(fail(
                Diagnostic::error(
                    "Z0401",
                    format!("frequency weights are whole numbers, but `{name}` holds a fraction in {} {}", if fractional.len() == 1 { "row" } else { "rows" }, list_rows(&fractional)),
                )
                .in_file(ctx.script)
                .primary(ctx.callee_span, "a frequency weight with a fraction")
                .help("a frequency weight counts how many times a row stands. `weight_type: analytic` or `sampling` takes any positive weight"),
            ));
        }
        let before = self.rows.len();
        self.rows.retain(|&row| values[row].unwrap_or(0.0) > 0.0);
        self.zero_weights = before - self.rows.len();
        let mut weights: Vec<f64> = self
            .rows
            .iter()
            .map(|&row| values[row].unwrap_or(0.0))
            .collect();
        // Weights too far apart (the formula fuzz target's finding): below one part in 1e150 of
        // the largest, a row's share of the fit underflows into noise, so the spread is refused.
        let smallest = weights.iter().copied().fold(f64::INFINITY, f64::min);
        let largest = weights.iter().copied().fold(0.0_f64, f64::max);
        if !weights.is_empty() && largest > WEIGHT_SPREAD * smallest {
            return Err(fail(
                Diagnostic::error(
                    "Z0224",
                    format!(
                        "`{name}` holds weights too far apart: the largest, {}, is more than 1e150 times the smallest, {}",
                        zeff_core::display::format_float(largest),
                        zeff_core::display::format_float(smallest)
                    ),
                )
                .in_file(ctx.script)
                .primary(ctx.callee_span, "weights no fit can use together")
                .help("a weight that small is a share of nothing. `where` the rows with such weights out, or trim the weights"),
            ));
        }
        // A total of frequency weights beyond the largest exact count (a sibling of the formula
        // fuzz target's finding of frequency weights of 1e300): N would be approximate and its
        // printed value would saturate, so the weights are refused.
        if matches!(kind, WeightKind::Frequency) && zeff_kernels::sum(&weights) > LARGEST_COUNT {
            return Err(fail(
                Diagnostic::error(
                    "Z0224",
                    format!(
                        "`{name}` holds frequency weights that sum to {}, more observations than can be counted exactly (above 9,007,199,254,740,992)",
                        zeff_core::display::format_float(zeff_kernels::sum(&weights))
                    ),
                )
                .in_file(ctx.script)
                .primary(ctx.callee_span, "more observations than a count can hold")
                .help("frequency weights count the observations each row stands for. Check that `weights:` names the count and not a measurement"),
            ));
        }
        if matches!(kind, WeightKind::Analytic | WeightKind::Sampling) && !weights.is_empty() {
            let total = zeff_kernels::sum(&weights);
            let n = weights.len() as f64;
            for w in &mut weights {
                *w = *w * n / total;
            }
        }
        self.weights = Some(weights);
        self.weight_kind = Some(kind);
        Ok(self)
    }

    /// The square root of the weight of the row used at `index`, or 1 without weights.
    fn root_weight(&self, index: usize) -> f64 {
        self.weights.as_ref().map_or(1.0, |w| w[index].sqrt())
    }

    /// The sum of the weights of the rows used (the observation count under frequency weights),
    /// or the number of rows without weights.
    pub fn weight_total(&self) -> f64 {
        self.weights
            .as_ref()
            .map_or(self.rows.len() as f64, |w| zeff_kernels::sum(w))
    }

    /// The same design in blocks of `rows` rows (a test runs every kernel at several sizes).
    pub fn with_block_rows(mut self, rows: usize) -> Design {
        self.block_rows = rows.max(1);
        self
    }

    /// The number of columns, the intercept included.
    pub fn k(&self) -> usize {
        self.names.len()
    }

    /// The number of rows used.
    pub fn n(&self) -> usize {
        self.rows.len()
    }

    /// The levels of each category variable of the design, in the order the columns use them,
    /// by variable: what a fit keeps so that `predict` codes new data the same way.
    pub fn category_levels(&self) -> Vec<(String, Vec<String>)> {
        let mut out: Vec<(String, Vec<String>)> = Vec::new();
        for source in &self.sources {
            if let Source::Coded { levels, var, .. } = source
                && !out.iter().any(|(v, _)| v == var)
            {
                out.push((var.clone(), levels.clone()));
            }
        }
        out
    }

    /// The variables of the frame that the design reads as numbers, under their own names, while
    /// they carry value labels: `training` in `y ~ region * training`, an Int whose codes every
    /// table prints as their labels and which a model takes as the number it holds. With each,
    /// the values it takes over the rows used, in ascending order. The name is the part by
    /// which `terms` names the variable where it stands in a term; the outcome is among them
    /// when it is such a variable. None for a transformed design, whose frame is no longer at
    /// hand.
    pub fn labelled_numbers(&self) -> Vec<(String, Vec<i64>)> {
        let Some(table) = &self.table else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for (s, source) in self.sources.iter().enumerate() {
            let (Source::Numeric { values, .. }, Some(Origin::Variable(name))) =
                (source, self.origins.get(s))
            else {
                continue;
            };
            let labelled = table
                .column(name)
                .is_some_and(|column| column.metadata().value_labels().is_some());
            if labelled {
                // Value labels stand on an Int alone, so each value is a whole number.
                let taken: BTreeSet<i64> =
                    self.rows.iter().map(|&row| values[row] as i64).collect();
                found.push((name.clone(), taken.into_iter().collect()));
            }
        }
        found
    }

    /// The terms of the model in the order of their columns, the intercept apart: none for a
    /// transformed design, whose terms are no longer at hand.
    pub fn terms(&self) -> Vec<DesignTerm> {
        let mut start = usize::from(self.intercept);
        self.terms
            .iter()
            .zip(&self.term_columns)
            .map(|(term, &count)| {
                let columns = start..start + count;
                start += count;
                let mut categories = 0;
                let mut label = Vec::with_capacity(term.sources.len());
                let mut parts = BTreeSet::new();
                for &s in &term.sources {
                    match &self.sources[s] {
                        Source::Coded { var, .. } => {
                            categories += 1;
                            label.push(var.clone());
                            parts.insert(format!("category:{var}"));
                        }
                        Source::Numeric { .. } => {
                            label.push(self.keys[s].clone());
                            parts.insert(self.keys[s].clone());
                        }
                    }
                }
                DesignTerm {
                    label: label.join(":"),
                    parts,
                    columns,
                    categories,
                }
            })
            .collect()
    }

    /// The coding of the design, for the marginal means of the model fitted on it: `frame` and
    /// `formula` are the ones the design was built from. A numeric part is held at the value it
    /// takes when every numeric variable of the formula is at its mean over the rows used, by
    /// their weights when the design is weighted: `log(income)` at the logarithm of the mean
    /// income, as R's `emmeans` holds it and as Stata's `margins` holds `c.x#c.x`. A part that
    /// cannot be computed from means (a logical operation on a `Bool`, whose mean is a share) is
    /// held at its own mean over the rows.
    pub fn coding(&self, ctx: &mut CallContext<'_>, frame: &Frame, formula: &Formula) -> Coding {
        let held = self.held_at_means(ctx, frame, formula);
        let in_terms: BTreeSet<usize> = self
            .terms
            .iter()
            .flat_map(|t| t.sources.iter().copied())
            .collect();
        let mut factors: Vec<ModelFactor> = Vec::new();
        let mut numbers: Vec<(String, f64)> = Vec::new();
        // By source, its place among the factors or among the numbers; the outcome and the
        // weights are sources of no term and have none.
        let mut place: Vec<usize> = Vec::with_capacity(self.sources.len());
        for (s, source) in self.sources.iter().enumerate() {
            if !in_terms.contains(&s) {
                place.push(usize::MAX);
                continue;
            }
            match source {
                Source::Coded { levels, var, .. } => {
                    let known = factors
                        .iter()
                        .position(|f| f.name == *var && f.levels == *levels);
                    place.push(known.unwrap_or_else(|| {
                        factors.push(ModelFactor {
                            name: var.clone(),
                            levels: levels.clone(),
                        });
                        factors.len() - 1
                    }));
                }
                Source::Numeric { .. } => {
                    numbers.push((self.keys[s].clone(), held[s]));
                    place.push(numbers.len() - 1);
                }
            }
        }
        let terms = self
            .terms
            .iter()
            .zip(self.terms())
            .map(|(term, named)| {
                let of = |coded: bool| -> Vec<usize> {
                    term.sources
                        .iter()
                        .filter(|&&s| matches!(self.sources[s], Source::Coded { .. }) == coded)
                        .map(|&s| place[s])
                        .collect()
                };
                ModelTerm {
                    label: named.label,
                    factors: of(true),
                    numbers: of(false),
                }
            })
            .collect();
        let mut columns: Vec<Vec<ColumnPart>> = Vec::with_capacity(self.k());
        if self.intercept {
            columns.push(Vec::new());
        }
        for column in &self.columns {
            columns.push(
                column
                    .parts
                    .iter()
                    .map(|part| match part {
                        Part::Numeric(source) => ColumnPart::Number(held[*source]),
                        Part::Weighted { source, weights } => ColumnPart::Level {
                            factor: place[*source],
                            weights: weights.clone(),
                        },
                    })
                    .collect(),
            );
        }
        Coding {
            factors,
            numbers,
            terms,
            columns,
        }
    }

    /// The mean of `value` over the rows used, by their weights when the design is weighted.
    fn mean_over_rows(&self, value: impl Fn(usize) -> f64) -> f64 {
        let weighted: Vec<f64> = self
            .rows
            .iter()
            .enumerate()
            .map(|(index, &row)| value(row) * self.weights.as_ref().map_or(1.0, |w| w[index]))
            .collect();
        zeff_kernels::sum(&weighted) / self.weight_total()
    }

    /// By source, the value a numeric part is held at for the marginal means (`NaN` for a
    /// category): see [`Design::coding`].
    fn held_at_means(
        &self,
        ctx: &mut CallContext<'_>,
        frame: &Frame,
        formula: &Formula,
    ) -> Vec<f64> {
        let mut held: Vec<f64> = self
            .sources
            .iter()
            .map(|source| match source {
                Source::Numeric { values, .. } => self.mean_over_rows(|row| values[row]),
                Source::Coded { .. } => f64::NAN,
            })
            .collect();
        let Some(&first) = self.rows.first() else {
            return held;
        };
        // One row of the frame, its numeric variables replaced by their means: the formula built
        // on it computes every numeric part at those means. The categories keep the labels of
        // the row, which no numeric part reads.
        let mut at_means = frame.table.take_rows(&[first]);
        for name in formula_variables(formula, &frame.table) {
            let Some(column) = frame.table.column(&name) else {
                continue;
            };
            let values: Vec<Option<f64>> = match column.ty() {
                ColumnType::Float => column.as_floats().expect("a Float column").collect(),
                ColumnType::Int => column
                    .as_ints()
                    .expect("an Int column")
                    .map(|v| v.map(|i| i as f64))
                    .collect(),
                ColumnType::Bool => column
                    .as_bools()
                    .expect("a Bool column")
                    .map(|v| v.map(|b| if b { 1.0 } else { 0.0 }))
                    .collect(),
                _ => continue,
            };
            // A row used has no `NA` in a variable of the model.
            let mean = self.mean_over_rows(|row| values[row].unwrap_or(f64::NAN));
            let Ok(replaced) = at_means.with_column(&name, Column::floats([Some(mean)]).0) else {
                return held;
            };
            at_means = replaced;
        }
        // Whatever the second pass says was said by the first, on the rows themselves.
        let said = ctx.messages.len();
        let plan = self.category_levels();
        let built = Design::build_with(ctx, &Frame::new(at_means), formula, &[], &plan);
        ctx.messages.truncate(said);
        if let Ok(design) = built {
            for (s, key) in self.keys.iter().enumerate() {
                let Some(at) = design.keys.iter().position(|k| k == key) else {
                    continue;
                };
                if let (Source::Numeric { .. }, Source::Numeric { values, na }) =
                    (&self.sources[s], &design.sources[at])
                    && !na[0]
                    && values[0].is_finite()
                {
                    held[s] = values[0];
                }
            }
        }
        held
    }

    /// The same model with every category coded by deviations from the mean (the `sum`
    /// contrast) over the levels the rows used hold, whatever contrast the category carries: the
    /// coding under which dropping a term's columns tests the term averaged over the levels of
    /// the others (the type 3 sums of squares; open decision #98). A level no row used holds has
    /// no column, as R drops it; the rule for a category whose margin is absent is unchanged.
    /// Call it after `weighted`, which leaves out the rows of zero weight. With the design, the
    /// categories left with one level, which a model cannot tell from the intercept.
    pub fn sum_coded(mut self) -> (Design, Vec<String>) {
        debug_assert!(self.dense.is_none(), "a transformed design has no sources");
        let mut single = Vec::new();
        for source in &mut self.sources {
            let Source::Coded {
                codes,
                levels,
                contrast,
                var,
            } = source
            else {
                continue;
            };
            let mut seen = vec![false; levels.len()];
            for &row in &self.rows {
                if let Some(code) = codes[row] {
                    seen[code as usize] = true;
                }
            }
            let mut position = vec![None; levels.len()];
            let mut kept = Vec::new();
            for (l, level) in levels.iter().enumerate() {
                if seen[l] {
                    position[l] = Some(kept.len() as i32);
                    kept.push(level.clone());
                }
            }
            for code in codes.iter_mut() {
                *code = code.and_then(|c| position[c as usize]);
            }
            if kept.len() < 2 && !single.contains(var) {
                single.push(var.clone());
            }
            *levels = kept;
            *contrast = Contrast::Sum;
        }
        let mut notes = Vec::new();
        let (columns, term_columns) = term_columns(
            &self.sources,
            &self.keys,
            &mut notes,
            &self.terms,
            self.intercept,
        );
        let mut names: Vec<String> = Vec::new();
        if self.intercept {
            names.push("(intercept)".to_string());
        }
        names.extend(columns.iter().map(|c| c.name.clone()));
        self.names = names;
        self.columns = columns;
        self.term_columns = term_columns;
        (self, single)
    }

    /// The outcome's term as written (`log(wage)`), for messages that name it.
    pub fn outcome_name(&self) -> Option<String> {
        self.outcome_text.clone()
    }

    /// The value of column `column` (the intercept counted) at the frame row `row`, from the
    /// sources.
    pub(crate) fn value(&self, column: usize, row: usize) -> f64 {
        let column = if self.intercept {
            if column == 0 {
                return 1.0;
            }
            column - 1
        } else {
            column
        };
        let mut product = 1.0;
        for part in &self.columns[column].parts {
            product *= match part {
                Part::Numeric(source) => match &self.sources[*source] {
                    Source::Numeric { values, .. } => values[row],
                    Source::Coded { .. } => 0.0,
                },
                Part::Weighted { source, weights } => match &self.sources[*source] {
                    Source::Coded { codes, .. } => codes[row].map_or(0.0, |c| weights[c as usize]),
                    Source::Numeric { .. } => 0.0,
                },
            };
        }
        product
    }

    /// The value of one part of a column at the frame row `row`, from its source.
    pub(crate) fn part_value(&self, part: &Part, row: usize) -> f64 {
        match part {
            Part::Numeric(source) => match &self.sources[*source] {
                Source::Numeric { values, .. } => values[row],
                Source::Coded { .. } => 0.0,
            },
            Part::Weighted { source, weights } => match &self.sources[*source] {
                Source::Coded { codes, .. } => codes[row].map_or(0.0, |c| weights[c as usize]),
                Source::Numeric { .. } => 0.0,
            },
        }
    }

    /// The outcome at the frame row `row`, or 0 without one, from the sources.
    pub(crate) fn outcome_at(&self, row: usize) -> f64 {
        match self.outcome.map(|s| &self.sources[s]) {
            Some(Source::Numeric { values, .. }) => values[row],
            _ => 0.0,
        }
    }

    /// The design block by block, each block's columns computed for its rows; a transformed
    /// design's columns, held as values, are copied column by column (the same values, the
    /// same bits) rather than rebuilt one cell at a time (release 0.6.0, step 18b).
    pub fn blocks(&self) -> impl Iterator<Item = Block> + '_ {
        let k = self.k();
        (0..self.rows.len())
            .step_by(self.block_rows)
            .map(move |start| {
                let end = (start + self.block_rows).min(self.rows.len());
                let rows = &self.rows[start..end];
                if let Some(dense) = &self.dense {
                    let mut x = Matrix::zeros(rows.len(), k);
                    for c in 0..k {
                        let column = x.column_mut(c);
                        column.copy_from_slice(&dense.columns[c][start..end]);
                        if let Some(w) = &self.weights {
                            for (v, weight) in column.iter_mut().zip(&w[start..end]) {
                                *v *= weight.sqrt();
                            }
                        }
                    }
                    let mut y: Vec<f64> = if self.outcome.is_some() {
                        dense.outcome[start..end].to_vec()
                    } else {
                        vec![0.0; rows.len()]
                    };
                    if let Some(w) = &self.weights {
                        for (v, weight) in y.iter_mut().zip(&w[start..end]) {
                            *v *= weight.sqrt();
                        }
                    }
                    return Block { start, x, y };
                }
                let x = Matrix::from_fn(rows.len(), k, |r, c| {
                    self.value_at(c, start + r) * self.root_weight(start + r)
                });
                let y = (0..rows.len())
                    .map(|r| self.outcome_value_at(start + r) * self.root_weight(start + r))
                    .collect();
                Block { start, x, y }
            })
    }

    /// The whole design as one matrix, unweighted whatever the design's weights: for a model
    /// fitted by maximum likelihood, which weights each row's log-likelihood and leaves its row
    /// of X as it is. For small designs and tests, as [`Design::matrix`] is.
    pub fn unweighted(&self) -> Matrix {
        Matrix::from_fn(self.rows.len(), self.k(), |r, c| self.value_at(c, r))
    }

    /// The whole design as one matrix, the rows scaled by the square roots of their weights:
    /// for tests and for small designs only, since it holds n × k values.
    pub fn matrix(&self) -> Matrix {
        let k = self.k();
        Matrix::from_fn(self.rows.len(), k, |r, c| {
            self.value_at(c, r) * self.root_weight(r)
        })
    }

    /// The outcome of every row used, unweighted, or `None` for a formula without one.
    pub fn outcome(&self) -> Option<Vec<f64>> {
        if let Some(dense) = &self.dense {
            return self.outcome.map(|_| dense.outcome.as_ref().clone());
        }
        self.outcome
            .map(|_| self.rows.iter().map(|&row| self.outcome_at(row)).collect())
    }

    /// Whether the design has an outcome.
    pub fn has_outcome(&self) -> bool {
        self.outcome.is_some()
    }

    /// Whether an observation's leverage in the model is the leverage of this design: not for
    /// a design with the fixed effects projected out, whose full design is not at hand (the
    /// ruling of release 0.6.0, step 18: `hc2`, `hc3`, `influence` and W1006 wait), so that the
    /// fit need not compute a leverage per row (step 18b).
    pub fn leverage_available(&self) -> bool {
        self.dense.is_none() || self.own_leverage || self.level_share.is_some()
    }

    /// What a row's leverage in the full design has beside its leverage in this design's
    /// columns: its share of its level's weight when one fixed effect was projected out, and
    /// nothing otherwise.
    pub fn leverage_beside(&self, index: usize) -> f64 {
        self.level_share.as_ref().map_or(0.0, |share| share[index])
    }

    /// This design with other values in its columns: one vector per column of `names`, a value
    /// for each row used, unweighted. The rows, the weights and the outcome are this design's.
    /// It is how an instrumental-variables fit hands its second stage to least squares and to
    /// the variance layer (release 0.8.0, step 10): the columns are the fitted regressors, an
    /// exogenous column its own values, and an observation's leverage is the leverage of these
    /// columns. With `own_leverage` false the columns are those of a design whose effects are
    /// projected out, and the leverage is not this design's to give.
    pub fn with_columns(&self, columns: Vec<Vec<f64>>, own_leverage: bool) -> Design {
        assert_eq!(
            columns.len(),
            self.k(),
            "one column for each of the design's"
        );
        let outcome: Vec<f64> = if self.outcome.is_some() {
            (0..self.rows.len())
                .map(|index| self.outcome_value_at(index))
                .collect()
        } else {
            Vec::new()
        };
        Design {
            names: self.names.clone(),
            rows: self.rows.clone(),
            dropped: self.dropped,
            dropped_in: self.dropped_in.clone(),
            notes: self.notes.clone(),
            intercept: self.intercept,
            weights: self.weights.clone(),
            weight_kind: self.weight_kind,
            zero_weights: self.zero_weights,
            unseen: self.unseen.clone(),
            columns: Vec::new(),
            sources: Vec::new(),
            keys: Vec::new(),
            origins: Vec::new(),
            table: None,
            terms: Vec::new(),
            term_columns: Vec::new(),
            outcome: self.outcome,
            outcome_text: self.outcome_text.clone(),
            block_rows: self.block_rows,
            dense: Some(Dense {
                columns: columns.into_iter().map(Rc::new).collect(),
                outcome: Rc::new(outcome),
            }),
            original_outcome: self.original_outcome.clone(),
            own_leverage,
            level_share: self.level_share.clone(),
        }
    }

    /// A design on this design's rows and weights with other columns and another outcome: the
    /// names of the columns, one vector of values per name and the outcome's values, each for
    /// the rows used and unweighted, and the outcome as a message names it. It is how a first
    /// stage is a model of its own (release 0.8.0, step 12b): the instruments for columns, an
    /// instrumented regressor for outcome. The vectors are shared, not copied, so that several
    /// first stages hold the instruments once. `own_leverage` as for [`Design::with_columns`].
    pub fn with_model(
        &self,
        names: Vec<String>,
        columns: Vec<Rc<Vec<f64>>>,
        outcome: Rc<Vec<f64>>,
        outcome_text: &str,
        own_leverage: bool,
    ) -> Design {
        assert_eq!(columns.len(), names.len(), "one column for each name");
        Design {
            names,
            rows: self.rows.clone(),
            dropped: self.dropped,
            dropped_in: self.dropped_in.clone(),
            notes: Vec::new(),
            intercept: false,
            weights: self.weights.clone(),
            weight_kind: self.weight_kind,
            zero_weights: self.zero_weights,
            unseen: Vec::new(),
            columns: Vec::new(),
            sources: Vec::new(),
            keys: Vec::new(),
            origins: Vec::new(),
            table: None,
            terms: Vec::new(),
            term_columns: Vec::new(),
            // The outcome is held as values; the index stands for "there is one".
            outcome: Some(0),
            outcome_text: Some(outcome_text.to_string()),
            block_rows: self.block_rows,
            dense: Some(Dense { columns, outcome }),
            original_outcome: None,
            own_leverage,
            level_share: self.level_share.clone(),
        }
    }

    /// The values of column `column`, one for each row used, in the order of `rows`,
    /// unweighted: the column as the model has it, and after the fixed effects have been
    /// projected out the column less its part along them (`fit.design()`, open decision #71).
    pub fn column_values(&self, column: usize) -> Vec<f64> {
        (0..self.rows.len())
            .map(|index| self.value_at(column, index))
            .collect()
    }

    /// The value of column `column` at the row used at `index`, unweighted: from the dense
    /// values when the design has been transformed, from the sources otherwise.
    pub(crate) fn value_at(&self, column: usize, index: usize) -> f64 {
        match &self.dense {
            Some(dense) => dense.columns[column][index],
            None => self.value(column, self.rows[index]),
        }
    }

    /// The outcome at the row used at `index`, unweighted.
    pub(crate) fn outcome_value_at(&self, index: usize) -> f64 {
        match &self.dense {
            Some(dense) => dense.outcome[index],
            None => self.outcome_at(self.rows[index]),
        }
    }
}

/// The work of building a design.
struct Builder<'a, 'b> {
    ctx: &'a mut CallContext<'b>,
    frame: &'a Table,
    /// The frame as messages name it.
    shown: String,
    sources: Vec<Source>,
    /// The written form each source stands for, by source index.
    keys: Vec<String>,
    /// What each source was made from, by source index.
    origins: Vec<Origin>,
    notes: Vec<String>,
    /// The levels to code each category variable against, when predicting on new data.
    plan: &'a [(String, Vec<String>)],
    /// By variable, the rows whose label the plan does not hold.
    unseen: Vec<(String, usize)>,
}

impl Builder<'_, '_> {
    // ----- sources -----

    /// The planned levels of `var`, when predicting.
    fn planned(&self, var: &str) -> Option<Vec<String>> {
        self.plan
            .iter()
            .find(|(v, _)| v == var)
            .map(|(_, levels)| levels.clone())
    }

    /// Labels coded against the planned levels: a label the plan does not hold is `NA`, counted
    /// as unseen.
    fn recode(
        &mut self,
        var: &str,
        labels: impl Iterator<Item = Option<String>>,
        planned: Vec<String>,
    ) -> (Vec<Option<i32>>, Vec<String>) {
        let mut unseen = 0usize;
        let codes: Vec<Option<i32>> = labels
            .map(|label| {
                label.and_then(|l| match planned.iter().position(|p| *p == l) {
                    Some(i) => Some(i as i32),
                    None => {
                        unseen += 1;
                        None
                    }
                })
            })
            .collect();
        if unseen > 0 {
            self.unseen.push((var.to_string(), unseen));
        }
        (codes, planned)
    }

    /// Which rows of the variable `name` are `NA`, for a variable that joins the rows dropped
    /// without becoming a source (a fixed effect of any type); Z0101 when there is none.
    fn na_mask(&self, name: &str) -> Result<Vec<bool>, Fail> {
        let Some(column) = self.frame.column(name) else {
            let columns: Vec<&str> = self.frame.names().iter().map(String::as_str).collect();
            return Err(fail(no_variable(
                self.ctx.script,
                self.ctx.callee_span,
                &self.shown,
                name,
                &columns,
            )));
        };
        if let ColumnType::Opaque(_) = column.ty() {
            return Err(fail(self.opaque_in_a_model(name, column.ty())));
        }
        Ok((0..column.len())
            .map(|row| matches!(column.get(row), None | Some(zeff_columns::Value::Na)))
            .collect())
    }

    /// The refusal of an opaque variable anywhere in a model (Language Reference, section 4.3,
    /// rule 2): a term, a weight, a cluster or a fixed effect.
    fn opaque_in_a_model(&self, name: &str, ty: ColumnType) -> Diagnostic {
        Diagnostic::error(
            "Z0401",
            format!(
                "`{name}` is a {} variable, which a model cannot use",
                ty.name()
            ),
        )
        .in_file(self.ctx.script)
        .primary(self.ctx.callee_span, "an opaque variable in the model")
        .help(format!(
            "leave `{name}` out of the model. A {} column is kept through the row verbs, such as `where` and `sort`, and takes no part in a computation",
            ty.name()
        ))
    }

    /// The source of a variable of the frame (Z0101 when there is none).
    fn variable(&mut self, name: &str) -> Result<usize, Fail> {
        if let Some(i) = self.keys.iter().position(|k| k == name) {
            return Ok(i);
        }
        let Some(column) = self.frame.column(name) else {
            let columns: Vec<&str> = self.frame.names().iter().map(String::as_str).collect();
            return Err(fail(no_variable(
                self.ctx.script,
                self.ctx.callee_span,
                &self.shown,
                name,
                &columns,
            )));
        };
        let source = self.source_of_column(name, column.clone(), name)?;
        self.keys.push(name.to_string());
        self.origins.push(Origin::Variable(name.to_string()));
        self.sources.push(source);
        Ok(self.sources.len() - 1)
    }

    /// A column as a source: numbers (Int, Float, Bool, a labelled Int as the number it holds) or
    /// a category; text and dates are refused.
    fn source_of_column(&mut self, text: &str, column: Column, var: &str) -> Result<Source, Fail> {
        let rows = column.len();
        let source = match column.ty() {
            ColumnType::Float => {
                let values: Vec<Option<f64>> =
                    column.as_floats().expect("a Float column").collect();
                numeric(values)
            }
            ColumnType::Int => {
                let values: Vec<Option<f64>> = column
                    .as_ints()
                    .expect("an Int column")
                    .map(|v| v.map(|i| i as f64))
                    .collect();
                numeric(values)
            }
            ColumnType::Bool => {
                let values: Vec<Option<f64>> = column
                    .as_bools()
                    .expect("a Bool column")
                    .map(|v| v.map(|b| if b { 1.0 } else { 0.0 }))
                    .collect();
                numeric(values)
            }
            ColumnType::Category => {
                let own: Vec<String> = column
                    .levels()
                    .expect("a category")
                    .iter()
                    .map(|l| (*l).to_string())
                    .collect();
                let contrast = column
                    .category_info()
                    .map(|i| i.contrast)
                    .unwrap_or_default();
                let codes: Vec<Option<i32>> = column.as_codes().expect("a category").collect();
                match self.planned(var) {
                    // Predicting: the fit's levels in the fit's order, whatever the new column's.
                    Some(planned) => {
                        let labels = codes.iter().map(|c| c.map(|c| own[c as usize].clone()));
                        let (codes, levels) = self.recode(var, labels, planned);
                        Source::Coded {
                            codes,
                            levels,
                            contrast,
                            var: var.to_string(),
                        }
                    }
                    None => Source::Coded {
                        codes,
                        levels: own,
                        contrast,
                        var: var.to_string(),
                    },
                }
            }
            // Predicting: text coded by the fit's labels, as the fit's category.
            ColumnType::Str if self.planned(var).is_some() => {
                let planned = self.planned(var).expect("planned");
                let labels: Vec<Option<String>> = column
                    .as_strs()
                    .expect("text")
                    .map(|s| s.map(|s| s.to_string()))
                    .collect();
                let (codes, levels) = self.recode(var, labels.into_iter(), planned);
                Source::Coded {
                    codes,
                    levels,
                    contrast: Contrast::default(),
                    var: var.to_string(),
                }
            }
            ColumnType::Str => {
                let mut refusal = Diagnostic::error(
                    "Z0401",
                    format!("`{text}` is text, and a model needs numbers or a category"),
                )
                .in_file(self.ctx.script)
                .primary(self.ctx.callee_span, "a text variable in the model")
                .help(format!(
                    "`category({text})` makes it a category, in the formula or with `add`"
                ));
                // Text whose every value reads as a number: how it is made one (#458).
                if zeff_core::types::reads_as_numbers(&column) {
                    refusal = refusal.help(numbers_as_text_help(var));
                }
                return Err(fail(refusal));
            }
            ColumnType::Opaque(_) => {
                return Err(fail(self.opaque_in_a_model(text, column.ty())));
            }
            other => {
                return Err(fail(
                    Diagnostic::error(
                        "Z0401",
                        format!(
                            "`{text}` is a {} variable, and a model needs numbers or a category",
                            other.name()
                        ),
                    )
                    .in_file(self.ctx.script)
                    .primary(self.ctx.callee_span, "a date or time in the model")
                    .help(format!(
                        "make a number or a category of it with `add` first: `add(days = time_between(start, {text}))` gives the time since a date, `add(yr = year({text}))` its year, and `add(each = category(to({text}, Str)))` each value as a level. As `fe:` or `cluster:` the variable serves as it is"
                    )),
                ));
            }
        };
        debug_assert_eq!(rows, self.frame.rows());
        Ok(source)
    }

    /// The source of a part of a term: a variable, or an expression over variables.
    fn part_source(&mut self, term: &Term) -> Result<usize, Fail> {
        match &term.kind {
            TermKind::Var(name) => self.variable(name),
            TermKind::Expr(expr) => self.expression(&term.text, expr),
            TermKind::Range(..) | TermKind::Interaction(_) | TermKind::Product(_) => {
                Err(self.internal("a range, an interaction or a product as a part"))
            }
        }
    }

    /// An expression over variables as a source: evaluated once over the whole frame, by the
    /// column kernels and the functions of `core` (section 7.2, "Arithmetic").
    fn expression(&mut self, text: &str, expr: &ColumnExpr) -> Result<usize, Fail> {
        if let Some(i) = self.keys.iter().position(|k| k == text) {
            return Ok(i);
        }
        let value = self.evaluate(expr)?;
        let rows = self.frame.rows();
        let column = match value {
            Value::Column(column) => column,
            scalar @ (Value::Int(_) | Value::Float(_) | Value::Bool(_)) => {
                lift::broadcast(&scalar, rows).expect("a scalar broadcasts")
            }
            other => {
                return Err(fail(
                    Diagnostic::error(
                        "Z0401",
                        format!("`{text}` gives {}, not a column, so it cannot be a term", other.type_word()),
                    )
                    .in_file(self.ctx.script)
                    .primary(self.ctx.callee_span, "not a column")
                    .help("a term computes a column of the frame: a variable, `log(x)`, `x^2`, `category(x)`"),
                ));
            }
        };
        if column.len() != rows {
            return Err(self.internal("a term of another number of rows"));
        }
        // The indicator columns of `category(x, ...)` and `base(x, ...)` are named by `x`.
        let var = match expr {
            ColumnExpr::Call { name, args, .. }
                if (name == "category" || name == "base")
                    && matches!(args.first(), Some(Some(ColumnExpr::Var(_)))) =>
            {
                match &args[0] {
                    Some(ColumnExpr::Var(v)) => v.clone(),
                    _ => text.to_string(),
                }
            }
            _ => text.to_string(),
        };
        let source = self.source_of_column(text, column, &var)?;
        self.keys.push(text.to_string());
        self.origins.push(Origin::Expression(expr.clone()));
        self.sources.push(source);
        Ok(self.sources.len() - 1)
    }

    /// An expression over the frame's variables, evaluated to a value.
    fn evaluate(&mut self, expr: &ColumnExpr) -> Result<Value, Fail> {
        Ok(match expr {
            ColumnExpr::Var(name) => match self.frame.column(name) {
                Some(column) => Value::Column(column.clone()),
                None => {
                    let columns: Vec<&str> =
                        self.frame.names().iter().map(String::as_str).collect();
                    return Err(fail(no_variable(
                        self.ctx.script,
                        self.ctx.callee_span,
                        &self.shown,
                        name,
                        &columns,
                    )));
                }
            },
            ColumnExpr::Int(i) => Value::Int(*i),
            ColumnExpr::Float(x) => Value::Float(*x),
            ColumnExpr::Str(s) => Value::Str(s.clone()),
            ColumnExpr::Bool(b) => Value::Bool(*b),
            ColumnExpr::Na => Value::Na,
            // A term of a formula holds no `case`: the formula is refused before it is kept.
            ColumnExpr::Case(_) => {
                return Err(fail(
                    Diagnostic::error("Z0401", "`case` cannot be computed inside a formula")
                        .in_file(self.ctx.script)
                        .primary(self.ctx.callee_span, "a term cannot choose by `case`")
                        .help("a term calls the scalar functions of `core`, `category`, `base` and `interact`. Compute anything else with `add` first"),
                ));
            }
            ColumnExpr::Word(w) => Value::Word(w.clone()),
            ColumnExpr::Type(name) => Value::Type(TypeValue {
                name: name.clone(),
                format: None,
            }),
            ColumnExpr::List(items) => Value::List(
                items
                    .iter()
                    .map(|item| self.evaluate(item))
                    .collect::<Result<_, _>>()?,
            ),
            ColumnExpr::Unary { negate, operand } => {
                let value = self.evaluate(operand)?;
                match &value {
                    Value::Column(column) => Value::Column(
                        operators::column_unary(*negate, column)
                            .map_err(|t| self.column_trouble(t))?,
                    ),
                    _ => if *negate {
                        operators::negate(&value)
                    } else {
                        operators::not(&value)
                    }
                    .map_err(|t| self.trouble(t))?,
                }
            }
            ColumnExpr::Binary { op, lhs, rhs } => {
                let left = self.evaluate(lhs)?;
                let right = self.evaluate(rhs)?;
                self.binary(*op, &left, &right)?
            }
            ColumnExpr::Call {
                package,
                name,
                args,
                rest,
                lifted,
                returns,
            } => {
                let values = args
                    .iter()
                    .map(|a| a.as_ref().map(|a| self.evaluate(a)).transpose())
                    .collect::<Result<Vec<_>, _>>()?;
                let rest = rest
                    .iter()
                    .map(|a| self.evaluate(a))
                    .collect::<Result<Vec<_>, _>>()?;
                let call = Args {
                    values,
                    rest,
                    definitions: Vec::new(),
                };
                let (body, names, types) = self.function(package, name)?;
                if *lifted {
                    lift::call_rowwise(
                        body,
                        self.ctx,
                        call,
                        returns,
                        lift::Params {
                            function: name,
                            names: &names,
                            types: &types,
                        },
                    )?
                } else {
                    body(self.ctx, call)?
                }
            }
        })
    }

    /// An operator of section 3.3 on two values, row by row when either is a column; the
    /// warnings of section 4.1 are raised, counted.
    fn binary(&mut self, op: Op, left: &Value, right: &Value) -> Result<Value, Fail> {
        fn operand(v: &Value) -> Option<Operand<'_>> {
            match v {
                Value::Column(c) => Some(Operand::Column(c)),
                _ => None,
            }
        }
        if operand(left).is_some() || operand(right).is_some() {
            let a = operand(left).unwrap_or(Operand::Scalar(left));
            let b = operand(right).unwrap_or(Operand::Scalar(right));
            let (column, notes) =
                operators::column_binary(op, a, b).map_err(|t| self.column_trouble(t))?;
            operators::warnings_of(notes, self.ctx.messages);
            return Ok(Value::Column(column));
        }
        let (value, note) = operators::binary(op, left, right).map_err(|t| self.trouble(t))?;
        if let Some(note) = note {
            self.ctx.message(operators::warning_of(note, &value));
        }
        Ok(value)
    }

    /// The body of a function a term calls: those of `core`, which every package may call.
    /// The body of a function of `core`, with its parameters' names and declared types, against
    /// which a column's type is checked before the rows run.
    #[allow(clippy::type_complexity)]
    fn function(
        &self,
        package: &str,
        name: &str,
    ) -> Result<
        (
            zeff_core::runtime::Body,
            Vec<&'static str>,
            Vec<&'static str>,
        ),
        Fail,
    > {
        if package == "core"
            && let Some(f) = zeff_core::functions()
                .iter()
                .find(|f: &&Function| f.spec.name == name)
        {
            return Ok((
                f.body,
                f.spec.params.iter().map(|p| p.name).collect(),
                f.spec.params.iter().map(|p| p.ty).collect(),
            ));
        }
        Err(fail(
            Diagnostic::error(
                "Z0401",
                format!("`{name}` cannot be computed inside a formula"),
            )
            .in_file(self.ctx.script)
            .primary(self.ctx.callee_span, "a call a term cannot make")
            .help("a term calls the scalar functions of `core`, `category`, `base` and `interact`. Compute anything else with `add` first"),
        ))
    }

    fn trouble(&self, trouble: operators::Trouble) -> Fail {
        fail(operators::trouble_diagnostic(
            trouble,
            self.ctx.script,
            self.ctx.callee_span,
        ))
    }

    fn column_trouble(&self, trouble: operators::ColumnTrouble) -> Fail {
        fail(operators::column_trouble_diagnostic(
            trouble,
            self.ctx.script,
            self.ctx.callee_span,
        ))
    }

    fn internal(&self, what: &str) -> Fail {
        fail(
            Diagnostic::error(
                "Z9001",
                format!("internal error: this is a bug in Zeff, not in your script (the model matrix met {what})"),
            )
            .in_file(self.ctx.script)
            .primary(self.ctx.callee_span, "the call that failed"),
        )
    }

    // ----- the outcome and the terms -----

    /// The outcome: a numeric source (a category or text is refused).
    fn outcome(&mut self, term: &Term) -> Result<usize, Fail> {
        let source = self.part_source(term)?;
        if let Source::Coded { .. } = &self.sources[source] {
            return Err(fail(
                Diagnostic::error(
                    "Z0401",
                    format!("the outcome `{}` is a category, and this model needs a number", term.text),
                )
                .in_file(self.ctx.script)
                .primary(self.ctx.callee_span, "a category on the left of `~`")
                .help("`to(y, Int)` gives a category's codes. `glm` fits a yes-or-no outcome, `add(y_1 = y == \"level\")`. A model of several levels arrives with `multinomial` (release 1.7)"),
            ));
        }
        Ok(source)
    }

    /// A term expanded into the terms of the design (section 7.2, "Expansion"): a variable, each
    /// variable of a range, an interaction, every interaction of a product or of `interact` up to
    /// its order, or an expression.
    fn expand(&mut self, term: &Term, out: &mut Vec<ExpandedTerm>) -> Result<(), Fail> {
        match &term.kind {
            TermKind::Var(_) => {
                let source = self.part_source(term)?;
                out.push(ExpandedTerm {
                    sources: vec![source],
                });
            }
            TermKind::Range(first, last, less) => {
                let names = self.range(first, last)?;
                // What `f - x` took out of the range is left out here, where the range's
                // variables are known; a name the range does not hold took nothing out.
                for gone in less {
                    if !names.contains(gone) {
                        self.notes.push(format!(
                            "`- {gone}` removed nothing: the range `{first}..{last}` does not hold `{gone}`"
                        ));
                    }
                }
                for name in names {
                    if less.contains(&name) {
                        continue;
                    }
                    let source = self.variable(&name)?;
                    out.push(ExpandedTerm {
                        sources: vec![source],
                    });
                }
            }
            TermKind::Interaction(parts) => {
                let sources = parts
                    .iter()
                    .map(|p| self.part_source(p))
                    .collect::<Result<Vec<_>, _>>()?;
                out.push(ExpandedTerm { sources });
            }
            TermKind::Product(parts) => {
                let units = parts
                    .iter()
                    .map(|p| match &p.kind {
                        TermKind::Interaction(inner) => inner
                            .iter()
                            .map(|q| self.part_source(q))
                            .collect::<Result<Vec<_>, _>>(),
                        _ => self.part_source(p).map(|s| vec![s]),
                    })
                    .collect::<Result<Vec<Vec<usize>>, _>>()?;
                interactions_up_to(&units, units.len(), out);
            }
            TermKind::Expr(ColumnExpr::Call {
                package,
                name,
                args,
                ..
            }) if package == "regress" && name == "interact" => {
                let variables = match args.first() {
                    Some(Some(ColumnExpr::List(items))) => items.clone(),
                    _ => return Err(self.internal("`interact` without its list")),
                };
                let order = match args.get(1) {
                    Some(Some(ColumnExpr::Int(n))) => *n,
                    _ => 2,
                };
                if variables.len() < 2 || order < 2 || order > variables.len() as i64 {
                    return Err(fail(
                        Diagnostic::error(
                            "Z0401",
                            format!(
                                "`interact` takes two or more variables and an order from 2 to their number. This has {} and order {order}",
                                count(variables.len() as u64)
                            ),
                        )
                        .in_file(self.ctx.script)
                        .primary(self.ctx.callee_span, "the variables and the order")
                        .help("`interact([a, b, c], order: 2)` is `a + b + c + a:b + a:c + b:c`"),
                    ));
                }
                // An item that is an expression is named as the script has it, as the same
                // expression written out as a term is (section 7.2 of the Language Reference:
                // a transformation keeps its written form; open decision #449): `((x + z) * 2)`
                // and no `x + z * 2`, which reads as other arithmetic than was done.
                let written =
                    items_as_written(&term.text).filter(|texts| texts.len() == variables.len());
                let units = variables
                    .iter()
                    .enumerate()
                    .map(|(at, v)| match v {
                        ColumnExpr::Var(name) => self.variable(name).map(|s| vec![s]),
                        other => {
                            let text = match &written {
                                Some(texts) => texts[at].clone(),
                                None => column_expr_text(other),
                            };
                            self.expression(&text, other).map(|s| vec![s])
                        }
                    })
                    .collect::<Result<Vec<Vec<usize>>, _>>()?;
                interactions_up_to(&units, order as usize, out);
            }
            TermKind::Expr(ColumnExpr::Call {
                package,
                name,
                args,
                ..
            }) if package == "regress" && name == "event" => {
                for source in self.event_sources(&term.text, args)? {
                    out.push(ExpandedTerm {
                        sources: vec![source],
                    });
                }
            }
            TermKind::Expr(expr) => {
                let source = self.expression(&term.text, expr)?;
                out.push(ExpandedTerm {
                    sources: vec![source],
                });
            }
        }
        Ok(())
    }

    /// `event(time, treat, ref:)` (catalogue row 252; question 2 of release 0.6.0): one indicator
    /// column per relative period `time − treat` present among the treated rows, except `ref:`
    /// (the period before treatment, −1, unless given), named `event=-3`, `event=0`, in period
    /// order; a row whose `treat` is `NA` is never treated and is 0 in every column, so such
    /// units are the controls, as fixest's `i(rel, ref = c(-1, -1000))` arranges; a row whose
    /// `time` is `NA` is `NA` in every column and dropped with the model variables'. `time` and
    /// `treat` are both Int or both Date (a Date's relative period is in days); no treated row
    /// at all is refused, and `ref:` absent from the periods present is Z0507 listing them.
    fn event_sources(
        &mut self,
        text: &str,
        args: &[Option<ColumnExpr>],
    ) -> Result<Vec<usize>, Fail> {
        let column_of = |this: &mut Self, which: usize, role: &str| -> Result<Column, Fail> {
            let expr = match args.get(which) {
                Some(Some(expr)) => expr.clone(),
                _ => return Err(this.internal("`event` without its variables")),
            };
            match this.evaluate(&expr)? {
                Value::Column(column) => Ok(column),
                other => Err(fail(
                    Diagnostic::error(
                        "Z0401",
                        format!(
                            "`{role}` of `event` is a variable of the frame, but `{}` gives {}",
                            column_expr_text(&expr),
                            other.type_word()
                        ),
                    )
                    .in_file(this.ctx.script)
                    .primary(this.ctx.callee_span, "not a column")
                    .help("`event(time, treat)` names the time variable and the period each unit was first treated in"),
                )),
            }
        };
        let time = column_of(self, 0, "time")?;
        let treat = column_of(self, 1, "treat")?;
        let reference = match args.get(2) {
            Some(Some(expr)) => {
                match self.evaluate(expr)? {
                    Value::Int(r) => r,
                    other => {
                        return Err(fail(
                        Diagnostic::error(
                            "Z0401",
                            format!("`ref:` of `event` is a whole number, but this is {}", other.type_word()),
                        )
                        .in_file(self.ctx.script)
                        .primary(self.ctx.callee_span, "not a relative period")
                        .help("`ref: -1` is the period before treatment. A Date's periods are days"),
                    ));
                    }
                }
            }
            _ => -1,
        };
        let (time_text, treat_text) = (
            args[0].as_ref().map(column_expr_text).unwrap_or_default(),
            args[1].as_ref().map(column_expr_text).unwrap_or_default(),
        );
        let same_kind = matches!(
            (time.ty(), treat.ty()),
            (ColumnType::Int, ColumnType::Int) | (ColumnType::Date, ColumnType::Date)
        );
        if !same_kind {
            return Err(fail(
                Diagnostic::error(
                    "Z0401",
                    format!(
                        "`event` needs `time` and `treat` of one type, both Int or both Date, but `{time_text}` is {} and `{treat_text}` is {}",
                        article(time.ty().name()),
                        article(treat.ty().name())
                    ),
                )
                .in_file(self.ctx.script)
                .primary(self.ctx.callee_span, "two kinds of time")
                .help("`treat` is the period a unit was first treated in, in the time variable's own type. `NA` marks a unit never treated"),
            ));
        }
        let rows = time.len();
        if treat.len() != rows {
            return Err(self.internal("an event term of another number of rows"));
        }
        // The relative period, `time − treat`, by the column kernels: days between two dates.
        let (relative, _) =
            operators::column_binary(Op::Sub, Operand::Column(&time), Operand::Column(&treat))
                .map_err(|t| self.column_trouble(t))?;
        let relative: Vec<Option<i64>> = relative
            .as_ints()
            .ok_or_else(|| self.internal("a relative period that is not a whole number"))?
            .collect();
        let time_na: Vec<bool> = (0..rows)
            .map(|row| matches!(time.get(row), None | Some(zeff_columns::Value::Na)))
            .collect();
        let mut periods: Vec<i64> = relative.iter().flatten().copied().collect();
        periods.sort_unstable();
        periods.dedup();
        if periods.is_empty() {
            return Err(fail(
                Diagnostic::error(
                    "Z0401",
                    format!("`{text}` finds no treated row: `{treat_text}` is NA wherever `{time_text}` is not"),
                )
                .in_file(self.ctx.script)
                .primary(self.ctx.callee_span, "no unit is ever treated")
                .help("`treat` holds the period a unit was first treated in and `NA` for a unit never treated. An event study needs some of each"),
            ));
        }
        if !periods.contains(&reference) {
            let listed = if periods.len() <= 12 {
                periods
                    .iter()
                    .map(|p| p.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            } else {
                format!(
                    "{} to {} ({} periods)",
                    periods[0],
                    periods[periods.len() - 1],
                    count(periods.len() as u64)
                )
            };
            return Err(fail(
                Diagnostic::error(
                    "Z0507",
                    format!("`ref: {reference}` of `{text}` is not a relative period of the data"),
                )
                .in_file(self.ctx.script)
                .primary(self.ctx.callee_span, "no row at this period")
                .help(format!("the relative periods present are {listed}. `ref:` names the one left out as the base, −1 unless given")),
            ));
        }
        let mut sources = Vec::new();
        for period in periods.into_iter().filter(|p| *p != reference) {
            let key = format!("event={period}");
            if let Some(i) = self.keys.iter().position(|k| *k == key) {
                sources.push(i);
                continue;
            }
            let values: Vec<Option<f64>> = (0..rows)
                .map(|row| {
                    if time_na[row] {
                        None
                    } else {
                        Some(match relative[row] {
                            Some(r) if r == period => 1.0,
                            _ => 0.0,
                        })
                    }
                })
                .collect();
            self.keys.push(key);
            self.origins.push(Origin::Made);
            self.sources.push(numeric(values));
            sources.push(self.sources.len() - 1);
        }
        Ok(sources)
    }

    /// The variables from `first` to `last` in the frame's order (section 7.1, `x1..x9`).
    fn range(&self, first: &str, last: &str) -> Result<Vec<String>, Fail> {
        let names = self.frame.names();
        let columns: Vec<&str> = names.iter().map(String::as_str).collect();
        let position = |name: &str| -> Result<usize, Fail> {
            self.frame.position(name).ok_or_else(|| {
                fail(no_variable(
                    self.ctx.script,
                    self.ctx.callee_span,
                    &self.shown,
                    name,
                    &columns,
                ))
            })
        };
        let (a, b) = (position(first)?, position(last)?);
        if b < a {
            return Err(fail(
                Diagnostic::error(
                    "Z0401",
                    format!("the range `{first}..{last}` runs backwards: `{last}` comes before `{first}` in the frame"),
                )
                .in_file(self.ctx.script)
                .primary(self.ctx.callee_span, "a range runs from an earlier variable to a later one")
                .help(format!("the variables, in order: {}", columns.join(", "))),
            ));
        }
        Ok(names[a..=b].to_vec())
    }

    /// A term written twice is kept once, with a note (section 7.2, "Duplicates"); `a:b` and
    /// `b:a` are one term.
    fn drop_duplicates(&mut self, terms: &mut Vec<ExpandedTerm>) {
        let mut seen: Vec<BTreeSet<String>> = Vec::new();
        let mut kept: Vec<ExpandedTerm> = Vec::new();
        for term in terms.drain(..) {
            // Two codings of one category variable (`category(c, contrast: helmert)` and
            // `category(c, contrast: sum)`) span the same columns under the same names, so they
            // are one term too (the formula fuzz target found the pair).
            let set: BTreeSet<String> = term
                .sources
                .iter()
                .map(|&s| match &self.sources[s] {
                    Source::Coded { var, .. } => format!("category:{var}"),
                    Source::Numeric { .. } => self.keys[s].clone(),
                })
                .collect();
            if let Some(first) = seen.iter().position(|s| *s == set) {
                let (kept_text, again) = (self.term_text(&kept[first]), self.term_text(&term));
                self.notes.push(if kept_text == again {
                    format!("`{kept_text}` is written twice and is kept once")
                } else {
                    format!("`{kept_text}` is written twice, once as `{again}`, and is kept once")
                });
                continue;
            }
            seen.push(set);
            kept.push(term);
        }
        *terms = kept;
    }

    /// A term's name from its parts: `educ:female`.
    fn term_text(&self, term: &ExpandedTerm) -> String {
        term.sources
            .iter()
            .map(|&s| self.keys[s].clone())
            .collect::<Vec<_>>()
            .join(":")
    }

    // ----- rows -----

    /// Z0223 (section 4.1): an infinite value in a model variable, with its rows.
    fn refuse_infinities(&self) -> Result<(), Fail> {
        for (s, source) in self.sources.iter().enumerate() {
            if let Source::Numeric { values, na } = source {
                let rows: Vec<usize> = values
                    .iter()
                    .zip(na)
                    .enumerate()
                    .filter(|(_, (v, na))| !**na && v.is_infinite())
                    .map(|(i, _)| i + 1)
                    .collect();
                if !rows.is_empty() {
                    let listed = rows
                        .iter()
                        .take(10)
                        .map(|r| count(*r as u64))
                        .collect::<Vec<_>>()
                        .join(", ");
                    let more = if rows.len() > 10 {
                        format!(" and {} more", count((rows.len() - 10) as u64))
                    } else {
                        String::new()
                    };
                    let name = &self.keys[s];
                    return Err(fail(
                        Diagnostic::error(
                            "Z0223",
                            format!(
                                "`{name}` holds an infinite value in {} {listed}{more}",
                                if rows.len() == 1 { "row" } else { "rows" }
                            ),
                        )
                        .in_file(self.ctx.script)
                        .primary(self.ctx.callee_span, "a model variable with Inf")
                        .help(format!("a model cannot use an infinite value. `where({name} != Inf && {name} != -Inf)` drops the rows, or recode them")),
                    ));
                }
            }
        }
        Ok(())
    }

    /// Products of parts (an interaction, `a:b`) can overflow where their factors are finite: a
    /// row where a column's product is infinite is refused as an infinite value in a model
    /// variable is (Z0223), naming the column (the formula fuzz target found the case).
    fn refuse_infinite_products(
        &self,
        columns: &[DesignColumn],
        rows: &[usize],
    ) -> Result<(), Fail> {
        for column in columns.iter().filter(|c| c.parts.len() > 1) {
            let overflowing: Vec<usize> = rows
                .iter()
                .filter(|&&row| !self.product(column, row).is_finite())
                .map(|&row| row + 1)
                .collect();
            if overflowing.is_empty() {
                continue;
            }
            let listed = overflowing
                .iter()
                .take(10)
                .map(|r| count(*r as u64))
                .collect::<Vec<_>>()
                .join(", ");
            let more = if overflowing.len() > 10 {
                format!(" and {} more", count((overflowing.len() - 10) as u64))
            } else {
                String::new()
            };
            let name = &column.name;
            return Err(fail(
                Diagnostic::error(
                    "Z0223",
                    format!(
                        "`{name}` holds an infinite value in {} {listed}{more}: the product of its factors overflows",
                        if overflowing.len() == 1 { "row" } else { "rows" }
                    ),
                )
                .in_file(self.ctx.script)
                .primary(self.ctx.callee_span, "a model column with Inf")
                .help("a model cannot use an infinite value. Rescale a factor first, `add(a_m = a / 1e6)`, or drop the rows with `where`"),
            ));
        }
        Ok(())
    }

    /// The product of a column's parts at the frame row `row`, as the design computes it.
    fn product(&self, column: &DesignColumn, row: usize) -> f64 {
        let mut product = 1.0;
        for part in &column.parts {
            product *= match part {
                Part::Numeric(source) => match &self.sources[*source] {
                    Source::Numeric { values, .. } => values[row],
                    Source::Coded { .. } => 0.0,
                },
                Part::Weighted { source, weights } => match &self.sources[*source] {
                    Source::Coded { codes, .. } => codes[row].map_or(0.0, |c| weights[c as usize]),
                    Source::Numeric { .. } => 0.0,
                },
            };
        }
        product
    }

    /// The rows without `NA` in any source used, with the count dropped and the counts by
    /// variable (section 4.1, "Models").
    fn rows_without_na(
        &self,
        extra: &[usize],
        outcome: Option<usize>,
        masks: &[(String, Vec<bool>)],
    ) -> (Vec<usize>, usize, Vec<(String, usize)>) {
        let rows = self.frame.rows();
        let mut counts: Vec<(String, usize)> = Vec::new();
        let mut kept = Vec::with_capacity(rows);
        let mut dropped = 0;
        let used: Vec<usize> = outcome
            .into_iter()
            .chain(0..self.sources.len())
            .chain(extra.iter().copied())
            .fold(Vec::new(), |mut acc, s| {
                if !acc.contains(&s) {
                    acc.push(s);
                }
                acc
            });
        let _ = extra;
        for row in 0..rows {
            let mut missing = false;
            let mut note = |name: &String, counts: &mut Vec<(String, usize)>| {
                missing = true;
                match counts.iter_mut().find(|(n, _)| n == name) {
                    Some((_, c)) => *c += 1,
                    None => counts.push((name.clone(), 1)),
                }
            };
            for &s in &used {
                if self.sources[s].is_na(row) {
                    note(&self.keys[s], &mut counts);
                }
            }
            for (name, mask) in masks {
                if mask[row] && !used.iter().any(|&s| &self.keys[s] == name) {
                    note(name, &mut counts);
                }
            }
            if missing {
                dropped += 1;
            } else {
                kept.push(row);
            }
        }
        (kept, dropped, counts)
    }
}

/// The columns of every term (section 7.2, "Intercept" and "Categories"): a numeric part is
/// one column; a category is coded by its contrast when the term's margin without it is in
/// the model (an empty margin counts), and by every level otherwise; without an intercept,
/// the first category met is coded by every level, as R codes it. With the columns, how many each
/// term has.
fn term_columns(
    sources: &[Source],
    keys: &[String],
    notes: &mut Vec<String>,
    terms: &[ExpandedTerm],
    intercept: bool,
) -> (Vec<DesignColumn>, Vec<usize>) {
    let sets: Vec<BTreeSet<usize>> = terms
        .iter()
        .map(|t| t.sources.iter().copied().collect())
        .collect();
    // Without an intercept, the first category with more than one level, scanning the terms
    // in order and the sources by their order of appearance.
    let mut fully_coded: Option<(usize, usize)> = None;
    if !intercept {
        'terms: for (j, term) in terms.iter().enumerate() {
            let mut candidates: Vec<usize> = term
                .sources
                .iter()
                .copied()
                .filter(
                    |&s| matches!(&sources[s], Source::Coded { levels, .. } if levels.len() > 1),
                )
                .collect();
            candidates.sort_unstable();
            if let Some(&s) = candidates.first() {
                fully_coded = Some((j, s));
                break 'terms;
            }
        }
    }
    let mut columns = Vec::new();
    let mut counts = Vec::with_capacity(terms.len());
    for (j, term) in terms.iter().enumerate() {
        let before = columns.len();
        // The columns of each part, as (name, part).
        let mut parts_columns: Vec<Vec<(String, Part)>> = Vec::new();
        for &s in &term.sources {
            match &sources[s] {
                Source::Numeric { .. } => {
                    parts_columns.push(vec![(keys[s].clone(), Part::Numeric(s))]);
                }
                Source::Coded {
                    levels,
                    contrast,
                    var,
                    ..
                } => {
                    let mut margin = sets[j].clone();
                    margin.remove(&s);
                    let contrasts = fully_coded != Some((j, s))
                        && (margin.is_empty() || sets.contains(&margin));
                    let coded = if contrasts {
                        contrast_columns(var, levels, *contrast)
                    } else {
                        full_columns(var, levels)
                    };
                    if levels.len() == 1 && contrasts {
                        notes.push(format!(
                            "`{var}` has one level, {}, and adds no column",
                            list_levels(levels)
                        ));
                    }
                    parts_columns.push(
                        coded
                            .into_iter()
                            .map(|(name, weights)| (name, Part::Weighted { source: s, weights }))
                            .collect(),
                    );
                }
            }
        }
        // The product of the parts' column lists, the first part varying slowest.
        let mut combos: Vec<(Vec<String>, Vec<usize>)> = vec![(Vec::new(), Vec::new())];
        for part in &parts_columns {
            let mut next = Vec::new();
            for (names, indices) in &combos {
                for (i, (name, _)) in part.iter().enumerate() {
                    let mut names = names.clone();
                    names.push(name.clone());
                    let mut indices = indices.clone();
                    indices.push(i);
                    next.push((names, indices));
                }
            }
            combos = next;
        }
        for (names, indices) in combos {
            let parts = indices
                .iter()
                .enumerate()
                .map(|(p, &i)| match &parts_columns[p][i].1 {
                    Part::Numeric(s) => Part::Numeric(*s),
                    Part::Weighted { source, weights } => Part::Weighted {
                        source: *source,
                        weights: weights.clone(),
                    },
                })
                .collect();
            columns.push(DesignColumn {
                name: names.join(":"),
                parts,
            });
        }
        counts.push(columns.len() - before);
    }
    (columns, counts)
}

/// The variables of `table` a formula names, the outcome's among them, each once.
pub fn formula_variables(formula: &Formula, table: &Table) -> Vec<String> {
    fn of_expr(expr: &ColumnExpr, out: &mut Vec<String>) {
        match expr {
            ColumnExpr::Var(name) => {
                if !out.contains(name) {
                    out.push(name.clone());
                }
            }
            ColumnExpr::List(items) => items.iter().for_each(|item| of_expr(item, out)),
            ColumnExpr::Unary { operand, .. } => of_expr(operand, out),
            ColumnExpr::Binary { lhs, rhs, .. } => {
                of_expr(lhs, out);
                of_expr(rhs, out);
            }
            ColumnExpr::Call { args, rest, .. } => {
                args.iter().flatten().for_each(|arg| of_expr(arg, out));
                rest.iter().for_each(|arg| of_expr(arg, out));
            }
            ColumnExpr::Case(arms) => {
                for arm in arms {
                    arm.condition.iter().for_each(|c| of_expr(c, out));
                    of_expr(&arm.value, out);
                }
            }
            ColumnExpr::Int(_)
            | ColumnExpr::Float(_)
            | ColumnExpr::Str(_)
            | ColumnExpr::Bool(_)
            | ColumnExpr::Na
            | ColumnExpr::Word(_)
            | ColumnExpr::Type(_) => {}
        }
    }
    fn of_term(term: &Term, table: &Table, out: &mut Vec<String>) {
        match &term.kind {
            TermKind::Var(name) => of_expr(&ColumnExpr::Var(name.clone()), out),
            TermKind::Range(first, last, less) => {
                if let (Some(a), Some(b)) = (table.position(first), table.position(last))
                    && a <= b
                {
                    for name in &table.names()[a..=b] {
                        if !less.contains(name) {
                            of_expr(&ColumnExpr::Var(name.clone()), out);
                        }
                    }
                }
            }
            TermKind::Interaction(parts) | TermKind::Product(parts) => {
                parts.iter().for_each(|part| of_term(part, table, out));
            }
            TermKind::Expr(expr) => of_expr(expr, out),
        }
    }
    let mut out = Vec::new();
    if let Some(outcome) = &formula.outcome {
        of_term(outcome, table, &mut out);
    }
    for term in &formula.terms {
        of_term(term, table, &mut out);
    }
    out
}

/// `an Int`, `a Float`.
fn article(type_name: &str) -> String {
    if type_name.starts_with(['A', 'E', 'I', 'O', 'U']) {
        format!("an {type_name}")
    } else {
        format!("a {type_name}")
    }
}

/// Up to ten row numbers, then the count of the rest.
fn list_rows(rows: &[usize]) -> String {
    let listed = rows
        .iter()
        .take(10)
        .map(|r| count(*r as u64))
        .collect::<Vec<_>>()
        .join(", ");
    if rows.len() > 10 {
        format!("{listed} and {} more", count((rows.len() - 10) as u64))
    } else {
        listed
    }
}

fn numeric(values: Vec<Option<f64>>) -> Source {
    let na: Vec<bool> = values.iter().map(Option::is_none).collect();
    Source::Numeric {
        values: values.into_iter().map(|v| v.unwrap_or(0.0)).collect(),
        na,
    }
}

/// Every interaction of the units up to `order`: the units themselves, then the pairs, then the
/// triples, in order, as R expands `a * b * c`. The walk through the combinations of each size
/// runs exactly as many times as there are combinations, so that no fault in the stepping can
/// make it run on without end.
fn interactions_up_to(units: &[Vec<usize>], order: usize, out: &mut Vec<ExpandedTerm>) {
    let m = units.len();
    for size in 1..=order.min(m) {
        let mut chosen: Vec<usize> = (0..size).collect();
        for _ in 0..combinations(m, size) {
            let sources: Vec<usize> = chosen
                .iter()
                .flat_map(|&u| units[u].iter().copied())
                .collect();
            out.push(ExpandedTerm { sources });
            next_combination(&mut chosen, m);
        }
    }
}

/// The number of combinations of `size` of `m`, for `size` at most `m`: each step multiplies the
/// count so far by `(m - i) / (i + 1)`, which leaves a whole number, and a count too large for
/// the machine saturates rather than wrapping round.
fn combinations(m: usize, size: usize) -> usize {
    (0..size).fold(1, |count, i| count.saturating_mul(m - i) / (i + 1))
}

/// Advances `chosen` to the next combination of `chosen.len()` of `m` in lexicographic order, and
/// leaves it as it is after the last.
fn next_combination(chosen: &mut [usize], m: usize) {
    let size = chosen.len();
    let mut i = size;
    while i > 0 {
        i -= 1;
        if chosen[i] < m - size + i {
            chosen[i] += 1;
            for j in i + 1..size {
                chosen[j] = chosen[j - 1] + 1;
            }
            return;
        }
    }
}

/// A level inside a term name: quoted when it holds `=`, `:` or `+`, so that it cannot read as
/// an interaction (section 7.2, "Term names").
fn level_name(level: &str) -> String {
    if level.contains(['=', ':', '+']) {
        format!("\"{}\"", level.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        level.to_string()
    }
}

/// The K − 1 columns of a category coded by its contrast (section 4.2; R's `contr.*`): each
/// column's name and the weight of every level.
fn contrast_columns(var: &str, levels: &[String], contrast: Contrast) -> Vec<(String, Vec<f64>)> {
    let k = levels.len();
    let named = |level: &str| format!("{var}={}", level_name(level));
    match contrast {
        // The base, the first level, has no column; a level's column is 1 at that level.
        Contrast::Treatment => (1..k)
            .map(|l| {
                let mut w = vec![0.0; k];
                w[l] = 1.0;
                (named(&levels[l]), w)
            })
            .collect(),
        // Deviations from the mean: a level's column is 1 at that level and −1 at the base.
        Contrast::Sum => (1..k)
            .map(|l| {
                let mut w = vec![0.0; k];
                w[l] = 1.0;
                w[0] = -1.0;
                (named(&levels[l]), w)
            })
            .collect(),
        // Each level against the mean of those before it: −1 for the levels before, j at the
        // level, 0 after.
        Contrast::Helmert => (1..k)
            .map(|j| {
                let mut w = vec![0.0; k];
                for i in w.iter_mut().take(j) {
                    *i = -1.0;
                }
                w[j] = j as f64;
                (named(&levels[j]), w)
            })
            .collect(),
        // Orthonormal polynomial trends over the levels' positions.
        Contrast::Poly => {
            let polynomials = orthonormal_polynomials(k);
            polynomials
                .into_iter()
                .enumerate()
                .map(|(d, w)| {
                    let degree = d + 1;
                    let name = match degree {
                        1 => "linear".to_string(),
                        2 => "quadratic".to_string(),
                        3 => "cubic".to_string(),
                        n => format!("degree{n}"),
                    };
                    (format!("{var}={name}"), w)
                })
                .collect()
        }
    }
}

/// Every level's indicator column (full coding).
fn full_columns(var: &str, levels: &[String]) -> Vec<(String, Vec<f64>)> {
    let k = levels.len();
    (0..k)
        .map(|l| {
            let mut w = vec![0.0; k];
            w[l] = 1.0;
            (format!("{var}={}", level_name(&levels[l])), w)
        })
        .collect()
}

/// The orthonormal polynomials of degree 1 to K − 1 over the positions 1..K, as R's
/// `contr.poly` gives them: the powers of the centred and scaled positions, orthogonalised
/// against the lower degrees twice (classical Gram–Schmidt with reorthogonalisation, in a fixed
/// order) and scaled to unit norm, so that each has a positive leading coefficient and the signs
/// are R's. Pure IEEE arithmetic in a fixed order, so the same bits on every target.
pub fn orthonormal_polynomials(k: usize) -> Vec<Vec<f64>> {
    if k < 2 {
        return Vec::new();
    }
    let mean = (k as f64 + 1.0) / 2.0;
    let scale = (k as f64 - 1.0) / 2.0;
    let x: Vec<f64> = (1..=k).map(|i| (i as f64 - mean) / scale).collect();
    let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(p, q)| p * q).sum::<f64>();
    let mut basis: Vec<Vec<f64>> = vec![vec![1.0 / (k as f64).sqrt(); k]];
    let mut out = Vec::with_capacity(k - 1);
    for degree in 1..k {
        let mut v: Vec<f64> = x
            .iter()
            .map(|xi| zeff_numeric::powi(*xi, degree as i32))
            .collect();
        for _ in 0..2 {
            for q in &basis {
                let c = dot(&v, q);
                for (vi, qi) in v.iter_mut().zip(q) {
                    *vi -= c * qi;
                }
            }
        }
        let norm = dot(&v, &v).sqrt();
        let q: Vec<f64> = v.iter().map(|vi| vi / norm).collect();
        out.push(q.clone());
        basis.push(q);
    }
    out
}

/// The items of the list an `interact` term was written with, each as the script has it
/// (Language Reference, section 7.2; open decision #449): the text between the first `[` of
/// the term and the `]` that closes it, parted at the commas that stand in no bracket, text or
/// backticked name. A comma after the last item is no item. `None` where the term's text holds
/// no such list.
pub fn items_as_written(term: &str) -> Option<Vec<String>> {
    let mut items: Vec<String> = Vec::new();
    // Where the item being read begins, once the list has opened, and the brackets open in it.
    let mut start: Option<usize> = None;
    let mut depth = 0usize;
    let mut chars = term.char_indices();
    while let Some((at, c)) = chars.next() {
        match (c, start) {
            // A text runs to its closing quote, a backslash taking the character after it.
            ('"', _) => {
                while let Some((_, inside)) = chars.next() {
                    match inside {
                        '\\' => {
                            chars.next();
                        }
                        '"' => break,
                        _ => {}
                    }
                }
            }
            // A name in backticks runs to the next backtick.
            ('`', _) => {
                for (_, inside) in chars.by_ref() {
                    if inside == '`' {
                        break;
                    }
                }
            }
            ('[', None) => start = Some(at + 1),
            ('(' | '[' | '{', Some(_)) => depth += 1,
            (')' | ']' | '}', Some(_)) if depth > 0 => depth -= 1,
            (']', Some(from)) => {
                let last = term[from..at].trim();
                if !last.is_empty() {
                    items.push(last.to_string());
                }
                return Some(items);
            }
            (',', Some(from)) if depth == 0 => {
                items.push(term[from..at].trim().to_string());
                start = Some(at + 1);
            }
            _ => {}
        }
    }
    None
}

/// An expression's written form when the term text is not at hand: an item of `interact` whose
/// term's text holds no list to read it from.
fn column_expr_text(expr: &ColumnExpr) -> String {
    match expr {
        ColumnExpr::Var(name) => name.clone(),
        ColumnExpr::Int(i) => i.to_string(),
        // The text names a term, so the number has every digit: the printed form would give
        // two constants that differ past the seventh digit one name.
        ColumnExpr::Float(x) => zeff_core::types::float_text(*x),
        ColumnExpr::Str(s) => format!("\"{s}\""),
        ColumnExpr::Bool(b) => b.to_string(),
        ColumnExpr::Na => "NA".to_string(),
        ColumnExpr::Word(w) | ColumnExpr::Type(w) => w.clone(),
        ColumnExpr::Case(_) => "case { ... }".to_string(),
        ColumnExpr::List(items) => format!(
            "[{}]",
            items
                .iter()
                .map(column_expr_text)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        ColumnExpr::Unary { negate, operand } => {
            format!(
                "{}{}",
                if *negate { "-" } else { "!" },
                column_expr_text(operand)
            )
        }
        ColumnExpr::Binary { op, lhs, rhs } => match op {
            Op::Pow => format!("{}^{}", column_expr_text(lhs), column_expr_text(rhs)),
            _ => format!(
                "{} {} {}",
                column_expr_text(lhs),
                op.symbol(),
                column_expr_text(rhs)
            ),
        },
        ColumnExpr::Call { name, args, .. } => format!(
            "{name}({})",
            args.iter()
                .flatten()
                .map(column_expr_text)
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}
