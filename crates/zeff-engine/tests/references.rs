//! The references of the help pages as structured entries (Engine and Project Specification,
//! section 9.1; open decision #135; release 0.10.0, step 26), over the registry of this
//! engine: every package that ships has its file of entries; no page of the engine holds a
//! reference as free text, each line being a work of its package's file or a remark; every
//! entry of a file is used by a page of its package; an option a page ties to a work is an
//! option of that function; and every References part as the reader sees it is stored, so
//! that a change of an entry shows on every page it reaches.

use zeff_engine::registry::registry;
use zeff_registry::references::{FILES, Reference, works_of};

#[test]
fn every_package_that_ships_has_its_file_of_entries() {
    let registry = registry().expect("the registry builds");
    for package in registry.packages_shipped() {
        let works =
            works_of(package).unwrap_or_else(|| panic!("`{package}` has no references.txt"));
        assert!(works.is_ok(), "{package}: {works:?}");
    }
    // And a file is of a package that ships.
    for (package, _) in FILES {
        assert!(
            registry.packages_shipped().contains(&package),
            "references.txt of `{package}`, which ships nothing"
        );
    }
}

/// The lines of every page of the engine, as they were resolved: the package, the page and
/// what each line is.
fn cited() -> Vec<(String, String, Vec<Reference>, Vec<String>)> {
    let registry = registry().expect("the registry builds");
    let mut all: Vec<(String, String, Vec<Reference>, Vec<String>)> = registry
        .functions()
        .iter()
        .map(|f| {
            (
                f.spec.package.to_string(),
                format!("{} ({})", f.spec.name, f.spec.on()),
                f.doc.cited.clone(),
                f.doc.references.clone(),
            )
        })
        .collect();
    all.extend(registry.datasets().iter().map(|d| {
        (
            "datasets".to_string(),
            d.spec.name.to_string(),
            d.doc.cited.clone(),
            d.doc.references.clone(),
        )
    }));
    all
}

#[test]
fn no_page_holds_a_reference_as_free_text_and_every_entry_is_used() {
    let pages = cited();
    let mut with_references = 0;
    for (package, page, lines, shown) in &pages {
        // Every line was resolved: as many things as lines printed.
        assert_eq!(lines.len(), shown.len(), "{package}::{page}");
        with_references += usize::from(!lines.is_empty());
        let works = works_of(package).unwrap().as_ref().unwrap();
        for (line, text) in lines.iter().zip(shown) {
            match line {
                Reference::Work { key, locator, .. } => {
                    let work = works
                        .iter()
                        .find(|w| &w.key == key)
                        .unwrap_or_else(|| panic!("{package}::{page}: `{key}`"));
                    assert_eq!(&work.line(locator.as_deref()), text);
                }
                Reference::Note(note) => assert_eq!(note, text),
            }
        }
    }
    assert!(with_references > 130, "{with_references}");
    // An entry no page uses has no place in the file.
    for (package, _) in FILES {
        for work in works_of(package).unwrap().as_ref().unwrap() {
            let used = pages.iter().any(|(of, _, lines, _)| {
                of == package
                    && lines
                        .iter()
                        .any(|l| matches!(l, Reference::Work { key, .. } if key == &work.key))
            });
            assert!(used, "`{}` of `{package}` is used by no page", work.key);
        }
    }
    // One work is one entry: the same key in two packages is the same work, field for field.
    for (a, _) in FILES {
        for (b, _) in FILES {
            for work in works_of(a).unwrap().as_ref().unwrap() {
                let twin = works_of(b)
                    .unwrap()
                    .as_ref()
                    .unwrap()
                    .iter()
                    .find(|w| w.key == work.key);
                if let Some(twin) = twin {
                    assert_eq!(work, twin, "`{}` in `{a}` and in `{b}`", work.key);
                }
            }
        }
    }
}

#[test]
fn an_option_tied_to_a_work_is_an_option_of_the_function() {
    let registry = registry().expect("the registry builds");
    let mut tied = 0;
    for function in registry.functions() {
        for line in &function.doc.cited {
            let Reference::Work { key, options, .. } = line else {
                continue;
            };
            for option in options {
                tied += 1;
                let (name, word) = match option.split_once(": ") {
                    Some((name, word)) => (name, Some(word)),
                    None => (option.as_str(), None),
                };
                let param = function
                    .spec
                    .params
                    .iter()
                    .find(|p| p.name == name && p.option)
                    .unwrap_or_else(|| {
                        panic!(
                            "{}::{}: `{key}` is tied to `{name}`, which is no option of it",
                            function.spec.package, function.spec.name
                        )
                    });
                if let Some(word) = word {
                    assert!(
                        param.ty.split(" | ").any(|w| w == word),
                        "{}::{}: `{name}: {word}` is not a word of `{}`",
                        function.spec.package,
                        function.spec.name,
                        param.ty
                    );
                }
            }
        }
    }
    // `reg` ties its robust standard errors, its clusters and its fixed effects (#135).
    assert!(tied >= 6, "{tied}");
}

#[test]
fn every_references_part_as_the_reader_sees_it() {
    let mut pages = cited();
    pages.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
    let mut all = String::new();
    for (package, page, _, shown) in &pages {
        if shown.is_empty() {
            continue;
        }
        all.push_str(&format!("{package}::{page}\n"));
        for line in shown {
            all.push_str(&format!("  {line}\n"));
        }
    }
    insta::assert_snapshot!("references_of_every_page", all);
}
