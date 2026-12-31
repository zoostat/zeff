//! The first four families and the four methods (release 0.3.0, step 7) through the engine. The
//! reference is R's `tests/reference/r/distributions.json` at seven printed digits (the kernel is held
//! to the exact decimal reference in `zeff-numeric`); the edges of each support and every message
//! are snapshots; draws are reproducible under a seed, differ between statements, and recover
//! their distribution's moments and shape (the stochastic class of section 13).

use serde_json::Value as Json;
use zeff_core::display::format_float;
use zeff_testkit::{root, run};

mod common;

fn go(script: &str) -> (i32, String, String) {
    let outcome = run(script);
    (
        outcome.exit_code,
        outcome.output.stdout,
        outcome.output.stderr,
    )
}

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

fn printed(expressions: &[String]) -> Vec<String> {
    let script: String = expressions
        .iter()
        .map(|e| format!("print({e})\n"))
        .collect();
    let (code, stdout, stderr) = go(&script);
    assert_eq!(code, 0, "{stderr}");
    zeff_testkit::spread(&stdout)
}

fn shown(json: &Json) -> String {
    let text = json.as_str().unwrap();
    match text {
        "NA" | "Inf" | "-Inf" => text.to_string(),
        other => format_float(other.parse().unwrap()),
    }
}

/// R's value as a number, for the figures that are numbers.
fn value(json: &Json) -> Option<f64> {
    json.as_str().and_then(|text| text.parse().ok())
}

/// Whether `printed` is the other neighbour of a tie: `exact`, the reference, lies midway
/// between two figures of seven digits, as 67/256 = 0.26171875 does, to within a millionth of
/// half a unit of the last digit, and `printed` is the figure on the side the reference does
/// not round to. A value the engine has one rounding below such a midpoint prints as the
/// lower figure and R's as the upper, and both are right to the last bit but one.
fn other_side_of_a_tie(exact: f64, printed: &str) -> bool {
    let Ok(got) = printed.parse::<f64>() else {
        return false;
    };
    if exact == 0.0 || !exact.is_finite() {
        return false;
    }
    let half_unit = 0.5 * 10f64.powi(exact.abs().log10().floor() as i32 - 6);
    ((got - exact).abs() / half_unit - 1.0).abs() <= 1e-6
}

/// The reference file of this program's entries in the validation record.
const REFERENCE: &str = "r/distributions.json";

/// Enters an edge case, which the test has just asserted, in the validation record under each
/// of the functions it concerns.
fn edge(functions: &[&str], case: &str, outcome: &str) {
    for function in functions {
        zeff_validation::check(function, REFERENCE, "edge cases").edge(case, outcome);
    }
}

/// Enters what a statement gives at an edge under the two functions it concerns: the family it
/// builds (`dist.beta`) and the function that reads the family (`pdf`, `cdf` or
/// `quantile of values`).
fn edge_of_statement(statement: &str, outcome: &str) {
    let family = statement.split('(').next().unwrap_or_default();
    assert!(family.starts_with("dist."), "{statement} builds no family");
    let reader = [
        (".pdf(", "pdf"),
        (".cdf(", "cdf"),
        (".quantile(", "quantile of values"),
    ]
    .iter()
    .find(|(call, _)| statement.contains(call))
    .map_or_else(|| panic!("{statement} reads no family"), |(_, name)| *name);
    edge(&[family, reader], statement, outcome);
}

/// Enters in the validation record those statements of a script that stand at an edge, each
/// with the line it printed, which the test has just asserted. A statement that binds a name
/// prints nothing and the others one line each, as far as the last edge; a statement on the
/// bound name (`q.cdf(0)`) is entered with the name written out, so that it stands alone.
fn edges_among(script: &str, stdout: &str, at_an_edge: &[&str], bound: (&str, &str)) {
    let printing = script.lines().filter(|line| !line.starts_with("let "));
    let mut found = 0;
    for (statement, outcome) in printing.zip(stdout.lines()) {
        if at_an_edge.contains(&statement) {
            let (name, written_out) = bound;
            let alone = match statement.strip_prefix(name) {
                Some(rest) if !name.is_empty() => format!("{written_out}{rest}"),
                _ => statement.to_string(),
            };
            edge_of_statement(&alone, outcome);
            found += 1;
        }
    }
    assert_eq!(
        found,
        at_an_edge.len(),
        "an edge case is not among the statements"
    );
}

/// A refusal that is no edge case of the validation record: a missing or unknown argument, a
/// value of the wrong type, two arguments that exclude each other.
const NO_EDGE: (&str, &str) = ("", "");

/// Enters a refusal in the validation record as an edge case of `function`: the script, and the
/// first line of its error, which must carry `code` (a warning may stand before it). The words
/// of the message are those the snapshot of the refusals holds.
fn refusal(function: &str, code: &str, script: &str, stderr: &str) {
    let message = stderr
        .lines()
        .find(|line| line.starts_with("error["))
        .and_then(|line| line.strip_prefix(&format!("error[{code}]: ")))
        .unwrap_or_else(|| panic!("{script}not refused with {code}:\n{stderr}"));
    edge(
        &[function],
        script.trim(),
        &format!("refused, {code}: {message}"),
    );
}

/// The parameters of the families in the order a call writes them, which is the order of the
/// reference file.
const WRITTEN: [&str; 23] = [
    "mean",
    "sd",
    "meanlog",
    "sdlog",
    "min",
    "max",
    "df",
    "df1",
    "df2",
    "shape",
    "rate",
    "a",
    "b",
    "n",
    "mu",
    "size",
    "p",
    "lambda",
    "location",
    "scale",
    "successes",
    "failures",
    "draws",
];

/// A number written so that the script reads it back exactly.
fn literal(json: &Json) -> String {
    let x: f64 = json.as_str().unwrap().parse().unwrap();
    if x.fract() == 0.0 && x.abs() < 1e15 {
        format!("{x:.1}")
    } else {
        format!("{x:e}")
    }
}

