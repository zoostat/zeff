//! `anova`, the one-way form (release 0.7.0, step 16; Language Reference, sections 4, 6 and
//! 10.2; open decision #91): the means of a numeric variable across the groups of `group:`.
//! Welch's F (1951), which does not assume equal variances, as R's `oneway.test` computes it,
//! unless `equal_var: true` asks for the classical F on the pooled within-group variance, as
//! R's `aov` and Stata's `oneway`, printed with its table of sums of squares. Either form
//! prints the hypotheses, a table of the groups with their counts, means and standard
//! deviations, F with its two degrees of freedom and the p-value from the upper tail of
//! `dist.f`, eta squared (the share of the total sum of squares that lies between the groups),
//! and the decision line. `effect:` puts omega squared or epsilon squared in the place of eta
//! squared (step 17b; open decision #99, question 2): both take the within-group mean square
//! off the numerator to correct eta squared's upward bias, and both are negative when the
//! classical F is below 1, which is printed as it is with a note. Frequency and analytic weights are taken through the shared sample
//! of `testing`; sampling weights are refused (Z0411). Rows with `NA` in the variable or the
//! grouping variable are dropped and counted in a note. The factorial form of the catalogue
//! row is step 17.

use std::rc::Rc;
use zeff_columns::{Column, ColumnType};
use zeff_core::display::fixed;
use zeff_core::runtime::{Args, CallContext, Fail, fail};
use zeff_core::value::{
    Align, Alternative, Distribution, Estimate, FollowUp, GroupMean, Hypotheses, Statistic, Table,
    TestResult, Value,
};
use zeff_diagnostics::{Diagnostic, count};

use crate::testing;
use crate::testing::{Sample, TestWeights};

/// The argument slots, in the order of the registration.
pub(crate) const VAR: usize = 1;
pub(crate) const GROUP: usize = 2;
pub(crate) const EQUAL_VAR: usize = 3;
pub(crate) const WEIGHTS: usize = 4;
pub(crate) const WEIGHT_TYPE: usize = 5;
pub(crate) const TYPE: usize = 6;
pub(crate) const EFFECT: usize = 7;

/// The level of the decision line: the test has no `level:`, so α is 0.05.
pub(crate) const LEVEL: f64 = 0.95;

/// One group as the F statistic sees it: its count (the weight sum under frequency weights),
/// its mean and its sample variance (`NaN` for a group of one).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroupSummary {
    pub n: f64,
    pub mean: f64,
    pub variance: f64,
    /// The mean less a constant shared by every group ([`Sample::mean_about`]): the sums of
    /// squares between the groups and the differences of two means are taken from these.
    pub centred: f64,
}

/// The effect size `effect:` names (open decision #99, question 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Eta,
    Omega,
    /// Omega squared computed from F alone, (F − 1) / (F + (df error + 1) / df effect), as
    /// Stata's `estat esize, omega` and R's `effectsize::F_to_omega2` give it (open decision
    /// #101). In the one-way form it is omega squared itself.
    OmegaF,
    Epsilon,
}

impl Effect {
    /// The name the result prints: `eta squared`.
    pub fn label(self) -> &'static str {
        match self {
            Effect::Eta => "eta squared",
            Effect::Omega => "omega squared",
            Effect::OmegaF => "omega squared from F",
            Effect::Epsilon => "epsilon squared",
        }
    }
}

/// The one-way analysis: F with its degrees of freedom and p-value, the sums of squares
/// between and within the groups, and the three effect sizes. Omega and epsilon squared come
/// from the ordinary decomposition whichever F is asked for, as eta squared does, and
/// `classical_f` is the F of that decomposition: below 1 exactly when the two are negative.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OneWay {
    pub f: f64,
    pub df1: f64,
    pub df2: f64,
    pub p: f64,
    pub ss_between: f64,
    pub ss_within: f64,
    pub eta_squared: f64,
    pub omega_squared: f64,
    pub epsilon_squared: f64,
    pub classical_f: f64,
}

