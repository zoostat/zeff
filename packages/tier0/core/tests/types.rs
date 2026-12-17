//! The type functions (Language Reference, sections 3.7, "Conversion" and "Words and types", and
//! 4; release 0.4.0, step 4): `to`, `is` and `type_of` through the engine, on scalars and
//! columns; against R's conversions where the two sets of rules agree, the departures named; on
//! the edge-case datasets; with the round-trip properties; and every message as a snapshot.

use proptest::prelude::*;
use serde_json::Value as Json;
use zeff_testkit::{root, run};

/// Exit code, standard output and messages of a script run in the project of every dataset.
fn go(script: &str) -> (i32, String, String) {
    let outcome = run(script);
    (
        outcome.exit_code,
        outcome.output.stdout,
        outcome.output.stderr,
    )
}

/// The messages without the one note every import prints.
fn without_format_notes(stderr: &str) -> String {
    stderr
        .lines()
        .filter(|l| !l.contains(" read as CSV: "))
        // and the count of the missing codes, which the data package tests (release 0.11.0,
        // step 17)
        .filter(|l| !l.contains(" read as NA: "))
        .map(|l| format!("{l}\n"))
        .collect()
}

/// A script that prints each expression on its own line, and the lines it printed.
fn printed(expressions: &[String]) -> Vec<String> {
    let script: String = expressions
        .iter()
        .map(|e| format!("print({e})\n"))
        .collect();
    let (code, stdout, stderr) = go(&script);
    assert_eq!(code, 0, "{stderr}");
    stdout.lines().map(str::to_string).collect()
}

fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

