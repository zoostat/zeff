//! `confusion` (catalogue row 516; open decision #88; release 0.9.0, step 15): the
//! classification table of a binary fit against R on the cases of
//! `tests/reference/r/confusion.json` (the four cells counted in base R, with the shares made
//! of them), and the printed forms and every refusal through the engine.
//!
//! From release 0.10.0, step 46b2, the comparison is on three datasets: the shipped wages, and
//! under `other_data` in the same file `wages_large` and Mroz's labour-force data.

use serde_json::Value as Json;
use std::rc::Rc;
use zeff_columns::{Column, Table};
use zeff_core::runtime::{Args, CallContext, Fail, Files, Randomness};
use zeff_core::value::{Fit, Frame, TestResult, Value};
use zeff_diagnostics::{Diagnostic, Source, Sources, Span};
use zeff_glm::confusion::confusion;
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

/// `fit.confusion(newdata:, cutoff:)` through the function's body.
fn confusion_of(fit: &Rc<Fit>, newdata: Option<&Table>, cutoff: f64) -> Rc<TestResult> {
    let values = vec![
        Some(Value::Fit(Rc::clone(fit))),
        newdata.map(|table| Value::Frame(Frame::new(table.clone()))),
        Some(Value::Float(cutoff)),
    ];
    match call(confusion, "m.confusion()", values) {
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

/// The reference file of the classification table.
const REFERENCE: &str = "r/confusion.json";

/// A count as the table prints it, read back as a number.
fn cell(text: &str) -> f64 {
    text.replace(',', "").parse().unwrap()
}

/// The rows of `table` a case of new rows is fitted to, or, with `later`, those its table is
/// counted on: parted by the variable the case names in `split`, at the largest value the fit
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
fn the_table_and_its_shares_agree_with_r() {
    let file = root().join("tests/reference/r/confusion.json");
    let reference: Json = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let wages = zeff_datasets::table("wages").expect("the shipped wages");
    let cases = reference["cases"].as_object().unwrap();
    assert_eq!(cases.len(), 7);
    // Every case of `cases` is on the shipped wages; the case of new rows is fitted to its
    // years up to 2017 and counted on the later ones.
    compared("wages", &wages, cases);
    // Two more datasets (release 0.10.0, step 46b2), each read from the file R read:
    // `wages_large`, whose fitted probabilities all stand near the share of ones and whose
    // hours are missing in 61 rows, and Mroz's labour-force data.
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
/// name: the rows counted, the five shares and the four cells.
fn compared(dataset: &str, data: &Table, cases: &serde_json::Map<String, Json>) {
    let record = zeff_validation::check("confusion", REFERENCE, dataset);
    for (key, case) in cases {
        let weights = text(&case["weights"]);
        let weights = (!weights.is_empty()).then(|| (weights, text(&case["weight_type"])));
        let cutoff = number(&case["cutoff"]);
        let result = if case["new_rows"].as_bool().unwrap() {
            let fitted = fit(
                &parted(data, case, false),
                text(&case["formula"]),
                text(&case["link"]),
                weights,
            );
            confusion_of(&fitted, Some(&parted(data, case, true)), cutoff)
        } else {
            let fitted = fit(data, text(&case["formula"]), text(&case["link"]), weights);
            confusion_of(&fitted, None, cutoff)
        };
        record.same(
            &format!("{key}: N"),
            &(result.n as u64),
            &case["n"].as_u64().unwrap(),
        );
        // The shares, each a row of the result: exact ratios of counts without weights.
        let names = [
            ("sensitivity", "sensitivity"),
            ("specificity", "specificity"),
            ("accuracy", "accuracy"),
            ("positive predictive value", "positive_predictive_value"),
            ("negative predictive value", "negative_predictive_value"),
        ];
        assert_eq!(result.terms.len(), names.len(), "{key}: the shares");
        for (row, (name, theirs)) in result.terms.iter().zip(names) {
            assert_eq!(row.term, name, "{key}");
            let ours = row.estimate.as_ref().expect("a share").value;
            assert_eq!(
                row.statistic.value.to_bits(),
                ours.to_bits(),
                "{key}, {name}"
            );
            match text(&case[theirs]) {
                "NA" => {
                    assert!(ours.is_nan(), "{key}: {name} is {ours}, and R has NA");
                    // Missing on both sides agrees exactly in the record.
                    record.close(&format!("{key}: {name}"), ours, f64::NAN, 0.0, 1e-12);
                    zeff_validation::check("confusion", REFERENCE, "edge cases").edge(
                        &format!(
                            "{} on {dataset} at a cutoff of {cutoff}: a share of no row",
                            text(&case["formula"])
                        ),
                        &format!("the {name} is NA, as in R"),
                    );
                }
                written => {
                    let theirs: f64 = written.parse().unwrap();
                    record.close(&format!("{key}: {name}"), ours, theirs, 0.0, 1e-12);
                }
            }
        }
        // The cells as printed. Under sampling weights Zeff's weights are scaled to sum to the
        // rows used, so the cells are compared as shares of their total.
        let table = result.table.as_ref().expect("the table");
        let ours = [
            cell(&table.rows[0][1]),
            cell(&table.rows[0][2]),
            cell(&table.rows[1][1]),
            cell(&table.rows[1][2]),
        ];
        let theirs = [
            number(&case["true_positive"]),
            number(&case["false_negative"]),
            number(&case["false_positive"]),
            number(&case["true_negative"]),
        ];
        let scaled = weights.is_some_and(|(_, kind)| kind == "sampling");
        let (sum_ours, sum_theirs): (f64, f64) = (ours.iter().sum(), theirs.iter().sum());
        let cells = [
            "true positive",
            "false negative",
            "false positive",
            "true negative",
        ];
        for ((o, t), cell) in ours.iter().zip(&theirs).zip(cells) {
            if scaled {
                // Left out of the validation record: the cells are read as printed, in whole
                // numbers, so the difference would measure the rounding of the print and not
                // the engine. The shares above are made of the unrounded cells.
                //
                // On the shipped wages the shares of the printed cells stand within 1e-5 of
                // R's. That figure is of a dataset of some 18,000 rows: a printed cell is
                // within half a row of the unrounded one, which is 4e-4 of a dataset of 1,139.
                // So on every dataset (release 0.10.0, step 46b2) the printed cell is held
                // within half a row of R's cell brought to Zeff's total, the rows used, and on
                // the shipped wages the shares are held as they always were.
                if dataset == "wages" {
                    assert!(
                        (o / sum_ours - t / sum_theirs).abs() <= 1e-5,
                        "{key}: a cell's share {} against R's {}",
                        o / sum_ours,
                        t / sum_theirs
                    );
                }
                let brought = t * result.n as f64 / sum_theirs;
                assert!(
                    (o - brought).abs() <= 0.5 + 1e-9,
                    "{key} on {dataset}: the cell {cell} is printed {o}, and R's is {brought} of {} rows",
                    result.n
                );
            } else {
                record.same(&format!("{key}: the cell {cell}"), o, t);
            }
        }
        assert_eq!(
            cell(&table.rows[2][3]),
            sum_ours.round(),
            "{key}: the total"
        );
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
fn the_table_printed_and_refused() {
    const W: &str = "let wages = dataset(wages)\n";
    let scripts = [
        // The table at one half and at another cutoff; the result read as any result is.
        format!(
            "{W}let g = wages.glm(union ~ educ + exper + exper^2 + female + industry, family: binomial)\nlet c = g.confusion()\nc\nc.estimates()\nc.statistic(\"sensitivity\")\nc.statistic(\"positive predictive value\")\nc.statistic()\nc.n_obs()\ntype_of(c)\ng.confusion(cutoff: 0.3)\nc.export(\"output/confusion.tex\")\n"
        ),
        // A probit; nothing predicted 1; on new rows; under each kind of weight.
        format!(
            "{W}wages.glm(union ~ educ + exper + exper^2 + female + industry, family: binomial, link: probit).confusion(cutoff: 0.4)\nwages.glm(union ~ educ + exper + female, family: binomial).confusion(cutoff: 0.9)\nwages.where(year <= 2017).glm(union ~ educ + exper + exper^2 + female + industry, family: binomial).confusion(newdata: wages.where(year > 2017), cutoff: 0.4)\nwages.glm(union ~ educ + exper + exper^2 + female + industry, family: binomial, weights: hours).confusion(cutoff: 0.35)\nwages.glm(union ~ exper + female + industry, family: binomial, weights: educ, weight_type: frequency).confusion(cutoff: 0.35)\n"
        ),
        // The refusals.
        format!("{W}wages.glm(union ~ educ, family: binomial).confusion(cutoff: 50)\n"),
        format!("{W}wages.glm(union ~ educ, family: binomial).confusion(cutoff: 0)\n"),
        format!("{W}wages.glm(union ~ educ, family: binomial).confusion(cutoff: \"half\")\n"),
        format!("{W}wages.reg(union ~ educ).confusion()\n"),
        format!(
            "{W}wages.glm(union ~ educ, family: binomial).confusion(newdata: wages.select([educ, exper]))\n"
        ),
        format!(
            "{W}wages.glm(union ~ educ, family: binomial).confusion(newdata: wages.add(union = union * 2))\n"
        ),
        format!(
            "{W}wages.glm(union ~ educ, family: binomial).confusion().statistic(\"precision\")\n"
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
