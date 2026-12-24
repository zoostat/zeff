//! `summary` (Language Reference 10.2): the reference on every dataset, the edge-case datasets,
//! the `vars` and `stats:` arguments as the owner decided them, a property on random frames, and
//! a snapshot of every layout and every message.

use proptest::prelude::*;
use zeff_testkit::{Expected, in_code, reference, run, run_with};

/// Exit code, standard output and messages of a script run in the project of every dataset.
fn go(script: &str) -> (i32, String, String) {
    let outcome = run(script);
    (
        outcome.exit_code,
        outcome.output.stdout,
        outcome.output.stderr,
    )
}

/// The messages without the one note every import prints.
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

/// The cells after the variable's name in its row of a printed summary table; the name may hold
/// spaces, so the row is found by its start.
fn row_of(text: &str, column: &str) -> Option<Vec<String>> {
    let start = format!("  {column} ");
    text.lines()
        .skip(3)
        .find(|l| l.starts_with(&start))
        .map(|l| {
            l[start.len()..]
                .split_whitespace()
                .map(str::to_string)
                .collect()
        })
}

/// The rows of a printed summary table: the cells of each row after the title, the blank line
/// and the headings, split on runs of spaces (for variable names without spaces).
fn table_rows(text: &str) -> Vec<Vec<String>> {
    text.lines()
        .skip(3)
        .map(|l| l.split_whitespace().map(str::to_string).collect())
        .collect()
}

/// Whether a printed cell agrees with the reference: `NA` with `NA` or nothing, `Inf` with
/// `Inf`, a number within half a unit of its last digit. Three decimals, or two significant
/// digits where three decimals would show a value that is not zero as zeros (open decision
/// #334, item 3), or a whole number without decimals, the minimum and maximum of an Int
/// variable (#307), which is the value itself; below one in a millionth, two digits with an
/// exponent, `5.0e-301`. A value above 5e-10, which no rounding of these datasets' sums reaches,
/// is never `0.000`.
fn agrees(cell: &str, expected: &Expected) -> bool {
    match expected {
        Expected::Nothing | Expected::Na => cell == "NA",
        Expected::Inf => cell == "Inf",
        Expected::NegInf => cell == "-Inf",
        Expected::Number(x) => {
            let Ok(v) = cell.parse::<f64>() else {
                return false;
            };
            if let Some((mantissa, exponent)) = cell.split_once('e') {
                let exponent: i32 = exponent.parse().unwrap();
                return mantissa.trim_start_matches('-').len() == 3
                    && x.abs() < 1e-6
                    && (v - x).abs() <= 0.5 * 10f64.powi(exponent - 1) * 1.000_001;
            }
            let decimals = cell.split_once('.').map_or(0, |(_, after)| after.len()) as i32;
            if decimals == 0 {
                return v == *x;
            }
            let zeros = !cell.chars().any(|c| ('1'..='9').contains(&c));
            if zeros && x.abs() >= 0.0005 * 1e-6 {
                return false;
            }
            if decimals > 3 {
                // Two significant digits, and only where three decimals are zeros.
                let digits: String = cell.chars().filter(char::is_ascii_digit).collect();
                if digits.trim_start_matches('0').len() != 2 || x.abs() >= 0.0005 {
                    return false;
                }
            }
            (v - x).abs() <= 0.5 * 10f64.powi(-decimals) + 1e-9 * x.abs()
        }
    }
}

// ----- the reference -----

