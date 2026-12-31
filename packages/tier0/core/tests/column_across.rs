//! A column printed across the line, as R prints a vector (release 0.12.0, step 6a; open
//! decision #253; Language Reference, section 3.8). The reference is R's
//! `tests/reference/r/vector_layout.json`: thirteen vectors of numbers, each as R 4.6.0 prints
//! it at three widths of the page. A column of the same numbers, printed at the same width, is
//! held to R's lines to the letter: the position markers, the one width, the one number of
//! decimals. The stored outputs hold what R has no word for or writes otherwise: text in
//! quotes two spaces apart, dates, true and false, the labels of a category, a number written
//! with an exponent, the count of what is not shown. The properties hold that the values
//! printed are the values held, for a column of any numbers or text at any width.

use proptest::prelude::*;
use serde_json::Value as Json;
use zeff_columns::Column;
use zeff_core::display::{ACROSS_LIMIT, floats_of_one_block, format_float, show_width};
use zeff_core::value::Value;
use zeff_testkit::root;

/// The reference file of these tests, as the validation record names it.
const FILE: &str = "r/vector_layout.json";

fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

fn ints(values: &[Option<i64>]) -> Column {
    Column::ints(values.iter().copied())
}

fn floats(values: &[Option<f64>]) -> Column {
    Column::floats(values.iter().copied()).0
}

fn printed(column: Column, width: usize) -> String {
    show_width(&Value::Column(column), width)
}

/// The lines under the heading of a printed column.
fn body(printed: &str) -> Vec<&str> {
    printed.lines().skip(1).collect()
}

/// The cells of the lines of values, with the position each line's marker gives its first
/// cell: the marker is taken off, and what is left is parted at spaces, a text in quotes
/// keeping its own.
fn cells(lines: &[&str]) -> Vec<(usize, Vec<String>)> {
    lines
        .iter()
        .filter(|line| !line.starts_with('…'))
        .map(|line| {
            let (marker, rest) = line.trim_start().split_once(']').expect(line);
            let position: usize = marker.strip_prefix('[').expect(line).parse().expect(line);
            let mut cells = Vec::new();
            let mut chars = rest.chars().peekable();
            while let Some(&c) = chars.peek() {
                if c == ' ' {
                    chars.next();
                    continue;
                }
                let mut cell = String::new();
                if c == '"' {
                    cell.push(c);
                    chars.next();
                    let mut escaped = false;
                    for c in chars.by_ref() {
                        cell.push(c);
                        match c {
                            _ if escaped => escaped = false,
                            '\\' => escaped = true,
                            '"' => break,
                            _ => {}
                        }
                    }
                } else {
                    while let Some(&c) = chars.peek() {
                        if c == ' ' {
                            break;
                        }
                        cell.push(c);
                        chars.next();
                    }
                }
                cells.push(cell);
            }
            (position, cells)
        })
        .collect()
}

/// Every cell in order, the markers checked on the way: each line's marker is the position of
/// its first cell.
fn in_order(lines: &[&str]) -> Vec<String> {
    let mut all = Vec::new();
    for (position, line) in cells(lines) {
        assert_eq!(position, all.len() + 1, "{lines:#?}");
        all.extend(line);
    }
    all
}

/// The text a quoted cell holds.
fn unquoted(cell: &str) -> String {
    let inner = cell
        .strip_prefix('"')
        .and_then(|c| c.strip_suffix('"'))
        .unwrap_or_else(|| panic!("not in quotes: {cell}"));
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some(other) => out.push(other),
            None => panic!("a backslash at the end: {cell}"),
        }
    }
    out
}

#[test]
fn a_column_of_numbers_is_laid_out_as_r_lays_out_the_vector() {
    let text = std::fs::read_to_string(root().join("tests/reference").join(FILE)).unwrap();
    let r: Json = serde_json::from_str(&text).unwrap();
    let cases = r["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 39);
    let (mut lines_compared, mut of_floats) = (0, 0);
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let width = case["width"].as_u64().unwrap() as usize;
        let written: Vec<&str> = case["x"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_str().unwrap())
            .collect();
        let column = match case["kind"].as_str().unwrap() {
            "int" => ints(
                &written
                    .iter()
                    .map(|x| (*x != "NA").then(|| x.parse().unwrap()))
                    .collect::<Vec<_>>(),
            ),
            "float" => {
                of_floats += 1;
                floats(
                    &written
                        .iter()
                        .map(|x| (*x != "NA").then(|| x.parse().unwrap()))
                        .collect::<Vec<_>>(),
                )
            }
            other => panic!("{other}"),
        };
        let in_r: Vec<&str> = case["lines"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l.as_str().unwrap())
            .collect();
        let ours = printed(column, width);
        assert_eq!(body(&ours), in_r, "{name} at {width}\n{ours}");
        lines_compared += in_r.len();
    }
    assert!(lines_compared > 90 && of_floats == 27, "{lines_compared}");
    let record = zeff_validation::check("print", FILE, "R's vectors at three widths");
    record.agreed(
        "the lines of a column of numbers, R's to the letter",
        lines_compared,
    );
}

