//! The benchmark suite (testing handbook, section 6; open decisions #30 and #52; release 0.4.0,
//! step 21): `import` of a CSV, `summary`, `mean` and `aggregate` (release 0.6.0, step 12) by a
//! group, `reg` without fixed effects, and `reg` with two-way fixed effects (release 0.6.0, step
//! 18; the case of section 8.3, point 10 of the Engine and Project Specification), and a chain
//! of five frame verbs run as a script through the engine (release 0.6.0, step 22: the column
//! expressions of `where`, `add`, `update` and `aggregate`), at ten thousand, a million and ten
//! million rows of generated data; and the rank-sum test with its estimate and interval at two
//! hundred thousand rows (release 0.8.0, step 20d). Each case's result is checked against a stored digest before
//! it is timed, so that a case can never be made faster by a numerical change; the times are
//! reported, not judged, and the release notes record them. The cases run through the package
//! bodies, as the engine calls them, on a frame parsed once from the generated file; the chain
//! runs through the interpreter, since what it times is the evaluation of expressions.

use std::fmt::Write as _;
use zeff_columns::Table;
use zeff_core::display::show;
use zeff_core::runtime::{Args, Body, CallContext, Fail, Files, Randomness};
use zeff_core::value::{Frame, Value};
use zeff_data::csv::{CsvOptions, read_csv};
use zeff_diagnostics::{Diagnostic, Source, Sources, Span};
use zeff_numeric::random::Stream;

/// The sizes of the suite, in rows.
pub const SIZES: [usize; 3] = [10_000, 1_000_000, 10_000_000];

/// The cases, in the order the suite runs them.
pub const CASES: [&str; 7] = [
    "import",
    "summary by group",
    "mean by group",
    "aggregate by group",
    "reg",
    "reg with two-way fixed effects",
    "column chain",
];

/// The stored digests of every case at every size: the cases of [`CASES`] in order. A change
/// here is a change of results, which must be a deliberate one, explained in
/// `docs/decisions.md`.
pub const EXPECTED: [(usize, [&str; 7]); 3] = [
    (
        10_000,
        [
            "44b7ea3010016f5ece9cdd3a89a0093ee7aaf64b766111ac1f2225259a3154d6",
            "249eb37f70804b79c3091cd8a4f171f4727b0a09f77a8b3e6e1e0cdea42a449c",
            "deebef2bf07edd4b62e330503e3baafef097bb49de1ef5afa9080f8168c46135",
            "de47012f336a00bf39b32e23fa616cfc48ae06ac68c2c694096bbd6b0851ea3c",
            "fcb4b4068657a22a7edc77f25b5bc5ce627271b664df479140a5c189283ab2ba",
            "06d4653ef7c397835f3e808fb0ed382e612df774a2aea5c47c52785876f41736",
            "302fc38a53104cbd2c1931420640c944dc679f8303eb31c172defdf0434a4c8d",
        ],
    ),
    (
        1_000_000,
        [
            "7267845516803c790acdc3f4e15cfdaa3fd7799f6fef01ee7637cda3ad19bd63",
            "d98c4de0e182a9a06f4e115546bbbf9265bbde9bc597fa708cfb823b7f672ed8",
            "66619a51a5b147070dd27f6cd07d074680ddac8da9edaa99cdbf587afdecc51f",
            "a5740194bcb312b3c094f6a951c1f7ac67397d313197625460f428b2ebd8bbac",
            "70211617a5e87931e94f47d918ce2b5ad6a8f4e4b72d8c90aced45a96f312814",
            "a2d17a9d250d8255cfabbc6a1c46c9aeef7b77edbd332627348b7bc4c1296005",
            "29619724223f087cdefc3b850c134f67d4f39213c5aab836cea1f29ee4df83d9",
        ],
    ),
    (
        10_000_000,
        [
            "f2834478e2e9cc92416d24e493de33ae3b0a4b46202da1abe1dc7a40836437c6",
            "b6eb494d9607a44b9f759af45c7b66eb9799ec49b5b03524554ac82a0fa8b776",
            "bc82ba5bfcf3a09be08dde4d27b47f96e94125924765684b0546e95db1ad6ec0",
            "6cda06a226386c614ddee3246776e1e0a9cc607ed5ef817cf61fa87451e31b71",
            "c0a082ce05a3a03a7c9963ae26b5ccecf7e506fd18602e2630f4a30a394e1360",
            "307bf39719a62fc7ffb616a268ea301d257dbf1f07bf678c8bcd22ba5325d3a1",
            "fb2d74a9726b46993176a841c56c1c69f03fb09269f99e99fc85123fb65051c7",
        ],
    ),
];

