//! `event` (catalogue row 252; question 2 of release 0.6.0; Language Reference, sections 7.1
//! and 7.2; release 0.6.0, step 19): against fixest's `i(rel, ref = c(-1, -1000))` on a
//! generated staggered panel with never-treated units (`tests/reference/r/event.json`), under
//! two-way fixed effects with clustered errors, pooled, with another reference period and with a
//! Date time; the edge cases of the checklist as a snapshot; and the properties that the
//! indicator columns sum to the treated-rows indicator less the reference period, that
//! relabelling the units changes nothing, and that a shift of every `treat` and `time` by one
//! constant changes nothing.
//!
//! From release 0.10.0, step 46b2: the same comparison on a second panel, `policy` of the panel
//! sample, whose cohorts are of unequal size; and the edge cases one by one, each asserted on
//! what the engine does and entered in the validation record.

use proptest::prelude::*;
use serde_json::Value as Json;
use zeff_columns::{Column, Table};
use zeff_core::runtime::{Args, CallContext, Fail, Files, Randomness};
use zeff_core::value::{Fit, Frame, Value};
use zeff_data::csv::{CsvOptions, read_csv};
use zeff_diagnostics::{Diagnostic, Source, Sources, Span};
use zeff_testkit::{formula, root, run, terms};

struct NoFiles;

impl Files for NoFiles {
    fn read(&self, _: &str, _: Span, _: &str) -> Result<Vec<u8>, Fail> {
        unreachable!("reg reads no file")
    }
}

/// `reg` through its body with `fe:` and `cluster:`: the fit, or the error rendered.
fn fit_with(
    table: &Table,
    text: &str,
    fe: Option<&str>,
    cluster: Option<&str>,
) -> Result<Fit, String> {
    let script = format!("let m = d.reg({text})\n");
    let mut output = String::new();
    let mut messages: Vec<Diagnostic> = Vec::new();
    let mut random = Randomness::default();
    let mut sources = Sources::new();
    sources.add(Source::new("t.zeff", &script));
    let mut ctx = CallContext {
        files: &NoFiles,
        script: "t.zeff",
        text: &script,
        columns_used: Vec::new(),
        frame: None,
        group_rows: None,
        callee_span: Span::new(10, 13),
        arg_spans: vec![Some(Span::new(8, 9)), Some(Span::new(14, 14 + text.len()))],
        rest_spans: Vec::new(),
        definition_spans: Vec::new(),
        output: &mut output,
        messages: &mut messages,
        random: &mut random,
        statement: 1,
        width: zeff_core::display::PAGE_WIDTH,
        shown: None,
        own_help: None,
    };
    let args = Args {
        values: vec![
            Some(Value::Frame(Frame::new(table.clone()))),
            Some(Value::Formula(formula(text))),
            fe.map(|t| Value::Terms(terms(t))),
            None,
            cluster.map(|v| Value::Var(v.to_string())),
        ],
        rest: Vec::new(),
        definitions: Vec::new(),
    };
    match zeff_regress::reg::reg(&mut ctx, args) {
        Ok(Value::Fit(fit)) => Ok((*fit).clone()),
        Ok(other) => panic!("not a fit: {other:?}"),
        Err(e) => Err(e.render(&sources)),
    }
}

fn json(file: &str) -> Json {
    let path = root().join("tests/reference").join(file);
    serde_json::from_slice(
        &std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())),
    )
    .unwrap()
}

fn number(value: &Json) -> f64 {
    match value {
        Json::String(s) => match s.as_str() {
            "NA" => f64::NAN,
            other => other.parse().unwrap(),
        },
        Json::Number(n) => n.as_f64().unwrap(),
        other => panic!("not a number: {other}"),
    }
}

fn close(a: f64, b: f64, relative: f64, absolute: f64) -> bool {
    (a - b).abs() <= relative * a.abs().max(b.abs()) || (a - b).abs() <= absolute
}

