//! `row` with `stat: mean` and `stat: sum` (`row_mean` and `row_sum` until release 0.8.0, step
//! 8k; the reference file keeps those names as its keys) against R (testing handbook, section 1.1; release 0.5.0, step 17):
//! `rowMeans(na.rm = TRUE)`, `rowSums(na.rm = TRUE)` and the `min_valid` rule written out, on the
//! matrices of `tests/reference/r/rows.R`, within a relative 1e-12. Where R gives 0 for a row
//! with no value, Zeff gives `NA`; the reference carries both and the test checks Zeff's.

use serde_json::Value as Json;
use zeff_testkit::{root, run};

fn r_reference() -> Json {
    let path = root().join("tests/reference/r/rows.json");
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

/// The largest magnitude among a case's values.
fn largest(case: &Json) -> f64 {
    case["columns"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|c| strings(&c["values"]))
        .filter_map(|s| s.parse::<f64>().ok())
        .fold(0.0, |m, x| m.max(x.abs()))
}

/// The frame of a case, as a script writes it, and its variable names.
fn frame_of(case: &Json) -> (String, Vec<String>) {
    let mut names = Vec::new();
    let columns: Vec<String> = case["columns"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            let name = c["name"].as_str().unwrap().to_string();
            let values = strings(&c["values"]).join(", ");
            names.push(name.clone());
            format!("{name} = [{values}]")
        })
        .collect();
    (format!("frame({})", columns.join(", ")), names)
}

