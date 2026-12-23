//! `fit.residual_plot(kind:, bins:, type:)` (catalogue row 624; Language Reference, section
//! 7.6, "Result plots"; open decisions #120 and #218, the first move; release 0.10.0, step
//! 34): the plots a statistician asks of a fit before believing it. The residuals against the
//! fitted values, the normal Q–Q plot of the standardized residuals, the scale–location
//! plot, the histogram of the residuals, and for a binary model the binned residuals with
//! bands of two standard errors.
//!
//! Each is built from the fit's own numbers with the layers of the grammar, as `coef_plot`
//! is, so that it can be given a title, a theme and a size and exported like any plot. The
//! quantities are those of R's `plot.lm`: the residual, the fitted value (for a `glm` the
//! linear predictor), the standardized residual `e √w / (s √(1 − h))` with `h` the leverage
//! (for a `glm`, the deviance or the Pearson residual over `√(1 − h)`), and its square root
//! in absolute value; the binned form is that of Gelman and Hill (2007), in bins of as many
//! rows as can be along the fitted probability.

use crate::grammar::{internal, plot};
use crate::shorthands::{NONE, call};
use crate::{marks, scales, shorthands};
use std::rc::Rc;
use zeff_columns::{Column, Table};
use zeff_core::runtime::{Args, CallContext, Fail, fail};
use zeff_core::value::{Distribution, Fit, Frame, Value};
use zeff_diagnostics::Diagnostic;
use zeff_results::likelihood::{Binomial, Link, ResidualKind};

const FIT: usize = 0;
const KIND: usize = 1;
const BINS: usize = 2;
const TYPE: usize = 3;

/// The variables of the frames the plots draw.
pub const FITTED: &str = "fitted";
pub const RESIDUAL: &str = "residual";
pub const STANDARDIZED: &str = "standardized";
pub const ROOT: &str = "root";
pub const LOW: &str = "low";
pub const HIGH: &str = "high";
pub const THEORETICAL: &str = "theoretical";
pub const PANEL: &str = "panel";
pub const X: &str = "x";
pub const Y: &str = "y";

/// The most observations a plot draws one by one where a fit's frequency weights make each
/// row stand for several.
pub const MOST_DRAWN: usize = 5_000_000;

/// The panels of `kind: all`, in their order.
pub const PANELS: [&str; 3] = ["residuals against fitted", "normal Q–Q", "scale–location"];

/// What the plots are drawn from: for each row the fit used, its fitted value, its residual
/// and its standardized residual; for a binary model, the fitted probability and the outcome
/// less it.
pub struct Parts {
    pub fitted: Vec<f64>,
    pub residual: Vec<f64>,
    pub standardized: Vec<f64>,
    /// The leverage of each row; under frequency weights, of one of the observations the
    /// row stands for.
    pub leverage: Vec<f64>,
    /// The fitted probability and the response residual of a binary model.
    pub binary: Option<(Vec<f64>, Vec<f64>)>,
    /// How many observations each row stands for, under frequency weights: the plots draw a
    /// row of weight three as three points, as the rows written out would be.
    pub copies: Option<Vec<usize>>,
    /// How much each row counts in a bin of the binned residuals.
    pub count: Vec<f64>,
    /// How the axes are named: the fitted values, the residuals, the standardized ones.
    pub names: (&'static str, String, String),
}

impl Parts {
    /// The parts with the rows in the order of the frame. A fit keeps its rows in an order
    /// of its own (those of one level of a fixed effect together); the plots draw them in
    /// the frame's, so that the frame behind a plot reads as the fitted frame does.
    fn in_frame_order(mut self, fit: &Fit) -> Parts {
        let n = self.residual.len();
        if fit.rows.len() != n || fit.rows.windows(2).all(|pair| pair[0] < pair[1]) {
            return self;
        }
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by_key(|row| fit.rows[*row]);
        let floats = |values: &[f64]| order.iter().map(|row| values[*row]).collect::<Vec<f64>>();
        self.fitted = floats(&self.fitted);
        self.residual = floats(&self.residual);
        self.standardized = floats(&self.standardized);
        self.leverage = floats(&self.leverage);
        self.count = floats(&self.count);
        self.binary = self
            .binary
            .map(|(probability, response)| (floats(&probability), floats(&response)));
        self.copies = self
            .copies
            .map(|copies| order.iter().map(|row| copies[*row]).collect());
        self
    }

