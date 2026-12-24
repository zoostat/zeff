//! The pattern functions of release 0.7.0, step 6 (Language Reference, section 3.8, "Text"):
//! `contains`, `replace`, `extract` and `split` against R's `grepl`, `gsub`, `regmatches` and
//! `strsplit` with `perl = TRUE` on patterns both engines read alike
//! (`tests/reference/r/text_regex.json`), exactly; the edge cases (a pattern that cannot be read,
//! look-around and a back-reference refused by name, an empty match, a trailing separator, an
//! empty literal `from`, `NA`); the column forms; every message; and the properties that
//! splitting and joining round-trip, that replacing a text by itself changes nothing and that a
//! text contains every slice of itself.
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

fn printed(script: &str) -> Vec<String> {
    let (code, stdout, stderr) = go(script);
    assert_eq!(code, 0, "{script}\n{stderr}");
    assert_eq!(stderr, "", "{script}");
    // A printed list spread into its items one to a line: these tests compare values.
    zeff_testkit::spread(&stdout)
}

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
    let path = root().join("tests/reference/r/text_regex.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

/// A Zeff string literal for any text, every character outside printable ASCII and every
/// backslash or quote escaped, so that a pattern reads in Zeff as R read it.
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
const REFERENCE: &str = "r/text_regex.json";

/// An entry of the validation record: a function of this file, against R, on a dataset.
fn record(function: &str, dataset: &str) -> zeff_validation::Check {
    zeff_validation::check(function, REFERENCE, dataset)
}

/// The boundaries of a function, which the record keeps apart from its datasets.
fn edge(function: &str) -> zeff_validation::Check {
    record(function, "edge cases")
}

/// The dataset a text of the reference file belongs to: plain ASCII, or with accented or
/// non-Latin letters, which a pattern must match by character and not by byte.
fn kind_of(text: &str) -> &'static str {
    if text.is_ascii() {
        "ASCII text"
    } else {
        "accented and non-Latin text"
    }
}

// ----- against R -----

#[test]
fn contains_agrees_with_r() {
    // Many cases, so one script prints them all.
    let cases = reference()["contains"].as_array().unwrap().clone();
    let script: String = cases
        .iter()
        .map(|c| {
            format!(
                "contains({}, {}, regex: {}, ignore_case: {})\n",
                literal(text_of(&c["text"])),
                literal(text_of(&c["pattern"])),
                c["regex"],
                c["ignore"]
            )
        })
        .collect();
    let lines = printed(&script);
    assert_eq!(lines.len(), cases.len());
    // For the validation record: the answers are counted by the kind of text asked about, and
    // entered together below.
    let (mut ascii, mut other) = (0, 0);
    for (line, case) in lines.iter().zip(&cases) {
        assert_eq!(
            line,
            &case["out"].to_string(),
            "{} {} {} {}",
            case["text"],
            case["pattern"],
            case["regex"],
            case["ignore"]
        );
        let (text, pattern) = (text_of(&case["text"]), text_of(&case["pattern"]));
        if text.is_ascii() {
            ascii += 1;
        } else {
            other += 1;
        }
        // The boundaries R's file holds: nothing to look for, and nothing to look in.
        let literal = case["regex"] == false && case["ignore"] == false;
        let outcome = format!("{}, as R's grepl", case["out"]);
        if literal && pattern.is_empty() && text == "Hello, World" {
            edge("contains").edge("an empty text to look for", &outcome);
        } else if literal && pattern.is_empty() && text.is_empty() {
            edge("contains").edge("an empty text to look for in an empty text", &outcome);
        } else if literal && pattern == "-" && text.is_empty() {
            edge("contains").edge("an empty text to look in", &outcome);
        } else if literal && pattern == "." && text == "Hello, World" {
            edge("contains").edge(
                "a full stop to look for, with `regex:` left out",
                &format!("{}: it is a full stop and not any character", case["out"]),
            );
        }
    }
    let what = "whether the text holds the pattern, as a literal text and as a regular expression, with and without `ignore_case:`, as R's grepl";
    record("contains", "ASCII text").agreed(what, ascii);
    record("contains", "accented and non-Latin text").agreed(what, other);
}

