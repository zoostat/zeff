//! The index of methods (open decision #211, stage 2; release 0.10.0, step 44): every page has
//! the shape of a method's page; every function and option a page names is the registry's;
//! every example prints what its page says; the folders, `topics.txt` and the compiled list
//! are the same; and the index and a page print as stored.

use std::collections::BTreeSet;
use std::path::Path;
use zeff_engine::examples::run_method_examples;
use zeff_engine::method_pages::PAGES;
use zeff_engine::methods::{self, MethodError};
use zeff_engine::registry::registry;

fn index() -> Vec<methods::Topic> {
    methods::index().unwrap_or_else(|errors| {
        let shown: Vec<String> = errors.iter().map(ToString::to_string).collect();
        panic!("\n{}", shown.join("\n"))
    })
}

#[test]
fn every_page_of_the_index_is_a_method_of_a_listed_topic() {
    let topics = index();
    assert!(!topics.is_empty());
    assert_eq!(methods::count(&topics), PAGES.len());
    // Each method is found by its name, in either case, and by its file name.
    for topic in &topics {
        for method in &topic.methods {
            let by_name = methods::find(&topics, &method.name.to_uppercase()).unwrap();
            let by_file = methods::find(&topics, &method.slug).unwrap();
            assert_eq!(by_name.1, method);
            assert_eq!(by_file.0.slug, topic.slug);
        }
    }
    assert!(methods::find(&topics, "no such method").is_none());
}

#[test]
fn the_compiled_list_is_the_folder() {
    // Every file of `methods/` is compiled in, and nothing is compiled in that is not there;
    // every folder is a topic of `topics.txt`, which a page in no listed folder already fails.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("methods");
    let mut on_disk = BTreeSet::new();
    for folder in std::fs::read_dir(&root).unwrap() {
        let folder = folder.unwrap().path();
        if !folder.is_dir() {
            assert_eq!(
                folder.file_name().unwrap(),
                "topics.txt",
                "{}",
                folder.display()
            );
            continue;
        }
        let topic = folder.file_name().unwrap().to_string_lossy().to_string();
        for page in std::fs::read_dir(&folder).unwrap() {
            let page = page.unwrap().path();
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
                .find(|(t, s, _)| *t == topic && *s == slug)
                .unwrap_or_else(|| panic!("{topic}/{slug}.md is not in src/method_pages.rs"));
            assert_eq!(compiled.2, text, "{topic}/{slug}.md");
            on_disk.insert((topic.clone(), slug));
        }
    }
    let compiled: BTreeSet<(String, String)> = PAGES
        .iter()
        .map(|(t, s, _)| (t.to_string(), s.to_string()))
        .collect();
    assert_eq!(compiled, on_disk);
}

#[test]
fn every_function_and_option_a_method_uses_is_the_engines() {
    let registry = registry().unwrap_or_else(|e| panic!("{e:?}"));
    let errors = methods::check(&index(), registry);
    let shown: Vec<String> = errors.iter().map(ToString::to_string).collect();
    assert!(errors.is_empty(), "\n{}", shown.join("\n"));
}

#[test]
fn every_example_of_a_method_prints_what_its_page_says() {
    let registry = registry().unwrap_or_else(|e| panic!("{e:?}"));
    let failures = run_method_examples(&index(), registry);
    let shown: Vec<String> = failures.iter().map(ToString::to_string).collect();
    assert!(failures.is_empty(), "\n{}", shown.join("\n"));
}

#[test]
fn every_function_of_the_engine_is_reached_from_a_method_or_a_page_of_the_language() {
    // The index closed (step 44h of 0.10.0): a function added to the engine is given its
    // place in a method's "What it uses" or in the functions of a page of the language, in
    // the commit that adds it.
    let registry = registry().unwrap_or_else(|e| panic!("{e:?}"));
    let topics = index();
    let pages = zeff_engine::language_pages::index().unwrap_or_else(|e| panic!("{e:?}"));
    let unreached = methods::unreached(&topics, &pages, registry);
    assert!(
        unreached.is_empty(),
        "no method uses and no page of the language names: {}",
        unreached.join(", ")
    );
    // The check sees a function that loses its only place: `vif` is used by one method.
    let mut without = topics.clone();
    for topic in &mut without {
        topic.methods.retain(|m| m.slug != "collinearity-and-vif");
    }
    assert_eq!(methods::unreached(&without, &pages, registry), ["vif"]);
    // With no method and no page, every function is unreached, each name once.
    let all = methods::unreached(&[], &[], registry);
    let names: BTreeSet<&str> = registry.functions().iter().map(|f| f.spec.name).collect();
    assert_eq!(all.len(), names.len());
}

