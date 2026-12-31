//! A value the checker could not type, at a project function's boundary (release 0.12.0,
//! step 5b; open decision #439; Language Reference, section 5.3, "Types"). The checker holds an
//! argument to the declared type of its parameter wherever it knows the argument's type. A
//! column read by name from a frame whose variables are not known before the run, a field of a
//! `Record` written alone and an item of a `List` written alone it does not know, and nothing
//! held them when the script ran: a function declared to take a `Column<Float>` gave back a
//! column of text, and a body stopped at its first operator with a message that pointed into
//! it. The first three tests are the cases of the entry, written before the change.

use zeff_testkit::{run, run_with};

/// What a script prints, with no message at all.
fn prints(script: &str) -> String {
    let outcome = run(script);
    assert_eq!(outcome.exit_code, 0, "{script}:\n{}", outcome.output.stderr);
    assert_eq!(outcome.output.stderr, "", "{script}: no message expected");
    zeff_testkit::spread_text(&outcome.output.stdout)
}

/// What a script says when it stops: its messages, and nothing printed after the fault.
fn stops(script: &str) -> String {
    let outcome = run(script);
    assert_ne!(outcome.exit_code, 0, "{script}:\n{}", outcome.output.stdout);
    outcome.output.stderr
}

const SHOUT: &str = "/// Its labels in capitals.\nfn shout(k: Column<Category>) -> Column<Str> {\n    upper(k)\n}\n";

const SAME: &str =
    "/// The column itself.\nfn same(x: Column<Float>) -> Column<Float> {\n    x\n}\n";

const TWICE: &str = "/// Twice a number.\nfn twice(x: Float) -> Float {\n    x * 2\n}\n";

// ----- the cases of the entry -----

/// `shout(frame(c = ["b", "a"])["c"])` printed `B` and `A`, though the column is text and no
/// category.
#[test]
fn a_column_of_text_is_no_column_of_categories() {
    let said = stops(&format!("{SHOUT}shout(frame(c = [\"b\", \"a\"])[\"c\"])\n"));
    insta::assert_snapshot!("a_column_of_text_for_a_category", said);
    assert!(said.contains(
        "error[Z0401]: `k` of `shout` must be a Column<Category>, but this is a Column<Str>"
    ));
    assert!(said.contains("--> scripts/main.zeff:5:7"), "{said}");
    // A category column is taken, as before.
    assert_eq!(
        prints(&format!(
            "{SHOUT}shout(frame(c = category([\"b\", \"a\"]))[\"c\"]).first()\n"
        )),
        "B\n"
    );
}

/// `fn f(x: Column<Float>) -> Column<Float> { x }` given a column of text gave it back,
/// declared a `Column<Float>` and printed `Column<Str>`.
#[test]
fn a_column_of_text_is_no_column_of_floats() {
    let said = stops(&format!(
        "{SAME}type_of(same(frame(c = [\"b\", \"a\"])[\"c\"]))\n"
    ));
    assert!(
        said.contains(
            "error[Z0401]: `x` of `same` must be a Column<Float>, but this is a Column<Str>"
        ),
        "{said}"
    );
    // A column of Ints is one of Floats where that is declared, and becomes it (#347).
    assert_eq!(
        prints(&format!("{SAME}type_of(same(frame(c = [1, 2])[\"c\"]))\n")),
        "Column<Float>\n"
    );
}

/// A field of a `Record` written alone handed text to a function of a Float, and the script
/// stopped inside that function, at `*`, with the call shown in the lines below the message.
/// It stops at the call, and the function that made the call is named below.
#[test]
fn a_field_of_a_record_is_held_where_it_is_handed_on() {
    let script = format!(
        "{TWICE}/// Twice a field.\nfn of_field(r: Record) -> Float {{\n    twice(r.a)\n}}\nof_field({{ a: \"text\" }})\n"
    );
    let said = stops(&script);
    insta::assert_snapshot!("a_field_of_text_for_a_float", said);
    assert!(said.contains("error[Z0401]: `x` of `twice` must be a Float, but this is a Str"));
    assert!(said.contains("--> scripts/main.zeff:7:11"), "{said}");
    assert!(said.contains("= in: `of_field(r: Record)`, called at scripts/main.zeff:9:1"));
    assert!(!said.contains("Z0215"), "{said}");
    // The same call with a number runs, an Int as a Float.
    assert_eq!(prints(&script.replace("\"text\"", "3")), "6\n");
}

