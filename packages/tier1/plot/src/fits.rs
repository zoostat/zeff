//! The plots of results (Language Reference, section 7.6, "Result plots"; release 0.7.0,
//! step 30): `fit.coef_plot()`, the estimates of a fit as points with their confidence
//! intervals, and `fit.plot()`, the default view of a result. They are built from the fit's
//! own estimates with the layers of the grammar, `points` and `errorbars`, so that what is
//! drawn is what the fit printed; the intervals record what they are in the scene, and the
//! figure says it (decision #118, F11).
//!
//! By decision #120 a derived plot of a result is a method named `<kind>_plot`, one for each
//! kind of figure, and `plot` is each result type's default view.

use crate::grammar::{internal, plot};
use crate::scene::describe;
use crate::shorthands::{NONE, call};
use crate::{marks, scales};
use std::rc::Rc;
use zeff_columns::{Column, Table};
use zeff_core::runtime::{Args, CallContext, Fail, fail};
use zeff_core::value::{Fit, FollowUp, Frame, Plot, Stat, TestResult, Value};
use zeff_diagnostics::Diagnostic;

/// The variables of the frame a coefficient plot draws: the term, its estimate and the two
/// limits of its confidence interval.
pub const COEF_TERM: &str = "term";
pub const COEF_ESTIMATE: &str = "estimate";
pub const COEF_LOWER: &str = "ci_lower";
pub const COEF_UPPER: &str = "ci_upper";

/// The name of the intercept among the terms of a fit.
const INTERCEPT: &str = "(intercept)";

/// The methods whose result is a test: a statistic and its p-value. Every other method that
/// gives a `TestResult` is named by itself.
const TESTS: [&str; 4] = ["test", "compare", "anova", "posthoc"];

/// What a result that is not a fit is, from the method that made it, for a refusal of
/// `plot` or `coef_plot` (release 0.11.0, step 64b): the words for it, `the result of
/// `margins``, `the test `t_test``, and the help, which points to what draws today, the
/// fitted model itself, and on a result of `margins` adds that a plot of a fit's adjusted
/// predictions is planned (`prediction_plot`, open decision #252).
fn what_it_is(test: &TestResult) -> (String, String) {
    let method = test.method.as_str();
    let fitted = "`plot` and `coef_plot` draw the fitted model itself, as `m.plot()` or `m.coef_plot()` for the fit `m`";
    if method.ends_with("_test") || TESTS.contains(&method) {
        return (
            format!("the test `{method}`"),
            format!("a test prints its statistic and its p-value. {fitted}"),
        );
    }
    let more = match method {
        "margins" => ". A plot of a fit's adjusted predictions, `m.prediction_plot()`, is planned",
        "confusion" => ". `m.curve(type: roc).plot()` draws the curve of a classifier",
        "curve" => ". `plot` of this result draws the curve itself",
        _ => "",
    };
    (
        format!("the result of `{method}`"),
        format!("`{method}` gives no coefficients to draw. {fitted}{more}"),
    )
}

/// The fit a result plot is of: a fitted model, and nothing else.
fn fitted(ctx: &CallContext<'_>, args: &Args, name: &str) -> Result<Rc<Fit>, Fail> {
    match args.get(0) {
        Some(Value::Fit(fit)) => Ok(Rc::clone(fit)),
        Some(Value::TestResult(test)) => {
            let (what, help) = what_it_is(test);
            Err(fail(
                Diagnostic::error(
                    "Z0401",
                    format!(
                        "`{name}` draws the coefficients of a fitted model, and {what} gives none"
                    ),
                )
                .in_file(ctx.script)
                .primary(ctx.span_of(0), format!("{what}, no fitted model"))
                .help(help),
            ))
        }
        other => Err(fail(
            Diagnostic::error(
                "Z0401",
                format!(
                    "`{name}` is a method of a fitted model, but this is {}",
                    other.map_or("nothing".to_string(), Value::type_word)
                ),
            )
            .in_file(ctx.script)
            .primary(ctx.span_of(0), "not a fitted model"),
        )),
    }
}

/// The arguments of `coef_plot`.
const C_FIT: usize = 0;
const C_TERMS: usize = 1;
const C_LABELS: usize = 2;
const C_EXPONENTIATE: usize = 3;

/// The variables a coefficient plot of several fits adds: the fit of each estimate, and the
/// place of the estimate along the side of the figure.
pub const COEF_FIT: &str = "fit";
pub const COEF_PLACE: &str = "place";

/// The variables a plot of estimates holds for a viewer beside those it draws: the standard
/// error and the p value of each estimate (open decision #350, point 2).
pub const COEF_SE: &str = "se";
pub const COEF_P: &str = "p";

/// What a viewer shows of each estimate beside its place, with the words for each.
fn shown_of_estimates() -> Vec<(String, String)> {
    vec![
        (COEF_SE.to_string(), "standard error".to_string()),
        (COEF_P.to_string(), "p value".to_string()),
    ]
}

