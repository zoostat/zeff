//! The labels, notes, messages and help lines that the reviews of 0.10.0 against R found wrong
//! (release 0.10.0, step 48b; open decisions #325, #326 item 1, #335 item 2 and #338 items 3
//! to 7, and the message of `chi2_test` found on 5 December 2026). Each case is the review's
//! own, run through the whole engine, and what it prints and says is stored: a wrong label or
//! a misleading help line cannot come back unseen.

use zeff_testkit::{FileSystem, project, run_script, run_with};

/// What a script prints and says, with files beside it.
fn said(files: &[(&str, &[u8])], script: &str) -> String {
    let outcome = run_with(files, script);
    format!(
        "{script}---- exit {}\n{}---- said\n{}\n",
        outcome.exit_code, outcome.output.stdout, outcome.output.stderr
    )
}

#[test]
fn what_the_tests_print_and_say() {
    let mut all = String::new();
    for (name, script) in [
        // #325, item 1: no 95% interval exists for four equal values.
        (
            "signed_rank_of_four_equal_values",
            "frame(x = [3.25, 3.25, 3.25, 3.25]).wilcoxon_test(x, mu: 0)\n",
        ),
        (
            "signed_rank_of_four_equal_values_one_sided",
            "frame(x = [3.25, 3.25, 3.25, 3.25]).wilcoxon_test(x, mu: 0, alternative: greater)\n",
        ),
        (
            "signed_rank_of_four_values",
            "frame(x = [1.1, 2.3, 0.7, 3.9]).wilcoxon_test(x, mu: 0)\n",
        ),
        (
            "rank_sum_of_three_against_three",
            "frame(x = [1.0, 2, 4, 3, 5, 9], g = [\"a\", \"a\", \"a\", \"b\", \"b\", \"b\"]).wilcoxon_test(x, group: g)\n",
        ),
        // An interval that the level asked for does reach keeps that level.
        (
            "signed_rank_of_ten_values",
            "frame(x = [1.1, 2.3, 0.7, 3.9, -0.4, 2.8, 1.9, 4.2, 0.2, 3.1]).wilcoxon_test(x, mu: 0)\n",
        ),
        // #325, item 3: which test gave the p-value beside an exact interval.
        (
            "proportion_with_an_exact_interval",
            "dataset(wages).proportion_test(union, p: 0.3, ci: exact)\n",
        ),
        (
            "proportion_with_the_score_interval",
            "dataset(wages).proportion_test(union, p: 0.3)\n",
        ),
        // #325, item 4: the note names the variables that had missing values, and no other.
        (
            "rows_dropped_for_one_variable_of_two",
            "let w = dataset(wages).add(lwage = log(wage))\nw.t_test(lwage, group: female).statistic()\nw.anova(lwage, group: industry).statistic()\nw.reg(lwage ~ educ + female).n_obs()\nw.correlation([lwage, educ, hours], missing: listwise)\n",
        ),
        (
            "rows_dropped_for_both_variables",
            "frame(y = [1.0, NA, 3, 4, 5, 7], g = [\"a\", \"a\", NA, \"b\", \"b\", \"b\"]).t_test(y, group: g).statistic()\n",
        ),
        // #325, item 5: an infinite value is said to be one, as `reg` says it.
        (
            "t_test_of_an_infinite_value",
            "frame(x = [1.0, Inf, 3.0, 2.0]).t_test(x, mu: 0)\n",
        ),
        (
            "t_test_of_two_groups_with_an_infinite_value",
            "frame(x = [1.0, 2, -Inf, 3.0, 2.0, 5], g = [0, 0, 0, 1, 1, 1]).t_test(x, group: g)\n",
        ),
        (
            "anova_of_an_infinite_value",
            "frame(x = [1.0, 2, Inf, 3.0, 2.0, 5], g = [0, 0, 0, 1, 1, 1]).anova(x, group: g)\n",
        ),
        (
            "reg_of_an_infinite_value",
            "frame(x = [1.0, Inf, 3.0, 2.0], y = [1.0, 2.0, 3.0, 4.0]).reg(x ~ y)\n",
        ),
        // The message of `chi2_test` (5 December 2026): which share is not positive.
        (
            "chi2_test_with_a_share_of_nought",
            "frame(g = [\"a\", \"b\", \"c\", \"d\", \"a\", \"b\"]).chi2_test(g, p: [1 / 3, 1 / 3, 1 / 3, 0])\n",
        ),
        (
            "chi2_test_with_a_negative_share",
            "frame(g = [\"a\", \"b\", \"c\", \"d\", \"a\", \"b\"]).chi2_test(g, p: [0.5, 0.4, 0.2, -0.1])\n",
        ),
        (
            "chi2_test_with_shares_that_do_not_sum_to_one",
            "frame(g = [\"a\", \"b\", \"c\", \"d\", \"a\", \"b\"]).chi2_test(g, p: [0.5, 0.4, 0.2, 0.1])\n",
        ),
    ] {
        all.push_str(&format!("==== {name}\n{}", said(&[], script)));
    }
    insta::assert_snapshot!("tests", all);
}

