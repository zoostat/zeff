//! `report` (Language Reference, sections 3.8, 6, 7.2, 10.2 and 11.1; Engine and Project
//! Specification, section 13; release 0.4.0, step 19): the numbers of the table against R's on
//! the reference fits, the stars and the standard-error labels, then the layout of section 10.2
//! with every option, a fit's notes and warnings in the footer, the export of a report, of a fit
//! and of a test's result, and every message, through the engine.

mod common;

use common::{Options, call, fit_with, json, number, table_of, text};
use zeff_core::display::fixed;
use zeff_core::value::Value;
use zeff_diagnostics::count;
use zeff_publish::report::{report, se_label, stars};
use zeff_testkit::{FileSystem, project, run_script, run_with};

#[test]
fn the_numbers_are_the_fits_rounded_as_r_gives_them() {
    let reference = json("r/regression.json");
    let cases = &reference["cases"];
    let (a, b) = (&cases["arithmetic"], &cases["hc1"]);
    let table = table_of("wages");
    let classical = fit_with(
        &table,
        text(&a["formula"]),
        &Options {
            se: Some("classical"),
            level: Some(0.95),
            ..Default::default()
        },
    );
    let robust = fit_with(
        &table,
        text(&b["formula"]),
        &Options {
            se: Some("robust"),
            level: Some(0.95),
            ..Default::default()
        },
    );
    let words = Value::List(
        ["n_obs", "r_squared", "aic", "bic"]
            .iter()
            .map(|w| Value::Word(w.to_string()))
            .collect(),
    );
    let Value::Table(t) = call(
        report,
        vec![
            Some(Value::List(vec![Value::Fit(classical), Value::Fit(robust)])),
            Some(words),
        ],
        vec![],
        vec![],
    ) else {
        panic!("not a table");
    };
    let headings: Vec<&str> = t.columns.iter().map(|(h, _)| h.as_str()).collect();
    // The standard error of `exper^2`, `(0.000050)`, runs three decimals past the column's,
    // so the headings hang three places further, to keep the decimal points one under another.
    assert_eq!(headings, ["", "(1)     ", "(2)     "]);
    let terms: Vec<&str> = a["terms"].as_array().unwrap().iter().map(text).collect();
    assert_eq!(t.rows.len(), 2 * terms.len() + 5);
    // For the validation record: every cell below is R's figure, rounded as the table rounds,
    // and is entered as it is asserted.
    let record = zeff_validation::check("report", "r/regression.json", "wages");
    for (i, term) in terms.iter().enumerate() {
        let (estimates, errors) = (&t.rows[2 * i], &t.rows[2 * i + 1]);
        assert_eq!(estimates[0], *term);
        assert_eq!(errors[0], "");
        for (k, case) in [a, b].iter().enumerate() {
            let column = &case["columns"][*term];
            let star = stars(number(&column["p_value"]));
            // Each cell is compared without the room a column makes on its right so that its
            // decimal points stand one under another; that room is asserted below.
            assert_eq!(
                estimates[k + 1].trim_end(),
                format!("{}{star}", fixed(number(&column["estimate"]), 3)),
                "{term} ({})",
                k + 1
            );
            record.same(
                &format!(
                    "({}) {term}: the estimate at three decimals, with its stars",
                    k + 1
                ),
                estimates[k + 1].trim_end(),
                &format!("{}{star}", fixed(number(&column["estimate"]), 3)),
            );
            // R's standard error at three decimals, or at two significant digits where three
            // decimals give zeros (open decision #319): that of `exper^2`, 0.0000504, was
            // printed `(0.000)` until release 0.11.0.
            let error = shown_error(number(&column["std_error"]), 3);
            assert_eq!(
                errors[k + 1].trim_end(),
                format!("({error})"),
                "{term} ({})",
                k + 1
            );
            record.same(
                &format!(
                    "({}) {term}: the standard error at three decimals, or two significant digits where those are zeros",
                    k + 1
                ),
                errors[k + 1].trim_end(),
                &format!("({error})"),
            );
        }
    }
    // The decimal points of a column one under another: in every cell of a term, as many
    // characters stand after the point, the column's room included.
    for k in 1..=2 {
        let after = |cell: &str| cell.chars().count() - cell.find('.').unwrap() - 1;
        let want = after(&t.rows[0][k]);
        for row in &t.rows[..2 * terms.len()] {
            assert_eq!(after(&row[k]), want, "{row:?}");
        }
    }
    let base = 2 * terms.len();
    assert_eq!(t.rules, vec![base]);
    assert_eq!(t.rows[base], ["SEs", "classical", "robust"]);
    let labels: Vec<&str> = (1..=4).map(|r| t.rows[base + r][0].as_str()).collect();
    assert_eq!(labels, ["N", "R²", "AIC", "BIC"]);
    for (k, case) in [a, b].iter().enumerate() {
        assert_eq!(t.rows[base + 1][k + 1], count(number(&case["nobs"]) as u64));
        assert_eq!(
            t.rows[base + 2][k + 1],
            fixed(number(&case["r_squared"]), 3)
        );
        assert_eq!(t.rows[base + 3][k + 1], fixed(number(&case["aic"]), 1));
        assert_eq!(t.rows[base + 4][k + 1], fixed(number(&case["bic"]), 1));
        for (row, what, want) in [
            (1, "N", count(number(&case["nobs"]) as u64)),
            (
                2,
                "R² at three decimals",
                fixed(number(&case["r_squared"]), 3),
            ),
            (3, "AIC at one decimal", fixed(number(&case["aic"]), 1)),
            (4, "BIC at one decimal", fixed(number(&case["bic"]), 1)),
        ] {
            record.same(
                &format!("({}) {what}", k + 1),
                &t.rows[base + row][k + 1],
                &want,
            );
        }
    }
    assert_eq!(
        t.after,
        vec!["* p < 0.05, ** p < 0.01, *** p < 0.001".to_string()]
    );
    assert_eq!(t.title, "");
    assert!(t.before.is_empty() && t.more.is_empty());
}

