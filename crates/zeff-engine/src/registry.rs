//! The function registry of this engine, assembled from every package when the engine starts
//! (Engine and Project Specification, section 8.1, rule 1; section 9.1), and the bodies that run:
//! the Rust bodies the packages register, and the built-ins written in Zeff, each parsed, checked
//! and lowered here under the help contract and the tier rules.

use std::collections::HashMap;
use std::sync::OnceLock;
use zeff_core::runtime::{Body, Function};
use zeff_diagnostics::{Source, Sources};
use zeff_ir::{BuiltinChecked, BuiltinForm, enclosing_param, type_text};
use zeff_registry::{
    Catalogue, DiagnosticDecl, FunctionSpec, ParamSpec, Registry, RegistryError, ZeffSource,
    page_markdown,
};

/// Every function the packages of this release provide in Rust.
pub fn functions() -> Vec<Function> {
    let mut all = zeff_core::functions();
    all.extend(zeff_time::functions());
    all.extend(zeff_text::functions());
    all.extend(zeff_data::functions());
    all.extend(zeff_datasets::functions());
    all.extend(zeff_dist::functions());
    all.extend(zeff_results::functions());
    all.extend(zeff_stats::functions());
    all.extend(zeff_plot::functions());
    all.extend(zeff_publish::functions());
    all.extend(zeff_regress::functions());
    all.extend(zeff_glm::functions());
    all.extend(zeff_measure::functions());
    all.extend(zeff_identify::functions());
    all
}

/// Every function the packages of this release provide written in Zeff (section 9.1, "Files":
/// one `.zeff` file per function in the package's `functions/`).
pub fn zeff_sources() -> Vec<ZeffSource> {
    let mut all = zeff_core::zeff_sources();
    all.extend(zeff_data::zeff_sources());
    all.extend(zeff_regress::zeff_sources());
    all
}

/// What the packages register in Rust.
pub fn specs() -> Vec<FunctionSpec> {
    functions().into_iter().map(|f| f.spec).collect()
}

/// The Rust bodies, by package, name and the type the function is a method of
/// (`FunctionSpec::on`): a package may have two functions of one name, a function of a frame
/// and a function of a plot.
pub type Bodies = HashMap<(String, String, String), Body>;

/// A built-in written in Zeff, lowered: one program per form (which parameters are columns),
/// each holding the function and its private helpers, and its source for the lines of its
/// diagnostics.
#[derive(Debug)]
pub struct ZeffBuiltin {
    pub package: String,
    pub name: String,
    pub source: Source,
    pub forms: Vec<BuiltinForm>,
    /// Whether the body's first parameter is the enclosing frame (open decision #69), which the
    /// interpreter supplies from the frame method the call stands in, before the arguments.
    pub enclosing: bool,
    /// The usage line of the page, for the help of a message at the call.
    pub usage: String,
    /// The pragmas of the file (section 11.1), applied to the body's statements as they run.
    pub allows: Vec<zeff_syntax::Allow>,
}

/// The lowered built-ins written in Zeff, by package and name.
pub type ZeffBodies = HashMap<(String, String), ZeffBuiltin>;

/// The registry and the Zeff bodies, built together.
#[derive(Debug)]
pub struct Built {
    pub registry: Registry,
    pub zeff: ZeffBodies,
}

