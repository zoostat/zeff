//! What the body of a project function can do (release 0.11.0, step 43a; open decisions
//! #341, #344 and #284; Language Reference, sections 3.7, 4.1, 5.3 and 10.2).
//!
//! An optional variable, `group: Var?`, is asked with `is_missing` whether the caller left it
//! out. A word parameter is compared with text, and a text that is none of its words is an
//! error of the check (Z0403). The notes the engine raises on the steps of a body are kept in
//! the record of the run and are not printed.

use zeff_engine::fs::MemoryFileSystem;
use zeff_engine::project::Project;
use zeff_engine::run::{Outcome, RunOptions, run_script_with};
use zeff_engine::run_record::{Build, Record};
use zeff_testkit::run;

/// What a script prints, with no message at all.
fn prints(script: &str) -> String {
    let outcome = run(script);
    assert_eq!(outcome.exit_code, 0, "{script}:\n{}", outcome.output.stderr);
    assert_eq!(outcome.output.stderr, "", "{script}: no message expected");
    outcome.output.stdout
}

/// What a script prints and says, whatever its exit code.
fn said(script: &str) -> String {
    let outcome = run(script);
    format!(
        "---- exit code {}\n{}{}",
        outcome.exit_code, outcome.output.stdout, outcome.output.stderr
    )
}

/// Every message of a run as its record keeps it: the statement, the kind, the function it
/// was raised inside where it was not printed, and its words.
fn kept(outcome: &Outcome) -> Vec<String> {
    outcome
        .output
        .statements
        .iter()
        .enumerate()
        .flat_map(|(at, statement)| {
            statement.said.iter().map(move |said| {
                format!(
                    "{at} {} {}: {}",
                    said.severity,
                    said.inside.as_deref().unwrap_or("printed"),
                    said.message
                )
            })
        })
        .collect()
}

// ----- an optional variable (#341) -----

const MEAN_IN: &str = "/// The mean of a variable, or of the rows where a 0/1 group is 1 when one is named.\nfn mean_in(data: Frame, var: Var, group: Var?) -> Float {\n    if is_missing(group) { data.mean(var) } else { data.where(group == 1).mean(var) }\n}\nlet w = dataset(wages).drop_missing([wage])\n";

/// The case of the entry: `is_missing(group)` was Z0401, "this is a Var". Each form gives
/// what the same line written out gives.
#[test]
fn an_optional_variable_is_asked_whether_it_was_given() {
    let outcome = run(&format!(
        "{MEAN_IN}w.mean_in(wage, group: female)\nw.where(female == 1).mean(wage)\nw.mean_in(wage)\nw.mean(wage)\n"
    ));
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let lines: Vec<&str> = outcome.output.stdout.lines().collect();
    assert_eq!(lines.len(), 4, "{}", outcome.output.stdout);
    assert_eq!(lines[0], lines[1], "the group named");
    assert_eq!(lines[2], lines[3], "the group left out");
    assert_ne!(lines[0], lines[2]);
}

/// A list of variables left out, an optional number as before, and a variable that was
/// given tested row by row inside the frame's method, as it was.
#[test]
fn a_list_of_variables_and_a_number_are_asked_the_same_way() {
    let functions = "/// How many variables were named, or none.\nfn how_many(data: Frame, of: Vars?) -> Int {\n    if is_missing(of) { 0 } else { data.select(of).n_cols() }\n}\n/// Rows with the group missing, or all.\nfn rows_missing(data: Frame, group: Var?) -> Int {\n    if is_missing(group) { data.n_rows() } else { data.where(is_missing(group)).n_rows() }\n}\n/// The rows above a cut, or all.\nfn above(data: Frame, var: Var, cut: Float?) -> Int {\n    if is_missing(cut) { data.n_rows() } else { data.where(var > cut).n_rows() }\n}\nlet w = dataset(wages)\n";
    assert_eq!(
        prints(&format!(
            "{functions}w.how_many()\nw.how_many(of: [wage, educ])\nw.rows_missing() == w.n_rows()\nw.rows_missing(group: exper) == w.where(is_missing(exper)).n_rows()\nw.above(educ) == w.n_rows()\nw.above(educ, cut: 12) == w.where(educ > 12).n_rows()\n"
        )),
        "0\n2\ntrue\ntrue\ntrue\ntrue\n"
    );
}

