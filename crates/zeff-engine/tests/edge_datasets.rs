//! The edge-case datasets that had no file (release 0.10.0, step 46h; Engine and Project
//! Specification, section 13, "Edge-case datasets"; testing handbook, section 1): clusters and
//! fixed-effect groups of one row, exact collinearity, extreme weights and empty groups, each a
//! fixed file of `tests/datasets/` written by `tests/reference/edge_datasets.py`. Every method
//! that takes a cluster, a fixed effect, a formula, weights or groups is run on the file made
//! for it, and what it gives (a value, a note, a warning or a refusal) is stored with this
//! test; none may end in an internal error. Where the answer is a number, R's number is in
//! `tests/reference/r/edge_datasets.json` and the two are compared in full.

use zeff_testkit::{root, run_with};

const REFERENCE: &str = "r/edge_datasets.json";

/// R's numbers that Zeff prints in a table, held as printed.
const AS_PRINTED: [&str; 2] = ["vif of x1", "ivreg: Cragg-Donald F"];

/// The four files, and the lines that read each into a script.
const SINGLETONS: &str = "let s = import(\"data/singletons.csv\")\n";
const COLLINEAR: &str = "let c = import(\"data/collinear.csv\")\n";
const WEIGHTS: &str = "let e = import(\"data/extreme_weights.csv\")\n";
const GROUPS: &str = "let g = import(\"data/empty_groups.csv\").add(place = category(site))\nlet k = g.where(kept == 1)\n";

fn file(name: &str) -> Vec<u8> {
    std::fs::read(root().join("tests/datasets").join(name)).unwrap()
}

/// What a script gives on one of the files: its exit code, what it printed and what it said.
fn outcome(name: &str, script: &str) -> (i32, String, String) {
    let bytes = file(name);
    let path = format!("data/{name}");
    let outcome = run_with(&[(path.as_str(), bytes.as_slice())], script);
    (
        outcome.exit_code,
        outcome.output.stdout,
        outcome.output.stderr,
    )
}

/// The outcome of a case in a line, for the validation record: the refusal, or that there is
/// an answer and the codes of what was said with it.
fn in_a_line(code: i32, err: &str) -> String {
    let said: Vec<&str> = err
        .lines()
        .filter(|line| !line.contains("read as CSV"))
        .filter(|line| {
            line.starts_with("error[") || line.starts_with("warning[") || line.starts_with("note:")
        })
        .collect();
    if code != 0 {
        let refusal = said.iter().find(|line| line.starts_with("error[")).unwrap();
        return (*refusal).to_string();
    }
    if said.is_empty() {
        return "an answer, and nothing said".to_string();
    }
    let short: Vec<String> = said
        .iter()
        .map(|line| match line.split_once(']') {
            Some((code, _)) if line.starts_with("warning[") => {
                code.trim_start_matches("warning[").to_string()
            }
            _ => (*line).to_string(),
        })
        .collect();
    format!("an answer, with: {}", short.join("; "))
}

/// Run every case of a file, hold each away from an internal error, enter it in the record as
/// an edge case of its function, and give back the whole as one text to store.
fn stored(name: &str, prelude: &str, cases: &[(&str, &str, &str)]) -> String {
    let mut all = String::new();
    for (function, case, call) in cases {
        let (code, out, err) = outcome(name, &format!("{prelude}{call}\n"));
        assert!(
            !err.contains("Z9001") && !err.contains("internal error") && !out.contains("Z9001"),
            "{name}, {call}: {err}"
        );
        assert!(
            code == 0 || err.contains("error[Z"),
            "{name}, {call}: stopped without a coded refusal: {err}"
        );
        zeff_validation::check(function, zeff_validation::STORED, name)
            .edge(&format!("{case}: `{call}`"), &in_a_line(code, &err));
        all.push_str(&format!(
            "==== {function} · {case}\n{call}\n---- exit {code}\n{out}---- said\n{err}\n"
        ));
    }
    all
}

#[test]
fn clusters_and_fixed_effect_groups_of_one_row() {
    let text = stored(
        "singletons.csv",
        SINGLETONS,
        &[
            (
                "reg",
                "three of ten clusters of one row",
                "s.reg(y ~ x, cluster: firm)",
            ),
            (
                "reg",
                "all but one cluster of one row",
                "s.reg(y ~ x, cluster: pair)",
            ),
            (
                "reg",
                "every cluster of one row",
                "s.reg(y ~ x, cluster: id)",
            ),
            (
                "reg",
                "three of ten fixed-effect groups of one row",
                "s.reg(y ~ x, fe: firm)",
            ),
            (
                "reg",
                "singletons under fixed effects and clusters of the same variable",
                "s.reg(y ~ x, fe: firm, cluster: firm)",
            ),
            (
                "reg",
                "one fixed-effect group of two rows and the rest singletons",
                "s.reg(y ~ x, fe: pair)",
            ),
            (
                "reg",
                "every fixed-effect group a singleton",
                "s.reg(y ~ x, fe: id)",
            ),
            (
                "ivreg",
                "three of ten clusters of one row",
                "s.ivreg(y ~ x, instruments: x ~ id, cluster: firm)",
            ),
            (
                "ivreg",
                "three of ten fixed-effect groups of one row",
                "s.ivreg(y ~ x, instruments: x ~ id, fe: firm)",
            ),
            (
                "ivreg",
                "every fixed-effect group a singleton",
                "s.ivreg(y ~ x, instruments: x ~ treated, fe: id)",
            ),
            (
                "glm",
                "three of ten clusters of one row",
                "s.glm(treated ~ x, family: binomial, cluster: firm)",
            ),
            (
                "glm",
                "every cluster of one row",
                "s.glm(treated ~ x, family: binomial, cluster: id)",
            ),
            (
                "glm",
                "fixed effects, not of this release",
                "s.glm(treated ~ x, family: binomial, fe: firm)",
            ),
            (
                "t_test",
                "three groups, one of one row",
                "s.t_test(y, group: arm)",
            ),
            (
                "t_test",
                "two groups, one of one row",
                "s.where(arm != \"a\").t_test(y, group: arm)",
            ),
            (
                "t_test",
                "two groups, one of one row, variances pooled",
                "s.where(arm != \"a\").t_test(y, group: arm, equal_var: true)",
            ),
            (
                "wilcoxon_test",
                "two groups, one of one row",
                "s.where(arm != \"a\").wilcoxon_test(y, group: arm)",
            ),
            (
                "variance_test",
                "two groups, one of one row",
                "s.where(arm != \"a\").variance_test(y, group: arm)",
            ),
            (
                "variance_test",
                "three groups, one of one row",
                "s.variance_test(y, group: arm)",
            ),
            (
                "proportion_test",
                "two groups, one of one row",
                "s.where(arm != \"a\").proportion_test(treated, group: arm)",
            ),
            (
                "anova",
                "Welch's, a group of one row",
                "s.anova(y, group: arm)",
            ),
            (
                "anova",
                "the variances pooled, a group of one row",
                "s.anova(y, group: arm, equal_var: true)",
            ),
            (
                "anova",
                "three of ten groups of one row",
                "s.anova(y, group: firm, equal_var: true)",
            ),
            (
                "kruskal_test",
                "a group of one row",
                "s.kruskal_test(y, group: arm)",
            ),
            ("mean", "groups of one row", "s.mean(y, by: firm)"),
            ("sd", "groups of one row", "s.sd(y, by: firm)"),
            ("variance", "groups of one row", "s.variance(y, by: arm)"),
            ("median", "groups of one row", "s.median(y, by: arm)"),
            (
                "quantile of a frame",
                "groups of one row",
                "s.quantile(y, 0.9, by: arm)",
            ),
            ("min of a frame", "groups of one row", "s.min(y, by: arm)"),
            ("max of a frame", "groups of one row", "s.max(y, by: arm)"),
            ("sum", "groups of one row", "s.sum(y, by: arm)"),
            (
                "summary of a frame",
                "a group of one row",
                "s.summary(y, by: arm)",
            ),
            ("describe", "a group of one row", "s.describe(by: arm)"),
            (
                "aggregate",
                "a group of one row",
                "s.aggregate(m = mean(y), s = sd(y), n = n(), by: arm)",
            ),
        ],
    );
    insta::assert_snapshot!("singletons", text);
}