/// The generated file: `y = 1 + 0.5 x1 − 0.25 x2 + 0.3 d + e` over `rows` rows, `x1` a uniform
/// number of the engine's generator shifted to [−1, 1), `x2` uniform on [0, 1), `d` an
/// indicator with probability 0.4, `g` one of twenty groups, and `e` the sum of two uniforms
/// less one; every value written with six decimals, so that the file is the same bytes on every
/// machine.
pub fn csv(rows: usize) -> Vec<u8> {
    let mut stream = Stream::new(20_261_021, 1, 0);
    let mut text = String::with_capacity(rows * 48 + 32);
    text.push_str("y,x1,x2,d,g\n");
    for _ in 0..rows {
        let x1 = 2.0 * stream.uniform() - 1.0;
        let x2 = stream.uniform();
        let d = u8::from(stream.uniform() < 0.4);
        let g = (stream.uniform() * 20.0) as u8 + 1;
        let e = stream.uniform() + stream.uniform() - 1.0;
        let y = 1.0 + 0.5 * x1 - 0.25 * x2 + 0.3 * f64::from(d) + e;
        let _ = writeln!(text, "{y:.6},{x1:.6},{x2:.6},{d},{g}");
    }
    text.into_bytes()
}

// ----- the long and the wide file (open decision #339; release 0.11.0, step 16) -----

/// The rows of the long file: a small size, whose digest is checked on every push, and the
/// size of the review's file, 6,841,121 rows of four variables, about 210 MB. The small size
/// is 3 MB, so that it too is read in more than one chunk.
pub const LONG_ROWS: [usize; 2] = [100_000, 6_841_121];

/// The rows of the wide file: a small size, and the size of the review's file, 30,490 rows
/// of 1,919 variables, about 120 MB. The small size is 4.7 MB and passes the 1,000 rows a
/// column's type is guessed from.
pub const WIDE_ROWS: [usize; 2] = [1_200, 30_490];

/// The count columns of the wide file, beside its six columns of text.
pub const WIDE_COUNTS: usize = 1_913;

/// The stored digests of the two files read as frames, at each size: the long file, then the
/// wide one. They were taken with the reader of release 0.10.0, before the reader was
/// rewritten (release 0.11.0, step 16), so the rewritten reader is held to that reader's
/// frames on these files too.
pub const LARGE_EXPECTED: [(&str, usize, &str); 4] = [
    (
        "long",
        LONG_ROWS[0],
        "24125de9368b7d0270a55bfec864cceca351e24de393e9731f0b6fce5445422e",
    ),
    (
        "long",
        LONG_ROWS[1],
        "8b797d67b964aef26b3a1b2ee5a2cc4eb829acdd091313e91f5803da31f0a49b",
    ),
    (
        "wide",
        WIDE_ROWS[0],
        "fd6faeb83da7949ace431264240d136de1cdc7ae40dd164d29b20859bcaa7b52",
    ),
    (
        "wide",
        WIDE_ROWS[1],
        "8b701a96dcec5c7ffe8f7915825ad3c2c91641fa6161998314683fb49a987ebe",
    ),
];

/// A whole number written into `text` without the formatting machinery, which the wide file's
/// 58 million values would feel.
fn push_number(text: &mut Vec<u8>, mut n: u32) {
    let mut digits = [0u8; 10];
    let mut at = digits.len();
    loop {
        at -= 1;
        digits[at] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    text.extend_from_slice(&digits[at..]);
}

/// A whole number written with leading zeros to `width` digits.
fn push_padded(text: &mut Vec<u8>, n: u32, width: usize) {
    let mut digits = Vec::with_capacity(10);
    push_number(&mut digits, n);
    for _ in digits.len()..width {
        text.push(b'0');
    }
    text.extend_from_slice(&digits);
}

/// The long file: the price of an item in a shop in a week, `shop,item,week,price`, sorted by
/// shop, item and week as such a file is kept. Ten shops, 3,049 items, weeks from a first week
/// that differs by item to week 11621, and a price in pence that changes in about one week in
/// fifty. Two columns of repeated text, one of whole numbers and one of decimals, about 31
/// bytes a row. The same bytes on every machine: only whole numbers of the engine's generator
/// are used.
pub fn long_csv(rows: usize) -> Vec<u8> {
    let mut stream = Stream::new(20_261_217, 1, 0);
    let mut text: Vec<u8> = Vec::with_capacity(rows * 32 + 32);
    text.extend_from_slice(b"shop,item,week,price\n");
    let mut written = 0usize;
    'file: loop {
        for shop in 1..=10u32 {
            for item in 1..=3_049u32 {
                let first = 11_101 + stream.next_u32() % 300;
                let mut pence = 50 + stream.next_u32() % 2_000;
                for week in first..=11_621 {
                    if written == rows {
                        break 'file;
                    }
                    if stream.next_u32().is_multiple_of(50) {
                        pence = 50 + stream.next_u32() % 2_000;
                    }
                    text.extend_from_slice(b"shop_");
                    push_padded(&mut text, shop, 2);
                    text.extend_from_slice(b",item_");
                    push_padded(&mut text, item, 5);
                    text.push(b',');
                    push_number(&mut text, week);
                    text.push(b',');
                    push_number(&mut text, pence / 100);
                    text.push(b'.');
                    push_padded(&mut text, pence % 100, 2);
                    text.push(b'\n');
                    written += 1;
                }
            }
        }
    }
    text
}