#[test]
fn the_stars_and_the_standard_error_labels() {
    assert_eq!(stars(0.0005), "***");
    assert_eq!(stars(0.001), "**");
    assert_eq!(stars(0.009), "**");
    assert_eq!(stars(0.01), "*");
    assert_eq!(stars(0.049), "*");
    assert_eq!(stars(0.05), "");
    assert_eq!(stars(0.5), "");
    assert_eq!(se_label("classical"), "classical");
    assert_eq!(se_label("robust (HC1)"), "robust");
    assert_eq!(se_label("hc2"), "hc2");
    assert_eq!(se_label("hc3"), "hc3");
    assert_eq!(
        se_label("clustered by worker (3,911 clusters, CR1)"),
        "cluster worker"
    );
    // The thresholds are strict: a p-value that sits on one has the stars of the side above.
    let edge = zeff_validation::check("report", zeff_validation::STORED, "edge cases");
    edge.edge("a p-value of exactly 0.05", "no star");
    edge.edge("a p-value of exactly 0.01", "one star");
    edge.edge("a p-value of exactly 0.001", "two stars");
}

/// A standard error as a table of estimates shows R's figure (open decision #319): at
/// `decimals` decimals, or, where those are zeros and the figure is not zero, at two
/// significant digits, the decimals that takes counted from the figure itself.
fn shown_error(se: f64, decimals: usize) -> String {
    let plain = fixed(se, decimals);
    if se == 0.0 || plain.chars().any(|c| ('1'..='9').contains(&c)) {
        return plain;
    }
    let first = -se.abs().log10().floor() as usize;
    format!("{se:.*}", first + 1)
}

