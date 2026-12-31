//! Engine kernel: the function registry (Engine and Project Specification, section 8.1, rule 1,
//! and section 9.1).
//!
//! Every built-in function is registered by its package with its signature, the diagnostics it can
//! raise and the text of its help page. The registry is assembled from these when the engine
//! starts, and a function whose page is incomplete is refused, so the engine does not start with
//! it: that is the build check of section 9.1 (and `cargo test` runs the same check). `zeff help`,
//! the checker and the editor all read the registry.

pub mod apart;
pub mod catalogue;
pub mod dataset;
pub mod help;
pub mod references;
pub mod render;
pub mod shared;
pub mod source;
pub mod spec;

pub use catalogue::{Catalogue, CatalogueError, CatalogueRow};
pub use dataset::{
    DatasetDoc, DatasetSpec, FormatRow, RegisteredDataset, check_dataset_help, parse_dataset_help,
    render_dataset_page,
};
pub use help::{
    Block, Example, HelpDoc, HelpError, check_contract, check_help, parse_help, parse_kept,
};

/// What gives the text of a page by the words asked for, or says why there is none.
pub type PageText = fn(&str) -> Result<String, String>;

static PAGE_TEXT: std::sync::OnceLock<PageText> = std::sync::OnceLock::new();

/// Give the function `zeff help` reads its pages by, once, when the engine has built its
/// registry: `help`, of a package that cannot see the pages of the packages above it, reads
/// them by it ([`page_text`]). A second giving changes nothing.
pub fn set_page_text(text: PageText) {
    let _ = PAGE_TEXT.set(text);
}

/// The text `zeff help <name>` prints, or why nothing has the name; an error as well before
/// the engine has built its registry.
pub fn page_text(name: &str) -> Result<String, String> {
    match PAGE_TEXT.get() {
        Some(text) => text(name),
        None => Err("the engine has not read its help pages".to_string()),
    }
}

/// The names a release before 1.0 took out of the language, or that the catalogue named and a
/// decision renamed before they shipped (`logistic`, `probit` and `roc`, open decision #112),
/// each with the call that takes its place: a script that still uses one is refused with this line (Z0103), and `zeff help` gives
/// it too, so that a breaking change of a minor release (Engine and Project Specification,
/// section 14) always says what to write instead.
pub const REPLACED: &[(&str, &str)] = &[
    (
        "days_between",
        "`days_between(start, end)` is `time_between(start, end)` since release 0.8.0",
    ),
    (
        "months_between",
        "`months_between(start, end)` is `time_between(start, end, unit: month)` since release 0.8.0",
    ),
    (
        "add_days",
        "`add_days(d, n)` is `add_time(d, n)` since release 0.8.0",
    ),
    (
        "add_months",
        "`add_months(d, n)` is `add_time(d, n, unit: month)` since release 0.8.0",
    ),
    (
        "running_sum",
        "`running_sum(x)` is `running(x, stat: sum)` since release 0.8.0",
    ),
    (
        "running_product",
        "`running_product(x)` is `running(x, stat: product)` since release 0.8.0",
    ),
    (
        "row_mean",
        "`row_mean(vars)` is `row(vars, stat: mean)` since release 0.8.0. `min_valid:` is as it was",
    ),
    (
        "row_sum",
        "`row_sum(vars)` is `row(vars, stat: sum)` since release 0.8.0",
    ),
    (
        "fill_forward",
        "`fill_forward(x)` is `fill_missing(x, method: forward)` since release 0.8.0",
    ),
    (
        "logistic",
        "a logistic regression is `data.glm(y ~ x, family: binomial)` since release 0.9.0",
    ),
    (
        "probit",
        "a probit regression is `data.glm(y ~ x, family: binomial, link: probit)` since release 0.9.0",
    ),
    (
        "roc",
        "`fit.roc()` is `fit.curve(type: roc)` since release 0.9.0",
    ),
    (
        "quantile_group",
        "`quantile_group(x, n: 4)` is `bin(x, n: 4)` since release 0.8.0, and `to(bin(x, n: 4), Int)` gives the group as a number",
    ),
];

