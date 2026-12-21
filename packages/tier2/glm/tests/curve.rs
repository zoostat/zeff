//! `curve` (catalogue row 515; open decision #112; release 0.9.0, step 14): the ROC curve of a
//! binary fit against R on the cases of `tests/reference/r/curve.json` (the points at every
//! distinct fitted probability and the area by the trapezoid rule, in base R, checked there
//! against the Mann–Whitney form), the properties of the area, and the printed forms, the plot
//! and every refusal through the engine.
//!
//! From release 0.10.0, step 46b2, the comparison is on three datasets: the shipped wages, and
//! under `other_data` in the same file `wages_large` and Mroz's labour-force data.

use proptest::prelude::*;
use serde_json::Value as Json;
use std::rc::Rc;
use zeff_columns::{Column, Table};
use zeff_core::runtime::{Args, CallContext, Fail, Files, Randomness};
use zeff_core::value::{Fit, FollowUp, Frame, TestResult, Value};
use zeff_diagnostics::{Diagnostic, Source, Sources, Span};
use zeff_glm::curve::{curve, roc};
use zeff_testkit::{formula, root, run};

struct NoFiles;

impl Files for NoFiles {
    fn read(&self, _: &str, _: Span, _: &str) -> Result<Vec<u8>, Fail> {
        unreachable!("no file is read")
    }
}

/// A body called with `values`, in a context of its own.
fn call(body: zeff_core::runtime::Body, script: &str, values: Vec<Option<Value>>) -> Value {
    let mut output = String::new();
    let mut messages: Vec<Diagnostic> = Vec::new();
    let mut random = Randomness::default();
    let mut sources = Sources::new();
    sources.add(Source::new("t.zeff", script));
    let spans = vec![Some(Span::new(0, 1)); values.len()];
    let mut ctx = CallContext {
        files: &NoFiles,
        script: "t.zeff",
        text: script,
        columns_used: Vec::new(),
        frame: None,
        group_rows: None,
        callee_span: Span::new(0, 1),
        arg_spans: spans,
        rest_spans: Vec::new(),
        definition_spans: Vec::new(),
        output: &mut output,
        messages: &mut messages,
        random: &mut random,
        statement: 1,
        width: zeff_core::display::PAGE_WIDTH,
        shown: None,
        own_help: None,
    };
    match body(
        &mut ctx,
        Args {
            values,
            rest: Vec::new(),
            definitions: Vec::new(),
        },
    ) {
        Ok(value) => value,
        Err(e) => panic!("{}", e.render(&sources)),
    }
}

/// `glm` through its body: data, formula, family, link, fe, se, cluster, weights, weight_type,
/// level.
fn fit(table: &Table, text: &str, link: &str, weights: Option<(&str, &str)>) -> Rc<Fit> {
    let values = vec![
        Some(Value::Frame(Frame::new(table.clone()))),
        Some(Value::Formula(formula(text))),
        Some(Value::Word("binomial".to_string())),
        Some(Value::Word(link.to_string())),
        None,
        None,
        None,
        weights.map(|(name, _)| Value::Var(name.to_string())),
        weights.map(|(_, kind)| Value::Word(kind.to_string())),
        Some(Value::Float(0.95)),
    ];
    match call(
        zeff_glm::binary::glm,
        "d.glm(y ~ x, family: binomial)",
        values,
    ) {
        Value::Fit(fit) => fit,
        other => panic!("not a fit: {other:?}"),
    }
}

/// `fit.curve(newdata:, type: roc)` through the function's body.
fn curve_of(fit: &Rc<Fit>, newdata: Option<&Table>) -> Rc<TestResult> {
    curve_of_type(fit, newdata, "roc")
}

/// `fit.curve(newdata:, type:)` through the function's body.
fn curve_of_type(fit: &Rc<Fit>, newdata: Option<&Table>, kind: &str) -> Rc<TestResult> {
    let values = vec![
        Some(Value::Fit(Rc::clone(fit))),
        newdata.map(|table| Value::Frame(Frame::new(table.clone()))),
        Some(Value::Word(kind.to_string())),
    ];
    match call(curve, "m.curve(type: roc)", values) {
        Value::TestResult(result) => result,
        other => panic!("not a result: {other:?}"),
    }
}

