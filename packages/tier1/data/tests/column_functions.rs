//! `running` (`running_sum` and `running_product` until release 0.8.0, step 8k), `rank` and `bin` (release 0.6.0, step 9; Language Reference,
//! sections 3.7, 4.1 and 4.2): against R's `cumsum`, `cumprod`, `rank` under the four tie rules
//! with `NA` kept, and `cut` with its default labels (`tests/reference/r/running.json`),
//! exactly; the edge cases; every message; and the properties that the running sum of ones is the
//! row number within its group, that `rank` under `ties: first` is a permutation, and that `bin`
//! gives equal values one interval and respects `closed:` at the breaks. From release 0.11.0,
//! step 54b (open decision #330), `running` in a declared panel: R's `cumsum` and `cumprod`
//! within each unit in its time order, on a generated panel with gaps and on a slice of the
//! shipped `wages`, exactly; its edge cases; and the property that each row holds the sum, or
//! the product, of its unit's values up to its own time, whatever order the rows stand in.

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

// ----- `running` in a declared panel (open decision #330; release 0.11.0, step 54b) -----

/// A Zeff list of whole numbers from R's integers.
fn whole_numbers(values: &Json) -> String {
    let items: Vec<String> = values
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_i64().expect("a whole number").to_string())
        .collect();
    format!("[{}]", items.join(", "))
}

/// `a` and `b` differ: one is `NA` and the other is not, or both are values and not equal. It
/// is never `NA` itself, so that `where` keeps every row that differs.
fn differs(a: &str, b: &str) -> String {
    format!("(is_missing({a}) != is_missing({b}) || coalesce({a} != {b}, false))")
}

