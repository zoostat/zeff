//! `margins` after `reg` (catalogue row 260; open decisions #88 and #195; release 0.9.0, step
//! 11a): the average marginal effects against R on the cases of
//! `tests/reference/r/margins.json` (the formulas of `marginaleffects` written out in base R:
//! slopes through every term a variable enters, differences for a 0/1 variable and for the
//! levels of a category, delta-method standard errors under each kind of variance, weighted
//! averages under weights), the property that the effect in a model without transformed terms
//! is the coefficient, and the printed forms and every message through the engine.
//!
//! From release 0.10.0, step 46b2, the comparison is on two datasets: the shipped wages, and
//! under `other_data` in the same file `wages_large`, whose 0/1 variable is held as true and
//! false and whose category has levels that are not ASCII.

mod common;

use common::{Options, call, close, fit_with, held, json, number, table_of, text};
use proptest::prelude::*;
use serde_json::Value as Json;
use std::rc::Rc;
use zeff_columns::{Column, Table};
use zeff_core::value::{Fit, TestResult, Value};
use zeff_results::margins::margins;
use zeff_testkit::run;

/// The reference file the average effects are compared with.
const REFERENCE: &str = "r/margins.json";

/// Enters an edge case of `margins`, which the test has just asserted, in the validation
/// record: the case in a few words or the script itself, and what `margins` does with it.
fn edge(case: &str, outcome: &str) {
    zeff_validation::check("margins", REFERENCE, "edge cases").edge(case, outcome);
}

/// `fit.margins(vars)` through the function's body.
fn effects(fit: &Rc<Fit>, vars: &[&str]) -> Rc<TestResult> {
    effects_at(fit, vars, None, "ame")
}

/// `fit.margins(vars, at:, type:)` through the function's body; no variable asks for the
/// adjusted prediction.
fn effects_at(fit: &Rc<Fit>, vars: &[&str], at: Option<Value>, kind: &str) -> Rc<TestResult> {
    let vars =
        (!vars.is_empty()).then(|| Value::Vars(vars.iter().map(|v| (*v).to_string()).collect()));
    match call(
        margins,
        vec![
            Some(Value::Fit(Rc::clone(fit))),
            vars,
            at,
            Some(Value::Word(kind.to_string())),
        ],
        Vec::new(),
        Vec::new(),
    ) {
        Value::TestResult(result) => result,
        other => panic!("not a result: {other:?}"),
    }
}

#[test]
fn the_average_effects_agree_with_r() {
    let reference = json(REFERENCE);
    let wages = table_of("wages");
    let cases = reference["cases"].as_object().unwrap();
    assert_eq!(cases.len(), 20);
    // Every case of `cases` is on the shipped wages.
    compared("wages", &wages, cases);
    // A second dataset (release 0.10.0, step 46b2), read from the file R read: `wages_large`,
    // 1,200 rows of which 61 have no hours.
    let others = reference["other_data"].as_object().unwrap();
    let names: Vec<&str> = others.keys().map(String::as_str).collect();
    assert_eq!(names, ["wages_large"]);
    for (name, other) in others {
        let cases = other["cases"].as_object().unwrap();
        assert_eq!(cases.len(), 11, "{name}");
        compared(name, &table_of(name), cases);
    }
}

/// The cases of one dataset compared with R. The effects are entered in the validation record
/// under `margins` and the dataset's name; the observations and the degrees of freedom of the
/// fit under `reg`.
fn compared(dataset: &str, data: &Table, cases: &serde_json::Map<String, Json>) {
    let record = zeff_validation::check("margins", REFERENCE, dataset);
    let of_reg = zeff_validation::check("reg", REFERENCE, dataset);
    for (key, case) in cases {
        let cluster = text(&case["cluster"]);
        let weights = text(&case["weights"]);
        let options = Options {
            se: match text(&case["se"]) {
                "classical" => Some("classical"),
                "HC1" => Some("robust"),
                "HC3" => Some("hc3"),
                _ => None,
            },
            cluster: (!cluster.is_empty()).then_some(cluster),
            weights: (!weights.is_empty()).then_some(weights),
            weight_type: (!weights.is_empty()).then_some(text(&case["weight_type"])),
            level: Some(0.95),
        };
        let fit = fit_with(data, text(&case["formula"]), &options);
        of_reg.same(
            &format!("{key}: N"),
            &(fit.n as u64),
            &case["nobs"].as_u64().unwrap(),
        );
        of_reg.same(
            &format!("{key}: the degrees of freedom"),
            &(fit.df_residual as u64),
            &case["df"].as_u64().unwrap(),
        );
        let vars: Vec<&str> = case["vars"].as_array().unwrap().iter().map(text).collect();
        // The values of `at:`: a level as text, a number as R wrote it; first the variables
        // given several values, each as a list, then those held at one.
        let value_of = |written: &str| -> Value {
            match written.parse::<f64>() {
                Ok(x) if x == x.trunc() => Value::Int(x as i64),
                Ok(x) => Value::Float(x),
                Err(_) => Value::Str(written.to_string()),
            }
        };
        let mut at: Vec<(String, Value)> = Vec::new();
        if let Some(grid) = case.get("grid").and_then(Json::as_object) {
            for (name, values) in grid {
                let values = values.as_array().unwrap().iter().map(|v| value_of(text(v)));
                at.push((name.clone(), Value::List(values.collect())));
            }
        }
        if let Some(fields) = case["at"].as_object() {
            for (name, value) in fields {
                at.push((name.clone(), value_of(text(value))));
            }
        }
        let result = effects_at(
            &fit,
            &vars,
            (!at.is_empty()).then_some(Value::Record(at)),
            text(&case["type"]),
        );
        let rows = case["rows"].as_array().unwrap();
        record.same(
            &format!("{key}: the number of rows"),
            &result.terms.len(),
            &rows.len(),
        );
        let table = result.table.as_ref().expect("a table");
        for (i, (row, expected)) in result.terms.iter().zip(rows).enumerate() {
            let term = text(&expected["term"]);
            record.same(
                &format!("{key}: the name of row {i}"),
                &row.term.as_str(),
                &term,
            );
            // R's file writes the two values of a 0/1 variable as numbers; the shipped wages
            // carry value labels for them, and `wages_large` holds its own as true and false.
            // The contrast stands after the columns of the variables given several values.
            let leading = case
                .get("grid")
                .and_then(Json::as_object)
                .map_or(0, |g| g.len());
            let contrast = if vars.is_empty() {
                ""
            } else {
                &table.rows[i][leading + 1]
            };
            match text(&expected["contrast"]) {
                "1 \u{2212} 0" if dataset == "wages" => assert!(
                    contrast == "female \u{2212} male" || contrast == "yes \u{2212} no",
                    "{key}, {term}: {contrast}"
                ),
                "1 \u{2212} 0" => assert_eq!(contrast, "true \u{2212} false", "{key}, {term}"),
                other => record.same(&format!("{key}, {term}: the contrast"), &contrast, &other),
            }
            let estimate = row.estimate.as_ref().expect("an estimate");
            let (lower, upper) = estimate.ci.expect("an interval");
            let checks = [
                ("estimate", estimate.value, &expected["estimate"]),
                ("std_error", row.std_error.unwrap(), &expected["std_error"]),
                ("t_value", row.statistic.value, &expected["t_value"]),
                ("ci_lower", lower, &expected["ci_lower"]),
                ("ci_upper", upper, &expected["ci_upper"]),
            ];
            // Rows of one case may share a term (an effect at each of several values), so
            // a comparison is named by its row as well.
            let of_margins = std::slice::from_ref(&record);
            for (what, ours, theirs) in checks {
                held(
                    of_margins,
                    &format!("{key}, row {i}, {term}: {what}"),
                    ours,
                    number(theirs),
                    1e-8,
                    0.0,
                );
            }
            // A p-value far in the tail is compared on its own scale.
            let p = number(&expected["p_value"]);
            held(
                of_margins,
                &format!("{key}, row {i}, {term}: p_value"),
                row.p_value,
                p,
                1e-6,
                1e-300,
            );
            assert_eq!(row.statistic.df, vec![fit.df_residual as f64]);
        }
    }
}

