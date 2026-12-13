//! Indentation as one types (open decision #376, rule 10, with point J; release 0.11.0, step 6):
//! each case of the rule, and every formatted script of the repository and every example of the
//! help typed line by line without its indentation, which must come back as `zeff fmt` writes
//! it.

use proptest::prelude::*;
use std::path::{Path, PathBuf};
use zeff_engine::language::{Position, TextEdit, applied, indent_as_typed, position};

/// The number of cases of a property run: the usual number, multiplied by `ZEFF_PROPERTY_MULTIPLIER`
/// when the nightly job sets it (testing handbook, section 2.2).
fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

/// A script with `|` where the cursor stands after `typed` was typed, with the change the
/// rule makes applied, and the cursor taken out.
fn after(typed: &str, script: &str) -> String {
    let cursor = script.find('|').expect("the script marks the cursor");
    let text = script.replacen('|', "", 1);
    let at = position(&text, cursor);
    let edits: Vec<TextEdit> = indent_as_typed(&text, at, typed).into_iter().collect();
    applied(&text, &edits)
}

/// After Enter: the line the cursor is on.
fn enter(script: &str) -> String {
    after("\n", script)
}

#[test]
fn after_an_opening_bracket_the_line_is_one_level_in_from_the_line_of_the_bracket() {
    assert_eq!(enter("let m = staff.reg(\n|"), "let m = staff.reg(\n    ");
    assert_eq!(enter("let xs = [\n|"), "let xs = [\n    ");
    assert_eq!(enter("let r = {\n|"), "let r = {\n    ");
    assert_eq!(
        enter("fn f(x: Float) -> Float {\n|"),
        "fn f(x: Float) -> Float {\n    "
    );
    assert_eq!(enter("if x > 1 {\n|"), "if x > 1 {\n    ");
    assert_eq!(enter("let a = case {\n|"), "let a = case {\n    ");
    assert_eq!(enter("let m = model {\n|"), "let m = model {\n    ");
    // From the line of the bracket, not from the bracket: never lined up under it (rule 4).
    assert_eq!(
        enter("fn f() {\n    let m = staff.reg(\n|"),
        "fn f() {\n    let m = staff.reg(\n        "
    );
    // A call broken inside a chain: one level deeper than its dot (rule 9).
    assert_eq!(
        enter("let w = wages\n    .where(\n|"),
        "let w = wages\n    .where(\n        "
    );
    // Rule G: the last argument opens a block, which closes with the bracket.
    assert_eq!(
        enter("let w = wages.add(group = case {\n|"),
        "let w = wages.add(group = case {\n    "
    );
}

#[test]
fn after_a_comma_the_line_is_where_the_members_of_its_bracket_begin() {
    assert_eq!(
        enter("let m = staff.reg(\n    y ~ x,\n|"),
        "let m = staff.reg(\n    y ~ x,\n    "
    );
    // Arguments begun on the line of the bracket go on four spaces in, not under the first.
    assert_eq!(
        enter("let m = staff.reg(y ~ x,\n|"),
        "let m = staff.reg(y ~ x,\n    "
    );
    // The innermost bracket open decides.
    assert_eq!(
        enter("let m = staff.reg(\n    y ~ x,\n    se: list(a,\n|"),
        "let m = staff.reg(\n    y ~ x,\n    se: list(a,\n        "
    );
    // A bracket opened and closed on the line counts for nothing.
    assert_eq!(
        enter("let m = f(\n    g(a, b),\n|"),
        "let m = f(\n    g(a, b),\n    "
    );
    // A filled list (rule 5).
    assert_eq!(
        enter("let xs = [\n    a, b, c,\n|"),
        "let xs = [\n    a, b, c,\n    "
    );
    // The arms of a `case`.
    assert_eq!(
        enter("let a = case {\n    x > 1 => \"high\",\n|"),
        "let a = case {\n    x > 1 => \"high\",\n    "
    );
}

