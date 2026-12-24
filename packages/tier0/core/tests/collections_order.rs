//! The order functions against R (testing handbook, section 1.1; release 0.5.0, step 12):
//! `unique`, `sort(na.last = TRUE)` both ways, `%in%`, `names` and `identical` on the lists and
//! strings of `tests/reference/r/collections_order.R`, exact. R's `%in%`, `unique` and
//! `identical` treat `NA` as one value, as Zeff's identity relation does, and `identical(-0, 0)`
//! is `TRUE` in both; R's `sort` drops `NA` unless `na.last` is set, so the reference sets it.

use serde_json::Value as Json;
use zeff_testkit::{root, run};

fn r_reference() -> Json {
    let path = root().join("tests/reference/r/collections_order.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

/// The lines a script prints, with no message, a printed list spread into its items one to a
/// line (`zeff_testkit::spread`), since what is compared is the values and not the layout.
fn printed(script: &str) -> Vec<String> {
    let out = run(script);
    assert_eq!(out.exit_code, 0, "{script}\n{}", out.output.stderr);
    assert_eq!(out.output.stderr, "", "{script}");
    zeff_testkit::spread(&out.output.stdout)
}

fn strings(value: &Json) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect()
}

/// Two printed numbers or `NA`s are the same value; R writes 15 digits and Zeff six.
fn same(a: &str, b: &str) -> bool {
    match (a.parse::<f64>(), b.parse::<f64>()) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

fn assert_same_lines(found: &[String], expected: &[String], what: &str) {
    assert_eq!(
        found.len(),
        expected.len(),
        "{what}: {found:?} against {expected:?}"
    );
    for (f, e) in found.iter().zip(expected) {
        assert!(same(f, e), "{what}: {f} against {e}");
    }
}

/// A number as R wrote it, as a Zeff literal (`-0` as `-0.0` so that it stays a Float).
fn literal(items: &[String]) -> String {
    let written: Vec<String> = items
        .iter()
        .map(|s| {
            if s == "-0" {
                "-0.0".to_string()
            } else {
                s.clone()
            }
        })
        .collect();
    format!("[{}]", written.join(", "))
}

/// The file R's answers were written to.
const REFERENCE: &str = "r/collections_order.json";

/// An entry of the validation record: a function of this file, against R, on a dataset.
fn record(function: &str, dataset: &str) -> zeff_validation::Check {
    zeff_validation::check(function, REFERENCE, dataset)
}

#[test]
fn numeric_lists_agree_with_r() {
    let reference = r_reference();
    let probes = strings(&reference["probes"]);
    for case in reference["lists"].as_array().unwrap() {
        let items = strings(&case["items"]);
        let list = literal(&items);
        if list == "[]" {
            // An empty list alone has no type; its functions are tested on `[]` directly.
            let lines = printed("unique([])\nsorted([])\n");
            assert_eq!(lines, vec!["[]", "[]"]);
            assert_eq!(strings(&case["unique"]), Vec::<String>::new());
            assert_eq!(strings(&case["sorted"]), Vec::<String>::new());
            record("unique", "edge cases").edge("an empty list", "an empty list, as in R");
            record("sorted", "edge cases").edge("an empty list", "an empty list, as in R");
            continue;
        }
        // For the validation record: each answer of R's is entered under the function that
        // gave it, on the list as the reference file writes it.
        let dataset = format!("the list {list}");
        let record = |function: &str| record(function, &dataset);
        let lines = printed(&format!("unique({list})\n"));
        assert_same_lines(
            &lines,
            &strings(&case["unique"]),
            &format!("unique of {list}"),
        );
        record("unique").agreed("the values kept, in the order they first appear", 1);
        let lines = printed(&format!("sorted({list})\n"));
        assert_same_lines(&lines, &strings(&case["sorted"]), &format!("sorted {list}"));
        record("sorted").agreed("ascending, item for item", 1);
        let lines = printed(&format!("sorted({list}, desc: true)\n"));
        assert_same_lines(
            &lines,
            &strings(&case["sorted_desc"]),
            &format!("sorted desc {list}"),
        );
        record("sorted").agreed("descending with `desc: true`, item for item", 1);
        let script: String = probes
            .iter()
            .map(|p| format!("is_in({}, {list})\n", if p == "-0" { "-0.0" } else { p }))
            .collect();
        let lines = printed(&script);
        assert_eq!(lines, strings(&case["is_in"]), "is_in on {list}");
        record("is_in").agreed(
            &format!("whether each of {} is in the list", probes.join(", ")),
            probes.len(),
        );
        let lines = printed(&format!("equal({list}, {list})\n"));
        assert_eq!(lines, vec![case["identical_self"].to_string()], "{list}");
        record("equal").agreed("the list against itself", 1);
        // What the functions do with `NA` and with the two noughts, each just compared with R.
        let edge = |function: &str| zeff_validation::check(function, REFERENCE, "edge cases");
        if items.iter().all(|item| item == "NA") {
            edge("unique").edge("a list of NA only", "one NA, as in R");
            edge("sorted").edge("a list of NA only", "the list as it was, as in R");
            edge("is_in").edge(
                "NA asked of a list of NA only",
                "true, and false of every number, as R's %in%",
            );
            edge("equal").edge("a list of NA only against itself", "true, as R's identical");
        } else if items.iter().any(|item| item == "NA") {
            edge("unique").edge(
                "NA twice among the values",
                "NA is one value, kept once, as in R",
            );
            edge("sorted").edge(
                "NA among the values",
                "NA last, ascending and descending, as R's sort(na.last = TRUE)",
            );
            edge("is_in").edge("NA asked of a list that holds NA", "true, as R's %in%");
        }
        if items.iter().any(|item| item == "-0") {
            edge("unique").edge("-0 and 0 among the values", "one value, as in R");
            edge("is_in").edge("0 asked of a list that holds -0", "true, as R's %in%");
        }
        if items.len() == 1 {
            edge("unique").edge("a list of one item", "the same list");
            edge("sorted").edge("a list of one item", "the same list");
        }
    }
}

#[test]
fn string_lists_agree_with_r_in_code_point_order() {
    let reference = r_reference();
    for case in reference["strings"].as_array().unwrap() {
        let items = strings(&case["items"]);
        let list = format!(
            "[{}]",
            items
                .iter()
                .map(|s| format!(
                    "\"{}\"",
                    s.chars()
                        .map(|c| if c.is_ascii() {
                            c.to_string()
                        } else {
                            format!("\\u{{{:X}}}", c as u32)
                        })
                        .collect::<String>()
                ))
                .collect::<Vec<_>>()
                .join(", ")
        );
        // The dataset is the list as a reader writes it, not with its escapes.
        let dataset = format!("the texts {}", items.join(", "));
        assert_eq!(
            printed(&format!("unique({list})\n")),
            strings(&case["unique"]),
            "{list}"
        );
        record("unique", &dataset).agreed("the texts kept, in the order they first appear", 1);
        assert_eq!(
            printed(&format!("sorted({list})\n")),
            strings(&case["sorted"]),
            "{list}"
        );
        record("sorted", &dataset).agreed("ascending in code-point order, as R in the C locale", 1);
        assert_eq!(
            printed(&format!("sorted({list}, desc: true)\n")),
            strings(&case["sorted_desc"]),
            "{list}"
        );
        record("sorted", &dataset).agreed("descending with `desc: true`", 1);
    }
}

#[test]
fn record_keys_and_identical_pairs_agree_with_r() {
    let reference = r_reference();
    record("keys", "the record {mu, sd, share}").same(
        "the names of the fields, in the order written, as R's names",
        &printed("keys({mu: 0.0, sd: 1.0, share: 0.5})\n"),
        &strings(&reference["record_keys"]),
    );
    for pair in reference["identical_pairs"].as_array().unwrap() {
        let a = literal(&strings(&pair["a"]));
        let b = literal(&strings(&pair["b"]));
        assert_eq!(
            printed(&format!("equal({a}, {b})\n")),
            vec![pair["identical"].to_string()],
            "equal({a}, {b})"
        );
        record("equal", &format!("the lists {a} and {b}"))
            .agreed("whether the two are the same, as R's identical", 1);
        let edge = record("equal", "edge cases");
        let outcome = format!("{}, as R's identical", pair["identical"]);
        match (a.as_str(), b.as_str()) {
            ("[1, 2, NA]", "[1, 2, NA]") => {
                edge.edge("NA at the same place in both lists", &outcome)
            }
            ("[-0.0]", "[0]") => edge.edge("-0 against 0", &outcome),
            ("[1, 2]", "[2, 1]") => edge.edge("the same items in another order", &outcome),
            ("[1]", "[1, 1]") => edge.edge("lists of different lengths", &outcome),
            _ => {}
        }
    }
}

/// `keys` on what R's `names` has no like of, and at its boundaries: a mapping gives its keys
/// in the order written, whatever their type; an empty record has none; a list has no keys.
/// The outputs are those written here.
#[test]
fn keys_of_a_mapping_and_at_the_boundaries() {
    let stored = |dataset: &str| zeff_validation::check("keys", zeff_validation::STORED, dataset);
    stored("a mapping from numbers to text").same(
        "the keys, in the order written",
        &printed("keys([2 => \"b\", 1 => \"a\"])\n"),
        &vec!["2".to_string(), "1".to_string()],
    );
    stored("a mapping from text to numbers").same(
        "the keys, in the order written and not sorted",
        &printed("keys([\"b\" => 1, \"a\" => 2])\n"),
        &vec!["b".to_string(), "a".to_string()],
    );
    assert_eq!(printed("keys({})\n"), vec!["[]"]);
    stored("edge cases").edge("an empty record", "an empty list");
    for (case, script) in [
        ("a list, which has no keys", "keys([1, 2])\n"),
        ("a number", "keys(3)\n"),
    ] {
        let out = run(script);
        assert_eq!(out.exit_code, 1, "{script}\n{}", out.output.stderr);
        let phrase = "`record` of `keys` must be a Record or Mapping";
        assert!(
            out.output.stderr.contains("error[Z0401]") && out.output.stderr.contains(phrase),
            "{script}\n{}",
            out.output.stderr
        );
        stored("edge cases").edge(case, &format!("refused, Z0401: {phrase}"));
    }
}

/// The boundaries of `unique`, `sorted`, `is_in` and `equal` that R's vectors cannot show,
/// each asserted by its exit code, its code and its reason: a value that is no list, and a
/// value left out.
#[test]
fn the_boundaries_say_their_code_and_their_reason() {
    for (function, case, script, code, phrase) in [
        (
            "unique",
            "a number and no list",
            "unique(3)\n",
            "Z0401",
            "`list` of `unique` must be a List",
        ),
        (
            "sorted",
            "a number and no list",
            "sorted(3)\n",
            "Z0401",
            "`list` of `sorted` must be a List",
        ),
        (
            "is_in",
            "a number where the list is asked for",
            "is_in(3, 3)\n",
            "Z0401",
            "`list` of `is_in` must be a List",
        ),
        (
            "equal",
            "one value and nothing to compare it with",
            "equal([1, 2])\n",
            "Z0406",
            "`equal` needs `b`",
        ),
    ] {
        let out = run(script);
        let stderr = &out.output.stderr;
        assert_eq!(out.exit_code, 1, "{script}\n{stderr}");
        assert!(
            stderr.contains(&format!("error[{code}]")),
            "{script}\n{stderr}"
        );
        assert!(stderr.contains(phrase), "{script}\n{stderr}");
        record(function, "edge cases").edge(case, &format!("refused, {code}: {phrase}"));
    }
}
