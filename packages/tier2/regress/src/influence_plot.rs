//! `fit.influence_plot()` (catalogue row 630; Language Reference, section 7.6, "Result
//! plots"; open decisions #120 and #218, the first move; release 0.10.0, step 35): the rows of
//! a fit by how far each can move it. The externally studentized residual of each row against
//! its leverage, the point's area in proportion to Cook's distance, with the lines a reader
//! judges by (a residual of two in size, a leverage of twice and three times its mean) and
//! the number of the row on the few that stand out.
//!
//! It is the fourth of the plots R's `plot.lm` draws of a fit and the figure of
//! `car::influencePlot`, whose rule names the rows: the two largest studentized residuals in
//! size, the two largest distances and the two largest leverages, taken together.
//!
//! For a regression by least squares the numbers are those of `influence`. For a `glm` they
//! are R's for a binomial model, as R 4.6.0 computes them (`rstudent`, `cooks.distance`):
//! with `p` the Pearson residual and `h` the leverage, the residual drawn is the
//! standardized Pearson residual `p / √(1 − h)`, which is what `rstudent` gives for a family
//! whose dispersion is not estimated, and the distance is `(p / (1 − h))² h / k`, with `k`
//! the number of coefficients. The home of the function is this package for both kinds of fit
//! (the ruling of step 35): it calls nothing of `glm`, the numbers of a likelihood fit coming
//! from the fit itself through `results`.

use crate::diagnostics::measures;
use std::rc::Rc;
use zeff_columns::{Column, Table};
use zeff_core::runtime::{Args, CallContext, Fail, fail};
use zeff_core::value::{Fit, Frame, Value};
use zeff_diagnostics::Diagnostic;
use zeff_plot::grammar::plot;
use zeff_plot::shorthands::{NONE, call};
use zeff_plot::{marks, scales};
use zeff_results::likelihood::ResidualKind;

/// The variables of the frame the plot draws.
pub const LEVERAGE: &str = "leverage";
pub const STUDENTIZED: &str = "studentized";
pub const COOKS: &str = "cooks_distance";
pub const ROW: &str = "row";

/// How many rows each of the three measures names.
pub const NAMED: usize = 2;

/// The influence of the rows of a fit that have one, in the order of the frame.
#[derive(Debug, Clone, PartialEq)]
pub struct Influence {
    /// The row of the fitted frame, counted from nought.
    pub row: Vec<usize>,
    pub leverage: Vec<f64>,
    pub studentized: Vec<f64>,
    pub cooks: Vec<f64>,
    /// What the residual drawn is called: studentized for least squares, the standardized
    /// Pearson residual for a model fitted by likelihood.
    pub residual_name: &'static str,
    /// The parameters of the model: its coefficients and the levels of an absorbed effect.
    pub parameters: f64,
    /// The observations: the rows used, or under frequency weights the sum of the weights.
    pub observations: f64,
}

impl Influence {
    /// The two leverages the plot marks: twice and three times the mean leverage, `k / n`.
    pub fn cutoffs(&self) -> (f64, f64) {
        let mean = self.parameters / self.observations;
        (2.0 * mean, 3.0 * mean)
    }

    /// The rows the plot names, as places in these vectors, in rising order: the `NAMED`
    /// largest studentized residuals in size, the `NAMED` largest distances and the `NAMED`
    /// largest leverages, taken together; of rows that tie, the one that comes first in the
    /// frame. The rule of `car::influencePlot`.
    pub fn named(&self) -> Vec<usize> {
        let top = |values: &dyn Fn(usize) -> f64| -> Vec<usize> {
            let mut order: Vec<usize> = (0..self.row.len()).collect();
            order.sort_by(|a, b| values(*b).total_cmp(&values(*a)).then(a.cmp(b)));
            order.truncate(NAMED);
            order
        };
        let mut all = top(&|at| self.studentized[at].abs());
        all.extend(top(&|at| self.cooks[at]));
        all.extend(top(&|at| self.leverage[at]));
        all.sort_unstable();
        all.dedup();
        all
    }

