//! `version()` and `help(name)` (catalogue rows 65 and 66; Engine and Project Specification,
//! section 9.1; release 0.11.0, step 36): the version of the engine, and the page `zeff help`
//! prints, from inside a script, for every page of the engine and for the functions of the
//! project.

use std::path::Path;
use zeff_engine::VERSION;
use zeff_engine::fs::MemoryFileSystem;
use zeff_engine::project::Project;
use zeff_engine::run::{Outcome, run_script};
use zeff_registry::spec::receiver_types;

const SMALL: &str = "/// Half of a number.\nfn _half(x: Float) -> Float { x / 2 }\n\n/// A quarter of a number.\n///\n/// Halves it twice.\n///\n/// x: The number.\n/// returns: Its quarter.\n///\n/// > fourth(8)\n/// 2\nfn fourth(x: Float) -> Float { _half(_half(x)) }\n\n/// The project's own `mean`, to stand before the engine's.\n/// x: The number.\n/// returns: The number.\n/// > small::mean(1)\n/// 1\nfn mean(x: Float) -> Float { x }\n";

/// What `script` prints and says in a project with the module `small`.
fn run(script: &str) -> Outcome {
    let fs = MemoryFileSystem::new();
    fs.add_file(
        "/p/zeff.toml",
        format!("[project]\nname = \"p\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\n"),
    );
    fs.add_file("/p/functions/small.zeff", SMALL);
    let project = Project::open(&fs, Path::new("/p")).unwrap();
    run_script(&fs, &project, "scripts/main.zeff", script)
}

/// What a script prints, with no message at all.
fn prints(script: &str) -> String {
    let outcome = run(script);
    assert_eq!(outcome.exit_code, 0, "{script}:\n{}", outcome.output.stderr);
    assert_eq!(outcome.output.stderr, "", "{script}: no message expected");
    outcome.output.stdout
}

fn stored(function: &str, dataset: &str) -> zeff_validation::Check {
    zeff_validation::check(function, zeff_validation::STORED, dataset)
}

#[test]
fn version_is_the_version_of_the_engine() {
    let line = format!("{VERSION}\n");
    assert_eq!(prints("version()\n"), line);
    assert_eq!(prints("print(version())\n"), line);
    // Inside a function too: it reads nothing outside the engine.
    assert_eq!(
        prints("/// The engine.\nfn made_by() -> Str { version() }\nmade_by()\n"),
        line
    );
    assert_eq!(
        prints("version().is(Str)\nversion().split(r\"\\.\").len()\n"),
        "true\n3\n"
    );
    // A project file that names the version `version()` gives opens on this engine.
    let fs = MemoryFileSystem::new();
    let pin = prints("version()\n");
    fs.add_file(
        "/q/zeff.toml",
        format!(
            "[project]\nname = \"q\"\nzeff = \"{}\"\nedition = \"preview\"\n",
            pin.trim()
        ),
    );
    let project = Project::open(&fs, Path::new("/q")).unwrap();
    let outcome = run_script(&fs, &project, "scripts/main.zeff", "1\n");
    assert_eq!((outcome.exit_code, outcome.output.stderr.as_str()), (0, ""));
    let outcome = run("version(1)\n");
    assert_eq!(outcome.exit_code, 1);
    stored("version", "the engine itself").agreed(
        "the version printed, bound to a name and from inside a function",
        3,
    );
    stored("version", "the project file")
        .agreed("the version a project file pins this engine by", 1);
    stored("version", "edge cases").edge("an argument given", "an error, Z0407");
}

/// Every page the engine has, function, package, dataset, code and part of the language: `help`
/// prints exactly what `zeff help` does.
#[test]
fn help_prints_the_page_the_command_prints_for_every_name() {
    let registry = zeff_engine::registry::registry().unwrap();
    let mut names: Vec<String> = Vec::new();
    names.extend(registry.functions().iter().map(|f| f.spec.name.to_string()));
    names.extend(registry.datasets().iter().map(|d| d.spec.name.to_string()));
    names.extend(registry.packages_shipped().iter().map(ToString::to_string));
    names.sort();
    names.dedup();
    // The project's `mean` is another page, below.
    names.retain(|name| name != "mean");
    let bare = names.len();
    assert!(bare > 280, "{bare} names");
    names.extend(
        zeff_engine::explain::codes()
            .iter()
            .map(ToString::to_string),
    );
    for words in [
        "methods",
        "method clustered standard errors",
        "language",
        "language formulas",
        "for",
        "package plot",
        "plot of a result",
        "quasi",
        "days_between",
    ] {
        names.push(words.to_string());
    }
    let mut script = String::new();
    let mut expected = String::new();
    for name in &names {
        let plain = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        // `dag` is a word of the language, and stands in quotes.
        let reserved = !zeff_syntax::parse("x", &format!("f({name})\n"))
            .diagnostics
            .is_empty();
        if plain && !reserved {
            script.push_str(&format!("help({name})\n"));
            expected.push_str(&zeff_engine::help::text(name).expect(name));
        }
        script.push_str(&format!("help(\"{name}\")\n"));
        expected.push_str(&zeff_engine::help::text(name).expect(name));
    }
    assert!(prints(&script) == expected, "a page differs");
    stored("help", "every page of the engine").agreed(
        "the page printed for each function, package, dataset and code, against the page of the command line",
        names.len(),
    );
}

