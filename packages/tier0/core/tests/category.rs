//! `category`, `levels` and `base` (Language Reference, sections 4.2 and 3.7; release 0.4.0,
//! step 5): against R's `factor`, `relevel` and codes in the C locale, on the edge-case datasets
//! and the shipped labelled variables, with the round-trip properties and every message.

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

fn r_reference() -> Json {
    let path = root().join("tests/reference/r/types.json");
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap()
}

fn strings(value: &Json) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_string))
        .collect()
}

/// The lines a script printed, a printed list spread into its items one to a line
/// (`zeff_testkit::spread`), since what is compared is the values and not the layout.
fn lines(text: &str) -> Vec<String> {
    zeff_testkit::spread(text)
}

/// The file R's factors, codes and levels were written to.
const REFERENCE: &str = "r/types.json";

/// An entry of the validation record: a function of this file, against R, on a dataset.
fn record(function: &str, dataset: &str) -> zeff_validation::Check {
    zeff_validation::check(function, REFERENCE, dataset)
}

// ----- reference: R's factor, codes and relevel in the C locale -----

#[test]
fn levels_and_codes_agree_with_r_in_the_c_locale() {
    let json = r_reference();
    let c = &json["categories"];
    let script = "let u = import(\"data/unicode_labels.csv\")\nlet city = category(u[\"city\"])\nlevels(city)\nto(city, Int)\n\
        let w = import(\"data/wages_large.csv\")\nlet region = category(w[\"region\"])\nlevels(region)\nto(region, Int)\nlevels(base(region, \"Zürich\"))\n\
        let g = category(frame(g = [3, 1, 2, 1, 3])[\"g\"])\nlevels(g)\nto(g, Int)\n";
    let (code, stdout, stderr) = go(script);
    assert_eq!(code, 0, "{stderr}");
    let out = lines(&stdout);
    let city_levels = strings(&c["city_levels"]);
    assert_eq!(
        &out[..city_levels.len()],
        &city_levels[..],
        "the levels of city"
    );
    // For the validation record: each answer of R's is entered under the function that gave
    // it, as it is asserted. The codes are those `category` gave the rows, read with `to`.
    record("levels", "unicode_labels").agreed("the levels of city, in code-point order", 1);
    let mut at = city_levels.len();
    assert_eq!(out[at], "Column<Int>: 4 values");
    at += 1;
    assert_eq!(
        &out[at..at + 4],
        &strings(&c["city_codes"])[..],
        "the codes of city"
    );
    record("category", "unicode_labels").agreed("the code of each row of city", 4);
    at += 4;
    let region_levels = strings(&c["region_levels"]);
    assert_eq!(
        &out[at..at + region_levels.len()],
        &region_levels[..],
        "the levels of region"
    );
    record("levels", "wages_large").agreed("the levels of region, in code-point order", 1);
    at += region_levels.len();
    assert_eq!(out[at], "Column<Int>: 1,200 values");
    at += 1;
    assert_eq!(
        &out[at..at + 20],
        &strings(&c["region_first_codes"])[..],
        "the first codes of region"
    );
    record("category", "wages_large").agreed("the codes of the first twenty rows of region", 20);
    at += 101; // the hundred codes printed and the line counting the rest
    let relevel = strings(&c["region_relevel"]);
    assert_eq!(&out[at..at + relevel.len()], &relevel[..], "relevel");
    record("base", "wages_large").agreed(
        "the levels of region with Zürich first, as R's relevel orders them",
        1,
    );
    at += relevel.len();
    assert_eq!(
        &out[at..at + 3],
        &strings(&c["numeric_levels"])[..],
        "numeric levels"
    );
    record("levels", "the numbers 3, 1, 2, 1, 3")
        .agreed("the levels, in the order of the numbers", 1);
    at += 4;
    assert_eq!(
        &out[at..at + 5],
        &strings(&c["numeric_codes"])[..],
        "numeric codes"
    );
    record("category", "the numbers 3, 1, 2, 1, 3").agreed("the code of each row", 5);
}

// ----- edge cases -----