/// The p value of an estimate of a fit, nothing where the fit has none.
fn p_value(fit: &Fit, at: usize) -> Option<f64> {
    fit.p_values.get(at).copied().filter(|v| !v.is_nan())
}

/// `drawn` with what a viewer shows of each estimate.
fn showing(ctx: &CallContext<'_>, drawn: Value) -> Result<Value, Fail> {
    let Value::Plot(plot) = drawn else {
        return Err(internal(ctx, "the plot of the estimates is no plot"));
    };
    let mut plot: Plot = (*plot).clone();
    plot.shown = shown_of_estimates();
    describe(&mut plot);
    Ok(Value::Plot(Rc::new(plot)))
}

/// How a coefficient plot shows its numbers: as they are, with a line at nought, or
/// exponentiated, as ratios on a logarithmic axis with a line at one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shown {
    pub exponentiated: bool,
}

impl Shown {
    fn value(self, x: f64) -> f64 {
        if self.exponentiated {
            zeff_numeric::maths::exp(x)
        } else {
            x
        }
    }

    /// The standard error of an estimate as it is shown: that of the coefficient, and of a
    /// ratio exp(b) × se(b), by the delta method, as the table of `summary(exponentiate:
    /// true)` has it (open decision #217). Nothing where the fit has none.
    fn error(self, fit: &Fit, at: usize) -> Option<f64> {
        let error = fit.std_errors.get(at).copied().filter(|v| !v.is_nan())?;
        Some(if self.exponentiated {
            zeff_numeric::maths::exp(fit.estimates[at]) * error
        } else {
            error
        })
    }

    fn no_effect(self) -> f64 {
        if self.exponentiated { 1.0 } else { 0.0 }
    }

    fn title(self) -> &'static str {
        if self.exponentiated {
            "odds ratio"
        } else {
            "estimate"
        }
    }
}

/// The plot of the estimates of the terms at `kept`, in their order: a point at each
/// estimate and its confidence interval at the fit's level, a term on each line, the first
/// at the top, and a reference line at zero. `labels` renames the terms as `report` does;
/// exponentiated, the estimates and the ends of their intervals are ratios on a logarithmic
/// axis, and the line is at one.
pub(crate) fn coefficients(
    ctx: &mut CallContext<'_>,
    fit: &Fit,
    kept: &[usize],
    labels: &[(String, String)],
    shown: Shown,
) -> Result<Value, Fail> {
    let unbuilt =
        |ctx: &CallContext<'_>| internal(ctx, "the frame of the coefficients could not be built");
    // The terms are categories in the order of the table, turned round: the first place of
    // an axis of categories is at the foot, and the first term stands at the top.
    let names: Vec<String> = kept
        .iter()
        .map(|&at| zeff_results::comparable::labelled(&fit.terms[at], labels))
        .collect();
    let upwards: Vec<String> = names.iter().rev().cloned().collect();
    let codes = (0..names.len()).map(|at| Some((names.len() - 1 - at) as i32));
    let Ok(term) = Column::categories(upwards, codes) else {
        return Err(unbuilt(ctx));
    };
    let of = |pick: &dyn Fn(usize) -> f64| {
        Column::floats(kept.iter().map(|&at| Some(shown.value(pick(at))))).0
    };
    // The standard error and the p value of each, as the table of the fit has them.
    let errors = Column::floats(kept.iter().map(|&at| shown.error(fit, at))).0;
    let p_values = Column::floats(kept.iter().map(|&at| p_value(fit, at))).0;
    let Ok(table) = Table::new(vec![
        (COEF_TERM.to_string(), term),
        (COEF_ESTIMATE.to_string(), of(&|at| fit.estimates[at])),
        (COEF_LOWER.to_string(), of(&|at| fit.intervals[at].0)),
        (COEF_UPPER.to_string(), of(&|at| fit.intervals[at].1)),
        (COEF_SE.to_string(), errors),
        (COEF_P.to_string(), p_values),
    ]) else {
        return Err(unbuilt(ctx));
    };
    let estimates = Frame {
        table: Rc::new(table),
        name: fit.name.clone(),
    };
    let var = |name: &str| (Some(Value::Var(name.to_string())), None);
    let mut drawn = call(
        ctx,
        plot,
        vec![
            (
                Some(Value::Frame(estimates)),
                ctx.arg_spans.first().copied().flatten(),
            ),
            var(COEF_TERM),
            var(COEF_ESTIMATE),
        ],
    )?;
    drawn = marks_of_estimates(ctx, drawn, fit.level, shown)?;
    drawn = showing(ctx, drawn)?;
    // The axis of the terms names them itself, and has no title.
    call(
        ctx,
        scales::labels,
        vec![
            (Some(drawn), None),
            NONE,
            NONE,
            (Some(Value::Str(String::new())), None),
            (Some(Value::Str(shown.title().to_string())), None),
        ],
    )
}