/// Anywhere else a variable given to `is_missing` outside a frame's method is refused, with
/// the help that says what can be tested.
#[test]
fn a_variable_that_is_not_optional_is_refused() {
    let mut all = String::new();
    for script in [
        // A variable that must be given.
        "/// A share.\nfn share(data: Frame, var: Var) -> Float {\n    if is_missing(var) { 0.0 } else { data.mean(var) }\n}\ndataset(sleep).share(extra)\n",
        // A variable with a default is never left out.
        "/// A share.\nfn share(data: Frame, var: Var = extra) -> Float {\n    if is_missing(var) { 0.0 } else { data.mean(var) }\n}\ndataset(sleep).share()\n",
        // A list of variables that must be given.
        "/// A count.\nfn count_of(data: Frame, of: Vars) -> Int {\n    if is_missing(of) { 0 } else { data.select(of).n_cols() }\n}\ndataset(sleep).count_of([extra])\n",
        // A loop variable.
        "for v in vars(extra) {\n    print(is_missing(v))\n}\n",
    ] {
        all.push_str(&format!("==== {script}{}\n", said(script)));
    }
    insta::assert_snapshot!("a_variable_that_is_not_optional", all);
}

// ----- a word parameter compared with text (#344) -----

const SPREAD: &str = "/// A spread.\nfn spread(data: Frame, var: Var, by: sd | iqr | mad = sd) -> Float {\n    case {\n        by == \"sd\" => data.sd(var),\n        \"iqr\" == by => data.iqr(var),\n        _ => data.mad(var),\n    }\n}\nlet s = dataset(sleep)\n";

/// A word is compared with its text, on either side, and each word reaches its branch.
#[test]
fn a_word_parameter_is_compared_with_text() {
    assert_eq!(
        prints(&format!(
            "{SPREAD}s.spread(extra) == s.sd(extra)\ns.spread(extra, by: iqr) == s.iqr(extra)\ns.spread(extra, by: mad) == s.mad(extra)\n"
        )),
        "true\ntrue\ntrue\n"
    );
    // A text under a name is compared when the line runs, and is not checked.
    assert_eq!(
        prints(
            "/// Whether the word is the text.\nfn same(by: sd | iqr, text: Str) -> Bool {\n    by == text\n}\nsame(sd, \"sdd\")\nsame(iqr, \"iqr\")\n"
        ),
        "false\ntrue\n"
    );
}

/// The case of the entry: `by == "sdd"` was never true, and every call took the other
/// branch in silence. It is an error of the check, and nothing runs.
#[test]
fn a_text_that_is_none_of_the_words_is_refused() {
    let typo = "print(\"before\")\n/// A spread, with a typo in the word tested.\nfn spread(data: Frame, var: Var, by: sd | iqr = sd) -> Float {\n    if by == \"sdd\" { data.sd(var) } else { data.iqr(var) }\n}\ndataset(sleep).spread(extra)\n";
    let outcome = run(typo);
    assert_ne!(outcome.exit_code, 0);
    assert_eq!(outcome.output.stdout, "", "nothing runs");
    assert!(
        outcome.output.stderr.contains("error[Z0403]"),
        "{}",
        outcome.output.stderr
    );
    let mut all = String::new();
    for script in [
        typo,
        // `!=`, and the text on the left.
        "/// A spread.\nfn spread(data: Frame, var: Var, by: sd | iqr = sd) -> Float {\n    if by != \"IQR\" { data.sd(var) } else { data.iqr(var) }\n}\ndataset(sleep).spread(extra)\n",
        "/// A spread.\nfn spread(data: Frame, var: Var, by: sd | iqr = sd) -> Float {\n    if \"range\" == by { data.sd(var) } else { data.iqr(var) }\n}\ndataset(sleep).spread(extra)\n",
        // In an arm of a `case`.
        "/// A spread.\nfn spread(data: Frame, var: Var, by: sd | iqr = sd) -> Float {\n    case {\n        by == \"sd\" => data.sd(var),\n        by == \"iqrs\" => data.iqr(var),\n        _ => 0.0,\n    }\n}\ndataset(sleep).spread(extra)\n",
    ] {
        all.push_str(&format!("==== {script}{}\n", said(script)));
    }
    insta::assert_snapshot!("a_text_that_is_none_of_the_words", all);
}

