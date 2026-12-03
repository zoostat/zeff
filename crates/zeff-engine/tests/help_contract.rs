//! The help contract of 0.8.0 as the engine enforces it (Engine and Project Specification,
//! section 9.1, "The contract of 0.8.0"; open decision #103): every page carries every part,
//! and the common mistake of a page prints what the page says.
//!
//! The pages written before 0.8.0 were revised through releases 0.8.0, 0.9.0 and 0.10.0, and
//! until the last was revised a list kept with the registry named those still held to the
//! contract as it stood. The list was emptied at release 0.10.0, step 42e, and removed with its
//! check at step 43a: the registry holds every page to the contract in full, and there is no
//! way to list a page out of it.

use zeff_engine::registry::registry;

#[test]
fn every_page_carries_every_part_the_contract_asks_of_it() {
    let registry = registry().unwrap_or_else(|e| panic!("{e:?}"));
    assert!(registry.functions().len() > 250);
    for f in registry.functions() {
        assert!(
            f.doc.examples.iter().all(|e| e.caption.is_some()),
            "{}::{}: every example has a caption",
            f.spec.package,
            f.spec.name
        );
        let page = registry.page(f);
        assert!(
            page.contains("\nEXAMPLES\n    // "),
            "{}: the caption is printed",
            f.spec.name
        );
        if !f.doc.in_brief.is_empty() {
            assert!(page.starts_with(&format!("{} — ", f.spec.name)));
            assert!(
                page.contains("\nIN BRIEF\n"),
                "{}: In brief before Usage",
                f.spec.name
            );
            assert!(page.find("IN BRIEF").unwrap() < page.find("\nUSAGE\n").unwrap());
        }
    }
}

#[test]
fn the_common_mistake_of_a_page_is_the_diagnostic_the_engine_prints() {
    // The example runner runs each page's wrong call after its examples and compares what the
    // engine prints, less the source excerpt, with the page; a page that lied would fail here.
    let registry = registry().unwrap_or_else(|e| panic!("{e:?}"));
    let failures = zeff_engine::examples::run_examples(registry);
    // A name may be two functions, each with a page and a mistake of its own.
    let of_mistakes: Vec<_> = failures
        .iter()
        .filter(|f| {
            registry
                .named(&f.function)
                .iter()
                .filter(|r| r.spec.package == f.package)
                .filter_map(|r| r.doc.mistake_example.as_ref())
                .any(|m| m.code == f.code)
        })
        .collect();
    assert!(of_mistakes.is_empty(), "{of_mistakes:?}");
    // Every page that has a coded diagnostic of its own shows a wrong call, and the pages of
    // one name show different ones.
    let with_a_mistake = registry
        .functions()
        .iter()
        .filter(|f| f.doc.mistake_example.is_some())
        .count();
    assert!(with_a_mistake > 200, "{with_a_mistake}");
    let (of_a_frame, of_a_plot) = (
        registry.function_on("plot", "boxplot", "Frame").unwrap(),
        registry.function_on("plot", "boxplot", "Plot").unwrap(),
    );
    assert_ne!(
        of_a_frame.doc.mistake_example.as_ref().unwrap().code,
        of_a_plot.doc.mistake_example.as_ref().unwrap().code
    );
    assert!(
        zeff_engine::examples::is_source_excerpt(" --> examples.zeff:5:17")
            && zeff_engine::examples::is_source_excerpt("  |")
            && zeff_engine::examples::is_source_excerpt("5 | wages.add(pay = wge * 40)")
            && !zeff_engine::examples::is_source_excerpt("  = help: did you mean `wage`?")
            && !zeff_engine::examples::is_source_excerpt(
                "error[Z0101]: no variable `wge` in `wages`"
            )
    );
}
