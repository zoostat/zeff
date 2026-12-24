//! Project functions: what a signature may name, and a body that could not be read (release
//! 0.11.0, step 42a; open decisions #343, #345 and #348; Language Reference, sections 3.7, 4
//! and 5.3). Each test begins from the case its entry wrote, with what the engines said then.

use std::path::Path;
use zeff_engine::VERSION;
use zeff_engine::fs::MemoryFileSystem;
use zeff_engine::project::Project;
use zeff_engine::run::check_in_project;
use zeff_testkit::run;

/// The code of every message the check of a script gives, in the order of the text.
fn codes(script: &str) -> Vec<String> {
    let fs = MemoryFileSystem::new();
    fs.add_file(
        "/p/zeff.toml",
        format!("[project]\nname = \"p\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\n"),
    );
    let project = Project::open(&fs, Path::new("/p")).unwrap();
    let registry = zeff_engine::registry::registry().unwrap();
    check_in_project(&fs, &project, "scripts/main.zeff", script, registry)
        .checked
        .diagnostics
        .iter()
        .map(|d| d.code.clone())
        .collect()
}

/// A script, its exit code, and what it printed and said.
fn said(script: &str) -> String {
    let outcome = run(script);
    format!(
        "{script}---- exit code {}\n{}{}",
        outcome.exit_code, outcome.output.stdout, outcome.output.stderr
    )
}