/// What every coefficient plot draws on its frame: the line of no effect, the intervals,
/// recorded as confidence intervals at `level`, and the points; turned so that the terms
/// stand down the side; on a logarithmic axis where the numbers are ratios.
fn marks_of_estimates(
    ctx: &mut CallContext<'_>,
    drawn: Value,
    level: f64,
    shown: Shown,
) -> Result<Value, Fail> {
    let var = |name: &str| (Some(Value::Var(name.to_string())), None);
    // The line of no effect, under the intervals.
    let mut drawn = call(
        ctx,
        marks::hline,
        vec![
            (Some(drawn), None),
            NONE,
            (Some(Value::Float(shown.no_effect())), None),
        ],
    )?;
    drawn = call(
        ctx,
        marks::errorbars,
        vec![
            (Some(drawn), None),
            NONE,
            var(COEF_LOWER),
            var(COEF_UPPER),
            (Some(Value::Float(0.0)), None),
        ],
    )?;
    // The intervals are the fit's confidence intervals, at its level: the layer says so.
    let Value::Plot(with_intervals) = drawn else {
        return Err(internal(ctx, "`errorbars` gave no plot"));
    };
    let mut marked: Plot = (*with_intervals).clone();
    if let Some(layer) = marked.layers.last_mut() {
        layer.stat = Some(Stat::Confidence { level });
    }
    describe(&mut marked);
    drawn = call(
        ctx,
        marks::points,
        vec![(Some(Value::Plot(Rc::new(marked))), None)],
    )?;
    if shown.exponentiated {
        // A ratio and its inverse stand at equal distances from one.
        drawn = call(
            ctx,
            scales::scale_y,
            vec![
                (Some(drawn), None),
                (Some(Value::Word("log".to_string())), None),
            ],
        )?;
    }
    call(
        ctx,
        scales::coord,
        vec![
            (Some(drawn), None),
            (Some(Value::Word("flip".to_string())), None),
        ],
    )
}

/// The terms a coefficient plot draws, in their order: every term of `all` but the
/// intercept, or with `terms:` those it names, in the order it names them. A name is a term
/// as the table prints it; or a part of an interaction, or the variable of a category, which
/// stands for every term that holds it, in the order of the table. A name no fit holds is
/// refused.
fn chosen_terms(ctx: &CallContext<'_>, args: &Args, all: &[String]) -> Result<Vec<String>, Fail> {
    let beside: Vec<String> = all.iter().filter(|t| *t != INTERCEPT).cloned().collect();
    let Some(Value::List(wanted)) = args.get(C_TERMS) else {
        return Ok(beside);
    };
    // An empty list names nothing to draw, which is not the fit's doing: said as it is, and
    // not as a fit of the intercept alone.
    if wanted.is_empty() {
        return Err(fail(
            Diagnostic::error("Z0401", "`terms:` of `coef_plot` names no term")
                .in_file(ctx.script)
                .primary(ctx.span_of(C_TERMS), "an empty list")
                .help("leave `terms:` out to draw every coefficient beside the intercept, or name the terms wanted, `terms: [\"educ\", \"exper\"]`"),
        ));
    }
    let mut chosen: Vec<String> = Vec::new();
    for item in wanted {
        let Value::Str(name) = item else {
            return Err(fail(
                Diagnostic::error(
                    "Z0401",
                    format!(
                        "`terms:` takes the names of terms as text, but one of them is {}",
                        item.type_word()
                    ),
                )
                .in_file(ctx.script)
                .primary(ctx.span_of(C_TERMS), "not a name in quotation marks")
                .help("write `terms: [\"educ\", \"exper\"]`, each name as the table of the fit prints it"),
            ));
        };
        let holds = |term: &String| {
            term == name
                || term.split(':').any(|part| {
                    part == name
                        || part
                            .split_once('=')
                            .is_some_and(|(variable, _)| variable == name)
                })
        };
        let found: Vec<&String> = if all.contains(name) {
            vec![name]
        } else {
            beside.iter().filter(|term| holds(term)).collect()
        };
        if found.is_empty() {
            let listed = beside
                .iter()
                .map(|t| format!("`{t}`"))
                .collect::<Vec<_>>()
                .join(", ");
            return Err(fail(
                Diagnostic::error("Z0414", format!("`{name}` is not a term of {}", if args.get(C_FIT).is_some_and(|v| matches!(v, Value::List(_))) { "any of these fits" } else { "this fit" }))
                    .in_file(ctx.script)
                    .primary(ctx.span_of(C_TERMS), "unknown term")
                    .help(format!("the terms are {listed}. A part of an interaction, or the variable of a category, may be named too")),
            ));
        }
        for term in found {
            if !chosen.contains(term) {
                chosen.push(term.clone());
            }
        }
    }
    Ok(chosen)
}