#[test]
fn after_an_operator_or_an_equals_sign_the_line_is_one_level_deeper_than_its_statement() {
    assert_eq!(enter("let y = a +\n|"), "let y = a +\n    ");
    assert_eq!(enter("let y =\n|"), "let y =\n    ");
    assert_eq!(enter("let ok = a > 1 &&\n|"), "let ok = a > 1 &&\n    ");
    assert_eq!(enter("let f = y ~\n|"), "let f = y ~\n    ");
    // A statement already continued stays one level deeper than its first line, not two.
    assert_eq!(
        enter("let y = a +\n    b +\n|"),
        "let y = a +\n    b +\n    "
    );
    // Inside a block: one level deeper than the statement, not than the block.
    assert_eq!(
        enter("fn f(a: Float) -> Float {\n    let y = a *\n|"),
        "fn f(a: Float) -> Float {\n    let y = a *\n        "
    );
    // A formula broken inside the arguments: one level deeper than its first line (rule 7).
    assert_eq!(
        enter("let m = staff.reg(\n    productivity ~ age + tenure +\n|"),
        "let m = staff.reg(\n    productivity ~ age + tenure +\n        "
    );
    // An argument's name and its value: the value goes on.
    assert_eq!(
        enter("let m = f(\n    weights:\n|"),
        "let m = f(\n    weights:\n        "
    );
    // The arrow of an arm.
    assert_eq!(
        enter("let a = case {\n    x > 1 =>\n|"),
        "let a = case {\n    x > 1 =>\n        "
    );
}

#[test]
fn a_line_that_begins_with_a_dot_is_one_level_deeper_than_its_statement() {
    // The owner's case: `.add` typed under `import`.
    assert_eq!(
        after(".", "let tz = import(\"data/tazaa_survey.csv\")\n.|"),
        "let tz = import(\"data/tazaa_survey.csv\")\n    ."
    );
    // Typed after the name of the next method too, or with spaces before it.
    assert_eq!(
        after(".", "let tz = import(\"data/x.csv\")\n  .|add(a = 1)"),
        "let tz = import(\"data/x.csv\")\n    .add(a = 1)"
    );
    // The chain goes on, at the same level.
    assert_eq!(
        after(".", "let w = wages\n    .where(year == 2019)\n.|"),
        "let w = wages\n    .where(year == 2019)\n    ."
    );
    // Enter in front of a dot.
    assert_eq!(
        enter("let w = wages\n|.where(year == 2019)"),
        "let w = wages\n    .where(year == 2019)"
    );
    // After a call broken before the chain begins: four spaces in (rule 9).
    assert_eq!(
        after(".", "let w = f(\n    a,\n)\n.|"),
        "let w = f(\n    a,\n)\n    ."
    );
    // A chain inside an argument: one level deeper than the argument.
    assert_eq!(
        after(".", "print(\n    wages\n.|"),
        "print(\n    wages\n        ."
    );
    // Inside a block.
    assert_eq!(
        after(".", "fn f(d: Frame) -> Frame {\n    d\n.|"),
        "fn f(d: Frame) -> Frame {\n    d\n        ."
    );
}

#[test]
fn a_closing_bracket_at_the_start_of_a_line_goes_back_to_the_line_that_opened_it() {
    assert_eq!(
        after(")", "let m = staff.reg(\n    y ~ x,\n    )|"),
        "let m = staff.reg(\n    y ~ x,\n)"
    );
    assert_eq!(
        after("]", "let xs = [\n    a, b,\n    ]|"),
        "let xs = [\n    a, b,\n]"
    );
    assert_eq!(
        after("}", "if x > 1 {\n    print(x)\n    }|"),
        "if x > 1 {\n    print(x)\n}"
    );
    // The innermost bracket open.
    assert_eq!(
        after(")", "let m = f(\n    se: list(\n        a,\n)|"),
        "let m = f(\n    se: list(\n        a,\n    )"
    );
    // Under its dot (rule 9).
    assert_eq!(
        after(")", "let w = wages\n    .where(\n        a > 1,\n)|"),
        "let w = wages\n    .where(\n        a > 1,\n    )"
    );
    // Rule G: the block closes with the bracket.
    assert_eq!(
        after(
            "}",
            "let w = wages.add(group = case {\n    x > 1 => \"high\",\n    _ => \"low\",\n    }|"
        ),
        "let w = wages.add(group = case {\n    x > 1 => \"high\",\n    _ => \"low\",\n}"
    );
    // Enter in front of a closing bracket.
    assert_eq!(
        enter("let m = staff.reg(\n    y ~ x,\n|)"),
        "let m = staff.reg(\n    y ~ x,\n)"
    );
}