#[test]
fn exact_collinearity() {
    let text = stored(
        "collinear.csv",
        COLLINEAR,
        &[
            (
                "reg",
                "a regressor the sum of two others",
                "c.reg(y ~ x1 + x2 + x3)",
            ),
            (
                "reg",
                "the same three in another order",
                "c.reg(y ~ x3 + x1 + x2)",
            ),
            ("reg", "a regressor twice another", "c.reg(y ~ x1 + x4)"),
            (
                "reg",
                "a regressor that is the constant",
                "c.reg(y ~ x1 + one)",
            ),
            (
                "reg",
                "indicators that sum to one",
                "c.reg(y ~ x1 + d_day + d_evening + d_night)",
            ),
            (
                "reg",
                "a category and the indicator of its base level",
                "c.reg(y ~ x1 + category(shift) + d_day)",
            ),
            (
                "reg",
                "three collinear regressors at once",
                "c.reg(y ~ x1 + x2 + x3 + x4 + one)",
            ),
            (
                "reg",
                "collinear regressors under fixed effects",
                "c.reg(y ~ x1 + x2 + x3, fe: shift)",
            ),
            (
                "reg",
                "a regressor the fixed effects absorb",
                "c.reg(y ~ x1 + d_day, fe: shift)",
            ),
            (
                "reg",
                "collinear regressors under robust errors",
                "c.reg(y ~ x1 + x2 + x3, se: robust)",
            ),
            (
                "reg",
                "collinear regressors under clustered errors",
                "c.reg(y ~ x1 + x2 + x3, cluster: shift)",
            ),
            (
                "reg",
                "no regressor left but the constant",
                "c.reg(y ~ one)",
            ),
            (
                "glm",
                "a regressor the sum of two others",
                "c.glm(high ~ x1 + x2 + x3, family: binomial)",
            ),
            (
                "glm",
                "a regressor twice another",
                "c.glm(high ~ x1 + x4, family: binomial)",
            ),
            (
                "glm",
                "indicators that sum to one",
                "c.glm(high ~ x1 + d_day + d_evening + d_night, family: binomial)",
            ),
            (
                "ivreg",
                "an instrument three times another",
                "c.ivreg(y ~ x1 + x2, instruments: x1 ~ z1 + z2)",
            ),
            (
                "ivreg",
                "a regressor twice the instrumented one",
                "c.ivreg(y ~ x1 + x4, instruments: x1 ~ z1)",
            ),
            (
                "ivreg",
                "the instrumented regressor a sum of the others",
                "c.ivreg(y ~ x2 + x3 + x1, instruments: x1 ~ z1)",
            ),
            (
                "ivreg",
                "the only instrument is the constant",
                "c.ivreg(y ~ x1, instruments: x1 ~ one)",
            ),
            (
                "first_stage",
                "the fit dropped the instrumented regressor",
                "c.ivreg(y ~ x2 + x3 + x1, instruments: x1 ~ z1).first_stage()",
            ),
            (
                "vif",
                "a regressor dropped as collinear",
                "c.reg(y ~ x1 + x2 + x3).vif()",
            ),
            (
                "test",
                "a restriction on the terms that are left",
                "c.reg(y ~ x1 + x2 + x3).test(x1 == x2)",
            ),
            (
                "test",
                "a restriction on the term that was dropped",
                "c.reg(y ~ x1 + x2 + x3).test(x3 == 0)",
            ),
            (
                "margins",
                "a regressor dropped as collinear",
                "c.reg(y ~ x1 + x2 + x3).margins(x1)",
            ),
            (
                "margins",
                "the slope of the regressor that was dropped",
                "c.reg(y ~ x1 + x2 + x3).margins(x3)",
            ),
            (
                "predict",
                "a regressor dropped as collinear",
                "c.add(p = c.reg(y ~ x1 + x2 + x3).predict(newdata: c)).head(3)",
            ),
            (
                "compare",
                "two fits that differ by a collinear regressor",
                "compare(c.reg(y ~ x1 + x2), c.reg(y ~ x1 + x2 + x3))",
            ),
            (
                "coef",
                "a regressor dropped as collinear",
                "c.reg(y ~ x1 + x2 + x3).coef()",
            ),
            (
                "vcov",
                "a regressor dropped as collinear",
                "c.reg(y ~ x1 + x2 + x3).vcov()",
            ),
            (
                "influence",
                "a regressor dropped as collinear",
                "c.reg(y ~ x1 + x2 + x3).influence().head(3)",
            ),
            (
                "correlation",
                "variables that are exact sums and multiples",
                "c.correlation([x1, x2, x3, x4])",
            ),
        ],
    );
    insta::assert_snapshot!("collinear", text);
}