/// `fit.coef_plot(terms:, labels:, exponentiate:)`: the estimates of a fitted model as points
/// with their confidence intervals at the level of the fit, a term on each line in the order
/// of the table, and a line at zero. The intercept is not drawn unless `terms:` names it: it
/// is on another scale than the slopes, and is seldom a quantity of interest.
/// `coef_plot([fits])` draws several fits on one axis (open decision #189).
pub fn coef_plot(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    let shown = Shown {
        exponentiated: matches!(args.get(C_EXPONENTIATE), Some(Value::Bool(true))),
    };
    if let Some(Value::List(items)) = args.get(C_FIT) {
        return of_several(ctx, &args, items, shown);
    }
    let fit = fitted(ctx, &args, "coef_plot")?;
    if shown.exponentiated {
        zeff_results::interface::on_a_log_scale(ctx, &fit, C_EXPONENTIATE)?;
    }
    let terms = chosen_terms(ctx, &args, &fit.terms)?;
    let kept: Vec<usize> = terms
        .iter()
        .filter_map(|term| fit.terms.iter().position(|t| t == term))
        .collect();
    if kept.is_empty() {
        return Err(fail(
            Diagnostic::error(
                "Z0401",
                "`coef_plot` draws the coefficients beside the intercept, and this fit has none",
            )
            .in_file(ctx.script)
            .primary(ctx.span_of(0), "a fit of the intercept alone")
            .help("`estimates()` gives the intercept with its interval as a frame"),
        ));
    }
    let labels = zeff_results::comparable::labels(ctx, &args, C_LABELS, &fit.terms)?;
    coefficients(ctx, &fit, &kept, &labels, shown)
}

/// The percent a level is, as a figure says it: `95`, `99.5`.
fn percent(level: f64) -> String {
    zeff_core::display::format_float(100.0 * level)
}

