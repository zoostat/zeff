//! `suggest_kinds` (release 0.11.0, step 41; open decision #305): against R's reading of six
//! shipped files (`tests/reference/r/suggest_kinds.json`), the rules of the entry applied in base R
//! to `length(unique(na.omit(x)))`, the ends of the values and `duplicated()` for the panel; every
//! statement it gives run on its frame, after which its variable is not suggested again; the edge
//! cases of the entry and the boundaries of each rule; the frame unchanged; every message a
//! wrong call gives; and a property on random frames, the rules worked again by a second
//! algorithm written here.
//!
//! What is compared with a reference and what is asserted at a boundary is entered in the
//! validation record as it is asserted.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use proptest::prelude::*;
use serde_json::Value as Json;
use zeff_testkit::{root, run};

/// The reference file of this file, as the validation record names it.
const REFERENCE: &str = "r/suggest_kinds.json";

/// The kinds a row of the table can give; any other word of R's is the reason for none.
const KINDS: [&str; 6] = [
    "panel unit",
    "panel time",
    "yes / no",
    "category",
    "a code",
    "a date",
];

fn go(script: &str) -> (i32, String, String) {
    let outcome = run(script);
    (
        outcome.exit_code,
        outcome.output.stdout,
        outcome.output.stderr,
    )
}

fn reference() -> Json {
    let path = root().join("tests/reference").join(REFERENCE);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

/// A count as the engine prints it, with a comma between thousands.
fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The printed table read back: its title, its rows as cells, and the lines after the grid.
#[derive(Debug)]
struct Printed {
    title: String,
    rows: Vec<Vec<String>>,
    after: Vec<String>,
}

impl Printed {
    /// The output of one `suggest_kinds()` statement: the title, a blank line, the grid, a blank
    /// line and the closing lines. A grid wider than the page prints in blocks of columns, each
    /// with its header and the rows in the same order, apart by a blank line. Cells are apart by
    /// at least two spaces, and no cell holds two spaces.
    fn read(text: &str) -> Printed {
        let cells = |line: &str| -> Vec<String> {
            line.split("  ")
                .map(str::trim)
                .filter(|c| !c.is_empty())
                .map(str::to_string)
                .collect()
        };
        let mut lines = text.lines().peekable();
        let title = lines.next().unwrap_or_default().to_string();
        assert_eq!(
            lines.next(),
            Some(""),
            "a blank line after the title:\n{text}"
        );
        let mut header: Vec<String> = Vec::new();
        let mut rows: Vec<Vec<String>> = Vec::new();
        // A block starts with a header line, indented as the rows are; the closing lines are
        // not indented.
        while lines.peek().is_some_and(|l| l.starts_with("  ")) {
            header.extend(cells(lines.next().unwrap()));
            for (at, line) in lines.by_ref().enumerate() {
                if line.is_empty() {
                    break;
                }
                if rows.len() <= at {
                    rows.push(Vec::new());
                }
                rows[at].extend(cells(line));
            }
        }
        assert_eq!(
            header,
            ["variable", "type", "seen", "kind", "statement"],
            "{text}"
        );
        for row in &rows {
            assert_eq!(row.len(), 5, "a row of five cells:\n{text}");
        }
        Printed {
            title,
            rows,
            after: lines.map(str::to_string).collect(),
        }
    }

    fn row(&self, name: &str) -> Option<&Vec<String>> {
        self.rows.iter().find(|r| r[0] == name)
    }

    /// The kind of each variable suggested, and the reason of each variable not suggested.
    fn verdicts(&self) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        for row in &self.rows {
            out.insert(row[0].clone(), row[3].clone());
        }
        for line in &self.after {
            let Some(rest) = line.strip_prefix("Not suggested, ") else {
                continue;
            };
            let (reason, names) = rest.split_once(": ").unwrap();
            for name in names.trim_end_matches('.').split(", ") {
                out.insert(name.to_string(), reason.to_string());
            }
        }
        out
    }
}

/// `suggest_kinds()` of the frame a script binds to `d`.
fn suggested(frame: &str) -> Printed {
    let outcome = run(&format!("let d = {frame}\nd.suggest_kinds()\n"));
    assert_eq!(outcome.exit_code, 0, "{frame}\n{}", outcome.output.stderr);
    Printed::read(&outcome.output.statements[1].stdout)
}

// ----- the reference: R's reading of the shipped files -----

