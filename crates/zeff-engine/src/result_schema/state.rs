//! Fitted models and test results in the schema of results (release 0.11.0, step 27b).
//!
//! A fit is written twice over. Its public members are what the result interface gives: the
//! coefficient table, the measures of fit and the printed summary, which any tool reads.
//! Its state is the rest of what the engine holds of it: the covariance matrix, the vectors
//! over its rows, the model, the frame it was fitted on. The state is JSON and Arrow tables
//! like everything else (Engine and Project Specification, section 8.7: never a binary
//! format of Zeff's own), but it is the engine's own and carries the engine's version: an
//! engine of another version does not read it and computes the fit again.
//!
//! Each structure lists its fields once, in [`kept!`], which writes them as the members of
//! an object and reads them back into the structure. The reading builds the structure whole,
//! so a field added to a structure and not listed here does not compile.

use super::json::Json;
use super::{
    INLINE_ITEMS, Malformed, NotWritten, Reader, Writer, count_of, member, text_of, wrong,
};
use std::rc::Rc;
use zeff_columns::{Column, Key, Table as Columns};
use zeff_core::operators::Op;
use zeff_core::value::{
    Alternative, CaseArm, ColumnExpr, ColumnPart, Estimate, Fit, FitSource, FixedEffect, FollowUp,
    Formula, Frame, GroupMean, Hypotheses, Instrumented, LikelihoodFit, ModelFactor, ModelFit,
    ModelTerm, Statistic, Table, Term, TermKind, TermTest, TestResult,
};
use zeff_numeric::order::WeightKind;

/// The kinds of fit, whose names the engine holds as fixed texts.
const FIT_KINDS: [&str; 3] = ["RegFit", "GlmFit", "IvFit"];

/// What is written as a part of a result and read back as itself.
pub(super) trait Kept: Sized {
    fn keep(&self, w: &mut Writer) -> Result<Json, NotWritten>;
    fn restore(json: &Json, r: &mut Reader<'_>) -> Result<Self, Malformed>;

    /// A list of them: its items in order. Numbers override it, to go to a table when long.
    fn keep_all(items: &[Self], w: &mut Writer) -> Result<Json, NotWritten> {
        let mut kept = Vec::with_capacity(items.len());
        for item in items {
            kept.push(item.keep(w)?);
        }
        Ok(Json::Array(kept))
    }

    fn restore_all(json: &Json, r: &mut Reader<'_>) -> Result<Vec<Self>, Malformed> {
        json.as_array()
            .ok_or_else(|| wrong("a list was expected"))?
            .iter()
            .map(|item| Self::restore(item, r))
            .collect()
    }
}

/// A long list of numbers as a table of one column, with its length beside it.
fn column_of(length: usize, column: Column, w: &mut Writer) -> Result<Json, NotWritten> {
    Ok(Json::object(vec![
        ("length", Json::count(length)),
        ("table", w.one_column(column)?),
    ]))
}

impl Kept for f64 {
    fn keep(&self, _: &mut Writer) -> Result<Json, NotWritten> {
        Ok(Json::float(*self))
    }

    fn restore(json: &Json, _: &mut Reader<'_>) -> Result<Self, Malformed> {
        json.as_float()
            .ok_or_else(|| wrong("a number was expected"))
    }

    /// A Float column holds no value that is not a number, so one is written as a missing
    /// value and read back as not a number. A list of numbers has no missing value of its own.
    fn keep_all(items: &[Self], w: &mut Writer) -> Result<Json, NotWritten> {
        if items.len() <= INLINE_ITEMS {
            return Ok(Json::Array(items.iter().map(|x| Json::float(*x)).collect()));
        }
        let column = Column::floats(items.iter().map(|x| (!x.is_nan()).then_some(*x))).0;
        column_of(items.len(), column, w)
    }

    fn restore_all(json: &Json, r: &mut Reader<'_>) -> Result<Vec<Self>, Malformed> {
        if let Some(items) = json.as_array() {
            return items.iter().map(|item| Self::restore(item, r)).collect();
        }
        let column = r.one_column(json, count_of(json, "length")?)?;
        let values = column
            .as_floats()
            .ok_or_else(|| wrong("a column of numbers was expected"))?;
        Ok(values.map(|x| x.unwrap_or(f64::NAN)).collect())
    }
}

impl Kept for usize {
    fn keep(&self, _: &mut Writer) -> Result<Json, NotWritten> {
        Ok(Json::count(*self))
    }

    fn restore(json: &Json, _: &mut Reader<'_>) -> Result<Self, Malformed> {
        json.as_count().ok_or_else(|| wrong("a count was expected"))
    }

    fn keep_all(items: &[Self], w: &mut Writer) -> Result<Json, NotWritten> {
        if items.len() <= INLINE_ITEMS {
            return Ok(Json::Array(items.iter().map(|n| Json::count(*n)).collect()));
        }
        let column = Column::ints(items.iter().map(|n| i64::try_from(*n).ok()));
        column_of(items.len(), column, w)
    }

    fn restore_all(json: &Json, r: &mut Reader<'_>) -> Result<Vec<Self>, Malformed> {
        if let Some(items) = json.as_array() {
            return items.iter().map(|item| Self::restore(item, r)).collect();
        }
        let column = r.one_column(json, count_of(json, "length")?)?;
        let values = column
            .as_ints()
            .ok_or_else(|| wrong("a column of counts was expected"))?;
        values
            .map(|n| {
                n.and_then(|n| usize::try_from(n).ok())
                    .ok_or_else(|| wrong("a count was expected"))
            })
            .collect()
    }
}

impl Kept for bool {
    fn keep(&self, _: &mut Writer) -> Result<Json, NotWritten> {
        Ok(Json::Bool(*self))
    }

    fn restore(json: &Json, _: &mut Reader<'_>) -> Result<Self, Malformed> {
        json.as_bool()
            .ok_or_else(|| wrong("true or false was expected"))
    }
}

impl Kept for String {
    fn keep(&self, _: &mut Writer) -> Result<Json, NotWritten> {
        Ok(Json::text(self.as_str()))
    }

    fn restore(json: &Json, _: &mut Reader<'_>) -> Result<Self, Malformed> {
        json.as_str()
            .map(str::to_string)
            .ok_or_else(|| wrong("text was expected"))
    }
}

impl<T: Kept> Kept for Vec<T> {
    fn keep(&self, w: &mut Writer) -> Result<Json, NotWritten> {
        T::keep_all(self, w)
    }

    fn restore(json: &Json, r: &mut Reader<'_>) -> Result<Self, Malformed> {
        T::restore_all(json, r)
    }
}

impl<T: Kept> Kept for Option<T> {
    fn keep(&self, w: &mut Writer) -> Result<Json, NotWritten> {
        match self {
            Some(value) => value.keep(w),
            None => Ok(Json::Null),
        }
    }