/// `coef_plot([fits])` (open decision #189, option A): the terms down the side, a row for
/// each, and within the row each fit's estimate and interval, the first fit uppermost, with
/// a shape for each fit. A term a fit does not hold is left out of its row. The fits must be
/// readable against each other, by the rules of `report` (#188): fits that explain different
/// outcomes, or whose coefficients are on different scales, are refused, since one axis
/// would itself compare them; fits on different rows are drawn, and the caption says so.
fn of_several(
    ctx: &mut CallContext<'_>,
    args: &Args,
    items: &[Value],
    shown: Shown,
) -> Result<Value, Fail> {
    let mut fits: Vec<Rc<Fit>> = Vec::new();
    for (k, item) in items.iter().enumerate() {
        match item {
            Value::Fit(fit) => fits.push(Rc::clone(fit)),
            Value::TestResult(test) => {
                let (what, help) = what_it_is(test);
                return Err(fail(
                    Diagnostic::error(
                        "Z0401",
                        format!(
                            "`coef_plot` draws the coefficients of fitted models, and item {} of the list is {what}, which gives none",
                            k + 1
                        ),
                    )
                    .in_file(ctx.script)
                    .primary(ctx.span_of(C_FIT), "not a list of fitted models")
                    .help(help),
                ));
            }
            other => {
                return Err(fail(
                    Diagnostic::error(
                        "Z0401",
                        format!(
                            "`coef_plot` draws the coefficients of fitted models, and item {} of the list is {}",
                            k + 1,
                            other.type_word()
                        ),
                    )
                    .in_file(ctx.script)
                    .primary(ctx.span_of(C_FIT), "not a list of fitted models")
                    .help("write the fits in a list: `coef_plot([m1, m2, m3])`"),
                ));
            }
        }
    }
    if fits.is_empty() {
        return Err(fail(
            Diagnostic::error("Z0401", "`coef_plot` was given an empty list of fits")
                .in_file(ctx.script)
                .primary(ctx.span_of(C_FIT), "no fit to draw")
                .help("write the fits in a list: `coef_plot([m1, m2, m3])`"),
        ));
    }
    // The fits by the names the script gave them; where one has none, or two share one, by
    // their places in the list, as the columns of `report` are numbered.
    let given: Vec<Option<&String>> = fits.iter().map(|f| f.name.as_ref()).collect();
    let distinct = given.iter().all(Option::is_some)
        && (0..given.len()).all(|a| (0..a).all(|b| given[a] != given[b]));
    let names: Vec<String> = (0..fits.len())
        .map(|k| match (distinct, given[k]) {
            (true, Some(name)) => name.clone(),
            _ => format!("({})", k + 1),
        })
        .collect();
    // One axis: the same outcome and the same scale of coefficients as the first fit.
    for k in 1..fits.len() {
        if let Some(why) =
            zeff_results::comparable::differences(&names[0], &names[k], &fits[0], &fits[k])
        {
            return Err(fail(
                Diagnostic::error(
                    "Z0401",
                    format!(
                        "{} and {} cannot share the axis of a coefficient plot: {why}",
                        names[0], names[k]
                    ),
                )
                .in_file(ctx.script)
                .primary(ctx.span_of(C_FIT), "fits that cannot be read against each other")
                .help("draw each with its own `coef_plot()`. `report` sets them side by side in a table and notes the difference"),
            ));
        }
        if fits[k].level != fits[0].level {
            return Err(fail(
                Diagnostic::error(
                    "Z0401",
                    format!(
                        "{} has confidence intervals at {}% and {} at {}%: bars of two levels on one axis cannot be read against each other",
                        names[0],
                        percent(fits[0].level),
                        names[k],
                        percent(fits[k].level)
                    ),
                )
                .in_file(ctx.script)
                .primary(ctx.span_of(C_FIT), "fits at different levels")
                .help("fit them at one level: `level:` of `reg` and of `glm`"),
            ));
        }
    }
    if shown.exponentiated {
        for fit in &fits {
            zeff_results::interface::on_a_log_scale(ctx, fit, C_EXPONENTIATE)?;
        }
    }
    // The terms in the order of their first appearance across the fits.
    let mut all: Vec<String> = Vec::new();
    for fit in &fits {
        for term in &fit.terms {
            if !all.contains(term) {
                all.push(term.clone());
            }
        }
    }
    let terms = chosen_terms(ctx, args, &all)?;
    if terms.is_empty() {
        return Err(fail(
            Diagnostic::error(
                "Z0401",
                "`coef_plot` draws the coefficients beside the intercept, and these fits have none",
            )
            .in_file(ctx.script)
            .primary(ctx.span_of(C_FIT), "fits of the intercept alone")
            .help("`estimates()` gives the intercept of a fit with its interval as a frame"),
        ));
    }
    let labels = zeff_results::comparable::labels(ctx, args, C_LABELS, &all)?;
    // A row for each term, the first at the top; within the row the fits one under another,
    // the first uppermost, the whole of them within a band about the row's line.
    let rows = terms.len();
    let step = (0.7 / fits.len() as f64).min(0.22);
    let (mut place, mut of_fit) = (Vec::new(), Vec::new());
    let (mut estimate, mut lower, mut upper) = (Vec::new(), Vec::new(), Vec::new());
    let (mut se, mut p): (Vec<Option<f64>>, Vec<Option<f64>>) = (Vec::new(), Vec::new());
    for (i, term) in terms.iter().enumerate() {
        for (j, fit) in fits.iter().enumerate() {
            let Some(at) = fit.terms.iter().position(|t| t == term) else {
                continue;
            };
            let offset = ((fits.len() - 1) as f64 / 2.0 - j as f64) * step;
            place.push((rows - i) as f64 + offset);
            of_fit.push(j as i32);
            estimate.push(shown.value(fit.estimates[at]));
            lower.push(shown.value(fit.intervals[at].0));
            upper.push(shown.value(fit.intervals[at].1));
            se.push(shown.error(fit, at));
            p.push(p_value(fit, at));
        }
    }
    let unbuilt =
        |ctx: &CallContext<'_>| internal(ctx, "the frame of the coefficients could not be built");
    let floats = |values: Vec<f64>| Column::floats(values.into_iter().map(Some)).0;
    let Ok(fit_column) = Column::categories(names.clone(), of_fit.into_iter().map(Some)) else {
        return Err(unbuilt(ctx));
    };
    let Ok(table) = Table::new(vec![
        (COEF_PLACE.to_string(), floats(place)),
        (COEF_FIT.to_string(), fit_column),
        (COEF_ESTIMATE.to_string(), floats(estimate)),
        (COEF_LOWER.to_string(), floats(lower)),
        (COEF_UPPER.to_string(), floats(upper)),
        (COEF_SE.to_string(), Column::floats(se).0),
        (COEF_P.to_string(), Column::floats(p).0),
    ]) else {
        return Err(unbuilt(ctx));
    };
    let frame = Frame {
        table: Rc::new(table),
        name: Some(names.join(", ")),
    };
    let var = |name: &str| (Some(Value::Var(name.to_string())), None);
    let mut drawn = call(
        ctx,
        plot,
        vec![
            (
                Some(Value::Frame(frame)),
                ctx.arg_spans.first().copied().flatten(),
            ),
            var(COEF_PLACE),
            var(COEF_ESTIMATE),
            NONE,
            NONE,
            NONE,
            var(COEF_FIT),
        ],
    )?;
    drawn = marks_of_estimates(ctx, drawn, fits[0].level, shown)?;
    drawn = showing(ctx, drawn)?;
    // The side names the terms at their rows, the first at the top.
    let breaks: Vec<Value> = (1..=rows).map(|k| Value::Float(k as f64)).collect();
    let written: Vec<Value> = terms
        .iter()
        .rev()
        .map(|term| Value::Str(zeff_results::comparable::labelled(term, &labels)))
        .collect();
    drawn = call(
        ctx,
        scales::scale_x,
        vec![
            (Some(drawn), None),
            NONE,
            (
                Some(Value::List(vec![
                    Value::Float(0.4),
                    Value::Float(rows as f64 + 0.6),
                ])),
                None,
            ),
            (Some(Value::List(breaks)), None),
            (Some(Value::List(written)), None),
        ],
    )?;
    // What the bars are, and after it what `report` would say under its table of the same
    // fits: a fit on other rows than the one before it.
    let mut caption = crate::scene::Interval::Confidence(fits[0].level)
        .caption(false)
        .unwrap_or_default();
    for k in 1..fits.len() {
        let between =
            zeff_results::comparable::apart(&names[k - 1], &names[k], &fits[k - 1], &fits[k]);
        if let Some(rows) = between.rows {
            caption.push_str(&format!(". {}: {rows}", names[k]));
        }
    }
    call(
        ctx,
        scales::labels,
        vec![
            (Some(drawn), None),
            NONE,
            NONE,
            (Some(Value::Str(String::new())), None),
            (Some(Value::Str(shown.title().to_string())), None),
            NONE,
            (Some(Value::Str(caption)), None),
        ],
    )
}