#[test]
fn each_variable_of_six_shipped_files_is_read_as_r_reads_it() {
    let json = reference();
    let cases = json["cases"].as_array().unwrap();
    assert!(cases.len() >= 2, "the handbook asks for two datasets");
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let reading = &case["reading"];
        let printed = suggested(case["script"].as_str().unwrap());
        assert_eq!(
            printed.title, "suggested kinds: d, read from the values alone",
            "{name}"
        );
        let verdicts = printed.verdicts();
        let variables = reading["variables"].as_array().unwrap();
        assert_eq!(
            verdicts.len(),
            variables.len(),
            "{name}: every variable is named once"
        );
        let mut suggested_by_r = 0;
        for v in variables {
            let variable = v["name"].as_str().unwrap();
            let kind = v["kind"].as_str().unwrap();
            assert_eq!(
                verdicts.get(variable).map(String::as_str),
                Some(kind),
                "{name}: `{variable}`\n{printed:#?}"
            );
            if !KINDS.contains(&kind) {
                continue;
            }
            suggested_by_r += 1;
            let row = printed.row(variable).unwrap();
            assert_eq!(row[1], v["type"].as_str().unwrap(), "{name}: `{variable}`");
            let distinct = v["distinct"].as_u64().unwrap();
            assert!(
                row[2].starts_with(&format!("{} values", thousands(distinct))),
                "{name}: `{variable}` has {distinct} distinct values in R: {row:?}"
            );
            let ends: Vec<&str> = v["ends"]
                .as_array()
                .unwrap()
                .iter()
                .map(|e| e.as_str().unwrap())
                .collect();
            match kind {
                "panel time" if ends.len() == 2 => assert!(
                    row[2].ends_with(&format!("{} to {}", ends[0], ends[1])),
                    "{name}: `{variable}`: {row:?} against {ends:?}"
                ),
                "a code" => {
                    let last = thousands(ends[1].parse().unwrap());
                    assert_eq!(
                        row[2],
                        format!(
                            "{} values, {} to {last} with no gap",
                            thousands(distinct),
                            ends[0]
                        ),
                        "{name}: `{variable}`"
                    );
                }
                "yes / no" => assert_eq!(row[2], "2 values, 0 and 1", "{name}: `{variable}`"),
                _ => {}
            }
        }
        assert_eq!(
            printed.rows.len(),
            suggested_by_r,
            "{name}: one row per suggestion"
        );
        let panel: Vec<&str> = reading["panel"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p.as_str().unwrap())
            .collect();
        if let [unit, time] = panel[..] {
            assert_eq!(
                printed.row(unit).unwrap()[4],
                format!(".panel(unit: {unit}, time: {time})"),
                "{name}"
            );
            assert_eq!(
                printed.row(time).unwrap()[4],
                format!("(with {unit})"),
                "{name}"
            );
        } else {
            assert!(
                !printed.rows.iter().any(|r| r[3].starts_with("panel")),
                "{name}: R finds no panel"
            );
        }
        zeff_validation::check("suggest_kinds", REFERENCE, name).agreed(
            "the kind, or the reason for none, of every variable, its type, its count of distinct values without NA, the ends of a time and a code, and the unit and time of the panel",
            variables.len(),
        );
    }
}

// ----- every statement it gives runs, and settles its variable -----

#[test]
fn every_statement_it_gives_runs_and_its_variable_is_not_suggested_again() {
    let json = reference();
    let mut ran = 0;
    for case in json["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let frame = case["script"].as_str().unwrap();
        let before = suggested(frame);
        let statements: String = before
            .rows
            .iter()
            .map(|r| r[4].as_str())
            .filter(|s| s.starts_with('.'))
            .collect();
        if statements.is_empty() {
            continue;
        }
        let after = suggested(&format!("{frame}{statements}"));
        // What is left is the codes alone, which have no statement.
        for row in &after.rows {
            assert_eq!(row[3], "a code", "{name}: {row:?} after {statements}");
        }
        let verdicts = after.verdicts();
        for row in &before.rows {
            let now = verdicts.get(&row[0]).unwrap();
            let want = match row[3].as_str() {
                "panel unit" | "panel time" => "already the declared panel",
                "yes / no" => "already labelled",
                "category" | "a date" => "already of a kind",
                _ => "a code",
            };
            assert_eq!(now, want, "{name}: `{}` after {statements}", row[0]);
            ran += 1;
        }
    }
    zeff_validation::check("suggest_kinds", zeff_validation::DEFINITION, "statements run").agreed(
        "each statement given, run on its frame, makes its variable one that is not suggested again",
        ran,
    );
}

// ----- the frame is not changed -----