/// What to write in the place of a name a release took out, if `name` is one.
pub fn replaced(name: &str) -> Option<&'static str> {
    REPLACED
        .iter()
        .find(|(old, _)| *old == name)
        .map(|(_, rewrite)| *rewrite)
}

/// Whether a release, `0.8.0`, is 0.8.0 or later.
fn from_0_8_0(release: &str) -> bool {
    let mut parts = release.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
    let (major, minor) = (parts.next().unwrap_or(0), parts.next().unwrap_or(0));
    (major, minor) >= (0, 8)
}
pub use render::{PAGE_WIDTH, REST_APART, TEXT_WIDTH, render_kept, render_page, render_page_with};
pub use shared::{SHARED, SharedArgument, shared_argument};
pub use source::{ZeffSource, doc_examples, page_markdown};
pub use spec::{
    AccuracyRecord, DiagnosticDecl, FunctionSpec, ParamSpec, RESULT_KINDS, Rest, is_result_type,
    receiver_types, receivers_overlap,
};

/// A function that passed every check, with its parsed page and its catalogue row.
#[derive(Debug, Clone)]
pub struct Registered {
    pub spec: FunctionSpec,
    /// The parsed page. In a build that keeps its pages apart (`apart`), what it has of the
    /// page: the title, the Summary, the Arguments and the References.
    pub doc: HelpDoc,
    pub row: CatalogueRow,
    /// For a page this build keeps apart, its mark and the whole page once a help file gave it.
    pub apart: Option<Apart>,
}

/// The whole page of a function whose page the build keeps apart (open decision #384, point 2).
#[derive(Debug, Clone)]
pub struct Apart {
    /// The mark of the page this engine was built with (`apart::mark`).
    pub mark: u128,
    arrived: std::sync::OnceLock<HelpDoc>,
}

impl Registered {
    /// The whole page: the page itself, or for a page kept apart the one a help file gave, and
    /// `None` until one has.
    pub fn whole(&self) -> Option<&HelpDoc> {
        match &self.apart {
            None => Some(&self.doc),
            Some(apart) => apart.arrived.get(),
        }
    }

    /// The page `zeff help` prints.
    pub fn page(&self) -> String {
        match self.whole() {
            Some(doc) => render_page(&self.spec, doc, &self.row),
            None => render_kept(&self.spec, &self.doc, &self.row),
        }
    }
}

/// Why the registry could not be built; each is a build failure.
#[derive(Debug, Clone, PartialEq)]
pub enum RegistryError {
    Catalogue(CatalogueError),
    /// A registered function with no row in the catalogue.
    NotInCatalogue {
        package: String,
        name: String,
    },
    /// A function registered twice by one package.
    Duplicate {
        package: String,
        name: String,
    },
    /// A parameter that the catalogue's usage does not list.
    NotInCatalogueUsage {
        package: String,
        name: String,
        parameter: String,
    },
    /// Two homes of one name whose receiver types overlap (section 8.1, rule 6): the same type,
    /// or `Result` and one of its kinds, so that the checker could not choose between them.
    OverlappingHomes {
        name: String,
        first: (String, String),
        second: (String, String),
    },
    /// Problems with the help page.
    Help {
        package: String,
        name: String,
        errors: Vec<HelpError>,
    },
    /// Problems with a dataset's page.
    DatasetHelp {
        name: String,
        errors: Vec<HelpError>,
    },
    /// Problems with the file of a built-in written in Zeff: its layout, its body under one of
    /// its forms, or a call upwards in tier; each rendered as the message it would show.
    ZeffBody {
        package: String,
        name: String,
        problems: Vec<String>,
    },
}

