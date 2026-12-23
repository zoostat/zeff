//! `export(record, "numbers.typ")` (open decision #219, option A; release 0.10.0, step 39):
//! the named values of a script written as a `.typ` file of definitions, each number as the
//! engine prints it, for a paper to import and quote. Here: the file of a fixed script, which
//! is the file the Typst trial tool sets in its document (`tools/typst-trial/doc/numbers.typ`),
//! so that what Typst is shown to read is what the engine writes; a number that changes when
//! the data do; every kind of value; and every refusal.

use std::path::Path;
use zeff_engine::run::run_script;
use zeff_testkit::{FileSystem, project, run};

/// What a script wrote at `path` under the project, with what it said and its exit code.
fn written(script: &str, path: &str) -> (Option<String>, String, i32) {
    let (fs, project) = project();
    let outcome = run_script(&fs, &project, "scripts/main.zeff", script);
    let file = fs
        .read(Path::new(&format!("/t/{path}")))
        .ok()
        .map(|bytes| String::from_utf8(bytes).expect("a file of text"));
    (file, outcome.output.stderr, outcome.exit_code)
}

/// The script whose file the Typst trial tool reads.
const PAPER: &str = "let w = dataset(wages)
let m = w.reg(log(wage) ~ educ + exper)
export({mean_wage: round(w.mean(wage), 2), rows: w.n_rows(), return_to_schooling: m.coef(educ), source: \"the shipped wages\", significant: m.p_values(educ) < 0.05, missing: NA}, \"output/numbers.typ\")
";

#[test]
fn the_file_is_the_one_the_typst_trial_tool_sets() {
    let (file, said, code) = written(PAPER, "output/numbers.typ");
    assert_eq!(code, 0, "{said}");
    let file = file.expect("the file is written");
    // The document of the trial tool imports this very file and quotes three of its values;
    // Typst 0.15.1 sets it (the workflow `typst-trial`).
    assert_eq!(
        file,
        include_str!("../../../tools/typst-trial/doc/numbers.typ")
    );
    insta::assert_snapshot!("numbers_typ", file);
    // A line for each name, in the record's order, each `#let name = value`.
    let lets: Vec<&str> = file.lines().filter(|l| l.starts_with("#let ")).collect();
    assert_eq!(lets.len(), 6);
    assert_eq!(lets[0], "#let mean_wage = 27.37");
    assert_eq!(lets[1], "#let rows = 18412");
}

#[test]
fn a_number_changed_by_a_new_run_changes_in_the_file() {
    // The same script on other rows: the lines of the numbers that moved differ, and the
    // others stay.
    let all = written(PAPER, "output/numbers.typ").0.unwrap();
    let later = written(
        &PAPER.replace("dataset(wages)", "dataset(wages).where(year == 2019)"),
        "output/numbers.typ",
    )
    .0
    .unwrap();
    let (a, b): (Vec<&str>, Vec<&str>) = (all.lines().collect(), later.lines().collect());
    assert_eq!(a.len(), b.len());
    let changed: Vec<&str> = (0..a.len())
        .filter(|&i| a[i] != b[i])
        .map(|i| a[i].split(' ').nth(1).unwrap())
        .collect();
    assert_eq!(changed, ["mean_wage", "rows", "return_to_schooling"]);
    // Run twice on the same rows: the same bytes.
    assert_eq!(all, written(PAPER, "output/numbers.typ").0.unwrap());
}

#[test]
fn every_kind_of_value_is_written_as_typst_reads_it() {
    // Whole numbers and numbers with decimals as the engine prints them, negative, small and
    // large; text with what a string must escape; yes and no; `NA`. A bare file name goes to
    // `output/`, and the method form writes the same file.
    let script = "let d = frame(x = [1.5, 2.5, 4.0])
export({whole: 42, negative: -3, mean: d.mean(x), third: 1 / 3, small: 0.00000015, large: 12345678.9, text: \"a \\\"quoted\\\" word and a back\\\\slash\", yes: true, no: false, nothing: NA}, \"values.typ\")
{whole: 42, mean: d.mean(x)}.export(\"output/method.typ\")
";
    let (file, said, code) = written(script, "output/values.typ");
    assert_eq!(code, 0, "{said}");
    insta::assert_snapshot!("values_typ", file.unwrap());
    let method = written(script, "output/method.typ").0.unwrap();
    assert!(
        method.ends_with("#let whole = 42\n#let mean = 2.666667\n"),
        "{method}"
    );
}

#[test]
fn every_refusal_says_what_to_write() {
    let scripts = [
        // Not a `.typ` file.
        "export({n: 3}, \"output/numbers.docx\")\n",
        "export({n: 3}, \"output/numbers\")\n",
        "export({n: 3}, \"output/.typ\")\n",
        // Nothing to write; a value that is not one value.
        "export({}, \"output/numbers.typ\")\n",
        "export({w: dataset(wages)}, \"output/numbers.typ\")\n",
        "export({m: dataset(wages).reg(wage ~ educ)}, \"output/numbers.typ\")\n",
        "export({v: [1, 2, 3]}, \"output/numbers.typ\")\n",
        // The options of a figure.
        "export({n: 3}, \"output/numbers.typ\", size: one_column)\n",
        "export({n: 3}, \"output/numbers.typ\", notes: true)\n",
    ];
    let mut all = String::new();
    for script in scripts {
        let outcome = run(script);
        assert_eq!(outcome.exit_code, 1, "{script}{}", outcome.output.stderr);
        all.push_str(&format!("> {script}{}\n", outcome.output.stderr));
    }
    insta::assert_snapshot!("named_values_refusals", all);
}

/// A text with a tab and a new line is written with their escapes, on one line of the file,
/// and a number that is not finite is refused, where `NA` is written as `none` (found in the
/// coverage report of 10 December 2026, release 0.10.0, step 49a3).
#[test]
fn a_tab_and_a_new_line_are_escaped_and_a_number_that_is_not_finite_is_refused() {
    let (file, said, code) = written(
        "export({label: \"one\\ttwo\\nthree\", missing: 0 / 0}, \"output/lines.typ\")\n",
        "output/lines.typ",
    );
    assert_eq!(code, 0, "{said}");
    let file = file.unwrap();
    assert!(
        file.ends_with("#let label = \"one\\ttwo\\nthree\"\n#let missing = none\n"),
        "{file}"
    );
    let (file, said, code) = written(
        "export({ratio: 1 / 0}, \"output/infinite.typ\")\n",
        "output/infinite.typ",
    );
    assert_eq!(code, 1);
    assert!(file.is_none());
    assert!(
        said.contains("error[Z0401]: a named value is a number, text, yes or no, but `ratio` is a number that is not finite"),
        "{said}"
    );
}