    fn restore(json: &Json, r: &mut Reader<'_>) -> Result<Self, Malformed> {
        match json {
            Json::Null => Ok(None),
            json => T::restore(json, r).map(Some),
        }
    }
}

impl<T: Kept> Kept for Rc<T> {
    fn keep(&self, w: &mut Writer) -> Result<Json, NotWritten> {
        (**self).keep(w)
    }

    fn restore(json: &Json, r: &mut Reader<'_>) -> Result<Self, Malformed> {
        T::restore(json, r).map(Rc::new)
    }
}

impl<T: Kept> Kept for Box<T> {
    fn keep(&self, w: &mut Writer) -> Result<Json, NotWritten> {
        (**self).keep(w)
    }

    fn restore(json: &Json, r: &mut Reader<'_>) -> Result<Self, Malformed> {
        T::restore(json, r).map(Box::new)
    }
}

/// A pair is a list of its two parts.
impl<A: Kept, B: Kept> Kept for (A, B) {
    fn keep(&self, w: &mut Writer) -> Result<Json, NotWritten> {
        Ok(Json::Array(vec![self.0.keep(w)?, self.1.keep(w)?]))
    }

    fn restore(json: &Json, r: &mut Reader<'_>) -> Result<Self, Malformed> {
        match json.as_array() {
            Some([a, b]) => Ok((A::restore(a, r)?, B::restore(b, r)?)),
            _ => Err(wrong("a pair was expected")),
        }
    }
}

impl Kept for Frame {
    fn keep(&self, w: &mut Writer) -> Result<Json, NotWritten> {
        Ok(w.frame(self))
    }

    fn restore(json: &Json, r: &mut Reader<'_>) -> Result<Self, Malformed> {
        r.frame(json)
    }
}

impl Kept for Table {
    fn keep(&self, w: &mut Writer) -> Result<Json, NotWritten> {
        w.printed(self)
    }

    fn restore(json: &Json, r: &mut Reader<'_>) -> Result<Self, Malformed> {
        r.printed(json)
    }
}

/// A choice among fixed words, written as its word.
macro_rules! kept_words {
    ($ty:ty { $($variant:path => $word:literal),* $(,)? }) => {
        impl Kept for $ty {
            fn keep(&self, _: &mut Writer) -> Result<Json, NotWritten> {
                Ok(Json::text(match self {
                    $($variant => $word),*
                }))
            }

            fn restore(json: &Json, _: &mut Reader<'_>) -> Result<Self, Malformed> {
                match json.as_str() {
                    $(Some($word) => Ok($variant),)*
                    _ => Err(wrong(concat!("a word of ", stringify!($ty), " was expected"))),
                }
            }
        }
    };
}

kept_words!(WeightKind {
    WeightKind::Frequency => "frequency",
    WeightKind::Analytic => "analytic",
    WeightKind::Sampling => "sampling",
});

kept_words!(Alternative {
    Alternative::TwoSided => "two_sided",
    Alternative::Less => "less",
    Alternative::Greater => "greater",
});

kept_words!(Op {
    Op::Pow => "^",
    Op::Mul => "*",
    Op::Div => "/",
    Op::Add => "+",
    Op::Sub => "-",
    Op::Eq => "==",
    Op::Ne => "!=",
    Op::Lt => "<",
    Op::Le => "<=",
    Op::Gt => ">",
    Op::Ge => ">=",
    Op::And => "&&",
    Op::Or => "||",
});

/// A structure, written as an object with a member for each field under the field's name.
macro_rules! kept {
    ($ty:ty { $($field:ident),* $(,)? }) => {
        impl Kept for $ty {
            fn keep(&self, w: &mut Writer) -> Result<Json, NotWritten> {
                Ok(Json::object(vec![
                    $((stringify!($field), self.$field.keep(w)?)),*
                ]))
            }

            fn restore(json: &Json, r: &mut Reader<'_>) -> Result<Self, Malformed> {
                Ok(Self {
                    $($field: Kept::restore(member(json, stringify!($field))?, r)?),*
                })
            }
        }
    };
}

/// The member of an object as the field of that name.
macro_rules! field {
    ($json:expr, $r:expr, $field:ident) => {
        Kept::restore(member($json, stringify!($field))?, $r)?
    };
}

/// One case of a choice: an object whose `is` names the case, with the case's own members.
fn case(is: &str, mut members: Vec<(&str, Json)>) -> Json {
    members.insert(0, ("is", Json::text(is)));
    Json::object(members)
}

kept!(Formula {
    outcome,
    terms,
    intercept
});
kept!(Term { text, kind });
kept!(CaseArm {
    condition,
    written,
    value
});

impl Kept for TermKind {
    fn keep(&self, w: &mut Writer) -> Result<Json, NotWritten> {
        w.deeper()?;
        let kept = match self {
            TermKind::Var(name) => case("variable", vec![("name", name.keep(w)?)]),
            TermKind::Range(first, last, less) => case(
                "range",
                vec![
                    ("first", first.keep(w)?),
                    ("last", last.keep(w)?),
                    ("less", less.keep(w)?),
                ],
            ),
            TermKind::Interaction(terms) => case("interaction", vec![("terms", terms.keep(w)?)]),
            TermKind::Product(terms) => case("product", vec![("terms", terms.keep(w)?)]),
            TermKind::Expr(expr) => case("expression", vec![("expression", expr.keep(w)?)]),
        };
        w.depth -= 1;
        Ok(kept)
    }

    fn restore(json: &Json, r: &mut Reader<'_>) -> Result<Self, Malformed> {
        r.deeper()?;
        let kind = match text_of(json, "is")?.as_str() {
            "variable" => TermKind::Var(field!(json, r, name)),
            "range" => TermKind::Range(
                field!(json, r, first),
                field!(json, r, last),
                field!(json, r, less),
            ),
            "interaction" => TermKind::Interaction(field!(json, r, terms)),
            "product" => TermKind::Product(field!(json, r, terms)),
            "expression" => TermKind::Expr(field!(json, r, expression)),
            other => return Err(wrong(format!("`{other}` is no kind of term"))),
        };
        r.depth -= 1;
        Ok(kind)
    }
}

impl Kept for ColumnExpr {
    fn keep(&self, w: &mut Writer) -> Result<Json, NotWritten> {
        w.deeper()?;
        let kept = match self {
            ColumnExpr::Var(name) => case("variable", vec![("name", name.keep(w)?)]),
            ColumnExpr::Int(n) => case("int", vec![("value", Json::int(*n))]),
            ColumnExpr::Float(x) => case("float", vec![("value", Json::float(*x))]),
            ColumnExpr::Str(text) => case("text", vec![("value", text.keep(w)?)]),
            ColumnExpr::Bool(b) => case("bool", vec![("value", Json::Bool(*b))]),
            ColumnExpr::Na => case("na", Vec::new()),
            ColumnExpr::Word(word) => case("word", vec![("word", word.keep(w)?)]),
            ColumnExpr::Type(name) => case("type", vec![("name", name.keep(w)?)]),
            ColumnExpr::List(items) => case("list", vec![("items", items.keep(w)?)]),
            ColumnExpr::Unary { negate, operand } => case(
                "unary",
                vec![("negate", negate.keep(w)?), ("operand", operand.keep(w)?)],
            ),
            ColumnExpr::Binary { op, lhs, rhs } => case(
                "binary",
                vec![
                    ("op", op.keep(w)?),
                    ("lhs", lhs.keep(w)?),
                    ("rhs", rhs.keep(w)?),
                ],
            ),
            ColumnExpr::Call {
                package,
                name,
                args,
                rest,
                lifted,
                returns,
            } => case(
                "call",
                vec![
                    ("package", package.keep(w)?),
                    ("name", name.keep(w)?),
                    ("args", args.keep(w)?),
                    ("rest", rest.keep(w)?),
                    ("lifted", lifted.keep(w)?),
                    ("returns", returns.keep(w)?),
                ],
            ),
            ColumnExpr::Case(arms) => case("case", vec![("arms", arms.keep(w)?)]),
        };
        w.depth -= 1;
        Ok(kept)
    }

