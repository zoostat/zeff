//! `table` (release 0.6.0, step 16; open decision #72; Language Reference, section 3.8): the
//! printed tables from lists and from a frame's columns as snapshots; every message; and the
//! property that a table built from a frame's columns prints the same cells as the frame.

use proptest::prelude::*;
use zeff_testkit::run;

fn go(script: &str) -> (i32, String, String) {
    let outcome = run(script);
    (
        outcome.exit_code,
        outcome.output.stdout,
        outcome.output.stderr,
    )
}

/// An entry of the validation record: a table is a layout, held character for character by
/// the output stored with its test.
fn stored(dataset: &str) -> zeff_validation::Check {
    zeff_validation::check("table", zeff_validation::STORED, dataset)
}

#[test]
fn tables_from_lists_and_columns() {
    let script = r#"table(title: "sales by year", columns: {year: [2010, 2011, 2012], sales: [120.5, 130, NA], region: ["North", "South", "West"], flag: [true, false, true], day: [date("2024-01-01"), NA, date("1999-12-31")]})
let w = dataset(wages).where(worker <= 2)
table(title: "two workers", columns: {worker: w["worker"], year: w["year"], wage: w["wage"], female: w["female"], industry: w["industry"]})
table(title: "one row", columns: {k: [1]})
table(title: "dates", columns: {d: [date("2024-01-01"), NA]})
table(title: "all missing", columns: {k: [NA, NA], t: ["a", "b"]})
table(title: "empty columns", columns: {k: w.head(0)["wage"]})
let t = table(title: "t", columns: {k: [1, 2]})
t
type_of(t)
t.export("output/t.tex")
"#;
    let (code, stdout, stderr) = go(script);
    assert_eq!(code, 0, "{stderr}");
    insta::assert_snapshot!("tables", format!("{stdout}---\n{stderr}"));
    // For the validation record: the stored output holds every character of these tables.
    stored("five lists of three values: numbers, text, Bools and dates").agreed(
        "the table as printed: the title, the headings, numbers to the right and text to the left",
        1,
    );
    stored("the rows of two workers of wages").agreed(
        "the table as printed from five columns of a frame, labels and categories as text",
        1,
    );
    let edge = stored("edge cases");
    edge.edge(
        "one column of one row",
        "the title, the heading and the one cell",
    );
    edge.edge(
        "NA among the values, and a column of NA only",
        "NA in each of those cells",
    );
    edge.edge(
        "a column of no rows",
        "the title and the heading, and no row",
    );
    edge.edge(
        "a table bound to a name",
        "it prints when named, and its type is Table",
    );
}

/// The plain boundaries, each asserted by its exit code, its code and its reason and entered in
/// the validation record as an edge case: the stored output below holds their every word.
#[test]
fn the_boundaries_say_their_code_and_their_reason() {
    for (case, script, code, phrase) in [
        (
            "no title",
            "table(columns: {k: [1]})\n",
            "Z0406",
            "`table` needs `title:`",
        ),
        (
            "no columns",
            "table(title: \"t\")\n",
            "Z0406",
            "`table` needs `columns:`",
        ),
        (
            "an empty record of columns",
            "table(title: \"t\", columns: {})\n",
            "Z0401",
            "`columns:` of `table` holds no field",
        ),
        (
            "columns of different lengths",
            "table(title: \"t\", columns: {a: [1, 2], b: [1]})\n",
            "Z0401",
            "the columns of `table` differ in length: `a` has 2 rows and `b` has 1 row",
        ),
        (
            "a column that is a single number",
            "table(title: \"t\", columns: {a: 3})\n",
            "Z0401",
            "`a` of `columns:` is an Int, not a list or a column",
        ),
        (
            "a failed value in a column",
            "table(title: \"t\", columns: {a: [attempt(frame(x = [1, 2]).reg(x ~ x))]})\n",
            "Z0220",
            "a failed value cannot be a cell of `a`",
        ),
    ] {
        let (exit, stdout, stderr) = go(script);
        assert_eq!(exit, 1, "{script}\n{stderr}");
        assert_eq!(stdout, "", "{script}");
        assert!(
            stderr.contains(&format!("error[{code}]")),
            "{script}\n{stderr}"
        );
        assert!(stderr.contains(phrase), "{script}\n{stderr}");
        stored("edge cases").edge(case, &format!("refused, {code}: {phrase}"));
    }
}

