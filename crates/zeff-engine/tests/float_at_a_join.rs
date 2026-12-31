//! An Int joined with a Float (release 0.12.0, step 5a; open decision #440; Language Reference,
//! section 3.7, "Conversions": the change from Int to Float is "implicit everywhere:
//! arithmetic, comparisons, arguments, list and `case` joins"). The checker joined the types
//! and the engine kept each value as it was written, so that `type_of` of a list said
//! `List<Float>` and that of its item `Int`, and whole-number arithmetic ran where the type
//! said Float. The first two tests are the cases of the entry, written before the change.

use proptest::prelude::*;
use zeff_testkit::run;

/// The number of cases of a property run: the usual number, multiplied by
/// `ZEFF_PROPERTY_MULTIPLIER` when the nightly job sets it (testing handbook, section 2.2).
fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

/// What a script prints, with no message at all.
fn prints(script: &str) -> String {
    let outcome = run(script);
    assert_eq!(outcome.exit_code, 0, "{script}:\n{}", outcome.output.stderr);
    assert_eq!(outcome.output.stderr, "", "{script}: no message expected");
    // A printed list spread into its items one to a line (`zeff_testkit::spread`): these tests
    // compare values, and the layout of a list is held where printing is tested.
    zeff_testkit::spread_text(&outcome.output.stdout)
}

// ----- the two cases of the entry -----

/// `[3000000, 2.5]` was a `List<Float>` whose first item was an Int, and its cube stopped with
/// Z0211, "Int overflow: 9000000000000 * 3000000 does not fit in 64 bits"; with the item
/// written `3000000.0` it printed `2.7e+19`.
#[test]
fn an_item_of_a_list_of_floats_is_a_float() {
    let script = "let xs = [3000000, 2.5]\ntype_of(xs)\ntype_of(xs[1])\nxs[1] * xs[1] * xs[1]\n";
    assert_eq!(prints(script), "List<Float>\nFloat\n2.7e+19\n");
    assert_eq!(
        prints(&script.replace("3000000,", "3000000.0,")),
        prints(script)
    );
}

/// `if true { 3000000 } else { 2.5 }` bound an Int, and its cube stopped likewise.
#[test]
fn an_if_that_joins_an_int_with_a_float_gives_a_float() {
    let script = "let k = if 1 < 2 { 3000000 } else { 2.5 }\ntype_of(k)\nk * k * k\nk.is(Float)\n";
    assert_eq!(prints(script), "Float\n2.7e+19\ntrue\n");
}

// ----- each join -----

/// A list written out: its numbers, those of the lists inside it, and those of a range
/// written among lists.
#[test]
fn a_list_written_out() {
    assert_eq!(
        prints("let xs = [1, 2.5, 3]\n[for x in xs { type_of(x) }]\nxs\n"),
        "Float\nFloat\nFloat\n1\n2.5\n3\n"
    );
    assert_eq!(
        prints("let n = [[1, 2], [2.5]]\ntype_of(n)\ntype_of(n[1])\ntype_of(n[1][2])\n"),
        "List<List<Float>>\nList<Float>\nFloat\n"
    );
    assert_eq!(
        prints("let n = [1..3, [0.5]]\ntype_of(n)\ntype_of(n[1][3])\n"),
        "List<List<Float>>\nFloat\n"
    );
    // `NA` stays `NA`, and a value kept by `attempt` stays what it is.
    assert_eq!(
        prints("let xs = [1, NA, 2.5]\ntype_of(xs)\ntype_of(xs[1])\ntype_of(xs[2])\nxs\n"),
        "List<Float>\nFloat\nNA\n1\nNA\n2.5\n"
    );
    assert_eq!(
        prints(
            "let xs = [1, attempt(error(\"no\")), 2.5]\ntype_of(xs[1])\ntype_of(xs[2])\nxs[2].is(Failed)\n"
        ),
        "Float\nFailed\ntrue\n"
    );
}

/// A comprehension, whose items join as those of a list written out: through an `if`, a
/// `case` and a list in its body.
#[test]
fn a_comprehension() {
    assert_eq!(
        prints(
            "let w = [for i in 1..3 { if i > 1 { i } else { 0.5 } }]\ntype_of(w)\n[for x in w { type_of(x) }]\nw\n"
        ),
        "List<Float>\nFloat\nFloat\nFloat\n0.5\n2\n3\n"
    );
    assert_eq!(
        prints(
            "let w = [for i in 1..3 { case { i > 2 => 0.25, _ => i } }]\n[for x in w { type_of(x) }]\n"
        ),
        "Float\nFloat\nFloat\n"
    );
    assert_eq!(
        prints("let w = [for i in 1..2 { [i, 0.5] }]\ntype_of(w)\ntype_of(w[2][1])\n"),
        "List<List<Float>>\nFloat\n"
    );
}