#[test]
fn every_family_agrees_with_r_as_printed() {
    let text =
        std::fs::read_to_string(root().join("tests/reference/r/distributions.json")).unwrap();
    let r: Json = serde_json::from_str(&text).unwrap();
    // The figures of a truncation or a mixture that differ from R's in the last digit printed.
    let mut last_digit_apart = Vec::new();
    for family in r["families"].as_array().unwrap() {
        let name = family["family"].as_str().unwrap();
        if ![
            "normal",
            "lognormal",
            "uniform",
            "exponential",
            "t",
            "chi2",
            "f",
            "gamma",
            "beta",
            "binomial",
            "poisson",
            "negbinomial",
            "weibull",
            "logistic",
            "hypergeometric",
            "composite",
        ]
        .contains(&name)
        {
            continue;
        }
        // What the case is in the validation record: a function (`dist.normal`; a composite is
        // a truncation or a mixture) on a parameter set (for a composite, its expression).
        let (d, kind, set) = if name == "composite" {
            let expression = family["expression"].as_str().unwrap().to_string();
            let kind = if expression.starts_with("dist.truncated(") {
                "truncated"
            } else {
                "mixture"
            };
            (expression.clone(), kind, expression)
        } else {
            let fields = family["params"].as_object().unwrap();
            let params: Vec<String> = fields
                .iter()
                .map(|(k, v)| {
                    // The binomial's `n` and the hypergeometric's three are Int parameters.
                    if matches!(k.as_str(), "n" | "successes" | "failures" | "draws") {
                        format!(
                            "{k}: {}",
                            v.as_str().unwrap().parse::<f64>().unwrap() as i64
                        )
                    } else {
                        format!("{k}: {}", literal(v))
                    }
                })
                .collect();
            // The record names the set as a call writes it, "shape = 2, rate = 3"; the fields
            // come by alphabet.
            let mut written: Vec<&String> = fields.keys().collect();
            written.sort_by_key(|k| WRITTEN.iter().position(|w| w == k));
            let set: Vec<String> = written
                .iter()
                .map(|k| {
                    let value: f64 = fields[k.as_str()].as_str().unwrap().parse().unwrap();
                    format!("{k} = {value}")
                })
                .collect();
            (
                format!("dist.{name}({})", params.join(", ")),
                name,
                set.join(", "),
            )
        };
        let mut expressions = Vec::new();
        let mut expected = Vec::new();
        // R's value in full beside each figure expected, where it is R's and a number.
        let mut exact: Vec<Option<f64>> = Vec::new();
        // Beside each expression, for the record: the function that reads the family, the
        // quantity, and whether the value expected is R's.
        let mut read: Vec<(&str, String, bool)> = Vec::new();
        let xs = family["x"].as_array().unwrap();
        for (i, x) in xs.iter().enumerate() {
            let x = literal(x);
            expressions.push(format!("{d}.pdf({x})"));
            expected.push(shown(&family["pdf"][i]));
            exact.push(value(&family["pdf"][i]));
            read.push(("pdf", format!("pdf at {x}"), true));
            // Just below nought R's count distributions disagree among themselves: `pbinom`,
            // `ppois` and `pnbinom` give no probability at or below a negative value, while
            // `phyper` first rounds a value within 1e-7 of nought up to it and answers P(X ≤ 0).
            // Here every count distribution follows the first rule, which is also the truth.
            let just_below_nought = name == "hypergeometric" && x == "-1e-10";
            expressions.push(format!("{d}.cdf({x})"));
            expected.push(if just_below_nought {
                "0".to_string()
            } else {
                shown(&family["lower"][i])
            });
            exact.push(value(&family["lower"][i]).filter(|_| !just_below_nought));
            read.push(("cdf", format!("cdf at {x}"), !just_below_nought));
            expressions.push(format!("{d}.cdf({x}, upper: true)"));
            expected.push(if just_below_nought {
                "1".to_string()
            } else {
                shown(&family["upper"][i])
            });
            exact.push(value(&family["upper"][i]).filter(|_| !just_below_nought));
            read.push(("cdf", format!("upper tail at {x}"), !just_below_nought));
        }
        for (i, p) in family["p"].as_array().unwrap().iter().enumerate() {
            let p = literal(p);
            expressions.push(format!("{d}.quantile({p})"));
            expected.push(shown(&family["quantile"][i]));
            exact.push(value(&family["quantile"][i]));
            read.push(("quantile of values", format!("quantile at {p}"), true));
        }
        let got = printed(&expressions);
        let mut mismatches = Vec::new();
        let mut round_trips = Vec::new();
        let mut ties = Vec::new();
        for ((((e, want), got), (reader, quantity, from_r)), exact) in expressions
            .iter()
            .zip(&expected)
            .zip(&got)
            .zip(&read)
            .zip(&exact)
        {
            // A comparison is evidence for two functions, the family and the function that
            // reads it, and goes into the record under both: the family on its parameter set,
            // the reader on the family.
            let function = format!("dist.{kind}");
            let records = [
                zeff_validation::check(&function, REFERENCE, &set),
                zeff_validation::check(reader, REFERENCE, kind),
            ];
            let what = format!("{set}: {quantity}, as printed at seven digits");
            if got == want {
                if *from_r {
                    // The two printed texts are the same: entered as that, since no distance
                    // is measured between figures of seven digits.
                    for record in &records {
                        record.same(&what, got, want);
                    }
                } else {
                    // Where the engine departs from R by design, the outcome is an edge case,
                    // the same for every parameter set.
                    edge(
                        &[function.as_str(), *reader],
                        &format!("{quantity}, a hair below nought"),
                        &format!(
                            "{got}, as every count distribution answers below nought; R's phyper first rounds a value within 1e-7 of nought up to it"
                        ),
                    );
                }
                continue;
            }
            // R's value midway between two figures of seven digits, and the engine's a rounding
            // away from it: the two print as the two neighbours, which says nothing of how far
            // apart they are. Such a value is printed in full below and held to R's there.
            if let Some(exact) = exact
                && other_side_of_a_tie(*exact, got)
            {
                ties.push((e.clone(), *exact, format!("{set}: {quantity}"), records));
                continue;
            }
            // R's file takes the probability of a truncation beside its bound as the difference
            // of two nearly equal probabilities, and loses the digits they share: the last digit
            // printed may differ, within one part in a million. The distance would measure R,
            // so it is kept out of the record, as `every_family.rs` keeps it out, where the
            // engine is held to itself at such a point. Which figures they are is asserted
            // below the loop.
            if name == "composite"
                && let (Ok(g), Ok(w)) = (got.parse::<f64>(), want.parse::<f64>())
                && (g - w).abs() <= 1e-6 * w.abs().max(1e-300)
            {
                last_digit_apart.push(format!("{e}: Zeff {got}, R {want}"));
                continue;
            }
            // R's `qbeta` (and so `qf`) loses digits, or gives up at 0, deep in a tail; a quantile
            // that differs from R's is held instead to the distribution function it inverts: the
            // probability must come back to within a hundred-thousandth.
            if let Some((d, p)) = e.split_once(".quantile(") {
                let p = p.trim_end_matches(')');
                round_trips.push((
                    format!("{d}.cdf({got})"),
                    shown(&Json::String(p.to_string())),
                    e.clone(),
                    got.clone(),
                    want.clone(),
                ));
            } else {
                mismatches.push(format!("{e}: Zeff {got}, R {want}"));
            }
        }
        if !ties.is_empty() {
            // Each value that stands at a tie, as the shortest text that reads back to it: within
            // the 1e-12 of the class of R's, and entered in the record with its distance.
            let in_full: Vec<String> = ties.iter().map(|(e, ..)| format!("to({e}, Str)")).collect();
            for ((e, exact, what, records), full) in ties.iter().zip(printed(&in_full)) {
                let value: f64 = full
                    .parse()
                    .unwrap_or_else(|_| panic!("{e}: {full} is no number"));
                for record in records {
                    record.close(
                        &format!("{what}, in full where the seventh printed digit is a tie"),
                        value,
                        *exact,
                        1e-12,
                        1e-305,
                    );
                }
            }
        }
        if !round_trips.is_empty() {
            // A discrete quantile is the smallest k with F(k) ≥ p: F(k) ≥ p and F(k − 1) < p.
            let discrete = ["binomial", "poisson", "negbinomial", "hypergeometric"]
                .iter()
                .any(|f| d.contains(f));
            if discrete {
                let mut trips = Vec::new();
                for (_, p, _, got, _) in &round_trips {
                    trips.push(format!("{d}.cdf({got}) >= {p}"));
                    trips.push(format!("{d}.cdf({got} - 1) < {p}"));
                }
                let back = printed(&trips);
                for (i, (_, p, e, got, want)) in round_trips.iter().enumerate() {
                    if back[2 * i] != "true" || back[2 * i + 1] != "true" {
                        mismatches.push(format!(
                            "{e}: Zeff {got}, R {want}; not the smallest k with F(k) >= {p}"
                        ));
                    }
                }
            } else {
                let trips: Vec<String> = round_trips.iter().map(|r| r.0.clone()).collect();
                let back = printed(&trips);
                for ((trip, p, e, got, want), back) in round_trips.iter().zip(&back) {
                    // The quantile fed back carries seven printed digits, so the probability
                    // returns within a few parts in a million.
                    let (b, want_p): (f64, f64) = (
                        back.parse().unwrap_or(f64::NAN),
                        p.parse().unwrap_or(f64::NAN),
                    );
                    if (b - want_p).abs() > 1e-5 * want_p.abs() {
                        mismatches.push(format!(
                            "{e}: Zeff {got}, R {want}; {trip} gives {back}, not {p}"
                        ));
                    }
                }
            }
        }
        // Every family comes here, a count distribution with a quantile to try again among
        // them: until release 0.11.0 such a family left the loop before this line, and what
        // had been found of it was not said.
        assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
    }
    // One figure and no other. Between 0 and 1e-10 a t distribution with 5 degrees of freedom
    // truncated below at 0 has the probability 7.592134e-11: twice the density at 0, 0.3796067,
    // times the width, the curve being flat over so short a stretch. R's file subtracts one
    // half from 0.5000000000379606 and has 7.592127e-11. A second figure here would be one of
    // the engine's that left R's unseen.
    assert_eq!(
        last_digit_apart,
        ["dist.truncated(dist.t(df: 5), lower: 0).cdf(1e-10): Zeff 7.592134e-11, R 7.592127e-11"]
    );
}

