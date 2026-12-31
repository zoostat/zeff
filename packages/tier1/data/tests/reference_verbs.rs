//! `select`, `drop`, `rename`, `add`, `update` and `label` against R (testing handbook, section
//! 1.1; release 0.10.0, step 46b2): what base R gives for each on `tests/datasets/wages.csv` and
//! on `wages_large.csv`, written by `tests/reference/r/frames.R` into
//! `tests/reference/r/frames.json`, and held here exactly.
//!
//! The verbs are of the exact class, so every comparison is of things equal or not: names,
//! counts, whole numbers, and values at the 15 digits the reference file writes. A variable of
//! 1,200 rows is compared by its first twenty values, its last ten, its count of `NA` and one
//! whole number that every row enters (the sum of the values in hundredths, each rounded).
//! Each comparison is entered in the validation record as it is asserted. The boundaries of
//! these verbs are in `verbs.rs`, `verbs2.rs` and `labels.rs`.

use serde_json::Value as Json;
use zeff_testkit::{root, run};
use zeff_validation::Check;

/// The reference file of this file, as the validation record names it.
const REFERENCE: &str = "r/frames.json";

/// The two files of the reference, as the reference names them and as a script reads them.
const FILES: [(&str, &str); 2] = [
    ("wages", "data/wages.csv"),
    ("wages_large", "data/wages_large.csv"),
];

fn go(script: &str) -> (i32, String, String) {
    let outcome = run(script);
    (
        outcome.exit_code,
        outcome.output.stdout,
        outcome.output.stderr,
    )
}

fn reference() -> Json {
    let text = std::fs::read_to_string(root().join("tests/reference/r/frames.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

/// An array of the reference as texts: a text as it is, a number as it is written.
fn strings(value: &Json) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_string))
        .collect()
}

fn whole_numbers(value: &Json) -> Vec<i64> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_i64().unwrap())
        .collect()
}

/// A whole number a script printed on a line of its own.
fn whole(line: Option<&str>) -> i64 {
    let line = line.expect("a line with a whole number");
    line.parse()
        .unwrap_or_else(|_| panic!("not a whole number: {line}"))
}

/// The lines up to the line a script printed with `print("--")`, which is taken too.
fn up_to_the_rule<'a>(lines: &mut impl Iterator<Item = &'a str>) -> Vec<String> {
    lines
        .by_ref()
        .take_while(|l| *l != "--")
        .map(str::to_string)
        .collect()
}

/// The script line that prints every value of a variable of the frame bound to `frame`, each
/// in full (the shortest text that reads back to the same number), one to a line.
fn print_every_value(frame: &str, var: &str, rows: i64) -> String {
    format!("for i in 1..{rows} {{ print(to({frame}[\"{var}\"][i], Str)) }}\n")
}

/// The next `rows` lines: the values one loop of `print_every_value` printed.
fn take_values<'a>(lines: &mut impl Iterator<Item = &'a str>, rows: i64) -> Vec<String> {
    (0..rows)
        .map(|_| lines.next().expect("a value").to_string())
        .collect()
}

/// A number at the 15 significant digits the reference file writes, or `NA`: the engine's
/// value, printed in full, and R's text are both brought to this one form and compared as
/// texts.
fn at_15_digits(text: &str) -> String {
    if text == "NA" {
        return "NA".to_string();
    }
    let value: f64 = text
        .parse()
        .unwrap_or_else(|_| panic!("not a number: {text}"));
    format!("{value:.14e}")
}

fn all_at_15_digits(texts: &[String]) -> Vec<String> {
    texts.iter().map(|t| at_15_digits(t)).collect()
}

/// The first twenty of the values, or all of them where there are fewer.
fn first_20(values: &[String]) -> &[String] {
    &values[..values.len().min(20)]
}

/// The last ten of the values, or all of them where there are fewer.
fn last_10(values: &[String]) -> &[String] {
    &values[values.len().saturating_sub(10)..]
}