/// In a declared panel the running value starts again in each unit and follows the unit's time
/// order, a gap in time not ending it and an `NA` ending it for that unit alone: R's `cumsum`
/// and `cumprod` within each unit, the rows put in time order, on a generated panel of eight
/// units with gaps and missing values and on the first 300 workers of the shipped `wages`,
/// the rows of both mixed. Every value is held to R's exactly.
#[test]
fn running_in_a_panel_agrees_with_r() {
    let json = reference();
    type Pairs<'a> = &'a [(&'a str, &'a str, &'a str)];
    let blocks: [(&str, &str, &str, &str, Pairs); 2] = [
        (
            "generated",
            "unit",
            "time",
            "a generated panel with gaps, its rows mixed",
            &[
                ("whole", "sum_whole", "sum"),
                ("parts", "sum_parts", "sum"),
                ("with_na", "sum_na", "sum"),
                ("factors", "product", "product"),
                ("factors_na", "product_na", "product"),
            ],
        ),
        (
            "wages",
            "worker",
            "year",
            "wages, the first 300 workers, the rows mixed",
            &[
                ("union", "sum_union", "sum"),
                ("exper", "sum_exper", "sum"),
                ("half_hours", "sum_half_hours", "sum"),
            ],
        ),
    ];
    for (block, unit, time, dataset, pairs) in blocks {
        let b = &json["panel"][block];
        let keys = format!(
            "{unit} = {}, {time} = {}",
            whole_numbers(&b[unit]),
            whole_numbers(&b[time])
        );
        // Every pair in one frame, and the count of the rows that differ from R's.
        let mut literal = format!("frame({keys}");
        let mut added = Vec::new();
        let mut counted = String::new();
        for (k, (x, r, stat)) in pairs.iter().enumerate() {
            literal.push_str(&format!(
                ", x{k} = {}, r{k} = {}",
                numbers(&b[*x]),
                numbers(&b[*r])
            ));
            added.push(format!("s{k} = running(x{k}, stat: {stat})"));
            counted.push_str(&format!(
                "q.where({}).n_rows()\n",
                differs(&format!("s{k}"), &format!("r{k}"))
            ));
        }
        zero_rows_differ(&format!(
            "let q = {literal}).panel(unit: {unit}, time: {time}).add({})\n{counted}",
            added.join(", ")
        ));
        // The same panel without its declaration follows the rows as they stand, which is
        // another column: the declaration is what the agreement above rests on.
        let (x, r, stat) = pairs[0];
        let (code, stdout, stderr) = go(&format!(
            "let q = frame({keys}, x = {}, r = {}).add(s = running(x, stat: {stat}))\nprint(q.where({}).n_rows() > 0)\n",
            numbers(&b[x]),
            numbers(&b[r]),
            differs("s", "r")
        ));
        assert_eq!((code, stdout.as_str()), (0, "true\n"), "{stderr}");
        for (x, r, stat) in pairs {
            record_column(
                "running",
                dataset,
                &format!("running({x}, stat: {stat}) in the panel"),
                &format!(
                    "let q = frame({keys}, x = {}).panel(unit: {unit}, time: {time}).add(v = running(x, stat: {stat}))\n",
                    numbers(&b[*x])
                ),
                &b[*r],
            );
        }
    }

    // The types: an Int variable summed stays Int in a panel, and a product is a Float.
    let g = &json["panel"]["generated"];
    let (code, lines, stderr) = printed(&format!(
        "let q = frame(unit = {}, time = {}, whole = {}, parts = {}).panel(unit: unit, time: time).add(a = running(whole, stat: sum), b = running(parts, stat: sum), c = running(whole, stat: product))\nprint(type_of(q[\"a\"]))\nprint(type_of(q[\"b\"]))\nprint(type_of(q[\"c\"]))\n",
        whole_numbers(&g["unit"]),
        whole_numbers(&g["time"]),
        numbers(&g["whole"]),
        numbers(&g["parts"])
    ));
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(lines, ["Column<Int>", "Column<Float>", "Column<Float>"]);

    // And on the shipped frame itself, whose declaration it brings: R's values joined to it by
    // worker and year.
    let w = &json["panel"]["wages"];
    let rows = w["worker"].as_array().unwrap().len();
    let (code, lines, stderr) = printed(&format!(
        "let w = dataset(wages).where(worker <= 300)\nlet r = frame(worker = {}, year = {}, r_union = {}, r_exper = {})\nlet q = w.add(s_union = running(union, stat: sum), s_exper = running(exper, stat: sum)).merge(r, on: [worker, year], join: inner)\nprint(q.n_rows())\nprint(q.where({}).n_rows())\nprint(q.where({}).n_rows())\n",
        whole_numbers(&w["worker"]),
        whole_numbers(&w["year"]),
        numbers(&w["sum_union"]),
        numbers(&w["sum_exper"]),
        differs("s_union", "r_union"),
        differs("s_exper", "r_exper")
    ));
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(lines, [rows.to_string().as_str(), "0", "0"], "{stderr}");
    zeff_validation::check(
        "running",
        REFERENCE,
        "wages, the first 300 workers, as shipped",
    )
    .agreed(
        "running(union, stat: sum) and running(exper, stat: sum) on the shipped frame and its own declaration, every row",
        2 * rows,
    );
}

/// What `running` does at the edges of a panel, each asserted value by value and entered in
/// the validation record.
#[test]
fn the_edge_cases_of_running_in_a_panel() {
    let running = zeff_validation::check("running", REFERENCE, "edge cases");
    // The values of the column `name` of the frame `q` that `script` leaves.
    let column = |script: &str, name: &str, rows: usize| -> (Vec<String>, String) {
        let (code, lines, stderr) = printed(&format!(
            "{script}for i in 1..{rows} {{ print(q[\"{name}\"][i]) }}\n"
        ));
        assert_eq!(code, 0, "{script}{stderr}");
        (lines, stderr)
    };
    const PANEL: &str = "frame(g = [\"n\", \"s\", \"n\", \"s\", \"n\"], u = [1, 1, 2, 2, 1], t = [1, 2, 1, 2, 3], x = [1, 10, 100, 1000, 10000])";

    // Two units whose rows are mixed: each starts again, in the order of its own times.
    let (lines, stderr) = column(
        &format!("let q = {PANEL}.panel(unit: u, time: t).add(s = running(x, stat: sum))\n"),
        "s",
        5,
    );
    assert_eq!(lines, ["1", "11", "100", "1100", "10011"]);
    assert_eq!(stderr, "");
    running.edge(
        "a panel whose units are mixed among the rows",
        "the running value starts again in each unit and follows its time order",
    );

    // A unit of one period among others: its value itself, for the sum and for the product.
    for (stat, want) in [("sum", ["7", "11", "1"]), ("product", ["7", "10", "1"])] {
        let (lines, _) = column(
            &format!(
                "let q = frame(u = [1, 2, 2], t = [5, 2, 1], x = [7, 10, 1]).panel(unit: u, time: t).add(s = running(x, stat: {stat}))\n"
            ),
            "s",
            3,
        );
        assert_eq!(lines, want);
    }
    running.edge(
        "a unit of one period in a panel",
        "the value itself, for the sum and for the product",
    );

    // A gap in time does not end the running value: the unit has no row for 2003 and 2004.
    let (lines, stderr) = column(
        "let q = frame(u = [1, 1, 1], t = [2001, 2005, 2002], x = [1, 10, 100]).panel(unit: u, time: t).add(s = running(x, stat: sum))\n",
        "s",
        3,
    );
    assert_eq!(lines, ["1", "111", "101"]);
    assert_eq!(stderr, "");
    running.edge(
        "a gap in a unit's times",
        "the running value carries on over the gap, where `lag` gives NA",
    );

    // A missing value ends the running value of its unit and of no other.
    let (lines, stderr) = column(
        "let q = frame(u = [1, 1, 1, 2, 2], t = [1, 2, 3, 1, 2], x = [1, NA, 5, 2, 3]).panel(unit: u, time: t).add(s = running(x, stat: sum))\n",
        "s",
        5,
    );
    assert_eq!(lines, ["1", "NA", "NA", "2", "5"]);
    assert_eq!(stderr, "");
    running.edge(
        "a missing value in one unit of a panel",
        "NA from that period to the end of its unit, and the next unit starts afresh",
    );
    let (lines, stderr) = column(
        "let q = frame(u = [1, 1, 2], t = [1, 2, 1], x = [NA, NA, 4]).panel(unit: u, time: t).add(s = running(x, stat: sum))\n",
        "s",
        3,
    );
    assert_eq!(lines, ["NA", "NA", "4"]);
    assert_eq!(stderr, "");
    running.edge(
        "every value of one unit missing",
        "NA in every row of that unit, no warning, and the other units as they are",
    );

    // Infinite values of both signs in one unit: NA to the end of that unit alone.
    let (lines, stderr) = column(
        "let q = frame(u = [1, 1, 1, 2, 2], t = [1, 2, 3, 1, 2], x = [Inf, -Inf, 1.0, 2.0, 3.0]).panel(unit: u, time: t).add(s = running(x, stat: sum))\n",
        "s",
        5,
    );
    assert_eq!(lines, ["Inf", "NA", "NA", "2", "5"]);
    assert!(
        stderr.contains("warning[W0205]: `running`: Inf and -Inf together gave NA in 2 rows"),
        "{stderr}"
    );
    running.edge(
        "Inf and then -Inf in one unit of a panel",
        "NA from the period where they meet to the end of that unit, with W0205, and the next unit starts afresh",
    );

    // Under `by:` the frame is the group, which keeps the declaration: each unit starts again
    // within each group.
    let (lines, stderr) = column(
        &format!("let q = {PANEL}.panel(unit: u, time: t).add(s = running(x, stat: sum), by: g)\n"),
        "s",
        5,
    );
    assert_eq!(lines, ["1", "10", "100", "1000", "10001"]);
    assert_eq!(stderr, "");
    running.edge(
        "`by:` in a panel",
        "within each group the running value starts again in each unit and follows its time order",
    );

    // No declaration, a declaration that a verb dropped, and a column outside a frame method:
    // the rows as they stand, as before.
    let as_they_stand = ["1", "11", "111", "1111", "11111"];
    let (lines, stderr) = column(
        &format!("let q = {PANEL}.add(s = running(x, stat: sum))\n"),
        "s",
        5,
    );
    assert_eq!(lines, as_they_stand);
    assert_eq!(stderr, "");
    let (lines, stderr) = column(
        &format!(
            "let q = {PANEL}.panel(unit: u, time: t).select([g, u, x]).add(s = running(x, stat: sum))\n"
        ),
        "s",
        5,
    );
    assert_eq!(lines, as_they_stand);
    assert!(
        stderr.contains("note: the panel declaration `u × t` dropped: `select` left out `t`"),
        "{stderr}"
    );
    running.edge(
        "a panel whose declaration a verb dropped",
        "the rows as they stand, as on a frame with no declaration: the note of the verb says the declaration went",
    );
    let (code, lines, stderr) = printed(&format!(
        "let p = {PANEL}.panel(unit: u, time: t)\nlet v = running(p[\"x\"], stat: sum)\nfor i in 1..5 {{ print(v[i]) }}\n"
    ));
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(lines, as_they_stand);
    running.edge(
        "a column of a panel outside a frame method",
        "the rows as they stand: a column taken out of its frame has no panel",
    );
    // A column that is not one of the frame's variables, here of another length: as it stands.
    let (code, lines, stderr) = printed(&format!(
        "let other = frame(x = [1, 2, 3])\nlet q = {PANEL}.panel(unit: u, time: t).add(m = running(other[\"x\"], stat: sum)[3])\nprint(q[\"m\"][1])\n"
    ));
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(lines, ["6"]);

    // The other places a definition stands: `where` and `update` see the panel too, and a
    // variable made in the panel is summarised unit by unit.
    let (code, lines, stderr) = printed(&format!(
        "let p = {PANEL}.panel(unit: u, time: t)\nprint(p.where(running(x, stat: sum) > 10).n_rows())\nlet q = p.update(x = running(x, stat: sum), where: u == 1)\nfor i in 1..5 {{ print(q[\"x\"][i]) }}\n"
    ));
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(lines, ["4", "1", "11", "100", "1000", "10011"]);
    running.edge(
        "`where` and `update` on a panel",
        "the running value follows the panel there as in `add`",
    );

    // A unit named by text and a time that is a Date.
    let (lines, stderr) = column(
        "let q = frame(u = [\"b\", \"a\", \"b\"], d = [date(\"2026-03-01\"), date(\"2025-01-01\"), date(\"2025-06-30\")], x = [1, 10, 100]).panel(unit: u, time: d).add(s = running(x, stat: sum))\n",
        "s",
        3,
    );
    assert_eq!(lines, ["101", "10", "100"]);
    assert_eq!(stderr, "");
    running.edge(
        "a panel whose unit is text and whose time is a Date",
        "each unit in the order of its dates",
    );

    // The rows sorted another way: the panel's order decides, not the rows'.
    let (lines, stderr) = column(
        &format!(
            "let q = {PANEL}.panel(unit: u, time: t).sort(x, desc: true).add(s = running(x, stat: sum)).sort([u, t])\n"
        ),
        "s",
        5,
    );
    assert_eq!(lines, ["1", "11", "10011", "100", "1100"]);
    assert_eq!(stderr, "");
    running.edge(
        "the rows of a panel sorted another way",
        "the same value for each unit and time: the panel's order decides",
    );

    // An empty panel.
    let (code, lines, stderr) = printed(
        "let q = frame(u = [1], t = [1], x = [1.5]).where(x > 9).panel(unit: u, time: t).add(s = running(x, stat: sum))\nprint(q.n_rows())\nprint(type_of(q[\"s\"]))\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(lines, ["0", "Column<Float>"]);
    running.edge("an empty panel", "a Float column of no rows");

    // A running sum of Ints beyond 64 bits names the row of the frame where it overflowed: in
    // a panel the later period of unit 1, which is the frame's first row, and under `by:` the
    // frame's row and not the group's. A column that is not the frame's own, here of two rows
    // summed inside groups of three, is named by its own place: its second row, which is the
    // fourth row of the frame for one group and the third for the other.
    for (script, row) in [
        (
            "let other = frame(big = [9223372036854775800, 10])\nframe(g = [\"b\", \"a\", \"b\", \"a\", \"b\", \"a\"], x = [1, 2, 3, 4, 5, 6]).add(m = running(other[\"big\"], stat: sum)[1], by: g)\n",
            2,
        ),
        (
            "frame(u = [1, 2, 1, 2], t = [2, 1, 1, 2], x = [9223372036854775800, 1, 10, 5]).panel(unit: u, time: t).add(s = running(x, stat: sum))\n",
            1,
        ),
        (
            "frame(g = [\"a\", \"b\", \"b\"], x = [1, 9223372036854775800, 10]).add(s = running(x, stat: sum), by: g)\n",
            3,
        ),
        (
            "frame(g = [\"a\", \"b\", \"b\", \"a\"], u = [1, 1, 1, 1], t = [4, 3, 2, 1], x = [9223372036854775800, 1, 10, 9]).panel(unit: u, time: t).add(s = running(x, stat: sum), by: g)\n",
            1,
        ),
    ] {
        let (code, _, stderr) = printed(script);
        assert_eq!(code, 1, "{stderr}");
        assert!(
            stderr.contains(&format!(
                "error[Z0211]: Int overflow: the running sum does not fit in 64 bits at row {row}\n"
            )),
            "{stderr}"
        );
    }
    running.edge(
        "a running sum of Ints beyond 64 bits in a panel or under `by:`",
        "refused, Z0211: Int overflow, naming the frame's row where the sum no longer fits",
    );
}

/// What is printed of a running value in a panel.
#[test]
fn running_in_a_panel_as_printed() {
    let script = r#"let sales = frame(shop = ["b", "a", "b", "a", "a", "b"], year = [2022, 2021, 2020, 2023, 2020, 2021], sold = [30, 20, 10, 5, 100, NA], growth = [2.0, 0.5, 1.5, 4.0, 1.0, 3.0])
sales.add(to_date = running(sold, stat: sum), index = running(growth, stat: product))
let shops = sales.panel(unit: shop, time: year)
shops.add(to_date = running(sold, stat: sum), index = running(growth, stat: product))
shops.add(to_date = running(sold, stat: sum), index = running(growth, stat: product)).sort([shop, year])
shops.add(to_date = running(sold, stat: sum), by: shop)
running(shops["sold"], stat: sum)
"#;
    let (code, stdout, stderr) = go(script);
    assert_eq!(code, 0, "{stderr}");
    insta::assert_snapshot!("running_in_a_panel", format!("{stdout}---\n{stderr}"));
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
        assert_eq!(
            zeff_testkit::spread_text(&stdout),
            format!("0\n{}\n", levels.join("\n")),
            "{name}"
        );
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

/// The values a script prints, one to a line, a printed list spread into its items
/// (`zeff_testkit::spread`), with its exit code and its messages.
fn printed(script: &str) -> (i32, Vec<String>, String) {
    let (code, stdout, stderr) = go(script);
    (code, zeff_testkit::spread(&stdout), stderr)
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
        let described: Vec<&str> = stdout.split("frame: ").skip(1).collect();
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

/// The cases of the property of `running` in a panel: `ZEFF_PROPERTY_MULTIPLIER` times as many
/// when the nightly job sets it (testing handbook, section 2.2).
fn panel_cases() -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(1)
        * 48
}

/// One row of a generated panel: its unit, its time, a group that cuts across the units, a
/// whole number or `NA`, a factor that is a power of two or `NA`, and a key that mixes the rows.
type PanelRow = (u8, i64, u8, Option<i64>, Option<i32>, u32);

/// A panel of one to five units, each with one to eight of the periods 2000 to 2011, so with
/// gaps, in which about one value in nine is `NA`; and one unit more, of one period, whose
/// values are present, so that every column has a type.
fn panels() -> impl Strategy<Value = Vec<PanelRow>> {
    proptest::collection::vec(
        (
            proptest::collection::btree_set(2000i64..2012, 1..=8),
            proptest::collection::vec(
                (
                    0u8..2,
                    prop_oneof![1 => Just(None), 8 => (-40i64..40).prop_map(Some)],
                    prop_oneof![1 => Just(None), 8 => (-3i32..4).prop_map(Some)],
                    any::<u32>(),
                ),
                8,
            ),
        ),
        1..=5,
    )
    .prop_map(|units| {
        let mut rows = Vec::new();
        for (unit, (times, values)) in units.into_iter().enumerate() {
            for (time, (group, x, power, key)) in times.into_iter().zip(values) {
                rows.push((unit as u8, time, group, x, power, key));
            }
        }
        rows.push((9, 2005, 1, Some(3), Some(1), u32::MAX / 2));
        rows
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(panel_cases()))]

    /// In a declared panel each row holds the sum, or the product, of its unit's values up to
    /// its own time, and `NA` once one of them is `NA`, whatever order the rows stand in; and
    /// under `by:` the same within each group. What each row should hold is worked out here from
    /// that definition, on whole numbers and powers of two, whose sums and products are exact
    /// in any order.
    #[test]
    fn running_in_a_panel_is_the_unit_so_far_whatever_the_order_of_the_rows(rows in panels()) {
        // What a row holds: over the rows of its unit (and of its group when `grouped`) at its
        // time or before, the sum of `x` and the product of the factors.
        let so_far = |row: &PanelRow, grouped: bool| -> (Option<i64>, Option<f64>) {
            let mut sum = Some(0i64);
            let mut product = Some(1.0f64);
            for other in &rows {
                if other.0 == row.0 && other.1 <= row.1 && (!grouped || other.2 == row.2) {
                    sum = sum.zip(other.3).map(|(s, x)| s + x);
                    product = product.zip(other.4).map(|(p, k)| p * 2f64.powi(k));
                }
            }
            (sum, product)
        };
        let lit = |items: Vec<String>| format!("[{}]", items.join(", "));
        let int = |v: Option<i64>| v.map_or("NA".to_string(), |v| v.to_string());
        let float = |v: Option<f64>| v.map_or("NA".to_string(), |v| format!("{v:?}"));
        // The rows in the order of their keys, which follows neither the units nor the times.
        let mut order: Vec<usize> = (0..rows.len()).collect();
        order.sort_by_key(|&i| (rows[i].5, i));
        let mixed: Vec<&PanelRow> = order.iter().map(|&i| &rows[i]).collect();
        let script = format!(
            "let p = frame(u = {u}, t = {t}, g = {g}, x = {x}, f = {f}, es = {es}, ep = {ep}, gs = {gs}, gp = {gp}).panel(unit: u, time: t)\nlet q = p.add(s = running(1 * x, stat: sum), m = running(1.0 * f, stat: product))\nprint(q.where({ds}).n_rows(), q.where({dp}).n_rows())\nlet b = p.add(s = running(1 * x, stat: sum), m = running(1.0 * f, stat: product), by: g)\nprint(b.where({dgs}).n_rows(), b.where({dgp}).n_rows())\n",
            u = lit(mixed.iter().map(|r| r.0.to_string()).collect()),
            t = lit(mixed.iter().map(|r| r.1.to_string()).collect()),
            g = lit(mixed.iter().map(|r| r.2.to_string()).collect()),
            x = lit(mixed.iter().map(|r| int(r.3)).collect()),
            f = lit(mixed.iter().map(|r| float(r.4.map(|k| 2f64.powi(k)))).collect()),
            es = lit(mixed.iter().map(|r| int(so_far(r, false).0)).collect()),
            ep = lit(mixed.iter().map(|r| float(so_far(r, false).1)).collect()),
            gs = lit(mixed.iter().map(|r| int(so_far(r, true).0)).collect()),
            gp = lit(mixed.iter().map(|r| float(so_far(r, true).1)).collect()),
            ds = differs("s", "es"),
            dp = differs("m", "ep"),
            dgs = differs("s", "gs"),
            dgp = differs("m", "gp"),
        );
        let (code, stdout, stderr) = go(&script);
        prop_assert_eq!(code, 0, "{}\n{}", stderr, script);
        prop_assert_eq!(stdout, "0 0\n0 0\n", "{}\n{}", stderr, script);
    }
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
