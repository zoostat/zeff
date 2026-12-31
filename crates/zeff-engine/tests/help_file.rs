//! The help pages kept apart from the browser's file (open decision #384, point 2; Engine and
//! Project Specification, section 2.1, the WebAssembly row).
//!
//! The build for the browser keeps of each page its title, its Summary, its Arguments and its
//! References, and takes the whole pages from the help file a native build of the same sources
//! writes. These tests make the browser's side in a native build, from the engine's own pages:
//! each page is cut as the compiler cuts it (`apart::kept_text`), the registry is built from
//! what is kept, and it is given the help file. The same is tested in the browser's build
//! itself by the worker's tests (`crates/zeff-web/js/worker.test.mjs`).

use zeff_core::runtime::Function;
use zeff_engine::help::help_text;
use zeff_engine::help_file;
use zeff_engine::registry::{build, functions, registry, zeff_sources};
use zeff_registry::apart::{self, FileError};
use zeff_registry::{Catalogue, Registry, parse_help, parse_kept};

/// The engine's registry as the browser's build has it: every page given by a package cut to
/// what is kept.
fn kept_registry() -> Registry {
    let kept: Vec<Function> = functions()
        .into_iter()
        .map(|mut f| {
            f.spec.help = Box::leak(apart::kept_text(f.spec.help).into_boxed_str());
            f
        })
        .collect();
    // And what such a build keeps of the catalogue (release 0.12.0, step 3c).
    let catalogue = Catalogue::parse_compiled(&zeff_registry::catalogue::kept_text(
        Catalogue::compiled_text(),
    ))
    .expect("the kept catalogue reads");
    assert!(catalogue.is_kept());
    build(
        &kept,
        &zeff_sources(),
        catalogue,
        zeff_datasets::dataset_specs(),
    )
    .unwrap_or_else(|errors| panic!("the kept pages are registered: {errors:?}"))
    .registry
}

/// A build that keeps the catalogue's long columns apart says the same of every name of the
/// catalogue as a build that has them, once it has the whole catalogue: when a function of a
/// later release arrives and what it will do, a package's page, and the answer to a name of R
/// or Stata. (This build has the whole catalogue from its start, so it stands for a
/// browser's build that was given its help file; the words before that are tried in the
/// engine's own tests and in the worker's.)
#[test]
fn a_kept_catalogue_says_of_every_name_what_the_whole_one_says() {
    let ours = kept_registry();
    let native = registry().expect("the registry builds");
    assert!(ours.catalogue().is_kept() && !native.catalogue().is_kept());
    assert!(
        ours.catalogue()
            .rows()
            .iter()
            .all(|row| row.description.is_empty() && row.notes.is_empty())
    );
    help_file::supply(&ours, help_file::text().unwrap().as_bytes()).expect("the file is taken");
    let mut names: Vec<&str> = native
        .catalogue()
        .rows()
        .iter()
        .flat_map(|row| [row.name.as_str(), row.package.as_str()])
        .collect();
    names.sort_unstable();
    names.dedup();
    let mut later = 0;
    for name in names {
        let (kept, whole) = (help_text(&ours, name), help_text(native, name));
        assert_eq!(kept, whole, "zeff help {name}");
        later += usize::from(whole.is_ok_and(|text| text.contains(" arrives with ")));
    }
    assert!(later > 200, "{later} names of later releases");
    // The names R and Stata give a function are answered alike.
    assert_eq!(
        zeff_registry::foreign_answers(&ours),
        zeff_registry::foreign_answers(native)
    );
    assert!(zeff_registry::foreign_answers(native).len() > 100);
}

