//! `fit.calibration(bins:)` (catalogue row 702; open decision #218, the second move; release
//! 0.10.0, step 38): the calibration table of a binary fit, with the Hosmer–Lemeshow
//! statistic.
//!
//! A model that discriminates well may still give probabilities that are too high or too low.
//! The table sets them against what happened: the rows are grouped by their fitted
//! probability, and in each group the ones observed stand beside the ones expected, which is
//! the sum of the fitted probabilities of the group, and the noughts likewise.
//!
//! The groups are those of Hosmer and Lemeshow's "deciles of risk", parted as R's
//! `ResourceSelection::hoslem.test` parts them: at the quantiles of the fitted probabilities
//! at k / bins (R's default quantile, its type 7), each group closed on the right and the
//! first on the left as well. Two things are added where that rule has no answer. Where many
//! rows share a fitted probability two quantiles can be equal, at which R stops ("'breaks'
//! are not unique"); here they are taken once, which leaves fewer groups. And a group between
//! two quantiles may hold no row, which in R makes the statistic 0 / 0; here such a group is
//! left out. The statistic is the sum over the groups, for the ones and for the noughts, of
//! (observed − expected)² / expected, referred to the chi-square distribution on the number
//! of groups less two.
//!
//! Under frequency weights a row counts as so many, and everything is as on the rows written
//! out. Under sampling weights a row is not one observation and the statistic has no
//! chi-square distribution, so the fit is refused.

use crate::rows::{binary_fit, counted, outcome_name, rows_line, rows_of};
use std::rc::Rc;
use zeff_core::display::fixed;
use zeff_core::runtime::{Args, CallContext, Fail, fail};
use zeff_core::value::{
    Align, Alternative, Estimate, Hypotheses, Statistic, Table, TermTest, TestResult, Value,
};
use zeff_diagnostics::Diagnostic;
use zeff_numeric::order::WeightKind;

const BINS: usize = 1;

/// One group of the table: the fitted probabilities it holds, from the lowest to the
/// highest, how many rows, how many of them ones, and how many ones the model expects.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Group {
    pub low: f64,
    pub high: f64,
    pub n: f64,
    pub ones: f64,
    pub expected: f64,
}

impl Group {
    /// What the group adds to the statistic: (O − E)² / E for the ones and for the noughts.
    pub fn contribution(&self) -> f64 {
        let (noughts, expected_noughts) = (self.n - self.ones, self.n - self.expected);
        let part =
            |observed: f64, expected: f64| (observed - expected) * (observed - expected) / expected;
        part(self.ones, self.expected) + part(noughts, expected_noughts)
    }
}

/// The calibration of fitted probabilities against 0/1 outcomes.
#[derive(Debug, Clone, PartialEq)]
pub struct Calibration {
    /// The groups that hold a row, from the lowest fitted probabilities to the highest.
    pub groups: Vec<Group>,
    /// The Hosmer–Lemeshow statistic, its degrees of freedom and its p-value; `NaN` with
    /// fewer than three groups, where there is no degree of freedom.
    pub statistic: f64,
    pub df: usize,
    pub p_value: f64,
}

/// R's default quantile (type 7) of values given in rising order with how many rows each
/// counts, at the probability `p`: the value at the place `1 + (N − 1) p` among the rows
/// written out, between its two neighbours where the place is no whole number. The rule and
/// its arithmetic are the kernel's, which are R 4.6.0's to the bit: a place is taken as it is
/// computed, so that a row is on the side of a group's end where R has it, and between two
/// rows of one value the quantile is that value.
fn quantile(values: &[f64], through: &[f64], total: f64, p: f64) -> f64 {
    // The value at place `j`, counted from one, among the rows written out.
    let at = |j: f64| {
        let i = through.partition_point(|c| *c <= j - 1.0);
        values[i.min(values.len() - 1)]
    };
    zeff_numeric::order::default_quantile(total, p, at)
}