fn text(value: &Json) -> &str {
    value
        .as_str()
        .unwrap_or_else(|| panic!("not text: {value}"))
}

fn number(value: &Json) -> f64 {
    text(value).parse().unwrap()
}

/// The reference file of the curves.
const REFERENCE: &str = "r/curve.json";

/// The rows of `table` a case of new rows is fitted to, or, with `later`, those its curve is
/// drawn on: parted by the variable the case names in `split`, at the largest value the fit
/// sees, and by `year` at 2017 where the case names none, as the cases on the shipped wages do.
fn parted(table: &Table, case: &Json, later: bool) -> Table {
    let (variable, up_to) = match case.get("split") {
        Some(split) => (text(&split["var"]), split["up_to"].as_i64().unwrap()),
        None => ("year", 2017),
    };
    let values: Vec<Option<i64>> = table
        .column(variable)
        .and_then(|column| column.as_ints())
        .expect("the variable that parts the rows, a whole number")
        .collect();
    let rows: Vec<usize> = (0..values.len())
        .filter(|&row| values[row].is_some_and(|value| (value > up_to) == later))
        .collect();
    table.take_rows(&rows)
}

/// A file of the repository as a table (release 0.10.0, step 46b2), each variable of
/// the type its values have, as the engine guesses them: whole numbers, numbers, `true` and
/// `false`, or text; an empty field and `NA` are missing. The files read here quote no field.
fn file_table(path: &str) -> Table {
    let path = root().join(path);
    let content =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut lines = content.lines();
    let names: Vec<&str> = lines.next().expect("a header").split(',').collect();
    let mut fields: Vec<Vec<Option<&str>>> = vec![Vec::new(); names.len()];
    for line in lines {
        let mut parts = line.split(',');
        for slot in &mut fields {
            let field = parts.next().expect("a field for every variable");
            slot.push((!field.is_empty() && field != "NA").then_some(field));
        }
        assert!(parts.next().is_none(), "a field too many in `{line}`");
    }
    let columns = names.iter().zip(fields).map(|(name, values)| {
        let every = |test: fn(&str) -> bool| values.iter().flatten().all(|value| test(value));
        let column = if every(|value| value.parse::<i64>().is_ok()) {
            Column::ints(values.iter().map(|v| v.map(|v| v.parse().unwrap())))
        } else if every(|value| value.parse::<f64>().is_ok()) {
            Column::floats(values.iter().map(|v| v.map(|v| v.parse().unwrap()))).0
        } else if every(|value| value == "true" || value == "false") {
            Column::bools(values.iter().map(|v| v.map(|v| v == "true")))
        } else {
            Column::strs(values.iter().copied())
        };
        ((*name).to_string(), column)
    });
    Table::new(columns.collect()).expect("columns of one length")
}

#[test]
fn the_curve_and_its_area_agree_with_r() {
    let file = root().join("tests/reference/r/curve.json");
    let reference: Json = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let wages = zeff_datasets::table("wages").expect("the shipped wages");
    let cases = reference["cases"].as_object().unwrap();
    assert_eq!(cases.len(), 6);
    // Every case of `cases` is on the shipped wages; the case of new rows is fitted to its
    // years up to 2017 and drawn on the later ones.
    compared("wages", &wages, cases);
    // Two more datasets (release 0.10.0, step 46b2), each read from the file R read:
    // `wages_large`, whose variables are unrelated and whose hours are missing in 61 rows, and
    // Mroz's labour-force data, which a model tells apart well.
    let others = reference["other_data"].as_object().unwrap();
    let names: Vec<&str> = others.keys().map(String::as_str).collect();
    assert_eq!(names, ["mroz", "wages_large"]);
    for (name, other) in others {
        let cases = other["cases"].as_object().unwrap();
        assert!(cases.len() >= 4, "{name}: {} cases", cases.len());
        compared(name, &file_table(text(&other["file"])), cases);
    }
}