/// How the terms of an event study are named (section 7.2 of the Language Reference; `event`
/// of `regress`): `event=-3`, `event=0`, the number the period relative to the event.
const EVENT: &str = "event=";

/// The variable of the frame an event study draws that holds the period of each estimate.
pub const EVENT_PERIOD: &str = "period";

/// The most periods an event study names one by one along its axis; beyond it the scale
/// chooses its own breaks.
const MOST_PERIODS: usize = 24;

/// The plot of an event study: the estimate of each period relative to the event, in the
/// order of the periods along `x`, as a point with its confidence interval at the level of
/// the fit, and a line at zero. The base period has no estimate and leaves its place empty.
fn event_study(
    ctx: &mut CallContext<'_>,
    fit: &Fit,
    periods: &[(usize, f64)],
) -> Result<Value, Fail> {
    let unbuilt =
        |ctx: &CallContext<'_>| internal(ctx, "the frame of the event study could not be built");
    let of = |pick: &dyn Fn(usize) -> f64| {
        Column::floats(periods.iter().map(|(at, _)| Some(pick(*at)))).0
    };
    // The standard error and the p value of each, as the table of the fit has them.
    let plain = Shown {
        exponentiated: false,
    };
    let errors = Column::floats(periods.iter().map(|(at, _)| plain.error(fit, *at))).0;
    let p_values = Column::floats(periods.iter().map(|(at, _)| p_value(fit, *at))).0;
    let Ok(table) = Table::new(vec![
        (
            EVENT_PERIOD.to_string(),
            Column::floats(periods.iter().map(|(_, period)| Some(*period))).0,
        ),
        (COEF_ESTIMATE.to_string(), of(&|at| fit.estimates[at])),
        (COEF_LOWER.to_string(), of(&|at| fit.intervals[at].0)),
        (COEF_UPPER.to_string(), of(&|at| fit.intervals[at].1)),
        (COEF_SE.to_string(), errors),
        (COEF_P.to_string(), p_values),
    ]) else {
        return Err(unbuilt(ctx));
    };
    let estimates = Frame {
        table: Rc::new(table),
        name: fit.name.clone(),
    };
    let var = |name: &str| (Some(Value::Var(name.to_string())), None);
    let mut drawn = call(
        ctx,
        plot,
        vec![
            (
                Some(Value::Frame(estimates)),
                ctx.arg_spans.first().copied().flatten(),
            ),
            var(EVENT_PERIOD),
            var(COEF_ESTIMATE),
        ],
    )?;
    drawn = showing(ctx, drawn)?;
    drawn = call(
        ctx,
        marks::hline,
        vec![(Some(drawn), None), NONE, (Some(Value::Float(0.0)), None)],
    )?;
    drawn = call(
        ctx,
        marks::errorbars,
        vec![
            (Some(drawn), None),
            NONE,
            var(COEF_LOWER),
            var(COEF_UPPER),
            (Some(Value::Float(0.0)), None),
        ],
    )?;
    let Value::Plot(with_intervals) = drawn else {
        return Err(internal(ctx, "`errorbars` gave no plot"));
    };
    let mut marked: Plot = (*with_intervals).clone();
    if let Some(layer) = marked.layers.last_mut() {
        layer.stat = Some(Stat::Confidence { level: fit.level });
    }
    describe(&mut marked);
    drawn = call(
        ctx,
        marks::points,
        vec![(Some(Value::Plot(Rc::new(marked))), None)],
    )?;
    // The periods are whole numbers: where they are few, each has its break, the base
    // period among them, which shows as the place without an estimate.
    let (first, last) = periods
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(p.1), hi.max(p.1))
        });
    let whole = periods.iter().all(|(_, period)| period.fract() == 0.0);
    if whole && last - first < MOST_PERIODS as f64 {
        let breaks: Vec<Value> = (0..=(last - first) as usize)
            .map(|step| Value::Float(first + step as f64))
            .collect();
        drawn = call(
            ctx,
            scales::scale_x,
            vec![
                (Some(drawn), None),
                NONE,
                NONE,
                (Some(Value::List(breaks)), None),
            ],
        )?;
    }
    call(
        ctx,
        scales::labels,
        vec![
            (Some(drawn), None),
            NONE,
            NONE,
            (
                Some(Value::Str("period relative to the event".to_string())),
                None,
            ),
        ],
    )
}

