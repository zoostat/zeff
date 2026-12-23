//! `glm` with `family: binomial` (release 0.9.0, step 5a): the fit through the function's body
//! against R's `glm` iterated to its maximum (`tests/reference/r/binary.json`, the shipped wages
//! with each link), and through the engine its printed result in each form and the interface
//! read from it; every refusal and edge case of the help page (step 5b), and the fit unchanged
//! when the rows are reordered.

use proptest::prelude::*;
use serde_json::Value as Json;
use zeff_columns::Table;
use zeff_core::operators::Op;
use zeff_core::runtime::{Args, CallContext, Fail, Files, Randomness};
use zeff_core::value::{ColumnExpr, Fit, Frame, Value};
use zeff_diagnostics::{Diagnostic, Source, Sources, Span};
use zeff_kernels::irls::Control;
use zeff_testkit::{formula, root, run};

struct NoFiles;

impl Files for NoFiles {
    fn read(&self, _: &str, _: Span, _: &str) -> Result<Vec<u8>, Fail> {
        unreachable!("glm reads no file")
    }
}

/// `glm` through its body on `table`.
fn fit_of(table: &Table, text: &str, link: &str) -> Result<Fit, String> {
    fit_with(table, text, link, &Control::default())
}

/// `glm` through its body on `table` under the optimiser's settings `control`.
fn fit_with(table: &Table, text: &str, link: &str, control: &Control) -> Result<Fit, String> {
    fit_under(table, text, link, With::default(), control)
}

/// The options of a `glm` call a test gives beside the family and the link.
#[derive(Clone, Copy, Default)]
struct With<'a> {
    se: Option<&'a str>,
    cluster: Option<&'a str>,
    weights: Option<&'a str>,
    weight_type: Option<&'a str>,
}

/// `glm` through its body with the options of `with`.
fn fit_under(
    table: &Table,
    text: &str,
    link: &str,
    with: With<'_>,
    control: &Control,
) -> Result<Fit, String> {
    let mut output = String::new();
    let mut messages: Vec<Diagnostic> = Vec::new();
    let mut random = Randomness::default();
    let script = format!("let m = d.glm({text}, family: binomial)\n");
    let mut sources = Sources::new();
    sources.add(Source::new("t.zeff", &script));
    let mut ctx = CallContext {
        files: &NoFiles,
        script: "t.zeff",
        text: &script,
        columns_used: Vec::new(),
        frame: None,
        group_rows: None,
        callee_span: Span::new(10, 13),
        arg_spans: vec![Some(Span::new(8, 9)), Some(Span::new(14, 14 + text.len()))],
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
    let args = Args {
        values: vec![
            Some(Value::Frame(Frame::new(table.clone()))),
            Some(Value::Formula(formula(text))),
            Some(Value::Word("binomial".to_string())),
            Some(Value::Word(link.to_string())),
            None,
            with.se.map(|word| Value::Word(word.to_string())),
            with.cluster.map(|name| Value::Var(name.to_string())),
            with.weights.map(|name| Value::Var(name.to_string())),
            with.weight_type.map(|word| Value::Word(word.to_string())),
            None,
        ],
        rest: Vec::new(),
        definitions: Vec::new(),
    };
    match zeff_glm::binary::glm_with(&mut ctx, args, control) {
        Ok(Value::Fit(fit)) => Ok((*fit).clone()),
        Ok(other) => panic!("not a fit: {other:?}"),
        Err(e) => Err(e.render(&sources)),
    }
}

fn number(v: &Json) -> f64 {
    v.as_str().unwrap().parse().unwrap()
}

/// Two figures neither of which is the reference's against the engine's (a figure of the fit
/// against another of the same fit, or R's against R's): asserted, and no part of the
/// validation record.
fn close(ours: f64, theirs: f64, tolerance: f64, what: &str) {
    assert!(
        (ours - theirs).abs() <= tolerance * theirs.abs().max(1e-3),
        "{what}: {ours} against R's {theirs}"
    );
}

/// The reference file of the fits, and the one of the cases of separation.
const BINARY: &str = "r/binary.json";
const SEPARATION: &str = "r/separation.json";

/// The entry of `glm` in the validation record for a comparison with `binary.json` on
/// `dataset`.
fn glm_on(dataset: &str) -> zeff_validation::Check {
    zeff_validation::check("glm", BINARY, dataset)
}

/// The two entries a comparison of a result method has in the validation record, since it is
/// evidence for two functions: the method, and `glm`, whose fit the method reads.
fn method_and_glm(method: &str, dataset: &str) -> [zeff_validation::Check; 2] {
    [
        zeff_validation::check(method, BINARY, dataset),
        glm_on(dataset),
    ]
}

/// Holds a figure of the engine to R's and enters it in the validation record under each of
/// `records`, within what `close` allows: `tolerance`, relative, and for a reference below a
/// thousandth in size `tolerance` of a thousandth, absolute.
fn held(records: &[zeff_validation::Check], what: &str, ours: f64, theirs: f64, tolerance: f64) {
    let (relative, absolute) = if theirs.abs() >= 1e-3 {
        (tolerance, 0.0)
    } else {
        (0.0, tolerance * 1e-3)
    };
    for record in records {
        record.close(what, ours, theirs, relative, absolute);
    }
}

/// A variance matrix against R's, each entry within `tolerance` of the product of the two
/// standard errors: the scale of a covariance, which an entry near zero by cancellation has too.
/// Each entry is entered in the validation record under `record`, named by its two terms.
fn variance_held(
    record: &zeff_validation::Check,
    what: &str,
    terms: &[String],
    ours: &[f64],
    theirs: &Json,
    tolerance: f64,
) {
    let theirs: Vec<Vec<f64>> = theirs
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row.as_array().unwrap().iter().map(number).collect())
        .collect();
    let k = theirs.len();
    assert_eq!(ours.len(), k * k, "{what}");
    assert_eq!(terms.len(), k, "{what}");
    for i in 0..k {
        for j in 0..k {
            let scale = (theirs[i][i] * theirs[j][j]).sqrt();
            record.close(
                &format!("{what} [{}, {}]", terms[i], terms[j]),
                ours[i * k + j],
                theirs[i][j],
                0.0,
                tolerance * scale,
            );
        }
    }
}

#[test]
fn the_fits_agree_with_r() {
    let path = root().join("tests/reference/r/binary.json");
    let json: Json = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let wages = zeff_datasets::table("wages").expect("the shipped wages");
    let glm = [glm_on("wages")];
    for case in json["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        if !name.starts_with("wages") {
            continue;
        }
        let link = case["link"].as_str().unwrap();
        let fit = fit_of(&wages, "union ~ educ + exper + female", link)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(fit.kind, "GlmFit");
        glm[0].same(
            &format!("{name}: N"),
            &(fit.n as i64),
            &case["n"].as_i64().unwrap(),
        );
        let terms: Vec<&str> = case["terms"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t.as_str().unwrap())
            .collect();
        glm[0].same(
            &format!("{name}: the terms"),
            &fit.terms,
            &terms
                .iter()
                .map(|t| {
                    if *t == "(Intercept)" {
                        "(intercept)".to_string()
                    } else {
                        t.to_string()
                    }
                })
                .collect::<Vec<_>>(),
        );
        let k = terms.len();
        for (j, theirs) in case["coefficients"].as_array().unwrap().iter().enumerate() {
            held(
                &glm,
                &format!("{name}: estimate of {}", fit.terms[j]),
                fit.estimates[j],
                number(theirs),
                1e-9,
            );
        }
        variance_held(
            &glm[0],
            &format!("{name}: vcov"),
            &fit.terms,
            &fit.vcov,
            &case["vcov"],
            1e-8,
        );
        held(
            &glm,
            &format!("{name}: log-likelihood"),
            fit.log_likelihood,
            number(&case["log_likelihood"]),
            1e-12,
        );
        let likelihood = fit.likelihood.as_ref().expect("a likelihood fit");
        held(
            &glm,
            &format!("{name}: deviance"),
            likelihood.deviance,
            number(&case["deviance"]),
            1e-12,
        );
        assert!(likelihood.converged, "{name}");
        // The z statistics, normal p-values and intervals follow from the estimates and the
        // standard errors.
        for j in 0..k {
            let z = fit.estimates[j] / fit.std_errors[j];
            close(fit.statistics[j], z, 1e-15, &format!("{name} z {j}"));
            let half = 1.959_963_984_540_054 * fit.std_errors[j];
            close(
                fit.intervals[j].0,
                fit.estimates[j] - half,
                1e-12,
                &format!("{name} lower {j}"),
            );
        }
    }
}

fn printed(script: &str) -> String {
    let outcome = run(script);
    format!("{}{}", outcome.output.stdout, outcome.output.stderr)
}

/// The printed result with each link and a level, a category among the regressors with a
/// collinear column dropped, and the interface read from a fit: what a `glm` fit answers now and
/// what it refuses until its likelihood forms are built.
#[test]
fn the_printed_result_and_the_interface() {
    let scripts = [
        "let wages = dataset(wages)\nwages.glm(union ~ educ + exper + female, family: binomial)\n",
        "let wages = dataset(wages)\nwages.glm(union ~ educ + exper + female, family: binomial, link: probit, level: 0.99)\n",
        "let wages = dataset(wages).add(twice = 2 * educ)\nwages.glm(union ~ educ + twice + industry, family: binomial)\n",
        "let m = dataset(wages).glm(union ~ educ + exper, family: binomial)\nm.coef(exper)\nm.std_errors()\nm.p_values(exper)\nm.ci(exper, level: 0.9)\nm.n_obs()\nm.estimates()\nm.vcov()\nm.is(GlmFit)\nm.is(RegFit)\n",
        "let m = dataset(wages).glm(union ~ educ + exper, family: binomial)\nm.test(exper == 0)\n",
        "let m = dataset(wages).glm(union ~ educ + exper, family: binomial)\nm.residuals()\n",
        "let m = dataset(wages).glm(union ~ educ + exper, family: binomial)\nreport([m])\n",
    ];
    let all = scripts
        .iter()
        .map(|s| format!("{s}---\n{}", printed(s)))
        .collect::<Vec<_>>()
        .join("\n====\n");
    insta::assert_snapshot!("glm_printed", all);
}