/// The wide file: the units of an item sold in a shop on each of 1,913 days, one row for an
/// item in a shop: six columns of text and 1,913 of small counts, two thirds of them zero, so
/// that a value is about two bytes with its comma. The same bytes on every machine.
pub fn wide_csv(rows: usize) -> Vec<u8> {
    let mut stream = Stream::new(20_261_218, 1, 0);
    let mut text: Vec<u8> = Vec::with_capacity(rows * (WIDE_COUNTS * 2 + 80) + 16_000);
    text.extend_from_slice(b"id,item,group,kind,shop,region");
    for day in 1..=WIDE_COUNTS {
        text.extend_from_slice(b",d_");
        push_number(&mut text, day as u32);
    }
    text.push(b'\n');
    for row in 0..rows as u32 {
        let item = row % 3_049 + 1;
        let shop = row / 3_049 % 10 + 1;
        text.extend_from_slice(b"item_");
        push_padded(&mut text, item, 5);
        text.extend_from_slice(b"_shop_");
        push_padded(&mut text, shop, 2);
        text.extend_from_slice(b",item_");
        push_padded(&mut text, item, 5);
        text.extend_from_slice(b",group_");
        push_number(&mut text, item % 7 + 1);
        text.extend_from_slice(b",kind_");
        push_number(&mut text, item % 3 + 1);
        text.extend_from_slice(b",shop_");
        push_padded(&mut text, shop, 2);
        text.extend_from_slice(b",region_");
        push_number(&mut text, (shop - 1) / 4 + 1);
        for _ in 0..WIDE_COUNTS {
            let r = stream.next_u32();
            let units = if r % 100 < 68 {
                0
            } else {
                (r >> 8) % 12 * ((r >> 16) % 12) / 12
            };
            text.push(b',');
            push_number(&mut text, units);
        }
        text.push(b'\n');
    }
    text
}

/// The bytes of the long or the wide file at `rows` rows.
pub fn large_csv(name: &str, rows: usize) -> Vec<u8> {
    if name == "wide" {
        wide_csv(rows)
    } else {
        long_csv(rows)
    }
}

/// What is wrong with the long or the wide file read as a frame, for the caller to report:
/// nothing when its shape is the one generated and its digest is the stored one.
pub fn large_mismatch(name: &str, rows: usize, table: &Table) -> Option<String> {
    let variables = if name == "wide" { 6 + WIDE_COUNTS } else { 4 };
    if table.rows() != rows || table.n_cols() != variables {
        return Some(format!(
            "the {name} file at {rows} rows was read as {} rows of {} variables",
            table.rows(),
            table.n_cols()
        ));
    }
    let found = table_digest(table);
    let stored = LARGE_EXPECTED
        .iter()
        .find(|(n, r, _)| *n == name && *r == rows)
        .map(|(_, _, digest)| *digest);
    if stored == Some(found.as_str()) {
        None
    } else {
        Some(format!(
            "the {name} file at {rows} rows: stored {}, found \"{found}\"",
            stored.unwrap_or("no digest")
        ))
    }
}

/// `import`: the file read as a frame.
pub fn import(bytes: &[u8]) -> Table {
    read_csv(bytes, &CsvOptions::default())
        .expect("the generated file reads")
        .table
}

struct NoFiles;

impl Files for NoFiles {
    fn read(&self, _: &str, _: Span, _: &str) -> Result<Vec<u8>, Fail> {
        unreachable!("no case reads a file")
    }
}

