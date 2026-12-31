//! `values` (open decision #253; release 0.12.0, step 6b): one variable of a frame as a column,
//! the variable named bare, the same column as `f["x"]` gives.
//!
//! - Through the body, on the table of every type and on the opaque edge-case dataset: the
//!   column given is the frame's own, with its type, its levels and its labels.
//! - Through the engine, on every edge-case dataset and on the shipped ones: what it prints is
//!   what `f["x"]` prints, variable by variable.
//! - A property: on any frame of whole numbers, decimal numbers and text with missing values,
//!   it prints what `f["x"]` prints, it is as long as the frame, and its item at a row is the
//!   value of that row.
//! - What is done with the column, stored; and every message.
//!
//! Against R's `d$x` it is held in `reference_verbs.rs`, with the other frame methods that
//! `tests/reference/r/frames.R` answers. What is asserted here is entered in the validation
//! record as it is asserted.

use proptest::prelude::*;
use zeff_columns::Table;
use zeff_core::runtime::{Args, CallContext, Fail, Files, Randomness};
use zeff_core::value::{Frame, Value};
use zeff_data::arrow::{opaque_edge, sample};
use zeff_data::look::values;
use zeff_diagnostics::{Diagnostic, Span};
use zeff_testkit::run;

fn go(script: &str) -> (i32, String, String) {
    let outcome = run(script);
    (
        outcome.exit_code,
        outcome.output.stdout,
        outcome.output.stderr,
    )
}

/// The messages of a run without the notes on how a file was read, which the readers' tests
/// hold.
fn without_format_notes(stderr: &str) -> String {
    let mut kept = String::new();
    let mut skipping = false;
    for line in stderr.lines() {
        if line.starts_with("note: ") && line.contains(" read as ") {
            skipping = true;
            continue;
        }
        if skipping && line.starts_with("  = ") {
            continue;
        }
        skipping = false;
        kept.push_str(line);
        kept.push('\n');
    }
    kept
}

fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

// ----- through the body -----

struct NoFiles;

impl Files for NoFiles {
    fn read(&self, _: &str, _: Span, _: &str) -> Result<Vec<u8>, Fail> {
        unreachable!("values reads no file")
    }
}

/// Call `values` on a frame: the value it gives, or the error's code.
fn values_call(frame: Frame, var: &str) -> Result<Value, String> {
    let mut output = String::new();
    let mut messages: Vec<Diagnostic> = Vec::new();
    let mut random = Randomness::default();
    let mut ctx = CallContext {
        files: &NoFiles,
        script: "t.zeff",
        text: "",
        columns_used: Vec::new(),
        frame: None,
        group_rows: None,
        callee_span: Span::new(0, 5),
        arg_spans: vec![Some(Span::new(0, 1)), Some(Span::new(2, 3))],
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
        values: vec![Some(Value::Frame(frame)), Some(Value::Var(var.to_string()))],
        rest: Vec::new(),
        definitions: Vec::new(),
    };
    let given = values(&mut ctx, args).map_err(|e| e.code.clone());
    assert!(output.is_empty(), "values printed {output:?}");
    assert!(messages.is_empty(), "values said {messages:?}");
    given
}

fn frame_of(table: Table) -> Frame {
    Frame {
        table: std::rc::Rc::new(table),
        name: None,
    }
}