// ----- the notes of the steps inside a function (#284) -----

const STACK: &str = "/// Stack twice and keep the rows above a hundred.\nfn stack(a: Frame, b: Frame) -> Frame {\n    note(\"stacking\")\n    let out = a.append(b).append(b)\n    out.where(extra > 100)\n}\n/// The remainder by zero.\nfn rem(x: Float) -> Float {\n    mod(x, 0)\n}\n/// Calls the other.\nfn outer(a: Frame) -> Int {\n    let t = stack(a, a)\n    a.where(extra > 200).n_rows() + t.n_rows()\n}\nlet s = dataset(sleep)\n";

/// The case of the entry: the notes of the steps inside a function were printed at the line
/// of the call. They are kept and not printed. What the function says itself is printed.
#[test]
fn the_notes_of_the_steps_are_kept_and_not_printed() {
    let outcome = run(&format!("{STACK}let t = stack(s, s)\n"));
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert_eq!(outcome.output.stderr, "note: stacking (line 17)\n");
    assert_eq!(
        kept(&outcome),
        [
            "1 note printed: stacking",
            "1 note stack: append, 2 times: 40 rows added below 20 rows",
            "1 note stack: no row kept: the result is empty",
        ]
    );
}

/// A warning of a step is printed, with its help, as section 5.4 requires.
#[test]
fn a_warning_of_a_step_is_printed() {
    let outcome = run(&format!("{STACK}rem(5)\n"));
    assert_eq!(outcome.output.stdout, "NA\n");
    assert!(
        outcome
            .output
            .stderr
            .starts_with("warning[W0205]: mod by zero gave NA (line 17)\n"),
        "{}",
        outcome.output.stderr
    );
    assert_eq!(kept(&outcome), ["1 warning printed: mod by zero gave NA"]);
}

/// A note is kept under the function whose step raised it, the innermost.
#[test]
fn a_function_called_by_another_keeps_its_own_notes() {
    let outcome = run(&format!("{STACK}outer(s)\n"));
    assert_eq!(outcome.output.stdout, "0\n");
    assert_eq!(outcome.output.stderr, "note: stacking (line 17)\n");
    assert_eq!(
        kept(&outcome),
        [
            "1 note printed: stacking",
            "1 note stack: append, 2 times: 40 rows added below 20 rows",
            "1 note stack: no row kept: the result is empty",
            "1 note outer: no row kept: the result is empty",
        ]
    );
}

/// A step of the script prints its notes as before, and so does a function written where
/// it is used, which is a part of the line it stands on.
#[test]
fn the_notes_of_the_script_are_printed_as_before() {
    let outcome = run(&format!(
        "{STACK}s.where(extra > 100).n_rows()\nmap([100, 200], fn(k) s.where(extra > k).n_rows())\n"
    ));
    assert_eq!(
        outcome.output.stderr,
        "note: no row kept: the result is empty (line 17)\nnote: no row kept: the result is empty, the same for each of 2 items (line 18)\n"
    );
    assert_eq!(
        kept(&outcome),
        [
            "1 note printed: no row kept: the result is empty",
            "2 note printed: no row kept: the result is empty, the same for each of 2 items",
        ]
    );
}