#[test]
fn the_edges_of_the_supports_and_the_refusals() {
    let script = "dist.lognormal().pdf(0)\ndist.lognormal().cdf(0)\ndist.lognormal().cdf(0, upper: true)\ndist.uniform().pdf(2)\ndist.uniform().cdf(-1)\ndist.exponential().pdf(-1)\ndist.exponential().cdf(-1, upper: true)\ndist.normal().quantile(0)\ndist.normal().quantile(1)\ndist.exponential().quantile(0)\ndist.uniform().quantile(1)\ndist.normal().cdf(NA)\ndist.normal().pdf(1e300)\n";
    let (code, stdout, stderr) = go(script);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, "0\n0\n1\n0\n0\n0\n1\n-Inf\nInf\n0\n1\nNA\n0\n");
    // Every statement stands at an edge: outside a support, at a probability of 0 or 1, at NA.
    let statements: Vec<&str> = script.lines().collect();
    edges_among(script, &stdout, &statements, ("", ""));
    let mut all = String::new();
    // Beside each script, the function whose edge case its refusal is in the validation record,
    // and the code it must be refused with: a parameter outside its domain, a probability
    // outside [0, 1], a count of draws below nought, a mixture of nothing.
    for (script, (edge_of, refused_with)) in [
        (
            "dist.normal().quantile(1.5)\n",
            ("quantile of values", "Z0413"),
        ),
        (
            "dist.normal().quantile(-0.1)\n",
            ("quantile of values", "Z0413"),
        ),
        ("dist.uniform(min: 3, max: 1)\n", ("dist.uniform", "Z0413")),
        ("dist.lognormal(sdlog: -1)\n", ("dist.lognormal", "Z0413")),
        ("dist.exponential(rate: 0)\n", ("dist.exponential", "Z0413")),
        ("dist.normal().draw(-1)\n", ("draw", "Z0401")),
        ("dist.normal().draw(2.5)\n", NO_EDGE),
        ("dist.normal().draw(3, seed: 1.5)\n", NO_EDGE),
        ("dist.normal().cdf(\"x\")\n", NO_EDGE),
        ("dist.t(df: 0)\n", ("dist.t", "Z0413")),
        ("dist.f(df1: 3, df2: -1)\n", ("dist.f", "Z0413")),
        ("dist.tukey(groups: 1, df: 20)\n", ("dist.tukey", "Z0413")),
        ("dist.tukey(groups: 3, df: 0.5)\n", ("dist.tukey", "Z0413")),
        ("dist.tukey(groups: 3)\n", NO_EDGE),
        ("dist.tukey(groups: 2.5, df: 20)\n", NO_EDGE),
        ("dist.gamma(shape: 2, rate: 0)\n", ("dist.gamma", "Z0413")),
        ("dist.beta(a: 1)\n", NO_EDGE),
        ("dist.binomial(n: 10.5, p: 0.3)\n", NO_EDGE),
        ("dist.binomial(n: 10, p: 1.5)\n", ("dist.binomial", "Z0413")),
        ("dist.binomial(n: -2, p: 0.3)\n", ("dist.binomial", "Z0413")),
        ("dist.poisson(lambda: -1)\n", ("dist.poisson", "Z0413")),
        ("dist.negbinomial(size: 3, p: 0.4, mu: 2)\n", NO_EDGE),
        ("dist.negbinomial(size: 3)\n", NO_EDGE),
        (
            "dist.negbinomial(size: 3, p: 0)\n",
            ("dist.negbinomial", "Z0413"),
        ),
        (
            "dist.truncated(dist.normal(), lower: 2, upper: 1)\n",
            ("dist.truncated", "Z0413"),
        ),
        (
            "dist.truncated(dist.uniform(), lower: 5, upper: 6)\n",
            ("dist.truncated", "Z0413"),
        ),
        (
            "dist.truncated(dist.normal(), lower: sqrt(-1))\n",
            ("dist.truncated", "Z0413"),
        ),
        (
            "dist.mixture([dist.normal()], probs: [0.3, 0.7])\n",
            NO_EDGE,
        ),
        (
            "dist.mixture([dist.normal(), dist.normal(mean: 3)], probs: [0.3, 0.6])\n",
            ("dist.mixture", "Z0413"),
        ),
        (
            "dist.mixture([dist.normal(), dist.normal(mean: 3)])\n",
            NO_EDGE,
        ),
        ("dist.mixture([], probs: [])\n", ("dist.mixture", "Z0401")),
    ] {
        let (code, _, stderr) = go(script);
        assert_eq!(code, 1, "{script}");
        if !edge_of.is_empty() {
            refusal(edge_of, refused_with, script, &stderr);
        }
        all.push_str(&stderr);
        all.push('\n');
    }
    insta::assert_snapshot!("refusals", all);
}

