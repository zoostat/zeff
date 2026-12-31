//! The words and names reserved before the freeze (release 0.11.0, step 37; open decisions
//! #80, #84, #119 and #342): `each` and `diagram` join the words reserved for later use,
//! `Diagram` and `RichText` the names of `core`, and every word reserved for later use is
//! refused with a line that says what to write today. `features` joins them at release
//! 0.12.0, step 4, for the block that prepares data for a model (open decision #353).

use zeff_syntax::{Keyword, TokenKind};
use zeff_testkit::run;

fn said(script: &str) -> String {
    let outcome = run(script);
    format!(
        "{script}---- exit code {}\n{}{}",
        outcome.exit_code, outcome.output.stdout, outcome.output.stderr
    )
}

fn later() -> Vec<Keyword> {
    Keyword::ALL
        .into_iter()
        .filter(|k| k.is_reserved_for_later())
        .collect()
}

#[test]
fn the_words_reserved_for_later_are_these_eleven() {
    let words: Vec<&str> = later().into_iter().map(Keyword::as_str).collect();
    assert_eq!(
        words,
        [
            "type", "while", "match", "mut", "pub", "loop", "trait", "impl", "each", "diagram",
            "features"
        ]
    );
    assert_eq!(Keyword::ALL.len(), 29);
    // A word in use has no such line, and a word for later has its own: no two share one.
    let mut lines: Vec<&str> = Vec::new();
    for keyword in Keyword::ALL {
        match keyword.written_today() {
            Some(line) => {
                assert!(keyword.is_reserved_for_later());
                lines.push(line);
            }
            None => assert!(!keyword.is_reserved_for_later()),
        }
    }
    lines.sort_unstable();
    lines.dedup();
    assert_eq!(lines.len(), 11);
}

/// Each word where a statement begins, where a name is bound and where a variable is defined:
/// the message, with its own help line.
#[test]
fn each_word_says_what_to_write_today() {
    let mut all = String::new();
    for keyword in later() {
        let word = keyword.as_str();
        for script in [
            format!("{word} x {{\n}}\n"),
            format!("let {word} = 1\n"),
            format!("let d = frame(a = [1.5]).add({word} = a)\n"),
        ] {
            let outcome = run(&script);
            assert_eq!(outcome.exit_code, 1, "{script}");
            let stderr = &outcome.output.stderr;
            assert!(stderr.starts_with("error[Z0301]: `"), "{stderr}");
            assert!(
                stderr.contains(keyword.written_today().unwrap()),
                "{stderr}"
            );
            // Only the two loops are answered with the loops of Zeff.
            assert_eq!(
                stderr.contains("`iterate` repeats until convergence"),
                matches!(word, "while" | "loop"),
                "{stderr}"
            );
            all.push_str(&format!("{}\n====\n", said(&script)));
        }
    }
    insta::assert_snapshot!("words_reserved_for_later", all);
}

/// A reserved word stays a name where the language says it may be one: in backticks, before a
/// colon as an argument or a field, and as the name of a variable of a frame read from a file.
#[test]
fn each_word_is_still_a_name_in_backticks_and_before_a_colon() {
    for keyword in later() {
        let word = keyword.as_str();
        let outcome = run(&format!(
            "let d = frame(`{word}` = [1.5, 2.5])\nd.mean(`{word}`)\nlet r = {{{word}: 3}}\nr.`{word}`\nlet `{word}` = 4\n`{word}`\n"
        ));
        assert_eq!(outcome.exit_code, 0, "{word}: {}", outcome.output.stderr);
        assert_eq!(outcome.output.stdout, "2\n3\n4\n", "{word}");
    }
}

/// What the help lines say to write today runs today.
#[test]
fn what_the_help_lines_say_to_write_runs() {
    let outcome = run(concat!(
        "let x = 3\n",
        "case { x > 0 => \"up\", _ => \"down\" }\n",
        "let x = x + 1\n",
        "x\n",
        "let point = {x: 1.0, y: 2.0}\n",
        "point.y\n",
        "/// Twice a number.\n",
        "fn twice(x: Float) -> Float { 2 * x }\n",
        "x.twice()\n",
        "let data = dataset(wages)\n",
        "let tests = [for v in vars(wage, educ) { data.t_test(v) }]\n",
        "tests.len()\n",
        "let graph = dag {\n    a -> b\n}\n",
        "let drawn = graph.plot()\n",
        "drawn.is(Plot)\n",
        "let prepared = data.add(z = standardize(wage))\n",
        "prepared.n_cols() - data.n_cols()\n",
    ));
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert_eq!(outcome.output.stdout, "up\n4\n2\n8\n2\ntrue\n1\n");
}