/// Every refusal and edge case of the help page, through the engine: `family:` left out, an
/// outcome that is not 0 and 1, a category outcome, every row `NA`, no row at all, one row, as
/// many regressors as rows, no regressor, an outcome that is 0 in every row and one that is 1,
/// a constant regressor and a collinear one dropped with `reg`'s note, a Bool outcome fitted as
/// 0 and 1, and a level outside (0, 1).
#[test]
fn every_refusal_and_edge_case() {
    let scripts = [
        "dataset(wages).glm(union ~ educ)\n",
        "frame(y = [0, 1, 2, 1], x = [1, 2, 3, 4]).glm(y ~ x, family: binomial)\n",
        "dataset(wages).glm(educ ~ exper, family: binomial)\n",
        "dataset(wages).glm(industry ~ educ, family: binomial)\n",
        "dataset(wages).add(u = to(NA, Float)).glm(u ~ educ, family: binomial)\n",
        "dataset(wages).where(wage > 1e9).glm(union ~ educ, family: binomial)\n",
        "dataset(wages).head(1).glm(union ~ educ, family: binomial)\n",
        "frame(y = [0, 1, 0], a = [1, 2, 4], b = [3, 1, 2]).glm(y ~ a + b, family: binomial)\n",
        "frame(y = [0, 1, 0, 1], z = [0, 0, 0, 0]).glm(y ~ z - 1, family: binomial)\n",
        "dataset(wages).add(none = 0 * union).glm(none ~ educ, family: binomial)\n",
        "dataset(wages).add(all = 1 + 0 * union).glm(all ~ educ + female, family: binomial, link: probit)\n",
        "dataset(wages).head(3).glm(union ~ educ + exper + female, family: binomial)\n",
        "dataset(wages).add(one = 1).glm(union ~ educ + one, family: binomial)\n",
        "dataset(wages).add(member = union == 1).glm(member ~ educ, family: binomial)\n",
        "dataset(wages).glm(union ~ educ, family: binomial, level: 1.5)\n",
    ];
    let all = scripts
        .iter()
        .map(|s| format!("{s}---\n{}", printed(s)))
        .collect::<Vec<_>>()
        .join("\n====\n");
    insta::assert_snapshot!("glm_edge_cases", all);
}

/// A fit that has not converged within the iteration cap is refused with the change of the
/// log-likelihood at the last iteration; the cap is lowered here to two, since a binary model
/// with a maximum converges in a handful.
#[test]
fn a_fit_that_has_not_converged_is_refused() {
    let wages = zeff_datasets::table("wages").expect("the shipped wages");
    let control = Control {
        max_iterations: 2,
        ..Control::default()
    };
    for link in ["logit", "probit"] {
        let message = fit_with(&wages, "union ~ educ + exper + female", link, &control)
            .expect_err("two iterations do not converge");
        assert!(
            message.contains("error[Z0803]: glm: the fit did not converge in 2 iterations. The log-likelihood still changed by"),
            "{message}"
        );
        glm_on("edge cases").edge(
            &format!(
                "union ~ educ + exper + female on wages, link: {link}, the iterations capped at two"
            ),
            "refused, Z0803: the fit did not converge in 2 iterations, and the change of the log-likelihood is given",
        );
        if link == "logit" {
            insta::assert_snapshot!("glm_not_converged", message);
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 12, ..ProptestConfig::default() })]

    /// The fit does not depend on the order of the rows: the estimates, the variance and the
    /// log-likelihood agree to rounding for any permutation of the first 3,000 rows of wages
    /// (the fixed reduction order makes the sums differ in their last bits only).
    #[test]
    fn the_fit_does_not_depend_on_the_order_of_the_rows(
        order in Just((0..3_000).collect::<Vec<usize>>()).prop_shuffle(),
        probit in any::<bool>(),
    ) {
        let wages = zeff_datasets::table("wages").expect("the shipped wages");
        let first: Vec<usize> = (0..3_000).collect();
        let link = if probit { "probit" } else { "logit" };
        let text = "union ~ educ + exper + female";
        let base = fit_of(&wages.take_rows(&first), text, link).unwrap();
        let moved = fit_of(&wages.take_rows(&order), text, link).unwrap();
        prop_assert_eq!(base.n, moved.n);
        for j in 0..base.estimates.len() {
            let (a, b) = (base.estimates[j], moved.estimates[j]);
            prop_assert!((a - b).abs() <= 1e-10 * a.abs().max(1e-3), "estimate {}: {} and {}", j, a, b);
            let (a, b) = (base.std_errors[j], moved.std_errors[j]);
            prop_assert!((a - b).abs() <= 1e-10 * a.abs(), "std error {}: {} and {}", j, a, b);
        }
        let (a, b) = (base.log_likelihood, moved.log_likelihood);
        prop_assert!((a - b).abs() <= 1e-12 * a.abs(), "log-likelihood: {} and {}", a, b);
    }
}

/// The cases of `tests/reference/r/separation.json` (Konis's linear program written in base R on
/// `tests/datasets/separation.csv` and on the wages with `union` set to 1 wherever `female` is):
/// where R finds separation, `glm` refuses with Z0803 naming the same regressors; where it does
/// not, `glm` fits. The messages are snapshotted.
#[test]
fn separation_agrees_with_r() {
    let path = root().join("tests/reference/r/separation.json");
    let json: Json = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut messages = Vec::new();
    for case in json["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let formula = case["formula"].as_str().unwrap();
        // The data of the case, as the validation record names them, and as an edge case says
        // them.
        let (data, said) = if name.starts_with("wages") {
            ("wages", "wages with union set to 1 wherever female is 1")
        } else {
            ("separation.csv", "separation.csv")
        };
        let record = zeff_validation::check("glm", SEPARATION, data);
        let edges = zeff_validation::check("glm", SEPARATION, "edge cases");
        let script = if name.starts_with("wages") {
            format!(
                "let d = dataset(wages).add(union = union + female - union * female)\nd.glm({formula}, family: binomial)\n"
            )
        } else {
            format!(
                "let d = import(\"data/separation.csv\").add(group = category(group))\nd.glm({formula}, family: binomial)\n"
            )
        };
        let out = printed(&script);
        let refused = out.contains("error[Z0803]");
        assert_eq!(
            refused,
            case["separated"].as_bool().unwrap(),
            "{name}: {out}"
        );
        record.same(
            &format!("{name}: {formula} is refused for separation"),
            &refused,
            &case["separated"].as_bool().unwrap(),
        );
        if refused {
            let names: Vec<String> = case["diverging"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| format!("`{}`", v.as_str().unwrap()))
                .collect();
            let headline = out
                .lines()
                .find(|l| l.starts_with("error[Z0803]"))
                .unwrap()
                .to_string();
            let named: Vec<&str> = headline
                .split('`')
                .enumerate()
                .filter(|(i, _)| i % 2 == 1)
                .map(|(_, part)| part)
                .collect();
            // Every name but the last is a regressor; the last is the outcome.
            let ours: Vec<String> = named[..named.len() - 1]
                .iter()
                .map(|part| format!("`{part}`"))
                .collect();
            assert_eq!(ours, names, "{name}: {headline}");
            record.same(
                &format!("{name}: the regressors named as separating"),
                &ours,
                &names,
            );
            edges.edge(
                &format!("{name}: {formula} on {said}"),
                &format!(
                    "refused, Z0803: {}",
                    headline
                        .strip_prefix("error[Z0803]: ")
                        .expect("the headline of the refusal")
                ),
            );
            messages.push(format!("{name}: {formula}\n{}", error_block(&out)));
        } else {
            assert!(out.contains("converged in"), "{name}: {out}");
            edges.edge(
                &format!("{name}: {formula} on {said}, where R finds no separation"),
                "fitted, and converged",
            );
        }
    }
    insta::assert_snapshot!("glm_separation", messages.join("\n====\n"));
}

/// The error of a printed outcome, from its `error[` line to its help line.
fn error_block(out: &str) -> String {
    let start = out.find("error[").expect("an error");
    let rest = &out[start..];
    let end = rest
        .find("\n  = help:")
        .map(|at| at + rest[at + 1..].find('\n').map_or(rest.len() - at, |n| n + 1))
        .unwrap_or(rest.len());
    rest[..end].trim_end().to_string()
}

/// The Z0803 example of section 11 of the Language Reference prints word for word: a script
/// whose line 49 fits the wages in which `female` perfectly predicts `union`. The example's
/// `cluster: worker` waits for step 7, which gives `glm` the option; until then the line is
/// written without it and compared with the example less those words.
#[test]
fn the_separation_example_of_the_language_reference_prints_word_for_word() {
    let reference =
        std::fs::read_to_string(root().join("docs/spec/zeff_language_reference.md")).unwrap();
    let start = reference
        .find("error[Z0803]: glm: `female` perfectly predicts `union` (separation)")
        .expect("the example");
    let example = &reference[start..start + reference[start..].find("```").unwrap()];
    let expected = example
        .replace(", cluster: worker", "")
        .trim_end()
        .to_string();
    let mut script =
        String::from("let wages = dataset(wages).add(union = union + female - union * female)\n");
    for line in 2..49 {
        script.push_str(&format!("// line {line}\n"));
    }
    script.push_str("let lg = wages.glm(union ~ educ + exper + female, family: binomial)\n");
    let out = printed(&script);
    assert_eq!(error_block(&out), expected, "{out}");
}

/// `tests/datasets/extreme_regressor.csv` as a table: three numeric columns.
fn extreme_table() -> Table {
    let text =
        std::fs::read_to_string(root().join("tests/datasets/extreme_regressor.csv")).unwrap();
    let mut columns: Vec<Vec<Option<f64>>> = vec![Vec::new(); 3];
    for line in text.lines().skip(1) {
        for (slot, field) in columns.iter_mut().zip(line.split(',')) {
            slot.push(Some(field.parse().unwrap()));
        }
    }
    Table::new(
        ["y", "x", "z"]
            .iter()
            .zip(columns)
            .map(|(name, values)| (name.to_string(), zeff_columns::Column::floats(values).0))
            .collect(),
    )
    .unwrap()
}