// ----- where a function is entered -----

/// Each kind of declared type refuses a value of another kind that the checker could not
/// type, and names the parameter, the declared type and what was given.
#[test]
fn each_declared_type_refuses_a_value_of_another_kind() {
    // The value arrives as a field of a record of no declared type, so only the run knows it.
    for (declared, given, said) in [
        ("Float", "\"a\"", "must be a Float, but this is a Str"),
        ("Float", "true", "must be a Float, but this is a Bool"),
        ("Int", "2.5", "must be an Int, but this is a Float"),
        ("Str", "3", "must be a Str, but this is an Int"),
        ("Bool", "1", "must be a Bool, but this is an Int"),
        (
            "Date",
            "\"2020-01-01\"",
            "must be a Date, but this is a Str",
        ),
        ("Frame", "3", "must be a Frame, but this is an Int"),
        (
            "Formula",
            "\"y ~ x\"",
            "must be a Formula, but this is a Str",
        ),
        (
            "List<Float>",
            "[\"a\", \"b\"]",
            "must be a List<Float>, but this is a List<Str>",
        ),
        (
            "List<Int>",
            "[1, 2.5]",
            "must be a List<Int>, but this is a List<Float>",
        ),
        ("List", "3", "must be a List, but this is an Int"),
        (
            "List<List<Int>>",
            "[[1], [2.5]]",
            "must be a List<List<Int>>, but this is a List<List<Float>>",
        ),
        ("Record", "3", "must be a Record, but this is an Int"),
        ("Column", "3", "must be a Column, but this is an Int"),
        (
            "Range",
            "[1, 2]",
            "must be a Range, but this is a List<Int>",
        ),
        ("RegFit", "3", "must be a RegFit, but this is an Int"),
        (
            "Mapping<Str, Int>",
            "[\"a\" => \"b\"]",
            "must be a Mapping<Str, Int>, but this is a Mapping<Str, Str>",
        ),
        ("Fn(Float) -> Float", "3", "but this is an Int"),
    ] {
        let script = format!(
            "/// What it is given.\nfn takes(x: {declared}) -> Str {{\n    \"taken\"\n}}\n/// A record of one field.\nfn holder() -> Record {{\n    {{ a: {given} }}\n}}\ntakes(holder().a)\n"
        );
        let found = stops(&script);
        assert!(
            found.contains("error[Z0401]: `x` of `takes` ") && found.contains(said),
            "{declared} given {given}:\n{found}"
        );
        assert!(found.contains("--> scripts/main.zeff:9:7"), "{found}");
    }
}

