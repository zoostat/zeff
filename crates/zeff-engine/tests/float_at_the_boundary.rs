//! An Int given where a project function declares a Float (release 0.11.0, step 42b; open
//! decision #347; Language Reference, section 3.7, "Conversions": the change from Int to Float
//! is "implicit everywhere: arithmetic, comparisons, arguments, list and `case` joins,
//! `Column<Int>` where `Column<Float>` is expected"). The engines accepted the Int and kept it
//! an Int, so integer arithmetic ran where the signature promised Floats: a function gave a
//! value for `3000000.0` and stopped the script for `3000000`. The first two tests are the
//! cases of the entry, written before the change.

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

/// What a script prints and says, whatever its exit code.
fn said(script: &str) -> String {
    let outcome = run(script);
    format!(
        "---- exit code {}\n{}{}",
        outcome.exit_code, outcome.output.stdout, outcome.output.stderr
    )
}

const CUBE: &str = "/// The cube of a number.\nfn cube(x: Float) -> Float {\n    x * x * x\n}\n";

const REM0: &str = "/// The remainder by zero.\nfn rem0(x: Float) -> Float {\n    mod(x, 0)\n}\n";

// ----- the two cases of the entry -----

/// `cube(3000000)` stopped with Z0211, "Int overflow: 9000000000000 * 3000000 does not fit in
/// 64 bits", where `cube(3000000.0)` printed `2.7e+19`.
#[test]
fn the_cube_of_a_whole_number_is_the_cube_of_the_same_float() {
    assert_eq!(prints(&format!("{CUBE}cube(3000000.0)\n")), "2.7e+19\n");
    assert_eq!(prints(&format!("{CUBE}cube(3000000)\n")), "2.7e+19\n");
    assert_eq!(
        prints(&format!("{CUBE}cube(3000000) == cube(3000000.0)\n")),
        "true\n"
    );
}

/// `rem0(5)` stopped with Z0212, "division by zero", where `rem0(5.0)` gave `NA` with warning
/// W0205. The two calls now say the same, letter for letter.
#[test]
fn the_remainder_by_zero_is_na_for_a_whole_number_as_for_a_float() {
    let float = said(&format!("{REM0}rem0(5.0)\n"));
    assert!(
        float.contains("exit code 0") && float.contains("W0205"),
        "{float}"
    );
    assert_eq!(said(&format!("{REM0}rem0(5)\n")), float);
}

// ----- where a function is entered -----

/// The parameter holds a Float, whatever was written for it: positionally, by name, through a
/// default, through a spread, and when the checker could not know the argument's type.
#[test]
fn a_float_parameter_holds_a_float() {
    let kind = "/// The type its parameter holds.\nfn kind(x: Float) -> Str {\n    type_of(x).to(Str)\n}\n";
    assert_eq!(
        prints(&format!(
            "{kind}kind(1)\nkind(x: 1)\nkind(1.5)\nlet seven = 7\nkind(seven)\nkind(seven + 1)\nkind(..{{x: 2}})\n"
        )),
        "Float\nFloat\nFloat\nFloat\nFloat\nFloat\n"
    );
    assert_eq!(
        prints(
            "/// Is it a Float.\nfn is_float(x: Float) -> Bool {\n    x.is(Float)\n}\nis_float(1)\n"
        ),
        "true\n"
    );
    // A default written as a whole number.
    assert_eq!(
        prints(
            "/// The type its parameter holds.\nfn kind_of(x: Float = 2) -> Str {\n    type_of(x).to(Str)\n}\nkind_of()\nkind_of(3)\n"
        ),
        "Float\nFloat\n"
    );
    // An optional parameter: a whole number becomes a Float, and one left out is still `NA`.
    assert_eq!(
        prints(
            "/// The type its parameter holds.\nfn kind_of(x: Float?) -> Str {\n    if is_missing(x) { \"left out\" } else { type_of(x).to(Str) }\n}\nkind_of()\nkind_of(3)\n"
        ),
        "left out\nFloat\n"
    );
    // Types the checker does not know before the run: a field of any record, an item of any
    // list.
    assert_eq!(
        prints(&format!(
            "{kind}/// Through a record.\nfn of_field(r: Record) -> Str {{\n    kind(r.a)\n}}\n/// Through a list.\nfn of_item(xs: List) -> Str {{\n    kind(xs[1])\n}}\nof_field({{a: 3}})\nof_item([4])\n"
        )),
        "Float\nFloat\n"
    );
    // A function given to `map`, called by the engine with each item of a list of any items.
    assert_eq!(
        prints(&format!(
            "{kind}/// Each item's.\nfn kinds(xs: List) -> List {{\n    map(xs, kind)\n}}\nkinds([1, 2])\n"
        )),
        "Float\nFloat\n"
    );
    // `NA` stays `NA`.
    assert_eq!(
        prints(
            "/// Whether it is missing.\nfn gone(x: Float) -> Bool {\n    is_missing(x)\n}\ngone(to(NA, Int))\n"
        ),
        "true\n"
    );
}

