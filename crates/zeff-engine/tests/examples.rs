//! The example runner: every example of every registered function prints what its page says, and
//! an example that does not is reported with what it printed.

use zeff_engine::examples::{ExampleFailure, run_examples};
use zeff_engine::fs::FileSystem;
use zeff_engine::registry::registry;
use zeff_registry::{Catalogue, FunctionSpec, ParamSpec, Registry};

#[test]
fn every_example_of_every_registered_function_prints_what_its_page_says() {
    let registry = registry().unwrap_or_else(|e| panic!("{e:?}"));
    let failures = run_examples(registry);
    let shown: Vec<String> = failures.iter().map(ToString::to_string).collect();
    assert!(failures.is_empty(), "\n{}", shown.join("\n"));
    assert!(
        registry
            .functions()
            .iter()
            .all(|f| !f.doc.examples.is_empty())
    );
}

#[test]
fn an_example_that_prints_something_else_is_reported() {
    let help: &'static str = "# sign\n\n## Summary\n-1, 0 or 1\n\n## Description\nTests.\n\n## Arguments\n- x: The value.\n\n## Value\nAn Int.\n\n## Details\nExact.\n\n## Coming from R or Stata\n| sign(x) | sign(x) | sign(x) |\n\n## References\nieee754\n\n## See also\nsign\n\n## Examples\n// A positive number.\n> sign(42)\n1\n\n// A negative number, with the wrong answer on the page.\n> sign(-1)\n2\n";
    let spec = FunctionSpec {
        name: "sign",
        package: "core",
        method: false,
        params: vec![ParamSpec::required("x", "Float")],
        rest: None,
        returns: "Int",
        diagnostics: vec![],
        help,
        accuracy: None,
    };
    // The bodies come from the engine's registry; a fixture registry with the same names runs them.
    let fixture = Registry::build_with(vec![spec], Catalogue::compiled().unwrap()).unwrap();
    let failures = run_examples(&fixture);
    assert_eq!(failures.len(), 1, "{failures:?}");
    let failure: &ExampleFailure = &failures[0];
    assert_eq!((failure.function.as_str(), failure.example), ("sign", 2));
    assert_eq!(failure.expected, ["2"]);
    assert_eq!(failure.found, ["-1"]);
    let text = failure.to_string();
    assert!(
        text.contains("example 2 of core::sign prints something else than its page says"),
        "{text}"
    );
    assert!(
        text.contains("the page says:") && text.contains("it printed:"),
        "{text}"
    );
}

#[test]
fn an_example_that_fails_to_run_is_reported_with_the_error() {
    let help: &'static str = "# sign\n\n## Summary\n-1, 0 or 1\n\n## Description\nTests.\n\n## Arguments\n- x: The value.\n\n## Value\nAn Int.\n\n## Details\nExact.\n\n## Coming from R or Stata\n| sign(x) | sign(x) | sign(x) |\n\n## References\nieee754\n\n## See also\nsign\n\n## Examples\n// A name that is not bound.\n> sign(nothing_here)\n1\n";
    let spec = FunctionSpec {
        name: "sign",
        package: "core",
        method: false,
        params: vec![ParamSpec::required("x", "Float")],
        rest: None,
        returns: "Int",
        diagnostics: vec![],
        help,
        accuracy: None,
    };
    let fixture = Registry::build_with(vec![spec], Catalogue::compiled().unwrap()).unwrap();
    let failures = run_examples(&fixture);
    assert_eq!(failures.len(), 1);
    assert!(
        failures[0].found.iter().any(|l| l.contains("error[Z0101]")),
        "{:?}",
        failures[0].found
    );
}

/// The engine's registry with one page altered: every function and dataset, since an example
/// calls functions beyond its own.
fn registry_with(alter: impl Fn(&mut FunctionSpec)) -> Registry {
    let registry = registry().unwrap_or_else(|e| panic!("{e:?}"));
    let mut specs: Vec<FunctionSpec> = registry
        .functions()
        .iter()
        .map(|f| {
            let mut spec = f.spec.clone();
            // A function written in Zeff has the diagnostics of its body declared after the
            // registry is built, so its page was held to the contract without them; it is
            // given back as it was built.
            if f.doc.mistake_example.is_none() {
                spec.diagnostics.clear();
            }
            spec
        })
        .collect();
    for spec in &mut specs {
        alter(spec);
    }
    Registry::build_with(specs, Catalogue::compiled().unwrap())
        .and_then(|r| r.with_datasets(zeff_datasets::dataset_specs()))
        .unwrap_or_else(|e| panic!("{e:?}"))
}