/// A package body called on the frame with the values given after it, as the engine calls it.
fn call(body: Body, table: &Table, values: Vec<Option<Value>>) -> Value {
    call_with_definitions(body, table, values, Vec::new())
}

/// A package body called on the frame with values and definitions, as the engine calls a verb
/// that takes definitions after evaluating them.
fn call_with_definitions(
    body: Body,
    table: &Table,
    values: Vec<Option<Value>>,
    definitions: Vec<(String, Value)>,
) -> Value {
    let mut output = String::new();
    let mut messages: Vec<Diagnostic> = Vec::new();
    let mut random = Randomness::default();
    let mut sources = Sources::new();
    sources.add(Source::new("bench.zeff", "d.f()"));
    let mut all = vec![Some(Value::Frame(Frame::new(table.clone())))];
    all.extend(values);
    let spans = vec![Some(Span::new(0, 1)); all.len()];
    let mut ctx = CallContext {
        files: &NoFiles,
        script: "bench.zeff",
        text: "d.f()",
        columns_used: Vec::new(),
        frame: None,
        group_rows: None,
        callee_span: Span::new(2, 3),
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
            values: all,
            rest: Vec::new(),
            definitions,
        },
    ) {
        Ok(value) => value,
        Err(e) => panic!("{}", e.render(&sources)),
    }
}

/// `aggregate(m = mean(y), s = sd(x1), rows = n(), by: g)`, as the engine runs it: each
/// definition evaluated on each group's rows and spread back over the rows, then the verb.
pub fn aggregate_by(table: &Table) -> Value {
    let g = table.column("g").expect("the group column");
    let groups = zeff_columns::Groups::by(&[g]).expect("groups");
    let rows = table.rows();
    let (mut m, mut s, mut n) = (vec![None; rows], vec![None; rows], vec![None; rows]);
    for i in 0..groups.len() {
        let members = groups.rows(i);
        let sub = table.take_rows(members);
        let mean = match call(
            zeff_data::reducers::mean,
            &sub,
            vec![Some(Value::Var("y".to_string()))],
        ) {
            Value::Float(x) => Some(x),
            _ => None,
        };
        let sd = match call(
            zeff_data::reducers::sd,
            &sub,
            vec![Some(Value::Var("x1".to_string()))],
        ) {
            Value::Float(x) => Some(x),
            _ => None,
        };
        for &r in members {
            m[r] = mean;
            s[r] = sd;
            n[r] = Some(members.len() as i64);
        }
    }
    call_with_definitions(
        zeff_data::aggregate::aggregate,
        table,
        vec![Some(Value::Var("g".to_string()))],
        vec![
            (
                "m".to_string(),
                Value::Column(zeff_columns::Column::floats(m).0),
            ),
            (
                "s".to_string(),
                Value::Column(zeff_columns::Column::floats(s).0),
            ),
            (
                "rows".to_string(),
                Value::Column(zeff_columns::Column::ints(n)),
            ),
        ],
    )
}

/// `summary([y, x1, x2], by: g)`.
pub fn summary_by(table: &Table) -> Value {
    call(
        zeff_data::reducers::summary,
        table,
        vec![
            Some(Value::Vars(vec![
                "y".to_string(),
                "x1".to_string(),
                "x2".to_string(),
            ])),
            None,
            Some(Value::Var("g".to_string())),
        ],
    )
}

/// `mean(y, by: g)`.
pub fn mean_by(table: &Table) -> Value {
    call(
        zeff_data::reducers::mean,
        table,
        vec![
            Some(Value::Var("y".to_string())),
            Some(Value::Var("g".to_string())),
        ],
    )
}

/// `reg(y ~ x1 + x2 + d)` with classical errors.
pub fn reg(table: &Table) -> Value {
    call(
        zeff_regress::reg::reg,
        table,
        vec![Some(Value::Formula(zeff_testkit::formula(
            "y ~ x1 + x2 + d",
        )))],
    )
}

/// The frame with a `unit` column for the two-way case: ten rows per unit in row order, so that
/// a million rows hold a hundred thousand units, beside the twenty groups of `g`.
pub fn with_units(table: &Table) -> Table {
    let units: Vec<Option<i64>> = (0..table.rows())
        .map(|r| Some((r / 10) as i64 + 1))
        .collect();
    table
        .with_column("unit", zeff_columns::Column::ints(units))
        .expect("a new column")
}

