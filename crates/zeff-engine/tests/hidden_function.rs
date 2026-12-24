//! A binding with the name of a package's function (Language Reference, section 3.6,
//! "Built-in names"; open decisions #277 and #290, release 0.11.0, step 45b). `let n =
//! w.n_rows()`, `let df = 2 * n - 2` and `let scale = w.sd(x)` are everyday names of
//! statistics, and each drew W0101 where it was made, whether or not the function was ever
//! called. The warning is now given where it can matter: at the first call of that name
//! while the binding is in force, the call being to the function and not the binding. Inside
//! a frame's method nothing is said.
//!
//! With it, a fault found on the way: a value that is no function given where `map`,
//! `filter` or `reduce` takes one stopped the run with an internal error, and is refused by
//! the check.

use zeff_testkit::run;

const W: &str = "let w = dataset(wages)\n";

/// What a script prints, with no message at all.
fn prints(script: &str) -> String {
    let outcome = run(script);
    assert_eq!(outcome.exit_code, 0, "{script}:\n{}", outcome.output.stderr);
    assert_eq!(outcome.output.stderr, "", "{script}: no message expected");
    // A printed list spread into its items one to a line (`zeff_testkit::spread`): these tests
    // compare values, and the layout of a list is held where printing is tested.
    zeff_testkit::spread_text(&outcome.output.stdout)
}

/// What a script prints and says, whatever its exit code.
fn said(script: &str) -> String {
    let outcome = run(script);
    format!(
        "---- exit code {}\n{}{}",
        outcome.exit_code, outcome.output.stdout, outcome.output.stderr
    )
}

#[test]
fn the_everyday_names_say_nothing() {
    // The examples of the two entries: `n`, `df`, `scale`, `now` and `curve`, bound and
    // never called as functions.
    let printed = prints(&format!(
        "{W}let n = w.n_rows()\nlet df = 2 * n - 2\nlet scale = 1.5\nlet now = 2026\nlet curve = \"flat\"\n[n, df]\n[scale * 2, now + 1]\ncurve\n"
    ));
    assert_eq!(printed, "18412\n36822\n3\n2027\nflat\n");
}

#[test]
fn a_call_inside_a_frames_method_says_nothing() {
    // `n()` beside a binding called `n`: a name before `(` is a function there, whatever
    // the frame's variables or the script's bindings are called (#277). The one message
    // is `aggregate`'s own note of the panel declaration it dropped.
    let outcome = run(&format!(
        "{W}let n = 5\nlet sd = 2.0\nlet g = w.aggregate(k = n(), s = sd(educ), by: female)\ng.n_rows() + n\nsd\n"
    ));
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert_eq!(outcome.output.stdout, "7\n2\n");
    assert!(
        !outcome.output.stderr.contains("warning["),
        "{}",
        outcome.output.stderr
    );
}

#[test]
fn the_first_call_beside_the_binding_warns_once_and_is_the_functions() {
    let outcome = run("let trim = 3\ntrim(\" a \")\ntrim(\" b \")\ntrim + 1\n");
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    // The calls are to the function, and the binding keeps its value.
    assert_eq!(outcome.output.stdout, "a\nb\n4\n");
    let stderr = &outcome.output.stderr;
    assert!(
        stderr.starts_with(
            "warning[W0101]: `trim` is called here as the function `text::trim`, and `trim` is also a binding\n --> scripts/main.zeff:2:1\n"
        ),
        "{stderr}"
    );
    assert_eq!(stderr.matches("warning[").count(), 1, "{stderr}");
}

#[test]
fn the_function_of_a_result_called_beside_a_binding() {
    // The entry's own case: a script that binds `df` and later calls `df(t)`.
    let outcome = run(&format!(
        "{W}let n = w.n_rows()\nlet df = 2 * n - 2\nlet t = w.reg(wage ~ educ).test(educ == 0)\ndf(t)\nt.df()\ndf\n"
    ));
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let spread = zeff_testkit::spread(&outcome.output.stdout);
    let lines: Vec<&str> = spread.iter().map(String::as_str).collect();
    // The call and the method give the same degrees of freedom, and the binding its own.
    assert_eq!(lines.len(), 5, "{:?}", lines);
    assert_eq!(lines[..2], lines[2..4], "{:?}", lines);
    assert_eq!(lines[4], "36822");
    let stderr = &outcome.output.stderr;
    assert!(
        stderr.contains(
            "warning[W0101]: `df` is called here as the function `results::df`, and `df` is also a binding\n --> scripts/main.zeff:5:1\n"
        ),
        "{stderr}"
    );
    assert_eq!(stderr.matches("W0101").count(), 1, "{stderr}");
}