#[test]
fn it_is_the_frames_own_column_on_every_type_of_column() {
    for (what, table) in [
        ("the table of every type", sample()),
        ("opaque", opaque_edge()),
    ] {
        let frame = frame_of(table.clone());
        let mut types: Vec<String> = Vec::new();
        for (name, column) in table.columns() {
            let Ok(Value::Column(given)) = values_call(frame.clone(), name) else {
                panic!("{what}, {name}: no column was given");
            };
            assert!(given == *column, "{what}, {name}: another column");
            assert_eq!(given.ty(), column.ty(), "{what}, {name}");
            assert_eq!(given.len(), table.rows(), "{what}, {name}");
            assert_eq!(given.metadata(), column.metadata(), "{what}, {name}");
            assert_eq!(given.is_ordered(), column.is_ordered(), "{what}, {name}");
            assert_eq!(given.contrast(), column.contrast(), "{what}, {name}");
            if !types.contains(&column.ty().name().to_string()) {
                types.push(column.ty().name().to_string());
            }
        }
        // Every type a column can have is among them: the seven that are computed on in the
        // first table, the opaque kinds in both.
        if what == "opaque" {
            for ty in ["List", "Record", "Bytes"] {
                assert!(
                    types.iter().any(|t| t == ty),
                    "{what}: no {ty} in {types:?}"
                );
            }
        } else {
            for ty in [
                "Bool", "Int", "Float", "Str", "Date", "DateTime", "Category",
            ] {
                assert!(
                    types.iter().any(|t| t == ty),
                    "{what}: no {ty} in {types:?}"
                );
            }
        }
        zeff_validation::check("values", zeff_validation::DEFINITION, what).agreed(
            "each variable: the column given is the frame's own, with its type, its length, its levels and its labels",
            table.n_cols(),
        );
    }
    // A name the frame does not have.
    assert_eq!(
        values_call(frame_of(sample()), "no_such_variable").unwrap_err(),
        "Z0101"
    );
}

// ----- through the engine: what `f["x"]` prints -----

/// A variable's name as a frame method takes it: bare where it is a name of the language, and
/// otherwise in backticks.
fn bare(name: &str) -> String {
    let plain = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !name.starts_with(|c: char| c.is_ascii_digit());
    if plain {
        name.to_string()
    } else {
        format!("`{name}`")
    }
}

/// Runs `values` and the index on every variable of the frame `call` gives and holds the two
/// to print alike; the number of variables compared.
fn prints_as_the_index_prints(what: &str, call: &str) -> usize {
    let (code, stdout, stderr) = go(&format!("{call}.variables()\n"));
    assert_eq!(code, 0, "{what}: {stderr}");
    let names = zeff_testkit::spread(&stdout);
    let mut compared = 0;
    for name in &names {
        // A name that holds a backtick cannot be written bare, nor between backticks.
        if name.contains('`') {
            continue;
        }
        let text = name.replace('\\', "\\\\").replace('"', "\\\"");
        let script = format!(
            "let d = {call}\nd.values({})\nprint(\"--\")\nd[\"{text}\"]\n",
            bare(name)
        );
        let (code, stdout, stderr) = go(&script);
        assert_eq!(code, 0, "{what}, {name}: {stderr}");
        let (method, index) = stdout
            .split_once("--\n")
            .unwrap_or_else(|| panic!("{what}, {name}: {stdout}"));
        assert!(method.starts_with("Column<"), "{what}, {name}: {method}");
        assert_eq!(method, index, "{what}, {name}");
        compared += 1;
    }
    compared
}

/// A value as `to(x, Str)` wrote it, as a number: true and false as one and nought.
fn number(text: &str) -> f64 {
    match text {
        "Inf" => f64::INFINITY,
        "-Inf" => f64::NEG_INFINITY,
        "true" => 1.0,
        "false" => 0.0,
        other => other
            .parse()
            .unwrap_or_else(|_| panic!("not a number: {other}")),
    }
}

/// The number the reference holds for a smallest or a largest value, if it holds one.
fn held(expected: &zeff_testkit::Expected) -> Option<f64> {
    match expected {
        zeff_testkit::Expected::Number(x) => Some(*x),
        zeff_testkit::Expected::Inf => Some(f64::INFINITY),
        zeff_testkit::Expected::NegInf => Some(f64::NEG_INFINITY),
        zeff_testkit::Expected::Nothing | zeff_testkit::Expected::Na => None,
    }
}

