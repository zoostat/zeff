//! `zeff help <name>` (Engine and Project Specification, section 2): a function's page, or a
//! package's functions; a function of a later release says when it arrives (section 8.1, rule 7).

use zeff_diagnostics::did_you_mean;
use zeff_registry::Registry;

/// What a function is called on, in the words that tell two functions of one name apart
/// (open decision #215): read from the type of its first value, so that nothing is worded by
/// hand. `histogram`, `boxplot` and `density` are of a plot and of a frame; `plot` of a frame
/// and of a result; `min` and `max` of values and of a frame; `append` of a list and of a
/// frame; `quantile` of a frame and of a distribution; `summary` of a frame and of a result.
pub fn called_on(spec: &zeff_registry::FunctionSpec) -> &'static str {
    let first = spec.params.first().map_or("", |p| p.ty);
    let has = |word: &str| {
        first
            .split([' ', '|', '<', '>', ','])
            .any(|part| part == word)
    };
    if has("Frame") {
        "of a frame"
    } else if has("Plot") {
        "of a plot"
    } else if has("Dag") {
        "of a causal graph"
    } else if has("Dist") {
        "of a distribution"
    } else if zeff_registry::is_result_type(first) || has("Result") {
        "of a result"
    } else if has("List") {
        "of a list"
    } else {
        "of values"
    }
}

/// The line under a function's page when a package has its name (open decision #216, part
/// 1): `text`, `plot` and `datasets` are each a function and a package.
fn package_line(registry: &Registry, name: &str) -> Option<String> {
    registry
        .catalogue()
        .rows()
        .iter()
        .any(|r| r.package == name)
        .then(|| {
            format!(
                "`{name}` is also the name of a package: `zeff help package {name}` lists its functions\n"
            )
        })
}

/// The text `zeff help <name>`, the console's `:help <name>` and `help("<name>")` in a script
/// print, a project's own functions apart: the explained page of a code, or [`help_text`].
pub fn text(name: &str) -> Result<String, String> {
    if crate::explain::is_code(name) {
        return crate::explain::explain(name)
            .map(|page| crate::explain::render(&page))
            .map_err(|problem| problem.to_string());
    }
    let registry = crate::registry::registry().map_err(|errors| {
        format!(
            "internal error: this is a bug in Zeff, not in your script: {}",
            errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ")
        )
    })?;
    help_text(registry, name)
}

/// The page of `<type>.<name>`, as `RegFit.residuals` or `Frame.append` (section 9.1): the
/// function of that name called on a value of the type. `None` where the words are not a type
/// and a function of this release.
fn method_text(registry: &Registry, asked: &str) -> Option<Result<String, String>> {
    let (ty, name) = asked.rsplit_once('.')?;
    if !ty.starts_with(|c: char| c.is_ascii_uppercase()) {
        return None;
    }
    let registered = registry.named(name);
    if registered.is_empty() {
        // Of a later release: when it arrives, by its name alone.
        return (!registry.catalogue().rows_named(name).is_empty())
            .then(|| help_text(registry, name));
    }
    // A type with what it holds, `Column<Float>`, is asked for by its name alone.
    let bare = |ty: &str| ty.split('<').next().unwrap_or(ty).trim().to_string();
    let takes = |f: &zeff_registry::Registered, test: &dyn Fn(&str) -> bool| {
        f.spec
            .params
            .first()
            .is_some_and(|p| zeff_registry::spec::receiver_types(p.ty).any(|t| test(&bare(t))))
    };
    let ty = bare(ty);
    let is_result = zeff_registry::is_result_type(&ty);
    let found = registered
        .iter()
        .find(|f| takes(f, &|t| t == ty || (is_result && t == "Result")));
    Some(match found {
        Some(f) if registered.len() > 1 => {
            Ok(registry.page_titled(f, &format!("{} {}", f.spec.name, called_on(&f.spec))))
        }
        Some(f) => Ok(registry.page(f)),
        None => {
            let of: Vec<String> = registered
                .iter()
                .map(|f| match f.spec.params.first() {
                    Some(p) => format!("{name}({}: {})", p.name, p.ty),
                    None => format!("{name}()"),
                })
                .map(|call| format!("`{call}`"))
                .collect();
            Err(format!(
                "`{name}` is not called on a value of type `{ty}`. It is {}, and `zeff help {name}` prints its page",
                of.join(" or ")
            ))
        }
    })
}