fn all(scripts: &[&str]) -> String {
    scripts
        .iter()
        .map(|script| said(script))
        .collect::<Vec<_>>()
        .join("\n====\n")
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

// ----- #343: an error of reading a body comes before any check of its type -----

const IS_EVEN: &str = "/// True for an even whole number.\nfn is_even(i: Int) -> Bool {\n    i % 2 == 0\n}\nis_even(4)\n";

/// The case of the entry. The body was read as `i`, an Int, and the check of the result type
/// (Z0225, "its body gives an Int") was the first message and the only one a run showed; `%`
/// was never named. Now the error of reading is the only message.
#[test]
fn an_error_of_reading_a_body_is_reported_and_its_type_is_not_checked() {
    assert_eq!(codes(IS_EVEN), ["Z0315"]);
    // With the result type the truncated body happens to have, as before.
    assert_eq!(codes(&IS_EVEN.replace("-> Bool", "-> Int")), ["Z0315"]);
    // The other errors of reading: a quote of another language, a lone bar, a bracket left
    // open, each inside a body whose type as read would be wrong.
    for body in [
        "let j = i 'x'\n    j",
        "if i > 2 { 1 } else { i | 2 }",
        "let s = [i, 2\n    \"text\"",
    ] {
        let script = format!("/// Fixture.\nfn f(i: Int) -> Bool {{\n    {body}\n}}\nf(4)\n");
        let found = codes(&script);
        assert!(
            !found.is_empty() && found.iter().all(|c| c.starts_with("Z03")),
            "{script}: {found:?}"
        );
    }
    // Nothing else found in such a body is reported: what follows the error was never read,
    // so `s`, a Bool as written, would be an Int as read and the `if` refused.
    let later = "/// Fixture.\nfn f(n: Int) -> Int {\n    let s = n % 2 == 0\n    if s { 1 } else { 2 }\n}\nf(3)\n";
    assert_eq!(codes(later), ["Z0315"]);
    // A default is part of the definition's reading too.
    assert_eq!(
        codes("/// Fixture.\nfn f(n: Int, m: Bool = n % 2) -> Int {\n    n\n}\nf(3)\n")
            .first()
            .map(String::as_str),
        Some("Z0315")
    );
}

/// The rule reaches no further than the definition that could not be read: another function of
/// the same file is checked as ever, and so is a body that was read whole.
#[test]
fn a_body_read_whole_is_checked_as_before() {
    let two = "/// Fixture.\nfn a(n: Int) -> Bool {\n    n % 2 == 0\n}\n/// Fixture.\nfn b(n: Int) -> Str { n }\na(3)\n";
    assert_eq!(codes(two), ["Z0315", "Z0225"]);
    assert_eq!(
        codes("/// Fixture.\nfn b(n: Int) -> Str { n }\nb(3)\n"),
        ["Z0225"]
    );
    // And the function that could not be read is still known by its signature, so a call of
    // it is checked: a wrong argument is found, and no "no function is called".
    let called = "/// Fixture.\nfn a(n: Int) -> Bool {\n    n % 2 == 0\n}\na(\"three\")\n";
    assert_eq!(codes(called), ["Z0315", "Z0401"]);
}

#[test]
fn the_messages_of_a_body_that_could_not_be_read() {
    insta::assert_snapshot!(
        "body_not_read",
        all(&[
            IS_EVEN,
            "/// True for an even whole number.\nfn is_even(i: Int) -> Bool {\n    mod(i, 2) == 0\n}\nis_even(4)\nis_even(7)\n",
        ])
    );
}

// ----- #345: `Column<Category>` in a signature -----

const LEVELS_OF: &str = "/// The category column of a frame.\nfn levels_of(d: Frame) -> Column<Category> {\n    d[\"k\"]\n}\n";

/// The case of the entry, which was refused with Z0101, "no type is called `Category`", though
/// `type_of` prints `Column<Category>`: the type is a result's and a parameter's.
#[test]
fn a_category_column_is_a_results_type_and_a_parameters() {
    let data = "let d = frame(c = [\"b\", \"a\", \"b\"]).add(k = category(c))\n";
    assert_eq!(
        prints(&format!("{LEVELS_OF}{data}type_of(d.levels_of())\n")),
        "Column<Category>\n"
    );
    assert_eq!(
        prints(&format!("{LEVELS_OF}{data}d.levels_of()\n")),
        prints(&format!("{data}d[\"k\"]\n"))
    );
    // As a parameter's type, and the column used as any category column is: its labels as
    // text, and what it gives handed on to another function that takes one.
    let shout = "/// Its labels in capitals.\nfn shout(k: Column<Category>) -> Column<Str> {\n    upper(k)\n}\n/// The same column.\nfn same(k: Column<Category>) -> Column<Category> {\n    k\n}\n";
    assert_eq!(
        prints(&format!(
            "{LEVELS_OF}{shout}{data}shout(same(d.levels_of()))\n"
        )),
        prints(&format!("{data}upper(d[\"k\"])\n"))
    );
    assert_eq!(
        prints(&format!("{shout}{data}type_of(same(d[\"k\"]))\n")),
        "Column<Category>\n"
    );
    // A column of a type the checker knows is not a category column.
    assert_eq!(
        codes(&format!("{shout}shout(to([1.5, 2.5], Float))\n")),
        ["Z0401"]
    );
    assert_eq!(
        codes("/// Fixture.\nfn f(d: Frame) -> Column<Category> {\n    [1.0]\n}\n"),
        ["Z0225"]
    );
    // `Category` is the type of a column's values and of nothing else.
    for signature in [
        "x: Category",
        "x: List<Category>",
        "x: Mapping<Str, Category>",
    ] {
        assert_eq!(
            codes(&format!(
                "/// Fixture.\nfn f({signature}) -> Int {{\n    1\n}}\n"
            )),
            ["Z0101"],
            "{signature}"
        );
    }
}

// ----- #348: what a signature may name -----

const PICK: &str = "/// The kind of standard error wanted.\nfn pick(robust_wanted: Bool) -> classical | robust {\n    if robust_wanted { robust } else { classical }\n}\n";

/// Question 1. A list of words is a result's type: the call is passed straight to a parameter,
/// which checks the word against its own list. Bound with `let`, the word was accepted and
/// could then not be used ("`k` is not one of the allowed words", with no help): the `let` is
/// now the error.
#[test]
fn a_function_gives_a_word_to_the_parameter_that_takes_it() {
    let sleep = "let s = dataset(sleep)\n";
    // The call in place of the word is the fit with the word written.
    for (wanted, word) in [("true", "robust"), ("false", "classical")] {
        assert_eq!(
            prints(&format!(
                "{PICK}{sleep}s.reg(extra ~ id, se: pick({wanted})).std_errors()\n"
            )),
            prints(&format!(
                "{sleep}s.reg(extra ~ id, se: {word}).std_errors()\n"
            )),
        );
    }
    // In a record's field, where a word may stand (section 3.7), and spread into the call.
    assert_eq!(
        prints(&format!(
            "{PICK}{sleep}let r = {{se: pick(true)}}\ns.reg(extra ~ id, ..r).std_errors()\n"
        )),
        prints(&format!(
            "{sleep}s.reg(extra ~ id, se: robust).std_errors()\n"
        )),
    );
    // The receiving parameter checks the word: a function that may give a word the parameter
    // does not take is refused when the script is checked.
    let other = PICK
        .replace("classical | robust", "pearson | spearman")
        .replace("{ robust }", "{ pearson }")
        .replace("{ classical }", "{ spearman }");
    assert_eq!(
        codes(&format!(
            "{other}{sleep}s.reg(extra ~ id, se: pick(true))\n"
        )),
        ["Z0401"]
    );
    // Bound, the word is refused at the `let`, in a script and in a function's body.
    assert_eq!(codes(&format!("{PICK}let k = pick(true)\n")), ["Z0206"]);
    assert_eq!(
        codes(&format!(
            "{PICK}/// Fixture.\nfn again() -> classical | robust {{\n    let k = pick(true)\n    pick(false)\n}}\n"
        )),
        ["Z0206"]
    );
}

/// Question 2. A type name is a value that is bound, passed and given back, and used where a
/// type is taken.
#[test]
fn a_type_name_is_bound_passed_and_given_back() {
    let target = "/// The type wanted.\nfn target(whole: Bool) -> Type {\n    if whole { Int } else { Float }\n}\n";
    assert_eq!(
        prints(&format!(
            "{target}let k = Float\ntype_of(k)\ntype_of(\"3\".to(k))\ntype_of(\"3\".to(target(true)))\ntype_of(\"3\".to(target(false)))\n\"3\".to(target(true)).is(target(true))\n"
        )),
        "Type\nFloat\nInt\nFloat\ntrue\n"
    );
}

/// Question 3. `List` and `Column` written alone take any items: an item's type is then not
/// known until the script runs, as a field of `Record` alone is not, and a result written so
/// has the items its body gives. An item of a `List` was typed "an Any" and refused wherever
/// a type was asked of it.
#[test]
fn a_list_and_a_column_written_alone_take_any_items() {
    let count = "/// How many.\nfn count(x: List) -> Int {\n    len(x)\n}\n";
    assert_eq!(
        prints(&format!(
            "{count}count([\"a\", \"b\", \"c\"])\ncount([1.5])\ncount([[1], [2, 3]])\n"
        )),
        "3\n1\n2\n"
    );
    let two = "/// Two numbers.\nfn two() -> List {\n    [1.0, 2.0]\n}\n/// Two words.\nfn words() -> List {\n    [\"a\", \"b\"]\n}\n";
    assert_eq!(
        prints(&format!("{two}type_of(two())\ntype_of(words())\n")),
        "List<Float>\nList<Str>\n"
    );
    let col = "/// The same column.\nfn col(x: Column) -> Column {\n    x\n}\n";
    assert_eq!(
        prints(&format!(
            "{col}let d = frame(a = [1, 2], b = [\"x\", \"y\"])\ntype_of(col(d[\"a\"]))\ntype_of(col(d[\"b\"]))\n"
        )),
        "Column<Int>\nColumn<Str>\n"
    );
    // An item read from a list of any items goes where a type is asked: by index, in a loop,
    // and through `first`.
    let uses = "/// Text in capitals.\nfn loud(x: Str) -> Str {\n    upper(x)\n}\n/// By index.\nfn by_index(r: List) -> Str {\n    loud(r[1])\n}\n/// In a loop.\nfn in_turn(r: List) -> List {\n    [for x in r { loud(x) }]\n}\n/// The first.\nfn head_of(r: List) -> Str {\n    loud(first(r))\n}\n";
    assert_eq!(
        prints(&format!(
            "{uses}by_index([\"a\"])\nin_turn([\"a\", \"b\"])\nhead_of([\"z\"])\n"
        )),
        "A\nA\nB\nZ\n"
    );
    // A named function is given to `map` over a list of any items: it was refused, "`Fn(?) ->
    // ?` is needed here".
    assert_eq!(
        prints(&format!(
            "{uses}/// Each in capitals.\nfn all_loud(r: List) -> List {{\n    map(r, loud)\n}}\nall_loud([\"a\", \"b\"])\n"
        )),
        "A\nB\n"
    );
    // Not a list at all is still refused.
    assert_eq!(codes(&format!("{count}count(3)\n")), ["Z0401"]);
}

/// Question 4. A named function is given back by a function; a function literal is not, since
/// a literal stands only where a parameter takes a function. A literal as a body's value was
/// answered "its body ends without a value" (Z0225), then that `fn` is only allowed at the top
/// level, and one after `return` was accepted.
#[test]
fn a_named_function_is_given_back_and_a_literal_is_not() {
    let chosen = "/// A square.\nfn square(x: Float) -> Float {\n    x * x\n}\n/// A cube.\nfn cube(x: Float) -> Float {\n    x * x * x\n}\n/// One of the two.\nfn chosen(third: Bool) -> Fn(Float) -> Float {\n    if third { cube } else { square }\n}\n";
    assert_eq!(
        prints(&format!(
            "{chosen}map([1.0, 2.0, 3.0], chosen(false))\nmap([1.0, 2.0, 3.0], chosen(true))\n"
        )),
        "1\n4\n9\n1\n8\n27\n"
    );
    for body in [
        "fn(x) x + n",
        "return fn(x) x + n",
        "if n > 0 { fn(x) x + n } else { fn(x) x - n }",
        "let k = 1.0\n    fn(x) x + n + k",
        "if n > 0 { return fn(x) x + n }\n    square",
        "case { n > 0 => fn(x) x + n, _ => square }",
        "(fn(x) x + n)",
    ] {
        let script = format!(
            "/// A square.\nfn square(x: Float) -> Float {{\n    x * x\n}}\n/// Adds n.\nfn adder(n: Float) -> Fn(Float) -> Float {{\n    {body}\n}}\n"
        );
        let found = codes(&script);
        assert!(
            !found.is_empty() && found.iter().all(|c| c == "Z0205"),
            "{script}: {found:?}"
        );
    }
    // Where a parameter takes a function a literal stands as ever, inside a body too, and
    // inside the value a function gives back.
    assert_eq!(
        prints(
            "/// Each plus n.\nfn plus(xs: List<Float>, n: Float) -> List<Float> {\n    map(xs, fn(x) x + n)\n}\nplus([1.0, 2.0], 0.5)\n"
        ),
        "1.5\n2.5\n"
    );
    // A literal as a statement, in a script or a body, is the same error and no longer one of
    // reading (`fn` "only at the top level", "expected a name").
    assert_eq!(codes("fn(x) x + 1\n"), ["Z0205"]);
    assert_eq!(codes("let f = fn(x) x + 1\n"), ["Z0205"]);
}

/// Question 5. `Failed` is no parameter's type and no result's: no body can give one, since
/// `attempt(e)` has the type of `e`. It was accepted as both.
#[test]
fn failed_is_not_a_type_of_a_signature() {
    for signature in [
        "fn f(d: Frame) -> Failed",
        "fn f(d: Failed) -> Int",
        "fn f(d: List<Failed>) -> Int",
    ] {
        let script = format!("/// Fixture.\n{signature} {{\n    1\n}}\n");
        assert_eq!(
            codes(&script).first().map(String::as_str),
            Some("Z0101"),
            "{script}"
        );
    }
    // What the help says to write instead runs: the list has the type of what was attempted,
    // and an item is tested with `is(Failed)`.
    assert_eq!(
        prints(
            "/// One that fails and one that does not.\nfn both() -> List<Int> {\n    [attempt(error(\"no\")), attempt(2)]\n}\nmap(both(), fn(x) x.is(Failed))\n"
        ),
        "true\nfalse\n"
    );
}

#[test]
fn every_message_of_what_a_signature_names() {
    let sleep = "let s = dataset(sleep)\n";
    insta::assert_snapshot!(
        "signature_names",
        all(&[
            // #345
            &format!("{LEVELS_OF}frame(c = [\"b\", \"a\"]).add(k = category(c)).levels_of()\n"),
            "/// Fixture.\nfn f(x: Category) -> Int {\n    1\n}\n",
            "/// Fixture.\nfn f(d: Frame) -> Column<Category> {\n    d[\"c\"].to(Str).to(List)\n}\n",
            "/// Fixture.\nfn f(x: Colum<Float>) -> Int {\n    1\n}\n",
            "/// Fixture.\nfn f(x: Sequence) -> Int {\n    1\n}\n",
            // #348, question 1
            &format!(
                "{PICK}{sleep}report([s.reg(extra ~ id, se: pick(true)), s.reg(extra ~ id, se: pick(false))])\n"
            ),
            &format!("{PICK}{sleep}let k = pick(true)\ns.reg(extra ~ id, se: k)\n"),
            // question 4
            "/// Adds n.\nfn adder(n: Float) -> Fn(Float) -> Float {\n    fn(x) x + n\n}\n",
            "let f = fn(x) x + 1\n",
            // question 5
            "/// A fit, or its failure.\nfn fit_or_fail(d: Frame) -> Failed {\n    attempt(d.glm(y ~ x, family: binomial))\n}\n",
        ])
    );
}
