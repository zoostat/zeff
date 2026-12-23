//! The quantile groups of `bin(x, n:)` and `winsorize` (release 0.6.0, step 10, when the groups
//! were `quantile_group`; one function with `bin` from release 0.8.0, step 8h, so every test
//! here reads the group as `to(bin(x, n:), Int)` and holds the values it held): against R's `findInterval` on the
//! sample quantiles under the nine definitions, which agrees with `cut(include.lowest = TRUE)`
//! wherever the cut points are distinct, and `pmin(pmax(x, q(at)), q(1 - at))`
//! (`tests/reference/r/quantile_group.json`), exactly; the edge cases; every message; and the
//! properties that the group never falls as `x` rises, that the group counts differ by at most
//! one more than the number of tied values, that `winsorize` changes nothing between its cut
//! points and nothing at all under `at: 0`.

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
    let path = root().join("tests/reference/r/quantile_group.json");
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
                "NA" | "Inf" | "-Inf" => s.to_string(),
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
const REFERENCE: &str = "r/quantile_group.json";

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

/// The name of a case of the reference file in the record: its place and its length.
fn vector(at: usize, case: &Json) -> String {
    format!(
        "vector {} of length {}",
        at + 1,
        case["items"].as_array().unwrap().len()
    )
}

#[test]
fn quantile_groups_agree_with_r_under_the_nine_definitions_closed_either_way() {
    let json = reference();
    for (at, case) in json["cases"].as_array().unwrap().iter().enumerate() {
        let mut script = String::new();
        for g in case["groups"].as_array().unwrap() {
            script.push_str(&format!(
                "frame(x = {}, r = {}).add(g = to(bin(x, n: {}, type: {}), Int)).where(!{}).n_rows()\n",
                numbers(&case["items"]),
                numbers(&g["groups"]),
                g["n"],
                g["type"],
                same("g", "r")
            ));
            // Under `closed: left` a value equal to a cut point falls in the group above it.
            script.push_str(&format!(
                "frame(x = {}, r = {}).add(g = to(bin(x, n: {}, type: {}, closed: left), Int)).where(!{}).n_rows()\n",
                numbers(&case["items"]),
                numbers(&g["left"]),
                g["n"],
                g["type"],
                same("g", "r")
            ));
        }
        zero_rows_differ(&script);
        // The validation record: every group agreed, by the counts; and under the default
        // definition (type 7) the number of each row's group is printed and held to R's as
        // a number, for each number of groups and closed either way.
        let groups = case["groups"].as_array().unwrap();
        let rows = case["items"].as_array().unwrap().len();
        zeff_validation::check("bin", REFERENCE, &vector(at, case)).agreed(
            "the group of every row: each number of groups, the nine definitions, closed either way",
            rows * groups.len() * 2,
        );
        for g in groups.iter().filter(|g| g["type"] == 7) {
            for (closed, key) in [("", "groups"), (", closed: left", "left")] {
                let call = format!("to(bin(x, n: {}{closed}), Int)", g["n"]);
                record_column(
                    "bin",
                    &vector(at, case),
                    &call,
                    &format!(
                        "let q = frame(x = {}).add(v = {call})\n",
                        numbers(&case["items"])
                    ),
                    &g[key],
                );
            }
        }
    }
}

#[test]
fn winsorized_values_agree_with_r() {
    let json = reference();
    for (at, case) in json["cases"].as_array().unwrap().iter().enumerate() {
        let mut script = String::new();
        for w in case["winsorized"].as_array().unwrap() {
            script.push_str(&format!(
                "frame(x = {}, r = {}).add(w = winsorize(x, at: {})).where(!{}).n_rows()\n",
                numbers(&case["items"]),
                numbers(&w["values"]),
                w["at"].as_str().unwrap(),
                same("w", "r")
            ));
        }
        zero_rows_differ(&script);
        for w in case["winsorized"].as_array().unwrap() {
            let call = format!("winsorize(x, at: {})", w["at"].as_str().unwrap());
            record_column(
                "winsorize",
                &vector(at, case),
                &call,
                &format!(
                    "let q = frame(x = {}).add(v = {call})\n",
                    numbers(&case["items"])
                ),
                &w["values"],
            );
        }
    }
}