#[test]
fn what_import_says() {
    let mut all = String::new();
    let tsv: &[u8] = b"x\ty\n1\t2\n3\t4\n";
    let spaced: &[u8] = b"x y\n1 2\n3 4\n";
    let semicolons: &[u8] = b"x;y\n1;2\n3;4\n";
    let commas: &[u8] = b"x,y\n1,2\n3,4\n";
    let short: &[u8] = b"id,v\n1,2\n\n2\n3,4\n";
    let unclosed: &[u8] = b"id,v\n1,2\n2,\"x\n3,4\n";
    // A value that spans two lines of the file in its second data row, and text in a numeric
    // column in the third, which is line 5 of the file.
    let spanning: &[u8] = b"id,v,t\n1,2,\"a\"\n2,3,\"b\nc\"\n3,x,\"d\"\n";
    let broken: &[u8] = b"id,v\n1,2\n2,\"11249\n11249\"\n3,4\n";
    for (name, files, script) in [
        // #325, item 6: the format read is named.
        (
            "a_tsv_file",
            vec![("data/t.tsv", tsv)],
            "import(\"data/t.tsv\").n_rows()\n",
        ),
        (
            "a_space_separated_file",
            vec![("data/s.dat", spaced)],
            "import(\"data/s.dat\", delim: \" \").n_rows()\n",
        ),
        (
            "a_semicolon_separated_file",
            vec![("data/s.txt", semicolons)],
            "import(\"data/s.txt\", delim: \";\").n_rows()\n",
        ),
        (
            "a_csv_file",
            vec![("data/c.csv", commas)],
            "import(\"data/c.csv\").n_rows()\n",
        ),
        // #326, item 1: the data row, with the file's line beside it; line breaks escaped.
        (
            "text_in_a_numeric_column_after_a_value_of_two_lines",
            vec![("data/b.csv", spanning)],
            "import(\"data/b.csv\", types: {v: Int})\n",
        ),
        // A blank line is no row: the short row is data row 2, on line 4.
        (
            "a_row_with_too_few_fields_after_a_blank_line",
            vec![("data/f.csv", short)],
            "import(\"data/f.csv\")\n",
        ),
        // A fault of a line, not of a row, names the line.
        (
            "a_quote_never_closed",
            vec![("data/q.csv", unclosed)],
            "import(\"data/q.csv\")\n",
        ),
        // The value the message shows is the value `na_values:` takes.
        (
            "the_escaped_value_given_as_a_missing_code",
            vec![("data/n.csv", broken)],
            "print(import(\"data/n.csv\", types: {v: Int}, na_values: [\"11249\\n11249\"]))\n",
        ),
        (
            "a_value_with_a_line_break_in_a_numeric_column",
            vec![("data/n.csv", broken)],
            "import(\"data/n.csv\", types: {v: Int})\n",
        ),
    ] {
        all.push_str(&format!("==== {name}\n{}", said(&files, script)));
    }
    insta::assert_snapshot!("import", all);
}

#[test]
fn what_the_checker_advises() {
    let mut all = String::new();
    for (name, script) in [
        // #338, item 3: a column read with a dot.
        (
            "a_column_read_with_a_dot",
            "let w = dataset(wages)\nw.wage\n",
        ),
        (
            "a_column_read_with_a_dot_in_an_expression",
            "let w = dataset(wages)\nlet top = w.wage + 1\n",
        ),
        // #338, item 4: braces round the body of a function value.
        (
            "braces_round_a_function_body",
            "let xs = [1, 2, 3]\nxs.map(fn(t) { t + 1 })\n",
        ),
        (
            "a_record_in_braces_as_a_function_body",
            "let xs = [1, 2, 3]\nxs.map(fn(t) {low: t, high: t + 1})\n",
        ),
        (
            "a_record_in_parentheses_as_a_function_body",
            "let xs = [1, 2]\nprint(xs.map(fn(t) ({low: t, high: t + 1})))\n",
        ),
        // #338, item 5: an edge written backwards in a graph.
        ("a_backward_edge_in_a_dag", "let g = dag { a -> m <- b }\n"),
        ("a_backward_arrow_outside_a_dag", "let a = 1\na <- 2\n"),
        // A method without its parentheses on a frame whose variables do not hold the name.
        (
            "a_method_without_parentheses",
            "let w = dataset(wages)\nw.summary\n",
        ),
        // #338, item 6: `code:` in a script, and what the help line says of `warn`.
        (
            "a_code_given_to_error_in_a_script",
            "error(\"no treated units\", code: Z0401)\n",
        ),
    ] {
        all.push_str(&format!("==== {name}\n{}", said(&[], script)));
    }
    insta::assert_snapshot!("checker", all);
}

#[test]
fn the_notes_of_a_report_in_latex() {
    // #335, item 2: a report whose fits carry notes and a warning with its code, and names in
    // backticks, written to LaTeX; on the screen the notes are as they were.
    let script = "let w = dataset(wages)\nlet a = w.reg(log(wage) ~ educ + exper, fe: worker)\nlet b = w.reg(log(wage) ~ educ + exper + age, fe: worker + year, cluster: worker)\nlet c = w.glm(union ~ educ + female, family: binomial)\nreport([a, b, c]).export(\"output/table.tex\")\nreport([a, b, c])\n";
    let (fs, project) = project();
    let outcome = run_script(&fs, &project, "scripts/main.zeff", script);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let tex =
        FileSystem::read(&fs, std::path::Path::new("/t/output/table.tex")).expect("the table");
    let tex = String::from_utf8(tex).unwrap();
    insta::assert_snapshot!(
        "report_in_latex",
        format!(
            "{script}---- printed\n{}---- said\n{}---- output/table.tex\n{tex}",
            outcome.output.stdout, outcome.output.stderr
        )
    );
}