#[test]
fn replace_agrees_with_r() {
    for case in reference()["replaces"].as_array().unwrap() {
        let lines = printed(&format!(
            "print(equal(replace({}, {}, {}, regex: {}), {}))\n",
            literal(text_of(&case["text"])),
            literal(text_of(&case["from"])),
            literal(text_of(&case["to"])),
            case["regex"],
            literal(text_of(&case["out"]))
        ));
        assert_eq!(
            lines,
            vec!["true"],
            "{} {} {}",
            case["text"],
            case["from"],
            case["to"]
        );
        let text = text_of(&case["text"]);
        record("replace", kind_of(text)).agreed(
            "the text with every match replaced, literal and by a regular expression, as R's gsub",
            1,
        );
        // The boundaries R's file holds.
        if text.is_empty() {
            edge("replace").edge("the empty text", "the empty text, as R's gsub");
        } else if case["out"] == case["text"] {
            edge("replace").edge(
                "a text that is not found",
                "the text as it was, as R's gsub",
            );
        } else if case["from"] == "." {
            edge("replace").edge(
                &format!("a full stop to replace, with `regex: {}`", case["regex"]),
                &format!("{}, as R's gsub", case["out"]),
            );
        }
    }
}

#[test]
fn extract_agrees_with_r() {
    for case in reference()["extracts"].as_array().unwrap() {
        let call = format!(
            "extract({}, {})",
            literal(text_of(&case["text"])),
            literal(text_of(&case["pattern"]))
        );
        let lines = if case["found"].as_bool().unwrap() {
            printed(&format!(
                "print(equal({call}, {}))\n",
                literal(text_of(&case["out"]))
            ))
        } else {
            printed(&format!("print(is_missing({call}))\n"))
        };
        assert_eq!(lines, vec!["true"], "{call}");
        let text = text_of(&case["text"]);
        record("extract", kind_of(text)).agreed(
            "the first match of the regular expression, or NA where R's regmatches finds none",
            1,
        );
        // The boundaries R's file holds.
        if text.is_empty() {
            edge("extract").edge("the empty text", "NA: R finds no match either");
        } else if !case["found"].as_bool().unwrap() {
            edge("extract").edge(
                "a pattern that matches nowhere",
                "NA: R finds no match either",
            );
        }
    }
}

#[test]
fn split_agrees_with_r() {
    for case in reference()["splits"].as_array().unwrap() {
        let pieces: Vec<String> = case["out"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| literal(text_of(p)))
            .collect();
        let lines = printed(&format!(
            "print(equal(split({}, {}), [{}]))\n",
            literal(text_of(&case["text"])),
            literal(text_of(&case["sep"])),
            pieces.join(", ")
        ));
        assert_eq!(lines, vec!["true"], "{} {}", case["text"], case["sep"]);
        let text = text_of(&case["text"]);
        record("split", kind_of(text)).agreed(
            "the pieces between the matches of the separator, as R's strsplit",
            1,
        );
        // The boundaries R's file holds.
        if pieces.len() == 1 {
            edge("split").edge(
                "a separator that is not in the text",
                "a list of the one text, as R's strsplit",
            );
        } else if text.starts_with(',') {
            edge("split").edge(
                "a separator at the start of the text",
                "an empty first piece, as R's strsplit",
            );
        }
    }
}

// ----- edge cases -----

