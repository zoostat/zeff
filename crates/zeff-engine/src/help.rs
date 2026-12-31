//! `zeff help <name>` (Engine and Project Specification, section 2): a function's page, or a
//! package's functions; a function of a later release says when it arrives (section 8.1, rule 7).

mod data;

pub use data::FORMAT;

use zeff_diagnostics::{did_you_mean, json_string};
use zeff_registry::{Example, Registered, RegisteredDataset, Registry};

/// What `zeff help <name>` finds. The text the command line prints ([`Found::text`]) and the
/// record an interface reads ([`Found::json`]) are both made from it, so that they cannot
/// name two different pages (open decision #388).
#[derive(Debug, Clone)]
pub enum Found<'a> {
    /// The page of a function, with what it is called on where two functions share the name.
    Function {
        function: &'a Registered,
        on: Option<&'static str>,
        notes: Vec<Note>,
    },
    /// A name of two functions: a chooser between them (open decision #215).
    Functions {
        name: String,
        functions: Vec<&'a Registered>,
        notes: Vec<Note>,
    },
    Dataset(&'a RegisteredDataset),
    /// The functions of a package this release ships.
    Package {
        list: PackageList<'a>,
        notes: Vec<Note>,
    },
    /// The explained page of a code (`crate::explain`).
    Code(crate::explain::Explained),
    /// The index of methods, and one method of it (`crate::methods`).
    Methods(Vec<crate::methods::Topic>),
    Method(crate::methods::Topic, crate::methods::Method),
    /// The list of the pages of the language, and one of them (`crate::language_pages`).
    Language(Vec<crate::language_pages::LanguagePage>),
    LanguagePage(crate::language_pages::LanguagePage),
    /// The functions of the project of a name, one or, in several modules, more.
    Project(Vec<OwnPage>),
    /// No page, and what there is to say of the name instead.
    Notice(Vec<Note>),
}

/// A line beside a page, or in place of one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    /// `package`, of a package of the name; `later`, of what a later release brings;
    /// `replaced`, of a name a release took out.
    pub about: &'static str,
    pub text: String,
}

impl Note {
    fn new(about: &'static str, text: impl Into<String>) -> Note {
        Note {
            about,
            text: text.into(),
        }
    }
}

/// The functions of a package, as `zeff help <package>` lists them.
#[derive(Debug, Clone)]
pub struct PackageList<'a> {
    pub name: &'a str,
    pub tier: u8,
    /// How many functions of 1.0 the package is to have.
    pub planned: usize,
    pub functions: Vec<&'a Registered>,
}

/// The lines after a page: a blank line before each kind of them.
fn write_notes(out: &mut String, notes: &[Note]) {
    let mut about = "";
    for note in notes {
        if note.about != about {
            out.push('\n');
            about = note.about;
        }
        out.push_str(&note.text);
        out.push('\n');
    }
}