/// What R has no word for, or writes otherwise, read when it was stored: text, dates, true
/// and false, categories, numbers with an exponent, long columns and short pages.
#[test]
fn columns_of_every_kind_at_three_widths() {
    let text = Column::strs([
        Some("Ann"),
        None,
        Some(""),
        Some("NA"),
        Some("a, b"),
        Some("she said \"no\""),
        Some("two\nlines"),
        Some("São Paulo"),
        Some("Sa\u{303}o Paulo"),
        Some("東京"),
        Some("a much longer text than any of the others here"),
        Some("Zoë"),
    ]);
    let names = Column::strs(
        [
            "store_id",
            "region",
            "city_tier",
            "store_format",
            "week",
            "festival_flag",
            "festival_intensity",
            "weekly_sales",
            "footfall_count",
            "promo_spend",
            "promo_adstock",
            "discount_pct",
            "avg_price",
            "online_orders",
            "staff_count",
            "competitor_dist",
            "store_size",
            "store_ambience",
            "decor_index",
            "complaint_res",
            "extra_1",
            "extra_2",
            "extra_3",
        ]
        .map(Some),
    );
    let dates = Column::dates((0..9).map(|k| (k != 4).then_some(19_786 + 7 * k)));
    let moments = Column::datetimes(
        (0..5).map(|k| (k != 1).then_some(1_709_546_400_000_000 + k * 3_600_000_000)),
    );
    let bools = Column::bools([Some(true), Some(false), None, Some(true), Some(false)]);
    let regions = Column::categories(
        vec![
            "North".to_string(),
            "New South Wales".to_string(),
            "East\tand West".to_string(),
        ],
        [Some(0), Some(1), None, Some(2), Some(1), Some(0), Some(0)],
    )
    .unwrap();
    let mixed = floats(&[
        Some(1.5),
        Some(1e-10),
        Some(f64::INFINITY),
        None,
        Some(-2.25e17),
        Some(f64::NEG_INFINITY),
        Some(-0.0),
        Some(123_456.789),
    ]);
    let certain = floats(&[Some(1_234_567.1), Some(0.000_123_456_7), Some(12.5)]);
    let long = ints(&(1..=250).map(|k| Some(k * k)).collect::<Vec<_>>());
    let one_more = ints(&(1..=101).map(Some).collect::<Vec<_>>());
    let lists = Column::int_lists([Some(vec![Some(1), Some(2)]), None, Some(vec![])]);
    let mut out = String::new();
    for (what, column) in [
        ("text", text),
        ("the names of 23 variables", names),
        ("dates", dates),
        ("dates and times", moments),
        ("true and false", bools),
        ("a category", regions),
        ("numbers with an exponent among them", mixed),
        ("no more digits than a Float holds", certain),
        ("250 whole numbers", long),
        ("101 whole numbers", one_more),
        ("one value", ints(&[Some(7)])),
        ("no value", ints(&[])),
        ("every value missing", floats(&[None, None, None])),
        ("lists, which keep a line each", lists),
    ] {
        for width in [40, 88, 118] {
            out.push_str(&format!("── {what}, at a width of {width}\n"));
            out.push_str(&printed(column.clone(), width));
            out.push('\n');
        }
    }
    insta::assert_snapshot!(out);
    let record = zeff_validation::check(
        "print",
        zeff_validation::STORED,
        "columns of every kind at three widths",
    );
    record.edge(
        "a column of text",
        "each text in double quotes, two spaces apart, set to the left in the width of the longest",
    );
    record.edge(
        "a column of more than 100 values",
        "the first 100, then the count of the rest",
    );
    record.edge("a column of no values", "its heading alone");
    record.edge(
        "a number that prints with an exponent among others",
        "its own text, set to the right, taking no part in the count of decimals",
    );
}

