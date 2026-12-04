//! The text functions of release 0.7.0, step 5 (Language Reference, section 3.8, "Text"):
//! `upper`, `lower`, `trim`, `starts_with`, `ends_with`, `slice`, `pad` and `join` against R's
//! `toupper`, `tolower`, `trimws`, `startsWith`, `endsWith`, `substr`, `formatC` and `paste`
//! on accented, combining and non-Latin text (`tests/reference/r/text.json`), exactly; the edge
//! cases (`NA`, the empty text, Unicode white space, a slice past the end, a fill of two
//! characters, a list that is not text); the column forms; every message; and the properties
//! that the length never changes under `upper` and `lower`, that `trim` is idempotent and that
//! a slice of the whole is the whole.
//!
//! What is compared with R and what is asserted at a boundary is entered in the validation
//! record as it is asserted (release 0.10.0, step 46).

use proptest::prelude::*;
use serde_json::Value as Json;
use zeff_testkit::{root, run};

fn go(script: &str) -> (i32, String, String) {
    let outcome = run(script);
    (
        outcome.exit_code,
        outcome.output.stdout,
        outcome.output.stderr,
    )
}

/// The lines a script prints, which must run clean.
fn printed(script: &str) -> Vec<String> {
    let (code, stdout, stderr) = go(script);
    assert_eq!(code, 0, "{script}\n{stderr}");
    assert_eq!(stderr, "", "{script}");
    stdout.lines().map(str::to_string).collect()
}

/// The code of the first error a script stops at.
fn error_code(script: &str) -> String {
    let (code, _, stderr) = go(script);
    assert_ne!(code, 0, "{script} should fail");
    stderr
        .lines()
        .next()
        .unwrap_or_default()
        .trim_start_matches("error[")
        .split(']')
        .next()
        .unwrap_or_default()
        .to_string()
}

fn reference() -> Json {
    let path = root().join("tests/reference/r/text.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

/// A Zeff string literal for any text: every character outside printable ASCII written as a
/// `\u{}` escape, so that the script file holds plain ASCII whatever the text.
fn literal(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            ' '..='~' => out.push(c),
            _ => out.push_str(&format!("\\u{{{:x}}}", c as u32)),
        }
    }
    out.push('"');
    out
}

fn text_of(value: &Json) -> &str {
    value.as_str().unwrap()
}

/// The file R's answers were written to, as the validation record names it.
const REFERENCE: &str = "r/text.json";

/// An entry of the validation record: a function of this file, against R, on a dataset.
fn record(function: &str, dataset: &str) -> zeff_validation::Check {
    zeff_validation::check(function, REFERENCE, dataset)
}

/// The boundaries of a function, which the record keeps apart from its datasets.
fn edge(function: &str) -> zeff_validation::Check {
    record(function, "edge cases")
}

/// The dataset a text of the reference file belongs to: plain ASCII, or with accented,
/// combining or non-Latin letters, which are what a count of bytes gets wrong.
fn kind_of(text: &str) -> &'static str {
    if text.is_ascii() {
        "ASCII text"
    } else {
        "accented and non-Latin text"
    }
}

// ----- against R -----

#[test]
fn case_trim_and_length_agree_with_r() {
    for case in reference()["cases"].as_array().unwrap() {
        let s = literal(text_of(&case["text"]));
        // Each result is wrapped so that a text with line breaks prints on one line.
        let lines = printed(&format!(
            "print(len(upper({s})))\nprint(equal(upper({s}), {}))\nprint(equal(lower({s}), {}))\nprint(equal(trim({s}), {}))\nprint(len({s}))\n",
            literal(text_of(&case["upper"])),
            literal(text_of(&case["lower"])),
            literal(text_of(&case["trimmed"])),
        ));
        let len = case["len"].as_i64().unwrap().to_string();
        assert_eq!(
            lines,
            vec![
                len.clone(),
                "true".into(),
                "true".into(),
                "true".into(),
                len
            ],
            "{s}"
        );
        // For the validation record: each answer of R's is entered under the function that
        // gave it, on the kind of text it was given.
        let text = text_of(&case["text"]);
        let dataset = kind_of(text);
        record("upper", dataset).agreed("the text in capitals, as R's toupper", 1);
        record("lower", dataset).agreed("the text in small letters, as R's tolower", 1);
        record("trim", dataset).agreed(
            "the text without the white space at its ends, as R's trimws",
            1,
        );
        if text.is_empty() {
            for function in ["upper", "lower", "trim"] {
                edge(function).edge("the empty text", "the empty text, as in R");
            }
        }
        if text.starts_with(' ') && text.contains('\n') {
            edge("trim").edge(
                "spaces and line breaks at the ends, and a line break inside",
                "those at the ends removed and the one inside kept, as R's trimws",
            );
        }
    }
}