impl Found<'_> {
    /// The page as the command line prints it.
    pub fn text(&self, registry: &Registry) -> String {
        match self {
            Found::Function {
                function,
                on,
                notes,
            } => {
                let mut text = match on {
                    Some(on) => {
                        registry.page_titled(function, &format!("{} {on}", function.spec.name))
                    }
                    None => registry.page(function),
                };
                write_notes(&mut text, notes);
                text
            }
            Found::Functions {
                name,
                functions,
                notes,
            } => {
                let count = match functions.len() {
                    2 => "two".to_string(),
                    3 => "three".to_string(),
                    n => n.to_string(),
                };
                let mut text =
                    format!("{name} is {count} functions. Choose one by what it is called on.\n");
                for f in functions {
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
                write_notes(&mut text, notes);
                text
            }
            Found::Dataset(dataset) => {
                zeff_registry::render_dataset_page(&dataset.spec, &dataset.doc)
            }
            Found::Package { list, notes } => {
                let width = list
                    .functions
                    .iter()
                    .map(|f| f.spec.name.len())
                    .max()
                    .unwrap_or(4)
                    .max(4)
                    + 3;
                let mut text = format!(
                    "{}: tier {}, {} of {} functions in this release\n\n",
                    list.name,
                    list.tier,
                    list.functions.len(),
                    list.planned
                );
                for f in &list.functions {
                    text.push_str(&format!("  {:<width$}{}\n", f.spec.name, f.doc.summary));
                }
                write_notes(&mut text, notes);
                text
            }
            Found::Code(page) => crate::explain::render(page),
            Found::Methods(topics) => crate::methods::render_index(topics),
            Found::Method(topic, method) => crate::methods::render(topic, method, registry),
            Found::Language(pages) => crate::language_pages::render_index(pages),
            Found::LanguagePage(page) => crate::language_pages::render(page, registry),
            Found::Project(pages) => pages
                .iter()
                .map(OwnPage::text)
                .collect::<Vec<_>>()
                .join("\n"),
            Found::Notice(notes) => notes
                .iter()
                .map(|note| format!("{}\n", note.text))
                .collect(),
        }
    }

    /// The kind of page, as the record names it.
    pub fn kind(&self) -> &'static str {
        match self {
            Found::Function { .. } => "function",
            Found::Functions { .. } => "functions",
            Found::Dataset(_) => "dataset",
            Found::Package { .. } => "package",
            Found::Code(_) => "code",
            Found::Methods(_) => "methods",
            Found::Method(..) => "method",
            Found::Language(_) => "language",
            Found::LanguagePage(_) => "language_page",
            Found::Project(_) => "project",
            Found::Notice(_) => "notice",
        }
    }

    /// The answer to `name` as one JSON record on a line, of the form of [`data`]: what
    /// `zeff help <name> --format json` prints and the browser's worker gives. The parts of a
    /// code, a method and a page of the language are the records their own commands give.
    pub fn json(&self, registry: &Registry, name: &str) -> String {
        let none: &[Note] = &[];
        let (page, notes) = match self {
            Found::Function {
                function,
                on,
                notes,
            } => (data::function(registry, function, *on), notes.as_slice()),
            Found::Functions {
                name,
                functions,
                notes,
            } => (data::functions(name, functions), notes.as_slice()),
            Found::Dataset(dataset) => (data::dataset(dataset), none),
            Found::Package { list, notes } => (data::package(registry, list), notes.as_slice()),
            Found::Code(page) => (crate::explain::json(page), none),
            Found::Methods(topics) => (crate::methods::index_json(topics), none),
            Found::Method(topic, method) => (crate::methods::json(topic, method, registry), none),
            Found::Language(pages) => (crate::language_pages::index_json(pages), none),
            Found::LanguagePage(page) => (crate::language_pages::json(page, registry), none),
            Found::Project(pages) => (data::project(pages), none),
            Found::Notice(notes) => ("null".to_string(), notes.as_slice()),
        };
        let notes: Vec<String> = notes
            .iter()
            .map(|note| {
                format!(
                    "{{\"about\": {}, \"text\": {}}}",
                    json_string(note.about),
                    json_string(&note.text)
                )
            })
            .collect();
        format!(
            "{{\"type\": \"help\", \"format\": {FORMAT}, \"name\": {}, \"kind\": {}, \"page\": {page}, \"notes\": [{}], \"text\": {}}}",
            json_string(name),
            json_string(self.kind()),
            notes.join(", "),
            json_string(&self.text(registry))
        )
    }
}

/// The errors of a part of the engine that did not build, as one message.
fn internal<E: ToString>(errors: &[E]) -> String {
    format!(
        "internal error: this is a bug in Zeff, not in your script: {}",
        errors
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; ")
    )
}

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
fn package_note(registry: &Registry, name: &str) -> Option<Note> {
    registry
        .catalogue()
        .rows()
        .iter()
        .any(|r| r.package == name)
        .then(|| {
            Note::new(
                "package",
                format!(
                    "`{name}` is also the name of a package: `zeff help package {name}` lists its functions"
                ),
            )
        })
}

/// The text `zeff help <name>`, the console's `:help <name>` and `help("<name>")` in a script
/// print, a project's own functions apart: the explained page of a code, or [`help_text`].
pub fn text(name: &str) -> Result<String, String> {
    let registry = crate::registry::registry().map_err(|errors| internal(&errors))?;
    Ok(find(registry, name)?.text(registry))
}

/// What `zeff help <name>` finds, a project's own functions apart: the page of a code, or
/// what [`find_name`] finds.
pub fn find<'a>(registry: &'a Registry, name: &str) -> Result<Found<'a>, String> {
    if crate::explain::is_code(name) {
        return crate::explain::explain(name)
            .map(Found::Code)
            .map_err(|problem| problem.to_string());
    }
    find_name(registry, name)
}