/// The text `zeff help <name>` prints, or the error (exit code 1) when nothing is called `name`.
/// The words after `help` may also be `package <name>`, which lists a package whatever else has
/// its name, `<name> of a frame`, which asks for one of two functions of a name, `methods` and
/// `method <name>` for the index of methods, and `language` and `language <name>` for the
/// pages of the language; a word of the language that nothing else has opens its page.
pub fn help_text(registry: &Registry, name: &str) -> Result<String, String> {
    let catalogue = registry.catalogue();
    let name = name.trim();
    // The index of methods, and a method's page by its name (open decision #211, stage 2).
    if name == "methods" || name == "method" || name.starts_with("method ") {
        let topics = crate::methods::index().map_err(|errors| {
            format!(
                "internal error: this is a bug in Zeff, not in your script: {}",
                errors
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; ")
            )
        })?;
        let Some(asked) = name.strip_prefix("method ") else {
            return Ok(crate::methods::render_index(&topics));
        };
        let asked = asked.trim().trim_matches('"').trim();
        return match crate::methods::find(&topics, asked) {
            Some((topic, method)) => Ok(crate::methods::render(topic, method, registry)),
            None => {
                let names: Vec<&str> = topics
                    .iter()
                    .flat_map(|t| &t.methods)
                    .map(|m| m.name.as_str())
                    .collect();
                let mut message = format!("no method is called `{asked}`");
                match did_you_mean(asked, names) {
                    Some(near) => message.push_str(&format!(". Did you mean `{near}`?")),
                    None => message.push_str(". `zeff help methods` lists the methods"),
                }
                Err(message)
            }
        };
    }
    // The pages of the language, and one of them by its name (open decision #211, item 8).
    if name == "language" || name.starts_with("language ") {
        let pages = language_pages()?;
        let Some(asked) = name.strip_prefix("language ") else {
            return Ok(crate::language_pages::render_index(&pages));
        };
        let asked = asked.trim().trim_matches('"').trim();
        return match crate::language_pages::find(&pages, asked)
            .or_else(|| crate::language_pages::of_word(&pages, asked))
        {
            Some(page) => Ok(crate::language_pages::render(page, registry)),
            None => {
                let names: Vec<&str> = pages.iter().map(|p| p.name.as_str()).collect();
                let mut message = format!("no page of the language is called `{asked}`");
                match did_you_mean(asked, names) {
                    Some(near) => message.push_str(&format!(". Did you mean `{near}`?")),
                    None => message.push_str(". `zeff help language` lists the pages"),
                }
                Err(message)
            }
        };
    }
    if let Some(package) = name.strip_prefix("package ") {
        return package_text(registry, package.trim()).ok_or_else(|| {
            let packages: Vec<&str> = catalogue
                .rows()
                .iter()
                .map(|r| r.package.as_str())
                .collect();
            let mut message = format!("no package is called `{}`", package.trim());
            match did_you_mean(package.trim(), packages) {
                Some(near) => message.push_str(&format!(". Did you mean `{near}`?")),
                None => message.push_str(". `zeff help` lists the commands"),
            }
            message
        });
    }
    // One of the functions of a name, by what it is called on.
    if let Some((of_name, on)) = name.split_once(" of ") {
        let (of_name, on) = (of_name.trim(), on.trim());
        let registered = registry.named(of_name);
        if registered.is_empty() {
            return help_text(registry, of_name);
        }
        let words = |text: &str| -> String {
            let text = text.trim().to_lowercase();
            let text = text.strip_prefix("of ").unwrap_or(&text).to_string();
            text.strip_prefix("a ")
                .or_else(|| text.strip_prefix("an "))
                .unwrap_or(&text)
                .to_string()
        };
        let asked = words(on);
        return match registered
            .iter()
            .find(|f| words(called_on(&f.spec)) == asked)
        {
            Some(f) if registered.len() > 1 => {
                Ok(registry.page_titled(f, &format!("{} {}", f.spec.name, called_on(&f.spec))))
            }
            Some(f) => Ok(registry.page(f)),
            None => {
                let forms: Vec<String> = registered
                    .iter()
                    .map(|f| format!("`zeff help {of_name} {}`", called_on(&f.spec)))
                    .collect();
                Err(format!(
                    "`{of_name}` is not called on {on}. Ask for {}",
                    forms.join(" or ")
                ))
            }
        };
    }

    // A registered function: its page; a name of two functions, a chooser between them (open
    // decision #215); a home of a later release is named after it.
    let registered = registry.named(name);
    if !registered.is_empty() {
        let mut text: String = if registered.len() == 1 {
            registry.page(registered[0])
        } else {
            let count = match registered.len() {
                2 => "two".to_string(),
                3 => "three".to_string(),
                n => n.to_string(),
            };
            let mut text =
                format!("{name} is {count} functions. Choose one by what it is called on.\n");
            for f in &registered {
                let on = called_on(&f.spec);
                text.push_str(&format!("\n{name} {on}: {}\n", f.doc.summary));
                // The usage as the function's own page wraps it.
                for line in zeff_registry::render::usage_lines(&f.spec, &f.row) {
                    text.push_str(&line);
                    text.push('\n');
                }
                text.push_str(&format!(
                    "    {} package, its page: zeff help {name} {on}\n",
                    f.spec.package
                ));
            }
            text
        };
        if let Some(line) = package_line(registry, name) {
            text.push('\n');
            text.push_str(&line);
        }
        let shipped: Vec<&str> = registered.iter().map(|f| f.spec.package).collect();
        let later: Vec<String> = catalogue
            .rows_named(name)
            .iter()
            .filter(|row| !shipped.contains(&row.package.as_str()))
            .map(|row| arrives_line(row, true))
            .collect();
        if !later.is_empty() {
            text.push('\n');
            text.push_str(&later.join("\n"));
            text.push('\n');
        }
        return Ok(text);
    }

    // A function by the type it is called on, `RegFit.residuals`.
    if let Some(page) = method_text(registry, name) {
        return page;
    }

    // A shipped dataset: its page (section 8.5).
    if let Some(dataset) = registry.dataset(name) {
        return Ok(zeff_registry::render_dataset_page(
            &dataset.spec,
            &dataset.doc,
        ));
    }

    // A package: its functions, or when its first arrives.
    if let Some(text) = package_text(registry, name) {
        return Ok(text);
    }

    // A function of a later release.
    let later = catalogue.rows_named(name);
    if !later.is_empty() {
        let lines: Vec<String> = later.iter().map(|row| arrives_line(row, false)).collect();
        return Ok(lines.join("\n") + "\n");
    }
    let packages: Vec<&str> = {
        let mut p: Vec<&str> = catalogue
            .rows()
            .iter()
            .map(|r| r.package.as_str())
            .collect();
        p.sort_unstable();
        p.dedup();
        p
    };

    // A name a release took out: what to write in its place.
    if let Some(rewrite) = zeff_registry::replaced(name) {
        return Ok(format!("{rewrite}\n"));
    }

    // A word of the language that no function has, as `for`, `let` or `NA`: its page.
    let pages = language_pages()?;
    if let Some(page) = crate::language_pages::of_word(&pages, name) {
        return Ok(crate::language_pages::render(page, registry));
    }

    let mut candidates: Vec<&str> = catalogue.rows().iter().map(|r| r.name.as_str()).collect();
    candidates.extend(packages.iter().copied());
    let mut message = format!("no function or package is called `{name}`");
    match did_you_mean(name, candidates) {
        Some(near) => message.push_str(&format!(". Did you mean `{near}`?")),
        None => message.push_str(
            ". `zeff help` lists the commands, and `zeff help data` the functions of a package",
        ),
    }
    Err(message)
}