/// The decimals of a block are the most any of its numbers needs at seven significant digits,
/// and the digits a number gains are those of its value: 2/3 beside a number of ten decimals
/// shows ten of its own digits, not zeros after seven.
#[test]
fn the_decimals_of_a_block_are_the_digits_of_the_values() {
    let block =
        |values: &[f64]| floats_of_one_block(&values.iter().map(|x| Some(*x)).collect::<Vec<_>>());
    assert_eq!(block(&[18.08, 22.2]), ["18.08", "22.20"]);
    assert_eq!(block(&[1.0, 2.0, 30.0]), ["1", "2", "30"]);
    assert_eq!(
        block(&[2.0 / 3.0, 0.000_123_456_7]),
        ["0.6666666667", "0.0001234567"]
    );
    assert_eq!(
        block(&[18_412.5, 0.25, 2.718_25]),
        ["18412.50000", "0.25000", "2.71825"]
    );
    // A negative number that rounds to nought has no sign, as in a table.
    assert_eq!(block(&[-0.000_4, 12.5]), ["-0.0004", "12.5000"]);
    assert_eq!(block(&[-0.0, 0.5]), ["0.0", "0.5"]);
    // A number with an exponent, and the infinities, keep their text and add no decimals.
    assert_eq!(
        block(&[1.5, 1e-10, f64::INFINITY, 3e15]),
        ["1.5", "1e-10", "Inf", "3e+15"]
    );
    // Fifteen significant digits at most: spaces stand where the others have decimals.
    assert_eq!(
        block(&[1_234_567.1, 0.000_123_456_7]),
        ["1234567.10000000  ", "0.0001234567"]
    );
    assert_eq!(
        block(&[123_456_789_012_345.0, 0.25]),
        ["123456789012345   ", "0.25"]
    );
    assert_eq!(
        floats_of_one_block(&[None, Some(0.5), None]),
        ["NA", "0.5", "NA"]
    );
    assert!(floats_of_one_block(&[]).is_empty());
}

/// A finite number of a size a column of data holds, either sign: a mantissa and a power of
/// ten from 1e-7 to 1e17, so that both exponent forms are met beside plain numbers.
fn a_number() -> impl Strategy<Value = f64> {
    prop_oneof![
        (1.0f64..10.0, -7i32..18, any::<bool>()).prop_map(|(mantissa, power, negative)| {
            let x = mantissa * 10f64.powi(power);
            if negative { -x } else { x }
        }),
        // Numbers of few decimals, as data has them.
        (-1_000_000i64..1_000_000, 0u32..4).prop_map(|(n, d)| n as f64 / 10f64.powi(d as i32)),
        Just(0.0),
    ]
}

fn some_text() -> impl Strategy<Value = String> {
    prop_oneof![
        "[a-zA-Z0-9 ,\\[\\]\"\\\\é東]{0,12}",
        Just("NA".to_string()),
        Just("a\nb\tc".to_string()),
    ]
}

