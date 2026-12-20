//! Whether each statement's result still stands, asked of the script as it is written and
//! without a run (open decision #175, C3; Zemp Specification, "Stale output").
//!
//! An interface shows what the last run of a script gave, statement by statement
//! (`crate::run_output`). Once the script, a function, a file or the seed has changed, some
//! of that is no longer the result of the code above it. This module says which, and why,
//! by the rule the result cache itself uses: a statement's result stands while its key is
//! the key it had (`crate::result_cache`), every file it read holds the bytes it read, and,
//! where it drew random numbers, the statements above it that have a part in the stream are
//! those that were there, each standing.
//!
//! The key of a statement is made here by the function a run makes it with. What a run has
//! and this has not are the values the statement reads; in their place stands what the last
//! output kept of each: what the value was to a statement that reads it. So a statement has
//! a key here only while every binding it reads was made by a statement that stands. Below
//! the first change, a statement that reads a changed binding has no key until a run gives
//! it one, and is told with the binding it reads.
//!
//! Two facts are told apart. *Stands*: what is shown is still the result of the code.
//! *Kept*: a run would read the result from the cache and not compute it. A quick statement
//! stands and is not kept, since the cache does not keep it; so does one that reads the
//! clock.

use crate::fs::FileSystem;
use crate::hashes::Hashes;
use crate::project::Project;
use crate::result_cache::{self, Own};
use crate::result_schema::Identity;
use crate::result_schema::json::Json;
use crate::run::RunOptions;
use std::collections::HashMap;
use zeff_diagnostics::Source;
use zeff_ir::{BindingId, Program, Statement};
use zeff_registry::Registry;

/// The text of a file of the project: the script's, or a module's.
fn text_in<'t>(script: &str, text: &'t str, modules: &'t [Source], file: &str) -> Option<&'t str> {
    if file == script {
        return Some(text);
    }
    modules
        .iter()
        .find(|module| module.name() == file)
        .map(Source::text)
}

/// What each statement of the top level of `program` is on its own
/// ([`result_cache::own`]), `text` being the text of `script` and `modules` the modules of
/// the project.
pub fn owns(program: &Program, script: &str, text: &str, modules: &[Source]) -> Vec<Option<Own>> {
    program
        .statements
        .iter()
        .map(|statement| {
            result_cache::own(script, program, statement, &|file| {
                text_in(script, text, modules, file)
            })
        })
        .collect()
}

/// The hash of the project's code as a run of `script` reads it
/// (`crate::result_store::sources_hash`).
pub fn sources(script: &str, text: &str, modules: &[Source]) -> String {
    crate::result_store::sources_hash(
        (script, text),
        modules.iter().map(|module| (module.name(), module.text())),
    )
}

/// One statement of the last output: what its result rested on.
struct Then {
    index: usize,
    run: Option<String>,
    name: Option<String>,
    /// Its key, the 64 digits; none of a statement that did not run.
    key: Option<String>,
    own: Option<Own>,
    sources: Option<String>,
    identity: Option<Identity>,
    files: Vec<(String, String)>,
    drew: bool,
    random: bool,
}

