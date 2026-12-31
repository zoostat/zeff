//! `is_missing`, `coalesce`, `warn` and `error` (Language Reference, sections 3.7, 4.1 and 5.4)
//! through the engine: scalars, columns, the joining of types, the edge-case datasets, every
//! message as a snapshot, and a property of `coalesce`. `print`, which the tests of the others
//! lean on, has what it writes held here too.

use proptest::prelude::*;
use zeff_testkit::run;

fn go(script: &str) -> (i32, String, String) {
    let outcome = run(script);
    (
        outcome.exit_code,
        outcome.output.stdout,
        outcome.output.stderr,
    )
}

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

/// An entry of the validation record. No other program has these functions as the language
/// defines them, so each is held by the output written in its test or stored beside it.
fn stored(function: &str, dataset: &str) -> zeff_validation::Check {
    zeff_validation::check(function, zeff_validation::STORED, dataset)
}

fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

#[test]
fn is_missing_and_coalesce_on_scalars() {
    let (code, stdout, stderr) = go(
        "is_missing(NA)\nis_missing(0)\nis_missing(\"\")\nis_missing(false)\nis_missing(1 / 0)\n\
         coalesce(NA, 2)\ncoalesce(1, 2)\ncoalesce(NA, NA, \"none\")\ncoalesce(NA, NA)\ncoalesce(NA, 2.5, 3)\ncoalesce(1, 2.5) + 9223372036854775000\ncoalesce(false, true)\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        stdout,
        "true\nfalse\nfalse\nfalse\nfalse\n2\n1\nnone\nNA\n2.5\n9.223372e+18\nfalse\n"
    );
    stored("is_missing", "single values").agreed("NA, 0, an empty text, false and Inf", 5);
    stored("coalesce", "single values").agreed(
        "the first value that is not NA, of two and of three, with Int and Float joined as Float",
        7,
    );
    let edge = stored("is_missing", "edge cases");
    edge.edge(
        "nought, an empty text and false",
        "false: only NA is missing",
    );
    edge.edge("Inf, from a division by nought", "false");
    let edge = stored("coalesce", "edge cases");
    edge.edge("every value NA", "NA");
    edge.edge(
        "the first value present is false",
        "false, which is a value",
    );
    assert!(
        stderr.starts_with("warning[W0204]: division by zero gave Inf (line 5)"),
        "{stderr}"
    );
}

#[test]
fn is_missing_and_coalesce_on_columns() {
    let (code, stdout, stderr) = go(
        "let w = import(\"data/wages.csv\")\nis_missing(w[\"hours\"])\nis_missing(w[\"wage\"])\ncoalesce(w[\"hours\"], 0)\ncoalesce(w[\"hours\"], w[\"wage\"])\ncoalesce(w[\"hours\"], 0.5)\n\
         let a = import(\"data/all_na.csv\", types: {x: Float, y: Int, z: Str})\nis_missing(a[\"z\"])\ncoalesce(a[\"x\"], a[\"y\"])\ncoalesce(a[\"z\"], \"none\")\ncoalesce(a[\"x\"], a[\"y\"], 7)\n\
         let e = import(\"data/empty.csv\", types: {x: Float, y: Bool})\nis_missing(e[\"y\"])\ncoalesce(e[\"x\"], 1)\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        stdout,
        "Column<Bool>: 3 values\n[1] false  false  true\n\
         Column<Bool>: 3 values\n[1] false  false  false\n\
         Column<Int>: 3 values\n[1] 40 35  0\n\
         Column<Float>: 3 values\n[1] 40.0 35.0 31.2\n\
         Column<Float>: 3 values\n[1] 40.0 35.0  0.5\n\
         Column<Bool>: 3 values\n[1] true  true  true\n\
         Column<Float>: 3 values\n[1] NA NA NA\n\
         Column<Str>: 3 values\n[1] \"none\"  \"none\"  \"none\"\n\
         Column<Float>: 3 values\n[1] 7 7 7\n\
         Column<Bool>: 0 values\n\
         Column<Float>: 0 values\n"
    );
    stored("is_missing", "wages").agreed("hours, which has one NA, and wage, which has none", 2);
    stored("is_missing", "all_na").agreed("a variable of NA only: true in every row", 1);
    stored("is_missing", "empty").edge("a variable of no rows", "a column of no values");
    stored("coalesce", "wages").agreed(
        "hours filled with a number, with the wage of the row, and with a Float",
        3,
    );
    stored("coalesce", "all_na").agreed(
        "two variables of NA only, a text variable filled, and a third value that fills all",
        3,
    );
    stored("coalesce", "all_na").edge("every variable NA in every row", "NA in every row");
    stored("coalesce", "empty").edge("a variable of no rows", "a column of no values");
    assert_eq!(without_format_notes(&stderr), "");
}