/// Holds a number variable, every value of it as the engine printed it, to what `values_of`
/// of the R script wrote: the first twenty and the last ten at 15 digits, the count of `NA`,
/// and the sum of the values times the scale, each rounded to a whole number. Four
/// comparisons.
fn compare_values(check: &Check, what: &str, got: &[String], expected: &Json) {
    check.same(
        &format!("{what}: the first twenty values"),
        &all_at_15_digits(first_20(got)),
        &all_at_15_digits(&strings(&expected["first_20"])),
    );
    check.same(
        &format!("{what}: the last ten values"),
        &all_at_15_digits(last_10(got)),
        &all_at_15_digits(&strings(&expected["last_10"])),
    );
    let missing = got.iter().filter(|v| *v == "NA").count() as i64;
    check.same(
        &format!("{what}: the count of NA"),
        &missing,
        &expected["n_missing"].as_i64().unwrap(),
    );
    let scale = expected["scale"].as_i64().unwrap();
    let scaled_sum: i64 = got
        .iter()
        .filter(|v| *v != "NA")
        .map(|v| (v.parse::<f64>().unwrap() * scale as f64).round() as i64)
        .sum();
    check.same(
        &format!("{what}: the sum of every value times {scale}, each rounded"),
        &scaled_sum,
        &expected["scaled_sum"].as_i64().unwrap(),
    );
}

/// Holds a true-or-false variable to what `truth_of` of the R script wrote: the first twenty
/// values and the counts of true, of false and of `NA`. Four comparisons.
fn compare_truth(check: &Check, what: &str, got: &[String], expected: &Json) {
    check.same(
        &format!("{what}: the first twenty values"),
        first_20(got),
        &strings(&expected["first_20"])[..],
    );
    for (value, key, name) in [
        ("true", "n_true", "true"),
        ("false", "n_false", "false"),
        ("NA", "n_missing", "NA"),
    ] {
        let count = got.iter().filter(|v| *v == value).count() as i64;
        check.same(
            &format!("{what}: the count of {name}"),
            &count,
            &expected[key].as_i64().unwrap(),
        );
    }
}

// ----- select, drop and rename -----

/// Each call gives a frame whose rows, variables in order, values present in each variable
/// and sums of the whole-number variables are those of R's frame: `d[, vars]` for `select`,
/// the frame without the columns for `drop`, `names<-` for `rename`.
#[test]
fn select_drop_and_rename_agree_with_r_on_both_files() {
    let r = reference();
    let cases = [
        ("select", "wages", "hours_id", "select([hours, id])"),
        ("select", "wages", "wage", "select(wage)"),
        ("select", "wages", "wage_to_hours", "select(wage..hours)"),
        (
            "select",
            "wages_large",
            "educ_id_wage",
            "select([educ, id, wage])",
        ),
        ("select", "wages_large", "region", "select(region)"),
        (
            "select",
            "wages_large",
            "wage_to_female",
            "select(wage..female)",
        ),
        ("drop", "wages", "hours", "drop(hours)"),
        ("drop", "wages", "id_name", "drop([id, name])"),
        ("drop", "wages", "id_to_wage", "drop(id..wage)"),
        ("drop", "wages_large", "hours", "drop(hours)"),
        ("drop", "wages_large", "id_region", "drop([id, region])"),
        (
            "drop",
            "wages_large",
            "hours_to_region",
            "drop(hours..region)",
        ),
        ("rename", "wages", "pay_for_wage", "rename(pay = wage)"),
        (
            "rename",
            "wages",
            "worker_for_id_and_week_for_hours",
            "rename(worker = id, week = hours)",
        ),
        (
            "rename",
            "wages_large",
            "pay_for_wage",
            "rename(pay = wage)",
        ),
        (
            "rename",
            "wages_large",
            "worker_for_id_and_week_for_hours",
            "rename(worker = id, week = hours)",
        ),
    ];
    for (function, dataset, key, call) in cases {
        let expected = &r["datasets"][dataset][function][key];
        assert!(expected.is_object(), "{function} on {dataset}: {key}");
        let file = FILES.iter().find(|(name, _)| *name == dataset).unwrap().1;
        let variables = strings(&expected["variables"]);
        let whole_variables = strings(&expected["whole"]);
        let mut script = format!(
            "let d = import(\"{file}\")\nlet s = d.{call}\ns.n_rows()\ns.n_cols()\ns.variables()\nprint(\"--\")\n"
        );
        for variable in &variables {
            script.push_str(&format!("s.where(!is_missing({variable})).n_rows()\n"));
        }
        for variable in &whole_variables {
            script.push_str(&format!("s.sum({variable})\n"));
        }
        let (code, stdout, stderr) = go(&script);
        assert_eq!(code, 0, "{call} on {dataset}: {stderr}");
        let spread = zeff_testkit::spread(&stdout);
        let mut lines = spread.iter().map(String::as_str);
        let check = zeff_validation::check(function, REFERENCE, dataset);
        check.same(
            &format!("{call}: the rows"),
            &whole(lines.next()),
            &expected["n_rows"].as_i64().unwrap(),
        );
        check.same(
            &format!("{call}: the count of the variables"),
            &whole(lines.next()),
            &expected["n_cols"].as_i64().unwrap(),
        );
        check.same(
            &format!("{call}: the names of the variables, in order"),
            &up_to_the_rule(&mut lines),
            &variables,
        );
        let present: Vec<i64> = variables.iter().map(|_| whole(lines.next())).collect();
        check.same(
            &format!("{call}: the values present in each variable"),
            &present,
            &whole_numbers(&expected["non_missing"]),
        );
        if !whole_variables.is_empty() {
            let sums: Vec<i64> = whole_variables
                .iter()
                .map(|_| whole(lines.next()))
                .collect();
            check.same(
                &format!("{call}: the sum of each variable of whole numbers"),
                &sums,
                &whole_numbers(&expected["whole_sums"]),
            );
        }
        assert_eq!(lines.next(), None, "{call} on {dataset}");
    }
}