fn r_reference() -> Json {
    let path = root().join("tests/reference/r/types.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

fn strings(value: &Json) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect()
}

/// A Zeff Float literal for a double, from R's 17-digit text.
fn literal(dec: &str) -> String {
    let x: f64 = dec.parse().unwrap();
    let text = format!("{x:?}");
    text.strip_suffix(".0").map_or(text.clone(), str::to_string)
}

/// The file R's conversions were written to.
const REFERENCE: &str = "r/types.json";

/// An entry of the validation record: a function of this file, against R, on a dataset.
fn record(function: &str, dataset: &str) -> zeff_validation::Check {
    zeff_validation::check(function, REFERENCE, dataset)
}

/// An entry held by the output stored with a test: `is` and `type_of` answer in the
/// language's own types, which no other program has.
fn stored(function: &str, dataset: &str) -> zeff_validation::Check {
    zeff_validation::check(function, zeff_validation::STORED, dataset)
}

// ----- reference: R's conversions, where the rules agree -----

#[test]
fn text_conversions_agree_with_r_where_the_rules_agree() {
    let json = r_reference();
    let texts = strings(&json["texts"]);
    let (r_int, r_float, r_bool) = (
        strings(&json["text_to_int"]),
        strings(&json["text_to_float"]),
        strings(&json["text_to_bool"]),
    );
    // Where Zeff's rule (a whole decimal or a Float literal of the language, spaces around it
    // ignored; `true` and `false` in any case) departs from R's: R reads hexadecimal and a
    // leading plus or a bare point, truncates a fraction to an integer, and does not trim text
    // given to as.logical.
    let int_departures = ["0x10", "2.5", "+5", ".5", "5."];
    let float_departures = ["0x10", "+5", ".5", "5."];
    let bool_departures = ["TRUE "];
    let expressions: Vec<String> = texts
        .iter()
        .flat_map(|t| {
            [
                format!("to(\"{t}\", Int)"),
                format!("to(\"{t}\", Float)"),
                format!("to(\"{t}\", Bool)"),
            ]
        })
        .collect();
    let lines = printed(&expressions);
    // For the validation record: the conversions that gave R's answer are counted, and each
    // departure from R, asserted for what Zeff gives there, is entered as an edge case.
    let (mut as_r_int, mut as_r_float, mut as_r_bool) = (0, 0, 0);
    let edge = record("to", "edge cases");
    for (i, text) in texts.iter().enumerate() {
        let (got_int, got_float, got_bool) = (&lines[3 * i], &lines[3 * i + 1], &lines[3 * i + 2]);
        if int_departures.contains(&text.as_str()) {
            assert_eq!(got_int, "NA", "{text:?} to Int");
            edge.edge(
                &format!("the text {text:?} to Int, which R reads as {}", r_int[i]),
                "NA: a whole decimal number is asked for",
            );
        } else {
            assert_eq!(got_int, &r_int[i], "{text:?} to Int");
            as_r_int += 1;
        }
        if float_departures.contains(&text.as_str()) {
            assert_eq!(got_float, "NA", "{text:?} to Float");
            edge.edge(
                &format!(
                    "the text {text:?} to Float, which R reads as {}",
                    r_float[i]
                ),
                "NA: a Float literal of the language is asked for",
            );
        } else {
            assert_eq!(got_float, &r_float[i], "{text:?} to Float");
            as_r_float += 1;
        }
        if bool_departures.contains(&text.as_str()) {
            assert_eq!(got_bool, "true", "{text:?} to Bool");
            edge.edge(
                &format!("the text {text:?} to Bool, which R reads as {}", r_bool[i]),
                "true: the spaces around the word are ignored",
            );
        } else {
            assert_eq!(got_bool, &r_bool[i], "{text:?} to Bool");
            as_r_bool += 1;
        }
        // Text that is no number, and a number too large for a Float, each as R has it.
        match text.as_str() {
            "abc" | "" => edge.edge(
                &format!("the text {text:?} to Int, Float and Bool"),
                "NA each time, as in R",
            ),
            "1e400" => edge.edge(
                "the text \"1e400\", beyond the largest Float",
                &format!("{got_float} as a Float and {got_int} as an Int, as in R"),
            ),
            _ => {}
        }
    }
    let twenty_texts = record("to", "the twenty texts of the reference");
    twenty_texts.agreed("text to Int, where the rules agree", as_r_int);
    twenty_texts.agreed("text to Float, where the rules agree", as_r_float);
    twenty_texts.agreed("text to Bool, where the rules agree", as_r_bool);
    // Bools to Int and to text.
    let bools = printed(&[
        "to(true, Int)".into(),
        "to(false, Int)".into(),
        "to(true, Str)".into(),
        "to(false, Str)".into(),
    ]);
    assert_eq!(bools, vec!["1", "0", "true", "false"]);
    assert_eq!(strings(&json["bool_to_int"]), vec!["1", "0"]);
    record("to", "true and false").same(
        "a Bool to Int",
        &bools[..2],
        &strings(&json["bool_to_int"])[..],
    );
    assert_eq!(
        strings(&json["bool_to_str"]),
        vec!["TRUE", "FALSE"],
        "R writes its Bools in capitals"
    );
}

#[test]
fn number_to_text_agrees_with_r_in_value_and_in_the_plain_cases_in_text() {
    let json = r_reference();
    let numbers = strings(&json["numbers"]);
    let r_text = strings(&json["number_to_str"]);
    let expressions: Vec<String> = numbers
        .iter()
        .map(|n| format!("to({}, Str)", literal(n)))
        .collect();
    let lines = printed(&expressions);
    // R writes 15 significant digits and `e+05`, `e+300`, `e-07`; Zeff the shortest text that reads
    // back to the same number. Both read back to the same double in every case, and the texts
    // agree wherever R's notation is the plain one.
    let plain = ["2.5", "2", "0", "0.1", "123456789012", "-7.25", "0.5"];
    let mut as_r = 0;
    for (i, number) in numbers.iter().enumerate() {
        let x: f64 = number.parse().unwrap();
        let zeff: f64 = lines[i].parse().unwrap();
        assert_eq!(zeff, x, "{number}: {}", lines[i]);
        let r: f64 = r_text[i].parse().unwrap();
        assert!(
            (r - x).abs() <= 1e-14 * x.abs(),
            "R's {} for {number}",
            r_text[i]
        );
        if plain.contains(&r_text[i].as_str()) {
            assert_eq!(lines[i], r_text[i]);
            as_r += 1;
        }
    }
    record("to", "the thirteen numbers of the reference").agreed(
        "a number to text, character for character where R writes it plainly",
        as_r,
    );
    record("to", "edge cases").edge(
        "a number R writes with 15 digits or an exponent (1/3, 1e15, 1e-07, 1e+05), to text",
        "the shortest text that reads back to the same number, where R's text reads back within 1e-14 of it",
    );
    // R's own reading of `1e300` is four units in the last place from the nearest double (the
    // harness of 0.2.0 records it), so its number, not the literal, is what Zeff is given here.
    assert_eq!(lines[3], literal(&numbers[3]));
    assert_eq!(lines[5], "0.3333333333333333");
    assert_eq!(lines[12], "100000");
}

// ----- edge cases: the datasets -----

#[test]
fn conversions_on_the_edge_case_datasets() {
    let script = "let na = import(\"data/all_na.csv\", types: {x: Str})\nto(na[\"x\"], Int)\n\
        let empty = import(\"data/empty.csv\")\nto(empty[\"x\"], Float)\n\
        let one = import(\"data/one_row.csv\")\nto(one[\"x\"], Str)\n\
        let b = import(\"data/bools.csv\")\nto(b[\"treated\"], Int)\nto(b[\"with_na\"], Str)\n\
        let inf = import(\"data/infinities.csv\")\nto(inf[\"both\"], Int)\nto(inf[\"both\"], Str)\n\
        let m = import(\"data/magnitudes.csv\")\nto(to(m[\"tiny\"], Str), Float) == m[\"tiny\"]\nto(m[\"offset\"], Str)\n\
        let u = import(\"data/unicode_labels.csv\")\nlet c = to(u[\"city\"], Category)\nc\nto(c, Int)\ntype_of(c)\n\
        to(\"99999999999999999999\", Int)\nto(\" 8 \", Int)\nto(\"  \", Float)\nto(\"NaN\", Float)\n";
    let (code, stdout, stderr) = go(script);
    assert_eq!(code, 0, "{stderr}");
    insta::assert_snapshot!(
        "edge_case_datasets",
        format!(
            "{stdout}--- messages ---\n{}",
            without_format_notes(&stderr)
        )
    );
    // For the validation record: the stored output holds what `to` gives on each of these
    // files, line for line.
    let edge = |dataset: &str| record("to", dataset);
    edge("all_na").edge("a text variable of NA only, to Int", "NA in every row");
    edge("empty").edge("a variable of no rows, to Float", "a column of no values");
    edge("one_row").edge("a variable of one row, to Str", "its one value as text");
    edge("infinities").edge(
        "Inf and -Inf, to Int and to Str",
        "NA with warning W0202 as an Int; the texts Inf and -Inf",
    );
    edge("bools").edge("NA among true and false, to Str", "NA stays NA");
    edge("magnitudes").edge(
        "numbers down to 5e-324 (tiny), to Str and back to Float",
        "equal to the numbers they were, in each of the twenty rows the output shows",
    );
}

// ----- properties -----

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(40)))]

    /// A Float to text and back is the same Float, to the bit, whatever its size.
    #[test]
    fn floats_round_trip_through_text(values in prop::collection::vec(prop::num::f64::NORMAL | prop::num::f64::SUBNORMAL | prop::num::f64::ZERO, 1..8)) {
        let expressions: Vec<String> = values
            .iter()
            .map(|x| {
                let text = format!("{x:?}");
                format!("to(to({text}, Str), Float) == {text}")
            })
            .collect();
        let lines = printed(&expressions);
        for (line, x) in lines.iter().zip(&values) {
            prop_assert_eq!(line, "true", "{:?}", x);
        }
    }

    /// An Int to text and back, and a Bool likewise, are themselves; a whole Float to Int is the Int.
    #[test]
    fn ints_and_bools_round_trip(values in prop::collection::vec(any::<i64>(), 1..8), flag in any::<bool>()) {
        let mut expressions: Vec<String> = values
            .iter()
            .map(|i| format!("to(to({i}, Str), Int) == {i}"))
            .collect();
        expressions.push(format!("to(to({flag}, Int), Bool) == {flag}"));
        expressions.push(format!("to(to({flag}, Str), Bool) == {flag}"));
        let small: Vec<i64> = values.iter().map(|i| i % 1_000_000).collect();
        for i in &small {
            expressions.push(format!("to({i}.0, Int) == {i}"));
        }
        for line in printed(&expressions) {
            prop_assert_eq!(line, "true");
        }
    }

    /// `type_of` and `is` agree with each other and with the column's type.
    #[test]
    fn type_of_and_is_agree(ints in prop::collection::vec(any::<i32>(), 1..5), text in "[a-z]{1,4}") {
        let list = ints.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(", ");
        let texts = ints.iter().map(|_| format!("\"{text}\"")).collect::<Vec<_>>().join(", ");
        let script = format!(
            "let f = frame(n = [{list}], t = [{texts}])\n\
             print(type_of(f[\"n\"]), f[\"n\"].is(Int), f[\"n\"].is(Column), f[\"n\"].is(Str), type_of(f), f.is(Frame), type_of({text:?}), {text:?}.is(Str), type_of([{list}]))\n"
        );
        let (code, stdout, stderr) = go(&script);
        prop_assert_eq!(code, 0, "{}", stderr);
        // Plain values share a line from release 0.8.0, step 8p.
        prop_assert_eq!(stdout, "Column<Int> true true false Frame true Str true List<Int>\n");
    }
}