/// Every number variable of an edge-case dataset, taken by `values` and read value by value,
/// against what the reference file counts in it: the values present, the values missing, the
/// smallest and the largest.
fn holds_what_the_reference_counts(name: &str, dataset: &zeff_testkit::Dataset) {
    let check = zeff_validation::check("values", "functions.json", name);
    for (variable, stats) in &dataset.columns {
        if variable.contains('`') {
            continue;
        }
        let rows = dataset.rows;
        let mut script = format!(
            "let c = {}.values({})\nlen(c)\n",
            dataset.import_call(""),
            bare(variable)
        );
        if rows > 0 {
            script.push_str(&format!("for i in 1..{rows} {{ print(to(c[i], Str)) }}\n"));
        }
        let (code, stdout, stderr) = go(&script);
        assert_eq!(code, 0, "{name}, {variable}: {stderr}");
        let mut lines = stdout.lines();
        check.same(
            &format!("{variable}: the length of the column"),
            &lines.next().unwrap().to_string(),
            &rows.to_string(),
        );
        let values: Vec<&str> = lines.collect();
        assert_eq!(values.len(), rows, "{name}, {variable}");
        let present: Vec<f64> = values
            .iter()
            .filter(|v| **v != "NA")
            .map(|v| number(v))
            .collect();
        check.same(
            &format!("{variable}: the values present"),
            &present.len(),
            &stats.n,
        );
        check.same(
            &format!("{variable}: the values missing"),
            &(rows - present.len()),
            &stats.missing,
        );
        if let Some(smallest) = held(&stats.min) {
            let got = present.iter().copied().fold(f64::INFINITY, f64::min);
            check.same(&format!("{variable}: the smallest value"), &got, &smallest);
        }
        if let Some(largest) = held(&stats.max) {
            let got = present.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            check.same(&format!("{variable}: the largest value"), &got, &largest);
        }
    }
}

#[test]
fn it_prints_what_the_index_prints_on_every_edge_case_dataset() {
    let reference = zeff_testkit::reference();
    assert!(reference.datasets.len() >= 12);
    let mut all = 0;
    for (name, dataset) in &reference.datasets {
        let compared = prints_as_the_index_prints(name, &dataset.import_call(""));
        assert!(compared > 0, "{name}");
        zeff_validation::check("values", zeff_validation::DEFINITION, name)
            .agreed("each variable prints as `d[\"x\"]` prints", compared);
        all += compared;
        holds_what_the_reference_counts(name, dataset);
    }
    all += prints_as_the_index_prints("opaque", "import(\"data/opaque.arrow\")");
    for name in ["wages", "firms", "sleep", "staff", "engagement"] {
        all += prints_as_the_index_prints(name, &format!("dataset({name})"));
    }
    assert!(all >= 80, "{all} variables");

    // The boundaries, said in words for the record.
    let (code, stdout, _) =
        go("let e = import(\"data/empty.csv\")\ne.values(x)\nlen(e.values(x))\n");
    assert_eq!(code, 0);
    assert_eq!(stdout, "Column<Str>: 0 values\n0\n");
    zeff_validation::check("values", "functions.json", "empty").edge(
        "a file with a header and no rows",
        "a column of no values, which prints its heading alone",
    );
    let (code, stdout, _) = go("let n = import(\"data/all_na.csv\")\nn.values(x)\n");
    assert_eq!(code, 0);
    assert_eq!(stdout, "Column<Str>: 3 values\n[1] NA  NA  NA\n");
    zeff_validation::check("values", "functions.json", "all_na").edge(
        "every value missing",
        "a column as long as the frame, every value NA; nothing is dropped",
    );
    let (code, stdout, _) =
        go("let o = import(\"data/one_row.csv\")\no.values(x)\no.values(x)[1]\n");
    assert_eq!(code, 0);
    assert_eq!(stdout, "Column<Int>: 1 value\n[1] 42\n42\n");
    zeff_validation::check("values", "functions.json", "one_row")
        .edge("one row", "a column of one value");
    let (code, stdout, _) = go("let i = import(\"data/infinities.csv\")\ni.values(both)\n");
    assert_eq!(code, 0);
    assert_eq!(stdout, "Column<Float>: 3 values\n[1]    1  Inf -Inf\n");
    zeff_validation::check("values", "functions.json", "infinities").edge(
        "an infinite value",
        "kept in its row, as the frame holds it",
    );
    let (code, stdout, _) = go(
        "let a = import(\"data/awkward_names.csv\")\na.values(`Gross Sales (total)`)\na.values(`日本語`)\n",
    );
    assert_eq!(code, 0);
    assert_eq!(
        stdout,
        "Column<Float>: 3 values\n[1] 1200.50  980.25 1500.00\nColumn<Int>: 3 values\n[1] 3 4 5\n"
    );
    zeff_validation::check("values", "functions.json", "awkward_names").edge(
        "a name that is not a name of the language",
        "taken in backticks, as every frame method takes it",
    );
}

