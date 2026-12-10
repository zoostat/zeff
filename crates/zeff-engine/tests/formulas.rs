//! Formula values through the engine (Language Reference, sections 3.3, 4 and 7.1; release 0.4.0,
//! step 7): binding, printing as written and combining with `+` and `-`; `type_of` and `is`; every
//! message a formula can give; and the specification's sample script, whose formulas now check
//! and whose only diagnostics are the functions and options of later releases.

use std::path::Path;
use zeff_diagnostics::{Source, Sources};
use zeff_engine::VERSION;
use zeff_engine::fs::MemoryFileSystem;
use zeff_engine::project::Project;
use zeff_engine::run::{Outcome, run_script};

fn run(script: &str) -> Outcome {
    let fs = MemoryFileSystem::new();
    fs.add_file(
        "/p/zeff.toml",
        format!("[project]\nname = \"p\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\n"),
    );
    let project = Project::open(&fs, Path::new("/p")).unwrap();
    run_script(&fs, &project, "scripts/main.zeff", script)
}

fn go(script: &str) -> (i32, String, String) {
    let outcome = run(script);
    (
        outcome.exit_code,
        outcome.output.stdout,
        outcome.output.stderr,
    )
}

#[test]
fn a_formula_binds_prints_as_written_and_combines() {
    let script = "let f = lwage ~ educ + exper + exper^2 + female\nf\nlet g = f + educ:female\ng\nf - female\nf - 1\nf - female - exper^2 + log(wage)\nlwage ~ 1\nlwage ~ x - 1\nlwage ~ -1\nlwage ~ x + 1\ntype_of(f)\nf.is(Formula)\nf.is(Frame)\n[f, g]\nprint(f, g)\n\
        let h = log(wage) ~ category(industry, contrast: sum) + base(industry, \"Retail\") + x1..x9 + a * b * c + a:b:c + (wage / hours) + to(x, Float) + a * b:c + -x + x^2^3 + log(wage)^2 + (z1..z3)\nh\nf + x1..x9 - educ\n\
        let k = 2\nk ~ k + k^2\n\
        wage~educ+exper\n\
        `hourly wage` ~ `years of education`\n\
        f - nope\n";
    let (code, stdout, stderr) = go(script);
    assert_eq!(code, 0, "{stderr}");
    insta::assert_snapshot!("formulas", format!("{stdout}--- messages ---\n{stderr}"));
}