/// In a loop of the script, the notes kept of the passes are said once, as the printed ones
/// are, and a printed note is never joined with a kept one of the same words.
#[test]
fn the_notes_kept_of_a_loop_are_counted_as_the_printed_ones_are() {
    let outcome = run(&format!(
        "{STACK}/// The rows above a cut.\nfn above(a: Frame, cut: Float) -> Int {{\n    a.where(extra > cut).n_rows()\n}}\nfor k in [100, 200] {{\n    let rows = above(s, k) + s.where(extra > k).n_rows()\n}}\n"
    ));
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert_eq!(
        outcome.output.stderr,
        "note: no row kept: the result is empty, the same for each of 2 passes (line 21)\n"
    );
    assert_eq!(
        kept(&outcome),
        [
            "1 note above: no row kept: the result is empty, the same for each of 2 passes",
            "1 note printed: no row kept: the result is empty, the same for each of 2 passes",
        ]
    );
}

/// A step of the script that follows a function's own in one chain keeps its note: the two
/// are not counted together as one chain of the script.
#[test]
fn a_step_of_the_script_after_a_function_keeps_its_note() {
    let outcome = run(
        "/// Twice the rows.\nfn twice(a: Frame) -> Frame {\n    a.append(a)\n}\nlet s = dataset(sleep)\nlet t = twice(s).append(s)\n",
    );
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert_eq!(
        outcome.output.stderr,
        "note: append: 20 rows added below 40 rows (line 6)\n"
    );
    assert_eq!(
        kept(&outcome),
        [
            "1 note twice: append: 20 rows added below 20 rows",
            "1 note printed: append: 20 rows added below 40 rows",
        ]
    );
}

/// The record of the run names the function in the member `inside`, reads back as written,
/// and a record written before the member was added still reads.
#[test]
fn the_record_of_the_run_names_the_function() {
    let (fs, project): (MemoryFileSystem, Project) = zeff_testkit::project();
    let script = format!("{STACK}let t = stack(s, s)\n");
    let options = RunOptions {
        hash_results: true,
        ..RunOptions::default()
    };
    let outcome = run_script_with(&fs, &project, "scripts/main.zeff", &script, &options);
    let registry = zeff_engine::registry::registry().expect("the registry builds");
    let record = Record::of(
        &fs,
        &project,
        "scripts/main.zeff",
        &script,
        &outcome,
        &options,
        Build {
            version: "0.11.0".to_string(),
            build: "source".to_string(),
            target: None,
            commit: None,
            toolchain: None,
            launcher: None,
        },
        registry,
    );
    let inside: Vec<Option<&str>> = record
        .messages
        .iter()
        .map(|message| message.inside.as_deref())
        .collect();
    assert_eq!(inside, [None, Some("stack"), Some("stack")]);
    let text = record.text();
    assert_eq!(text.matches("\"inside\": \"stack\"").count(), 2, "{text}");
    assert_eq!(text.matches("\"inside\": null").count(), 1, "{text}");
    assert_eq!(Record::read(&text).as_ref(), Some(&record));
    // `zeff runs` says of each such note that it was not printed, and inside which function.
    let shown = zeff_engine::runs_read::show_text(
        &zeff_engine::runs_read::Run {
            name: "2026-12-22T10-00-00".to_string(),
            kept: zeff_engine::runs_read::Kept::Record(Box::new(record.clone())),
        },
        None,
    );
    assert!(shown.contains("note at line 17: stacking\n"), "{shown}");
    assert!(
        shown.contains(
            "note at line 17, not printed, inside `stack`: append, 2 times: 40 rows added below 20 rows\n"
        ),
        "{shown}"
    );
    // A record of an earlier release has no such member.
    let earlier: String = text
        .lines()
        .filter(|line| !line.contains("\"inside\": "))
        .collect::<Vec<_>>()
        .join("\n")
        .replace("\"message\": \"stacking\",", "\"message\": \"stacking\"")
        .replace(
            "\"message\": \"append, 2 times: 40 rows added below 20 rows\",",
            "\"message\": \"append, 2 times: 40 rows added below 20 rows\"",
        )
        .replace(
            "\"message\": \"no row kept: the result is empty\",",
            "\"message\": \"no row kept: the result is empty\"",
        );
    let read = Record::read(&earlier).expect("a record without the member reads");
    assert!(read.messages.iter().all(|message| message.inside.is_none()));
    assert_eq!(read.messages.len(), 3);
}

