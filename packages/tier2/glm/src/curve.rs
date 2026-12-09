//! `curve` (catalogue row 515; open decision #112; release 0.9.0, step 14; open decision
//! #218, the second move, release 0.10.0, step 37): the curves of a classifier, the ROC
//! curve of a binary fit with the area under it and DeLong's interval for that area, and
//! the precision–recall curve with the average precision.
//!
//! The scores are the fitted probabilities. At each distinct score t, in falling order, the
//! sensitivity is the share of the ones whose score is at least t, and the specificity the
//! share of the noughts whose score is below t: one point for every distinct threshold, and
//! rows that share a score move together. The area under the curve through those points from
//! (0, 0), by the trapezoid rule, is the Mann–Whitney statistic of the scores, the probability
//! that a one has a higher score than a nought, a tie counted as half. Without weights every
//! count is a whole number and the area is exact to the last division; under weights a row
//! counts as its weight says.
//!
//! The standard error of the area is DeLong, DeLong and Clarke-Pearson's (1988). For a one
//! scored s its placement is the share of the noughts scored below s, a tie counted half; for
//! a nought scored s, the share of the ones scored above s, a tie counted half. The mean of
//! either is the area, and its variance is the variance of the ones' placements over the
//! number of ones plus that of the noughts' over the number of noughts, each with its count
//! less one as divisor. Rows of one score share a placement, so it is computed threshold by
//! threshold; a frequency weight counts a row as so many.
//!
//! On the precision–recall curve the recall at a threshold is the sensitivity, and the
//! precision the share of ones among the rows at or above it. Its area is the average
//! precision: the precision at each threshold weighted by the recall gained there, a sum of
//! steps and not of trapezoids, since between two points of this curve precision does not run
//! in a straight line (Davis and Goadrich 2006).

use crate::rows::{binary_fit, outcome_name, rows_line, rows_of};
use std::rc::Rc;
use zeff_core::display::fixed_grouped;
use zeff_core::runtime::{Args, CallContext, Fail, fail};
use zeff_core::value::{Alternative, Estimate, FollowUp, Statistic, TestResult, Value};
use zeff_diagnostics::Diagnostic;

/// The ROC curve of scores against 0/1 outcomes.
#[derive(Debug, Clone, PartialEq)]
pub struct Roc {
    /// The distinct scores, in falling order.
    pub thresholds: Vec<f64>,
    /// At each threshold, the share of the ones scored at or above it.
    pub sensitivity: Vec<f64>,
    /// At each threshold, the share of the noughts scored below it.
    pub specificity: Vec<f64>,
    /// The area under the curve.
    pub area: f64,
    /// The ones and the noughts, counted by their weights.
    pub ones: f64,
    pub noughts: f64,
    /// DeLong's standard error of the area, the weights read as counts of rows: `None` with
    /// fewer than two ones or two noughts, where a variance has no divisor.
    pub std_error: Option<f64>,
    /// At each threshold, the share of ones among the rows scored at or above it.
    pub precision: Vec<f64>,
    /// The average precision: the area under the precision–recall curve, by steps.
    pub average_precision: f64,
}