    /// `values`, one for each row of the fit, with each row's value as many times as the row
    /// stands for observations.
    pub fn written_out(&self, values: &[f64]) -> Vec<f64> {
        match &self.copies {
            Some(copies) => values
                .iter()
                .zip(copies)
                .flat_map(|(value, times)| std::iter::repeat_n(*value, *times))
                .collect(),
            None => values.to_vec(),
        }
    }
}

/// The parts of a fit, with the residuals of the kind asked for: a regression by least
/// squares has one kind; a `glm` draws its deviance residuals unless `kind` says otherwise.
///
/// Under analytic and sampling weights the residuals are weighted as R's are for a weighted
/// fit: `e √w` in the standardized residual of least squares, and the prior weight in the
/// Pearson and deviance residuals of a `glm`. Under frequency weights a row stands for `w`
/// observations, each with the leverage `h / w` and the residual of one observation, as the
/// influence measures have them and as R computes them on the rows written out.
///
/// A fit that is essentially perfect has no standardized residual in any row (open decision
/// #375): its residuals and its residual standard error are rounding, and so is their ratio.
/// Its residuals stand as they are.
pub fn parts(fit: &Fit, kind: Option<ResidualKind>) -> Result<Parts, String> {
    let n = fit.residuals.len();
    let frequency = matches!(
        fit.weight_kind,
        Some(zeff_numeric::order::WeightKind::Frequency)
    );
    let copies: Option<Vec<usize>> = match (&fit.weights, frequency) {
        (Some(weights), true) => Some(weights.iter().map(|w| *w as usize).collect()),
        _ => None,
    };
    let leverage = |row: usize| {
        let h = fit.leverage.get(row).copied().unwrap_or(f64::NAN);
        match &copies {
            Some(copies) => h / copies[row] as f64,
            None => h,
        }
    };
    // A leverage within ten rounding units of one is one, as R's `lm.influence` takes it:
    // such a row is fitted exactly, and its residual over nought is no number.
    let over = |value: f64, row: usize| {
        let rest = 1.0 - leverage(row);
        if rest > 10.0 * f64::EPSILON {
            value / rest.sqrt()
        } else {
            f64::NAN
        }
    };
    match &fit.likelihood {
        None => {
            if !matches!(kind, None | Some(ResidualKind::Response)) {
                return Err(format!(
                    "a model fitted by `{}` has one kind of residual, the outcome less the fitted value",
                    fit.method
                ));
            }
            let weight = |row: usize| match (&fit.weights, frequency) {
                (Some(w), false) => w.get(row).copied().unwrap_or(1.0),
                _ => 1.0,
            };
            let perfect = zeff_results::summary::essentially_perfect(fit);
            let standardized = (0..n)
                .map(|row| {
                    if perfect {
                        f64::NAN
                    } else {
                        over(fit.residuals[row] * weight(row).sqrt() / fit.sigma, row)
                    }
                })
                .collect();
            Ok(Parts {
                fitted: fit.fitted.clone(),
                residual: fit.residuals.clone(),
                standardized,
                leverage: (0..n).map(leverage).collect(),
                binary: None,
                copies,
                count: counts(fit),
                names: (
                    "fitted values",
                    "residuals".to_string(),
                    "standardized residuals".to_string(),
                ),
            }
            .in_frame_order(fit))
        }
        Some(likelihood) => {
            let Some(link) = Link::named(&likelihood.link) else {
                return Err(format!("a fit with the link `{}`", likelihood.link));
            };
            let kind = kind.unwrap_or(ResidualKind::Deviance);
            let prior = match (&likelihood.weights, frequency) {
                (Some(weights), false) => weights.clone(),
                _ => vec![1.0; likelihood.outcome.len()],
            };
            let family = Binomial::weighted(likelihood.outcome.clone(), prior, link);
            let of = |kind: ResidualKind| -> Vec<f64> {
                (0..likelihood.eta.len())
                    .map(|row| family.residual(row, likelihood.eta[row], kind))
                    .collect()
            };
            let residual = of(kind);
            let standardized = residual
                .iter()
                .enumerate()
                .map(|(row, r)| over(*r, row))
                .collect();
            let word = match kind {
                ResidualKind::Response => "response",
                ResidualKind::Pearson => "Pearson",
                ResidualKind::Deviance => "deviance",
                ResidualKind::Working => "working",
            };
            Ok(Parts {
                fitted: likelihood.eta.clone(),
                residual,
                standardized,
                leverage: (0..n).map(leverage).collect(),
                binary: Some((
                    likelihood.eta.iter().map(|eta| link.mean(*eta)).collect(),
                    of(ResidualKind::Response),
                )),
                copies,
                count: counts(fit),
                names: (
                    "linear predictor",
                    format!("{word} residuals"),
                    format!("standardized {word} residuals"),
                ),
            }
            .in_frame_order(fit))
        }
    }
}

/// One bin of the binned residuals: the mean of the fitted probabilities of its rows, the
/// mean of their residuals, two standard errors of that mean, and how many rows it counts
/// (the sum of their weights where the fit has them).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bin {
    pub fitted: f64,
    pub residual: f64,
    pub two_se: f64,
    pub n: f64,
}

