//! Package `dist` (tier 1): probability distributions as values (Language Reference, sections 3.7
//! "Namespaces" and 4; Engine and Project Specification, section 8.2). `dist.normal(...)` and its
//! kin build a [`Distribution`] value with every default filled in, checking each parameter's
//! domain (Z0413); the methods `pdf`, `cdf`, `quantile` and `draw` arrive with the families.

pub mod families;

use zeff_columns::Column;
use zeff_core::runtime::{Args, CallContext, Fail, Function, fail};
use zeff_core::value::{Distribution, Value};
use zeff_diagnostics::Diagnostic;
use zeff_registry::{DiagnosticDecl, FunctionSpec, ParamSpec};

/// The fixed names of a family and of the parameters named, for a distribution read back from
/// its description (the schema of results: Engine and Project Specification, section 8.3,
/// point 5): `None` when no family has that name or it has no such parameter.
pub fn fixed_names(family: &str, names: &[&str]) -> Option<(&'static str, Vec<&'static str>)> {
    const FAMILIES: [(&str, &[&[Param]]); 16] = [
        ("normal", &[&NORMAL]),
        ("lognormal", &[&LOGNORMAL]),
        ("uniform", &[&UNIFORM]),
        ("exponential", &[&EXPONENTIAL]),
        ("t", &[&T]),
        ("chi2", &[&T]),
        ("tukey", &[&TUKEY]),
        ("f", &[&F]),
        ("gamma", &[&GAMMA]),
        ("beta", &[&BETA]),
        ("weibull", &[&WEIBULL]),
        ("logistic", &[&LOGISTIC]),
        ("binomial", &[&BINOMIAL]),
        ("hypergeometric", &[&HYPERGEOMETRIC]),
        ("poisson", &[&POISSON]),
        ("negbinomial", &[&NEGBINOMIAL_P, &NEGBINOMIAL_MU]),
    ];
    let (fixed, lists) = FAMILIES.iter().find(|(name, _)| *name == family)?;
    let fixed_of = |name: &str| -> Option<&'static str> {
        lists
            .iter()
            .flat_map(|list| list.iter())
            .find(|param| param.name == name)
            .map(|param| param.name)
    };
    let names: Option<Vec<&'static str>> = names.iter().map(|name| fixed_of(name)).collect();
    Some((fixed, names?))
}

/// A parameter of a family: its name, its default, and the rule its value must satisfy.
struct Param {
    name: &'static str,
    default: f64,
    rule: Rule,
}

#[derive(Clone, Copy)]
enum Rule {
    Any,
    Positive,
    /// A whole number of 0 or more.
    Count,
    /// In [0, 1].
    Probability,
    /// In (0, 1].
    ProbabilityNotZero,
    /// A whole number of 2 or more.
    Several,
    /// Finite and 1 or more.
    OneOrMore,
}

impl Rule {
    fn holds(self, value: f64) -> bool {
        match self {
            Rule::Any => value.is_finite(),
            Rule::Positive => value.is_finite() && value > 0.0,
            Rule::Count => value.is_finite() && value >= 0.0 && value.fract() == 0.0,
            Rule::Probability => (0.0..=1.0).contains(&value),
            Rule::ProbabilityNotZero => value > 0.0 && value <= 1.0,
            Rule::Several => value.is_finite() && value >= 2.0 && value.fract() == 0.0,
            Rule::OneOrMore => value.is_finite() && value >= 1.0,
        }
    }

    fn words(self) -> &'static str {
        match self {
            Rule::Any => "a finite number",
            Rule::Positive => "a positive number",
            Rule::Count => "a whole number of 0 or more",
            Rule::Probability => "a probability between 0 and 1",
            Rule::ProbabilityNotZero => "a probability above 0 and at most 1",
            Rule::Several => "a whole number of 2 or more",
            Rule::OneOrMore => "a number of 1 or more",
        }
    }
}