// ----- what is done with the column -----

#[test]
fn the_column_is_used_as_any_column_is() {
    let script = "let w = dataset(wages).head(6)\n\
        w.values(wage)\n\
        w.values(wage)[1]\n\
        first(w.values(wage))\n\
        last(w.values(wage))\n\
        len(w.values(wage))\n\
        to(w.values(educ), List)\n\
        w.values(wage) * 2\n\
        log(w.values(wage))\n\
        w.values(industry)\n\
        levels(w.values(industry))\n\
        w.values(female)\n\
        frame(pay = w.values(wage), school = w.values(educ))\n\
        values(w, year)\n\
        let v = w.values(wage)\n\
        v[6]\n\
        w.where(year == 2015).values(worker)\n";
    let (code, stdout, stderr) = go(script);
    assert_eq!(code, 0, "{stderr}");
    insta::assert_snapshot!(
        "used_as_a_column",
        format!(
            "{stdout}--- messages ---\n{}",
            without_format_notes(&stderr)
        )
    );
    zeff_validation::check(
        "values",
        zeff_validation::STORED,
        "shipped wages, six rows",
    )
    .agreed(
        "the column printed, indexed, given to first, last, len, to, log and levels, multiplied, and made a variable of a new frame",
        16,
    );
}

// ----- a property -----

