//! `reliability` (release 0.10.0, step 10; catalogue row 315; question 6 of the release; open
//! decision #241, S1 and S2): the reference (`tests/reference/r/reliability.json`, R 4.6.0: the
//! formulas in base R and `psych::alpha` beside them, on the shipped survey and on small scales
//! typed into the script) through the package's kernels within a relative 1e-10 and through
//! scripts; the edge cases (two items, an item that does not vary, items that run against one
//! another, rows with missing items); the properties (the items in another order, an item
//! reversed twice, a change of an item's units under `standardize:`); and snapshots of every
//! form and every message. From release 0.11.0, step 54a (open decision #329): the items that
//! run against a scale are the ones `psych::alpha` names, on the block `keys` of the reference
//! file, with the cases that rule cannot settle worked by hand and its properties.

use proptest::prelude::*;
use serde_json::Value as Json;
use zeff_kernels::eigen::symmetric_eigen;
use zeff_kernels::matrix::Matrix;
use zeff_measure::reliability::{
    NOUGHT, Scale, against_the_scale, alpha_of, average_correlation, correlations, covariances,
    first_component, loadings_of, scale,
};
use zeff_testkit::{root, run};

fn reference() -> Json {
    let text = std::fs::read_to_string(root().join("tests/reference/r/reliability.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn number(v: &Json) -> f64 {
    match v {
        Json::String(s) if s == "NA" => f64::NAN,
        Json::String(s) => s.parse().unwrap(),
        Json::Number(n) => n.as_f64().unwrap(),
        other => panic!("not a number: {other:?}"),
    }
}

fn numbers(v: &Json) -> Vec<f64> {
    v.as_array().unwrap().iter().map(number).collect()
}

fn close(got: f64, want: f64, relative: f64) -> bool {
    (got.is_nan() && want.is_nan()) || (got - want).abs() <= relative * want.abs().max(1e-300)
}

/// The reference file, as the validation record names it.
const REFERENCE: &str = "r/reliability.json";

/// A check of `reliability` for the validation record, on the data a case of the reference
/// file runs on: the shipped survey for its three cases, and for a scale typed into the script
/// the name the file gives it.
fn record(case: &str) -> zeff_validation::Check {
    let dataset = if case.starts_with("engagement") {
        "engagement"
    } else {
        case
    };
    zeff_validation::check("reliability", REFERENCE, dataset)
}

/// The names of the items of a case, in the order of its figures.
fn names(case: &Json) -> Vec<&str> {
    case["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect()
}

/// One figure for each item against the reference's, each entered in the record under the
/// name of its item. A figure that neither side has (the alpha without an item, of two items)
/// agrees; at nought nothing is allowed, as before.
fn each(
    record: &zeff_validation::Check,
    what: &str,
    items: &[&str],
    got: &[f64],
    want: &[f64],
    relative: f64,
) {
    assert_eq!(got.len(), want.len(), "{what}");
    assert_eq!(got.len(), items.len(), "{what}");
    for ((item, got), want) in items.iter().zip(got).zip(want) {
        record.close(&format!("{what}, {item}"), *got, *want, relative, 0.0);
    }
}

/// The scales typed into the reference script, by the name of their case; the survey's cases
/// are read from the shipped file.
fn typed(name: &str) -> Option<Vec<(&'static str, Vec<f64>)>> {
    let five = vec![
        (
            "a",
            vec![4., 2., 5., 3., 4., 1., 5., 2., 3., 4., 2., 5., 3., 1., 4.],
        ),
        (
            "b",
            vec![5., 2., 4., 3., 4., 2., 5., 1., 3., 5., 2., 4., 2., 1., 3.],
        ),
        (
            "c",
            vec![4., 3., 5., 2., 5., 1., 4., 2., 4., 4., 1., 5., 3., 2., 4.],
        ),
        (
            "d",
            vec![3., 2., 4., 3., 3., 2., 5., 3., 2., 4., 3., 4., 3., 1., 5.],
        ),
        (
            "e",
            vec![5., 1., 4., 4., 4., 1., 3., 2., 3., 5., 2., 5., 4., 2., 3.],
        ),
    ];
    let against = vec![
        ("u", vec![1., 2., 3., 4., 5., 2., 4., 3., 5., 1.]),
        ("v", vec![5., 4., 3., 2., 1., 4., 3., 3., 1., 4.]),
        ("w", vec![2., 3., 3., 5., 4., 1., 4., 2., 5., 2.]),
    ];
    Some(match name {
        "five_items" => five,
        "two_items" => five.into_iter().take(2).collect(),
        "yes_or_no" => vec![
            (
                "q1",
                vec![
                    1., 0., 1., 1., 0., 1., 0., 1., 1., 0., 1., 1., 0., 0., 1., 1.,
                ],
            ),
            (
                "q2",
                vec![
                    1., 0., 1., 0., 0., 1., 0., 1., 1., 0., 1., 1., 0., 1., 1., 0.,
                ],
            ),
            (
                "q3",
                vec![
                    1., 1., 1., 1., 0., 1., 0., 0., 1., 0., 1., 0., 0., 0., 1., 1.,
                ],
            ),
            (
                "q4",
                vec![
                    0., 0., 1., 1., 0., 1., 1., 1., 1., 0., 0., 1., 0., 0., 1., 1.,
                ],
            ),
        ],
        "against" | "against_reversed" => against,
        "with_gaps" => {
            // Rows 2 and 9 lack `b` and row 13 lacks `e`: twelve rows are left.
            let keep = |values: &[f64]| -> Vec<f64> {
                values
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| ![1, 8, 12].contains(i))
                    .map(|(_, v)| *v)
                    .collect()
            };
            five.iter().map(|(name, v)| (*name, keep(v))).collect()
        }
        _ => return None,
    })
}

/// The six items of the shipped survey over the rows that have them all.
fn survey() -> Vec<(&'static str, Vec<f64>)> {
    let text = std::fs::read_to_string(root().join("packages/tier1/datasets/data/engagement.csv"))
        .unwrap();
    let mut items: Vec<Vec<f64>> = vec![Vec::new(); 6];
    for line in text.lines().skip(1) {
        let cells: Vec<&str> = line.split(',').collect();
        let answers: Vec<Option<f64>> = cells[1..7].iter().map(|c| c.parse().ok()).collect();
        if answers.iter().all(Option::is_some) {
            for (item, answer) in items.iter_mut().zip(answers) {
                item.push(answer.unwrap());
            }
        }
    }
    ["eng1", "eng2", "eng3", "eng4", "eng5", "eng6"]
        .into_iter()
        .zip(items)
        .collect()
}

/// Compares the figures of a scale with a case of the reference, computed there from the
/// formulas, and enters each in the validation record: `form` says whether the items are as
/// scored or standardized.
fn check(name: &str, form: &str, items: &[&str], got: &Scale, wanted: &Json) {
    let record = record(name);
    let said = format!("{name}, {form}");
    record.close(
        &format!("{said}: alpha"),
        got.alpha,
        number(&wanted["alpha"]),
        1e-10,
        0.0,
    );
    each(
        &record,
        &format!("{said}: correlation with the rest"),
        items,
        &got.item_rest,
        &numbers(&wanted["item_rest"]),
        1e-10,
    );
    each(
        &record,
        &format!("{said}: alpha without the item"),
        items,
        &got.alpha_if_deleted,
        &numbers(&wanted["alpha_if_deleted"]),
        1e-10,
    );
    let feldt = numbers(&wanted["feldt"]);
    record.close(
        &format!("{said}: Feldt's lower limit"),
        got.feldt.0,
        feldt[0],
        1e-9,
        0.0,
    );
    record.close(
        &format!("{said}: Feldt's upper limit"),
        got.feldt.1,
        feldt[1],
        1e-9,
        0.0,
    );
    record.close(
        &format!("{said}: standard error"),
        got.std_error,
        number(&wanted["std_error"]),
        1e-10,
        0.0,
    );
    let duhachek = numbers(&wanted["duhachek"]);
    record.close(
        &format!("{said}: Duhachek's lower limit"),
        got.duhachek.0,
        duhachek[0],
        1e-10,
        0.0,
    );
    record.close(
        &format!("{said}: Duhachek's upper limit"),
        got.duhachek.1,
        duhachek[1],
        1e-10,
        0.0,
    );
}

#[test]
fn nine_scales_agree_with_the_formulas_and_with_psych() {
    let reference = reference();
    let cases = reference["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 9);
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let record = record(name);
        let names = names(case);
        let reversed: Vec<&str> = case["reversed"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        let level = number(&case["level"]);
        let items = typed(name).unwrap_or_else(survey);
        // The rows are counted by this test's own reading of the data, and so are no figure
        // of the engine's: asserted, and left out of the record.
        let n = items[0].1.len();
        assert_eq!(n as u64, case["n"].as_u64().unwrap(), "{name}");
        let scored: Vec<Vec<f64>> = items
            .iter()
            .map(|(item, values)| {
                let sign = if reversed.contains(item) { -1.0 } else { 1.0 };
                values.iter().map(|v| sign * v).collect()
            })
            .collect();
        let covariance = covariances(&scored);
        let correlation = correlations(&covariance).unwrap();
        let formula = &case["formula"];
        check(
            name,
            "as scored",
            &names,
            &scale(&covariance, n, level),
            &formula["raw"],
        );
        check(
            name,
            "standardized",
            &names,
            &scale(&correlation, n, level),
            &formula["standardized"],
        );
        record.close(
            &format!("{name}: average correlation between items"),
            average_correlation(&correlation),
            number(&formula["average_r"]),
            1e-10,
            0.0,
        );
        // The means and standard deviations of the items as scored.
        let sds: Vec<f64> = (0..scored.len()).map(|i| covariance[i][i].sqrt()).collect();
        each(
            &record,
            &format!("{name}: standard deviation"),
            &names,
            &sds,
            &numbers(&formula["sd"]),
            1e-10,
        );
        // psych's own figures: alpha, the alpha of the standardized items, the average
        // correlation, the standard error, and for each item its correlation with the rest
        // and the alpha without it; Feldt's interval where psych's level, 0.95, was asked.
        let psych = &case["psych"];
        let raw = scale(&covariance, n, level);
        record.close(
            &format!("{name}, psych: alpha"),
            raw.alpha,
            number(&psych["raw_alpha"]),
            1e-9,
            0.0,
        );
        record.close(
            &format!("{name}, psych: alpha of the standardized items"),
            alpha_of(&correlation),
            number(&psych["std_alpha"]),
            1e-9,
            0.0,
        );
        record.close(
            &format!("{name}, psych: average correlation between items"),
            average_correlation(&correlation),
            number(&psych["average_r"]),
            1e-9,
            0.0,
        );
        record.close(
            &format!("{name}, psych: standard error"),
            raw.std_error,
            number(&psych["ase"]),
            1e-9,
            0.0,
        );
        each(
            &record,
            &format!("{name}, psych: correlation with the rest"),
            &names,
            &raw.item_rest,
            &numbers(&psych["r_drop"]),
            1e-9,
        );
        each(
            &record,
            &format!("{name}, psych: alpha without the item"),
            &names,
            &raw.alpha_if_deleted,
            &numbers(&psych["alpha_drop"]),
            1e-9,
        );
        if level == 0.95 {
            let feldt = numbers(&psych["feldt"]);
            record.close(
                &format!("{name}, psych: Feldt's lower limit"),
                raw.feldt.0,
                feldt[0],
                1e-8,
                0.0,
            );
            record.close(
                &format!("{name}, psych: Feldt's upper limit"),
                raw.feldt.1,
                feldt[1],
                1e-8,
                0.0,
            );
        }
    }
}

fn go(script: &str) -> (i32, String, String) {
    let outcome = run(script);
    (
        outcome.exit_code,
        outcome.output.stdout.clone(),
        outcome.output.stderr.clone(),
    )
}

/// What a script prints of numbers, read back.
fn printed(script: &str) -> Vec<f64> {
    let (exit, stdout, stderr) = go(script);
    assert_eq!(exit, 0, "{script}\n{stderr}");
    stdout
        .split_whitespace()
        .map(|word| word.parse().unwrap())
        .collect()
}

const FIGURES: &str = "print(format(r.statistic(), digits: 15), format(r.statistic(\"standardized alpha\"), digits: 15), format(r.statistic(\"average correlation\"), digits: 15), r.n_obs())\n";

#[test]
fn the_function_gives_the_reference_on_the_shipped_survey() {
    let reference = reference();
    let cases = reference["cases"].as_array().unwrap();
    for (name, options) in [
        ("engagement_reversed", ", reverse: [eng4]"),
        ("engagement_as_written", ""),
        ("engagement_level_90", ", reverse: [eng4], level: 0.9"),
    ] {
        let case = cases.iter().find(|c| c["name"] == name).unwrap();
        let record = record(name);
        let formula = &case["formula"];
        let got = printed(&format!(
            "let r = dataset(engagement).reliability([eng1..eng6]{options})\n{FIGURES}"
        ));
        record.close(
            &format!("{name}, through a script: alpha"),
            got[0],
            number(&formula["raw"]["alpha"]),
            1e-12,
            0.0,
        );
        record.close(
            &format!("{name}, through a script: alpha of the standardized items"),
            got[1],
            number(&formula["standardized"]["alpha"]),
            1e-12,
            0.0,
        );
        record.close(
            &format!("{name}, through a script: average correlation between items"),
            got[2],
            number(&formula["average_r"]),
            1e-12,
            0.0,
        );
        // The rows with every item: 986, and the reference file's count of them.
        assert_eq!(got[3], 986.0);
        record.same(
            &format!("{name}, through a script: rows with every item"),
            &got[3],
            &number(&case["n"]),
        );
        // Under `standardize: true` the first figure is the alpha of the standardized items.
        let got = printed(&format!(
            "let r = dataset(engagement).reliability([eng1..eng6]{options}, standardize: true)\n{FIGURES}"
        ));
        record.close(
            &format!("{name}, under standardize: true: alpha"),
            got[0],
            number(&formula["standardized"]["alpha"]),
            1e-12,
            0.0,
        );
        assert_eq!(got[3], 986.0);
        record.same(
            &format!("{name}, under standardize: true: rows with every item"),
            &got[3],
            &number(&case["n"]),
        );
    }
    // The 214 rows without every answer are counted, and the item that runs against the
    // scale is named when it is not reversed, and only then.
    let edge = zeff_validation::check("reliability", REFERENCE, "edge cases");
    let script = "dataset(engagement).reliability([eng1..eng6])";
    let (_, _, stderr) = go(&format!("{script}\n"));
    assert!(
        stderr.contains("note: 214 rows with NA in eng1, eng2, eng3, eng4, eng5 or eng6 dropped")
    );
    // The count of the note is the reference file's: its rows less those with every item.
    let case = cases
        .iter()
        .find(|c| c["name"] == "engagement_as_written")
        .unwrap();
    let dropped: Option<u64> = stderr
        .lines()
        .find_map(|line| line.strip_prefix("note: ")?.split(' ').next()?.parse().ok());
    record("engagement_as_written").same(
        "engagement_as_written, through a script: rows left out for a missing item",
        &dropped,
        &Some(case["rows"].as_u64().unwrap() - case["n"].as_u64().unwrap()),
    );
    edge.edge(
        script,
        "the 214 rows with a missing item are left out and counted in a note",
    );
    assert!(stderr.contains("warning[W0213]: `eng4` runs against the rest of the scale"));
    edge.edge(
        script,
        "computed, with W0213: `eng4` runs against the rest of the scale",
    );
    let (_, _, stderr) = go("dataset(engagement).reliability([eng1..eng6], reverse: [eng4])\n");
    assert!(!stderr.contains("warning["), "{stderr}");
}

#[test]
fn the_edge_cases() {
    let edge = zeff_validation::check("reliability", REFERENCE, "edge cases");
    // Two items: alpha is 2r / (1 + r) on the correlations, each item's correlation with the
    // rest is r, and there is no alpha without one of them.
    let a = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
    let b = vec![2.0, 1.0, 4.0, 3.0, 6.0, 5.0];
    let covariance = covariances(&[a.clone(), b.clone()]);
    let correlation = correlations(&covariance).unwrap();
    let r = correlation[0][1];
    let two = scale(&correlation, 6, 0.95);
    assert!(close(two.alpha, 2.0 * r / (1.0 + r), 1e-14));
    assert!(close(two.item_rest[0], r, 1e-14) && close(two.item_rest[1], r, 1e-14));
    assert!(two.alpha_if_deleted.iter().all(|x| x.is_nan()));
    assert!(two.feldt.0 < two.alpha && two.alpha < two.feldt.1);
    edge.edge(
        "two items",
        "alpha is 2r / (1 + r), each item's correlation with the rest is r, and there is no alpha without an item",
    );
    // An item that does not vary: no correlations, and so nothing standardized; alpha of the
    // items as scored stands, and the item has no correlation with the rest.
    let flat = vec![3.0; 6];
    let covariance = covariances(&[a.clone(), b.clone(), flat]);
    assert_eq!(correlations(&covariance), None);
    let with_flat = scale(&covariance, 6, 0.95);
    assert!(with_flat.alpha.is_finite());
    assert!(with_flat.item_rest[2].is_nan() && with_flat.item_rest[0].is_finite());
    edge.edge(
        "an item that does not vary",
        "nothing standardized; alpha of the items as scored stands, and the item has no correlation with the rest",
    );
    // The same item twice agrees with itself perfectly: alpha is 1.
    let covariance = covariances(&[a.clone(), a.clone()]);
    assert!(close(alpha_of(&covariance), 1.0, 1e-14));
    edge.edge("the same item twice", "alpha is 1");
    // An item and its negative: their sum does not vary, and alpha has no value.
    let negative: Vec<f64> = a.iter().map(|x| -x).collect();
    assert!(alpha_of(&covariances(&[a.clone(), negative])).is_nan());
    edge.edge(
        "an item and its negative",
        "the sum of the items does not vary, and alpha has no value",
    );
    // Items that run against one another: alpha below 0, and the interval below it too.
    let down: Vec<f64> = a.iter().map(|x| 7.0 - x + 0.1 * (x * 7.0 % 3.0)).collect();
    let against = scale(&covariances(&[a.clone(), down, b.clone()]), 6, 0.95);
    assert!(against.alpha < 0.0, "{}", against.alpha);
    assert!(against.item_rest.iter().any(|r| *r < 0.0));
    edge.edge(
        "items that run against one another",
        "alpha is below 0, and an item's correlation with the rest is negative",
    );
    // A wider level gives a wider interval, by either method.
    let covariance = covariances(&[a.clone(), b.clone(), vec![1.0, 3.0, 2.0, 5.0, 4.0, 6.0]]);
    let (narrow, wide) = (scale(&covariance, 6, 0.90), scale(&covariance, 6, 0.99));
    assert!(wide.feldt.0 < narrow.feldt.0 && narrow.feldt.1 < wide.feldt.1);
    assert!(wide.duhachek.0 < narrow.duhachek.0 && narrow.duhachek.1 < wide.duhachek.1);
    assert_eq!(narrow.alpha, wide.alpha);
}

/// What the function does at the boundaries through a script, each with its code and its
/// reason, asserted here and entered in the validation record as an edge case; the messages
/// in full are held by the snapshot below.
#[test]
fn the_boundaries_are_refused_or_warned_of_with_their_reasons() {
    let edge = zeff_validation::check("reliability", REFERENCE, "edge cases");
    for (script, code, phrase) in [
        (
            "dataset(engagement).reliability([eng1])",
            "Z0401",
            "needs at least two items, but `items:` names one",
        ),
        (
            "frame(a = [1, NA, 3], b = [NA, 2, 4]).reliability([a, b])",
            "Z0401",
            "needs at least two rows with every item, but there is one",
        ),
        (
            "frame(a = [1, NA, 3], b = [NA, 2, NA]).reliability([a, b])",
            "Z0401",
            "needs at least two rows with every item, but there is none",
        ),
        (
            "frame(a = [1, 2, 3, 4], b = [2, 1, 4, 3], c = [5, 5, 5, 5], d = [1, 1, 1, 1]).reliability([a, b, c, d], standardize: true)",
            "Z0401",
            "`c` and `d` have the same value in every row kept, so they cannot be standardized",
        ),
        (
            "frame(a = [1, 2, 3, 4], b = [4, 3, 2, 1]).reliability([a, b])",
            "Z0401",
            "the sum of the items is the same in every row",
        ),
        (
            "frame(a = [1, 2, 3, 4], b = [2, 1, 4, 3], c = [5, 5, 5, 5]).reliability([a, b, c], standardize: true)",
            "Z0401",
            "`c` has the same value in every row kept, so it cannot be standardized",
        ),
        (
            "frame(a = [1e200, 2, 3, 4], b = [2, 1, 4, 3]).reliability([a, b])",
            "Z0803",
            "`a` has values too large to compute with",
        ),
        (
            "dataset(wages).reliability([wage, industry])",
            "Z0401",
            "an item of `reliability` is a number or a Bool, but `industry` is a Category",
        ),
    ] {
        let (exit, _, stderr) = go(&format!("{script}\n"));
        assert_eq!(exit, 1, "{script}\n{stderr}");
        assert!(stderr.contains(code), "{script}\n{stderr}");
        assert!(stderr.contains(phrase), "{script}\n{stderr}");
        edge.edge(script, &format!("refused, {code}: {phrase}"));
    }
    // An item that does not vary, the items left as scored: alpha stands, nothing is
    // standardized, and the item is named in a warning.
    let script = "frame(u = [1, 2, 3, 4, 5, 2, 4, 3, 5, 1], w = [2, 3, 3, 5, 4, 1, 4, 2, 5, 2], same = [3, 3, 3, 3, 3, 3, 3, 3, 3, 3]).reliability([u, w, same])";
    let (exit, stdout, stderr) = go(&format!("{script}\n"));
    assert_eq!(exit, 0, "{stderr}");
    assert!(
        stdout.contains("alpha of the standardized items = NA"),
        "{stdout}"
    );
    assert!(
        stderr.contains("warning[W0213]: `same` has the same value in every row kept, so it has no correlation with the rest of the scale"),
        "{stderr}"
    );
    edge.edge(
        script,
        "computed, the alpha of the standardized items NA, with W0213: `same` has the same value in every row kept",
    );
    // Two items that do not vary are named together, in the plural.
    let script = "frame(u = [1, 2, 3, 4, 5, 2, 4, 3, 5, 1], w = [2, 3, 3, 5, 4, 1, 4, 2, 5, 2], s = [3, 3, 3, 3, 3, 3, 3, 3, 3, 3], t = [1, 1, 1, 1, 1, 1, 1, 1, 1, 1]).reliability([u, w, s, t])";
    let (exit, _, stderr) = go(&format!("{script}\n"));
    assert_eq!(exit, 0, "{stderr}");
    assert!(
        stderr.contains("warning[W0213]: `s` and `t` have the same value in every row kept, so they have no correlation with the rest of the scale"),
        "{stderr}"
    );
    edge.edge(
        script,
        "computed, with W0213: `s` and `t` have the same value in every row kept",
    );
    // Items that run against one another, none named in `reverse:`: alpha is below 0 and the
    // warning says so. The item named is `v`, as `psych` names it: `u` and `w` go together
    // and `v` against both. (Until release 0.11.0 `u` was named too, its correlation with
    // the sum of the other two being negative.)
    let script = "frame(u = [1, 2, 3, 4, 5, 2, 4, 3, 5, 1], v = [5, 4, 3, 2, 1, 4, 3, 3, 1, 4], w = [2, 3, 3, 5, 4, 1, 4, 2, 5, 2]).reliability([u, v, w])";
    let (exit, _, stderr) = go(&format!("{script}\n"));
    assert_eq!(exit, 0, "{stderr}");
    assert!(
        stderr.contains("warning[W0213]: `v` runs against the rest of the scale")
            && stderr.contains("alpha is below 0"),
        "{stderr}"
    );
    edge.edge(
        script,
        "computed, with W0213: `v` runs against the rest of the scale, and alpha is below 0",
    );
}

/// Three boundaries that the reference cases do not stand on: the fewest rows the function
/// takes, an item whose correlation with the rest is exactly 0, and two reversed items at once.
#[test]
fn two_rows_a_correlation_of_exactly_zero_and_two_reversed_items() {
    let edge = zeff_validation::check("reliability", REFERENCE, "edge cases");
    // Two rows are enough: the variances are 2 and 4.5 and the covariance 3, so the matrix
    // sums to 12.5 and alpha is 2 × (1 − 6.5 / 12.5) = 0.96.
    let script = "let r = frame(a = [1, 3], b = [2, 5]).reliability([a, b])\nprint(format(r.statistic(), digits: 15), r.n_obs())\n";
    let got = printed(script);
    assert!(close(got[0], 0.96, 1e-14), "{got:?}");
    assert_eq!(got[1], 2.0);
    edge.edge(
        "frame(a = [1, 3], b = [2, 5]).reliability([a, b])",
        "computed on two rows: alpha is 2 × (1 − 6.5 / 12.5) = 0.96",
    );
    // An item whose covariance with each of the others is exactly 0: its correlation with the
    // rest is 0, which is not against the scale, and nothing is warned of.
    let script =
        "frame(a = [1, 2, 3, 4], b = [2, 1, 4, 3], c = [1, -1, -1, 1]).reliability([a, b, c])";
    let (exit, stdout, stderr) = go(&format!("{script}\n"));
    assert_eq!(exit, 0, "{stderr}");
    assert!(!stderr.contains("W0213"), "{stderr}");
    let row = stdout
        .lines()
        .find(|line| line.trim_start().starts_with("c "))
        .unwrap();
    assert!(row.contains(" 0.000 "), "{row}");
    edge.edge(
        script,
        "computed, the correlation of `c` with the rest exactly 0, and no warning: 0 is not against the scale",
    );
    // Two reversed items: the same as the scale whose two items are negated by hand, and not
    // the scale as it stands.
    let reversed = printed(&format!(
        "let r = dataset(engagement).reliability([eng1..eng6], reverse: [eng4, eng2])\n{FIGURES}"
    ));
    let by_hand = printed(&format!(
        "let r = dataset(engagement).add(eng2 = 0 - eng2, eng4 = 0 - eng4).reliability([eng1..eng6])\n{FIGURES}"
    ));
    let as_it_stands = printed(&format!(
        "let r = dataset(engagement).reliability([eng1..eng6])\n{FIGURES}"
    ));
    assert_eq!(reversed, by_hand);
    assert!((reversed[0] - as_it_stands[0]).abs() > 0.01);
    edge.edge(
        "dataset(engagement).reliability([eng1..eng6], reverse: [eng4, eng2])",
        "two reversed items give what the two items negated by hand give, to the bit",
    );
}

/// The items a warning names as running against the scale, in the order it writes them.
fn named_against(stderr: &str) -> Vec<String> {
    stderr
        .lines()
        .find(|line| {
            line.starts_with("warning[W0213]: ") && line.contains(" against the rest of the scale")
        })
        .map(|line| {
            let names = line.split(" against the rest of the scale").next().unwrap();
            names
                .split('`')
                .skip(1)
                .step_by(2)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// The list a warning proposes for `reverse:`, as it is written.
fn proposed(stderr: &str) -> Option<String> {
    let at = stderr.find("as `reverse: [")?;
    let rest = &stderr[at + "as `reverse: [".len()..];
    Some(rest[..rest.find(']')?].to_string())
}

/// Open decision #329 (release 0.11.0, step 54a): the items W0213 names are the ones
/// `psych::alpha` would score the other way, on seven scales of the reference file's block
/// `keys`: those whose loading on the first principal component of the items is negative, the
/// component turned so that the loadings sum to a positive number. Through scripts, and the
/// loadings themselves through the package's own function.
#[test]
fn the_items_that_run_against_a_scale_are_the_ones_psych_names() {
    let reference = reference();
    let cases = reference["keys"].as_array().unwrap();
    assert_eq!(cases.len(), 7);
    let (mut with_names, mut the_old_rule_differed) = (0, 0);
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let items = names(case);
        let reversed: Vec<&str> = case["reversed"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        let wanted: Vec<&str> = case["against"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        // The answers: the shipped survey's, or the ones the file has.
        let answers: Vec<Vec<f64>> = match case["dataset"].as_str() {
            Some(shipped) => {
                assert_eq!(shipped, "engagement");
                survey().into_iter().map(|(_, values)| values).collect()
            }
            None => case["answers"]
                .as_array()
                .unwrap()
                .iter()
                .map(numbers)
                .collect(),
        };
        assert_eq!(answers.len(), items.len(), "{name}");
        assert_eq!(
            answers[0].len() as u64,
            case["n"].as_u64().unwrap(),
            "{name}"
        );
        let record = zeff_validation::check(
            "reliability",
            REFERENCE,
            case["dataset"].as_str().unwrap_or(name),
        );

        // The loadings, from the package's function on the items as scored.
        let scored: Vec<Vec<f64>> = items
            .iter()
            .zip(&answers)
            .map(|(item, values)| {
                let sign = if reversed.contains(item) { -1.0 } else { 1.0 };
                values.iter().map(|v| sign * v).collect()
            })
            .collect();
        let covariance = covariances(&scored);
        let loadings: Vec<f64> = loadings_of(&covariance)
            .into_iter()
            .map(|loading| loading.expect("every item of these scales varies"))
            .collect();
        each(
            &record,
            &format!("{name}: loading on the first principal component"),
            &items,
            &loadings,
            &numbers(&case["loadings"]),
            1e-10,
        );
        // psych's own loadings are in the file beside the formula's, and say the same.
        each(
            &record,
            &format!(
                "{name}: loading on the first principal component, as psych::principal has it"
            ),
            &items,
            &loadings,
            &numbers(&case["psych_loadings"]),
            1e-9,
        );
        let by_function: Vec<&str> = against_the_scale(&covariance)
            .into_iter()
            .map(|i| items[i])
            .collect();
        assert_eq!(by_function, wanted, "{name}");

        // Through a script.
        let data = match case["dataset"].as_str() {
            Some(shipped) => format!("dataset({shipped})"),
            None => format!(
                "frame({})",
                items
                    .iter()
                    .zip(&answers)
                    .map(|(item, values)| format!(
                        "{item} = [{}]",
                        values
                            .iter()
                            .map(|v| format!("{v}"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        };
        let options = if reversed.is_empty() {
            String::new()
        } else {
            format!(", reverse: [{}]", reversed.join(", "))
        };
        let script = format!("{data}.reliability([{}]{options})\n", items.join(", "));
        let (exit, _, stderr) = go(&script);
        assert_eq!(exit, 0, "{name}\n{stderr}");
        let got = named_against(&stderr);
        let got: Vec<&str> = got.iter().map(String::as_str).collect();
        record.same(
            &format!("{name}, through a script: the items named as running against the scale"),
            &got,
            &wanted,
        );
        if wanted.is_empty() {
            assert!(!stderr.contains("W0213"), "{name}\n{stderr}");
        } else {
            with_names += 1;
            // What is proposed for `reverse:` is the whole list: the items there already and
            // the ones named, in the order of the items.
            let whole: Vec<&str> = items
                .iter()
                .copied()
                .filter(|item| reversed.contains(item) || wanted.contains(item))
                .collect();
            assert_eq!(
                proposed(&stderr),
                Some(whole.join(", ")),
                "{name}\n{stderr}"
            );
            // Following the advice leaves nothing to warn of.
            let followed = format!(
                "{data}.reliability([{}], reverse: [{}])\n",
                items.join(", "),
                whole.join(", ")
            );
            let (exit, _, stderr) = go(&followed);
            assert_eq!(exit, 0, "{name}\n{stderr}");
            assert!(!stderr.contains("W0213"), "{name}\n{stderr}");
        }
        // The rule this one took the place of named every item whose correlation with the
        // sum of the others is negative. On a scale with several items worded the other way
        // that names items that are worded the right way.
        let rest = scale(&covariance, answers[0].len(), 0.95).item_rest;
        each(
            &record,
            &format!("{name}: correlation with the rest"),
            &items,
            &rest,
            &numbers(&case["item_rest"]),
            1e-10,
        );
        let by_the_old_rule: Vec<&str> = (0..items.len())
            .filter(|&i| rest[i] < 0.0 && !reversed.contains(&items[i]))
            .map(|i| items[i])
            .collect();
        if by_the_old_rule != wanted {
            the_old_rule_differed += 1;
        }
        match name {
            // The strong item is worded the right way, and its correlation with the rest is
            // negative: with three items against it, the sum of the others runs the other way.
            "a_strong_item_and_three_worded_the_other_way" => {
                assert_eq!(wanted, ["v3", "v5", "v7"]);
                assert_eq!(by_the_old_rule, ["v1", "v3", "v5", "v7"]);
            }
            // The component points the way its loadings sum, not the way most of them point.
            "two_strong_items_and_three_weak_ones_the_other_way" => {
                assert_eq!(wanted, ["v3", "v4", "v5"]);
                assert_eq!(by_the_old_rule, ["v1", "v2", "v3", "v4", "v5"]);
                assert!(loadings[0] > 0.0 && loadings[1] > 0.0);
            }
            "three_items_typed_in" => {
                assert_eq!(wanted, ["v"]);
                assert_eq!(by_the_old_rule, ["u", "v"]);
            }
            _ => {}
        }
    }
    assert_eq!((with_names, the_old_rule_differed), (5, 3));
}

/// The first principal component by hand. Two items with the correlation r have the
/// eigenvalues 1 + r and 1 − r. For r above 0 the first component is their sum, and each
/// loading is √((1 + r) / 2). Three items that all have the correlation r with one another
/// have the first eigenvalue 1 + 2r and each the loading √((1 + 2r) / 3).
#[test]
fn the_first_component_by_hand() {
    let pair = |r: f64| vec![vec![1.0, r], vec![r, 1.0]];
    let loadings = first_component(&pair(0.6));
    assert!(close(loadings[0], 0.8_f64.sqrt(), 1e-15), "{loadings:?}");
    assert!(close(loadings[1], 0.8_f64.sqrt(), 1e-15), "{loadings:?}");
    let r = 0.25;
    let three = vec![vec![1.0, r, r], vec![r, 1.0, r], vec![r, r, 1.0]];
    for loading in first_component(&three) {
        assert!(close(loading, (1.5_f64 / 3.0).sqrt(), 1e-14), "{loading}");
    }
    // Two blocks that have nothing to do with each other: the first component is that of
    // the block with the larger eigenvalue, 1.9 against 1.3, and the items of the other
    // block have no loading at all.
    let blocks = vec![
        vec![1.0, 0.3, 0.0, 0.0],
        vec![0.3, 1.0, 0.0, 0.0],
        vec![0.0, 0.0, 1.0, 0.9],
        vec![0.0, 0.0, 0.9, 1.0],
    ];
    let loadings = first_component(&blocks);
    assert_eq!(&loadings[..2], [0.0, 0.0]);
    assert!(close(loadings[2], 0.95_f64.sqrt(), 1e-15), "{loadings:?}");
    assert!(close(loadings[3], 0.95_f64.sqrt(), 1e-15), "{loadings:?}");
    // No item at all, and one item, which is its own component.
    assert!(first_component(&[]).is_empty());
    assert_eq!(first_component(&[vec![1.0]]), [1.0]);
}

/// Where the loadings sum to nought the sum says nothing of the way the scale runs, and the
/// scale is read the way its first item runs. Two items that run against each other are
/// always so. (`psych` names one of the two by the chance of rounding: with these answers
/// 2.6.5 names the second, and with the two columns the other way about it names the second
/// again, which is the other item.)
#[test]
fn two_items_against_each_other_are_read_the_way_the_first_runs() {
    let edge = zeff_validation::check("reliability", REFERENCE, "edge cases");
    let loadings = first_component(&[vec![1.0, -0.6], vec![-0.6, 1.0]]);
    assert!(close(loadings[0], 0.8_f64.sqrt(), 1e-15), "{loadings:?}");
    assert_eq!(loadings[1], -loadings[0]);
    let frame = "frame(a = [1, 2, 3, 4, 5, 2], b = [5, 4, 3, 2, 1, 5])";
    for (items, second) in [("[a, b]", "b"), ("[b, a]", "a")] {
        let script = format!("{frame}.reliability({items})");
        let (exit, _, stderr) = go(&format!("{script}\n"));
        assert_eq!(exit, 0, "{stderr}");
        assert_eq!(named_against(&stderr), [second], "{stderr}");
        assert_eq!(proposed(&stderr).as_deref(), Some(second), "{stderr}");
        assert!(stderr.contains("alpha is below 0"), "{stderr}");
        edge.edge(
            &script,
            &format!(
                "computed, with W0213: of two items that run against each other the second, `{second}`, is named"
            ),
        );
    }
    // Four items in two pairs that mirror each other: the loadings sum to nought again.
    let mirrored = vec![
        vec![1.0, 0.5, -0.5, -0.5],
        vec![0.5, 1.0, -0.5, -0.5],
        vec![-0.5, -0.5, 1.0, 0.5],
        vec![-0.5, -0.5, 0.5, 1.0],
    ];
    let loadings = first_component(&mirrored);
    assert!(loadings[0] > 0.7 && loadings[1] > 0.7, "{loadings:?}");
    assert!(loadings[2] < -0.7 && loadings[3] < -0.7, "{loadings:?}");
}

/// An item that does not vary has no correlation with anything: it has no loading, the
/// component is that of the items that do vary, and they are named as they would be without
/// it. With fewer than two items that vary there is no component and nothing is named.
#[test]
fn an_item_that_does_not_vary_is_left_out_of_the_component() {
    let edge = zeff_validation::check("reliability", REFERENCE, "edge cases");
    let u = vec![1., 2., 3., 4., 5., 2., 4., 3., 5., 1.];
    let v = vec![5., 4., 3., 2., 1., 4., 3., 3., 1., 4.];
    let w = vec![2., 3., 3., 5., 4., 1., 4., 2., 5., 2.];
    let same = vec![3.0; 10];
    let without = loadings_of(&covariances(&[u.clone(), v.clone(), w.clone()]));
    let with = loadings_of(&covariances(&[u.clone(), same.clone(), v, w]));
    assert_eq!(with[1], None);
    assert_eq!(vec![with[0], with[2], with[3]], without);
    assert_eq!(
        against_the_scale(&covariances(&[u.clone(), same.clone()])),
        Vec::<usize>::new()
    );
    assert_eq!(
        loadings_of(&covariances(&[u, same.clone(), same])),
        [None, None, None]
    );
    let script = "frame(u = [1, 2, 3, 4, 5, 2, 4, 3, 5, 1], same = [3, 3, 3, 3, 3, 3, 3, 3, 3, 3], v = [5, 4, 3, 2, 1, 4, 3, 3, 1, 4], w = [2, 3, 3, 5, 4, 1, 4, 2, 5, 2]).reliability([u, same, v, w])";
    let (exit, _, stderr) = go(&format!("{script}\n"));
    assert_eq!(exit, 0, "{stderr}");
    assert_eq!(named_against(&stderr), ["v"], "{stderr}");
    assert!(
        stderr.contains("warning[W0213]: `same` has the same value in every row kept"),
        "{stderr}"
    );
    edge.edge(
        script,
        "computed, with W0213 twice: `v` runs against the rest of the scale, as it does without `same`, and `same` has the same value in every row kept",
    );
}

/// An item named in `reverse:` is the right way round by the caller's word: it is not named
/// again, whatever its loading, and it stays in the list that is proposed.
#[test]
fn an_item_named_in_reverse_is_not_named_again() {
    let edge = zeff_validation::check("reliability", REFERENCE, "edge cases");
    // The first statement of the survey is worded the right way. Reversed, it runs against
    // the rest, and so does the fourth, which is worded the other way and is not named.
    let script = "dataset(engagement).reliability([eng1..eng6], reverse: [eng1])";
    let (exit, _, stderr) = go(&format!("{script}\n"));
    assert_eq!(exit, 0, "{stderr}");
    assert_eq!(named_against(&stderr), ["eng4"], "{stderr}");
    assert_eq!(proposed(&stderr).as_deref(), Some("eng1, eng4"), "{stderr}");
    edge.edge(
        script,
        "computed, with W0213: `eng4` is named and `eng1`, which `reverse:` names, is not, though it now runs against the rest",
    );
}

/// The cases of a property of the rule: `ZEFF_PROPERTY_MULTIPLIER` times as many when the
/// nightly job sets it (testing handbook, section 2.2).
fn rule_cases() -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(1)
        * 200
}

/// Two to seven items of six to thirty answers from 1 to 5.
fn scales() -> impl Strategy<Value = Vec<Vec<f64>>> {
    (2usize..=7, 6usize..=30).prop_flat_map(|(k, n)| {
        prop::collection::vec(prop::collection::vec((1u8..=5).prop_map(f64::from), n), k)
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(rule_cases()))]

    /// What the rule promises of any scale. Reversing the items it names leaves nothing to
    /// name, so its advice is followed once. Every item reversed at once is the same scale
    /// read the other way, and the same items are named. An item in other units is the same
    /// item: to the bit when it is four times as large, which is exact, and to rounding when
    /// eight is added to it, which moves the last digit of a mean. A loading is a
    /// correlation, and the loadings sum to no less than nought.
    #[test]
    fn the_advice_is_followed_once_and_units_do_not_matter(
        items in scales(), which in 0usize..7,
    ) {
        let covariance = covariances(&items);
        let loadings = loadings_of(&covariance);
        let named = against_the_scale(&covariance);
        let k = items.len();
        let varying = (0..k).filter(|&i| covariance[i][i] > 0.0).count();

        // Reversed as advised.
        let followed: Vec<Vec<f64>> = items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                if named.contains(&i) {
                    item.iter().map(|x| -x).collect()
                } else {
                    item.clone()
                }
            })
            .collect();
        prop_assert_eq!(against_the_scale(&covariances(&followed)), Vec::<usize>::new());

        // The whole scale read the other way.
        let other_way: Vec<Vec<f64>> = items
            .iter()
            .map(|item| item.iter().map(|x| -x).collect())
            .collect();
        prop_assert_eq!(loadings_of(&covariances(&other_way)), loadings.clone());

        // One item in other units: four times as large, which is exact.
        let which = which % k;
        let mut scaled = items.clone();
        scaled[which] = scaled[which].iter().map(|x| 4.0 * x).collect();
        prop_assert_eq!(loadings_of(&covariances(&scaled)), loadings.clone());
        // And eight more. The last digit of its mean may move, and with it the last digits
        // of the correlations. The loadings follow them smoothly where the first component
        // stands apart from the second. (Where two components share the largest eigenvalue,
        // as two items with no correlation do, any mixture of them is a first component.)
        let among: Vec<usize> = (0..k).filter(|&i| covariance[i][i] > 0.0).collect();
        let correlation = correlations(
            &among
                .iter()
                .map(|&i| among.iter().map(|&j| covariance[i][j]).collect())
                .collect::<Vec<Vec<f64>>>(),
        );
        if let Some(correlation) = correlation.filter(|c| c.len() >= 2) {
            let m = correlation.len();
            let values = symmetric_eigen(&Matrix::from_fn(m, m, |i, j| correlation[i][j])).values;
            if values[m - 1] - values[m - 2] > 1e-3 {
                let mut shifted = items.clone();
                shifted[which] = shifted[which].iter().map(|x| x + 8.0).collect();
                let moved = loadings_of(&covariances(&shifted));
                for (a, b) in moved.iter().zip(&loadings) {
                    match (a, b) {
                        (Some(a), Some(b)) => prop_assert!((a - b).abs() < 1e-9, "{} {}", a, b),
                        (a, b) => prop_assert_eq!(a, b),
                    }
                }
            }
        }

        // What a loading is.
        if varying < 2 {
            prop_assert!(loadings.iter().all(Option::is_none));
            prop_assert!(named.is_empty());
        } else {
            let present: Vec<f64> = loadings.iter().flatten().copied().collect();
            prop_assert_eq!(present.len(), varying);
            prop_assert!(present.iter().all(|l| l.abs() <= 1.0 + 1e-12), "{:?}", present);
            // The squares of the loadings sum to the first eigenvalue, which is at least 1
            // for correlations and at most the number of items.
            let squares: f64 = present.iter().map(|l| l * l).sum();
            prop_assert!(squares >= 1.0 - 1e-12 && squares <= varying as f64 + 1e-12, "{}", squares);
            prop_assert!(present.iter().sum::<f64>() >= -NOUGHT, "{:?}", present);
            // An item is named when its loading is negative, and only then.
            for (i, loading) in loadings.iter().enumerate() {
                prop_assert_eq!(named.contains(&i), loading.is_some_and(|l| l < -NOUGHT));
            }
        }
    }
}

fn property_cases() -> u32 {
    std::env::var("property_cases")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1)
        * 64
}

/// Three to five items of eight to twenty answers from 1 to 5.
fn answers() -> impl Strategy<Value = Vec<Vec<f64>>> {
    (3usize..=5, 8usize..=20).prop_flat_map(|(k, n)| {
        prop::collection::vec(prop::collection::vec((1u8..=5).prop_map(f64::from), n), k)
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases()))]

    /// The items in another order give the same alpha and each item its own figures; an item
    /// reversed twice is itself; the units of an item change nothing once the items are
    /// standardized, and reversing an item turns its correlation with the rest about when the
    /// others are left.
    #[test]
    fn the_order_of_the_items_and_a_double_reversal_change_nothing(
        items in answers(), turn in 1usize..5,
    ) {
        let covariance = covariances(&items);
        prop_assume!(correlations(&covariance).is_some());
        prop_assume!(covariance.iter().map(|row| row.iter().sum::<f64>()).sum::<f64>() > 1e-9);
        let n = items[0].len();
        let whole = scale(&covariance, n, 0.95);
        let k = items.len();
        let turn = turn % k;
        let mut turned = items.clone();
        turned.rotate_left(turn);
        let other = scale(&covariances(&turned), n, 0.95);
        // Equal to the rounding of sums taken in another order: a relative 1e-8, or 1e-9
        // outright for a figure near 0.
        let same = |a: f64, b: f64| close(a, b, 1e-8) || (a - b).abs() < 1e-9;
        prop_assert!(same(other.alpha, whole.alpha), "{} {}", other.alpha, whole.alpha);
        for i in 0..k {
            let was = (i + turn) % k;
            prop_assert!(same(other.item_rest[i], whole.item_rest[was]));
            prop_assert!(same(other.alpha_if_deleted[i], whole.alpha_if_deleted[was]));
        }
        // Reversed twice.
        let mut twice = items.clone();
        twice[0] = twice[0].iter().map(|x| -(-x)).collect();
        prop_assert_eq!(scale(&covariances(&twice), n, 0.95), whole.clone());
        // The first item in other units: nothing changes among the standardized items.
        let correlation = correlations(&covariance).unwrap();
        let mut scaled = items.clone();
        scaled[0] = scaled[0].iter().map(|x| 100.0 * x + 7.0).collect();
        let rescaled = correlations(&covariances(&scaled)).unwrap();
        prop_assert!(same(alpha_of(&rescaled), alpha_of(&correlation)));
        // What the figures promise: a correlation is between −1 and 1, alpha is at most 1,
        // and the interval holds it.
        prop_assert!(whole.alpha <= 1.0 + 1e-12);
        prop_assert!(whole.item_rest.iter().all(|r| r.is_nan() || r.abs() <= 1.0 + 1e-12));
        prop_assert!(whole.feldt.0 <= whole.alpha && whole.alpha <= whole.feldt.1);
        prop_assert!(whole.duhachek.0 <= whole.alpha && whole.alpha <= whole.duhachek.1);
    }
}

#[test]
fn every_form_and_every_message() {
    let (exit, stdout, stderr) = go(
        "let survey = dataset(engagement)\nsurvey.reliability([eng1..eng6], reverse: [eng4])\nsurvey.reliability([eng1..eng6])\nlet r = survey.reliability([eng1..eng6], reverse: [eng4], standardize: true, ci: duhachek, level: 0.9)\nr\nr.estimates()\nr.ci()\nprint(r.statistic(), r.statistic(\"standardized alpha\"), r.n_obs())\nsurvey.reliability([eng1, eng2, eng3], ci: duhachek)\nlet quiz = frame(q1 = [1, 0, 1, 1, 0, 1, 0, 1, 1, 0, 1, 1, 0, 0, 1, 1], q2 = [1, 0, 1, 0, 0, 1, 0, 1, 1, 0, 1, 1, 0, 1, 1, 0], q3 = [true, true, true, true, false, true, false, false, true, false, true, false, false, false, true, true], q4 = [0, 0, 1, 1, 0, 1, 1, 1, 1, 0, 0, 1, 0, 0, 1, 1])\nquiz.reliability([q1, q2, q3, q4])\nquiz.reliability([q1, q2])\nlet odd = frame(u = [1, 2, 3, 4, 5, 2, 4, 3, 5, 1], v = [5, 4, 3, 2, 1, 4, 3, 3, 1, 4], w = [2, 3, 3, 5, 4, 1, 4, 2, 5, 2], same = [3, 3, 3, 3, 3, 3, 3, 3, 3, 3], gap = [1.5, NA, 2.5, 4.0, 4.5, NA, 3.5, 3.0, 5.0, 1.0])\nodd.reliability([u, v, w])\nodd.reliability([u, v, w], reverse: [v])\nodd.reliability([u, w, same])\nodd.reliability([u, w, gap])\n",
    );
    assert_eq!(exit, 0, "{stderr}");
    insta::assert_snapshot!("reliability_forms", format!("{stdout}---\n{stderr}"));
    let mut all = String::new();
    for script in [
        // The items.
        "dataset(engagement).reliability([eng1])\n",
        "dataset(engagement).reliability([])\n",
        "dataset(engagement).reliability([eng1, eng2, eng1])\n",
        "dataset(engagement).reliability([eng1, eng9])\n",
        "dataset(wages).reliability([wage, industry])\n",
        "dataset(engagement).reliability([eng1, eng2], reverse: [eng4])\n",
        // Too few rows, and scales that cannot be computed.
        "frame(a = [1, NA, 3], b = [NA, 2, 4]).reliability([a, b])\n",
        "frame(a = [1, 2, 3, 4], b = [4, 3, 2, 1]).reliability([a, b])\n",
        "frame(a = [1, 2, 3, 4], b = [2, 1, 4, 3], c = [5, 5, 5, 5]).reliability([a, b, c], standardize: true)\n",
        "frame(a = [1e200, 2, 3, 4], b = [2, 1, 4, 3]).reliability([a, b])\n",
        // The arguments.
        "dataset(engagement).reliability([eng1, eng2], level: 1.5)\n",
        "dataset(engagement).reliability([eng1, eng2], ci: bootstrap)\n",
        "dataset(engagement).reliability([eng1, eng2], standardize: 1)\n",
        "dataset(engagement).reliability()\n",
        "dataset(engagement).reliability([eng1, eng2], omega: true)\n",
    ] {
        let (exit, _, stderr) = go(script);
        assert_eq!(exit, 1, "{script}");
        all.push_str(&stderr);
        all.push('\n');
    }
    insta::assert_snapshot!("reliability_messages", all);
}