/// A parameter declared `Int` is not touched, nor one declared `List`, `Column` or `Record`
/// alone, which take what they are given.
#[test]
fn what_is_not_declared_a_float_is_left_as_given() {
    assert_eq!(
        prints(
            "/// The type its parameter holds.\nfn kind(x: Int) -> Str {\n    type_of(x).to(Str)\n}\nkind(1)\n"
        ),
        "Int\n"
    );
    assert_eq!(
        prints(
            "/// The type of its items.\nfn kind(xs: List) -> Str {\n    type_of(xs).to(Str)\n}\nkind([1, 2])\n"
        ),
        "List<Int>\n"
    );
    assert_eq!(
        prints(
            "/// The type of its column.\nfn kind(x: Column) -> Str {\n    type_of(x).to(Str)\n}\nkind(frame(a = [1, 2])[\"a\"])\n"
        ),
        "Column<Int>\n"
    );
    assert_eq!(
        prints(
            "/// The type of its field.\nfn kind(r: Record) -> Str {\n    type_of(r.a).to(Str)\n}\nkind({a: 1})\n"
        ),
        "Int\n"
    );
    // A built-in function keeps the kind of number it is given, as its page says.
    assert_eq!(
        prints("type_of(abs(-3))\ntype_of(abs(-3.5))\n"),
        "Int\nFloat\n"
    );
}

// ----- where a function is left -----

/// A body declared `-> Float` that ends in a whole number, or returns one early, gives a Float.
#[test]
fn a_float_result_is_a_float() {
    assert_eq!(
        prints("/// One.\nfn one() -> Float {\n    1\n}\ntype_of(one())\none()\n"),
        "Float\n1\n"
    );
    assert_eq!(
        prints(
            "/// Early or late.\nfn pick(early: Bool) -> Float {\n    if early { return 1 }\n    2\n}\ntype_of(pick(true))\ntype_of(pick(false))\n"
        ),
        "Float\nFloat\n"
    );
    // The overflow the result's type forbids: the result is used as a Float where it lands.
    assert_eq!(
        prints("/// Three million.\nfn big() -> Float {\n    3000000\n}\nbig() * big() * big()\n"),
        "2.7e+19\n"
    );
    // An Int result stays an Int.
    assert_eq!(
        prints("/// One.\nfn one() -> Int {\n    1\n}\ntype_of(one())\n"),
        "Int\n"
    );
}

// ----- columns, lists, records and mappings -----

/// A `Column<Int>` given for a `Column<Float>` is a `Column<Float>` of the same values, with
/// its missing values where they were, as a parameter and as a result.
#[test]
fn a_column_of_whole_numbers_becomes_a_column_of_floats() {
    let data = "let d = frame(a = [1, NA, 3], b = [1.5, 2.5, NA])\n";
    let same = "/// The same column.\nfn same(x: Column<Float>) -> Column<Float> {\n    x\n}\n/// The type inside.\nfn inside(x: Column<Float>) -> Str {\n    type_of(x).to(Str)\n}\n/// A column of whole numbers, declared of Floats.\nfn out(d: Frame) -> Column<Float> {\n    d[\"a\"]\n}\n";
    assert_eq!(
        prints(&format!(
            "{same}{data}inside(d[\"a\"])\ninside(d[\"b\"])\ntype_of(same(d[\"a\"]))\ntype_of(out(d))\n"
        )),
        "Column<Float>\nColumn<Float>\nColumn<Float>\nColumn<Float>\n"
    );
    // The values are those of `to(x, Float)`, row for row.
    assert_eq!(
        prints(&format!("{same}{data}same(d[\"a\"])\n")),
        prints(&format!("{data}to(d[\"a\"], Float)\n"))
    );
    // A column of Floats is the column given, and one of another declared type is not touched.
    assert_eq!(
        prints(&format!("{same}{data}same(d[\"b\"])\n")),
        prints(&format!("{data}d[\"b\"]\n"))
    );
    assert_eq!(
        prints(
            "/// The type inside.\nfn inside(x: Column<Int>) -> Str {\n    type_of(x).to(Str)\n}\ninside(frame(a = [1, 2])[\"a\"])\n"
        ),
        "Column<Int>\n"
    );
    // The overflow a column of Ints would meet: the squares of three thousand million.
    assert_eq!(
        prints(
            "/// Squares.\nfn squares(x: Column<Float>) -> Column<Float> {\n    x * x\n}\nsquares(frame(a = [3000000000, 4000000000])[\"a\"])\n"
        ),
        prints("let x = frame(a = [3000000000.0, 4000000000.0])[\"a\"]\nx * x\n")
    );
}