// ----- is and type_of on every kind of value -----

#[test]
fn is_and_type_of_name_every_kind_of_value() {
    let script = "let w = import(\"data/wages.csv\")\nlet x = 3\nlet d = dist.normal()\nlet t = w.describe()\nlet c = to(w[\"name\"], Category)\n\
        print(type_of(x), type_of(2.5), type_of(\"a\"), type_of(true), type_of(NA), type_of(w), type_of(w[\"wage\"]), type_of(c), type_of(t), type_of(d), type_of([1, 2]), type_of([1, 2.5, NA]), type_of({a: 1}), type_of([1 => \"one\"]), type_of(Int))\n\
        print(x.is(Int), x.is(Float), x.is(Any), 2.5.is(Float), \"a\".is(Str), true.is(Bool), NA.is(Int), NA.is(Any), w.is(Frame), w.is(Column), w[\"wage\"].is(Float), w[\"wage\"].is(Int), w[\"wage\"].is(Column), c.is(Category), c.is(Column), t.is(Table), d.is(Distribution), [1].is(List), {a: 1}.is(Record), [1 => 2].is(Mapping), Int.is(Type), x.is(Failed), x.is(Result))\n";
    let (code, stdout, stderr) = go(script);
    assert_eq!(code, 0, "{stderr}");
    insta::assert_snapshot!("is_and_type_of", stdout);
    // For the validation record: the stored output holds each answer, word for word.
    stored("type_of", "a value of every kind")
        .agreed("the name of the type of each of fifteen values", 15);
    stored("is", "a value of every kind").agreed(
        "whether each of twenty-three pairs of a value and a type agree",
        23,
    );
    // The counts entered above are those of the output: fifteen names, of which
    // `Mapping<Int, Str>` is written with a space of its own, and twenty-three answers.
    assert_eq!(stdout.lines().next().unwrap().split(' ').count(), 16);
    assert_eq!(stdout.lines().nth(1).unwrap().split(' ').count(), 23);
}