/// A fit that converges with fitted probabilities numerically 0 or 1 (step 6b): the estimates,
/// the variance and the log-likelihood agree with R's on the same file with each link, the fit
/// carries the warning W1008 with R's count of such rows, where R warns too, and the printed
/// result shows it.
#[test]
fn probabilities_at_0_or_1_are_warned_as_r_warns() {
    let path = root().join("tests/reference/r/binary.json");
    let json: Json = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let table = extreme_table();
    let glm = [glm_on("extreme_regressor.csv")];
    for case in json["extremes"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let link = case["link"].as_str().unwrap();
        let fit = fit_of(&table, "y ~ x + z", link).unwrap_or_else(|e| panic!("{name}: {e}"));
        for (j, theirs) in case["coefficients"].as_array().unwrap().iter().enumerate() {
            held(
                &glm,
                &format!("{name}: estimate of {}", fit.terms[j]),
                fit.estimates[j],
                number(theirs),
                1e-9,
            );
        }
        variance_held(
            &glm[0],
            &format!("{name}: vcov"),
            &fit.terms,
            &fit.vcov,
            &case["vcov"],
            1e-8,
        );
        held(
            &glm,
            &format!("{name}: log-likelihood"),
            fit.log_likelihood,
            number(&case["log_likelihood"]),
            1e-12,
        );
        assert!(case["r_warned"].as_bool().unwrap(), "{name}");
        let rows = case["numerically_0_or_1"].as_i64().unwrap();
        glm[0].same(
            &format!("{name}: the warning, with R's count of the rows at 0 or 1"),
            &fit.warnings,
            &vec![format!(
                "warning[W1008]: {rows} fitted probabilities are numerically 0 or 1"
            )],
        );
        glm_on("edge cases").edge(
            &format!(
                "y ~ x + z on extreme_regressor.csv, link: {link}: fitted probabilities numerically 0 or 1"
            ),
            &format!(
                "fitted, with W1008: {rows} fitted probabilities are numerically 0 or 1, where R warns too"
            ),
        );
    }
    // No warning where no probability is at the edge.
    let wages = zeff_datasets::table("wages").expect("the shipped wages");
    assert!(
        fit_of(&wages, "union ~ educ + exper + female", "logit")
            .unwrap()
            .warnings
            .is_empty()
    );
    let scripts = [
        "import(\"data/extreme_regressor.csv\").glm(y ~ x + z, family: binomial)\n",
        "import(\"data/extreme_regressor.csv\").where(x < 70 && x > -10).glm(y ~ x + z, family: binomial, link: probit)\n",
    ];
    let all = scripts
        .iter()
        .map(|s| format!("{s}---\n{}", printed(s)))
        .collect::<Vec<_>>()
        .join("\n====\n");
    insta::assert_snapshot!("glm_probabilities_at_the_edge", all);
}

/// The robust and the clustered variances (step 7b) against R's `sandwich` on the fit iterated
/// to its maximum (`binary.json`, `robust`): `se: robust` is `vcovHC(type = "HC1")`, `hc2` and
/// `hc3` its HC2 and HC3, and `cluster: worker` is `vcovCL(type = "HC1")`, CR1; on the
/// model of the classical reference and on the sample script's, with the industry, under each
/// link. The estimates do not depend on the kind of error.
#[test]
fn the_robust_and_clustered_variances_agree_with_r() {
    let path = root().join("tests/reference/r/binary.json");
    let json: Json = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let wages = zeff_datasets::table("wages").expect("the shipped wages");
    let glm = [glm_on("wages")];
    for case in json["robust"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let link = case["link"].as_str().unwrap();
        let formula = case["formula"].as_str().unwrap();
        // R writes a level beside its variable, `industryMining`; `glm` writes `industry=Mining`.
        let terms: Vec<String> = case["terms"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| match t.as_str().unwrap() {
                "(Intercept)" => "(intercept)".to_string(),
                t if t.starts_with("industry") => t.replacen("industry", "industry=", 1),
                t => t.to_string(),
            })
            .collect();
        for (kind, se, cluster) in [
            ("hc1", Some("robust"), None),
            ("hc2", Some("hc2"), None),
            ("hc3", Some("hc3"), None),
            ("cluster", None, Some("worker")),
        ] {
            let what = format!("{name} {kind}");
            // The rows of the reference are those complete in the cluster variable too.
            let with = With {
                se,
                cluster,
                ..With::default()
            };
            let fit = fit_under(&wages, formula, link, with, &Control::default())
                .unwrap_or_else(|e| panic!("{what}: {e}"));
            if cluster.is_none() {
                // `worker` has no missing value in the shipped wages, so the rows are the same.
                glm[0].same(
                    &format!("{what}: N"),
                    &(fit.n as i64),
                    &case["n"].as_i64().unwrap(),
                );
            }
            glm[0].same(&format!("{what}: the terms"), &fit.terms, &terms);
            for (j, theirs) in case["coefficients"].as_array().unwrap().iter().enumerate() {
                held(
                    &glm,
                    &format!("{what}: estimate of {}", fit.terms[j]),
                    fit.estimates[j],
                    number(theirs),
                    1e-9,
                );
            }
            variance_held(
                &glm[0],
                &format!("{what}: vcov"),
                &fit.terms,
                &fit.vcov,
                &case[kind],
                1e-8,
            );
            if kind == "cluster" {
                // What R's `vcovCL` gives a `glm` fit unless told, and Stata its `logit` and
                // `probit`, is the same matrix without the factor (N − 1)/(N − k).
                let (n, k) = (fit.n as f64, fit.estimates.len() as f64);
                let without: Vec<f64> = fit.vcov.iter().map(|v| v * (n - k) / (n - 1.0)).collect();
                variance_held(
                    &glm[0],
                    &format!("{what}, R's default: vcov"),
                    &fit.terms,
                    &without,
                    &case["cluster_default"],
                    1e-8,
                );
            }
        }
    }
}

/// The printed result under each kind of error, the sample script's clustered fit (section 10 of
/// `zeff_samples.zeff`), and what `se:` and `cluster:` refuse or warn of on a `glm` fit: `hc2`
/// with `cluster:`, `se: bootstrap`, a cluster variable that is not there, one cluster, and few
/// clusters (W1002).
#[test]
fn the_kinds_of_standard_error_printed() {
    let scripts = [
        "dataset(wages).glm(union ~ educ + exper + female, family: binomial, se: robust)\n",
        "dataset(wages).glm(union ~ educ + exper + female, family: binomial, link: probit, se: hc3)\n",
        "dataset(wages).glm(union ~ educ + exper + female, family: binomial, se: hc2, level: 0.9)\n",
        "let wages = dataset(wages)\nlet lg = wages.glm(union ~ educ + exper + female + industry, family: binomial, cluster: worker)\nlg\nlg.std_errors(female)\nlg.ci(female)\n",
        "dataset(wages).glm(union ~ educ + exper, family: binomial, se: hc2, cluster: worker)\n",
        "dataset(wages).glm(union ~ educ + exper, family: binomial, se: bootstrap)\n",
        "dataset(wages).glm(union ~ educ + exper, family: binomial, cluster: nobody)\n",
        "dataset(wages).add(one = 1).glm(union ~ educ + exper, family: binomial, cluster: one)\n",
        "dataset(wages).glm(union ~ educ + exper, family: binomial, cluster: industry)\n",
    ];
    let all = scripts
        .iter()
        .map(|s| format!("{s}---\n{}", printed(s)))
        .collect::<Vec<_>>()
        .join("\n====\n");
    insta::assert_snapshot!("glm_standard_errors", all);
}

/// Two variance matrices of the same order, entry by entry within `tolerance` of the product of
/// the two standard errors of the second.
fn variances_agree(ours: &[f64], theirs: &[f64], tolerance: f64, what: &str) {
    let k = (theirs.len() as f64).sqrt() as usize;
    assert_eq!(ours.len(), theirs.len(), "{what}");
    for i in 0..k {
        for j in 0..k {
            let scale = (theirs[i * k + i] * theirs[j * k + j]).sqrt();
            assert!(
                (ours[i * k + j] - theirs[i * k + j]).abs() <= tolerance * scale,
                "{what} [{i},{j}]: {} and {}",
                ours[i * k + j],
                theirs[i * k + j]
            );
        }
    }
}

/// The shipped wages with `copies`, 1, 2 or 3 by the row's place, as `binary.R` writes it.
fn wages_with_copies() -> Table {
    let wages = zeff_datasets::table("wages").expect("the shipped wages");
    let copies = (0..wages.rows()).map(|i| Some((i % 3 + 1) as f64));
    wages
        .with_column("copies", zeff_columns::Column::floats(copies).0)
        .unwrap()
}

