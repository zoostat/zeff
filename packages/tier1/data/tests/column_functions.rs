//! `running` (`running_sum` and `running_product` until release 0.8.0, step 8k), `rank` and `bin` (release 0.6.0, step 9; Language Reference,
//! sections 3.7, 4.1 and 4.2): against R's `cumsum`, `cumprod`, `rank` under the four tie rules
//! with `NA` kept, and `cut` with its default labels (`tests/reference/r/running.json`),
//! exactly; the edge cases; every message; and the properties that the running sum of ones is the
//! row number within its group, that `rank` under `ties: first` is a permutation, and that `bin`
//! gives equal values one interval and respects `closed:` at the breaks.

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
    let path = root().join("tests/reference/r/running.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

/// A Zeff list of numbers from R's texts: `NA` kept, a whole number an Int, the rest Floats.
fn numbers(values: &Json) -> String {
    let items: Vec<String> = values
        .as_array()
        .unwrap()
        .iter()
        .map(|v| {
            let s = v.as_str().unwrap();
            match s {
                "NA" => "NA".to_string(),
                "Inf" => "Inf".to_string(),
                "-Inf" => "-Inf".to_string(),
                s if !s.contains(['.', 'e']) => s.to_string(),
                s => {
                    let x: f64 = s.parse().unwrap();
                    let t = format!("{x:?}");
                    if t.contains(['.', 'e']) {
                        t
                    } else {
                        format!("{t}.0")
                    }
                }
            }
        })
        .collect();
    format!("[{}]", items.join(", "))
}

/// A Zeff list of texts from R's, `NA` kept.
fn texts(values: &Json) -> String {
    let items: Vec<String> = values
        .as_array()
        .unwrap()
        .iter()
        .map(|v| match v.as_str().unwrap() {
            "NA" => "NA".to_string(),
            s => format!("{s:?}"),
        })
        .collect();
    format!("[{}]", items.join(", "))
}

/// `a` and `b` equal, or both `NA`.
fn same(a: &str, b: &str) -> String {
    format!("({a} == {b} || (is_missing({a}) && is_missing({b})))")
}

fn zero_rows_differ(script: &str) {
    let (code, stdout, stderr) = go(script);
    assert_eq!(code, 0, "{stderr}");
    assert!(
        stdout.lines().all(|l| l == "0"),
        "rows that differ:\n{stdout}{stderr}\n{script}"
    );
}

// ----- the validation record -----

/// The reference file, as the validation record names it.
const REFERENCE: &str = "r/running.json";

/// The tests below ask the engine to count the rows that differ from R's, which keeps no
/// figure. For the record the column is made again, as `v` of the frame `q` that `script`
/// leaves, each value printed in full with `to(x, Str)` and held to R's exactly, as the
/// counts hold it: a deviation of nought, measured. `NA` must stand where R has `NA`.
fn record_column(function: &str, dataset: &str, what: &str, script: &str, expected: &Json) {
    let expected = expected.as_array().unwrap();
    let (code, stdout, stderr) = go(&format!(
        "{script}for i in 1..{} {{ print(to(q[\"v\"][i], Str)) }}\n",
        expected.len()
    ));
    assert_eq!(code, 0, "{script}{stderr}");
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), expected.len(), "{script}");
    let check = zeff_validation::check(function, REFERENCE, dataset);
    for (row, (line, want)) in lines.iter().zip(expected).enumerate() {
        let what = format!("{what}, row {}", row + 1);
        let number = |text: &str| -> f64 {
            match text {
                "Inf" => f64::INFINITY,
                "-Inf" => f64::NEG_INFINITY,
                other => other
                    .parse()
                    .unwrap_or_else(|_| panic!("not a number: {other}")),
            }
        };
        match want.as_str().unwrap() {
            "NA" => check.same(&what, *line, "NA"),
            want => check.close(&what, number(line), number(want), 0.0, 0.0),
        }
    }
}