    fn restore(json: &Json, r: &mut Reader<'_>) -> Result<Self, Malformed> {
        r.deeper()?;
        let expr = match text_of(json, "is")?.as_str() {
            "variable" => ColumnExpr::Var(field!(json, r, name)),
            "int" => ColumnExpr::Int(
                member(json, "value")?
                    .as_int()
                    .ok_or_else(|| wrong("a whole number was expected"))?,
            ),
            "float" => ColumnExpr::Float(field!(json, r, value)),
            "text" => ColumnExpr::Str(field!(json, r, value)),
            "bool" => ColumnExpr::Bool(field!(json, r, value)),
            "na" => ColumnExpr::Na,
            "word" => ColumnExpr::Word(field!(json, r, word)),
            "type" => ColumnExpr::Type(field!(json, r, name)),
            "list" => ColumnExpr::List(field!(json, r, items)),
            "unary" => ColumnExpr::Unary {
                negate: field!(json, r, negate),
                operand: field!(json, r, operand),
            },
            "binary" => ColumnExpr::Binary {
                op: field!(json, r, op),
                lhs: field!(json, r, lhs),
                rhs: field!(json, r, rhs),
            },
            "call" => ColumnExpr::Call {
                package: field!(json, r, package),
                name: field!(json, r, name),
                args: field!(json, r, args),
                rest: field!(json, r, rest),
                lifted: field!(json, r, lifted),
                returns: field!(json, r, returns),
            },
            "case" => ColumnExpr::Case(field!(json, r, arms)),
            other => return Err(wrong(format!("`{other}` is no kind of expression"))),
        };
        r.depth -= 1;
        Ok(expr)
    }
}

/// The key of a level of a fixed effect: an object of one member, named for what the key is.
impl Kept for Key {
    fn keep(&self, _: &mut Writer) -> Result<Json, NotWritten> {
        Ok(match self {
            Key::Bool(b) => Json::object(vec![("bool", Json::Bool(*b))]),
            Key::Number(x) => Json::object(vec![("number", Json::float(*x))]),
            Key::Text(text) => Json::object(vec![("text", Json::text(text.as_str()))]),
            Key::Date(days) => Json::object(vec![("date", Json::int(i64::from(*days)))]),
            Key::DateTime(micros) => Json::object(vec![("datetime", Json::int(*micros))]),
            Key::Level(level) => Json::object(vec![("level", Json::int(i64::from(*level)))]),
            Key::Na => Json::object(vec![("na", Json::Bool(true))]),
            Key::Identity(bytes) => Json::object(vec![(
                "identity",
                Json::text(bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()),
            )]),
        })
    }

    fn restore(json: &Json, _: &mut Reader<'_>) -> Result<Self, Malformed> {
        let no_key = || wrong("the key of a level was expected");
        let small = |json: &Json| json.as_int().and_then(|n| i32::try_from(n).ok());
        if json.get("na").is_some() {
            Ok(Key::Na)
        } else if let Some(b) = json.get("bool") {
            b.as_bool().map(Key::Bool).ok_or_else(no_key)
        } else if let Some(x) = json.get("number") {
            x.as_float().map(Key::Number).ok_or_else(no_key)
        } else if let Some(text) = json.get("text") {
            text.as_str()
                .map(|text| Key::Text(text.to_string()))
                .ok_or_else(no_key)
        } else if let Some(days) = json.get("date") {
            small(days).map(Key::Date).ok_or_else(no_key)
        } else if let Some(micros) = json.get("datetime") {
            micros.as_int().map(Key::DateTime).ok_or_else(no_key)
        } else if let Some(level) = json.get("level") {
            small(level).map(Key::Level).ok_or_else(no_key)
        } else if let Some(hex) = json.get("identity").and_then(Json::as_str) {
            if !hex.len().is_multiple_of(2) || !hex.is_ascii() {
                return Err(no_key());
            }
            (0..hex.len() / 2)
                .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok())
                .collect::<Option<Vec<u8>>>()
                .map(Key::Identity)
                .ok_or_else(no_key)
        } else {
            Err(no_key())
        }
    }
}

kept!(FitSource {
    frame,
    weights,
    cluster
});
kept!(FixedEffect {
    name,
    variables,
    keys,
    values
});
kept!(Instrumented {
    endogenous,
    excluded,
    included,
    effects,
    instrumented_columns,
    instruments_kept,
    strength,
    effective,
    first
});
kept!(LikelihoodFit {
    outcome,
    eta,
    weights,
    null_log_likelihood,
    pseudo,
    family,
    link,
    deviance,
    null_deviance,
    df_deviance,
    df_null,
    iterations,
    converged,
    method
});
kept!(Hypotheses { h0, h1, symbols });
kept!(Estimate {
    label,
    value,
    ci,
    decimals,
    std_error,
    reached
});
kept!(Statistic { name, value, df });
kept!(TermTest {
    term,
    statistic,
    p_value,
    effect,
    estimate,
    std_error
});
kept!(GroupMean {
    label,
    n,
    mean,
    variance,
    centred
});
kept!(ModelFactor { name, levels });
kept!(ModelTerm {
    label,
    factors,
    numbers
});
kept!(ModelFit {
    outcome,
    formula,
    factors,
    numbers,
    terms,
    columns,
    scales,
    order,
    rank,
    triangle,
    effects,
    residual_df,
    residual_ms,
    n
});

impl Kept for ColumnPart {
    fn keep(&self, w: &mut Writer) -> Result<Json, NotWritten> {
        Ok(match self {
            ColumnPart::Number(x) => case("number", vec![("value", Json::float(*x))]),
            ColumnPart::Level { factor, weights } => case(
                "level",
                vec![("factor", factor.keep(w)?), ("weights", weights.keep(w)?)],
            ),
        })
    }

