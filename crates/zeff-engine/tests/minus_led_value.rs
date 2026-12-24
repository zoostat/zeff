//! A block whose value begins with a minus sign (Language Reference, section 3.1, the
//! Statements row; open decision #273, built at release 0.11.0, step 45). Directly after `{`,
//! on the same line, such a value is allowed: `if p <= 0 { -Inf } else { log(p) }`, a common
//! line of a log-density. On a line of its own it is Z0305, as any line that begins with an
//! operator is, and that message stands alone: before release 0.10.0 the statement was
//! dropped, the block was left empty, and a second message said that the `if` or the function
//! around it gives no value.

use std::path::Path;
use zeff_engine::VERSION;
use zeff_engine::fs::MemoryFileSystem;
use zeff_engine::project::Project;
use zeff_engine::run::{check_in_project, run_script};

const IN_A_FUNCTION: &str =
    "/// a\nfn f(p: Float) -> Float { if p <= 0 { -1.0 } else { p } }\nf(-2.0)\nf(0.5)\n";
const BOUND: &str = "let x = if 1 > 0 { -1.0 } else { 2.0 }\nx\n";
const ON_ITS_OWN_LINE: &str = "let x = if 1 > 0 {\n    -1.0\n} else {\n    2.0\n}\nx\n";
const AFTER_A_STATEMENT: &str =
    "/// a\nfn g(a: Float) -> Float {\n    let c = a\n    -c\n}\ng(2.0)\n";

fn project() -> (MemoryFileSystem, Project) {
    let fs = MemoryFileSystem::new();
    fs.add_file(
        "/p/zeff.toml",
        format!("[project]\nname = \"p\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\n"),
    );
    let project = Project::open(&fs, Path::new("/p")).unwrap();
    (fs, project)
}

fn printed(script: &str) -> String {
    let (fs, project) = project();
    let outcome = run_script(&fs, &project, "scripts/main.zeff", script);
    assert_eq!(outcome.exit_code, 0, "{script}\n{}", outcome.output.stderr);
    assert_eq!(outcome.output.stderr, "", "{script}");
    // A printed list spread into its items one to a line: these tests compare values.
    zeff_testkit::spread_text(&outcome.output.stdout)
}

#[test]
fn directly_after_the_brace_the_value_is_the_blocks() {
    assert_eq!(printed(IN_A_FUNCTION), "-1\n0.5\n");
    assert_eq!(printed(BOUND), "-1\n");
    for (script, value) in [
        // The line of a log-density that the entry names.
        (
            "/// a\nfn d(p: Float) -> Float { if p <= 0 { -Inf } else { log(p) } }\nd(-2.0)\nd(1.0)\n",
            "-Inf\n0\n",
        ),
        // The whole expression after the sign is the value.
        (
            "let b = 3\nlet x = if b > 0 { -b + 2 * b } else { 0 }\nx\n",
            "3\n",
        ),
        (
            "let b = 3\nlet x = if b > 0 { -b ^ 2 } else { 0 }\nx\n",
            "-9\n",
        ),
        // In the `else`, and in a function written in place.
        ("let x = if 1 > 2 { 1.5 } else { -2.5 }\nx\n", "-2.5\n"),
        (
            "map([1, -2, 3], fn(v) if v > 0 { -v } else { v })\n",
            "-1\n-2\n-3\n",
        ),
        // A statement may follow it, on its own line: the block's value is the last one.
        (
            "let b = 3\nlet x = if b > 0 { -b\n    b + 1\n} else { 0 }\nx\n",
            "4\n",
        ),
    ] {
        assert_eq!(printed(script), value, "{script}");
    }
}

#[test]
fn the_values_agree_with_the_bracketed_forms() {
    for (plain, bracketed) in [
        (BOUND, "let x = if 1 > 0 { (-1.0) } else { 2.0 }\nx\n"),
        (BOUND, "let x = if 1 > 0 { 0.0 - 1 } else { 2.0 }\nx\n"),
        (
            IN_A_FUNCTION,
            "/// a\nfn f(p: Float) -> Float { if p <= 0 { (-1.0) } else { p } }\nf(-2.0)\nf(0.5)\n",
        ),
    ] {
        assert_eq!(printed(plain), printed(bracketed), "{plain}");
    }
}

#[test]
fn on_a_line_of_its_own_it_is_z0305_and_nothing_else() {
    let mut shown = String::new();
    for script in [ON_ITS_OWN_LINE, AFTER_A_STATEMENT] {
        let (fs, project) = project();
        let outcome = run_script(&fs, &project, "scripts/main.zeff", script);
        assert_eq!(outcome.exit_code, 1, "{}", outcome.output.stderr);
        assert_eq!(outcome.output.stdout, "");
        let stderr = &outcome.output.stderr;
        assert!(stderr.starts_with("error[Z0305]: this line begins with an operator"));
        assert!(
            !stderr.contains("Z0225") && !stderr.contains("Z0206"),
            "{stderr}"
        );
        shown.push_str(stderr);
        shown.push('\n');
    }
    insta::assert_snapshot!("minus_led_value_run", shown);
}

#[test]
fn the_check_finds_one_error_in_each_refused_form_and_none_in_the_allowed() {
    let registry = zeff_engine::registry::registry().expect("the registry builds");
    for (script, expected) in [
        (IN_A_FUNCTION, &[][..]),
        (BOUND, &[][..]),
        (ON_ITS_OWN_LINE, &["Z0305"][..]),
        (AFTER_A_STATEMENT, &["Z0305"][..]),
        // At the top level nothing changes.
        ("let y = 3\n  - 1\ny\n", &["Z0305"][..]),
    ] {
        let (fs, project) = project();
        let checked = check_in_project(&fs, &project, "scripts/main.zeff", script, registry);
        let codes: Vec<&str> = checked
            .checked
            .diagnostics
            .iter()
            .map(|d| d.code.as_str())
            .collect();
        assert_eq!(codes, expected, "{script}");
    }
}
