//! The model matrix (Language Reference, section 7.2; release 0.4.0, step 8): against R's
//! `model.matrix` on the shipped `wages`, `wages_large` and the edge-case files, the columns
//! matched by name (`tests/reference/r/design.json`); the edge cases; the properties of
//! expansion, row order, duplicates and block size; and every note and error.

use proptest::prelude::*;
use serde_json::Value as Json;
use zeff_columns::{Column, Table};
use zeff_core::runtime::{CallContext, Fail, Files, Randomness};
use zeff_core::value::Frame;
use zeff_data::csv::{CsvOptions, read_csv};
use zeff_diagnostics::{Diagnostic, Source, Sources, Span};
use zeff_numeric::order::WeightKind;
use zeff_results::design::{Design, orthonormal_polynomials};
use zeff_testkit::{formula, root};

struct NoFiles;

impl Files for NoFiles {
    fn read(&self, _: &str, _: Span, _: &str) -> Result<Vec<u8>, Fail> {
        unreachable!("a design reads no file")
    }
}

/// The design of a formula on a table, with the messages raised, or the error rendered.
fn build(table: &Table, text: &str, extra: &[&str]) -> Result<(Design, Vec<String>), String> {
    let f = formula(text);
    let mut output = String::new();
    let mut messages: Vec<Diagnostic> = Vec::new();
    let mut random = Randomness::default();
    let script = format!("let d = {text}\n");
    let mut sources = Sources::new();
    sources.add(Source::new("t.zeff", &script));
    let mut ctx = CallContext {
        files: &NoFiles,
        script: "t.zeff",
        text: &script,
        columns_used: Vec::new(),
        frame: None,
        group_rows: None,
        callee_span: Span::new(8, 8 + text.len()),
        arg_spans: Vec::new(),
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
    let result = Design::build(&mut ctx, &Frame::new(table.clone()), &f, extra);
    let rendered: Vec<String> = messages.iter().map(|m| m.render(&sources)).collect();
    match result {
        Ok(design) => Ok((design, rendered)),
        Err(e) => Err(e.render(&sources)),
    }
}

/// The design of a formula on a table with the weights of `name`, of `kind`, as `reg` builds
/// it, or the error rendered.
fn build_weighted(
    table: &Table,
    text: &str,
    name: &str,
    kind: WeightKind,
) -> Result<Design, String> {
    let f = formula(text);
    let mut output = String::new();
    let mut messages: Vec<Diagnostic> = Vec::new();
    let mut random = Randomness::default();
    let script = format!("let d = {text}\n");
    let mut sources = Sources::new();
    sources.add(Source::new("t.zeff", &script));
    let mut ctx = CallContext {
        files: &NoFiles,
        script: "t.zeff",
        text: &script,
        columns_used: Vec::new(),
        frame: None,
        group_rows: None,
        callee_span: Span::new(8, 8 + text.len()),
        arg_spans: Vec::new(),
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
    let frame = Frame::new(table.clone());
    Design::build(&mut ctx, &frame, &f, &[name])
        .and_then(|d| d.weighted(&mut ctx, &frame, name, kind))
        .map_err(|e| e.render(&sources))
}

/// A test dataset read as `import` reads it.
fn dataset(file: &str) -> Table {
    let path = root().join("tests/datasets").join(format!("{file}.csv"));
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    read_csv(&bytes, &CsvOptions::default())
        .unwrap_or_else(|e| panic!("{file}: {e:?}"))
        .table
}

fn table_of(name: &str) -> Table {
    match name {
        "wages" => zeff_datasets::table("wages").expect("the shipped wages"),
        other => dataset(other),
    }
}

/// The reference file of the designs: R's `model.matrix`.
const REFERENCE: &str = "r/design.json";

fn reference() -> Json {
    let text = std::fs::read_to_string(root().join("tests/reference").join(REFERENCE)).unwrap();
    serde_json::from_str(&text).unwrap()
}

/// Enters an edge case of `function`, which the test has just asserted, in the validation
/// record: the case in a few words, and what building the design does with it.
fn edge(function: &str, case: &str, outcome: &str) {
    zeff_validation::check(function, REFERENCE, "edge cases").edge(case, outcome);
}

fn number(value: &Json) -> f64 {
    let text = value.as_str().unwrap();
    match text {
        "NA" => f64::NAN,
        "Inf" => f64::INFINITY,
        "-Inf" => f64::NEG_INFINITY,
        t => t.parse().unwrap(),
    }
}

fn floats(values: &[Option<f64>]) -> Column {
    Column::floats(values.iter().copied()).0
}

fn categories(levels: &[&str], codes: &[Option<i32>]) -> Column {
    Column::categories(
        levels.iter().map(|l| (*l).to_string()).collect(),
        codes.iter().copied(),
    )
    .unwrap()
}

fn table(columns: Vec<(&str, Column)>) -> Table {
    Table::new(
        columns
            .into_iter()
            .map(|(n, c)| (n.to_string(), c))
            .collect(),
    )
    .unwrap()
}

/// A design's shape for a snapshot: the columns, the rows, the counts and the notes.
fn shape(design: &Design, messages: &[String]) -> String {
    let mut out = format!(
        "columns: {}\nrows used: {}; dropped: {}",
        design.names.join(" | "),
        design.n(),
        design.dropped
    );
    if !design.dropped_in.is_empty() {
        out.push_str(&format!(
            " ({})",
            design
                .dropped_in
                .iter()
                .map(|(n, c)| format!("{n} {c}"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    for note in &design.notes {
        out.push_str(&format!("\nnote: {note}"));
    }
    for message in messages {
        out.push_str(&format!("\n{}", message.trim_end()));
    }
    out
}

// ----- the reference: R's model.matrix -----

#[test]
fn designs_agree_with_r() {
    let json = reference();
    for (name, case) in json["cases"].as_object().unwrap() {
        let data = case["data"].as_str().unwrap();
        let table = table_of(data);
        let text = case["formula"].as_str().unwrap();
        let (design, _) = build(&table, text, &[]).unwrap_or_else(|e| panic!("{name}: {e}"));
        // The validation record, on the case's data. This is the matrix `reg` fits on and
        // `design` gives back as a frame, so the columns and their cells are entered under
        // both; where the formula calls `interact`, the set of columns and the cells of the
        // interactions under it too. The rows used are `reg`'s count. What is measured and
        // not identical (a polynomial contrast, a sum the test takes in its own order) is
        // entered under `reg` alone, whose class has a tolerance: `design` and `interact`
        // are of the exact class.
        let of_reg = zeff_validation::check("reg", REFERENCE, data);
        let of_design = zeff_validation::check("design", REFERENCE, data);
        let of_interact = text
            .contains("interact(")
            .then(|| zeff_validation::check("interact", REFERENCE, data));
        let rows_used = case["rows_used"]
            .as_u64()
            .or_else(|| case["rows_used"].as_str().and_then(|s| s.parse().ok()))
            .unwrap_or_else(|| panic!("{name}: rows_used {}", case["rows_used"]));
        of_reg.same(
            &format!("{name}: the rows used"),
            &(design.n() as u64),
            &rows_used,
        );
        let expected = case["columns"].as_object().unwrap();
        let mut zeff_names = design.names.clone();
        zeff_names.sort();
        let mut r_names: Vec<String> = expected.keys().cloned().collect();
        r_names.sort();
        for record in [Some(&of_reg), Some(&of_design), of_interact.as_ref()]
            .into_iter()
            .flatten()
        {
            record.same(&format!("{name}: the columns"), &zeff_names, &r_names);
        }
        let matrix = design.matrix();
        for (j, column) in design.names.iter().enumerate() {
            let values = matrix.column(j);
            let wanted = expected
                .get(column)
                .unwrap_or_else(|| panic!("{name}: R has no column `{column}`"));
            // Polynomial contrasts come from R's QR and from Zeff's Gram–Schmidt, each with its
            // rounding at the high degrees (a few parts in 10^14 at degree 8 of 11): compared
            // within 1e-12; everything else is exact.
            let tolerance = if column.contains("=linear")
                || column.contains("=quadratic")
                || column.contains("=cubic")
                || column.contains("=degree")
            {
                1e-12
            } else {
                0.0
            };
            let mut identical = 0;
            for (i, v) in wanted["first_20"].as_array().unwrap().iter().enumerate() {
                let r = number(v);
                let z = values[i];
                if tolerance == 0.0 {
                    assert!(
                        z == r,
                        "{name}: column {column}, row {}: Zeff {z:e}, R {r:e}",
                        i + 1
                    );
                    identical += 1;
                } else {
                    held(
                        &of_reg,
                        &format!("{name}: column {column}, row {}", i + 1),
                        z,
                        r,
                        tolerance,
                    );
                }
            }
            if identical > 0 {
                let what = format!("{name}: column {column}: its first rows, cell for cell");
                of_reg.agreed(&what, identical);
                of_design.agreed(&what, identical);
                // Of the columns of a formula with `interact`, the interactions are its work.
                if let Some(record) = of_interact.as_ref().filter(|_| column.contains(':')) {
                    record.agreed(&what, identical);
                }
            }
            let sum: f64 = values.iter().sum();
            let r_sum = number(&wanted["sum"]);
            held(
                &of_reg,
                &format!("{name}: column {column}: its sum"),
                sum,
                r_sum,
                1e-11,
            );
            let squares: f64 = values.iter().map(|v| v * v).sum();
            let r_squares = number(&wanted["sum_squares"]);
            held(
                &of_reg,
                &format!("{name}: column {column}: its sum of squares"),
                squares,
                r_squares,
                1e-11,
            );
        }
    }
}

/// Holds a figure of the engine to R's within `tolerance · max(|theirs|, 1)`, as this file
/// always has, and enters it in the validation record under `record`: relative for a
/// reference of one or more in size and absolute below one, never both at once. Neither
/// figure may be missing or infinite, which the comparison never let through.
#[track_caller]
fn held(record: &zeff_validation::Check, what: &str, ours: f64, theirs: f64, tolerance: f64) {
    assert!(
        ours.is_finite() && theirs.is_finite(),
        "{what}: Zeff {ours:e}, R {theirs:e}"
    );
    let (relative, absolute) = if theirs.abs() >= 1.0 {
        (tolerance, 0.0)
    } else {
        (0.0, tolerance)
    };
    record.close(what, ours, theirs, relative, absolute);
}

#[test]
fn the_polynomial_contrasts_are_orthonormal_and_r_shaped() {
    for k in 2..12 {
        let p = orthonormal_polynomials(k);
        assert_eq!(p.len(), k - 1);
        for (a, pa) in p.iter().enumerate() {
            let norm: f64 = pa.iter().map(|v| v * v).sum();
            assert!(
                (norm - 1.0).abs() < 1e-14,
                "k {k}, degree {}: norm {norm}",
                a + 1
            );
            let mean: f64 = pa.iter().sum();
            assert!(mean.abs() < 1e-14, "k {k}, degree {}: sum {mean}", a + 1);
            for pb in &p[a + 1..] {
                let dot: f64 = pa.iter().zip(pb).map(|(x, y)| x * y).sum();
                assert!(dot.abs() < 1e-14, "k {k}: not orthogonal, {dot}");
            }
            // The leading coefficient is positive: the top level's value has the sign of R's.
            assert!(pa[k - 1] > 0.0, "k {k}, degree {}: {pa:?}", a + 1);
        }
    }
    // contr.poly(4) of R, as types.json keeps it.
    let types: Json = serde_json::from_str(
        &std::fs::read_to_string(root().join("tests/reference/r/types.json")).unwrap(),
    )
    .unwrap();
    let r: Vec<Vec<f64>> = types["contrasts"]["poly"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row.as_array().unwrap().iter().map(number).collect())
        .collect();
    let p = orthonormal_polynomials(4);
    // The coding of `category(x, contrast: poly)` in the matrix `reg` fits on: entered in the
    // validation record under `reg`, the case named as R names it.
    let record = zeff_validation::check("reg", "r/types.json", "contr.poly of four levels");
    for (level, row) in r.iter().enumerate() {
        for (degree, value) in row.iter().enumerate() {
            assert!(
                (p[degree][level] - value).abs() < 2e-15,
                "level {level}, degree {degree}: {} against R's {value}",
                p[degree][level]
            );
            record.close(
                &format!("level {}, degree {}", level + 1, degree + 1),
                p[degree][level],
                *value,
                0.0,
                2e-15,
            );
        }
    }
}

// ----- edge cases -----

#[test]
fn edge_cases() {
    let one_level = table(vec![
        ("y", floats(&[Some(1.0), Some(2.0), Some(3.0)])),
        ("g", categories(&["only"], &[Some(0), Some(0), Some(0)])),
    ]);
    let empty_level = table(vec![
        ("y", floats(&[Some(1.0), Some(2.0), Some(3.0)])),
        (
            "g",
            categories(&["a", "b", "c"], &[Some(0), Some(2), Some(0)]),
        ),
    ]);
    let all_na = table(vec![
        ("y", floats(&[None, None])),
        ("x", floats(&[Some(1.0), Some(2.0)])),
    ]);
    let no_rows = table(vec![("y", floats(&[])), ("x", floats(&[]))]);
    let cases: Vec<(&str, &Table, &str)> = vec![
        ("one level", &one_level, "y ~ g"),
        ("one level, no intercept", &one_level, "y ~ g - 1"),
        ("a level with no rows", &empty_level, "y ~ g"),
        (
            "a level with no rows, sum",
            &empty_level,
            "y ~ category(g, contrast: sum)",
        ),
        ("every row NA", &all_na, "y ~ x"),
        ("no rows", &no_rows, "y ~ x"),
    ];
    let mut out = String::new();
    for (what, table, text) in cases {
        out.push_str(&format!("> {what}: {text}\n"));
        match build(table, text, &[]) {
            Ok((design, messages)) => {
                out.push_str(&shape(&design, &messages));
                if design.n() > 0 && design.n() <= 3 {
                    let m = design.matrix();
                    for r in 0..m.rows() {
                        let row: Vec<String> =
                            (0..m.cols()).map(|c| format!("{}", m.get(r, c))).collect();
                        out.push_str(&format!("\n  {}", row.join("  ")));
                    }
                }
            }
            Err(e) => out.push_str(e.trim_end()),
        }
        out.push_str("\n\n");
    }
    let symbols = dataset("level_symbols");
    let (design, messages) = build(&symbols, "y ~ category(grp) + n", &[]).unwrap();
    out.push_str("> level symbols: y ~ category(grp) + n\n");
    out.push_str(&shape(&design, &messages));
    out.push_str("\n\n");
    let awkward = dataset("awkward_names");
    let (design, messages) = build(
        &awkward,
        "`Gross Sales (total)` ~ `x y` + `日本語` + `1st`",
        &[],
    )
    .unwrap();
    out.push_str("> awkward names\n");
    out.push_str(&shape(&design, &messages));
    out.push('\n');
    insta::assert_snapshot!("edge_cases", out);
}

#[test]
fn every_note_and_error() {
    let infinities = dataset("infinities");
    let large = dataset("wages_large");
    let wages = zeff_datasets::table("wages").unwrap();
    let dated = read_csv(
        b"day,n\n2024-01-05,1\n2024-02-06,2\n",
        &CsvOptions::default(),
    )
    .unwrap()
    .table;
    // Text whose every value reads as a number (open decision #458).
    let numbers_as_text = read_csv(
        b"y,x\n1,2\n2,NA\n3,4.5\n4,-1e2\n",
        &CsvOptions {
            types: vec![("x".to_string(), zeff_data::csv::TypeSpec::Str)],
            ..CsvOptions::default()
        },
    )
    .unwrap()
    .table;
    let cases: Vec<(&str, &Table, &str, Vec<&str>)> = vec![
        ("Inf rows", &infinities, "finite ~ plus", vec![]),
        ("Inf in both", &infinities, "finite ~ both + minus", vec![]),
        ("a text variable", &large, "wage ~ region", vec![]),
        ("a text outcome", &large, "region ~ wage", vec![]),
        ("text of numbers", &numbers_as_text, "y ~ x", vec![]),
        (
            "an outcome of numbers as text",
            &numbers_as_text,
            "x ~ y",
            vec![],
        ),
        ("a category outcome", &wages, "industry ~ educ", vec![]),
        ("a date", &dated, "n ~ day", vec![]),
        ("a missing variable", &wages, "wage ~ eduction", vec![]),
        (
            "a missing extra variable",
            &wages,
            "wage ~ educ",
            vec!["weight"],
        ),
        (
            "a duplicate term",
            &wages,
            "wage ~ educ + exper + educ",
            vec![],
        ),
        (
            "a duplicate interaction",
            &wages,
            "wage ~ educ:exper + exper:educ",
            vec![],
        ),
        ("a range backwards", &large, "wage ~ educ..id", vec![]),
        (
            "interact of one",
            &large,
            "wage ~ interact([educ], order: 2)",
            vec![],
        ),
        (
            "interact beyond its variables",
            &large,
            "wage ~ interact([educ, hours], order: 3)",
            vec![],
        ),
        (
            "interact of a variable twice",
            &large,
            "wage ~ interact([educ, educ, hours], order: 2)",
            vec![],
        ),
        (
            "interact beside its own terms",
            &large,
            "wage ~ educ + hours + interact([educ, hours], order: 2)",
            vec![],
        ),
        (
            "division by zero in a term",
            &wages,
            "wage ~ educ / (exper - 9)",
            vec![],
        ),
        ("log of a negative", &wages, "wage ~ log(educ - 12)", vec![]),
        (
            "NA rows counted by variable",
            &large,
            "wage ~ hours + educ",
            vec!["hours"],
        ),
        (
            "a one-sided range of one",
            &large,
            "wage ~ hours..hours",
            vec![],
        ),
    ];
    let mut out = String::new();
    for (what, table, text, extra) in cases {
        out.push_str(&format!("> {what}: {text}\n"));
        match build(table, text, &extra) {
            Ok((design, messages)) => out.push_str(&shape(&design, &messages)),
            Err(e) => out.push_str(e.trim_end()),
        }
        out.push_str("\n\n");
    }
    insta::assert_snapshot!("every_note_and_error", out);
}

// ----- blocks -----

#[test]
fn every_block_size_gives_the_same_design() {
    let large = dataset("wages_large");
    let (design, _) = build(&large, "wage ~ category(region) * female + hours", &[]).unwrap();
    let whole = design.matrix();
    let y = design.outcome().unwrap();
    for block_rows in [1, 7, 64, 1000, 5000] {
        let (design, _) = build(&large, "wage ~ category(region) * female + hours", &[]).unwrap();
        let design = design.with_block_rows(block_rows);
        let mut rows = 0;
        for block in design.blocks() {
            assert_eq!(block.start, rows);
            assert!(block.x.rows() <= block_rows && block.x.rows() > 0);
            for r in 0..block.x.rows() {
                assert_eq!(block.y[r].to_bits(), y[rows + r].to_bits());
                for c in 0..block.x.cols() {
                    assert_eq!(
                        block.x.get(r, c).to_bits(),
                        whole.get(rows + r, c).to_bits(),
                        "block size {block_rows}, row {}, column {c}",
                        rows + r
                    );
                }
            }
            rows += block.x.rows();
        }
        assert_eq!(rows, design.n());
    }
}

// ----- properties -----

fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(30)))]

    /// `a * b` gives the columns of `a`, `b` and `a:b`, the last the product of the two.
    #[test]
    fn a_product_expands_to_its_parts_and_their_interaction(a in prop::collection::vec(-5.0f64..5.0, 1..12), b in prop::collection::vec(-5.0f64..5.0, 1..12)) {
        let n = a.len().min(b.len());
        let t = table(vec![
            ("y", floats(&vec![Some(1.0); n])),
            ("a", floats(&a[..n].iter().map(|v| Some(*v)).collect::<Vec<_>>())),
            ("b", floats(&b[..n].iter().map(|v| Some(*v)).collect::<Vec<_>>())),
        ]);
        let (design, _) = build(&t, "y ~ a * b", &[]).unwrap();
        prop_assert_eq!(&design.names, &["(intercept)", "a", "b", "a:b"]);
        let m = design.matrix();
        for r in 0..n {
            prop_assert_eq!(m.get(r, 3), a[r] * b[r]);
        }
    }

    /// The design of a row-permuted frame is the row-permuted design.
    #[test]
    fn a_permuted_frame_gives_the_permuted_design(values in prop::collection::vec((-5.0f64..5.0, 0i32..3, prop::option::of(-2.0f64..2.0)), 2..30), seed in any::<u64>()) {
        let n = values.len();
        let t = table(vec![
            ("y", floats(&values.iter().map(|v| v.2).collect::<Vec<_>>())),
            ("x", floats(&values.iter().map(|v| Some(v.0)).collect::<Vec<_>>())),
            ("g", categories(&["p", "q", "r"], &values.iter().map(|v| Some(v.1)).collect::<Vec<_>>())),
        ]);
        // A permutation from the seed.
        let mut order: Vec<usize> = (0..n).collect();
        let mut state = seed | 1;
        for i in (1..n).rev() {
            state ^= state << 13; state ^= state >> 7; state ^= state << 17;
            let j = (state % (i as u64 + 1)) as usize;
            order.swap(i, j);
        }
        let permuted = t.take_rows(&order);
        let (d1, _) = build(&t, "y ~ x * g", &[]).unwrap();
        let (d2, _) = build(&permuted, "y ~ x * g", &[]).unwrap();
        prop_assert_eq!(&d1.names, &d2.names);
        prop_assert_eq!(d1.n(), d2.n());
        let (m1, m2) = (d1.matrix(), d2.matrix());
        // Row i of the permuted design is the row of the original at order[rows2[i]].
        for (i, &row2) in d2.rows.iter().enumerate() {
            let original = order[row2];
            let j = d1.rows.iter().position(|&r| r == original).unwrap();
            for c in 0..m1.cols() {
                prop_assert_eq!(m1.get(j, c).to_bits(), m2.get(i, c).to_bits());
            }
        }
    }

    /// `interact` of every variable at the full order gives the columns of their product, in
    /// the same order; at order 2 the pairs and nothing above; a category among them is coded
    /// as the product codes it.
    #[test]
    fn interact_gives_the_product_up_to_its_order(values in prop::collection::vec((-3.0f64..3.0, 0i32..3, -1.0f64..1.0), 3..20), order in 2usize..4) {
        let t = table(vec![
            ("y", floats(&values.iter().map(|v| Some(v.2)).collect::<Vec<_>>())),
            ("a", floats(&values.iter().map(|v| Some(v.0)).collect::<Vec<_>>())),
            ("g", categories(&["p", "q", "r"], &values.iter().map(|v| Some(v.1)).collect::<Vec<_>>())),
            ("c", floats(&values.iter().map(|v| Some(v.2 * 2.0)).collect::<Vec<_>>())),
        ]);
        let (by_interact, _) = build(&t, &format!("y ~ interact([a, g, c], order: {order})"), &[]).unwrap();
        let written = if order == 3 { "y ~ a * g * c" } else { "y ~ a + g + c + a:g + a:c + g:c" };
        let (by_product, _) = build(&t, written, &[]).unwrap();
        prop_assert_eq!(&by_interact.names, &by_product.names);
        let (m1, m2) = (by_interact.matrix(), by_product.matrix());
        prop_assert_eq!(m1.rows(), m2.rows());
        for r in 0..m1.rows() {
            for c in 0..m1.cols() {
                prop_assert_eq!(m1.get(r, c).to_bits(), m2.get(r, c).to_bits());
            }
        }
        prop_assert!(by_interact.names.iter().all(|n| n.matches(':').count() < order));
    }

    /// A term written twice is kept once, with a note, whatever its place.
    #[test]
    fn a_duplicate_term_is_kept_once(position in 0usize..3) {
        let t = table(vec![
            ("y", floats(&[Some(1.0), Some(2.0), Some(3.0)])),
            ("a", floats(&[Some(1.0), Some(0.0), Some(2.0)])),
            ("b", floats(&[Some(0.5), Some(1.5), Some(2.5)])),
        ]);
        let mut terms = vec!["a", "b"];
        terms.insert(position, "a");
        let text = format!("y ~ {}", terms.join(" + "));
        let (design, _) = build(&t, &text, &[]).unwrap();
        prop_assert_eq!(&design.names, &["(intercept)", "a", "b"]);
        prop_assert_eq!(design.notes.len(), 1);
        prop_assert!(design.notes[0].contains("`a` is written twice"));
    }
}

// ----- the design's survivors of the weekly mutation run (release 0.4.0, step 22a) -----

/// Analytic and sampling weights are scaled to sum to the rows kept before they enter the
/// design, so the matrix carries the square roots of the scaled weights; frequency weights enter
/// as they are.
#[test]
fn analytic_weights_are_scaled_to_mean_one_in_the_matrix() {
    let t = table(vec![
        ("y", floats(&[Some(1.0), Some(2.0), Some(3.0), Some(5.0)])),
        ("a", floats(&[Some(2.0), Some(4.0), Some(8.0), Some(16.0)])),
        ("w", floats(&[Some(1.0), Some(3.0), Some(1.0), Some(3.0)])),
    ]);
    let analytic = build_weighted(&t, "y ~ a", "w", WeightKind::Analytic).unwrap();
    let m = analytic.matrix();
    for (r, (a, w)) in [(2.0_f64, 0.5_f64), (4.0, 1.5), (8.0, 0.5), (16.0, 1.5)]
        .into_iter()
        .enumerate()
    {
        assert_eq!(m.get(r, 0), w.sqrt());
        assert_eq!(m.get(r, 1), a * w.sqrt());
    }
    let frequency = build_weighted(&t, "y ~ a", "w", WeightKind::Frequency).unwrap();
    assert_eq!(frequency.matrix().get(1, 1), 4.0 * 3.0_f64.sqrt());
}

/// Weights exactly 1e150 apart are accepted; beyond that the spread is refused (Z0224), since a
/// weight that small is a share of nothing.
#[test]
fn weights_exactly_1e150_apart_are_accepted() {
    let rows = |largest: f64| {
        table(vec![
            ("y", floats(&[Some(1.0), Some(2.0), Some(3.0)])),
            ("a", floats(&[Some(2.0), Some(4.0), Some(8.0)])),
            ("w", floats(&[Some(largest), Some(largest), Some(1.0)])),
        ])
    };
    assert!(build_weighted(&rows(1e150), "y ~ a", "w", WeightKind::Sampling).is_ok());
    let refused = build_weighted(&rows(2e150), "y ~ a", "w", WeightKind::Sampling)
        .err()
        .expect("refused");
    assert!(
        refused.contains("Z0224") && refused.contains("too far apart"),
        "{refused}"
    );
    edge(
        "reg",
        "sampling weights whose largest is 1e150 times the smallest",
        "accepted",
    );
    edge(
        "reg",
        "sampling weights whose largest is 2e150 times the smallest",
        "refused, Z0224: the weights are too far apart",
    );
}

/// The levels kept for `predict` list every category variable of the design, each once.
#[test]
fn the_category_levels_list_every_category_variable() {
    let t = table(vec![
        (
            "y",
            floats(&[
                Some(1.0),
                Some(2.0),
                Some(3.0),
                Some(4.0),
                Some(5.0),
                Some(6.0),
            ]),
        ),
        (
            "g",
            categories(
                &["p", "q"],
                &[Some(0), Some(1), Some(0), Some(1), Some(0), Some(1)],
            ),
        ),
        (
            "h",
            categories(
                &["u", "v", "w"],
                &[Some(0), Some(1), Some(2), Some(0), Some(1), Some(2)],
            ),
        ),
    ]);
    let (design, _) = build(&t, "y ~ g + h", &[]).unwrap();
    let levels = |names: &[&str]| names.iter().map(|l| (*l).to_string()).collect::<Vec<_>>();
    assert_eq!(
        design.category_levels(),
        vec![
            ("g".to_string(), levels(&["p", "q"])),
            ("h".to_string(), levels(&["u", "v", "w"]))
        ]
    );
}

/// A term may negate a column: `(-a)` is the column of `a` with its sign changed.
#[test]
fn a_term_may_negate_a_column() {
    let t = table(vec![
        ("y", floats(&[Some(1.0), Some(2.0), Some(3.0)])),
        ("a", floats(&[Some(2.0), Some(-4.0), Some(8.0)])),
    ]);
    let (design, _) = build(&t, "y ~ (-a)", &[]).unwrap();
    assert_eq!(&design.names, &["(intercept)", "(-a)"]);
    let m = design.matrix();
    assert_eq!((m.get(0, 1), m.get(1, 1), m.get(2, 1)), (-2.0, 4.0, -8.0));
}

/// A range less a name (section 7.2): the name leaves the range's variables, and a name the
/// range does not hold takes nothing out, which a note says (until release 0.10.0, step 49a2,
/// only the engine's tests of formulas read the note).
#[test]
fn a_range_less_a_name_it_holds_and_one_it_does_not() {
    let t = table(vec![
        (
            "y",
            floats(&[Some(1.0), Some(2.5), Some(2.0), Some(4.5), Some(5.0)]),
        ),
        (
            "a",
            floats(&[Some(2.0), Some(-4.0), Some(8.0), Some(1.0), Some(3.0)]),
        ),
        (
            "b",
            floats(&[Some(1.0), Some(0.0), Some(0.0), Some(1.0), Some(0.0)]),
        ),
        (
            "c",
            floats(&[Some(0.5), Some(1.5), Some(-2.5), Some(3.5), Some(4.0)]),
        ),
        (
            "d",
            floats(&[Some(9.0), Some(7.0), Some(8.0), Some(5.0), Some(6.0)]),
        ),
    ]);
    // A name the range holds: it is left out and nothing is said.
    let (design, said) = build(&t, "y ~ a..c - b", &[]).unwrap();
    assert_eq!(&design.names, &["(intercept)", "a", "c"]);
    assert_eq!(design.notes, Vec::<String>::new());
    assert_eq!(said, Vec::<String>::new());
    // A name it does not hold: the range is whole, and the note names the range and the name.
    let (design, _) = build(&t, "y ~ a..c - d", &[]).unwrap();
    assert_eq!(&design.names, &["(intercept)", "a", "b", "c"]);
    assert_eq!(
        design.notes,
        ["`- d` removed nothing: the range `a..c` does not hold `d`"]
    );
    // One of each: `b` is taken out, and `d` alone is spoken of.
    let (design, _) = build(&t, "y ~ a..c - b - d", &[]).unwrap();
    assert_eq!(&design.names, &["(intercept)", "a", "c"]);
    assert_eq!(
        design.notes,
        ["`- d` removed nothing: the range `a..c` does not hold `d`"]
    );
}

/// A product whose part is an interaction expands as R does: `a * b:c` is `a`, `b:c` and
/// `a:b:c`.
#[test]
fn a_product_with_an_interaction_part_expands_as_r_does() {
    let t = table(vec![
        (
            "y",
            floats(&[Some(1.0), Some(2.0), Some(3.0), Some(5.0), Some(8.0)]),
        ),
        (
            "a",
            floats(&[Some(2.0), Some(4.0), Some(8.0), Some(1.0), Some(3.0)]),
        ),
        (
            "b",
            floats(&[Some(1.0), Some(3.0), Some(2.0), Some(5.0), Some(4.0)]),
        ),
        (
            "c",
            floats(&[Some(0.5), Some(1.5), Some(2.5), Some(0.25), Some(1.25)]),
        ),
    ]);
    let (design, _) = build(&t, "y ~ a * b:c", &[]).unwrap();
    assert_eq!(&design.names, &["(intercept)", "a", "b:c", "a:b:c"]);
}

/// `interact` at an order below two is refused when the design is built, with Z0401, as the
/// formula itself lets it through.
#[test]
fn interact_refuses_an_order_below_two_at_the_design() {
    let t = table(vec![
        ("y", floats(&[Some(1.0), Some(2.0), Some(3.0)])),
        ("a", floats(&[Some(2.0), Some(4.0), Some(8.0)])),
        ("b", floats(&[Some(1.0), Some(3.0), Some(2.0)])),
        ("c", floats(&[Some(0.5), Some(1.5), Some(2.5)])),
    ]);
    let refused = build(&t, "y ~ interact([a, b, c], order: 1)", &[])
        .err()
        .expect("refused");
    assert!(
        refused.contains("Z0401") && refused.contains("order from 2"),
        "{refused}"
    );
    edge(
        "interact",
        "y ~ interact([a, b, c], order: 1)",
        "refused when the design is built, Z0401: an order from 2 to the number of variables",
    );
}

/// `interact` of five variables at order 2 gives the five and their ten pairs, in R's order.
#[test]
fn interact_of_five_at_order_two_gives_the_ten_pairs() {
    let column = |seed: f64| {
        floats(
            &(0..30)
                .map(|i| Some((f64::from(i) * seed).sin() + f64::from(i) * 0.01))
                .collect::<Vec<_>>(),
        )
    };
    let t = table(vec![
        ("y", column(0.3)),
        ("a", column(1.1)),
        ("b", column(1.7)),
        ("c", column(2.3)),
        ("d", column(3.1)),
        ("e", column(4.3)),
    ]);
    let (design, _) = build(&t, "y ~ interact([a, b, c, d, e], order: 2)", &[]).unwrap();
    assert_eq!(
        &design.names,
        &[
            "(intercept)",
            "a",
            "b",
            "c",
            "d",
            "e",
            "a:b",
            "a:c",
            "a:d",
            "a:e",
            "b:c",
            "b:d",
            "b:e",
            "c:d",
            "c:e",
            "d:e"
        ]
    );
}

/// An item of `interact` written as an expression is named by its text, a power without
/// spaces.
#[test]
fn interact_names_an_item_written_as_an_expression() {
    let t = table(vec![
        ("y", floats(&[Some(1.0), Some(2.0), Some(3.0), Some(5.0)])),
        ("a", floats(&[Some(2.0), Some(4.0), Some(8.0), Some(1.0)])),
        ("b", floats(&[Some(1.0), Some(3.0), Some(2.0), Some(5.0)])),
    ]);
    let (design, _) = build(&t, "y ~ interact([a, b^2], order: 2)", &[]).unwrap();
    assert_eq!(&design.names, &["(intercept)", "a", "b^2", "a:b^2"]);
}

/// The rows listed in a message stop at ten: exactly ten are listed in full, eleven as ten and
/// one more, for an infinite value, an overflowing product (both Z0223) and a negative weight
/// (Z0224).
#[test]
fn messages_list_ten_rows_and_count_the_rest() {
    let column = |bad: usize, badness: f64| {
        floats(
            &(0..14)
                .map(|i| Some(if i < bad { badness } else { 1.0 + i as f64 }))
                .collect::<Vec<_>>(),
        )
    };
    let ten = "rows 1, 2, 3, 4, 5, 6, 7, 8, 9, 10";
    let check = |refused: String, more: bool, code: &str| {
        assert!(refused.contains(code), "{refused}");
        assert!(refused.contains(ten), "{refused}");
        assert_eq!(refused.contains(" more"), more, "{refused}");
    };
    for (bad, more) in [(10, false), (11, true)] {
        let infinite = table(vec![
            ("y", column(0, 0.0)),
            ("a", column(bad, f64::INFINITY)),
        ]);
        check(
            build(&infinite, "y ~ a", &[]).err().expect("refused"),
            more,
            "Z0223",
        );
        let overflowing = table(vec![
            ("y", column(0, 0.0)),
            ("a", column(bad, 1e200)),
            ("b", column(bad, 1e200)),
        ]);
        check(
            build(&overflowing, "y ~ a:b", &[]).err().expect("refused"),
            more,
            "Z0223",
        );
        let negative = table(vec![
            ("y", column(0, 0.0)),
            ("a", column(0, 0.0)),
            ("w", column(bad, -1.0)),
        ]);
        check(
            build_weighted(&negative, "y ~ a", "w", WeightKind::Frequency)
                .err()
                .expect("refused"),
            more,
            "Z0224",
        );
    }
    edge(
        "reg",
        "an infinite value, or a product of two regressors that overflows, in ten rows and in eleven",
        "refused, Z0223: ten rows are listed in full, and of eleven the first ten and one more counted",
    );
    edge(
        "reg",
        "a negative frequency weight in ten rows and in eleven",
        "refused, Z0224: ten rows are listed in full, and of eleven the first ten and one more counted",
    );
}

/// The terms of a design name their columns, and the sum coding of the factorial `anova` is
/// taken over the levels the rows used hold: a level no row holds has no column, a category
/// left with one level is reported, and each coded column sums to zero over a balanced layout.
#[test]
fn the_terms_name_their_columns_and_the_sum_coding_follows_the_rows_used() {
    let t = table(vec![
        (
            "y",
            floats(&[
                Some(1.0),
                Some(2.0),
                Some(3.5),
                Some(4.0),
                Some(5.5),
                Some(6.0),
                None,
            ]),
        ),
        (
            "g",
            categories(
                &["p", "q", "never"],
                &[
                    Some(0),
                    Some(1),
                    Some(0),
                    Some(1),
                    Some(0),
                    Some(1),
                    Some(0),
                ],
            ),
        ),
        (
            "h",
            categories(
                &["u", "v", "w", "gone"],
                &[
                    Some(0),
                    Some(1),
                    Some(2),
                    Some(0),
                    Some(1),
                    Some(2),
                    Some(3),
                ],
            ),
        ),
        (
            "x",
            floats(&[
                Some(0.5),
                Some(1.5),
                Some(-1.0),
                Some(2.0),
                Some(0.0),
                Some(1.0),
                Some(3.0),
            ]),
        ),
    ]);
    let (design, _) = build(&t, "y ~ g * h + x", &[]).unwrap();
    let (design, single) = design.sum_coded();
    assert!(single.is_empty());
    // `never` has no row at all and `gone` only the row dropped for the missing outcome.
    assert_eq!(
        design.category_levels(),
        vec![
            ("g".to_string(), vec!["p".to_string(), "q".to_string()]),
            (
                "h".to_string(),
                vec!["u".to_string(), "v".to_string(), "w".to_string()]
            ),
        ]
    );
    let terms = design.terms();
    let shape: Vec<(&str, std::ops::Range<usize>, usize)> = terms
        .iter()
        .map(|t| (t.label.as_str(), t.columns.clone(), t.categories))
        .collect();
    assert_eq!(
        shape,
        vec![
            ("g", 1..2, 1),
            ("h", 2..4, 1),
            ("g:h", 4..6, 2),
            ("x", 6..7, 0)
        ]
    );
    assert_eq!(design.k(), 7);
    // The terms stand as the formula wrote them; a term is contained in another by its parts.
    assert!(terms[0].parts.is_subset(&terms[2].parts));
    assert!(!terms[3].parts.is_subset(&terms[2].parts));
    // Deviations from the mean: the base, the first level present, is minus one in every column
    // of its category, so over this balanced layout every coded column sums to zero.
    let m = design.matrix();
    assert_eq!(m.rows(), 6);
    for c in [1, 2, 3, 4, 5] {
        let total: f64 = (0..6).map(|r| m.get(r, c)).sum();
        assert_eq!(total, 0.0, "column {c}");
    }
    assert_eq!((m.get(0, 1), m.get(1, 1)), (-1.0, 1.0));
    assert_eq!((m.get(0, 2), m.get(1, 2), m.get(2, 2)), (-1.0, 1.0, 0.0));
    // A category whose rows used hold one level is reported by its variable.
    let one = table(vec![
        ("y", floats(&[Some(1.0), Some(2.0), None])),
        ("g", categories(&["p", "q"], &[Some(0), Some(0), Some(1)])),
    ]);
    let (design, _) = build(&one, "y ~ g", &[]).unwrap();
    let (_, single) = design.sum_coded();
    assert_eq!(single, vec!["g".to_string()]);
}

// ----- the boundaries of a design (release 0.10.0, the validation record) -----

/// The plain boundaries of a design, which the two snapshots above hold among everything else
/// they print: a category of one level, a level no row holds, an outcome missing in every
/// row, an infinite value, and `interact` of one variable or beyond its variables. Each is
/// asserted here explicitly (the columns and the note, or the code and the phrase) and entered
/// in the validation record as an edge case of the function it is a boundary of.
#[test]
fn the_plain_boundaries_of_a_design() {
    // A category of one level adds no column, and a note says so.
    let one_level = table(vec![
        ("y", floats(&[Some(1.0), Some(2.0), Some(3.0)])),
        ("g", categories(&["only"], &[Some(0), Some(0), Some(0)])),
    ]);
    let (design, _) = build(&one_level, "y ~ g", &[]).unwrap();
    assert_eq!(design.names, ["(intercept)"]);
    assert_eq!(
        design.notes,
        ["`g` has one level, \"only\", and adds no column"]
    );
    for function in ["reg", "design"] {
        edge(
            function,
            "y ~ g, where the category g has one level",
            "the intercept alone, with the note that `g` has one level and adds no column",
        );
    }

    // A level no row holds keeps its column, which is nought in every row.
    let empty_level = table(vec![
        ("y", floats(&[Some(1.0), Some(2.0), Some(3.0)])),
        (
            "g",
            categories(&["a", "b", "c"], &[Some(0), Some(2), Some(0)]),
        ),
    ]);
    let (design, _) = build(&empty_level, "y ~ g", &[]).unwrap();
    assert_eq!(design.names, ["(intercept)", "g=b", "g=c"]);
    let matrix = design.matrix();
    assert_eq!(matrix.column(1), [0.0, 0.0, 0.0]);
    assert_eq!(matrix.column(2), [0.0, 1.0, 0.0]);
    for function in ["reg", "design"] {
        edge(
            function,
            "y ~ g, where no row holds the level b of the category g",
            "the level keeps its column, nought in every row",
        );
    }

    // An outcome missing in every row leaves a design of no rows, each row counted.
    let all_na = table(vec![
        ("y", floats(&[None, None])),
        ("x", floats(&[Some(1.0), Some(2.0)])),
    ]);
    let (design, _) = build(&all_na, "y ~ x", &[]).unwrap();
    assert_eq!((design.n(), design.dropped), (0, 2));
    assert_eq!(design.dropped_in, [("y".to_string(), 2)]);
    edge(
        "reg",
        "y ~ x, where the outcome is NA in every row",
        "a design of no rows; both rows are counted as dropped for NA in y",
    );

    // An infinite value is refused, with its row.
    let refused = build(&dataset("infinities"), "finite ~ plus", &[])
        .err()
        .expect("refused");
    assert!(
        refused.contains("error[Z0223]: `plus` holds an infinite value in row 2"),
        "{refused}"
    );
    edge(
        "reg",
        "finite ~ plus on infinities.csv, where a regressor is infinite in one row",
        "refused, Z0223: `plus` holds an infinite value in row 2",
    );

    // `interact` of one variable, and at an order beyond its variables.
    let large = dataset("wages_large");
    for (formula, has) in [
        ("wage ~ interact([educ], order: 2)", "1 and order 2"),
        ("wage ~ interact([educ, hours], order: 3)", "2 and order 3"),
    ] {
        let refused = build(&large, formula, &[]).err().expect("refused");
        let said = format!(
            "`interact` takes two or more variables and an order from 2 to their number. This has {has}"
        );
        assert!(
            refused.contains(&format!("error[Z0401]: {said}")),
            "{refused}"
        );
        edge("interact", formula, &format!("refused, Z0401: {said}"));
    }
}