/// A cut point whose place is a whole number but for rounding (release 0.11.0, step 52c):
/// fifty-six values in eleven groups, where 55 * (3 / 11) is 14.999999999999998 and the third
/// cut point is a hair below the sixteenth value. With the values in close pairs set one way
/// the cut point rounds to that value, which stays in the third group. Set the other way it
/// is below it, and the value goes to the fourth. Until this step the place was taken for the
/// whole number, and both came out the other way round.
#[test]
fn a_cut_point_a_hair_from_a_value_groups_as_r_does() {
    let json = reference();
    let places = json["places"].as_array().unwrap();
    assert_eq!(places.len(), 2);
    let mut sixteenth = Vec::new();
    for (at, case) in places.iter().enumerate() {
        let n = case["n"].as_u64().unwrap();
        let dataset = format!("fifty-six values in close pairs, set {at}");
        let mut script = String::new();
        for (closed, key) in [("", "groups"), (", closed: left", "left")] {
            script.push_str(&format!(
                "frame(x = {}, r = {}).add(g = to(bin(x, n: {n}{closed}), Int)).where(!{}).n_rows()\n",
                numbers(&case["items"]),
                numbers(&case[key]),
                same("g", "r")
            ));
            let call = format!("to(bin(x, n: {n}{closed}), Int)");
            record_column(
                "bin",
                &dataset,
                &call,
                &format!(
                    "let q = frame(x = {}).add(v = {call})\n",
                    numbers(&case["items"])
                ),
                &case[key],
            );
        }
        zero_rows_differ(&script);
        sixteenth.push(case["groups"][15].as_str().unwrap().to_string());
    }
    // The two settings part the sixteenth value differently, which is what the cases are for.
    assert_eq!(sixteenth, ["3", "4"]);
}

/// The quantile itself at such places and between equal values, through the engine: each
/// value printed in full and held to R's exactly.
#[test]
fn quantiles_at_places_nearly_whole_and_between_equal_values_agree_with_r() {
    let json = reference();
    let cases = json["quantiles"].as_array().unwrap();
    let mut script = String::new();
    for case in cases {
        script.push_str(&format!(
            "print(to(frame(x = {}).quantile(x, {}, type: {}), Str))\n",
            numbers(&case["items"]),
            case["p"].as_str().unwrap(),
            case["type"]
        ));
    }
    let (code, lines, stderr) = printed(&script);
    assert_eq!((code, stderr.as_str()), (0, ""), "{script}");
    assert_eq!(lines.len(), cases.len());
    let check = zeff_validation::check(
        "quantile of a frame",
        REFERENCE,
        "places nearly whole, and equal values",
    );
    for (line, case) in lines.iter().zip(cases) {
        let (got, want): (f64, f64) = (
            line.parse().unwrap(),
            case["value"].as_str().unwrap().parse().unwrap(),
        );
        let what = format!(
            "{} values, type {} at {}, through the engine",
            case["items"].as_array().unwrap().len(),
            case["type"],
            case["p"].as_str().unwrap()
        );
        check.close(&what, got, want, 0.0, 0.0);
        assert_eq!(got.to_bits(), want.to_bits(), "{what}: {line}");
    }
}

/// The values a script prints, one to a line, with its exit code and its messages.
fn printed(script: &str) -> (i32, Vec<String>, String) {
    let (code, stdout, stderr) = go(script);
    (code, stdout.lines().map(str::to_string).collect(), stderr)
}