#[test]
fn categories_on_the_edge_cases_and_the_shipped_labels() {
    let script = "let e = import(\"data/empty.csv\")\nlevels(category(e[\"x\"]))\nn_distinct(category(e[\"x\"]))\n\
        let na = import(\"data/all_na.csv\", types: {x: Str})\nlevels(category(na[\"x\"]))\nlevels(category(na[\"x\"], levels: [\"a\"]))\n\
        let one = import(\"data/one_row.csv\")\nlevels(category(one[\"y\"]))\n\
        let m = import(\"data/magnitudes.csv\")\nlevels(category(m[\"tiny\"]))\n\
        let w = dataset(wages).head(12)\nlevels(category(w[\"female\"]))\nto(category(w[\"female\"]), Int)\nlevels(category(w[\"union\"], ordered: true))\n\
        let i = w.add(i = category(industry, levels: [\"Retail\", \"Mining\"]))\ni.describe()\nlevels(i[\"i\"])\n\
        let s = w.add(s = category(industry, contrast: sum)).add(b = base(s, \"Mining\"))\nlevels(s[\"b\"])\nto(s[\"b\"], Str) == to(s[\"s\"], Str)\n\
        w.add(c = category(to(educ, Float), levels: [16, 12, 17]))[\"c\"]\n";
    let (code, stdout, stderr) = go(script);
    assert_eq!(code, 0, "{stderr}");
    insta::assert_snapshot!(
        "edge_cases",
        format!(
            "{stdout}--- messages ---\n{}",
            without_format_notes(&stderr)
        )
    );
    // For the validation record: the stored output holds what the three functions give at
    // these boundaries, line for line.
    let category = record("category", "edge cases");
    category.edge("a variable of no rows (empty)", "a category of no level");
    category.edge(
        "a variable of NA only (all_na)",
        "a category of no level, or of the levels given with `levels:`",
    );
    category.edge(
        "values that are none of the levels given",
        "NA in those rows, and a warning that counts and names them, W0203",
    );
    category.edge(
        "a variable that is labelled (female of wages)",
        "the labels are the levels",
    );
    let levels = record("levels", "edge cases");
    levels.edge("a category of no rows", "an empty list");
    levels.edge("a category of one row (one_row)", "its one level");
    levels.edge(
        "a category given `levels:` in an order of its own",
        "the levels in the order given",
    );
    // `base` on a second variable: its answer is held by the stored output, R's by the test
    // above.
    zeff_validation::check(
        "base",
        zeff_validation::STORED,
        "the first twelve rows of wages",
    )
    .agreed(
        "industry with Mining as its base: Mining first, the other eleven levels in their order, and every row's label as it was",
        2,
    );
}

/// `base` on a second variable, a short one whose answer is plain to read: the level chosen
/// comes first, the others keep their order and the codes follow the new order. The output is
/// the one written here.
#[test]
fn base_puts_the_chosen_level_first_and_leaves_the_rest_in_their_order() {
    let (code, stdout, stderr) = go(
        "let f = frame(g = [\"b\", \"a\", \"c\", \"a\"])\nlet c = category(f[\"g\"])\nlevels(c)\nlevels(base(c, \"c\"))\nto(base(c, \"c\"), Int)\nlevels(base(c, \"a\"))\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stderr, "");
    assert_eq!(
        stdout,
        "[\"a\", \"b\", \"c\"]\n[\"c\", \"a\", \"b\"]\n\
         Column<Int>: 4 values\n[1] 3 2 1 2\n[\"a\", \"b\", \"c\"]\n"
    );
    let stored = zeff_validation::check("base", zeff_validation::STORED, "the texts b, a, c, a");
    stored.agreed(
        "the levels with c first, and the codes of the rows under them",
        2,
    );
    stored.on("edge cases").edge(
        "the level chosen is the base already",
        "the levels as they were",
    );
}

#[test]
fn an_identifier_categorised_is_warned_about() {
    // One level per row of the panel: worker × 100 + year is distinct for every row.
    let (code, stdout, stderr) =
        go("let w = dataset(wages).add(c = category(worker * 100 + year))\nn_distinct(w[\"c\"])\n");
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, "18412\n");
    insta::assert_snapshot!("many_levels", without_format_notes(&stderr));
    record("category", "edge cases").edge(
        "an identifier categorised (18,412 distinct values of wages)",
        "a category of 18,412 levels, and warning W0602 that an identifier may have been categorised",
    );
}

// ----- properties -----

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(40)))]

    /// The levels are the distinct texts in code-point order; the labels read back; `base` keeps
    /// every level and every row's label.
    #[test]
    fn levels_are_sorted_and_the_labels_read_back(texts in prop::collection::vec("[a-zA-Zé東]{1,3}", 1..12), first in 0usize..12) {
        let list = texts.iter().map(|t| format!("\"{t}\"")).collect::<Vec<_>>().join(", ");
        let chosen = &texts[first % texts.len()];
        let script = format!(
            "let f = frame(t = [{list}])\nlet c = category(f[\"t\"])\nlevels(c)\nto(c, Str) == f[\"t\"]\nlet b = base(c, \"{chosen}\")\nlevels(b)\nto(b, Str) == f[\"t\"]\nn_distinct(c)\n"
        );
        let (code, stdout, stderr) = go(&script);
        prop_assert_eq!(code, 0, "{}", stderr);
        let out = lines(&stdout);
        let mut expected: Vec<String> = texts.clone();
        expected.sort();
        expected.dedup();
        let n = expected.len();
        prop_assert_eq!(&out[..n], &expected[..]);
        let mut at = n;
        let header = if texts.len() == 1 { "Column<Bool>: 1 value".to_string() } else { format!("Column<Bool>: {} values", texts.len()) };
        prop_assert_eq!(&out[at], &header);
        at += 1;
        for row in &out[at..at + texts.len()] {
            prop_assert_eq!(row, "true");
        }
        at += texts.len();
        let mut relevelled = vec![chosen.clone()];
        relevelled.extend(expected.iter().filter(|l| *l != chosen).cloned());
        prop_assert_eq!(&out[at..at + n], &relevelled[..]);
        at += n + 1;
        for row in &out[at..at + texts.len()] {
            prop_assert_eq!(row, "true");
        }
        prop_assert_eq!(&out[at + texts.len()], &n.to_string());
    }
}

