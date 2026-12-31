//! The frame verbs `head`, `tail`, `where`, `select`, `drop` and `rename` (Language Reference,
//! sections 3.7, 4.1 and 6) through the engine: against R's `tests/reference/r/frames.json`
//! (dplyr's answers, via base R), the edge-case datasets, the name lookup inside a frame method,
//! every message as a snapshot, and a property of `where`.
//!
//! What is compared with R and what is asserted at a boundary is entered in the validation
//! record as it is asserted (release 0.10.0, step 45). Only the boundaries of `select`, `drop`
//! and `rename` are entered here: R's answers for them, on both files, are held in
//! `reference_verbs.rs` (step 46b2).

use proptest::prelude::*;
use serde_json::Value as Json;
use zeff_testkit::{root, run, run_with};

/// The reference file of this file, as the validation record names it.
const REFERENCE: &str = "r/frames.json";

fn go(script: &str) -> (i32, String, String) {
    let outcome = run(script);
    (
        outcome.exit_code,
        outcome.output.stdout,
        outcome.output.stderr,
    )
}

fn without_format_notes(stderr: &str) -> String {
    stderr
        .lines()
        .filter(|l| !l.contains(" read as CSV: "))
        // and the count of the missing codes, which the data package tests (release 0.11.0,
        // step 17)
        .filter(|l| !l.contains(" read as NA: "))
        .map(|l| format!("{l}\n"))
        .collect()
}

fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

fn reference() -> Json {
    let text = std::fs::read_to_string(root().join("tests/reference/r/frames.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn ids(json: &Json) -> Vec<i64> {
    json.as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_i64().unwrap())
        .collect()
}

// ----- the reference -----

/// The printed Int column at the front of `lines`: its header, then its values.
fn take_column<'a>(lines: &mut impl Iterator<Item = &'a str>) -> Vec<i64> {
    let header = lines.next().expect("a column header");
    let n: usize = header
        .strip_prefix("Column<Int>: ")
        .and_then(|h| h.split(' ').next())
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("not a column header: {header}"));
    (0..n)
        .map(|_| lines.next().unwrap().parse().unwrap())
        .collect()
}

#[test]
fn head_tail_and_where_agree_with_r_on_the_large_file() {
    let r = reference();
    let large = &r["datasets"]["wages_large"];
    let (code, stdout, stderr) = go(
        "let d = import(\"data/wages_large.csv\")\nd.n_rows()\nd.n_cols()\nd.head(3)[\"id\"]\nd.tail(3)[\"id\"]\nd.head(10)[\"id\"]\nd.tail(10)[\"id\"]\n\
         let over = d.where(hours > 40)\nover.n_rows()\nover.head(10)[\"id\"]\nd.where(female).n_rows()\n\
         let both = d.where(educ >= 16 && wage < 20)\nboth.n_rows()\nboth.head(10)[\"id\"]\n",
    );
    assert_eq!(code, 0, "{stderr}");
    let spread = zeff_testkit::spread_text(&stdout);
    let mut lines = spread.lines();
    let number =
        |lines: &mut std::str::Lines<'_>| -> i64 { lines.next().unwrap().parse().unwrap() };
    // For the validation record: each answer of R's is entered under the verb that gave it,
    // as it is asserted.
    let record = |function: &str| zeff_validation::check(function, REFERENCE, "wages_large");
    assert_eq!(number(&mut lines), large["n_rows"].as_i64().unwrap());
    record("n_rows").agreed("the rows", 1);
    assert_eq!(number(&mut lines), large["n_cols"].as_i64().unwrap());
    record("n_cols").agreed("the count of the variables", 1);
    assert_eq!(take_column(&mut lines), ids(&large["head_3"]));
    record("head").agreed("head(3): the ids of the rows", 1);
    assert_eq!(take_column(&mut lines), ids(&large["tail_3"]));
    record("tail").agreed("tail(3): the ids of the rows", 1);
    assert_eq!(take_column(&mut lines), ids(&large["head_10"]));
    record("head").agreed("head(10): the ids of the rows", 1);
    assert_eq!(take_column(&mut lines), ids(&large["tail_10"]));
    record("tail").agreed("tail(10): the ids of the rows", 1);
    let over = &large["where"]["hours_over_40"];
    assert_eq!(number(&mut lines), over["count"].as_i64().unwrap());
    assert_eq!(take_column(&mut lines), ids(&over["first_10"]));
    record("where").agreed("hours > 40: the rows kept, and the ids of the first ten", 2);
    assert_eq!(
        number(&mut lines),
        large["where"]["female"]["count"].as_i64().unwrap()
    );
    record("where").agreed("a Bool variable as the condition: the rows kept", 1);
    let both = &large["where"]["educ_at_least_16_and_wage_under_20"];
    assert_eq!(number(&mut lines), both["count"].as_i64().unwrap());
    assert_eq!(take_column(&mut lines), ids(&both["first_10"]));
    record("where").agreed(
        "educ >= 16 && wage < 20: the rows kept, and the ids of the first ten",
        2,
    );
    assert_eq!(lines.next(), None);
    let na_dropped = over["na_dropped"].as_i64().unwrap();
    assert_eq!(
        without_format_notes(&stderr),
        format!(
            "note: {na_dropped} rows dropped where `hours > 40` was NA. `d.where(is_missing(hours))` lists them (line 8)\n"
        )
    );
    record("where").agreed(
        "hours > 40: the rows where the condition is NA, in the note",
        1,
    );
    zeff_validation::check("where", REFERENCE, "edge cases").edge(
        "a condition that is NA in some rows (hours > 40 where hours is missing)",
        "those rows are dropped, and a note counts them and says how to list them",
    );
}

