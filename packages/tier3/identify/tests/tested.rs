//! `g.implied_independencies(data:)` (release 0.10.0, step 18; open decision #158; catalogue
//! row 431). First the partial correlation, its t test and its interval against R
//! (`tests/reference/r/partial.json`, R 4.6.0, base R: the correlation of the residuals of two
//! regressions, the t test of a coefficient of a third, Fisher's interval by formula, and
//! `cor.test` where nothing is given), on the shipped `wages` and `staff` and on small frames
//! typed into both, within a relative 1e-9; the statements R finds determined are found so
//! here. Then the function through scripts: the graph of the open decision on the workers of
//! 2019, which the data contradict twice; each reason a statement is not tested; the
//! adjustments; every form and every message.

use serde_json::Value as Json;
use zeff_identify::tested::{Untestable, partial};
use zeff_testkit::{root, run};

fn reference() -> Json {
    let text = std::fs::read_to_string(root().join("tests/reference/r/partial.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn number(v: &Json) -> f64 {
    match v {
        Json::String(s) => s.parse().unwrap(),
        Json::Number(n) => n.as_f64().unwrap(),
        other => panic!("not a number: {other:?}"),
    }
}

fn close(got: f64, want: f64, relative: f64) -> bool {
    (got - want).abs() <= relative * want.abs().max(1e-300)
}

/// The function these tests are evidence for, and their reference file, as the validation
/// record names them: the partial correlation is the test `implied_independencies` makes of
/// each statement when it is given `data:`, and no other function calls it.
const FUNCTION: &str = "implied_independencies";
const REFERENCE: &str = "r/partial.json";

/// A check for the validation record on the data a case of the reference file runs on: the
/// shipped dataset, or the name the file gives a frame typed into the script.
fn record(frame: &str) -> zeff_validation::Check {
    let dataset = if frame == "wages2019" { "wages" } else { frame };
    zeff_validation::check(FUNCTION, REFERENCE, dataset)
}

/// A frame as text: its names, and each column's cells, `None` where missing.
struct Sheet {
    names: Vec<String>,
    columns: Vec<Vec<Option<String>>>,
}

impl Sheet {
    fn from_csv(text: &str) -> Sheet {
        let mut lines = text.lines();
        let names: Vec<String> = lines.next().unwrap().split(',').map(String::from).collect();
        let mut columns = vec![Vec::new(); names.len()];
        for line in lines {
            for (i, cell) in line.split(',').enumerate() {
                columns[i].push((!cell.is_empty() && cell != "NA").then(|| cell.to_string()));
            }
        }
        Sheet { names, columns }
    }

    fn typed(columns: &[(&str, &[&str])]) -> Sheet {
        Sheet {
            names: columns.iter().map(|(n, _)| n.to_string()).collect(),
            columns: columns
                .iter()
                .map(|(_, cells)| {
                    cells
                        .iter()
                        .map(|c| (*c != "NA").then(|| c.to_string()))
                        .collect()
                })
                .collect(),
        }
    }

    fn column(&self, name: &str) -> &[Option<String>] {
        &self.columns[self.names.iter().position(|n| n == name).unwrap()]
    }

    fn rows_where(&self, name: &str, value: &str) -> Sheet {
        let keep: Vec<usize> = self
            .column(name)
            .iter()
            .enumerate()
            .filter(|(_, cell)| cell.as_deref() == Some(value))
            .map(|(i, _)| i)
            .collect();
        Sheet {
            names: self.names.clone(),
            columns: self
                .columns
                .iter()
                .map(|c| keep.iter().map(|&i| c[i].clone()).collect())
                .collect(),
        }
    }

    fn with(mut self, name: &str, cells: Vec<Option<String>>) -> Sheet {
        self.names.push(name.to_string());
        self.columns.push(cells);
        self
    }

    /// A column as numbers, or `None` when a cell of it is no number: a category.
    fn numbers(&self, name: &str) -> Option<Vec<f64>> {
        self.column(name)
            .iter()
            .map(|cell| match cell {
                None => Some(f64::NAN),
                Some(text) => text.parse::<f64>().ok(),
            })
            .collect()
    }

    /// A column as the columns that hold it fixed: itself when it is numbers, else one of 1
    /// and 0 for each of its levels but the first in the order of the labels.
    fn fixed(&self, name: &str) -> Vec<Vec<f64>> {
        if let Some(values) = self.numbers(name) {
            return vec![values];
        }
        let cells = self.column(name);
        let mut levels: Vec<&str> = cells.iter().flatten().map(|s| s.as_str()).collect();
        levels.sort_unstable();
        levels.dedup();
        levels[1..]
            .iter()
            .map(|level| {
                cells
                    .iter()
                    .map(|cell| match cell {
                        None => f64::NAN,
                        Some(text) => f64::from(u8::from(text == level)),
                    })
                    .collect()
            })
            .collect()
    }
}

fn shipped(name: &str) -> Sheet {
    let path = root().join(format!("packages/tier1/datasets/data/{name}.csv"));
    Sheet::from_csv(&std::fs::read_to_string(path).unwrap())
}

/// The small frame the reference script types in, and the same with gaps.
fn small(gaps: bool) -> Sheet {
    let mut a = vec![
        "2.1", "3.4", "1.9", "5.2", "4.4", "3.8", "2.7", "6.1", "5.5", "4.0", "3.1", "2.2",
    ];
    let b = [
        "1.0", "2.2", "1.4", "3.9", "3.1", "2.4", "2.0", "4.8", "4.1", "2.9", "2.5", "1.1",
    ];
    let mut c = vec![
        "5.0", "4.1", "5.5", "2.2", "3.0", "3.6", "4.4", "1.5", "2.1", "3.3", "3.9", "5.1",
    ];
    let d = ["0", "1", "0", "1", "1", "0", "0", "1", "1", "0", "1", "0"];
    let g = ["u", "v", "w", "u", "v", "w", "u", "v", "w", "u", "v", "w"];
    let sum: Vec<String> = a
        .iter()
        .zip(&b)
        .map(|(a, b)| (a.parse::<f64>().unwrap() + 2.0 * b.parse::<f64>().unwrap()).to_string())
        .collect();
    let sum: Vec<&str> = sum.iter().map(|s| s.as_str()).collect();
    if gaps {
        a[2] = "NA";
        a[7] = "NA";
        c[4] = "NA";
    }
    Sheet::typed(&[
        ("a", &a),
        ("b", &b),
        ("c", &c),
        ("d", &d),
        ("g", &g),
        ("sum", &sum),
    ])
}

#[test]
fn the_partial_correlation_its_test_and_its_interval_agree_with_r() {
    let wages = shipped("wages").rows_where("year", "2019");
    let lwage: Vec<Option<String>> = wages
        .column("wage")
        .iter()
        .map(|cell| {
            cell.as_ref()
                .map(|w| w.parse::<f64>().unwrap().ln().to_string())
        })
        .collect();
    let wages = wages.with("lwage", lwage);
    let staff = shipped("staff");
    let (small_frame, gaps) = (small(false), small(true));
    let reference = reference();
    let cases = reference["cases"].as_array().unwrap();
    let (mut tested, mut determined, mut with_cor_test) = (0, 0, 0);
    for case in cases {
        let sheet = match case["frame"].as_str().unwrap() {
            "wages2019" => &wages,
            "staff" => &staff,
            "small" => &small_frame,
            "gaps" => &gaps,
            other => panic!("a frame the test does not know: {other}"),
        };
        let (x, y) = (case["x"].as_str().unwrap(), case["y"].as_str().unwrap());
        let given: Vec<&str> = case["given"]
            .as_array()
            .unwrap()
            .iter()
            .map(|g| g.as_str().unwrap())
            .collect();
        let said = format!("{} {x} {y} given {given:?}", case["frame"]);
        let record = record(case["frame"].as_str().unwrap());
        // The case as the record names it: the two variables and those given, and for the
        // wages the rows it is of.
        let mut named = format!("{x} and {y}");
        if !given.is_empty() {
            named.push_str(&format!(" given {}", given.join(", ")));
        }
        if case["frame"] == "wages2019" {
            named.push_str(", the rows of 2019");
        }
        let level = number(&case["level"]);
        if level != 0.95 {
            named.push_str(&format!(", at {level}"));
        }
        let (xs, ys) = (sheet.numbers(x).unwrap(), sheet.numbers(y).unwrap());
        let held: Vec<Vec<f64>> = given.iter().flat_map(|g| sheet.fixed(g)).collect();
        // R's k counts the columns given, a category by its levels less one.
        assert_eq!(held.len() as u64, case["k"].as_u64().unwrap(), "{said}");
        let rows: Vec<usize> = (0..xs.len())
            .filter(|&i| !xs[i].is_nan() && !ys[i].is_nan() && held.iter().all(|h| !h[i].is_nan()))
            .collect();
        assert_eq!(rows.len() as u64, case["n"].as_u64().unwrap(), "{said}");
        let pick = |v: &[f64]| -> Vec<f64> { rows.iter().map(|&i| v[i]).collect() };
        let chosen: Vec<Vec<f64>> = held.iter().map(|h| pick(h)).collect();
        let got = partial(&pick(&xs), &pick(&ys), &chosen, level);
        // Whether those given determine one of the two is R's yes or no, and is found so here.
        record.same(
            &format!("{named}: determined by those given"),
            &matches!(got, Err(Untestable::Determined(_))),
            &case["determined"].as_bool().unwrap(),
        );
        if case["determined"].as_bool().unwrap() {
            determined += 1;
            continue;
        }
        let got = got.unwrap_or_else(|why| panic!("{said}: {why:?}"));
        record.same(
            &format!("{named}: rows"),
            &(got.n as u64),
            &case["n"].as_u64().unwrap(),
        );
        record.same(
            &format!("{named}: degrees of freedom"),
            &(got.df as u64),
            &case["df"].as_u64().unwrap(),
        );
        for (name, value) in [
            ("r", got.r),
            ("t", got.t),
            ("p", got.p),
            ("lower", got.lower),
            ("upper", got.upper),
        ] {
            record.close(
                &format!("{named}: {name}"),
                value,
                number(&case[name]),
                1e-9,
                0.0,
            );
        }
        // With nothing given, R's own `cor.test` says the same.
        if let Some(own) = case.get("cor_test") {
            for (name, value) in [
                ("r", got.r),
                ("p", got.p),
                ("lower", got.lower),
                ("upper", got.upper),
            ] {
                record.close(
                    &format!("{named}: {name}, against cor.test"),
                    value,
                    number(&own[name]),
                    1e-9,
                    0.0,
                );
            }
            with_cor_test += 1;
        }
        // The two variables the other way round give the same: the engine against itself,
        // and so no part of the record.
        let turned = partial(&pick(&ys), &pick(&xs), &chosen, level).unwrap();
        assert!(
            close(turned.r, got.r, 1e-12) && close(turned.p, got.p, 1e-9),
            "{said}"
        );
        tested += 1;
    }
    assert_eq!((tested, determined, with_cor_test), (21, 5, 8));
}

#[test]
fn what_cannot_be_tested_is_said_and_given_no_number() {
    let x = [1.0, 2.0, 4.0, 3.0, 6.0, 5.0, 8.0, 7.0];
    let y = [2.0, 1.0, 3.0, 5.0, 4.0, 7.0, 6.0, 9.0];
    let flat = [3.0; 8];
    let edge = zeff_validation::check(FUNCTION, REFERENCE, "edge cases");
    assert_eq!(
        partial(&flat, &y, &[], 0.95),
        Err(Untestable::Constant(true))
    );
    assert_eq!(
        partial(&x, &flat, &[], 0.95),
        Err(Untestable::Constant(false))
    );
    edge.edge(
        "one of the two variables does not vary",
        "not tested, said to be constant, and no number given",
    );
    // One of the two is a combination of those given.
    let double: Vec<f64> = x.iter().map(|v| 2.0 * v + 1.0).collect();
    assert_eq!(
        partial(&double, &y, &[x.to_vec()], 0.95),
        Err(Untestable::Determined(true))
    );
    assert_eq!(
        partial(&y, &double, &[x.to_vec()], 0.95),
        Err(Untestable::Determined(false))
    );
    edge.edge(
        "one of the two variables is a combination of those given",
        "not tested, said to be determined by them, and no number given",
    );
    // Too few rows for the columns given.
    assert_eq!(
        partial(&x[..3], &y[..3], &[], 0.95),
        Err(Untestable::TooFewRows)
    );
    edge.edge(
        "three rows and nothing given",
        "not tested: the rows are too few",
    );
    let (g1, g2, g3, g4): (Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>) = (
        vec![1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0],
        vec![0.5, 1.5, 0.2, 0.9, 1.1, 0.3, 0.8, 1.7],
        vec![9.0, 1.0, 4.0, 2.0, 8.0, 3.0, 7.0, 5.0],
        vec![0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0, 1.0],
    );
    assert!(partial(&x, &y, &[g1.clone(), g2.clone(), g3.clone()], 0.95).is_ok());
    assert_eq!(
        partial(
            &x,
            &y,
            &[
                g1.clone(),
                g2.clone(),
                g3.clone(),
                g4.clone(),
                x.iter().map(|v| v * v).collect()
            ],
            0.95
        ),
        Err(Untestable::TooFewRows)
    );
    edge.edge(
        "eight rows and five columns given",
        "not tested: the rows are too few; with three columns given it is tested",
    );
    // A column given twice is one column: the degrees of freedom do not count it again.
    let once = partial(&x, &y, std::slice::from_ref(&g2), 0.95).unwrap();
    let twice = partial(&x, &y, &[g2.clone(), g2.clone()], 0.95).unwrap();
    assert_eq!(once.df, twice.df);
    assert!(close(once.r, twice.r, 1e-12) && close(once.p, twice.p, 1e-10));
    edge.edge(
        "a column given twice",
        "one column: the degrees of freedom do not count it again",
    );
    // A perfect line: r is 1, the p value 0 and the interval the point.
    let line = partial(&x, &double, &[], 0.95).unwrap();
    assert_eq!(
        (line.r, line.p, line.lower, line.upper),
        (1.0, 0.0, 1.0, 1.0)
    );
    edge.edge(
        "one variable an exact line in the other",
        "r is 1, the p value 0 and the interval the point 1",
    );
    // A wider level gives a wider interval about the same estimate.
    let (narrow, wide) = (
        partial(&x, &y, &[], 0.90).unwrap(),
        partial(&x, &y, &[], 0.99).unwrap(),
    );
    assert!(wide.lower < narrow.lower && narrow.upper < wide.upper && wide.r == narrow.r);
}

/// The least rows that are tested, a change of units, and the sign of a perfect line (release
/// 0.10.0, step 49a2: the weekly mutation run found the two counts held only from well
/// inside, the tolerance for "determined" only on numbers near one, and the statistic of a
/// perfect line not at all).
#[test]
fn the_least_rows_a_change_of_units_and_the_sign_of_a_perfect_line() {
    let x = [1.0, 2.0, 4.0, 3.0, 6.0, 5.0, 8.0, 7.0];
    let y = [2.0, 1.0, 3.0, 5.0, 4.0, 7.0, 6.0, 9.0];
    // Four rows and nothing given are the fewest that are tested, on two degrees of freedom.
    // R 4.6.0, cor.test(c(1, 2, 4, 3), c(2, 1, 3, 5)): the estimate, t, the p value and the
    // interval.
    let four = partial(&x[..4], &y[..4], &[], 0.95).unwrap();
    assert_eq!((four.n, four.df), (4, 2.0));
    for (got, want) in [
        (four.r, 0.529_150_262_212_918_2),
        (four.t, 0.881_917_103_688_197_1),
        (four.p, 0.470_849_737_787_081_8),
        (four.lower, -0.878_919_837_303_419_4),
        (four.upper, 0.987_854_547_868_651_5),
    ] {
        assert!(close(got, want, 1e-10), "{got} {want}");
    }
    // Eight rows with four columns given are the fewest for four: two degrees of freedom
    // again. R 4.6.0: the correlation r of the residuals of lm(x ~ g1 + g2 + g3 + g4) and of
    // lm(y ~ g1 + g2 + g3 + g4), t = r sqrt(2 / (1 - r^2)), p = 2 pt(-|t|, 2), and the
    // interval tanh(atanh(r) -+ qnorm(0.975) / sqrt(8 - 3 - 4)).
    let given = [
        vec![1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0],
        vec![0.5, 1.5, 0.2, 0.9, 1.1, 0.3, 0.8, 1.7],
        vec![9.0, 1.0, 4.0, 2.0, 8.0, 3.0, 7.0, 5.0],
        vec![0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0, 1.0],
    ];
    let eight = partial(&x, &y, &given, 0.95).unwrap();
    assert_eq!((eight.n, eight.df), (8, 2.0));
    for (got, want) in [
        (eight.r, 0.806_318_588_694_58),
        (eight.t, 1.927_882_334_041_529),
        (eight.p, 0.193_681_411_305_42),
        (eight.lower, -0.687_683_864_611_343_1),
        (eight.upper, 0.995_753_829_052_430_8),
    ] {
        assert!(close(got, want, 1e-9), "{got} {want}");
    }
    // One row fewer of each is too few.
    assert_eq!(
        partial(&x[..3], &y[..3], &[], 0.95),
        Err(Untestable::TooFewRows)
    );
    let seven: Vec<Vec<f64>> = given.iter().map(|g| g[..7].to_vec()).collect();
    assert_eq!(
        partial(&x[..7], &y[..7], &seven, 0.95),
        Err(Untestable::TooFewRows)
    );

    // A change of units changes nothing: "determined" is judged against the variation of
    // the variable itself. In units a hundred million times smaller or larger, the two are
    // tested as before, with the same figures.
    let plain = partial(&x, &y, &[], 0.95).unwrap();
    let one = partial(&x, &y, std::slice::from_ref(&given[1]), 0.95).unwrap();
    for unit in [1e-8, 1e8] {
        let (xs, ys): (Vec<f64>, Vec<f64>) = (
            x.iter().map(|v| v * unit).collect(),
            y.iter().map(|v| v * unit).collect(),
        );
        for (scaled, same) in [
            (partial(&xs, &ys, &[], 0.95), &plain),
            (partial(&xs, &y, &[], 0.95), &plain),
            (partial(&x, &ys, &[], 0.95), &plain),
            (
                partial(&xs, &ys, std::slice::from_ref(&given[1]), 0.95),
                &one,
            ),
        ] {
            let scaled = scaled.unwrap();
            assert!(
                close(scaled.r, same.r, 1e-10) && close(scaled.p, same.p, 1e-8),
                "{unit}: {scaled:?} {same:?}"
            );
            assert_eq!((scaled.n, scaled.df), (same.n, same.df));
        }
        // And a variable that those given determine is determined in any units.
        let double: Vec<f64> = x.iter().map(|v| (2.0 * v + 1.0) * unit).collect();
        assert_eq!(
            partial(&double, &y, &[x.to_vec()], 0.95),
            Err(Untestable::Determined(true)),
            "{unit}"
        );
        assert_eq!(
            partial(&y, &double, &[x.to_vec()], 0.95),
            Err(Untestable::Determined(false)),
            "{unit}"
        );
        assert_eq!(
            partial(&double, &ys, &[x.to_vec()], 0.95),
            Err(Untestable::Determined(true)),
            "{unit}"
        );
    }

    // A perfect line: the statistic is infinite, with the sign of the slope.
    let rising: Vec<f64> = x.iter().map(|v| 2.0 * v + 1.0).collect();
    let falling: Vec<f64> = x.iter().map(|v| 1.0 - 2.0 * v).collect();
    let up = partial(&x, &rising, &[], 0.95).unwrap();
    assert_eq!((up.r, up.t, up.p), (1.0, f64::INFINITY, 0.0));
    let down = partial(&x, &falling, &[], 0.95).unwrap();
    assert_eq!((down.r, down.t, down.p), (-1.0, f64::NEG_INFINITY, 0.0));
    assert_eq!((down.lower, down.upper), (-1.0, -1.0));
}

fn go(script: &str) -> (i32, String, String) {
    let outcome = run(script);
    (
        outcome.exit_code,
        outcome.output.stdout.clone(),
        outcome.output.stderr.clone(),
    )
}

fn printed(script: &str) -> String {
    let (exit, stdout, stderr) = go(script);
    assert_eq!(exit, 0, "{script}\n{stderr}");
    stdout
}

const EARNINGS: &str = "let w = dataset(wages).where(year == 2019).add(lwage = log(wage))\nlet earnings = dag {\n    [female, ability] -> educ\n    [female, educ, exper, union, ability] -> lwage\n    female -> union\n    [age, educ] -> exper\n    latent ability\n}\n";

#[test]
fn the_graph_of_the_open_decision_is_contradicted_twice_on_wages() {
    let out = printed(&format!(
        "{EARNINGS}earnings.implied_independencies(data: w)\n"
    ));
    assert_eq!(
        out,
        "implied_independencies · 7 statements, 6 tested on w\n\n  variable   independent of   given                  r   95% CI                p   p (holm)       N\n  age        educ                               -0.005   [-0.056, 0.045]   0.837      1.000   1,518\n  age        female                             -0.014   [-0.065, 0.036]   0.575      1.000   1,518\n  age        union                               0.085   [0.035, 0.135]    0.001      0.006   1,518\n  educ       union            female            -0.038   [-0.088, 0.012]   0.139      0.558   1,518\n  exper      female           educ              -0.014   [-0.065, 0.036]   0.578      1.000   1,516\n  exper      union            educ               0.085   [0.035, 0.135]    0.001      0.006   1,516\n  age        lwage            educ, exper   not tested\n\nthe data contradict 2 of the 6 statements tested, at the 5% level, the p values adjusted for 6 tests by `holm`: age and union; exper and union given educ\nnot tested: age and lwage given educ, exper: educ and exper determine age in these rows, so nothing of it is left to test\nlatent, in no statement: ability\n"
    );
    let edge = zeff_validation::check(FUNCTION, REFERENCE, "edge cases");
    edge.edge(
        "wages of 2019: a statement, age and lwage given educ and exper, whose given variables determine age",
        "printed as not tested with the reason, and counted among neither the tested nor the adjusted",
    );
    edge.edge(
        "wages of 2019: a latent variable, ability, in the graph",
        "in no statement, and named under the table",
    );
    // As values: the number contradicted, the number tested, and the correlations.
    let out = printed(&format!(
        "{EARNINGS}let r = earnings.implied_independencies(data: w)\nprint(r.statistic(), r.n_obs(), type_of(r))\n"
    ));
    assert_eq!(out, "2 6 TestResult\n");
    // Without an adjustment the p values are those of each test alone; at 99% the intervals
    // are wider and the two still stand.
    let out = printed(&format!(
        "{EARNINGS}earnings.implied_independencies(data: w, adjust: none, level: 0.99)\n"
    ));
    assert!(
        out.contains("  age        union                               0.085   [0.019, 0.150]    0.001   1,518\n")
            && out.contains("the data contradict 2 of the 6 statements tested, at the 1% level, the p values not adjusted: age and union; exper and union given educ\n")
            && !out.contains("p (holm)"),
        "{out}"
    );
    // Bonferroni is the raw p value times six, at most one.
    let out = printed(&format!(
        "{EARNINGS}earnings.implied_independencies(data: w, adjust: bonferroni)\n"
    ));
    let line = out
        .lines()
        .find(|line| line.starts_with("  educ       union"))
        .unwrap_or_default();
    assert!(
        out.contains("p (bonferroni)") && line.contains("0.139") && line.contains("0.837"),
        "{out}"
    );
}

/// What the function does at the boundaries through a script, asserted here and entered in
/// the validation record as edge cases; the output in full is held by the snapshots below.
#[test]
fn the_boundaries_are_refused_or_said_to_be_untested() {
    let edge = zeff_validation::check(FUNCTION, REFERENCE, "edge cases");
    for (script, code, phrase) in [
        (
            "dag { x -> m -> y }.implied_independencies(data: dataset(staff))",
            "Z0101",
            "the graph has nodes that are no variable of staff: m, x, y",
        ),
        (
            "dag {\n    age -- training\n    training -> tenure\n}.implied_independencies(data: dataset(staff))",
            "Z0401",
            "the graph has an undirected edge, `--`, so `implied_independencies` cannot say what it implies",
        ),
        (
            "dag { age -> training -> tenure }.implied_independencies(data: dataset(staff), level: 1.5)",
            "Z0401",
            "a confidence level between 0 and 1, but this is 1.5",
        ),
    ] {
        let (exit, _, stderr) = go(&format!("{script}\n"));
        assert_eq!(exit, 1, "{script}\n{stderr}");
        assert!(stderr.contains(code), "{script}\n{stderr}");
        assert!(stderr.contains(phrase), "{script}\n{stderr}");
        edge.edge(script, &format!("refused, {code}: {phrase}"));
    }
    // A category, a variable with one value, and rows too few: each statement is printed as
    // not tested, with its reason, and the others are tested.
    let small = "let small = frame(a = [2.1, 3.4, 1.9, 5.2, 4.4, 3.8, 2.7, 6.1, 5.5, 4.0, 3.1, 2.2], b = [1.0, 2.2, 1.4, 3.9, 3.1, 2.4, 2.0, 4.8, 4.1, 2.9, 2.5, 1.1], c = [5.0, 4.1, 5.5, 2.2, 3.0, 3.6, 4.4, 1.5, 2.1, 3.3, 3.9, 5.1], g = category([\"u\", \"v\", \"w\", \"u\", \"v\", \"w\", \"u\", \"v\", \"w\", \"u\", \"v\", \"w\"]), flat = [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1])\n";
    for (graph, data, phrase, case, outcome) in [
        (
            "dag {\n    g -> [a, c]\n    b\n}",
            "small",
            "not tested: b and g: g is a category of 3 levels, and a correlation is of numbers",
            "a statement of a category",
            "printed as not tested: a correlation is of numbers",
        ),
        (
            "dag {\n    a -> c\n    flat\n}",
            "small",
            "not tested: a and flat: flat has one value in the rows that have every variable",
            "a statement of a variable with one value",
            "printed as not tested: it has one value in the rows that have every variable",
        ),
        (
            "dag { b -> [a, c] }",
            "small.where(a > 5)",
            "not tested: a and c given b: 3 rows with every variable are too few",
            "three rows with every variable, and one variable given",
            "printed as not tested: the rows are too few",
        ),
    ] {
        let out = printed(&format!(
            "{small}{graph}.implied_independencies(data: {data})\n"
        ));
        assert!(out.contains(phrase), "{out}");
        edge.edge(case, outcome);
    }
    // A graph that implies nothing has nothing to test.
    let out = printed(&format!(
        "{small}dag {{ a -> b }}.implied_independencies(data: small)\n"
    ));
    assert!(
        out.contains("0 statements tested on small")
            && out.contains("so the data have nothing of it to test"),
        "{out}"
    );
    edge.edge(
        "dag { a -> b }, which implies no independence",
        "0 statements tested: the data have nothing of it to test",
    );
}

/// Twelve rows with a category of two levels, one of a single level, a text, a date, and two
/// variables that are exact functions of `a`: the kinds of variable a frame may hold that the
/// frames above do not.
const KINDS: &str = "let f = frame(\n    a = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],\n    b = [2, 1, 4, 3, 7, 5, 6, 9, 8, 12, 10, 11],\n    c = [5, 3, 6, 1, 2, 8, 4, 9, 7, 3, 6, 5],\n    s = [\"no\", \"yes\", \"no\", \"no\", \"yes\", \"yes\", \"no\", \"yes\", \"yes\", \"no\", \"yes\", \"no\"],\n    one = [\"k\", \"k\", \"k\", \"k\", \"k\", \"k\", \"k\", \"k\", \"k\", \"k\", \"k\", \"k\"],\n    d = [date(\"2026-01-01\"), date(\"2026-01-02\"), date(\"2026-01-03\"), date(\"2026-01-04\"), date(\"2026-01-05\"), date(\"2026-01-06\"), date(\"2026-01-07\"), date(\"2026-01-08\"), date(\"2026-01-09\"), date(\"2026-01-10\"), date(\"2026-01-11\"), date(\"2026-01-12\")],\n).add(g = to(s, Category), k = to(one, Category), z = 0 - a, twice = 2 * a, s01 = to(s == \"yes\", Int))\n";

/// The kinds of variable no test had put into a tested statement (found in the coverage
/// report of 10 December 2026, release 0.10.0, step 49a3).
#[test]
fn a_category_of_two_levels_is_its_0_and_1_and_other_kinds_are_said() {
    let edge = zeff_validation::check(FUNCTION, REFERENCE, "edge cases");
    let tested = |graph: &str, data: &str| {
        printed(&format!(
            "{KINDS}{graph}.implied_independencies(data: {data})\n"
        ))
    };
    // A category of two levels is tested as 0 and 1, its second level the 1: as one of the
    // pair, and as the variable given. The figures are those of the same variable written as
    // numbers, which are R's (cor.test of c and the 0/1: 0.394, [-0.232, 0.789], p 0.205; the
    // residuals of a and of c on the 0/1: 0.259, [-0.404, 0.743], p 0.442).
    let as_category = tested("dag {\n    a -> g\n    c\n}", "f");
    let as_numbers = tested("dag {\n    a -> s01\n    c\n}", "f");
    assert_eq!(as_category, as_numbers.replace("s01", "g  "));
    assert!(
        as_category.contains(
            "  c          g                        0.394   [-0.232, 0.789]   0.205      0.410   12"
        ),
        "{as_category}"
    );
    let given_category = tested("dag { g -> [a, c] }", "f");
    let given_numbers = tested("dag { s01 -> [a, c] }", "f");
    assert_eq!(given_category, given_numbers.replace("s01", "g  "));
    assert!(
        given_category.contains(
            "  a          c                g       0.259   [-0.404, 0.743]   0.442      0.442   12"
        ),
        "{given_category}"
    );
    edge.edge(
        "a category of two levels, as one of the pair and as the variable given",
        "tested as 0 and 1: the same lines as the variable written as numbers",
    );
    // A category of one level holds nothing fixed: the statement is tested as if nothing
    // were given, on every row that has the category.
    let alone = tested("dag {\n    a\n    c\n}", "f");
    let given_one = tested("dag { k -> [a, c] }", "f");
    let figures = |out: &str| {
        out.lines()
            .find(|line| line.starts_with("  a          c"))
            .map(|line| line[34..].trim().to_string())
            .unwrap()
    };
    assert_eq!(figures(&alone), figures(&given_one), "{given_one}");
    edge.edge(
        "a category of one level given",
        "tested with the figures of the statement with nothing given",
    );
    // Where the category of one level is missing, the row is left out, as a row is that
    // lacks any variable of the statement: ten rows of the twelve, with the figures of the
    // ten (R 4.6.0, cor.test of the two on those rows: 0.171, [-0.514, 0.723], p 0.637).
    let gaps = "let h = frame(\n    a = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],\n    c = [5, 3, 6, 1, 2, 8, 4, 9, 7, 3, 6, 5],\n    one = [\"k\", NA, \"k\", \"k\", \"k\", \"k\", \"k\", NA, \"k\", \"k\", \"k\", \"k\"],\n).add(k = to(one, Category))\n";
    let with_gaps = printed(&format!(
        "{gaps}dag {{ k -> [a, c] }}.implied_independencies(data: h)\n"
    ));
    let the_ten = printed(&format!(
        "{gaps}dag {{\n    a\n    c\n}}.implied_independencies(data: h.where(!is_missing(one)))\n"
    ));
    let all_twelve = printed(&format!(
        "{gaps}dag {{\n    a\n    c\n}}.implied_independencies(data: h)\n"
    ));
    assert!(
        with_gaps.contains(
            "  a          c                k       0.171   [-0.514, 0.723]   0.637      0.637   10"
        ),
        "{with_gaps}"
    );
    assert_eq!(figures(&with_gaps), figures(&the_ten), "{the_ten}");
    assert!(figures(&all_twelve).ends_with("12"), "{all_twelve}");
    assert_ne!(figures(&with_gaps), figures(&all_twelve));
    for (graph, data, phrase, case, outcome) in [
        (
            "dag {\n    a -> d\n    c\n}",
            "f",
            "not tested: c and d: d is a date, and a correlation is of numbers",
            "a statement of a date",
            "printed as not tested: a correlation is of numbers",
        ),
        (
            "dag {\n    a -> s\n    c\n}",
            "f",
            "not tested: c and s: s is text, and a correlation is of numbers",
            "a statement of a text",
            "printed as not tested: a correlation is of numbers",
        ),
        (
            "dag { d -> [a, c] }",
            "f",
            "not tested: a and c given d: d is a date: make it a category to hold it fixed",
            "a date given",
            "printed as not tested: make it a category to hold it fixed",
        ),
        (
            "dag { a -> [twice, c] }",
            "f",
            "not tested: c and twice given a: a determines twice in these rows, so nothing of it is left to test",
            "one variable given that determines one of the pair",
            "printed as not tested: nothing of it is left to test",
        ),
        (
            "dag {\n    b\n    c\n}",
            "f.where(a == 1)",
            "not tested: b and c: 1 row with every variable is too few",
            "one row with every variable",
            "printed as not tested: 1 row is too few",
        ),
        (
            "dag {\n    z\n    a\n}",
            "f",
            "  a          z                        -1.000   [-1.000, -1.000]   <0.001     <0.001   12",
            "two variables of which one is the other with its sign changed",
            "r = -1.000 with the interval [-1.000, -1.000] and p < 0.001",
        ),
    ] {
        let out = tested(graph, data);
        assert!(out.contains(phrase), "{out}");
        edge.edge(case, outcome);
    }
}

#[test]
fn every_form_and_every_message() {
    let (exit, stdout, stderr) = go(&format!(
        "{EARNINGS}earnings.implied_independencies(data: w)\nearnings.implied_independencies(data: w, adjust: none)\nearnings.implied_independencies(data: w, adjust: bh, level: 0.9)\nlet r = earnings.implied_independencies(data: w)\nr.estimates()\nlet g = dag {{\n    ability -> training -> productivity\n    ability -> productivity\n    training -> tenure -> productivity\n    [age, region] -> training\n    latent ability\n}}\ng.implied_independencies(data: dataset(staff))\nlet small = frame(a = [2.1, 3.4, 1.9, 5.2, 4.4, 3.8, 2.7, 6.1, 5.5, 4.0, 3.1, 2.2], b = [1.0, 2.2, 1.4, 3.9, 3.1, 2.4, 2.0, 4.8, 4.1, 2.9, 2.5, 1.1], c = [5.0, 4.1, 5.5, 2.2, 3.0, 3.6, 4.4, 1.5, 2.1, 3.3, 3.9, 5.1], d = [false, true, false, true, true, false, false, true, true, false, true, false], g = category([\"u\", \"v\", \"w\", \"u\", \"v\", \"w\", \"u\", \"v\", \"w\", \"u\", \"v\", \"w\"]), flat = [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1], word = [\"p\", \"q\", \"p\", \"q\", \"p\", \"q\", \"p\", \"q\", \"p\", \"q\", \"p\", \"q\"])\nlet small = small.add(sum = a + 2 * b)\ndag {{\n    b -> [a, c]\n}}.implied_independencies(data: small)\ndag {{\n    g -> [a, c]\n    b -> d\n}}.implied_independencies(data: small)\ndag {{\n    [a, b] -> sum\n    sum -> c\n    a -> flat\n    word -> d\n}}.implied_independencies(data: small)\ndag {{ a -> b }}.implied_independencies(data: small)\ndag {{\n    a -> b\n    c\n    selected d\n}}.implied_independencies(data: small.where(d))\ndag {{ b -> [a, c] }}.implied_independencies(data: small.where(a > 5))\n"
    ));
    assert_eq!(exit, 0, "{stderr}");
    insta::assert_snapshot!("tested_forms", format!("{stdout}---\n{stderr}"));
    let mut all = String::new();
    for script in [
        "dag { x -> m -> y }.implied_independencies(data: dataset(staff))\n",
        "dag {\n    age -> training\n    wage -> training\n    tenure\n}.implied_independencies(data: dataset(staff))\n",
        "dag { age -> training -> tenure }.implied_independencies(data: dataset(staff), level: 1.5)\n",
        "dag { age -> training -> tenure }.implied_independencies(data: dataset(staff), adjust: tukey)\n",
        "dag { age -> training -> tenure }.implied_independencies(data: 3)\n",
        "dag { age -> training -> tenure }.implied_independencies(dataset(staff), holm, 0.95, 4)\n",
        "dag {\n    age -- training\n    training -> tenure\n}.implied_independencies(data: dataset(staff))\n",
    ] {
        let (exit, _, stderr) = go(script);
        assert_eq!(exit, 1, "{script}");
        all.push_str(&stderr);
        all.push('\n');
    }
    insta::assert_snapshot!("tested_messages", all);
}