#[test]
fn coalesce_refuses_types_that_do_not_join() {
    let mut all = String::new();
    for script in [
        "coalesce(1, \"a\")\n",
        "coalesce(NA, true, 2)\n",
        "let w = import(\"data/wages.csv\")\ncoalesce(w[\"hours\"], \"none\")\n",
        "coalesce(1)\n",
        "is_missing([1, NA])\n",
    ] {
        let (code, _, stderr) = go(script);
        assert_eq!(code, 1, "{script}");
        all.push_str(&without_format_notes(&stderr));
        all.push('\n');
    }
    assert_eq!(all.matches("error[Z0214]").count(), 3, "{all}");
    assert!(all.contains("error[Z0406]: `coalesce` needs `b`"), "{all}");
    assert!(
        all.contains("error[Z0401]: `x` of `is_missing` must be a Bool, Int, Float, Str, Date or DateTime, but this is a List<Int>"),
        "{all}"
    );
    insta::assert_snapshot!("coalesce_type_errors", all);
    let edge = stored("coalesce", "edge cases");
    edge.edge(
        "values of two types that do not join (an Int and a Str, a Bool and an Int, a column and a Str)",
        "refused, Z0214: `coalesce` needs values of one type",
    );
    edge.edge("one value only", "refused, Z0406: `coalesce` needs `b`");
    stored("is_missing", "edge cases").edge(
        "a list",
        "refused, Z0401: `x` of `is_missing` must be a Bool, Int, Float, Str, Date or DateTime",
    );
}

#[test]
fn warn_prints_and_carries_on_and_error_stops() {
    let (code, stdout, stderr) =
        go("print(1)\nwarn(\"fewer than 30 rows\")\nprint(2)\nwarn(\"again\")\n");
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, "1\n2\n");
    assert_eq!(
        stderr,
        "warning: fewer than 30 rows (line 2)\nwarning: again (line 4)\n"
    );
    stored("warn", "two warnings between two prints").agreed(
        "each warning word for word with its line, and the script carried on to its end",
        2,
    );
    stored("print", "two prints between two warnings")
        .agreed("each number on a line of its own", 2);
    let (code, stdout, stderr) =
        go("print(\"before\")\nerror(\"the sample has no treated units\")\nprint(\"after\")\n");
    assert_eq!(code, 1);
    assert_eq!(stdout, "before\n");
    assert!(
        stderr.starts_with("error[Z0001]: the sample has no treated units\n"),
        "{stderr}"
    );
    assert!(!stderr.contains("after"));
    insta::assert_snapshot!("error_stops_the_script", stderr);
    stored("error", "a script that stops between two prints").agreed(
        "the message as written, with the place of the statement that stopped the script",
        1,
    );
    stored("error", "edge cases").edge(
        "`error` in a script",
        "the script stops there with Z0001 and exit code 1; what was printed before stays, and nothing after it runs",
    );
    // Their results cannot be bound or passed, and the message must be text.
    let mut all = String::new();
    for (function, case, script, said) in [
        (
            "warn",
            "its result bound to a name",
            "let x = warn(\"a\")\n",
            "error[Z0206]: this gives no value, so it cannot be bound",
        ),
        (
            "error",
            "its result passed to `print`",
            "print(error(\"a\"))\n",
            "error[Z0206]: this gives no value, so it cannot be passed",
        ),
        (
            "warn",
            "a message that is a number",
            "warn(1)\n",
            "error[Z0401]: `message` of `warn` must be a Str",
        ),
        (
            "error",
            "NA for the message",
            "error(NA)\n",
            "error[Z0001]: NA",
        ),
    ] {
        let (code, _, stderr) = go(script);
        assert_eq!(code, 1, "{script}");
        assert!(stderr.contains(said), "{script}\n{stderr}");
        stored(function, "edge cases").edge(case, &format!("the script stops: {said}"));
        all.push_str(&stderr);
        all.push('\n');
    }
    insta::assert_snapshot!("warn_and_error_misuse", all);
}