/// Read a family's parameters from the arguments, in order, each checked against its rule;
/// `NA` or a value outside the domain is Z0413, pointing at the argument.
fn family(
    ctx: &CallContext<'_>,
    name: &'static str,
    params: &[Param],
    args: &Args,
) -> Result<Value, Fail> {
    let positions: Vec<usize> = (0..params.len()).collect();
    family_with_spans(ctx, name, params, args, &positions)
}

/// `family` with each parameter's argument position given, for a call whose arguments were
/// reordered.
fn family_with_spans(
    ctx: &CallContext<'_>,
    name: &'static str,
    params: &[Param],
    args: &Args,
    positions: &[usize],
) -> Result<Value, Fail> {
    let mut filled = Vec::with_capacity(params.len());
    for (i, param) in params.iter().enumerate() {
        let value = match args.get(i) {
            None => param.default,
            Some(Value::Float(x)) => *x,
            Some(Value::Int(n)) => *n as f64,
            Some(Value::Na) => f64::NAN,
            Some(other) => {
                return Err(fail(
                    Diagnostic::error(
                        "Z9001",
                        format!(
                            "internal error: this is a bug in Zeff, not in your script (`{}` of `dist.{name}` reached the body as {})",
                            param.name,
                            other.type_name()
                        ),
                    )
                    .in_file(ctx.script)
                    .primary(ctx.callee_span, "the call that failed"),
                ));
            }
        };
        if !param.rule.holds(value) {
            let shown = match args.get(i) {
                Some(Value::Na) => "NA".to_string(),
                _ => zeff_core::display::format_float(value),
            };
            return Err(fail(
                Diagnostic::error(
                    "Z0413",
                    format!(
                        "`{}` of `dist.{name}` must be {}, but this is {shown}",
                        param.name,
                        param.rule.words()
                    ),
                )
                .in_file(ctx.script)
                .primary(ctx.span_of(positions[i]), "outside the parameter's domain")
                .help(format!(
                    "`zeff help dist.{name}` gives the domain of every parameter"
                )),
            ));
        }
        filled.push((param.name, value));
    }
    Ok(Value::Distribution(Distribution::Family {
        name,
        params: filled,
    }))
}