#[test]
fn a_call_before_the_binding_or_by_the_full_name_says_nothing() {
    assert_eq!(
        prints("trim(\" a \")\nlet trim = 3\ntext::trim(\" b \")\n\" c \".trim()\ntrim\n"),
        "a\nb\nc\n3\n"
    );
}

#[test]
fn an_allow_comment_above_the_call_silences_it() {
    assert_eq!(
        prints(
            "let trim = 3\n// zeff: allow(W0101) the number is the width kept, the call trims\ntrim(\" a \")\n"
        ),
        "a\n"
    );
}

#[test]
fn a_function_of_the_project_does_not_see_the_scripts_binding() {
    // A function written with a name is closed: the script's `trim` is not in force inside.
    assert_eq!(
        prints(
            "/// Trimmed text.\nfn tidy(s: Str) -> Str {\n    trim(s)\n}\nlet trim = 3\ntidy(\" a \")\n"
        ),
        "a\n"
    );
}

#[test]
fn a_value_that_is_no_function_is_refused_where_one_is_needed() {
    // It reached the run and stopped it with an internal error.
    for (script, message) in [
        (
            "let k = 3\nmap([1, 2], k)\n",
            "error[Z0401]: `f` of `map` must be a function, but this is an Int",
        ),
        (
            "filter([1, 2], \"a\")\n",
            "error[Z0401]: `f` of `filter` must be a function, but this is a Str",
        ),
        (
            "reduce([1, 2], 3, 0)\n",
            "error[Z0401]: `f` of `reduce` must be a function, but this is an Int",
        ),
        (
            "let xs = [1, 2]\nxs.map(true)\n",
            "error[Z0401]: `f` of `map` must be a function, but this is a Bool",
        ),
        // A binding comes before the function of its name where a value is written.
        (
            "let trim = 3\nmap([\" a \", \" b \"], trim)\n",
            "error[Z0401]: `f` of `map` must be a function, but this is an Int",
        ),
    ] {
        let outcome = run(script);
        assert_eq!(outcome.exit_code, 1, "{script}");
        assert_eq!(outcome.output.stdout, "", "{script}");
        assert!(
            outcome.output.stderr.starts_with(message),
            "{script}:\n{}",
            outcome.output.stderr
        );
        assert!(!outcome.output.stderr.contains("Z9001"), "{script}");
    }
    // And the forms that were always right still run.
    assert_eq!(
        prints(
            "map([\" a \", \" b \"], trim)\nmap([1, 2], fn(x) x + 1)\nfilter([1, -2], fn(x) x > 0)\nreduce([1, 2, 3], fn(acc, x) acc + x, 0)\n"
        ),
        "a\nb\n2\n3\n1\n6\n"
    );
}

#[test]
fn every_message() {
    let mut all = String::new();
    for (name, script) in [
        (
            "the first call beside a binding",
            "let trim = 3\ntrim(\" a \")\ntrim(\" b \")\n".to_string(),
        ),
        (
            "the function of a result",
            format!("{W}let df = 3\nlet t = w.reg(wage ~ educ).test(educ == 0)\ndf(t)\n"),
        ),
        (
            "a loop variable with a function's name",
            "for trim in [1, 2] {\n    print(trim(\" a \"))\n}\n".to_string(),
        ),
        (
            "no function given to map",
            "let k = 3\nmap([1, 2], k)\n".to_string(),
        ),
        (
            "a binding where the function of its name was meant",
            "let trim = 3\nmap([\" a \", \" b \"], trim)\n".to_string(),
        ),
        (
            "no function given to filter",
            "filter([1, 2], \"a\")\n".to_string(),
        ),
        (
            "no function given to reduce",
            "reduce([1, 2], 3, 0)\n".to_string(),
        ),
    ] {
        all.push_str(&format!("== {name}\n{script}{}\n", said(&script)));
    }
    insta::assert_snapshot!("hidden_function_every_message", all);
}