#[test]
fn prefixes_and_suffixes_agree_with_r() {
    for case in reference()["affixes"].as_array().unwrap() {
        let s = literal(text_of(&case["text"]));
        let affix = literal(text_of(&case["affix"]));
        let lines = printed(&format!(
            "starts_with({s}, {affix})\nends_with({s}, {affix})\n"
        ));
        assert_eq!(lines[0], case["starts"].to_string(), "{s} {affix}");
        assert_eq!(lines[1], case["ends"].to_string(), "{s} {affix}");
        let (text, part) = (text_of(&case["text"]), text_of(&case["affix"]));
        let dataset = kind_of(&format!("{text}{part}"));
        record("starts_with", dataset).agreed(
            "whether the text begins with the other, as R's startsWith",
            1,
        );
        record("ends_with", dataset)
            .agreed("whether the text ends with the other, as R's endsWith", 1);
        // The boundaries R's file holds: an empty text to look for, and an empty text to
        // look in.
        for (function, key) in [("starts_with", "starts"), ("ends_with", "ends")] {
            let outcome = format!("{}, as in R", case[key]);
            match (text.is_empty(), part.is_empty()) {
                (false, true) => edge(function).edge("an empty text to look for", &outcome),
                (true, true) => {
                    edge(function).edge("an empty text to look for in an empty text", &outcome)
                }
                (true, false) => edge(function).edge("an empty text to look in", &outcome),
                (false, false) => {}
            }
        }
    }
}

#[test]
fn slices_agree_with_r() {
    for case in reference()["slices"].as_array().unwrap() {
        let s = literal(text_of(&case["text"]));
        let (start, len) = (
            case["start"].as_i64().unwrap(),
            case["len"].as_i64().unwrap(),
        );
        let lines = printed(&format!(
            "print(equal(slice({s}, start: {start}, len: {len}), {}))\n",
            literal(text_of(&case["out"]))
        ));
        assert_eq!(lines, vec!["true"], "{s} {start} {len}");
        let text = text_of(&case["text"]);
        record("slice", kind_of(text))
            .agreed("the characters from `start:` for `len:`, as R's substr", 1);
        // The boundaries R's file holds.
        let characters = text.chars().count() as i64;
        if text.is_empty() {
            edge("slice").edge("the empty text", "the empty text, as R's substr");
        } else if start > characters {
            edge("slice").edge(
                "a start beyond the end of the text",
                "the empty text, as R's substr",
            );
        } else if len == 0 {
            edge("slice").edge("a length of nought", "the empty text, as R's substr");
        } else if start + len - 1 > characters {
            edge("slice").edge(
                "a length that runs past the end of the text",
                "the characters that are there, as R's substr",
            );
        }
    }
}

#[test]
fn padding_agrees_with_r() {
    for case in reference()["pads"].as_array().unwrap() {
        let s = literal(text_of(&case["text"]));
        let width = case["width"].as_i64().unwrap();
        let lines = printed(&format!(
            "print(equal(pad({s}, width: {width}), {}))\n",
            literal(text_of(&case["out"]))
        ));
        assert_eq!(lines, vec!["true"], "{s} {width}");
        // The two kinds of text a width meets: one it must fill up, and one that is as long
        // already, which is left as it is.
        let characters = text_of(&case["text"]).chars().count() as i64;
        if characters < width {
            record("pad", "texts shorter than the width").agreed(
                "the text with spaces before it up to the width, as R's formatC",
                1,
            );
        } else {
            record("pad", "texts as long as the width or longer")
                .agreed("the text as it is, as R's formatC", 1);
            if characters > width {
                edge("pad").edge(
                    "a width narrower than the text",
                    "the text as it is, never cut, as R's formatC",
                );
            }
        }
        if characters == 0 {
            edge("pad").edge(
                "the empty text",
                "spaces alone, as many as the width, as R's formatC",
            );
        }
    }
}