/// What the quantile groups and `winsorize` do at the edges, each asserted value by value and
/// entered in the validation record (the snapshot below keeps the layouts; a stored output is
/// no reference): one row, no variation, a missing value, every value missing, an empty
/// frame, a text variable, and what is particular to each.
#[test]
fn the_edge_cases_of_the_quantile_groups_and_winsorize() {
    let bin = zeff_validation::check("bin", REFERENCE, "edge cases");
    let winsorize = zeff_validation::check("winsorize", REFERENCE, "edge cases");

    // One row, and four equal values: one group, and nothing to cap.
    let (code, lines, stderr) = printed(
        "let q = frame(x = [5]).add(g = to(bin(x, n: 4), Int), w = winsorize(x))\nprint(q[\"g\"][1])\nprint(q[\"w\"][1])\n",
    );
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(lines, ["1", "5"]);
    bin.edge("one row, `n: 4`", "group 1, and no warning");
    winsorize.edge("one row", "the value itself, and no warning");
    let (code, lines, stderr) = printed(
        "let q = frame(x = [4, 4, 4, 4]).add(g = to(bin(x, n: 3), Int), w = winsorize(x, at: 0.25))\nfor i in 1..4 { print(q[\"g\"][i]) }\nfor i in 1..4 { print(q[\"w\"][i]) }\n",
    );
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(lines, ["1", "1", "1", "1", "4", "4", "4", "4"]);
    bin.edge(
        "no variation, `n: 3`",
        "every row in group 1: equal values are never parted",
    );
    winsorize.edge("no variation", "every value unchanged");

    // A missing value stays missing, and the cut points are those of the values present.
    let (code, lines, stderr) = printed(
        "let q = frame(x = [NA, 3, 1, NA, 2]).add(g = to(bin(x, n: 2), Int))\nfor i in 1..5 { print(q[\"g\"][i]) }\n",
    );
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(lines, ["NA", "2", "1", "NA", "1"]);
    bin.edge(
        "a missing value, `n: 2`",
        "NA in that row, the others grouped among the values present, and no warning",
    );
    let (code, lines, stderr) = printed(
        "let q = frame(x = [NA, 3, 1, NA, 2]).add(w = winsorize(x, at: 0.25))\nfor i in 1..5 { print(q[\"w\"][i]) }\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(lines, ["NA", "2.5", "1.5", "NA", "2"]);
    assert_eq!(
        stderr,
        "warning[W0201]: 2 rows with NA in x were skipped (line 1)\n"
    );
    winsorize.edge(
        "a missing value",
        "NA in that row, the others capped at the quantiles of the values present, with W0201 for the rows skipped",
    );

    // Every value missing.
    let (code, lines, stderr) = printed(
        "let q = frame(x = [NA, NA, 1.0]).where(is_missing(x)).add(g = to(bin(x, n: 2), Int))\nprint(q[\"g\"][1])\nprint(q[\"g\"][2])\n",
    );
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(lines, ["NA", "NA"]);
    bin.edge(
        "every value missing, `n: 2`",
        "NA in every row, and no warning",
    );
    let (code, lines, stderr) = printed(
        "let q = frame(x = [NA, NA, 1.0]).where(is_missing(x)).add(w = winsorize(x))\nprint(q[\"w\"][1])\nprint(q[\"w\"][2])\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(lines, ["NA", "NA"]);
    assert_eq!(
        stderr,
        "warning[W0201]: all 2 rows have NA in x: the result is NA (line 1)\n"
    );
    winsorize.edge("every value missing", "NA in every row, with W0201");

    // An empty frame: columns of no rows, each of its type.
    let (code, lines, stderr) = printed(
        "let q = frame(x = [1.0, 2]).where(x > 5).add(g = bin(x, n: 3), w = winsorize(x))\nprint(q.n_rows())\nprint(type_of(q[\"g\"]))\nprint(type_of(q[\"w\"]))\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(lines, ["0", "Column<Category>", "Column<Float>"]);
    bin.edge("an empty frame, `n: 3`", "a Category column of no rows");
    winsorize.edge("an empty frame", "a Float column of no rows");

    // `at: 0` caps nothing, and `at: 0.5` brings every value to the median.
    let (code, lines, stderr) = printed(
        "let q = frame(x = [1.0, 2]).add(w = winsorize(x, at: 0), m = winsorize(x, at: 0.5))\nfor i in 1..2 { print(q[\"w\"][i]) }\nfor i in 1..2 { print(q[\"m\"][i]) }\n",
    );
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(lines, ["1", "2", "1.5", "1.5"]);
    winsorize.edge("`at: 0`", "every value unchanged");
    winsorize.edge("`at: 0.5`", "every value becomes the median");

    // A cut point that falls between Inf and -Inf is no number.
    let (code, lines, stderr) = printed(
        "let q = frame(x = [-Inf, Inf]).add(g = to(bin(x, n: 2), Int))\nprint(q[\"g\"][1])\nprint(q[\"g\"][2])\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(lines, ["NA", "NA"]);
    assert!(
        stderr.contains(
            "warning[W0205]: `bin`: a cut point falls between Inf and -Inf, so every group is NA"
        ),
        "{stderr}"
    );
    bin.edge(
        "-Inf and Inf alone, `n: 2`",
        "NA in every row, with W0205: a cut point falls between Inf and -Inf",
    );

    // A text variable is refused by each.
    let (code, _, stderr) = printed("frame(x = [\"a\", \"b\"]).add(q = bin(x, n: 2))\n");
    assert_eq!(code, 1, "{stderr}");
    assert!(
        stderr.contains("error[Z0401]: `bin` takes a column of numbers, but this is a Column<Str>"),
        "{stderr}"
    );
    bin.edge(
        "a text variable, `n: 2`",
        "refused, Z0401: takes a column of numbers",
    );
    let (code, _, stderr) = printed("frame(x = [\"a\", \"b\"]).add(w = winsorize(x))\n");
    assert_eq!(code, 1, "{stderr}");
    assert!(
        stderr.contains(
            "error[Z0401]: `x` of `winsorize` must be a Column<Float>, but this is a Column<Str>"
        ),
        "{stderr}"
    );
    winsorize.edge("a text variable", "refused, Z0401: must be a Column<Float>");
}

#[test]
fn edge_cases_and_columns() {
    let script = r#"frame(x = [NA, 3, 1, NA, 2]).add(q = to(bin(x, n: 2), Int), w = winsorize(x, at: 0.25))
frame(x = [5]).add(q = to(bin(x, n: 4), Int), w = winsorize(x))
frame(x = [4, 4, 4, 4]).add(q = to(bin(x, n: 3), Int), w = winsorize(x, at: 0.25))
frame(x = [1, 1, 1, 1, 2]).add(q = to(bin(x, n: 4), Int))
frame(x = [1.0, 2]).add(q = to(bin(x, n: 1), Int), w = winsorize(x, at: 0), m = winsorize(x, at: 0.5))
frame(x = [NA, NA, 1.0]).add(q = to(bin(x, n: 2), Int), w = winsorize(x))
let g = frame(g = [1, 1, 1, 1, 2, 2, 2, 2], x = [5, 1, 9, 3, 7, NA, 2, 8])
g.add(half = to(bin(x, n: 2), Int), capped = winsorize(x, at: 0.25), by: g)
frame(x = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]).add(d = to(bin(x, n: 10), Int), t = to(bin(x, n: 3, type: 6), Int), w = winsorize(x, at: 0.2))
frame(x = [1e12, -1e12, 0, 3, 7, 9, 11]).add(q = to(bin(x, n: 3), Int), w = winsorize(x, at: 0.1))
"#;
    let (code, stdout, stderr) = go(script);
    assert_eq!(code, 0, "{stderr}");
    insta::assert_snapshot!("edge_cases", format!("{stdout}---\n{stderr}"));
}

/// The groups as `bin` gives them, an ordered category: its levels `1` to `n` or the labels
/// given, the empty groups kept as levels, `closed: left`, a column with no value, and `by:`.
#[test]
fn the_groups_are_an_ordered_category() {
    let script = r#"let d = frame(x = [5, 1, 9, 3, 7, NA, 2, 8])
let q = d.add(quartile = bin(x, n: 4), half = bin(x, n: 2, labels: ["low", "high"]), left = bin(x, n: 4, closed: left), six = bin(x, n: 3, type: 6))
q
q.describe()
levels(q["quartile"])
levels(q["half"])
q.where(quartile >= "3")
q.sort(half, desc: true)
q.aggregate(rows = n(), mean_x = mean(x), by: quartile)
let tied = frame(x = [1, 1, 1, 1, 2]).add(q = bin(x, n: 4))
tied.tabulate(q)
levels(tied["q"])
frame(x = [NA, 1.0, NA]).where(is_missing(x)).add(q = bin(x, n: 3))
frame(x = [1.0, 2]).where(x > 5).add(q = bin(x, n: 3))
frame(g = [1, 1, 1, 1, 2, 2, 2, 2], x = [5, 1, 9, 3, 7, NA, 2, 8]).add(half = bin(x, n: 2, labels: ["low", "high"]), by: g)
frame(x = [3, 1, 2]).add(one = bin(x, n: 1), pos = bin(x, 3))
"#;
    let (code, stdout, stderr) = go(script);
    assert_eq!(code, 0, "{stderr}");
    insta::assert_snapshot!("groups_as_a_category", format!("{stdout}---\n{stderr}"));
}

#[test]
fn every_message() {
    let scripts = [
        "frame(x = [1.0, 2]).add(w = winsorize(x, at: 0.6))\n",
        "frame(x = [1.0, 2]).add(w = winsorize(x, at: -0.1))\n",
        "frame(x = [1.0, NA, 3]).add(w = winsorize(x))\n",
        "frame(x = [1.0, 2]).add(q = bin(x))\n",
        "frame(x = [1.0, 2]).add(q = bin(x, n: 0))\n",
        "frame(x = [1.0, 2]).add(q = bin(x, n: 2, type: 10))\n",
        "frame(x = [\"a\", \"b\"]).add(q = bin(x, n: 2))\n",
        "bin(3, n: 2)\n",
        "frame(x = [1.0, 2]).add(q = bin(x, n: 2, breaks: [0, 5]))\n",
        "frame(x = [1.0, 2]).add(q = bin(x, breaks: [0, 5], type: 6))\n",
        "frame(x = [1.0, 2]).add(q = bin(x, n: 2, type: NA))\n",
        "frame(x = [1.0, 2]).add(q = bin(x, n: NA))\n",
        "frame(x = [1.0, 2]).add(q = bin(x, n: 2.5))\n",
        "frame(x = [1.0, 2]).add(q = bin(x, n: 20000000))\n",
        "frame(x = [1.0, 2]).add(q = bin(x, n: 2, labels: [\"low\"]))\n",
        "frame(x = [1.0, 2]).add(q = bin(x, n: 2, labels: [\"same\", \"same\"]))\n",
        "frame(x = [1.0, 2]).add(q = bin(x, n: 2, labels: [1, 2]))\n",
        "frame(x = [1.0, 2]).add(q = bin(x, [0, 5]))\n",
        "frame(x = [-Inf, Inf]).add(q = bin(x, n: 2))\n",
        "frame(x = [1.0, 2]).add(q = bin(x, n: 2) + 1)\n",
        "frame(x = [1.0, 2]).add(q = quantile_group(x, n: 2))\n",
        "frame(x = [1.0, 2]).add(q = quantile_group(x, 4))\n",
        "winsorize(\"a\")\n",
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

    /// The group never falls as `x` rises; the group counts differ by at most one more than the
    /// number of tied values; `winsorize` changes nothing between its cut points and nothing at
    /// all under `at: 0`.
    #[test]
    fn groups_rise_with_x_and_winsorizing_keeps_the_middle(
        values in proptest::collection::vec(prop_oneof![Just(None), (0i64..40).prop_map(Some)], 2..40),
        groups in 1i64..7,
        ties_type in 1u8..=9,
    ) {
        // The first row always holds a value, so the column has a type.
        let mut values = values;
        values[0] = values[0].or(Some(7));
        let present: Vec<i64> = values.iter().flatten().copied().collect();
        let mut distinct = present.clone();
        distinct.sort();
        distinct.dedup();
        let ties = present.len() - distinct.len();
        let list = values.iter().map(|v| v.map_or("NA".to_string(), |v| format!("{v}.5"))).collect::<Vec<_>>().join(", ");
        let script = format!(
            "let d = frame(x = [{list}], u = [{ones}]).add(g = to(bin(x, n: {groups}, type: {ties_type}), Int), w = winsorize(x, at: 0.2), same = winsorize(x, at: 0))\nlet s = d.where(!is_missing(x)).sort(x).add(i = running(u, stat: sum)).panel(unit: u, time: i)\ns.add(prev = lag(g)).where(prev > g).n_rows()\nd.where(same != x).n_rows()\nlet f = frame(value = d[\"x\"])\nd.where(x >= f.quantile(value, 0.2) && x <= f.quantile(value, 0.8) && w != x).n_rows()\nd.where(is_missing(g) != is_missing(x)).n_rows()\nlet counts = d.where(!is_missing(g)).add(one = 1).sum(one, by: g)\n",
            ones = vec!["1"; values.len()].join(", "),
        );
        let (code, stdout, stderr) = go(&script);
        prop_assert_eq!(code, 0, "{}", stderr);
        let mut lines = stdout.lines();
        for _ in 0..4 {
            prop_assert_eq!(lines.next(), Some("0"), "{}\n{}", stdout, stderr);
        }
        // The table of counts by group: its numbers are the sums, one per group present.
        let counts: Vec<i64> = stdout
            .lines()
            .skip(4)
            .filter_map(|l| {
                let mut parts = l.split_whitespace();
                let g: i64 = parts.next()?.parse().ok()?;
                let c: i64 = parts.next()?.parse().ok()?;
                (g >= 1).then_some(c)
            })
            .collect();
        let mut sizes = counts;
        // Empty groups count zero.
        while (sizes.len() as i64) < groups {
            sizes.push(0);
        }
        let (min, max) = (*sizes.iter().min().unwrap(), *sizes.iter().max().unwrap());
        prop_assert!(max - min <= 1 + ties as i64, "sizes {:?} with {} ties\n{}", sizes, ties, stdout);
    }
}