/// The ROC curve of `scores` against `outcomes` (1 for a one, anything else a nought), each
/// row counted by its weight when `weights` are given: `None` when the rows hold no one or no
/// nought, for then there is no curve.
pub fn roc(scores: &[f64], outcomes: &[f64], weights: Option<&[f64]>) -> Option<Roc> {
    let weight = |row: usize| weights.map_or(1.0, |w| w[row]);
    // The rows by falling score; rows of one score keep their order, so the sums are taken in
    // one order on every machine.
    let mut order: Vec<usize> = (0..scores.len()).collect();
    order.sort_by(|&a, &b| scores[b].total_cmp(&scores[a]).then(a.cmp(&b)));
    let mut thresholds = Vec::new();
    // The ones and the noughts at or above each threshold, counted by their weights as the
    // rows are passed in falling order of score.
    let (mut ones_above, mut noughts_above) = (Vec::new(), Vec::new());
    // The ones and the noughts at each threshold itself.
    let (mut ones_at, mut noughts_at) = (Vec::new(), Vec::new());
    // Twice the area times ones × noughts, a trapezoid for each threshold: with whole weights
    // every term is a whole number.
    let mut trapezoids = Vec::new();
    let (mut above_ones, mut above_noughts) = (0.0_f64, 0.0_f64);
    let mut at = 0;
    while at < order.len() {
        let score = scores[order[at]];
        let (mut tied_ones, mut tied_noughts) = (0.0_f64, 0.0_f64);
        while at < order.len() && scores[order[at]] == score {
            let row = order[at];
            if outcomes[row] == 1.0 {
                tied_ones += weight(row);
            } else {
                tied_noughts += weight(row);
            }
            at += 1;
        }
        trapezoids.push(tied_noughts * (2.0 * above_ones + tied_ones));
        above_ones += tied_ones;
        above_noughts += tied_noughts;
        thresholds.push(score);
        ones_above.push(above_ones);
        noughts_above.push(above_noughts);
        ones_at.push(tied_ones);
        noughts_at.push(tied_noughts);
    }
    // The totals are the counts at the lowest threshold, which every row is at or above, so
    // the curve ends at (1, 1) to the last bit whatever the weights.
    let (ones, noughts) = (above_ones, above_noughts);
    if !(ones > 0.0 && noughts > 0.0) {
        return None;
    }
    let sensitivity: Vec<f64> = ones_above.iter().map(|above| above / ones).collect();
    let specificity: Vec<f64> = noughts_above
        .iter()
        .map(|above| (noughts - above) / noughts)
        .collect();
    let area = zeff_kernels::sum(&trapezoids) / (2.0 * ones * noughts);
    // DeLong's variance, from the placements of the ones and of the noughts at each
    // threshold.
    let std_error = (ones > 1.0 && noughts > 1.0).then(|| {
        let (mut of_ones, mut of_noughts) = (Vec::new(), Vec::new());
        for at in 0..thresholds.len() {
            let below = (noughts - noughts_above[at] + 0.5 * noughts_at[at]) / noughts;
            let above = (ones_above[at] - 0.5 * ones_at[at]) / ones;
            of_ones.push(ones_at[at] * (below - area) * (below - area));
            of_noughts.push(noughts_at[at] * (above - area) * (above - area));
        }
        let variance = zeff_kernels::sum(&of_ones) / (ones - 1.0) / ones
            + zeff_kernels::sum(&of_noughts) / (noughts - 1.0) / noughts;
        variance.max(0.0).sqrt()
    });
    // The precision at each threshold, and the average precision: the precision weighted by
    // the recall gained at the threshold.
    let precision: Vec<f64> = (0..thresholds.len())
        .map(|at| ones_above[at] / (ones_above[at] + noughts_above[at]))
        .collect();
    let steps: Vec<f64> = (0..thresholds.len())
        .map(|at| ones_at[at] * precision[at])
        .collect();
    let average_precision = zeff_kernels::sum(&steps) / ones;
    Some(Roc {
        thresholds,
        sensitivity,
        specificity,
        area,
        ones,
        noughts,
        std_error,
        precision,
        average_precision,
    })
}

const NEWDATA: usize = 1;
const TYPE: usize = 2;