/// The calibration table of `scores` against `outcomes` (1 for a one, anything else a
/// nought) in `bins` groups, each row counted by its weight when `weights` are given.
pub fn calibrate(
    scores: &[f64],
    outcomes: &[f64],
    weights: Option<&[f64]>,
    bins: usize,
) -> Calibration {
    let weight = |row: usize| weights.map_or(1.0, |w| w[row]);
    let mut order: Vec<usize> = (0..scores.len()).collect();
    order.sort_by(|&a, &b| scores[a].total_cmp(&scores[b]).then(a.cmp(&b)));
    // The distinct scores in rising order, with the count of rows through each.
    let (mut values, mut through): (Vec<f64>, Vec<f64>) = (Vec::new(), Vec::new());
    let mut running = 0.0;
    for &row in &order {
        running += weight(row);
        if values.last() == Some(&scores[row]) {
            *through.last_mut().expect("a value") = running;
        } else {
            values.push(scores[row]);
            through.push(running);
        }
    }
    let total = running;
    // The upper ends of the groups: the quantiles at k / bins, each taken once.
    let by = 1.0 / bins as f64;
    let mut ends: Vec<f64> = (1..bins)
        .map(|k| quantile(&values, &through, total, k as f64 * by))
        .collect();
    ends.dedup();
    let mut groups: Vec<Group> = Vec::new();
    let mut at = 0;
    for k in 0..=ends.len() {
        let mut members: Vec<usize> = Vec::new();
        while at < order.len() && (k == ends.len() || scores[order[at]] <= ends[k]) {
            members.push(order[at]);
            at += 1;
        }
        if members.is_empty() {
            continue;
        }
        let sum = |pick: &dyn Fn(usize) -> f64| {
            zeff_kernels::sum(&members.iter().map(|r| pick(*r)).collect::<Vec<f64>>())
        };
        groups.push(Group {
            low: scores[members[0]],
            high: scores[members[members.len() - 1]],
            n: sum(&|r| weight(r)),
            ones: sum(&|r| if outcomes[r] == 1.0 { weight(r) } else { 0.0 }),
            expected: sum(&|r| weight(r) * scores[r]),
        });
    }
    let (statistic, df, p_value) = if groups.len() >= 3 {
        let parts: Vec<f64> = groups.iter().map(Group::contribution).collect();
        let statistic = zeff_kernels::sum(&parts);
        let df = groups.len() - 2;
        let p_value =
            zeff_numeric::special::incomplete_gamma(df as f64 / 2.0, statistic / 2.0).upper;
        (statistic, df, p_value)
    } else {
        (f64::NAN, 0, f64::NAN)
    };
    Calibration {
        groups,
        statistic,
        df,
        p_value,
    }
}