/// `reg(y ~ x1 + x2 + d, fe: unit + g, cluster: unit)`: the two-way fixed effects of section
/// 8.3, point 10, with errors clustered by the unit.
pub fn reg_two_way(table: &Table) -> Value {
    call(
        zeff_regress::reg::reg,
        table,
        vec![
            Some(Value::Formula(zeff_testkit::formula("y ~ x1 + x2 + d"))),
            Some(Value::Terms(zeff_testkit::terms("unit + g"))),
            None,
            Some(Value::Var("unit".to_string())),
        ],
    )
}

/// The script of the column chain: five frame verbs on the generated file, each with an
/// expression over the columns, run through the engine as `zeff run` runs it. `where` keeps the
/// treated rows with `x1` above −0.5; `add` makes a logarithm, a rational expression and a
/// `case` over the rows; `update` centres `z` within each group (a reduction inside the
/// expression); `aggregate` reduces by the group; the result is printed.
pub const CHAIN_SCRIPT: &str = "let d = import(\"data/bench.csv\")
    .where(x1 > -0.5 && d == 1)
    .add(lx = log(x2 + 1.0), z = (x1 - x2) / (1.0 + x2 * x2), big = case { z > 0.1 => 1, _ => 0 })
    .update(z = z - mean(z), by: g)
    .aggregate(m = mean(lx), s = sd(z), k = sum(big), by: g)
print(d)
";

/// The column chain: the script above run in a project whose `data/bench.csv` is the generated
/// file, giving what the run printed and reported (its standard output, then its standard
/// error), which the digest covers.
pub fn chain(bytes: &[u8]) -> String {
    script(bytes, CHAIN_SCRIPT, "the chain")
}

// ----- the rank-sum test at large samples (release 0.8.0, step 20d) -----

/// The rows the rank-sum test is timed at: two groups of about 120,000 and 80,000, which have
/// some 9.6 thousand million pairwise differences between them. Until step 20d of 0.8.0 the
/// test stored every one of them for its estimate, and could not run at this size.
pub const RANK_SUM_ROWS: usize = 200_000;

/// The rank-sum test of the generated `y` between the two groups of `d`, with the
/// Hodges–Lehmann estimate of the shift and its interval, printed.
pub const RANK_SUM_SCRIPT: &str =
    "let d = import(\"data/bench.csv\")\nd.wilcoxon_test(y, group: d)\n";

/// The digest of what the rank-sum test prints at [`RANK_SUM_ROWS`] rows.
pub const RANK_SUM_EXPECTED: &str =
    "ef264f10df29bbb9c2d0c14441ffc765f342469429478c3231faf71f845923b4";

/// The rank-sum test: the script above run in a project whose `data/bench.csv` is the
/// generated file, giving what the run printed and reported.
pub fn rank_sum(bytes: &[u8]) -> String {
    script(bytes, RANK_SUM_SCRIPT, "the rank-sum test")
}

/// A script run in a project whose `data/bench.csv` is `bytes`: what it printed, then what it
/// reported.
fn script(bytes: &[u8], text: &str, what: &str) -> String {
    use zeff_engine::fs::MemoryFileSystem;
    use zeff_engine::project::Project;
    let fs = MemoryFileSystem::new();
    fs.add_file(
        "/b/zeff.toml",
        format!(
            "[project]\nname = \"b\"\nzeff = \"{}\"\nedition = \"preview\"\n",
            zeff_engine::VERSION
        ),
    );
    fs.add_file("/b/data/bench.csv", bytes);
    let project = Project::open(&fs, std::path::Path::new("/b")).expect("the project opens");
    let outcome = zeff_engine::run::run_script(&fs, &project, "scripts/main.zeff", text);
    assert_eq!(
        outcome.exit_code, 0,
        "{what} failed:\n{}",
        outcome.output.stderr
    );
    format!("{}{}", outcome.output.stdout, outcome.output.stderr)
}

/// The digest of a frame: every column's name, type and cells, bit for bit.
pub fn table_digest(table: &Table) -> String {
    let mut parts = String::new();
    for (i, name) in table.names().iter().enumerate() {
        let column = table.column_at(i).expect("a column");
        let mut bytes: Vec<u8> = Vec::with_capacity(table.rows() * 9);
        bytes.extend_from_slice(name.as_bytes());
        bytes.extend_from_slice(column.ty().name().as_bytes());
        if let Some(values) = column.as_floats() {
            for v in values {
                match v {
                    Some(x) => {
                        bytes.push(1);
                        bytes.extend_from_slice(&x.to_bits().to_le_bytes());
                    }
                    None => bytes.push(0),
                }
            }
        } else if let Some(values) = column.as_ints() {
            for v in values {
                match v {
                    Some(x) => {
                        bytes.push(1);
                        bytes.extend_from_slice(&x.to_le_bytes());
                    }
                    None => bytes.push(0),
                }
            }
        } else {
            for r in 0..table.rows() {
                bytes.extend_from_slice(format!("{:?};", column.get(r)).as_bytes());
            }
        }
        parts.push_str(&zeff_hash::hash_hex(&bytes));
        parts.push('\n');
    }
    zeff_hash::hash_hex(parts.as_bytes())
}