/// What the declared type names is taken, when only the run knows the value: an Int where a
/// Float is declared, `NA` anywhere, a column of Ints for one of Floats, any items for `List`
/// alone, a record with the fields named, a range where a list of Ints is declared.
#[test]
fn what_the_declared_type_names_is_taken() {
    for (declared, given, body, printed) in [
        ("Float", "3", "type_of(x).to(Str)", "Float"),
        ("Float", "NA", "type_of(x).to(Str)", "NA"),
        ("Int", "3", "type_of(x).to(Str)", "Int"),
        ("Str", "NA", "type_of(x).to(Str)", "NA"),
        ("List<Float>", "[1, 2]", "type_of(x).to(Str)", "List<Float>"),
        ("List<Float>", "[1, NA]", "type_of(x[1]).to(Str)", "Float"),
        ("List", "[1, 2]", "len(x).to(Str)", "2"),
        ("List<Int>", "[NA, NA]", "len(x).to(Str)", "2"),
        (
            "List<List<Float>>",
            "[[1], [2.5]]",
            "type_of(x[1][1]).to(Str)",
            "Float",
        ),
        ("Record", "{ b: 1 }", "type_of(x.b).to(Str)", "Int"),
        (
            "{ b: Float, c: Str }",
            "{ c: \"t\", b: 1 }",
            "type_of(x.b).to(Str)",
            "Float",
        ),
        (
            "Mapping<Str, Float>",
            "[\"k\" => 1]",
            "type_of(x[\"k\"]).to(Str)",
            "Float",
        ),
        (
            "Column<Float>",
            "frame(v = [1, 2])[\"v\"]",
            "type_of(x).to(Str)",
            "Column<Float>",
        ),
        (
            "Column",
            "frame(v = [\"p\"])[\"v\"]",
            "type_of(x).to(Str)",
            "Column<Str>",
        ),
        (
            "Column<Str>",
            "frame(v = [\"p\"])[\"v\"]",
            "type_of(x).to(Str)",
            "Column<Str>",
        ),
        ("Frame", "frame(v = [1])", "type_of(x).to(Str)", "Frame"),
    ] {
        let script = format!(
            "/// What it is given.\nfn takes(x: {declared}) -> Str {{\n    {body}\n}}\n/// A record of one field.\nfn holder() -> Record {{\n    {{ a: {given} }}\n}}\ntakes(holder().a)\n"
        );
        assert_eq!(
            prints(&script),
            format!("{printed}\n"),
            "{declared} given {given}"
        );
    }
    // A range where a list of Ints is declared, and where a range is.
    assert_eq!(
        prints("/// Its length.\nfn count(xs: List<Int>) -> Int {\n    len(xs)\n}\ncount(2..5)\n"),
        "4\n"
    );
    assert_eq!(
        prints("/// Its length.\nfn count(xs: Range) -> Int {\n    len(xs)\n}\ncount(2..5)\n"),
        "4\n"
    );
}

/// A record declared with its fields is held field by field: one missing, one more, or one of
/// another type is refused.
#[test]
fn a_record_is_held_by_its_fields() {
    for (given, said) in [
        ("{ b: \"t\", c: \"u\" }", "but this is a Record"),
        ("{ b: 1 }", "but this is a Record"),
        ("{ b: 1, c: \"u\", d: 2 }", "but this is a Record"),
    ] {
        let script = format!(
            "/// What it is given.\nfn takes(x: {{ b: Float, c: Str }}) -> Str {{\n    \"taken\"\n}}\n/// A record of one field.\nfn holder() -> Record {{\n    {{ a: {given} }}\n}}\ntakes(holder().a)\n"
        );
        let found = stops(&script);
        assert!(
            found.contains("error[Z0401]: `x` of `takes` must be a ") && found.contains(said),
            "{given}:\n{found}"
        );
    }
}

/// A value kept by `attempt` travels where the value it stands for would, as before: `map`
/// and `filter` hand it to a test by `is`, and elsewhere it is refused as a failed value, not
/// as a value of another type.
#[test]
fn a_failed_value_is_met_by_its_own_message() {
    let script = format!("{TWICE}let f = attempt(error(\"no\"))\ntwice(f)\n");
    let said = stops(&script);
    assert!(said.contains("error[Z0220]"), "{said}");
    assert!(said.contains("--> scripts/main.zeff:6:7"), "{said}");
}

// ----- where a function is left -----