/// A term taken out inside the formula as it is written, `- exper` after `+ exper`, is out of
/// the formula's value and of the fit; a term the formula has not is said to remove nothing
/// (found in the coverage report of 10 December 2026, release 0.10.0, step 49a4).
#[test]
fn a_term_taken_out_inside_a_formula_is_out_of_its_value() {
    let (code, stdout, stderr) = go(
        "let f = wage ~ educ + exper + age - exper\nprint(f)\nlet w = dataset(wages).where(year == 2019)\nprint(w.reg(f).estimates().n_rows())\nlet g = wage ~ educ + exper - hours\nprint(g)\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, "wage ~ educ + age\n3\nwage ~ educ + exper\n");
    assert!(
        stderr.contains("note: `- hours` removed nothing: the formula has no term `hours`"),
        "{stderr}"
    );
}

#[test]
fn a_term_inside_a_range_is_removed_when_the_range_meets_the_frame() {
    // Section 7.1: `x1..x9` is a range of variables and `f - term` is the formula less that
    // term. A range is expanded only when the formula meets a frame, so a removal applied
    // to the formula as written found no term `distance` and removed nothing (the fault
    // noted beside open decision #292). The range now keeps the name and leaves the
    // variable out when it is expanded.
    let coefficients = |formula: &str| -> String {
        let (code, stdout, stderr) = go(&format!(
            "let s = dataset(staff)\ns.reg({formula}).coef()\n"
        ));
        assert_eq!(code, 0, "{stderr}");
        assert_eq!(stderr, "", "{formula}");
        stdout
    };
    let written_out = coefficients("productivity ~ age + offer + training + tenure");
    assert!(!written_out.contains("distance"));
    assert_eq!(
        coefficients("productivity ~ age..tenure - distance"),
        written_out
    );
    assert_eq!(
        coefficients("productivity ~ (age..tenure) - distance"),
        written_out
    );
    // The whole of it, stored: the two lines of the report; a formula bound and then less a
    // term, which prints as it would be written; two terms taken out one after the other; a
    // term taken out and put back; a variable the range does not hold, said when the range
    // is expanded; and a variable no term of a formula without a range, said as before.
    let script = "let s = dataset(staff)\n\
        s.reg(productivity ~ age..tenure - distance).coef()\n\
        s.reg(productivity ~ (age..tenure) - distance).coef()\n\
        let f = productivity ~ age..tenure\n\
        f - distance\n\
        s.reg(f - distance - training).coef()\n\
        s.reg(f - distance + distance).coef()\n\
        s.reg(productivity ~ age..offer - tenure).coef()\n\
        s.reg(productivity ~ age + offer - tenure).coef()\n\
        s.reg(productivity ~ age..tenure - distance)\n";
    let (code, stdout, stderr) = go(script);
    assert_eq!(code, 0, "{stderr}");
    insta::assert_snapshot!(
        "range_less_a_term",
        format!("{stdout}--- messages ---\n{stderr}")
    );
}

/// A value of the script inside a formula is refused when the script is checked, before
/// anything runs, and never as a fault of Zeff (open decision #321; release 0.10.0, step 49d).
/// The reproducer is the script of the register's entry: a set of variables indexed inside a
/// formula ended in an internal error, since the checker read `xs[1]` as one row of a column
/// called `xs` and the step that builds the model's terms has no rule for it. Every `[ ]`
/// inside a formula is refused the same way, and so are an `if`, a `case` and a field of a
/// record inside a term's arithmetic, which reached the same internal error.
#[test]
fn a_value_of_the_script_inside_a_formula_is_refused_at_the_check() {
    let start = "print(\"ran\")\nlet staff = dataset(staff)\nlet xs = vars(age, tenure)\nlet ks = [1, 2]\nlet r = { k: 2 }\nlet f = productivity ~ age\n";
    // The reproducer, and every other place of an index the entry names.
    for (line, term) in [
        ("staff.reg(productivity ~ xs[0])", "xs[0]"),
        ("staff.reg(productivity ~ xs[1])", "xs[1]"),
        ("staff.reg(productivity ~ xs[2])", "xs[2]"),
        ("staff.reg(xs[1] ~ age)", "xs[1]"),
        ("staff.reg(productivity ~ age + ks[1])", "ks[1]"),
        ("staff.reg(productivity ~ log(age + ks[1]))", "ks[1]"),
        ("staff.reg(f + xs[1])", "xs[1]"),
        ("staff.reg(productivity ~ age[1..2])", "age[1..2]"),
        ("staff.reg(productivity ~ staff[\"age\"])", "staff[\"age\"]"),
        (
            "staff.ivreg(productivity ~ age + training, instruments: training ~ xs[1])",
            "xs[1]",
        ),
    ] {
        let (code, stdout, stderr) = go(&format!("{start}{line}\n"));
        assert_eq!(code, 1, "{line}\n{stderr}");
        assert_eq!(stdout, "", "{line}: nothing runs before the refusal");
        assert!(!stderr.contains("Z9001"), "{line}\n{stderr}");
        assert!(
            stderr.starts_with(&format!(
                "error[Z0221]: a formula takes no `[ ]`: `{term}` cannot be a term or a part of one\n"
            )),
            "{line}\n{stderr}"
        );
        // The index is underlined, and the help names what to write.
        let under = stderr
            .lines()
            .find(|l| l.contains("an index inside a formula"))
            .unwrap_or_else(|| panic!("{line}\n{stderr}"));
        assert_eq!(
            under.matches('^').count(),
            term.chars().count(),
            "{line}\n{stderr}"
        );
        assert!(
            stderr.contains("= help: name the variable itself, as in `y ~ age`; to fit a model for each variable of a set, loop over it: `for x in xs { d.reg(y ~ x) }`"),
            "{line}\n{stderr}"
        );
        assert_eq!(stderr.matches("error[").count(), 1, "{line}\n{stderr}");
    }
    // The loop the help names runs.
    let (code, stdout, stderr) = go(&format!(
        "{start}for x in xs {{ print(staff.reg(productivity ~ x).n_obs()) }}\n"
    ));
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout.lines().count(), 3, "{stdout}");
    // The other values that reached the same internal error.
    for (line, what) in [
        (
            "staff.reg(productivity ~ age + (if true { tenure } else { age }))",
            "an `if`",
        ),
        (
            "staff.reg(productivity ~ log(if true { tenure } else { age }))",
            "an `if`",
        ),
        (
            "staff.reg(productivity ~ log(case { age > 30 => tenure, _ => age }))",
            "a `case`",
        ),
        (
            "staff.reg(productivity ~ log(age + { k: 1 }.k))",
            "a field of a record",
        ),
    ] {
        let (code, stdout, stderr) = go(&format!("{start}{line}\n"));
        assert_eq!(code, 1, "{line}\n{stderr}");
        assert_eq!(stdout, "", "{line}: nothing runs before the refusal");
        assert!(!stderr.contains("Z9001"), "{line}\n{stderr}");
        assert!(
            stderr.starts_with(&format!(
                "error[Z0401]: {what} cannot be part of a term: a term is computed from the variables of the frame\n"
            )),
            "{line}\n{stderr}"
        );
    }
    // Outside a formula an index is what it was.
    let (code, stdout, stderr) = go(&format!("{start}print(ks[2])\nprint(xs[1])\n"));
    assert_eq!(code, 1);
    assert_eq!(stdout, "");
    assert!(
        stderr.starts_with("error[Z0221]: `[ ]` indexes a list or a mapping, not a Vars\n"),
        "{stderr}"
    );
    let (code, stdout, stderr) = go(
        "let ks = [1, 2]\nprint(ks[2])\nlet w = dataset(wages)\nlet v = w.add(one = wage[1])\nprint(v.min(one) == v.max(one))\nprint(v.head(1).mean(wage) == v.mean(one))\n",
    );
    assert_eq!((code, stdout.as_str()), (0, "2\ntrue\ntrue\n"), "{stderr}");
    // In `fe:`, whose terms are read as a formula's are, the refusal names `fe:`; and a
    // refused instrument is not counted as an instrument left out.
    let (code, stdout, stderr) = go(&format!(
        "{start}staff.reg(productivity ~ age, fe: xs[1])\n"
    ));
    assert_eq!((code, stdout.as_str()), (1, ""));
    assert!(
        stderr.starts_with(
            "error[Z0221]: `fe:` takes no `[ ]`: `xs[1]` cannot be a fixed effect\n"
        ) && stderr.contains("= help: name the variable itself, as in `fe: firm`; to fit a model for each variable of a set, loop over it: `for x in xs { d.reg(y ~ z, fe: x) }`")
            && stderr.matches("error[").count() == 1,
        "{stderr}"
    );
    let (code, stdout, stderr) = go(&format!(
        "{start}for x in xs {{ print(staff.reg(productivity ~ training, fe: x).n_obs()) }}\n"
    ));
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout.lines().count(), 3, "{stdout}");
    let (_, _, stderr) = go(&format!(
        "{start}staff.ivreg(productivity ~ age + training, instruments: training ~ log(\"offer\"))\n"
    ));
    assert!(
        !stderr.contains("Z0804") && stderr.matches("error[").count() == 1,
        "{stderr}"
    );
    // The same gap where an expression is written over the terms of a fit, in `test` and in
    // `derive`: an `if`, a `case` and a field of a record ended in the same internal error.
    let fit =
        "print(\"ran\")\nlet m = dataset(wages).where(year == 2019).reg(wage ~ educ + exper)\n";
    for (line, what, help) in [
        (
            "m.test((if true { educ } else { exper }) == 0)",
            "an `if`",
            "a restriction is an equality over the terms",
        ),
        (
            "m.test(educ == { k: 1 }.k)",
            "a field of a record",
            "a restriction is an equality over the terms",
        ),
        (
            "m.derive(ratio = educ / (case { educ > 0 => exper, _ => educ }))",
            "a `case`",
            "a definition is an expression over the terms",
        ),
    ] {
        let (code, stdout, stderr) = go(&format!("{fit}{line}\n"));
        assert_eq!(code, 1, "{line}\n{stderr}");
        assert_eq!(stdout, "", "{line}: nothing runs before the refusal");
        assert!(!stderr.contains("Z9001"), "{line}\n{stderr}");
        assert!(
            stderr.starts_with(&format!(
                "error[Z0401]: {what} cannot be part of an expression over the terms of a fit\n"
            )) && stderr.contains(&format!("= help: {help}, such as "))
                && stderr.contains("; a name in it is read as a term of the fit, so a number is written as a number\n"),
            "{line}\n{stderr}"
        );
    }
    // A definition that is arithmetic over the terms is computed as before.
    let (code, stdout, stderr) = go(&format!("{fit}print(m.derive(ratio = educ / exper))\n"));
    assert_eq!(code, 0, "{stderr}");
    assert!(
        stdout.starts_with("ran\n") && stdout.contains("ratio "),
        "{stdout}"
    );
}

