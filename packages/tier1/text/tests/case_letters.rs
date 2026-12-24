//! `upper` and `lower` on the letters whose full case mapping is longer than one character
//! (release 0.11.0, step 64d; open decision #418, A2). Unicode's simple mapping, which the
//! pages promise, takes `İ` to `i` and the Greek small letters with a subscript iota to their
//! capitals, `ᾀ` to `ᾈ`, where the engine had left them as they were. Here: R's `toupper` and
//! `tolower` on sixteen awkward texts (`tests/reference/r/case_letters.json`), and the cases
//! of the audit through a script. The test of every character against the Unicode Character
//! Database is the text package's own, beside the mapping.

use serde_json::Value as Json;
use zeff_testkit::{root, run};

const REFERENCE: &str = "r/case_letters.json";

/// A text from its code points in hexadecimal, `None` for R's `NA`.
fn from_points(points: &str) -> Option<String> {
    (points != "NA").then(|| {
        points
            .split(' ')
            .map(|code| char::from_u32(u32::from_str_radix(code, 16).unwrap()).unwrap())
            .collect()
    })
}

/// A Zeff literal for a text, every character outside printable ASCII escaped, or `NA`.
fn literal(text: Option<&str>) -> String {
    let Some(text) = text else {
        return "to(NA, Str)".to_string();
    };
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

#[test]
fn rs_toupper_and_tolower_on_sixteen_awkward_texts() {
    let text = std::fs::read_to_string(root().join("tests/reference/r/case_letters.json")).unwrap();
    let reference: Json = serde_json::from_str(&text).unwrap();
    let cases = reference["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 16);
    let field = |case: &Json, name: &str| from_points(case[name].as_str().unwrap());
    let mut script = String::new();
    for case in cases {
        let s = literal(field(case, "text").as_deref());
        for (function, name) in [("upper", "upper"), ("lower", "lower")] {
            let want = field(case, name);
            script.push_str(&match want {
                // A missing text stays missing.
                None => format!("print(is_missing({function}({s})))\n"),
                Some(want) => format!(
                    "print(equal({function}({s}), {}))\n",
                    literal(Some(want.as_str()))
                ),
            });
        }
    }
    let outcome = run(&script);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let printed: Vec<&str> = outcome.output.stdout.lines().collect();
    assert_eq!(printed.len(), 32);
    for (case, answers) in cases.iter().zip(printed.chunks(2)) {
        let what = case["text"].as_str().unwrap();
        for (function, answer) in ["upper", "lower"].into_iter().zip(answers) {
            assert_eq!(*answer, "true", "{function} of {what}");
            let r = if function == "upper" {
                "toupper"
            } else {
                "tolower"
            };
            zeff_validation::check(function, REFERENCE, "awkward letters").agreed(
                &format!(
                    "the text {} as R's {r}",
                    if function == "upper" {
                        "in capitals"
                    } else {
                        "in small letters"
                    }
                ),
                1,
            );
        }
    }
}

/// The audit's cases, through a script as a user writes them, with the letters the full
/// mapping would lengthen and the simple one leaves.
#[test]
fn the_audits_letters() {
    let outcome = run("print(lower(\"\u{130}stanbul\"))\n\
         print(upper(\"\u{1f80}\"))\n\
         print(upper(\"\u{1ff3}\"))\n\
         print(upper(\"\u{1fb3}\u{1fc3}\"))\n\
         print(upper(\"\u{1f88}\"))\n\
         print(lower(\"\u{1f88}\"))\n\
         print(upper(\"Stra\u{df}e \u{fb01}\u{149}\"))\n\
         print(n_chars(lower(\"\u{130}\u{130}\")))\n");
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert_eq!(
        outcome.output.stdout,
        "istanbul\n\u{1f88}\n\u{1ffc}\n\u{1fbc}\u{1fcc}\n\u{1f88}\n\u{1f80}\nSTRA\u{df}E \u{fb01}\u{149}\n2\n"
    );
    for (what, got) in [
        ("İ, whose full lower case is two characters", "i"),
        ("ᾀ, whose full upper case is two characters", "ᾈ"),
    ] {
        let function = if got == "i" { "lower" } else { "upper" };
        zeff_validation::check(function, REFERENCE, "edge cases").edge(what, got);
    }
}