// ----- an optional variable that was left out, and used (step 43c) -----

/// A variable declared `Var?` or `Vars?` that the caller left out holds nothing. Used where a
/// variable is needed, in a built-in's argument, in a formula, or handed on to a function that
/// must have one, it is refused by name. It was "internal error: this is a bug in Zeff".
#[test]
fn a_variable_left_out_and_used_is_refused_by_name() {
    let functions = "/// A mean of a variable that may be left out.\nfn m(data: Frame, y: Var?) -> Float {\n    data.mean(y)\n}\n/// A fit on an outcome that may be left out.\nfn r(data: Frame, y: Var?) -> RegFit {\n    data.reg(y ~ age)\n}\n/// Handed on.\nfn inner(data: Frame, v: Var) -> Float {\n    data.mean(v)\n}\n/// Hands on.\nfn outer(data: Frame, y: Var?) -> Float {\n    data.inner(y)\n}\n/// Several.\nfn cut(data: Frame, x: Vars?) -> Frame {\n    data.select(x).head(1)\n}\n/// Several in a formula.\nfn fit(data: Frame, x: Vars?) -> RegFit {\n    data.reg(productivity ~ training + x)\n}\nlet staff = dataset(staff)\n";
    let mut all = String::new();
    for call in [
        "staff.m()",
        "staff.r()",
        "staff.outer()",
        "staff.cut()",
        "staff.fit()",
    ] {
        let outcome = said(&format!("{functions}{call}\n"));
        assert!(outcome.contains("error[Z0406]"), "{call}:\n{outcome}");
        assert!(!outcome.contains("Z9001"), "{call}:\n{outcome}");
        all.push_str(&format!("==== {call}\n{outcome}\n"));
    }
    insta::assert_snapshot!("a_variable_left_out_and_used", all);
    // Named, each runs.
    assert_eq!(
        prints(&format!(
            "{functions}staff.m(tenure)\nstaff.outer(tenure)\nstaff.cut([age, tenure]).n_cols()\n"
        )),
        "3.536333\n3.536333\n2\n"
    );
}

/// Asked first, the variable is never used where it was left out. And a variable left out
/// that is handed to an option of a built-in is that option left out, as before.
#[test]
fn a_variable_left_out_is_no_error_where_none_is_needed() {
    let functions = "/// Asked first.\nfn asked(data: Frame, y: Var?) -> Float {\n    if is_missing(y) {\n        data.mean(age)\n    } else {\n        data.mean(y)\n    }\n}\n/// An option handed on.\nfn opt(data: Frame, g: Var?) -> RegFit {\n    data.reg(productivity ~ training, cluster: g)\n}\nlet staff = dataset(staff)\n";
    assert_eq!(
        prints(&format!("{functions}staff.asked()\nstaff.asked(tenure)\n")),
        "41.0375\n3.536333\n"
    );
    assert_eq!(
        prints(&format!("{functions}staff.opt()\n")),
        prints("dataset(staff).reg(productivity ~ training)\n")
    );
    // Clustered on twelve sites, each fit warns of few clusters, alike.
    let given = run(&format!("{functions}staff.opt(site)\n"));
    let written_out = run("dataset(staff).reg(productivity ~ training, cluster: site)\n");
    assert_eq!(given.exit_code, 0, "{}", given.output.stderr);
    assert_eq!(given.output.stdout, written_out.output.stdout);
    assert!(given.output.stdout.contains("clustered by site"));
}
