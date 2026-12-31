//! `center`, `standardize` and `between` against R (testing handbook, section 1.1; release 0.5.0,
//! step 16): `scale(x, scale = FALSE)`, `scale(x)` and `low <= x & x <= high` on the vectors of
//! `tests/reference/r/scale.R`, each value within a relative 1e-12 (the sums are compensated here
//! and plain in R, so the last digits may differ); `between` exactly.

use serde_json::Value as Json;
use zeff_testkit::{root, run};

fn r_reference() -> Json {
    let path = root().join("tests/reference/r/scale.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

fn strings(value: &Json) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect()
}

/// A value a script printed in full with `print(to(x, Str))`, or one written in R's file: the
/// shortest text that reads back to the same number.
fn in_full(text: &str) -> f64 {
    match text.trim() {
        "Inf" => f64::INFINITY,
        "-Inf" => f64::NEG_INFINITY,
        other => other
            .parse()
            .unwrap_or_else(|_| panic!("not a number: {other}")),
    }
}

#[test]
fn center_and_standardize_agree_with_scale() {
    let reference = r_reference();
    for (at, case) in reference["scale"].as_array().unwrap().iter().enumerate() {
        let items = strings(&case["items"]);
        let list = format!("[{}]", items.join(", "));
        for (name, key) in [("center", "centered"), ("standardize", "standardized")] {
            let expected = strings(&case[key]);
            let r_values = format!("[{}]", expected.join(", "));
            // Row by row inside a frame: NA against NA agrees, a value within 1e-12 relative
            // agrees; `all` over the rows gives one Bool. A list of only NA has no type, so
            // that case asks whether every row is missing.
            let script = if expected.iter().all(|e| e == "NA") {
                format!(
                    "let d = frame(x = {list})\nall(frame(v = {name}(d[\"x\"])).add(ok = is_missing(v))[\"ok\"])\n"
                )
            } else {
                format!(
                    "let d = frame(x = {list})\nlet f = frame(v = {name}(d[\"x\"]), e = {r_values})\nall(f.add(ok = (is_missing(v) && is_missing(e)) || abs(v - e) <= 1e-12 * abs(e))[\"ok\"])\n"
                )
            };
            let out = run(&script);
            assert_eq!(out.exit_code, 0, "{name}({list}):\n{}", out.output.stderr);
            assert_eq!(
                out.output.stdout, "true\n",
                "{name}({list}) against R's {r_values}:\n{}",
                out.output.stderr
            );
            // The validation record. The script above answers `true` and keeps no figure,
            // so the column is made again, each value printed in full and held to R's within
            // the same relative 1e-12, with the deviation measured; `NA` where R has `NA`.
            let out = run(&format!(
                "let d = frame(x = {list})\nlet f = frame(v = {name}(d[\"x\"]))\nfor i in 1..{} {{ print(to(f[\"v\"][i], Str)) }}\n",
                expected.len()
            ));
            assert_eq!(out.exit_code, 0, "{name}({list}):\n{}", out.output.stderr);
            let lines: Vec<&str> = out.output.stdout.lines().collect();
            assert_eq!(lines.len(), expected.len(), "{name}({list})");
            let dataset = format!("vector {} of length {}", at + 1, items.len());
            let check = zeff_validation::check(name, "r/scale.json", &dataset);
            for (row, (line, want)) in lines.iter().zip(&expected).enumerate() {
                let what = format!("row {}", row + 1);
                match want.as_str() {
                    "NA" => check.same(&what, *line, "NA"),
                    want => check.close(&what, in_full(line), in_full(want), 1e-12, 0.0),
                }
            }
        }
    }
}

#[test]
fn between_agrees_with_its_definition_in_r() {
    let reference = r_reference();
    for (at, case) in reference["between"].as_array().unwrap().iter().enumerate() {
        let items = strings(&case["items"]);
        let list = format!("[{}]", items.join(", "));
        let (low, high) = (
            case["low"].as_str().unwrap(),
            case["high"].as_str().unwrap(),
        );
        let out = run(&format!(
            "let d = frame(x = {list})\nbetween(d[\"x\"], {low}, {high})\n"
        ));
        assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
        let spread = zeff_testkit::spread(&out.output.stdout);
        let lines: Vec<&str> = spread.iter().skip(1).map(String::as_str).collect();
        assert_eq!(
            lines,
            strings(&case["inside"]),
            "between({list}, {low}, {high})"
        );
        // The validation record: the answer of every row is R's, exactly.
        zeff_validation::check("between", "r/scale.json", &format!("case {}", at + 1)).same(
            &format!("between({list}, {low}, {high}), row by row"),
            lines.join(", ").as_str(),
            strings(&case["inside"]).join(", ").as_str(),
        );
    }
}

/// The values a script prints, one to a line, with its exit code and its messages.
fn printed(script: &str) -> (i32, Vec<String>, String) {
    let out = run(script);
    (
        out.exit_code,
        zeff_testkit::spread(&out.output.stdout),
        out.output.stderr,
    )
}

/// What the three functions do at the edges, each asserted and entered in the validation
/// record: one row, no variation, every value missing, an empty frame, a text variable, and
/// for `between` a missing value, a missing bound and bounds the wrong way round.
#[test]
fn the_edge_cases_of_center_standardize_and_between() {
    let center = zeff_validation::check("center", "r/scale.json", "edge cases");
    let standardize = zeff_validation::check("standardize", "r/scale.json", "edge cases");
    let between = zeff_validation::check("between", "r/scale.json", "edge cases");

    // One row: its distance from its own mean is 0, and it has no sd to be divided by.
    let (code, lines, stderr) = printed(
        "let q = frame(x = [2.5]).add(c = center(x), s = standardize(x))\nprint(q[\"c\"][1])\nprint(q[\"s\"][1])\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(lines, ["0", "NA"]);
    assert!(
        stderr.contains("warning[W0205]: sd needs at least two values"),
        "{stderr}"
    );
    center.edge("one row", "0");
    standardize.edge("one row", "NA with W0205: sd needs at least two values");

    // No variation: every distance is 0, and 0 over an sd of 0 is no number.
    let (code, lines, stderr) = printed(
        "let q = frame(x = [2, 2, 2]).add(c = center(x), s = standardize(x))\nfor i in 1..3 { print(q[\"c\"][i]) }\nfor i in 1..3 { print(q[\"s\"][i]) }\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(lines, ["0", "0", "0", "NA", "NA", "NA"]);
    assert!(
        stderr.contains("warning[W0205]: 0 / 0 gave NA in 3 rows"),
        "{stderr}"
    );
    center.edge("no variation", "0 in every row");
    standardize.edge("no variation", "NA in every row, with W0205: 0 / 0");

    // Every value missing: nothing to centre on.
    let (code, lines, stderr) = printed(
        "let q = frame(x = [NA, NA, 1.5]).where(is_missing(x)).add(c = center(x), s = standardize(x))\nprint(q[\"c\"][1])\nprint(q[\"s\"][2])\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(lines, ["NA", "NA"]);
    assert_eq!(
        stderr
            .matches("warning[W0201]: all 2 rows have NA in x: the result is NA")
            .count(),
        2,
        "{stderr}"
    );
    center.edge("every value missing", "NA with W0201: all 2 rows have NA");
    standardize.edge("every value missing", "NA with W0201: all 2 rows have NA");

    // An empty frame: columns of no rows.
    let (code, lines, stderr) = printed(
        "let q = frame(x = [1.5, 2.5]).where(x > 9).add(c = center(x), s = standardize(x), b = between(x, 0, 1))\nprint(q.n_rows())\nprint(type_of(q[\"c\"]))\nprint(type_of(q[\"s\"]))\nprint(type_of(q[\"b\"]))\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        lines,
        ["0", "Column<Float>", "Column<Float>", "Column<Bool>"]
    );
    center.edge("an empty frame", "a Float column of no rows");
    standardize.edge("an empty frame", "a Float column of no rows");
    between.edge("an empty frame", "a Bool column of no rows");

    // A missing value is neither inside nor outside. Against a missing bound a value the
    // other bound already shuts out is outside, and any other is not known. Bounds the wrong
    // way round hold nothing; a value on both bounds is inside.
    let (code, lines, stderr) = printed(
        "let q = frame(x = [1, 5, NA, 10]).add(wrong = between(x, 5, 1), on = between(x, 5, 5), no_bound = between(x, NA, 5))\nfor i in 1..4 { print(q[\"wrong\"][i]) }\nfor i in 1..4 { print(q[\"on\"][i]) }\nfor i in 1..4 { print(q[\"no_bound\"][i]) }\n",
    );
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(lines[..4], ["false", "false", "NA", "false"]);
    assert_eq!(lines[4..8], ["false", "true", "NA", "false"]);
    assert_eq!(lines[8..], ["NA", "NA", "NA", "false"]);
    between.edge("a missing value", "NA, and no warning");
    between.edge(
        "a missing bound",
        "false for a value the other bound shuts out, NA for the rest, and no warning",
    );
    between.edge("the low bound above the high one", "false for every value");
    between.edge("the two bounds equal", "true for the value on them");

    // A text variable is refused by each.
    for (function, check) in [
        ("center", &center),
        ("standardize", &standardize),
        ("between", &between),
    ] {
        let call = if function == "between" {
            "between(x, 0, 1)".to_string()
        } else {
            format!("{function}(x)")
        };
        let (code, _, stderr) = printed(&format!("frame(x = [\"a\", \"b\"]).add(c = {call})\n"));
        assert_eq!(code, 1, "{stderr}");
        assert!(
            stderr.contains(&format!(
                "error[Z0401]: `x` of `{function}` must be a Column<Float>, but this is a Column<Str>"
            )),
            "{stderr}"
        );
        check.edge("a text variable", "refused, Z0401: must be a Column<Float>");
    }
}
