//! The engine: projects, the interpreter and the assembled function registry.

pub mod audit;
pub mod bibliography;
pub mod budget;
pub mod bug_report;
pub mod cache_space;
pub mod control;
pub mod create;
pub mod data_file;
pub mod data_manifest;
pub mod dependencies;
pub mod examples;
pub mod explain;
mod explain_pages;
#[doc(hidden)]
pub mod fixture;
pub mod folder;
pub mod formulas;
pub mod fs;
pub mod hashes;
pub mod help;
pub mod help_file;
pub mod imports;
pub mod interpreter;
mod kinds;
pub mod known_issues;
pub mod language;
#[doc(hidden)]
pub mod language_page_list;
pub mod language_pages;
pub mod liveness;
#[cfg(not(target_arch = "wasm32"))]
pub mod lock;
pub mod manifest;
#[cfg(not(target_arch = "wasm32"))]
mod mapped;
#[doc(hidden)]
pub mod method_pages;
pub mod methods;
pub mod modules;
pub mod outputs;
pub mod paths;
pub mod pragmas;
pub mod project;
pub mod readers_file;
pub mod registry;
pub mod replication;
pub mod result_cache;
pub mod result_schema;
pub mod result_store;
pub mod run;
pub mod run_output;
pub mod run_record;
pub mod runs;
pub mod runs_diff;
pub mod runs_read;
pub mod schemas;
pub mod scratch;
pub mod session;
pub mod shrink;
pub mod standing;
pub mod statements;
pub mod testing;
pub mod texts_apart;
pub mod verify;
#[cfg(not(target_arch = "wasm32"))]
pub mod worker;

/// The engine's version: the version of this build of Zeff.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// How to cite this engine, as `cite()` gives it: one line of a reference list (open decision
/// #135), which `zeff version --verbose` prints.
pub fn how_to_cite() -> String {
    zeff_publish::cite::zeff_itself().line(None)
}
