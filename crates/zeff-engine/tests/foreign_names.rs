//! R's and Stata's names answered (open decision #213; release 0.10.0, step 31). Where a call
//! names no function and the name is what R or Stata calls exactly one function of this
//! engine, Z0103 names that function, read from the catalogue's column of equivalents. Here:
//! every such answer names a function that exists and is not the name itself; the whole
//! table of answers, stored, so that it is read when the catalogue changes; and the four
//! names of the checklist through the check, in a formula, as a method and as a function.

use std::path::Path;
use zeff_engine::VERSION;
use zeff_engine::fs::MemoryFileSystem;
use zeff_engine::project::Project;
use zeff_engine::registry::registry;
use zeff_engine::run::run_script;
use zeff_registry::{foreign_answer, foreign_answers};

#[test]
fn every_answer_names_a_function_that_exists() {
    let registry = registry().expect("the registry builds");
    let answers = foreign_answers(registry);
    assert!(answers.len() > 60, "{}", answers.len());
    let mut table = String::new();
    for (from, name, function) in &answers {
        // The function is one of this engine, and the name is not one: a name that is a
        // function never reaches Z0103.
        assert!(!registry.named(function).is_empty(), "{name} -> {function}");
        assert!(registry.named(name).is_empty(), "{name}");
        assert_ne!(name, function);
        table.push_str(&format!("{from:<5}  {name:<22} {function}\n"));
    }
    insta::assert_snapshot!("foreign_names", table);
    // The names the entry and the checklist give.
    let answer = |name: &str| foreign_answer(registry, name);
    assert_eq!(answer("factor"), Some(("R", "category".to_string())));
    assert_eq!(answer("mutate"), Some(("R", "add".to_string())));
    assert_eq!(answer("lm"), Some(("R", "reg".to_string())));
    assert_eq!(answer("regress"), Some(("Stata", "reg".to_string())));
    // A name the catalogue gives to several functions has no one answer; a name that is a
    // function of Zeff, and a name nobody uses, have none.
    assert_eq!(answer("egen"), None);
    assert_eq!(answer("reg"), None);
    assert_eq!(answer("nothing_of_the_kind"), None);
    // A name Zeff's own catalogue has for a later release is answered with when it arrives
    // (`arrange`, which is also dplyr's word for `sort`).
    assert_eq!(answer("arrange"), None);
    // A name Zeff itself had until 0.9.0 keeps its own, more exact, answer.
    assert_eq!(answer("probit"), None);
    assert_eq!(answer("roc"), None);
    // What the column of equivalents holds that is no name of a function: a letter, the
    // first word of a phrase, a function another is only used with.
    for word in ["c", "i", "a", "d", "the", "pairs"] {
        assert_eq!(answer(word), None, "{word}");
    }
}

fn messages(script: &str) -> String {
    let fs = MemoryFileSystem::new();
    fs.add_file(
        "/p/zeff.toml",
        format!("[project]\nname = \"p\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\n"),
    );
    let project = Project::open(&fs, Path::new("/p")).unwrap();
    let outcome = run_script(&fs, &project, "scripts/main.zeff", script);
    format!(
        "> {script}{}[exit {}]\n\n",
        outcome.output.stderr, outcome.exit_code
    )
}

#[test]
fn z0103_answers_with_the_function_of_zeff() {
    let scripts = [
        // The commonest R line for a categorical regressor, inside a formula.
        "let w = dataset(wages)\nw.reg(log(wage) ~ educ + factor(industry))\n",
        // A verb of dplyr as a method, and R's regression as a function.
        "let w = dataset(wages)\nw.mutate(twice = wage * 2)\n",
        "let w = dataset(wages)\nlm(wage ~ educ, w)\n",
        // Stata's command; one that stands for several functions is answered as before.
        "let w = dataset(wages)\nw.regress(wage ~ educ)\n",
        "let w = dataset(wages)\nw.egen(m = wage)\n",
        // A name with a dot, as R writes its tests.
        "let w = dataset(wages)\nt.test(w.wage)\n",
        // R's way of writing a list, which no one function of Zeff answers.
        "let x = c(1, 2, 3)\n",
        // A slip of the pen is still answered with the near name.
        "let w = dataset(wages)\nw.sumary()\n",
    ];
    let all: String = scripts.iter().map(|s| messages(s)).collect();
    insta::assert_snapshot!("z0103_foreign_names", all);
    assert!(all.contains("R's `factor` is `category` in Zeff"));
}