    /// What is written at the rows named: for each place where a name stands, the place of
    /// its first row and the numbers of its rows as the script counts them, from one. Rows
    /// whose points fall on one another (the same regressors and the same outcome) share
    /// one name, `171, 172`, since two written on one spot could not be read.
    pub fn labels(&self) -> Vec<(usize, String)> {
        let mut labels: Vec<(usize, String)> = Vec::new();
        for place in self.named() {
            let number = (self.row[place] + 1).to_string();
            let together = labels.iter_mut().find(|(first, _)| {
                self.leverage[*first] == self.leverage[place]
                    && self.studentized[*first] == self.studentized[place]
            });
            match together {
                Some((_, label)) => {
                    label.push_str(", ");
                    label.push_str(&number);
                }
                None => labels.push((place, number)),
            }
        }
        labels
    }
}

/// The influence of the rows of `fit`. A row with no studentized residual or no distance (a
/// leverage of one) is left out.
pub fn influence_of(fit: &Fit) -> Result<Influence, String> {
    let n = fit.rows.len();
    // The rows in the order of the frame: a fit with a fixed effect keeps its own.
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|at| fit.rows[*at]);
    let (parameters, each): (f64, Vec<(usize, f64, f64, f64)>) = match &fit.likelihood {
        None => {
            let found = measures(fit);
            (
                (fit.terms.len() + fit.absorbed_parameters) as f64,
                order
                    .iter()
                    .map(|at| {
                        let (h, cooks, studentized) = found[*at];
                        (fit.rows[*at], h, studentized, cooks)
                    })
                    .collect(),
            )
        }
        Some(_) => {
            // The parts are in the order of the frame already.
            let pearson = zeff_plot::residuals::parts(fit, Some(ResidualKind::Pearson))?;
            let k = fit.terms.len() as f64;
            (
                k,
                order
                    .iter()
                    .enumerate()
                    .map(|(place, at)| {
                        let h = pearson.leverage[place];
                        let p = pearson.residual[place];
                        let rest = 1.0 - h;
                        if rest <= 10.0 * f64::EPSILON {
                            return (fit.rows[*at], h, f64::NAN, f64::NAN);
                        }
                        let cooks = (p / rest) * (p / rest) * h / k;
                        (fit.rows[*at], h, pearson.standardized[place], cooks)
                    })
                    .collect(),
            )
        }
    };
    let kept: Vec<&(usize, f64, f64, f64)> = each
        .iter()
        .filter(|(_, h, studentized, cooks)| {
            h.is_finite() && studentized.is_finite() && cooks.is_finite()
        })
        .collect();
    Ok(Influence {
        row: kept.iter().map(|m| m.0).collect(),
        leverage: kept.iter().map(|m| m.1).collect(),
        studentized: kept.iter().map(|m| m.2).collect(),
        cooks: kept.iter().map(|m| m.3).collect(),
        residual_name: if fit.likelihood.is_some() {
            "standardized Pearson residuals"
        } else {
            "studentized residuals"
        },
        parameters,
        observations: fit.n as f64,
    })
}

fn var(name: &str) -> (Option<Value>, Option<zeff_diagnostics::Span>) {
    (Some(Value::Var(name.to_string())), None)
}

fn text(words: &str) -> (Option<Value>, Option<zeff_diagnostics::Span>) {
    (Some(Value::Str(words.to_string())), None)
}

fn number(value: f64) -> (Option<Value>, Option<zeff_diagnostics::Span>) {
    (Some(Value::Float(value)), None)
}