impl OneWay {
    /// The effect size of `which`.
    pub fn effect(&self, which: Effect) -> f64 {
        match which {
            Effect::Eta => self.eta_squared,
            // One term: N − df effect is df error + 1, so the figure from F is omega squared.
            Effect::Omega | Effect::OmegaF => self.omega_squared,
            Effect::Epsilon => self.epsilon_squared,
        }
    }
}

/// Eta, omega and epsilon squared of a one-way decomposition over `k` groups and `n`
/// observations, with the classical F: SS between / SS total; (SS between − (k − 1) MS within)
/// / (SS total + MS within); (SS between − (k − 1) MS within) / SS total, which is the adjusted
/// R² of the one-way model.
fn effect_sizes(ss_between: f64, ss_within: f64, k: usize, n: f64) -> (f64, f64, f64, f64) {
    let total = ss_between + ss_within;
    let df_between = k as f64 - 1.0;
    let ms_within = ss_within / (n - k as f64);
    let corrected = ss_between - df_between * ms_within;
    (
        ss_between / total,
        corrected / (total + ms_within),
        corrected / total,
        (ss_between / df_between) / ms_within,
    )
}

/// Why the statistic cannot be computed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Undefined {
    /// Fewer than two groups.
    TooFewGroups,
    /// Welch's test: a group (by index) with fewer than two values.
    GroupOfOne(usize),
    /// Welch's test: a group (by index) whose values are all equal, which it cannot weight.
    GroupWithoutSpread(usize),
    /// The classical test: no degrees of freedom within the groups.
    NoResidualFreedom,
    /// The classical test: every value equal within its group, so the pooled variance is zero.
    NoPooledVariance,
}

/// The sums of squares between and within `groups` and the total count: Σ nᵢ(mᵢ − m)² and
/// Σ (nᵢ − 1)sᵢ², a group of one adding nothing within. The means are taken about a constant
/// shared by the groups, which changes no difference between them and keeps the digits that
/// means stored at the size of the values lose (NIST's SmLs07 to SmLs09: F to 4.4, 4.2 and
/// 4.2 digits, all that the stored values allow, where the means themselves gave 3.3, 3.3
/// and 3.2).
fn sums_of_squares(groups: &[GroupSummary]) -> (f64, f64, f64) {
    let n: f64 = groups.iter().map(|g| g.n).sum();
    let grand = groups.iter().map(|g| g.n * g.centred).sum::<f64>() / n;
    let between = groups
        .iter()
        .map(|g| g.n * (g.centred - grand) * (g.centred - grand))
        .sum();
    let within = groups
        .iter()
        .filter(|g| g.n > 1.0 && g.variance.is_finite())
        .map(|g| (g.n - 1.0) * g.variance)
        .sum();
    (between, within, n)
}

/// The upper tail of F on `df1` and `df2` at `f`.
pub(crate) fn upper_tail(f: f64, df1: f64, df2: f64) -> f64 {
    if f.is_nan() {
        return f64::NAN;
    }
    zeff_dist::families::cdf(
        &Distribution::Family {
            name: "f",
            params: vec![("df1", df1), ("df2", df2)],
        },
        f,
    )
    .upper
}