/// `fit.curve(newdata:, type: roc | pr)`: a curve of a binary fit, its points at every
/// distinct fitted probability and the area under it, on the rows the fit used or on the rows
/// of `newdata:`. The ROC curve has DeLong's interval for its area at the level of the fit.
pub fn curve(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    let (fit, link) = binary_fit(ctx, &args, "curve")?;
    let likelihood = fit.likelihood.as_deref().expect("a binary fit");
    let kind = match args.get(TYPE) {
        Some(Value::Word(word)) if word == "roc" || word == "pr" => word.clone(),
        _ => {
            return Err(fail(
                Diagnostic::error("Z0406", "`curve` needs `type:`")
                    .in_file(ctx.script)
                    .primary(ctx.callee_span, "`type:` is missing")
                    .help("the ROC curve is `type: roc`, the precision–recall curve `type: pr`"),
            ));
        }
    };
    let rows = rows_of(ctx, &fit, link, args.get(NEWDATA), NEWDATA, "curve")?;
    let outcome = outcome_name(&fit);
    let Some(curve) = roc(&rows.scores, &rows.outcomes, rows.weights.as_deref()) else {
        return Err(fail(
            Diagnostic::error(
                "Z0401",
                format!("the rows hold only one value of `{outcome}`, so there is no curve"),
            )
            .in_file(ctx.script)
            .primary(
                ctx.span_of(if rows.of_newdata { NEWDATA } else { 0 }),
                "no row with the other outcome",
            )
            .help("a curve sets the rows with a 1 against the rows with a 0, and needs both"),
        ));
    };
    // The lines under the title: the model, when the title names the fit by its binding; the
    // rows, and how many are ones.
    let mut header = Vec::new();
    if fit.name.is_some() {
        header.push(format!(
            "{} \u{b7} {} \u{b7} {}, {}",
            fit.method, fit.formula, likelihood.family, likelihood.link
        ));
    }
    header.push(rows_line(&fit, &rows, &outcome, curve.ones, curve.noughts));
    let points = curve.thresholds.len();
    let mut after = vec![format!(
        "the curve has {} {}, one for each distinct fitted probability; `estimates()` gives them and `plot()` draws the curve",
        fixed_grouped(points as f64, 0),
        if points == 1 { "point" } else { "points" }
    )];
    let prevalence = curve.ones / (curve.ones + curve.noughts);
    let (title, estimate, statistic) = if kind == "pr" {
        after.push(format!(
            "a ranking at random has a precision of {}, the share of ones among the rows",
            zeff_core::display::fixed(prevalence, 4)
        ));
        (
            "precision\u{2013}recall",
            Estimate {
                reached: None,
                std_error: None,
                label: "average precision".to_string(),
                value: curve.average_precision,
                ci: None,
                decimals: 4,
            },
            Statistic {
                name: "AP".to_string(),
                value: curve.average_precision,
                df: Vec::new(),
            },
        )
    } else {
        // DeLong's interval at the level of the fit, kept within nought and one. It reads
        // the rows as observations: without weights, or with weights that count them.
        let counted = !matches!(
            fit.weight_kind,
            Some(
                zeff_numeric::order::WeightKind::Sampling
                    | zeff_numeric::order::WeightKind::Analytic
            )
        ) || rows.weights.is_none();
        let std_error = curve.std_error.filter(|_| counted);
        let ci = std_error.map(|se| {
            let z = zeff_numeric::special::normal_quantile((1.0 - fit.level) / 2.0, true);
            (
                (curve.area - z * se).max(0.0),
                (curve.area + z * se).min(1.0),
            )
        });
        if ci.is_some() {
            after.push("the interval is DeLong's, from the placements of the ones among the noughts and of the noughts among the ones".to_string());
        } else if !counted {
            after.push("no interval under sampling weights: DeLong's variance takes each row as one observation".to_string());
        } else {
            after.push("no interval: it needs at least two rows of each outcome".to_string());
        }
        (
            "ROC",
            Estimate {
                reached: None,
                std_error,
                label: "area under the curve".to_string(),
                value: curve.area,
                ci,
                decimals: 4,
            },
            Statistic {
                name: "AUC".to_string(),
                value: curve.area,
                df: Vec::new(),
            },
        )
    };
    Ok(Value::TestResult(Rc::new(TestResult {
        method: "curve".to_string(),
        title: format!(
            "curve \u{b7} {} \u{b7} {title}",
            fit.name.clone().unwrap_or_else(|| fit.formula.clone())
        ),
        hypotheses: None,
        alternative: Alternative::TwoSided,
        header,
        table: None,
        estimate: Some(estimate),
        statistic,
        p_value: f64::NAN,
        terms: Vec::new(),
        effect: None,
        level: fit.level,
        alpha: None,
        after,
        notes: Vec::new(),
        n: rows.n,
        dropped: rows.dropped,
        follow_up: Some(Rc::new(FollowUp::Curve {
            kind,
            thresholds: curve.thresholds,
            sensitivity: curve.sensitivity,
            specificity: curve.specificity,
            precision: curve.precision,
            prevalence,
        })),
    })))
}

#[cfg(test)]
mod tests {
    use super::roc;