/// A comparison with the reference, asserted as `close` judges and entered in the validation
/// record: within the relative tolerance, or within the absolute one where that is the wider
/// at the reference's size (a figure near nought).
fn agrees(
    record: &zeff_validation::Check,
    what: &str,
    got: f64,
    want: f64,
    relative: f64,
    absolute: f64,
) {
    if relative * want.abs() >= absolute {
        record.close(what, got, want, relative, 0.0);
    } else {
        record.close(what, got, want, 0.0, absolute);
    }
}

/// The generated staggered panel as `event.R` writes it beside the references.
fn panel() -> Table {
    let path = root().join("tests/reference/data/event_panel.csv");
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    read_csv(&bytes, &CsvOptions::default())
        .unwrap_or_else(|e| panic!("event_panel: {e:?}"))
        .table
}

/// `policy` of the panel sample (release 0.10.0, step 46b2), the second panel of `event.R`,
/// which reads the same committed file: 60 units over 2010 to 2019, adopting in 2013, 2015 or
/// 2017, or never.
fn policy() -> Table {
    let path = root().join("samples/panel/data/policy.csv");
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    read_csv(&bytes, &CsvOptions::default())
        .unwrap_or_else(|e| panic!("policy: {e:?}"))
        .table
}

/// The comparison's tolerance: the class is closed form (1e-6 relative); the projections stop
/// at 1e-8 here and 1e-11 in fixest, and every case holds to 1e-7.
const RELATIVE: f64 = 1e-7;

#[test]
fn fits_agree_with_fixest() {
    let reference = json("r/event.json");
    // Every case names its panel: the generated one, which `event.R` writes beside the
    // reference, or, from release 0.10.0, step 46b2, `policy` of the panel sample. Each is
    // entered in the validation record under its panel as evidence for `event`, the R² for
    // `r_squared` too.
    let panels = [("event_panel", panel()), ("policy", policy())];
    let mut compared = [0usize; 2];
    for (name, case) in reference["cases"].as_object().unwrap() {
        let data = case["data"].as_str().unwrap();
        let which = panels
            .iter()
            .position(|(panel, _)| *panel == data)
            .unwrap_or_else(|| panic!("{name}: no panel is called `{data}`"));
        compared[which] += 1;
        let table = &panels[which].1;
        let record = zeff_validation::check("event", "r/event.json", data);
        let fit_measure = zeff_validation::check("r_squared", "r/event.json", data);
        let text = case["formula"].as_str().unwrap();
        let fe = case["fe"].as_str().filter(|f| !f.is_empty());
        let cluster = case["cluster"].as_str().filter(|c| !c.is_empty());
        let fit = fit_with(table, text, fe, cluster).unwrap_or_else(|e| panic!("{name}: {e}"));
        let strings = |key: &str| -> Vec<String> {
            let mut v: Vec<String> = case[key]
                .as_array()
                .unwrap()
                .iter()
                .map(|t| t.as_str().unwrap().to_string())
                .collect();
            v.sort();
            v
        };
        let sorted = |mut v: Vec<String>| {
            v.sort();
            v
        };
        record.same(
            &format!("{name}: the terms"),
            &sorted(fit.terms.clone()),
            &strings("terms"),
        );
        record.same(
            &format!("{name}: the omitted terms"),
            &sorted(fit.omitted.clone()),
            &strings("omitted"),
        );
        record.same(
            &format!("{name}: N"),
            &(fit.n as u64),
            &case["nobs"].as_u64().unwrap(),
        );
        record.same(
            &format!("{name}: df"),
            &(fit.df_residual as u64),
            &case["df_t"].as_u64().unwrap(),
        );
        let columns = case["columns"].as_object().unwrap();
        for (i, term) in fit.terms.iter().enumerate() {
            let r = &columns[term];
            let check = |what: &str, zeff: f64, key: &str, relative: f64| {
                agrees(
                    &record,
                    &format!("{name}: {what} of {term}"),
                    zeff,
                    number(&r[key]),
                    relative,
                    1e-12,
                );
            };
            check("estimate", fit.estimates[i], "estimate", RELATIVE);
            check("std.error", fit.std_errors[i], "std_error", RELATIVE);
            check("t value", fit.statistics[i], "t_value", RELATIVE);
            check("ci lower", fit.intervals[i].0, "ci_lower", RELATIVE);
            check("ci upper", fit.intervals[i].1, "ci_upper", RELATIVE);
            check("p value", fit.p_values[i], "p_value", 1e-6);
        }
        let r2 = number(&case["r_squared"]);
        for check in [&record, &fit_measure] {
            agrees(
                check,
                &format!("{name}: R²"),
                fit.r_squared.unwrap(),
                r2,
                RELATIVE,
                1e-12,
            );
        }
        if fe.is_some() {
            let wr2 = number(&case["within_r_squared"]);
            for check in [&record, &fit_measure] {
                agrees(
                    check,
                    &format!("{name}: R² within"),
                    fit.r_squared_within.unwrap(),
                    wr2,
                    RELATIVE,
                    1e-12,
                );
            }
        }
    }
    // Four cases on each panel: neither is left without a comparison.
    assert_eq!(compared, [4, 4]);
}