/// Welch's (1951) F over `groups`, as R's `oneway.test` with `var.equal = FALSE`: the groups
/// weighted by nᵢ/sᵢ², the second degrees of freedom from the dispersion of the weights.
pub fn welch(groups: &[GroupSummary]) -> Result<OneWay, Undefined> {
    let k = groups.len();
    if k < 2 {
        return Err(Undefined::TooFewGroups);
    }
    for (i, g) in groups.iter().enumerate() {
        if g.n < 2.0 {
            return Err(Undefined::GroupOfOne(i));
        }
        if g.variance.is_nan() || g.variance <= 0.0 || g.variance.is_infinite() {
            return Err(Undefined::GroupWithoutSpread(i));
        }
    }
    let kf = k as f64;
    let w: Vec<f64> = groups.iter().map(|g| g.n / g.variance).collect();
    let sum_w: f64 = w.iter().sum();
    // About the same constant, as in `sums_of_squares`.
    let weighted_mean = groups
        .iter()
        .zip(&w)
        .map(|(g, w)| w * g.centred)
        .sum::<f64>()
        / sum_w;
    let tmp = groups
        .iter()
        .zip(&w)
        .map(|(g, w)| {
            let d = 1.0 - w / sum_w;
            d * d / (g.n - 1.0)
        })
        .sum::<f64>()
        / (kf * kf - 1.0);
    let numerator = groups
        .iter()
        .zip(&w)
        .map(|(g, w)| w * (g.centred - weighted_mean) * (g.centred - weighted_mean))
        .sum::<f64>();
    let f = numerator / ((kf - 1.0) * (1.0 + 2.0 * (kf - 2.0) * tmp));
    let df1 = kf - 1.0;
    let df2 = 1.0 / (3.0 * tmp);
    let (ss_between, ss_within, n) = sums_of_squares(groups);
    let (eta_squared, omega_squared, epsilon_squared, classical_f) =
        effect_sizes(ss_between, ss_within, k, n);
    Ok(OneWay {
        f,
        df1,
        df2,
        p: upper_tail(f, df1, df2),
        ss_between,
        ss_within,
        eta_squared,
        omega_squared,
        epsilon_squared,
        classical_f,
    })
}

/// The classical F over `groups` on the pooled within-group variance, as R's `aov` and
/// `oneway.test` with `var.equal = TRUE`.
pub fn classical(groups: &[GroupSummary]) -> Result<OneWay, Undefined> {
    let k = groups.len();
    if k < 2 {
        return Err(Undefined::TooFewGroups);
    }
    let (ss_between, ss_within, n) = sums_of_squares(groups);
    let df1 = (k - 1) as f64;
    let df2 = n - k as f64;
    if df2 < 1.0 {
        return Err(Undefined::NoResidualFreedom);
    }
    if ss_within.is_nan() || ss_within <= 0.0 || ss_within.is_infinite() {
        return Err(Undefined::NoPooledVariance);
    }
    let (eta_squared, omega_squared, epsilon_squared, f) =
        effect_sizes(ss_between, ss_within, k, n);
    Ok(OneWay {
        f,
        df1,
        df2,
        p: upper_tail(f, df1, df2),
        ss_between,
        ss_within,
        eta_squared,
        omega_squared,
        epsilon_squared,
        classical_f: f,
    })
}

/// The subscript of a group count in the symbolic hypothesis: `μ₁ = μ₂ = … = μ₁₂`.
fn subscript(n: usize) -> String {
    const DIGITS: [char; 10] = ['₀', '₁', '₂', '₃', '₄', '₅', '₆', '₇', '₈', '₉'];
    n.to_string()
        .chars()
        .map(|c| DIGITS[c.to_digit(10).unwrap_or(0) as usize])
        .collect()
}

/// `μ₁ = μ₂ = … = μ_k` for k groups: every mean written out up to three, an ellipsis beyond.
fn symbols(k: usize) -> String {
    if k <= 3 {
        (1..=k)
            .map(|i| format!("μ{}", subscript(i)))
            .collect::<Vec<_>>()
            .join(" = ")
    } else {
        format!("μ₁ = μ₂ = … = μ{}", subscript(k))
    }
}

/// A tested variable must be numeric (Bool, Int or Float), as section 3.6 reads a Bool as 0/1.
fn numeric(ctx: &CallContext<'_>, name: &str, column: &Column, slot: usize) -> Result<(), Fail> {
    match column.ty() {
        ColumnType::Bool | ColumnType::Int | ColumnType::Float => Ok(()),
        other => Err(fail(
            Diagnostic::error(
                "Z0401",
                format!(
                    "`anova` compares means, so `{name}` must be a Bool, Int or Float variable, but it is a {}",
                    other.name()
                ),
            )
            .in_file(ctx.script)
            .primary(ctx.span_of(slot), "not a numeric variable")
            .help("a test of a text or category variable's frequencies is `chi2_test`"),
        )),
    }
}

/// N as a count when whole (the usual case), to one decimal under analytic weights that are
/// not.
pub(crate) fn count_text(n: f64) -> String {
    if n.fract() == 0.0 {
        count(n as u64)
    } else {
        fixed(n, 1)
    }
}