/// The pages of the language, or the internal error a page that is not in shape is: a test
/// holds every page to its shape, so a reader never meets it.
fn language_pages() -> Result<Vec<crate::language_pages::LanguagePage>, String> {
    crate::language_pages::index().map_err(|errors| {
        format!(
            "internal error: this is a bug in Zeff, not in your script: {}",
            errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ")
        )
    })
}

/// What `zeff help package <name>` prints, and `zeff help <name>` for a package whose name is
/// no function's: the functions of a package this release ships, or when a package's first
/// function arrives; `None` when no package has the name.
pub fn package_text(registry: &Registry, name: &str) -> Option<String> {
    let catalogue = registry.catalogue();
    // A package with at least one function shipped: its functions.
    if let Some(package) = registry.packages_shipped().into_iter().find(|p| *p == name) {
        let functions: Vec<_> = registry
            .functions()
            .iter()
            .filter(|f| f.spec.package == package)
            .collect();
        let total = catalogue
            .rows()
            .iter()
            .filter(|r| r.package == package && r.status != "roadmap")
            .count();
        let tier = functions[0].row.tier;
        let width = functions
            .iter()
            .map(|f| f.spec.name.len())
            .max()
            .unwrap_or(4)
            .max(4)
            + 3;
        let mut text = format!(
            "{package}: tier {tier}, {} of {total} functions in this release\n\n",
            functions.len()
        );
        for f in &functions {
            text.push_str(&format!("  {:<width$}{}\n", f.spec.name, f.doc.summary));
        }
        // Only where the catalogue has more of the package than this release ships, before
        // 1.0 or after it: a package with all its functions here has no rest to come.
        let in_all = catalogue
            .rows()
            .iter()
            .filter(|r| r.package == package)
            .count();
        if in_all > functions.len() {
            text.push_str("\nthe rest arrive with later releases. `zeff help <name>` says when\n");
        }
        return Some(text);
    }

    if !catalogue.rows().iter().any(|r| r.package == name) {
        return None;
    }
    let first = catalogue
        .rows()
        .iter()
        .filter(|r| r.package == name && r.status != "roadmap")
        .map(|r| r.release.as_str())
        .min();
    Some(match first {
        Some(release) => format!(
            "the `{name}` package has no function in this release. Its first arrives with release {release}\n"
        ),
        None => format!(
            "the `{name}` package has no function in this release. It is on the roadmap after 1.0\n"
        ),
    })
}