// ----- add -----

/// New variables as R computes them: a product that is `NA` where `hours` is, a later
/// definition that uses an earlier one, whole numbers with and without `NA`, a comparison with
/// and without `NA`, and a definition that replaces the variable of its name.
/// Holds a text variable, every value of it as the engine printed it, to what `text_of` of the
/// R script wrote: the first twenty values, the last ten and the count of `NA`. Three
/// comparisons.
fn compare_text(check: &Check, what: &str, got: &[String], expected: &Json) {
    check.same(
        &format!("{what}: the first twenty values"),
        first_20(got),
        &strings(&expected["first_20"])[..],
    );
    check.same(
        &format!("{what}: the last ten values"),
        last_10(got),
        &strings(&expected["last_10"])[..],
    );
    let missing = got.iter().filter(|v| *v == "NA").count() as i64;
    check.same(
        &format!("{what}: the count of NA"),
        &missing,
        &expected["n_missing"].as_i64().unwrap(),
    );
}

/// `values` (open decision #253; release 0.12.0, step 6b) against R's `d$x`: every variable of
/// both files taken out of the frame, a number variable held as `values_of` wrote it and a
/// text or true-or-false variable as `text_of` did (R reads `true` and `false` of the large
/// file as text, and Zeff writes a Bool so).
#[test]
fn values_agrees_with_r_on_both_files() {
    let r = reference();
    for (dataset, file) in FILES {
        let rows = r["datasets"][dataset]["n_rows"].as_i64().unwrap();
        let variables = strings(&r["datasets"][dataset]["variables"]);
        let expected = &r["datasets"][dataset]["values"];
        let mut script = format!("let d = import(\"{file}\")\n");
        for (at, variable) in variables.iter().enumerate() {
            script.push_str(&format!(
                "let c{at} = d.values({variable})\nlen(c{at})\nfor i in 1..{rows} {{ print(to(c{at}[i], Str)) }}\n"
            ));
        }
        let (code, stdout, stderr) = go(&script);
        assert_eq!(code, 0, "{dataset}: {stderr}");
        let mut lines = stdout.lines();
        let check = zeff_validation::check("values", REFERENCE, dataset);
        let mut numbers = 0;
        for variable in &variables {
            check.same(
                &format!("{variable}: the length of the column"),
                &whole(lines.next()),
                &rows,
            );
            let got = take_values(&mut lines, rows);
            let what = format!("d${variable}");
            if expected[variable.as_str()].get("scale").is_some() {
                compare_values(&check, &what, &got, &expected[variable.as_str()]);
                numbers += 1;
            } else {
                compare_text(&check, &what, &got, &expected[variable.as_str()]);
            }
        }
        assert_eq!(lines.next(), None, "{dataset}");
        // Both kinds were met: the numbers of each file, and its text.
        assert!(numbers >= 3 && numbers < variables.len(), "{dataset}");
    }
}

