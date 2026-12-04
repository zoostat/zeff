//! `lag`, `lead`, `diff` and `fill_missing` with `method:` (`fill_forward` until release 0.8.0,
//! step 8i; release 0.6.0, step 8; Language Reference, section
//! 6, "Panels"): against R on a generated unbalanced panel with gaps and missing values and on a
//! slice of the shipped `wages` (`tests/reference/r/panel.json`), exactly, the rows shuffled so
//! that the row order plays no part; the edge cases; every message; and the properties that
//! `lead(lag(x))` is `x` where both exist, `diff` is `x - lag(x)` row by row, `fill_forward`
//! leaves no `NA` after a unit's first value, and a reordering of the rows changes nothing.

use proptest::prelude::*;
use serde_json::Value as Json;
use zeff_testkit::{root, run};

fn go(script: &str) -> (i32, String, String) {
    let outcome = run(script);
    (
        outcome.exit_code,
        outcome.output.stdout,
        outcome.output.stderr,
    )
}

fn reference() -> Json {
    let path = root().join("tests/reference/r/panel.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

/// A Zeff list of numbers from R's texts, `NA` kept.
fn list(values: &Json) -> String {
    let items: Vec<String> = values
        .as_array()
        .unwrap()
        .iter()
        .map(|v| match v {
            Json::String(s) if s == "NA" => "NA".to_string(),
            Json::String(s) => {
                let x: f64 = s.parse().unwrap();
                let t = format!("{x:?}");
                if t.contains('.') || t.contains('e') {
                    t
                } else {
                    format!("{t}.0")
                }
            }
            other => other.to_string(),
        })
        .collect();
    format!("[{}]", items.join(", "))
}

/// The rows where the engine's column and R's disagree (both `NA` agreeing), as a count printed
/// for each of the five functions, and for filling backward (release 0.8.0, step 8i).
fn disagreements(frame_literal: &str, unit: &str, time: &str, x: &str) -> Vec<String> {
    let script = format!(
        "let p = {frame_literal}.panel(unit: {unit}, time: {time})\nlet q = p.add(lag1 = lag({x}), lead1 = lead({x}), lag2 = lag({x}, n: 2), diff1 = diff({x}), filled = fill_missing({x}, method: forward), back = fill_missing({x}, method: backward))\nq.where(!(lag1 == r_lag1 || (is_missing(lag1) && is_missing(r_lag1)))).n_rows()\nq.where(!(lead1 == r_lead1 || (is_missing(lead1) && is_missing(r_lead1)))).n_rows()\nq.where(!(lag2 == r_lag2 || (is_missing(lag2) && is_missing(r_lag2)))).n_rows()\nq.where(!(diff1 == r_diff1 || (is_missing(diff1) && is_missing(r_diff1)))).n_rows()\nq.where(!(filled == r_filled || (is_missing(filled) && is_missing(r_filled)))).n_rows()\nq.where(!(back == r_filled_back || (is_missing(back) && is_missing(r_filled_back)))).n_rows()\n"
    );
    let (code, stdout, stderr) = go(&script);
    assert_eq!(code, 0, "{stderr}");
    stdout.lines().map(str::to_string).collect()
}

/// The reference file, as the validation record names it.
const REFERENCE: &str = "r/panel.json";

/// Enters in the validation record what `disagreements` has just been asserted to say of a
/// panel of `rows` rows: every row of every column is R's, exactly. The columns are R's only
/// if the declaration put each row in its place among its unit's times, gaps and all, so the
/// same rows are evidence for `panel` too.
fn record_agreement(dataset: &str, rows: usize) {
    for (function, what, columns) in [
        ("lag", "lag(x) and lag(x, n: 2), every row", 2),
        ("lead", "lead(x), every row", 1),
        ("diff", "diff(x), every row", 1),
        (
            "fill_missing",
            "fill_missing(x, method: forward) and (x, method: backward), every row",
            2,
        ),
    ] {
        zeff_validation::check(function, REFERENCE, dataset).agreed(what, rows * columns);
    }
    zeff_validation::check("panel", REFERENCE, dataset).agreed(
        "the place of every row among its unit's times, as lag, lead, diff and the filling read it",
        rows,
    );
}

#[test]
fn the_generated_panel_agrees_with_r() {
    let json = reference();
    let g = &json["generated"];
    let literal = format!(
        "frame(unit = {}, time = {}, x = {}, r_lag1 = {}, r_lead1 = {}, r_lag2 = {}, r_diff1 = {}, r_filled = {}, r_filled_back = {})",
        list(&g["unit"]),
        list(&g["time"]),
        list(&g["x"]),
        list(&g["lag1"]),
        list(&g["lead1"]),
        list(&g["lag2"]),
        list(&g["diff1"]),
        list(&g["filled"]),
        list(&g["filled_back"])
    );
    assert_eq!(
        disagreements(&literal, "unit", "time", "x"),
        ["0", "0", "0", "0", "0", "0"]
    );
    record_agreement(
        "a generated panel, its rows shuffled",
        g["unit"].as_array().unwrap().len(),
    );
}

#[test]
fn a_slice_of_wages_agrees_with_r() {
    let json = reference();
    let w = &json["wages"];
    let literal = format!(
        "frame(worker = {}, year = {}, wage = {}, r_lag1 = {}, r_lead1 = {}, r_lag2 = {}, r_diff1 = {}, r_filled = {}, r_filled_back = {})",
        list(&w["worker"]),
        list(&w["year"]),
        list(&w["wage"]),
        list(&w["lag1"]),
        list(&w["lead1"]),
        list(&w["lag2"]),
        list(&w["diff1"]),
        list(&w["filled"]),
        list(&w["filled_back"])
    );
    assert_eq!(
        disagreements(&literal, "worker", "year", "wage"),
        ["0", "0", "0", "0", "0", "0"]
    );
    record_agreement(
        "wages, the first 300 workers",
        w["worker"].as_array().unwrap().len(),
    );
    // And on the shipped frame itself, whose declaration it carries.
    let (code, stdout, stderr) = go(
        "let w = dataset(wages).where(worker <= 300)\nlet q = w.add(prev = lag(wage), growth = diff(wage), next = lead(wage))\nq.where(!is_missing(prev)).n_rows()\nq.where(!is_missing(growth)).n_rows()\nq.where(!is_missing(next)).n_rows()\n",
    );
    assert_eq!(code, 0, "{stderr}");
    let n_lag = w["lag1"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| v != &&Json::String("NA".into()))
        .count();
    let n_diff = w["diff1"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| v != &&Json::String("NA".into()))
        .count();
    let n_lead = w["lead1"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| v != &&Json::String("NA".into()))
        .count();
    assert_eq!(stdout, format!("{n_lag}\n{n_diff}\n{n_lead}\n"));
    let lines: Vec<&str> = stdout.lines().collect();
    for (function, line, count) in [
        ("lag", lines[0], n_lag),
        ("diff", lines[1], n_diff),
        ("lead", lines[2], n_lead),
    ] {
        zeff_validation::check(function, REFERENCE, "wages, the first 300 workers").same(
            "the number of rows with a value, on the shipped frame and its own declaration",
            line,
            count.to_string().as_str(),
        );
    }
}

/// The values a script prints, one to a line, with its exit code and its messages.
fn printed(script: &str) -> (i32, Vec<String>, String) {
    let (code, stdout, stderr) = go(script);
    (code, stdout.lines().map(str::to_string).collect(), stderr)
}

/// What the four functions do at the edges, each asserted value by value and entered in the
/// validation record (the snapshot below keeps the layouts; a stored output is no reference):
/// one row, a gap in a unit's times, every value missing, an empty frame, no declaration, a
/// text variable, and for the filling a group's border and a call with nothing to fill by.
#[test]
fn the_edge_cases_of_lag_lead_diff_and_fill_missing() {
    let record = |function: &str| zeff_validation::check(function, REFERENCE, "edge cases");

    // One row: no period before it and none after.
    let (code, lines, stderr) = printed(
        "let p = frame(u = [1], t = [2020], x = [3.5]).panel(unit: u, time: t)\nlet q = p.add(a = lag(x), b = lead(x), c = diff(x), d = fill_missing(x, method: forward))\nprint(q[\"a\"][1])\nprint(q[\"b\"][1])\nprint(q[\"c\"][1])\nprint(q[\"d\"][1])\n",
    );
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(lines, ["NA", "NA", "NA", "3.5"]);
    record("lag").edge("one row", "NA: no period before it, and no warning");
    record("lead").edge("one row", "NA: no period after it, and no warning");
    record("diff").edge("one row", "NA, and no warning");
    record("fill_missing").edge("one row", "the value itself");

    // A gap: 2020, 2021 and 2023. The period before 2023 is 2022, which is not there; the
    // row above is not taken for it.
    let (code, lines, stderr) = printed(
        "let p = frame(u = [1, 1, 1], t = [2020, 2021, 2023], x = [1.5, 2.5, 4.5]).panel(unit: u, time: t)\nlet q = p.add(a = lag(x), b = lead(x), c = diff(x))\nfor i in 1..3 { print(q[\"a\"][i]) }\nfor i in 1..3 { print(q[\"b\"][i]) }\nfor i in 1..3 { print(q[\"c\"][i]) }\n",
    );
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(lines[..3], ["NA", "1.5", "NA"]);
    assert_eq!(lines[3..6], ["2.5", "NA", "NA"]);
    assert_eq!(lines[6..], ["NA", "1", "NA"]);
    for function in ["lag", "lead", "diff"] {
        record(function).edge(
            "a gap in the unit's times",
            "NA where the period asked for is not in the data: the time is read, not the row beside it",
        );
    }

    // Every value of a unit missing: nothing to lag, and nothing to carry.
    let (code, lines, stderr) = printed(
        "let p = frame(u = [1, 1, 2], t = [2020, 2021, 2020], x = [NA, NA, 1.5]).panel(unit: u, time: t)\nlet q = p.where(u == 1).add(a = lag(x), b = lead(x), c = diff(x), d = fill_missing(x, method: forward), e = fill_missing(x, method: backward), z = fill_missing(x, 0))\nprint(q[\"a\"][2])\nprint(q[\"b\"][1])\nprint(q[\"c\"][2])\nprint(q[\"d\"][2])\nprint(q[\"e\"][1])\nprint(q[\"z\"][1])\n",
    );
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(lines, ["NA", "NA", "NA", "NA", "NA", "0"]);
    for function in ["lag", "lead", "diff"] {
        record(function).edge("every value missing", "NA, and no warning");
    }
    record("fill_missing").edge(
        "every value missing",
        "NA still under `method: forward` and `method: backward`, with nothing to carry; a value given fills every row",
    );

    // An empty frame: columns of no rows.
    let (code, lines, stderr) = printed(
        "let p = frame(u = [1, 1], t = [2020, 2021], x = [1.5, 2.5]).panel(unit: u, time: t)\nlet q = p.where(x > 9).add(a = lag(x), b = lead(x), c = diff(x), d = fill_missing(x, method: forward))\nprint(q.n_rows())\nfor v in [\"a\", \"b\", \"c\", \"d\"] { print(type_of(q[v])) }\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        lines,
        [
            "0",
            "Column<Float>",
            "Column<Float>",
            "Column<Float>",
            "Column<Float>"
        ]
    );
    for function in ["lag", "lead", "diff", "fill_missing"] {
        record(function).edge("an empty frame", "a Float column of no rows");
    }

    // No declaration: three of them have no time to read, and the filling follows the rows.
    for function in ["lag", "lead", "diff"] {
        let (code, _, stderr) = printed(&format!("frame(x = [1, 2]).add(y = {function}(x))\n"));
        assert_eq!(code, 1, "{stderr}");
        assert!(
            stderr.contains(&format!(
                "error[Z0602]: `{function}` needs a panel, but the frame has no declaration"
            )),
            "{stderr}"
        );
        record(function).edge(
            "a frame with no panel declared",
            "refused, Z0602: needs a panel",
        );
    }
    let (code, lines, stderr) = printed(
        "let q = frame(v = [NA, 3, NA]).add(f = fill_missing(v, method: forward), b = fill_missing(v, method: backward))\nfor i in 1..3 { print(q[\"f\"][i]) }\nfor i in 1..3 { print(q[\"b\"][i]) }\n",
    );
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(lines, ["NA", "3", "3", "3", "3", "NA"]);
    record("fill_missing").edge(
        "a frame with no panel declared",
        "the rows are filled in the order they stand",
    );
    record("fill_missing").edge(
        "a missing value before the first value, or after the last",
        "NA still: forward has nothing above it to carry, backward nothing below",
    );

    // Under `by:` a value is never carried from one group into the next.
    let (code, lines, stderr) = printed(
        "let q = frame(g = [1, 1, 2, 2], v = [5, NA, NA, 7]).add(f = fill_missing(v, method: forward), b = fill_missing(v, method: backward), by: g)\nfor i in 1..4 { print(q[\"f\"][i]) }\nfor i in 1..4 { print(q[\"b\"][i]) }\n",
    );
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(lines[..4], ["5", "5", "NA", "7"]);
    assert_eq!(lines[4..], ["5", "NA", "7", "7"]);
    record("fill_missing").edge(
        "the border of two groups under `by:`",
        "a value is never carried from one group into the next",
    );

    // Neither a value nor a method.
    let (code, _, stderr) = printed("frame(v = [NA, 3, NA]).add(f = fill_missing(v))\n");
    assert_eq!(code, 1, "{stderr}");
    assert!(
        stderr.contains("error[Z0406]: `fill_missing` needs a value or `method:`"),
        "{stderr}"
    );
    record("fill_missing").edge(
        "neither a value nor `method:`",
        "refused, Z0406: needs a value or `method:`",
    );

    // A text variable has an earlier and a later value, and a filling, but no difference.
    let (code, lines, stderr) = printed(
        "let p = frame(u = [1, 1, 1], t = [1, 2, 3], s = [\"a\", NA, \"c\"]).panel(unit: u, time: t)\nlet q = p.add(y = lag(s), z = lead(s), f = fill_missing(s, method: forward))\nprint(q[\"y\"][2])\nprint(q[\"z\"][2])\nprint(q[\"f\"][2])\n",
    );
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(lines, ["a", "c", "a"]);
    record("lag").edge("a text variable", "its earlier value, as for any type");
    record("lead").edge("a text variable", "its later value, as for any type");
    record("fill_missing").edge("a text variable", "filled as any type");
    let (code, _, stderr) = printed(
        "let p = frame(u = [1, 1], t = [1, 2], s = [\"a\", \"b\"]).panel(unit: u, time: t)\np.add(y = diff(s))\n",
    );
    assert_eq!(code, 1, "{stderr}");
    assert!(
        stderr.contains("error[Z0215]: `-` does not apply to text"),
        "{stderr}"
    );
    record("diff").edge(
        "a text variable",
        "refused, Z0215: `-` does not apply to text",
    );
}

#[test]
fn edge_cases_and_columns() {
    let script = r#"let p = frame(firm = [2, 1, 2, 1, 3, 2], year = [2021, 2020, 2020, 2021, 2020, 2023], revenue = [12.5, 8, 11, NA, 7, 15], tag = ["a", "b", "c", "d", "e", "f"]).panel(unit: firm, time: year)
p.add(prev = lag(revenue), next = lead(revenue), two = lag(revenue, n: 2), three = lag(revenue, n: 3), change = diff(revenue), filled = fill_missing(revenue, method: forward), ptag = lag(tag))
let d = frame(firm = ["a", "a", "a", "b"], day = [date("2026-01-01"), date("2026-01-02"), date("2026-01-04"), date("2026-01-01")], v = [1, 2, 3, 4]).panel(unit: firm, time: day)
d.add(prev = lag(v), next = lead(v), change = diff(v))
frame(g = [1, 1, 2, 2], v = [NA, 3, NA, NA]).add(f = fill_missing(v, method: forward))
frame(g = [1, 1, 2, 2], v = [5, NA, 7, NA]).add(f = fill_missing(v, method: forward), by: g)
frame(g = [1, 2, 1, 2], v = [5, NA, NA, 9]).add(f = fill_missing(v, method: forward), by: g)
p.add(prev = lag(revenue), by: firm)
p.sort(revenue).add(prev = lag(revenue), change = diff(revenue))
p.where(firm == 2).add(prev = lag(revenue))
let ints = frame(u = [1, 1, 1], t = [1, 2, 3], n = [10, 25, 20]).panel(unit: u, time: t)
ints.add(d = diff(n), d2 = diff(n, n: 2))
p.add(next = fill_missing(revenue, method: backward), zero = fill_missing(revenue, 0), both = fill_missing(fill_missing(revenue, method: forward), method: backward), ptag = fill_missing(lag(tag), method: backward))
frame(g = [1, 1, 2, 2], v = [NA, 3, NA, NA]).add(b = fill_missing(v, method: backward))
frame(g = [1, 1, 2, 2, 3], v = [NA, 5, NA, NA, 7]).add(f = fill_missing(v, method: forward), b = fill_missing(v, method: backward), by: g)
frame(g = [1, 2, 1, 2], v = [5, NA, NA, 9]).add(b = fill_missing(v, method: backward), by: g)
frame(day = [NA, date("2026-01-02"), NA], s = ["a", NA, NA], t = [true, NA, false]).add(df = fill_missing(day, method: forward), db = fill_missing(day, method: backward), sf = fill_missing(s, method: forward), tb = fill_missing(t, method: backward), sv = fill_missing(s, "none"))
frame(v = [1.5, NA, 3]).where(v > 9).add(f = fill_missing(v, method: forward))
let u = frame(v = [NA, 2, NA, 4])
u.update(v = fill_missing(v, method: backward))
"#;
    let (code, stdout, stderr) = go(script);
    assert_eq!(code, 0, "{stderr}");
    insta::assert_snapshot!("edge_cases", format!("{stdout}---\n{stderr}"));
}

#[test]
fn every_message() {
    let scripts = [
        "frame(x = [1, 2]).add(y = lag(x))\n",
        "let f = frame(x = [1, 2])\nf.add(y = fill_missing(x, method: forward), z = lead(x))\n",
        "frame(v = [NA, 3, NA]).add(f = fill_missing(v, 0, method: forward))\n",
        "frame(v = [NA, 3, NA]).add(f = fill_missing(v))\n",
        "let d = frame(v = [NA, 3, NA])\nfill_missing(d[\"v\"], method: forward)\n",
        "fill_missing(3, method: backward)\n",
        "frame(v = [NA, 3, NA]).add(f = fill_missing(v, method: sideways))\n",
        "frame(v = [NA, 3, NA]).add(f = fill_missing(v, method: \"forward\"))\n",
        "let q = frame(z = [1, 2, 3])\nframe(v = [NA, 3]).add(f = fill_missing(q[\"z\"], method: forward))\n",
        "frame(v = [NA, 3, NA]).add(f = fill_missing(v, \"none\"))\n",
        "frame(v = [NA, 3, NA]).add(f = fill_forward(v))\n",
        "frame(v = [NA, 3, NA]).plot(x: fill_missing(v, method: forward), y: v).points()\n",
        "let p = frame(u = [1, 1], t = [1, 2], x = [1, 2]).panel(unit: u, time: t)\nlag(p[\"x\"])\n",
        "let p = frame(u = [1, 1], t = [1, 2], x = [1, 2]).panel(unit: u, time: t)\np.add(y = lag(x, n: 0))\n",
        "let p = frame(u = [1, 1], t = [1, 2], x = [1, 2]).panel(unit: u, time: t)\np.add(y = lead(x, n: -1))\n",
        "let p = frame(u = [1, 1], t = [1, 2], x = [1, 2]).panel(unit: u, time: t)\np.add(y = diff(x, n: 1.5))\n",
        "let p = frame(u = [1, 1], t = [1, 2], s = [\"a\", \"b\"]).panel(unit: u, time: t)\np.add(y = diff(s))\n",
        "let p = frame(u = [1, 1], t = [1, 2], x = [1, 2]).panel(unit: u, time: t)\nlet q = frame(z = [1, 2, 3])\np.add(y = lag(q[\"z\"]))\n",
        "let p = frame(u = [1, 1], t = [1, 2], x = [1, 2]).panel(unit: u, time: t)\np.select([u, x]).add(y = lag(x))\n",
    ];
    let mut out = String::new();
    for script in scripts {
        let (_, stdout, stderr) = go(script);
        out.push_str(&format!("{script}---\n{stdout}{stderr}\n"));
    }
    insta::assert_snapshot!("every_message", out);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// `lead(lag(x))` is `x` where both exist; `diff` is `x - lag(x)`; filling forward leaves no
    /// `NA` after a unit's first value; the rows reordered give the same columns; and filling
    /// forward then backward, or backward then forward, leaves `NA` only in a unit that holds
    /// no value, and changes no value that was present.
    #[test]
    fn the_panel_functions_hold_their_invariants(
        units in proptest::collection::vec(0i64..5, 2..30),
        offsets in proptest::collection::vec(0i64..4, 2..30),
        missing in proptest::collection::vec(any::<bool>(), 2..30),
    ) {
        let n = units.len().min(offsets.len()).min(missing.len());
        // Distinct times within a unit: each row's time is the unit's running count plus a gap.
        let mut count = std::collections::HashMap::new();
        let mut times = Vec::new();
        for (u, o) in units[..n].iter().zip(&offsets[..n]) {
            let t = count.entry(*u).or_insert(2000i64);
            *t += 1 + o;
            times.push(*t);
        }
        // The first row always holds a value, so the column has a type.
        let xs: Vec<String> = (0..n).map(|k| if missing[k] && k > 0 { "NA".to_string() } else { format!("{}.5", k as i64 * 3 - 7) }).collect();
        let lit = |v: &[String]| format!("[{}]", v.join(", "));
        let units_t: Vec<String> = units[..n].iter().map(|u| u.to_string()).collect();
        let times_t: Vec<String> = times.iter().map(|t| t.to_string()).collect();
        let script = format!(
            "let p = frame(u = {u}, t = {t}, x = {x}, k = {k}).panel(unit: u, time: t)\nlet q = p.add(l = lag(x), e = lead(x), d = diff(x), f = fill_missing(x, method: forward))\nlet r = q.add(back = lead(l), forward = lag(e), dd = x - l)\nr.where(!is_missing(back) && back != x).n_rows()\nr.where(!is_missing(forward) && forward != x).n_rows()\nr.where(!(dd == d || (is_missing(dd) && is_missing(d)))).n_rows()\nlet starts = p.add(seen = fill_missing(x, method: forward)).where(is_missing(seen))\nstarts.add(has_earlier = !is_missing(lag(fill_missing(x, method: forward)))).where(has_earlier).n_rows()\nlet s = p.sort(k, desc: true).add(l = lag(x), e = lead(x), d = diff(x), f = fill_missing(x, method: forward)).sort(k)\nlet o = q.sort(k)\ns.add(same = (l == o[\"l\"] || (is_missing(l) && is_missing(o[\"l\"]))) && (f == o[\"f\"] || (is_missing(f) && is_missing(o[\"f\"])))).where(!same).n_rows()\nlet both = p.add(f = fill_missing(x, method: forward), b = fill_missing(x, method: backward)).add(fb = fill_missing(f, method: backward), bf = fill_missing(b, method: forward))\nboth.where(is_missing(fb) != is_missing(bf)).n_rows()\nboth.where(is_missing(fb) && !(is_missing(f) && is_missing(b))).n_rows()\nboth.where(!is_missing(x) && (fb != x || bf != x)).n_rows()\n",
            u = lit(&units_t), t = lit(&times_t), x = lit(&xs), k = lit(&(0..n).map(|k| k.to_string()).collect::<Vec<_>>())
        );
        let (code, stdout, stderr) = go(&script);
        prop_assert_eq!(code, 0, "{}", stderr);
        prop_assert_eq!(stdout, "0\n0\n0\n0\n0\n0\n0\n0\n");
    }
}