#[test]
fn the_frame_is_not_changed() {
    let script = "let d = import(\"zeff:wages.csv\")\nd.describe()\nlet s = d.suggest_kinds()\nd.describe()\nd.panel(unit: worker, time: year).suggest_kinds().n_rows()\n";
    let outcome = run(script);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let statements = &outcome.output.statements;
    assert_eq!(statements[1].stdout, statements[3].stdout);
    assert_eq!(
        statements[4].stdout, "4\n",
        "a declared panel is not suggested again"
    );
    zeff_validation::check("suggest_kinds", zeff_validation::STORED, "edge cases").edge(
        "the frame described before and after",
        "the same description: nothing is changed",
    );
}

// ----- the edge cases of the entry, and the boundary of each rule -----

/// One edge case: a name, a frame and what the variables named must be found as.
struct Edge {
    name: &'static str,
    frame: String,
    want: Vec<(&'static str, &'static str)>,
}

fn ints(values: impl Iterator<Item = i64>) -> String {
    let v: Vec<String> = values.map(|i| i.to_string()).collect();
    format!("[{}]", v.join(", "))
}

fn texts(values: impl Iterator<Item = String>) -> String {
    let v: Vec<String> = values.map(|s| format!("{s:?}")).collect();
    format!("[{}]", v.join(", "))
}

fn edges() -> Vec<Edge> {
    vec![
        Edge {
            name: "an empty frame",
            frame: "frame(a = [1, 0], s = [\"x\", \"y\"]).where(a > 5)".to_string(),
            want: vec![("a", "with no values"), ("s", "with no values")],
        },
        Edge {
            name: "a frame of no variables",
            frame: "frame(a = [1]).drop(a)".to_string(),
            want: vec![],
        },
        Edge {
            name: "a variable all missing",
            frame: "frame(x = [1.0, NA, NA], k = [1, 2, 3]).where(is_missing(x))".to_string(),
            want: vec![("x", "with no values"), ("k", "read as measurements")],
        },
        Edge {
            name: "a variable of one value",
            frame: "frame(c = [3, 3, 3], t = [\"a\", \"a\", NA], f = [0.0, 0.0, 0.0])".to_string(),
            want: vec![
                ("c", "with one value"),
                ("t", "with one value"),
                ("f", "with one value"),
            ],
        },
        Edge {
            name: "a 0/1 variable stored as Float",
            frame: "frame(x = [0.0, 1.0, NA, -0.0], y = [0.0, 1.0, 2.0, 1.0], z = [0.0, 1.0, 0.5, 1.0])".to_string(),
            want: vec![
                ("x", "yes / no"),
                ("y", "read as measurements"),
                ("z", "read as measurements"),
            ],
        },
        Edge {
            name: "two values that are not 0 and 1",
            frame: "frame(g = [1, 2, 1, 2], h = [0, 2, 0, 2])".to_string(),
            want: vec![("g", "read as measurements"), ("h", "read as measurements")],
        },
        Edge {
            name: "text of 50 values and of 51",
            frame: format!(
                "frame(a = {}, b = {})",
                texts((0..51).map(|i| format!("t{}", i.min(49)))),
                texts((0..51).map(|i| format!("t{i}")))
            ),
            want: vec![("a", "category"), ("b", "text of more than 50 values")],
        },
        Edge {
            name: "whole numbers of 50 values and of 51, from 0 and from 1, with a gap, from 2",
            frame: format!(
                "frame(n50 = {}, n51 = {}, z51 = {}, gap = {}, from2 = {})",
                ints((1..=51).map(|i: i64| i.min(50))),
                ints(1..=51),
                ints(0..=50),
                ints((1..=51).map(|i| if i == 51 { 53 } else { i })),
                ints(2..=52)
            ),
            want: vec![
                ("n50", "read as measurements"),
                ("n51", "a code"),
                ("z51", "a code"),
                ("gap", "read as measurements"),
                ("from2", "read as measurements"),
            ],
        },
        Edge {
            name: "dates as text, and one that is not a date",
            frame: "frame(d = [\"2020-01-31\", \" 2021-02-28\", NA], e = [\"2020-01-31\", \"2021-02-30\", \"2021-03-01\"], f = [\"2020/01/31\", \"2021/02/28\", \"2021/03/01\"])".to_string(),
            want: vec![("d", "a date"), ("e", "category"), ("f", "category")],
        },
        Edge {
            name: "a panel of text units and Date times",
            frame: "frame(country = [\"fr\", \"fr\", \"de\", \"de\"], day = [\"2020-01-01\", \"2020-01-02\", \"2020-01-01\", \"2020-01-02\"], y = [1.5, 2.5, 3.5, 4.5]).add(day = to(day, Date))".to_string(),
            want: vec![
                ("country", "panel unit"),
                ("day", "panel time"),
                ("y", "read as measurements"),
            ],
        },
        Edge {
            name: "no panel: a pair repeated, a time with NA, years outside 1800 to 2100",
            frame: "frame(u = [1, 1, 2, 2], t = [2020, 2020, 2020, 2021], v = [1, 1, 2, 2], s = [2020, NA, 2020, 2021], w = [1, 1, 2, 2], r = [1799, 1800, 1799, 1800])".to_string(),
            want: vec![
                ("u", "read as measurements"),
                ("t", "read as measurements"),
                ("s", "read as measurements"),
                ("r", "read as measurements"),
            ],
        },
        Edge {
            name: "the first of two panels, in the frame's order",
            frame: "frame(a = [1, 1, 2, 2], b = [\"x\", \"x\", \"y\", \"y\"], t = [2020, 2021, 2020, 2021], s = [2001, 2002, 2003, 2004])".to_string(),
            want: vec![
                ("a", "panel unit"),
                ("t", "panel time"),
                ("b", "category"),
                ("s", "read as measurements"),
            ],
        },
        Edge {
            name: "a declared panel, a labelled variable, a category, a Bool and a Date",
            frame: "frame(u = [1, 1, 2, 2], t = [2020, 2021, 2020, 2021], y = [0, 1, 1, 0], z = [0, 1, 1, 0], k = [\"a\", \"b\", \"a\", \"b\"], flag = [true, false, true, NA], m = [0, 1, 0, 1]).panel(unit: u, time: t).label(y, [0 => \"no\", 1 => \"yes\"]).label(z, \"Treated\").add(k = category(k), day = date(\"2020-01-01\"))".to_string(),
            want: vec![
                ("u", "already the declared panel"),
                ("t", "already the declared panel"),
                ("y", "already labelled"),
                ("z", "already labelled"),
                ("k", "already of a kind"),
                ("flag", "already of a kind"),
                ("day", "already of a kind"),
                ("m", "yes / no"),
            ],
        },
    ]
}