#[test]
fn summary_matches_the_reference_on_every_dataset() {
    let reference = reference();
    let mut compared = 0;
    let mut in_full = 0;
    for (name, dataset) in &reference.datasets {
        let script = format!("let d = {}\nd.summary()\n", dataset.import_call(""));
        let outcome = run(&script);
        assert_eq!(outcome.exit_code, 0, "{name}:\n{}", outcome.output.stderr);
        let text = &outcome.output.statements[1].stdout;
        assert_eq!(text.lines().next(), Some("summary: d"), "{name}");
        assert_eq!(
            text.lines()
                .nth(2)
                .map(|l| l.split_whitespace().collect::<Vec<_>>()),
            Some(vec!["variable", "N", "missing", "mean", "sd", "min", "max"]),
            "{name}"
        );
        for (column, stats) in &dataset.columns {
            if in_code(column).is_none() {
                continue;
            }
            // A column with no value at all is text at import and is not summarised.
            let Some(row) = row_of(text, column) else {
                assert_eq!(
                    stats.n, 0,
                    "{name}.{column} is missing from the table:\n{text}"
                );
                zeff_validation::check("summary of a frame", "functions.json", name).edge(
                    "a variable with no value at all, which is text at import",
                    "left out of the table",
                );
                continue;
            };
            assert_eq!(row.len(), 6, "{name}.{column}: {row:?}");
            assert_eq!(
                row[0].replace(',', "").parse::<usize>().unwrap(),
                stats.n,
                "{name}.{column}: N"
            );
            assert_eq!(
                row[1].replace(',', "").parse::<usize>().unwrap(),
                stats.missing,
                "{name}.{column}: missing"
            );
            for (i, (what, expected)) in [
                ("mean", &stats.mean),
                ("sd", &stats.sd),
                ("min", &stats.min),
                ("max", &stats.max),
            ]
            .iter()
            .enumerate()
            {
                assert!(
                    agrees(&row[2 + i], expected),
                    "{name}.{column}: {what} printed {} for {expected:?}",
                    row[2 + i]
                );
            }
            // The validation record: the two counts are numbers the file holds and are held
            // exactly; the four statistics are held at the three decimals a summary prints,
            // which agree or do not and measure no deviation.
            let check = zeff_validation::check("summary of a frame", "functions.json", name);
            for (cell, what, want) in [(0, "N", stats.n), (1, "missing", stats.missing)] {
                check.close(
                    &format!("{what} of {column}"),
                    row[cell].replace(',', "").parse::<f64>().unwrap(),
                    want as f64,
                    0.0,
                    0.0,
                );
            }
            check.agreed(
                &format!("mean, sd, min and max of {column}, at the three decimals printed"),
                4,
            );
            // The statistics in full (release 0.10.0, step 46b3). A summary is a table that
            // is printed only, with no value behind it for a script to read, so its cells
            // cannot be read past their three decimals. But `summary` computes each cell by
            // the one computation of `mean`, `sd`, `min` and `max` (`compute`, in
            // `reducers.rs`): the function of each name is run on the same column, the cell
            // of the summary is held to be that value at three decimals, and the value in
            // full is compared with the reference and entered under `summary` as well.
            let written = in_code(column).unwrap();
            let single = run(&format!(
                "let d = {}\nprint(to(d.mean({written}), Str))\nprint(to(d.sd({written}), Str))\nprint(to(d.min({written}), Str))\nprint(to(d.max({written}), Str))\n",
                dataset.import_call("")
            ));
            assert_eq!(
                single.exit_code, 0,
                "{name}.{column}:\n{}",
                single.output.stderr
            );
            let full: Vec<&str> = single.output.stdout.lines().collect();
            assert_eq!(full.len(), 4, "{name}.{column}: {full:?}");
            for (i, (what, expected)) in [
                ("mean", &stats.mean),
                ("sd", &stats.sd),
                ("min", &stats.min),
                ("max", &stats.max),
            ]
            .iter()
            .enumerate()
            {
                let Expected::Number(want) = expected else {
                    // No number to compare: the cell and the function say the same word.
                    assert_eq!(row[2 + i], full[i], "{name}.{column}: {what}");
                    continue;
                };
                let got: f64 = full[i].parse().unwrap();
                assert!(
                    agrees(&row[2 + i], &Expected::Number(got)),
                    "{name}.{column}: the summary prints {} where `{what}` gives {got}",
                    row[2 + i]
                );
                check.close(
                    &format!("{what} of {column}, the value its cell prints at three decimals"),
                    got,
                    *want,
                    1e-12,
                    0.0,
                );
                in_full += 1;
            }
            compared += 1;
        }
    }
    assert!(compared > 20, "{compared} columns compared");
    assert!(in_full > 60, "{in_full} statistics compared in full");
}

