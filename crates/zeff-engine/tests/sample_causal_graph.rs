//! The sample project `samples/causal_graph` (release 0.10.0, step 48) against R: every figure
//! it prints, read in full from the same calls and held to `tests/reference/r/causal_graph.json`,
//! which R 4.6.0 writes from the shipped `staff` and `engagement` (the fits with `lm` and two-stage
//! least squares written out, HC1 errors by `sandwich`, the partial correlations by residuals,
//! alpha by `psych`, McNemar's test by `mcnemar.test`). The graph's adjustment sets and
//! instruments are no number R gives without dagitty, which is not installed: the tests of
//! `identify` hold them to their definition. The sample's own output is held byte for byte by
//! the conformance suite.

use zeff_testkit::{root, run};

const REFERENCE: &str = "r/causal_graph.json";

/// The sample's script, as the project holds it.
const SAMPLE: &str = include_str!("../../../samples/causal_graph/scripts/main.zeff");

/// The graph of the sample, its first statement, read from the sample itself.
fn graph() -> String {
    let from = SAMPLE.find("let g = dag {").expect("the graph");
    let to = from + SAMPLE[from..].find("\n}\n").expect("the end of the graph") + 3;
    SAMPLE[from..to].to_string()
}

/// Each figure: the function it is entered under, R's key, the expression of Zeff that gives
/// it in full, and the dataset.
const CASES: [(&str, &str, &str, &str); 83] = [
    (
        "reg",
        "naive: estimate of training",
        "naive.coef(training)",
        "staff",
    ),
    (
        "reg",
        "naive: std.error of training",
        "naive.std_errors()[\"training\"]",
        "staff",
    ),
    ("ivreg", "iv: estimate of age", "iv.coef(age)", "staff"),
    (
        "ivreg",
        "iv: std.error of age",
        "iv.std_errors()[\"age\"]",
        "staff",
    ),
    (
        "ivreg",
        "iv: estimate of training",
        "iv.coef(training)",
        "staff",
    ),
    (
        "ivreg",
        "iv: std.error of training",
        "iv.std_errors()[\"training\"]",
        "staff",
    ),
    (
        "implied_independencies",
        "age and distance: r",
        "ii.where(term == \"age and distance\").sum(estimate)",
        "staff",
    ),
    (
        "implied_independencies",
        "age and distance: t",
        "ii.where(term == \"age and distance\").sum(statistic)",
        "staff",
    ),
    (
        "implied_independencies",
        "age and distance: df",
        "ii.where(term == \"age and distance\").sum(df)",
        "staff",
    ),
    (
        "implied_independencies",
        "age and distance: ci_lower",
        "ii.where(term == \"age and distance\").sum(ci_lower)",
        "staff",
    ),
    (
        "implied_independencies",
        "age and distance: ci_upper",
        "ii.where(term == \"age and distance\").sum(ci_upper)",
        "staff",
    ),
    (
        "implied_independencies",
        "age and distance: p (holm)",
        "ii.where(term == \"age and distance\").sum(p_value)",
        "staff",
    ),
    (
        "implied_independencies",
        "age and offer: r",
        "ii.where(term == \"age and offer\").sum(estimate)",
        "staff",
    ),
    (
        "implied_independencies",
        "age and offer: t",
        "ii.where(term == \"age and offer\").sum(statistic)",
        "staff",
    ),
    (
        "implied_independencies",
        "age and offer: df",
        "ii.where(term == \"age and offer\").sum(df)",
        "staff",
    ),
    (
        "implied_independencies",
        "age and offer: ci_lower",
        "ii.where(term == \"age and offer\").sum(ci_lower)",
        "staff",
    ),
    (
        "implied_independencies",
        "age and offer: ci_upper",
        "ii.where(term == \"age and offer\").sum(ci_upper)",
        "staff",
    ),
    (
        "implied_independencies",
        "age and offer: p (holm)",
        "ii.where(term == \"age and offer\").sum(p_value)",
        "staff",
    ),
    (
        "implied_independencies",
        "age and site: r",
        "ii.where(term == \"age and site\").sum(estimate)",
        "staff",
    ),
    (
        "implied_independencies",
        "age and site: t",
        "ii.where(term == \"age and site\").sum(statistic)",
        "staff",
    ),
    (
        "implied_independencies",
        "age and site: df",
        "ii.where(term == \"age and site\").sum(df)",
        "staff",
    ),
    (
        "implied_independencies",
        "age and site: ci_lower",
        "ii.where(term == \"age and site\").sum(ci_lower)",
        "staff",
    ),
    (
        "implied_independencies",
        "age and site: ci_upper",
        "ii.where(term == \"age and site\").sum(ci_upper)",
        "staff",
    ),
    (
        "implied_independencies",
        "age and site: p (holm)",
        "ii.where(term == \"age and site\").sum(p_value)",
        "staff",
    ),
    (
        "implied_independencies",
        "distance and offer: r",
        "ii.where(term == \"distance and offer\").sum(estimate)",
        "staff",
    ),
    (
        "implied_independencies",
        "distance and offer: t",
        "ii.where(term == \"distance and offer\").sum(statistic)",
        "staff",
    ),
    (
        "implied_independencies",
        "distance and offer: df",
        "ii.where(term == \"distance and offer\").sum(df)",
        "staff",
    ),
    (
        "implied_independencies",
        "distance and offer: ci_lower",
        "ii.where(term == \"distance and offer\").sum(ci_lower)",
        "staff",
    ),
    (
        "implied_independencies",
        "distance and offer: ci_upper",
        "ii.where(term == \"distance and offer\").sum(ci_upper)",
        "staff",
    ),
    (
        "implied_independencies",
        "distance and offer: p (holm)",
        "ii.where(term == \"distance and offer\").sum(p_value)",
        "staff",
    ),
    (
        "implied_independencies",
        "distance and site: r",
        "ii.where(term == \"distance and site\").sum(estimate)",
        "staff",
    ),
    (
        "implied_independencies",
        "distance and site: t",
        "ii.where(term == \"distance and site\").sum(statistic)",
        "staff",
    ),
    (
        "implied_independencies",
        "distance and site: df",
        "ii.where(term == \"distance and site\").sum(df)",
        "staff",
    ),
    (
        "implied_independencies",
        "distance and site: ci_lower",
        "ii.where(term == \"distance and site\").sum(ci_lower)",
        "staff",
    ),
    (
        "implied_independencies",
        "distance and site: ci_upper",
        "ii.where(term == \"distance and site\").sum(ci_upper)",
        "staff",
    ),
    (
        "implied_independencies",
        "distance and site: p (holm)",
        "ii.where(term == \"distance and site\").sum(p_value)",
        "staff",
    ),
    (
        "implied_independencies",
        "offer and site: r",
        "ii.where(term == \"offer and site\").sum(estimate)",
        "staff",
    ),
    (
        "implied_independencies",
        "offer and site: t",
        "ii.where(term == \"offer and site\").sum(statistic)",
        "staff",
    ),
    (
        "implied_independencies",
        "offer and site: df",
        "ii.where(term == \"offer and site\").sum(df)",
        "staff",
    ),
    (
        "implied_independencies",
        "offer and site: ci_lower",
        "ii.where(term == \"offer and site\").sum(ci_lower)",
        "staff",
    ),
    (
        "implied_independencies",
        "offer and site: ci_upper",
        "ii.where(term == \"offer and site\").sum(ci_upper)",
        "staff",
    ),
    (
        "implied_independencies",
        "offer and site: p (holm)",
        "ii.where(term == \"offer and site\").sum(p_value)",
        "staff",
    ),
    (
        "implied_independencies",
        "age and tenure given training: r",
        "ii.where(term == \"age and tenure given training\").sum(estimate)",
        "staff",
    ),
    (
        "implied_independencies",
        "age and tenure given training: t",
        "ii.where(term == \"age and tenure given training\").sum(statistic)",
        "staff",
    ),
    (
        "implied_independencies",
        "age and tenure given training: df",
        "ii.where(term == \"age and tenure given training\").sum(df)",
        "staff",
    ),
    (
        "implied_independencies",
        "age and tenure given training: ci_lower",
        "ii.where(term == \"age and tenure given training\").sum(ci_lower)",
        "staff",
    ),
    (
        "implied_independencies",
        "age and tenure given training: ci_upper",
        "ii.where(term == \"age and tenure given training\").sum(ci_upper)",
        "staff",
    ),
    (
        "implied_independencies",
        "age and tenure given training: p (holm)",
        "ii.where(term == \"age and tenure given training\").sum(p_value)",
        "staff",
    ),
    (
        "implied_independencies",
        "distance and tenure given training: r",
        "ii.where(term == \"distance and tenure given training\").sum(estimate)",
        "staff",
    ),
    (
        "implied_independencies",
        "distance and tenure given training: t",
        "ii.where(term == \"distance and tenure given training\").sum(statistic)",
        "staff",
    ),
    (
        "implied_independencies",
        "distance and tenure given training: df",
        "ii.where(term == \"distance and tenure given training\").sum(df)",
        "staff",
    ),
    (
        "implied_independencies",
        "distance and tenure given training: ci_lower",
        "ii.where(term == \"distance and tenure given training\").sum(ci_lower)",
        "staff",
    ),
    (
        "implied_independencies",
        "distance and tenure given training: ci_upper",
        "ii.where(term == \"distance and tenure given training\").sum(ci_upper)",
        "staff",
    ),
    (
        "implied_independencies",
        "distance and tenure given training: p (holm)",
        "ii.where(term == \"distance and tenure given training\").sum(p_value)",
        "staff",
    ),
    (
        "implied_independencies",
        "offer and tenure given training: r",
        "ii.where(term == \"offer and tenure given training\").sum(estimate)",
        "staff",
    ),
    (
        "implied_independencies",
        "offer and tenure given training: t",
        "ii.where(term == \"offer and tenure given training\").sum(statistic)",
        "staff",
    ),
    (
        "implied_independencies",
        "offer and tenure given training: df",
        "ii.where(term == \"offer and tenure given training\").sum(df)",
        "staff",
    ),
    (
        "implied_independencies",
        "offer and tenure given training: ci_lower",
        "ii.where(term == \"offer and tenure given training\").sum(ci_lower)",
        "staff",
    ),
    (
        "implied_independencies",
        "offer and tenure given training: ci_upper",
        "ii.where(term == \"offer and tenure given training\").sum(ci_upper)",
        "staff",
    ),
    (
        "implied_independencies",
        "offer and tenure given training: p (holm)",
        "ii.where(term == \"offer and tenure given training\").sum(p_value)",
        "staff",
    ),
    (
        "implied_independencies",
        "site and tenure given region: r",
        "ii.where(term == \"site and tenure given region\").sum(estimate)",
        "staff",
    ),
    (
        "implied_independencies",
        "site and tenure given region: t",
        "ii.where(term == \"site and tenure given region\").sum(statistic)",
        "staff",
    ),
    (
        "implied_independencies",
        "site and tenure given region: df",
        "ii.where(term == \"site and tenure given region\").sum(df)",
        "staff",
    ),
    (
        "implied_independencies",
        "site and tenure given region: ci_lower",
        "ii.where(term == \"site and tenure given region\").sum(ci_lower)",
        "staff",
    ),
    (
        "implied_independencies",
        "site and tenure given region: ci_upper",
        "ii.where(term == \"site and tenure given region\").sum(ci_upper)",
        "staff",
    ),
    (
        "implied_independencies",
        "site and tenure given region: p (holm)",
        "ii.where(term == \"site and tenure given region\").sum(p_value)",
        "staff",
    ),
    (
        "implied_independencies",
        "site and training given region: r",
        "ii.where(term == \"site and training given region\").sum(estimate)",
        "staff",
    ),
    (
        "implied_independencies",
        "site and training given region: t",
        "ii.where(term == \"site and training given region\").sum(statistic)",
        "staff",
    ),
    (
        "implied_independencies",
        "site and training given region: df",
        "ii.where(term == \"site and training given region\").sum(df)",
        "staff",
    ),
    (
        "implied_independencies",
        "site and training given region: ci_lower",
        "ii.where(term == \"site and training given region\").sum(ci_lower)",
        "staff",
    ),
    (
        "implied_independencies",
        "site and training given region: ci_upper",
        "ii.where(term == \"site and training given region\").sum(ci_upper)",
        "staff",
    ),
    (
        "implied_independencies",
        "site and training given region: p (holm)",
        "ii.where(term == \"site and training given region\").sum(p_value)",
        "staff",
    ),
    (
        "reliability",
        "reliability: alpha",
        "rel.where(term == \"alpha\").sum(estimate)",
        "engagement",
    ),
    (
        "reliability",
        "reliability: standardized alpha",
        "rel.where(term == \"standardized alpha\").sum(estimate)",
        "engagement",
    ),
    (
        "reliability",
        "reliability: average correlation",
        "rel.where(term == \"average correlation\").sum(estimate)",
        "engagement",
    ),
    (
        "reliability",
        "reliability: Feldt lower",
        "rel.where(term == \"alpha\").sum(ci_lower)",
        "engagement",
    ),
    (
        "reliability",
        "reliability: Feldt upper",
        "rel.where(term == \"alpha\").sum(ci_upper)",
        "engagement",
    ),
    (
        "mcnemar_test",
        "mcnemar: chi2",
        "mc.statistic()",
        "engagement",
    ),
    ("mcnemar_test", "mcnemar: p", "mc.p_values()", "engagement"),
    (
        "mcnemar_test",
        "mcnemar: difference",
        "mce.sum(estimate)",
        "engagement",
    ),
    (
        "mcnemar_test",
        "mcnemar: std.error",
        "mce.sum(std_error)",
        "engagement",
    ),
    (
        "mcnemar_test",
        "mcnemar: ci_lower",
        "mce.sum(ci_lower)",
        "engagement",
    ),
    (
        "mcnemar_test",
        "mcnemar: ci_upper",
        "mce.sum(ci_upper)",
        "engagement",
    ),
];