#[test]
fn add_agrees_with_r_on_both_files() {
    let r = reference();
    for (dataset, file) in FILES {
        let rows = r["datasets"][dataset]["n_rows"].as_i64().unwrap();
        let expected = &r["datasets"][dataset]["add"];
        let numbers = ["pay", "double", "twice", "following"];
        let truths = ["high", "long"];
        let mut script = format!(
            "let d = import(\"{file}\")\nlet a = d.add(pay = wage * hours, double = pay * 2, twice = hours * 2, following = id + 1, high = wage > 20, long = hours > 36)\na.n_rows()\na.variables()\nprint(\"--\")\n"
        );
        for variable in numbers.iter().chain(&truths) {
            script.push_str(&print_every_value("a", variable, rows));
        }
        script.push_str("let t = d.add(wage = wage / 10)\nt.variables()\nprint(\"--\")\n");
        script.push_str(&print_every_value("t", "wage", rows));
        let (code, stdout, stderr) = go(&script);
        assert_eq!(code, 0, "{dataset}: {stderr}");
        let spread = zeff_testkit::spread(&stdout);
        let mut lines = spread.iter().map(String::as_str);
        let check = zeff_validation::check("add", REFERENCE, dataset);
        check.same(
            "the rows after six definitions",
            &whole(lines.next()),
            &rows,
        );
        check.same(
            "the names of the variables after six definitions, in order",
            &up_to_the_rule(&mut lines),
            &strings(&expected["variables"]),
        );
        for (variable, definition) in numbers.iter().zip([
            "pay = wage * hours",
            "double = pay * 2, after pay",
            "twice = hours * 2",
            "following = id + 1",
        ]) {
            compare_values(
                &check,
                definition,
                &take_values(&mut lines, rows),
                &expected[*variable],
            );
        }
        for (variable, definition) in truths.iter().zip(["high = wage > 20", "long = hours > 36"]) {
            compare_truth(
                &check,
                definition,
                &take_values(&mut lines, rows),
                &expected[*variable],
            );
        }
        let replaced = &expected["wage_over_10"];
        check.same(
            "wage = wage / 10: the names of the variables, the variable replaced in its place",
            &up_to_the_rule(&mut lines),
            &strings(&replaced["variables"]),
        );
        compare_values(
            &check,
            "wage = wage / 10",
            &take_values(&mut lines, rows),
            replaced,
        );
        assert_eq!(lines.next(), None, "{dataset}");
    }
}

// ----- update -----

/// The count in the note `update` writes of the rows where its condition was `NA`, or nought
/// where it writes none.
fn rows_left_unchanged(stderr: &str) -> i64 {
    stderr
        .lines()
        .find(|l| l.starts_with("note: ") && l.contains(" left unchanged"))
        .map_or(0, |l| {
            let count = l["note: ".len()..].split(' ').next().unwrap();
            count
                .replace(',', "")
                .parse()
                .unwrap_or_else(|_| panic!("no count in the note: {l}"))
        })
}

/// The values after each replacement as R's `x[hit] <- value` gives them, where `hit` is the
/// rows whose condition is true: a row where the condition is `NA` is left as it was, and the
/// note counts those rows. The rows whose value changed are counted from the variable before
/// and after.
#[test]
fn update_agrees_with_r_on_both_files() {
    let r = reference();
    let cases = [
        (
            "hours_40_where_missing",
            "update(hours = 40, where: is_missing(hours))",
            "hours",
        ),
        (
            "wage_doubled_where_hours_over_36",
            "update(wage = wage * 2, where: hours > 36)",
            "wage",
        ),
        (
            "wage_0_where_hours_over_40",
            "update(wage = 0, where: hours > 40)",
            "wage",
        ),
        (
            "wage_na_where_wage_over_30",
            "update(wage = NA, where: wage > 30)",
            "wage",
        ),
        (
            "hours_plus_1_everywhere",
            "update(hours = hours + 1)",
            "hours",
        ),
    ];
    for (dataset, file) in FILES {
        let rows = r["datasets"][dataset]["n_rows"].as_i64().unwrap();
        let check = zeff_validation::check("update", REFERENCE, dataset);
        for (key, call, variable) in cases {
            let expected = &r["datasets"][dataset]["update"][key];
            assert!(expected.is_object(), "{dataset}: {key}");
            let script = format!(
                "let d = import(\"{file}\")\nlet u = d.{call}\nu.n_rows()\n{}{}",
                print_every_value("d", variable, rows),
                print_every_value("u", variable, rows),
            );
            let (code, stdout, stderr) = go(&script);
            assert_eq!(code, 0, "{call} on {dataset}: {stderr}");
            let spread = zeff_testkit::spread(&stdout);
            let mut lines = spread.iter().map(String::as_str);
            assert_eq!(whole(lines.next()), rows, "{call} on {dataset}");
            let before = take_values(&mut lines, rows);
            let after = take_values(&mut lines, rows);
            assert_eq!(lines.next(), None, "{call} on {dataset}");
            compare_values(&check, call, &after, expected);
            let changed = before.iter().zip(&after).filter(|(b, a)| b != a).count() as i64;
            check.same(
                &format!("{call}: the rows whose value changed"),
                &changed,
                &expected["changed"].as_i64().unwrap(),
            );
            check.same(
                &format!("{call}: the rows where the condition is NA, in the note"),
                &rows_left_unchanged(&stderr),
                &expected["na_left"].as_i64().unwrap(),
            );
        }
    }
}