/// `Diagram` and `RichText` belong to `core`: no binding and no function takes them, a
/// signature that names one is told that the type comes later, and a variable of a frame may
/// still have the name, as it may have `Matrix`.
#[test]
fn the_type_names_kept_for_later() {
    let mut all = String::new();
    for name in ["Diagram", "RichText"] {
        for script in [
            format!("let {name} = 1\n"),
            format!("/// One.\nfn {name}() -> Int {{ 1 }}\n"),
            format!("/// One.\nfn one(x: {name}) -> Int {{ 1 }}\n"),
            format!("/// One.\nfn one() -> List<{name}> {{ [] }}\n"),
            format!("1.is({name})\n"),
        ] {
            let outcome = run(&script);
            assert_eq!(outcome.exit_code, 1, "{script}");
            all.push_str(&format!("{}\n====\n", said(&script)));
        }
        let outcome = run(&format!(
            "let d = frame({name} = [1.5, 2.5])\nd.mean({name})\n"
        ));
        assert_eq!(outcome.exit_code, 0, "{name}: {}", outcome.output.stderr);
        assert_eq!(outcome.output.stdout, "2\n", "{name}");
    }
    insta::assert_snapshot!("type_names_kept_for_later", all);
}

/// Whether a text read as Zeff writes one of the two new words bare, other than before a
/// colon, where it names an argument or a field.
fn writes_a_new_word(text: &str) -> bool {
    let tokens = zeff_syntax::lex("x", text).tokens;
    tokens.windows(2).any(|pair| {
        matches!(
            pair[0].kind,
            TokenKind::Keyword(Keyword::Each | Keyword::Diagram | Keyword::Features)
        ) && pair[1].kind != TokenKind::Colon
    })
}

/// Nothing that comes with the engine has one of the new names: no variable of a dataset, no
/// example of a page, no line of the specification's sample script.
#[test]
fn nothing_that_comes_with_the_engine_has_a_reserved_name() {
    let registry = zeff_engine::registry::registry().unwrap_or_else(|e| panic!("{e:?}"));
    let mut variables = 0;
    for dataset in registry.datasets() {
        for variable in &dataset.spec.format {
            assert!(
                Keyword::from_word(&variable.name).is_none(),
                "`{}` of the dataset `{}` is a reserved word",
                variable.name,
                dataset.spec.name
            );
            assert!(
                !["Diagram", "RichText"].contains(&variable.name.as_str()),
                "{}",
                variable.name
            );
            variables += 1;
        }
    }
    assert!(variables >= 30, "{variables} variables");
    let mut examples: Vec<(String, &[String])> = Vec::new();
    for f in registry.functions() {
        for example in f.doc.examples.iter().chain(f.doc.mistake_example.iter()) {
            examples.push((f.spec.name.to_string(), &example.code));
        }
    }
    for d in registry.datasets() {
        for example in &d.doc.examples {
            examples.push((d.spec.name.to_string(), &example.code));
        }
    }
    let language = zeff_engine::language_pages::index().unwrap_or_else(|e| panic!("{e:?}"));
    for page in &language {
        examples.push((page.slug.to_string(), &page.example.code));
    }
    let topics = zeff_engine::methods::index().unwrap_or_else(|e| panic!("{e:?}"));
    for method in topics.iter().flat_map(|topic| &topic.methods) {
        examples.push((method.slug.to_string(), &method.example.code));
    }
    assert!(examples.len() > 600, "{} examples", examples.len());
    for (name, code) in &examples {
        assert!(!writes_a_new_word(&code.join("\n")), "an example of {name}");
    }
    assert!(!writes_a_new_word(include_str!(
        "../../../docs/spec/zeff_samples.zeff"
    )));
    // The search finds the words where they are written.
    assert!(writes_a_new_word("let x = each\n"));
    assert!(writes_a_new_word("diagram {\n}\n"));
    assert!(writes_a_new_word("let f = features {\n}\n"));
    assert!(!writes_a_new_word("d.learn(y ~ x, features: f)\n"));
    assert!(!writes_a_new_word(
        "// each diagram\nf(each: \"diagram\", `each`)\n"
    ));
}