#[test]
fn every_figure_of_the_sample_agrees_with_r() {
    // The calls are those of the sample, each result bound once.
    for call in [
        "let naive = staff.reg(productivity ~ training + tenure + age + distance, fe: site)",
        "let iv = staff.ivreg(productivity ~ age + training, fe: site, instruments: training ~ offer, se: robust)",
        "g.implied_independencies(data: staff)",
        "survey.reliability([eng1..eng6], reverse: [eng4])",
        "survey.mcnemar_test(recommend_before, recommend_after)",
    ] {
        // Compared with the lines of the sample joined, as the formatter may break a call,
        // and without the comma it then writes after the last argument.
        let joined = SAMPLE.split_whitespace().collect::<Vec<_>>().join(" ");
        let joined = joined.replace("( ", "(").replace(", )", ")");
        assert!(joined.contains(call), "the sample no longer calls `{call}`");
    }
    let mut script = format!(
        "{}\nlet staff = dataset(staff)\nlet survey = dataset(engagement)\nlet naive = staff.reg(productivity ~ training + tenure + age + distance, fe: site)\nlet iv = staff.ivreg(productivity ~ age + training, fe: site, instruments: training ~ offer, se: robust)\nlet ii = g.implied_independencies(data: staff).estimates()\nlet rel = survey.reliability([eng1..eng6], reverse: [eng4]).estimates()\nlet mc = survey.mcnemar_test(recommend_before, recommend_after)\nlet mce = mc.estimates()\n",
        graph()
    );
    for (_, _, expression, _) in CASES {
        script.push_str(&format!("print(to({expression}, Str))\n"));
    }
    let outcome = run(&script);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let printed: Vec<&str> = outcome.output.stdout.lines().collect();
    assert_eq!(printed.len(), CASES.len(), "{}", outcome.output.stdout);
    let text = std::fs::read_to_string(root().join("tests/reference/r/causal_graph.json")).unwrap();
    let reference: serde_json::Value = serde_json::from_str(&text).unwrap();
    let values = reference["values"].as_object().unwrap();
    for ((function, key, expression, dataset), got) in CASES.iter().zip(printed) {
        let want: f64 = values[*key].as_str().unwrap().parse().unwrap();
        let got: f64 = got
            .parse()
            .unwrap_or_else(|_| panic!("{expression}: {got}"));
        zeff_validation::check(function, REFERENCE, dataset).close(key, got, want, 1e-9, 1e-12);
    }
    // Every figure R wrote is read, but the count of rows of the survey, which the sample
    // prints in its note, and the robust F of the offer, which it prints in the fit's footer.
    for key in values.keys() {
        assert!(
            CASES.iter().any(|(_, k, _, _)| k == key)
                || ["reliability: rows", "iv: robust F of the offer"].contains(&key.as_str()),
            "no case reads R's `{key}`"
        );
    }
    let sample = run(SAMPLE);
    assert_eq!(sample.exit_code, 0, "{}", sample.output.stderr);
    let f = values["iv: robust F of the offer"]
        .as_str()
        .unwrap()
        .parse::<f64>()
        .unwrap();
    assert!(
        sample
            .output
            .stdout
            .contains(&format!("Kleibergen–Paap F {f:.2} · effective F {f:.2}")),
        "{}",
        sample.output.stdout
    );
    let rows = values["reliability: rows"].as_str().unwrap();
    assert!(
        sample
            .output
            .stdout
            .contains(&format!("N = {rows} rows with every item"))
    );
}