/// The small file, three rows: `head` and `tail` against R's `head` and `tail`, where a count
/// of ten is more than the rows there are.
#[test]
fn head_and_tail_agree_with_r_on_the_small_file() {
    let r = reference();
    let small = &r["datasets"]["wages"];
    let (code, stdout, stderr) = go(
        "let d = import(\"data/wages.csv\")\nd.head(3)[\"id\"]\nd.tail(3)[\"id\"]\nd.head(10)[\"id\"]\nd.tail(10)[\"id\"]\n",
    );
    assert_eq!(code, 0, "{stderr}");
    let spread = zeff_testkit::spread_text(&stdout);
    let mut lines = spread.lines();
    for (function, key, call) in [
        ("head", "head_3", "head(3)"),
        ("tail", "tail_3", "tail(3)"),
        ("head", "head_10", "head(10)"),
        ("tail", "tail_10", "tail(10)"),
    ] {
        zeff_validation::check(function, REFERENCE, "wages").same(
            &format!("{call}: the ids of the rows"),
            &take_column(&mut lines),
            &ids(&small[key]),
        );
    }
    assert_eq!(lines.next(), None);
    assert_eq!(ids(&small["head_10"]), [1, 2, 3]);
    assert_eq!(ids(&small["tail_10"]), [1, 2, 3]);
    for function in ["head", "tail"] {
        zeff_validation::check(function, REFERENCE, "edge cases").edge(
            "a count of 10 on a frame of three rows",
            "the three rows, in their order, as R gives them",
        );
    }
}

/// The count in the note `where` writes of the rows it dropped because the condition was
/// `NA`, or nought where it writes none.
fn rows_dropped_as_na(stderr: &str) -> i64 {
    stderr
        .lines()
        .find(|l| l.starts_with("note: ") && l.contains(" dropped where "))
        .map_or(0, |l| {
            let count = l["note: ".len()..].split(' ').next().unwrap();
            count
                .replace(',', "")
                .parse()
                .unwrap_or_else(|_| panic!("no count in the note: {l}"))
        })
}