/// The cases of one dataset compared with R and entered in the validation record under its
/// name: the area with its standard error and interval, the points R wrote, the precision at
/// each and the average precision.
fn compared(dataset: &str, table: &Table, cases: &serde_json::Map<String, Json>) {
    let record = zeff_validation::check("curve", REFERENCE, dataset);
    let edges = zeff_validation::check("curve", REFERENCE, "edge cases");
    for (key, case) in cases {
        let weights = text(&case["weights"]);
        let weights = (!weights.is_empty()).then(|| (weights, text(&case["weight_type"])));
        let new_rows = case["new_rows"].as_bool().unwrap();
        let (fitted, later) = if new_rows {
            (
                fit(
                    &parted(table, case, false),
                    text(&case["formula"]),
                    text(&case["link"]),
                    weights,
                ),
                Some(parted(table, case, true)),
            )
        } else {
            (
                fit(table, text(&case["formula"]), text(&case["link"]), weights),
                None,
            )
        };
        let result = curve_of(&fitted, later.as_ref());
        // DeLong's standard error and interval (release 0.10.0, step 37): R's, where the
        // rows are observations; none under sampling weights.
        let estimate = result.estimate.as_ref().expect("the area");
        if text(&case["se"]) == "NA" {
            assert_eq!((estimate.std_error, estimate.ci), (None, None), "{key}");
            edges.edge(
                &format!(
                    "the ROC curve of {} on {dataset} under {} weights",
                    text(&case["formula"]),
                    text(&case["weight_type"])
                ),
                "the area with no standard error and no interval, where R has NA",
            );
        } else {
            let (se, (lower, upper)) = (
                estimate.std_error.expect("a standard error"),
                estimate.ci.expect("an interval"),
            );
            for (what, ours, theirs) in [
                ("the standard error", se, number(&case["se"])),
                ("the lower limit", lower, number(&case["lower"])),
                ("the upper limit", upper, number(&case["upper"])),
            ] {
                record.close(&format!("{key}: {what}"), ours, theirs, 1e-10, 0.0);
            }
        }
        // The precision–recall curve of the same rows: its average precision and the
        // precision at the thresholds R wrote.
        let pr = curve_of_type(&fitted, later.as_ref(), "pr");
        let ap = pr.estimate.as_ref().expect("the average precision");
        let theirs = number(&case["average_precision"]);
        record.close(
            &format!("{key}: the average precision"),
            ap.value,
            theirs,
            0.0,
            1e-12,
        );
        assert_eq!((ap.label.as_str(), ap.ci), ("average precision", None));
        assert_eq!(pr.statistic.name, "AP");
        let Some(FollowUp::Curve {
            kind,
            precision,
            prevalence,
            sensitivity: recall,
            ..
        }) = pr.follow_up.as_deref()
        else {
            panic!("{key}: no points of the precision–recall curve");
        };
        assert_eq!(kind, "pr");
        for point in case["points"].as_array().unwrap() {
            let at = point["at"].as_u64().unwrap() as usize - 1;
            let theirs = number(&point["precision"]);
            record.close(
                &format!("{key}, point {}: precision", at + 1),
                precision[at],
                theirs,
                0.0,
                1e-12,
            );
            let sens = number(&point["sensitivity"]);
            record.close(
                &format!("{key}, point {}: the recall, R's sensitivity", at + 1),
                recall[at],
                sens,
                0.0,
                1e-12,
            );
        }
        // The last point has every row at or above it: its precision is the share of ones.
        assert!(
            (precision[precision.len() - 1] - prevalence).abs() <= 1e-15,
            "{key}"
        );
        record.same(
            &format!("{key}: N"),
            &(result.n as u64),
            &case["n"].as_u64().unwrap(),
        );
        let area = result.estimate.as_ref().expect("the area").value;
        let theirs = number(&case["area"]);
        // The area is a ratio of counts: it moves only if the order of two scores does.
        record.close(&format!("{key}: the area"), area, theirs, 0.0, 1e-12);
        assert_eq!(
            result.statistic.value, area,
            "{key}: the statistic is the area"
        );
        let Some(FollowUp::Curve {
            thresholds,
            sensitivity,
            specificity,
            ..
        }) = result.follow_up.as_deref()
        else {
            panic!("{key}: no points");
        };
        record.same(
            &format!("{key}: the distinct thresholds"),
            &(thresholds.len() as u64),
            &case["thresholds"].as_u64().unwrap(),
        );
        for point in case["points"].as_array().unwrap() {
            let at = point["at"].as_u64().unwrap() as usize - 1;
            let checks = [
                (
                    "threshold",
                    thresholds[at],
                    number(&point["threshold"]),
                    1e-9,
                ),
                (
                    "sensitivity",
                    sensitivity[at],
                    number(&point["sensitivity"]),
                    1e-12,
                ),
                (
                    "specificity",
                    specificity[at],
                    number(&point["specificity"]),
                    1e-12,
                ),
            ];
            for (what, ours, theirs, tolerance) in checks {
                // Within `tolerance` of the larger of the reference and one: a probability
                // and a share are at most one, so the tolerance is absolute.
                let (relative, absolute) = if theirs.abs() > 1.0 {
                    (tolerance, 0.0)
                } else {
                    (0.0, tolerance)
                };
                record.close(
                    &format!("{key}, point {}: {what}", at + 1),
                    ours,
                    theirs,
                    relative,
                    absolute,
                );
            }
        }
        // The curve ends at (1, 1): every row is at or above the lowest threshold.
        assert_eq!(*sensitivity.last().unwrap(), 1.0, "{key}");
        assert_eq!(*specificity.last().unwrap(), 0.0, "{key}");
        // A model whose fitted probabilities take two values has a curve of two points.
        if thresholds.len() == 2 {
            edges.edge(
                &format!(
                    "the ROC curve of {} on {dataset}: two distinct fitted probabilities",
                    text(&case["formula"])
                ),
                "a curve of two points, ending at (1, 1), with R's area and interval",
            );
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// The curve depends on the order of the scores alone: a rising change of them moves the
    /// thresholds and nothing else, and turning the order round gives one less the area.
    #[test]
    fn the_area_is_that_of_the_order_of_the_scores(
        rows in prop::collection::vec((0u8..40, any::<bool>(), 1u8..4), 2..80),
    ) {
        // Scores on a coarse grid, so that ties are common.
        let scores: Vec<f64> = rows.iter().map(|r| f64::from(r.0) / 8.0).collect();
        let outcomes: Vec<f64> = rows.iter().map(|r| f64::from(u8::from(r.1))).collect();
        let weights: Vec<f64> = rows.iter().map(|r| f64::from(r.2)).collect();
        prop_assume!(outcomes.contains(&1.0) && outcomes.contains(&0.0));
        for weights in [None, Some(weights.as_slice())] {
            let plain = roc(&scores, &outcomes, weights).expect("both outcomes");
            // 3s + 1 and s³ are exact on this grid and rise with s.
            for changed in [
                scores.iter().map(|s| 3.0 * s + 1.0).collect::<Vec<f64>>(),
                scores.iter().map(|s| s * s * s).collect::<Vec<f64>>(),
            ] {
                let other = roc(&changed, &outcomes, weights).expect("both outcomes");
                prop_assert_eq!(&other.sensitivity, &plain.sensitivity);
                prop_assert_eq!(&other.specificity, &plain.specificity);
                prop_assert_eq!(other.area, plain.area);
            }
            let turned: Vec<f64> = scores.iter().map(|s| -s).collect();
            let other = roc(&turned, &outcomes, weights).expect("both outcomes");
            prop_assert!((other.area - (1.0 - plain.area)).abs() <= 1e-14);
            // The area is the share of the pairs of a one and a nought that the score puts in
            // order, a tie counted half: counted pair by pair.
            let weight = |row: usize| weights.map_or(1.0, |w| w[row]);
            let (mut won, mut pairs) = (0.0, 0.0);
            for a in 0..scores.len() {
                for b in 0..scores.len() {
                    if outcomes[a] == 1.0 && outcomes[b] == 0.0 {
                        let both = weight(a) * weight(b);
                        pairs += both;
                        if scores[a] > scores[b] {
                            won += both;
                        } else if scores[a] == scores[b] {
                            won += both / 2.0;
                        }
                    }
                }
            }
            prop_assert_eq!(plain.area, won / pairs);
            // The points rise: more rows are at or above a lower threshold.
            prop_assert!(plain.sensitivity.windows(2).all(|w| w[0] <= w[1]));
            prop_assert!(plain.specificity.windows(2).all(|w| w[0] >= w[1]));
        }
    }
}

fn printed(script: &str) -> String {
    let outcome = run(script);
    format!(
        "{}--- messages ---\n{}[exit {}]\n",
        outcome.output.stdout, outcome.output.stderr, outcome.exit_code
    )
}

#[test]
fn the_curve_printed_plotted_and_refused() {
    const W: &str = "let wages = dataset(wages)\n";
    let scripts = [
        // The result, read as any result is; its points; its plot.
        format!(
            "{W}let g = wages.glm(union ~ educ + exper + female, family: binomial)\nlet c = g.curve(type: roc)\nc\nc.statistic()\nc.estimates()\nc.n_obs()\nc.p_values()\nc.ci()\ntype_of(c)\nc.plot()\nc.export(\"output/curve.tex\")\nexport(c.plot(), \"output/roc.svg\")\n"
        ),
        // A probit; on new rows; under each kind of weight; one regressor of two values.
        format!(
            "{W}wages.glm(union ~ educ + exper + exper^2 + female + industry, family: binomial, link: probit).curve(type: roc)\nlet later = wages.where(year > 2017)\nwages.where(year <= 2017).glm(union ~ educ + exper + female + industry, family: binomial).curve(newdata: later, type: roc)\nwages.glm(union ~ educ + exper + female, family: binomial, weights: hours).curve(type: roc)\nwages.glm(union ~ exper + female, family: binomial, weights: educ, weight_type: frequency).curve(type: roc)\nlet f = wages.glm(union ~ female, family: binomial).curve(type: roc)\nf\nf.estimates()\n"
        ),
        // The precision–recall curve (release 0.10.0, step 37): the result, its points
        // under their own names, no interval, its plot; on new rows and under weights.
        format!(
            "{W}let g = wages.glm(union ~ educ + exper + female, family: binomial)\nlet p = g.curve(type: pr)\np\np.statistic()\np.estimates().head(4)\np.ci()\np.plot()\ng.curve(newdata: wages.where(year > 2017), type: pr)\nwages.glm(union ~ exper + female, family: binomial, weights: educ, weight_type: frequency).curve(type: pr)\n"
        ),
        // The refusals.
        format!("{W}wages.glm(union ~ educ, family: binomial).curve()\n"),
        format!("{W}wages.glm(union ~ educ, family: binomial).curve(type: lift)\n"),
        format!("{W}wages.reg(union ~ educ).curve(type: roc)\n"),
        format!("{W}wages.glm(union ~ educ, family: binomial).curve(newdata: 3, type: roc)\n"),
        format!(
            "{W}wages.glm(union ~ educ, family: binomial).curve(newdata: wages.select([educ, exper]), type: roc)\n"
        ),
        format!(
            "{W}wages.glm(union ~ educ, family: binomial).curve(newdata: wages.where(union == 1), type: roc)\n"
        ),
        format!(
            "{W}wages.glm(union ~ educ, family: binomial).curve(newdata: wages.add(union = union * 2), type: roc)\n"
        ),
        format!("{W}wages.glm(union ~ educ, family: binomial).curve(type: roc).coef_plot()\n"),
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