/// An `if` with its `else`, a chain of them, and a `case`: whichever block or arm is taken,
/// what it gives is of the joined type.
#[test]
fn an_if_and_a_case() {
    for (a, expected) in [(1, "1"), (2, "2"), (3, "0.5")] {
        let script = format!(
            "let a = {a}\nlet v = if a == 1 {{ 1 }} else if a == 2 {{ 2 }} else {{ 0.5 }}\ntype_of(v)\nv\n"
        );
        assert_eq!(prints(&script), format!("Float\n{expected}\n"));
        let script = format!(
            "let a = {a}\nlet v = case {{ a == 1 => 1, a == 2 => 2, _ => 0.5 }}\ntype_of(v)\nv\n"
        );
        assert_eq!(prints(&script), format!("Float\n{expected}\n"));
    }
    // Lists in the two blocks join item by item.
    assert_eq!(
        prints(
            "let n = 2\nlet z = if n > 1 { [1, 2] } else { [2.5] }\ntype_of(z)\ntype_of(z[1])\n"
        ),
        "List<Float>\nFloat\n"
    );
    // An `if` without `else` is a statement, and one whose blocks are both Ints gives an Int.
    assert_eq!(
        prints("let n = 2\nlet z = if n > 1 { 1 } else { 2 }\ntype_of(z)\n"),
        "Int\n"
    );
    // Inside a function, where the last expression of the body is the join.
    assert_eq!(
        prints(
            "/// One of two numbers.\nfn pick(a: Int) -> Float {\n    if a > 1 { 3 } else { 0.5 }\n}\ntype_of(pick(2))\ntype_of(pick(1))\n"
        ),
        "Float\nFloat\n"
    );
}

/// A `case` over the rows of a frame gave a column of Floats before the change and gives it
/// still.
#[test]
fn a_case_over_a_column_is_a_column_of_floats_as_before() {
    assert_eq!(
        prints(
            "let d = frame(x = [-1, 1, 2]).add(y = case { x > 0 => 1, _ => 0.5 })\ntype_of(d[\"y\"])\nd[\"y\"].first()\ntype_of(d[\"y\"].last())\n"
        ),
        "Column<Float>\n0.5\nFloat\n"
    );
}

/// The values of a mapping join as the items of a list do, and `append` gives a list of the
/// join of the items and the item added.
#[test]
fn a_mapping_and_an_appended_item() {
    assert_eq!(
        prints("let m = [\"a\" => 1, \"b\" => 2.5]\ntype_of(m)\ntype_of(m[\"a\"])\n"),
        "Mapping<Str, Float>\nFloat\n"
    );
    assert_eq!(
        prints("let ys = [1, 2].append(2.5)\ntype_of(ys)\ntype_of(ys[1])\nys\n"),
        "List<Float>\nFloat\n1\n2\n2.5\n"
    );
    assert_eq!(
        prints("let ys = [[1], [2]].append([2.5])\ntype_of(ys)\ntype_of(ys[1][1])\n"),
        "List<List<Float>>\nFloat\n"
    );
}

// ----- what is no join of an Int with a Float -----

/// Whole numbers alone stay Ints, with their arithmetic; so do the items of other types.
#[test]
fn what_joins_no_float_is_left_as_written() {
    assert_eq!(
        prints("let xs = [1, 2, 3]\ntype_of(xs)\ntype_of(xs[1])\ndiv(xs[3], 2)\n"),
        "List<Int>\nInt\n1\n"
    );
    assert_eq!(
        prints("let xs = [1, 2].append(3)\ntype_of(xs)\ntype_of(xs[3])\n"),
        "List<Int>\nInt\n"
    );
    assert_eq!(
        prints("let n = [[1, 2], [3]]\ntype_of(n)\nlet m = [1 => \"a\", 2 => \"b\"]\ntype_of(m)\n"),
        "List<List<Int>>\nMapping<Int, Str>\n"
    );
    assert_eq!(
        prints(
            "let s = [\"a\", NA, \"b\"]\ntype_of(s)\nlet r = [{ a: 1 }, { a: 2 }]\ntype_of(r[1].a)\n"
        ),
        "List<Str>\nInt\n"
    );
    // A whole number is found among Floats as before, and the list prints as before.
    assert_eq!(
        prints("is_in(1, [1, 2.5])\n[1, 1.0, 2.5].unique()\n"),
        "true\n1\n2.5\n"
    );
}