    fn restore(json: &Json, r: &mut Reader<'_>) -> Result<Self, Malformed> {
        match text_of(json, "is")?.as_str() {
            "number" => Ok(ColumnPart::Number(field!(json, r, value))),
            "level" => Ok(ColumnPart::Level {
                factor: field!(json, r, factor),
                weights: field!(json, r, weights),
            }),
            other => Err(wrong(format!("`{other}` is no part of a column"))),
        }
    }
}

impl Kept for FollowUp {
    fn keep(&self, w: &mut Writer) -> Result<Json, NotWritten> {
        Ok(match self {
            FollowUp::OneWay {
                outcome,
                factor,
                groups,
                pooled,
            } => case(
                "one_way",
                vec![
                    ("outcome", outcome.keep(w)?),
                    ("factor", factor.keep(w)?),
                    ("groups", groups.keep(w)?),
                    ("pooled", pooled.keep(w)?),
                ],
            ),
            FollowUp::Factorial(fit) => case("factorial", vec![("fit", fit.keep(w)?)]),
            FollowUp::Margins { se_kind } => case("margins", vec![("se_kind", se_kind.keep(w)?)]),
            FollowUp::Curve {
                kind,
                thresholds,
                sensitivity,
                specificity,
                precision,
                prevalence,
            } => case(
                "curve",
                vec![
                    ("kind", kind.keep(w)?),
                    ("thresholds", thresholds.keep(w)?),
                    ("sensitivity", sensitivity.keep(w)?),
                    ("specificity", specificity.keep(w)?),
                    ("precision", precision.keep(w)?),
                    ("prevalence", prevalence.keep(w)?),
                ],
            ),
        })
    }

    fn restore(json: &Json, r: &mut Reader<'_>) -> Result<Self, Malformed> {
        match text_of(json, "is")?.as_str() {
            "one_way" => Ok(FollowUp::OneWay {
                outcome: field!(json, r, outcome),
                factor: field!(json, r, factor),
                groups: field!(json, r, groups),
                pooled: field!(json, r, pooled),
            }),
            "factorial" => Ok(FollowUp::Factorial(field!(json, r, fit))),
            "margins" => Ok(FollowUp::Margins {
                se_kind: field!(json, r, se_kind),
            }),
            "curve" => Ok(FollowUp::Curve {
                kind: field!(json, r, kind),
                thresholds: field!(json, r, thresholds),
                sensitivity: field!(json, r, sensitivity),
                specificity: field!(json, r, specificity),
                precision: field!(json, r, precision),
                prevalence: field!(json, r, prevalence),
            }),
            other => Err(wrong(format!("`{other}` is nothing a test leaves"))),
        }
    }
}

/// The names of the columns of a fit's coefficient table, after `term`.
const COEFFICIENTS: [&str; 6] = [
    "estimate",
    "std_error",
    "statistic",
    "p_value",
    "ci_lower",
    "ci_upper",
];

/// A list of named things as objects of two members.
fn named<T: Kept>(
    items: &[(String, T)],
    name: &str,
    value: &str,
    w: &mut Writer,
) -> Result<Json, NotWritten> {
    let mut kept = Vec::with_capacity(items.len());
    for (item, of) in items {
        kept.push(Json::object(vec![
            (name, Json::text(item.as_str())),
            (value, of.keep(w)?),
        ]));
    }
    Ok(Json::Array(kept))
}

fn named_back<T: Kept>(
    json: &Json,
    name: &str,
    value: &str,
    r: &mut Reader<'_>,
) -> Result<Vec<(String, T)>, Malformed> {
    json.as_array()
        .ok_or_else(|| wrong("a list was expected"))?
        .iter()
        .map(|item| Ok((text_of(item, name)?, T::restore(member(item, value)?, r)?)))
        .collect()
}

/// The public members of a fit, which follow its `type`: what the result interface gives
/// (`estimates`, `std_errors`, `p_values`, `ci`, `n_obs`, `summary`) and the measures of fit.
pub(super) fn fit_public(
    fit: &Fit,
    w: &mut Writer,
) -> Result<Vec<(&'static str, Json)>, NotWritten> {
    let k = fit.terms.len();
    let lower: Vec<f64> = fit.intervals.iter().map(|(lower, _)| *lower).collect();
    let upper: Vec<f64> = fit.intervals.iter().map(|(_, upper)| *upper).collect();
    let vectors: [&[f64]; 6] = [
        &fit.estimates,
        &fit.std_errors,
        &fit.statistics,
        &fit.p_values,
        &lower,
        &upper,
    ];
    if vectors.iter().any(|vector| vector.len() != k) {
        return Err(NotWritten::Table(format!(
            "a fit of {k} terms has figures for another number of them"
        )));
    }
    // A figure that could not be computed is a missing value of the table.
    let mut columns = vec![(
        "term".to_string(),
        Column::strs(fit.terms.iter().map(|term| Some(term.as_str()))),
    )];
    for (name, vector) in COEFFICIENTS.iter().zip(vectors) {
        let column = Column::floats(vector.iter().map(|x| (!x.is_nan()).then_some(*x))).0;
        columns.push((name.to_string(), column));
    }
    let coefficients = Columns::new(columns).map_err(|e| NotWritten::Table(format!("{e:?}")))?;
    Ok(vec![
        ("kind", Json::text(fit.kind)),
        ("name", fit.name.keep(w)?),
        ("method", fit.method.keep(w)?),
        ("formula", fit.formula.keep(w)?),
        ("coefficients", w.table(coefficients)),
        ("omitted", fit.omitted.keep(w)?),
        ("se_kind", fit.se_kind.keep(w)?),
        ("level", fit.level.keep(w)?),
        ("n", fit.n.keep(w)?),
        ("dropped", fit.dropped.keep(w)?),
        ("dropped_in", named(&fit.dropped_in, "variable", "rows", w)?),
        ("df_residual", fit.df_residual.keep(w)?),
        ("frame_rows", fit.frame_rows.keep(w)?),
        ("r_squared", fit.r_squared.keep(w)?),
        ("adjusted_r_squared", fit.adjusted_r_squared.keep(w)?),
        ("r_squared_within", fit.r_squared_within.keep(w)?),
        (
            "adjusted_r_squared_within",
            fit.adjusted_r_squared_within.keep(w)?,
        ),
        ("log_likelihood", fit.log_likelihood.keep(w)?),
        (
            "residual_sum_of_squares",
            fit.residual_sum_of_squares.keep(w)?,
        ),
        ("sigma", fit.sigma.keep(w)?),
        ("condition_number", fit.condition_number.keep(w)?),
        ("singletons", fit.singletons.keep(w)?),
        ("absorbed_parameters", fit.absorbed_parameters.keep(w)?),
        ("levels", named(&fit.levels, "variable", "levels", w)?),
        ("notes", fit.notes.keep(w)?),
        ("warnings", fit.warnings.keep(w)?),
        ("summary", fit.summary.keep(w)?),
    ])
}