#[test]
fn otherwise_a_new_line_begins_where_the_statement_or_member_it_goes_on_with_begins() {
    // After a statement, where statements begin.
    assert_eq!(enter("let a = 1\n|"), "let a = 1\n");
    assert_eq!(
        enter("fn f() -> Int {\n    let a = 1\n|"),
        "fn f() -> Int {\n    let a = 1\n    "
    );
    // Point J: after a chain or a formula over several lines, a new statement begins where its
    // block's statements begin, not under the line above.
    assert_eq!(
        enter("let w = wages\n    .where(year == 2019)\n|"),
        "let w = wages\n    .where(year == 2019)\n"
    );
    assert_eq!(enter("let y = a +\n    b\n|"), "let y = a +\n    b\n");
    assert_eq!(
        enter("fn f(d: Frame) -> Frame {\n    d\n        .head(3)\n|"),
        "fn f(d: Frame) -> Frame {\n    d\n        .head(3)\n    "
    );
    // After a closing bracket on a line of its own.
    assert_eq!(
        enter("let m = staff.reg(\n    y ~ x,\n)\n|"),
        "let m = staff.reg(\n    y ~ x,\n)\n"
    );
    assert_eq!(
        enter("if x > 1 {\n    print(x)\n}\n|"),
        "if x > 1 {\n    print(x)\n}\n"
    );
    // A member not ended by a comma: where it began.
    assert_eq!(enter("let m = f(\n    a\n|"), "let m = f(\n    a\n    ");
    // An arm of a `case`, which a line break ends without a comma.
    assert_eq!(
        enter("let a = case {\n    x > 1 => \"high\"\n|"),
        "let a = case {\n    x > 1 => \"high\"\n    "
    );
}

#[test]
fn strings_comments_and_blank_lines_count_for_nothing() {
    // A bracket, a comma or an operator inside a string or a comment.
    assert_eq!(enter("let s = \"(\"\n|"), "let s = \"(\"\n");
    assert_eq!(enter("let s = r\"a,\"\n|"), "let s = r\"a,\"\n");
    assert_eq!(enter("let a = 1 // (,\n|"), "let a = 1 // (,\n");
    // A comment after the opening bracket: the bracket still ends the line's code.
    assert_eq!(
        enter("let m = staff.reg( // the model\n|"),
        "let m = staff.reg( // the model\n    "
    );
    // Blank lines and comments between: the code before them decides.
    assert_eq!(
        enter("fn f() -> Int {\n    let a = 1\n\n    // next\n|"),
        "fn f() -> Int {\n    let a = 1\n\n    // next\n    "
    );
    assert_eq!(
        enter("let m = staff.reg(\n    // the formula\n|"),
        "let m = staff.reg(\n    // the formula\n    "
    );
}

#[test]
fn the_change_replaces_the_spaces_a_line_begins_with_and_nothing_else() {
    // Spaces an editor put there are replaced; a tab counts to the next level.
    assert_eq!(enter("let m = f(\n  |"), "let m = f(\n    ");
    assert_eq!(enter("let m = f(\n          |"), "let m = f(\n    ");
    assert_eq!(enter("let a = 1\n\t|"), "let a = 1\n");
    assert_eq!(
        enter("fn f() {\n\tlet m = g(\n|"),
        "fn f() {\n\tlet m = g(\n        "
    );
    // Text after the cursor moves with the line.
    assert_eq!(enter("let m = f(\n|a, b)"), "let m = f(\n    a, b)");
    // A line already right is not changed: no change at all.
    let right = "let m = f(\n    ";
    assert_eq!(
        indent_as_typed(right, position(right, right.len()), "\n"),
        None
    );
    // Line ends of two characters.
    assert_eq!(enter("let m = f(\r\n|"), "let m = f(\r\n    ");
}

#[test]
fn what_the_rule_does_not_touch() {
    let none = |typed: &str, script: &str| {
        let cursor = script.find('|').expect("the script marks the cursor");
        let text = script.replacen('|', "", 1);
        indent_as_typed(&text, position(&text, cursor), typed)
    };
    // A closing bracket or a dot after other text on its line.
    assert_eq!(none(")", "let m = f(\n    a, b)|"), None);
    assert_eq!(none(".", "let w = wages.|"), None);
    assert_eq!(none("}", "if x { print(x) }|"), None);
    // A closing bracket that no bracket opened, a dot before any statement.
    assert_eq!(none(")", "let a = 1\n    )|"), None);
    assert_eq!(none(".", "  .|"), None);
    // A `..` and the dot of a number.
    assert_eq!(none(".", "let xs = [\n    a,\n          .|."), None);
    assert_eq!(none(".", "let x = 1 +\n  .|5"), None);
    // A character this rule is not asked about, and Enter on the first line.
    assert_eq!(none(",", "let m = f(\n    a,|"), None);
    assert_eq!(none("\n", "|let a = 1"), None);
    // A place past the end of the text.
    assert_eq!(
        indent_as_typed(
            "let a = 1\n",
            Position {
                line: 9,
                character: 0
            },
            "\n"
        ),
        None
    );
}