#[test]
fn extreme_weights() {
    let text = stored(
        "extreme_weights.csv",
        WEIGHTS,
        &[
            (
                "mean",
                "weights over eighteen powers of ten",
                "e.mean(y, weights: w_wide)",
            ),
            (
                "mean",
                "all the weight on one row",
                "e.mean(y, weights: w_one)",
            ),
            (
                "mean",
                "a third of the weights zero",
                "e.mean(y, weights: w_zero)",
            ),
            ("mean", "every weight 1e-300", "e.mean(y, weights: w_tiny)"),
            ("mean", "every weight 1e300", "e.mean(y, weights: w_huge)"),
            (
                "mean",
                "a row of a million copies",
                "e.mean(y, weights: w_count, weight_type: frequency)",
            ),
            (
                "mean",
                "a negative weight",
                "e.mean(y, weights: w_negative)",
            ),
            ("mean", "a missing weight", "e.mean(y, weights: w_missing)"),
            (
                "sd",
                "weights over eighteen powers of ten",
                "e.sd(y, weights: w_wide)",
            ),
            ("sd", "all the weight on one row", "e.sd(y, weights: w_one)"),
            ("sd", "every weight 1e-300", "e.sd(y, weights: w_tiny)"),
            ("sd", "every weight 1e300", "e.sd(y, weights: w_huge)"),
            (
                "sd",
                "a row of a million copies",
                "e.sd(y, weights: w_count, weight_type: frequency)",
            ),
            (
                "variance",
                "counts of 1e300, more than can be counted",
                "e.variance(y, weights: w_huge, weight_type: frequency)",
            ),
            (
                "mean",
                "counts of 1e300, more than can be counted",
                "e.mean(y, weights: w_huge, weight_type: frequency)",
            ),
            (
                "summary of a frame",
                "counts of 1e300, more than can be counted",
                "e.summary(y, weights: w_huge, weight_type: frequency)",
            ),
            (
                "variance",
                "a row of a million copies",
                "e.variance(y, weights: w_count, weight_type: frequency)",
            ),
            (
                "variance",
                "every weight 1e-300, as counts",
                "e.variance(y, weights: w_tiny, weight_type: frequency)",
            ),
            (
                "median",
                "weights over eighteen powers of ten",
                "e.median(y, weights: w_wide)",
            ),
            (
                "median",
                "all the weight on one row",
                "e.median(y, weights: w_one)",
            ),
            (
                "quantile of a frame",
                "weights over eighteen powers of ten",
                "e.quantile(y, 0.9, weights: w_wide)",
            ),
            (
                "min of a frame",
                "a third of the weights zero",
                "e.min(y, weights: w_zero)",
            ),
            (
                "max of a frame",
                "all the weight on one row",
                "e.max(y, weights: w_one)",
            ),
            ("sum", "every weight 1e300", "e.sum(y, weights: w_huge)"),
            (
                "sum",
                "weights over eighteen powers of ten",
                "e.sum(y, weights: w_wide)",
            ),
            (
                "summary of a frame",
                "weights over eighteen powers of ten",
                "e.summary(y, weights: w_wide)",
            ),
            (
                "summary of a frame",
                "all the weight on one row",
                "e.summary(y, weights: w_one)",
            ),
            (
                "reg",
                "weights over eighteen powers of ten",
                "e.reg(y ~ x, weights: w_wide)",
            ),
            (
                "reg",
                "all the weight on one row",
                "e.reg(y ~ x, weights: w_one)",
            ),
            (
                "reg",
                "a third of the weights zero",
                "e.reg(y ~ x, weights: w_zero)",
            ),
            (
                "reg",
                "every weight 1e-300",
                "e.reg(y ~ x, weights: w_tiny)",
            ),
            ("reg", "every weight 1e300", "e.reg(y ~ x, weights: w_huge)"),
            (
                "reg",
                "a row of a million copies",
                "e.reg(y ~ x, weights: w_count, weight_type: frequency)",
            ),
            (
                "reg",
                "a negative weight",
                "e.reg(y ~ x, weights: w_negative)",
            ),
            (
                "reg",
                "a missing weight",
                "e.reg(y ~ x, weights: w_missing)",
            ),
            (
                "reg",
                "extreme weights under robust errors",
                "e.reg(y ~ x, weights: w_wide, se: robust)",
            ),
            (
                "ivreg",
                "weights over eighteen powers of ten",
                "e.ivreg(y ~ x, instruments: x ~ id, weights: w_wide)",
            ),
            (
                "ivreg",
                "all the weight on one row",
                "e.ivreg(y ~ x, instruments: x ~ id, weights: w_one)",
            ),
            (
                "glm",
                "weights over eighteen powers of ten",
                "e.glm(passed ~ x, family: binomial, weights: w_wide)",
            ),
            (
                "glm",
                "all the weight on one row",
                "e.glm(passed ~ x, family: binomial, weights: w_one)",
            ),
            (
                "glm",
                "every weight 1e-300",
                "e.glm(passed ~ x, family: binomial, weights: w_tiny)",
            ),
            (
                "glm",
                "every weight 1e300",
                "e.glm(passed ~ x, family: binomial, weights: w_huge)",
            ),
            (
                "glm",
                "a row of a million copies",
                "e.glm(passed ~ x, family: binomial, weights: w_count, weight_type: frequency)",
            ),
            (
                "glm",
                "a negative weight",
                "e.glm(passed ~ x, family: binomial, weights: w_negative)",
            ),
            (
                "t_test",
                "sampling weights, which a test cannot use",
                "e.t_test(y, group: group, weights: w_wide)",
            ),
            (
                "t_test",
                "a row of a million copies",
                "e.t_test(y, group: group, weights: w_count, weight_type: frequency)",
            ),
            (
                "t_test",
                "all the weight on one row",
                "e.t_test(y, weights: w_one, weight_type: frequency)",
            ),
            (
                "t_test",
                "counts of 1e300, more than can be counted",
                "e.t_test(y, group: group, weights: w_huge, weight_type: frequency)",
            ),
            (
                "t_test",
                "counts in the thousands of millions",
                "e.add(many = w_count * 9e9).t_test(y, group: group, weights: many, weight_type: frequency)",
            ),
            (
                "anova",
                "counts of 1e300, more than can be counted",
                "e.anova(y, group: group, weights: w_huge, weight_type: frequency)",
            ),
            (
                "chi2_test",
                "counts of 1e300, more than can be counted",
                "e.chi2_test(passed, group, weights: w_huge, weight_type: frequency)",
            ),
            (
                "chi2_test",
                "counts in the thousands of millions",
                "e.add(many = w_count * 9e9).chi2_test(passed, group, weights: many, weight_type: frequency)",
            ),
            (
                "fisher_test",
                "counts in the thousands of millions, more tables than it walks through",
                "e.add(many = w_count * 9e9).fisher_test(passed, group, weights: many, weight_type: frequency)",
            ),
            (
                "wilcoxon_test",
                "counts in the thousands of millions, more rows than it ranks",
                "e.add(many = w_count * 9e9).wilcoxon_test(y, group: group, weights: many, weight_type: frequency)",
            ),
            (
                "wilcoxon_test",
                "counts of 1e300, more than can be counted",
                "e.wilcoxon_test(y, group: group, weights: w_huge, weight_type: frequency)",
            ),
            (
                "kruskal_test",
                "counts in the thousands of millions, more rows than it ranks",
                "e.add(many = w_count * 9e9).kruskal_test(y, group: group, weights: many, weight_type: frequency)",
            ),
            (
                "reg",
                "counts of 1e300, more than can be counted",
                "e.reg(y ~ x, weights: w_huge, weight_type: frequency)",
            ),
            (
                "glm",
                "counts of 1e300, more than can be counted",
                "e.glm(passed ~ x, family: binomial, weights: w_huge, weight_type: frequency)",
            ),
            (
                "proportion_test",
                "a row of a million copies",
                "e.proportion_test(passed, p: 0.5, weights: w_count, weight_type: frequency)",
            ),
            (
                "chi2_test",
                "a row of a million copies",
                "e.chi2_test(passed, group, weights: w_count, weight_type: frequency)",
            ),
            (
                "fisher_test",
                "a row of a million copies",
                "e.fisher_test(passed, group, weights: w_count, weight_type: frequency)",
            ),
            (
                "mcnemar_test",
                "a row of a million copies",
                "e.add(again = to(x > 6, Int)).mcnemar_test(passed, again, weights: w_count, weight_type: frequency)",
            ),
            (
                "wilcoxon_test",
                "a row of a million copies",
                "e.wilcoxon_test(y, group: group, weights: w_count, weight_type: frequency)",
            ),
            (
                "kruskal_test",
                "a row of a million copies",
                "e.kruskal_test(y, group: group, weights: w_count, weight_type: frequency)",
            ),
            (
                "anova",
                "a row of a million copies",
                "e.anova(y, group: group, weights: w_count, weight_type: frequency)",
            ),
            (
                "anova",
                "all the weight on one row",
                "e.anova(y, group: group, weights: w_one, weight_type: frequency)",
            ),
        ],
    );
    insta::assert_snapshot!("extreme_weights", text);
}