/// The state of a fit: what the engine holds of it beyond its public members.
pub(super) fn fit_state(fit: &Fit, w: &mut Writer) -> Result<Json, NotWritten> {
    Ok(Json::object(vec![
        ("vcov", fit.vcov.keep(w)?),
        ("rows", fit.rows.keep(w)?),
        ("residuals", fit.residuals.keep(w)?),
        ("fitted", fit.fitted.keep(w)?),
        ("leverage", fit.leverage.keep(w)?),
        ("term_sd", fit.term_sd.keep(w)?),
        ("outcome_sd", fit.outcome_sd.keep(w)?),
        ("model", fit.model.keep(w)?),
        ("weights", fit.weights.keep(w)?),
        ("weight_kind", fit.weight_kind.keep(w)?),
        ("source", fit.source.keep(w)?),
        ("gram", fit.gram.keep(w)?),
        ("inverse_gram", fit.inverse_gram.keep(w)?),
        ("effects", fit.effects.keep(w)?),
        ("instrumented", fit.instrumented.keep(w)?),
        ("likelihood", fit.likelihood.keep(w)?),
    ]))
}

/// The fit its public members and its state are. `p` reads the public tables and `s` the
/// tables of the state.
pub(super) fn fit_restore(
    public: &Json,
    state: &Json,
    p: &mut Reader<'_>,
    s: &mut Reader<'_>,
) -> Result<Fit, Malformed> {
    let kind = text_of(public, "kind")?;
    let kind = FIT_KINDS
        .into_iter()
        .find(|known| *known == kind)
        .ok_or_else(|| wrong(format!("`{kind}` is no kind of fit")))?;
    let coefficients = p.table(public, "coefficients")?;
    let terms: Vec<String> = match coefficients.column("term").and_then(Column::as_strs) {
        Some(terms) if coefficients.n_cols() == 1 + COEFFICIENTS.len() => terms
            .map(|term| term.map(str::to_string))
            .collect::<Option<Vec<String>>>()
            .ok_or_else(|| wrong("a term of a fit has no name"))?,
        _ => return Err(wrong("the coefficient table of a fit is not one")),
    };
    let mut vectors: Vec<Vec<f64>> = Vec::with_capacity(COEFFICIENTS.len());
    for name in COEFFICIENTS {
        let column = coefficients
            .column(name)
            .and_then(Column::as_floats)
            .ok_or_else(|| wrong(format!("the coefficient table of a fit has no `{name}`")))?;
        vectors.push(column.map(|x| x.unwrap_or(f64::NAN)).collect());
    }
    let upper = vectors.pop().unwrap_or_default();
    let lower = vectors.pop().unwrap_or_default();
    let p_values = vectors.pop().unwrap_or_default();
    let statistics = vectors.pop().unwrap_or_default();
    let std_errors = vectors.pop().unwrap_or_default();
    let estimates = vectors.pop().unwrap_or_default();
    Ok(Fit {
        kind,
        name: field!(public, p, name),
        method: field!(public, p, method),
        formula: field!(public, p, formula),
        terms,
        omitted: field!(public, p, omitted),
        estimates,
        std_errors,
        statistics,
        p_values,
        intervals: lower.into_iter().zip(upper).collect(),
        vcov: field!(state, s, vcov),
        se_kind: field!(public, p, se_kind),
        level: field!(public, p, level),
        n: field!(public, p, n),
        dropped: field!(public, p, dropped),
        dropped_in: named_back(member(public, "dropped_in")?, "variable", "rows", p)?,
        df_residual: field!(public, p, df_residual),
        rows: field!(state, s, rows),
        residuals: field!(state, s, residuals),
        fitted: field!(state, s, fitted),
        leverage: field!(state, s, leverage),
        r_squared: field!(public, p, r_squared),
        adjusted_r_squared: field!(public, p, adjusted_r_squared),
        log_likelihood: field!(public, p, log_likelihood),
        residual_sum_of_squares: field!(public, p, residual_sum_of_squares),
        sigma: field!(public, p, sigma),
        condition_number: field!(public, p, condition_number),
        notes: field!(public, p, notes),
        warnings: field!(public, p, warnings),
        term_sd: field!(state, s, term_sd),
        outcome_sd: field!(state, s, outcome_sd),
        summary: field!(public, p, summary),
        model: field!(state, s, model),
        levels: named_back(member(public, "levels")?, "variable", "levels", p)?,
        frame_rows: field!(public, p, frame_rows),
        weights: field!(state, s, weights),
        weight_kind: field!(state, s, weight_kind),
        source: field!(state, s, source),
        gram: field!(state, s, gram),
        inverse_gram: field!(state, s, inverse_gram),
        effects: field!(state, s, effects),
        singletons: field!(public, p, singletons),
        absorbed_parameters: field!(public, p, absorbed_parameters),
        r_squared_within: field!(public, p, r_squared_within),
        adjusted_r_squared_within: field!(public, p, adjusted_r_squared_within),
        instrumented: field!(state, s, instrumented),
        likelihood: field!(state, s, likelihood),
    })
}

/// The public members of a test result, which follow its `type`: every figure and every
/// line it prints. What it leaves for a call that follows it (`contrasts`, `pairwise`) is
/// its state.
pub(super) fn test_public(
    test: &TestResult,
    w: &mut Writer,
) -> Result<Vec<(&'static str, Json)>, NotWritten> {
    Ok(vec![
        ("method", test.method.keep(w)?),
        ("title", test.title.keep(w)?),
        ("hypotheses", test.hypotheses.keep(w)?),
        ("alternative", test.alternative.keep(w)?),
        ("header", test.header.keep(w)?),
        ("table", test.table.keep(w)?),
        ("estimate", test.estimate.keep(w)?),
        ("statistic", test.statistic.keep(w)?),
        ("p_value", test.p_value.keep(w)?),
        ("terms", test.terms.keep(w)?),
        ("effect", test.effect.keep(w)?),
        ("level", test.level.keep(w)?),
        ("alpha", test.alpha.keep(w)?),
        ("after", test.after.keep(w)?),
        ("notes", test.notes.keep(w)?),
        ("n", test.n.keep(w)?),
        ("dropped", test.dropped.keep(w)?),
    ])
}

/// The state of a test result, where it has one.
pub(super) fn test_state(follow_up: &FollowUp, w: &mut Writer) -> Result<Json, NotWritten> {
    follow_up.keep(w)
}

/// The test result its public members are, with what its state says it left.
pub(super) fn test_restore(
    public: &Json,
    state: Option<&Json>,
    p: &mut Reader<'_>,
    s: &mut Reader<'_>,
) -> Result<TestResult, Malformed> {
    Ok(TestResult {
        method: field!(public, p, method),
        title: field!(public, p, title),
        hypotheses: field!(public, p, hypotheses),
        alternative: field!(public, p, alternative),
        header: field!(public, p, header),
        table: field!(public, p, table),
        estimate: field!(public, p, estimate),
        statistic: field!(public, p, statistic),
        p_value: field!(public, p, p_value),
        terms: field!(public, p, terms),
        effect: field!(public, p, effect),
        level: field!(public, p, level),
        alpha: field!(public, p, alpha),
        after: field!(public, p, after),
        notes: field!(public, p, notes),
        n: field!(public, p, n),
        dropped: field!(public, p, dropped),
        follow_up: match state {
            Some(state) => Some(Rc::new(FollowUp::restore(state, s)?)),
            None => None,
        },
    })
}