/// What is kept of every page of the engine reads exactly as those parts of the whole page
/// do, carries the whole page's mark, and is the smaller text.
#[test]
fn what_is_kept_of_every_page_reads_as_the_page_does() {
    let all = functions();
    assert!(all.len() > 250, "{} functions", all.len());
    let (mut whole_bytes, mut kept_bytes) = (0, 0);
    for f in &all {
        let (package, name) = (f.spec.package, f.spec.name);
        assert_eq!(
            apart::read_kept(f.spec.help),
            None,
            "{package}::{name}: a native build has the whole page"
        );
        let text = apart::kept_text(f.spec.help);
        let kept = apart::read_kept(&text)
            .unwrap_or_else(|| panic!("{package}::{name}: the kept form reads back"));
        assert_eq!(kept.mark, apart::mark(f.spec.help), "{package}::{name}");
        let whole = parse_help(f.spec.help)
            .unwrap_or_else(|errors| panic!("{package}::{name}: {errors:?}"));
        let short =
            parse_kept(kept.text).unwrap_or_else(|errors| panic!("{package}::{name}: {errors:?}"));
        assert_eq!(short.title, whole.title, "{package}::{name}");
        assert_eq!(short.summary, whole.summary, "{package}::{name}");
        assert_eq!(short.arguments, whole.arguments, "{package}::{name}");
        assert_eq!(short.references, whole.references, "{package}::{name}");
        assert!(!short.summary.is_empty(), "{package}::{name}");
        // Nothing else is kept.
        assert!(short.description.is_empty() && short.examples.is_empty());
        assert!(short.value.is_empty() && short.see_also.is_empty());
        whole_bytes += f.spec.help.len();
        kept_bytes += text.len();
    }
    assert!(
        kept_bytes * 5 < whole_bytes,
        "{kept_bytes} bytes kept of {whole_bytes}"
    );
}

/// The registry built from what is kept gives the editor and `cite` what the whole pages
/// give, prints a page as what it has of it, and with the help file prints every page as the
/// engine does.
#[test]
fn a_build_without_its_pages_prints_every_page_once_it_has_the_help_file() {
    let native = registry().expect("the registry builds");
    let ours = kept_registry();
    assert_eq!(ours.functions().len(), native.functions().len());

    // What a start needs is there before the file: each function's one line, the note on
    // each argument, and what each page refers to.
    for (kept, whole) in ours.functions().iter().zip(native.functions()) {
        assert_eq!(kept.spec.name, whole.spec.name);
        assert_eq!(kept.doc.summary, whole.doc.summary, "{}", kept.spec.name);
        assert_eq!(
            kept.doc.arguments, whole.doc.arguments,
            "{}",
            kept.spec.name
        );
        assert_eq!(kept.doc.cited, whole.doc.cited, "{}", kept.spec.name);
    }
    assert_eq!(ours.reference_pages(), native.reference_pages());

    // The pages kept apart are those the packages give, and each waits.
    let apart_pages = ours.pages_apart();
    assert_eq!(apart_pages.len(), functions().len());
    assert_eq!(ours.pages_waiting(), apart_pages.len());
    assert_eq!(help_file::waiting(&ours), apart_pages.len());
    assert_eq!(help_file::waiting(native), 0);
    assert_eq!(native.pages_apart(), Vec::new());

    let short = help_text(&ours, "mean").expect("`mean` is a function");
    let whole = help_text(native, "mean").expect("`mean` is a function");
    assert_eq!(short.lines().next(), whole.lines().next());
    assert!(short.contains("\nUSAGE\n") && short.contains("\nARGUMENTS\n"));
    assert!(short.contains(&format!(
        "\nTHE REST OF THIS PAGE\n    {}\n",
        zeff_registry::REST_APART
    )));
    assert!(!short.contains("\nEXAMPLES\n") && whole.contains("\nEXAMPLES\n"));
    // A function written in Zeff has its page in its source, which the build has whole.
    assert_eq!(help_text(&ours, "clamp"), help_text(native, "clamp"));

    // The help file, taken whole.
    let file = help_file::text().expect("a native build writes its help file");
    assert_eq!(
        help_file::supply(&ours, file.as_bytes()),
        Ok(apart_pages.len())
    );
    assert_eq!(help_file::waiting(&ours), 0);

    // Every page, asked for as `zeff help` is asked.
    let printed = help_file::printed(native);
    assert_eq!(
        printed.len(),
        native.functions().len() + native.datasets().len()
            - native
                .functions()
                .iter()
                .enumerate()
                .filter(|(i, f)| {
                    native.functions()[..*i].iter().any(|g| {
                        g.spec.name == f.spec.name
                            && zeff_engine::help::called_on(&g.spec)
                                == zeff_engine::help::called_on(&f.spec)
                    })
                })
                .count()
    );
    for (ask, text) in &printed {
        assert!(
            !text.starts_with("no function") && !text.contains("is not called on"),
            "`zeff help {ask}` is a page"
        );
        assert_eq!(help_text(&ours, ask).as_ref(), Ok(text), "zeff help {ask}");
    }
    for (kept, whole) in ours.functions().iter().zip(native.functions()) {
        assert_eq!(ours.page(kept), native.page(whole), "{}", kept.spec.name);
    }
}