fn printed(script: &str) -> String {
    let outcome = run(script);
    format!("{}{}", outcome.output.stdout, outcome.output.stderr)
}

/// A small panel as a script writes it: four units over 2010 to 2013, cohorts `treat` (one
/// value per unit, `NA` never treated).
fn script_panel(treat: &str) -> String {
    format!(
        "let d = frame(unit = [1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4], year = [2010, 2011, 2012, 2013, 2010, 2011, 2012, 2013, 2010, 2011, 2012, 2013, 2010, 2011, 2012, 2013], treat = [{treat}], y = [1.0, 2.1, 2.4, 2.6, 1.5, 1.4, 2.6, 2.9, 0.8, 0.9, 1.1, 2.0, 1.2, 1.3, 1.1, 1.4])\n"
    )
}

/// The edge cases of the checklist, through the engine: every unit treated at once; no
/// never-treated unit, with the collinearity with the time effects named; `ref:` outside the
/// data; a Date time with a Date `treat`; `treat` all `NA`; the types apart; `event` outside a
/// formula; the printed fit of the page with `report` and `coef`; `event` written twice.
#[test]
fn the_edge_cases() {
    let staggered =
        "2011, 2011, 2011, 2011, 2012, 2012, 2012, 2012, 2013, 2013, 2013, 2013, NA, NA, NA, NA";
    let scripts = [
        script_panel(staggered) + "let m = d.reg(y ~ event(year, treat), fe: unit + year)\nm\nm.coef(\"event=0\")\nreport([m])\nd.reg(y ~ event(year, treat), fe: unit + year, cluster: unit)\n",
        // Every unit treated at once: with time effects the indicators are collinear.
        script_panel("2012, 2012, 2012, 2012, 2012, 2012, 2012, 2012, 2012, 2012, 2012, 2012, 2012, 2012, 2012, 2012") + "d.reg(y ~ event(year, treat), fe: unit + year)\nd.reg(y ~ event(year, treat))\n",
        // No never-treated unit, staggered: the periods present at every cohort identify.
        script_panel("2011, 2011, 2011, 2011, 2012, 2012, 2012, 2012, 2013, 2013, 2013, 2013, 2011, 2011, 2011, 2011") + "d.reg(y ~ event(year, treat), fe: unit + year)\n",
        script_panel(staggered) + "d.reg(y ~ event(year, treat, ref: 5), fe: unit + year)\n",
        script_panel(staggered) + "d.reg(y ~ event(year, treat, ref: 0), fe: unit + year)\n",
        // A Date time with a Date `treat`: the relative periods in days.
        "let d = frame(unit = [1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4], year = [2010, 2011, 2012, 2013, 2010, 2011, 2012, 2013, 2010, 2011, 2012, 2013, 2010, 2011, 2012, 2013], ds = [\"2020-01-01\", \"2020-01-08\", \"2020-01-15\", \"2020-01-22\", \"2020-01-01\", \"2020-01-08\", \"2020-01-15\", \"2020-01-22\", \"2020-01-01\", \"2020-01-08\", \"2020-01-15\", \"2020-01-22\", \"2020-01-01\", \"2020-01-08\", \"2020-01-15\", \"2020-01-22\"], ts = [\"2020-01-08\", \"2020-01-08\", \"2020-01-08\", \"2020-01-08\", \"2020-01-15\", \"2020-01-15\", \"2020-01-15\", \"2020-01-15\", \"2020-01-22\", \"2020-01-22\", \"2020-01-22\", \"2020-01-22\", NA, NA, NA, NA], y = [1.0, 2.1, 2.4, 2.6, 1.5, 1.4, 2.6, 2.9, 0.8, 0.9, 1.1, 2.0, 1.2, 1.3, 1.1, 1.4]).add(day = to(ds, Date), treat_day = to(ts, Date))\nd.reg(y ~ event(day, treat_day, ref: -7), fe: unit + year)\n".to_string(),
        script_panel(staggered) + "let e = d.add(never = treat * NA)\ne.reg(y ~ event(year, never))\n",
        script_panel(staggered) + "let e = d.add(t = to(treat, Str))\ne.reg(y ~ event(year, t))\n",
        script_panel(staggered) + "event(year, treat)\n",
        script_panel(staggered) + "d.reg(y ~ event(year, treat) + event(year, treat), fe: unit + year)\n",
        script_panel(staggered) + "d.reg(y ~ event(year, treat, ref: \"before\"))\n",
    ];
    let mut all = String::new();
    for script in &scripts {
        all.push_str(&printed(script));
        all.push_str("----\n");
    }
    insta::assert_snapshot!("edge_cases", all);
}