/// `fit.calibration(bins: 10)`: the calibration table of a binary fit on the rows it used,
/// and the Hosmer–Lemeshow test of it.
pub fn calibration(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    let (fit, link) = binary_fit(ctx, &args, "calibration")?;
    let likelihood = fit.likelihood.as_deref().expect("a binary fit");
    let bins = match args.get(BINS) {
        None | Some(Value::Na) => 10,
        Some(Value::Int(bins)) if *bins >= 3 => *bins as usize,
        Some(Value::Int(bins)) => {
            return Err(fail(
                Diagnostic::error(
                    "Z0401",
                    format!("`bins:` is a whole number of 3 or more, but this is {bins}"),
                )
                .in_file(ctx.script)
                .primary(ctx.span_of(BINS), "too few groups")
                .help("the test has as many degrees of freedom as groups less two. Ten groups is the usual number"),
            ));
        }
        Some(other) => {
            return Err(fail(
                Diagnostic::error(
                    "Z0401",
                    format!(
                        "`bins:` of `calibration` is a whole number, but this is {}",
                        other.type_word()
                    ),
                )
                .in_file(ctx.script)
                .primary(ctx.span_of(BINS), other.type_word()),
            ));
        }
    };
    if fit.weights.is_some() && fit.weight_kind != Some(WeightKind::Frequency) {
        return Err(fail(
            Diagnostic::error(
                "Z0401",
                "`calibration` takes each row as one observation, and this fit has sampling weights",
            )
            .in_file(ctx.script)
            .primary(ctx.span_of(0), "a fit with sampling weights")
            .help("the Hosmer\u{2013}Lemeshow statistic has its chi-square distribution for rows that are observations. Frequency weights count as such, `weight_type: frequency`"),
        ));
    }
    let rows = rows_of(ctx, &fit, link, None, BINS, "calibration")?;
    let outcome = outcome_name(&fit);
    let found = calibrate(&rows.scores, &rows.outcomes, rows.weights.as_deref(), bins);
    if found.groups.len() < 3 {
        return Err(fail(
            Diagnostic::error(
                "Z0401",
                format!(
                    "the fitted probabilities of `{outcome}` fall into {}, and the test needs three or more",
                    if found.groups.len() == 1 { "1 group".to_string() } else { format!("{} groups", found.groups.len()) }
                ),
            )
            .in_file(ctx.script)
            .primary(ctx.span_of(0), "too few distinct fitted probabilities")
            .help("rows with the same fitted probability stay in one group. A model with one regressor of two values has two groups and nothing to test"),
        ));
    }
    let (ones, total): (f64, f64) = found
        .groups
        .iter()
        .fold((0.0, 0.0), |(o, n), g| (o + g.ones, n + g.n));
    let mut header = Vec::new();
    if fit.name.is_some() {
        header.push(format!(
            "{}: {}, {}, {}",
            fit.method, fit.formula, likelihood.family, likelihood.link
        ));
    }
    header.push(rows_line(&fit, &rows, &outcome, ones, total - ones));
    // The table: a group to a row, from the lowest fitted probabilities to the highest.
    let table = Table {
        behind: None,
        title: String::new(),
        before: Vec::new(),
        columns: vec![
            ("group".to_string(), Align::Right),
            ("fitted probability".to_string(), Align::Left),
            ("N".to_string(), Align::Right),
            (format!("{outcome} 1"), Align::Right),
            ("expected".to_string(), Align::Right),
            (format!("{outcome} 0"), Align::Right),
            ("expected".to_string(), Align::Right),
        ],
        rows: found
            .groups
            .iter()
            .enumerate()
            .map(|(k, g)| {
                vec![
                    (k + 1).to_string(),
                    format!("{} to {}", fixed(g.low, 4), fixed(g.high, 4)),
                    counted(g.n),
                    counted(g.ones),
                    zeff_core::display::fixed_grouped(g.expected, 1),
                    counted(g.n - g.ones),
                    zeff_core::display::fixed_grouped(g.n - g.expected, 1),
                ]
            })
            .collect(),
        after: Vec::new(),
        more: Vec::new(),
        rules: Vec::new(),
    };
    let mut after = Vec::new();
    if found.groups.len() < bins {
        after.push(format!(
            "{} groups and not {bins}: rows with the same fitted probability stay in one group",
            found.groups.len()
        ));
    }
    // A row of the result for each group: read by `estimates()`.
    let terms = found
        .groups
        .iter()
        .enumerate()
        .map(|(k, g)| TermTest {
            term: format!("group {}", k + 1),
            statistic: Statistic {
                name: "chi2".to_string(),
                value: g.contribution(),
                df: Vec::new(),
            },
            p_value: f64::NAN,
            effect: None,
            estimate: Some(Estimate {
                reached: None,
                std_error: None,
                label: "observed less expected".to_string(),
                value: g.ones - g.expected,
                ci: None,
                decimals: 1,
            }),
            std_error: None,
        })
        .collect();
    Ok(Value::TestResult(Rc::new(TestResult {
        method: "calibration".to_string(),
        title: format!(
            "calibration: {}, Hosmer\u{2013}Lemeshow",
            fit.name.clone().unwrap_or_else(|| fit.formula.clone())
        ),
        hypotheses: Some(Hypotheses {
            h0: format!(
                "in every group of fitted probability, `{outcome}` is 1 as often in the population as the model says"
            ),
            h1: format!(
                "in some group, `{outcome}` is 1 more or less often in the population than the model says"
            ),
            symbols: None,
        }),
        alternative: Alternative::TwoSided,
        header,
        table: Some(table),
        estimate: None,
        statistic: Statistic {
            name: "chi2".to_string(),
            value: found.statistic,
            df: vec![found.df as f64],
        },
        p_value: found.p_value,
        terms,
        effect: None,
        level: fit.level,
        alpha: Some(((1.0 - fit.level) * 1e10).round() / 1e10),
        after,
        notes: Vec::new(),
        n: rows.n,
        dropped: rows.dropped,
        follow_up: None,
    })))
}