#[test]
fn running_sums_and_products_agree_with_r() {
    let json = reference();
    let s = &json["sums"];
    let mut script = String::new();
    for (x, r, f) in [
        ("x", "sum", "sum"),
        ("x_na", "sum_na", "sum"),
        ("p", "product", "product"),
        ("p_na", "product_na", "product"),
    ] {
        script.push_str(&format!(
            "frame(x = {}, r = {}).add(s = running(x, stat: {f})).where(!{}).n_rows()\n",
            numbers(&s[x]),
            numbers(&s[r]),
            same("s", "r")
        ));
    }
    zero_rows_differ(&script);
    for (x, r, f) in [
        ("x", "sum", "sum"),
        ("x_na", "sum_na", "sum"),
        ("p", "product", "product"),
        ("p_na", "product_na", "product"),
    ] {
        record_column(
            "running",
            &format!("the series {x}"),
            &format!("running(x, stat: {f})"),
            &format!(
                "let q = frame(x = {}).add(v = running(x, stat: {f}))\n",
                numbers(&s[x])
            ),
            &s[r],
        );
    }
}

#[test]
fn ranks_agree_with_r_under_the_four_tie_rules() {
    let json = reference();
    let mut script = String::new();
    for block in ["ints", "floats"] {
        let r = &json["ranks"][block];
        for ties in ["average", "min", "max", "first"] {
            script.push_str(&format!(
                "frame(x = {}, r = {}).add(k = rank(x, ties: {ties})).where(!{}).n_rows()\n",
                numbers(&r["x"]),
                numbers(&r[ties]),
                same("k", "r")
            ));
        }
    }
    zero_rows_differ(&script);
    for block in ["ints", "floats"] {
        let r = &json["ranks"][block];
        for ties in ["average", "min", "max", "first"] {
            record_column(
                "rank",
                &format!("the {block}"),
                &format!("rank(x, ties: {ties})"),
                &format!(
                    "let q = frame(x = {}).add(v = rank(x, ties: {ties}))\n",
                    numbers(&r["x"])
                ),
                &r[ties],
            );
        }
    }
}

#[test]
fn bins_agree_with_r_cut_and_its_labels() {
    let json = reference();
    let bins = json["bins"].as_object().unwrap();
    for (name, case) in bins {
        let closed = if name.contains("left") {
            ", closed: left"
        } else {
            ""
        };
        let labels = if name == "labelled" {
            ", labels: [\"low\", \"mid\", \"high\"]".to_string()
        } else {
            String::new()
        };
        let script = format!(
            "let q = frame(x = {}, r = {}).add(b = bin(x, breaks: {}{labels}{closed}))\nq.add(t = to(b, Str)).where(!{}).n_rows()\nlevels(q[\"b\"])\n",
            numbers(&case["x"]),
            texts(&case["bin"]),
            numbers(&case["breaks"]),
            same("t", "r")
        );
        let (code, stdout, stderr) = go(&script);
        assert_eq!(code, 0, "{name}: {stderr}");
        let levels: Vec<&str> = case["levels"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l.as_str().unwrap())
            .collect();
        assert_eq!(stdout, format!("0\n{}\n", levels.join("\n")), "{name}");
        let outside = case["outside"].as_i64().unwrap();
        let expected = match outside {
            0 => None,
            1 => Some("1 row outside every interval".to_string()),
            n => Some(format!("{n} rows outside every interval")),
        };
        match expected {
            Some(phrase) => assert!(stderr.contains(&phrase), "{name}: {stderr}"),
            None => assert!(
                !stderr.contains("outside every interval"),
                "{name}: {stderr}"
            ),
        }
        // The validation record: the label of every row and the levels are R's, exactly.
        // An interval is a label and has no deviation; the quantile groups of `bin(x, n:)`,
        // which are numbers, have theirs measured in `quantile_group.rs`.
        zeff_validation::check("bin", REFERENCE, &format!("breaks: {name}")).agreed(
            "the interval of every row, by its label, and the levels in their order",
            case["x"].as_array().unwrap().len() + levels.len(),
        );
        if outside > 0 {
            zeff_validation::check("bin", REFERENCE, &format!("breaks: {name}")).edge(
                "values outside every interval",
                &format!("NA, as R's cut gives, with a warning that counts the {outside} rows"),
            );
        }
    }
}

/// The values a script prints, one to a line, with its exit code and its messages.
fn printed(script: &str) -> (i32, Vec<String>, String) {
    let (code, stdout, stderr) = go(script);
    (code, stdout.lines().map(str::to_string).collect(), stderr)
}