fn pairs(json: Option<&Json>, first: &str) -> Vec<(String, String)> {
    json.and_then(Json::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    Some((
                        item.get(first)?.as_str()?.to_string(),
                        item.get("hash")?.as_str()?.to_string(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn then_of(statement: &Json) -> Then {
    let text = |json: &Json, name: &str| json.get(name).and_then(Json::as_str).map(str::to_string);
    let rests = statement
        .get("rests_on")
        .filter(|json| **json != Json::Null);
    let ran = statement.get("ran").and_then(Json::as_bool) == Some(true);
    Then {
        index: statement
            .get("index")
            .and_then(Json::as_count)
            .unwrap_or_default(),
        run: text(statement, "run"),
        name: text(statement, "name"),
        key: text(statement, "key")
            .filter(|_| ran)
            .and_then(|key| key.strip_prefix("blake3:").map(str::to_string)),
        own: rests.and_then(|rests| {
            Some(Own {
                text: text(rests, "text")?,
                form: text(rests, "form")?,
                functions: pairs(rests.get("functions"), "name"),
            })
        }),
        sources: rests.and_then(|rests| text(rests, "sources")),
        identity: rests
            .and_then(|rests| rests.get("identity"))
            .and_then(|identity| {
                Some(Identity {
                    hash: text(identity, "hash")?,
                    placed: identity.get("placed")?.as_bool()?,
                })
            }),
        files: rests
            .map(|rests| pairs(rests.get("files"), "path"))
            .unwrap_or_default(),
        drew: rests
            .and_then(|rests| rests.get("drew"))
            .and_then(Json::as_bool)
            == Some(true),
        random: rests
            .and_then(|rests| rests.get("random"))
            .and_then(Json::as_bool)
            == Some(true),
    }
}

/// Whether the file a script writes as `written` holds the bytes whose hash is `hash`. The
/// hash kept of a file whose size and times stand is taken as it is (section 8.7,
/// "Hashing"); any other file is read and hashed. Nothing is written.
fn holds(
    fs: &dyn FileSystem,
    project: &Project,
    hashes: &Hashes,
    written: &str,
    hash: &str,
) -> bool {
    let Ok(path) = project.resolve_script_read(fs, written) else {
        return false;
    };
    if !fs.is_file(&path) {
        return false;
    }
    let Ok(info) = fs.metadata(&path) else {
        return false;
    };
    let name = project
        .known_as(fs, &path)
        .unwrap_or_else(|| path.to_string_lossy().into_owned());
    if let Some(kept) = hashes.kept(&name, &info) {
        return kept == hash;
    }
    fs.read(&path)
        .is_ok_and(|bytes| zeff_hash::hash_hex(&bytes) == hash)
}

fn reason(what: &str) -> Json {
    Json::object(vec![("what", Json::text(what))])
}

/// For each statement of `text`, the text of `script` as it stands: its key where it has
/// one, whether its result in the last output still stands, whether a run under `options`
/// would read it from the cache, and where it does not stand, why. `shows` says that the
/// run would show its values to a host, which reads from the cache only a binding that
/// printed nothing.
///
/// The reasons, each an object with its `what`:
///
/// - `not_run`: the script has no last output, or the statement did not run in it;
/// - `statement`: the statement is not in the last output as it is written now, being new
///   or edited;
/// - `setting`: the engine, the edition or the way the run is asked for is another;
/// - `meaning`: the text is the same and a name in it now stands for something else;
/// - `function`, with `name`: a function of the project it reaches is another, or new to it;
/// - `reads`, with `index`, `line` and `name`: it reads the binding of a statement above
///   that does not stand;
/// - `file`, with `path`: a file it read holds other bytes, or is gone;
/// - `seed`: it draws random numbers, and the statements above it that set the seed or draw
///   are not those that were there, each standing;
/// - `project`: its value holds a place of the project's code, which is not to the byte
///   what it was.
///
/// A script that does not check has no statements here, and `checked` false.
pub fn standing(
    fs: &dyn FileSystem,
    project: &Project,
    script: &str,
    text: &str,
    registry: &Registry,
    options: &RunOptions,
    shows: bool,
) -> Json {
    let checked = crate::run::check_in_project(fs, project, script, text, registry);
    let whole = |checked: bool, run: Json, statements: Vec<Json>| {
        Json::object(vec![
            ("type", Json::text("standing")),
            ("script", Json::text(script)),
            ("checked", Json::Bool(checked)),
            ("run", run),
            ("statements", Json::Array(statements)),
        ])
    };
    if checked.checked.diagnostics.has_errors() {
        return whole(false, Json::Null, Vec::new());
    }
    let program = &checked.checked.program;
    let modules = &checked.module_sources;
    let graph = crate::dependencies::graph_in(program, script, Some(registry));
    let setting = crate::run::setting_of(project, script, options);
    let last = crate::run_output::last(fs, &project.root, script);
    let then: Vec<Then> = last
        .as_ref()
        .and_then(|last| last.get("statements"))
        .and_then(Json::as_array)
        .map(|statements| statements.iter().map(then_of).collect())
        .unwrap_or_default();
    let same_setting = last
        .as_ref()
        .and_then(|last| last.get("setting"))
        .and_then(Json::as_str)
        == Some(setting.hash().as_str());
    let sources_now = sources(script, text, modules);
    let hashes = Hashes::load(fs, &project.root);
    let text_of = |file: &str| text_in(script, text, modules, file);

    // What each binding made so far is to a statement that reads it: what the last output
    // kept of it where its statement stands, and nothing otherwise.
    let mut identities: HashMap<BindingId, Option<Identity>> = HashMap::new();
    // The statements of the last output taken so far, each by one statement at most.
    let mut taken = vec![false; then.len()];
    let mut stands: Vec<bool> = Vec::with_capacity(program.statements.len());
    // Of the statements so far that have a part in the stream of random numbers: the
    // statement of the last output each is, or none where it does not stand.
    let mut stream: Vec<Option<usize>> = Vec::new();
    let mut told = Vec::with_capacity(program.statements.len());

    for (at, (statement, node)) in program.statements.iter().zip(&graph.statements).enumerate() {
        let key = result_cache::key(&setting, program, statement, &text_of, &|binding| {
            identities.get(&binding).cloned().flatten()
        });
        let own = result_cache::own(script, program, statement, &text_of);
        let name = node
            .defines
            .map(|binding| program.bindings[binding].name.clone());
        let free = |taken: &[bool], fits: &dyn Fn(&Then) -> bool| {
            then.iter()
                .position(|earlier| !taken[earlier.index_in(&then)] && fits(earlier))
        };
        // The statement of the last output with this key, if one is there.
        let by_key = key.as_ref().and_then(|key| {
            free(&taken, &|earlier| {
                earlier.key.as_deref() == Some(key.hash.as_str())
            })
        });
        let mut reasons: Vec<Json> = Vec::new();
        let was = match by_key {
            Some(was) => {
                let earlier = &then[was];
                for (path, hash) in &earlier.files {
                    if !holds(fs, project, &hashes, path, hash) {
                        reasons.push(Json::object(vec![
                            ("what", Json::text("file")),
                            ("path", Json::text(path)),
                        ]));
                    }
                }
                if key.as_ref().is_some_and(|key| key.placed)
                    && earlier.sources.as_deref() != Some(sources_now.as_str())
                {
                    reasons.push(reason("project"));
                }
                // A statement that did not draw, and has the key it had, does not draw now.
                if earlier.drew {
                    let before: Vec<Option<usize>> = then[..was]
                        .iter()
                        .enumerate()
                        .filter(|(_, earlier)| earlier.random)
                        .map(|(index, _)| Some(index))
                        .collect();
                    if stream != before {
                        reasons.push(reason("seed"));
                    }
                }
                Some(was)
            }
            None => {
                // The statement it was: the statement written the same, or for a `let` the
                // binding of the same name.
                let was = own
                    .as_ref()
                    .and_then(|own| {
                        free(&taken, &|earlier| {
                            earlier
                                .own
                                .as_ref()
                                .is_some_and(|then| then.text == own.text)
                        })
                    })
                    .or_else(|| {
                        name.as_ref().and_then(|name| {
                            free(&taken, &|earlier| earlier.name.as_ref() == Some(name))
                        })
                    });
                match was.map(|was| &then[was]) {
                    None if last.is_none() => reasons.push(reason("not_run")),
                    None => reasons.push(reason("statement")),
                    Some(earlier) => {
                        if !same_setting {
                            reasons.push(reason("setting"));
                        }
                        if let (Some(own), Some(then)) = (&own, &earlier.own) {
                            // The form holds the functions the statement reaches, so a
                            // changed function is told as that and not as another meaning.
                            let functions: Vec<Json> = own
                                .functions
                                .iter()
                                .filter(|(_, hash)| {
                                    !then.functions.iter().any(|(_, was)| was == hash)
                                })
                                .map(|(function, _)| {
                                    Json::object(vec![
                                        ("what", Json::text("function")),
                                        ("name", Json::text(function)),
                                    ])
                                })
                                .collect();
                            if own.text != then.text {
                                reasons.push(reason("statement"));
                            } else if !functions.is_empty() {
                                reasons.extend(functions);
                            } else if own.form != then.form {
                                reasons.push(reason("meaning"));
                            }
                        }
                    }
                }
                was
            }
        };
        // The bindings it reads whose statements do not stand, whatever else is so.
        if by_key.is_none() && last.is_some() {
            for above in &node.reads {
                if stands.get(*above) == Some(&false) {
                    let maker = &graph.statements[*above];
                    reasons.push(Json::object(vec![
                        ("what", Json::text("reads")),
                        ("index", Json::count(above + 1)),
                        (
                            "line",
                            Json::count(crate::statements::line_of(text, maker.span.start) as usize),
                        ),
                        (
                            "name",
                            Json::optional_text(
                                maker
                                    .defines
                                    .map(|binding| program.bindings[binding].name.as_str()),
                            ),
                        ),
                    ]));
                }
            }
            // A statement with no reason found is told as one that was not run, which is
            // safe: it is marked, and a run settles it.
            if reasons.is_empty() {
                reasons.push(reason("not_run"));
            }
        }
        let it_stands = by_key.is_some() && reasons.is_empty();
        if let Some(was) = was {
            taken[was] = true;
        }
        let is_let = matches!(statement, Statement::Let { .. });
        if let Statement::Let { binding, .. } = statement {
            identities.insert(
                *binding,
                by_key
                    .filter(|_| it_stands)
                    .and_then(|was| then[was].identity.clone()),
            );
        }
        if node.seeds || node.draws || by_key.is_some_and(|was| then[was].random) {
            stream.push(by_key.filter(|_| it_stands));
        }
        // Whether a run would read it from the cache: the conditions of the run itself
        // (`Interpreter::reuse`). A result is kept under its key wherever its statement
        // stands in the script, so a statement new to the script may have one. Of a result
        // that drew, the run asks the seed and the place among the draws, which only a run
        // knows; here it is kept where its statement stands.
        let kept = options.results.is_some_and(|results| !results.fresh)
            && key.as_ref().is_some_and(|key| {
                !key.timers
                    && crate::result_store::find(fs, &project.root, &key.hash).is_some_and(
                        |entry| {
                            entry.value.is_some() == is_let
                                && (entry.hashed || !options.hash_results)
                                && (!shows || (is_let && entry.printed.is_empty()))
                                && (!(key.placed || entry.sources.is_some())
                                    || entry.sources.as_deref() == Some(sources_now.as_str()))
                                && (entry.drew.is_none() || it_stands)
                                && entry.reads.iter().all(|read| {
                                    holds(fs, project, &hashes, &read.written, &read.hash)
                                })
                        },
                    )
            });
        stands.push(it_stands);
        let last_line = node.span.end.saturating_sub(1).max(node.span.start);
        told.push(Json::object(vec![
            ("index", Json::count(at + 1)),
            (
                "line",
                Json::count(crate::statements::line_of(text, node.span.start) as usize),
            ),
            (
                "end_line",
                Json::count(crate::statements::line_of(text, last_line) as usize),
            ),
            ("name", Json::optional_text(name.as_deref())),
            (
                "key",
                key.as_ref()
                    .map_or(Json::Null, |key| Json::text(format!("blake3:{}", key.hash))),
            ),
            ("stands", Json::Bool(it_stands)),
            ("kept", Json::Bool(kept)),
            (
                "was",
                was.map_or(Json::Null, |was| {
                    Json::object(vec![
                        ("index", Json::count(then[was].index)),
                        ("run", Json::optional_text(then[was].run.as_deref())),
                    ])
                }),
            ),
            ("reasons", Json::Array(reasons)),
        ]));
    }
    whole(
        true,
        last.as_ref()
            .and_then(|last| last.get("run"))
            .cloned()
            .unwrap_or(Json::Null),
        told,
    )
}

impl Then {
    /// Its place among the statements of the last output, which are told from 1.
    fn index_in(&self, all: &[Then]) -> usize {
        self.index
            .saturating_sub(1)
            .min(all.len().saturating_sub(1))
    }
}