// ----- every message -----

#[test]
fn every_message() {
    let scripts = [
        "category(\"a\")\n",
        "let w = dataset(wages).head(3)\ncategory(w[\"wage\"] > 20)\n",
        "let w = dataset(wages).head(3)\ncategory(w[\"industry\"], levels: [\"Retail\", \"Retail\"])\n",
        "let w = dataset(wages).head(3)\ncategory(w[\"industry\"], levels: [\"Retail\", NA])\n",
        "let w = dataset(wages).head(3)\ncategory(w[\"industry\"], levels: [true])\n",
        "let w = dataset(wages).head(3)\ncategory(w[\"industry\"], levels: \"Retail\")\n",
        "let w = dataset(wages).head(3)\ncategory(w[\"industry\"], contrast: polynomial)\n",
        "let w = dataset(wages).head(3)\nlevels(w[\"wage\"])\n",
        "levels(3)\n",
        "let w = dataset(wages).head(3)\nbase(w[\"wage\"], \"Retail\")\n",
        "let w = dataset(wages).head(3)\nbase(w[\"industry\"], \"Retial\")\n",
        "let w = dataset(wages).head(3)\nbase(w[\"industry\"], \"Farming\")\n",
        "let w = dataset(wages).head(3)\nbase(w[\"industry\"], 2)\n",
        "let w = dataset(wages).head(12)\nlevels(category(w[\"industry\"], levels: [\"Retail\", \"Mining\"]))\n",
        "let w = dataset(wages).head(12)\nto(w[\"industry\"], Int)\n",
    ];
    let mut all = String::new();
    for script in scripts {
        let (code, stdout, stderr) = go(script);
        all.push_str(&format!(
            "> {script}{stdout}{}[exit {code}]\n\n",
            without_format_notes(&stderr)
        ));
    }
    insta::assert_snapshot!("every_message", all);
}

/// The plain boundaries, each asserted by its exit code, its code and its reason and entered in
/// the validation record as an edge case: the stored output above holds their every word, and a
/// reader of the record needs them said.
#[test]
fn the_boundaries_say_their_code_and_their_reason() {
    let w = "let w = dataset(wages).head(12)\n";
    for (function, case, call, exit, code, phrase) in [
        (
            "category",
            "a single text and no column",
            "category(\"a\")",
            1,
            "error[Z0401]",
            "must be a Column or List",
        ),
        (
            "category",
            "a column of true and false",
            "category(w[\"wage\"] > 20)",
            1,
            "error[Z0401]",
            "needs text, numbers or a category",
        ),
        (
            "category",
            "a level given twice",
            "category(w[\"industry\"], levels: [\"Retail\", \"Retail\"])",
            1,
            "error[Z0401]",
            "names \"Retail\" twice",
        ),
        (
            "category",
            "NA among the levels given",
            "category(w[\"industry\"], levels: [\"Retail\", NA])",
            1,
            "error[Z0401]",
            "a level is text or a number",
        ),
        (
            "category",
            "levels that leave some values out",
            "levels(category(w[\"industry\"], levels: [\"Retail\", \"Mining\"]))",
            0,
            "warning[W0203]",
            "5 values are none of the levels given and became NA",
        ),
        (
            "levels",
            "a column that is no category",
            "levels(w[\"wage\"])",
            1,
            "error[Z0401]",
            "`levels` needs a category",
        ),
        (
            "levels",
            "a number and no column",
            "levels(3)",
            1,
            "error[Z0401]",
            "must be a Column",
        ),
        (
            "base",
            "a level that is not a level, close to one (Retial)",
            "base(w[\"industry\"], \"Retial\")",
            1,
            "error[Z0216]",
            "did you mean \"Retail\"?",
        ),
        (
            "base",
            "a level that is not a level (Farming)",
            "base(w[\"industry\"], \"Farming\")",
            1,
            "error[Z0216]",
            "\"Farming\" is not a level of the category",
        ),
        (
            "base",
            "a column that is no category",
            "base(w[\"wage\"], \"Retail\")",
            1,
            "error[Z0401]",
            "`base` needs a category",
        ),
    ] {
        let (found, _, stderr) = go(&format!("{w}{call}\n"));
        assert_eq!(found, exit, "{call}\n{stderr}");
        assert!(stderr.contains(code), "{call}\n{stderr}");
        assert!(stderr.contains(phrase), "{call}\n{stderr}");
        let outcome = if exit == 0 { "allowed" } else { "refused" };
        let code = code
            .trim_start_matches("error[")
            .trim_start_matches("warning[")
            .trim_end_matches(']');
        record(function, "edge cases").edge(case, &format!("{outcome}, {code}: {phrase}"));
    }
}