/// The page of `<type>.<name>`, as `RegFit.residuals` or `Frame.append` (section 9.1): the
/// function of that name called on a value of the type. `None` where the words are not a type
/// and a function of this release.
fn of_type<'a>(registry: &'a Registry, asked: &str) -> Option<Result<Found<'a>, String>> {
    let (ty, name) = asked.rsplit_once('.')?;
    if !ty.starts_with(|c: char| c.is_ascii_uppercase()) {
        return None;
    }
    let registered = registry.named(name);
    if registered.is_empty() {
        // Of a later release: when it arrives, by its name alone.
        return (!registry.catalogue().rows_named(name).is_empty())
            .then(|| find_name(registry, name));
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
        Some(f) => Ok(one_of(f, registered.len())),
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
    Ok(find_name(registry, name)?.text(registry))
}

/// The page of one of the functions of a name, titled by what it is called on where there
/// are more of them.
fn one_of(function: &Registered, of_the_name: usize) -> Found<'_> {
    Found::Function {
        function,
        on: (of_the_name > 1).then(|| called_on(&function.spec)),
        notes: Vec::new(),
    }
}

/// What the words after `zeff help` find, a code apart: see [`help_text`].
pub fn find_name<'a>(registry: &'a Registry, name: &str) -> Result<Found<'a>, String> {
    let catalogue = registry.catalogue();
    let name = name.trim();
    // The index of methods, and a method's page by its name (open decision #211, stage 2).
    if name == "methods" || name == "method" || name.starts_with("method ") {
        let topics = crate::methods::index().map_err(|errors| internal(&errors))?;
        let Some(asked) = name.strip_prefix("method ") else {
            return Ok(Found::Methods(topics));
        };
        let asked = asked.trim().trim_matches('"').trim();
        return match crate::methods::find(&topics, asked) {
            Some((topic, method)) => Ok(Found::Method(topic.clone(), method.clone())),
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
            return Ok(Found::Language(pages));
        };
        let asked = asked.trim().trim_matches('"').trim();
        return match crate::language_pages::find(&pages, asked)
            .or_else(|| crate::language_pages::of_word(&pages, asked))
        {
            Some(page) => Ok(Found::LanguagePage(page.clone())),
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
        return find_package(registry, package.trim()).ok_or_else(|| {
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
            return find_name(registry, of_name);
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
            Some(f) => Ok(one_of(f, registered.len())),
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
        let shipped: Vec<&str> = registered.iter().map(|f| f.spec.package).collect();
        let mut notes: Vec<Note> = package_note(registry, name).into_iter().collect();
        notes.extend(
            catalogue
                .rows_named(name)
                .iter()
                .filter(|row| !shipped.contains(&row.package.as_str()))
                .map(|row| arrives(catalogue, row, true)),
        );
        return Ok(if let [function] = registered[..] {
            Found::Function {
                function,
                on: None,
                notes,
            }
        } else {
            Found::Functions {
                name: name.to_string(),
                functions: registered,
                notes,
            }
        });
    }

    // A function by the type it is called on, `RegFit.residuals`.
    if let Some(page) = of_type(registry, name) {
        return page;
    }

    // A shipped dataset: its page (section 8.5).
    if let Some(dataset) = registry.dataset(name) {
        return Ok(Found::Dataset(dataset));
    }

    // A package: its functions, or when its first arrives.
    if let Some(found) = find_package(registry, name) {
        return Ok(found);
    }

    // A function of a later release.
    let later = catalogue.rows_named(name);
    if !later.is_empty() {
        return Ok(Found::Notice(
            later
                .iter()
                .map(|row| arrives(catalogue, row, false))
                .collect(),
        ));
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
        return Ok(Found::Notice(vec![Note::new("replaced", rewrite)]));
    }

    // A word of the language that no function has, as `for`, `let` or `NA`: its page.
    let pages = language_pages()?;
    if let Some(page) = crate::language_pages::of_word(&pages, name) {
        return Ok(Found::LanguagePage(page.clone()));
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
    crate::language_pages::index().map_err(|errors| internal(&errors))
}

/// What `zeff help package <name>` prints, and `zeff help <name>` for a package whose name is
/// no function's: the functions of a package this release ships, or when a package's first
/// function arrives; `None` when no package has the name.
fn find_package<'a>(registry: &'a Registry, name: &str) -> Option<Found<'a>> {
    let catalogue = registry.catalogue();
    // A package with at least one function shipped: its functions.
    if let Some(package) = registry.packages_shipped().into_iter().find(|p| *p == name) {
        let functions: Vec<&Registered> = registry
            .functions()
            .iter()
            .filter(|f| f.spec.package == package)
            .collect();
        let of_the_package = || catalogue.rows().iter().filter(|r| r.package == package);
        // Only where the catalogue has more of the package than this release ships, before
        // 1.0 or after it: a package with all its functions here has no rest to come.
        let more = of_the_package().count() > functions.len();
        return Some(Found::Package {
            notes: more
                .then(|| {
                    Note::new(
                        "later",
                        "the rest arrive with later releases. `zeff help <name>` says when",
                    )
                })
                .into_iter()
                .collect(),
            list: PackageList {
                name: package,
                tier: functions[0].row.tier,
                planned: of_the_package().filter(|r| r.status != "roadmap").count(),
                functions,
            },
        });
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
    Some(Found::Notice(vec![Note::new(
        "later",
        match first {
            Some(release) => format!(
                "the `{name}` package has no function in this release. Its first arrives with release {release}"
            ),
            None => format!(
                "the `{name}` package has no function in this release. It is on the roadmap after 1.0"
            ),
        },
    )]))
}

/// The line that says when a catalogued function arrives and where; `another` when it follows
/// the page of a function of the same name that has shipped, so that the line does not read as
/// though the function at hand were unavailable (open decision #103).
///
/// What the function will do is the row's description. A build that keeps the catalogue's
/// long columns apart (`catalogue` is then the kept one) reads it from the whole catalogue
/// its help file gives, and until then says where it is.
fn arrives(
    catalogue: &zeff_registry::Catalogue,
    row: &zeff_registry::CatalogueRow,
    another: bool,
) -> Note {
    let description = if catalogue.is_kept() {
        crate::texts_apart::whole_catalogue().and_then(|whole| {
            whole
                .rows()
                .iter()
                .find(|one| one.id == row.id)
                .map(|one| one.description.as_str())
        })
    } else {
        Some(row.description.as_str())
    };
    Note::new("later", arrives_text(row, another, description))
}

/// The words of [`arrives`]: with the function's description, or, where the engine is still
/// without it, with where it is.
fn arrives_text(
    row: &zeff_registry::CatalogueRow,
    another: bool,
    description: Option<&str>,
) -> String {
    let when = if row.status != "roadmap" {
        format!("release {}", row.release)
    } else {
        "a release after 1.0".to_string()
    };
    let head = if another {
        format!(
            "Another `{}`, of the `{}` package, arrives with {when}",
            row.name, row.package
        )
    } else {
        format!(
            "`{}` arrives with {when}, in the `{}` package",
            row.name, row.package
        )
    };
    match description {
        Some(description) => format!("{head}: {description}"),
        None => format!("{head}. {LATER_APART}"),
    }
}

/// What stands for a later function's description until the help file is given.
pub const LATER_APART: &str =
    "What it will do is in the help file of this build, which the engine has not been given yet.";

/// The page of a function of the project, from its `///` lines (section 9.1 of the Engine and
/// Project Specification; Language Reference, section 5.3): the parts a built-in page has,
/// with Usage generated from the signature. A function of a script and a private helper may
/// have a summary line alone (open decision #269), and a part with nothing in it is left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnPage {
    pub name: String,
    pub module: Option<String>,
    pub file: String,
    pub summary: String,
    /// The paragraphs, a line break where the file has one.
    pub description: Vec<String>,
    /// The arguments the page writes of, in its order, then the others of the signature.
    pub arguments: Vec<OwnArgument>,
    /// The type it gives, and what the page says of it, which may be empty.
    pub returns: String,
    pub value: String,
    pub details: Vec<String>,
    pub references: Vec<String>,
    pub see_also: Vec<String>,
    pub examples: Vec<Example>,
}

/// An argument of a function of the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnArgument {
    pub name: String,
    pub ty: String,
    /// `required`, `optional` (`x: Str?`) or `default`, for one with a default of its own.
    pub given: &'static str,
    /// `None` where the page writes nothing of it.
    pub text: Option<String>,
    /// Its place in the signature, which the usage follows.
    place: usize,
}