// ----- every formatted script, typed line by line -----

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The scripts of the repository that `zeff fmt` holds formatted: the specification's sample
/// script, the sample projects, the packages written in Zeff and the regressions.
fn scripts() -> Vec<(String, String)> {
    let mut found = vec![(
        "docs/spec/zeff_samples.zeff".to_string(),
        std::fs::read_to_string(root().join("docs/spec/zeff_samples.zeff")).unwrap(),
    )];
    let mut folders: Vec<PathBuf> = Vec::new();
    for sample in std::fs::read_dir(root().join("samples")).unwrap().flatten() {
        folders.push(sample.path().join("scripts"));
        folders.push(sample.path().join("functions"));
    }
    for tier in std::fs::read_dir(root().join("packages"))
        .unwrap()
        .flatten()
    {
        if tier.path().is_dir() {
            for package in std::fs::read_dir(tier.path()).unwrap().flatten() {
                folders.push(package.path().join("functions"));
            }
        }
    }
    folders.push(root().join("crates/zeff-conformance/regressions"));
    folders.sort();
    for folder in folders {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        let mut files: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|e| e == "zeff"))
            .collect();
        files.sort();
        for file in files {
            let text = std::fs::read_to_string(&file).unwrap();
            let name = file.strip_prefix(root()).unwrap_or(&file).to_string_lossy();
            found.push((name.replace('\\', "/"), text));
        }
    }
    found
}

/// The examples of the help that parse, each run of code as one script: of every function and
/// dataset, written in Rust or in Zeff, with their common mistakes, and of every page of the
/// language and of the index of methods.
fn help_examples() -> Vec<(String, String)> {
    let registry = zeff_engine::registry::registry().unwrap_or_else(|e| panic!("{e:?}"));
    let mut found: Vec<(String, &[String])> = Vec::new();
    for f in registry.functions() {
        let name = format!("{}::{}", f.spec.package, f.spec.name);
        for example in f.doc.examples.iter().chain(f.doc.mistake_example.iter()) {
            found.push((name.clone(), &example.code));
        }
    }
    for d in registry.datasets() {
        for example in &d.doc.examples {
            found.push((format!("datasets::{}", d.spec.name), &example.code));
        }
    }
    let language = zeff_engine::language_pages::index().unwrap_or_else(|e| panic!("{e:?}"));
    for page in &language {
        found.push((format!("language::{}", page.slug), &page.example.code));
    }
    let topics = zeff_engine::methods::index().unwrap_or_else(|e| panic!("{e:?}"));
    for method in topics.iter().flat_map(|topic| &topic.methods) {
        found.push((format!("methods::{}", method.slug), &method.example.code));
    }
    found
        .into_iter()
        .map(|(name, code)| (name, code.iter().map(|line| format!("{line}\n")).collect()))
        .filter(|(_, text): &(String, String)| {
            !zeff_syntax::parse("main.zeff", text)
                .diagnostics
                .has_errors()
        })
        .collect()
}

/// Type a script as one would in an editor that leaves the indenting to the rule: each line
/// without its indentation, character by character, after Enter; after Enter and after each
/// character the rule is asked about, its change is made.
fn typed(script: &str) -> String {
    let mut text = String::new();
    for (at, line) in script.split('\n').enumerate() {
        if at > 0 {
            text.push('\n');
            ask(&mut text, "\n");
        }
        for c in line.trim_start_matches(' ').chars() {
            text.push(c);
            let one = c.to_string();
            if zeff_engine::language::indent::TYPED.contains(&one.as_str()) {
                ask(&mut text, &one);
            }
        }
    }
    text
}

