//! A block whose value begins with a minus sign (Language Reference, section 3.1, the
//! Statements row; open decision #273). The row says that a statement of a block may not be a
//! bare unary-minus expression, and that this is Z0305. The engine gave Z0305 and then dropped
//! the statement, so the block was empty and the check said of the function or the `if`
//! around it that it gives no value: Z0225 or Z0206, standing earlier on the line, was the
//! message a run printed, and the cause was out of sight. Here the two cases of the report,
//! through `zeff run` and through the check: one message each, Z0305.
//!
//! Whether `{ -1.0 }` should be allowed is the open decision; the grammar is unchanged.

use std::path::Path;
use zeff_engine::VERSION;
use zeff_engine::fs::MemoryFileSystem;
use zeff_engine::project::Project;
use zeff_engine::run::{check_in_project, run_script};

const IN_A_FUNCTION: &str =
    "/// a\nfn f(p: Float) -> Float { if p <= 0 { -1.0 } else { p } }\nf(0.5)\n";
const BOUND: &str = "let x = if 1 > 0 { -1.0 } else { 2.0 }\nx\n";

fn project() -> (MemoryFileSystem, Project) {
    let fs = MemoryFileSystem::new();
    fs.add_file(
        "/p/zeff.toml",
        format!("[project]\nname = \"p\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\n"),
    );
    let project = Project::open(&fs, Path::new("/p")).unwrap();
    (fs, project)
}

#[test]
fn a_run_says_z0305_and_not_that_the_block_gives_nothing() {
    let mut shown = String::new();
    for script in [IN_A_FUNCTION, BOUND] {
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
fn the_check_finds_one_error_in_each() {
    let registry = zeff_engine::registry::registry().expect("the registry builds");
    for script in [IN_A_FUNCTION, BOUND] {
        let (fs, project) = project();
        let checked = check_in_project(&fs, &project, "scripts/main.zeff", script, registry);
        let codes: Vec<&str> = checked
            .checked
            .diagnostics
            .iter()
            .map(|d| d.code.as_str())
            .collect();
        assert_eq!(codes, ["Z0305"], "{script}");
    }
}

#[test]
fn the_same_values_written_in_brackets_run() {
    for (script, value) in [
        (
            "/// a\nfn f(p: Float) -> Float { if p <= 0 { (-1.0) } else { p } }\nf(-2.0)\n",
            "-1\n",
        ),
        ("let x = if 1 > 0 { (-1.0) } else { 2.0 }\nx\n", "-1\n"),
        ("let x = if 1 > 0 { 0.0 - 1 } else { 2.0 }\nx\n", "-1\n"),
    ] {
        let (fs, project) = project();
        let outcome = run_script(&fs, &project, "scripts/main.zeff", script);
        assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
        assert_eq!(outcome.output.stdout, value, "{script}");
    }
}
