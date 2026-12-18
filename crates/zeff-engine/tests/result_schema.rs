//! The schema of results, version 1 (Engine and Project Specification, section 8.3, point 5;
//! release 0.11.0, step 27): a value written as a description and its tables is read back as
//! the same value, in memory and through its files, and the files are the same bytes however
//! often they are written. Each kind's description is kept as a snapshot, since the page
//! `docs/spec/zeff_result_schema.md` promises its members to other tools.

use proptest::prelude::*;
use std::path::Path;
use zeff_columns::{Column, Table as Columns};
use zeff_core::value::{Align, Behind, Distribution, Failure, Frame, Table, TypeValue, Value};
use zeff_engine::control::Control;
use zeff_engine::fs::MemoryFileSystem;
use zeff_engine::project::Project;
use zeff_engine::result_schema::{
    DEEPEST, INLINE_ITEMS, Malformed, NotWritten, VERSION, Written, read, read_files, write,
};
use zeff_engine::run::{RunOptions, run_script_showing};

/// Two values are the same value: every number to the bit (`-0` is not `0`), except that a
/// value that is not a number is any other such value, since the schema keeps neither the
/// sign nor the payload of one. Every text, and every frame with its columns and metadata.
fn same(a: &Value, b: &Value) -> bool {
    let all =
        |x: &[Value], y: &[Value]| x.len() == y.len() && x.iter().zip(y).all(|(x, y)| same(x, y));
    match (a, b) {
        (Value::Float(x), Value::Float(y)) => {
            (x.is_nan() && y.is_nan()) || x.to_bits() == y.to_bits()
        }
        (Value::Frame(x), Value::Frame(y)) => same_frame(x, y),
        (Value::Column(x), Value::Column(y)) => x == y,
        (Value::Table(x), Value::Table(y)) => same_table(x, y),
        (Value::List(x), Value::List(y)) => all(x, y),
        (Value::Record(x), Value::Record(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|((m, x), (n, y))| m == n && same(x, y))
        }
        (Value::Mapping(x), Value::Mapping(y)) => {
            x.len() == y.len()
                && x.iter()
                    .zip(y)
                    .all(|((k, x), (l, y))| same(k, l) && same(x, y))
        }
        _ => {
            std::mem::discriminant(a) == std::mem::discriminant(b)
                && format!("{a:?}") == format!("{b:?}")
        }
    }
}

fn same_frame(a: &Frame, b: &Frame) -> bool {
    a.name == b.name && *a.table == *b.table
}

fn same_table(a: &Table, b: &Table) -> bool {
    (&a.title, &a.before, &a.columns, &a.rows, &a.after, &a.rules)
        == (&b.title, &b.before, &b.columns, &b.rows, &b.after, &b.rules)
        && a.more.len() == b.more.len()
        && a.more.iter().zip(&b.more).all(|(a, b)| same_table(a, b))
        && match (&a.behind, &b.behind) {
            (None, None) => true,
            (Some(a), Some(b)) => same_frame(&a.0, &b.0),
            _ => false,
        }
}

/// Write the value, read it back in memory and through its files, and write what was read:
/// each must be the value, and the files the same bytes.
fn round(value: &Value) -> Written {
    let written = write(value).unwrap_or_else(|e| panic!("{e}: {value:?}"));
    let back = read(&written.description, &written.tables)
        .unwrap_or_else(|e| panic!("{e}\n{}", written.description));
    assert!(same(&back, value), "read in memory:\n{back:?}\n{value:?}");
    let files = written.files().unwrap();
    assert_eq!(files.len(), written.tables.len() + 1);
    let from_files = read_files(&files).unwrap_or_else(|e| panic!("{e}\n{}", written.description));
    assert!(
        same(&from_files, value),
        "read from files:\n{from_files:?}\n{value:?}"
    );
    let again = write(&from_files).unwrap().files().unwrap();
    for ((name, a), (_, b)) in again.iter().zip(&files) {
        assert!(
            a == b,
            "the value read back writes another `{name}` ({} and {} bytes): {}",
            a.len(),
            b.len(),
            written.description
        );
    }
    assert_eq!(again.len(), files.len());
    assert!(write(value).unwrap().files().unwrap() == files);
    written
}