#[test]
fn empty_groups() {
    let text = stored(
        "empty_groups.csv",
        GROUPS,
        &[
            (
                "mean",
                "a group with no value and a group of one",
                "g.mean(y, by: place)",
            ),
            (
                "mean",
                "a group whose name is missing",
                "g.mean(y, by: ward)",
            ),
            ("mean", "levels with no row at all", "k.mean(y, by: place)"),
            (
                "mean",
                "every value of the frame missing",
                "g.where(site == \"d\").mean(y)",
            ),
            (
                "mean",
                "a frame with no row, by groups",
                "g.where(id > 99).mean(y, by: place)",
            ),
            (
                "sd",
                "a group with no value and a group of one",
                "g.sd(y, by: place)",
            ),
            (
                "variance",
                "a group with no value and a group of one",
                "g.variance(y, by: place)",
            ),
            ("median", "a group with no value", "g.median(y, by: place)"),
            (
                "quantile of a frame",
                "a group with no value",
                "g.quantile(y, 0.5, by: place)",
            ),
            (
                "min of a frame",
                "a group with no value",
                "g.min(y, by: place)",
            ),
            (
                "max of a frame",
                "a group with no value",
                "g.max(y, by: place)",
            ),
            ("sum", "a group with no value", "g.sum(y, by: place)"),
            (
                "summary of a frame",
                "a group with no value",
                "g.summary(y, by: place)",
            ),
            ("describe", "a group with no value", "g.describe(by: place)"),
            (
                "aggregate",
                "a group with no value",
                "g.aggregate(m = mean(y), s = sd(y), n = n(), by: place)",
            ),
            (
                "aggregate",
                "levels with no row at all",
                "k.aggregate(m = mean(y), n = n(), by: place)",
            ),
            ("tabulate", "levels with no row at all", "k.tabulate(place)"),
            (
                "tabulate",
                "a group whose name is missing",
                "g.tabulate(ward)",
            ),
            (
                "t_test",
                "a group whose name is missing beside two others",
                "g.t_test(y, group: ward)",
            ),
            (
                "t_test",
                "one group empty and the other of one value",
                "g.where(site == \"c\" || site == \"d\").t_test(y, group: place)",
            ),
            (
                "t_test",
                "two levels with no row",
                "k.t_test(y, group: place)",
            ),
            (
                "t_test",
                "a frame with no row",
                "g.where(id > 99).t_test(y, group: place)",
            ),
            (
                "wilcoxon_test",
                "two levels with no row",
                "k.wilcoxon_test(y, group: place)",
            ),
            (
                "variance_test",
                "a group with no value and a group of one",
                "g.variance_test(y, group: place)",
            ),
            (
                "proportion_test",
                "two levels with no row",
                "k.proportion_test(passed, group: place)",
            ),
            (
                "anova",
                "Welch's, a group with no value and a group of one",
                "g.anova(y, group: place)",
            ),
            (
                "anova",
                "the variances pooled, a group with no value",
                "g.anova(y, group: place, equal_var: true)",
            ),
            (
                "anova",
                "two levels with no row",
                "k.anova(y, group: place)",
            ),
            (
                "kruskal_test",
                "a group with no value and a group of one",
                "g.kruskal_test(y, group: place)",
            ),
            (
                "chi2_test",
                "a level with no row in a table",
                "k.chi2_test(passed, place)",
            ),
            (
                "fisher_test",
                "a level with no row in a table",
                "k.fisher_test(passed, place)",
            ),
            (
                "reg",
                "a level with no value among the regressors",
                "g.reg(y ~ x + place)",
            ),
            (
                "reg",
                "two levels with no row among the regressors",
                "k.reg(y ~ x + place)",
            ),
            (
                "reg",
                "a fixed-effect group with no value and one of one",
                "g.reg(y ~ x, fe: site)",
            ),
            ("reg", "two clusters", "k.reg(y ~ x, cluster: site)"),
            (
                "reg",
                "every value of the outcome missing",
                "g.where(site == \"d\").reg(y ~ x)",
            ),
            ("reg", "a frame with no row", "g.where(id > 99).reg(y ~ x)"),
            (
                "glm",
                "every level with rows",
                "g.glm(passed ~ x + place, family: binomial)",
            ),
            (
                "glm",
                "two levels with no row among the regressors",
                "k.glm(passed ~ x + place, family: binomial)",
            ),
            (
                "glm",
                "a frame with no row",
                "g.where(id > 99).glm(passed ~ x, family: binomial)",
            ),
            (
                "ivreg",
                "two levels with no row among the regressors",
                "k.ivreg(y ~ x + place, instruments: x ~ id)",
            ),
            (
                "boxplot of a frame",
                "a group with no value",
                "g.boxplot(y, group: place)",
            ),
            (
                "histogram of a frame",
                "a group with no value",
                "g.histogram(y, by: place)",
            ),
            ("bar", "a group with no value", "g.bar(place, y)"),
        ],
    );
    insta::assert_snapshot!("empty_groups", text);
}