/// The small file, three rows with one `NA` in `hours` (release 0.10.0, step 46b2): `where`
/// against R's `which` on a number, a text and a missing value, and on conditions joined by
/// `||` and `&&`, which are three-valued in both programs: `NA` or true is true and the row
/// is kept, `NA` and true is `NA` and the row is dropped and counted.
#[test]
fn where_agrees_with_r_on_the_small_file() {
    let r = reference();
    let cases = &r["datasets"]["wages"]["where"];
    let record = zeff_validation::check("where", REFERENCE, "wages");
    for (key, condition) in [
        ("hours_over_36", "hours > 36"),
        ("wage_over_20", "wage > 20"),
        ("name_is_bob", "name == \"Bob\""),
        ("hours_over_36_or_wage_over_30", "hours > 36 || wage > 30"),
        ("hours_over_36_and_wage_over_30", "hours > 36 && wage > 30"),
        (
            "hours_at_least_35_and_name_not_ann",
            "hours >= 35 && name != \"Ann\"",
        ),
    ] {
        let case = &cases[key];
        assert!(case.is_object(), "{key}");
        let (code, stdout, stderr) = go(&format!(
            "let d = import(\"data/wages.csv\")\nlet kept = d.where({condition})\nkept.n_rows()\nkept.head(10)[\"id\"]\n"
        ));
        assert_eq!(code, 0, "{condition}: {stderr}");
        let spread = zeff_testkit::spread_text(&stdout);
        let mut lines = spread.lines();
        let count: i64 = lines.next().unwrap().parse().unwrap();
        record.same(
            &format!("{condition}: the rows kept"),
            &count,
            &case["count"].as_i64().unwrap(),
        );
        // A column of no values prints its header alone.
        let kept = take_column(&mut lines);
        record.same(
            &format!("{condition}: the ids of the rows kept"),
            &kept,
            &ids(&case["first_10"]),
        );
        assert_eq!(lines.next(), None, "{condition}");
        record.same(
            &format!("{condition}: the rows where the condition is NA, in the note"),
            &rows_dropped_as_na(&stderr),
            &case["na_dropped"].as_i64().unwrap(),
        );
    }
    // The row whose hours are missing has a wage above 30: R keeps it under `|` and drops it
    // under `&`, and so does the engine, as compared above.
    let or = &cases["hours_over_36_or_wage_over_30"];
    assert_eq!(ids(&or["first_10"]), [1, 3]);
    assert_eq!(or["na_dropped"].as_i64(), Some(0));
    let and = &cases["hours_over_36_and_wage_over_30"];
    assert_eq!(ids(&and["first_10"]), [0i64; 0]);
    assert_eq!(and["na_dropped"].as_i64(), Some(1));
    let edge = zeff_validation::check("where", REFERENCE, "edge cases");
    edge.edge(
        "a condition that is NA or true in a row (hours > 36 || wage > 30 where hours is missing)",
        "the row is kept and no note is written, as R's NA | TRUE is TRUE",
    );
    edge.edge(
        "a condition that is NA and true in a row (hours > 36 && wage > 30 where hours is missing)",
        "the row is dropped and counted in the note, as R's NA & TRUE is NA",
    );
}

// ----- the shape of each verb -----

#[test]
fn head_and_tail_take_counts_from_zero_to_everything() {
    let (code, stdout, stderr) = go(
        "let w = import(\"data/wages.csv\")\nw.head(2)\nw.tail(2)\nw.head(0).n_rows()\nw.head(100).n_rows()\nw.tail(n: 1)[\"id\"]\nw.head().n_rows()\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        stdout,
        "frame: 2 rows × 4 variables\n\n      id   wage   hours   name\n  1    1   23.4      40   Ann\n  2    2     19      35   Bob\nframe: 2 rows × 4 variables\n\n      id   wage   hours   name\n  1    2     19      35   Bob\n  2    3   31.2      NA   Cy\n0\n3\n\
         Column<Int>: 1 value\n[1] 3\n3\n"
    );
    let head = zeff_validation::check("head", REFERENCE, "edge cases");
    head.edge("head(0)", "a frame of no rows");
    head.edge("head(100) on a frame of three rows", "the three rows");
    head.edge(
        "head() with no count, on a frame of three rows",
        "the three rows",
    );
    let mut all = String::new();
    for script in [
        "let w = import(\"data/wages.csv\")\nw.head(-1)\n",
        "let w = import(\"data/wages.csv\")\nw.tail(n: 2.5)\n",
        "let w = import(\"data/wages.csv\")\nw.head(NA)\n",
    ] {
        let (code, _, stderr) = go(script);
        assert_eq!(code, 1, "{script}");
        all.push_str(&without_format_notes(&stderr));
        all.push('\n');
    }
    insta::assert_snapshot!("head_tail_counts", all);
}