/// A frame of the measures at `places`, with what is written for each as `row`: the number
/// of the row as the script counts rows, from one, where `names` gives none.
fn frame_of(found: &Influence, places: &[usize], names: Option<Vec<String>>) -> Option<Frame> {
    let floats = |values: &[f64]| Column::floats(places.iter().map(|at| Some(values[*at]))).0;
    let row = match names {
        Some(names) => {
            let codes: Vec<Option<i32>> = (0..names.len()).map(|code| Some(code as i32)).collect();
            Column::categories(names, codes).ok()?
        }
        None => Column::ints(places.iter().map(|at| Some(found.row[*at] as i64 + 1))),
    };
    let table = Table::new(vec![
        (LEVERAGE.to_string(), floats(&found.leverage)),
        (STUDENTIZED.to_string(), floats(&found.studentized)),
        (COOKS.to_string(), floats(&found.cooks)),
        (ROW.to_string(), row),
    ])
    .ok()?;
    Some(Frame {
        table: Rc::new(table),
        name: None,
    })
}

/// `fit.influence_plot()`.
pub fn influence_plot(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    let fit: Rc<Fit> = match args.get(0) {
        Some(Value::Fit(fit)) => Rc::clone(fit),
        other => {
            return Err(fail(
                Diagnostic::error(
                    "Z0401",
                    format!(
                        "`influence_plot` draws the influence of the rows of a fitted model, and this is {}",
                        other.map_or("nothing".to_string(), Value::type_word)
                    ),
                )
                .in_file(ctx.script)
                .primary(ctx.span_of(0), "no rows to weigh")
                .help("call it on a fit: `wages.reg(log(wage) ~ educ).influence_plot()`"),
            ));
        }
    };
    // The leverage of a fit with several fixed effects waits, as it does for `influence`.
    if fit.effects.len() > 1 || fit.leverage.len() != fit.rows.len() {
        return Err(fail(
            Diagnostic::error(
                "Z0304",
                "`influence_plot` on a fit with several fixed effects is not available in this release",
            )
            .in_file(ctx.script)
            .primary(ctx.span_of(0), "a fit with several effects in `fe:`")
            .help("with one effect in `fe:` the plot is drawn. Under several effects the leverage, Cook's distance and studentized residuals arrive with release 1.1"),
        ));
    }
    let internal = |ctx: &CallContext<'_>, why: &str| {
        fail(
            Diagnostic::error(
                "Z9001",
                format!("internal error: this is a bug in Zeff, not in your script (the influence plot: {why})"),
            )
            .in_file(ctx.script)
            .primary(ctx.callee_span, "the call that failed"),
        )
    };
    let found = influence_of(&fit).map_err(|why| internal(ctx, &why))?;
    if found.row.is_empty() {
        // Three ways to have nothing to draw: too few rows to estimate the error without one,
        // a fit that is essentially perfect, whose residuals are rounding (open decision
        // #375), and residuals that are all nought.
        let (message, help) = if fit.df_residual <= 1 {
            (
                "no row of this fit has a studentized residual: the fit leaves no residual degrees of freedom to estimate the error without a row",
                "the plot needs at least two more rows than the model has coefficients",
            )
        } else if zeff_results::summary::essentially_perfect(&fit) {
            (
                "no row of this fit has a studentized residual: the fit is essentially perfect, so its residuals are rounding and nothing more",
                "a fit that passes through every row has no row that moves it. `fit.influence()` gives the leverages",
            )
        } else {
            (
                "no row of this fit has a studentized residual: its residuals are all nought, so there is no error to scale them by",
                "a fit that passes through every row has no row that moves it. `fit.influence()` gives the leverages",
            )
        };
        return Err(fail(
            Diagnostic::error("Z0401", message)
                .in_file(ctx.script)
                .primary(ctx.span_of(0), "a fit with nothing to weigh")
                .help(help),
        ));
    }
    let all: Vec<usize> = (0..found.row.len()).collect();
    let points = frame_of(&found, &all, None).ok_or_else(|| internal(ctx, "its frame"))?;
    let (places, names): (Vec<usize>, Vec<String>) = found.labels().into_iter().unzip();
    let named =
        frame_of(&found, &places, Some(names)).ok_or_else(|| internal(ctx, "its labels"))?;
    let at = ctx.arg_spans.first().copied().flatten();
    // Leverage across, the studentized residual up, the area of a point its distance.
    let mut drawn = call(
        ctx,
        plot,
        vec![
            (Some(Value::Frame(points)), at),
            var(LEVERAGE),
            var(STUDENTIZED),
            NONE,
            NONE,
            var(COOKS),
        ],
    )?;
    // The lines to judge by, under the points: no residual, a residual of two in size, and a
    // leverage of twice and of three times the mean.
    for level in [0.0, -2.0, 2.0] {
        drawn = call(
            ctx,
            marks::hline,
            vec![(Some(drawn), None), NONE, number(level)],
        )?;
    }
    // An upright line beyond the largest leverage, where no row is, is left out: the axis
    // is not stretched to reach it.
    let reach = found
        .leverage
        .iter()
        .fold(f64::NEG_INFINITY, |hi, h| hi.max(*h));
    let (twice, thrice) = found.cutoffs();
    for level in [twice, thrice] {
        if level > reach {
            continue;
        }
        drawn = call(
            ctx,
            marks::vline,
            vec![(Some(drawn), None), NONE, number(level)],
        )?;
    }
    // A few hundred rows are drawn as the grammar sizes them; thousands with smaller and
    // fainter points, so that the many rows of no influence do not hide the few that have it.
    let rows = found.row.len();
    let (largest, alpha) = match rows {
        0..=300 => (None, 0.5),
        301..=3_000 => (Some(12.0), 0.35),
        _ => (Some(9.0), 0.2),
    };
    drawn = call(
        ctx,
        marks::points,
        vec![
            (Some(drawn), None),
            NONE,
            NONE,
            NONE,
            NONE,
            NONE,
            NONE,
            number(alpha),
        ],
    )?;
    if let Some(largest) = largest {
        drawn = call(
            ctx,
            scales::scale,
            vec![
                (Some(drawn), None),
                NONE,
                NONE,
                (Some(Value::List(vec![Value::Float(largest)])), None),
            ],
        )?;
    }
    // The number of each row that stands out, above its point.
    drawn = call(
        ctx,
        marks::text,
        vec![
            (Some(drawn), None),
            (Some(Value::Frame(named)), None),
            NONE,
            NONE,
            var(ROW),
            NONE,
            NONE,
            (
                Some(Value::List(vec![Value::Float(0.0), Value::Float(10.0)])),
                None,
            ),
        ],
    )?;
    // Room for the numbers of the rows at the edges: the axes reach a little beyond the
    // points, further at the right and at the top, where a number is written.
    let ends = |values: &[f64], also: &[f64]| {
        values
            .iter()
            .chain(also)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
                (lo.min(*v), hi.max(*v))
            })
    };
    let room = |(lo, hi): (f64, f64), below: f64, above: f64| {
        let span = if hi > lo { hi - lo } else { 1.0 };
        Value::List(vec![
            Value::Float(lo - below * span),
            Value::Float(hi + above * span),
        ])
    };
    let across = room(ends(&found.leverage, &[]), 0.04, 0.12);
    let up = room(ends(&found.studentized, &[-2.0, 2.0]), 0.06, 0.12);
    drawn = call(
        ctx,
        scales::scale_x,
        vec![(Some(drawn), None), NONE, (Some(across), None)],
    )?;
    drawn = call(
        ctx,
        scales::scale_y,
        vec![(Some(drawn), None), NONE, (Some(up), None)],
    )?;
    call(
        ctx,
        scales::labels,
        vec![
            (Some(drawn), None),
            NONE,
            NONE,
            text("leverage"),
            text(found.residual_name),
            NONE,
            NONE,
            NONE,
            text("Cook's distance"),
        ],
    )
}