/// A rule between parameters, checked after each is in its domain: the parameter it points at,
/// and the condition with its words.
struct Joint {
    at: &'static str,
    holds: fn(&[(&'static str, f64)]) -> bool,
    words: &'static str,
}

fn family_checked(
    ctx: &CallContext<'_>,
    name: &'static str,
    params: &[Param],
    joint: Option<&Joint>,
    args: &Args,
) -> Result<Value, Fail> {
    let value = family(ctx, name, params, args)?;
    if let (Some(joint), Value::Distribution(Distribution::Family { params: filled, .. })) =
        (joint, &value)
        && !(joint.holds)(filled)
    {
        let at = params.iter().position(|p| p.name == joint.at).unwrap_or(0);
        return Err(fail(
            Diagnostic::error(
                "Z0413",
                format!("`{}` of `dist.{name}` must {}", joint.at, joint.words),
            )
            .in_file(ctx.script)
            .primary(ctx.span_of(at), "outside the parameter's domain")
            .help(format!(
                "`zeff help dist.{name}` gives the domain of every parameter"
            )),
        ));
    }
    Ok(value)
}

const NORMAL: [Param; 2] = [
    Param {
        name: "mean",
        default: 0.0,
        rule: Rule::Any,
    },
    Param {
        name: "sd",
        default: 1.0,
        rule: Rule::Positive,
    },
];

/// `dist.normal(mean: Float = 0, sd: Float = 1)`.
pub fn normal(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    family(ctx, "normal", &NORMAL, &args)
}

const LOGNORMAL: [Param; 2] = [
    Param {
        name: "meanlog",
        default: 0.0,
        rule: Rule::Any,
    },
    Param {
        name: "sdlog",
        default: 1.0,
        rule: Rule::Positive,
    },
];

/// `dist.lognormal(meanlog: Float = 0, sdlog: Float = 1)`.
pub fn lognormal(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    family(ctx, "lognormal", &LOGNORMAL, &args)
}

const UNIFORM: [Param; 2] = [
    Param {
        name: "min",
        default: 0.0,
        rule: Rule::Any,
    },
    Param {
        name: "max",
        default: 1.0,
        rule: Rule::Any,
    },
];

const UNIFORM_ORDER: Joint = Joint {
    at: "max",
    holds: |p| p[0].1 < p[1].1,
    words: "exceed `min`",
};

/// `dist.uniform(min: Float = 0, max: Float = 1)`.
pub fn uniform(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    family_checked(ctx, "uniform", &UNIFORM, Some(&UNIFORM_ORDER), &args)
}

const EXPONENTIAL: [Param; 1] = [Param {
    name: "rate",
    default: 1.0,
    rule: Rule::Positive,
}];

/// `dist.exponential(rate: Float = 1)`.
pub fn exponential(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    family(ctx, "exponential", &EXPONENTIAL, &args)
}

const T: [Param; 1] = [Param {
    name: "df",
    default: f64::NAN,
    rule: Rule::Positive,
}];

/// `dist.t(df: Float)`.
pub fn t(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    family(ctx, "t", &T, &args)
}

/// `dist.chi2(df: Float)`.
pub fn chi2(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    family(ctx, "chi2", &T, &args)
}

const TUKEY: [Param; 2] = [
    Param {
        name: "groups",
        default: f64::NAN,
        rule: Rule::Several,
    },
    Param {
        name: "df",
        default: f64::NAN,
        rule: Rule::OneOrMore,
    },
];

/// `dist.tukey(groups: Int, df: Float)`: the studentized range of `groups` means on `df` degrees
/// of freedom.
pub fn tukey(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    family(ctx, "tukey", &TUKEY, &args)
}

const F: [Param; 2] = [
    Param {
        name: "df1",
        default: f64::NAN,
        rule: Rule::Positive,
    },
    Param {
        name: "df2",
        default: f64::NAN,
        rule: Rule::Positive,
    },
];

/// `dist.f(df1: Float, df2: Float)`.
pub fn f(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    family(ctx, "f", &F, &args)
}

const GAMMA: [Param; 2] = [
    Param {
        name: "shape",
        default: f64::NAN,
        rule: Rule::Positive,
    },
    Param {
        name: "rate",
        default: 1.0,
        rule: Rule::Positive,
    },
];

/// `dist.gamma(shape: Float, rate: Float = 1)`.
pub fn gamma(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    family(ctx, "gamma", &GAMMA, &args)
}

const BETA: [Param; 2] = [
    Param {
        name: "a",
        default: f64::NAN,
        rule: Rule::Positive,
    },
    Param {
        name: "b",
        default: f64::NAN,
        rule: Rule::Positive,
    },
];

/// `dist.beta(a: Float, b: Float)`.
pub fn beta(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    family(ctx, "beta", &BETA, &args)
}

const WEIBULL: [Param; 2] = [
    Param {
        name: "shape",
        default: f64::NAN,
        rule: Rule::Positive,
    },
    Param {
        name: "scale",
        default: 1.0,
        rule: Rule::Positive,
    },
];

/// `dist.weibull(shape: Float, scale: Float = 1)`.
pub fn weibull(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    family(ctx, "weibull", &WEIBULL, &args)
}

const LOGISTIC: [Param; 2] = [
    Param {
        name: "location",
        default: 0.0,
        rule: Rule::Any,
    },
    Param {
        name: "scale",
        default: 1.0,
        rule: Rule::Positive,
    },
];

/// `dist.logistic(location: Float = 0, scale: Float = 1)`.
pub fn logistic(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    family(ctx, "logistic", &LOGISTIC, &args)
}

const BINOMIAL: [Param; 2] = [
    Param {
        name: "n",
        default: f64::NAN,
        rule: Rule::Count,
    },
    Param {
        name: "p",
        default: f64::NAN,
        rule: Rule::Probability,
    },
];

/// `dist.binomial(n: Int, p: Float)`.
pub fn binomial(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    family(ctx, "binomial", &BINOMIAL, &args)
}

const HYPERGEOMETRIC: [Param; 3] = [
    Param {
        name: "successes",
        default: f64::NAN,
        rule: Rule::Count,
    },
    Param {
        name: "failures",
        default: f64::NAN,
        rule: Rule::Count,
    },
    Param {
        name: "draws",
        default: f64::NAN,
        rule: Rule::Count,
    },
];

const HYPERGEOMETRIC_DRAWS: Joint = Joint {
    at: "draws",
    holds: |p| p[2].1 <= p[0].1 + p[1].1,
    words: "be at most `successes` plus `failures`: the draws are made without replacement",
};

/// `dist.hypergeometric(successes: Int, failures: Int, draws: Int)`.
pub fn hypergeometric(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    family_checked(
        ctx,
        "hypergeometric",
        &HYPERGEOMETRIC,
        Some(&HYPERGEOMETRIC_DRAWS),
        &args,
    )
}

const POISSON: [Param; 1] = [Param {
    name: "lambda",
    default: f64::NAN,
    rule: Rule::Positive,
}];

/// `dist.poisson(lambda: Float)`.
pub fn poisson(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    family(ctx, "poisson", &POISSON, &args)
}

const NEGBINOMIAL_P: [Param; 2] = [
    Param {
        name: "size",
        default: f64::NAN,
        rule: Rule::Positive,
    },
    Param {
        name: "p",
        default: f64::NAN,
        rule: Rule::ProbabilityNotZero,
    },
];

const NEGBINOMIAL_MU: [Param; 2] = [
    Param {
        name: "mu",
        default: f64::NAN,
        rule: Rule::Positive,
    },
    Param {
        name: "size",
        default: f64::NAN,
        rule: Rule::Positive,
    },
];

/// `dist.negbinomial(size: Float, p: Float)` or `dist.negbinomial(mu: Float, size: Float)`: one
/// of `p:` and `mu:`, never both (Z0410) nor neither (Z0406).
pub fn negbinomial(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    // The registered parameters are size, p, mu in that order.
    let has_p = args.get(1).is_some();
    let has_mu = args.get(2).is_some();
    match (has_p, has_mu) {
        (true, true) => Err(fail(
            Diagnostic::error(
                "Z0410",
                "`dist.negbinomial` takes `p:` or `mu:`, not both",
            )
            .in_file(ctx.script)
            .primary(ctx.span_of(2), "a second parameterisation")
            .help("`size:` with `p:` counts failures before the size-th success. `mu:` with `size:` is the mean parameterisation (NB2)"),
        )),
        (false, false) => Err(fail(
            Diagnostic::error("Z0406", "`dist.negbinomial` needs `p:` or `mu:`")
                .in_file(ctx.script)
                .primary(ctx.callee_span, "neither is given")
                .help("`dist.negbinomial(size: 3, p: 0.4)` or `dist.negbinomial(mu: 4.5, size: 3)`"),
        )),
        (true, false) => family(ctx, "negbinomial", &NEGBINOMIAL_P, &args),
        (false, true) => {
            // Reorder the arguments to (mu, size) for the table.
            let reordered = Args {
                values: vec![args.get(2).cloned(), args.get(0).cloned()],
                rest: Vec::new(),
                definitions: Vec::new(),
            };
            family_with_spans(ctx, "negbinomial", &NEGBINOMIAL_MU, &reordered, &[2, 0])
        }
    }
}

/// `dist.truncated(d: Distribution, lower: Float = -Inf, upper: Float = Inf)`.
pub fn truncated(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    let inner = match args.get(0) {
        Some(Value::Distribution(d)) => d.clone(),
        other => {
            return Err(fail(
                Diagnostic::error(
                    "Z9001",
                    format!(
                        "internal error: this is a bug in Zeff, not in your script (`d` of `dist.truncated` reached the body as {})",
                        other.map_or("nothing", Value::type_name)
                    ),
                )
                .in_file(ctx.script)
                .primary(ctx.callee_span, "the call that failed"),
            ));
        }
    };
    let bound = |i: usize, default: f64| -> Result<f64, Fail> {
        match args.get(i) {
            None => Ok(default),
            Some(Value::Float(x)) if !x.is_nan() => Ok(*x),
            Some(Value::Int(n)) => Ok(*n as f64),
            Some(_) => Err(fail(
                Diagnostic::error(
                    "Z0413",
                    format!(
                        "`{}` of `dist.truncated` must be a number, but this is NA",
                        if i == 1 { "lower" } else { "upper" }
                    ),
                )
                .in_file(ctx.script)
                .primary(ctx.span_of(i), "outside the parameter's domain"),
            )),
        }
    };
    let lower = bound(1, f64::NEG_INFINITY)?;
    let upper = bound(2, f64::INFINITY)?;
    if lower >= upper {
        return Err(fail(
            Diagnostic::error("Z0413", "`upper` of `dist.truncated` must exceed `lower`")
                .in_file(ctx.script)
                .primary(ctx.span_of(2), "not above `lower`")
                .help("`zeff help dist.truncated` gives the domain of every parameter"),
        ));
    }
    let mass = families::truncated_mass(&inner, lower, upper);
    if mass.is_nan() || mass <= 0.0 {
        return Err(fail(
            Diagnostic::error(
                "Z0413",
                "the interval of `dist.truncated` holds no probability of the distribution",
            )
            .in_file(ctx.script)
            .primary(ctx.callee_span, "an empty truncation")
            .help("choose bounds inside the distribution's support, where its probability is not zero"),
        ));
    }
    Ok(Value::Distribution(Distribution::Truncated {
        inner: Box::new(inner),
        lower,
        upper,
    }))
}

/// `dist.mixture([d1, d2, ...], probs: List)`.
pub fn mixture(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    let components: Vec<Distribution> = match args.get(0) {
        Some(Value::List(items)) => items
            .iter()
            .filter_map(|v| match v {
                Value::Distribution(d) => Some(d.clone()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    if components.is_empty() {
        return Err(fail(
            Diagnostic::error(
                "Z0401",
                "`dist.mixture` needs a list of at least one distribution",
            )
            .in_file(ctx.script)
            .primary(ctx.span_of(0), "no distributions here"),
        ));
    }
    let probs: Vec<f64> = match args.get(1) {
        Some(Value::List(items)) => items
            .iter()
            .map(|v| match v {
                Value::Float(x) => *x,
                Value::Int(n) => *n as f64,
                _ => f64::NAN,
            })
            .collect(),
        None => {
            return Err(fail(
                Diagnostic::error("Z0406", "`dist.mixture` needs `probs:`")
                    .in_file(ctx.script)
                    .primary(ctx.callee_span, "`probs:` is missing")
                    .help("one probability per distribution, summing to one: `probs: [0.3, 0.7]`"),
            ));
        }
        Some(_) => Vec::new(),
    };
    if probs.len() != components.len() {
        return Err(fail(
            Diagnostic::error(
                "Z0401",
                format!(
                    "`probs` of `dist.mixture` must hold one probability per distribution: {} distributions, {} probabilities",
                    components.len(),
                    probs.len()
                ),
            )
            .in_file(ctx.script)
            .primary(ctx.span_of(1), "the wrong number of probabilities"),
        ));
    }
    let total: f64 = probs.iter().sum();
    if probs.iter().any(|p| p.is_nan() || *p < 0.0) || (total - 1.0).abs() > 1e-9 {
        return Err(fail(
            Diagnostic::error(
                "Z0413",
                "`probs` of `dist.mixture` must be probabilities of 0 or more that sum to one",
            )
            .in_file(ctx.script)
            .primary(
                ctx.span_of(1),
                format!("these sum to {}", zeff_core::display::format_float(total)),
            )
            .help("`zeff help dist.mixture` gives the domain of every parameter"),
        ));
    }
    // Normalise away the last digit of the sum.
    let parts: Vec<(Distribution, f64)> = components
        .into_iter()
        .zip(probs)
        .map(|(d, p)| (d, p / total))
        .collect();
    Ok(Value::Distribution(Distribution::Mixture { parts }))
}

// ----- the methods on a distribution -----

/// The distribution a method was called on.
fn receiver<'a>(ctx: &CallContext<'_>, args: &'a Args) -> Result<&'a Distribution, Fail> {
    match args.get(0) {
        Some(Value::Distribution(d)) => Ok(d),
        other => Err(fail(
            Diagnostic::error(
                "Z9001",
                format!(
                    "internal error: this is a bug in Zeff, not in your script (a distribution method reached its body with {} as the receiver)",
                    other.map_or("nothing", Value::type_name)
                ),
            )
            .in_file(ctx.script)
            .primary(ctx.callee_span, "the call that failed"),
        ))
    }
}

/// A Float argument, or `None` for `NA`.
fn float_arg(args: &Args, i: usize) -> Option<f64> {
    match args.get(i) {
        Some(Value::Float(x)) => Some(*x),
        Some(Value::Int(n)) => Some(*n as f64),
        _ => None,
    }
}

fn as_value(x: f64) -> Value {
    if x.is_nan() {
        Value::Na
    } else {
        Value::Float(x)
    }
}

/// `distribution.pdf(x)`.
pub fn pdf(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    let d = receiver(ctx, &args)?;
    Ok(float_arg(&args, 1).map_or(Value::Na, |x| as_value(families::pdf(d, x))))
}

/// `distribution.cdf(x, upper: Bool = false)`.
pub fn cdf(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    let d = receiver(ctx, &args)?;
    let upper = matches!(args.get(2), Some(Value::Bool(true)));
    Ok(float_arg(&args, 1).map_or(Value::Na, |x| as_value(families::cdf(d, x).tail(upper))))
}

/// `distribution.quantile(p)`.
pub fn quantile(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    let d = receiver(ctx, &args)?;
    let Some(p) = float_arg(&args, 1) else {
        return Ok(Value::Na);
    };
    if !(0.0..=1.0).contains(&p) {
        return Err(fail(
            Diagnostic::error(
                "Z0413",
                format!(
                    "`p` of `quantile` must be a probability between 0 and 1, but this is {}",
                    zeff_core::display::format_float(p)
                ),
            )
            .in_file(ctx.script)
            .primary(ctx.span_of(1), "not a probability"),
        ));
    }
    Ok(as_value(families::quantile(d, p)))
}

/// `distribution.draw(n: Int, seed: Int)`: `n` draws by inverse CDF from the uniform stream of
/// this statement, or of `seed:` alone when it is given; an Int column for a discrete family
/// (the owner's decision of 19 October 2026 on question 3), a Float column otherwise.
pub fn draw(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    let d = receiver(ctx, &args)?.clone();
    let n = match args.get(1) {
        Some(Value::Int(n)) if *n >= 0 => *n as usize,
        Some(Value::Int(n)) => {
            return Err(fail(
                Diagnostic::error(
                    "Z0401",
                    format!("`n` of `draw` must be 0 or more, but this is {n}"),
                )
                .in_file(ctx.script)
                .primary(ctx.span_of(1), "a negative count"),
            ));
        }
        _ => {
            return Err(fail(
                Diagnostic::error("Z0401", "`n` of `draw` must be an Int, but this is NA")
                    .in_file(ctx.script)
                    .primary(ctx.span_of(1), "not a count"),
            ));
        }
    };
    let seed = match args.get(2) {
        Some(Value::Int(s)) => Some(*s),
        _ => None,
    };
    let mut stream = ctx.stream(seed);
    if families::is_discrete(&d) {
        let values: Vec<Option<i64>> = (0..n)
            .map(|_| {
                let x = families::draw(&d, &mut stream);
                // A draw beyond the Ints (a Poisson with lambda of 1e300) is NA, not the largest Int.
                if x.abs() < 9.2e18 {
                    Some(x as i64)
                } else {
                    None
                }
            })
            .collect();
        return Ok(Value::Column(Column::ints(values)));
    }
    let (column, _) = Column::floats((0..n).map(|_| Some(families::draw(&d, &mut stream))));
    Ok(Value::Column(column))
}

fn z0413() -> DiagnosticDecl {
    DiagnosticDecl::new("Z0413", "a parameter outside its domain, or NA")
}

/// A family's constructor.
fn constructor(
    name: &'static str,
    params: Vec<ParamSpec>,
    help: &'static str,
    body: zeff_core::runtime::Body,
) -> Function {
    Function {
        spec: FunctionSpec {
            name,
            package: "dist",
            method: false,
            params,
            rest: None,
            returns: "Distribution",
            diagnostics: vec![z0413()],
            help,
            // The Accuracy part is printed from the validation record (release 0.10.0,
            // step 47).
            accuracy: None,
        },
        body,
    }
}

/// A method on a distribution.
fn method(
    name: &'static str,
    params: Vec<ParamSpec>,
    returns: &'static str,
    help: &'static str,
    diagnostics: Vec<DiagnosticDecl>,
    body: zeff_core::runtime::Body,
) -> Function {
    let mut all = vec![ParamSpec::required("distribution", "Distribution")];
    all.extend(params);
    Function {
        spec: FunctionSpec {
            name,
            package: "dist",
            method: true,
            params: all,
            rest: None,
            returns,
            diagnostics,
            help,
            accuracy: None,
        },
        body,
    }
}

/// The functions of the package, for the engine's registry.
pub fn functions() -> Vec<Function> {
    vec![
        constructor(
            "dist.normal",
            vec![
                ParamSpec::option_with_default("mean", "Float", "0"),
                ParamSpec::option_with_default("sd", "Float", "1"),
            ],
            zeff_registry::help_page!("../help/dist.normal.md"),
            normal,
        ),
        constructor(
            "dist.lognormal",
            vec![
                ParamSpec::option_with_default("meanlog", "Float", "0"),
                ParamSpec::option_with_default("sdlog", "Float", "1"),
            ],
            zeff_registry::help_page!("../help/dist.lognormal.md"),
            lognormal,
        ),
        constructor(
            "dist.uniform",
            vec![
                ParamSpec::option_with_default("min", "Float", "0"),
                ParamSpec::option_with_default("max", "Float", "1"),
            ],
            zeff_registry::help_page!("../help/dist.uniform.md"),
            uniform,
        ),
        constructor(
            "dist.exponential",
            vec![ParamSpec::option_with_default("rate", "Float", "1")],
            zeff_registry::help_page!("../help/dist.exponential.md"),
            exponential,
        ),
        constructor(
            "dist.t",
            vec![ParamSpec::required("df", "Float")],
            zeff_registry::help_page!("../help/dist.t.md"),
            t,
        ),
        constructor(
            "dist.chi2",
            vec![ParamSpec::required("df", "Float")],
            zeff_registry::help_page!("../help/dist.chi2.md"),
            chi2,
        ),
        constructor(
            "dist.f",
            vec![
                ParamSpec::required("df1", "Float"),
                ParamSpec::required("df2", "Float"),
            ],
            zeff_registry::help_page!("../help/dist.f.md"),
            f,
        ),
        constructor(
            "dist.tukey",
            vec![
                ParamSpec::required("groups", "Int"),
                ParamSpec::required("df", "Float"),
            ],
            zeff_registry::help_page!("../help/dist.tukey.md"),
            tukey,
        ),
        constructor(
            "dist.gamma",
            vec![
                ParamSpec::required("shape", "Float"),
                ParamSpec::option_with_default("rate", "Float", "1"),
            ],
            zeff_registry::help_page!("../help/dist.gamma.md"),
            gamma,
        ),
        constructor(
            "dist.beta",
            vec![
                ParamSpec::required("a", "Float"),
                ParamSpec::required("b", "Float"),
            ],
            zeff_registry::help_page!("../help/dist.beta.md"),
            beta,
        ),
        constructor(
            "dist.weibull",
            vec![
                ParamSpec::required("shape", "Float"),
                ParamSpec::option_with_default("scale", "Float", "1"),
            ],
            zeff_registry::help_page!("../help/dist.weibull.md"),
            weibull,
        ),
        constructor(
            "dist.logistic",
            vec![
                ParamSpec::option_with_default("location", "Float", "0"),
                ParamSpec::option_with_default("scale", "Float", "1"),
            ],
            zeff_registry::help_page!("../help/dist.logistic.md"),
            logistic,
        ),
        constructor(
            "dist.binomial",
            vec![
                ParamSpec::required("n", "Int"),
                ParamSpec::required("p", "Float"),
            ],
            zeff_registry::help_page!("../help/dist.binomial.md"),
            binomial,
        ),
        constructor(
            "dist.hypergeometric",
            vec![
                ParamSpec::required("successes", "Int"),
                ParamSpec::required("failures", "Int"),
                ParamSpec::required("draws", "Int"),
            ],
            zeff_registry::help_page!("../help/dist.hypergeometric.md"),
            hypergeometric,
        ),
        constructor(
            "dist.poisson",
            vec![ParamSpec::required("lambda", "Float")],
            zeff_registry::help_page!("../help/dist.poisson.md"),
            poisson,
        ),
        Function {
            spec: FunctionSpec {
                name: "dist.negbinomial",
                package: "dist",
                method: false,
                params: vec![
                    ParamSpec::required("size", "Float"),
                    ParamSpec::option("p", "Float"),
                    ParamSpec::option("mu", "Float"),
                ],
                rest: None,
                returns: "Distribution",
                diagnostics: vec![
                    z0413(),
                    DiagnosticDecl::new("Z0410", "both `p:` and `mu:` given"),
                    DiagnosticDecl::new("Z0406", "neither `p:` nor `mu:` given"),
                ],
                help: zeff_registry::help_page!("../help/dist.negbinomial.md"),
                accuracy: None,
            },
            body: negbinomial,
        },
        constructor(
            "dist.truncated",
            vec![
                ParamSpec::required("d", "Distribution"),
                ParamSpec::option_with_default("lower", "Float", "-Inf"),
                ParamSpec::option_with_default("upper", "Float", "Inf"),
            ],
            zeff_registry::help_page!("../help/dist.truncated.md"),
            truncated,
        ),
        Function {
            spec: FunctionSpec {
                name: "dist.mixture",
                package: "dist",
                method: false,
                params: vec![
                    ParamSpec::required("parts", "List<Distribution>"),
                    ParamSpec::option("probs", "List<Float>"),
                ],
                rest: None,
                returns: "Distribution",
                diagnostics: vec![
                    z0413(),
                    DiagnosticDecl::new(
                        "Z0401",
                        "the lists differ in length, or no distribution is given",
                    ),
                    DiagnosticDecl::new("Z0406", "`probs:` is missing"),
                ],
                help: zeff_registry::help_page!("../help/dist.mixture.md"),
                accuracy: None,
            },
            body: mixture,
        },
        method(
            "pdf",
            vec![ParamSpec::required("x", "Float")],
            "Float",
            zeff_registry::help_page!("../help/pdf.md"),
            vec![],
            pdf,
        ),
        method(
            "cdf",
            vec![
                ParamSpec::required("x", "Float"),
                ParamSpec::option_with_default("upper", "Bool", "false"),
            ],
            "Float",
            zeff_registry::help_page!("../help/cdf.md"),
            vec![],
            cdf,
        ),
        method(
            "quantile",
            vec![ParamSpec::required("p", "Float")],
            "Float",
            zeff_registry::help_page!("../help/quantile.md"),
            vec![DiagnosticDecl::new("Z0413", "p outside [0, 1]")],
            quantile,
        ),
        method(
            "draw",
            vec![
                ParamSpec::required("n", "Int"),
                ParamSpec::option("seed", "Int"),
            ],
            "Column<Float>",
            zeff_registry::help_page!("../help/draw.md"),
            vec![
                DiagnosticDecl::new("Z0401", "a negative n"),
                DiagnosticDecl::note("the seed chosen for the run, when none was set"),
            ],
            draw,
        ),
    ]
}