#[test]
fn joining_agrees_with_r() {
    for case in reference()["joins"].as_array().unwrap() {
        let items: Vec<String> = case["items"]
            .as_array()
            .unwrap()
            .iter()
            .zip(case["na"].as_array().unwrap())
            .map(|(item, na)| {
                if na.as_bool().unwrap() {
                    "NA".to_string()
                } else {
                    literal(text_of(item))
                }
            })
            .collect();
        // An empty list takes its type from the parameter.
        let list = format!("[{}]", items.join(", "));
        let sep = literal(text_of(&case["sep"]));
        let lines = printed(&format!(
            "print(equal(join({list}, sep: {sep}), {}))\n",
            literal(text_of(&case["out"]))
        ));
        assert_eq!(lines, vec!["true"], "{list} {sep}");
        let texts: Vec<&str> = case["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(text_of)
            .collect();
        record("join", kind_of(&texts.concat())).agreed(
            "the items in one text with the separator between them, as R's paste",
            1,
        );
        // The boundaries R's file holds.
        if texts.is_empty() {
            edge("join").edge("an empty list", "the empty text, as R's paste");
        }
        if texts.len() == 1 {
            edge("join").edge(
                "a list of one item",
                "the item, with no separator, as R's paste",
            );
        }
        if items.iter().any(|item| item == "NA") {
            edge("join").edge(
                "NA among the items",
                "written as the letters NA, as R's paste",
            );
        }
    }
}

// ----- edge cases -----

#[test]
fn na_and_the_empty_text() {
    let lines = printed(
        "let na = to(NA, Str)\nupper(na)\nlower(na)\ntrim(na)\nstarts_with(na, \"a\")\nstarts_with(\"a\", na)\nends_with(na, \"\")\nslice(na, start: 1, len: 1)\npad(na, width: 3)\nprint(len(upper(\"\")))\nprint(len(trim(\"\")))\nstarts_with(\"\", \"\")\nends_with(\"\", \"a\")\nprint(len(slice(\"\", start: 1, len: 3)))\nprint(len(pad(\"\", width: 2)))\nprint(len(join([], sep: \", \")))\n",
    );
    assert_eq!(
        lines,
        vec![
            "NA", "NA", "NA", "NA", "NA", "NA", "NA", "NA", "0", "0", "true", "false", "0", "2",
            "0"
        ]
    );
    for function in ["upper", "lower", "trim", "slice", "pad"] {
        edge(function).edge("NA", "NA");
    }
    edge("starts_with").edge("NA as the text, or as the text to look for", "NA");
    edge("ends_with").edge("NA as the text", "NA");
    edge("upper").edge("the empty text", "the empty text");
    edge("trim").edge("the empty text", "the empty text");
    edge("starts_with").edge("an empty text to look for in an empty text", "true");
    edge("ends_with").edge("an empty text to look in", "false");
    edge("slice").edge("the empty text", "the empty text");
    edge("pad").edge("the empty text, to a width of 2", "two characters");
    edge("join").edge("an empty list", "the empty text");
}

#[test]
fn trim_removes_unicode_white_space_and_keeps_the_inside() {
    let lines = printed(
        "print(len(trim(\"\\u{a0}\\u{2003}x y\\t\\n\\u{3000}\")))\nprint(equal(trim(\"\\u{a0}\\u{2003}x y\\t\\n\\u{3000}\"), \"x y\"))\nprint(equal(trim(\"  a  b  \"), \"a  b\"))\n",
    );
    assert_eq!(lines, vec!["3", "true", "true"]);
    edge("trim").edge(
        "a no-break space, an em space, a tab, a line break and an ideographic space at the ends",
        "all removed: white space is Unicode's, not ASCII's alone",
    );
    edge("trim").edge(
        "two spaces inside the text",
        "kept: only the ends are trimmed",
    );
}

#[test]
fn case_mapping_is_one_scalar_value_to_one() {
    // `ß` and `ﬁ` have longer full upper-case forms and are kept; a combining mark stays after
    // its letter; a final sigma lowers like any sigma.
    let lines = printed(
        "print(equal(upper(\"Stra\\u{df}e \\u{fb01}\"), \"STRA\\u{df}E \\u{fb01}\"))\nprint(equal(upper(\"e\\u{301}\"), \"E\\u{301}\"))\nprint(equal(lower(\"\\u{3a3}\\u{3a3}\"), \"\\u{3c3}\\u{3c3}\"))\nprint(len(upper(\"\\u{df}\\u{fb01}\\u{149}\")))\n",
    );
    assert_eq!(lines, vec!["true", "true", "true", "3"]);
    edge("upper").edge(
        "\u{df} and the ligature \u{fb01}, whose capitals are two letters",
        "kept as they are: one character gives one character",
    );
    edge("upper").edge(
        "a letter followed by a combining accent",
        "the capital, with the accent still after it",
    );
    edge("lower").edge(
        "a capital sigma at the end of a word",
        "\u{3c3}, as any other sigma, and not the final form",
    );
}

#[test]
fn a_slice_past_the_end_gives_what_is_there() {
    let lines = printed(
        "slice(\"abc\", start: 2, len: 10)\nprint(len(slice(\"abc\", start: 4, len: 1)))\nslice(\"\\u{1f1ec}\\u{1f1e7}x\", start: 3, len: 1)\nprint(len(slice(\"abc\", start: 1, len: 0)))\n",
    );
    assert_eq!(lines, vec!["bc", "0", "x", "0"]);
    edge("slice").edge(
        "a length that runs past the end of the text",
        "the characters that are there",
    );
    edge("slice").edge("a start beyond the end of the text", "the empty text");
    edge("slice").edge(
        "a flag of two code points before the character asked for",
        "counted as two characters",
    );
    edge("slice").edge("a length of nought", "the empty text");
}

#[test]
fn padding_counts_scalar_values_and_never_cuts() {
    let lines = printed(
        "pad(\"caf\\u{e9}\", width: 6, fill: \".\")\nprint(len(pad(\"\\u{65e5}\\u{672c}\", width: 4)))\npad(\"abcdef\", width: 3)\npad(\"7\", width: 3, fill: \"0\")\nprint(len(pad(\"x\", width: 0)))\n",
    );
    assert_eq!(lines, vec!["..café", "4", "abcdef", "007", "1"]);
    edge("pad").edge(
        "an accented letter in the text",
        "counted as one character of the width",
    );
    edge("pad").edge(
        "a width narrower than the text",
        "the text as it is, never cut",
    );
    edge("pad").edge("a width of nought", "the text as it is");
    edge("pad").edge("`fill: \"0\"` before a number written as text", "007 for 7");
}

#[test]
fn the_refusals() {
    assert_eq!(error_code("slice(\"abc\", start: 0, len: 1)\n"), "Z0401");
    assert_eq!(error_code("slice(\"abc\", start: 1, len: -1)\n"), "Z0401");
    assert_eq!(error_code("slice(\"abc\", start: 1)\n"), "Z0406");
    assert_eq!(error_code("pad(\"abc\")\n"), "Z0406");
    assert_eq!(error_code("pad(\"abc\", width: -1)\n"), "Z0401");
    assert_eq!(
        error_code("pad(\"abc\", width: 5, fill: \"ab\")\n"),
        "Z0401"
    );
    assert_eq!(error_code("pad(\"abc\", width: 5, fill: \"\")\n"), "Z0401");
    assert_eq!(error_code("join([1, 2], sep: \", \")\n"), "Z0401");
    assert_eq!(error_code("upper(3)\n"), "Z0401");
    // Each refusal above, as the record keeps it: the case and the code just asserted.
    for (function, case, code) in [
        ("slice", "a start of nought", "Z0401"),
        ("slice", "a negative length", "Z0401"),
        ("slice", "no `len:`", "Z0406"),
        ("pad", "no `width:`", "Z0406"),
        ("pad", "a negative width", "Z0401"),
        ("pad", "a fill of two characters", "Z0401"),
        ("pad", "an empty fill", "Z0401"),
        ("join", "a list of numbers and no texts", "Z0401"),
        ("upper", "a number and no text", "Z0401"),
    ] {
        edge(function).edge(case, &format!("refused, {code}"));
    }
}

/// The boundaries of `lower`, `trim`, `starts_with` and `ends_with` that no test above holds
/// by its code: a value that is no text, and a text left out, each asserted by its exit code,
/// its code and its reason.
#[test]
fn the_boundaries_say_their_code_and_their_reason() {
    for (function, case, script, code, phrase) in [
        (
            "lower",
            "a number and no text",
            "lower(3)\n",
            "Z0401",
            "`s` of `lower` must be a Str",
        ),
        (
            "trim",
            "a number and no text",
            "trim(3)\n",
            "Z0401",
            "`s` of `trim` must be a Str",
        ),
        (
            "starts_with",
            "no text to look for",
            "starts_with(\"abc\")\n",
            "Z0406",
            "`starts_with` needs `prefix`",
        ),
        (
            "ends_with",
            "no text to look for",
            "ends_with(\"abc\")\n",
            "Z0406",
            "`ends_with` needs `suffix`",
        ),
    ] {
        let (exit, _, stderr) = go(script);
        assert_eq!(exit, 1, "{script}\n{stderr}");
        assert!(
            stderr.contains(&format!("error[{code}]")),
            "{script}\n{stderr}"
        );
        assert!(stderr.contains(phrase), "{script}\n{stderr}");
        edge(function).edge(case, &format!("refused, {code}: {phrase}"));
    }
}

// ----- columns -----

#[test]
fn the_functions_apply_row_by_row_to_a_text_column() {
    let lines = printed(
        "let d = frame(name = [\"  Ada \", \"grace\", NA], code = [\"ab-1\", \"cd-22\", \"ef-3\"])\nlet e = d.add(clean = upper(trim(name)), prefix = slice(code, start: 1, len: 2), two = ends_with(code, \"2\"), padded = pad(code, width: 6, fill: \".\"))\ne[\"clean\"]\ne[\"prefix\"]\ne[\"two\"]\ne[\"padded\"]\nd.where(starts_with(code, \"c\")).n_rows()\nlower(d[\"name\"])\n",
    );
    assert_eq!(
        lines,
        vec![
            "Column<Str> · 3 values",
            "ADA",
            "GRACE",
            "NA",
            "Column<Str> · 3 values",
            "ab",
            "cd",
            "ef",
            "Column<Bool> · 3 values",
            "false",
            "true",
            "false",
            "Column<Str> · 3 values",
            "..ab-1",
            ".cd-22",
            "..ef-3",
            "1",
            "Column<Str> · 3 values",
            "  ada ",
            "grace",
            "NA",
        ]
    );
}

// ----- every message -----

#[test]
fn every_message() {
    let scripts = [
        "slice(\"abc\", start: 0, len: 1)\n",
        "slice(\"abc\", start: 1, len: -1)\n",
        "slice(\"abc\", start: 1)\n",
        "pad(\"abc\")\n",
        "pad(\"abc\", width: -1)\n",
        "pad(\"abc\", width: 5, fill: \"ab\")\n",
        "pad(\"abc\", width: 5, fill: \"\")\n",
        "join([1, 2], sep: \", \")\n",
        "upper(3)\n",
        "starts_with(\"abc\")\n",
    ];
    let mut out = String::new();
    for script in scripts {
        let (_, stdout, stderr) = go(script);
        out.push_str(&format!("{script}---\n{stdout}{stderr}\n"));
    }
    insta::assert_snapshot!("every_message", out);
}

// ----- properties -----

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// The length never changes under `upper` and `lower`; `trim` is idempotent; a slice from
    /// the first character of the whole length is the whole text.
    #[test]
    fn lengths_trim_and_whole_slices(s in "\\PC{0,12}") {
        let lit = literal(&s);
        let n = s.chars().count();
        let lines = printed(&format!(
            "print(len(upper({lit})))\nprint(len(lower({lit})))\nprint(equal(trim(trim({lit})), trim({lit})))\nprint(equal(slice({lit}, start: 1, len: {n}), {lit}))\nprint(len(pad({lit}, width: {n})))\n"
        ));
        prop_assert_eq!(&lines, &vec![n.to_string(), n.to_string(), "true".to_string(), "true".to_string(), n.to_string()]);
    }
}