#[test]
fn every_message() {
    let scripts = [
        "let f = ~ educ + exper\n",
        "let f = y ~ . - id\n",
        "let f = y ~ x as a\n",
        "let f = y ~ x ~ z\n",
        "let f = y ~ log((a:b))\n",
        "let f = y ~ \"x\"\n",
        "let f = y ~ 2\n",
        "let f = y ~ [a, b]\n",
        "let f = y ~ x1..x9:z\n",
        "let f = y ~ x:2\n",
        "let f = y ~ x * \"a\"\n",
        "let f = y ~ x1..x9 * z\n",
        "let f = y ~ (a + b)^2\n",
        "let f = y ~ (a + b)\n",
        "let f = y ~ (a + b + c)^3 + (a - b)^2\n",
        "let f = y ~ frame(x = [1])\n",
        "let f = y ~ dataset(wages)\n",
        "let f = a:b ~ x\n",
        "let f = y ~ x\nf * 2\n",
        "let f = y ~ x\n2 + f\n",
        "let f = y ~ x\nf == f\n",
        "let f = y ~ x\nlet g = -f\n",
        "let f = y ~ x\nlet g = z ~ w\nf + g\n",
        "let f = y ~ x\nf + 2\n",
        "dataset(wages).where(wage ~ educ)\n",
        "let f = y ~ x\nf[1]\n",
        "let f = y ~ x\nf.n_rows()\n",
    ];
    let mut all = String::new();
    for script in scripts {
        let (code, stdout, stderr) = go(script);
        all.push_str(&format!("> {script}{stdout}{stderr}[exit {code}]\n\n"));
    }
    insta::assert_snapshot!("every_message", all);
}

/// The sample script of the specification: every formula in it checks, and the diagnostics that
/// remain are the functions and constructs of later releases.
#[test]
fn the_sample_script_checks_its_formulas() {
    let text = include_str!("../../../docs/spec/zeff_samples.zeff");
    let registry = zeff_engine::registry::registry().expect("the registry builds");
    let checked = zeff_ir::check_source("zeff_samples.zeff", text, registry);
    let mut sources = Sources::new();
    sources.add(Source::new("zeff_samples.zeff", text));
    let rendered: Vec<String> = checked
        .diagnostics
        .iter()
        .map(|d| {
            d.render(&sources)
                .lines()
                .take(2)
                .map(|l| l.trim_end().to_string())
                .collect::<Vec<_>>()
                .join("\n")
        })
        .collect();
    let text = rendered.join("\n");
    for refused in ["a formula", "Z0322", "Z0321", "W0503", "not a term"] {
        assert!(
            !text.contains(refused),
            "a formula of the sample script was refused: {refused}\n{text}"
        );
    }
    insta::assert_snapshot!("sample_script_check", text);
}