#[test]
fn a_standard_error_too_small_for_the_decimals_is_never_zeros() {
    // R 4.6.0, `sqrt(diag(sandwich::vcovHC(lm(log(wage) ~ educ + exper, wages), type =
    // "HC1")))` and `sqrt(diag(vcov(lm(log(wage) ~ educ + exper + female, wages))))`, run
    // for this test: the standard errors of `exper` are 0.000455695 and 0.000451384, which
    // `signif(, 2)` gives as 0.00046 and 0.00045. The owner's example of open decision #319.
    assert_eq!(shown_error(0.000_455_694_984_607_216_4, 3), "0.00046");
    assert_eq!(shown_error(0.000_451_384_318_259_963, 3), "0.00045");
    assert_eq!(shown_error(0.0014, 3), "0.001");
    let out = printed(
        "let wages = dataset(wages)\nlet m1 = wages.reg(log(wage) ~ educ + exper, se: robust)\nlet m2 = wages.reg(log(wage) ~ educ + exper + female)\nreport([m1, m2])\n",
        &[],
    );
    let lines: Vec<&str> = out.lines().collect();
    let at = lines
        .iter()
        .position(|l| l.trim_start().starts_with("exper "))
        .unwrap();
    assert_eq!(lines[at], "  exper          0.022***      0.022***");
    // The two digits, and the decimal points one under another: the parenthesis of a shorter
    // standard error stands two places in from the column's right edge.
    assert_eq!(lines[at + 1], "                (0.00046)     (0.00045)");
    assert_eq!(lines[at - 1], "                (0.001)       (0.001)");
    assert_eq!(lines[at + 3], "                              (0.006)");
    let point = |line: &str, k: usize| line.match_indices('.').nth(k).unwrap().0;
    for k in 0..2 {
        assert_eq!(point(lines[at], k), point(lines[at + 1], k));
        assert_eq!(point(lines[at - 1], k), point(lines[at + 1], k));
    }
}

// ----- the printed layout and every message, through the engine -----

fn printed(script: &str, files: &[(&str, &[u8])]) -> String {
    let outcome = run_with(files, script);
    format!(
        "{}--- messages ---\n{}[exit {}]\n",
        outcome.output.stdout, outcome.output.stderr, outcome.exit_code
    )
}

/// Twelve rows of `wage = 5 + 0.4 hours + 1.2 educ` with a noise of ±0.3 alternating, as the
/// engine's tests use them; the last row drives a coefficient, which the fit warns about.
const SMALL: &str = "id,wage,hours,educ\n1,28.1,30,9\n2,31.9,32,12\n3,30.9,34,10\n4,35.9,36,14\n5,33.7,38,11\n6,39.9,40,16\n7,37.7,42,13\n8,43.9,44,18\n9,41.7,46,15\n10,47.9,48,20\n11,45.7,50,17\n12,48.3,52,19\n";

const M: &str =
    "let wages = dataset(wages)\nlet m1 = wages.reg(log(wage) ~ educ + exper + female)\n";

#[test]
fn the_layout_of_section_10_2_every_option_and_every_message() {
    let scripts = [
        format!("{M}let m2 = wages.reg(log(wage) ~ educ + exper + exper^2 + female, se: robust)\nlet m3 = wages.reg(log(wage) ~ educ + exper + female, cluster: worker)\nreport([m1, m2, m3])\nreport([m1, m2], stats: [n_obs, r_squared, aic, bic], digits: 4, title: \"Wage regressions\")\nreport([m1, m2], stars: false, labels: {{educ: \"Years of schooling\", exper: \"Experience\"}})\nreport([m1], stats: [], digits: 0)\ntype_of(report([m1]))\nreport([m1, m2]).export(\"output/table1.docx\")\nreport([m1, m2]).export(\"output/table1.tex\")\nm1.export(\"output/m1.docx\")\nm1.test(educ == exper).export(\"output/test.tex\")\nm2.compare(m1).export(\"output/compare.tex\")\n"),
        // A term dropped as collinear, a term a model lacks, and weighted fits.
        "let w = dataset(wages).add(twice = educ * 2)\nlet a = w.reg(log(wage) ~ educ + twice + female)\nlet b = w.reg(log(wage) ~ educ, weights: hours)\nlet c = w.reg(log(wage) ~ educ + exper, weights: age, weight_type: frequency)\nreport([a, b, c], stats: [n_obs])\n".to_string(),
        format!("{M}report([])\n"),
        format!("{M}report([m1, m1.test(educ == 0)])\n"),
        format!("{M}report([m1], digits: 11)\n"),
        format!("{M}report([m1], labels: {{nope: \"x\"}})\n"),
        format!("{M}report([m1], labels: {{educ: 3}})\n"),
        format!("{M}report(m1)\n"),
        format!("{M}report([m1], stats: [n])\n"),
        format!("{M}report([m1], stats: n_obs)\n"),
        format!("{M}report([m1], stars: 1)\n"),
        format!("{M}wages.export(\"output/x.docx\")\n"),
        format!("{M}m1.export(\"output/m1.csv\")\n"),
    ];
    let mut all = String::new();
    for script in scripts {
        all.push_str(&format!("> {script}{}\n", printed(&script, &[])));
    }
    // A small file whose fit raises a warning, which the footer lists with the dropped term.
    let small = "let s = import(\"data/small.csv\")\nlet m = s.reg(wage ~ hours + educ)\nlet d = s.add(h2 = hours * 2).reg(wage ~ hours + h2)\nreport([m, d], title: \"Small\")\n";
    all.push_str(&format!(
        "> {small}{}\n",
        printed(small, &[("data/small.csv", SMALL.as_bytes())])
    ));
    insta::assert_snapshot!("report", all);
    // For the validation record: the stored output holds every character of these tables.
    let stored = zeff_validation::check(
        "report",
        zeff_validation::STORED,
        "three regressions of wages",
    );
    stored.agreed(
        "the table as printed: the layout of section 10.2, then with `stats:`, `digits:` and `title:`, without stars and with `labels:`, and with no statistic at no decimals",
        4,
    );
    stored
        .on("three regressions of wages, one with a collinear term and two with weights")
        .agreed(
            "the table as printed, a dropped term and a term a model lacks left blank",
            1,
        );
    stored
        .on("two regressions of a file of twelve rows")
        .agreed(
            "the table as printed, with a fit's warning and its dropped term in the footer",
            1,
        );
}