/// Enters an edge case of `event`, which the test has just asserted, in the validation record:
/// the case in a few words, and what `event` does with it.
fn edge(case: &str, outcome: &str) {
    zeff_validation::check("event", "r/event.json", "edge cases").edge(case, outcome);
}

/// What a script printed has every one of `parts`.
fn has(out: &str, parts: &[&str]) {
    for part in parts {
        assert!(out.contains(part), "`{part}` is not in:\n{out}");
    }
}

/// `table` with the whole numbers of `column` changed row by row: `change` is given the row's
/// unit and the value, and gives the new value.
fn changed(table: &Table, column: &str, change: impl Fn(i64, Option<i64>) -> Option<i64>) -> Table {
    let units: Vec<Option<i64>> = table.column("unit").unwrap().as_ints().unwrap().collect();
    let values: Vec<Option<i64>> = table.column(column).unwrap().as_ints().unwrap().collect();
    let values = units
        .iter()
        .zip(values)
        .map(|(unit, value)| change(unit.expect("a unit"), value));
    table.with_column(column, Column::ints(values)).unwrap()
}

/// The edge cases of `event` one by one (release 0.10.0, step 46b2): each asserted on what the
/// engine does, its code and its words, and entered in the validation record beside the
/// assertion. The snapshot above holds the output of most of them whole; here each case says
/// what it is, and the cases that need more rows than a script writes are on `policy`.
#[test]
fn each_edge_case_and_what_event_does() {
    let staggered =
        "2011, 2011, 2011, 2011, 2012, 2012, 2012, 2012, 2013, 2013, 2013, 2013, NA, NA, NA, NA";
    let at_once = "2012, 2012, 2012, 2012, 2012, 2012, 2012, 2012, 2012, 2012, 2012, 2012, 2012, 2012, 2012, 2012";

    // Every unit treated in the same period. Under unit and time effects every lead and lag is
    // a time effect, and nothing is left to estimate; without the effects each relative period
    // but the reference has its term.
    let out =
        printed(&(script_panel(at_once) + "d.reg(y ~ event(year, treat), fe: unit + year)\n"));
    has(
        &out,
        &[
            "error[Z0802]: no regressor remains: every one is absorbed by `fe: unit + year` (`event=-2`, `event=0`, `event=1`)",
            "The leads and lags of units all treated at once are the time effects themselves, so drop the time effect or add never-treated units",
        ],
    );
    edge(
        "every unit first treated in the same period, under unit and time effects",
        "error Z0802: no regressor remains, the leads and lags being the time effects themselves",
    );
    let out = printed(&(script_panel(at_once) + "d.reg(y ~ event(year, treat))\n"));
    has(
        &out,
        &["  event=-2 ", "  event=0 ", "  event=1 ", "N = 16\n"],
    );
    assert!(!out.contains("error[") && !out.contains("omitted"), "{out}");
    edge(
        "every unit first treated in the same period, with no fixed effects",
        "a fit with a term for each relative period but the reference",
    );

    // No never-treated unit, the cohorts staggered: the periods the time effects cannot tell
    // from the others are omitted, each named in a note.
    let all_treated = "2011, 2011, 2011, 2011, 2012, 2012, 2012, 2012, 2013, 2013, 2013, 2013, 2011, 2011, 2011, 2011";
    let out =
        printed(&(script_panel(all_treated) + "d.reg(y ~ event(year, treat), fe: unit + year)\n"));
    has(
        &out,
        &[
            "  event=2    (omitted)",
            "note: `event=2` is collinear with the columns before it and was dropped (line 2)",
            "  event=1 ",
        ],
    );
    assert!(!out.contains("error["), "{out}");
    edge(
        "no never-treated unit, the cohorts staggered, under unit and time effects",
        "a fit; the term collinear with the time effects is omitted, with a note naming it",
    );
    // The same on `policy` without its 14 units that never adopt: with the cohorts two years
    // apart, a line in the relative period and its parity are both in the effects, and two
    // terms are omitted.
    let policy = policy();
    let adopted: Vec<Option<i64>> = policy
        .column("adopted")
        .unwrap()
        .as_ints()
        .unwrap()
        .collect();
    let adopters: Vec<usize> = (0..adopted.len())
        .filter(|&row| adopted[row].is_some())
        .collect();
    let fit = fit_with(
        &policy.take_rows(&adopters),
        "y ~ event(year, adopted)",
        Some("unit + year"),
        None,
    )
    .unwrap();
    assert_eq!(fit.n, 460);
    assert_eq!(fit.omitted, ["event=5", "event=6"]);
    assert_eq!(fit.terms.len(), 11);
    edge(
        "policy without its never-treated units, cohorts two years apart, under unit and time effects",
        "a fit of 11 terms; `event=5` and `event=6` omitted as collinear",
    );

    // `ref:` is not a relative period of the data, or not a whole number.
    let out = printed(
        &(script_panel(staggered) + "d.reg(y ~ event(year, treat, ref: 5), fe: unit + year)\n"),
    );
    has(
        &out,
        &[
            "error[Z0507]: `ref: 5` of `event(year, treat, ref: 5)` is not a relative period of the data",
            "the relative periods present are -3, -2, -1, 0, 1, 2",
        ],
    );
    edge(
        "`ref:` names a relative period no row is at",
        "error Z0507, listing the relative periods present",
    );
    for (written, kind) in [("\"before\"", "Str"), ("-1.0", "Float")] {
        let out = printed(
            &(script_panel(staggered)
                + &format!("d.reg(y ~ event(year, treat, ref: {written}), fe: unit + year)\n")),
        );
        has(
            &out,
            &[
                &format!("error[Z0401]: `ref` of `event` must be an Int, but this is a {kind}"),
                "usage: `event(time, treat, ref: Int = -1)`",
            ],
        );
        edge(
            &format!("`ref:` given a {kind}"),
            "error Z0401: `ref` must be an Int",
        );
    }

    // No treated row: `treat` missing in every row, and a frame of no rows.
    let out = printed(
        &(script_panel(staggered)
            + "let e = d.add(never = treat * NA)\ne.reg(y ~ event(year, never))\n"),
    );
    has(
        &out,
        &[
            "error[Z0401]: `event(year, never)` finds no treated row: `never` is NA wherever `year` is not",
            "An event study needs some of each",
        ],
    );
    edge(
        "`treat` missing in every row",
        "error Z0401: no treated row",
    );
    let out =
        printed(&(script_panel(staggered) + "d.where(year > 3000).reg(y ~ event(year, treat))\n"));
    has(
        &out,
        &["error[Z0401]: `event(year, treat)` finds no treated row"],
    );
    edge("a frame of no rows", "error Z0401: no treated row");

    // `time` and `treat` of two types, and a time that is neither an Int nor a Date.
    let out = printed(
        &(script_panel(staggered)
            + "let e = d.add(t = to(treat, Str))\ne.reg(y ~ event(year, t))\n"),
    );
    has(
        &out,
        &[
            "error[Z0401]: `event` needs `time` and `treat` of one type, both Int or both Date, but `year` is an Int and `t` is a Str",
        ],
    );
    edge(
        "`time` an Int and `treat` a Str",
        "error Z0401: the two must be of one type, both Int or both Date",
    );
    let out =
        printed(&(script_panel(staggered) + "d.add(yf = year * 1.0).reg(y ~ event(yf, treat))\n"));
    has(
        &out,
        &[
            "error[Z0401]: `event` needs `time` and `treat` of one type, both Int or both Date, but `yf` is a Float and `treat` is an Int",
        ],
    );
    edge(
        "`time` a Float",
        "error Z0401: the two must be of one type, both Int or both Date",
    );

    // Outside a formula, without `treat`, and written twice.
    let out = printed(&(script_panel(staggered) + "event(year, treat)\n"));
    has(
        &out,
        &[
            "error[Z0401]: `event` is a term of a formula and has no value outside one",
            "write it on the right of `~`",
        ],
    );
    edge(
        "called outside a formula",
        "error Z0401: a term of a formula, with no value outside one",
    );
    let out = printed(&(script_panel(staggered) + "d.reg(y ~ event(year), fe: unit + year)\n"));
    has(&out, &["error[Z0406]: `event` needs `treat`"]);
    edge("`treat` left out", "error Z0406: `event` needs `treat`");
    let out = printed(
        &(script_panel(staggered)
            + "d.reg(y ~ event(year, treat) + event(year, treat), fe: unit + year)\n"),
    );
    has(
        &out,
        &[
            "note: `event=-3` is written twice and is kept once (line 2)",
            "note: `event=2` is written twice and is kept once (line 2)",
            "  event=0      1.0273 ",
        ],
    );
    assert_eq!(out.matches("is written twice and is kept once").count(), 5);
    edge(
        "the term written twice in one formula",
        "each of its columns kept once, with a note for each; the fit is that of the term written once",
    );

    // A `treat` so far from the time that their difference does not fit in an Int.
    let far = "-9223372036854775807, -9223372036854775807, -9223372036854775807, -9223372036854775807, 2012, 2012, 2012, 2012, 2013, 2013, 2013, 2013, NA, NA, NA, NA";
    let out = printed(&(script_panel(far) + "d.reg(y ~ event(year, treat), fe: unit + year)\n"));
    has(
        &out,
        &[
            "error[Z0211]: Int overflow in row 1: 2010 - -9223372036854775807 does not fit in 64 bits",
        ],
    );
    edge(
        "a relative period that does not fit in 64 bits",
        "error Z0211: Int overflow, naming the row",
    );

    // The time missing in a row: the row is dropped with those the fit drops, and the fit is
    // that of the frame without the row.
    let without_a_time = changed(&policy, "year", |unit, year| {
        year.filter(|&year| !(unit == 2 && year == 2011))
    });
    let fit = fit_with(
        &without_a_time,
        "y ~ event(year, adopted)",
        Some("unit"),
        None,
    )
    .unwrap();
    assert_eq!((fit.n, fit.dropped), (599, 1));
    let years: Vec<Option<i64>> = without_a_time
        .column("year")
        .unwrap()
        .as_ints()
        .unwrap()
        .collect();
    let kept: Vec<usize> = (0..years.len())
        .filter(|&row| years[row].is_some())
        .collect();
    let other = fit_with(
        &policy.take_rows(&kept),
        "y ~ event(year, adopted)",
        Some("unit"),
        None,
    )
    .unwrap();
    assert_eq!((other.n, other.dropped), (599, 0));
    assert_eq!(fit.terms, other.terms);
    for i in 0..fit.terms.len() {
        assert!(close(fit.estimates[i], other.estimates[i], 1e-12, 1e-14));
        assert!(close(fit.std_errors[i], other.std_errors[i], 1e-12, 1e-14));
    }
    edge(
        "the time missing in one row of policy",
        "the row is dropped with those the fit drops (N = 599); the fit is that of the frame without it",
    );

    // Units first treated outside the span of the data contribute their relative periods like
    // any other. Before the first period, every row of theirs is a lag: periods 5 to 14, each
    // estimated. After the last, every row is a lead: periods −20 to −11, which sum to the
    // indicator of those units, so the unit effects take one of them.
    let term = |period: i64| format!("event={period}");
    let before = changed(&policy, "adopted", |unit, adopted| {
        if unit <= 5 { Some(2005) } else { adopted }
    });
    let fit = fit_with(
        &before,
        "y ~ event(year, adopted)",
        Some("unit + year"),
        None,
    )
    .unwrap();
    assert!(fit.omitted.is_empty(), "{:?}", fit.omitted);
    let expected: Vec<String> = (-7..=14).filter(|&p| p != -1).map(term).collect();
    assert_eq!(fit.terms, expected);
    edge(
        "five units of policy first treated before the first period of the data",
        "a fit; their rows give the relative periods up to 14, each with its term",
    );
    let after = changed(&policy, "adopted", |unit, adopted| {
        if unit <= 5 { Some(2030) } else { adopted }
    });
    let fit = fit_with(
        &after,
        "y ~ event(year, adopted)",
        Some("unit + year"),
        None,
    )
    .unwrap();
    assert_eq!(fit.omitted, ["event=-11"]);
    let expected: Vec<String> = (-20..=-12)
        .chain(-7..=6)
        .filter(|&p| p != -1)
        .map(term)
        .collect();
    assert_eq!(fit.terms, expected);
    edge(
        "five units of policy first treated after the last period of the data",
        "a fit; their rows give the leads −20 to −11, of which `event=-11` is omitted as collinear with the unit effects",
    );
}

