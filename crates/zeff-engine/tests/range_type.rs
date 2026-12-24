//! `Range`, a type of its own (release 0.11.0, step 42c; open decision #346; Language
//! Reference, sections 3.2, 3.7, 4 and 5.2). `2..5` was built as the list of its items, so
//! `type_of(2..5)` printed `List<Int>`, `Range` in a signature was an unknown type, and a long
//! range was held item by item. A range is now held as its two ends, run over by `for` without
//! being listed, and made the `List<Int>` of its items wherever a list is expected.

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
    outcome.output.stdout
}

/// What a script prints and says, whatever its exit code.
fn said(script: &str) -> String {
    let outcome = run(script);
    format!(
        "---- exit code {}\n{}{}",
        outcome.exit_code, outcome.output.stdout, outcome.output.stderr
    )
}

// ----- the case of the entry -----

/// `fn years() -> Range` was Z0101, "no type is called `Range`". It gives the six years.
#[test]
fn a_function_gives_a_range() {
    let years = "/// The years of the study.\nfn years() -> Range {\n    2015..2020\n}\n";
    assert_eq!(
        prints(&format!("{years}years()\n")),
        "[2015, 2016, 2017, 2018, 2019, 2020]\n"
    );
    assert_eq!(
        prints(&format!(
            "{years}type_of(years())\nlen(years())\nreduce(years(), fn(a, y) a + y, 0)\n"
        )),
        "Range\n6\n12105\n"
    );
    assert_eq!(
        prints(&format!(
            "{years}for y in years() {{\n    if y > 2016 {{ break }}\n    print(y)\n}}\n"
        )),
        "2015\n2016\n"
    );
}

/// `type_of(2..5)` printed `List<Int>`.
#[test]
fn a_range_has_its_own_type() {
    assert_eq!(prints("type_of(2..5)\n"), "Range\n");
    assert_eq!(
        prints(
            "let r = 2..5\ntype_of(r)\nr.is(Range)\nr.is(List)\n(2..5).is(Range)\n[2, 3].is(Range)\n"
        ),
        "Range\ntrue\nfalse\ntrue\nfalse\n"
    );
    // A parameter and a result declared `Range` hold one.
    assert_eq!(
        prints(
            "/// The range given.\nfn same(r: Range) -> Range {\n    r\n}\ntype_of(same(2..5))\n/// The type inside.\nfn inside(r: Range) -> Str {\n    type_of(r).to(Str)\n}\ninside(1..3)\n"
        ),
        "Range\nRange\n"
    );
    // A range returned early is a range too.
    assert_eq!(
        prints(
            "/// Early or late.\nfn pick(early: Bool) -> Range {\n    if early { return 1..2 }\n    3..4000000000000\n}\ntype_of(pick(true))\npick(true)\nlen(pick(false))\n"
        ),
        "Range\n[1, 2]\n3999999999998\n"
    );
    // Both branches a range: the `if` gives a range, and so does a `case`.
    assert_eq!(
        prints(
            "let wide = true\nlet r = if wide { 1..10 } else { 1..5 }\ntype_of(r)\nlen(r)\nlet s = case { wide => 1..3, _ => 1..2 }\ntype_of(s)\n"
        ),
        "Range\n10\nRange\n"
    );
    // A range and a list join to the list.
    assert_eq!(
        prints(
            "let wide = false\nlet r = if wide { 1..3 } else { [7, 8] }\ntype_of(r)\nr\nlet s = if !wide { 1..3 } else { [7, 8] }\ntype_of(s)\ns\n"
        ),
        "List<Int>\n[7, 8]\nList<Int>\n[1, 2, 3]\n"
    );
}

// ----- a long range costs nothing until it is used -----

/// Four million million items: listed, they would need some 700 terabytes. Each of these lines
/// was beyond any machine, and `len(1..20000000)` alone peaked at 3.5 GB.
#[test]
fn a_long_range_is_never_listed() {
    assert_eq!(prints("len(1..4000000000000)\n"), "4000000000000\n");
    assert_eq!(
        prints(
            "let r = 1..4000000000000\nlen(r)\nr[1]\nr[123456789012]\nr[4000000000000]\ntype_of(r)\n"
        ),
        "4000000000000\n1\n123456789012\n4000000000000\nRange\n"
    );
    assert_eq!(
        prints("let r = -5..4000000000000\nr[3]\nr[2..4]\n"),
        "-3\n[-4, -3, -2]\n"
    );
    assert_eq!(
        prints("let r = 1..4000000000000\nfor i in r {\n    if i > 3 { break }\n    print(i)\n}\n"),
        "1\n2\n3\n"
    );
    assert_eq!(
        prints(
            "/// How many.\nfn how_many(r: Range) -> Int {\n    len(r)\n}\n/// A long one.\nfn long() -> Range {\n    1..4000000000000\n}\nhow_many(long())\n"
        ),
        "4000000000000\n"
    );
    assert_eq!(
        prints("let r = if true { 1..4000000000000 } else { 1..2 }\nlen(r)\n"),
        "4000000000000\n"
    );
}