#[test]
fn the_edge_cases_of_the_entry_and_the_boundary_of_each_rule() {
    let mut all = String::new();
    for edge in edges() {
        let outcome = run(&format!("let d = {}\nd.suggest_kinds()\n", edge.frame));
        assert_eq!(
            outcome.exit_code, 0,
            "{}:\n{}",
            edge.name, outcome.output.stderr
        );
        let text = &outcome.output.statements[1].stdout;
        let printed = Printed::read(text);
        let verdicts = printed.verdicts();
        for (variable, want) in &edge.want {
            assert_eq!(
                verdicts.get(*variable).map(String::as_str),
                Some(*want),
                "{}: `{variable}`\n{text}",
                edge.name
            );
        }
        if edge.want.is_empty() {
            assert!(printed.rows.is_empty() && verdicts.is_empty(), "{text}");
            assert_eq!(printed.after, ["d has no variables."], "{text}");
        }
        zeff_validation::check("suggest_kinds", zeff_validation::STORED, "edge cases").edge(
            edge.name,
            &edge
                .want
                .iter()
                .map(|(v, w)| format!("{v}: {w}"))
                .collect::<Vec<_>>()
                .join(", "),
        );
        all.push_str(&format!(
            "## {}\n{text}{}\n",
            edge.name, outcome.output.stderr
        ));
    }
    insta::assert_snapshot!("edge_cases", all);
}

// ----- every message a wrong call gives -----

#[test]
fn every_message_a_wrong_call_gives() {
    let cases = [
        ("not_a_frame", "suggest_kinds(3)\n"),
        ("no_frame", "suggest_kinds()\n"),
        (
            "an_argument_too_many",
            "let d = frame(x = [1, 2])\nd.suggest_kinds(x)\n",
        ),
        (
            "an_option",
            "let d = frame(x = [1, 2])\nd.suggest_kinds(by: x)\n",
        ),
        (
            "the_table_taken_for_the_frame",
            "let d = frame(x = [1, 2])\nd.suggest_kinds().describe()\n",
        ),
    ];
    let mut all = String::new();
    for (name, script) in cases {
        let (code, stdout, stderr) = go(script);
        assert_eq!(code, 1, "{name}:\n{stderr}");
        all.push_str(&format!("## {name}\n{stdout}{stderr}\n"));
    }
    insta::assert_snapshot!("wrong_calls", all);
    zeff_validation::check("suggest_kinds", zeff_validation::STORED, "messages").agreed(
        "every message of a wrong call, held to its stored text",
        cases.len(),
    );
}