/// The error for a statistic that cannot be computed, naming the group where one is at fault.
fn undefined(
    ctx: &CallContext<'_>,
    why: Undefined,
    var: &str,
    group_name: &str,
    labels: &[String],
    groups: &[GroupSummary],
) -> Fail {
    let diagnostic = match why {
        Undefined::TooFewGroups => Diagnostic::error(
            "Z0401",
            format!(
                "`group:` of `anova` has {}, but the test compares two or more",
                if groups.is_empty() {
                    "no value"
                } else {
                    "one level"
                }
            ),
        )
        .primary(ctx.span_of(GROUP), format!("`{group_name}`"))
        .help("the groups are the values of the variable among the rows kept. `where` or `recode` may give more"),
        Undefined::GroupOfOne(i) => Diagnostic::error(
            "Z0401",
            format!(
                "Welch's `anova` needs at least two values of `{var}` in every group, but {} has {}",
                labels[i],
                if groups[i].n == 0.0 {
                    "none".to_string()
                } else if groups[i].n == 1.0 {
                    "one".to_string()
                } else {
                    count_text(groups[i].n)
                }
            ),
        )
        .primary(ctx.span_of(VAR), "a group of one")
        .help("`equal_var: true` pools the variance across the groups and admits a group of one, or leave the group out with `where`"),
        Undefined::GroupWithoutSpread(i) => Diagnostic::error(
            "Z0401",
            format!(
                "the values of `{var}` in {} are all equal, so Welch's `anova` cannot weight that group",
                labels[i]
            ),
        )
        .primary(ctx.span_of(VAR), "no variation in one group")
        .help("`equal_var: true` pools the variance across the groups, or leave the group out with `where`"),
        Undefined::NoResidualFreedom => Diagnostic::error(
            "Z0401",
            format!(
                "`anova` with `equal_var: true` needs more values than groups, but there are {} values in {} groups",
                count_text(groups.iter().map(|g| g.n).sum()),
                count(groups.len() as u64)
            ),
        )
        .primary(ctx.span_of(VAR), "no degrees of freedom within the groups")
        .help("a group of one carries no variance. The pooled variance needs at least one group of two or more"),
        Undefined::NoPooledVariance => Diagnostic::error(
            "Z0401",
            format!(
                "the values of `{var}` are all equal within every group, so the pooled variance is zero and F is undefined"
            ),
        )
        .primary(ctx.span_of(VAR), "no variation within the groups")
        .help("a test of means needs values that differ within a group"),
    };
    fail(diagnostic.in_file(ctx.script))
}

/// `effect:` of `anova`: eta squared unless omega, omega from F or epsilon is asked for.
pub(crate) fn effect(ctx: &CallContext<'_>, args: &Args) -> Result<Effect, Fail> {
    match args.get(EFFECT) {
        None | Some(Value::Na) => Ok(Effect::Eta),
        Some(Value::Word(w)) if w == "eta" => Ok(Effect::Eta),
        Some(Value::Word(w)) if w == "omega" => Ok(Effect::Omega),
        Some(Value::Word(w)) if w == "omega_f" => Ok(Effect::OmegaF),
        Some(Value::Word(w)) if w == "epsilon" => Ok(Effect::Epsilon),
        Some(_) => Err(testing::internal(
            ctx,
            "an effect size that is not one of the four words",
        )),
    }
}