/// Values at the ends of the number scale (release 0.10.0, step 48a; open decisions #324 and
/// #362): `magnitudes.csv`, a file of the testing handbook's edge cases since 0.1.0, whose
/// `tiny` holds values near 1e-301. A figure with no unit is computed and is right; a result
/// in the unit of the data, whose variance no number holds, is refused and says how to change
/// the unit. The figures themselves are held to exact values in `small_scale.rs`.
#[test]
fn values_too_small_to_square() {
    let text = stored(
        "magnitudes.csv",
        "let m = import(\"data/magnitudes.csv\").add(half = offset > 1000000000.5, x = wide / 1e7)\n",
        &[
            (
                "correlation",
                "a variable near 1e-301",
                "m.correlation([offset, wide, tiny])",
            ),
            (
                "correlation",
                "a variable near 1e-301, with p-values",
                "m.correlation([wide, tiny], p_values: true)",
            ),
            (
                "correlation",
                "a variable near 1e-301, by ranks",
                "m.correlation([wide, tiny], method: spearman)",
            ),
            (
                "covariance",
                "a variable near 1e-301",
                "m.covariance([wide, tiny])",
            ),
            ("skewness", "values near 1e-301", "m.skewness(tiny)"),
            ("kurtosis", "values near 1e-301", "m.kurtosis(tiny)"),
            ("sd", "values near 1e-301", "m.sd(tiny)"),
            (
                "variance",
                "values near 1e-301, whose variance no number holds",
                "m.variance(tiny)",
            ),
            (
                "standardize",
                "values near 1e-301",
                "m.add(z = standardize(tiny)).summary([z])",
            ),
            (
                "t_test",
                "values near 1e-301, one sample",
                "m.t_test(tiny, mu: 0)",
            ),
            (
                "t_test",
                "values near 1e-301, two groups",
                "m.t_test(tiny, group: half)",
            ),
            ("anova", "values near 1e-301", "m.anova(tiny, group: half)"),
            (
                "anova",
                "values near 1e-301, by a formula",
                "m.anova(tiny ~ half)",
            ),
            (
                "variance_test",
                "values near 1e-301",
                "m.variance_test(tiny, group: half)",
            ),
            (
                "wilcoxon_test",
                "values near 1e-301, by ranks",
                "m.wilcoxon_test(tiny, group: half)",
            ),
            (
                "kruskal_test",
                "values near 1e-301, by ranks",
                "m.kruskal_test(tiny, group: half)",
            ),
            ("shapiro_test", "values near 1e-301", "m.shapiro_test(tiny)"),
            (
                "reliability",
                "an item near 1e-301",
                "m.reliability([tiny, x])",
            ),
            ("reg", "an outcome near 1e-301", "m.reg(tiny ~ x)"),
            ("reg", "a regressor near 1e-301", "m.reg(x ~ tiny)"),
            (
                "reg",
                "the outcome near 1e-301 in a unit that can be squared",
                "m.add(t = tiny * 1e300).reg(t ~ x)",
            ),
        ],
    );
    insta::assert_snapshot!("magnitudes", text);
}

/// R's numbers of a file.
fn reference(dataset: &str) -> serde_json::Value {
    let text =
        std::fs::read_to_string(root().join("tests/reference/r/edge_datasets.json")).unwrap();
    let all: serde_json::Value = serde_json::from_str(&text).unwrap();
    all["values"][dataset].clone()
}

/// Hold a list of numbers of Zeff to R's. Each case names the function it is entered under,
/// R's key, and the expression of Zeff, which one script prints in full after the others.
fn compared(name: &str, dataset: &str, prelude: &str, cases: &[(&str, &str, &str)]) {
    let wanted = reference(dataset);
    let mut script = String::from(prelude);
    for (_, _, expression) in cases {
        script.push_str(&format!("print(to({expression}, Str))\n"));
    }
    let (code, out, err) = outcome(name, &script);
    assert_eq!(code, 0, "{err}");
    let printed: Vec<&str> = out.lines().collect();
    assert_eq!(printed.len(), cases.len(), "{out}\n{err}");
    let mut seen = std::collections::BTreeSet::new();
    for ((function, key, expression), got) in cases.iter().zip(printed) {
        let want: f64 = wanted[*key]
            .as_str()
            .unwrap_or_else(|| panic!("R has no value called {key}"))
            .parse()
            .unwrap();
        let got: f64 = got
            .parse()
            .unwrap_or_else(|_| panic!("{expression}: {got}"));
        zeff_validation::check(function, REFERENCE, name).close(key, got, want, 1e-9, 1e-12);
        seen.insert(*key);
    }
    // Every number R wrote for the file is read by a case, but the two that Zeff prints in
    // a table, which are held as printed.
    for key in wanted.as_object().unwrap().keys() {
        assert!(
            seen.contains(key.as_str()) || AS_PRINTED.contains(&key.as_str()),
            "{dataset}: no case reads R's `{key}`"
        );
    }
}

