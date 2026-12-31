//! `drop_missing` against R (testing handbook, section 1.1; release 0.5.0, step 18): the rows
//! `na.omit` keeps on the subset of variables, by `complete.cases`, on the frames of
//! `tests/reference/r/drop_missing.R`, exact: the ids kept, in order, and the count dropped.
//!
//! Each comparison and each boundary asserted is entered in the validation record as it is
//! asserted (release 0.10.0, step 45). The reference file gives its frames no names: a frame is
//! entered by its rows and the missing values it holds.

use serde_json::Value as Json;
use zeff_testkit::{root, run};

/// The reference file of this file, as the validation record names it.
const REFERENCE: &str = "r/drop_missing.json";

fn r_reference() -> Json {
    let path = root().join("tests/reference/r/drop_missing.json");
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

#[test]
fn the_rows_kept_agree_with_na_omit_on_the_subset() {
    let reference = r_reference();
    for case in reference["cases"].as_array().unwrap() {
        // A column of only NA has no type of its own in a frame literal: it is added afterwards
        // as a Float column of NA computed from `id`.
        let mut typed: Vec<String> = Vec::new();
        let mut all_na: Vec<String> = Vec::new();
        let (mut rows, mut missing) = (0, 0);
        for c in case["columns"].as_array().unwrap() {
            let name = c["name"].as_str().unwrap();
            let values = strings(&c["values"]);
            rows = values.len();
            missing += values.iter().filter(|v| *v == "NA").count();
            if values.iter().all(|v| v == "NA") {
                all_na.push(format!("{name} = to(NA, Float) * id"));
            } else {
                typed.push(format!("{name} = [{}]", values.join(", ")));
            }
        }
        let added = if all_na.is_empty() {
            String::new()
        } else {
            format!(".add({})", all_na.join(", "))
        };
        let columns = typed;
        let vars = strings(&case["vars"]).join(", ");
        let script = format!(
            "let d = frame({}){added}\nlet k = d.drop_missing([{vars}])\nk.n_rows()\nk[\"id\"]\n",
            columns.join(", ")
        );
        let out = run(&script);
        assert_eq!(out.exit_code, 0, "{script}\n{}", out.output.stderr);
        let ids: Vec<i64> = case["kept_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_i64().unwrap())
            .collect();
        let spread = zeff_testkit::spread(&out.output.stdout);
        let mut lines = spread.iter().map(String::as_str);
        assert_eq!(
            lines.next(),
            Some(ids.len().to_string().as_str()),
            "{script}"
        );
        let found: Vec<i64> = lines.skip(1).filter_map(|l| l.parse().ok()).collect();
        assert_eq!(found, ids, "{script}");
        let dataset = format!("a frame of {rows} rows with {missing} missing values");
        let record = zeff_validation::check("drop_missing", REFERENCE, &dataset);
        record.agreed(
            &format!("drop_missing([{vars}]): the rows kept, and their ids in order"),
            2,
        );
        let dropped = case["dropped"].as_u64().unwrap();
        if dropped > 0 {
            assert!(
                out.output.stderr.contains(&format!("{dropped} row")),
                "{script}\n{}",
                out.output.stderr
            );
            record.agreed(
                &format!("drop_missing([{vars}]): the rows dropped, in the note"),
                1,
            );
        }
        // The two ends, as R's `na.omit` has them: every row dropped, and none.
        let edge = zeff_validation::check("drop_missing", REFERENCE, "edge cases");
        if ids.is_empty() {
            edge.edge(
                &format!("every row has NA in a variable named ([{vars}] on {dataset})"),
                "a frame of no rows, and the note counts every row",
            );
        }
        if dropped == 0 {
            edge.edge(
                &format!("no row has NA in the variables named ([{vars}] on {dataset})"),
                "every row is kept, in its order",
            );
        }
    }
}

/// The plain boundaries, each asserted by its code and its reason, or by what it gives, and
/// entered in the validation record as an edge case.
#[test]
fn the_boundaries_say_their_code_and_their_reason() {
    let edge = zeff_validation::check("drop_missing", REFERENCE, "edge cases");
    for (case, script, code, phrase) in [
        (
            "a variable that is not there",
            "frame(x = [1, NA], id = [1, 2]).drop_missing(nope)",
            "Z0101",
            "no variable `nope` in",
        ),
        (
            "a name that differs only in case",
            "frame(x = [1, NA], id = [1, 2]).drop_missing([x, X])",
            "Z0102",
            "Names are case-sensitive",
        ),
        (
            "no variable named",
            "frame(x = [1, NA], id = [1, 2]).drop_missing()",
            "Z0406",
            "`drop_missing` needs `vars`",
        ),
    ] {
        let out = run(&format!("{script}\n"));
        let stderr = &out.output.stderr;
        assert_eq!(out.exit_code, 1, "{script}\n{stderr}");
        assert!(
            stderr.contains(&format!("error[{code}]")),
            "{script}\n{stderr}"
        );
        assert!(stderr.contains(phrase), "{script}\n{stderr}");
        edge.edge(case, &format!("refused, {code}: {phrase}"));
    }

    // Nothing to drop, and a frame of no rows: each says so in a note.
    let out = run(
        "let d = frame(x = [1, 2], id = [1, 2])\nd.drop_missing(x).n_rows()\nd.head(0).drop_missing(x).n_rows()\n",
    );
    assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
    assert_eq!(out.output.stdout, "2\n0\n");
    assert_eq!(
        out.output.statements[1].stderr,
        "note: no row had NA in x (line 2)\n"
    );
    assert!(
        out.output.statements[2]
            .stderr
            .contains("note: no row kept: the result is empty"),
        "{}",
        out.output.stderr
    );
    edge.edge(
        "no row has NA in the variable",
        "every row is kept, and a note says no row had NA",
    );
    edge.edge(
        "a frame of no rows",
        "a frame of no rows, and a note that the result is empty",
    );
}