#[test]
fn the_families_on_the_incomplete_functions_at_their_edges() {
    let script = "dist.chi2(df: 5).pdf(-1)\ndist.chi2(df: 5).cdf(0)\ndist.f(df1: 2, df2: 10).pdf(0)\ndist.f(df1: 1, df2: 10).pdf(0)\ndist.gamma(shape: 1).pdf(0)\ndist.beta(a: 2, b: 3).pdf(1.5)\ndist.beta(a: 2, b: 3).cdf(1)\ndist.beta(a: 0.5, b: 0.5).pdf(0)\ndist.t(df: 3).quantile(0.5)\ndist.t(df: 3).quantile(0)\ndist.t(df: 3).cdf(-30)\ndist.t(df: 1000000).cdf(5, upper: true)\ndist.t(df: 24).quantile(0.975)\ndist.chi2(df: 5).quantile(0.95)\ndist.f(df1: 3, df2: 20).quantile(0.95)\ndist.gamma(shape: 9).quantile(0.99)\ndist.beta(a: 2, b: 3).quantile(0.9)\n";
    let (code, stdout, stderr) = go(script);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        stdout,
        "0\n0\n1\nInf\n1\n0\n1\nInf\n0\n-Inf\n4.06764e-05\n2.866999e-07\n2.063899\n11.0705\n3.098391\n17.40265\n0.6795394\n"
    );
    // The edges, for the validation record: outside a support, at its ends, at a probability
    // of nought. The other statements are values in the body of a distribution.
    edges_among(
        script,
        &stdout,
        &[
            "dist.chi2(df: 5).pdf(-1)",
            "dist.chi2(df: 5).cdf(0)",
            "dist.f(df1: 2, df2: 10).pdf(0)",
            "dist.f(df1: 1, df2: 10).pdf(0)",
            "dist.gamma(shape: 1).pdf(0)",
            "dist.beta(a: 2, b: 3).pdf(1.5)",
            "dist.beta(a: 2, b: 3).cdf(1)",
            "dist.beta(a: 0.5, b: 0.5).pdf(0)",
            "dist.t(df: 3).quantile(0)",
        ],
        ("", ""),
    );
}