#[test]
fn the_numbers_on_singletons_are_rs() {
    let prelude = format!(
        "{SINGLETONS}let firm = s.reg(y ~ x, cluster: firm)\nlet pair = s.reg(y ~ x, cluster: pair)\nlet id = s.reg(y ~ x, cluster: id)\nlet within = s.reg(y ~ x, fe: firm)\nlet both = s.reg(y ~ x, fe: firm, cluster: firm)\nlet lfirm = s.glm(treated ~ x, family: binomial, cluster: firm)\nlet lid = s.glm(treated ~ x, family: binomial, cluster: id)\nlet bc = s.where(arm != \"a\")\nlet v2 = bc.variance_test(y, group: arm)\nlet v3 = s.variance_test(y, group: arm)\nlet kw = s.kruskal_test(y, group: arm)\nlet w = bc.wilcoxon_test(y, group: arm)\nlet arms = s.aggregate(m = mean(y), s = sd(y), by: arm)\nlet firms = s.aggregate(m = mean(y), s = sd(y), by: firm)\n"
    );
    compared(
        "singletons.csv",
        "singletons",
        &prelude,
        &[
            (
                "reg",
                "reg, cluster: firm: estimate of (Intercept)",
                "firm.coef()[\"(intercept)\"]",
            ),
            (
                "reg",
                "reg, cluster: firm: std.error of (Intercept)",
                "firm.std_errors()[\"(intercept)\"]",
            ),
            (
                "reg",
                "reg, cluster: firm: estimate of x",
                "firm.coef()[\"x\"]",
            ),
            (
                "reg",
                "reg, cluster: firm: std.error of x",
                "firm.std_errors()[\"x\"]",
            ),
            (
                "reg",
                "reg, cluster: pair: estimate of (Intercept)",
                "pair.coef()[\"(intercept)\"]",
            ),
            (
                "reg",
                "reg, cluster: pair: std.error of (Intercept)",
                "pair.std_errors()[\"(intercept)\"]",
            ),
            (
                "reg",
                "reg, cluster: pair: estimate of x",
                "pair.coef()[\"x\"]",
            ),
            (
                "reg",
                "reg, cluster: pair: std.error of x",
                "pair.std_errors()[\"x\"]",
            ),
            (
                "reg",
                "reg, cluster: id: estimate of (Intercept)",
                "id.coef()[\"(intercept)\"]",
            ),
            (
                "reg",
                "reg, cluster: id: std.error of (Intercept)",
                "id.std_errors()[\"(intercept)\"]",
            ),
            ("reg", "reg, cluster: id: estimate of x", "id.coef()[\"x\"]"),
            (
                "reg",
                "reg, cluster: id: std.error of x",
                "id.std_errors()[\"x\"]",
            ),
            ("reg", "reg, fe: firm: rows used", "within.n_obs()"),
            (
                "reg",
                "reg, fe: firm: estimate of x",
                "within.coef()[\"x\"]",
            ),
            (
                "reg",
                "reg, fe: firm: std.error of x",
                "within.std_errors()[\"x\"]",
            ),
            (
                "reg",
                "reg, fe: firm, cluster: firm: std.error of x",
                "both.std_errors()[\"x\"]",
            ),
            (
                "glm",
                "glm, cluster: firm: estimate of (Intercept)",
                "lfirm.coef()[\"(intercept)\"]",
            ),
            (
                "glm",
                "glm, cluster: firm: std.error of (Intercept)",
                "lfirm.std_errors()[\"(intercept)\"]",
            ),
            (
                "glm",
                "glm, cluster: firm: estimate of x",
                "lfirm.coef()[\"x\"]",
            ),
            (
                "glm",
                "glm, cluster: firm: std.error of x",
                "lfirm.std_errors()[\"x\"]",
            ),
            (
                "glm",
                "glm, cluster: id: estimate of (Intercept)",
                "lid.coef()[\"(intercept)\"]",
            ),
            (
                "glm",
                "glm, cluster: id: std.error of (Intercept)",
                "lid.std_errors()[\"(intercept)\"]",
            ),
            (
                "glm",
                "glm, cluster: id: estimate of x",
                "lid.coef()[\"x\"]",
            ),
            (
                "glm",
                "glm, cluster: id: std.error of x",
                "lid.std_errors()[\"x\"]",
            ),
            (
                "variance_test",
                "variance_test, b and c: F",
                "v2.statistic()",
            ),
            (
                "variance_test",
                "variance_test, b and c: p",
                "v2.p_values()",
            ),
            (
                "variance_test",
                "variance_test, three groups: F",
                "v3.statistic()",
            ),
            (
                "variance_test",
                "variance_test, three groups: p",
                "v3.p_values()",
            ),
            ("kruskal_test", "kruskal_test: H", "kw.statistic()"),
            ("kruskal_test", "kruskal_test: p", "kw.p_values()"),
            (
                "wilcoxon_test",
                "wilcoxon_test, b and c: W",
                "w.statistic()",
            ),
            ("wilcoxon_test", "wilcoxon_test, b and c: p", "w.p_values()"),
            (
                "aggregate",
                "mean, by: arm: c",
                "arms.where(arm == \"c\").sum(m)",
            ),
            (
                "aggregate",
                "sd, by: arm: b",
                "arms.where(arm == \"b\").sum(s)",
            ),
            (
                "aggregate",
                "mean, by: firm: f04",
                "firms.where(firm == \"f04\").sum(m)",
            ),
            (
                "aggregate",
                "sd, by: firm: f04",
                "firms.where(firm == \"f04\").sum(s)",
            ),
        ],
    );
}

#[test]
fn the_numbers_on_collinear_are_rs() {
    let prelude = format!(
        "{COLLINEAR}let a = c.reg(y ~ x1 + x2 + x3)\nlet b = c.reg(y ~ x3 + x1 + x2)\nlet d = c.reg(y ~ x1 + x4)\nlet i = c.reg(y ~ x1 + d_day + d_evening + d_night)\nlet w = c.reg(y ~ x1 + x2 + x3, fe: shift)\nlet l = c.glm(high ~ x1 + x2 + x3, family: binomial)\nlet iv = c.ivreg(y ~ x1 + x2, instruments: x1 ~ z1 + z2)\n"
    );
    compared(
        "collinear.csv",
        "collinear",
        &prelude,
        &[
            (
                "reg",
                "reg, y ~ x1 + x2 + x3: estimate of (Intercept)",
                "a.coef()[\"(intercept)\"]",
            ),
            (
                "reg",
                "reg, y ~ x1 + x2 + x3: std.error of (Intercept)",
                "a.std_errors()[\"(intercept)\"]",
            ),
            (
                "reg",
                "reg, y ~ x1 + x2 + x3: estimate of x1",
                "a.coef()[\"x1\"]",
            ),
            (
                "reg",
                "reg, y ~ x1 + x2 + x3: std.error of x1",
                "a.std_errors()[\"x1\"]",
            ),
            (
                "reg",
                "reg, y ~ x1 + x2 + x3: estimate of x2",
                "a.coef()[\"x2\"]",
            ),
            (
                "reg",
                "reg, y ~ x1 + x2 + x3: std.error of x2",
                "a.std_errors()[\"x2\"]",
            ),
            (
                "reg",
                "reg, y ~ x3 + x1 + x2: estimate of x3",
                "b.coef()[\"x3\"]",
            ),
            (
                "reg",
                "reg, y ~ x3 + x1 + x2: std.error of x3",
                "b.std_errors()[\"x3\"]",
            ),
            (
                "reg",
                "reg, y ~ x3 + x1 + x2: estimate of x1",
                "b.coef()[\"x1\"]",
            ),
            (
                "reg",
                "reg, y ~ x3 + x1 + x2: std.error of x1",
                "b.std_errors()[\"x1\"]",
            ),
            (
                "reg",
                "reg, y ~ x1 + x4: estimate of (Intercept)",
                "d.coef()[\"(intercept)\"]",
            ),
            (
                "reg",
                "reg, y ~ x1 + x4: std.error of (Intercept)",
                "d.std_errors()[\"(intercept)\"]",
            ),
            (
                "reg",
                "reg, y ~ x1 + x4: estimate of x1",
                "d.coef()[\"x1\"]",
            ),
            (
                "reg",
                "reg, y ~ x1 + x4: std.error of x1",
                "d.std_errors()[\"x1\"]",
            ),
            (
                "reg",
                "reg, the three indicators: estimate of x1",
                "i.coef()[\"x1\"]",
            ),
            (
                "reg",
                "reg, the three indicators: std.error of x1",
                "i.std_errors()[\"x1\"]",
            ),
            (
                "reg",
                "reg, the three indicators: estimate of d_day",
                "i.coef()[\"d_day\"]",
            ),
            (
                "reg",
                "reg, the three indicators: std.error of d_day",
                "i.std_errors()[\"d_day\"]",
            ),
            (
                "reg",
                "reg, the three indicators: estimate of d_evening",
                "i.coef()[\"d_evening\"]",
            ),
            (
                "reg",
                "reg, the three indicators: std.error of d_evening",
                "i.std_errors()[\"d_evening\"]",
            ),
            ("reg", "reg, fe: shift: estimate of x1", "w.coef()[\"x1\"]"),
            (
                "reg",
                "reg, fe: shift: std.error of x1",
                "w.std_errors()[\"x1\"]",
            ),
            ("reg", "reg, fe: shift: estimate of x2", "w.coef()[\"x2\"]"),
            (
                "glm",
                "glm, high ~ x1 + x2 + x3: estimate of (Intercept)",
                "l.coef()[\"(intercept)\"]",
            ),
            (
                "glm",
                "glm, high ~ x1 + x2 + x3: std.error of (Intercept)",
                "l.std_errors()[\"(intercept)\"]",
            ),
            (
                "glm",
                "glm, high ~ x1 + x2 + x3: estimate of x1",
                "l.coef()[\"x1\"]",
            ),
            (
                "glm",
                "glm, high ~ x1 + x2 + x3: std.error of x1",
                "l.std_errors()[\"x1\"]",
            ),
            (
                "glm",
                "glm, high ~ x1 + x2 + x3: estimate of x2",
                "l.coef()[\"x2\"]",
            ),
            (
                "glm",
                "glm, high ~ x1 + x2 + x3: std.error of x2",
                "l.std_errors()[\"x2\"]",
            ),
            ("test", "test, x1 == x2: F", "a.test(x1 == x2).statistic()"),
            ("ivreg", "ivreg: estimate of x1", "iv.coef()[\"x1\"]"),
            ("ivreg", "ivreg: std.error of x1", "iv.std_errors()[\"x1\"]"),
            ("ivreg", "ivreg: estimate of x2", "iv.coef()[\"x2\"]"),
        ],
    );
    // The variance inflation factor and the first-stage F are printed in a table, which a
    // script cannot read a cell of: they are held as printed, to R's 2.77485535544963 and
    // 29.8942572212696.
    let (_, out, _) = outcome("collinear.csv", &format!("{prelude}a.vif()\niv\n"));
    assert!(out.contains("x1     2.775"), "{out}");
    assert!(out.contains("Cragg–Donald F 29.89"), "{out}");
}