/// The variables of the frame an ROC curve draws.
pub const ROC_X: &str = "false_positive_rate";
pub const ROC_Y: &str = "sensitivity";

/// The ROC curve of a classifier: the sensitivity against one less the specificity, from
/// (0, 0) through the point of every threshold to (1, 1), over the diagonal of a score that
/// tells nothing, on axes of one scale.
fn roc_curve(
    ctx: &mut CallContext<'_>,
    test: &TestResult,
    sensitivity: &[f64],
    specificity: &[f64],
) -> Result<Value, Fail> {
    let unbuilt =
        |ctx: &CallContext<'_>| internal(ctx, "the frame of the curve could not be built");
    let frame_of = |x: Vec<f64>, y: Vec<f64>| -> Option<Frame> {
        let table = Table::new(vec![
            (ROC_X.to_string(), Column::floats(x.into_iter().map(Some)).0),
            (ROC_Y.to_string(), Column::floats(y.into_iter().map(Some)).0),
        ])
        .ok()?;
        Some(Frame {
            table: Rc::new(table),
            name: None,
        })
    };
    let mut x = vec![0.0];
    let mut y = vec![0.0];
    x.extend(specificity.iter().map(|s| 1.0 - s));
    y.extend(sensitivity.iter().copied());
    let Some(points) = frame_of(x, y) else {
        return Err(unbuilt(ctx));
    };
    let Some(diagonal) = frame_of(vec![0.0, 1.0], vec![0.0, 1.0]) else {
        return Err(unbuilt(ctx));
    };
    let var = |name: &str| (Some(Value::Var(name.to_string())), None);
    let text = |text: &str| (Some(Value::Str(text.to_string())), None);
    let mut drawn = call(
        ctx,
        plot,
        vec![
            (
                Some(Value::Frame(points)),
                ctx.arg_spans.first().copied().flatten(),
            ),
            var(ROC_X),
            var(ROC_Y),
        ],
    )?;
    // The diagonal, under the curve: p, data, x, y, color, group, linetype, width.
    drawn = call(
        ctx,
        marks::lines,
        vec![
            (Some(drawn), None),
            (Some(Value::Frame(diagonal)), None),
            var(ROC_X),
            var(ROC_Y),
            text("grey"),
            NONE,
            text("dashed"),
            (Some(Value::Float(0.5)), None),
        ],
    )?;
    drawn = call(ctx, marks::lines, vec![(Some(drawn), None)])?;
    // One scale on both axes: the diagonal is at 45 degrees.
    drawn = call(
        ctx,
        scales::coord,
        vec![
            (Some(drawn), None),
            (Some(Value::Word("fixed".to_string())), None),
            (Some(Value::Float(1.0)), None),
        ],
    )?;
    let area = test.estimate.as_ref().map_or(String::new(), |e| {
        format!(
            "area under the curve {}",
            zeff_core::display::fixed(e.value, e.decimals)
        )
    });
    // p, title, subtitle, x, y, color, caption.
    call(
        ctx,
        scales::labels,
        vec![
            (Some(drawn), None),
            NONE,
            NONE,
            text("1 \u{2212} specificity"),
            text("sensitivity"),
            NONE,
            (Some(Value::Str(area)), None),
        ],
    )
}

/// The variables of the frame a precision–recall curve draws.
pub const PR_X: &str = "recall";
pub const PR_Y: &str = "precision";