/// The studentized range (release 0.7.0, step 18): the critical value and the p-value of
/// Tukey's test as R prints them, a far tail R gets wrong by a factor of two (the exact value is
/// 4.71352e-06), the closed form for two groups on one degree of freedom (a half at the square
/// root of two), the range of four normal values for a known standard deviation, the ends of the
/// support, and a draw.
#[test]
fn the_studentized_range_prints_computes_and_draws() {
    let script = "let q = dist.tukey(groups: 3, df: 20)\nq\nq.quantile(0.95)\nq.cdf(3.2, upper: true)\nq.cdf(3.5)\nq.pdf(2)\ndist.tukey(groups: 10, df: 5).cdf(50, upper: true)\ndist.tukey(groups: 2, df: 1).cdf(sqrt(2))\ndist.tukey(groups: 4, df: 1e40).quantile(0.95)\nq.cdf(0)\nq.cdf(-1, upper: true)\nq.pdf(0)\nq.pdf(-1)\nq.quantile(0)\nq.quantile(1)\nq.cdf(NA)\nq.draw(3, seed: 1)\n";
    let (code, stdout, stderr) = go(script);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        stdout,
        "tukey distribution: groups = 3, df = 20\n3.577935\n0.0848265\n0.9441082\n0.3478121\n4.713523e-06\n0.5\n3.63316\n0\n1\n0\n0\n0\nInf\nNA\n\
         Column<Float>: 3 values\n[1] 3.007036 1.831261 2.072790\n"
    );
    // The edges, for the validation record: the ends of the support, the probabilities 0 and
    // 1, NA, and degrees of freedom so many that the standard deviation is as good as known.
    edges_among(
        script,
        &stdout,
        &[
            "dist.tukey(groups: 4, df: 1e40).quantile(0.95)",
            "q.cdf(0)",
            "q.cdf(-1, upper: true)",
            "q.pdf(0)",
            "q.pdf(-1)",
            "q.quantile(0)",
            "q.quantile(1)",
            "q.cdf(NA)",
        ],
        ("q.", "dist.tukey(groups: 3, df: 20)."),
    );
}

#[test]
fn the_discrete_families_at_their_edges_and_their_int_draws() {
    let script = "let b = dist.binomial(n: 10, p: 0.3)\nb.pdf(2.5)\nb.pdf(11)\nb.cdf(-1)\nb.cdf(10)\nb.cdf(3.7)\nb.quantile(0)\nb.quantile(1)\nb.quantile(0.5)\ndist.poisson(lambda: 2).quantile(1)\ndist.poisson(lambda: 2).pdf(0)\ndist.negbinomial(size: 3, p: 1).pdf(0)\ndist.negbinomial(size: 3, p: 1).quantile(1)\ndist.negbinomial(mu: 4.5, size: 3).pdf(2)\ndist.negbinomial(size: 3, p: 0.4).pdf(2)\nb.draw(4, seed: 2)\ndist.poisson(lambda: 4).draw(3, seed: 2)\n";
    let (code, stdout, stderr) = go(script);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        stdout,
        "0\n0\n0\n1\n0.6496107\n0\n10\n3\nInf\n0.1353353\n1\n0\n0.13824\n0.13824\n\
         Column<Int>: 4 values\n[1] 3 6 1 6\n\
         Column<Int>: 3 values\n[1] 3 8 1\n"
    );
    // The edges, for the validation record: between two whole numbers, outside the range, the
    // probabilities 0 and 1, and a negative binomial that succeeds every time.
    edges_among(
        script,
        &stdout,
        &[
            "b.pdf(2.5)",
            "b.pdf(11)",
            "b.cdf(-1)",
            "b.cdf(10)",
            "b.quantile(0)",
            "b.quantile(1)",
            "dist.poisson(lambda: 2).quantile(1)",
            "dist.negbinomial(size: 3, p: 1).pdf(0)",
            "dist.negbinomial(size: 3, p: 1).quantile(1)",
        ],
        ("b.", "dist.binomial(n: 10, p: 0.3)."),
    );
}

#[test]
fn truncations_and_mixtures_print_compute_and_draw() {
    let (code, stdout, stderr) = go(
        "let tn = dist.truncated(dist.normal(), lower: -1, upper: 2)\ntn\ntn.pdf(-2)\ntn.cdf(-1)\ntn.cdf(2)\ntn.quantile(0)\ntn.quantile(1)\ntn.cdf(0.5)\ntn.cdf(0.5, upper: true)\nlet tp = dist.truncated(dist.poisson(lambda: 3), lower: 1, upper: 6)\ntp\ntp.pdf(0)\ntp.pdf(1)\ntp.quantile(0.5)\ntp.draw(4, seed: 3)\nlet m = dist.mixture([dist.normal(), dist.normal(mean: 3, sd: 0.5)], probs: [0.3, 0.7])\nm\nm.pdf(3)\nm.cdf(1.5)\nm.quantile(0.3)\nm.draw(3, seed: 5)\ndist.mixture([dist.poisson(lambda: 1), dist.poisson(lambda: 10)], probs: [0.5, 0.5]).draw(3, seed: 5)\ndist.truncated(dist.exponential(rate: 2), upper: 1).quantile(0.5)\n",
    );
    assert_eq!(code, 0, "{stderr}");
    insta::assert_snapshot!("composite", stdout);
}

#[test]
fn columns_apply_row_by_row() {
    let (code, stdout, stderr) = go(
        "let f = frame(z = [-1.96, 0, 1.96, NA], p = [0.025, 0.5, 0.975, NA])\nlet nd = dist.normal()\nnd.cdf(f[\"z\"])\nnd.cdf(f[\"z\"], upper: true)\nnd.pdf(f[\"z\"])\nnd.quantile(f[\"p\"])\nf.add(q = nd.quantile(p), density = nd.pdf(z))\n",
    );
    assert_eq!(code, 0, "{stderr}");
    insta::assert_snapshot!(
        "columns",
        format!("{stdout}---\n{}", without_format_notes(&stderr))
    );
}