/// A value of a list as a script writes it.
fn written<T: ToString>(value: &Option<T>, quoted: bool) -> String {
    match value {
        None => "NA".to_string(),
        Some(v) if quoted => format!("\"{}\"", v.to_string()),
        Some(v) => v.to_string(),
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(48)))]

    /// On a frame of a whole-number, a decimal and a text variable with missing values, each
    /// variable taken by `values` prints what the index prints, is as long as the frame, and
    /// holds at a row the value the index holds there.
    #[test]
    fn it_is_the_index_on_any_frame(
        first in (-1000i64..1000, -1.0e6f64..1.0e6, "[a-z]{0,5}"),
        rest in prop::collection::vec(
            (
                prop::option::weighted(0.8, -1000i64..1000),
                prop::option::weighted(0.8, -1.0e6f64..1.0e6),
                prop::option::weighted(0.8, "[a-z ]{0,5}"),
            ),
            0..140,
        ),
        pick in any::<prop::sample::Index>(),
    ) {
        // The first row has no missing value, so that each list has a type.
        let mut rows = vec![(Some(first.0), Some(first.1), Some(first.2))];
        rows.extend(rest);
        let n = rows.len();
        let row = pick.index(n) + 1;
        let ints: Vec<String> = rows.iter().map(|r| written(&r.0, false)).collect();
        let floats: Vec<String> = rows.iter().map(|r| written(&r.1.map(|x| format!("{x:?}")), false)).collect();
        let texts: Vec<String> = rows.iter().map(|r| written(&r.2, true)).collect();
        let mut script = format!(
            "let d = frame(k = [{}], x = [{}], s = [{}])\n",
            ints.join(", "),
            floats.join(", "),
            texts.join(", ")
        );
        for name in ["k", "x", "s"] {
            script.push_str(&format!(
                "d.values({name})\nprint(\"--\")\nd[\"{name}\"]\nprint(\"--\")\nlen(d.values({name}))\nto(d.values({name})[{row}], Str)\nto(d[\"{name}\"][{row}], Str)\nprint(\"--\")\n"
            ));
        }
        let (code, stdout, stderr) = go(&script);
        prop_assert_eq!(code, 0, "{}", stderr);
        let parts: Vec<&str> = stdout.split("--\n").collect();
        prop_assert_eq!(parts.len(), 10, "{}", stdout);
        for (at, name) in ["k", "x", "s"].iter().enumerate() {
            let (method, index, rest) = (parts[3 * at], parts[3 * at + 1], parts[3 * at + 2]);
            prop_assert_eq!(method, index, "{}", name);
            let lines: Vec<&str> = rest.lines().collect();
            prop_assert_eq!(lines.len(), 3, "{}: {}", name, rest);
            prop_assert_eq!(lines[0], n.to_string(), "{}", name);
            prop_assert_eq!(lines[1], lines[2], "{}", name);
        }
        // The values themselves, where every one of them shows: a hundred at most.
        if n <= 100 {
            let shown = zeff_testkit::spread_text(parts[0]);
            let values: Vec<&str> = shown.lines().skip(1).collect();
            prop_assert_eq!(values, ints.iter().map(String::as_str).collect::<Vec<_>>());
        }
    }
}

// ----- every message -----

#[test]
fn every_message() {
    let scripts = [
        // A variable the frame does not have, near one it has and far from all.
        "let f = dataset(firms)\nf.values(sizes)\n",
        "let f = dataset(firms)\nf.values(profit)\n",
        // The name in quotes, as the index takes it; and a name held in text.
        "let f = dataset(firms)\nf.values(\"size\")\n",
        "let f = dataset(firms)\nlet name = \"size\"\nf.values(name)\n",
        // One variable: not an expression, a range, a list or two names.
        "let f = dataset(firms)\nf.values(size + 1)\n",
        "let f = dataset(firms)\nf.values(firm..size)\n",
        "let f = dataset(firms)\nf.values([size, founded])\n",
        "let f = dataset(firms)\nf.values(size, founded)\n",
        // No variable, an option it does not have, and something that is not a frame.
        "let f = dataset(firms)\nf.values()\n",
        "let f = dataset(firms)\nf.values(size, by: industry)\n",
        "let f = dataset(firms)\nf.values(size).values(size)\n",
        "values([1, 2, 3], size)\n",
        // A range of rows is not taken from the column, as from any column.
        "let f = dataset(firms)\nf.values(size)[1..3]\n",
    ];
    let mut all = String::new();
    for script in scripts {
        let (code, stdout, stderr) = go(script);
        assert_ne!(code, 0, "{script}");
        all.push_str(&format!(
            "=== {}--- output ---\n{stdout}--- messages ---\n{stderr}",
            script
        ));
    }
    insta::assert_snapshot!("every_message", all);
    let edge = zeff_validation::check("values", zeff_validation::STORED, "edge cases");
    edge.edge(
        "a variable the frame does not have",
        "Z0101, with the nearest name of the frame or the list of its variables",
    );
    edge.edge(
        "the name in quotes",
        "Z0401: the variable is named without quotes",
    );
    edge.edge(
        "an expression, a list of names or two names",
        "Z0401 for an expression or a list, Z0407 for a second name: one variable is taken",
    );
    edge.edge(
        "a range of rows of the column",
        "Z0221, as of any column: one position is taken",
    );
}