/// The items of a `List<Float>`, the fields of a record type and the values of a mapping are
/// held to their declared types in the same way.
#[test]
fn the_items_of_a_list_and_the_fields_of_a_record_become_floats() {
    assert_eq!(
        prints(
            "/// The type of its first item.\nfn first_kind(xs: List<Float>) -> Str {\n    type_of(xs[1]).to(Str)\n}\nfirst_kind([1, 2])\nfirst_kind([1, 2.5])\nfirst_kind([NA, 2])\n"
        ),
        "Float\nFloat\nNA\n"
    );
    assert_eq!(
        prints(
            "/// Whole numbers, declared Floats.\nfn out() -> List<Float> {\n    [1, 2]\n}\ntype_of(out())\ntype_of(out()[1])\n"
        ),
        "List<Float>\nFloat\n"
    );
    assert_eq!(
        prints(
            "/// The cube of each.\nfn cubes(xs: List<Float>) -> List<Float> {\n    [for x in xs { x * x * x }]\n}\ncubes([3000000, 2])\n"
        ),
        "2.7e+19\n8\n"
    );
    assert_eq!(
        prints(
            "/// The type of a field.\nfn field_kind(r: {a: Float, n: Int}) -> Str {\n    join([type_of(r.a).to(Str), type_of(r.n).to(Str)], \" \")\n}\nfield_kind({a: 1, n: 2})\n"
        ),
        "Float Int\n"
    );
    assert_eq!(
        prints(
            "/// The type of a value.\nfn value_kind(m: Mapping<Str, Float>) -> Str {\n    type_of(m[\"a\"]).to(Str)\n}\nvalue_kind([\"a\" => 1])\n"
        ),
        "Float\n"
    );
    // A list of lists.
    assert_eq!(
        prints(
            "/// The type of an item of an item.\nfn deep(xs: List<List<Float>>) -> Str {\n    type_of(xs[1][1]).to(Str)\n}\ndeep([[1, 2], [3]])\n"
        ),
        "Float\n"
    );
}

/// A whole number up to 2^53 is the same number as a Float; beyond it the nearest Float is
/// taken, as `to(x, Float)` takes it (section 3.7: "exact up to 2^53").
#[test]
fn the_change_is_exact_up_to_two_to_the_fifty_third() {
    let same = "/// The same number.\nfn same(x: Float) -> Float {\n    x\n}\n";
    for n in [
        "0",
        "-1",
        "9007199254740992",
        "-9007199254740992",
        "9007199254740993",
        "9223372036854775807",
        "-9223372036854775808",
    ] {
        assert_eq!(
            prints(&format!("{same}same({n}) == to({n}, Float)\nsame({n})\n")),
            prints(&format!("true\nto({n}, Float)\n")),
            "{n}"
        );
    }
    assert_eq!(
        prints(&format!(
            "{same}same(9007199254740992) == 9007199254740992\n"
        )),
        "true\n"
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(40)))]

    /// A function of Floats called with whole numbers gives, to the last bit and with the same
    /// messages, what it gives called with the same numbers written as Floats: nothing in its
    /// body runs as integer arithmetic.
    #[test]
    fn whole_numbers_and_the_same_floats_give_the_same(
        a in -4_000_000_000i64..4_000_000_000,
        b in -4_000_000_000i64..4_000_000_000,
        c in -9i64..10,
    ) {
        let function = "/// A polynomial, a quotient and a remainder.\nfn mixed(x: Float, y: Float, k: Float) -> List<Float> {\n    [x * x * y - y * y * y, x * y / k, mod(x, k), div(y, 7), x - y * k]\n}\n";
        let whole = run(&format!("{function}mixed({a}, {b}, {c})\n"));
        let floats = run(&format!(
            "{function}mixed(to({a}, Float), to({b}, Float), to({c}, Float))\n"
        ));
        prop_assert_eq!(floats.exit_code, 0, "{}", floats.output.stderr);
        prop_assert_eq!(whole.exit_code, 0, "{}", whole.output.stderr);
        prop_assert_eq!(&whole.output.stdout, &floats.output.stdout);
        prop_assert_eq!(&whole.output.stderr, &floats.output.stderr);
    }
}