/// Weights (step 7c) against R (`binary.json`, `weighted`). Sampling weights, `hours`: the
/// estimates, the weighted log-likelihood and the robust variance that is the default, with
/// `hc2`, `hc3` and `cluster: worker`, against R's weighted fit and its `sandwich`. Frequency
/// weights, `copies`: everything against R's fit on the rows written out that many times, the
/// count of observations and the classical variance among it.
#[test]
fn the_weighted_fits_agree_with_r() {
    let path = root().join("tests/reference/r/binary.json");
    let json: Json = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let wages = wages_with_copies();
    let glm = [glm_on("wages")];
    for case in json["weighted"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let link = case["link"].as_str().unwrap();
        let frequency = case["kind"].as_str().unwrap() == "frequency";
        let base = if frequency {
            With {
                weights: Some("copies"),
                weight_type: Some("frequency"),
                ..With::default()
            }
        } else {
            With {
                weights: Some("hours"),
                ..With::default()
            }
        };
        let mut kinds = vec![
            ("hc1", Some("robust"), None),
            ("hc2", Some("hc2"), None),
            ("hc3", Some("hc3"), None),
            ("cluster", None, Some("worker")),
        ];
        if frequency {
            kinds.push(("vcov", Some("classical"), None));
            // Left to itself a fit with frequency weights has classical errors.
            kinds.push(("vcov", None, None));
        } else {
            // Left to itself a fit with sampling weights has robust errors.
            kinds.push(("hc1", None, None));
        }
        for (kind, se, cluster) in kinds {
            let what = format!("{name} {kind} (se {se:?})");
            let with = With {
                se,
                cluster,
                ..base
            };
            let fit = fit_under(
                &wages,
                "union ~ educ + exper + female",
                link,
                with,
                &Control::default(),
            )
            .unwrap_or_else(|e| panic!("{what}: {e}"));
            glm[0].same(
                &format!("{what}: N"),
                &(fit.n as i64),
                &case["n"].as_i64().unwrap(),
            );
            for (j, theirs) in case["coefficients"].as_array().unwrap().iter().enumerate() {
                held(
                    &glm,
                    &format!("{what}: estimate of {}", fit.terms[j]),
                    fit.estimates[j],
                    number(theirs),
                    1e-9,
                );
            }
            held(
                &glm,
                &format!("{what}: log-likelihood"),
                fit.log_likelihood,
                number(&case["log_likelihood"]),
                1e-10,
            );
            variance_held(
                &glm[0],
                &format!("{what}: vcov"),
                &fit.terms,
                &fit.vcov,
                &case[kind],
                1e-8,
            );
            let likelihood = fit.likelihood.as_ref().unwrap();
            assert_eq!(likelihood.pseudo, !frequency, "{what}");
            if frequency {
                held(
                    &glm,
                    &format!("{what}: deviance"),
                    likelihood.deviance,
                    number(&case["deviance"]),
                    1e-10,
                );
                glm[0].same(
                    &format!("{what}: the degrees of freedom of the deviance, N less 4"),
                    &(likelihood.df_deviance as i64),
                    &(case["n"].as_i64().unwrap() - 4),
                );
            }
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 8, ..ProptestConfig::default() })]

    /// A frequency weight is a count of identical observations: the fit with weights of 0 to 3
    /// on 600 rows of wages is the fit on the rows written out that many times, a row of weight
    /// zero left out, in its estimates, its log-likelihood, its count of observations and its
    /// variance of every kind.
    #[test]
    fn frequency_weights_are_rows_written_out(
        copies in proptest::collection::vec(0usize..=3, 600),
        probit in any::<bool>(),
    ) {
        let wages = zeff_datasets::table("wages").expect("the shipped wages");
        // Every sixth row, so that the workers and the outcomes vary.
        let rows: Vec<usize> = (0..600).map(|i| i * 6).collect();
        let weighted = wages
            .take_rows(&rows)
            .with_column(
                "copies",
                zeff_columns::Column::floats(copies.iter().map(|&c| Some(c as f64))).0,
            )
            .unwrap();
        let written_out: Vec<usize> = rows
            .iter()
            .zip(&copies)
            .flat_map(|(&row, &c)| std::iter::repeat_n(row, c))
            .collect();
        let expanded = wages.take_rows(&written_out);
        let link = if probit { "probit" } else { "logit" };
        let text = "union ~ educ + exper + female";
        for (se, cluster) in [
            (None, None),
            (Some("robust"), None),
            (Some("hc3"), None),
            (None, Some("worker")),
        ] {
            let with = With { se, cluster, ..With::default() };
            let by_weight = fit_under(
                &weighted,
                text,
                link,
                With { weights: Some("copies"), weight_type: Some("frequency"), ..with },
                &Control::default(),
            );
            let by_rows = fit_under(&expanded, text, link, with, &Control::default());
            let (Ok(a), Ok(b)) = (&by_weight, &by_rows) else {
                // A sample this small may be refused (separation); then both are.
                prop_assert_eq!(by_weight.is_err(), by_rows.is_err());
                continue;
            };
            prop_assert_eq!(a.n, b.n);
            for j in 0..a.estimates.len() {
                let (x, y) = (a.estimates[j], b.estimates[j]);
                prop_assert!((x - y).abs() <= 1e-9 * y.abs().max(1e-3), "estimate {}: {} and {}", j, x, y);
            }
            prop_assert!((a.log_likelihood - b.log_likelihood).abs() <= 1e-10 * b.log_likelihood.abs());
            variances_agree(&a.vcov, &b.vcov, 1e-7, &format!("{link} {se:?} {cluster:?}"));
        }
    }
}

/// The printed result with weights of each kind, and what `weights:`, `weight_type:` and `fe:`
/// refuse, note or warn of on a `glm` fit: classical errors with sampling weights, analytic
/// weights, a frequency weight with a fraction, a negative weight, a weight variable that is not
/// there, `fe:`, rows of zero weight (a note), and extreme weights (W1003).
#[test]
fn the_weights_printed() {
    let scripts = [
        "dataset(wages).glm(union ~ educ + exper + female, family: binomial, weights: hours)\n",
        "dataset(wages).glm(union ~ educ + exper + female, family: binomial, link: probit, weights: hours, cluster: worker)\n",
        "dataset(wages).add(copies = 1 + female).glm(union ~ educ + exper, family: binomial, weights: copies, weight_type: frequency)\n",
        "dataset(wages).glm(union ~ educ + exper, family: binomial, weights: hours, se: classical)\n",
        "dataset(wages).glm(union ~ educ + exper, family: binomial, weights: hours, weight_type: analytic)\n",
        "dataset(wages).add(part = hours / 7).glm(union ~ educ + exper, family: binomial, weights: part, weight_type: frequency)\n",
        "dataset(wages).add(below = educ - 12).glm(union ~ exper, family: binomial, weights: below)\n",
        "dataset(wages).glm(union ~ educ + exper, family: binomial, weights: nobody)\n",
        "dataset(wages).glm(union ~ educ + exper, family: binomial, fe: industry)\n",
        "dataset(wages).add(some = female).glm(union ~ educ + exper, family: binomial, weights: some, weight_type: frequency)\n",
        "dataset(wages).add(few = 1 + 100000 * to(worker == 1, Int)).glm(union ~ educ + exper, family: binomial, weights: few)\n",
    ];
    let all = scripts
        .iter()
        .map(|s| format!("{s}---\n{}", printed(s)))
        .collect::<Vec<_>>()
        .join("\n====\n");
    insta::assert_snapshot!("glm_weights", all);
}

/// The shipped wages with the two columns of the nearly singular design of `binary.R`:
/// e2 = educ + 1e-5 exper and x2 = exper + 1e-4 female.
fn wages_nearly_singular() -> Table {
    let wages = zeff_datasets::table("wages").expect("the shipped wages");
    let numbers = |name: &str| -> Vec<Option<f64>> {
        let column = wages.column(name).unwrap();
        match column.as_floats() {
            Some(values) => values.collect(),
            None => column
                .as_ints()
                .expect("a numeric column")
                .map(|v| v.map(|i| i as f64))
                .collect(),
        }
    };
    let (educ, exper, female) = (numbers("educ"), numbers("exper"), numbers("female"));
    let e2 = educ
        .iter()
        .zip(&exper)
        .map(|(a, b)| Some((*a)? + 1e-5 * (*b)?));
    let x2 = exper
        .iter()
        .zip(&female)
        .map(|(a, b)| Some((*a)? + 1e-4 * (*b)?));
    wages
        .with_column("e2", zeff_columns::Column::floats(e2).0)
        .unwrap()
        .with_column("x2", zeff_columns::Column::floats(x2).0)
        .unwrap()
}

/// A nearly singular design (step 7d) is fitted, with warning W1001, where it was refused as
/// divergent. `educ`, `e2` and `x2` span what `educ`, `exper` and `female` span, so the exact
/// answer is known from the well-conditioned fit of the classical reference (`binary.json`,
/// `cases`): the same log-likelihood and deviance, the same intercept, and the estimates
/// c3 = 1e4 b3, c2 = 1e5 (b2 − c3) and c1 = b1 − c2, two of them near 5e7 and cancelling. With
/// a condition number of 7e10 the fit holds the log-likelihood within 1e-8 and those estimates
/// within 1e-3; R's own fit of this design (`near_singular`) holds them to three digits, and
/// not the same fourth digit on Linux as on macOS.
#[test]
fn a_nearly_singular_design_is_fitted_and_warned_of() {
    let path = root().join("tests/reference/r/binary.json");
    let json: Json = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let table = wages_nearly_singular();
    let glm = [glm_on("wages")];
    for case in json["near_singular"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let link = case["link"].as_str().unwrap();
        let plain = json["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"].as_str() == Some(&format!("wages_{link}")))
            .expect("the well-conditioned fit");
        let b: Vec<f64> = plain["coefficients"]
            .as_array()
            .unwrap()
            .iter()
            .map(number)
            .collect();
        let c3 = 1e4 * b[3];
        let c2 = 1e5 * (b[2] - c3);
        let exact = [b[0], b[1] - c2, c2, c3];
        let fit = fit_of(&table, "union ~ educ + e2 + x2", link)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        glm[0].same(
            &format!("{name}: N"),
            &(fit.n as i64),
            &plain["n"].as_i64().unwrap(),
        );
        let likelihood = fit.likelihood.as_ref().unwrap();
        assert!(likelihood.converged, "{name}");
        assert!(
            likelihood.iterations < 30,
            "{name}: {}",
            likelihood.iterations
        );
        held(
            &glm,
            &format!("{name}: log-likelihood"),
            fit.log_likelihood,
            number(&plain["log_likelihood"]),
            1e-8,
        );
        held(
            &glm,
            &format!("{name}: deviance"),
            likelihood.deviance,
            number(&plain["deviance"]),
            1e-8,
        );
        held(
            &glm,
            &format!("{name}: intercept"),
            fit.estimates[0],
            exact[0],
            1e-4,
        );
        // R's fit of the same design, written to the three digits R holds of it on every
        // machine, is held to the same answer, to say what the design allows a fit in double
        // precision; and the standard errors of the estimates that cancel are R's, to those
        // three digits.
        let theirs = case["coefficients"].as_array().unwrap().iter().map(number);
        let errors = case["std_errors"].as_array().unwrap().iter().map(number);
        for (j, (theirs, error)) in theirs.zip(errors).enumerate().skip(1) {
            // The estimates that cancel are held to a thousandth of the exact answer, which is
            // wider than the class of `glm` allows: a limit of the function, stated and
            // measured in the validation record, and no part of its largest deviation.
            glm[0].limit(
                &format!("{name}: estimate of {}", fit.terms[j]),
                fit.estimates[j],
                exact[j],
                1e-3,
                "a nearly singular design, of a condition number near 7e10",
            );
            close(theirs, exact[j], 5e-3, &format!("{name}, R's estimate {j}"));
            // Left out of the validation record: the file holds three digits of R's standard
            // errors, all that R's own solver keeps of them on every machine, so the difference
            // would measure R's fit and not the engine's.
            close(
                fit.std_errors[j],
                error,
                5e-3,
                &format!("{name} std error {j}"),
            );
        }
        assert_eq!(fit.warnings.len(), 1, "{name}: {:?}", fit.warnings);
        assert!(
            fit.warnings[0].starts_with(
                "warning[W1001]: near-singular regressors: the condition number of the scaled, weighted design is "
            ),
            "{name}: {:?}",
            fit.warnings
        );
        assert!(
            fit.condition_number > 1e10 && fit.condition_number < 1e12,
            "{name}"
        );
        glm_on("edge cases").edge(
            &format!(
                "union ~ educ + e2 + x2 on wages, link: {link}, with e2 = educ + 1e-5 exper and x2 = exper + 1e-4 female: a nearly singular design"
            ),
            "fitted, with W1001: near-singular regressors, and a condition number between 1e10 and 1e12",
        );
    }
    let script = "dataset(wages).add(e2 = educ + 1e-5 * exper, x2 = exper + 1e-4 * female).glm(union ~ educ + e2 + x2, family: binomial)\n";
    insta::assert_snapshot!(
        "glm_near_singular",
        format!("{script}---\n{}", printed(script))
    );
}