    #[test]
    fn the_curve_of_a_few_rows_by_hand() {
        // Scores 0.9 (one), 0.8 (nought), 0.8 (one), 0.3 (nought), 0.1 (one).
        let scores = [0.9, 0.8, 0.8, 0.3, 0.1];
        let outcomes = [1.0, 0.0, 1.0, 0.0, 1.0];
        let curve = roc(&scores, &outcomes, None).expect("both outcomes");
        assert_eq!(curve.thresholds, [0.9, 0.8, 0.3, 0.1]);
        assert_eq!(curve.sensitivity, [1.0 / 3.0, 2.0 / 3.0, 2.0 / 3.0, 1.0]);
        assert_eq!(curve.specificity, [1.0, 0.5, 0.0, 0.0]);
        // Of the six pairs of a one and a nought: 0.9 beats both (2), the tied 0.8 beats 0.3
        // and ties 0.8 (1.5), 0.1 beats none: 3.5 of 6.
        assert_eq!(curve.area, 3.5 / 6.0);
        assert_eq!((curve.ones, curve.noughts), (3.0, 2.0));
    }

    #[test]
    fn the_standard_error_and_the_average_precision_by_hand() {
        let scores = [0.9, 0.8, 0.8, 0.3, 0.1];
        let outcomes = [1.0, 0.0, 1.0, 0.0, 1.0];
        let curve = roc(&scores, &outcomes, None).expect("both outcomes");
        // The placements of the ones among the noughts: 1, 3/4 and 0, of mean 7/12 and
        // variance 39/144; of the noughts among the ones: 1/2 and 2/3, of variance 2/144.
        // DeLong's variance is 39/144 / 3 + 2/144 / 2 = 7/72.
        let se = curve.std_error.expect("two of each outcome");
        assert!((se - (7.0f64 / 72.0).sqrt()).abs() < 1e-15, "{se}");
        // At the four thresholds the ones at or above are 1, 2, 2 and 3 of 1, 3, 4 and 5
        // rows; the recall gains a third at the first, the second and the last.
        assert_eq!(curve.precision, [1.0, 2.0 / 3.0, 0.5, 0.6]);
        assert!((curve.average_precision - 34.0 / 45.0).abs() < 1e-15);
        // One row of an outcome: no variance to divide.
        let lone = roc(&[0.9, 0.2, 0.1], &[1.0, 0.0, 0.0], None).expect("both outcomes");
        assert_eq!(lone.std_error, None);
        // A score that parts the outcomes: the area is one, with no error, and so is the
        // average precision.
        let apart = roc(&[0.1, 0.2, 0.8, 0.9], &[0.0, 0.0, 1.0, 1.0], None).unwrap();
        assert_eq!((apart.std_error, apart.average_precision), (Some(0.0), 1.0));
    }

    #[test]
    fn weights_count_rows_as_copies_do() {
        let scores = [0.9, 0.8, 0.8, 0.3, 0.1];
        let outcomes = [1.0, 0.0, 1.0, 0.0, 1.0];
        let weights = [2.0, 1.0, 3.0, 2.0, 1.0];
        let weighted = roc(&scores, &outcomes, Some(&weights)).expect("both outcomes");
        let (mut s, mut y) = (Vec::new(), Vec::new());
        for row in 0..scores.len() {
            for _ in 0..weights[row] as usize {
                s.push(scores[row]);
                y.push(outcomes[row]);
            }
        }
        assert_eq!(weighted, roc(&s, &y, None).expect("both outcomes"));
    }

    #[test]
    fn one_outcome_alone_has_no_curve() {
        assert!(roc(&[0.2, 0.7], &[1.0, 1.0], None).is_none());
        assert!(roc(&[0.2, 0.7], &[0.0, 0.0], None).is_none());
        assert!(roc(&[], &[], None).is_none());
    }

    #[test]
    fn a_perfect_and_a_useless_score() {
        let outcomes = [0.0, 0.0, 1.0, 1.0];
        assert_eq!(
            roc(&[0.1, 0.2, 0.8, 0.9], &outcomes, None).unwrap().area,
            1.0
        );
        assert_eq!(
            roc(&[0.9, 0.8, 0.2, 0.1], &outcomes, None).unwrap().area,
            0.0
        );
        assert_eq!(
            roc(&[0.5, 0.5, 0.5, 0.5], &outcomes, None).unwrap().area,
            0.5
        );
    }
}