#[cfg(test)]
mod tests {
    use super::{calibrate, quantile};

    #[test]
    fn the_quantile_is_r_s_default() {
        // quantile(c(1, 2, 4, 8, 16), c(0.25, 0.5, 0.6)) in R: 2, 4, 5.6.
        let values = [1.0, 2.0, 4.0, 8.0, 16.0];
        let through = [1.0, 2.0, 3.0, 4.0, 5.0];
        assert_eq!(quantile(&values, &through, 5.0, 0.25), 2.0);
        assert_eq!(quantile(&values, &through, 5.0, 0.5), 4.0);
        assert!((quantile(&values, &through, 5.0, 0.6) - 5.6).abs() < 1e-15);
        // Rows that count twice are two rows: quantile(c(1, 1, 3, 3), 0.5) is 2.
        assert_eq!(quantile(&[1.0, 3.0], &[2.0, 4.0], 4.0, 0.5), 2.0);
        // Between two rows of one value the quantile is that value exactly, whatever the
        // share: 0.7 of 0.33221692 and 0.3 of it would not sum to it.
        let v = 0.332_216_92_f64;
        for p in [0.2, 0.3, 0.37, 0.8] {
            assert_eq!(
                quantile(&[0.1, v, 0.9], &[1.0, 9.0, 10.0], 10.0, p),
                v,
                "{p}"
            );
        }
        // The highest quantile is the highest value: quantile(c(1, 2, 4, 8, 16), 1) is 16. Its
        // place is the last, and the place after it, which the rule looks at, is the last too.
        assert_eq!(quantile(&values, &through, 5.0, 1.0), 16.0);
        // The place is taken as it is computed, counted from one. Three tenths of ten rows on
        // is 3.0000000000000004, and one more is 4 exactly, so the quantile is the fourth
        // value to the last bit, with no share of the fifth. In R,
        // quantile(2^(0:10), 3 * (1 / 10)) and quantile(2^(0:5), 3 * (1 / 5)) are 8.
        let powers: Vec<f64> = (0..18).map(|k| f64::from(1u32 << k)).collect();
        let places: Vec<f64> = (1..=18).map(f64::from).collect();
        let three_tenths = 3.0 * (1.0 / 10.0);
        assert!(10.0 * three_tenths > 3.0);
        assert_eq!(
            quantile(&powers[..11], &places[..11], 11.0, three_tenths),
            8.0
        );
        let three_fifths = 3.0 * (1.0 / 5.0);
        assert!(5.0 * three_fifths > 3.0);
        assert_eq!(quantile(&powers[..6], &places[..6], 6.0, three_fifths), 8.0);
        // Three seventeenths of seventeen rows on is 2.9999999999999996: the place is a hair
        // below the fourth row, and so is the quantile, with no allowance for the rounding.
        // In R, quantile(2^(0:17), 3 * (1 / 17)) is 7.9999999999999982, and the fourth row
        // is above that end, in the next group.
        let three_seventeenths = 3.0 * (1.0 / 17.0);
        assert!(17.0 * three_seventeenths < 3.0);
        let end = quantile(&powers, &places, 18.0, three_seventeenths);
        assert_eq!(end.to_bits(), 7.999_999_999_999_998_f64.to_bits());
        assert!(end < 8.0);
        // Rows that count twice have the place of the rows written out: thirty-six rows, of
        // which the place 1 + 35 p is looked up among the counts through each value.
        let twice: Vec<f64> = places.iter().map(|k| 2.0 * k).collect();
        let written: Vec<f64> = powers.iter().flat_map(|v| [*v, *v]).collect();
        let one_by_one: Vec<f64> = (1..=36).map(f64::from).collect();
        for p in [0.0, 0.1, three_seventeenths, 0.5, 0.77, 1.0] {
            assert_eq!(
                quantile(&powers, &twice, 36.0, p).to_bits(),
                zeff_numeric::order::quantile(&written, p, 7)
                    .unwrap()
                    .to_bits(),
                "{p}"
            );
            assert_eq!(
                quantile(&powers, &twice, 36.0, p).to_bits(),
                quantile(&written, &one_by_one, 36.0, p).to_bits(),
                "{p}"
            );
        }
    }