// ----- the arguments -----

/// Small values and whole numbers (open decisions #334, item 3, and #307), held to R 4.6.0 at
/// the digits printed, run for this test on the shipped wages: `rate <- wage / 1e5` has mean
/// 0.0002736953684, sd 0.0001402694597, min 0.0000353 and max 0.0015239, which `signif(, 2)`
/// gives as 0.00027, 0.00014 and 0.000035, the maximum showing at three decimals as 0.002; by
/// `female`, the means 0.00029 and 0.00025 and the minimums 4.7e-05 and 3.5e-05, and for men
/// an sd of 1.5e-04 and a maximum of 0.002 at three decimals. `educ` runs
/// from 8 to 20 and `worker` from 1 to 3911, whole numbers. `educ - mean(educ)` has a mean of
/// rounding, 5.1e-15 in R, which R's `summary` prints as 0.0000.
#[test]
fn small_values_have_two_digits_and_whole_numbers_none() {
    let (code, out, err) = go(
        "let w = dataset(wages).add(rate = wage / 100000, tiny = wage / 1e9, centred = educ - mean(educ))\nw.summary([wage, educ, worker, rate, tiny, centred])\nw.summary([rate, educ], by: female)\nw.mean(rate, by: female)\nw.min(rate, by: female)\n",
    );
    assert_eq!(code, 0, "{err}");
    let lines: Vec<&str> = out.lines().collect();
    let row = |name: &str, from: usize| -> Vec<&str> {
        lines[from..]
            .iter()
            .find(|l| l.split_whitespace().any(|w| w == name))
            .unwrap()
            .split_whitespace()
            .collect()
    };
    assert_eq!(
        row("rate", 0)[3..],
        ["0.00027", "0.00014", "0.000035", "0.002"]
    );
    assert_eq!(
        row("tiny", 0)[3..],
        ["2.7e-8", "1.4e-8", "3.5e-9", "1.5e-7"]
    );
    assert_eq!(row("educ", 0)[5..], ["8", "20"]);
    assert_eq!(row("worker", 0)[5..], ["1", "3911"]);
    assert_eq!(row("wage", 0)[5..], ["3.530", "152.390"]);
    assert_eq!(row("centred", 0)[3], "0.000");
    let by = lines
        .iter()
        .position(|l| *l == "summary: by female")
        .unwrap();
    assert_eq!(
        row("rate", by)[4..],
        ["0.00029", "0.00015", "0.000047", "0.002"]
    );
    assert_eq!(row("educ", by)[6..], ["8", "20"]);
    let means = lines
        .iter()
        .position(|l| *l == "mean: rate by female")
        .unwrap();
    assert_eq!(
        lines[means + 3..means + 5],
        ["  male     0.00029", "  female   0.00025"]
    );
    let mins = lines
        .iter()
        .position(|l| *l == "min: rate by female")
        .unwrap();
    assert_eq!(
        lines[mins + 3..mins + 5],
        ["  male     0.000047", "  female   0.000035"]
    );
    // The decimal points of each column one under another, and a whole number's units under
    // the units of the others: the point of `wage`'s 3.530 stands where `educ`'s 8 ends.
    let first = lines.iter().position(|l| l.starts_with("  wage ")).unwrap();
    let end_of = |line: &str, word: &str| line.find(word).unwrap() + word.len();
    let point_of = |line: &str, word: &str| line.find(word).unwrap() + word.find('.').unwrap();
    assert_eq!(
        end_of(lines[first + 1], " 8 "),
        point_of(lines[first], " 3.530") + 1
    );
    assert_eq!(
        point_of(lines[first], "27.370"),
        point_of(lines[first + 3], "0.00027")
    );
    // The row's size is its largest statistic, the maximum too: without `sd`, the rounding of
    // a centred variable's mean is still `0.000` beside its maximum.
    let (code, out, err) = go(
        "let w = dataset(wages).add(centred = educ - mean(educ))\nw.summary(centred, stats: [mean, max])\n",
    );
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("  centred    0.000   6.509\n"), "{out}");
    // A grouped statistic whose column holds both: the points one under another there too.
    let (code, out, err) = go(
        "let d = frame(g = [\"a\", \"a\", \"b\", \"b\"], x = [0.4, 0.6, 0.0001, 0.0003])\nd.mean(x, by: g)\n",
    );
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        out,
        // The line ends drop their spaces; the points stand at the same place.
        "mean: x by g\n\n  g      mean\n  a   0.500\n  b   0.00020\n"
    );
}

