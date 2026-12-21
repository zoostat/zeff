//! The bibliography of a project (Engine and Project Specification, section 2.1; open
//! decision #135; release 0.11.0, step 35): what `zeff cite` writes. Read from the record of
//! the latest whole run of each script: Zeff itself at the version that ran it, the works the
//! page of every function called refers to, those tied to an option only where a call used
//! the option, and every dataset the scripts name, as its page asks to be cited.
//!
//! The calls of a record are those of the checked script and of the project's functions it
//! reaches, so a call in a branch that was not taken is cited too, as `zeff audit` counts it.

use crate::fs::FileSystem;
use crate::project::{Project, script_files};
use crate::replication::{self, Recorded};
use crate::run_record;
use std::collections::{BTreeMap, BTreeSet};
use zeff_diagnostics::count;
use zeff_ir::walk::{Found, walk};
use zeff_ir::{ExprKind, Program};
use zeff_publish::cite::{dataset_itself, zeff_itself};
use zeff_registry::references::{Page, Reference, Work, works_of};
use zeff_registry::{FunctionSpec, Registry};
use zeff_results::bibliography::file_text;

/// What the calls of a run rest on that their names and the names of their options do not
/// say: the dataset a call names, and the options a page ties a work to, with their words.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cites {
    pub package: String,
    pub function: String,
    /// For `dataset`, the dataset named; `None` for any other function.
    pub dataset: Option<String>,
    /// The options used, as the function's page writes them: `fe`, `se: robust`.
    pub options: Vec<String>,
}

/// Whether a call used `option`, as a page ties a work to it: `cluster`, written at the call;
/// `se: robust`, the word written, or the default where none is. An option whose word only
/// the run knows is taken as used, which errs on the side of saying so.
fn used(call: &zeff_ir::Call, spec: &FunctionSpec, option: &str) -> bool {
    let (name, word) = match option.split_once(": ") {
        Some((name, word)) => (name, Some(word)),
        None => (option, None),
    };
    let given = |name: &str| {
        let at = spec.params.iter().position(|param| param.name == name)?;
        call.args.get(at)?.as_ref()
    };
    let default = |name: &str| {
        spec.params
            .iter()
            .find(|param| param.name == name)
            .and_then(|param| param.default)
    };
    let Some(word) = word else {
        return given(name).is_some();
    };
    // `reg` takes robust standard errors by itself with sampling weights, the default kind.
    if spec.package == "regress"
        && spec.name == "reg"
        && name == "se"
        && given("se").is_none()
        && given("weights").is_some()
        && given("cluster").is_none()
    {
        let sampling = match given("weight_type").map(|expr| &expr.kind) {
            None => true,
            Some(ExprKind::Word(kind)) => kind == "sampling",
            Some(_) => true,
        };
        return sampling && word == "robust";
    }
    match given(name).map(|expr| &expr.kind) {
        Some(ExprKind::Word(written)) => written == word,
        Some(_) => true,
        None => default(name) == Some(word),
    }
}

/// The [`Cites`] of a script and of the project's functions it reaches, in the order of the
/// packages and the names; a function whose calls used no option a work is tied to is left
/// out, since the calls of the record name it.
pub fn cites_of(program: &Program, script: &str, registry: &Registry) -> Vec<Cites> {
    let mut options: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    let mut datasets: BTreeSet<String> = BTreeSet::new();
    let mut tell = |what: Found<'_>| {
        let Found::Expr(expr) = what else {
            return;
        };
        let ExprKind::Call(call) = &expr.kind else {
            return;
        };
        if call.package == "datasets" && call.name == "dataset" {
            // A dataset is named by its name alone: the language refuses a value there.
            if let Some(Some(name)) = call.args.first()
                && let ExprKind::Var(name) | ExprKind::Str(name) = &name.kind
            {
                datasets.insert(name.clone());
            }
            return;
        }
        for known in registry.named(&call.name) {
            if known.spec.package != call.package || known.spec.params.len() != call.args.len() {
                continue;
            }
            for line in &known.doc.cited {
                let Reference::Work { options: tied, .. } = line else {
                    continue;
                };
                for option in tied.iter().filter(|o| used(call, &known.spec, o)) {
                    options
                        .entry((call.package.clone(), call.name.clone()))
                        .or_default()
                        .insert(option.clone());
                }
            }
        }
    };
    walk(program, script, true, &mut tell);
    let files: BTreeSet<&str> = program
        .functions
        .iter()
        .map(|function| function.file.as_str())
        .filter(|file| *file != script)
        .collect();
    for file in files {
        walk(program, file, false, &mut tell);
    }
    let mut found: Vec<Cites> = options
        .into_iter()
        .map(|((package, function), options)| Cites {
            package,
            function,
            dataset: None,
            options: options.into_iter().collect(),
        })
        .chain(datasets.into_iter().map(|dataset| Cites {
            package: "datasets".to_string(),
            function: "dataset".to_string(),
            dataset: Some(dataset),
            options: Vec::new(),
        }))
        .collect();
    found.sort();
    found
}