// ----- a property: the rules worked again by a second algorithm -----

/// One generated variable: its name, its type and its values, `None` for `NA`.
#[derive(Debug, Clone)]
enum Generated {
    Int(Vec<Option<i64>>),
    Float(Vec<Option<f64>>),
    Text(Vec<Option<String>>),
}

impl Generated {
    fn written(&self) -> String {
        let cells: Vec<String> = match self {
            Generated::Int(v) => v
                .iter()
                .map(|x| x.map_or("NA".to_string(), |i| i.to_string()))
                .collect(),
            Generated::Float(v) => v
                .iter()
                .map(|x| x.map_or("NA".to_string(), |f| format!("{f:?}")))
                .collect(),
            Generated::Text(v) => v
                .iter()
                .map(|x| x.as_ref().map_or("NA".to_string(), |s| format!("{s:?}")))
                .collect(),
        };
        format!("[{}]", cells.join(", "))
    }

    /// The values as text, for the identity of a pair and for counting.
    fn keys(&self) -> Vec<Option<String>> {
        match self {
            Generated::Int(v) => v.iter().map(|x| x.map(|i| i.to_string())).collect(),
            Generated::Float(v) => v
                .iter()
                .map(|x| {
                    x.map(|f| {
                        if f == 0.0 {
                            "0".to_string()
                        } else {
                            format!("{f:?}")
                        }
                    })
                })
                .collect(),
            Generated::Text(v) => v.clone(),
        }
    }

    fn distinct(&self) -> usize {
        self.keys()
            .into_iter()
            .flatten()
            .collect::<BTreeSet<_>>()
            .len()
    }

    fn missing(&self) -> bool {
        self.keys().iter().any(Option::is_none)
    }
}

/// A date written `YYYY-MM-DD` that exists, worked here from the calendar.
fn is_date(s: &str) -> bool {
    let s = s.trim();
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let digits = |r: std::ops::Range<usize>| -> Option<u32> {
        b[r].iter().try_fold(0u32, |n, c| {
            c.is_ascii_digit().then(|| n * 10 + u32::from(c - b'0'))
        })
    };
    let (Some(y), Some(m), Some(d)) = (digits(0..4), digits(5..7), digits(8..10)) else {
        return false;
    };
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&d)
}

/// The verdict of every variable by the rules of the entry, worked without the engine.
fn by_the_rules(columns: &[(String, Generated)], rows: usize) -> BTreeMap<String, String> {
    let unit_ok = |g: &Generated| {
        matches!(g, Generated::Int(_) | Generated::Text(_))
            && !g.missing()
            && g.distinct() >= 2
            && g.distinct() < rows
    };
    let time_ok = |g: &Generated| match g {
        Generated::Int(v) => {
            !g.missing()
                && g.distinct() >= 2
                && v.iter().flatten().all(|y| (1800..=2100).contains(y))
        }
        _ => false,
    };
    let mut panel = None;
    'search: for (u, (_, unit)) in columns.iter().enumerate() {
        if !unit_ok(unit) {
            continue;
        }
        for (t, (_, time)) in columns.iter().enumerate() {
            if t == u || !time_ok(time) {
                continue;
            }
            let pairs: HashSet<(Option<String>, Option<String>)> =
                unit.keys().into_iter().zip(time.keys()).collect();
            if pairs.len() == rows {
                panel = Some((u, t));
                break 'search;
            }
        }
    }
    let mut out = BTreeMap::new();
    for (i, (name, g)) in columns.iter().enumerate() {
        let k = g.distinct();
        let keys: BTreeSet<String> = g.keys().into_iter().flatten().collect();
        let zero_and_one = matches!(g, Generated::Int(_) | Generated::Float(_))
            && (keys == BTreeSet::from(["0".to_string(), "1".to_string()])
                || keys == BTreeSet::from(["0".to_string(), "1.0".to_string()]));
        let verdict = match panel {
            Some((u, _)) if u == i => "panel unit",
            Some((_, t)) if t == i => "panel time",
            _ if k == 0 => "with no values",
            _ if k == 1 => "with one value",
            _ if zero_and_one => "yes / no",
            _ => match g {
                Generated::Int(v) => {
                    let set: BTreeSet<i64> = v.iter().flatten().copied().collect();
                    let (lo, hi) = (*set.first().unwrap(), *set.last().unwrap());
                    if k > 50 && (lo == 0 || lo == 1) && hi - lo + 1 == k as i64 {
                        "a code"
                    } else {
                        "read as measurements"
                    }
                }
                Generated::Float(_) => "read as measurements",
                Generated::Text(v) => {
                    if v.iter().flatten().all(|s| is_date(s)) {
                        "a date"
                    } else if k <= 50 {
                        "category"
                    } else {
                        "text of more than 50 values"
                    }
                }
            },
        };
        out.insert(name.clone(), verdict.to_string());
    }
    out
}