#[test]
fn vars_and_stats_choose_the_rows_and_the_columns() {
    let (code, stdout, stderr) = go(
        "let w = import(\"data/wages.csv\")\nw.summary(wage)\nw.summary([hours, wage], stats: [max, n, n])\nw.summary(stats: [sd])\n",
    );
    assert_eq!(code, 0, "{stderr}");
    insta::assert_snapshot!("vars_and_stats", stdout);
    assert_eq!(
        without_format_notes(&stderr),
        "warning[W0201]: 1 row with NA in hours was skipped (line 3)\nwarning[W0201]: 1 row with NA in hours was skipped (line 4)\n"
    );
}

#[test]
fn rows_skipped_in_several_variables_are_one_warning() {
    let (code, stdout, stderr) = go(
        "frame(a = [1, NA, 3, 4], b = [NA, NA, 5, 6], c = [1, 2, 3, 4], d = [NA, 2, 2, 2]).summary()\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.contains("\n  a          3         1"), "{stdout}");
    assert_eq!(
        stderr,
        "warning[W0201]: 1 row with NA in a, 2 with NA in b and 1 with NA in d were skipped (line 1)\n"
    );
}

// ----- the edge-case datasets -----

#[test]
fn the_edge_cases_print_na_where_a_statistic_is_undefined() {
    let scripts = [
        ("one_row", "import(\"data/one_row.csv\").summary()\n"),
        (
            "all_na",
            "import(\"data/all_na.csv\", types: {x: Float, y: Int, z: Bool}).summary()\n",
        ),
        (
            "empty",
            "import(\"data/empty.csv\", types: {x: Float}).summary()\n",
        ),
        (
            "zero_variance",
            "import(\"data/zero_variance.csv\").summary()\n",
        ),
        ("infinities", "import(\"data/infinities.csv\").summary()\n"),
        ("bools", "import(\"data/bools.csv\").summary()\n"),
        (
            "wages_large",
            "import(\"data/wages_large.csv\").summary()\n",
        ),
        (
            "magnitudes",
            "import(\"data/magnitudes.csv\").summary(stats: [mean, sd, min, max])\n",
        ),
        (
            "no_numeric_variable",
            "import(\"data/unicode_labels.csv\").summary([city])\n",
        ),
    ];
    let mut all = String::new();
    for (name, script) in scripts {
        let (code, stdout, stderr) = go(script);
        all.push_str(&format!(
            "## {name} (exit {code})\n{stdout}{}\n",
            without_format_notes(&stderr)
        ));
    }
    insta::assert_snapshot!("edge_cases", all);
}

/// What a summary gives at the edges, row by row, each asserted and entered in the validation
/// record (the snapshot above keeps the whole layout; a stored output is no reference for a
/// number).
#[test]
fn the_edge_cases_of_summary() {
    let check = zeff_validation::check("summary of a frame", "functions.json", "edge cases");
    let cells = |row: &[&str]| -> Option<Vec<String>> {
        Some(row.iter().map(|cell| cell.to_string()).collect())
    };
    // The dataset, the frame, the variable, its row (N, missing, mean, sd, min, max), a
    // warning it gives, the case and the outcome.
    for (dataset, frame, variable, row, warning, case, outcome) in [
        (
            "one_row",
            "import(\"data/one_row.csv\")",
            "x",
            ["1", "0", "42.000", "NA", "42", "42"],
            "warning[W0205]: sd needs at least two values, but x has one: its sd is NA",
            "one row",
            "the value for the mean, the min and the max; NA for the sd, with W0205",
        ),
        (
            "all_na",
            "import(\"data/all_na.csv\", types: {x: Float, y: Int, z: Bool})",
            "x",
            ["0", "3", "NA", "NA", "NA", "NA"],
            "warning[W0201]: all 3 rows have NA in x: its statistics are NA",
            "every value missing",
            "N of 0, the rows as missing, NA for each statistic, with W0201",
        ),
        (
            "empty",
            "import(\"data/empty.csv\", types: {x: Float})",
            "x",
            ["0", "0", "NA", "NA", "NA", "NA"],
            "warning[W0201]: x has no values: its statistics are NA",
            "an empty frame",
            "N of 0, NA for each statistic, with W0201",
        ),
        (
            "zero_variance",
            "import(\"data/zero_variance.csv\")",
            "constant",
            ["4", "0", "3.250", "0.000", "3.250", "3.250"],
            "",
            "no variation",
            "an sd of 0.000, the constant for the mean, the min and the max",
        ),
        (
            "infinities",
            "import(\"data/infinities.csv\")",
            "both",
            ["3", "0", "NA", "NA", "-Inf", "Inf"],
            "warning[W0204]: both holds both Inf and -Inf, so its mean is NA",
            "Inf and -Inf together",
            "NA for the mean, with W0204, and for the sd; -Inf and Inf for the min and the max",
        ),
    ] {
        let (code, stdout, stderr) = go(&format!("{frame}.summary()\n"));
        assert_eq!(code, 0, "{dataset}: {stderr}");
        assert_eq!(
            row_of(&stdout, variable),
            cells(&row),
            "{dataset}:\n{stdout}"
        );
        if warning.is_empty() {
            // A constant has an sd, 0, so nothing is said of it.
            assert!(!stderr.contains("W0205"), "{dataset}: {stderr}");
        } else {
            assert!(stderr.contains(warning), "{dataset}: {stderr}");
        }
        check.on(dataset).edge(case, outcome);
    }
    // A text variable asked for by name is refused; without names, a summary leaves it out.
    let (code, _, stderr) = go("import(\"data/wages.csv\").summary([name])\n");
    assert_eq!(code, 1, "{stderr}");
    assert!(
        stderr.contains("error[Z0401]: `summary` needs a Bool, Int or Float, but `name` is Str"),
        "{stderr}"
    );
    check.edge(
        "a text variable, named",
        "refused, Z0401: needs a Bool, Int or Float",
    );
    let (code, stdout, stderr) = go("import(\"data/wages.csv\").summary()\n");
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(row_of(&stdout, "name"), None, "{stdout}");
    assert!(row_of(&stdout, "wage").is_some(), "{stdout}");
    check.edge(
        "a text variable, in a frame summarised whole",
        "left out of the table",
    );
}

// ----- a property -----

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(48)))]
    #[test]
    fn a_random_frame_summarises_to_consistent_counts_and_bounds(
        columns in prop::collection::vec(prop::collection::vec(prop::option::weighted(0.8, -500i64..500), 2..30), 1..5)
    ) {
        let rows = columns[0].len();
        let columns: Vec<Vec<Option<i64>>> = columns.into_iter().map(|mut c| {
            c.resize(rows, Some(3));
            if c.iter().all(Option::is_none) { c[0] = Some(7); }
            c
        }).collect();
        let definitions: Vec<String> = columns.iter().enumerate().map(|(i, c)| {
            let values: Vec<String> = c.iter().map(|v| v.map_or("NA".to_string(), |x| x.to_string())).collect();
            format!("c{i} = [{}]", values.join(", "))
        }).collect();
        let (code, stdout, stderr) = go(&format!("frame({}).summary()\n", definitions.join(", ")));
        prop_assert_eq!(code, 0, "{}", stderr);
        let table = table_rows(&stdout);
        prop_assert_eq!(table.len(), columns.len());
        for (i, c) in columns.iter().enumerate() {
            let row = &table[i];
            let present: Vec<i64> = c.iter().flatten().copied().collect();
            prop_assert_eq!(row[0].clone(), format!("c{i}"));
            let n: usize = row[1].parse().unwrap();
            let missing: usize = row[2].parse().unwrap();
            prop_assert_eq!(n + missing, rows);
            prop_assert_eq!(n, present.len());
            let exact_mean = present.iter().sum::<i64>() as f64 / present.len() as f64;
            let mean: f64 = row[3].parse().unwrap();
            prop_assert!((mean - exact_mean).abs() <= 0.0005 + 1e-9, "mean {} for {}", row[3], exact_mean);
            let min: f64 = row[5].parse().unwrap();
            let max: f64 = row[6].parse().unwrap();
            prop_assert_eq!(min, *present.iter().min().unwrap() as f64);
            prop_assert_eq!(max, *present.iter().max().unwrap() as f64);
            prop_assert!(min <= mean && mean <= max);
            if present.len() == 1 {
                prop_assert_eq!(row[4].as_str(), "NA");
            } else if present.iter().all(|&v| v == present[0]) {
                prop_assert_eq!(row[4].as_str(), "0.000");
            } else {
                prop_assert!(row[4].parse::<f64>().unwrap() > 0.0);
            }
        }
    }
}