/// Build the registry from the Rust functions, the Zeff sources and the catalogue, with the
/// shipped datasets; every problem is returned together, and any makes the engine not run: that
/// is the build check of section 9.1 (and `cargo test` runs the same check).
pub fn build(
    functions: &[Function],
    sources: &[ZeffSource],
    catalogue: Catalogue,
    datasets: Vec<zeff_registry::DatasetSpec>,
) -> Result<Built, Vec<RegistryError>> {
    let mut specs: Vec<FunctionSpec> = functions.iter().map(|f| f.spec.clone()).collect();
    let mut errors: Vec<RegistryError> = Vec::new();
    // 1. Each Zeff source read for its signature and its page: the `fn` line gives the
    //    parameters and the return type, the `///` lines the page, in the Markdown of a Rust page.
    let mut parsed: Vec<(ZeffSource, bool)> = Vec::new();
    for source in sources {
        match derive_spec(source, &catalogue) {
            Ok((spec, lift)) => {
                specs.push(spec);
                parsed.push((*source, lift));
            }
            Err(problems) => errors.push(RegistryError::ZeffBody {
                package: source.package.to_string(),
                name: source.name.to_string(),
                problems,
            }),
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    // The Accuracy part of every page, printed from the validation record (section 9.1;
    // release 0.10.0, step 47): what the function was compared with, on what, and how
    // closely it agrees, as the tests measured it. A function the record does not hold (a
    // fixture of a test) keeps what its own registration says.
    let accuracy = accuracy_lines();
    let mut named: HashMap<&'static str, usize> = HashMap::new();
    for spec in &specs {
        *named.entry(spec.name).or_default() += 1;
    }
    for spec in &mut specs {
        let key = if named[spec.name] > 1 {
            format!("{} {}", spec.name, crate::help::called_on(spec))
        } else {
            spec.name.to_string()
        };
        if let Some(measured) = accuracy.get(key.as_str()) {
            spec.accuracy = Some(zeff_registry::AccuracyRecord {
                reference: (*measured).to_string(),
                last_run: None,
            });
        }
    }
    // 2. The registry over every signature and page, Rust and Zeff alike.
    let mut registry = Registry::build_with(specs, catalogue)?;
    // 3. Each Zeff body checked under every form it may be called in, lowered once, and held to
    //    the tier rules (section 8.1, rules 2 and 3): a body calls its own package and the
    //    packages below it, or before it in its tier, never upwards.
    let mut zeff: ZeffBodies = HashMap::new();
    let mut calls_of: HashMap<(String, String), Vec<(String, String)>> = HashMap::new();
    // The codes a body gives `warn` and `note` (section 5.4), with the title of each one's page
    // for the built-in's "Warnings and notes"; a code without a page is a build failure.
    let mut codes_of: HashMap<(String, String), Vec<DiagnosticDecl>> = HashMap::new();
    for (source, lift) in &parsed {
        let source_text = Source::new(source.file, source.text);
        let mut sources_for_rendering = Sources::new();
        sources_for_rendering.add(source_text.clone());
        let checked: BuiltinChecked =
            match zeff_ir::check_builtin(source.name, source.file, source.text, &registry, *lift) {
                Ok(checked) => checked,
                Err(problems) => {
                    errors.push(RegistryError::ZeffBody {
                        package: source.package.to_string(),
                        name: source.name.to_string(),
                        problems: problems
                            .iter()
                            .map(|p| {
                                let rendered = p.diagnostic.render(&sources_for_rendering);
                                if p.form.is_empty() {
                                    rendered
                                } else {
                                    format!("{} ({})", rendered.trim_end(), p.form)
                                }
                            })
                            .collect(),
                    });
                    continue;
                }
            };
        // A pragma of the file names a warning's code, as a script's does (Z0317 otherwise).
        let unknown = crate::pragmas::unknown_codes(source.file, &checked.allows);
        if !unknown.is_empty() {
            errors.push(RegistryError::ZeffBody {
                package: source.package.to_string(),
                name: source.name.to_string(),
                problems: unknown
                    .iter()
                    .map(|d| d.render(&sources_for_rendering))
                    .collect(),
            });
            continue;
        }
        let own = registry
            .catalogue()
            .find(source.package, source.name)
            .cloned()
            .expect("a registered function has a row");
        let mut upwards: Vec<String> = Vec::new();
        for (package, name) in &checked.calls {
            let Some(row) = registry.catalogue().find(package, name) else {
                continue;
            };
            let allowed = *package == source.package
                || row.tier < own.tier
                || (row.tier == own.tier && row.tier_order < own.tier_order);
            if !allowed {
                upwards.push(format!(
                    "`{}` of `{}` (tier {}) calls `{package}::{name}` of tier {}: a built-in calls its own package and the packages below it, or before it in its tier, never upwards (section 8.1, rules 2 and 3)",
                    source.name, source.package, own.tier, row.tier
                ));
            }
        }
        if !upwards.is_empty() {
            errors.push(RegistryError::ZeffBody {
                package: source.package.to_string(),
                name: source.name.to_string(),
                problems: upwards,
            });
            continue;
        }
        let key = (source.package.to_string(), source.name.to_string());
        let mut own_codes: Vec<DiagnosticDecl> = Vec::new();
        let mut unknown: Vec<String> = Vec::new();
        // A code the body raises is said in the function's own words where its source has a
        // line for it, and by the title of the code's page otherwise. Only the second is text
        // made here, and it is made only where it is kept: a string held for the engine's
        // life that nothing holds is a leak, which the fuzzer's leak check reports (the
        // nightly run of 15 November 2026, after step 7a of release 0.8.0).
        let own_decl =
            |code: &str, title: String| match source.also.iter().find(|(c, _)| *c == code) {
                Some((c, when)) => DiagnosticDecl::new(c, when),
                None => DiagnosticDecl::new(leak(code.to_string()), leak(title)),
            };
        for code in &checked.codes {
            match crate::explain::explain(code) {
                Ok(page) if code.starts_with('W') => {
                    own_codes.push(own_decl(code, page.title));
                }
                _ => unknown.push(format!(
                    "`{}` of `{}` gives `warn` or `note` the code `{code}`, which no warning of the engine has. `code:` takes a warning's code",
                    source.name, source.package
                )),
            }
        }
        // The codes the body gives `error` (open decision #89): each an error's code of the
        // engine with an explained page, never an internal one; they join the page's
        // "Warnings and notes" as the codes of `warn` and `note` do.
        for code in &checked.error_codes {
            match crate::explain::explain(code) {
                Ok(page) if code.starts_with('Z') && !code.starts_with("Z9") => {
                    own_codes.push(own_decl(code, page.title));
                }
                _ => unknown.push(format!(
                    "`{}` of `{}` gives `error` the code `{code}`, which no error of the engine has. `code:` takes an error's code with an explained page",
                    source.name, source.package
                )),
            }
        }
        if !unknown.is_empty() {
            errors.push(RegistryError::ZeffBody {
                package: source.package.to_string(),
                name: source.name.to_string(),
                problems: unknown,
            });
            continue;
        }
        codes_of.insert(key.clone(), own_codes);
        calls_of.insert(key.clone(), checked.calls.clone());
        zeff.insert(
            key,
            ZeffBuiltin {
                package: source.package.to_string(),
                name: source.name.to_string(),
                source: source_text,
                forms: checked.forms,
                enclosing: checked.enclosing,
                usage: registry
                    .function(source.package, source.name)
                    .map(|f| f.spec.usage())
                    .unwrap_or_default(),
                allows: checked.allows,
            },
        );
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    // 4. "Warnings and notes" generated: a Zeff built-in raises what the functions its body calls
    //    declare (section 9.1), read to a fixed point since a Zeff built-in may call another.
    let mut declared: HashMap<(String, String), Vec<DiagnosticDecl>> = registry
        .functions()
        .iter()
        .map(|f| {
            (
                (f.spec.package.to_string(), f.spec.name.to_string()),
                f.spec.diagnostics.clone(),
            )
        })
        .collect();
    let mut keys: Vec<(String, String)> = calls_of.keys().cloned().collect();
    keys.sort();
    // What a Zeff built-in declares of its own: the Z0401 of the enclosing frame.
    let own_of: HashMap<(String, String), Vec<DiagnosticDecl>> = keys
        .iter()
        .map(|key| (key.clone(), declared[key].clone()))
        .collect();
    // The two lists a source may carry (open decision #139): the codes of the called
    // functions that its body cannot raise, left off the page, and the codes its own operators
    // and conditions raise, which no called function declares, put on it.
    let lists_of: HashMap<(String, String), &ZeffSource> = parsed
        .iter()
        .map(|(source, _)| {
            (
                (source.package.to_string(), source.name.to_string()),
                source,
            )
        })
        .collect();
    for _ in 0..=keys.len() {
        let mut changed = false;
        for key in &keys {
            let mut generated: Vec<DiagnosticDecl> = own_of[key].clone();
            // The codes the body gives `warn`, `note` or `error`, each already in the function's
            // own words or under the title of its page; then the source's other lines.
            for decl in &codes_of[key] {
                if !generated.iter().any(|g| g.code == decl.code) {
                    generated.push(decl.clone());
                }
            }
            for (code, when) in lists_of[key].also {
                if !generated.iter().any(|g| g.code == *code) {
                    generated.push(DiagnosticDecl::new(code, when));
                }
            }
            for callee in &calls_of[key] {
                for decl in declared.get(callee).into_iter().flatten() {
                    let excluded = lists_of[key]
                        .cannot
                        .iter()
                        .any(|(code, _)| *code == decl.code);
                    if !excluded && !generated.iter().any(|g| g.code == decl.code) {
                        generated.push(decl.clone());
                    }
                }
            }
            if declared.get(key) != Some(&generated) {
                declared.insert(key.clone(), generated);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    // The lists are held to what they say: a code excluded is one a called function declares
    // and the body does not raise itself; a code added is a code of the engine that no called
    // function still on the page declares; each carries its reason.
    for key in &keys {
        let source = lists_of[key];
        let mut problems: Vec<String> = Vec::new();
        let from_callees = |code: &str, with_excluded: bool| {
            calls_of[key].iter().any(|callee| {
                declared.get(callee).into_iter().flatten().any(|decl| {
                    decl.code == code
                        && (with_excluded || !source.cannot.iter().any(|(c, _)| *c == code))
                })
            })
        };
        for (code, reason) in source.cannot {
            if reason.trim().is_empty() {
                problems.push(format!(
                    "`{}` lists `{code}` as a code its body cannot raise, without the reason",
                    source.name
                ));
            }
            if !from_callees(code, true) {
                problems.push(format!(
                    "`{}` lists `{code}` as a code its body cannot raise, but no function the body calls declares it: the line is out of date",
                    source.name
                ));
            }
            if own_of[key]
                .iter()
                .chain(&codes_of[key])
                .any(|d| d.code == *code)
            {
                problems.push(format!(
                    "`{}` lists `{code}` as a code its body cannot raise, and raises it itself",
                    source.name
                ));
            }
        }
        for (code, when) in source.also {
            if when.trim().is_empty() {
                problems.push(format!(
                    "`{}` lists `{code}` as a code of its own, without saying when",
                    source.name
                ));
            }
            // A note has no code, and is listed with an empty one.
            if !code.is_empty() && crate::explain::explain(code).is_err() {
                problems.push(format!(
                    "`{}` lists `{code}` as a code of its own, which no diagnostic of the engine has",
                    source.name
                ));
            }
            // A code the body gives `warn`, `note` or `error` itself is its own whatever its
            // callees declare: the line says when the body raises it (open decision #89).
            let raised_by_the_body = codes_of[key].iter().any(|d| d.code == *code);
            if from_callees(code, false) && !raised_by_the_body {
                problems.push(format!(
                    "`{}` lists `{code}` as a code of its own, but a function its body calls declares it already",
                    source.name
                ));
            }
        }
        if !problems.is_empty() {
            errors.push(RegistryError::ZeffBody {
                package: source.package.to_string(),
                name: source.name.to_string(),
                problems,
            });
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    for key in &keys {
        registry.declare_diagnostics(&key.0, &key.1, declared[key].clone());
    }
    let registry = registry.with_datasets(datasets)?;
    Ok(Built { registry, zeff })
}

/// Text that lives as long as the engine, as a Rust page's does.
fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// Whether a type names one row's value, so that a column may stand for it (section 3.7,
/// "Columns and scalars").
fn scalar(ty: &str) -> bool {
    matches!(ty, "Bool" | "Int" | "Float" | "Str" | "Date" | "DateTime")
}

/// The signature and page of a Zeff source, from its `fn` line and `///` lines, and whether the
/// function lifts (a scalar function of `core`, or a method on a value that is not a frame
/// returning a scalar; the checker's rule). The strings live as long as the engine, as a Rust
/// page's do.
fn derive_spec(
    source: &ZeffSource,
    catalogue: &Catalogue,
) -> Result<(FunctionSpec, bool), Vec<String>> {
    let parsed = zeff_syntax::parse(source.file, source.text);
    let Some(f) = parsed.script.items.iter().find_map(|item| match item {
        zeff_syntax::ast::Item::Fn(f) if f.name.text == source.name => Some(f),
        _ => None,
    }) else {
        return Err(vec![format!(
            "`{}` defines no function called `{}`. A built-in's file is named after the one public function it defines",
            source.file, source.name
        )]);
    };
    let Some(row) = catalogue.find(source.package, source.name) else {
        return Err(vec![format!(
            "{}::{} has no row in zeff_functions.csv",
            source.package, source.name
        )]);
    };
    let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
    let method = row.kind.ends_with("method");
    // The enclosing frame, `data: Frame = enclosing` first (open decision #69), is supplied by
    // the frame method the call stands in: the usage line and the page leave it out, and the
    // function declares the Z0401 it raises outside one, as `n()` does.
    // A mark anywhere else is the checker's to refuse (Z0323), so every marked parameter is
    // left out here, and the usage check does not speak first.
    let enclosing = f.params.first().is_some_and(enclosing_param);
    let params: Vec<ParamSpec> = f
        .params
        .iter()
        .filter(|p| !enclosing_param(p))
        .map(|p| {
            let ty = type_text(&p.ty);
            let (ty, nullable) = match ty.strip_suffix('?') {
                Some(inner) => (inner.to_string(), true),
                None => (ty, false),
            };
            let default = p
                .default
                .as_ref()
                .and_then(|d| source.text.get(d.span.start..d.span.end))
                .map(|d| leak(d.to_string()));
            ParamSpec {
                name: leak(p.name.text.clone()),
                ty: leak(ty),
                default,
                option: nullable || default.is_some(),
            }
        })
        .collect();
    let returns = leak(type_text(&f.ret));
    let names: Vec<&str> = params.iter().map(|p| p.name).collect();
    let doc: Vec<String> = f.doc.iter().map(|d| d.text.clone()).collect();
    let help = leak(page_markdown(source.name, &names, &doc));
    // The checker's rule, with one more exclusion: a function that returns nothing (`assert`)
    // has no column form, since a column of nothing is not a value.
    let lift = returns != "Nothing"
        && ((source.package == "core" && !method)
            || (method && params.first().is_some_and(|p| p.ty != "Frame") && scalar(returns)));
    Ok((
        FunctionSpec {
            name: source.name,
            package: source.package,
            method,
            params,
            rest: None,
            returns,
            diagnostics: if enclosing {
                vec![DiagnosticDecl::new(
                    "Z0401",
                    "outside a frame method, where there is no frame around the call",
                )]
            } else {
                Vec::new()
            },
            help,
            accuracy: None,
        },
        lift,
    ))
}

/// The engine's registry and Zeff bodies, built once from every package.
fn built() -> Result<&'static Built, Vec<RegistryError>> {
    static BUILT: OnceLock<Result<Built, Vec<RegistryError>>> = OnceLock::new();
    BUILT
        .get_or_init(|| {
            let catalogue = Catalogue::compiled().map_err(|e| vec![RegistryError::Catalogue(e)])?;
            let built = build(
                &functions(),
                &zeff_sources(),
                catalogue,
                zeff_datasets::dataset_specs(),
            )?;
            // What each page refers to, for the functions that read it at run time (`cite`).
            zeff_registry::references::set_pages(built.registry.reference_pages());
            // And the page itself (`help`).
            zeff_registry::set_page_text(crate::help::text);
            Ok(built)
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// What each help page prints under Accuracy, compiled in from the file the validation record
/// is printed to (`cargo run -p xtask -- validation` writes it; `validation --check` holds it
/// to the record).
pub const ACCURACY: &str = include_str!("../../../docs/validation/accuracy.txt");

/// The lines of [`ACCURACY`]: the function, as a help page is asked for, and its sentence.
pub fn accuracy_lines() -> HashMap<&'static str, &'static str> {
    ACCURACY
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once('\t'))
        .collect()
}

/// The registry, built once. An incomplete help page, a function the catalogue does not know
/// or a Zeff body that does not check makes this fail, and then the engine does not run: that is
/// the build check of section 9.1.
pub fn registry() -> Result<&'static Registry, Vec<RegistryError>> {
    built().map(|b| &b.registry)
}

/// The lowered built-ins written in Zeff; empty when the registry did not build, which stops a
/// run before any body is needed.
pub fn zeff_bodies() -> &'static ZeffBodies {
    static EMPTY: OnceLock<ZeffBodies> = OnceLock::new();
    match built() {
        Ok(b) => &b.zeff,
        Err(_) => EMPTY.get_or_init(HashMap::new),
    }
}

/// The Rust bodies of every registered function.
pub fn bodies() -> &'static Bodies {
    static BODIES: OnceLock<Bodies> = OnceLock::new();
    BODIES.get_or_init(|| {
        functions()
            .into_iter()
            .map(|f| {
                (
                    (
                        f.spec.package.to_string(),
                        f.spec.name.to_string(),
                        f.spec.on().to_string(),
                    ),
                    f.body,
                )
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_registry_of_this_engine_builds_and_every_function_has_a_body() {
        let registry = registry().unwrap_or_else(|errors| {
            let text: Vec<String> = errors.iter().map(ToString::to_string).collect();
            panic!("{}", text.join("\n"));
        });
        assert!(registry.function("core", "print").is_some());
        assert!(registry.function("data", "import").is_some());
        assert!(registry.function("data", "mean").is_some());
        assert_eq!(
            registry.packages_shipped(),
            [
                "core", "time", "text", "data", "dist", "results", "stats", "plot", "datasets",
                "publish", "regress", "glm", "measure", "identify",
            ]
        );
        assert_eq!(registry.datasets().len(), 5);
        let zeff = zeff_bodies();
        for f in registry.functions() {
            let key = (f.spec.package.to_string(), f.spec.name.to_string());
            let on = (key.0.clone(), key.1.clone(), f.spec.on().to_string());
            assert!(
                bodies().contains_key(&on) || zeff.contains_key(&key),
                "{} has no body",
                f.spec.name
            );
        }
    }
}