/// Whether a computed column agrees with R's values row by row: `NA` against `NA`, or within
/// 1e-12 of `scale`; one Bool. The scale is the largest magnitude among the row's inputs and the
/// result: on a row whose values cancel (1e12 against -1e12 leaving 1e7) the kernel's corrected
/// mean carries the rounding of the largest input, not of the result, as `docs/decisions.md`
/// records at step 17, and R's long-double accumulation does not.
fn agrees(frame: &str, definition: &str, expected: &[String], scale: f64) -> bool {
    let (r_values, all_na) = (
        format!("[{}]", expected.join(", ")),
        expected.iter().all(|e| e == "NA"),
    );
    let script = if all_na {
        format!("all({frame}.add(v = {definition}).add(ok = is_missing(v))[\"ok\"])\n")
    } else {
        format!(
            "let f = {frame}.add(v = {definition})\nall(frame(v = f[\"v\"], e = {r_values}).add(ok = (is_missing(v) && is_missing(e)) || abs(v - e) <= 1e-12 * ({scale:?} + abs(e)))[\"ok\"])\n"
        )
    };
    let out = run(&script);
    assert_eq!(out.exit_code, 0, "{script}\n{}", out.output.stderr);
    out.output.stdout == "true\n"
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

/// The validation record. `agrees` answers one Bool and keeps no figure, so the column is
/// made again, each value printed in full and held to R's by the same rule, within 1e-12 of
/// the value and of `scale`, with the deviation measured; `NA` where the reference has `NA`.
fn record(dataset: &str, frame: &str, definition: &str, expected: &[String], scale: f64) {
    let out = run(&format!(
        "let f = {frame}.add(v = {definition})\nfor i in 1..{} {{ print(to(f[\"v\"][i], Str)) }}\n",
        expected.len()
    ));
    assert_eq!(
        out.exit_code, 0,
        "{definition} on {frame}\n{}",
        out.output.stderr
    );
    let lines: Vec<&str> = out.output.stdout.lines().collect();
    assert_eq!(lines.len(), expected.len(), "{definition} on {frame}");
    let check = zeff_validation::check("row", "r/rows.json", dataset);
    for (row, (line, want)) in lines.iter().zip(expected).enumerate() {
        let what = format!("{definition}, row {}", row + 1);
        match want.as_str() {
            "NA" => check.same(&what, *line, "NA"),
            want => check.close(&what, in_full(line), in_full(want), 1e-12, 1e-12 * scale),
        }
    }
}

#[test]
fn row_sum_agrees_with_rowsums_and_names_the_departure() {
    let reference = r_reference();
    for (at, case) in reference["cases"].as_array().unwrap().iter().enumerate() {
        let (frame, names) = frame_of(case);
        let vars = format!("[{}]", names.join(", "));
        assert!(
            agrees(
                &frame,
                &format!("row({vars}, stat: sum)"),
                &strings(&case["row_sum"]),
                largest(case)
            ),
            "row_sum on {frame}"
        );
        let dataset = format!("matrix {}", at + 1);
        record(
            &dataset,
            &frame,
            &format!("row({vars}, stat: sum)"),
            &strings(&case["row_sum"]),
            largest(case),
        );
        // R's rowSums(na.rm = TRUE) of a row with no value is 0; Zeff's is NA, so the two
        // differ exactly where R's reference holds a 0 that Zeff's holds as NA.
        let r = strings(&case["row_sum_r"]);
        let z = strings(&case["row_sum"]);
        for (a, b) in r.iter().zip(&z) {
            assert!(a == b || (a == "0" && b == "NA"), "{a} against {b}");
        }
        if r != z {
            zeff_validation::check("row", "r/rows.json", &dataset).edge(
                "a row with no value, `stat: sum`",
                "NA, where R's rowSums(na.rm = TRUE) gives 0",
            );
        }
    }
}

#[test]
fn row_mean_agrees_with_rowmeans_and_the_min_valid_rule() {
    let reference = r_reference();
    for (at, case) in reference["cases"].as_array().unwrap().iter().enumerate() {
        let (frame, names) = frame_of(case);
        let vars = format!("[{}]", names.join(", "));
        assert!(
            agrees(
                &frame,
                &format!("row({vars}, stat: mean)"),
                &strings(&case["row_mean"]),
                largest(case)
            ),
            "row_mean on {frame}"
        );
        let dataset = format!("matrix {}", at + 1);
        record(
            &dataset,
            &frame,
            &format!("row({vars}, stat: mean)"),
            &strings(&case["row_mean"]),
            largest(case),
        );
        for rule in case["row_mean_min"].as_array().unwrap() {
            let k = rule["min_valid"].as_i64().unwrap();
            assert!(
                agrees(
                    &frame,
                    &format!("row({vars}, stat: mean, min_valid: {k})"),
                    &strings(&rule["values"]),
                    largest(case)
                ),
                "row_mean with min_valid: {k} on {frame}"
            );
            record(
                &dataset,
                &frame,
                &format!("row({vars}, stat: mean, min_valid: {k})"),
                &strings(&rule["values"]),
                largest(case),
            );
        }
    }
}

/// What the mean and the sum of a row do at the edges, each asserted and entered in the
/// validation record: a row with no value, one variable, too few values for `min_valid:`,
/// an empty frame and a text variable. The count of missing values has its own in
/// `row_n_missing.rs`.
#[test]
fn the_edge_cases_of_the_mean_and_the_sum_of_a_row() {
    let check = zeff_validation::check("row", "r/rows.json", "edge cases");
    let script = "let q = frame(a = [1.5, NA], b = [2.5, NA]).add(m = row([a, b], stat: mean), s = row([a, b], stat: sum), one = row(a, stat: mean), two = row([a, b], stat: mean, min_valid: 2))\nprint(q[\"m\"][1])\nprint(q[\"m\"][2])\nprint(q[\"s\"][2])\nprint(q[\"one\"][1])\nprint(q[\"one\"][2])\n";
    let out = run(script);
    assert_eq!(
        (out.exit_code, out.output.stderr.as_str()),
        (0, ""),
        "{script}"
    );
    assert_eq!(
        out.output.stdout.lines().collect::<Vec<_>>(),
        ["2", "NA", "NA", "1.5", "NA"]
    );
    check.edge(
        "every value of the row missing",
        "NA for the mean and for the sum, and no warning",
    );
    check.edge("one variable", "the value itself, NA where it is missing");
    let out = run(
        "let q = frame(a = [1.5, NA], b = [2.5, 4]).add(m = row([a, b], stat: mean, min_valid: 2))\nprint(q[\"m\"][1])\nprint(q[\"m\"][2])\n",
    );
    assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
    assert_eq!(out.output.stdout, "2\nNA\n");
    check.edge(
        "fewer values in the row than `min_valid:` asks",
        "NA for that row",
    );
    let out = run(
        "let q = frame(a = [1.5, 2.5], b = [2, 4]).where(a > 99).add(m = row([a, b], stat: mean))\nprint(q.n_rows())\nprint(type_of(q[\"m\"]))\n",
    );
    assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
    assert_eq!(out.output.stdout, "0\nColumn<Float>\n");
    check.edge("an empty frame", "a Float column of no rows");
    let out = run("frame(a = [1.5, NA], b = [\"x\", NA]).add(g = row([a, b], stat: mean))\n");
    assert_eq!(out.exit_code, 1, "{}", out.output.stderr);
    assert!(
        out.output.stderr.contains(
            "error[Z0401]: `row` with `stat: mean` or `stat: sum` takes Int and Float variables, but `b` is a Str"
        ),
        "{}",
        out.output.stderr
    );
    check.edge(
        "a text variable, with `stat: mean` or `stat: sum`",
        "refused, Z0401: takes Int and Float variables",
    );
}