#[test]
fn the_numbers_on_extreme_weights_are_rs() {
    let prelude = format!(
        "{WEIGHTS}let fr = e.reg(y ~ x, weights: w_count, weight_type: frequency)\nlet fl = e.glm(passed ~ x, family: binomial, weights: w_count, weight_type: frequency)\n"
    );
    compared(
        "extreme_weights.csv",
        "extreme_weights",
        &prelude,
        &[
            (
                "mean",
                "mean, weights: w_wide",
                "e.mean(y, weights: w_wide)",
            ),
            ("sd", "sd, weights: w_wide", "e.sd(y, weights: w_wide)"),
            (
                "mean",
                "mean, weights: w_zero",
                "e.mean(y, weights: w_zero)",
            ),
            ("sd", "sd, weights: w_zero", "e.sd(y, weights: w_zero)"),
            (
                "mean",
                "mean, weights: w_tiny",
                "e.mean(y, weights: w_tiny)",
            ),
            ("sd", "sd, weights: w_tiny", "e.sd(y, weights: w_tiny)"),
            (
                "mean",
                "mean, weights: w_huge",
                "e.mean(y, weights: w_huge)",
            ),
            ("sd", "sd, weights: w_huge", "e.sd(y, weights: w_huge)"),
            ("mean", "mean, weights: w_one", "e.mean(y, weights: w_one)"),
            (
                "mean",
                "mean, weights: w_count, frequency",
                "e.mean(y, weights: w_count, weight_type: frequency)",
            ),
            (
                "sd",
                "sd, weights: w_count, frequency",
                "e.sd(y, weights: w_count, weight_type: frequency)",
            ),
            (
                "variance",
                "variance, weights: w_count, frequency",
                "e.variance(y, weights: w_count, weight_type: frequency)",
            ),
            (
                "mean",
                "mean, weights: w_missing",
                "e.mean(y, weights: w_missing)",
            ),
            ("sum", "sum, weights: w_wide", "e.sum(y, weights: w_wide)"),
            (
                "median",
                "median, weights: w_wide",
                "e.median(y, weights: w_wide)",
            ),
            (
                "quantile of a frame",
                "quantile 0.9, weights: w_wide",
                "e.quantile(y, 0.9, weights: w_wide)",
            ),
            (
                "reg",
                "reg, weights: w_wide: estimate of (Intercept)",
                "e.reg(y ~ x, weights: w_wide).coef()[\"(intercept)\"]",
            ),
            (
                "reg",
                "reg, weights: w_wide: estimate of x",
                "e.reg(y ~ x, weights: w_wide).coef()[\"x\"]",
            ),
            (
                "reg",
                "reg, weights: w_zero: estimate of (Intercept)",
                "e.reg(y ~ x, weights: w_zero).coef()[\"(intercept)\"]",
            ),
            (
                "reg",
                "reg, weights: w_zero: estimate of x",
                "e.reg(y ~ x, weights: w_zero).coef()[\"x\"]",
            ),
            (
                "reg",
                "reg, weights: w_tiny: estimate of (Intercept)",
                "e.reg(y ~ x, weights: w_tiny).coef()[\"(intercept)\"]",
            ),
            (
                "reg",
                "reg, weights: w_tiny: estimate of x",
                "e.reg(y ~ x, weights: w_tiny).coef()[\"x\"]",
            ),
            (
                "reg",
                "reg, weights: w_huge: estimate of (Intercept)",
                "e.reg(y ~ x, weights: w_huge).coef()[\"(intercept)\"]",
            ),
            (
                "reg",
                "reg, weights: w_huge: estimate of x",
                "e.reg(y ~ x, weights: w_huge).coef()[\"x\"]",
            ),
            (
                "reg",
                "reg, no weights: estimate of x",
                "e.reg(y ~ x, weights: w_huge).coef()[\"x\"]",
            ),
            (
                "reg",
                "reg, weights: w_count, frequency: rows",
                "fr.n_obs()",
            ),
            (
                "reg",
                "reg, weights: w_count, frequency: estimate of (Intercept)",
                "fr.coef()[\"(intercept)\"]",
            ),
            (
                "reg",
                "reg, weights: w_count, frequency: std.error of (Intercept)",
                "fr.std_errors()[\"(intercept)\"]",
            ),
            (
                "reg",
                "reg, weights: w_count, frequency: estimate of x",
                "fr.coef()[\"x\"]",
            ),
            (
                "reg",
                "reg, weights: w_count, frequency: std.error of x",
                "fr.std_errors()[\"x\"]",
            ),
            (
                "glm",
                "glm, weights: w_count, frequency: estimate of (Intercept)",
                "fl.coef()[\"(intercept)\"]",
            ),
            (
                "glm",
                "glm, weights: w_count, frequency: std.error of (Intercept)",
                "fl.std_errors()[\"(intercept)\"]",
            ),
            (
                "glm",
                "glm, weights: w_count, frequency: estimate of x",
                "fl.coef()[\"x\"]",
            ),
            (
                "glm",
                "glm, weights: w_count, frequency: std.error of x",
                "fl.std_errors()[\"x\"]",
            ),
            (
                "glm",
                "glm, weights: w_tiny: estimate of x",
                "e.glm(passed ~ x, family: binomial, weights: w_tiny).coef()[\"x\"]",
            ),
            (
                "glm",
                "glm, weights: w_huge: estimate of x",
                "e.glm(passed ~ x, family: binomial, weights: w_huge).coef()[\"x\"]",
            ),
        ],
    );
}