#[test]
fn the_sample_says_what_the_graph_allows_and_warns_of_the_naive_model() {
    let outcome = run(SAMPLE);
    let (stdout, stderr) = (outcome.output.stdout, outcome.output.stderr);
    assert_eq!(outcome.exit_code, 0, "{stderr}");
    // No adjustment set: ability is latent.
    assert!(stderr.contains("note: no adjustment set among observed variables: ability is latent and confounds training -> productivity"), "{stderr}");
    // Four instruments, the region only with the site held fixed.
    assert!(
        stdout.contains("instruments · 4 for the effect of training on productivity"),
        "{stdout}"
    );
    assert!(stdout.contains("  region       site"), "{stdout}");
    // The data contradict none of the statements tested.
    assert!(
        stdout.contains("the data contradict none of the 11 statements tested"),
        "{stdout}"
    );
    // The naive model is warned of twice; the offer passes its check.
    assert!(
        stderr.contains("warning[W0510]: tenure lies on the path training → tenure → productivity"),
        "{stderr}"
    );
    assert!(
        stderr.contains("warning[W0511]: no sufficient adjustment set exists"),
        "{stderr}"
    );
    assert!(
        stdout.contains("offer satisfies the exclusion restriction in the graph"),
        "{stdout}"
    );
    assert!(!stderr.contains("W0512"), "{stderr}");
}