/// How much each row of a fit counts in a bin: one without weights; its weight where the
/// weights are frequencies, so that a row of weight three is three rows; and for analytic and
/// sampling weights its weight scaled so that the weights sum to the number of rows, the
/// engine's rule for a weighted variance (`zeff_numeric::order::weighted_variance`).
fn counts(fit: &Fit) -> Vec<f64> {
    let n = fit.residuals.len();
    match (&fit.weights, fit.weight_kind) {
        (Some(weights), Some(zeff_numeric::order::WeightKind::Frequency)) => weights.clone(),
        (Some(weights), _) => {
            let total = zeff_numeric::sum(weights);
            weights.iter().map(|w| w * n as f64 / total).collect()
        }
        (None, _) => vec![1.0; n],
    }
}

/// The usual number of bins for rows that count `total` in all: the whole part of its square
/// root from a hundred up, ten below that, and half of it for ten or fewer; never fewer than
/// two. The rule of `arm::binnedplot`.
pub fn usual_bins(total: f64) -> usize {
    let bins = if total >= 100.0 {
        total.sqrt().floor()
    } else if total > 10.0 {
        10.0
    } else {
        (total / 2.0).floor()
    };
    (bins as usize).max(2)
}

/// Gelman and Hill's binned residuals, by the rule of `arm::binnedplot`. With the rows in the
/// order of their fitted probability and counting `count` each (`U` in all), the bins are
/// parted at the probability of the row at which the running count reaches `⌊U k / bins⌋`,
/// for `k` from one to `bins − 1`; a row belongs to the first bin whose upper end is not
/// below its probability, so rows of one probability are never parted and the bins do not
/// depend on the order of the rows. Where many rows share a probability two ends can fall
/// together, and there are then fewer bins than asked for (R stops there, saying the breaks
/// are not unique). Each bin is its two means and two standard errors of the mean residual,
/// `2 s / √n`: `n` the count of the bin and `s²` the sum of the squared distances of its
/// residuals from their mean, each counted as its row is, over `n − 1` (nought for a bin
/// that counts one row or less).
pub fn binned(probability: &[f64], residual: &[f64], count: &[f64], bins: usize) -> Vec<Bin> {
    let rows = probability.len();
    let mut order: Vec<usize> = (0..rows).collect();
    order.sort_by(|a, b| probability[*a].total_cmp(&probability[*b]).then(a.cmp(b)));
    let total = zeff_numeric::sum(count);
    // The upper ends of all the bins but the last.
    let mut ends: Vec<f64> = Vec::with_capacity(bins.saturating_sub(1));
    let (mut at, mut running) = (0, 0.0);
    for k in 1..bins {
        let wanted = (total * k as f64 / bins as f64).floor();
        // A count that is a sum of scaled weights reaches a whole number only to rounding.
        while at < rows && running + count[order[at]] < wanted - 1e-9 * total {
            running += count[order[at]];
            at += 1;
        }
        if at < rows && wanted >= 1.0 {
            ends.push(probability[order[at]]);
        }
    }
    ends.dedup();
    let mut out = Vec::with_capacity(ends.len() + 1);
    let mut start = 0;
    for bin in 0..=ends.len() {
        let mut end = start;
        while end < rows && (bin == ends.len() || probability[order[end]] <= ends[bin]) {
            end += 1;
        }
        if end == start {
            continue;
        }
        let members = &order[start..end];
        let of = |values: &dyn Fn(usize) -> f64| {
            zeff_numeric::sum(&members.iter().map(|r| values(*r)).collect::<Vec<_>>())
        };
        let n = of(&|r| count[r]);
        let fitted = of(&|r| count[r] * probability[r]) / n;
        let centre = of(&|r| count[r] * residual[r]) / n;
        let spread = if n > 1.0 {
            (of(&|r| count[r] * (residual[r] - centre) * (residual[r] - centre)) / (n - 1.0)).sqrt()
        } else {
            0.0
        };
        out.push(Bin {
            fitted,
            residual: centre,
            two_se: 2.0 * spread / n.sqrt(),
            n,
        });
        start = end;
    }
    out
}