/// The page of a function of the project, as `zeff help` prints it.
pub fn project_page(function: &zeff_ir::Function) -> String {
    OwnPage::of(function).text()
}

impl OwnPage {
    /// Read from the `///` lines of a function and its signature.
    pub fn of(function: &zeff_ir::Function) -> OwnPage {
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
        let argument = |place: usize, text: Option<String>| {
            let p = &function.params[place];
            OwnArgument {
                name: p.name.clone(),
                ty: p.ty.to_string(),
                given: match (&p.default, p.optional) {
                    (Some(_), _) => "default",
                    (None, true) => "optional",
                    (None, false) => "required",
                },
                text,
                place,
            }
        };
        let mut page = OwnPage {
            name: function.name.clone(),
            module: function.module.clone(),
            file: function.file.clone(),
            summary: doc.first().cloned().unwrap_or_default(),
            description: Vec::new(),
            arguments: Vec::new(),
            returns: function.returns.to_string(),
            value: String::new(),
            details: Vec::new(),
            references: Vec::new(),
            see_also: Vec::new(),
            examples: Vec::new(),
        };
        let mut description: Vec<&str> = Vec::new();
        for line in doc.iter().skip(1) {
            // A statement follows the statement or the caption before it, or begins an example.
            if let Some(rest) = line.strip_prefix('>') {
                if page.examples.last().is_none_or(|e| !e.output.is_empty()) {
                    page.examples.push(Example::default());
                }
                if let Some(example) = page.examples.last_mut() {
                    example.code.push(rest.trim_start().to_string());
                }
                continue;
            }
            // An `example:` line is the caption of the example that follows, shown as the
            // comment a built-in page shows.
            if let Some(("example", text)) = is_key(line) {
                page.examples.push(Example {
                    caption: Some(text.to_string()),
                    ..Example::default()
                });
                continue;
            }
            if let Some(example) = page.examples.last_mut() {
                example.output.push(line.clone());
                continue;
            }
            match is_key(line) {
                Some(("returns", text)) => page.value = text.to_string(),
                Some(("details", text)) => page.details.push(text.to_string()),
                Some(("reference" | "references", text)) => page.references.push(text.to_string()),
                Some(("see also", text)) => {
                    page.see_also = text
                        .split(',')
                        .map(|name| name.trim().to_string())
                        .filter(|name| !name.is_empty())
                        .collect();
                }
                Some((key, text)) if function.params.iter().any(|p| p.name == key) => {
                    let place = function.params.iter().position(|p| p.name == key);
                    page.arguments
                        .extend(place.map(|place| argument(place, Some(text.to_string()))));
                }
                _ => description.push(line.trim()),
            }
        }
        page.description = description
            .join("\n")
            .split("\n\n")
            .map(|paragraph| paragraph.trim().to_string())
            .filter(|paragraph| !paragraph.is_empty())
            .collect();
        for place in 0..function.params.len() {
            if page.arguments.iter().all(|a| a.place != place) {
                page.arguments.push(argument(place, None));
            }
        }
        // The blank lines after the last example are the file's, and print nothing.
        if let Some(example) = page.examples.last_mut() {
            while example
                .output
                .last()
                .is_some_and(|line| line.trim().is_empty())
            {
                example.output.pop();
            }
        }
        page
    }