/// A run from the command line keeps what each statement gave, for its record. A range under a
/// name is kept as its two ends: this script peaked at 4 GB while the record listed it.
#[test]
fn the_record_of_a_run_holds_a_range_as_its_ends() {
    let written =
        zeff_engine::result_schema::write(&zeff_core::value::Value::Range(1, 4_000_000_000_000))
            .unwrap();
    assert!(written.tables.is_empty());
    assert!(written.description.len() < 200, "{}", written.description);
    let back = zeff_engine::result_schema::read(&written.description, &written.tables).unwrap();
    assert_eq!(back, zeff_core::value::Value::Range(1, 4_000_000_000_000));
    // A description from elsewhere whose range no Int counts is refused.
    let endless = written
        .description
        .replace("4000000000000", "9223372036854775807")
        .replace("\"from\": 1", "\"from\": -9223372036854775807")
        .replace("\"from\":1", "\"from\":-9223372036854775807");
    assert!(
        zeff_engine::result_schema::read(&endless, &[]).is_err(),
        "{endless}"
    );
}

/// An empty range, written with its ends the wrong way round, has no item.
#[test]
fn an_empty_range() {
    assert_eq!(
        prints(
            "let r = 5..2\nlen(r)\ntype_of(r)\nlen([for i in r { i }])\nfor i in r {\n    print(i)\n}\nlen(to(r, List))\n"
        ),
        "0\nRange\n0\n0\n"
    );
    assert_eq!(prints("len(3..3)\n(3..3)[1]\n"), "1\n3\n");
}

// ----- the list of its items wherever a list is expected -----

/// Each line gives what it gave when a range was a list.
#[test]
fn a_range_is_a_list_wherever_a_list_is_expected() {
    let r = "let r = 2..5\n";
    let l = "let r = [2, 3, 4, 5]\n";
    for line in [
        "r",
        "first(r)",
        "last(r)",
        "is_in(3, r)",
        "map(r, fn(i) i * 2)",
        "filter(r, fn(i) i > 3)",
        "reduce(r, fn(a, i) a + i, 0)",
        "[for i in r { i * i }]",
        "frame(x = r)",
        "unique(r)",
        "to(r, List)",
        "type_of(to(r, List))",
        "type_of([r, r])",
        "[r, r]",
        "type_of({a: r}.a)",
        "{a: r}.a",
        "r == [2, 3, 4, 5]",
        "r == r",
        "r[2]",
        "r[2..3]",
        "r[4..2]",
        "type_of(r[2..3])",
        "type_of(r[1])",
        "print(r)",
        "print(\"items\", r)",
        "join(map(r, fn(i) i.to(Str)), \"-\")",
        "let t = timer(r)\nlen(t)",
        "let got = attempt(r)\ngot",
        "[\"k\" => r][\"k\"]",
        "r + 1",
        "len(r) + r[1]",
        "dataset(sleep).head(5).where(is_in(row_number(), r))",
        "dataset(sleep).add(k = is_in(row_number(), 2..5)).head(3)",
    ] {
        assert_eq!(
            said(&format!("{r}{line}\n")),
            said(&format!("{l}{line}\n")),
            "{line}"
        );
    }
    // A written range, not bound.
    assert_eq!(
        prints("first(2..5)\n(2..5)[2]\n2..5\n"),
        "2\n3\n[2, 3, 4, 5]\n"
    );
}