// ----- label -----

/// Value labels against R's `factor(x, levels = codes, labels = labels)`, the factor of the
/// help page: the category made of the labelled variable has the labels as its levels in code
/// order, whatever order the mapping was written in; a label whose code no row holds is a
/// level with no row; `NA`, and a code with no label, have no level; and the variable itself
/// holds its numbers as before.
#[test]
fn value_labels_agree_with_the_factor_r_makes_on_both_files() {
    let r = reference();
    let cases = [
        ("wages", "hours"),
        ("wages", "id"),
        ("wages_large", "educ"),
        ("wages_large", "hours"),
    ];
    for (dataset, variable) in cases {
        let rows = r["datasets"][dataset]["n_rows"].as_i64().unwrap();
        let expected = &r["datasets"][dataset]["label"][variable];
        assert!(expected.is_object(), "{dataset}: {variable}");
        let file = FILES.iter().find(|(name, _)| *name == dataset).unwrap().1;
        // The mapping as the reference file gives it, in the order given.
        let pairs: Vec<String> = whole_numbers(&expected["given"]["codes"])
            .iter()
            .zip(strings(&expected["given"]["labels"]))
            .map(|(code, label)| format!("{code} => {label:?}"))
            .collect();
        let call = format!("label({variable}, [{}])", pairs.join(", "));
        let script = format!(
            "let d = import(\"{file}\")\nlet l = d.{call}\nlevels(category(l[\"{variable}\"]))\nprint(\"--\")\nlet c = frame(code = to(category(l[\"{variable}\"]), Int))\n{}l.where(is_missing({variable})).n_rows()\nl.sum({variable})\n",
            print_every_value("c", "code", rows),
        );
        let (code, stdout, stderr) = go(&script);
        assert_eq!(code, 0, "{call} on {dataset}: {stderr}");
        let spread = zeff_testkit::spread(&stdout);
        let mut lines = spread.iter().map(String::as_str);
        let check = zeff_validation::check("label", REFERENCE, dataset);
        let levels = up_to_the_rule(&mut lines);
        check.same(
            &format!("{call}: the labels as the levels of the category, in code order"),
            &levels,
            &strings(&expected["levels"]),
        );
        let codes = take_values(&mut lines, rows);
        check.same(
            &format!("{call}: the level of each of the first twenty rows"),
            first_20(&codes),
            &strings(&expected["first_20"])[..],
        );
        let counts: Vec<i64> = (1..=levels.len())
            .map(|level| codes.iter().filter(|c| **c == level.to_string()).count() as i64)
            .collect();
        check.same(
            &format!("{call}: the rows of each label"),
            &counts,
            &whole_numbers(&expected["counts"]),
        );
        let without = codes.iter().filter(|c| *c == "NA").count() as i64;
        check.same(
            &format!("{call}: the rows with no level, NA or a code with no label"),
            &without,
            &expected["n_without_level"].as_i64().unwrap(),
        );
        check.same(
            &format!("{call}: the rows where the variable is NA, as before"),
            &whole(lines.next()),
            &expected["n_missing"].as_i64().unwrap(),
        );
        check.same(
            &format!("{call}: the sum of the variable, which holds its numbers as before"),
            &whole(lines.next()),
            &expected["sum"].as_i64().unwrap(),
        );
        assert_eq!(lines.next(), None, "{call} on {dataset}");
    }
}