// ----- the effect in a model without transformed terms is the coefficient -----

/// A frame of `n` rows: two numbers, a 0/1 variable, a category of three levels and an outcome.
fn generated(values: &[(f64, f64, bool, u8, f64)]) -> Table {
    let levels = ["a", "b", "c"];
    Table::new(vec![
        (
            "y".to_string(),
            Column::floats(values.iter().map(|v| Some(v.4))).0,
        ),
        (
            "x1".to_string(),
            Column::floats(values.iter().map(|v| Some(v.0))).0,
        ),
        (
            "x2".to_string(),
            Column::floats(values.iter().map(|v| Some(v.1))).0,
        ),
        (
            "d".to_string(),
            Column::ints(values.iter().map(|v| Some(i64::from(v.2)))),
        ),
        (
            "g".to_string(),
            Column::categories(
                levels.iter().map(|l| (*l).to_string()).collect(),
                values.iter().map(|v| Some(i32::from(v.3))),
            )
            .expect("codes within the levels"),
        ),
    ])
    .expect("columns of one length")
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// With every term a variable as it stands, the average effect of a number is its
    /// coefficient, that of a 0/1 variable its coefficient, and that of a level the level's
    /// coefficient, each with the coefficient's standard error.
    #[test]
    fn without_transformed_terms_the_effect_is_the_coefficient(
        rows in prop::collection::vec(
            (-5.0..5.0f64, 0.0..10.0f64, any::<bool>(), 0u8..3, -3.0..3.0f64),
            24..60,
        ),
        robust in any::<bool>(),
    ) {
        // Every level and both values of `d` must be there, or a term is omitted.
        prop_assume!((0..3).all(|l| rows.iter().filter(|r| r.3 == l).count() >= 3));
        prop_assume!(rows.iter().filter(|r| r.2).count() >= 3);
        prop_assume!(rows.iter().filter(|r| !r.2).count() >= 3);
        let table = generated(&rows);
        let options = Options {
            se: Some(if robust { "robust" } else { "classical" }),
            level: Some(0.95),
            ..Default::default()
        };
        let fit = fit_with(&table, "y ~ x1 + x2 + d + g", &options);
        prop_assume!(fit.omitted.is_empty());
        let result = effects(&fit, &["x1", "x2", "d", "g"]);
        prop_assert_eq!(result.terms.len(), 5);
        for row in &result.terms {
            let at = fit.terms.iter().position(|t| *t == row.term).expect("a term of the fit");
            let estimate = row.estimate.as_ref().unwrap().value;
            prop_assert!(
                close(estimate, fit.estimates[at], 1e-12, 1e-12),
                "{}: {estimate:e} against the coefficient {:e}", row.term, fit.estimates[at]
            );
            let std_error = row.std_error.unwrap();
            prop_assert!(
                close(std_error, fit.std_errors[at], 1e-12, 1e-12),
                "{}: {std_error:e} against the coefficient's {:e}", row.term, fit.std_errors[at]
            );
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// Where every effect is linear in each of the other variables (interactions of two
    /// variables, a square), the effect at the means is the average effect: the mean of a
    /// linear function is the function of the means, a category's share being the mean of its
    /// indicator. This holds the shares of `type: mem` without R.
    #[test]
    fn at_the_means_is_the_average_where_effects_are_linear(
        rows in prop::collection::vec(
            (-5.0..5.0f64, 0.0..10.0f64, any::<bool>(), 0u8..3, -3.0..3.0f64),
            40..70,
        ),
    ) {
        prop_assume!((0..3).all(|l| rows.iter().filter(|r| r.3 == l).count() >= 6));
        prop_assume!(rows.iter().filter(|r| r.2).count() >= 6);
        prop_assume!(rows.iter().filter(|r| !r.2).count() >= 6);
        let table = generated(&rows);
        let options = Options { se: Some("robust"), level: Some(0.95), ..Default::default() };
        let fit = fit_with(&table, "y ~ x1 * d + x2 + x2^2 + g + g:x1", &options);
        prop_assume!(fit.omitted.is_empty());
        let vars = ["x1", "x2", "d", "g"];
        let average = effects_at(&fit, &vars, None, "ame");
        let at_means = effects_at(&fit, &vars, None, "mem");
        prop_assert_eq!(average.terms.len(), at_means.terms.len());
        for (a, m) in average.terms.iter().zip(&at_means.terms) {
            prop_assert_eq!(&a.term, &m.term);
            let (ea, em) = (a.estimate.as_ref().unwrap().value, m.estimate.as_ref().unwrap().value);
            prop_assert!(close(ea, em, 1e-9, 1e-11), "{}: average {ea:e}, at the means {em:e}", a.term);
            let (sa, sm) = (a.std_error.unwrap(), m.std_error.unwrap());
            prop_assert!(close(sa, sm, 1e-9, 1e-11), "{}: std errors {sa:e} and {sm:e}", a.term);
        }
        // The average prediction is the mean of the fitted values.
        let prediction = effects_at(&fit, &[], None, "ame");
        let mean = fit.fitted.iter().sum::<f64>() / fit.fitted.len() as f64;
        let ours = prediction.terms[0].estimate.as_ref().unwrap().value;
        prop_assert!(close(ours, mean, 1e-10, 1e-11), "prediction {ours:e}, mean fitted {mean:e}");
    }
}

// ----- the printed forms and every message, through the engine -----

fn printed(script: &str) -> String {
    let outcome = run(script);
    format!(
        "{}--- messages ---\n{}[exit {}]\n",
        outcome.output.stdout, outcome.output.stderr, outcome.exit_code
    )
}

const W: &str = "let wages = dataset(wages)\n";

#[test]
fn the_printed_forms_and_every_message() {
    let scripts = [
        // The forms: a quadratic, a 0/1 variable with value labels and a category, under each
        // kind of standard error; one variable; the result read as any result is.
        format!(
            "{W}let m = wages.reg(log(wage) ~ educ + exper + exper^2 + female + industry, se: robust)\nm.margins([educ, exper, female, industry])\nm.margins(exper)\nlet e = m.margins([exper, industry])\ne.estimates()\ne.ci()\ne.p_values(\"industry=Mining\")\ne.p_values(exper)\ne.n_obs()\ntype_of(e)\n"
        ),
        format!(
            "{W}let c = wages.reg(log(wage) ~ educ * female + exper, cluster: worker, level: 0.9)\nc.margins([educ, female])\nwages.reg(log(wage) ~ educ * female + exper).margins([female, educ, female])\n"
        ),
        // Weights, and fixed effects: the effects do not need the levels of the effects.
        format!(
            "{W}wages.reg(log(wage) ~ educ * female + exper, weights: hours).margins([educ, female])\nwages.reg(log(wage) ~ exper + exper^2 + female, weights: educ, weight_type: frequency).margins(exper)\nwages.reg(log(wage) ~ educ + exper + exper^2 + female, fe: firm).margins([exper, female])\nwages.reg(log(wage) ~ educ + exper + exper^2 + female + category(firm)).margins([exper, female])\n"
        ),
        // A Bool, a 0/1 variable without labels, a power computed beforehand, which stays a
        // regressor of its own, and a hinge, whose slope is a central difference.
        format!(
            "{W}let w = wages.add(long = hours > 40, f = to(female, Int) * 1, exper2 = exper^2)\nw.reg(log(wage) ~ educ + long + f).margins([long, f])\nw.reg(log(wage) ~ educ + exper + exper2).margins(exper)\nw.reg(log(wage) ~ educ + hours + max(hours - 40, 0)).margins(hours)\n"
        ),
        // A term omitted as collinear: the effect that rests on it is not estimable.
        format!(
            "{W}let w = wages.add(twice = educ * 2)\nlet m = w.reg(log(wage) ~ educ + twice + female)\nm.margins([educ, twice, female])\n"
        ),
        // The refusals.
        format!("{W}let m = wages.reg(log(wage) ~ educ + exper + female)\nm.margins(hours)\n"),
        format!("{W}let m = wages.reg(log(wage) ~ educ + exper + female)\nm.margins(expr)\n"),
        format!("{W}let m = wages.reg(log(wage) ~ educ + exper + female)\nm.margins(\"educ\")\n"),
        format!("{W}let m = wages.reg(log(wage) ~ educ + exper + female)\nm.margins([])\n"),
        format!(
            "{W}let m = wages.reg(log(wage) ~ educ + category(educ) + female)\nm.margins(educ)\n"
        ),
        format!(
            "{W}let m = wages.reg(log(wage) ~ educ + sqrt(exper) + female)\nm.margins(exper)\n"
        ),
        format!(
            "{W}let m = wages.reg(log(wage) ~ educ + exper + female)\nm.test(educ == 0).margins(educ)\n"
        ),
        format!(
            "{W}let v = wages.ivreg(log(wage) ~ educ + exper, instruments: educ ~ age)\nv.margins(exper)\n"
        ),
        format!(
            "{W}let m = wages.reg(log(wage) ~ educ + exper + female)\nm.margins(educ).p_values(exper)\n"
        ),
    ];
    let mut out = String::new();
    for script in &scripts {
        out.push_str(&format!(
            "=== {} ===\n{}\n",
            script.trim_end(),
            printed(script)
        ));
    }
    insta::assert_snapshot!(out);
}

/// `at:`, `type: mem` and the adjusted prediction (step 11b).
#[test]
fn held_values_the_means_and_predictions() {
    const M: &str = "let wages = dataset(wages)\nlet m = wages.reg(log(wage) ~ educ * female + exper + exper^2 + industry + industry:exper, se: robust)\n";
    let scripts = [
        // The forms: variables held, the others as observed; at the means; both.
        format!(
            "{M}m.margins([exper, female, educ], at: {{exper: 10, educ: 12}})\nm.margins([educ, female], at: {{industry: \"Mining\"}})\nm.margins([educ, exper, female, industry], type: mem)\nm.margins([exper, female], type: mem, at: {{exper: 10.5, industry: \"Finance\"}})\n"
        ),
        // The adjusted prediction: the average, at values, at the means; read as a result.
        format!(
            "{M}m.margins()\nm.margins(at: {{exper: 10, industry: \"Mining\", female: 1}})\nm.margins(type: mem)\nm.margins(type: mem, at: {{educ: 16}})\nlet p = m.margins(at: {{educ: 16}})\np.estimates()\np.ci()\np.p_values(prediction)\n"
        ),
        // Where the effect at the means is not the average: a logarithm; a hinge at the means;
        // weights, which weight the means; a Bool held; a category made in the formula held.
        format!(
            "{W}let h = wages.reg(log(wage) ~ log(hours) + educ)\nh.margins(hours)\nh.margins(hours, type: mem)\nh.margins(hours, at: {{hours: 40}})\nwages.reg(log(wage) ~ educ + hours + max(hours - 40, 0)).margins(hours, type: mem)\nwages.reg(log(wage) ~ educ * female + exper + exper^2, weights: hours).margins([educ, exper], type: mem)\nwages.reg(log(wage) ~ exper + exper^2 + female + female:exper, weights: educ, weight_type: frequency).margins(at: {{female: 0}})\nlet w = wages.add(long = hours > 40)\nw.reg(log(wage) ~ educ * long).margins(educ, at: {{long: true}})\nw.reg(log(wage) ~ educ * long).margins(educ, type: mem)\nwages.reg(log(wage) ~ category(educ) * female).margins(female, at: {{educ: 12}})\n"
        ),
        // After fixed effects: effects as before, held and at the means; a term omitted as
        // collinear counts as nought in a prediction.
        format!(
            "{W}let f = wages.reg(log(wage) ~ educ * female + exper + exper^2, fe: firm)\nf.margins([exper, female], at: {{educ: 12}})\nf.margins([exper, female], type: mem)\nlet c = wages.add(twice = educ * 2).reg(log(wage) ~ educ + twice + female)\nc.margins()\n"
        ),
        // The refusals.
        format!("{M}m.margins(exper, at: {{hours: 40}})\n"),
        format!("{M}m.margins(exper, at: {{expr: 10}})\n"),
        format!("{M}m.margins(exper, at: {{exper: \"ten\"}})\n"),
        format!("{M}m.margins(exper, at: {{industry: \"Minin\"}})\n"),
        format!("{M}m.margins(exper, at: {{industry: 3}})\n"),
        // Several values: the effects at each, and at each combination; a prediction at each.
        format!(
            "{M}m.margins(female, at: {{exper: [5, 10]}})\nm.margins([exper, female], at: {{exper: [5, 20], industry: [\"Mining\", \"Finance\"], educ: 12}})\nm.margins(at: {{exper: [5, 10.5, 20]}})\nm.margins(educ, type: mem, at: {{female: [0, 1]}})\nlet e = m.margins(at: {{exper: [5, 20]}})\ne.estimates()\ne.p_values(\"prediction @ exper=20\")\ne.ci()\n"
        ),
        format!("{M}m.margins(female, at: {{exper: [5, 5]}})\n"),
        format!("{M}m.margins(female, at: {{exper: []}})\n"),
        format!("{M}m.margins(female, at: {{exper: [[5, 10], [20]]}})\n"),
        format!("{M}m.margins(female, at: {{industry: [\"Mining\", \"Minin\"]}})\n"),
        format!("{M}m.margins(exper, at: 10)\n"),
        format!("{M}m.margins(female, at: {{female: 1}})\n"),
        format!("{M}m.margins(industry, at: {{industry: \"Mining\"}})\n"),
        format!("{M}m.margins(exper, type: median)\n"),
        format!("{W}wages.reg(log(wage) ~ educ + exper, fe: firm).margins()\n"),
        format!("{W}wages.reg(log(wage) ~ educ + exper, fe: firm).margins(at: {{educ: 12}})\n"),
        format!("{W}wages.reg(log(wage) ~ log(hours) + educ).margins(educ, at: {{hours: 0}})\n"),
        format!(
            "{W}wages.reg(log(wage) ~ educ + category(educ) + female).margins(female, type: mem)\n"
        ),
        format!(
            "{W}wages.reg(log(wage) ~ educ + category(educ) + female).margins(female, at: {{educ: 12}})\n"
        ),
    ];
    let mut out = String::new();
    for script in &scripts {
        out.push_str(&format!(
            "=== {} ===\n{}\n",
            script.trim_end(),
            printed(script)
        ));
    }
    insta::assert_snapshot!(out);
}

/// The result of `margins` read by row, set beside fits by `report`, and exported (step 13).
#[test]
fn the_result_read_by_row_reported_and_exported() {
    const M: &str = "let wages = dataset(wages)\nlet m = wages.reg(log(wage) ~ educ + exper + exper^2 + female + industry, se: robust)\nlet a = m.margins([educ, exper, female])\n";
    let scripts = [
        // A row's standard error and interval by its name; without a name, nothing of the
        // whole result.
        format!(
            "{M}a.std_errors(exper)\na.ci(exper)\na.std_errors()\na.p_values()\nlet i = m.margins(industry)\ni.std_errors(\"industry=Mining\")\ni.ci(\"industry=Mining\")\nlet p = m.margins(at: {{exper: [5, 20]}})\np.std_errors(\"prediction @ exper=20\")\n"
        ),
        // In `report`: the effects beside their fit; two results side by side with a title,
        // labels and digits; effects alone, held values in the footer; a row not estimable.
        format!(
            "{M}report([m, a])\nlet c = wages.reg(log(wage) ~ educ * female + exper, cluster: worker)\nreport([a, c.margins([educ, female, exper])], title: \"Average effects on log wages\", digits: 4, labels: {{exper: \"Experience\", female: \"Female\"}})\nreport([m.margins([exper, female], at: {{industry: \"Mining\", exper: [5, 20]}})], stars: false)\nreport([m.margins()], stats: [n_obs, r_squared, aic])\nlet t = wages.add(twice = educ * 2).reg(log(wage) ~ educ + twice + female)\nreport([t, t.margins([educ, twice, female])])\n"
        ),
        // Exported as any result is.
        format!(
            "{M}a.export(\"output/margins.tex\")\na.export(\"output/margins.docx\")\na.export(\"output/margins.typ\")\nreport([m, a]).export(\"output/both.tex\")\n"
        ),
        // The refusals: a row the result does not have; an interval at another level; a test
        // among effects.
        format!("{M}a.std_errors(hours)\n"),
        format!("{M}a.ci(exper, level: 0.9)\n"),
        format!("{M}report([a, m.test(educ == 0)])\n"),
        format!("{M}a.coef(exper)\n"),
    ];
    let mut out = String::new();
    for script in &scripts {
        out.push_str(&format!(
            "=== {} ===\n{}\n",
            script.trim_end(),
            printed(script)
        ));
    }
    insta::assert_snapshot!(out);
}

// ----- places no test reached (release 0.9.0, step 42c2) -----

/// Slopes through terms the differentiator had not been sent through by any test: a minus
/// sign before the variable, inside a function and under a power, which are differentiated
/// term by term, and `min` and a logarithm to a base, which are differenced. Against R 4.6.0
/// on the shipped wages, the effect written out from each term's derivative on an `lm` fit
/// (`mean(d) * b` with the delta-method standard error): −exp(−x/10)/10; 2x; one below 20,
/// a half at 20 and nought above, which is what a central difference gives at the corner;
/// 1/((x + 1) log 10); and, for the variable taken away from a number, −1/(60 − x).
///
/// These comparisons are left out of the validation record: R's figures are written in the
/// test itself and stand in no reference file, so the record would have no file to name for
/// them, and two of them are held only to a central difference (1e-7).
#[test]
fn slopes_through_a_minus_sign_a_corner_and_a_logarithm_to_a_base_agree_with_r() {
    let wages = table_of("wages");
    let cases = [
        (
            "log(wage) ~ educ + exp(-exper / 10)",
            0.022716660679,
            0.000453640706,
            1e-9,
        ),
        (
            "log(wage) ~ educ + (-exper)^2",
            0.0187508727231,
            0.0004411905913,
            1e-9,
        ),
        (
            "log(wage) ~ educ + min(exper, 20)",
            0.0203061840118,
            0.0004062558075,
            1e-7,
        ),
        (
            "log(wage) ~ educ + log(exper + 1, 10)",
            0.025726274184,
            0.000525196698,
            1e-7,
        ),
        // The variable taken away from a number (step 42c4): the slope is −1/(60 − x).
        (
            "log(wage) ~ educ + log(60 - exper)",
            0.0215339946453752,
            0.0004585042030439,
            1e-9,
        ),
        // A power that is another variable: b x^(b − 1), with b one or two, and with b
        // between 1.4 and 2.
        (
            "log(wage) ~ educ + exper^(female + 1)",
            0.0025949380439674,
            0.0002474462701955,
            1e-9,
        ),
        (
            "log(wage) ~ educ + exper^(1 + educ / 20)",
            0.019503388208185,
            0.0004253456216208,
            1e-9,
        ),
        // The variable in the base and in the power, a^b with both moving: b a^(b − 1) a′ +
        // a^b log(a) b′, here (1 + x/40)(x + 1)^(x/40) + (x + 1)^(1 + x/40) log(x + 1)/40.
        (
            "log(wage) ~ educ + abs(exper + 1)^(1 + exper / 40)",
            0.014355500084632,
            0.0004366858794755,
            1e-9,
        ),
    ];
    for (formula, estimate, std_error, tolerance) in cases {
        let fit = fit_with(
            &wages,
            formula,
            &Options {
                level: Some(0.95),
                ..Options::default()
            },
        );
        assert_eq!(fit.n, 18_179, "{formula}");
        let result = effects(&fit, &["exper"]);
        let row = &result.terms[0];
        let ours = row.estimate.as_ref().expect("an estimate").value;
        assert!(
            close(ours, estimate, tolerance, 0.0),
            "{formula}: {ours:e} against R's {estimate:e}"
        );
        let ours = row.std_error.expect("a standard error");
        assert!(
            close(ours, std_error, tolerance, 0.0),
            "{formula}: standard error {ours:e} against R's {std_error:e}"
        );
    }
}

/// What the coverage report of the release's code showed that no test printed: `at:` with a
/// number that is not finite; a category held at a number, at a Bool and at a record; two
/// effects that rest on omitted terms, said in the plural; the interval of an effect that is
/// not estimable, which is `NA`; the slope through a term dropped as nought; a category made
/// of two variables, through which neither has an effect of its own (step 42c4); and the
/// slopes of the test above with the lines that say how each was taken.
#[test]
fn the_forms_the_coverage_report_showed_unprinted() {
    const M: &str =
        "let wages = dataset(wages)\nlet m = wages.reg(log(wage) ~ educ + exper + industry)\n";
    let scripts = [
        format!("{M}m.margins(educ, at: {{exper: exp(1000)}})\n"),
        format!("{M}m.margins(educ, at: {{industry: 2.5}})\n"),
        format!("{M}m.margins(educ, at: {{industry: true}})\n"),
        format!("{M}m.margins(educ, at: {{industry: {{a: 1}}}})\n"),
        format!(
            "{W}let w = wages.add(twice = educ * 2, thrice = exper * 3)\nw.reg(log(wage) ~ educ + exper + twice + thrice).margins([twice, thrice])\n"
        ),
        // An effect that is not estimable has no interval, and a term that is nought in
        // every row is dropped: the slope through it is nought, with nothing to test.
        format!(
            "{W}let w = wages.add(twice = educ * 2)\nlet e = w.reg(log(wage) ~ educ + twice).margins([educ, twice])\nprint(e.ci(twice))\nprint(e.std_errors(twice))\nwages.reg(log(wage) ~ educ + abs(exper - exper)).margins(exper)\n"
        ),
        // A category made of two variables: neither has an effect through it alone.
        format!(
            "{W}wages.head(2000).reg(log(wage) ~ educ + category(exper + age)).margins(exper)\n"
        ),
        // A slope through two terms of which the fit omitted one: not estimable, though the
        // other term has its coefficient (step 42c4).
        format!("{W}wages.reg(log(wage) ~ educ + exper + abs(exper)).margins(exper)\n"),
        // A Bool held at a share: the prediction is half-way between those at its two values.
        format!(
            "{W}let m = wages.add(long = hours > 40).reg(log(wage) ~ educ + long)\nm.margins(at: {{long: 0.5}})\nm.margins(at: {{long: true}})\nm.margins(at: {{long: false}})\n"
        ),
        // A 0/1 variable of which one value alone is labelled: the contrast is `1 − 0`.
        format!(
            "{W}let w = wages.add(one = to(union, Int) + 0).label(one, [1 => \"member\"])\nw.reg(log(wage) ~ educ + one).margins(one)\n"
        ),
        format!(
            "{W}wages.reg(log(wage) ~ educ + exp(-exper / 10)).margins(exper)\nwages.reg(log(wage) ~ educ + (-exper)^2).margins(exper)\nwages.reg(log(wage) ~ educ + min(exper, 20)).margins(exper)\nwages.reg(log(wage) ~ educ + log(exper + 1, 10)).margins(exper)\n"
        ),
    ];
    let mut out = String::new();
    for script in &scripts {
        out.push_str(&format!(
            "=== {} ===\n{}\n",
            script.trim_end(),
            printed(script)
        ));
    }
    insta::assert_snapshot!(out);
}

// ----- what the mutation run on the release's code left (release 0.9.0, step 42c4) -----

/// The estimate of the term `name` of a fit.
fn coefficient(fit: &Fit, name: &str) -> f64 {
    let at = fit
        .terms
        .iter()
        .position(|term| term == name)
        .unwrap_or_else(|| panic!("no term `{name}` among {:?}", fit.terms));
    fit.estimates[at]
}

/// The difference between the two values of a 0/1 variable is the term at one less the term at
/// nought, which a term that is nought at nought cannot tell from their sum: through
/// `abs(female - 1)`, which is one at nought and nought at one, the difference is minus the coefficient, and through `exp(female)` it is the
/// coefficient times e − 1.
/// (Left out of the validation record, as the next test is: the effect is held to the fit's
/// own coefficients, the engine to itself.)
#[test]
fn the_difference_of_a_0_1_variable_through_a_term_that_is_not_nought_at_nought() {
    let wages = table_of("wages");
    let options = Options {
        level: Some(0.95),
        ..Options::default()
    };
    let fit = fit_with(&wages, "log(wage) ~ educ + abs(female - 1)", &options);
    let effect = effects(&fit, &["female"]).terms[0]
        .estimate
        .as_ref()
        .unwrap()
        .value;
    let b = coefficient(&fit, "abs(female - 1)");
    assert!(b > 0.1, "{b}");
    assert!(close(effect, -b, 1e-12, 0.0), "{effect} and {b}");
    let fit = fit_with(&wages, "log(wage) ~ educ + exp(female)", &options);
    let effect = effects(&fit, &["female"]).terms[0]
        .estimate
        .as_ref()
        .unwrap()
        .value;
    let b = coefficient(&fit, "exp(female)");
    assert!(
        close(effect, b * (std::f64::consts::E - 1.0), 1e-12, 0.0),
        "{effect} and {b}"
    );
}

/// The levels of one category compared while another is held at a level: with `industry *
/// category(year)` and the year held at 2019, the difference between a level of `industry`
/// and the first is that level's coefficient and its interaction with 2019, read from the fit.
#[test]
fn the_levels_of_a_category_while_another_is_held() {
    let wages = table_of("wages");
    let fit = fit_with(
        &wages,
        "log(wage) ~ educ + industry * category(year)",
        &Options {
            level: Some(0.95),
            ..Options::default()
        },
    );
    let held = Value::Record(vec![("year".to_string(), Value::Int(2019))]);
    let result = effects_at(&fit, &["industry"], Some(held), "ame");
    assert_eq!(result.terms.len(), 11);
    let table = result.table.as_ref().expect("a table");
    let mut compared = 0;
    for (row, cells) in result.terms.iter().zip(&table.rows) {
        // The contrast names the level: `Mining − Agriculture`.
        let level = cells[1].split(" \u{2212} ").next().unwrap();
        let main = coefficient(&fit, &format!("industry={level}"));
        let with_year = coefficient(&fit, &format!("industry={level}:year=2019"));
        let ours = row.estimate.as_ref().unwrap().value;
        assert!(
            close(ours, main + with_year, 1e-10, 1e-12),
            "{level}: {ours} against {main} + {with_year}"
        );
        // The interaction is not nothing: the effect at 2019 is not the main effect.
        if (with_year / main).abs() > 0.05 {
            compared += 1;
        }
    }
    assert!(compared >= 5, "{compared}");
}

// ----- a slope through a term that jumps (open decision #227; W1009) -----

/// Two terms that jump, each at rows of its own: the lines speak of the terms in the plural
/// and of "a term" at a row, and count the rows of both. On the wages of 2019,
/// `floor(exper / 10)` jumps at the 144 rows with 10, 20 or 30 years and `floor(exper / 7)`
/// at the 214 with 7, 14, 21, 28 or 35, counted in R, and the estimate is the one R's own
/// central difference gives with the same step, 1016.2102 (found in the coverage report of
/// 10 December 2026, release 0.10.0, step 49a3; until then the warning said "the term" of
/// two).
#[test]
fn two_terms_that_jump_are_spoken_of_as_two() {
    let out = printed(
        "let w = dataset(wages).where(year == 2019)\nw.reg(wage ~ educ + floor(exper / 10) + floor(exper / 7)).margins(exper)\n",
    );
    assert!(out.contains("1016.2102"), "{out}");
    assert!(
        out.contains("the slope of `exper` through `floor(exper / 10)` and `floor(exper / 7)` is a central difference with a step of 0.00021, right where the terms are smooth. At 358 rows a term jumps and has no slope"),
        "{out}"
    );
    assert!(
        out.contains("warning[W1009]: the slope of `exper` through `floor(exper / 10)` and `floor(exper / 7)` has no meaning at 358 of the 1,490 rows: a term jumps there"),
        "{out}"
    );
}

#[test]
fn a_slope_through_a_jump_is_warned_of_and_a_corner_is_not() {
    const W: &str = "let w = dataset(wages).where(year == 2019)\n";
    // The entry's example: experience is in whole years, `floor(exper / 10)` jumps at 10, 20
    // and 30, and the 144 rows that sit there (46, 67 and 31 of them, counted in R) each
    // give the coefficient over twice the step. The estimate is the one R's own central
    // difference gives, 908.6702, and it is still printed; the warning says what it is.
    let jump = printed(&format!(
        "{W}w.reg(wage ~ educ + floor(exper / 10)).margins(exper)\n"
    ));
    assert!(jump.contains("908.6702"), "{jump}");
    assert!(
        jump.contains("warning[W1009]: the slope of `exper` through `floor(exper / 10)` has no meaning at 144 of the 1,490 rows: the term jumps there"),
        "{jump}"
    );
    assert!(
        jump.contains("At 144 rows the term jumps and has no slope"),
        "{jump}"
    );
    edge(
        "dataset(wages).where(year == 2019).reg(wage ~ educ + floor(exper / 10)).margins(exper): a slope through a term that jumps where rows sit",
        "the estimate of the central difference, 908.6702, with W1009: the slope has no meaning at 144 of the 1,490 rows",
    );
    // A corner is no jump: `min(exper, 20)` bends at 20, where 67 rows sit, the central
    // difference gives the mean of the two slopes, R gives 0.3972637148, and nothing is said.
    let corner = printed(&format!(
        "{W}w.reg(wage ~ educ + min(exper, 20)).margins(exper)\n"
    ));
    assert!(corner.contains("0.3973"), "{corner}");
    assert!(
        !corner.contains("W1009") && !corner.contains("jumps"),
        "{corner}"
    );
    edge(
        "dataset(wages).where(year == 2019).reg(wage ~ educ + min(exper, 20)).margins(exper): a slope through a corner where rows sit",
        "0.3973, the mean of the two slopes at the corner, and no warning",
    );
    // A term that jumps where no row is: `round(exper / 7, 1)` jumps between whole years.
    let between = printed(&format!(
        "{W}w.reg(wage ~ educ + round(exper / 7, 1)).margins(exper)\n"
    ));
    assert!(!between.contains("W1009"), "{between}");
    edge(
        "dataset(wages).where(year == 2019).reg(wage ~ educ + round(exper / 7, 1)).margins(exper): a term that jumps where no row is",
        "no warning",
    );
    // A term that is a straight line between its jumps and one with a kink and a jump; a
    // jump through a `glm`; one row on a jump is said in the singular.
    let more = [
        format!("{W}w.reg(wage ~ educ + exper + floor(exper / 20)).margins(exper)\n"),
        format!("{W}w.reg(wage ~ educ + max(floor(exper / 10), 1)).margins(exper)\n"),
        format!("{W}w.glm(union ~ educ + floor(exper / 10), family: binomial).margins(exper)\n"),
        "let d = frame(y = [1.0, 2.1, 2.9, 4.2, 5.1, 5.8, 7.2], x = [0.5, 1.5, 2.0, 2.5, 3.5, 4.5, 5.5])\nd.reg(y ~ floor(x)).margins(x)\n".to_string(),
    ];
    let mut all = format!("> the entry's example\n{jump}\n> a corner\n{corner}\n");
    for script in more {
        all.push_str(&format!("> {script}{}\n", printed(&script)));
    }
    insta::assert_snapshot!("margins_through_a_jump", all);
}

/// A jump is told by what the term does at the row and by nothing else (release 0.10.0,
/// step 49a2: the weekly mutation run showed that every jump in these tests was a jump of
/// one in a term of about one, with a row standing on it). The unit of the term does not
/// matter: `floor(exper / 10)` in hundred-thousandths jumps at the same 144 rows and gives
/// the same slope, 908.6702, and a corner of a term in millions is still a corner, with the
/// slope of `min(exper, 20)`, 0.3973. A term that only bends beside one that jumps is not
/// said to jump. And a row within a step of a jump is at it: the difference taken there
/// straddles the jump as it does for a row that stands on it.
#[test]
fn a_jump_is_told_at_the_row_whatever_the_unit_and_the_terms_beside_it() {
    const W: &str = "let w = dataset(wages).where(year == 2019)\n";
    let small = printed(&format!(
        "{W}w.reg(wage ~ educ + floor(exper / 10) / 100000).margins(exper)\n"
    ));
    assert!(small.contains("908.6702"), "{small}");
    assert!(
        small.contains("warning[W1009]: the slope of `exper` through `floor(exper / 10) / 100000` has no meaning at 144 of the 1,490 rows: the term jumps there"),
        "{small}"
    );
    let large = printed(&format!(
        "{W}w.reg(wage ~ educ + min(1000000 * exper, 20000000)).margins(exper)\n"
    ));
    assert!(large.contains("0.3973"), "{large}");
    assert!(
        !large.contains("W1009") && !large.contains("jumps"),
        "{large}"
    );
    // One term jumps and the other bends: the warning names the one, in the singular.
    let beside = printed(&format!(
        "{W}w.reg(wage ~ educ + floor(exper / 10) + min(exper, 20)).margins(exper)\n"
    ));
    assert!(
        beside.contains("the slope of `exper` through `floor(exper / 10)` and `min(exper, 20)` is a central difference with a step of 0.00021, right where the terms are smooth. At 144 rows the term jumps and has no slope"),
        "{beside}"
    );
    assert!(
        beside.contains("warning[W1009]: the slope of `exper` through `floor(exper / 10)` has no meaning at 144 of the 1,490 rows: the term jumps there"),
        "{beside}"
    );
    // The step is 0.000033 here. A row 0.00001 below the jump at 2, and one as far above
    // it, are each at the jump; a row 0.0001 below it is not, and `floor(x)` is flat there.
    let frame = |x: &str| {
        format!(
            "frame(y = [1.0, 2.1, 2.9, 4.2, 5.1, 5.8, 7.2], x = [0.5, 1.5, {x}, 2.5, 3.5, 4.5, 5.5]).reg(y ~ floor(x)).margins(x)\n"
        )
    };
    for near in ["1.99999", "2.00001"] {
        let out = printed(&frame(near));
        assert!(
            out.contains("is a central difference with a step of 0.000033, right where the term is smooth. At 1 row the term jumps and has no slope"),
            "{near}: {out}"
        );
        assert!(
            out.contains("warning[W1009]: the slope of `x` through `floor(x)` has no meaning at 1 of the 7 rows: the term jumps there"),
            "{near}: {out}"
        );
    }
    let away = printed(&frame("1.9999"));
    assert!(!away.contains("W1009") && !away.contains("jumps"), "{away}");
    assert!(away.contains("dy/dx        0.0000"), "{away}");
}

// ----- the boundaries of `margins` (release 0.10.0, the validation record) -----

/// The plain boundaries of `margins`, which the snapshots above hold among everything else
/// they print: a variable that is not in the model, a level the category does not have, a
/// variable held at a value whose effect is asked for, an adjusted prediction after absorbed
/// effects, and an effect that rests on a term omitted as collinear. Each is asserted here by
/// its code and its phrase and entered in the validation record as an edge case.
#[test]
fn the_plain_boundaries_of_margins() {
    const M: &str = "let wages = dataset(wages)\nlet m = wages.reg(log(wage) ~ educ + exper + female + industry)\n";
    let refused = [
        (
            "m.margins(hours)",
            "Z0414",
            "`hours` is not a variable of this model",
        ),
        (
            "m.margins(exper, at: {industry: \"Minin\"})",
            "Z0401",
            "`Minin` is not a level of `industry` in this model",
        ),
        (
            "m.margins(female, at: {female: 1})",
            "Z0401",
            "`female` is set to a value by `at:`, and its effect is the difference between its values",
        ),
        (
            "wages.reg(log(wage) ~ educ + exper, fe: firm).margins()",
            "Z0401",
            "`margins` gives no adjusted prediction after `fe:`",
        ),
    ];
    for (last, code, said) in refused {
        let outcome = run(&format!("{M}{last}\n"));
        assert_ne!(outcome.exit_code, 0, "{last}");
        let err = &outcome.output.stderr;
        assert!(
            err.contains(&format!("error[{code}]: {said}")),
            "{last}: {err}"
        );
        edge(
            &format!(
                "{last}, where m is a fit of log(wage) ~ educ + exper + female + industry on wages"
            ),
            &format!("refused, {code}: {said}"),
        );
    }
    // An effect through a term the fit omitted as collinear is not estimable: NA, and said.
    let script = "let m = dataset(wages).add(twice = educ * 2).reg(log(wage) ~ educ + twice + female)\nm.margins([educ, twice, female])\n";
    let outcome = run(script);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let table = &outcome.output.stdout;
    assert!(
        table.contains("twice      dy/dx                 NA          NA        NA        NA   NA"),
        "{table}"
    );
    assert!(
        table.contains(
            "`twice` rests on a term the fit omitted as collinear, so it is not estimable"
        ),
        "{table}"
    );
    edge(
        "the effect of a variable whose term the fit omitted as collinear",
        "NA in every column of its row, and the line that it is not estimable; the other effects as they are",
    );
}

/// A category made from a number names each level by the text `to(x, Str)` gives, with every
/// digit of the number, and `at:` takes the level as that number (release 0.11.0, step 55a2).
/// Until then the number was matched as it prints, to seven digits, so that a level of more
/// digits could be given as text alone.
#[test]
fn a_level_made_from_a_number_is_given_as_that_number() {
    const D: &str = "let d = frame(\n    y = [1.0, 2.5, 2.0, 4.5, 3.0, 6.5, 4.0, 8.0, 5.5, 9.0, 6.0, 11.5],\n    x = [1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0, 4.5, 5.0, 5.5, 6.0, 6.5],\n    dose = [0.1234567891, 2.5, 0.1234567891, 2.5, 0.1234567891, 2.5, 0.1234567891, 2.5, 0.1234567891, 2.5, 0.1234567891, 2.5]\n).add(g = category(dose))\nlet m = d.reg(y ~ x + g)\n";
    for (as_number, as_text) in [("0.1234567891", "\"0.1234567891\""), ("2.5", "\"2.5\"")] {
        let by_number = run(&format!("{D}m.margins(at: {{g: {as_number}}})\n"));
        let by_text = run(&format!("{D}m.margins(at: {{g: {as_text}}})\n"));
        assert_eq!(by_number.exit_code, 0, "{}", by_number.output.stderr);
        assert_eq!(by_text.exit_code, 0, "{}", by_text.output.stderr);
        assert_eq!(by_number.output.stdout, by_text.output.stdout);
        assert!(
            by_number
                .output
                .stdout
                .contains(&format!("at: g = {as_number}\n")),
            "{}",
            by_number.output.stdout
        );
    }
    // The number the level prints as, to seven digits, is another number and no level.
    let near = run(&format!("{D}m.margins(at: {{g: 0.1234568}})\n"));
    assert_ne!(near.exit_code, 0);
    assert!(
        near.output
            .stderr
            .contains("error[Z0401]: `0.1234568` is not a level of `g` in this model"),
        "{}",
        near.output.stderr
    );
    assert!(
        near.output
            .stderr
            .contains("did you mean `0.1234567891`? its levels are `0.1234567891`, `2.5`"),
        "{}",
        near.output.stderr
    );
    edge(
        "m.margins(at: {g: 0.1234567891}), where g is category(dose) and dose holds 0.1234567891 and 2.5",
        "the adjusted prediction at that level, the same as with the level given as text",
    );
    edge(
        "m.margins(at: {g: 0.1234568}), the number that level prints as",
        "refused, Z0401: `0.1234568` is not a level of `g` in this model",
    );
}