pub(super) mod plots;

#[cfg(test)]
mod tests {
    use super::*;

    /// Keep the value, write the JSON and the tables to text and files, and restore it from
    /// what is read of them.
    fn kept_and_restored<T: Kept + std::fmt::Debug>(value: &T) -> T {
        let mut w = Writer {
            tables: Vec::new(),
            depth: 0,
            state_tables: Vec::new(),
            state_values: Vec::new(),
            public_only: false,
            placed: false,
        };
        let json = value.keep(&mut w).unwrap();
        let json = Json::parse(&json.write()).unwrap();
        let tables: Vec<Columns> = w
            .tables
            .iter()
            .map(|table| {
                let file = zeff_columns::write_arrow_file(table).unwrap();
                zeff_columns::read_arrow_file(&file).unwrap().table
            })
            .collect();
        let mut r = Reader {
            tables: &tables,
            used: vec![false; tables.len()],
            depth: 0,
            state: None,
        };
        let back = T::restore(&json, &mut r).unwrap();
        assert!(r.used.iter().all(|used| *used), "a table was not read");
        assert_eq!(w.depth, 0);
        assert_eq!(r.depth, 0);
        back
    }

    fn same<T: Kept + std::fmt::Debug>(value: &T) {
        assert_eq!(
            format!("{:?}", kept_and_restored(value)),
            format!("{value:?}")
        );
    }