/// The digest of a case's value: its printed form, and for a fit the bits of its estimates,
/// standard errors and variance matrix as well, so that a change below the printed digits
/// still shows; for a frame, every cell, since its printed form stops at ten rows.
pub fn value_digest(value: &Value) -> String {
    if let Value::Frame(frame) = value {
        return table_digest(&frame.table);
    }
    let mut bytes = show(value).into_bytes();
    if let Value::Fit(fit) = value {
        for x in fit
            .estimates
            .iter()
            .chain(&fit.std_errors)
            .chain(&fit.vcov)
            .chain([&fit.residual_sum_of_squares, &fit.log_likelihood])
        {
            bytes.extend_from_slice(&x.to_bits().to_le_bytes());
        }
    }
    zeff_hash::hash_hex(&bytes)
}

/// The digests of the seven cases at `rows` rows, in the order of [`CASES`].
pub fn digests(bytes: &[u8], table: &Table) -> [String; 7] {
    [
        table_digest(&import(bytes)),
        value_digest(&summary_by(table)),
        value_digest(&mean_by(table)),
        value_digest(&aggregate_by(table)),
        value_digest(&reg(table)),
        value_digest(&reg_two_way(&with_units(table))),
        zeff_hash::hash_hex(chain(bytes).as_bytes()),
    ]
}

/// The stored digests at `rows` rows.
pub fn expected(rows: usize) -> Option<&'static [&'static str; 7]> {
    EXPECTED
        .iter()
        .find(|(size, _)| *size == rows)
        .map(|(_, digests)| digests)
}

/// The cases whose digest at `rows` rows differs from the stored one, as lines to report;
/// empty when every case holds.
pub fn mismatches(rows: usize, found: &[String; 7]) -> Vec<String> {
    let Some(stored) = expected(rows) else {
        return vec![format!("no stored digests at {rows} rows")];
    };
    CASES
        .iter()
        .zip(found)
        .zip(stored)
        .filter(|((_, found), stored)| found.as_str() != **stored)
        .map(|((name, found), stored)| format!("{rows} rows, {name}: {found} (stored {stored})"))
        .collect()
}

// ----- the stacking script, the join and the group sums (open decision #339; release 0.11.0,
// step 26) -----

/// The rows of the wide and of the long file the stacking script reads: a small size, whose
/// digests are checked on every push, and the size of the review's files. The first shop's
/// rows of the wide file are stacked, 1,913 rows for each: 573,900 rows at the small size and
/// 5,832,737 at the full one, which is the review's "5.8 million rows".
pub const STACK_ROWS: [(usize, usize); 2] = [(300, LONG_ROWS[0]), (WIDE_ROWS[1], LONG_ROWS[1])];