impl std::fmt::Display for RegistryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RegistryError::Catalogue(e) => write!(f, "{e}"),
            RegistryError::NotInCatalogue { package, name } => {
                write!(f, "{package}::{name} has no row in zeff_functions.csv")
            }
            RegistryError::Duplicate { package, name } => {
                write!(f, "{package}::{name} is registered twice")
            }
            RegistryError::NotInCatalogueUsage {
                package,
                name,
                parameter,
            } => {
                write!(
                    f,
                    "{package}::{name} has a parameter `{parameter}` that the catalogue's usage does not list"
                )
            }
            RegistryError::OverlappingHomes {
                name,
                first,
                second,
            } => {
                write!(
                    f,
                    "`{name}` has two homes whose receiver types overlap: {}::{name} on {} and {}::{name} on {} (one home per name per type, section 8.1, rule 6)",
                    first.0, first.1, second.0, second.1
                )
            }
            RegistryError::Help {
                package,
                name,
                errors,
            } => {
                write!(f, "the help page of {package}::{name} is incomplete:")?;
                for e in errors {
                    write!(f, "\n  {e}")?;
                }
                Ok(())
            }
            RegistryError::DatasetHelp { name, errors } => {
                write!(f, "the page of the dataset `{name}` is incomplete:")?;
                for e in errors {
                    write!(f, "\n  {e}")?;
                }
                Ok(())
            }
            RegistryError::ZeffBody {
                package,
                name,
                problems,
            } => {
                write!(f, "the Zeff source of {package}::{name} does not build:")?;
                for p in problems {
                    write!(f, "\n  {}", p.trim_end().replace('\n', "\n  "))?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for RegistryError {}

/// The References part of a page of a package of this engine, resolved against the entries
/// of the package (section 9.1; open decision #135): `lines` become the lines the reader
/// sees, each written from its entry, and `cited` what each line is. A reference written out
/// as free text, or a key the file does not have, is a fault of the page. A package that is
/// not one of the engine's own, a fixture of a test, keeps its lines as written.
fn resolved(
    package: &str,
    lines: &mut Vec<String>,
    cited: &mut Vec<references::Reference>,
) -> Vec<HelpError> {
    let Some(works) = references::works_of(package) else {
        return Vec::new();
    };
    let works = match works {
        Ok(works) => works,
        Err(problems) => {
            return problems
                .iter()
                .map(|p| HelpError::ReferencesFile(p.clone()))
                .collect();
        }
    };
    match references::resolve(lines, works) {
        Ok((found, shown)) => {
            *cited = found;
            *lines = shown;
            Vec::new()
        }
        Err(errors) => errors.into_iter().map(HelpError::Reference).collect(),
    }
}

/// The one function of a registry that R or Stata calls `name`, with where the name is from
/// (open decision #213): the catalogue's column of equivalents read by
/// [`Catalogue::foreign_names`], kept to the functions the registry has, and answered only
/// where they are exactly one. A name that is itself a function of the registry is not
/// foreign and has no answer, and neither has a name that Zeff itself once had (`probit`,
/// `roc`), which is answered with the call that took its place.
pub fn foreign_answer(registry: &Registry, name: &str) -> Option<(&'static str, String)> {
    // A name a release of Zeff took out has its own answer, the call that replaced it.
    // Nor is a name of Zeff's own catalogue foreign, shipped or still to come: a function of
    // a later release is answered with when it arrives.
    if !registry.named(name).is_empty()
        || replaced(name).is_some()
        || registry.catalogue().has_name(name)
    {
        return None;
    }
    let mut found: Vec<(&'static str, &str)> = Vec::new();
    for (from, foreign, row) in registry.catalogue().foreign_names() {
        if foreign == name
            && registry.function(&row.package, &row.name).is_some()
            && !found.iter().any(|(_, function)| *function == row.name)
        {
            found.push((from, row.name.as_str()));
        }
    }
    match found.as_slice() {
        [(from, function)] => Some((from, function.to_string())),
        _ => None,
    }
}

/// Every name [`foreign_answer`] answers, with its answer: for a test that reads them all.
pub fn foreign_answers(registry: &Registry) -> Vec<(&'static str, String, String)> {
    let mut names: Vec<String> = registry
        .catalogue()
        .foreign_names()
        .into_iter()
        .map(|(_, name, _)| name)
        .collect();
    names.sort();
    names.dedup();
    names
        .into_iter()
        .filter_map(|name| {
            foreign_answer(registry, &name).map(|(from, function)| (from, name, function))
        })
        .collect()
}

/// The functions of this engine.
#[derive(Debug, Clone)]
pub struct Registry {
    functions: Vec<Registered>,
    datasets: Vec<RegisteredDataset>,
    catalogue: Catalogue,
}

impl Registry {
    /// Build the registry against the catalogue compiled into the engine.
    pub fn build(specs: Vec<FunctionSpec>) -> Result<Registry, Vec<RegistryError>> {
        let catalogue = Catalogue::compiled().map_err(|e| vec![RegistryError::Catalogue(e)])?;
        Registry::build_with(specs, catalogue)
    }

    /// Build the registry against a given catalogue, checking every page; all problems are
    /// returned together.
    pub fn build_with(
        specs: Vec<FunctionSpec>,
        catalogue: Catalogue,
    ) -> Result<Registry, Vec<RegistryError>> {
        let mut errors = Vec::new();
        let mut functions: Vec<Registered> = Vec::new();
        let known = |name: &str| -> bool {
            let first = name.split_whitespace().next().unwrap_or(name);
            match first.strip_suffix(':') {
                Some(shared) => shared_argument(shared).is_some(),
                None => catalogue.has_name(first),
            }
        };
        for spec in specs {
            let (package, name) = (spec.package.to_string(), spec.name.to_string());
            // A package has one function of a name, or several that are methods of types
            // apart (section 8.1, rule 6): `histogram` of a frame and `histogram` of a plot.
            if functions.iter().any(|f| {
                f.spec.package == spec.package
                    && f.spec.name == spec.name
                    && match (f.spec.receiver(), spec.receiver()) {
                        (Some(a), Some(b)) => receivers_overlap(a.ty, b.ty),
                        _ => true,
                    }
            }) {
                errors.push(RegistryError::Duplicate { package, name });
                continue;
            }
            let receiver = spec.receiver().map(|r| r.name);
            let Some(row) = catalogue
                .find_for(spec.package, spec.name, receiver)
                .cloned()
            else {
                errors.push(RegistryError::NotInCatalogue { package, name });
                continue;
            };
            // The catalogue's usage names a function's own parameters; it does not repeat the
            // shared arguments of section 6, and writes a formula as `y ~ x`, so those are not checked.
            // A build that keeps of a usage only its beginning has nothing to hold the
            // parameters to; the native build of the same sources held them.
            let listed = row.usage_parameters();
            for param in &spec.params {
                let exempt = catalogue.is_kept() || param.is_shared() || param.ty == "Formula";
                if !exempt && !listed.iter().any(|p| p == param.name) {
                    errors.push(RegistryError::NotInCatalogueUsage {
                        package: package.clone(),
                        name: name.clone(),
                        parameter: param.name.to_string(),
                    });
                }
            }
            // A build that keeps its pages apart gives what it kept of the page, which is read
            // as far as it goes. The whole page was checked by the native build of the same
            // sources, which is the one that runs the contract and its tests.
            let kept = apart::read_kept(spec.help);
            let parsed = match kept {
                Some(kept) => parse_kept(kept.text),
                None => parse_help(spec.help),
            };
            let mut doc = match parsed {
                Ok(doc) => doc,
                Err(found) => {
                    errors.push(RegistryError::Help {
                        package,
                        name,
                        errors: found,
                    });
                    continue;
                }
            };
            let found = resolved(&package, &mut doc.references, &mut doc.cited);
            if !found.is_empty() {
                errors.push(RegistryError::Help {
                    package,
                    name,
                    errors: found,
                });
                continue;
            }
            let mut found = match kept {
                Some(_) => Vec::new(),
                None => check_help(&spec, &doc, &row, &known),
            };
            // The contract of 0.8.0 (section 9.1), in full for every page: the pages written
            // before that release were revised by 0.10.0, and the list that named those still
            // to be revised went with the last of them (release 0.10.0, step 43a).
            if kept.is_none() && !(row.status == "planned" && !from_0_8_0(&row.release)) {
                // A function planned for a release before 0.8.0 and not implemented is a fixture
                // of the tests (the engine ships every planned function of a past release); it
                // is held to the contract as it stood before 0.8.0.
                found.extend(check_contract(&spec, &doc, &row, &known));
            }
            if !found.is_empty() {
                errors.push(RegistryError::Help {
                    package,
                    name,
                    errors: found,
                });
                continue;
            }
            functions.push(Registered {
                spec,
                doc,
                row,
                apart: kept.map(|kept| Apart {
                    mark: kept.mark,
                    arrived: std::sync::OnceLock::new(),
                }),
            });
        }
        // One home per name per type (section 8.1, rule 6): two methods of one name whose
        // receiver types overlap would leave the checker no way to choose between them.
        for (i, f) in functions.iter().enumerate() {
            let Some(a) = f.spec.receiver() else {
                continue;
            };
            for g in &functions[i + 1..] {
                let Some(b) = g.spec.receiver() else {
                    continue;
                };
                if g.spec.name == f.spec.name && receivers_overlap(a.ty, b.ty) {
                    errors.push(RegistryError::OverlappingHomes {
                        name: f.spec.name.to_string(),
                        first: (f.spec.package.to_string(), a.ty.to_string()),
                        second: (g.spec.package.to_string(), b.ty.to_string()),
                    });
                }
            }
        }
        if errors.is_empty() {
            Ok(Registry {
                functions,
                datasets: Vec::new(),
                catalogue,
            })
        } else {
            Err(errors)
        }
    }

    /// Add the shipped datasets, checking every page (section 8.5: a dataset without a complete
    /// page does not ship); all problems are returned together.
    pub fn with_datasets(
        mut self,
        specs: Vec<DatasetSpec>,
    ) -> Result<Registry, Vec<RegistryError>> {
        let mut errors = Vec::new();
        let names: Vec<&str> = specs.iter().map(|s| s.name).collect();
        let known = |name: &str| -> bool {
            let first = name.split_whitespace().next().unwrap_or(name);
            self.catalogue.has_name(first) || names.contains(&first)
        };
        let mut datasets = Vec::new();
        for spec in specs {
            let name = spec.name.to_string();
            let mut doc = match parse_dataset_help(spec.help) {
                Ok(doc) => doc,
                Err(found) => {
                    errors.push(RegistryError::DatasetHelp {
                        name,
                        errors: found,
                    });
                    continue;
                }
            };
            let found = resolved("datasets", &mut doc.references, &mut doc.cited);
            if !found.is_empty() {
                errors.push(RegistryError::DatasetHelp {
                    name,
                    errors: found,
                });
                continue;
            }
            let found = check_dataset_help(&spec, &doc, &known);
            if !found.is_empty() {
                errors.push(RegistryError::DatasetHelp {
                    name,
                    errors: found,
                });
                continue;
            }
            datasets.push(RegisteredDataset { spec, doc });
        }
        if errors.is_empty() {
            self.datasets = datasets;
            Ok(self)
        } else {
            Err(errors)
        }
    }

    /// Replace the diagnostics a function declares: a function written in Zeff declares none of
    /// its own, and the engine generates them from the functions its body calls once the body is
    /// checked (section 9.1, "Warnings and notes").
    pub fn declare_diagnostics(
        &mut self,
        package: &str,
        name: &str,
        diagnostics: Vec<DiagnosticDecl>,
    ) {
        if let Some(f) = self
            .functions
            .iter_mut()
            .find(|f| f.spec.package == package && f.spec.name == name)
        {
            f.spec.diagnostics = diagnostics;
        }
    }

    pub fn functions(&self) -> &[Registered] {
        &self.functions
    }

    /// The shipped datasets, in the order the package gives them.
    pub fn datasets(&self) -> &[RegisteredDataset] {
        &self.datasets
    }

    pub fn dataset(&self, name: &str) -> Option<&RegisteredDataset> {
        self.datasets.iter().find(|d| d.spec.name == name)
    }

    pub fn catalogue(&self) -> &Catalogue {
        &self.catalogue
    }

    /// Every registered function of a name, across packages (one home per name per type).
    pub fn named(&self, name: &str) -> Vec<&Registered> {
        self.functions
            .iter()
            .filter(|f| f.spec.name == name)
            .collect()
    }

    /// The function of a package by its name: the first registered, where the package has
    /// two of the name ([`Registry::function_on`] tells them apart).
    pub fn function(&self, package: &str, name: &str) -> Option<&Registered> {
        self.functions
            .iter()
            .find(|f| f.spec.package == package && f.spec.name == name)
    }

    /// The function of a package by its name and the type it is a method of, as
    /// [`FunctionSpec::on`] gives it.
    pub fn function_on(&self, package: &str, name: &str, on: &str) -> Option<&Registered> {
        self.functions
            .iter()
            .find(|f| f.spec.package == package && f.spec.name == name && f.spec.on() == on)
    }

    /// The methods that apply to a value of the result type `ty` (section 9.1, "Value"): every
    /// registered method whose receiver is that type or `Result`, or is written with several
    /// types one of which is (`Table | Result`), grouped as the catalogue groups them, the groups
    /// and the names within each in catalogue order; `None` when `ty` is not a result type.
    pub fn result_methods(&self, ty: &str) -> Option<Vec<(String, Vec<String>)>> {
        if !is_result_type(ty) {
            return None;
        }
        let mut methods: Vec<&Registered> = self
            .functions
            .iter()
            .filter(|f| {
                f.spec
                    .receiver()
                    .is_some_and(|r| receiver_types(r.ty).any(|t| t == "Result" || t == ty))
            })
            .collect();
        methods.sort_by_key(|f| f.row.id);
        let mut groups: Vec<(String, Vec<String>)> = Vec::new();
        for f in methods {
            match groups.iter_mut().find(|(g, _)| *g == f.row.group) {
                Some((_, names)) => names.push(f.spec.name.to_string()),
                None => groups.push((f.row.group.clone(), vec![f.spec.name.to_string()])),
            }
        }
        Some(groups)
    }

    /// The page `zeff help` prints for `f`: its written parts and, for a function that returns a
    /// result type, the methods of that type under Value (section 9.1).
    pub fn page(&self, f: &Registered) -> String {
        let Some(doc) = f.whole() else {
            return render_kept(&f.spec, &f.doc, &f.row);
        };
        let methods = self.result_methods(f.spec.returns);
        render_page_with(&f.spec, doc, &f.row, methods.as_deref())
    }

    /// The pages this build keeps apart, each with its package, its name and the mark of the
    /// whole page, in the registry's order: none in a build that has its pages inside.
    pub fn pages_apart(&self) -> Vec<(&'static str, &'static str, u128)> {
        self.functions
            .iter()
            .filter_map(|f| {
                f.apart
                    .as_ref()
                    .map(|apart| (f.spec.package, f.spec.name, apart.mark))
            })
            .collect()
    }

    /// How many pages kept apart no help file has given yet.
    pub fn pages_waiting(&self) -> usize {
        self.functions
            .iter()
            .filter(|f| f.whole().is_none())
            .count()
    }

    /// Take a help file (`apart::write_file`): the whole pages of the functions whose pages
    /// this build keeps apart. The file is taken whole or not at all. It is refused unless
    /// every page of it is the page of a function of this engine, by its mark, and every such
    /// function has its page in it. The number of pages taken is returned. Given again, the
    /// same file changes nothing.
    pub fn supply_help(&self, file: &[u8]) -> Result<usize, apart::FileError> {
        use apart::FileError;
        let pages = apart::read_file(file)?;
        let waiting: Vec<(&Registered, &Apart)> = self
            .functions
            .iter()
            .filter_map(|f| f.apart.as_ref().map(|apart| (f, apart)))
            .collect();
        if waiting.is_empty() {
            return Err(FileError::PagesInside);
        }
        let marks: Vec<u128> = pages.iter().map(|page| apart::mark(page.text)).collect();
        for (page, mark) in pages.iter().zip(&marks) {
            let mut named = waiting
                .iter()
                .filter(|(f, _)| f.spec.package == page.package && f.spec.name == page.name)
                .peekable();
            if named.peek().is_none() {
                return Err(FileError::Unknown {
                    package: page.package.to_string(),
                    name: page.name.to_string(),
                });
            }
            if !named.any(|(_, apart)| apart.mark == *mark) {
                return Err(FileError::NotThisEngines {
                    package: page.package.to_string(),
                    name: page.name.to_string(),
                });
            }
        }
        let mut whole = Vec::with_capacity(waiting.len());
        for (f, apart) in &waiting {
            let found = pages.iter().zip(&marks).find(|(page, mark)| {
                page.package == f.spec.package && page.name == f.spec.name && **mark == apart.mark
            });
            let Some((page, _)) = found else {
                return Err(FileError::Missing {
                    package: f.spec.package.to_string(),
                    name: f.spec.name.to_string(),
                });
            };
            // The page has the mark of the one the native build checked, so it reads as that
            // one did. A page that does not is taken for a page of another build.
            let not_this = || FileError::NotThisEngines {
                package: f.spec.package.to_string(),
                name: f.spec.name.to_string(),
            };
            let mut doc = parse_help(page.text).map_err(|_| not_this())?;
            if !resolved(f.spec.package, &mut doc.references, &mut doc.cited).is_empty() {
                return Err(not_this());
            }
            whole.push(doc);
        }
        for ((_, apart), doc) in waiting.iter().zip(whole) {
            let _ = apart.arrived.set(doc);
        }
        Ok(waiting.len())
    }

    /// The page under a title that says more than the name: `histogram of a frame`, for a
    /// name two functions share (open decision #215). The rest of the page is the page.
    pub fn page_titled(&self, f: &Registered, title: &str) -> String {
        let page = self.page(f);
        let rest = page.split_once('\n').map_or("", |(_, rest)| rest);
        format!("{}\n{rest}", render::header_titled(title, &f.doc, &f.row))
    }

    /// What every page of the registry refers to, for [`references::set_pages`]: each
    /// function's page and each dataset's, with the words a dataset asks to be cited by
    /// (`Cite as "..."` in its Licence and citation part).
    pub fn reference_pages(&self) -> Vec<references::Page> {
        let mut pages: Vec<references::Page> = self
            .functions
            .iter()
            .map(|f| references::Page {
                package: f.spec.package.to_string(),
                name: f.spec.name.to_string(),
                dataset: false,
                cite_as: None,
                cited: f.doc.cited.clone(),
            })
            .collect();
        for dataset in &self.datasets {
            let said: String = dataset
                .doc
                .licence
                .iter()
                .map(|block| match block {
                    Block::Paragraph(text) => text.clone(),
                    _ => String::new(),
                })
                .collect::<Vec<_>>()
                .join(" ");
            let cite_as = said
                .split_once("Cite as \"")
                .and_then(|(_, rest)| rest.split_once('"'))
                .map(|(words, _)| words.to_string());
            pages.push(references::Page {
                package: "datasets".to_string(),
                name: dataset.spec.name.to_string(),
                dataset: true,
                cite_as,
                cited: dataset.doc.cited.clone(),
            });
        }
        pages
    }

    /// The packages with at least one registered function, in tier order then the order of
    /// section 8.2: what `zeff help` and the menus list (section 8.1, rule 7).
    pub fn packages_shipped(&self) -> Vec<&str> {
        let mut packages: Vec<(u8, u8, &str)> = self
            .functions
            .iter()
            .map(|f| (f.row.tier, f.row.tier_order, f.spec.package))
            .collect();
        packages.sort();
        packages.dedup();
        packages.into_iter().map(|(_, _, p)| p).collect()
    }
}