/// The precision–recall curve of a classifier (release 0.10.0, step 37): the precision
/// against the recall at every threshold, from the highest score down, over the level a
/// ranking at random keeps, the share of ones among the rows; both axes from nought to one.
fn pr_curve(
    ctx: &mut CallContext<'_>,
    test: &TestResult,
    recall: &[f64],
    precision: &[f64],
    prevalence: f64,
) -> Result<Value, Fail> {
    let unbuilt =
        |ctx: &CallContext<'_>| internal(ctx, "the frame of the curve could not be built");
    let frame_of = |x: Vec<f64>, y: Vec<f64>| -> Option<Frame> {
        let table = Table::new(vec![
            (PR_X.to_string(), Column::floats(x.into_iter().map(Some)).0),
            (PR_Y.to_string(), Column::floats(y.into_iter().map(Some)).0),
        ])
        .ok()?;
        Some(Frame {
            table: Rc::new(table),
            name: None,
        })
    };
    let Some(points) = frame_of(recall.to_vec(), precision.to_vec()) else {
        return Err(unbuilt(ctx));
    };
    let Some(level) = frame_of(vec![0.0, 1.0], vec![prevalence, prevalence]) else {
        return Err(unbuilt(ctx));
    };
    let var = |name: &str| (Some(Value::Var(name.to_string())), None);
    let text = |text: &str| (Some(Value::Str(text.to_string())), None);
    let mut drawn = call(
        ctx,
        plot,
        vec![
            (
                Some(Value::Frame(points)),
                ctx.arg_spans.first().copied().flatten(),
            ),
            var(PR_X),
            var(PR_Y),
        ],
    )?;
    // The level of a ranking at random, under the curve: p, data, x, y, color, group,
    // linetype, width.
    drawn = call(
        ctx,
        marks::lines,
        vec![
            (Some(drawn), None),
            (Some(Value::Frame(level)), None),
            var(PR_X),
            var(PR_Y),
            text("grey"),
            NONE,
            text("dashed"),
            (Some(Value::Float(0.5)), None),
        ],
    )?;
    drawn = call(ctx, marks::lines, vec![(Some(drawn), None)])?;
    // Both axes from nought to one, whatever the curve reaches.
    let unit = || {
        (
            Some(Value::List(vec![Value::Float(0.0), Value::Float(1.0)])),
            None,
        )
    };
    drawn = call(
        ctx,
        scales::scale_x,
        vec![(Some(drawn), None), NONE, unit()],
    )?;
    drawn = call(
        ctx,
        scales::scale_y,
        vec![(Some(drawn), None), NONE, unit()],
    )?;
    drawn = call(
        ctx,
        scales::coord,
        vec![
            (Some(drawn), None),
            (Some(Value::Word("fixed".to_string())), None),
            (Some(Value::Float(1.0)), None),
        ],
    )?;
    let area = test.estimate.as_ref().map_or(String::new(), |e| {
        format!(
            "average precision {}. A ranking at random keeps {}",
            zeff_core::display::fixed(e.value, e.decimals),
            zeff_core::display::fixed(prevalence, e.decimals)
        )
    });
    // p, title, subtitle, x, y, color, caption.
    call(
        ctx,
        scales::labels,
        vec![
            (Some(drawn), None),
            NONE,
            NONE,
            text("recall"),
            text("precision"),
            NONE,
            (Some(Value::Str(area)), None),
        ],
    )
}

/// `fit.plot()`: the default view of a fitted model. Of a fit with the terms of an event
/// study, the estimates of the periods relative to the event, in their order, with their
/// confidence intervals; of any other, its coefficient plot, as `coef_plot` draws it.
pub fn plot_of_a_fit(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    // The default view of a curve is the curve (open decision #120: `fit.curve(type:
    // roc).plot()`, and no `roc_plot`).
    if let Some(Value::TestResult(test)) = args.get(0)
        && let Some(FollowUp::Curve {
            kind,
            sensitivity,
            specificity,
            precision,
            prevalence,
            ..
        }) = test.follow_up.as_deref()
    {
        let test = Rc::clone(test);
        if kind == "pr" {
            return pr_curve(ctx, &test, sensitivity, precision, *prevalence);
        }
        return roc_curve(ctx, &test, sensitivity, specificity);
    }
    let fit = fitted(ctx, &args, "plot")?;
    let mut periods: Vec<(usize, f64)> = fit
        .terms
        .iter()
        .enumerate()
        .filter_map(|(at, term)| {
            term.strip_prefix(EVENT)
                .and_then(|period| period.parse::<f64>().ok())
                .filter(|period| period.is_finite())
                .map(|period| (at, period))
        })
        .collect();
    if !periods.is_empty() {
        periods.sort_by(|a, b| a.1.total_cmp(&b.1));
        return event_study(ctx, &fit, &periods);
    }
    let kept: Vec<usize> = (0..fit.terms.len())
        .filter(|&at| fit.terms[at] != INTERCEPT)
        .collect();
    if kept.is_empty() {
        return Err(fail(
            Diagnostic::error(
                "Z0401",
                "`plot` of a fit draws its coefficients beside the intercept, and this fit has none",
            )
            .in_file(ctx.script)
            .primary(ctx.span_of(0), "a fit of the intercept alone")
            .help("`estimates()` gives the intercept with its interval as a frame"),
        ));
    }
    coefficients(
        ctx,
        &fit,
        &kept,
        &[],
        Shown {
            exponentiated: false,
        },
    )
}