#[test]
fn draws_are_reproducible_under_a_seed_and_differ_between_statements() {
    let (code, stdout, stderr) = go(
        "dist.normal().draw(3, seed: 1)\ndist.normal().draw(3, seed: 1)\ndist.normal().draw(3, seed: 2)\ndist.normal().draw(0)\ndist.uniform().draw(1)\n",
    );
    assert_eq!(code, 0, "{stderr}");
    let blocks: Vec<&str> = stdout
        .split("Column<Float>")
        .filter(|b| !b.is_empty())
        .collect();
    assert_eq!(blocks.len(), 5, "{stdout}");
    assert_eq!(blocks[0], blocks[1], "the same seed gives the same draws");
    assert_ne!(blocks[0], blocks[2], "another seed gives other draws");
    assert!(blocks[3].starts_with(": 0 values\n"), "{}", blocks[3]);
    edge(
        &["draw"],
        "dist.normal().draw(0)",
        "an empty column, of 0 values",
    );
    assert!(blocks[4].starts_with(": 1 value\n"), "{}", blocks[4]);
    // Without a seed, one is chosen at the first draw and noted once; the second statement draws
    // other numbers from the same seed.
    let (code, stdout, stderr) = go("dist.normal().draw(2)\ndist.normal().draw(2)\n");
    assert_eq!(code, 0, "{stderr}");
    let notes: Vec<&str> = stderr
        .lines()
        .filter(|l| l.contains("was chosen for this run"))
        .collect();
    assert_eq!(notes.len(), 1, "{stderr}");
    assert!(
        notes[0].starts_with("note: no seed was set, so ")
            && notes[0].ends_with("at the top of the script repeats it (line 1)"),
        "{}",
        notes[0]
    );
    let blocks: Vec<&str> = stdout
        .split("Column<Float>")
        .filter(|b| !b.is_empty())
        .collect();
    assert_ne!(blocks[0], blocks[1]);
}

/// The stochastic class (Engine and Project Specification, section 13): 100,000 draws recover the
/// mean and variance within five standard errors, and the empirical distribution lies within the
/// Kolmogorov–Smirnov band at the 0.1 per cent level (1.95 / sqrt(n)).
#[test]
fn draws_recover_their_distribution() {
    use zeff_dist::families;
    use zeff_numeric::random::Stream;
    let n = 100_000usize;
    let all = common::recovery_cases();
    for (seed, (name, d, mean, variance)) in all.iter().enumerate() {
        let mut stream = Stream::new(seed as u64 + 1, 1, 0);
        let mut draws: Vec<f64> = (0..n).map(|_| families::draw(d, &mut stream)).collect();
        let sample_mean = draws.iter().sum::<f64>() / n as f64;
        let se = (variance / n as f64).sqrt();
        assert!(
            (sample_mean - mean).abs() < 5.0 * se,
            "{name}: mean {sample_mean} against {mean}"
        );
        let sample_variance =
            draws.iter().map(|x| (x - sample_mean).powi(2)).sum::<f64>() / (n as f64 - 1.0);
        // The variance's own standard error, from the fourth moment, is at most a few per cent here.
        assert!(
            (sample_variance - variance).abs() < 0.05 * variance,
            "{name}: variance {sample_variance} against {variance}"
        );
        draws.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let mut largest = 0.0f64;
        if families::is_discrete(d) {
            // At each distinct value: the empirical share at or below it against F.
            let mut i = 0;
            while i < n {
                let x = draws[i];
                let mut j = i;
                while j < n && draws[j] == x {
                    j += 1;
                }
                let f = families::cdf(d, x).lower;
                largest = largest.max((f - j as f64 / n as f64).abs());
                i = j;
            }
        } else {
            for (i, x) in draws.iter().enumerate() {
                let f = families::cdf(d, *x).lower;
                largest = largest
                    .max((f - i as f64 / n as f64).abs())
                    .max(((i + 1) as f64 / n as f64 - f).abs());
            }
        }
        assert!(
            largest < 1.95 / (n as f64).sqrt(),
            "{name}: Kolmogorov–Smirnov distance {largest}"
        );
    }
}

#[test]
fn a_quantile_where_the_distribution_function_is_na_answers_instead_of_searching() {
    // Found by the nightly fuzz target: a negative binomial with a mean beyond the largest Float
    // sent the bracket search round a loop that never moved (size 13,827, p 1.2e-321); another
    // (size 4.3e232, p 2.3e-322) took eight seconds a draw, a thousand evaluations of a function
    // that is NA; a Poisson near 1e300 needed a thousand doublings. Now the first NA ends the
    // search with NA, and a draw beyond the Ints is NA too. Since release 0.11.0 (step 50a) the
    // incomplete beta function answers at such parameters, so the negative binomial's distribution
    // function is nought at every Float and its quantile is beyond the Floats, `Inf` (R's
    // `qnbinom` gives NaN there with a warning); the Poisson's, by the gamma function, is still NA.
    let (code, out, stderr) = go(
        "let a = dist.negbinomial(size: 13827.029, p: 1.2e-321)\nprint(a.quantile(0.9))\nprint(dist.poisson(lambda: 1e300).quantile(0.9))\nprint(a.draw(2, seed: 1))\nprint(dist.negbinomial(size: 4.291379375431708e232, p: 2.3e-322).draw(2, seed: 0))\nprint(dist.poisson(lambda: 1e300).draw(2, seed: 1))\n",
    );
    assert_eq!(code, 0, "{stderr}");
    let na_draws = "Column<Int>: 2 values\n[1] NA NA\n";
    assert_eq!(out, format!("Inf\nNA\n{na_draws}{na_draws}{na_draws}"));
    edge(
        &["dist.negbinomial", "quantile of values"],
        "dist.negbinomial(size: 13827.029, p: 1.2e-321).quantile(0.9): a mean beyond the largest Float",
        "Inf",
    );
    edge(
        &["dist.poisson", "quantile of values"],
        "dist.poisson(lambda: 1e300).quantile(0.9): a distribution function that cannot be evaluated",
        "NA",
    );
    edge(
        &["dist.negbinomial", "draw"],
        "dist.negbinomial(size: 13827.029, p: 1.2e-321).draw(2, seed: 1): draws beyond the Ints",
        "NA, NA",
    );
    edge(
        &["dist.poisson", "draw"],
        "dist.poisson(lambda: 1e300).draw(2, seed: 1): draws beyond the Ints",
        "NA, NA",
    );
}