    /// `half(x: Float, by: Float = …)`, from the signature.
    pub fn usage(&self) -> String {
        let mut arguments: Vec<&OwnArgument> = Vec::new();
        for argument in &self.arguments {
            if arguments.iter().all(|a| a.place != argument.place) {
                arguments.push(argument);
            }
        }
        arguments.sort_by_key(|a| a.place);
        let arguments: Vec<String> = arguments
            .iter()
            .map(|a| match a.given {
                "default" => format!("{}: {} = …", a.name, a.ty),
                "optional" => format!("{}: {}?", a.name, a.ty),
                _ => format!("{}: {}", a.name, a.ty),
            })
            .collect();
        format!("{}({})", self.name, arguments.join(", "))
    }

    /// The page as `zeff help` prints it.
    pub fn text(&self) -> String {
        let left = format!("{}: {}", self.name, self.summary);
        let right = format!("{}, a function of this project", self.file);
        let gap = zeff_core::display::PAGE_WIDTH
            .saturating_sub(left.chars().count() + right.chars().count())
            .max(2);
        let mut out = format!("{left}{}{right}\n", " ".repeat(gap));
        let mut section = |title: &str, lines: &[String]| {
            if !lines.is_empty() {
                out.push_str(&format!("\n{title}\n"));
                for line in lines {
                    if !line.is_empty() {
                        out.push_str(&format!("    {line}"));
                    }
                    out.push('\n');
                }
            }
        };
        section("USAGE", &[self.usage()]);
        // Its paragraphs, with an empty line between two.
        let description: Vec<String> = self
            .description
            .join("\n\n")
            .lines()
            .map(str::to_string)
            .collect();
        section("DESCRIPTION", &description);
        let written: Vec<(&str, &str)> = self
            .arguments
            .iter()
            .filter_map(|a| Some((a.name.as_str(), a.text.as_deref()?)))
            .collect();
        let width = written
            .iter()
            .map(|(name, _)| name.chars().count())
            .max()
            .unwrap_or(0);
        let arguments: Vec<String> = written
            .iter()
            .map(|(name, text)| format!("{name:<width$}    {text}"))
            .collect();
        section("ARGUMENTS", &arguments);
        section(
            "VALUE",
            &[if self.value.is_empty() {
                self.returns.clone()
            } else {
                format!("{}: {}", self.returns, self.value)
            }],
        );
        section("DETAILS", &self.details);
        section("REFERENCES", &self.references);
        if !self.see_also.is_empty() {
            section("SEE ALSO", &[self.see_also.join(", ")]);
        }
        let mut examples: Vec<String> = Vec::new();
        for example in &self.examples {
            examples.extend(example.caption.iter().map(|text| format!("// {text}")));
            examples.extend(example.code.iter().map(|line| format!("> {line}")));
            examples.extend(example.output.iter().cloned());
        }
        section("EXAMPLES", &examples);
        // One line break ends the page, whatever its last part is.
        format!("{}\n", out.trim_end())
    }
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
    Some(find_own(fs, project, registry, name)?.text(registry))
}