    #[test]
    fn numbers_are_kept_to_the_bit_short_or_long() {
        let odd = [
            0.1,
            -0.0,
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::MIN_POSITIVE / 8.0,
            f64::MAX,
            1e300,
        ];
        for length in [0, 1, INLINE_ITEMS, INLINE_ITEMS + 1, 1000] {
            let floats: Vec<f64> = (0..length)
                .map(|i| odd[i % odd.len()] * if i % 3 == 0 { 1.0 } else { 0.5 })
                .collect();
            let back = kept_and_restored(&floats);
            assert_eq!(back.len(), floats.len());
            assert!(
                back.iter()
                    .zip(&floats)
                    .all(|(a, b)| a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan()))
            );
            let counts: Vec<usize> = (0..length).map(|i| i * 7_000_000_007).collect();
            assert_eq!(kept_and_restored(&counts), counts);
        }
        same(&(Some(f64::NAN), None::<f64>));
        same(&vec![(String::from("é"), Some(1.5)), (String::new(), None)]);
        same(&Some(Rc::new(Box::new(vec![vec![1usize, 2], Vec::new()]))));
    }

    #[test]
    fn every_key_term_and_expression_is_kept() {
        let keys = vec![
            Key::Bool(true),
            Key::Number(-0.5),
            Key::Number(f64::INFINITY),
            Key::Text("NaN".to_string()),
            Key::Text(String::new()),
            Key::Date(-1),
            Key::DateTime(i64::MIN),
            Key::Level(3),
            Key::Na,
            Key::Identity(vec![0, 255, 16]),
            Key::Identity(Vec::new()),
        ];
        same(&FixedEffect {
            name: "firm:year".to_string(),
            variables: vec!["firm".to_string(), "year".to_string()],
            keys: vec![keys.clone(), Vec::new(), keys],
            values: vec![1.5; 70],
        });
        let var = |name: &str| ColumnExpr::Var(name.to_string());
        let call = ColumnExpr::Call {
            package: "core".to_string(),
            name: "log".to_string(),
            args: vec![Some(var("wage")), None],
            rest: vec![ColumnExpr::Na, ColumnExpr::Word("sum".to_string())],
            lifted: true,
            returns: "Float".to_string(),
        };
        let every = ColumnExpr::List(vec![
            ColumnExpr::Int(i64::MIN),
            ColumnExpr::Float(-0.0),
            ColumnExpr::Float(f64::INFINITY),
            ColumnExpr::Str("two\nlines".to_string()),
            ColumnExpr::Bool(false),
            ColumnExpr::Type("Float".to_string()),
            ColumnExpr::Unary {
                negate: true,
                operand: Box::new(call.clone()),
            },
            ColumnExpr::Case(vec![
                CaseArm {
                    condition: Some(var("female")),
                    written: "female".to_string(),
                    value: ColumnExpr::Int(1),
                },
                CaseArm {
                    condition: None,
                    written: "_".to_string(),
                    value: call,
                },
            ]),
        ]);
        let ops = [
            Op::Pow,
            Op::Mul,
            Op::Div,
            Op::Add,
            Op::Sub,
            Op::Eq,
            Op::Ne,
            Op::Lt,
            Op::Le,
            Op::Gt,
            Op::Ge,
            Op::And,
            Op::Or,
        ];
        let mut expr = every;
        for op in ops {
            expr = ColumnExpr::Binary {
                op,
                lhs: Box::new(expr),
                rhs: Box::new(var("x")),
            };
        }
        let term = |text: &str, kind: TermKind| Term {
            text: text.to_string(),
            kind,
        };
        let educ = term("educ", TermKind::Var("educ".to_string()));
        same(&Formula {
            outcome: Some(term("log(wage)", TermKind::Expr(expr))),
            terms: vec![
                educ.clone(),
                term(
                    "x1..x9 - x3",
                    TermKind::Range("x1".to_string(), "x9".to_string(), vec!["x3".to_string()]),
                ),
                term(
                    "educ:female",
                    TermKind::Interaction(vec![educ.clone(), educ.clone()]),
                ),
                term("educ * female", TermKind::Product(vec![educ.clone(), educ])),
            ],
            intercept: false,
        });
        for kind in [
            WeightKind::Frequency,
            WeightKind::Analytic,
            WeightKind::Sampling,
        ] {
            same(&kind);
        }
        for alternative in [
            Alternative::TwoSided,
            Alternative::Less,
            Alternative::Greater,
        ] {
            same(&alternative);
        }
    }

    #[test]
    fn everything_a_test_leaves_is_kept() {
        same(&FollowUp::OneWay {
            outcome: "wage".to_string(),
            factor: "industry".to_string(),
            groups: vec![GroupMean {
                label: "Retail".to_string(),
                n: 12.0,
                mean: 1.5,
                variance: 0.25,
                centred: -0.0,
            }],
            pooled: true,
        });
        same(&FollowUp::Margins {
            se_kind: "delta method".to_string(),
        });
        same(&FollowUp::Curve {
            kind: "roc".to_string(),
            thresholds: vec![f64::INFINITY, 0.5, 0.25],
            sensitivity: (0..200).map(|i| i as f64 / 200.0).collect(),
            specificity: Vec::new(),
            precision: vec![f64::NAN],
            prevalence: 0.2,
        });
        same(&FollowUp::Factorial(ModelFit {
            outcome: "wage".to_string(),
            formula: "wage ~ a * b".to_string(),
            factors: vec![ModelFactor {
                name: "a".to_string(),
                levels: vec!["low".to_string(), "high".to_string()],
            }],
            numbers: vec![("x".to_string(), 2.5)],
            terms: vec![ModelTerm {
                label: "a:x".to_string(),
                factors: vec![0],
                numbers: vec![0],
            }],
            columns: vec![vec![
                ColumnPart::Number(1.0),
                ColumnPart::Level {
                    factor: 0,
                    weights: vec![0.5, -0.5],
                },
            ]],
            scales: vec![1.0, 2.0],
            order: vec![1, 0],
            rank: 2,
            triangle: vec![1.0, 0.5, 2.0],
            effects: vec![0.25, f64::NAN],
            residual_df: 10.0,
            residual_ms: 0.75,
            n: 12.0,
        }));
    }

    /// Every case of every choice a plot holds, and a diagram with its graph.
    #[test]
    fn every_part_of_a_plot_is_kept() {
        use zeff_core::dag::{Dag, Edge, Link};
        use zeff_core::value::{
            Aesthetic, Arrangement, AxisKind, BinRule, BinScale, Coord, Diagram, FacetScales,
            Kernel, LegendPlace, Mark, Palette, PlotAxis, PlotComputed, PlotConstant, PlotFacet,
            PlotLabels, PlotLayer, PlotMapping, PlotScale, PlotSetting, PlotTheme, Sides, Stacking,
            Stairs, Stat, ThemeMode, ThemeName,
        };
        use zeff_numeric::random::Stream;
        let aesthetics = [
            Aesthetic::X,
            Aesthetic::Y,
            Aesthetic::Color,
            Aesthetic::Fill,
            Aesthetic::Size,
            Aesthetic::Shape,
            Aesthetic::Group,
            Aesthetic::Label,
            Aesthetic::Linetype,
            Aesthetic::Low,
            Aesthetic::High,
        ];
        let settings = [
            PlotSetting::Colour {
                hex: "#4682b4".to_string(),
                written: "steelblue".to_string(),
            },
            PlotSetting::Size(2.5),
            PlotSetting::Place(-0.0),
            PlotSetting::Moment(1e15),
        ];
        let mut constants: Vec<PlotConstant> = aesthetics
            .iter()
            .zip(settings.iter().cycle())
            .map(|(aesthetic, value)| PlotConstant {
                aesthetic: *aesthetic,
                value: value.clone(),
            })
            .collect();
        for name in zeff_plot::shape::NAMED {
            constants.push(PlotConstant {
                aesthetic: Aesthetic::Shape,
                value: PlotSetting::Shape(name),
            });
        }
        for line in zeff_plot::drawing::LineType::ALL {
            constants.push(PlotConstant {
                aesthetic: Aesthetic::Linetype,
                value: PlotSetting::Line(line.name()),
            });
        }
        same(&constants);
        let marks = vec![
            Mark::Points,
            Mark::Lines,
            Mark::Step(Stairs::LevelFirst),
            Mark::Step(Stairs::UprightFirst),
            Mark::Step(Stairs::Halfway),
            Mark::Area(Stacking::Overlay),
            Mark::Area(Stacking::Stack),
            Mark::Area(Stacking::Share),
            Mark::Ribbon,
            Mark::Hline,
            Mark::Vline,
            Mark::Rug(Sides::X),
            Mark::Rug(Sides::Y),
            Mark::Rug(Sides::Both),
            Mark::Bars(Arrangement::Stack),
            Mark::Bars(Arrangement::Dodge),
            Mark::Bars(Arrangement::Share),
            Mark::Tile,
            Mark::Text,
            Mark::Box(true),
            Mark::Box(false),
            Mark::Errorbars,
        ];
        let mut stats = vec![
            None,
            Some(Stat::Line { level: 0.9 }),
            Some(Stat::Confidence { level: 0.99 }),
        ];
        for (rule, scale) in [
            (BinRule::Count(40), BinScale::Count),
            (BinRule::Sturges, BinScale::Density),
            (BinRule::Scott, BinScale::Fraction),
            (BinRule::Fd, BinScale::Percent),
        ] {
            stats.push(Some(Stat::Bins {
                rule,
                binwidth: Some(0.5),
                start: None,
                scale,
            }));
        }
        for kernel in [
            Kernel::Gaussian,
            Kernel::Epanechnikov,
            Kernel::Rectangular,
            Kernel::Triangular,
            Kernel::Biweight,
            Kernel::Cosine,
        ] {
            stats.push(Some(Stat::Density {
                bandwidth: None,
                adjust: 1.5,
                kernel,
            }));
        }
        let values = Rc::new(Column::floats([Some(1.5), None, Some(-0.0)]).0);
        let mut stream = Stream::for_call(u64::MAX - 5, 3, 1, 2);
        for _ in 0..7 {
            stream.next_u32();
        }
        let layers: Vec<PlotLayer> = marks
            .into_iter()
            .zip(stats.into_iter().cycle())
            .enumerate()
            .map(|(i, (mark, stat))| PlotLayer {
                mark,
                data: None,
                alpha: 0.3,
                size: (i % 2 == 0).then_some(2.0),
                jitter: 0.25,
                nudge: (0.5, -0.5),
                width: None,
                stream: (i % 3 == 0).then(|| stream.clone()),
                stat,
                computed: vec![(Aesthetic::Y, values.clone())],
                mappings: vec![PlotMapping {
                    aesthetic: Aesthetic::X,
                    variable: "log(wage)".to_string(),
                    computed: Some(PlotComputed {
                        expr: ColumnExpr::Var("wage".to_string()),
                        values: values.clone(),
                    }),
                }],
                constants: Vec::new(),
            })
            .collect();
        same(&layers);
        same(&vec![
            Coord::Cartesian,
            Coord::Flip,
            Coord::Fixed(1.5),
            Coord::Polar,
        ]);
        same(&vec![
            PlotScale {
                aesthetic: Aesthetic::Color,
                palette: Palette::OkabeIto,
                limits: None,
            },
            PlotScale {
                aesthetic: Aesthetic::Fill,
                palette: Palette::Viridis,
                limits: Some((0.0, 1.0)),
            },
            PlotScale {
                aesthetic: Aesthetic::Color,
                palette: Palette::Colours(vec![("#ff0000".to_string(), "red".to_string())]),
                limits: None,
            },
            PlotScale {
                aesthetic: Aesthetic::Size,
                palette: Palette::Sizes {
                    smallest: None,
                    largest: 4.0,
                },
                limits: None,
            },
            PlotScale {
                aesthetic: Aesthetic::Shape,
                palette: Palette::Shapes(zeff_plot::shape::NAMED.to_vec()),
                limits: None,
            },
        ]);
        for kind in [
            AxisKind::Linear,
            AxisKind::Log,
            AxisKind::Sqrt,
            AxisKind::Date,
        ] {
            same(&PlotAxis {
                aesthetic: Aesthetic::X,
                kind,
                limits: (None, Some(10.0)),
                breaks: Some(vec![1.0, 10.0]),
                labels: Some(vec!["one".to_string(), "ten".to_string()]),
                pattern: Some("%Y".to_string()),
            });
        }
        for scales in [
            FacetScales::Fixed,
            FacetScales::Free,
            FacetScales::FreeX,
            FacetScales::FreeY,
        ] {
            same(&PlotFacet {
                by: vec!["industry".to_string()],
                rows: None,
                cols: Some("female".to_string()),
                scales,
            });
        }
        for (name, mode) in [
            (ThemeName::Journal, ThemeMode::Light),
            (ThemeName::Minimal, ThemeMode::Dark),
            (ThemeName::Slide, ThemeMode::Light),
            (ThemeName::Screen, ThemeMode::Dark),
        ] {
            same(&PlotTheme {
                name,
                base_size: Some(11.0),
                mode,
            });
        }
        same(&vec![
            LegendPlace::Right,
            LegendPlace::Top,
            LegendPlace::Bottom,
            LegendPlace::None,
            LegendPlace::Direct,
        ]);
        same(&PlotLabels {
            title: Some("a \"title\"".to_string()),
            subtitle: None,
            x: Some(String::new()),
            y: None,
            color: Some("é".to_string()),
            caption: None,
            fill: None,
            size: None,
            shape: None,
        });
        let dag = Dag::new(
            vec!["z".to_string(), "x".to_string(), "y".to_string()],
            vec![
                Edge {
                    from: 0,
                    to: 1,
                    link: Link::Directed,
                },
                Edge {
                    from: 1,
                    to: 2,
                    link: Link::Bidirected,
                },
                Edge {
                    from: 0,
                    to: 2,
                    link: Link::Undirected,
                },
            ],
            vec![2, 0],
            vec![1],
        );
        let dag = Rc::new(dag);
        same(&Diagram {
            dag: Rc::clone(&dag),
            exposure: Some(1),
            outcome: None,
            right: true,
            same_rank: vec![vec![0, 1], Vec::new()],
            spacing: Some((1.5, 2.0)),
            at: Some(vec![(0.0, 1.0), (-1.0, 0.5), (2.0, 2.0)]),
            notes: None,
        });
        // With what the graph says for the figure: every part and every kind of path.
        {
            use zeff_core::value::{DiagramNotes, DiagramPart, DiagramPath, DiagramPathKind};
            let kinds = [
                DiagramPathKind::Causal,
                DiagramPathKind::BackDoor,
                DiagramPathKind::Other,
            ];
            same(&Diagram {
                dag,
                exposure: Some(1),
                outcome: Some(2),
                right: false,
                same_rank: Vec::new(),
                spacing: None,
                at: None,
                notes: Some(DiagramNotes {
                    parts: DiagramPart::ALL
                        .into_iter()
                        .map(Some)
                        .chain([None])
                        .collect(),
                    given: vec![Vec::new(), vec![2, 0], vec![1]],
                    unsettled: 3,
                    paths: kinds
                        .into_iter()
                        .enumerate()
                        .map(|(at, kind)| DiagramPath {
                            nodes: vec![1, at, 2],
                            edges: vec![at, 0],
                            kind,
                            open: at != 1,
                        })
                        .collect(),
                    complete: false,
                }),
            });
        }
        // A stream is kept wherever it stands, and what is no stream is refused.
        let mut r = Reader {
            tables: &[],
            used: Vec::new(),
            depth: 0,
            state: None,
        };
        let parse = |text: &str| Json::parse(text).unwrap();
        assert!(Stream::restore(&parse("[\"1\", \"2\", \"0\", \"0\", \"0\"]"), &mut r).is_ok());
        assert!(Stream::restore(&parse("[\"1\", \"2\", \"0\", \"0\"]"), &mut r).is_err());
        assert!(Stream::restore(&parse("[\"1\", \"g\", \"0\", \"0\", \"0\"]"), &mut r).is_err());
        assert!(
            Stream::restore(
                &parse("[\"1\", \"100000000\", \"0\", \"0\", \"0\"]"),
                &mut r
            )
            .is_err()
        );
        assert!(Mark::restore(&parse("{\"is\": \"pie\"}"), &mut r).is_err());
        assert!(
            PlotSetting::restore(&parse("{\"is\": \"shape\", \"name\": \"heart\"}"), &mut r)
                .is_err()
        );
        assert!(
            PlotSetting::restore(&parse("{\"is\": \"line\", \"name\": \"wavy\"}"), &mut r).is_err()
        );
        assert!(Coord::restore(&parse("{\"is\": \"map\"}"), &mut r).is_err());
    }

    #[test]
    fn what_is_not_a_kept_value_is_refused() {
        let mut r = Reader {
            tables: &[],
            used: Vec::new(),
            depth: 0,
            state: None,
        };
        let parse = |text: &str| Json::parse(text).unwrap();
        assert!(Key::restore(&parse("{\"colour\": 1}"), &mut r).is_err());
        assert!(Key::restore(&parse("{\"identity\": \"0g\"}"), &mut r).is_err());
        assert!(Key::restore(&parse("{\"identity\": \"abc\"}"), &mut r).is_err());
        assert!(Key::restore(&parse("{\"date\": 2147483648}"), &mut r).is_err());
        assert!(Op::restore(&parse("\"%\""), &mut r).is_err());
        assert!(WeightKind::restore(&parse("\"heavy\""), &mut r).is_err());
        assert!(TermKind::restore(&parse("{\"is\": \"spline\"}"), &mut r).is_err());
        assert!(ColumnExpr::restore(&parse("{\"is\": \"lambda\"}"), &mut r).is_err());
        assert!(FollowUp::restore(&parse("{\"is\": \"nothing\"}"), &mut r).is_err());
        assert!(<(f64, f64)>::restore(&parse("[1.0]"), &mut r).is_err());
        assert!(usize::restore(&parse("-1"), &mut r).is_err());
        assert!(Vec::<f64>::restore(&parse("{\"length\": 3, \"table\": 0}"), &mut r).is_err());
        // An expression nested deeper than a value may nest is refused, not followed.
        let mut deep = ColumnExpr::Na;
        for _ in 0..super::super::DEEPEST {
            deep = ColumnExpr::Unary {
                negate: false,
                operand: Box::new(deep),
            };
        }
        let mut w = Writer {
            tables: Vec::new(),
            depth: 0,
            state_tables: Vec::new(),
            state_values: Vec::new(),
            public_only: false,
            placed: false,
        };
        assert_eq!(deep.keep(&mut w), Err(NotWritten::Deep));
    }
}