/// `help("RegFit.residuals")`: every function that is called on a type, by each type it is
/// written with, is found, and is the function of that type.
#[test]
fn a_function_is_found_by_the_type_it_is_called_on() {
    let registry = zeff_engine::registry::registry().unwrap();
    let mut asked = 0;
    for f in registry.functions() {
        let Some(receiver) = f.spec.receiver() else {
            continue;
        };
        for ty in receiver_types(receiver.ty) {
            let mut types = vec![ty.split('<').next().unwrap()];
            if ty == "Result" {
                types.extend(zeff_registry::spec::RESULT_KINDS);
            }
            for ty in types {
                let words = format!("{ty}.{}", f.spec.name);
                let page = zeff_engine::help::text(&words).expect(&words);
                assert!(page.starts_with(f.spec.name), "{words}");
                assert!(page.contains(&f.doc.summary), "{words}");
                asked += 1;
            }
        }
    }
    assert!(asked > 150, "{asked} asked");
    // Of a type and of what it holds; of a release to come; and of no such type.
    assert_eq!(
        zeff_engine::help::text("Column<Float>.len"),
        zeff_engine::help::text("Column.len")
    );
    let later = zeff_engine::help::text("DidFit.combine").unwrap();
    assert!(later.starts_with("`combine` arrives with"), "{later}");
    stored("help", "every method of the engine").agreed(
        "the page of `Type.function` names the function and gives its summary",
        asked,
    );
}

#[test]
fn the_pages_of_the_project() {
    let shown = prints(
        "use functions::small\n/// The share of a part in its total, in per cent.\nfn percent(part: Float, total: Float) -> Float { 100 * part / total }\nhelp(percent)\nhelp(fourth)\nhelp(\"small::fourth\")\nhelp(_half)\nhelp(mean)\n",
    );
    insta::assert_snapshot!("pages_of_the_project", shown);
    // A name held by a binding or a loop variable is that name.
    let page = zeff_engine::help::text("publish").unwrap();
    assert_eq!(
        prints(
            "let asked = \"publish\"\nhelp(asked)\nfor one in [\"publish\"] { help(one) }\n/// Its page.\nfn page_of(what: Str) -> Bool {\n    help(what)\n    true\n}\nlet done = page_of(\"publish\")\n"
        ),
        page.repeat(3)
    );
    stored("help", "a project of four functions").agreed(
        "the pages of a script's function, a module's function and a private helper, against the stored pages",
        5,
    );
    stored("help", "edge cases").edge(
        "a function of the project with the name of one of the engine",
        "the page of the project's",
    );
}

#[test]
fn what_help_and_a_private_helper_refuse() {
    let mut all = String::new();
    for script in [
        "help(ttest)\n",
        "help(\"nothing like it\")\n",
        "help(\"TestResult.vif\")\n",
        "help(\"Fram.append\")\n",
        "help(\"\")\n",
        "help(dist.normal)\n",
        "help(name: RegFit.vif)\n",
        "help(1)\n",
        "help()\n",
        "let page = help(reg)\n",
        "version(1)\n",
        "version() + 1\n",
    ] {
        let outcome = run(script);
        assert_eq!(outcome.exit_code, 1, "{script}");
        assert_eq!(outcome.output.stdout, "", "{script}");
        all.push_str(&format!("## {script}{}\n", outcome.output.stderr));
    }
    insta::assert_snapshot!("help_messages", all);
    let edge = stored("help", "edge cases");
    edge.edge(
        "a name that has no page",
        "an error, Z0101, with the nearest name",
    );
    edge.edge(
        "a name with a point and without quotes",
        "an error, Z0401, with the quotes",
    );
    edge.edge("an empty text", "an error, Z0101");
}