/// The statements that make the frames of the stacking script: the sales of the first shop
/// stacked into one row for an item and a day, the day's week beside it, and the price of the
/// item in that week joined on. A price is known only from an item's first week, so some
/// rows find none, as in the review's files.
pub const STACK_FRAMES: &str = "let sales = import(\"data/wide.csv\")
let prices = import(\"data/long.csv\")
let days = sales.where(shop == \"shop_01\").to_long(\"d_\", id: id, names_to: \"day\", values_to: \"units\", names_type: Int)
let weeks = days.add(week = 11347 + div(day + 6, 7))
let sold = weeks.merge(prices, on: [shop, item, week], relation: many_to_one)
";

/// What the stacking script does with the joined frame: the units of each group of items in
/// each week, and the regression of the units on the price with an effect absorbed for each
/// item and errors clustered by the item.
pub const STACK_RESULTS: &str =
    "print(sold.aggregate(units = sum(units), days = n(), by: [group, week]))
print(sold.reg(units ~ price, fe: item, cluster: item))
";

/// The stacked digests at each size of [`STACK_ROWS`]: what the stacking script prints and
/// reports, the joined frame, and the group sums. The script's digest at the full size was
/// renewed after step 55c of release 0.11.0: the lower limit of the interval of `price`,
/// -0.000039, had printed as `0.0000` and prints as itself. Nothing else of the 27 lines
/// changed, and the small size has no such cell.
pub const STACK_EXPECTED: [[&str; 3]; 2] = [
    [
        "61d6f9ab20dad6ec3b7d3614767c6c893788790d0b6e256e72023c4f38b8db00",
        "892d5e679a7604eb82a211acd76f3da7d7062fd8b47ccd766a4f8b30183b170a",
        "489ce21dfd4dbcb30bf7a8ff3dd7d0f2eb8ba1ff04ce22542704e81c9c69978d",
    ],
    [
        "0caa2a61930c0f9934e949dfbbcda1ceaf514529d5bc2fbfe31a28bcd6ce9830",
        "e2ce97b818feea729a9fa0d2759313fc1ceba2d41c44bf9b0fd81c2980e864ed",
        "88fee03a2df476d5b1738392428897196d84b183a5801c20f5a57b33c3b1da62",
    ],
];

/// The cases of the stacking script, in the order of their digests.
pub const STACK_CASES: [&str; 3] = ["stacking script", "join", "group sums"];

/// The project of the stacking script: the wide file and the long one as its data.
fn stack_project(wide: &[u8], long: &[u8]) -> zeff_engine::fs::MemoryFileSystem {
    let fs = zeff_engine::fs::MemoryFileSystem::new();
    fs.add_file(
        "/b/zeff.toml",
        format!(
            "[project]\nname = \"b\"\nzeff = \"{}\"\nedition = \"preview\"\n",
            zeff_engine::VERSION
        ),
    );
    fs.add_file("/b/data/wide.csv", wide);
    fs.add_file("/b/data/long.csv", long);
    fs
}

/// The stacking script run through the engine as `zeff run` runs it: what it printed, then
/// what it reported. The two files are read, the sales stacked and joined to the prices, the
/// sums taken and the regression fitted. The hash of each statement's result is taken, as a
/// run takes it for its record (step 28b).
pub fn stacking(wide: &[u8], long: &[u8]) -> String {
    use zeff_engine::project::Project;
    let fs = stack_project(wide, long);
    let project = Project::open(&fs, std::path::Path::new("/b")).expect("the project opens");
    let text = format!("{STACK_FRAMES}{STACK_RESULTS}");
    let options = zeff_engine::run::RunOptions {
        hash_results: true,
        ..zeff_engine::run::RunOptions::default()
    };
    let outcome =
        zeff_engine::run::run_script_with(&fs, &project, "scripts/main.zeff", &text, &options);
    assert_eq!(
        outcome.exit_code, 0,
        "the stacking script failed:\n{}",
        outcome.output.stderr
    );
    assert!(
        outcome.output.statements.iter().all(|s| s.hash.is_some()),
        "a statement of the stacking script has no result hash"
    );
    format!("{}{}", outcome.output.stdout, outcome.output.stderr)
}

/// The hash of a frame as a run's record names it (step 28b): the frame's Arrow file made
/// and hashed, in blocks on every core.
pub fn result_hash(table: &Table) -> String {
    zeff_engine::result_schema::hash(&Value::Frame(Frame::new(table.clone())))
        .expect("a frame of the schema")
}

/// The frames the join and the group sums are timed on, made once by the engine from the two
/// files: the stacked sales with their week, the prices, and the two joined.
pub struct StackFrames {
    pub weeks: Table,
    pub prices: Table,
    pub sold: Table,
}

/// The frames of [`STACK_FRAMES`], as the engine binds them.
pub fn stack_frames(wide: &[u8], long: &[u8]) -> StackFrames {
    use zeff_engine::project::Project;
    let fs = stack_project(wide, long);
    let project = Project::open(&fs, std::path::Path::new("/b")).expect("the project opens");
    let (outcome, frames) = zeff_engine::run::run_script_keeping(
        &fs,
        &project,
        "scripts/main.zeff",
        STACK_FRAMES,
        &zeff_engine::run::RunOptions::default(),
        &zeff_engine::control::Control::new(),
        None,
    );
    assert_eq!(
        outcome.exit_code, 0,
        "the frames of the stacking script failed:\n{}",
        outcome.output.stderr
    );
    let frame = |name: &str| -> Table {
        frames
            .iter()
            .find(|(bound, _)| bound == name)
            .map(|(_, frame)| (*frame.table).clone())
            .unwrap_or_else(|| panic!("the run bound no frame `{name}`"))
    };
    StackFrames {
        weeks: frame("weeks"),
        prices: frame("prices"),
        sold: frame("sold"),
    }
}

/// The join: `weeks.merge(prices, on: [shop, item, week], relation: many_to_one)`, every
/// stacked row kept with the price of its item in its week where one is known.
pub fn join(weeks: &Table, prices: &Table) -> Value {
    call(
        zeff_data::merge::merge,
        weeks,
        vec![
            Some(Value::Frame(Frame::new(prices.clone()))),
            Some(Value::Vars(vec![
                "shop".to_string(),
                "item".to_string(),
                "week".to_string(),
            ])),
            None,
            Some(Value::Word("many_to_one".to_string())),
        ],
    )
}

/// The group sums: `sold.sum(units, by: [group, week])`, one grouped reducer over the joined
/// rows, by a text key and a whole number.
pub fn group_sums(sold: &Table) -> Value {
    call(
        zeff_data::reducers::sum,
        sold,
        vec![
            Some(Value::Var("units".to_string())),
            Some(Value::Vars(vec!["group".to_string(), "week".to_string()])),
        ],
    )
}

/// The digests of the three cases at the sizes of `STACK_ROWS[size]`, in the order of
/// [`STACK_CASES`], and the frames the last two were made on.
pub fn stack_digests(wide: &[u8], long: &[u8]) -> ([String; 3], StackFrames) {
    let frames = stack_frames(wide, long);
    let joined = join(&frames.weeks, &frames.prices);
    // The join made through the package body is the frame the script bound.
    if let Value::Frame(frame) = &joined {
        assert_eq!(
            table_digest(&frame.table),
            table_digest(&frames.sold),
            "the join differs from the frame the script joined"
        );
    }
    let found = [
        zeff_hash::hash_hex(stacking(wide, long).as_bytes()),
        value_digest(&joined),
        value_digest(&group_sums(&frames.sold)),
    ];
    (found, frames)
}

/// The cases of the stacking script whose digest differs from the stored one, as lines to
/// report. Empty when every case holds.
pub fn stack_mismatches(size: usize, found: &[String; 3]) -> Vec<String> {
    STACK_CASES
        .iter()
        .zip(found.iter().zip(STACK_EXPECTED[size].iter()))
        .filter(|(_, (found, stored))| found.as_str() != **stored)
        .map(|(name, (found, stored))| {
            format!(
                "{name} at {} and {} rows: stored {stored}, found \"{found}\"",
                STACK_ROWS[size].0, STACK_ROWS[size].1
            )
        })
        .collect()
}

// ----- the browser build (release 0.7.0, step 33e3; testing handbook, section 6) -----

/// The sizes the browser build is timed at: the ten million rows of the native suite are a
/// file of half a gigabyte, which a window of the browser cannot hold beside its columns.
pub const BROWSER_SIZES: [usize; 2] = [10_000, 1_000_000];

/// The cases of the browser build, each a script run through the engine's worker on the
/// generated file as `data/bench.csv`: what an interface would ask for. Every script reads
/// the file, so the first case is the cost the others share.
pub const BROWSER_CASES: [(&str, &str); 6] = [
    (
        "import",
        "let d = import(\"data/bench.csv\")\nprint(d.n_rows())\n",
    ),
    (
        "summary_by_group",
        "let d = import(\"data/bench.csv\")\nd.summary([y, x1, x2], by: g)\n",
    ),
    (
        "mean_by_group",
        "let d = import(\"data/bench.csv\")\nd.mean(y, by: g)\n",
    ),
    (
        "aggregate_by_group",
        "let d = import(\"data/bench.csv\")\nd.aggregate(m = mean(y), s = sd(x1), rows = n(), by: g)\n",
    ),
    (
        "reg",
        "let d = import(\"data/bench.csv\")\nd.reg(y ~ x1 + x2 + d)\n",
    ),
    ("chain", CHAIN_SCRIPT),
];

/// What a browser case prints and says when the native engine runs it: the text the
/// WebAssembly build must give to the byte before its time counts.
pub fn browser_expected(bytes: &[u8], script: &str) -> String {
    use zeff_engine::fs::MemoryFileSystem;
    use zeff_engine::project::Project;
    let fs = MemoryFileSystem::new();
    fs.add_file(
        "/project/zeff.toml",
        format!(
            "[project]\nname = \"bench\"\nzeff = \"{}\"\nedition = \"preview\"\n",
            zeff_engine::VERSION
        ),
    );
    fs.add_file("/project/data/bench.csv", bytes);
    let project =
        Project::open(&fs, std::path::Path::new("/project")).expect("the bench project opens");
    let outcome = zeff_engine::run::run_script(&fs, &project, "scripts/main.zeff", script);
    format!("{}{}", outcome.output.stdout, outcome.output.stderr)
}