/// What the three functions do at the edges, each asserted value by value and entered in
/// the validation record (the snapshot below keeps the layouts; a stored output is no
/// reference): one row, no variation, a missing value, every value missing, an empty frame,
/// a text variable, and what is particular to each.
#[test]
fn the_edge_cases_of_running_rank_and_bin() {
    let running = zeff_validation::check("running", REFERENCE, "edge cases");
    let rank = zeff_validation::check("rank", REFERENCE, "edge cases");
    let bin = zeff_validation::check("bin", REFERENCE, "edge cases");

    // One row.
    let (code, lines, stderr) = printed(
        "let q = frame(x = [5]).add(s = running(x, stat: sum), p = running(x, stat: product), r = rank(x), b = to(bin(x, breaks: [0, 10]), Str))\nprint(q[\"s\"][1])\nprint(q[\"p\"][1])\nprint(q[\"r\"][1])\nprint(q[\"b\"][1])\n",
    );
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(lines, ["5", "5", "1", "(0,10]"]);
    running.edge(
        "one row",
        "the value itself, for the sum and for the product",
    );
    rank.edge("one row", "rank 1");
    bin.edge("one row", "its interval");

    // No variation: the four tie rules on four equal values.
    let (code, lines, stderr) = printed(
        "let q = frame(x = [2, 2, 2, 2]).add(a = rank(x), lo = rank(x, ties: min), hi = rank(x, ties: max), f = rank(x, ties: first))\nfor i in 1..4 { print(q[\"a\"][i]) }\nfor i in 1..4 { print(q[\"lo\"][i]) }\nfor i in 1..4 { print(q[\"hi\"][i]) }\nfor i in 1..4 { print(q[\"f\"][i]) }\n",
    );
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(lines[..4], ["2.5", "2.5", "2.5", "2.5"]);
    assert_eq!(lines[4..8], ["1", "1", "1", "1"]);
    assert_eq!(lines[8..12], ["4", "4", "4", "4"]);
    assert_eq!(lines[12..], ["1", "2", "3", "4"]);
    rank.edge(
        "no variation, four equal values",
        "2.5 each under `average`, 1 under `min`, 4 under `max`, 1 to 4 in row order under `first`",
    );

    // A missing value: the running value is missing from that row on; the rank of the row
    // is missing and the others are ranked among the values present.
    let (code, lines, stderr) = printed(
        "let q = frame(x = [1, NA, 2]).add(s = running(x, stat: sum), r = rank(x))\nfor i in 1..3 { print(q[\"s\"][i]) }\nfor i in 1..3 { print(q[\"r\"][i]) }\n",
    );
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(lines, ["1", "NA", "NA", "1", "NA", "2"]);
    running.edge(
        "a missing value",
        "NA in that row and in every row after it, and no warning",
    );
    rank.edge(
        "a missing value",
        "NA in that row; the others ranked among the values present, and no warning",
    );

    // Every value missing.
    let (code, lines, stderr) = printed(
        "let q = frame(x = [NA, NA, 1.5]).where(is_missing(x)).add(s = running(x, stat: sum), r = rank(x), b = to(bin(x, breaks: [0, 1]), Str))\nprint(q[\"s\"][2])\nprint(q[\"r\"][2])\nprint(q[\"b\"][2])\n",
    );
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(lines, ["NA", "NA", "NA"]);
    running.edge("every value missing", "NA in every row, and no warning");
    rank.edge("every value missing", "NA in every row, and no warning");
    bin.edge("every value missing", "NA in every row, and no warning");

    // An empty frame: columns of no rows, each of its type.
    let (code, lines, stderr) = printed(
        "let q = frame(x = [1.5, 2.5]).where(x > 9).add(s = running(x, stat: sum), r = rank(x), b = bin(x, breaks: [0, 10]))\nprint(q.n_rows())\nprint(type_of(q[\"s\"]))\nprint(type_of(q[\"r\"]))\nprint(type_of(q[\"b\"]))\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        lines,
        ["0", "Column<Float>", "Column<Float>", "Column<Category>"]
    );
    running.edge("an empty frame", "a Float column of no rows");
    rank.edge("an empty frame", "a Float column of no rows");
    bin.edge("an empty frame", "a Category column of no rows");

    // Inf and -Inf in a running sum, and a running sum of Ints beyond 64 bits.
    let (code, lines, stderr) = printed(
        "let q = frame(x = [1.0, Inf, -Inf, 2]).add(s = running(x, stat: sum))\nfor i in 1..4 { print(q[\"s\"][i]) }\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(lines, ["1", "Inf", "NA", "NA"]);
    assert!(
        stderr.contains("warning[W0205]: `running`: Inf and -Inf together gave NA in 2 rows"),
        "{stderr}"
    );
    running.edge(
        "Inf and then -Inf in a running sum",
        "NA from the row where they meet, with W0205",
    );
    let (code, _, stderr) =
        printed("frame(x = [9223372036854775800, 10]).add(s = running(x, stat: sum))\n");
    assert_eq!(code, 1, "{stderr}");
    assert!(
        stderr.contains(
            "error[Z0211]: Int overflow: the running sum does not fit in 64 bits at row 2"
        ),
        "{stderr}"
    );
    running.edge(
        "a running sum of Ints beyond 64 bits",
        "refused, Z0211: Int overflow, naming the row",
    );

    // A value on a break falls in the interval closed on its side, and a value outside every
    // interval is NA with a warning.
    let (code, lines, stderr) = printed(
        "let q = frame(x = [0, 10, 20, 30]).add(r = to(bin(x, breaks: [0, 10, 20, 30]), Str), l = to(bin(x, breaks: [0, 10, 20, 30], closed: left), Str))\nfor i in 1..4 { print(q[\"r\"][i]) }\nfor i in 1..4 { print(q[\"l\"][i]) }\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(lines[..4], ["NA", "(0,10]", "(10,20]", "(20,30]"]);
    assert_eq!(lines[4..], ["[0,10)", "[10,20)", "[20,30)", "NA"]);
    assert_eq!(
        stderr
            .matches("warning[W0210]: `bin`: 1 row outside every interval became NA")
            .count(),
        2,
        "{stderr}"
    );
    bin.edge(
        "a value on a break",
        "the interval closed on that side: the one below by default, the one above under `closed: left`",
    );
    bin.edge(
        "a value outside every interval",
        "NA with W0210, which counts the rows",
    );

    // A text variable: summed and cut it is refused; ranked, it has an order.
    for (function, call, check) in [
        ("running", "running(x, stat: sum)", &running),
        ("bin", "bin(x, breaks: [0, 1])", &bin),
    ] {
        let (code, _, stderr) = printed(&format!("frame(x = [\"a\", \"b\"]).add(v = {call})\n"));
        assert_eq!(code, 1, "{stderr}");
        assert!(
            stderr.contains(&format!(
                "error[Z0401]: `{function}` takes a column of numbers, but this is a Column<Str>"
            )),
            "{stderr}"
        );
        check.edge(
            "a text variable",
            "refused, Z0401: takes a column of numbers",
        );
    }
    let (code, lines, stderr) = printed(
        "let q = frame(x = [\"b\", \"a\"]).add(r = rank(x))\nprint(q[\"r\"][1])\nprint(q[\"r\"][2])\n",
    );
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(lines, ["2", "1"]);
    rank.edge("a text variable", "ranked in the order of its text");
}

#[test]
fn edge_cases_and_columns() {
    let script = r#"frame(x = [NA, 1, 2]).add(s = running(x, stat: sum), p = running(x, stat: product), r = rank(x))
frame(x = [5]).add(s = running(x, stat: sum), p = running(x, stat: product), r = rank(x), b = bin(x, breaks: [0, 10]))
frame(x = [2, 2, 2, 2]).add(a = rank(x), lo = rank(x, ties: min), hi = rank(x, ties: max), f = rank(x, ties: first))
frame(x = [-1e300, 0, 1e300]).add(b = bin(x, breaks: [-Inf, Inf]), l = bin(x, breaks: [Inf, -Inf], closed: left))
let ints = frame(x = [1, 2, 3]).add(s = running(x, stat: sum), p = running(x, stat: product), r = rank(x, ties: min), a = rank(x))
ints
ints.variables()
frame(g = [1, 1, 2, 2], x = [1.5, 2, 3, 4]).add(s = running(x, stat: sum), p = running(x, stat: product), r = rank(x, ties: min), by: g)
frame(d = [date("2026-03-01"), date("2025-01-01"), NA]).add(r = rank(d))
frame(s = ["b", "a", "B"]).add(r = rank(s))
frame(b = [true, false, true]).add(r = rank(b), f = rank(b, ties: first))
frame(e = ["college", "school", "postgrad"]).add(e = category(e, levels: ["school", "college", "postgrad"], ordered: true)).add(r = rank(e))
frame(x = [0, 10, 20, 30]).add(right = bin(x, breaks: [0, 10, 20, 30]), left = bin(x, breaks: [0, 10, 20, 30], closed: left))
frame(x = [0.05, 0.1234, 0.12345, 0.5, 0.9, 1]).add(b = bin(x, breaks: [0, 0.1234, 0.1235, 1]))
let binned = frame(x = [1, 2, 3]).add(b = bin(x, breaks: [0, 1.5, 3]))
binned.add(s = to(b, Str), low = b < "(1.5,3]")
levels(binned["b"])
"#;
    let (code, stdout, stderr) = go(script);
    assert_eq!(code, 0, "{stderr}");
    insta::assert_snapshot!("edge_cases", format!("{stdout}---\n{stderr}"));
}

#[test]
fn a_definition_under_by_keeps_its_type_when_every_row_is_na_or_there_is_no_row() {
    // Release 0.7.0, step 18c: under `by:` a column function whose result is `NA` in every row,
    // or a frame of no rows, gave "`r = NA` has no type" where the same definition without `by:`
    // gave a Float column. Both forms now give the same variable.
    let t = "let t = frame(g = [\"a\", \"a\", \"b\"], x = [0.5, NA, NA], k = [1, 2, 3])\n";
    for (rows, kept) in [("k > 1", 2), ("k > 9", 0)] {
        let script = format!(
            "{t}t.where({rows}).add(r = rank(x), d = x + 1, by: g).n_rows()\nt.where({rows}).add(r = rank(x), d = x + 1, by: g).describe()\nt.where({rows}).add(r = rank(x), d = x + 1).describe()\n"
        );
        let (code, stdout, stderr) = go(&script);
        assert_eq!(code, 0, "{stderr}");
        assert!(stdout.starts_with(&format!("{kept}\n")), "{stdout}");
        // The two descriptions, with and without `by:`, are the same text.
        let described: Vec<&str> = stdout.split("frame · ").skip(1).collect();
        assert_eq!(described.len(), 2, "{stdout}");
        assert_eq!(described[0], described[1], "{stdout}");
        for variable in ["r", "d"] {
            let line = described[0]
                .lines()
                .find(|l| l.trim_start().starts_with(&format!("{variable} ")))
                .unwrap();
            assert!(line.contains("Float"), "{line}");
        }
    }
}

#[test]
fn every_message() {
    let scripts = [
        "frame(x = [9223372036854775800, 10]).add(s = running(x, stat: sum))\n",
        "frame(x = [1.0, Inf, -Inf, 2]).add(s = running(x, stat: sum))\n",
        "frame(x = [0.0, Inf, 2]).add(p = running(x, stat: product))\n",
        "frame(x = [1.0, 2]).add(s = running(x))\n",
        "frame(x = [1.0, 2]).add(s = running(x, stat: max))\n",
        "frame(x = [1.0, 2]).add(s = running(x, stat: \"sum\"))\n",
        "frame(x = [\"a\", \"b\"]).add(s = running(x, stat: sum))\n",
        "frame(x = [1.0, 2]).add(s = running_sum(x))\n",
        "frame(x = [1.0, 2]).add(p = running_product(x))\n",
        "frame(x = [1.0, 2]).add(b = bin(x))\n",
        "frame(x = [1.0, 2]).add(b = bin(x, breaks: [1]))\n",
        "frame(x = [1.0, 2]).add(b = bin(x, breaks: [0, 1, 1, 2]))\n",
        "frame(x = [1.0, 2]).add(b = bin(x, breaks: [0, NA, 2]))\n",
        "frame(x = [1.0, 2]).add(b = bin(x, breaks: [0, 1, 2], labels: [\"a\"]))\n",
        "frame(x = [1.0, 2]).add(b = bin(x, breaks: [0, 1, 2], labels: [\"a\", \"a\"]))\n",
        "frame(x = [1.0, 2]).add(b = bin(x, breaks: [0, 1, 2], labels: [1, 2]))\n",
        "frame(x = [\"p\", \"q\"]).add(b = bin(x, breaks: [0, 1]))\n",
        "frame(x = [\"p\", \"q\"]).add(r = rank(category(x)))\n",
        "running(3, stat: sum)\n",
        "frame(x = [8.5, 18.08, 26.39]).add(band = bin(x, breaks: [10, 20]))\n",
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

    /// The running sum of ones is the row number within its group, and `rank` under `ties: first`
    /// is a permutation of 1 to the count of values present.
    #[test]
    fn running_sums_count_rows_and_first_ranks_permute(
        groups in proptest::collection::vec(0u8..3, 1..40),
        values in proptest::collection::vec(prop_oneof![Just(None), (0i64..5).prop_map(Some)], 1..40),
    ) {
        let n = groups.len().min(values.len());
        // The first row always holds a value, so the column has a type.
        let mut values = values;
        values[0] = values[0].or(Some(2));
        let mut count = [0i64; 3];
        let expect: Vec<String> = groups[..n].iter().map(|g| { count[*g as usize] += 1; count[*g as usize].to_string() }).collect();
        let lit = |v: Vec<String>| format!("[{}]", v.join(", "));
        let xs: Vec<String> = values[..n].iter().map(|v| v.map_or("NA".to_string(), |v| format!("{v}.5"))).collect();
        let present = values[..n].iter().filter(|v| v.is_some()).count();
        let script = format!(
            "frame(g = {g}, one = {one}, expect = {expect}).add(s = running(one, stat: sum), by: g).where(s != expect).n_rows()\nlet q = frame(x = {x}, one = {one}).add(r = rank(x, ties: first))\nq.where(is_missing(r) != is_missing(x)).n_rows()\nq.where(!is_missing(r)).sort(r).add(k = running(one, stat: sum)).where(r != k).n_rows()\nq.where(!is_missing(r)).n_rows() - {present}\n",
            g = lit(groups[..n].iter().map(|g| g.to_string()).collect()),
            one = lit(vec!["1".to_string(); n]),
            expect = lit(expect),
            x = lit(xs),
        );
        let (code, stdout, stderr) = go(&script);
        prop_assert_eq!(code, 0, "{}", stderr);
        prop_assert_eq!(stdout, "0\n0\n0\n0\n");
    }

    /// `bin` gives equal values one interval and respects `closed:` at the breaks: each value's
    /// label is the one the definition gives, under both closures.
    #[test]
    fn bins_follow_the_definition_at_the_breaks(
        values in proptest::collection::vec(prop_oneof![Just(None), (0i64..9).prop_map(Some)], 1..40),
        left in any::<bool>(),
    ) {
        let breaks = [0.0, 2.0, 4.0, 6.0, 8.0];
        let labels = ["b0", "b1", "b2", "b3"];
        // The first row always holds a value inside an interval, so both columns have a type.
        let mut values = values;
        values[0] = Some(3);
        let expect: Vec<String> = values.iter().map(|v| match v {
            None => "NA".to_string(),
            Some(v) => {
                let v = *v as f64;
                let code = breaks.windows(2).position(|w| if left { w[0] <= v && v < w[1] } else { w[0] < v && v <= w[1] });
                code.map_or("NA".to_string(), |c| format!("{:?}", labels[c]))
            }
        }).collect();
        let outside = values.iter().zip(&expect).filter(|(v, e)| v.is_some() && e.as_str() == "NA").count();
        let script = format!(
            "let q = frame(x = [{x}], expect = [{expect}]).add(b = bin(x, breaks: [0, 2, 4, 6, 8], labels: [\"b0\", \"b1\", \"b2\", \"b3\"]{closed}))\nq.add(t = to(b, Str)).where(!{same}).n_rows()\n",
            x = values.iter().map(|v| v.map_or("NA".to_string(), |v| v.to_string())).collect::<Vec<_>>().join(", "),
            expect = expect.join(", "),
            closed = if left { ", closed: left" } else { "" },
            same = same("t", "expect"),
        );
        let (code, stdout, stderr) = go(&script);
        prop_assert_eq!(code, 0, "{}", stderr);
        prop_assert_eq!(stdout, "0\n");
        prop_assert_eq!(stderr.contains("outside every interval"), outside > 0, "{}", stderr);
    }
}