/// A generated variable of `rows` rows from a few numbers: whole numbers from `start` over
/// `spread` values, with a gap or not; 0/1 or other decimals; text of `spread` values or dates.
fn generated(shape: u8, rows: usize, start: i64, spread: usize, gap: bool, na: bool) -> Generated {
    let at = |r: usize| r % spread.max(1);
    let missing = |r: usize| na && r > 0 && (r * 7).is_multiple_of(5);
    match shape % 5 {
        0 => Generated::Int(
            (0..rows)
                .map(|r| {
                    let v = start + at(r) as i64 + i64::from(gap && at(r) * 2 >= spread);
                    (!missing(r)).then_some(v)
                })
                .collect(),
        ),
        1 => Generated::Float(
            (0..rows)
                .map(|r| {
                    (!missing(r)).then_some(if gap {
                        at(r) as f64 * 0.5
                    } else {
                        (at(r) % 2) as f64
                    })
                })
                .collect(),
        ),
        2 => Generated::Text(
            (0..rows)
                .map(|r| (!missing(r)).then(|| format!("s{}", at(r))))
                .collect(),
        ),
        3 => Generated::Text(
            (0..rows)
                .map(|r| {
                    (!missing(r)).then(|| {
                        let day = at(r) % 28 + 1;
                        if gap && r == rows / 2 {
                            "2021-02-30".to_string()
                        } else {
                            format!("2020-03-{day:02}")
                        }
                    })
                })
                .collect(),
        ),
        _ => Generated::Int(
            (0..rows)
                .map(|r| (!missing(r)).then_some(1990 + at(r) as i64))
                .collect(),
        ),
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(48)))]
    #[test]
    fn a_random_frame_is_read_by_the_rules_of_the_entry(
        rows in 1usize..120,
        shapes in proptest::collection::vec((0u8..5, -1i64..3, 1usize..70, any::<bool>(), any::<bool>()), 1..5),
        with_panel in any::<bool>(),
        times in 2usize..6,
    ) {
        let mut columns: Vec<(String, Generated)> = shapes
            .iter()
            .enumerate()
            .map(|(c, (shape, start, spread, gap, na))| {
                (format!("v{c}"), generated(*shape, rows, *start, *spread, *gap, *na))
            })
            .collect();
        if with_panel {
            columns.insert(0, ("unit".to_string(), Generated::Int((0..rows).map(|r| Some((r / times) as i64)).collect())));
            columns.insert(1, ("time".to_string(), Generated::Int((0..rows).map(|r| Some(2000 + (r % times) as i64)).collect())));
        }
        let definitions: Vec<String> = columns
            .iter()
            .map(|(name, g)| format!("{name} = {}", g.written()))
            .collect();
        let script = format!("let d = frame({})\nd.suggest_kinds()\n", definitions.join(", "));
        let outcome = run(&script);
        // A variable all `NA` has no type in a frame typed into the script; such a draw is not
        // a frame.
        prop_assume!(outcome.exit_code == 0 || !outcome.output.stderr.contains("Z0219"));
        prop_assert_eq!(outcome.exit_code, 0, "{}\n{}", script, outcome.output.stderr);
        let printed = Printed::read(&outcome.output.statements[1].stdout);
        prop_assert_eq!(printed.verdicts(), by_the_rules(&columns, rows), "{}", script);
    }
}

/// The number of cases of a property run: the usual number, multiplied by
/// `ZEFF_PROPERTY_MULTIPLIER` when the nightly job sets it (testing handbook, section 2.2).
fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

#[test]
fn the_property_is_entered_in_the_validation_record() {
    zeff_validation::check("suggest_kinds", zeff_validation::DEFINITION, "random frames").agreed(
        "the verdict of every variable of random frames, the rules worked again by a second algorithm written for the test",
        property_cases(48) as usize,
    );
}