/// A work of the bibliography, and what of the project rests on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub work: Work,
    /// Each function in a few words, with the option and the place in the work:
    /// `` `reg` with `fe` ``; empty for Zeff itself and for a dataset's own entry.
    pub used_by: Vec<String>,
}

/// The bibliography of a project, or of one of its scripts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bibliography {
    /// The scripts whose runs it is read from, each with the run's name.
    pub scripts: Vec<(String, String)>,
    /// The script asked for; `None` for the whole project.
    pub of: Option<String>,
    /// In the order of a reference list: by the authors, then the year; a work without
    /// authors by its title.
    pub entries: Vec<Entry>,
    /// What the reader should know: a script left out, one changed since its run, a run of
    /// another engine, one that stopped at an error.
    pub notes: Vec<String>,
}

/// How a bibliography is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Text,
    Bibtex,
    Ris,
}

impl Form {
    /// The form a file's extension names; `None` for any other than `.bib` and `.ris`.
    pub fn of_file(name: &str) -> Option<Form> {
        let name = name.to_ascii_lowercase();
        if name.ends_with(".bib") {
            Some(Form::Bibtex)
        } else if name.ends_with(".ris") {
            Some(Form::Ris)
        } else {
            None
        }
    }

    /// The word of `--format`.
    pub fn word(self) -> &'static str {
        match self {
            Form::Text => "text",
            Form::Bibtex => "bibtex",
            Form::Ris => "ris",
        }
    }
}

/// The entries gathered so far, a work once under its key.
#[derive(Default)]
struct Gathered(Vec<Entry>);

impl Gathered {
    fn add(&mut self, work: Work, used_by: Option<String>) {
        let at = match self.0.iter().position(|entry| entry.work.key == work.key) {
            Some(at) => at,
            None => {
                self.0.push(Entry {
                    work,
                    used_by: Vec::new(),
                });
                self.0.len() - 1
            }
        };
        if let Some(by) = used_by
            && !self.0[at].used_by.contains(&by)
        {
            self.0[at].used_by.push(by);
        }
    }

    /// The works a page refers to, those tied to options only where one is among `options`.
    fn page(&mut self, page: &Page, options: &BTreeSet<&str>) {
        let Some(Ok(works)) = works_of(&page.package) else {
            return;
        };
        for line in &page.cited {
            let Reference::Work {
                key,
                locator,
                options: tied,
            } = line
            else {
                continue;
            };
            let with: Vec<String> = tied
                .iter()
                .filter(|option| options.contains(option.as_str()))
                .map(|option| format!("`{option}`"))
                .collect();
            if !tied.is_empty() && with.is_empty() {
                continue;
            }
            let Some(work) = works.iter().find(|work| work.key == *key) else {
                continue;
            };
            let mut by = if page.dataset {
                format!("the dataset `{}`", page.name)
            } else {
                format!("`{}`", page.name)
            };
            if !with.is_empty() {
                by.push_str(&format!(" with {}", with.join(" and ")));
            }
            // The place alone: what a page adds after a semicolon is its own remark.
            if let Some(locator) = locator.as_ref().and_then(|l| l.split("; ").next()) {
                by.push_str(&format!(" ({locator})"));
            }
            self.add(work.clone(), Some(by));
        }
    }
}

/// Zeff at the version of a run: this engine's own reference, or for a run of another
/// version the same without the year, which this engine does not know.
fn zeff_at(version: &str) -> Work {
    let own = zeff_itself();
    if version == crate::VERSION {
        return own;
    }
    Work {
        key: format!(
            "zeff_{}",
            version.replace(|c: char| !c.is_ascii_alphanumeric(), "_")
        ),
        year: None,
        note: Some(format!("version {version}")),
        ..own
    }
}