/// The plain boundaries, each asserted by its code and its reason and entered in the validation
/// record as an edge case: the stored output above holds their every word, and a reader of the
/// record needs them said.
#[test]
fn the_boundaries_say_their_code_and_their_reason() {
    let edge = zeff_validation::check("report", zeff_validation::STORED, "edge cases");
    // A statistic that no fit of the table has keeps its row, and the cell is left blank.
    let script = format!("{M}report([m1], stats: [r_squared_within])\n");
    let outcome = run_with(&[], &script);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let stdout = &outcome.output.stdout;
    assert!(
        stdout.lines().any(|line| line.trim_end() == "  R² within"),
        "{stdout}"
    );
    edge.edge(
        "report([m1], stats: [r_squared_within]), a fit with no fixed effect",
        "the row `R² within` is printed and its cell left blank",
    );
    for (call, code, phrase) in [
        ("report([])", "Z0406", "`report` needs at least one fit"),
        (
            "report([m1, m1.test(educ == 0)])",
            "Z0401",
            "`report` sets regressions side by side, but the second fit is a TestResult",
        ),
        // The place of what is not a fit, in each of the forms a place is said in.
        (
            "report([m1.test(educ == 0), m1])",
            "Z0401",
            "`report` sets regressions side by side, but the first fit is a TestResult",
        ),
        (
            "report([m1, m1, m1.test(educ == 0)])",
            "Z0401",
            "`report` sets regressions side by side, but the third fit is a TestResult",
        ),
        (
            "report([m1, m1, m1, m1.test(educ == 0)])",
            "Z0401",
            "`report` sets regressions side by side, but the 4th fit is a TestResult",
        ),
        (
            "report([m1], stats: [n])",
            "Z0402",
            "`n` is not one of the allowed words",
        ),
        (
            "report([m1], digits: 11)",
            "Z0401",
            "`digits:` is a whole number from 0 to 10, but this is 11",
        ),
        (
            "report([m1]).export(\"output/table.csv\")",
            "Z0716",
            "`output/table.csv` has an extension Zeff does not write",
        ),
    ] {
        let outcome = run_with(&[], &format!("{M}{call}\n"));
        let stderr = &outcome.output.stderr;
        assert_eq!(outcome.exit_code, 1, "{call}\n{stderr}");
        assert!(
            stderr.contains(&format!("error[{code}]")),
            "{call}\n{stderr}"
        );
        assert!(stderr.contains(phrase), "{call}\n{stderr}");
        edge.edge(call, &format!("refused, {code}: {phrase}"));
    }
}

// ----- a column that cannot be read against the one before it (open decision #188) -----

/// Six rows; `a` is missing in one and `b` in another, so `y ~ a` and `y ~ b` use five rows
/// each and not the same five.
const HOLES: &str =
    "y,a,b\n1.0,2.0,1.0\n2.1,,3.0\n2.9,4.0,\n4.2,5.0,2.0\n5.1,7.0,6.0\n5.8,6.0,5.0\n";