/// The line that says when a catalogued function arrives and where; `another` when it follows
/// the page of a function of the same name that has shipped, so that the line does not read as
/// though the function at hand were unavailable (open decision #103).
fn arrives_line(row: &zeff_registry::CatalogueRow, another: bool) -> String {
    let when = if row.status != "roadmap" {
        format!("release {}", row.release)
    } else {
        "a release after 1.0".to_string()
    };
    if another {
        format!(
            "Another `{}`, of the `{}` package, arrives with {when}: {}",
            row.name, row.package, row.description
        )
    } else {
        format!(
            "`{}` arrives with {when}, in the `{}` package: {}",
            row.name, row.package, row.description
        )
    }
}

/// The page of a function of the project, from its `///` lines (section 9.1 of the Engine and
/// Project Specification; Language Reference, section 5.3): the parts a built-in page has,
/// with Usage generated from the signature. A function of a script and a private helper may
/// have a summary line alone (open decision #269), and a part with nothing in it is left out.
pub fn project_page(function: &zeff_ir::Function) -> String {
    let doc = &function.doc;
    /// A `key: text` line of the page, with the key in lower case.
    fn is_key(line: &str) -> Option<(&str, &str)> {
        let (key, rest) = line.split_once(':')?;
        let key = key.trim();
        let plain = !key.is_empty()
            && key
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == ' ')
            && !key.starts_with(|c: char| c.is_ascii_digit());
        plain.then_some((key, rest.trim()))
    }
    let summary = doc.first().cloned().unwrap_or_default();
    let mut description: Vec<String> = Vec::new();
    let mut arguments: Vec<(String, String)> = Vec::new();
    let mut returns = String::new();
    let mut details: Vec<String> = Vec::new();
    let mut references: Vec<String> = Vec::new();
    let mut see_also = String::new();
    let mut examples: Vec<String> = Vec::new();
    for line in doc.iter().skip(1) {
        if let Some(rest) = line.strip_prefix('>') {
            examples.push(format!("> {}", rest.trim_start()));
            continue;
        }
        // An `example:` line is the caption of the example that follows, shown as the comment
        // a built-in page shows.
        if let Some(("example", text)) = is_key(line) {
            examples.push(format!("// {text}"));
            continue;
        }
        if !examples.is_empty() {
            examples.push(line.clone());
            continue;
        }
        match is_key(line) {
            Some(("returns", text)) => returns = text.to_string(),
            Some(("details", text)) => details.push(text.to_string()),
            Some(("reference" | "references", text)) => references.push(text.to_string()),
            Some(("see also", text)) => see_also = text.to_string(),
            Some((key, text)) if function.params.iter().any(|p| p.name == key) => {
                arguments.push((key.to_string(), text.to_string()));
            }
            _ => description.push(line.clone()),
        }
    }
    let usage = format!(
        "{}({})",
        function.name,
        function
            .params
            .iter()
            .map(|p| match (&p.default, p.optional) {
                (Some(_), _) => format!("{}: {} = …", p.name, p.ty),
                (None, true) => format!("{}: {}?", p.name, p.ty),
                (None, false) => format!("{}: {}", p.name, p.ty),
            })
            .collect::<Vec<_>>()
            .join(", ")
    );
    let left = format!("{}: {}", function.name, summary);
    let right = format!("{}, a function of this project", function.file);
    let gap = zeff_core::display::PAGE_WIDTH
        .saturating_sub(left.chars().count() + right.chars().count())
        .max(2);
    let mut out = format!("{left}{}{right}\n\n", " ".repeat(gap));
    let section = |out: &mut String, title: &str| {
        out.push_str(title);
        out.push('\n');
    };
    section(&mut out, "USAGE");
    out.push_str(&format!("    {usage}\n\n"));
    let text = description.join("\n").trim().to_string();
    if !text.is_empty() {
        section(&mut out, "DESCRIPTION");
    }
    for paragraph in text.split("\n\n").filter(|p| !p.trim().is_empty()) {
        for line in paragraph.lines() {
            out.push_str(&format!("    {}\n", line.trim()));
        }
        out.push('\n');
    }
    if !arguments.is_empty() {
        section(&mut out, "ARGUMENTS");
    }
    let width = arguments
        .iter()
        .map(|(n, _)| n.chars().count())
        .max()
        .unwrap_or(0);
    for (name, text) in &arguments {
        out.push_str(&format!("    {name:<width$}    {text}\n"));
    }
    if !arguments.is_empty() {
        out.push('\n');
    }
    section(&mut out, "VALUE");
    if returns.is_empty() {
        out.push_str(&format!("    {}\n\n", function.returns));
    } else {
        out.push_str(&format!("    {}: {returns}\n\n", function.returns));
    }
    if !details.is_empty() {
        section(&mut out, "DETAILS");
        for line in &details {
            out.push_str(&format!("    {line}\n"));
        }
        out.push('\n');
    }
    if !references.is_empty() {
        section(&mut out, "REFERENCES");
        for line in &references {
            out.push_str(&format!("    {line}\n"));
        }
        out.push('\n');
    }
    if !see_also.is_empty() {
        section(&mut out, "SEE ALSO");
        out.push_str(&format!("    {see_also}\n\n"));
    }
    if !examples.is_empty() {
        section(&mut out, "EXAMPLES");
        for line in &examples {
            out.push_str(&format!("    {line}\n"));
        }
    }
    // One line break ends the page, whatever its last part is.
    format!("{}\n", out.trim_end())
}

