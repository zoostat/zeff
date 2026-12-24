//! The schema of results, version 1 (Engine and Project Specification, section 8.3, point 5;
//! release 0.11.0, step 27): a value written as a description and its tables is read back as
//! the same value, in memory and through its files, and the files are the same bytes however
//! often they are written. Each kind's description is kept as a snapshot, since the page
//! `docs/spec/zeff_result_schema.md` promises its members to other tools.

use proptest::prelude::*;
use std::path::Path;
use std::rc::Rc;
use zeff_columns::{Column, Table as Columns};
use zeff_core::value::{
    Align, Behind, ColumnExpr, Distribution, Failure, FigureFormat, FigureRequest, FigureSize, Fit,
    Frame, FunctionValue, Plot, Table, TestResult, TypeValue, Value,
};
use zeff_engine::control::Control;
use zeff_engine::fs::MemoryFileSystem;
use zeff_engine::project::Project;
use zeff_engine::result_schema::{
    DEEPEST, INLINE_ITEMS, Malformed, NotWritten, State, VERSION, Written, hash, hash_knowing,
    identify, read, read_files, read_with_state, write,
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
        (Value::Fit(x), Value::Fit(y)) => same_fit(x, y),
        (Value::TestResult(x), Value::TestResult(y)) => same_test(x, y),
        (Value::Plot(x), Value::Plot(y)) => same_plot(x, y),
        (Value::Function(x), Value::Function(y)) => {
            let captured = x.captured.len() == y.captured.len()
                && x.captured
                    .iter()
                    .zip(&y.captured)
                    .all(|((i, x), (j, y))| i == j && same(x, y));
            let bare = |f: &FunctionValue| FunctionValue {
                captured: Vec::new(),
                ..f.clone()
            };
            captured && bare(x) == bare(y)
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

/// A frame as its file gives it back. Two frames of the same values print alike for the
/// debugger once both have been through a file, whatever each was cut or gathered from.
fn through_a_file(frame: &Frame) -> Frame {
    let file = zeff_columns::write_arrow_file(&frame.table).unwrap();
    Frame {
        table: Rc::new(zeff_columns::read_arrow_file(&file).unwrap().table),
        name: frame.name.clone(),
    }
}

fn frames_through_files(table: &mut Table) {
    if let Some(behind) = &mut table.behind {
        behind.0 = through_a_file(&behind.0);
    }
    table.more.iter_mut().for_each(frames_through_files);
}

/// Two fits are the same fit: every field, as the debugger prints it, which tells `-0`
/// from `0` and takes any value that is not a number for any other, and the frame each was
/// fitted on. This compares the structures and owes nothing to the schema's own writer.
fn same_fit(a: &Fit, b: &Fit) -> bool {
    let plain = |fit: &Fit| {
        let mut fit = fit.clone();
        if let Some(source) = &mut fit.source {
            source.frame = through_a_file(&source.frame);
        }
        frames_through_files(&mut fit.summary);
        if let Some(instrumented) = &mut fit.instrumented {
            let mut inner = (**instrumented).clone();
            inner.first.iter_mut().for_each(frames_through_files);
            *instrumented = Rc::new(inner);
        }
        format!("{fit:?}")
    };
    let frames = match (&a.source, &b.source) {
        (None, None) => true,
        (Some(a), Some(b)) => same_frame(&a.frame, &b.frame),
        _ => false,
    };
    frames && plain(a) == plain(b)
}

/// Two plots are the same plot: every field, as the debugger prints it, and the frame.
fn same_plot(a: &Plot, b: &Plot) -> bool {
    let plain = |plot: &Plot| {
        let mut plot = plot.clone();
        plot.frame = through_a_file(&plot.frame);
        for layer in &mut plot.layers {
            if let Some(data) = &mut layer.data {
                *data = through_a_file(data);
            }
        }
        frames_through_files(&mut plot.summary);
        format!("{plot:?}")
    };
    same_frame(&a.frame, &b.frame) && plain(a) == plain(b)
}

fn same_test(a: &TestResult, b: &TestResult) -> bool {
    let plain = |test: &TestResult| {
        let mut test = test.clone();
        if let Some(table) = &mut test.table {
            frames_through_files(table);
        }
        format!("{test:?}")
    };
    plain(a) == plain(b)
}

/// Write the value, read it back in memory and through its files, and write what was read:
/// each must be the value, and the files the same bytes.
fn round(value: &Value) -> Written {
    let written = write(value).unwrap_or_else(|e| panic!("{e}: {value:?}"));
    let back = read_with_state(
        &written.description,
        &written.tables,
        written.state.as_ref(),
    )
    .unwrap_or_else(|e| panic!("{e}\n{}", written.description));
    assert!(same(&back, value), "read in memory:\n{back:?}\n{value:?}");
    // The value read back prints as the value did.
    assert_eq!(
        zeff_core::display::show(&back),
        zeff_core::display::show(value)
    );
    let files = written.files().unwrap();
    let of_state = written
        .state
        .as_ref()
        .map_or(0, |state| 1 + state.tables.len());
    assert_eq!(files.len(), written.tables.len() + 1 + of_state);
    // The public files are the first of them and do not change with the state.
    let public = written.public_files().unwrap();
    assert!(public[..] == files[..public.len()]);
    let from_files = read_files(&files).unwrap_or_else(|e| panic!("{e}\n{}", written.description));
    assert!(
        same(&from_files, value),
        "read from files:\n{from_files:?}\n{value:?}"
    );
    // A plot read back gives the same scene and is drawn as the same figure.
    if let (Value::Plot(plot), Value::Plot(back)) = (value, &from_files) {
        assert_eq!(
            zeff_plot::scene::scene(back).to_json(),
            zeff_plot::scene::scene(plot).to_json()
        );
        let request = FigureRequest {
            format: FigureFormat::Svg,
            size: FigureSize::OneColumn,
            notes: true,
        };
        let drawn = |plot: &Plot| plot.figure.map(|writer| (writer.0)(plot, &request));
        assert!(drawn(back) == drawn(plot), "the figure of a plot read back");
    }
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
    // The hash of the value is the hash of the hashes of its public files, each hashed by
    // itself and written as a line: taken of the value, which makes no state, of what was
    // written, and here by hand of the files.
    let mut lines = String::new();
    for (_, bytes) in &public {
        lines.push_str(&zeff_hash::hash_hex(bytes));
        lines.push('\n');
    }
    let by_hand = zeff_hash::hash_hex(lines.as_bytes());
    assert_eq!(hash(value).unwrap(), by_hand, "{}", written.description);
    assert_eq!(written.hash().unwrap(), by_hand);
    assert_eq!(
        hash(&from_files).unwrap(),
        by_hand,
        "of the value read back"
    );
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
        // A range is its two ends, however many items lie between them, and one whose ends
        // are the wrong way round has none (open decision #346).
        ("range", Value::Range(1, 4_000_000_000_000)),
        ("range_empty", Value::Range(5, 2)),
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

/// Formulas, a causal graph, and plots of every sort: a diagram, the shorthands, a
/// layered plot with panels, a scale and a theme, computed layers, fixed shapes and lines,
/// and the plot of a fit.
const KINDS: &str = r#"seed(20261219)
let w = dataset(wages).where(year >= 2020)
let k = 3
print(wage ~ educ + exper^2 + female * union)
print(log(wage) ~ educ + category(year) - 1)
let g = dag {
    ability -> training -> productivity
    ability -> productivity
    training -> tenure -> productivity
    [age, region] -> training
    latent ability
}
print(g)
print(g.plot(exposure: training, outcome: productivity))
print(w.scatter(educ, wage, fit: linear, color: female))
print(plot(w, x: educ, y: wage, color: female).points(alpha: 0.3, jitter: 0.2).facet(by: industry, scales: free_y).scale_y(log).labels(title: "Schooling and wages", y: "wage").theme(minimal))
print(w.histogram(wage, bins: 20))
print(plot(w, x: wage).density())
print(plot(w, x: industry, y: wage).boxplot().coord(flip))
print(plot(w, x: educ, y: wage, shape: female, size: hours).points(color: "steelblue").scale(shape: ["circle", "triangle_open"], size: [1, 4]).hline(at: 25, style: dash_dot).legend(bottom).scale_x(limits: [8, 20], breaks: [8, 12, 16, 20]))
print(w.reg(wage ~ educ + exper + female).coef_plot())
print({m: wage ~ educ, g: g, k: k})
"#;

#[test]
fn formulas_graphs_and_plots_are_read_back() {
    let (fs, project) = project();
    let mut values = values_of(&fs, &project, KINDS);
    assert!(matches!(values.pop(), Some(Value::Frame(_))));
    let mut kinds = std::collections::BTreeMap::<&str, usize>::new();
    for value in &values {
        let written = round(value);
        *kinds.entry(value.type_name()).or_default() += 1;
        match value {
            // A plot is its scene, in the scene's own versioned form, and a state.
            Value::Plot(plot) => {
                assert!(written.state.is_some());
                let scene = zeff_plot::scene::scene(plot).to_json();
                assert!(scene.contains("\"zeff_scene\""));
                assert!(written.description.contains("\"zeff_scene\": "));
                // The scene in the description is the scene, whatever the spacing.
                let bare = |text: &str| -> String {
                    text.chars().filter(|c| !c.is_whitespace()).collect()
                };
                assert!(bare(&written.description).contains(&bare(&scene)));
            }
            // A formula is public as it is written, and its tree is its state.
            Value::Formula(formula) => {
                assert!(written.state.is_some() && written.tables.is_empty());
                assert!(
                    written
                        .description
                        .contains(&format!("\"text\": \"{formula}\""))
                );
            }
            // A graph is public whole.
            Value::Dag(_) => assert!(written.state.is_none() && written.tables.is_empty()),
            Value::Record(_) => assert!(written.state.is_some()),
            other => panic!("{}", other.type_name()),
        }
    }
    assert_eq!(
        kinds.into_iter().collect::<Vec<_>>(),
        [("Dag", 1), ("Formula", 2), ("Plot", 8), ("Record", 1)]
    );
}

/// The kinds a script hands to a function and does not print, made by hand: terms,
/// instruments, a term that is an expression, an expression, and functions, one of them with
/// a frame and a fit among the values it keeps.
fn kinds_by_hand() -> Vec<(&'static str, Value)> {
    let call = ColumnExpr::Call {
        package: "core".to_string(),
        name: "log".to_string(),
        args: vec![Some(ColumnExpr::Var("wage".to_string()))],
        rest: Vec::new(),
        lifted: true,
        returns: "Float".to_string(),
    };
    let ratio = ColumnExpr::Binary {
        op: zeff_core::operators::Op::Div,
        lhs: Box::new(ColumnExpr::Var("educ".to_string())),
        rhs: Box::new(ColumnExpr::Float(2.5)),
    };
    let fit = fits().remove(0);
    let frame = frames().remove(0);
    vec![
        (
            "formula",
            Value::Formula(zeff_testkit::formula(
                "log(wage) ~ educ + exper^2 + female:union - 1",
            )),
        ),
        (
            "terms",
            Value::Terms(zeff_testkit::terms("firm + industry:year")),
        ),
        (
            "instruments",
            Value::Instruments {
                endogenous: zeff_testkit::terms("educ"),
                excluded: zeff_testkit::terms("nearc4 + nearc2"),
                included: zeff_testkit::terms("exper"),
            },
        ),
        (
            "term_expression",
            Value::TermExpr {
                expr: call,
                text: "log(wage)".to_string(),
            },
        ),
        (
            "expression",
            Value::Expr {
                expr: ratio,
                text: "educ / 2.5".to_string(),
            },
        ),
        (
            "function",
            Value::Function(FunctionValue {
                package: Some("stats".to_string()),
                name: "mean".to_string(),
                script: None,
                arity: 1,
                rest: false,
                signature: "mean(x)".to_string(),
                captured: Vec::new(),
            }),
        ),
        (
            "function_of_the_script",
            Value::Function(FunctionValue {
                package: None,
                name: "scaled".to_string(),
                script: Some(2),
                arity: 2,
                rest: true,
                signature: "fn(x, by)".to_string(),
                captured: vec![(4, Value::Int(3)), (9, frame), (11, fit)],
            }),
        ),
    ]
}

/// Each of them is read back as itself, and its description is the stored one. The last
/// is not stored: it holds a fit, whose description step 27b stores.
#[test]
fn the_kinds_a_script_does_not_print_are_read_back_and_described_as_stored() {
    let kinds = kinds_by_hand();
    assert_eq!(kinds.len(), 7);
    for (name, value) in kinds {
        let written = round(&value);
        let stateless = matches!(&value, Value::Function(f) if f.captured.is_empty());
        assert_eq!(written.state.is_none(), stateless, "{name}");
        if name != "function_of_the_script" {
            insta::assert_snapshot!(name, written.description);
        } else {
            assert_eq!(written.tables.len(), 3, "a frame, and a fit's two tables");
        }
    }
    // A graph and a plot of three points, from a script.
    let (fs, project) = project();
    let script = "let d = frame(x = [1, 2, 3], y = [2.5, 1, 4])\nprint(dag {\n    z -> x -> y\n    z -> y\n    u <-> y\n    latent z\n})\nprint(d.scatter(x, y))\n";
    let values = values_of(&fs, &project, script);
    insta::assert_snapshot!("graph", round(&values[0]).description);
    insta::assert_snapshot!("plot", round(&values[1]).description);
}

/// A description of one of these kinds that is not of the schema is refused.
#[test]
fn a_graph_or_a_function_that_is_not_of_the_schema_is_refused() {
    let graph = |nodes: &str, edges: &str, latent: &str| {
        format!(
            "{{\"zeff_result\": 1, \"tables\": 0, \"value\": {{\"type\": \"Dag\", \"nodes\": {nodes}, \"edges\": {edges}, \"latent\": {latent}, \"selected\": []}}}}"
        )
    };
    assert!(
        read(
            &graph(
                "[\"x\", \"y\"]",
                "[{\"from\": \"x\", \"to\": \"y\", \"link\": \"->\"}]",
                "[]"
            ),
            &[]
        )
        .is_ok()
    );
    for (nodes, edges, latent, why) in [
        ("[\"x\", \"x\"]", "[]", "[]", "a graph names a node twice"),
        (
            "[\"x\"]",
            "[{\"from\": \"x\", \"to\": \"y\", \"link\": \"->\"}]",
            "[]",
            "a graph names a node it does not have",
        ),
        (
            "[\"x\"]",
            "[]",
            "[\"z\"]",
            "a graph names a node it does not have",
        ),
        (
            "[\"x\", \"y\"]",
            "[{\"from\": \"x\", \"to\": \"y\", \"link\": \"=>\"}]",
            "[]",
            "a word of Link was expected",
        ),
        ("[\"x\"]", "{}", "[]", "a list of edges was expected"),
    ] {
        assert_eq!(refused(&graph(nodes, edges, latent), &[]), why);
    }
    let function = |rest: &str, script: &str| {
        format!(
            "{{\"zeff_result\": 1, \"tables\": 0, \"value\": {{\"type\": \"Fn\", \"package\": null, \"name\": \"f\", \"signature\": \"f()\", \"arity\": 0, \"rest\": {rest}, \"script\": {script}, \"captured\": []}}}}"
        )
    };
    assert!(read(&function("false", "null"), &[]).is_ok());
    assert!(read(&function("true", "3"), &[]).is_ok());
    assert_eq!(
        refused(&function("0", "null"), &[]),
        "`rest` is not true or false"
    );
    assert_eq!(
        refused(&function("true", "-1"), &[]),
        "`script` is not a count"
    );
    // A formula, terms, an expression and a plot are read with their state, and without
    // it are refused: a term with no state is a term by its name.
    for (name, value) in kinds_by_hand() {
        let written = write(&value).unwrap();
        if written.state.is_some() {
            assert_eq!(
                refused(&written.description, &written.tables),
                "the value has a state, which is not beside it: only the engine that wrote the result reads it whole",
                "{name}"
            );
        }
    }
    let term = "{\"zeff_result\": 1, \"tables\": 0, \"value\": {\"type\": \"Term\", \"name\": \"educ\", \"state\": null}}";
    assert!(matches!(read(term, &[]), Ok(Value::Term(name)) if name == "educ"));
}

/// The sections of the specification's sample script that run whole on the shipped data
/// (sections 7, 10, 12 and 13): every value they print and every frame they bind is written
/// and read back.
#[test]
fn every_value_of_the_sample_script_is_written_and_read_back() {
    let script = include_str!("../../../docs/spec/zeff_samples.zeff");
    let section = |from: &str, to: &str| {
        let start = script.find(from).unwrap_or_else(|| panic!("{from}"));
        let end = script.find(to).unwrap_or_else(|| panic!("{to}"));
        script[start..end].to_string()
    };
    let (fs, project) = project();
    fs.add_file(
        "/p/data/card.csv",
        include_bytes!("../../../tests/reference/data/card.csv").as_slice(),
    );
    let sections = [
        section("// # 7. Instrumental variables", "// # 8. "),
        format!(
            "let wages = dataset(wages)\n{}",
            section("// # 10. Binary outcomes", "// # 11.")
        ),
        section("// # 12. Reliability of a survey scale", "// # 13.")
            .replace("import(\"data/engagement.csv\")", "dataset(engagement)"),
        section(
            "// # 13. Causal graph: check the model against its assumptions",
            "// # 14.",
        )
        .replace(
            "import(\"data/staff.csv\")",
            "dataset(staff).add(firm = site)",
        ),
    ];
    let mut kinds = std::collections::BTreeMap::<&str, usize>::new();
    for text in &sections {
        for value in values_of(&fs, &project, text) {
            round(&value);
            *kinds.entry(value.type_name()).or_default() += 1;
        }
    }
    // Frames, tables and test results at the least: the fits of these sections are bound
    // and not printed.
    assert!(kinds["Frame"] >= 6 && kinds["TestResult"] >= 5, "{kinds:?}");
}

/// Every kind of fit and of test result, with what the engine's own tests of fits try by
/// hand: fixed effects, one and several, each type of weight, clusters, instruments with
/// their first stages, the two links, and the tests that leave something for a call that
/// follows them.
const FITS: &str = r#"let w = dataset(wages).where(year >= 2019)
let plain = w.reg(log(wage) ~ educ + exper + female)
print(plain)
print(w.reg(log(wage) ~ educ + exper^2 + female * union + industry, se: robust))
print(w.reg(wage ~ educ + exper, fe: firm, cluster: firm))
print(w.reg(wage ~ educ + exper, fe: firm + year, weights: hours, weight_type: analytic))
print(w.reg(wage ~ educ + exper + category(year), weights: educ, weight_type: frequency, se: hc3))
print(w.ivreg(log(wage) ~ educ + exper, instruments: educ ~ age, se: robust))
print(w.ivreg(log(wage) ~ educ + exper, instruments: educ ~ age + hours, fe: year, cluster: worker, first: true))
let lg = w.glm(union ~ educ + exper + female, family: binomial)
print(lg)
print(w.glm(union ~ educ + exper + industry, family: binomial, link: probit, cluster: worker, weights: hours))
print(w.t_test(wage, group: female))
print(w.t_test(wage, mu: 25))
print(w.anova(wage, group: industry))
print(w.anova(wage ~ industry * female))
print(plain.margins(educ))
print(lg.margins(educ))
print(lg.curve(type: roc))
print(w.chi2_test(union, female))
print(w.wilcoxon_test(wage, group: female))
print(plain.test(educ == 0.1))
print(w.variance_test(wage, group: female))
print(w.proportion_test(union, p: 0.2))
print(w.kruskal_test(wage, group: industry))
print(w.fisher_test(union, female))
print(w.add(a = union == 1, b = exper > 8).mcnemar_test(a, b))
print(w.ks_test(wage, dist.normal(mean: 27, sd: 14)))
print(w.anova(wage, group: industry).posthoc())
print(plain.derive(ratio = educ / exper))
print([plain, lg])
print({first: plain, test: w.t_test(wage, mu: 25), n: 3})
"#;

fn fits() -> Vec<Value> {
    let (fs, project) = project();
    let mut values = values_of(&fs, &project, FITS);
    // The frame `w` comes last and is not one of them.
    assert!(matches!(values.pop(), Some(Value::Frame(_))));
    values
}

#[test]
fn every_kind_of_fit_and_test_is_read_back_field_by_field() {
    let values = fits();
    assert_eq!(values.len(), 29);
    let (mut fitted, mut tested, mut with_state) = (0, 0, 0);
    let mut kinds = std::collections::BTreeSet::new();
    for value in &values {
        let written = round(value);
        match value {
            Value::Fit(fit) => {
                fitted += 1;
                kinds.insert(fit.kind);
                // A fit always has a state, and its coefficient table is the first table.
                assert!(written.state.is_some());
                let coefficients = &written.tables[0];
                assert_eq!(coefficients.rows(), fit.terms.len());
                assert_eq!(
                    coefficients.names(),
                    [
                        "term",
                        "estimate",
                        "std_error",
                        "statistic",
                        "p_value",
                        "ci_lower",
                        "ci_upper"
                    ]
                );
                let estimates: Vec<f64> = coefficients
                    .column("estimate")
                    .unwrap()
                    .as_floats()
                    .unwrap()
                    .map(|x| x.unwrap_or(f64::NAN))
                    .collect();
                assert!(
                    estimates
                        .iter()
                        .zip(&fit.estimates)
                        .all(|(a, b)| a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan()))
                );
            }
            Value::TestResult(test) => {
                tested += 1;
                // A test has a state exactly when it leaves something for a later call.
                assert_eq!(written.state.is_some(), test.follow_up.is_some());
                with_state += usize::from(test.follow_up.is_some());
            }
            Value::List(_) | Value::Record(_) => assert!(written.state.is_some()),
            // What a call on a fit or a test prints, which has no state.
            Value::Table(_) => assert!(written.state.is_none()),
            other => panic!("{}", other.type_name()),
        }
    }
    assert_eq!(
        kinds.into_iter().collect::<Vec<_>>(),
        ["GlmFit", "IvFit", "RegFit"]
    );
    assert!(fitted >= 9, "{fitted} fits");
    assert!(tested >= 15, "{tested} tests");
    assert!(with_state >= 4, "{with_state} tests with a state");
}

struct NoFiles;

impl zeff_core::runtime::Files for NoFiles {
    fn read(
        &self,
        _: &str,
        _: zeff_diagnostics::Span,
        name: &str,
    ) -> Result<Vec<u8>, zeff_core::runtime::Fail> {
        unreachable!("no file is read: {name}")
    }
}

/// What a method gives on `receiver` with the arguments named in `more` and every other left
/// out: the value or the error it stops with, and what it prints and notes.
fn called(
    function: &zeff_core::runtime::Function,
    receiver: &Value,
    more: &[(&str, Value)],
) -> (Result<Value, String>, String) {
    use zeff_diagnostics::{Source, Sources, Span};
    let script = "let x = fit.method()\n";
    let mut output = String::new();
    let mut messages = Vec::new();
    let mut random = zeff_core::runtime::Randomness::default();
    let mut sources = Sources::new();
    sources.add(Source::new("t.zeff", script));
    let mut values = vec![None; function.spec.params.len()];
    values[0] = Some(receiver.clone());
    for (name, value) in more {
        let at = function.spec.params.iter().position(|p| p.name == *name);
        values[at.expect("a parameter of the method")] = Some(value.clone());
    }
    let mut ctx = zeff_core::runtime::CallContext {
        files: &NoFiles,
        script: "t.zeff",
        text: script,
        columns_used: Vec::new(),
        frame: None,
        group_rows: None,
        callee_span: Span::new(12, 18),
        arg_spans: vec![Some(Span::new(8, 11)); values.len()],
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
    let outcome = (function.body)(
        &mut ctx,
        zeff_core::runtime::Args {
            values,
            rest: Vec::new(),
            definitions: Vec::new(),
        },
    )
    .map_err(|e| e.render(&sources));
    let notes: Vec<String> = messages.iter().map(|m| format!("{m:?}")).collect();
    (outcome, format!("{output}\n{}", notes.join("\n")))
}

/// Every method of the result interface that can be called on a fit or a test with no
/// further argument gives, on the value read back from its files, what it gives on the
/// value itself: the same value or the same refusal, the same print and the same notes.
#[test]
fn every_method_gives_the_same_on_the_value_read_back() {
    let methods: Vec<zeff_core::runtime::Function> = zeff_engine::registry::functions()
        .into_iter()
        .filter(|f| {
            f.spec.method
                && f.spec
                    .params
                    .iter()
                    .skip(1)
                    .all(|p| p.default.is_some() || p.option)
        })
        .collect();
    let mut calls = std::collections::BTreeMap::<&str, (usize, usize)>::new();
    for value in fits() {
        let on = match &value {
            Value::Fit(fit) => fit.kind,
            Value::TestResult(_) => "TestResult",
            _ => continue,
        };
        let back = read_files(&write(&value).unwrap().files().unwrap()).unwrap();
        for function in &methods {
            // The types a method is on are written `RegFit | GlmFit`, `TestResult`, or
            // `Result` for every fit and test.
            let receiver = function.spec.on();
            let takes = receiver
                .split(|c: char| !c.is_alphanumeric())
                .any(|ty| ty == on || ty == "Result");
            if !takes {
                continue;
            }
            let name = function.spec.name;
            // The two methods that need an argument: the frame to predict for, which is the
            // frame the fit was made on, and the type of a curve.
            let more = match (name, &value) {
                ("predict", Value::Fit(fit)) => {
                    let frame = fit.source.as_ref().unwrap().frame.clone();
                    vec![("newdata", Value::Frame(frame))]
                }
                ("curve", _) => vec![("type", Value::Word("roc".to_string()))],
                _ => Vec::new(),
            };
            let (given, printed) = called(function, &value, &more);
            let (given_back, printed_back) = called(function, &back, &more);
            match (&given, &given_back) {
                (Ok(a), Ok(b)) => assert!(
                    same(a, b) && zeff_core::display::show(a) == zeff_core::display::show(b),
                    "`{name}` on a {on}:\n{a:?}\n{b:?}"
                ),
                (Err(a), Err(b)) => assert_eq!(a, b, "`{name}` on a {on}"),
                _ => panic!("`{name}` on a {on}: {given:?}\n{given_back:?}"),
            }
            assert_eq!(printed, printed_back, "`{name}` on a {on}");
            let count = calls.entry(name).or_default();
            count.0 += 1;
            count.1 += usize::from(given.is_ok());
        }
    }
    // Thirty-five methods, and those that every fit and test answers answered each time.
    assert_eq!(calls.len(), 35, "{calls:?}");
    for name in [
        "summary",
        "estimates",
        "std_errors",
        "p_values",
        "ci",
        "coef",
        "vcov",
        "fit_measures",
        "fitted",
        "residuals",
        "n_obs",
    ] {
        assert_eq!(calls[name], (26, 26), "{name}");
    }
    assert_eq!(calls["predict"], (26, 9));
    assert_eq!(calls["curve"], (2, 2));
    assert_eq!(calls["first_stage"], (2, 2));
    assert_eq!(calls["posthoc"], (17, 2));
    assert_eq!(calls["margins"], (7, 5));
}

/// The description of a fit and of a test result. The state is the engine's own and is
/// not a part of the schema, so it is not stored here.
#[test]
fn the_description_of_a_fit_and_of_a_test() {
    let values = fits();
    let fit = round(&values[2]);
    insta::assert_snapshot!("fit", fit.description);
    let test = values
        .iter()
        .find(|value| matches!(value, Value::TestResult(test) if test.follow_up.is_none()))
        .unwrap();
    let written = round(test);
    assert!(written.state.is_none());
    insta::assert_snapshot!("test", written.description);
    // Without a state the test is read by any reader of the schema.
    assert!(same(
        &read(&written.description, &written.tables).unwrap(),
        test
    ));
}

/// The state is read by the engine that wrote it, and a result whose state is missing,
/// another version's or not its own is refused and says why.
#[test]
fn a_state_that_is_missing_or_another_engines_is_refused() {
    let values = fits();
    let written = write(&values[0]).unwrap();
    let state = written.state.clone().unwrap();
    let refused =
        |state: Option<&State>| match read_with_state(&written.description, &written.tables, state)
        {
            Err(Malformed(why)) => why,
            Ok(_) => panic!("read"),
        };
    assert_eq!(
        refused(None),
        "the value has a state, which is not beside it: only the engine that wrote the result reads it whole"
    );
    let version = format!("\"zeff_state\": \"{}\"", zeff_engine::VERSION);
    assert!(
        state
            .description
            .starts_with(&format!("{{\n  {version},\n"))
    );
    let with = |description: String| State {
        description,
        tables: state.tables.clone(),
    };
    assert_eq!(
        refused(Some(&with(
            state
                .description
                .replace(&version, "\"zeff_state\": \"0.10.0\"")
        ))),
        "the state was written by Zeff 0.10.0, and only that version reads it"
    );
    assert_eq!(
        refused(Some(&with("{}".to_string()))),
        "the state has no `zeff_state`"
    );
    assert_eq!(
        refused(Some(&with("not json".to_string()))),
        "the state is not JSON"
    );
    let fewer = State {
        description: state.description.clone(),
        tables: state.tables[1..].to_vec(),
    };
    assert_eq!(
        refused(Some(&fewer)),
        format!(
            "the state does not count the {} tables beside it",
            state.tables.len() - 1
        )
    );
    // A state with a value no part of the result names, and a value named twice.
    let two = write(&Value::List(vec![values[0].clone(), values[0].clone()])).unwrap();
    assert_eq!(
        match read_with_state(&written.description, &written.tables, two.state.as_ref()) {
            Err(Malformed(why)) => why,
            Ok(_) => panic!("read"),
        },
        "value 1 of the state belongs to no part of the value"
    );
    let twice = two.description.replace("\"state\": 1", "\"state\": 0");
    assert_ne!(twice, two.description);
    assert_eq!(
        match read_with_state(&twice, &two.tables, two.state.as_ref()) {
            Err(Malformed(why)) => why,
            Ok(_) => panic!("read"),
        },
        "value 0 of the state is named twice"
    );
    // The files of a fit are its public files, then its state.
    let files = written.files().unwrap();
    let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names[..3],
        ["result.json", "table-0.arrow", "table-1.arrow"]
    );
    assert!(names.contains(&"state.json") && names.contains(&"state-0.arrow"));
    // Without the state's files the public files still describe the fit, and are not read
    // back as one.
    let public = written.public_files().unwrap();
    assert!(read_files(&public).is_err());
    let mut without_a_table = files.clone();
    without_a_table.pop();
    assert!(read_files(&without_a_table).is_err());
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
///
/// The test is run on a stack of the size `zeff run` gives a script, as a result is written and
/// read outside the tests: on the small stack of a test's own thread, the unoptimised build
/// that coverage is measured on ran out of room at this depth (release 0.11.0, step 66b).
#[test]
fn a_value_nested_too_deeply_is_refused_to_write_and_to_read() {
    let run = std::thread::Builder::new()
        .stack_size(zeff_engine::worker::STACK_SIZE)
        .spawn(the_deepest_value_and_one_deeper)
        .expect("the thread starts");
    if let Err(stopped) = run.join() {
        std::panic::resume_unwind(stopped);
    }
}

fn the_deepest_value_and_one_deeper() {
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

/// A table whose hash is known is not made into its file again: the hash known stands in
/// its place, and the frame's own table is the first of the result's.
#[test]
fn a_table_whose_hash_is_known_is_not_made_again() {
    for value in frames() {
        let Value::Frame(frame) = &value else {
            panic!("a frame");
        };
        let plain = hash_knowing(&value, &|_| None).unwrap();
        assert_eq!(plain.hash, hash(&value).unwrap());
        assert_eq!(plain.tables.len(), 1);
        let file = zeff_columns::write_arrow_file(&frame.table).unwrap();
        assert_eq!(plain.tables[0], zeff_hash::hash_hex(&file));
        assert_eq!(plain.bytes, file.len() as u64);
        // Known by the frame's own table, the hash is the same and no byte is made.
        let known = hash_knowing(&value, &|table| {
            table
                .is_the_table(&frame.table)
                .then(|| plain.tables[0].clone())
        })
        .unwrap();
        assert_eq!((known.hash.as_str(), known.bytes), (plain.hash.as_str(), 0));
        // Another hash for the table is another hash for the result: it is the table's
        // hash that stands in the result's, whoever took it.
        let other = hash_knowing(&value, &|_| Some("0".repeat(64))).unwrap();
        assert_ne!(other.hash, plain.hash);
        assert_eq!(other.tables, ["0".repeat(64)]);
    }
    // A value with several tables: each is asked for, in the order of the files.
    let table = Value::Table(a_table());
    let asked = std::cell::RefCell::new(0);
    let hashed = hash_knowing(&table, &|_| {
        *asked.borrow_mut() += 1;
        None
    })
    .unwrap();
    assert_eq!((*asked.borrow(), hashed.tables.len()), (2, 2));
    let files = write(&table).unwrap().public_files().unwrap();
    for (hash, (name, bytes)) in hashed.tables.iter().zip(&files[1..]) {
        assert_eq!(hash, &zeff_hash::hash_hex(bytes), "{name}");
    }
}

/// Every value the examples of the help pages print, and every frame they bind, is written
/// and read back.
#[test]
fn every_value_the_help_examples_print_is_written_and_read_back() {
    use zeff_engine::examples::fixture_project;
    use zeff_engine::registry::registry;
    let registry = registry().unwrap_or_else(|e| panic!("{e:?}"));
    let mut written = std::collections::BTreeMap::<&str, usize>::new();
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
            round(value);
            *written.entry(value.type_name()).or_default() += 1;
        }
    }
    // More than 1,500 values, of every kind a script prints.
    assert!(written.values().sum::<usize>() > 1_500, "{written:?}");
    for kind in [
        "Bool",
        "Column",
        "Dag",
        "Date",
        "DateTime",
        "Distribution",
        "Failed",
        "Float",
        "Formula",
        "Frame",
        "GlmFit",
        "Int",
        "IvFit",
        "List",
        "Mapping",
        "NA",
        "Plot",
        "Record",
        "RegFit",
        "Str",
        "Table",
        "TestResult",
        "Vars",
    ] {
        assert!(written.contains_key(kind), "{kind}: {written:?}");
    }
    assert!(written["Plot"] >= 222, "{written:?}");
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

// ----- The identity of a value (step 30) -----

/// The identity of a value, with no table known beforehand.
fn identity_of(value: &Value) -> zeff_engine::result_schema::Identity {
    identify(value, &|_| None).unwrap().identity
}

#[test]
fn the_identity_of_a_value_is_taken_with_its_hash_and_is_its_own() {
    let mut kinds = every_kind();
    kinds.extend(kinds_by_hand());
    kinds.extend(fits().into_iter().map(|value| ("a fit or a test", value)));
    let mut by_hash: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for (kind, value) in &kinds {
        let identified = identify(value, &|_| None).unwrap();
        // The hash taken on the way is the hash of the result.
        assert_eq!(identified.public.hash, hash(value).unwrap(), "{kind}");
        // The same value has the same identity, taken twice and of a copy.
        assert_eq!(identity_of(value), identified.identity, "{kind}");
        assert_eq!(identity_of(&value.clone()), identified.identity, "{kind}");
        assert_eq!(identified.identity.hash.len(), 64);
        // The identity is no hash of the public files alone.
        assert_ne!(identified.identity.hash, identified.public.hash, "{kind}");
        // The same public files met twice: a value with no state is then the same value.
        // One with a state may be another, as the test of the two fits below shows.
        if let Some(of) = by_hash.insert(
            identified.public.hash.clone(),
            identified.identity.hash.clone(),
        ) && write(value).unwrap().state.is_none()
        {
            assert_eq!(of, identified.identity.hash, "{kind}");
        }
        // Only a failure and a function hold a place of the script.
        assert_eq!(
            identified.identity.placed,
            matches!(value, Value::Failed(_) | Value::Function(_)),
            "{kind}"
        );
    }
    // Two values with other public files have other identities.
    let distinct: std::collections::HashSet<&String> = by_hash.values().collect();
    assert_eq!(distinct.len(), by_hash.len());
    assert!(by_hash.len() > 40);
}

#[test]
fn a_failure_or_a_function_inside_a_value_marks_it() {
    let failure = Value::Failed(Failure {
        code: "Z0801".to_string(),
        message: "no rows".to_string(),
        line: 12,
        file: None,
    });
    let function = Value::Function(FunctionValue {
        package: Some("core".to_string()),
        name: "sqrt".to_string(),
        script: None,
        arity: 1,
        rest: false,
        signature: "sqrt(x)".to_string(),
        captured: Vec::new(),
    });
    for inner in [&failure, &function] {
        assert!(identity_of(inner).placed);
        assert!(identity_of(&Value::List(vec![Value::Int(1), inner.clone()])).placed);
        assert!(
            identity_of(&Value::Record(vec![(
                "kept".to_string(),
                Value::List(vec![inner.clone()])
            )]))
            .placed
        );
        assert!(identity_of(&Value::Mapping(vec![(Value::Int(1), inner.clone())])).placed);
    }
    assert!(
        !identity_of(&Value::List(vec![
            Value::Int(1),
            Value::Str("a".to_string())
        ]))
        .placed
    );
    assert!(
        !identity_of(&Value::Record(vec![(
            "kept".to_string(),
            Value::Float(1.5)
        )]))
        .placed
    );
    // The line of a failure is part of what it is.
    let later = Value::Failed(Failure {
        code: "Z0801".to_string(),
        message: "no rows".to_string(),
        line: 13,
        file: None,
    });
    assert_ne!(identity_of(&failure).hash, identity_of(&later).hash);
}

#[test]
fn the_identity_of_a_fit_covers_the_frame_it_was_fitted_on() {
    let (fs, project) = project();
    // Two frames that differ in a variable the model does not name.
    let script = "let d = frame(y = [1.0, 2.0, 4.0, 3.0, 6.0], x = [1.0, 2.0, 3.0, 4.0, 5.0], z = [1, 2, 3, 4, 5])\n\
                  let e = d.add(z = z * 2)\n\
                  print(d.reg(y ~ x))\n\
                  print(e.reg(y ~ x))\n\
                  print(d.reg(y ~ x))\n";
    let values = values_of(&fs, &project, script);
    let (one, two, again) = (&values[0], &values[1], &values[2]);
    assert!(matches!(one, Value::Fit(_)) && matches!(two, Value::Fit(_)));
    // What the two fits say is the same to the byte, and they are not the same value: a
    // statement that reads one may ask for the frame, as `predict` and `residuals` do.
    assert_eq!(hash(one).unwrap(), hash(two).unwrap());
    assert_ne!(identity_of(one).hash, identity_of(two).hash);
    // The same fit made twice is the same value.
    assert_eq!(identity_of(one).hash, identity_of(again).hash);
    // A table whose hash is known is not made into its file again, and the identity is
    // the one taken without that knowledge.
    let Value::Frame(d) = &values[3] else {
        panic!("the frame `d` follows the fits")
    };
    let of_d = hash_knowing(&Value::Frame(d.clone()), &|_| None)
        .unwrap()
        .tables[0]
        .clone();
    let unknown = identify(one, &|_| None).unwrap();
    let known = identify(one, &|table| {
        d.table.is_the_table(table).then(|| of_d.clone())
    })
    .unwrap();
    assert_eq!(known.identity, unknown.identity);
    assert!(known.state_bytes < unknown.state_bytes);
    assert!(unknown.state_bytes > 0);
}