/// The 0.975 quantile of the standard normal.
const Z_975: f64 = 1.959_963_984_540_054;

/// The band of a normal Q–Q plot about its line, at the 95% level and point by point: at
/// the quantile `z` of the plotting position `p`, of `n` values, the line more or less
/// 1.96 standard errors of an order statistic of a normal sample,
/// `(slope / φ(z)) √(p (1 − p) / n)`. The envelope of `car::qqPlot` and the pointwise band
/// of `qqplotr` (Fox and Weisberg 2019). `theoretical` is in rising order; the result is the
/// lower and the upper limit at each.
pub fn envelope(theoretical: &[f64], (intercept, slope): (f64, f64)) -> Vec<(f64, f64)> {
    let n = theoretical.len();
    let positions = zeff_stats::qq::positions(n);
    theoretical
        .iter()
        .zip(positions)
        .map(|(z, p)| {
            let density =
                zeff_numeric::maths::exp(-z * z / 2.0) / (2.0 * std::f64::consts::PI).sqrt();
            let error = slope / density * (p * (1.0 - p) / n as f64).sqrt();
            let centre = intercept + slope * z;
            (centre - Z_975 * error, centre + Z_975 * error)
        })
        .collect()
}

/// The quantiles of the standard normal for `standardized`, row by row; the same in rising
/// order; the line through the quartiles; and the band about it.
struct NormalQq {
    theoretical: Vec<f64>,
    rising: Vec<f64>,
    line: Option<(f64, f64)>,
    band: Vec<(f64, f64)>,
}

fn normal_qq(standardized: &[f64]) -> NormalQq {
    let normal = Distribution::Family {
        name: "normal",
        params: vec![("mean", 0.0), ("sd", 1.0)],
    };
    let pairs = zeff_stats::qq::pairs(standardized, &normal);
    let mut rising = pairs.theoretical.clone();
    rising.sort_by(f64::total_cmp);
    let band = pairs
        .line
        .map(|line| envelope(&rising, line))
        .unwrap_or_default();
    NormalQq {
        theoretical: pairs.theoretical,
        rising,
        line: pairs.line,
        band,
    }
}

/// A frame of columns of numbers.
fn frame_of(columns: Vec<(&str, Vec<f64>)>) -> Option<Frame> {
    let table = Table::new(
        columns
            .into_iter()
            .map(|(name, values)| {
                (
                    name.to_string(),
                    Column::floats(values.into_iter().map(Some)).0,
                )
            })
            .collect(),
    )
    .ok()?;
    Some(Frame {
        table: Rc::new(table),
        name: None,
    })
}

fn var(name: &str) -> (Option<Value>, Option<zeff_diagnostics::Span>) {
    (Some(Value::Var(name.to_string())), None)
}

fn text(words: &str) -> (Option<Value>, Option<zeff_diagnostics::Span>) {
    (Some(Value::Str(words.to_string())), None)
}

/// The plot with its two axes named.
fn named(ctx: &mut CallContext<'_>, drawn: Value, x: &str, y: &str) -> Result<Value, Fail> {
    call(
        ctx,
        scales::labels,
        vec![(Some(drawn), None), NONE, NONE, text(x), text(y)],
    )
}

/// The points of a plot of `n` rows: as the grammar draws them for a few hundred rows, and
/// smaller and translucent for more, so that where the rows lie thick shows as darker and a
/// reference line under thousands of points is not hidden.
fn dots(ctx: &mut CallContext<'_>, drawn: Value, n: usize) -> Result<Value, Fail> {
    let (size, alpha) = match n {
        0..=300 => return call(ctx, marks::points, vec![(Some(drawn), None)]),
        301..=3_000 => (3.0, 0.5),
        _ => (2.0, 0.2),
    };
    call(
        ctx,
        marks::points,
        vec![
            (Some(drawn), None),
            NONE,
            NONE,
            NONE,
            NONE,
            (Some(Value::Float(size)), None),
            NONE,
            (Some(Value::Float(alpha)), None),
        ],
    )
}