#[test]
fn every_message() {
    let scripts = [
        "table(columns: {k: [1]})\n",
        "table(title: \"t\")\n",
        "table(title: \"t\", columns: {})\n",
        "table(title: \"t\", columns: {a: [1, 2], b: [1]})\n",
        "table(title: \"t\", columns: {a: 3})\n",
        "table(title: \"t\", columns: {a: [[1], [2]]})\n",
        "table(title: \"t\", columns: {a: [attempt(frame(x = [1, 2]).reg(x ~ x))]})\n",
        "table(title: \"t\", columns: {a: [frame(x = [1, 2], y = [2, 5]).reg(y ~ x)]})\n",
        "table(title: 3, columns: {a: [1]})\n",
    ];
    let mut out = String::new();
    for script in scripts {
        let (_, stdout, stderr) = go(script);
        out.push_str(&format!("{script}---\n{stdout}{stderr}\n"));
    }
    insta::assert_snapshot!("every_message", out);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// A table built from a frame's columns prints the same cells as the frame, row for row.
    #[test]
    fn a_table_from_a_frame_prints_its_cells(
        ints in proptest::collection::vec(prop_oneof![Just(None), (-500i64..500).prop_map(Some)], 1..8),
        floats in proptest::collection::vec(prop_oneof![Just(None), (-1000.0f64..1000.0).prop_map(Some)], 8),
        words in proptest::collection::vec(prop_oneof![Just(None), "[a-z]{1,6}".prop_map(Some)], 8),
    ) {
        let n = ints.len();
        let mut ints = ints;
        ints[0] = ints[0].or(Some(1));
        let mut floats = floats[..n].to_vec();
        floats[0] = floats[0].or(Some(0.5));
        let mut words: Vec<Option<String>> = words[..n].to_vec();
        words[0] = words[0].clone().or(Some("w".to_string()));
        let list = |items: Vec<String>| items.join(", ");
        let script = format!(
            "let f = frame(i = [{}], x = [{}], s = [{}])\nf\ntable(title: \"t\", columns: {{i: f[\"i\"], x: f[\"x\"], s: f[\"s\"]}})\n",
            list(ints.iter().map(|v| v.map_or("NA".to_string(), |v| v.to_string())).collect()),
            list(floats.iter().map(|v| v.map_or("NA".to_string(), |v| format!("{v:?}"))).collect()),
            list(words.iter().map(|v| v.as_ref().map_or("NA".to_string(), |t| format!("{t:?}"))).collect()),
        );
        let (code, stdout, stderr) = go(&script);
        prop_assert_eq!(code, 0, "{}", stderr);
        // The frame prints a header, a blank, the names, then rows numbered down the left and
        // stops at ten rows; the table prints its title, a blank, the names, then the rows.
        let lines: Vec<&str> = stdout.lines().collect();
        let frame_rows: Vec<Vec<&str>> = lines
            .iter()
            .skip(3)
            .take(n)
            .map(|l| l.split_whitespace().skip(1).collect())
            .collect();
        let table_start = lines.iter().position(|l| *l == "t").expect("the table's title");
        let table_rows: Vec<Vec<&str>> = lines
            .iter()
            .skip(table_start + 3)
            .take(n)
            .map(|l| l.split_whitespace().collect())
            .collect();
        prop_assert_eq!(frame_rows, table_rows, "{}", stdout);
    }
}