// ----- a value the checker has no type for -----

/// Where the checker has no type for an item, what the value is decides when the script runs:
/// a number read from a frame's column by name is an Int, and joined with a Float in a list it
/// becomes one.
#[test]
fn a_value_typed_only_when_the_script_runs_is_joined_too() {
    let script = "let f = frame(c = [3000000, 2])\nlet v = f[\"c\"].first()\ntype_of(v)\nlet u = [v, 2.5]\ntype_of(u)\ntype_of(u[1])\nu[1] * u[1] * u[1]\n";
    assert_eq!(prints(script), "Int\nList<Float>\nFloat\n2.7e+19\n");
    let script = "let f = frame(c = [3000000, 2])\nlet u = [for i in 1..2 { [f[\"c\"].first(), 0.5][i] }]\ntype_of(u[1])\n";
    assert_eq!(prints(script), "Float\n");
}

// ----- exactness -----

/// The change is exact up to 2^53, as section 3.7 says, and above it gives the nearest Float.
#[test]
fn the_change_is_exact_up_to_two_to_the_fifty_third() {
    assert_eq!(
        prints("let xs = [9007199254740992, 0.5]\nxs[1] == 9007199254740992\nto(xs[1], Int)\n"),
        "true\n9007199254740992\n"
    );
    assert_eq!(
        prints("let xs = [-9007199254740991, 0.5]\nto(xs[1], Int)\n"),
        "-9007199254740991\n"
    );
}

/// A list of numbers as a script writes it: each an Int, a Float or `NA`.
fn item() -> impl Strategy<Value = (String, bool)> {
    prop_oneof![
        4 => (-1_000_000i64..1_000_000).prop_map(|i| (i.to_string(), false)),
        2 => (-1_000_000i64..1_000_000, 1u32..8).prop_map(|(i, k)| {
            (format!("{}", i as f64 + f64::from(k) / 8.0), true)
        }),
        1 => Just(("NA".to_string(), false)),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(40)))]

    /// `type_of` of a list agrees with that of each of its items: where one item is a Float
    /// every number is, and where none is every number is an Int. And the list prints as the
    /// same list with every whole number written as a Float.
    #[test]
    fn the_type_of_a_list_agrees_with_that_of_each_item(
        items in proptest::collection::vec(item(), 1..8),
        first in -1_000i64..1_000,
    ) {
        // One number at least, so that the list has a type.
        let mut written: Vec<String> = vec![first.to_string()];
        written.extend(items.iter().map(|(text, _)| text.clone()));
        let float = items.iter().any(|(_, is_float)| *is_float);
        let of_items = if float { "Float" } else { "Int" };
        let list = written.join(", ");
        let found = prints(&format!(
            "let xs = [{list}]\ntype_of(xs)\n[for x in xs {{ type_of(x) }}]\n"
        ));
        let mut expected = format!("List<{of_items}>\n");
        for text in &written {
            expected.push_str(if text == "NA" { "NA" } else { of_items });
            expected.push('\n');
        }
        prop_assert_eq!(found, expected, "[{}]", list);

        // Inside a list of lists, and through an `if`.
        let found = prints(&format!(
            "let n = [[{first}], [{list}]]\ntype_of(n)\ntype_of(n[1][1])\nlet k = if len(n) > 1 {{ {first} }} else {{ n[2][1] }}\ntype_of(k)\n"
        ));
        prop_assert_eq!(
            found,
            format!("List<List<{of_items}>>\n{of_items}\n{of_items}\n"),
            "[{}]", list
        );

        // The values are those of the list written with Floats throughout.
        if float {
            let as_floats: Vec<String> = written
                .iter()
                .map(|text| match text.parse::<i64>() {
                    Ok(i) => format!("to({i}, Float)"),
                    Err(_) => text.clone(),
                })
                .collect();
            prop_assert_eq!(
                prints(&format!("[{list}]\n")),
                prints(&format!("[{}]\n", as_floats.join(", ")))
            );
        }
    }
}