/// What the optimiser's two stops say: a regressor the weighted design cannot tell from the
/// others, and a log-likelihood that is not finite. Neither is called divergence.
#[test]
fn the_stops_of_the_optimiser_say_what_they_are() {
    use zeff_kernels::irls::Stop;
    let names = ["(intercept)", "educ", "e2"];
    let lost = zeff_glm::binary::stop_words(
        &Stop::RankLost {
            iteration: 4,
            column: 2,
        },
        |j| names[j].to_string(),
        "union",
    );
    let not_finite = zeff_glm::binary::stop_words(
        &Stop::NotFinite { iteration: 1 },
        |j| names[j].to_string(),
        "union",
    );
    insta::assert_snapshot!(
        "glm_stops",
        format!(
            "{}\n  {}\n  = help: {}\n\n{}\n  {}\n  = help: {}",
            lost.0, lost.1, lost.2, not_finite.0, not_finite.1, not_finite.2
        )
    );
}

/// A method of the result interface called on a value, as the interpreter calls it: the
/// receiver first, then the method's arguments in the order its parameters are declared.
fn method(
    body: fn(&mut CallContext<'_>, Args) -> Result<Value, Fail>,
    values: Vec<Option<Value>>,
) -> Value {
    method_with(body, values, Vec::new(), Vec::new()).unwrap_or_else(|e| panic!("{e}"))
}

/// A method called with the values after its named arguments (`test`'s restrictions) and its
/// definitions (`derive`'s), its refusal rendered as the user reads it.
fn method_with(
    body: fn(&mut CallContext<'_>, Args) -> Result<Value, Fail>,
    values: Vec<Option<Value>>,
    rest: Vec<Value>,
    definitions: Vec<(String, Value)>,
) -> Result<Value, String> {
    let mut output = String::new();
    let mut messages: Vec<Diagnostic> = Vec::new();
    let mut random = Randomness::default();
    let script = "m.method()\n";
    let mut sources = Sources::new();
    sources.add(Source::new("t.zeff", script));
    let mut ctx = CallContext {
        files: &NoFiles,
        script: "t.zeff",
        text: script,
        columns_used: Vec::new(),
        frame: None,
        group_rows: None,
        callee_span: Span::new(2, 8),
        arg_spans: vec![Some(Span::new(0, 1)), Some(Span::new(9, 9))],
        rest_spans: vec![Span::new(9, 9); rest.len()],
        definition_spans: vec![Span::new(9, 9); definitions.len()],
        output: &mut output,
        messages: &mut messages,
        random: &mut random,
        statement: 1,
        width: zeff_core::display::PAGE_WIDTH,
        shown: None,
        own_help: None,
    };
    let args = Args {
        values,
        rest,
        definitions,
    };
    body(&mut ctx, args).map_err(|e| e.render(&sources))
}

/// The values of a column a method gave, the `NA` of the rows the fit dropped left out.
fn present(value: Value) -> Vec<f64> {
    match value {
        Value::Column(column) => column.as_floats().unwrap().flatten().collect(),
        other => panic!("not a column: {other:?}"),
    }
}

/// The fit's own quantities (step 8a) against R (`binary.json`, `interface`), with each link,
/// unweighted and with `hours` as sampling weights: `fit_measures` against `logLik`, `AIC`,
/// `BIC`, the deviances and McFadden's R²; the four kinds of `residuals` at chosen rows and in
/// their sums of squares over every row, against `residuals.glm`; `fitted` as the outcome less
/// the response residual; and `predict` on new rows on both scales, against `predict.glm`.
#[test]
fn the_measures_the_residuals_and_the_predictions_agree_with_r() {
    use std::rc::Rc;
    use zeff_results::interface;
    let path = root().join("tests/reference/r/binary.json");
    let json: Json = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let wages = zeff_datasets::table("wages").expect("the shipped wages");
    let floats = |values: &[f64]| zeff_columns::Column::floats(values.iter().map(|v| Some(*v))).0;
    let new = Table::new(vec![
        ("educ".to_string(), floats(&[12.0, 16.0, 9.0])),
        ("exper".to_string(), floats(&[5.0, 20.0, 40.0])),
        ("female".to_string(), floats(&[0.0, 1.0, 1.0])),
    ])
    .unwrap();
    for case in json["interface"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let link = case["link"].as_str().unwrap();
        let weighted = case["weighted"].as_bool().unwrap();
        let with = With {
            weights: weighted.then_some("hours"),
            ..With::default()
        };
        let fit = fit_under(
            &wages,
            "union ~ educ + exper + female",
            link,
            with,
            &Control::default(),
        )
        .unwrap_or_else(|e| panic!("{name}: {e}"));
        glm_on("wages").same(
            &format!("{name}: N"),
            &(fit.n as i64),
            &case["n"].as_i64().unwrap(),
        );
        let outcome = fit.likelihood.as_ref().unwrap().outcome.clone();
        let fit = Value::Fit(Rc::new(fit));
        let rows: Vec<usize> = case["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r.as_u64().unwrap() as usize)
            .collect();
        for kind in ["response", "pearson", "deviance", "working"] {
            let ours = present(method(
                interface::residuals,
                vec![Some(fit.clone()), Some(Value::Word(kind.to_string()))],
            ));
            let residuals = method_and_glm("residuals", "wages");
            for (row, theirs) in rows.iter().zip(case["residuals"][kind].as_array().unwrap()) {
                held(
                    &residuals,
                    &format!("{name}: {kind} residual of row {row}"),
                    ours[*row],
                    number(theirs),
                    1e-9,
                );
            }
            let squares: f64 = zeff_kernels::sum(&ours.iter().map(|v| v * v).collect::<Vec<_>>());
            held(
                &residuals,
                &format!("{name}: the sum of the squares of the {kind} residuals"),
                squares,
                number(&case["sums_of_squares"][kind]),
                1e-9,
            );
        }
        // Left to itself, `residuals` is the response residual, and with `fitted` gives back the
        // outcome.
        let response = present(method(interface::residuals, vec![Some(fit.clone()), None]));
        let fitted = present(method(interface::fitted, vec![Some(fit.clone())]));
        for ((r, f), y) in response.iter().zip(&fitted).zip(&outcome) {
            assert!((r + f - y).abs() <= 1e-15, "{name}: {r} + {f} is not {y}");
        }
        let frame = Value::Frame(Frame::new(new.clone()));
        for (scale, key) in [
            (None, "predict_response"),
            (Some("response"), "predict_response"),
            (Some("link"), "predict_link"),
        ] {
            let ours = present(method(
                interface::predict,
                vec![
                    Some(fit.clone()),
                    Some(frame.clone()),
                    scale.map(|word| Value::Word(word.to_string())),
                ],
            ));
            let predictions = method_and_glm("predict", "wages");
            for (row, (ours, theirs)) in ours.iter().zip(case[key].as_array().unwrap()).enumerate()
            {
                held(
                    &predictions,
                    &format!("{name}: {key} (type {scale:?}) of new row {row}"),
                    *ours,
                    number(theirs),
                    1e-9,
                );
            }
        }
        if weighted {
            continue;
        }
        let Value::Record(fields) = method(interface::fit_measures, vec![Some(fit.clone())]) else {
            panic!("{name}: not a record");
        };
        let field = |wanted: &str| match fields.iter().find(|(key, _)| key == wanted) {
            Some((_, Value::Float(v))) => Some(*v),
            Some((_, Value::Na)) => None,
            other => panic!("{name}: {wanted} is {other:?}"),
        };
        for (ours, theirs, tolerance) in [
            ("log_likelihood", "log_likelihood", 1e-12),
            ("aic", "aic", 1e-12),
            ("bic", "bic", 1e-12),
            ("deviance", "deviance", 1e-12),
            ("null_deviance", "null_deviance", 1e-12),
            ("r_squared_mcfadden", "mcfadden", 1e-9),
        ] {
            held(
                &method_and_glm("fit_measures", "wages"),
                &format!("{name}: {ours}"),
                field(ours).unwrap(),
                number(&case[theirs]),
                tolerance,
            );
        }
        // The measures are the model's own: a `glm` fit has no R² of least squares.
        assert!(
            fields
                .iter()
                .all(|(key, _)| key != "r_squared" && key != "adjusted"),
            "{name}"
        );
    }
}

/// The printed forms of the fit's own quantities on a `glm` fit, and of what they give a
/// regression: `fit_measures` with the measures each model has (a field of the other's is
/// refused when the script is checked), `predict` on both scales, and `type:` of `residuals`
/// refused on a least-squares fit.
#[test]
fn the_measures_the_residuals_and_the_predictions_printed() {
    let scripts = [
        "let m = dataset(wages).glm(union ~ educ + exper + female, family: binomial)\nm.fit_measures()\nm.fit_measures().r_squared_mcfadden\n",
        "let m = dataset(wages).glm(union ~ educ + exper + female, family: binomial)\nm.fit_measures().r_squared\n",
        "let m = dataset(wages).reg(log(wage) ~ educ + exper)\nm.fit_measures().deviance\n",
        "let wages = dataset(wages)\nlet m = wages.glm(union ~ educ + exper + female, family: binomial)\nwages.add(response = m.residuals(), pearson = m.residuals(type: pearson), deviance = m.residuals(type: deviance), working = m.residuals(type: working), fitted = m.fitted()).summary([response, pearson, deviance, working, fitted])\n",
        "let m = dataset(wages).glm(union ~ educ + exper + female, family: binomial, link: probit)\nlet new = frame(educ = [12, 16], exper = [5, 20], female = [0, 1])\nnew.add(p = m.predict(newdata: new), score = m.predict(newdata: new, type: link))\n",
        "let m = dataset(wages).reg(log(wage) ~ educ + exper)\nm.fit_measures()\nm.predict(newdata: frame(educ = [12], exper = [5]), type: link)\nm.residuals(type: deviance)\n",
    ];
    let all = scripts
        .iter()
        .map(|s| format!("{s}---\n{}", printed(s)))
        .collect::<Vec<_>>()
        .join("\n====\n");
    insta::assert_snapshot!("glm_own_quantities", all);
}

/// A term of the fit, a number, and an operation on two expressions over the terms, as the
/// checker lowers a restriction or a definition.
fn term(name: &str) -> ColumnExpr {
    ColumnExpr::Var(name.to_string())
}

fn constant(x: f64) -> ColumnExpr {
    ColumnExpr::Float(x)
}

fn op(op: Op, lhs: ColumnExpr, rhs: ColumnExpr) -> ColumnExpr {
    ColumnExpr::Binary {
        op,
        lhs: Box::new(lhs),
        rhs: Box::new(rhs),
    }
}

fn function(name: &str, arg: ColumnExpr) -> ColumnExpr {
    ColumnExpr::Call {
        package: "core".to_string(),
        name: name.to_string(),
        args: vec![Some(arg)],
        rest: Vec::new(),
        lifted: false,
        returns: "Float".to_string(),
    }
}

fn expression(expr: ColumnExpr, text: &str) -> Value {
    Value::TermExpr {
        expr,
        text: text.to_string(),
    }
}

/// The restrictions of the reference by name.
fn restrictions(name: &str) -> Vec<Value> {
    let female = || expression(op(Op::Eq, term("female"), constant(0.0)), "female == 0");
    let educ_exper = || expression(op(Op::Eq, term("educ"), term("exper")), "educ == exper");
    match name {
        "female" => vec![female()],
        "educ_exper" => vec![educ_exper()],
        "joint" => vec![educ_exper(), female()],
        "constant" => vec![expression(
            op(
                Op::Eq,
                op(Op::Add, term("educ"), term("exper")),
                constant(0.03),
            ),
            "educ + exper == 0.03",
        )],
        other => panic!("no restriction `{other}` in the test"),
    }
}

/// The definitions of the reference by name.
fn definition(name: &str) -> ColumnExpr {
    match name {
        "ratio" => op(Op::Div, term("educ"), term("exper")),
        "odds" => function("exp", term("female")),
        "turn" => op(
            Op::Sub,
            function(
                "log",
                op(
                    Op::Add,
                    op(Op::Pow, term("exper"), constant(2.0)),
                    constant(1.0),
                ),
            ),
            op(Op::Mul, term("educ"), term("female")),
        ),
        other => panic!("no definition `{other}` in the test"),
    }
}

/// Inference on a `glm` fit (step 8b) against R (`binary.json`, `inference`), on the sample
/// script's model with each link: `test` is the Wald chi-squared of `car::linearHypothesis`,
/// under the classical variance and under the one clustered by worker; `compare` is the
/// likelihood-ratio test of `anova(test = "LRT")`, either fit the receiver; `derive` is the
/// delta method of `car::deltaMethod`, with intervals of the normal distribution.
#[test]
fn the_tests_the_comparison_and_the_combinations_agree_with_r() {
    use std::rc::Rc;
    use zeff_results::inference;
    let path = root().join("tests/reference/r/binary.json");
    let json: Json = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let wages = zeff_datasets::table("wages").expect("the shipped wages");
    let result = |value: Value| match value {
        Value::TestResult(t) => t,
        other => panic!("not a test's result: {other:?}"),
    };
    for case in json["inference"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let link = case["link"].as_str().unwrap();
        let big_text = "union ~ educ + exper + female + industry";
        let fit_big = |with: With<'_>| {
            Rc::new(
                fit_under(&wages, big_text, link, with, &Control::default())
                    .unwrap_or_else(|e| panic!("{name}: {e}")),
            )
        };
        let big = fit_big(With::default());
        let clustered = fit_big(With {
            cluster: Some("worker"),
            ..With::default()
        });
        let small = Rc::new(fit_of(&wages, "union ~ educ + exper", link).unwrap());
        for (key, fit) in [("wald", &big), ("wald_clustered", &clustered)] {
            for wald in case[key].as_array().unwrap() {
                let which = wald["name"].as_str().unwrap();
                let what = format!("{name} {key} {which}");
                let t = result(
                    method_with(
                        inference::test,
                        vec![Some(Value::Fit(Rc::clone(fit)))],
                        restrictions(which),
                        Vec::new(),
                    )
                    .unwrap_or_else(|e| panic!("{what}: {e}")),
                );
                assert_eq!(t.statistic.name, "chi2", "{what}");
                let tests = method_and_glm("test", "wages");
                for record in &tests {
                    record.same(
                        &format!("{what}: df"),
                        &t.statistic.df,
                        &vec![wald["df"].as_f64().unwrap()],
                    );
                }
                held(
                    &tests,
                    &format!("{what}: chi2"),
                    t.statistic.value,
                    number(&wald["chi2"]),
                    1e-8,
                );
                held(
                    &tests,
                    &format!("{what}: p"),
                    t.p_value,
                    number(&wald["p"]),
                    1e-7,
                );
            }
        }
        let lrt = &case["likelihood_ratio"];
        for (order, receiver, other) in [
            ("the larger fit the receiver", &big, &small),
            ("the smaller fit the receiver", &small, &big),
        ] {
            let t = result(method(
                inference::compare,
                vec![
                    Some(Value::Fit(Rc::clone(receiver))),
                    Some(Value::Fit(Rc::clone(other))),
                ],
            ));
            assert_eq!(t.statistic.name, "chi2", "{name}");
            let comparisons = method_and_glm("compare", "wages");
            for record in &comparisons {
                record.same(
                    &format!("{name}, {order}: LR df"),
                    &t.statistic.df,
                    &vec![lrt["df"].as_f64().unwrap()],
                );
            }
            held(
                &comparisons,
                &format!("{name}, {order}: LR chi2"),
                t.statistic.value,
                number(&lrt["chi2"]),
                1e-9,
            );
            // A p-value of 1e-200 keeps its relative accuracy in the far tail.
            held(
                &comparisons,
                &format!("{name}, {order}: LR p"),
                t.p_value,
                number(&lrt["p"]),
                1e-6,
            );
        }
        for delta in case["delta"].as_array().unwrap() {
            let which = delta["name"].as_str().unwrap();
            let what = format!("{name} derive {which}");
            let (value, se) = inference::delta(&big, &definition(which))
                .unwrap_or_else(|_| panic!("{what}: not differentiated"));
            // The delta method is the kernel of `derive`: the comparison is entered under it.
            let derived = method_and_glm("derive", "wages");
            held(
                &derived,
                &format!("{what}: estimate"),
                value,
                number(&delta["estimate"]),
                1e-9,
            );
            held(
                &derived,
                &format!("{what}: std error"),
                se,
                number(&delta["std_error"]),
                1e-8,
            );
            // The interval `derive` prints is the normal one, as car's is.
            let half = 1.959_963_984_540_054 * se;
            held(
                &derived,
                &format!("{what}: lower"),
                value - half,
                number(&delta["lower"]),
                1e-7,
            );
            held(
                &derived,
                &format!("{what}: upper"),
                value + half,
                number(&delta["upper"]),
                1e-7,
            );
        }
        // What the likelihood-ratio test refuses: a clustered fit, and a regression beside a
        // `glm` fit.
        let refused = method_with(
            inference::compare,
            vec![
                Some(Value::Fit(Rc::clone(&clustered))),
                Some(Value::Fit(Rc::clone(&small))),
            ],
            Vec::new(),
            Vec::new(),
        )
        .expect_err("a clustered fit has no likelihood-ratio test");
        assert!(
            refused.contains(
                "error[Z0416]: the likelihood-ratio test needs model-based standard errors"
            ),
            "{refused}"
        );
        zeff_validation::check("compare", BINARY, "edge cases").edge(
            &format!(
                "a fit of {big_text} on wages, link: {link}, clustered by worker, compared with a smaller fit"
            ),
            "refused, Z0416: the likelihood-ratio test needs model-based standard errors",
        );
    }
}

/// The printed forms of inference on a `glm` fit: the lines of section 10 of the sample script
/// (the Wald test with clustered errors, the likelihood-ratio test on the same rows), a joint
/// test, `derive`'s z table, and what `compare` refuses: a clustered fit, sampling weights,
/// another link, other rows, the same terms, a regression beside a `glm` fit.
#[test]
fn the_tests_the_comparison_and_the_combinations_printed() {
    let fits = "let wages = dataset(wages)\nlet lg = wages.glm(union ~ educ + exper + female + industry, family: binomial, cluster: worker)\nlet lr1 = wages.glm(union ~ educ + exper + female + industry, family: binomial)\nlet lr0 = wages.glm(union ~ educ + exper, family: binomial)\n";
    let lines = [
        "lg.test(female == 0)\n",
        "lr1.compare(lr0)\n",
        "lr0.compare(lr1).p_values()\n",
        "lr1.test(educ == exper, female == 0)\n",
        "lr1.derive(ratio = educ / exper, odds = exp(female))\n",
        "lg.compare(lr0)\n",
        "wages.glm(union ~ educ + exper + female, family: binomial, weights: hours).compare(wages.glm(union ~ educ + exper, family: binomial, weights: hours))\n",
        "wages.glm(union ~ educ + exper + female, family: binomial, link: probit).compare(lr0)\n",
        "wages.where(year > 2016).glm(union ~ educ + exper + female, family: binomial).compare(lr0)\n",
        "lr0.compare(wages.glm(union ~ exper + educ, family: binomial))\n",
        "lr0.compare(wages.reg(union ~ educ + exper + female))\n",
        "lr1.test(educ == 0, 2 * educ == 0)\n",
    ];
    let all = lines
        .iter()
        .map(|line| format!("{line}---\n{}", printed(&format!("{fits}{line}"))))
        .collect::<Vec<_>>()
        .join("\n====\n");
    insta::assert_snapshot!("glm_inference", all);
}

/// The tables and plots of a `glm` fit (step 8c): `report` of the sample script's two fits, of
/// a regression beside a `glm` fit with the criteria, and of a fit that carries a warning
/// (W1008, in the footer under its column's number); `summary` with its options (the BIC added;
/// `standardized:` refused); `design`; `coef_plot`; and a report exported.
#[test]
fn the_tables_and_plots_of_a_glm_fit() {
    let fits = "let wages = dataset(wages)\nlet lg = wages.glm(union ~ educ + exper + female, family: binomial, cluster: worker)\nlet pr = wages.glm(union ~ educ + exper + female, family: binomial, link: probit, cluster: worker)\nlet m = wages.reg(union ~ educ + exper + female)\n";
    let lines = [
        "report([lg, pr])\n",
        "report([lg, m], stats: [n_obs, r_squared, aic, bic], stars: false)\n",
        "let edge = import(\"data/extreme_regressor.csv\").glm(y ~ x + z, family: binomial)\nreport([edge, edge], digits: 2)\n",
        "lg.summary(fit_measures: true)\n",
        "lg.summary(standardized: true)\n",
        "lg.design().head(3)\n",
        "wages.glm(union ~ educ + industry, family: binomial, weights: hours).design().summary()\n",
        "lg.coef_plot()\n",
        "report([lg, pr]).export(\"output/table_union.tex\")\n",
    ];
    let all = lines
        .iter()
        .map(|line| format!("{line}---\n{}", printed(&format!("{fits}{line}"))))
        .collect::<Vec<_>>()
        .join("\n====\n");
    insta::assert_snapshot!("glm_tables_and_plots", all);
}

/// A file of numbers with a header as a table of Float variables.
fn numbers_table(path: std::path::PathBuf) -> Table {
    let text = std::fs::read_to_string(path).unwrap();
    let mut lines = text.lines();
    let names: Vec<String> = lines
        .next()
        .unwrap()
        .split(',')
        .map(str::to_string)
        .collect();
    let mut columns: Vec<Vec<Option<f64>>> = vec![Vec::new(); names.len()];
    for line in lines {
        for (slot, field) in columns.iter_mut().zip(line.split(',')) {
            slot.push(field.parse().ok());
        }
    }
    Table::new(
        names
            .into_iter()
            .zip(columns)
            .map(|(name, values)| (name, zeff_columns::Column::floats(values).0))
            .collect(),
    )
    .unwrap()
}

/// The Wooldridge textbook data the testing handbook names for binary-outcome tests (section
/// 1.2): `mroz`, example 17.1 of *Introductory Econometrics*, the labour-force participation of
/// 753 married women. The logit and the probit agree with R (`binary.json`, `textbook`), and
/// with the figures the book prints: log-likelihoods of −401.77 and −401.30, and the logit
/// coefficients of its table 17.1.
#[test]
fn the_textbook_example_agrees_with_r_and_with_the_book() {
    let path = root().join("tests/reference/r/binary.json");
    let json: Json = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mroz = numbers_table(root().join("tests/reference/data/mroz.csv"));
    let text = "inlf ~ nwifeinc + educ + exper + expersq + age + kidslt6 + kidsge6";
    let glm = [glm_on("mroz")];
    for case in json["textbook"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let link = case["link"].as_str().unwrap();
        let fit = fit_of(&mroz, text, link).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(fit.n, 753, "{name}");
        glm[0].same(
            &format!("{name}: N"),
            &(fit.n as i64),
            &case["n"].as_i64().unwrap(),
        );
        for (j, theirs) in case["coefficients"].as_array().unwrap().iter().enumerate() {
            held(
                &glm,
                &format!("{name}: estimate of {}", fit.terms[j]),
                fit.estimates[j],
                number(theirs),
                1e-9,
            );
        }
        variance_held(
            &glm[0],
            &format!("{name}: vcov"),
            &fit.terms,
            &fit.vcov,
            &case["vcov"],
            1e-8,
        );
        held(
            &glm,
            &format!("{name}: log-likelihood"),
            fit.log_likelihood,
            number(&case["log_likelihood"]),
            1e-12,
        );
        // The book, to the digits it prints.
        let printed = if link == "logit" { -401.77 } else { -401.30 };
        assert!(
            (fit.log_likelihood - printed).abs() < 0.005,
            "{name}: {}",
            fit.log_likelihood
        );
        if link == "logit" {
            // Table 17.1: the constant, nwifeinc, educ, exper, expersq, age, kidslt6, kidsge6.
            let book = [0.425, -0.021, 0.221, 0.206, -0.0032, -0.088, -1.443, 0.060];
            let digits = [3, 3, 3, 3, 4, 3, 3, 3];
            for ((ours, theirs), d) in fit.estimates.iter().zip(book).zip(digits) {
                let half = 0.5 * 10f64.powi(-d);
                assert!(
                    (ours - theirs).abs() <= half + 1e-12,
                    "{name}: {ours} against the book's {theirs}"
                );
            }
        }
    }
}

// ----- places no test reached (release 0.9.0, step 42c2) -----

/// The frame of the tests below: eight rows whose outcome overlaps in `a`, a counter `s`, a
/// regressor too small and one too large to be scaled, and a copy of `a` doubled.
const SMALL: &str = "let d = frame(y = [0, 0, 0, 1, 1, 1, 0, 1], a = [1.0, 2, 3, 4, 5, 6, 3.5, 3.2], s = [1, 2, 3, 4, 5, 6, 7, 8], tiny = [1e-170, 2e-170, 3e-170, 1e-170, 5e-170, 2e-170, 1e-170, 4e-170], big = [1e160, 2e160, 3e160, 1e160, 5e160, 2e160, 1e160, 4e160]).add(twice = 2 * a)\n";

/// What the coverage report of the release's code showed that no test printed (the weekly run
/// of 24 November 2026): two regressors that each separate the outcome, and three that do so
/// together; a regressor too small and one too large to be scaled, each dropped with its note;
/// a term written twice, in the same words and in others; `confusion` and `curve` after a fit
/// with a term omitted as collinear, whose coefficient counts as nought; new rows of which
/// some are left out for `NA`, counted in the line under the title; new rows with one outcome
/// only; and the curve of a model with a constant alone, which has one point.
#[test]
fn the_forms_the_coverage_report_showed_unprinted() {
    let scripts = [
        "frame(y = [0, 0, 0, 1, 1, 1], a = [1.0, 2, 3, 4, 5, 6], b = [1.0, 1, 2, 5, 6, 6]).glm(y ~ a + b, family: binomial)\n".to_string(),
        format!("{SMALL}d.glm(y ~ a + s + a:s + s:a, family: binomial)\n"),
        format!("{SMALL}d.glm(y ~ a + tiny, family: binomial)\n"),
        format!("{SMALL}d.glm(y ~ a + big, family: binomial)\n"),
        format!("{SMALL}d.glm(y ~ a + a, family: binomial)\n"),
        format!("{SMALL}d.glm(y ~ a - 1, family: binomial)\n"),
        format!(
            "{SMALL}let fresh = frame(y = [0, 1, 1, 0, 1], a = [2.0, NA, 5, 3.4, 4.1], s = [3, 1, 4, NA, 5]).add(twice = 2 * a)\nlet m = d.glm(y ~ a + s + twice, family: binomial)\nm.confusion()\nm.confusion(newdata: fresh)\nm.curve(type: roc, newdata: fresh)\nm.confusion(newdata: fresh.where(y == 1))\nm.curve(type: roc, newdata: fresh.where(y == 1))\n"
        ),
        format!("{SMALL}d.glm(y ~ 1, family: binomial).curve(type: roc)\n"),
    ];
    let all = scripts
        .iter()
        .map(|s| format!("{s}---\n{}", printed(s)))
        .collect::<Vec<_>>()
        .join("\n====\n");
    insta::assert_snapshot!("glm_untested_places", all);
}

/// A model without a constant against R 4.6.0 (`glm(y ~ a - 1, family = binomial)` on the same
/// eight rows): the estimate and its standard error, the log-likelihood and the deviance, and
/// the null deviance, which is that of a linear predictor of nought and has all eight degrees
/// of freedom. The figures are R's to the seven digits printed, but for the last digit of the
/// standard error: R's `glm` stops by default once the deviance moves by less than 1e-8 of
/// itself and gives 0.2010695137; asked to go on (`epsilon = 1e-14`) it gives 0.2010695633,
/// which is the figure here.
#[test]
fn a_model_without_a_constant_agrees_with_r() {
    let script = format!(
        "{SMALL}let m = d.glm(y ~ a - 1, family: binomial)\nprint(m.coef())\nprint(m.std_errors())\nprint(m.fit_measures())\n"
    );
    let out = printed(&script);
    for wanted in [
        "a => 0.1604895",
        "a => 0.2010696",
        "log_likelihood: -5.204092",
        "deviance: 10.40818",
        "null_deviance: 11.09035",
    ] {
        assert!(out.contains(wanted), "wanted `{wanted}` in\n{out}");
    }
    let table = printed(&format!("{SMALL}d.glm(y ~ a - 1, family: binomial)\n"));
    assert!(
        table.contains("deviance 10.41 on 7 df, null deviance 11.09 on 8 df"),
        "{table}"
    );
    glm_on("edge cases").edge(
        "y ~ a - 1 on eight rows: a model without a constant",
        "fitted; the null deviance is that of a linear predictor of nought, on all 8 degrees of freedom",
    );
}

// ----- what the mutation run on the release's code left (release 0.9.0, step 42c4) -----

/// The two matrices a fit keeps for the functions that read them, the information XᵀWX and
/// its inverse, in the units of the regressors: the inverse is the classical variance of the
/// estimates, and the two multiply to the identity. No function of this release reads them
/// of a `glm` fit (`vif` is `reg`'s), so no test had looked at them.
#[test]
fn the_information_a_fit_keeps_and_its_inverse() {
    let wages = zeff_datasets::table("wages").expect("the shipped wages");
    for link in ["logit", "probit"] {
        let fit = fit_of(&wages, "union ~ educ + exper + female", link).unwrap();
        let k = fit.terms.len();
        assert_eq!(k, 4);
        assert_eq!((fit.gram.len(), fit.inverse_gram.len()), (k * k, k * k));
        for i in 0..k {
            for j in 0..k {
                let kept = fit.inverse_gram[i * k + j];
                let variance = fit.vcov[i * k + j];
                assert!(
                    (kept - variance).abs() <= 1e-9 * variance.abs(),
                    "{link}, ({i}, {j}): {kept:e} against the variance {variance:e}"
                );
                let product: f64 = (0..k)
                    .map(|l| fit.gram[i * k + l] * fit.inverse_gram[l * k + j])
                    .sum();
                let wanted = if i == j { 1.0 } else { 0.0 };
                assert!(
                    (product - wanted).abs() < 1e-8,
                    "{link}, ({i}, {j}): {product}"
                );
            }
        }
        // The information of the constant is the sum of the rows' weights: p(1 − p) for the
        // logit, at most a quarter, and φ²/(p(1 − p)) for the probit, at most 2/π.
        let most = if link == "logit" {
            0.25
        } else {
            std::f64::consts::FRAC_2_PI
        };
        assert!(fit.gram[0] > 0.0 && fit.gram[0] < most * fit.n as f64);
    }
}

/// Two fits are compared on the same rows with the same weights: each alone is refused, rows
/// that differ under no weights and weights that differ on the same rows. And "the same rows"
/// is the same data: as many rows of another part of the frame, or another outcome on the
/// same rows, are refused too (step 42c4b7: until then both were compared, with a statistic of
/// nought).
#[test]
fn compare_refuses_other_rows_and_other_weights_each_alone() {
    const A: &str =
        "let w = dataset(wages)\nlet a = w.glm(union ~ educ + exper, family: binomial)\n";
    let other_rows = printed(&format!(
        "{A}a.compare(w.glm(union ~ educ + exper + wage, family: binomial))\n"
    ));
    assert!(
        other_rows.contains("error[Z0416]: `compare` needs two fits on the same rows with the same weights, but these used 18,390 and 18,179 rows"),
        "{other_rows}"
    );
    let compare = zeff_validation::check("compare", BINARY, "edge cases");
    compare.edge(
        "two fits of union on wages, the second with a regressor missing in some rows",
        "refused, Z0416: `compare` needs two fits on the same rows with the same weights; the two counts of rows are given",
    );
    let other_weights = printed(&format!(
        "{A}a.compare(w.glm(union ~ educ + exper + female, family: binomial, weights: age, weight_type: frequency))\n"
    ));
    assert!(
        other_weights.contains("error[Z0416]: `compare` needs two fits with the same weights, but these are on the same rows with different weights: none and `age` (frequency)"),
        "{other_weights}"
    );
    assert!(
        other_weights.contains("fitted with other weights"),
        "{other_weights}"
    );
    compare.edge(
        "two fits on the same rows of wages, one without weights and one with frequency weights",
        "refused, Z0416: `compare` needs two fits with the same weights; the two weights are named",
    );
    // As many rows, and not the same ones: the first half of the frame against the second.
    // And the same rows with another outcome.
    const HALVES: &str = "let w = dataset(wages).where(!is_missing(exper)).head(18000)\nlet h1 = w.head(9000)\nlet h2 = w.tail(9000)\nlet a = h1.glm(union ~ educ, family: binomial)\n";
    let other_half = printed(&format!(
        "{HALVES}a.compare(h2.glm(union ~ educ + exper, family: binomial))\n"
    ));
    assert!(
        other_half.contains("error[Z0416]: `compare` needs two fits on the same rows, but these were fitted to other data: `union` is not the same in the two from row "),
        "{other_half}"
    );
    compare.edge(
        "two fits on as many rows of wages, the first 9,000 and the last 9,000",
        "refused, Z0416: `compare` needs two fits on the same rows, but these were fitted to other data",
    );
    let other_outcome = printed(&format!(
        "{HALVES}a.compare(h1.glm(female ~ educ + exper, family: binomial))\n"
    ));
    assert!(
        other_outcome.contains("error[Z0416]: `compare` needs two fits of one outcome, but these are of `union` and of `female`"),
        "{other_outcome}"
    );
    compare.edge(
        "two fits on the same rows of wages, of union and of female",
        "refused, Z0416: `compare` needs two fits of one outcome; the two outcomes are named",
    );
    // The same rows of a frame that gained a variable are the same rows.
    let wider = printed(&format!(
        "{HALVES}a.compare(h1.add(twice = exper * 2).glm(union ~ educ + twice, family: binomial))\n"
    ));
    assert!(wider.contains("chi2(1) = "), "{wider}");
    assert!(!wider.contains("error["), "{wider}");
    compare.edge(
        "two fits on the same rows of wages, the second on the frame with a variable added",
        "compared: the same rows of a frame that gained a variable are the same rows",
    );
    // The same rows and no weights: compared.
    let compared = printed(&format!(
        "{A}a.compare(w.glm(union ~ educ + exper + female, family: binomial))\n"
    ));
    assert!(!compared.contains("error["), "{compared}");
}

// ----- what the mutation run on the release's code left in `glm` (release 0.9.0, step 42c4b5) -----

/// A model in other units is the same model: with schooling in hundred-millionths of a year
/// and experience in millions of years no regressor is dropped, and the fit's measures are
/// those of the model in years. The columns are brought to unit norm before the rule for
/// collinear regressors is applied, so the rule does not see the units.
#[test]
fn a_model_in_other_units_is_the_same_model() {
    let plain = printed(
        "let w = dataset(wages)\nprint(w.glm(union ~ educ + exper, family: binomial).fit_measures())\n",
    );
    assert!(plain.starts_with("log_likelihood: "), "{plain}");
    let other = printed(
        "let w = dataset(wages).add(educ_big = educ * 1e8, exper_small = exper * 1e-6)\nlet m = w.glm(union ~ educ_big + exper_small, family: binomial)\nprint(m.fit_measures())\nm\n",
    );
    assert!(other.starts_with(&plain), "{other}\nagainst\n{plain}");
    for word in ["omitted", "collinear", "too large", "too small"] {
        assert!(!other.contains(word), "{other}");
    }
    glm_on("edge cases").edge(
        "union ~ educ_big + exper_small on wages, with educ_big = educ * 1e8 and exper_small = exper * 1e-6",
        "fitted with no regressor dropped; the fit's measures are those of the model in years",
    );
}

/// The change of the log-likelihood that the refusal of a fit that has not converged gives
/// is that of its last iteration: with four iterations, the fifth value of the history less
/// the fourth (with two, the only test until now, the last but one is also the middle one).
#[test]
fn the_change_said_of_a_fit_that_has_not_converged_is_the_last() {
    let wages = zeff_datasets::table("wages").expect("the shipped wages");
    let said = |iterations: usize| {
        let control = Control {
            max_iterations: iterations,
            ..Control::default()
        };
        let message = fit_with(&wages, "union ~ educ + exper + female", "logit", &control)
            .expect_err("too few iterations to converge");
        let found = message
            .split("The log-likelihood still changed by ")
            .nth(1)
            .unwrap_or_else(|| panic!("{message}"));
        found
            .split(' ')
            .next()
            .unwrap()
            .trim_end_matches(|c: char| !c.is_ascii_digit())
            .to_string()
    };
    // The changes shrink from one iteration to the next: each is printed, and none is the
    // one before it.
    let (two, three, four) = (said(2), said(3), said(4));
    let number = |text: &str| text.parse::<f64>().unwrap_or_else(|_| panic!("{text}"));
    assert!(number(&two) > number(&three), "{two} and {three}");
    assert!(number(&three) > number(&four), "{three} and {four}");
    assert!(number(&four) > 0.0, "{four}");
}

/// `cutoff:` is strictly inside (0, 1): 1 is refused as 0 is. New rows of which none is left
/// out are counted without a word on rows left out.
#[test]
fn a_cutoff_of_one_is_refused_and_new_rows_all_used_are_counted_plainly() {
    const M: &str =
        "let wages = dataset(wages)\nlet m = wages.glm(union ~ educ, family: binomial)\n";
    for cutoff in ["1", "1.0", "0"] {
        let out = printed(&format!("{M}m.confusion(cutoff: {cutoff})\n"));
        assert!(
            out.contains("error[Z0401]: `cutoff:` is a probability strictly between 0 and 1"),
            "{cutoff}: {out}"
        );
        zeff_validation::check("confusion", BINARY, "edge cases").edge(
            &format!(
                "dataset(wages).glm(union ~ educ, family: binomial).confusion(cutoff: {cutoff})"
            ),
            "refused, Z0401: `cutoff:` is a probability strictly between 0 and 1",
        );
    }
    let out = printed(&format!(
        "{M}m.confusion(newdata: wages.where(year == 2019))\nm.curve(type: roc, newdata: wages.where(year == 2019))\n"
    ));
    assert_eq!(
        out.matches(" among the rows of `newdata`\n").count(),
        2,
        "{out}"
    );
    assert!(!out.contains("left out"), "{out}");
}