#[test]
fn a_count_distribution_truncated_beside_a_whole_number_answers_instead_of_failing() {
    // Found by the nightly fuzz target (release 0.8.0, step 20n): a Poisson truncated to
    // [1e-10, 0.5]. The probability of the interval counted 0, since a count distribution reads
    // 1e-10 as 0, but the quantile searched from 1 up to 0 and ended in an internal error
    // (Z9001), and so did every draw. Now the bounds keep the same whole numbers everywhere.
    // The second distribution is the fuzz target's own input: denormal bounds.
    let (code, out, stderr) = go(
        "let d = dist.truncated(dist.poisson(lambda: 3), lower: 1e-10, upper: 0.5)\nprint([d.quantile(0), d.quantile(0.5), d.quantile(1), d.pdf(0), d.cdf(0)])\nprint(d.draw(2, seed: 1))\nlet f = dist.truncated(dist.poisson(lambda: 7.1e-304), lower: 4e-323, upper: 2.1e-314)\nprint(f.quantile(0.5))\nprint(f.draw(2, seed: 1))\nlet b = dist.truncated(dist.binomial(n: 10, p: 0.5), lower: 1e-10, upper: 0.5)\nprint(b.draw(2, seed: 1))\n",
    );
    assert_eq!(code, 0, "{stderr}");
    let zeros = "Column<Int>: 2 values\n[1] 0 0\n";
    assert_eq!(out, format!("[0, 0, 0, 1, 1]\n{zeros}0\n{zeros}{zeros}"));
    edge(
        &["dist.truncated"],
        "dist.truncated(dist.poisson(lambda: 3), lower: 1e-10, upper: 0.5): the only whole number kept, 0, lies a hair below the lower bound",
        "0 is kept: the quantiles at 0, 0.5 and 1 and every draw are 0, pdf(0) and cdf(0) are 1",
    );
    edge(
        &["dist.truncated"],
        "dist.truncated(dist.poisson(lambda: 7.1e-304), lower: 4e-323, upper: 2.1e-314): denormal bounds",
        "0 is kept: the median and every draw are 0",
    );
    // An interval that keeps no whole number is refused as before, not searched.
    let (code, _, stderr) =
        go("let d = dist.truncated(dist.poisson(lambda: 3), lower: 0.2, upper: 0.5)\n");
    assert_eq!(code, 1);
    assert!(stderr.contains("error[Z0413]"), "{stderr}");
    edge(
        &["dist.truncated"],
        "dist.truncated(dist.poisson(lambda: 3), lower: 0.2, upper: 0.5): an interval that keeps no whole number",
        "refused, Z0413",
    );
}