const APART: &str = "let w = dataset(wages).where(year == 2019)\n\
    let m1 = w.reg(log(wage) ~ educ)\n\
    let m2 = w.reg(log(wage) ~ educ + exper + female)\n\
    let m3 = w.reg(wage ~ educ + exper + female)\n\
    let m4 = w.glm(union ~ educ + exper + female, family: binomial)\n\
    let m5 = w.glm(union ~ educ + exper + female, family: binomial, link: probit)\n\
    let m6 = dataset(wages).reg(log(wage) ~ educ + exper + female)\n\
    let t = report([m1, m2, m3, m4, m5, m6])\n";

#[test]
fn a_column_that_cannot_be_read_against_the_one_before_says_so() {
    let mut all = String::new();
    let scripts = [
        // Each kind of line: other rows of one frame, with the variable whose `NA` took them;
        // another outcome; another scale of the coefficients, alone and with the outcome;
        // another frame.
        format!("{APART}t\n"),
        // Columns that agree say nothing: the same outcome, the same rows, least squares
        // with other standard errors and by two stages.
        "let w = dataset(wages).where(year == 2019)\nlet a = w.reg(log(wage) ~ educ + exper)\nlet b = w.reg(log(wage) ~ educ + exper, se: robust)\nlet c = w.ivreg(log(wage) ~ educ + exper, instruments: educ ~ age)\nreport([a, b, c])\n".to_string(),
        // The same frame written twice is one frame.
        "let a = dataset(wages).where(year == 2019).reg(log(wage) ~ educ)\nlet b = dataset(wages).where(year == 2019).reg(log(wage) ~ educ + age)\nreport([a, b])\n".to_string(),
        // Rows that go for another reason than an `NA`: the singletons of a fixed effect.
        "let w = dataset(wages).where(year == 2019)\nlet a = w.reg(log(wage) ~ educ)\nlet b = w.reg(log(wage) ~ educ, fe: firm)\nreport([a, b])\n".to_string(),
    ];
    for script in scripts {
        all.push_str(&format!("> {script}{}\n", printed(&script, &[])));
    }
    // As many rows, and not the same rows.
    let holes = "let d = import(\"data/holes.csv\")\nreport([d.reg(y ~ a), d.reg(y ~ b), d.reg(y ~ a + b)])\n";
    all.push_str(&format!(
        "> {holes}{}\n",
        printed(holes, &[("data/holes.csv", HOLES.as_bytes())])
    ));
    insta::assert_snapshot!("report_columns_apart", all);
    // For the validation record: the stored output holds every character of these tables and
    // of the lines under them.
    let stored = zeff_validation::check(
        "report",
        zeff_validation::STORED,
        "six fits of wages that cannot be read side by side",
    );
    stored.agreed(
        "the table as printed, with a line for each column that stands apart",
        1,
    );
    stored
        .on("fits of the wages of 2019 that can be read side by side")
        .agreed(
            "the table as printed, with no line where the columns agree",
            2,
        );
    stored
        .on("a regression of the wages of 2019 beside the same with a fixed effect")
        .agreed(
            "the table as printed, with the line for rows that went for another reason than an NA",
            1,
        );
    stored
        .on("three regressions of a file of six rows with holes")
        .agreed(
            "the table as printed, with the lines for other rows of one frame",
            1,
        );
}

/// One row that goes for another reason than an `NA`, here the one row alone in its level of
/// a fixed effect, is said in the singular (found in the coverage report of 10 December 2026,
/// release 0.10.0, step 49a3).
#[test]
fn one_row_that_a_fixed_effect_takes_out_is_said_in_the_singular() {
    let out = printed(
        "let d = frame(y = [1.0, 2.1, 2.9, 4.2, 5.1, 5.8, 7.4, 8.1], x = [2.0, 1.0, 4.0, 5.0, 7.0, 6.0, 9.0, 8.5], f = [\"a\", \"a\", \"a\", \"b\", \"b\", \"b\", \"b\", \"c\"])\nreport([d.reg(y ~ x), d.reg(y ~ x, fe: f)])\n",
        &[],
    );
    assert!(
        out.contains("(2) note: 7 rows, against 8 in (1): 1 row of (1) is not in (2)\n"),
        "{out}"
    );
    zeff_validation::check("report", zeff_validation::STORED, "edge cases").edge(
        "a fit beside the same with a fixed effect that leaves one row alone in its level",
        "the line under the table: 7 rows, against 8 in (1): 1 row of (1) is not in (2)",
    );
}