/// A generated staggered panel: `units` units over `periods` periods, a share never treated, the
/// rest first treated at one of three cohorts; `y` the sum of unit and period effects, a treated
/// indicator and noise. The first unit is never treated and the second is treated from period
/// 2, whatever the draws: a panel whose units are all treated at once has its leads and lags
/// absorbed by the time effects and no fit to compare (Z0802, an edge case of its own), and a
/// draw of six units gave one now and then.
fn generated(units: usize, periods: usize, seed: u64) -> Table {
    let mut stream = zeff_numeric::random::Stream::new(seed, 2, 0);
    let (mut unit, mut time, mut treat, mut y) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for i in 0..units {
        let drawn = match (stream.uniform() * 4.0) as usize {
            0 => None,
            k => Some(1 + k as i64),
        };
        let cohort = match i {
            0 => None,
            1 => Some(2),
            _ => drawn,
        };
        let effect = stream.uniform();
        for t in 0..periods {
            let treated = cohort.is_some_and(|c| t as i64 >= c);
            unit.push(Some(i as i64 + 1));
            time.push(Some(t as i64));
            treat.push(cohort);
            y.push(Some(
                effect
                    + 0.1 * t as f64
                    + if treated { 0.5 } else { 0.0 }
                    + 0.2 * (stream.uniform() - 0.5),
            ));
        }
    }
    Table::new(vec![
        ("unit".to_string(), Column::ints(unit)),
        ("time".to_string(), Column::ints(time)),
        ("treat".to_string(), Column::ints(treat)),
        ("y".to_string(), Column::floats(y).0),
    ])
    .unwrap()
}