/// What `zeff help <name>` finds among the functions of the project's modules: see
/// [`project_help`].
pub fn find_own(
    fs: &dyn crate::fs::FileSystem,
    project: &crate::project::Project,
    registry: &Registry,
    name: &str,
) -> Option<Found<'static>> {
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
    let pages = own_pages(&checked.program.functions, name);
    (!pages.is_empty()).then_some(Found::Project(pages))
}

/// The page of the project's function `name`, or `module::name`, among `functions`: those of
/// its modules, private helpers under their own names too, and those of the script; `None`
/// where there is none.
pub fn own_page(functions: &[zeff_ir::Function], name: &str) -> Option<String> {
    let pages: Vec<String> = own_pages(functions, name)
        .iter()
        .map(OwnPage::text)
        .collect();
    (!pages.is_empty()).then(|| pages.join("\n"))
}

fn own_pages(functions: &[zeff_ir::Function], name: &str) -> Vec<OwnPage> {
    let (module, function) = match name.split_once("::") {
        Some((m, f)) => (Some(m), f),
        None => (None, name),
    };
    functions
        .iter()
        .filter(|f| f.name == function)
        .filter(|f| module.is_none_or(|m| f.module.as_deref() == Some(m)))
        .map(OwnPage::of)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A build that keeps the catalogue's long columns apart says when a later function
    /// arrives from its start, and what it will do once its help file is given (release
    /// 0.12.0, step 3c).
    #[test]
    fn a_later_function_is_named_with_its_release_before_its_description_is_there() {
        let catalogue = zeff_registry::Catalogue::compiled().expect("the catalogue reads");
        let row = catalogue
            .rows()
            .iter()
            .find(|row| row.name == "did" && !row.is_option())
            .expect("`did` is in the catalogue");
        assert_eq!(
            arrives_text(row, false, None),
            format!(
                "`did` arrives with release {}, in the `{}` package. What it will do is in the help file of this build, which the engine has not been given yet.",
                row.release, row.package
            )
        );
        assert_eq!(
            arrives_text(row, true, None),
            format!(
                "Another `did`, of the `{}` package, arrives with release {}. {LATER_APART}",
                row.package, row.release
            )
        );
        // With its description the line is what it was, and that is the line of a build
        // that has the catalogue whole.
        assert_eq!(
            arrives_text(row, false, Some(&row.description)),
            format!(
                "`did` arrives with release {}, in the `{}` package: {}",
                row.release, row.package, row.description
            )
        );
        assert_eq!(
            arrives(&catalogue, row, false).text,
            arrives_text(row, false, Some(&row.description))
        );
        let roadmap = catalogue
            .rows()
            .iter()
            .find(|row| row.status == "roadmap")
            .expect("the catalogue has rows after 1.0");
        assert!(
            arrives_text(roadmap, false, None)
                .contains(" arrives with a release after 1.0, in the `")
        );
    }
}
