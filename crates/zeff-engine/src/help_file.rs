//! The help file of a build (open decision #384, point 2; Engine and Project Specification,
//! section 2.1, the WebAssembly row).
//!
//! The engine built for the browser keeps of each help page what a start needs, and the whole
//! pages are a file of the same build, which the host fetches after the start and gives to the
//! engine (`zeff_registry::apart`). This module names that file, writes it from a build that
//! has its pages inside, and takes it in a build that has not.
//!
//! The file is named with the engine's version and with a digest of its pages, so that two
//! builds whose pages differ never share a name. The engine works the digest out from the
//! marks of its pages, which a build without the pages has too.

use zeff_registry::Registry;
use zeff_registry::apart::{self, FilePage};

/// Each page given with `help_page!`, with its package, its name and the mark of the whole
/// page, sorted and without repeats: the same list in a build that has its pages inside and
/// in a build of the same sources that keeps them apart.
fn marks() -> Vec<(&'static str, &'static str, u128)> {
    let mut marks: Vec<(&'static str, &'static str, u128)> = crate::registry::functions()
        .iter()
        .map(|f| {
            let mark = match apart::read_kept(f.spec.help) {
                Some(kept) => kept.mark,
                None => apart::mark(f.spec.help),
            };
            (f.spec.package, f.spec.name, mark)
        })
        .collect();
    marks.sort();
    marks.dedup();
    marks
}

/// The digest of this engine's help pages: the first sixteen digits of the BLAKE3 hash of the
/// list of pages, one line `<package> <name> <mark>` each.
pub fn digest() -> String {
    let list: String = marks()
        .iter()
        .map(|(package, name, mark)| format!("{package} {name} {}\n", apart::mark_text(*mark)))
        .collect();
    zeff_hash::hash_hex(list.as_bytes())[..16].to_string()
}

/// The name of the help file of this build, `zeff-help-<version>-<digest>.txt`: what a build
/// with its pages inside writes the file as, and what a build that keeps them apart asks for.
pub fn name() -> String {
    format!("zeff-help-{}-{}.txt", crate::VERSION, digest())
}

/// The help file of this build: every page given with `help_page!`, whole, once each, in the
/// order of [`digest`]'s list. `None` from a build that keeps its pages apart, which has not
/// the pages to write.
pub fn text() -> Option<String> {
    let functions = crate::registry::functions();
    let mut pages: Vec<FilePage> = Vec::new();
    for f in &functions {
        if apart::read_kept(f.spec.help).is_some() {
            return None;
        }
        pages.push(FilePage {
            package: f.spec.package,
            name: f.spec.name,
            text: f.spec.help,
        });
    }
    pages.sort_by_key(|page| (page.package, page.name, apart::mark(page.text)));
    pages.dedup();
    Some(apart::write_file(pages))
}

/// Give the engine its help file. It is taken whole or refused, with the reason in plain
/// words: a file of another build, a damaged file, or an engine that has its pages inside.
/// The number of pages taken is returned.
pub fn supply(registry: &Registry, file: &[u8]) -> Result<usize, String> {
    registry
        .supply_help(file)
        .map_err(|error| error.to_string())
}

/// How many help pages the engine is still without: none in a build that has its pages
/// inside, and none once the help file has been given.
pub fn waiting(registry: &Registry) -> usize {
    registry.pages_waiting()
}

/// Every page `zeff help` prints for a function or a dataset of this engine, each with what
/// is asked for it: the name, or for a name two functions share the name and what it is
/// called on (`histogram of a frame`). What a test of the browser's build compares its own
/// pages with, once it has been given the help file.
pub fn printed(registry: &Registry) -> Vec<(String, String)> {
    let mut asked: Vec<String> = registry
        .functions()
        .iter()
        .map(|f| {
            if registry.named(f.spec.name).len() == 1 {
                f.spec.name.to_string()
            } else {
                format!("{} {}", f.spec.name, crate::help::called_on(&f.spec))
            }
        })
        .chain(registry.datasets().iter().map(|d| d.spec.name.to_string()))
        .collect();
    asked.sort();
    asked.dedup();
    asked
        .into_iter()
        .filter_map(|ask| {
            let text = crate::help::help_text(registry, &ask).ok()?;
            Some((ask, text))
        })
        .collect()
}