#[test]
fn the_lines_reach_every_export_of_the_table() {
    let (fs, project) = project();
    let script = format!(
        "{APART}t.export(\"output/t.tex\")\nt.export(\"output/t.typ\")\nt.export(\"output/t.docx\")\n"
    );
    let outcome = run_script(&fs, &project, "scripts/main.zeff", &script);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let read = |name: &str| -> Vec<u8> {
        FileSystem::read(&fs, std::path::Path::new(&format!("/t/output/{name}")))
            .unwrap_or_else(|_| panic!("{name} was written"))
    };
    let lines_of = |name: &str| -> String {
        String::from_utf8(read(name))
            .expect("text")
            .lines()
            .filter(|line| line.contains("note"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    insta::assert_snapshot!(
        "report_columns_apart_exports",
        format!(
            "--- t.tex ---\n{}\n--- t.typ ---\n{}\n",
            lines_of("t.tex"),
            lines_of("t.typ")
        )
    );
    zeff_validation::check(
        "report",
        zeff_validation::STORED,
        "six fits of wages that cannot be read side by side",
    )
    .agreed(
        "the lines under the table in the LaTeX and the Typst file",
        2,
    );
    // The Word file holds its text as it is written, and every line is in it.
    let word = String::from_utf8_lossy(&read("t.docx")).into_owned();
    for line in [
        "2 rows have NA in exper, which only (2) holds",
        "not directly comparable with (2): (2) explains log(wage), (3) explains wage",
        "(4) is logistic, (5) is probit, so their coefficients are on different scales",
        "fitted on another frame than (5): 18,179 rows, against 1,516 in (5)",
    ] {
        assert!(word.contains(line), "{line}");
    }
    // The four ways two columns stand apart, each held by its line just above.
    let edge = zeff_validation::check("report", zeff_validation::STORED, "edge cases");
    for (case, outcome) in [
        (
            "a fit holds a variable with NA that the fit before it has not",
            "a line under the table: 2 rows have NA in exper, which only (2) holds",
        ),
        (
            "two fits explain different outcomes",
            "a line under the table: not directly comparable, (2) explains log(wage), (3) explains wage",
        ),
        (
            "a logistic fit beside a probit fit",
            "a line under the table: their coefficients are on different scales",
        ),
        (
            "two fits made on different frames",
            "a line under the table: fitted on another frame, with the rows of each",
        ),
    ] {
        edge.edge(case, outcome);
    }
}

/// A fit that `reg` notes as essentially perfect has no log-likelihood to speak of, since its
/// residual sum of squares is rounding, and the rows `AIC` and `BIC` read `NA` in its column
/// as `fit_measures` gives them (open decision #375). The fit beside it keeps its figures, and
/// the fit's note stands under the table.
#[test]
fn a_fit_that_is_essentially_perfect_has_na_for_its_criteria() {
    let out = printed(
        "let d = frame(x = [1.0, 2.0, 3.0, 5.0], noisy = [0.4, 0.71, 0.98, 1.62]).add(z = 0.1 + 0.3 * x)\nreport([d.reg(z ~ x), d.reg(noisy ~ x)], stats: [n_obs, r_squared, aic, bic])\n",
        &[],
    );
    let row = |name: &str| -> Vec<String> {
        out.lines()
            .find(|line| line.trim_start().starts_with(name))
            .unwrap_or_else(|| panic!("no row {name}: {out}"))
            .split_whitespace()
            .map(str::to_string)
            .collect()
    };
    assert_eq!(row("AIC"), ["AIC", "NA", "-17.0"], "{out}");
    assert_eq!(row("BIC"), ["BIC", "NA", "-18.8"], "{out}");
    assert_eq!(row("R²"), ["R²", "1.000", "0.999"], "{out}");
    assert!(
        out.contains("(1) note: the fit is essentially perfect, so the standard errors, the t values, the measures of influence and the likelihood say nothing\n"),
        "{out}"
    );
    zeff_validation::check("report", zeff_validation::STORED, "edge cases").edge(
        "a fit that is essentially perfect beside one that is not, with `stats: [n_obs, r_squared, aic, bic]`",
        "the rows AIC and BIC read NA in its column, and its note stands under the table",
    );
}
