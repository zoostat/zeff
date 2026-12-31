//! The pages of the language (open decision #211, item 8; release 0.10.0, step 44g): every
//! page has the shape of a page of the language; every function a page names is the
//! registry's, and no word a page is found by is already a function's; every example prints
//! what its page says; the folder, `order.txt` and the compiled list are the same; and the
//! list and a page print as stored.

use std::collections::BTreeSet;
use std::path::Path;
use zeff_engine::examples::run_language_examples;
use zeff_engine::help::help_text;
use zeff_engine::language_page_list::PAGES;
use zeff_engine::language_pages::{self, LanguageError, LanguagePage};
use zeff_engine::registry::registry;

fn index() -> Vec<LanguagePage> {
    language_pages::index().unwrap_or_else(|errors| {
        let shown: Vec<String> = errors.iter().map(ToString::to_string).collect();
        panic!("\n{}", shown.join("\n"))
    })
}

#[test]
fn every_page_is_listed_and_found_by_its_name_and_its_words() {
    let pages = index();
    assert_eq!(pages.len(), PAGES.len());
    for page in &pages {
        assert_eq!(
            language_pages::find(&pages, &page.name.to_uppercase()),
            Some(page)
        );
        assert_eq!(language_pages::find(&pages, &page.slug), Some(page));
        for word in &page.words {
            assert_eq!(language_pages::of_word(&pages, word), Some(page));
        }
    }
    assert!(language_pages::find(&pages, "no such page").is_none());
    // The backticks of a name may be left out.
    assert_eq!(
        language_pages::find(&pages, "names and let").map(|p| p.slug.as_str()),
        Some("names-and-let")
    );
    // A word is found as it is written, capitals and all: `NA` is a word and `na` is not.
    assert!(language_pages::of_word(&pages, "NA").is_some());
    assert!(language_pages::of_word(&pages, "na").is_none());
}

#[test]
fn the_compiled_list_is_the_folder() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("language_pages");
    let mut on_disk = BTreeSet::new();
    for page in std::fs::read_dir(&root).unwrap() {
        let page = page.unwrap().path();
        if page.file_name().unwrap() == "order.txt" {
            continue;
        }
        assert_eq!(
            page.extension().and_then(|e| e.to_str()),
            Some("md"),
            "{}",
            page.display()
        );
        let slug = page.file_stem().unwrap().to_string_lossy().to_string();
        // What is compiled in is the file as it stands.
        let text = std::fs::read_to_string(&page).unwrap();
        let compiled = PAGES
            .iter()
            .find(|(s, _)| *s == slug)
            .unwrap_or_else(|| panic!("{slug}.md is not in src/language_page_list.rs"));
        assert_eq!(compiled.1, text, "{slug}.md");
        on_disk.insert(slug);
    }
    let compiled: BTreeSet<String> = PAGES.iter().map(|(s, _)| s.to_string()).collect();
    assert_eq!(compiled, on_disk);
}

#[test]
fn every_function_a_page_names_is_the_engines_and_no_word_is_taken() {
    let registry = registry().unwrap_or_else(|e| panic!("{e:?}"));
    let errors = language_pages::check(&index(), registry);
    let shown: Vec<String> = errors.iter().map(ToString::to_string).collect();
    assert!(errors.is_empty(), "\n{}", shown.join("\n"));
}

#[test]
fn every_example_of_a_page_prints_what_its_page_says() {
    let registry = registry().unwrap_or_else(|e| panic!("{e:?}"));
    let failures = run_language_examples(&index(), registry);
    let shown: Vec<String> = failures.iter().map(ToString::to_string).collect();
    assert!(failures.is_empty(), "\n{}", shown.join("\n"));
}

/// A page that is right, to be spoilt one way at a time.
const GOOD: &str = "# A part\n\n## Summary\nWhat it is, in a line.\n\n## What it is\nA sentence.\nMore of it.\n\nA second paragraph.\n\n## Example\n> 1 + 1\n2\n\n## Rules worth knowing\n- A rule\n  that runs on.\n- Another.\n\n## Coming from R or Stata\n| a | b | c |\n\nA sentence under the table.\n\n## Functions\nlen, to\n\n## Words\nfor, in\n";