    #[test]
    fn three_groups_by_hand() {
        // Nine rows in three groups of three, by their scores; the ones are 0, 1 and 3.
        let scores = [0.1, 0.1, 0.1, 0.5, 0.5, 0.5, 0.8, 0.8, 0.8];
        let outcomes = [0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 1.0];
        let found = calibrate(&scores, &outcomes, None, 3);
        assert_eq!(found.groups.len(), 3);
        let counts: Vec<(f64, f64)> = found.groups.iter().map(|g| (g.n, g.ones)).collect();
        assert_eq!(counts, [(3.0, 0.0), (3.0, 1.0), (3.0, 3.0)]);
        // Expected ones 0.3, 1.5 and 2.4. The statistic: (0.3² / 0.3 + 0.3² / 2.7)
        // + (0.5² / 1.5 + 0.5² / 1.5) + (0.6² / 2.4 + 0.6² / 0.6) = 1/3 + 1/3 + 3/4.
        assert!((found.statistic - (1.0 / 3.0 + 1.0 / 3.0 + 0.75)).abs() < 1e-14);
        assert_eq!(found.df, 1);
        // The upper tail of chi-square on one degree of freedom at 17/12.
        assert!(
            (found.p_value - 0.233_952_833_471).abs() < 1e-11,
            "{}",
            found.p_value
        );
    }

    #[test]
    fn rows_of_one_score_stay_together_and_an_empty_group_is_left_out() {
        // Two scores only: every inner quantile is one of them or lies between them, so of
        // ten groups asked for, two hold rows.
        let scores = [0.2, 0.2, 0.2, 0.2, 0.2, 0.2, 0.9, 0.9, 0.9, 0.9];
        let outcomes = [0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0];
        let found = calibrate(&scores, &outcomes, None, 10);
        assert_eq!(
            found
                .groups
                .iter()
                .map(|g| (g.n, g.ones))
                .collect::<Vec<_>>(),
            [(6.0, 1.0), (4.0, 3.0)]
        );
        // Two groups: no degree of freedom, and no test.
        assert!(found.statistic.is_nan() && found.p_value.is_nan());
    }

    #[test]
    fn a_frequency_weight_is_so_many_rows() {
        let scores = [0.1, 0.3, 0.35, 0.5, 0.6, 0.62, 0.8, 0.9];
        let outcomes = [0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 1.0];
        let weights = [3.0, 1.0, 2.0, 4.0, 1.0, 2.0, 3.0, 2.0];
        let (mut s, mut y) = (Vec::new(), Vec::new());
        for row in 0..scores.len() {
            for _ in 0..weights[row] as usize {
                s.push(scores[row]);
                y.push(outcomes[row]);
            }
        }
        for bins in [3, 4, 5, 10] {
            let weighted = calibrate(&scores, &outcomes, Some(&weights), bins);
            let written = calibrate(&s, &y, None, bins);
            assert_eq!(weighted.groups.len(), written.groups.len(), "{bins}");
            for (a, b) in weighted.groups.iter().zip(&written.groups) {
                assert_eq!((a.low, a.high, a.n, a.ones), (b.low, b.high, b.n, b.ones));
                assert!((a.expected - b.expected).abs() < 1e-12);
            }
            assert!(
                (weighted.statistic - written.statistic).abs() < 1e-12
                    || (weighted.statistic.is_nan() && written.statistic.is_nan())
            );
        }
    }
}
