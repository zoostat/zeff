//! What two fits must share to be read against each other, and the labels of their terms:
//! the rules of `report` (open decisions #171 and #188), kept here, a tier below, since
//! `coef_plot` of several fits draws by the same rules (open decision #189; release 0.10.0,
//! step 36), so that the table and the figure of the same fits never disagree.

use std::rc::Rc;
use zeff_core::runtime::{Args, CallContext, Fail, fail};
use zeff_core::value::{Fit, Value};
use zeff_diagnostics::{Diagnostic, count};

/// What a column's coefficients are measured in, in the words a reader knows: the scale two
/// columns must share for a coefficient to be read across them. Least squares and two-stage
/// least squares share one, the units of the outcome; a model fitted by likelihood has that
/// of its link.
pub fn scale(fit: &Fit) -> String {
    match &fit.likelihood {
        None => "least squares".to_string(),
        Some(likelihood) => match (likelihood.family.as_str(), likelihood.link.as_str()) {
            ("binomial", "logit") => "logistic".to_string(),
            ("binomial", "probit") => "probit".to_string(),
            (family, link) => format!("{family} with the {link} link"),
        },
    }
}

/// Whether two fits were computed on the same observations: one table, or two tables of as
/// many rows whose common variables hold the same values, as `wages.where(year == 2019)`
/// written twice gives, or a frame and the same frame with a variable added. `None` where a
/// fit does not keep its frame.
pub fn one_frame(a: &Fit, b: &Fit) -> Option<bool> {
    let (a, b) = (
        &a.source.as_ref()?.frame.table,
        &b.source.as_ref()?.frame.table,
    );
    if Rc::ptr_eq(a, b) {
        return Some(true);
    }
    let common: Vec<&String> = a.names().iter().filter(|n| b.column(n).is_some()).collect();
    Some(
        a.rows() == b.rows()
            && !common.is_empty()
            && common.iter().all(|name| a.column(name) == b.column(name)),
    )
}

/// The variables whose `NA` can take a row out of a fit: those of its formula, of its fixed
/// effects, of its instruments, its weights and its cluster.
pub fn variables_of(fit: &Fit) -> Vec<String> {
    let Some(source) = &fit.source else {
        return Vec::new();
    };
    let table = &source.frame.table;
    let mut names = crate::design::formula_variables(&fit.model, table);
    let mut add = |name: &String| {
        if !names.contains(name) {
            names.push(name.clone());
        }
    };
    for effect in &fit.effects {
        effect.variables.iter().for_each(&mut add);
    }
    if let Some(instrumented) = &fit.instrumented {
        let beside = zeff_core::value::Formula {
            outcome: None,
            terms: instrumented
                .excluded
                .iter()
                .chain(&instrumented.endogenous)
                .cloned()
                .collect(),
            intercept: false,
        };
        crate::design::formula_variables(&beside, table)
            .iter()
            .for_each(&mut add);
    }
    source
        .weights
        .iter()
        .chain(&source.cluster)
        .for_each(&mut add);
    names
}

/// `n` rows, said as a count with its noun and its verb: `464 rows have`, `1 row has`.
fn rows_have(n: usize) -> String {
    if n == 1 {
        "1 row has".to_string()
    } else {
        format!("{} rows have", count(n as u64))
    }
}

/// What sets two fits apart, where they cannot be read against each other.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Apart {
    /// They explain different outcomes, or their coefficients are on different scales.
    pub scales: Option<String>,
    /// They were fitted on different rows.
    pub rows: Option<String>,
}

/// Why the coefficients of two fits cannot be read against each other, where they cannot:
/// they explain different outcomes, or are on different scales. `None` where they can.
pub fn differences(p: &str, k: &str, before: &Fit, fit: &Fit) -> Option<String> {
    let mut parts = Vec::new();
    if let (Some(a), Some(b)) = (&before.model.outcome, &fit.model.outcome)
        && a.text != b.text
    {
        parts.push(format!("{p} explains {}, {k} explains {}", a.text, b.text));
    }
    let (was, is) = (scale(before), scale(fit));
    if was != is {
        parts.push(format!(
            "{p} is {was}, {k} is {is}, so their coefficients are on different scales"
        ));
    }
    (!parts.is_empty()).then(|| parts.join("; "))
}