fn problem(page: &str) -> String {
    match language_pages::parse("a-part", page) {
        Err(LanguageError::Malformed { problem, .. }) => problem,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_page_is_read_part_by_part() {
    let page = language_pages::parse("a-part", GOOD).unwrap();
    assert_eq!(page.name, "A part");
    assert_eq!(page.summary, "What it is, in a line.");
    assert_eq!(
        page.about,
        ["A sentence. More of it.", "A second paragraph."]
    );
    assert_eq!(page.example.code, ["1 + 1"]);
    assert_eq!(page.example.output, ["2"]);
    assert_eq!(page.rules, ["A rule that runs on.", "Another."]);
    assert_eq!(page.counterparts, [["a", "b", "c"].map(String::from)]);
    assert_eq!(page.counterparts_note, ["A sentence under the table."]);
    assert_eq!(page.functions, ["len", "to"]);
    assert_eq!(page.words, ["for", "in"]);
    // The functions and the words may be left out.
    let without = GOOD.split("## Functions").next().unwrap();
    let page = language_pages::parse("a-part", without).unwrap();
    assert!(page.functions.is_empty() && page.words.is_empty());
}

#[test]
fn each_way_a_page_can_be_wrong_is_caught() {
    assert!(problem("A part\n").contains("first line"));
    assert!(problem(&GOOD.replace("## What it is\n", "## What it was\n")).contains("not a part"));
    assert!(
        problem(&GOOD.replace(
            "## Summary\nWhat it is, in a line.",
            "## Summary\nNo full stop"
        ))
        .contains("full stop")
    );
    // The parts in their order.
    let swapped = GOOD
        .replace("## Functions", "## X")
        .replace("## Words", "## Functions")
        .replace("## X", "## Words");
    assert!(problem(&swapped).contains("out of order"));
    // The example: statements, then what they printed, once.
    assert!(problem(&GOOD.replace("> 1 + 1\n2\n", "2\n")).contains("starts with its statements"));
    assert!(problem(&GOOD.replace("> 1 + 1\n2\n", "> 1 + 1\n")).contains("one example"));
    assert!(
        problem(&GOOD.replace("> 1 + 1\n2\n", "> 1 + 1\n2\n> 2 + 2\n4\n")).contains("one example")
    );
    // The rules are bullets.
    assert!(problem(&GOOD.replace("- A rule\n", "A rule\n")).contains("bullets"));
    assert!(
        problem(&GOOD.replace("- A rule\n  that runs on.\n- Another.\n", "")).contains("no rule")
    );
    // The table: three cells to a row, above any sentence.
    assert!(problem(&GOOD.replace("| a | b | c |", "| a | b |")).contains("three cells"));
    assert!(problem(&GOOD.replace("| a | b | c |\n", "")).contains("has no row"));
    assert!(
        problem(&GOOD.replace(
            "A sentence under the table.\n",
            "A sentence.\n| d | e | f |\n"
        ))
        .contains("above any sentence")
    );
}

#[test]
fn a_function_the_engine_has_not_and_a_word_that_is_taken_are_caught() {
    let registry = registry().unwrap_or_else(|e| panic!("{e:?}"));
    let mut page = language_pages::parse("a-part", GOOD).unwrap();
    page.functions.push("no_such_function".to_string());
    // `reg` is a function, `plot` a function and a package, `wages` a dataset, and `methods`
    // a word of the help command itself.
    page.words = ["for", "reg", "plot", "wages", "methods"]
        .map(String::from)
        .to_vec();
    let errors = language_pages::check(&[page], registry);
    let taken = |word: &str| LanguageError::WordTaken {
        slug: "a-part".to_string(),
        word: word.to_string(),
    };
    assert_eq!(
        errors,
        [
            LanguageError::NoSuchFunction {
                slug: "a-part".to_string(),
                function: "no_such_function".to_string(),
            },
            taken("reg"),
            taken("plot"),
            taken("wages"),
            taken("methods"),
        ]
    );
    // A name two functions share must say which.
    let mut page = language_pages::parse("a-part", GOOD).unwrap();
    page.words.clear();
    page.functions = ["append", "append of a frame", "append of a plot"]
        .map(String::from)
        .to_vec();
    assert_eq!(
        language_pages::check(&[page], registry),
        [
            LanguageError::WhichFunction {
                slug: "a-part".to_string(),
                function: "append".to_string(),
                forms: vec!["of a list".to_string(), "of a frame".to_string()],
            },
            LanguageError::NoSuchFunction {
                slug: "a-part".to_string(),
                function: "append of a plot".to_string(),
            },
        ]
    );
}

#[test]
fn help_opens_the_list_a_page_and_the_page_of_a_word() {
    let registry = registry().unwrap_or_else(|e| panic!("{e:?}"));
    let pages = index();
    let list = help_text(registry, "language").unwrap();
    assert_eq!(list, language_pages::render_index(&pages));
    let page = language_pages::find(&pages, "Missing values").unwrap();
    let printed = language_pages::render(page, registry);
    // By its name, quoted or not and in either case, by its file name, and by a word.
    for asked in [
        "language Missing values",
        "language \"missing values\"",
        "language missing-values",
        "language NA",
        "NA",
    ] {
        assert_eq!(help_text(registry, asked).unwrap(), printed, "{asked}");
    }
    assert_eq!(
        help_text(registry, "language missing value").unwrap_err(),
        "no page of the language is called `missing value`. Did you mean `Missing values`?"
    );
    assert_eq!(
        help_text(registry, "language zzz").unwrap_err(),
        "no page of the language is called `zzz`. `zeff help language` lists the pages"
    );
    // A function keeps its own page: a word of the language is looked for last.
    assert!(help_text(registry, "format").unwrap().starts_with("format"));
}

#[test]
fn the_list_and_a_page_print_as_stored() {
    let registry = registry().unwrap_or_else(|e| panic!("{e:?}"));
    let pages = index();
    // The version of the engine stands in the first line and changes at every release.
    let printed = language_pages::render_index(&pages).replace(zeff_engine::VERSION, "VERSION");
    insta::assert_snapshot!("list", printed);
    let page = language_pages::find(&pages, "Missing values").unwrap();
    insta::assert_snapshot!("page", language_pages::render(page, registry));
}

#[test]
fn the_list_and_a_page_are_given_as_json() {
    let registry = registry().unwrap_or_else(|e| panic!("{e:?}"));
    let pages = index();
    let all: serde_json::Value = serde_json::from_str(&language_pages::index_json(&pages)).unwrap();
    assert_eq!(all["type"], "language");
    assert_eq!(all["version"], zeff_engine::VERSION);
    assert_eq!(all["pages"].as_array().unwrap().len(), pages.len());
    assert_eq!(all["pages"][0]["name"], "Values and types");
    for page in &pages {
        let given: serde_json::Value =
            serde_json::from_str(&language_pages::json(page, registry)).unwrap();
        assert_eq!(given["name"], page.name.as_str());
        assert_eq!(given["slug"], page.slug.as_str());
        assert_eq!(
            given["example"]["code"].as_array().unwrap().len(),
            page.example.code.len()
        );
        assert_eq!(given["rules"].as_array().unwrap().len(), page.rules.len());
        // Each function comes with the line of its own page.
        for function in given["functions"].as_array().unwrap() {
            assert!(
                !function["summary"].as_str().unwrap().is_empty(),
                "{function}"
            );
        }
        assert_eq!(
            given["text"],
            language_pages::render(page, registry).as_str()
        );
    }
}

/// What the build prints of each fault of a page: the page, what is wrong and, where a name
/// is shared, what to write (found in the coverage report of 10 December 2026, release
/// 0.10.0, step 49a4: the faults were caught, and their sentences never read).
#[test]
fn each_fault_of_a_page_is_said_in_a_sentence() {
    let slug = || "a-part".to_string();
    for (fault, said) in [
        (
            LanguageError::OrderLine("a-part".to_string()),
            "language_pages/order.txt: `a-part` is not a file name, a bar and a name",
        ),
        (
            LanguageError::Unlisted(slug()),
            "the page of the language `a-part` is not both a file and a line of language_pages/order.txt",
        ),
        (
            LanguageError::Malformed {
                slug: slug(),
                problem: problem(&GOOD.replace("## Example\n> 1 + 1\n2\n\n", "")),
            },
            "the page of the language `a-part` is malformed: the part `## Example` is missing",
        ),
        (
            LanguageError::Twice("A part".to_string()),
            "two pages of the language are called, or found by, `A part`",
        ),
        (
            LanguageError::NoSuchFunction {
                slug: slug(),
                function: "no_such_function".to_string(),
            },
            "the page of the language `a-part` names `no_such_function`, which is no function of this engine",
        ),
        (
            LanguageError::WhichFunction {
                slug: slug(),
                function: "append".to_string(),
                forms: vec!["of a list".to_string(), "of a frame".to_string()],
            },
            "the page of the language `a-part` names `append`, a name 2 functions share: write `append of a list` or `append of a frame`",
        ),
        (
            LanguageError::WordTaken {
                slug: slug(),
                word: "reg".to_string(),
            },
            "the page of the language `a-part` claims the word `reg`, which `zeff help reg` already answers",
        ),
    ] {
        assert_eq!(fault.to_string(), said);
    }
}

/// What a build for the browser keeps of a page of the language is what the list gives of it
/// and what it is found by, so the list and the finding of a page by a word are the same
/// before the help file is given (release 0.12.0, step 3b; open decision #481, point 2).
#[test]
fn a_page_of_which_the_engine_has_what_the_list_gives() {
    let registry = zeff_engine::registry::registry().expect("the registry builds");
    let whole = language_pages::index().expect("the pages read");
    let mut kept = Vec::new();
    for page in &whole {
        let (_, text) = zeff_engine::language_page_list::PAGES
            .iter()
            .find(|(slug, _)| *slug == page.slug)
            .expect("the text of a listed page");
        let short = zeff_registry::apart::kept_text_of(text, language_pages::KEPT);
        let held = zeff_registry::apart::read_kept(&short)
            .expect("the kept form")
            .text;
        assert!(held.len() < text.len() / 2, "{}", page.slug);
        assert!(!held.contains("## What it is") && !held.contains("## Example"));
        let listed = language_pages::listed_alone(&page.slug, held).expect("what the list gives");
        assert!(listed.waiting && listed.about.is_empty() && listed.rules.is_empty());
        assert_eq!(
            (
                &listed.name,
                &listed.summary,
                &listed.functions,
                &listed.words
            ),
            (&page.name, &page.summary, &page.functions, &page.words)
        );
        let printed = language_pages::render(&listed, registry);
        let whole_page = language_pages::render(page, registry);
        let head = whole_page
            .split("\nWHAT IT IS\n")
            .next()
            .expect("a page has its head");
        assert!(printed.starts_with(head), "{printed}");
        assert_eq!(
            &printed[head.len()..],
            "\nTHE REST OF THIS PAGE\n    The rest of this page is in the help file of this build, which the engine has not been given\n    yet.\n"
        );
        assert!(
            language_pages::json(&listed, registry)
                .contains(", \"waiting\": \"The rest of this page is in the help file")
        );
        assert!(!language_pages::json(page, registry).contains("\"waiting\""));
        kept.push(listed);
    }
    assert_eq!(kept.len(), zeff_engine::language_page_list::PAGES.len());
    assert_eq!(
        language_pages::render_index(&kept),
        language_pages::render_index(&whole)
    );
    assert_eq!(
        language_pages::index_json(&kept),
        language_pages::index_json(&whole)
    );
    // A word finds the same page.
    for word in whole.iter().flat_map(|page| &page.words) {
        assert_eq!(
            language_pages::of_word(&kept, word).map(|page| &page.slug),
            language_pages::of_word(&whole, word).map(|page| &page.slug),
            "{word}"
        );
    }
    assert!(language_pages::listed_alone("s", "# Name\n\n## Words\nfor\n").is_err());
}