/// Ask the rule about what was just typed at the end of the text, and make its change.
fn ask(text: &mut String, typed: &str) {
    let at = position(text, text.len());
    if let Some(edit) = indent_as_typed(text, at, typed) {
        *text = applied(text, &[edit]);
    }
}

/// Whether a line holds only a comment. Where a comment goes inside a statement cannot be known
/// before the line after it is typed, so the round trip does not judge those lines.
fn comment_only(line: &str) -> bool {
    line.trim_start().starts_with("//") && !line.trim_start().starts_with("///")
}

#[test]
fn every_formatted_script_typed_without_its_indentation_comes_back_as_written() {
    let scripts = scripts();
    assert!(scripts.len() >= 38, "{} scripts", scripts.len());
    let examples = help_examples();
    assert!(examples.len() >= 1500, "{} examples", examples.len());
    let scripts: Vec<(String, String)> = scripts.into_iter().chain(examples).collect();
    let (mut lines, mut indented) = (0, 0);
    let mut differ = Vec::new();
    for (name, script) in &scripts {
        // The script as `zeff fmt` writes it, whether or not the file is.
        let formatted = zeff_syntax::format::format(name, script)
            .unwrap_or_else(|e| panic!("{name} does not format: {e:?}"));
        let got = typed(&formatted);
        for (number, (want, have)) in formatted.split('\n').zip(got.split('\n')).enumerate() {
            if comment_only(want) {
                continue;
            }
            lines += 1;
            if want.starts_with(' ') {
                indented += 1;
            }
            // A blank line keeps the spaces the rule gave it; an editor removes them as the
            // cursor leaves it.
            if want.trim_end() != have.trim_end() {
                differ.push(format!(
                    "{name}:{}\n  want: {want:?}\n  have: {have:?}",
                    number + 1
                ));
            }
        }
    }
    // 6,701 lines, 1,269 of them indented, at 0.11.0.
    assert!(
        lines >= 6000 && indented >= 1100,
        "{lines} lines, {indented} indented"
    );
    assert!(
        differ.is_empty(),
        "{} of {lines} lines differ:\n{}",
        differ.len(),
        differ
            .iter()
            .take(40)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}

// ----- any text, any place -----

/// Pieces a text is made of at random: brackets, commas, dots, operators, line ends of each
/// kind, tabs, strings and comments holding brackets, letters outside the basic plane.
const PIECES: [&str; 28] = [
    "(", ")", "[", "]", "{", "}", ",", ".", "..", "+", "=", "=>", "~", "\n", "\n", "\r\n", "\r",
    " ", "    ", "\t", "\"(\"", "\"", "// (,\n", "wages", "case {", "1.5", "é", "𝛽",
];

/// A text with the line it names stripped of the spaces and tabs it begins with.
fn unindented(text: &str, line: usize) -> String {
    text.split('\n')
        .enumerate()
        .map(|(at, l)| {
            if at == line {
                l.trim_start_matches([' ', '\t'])
            } else {
                l
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(512)))]

    /// Whatever the text, the place and the character: no failure, at most one change, and the
    /// change only puts spaces in place of the spaces and tabs the cursor's line begins with.
    #[test]
    fn any_text_at_any_place_is_answered_with_a_change_of_indentation_or_none(
        pieces in proptest::collection::vec(0usize..PIECES.len(), 0..60),
        line in 0u32..14,
        character in 0u32..30,
        typed in proptest::sample::select(vec!["\n", "\r\n", "\r", ")", "]", "}", ".", ",", "x", ""]),
    ) {
        let text: String = pieces.iter().map(|&p| PIECES[p]).collect();
        let at = Position { line, character };
        if let Some(edit) = indent_as_typed(&text, at, typed) {
            prop_assert_eq!(edit.range.start, Position { line, character: 0 });
            prop_assert_eq!(edit.range.end.line, line);
            prop_assert!(edit.text.bytes().all(|b| b == b' '));
            let result = applied(&text, &[edit]);
            // Only where line feeds alone end the lines can the line be found by them; a
            // carriage return alone before a line of spaces would become, with the spaces
            // gone, one line end of two characters, and the lines after it be counted anew.
            if !text.contains('\r') {
                prop_assert_eq!(
                    unindented(&result, line as usize),
                    unindented(&text, line as usize)
                );
                // Asked again, the rule is content.
                prop_assert_eq!(indent_as_typed(&result, at, typed), None);
            }
        }
    }
}