/// What says that a fit cannot be read against the fit before it (open decision #188,
/// option A): one sentence where the two explain different outcomes or their coefficients
/// are on different scales, one where they were fitted on different rows. Each states facts
/// of the two calls and no cause beyond them; fits that agree get none. `p` and `k` are what
/// the two fits are called where the sentences are read: `(1)` and `(2)` under a table of
/// `report`, their names in the caption of `coef_plot`.
pub fn apart(p: &str, k: &str, before: &Fit, fit: &Fit) -> Apart {
    // What is explained, and on what scale.
    let mut lines = Apart {
        scales: differences(p, k, before, fit)
            .map(|parts| format!("not directly comparable with {p}: {parts}")),
        rows: None,
    };
    // The rows.
    match one_frame(before, fit) {
        // A fit that does not keep its frame: the counts are all there is to say.
        None => {
            if before.n != fit.n {
                lines.rows = Some(format!(
                    "{} rows, against {} in {p}",
                    count(fit.n as u64),
                    count(before.n as u64)
                ));
            }
        }
        Some(false) => {
            lines.rows = Some(format!(
                "fitted on another frame than {p}: {} rows, against {} in {p}",
                count(fit.rows.len() as u64),
                count(before.rows.len() as u64)
            ));
        }
        Some(true) => {
            // The rows of the frame each fit used: a fit with fixed effects keeps them in
            // another order, and a fit with frequency weights counts more observations than
            // rows, so the rows themselves are compared and counted.
            let used = |of: &Fit| -> Vec<bool> {
                let mut used =
                    vec![false; of.frame_rows.max(of.rows.iter().max().map_or(0, |m| m + 1))];
                for &row in &of.rows {
                    used[row] = true;
                }
                used
            };
            let (theirs, ours) = (used(before), used(fit));
            let (their_names, our_names) = (variables_of(before), variables_of(fit));
            // The rows one fit used and the other did not, and how many of them have `NA`
            // in a variable only the fit without them holds.
            let mut reasons = Vec::new();
            for (has, lacks, lacking, has_at, lacks_at, own, other) in [
                (&theirs, &ours, fit, p, k, &our_names, &their_names),
                (&ours, &theirs, before, k, p, &their_names, &our_names),
            ] {
                let gone: Vec<usize> = (0..has.len())
                    .filter(|&row| has[row] && !lacks.get(row).copied().unwrap_or(false))
                    .collect();
                if gone.is_empty() {
                    continue;
                }
                let table = &lacking.source.as_ref().expect("a frame kept").frame.table;
                let own: Vec<&String> = own.iter().filter(|v| !other.contains(v)).collect();
                let mut named = vec![false; own.len()];
                let mut explained = 0;
                for &row in &gone {
                    let mut missing = false;
                    for (at, name) in own.iter().enumerate() {
                        if table.column(name).is_some_and(|c| c.is_na(row)) {
                            missing = true;
                            named[at] = true;
                        }
                    }
                    explained += usize::from(missing);
                }
                if explained > 0 {
                    let names: Vec<&str> = own
                        .iter()
                        .zip(&named)
                        .filter(|(_, named)| **named)
                        .map(|(name, _)| name.as_str())
                        .collect();
                    reasons.push(format!(
                        "{} NA in {}, which only {lacks_at} holds",
                        rows_have(explained),
                        names.join(" or ")
                    ));
                }
                let rest = gone.len() - explained;
                if rest > 0 {
                    reasons.push(format!(
                        "{} {} of {has_at} {} not in {lacks_at}",
                        count(rest as u64),
                        match (explained > 0, rest) {
                            (true, _) => "more",
                            (false, 1) => "row",
                            (false, _) => "rows",
                        },
                        if rest == 1 { "is" } else { "are" },
                    ));
                }
            }
            if !reasons.is_empty() {
                let (now, then) = (fit.rows.len(), before.rows.len());
                let head = if now == then {
                    format!(
                        "{} rows as in {p}, but not the same rows",
                        count(now as u64)
                    )
                } else {
                    format!(
                        "{} rows, against {} in {p}",
                        count(now as u64),
                        count(then as u64)
                    )
                };
                lines.rows = Some(format!("{head}: {}", reasons.join("; ")));
            }
        }
    }
    lines
}

/// A term's name with `labels:` applied (open decision #171): the label of the whole term
/// where one is given; otherwise each part of an interaction, split at its colons, takes the
/// label of that part, and a part that is a level of a category, `city=Mumbai`, the label of
/// its variable before the level, so that `labels: {lsize: "Log size"}` renames `lsize` and
/// `lsize:city=Mumbai` alike.
pub fn labelled(term: &str, labels: &[(String, String)]) -> String {
    let of = |name: &str| {
        labels
            .iter()
            .find(|(t, _)| t == name)
            .map(|(_, l)| l.as_str())
    };
    if let Some(whole) = of(term) {
        return whole.to_string();
    }
    term.split(':')
        .map(|part| match (of(part), part.split_once('=')) {
            (Some(label), _) => label.to_string(),
            (None, Some((variable, level))) => match of(variable) {
                Some(label) => format!("{label}={level}"),
                None => part.to_string(),
            },
            (None, None) => part.to_string(),
        })
        .collect::<Vec<String>>()
        .join(":")
}

/// The names `labels:` may give a label to: each term, each part of an interaction, and the
/// variable of a part that is a level of a category.
pub fn label_names(terms: &[String]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let mut add = |name: &str| {
        if !names.iter().any(|n| n == name) {
            names.push(name.to_string());
        }
    };
    for term in terms {
        add(term);
    }
    for term in terms {
        for part in term.split(':') {
            add(part);
            if let Some((variable, _)) = part.split_once('=') {
                add(variable);
            }
        }
    }
    names
}

/// `labels:`, a record of term names and the text to print for each; a name that is a term of
/// none of the models, nor a part of one, is refused, as is a label that is not text.
pub fn labels(
    ctx: &CallContext<'_>,
    args: &Args,
    slot: usize,
    terms: &[String],
) -> Result<Vec<(String, String)>, Fail> {
    let Some(Value::Record(fields)) = args.get(slot) else {
        return Ok(Vec::new());
    };
    let mut labels = Vec::new();
    for (name, value) in fields {
        let Value::Str(label) = value else {
            return Err(fail(
                Diagnostic::error(
                    "Z0401",
                    format!(
                        "`labels:` takes text for each term, but `{name}` is {}",
                        value.type_word()
                    ),
                )
                .in_file(ctx.script)
                .primary(ctx.span_of(slot), "not text")
                .help("write `labels: {educ: \"Years of schooling\"}`"),
            ));
        };
        if !label_names(terms).contains(name) {
            let listed = terms
                .iter()
                .map(|t| format!("`{t}`"))
                .collect::<Vec<_>>()
                .join(", ");
            return Err(fail(
                Diagnostic::error(
                    "Z0414",
                    format!("`{name}` is not a term of any of these fits"),
                )
                .in_file(ctx.script)
                .primary(ctx.span_of(slot), "unknown term")
                .help(format!("the terms are {listed}; a part of an interaction, or the variable of a level, may be named too")),
            ));
        }
        labels.push((name.clone(), label.clone()));
    }
    Ok(labels)
}