/// `is` and `type_of` on a second set of values, those a regression of the shipped wages
/// gives, and at their boundaries. The outputs are those written here.
#[test]
fn is_and_type_of_on_the_results_of_a_regression_and_at_the_boundaries() {
    let script = "let w = dataset(wages)\nlet m = w.reg(log(wage) ~ educ)\n\
        print(type_of(m), type_of(m.coef(educ)), type_of(w.n_rows()), type_of(w[\"industry\"]), type_of(w.head(2)))\n\
        print(m.is(RegFit), m.is(Result), m.is(Frame), m.coef(educ).is(Float), w[\"industry\"].is(Category), w[\"industry\"].is(Str))\n";
    let (code, stdout, stderr) = go(script);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        stdout,
        "RegFit Float Int Column<Category> Frame\ntrue true false true true false\n"
    );
    stored("type_of", "a regression of wages and what is read from it").agreed(
        "the type of the fit, of a coefficient, of a count, of a category and of a frame",
        5,
    );
    stored("is", "a regression of wages and what is read from it").agreed(
        "the fit is a RegFit and a Result and no Frame; a category is a Category and no Str",
        6,
    );
    // `NA` has no type but its own and is of any; a converted `NA` is still `NA`.
    let (code, stdout, stderr) = go(
        "let x = 3\nprint(NA.is(Int), NA.is(Any), x.is(Any), x.is(Failed))\nprint(type_of(NA), type_of(to(NA, Int)), type_of([NA, NA]))\n",
    );
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(stdout, "false true true false\nNA NA List\n");
    let is = stored("is", "edge cases");
    is.edge("NA asked whether it is an Int", "false");
    is.edge("NA, and a number, asked whether they are Any", "true");
    is.edge("a number asked whether it is Failed", "false");
    let type_of = stored("type_of", "edge cases");
    type_of.edge("NA, and NA converted to Int", "NA");
    type_of.edge("a list of NA only", "List, with no type of its items");
    for (function, case, script, code, phrase) in [
        (
            "is",
            "a number where the type is asked for",
            "let x = 3\nx.is(4)\n",
            "Z0401",
            "`type` of `is` must be a Type",
        ),
        (
            "is",
            "no type to ask about",
            "let x = 3\nx.is()\n",
            "Z0406",
            "`is` needs `type`",
        ),
        (
            "type_of",
            "an empty list written alone",
            "type_of([])\n",
            "Z0219",
            "`[]` alone has no type",
        ),
        (
            "type_of",
            "a statement that gives no value",
            "type_of(print(1))\n",
            "Z0206",
            "this gives no value, so it cannot be passed",
        ),
    ] {
        let (exit, _, stderr) = go(script);
        assert_eq!(exit, 1, "{script}\n{stderr}");
        assert!(
            stderr.contains(&format!("error[{code}]")),
            "{script}\n{stderr}"
        );
        assert!(stderr.contains(phrase), "{script}\n{stderr}");
        stored(function, "edge cases").edge(case, &format!("refused, {code}: {phrase}"));
    }
}