fn project() -> (MemoryFileSystem, Project) {
    let fs = MemoryFileSystem::new();
    fs.add_file(
        "/p/zeff.toml",
        format!(
            "[project]\nname = \"p\"\nzeff = \"{}\"\nedition = \"preview\"\n",
            zeff_engine::VERSION
        ),
    );
    let project = Project::open(&fs, Path::new("/p")).unwrap();
    (fs, project)
}

/// Every value a script printed, and every frame it bound.
fn values_of(fs: &MemoryFileSystem, project: &Project, script: &str) -> Vec<Value> {
    let (outcome, showing) = run_script_showing(
        fs,
        project,
        "scripts/main.zeff",
        script,
        &RunOptions::default(),
        &Control::new(),
        None,
    );
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let mut values: Vec<Value> = showing
        .prints
        .into_iter()
        .flatten()
        .map(|shown| shown.value)
        .collect();
    values.extend(showing.frames.into_iter().map(|(_, f)| Value::Frame(f)));
    values
}

/// A frame of every plain column type with missing values, a category with its levels in an
/// order of their own, labels, a unit, value labels and a panel declaration.
const FRAMES: &str = "let d = frame(id = [1, 1, 2, 2], year = [2020, 2021, 2020, 2021], x = [1.5, -0.0, NA, 1e300], flag = [true, false, NA, true], note = [\"plain\", \"with, comma\", NA, \"é 😀\"], day = [to(\"2026-01-01\", Date), NA, to(\"1969-12-31\", Date), to(\"2026-03-01\", Date)], at = [to(\"2026-01-01 09:30:00\", DateTime), NA, to(\"1969-12-31 23:59:59\", DateTime), to(\"2026-03-01 00:00:00\", DateTime)], size = [\"small\", \"large\", NA, \"small\"])
let e = d.add(size = category(size, levels: [\"small\", \"medium\", \"large\"], ordered: true), code = id - 1).label(code, [0 => \"no\", 1 => \"yes\"]).panel(unit: id, time: year)
let w = dataset(wages)
let empty = d.where(id > 5)
";

fn frames() -> Vec<Value> {
    let (fs, project) = project();
    let mut values = values_of(&fs, &project, FRAMES);
    assert_eq!(values.len(), 4);
    // The types no function of this release makes, which a file of another tool may hold.
    let rows = 9usize;
    let at = |i: usize, k: usize| (!i.is_multiple_of(k)).then_some(i);
    let opaque = Columns::new(vec![
        (
            "lists".to_string(),
            Column::float_lists((0..rows).map(|i| at(i, 4).map(|i| vec![Some(i as f64), None]))),
        ),
        (
            "bytes".to_string(),
            Column::bytes((0..rows).map(|i| at(i, 3).map(|i| vec![i as u8; i % 3]))),
        ),
        (
            "spans".to_string(),
            Column::durations((0..rows).map(|i| at(i, 5).map(|i| i as i64 * 1_000_000))),
        ),
        (
            "quarters".to_string(),
            Column::periods(
                zeff_columns::Frequency::Quarter,
                (0..rows).map(|i| at(i, 2).map(|i| i as i64 + 200)),
            ),
        ),
    ])
    .unwrap();
    // A cut of it, which shares the buffers of the whole.
    values.push(Value::Frame(Frame::new(opaque.head(7))));
    values
}

#[test]
fn a_frame_is_read_back_with_its_types_levels_labels_and_declaration() {
    for value in frames() {
        let written = round(&value);
        assert_eq!(written.tables.len(), 1);
        let Value::Frame(frame) = &value else {
            panic!("not a frame")
        };
        // The table beside the description is the frame's own, and the description counts
        // its rows and variables.
        assert!(written.tables[0] == *frame.table);
        assert!(
            written.description.contains(&format!(
                "\"rows\": {},\n    \"variables\": {},",
                frame.table.rows(),
                frame.table.n_cols()
            )),
            "{}",
            written.description
        );
    }
}

/// The description of a frame.
#[test]
fn the_description_of_a_frame() {
    let frames = frames();
    insta::assert_snapshot!("frame", round(&frames[1]).description);
}

fn a_table() -> Table {
    let behind = Columns::new(vec![
        (
            "group".to_string(),
            Column::strs([Some("a"), Some("b"), None]),
        ),
        (
            "mean".to_string(),
            Column::floats([Some(1.25), None, Some(-0.0)]).0,
        ),
    ])
    .unwrap();
    Table {
        title: "means by group".to_string(),
        before: vec!["N = 3".to_string()],
        columns: vec![
            ("group".to_string(), Align::Left),
            ("mean".to_string(), Align::Right),
            (String::new(), Align::Right),
        ],
        // A short row, a row of the full width, an empty row and an empty cell.
        rows: vec![
            vec!["a".to_string(), "1.25".to_string(), "*".to_string()],
            vec!["b".to_string()],
            Vec::new(),
            vec![String::new(), "NA".to_string()],
        ],
        after: vec!["a note".to_string(), String::new()],
        more: vec![Table {
            title: String::new(),
            before: Vec::new(),
            columns: Vec::new(),
            rows: vec![Vec::new(), Vec::new()],
            after: Vec::new(),
            more: Vec::new(),
            rules: Vec::new(),
            behind: None,
        }],
        rules: vec![1, 3],
        behind: Some(Box::new(Behind(Frame::new(behind)))),
    }
}

fn every_kind() -> Vec<(&'static str, Value)> {
    let frames = frames();
    let Value::Frame(d) = &frames[0] else {
        panic!("not a frame")
    };
    let mixture = Distribution::Mixture {
        parts: vec![
            (
                Distribution::Family {
                    name: "normal",
                    params: vec![("mean", -1.5), ("sd", 0.1)],
                },
                0.25,
            ),
            (
                Distribution::Truncated {
                    inner: Box::new(Distribution::Family {
                        name: "t",
                        params: vec![("df", 4.0)],
                    }),
                    lower: f64::NEG_INFINITY,
                    upper: 2.0,
                },
                0.75,
            ),
        ],
    };
    vec![
        ("nothing", Value::Nothing),
        ("na", Value::Na),
        ("bool", Value::Bool(true)),
        ("int", Value::Int(i64::MIN)),
        ("float", Value::Float(0.1)),
        ("float_not_a_number", Value::Float(f64::NAN)),
        ("float_endless", Value::Float(f64::NEG_INFINITY)),
        ("float_minus_nought", Value::Float(-0.0)),
        (
            "str",
            Value::Str("two\nlines, \"quoted\" \\ é 😀".to_string()),
        ),
        ("date", Value::Date(-1)),
        ("datetime", Value::DateTime(1_767_259_800_123_456)),
        (
            "column",
            Value::Column(d.table.column("x").unwrap().clone()),
        ),
        (
            "column_of_categories",
            Value::Column(match &frames[1] {
                Value::Frame(e) => e.table.column("size").unwrap().clone(),
                _ => panic!("not a frame"),
            }),
        ),
        ("table", Value::Table(a_table())),
        (
            "list",
            Value::List(vec![
                Value::Int(1),
                Value::Float(f64::NAN),
                Value::Na,
                Value::Str("a".to_string()),
                Value::List(vec![Value::Bool(false)]),
                Value::Date(20_000),
            ]),
        ),
        ("list_empty", Value::List(Vec::new())),
        (
            "list_as_a_column",
            Value::List(
                (0..=INLINE_ITEMS as i64)
                    .map(|i| {
                        if i == 3 {
                            Value::Na
                        } else {
                            Value::Float(i as f64 / 8.0 - 1.0)
                        }
                    })
                    .collect(),
            ),
        ),
        (
            "record",
            Value::Record(vec![
                ("se".to_string(), Value::Word("robust".to_string())),
                (
                    "cluster".to_string(),
                    Value::Vars(vec!["worker".to_string(), "firm".to_string()]),
                ),
                ("level".to_string(), Value::Float(0.9)),
            ]),
        ),
        (
            "mapping",
            Value::Mapping(vec![
                (Value::Str("a".to_string()), Value::Int(1)),
                (Value::Str("b".to_string()), Value::Na),
            ]),
        ),
        ("var", Value::Var("wage".to_string())),
        (
            "vars",
            Value::Vars(vec!["wage".to_string(), "educ".to_string()]),
        ),
        ("word", Value::Word("two_sided".to_string())),
        ("term", Value::Term("educ:female".to_string())),
        (
            "type",
            Value::Type(TypeValue {
                name: "Date".to_string(),
                format: Some("%d/%m/%Y".to_string()),
            }),
        ),
        (
            "distribution",
            Value::Distribution(Distribution::Family {
                name: "negbinomial",
                params: vec![("mu", 4.5), ("size", 3.0)],
            }),
        ),
        ("distribution_mixture", Value::Distribution(mixture)),
        (
            "failed",
            Value::Failed(Failure {
                code: "Z0413".to_string(),
                message: "`sd` of `dist.normal` must be a positive number, but this is -1"
                    .to_string(),
                line: 12,
                file: Some("scripts/lib.zeff".to_string()),
            }),
        ),
    ]
}

/// Every plain kind of value is read back as itself, and its description is the stored one.
#[test]
fn every_plain_kind_is_read_back_and_described_as_stored() {
    for (name, value) in every_kind() {
        let written = round(&value);
        insta::assert_snapshot!(name, written.description);
    }
}

#[test]
fn a_long_list_of_one_plain_type_is_a_column_and_any_other_list_is_its_items() {
    let floats = |n: usize| -> Vec<Value> { (0..n).map(|i| Value::Float(i as f64)).collect() };
    // Up to the limit a list is written item by item.
    assert!(round(&Value::List(floats(INLINE_ITEMS))).tables.is_empty());
    let long = round(&Value::List(floats(INLINE_ITEMS + 1)));
    assert_eq!(long.tables.len(), 1);
    assert_eq!(long.tables[0].rows(), INLINE_ITEMS + 1);
    // Each plain type has its column, with `NA` among the items.
    let n = INLINE_ITEMS as i64 + 6;
    let kinds: Vec<Vec<Value>> = vec![
        (0..n).map(|i| Value::Bool(i % 3 == 0)).collect(),
        (0..n).map(|i| Value::Int(i64::MAX - i)).collect(),
        (0..n)
            .map(|i| Value::Float(if i == 5 { f64::INFINITY } else { -0.0 }))
            .collect(),
        (0..n).map(|i| Value::Str(format!("é{i}\n"))).collect(),
        (0..n).map(|i| Value::Date(i as i32 - 30)).collect(),
        (0..n).map(|i| Value::DateTime(i * 1_000_003 - 7)).collect(),
    ];
    for mut items in kinds {
        assert_eq!(round(&Value::List(items.clone())).tables.len(), 1);
        items[0] = Value::Na;
        items[9] = Value::Na;
        assert_eq!(round(&Value::List(items.clone())).tables.len(), 1);
        // One item of another type, and the list is its items again.
        items[4] = Value::Word("odd".to_string());
        assert!(round(&Value::List(items)).tables.is_empty());
    }
    // A Float column holds no `NaN`, so such a list is written item by item, and so is a
    // list of nothing but `NA`.
    let mut with_nan = floats(INLINE_ITEMS + 10);
    with_nan[7] = Value::Float(f64::NAN);
    assert!(round(&Value::List(with_nan)).tables.is_empty());
    assert!(
        round(&Value::List(vec![Value::Na; INLINE_ITEMS + 10]))
            .tables
            .is_empty()
    );
    // Lists inside a record, each with its own table, in the order they are met.
    let nested = Value::Record(vec![
        ("a".to_string(), Value::List(floats(100))),
        ("b".to_string(), Value::List(floats(3))),
        ("c".to_string(), Value::List(floats(200))),
    ]);
    let written = round(&nested);
    assert_eq!(
        written.tables.iter().map(Columns::rows).collect::<Vec<_>>(),
        [100, 200]
    );
}

/// The kinds whose part of the schema is built in steps 27b and 27c are reported, by the
/// name of their type, and nothing is written for them.
#[test]
fn a_kind_of_a_later_step_is_reported_and_not_written() {
    let (fs, project) = project();
    let script = "let w = dataset(wages)\nprint(w.reg(wage ~ educ))\nprint(w.t_test(wage, group: female))\nprint(wage ~ educ)\nprint({n: 1, fit: w.reg(wage ~ educ)})\n";
    let values = values_of(&fs, &project, script);
    let later: Vec<Result<Written, NotWritten>> = values.iter().map(write).collect();
    assert_eq!(later[0], Err(NotWritten::Later("Fit")));
    assert_eq!(later[1], Err(NotWritten::Later("TestResult")));
    assert_eq!(later[2], Err(NotWritten::Later("Formula")));
    // A value inside another is met where it lies, and nothing of the outer one is written.
    assert_eq!(later[3], Err(NotWritten::Later("Fit")));
    assert!(later[4].is_ok(), "the frame `w`");
    assert_eq!(later.len(), 5);
    assert_eq!(
        NotWritten::Later("Fit").to_string(),
        "a value of type Fit is not yet in the schema of results"
    );
}

fn refused(description: &str, tables: &[Columns]) -> String {
    match read(description, tables) {
        Err(Malformed(why)) => why,
        Ok(value) => panic!("read as {value:?}"),
    }
}

#[test]
fn a_description_that_is_not_of_the_schema_is_refused_and_says_why() {
    let frame = &frames()[0];
    let written = round(frame);
    let (good, tables) = (written.description.as_str(), written.tables.as_slice());
    assert!(good.starts_with(&format!(
        "{{\n  \"zeff_result\": {VERSION},\n  \"tables\": 1,\n"
    )));
    let other = Columns::new(vec![("value".to_string(), Column::ints([Some(1)]))]).unwrap();
    for (description, tables, why) in [
        ("not json", tables, "the description is not JSON"),
        ("{}", tables, "the description has no `zeff_result`"),
        (
            &good.replace("\"zeff_result\": 1", "\"zeff_result\": 2"),
            tables,
            "the description is of version 2, which this engine does not read",
        ),
        (
            good,
            &[],
            "the description does not count the 0 tables beside it",
        ),
        (
            &good.replace("\"tables\": 1", "\"tables\": 0"),
            &[],
            "there is no table 0",
        ),
        (
            &good.replace("\"rows\": 4", "\"rows\": 5"),
            tables,
            "a frame of 5 rows and 8 variables has a table of 4 and 8",
        ),
        (
            &good.replace("\"type\": \"Frame\"", "\"type\": \"Frame2\""),
            tables,
            "`Frame2` is no type of this version of the schema",
        ),
        (
            &good.replace("\"name\": \"d\"", "\"name\": 3"),
            tables,
            "`name` is neither text nor null",
        ),
        (
            "{\"zeff_result\": 1, \"tables\": 1, \"value\": {\"type\": \"Int\", \"value\": 1}}",
            tables,
            "table 0 belongs to no part of the value",
        ),
        (
            "{\"zeff_result\": 1, \"tables\": 1, \"value\": {\"type\": \"List\", \"length\": 2, \"items\": [{\"type\": \"Column\", \"of\": \"Int\", \"length\": 1, \"table\": 0}, {\"type\": \"Column\", \"of\": \"Int\", \"length\": 1, \"table\": 0}]}}",
            std::slice::from_ref(&other),
            "table 0 is named twice",
        ),
        (
            "{\"zeff_result\": 1, \"tables\": 1, \"value\": {\"type\": \"Column\", \"of\": \"Float\", \"length\": 1, \"table\": 0}}",
            std::slice::from_ref(&other),
            "a column said to be of type Float is of type Int",
        ),
        (
            "{\"zeff_result\": 1, \"tables\": 1, \"value\": {\"type\": \"List\", \"length\": 1, \"of\": \"Int\", \"table\": 0}}",
            std::slice::from_ref(&other),
            "the items of a list said to be of type Int are a column of type Int, or too few for a column",
        ),
        (
            "{\"zeff_result\": 1, \"tables\": 0, \"value\": {\"type\": \"Int\", \"value\": 1.5}}",
            &[],
            "an Int is not a whole number of 64 bits",
        ),
        (
            "{\"zeff_result\": 1, \"tables\": 0, \"value\": {\"type\": \"Int\", \"value\": 9223372036854775808}}",
            &[],
            "an Int is not a whole number of 64 bits",
        ),
        (
            "{\"zeff_result\": 1, \"tables\": 0, \"value\": {\"type\": \"Date\", \"value\": 2147483648}}",
            &[],
            "a Date is not a count of days",
        ),
        (
            "{\"zeff_result\": 1, \"tables\": 0, \"value\": {\"type\": \"Float\", \"value\": \"big\"}}",
            &[],
            "`value` is not a number",
        ),
        (
            "{\"zeff_result\": 1, \"tables\": 0, \"value\": {\"type\": \"List\", \"length\": 2, \"items\": []}}",
            &[],
            "a list does not have the items it counts",
        ),
        (
            "{\"zeff_result\": 1, \"tables\": 0, \"value\": {\"type\": \"Distribution\", \"family\": \"normal\", \"parameters\": [{\"name\": \"rate\", \"value\": 1}]}}",
            &[],
            "no distribution `normal` has these parameters",
        ),
        (
            "{\"zeff_result\": 1, \"tables\": 0, \"value\": {\"type\": \"Distribution\", \"family\": \"cauchy\", \"parameters\": []}}",
            &[],
            "no distribution `cauchy` has these parameters",
        ),
    ] {
        assert_eq!(refused(description, tables), why, "{description}");
    }
    assert_eq!(
        Malformed("x".to_string()).to_string(),
        "not a result of the schema, version 1: x"
    );
}

/// A reader takes the members in any order and any spacing and passes by a member it does
/// not know, so that a member may be added to version 1.
#[test]
fn members_are_read_in_any_order_and_one_not_known_is_passed_by() {
    let frame = &frames()[1];
    let written = write(frame).unwrap();
    let other = "{\"value\":{\"table\":0,\"added_later\":[1,{\"deep\":null}],\"variables\":9,\"rows\":4,\"name\":\"e\",\"type\":\"Frame\"},\"note\":\"from another writer\",\"tables\":1,\"zeff_result\":1}";
    assert!(same(&read(other, &written.tables).unwrap(), frame));
    let record = "{\"zeff_result\": 1, \"tables\": 0, \"value\": {\"fields\": [{\"value\": {\"value\": 1e0, \"type\": \"Float\"}, \"unit\": \"EUR\", \"name\": \"x\"}], \"type\": \"Record\"}}";
    assert!(same(
        &read(record, &[]).unwrap(),
        &Value::Record(vec![("x".to_string(), Value::Float(1.0))])
    ));
}

/// A value may nest 100 deep, to write and to read. Deeper, it is refused either way, and a
/// description that nests deeper still is refused as it is parsed, with the stack whole.
#[test]
fn a_value_nested_too_deeply_is_refused_to_write_and_to_read() {
    let nested = |lists: usize| {
        let mut value = Value::Na;
        for _ in 0..lists {
            value = Value::List(vec![value]);
        }
        value
    };
    let described = |lists: usize| {
        format!(
            "{{\"zeff_result\": 1, \"tables\": 0, \"value\": {}{{\"type\": \"NA\"}}{}}}",
            "{\"type\": \"List\", \"length\": 1, \"items\": [".repeat(lists),
            "]}".repeat(lists)
        )
    };
    assert_eq!(DEEPEST, 100);
    round(&nested(99));
    assert!(same(&read(&described(99), &[]).unwrap(), &nested(99)));
    assert_eq!(write(&nested(100)), Err(NotWritten::Deep));
    assert_eq!(refused(&described(100), &[]), "the value nests too deeply");
    assert_eq!(refused(&described(140), &[]), "the description is not JSON");
    assert_eq!(
        refused(&described(100_000), &[]),
        "the description is not JSON"
    );
    assert_eq!(
        NotWritten::Deep.to_string(),
        "a value nested more than 100 deep is not in the schema of results"
    );
    // A table under a table and a distribution of a distribution nest as a list does.
    let mut table = a_table();
    let mut distribution = Distribution::Family {
        name: "normal",
        params: vec![("mean", 0.0), ("sd", 1.0)],
    };
    for _ in 0..99 {
        let mut outer = a_table();
        outer.more = vec![table];
        table = outer;
        distribution = Distribution::Truncated {
            inner: Box::new(distribution),
            lower: -1.0,
            upper: 1.0,
        };
    }
    // `a_table` has a table under it, so 99 more are 101 deep.
    assert_eq!(write(&Value::Table(table)), Err(NotWritten::Deep));
    round(&Value::Distribution(distribution.clone()));
    let deeper = Distribution::Truncated {
        inner: Box::new(distribution),
        lower: -1.0,
        upper: 1.0,
    };
    assert_eq!(write(&Value::Distribution(deeper)), Err(NotWritten::Deep));
}

#[test]
fn the_files_of_a_result_are_its_description_and_its_tables_and_nothing_else() {
    let table = Value::Table(a_table());
    let written = round(&table);
    let files = written.files().unwrap();
    let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["result.json", "table-0.arrow", "table-1.arrow"]);
    let refused = |files: &[(String, Vec<u8>)]| match read_files(files) {
        Err(Malformed(why)) => why,
        Ok(value) => panic!("read as {value:?}"),
    };
    assert_eq!(refused(&files[1..]), "there is no `result.json`");
    assert_eq!(
        refused(&files[..2]),
        "the description does not count the 1 tables beside it"
    );
    let mut extra = files.clone();
    extra.push(("notes.txt".to_string(), Vec::new()));
    assert_eq!(
        refused(&extra),
        "there is a file that is no part of the result"
    );
    let mut damaged = files.clone();
    damaged[1].1.truncate(40);
    assert!(refused(&damaged).starts_with("table 0 is not an Arrow file: "));
    let mut not_text = files.clone();
    not_text[0].1 = vec![0xff, 0xfe];
    assert_eq!(refused(&not_text), "the description is not text");
    // A table another tool wrote, of a type the engine reads by a change, is not a result's.
    let mut swapped = files.clone();
    swapped.swap(1, 2);
    let (a, b) = (swapped[1].0.clone(), swapped[2].0.clone());
    swapped[1].0 = b;
    swapped[2].0 = a;
    assert!(read_files(&swapped).is_err());
}

/// Every value the examples of the help pages print, and every frame they bind, is written
/// and read back, or is of a kind that a later step writes.
#[test]
fn every_value_the_help_examples_print_is_written_and_read_back() {
    use zeff_engine::examples::fixture_project;
    use zeff_engine::registry::registry;
    let registry = registry().unwrap_or_else(|e| panic!("{e:?}"));
    let (mut written, mut later) = (0usize, std::collections::BTreeMap::new());
    for function in registry.functions() {
        let mut script = String::new();
        for example in &function.doc.examples {
            for line in &example.code {
                script.push_str(line);
                script.push('\n');
            }
        }
        if script.is_empty() {
            continue;
        }
        let (fs, project) = fixture_project();
        let (_, showing) = run_script_showing(
            &fs,
            &project,
            "scripts/main.zeff",
            &script,
            &RunOptions::default(),
            &Control::new(),
            None,
        );
        let mut values: Vec<Value> = showing
            .prints
            .into_iter()
            .flatten()
            .map(|shown| shown.value)
            .collect();
        values.extend(showing.frames.into_iter().map(|(_, f)| Value::Frame(f)));
        for value in &values {
            match write(value) {
                Ok(_) => {
                    round(value);
                    written += 1;
                }
                Err(NotWritten::Later(ty)) => *later.entry(ty).or_insert(0usize) += 1,
                Err(other) => panic!("`{}`: {other}", function.spec.name),
            }
        }
    }
    assert!(written > 1_000, "{written} values written, {later:?}");
    // The kinds left for steps 27b and 27c, and no other.
    for ty in later.keys() {
        assert!(
            ["Fit", "TestResult", "Plot", "Formula", "Dag", "Fn"].contains(ty),
            "{ty}"
        );
    }
}

fn plain() -> impl Strategy<Value = Value> {
    let float = prop_oneof![
        any::<f64>(),
        Just(f64::NAN),
        Just(-0.0),
        Just(f64::INFINITY),
        Just(f64::MIN_POSITIVE / 4.0),
    ];
    prop_oneof![
        Just(Value::Nothing),
        Just(Value::Na),
        any::<bool>().prop_map(Value::Bool),
        any::<i64>().prop_map(Value::Int),
        float.prop_map(Value::Float),
        any::<String>().prop_map(Value::Str),
        any::<i32>().prop_map(Value::Date),
        any::<i64>().prop_map(Value::DateTime),
        "[a-z_]{1,8}".prop_map(Value::Var),
        "[a-z_]{1,8}".prop_map(Value::Word),
    ]
}

fn any_value() -> impl Strategy<Value = Value> {
    plain().prop_recursive(4, 96, 80, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..80).prop_map(Value::List),
            // A long list of one type, with `NA` among its items.
            (
                any::<bool>(),
                prop::collection::vec(any::<Option<i64>>(), 60..90)
            )
                .prop_map(|(floats, items)| Value::List(
                    items
                        .into_iter()
                        .map(|i| match i {
                            None => Value::Na,
                            Some(i) if floats => Value::Float(i as f64 / 3.0),
                            Some(i) => Value::Int(i),
                        })
                        .collect()
                )),
            prop::collection::vec(any::<Option<String>>(), 60..90).prop_map(|items| Value::List(
                items
                    .into_iter()
                    .map(|s| s.map_or(Value::Na, Value::Str))
                    .collect()
            )),
            prop::collection::vec((any::<String>(), inner.clone()), 0..6).prop_map(Value::Record),
            prop::collection::vec((inner.clone(), inner), 0..6).prop_map(Value::Mapping),
        ]
    })
}