#[test]
fn na_gives_na() {
    let lines = printed(
        "let na = to(NA, Str)\ncontains(na, \"a\")\ncontains(\"a\", na)\nreplace(na, \"a\", \"b\")\nreplace(\"a\", na, \"b\")\nreplace(\"a\", \"a\", na)\nextract(na, \"a\")\nextract(\"a\", na)\nsplit(na, \",\")\nsplit(\"a,b\", na)\n",
    );
    assert_eq!(
        lines,
        vec!["NA", "NA", "NA", "NA", "NA", "NA", "NA", "NA", "NA"]
    );
    edge("contains").edge("NA as the text, or as the pattern", "NA");
    edge("replace").edge(
        "NA as the text, as what to replace, or as what to put",
        "NA",
    );
    edge("extract").edge("NA as the text, or as the pattern", "NA");
    edge("split").edge("NA as the text, or as the separator", "NA");
}

#[test]
fn a_pattern_that_cannot_be_read_is_refused_by_name() {
    assert_eq!(
        error_code("contains(\"abc\", \"(ab\", regex: true)\n"),
        "Z0419"
    );
    assert_eq!(error_code("extract(\"abc\", \"*a\")\n"), "Z0419");
    assert_eq!(error_code("split(\"abc\", \"[a\")\n"), "Z0419");
    let (_, _, err) = go("contains(\"abc\", \"a(?=b)\", regex: true)\n");
    assert!(err.contains("look-around"), "{err}");
    let (_, _, err) = go("replace(\"abab\", \"(a)\\\\1\", \"x\", regex: true)\n");
    assert!(err.contains("back-reference"), "{err}");
    // A bad pattern is refused even where the text is NA, and a literal one is never read.
    assert_eq!(
        error_code("contains(to(NA, Str), \"(ab\", regex: true)\n"),
        "Z0419"
    );
    assert_eq!(printed("contains(\"x(ab\", \"(ab\")\n"), vec!["true"]);
    for function in ["contains", "extract", "split"] {
        edge(function).edge("a pattern that is no regular expression", "refused, Z0419");
    }
    edge("contains").edge(
        "a pattern with look-around",
        "refused, and the message names look-around",
    );
    edge("replace").edge(
        "a pattern with a back-reference",
        "refused, and the message names the back-reference",
    );
    edge("contains").edge(
        "a pattern that is no regular expression, asked of NA",
        "refused all the same, Z0419",
    );
    edge("contains").edge(
        "the same pattern with `regex:` left out",
        "looked for as it is written, and never read as an expression",
    );
}

#[test]
fn empty_matches_and_trailing_separators() {
    let lines = printed(
        "replace(\"abc\", \"\", \"-\", regex: true)\nreplace(\"abc\", \"x*\", \"-\", regex: true)\nprint(len(split(\"a,b,\", \",\")))\nprint(len(split(\",a\", \",\")))\nsplit(\"abc\", \"\")\nprint(len(split(\"\", \",\")))\nprint(len(extract(\"abc\", \"x*\")))\n",
    );
    assert_eq!(
        lines,
        vec!["-a-b-c-", "-a-b-c-", "3", "2", "a", "b", "c", "1", "0"]
    );
    assert_eq!(error_code("replace(\"abc\", \"\", \"-\")\n"), "Z0401");
    edge("replace").edge(
        "an expression that matches the empty text",
        "the new text between every two characters and at both ends: -a-b-c-",
    );
    edge("replace").edge("an empty literal text to replace", "refused, Z0401");
    edge("split").edge(
        "a separator at the end of the text, or at its start",
        "an empty piece there: `a,b,` gives three pieces and `,a` two",
    );
    edge("split").edge("an empty separator", "the characters, one to a piece");
    edge("split").edge("the empty text", "a list of one piece");
    edge("extract").edge(
        "an expression that matches the empty text",
        "the empty text, and not NA",
    );
}