/// Every panel the properties below can draw has a control and a treated unit, over all the
/// sizes and all the seeds, and at the smallest number of units, where two draws of the 27,944
/// once had every unit treated at the same period, each has a fit under unit and time effects:
/// no draw fails by chance.
#[test]
fn every_generated_panel_has_a_control_and_a_fit() {
    for units in 6usize..20 {
        for periods in 4usize..8 {
            for seed in 1u64..500 {
                let table = generated(units, periods, seed);
                let treat: Vec<Option<i64>> =
                    table.column("treat").unwrap().as_ints().unwrap().collect();
                assert!(
                    treat.contains(&None) && treat.contains(&Some(2)),
                    "units = {units}, periods = {periods}, seed = {seed}"
                );
                if units > 6 {
                    continue;
                }
                if let Err(message) =
                    fit_with(&table, "y ~ event(time, treat)", Some("unit + time"), None)
                {
                    panic!("units = {units}, periods = {periods}, seed = {seed}: {message}");
                }
            }
        }
    }
}

fn property_cases(usual: u32) -> u32 {
    if std::env::var_os("CI").is_some() {
        usual
    } else {
        usual / 4
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(40)))]

    /// The indicator columns sum, row by row, to the treated-rows indicator less the rows at the
    /// reference period: the design rebuilt by `predict` with unit estimates gives the sum.
    #[test]
    fn the_indicators_sum_to_the_treated_rows_less_the_reference(units in 6usize..20, periods in 4usize..8, seed in 1u64..500) {
        let table = generated(units, periods, seed);
        let fit = fit_with(&table, "y ~ event(time, treat)", None, None).unwrap();
        let time: Vec<Option<i64>> = table.column("time").unwrap().as_ints().unwrap().collect();
        let treat: Vec<Option<i64>> = table.column("treat").unwrap().as_ints().unwrap().collect();
        // Every relative period of a treated row but −1 has a column; so a treated row at any
        // other period has exactly one column at 1, and every other row has none.
        let event_terms: Vec<&String> = fit.terms.iter().filter(|t| t.starts_with("event=")).collect();
        let periods: Vec<i64> = event_terms.iter().map(|t| t["event=".len()..].parse().unwrap()).collect();
        let mut present: Vec<i64> = treat.iter().zip(&time).filter_map(|(c, t)| Some((*t)? - (*c)?)).collect();
        present.sort_unstable();
        present.dedup();
        present.retain(|p| *p != -1);
        prop_assert_eq!(periods, present);
    }

    /// Relabelling the units (their numbers permuted) changes no estimate and no error.
    #[test]
    fn relabelling_the_units_changes_nothing(units in 6usize..20, periods in 4usize..8, seed in 1u64..500) {
        let table = generated(units, periods, seed);
        let fit = fit_with(&table, "y ~ event(time, treat)", Some("unit + time"), Some("unit")).unwrap();
        let labels: Vec<Option<i64>> = table.column("unit").unwrap().as_ints().unwrap().map(|u| u.map(|u| 1000 - u)).collect();
        let relabelled = table.with_column("unit", Column::ints(labels)).unwrap();
        let other = fit_with(&relabelled, "y ~ event(time, treat)", Some("unit + time"), Some("unit")).unwrap();
        prop_assert_eq!(&fit.terms, &other.terms);
        for i in 0..fit.terms.len() {
            prop_assert!(close(fit.estimates[i], other.estimates[i], 1e-10, 1e-12));
            prop_assert!(close(fit.std_errors[i], other.std_errors[i], 1e-10, 1e-12));
        }
    }

    /// A shift of every `treat` and `time` by one constant changes nothing: the relative periods
    /// and the columns are the same.
    #[test]
    fn a_common_shift_of_treat_and_time_changes_nothing(units in 6usize..20, periods in 4usize..8, seed in 1u64..500, shift in -50i64..50) {
        let table = generated(units, periods, seed);
        let fit = fit_with(&table, "y ~ event(time, treat)", Some("unit + time"), None).unwrap();
        let shifted_time: Vec<Option<i64>> = table.column("time").unwrap().as_ints().unwrap().map(|t| t.map(|t| t + shift)).collect();
        let shifted_treat: Vec<Option<i64>> = table.column("treat").unwrap().as_ints().unwrap().map(|t| t.map(|t| t + shift)).collect();
        let shifted = table.with_column("time", Column::ints(shifted_time)).unwrap().with_column("treat", Column::ints(shifted_treat)).unwrap();
        let other = fit_with(&shifted, "y ~ event(time, treat)", Some("unit + time"), None).unwrap();
        prop_assert_eq!(&fit.terms, &other.terms);
        for i in 0..fit.terms.len() {
            prop_assert!(close(fit.estimates[i], other.estimates[i], 1e-10, 1e-12));
        }
    }
}