// ----- every message -----

#[test]
fn every_message_summary_can_give() {
    let cases = [
        (
            "rows_skipped",
            "let w = import(\"data/wages.csv\")\nw.summary()\n",
        ),
        (
            "all_missing",
            "let d = import(\"data/all_na.csv\", types: {x: Float})\nd.summary([x])\n",
        ),
        ("one_value", "frame(b = [1, NA]).summary()\n"),
        (
            "no_values",
            "let e = import(\"data/empty.csv\", types: {x: Float})\ne.summary()\n",
        ),
        (
            "infinities",
            "let d = import(\"data/infinities.csv\")\nd.summary([plus, both])\n",
        ),
        (
            "no_such_variable",
            "let w = import(\"data/wages.csv\")\nw.summary([wage, hour])\n",
        ),
        (
            "case_differs",
            "let w = import(\"data/wages.csv\")\nw.summary(Wage)\n",
        ),
        (
            "text_variable",
            "let w = import(\"data/wages.csv\")\nw.summary([name])\n",
        ),
        (
            "unknown_statistic",
            "let w = import(\"data/wages.csv\")\nw.summary(stats: [mean, median])\n",
        ),
        (
            "statistic_in_quotes",
            "let w = import(\"data/wages.csv\")\nw.summary(stats: [\"mean\"])\n",
        ),
        (
            "empty_stats",
            "let w = import(\"data/wages.csv\")\nw.summary(stats: [])\n",
        ),
        (
            "stats_not_a_list",
            "let w = import(\"data/wages.csv\")\nw.summary(stats: mean)\n",
        ),
        (
            "vars_not_variables",
            "let w = import(\"data/wages.csv\")\nw.summary([1, 2])\n",
        ),
        ("not_a_frame", "summary(3)\n"),
        (
            "unknown_option",
            "let w = import(\"data/wages.csv\")\nw.summary(by: id)\n",
        ),
    ];
    let mut all = String::new();
    for (name, script) in cases {
        let outcome = run(script);
        all.push_str(&format!(
            "## {name} (exit {})\n{}{}\n",
            outcome.exit_code,
            outcome.output.stdout,
            without_format_notes(&outcome.output.stderr)
        ));
    }
    insta::assert_snapshot!("every_message", all);
    // A summary is a table: it prints through `print` and refuses a frame method.
    let outcome = run_with(
        &[],
        "let w = import(\"data/wages.csv\")\nlet s = w.summary([wage])\nprint(s)\n",
    );
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert!(
        outcome.output.stdout.starts_with("summary: w\n"),
        "{}",
        outcome.output.stdout
    );
    // The check stops the run before anything prints.
    let outcome = run("let w = import(\"data/wages.csv\")\nw.summary([wage]).mean(wage)\n");
    assert_eq!(outcome.exit_code, 1);
    assert!(
        outcome
            .output
            .stderr
            .contains("error[Z0401]: `mean` cannot be called on a Table"),
        "{}",
        outcome.output.stderr
    );
}

/// The number of cases of a property run: the usual number, multiplied by `ZEFF_PROPERTY_MULTIPLIER`
/// when the nightly job sets it (testing handbook, section 2.2).
fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}