#[test]
fn where_keeps_true_rows_drops_na_rows_with_a_note_and_carries_metadata() {
    let (code, stdout, stderr) = go(
        "let w = import(\"data/wages.csv\")\nlet kept = w.where(hours > 36)\nkept\nw.where(is_missing(hours)).n_rows()\nw.where(wage > 100).n_rows()\n\
         w.where(!(hours > 36)).n_rows()\nlet limit = 36\nw.where(hours > limit).n_rows()\nw.where(hours > w.mean(hours)).n_rows()\nw.where(abs(hours - 40) < 3)[\"id\"]\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        stdout,
        "kept: 1 row × 4 variables\n\n      id   wage   hours   name\n  1    1   23.4      40   Ann\n1\n0\n1\n1\n1\n\
         Column<Int>: 1 value\n[1] 1\n"
    );
    zeff_validation::check("where", REFERENCE, "edge cases").edge(
        "a condition no row meets (wage > 100)",
        "a frame of no rows",
    );
    insta::assert_snapshot!("where_notes", without_format_notes(&stderr));
    // Opaque and every other column, and the frame's metadata, come through a selection.
    let (code, stdout, stderr) = go(
        "let d = import(\"data/infinities.csv\")\nd.where(finite > 1)\nd.where(finite > 1).describe()\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert!(
        stdout.starts_with("frame: 2 rows × 5 variables\n"),
        "{stdout}"
    );
    assert!(
        stdout.contains("\n  1    Inf    -Inf    Inf          NA        2\n  2      2       2   -Inf          NA        3\n"),
        "{stdout}"
    );
}

#[test]
fn where_refuses_what_is_not_a_condition() {
    let mut all = String::new();
    for script in [
        "let w = import(\"data/wages.csv\")\nw.where(hours)\n",
        "let w = import(\"data/wages.csv\")\nw.where(true)\n",
        "let w = import(\"data/wages.csv\")\nw.where(NA)\n",
        "let w = import(\"data/wages.csv\")\nw.where(hour > 36)\n",
        "let w = import(\"data/wages.csv\")\nlet o = import(\"data/one_row.csv\")\nw.where(o[\"x\"] > 1)\n",
        "let w = import(\"data/wages.csv\")\nw.where(hours == to(NA, Float)).n_rows()\n",
    ] {
        let (code, stdout, stderr) = go(script);
        if script.contains("== to(NA") {
            // A comparison with a value that is NA is NA in every row: all dropped, with the
            // note. (The literal, `hours == NA`, is the checker's Z0226 from release 0.8.0,
            // step 8l.)
            assert_eq!(code, 0, "{stderr}");
            assert_eq!(stdout, "0\n");
            all.push_str(&without_format_notes(&stderr));
        } else {
            assert_eq!(code, 1, "{script}");
            all.push_str(&without_format_notes(&stderr));
        }
        all.push('\n');
    }
    assert_eq!(all.matches("error[Z0203]").count(), 3, "{all}");
    assert!(
        all.contains("error[Z0101]: no variable `hour` in `w`"),
        "{all}"
    );
    assert!(all.contains("error[Z0217]"), "{all}");
    let edge = zeff_validation::check("where", REFERENCE, "edge cases");
    edge.edge(
        "a condition that is a number variable, a single Bool or NA",
        "refused, Z0203, each of the three",
    );
    edge.edge(
        "a variable that is not there (hour for hours)",
        "refused, Z0101: no variable `hour` in `w`",
    );
    edge.edge(
        "a condition built from a column of another frame, of another length",
        "refused, Z0217",
    );
    edge.edge(
        "a comparison with a value that is NA (hours == to(NA, Float))",
        "NA in every row: no row is kept",
    );
    insta::assert_snapshot!("where_refusals", all);
}

#[test]
fn a_name_that_is_both_a_variable_and_a_binding_is_the_variable_with_a_warning() {
    let (code, stdout, stderr) =
        go("let w = import(\"data/wages.csv\")\nlet hours = 0\nw.where(hours > 36).n_rows()\n");
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, "1\n");
    assert!(
        stderr.contains(
            "warning[W0102]: `hours` is both a variable of w and a binding. The variable was used (line 3)"
        ),
        "{stderr}"
    );
    insta::assert_snapshot!("variable_and_binding", without_format_notes(&stderr));
}

