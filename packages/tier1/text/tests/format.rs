//! `format` (release 0.6.0, step 5; Language Reference 3.8 "Printing" and "Time", 3.7 "Columns
//! and scalars"): numbers to a number of decimals and with a thousands separator, dates and
//! times by a pattern, against R's `sprintf`, `formatC` and `format` (`tests/reference/r/
//! format.json`), exactly; the edge cases and the column forms; every message; and the
//! properties of the decimals and the grouping.
//!
//! What is compared with R and what is asserted at a boundary is entered in the validation
//! record as it is asserted (release 0.10.0, step 46). A number that R's file holds as text is
//! compared as text, character for character, which is the comparison of an exact function.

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

/// A script that prints each expression on its own line; the lines it printed and its messages.
fn printed(expressions: &[String]) -> (Vec<String>, String) {
    let script: String = expressions
        .iter()
        .map(|e| format!("print({e})\n"))
        .collect();
    let (code, stdout, stderr) = go(&script);
    assert_eq!(code, 0, "{script}\n{stderr}");
    (stdout.lines().map(str::to_string).collect(), stderr)
}

fn reference() -> Json {
    let path = root().join("tests/reference/r/format.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

/// A Zeff Float literal for R's 17-digit text of a double.
fn literal(dec: &str) -> String {
    let x: f64 = dec.parse().unwrap();
    let text = format!("{x:?}");
    if text.contains('e') || text.contains('.') {
        text
    } else {
        format!("{text}.0")
    }
}

fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

/// The file R's answers were written to, as the validation record names it.
const REFERENCE: &str = "r/format.json";

/// An entry of the validation record: `format` against R, on a dataset.
fn record(dataset: &str) -> zeff_validation::Check {
    zeff_validation::check("format", REFERENCE, dataset)
}

// ----- reference: R -----

#[test]
fn decimals_agree_with_sprintf() {
    let json = reference();
    let cases = json["fixed"].as_array().unwrap();
    let expressions: Vec<String> = cases
        .iter()
        .map(|c| {
            format!(
                "format({}, digits: {})",
                literal(c["x"].as_str().unwrap()),
                c["digits"]
            )
        })
        .collect();
    let (lines, stderr) = printed(&expressions);
    assert_eq!(stderr, "");
    // For the validation record: the texts that are R's, character for character, are counted;
    // those where the engine departs from R by design are entered as an edge case and not
    // as an agreement.
    let (mut agreed, mut unsigned) = (0, 0);
    for (i, c) in cases.iter().enumerate() {
        // R writes a negative zero as `-0`; the engine drops the sign (section 3.8).
        let r = c["out"].as_str().unwrap();
        let want = if r.starts_with('-') && r[1..].chars().all(|ch| ch == '0' || ch == '.') {
            &r[1..]
        } else {
            r
        };
        assert_eq!(
            lines[i], want,
            "format({}, digits: {})",
            c["x"], c["digits"]
        );
        if want == r {
            agreed += 1;
        } else {
            unsigned += 1;
        }
    }
    record("twenty numbers, each to nought to six decimals").agreed(
        "the number written to `digits:` decimals, as R's sprintf",
        agreed,
    );
    assert!(
        unsigned > 0,
        "the reference holds a number that rounds to -0"
    );
    record("edge cases").edge(
        "a negative number that rounds to nought (-0.0001 to three decimals or fewer)",
        "written without its sign, as 0.000, where R's sprintf writes -0.000 (section 3.8)",
    );
}

#[test]
fn separators_agree_with_formatc() {
    let json = reference();
    let cases = json["marks"].as_array().unwrap();
    let expressions: Vec<String> = cases
        .iter()
        .flat_map(|c| {
            [
                format!("format({}, big_mark: \",\")", c["n"]),
                format!("format({}, big_mark: \" \")", c["n"]),
            ]
        })
        .collect();
    let (lines, stderr) = printed(&expressions);
    assert_eq!(stderr, "");
    for (i, c) in cases.iter().enumerate() {
        assert_eq!(lines[2 * i], c["comma"].as_str().unwrap(), "{}", c["n"]);
        assert_eq!(lines[2 * i + 1], c["space"].as_str().unwrap(), "{}", c["n"]);
        // The boundaries R's file holds: a number too short to group, and a sign.
        let n = c["n"].as_i64().unwrap();
        if (0..1000).contains(&n) {
            record("edge cases").edge(
                "`big_mark:` on a number below a thousand",
                "no separator, as R's formatC",
            );
        } else if n == -1_234_567 {
            record("edge cases").edge(
                "`big_mark:` on a negative number",
                "the sign, then the groups of three: -1,234,567, as R's formatC",
            );
        }
    }
    record("nine whole numbers, with a comma and with a space between the thousands").agreed(
        "the number grouped in threes by `big_mark:`, as R's formatC",
        2 * cases.len(),
    );
}

#[test]
fn patterns_agree_with_format() {
    let json = reference();
    let dates = json["dates"].as_array().unwrap();
    let expressions: Vec<String> = dates
        .iter()
        .map(|c| {
            format!(
                "format(date(\"{}\"), pattern: \"{}\")",
                c["d"].as_str().unwrap(),
                c["pattern"].as_str().unwrap()
            )
        })
        .collect();
    let (lines, stderr) = printed(&expressions);
    assert_eq!(stderr, "");
    for (i, c) in dates.iter().enumerate() {
        assert_eq!(
            lines[i],
            c["out"].as_str().unwrap(),
            "{} by {}",
            c["d"],
            c["pattern"]
        );
        if c["pattern"] == "%H:%M:%S" {
            record("edge cases").edge(
                "the time of day asked of a date (`pattern: \"%H:%M:%S\"`)",
                "midnight, 00:00:00, as R's format",
            );
        }
    }
    record("seven dates, each by ten patterns")
        .agreed("the date written by `pattern:`, as R's format", dates.len());
    let times = json["times"].as_array().unwrap();
    let expressions: Vec<String> = times
        .iter()
        .map(|c| {
            format!(
                "format(datetime(\"{}\"), pattern: \"{}\")",
                c["t"].as_str().unwrap(),
                c["pattern"].as_str().unwrap()
            )
        })
        .collect();
    let (lines, stderr) = printed(&expressions);
    assert_eq!(stderr, "");
    for (i, c) in times.iter().enumerate() {
        assert_eq!(
            lines[i],
            c["out"].as_str().unwrap(),
            "{} by {}",
            c["t"],
            c["pattern"]
        );
    }
    record("three dates and times, each by four patterns").agreed(
        "the date and time written by `pattern:`, as R's format",
        times.len(),
    );
}

// ----- edge cases and columns -----

#[test]
fn edge_cases_and_columns() {
    let script = r#"format(0)
format(0.0, digits: 2)
format(-0.0, digits: 2)
format(1e16, digits: 1)
format(1e16)
format(1e-7, digits: 3)
format(1e-7)
format(123456789012345678, big_mark: ",")
format(-1234567.5, digits: 0, big_mark: ",")
format(1 / 3, digits: 20)
format(42)
format(42, digits: 0)
format(date("2026-10-16"))
format(datetime("2026-10-16T09:05:07.25"))
format(date("0001-01-01"), pattern: "%Y|%y|%j|%a")
format(date("9999-12-31"), pattern: "%A %d %B %Y")
format(date("2026-10-16"), pattern: "100%% on %d/%m")
format(date("2026-10-16"), pattern: "no directive")
format(2.5, digits: 0)
format(3.5, digits: 0)
format(1234.5678, digits: 2).len()
let f = frame(x = [1250.5, 980, NA], n = [1000000, 7, 42], d = [date("2026-01-05"), date("2024-02-29"), NA])
f.add(a = format(x, digits: 2, big_mark: ","), b = format(n, big_mark: " "), c = format(d, pattern: "%b %Y"), e = format(x))
"#;
    let (code, stdout, stderr) = go(script);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stderr, "");
    insta::assert_snapshot!("edge_cases", stdout);
}

/// The plain boundaries of `format`, each asserted by what is printed or by its code and its
/// reason: the stored outputs above and below hold their every character, and the validation
/// record needs them said.
#[test]
fn the_boundaries_say_their_code_and_their_reason() {
    let values: [(&str, &[&str], &[&str], &str); 6] = [
        ("NA", &["format(NA)"], &["NA"], "NA"),
        (
            "NA with `digits:`",
            &["format(to(NA, Float), digits: 2)"],
            &["NA"],
            "NA",
        ),
        (
            "a missing date with `pattern:`",
            &["format(to(NA, Date), pattern: \"%Y\")"],
            &["NA"],
            "NA",
        ),
        (
            "nought to two decimals, and minus nought",
            &["format(0.0, digits: 2)", "format(-0.0, digits: 2)"],
            &["0.00", "0.00"],
            "0.00 for both: nought has no sign",
        ),
        (
            "a half, to no decimals (2.5 and 3.5)",
            &["format(2.5, digits: 0)", "format(3.5, digits: 0)"],
            &["2", "4"],
            "2 and 4: a tie that the number holds exactly goes to the even digit",
        ),
        (
            "twenty decimals, the most there are",
            &["format(1 / 3, digits: 20)"],
            &["0.33333333333333331483"],
            "the digits of the number as it is stored, 0.33333333333333331483",
        ),
    ];
    for (case, expressions, wanted, outcome) in values {
        let expressions: Vec<String> = expressions.iter().map(|e| e.to_string()).collect();
        let (lines, stderr) = printed(&expressions);
        assert_eq!(stderr, "", "{expressions:?}");
        assert_eq!(lines, wanted, "{expressions:?}");
        record("edge cases").edge(case, outcome);
    }
    for (case, script, code, phrase) in [
        (
            "a text and no number or date",
            "format(\"text\")\n",
            "Z0401",
            "`x` of `format` must be an Int, Float, Date or DateTime",
        ),
        (
            "more than twenty decimals",
            "format(3.14, digits: 21)\n",
            "Z0401",
            "`digits:` of `format` is a count of decimal places from 0 to 20",
        ),
        (
            "`digits:` on a date",
            "format(date(\"2026-10-16\"), digits: 2)\n",
            "Z0401",
            "`digits:` of `format` does not apply to a Date",
        ),
        (
            "an empty pattern",
            "format(date(\"2026-10-16\"), pattern: \"\")\n",
            "Z0409",
            "the format is empty",
        ),
        (
            "a directive no date has (%Q)",
            "format(date(\"2026-10-16\"), pattern: \"%Q\")\n",
            "Z0409",
            "`%Q` is not a directive of a date format",
        ),
        (
            "`pattern:` beside `digits:`",
            "format(3.14, digits: 2, pattern: \"%Y\")\n",
            "Z0410",
            "`format` takes `pattern:` for a date or `digits:` for a number, not both",
        ),
    ] {
        let (exit, _, stderr) = go(script);
        assert_eq!(exit, 1, "{script}\n{stderr}");
        assert!(
            stderr.contains(&format!("error[{code}]")),
            "{script}\n{stderr}"
        );
        assert!(stderr.contains(phrase), "{script}\n{stderr}");
        record("edge cases").edge(case, &format!("refused, {code}: {phrase}"));
    }
}

#[test]
fn every_message() {
    let scripts = [
        "format(date(\"2026-10-16\"), digits: 2)\n",
        "format(date(\"2026-10-16\"), big_mark: \",\")\n",
        "format(3.14, pattern: \"%Y\")\n",
        "format(date(\"2026-10-16\"), pattern: \"%Q\")\n",
        "format(date(\"2026-10-16\"), pattern: \"%Y %\")\n",
        "format(date(\"2026-10-16\"), pattern: \"\")\n",
        "format(3.14, digits: 2, pattern: \"%Y\")\n",
        "format(date(\"2026-10-16\"), big_mark: \",\", pattern: \"%Y\")\n",
        "format(3.14, digits: -1)\n",
        "format(3.14, digits: 21)\n",
        "format(3.14, big_mark: \"\")\n",
        "format(\"text\")\n",
        "format(true)\n",
        "format(3.14, digits: 2.5)\n",
        "let f = frame(d = [date(\"2026-10-16\")])\nf.add(t = format(d, digits: 1))\n",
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
    #![proptest_config(ProptestConfig::with_cases(property_cases(32)))]

    /// The decimals are the count asked; the text reads back within half a unit of the last
    /// place (plus the number's own spacing, which a twelve-digit number lacks at the fourth
    /// decimal); the separators come out to the plain text; the ISO pattern is the ISO text.
    #[test]
    fn decimals_and_separators(
        x in -1e12f64..1e12,
        digits in 0u32..=8,
        days in -700_000i32..=2_900_000,
    ) {
        let literal = {
            let t = format!("{x:?}");
            if t.contains('e') || t.contains('.') { t } else { format!("{t}.0") }
        };
        let text = zeff_dates::format_iso_date(days);
        let script = format!(
            "let t = format({literal}, digits: {digits})\nprint(t)\nprint(abs(to(t, Float) - {literal}) <= 0.5 * 10 ^ (-{digits}) + abs({literal}) * 1e-15)\nprint(format({literal}, digits: {digits}, big_mark: \",\"))\nprint(format(date(\"{text}\"), pattern: \"%Y-%m-%d\") == to(date(\"{text}\"), Str))\nprint(len(format(date(\"{text}\"), pattern: \"%j\")))\n"
        );
        let (code, stdout, stderr) = go(&script);
        prop_assert_eq!(code, 0, "{}", stderr);
        prop_assert_eq!(stderr, "");
        let lines: Vec<&str> = stdout.lines().collect();
        let after_point = lines[0].split_once('.').map_or(0, |(_, f)| f.len());
        prop_assert_eq!(after_point, digits as usize);
        prop_assert_eq!(lines[1], "true");
        prop_assert_eq!(lines[2].replace(',', ""), lines[0]);
        prop_assert_eq!(lines[3], "true");
        prop_assert_eq!(lines[4], "3");
    }
}