/// What the body gives is held to the declared result, at the call: Z0225, naming what was
/// declared and what was given.
#[test]
fn a_result_of_another_type_is_refused_at_the_call() {
    let function = "/// A field.\nfn first_of(r: Record) -> Float {\n    r.a\n}\n";
    assert_eq!(
        prints(&format!(
            "{function}first_of({{ a: 1 }})\ntype_of(first_of({{ a: 1 }}))\n"
        )),
        "1\nFloat\n"
    );
    let said = stops(&format!("{function}let v = first_of({{ a: \"text\" }})\n"));
    insta::assert_snapshot!("a_result_of_text_for_a_float", said);
    assert!(
        said.contains("error[Z0225]: `first_of` is declared to return a Float, but it gave a Str")
    );
    assert!(said.contains("--> scripts/main.zeff:5:9"), "{said}");

    for (declared, given, said) in [
        (
            "Column<Float>",
            "frame(c = [\"p\"])[\"c\"]",
            "a Column<Float>, but it gave a Column<Str>",
        ),
        (
            "List<Str>",
            "[1, 2]",
            "a List<Str>, but it gave a List<Int>",
        ),
        ("Int", "2.5", "an Int, but it gave a Float"),
        ("Frame", "3", "a Frame, but it gave an Int"),
        ("RegFit", "\"fit\"", "a RegFit, but it gave a Str"),
    ] {
        let script = format!(
            "/// A field.\nfn gives(r: Record) -> {declared} {{\n    r.a\n}}\n/// A record of one field.\nfn holder() -> Record {{\n    {{ a: {given} }}\n}}\ngives(holder())\n"
        );
        let found = stops(&script);
        assert!(
            found.contains("error[Z0225]: `gives` is declared to return ") && found.contains(said),
            "{declared} given {given}:\n{found}"
        );
        assert!(found.contains("--> scripts/main.zeff:9:1"), "{found}");
    }
    // `NA` is of every type, and a result of a kind is a `Result`.
    assert_eq!(
        prints("/// A field.\nfn gives(r: Record) -> Float {\n    r.a\n}\ngives({ a: NA })\n"),
        "NA\n"
    );
    assert_eq!(
        prints(
            "/// A fit among others.\nfn pick(fits: List) -> Result {\n    fits[1]\n}\ntype_of(pick([frame(y = [1, 2, 4], x = [1, 2, 3]).reg(y ~ x)]))\n"
        ),
        "RegFit\n"
    );
}

/// A function written where it is used declares nothing, and is held to nothing: its
/// parameter takes what the list holds.
#[test]
fn a_function_written_where_it_is_used_is_left_alone() {
    assert_eq!(
        prints(
            "let xs = [1, 2.5].map(fn(x) x * 2)\nxs\nlet r = { a: \"p\" }\n[1, 2].map(fn(i) r.a)\n"
        ),
        "2\n5\np\np\n"
    );
}

// ----- a function of a module -----

const MODULE: &str = "// The helpers of the test.\n//\n//\n/// Half a number.\n///\n/// Divides by two.\n///\n/// x: The number.\n/// returns: Half of it, a Float.\n///\n/// > half(3)\n/// 1.5\nfn half(x: Float) -> Float {\n    x / 2\n}\n";

/// A message about an argument of a module's function names the caller's line in the caller's
/// file. Before, the engine had entered the module's file when it read what was given, and a
/// column given where one value is declared (Z0218) was shown at the caller's position in the
/// module's text: a line of its `///` page.
#[test]
fn a_message_about_an_argument_of_a_modules_function_names_the_callers_line() {
    let holder = "use functions::clean\n/// A record of two fields.\nfn holder(f: Frame) -> Record {\n    { a: f[\"c\"], b: \"text\" }\n}\n/// A list of one value that failed.\nfn kept() -> List {\n    [attempt(error(\"no\"))]\n}\nlet f = frame(c = [1.5, 2.5])\n\n";
    for (given, code) in [
        ("holder(f).a", "Z0218"),
        ("holder(f).b", "Z0401"),
        ("kept()[1]", "Z0220"),
    ] {
        let outcome = run_with(
            &[("functions/clean.zeff", MODULE.as_bytes())],
            &format!("{holder}clean::half({given})\n"),
        );
        let said = outcome.output.stderr;
        assert_ne!(outcome.exit_code, 0, "{said}");
        assert!(said.contains(&format!("error[{code}]")), "{said}");
        assert!(
            said.contains("--> scripts/main.zeff:12:13"),
            "{given}:\n{said}"
        );
        assert!(
            said.contains(&format!("12 | clean::half({given})")),
            "{said}"
        );
        assert!(!said.contains("functions/clean.zeff"), "{said}");
    }
}