/// `zeff help <name>` inside a project: the page of a module function called `name`, or
/// `module::name`; `None` when the project defines none. A script's own functions are not
/// among them: the command names no script.
pub fn project_help(
    fs: &dyn crate::fs::FileSystem,
    project: &crate::project::Project,
    registry: &Registry,
    name: &str,
) -> Option<String> {
    let loaded = crate::modules::load(fs, project);
    if loaded.modules.is_empty() {
        return None;
    }
    let empty = zeff_syntax::parse("scripts/main.zeff", "");
    let checked = zeff_ir::check_project(
        "scripts/main.zeff",
        &empty.script,
        registry,
        Some(""),
        &loaded.modules,
    );
    own_page(&checked.program.functions, name)
}

/// The page of the project's function `name`, or `module::name`, among `functions`: those of
/// its modules, private helpers under their own names too, and those of the script; `None`
/// where there is none.
pub fn own_page(functions: &[zeff_ir::Function], name: &str) -> Option<String> {
    let (module, function) = match name.split_once("::") {
        Some((m, f)) => (Some(m), f),
        None => (None, name),
    };
    let pages: Vec<String> = functions
        .iter()
        .filter(|f| f.name == function)
        .filter(|f| module.is_none_or(|m| f.module.as_deref() == Some(m)))
        .map(project_page)
        .collect();
    if pages.is_empty() {
        None
    } else {
        Some(pages.join("\n"))
    }
}