/// A help file is taken whole or not at all, and only when every page of it is this engine's.
#[test]
fn a_help_file_of_another_build_is_refused_and_nothing_of_it_is_taken() {
    let ours = kept_registry();
    let waiting = ours.pages_waiting();
    let file = help_file::text().expect("a native build writes its help file");
    let pages = apart::read_file(file.as_bytes()).expect("the file reads back");
    assert_eq!(pages.len(), waiting);
    // The pages are in order and none is twice.
    let keys: Vec<(&str, &str, u128)> = pages
        .iter()
        .map(|page| (page.package, page.name, apart::mark(page.text)))
        .collect();
    assert!(keys.windows(2).all(|pair| pair[0] < pair[1]));

    // One letter of the last page changed: the page of another build. The pages end where
    // the other texts of Help begin (release 0.12.0, step 3).
    let last_page = pages.last().expect("the file has pages").text;
    let pages_end = last_page.as_ptr() as usize - file.as_ptr() as usize + last_page.len();
    assert!(file[pages_end..].starts_with("text catalogue functions "));
    let at = file[..pages_end]
        .rfind("## Summary\n")
        .expect("a page has its Summary")
        + "## Summary\n".len();
    let mut other = file.clone().into_bytes();
    other[at] = if other[at] == b'A' { b'B' } else { b'A' };
    let last = pages.last().expect("the file has pages");
    assert_eq!(
        ours.supply_help(&other),
        Err(FileError::NotThisEngines {
            package: last.package.to_string(),
            name: last.name.to_string()
        })
    );
    assert_eq!(
        help_file::supply(&ours, &other),
        Err(format!(
            "the help file is of another build of Zeff: its page of `{}::{}` is not the page of this engine",
            last.package, last.name
        ))
    );
    // One letter of the last text changed: the text of another build, and nothing is taken,
    // not the pages either, though each of them is this engine's.
    let in_text =
        file.rfind("## Summary\n").expect("a text has its Summary") + "## Summary\n".len();
    assert!(in_text > pages_end);
    let mut other_text = file.clone().into_bytes();
    other_text[in_text] = if other_text[in_text] == b'A' {
        b'B'
    } else {
        b'A'
    };
    let refused = help_file::supply(&ours, &other_text).expect_err("a text of another build");
    assert!(
        refused.starts_with("the help file is of another build of Zeff: its text `")
            && refused.ends_with("is not the text of this engine"),
        "{refused}"
    );
    assert_eq!(ours.pages_waiting(), waiting);
    // A text the engine has not, after the file's own.
    let unknown = format!("{file}text code Z9999 2\nab");
    assert_eq!(
        help_file::supply(&ours, unknown.as_bytes()),
        Err("the help file is of another build of Zeff: it has a text `Z9999` (code), which this engine has not".to_string())
    );
    assert_eq!(ours.pages_waiting(), waiting);
    // Without its last page, with a page too many, cut short, and not a help file.
    let without = apart::write_file(pages[..pages.len() - 1].iter().copied());
    assert_eq!(
        ours.supply_help(without.as_bytes()),
        Err(FileError::Missing {
            package: last.package.to_string(),
            name: last.name.to_string()
        })
    );
    let with = format!("{file}page core no_such_function 2\n# ");
    assert_eq!(
        ours.supply_help(with.as_bytes()),
        Err(FileError::Unknown {
            package: "core".to_string(),
            name: "no_such_function".to_string()
        })
    );
    assert_eq!(
        ours.supply_help(&file.as_bytes()[..file.len() / 2]),
        Err(FileError::Cut(
            apart::read_file(&file.as_bytes()[..file.len() / 2])
                .err()
                .map_or(0, |error| match error {
                    FileError::Cut(page) => page,
                    _ => 0,
                })
        ))
    );
    assert_eq!(ours.supply_help(b""), Err(FileError::NotAHelpFile));
    assert_eq!(ours.pages_waiting(), waiting);
    assert!(
        ours.functions()
            .iter()
            .all(|f| f.apart.is_none() || f.whole().is_none())
    );

    // An engine that has its pages inside takes no file.
    let native = registry().expect("the registry builds");
    assert_eq!(
        help_file::supply(native, file.as_bytes()),
        Err("this engine has its help pages inside and takes no help file".to_string())
    );
}