#[test]
fn select_drop_and_rename_choose_and_name_variables() {
    let (code, stdout, stderr) = go(
        "let w = import(\"data/wages.csv\")\nw.select([hours, id]).variables()\nw.select(wage).variables()\nw.select(wage..hours).variables()\nw.select([id, id..wage]).variables()\n\
         w.drop(hours).variables()\nw.drop([id, hours]).variables()\nw.drop(id..hours).n_cols()\nw.rename(pay = wage, worker = id).variables()\nw.rename(pay = wage).mean(pay)\nw.select(hours).where(hours > 36)\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        stdout,
        "[\"hours\", \"id\"]\n[\"wage\"]\n[\"wage\", \"hours\"]\n[\"id\", \"wage\"]\n[\"id\", \"wage\", \"name\"]\n[\"wage\", \"name\"]\n1\n[\"worker\", \"pay\", \"hours\", \"name\"]\n24.53333\nframe: 1 row × 1 variable\n\n      hours\n  1      40\n"
    );
    let mut all = String::new();
    for script in [
        "let w = import(\"data/wages.csv\")\nw.select(wge)\n",
        "let w = import(\"data/wages.csv\")\nw.drop([id, Hours])\n",
        "let w = import(\"data/wages.csv\")\nw.select(hours..id)\n",
        "let w = import(\"data/wages.csv\")\nw.rename(wage = id)\n",
        "let w = import(\"data/wages.csv\")\nw.rename(pay = wge)\n",
        "let w = import(\"data/wages.csv\")\nw.rename(pay = \"wage\")\n",
        "let w = import(\"data/wages.csv\")\nw.select(\"wage\")\n",
    ] {
        let (code, _, stderr) = go(script);
        assert_eq!(code, 1, "{script}");
        all.push_str(&without_format_notes(&stderr));
        all.push('\n');
    }
    insta::assert_snapshot!("select_drop_rename_errors", all);
}

#[test]
fn the_edge_case_datasets() {
    let (code, stdout, stderr) = go(
        "let e = import(\"data/empty.csv\", types: {x: Float, y: Bool})\ne.where(x > 1).n_rows()\ne.head(3).n_rows()\ne.select(y).variables()\n\
         let a = import(\"data/all_na.csv\", types: {x: Float, y: Int, z: Str})\na.where(x > 1).n_rows()\na.where(is_missing(x)).n_rows()\n\
         let o = import(\"data/one_row.csv\")\no.where(flag)\no.tail(5).n_rows()\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        stdout,
        "0\n0\n[\"y\"]\n0\n3\nframe: 1 row × 3 variables\n\n       x     y   flag\n  1   42   3.5   true\n1\n"
    );
    let on = |function: &str, dataset: &str| zeff_validation::check(function, REFERENCE, dataset);
    on("where", "empty").edge("a frame of no rows", "a frame of no rows");
    on("head", "empty").edge("head(3) of a frame of no rows", "a frame of no rows");
    on("select", "empty").edge(
        "select(y) on a frame of no rows",
        "the variable y, and no rows",
    );
    on("where", "all_na").edge(
        "a condition on a variable missing in every row (x > 1)",
        "no row is kept",
    );
    on("where", "all_na").edge("is_missing(x), every value missing", "the 3 rows");
    on("where", "one_row").edge("a Bool variable that is true in the one row", "the row");
    on("tail", "one_row").edge("tail(5) of a frame of one row", "the row");
    insta::assert_snapshot!("edge_case_notes", without_format_notes(&stderr));
}