/// `data.anova(var, group:, equal_var:, weights:, weight_type:, effect:)`, the one-way form, and
/// the way in to the factorial form, `data.anova(y ~ a * b, type:, effect:)`, of
/// `anova_factorial`.
pub fn anova(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    let Some(Value::Frame(frame)) = args.get(0) else {
        return Err(testing::internal(
            ctx,
            "`anova` reached its body without a frame",
        ));
    };
    let frame = frame.clone();
    // A formula in the place of the variable is the factorial form.
    if let Some(Value::Formula(formula)) = args.get(VAR) {
        let formula = formula.clone();
        return crate::anova_factorial::anova(ctx, &args, &frame, &formula);
    }
    if args.get(TYPE).is_some() {
        return Err(fail(
            Diagnostic::error(
                "Z0401",
                "`type:` belongs to the factorial form of `anova`, which takes a formula",
            )
            .in_file(ctx.script)
            .primary(ctx.span_of(TYPE), "not used with a variable and `group:`")
            .help("write the model as a formula, `anova(y ~ a * b, type: 3)`. The one-way test of a variable has one term and no type of sums of squares"),
        ));
    }
    let Some((var, column)) = testing::variable(ctx, &frame, &args, VAR)? else {
        return Err(testing::internal(ctx, "`anova` has no variable"));
    };
    numeric(ctx, &var, column, VAR)?;
    let Some((group_name, group_column)) = testing::variable(ctx, &frame, &args, GROUP)? else {
        return Err(fail(
            Diagnostic::error(
                "Z0401",
                "`anova` compares the means of the groups of `group:`, which is missing",
            )
            .in_file(ctx.script)
            .primary(ctx.callee_span, "no `group:`")
            .help("write `anova(var, group: g)`. A test of one mean against a value is `t_test` with `mu:`"),
        ));
    };
    let equal_var = matches!(args.get(EQUAL_VAR), Some(Value::Bool(true)));
    let which = effect(ctx, &args)?;
    let weights: Option<TestWeights> =
        testing::weights(ctx, &frame, &args, WEIGHTS, WEIGHT_TYPE, "anova")?;
    let (rows, dropped) = testing::complete_rows(
        ctx,
        &frame,
        &[(&var, column), (&group_name, group_column)],
        weights.as_ref(),
    );
    testing::not_oversized(ctx, &var, column, &rows, VAR)?;
    let found = testing::groups(ctx, group_column, &group_name, GROUP, "anova")?;
    let mut labels: Vec<String> = Vec::new();
    let mut samples: Vec<Sample> = Vec::new();
    for group in found {
        let kept: Vec<usize> = group
            .rows
            .iter()
            .copied()
            .filter(|r| rows.binary_search(r).is_ok())
            .collect();
        let sample = Sample::of(column, &kept, weights.as_ref());
        if !sample.values.is_empty() {
            labels.push(group.label);
            samples.push(sample);
        }
    }
    // The constant the means are taken about: the first value of the outcome.
    let constant = samples
        .first()
        .and_then(|s| s.values.first())
        .copied()
        .unwrap_or(0.0);
    let summaries: Vec<GroupSummary> = samples
        .iter()
        .map(|s| GroupSummary {
            n: s.n(),
            mean: s.mean(),
            variance: s.variance(),
            centred: s.mean_about(constant),
        })
        .collect();
    let test = if equal_var {
        classical(&summaries)
    } else {
        welch(&summaries)
    }
    .map_err(|why| undefined(ctx, why, &var, &group_name, &labels, &summaries))?;
    let k = summaries.len();
    let n: f64 = summaries.iter().map(|g| g.n).sum();
    let table_rows: Vec<Vec<String>> = labels
        .iter()
        .zip(&summaries)
        .map(|(label, g)| {
            vec![
                label.clone(),
                count_text(g.n),
                fixed(g.mean, 3),
                if g.variance.is_finite() {
                    fixed(g.variance.sqrt(), 3)
                } else {
                    "NA".to_string()
                },
            ]
        })
        .collect();
    // Under `equal_var: true` the classical table of sums of squares follows the groups.
    let more = if equal_var {
        let ss_total = test.ss_between + test.ss_within;
        vec![Table {
            behind: None,
            title: String::new(),
            before: Vec::new(),
            columns: vec![
                ("source".to_string(), Align::Left),
                ("df".to_string(), Align::Right),
                ("SS".to_string(), Align::Right),
                ("MS".to_string(), Align::Right),
            ],
            rows: vec![
                vec![
                    "between groups".to_string(),
                    count_text(test.df1),
                    fixed(test.ss_between, 3),
                    fixed(test.ss_between / test.df1, 3),
                ],
                vec![
                    "within groups".to_string(),
                    count_text(test.df2),
                    fixed(test.ss_within, 3),
                    fixed(test.ss_within / test.df2, 3),
                ],
                vec![
                    "total".to_string(),
                    count_text(test.df1 + test.df2),
                    fixed(ss_total, 3),
                    String::new(),
                ],
            ],
            after: Vec::new(),
            more: Vec::new(),
            rules: vec![2],
        }]
    } else {
        Vec::new()
    };
    let variant = if equal_var { "classical" } else { "Welch" };
    let size = test.effect(which);
    // Omega and epsilon squared are negative when the classical F is below 1: printed as they
    // are (open decision #99, the ruling on negative values), with a note saying why.
    if size < 0.0 {
        ctx.message(Diagnostic::plain_note(if equal_var {
            format!(
                "F is below 1, so {} is negative. Read it as no evidence of an effect",
                which.label()
            )
        } else {
            format!(
                "the classical F of the same sums of squares is {}, below 1, so {} is negative. Read it as no evidence of an effect",
                fixed(test.classical_f, 3),
                which.label()
            )
        }));
    }
    let formula = match which {
        Effect::Eta => "eta squared = SS between / SS total",
        Effect::Omega => {
            "omega squared = (SS between − (k − 1) MS within) / (SS total + MS within)"
        }
        Effect::OmegaF => {
            "omega squared from F = (F − 1) / (F + (df within + 1) / (k − 1)), F being the classical one. With one term it is omega squared itself"
        }
        Effect::Epsilon => "epsilon squared = (SS between − (k − 1) MS within) / SS total",
    };
    Ok(Value::TestResult(Rc::new(TestResult {
        // What `posthoc` reads: the groups as they are printed, at full precision.
        follow_up: Some(Rc::new(FollowUp::OneWay {
            outcome: var.clone(),
            factor: group_name.clone(),
            groups: labels
                .iter()
                .zip(&summaries)
                .map(|(label, g)| GroupMean {
                    label: label.clone(),
                    n: g.n,
                    mean: g.mean,
                    variance: g.variance,
                    centred: g.centred,
                })
                .collect(),
            pooled: equal_var,
        })),
        terms: Vec::new(),
        method: "anova".to_string(),
        title: format!("anova: {variant} one-way, {var} by {group_name}"),
        hypotheses: Some(Hypotheses {
            h0: format!(
                "the population means of {var} are equal in all {} groups of {group_name}",
                count(k as u64)
            ),
            h1: format!(
                "at least one group of {group_name} has a different population mean of {var}"
            ),
            symbols: Some((symbols(k), "not all equal".to_string())),
        }),
        alternative: Alternative::TwoSided,
        header: Vec::new(),
        table: Some(Table {
            behind: None,
            title: String::new(),
            before: Vec::new(),
            columns: vec![
                ("group".to_string(), Align::Left),
                ("N".to_string(), Align::Right),
                ("mean".to_string(), Align::Right),
                ("sd".to_string(), Align::Right),
            ],
            rows: table_rows,
            after: Vec::new(),
            more,
            rules: Vec::new(),
        }),
        estimate: None,
        statistic: Statistic {
            name: "F".to_string(),
            value: test.f,
            df: vec![test.df1, test.df2],
        },
        p_value: test.p,
        effect: Some(Estimate {
            reached: None,
            std_error: None,
            label: which.label().to_string(),
            value: size,
            ci: None,
            decimals: 3,
        }),
        level: LEVEL,
        alpha: Some(testing::alpha(LEVEL)),
        // The formula is a sentence of its own, opening with a capital.
        after: vec![if equal_var {
            format!(
                "classical F over {} groups on the pooled within-group variance. {}",
                count(k as u64),
                capitalised(formula)
            )
        } else {
            format!(
                "Welch's F over {} groups, the variances not assumed equal. {}",
                count(k as u64),
                capitalised(formula)
            )
        }],
        notes: Vec::new(),
        n: n.round() as usize,
        dropped,
    })))
}

/// A sentence's first letter in a capital: the formula under the table opens a sentence.
fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or(String::new(), |first| {
        first.to_uppercase().chain(chars).collect()
    })
}
