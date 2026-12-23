//! `mean` against the reference on every numeric column of every dataset, the edge cases
//! included (testing handbook, section 4: at least two datasets; here twelve).

use zeff_testkit::{Accuracy, Expected, assert_prints, in_code, reference};

#[test]
fn mean_matches_the_reference_on_every_numeric_column_of_every_dataset() {
    let reference = reference();
    assert!(reference.software.contains("statistics"));
    assert!(reference.datasets.len() >= 10);
    let mut compared = 0;
    for (name, dataset) in &reference.datasets {
        for (column, stats) in &dataset.columns {
            let Some(written) = in_code(column) else {
                continue; // a name holding a backtick cannot be written; `names: snake` is for it
            };
            // A column with no value is text to the reader; the reference knows it as numeric.
            let types = if stats.n == 0 {
                format!(", types: {{{written}: Float}}")
            } else {
                String::new()
            };
            let script = format!(
                "let d = {}\nd.mean({written})\n",
                dataset.import_call(&types)
            );
            let outcome = zeff_testkit::run(&script);
            assert_eq!(
                outcome.exit_code, 0,
                "{name}.{column}:\n{script}\n{}",
                outcome.output.stderr
            );
            let printed = outcome
                .output
                .statements
                .get(1)
                .map(|s| s.stdout.as_str())
                .unwrap_or("");
            assert_prints(
                &format!("mean of {name}.{column}"),
                printed,
                &stats.mean,
                Accuracy::ClosedForm,
            );
            // The validation record: the printed figure is the reference's at seven digits.
            zeff_validation::check("mean", "functions.json", name).same(
                &format!("mean of {column}, as printed"),
                printed.trim(),
                stats.mean.printed().as_str(),
            );
            // The count of missing values is in the warning, when there is one.
            let messages = &outcome.output.statements[1].stderr;
            if stats.missing > 0 && stats.n > 0 {
                assert!(
                    messages.contains(&format!(
                        "{} {} with NA in",
                        zeff_diagnostics::count(stats.missing as u64),
                        if stats.missing == 1 { "row" } else { "rows" }
                    )),
                    "{name}.{column}: {messages}"
                );
            } else if stats.n == 0 && dataset.rows > 0 {
                assert!(
                    messages.contains("the result is NA"),
                    "{name}.{column}: {messages}"
                );
            }
            compared += 1;
        }
    }
    assert!(compared >= 30, "{compared} columns compared");
}

/// The mean in full (release 0.10.0, step 45). A printed figure agrees with the reference or
/// does not, and measures nothing; here each mean is printed in full with `to(x, Str)`, the
/// shortest text that reads back to the same number, and held to the exact reference within a
/// relative 1e-12, so that the validation record has the deviation. A mean that is `NA` or
/// infinite in the reference must be the same here.
#[test]
fn the_mean_in_full_is_within_1e_12_of_the_exact_reference_on_every_dataset() {
    let reference = reference();
    let mut compared = 0;
    for (name, dataset) in &reference.datasets {
        for (column, stats) in &dataset.columns {
            let Some(written) = in_code(column) else {
                continue;
            };
            let types = if stats.n == 0 {
                format!(", types: {{{written}: Float}}")
            } else {
                String::new()
            };
            let script = format!(
                "let d = {}\nprint(to(d.mean({written}), Str))\n",
                dataset.import_call(&types)
            );
            let outcome = zeff_testkit::run(&script);
            assert_eq!(
                outcome.exit_code, 0,
                "{name}.{column}:\n{script}\n{}",
                outcome.output.stderr
            );
            let got = match outcome.output.stdout.trim() {
                "NA" => f64::NAN,
                "Inf" => f64::INFINITY,
                "-Inf" => f64::NEG_INFINITY,
                text => text
                    .parse()
                    .unwrap_or_else(|_| panic!("{name}.{column}: not a number: {text}")),
            };
            let want = match stats.mean {
                Expected::Nothing | Expected::Na => f64::NAN,
                Expected::Inf => f64::INFINITY,
                Expected::NegInf => f64::NEG_INFINITY,
                Expected::Number(x) => x,
            };
            zeff_validation::check("mean", "functions.json", name).close(
                &format!("mean of {column}"),
                got,
                want,
                1e-12,
                0.0,
            );
            compared += 1;
        }
    }
    assert!(compared >= 30, "{compared} columns compared");
}
