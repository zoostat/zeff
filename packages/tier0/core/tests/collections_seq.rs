//! `seq`, `any` and `all` against R (testing handbook, section 1.1; release 0.5.0, step 13):
//! R's `seq(from, to, by)` to the bit over a grid of fractional steps and ends from 1e7 to 1e12,
//! and R's `any` and `all` with `NA`, from `tests/reference/r/collections_seq.R`. The values of
//! `seq` are read back from 17 significant digits as the exact doubles R made.
//!
//! Where Zeff departs from R, the test names it: `seq(5, 1)` is an error here (the catalogue's
//! default step is 1; R counts down by itself) and a zero step is always an error.

use serde_json::Value as Json;
use zeff_core::collections::{SeqError, seq_floats, seq_ints};
use zeff_testkit::{root, run};

fn r_reference() -> Json {
    let path = root().join("tests/reference/r/collections_seq.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

fn number(value: &Json) -> f64 {
    value.as_str().unwrap().parse().unwrap()
}

/// The file R's answers were written to.
const REFERENCE: &str = "r/collections_seq.json";

/// The dataset a case of `seq` is entered under in the validation record: the cases are
/// forty-six, in three kinds, and the record names the kinds.
fn kind_of(from: f64, to: f64, by: f64) -> &'static str {
    if from.abs().max(to.abs()) >= 1e7 {
        "ends from 1e7 to 1e12, by halves and by fractions of the end"
    } else if by.fract() == 0.0 {
        "whole steps between small ends"
    } else {
        "fractional steps between small ends"
    }
}

#[test]
fn seq_agrees_with_r_to_the_bit() {
    let reference = r_reference();
    let mut checked = 0;
    // The values compared in each kind of case, for the validation record.
    let mut compared: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for case in reference["seq"].as_array().unwrap() {
        let (from, to, by) = (
            number(&case["from"]),
            number(&case["to"]),
            number(&case["by"]),
        );
        let expected: Vec<f64> = case["values"]
            .as_array()
            .unwrap()
            .iter()
            .map(number)
            .collect();
        assert_eq!(expected.len() as u64, case["n"].as_u64().unwrap());
        let found = seq_floats(from, to, by)
            .unwrap_or_else(|e| panic!("seq({from}, {to}, {by}) failed: {e:?}"));
        assert_eq!(
            found.len(),
            expected.len(),
            "seq({from:e}, {to:e}, {by:e}) has {} values; R has {}",
            found.len(),
            expected.len()
        );
        for (i, (f, e)) in found.iter().zip(&expected).enumerate() {
            assert_eq!(
                f.to_bits(),
                e.to_bits(),
                "seq({from:e}, {to:e}, {by:e})[{}]: {f:e} against R's {e:e}",
                i + 1
            );
        }
        checked += 1;
        *compared.entry(kind_of(from, to, by)).or_default() += found.len();
        // The boundaries among R's cases, each just compared to the bit.
        let edge = zeff_validation::check("seq", REFERENCE, "edge cases");
        if from == to {
            edge.edge("the start is the end (1 to 1)", "the one value, as in R");
        }
        if by < 0.0 && from == 10.0 {
            edge.edge(
                "a negative step from 10 down to 0",
                "the values counting down, as in R",
            );
        }
        if (from, to, by) == (0.0, 1.0, 0.7) {
            edge.edge(
                "a step that does not land on the end (0 to 1 by 0.7)",
                "the values up to the last one below the end, as in R",
            );
        }
    }
    assert!(checked >= 40, "{checked} cases");
    for (kind, values) in compared {
        zeff_validation::check("seq", REFERENCE, kind)
            .agreed("every value of every case, to the bit", values);
    }
}

#[test]
fn any_and_all_agree_with_r_on_the_truth_table() {
    let reference = r_reference();
    for case in reference["logic"].as_array().unwrap() {
        let items: Vec<&str> = case["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        let list = format!("[{}]", items.join(", "));
        // An empty list has no type of its own; it is checked where a parameter types it.
        let out = run(&format!("any({list})\nall({list})\n"));
        assert_eq!(out.exit_code, 0, "{list}\n{}", out.output.stderr);
        let lines: Vec<&str> = out.output.stdout.lines().collect();
        assert_eq!(lines[0], case["any"].as_str().unwrap(), "any({list})");
        assert_eq!(lines[1], case["all"].as_str().unwrap(), "all({list})");
        // For the validation record: the answer of R's `any` and `all` on the list, and what
        // the list shows of a boundary.
        let dataset = format!("the list {list}");
        for (function, line) in [("any", lines[0]), ("all", lines[1])] {
            zeff_validation::check(function, REFERENCE, &dataset).agreed("the answer", 1);
            let edge = zeff_validation::check(function, REFERENCE, "edge cases");
            let outcome = format!("{line}, as in R");
            if items.is_empty() {
                edge.edge("an empty list", &outcome);
            } else if items.iter().all(|item| *item == "NA") {
                edge.edge("a list of NA only", &outcome);
            } else if items.contains(&"NA") {
                edge.edge(&format!("NA among the values of {list}"), &outcome);
            }
        }
    }
}

#[test]
fn where_zeff_departs_from_r_it_says_so() {
    // R counts down by itself; Zeff's default step is 1, so the same call is an error.
    assert_eq!(seq_floats(5.0, 1.0, 1.0), Err(SeqError::WrongSign));
    assert_eq!(seq_ints(5, 1, 1), Err(SeqError::WrongSign));
    assert_eq!(seq_ints(5, 1, -1), Ok(vec![5, 4, 3, 2, 1]));
    // R returns `from` for seq(1, 1, by = 0); Zeff refuses a zero step whatever the range.
    assert_eq!(seq_floats(1.0, 1.0, 0.0), Err(SeqError::ZeroStep));
    assert_eq!(seq_ints(1, 1, 0), Err(SeqError::ZeroStep));
    // What a script is told at the two departures, by the exit code, the code and the reason.
    for (case, script, phrase) in [
        (
            "an end below the start with the step left at 1 (5 to 1), where R counts down",
            "seq(5, 1)\n",
            "`seq` cannot reach `to` with this `step`",
        ),
        (
            "a step of nought (1 to 5)",
            "seq(1, 5, step: 0)\n",
            "`step` of `seq` cannot be 0",
        ),
        (
            "a step of nought where the start is the end, where R gives the start",
            "seq(1, 1, step: 0)\n",
            "`step` of `seq` cannot be 0",
        ),
    ] {
        let out = run(script);
        let stderr = &out.output.stderr;
        assert_eq!(out.exit_code, 1, "{script}\n{stderr}");
        assert!(stderr.contains("error[Z0418]"), "{script}\n{stderr}");
        assert!(stderr.contains(phrase), "{script}\n{stderr}");
        zeff_validation::check("seq", REFERENCE, "edge cases")
            .edge(case, &format!("refused, Z0418: {phrase}"));
    }
    // And the same call with the step that counts down gives R's values.
    let out = run("seq(5, 1, step: -1)\n");
    assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
    assert_eq!(out.output.stdout, "[5, 4, 3, 2, 1]\n");
}

/// What `any` and `all` are told of a list that holds no Bool, by the exit code, the code and
/// the reason.
#[test]
fn any_and_all_refuse_a_list_of_numbers() {
    for function in ["any", "all"] {
        let script = format!("{function}([1, 2])\n");
        let out = run(&script);
        let stderr = &out.output.stderr;
        let phrase = format!("`list` of `{function}` must be a List<Bool> or Column<Bool>");
        assert_eq!(out.exit_code, 1, "{script}\n{stderr}");
        assert!(stderr.contains("error[Z0401]"), "{script}\n{stderr}");
        assert!(stderr.contains(&phrase), "{script}\n{stderr}");
        zeff_validation::check(function, REFERENCE, "edge cases").edge(
            "a list of numbers, which R would read as true and false",
            &format!("refused, Z0401: {phrase}"),
        );
    }
}