/// `error` raised inside a function: the message is the function's, the place is the line of
/// the function that raised it, and the call that led there is named with its arguments. The
/// output is the one written here.
#[test]
fn an_error_raised_in_a_function_names_the_call_that_led_to_it() {
    let (code, stdout, stderr) = go(
        "/// Stops when the share is not a share.\nfn share(p: Float) -> Float {\n    if p > 1 { error(\"a share is at most 1\") }\n    p\n}\nprint(\"before\")\nprint(share(0.5))\nshare(1.5)\nprint(\"after\")\n",
    );
    assert_eq!(code, 1);
    assert_eq!(stdout, "before\n0.5\n");
    assert_eq!(
        stderr,
        "error[Z0001]: a share is at most 1\n --> scripts/main.zeff:3:16\n  |\n3 |     if p > 1 { error(\"a share is at most 1\") }\n  |                ^^^^^ the script stops here\n  |\n  = in: `share(p: 1.5)`, called at scripts/main.zeff:8:1\n"
    );
    stored("error", "a function that refuses a share above 1").agreed(
        "the message, the line of the function, and the call that led to it with its argument",
        1,
    );
    stored("error", "edge cases").edge(
        "`error` on a path the call does not take (a share of 0.5)",
        "nothing is raised, and the function gives its value",
    );
}

/// What `print` writes: the values of a call on one line with a space between them, or with
/// `sep:`; a value of many lines as it shows by itself; and what it does at its boundaries.
/// The outputs are those written here.
#[test]
fn print_writes_its_values_on_a_line_and_whole_values_as_they_show() {
    let (code, stdout, stderr) = go(
        "print(1, 2.5, \"a\", true, NA)\nprint(\"wage\", 27.36954)\nprint(1, 2, sep: \"-\")\nprint(\"a\", \"b\", sep: \"\")\n",
    );
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(stdout, "1 2.5 a true NA\nwage 27.36954\n1-2\nab\n");
    stored("print", "single values of every plain type").agreed(
        "the values of a call on one line, a space between them or what `sep:` gives",
        4,
    );
    let (code, stdout, stderr) =
        go("let w = dataset(wages)\nprint(\"rows\", w.n_rows(), \"mean wage\", w.mean(wage))\n");
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, "rows 18412 mean wage 27.36954\n");
    stored("print", "wages").agreed(
        "two labels, the count of the rows and the mean wage at seven significant digits",
        1,
    );
    let (code, stdout, stderr) = go(
        "print(frame(x = [1, 2]))\nprint({a: 1, b: \"two\"})\nprint([1, 2])\nprint([1 => \"one\"])\n",
    );
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(
        stdout,
        "frame: 2 rows × 1 variable\n\n      x\n  1   1\n  2   2\na: 1\nb: two\n[1, 2]\n1 => one\n"
    );
    stored("print", "a frame, a record, a list and a mapping").agreed(
        "each value as it shows by itself, over as many lines as it takes",
        4,
    );
    // The boundaries: `NA`, an empty text, and the three misuses.
    let (code, stdout, stderr) = go("print(NA)\nprint(\"\")\nprint(\"end\")\n");
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(stdout, "NA\n\nend\n");
    let edge = stored("print", "edge cases");
    edge.edge("NA alone", "the line NA");
    edge.edge("an empty text", "an empty line");
    for (case, script, said) in [
        (
            "nothing to print",
            "print()\n",
            "error[Z0406]: `print` needs `x`",
        ),
        (
            "its result bound to a name",
            "let x = print(1)\n",
            "error[Z0206]: this gives no value, so it cannot be bound",
        ),
        (
            "`sep:` that is a number",
            "print(1, sep: 2)\n",
            "error[Z0401]: `sep` of `print` must be a Str",
        ),
    ] {
        let (code, stdout, stderr) = go(script);
        assert_eq!(code, 1, "{script}");
        assert_eq!(stdout, "", "{script}");
        assert!(stderr.contains(said), "{script}\n{stderr}");
        edge.edge(case, &format!("the script stops: {said}"));
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(16)))]

    #[test]
    fn coalesce_gives_the_first_present_value(values in prop::collection::vec(prop::option::of(-1000i64..1000), 2..6)) {
        let written: Vec<String> = values.iter().map(|v| v.map_or("NA".to_string(), |i| i.to_string())).collect();
        let script = format!("coalesce({})\nis_missing(coalesce({}))\n", written.join(", "), written.join(", "));
        let (code, stdout, stderr) = go(&script);
        prop_assert_eq!(code, 0, "{}", stderr);
        let first = values.iter().flatten().next();
        let expected = match first {
            Some(i) => format!("{i}\nfalse\n"),
            None => "NA\ntrue\n".to_string(),
        };
        prop_assert_eq!(stdout, expected);
    }
}