#[test]
fn the_numbers_on_empty_groups_are_rs() {
    let prelude = format!(
        "{GROUPS}let sites = g.aggregate(m = mean(y), s = sd(y), by: place)\nlet wards = g.aggregate(m = mean(y), by: ward)\nlet t = g.t_test(y, group: ward)\nlet pooled = g.anova(y, group: place, equal_var: true)\nlet welch = k.anova(y, group: place)\nlet kw = g.kruskal_test(y, group: place)\nlet lev = g.variance_test(y, group: place)\nlet full = g.reg(y ~ x + place)\nlet within = g.reg(y ~ x, fe: site)\nlet two = k.reg(y ~ x, cluster: site)\nlet lall = g.glm(passed ~ x + place, family: binomial)\nlet lkept = k.glm(passed ~ x + place, family: binomial)\n"
    );
    compared(
        "empty_groups.csv",
        "empty_groups",
        &prelude,
        &[
            (
                "aggregate",
                "mean, by: site: a",
                "sites.where(place == \"a\").sum(m)",
            ),
            (
                "aggregate",
                "mean, by: site: b",
                "sites.where(place == \"b\").sum(m)",
            ),
            (
                "aggregate",
                "mean, by: site: c",
                "sites.where(place == \"c\").sum(m)",
            ),
            (
                "aggregate",
                "sd, by: site: a",
                "sites.where(place == \"a\").sum(s)",
            ),
            (
                "aggregate",
                "sd, by: site: b",
                "sites.where(place == \"b\").sum(s)",
            ),
            (
                "aggregate",
                "mean, by: ward: no ward",
                "wards.where(is_missing(ward)).sum(m)",
            ),
            ("t_test", "t_test, group: ward: t", "t.statistic()"),
            ("t_test", "t_test, group: ward: df", "t.df()[1]"),
            ("t_test", "t_test, group: ward: p", "t.p_values()"),
            ("anova", "anova, equal_var: F", "pooled.statistic()"),
            ("anova", "anova, equal_var: p", "pooled.p_values()"),
            ("anova", "anova, Welch, a and b: F", "welch.statistic()"),
            ("anova", "anova, Welch, a and b: p", "welch.p_values()"),
            ("kruskal_test", "kruskal_test: H", "kw.statistic()"),
            ("kruskal_test", "kruskal_test: p", "kw.p_values()"),
            ("variance_test", "variance_test: F", "lev.statistic()"),
            ("variance_test", "variance_test: p", "lev.p_values()"),
            (
                "reg",
                "reg, y ~ x + site: estimate of x",
                "full.coef()[\"x\"]",
            ),
            (
                "reg",
                "reg, y ~ x + site: std.error of x",
                "full.std_errors()[\"x\"]",
            ),
            (
                "reg",
                "reg, y ~ x + site: estimate of siteb",
                "full.coef()[\"place=b\"]",
            ),
            (
                "reg",
                "reg, y ~ x + site: std.error of siteb",
                "full.std_errors()[\"place=b\"]",
            ),
            (
                "reg",
                "reg, y ~ x + site: estimate of sitec",
                "full.coef()[\"place=c\"]",
            ),
            (
                "reg",
                "reg, y ~ x + site: std.error of sitec",
                "full.std_errors()[\"place=c\"]",
            ),
            ("reg", "reg, fe: site: rows used", "within.n_obs()"),
            (
                "reg",
                "reg, fe: site: estimate of x",
                "within.coef()[\"x\"]",
            ),
            (
                "reg",
                "reg, fe: site: std.error of x",
                "within.std_errors()[\"x\"]",
            ),
            (
                "reg",
                "reg, cluster: site, a and b: estimate of (Intercept)",
                "two.coef()[\"(intercept)\"]",
            ),
            (
                "reg",
                "reg, cluster: site, a and b: std.error of (Intercept)",
                "two.std_errors()[\"(intercept)\"]",
            ),
            (
                "reg",
                "reg, cluster: site, a and b: estimate of x",
                "two.coef()[\"x\"]",
            ),
            (
                "reg",
                "reg, cluster: site, a and b: std.error of x",
                "two.std_errors()[\"x\"]",
            ),
            (
                "glm",
                "glm, passed ~ x + site: estimate of x",
                "lall.coef()[\"x\"]",
            ),
            (
                "glm",
                "glm, passed ~ x + site: std.error of x",
                "lall.std_errors()[\"x\"]",
            ),
            (
                "glm",
                "glm, passed ~ x + site: estimate of siteb",
                "lall.coef()[\"place=b\"]",
            ),
            (
                "glm",
                "glm, passed ~ x + site: std.error of siteb",
                "lall.std_errors()[\"place=b\"]",
            ),
            (
                "glm",
                "glm, passed ~ x + site: estimate of sitec",
                "lall.coef()[\"place=c\"]",
            ),
            (
                "glm",
                "glm, passed ~ x + site: std.error of sitec",
                "lall.std_errors()[\"place=c\"]",
            ),
            (
                "glm",
                "glm, passed ~ x + site: estimate of sited",
                "lall.coef()[\"place=d\"]",
            ),
            (
                "glm",
                "glm, passed ~ x + site: std.error of sited",
                "lall.std_errors()[\"place=d\"]",
            ),
            (
                "glm",
                "glm, sites a and b alone: estimate of x",
                "lkept.coef()[\"x\"]",
            ),
            (
                "glm",
                "glm, sites a and b alone: std.error of x",
                "lkept.std_errors()[\"x\"]",
            ),
            (
                "glm",
                "glm, sites a and b alone: estimate of siteb",
                "lkept.coef()[\"place=b\"]",
            ),
            (
                "glm",
                "glm, sites a and b alone: std.error of siteb",
                "lkept.std_errors()[\"place=b\"]",
            ),
        ],
    );
}