#[test]
fn each_of_two_pages_that_share_a_name_has_its_own_mistake_run() {
    // `histogram` is a function of a frame and a function of a plot, each with a page and a
    // common mistake of its own (release 0.10.0, step 43a: the runner read the first page's
    // mistake for both, so the second page's was never run). Here the page of a frame is given
    // a lie under its wrong call, the page of a plot is left as it is, and the lie is found.
    let truth = "error[Z0401]: `histogram` counts the rows in bins along `x`";
    let fixture = registry_with(|spec| {
        if spec.name != "histogram" {
            return;
        }
        if spec.on() == "Frame" {
            assert!(
                spec.help.contains(truth),
                "the page of a frame as it stands"
            );
            let lie = spec
                .help
                .replace(truth, "error[Z0401]: what the engine does not say");
            spec.help = Box::leak(lie.into_boxed_str());
        } else {
            assert!(
                !spec.help.contains(truth),
                "the two pages differ in their mistakes"
            );
        }
    });
    assert_eq!(fixture.named("histogram").len(), 2);
    let failures = run_examples(&fixture);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert_eq!(failures[0].code, ["dataset(wages).histogram(industry)"]);
    assert!(
        failures[0].found[0].starts_with(truth),
        "{:?}",
        failures[0].found
    );
    assert!(failures[0].expected[0].contains("what the engine does not say"));
}

#[test]
fn an_example_that_draws_a_warning_of_the_check_is_reported() {
    // A warning of the check is printed before the run and so under no example; a page whose
    // example drew one would hide it from its reader. Here the page of `n` is given an example
    // that binds the name `n` and then calls the function, which is W0101; what the example
    // prints is on the page as the engine prints it, so the warning is the one thing wrong.
    let fixture = registry_with(|spec| {
        if spec.name != "n" || spec.package != "data" {
            return;
        }
        let statements = spec.help.lines().filter(|l| l.starts_with("> ")).count();
        let page = format!(
            "{}\n// The name bound to a number, and the function then called.\n> let n = 5\n> dataset(wages).aggregate(rows = n())\nframe · 1 row × 1 variable\n\n       rows\n  1   18412\nnote: the panel declaration `worker × year` dropped: `aggregate` summarised the rows (line {})\n",
            spec.help.trim_end(),
            // The page's statements, less the one of its common mistake, and the two added.
            statements - 1 + 2
        );
        spec.help = Box::leak(page.into_boxed_str());
    });
    let failures = run_examples(&fixture);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert_eq!(
        (failures[0].function.as_str(), failures[0].code[0].as_str()),
        ("n", "let n = 5")
    );
    assert_eq!(
        failures[0].found[..2],
        [
            "warning[W0101]: `n` hides the function `data::n`",
            "  = help: the function is still reachable as `data::n`; a different name avoids the confusion"
        ],
        "{:?}",
        failures[0].found
    );
    assert!(
        failures[0].expected[0].starts_with("(no warning of the check"),
        "{:?}",
        failures[0].expected
    );
}

#[test]
fn the_fixture_project_has_the_file_the_pages_read() {
    let (fs, project) = zeff_engine::examples::fixture_project();
    let path = project.resolve_read(&fs, "data/wages.csv").unwrap();
    assert!(fs.is_file(&path));
}

/// Every example of the help is written as the formatter writes it (open decision #376: every
/// script of the repository formatted with the ten rules; release 0.11.0, step 5): the
/// examples and the common mistake of every function and dataset, written in Rust or in Zeff,
/// and the example of every page of the language and of the index of methods. A mistake that
/// does not parse is left out, since it is written to show what the parser says.
#[test]
fn every_example_of_the_help_is_formatted() {
    use zeff_syntax::format::format;
    let registry = registry().unwrap_or_else(|e| panic!("{e:?}"));
    let mut examples: Vec<(String, &[String])> = Vec::new();
    for f in registry.functions() {
        let name = format!("{}::{}", f.spec.package, f.spec.name);
        for example in f.doc.examples.iter().chain(f.doc.mistake_example.iter()) {
            examples.push((name.clone(), &example.code));
        }
    }
    for d in registry.datasets() {
        for example in &d.doc.examples {
            examples.push((format!("datasets::{}", d.spec.name), &example.code));
        }
    }
    let language = zeff_engine::language_pages::index().unwrap_or_else(|e| panic!("{e:?}"));
    for page in &language {
        examples.push((format!("language::{}", page.slug), &page.example.code));
    }
    let topics = zeff_engine::methods::index().unwrap_or_else(|e| panic!("{e:?}"));
    for method in topics.iter().flat_map(|topic| &topic.methods) {
        examples.push((format!("methods::{}", method.slug), &method.example.code));
    }
    let mut formatted = 0;
    for (name, code) in &examples {
        let text: String = code.iter().map(|line| format!("{line}\n")).collect();
        if let Ok(written) = format("main.zeff", &text) {
            assert!(
                written == text,
                "an example of {name} is not formatted:\n{text}what the formatter writes:\n{written}"
            );
            formatted += 1;
        }
    }
    assert!(
        formatted >= 1500,
        "{formatted} of {} examples",
        examples.len()
    );
}