/// What holds of the lines of any column: no line is wider than the page unless it holds one
/// cell, every full line holds as many cells as the first, and what is not shown is counted.
fn the_layout_holds(
    printed: &str,
    len: usize,
    width: usize,
    to_the_left: bool,
    widest: Option<usize>,
) -> Vec<String> {
    let lines = body(printed);
    let values: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|l| !l.starts_with('…'))
        .collect();
    let parted = cells(&values);
    for (line, (_, cells)) in values.iter().zip(&parted) {
        assert!(
            line.chars().count() <= width || cells.len() == 1,
            "{line:?} at {width}"
        );
    }
    if let Some((_, first)) = parted.first() {
        for (_, cells) in &parted[..parted.len() - 1] {
            assert_eq!(cells.len(), first.len(), "{printed}");
        }
        // One cell more would not have fitted the first line: numbers stand one space apart
        // and anything else two.
        if parted.len() > 1 {
            let marker = values[0].find(']').unwrap() + 1;
            // The width of a cell is that of the widest, which for decimal numbers may end
            // in spaces and is then given by the caller.
            let widest = widest.unwrap_or_else(|| {
                parted
                    .iter()
                    .flat_map(|(_, cells)| cells)
                    .map(|c| c.chars().count())
                    .max()
                    .unwrap()
            });
            let with_one_more = if to_the_left {
                marker + 1 + (first.len() + 1) * widest + 2 * first.len()
            } else {
                marker + (first.len() + 1) * (widest + 1)
            };
            assert!(with_one_more > width, "{printed}");
        }
    }
    let all = in_order(&values);
    assert_eq!(all.len(), len.min(ACROSS_LIMIT), "{printed}");
    let counted = lines.iter().find(|l| l.starts_with('…'));
    if len > ACROSS_LIMIT {
        let rest = len - ACROSS_LIMIT;
        let what = if rest == 1 { "value" } else { "values" };
        assert_eq!(counted, Some(&format!("… and {rest} more {what}").as_str()));
    } else {
        assert_eq!(counted, None);
    }
    all
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(300)))]

    /// The whole numbers printed are the whole numbers held, in their order, a missing one as
    /// `NA`, whatever the width of the page.
    #[test]
    fn the_whole_numbers_printed_are_those_held(
        values in prop::collection::vec(prop::option::weighted(0.9, any::<i64>()), 0..130),
        small in prop::collection::vec(prop::option::weighted(0.9, -999i64..1000), 0..130),
        width in 20usize..200,
    ) {
        for values in [values, small] {
            let text = printed(ints(&values), width);
            prop_assert_eq!(
                text.lines().next().unwrap(),
                format!("Column<Int>: {} value{}", values.len(), if values.len() == 1 { "" } else { "s" })
            );
            let all = the_layout_holds(&text, values.len(), width, false, None);
            for (cell, value) in all.iter().zip(&values) {
                match value {
                    Some(v) => prop_assert_eq!(cell, &v.to_string()),
                    None => prop_assert_eq!(cell, "NA"),
                }
            }
        }
    }

    /// The decimal numbers printed are the numbers held: each is within half a unit of its last
    /// printed decimal of the value, shows at least the digits it shows alone, and every number
    /// written plainly has its point in the same place.
    #[test]
    fn the_decimal_numbers_printed_are_those_held(
        values in prop::collection::vec(prop::option::weighted(0.9, a_number()), 0..130),
        width in 20usize..200,
    ) {
        let text = printed(floats(&values), width);
        let shown = &values[..values.len().min(ACROSS_LIMIT)];
        let widest = floats_of_one_block(shown).iter().map(|c| c.chars().count()).max();
        let all = the_layout_holds(&text, values.len(), width, false, widest);
        let decimals_of = |cell: &str| cell.split_once('.').map_or(0, |(_, d)| d.len());
        let plain = |cell: &str| {
            let digits = cell.strip_prefix('-').unwrap_or(cell);
            digits.starts_with(|c: char| c.is_ascii_digit()) && !digits.contains('e')
        };
        let most = all.iter().filter(|c| plain(c)).map(|c| decimals_of(c)).max().unwrap_or(0);
        for (cell, value) in all.iter().zip(shown) {
            let Some(x) = value else {
                prop_assert_eq!(cell, "NA");
                continue;
            };
            let alone = format_float(*x);
            if !plain(&alone) {
                // An exponent form: its own text.
                prop_assert_eq!(cell, &alone);
                continue;
            }
            let decimals = decimals_of(cell);
            let read: f64 = cell.parse().unwrap();
            let half = 0.5 * 10f64.powi(-(decimals as i32));
            prop_assert!(
                (read - x).abs() <= half * (1.0 + 1e-9) + x.abs() * 4.0 * f64::EPSILON,
                "{} printed {}", x, cell
            );
            prop_assert!(decimals >= decimals_of(&alone), "{} printed {}, alone {}", x, cell, alone);
            // Every plain number has the decimals of the block, or fifteen digits in all.
            let digits = cell.chars().filter(char::is_ascii_digit).count();
            prop_assert!(decimals == most || digits >= 15, "{} printed {} of {}", x, cell, most);
            prop_assert!(x.abs() < 1.0 || digits <= 15 || decimals == 0, "{} printed {}", x, cell);
        }
    }

    /// The texts printed are the texts held: each in quotes that read back to it, a missing
    /// one as `NA` without quotes.
    #[test]
    fn the_texts_printed_are_those_held(
        values in prop::collection::vec(prop::option::weighted(0.9, some_text()), 0..130),
        width in 20usize..200,
    ) {
        let text = printed(Column::strs(values.iter().map(|v| v.as_deref())), width);
        let all = the_layout_holds(&text, values.len(), width, true, None);
        for (cell, value) in all.iter().zip(&values) {
            match value {
                Some(v) => prop_assert_eq!(&unquoted(cell), v),
                None => prop_assert_eq!(cell, "NA"),
            }
        }
    }
}