/// A page that is right, to be spoilt one way at a time.
const GOOD: &str = "# A method\n\n## Summary\nWhat it is, in a line.\n\n## Call\nreg(se: robust)\n\n## What it is\nA sentence.\nMore of it.\n\nA second paragraph.\n\n## Example\n> 1 + 1\n2\n\n## What it uses\nreg se: cluster:\nsummary\n\n## Coming from R or Stata\n| a | b | c |\n\nA sentence under the table.\n\n## See also\nAnother method, A third\n";

fn problem(page: &str) -> String {
    match methods::parse("topic", "a-method", page) {
        Err(MethodError::Malformed { problem, .. }) => problem,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_page_is_read_part_by_part() {
    let method = methods::parse("topic", "a-method", GOOD).unwrap();
    assert_eq!(method.name, "A method");
    assert_eq!(method.summary, "What it is, in a line.");
    assert_eq!(method.call, "reg(se: robust)");
    assert_eq!(
        method.about,
        ["A sentence. More of it.", "A second paragraph."]
    );
    assert_eq!(method.example.code, ["1 + 1"]);
    assert_eq!(method.example.output, ["2"]);
    assert_eq!(method.uses.len(), 2);
    assert_eq!(
        (method.uses[0].function.as_str(), &method.uses[0].options),
        ("reg", &vec!["se".to_string(), "cluster".to_string()])
    );
    assert!(method.uses[1].options.is_empty());
    assert!(method.uses.iter().all(|used| used.on.is_none()));
    // Which of two functions of a name: the words from `of` to the first option.
    let which = GOOD.replace("reg se: cluster:", "boxplot of a frame group: by:");
    let used = &methods::parse("topic", "a-method", &which).unwrap().uses[0];
    assert_eq!(used.function, "boxplot");
    assert_eq!(used.on.as_deref(), Some("of a frame"));
    assert_eq!(used.options, ["group", "by"]);
    assert_eq!(method.counterparts, [["a", "b", "c"].map(String::from)]);
    assert_eq!(method.counterparts_note, ["A sentence under the table."]);
    assert_eq!(method.see_also, ["Another method", "A third"]);
    // See also may be left out.
    let without = GOOD.split("## See also").next().unwrap();
    assert!(
        methods::parse("topic", "a-method", without)
            .unwrap()
            .see_also
            .is_empty()
    );
}

#[test]
fn each_way_a_page_can_be_wrong_is_caught() {
    assert!(problem("A method\n").contains("first line"));
    assert!(
        problem(&GOOD.replace("## Call\nreg(se: robust)\n\n", "")).contains("`## Call` is missing")
    );
    assert!(
        problem(&GOOD.replace(
            "## Summary\nWhat it is, in a line.",
            "## Summary\nNo full stop"
        ))
        .contains("full stop")
    );
    assert!(
        problem(&GOOD.replace("## Summary", "## Summary\nA line too many.")).contains("one line")
    );
    // The parts in their order, and no other part.
    let swapped = GOOD
        .replace("## Summary", "## X")
        .replace("## Call", "## Summary")
        .replace("## X", "## Call");
    assert!(problem(&swapped).contains("out of order"));
    assert!(problem(&GOOD.replace("## See also", "## Notes")).contains("not a part"));
    // The example: statements, then what they printed, once.
    assert!(problem(&GOOD.replace("> 1 + 1\n2\n", "2\n")).contains("starts with its statements"));
    assert!(
        problem(&GOOD.replace("> 1 + 1\n2\n", "> 1 + 1\n")).contains("what the engine printed")
    );
    assert!(
        problem(&GOOD.replace("> 1 + 1\n2\n", "> 1 + 1\n2\n> 2 + 2\n4\n")).contains("one example")
    );
    // What it uses: a function and its options, each with its colon.
    assert!(
        problem(&GOOD.replace("reg se: cluster:", "reg se cluster"))
            .contains("each with its colon")
    );
    assert!(
        problem(&GOOD.replace("reg se: cluster:\nsummary\n", "")).contains("names no function")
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
fn a_function_or_an_option_the_engine_has_not_is_caught() {
    let registry = registry().unwrap_or_else(|e| panic!("{e:?}"));
    let mut method = methods::parse("topic", "a-method", GOOD).unwrap();
    method.uses[0].options.push("no_such_option".to_string());
    method.uses[1].function = "no_such_function".to_string();
    let topic = methods::Topic {
        slug: "topic".to_string(),
        name: "Topic".to_string(),
        methods: vec![method],
    };
    let errors = methods::check(&[topic], registry);
    assert_eq!(
        errors,
        [
            MethodError::NoSuchOption {
                slug: "a-method".to_string(),
                function: "reg".to_string(),
                option: "no_such_option".to_string(),
            },
            MethodError::NoSuchFunction {
                slug: "a-method".to_string(),
                function: "no_such_function".to_string(),
            },
        ]
    );
    assert!(errors[0].to_string().contains("`no_such_option:` of `reg`"));
    // A name two functions share must say which; and what it says must be one of them.
    let shared = |line: &str| {
        let page = GOOD.replace("reg se: cluster:\nsummary\n", &format!("{line}\n"));
        let topic = methods::Topic {
            slug: "topic".to_string(),
            name: "Topic".to_string(),
            methods: vec![methods::parse("topic", "a-method", &page).unwrap()],
        };
        methods::check(&[topic], registry)
    };
    assert_eq!(
        shared("boxplot group:"),
        [MethodError::WhichFunction {
            slug: "a-method".to_string(),
            function: "boxplot".to_string(),
            forms: vec!["of a plot".to_string(), "of a frame".to_string()],
        }]
    );
    assert!(
        shared("boxplot group:")[0]
            .to_string()
            .contains("write `boxplot of a plot` or `boxplot of a frame`")
    );
    assert!(shared("boxplot of a frame group:").is_empty());
    assert_eq!(
        shared("boxplot of a table"),
        [MethodError::NoSuchFunction {
            slug: "a-method".to_string(),
            function: "boxplot of a table".to_string(),
        }]
    );
    // An option is looked for on the function meant, not on its namesake.
    assert!(shared("summary of a frame stats:").is_empty());
    assert_eq!(
        shared("summary of a result stats:"),
        [MethodError::NoSuchOption {
            slug: "a-method".to_string(),
            function: "summary".to_string(),
            option: "stats".to_string(),
        }]
    );
}

#[test]
fn the_index_and_a_page_print_as_stored() {
    let registry = registry().unwrap_or_else(|e| panic!("{e:?}"));
    let topics = index();
    // The version of the engine stands in the first line and changes at every release.
    let printed = methods::render_index(&topics).replace(zeff_engine::VERSION, "VERSION");
    insta::assert_snapshot!("index", printed);
    let (topic, method) = methods::find(&topics, "Clustered standard errors").unwrap();
    insta::assert_snapshot!("page", methods::render(topic, method, registry));
}

#[test]
fn the_index_and_a_page_are_given_as_json() {
    let registry = registry().unwrap_or_else(|e| panic!("{e:?}"));
    let topics = index();
    let all: serde_json::Value = serde_json::from_str(&methods::index_json(&topics)).unwrap();
    assert_eq!(all["type"], "methods");
    assert_eq!(all["version"], zeff_engine::VERSION);
    let listed: usize = all["topics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["methods"].as_array().unwrap().len())
        .sum();
    assert_eq!(listed, methods::count(&topics));
    assert_eq!(all["topics"][0]["name"], "Linear regression");
    for topic in &topics {
        for method in &topic.methods {
            let page: serde_json::Value =
                serde_json::from_str(&methods::json(topic, method, registry)).unwrap();
            assert_eq!(page["name"], method.name.as_str());
            assert_eq!(page["topic"], topic.name.as_str());
            assert_eq!(
                page["example"]["code"].as_array().unwrap().len(),
                method.example.code.len()
            );
            // Each function comes with its one line, and each option with a sentence.
            for used in page["uses"].as_array().unwrap() {
                assert!(!used["summary"].as_str().unwrap().is_empty(), "{used}");
                for option in used["options"].as_array().unwrap() {
                    assert!(option["text"].as_str().unwrap().ends_with('.'), "{option}");
                }
            }
            assert_eq!(
                page["text"],
                methods::render(topic, method, registry).as_str()
            );
        }
    }
}

/// What the build prints of each fault of a method's page or of the list of topics (found in
/// the coverage report of 10 December 2026, release 0.10.0, step 49a4: the faults were
/// caught, and their sentences never read).
#[test]
fn each_fault_of_a_method_is_said_in_a_sentence() {
    let slug = || "a-method".to_string();
    for (fault, said) in [
        (
            MethodError::TopicLine("regression".to_string()),
            "methods/topics.txt: `regression` is not a folder, a bar and a name",
        ),
        (
            MethodError::UnknownTopic {
                topic: "elsewhere".to_string(),
                slug: slug(),
            },
            "the method `a-method` is in the folder `elsewhere`, which methods/topics.txt does not list",
        ),
        (
            MethodError::EmptyTopic("regression".to_string()),
            "the topic `regression` of methods/topics.txt has no page",
        ),
        (
            MethodError::Malformed {
                slug: slug(),
                problem: "the part `## Example` is missing".to_string(),
            },
            "the page of the method `a-method` is malformed: the part `## Example` is missing",
        ),
        (
            MethodError::Twice("A method".to_string()),
            "two methods are called `A method`",
        ),
        (
            MethodError::NoSuchFunction {
                slug: slug(),
                function: "no_such_function".to_string(),
            },
            "the method `a-method` uses `no_such_function`, which is no function of the engine",
        ),
        (
            MethodError::WhichFunction {
                slug: slug(),
                function: "append".to_string(),
                forms: vec!["of a list".to_string(), "of a frame".to_string()],
            },
            "`a-method` names `append`, a name 2 functions share: write `append of a list` or `append of a frame`",
        ),
        (
            MethodError::NoSuchOption {
                slug: slug(),
                function: "reg".to_string(),
                option: "sturdy".to_string(),
            },
            "the method `a-method` uses `sturdy:` of `reg`, which has no such option",
        ),
        (
            MethodError::NoSuchMethod {
                slug: slug(),
                named: "Another method".to_string(),
            },
            "the method `a-method` names `Another method` under See also, which is no method",
        ),
    ] {
        assert_eq!(fault.to_string(), said);
    }
}

/// What a build for the browser keeps of a method's page is what the index lists of it, so
/// the index is the same before the help file is given; the page then says where the rest
/// is, and its record has `waiting` (release 0.12.0, step 3b; open decision #481, point 2).
#[test]
fn a_method_of_which_the_engine_has_what_the_index_lists() {
    let registry = zeff_engine::registry::registry().expect("the registry builds");
    let whole = methods::index().expect("the index reads");
    let mut kept: Vec<methods::Topic> = Vec::new();
    let mut seen = 0;
    for topic in &whole {
        let mut short_topic = topic.clone();
        short_topic.methods.clear();
        for method in &topic.methods {
            let (_, _, text) = zeff_engine::method_pages::PAGES
                .iter()
                .find(|(t, slug, _)| *t == topic.slug && *slug == method.slug)
                .expect("the page of a listed method");
            let short = zeff_registry::apart::kept_text_of(text, methods::KEPT);
            let held = zeff_registry::apart::read_kept(&short)
                .expect("the kept form")
                .text;
            assert!(held.len() < text.len() / 2, "{}", method.slug);
            assert!(!held.contains("## What it is") && !held.contains("## Example"));
            let listed = methods::listed_alone(&topic.slug, &method.slug, held)
                .expect("what the index lists");
            assert!(listed.waiting && listed.about.is_empty() && listed.uses.is_empty());
            assert_eq!(
                (&listed.name, &listed.summary, &listed.call),
                (&method.name, &method.summary, &method.call)
            );
            let page = methods::render(topic, &listed, registry);
            let whole_page = methods::render(topic, method, registry);
            let head = whole_page
                .split("\nWHAT IT IS\n")
                .next()
                .expect("a page has its head");
            assert!(page.starts_with(head), "{page}");
            assert_eq!(
                &page[head.len()..],
                "\nTHE REST OF THIS PAGE\n    The rest of this page is in the help file of this build, which the engine has not been given\n    yet.\n"
            );
            let record = methods::json(topic, &listed, registry);
            assert!(record.contains(", \"waiting\": \"The rest of this page is in the help file"));
            assert!(!methods::json(topic, method, registry).contains("\"waiting\""));
            short_topic.methods.push(listed);
            seen += 1;
        }
        kept.push(short_topic);
    }
    assert_eq!(seen, zeff_engine::method_pages::PAGES.len());
    // The index, printed and as a record, is the same from what is kept.
    assert_eq!(methods::render_index(&kept), methods::render_index(&whole));
    assert_eq!(methods::index_json(&kept), methods::index_json(&whole));
    // A text without its Call is no page of the index.
    assert!(methods::listed_alone("t", "s", "# Name\n\n## Summary\nOne line.\n").is_err());
    assert!(methods::listed_alone("t", "s", "## Summary\nOne line.\n\n## Call\nf(x)\n").is_err());
}