/// The bibliography of the project, from the latest whole run of each script of `scripts/`,
/// or of the one script `only` names; or why there is none.
pub fn bibliography(
    fs: &dyn FileSystem,
    project: &Project,
    registry: &Registry,
    only: Option<&str>,
) -> Result<Bibliography, String> {
    let scripts = match only {
        Some(script) => vec![script.to_string()],
        None => script_files(fs, project, &["scripts"]).unwrap_or_default(),
    };
    let recorded = replication::latest(fs, &project.root, &scripts);
    if recorded.is_empty() {
        return Err(match only {
            Some(script) => format!(
                "`{script}` has no recorded run, and a bibliography is read from one. Run it with `zeff run {script}`, then cite"
            ),
            None => "no script of the project has a recorded run, and a bibliography is read from the runs. Run each script with `zeff run`, then cite".to_string(),
        });
    }
    let mut notes = Vec::new();
    for script in &scripts {
        if !recorded.iter().any(|kept| kept.script == *script) {
            notes.push(format!(
                "`{script}` has no recorded run, so what it uses is not here: `zeff run {script}` records one"
            ));
        }
    }
    let pages = registry.reference_pages();
    let mut gathered = Gathered::default();
    for Recorded { script, record, .. } in &recorded {
        match fs.read(&project.root.join(script)) {
            Ok(bytes) if run_record::hash_of(&bytes) == record.script_hash => {}
            Ok(_) => notes.push(format!(
                "`{script}` has changed since its latest run, and this is what the run used: run it again to cite the script as it stands"
            )),
            Err(_) => notes.push(format!(
                "`{script}` is no longer in the project, and this is what its latest run used"
            )),
        }
        if record.engine.version != crate::VERSION {
            notes.push(format!(
                "the latest run of `{script}` was made by Zeff {}, which is cited, and this is Zeff {}",
                record.engine.version,
                crate::VERSION
            ));
        }
        if record.exit_code != 0 {
            notes.push(format!(
                "the latest run of `{script}` did not reach its end, and this is what the whole script uses"
            ));
        }
        gathered.add(zeff_at(&record.engine.version), None);
        for call in &record.calls {
            // An option tied to a work whatever its word is known from the call itself, so
            // a record made before `cites` was kept gives those too.
            let mut options: BTreeSet<&str> = call.options.iter().map(String::as_str).collect();
            for cites in &record.cites {
                if cites.function == call.function && cites.package == call.package {
                    options.extend(cites.options.iter().map(String::as_str));
                }
            }
            for page in pages.iter().filter(|page| {
                !page.dataset && page.name == call.function && page.package == call.package
            }) {
                gathered.page(page, &options);
            }
        }
        for name in record.cites.iter().filter_map(|c| c.dataset.as_ref()) {
            for page in pages
                .iter()
                .filter(|page| page.dataset && page.name == *name)
            {
                if let Some(work) = dataset_itself(page) {
                    gathered.add(work, None);
                }
                gathered.page(page, &BTreeSet::new());
            }
        }
    }
    let mut entries = gathered.0;
    entries.sort_by_cached_key(|entry| entry.work.line(None).to_lowercase());
    Ok(Bibliography {
        scripts: recorded
            .into_iter()
            .map(|kept| (kept.script, kept.run))
            .collect(),
        of: only.map(str::to_string),
        entries,
        notes,
    })
}

impl Bibliography {
    /// How many works: `1 work`, `12 works`.
    pub fn works(&self) -> String {
        match self.entries.len() {
            1 => "1 work".to_string(),
            n => format!("{} works", count(n as u64)),
        }
    }

    /// The bibliography in a form: a reference list, each work with what rests on it under
    /// it, or the text of a BibTeX or a RIS file.
    pub fn text(&self, form: Form) -> String {
        if form != Form::Text {
            let works: Vec<Work> = self.entries.iter().map(|e| e.work.clone()).collect();
            return file_text(&works, form == Form::Bibtex);
        }
        let mut said = match &self.of {
            Some(script) => format!("references of `{script}`: {}\n", self.works()),
            None => format!("references of the project: {}\n", self.works()),
        };
        for (script, run) in &self.scripts {
            said.push_str(&format!("  from {script}, run {run}\n"));
        }
        said.push('\n');
        for entry in &self.entries {
            said.push_str(&entry.work.line(None));
            said.push('\n');
            if !entry.used_by.is_empty() {
                said.push_str(&format!("  for {}\n", entry.used_by.join(", ")));
            }
        }
        said
    }
}