/// The file is named with the engine's version and the digest of its pages, and the browser's
/// build, which has the marks and not the pages, names the same file.
#[test]
fn the_help_file_is_named_with_the_version_and_the_digest_of_the_pages() {
    let name = help_file::name();
    let digest = help_file::digest();
    assert_eq!(
        name,
        format!("zeff-help-{}-{digest}.txt", zeff_engine::VERSION)
    );
    assert_eq!(digest.len(), 16);
    assert!(
        digest
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    );

    // The digest from the marks the browser's build has.
    let mut marks = kept_registry().pages_apart();
    marks.sort();
    marks.dedup();
    let mut list: String = marks
        .iter()
        .map(|(package, name, mark)| format!("{package} {name} {mark:032x}\n"))
        .collect();
    // And from the marks of the other texts of Help, which follow the pages (release
    // 0.12.0, step 3): a build that keeps them apart has each mark too.
    let texts = zeff_engine::texts_apart::compiled();
    assert!(texts.len() >= 175, "{} texts", texts.len());
    for one in &texts {
        list.push_str(&format!(
            "text {} {} {:032x}\n",
            one.kind,
            one.name,
            zeff_engine::texts_apart::mark_of(one.text)
        ));
    }
    assert_eq!(zeff_hash::hash_hex(list.as_bytes())[..16], digest);

    // The list is the file's pages, so a page changed changes the name.
    let file = help_file::text().expect("a native build writes its help file");
    let pages = apart::read_file(file.as_bytes()).expect("the file reads back");
    let of_file: Vec<(&str, &str, u128)> = pages
        .iter()
        .map(|page| (page.package, page.name, apart::mark(page.text)))
        .collect();
    assert_eq!(of_file, marks);
    // And the file's texts are the texts of the list, whole, in its order.
    let whole = apart::read_whole(file.as_bytes()).expect("the file reads back");
    assert_eq!(whole.pages, pages);
    let of_file: Vec<(&str, &str, &str)> = whole
        .texts
        .iter()
        .map(|text| (text.kind, text.name, text.text))
        .collect();
    let of_build: Vec<(&str, &str, &str)> = texts
        .iter()
        .map(|one| (one.kind, one.name.as_str(), one.text))
        .collect();
    assert_eq!(of_file, of_build);
    assert!(whole.texts.iter().any(|text| text.kind == "code"
        && text.name == "Z0103"
        && text.text.starts_with("# Z0103: no such function\n")));
}