/// A range given where a project function declares a list, or given back where it declares
/// one, is that list, and a list of Floats where `List<Float>` is declared.
#[test]
fn a_range_at_a_function_that_declares_a_list() {
    assert_eq!(
        prints(
            "/// The sum.\nfn total(xs: List<Int>) -> Int {\n    reduce(xs, fn(a, i) a + i, 0)\n}\n/// The type.\nfn kind(xs: List<Int>) -> Str {\n    type_of(xs).to(Str)\n}\n/// Any list.\nfn of_any(xs: List) -> Str {\n    type_of(xs).to(Str)\n}\ntotal(2..5)\nkind(2..5)\nof_any(2..5)\nlet r = 2..5\ntotal(r)\nkind(r)\n"
        ),
        "14\nList<Int>\nList<Int>\n14\nList<Int>\n"
    );
    assert_eq!(
        prints(
            "/// A list of the years.\nfn years() -> List<Int> {\n    2015..2017\n}\n/// Early or late.\nfn pick(early: Bool) -> List<Int> {\n    if early { return 1..2 }\n    3..4\n}\ntype_of(years())\nyears()\ntype_of(pick(true))\npick(false)\n"
        ),
        "List<Int>\n[2015, 2016, 2017]\nList<Int>\n[3, 4]\n"
    );
    assert_eq!(
        prints(
            "/// The type of an item.\nfn kind(xs: List<Float>) -> Str {\n    type_of(xs[1]).to(Str)\n}\n/// Floats.\nfn floats() -> List<Float> {\n    1..3\n}\nkind(2..5)\ntype_of(floats())\n"
        ),
        "Float\nList<Float>\n"
    );
    // A function value that takes a range.
    assert_eq!(
        prints(
            "/// How many.\nfn how_many(r: Range) -> Int {\n    len(r)\n}\n/// Applies it.\nfn apply(f: Fn(Range) -> Int, r: Range) -> Int {\n    f(r)\n}\napply(how_many, 1..4000000000000)\n"
        ),
        "4000000000000\n"
    );
}

// ----- what is refused -----

#[test]
fn every_message_of_a_range() {
    let mut all = String::new();
    for script in [
        // A list where a range is declared.
        "/// How many.\nfn how_many(r: Range) -> Int {\n    len(r)\n}\nhow_many([1, 2, 3])\n",
        "/// The years.\nfn years() -> Range {\n    [2015, 2016]\n}\nyears()\n",
        // A position outside a range, as outside the list.
        "let r = 2..5\nr[9]\n",
        "let r = 2..5\nr[0]\n",
        "let r = 2..5\nr[2..9]\n",
        "let r = 5..2\nr[1]\n",
        // An end that is missing.
        "let r = 2..to(NA, Int)\nlen(r)\n",
        // A range with more items than an Int counts.
        "let r = -9223372036854775807..9223372036854775807\nlen(r)\n",
        // `Range` is not a type of items, of a field or of a mapping's values.
        "/// Ranges.\nfn both(rs: List<Range>) -> Int {\n    len(rs)\n}\nboth([1..2])\n",
        "/// A field.\nfn field(r: {years: Range}) -> Int {\n    len(r.years)\n}\nfield({years: 1..2})\n",
        "/// Values.\nfn values() -> Mapping<Str, Range> {\n    [\"a\" => 1..2]\n}\nvalues()\n",
        // A range where a number is declared.
        "/// Twice.\nfn twice(x: Int) -> Int {\n    2 * x\n}\ntwice(1..3)\n",
        // A range beside a number in an `if`.
        "let k = if true { 1..3 } else { 4 }\nk\n",
        // No arithmetic on a range, as none on a list.
        "let r = 2..5\nr + 1\n",
    ] {
        all.push_str(&format!("==== {script}{}\n", said(script)));
    }
    insta::assert_snapshot!("every_message", all);
}

/// A position outside a range is refused in the words used for the list of its items.
#[test]
fn a_position_outside_a_range_reads_as_outside_the_list() {
    for line in ["r[9]", "r[0]", "r[2..9]", "r[0..2]", "r[-1]"] {
        assert_eq!(
            said(&format!("let r = 2..5\n{line}\n")),
            said(&format!("let r = [2, 3, 4, 5]\n{line}\n")),
            "{line}"
        );
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(30)))]

    /// A range and the list of its items give the same wherever a list is used, for any two
    /// ends: every line below prints and says the same of `a..b` as of `to(a..b, List)`.
    #[test]
    fn a_range_and_the_list_of_its_items_give_the_same(
        a in -6i64..7,
        width in -2i64..9,
        i in -1i64..11,
        j in -1i64..11,
    ) {
        let b = a + width;
        let body = format!(
            "len(r)\nr\nlast(r)\nr[{i}..{j}]\n[for k in r {{ k * 2 }}]\nmap(r, fn(k) k - 1)\nr == to({a}..{b}, List)\nis_in({i}, r)\nfor k in r {{\n    if k > {j} {{ break }}\n    print(k)\n}}\n/// The sum.\nfn total(xs: List<Int>) -> Int {{\n    reduce(xs, fn(a, k) a + k, 0)\n}}\ntotal(r)\nr[{i}]\n"
        );
        let range = run(&format!("let r = {a}..{b}\n{body}"));
        let list = run(&format!("let r = to({a}..{b}, List)\n{body}"));
        prop_assert_eq!(range.exit_code, list.exit_code);
        prop_assert_eq!(&range.output.stdout, &list.output.stdout);
        prop_assert_eq!(&range.output.stderr, &list.output.stderr);
    }
}