/// The plain boundaries of `head`, `tail`, `select`, `drop` and `rename`, each asserted by
/// its code and its reason, or by what it gives, and entered in the validation record as an
/// edge case: the stored outputs above hold their every word, and a reader of the record needs
/// them said.
#[test]
fn the_boundaries_say_their_code_and_their_reason() {
    let wages = "let w = import(\"data/wages.csv\")\n";
    for (function, call, code, phrase) in [
        ("head", "w.head(-1)", "Z0401", "`n:` of `head` cannot be -1"),
        ("head", "w.head(NA)", "Z0401", "`n:` of `head` cannot be NA"),
        ("tail", "w.tail(-1)", "Z0401", "`n:` of `tail` cannot be -1"),
        (
            "tail",
            "w.tail(n: 2.5)",
            "Z0401",
            "`n` of `tail` must be an Int, but this is a Float",
        ),
        (
            "select",
            "w.select(wge)",
            "Z0101",
            "no variable `wge` in `w`",
        ),
        (
            "select",
            "w.select(Wage)",
            "Z0102",
            "no variable `Wage` in `w`. Names are case-sensitive",
        ),
        (
            "select",
            "w.select(hours..id)",
            "Z0401",
            "the range `hours..id` runs backwards",
        ),
        ("drop", "w.drop(wge)", "Z0101", "no variable `wge` in `w`"),
        (
            "drop",
            "w.drop([id, Hours])",
            "Z0102",
            "no variable `Hours` in `w`. Names are case-sensitive",
        ),
        (
            "rename",
            "w.rename(wage = id)",
            "Z0401",
            "`rename` would give two variables of w the name `wage`",
        ),
        (
            "rename",
            "w.rename(pay = wge)",
            "Z0101",
            "no variable `wge` in `w`",
        ),
        (
            "rename",
            "w.rename(pay = wage, pay = hours)",
            "Z0405",
            "`pay` is defined twice",
        ),
    ] {
        let (exit, _, stderr) = go(&format!("{wages}{call}\n"));
        assert_eq!(exit, 1, "{call}\n{stderr}");
        assert!(
            stderr.contains(&format!("error[{code}]")),
            "{call}\n{stderr}"
        );
        assert!(stderr.contains(phrase), "{call}\n{stderr}");
        zeff_validation::check(function, REFERENCE, "edge cases")
            .edge(call, &format!("refused, {code}: {phrase}"));
    }

    // What is allowed at the edge, on the small file of three rows and four variables.
    let (code, stdout, stderr) = go(&format!(
        "{wages}w.tail(0).n_rows()\nw.drop(id..name).n_rows()\nw.drop(id..name).n_cols()\nw.select(id..name).n_cols()\nw.select([id, id]).variables()\nw.rename(Wage = wage).variables()\n"
    ));
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        stdout,
        "0\n3\n0\n4\n[\"id\"]\n[\"id\", \"Wage\", \"hours\", \"name\"]\n"
    );
    let edge = |function: &str| zeff_validation::check(function, REFERENCE, "edge cases");
    edge("tail").edge("tail(0)", "a frame of no rows");
    edge("drop").edge(
        "every variable dropped (id..name)",
        "a frame of the 3 rows and no variable",
    );
    edge("select").edge("every variable selected (id..name)", "the 4 variables");
    edge("select").edge("a variable named twice ([id, id])", "the variable once");
    edge("rename").edge(
        "a new name that differs only in case (Wage for wage)",
        "the variable takes the name, in its place",
    );

    // And on the file of no rows: the names change all the same.
    let (code, stdout, stderr) = go(
        "let e = import(\"data/empty.csv\")\ne.drop(x).variables()\ne.rename(z = x).variables()\ne.tail(2).n_rows()\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, "[\"y\"]\n[\"z\", \"y\"]\n0\n");
    let on_empty = |function: &str| zeff_validation::check(function, REFERENCE, "empty");
    on_empty("drop").edge("drop(x) on a frame of no rows", "the variable y is left");
    on_empty("rename").edge(
        "rename(z = x) on a frame of no rows",
        "the variables z and y",
    );
    on_empty("tail").edge("tail(2) of a frame of no rows", "a frame of no rows");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(12)))]

    #[test]
    fn where_and_its_negation_partition_the_rows_that_are_not_na(values in prop::collection::vec(prop::option::of(0i64..10), 1..12), cut in 0i64..10) {
        // Two columns, so that a row with a missing value is never a blank line, which the
        // reader skips.
        let csv: String = std::iter::once("id,x".to_string())
            .chain(values.iter().enumerate().map(|(i, v)| format!("{},{}", i + 1, v.map_or(String::new(), |i| i.to_string()))))
            .collect::<Vec<_>>()
            .join("\n") + "\n";
        let script = format!(
            "let d = import(\"data/p.csv\", types: {{id: Int, x: Int}})\nd.where(x > {cut}).n_rows()\nd.where(!(x > {cut})).n_rows()\nd.where(is_missing(x)).n_rows()\nd.head(3).n_rows()\n"
        );
        let outcome = run_with(&[("data/p.csv", csv.as_bytes())], &script);
        prop_assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
        let above = values.iter().flatten().filter(|&&v| v > cut).count();
        let below = values.iter().flatten().filter(|&&v| v <= cut).count();
        let missing = values.iter().filter(|v| v.is_none()).count();
        let expected = format!("{above}\n{below}\n{missing}\n{}\n", values.len().min(3));
        prop_assert_eq!(outcome.output.stdout, expected);
    }
}