#[test]
fn the_discrete_families_hold_r_at_large_parameters() {
    // Found in the review before the 0.3.0 tag: the point x was floored with a fuzz of 1e-7 of x,
    // so P(X ≤ 1e9) was computed as P(X ≤ 1e9 + 100), wrong by 2.5e-3. R 4.6.0's values, from
    // `ppois`, `pnbinom`, `pbinom` and their quantiles, written with fifteen digits.
    use zeff_core::value::Distribution;
    use zeff_dist::families;
    let fam = |name: &'static str, params: Vec<(&'static str, f64)>| Distribution::Family {
        name,
        params,
    };
    let poisson = |lambda: f64| fam("poisson", vec![("lambda", lambda)]);
    let negbinomial = |size: f64| fam("negbinomial", vec![("size", size), ("p", 0.5)]);
    let binomial = |n: f64| fam("binomial", vec![("n", n), ("p", 0.5)]);
    // The gamma path holds 1e-10 here; the incomplete beta behind the binomial loses digits at
    // n = 1e12 (about 3e-10 near its centre, a known issue), so those two rows allow 1e-9.
    let close_to = |got: f64, r: f64, tolerance: f64, what: &str| {
        assert!(
            ((got - r) / r).abs() < tolerance,
            "{what}: {got} against R's {r}"
        );
    };
    let close = |got: f64, r: f64, what: &str| close_to(got, r, 1e-10, what);
    close(
        families::cdf(&poisson(1e7), 1e7).lower,
        0.500084104416326,
        "ppois(1e7, 1e7)",
    );
    close(
        families::cdf(&poisson(1e9), 1e9).lower,
        0.5000084104417389,
        "ppois(1e9, 1e9)",
    );
    close(
        families::cdf(&poisson(1e9), 1e9).upper,
        0.499991589558261,
        "ppois(1e9, 1e9, upper)",
    );
    close(
        families::cdf(&poisson(1e9), 1e9 + 3e4).upper,
        0.1713866995188297,
        "ppois(1e9 + 3e4, 1e9, upper)",
    );
    close(
        families::cdf(&poisson(1e10), 1e10).lower,
        0.5000026596152026,
        "ppois(1e10, 1e10)",
    );
    close(
        families::cdf(&negbinomial(1e9), 1e9).lower,
        0.5000089206205796,
        "pnbinom(1e9, 1e9, 0.5)",
    );
    close(
        families::cdf(&negbinomial(1e9), 1e9 - 5e4).lower,
        0.1317780292251666,
        "pnbinom(1e9 - 5e4, 1e9, 0.5)",
    );
    close_to(
        families::cdf(&binomial(1e12), 5e11).lower,
        0.5000003989422803,
        1e-9,
        "pbinom(5e11, 1e12, 0.5)",
    );
    close_to(
        families::cdf(&binomial(1e12), 5e11 + 1e6).upper,
        0.02275007795723969,
        1e-9,
        "pbinom(5e11 + 1e6, 1e12, 0.5, upper)",
    );
    assert_eq!(
        families::quantile(&poisson(1e9), 0.5),
        1e9,
        "qpois(0.5, 1e9)"
    );
    assert_eq!(
        families::quantile(&negbinomial(1e9), 0.9),
        1_000_057_313.0,
        "qnbinom(0.9, 1e9, 0.5)"
    );
    assert_eq!(
        families::quantile(&binomial(1e12), 0.1),
        499_999_359_224.0,
        "qbinom(0.1, 1e12, 0.5)"
    );
    // Where the gamma series cannot converge the answer is NA, not a wrong number.
    assert!(families::cdf(&poisson(1e12), 1e12).lower.is_nan());
    assert!(families::quantile(&poisson(1e12), 0.5).is_nan());
    edge(
        &["dist.poisson", "cdf"],
        "lambda = 1e12, where the gamma series cannot converge: the distribution function at 1e12",
        "NA, not a wrong number",
    );
    edge(
        &["dist.poisson", "quantile of values"],
        "lambda = 1e12, where the gamma series cannot converge: the quantile at 0.5",
        "NA",
    );
    // The same of the quantiles of the gamma and chi-square distributions: where the function
    // cannot be computed at the quantile the answer is NA, never the start of a search or the
    // place one stopped at (release 0.10.0, step 49a2a: at a shape of 1e13 the 0.3 quantile was
    // 2.7e160 while the release was being built, and at 1e12 the start itself in the releases
    // before). R 4.6.0 gives qgamma(0.3, 1e12) = 999999475599.246.
    let gamma = |shape: f64| fam("gamma", vec![("shape", shape), ("rate", 1.0)]);
    let chi2 = |df: f64| fam("chi2", vec![("df", df)]);
    assert!(families::quantile(&gamma(1e12), 0.3).is_nan());
    assert!(families::quantile(&gamma(1e13), 0.3).is_nan());
    assert!(families::quantile(&chi2(2e13), 0.3).is_nan());
    assert!(families::quantile(&chi2(2e13), 1e-100).is_nan());
    edge(
        &["dist.gamma", "dist.chi2", "quantile of values"],
        "a shape of 1e12 or 1e13 (df = 2e13), where the gamma series cannot converge: the quantile at 0.3",
        "NA, not the place a search stopped at",
    );
    // Above the centre the function is still computed there, and the quantile with it.
    close_to(
        families::quantile(&gamma(1e12), 0.7),
        1000000524400.271,
        1e-13,
        "qgamma(0.7, 1e12)",
    );
    // Far above its shape the distribution function is one at every value, not NA at the
    // values whose reciprocal does not multiply back to one (releases 0.3.0 to 0.9.0).
    // R 4.6.0: pchisq(1e30, 3) = 1, pgamma(1e30, 2.5) = 1, ppois(3, 1e30) = 0.
    for k in 0..40 {
        let x = 1e30 * (1.0 + f64::from(k) / 40.0);
        assert_eq!(families::cdf(&chi2(3.0), x).lower, 1.0, "chi2 at {x:e}");
        assert_eq!(families::cdf(&chi2(3.0), x).upper, 0.0, "chi2 at {x:e}");
        assert_eq!(families::cdf(&gamma(2.5), x).lower, 1.0, "gamma at {x:e}");
        assert_eq!(
            families::cdf(&poisson(x), 3.0).lower,
            0.0,
            "poisson at {x:e}"
        );
    }
    edge(
        &["dist.gamma", "dist.chi2", "dist.poisson", "cdf"],
        "a value (for the Poisson, a lambda) of 1e30 to 2e30, far above the shape: the distribution function at forty values",
        "1 (for the Poisson, 0) at every one, where one in three was NA",
    );
}

/// A probability below the smallest normal number, 2.2e-308, holds fewer digits the smaller
/// it is, and a quantile asked there has no more than the probability's own digits let the
/// distribution function tell apart: 5e-320 is 1,012 of the smallest steps a double can
/// take, and the quantile is right to about eight digits; 1e-310 still holds thirteen
/// digits, and the quantile all of its own. Seen at step 49a2d of release 0.10.0, when three
/// mutants of the start of the far-tail search were tried by hand and the quantile at 5e-320
/// was found to depend on where the search began. R solves on the scale of logarithms and
/// is right to its last digit there: `qgamma(5e-320, 500)` = 46.786890955090165 and
/// `qgamma(5e-320, 1000)` = 220.85777770305637 in R 4.6.0, both confirmed by the
/// series of the function in exact decimal arithmetic at sixty digits
/// (46.7868909550901670801, 220.857777703056358096). The loss is in the list of known
/// issues, with the log scale of open decision #173.
#[test]
fn a_quantile_at_a_probability_below_the_smallest_normal_number() {
    use zeff_core::value::Distribution;
    use zeff_dist::families;
    let gamma = |shape: f64| Distribution::Family {
        name: "gamma",
        params: vec![("shape", shape), ("rate", 1.0)],
    };
    let off = |got: f64, r: f64| ((got - r) / r).abs();
    // Eight digits at 5e-320, and no more: the second bound is the loss itself, and goes
    // when the tails are computed in logarithms.
    for (shape, r) in [(500.0, 46.786890955090165), (1000.0, 220.85777770305637)] {
        let got = families::quantile(&gamma(shape), 5e-320);
        assert!(
            off(got, r) < 1e-7,
            "qgamma(5e-320, {shape}): {got} against {r}"
        );
        assert!(
            off(got, r) > 1e-10,
            "qgamma(5e-320, {shape}): {got} against {r}"
        );
    }
    // Every digit at 1e-310 and at the smallest normal number.
    for (p, r, call) in [
        (1e-310, 49.056_087_432_814_2, "qgamma(1e-310, 500)"),
        (
            2.2250738585072014e-308,
            49.647_851_382_805_66,
            "qgamma(2.2250738585072014e-308, 500)",
        ),
    ] {
        let got = families::quantile(&gamma(500.0), p);
        assert!(off(got, r) < 1e-12, "{call}: {got} against {r}");
    }
    edge(
        &["dist.gamma", "quantile of values"],
        "a probability of 5e-320, below the smallest normal number: the quantile at shapes of 500 and 1,000",
        "right to about eight digits, where R, on the scale of logarithms, has them all; at 1e-310 every digit",
    );
}