fn cases() -> u32 {
    let multiplier: u32 = std::env::var("ZEFF_PROPTEST_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse().ok())
        .unwrap_or(1);
    64 * multiplier
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases()))]

    /// Any value built of the plain kinds, however nested, is read back as itself.
    #[test]
    fn any_plain_value_is_read_back_as_itself(value in any_value()) {
        round(&value);
    }

    /// Any table of text, with rows of any length, is read back as itself.
    #[test]
    fn any_printed_table_is_read_back_as_itself(
        title in any::<String>(),
        names in prop::collection::vec(any::<String>(), 0..5),
        rows in prop::collection::vec(prop::collection::vec(any::<String>(), 0..6), 0..12),
        rules in prop::collection::vec(0usize..20, 0..4),
        after in prop::collection::vec(any::<String>(), 0..3),
    ) {
        let inner = Table {
            title: title.clone(),
            before: after.clone(),
            columns: names.iter().map(|n| (n.clone(), Align::Right)).collect(),
            rows: rows.clone(),
            after: Vec::new(),
            more: Vec::new(),
            rules: Vec::new(),
            behind: None,
        };
        let table = Table {
            title,
            before: Vec::new(),
            columns: names.into_iter().map(|n| (n, Align::Left)).collect(),
            rows,
            after,
            more: vec![inner.clone(), inner],
            rules,
            behind: None,
        };
        round(&Value::Table(table));
    }

    /// A description cut short or with a byte changed is read as some value or refused, and
    /// the engine does not stop.
    #[test]
    fn a_damaged_description_is_read_or_refused(at in any::<prop::sample::Index>(), byte in any::<u8>(), cut in any::<bool>()) {
        let written = write(&Value::Table(a_table())).unwrap();
        let mut bytes = written.description.clone().into_bytes();
        let at = at.index(bytes.len());
        if cut {
            bytes.truncate(at);
        } else {
            bytes[at] = byte;
        }
        if let Ok(description) = String::from_utf8(bytes) {
            let _ = read(&description, &written.tables);
        }
    }
}