/// The boundaries of `to`, each asserted by its exit code, its code and its reason and entered
/// in the validation record as an edge case: a conversion that cannot be made of a value gives
/// `NA` with a warning, and one that is not defined for a type is refused. The stored output
/// below holds their every word.
#[test]
fn the_boundaries_of_to_say_their_code_and_their_reason() {
    for (case, script, exit, code, phrase) in [
        (
            "a number with a fraction, to Int",
            "to(2.5, Int)\n",
            0,
            "warning[W0202]",
            "2.5 has a fraction, so to(Int) gave NA",
        ),
        (
            "text with a comma in the number, to Float",
            "to(\"1,000\", Float)\n",
            0,
            "warning[W0203]",
            "\"1,000\" could not be converted to Float and became NA",
        ),
        (
            "a number that is neither 0 nor 1, to Bool",
            "to(7, Bool)\n",
            0,
            "warning[W0203]",
            "7 could not be converted to Bool and became NA",
        ),
        (
            "a whole number too large for an Int, as text",
            "to(\"99999999999999999999\", Int)\n",
            0,
            "warning[W0203]",
            "\"99999999999999999999\" could not be converted to Int and became NA",
        ),
        (
            "a number, to Date",
            "to(3, Date)\n",
            1,
            "error[Z0401]",
            "to(Date) is not defined for an Int",
        ),
        (
            "a single text, to Category",
            "to(\"a\", Category)\n",
            1,
            "error[Z0401]",
            "to(Category) needs a column, not a single value",
        ),
        (
            "a list",
            "to([1, 2], Int)\n",
            1,
            "error[Z0401]",
            "to(Int) is not defined for a List<Int>",
        ),
        (
            "no type to convert to",
            "to(3)\n",
            1,
            "error[Z0406]",
            "`to` needs `type`",
        ),
    ] {
        let (found, stdout, stderr) = go(script);
        assert_eq!(found, exit, "{script}\n{stderr}");
        assert!(stderr.contains(code), "{script}\n{stderr}");
        assert!(stderr.contains(phrase), "{script}\n{stderr}");
        let outcome = if exit == 0 {
            assert_eq!(stdout, "NA\n", "{script}");
            "NA"
        } else {
            "refused"
        };
        let code = code
            .trim_start_matches("error[")
            .trim_start_matches("warning[")
            .trim_end_matches(']');
        record("to", "edge cases").edge(case, &format!("{outcome}, {code}: {phrase}"));
    }
    // `NA` converts to `NA` of any type, and nothing is said.
    let (code, stdout, stderr) = go("to(NA, Int)\nto(NA, Str)\n");
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(stdout, "NA\nNA\n");
    record("to", "edge cases").edge("NA, to Int and to Str", "NA, with no warning");
}

// ----- every message -----

#[test]
fn every_message() {
    let scripts = [
        "to(2.5, Int)\n",
        "to(Inf, Int)\n",
        "to(\"1,000\", Float)\n",
        "to(7, Bool)\n",
        "to(\"yes\", Bool)\n",
        "to(\"99999999999999999999\", Int)\n",
        "to(NA, Int)\n",
        "let w = import(\"data/wages_large.csv\")\nto(w[\"region\"], Int)\n",
        "let w = import(\"data/wages_large.csv\")\nto(w[\"wage\"], Int)\n",
        "let w = import(\"data/wages_large.csv\")\nto(w[\"wage\"], Bool)\n",
        "let w = import(\"data/wages.csv\")\nto(w, Int)\n",
        "to(3, Date)\n",
        "to(\"2026-10-23\", DateTime)\n",
        "to(\"a\", Category)\n",
        "to([1, 2], Int)\n",
        "to(3, 4)\n",
        "let x = 3\nx.is(4)\n",
        "type_of(print(1))\n",
        "to(3)\n",
    ];
    let mut all = String::new();
    for script in scripts {
        let (code, stdout, stderr) = go(script);
        all.push_str(&format!(
            "> {script}{stdout}{}[exit {code}]\n\n",
            without_format_notes(&stderr)
        ));
    }
    insta::assert_snapshot!("every_message", all);
}