/// Points of `y` against `x`, and over them a line at nought where `zero` asks for it.
fn scatter(
    ctx: &mut CallContext<'_>,
    frame: Frame,
    (x, y): (&str, &str),
    zero: bool,
) -> Result<Value, Fail> {
    let at = ctx.arg_spans.first().copied().flatten();
    let n = frame.table.rows();
    let mut drawn = call(
        ctx,
        plot,
        vec![(Some(Value::Frame(frame)), at), var(x), var(y)],
    )?;
    drawn = dots(ctx, drawn, n)?;
    if zero {
        drawn = call(
            ctx,
            marks::hline,
            vec![(Some(drawn), None), NONE, (Some(Value::Float(0.0)), None)],
        )?;
    }
    Ok(drawn)
}

/// `fit.residual_plot(kind: all | fitted | qq | scale_location | histogram | binned = all,
/// bins: Int, type: response | pearson | deviance | working)`.
pub fn residual_plot(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    let fit: Rc<Fit> = match args.get(FIT) {
        Some(Value::Fit(fit)) => Rc::clone(fit),
        Some(other) => {
            return Err(fail(
                Diagnostic::error(
                    "Z0401",
                    format!(
                        "`residual_plot` draws the residuals of a fitted model, and this is {}",
                        other.type_word()
                    ),
                )
                .in_file(ctx.script)
                .primary(ctx.span_of(FIT), "no residuals to draw")
                .help("call it on a fit: `wages.reg(log(wage) ~ educ).residual_plot()`"),
            ));
        }
        None => {
            return Err(internal(
                ctx,
                "`residual_plot` reached its body without a fit",
            ));
        }
    };
    let kind = match args.get(KIND) {
        Some(Value::Word(word)) => word.clone(),
        _ => "all".to_string(),
    };
    let asked = match args.get(TYPE) {
        Some(Value::Word(word)) => ResidualKind::named(word),
        _ => None,
    };
    let found = parts(&fit, asked).map_err(|why| {
        fail(
            Diagnostic::error("Z0401", format!("`type:` does not apply: {why}"))
                .in_file(ctx.script)
                .primary(ctx.span_of(TYPE), "not a kind of residual of this fit")
                .help("leave `type:` out. It chooses among the residuals of a `glm`: `deviance`, `pearson`, `response` or `working`"),
        )
    })?;
    let unbuilt =
        |ctx: &CallContext<'_>| internal(ctx, "the frame of the residuals could not be built");
    // Under frequency weights every observation a row stands for is drawn; a fit that
    // stands for more than can be drawn one by one is told so. The binned form counts the
    // rows by their weights and draws its bins, whatever the fit stands for.
    if let Some(copies) = &found.copies {
        let total: usize = copies.iter().sum();
        if total > MOST_DRAWN && kind != "binned" {
            return Err(fail(
                Diagnostic::error(
                    "Z0401",
                    format!(
                        "the fit stands for {} observations under its frequency weights, more than the {} a plot draws one by one",
                        zeff_diagnostics::count(total as u64),
                        zeff_diagnostics::count(MOST_DRAWN as u64)
                    ),
                )
                .in_file(ctx.script)
                .primary(ctx.span_of(FIT), "too many observations to draw each")
                .help("`fit.residuals()` gives the residuals as numbers, a row for each row of the frame. For a model of a 0/1 outcome, `kind: binned` draws bins and takes any number"),
            ));
        }
    }
    // The rows drawn are those whose numbers are finite: a row of leverage one has no
    // standardized residual. A row that stands for several observations is drawn for each.
    let finite = |values: &[&Vec<f64>]| -> Vec<usize> {
        (0..found.residual.len())
            .filter(|row| values.iter().all(|v| v[*row].is_finite()))
            .flat_map(|row| {
                let times = found.copies.as_ref().map_or(1, |copies| copies[row]);
                std::iter::repeat_n(row, times)
            })
            .collect()
    };
    // A fit whose residual standard error is nought, or is no number, has no standardized
    // residual in any row: the plots of them say so and draw nothing empty. Nor has a fit
    // with several fixed effects, whose leverage in the full design this release does not
    // compute (`influence` refuses it for the same reason, with the same code).
    let several_effects = fit.effects.len() > 1 || fit.leverage.len() != fit.residuals.len();
    let none_standardized = |ctx: &CallContext<'_>| {
        if several_effects {
            return fail(
                Diagnostic::error(
                    "Z0304",
                    "the standardized residuals of a fit with several fixed effects are not available in this release",
                )
                .in_file(ctx.script)
                .primary(ctx.span_of(FIT), "a fit with several effects in `fe:`")
                .help("`kind: fitted` and `kind: histogram` draw its residuals as they are. With one effect in `fe:` every kind is drawn. Under several effects the leverage, and with it the standardized residuals, arrive with release 1.1"),
            );
        }
        if zeff_results::summary::essentially_perfect(&fit) {
            return fail(
                Diagnostic::error(
                    "Z0401",
                    "no row of this fit has a standardized residual: the fit is essentially perfect, so its residuals are rounding and nothing more",
                )
                .in_file(ctx.script)
                .primary(ctx.span_of(FIT), "a fit that leaves nothing to standardize")
                .help("`kind: fitted` draws the residuals as they are, against the fitted values"),
            );
        }
        fail(
            Diagnostic::error(
                "Z0401",
                "no row of this fit has a standardized residual: its residual standard error is nought or cannot be computed",
            )
            .in_file(ctx.script)
            .primary(ctx.span_of(FIT), "a fit that leaves nothing to standardize")
            .help("`kind: fitted` draws the residuals as they are, against the fitted values"),
        )
    };
    let pick = |values: &Vec<f64>, rows: &[usize]| -> Vec<f64> {
        rows.iter().map(|r| values[*r]).collect()
    };
    let bins = match args.get(BINS) {
        Some(Value::Int(bins)) => {
            if *bins < 2 {
                return Err(fail(
                    Diagnostic::error(
                        "Z0401",
                        format!("`bins:` is a whole number of 2 or more, but this is {bins}"),
                    )
                    .in_file(ctx.script)
                    .primary(ctx.span_of(BINS), "too few bins")
                    .help("leave `bins:` out for the usual number, or give one: `bins: 20`"),
                ));
            }
            if !matches!(kind.as_str(), "histogram" | "binned") {
                return Err(fail(
                    Diagnostic::error(
                        "Z0401",
                        format!("`bins:` belongs to `kind: histogram` and `kind: binned`, and this is `kind: {kind}`"),
                    )
                    .in_file(ctx.script)
                    .primary(ctx.span_of(BINS), "no bins in this plot")
                    .help("leave `bins:` out, or ask for `kind: histogram` or `kind: binned`"),
                ));
            }
            Some(*bins as usize)
        }
        _ => None,
    };
    let (fitted_name, residual_name, standardized_name) =
        (found.names.0, found.names.1.clone(), found.names.2.clone());
    match kind.as_str() {
        "fitted" => {
            let rows = finite(&[&found.fitted, &found.residual]);
            let frame = frame_of(vec![
                (FITTED, pick(&found.fitted, &rows)),
                (RESIDUAL, pick(&found.residual, &rows)),
            ])
            .ok_or_else(|| unbuilt(ctx))?;
            let drawn = scatter(ctx, frame, (FITTED, RESIDUAL), true)?;
            named(ctx, drawn, fitted_name, &residual_name)
        }
        "qq" => {
            // The band under the points, the points, and the line through the quartiles.
            let rows = finite(&[&found.standardized]);
            if rows.is_empty() {
                return Err(none_standardized(ctx));
            }
            let standardized = pick(&found.standardized, &rows);
            let qq = normal_qq(&standardized);
            let n = rows.len();
            let frame = frame_of(vec![
                (THEORETICAL, qq.theoretical.clone()),
                (STANDARDIZED, standardized),
            ])
            .ok_or_else(|| unbuilt(ctx))?;
            let at = ctx.arg_spans.first().copied().flatten();
            let mut drawn = call(
                ctx,
                plot,
                vec![
                    (Some(Value::Frame(frame)), at),
                    var(THEORETICAL),
                    var(STANDARDIZED),
                ],
            )?;
            if let Some((intercept, slope)) = qq.line {
                let band = frame_of(vec![
                    (THEORETICAL, qq.rising.clone()),
                    (LOW, qq.band.iter().map(|b| b.0).collect()),
                    (HIGH, qq.band.iter().map(|b| b.1).collect()),
                ])
                .ok_or_else(|| unbuilt(ctx))?;
                drawn = call(
                    ctx,
                    marks::ribbon,
                    vec![
                        (Some(drawn), None),
                        (Some(Value::Frame(band)), None),
                        NONE,
                        var(LOW),
                        var(HIGH),
                    ],
                )?;
                drawn = dots(ctx, drawn, n)?;
                let (low, high) = (qq.rising[0], qq.rising[n - 1]);
                let line = frame_of(vec![
                    (THEORETICAL, vec![low, high]),
                    (
                        STANDARDIZED,
                        vec![intercept + slope * low, intercept + slope * high],
                    ),
                ])
                .ok_or_else(|| unbuilt(ctx))?;
                drawn = call(
                    ctx,
                    marks::lines,
                    vec![(Some(drawn), None), (Some(Value::Frame(line)), None)],
                )?;
            } else {
                drawn = dots(ctx, drawn, n)?;
            }
            named(
                ctx,
                drawn,
                "quantiles of the standard normal",
                &standardized_name,
            )
        }
        "scale_location" => {
            let rows = finite(&[&found.fitted, &found.standardized]);
            if rows.is_empty() {
                return Err(none_standardized(ctx));
            }
            let root: Vec<f64> = pick(&found.standardized, &rows)
                .iter()
                .map(|s| s.abs().sqrt())
                .collect();
            let frame = frame_of(vec![(FITTED, pick(&found.fitted, &rows)), (ROOT, root)])
                .ok_or_else(|| unbuilt(ctx))?;
            let drawn = scatter(ctx, frame, (FITTED, ROOT), false)?;
            named(ctx, drawn, fitted_name, &format!("√|{standardized_name}|"))
        }
        "histogram" => {
            let rows = finite(&[&found.residual]);
            let frame = frame_of(vec![(RESIDUAL, pick(&found.residual, &rows))])
                .ok_or_else(|| unbuilt(ctx))?;
            let at = ctx.arg_spans.first().copied().flatten();
            let drawn = call(
                ctx,
                shorthands::histogram,
                vec![
                    (Some(Value::Frame(frame)), at),
                    var(RESIDUAL),
                    match bins {
                        Some(bins) => (Some(Value::Int(bins as i64)), None),
                        None => NONE,
                    },
                ],
            )?;
            call(
                ctx,
                scales::labels,
                vec![(Some(drawn), None), NONE, NONE, text(&residual_name)],
            )
        }
        "binned" => {
            let Some((probability, response)) = &found.binary else {
                return Err(fail(
                    Diagnostic::error(
                        "Z0401",
                        format!(
                            "`kind: binned` is for a model of a 0/1 outcome, and this fit is by `{}`",
                            fit.method
                        ),
                    )
                    .in_file(ctx.script)
                    .primary(ctx.span_of(KIND), "no binned residuals for this fit")
                    .help("for a regression by least squares, `kind: fitted` draws the residuals against the fitted values"),
                ));
            };
            let n = probability.len();
            let count = &found.count;
            let bins = bins.unwrap_or_else(|| usual_bins(zeff_numeric::sum(count)).min(n.max(2)));
            if bins > n {
                return Err(fail(
                    Diagnostic::error(
                        "Z0401",
                        format!(
                            "`bins: {bins}` is more than the {} rows the fit used",
                            zeff_diagnostics::count(n as u64)
                        ),
                    )
                    .in_file(ctx.script)
                    .primary(ctx.span_of(BINS), "more bins than rows")
                    .help("give fewer bins, or leave `bins:` out"),
                ));
            }
            let found_bins = binned(probability, response, count, bins);
            let frame = frame_of(vec![
                (FITTED, found_bins.iter().map(|b| b.fitted).collect()),
                (RESIDUAL, found_bins.iter().map(|b| b.residual).collect()),
                (LOW, found_bins.iter().map(|b| -b.two_se).collect()),
                (HIGH, found_bins.iter().map(|b| b.two_se).collect()),
            ])
            .ok_or_else(|| unbuilt(ctx))?;
            let at = ctx.arg_spans.first().copied().flatten();
            let mut drawn = call(
                ctx,
                plot,
                vec![(Some(Value::Frame(frame)), at), var(FITTED), var(RESIDUAL)],
            )?;
            // The band of two standard errors about nought, under the points.
            drawn = call(
                ctx,
                marks::ribbon,
                vec![(Some(drawn), None), NONE, NONE, var(LOW), var(HIGH)],
            )?;
            drawn = call(
                ctx,
                marks::hline,
                vec![(Some(drawn), None), NONE, (Some(Value::Float(0.0)), None)],
            )?;
            drawn = call(ctx, marks::points, vec![(Some(drawn), None)])?;
            named(
                ctx,
                drawn,
                "mean fitted probability of the bin",
                "mean residual of the bin",
            )
        }
        _ => {
            // The three panels of the residuals, each on its own axes: the residuals against
            // the fitted values with a line at nought, the standardized residuals against the
            // quantiles of the normal with the line through the quartiles, and the
            // scale–location plot.
            let rows = finite(&[&found.fitted, &found.residual, &found.standardized]);
            if rows.is_empty() {
                return Err(none_standardized(ctx));
            }
            let fitted = pick(&found.fitted, &rows);
            let standardized = pick(&found.standardized, &rows);
            let qq = normal_qq(&standardized);
            let n = rows.len();
            let mut panel: Vec<i32> = Vec::with_capacity(3 * n);
            let (mut x, mut y) = (Vec::with_capacity(3 * n), Vec::with_capacity(3 * n));
            for (at, row) in rows.iter().enumerate() {
                panel.push(0);
                x.push(fitted[at]);
                y.push(found.residual[*row]);
            }
            for (quantile, value) in qq.theoretical.iter().zip(&standardized) {
                panel.push(1);
                x.push(*quantile);
                y.push(*value);
            }
            for (fit, value) in fitted.iter().zip(&standardized) {
                panel.push(2);
                x.push(*fit);
                y.push(value.abs().sqrt());
            }
            // The reference lines, each in its panel: nought across the fitted values, and
            // the line of the Q–Q plot between its smallest and largest quantiles, with its
            // band.
            let ends = |values: &[f64]| {
                values
                    .iter()
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
                        (lo.min(*v), hi.max(*v))
                    })
            };
            let (mut line_panel, mut line_x, mut line_y): (Vec<i32>, Vec<f64>, Vec<f64>) =
                (Vec::new(), Vec::new(), Vec::new());
            if n > 0 {
                let (low, high) = ends(&fitted);
                line_panel.extend([0, 0]);
                line_x.extend([low, high]);
                line_y.extend([0.0, 0.0]);
                if let Some((intercept, slope)) = qq.line {
                    let (low, high) = ends(&qq.theoretical);
                    line_panel.extend([1, 1]);
                    line_x.extend([low, high]);
                    line_y.extend([intercept + slope * low, intercept + slope * high]);
                }
            }
            let levels: Vec<String> = PANELS.iter().map(|p| p.to_string()).collect();
            let framed = |codes: Vec<i32>, x: Vec<f64>, y: Vec<f64>| -> Option<Frame> {
                let panel = Column::categories(levels.clone(), codes.into_iter().map(Some)).ok()?;
                let table = Table::new(vec![
                    (PANEL.to_string(), panel),
                    (X.to_string(), Column::floats(x.into_iter().map(Some)).0),
                    (Y.to_string(), Column::floats(y.into_iter().map(Some)).0),
                ])
                .ok()?;
                Some(Frame {
                    table: Rc::new(table),
                    name: None,
                })
            };
            let points = framed(panel, x, y).ok_or_else(|| unbuilt(ctx))?;
            let lines = framed(line_panel, line_x, line_y).ok_or_else(|| unbuilt(ctx))?;
            let band = (!qq.band.is_empty())
                .then(|| {
                    let codes =
                        Column::categories(levels.clone(), qq.band.iter().map(|_| Some(1))).ok()?;
                    let table = Table::new(vec![
                        (PANEL.to_string(), codes),
                        (
                            X.to_string(),
                            Column::floats(qq.rising.iter().map(|z| Some(*z))).0,
                        ),
                        (
                            LOW.to_string(),
                            Column::floats(qq.band.iter().map(|b| Some(b.0))).0,
                        ),
                        (
                            HIGH.to_string(),
                            Column::floats(qq.band.iter().map(|b| Some(b.1))).0,
                        ),
                    ])
                    .ok()?;
                    Some(Frame {
                        table: Rc::new(table),
                        name: None,
                    })
                })
                .flatten();
            let at = ctx.arg_spans.first().copied().flatten();
            let mut drawn = call(
                ctx,
                plot,
                vec![(Some(Value::Frame(points)), at), var(X), var(Y)],
            )?;
            if let Some(band) = band {
                drawn = call(
                    ctx,
                    marks::ribbon,
                    vec![
                        (Some(drawn), None),
                        (Some(Value::Frame(band)), None),
                        NONE,
                        var(LOW),
                        var(HIGH),
                    ],
                )?;
            }
            drawn = dots(ctx, drawn, n)?;
            drawn = call(
                ctx,
                marks::lines,
                vec![(Some(drawn), None), (Some(Value::Frame(lines)), None)],
            )?;
            drawn = call(
                ctx,
                scales::facet,
                vec![
                    (Some(drawn), None),
                    var(PANEL),
                    NONE,
                    NONE,
                    (Some(Value::Word("free".to_string())), None),
                ],
            )?;
            // Each panel is named by its strip; the axes mean another thing in each.
            named(ctx, drawn, "", "")
        }
    }
}