#[test]
fn case_folding_is_simple() {
    let lines = printed(
        "contains(\"Stra\\u{df}e\", \"STRASSE\", ignore_case: true)\ncontains(\"Stra\\u{df}e\", \"stra\\u{df}e\", ignore_case: true)\ncontains(\"\\u{3a3}\\u{3af}\\u{3c3}\\u{3c5}\\u{3c6}\\u{3bf}\\u{3c2}\", \"\\u{3c3}\\u{3af}\\u{3a3}\", ignore_case: true)\ncontains(\"a.b\", \".\")\ncontains(\"ab\", \".\")\ncontains(\"ab\", \".\", regex: true)\n",
    );
    // `ß` folds to itself under simple folding, not to `ss`; a final sigma folds with the others.
    assert_eq!(
        lines,
        vec!["false", "true", "true", "true", "false", "true"]
    );
}

// ----- columns -----

#[test]
fn the_scalar_functions_apply_row_by_row() {
    let lines = printed(
        "let d = frame(code = [\"ab-1\", \"CD-22\", NA, \"ef-333\"])\nlet e = d.add(digits = extract(code, \"[0-9]+\"), letters = replace(code, \"[^a-z]\", \"\", regex: true), has_two = contains(code, \"2\"), cd = contains(code, \"cd\", ignore_case: true))\ne[\"digits\"]\ne[\"letters\"]\ne[\"has_two\"]\ne[\"cd\"]\nd.where(!is_missing(code) && contains(code, \"^[a-z]+-\\\\d$\", regex: true)).n_rows()\n",
    );
    assert_eq!(
        lines,
        vec![
            "Column<Str>: 4 values",
            "1",
            "22",
            "NA",
            "333",
            "Column<Str>: 4 values",
            "ab",
            "",
            "NA",
            "ef",
            "Column<Bool>: 4 values",
            "false",
            "true",
            "NA",
            "false",
            "Column<Bool>: 4 values",
            "false",
            "true",
            "NA",
            "false",
            "1",
        ]
    );
}

#[test]
fn split_takes_one_text() {
    let (code, _, err) = go("let d = frame(s = [\"a,b\", \"c\"])\nsplit(d[\"s\"], \",\")\n");
    assert_ne!(code, 0, "{err}");
    let lines = printed(
        "print(len([for v in [\"a,b\", \"c\"] { split(v, \",\") }]))\nprint(len([for v in [\"a,b\", \"c\"] { split(v, \",\") }][1]))\n",
    );
    assert_eq!(lines, vec!["2", "2"]);
}

// ----- every message -----

#[test]
fn every_message() {
    let scripts = [
        "contains(\"abc\", \"(ab\", regex: true)\n",
        "contains(\"abc\", \"a(?=b)\", regex: true)\n",
        "replace(\"abab\", \"(a)\\\\1\", \"x\", regex: true)\n",
        "extract(\"abc\", \"*a\")\n",
        "split(\"abc\", \"[a\")\n",
        "replace(\"abc\", \"\", \"-\")\n",
        "contains(\"abc\")\n",
        "contains(3, \"a\")\n",
        "split(frame(s = [\"a\"])[\"s\"], \",\")\n",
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

    /// Splitting on a literal separator and joining with it gives the text back; replacing a
    /// text by itself changes nothing; a text contains every slice of itself.
    #[test]
    fn round_trips_and_identities(s in "[a-c,]{0,10}", start in 1usize..4, len in 0usize..4) {
        let lit = literal(&s);
        let lines = printed(&format!(
            "print(equal(join(split({lit}, \",\"), sep: \",\"), {lit}))\nprint(equal(replace({lit}, \"a\", \"a\"), {lit}))\nprint(contains({lit}, slice({lit}, start: {start}, len: {len})))\nprint(equal(replace({lit}, \"[a-c]\", \"\", regex: true), replace(replace(replace({lit}, \"a\", \"\"), \"b\", \"\"), \"c\", \"\")))\n"
        ));
        prop_assert_eq!(&lines, &vec!["true".to_string(), "true".to_string(), "true".to_string(), "true".to_string()]);
    }
}
