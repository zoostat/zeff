//! `cite` (catalogue row 700; open decision #135; release 0.10.0, step 27): citation details
//! as a table of references. With nothing named, Zeff itself at the version of this engine; a
//! function's name, the works its help page refers to; a dataset's name, how its page asks
//! to be cited and its references; a fit, the works of exactly the method and the options
//! that fitted it, and Zeff. The table prints the references as text, as BibTeX or as RIS,
//! and keeps the works behind it, so that `export` writes a `.bib` or a `.ris` file from a
//! table printed in any of the three.
//!
//! The works are those of the packages' files of entries (`zeff_registry::references`), and
//! what each page refers to is what the engine's registry resolved when it was built.

use zeff_core::runtime::{Args, CallContext, Fail, fail};
use zeff_core::value::{Fit, Table, Value};
use zeff_diagnostics::{Diagnostic, count};
use zeff_registry::references::{Page, Reference, Work, pages, works_of};
use zeff_results::bibliography::{behind, file_text};

const WHAT: usize = 0;
const FORMAT: usize = 1;

/// The citation file of the project this engine is built from: its title, its authors, the
/// year of its release, its address and, once the archive is linked, its DOI.
const CITATION: &str = include_str!("../../../../CITATION.cff");

/// The value of a field of the citation file, `name: value` at the start of a line, without
/// its quotes.
fn cff(name: &str) -> Option<String> {
    CITATION.lines().find_map(|line| {
        let value = line.trim_start().strip_prefix(name)?.strip_prefix(':')?;
        Some(value.trim().trim_matches('"').to_string())
    })
}

/// Zeff as a work: its authors and title from the citation file, the version of this engine,
/// the year of the release the file names.
pub fn zeff_itself() -> Work {
    let mut authors = Vec::new();
    let mut family: Option<String> = None;
    for line in CITATION.lines() {
        let line = line.trim_start().trim_start_matches("- ");
        if let Some(name) = line.strip_prefix("family-names:") {
            family = Some(name.trim().trim_matches('"').to_string());
        } else if let (Some(given), Some(family)) =
            (line.strip_prefix("given-names:"), family.take())
        {
            let initials: Vec<String> = given
                .trim()
                .trim_matches('"')
                .split_whitespace()
                .filter_map(|word| word.chars().next())
                .map(|c| format!("{c}."))
                .collect();
            authors.push(format!("{family}, {}", initials.join(" ")));
        }
    }
    Work {
        key: "zeff".to_string(),
        authors,
        year: cff("date-released").map(|date| date.chars().take(4).collect()),
        title: cff("title").unwrap_or_else(|| "Zeff".to_string()),
        note: Some(format!("version {}", env!("CARGO_PKG_VERSION"))),
        url: cff("repository-code"),
        doi: cff("doi"),
        ..Work::default()
    }
}

/// A dataset as a work, in the words its page asks to be cited by; `None` for a page that
/// gives none.
pub fn dataset_itself(page: &Page) -> Option<Work> {
    page.cite_as.as_ref().map(|words| Work {
        key: page.name.clone(),
        title: words.clone(),
        note: Some("a dataset shipped with Zeff".to_string()),
        url: cff("repository-code"),
        ..Work::default()
    })
}

/// The printed form asked for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    Text,
    Bibtex,
    Ris,
}

/// A work with the place in it that a page gives, for the text form.
struct Cited {
    work: Work,
    locator: Option<String>,
}

/// The works a page's lines name, in the order written; a remark is no work.
fn works_of_page(page: &Page, keep: &dyn Fn(&[String]) -> bool) -> Vec<Cited> {
    let Some(Ok(works)) = works_of(&page.package) else {
        return Vec::new();
    };
    page.cited
        .iter()
        .filter_map(|line| match line {
            Reference::Work {
                key,
                locator,
                options,
            } if keep(options) => works.iter().find(|w| &w.key == key).map(|work| Cited {
                work: work.clone(),
                locator: locator.clone(),
            }),
            _ => None,
        })
        .collect()
}

/// Whether a fit used an option a page ties a work to: `se: robust`, `cluster`, `fe`,
/// `weights`, `link: probit`.
fn used(fit: &Fit, option: &str) -> bool {
    let (name, word) = match option.split_once(": ") {
        Some((name, word)) => (name, Some(word)),
        None => (option, None),
    };
    match (name, word) {
        ("se", Some(word)) => crate::report::se_label(&fit.se_kind) == word,
        ("cluster", None) => fit.se_kind.starts_with("clustered"),
        ("fe", None) => !fit.effects.is_empty(),
        ("weights", None) => fit.weights.is_some(),
        ("link", Some(word)) => fit.likelihood.as_ref().is_some_and(|l| l.link == word),
        ("family", Some(word)) => fit.likelihood.as_ref().is_some_and(|l| l.family == word),
        _ => false,
    }
}

/// `cite()`, `cite(name, format:)` and `fit.cite(format:)`.
pub fn cite(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    let form = match args.get(FORMAT) {
        Some(Value::Word(word)) if word == "bibtex" => Form::Bibtex,
        Some(Value::Word(word)) if word == "ris" => Form::Ris,
        _ => Form::Text,
    };
    let zeff = || Cited {
        work: zeff_itself(),
        locator: None,
    };
    // What is cited, and how the table is headed.
    let (of, mut cited, after): (String, Vec<Cited>, Vec<String>) = match args.get(WHAT) {
        None | Some(Value::Nothing) => {
            let work = zeff_itself();
            let who = work
                .authors
                .first()
                .and_then(|a| a.split(',').next())
                .unwrap_or("Zeff")
                .to_string();
            let sentence = format!(
                "In a paper: \"The analysis was run with Zeff {} ({who}{}).\"",
                env!("CARGO_PKG_VERSION"),
                work.year
                    .as_ref()
                    .map_or(String::new(), |y| format!(", {y}"))
            );
            ("Zeff".to_string(), vec![zeff()], vec![sentence])
        }
        Some(Value::Fit(fit)) => {
            let page = pages().iter().find(|p| !p.dataset && p.name == fit.method);
            let mut cited = page.map_or(Vec::new(), |page| {
                works_of_page(page, &|options: &[String]| {
                    options.is_empty() || options.iter().any(|o| used(fit, o))
                })
            });
            cited.push(zeff());
            (format!("the fit, by `{}`", fit.method), cited, Vec::new())
        }
        // The result of a test: the works of the page of the function that made it, those
        // its options are tied to left out, since a test's result does not keep its options.
        Some(Value::TestResult(result)) => {
            let page = pages()
                .iter()
                .find(|p| !p.dataset && p.name == result.method);
            let mut cited = page.map_or(Vec::new(), |page| {
                works_of_page(page, &|options: &[String]| options.is_empty())
            });
            cited.push(zeff());
            (
                format!("the result, by `{}`", result.method),
                cited,
                Vec::new(),
            )
        }
        Some(Value::Var(name) | Value::Str(name)) => {
            // A function first, then a dataset; every function of the name, so that a name
            // with two homes gives the works of both.
            let found: Vec<&Page> = {
                let functions: Vec<&Page> = pages()
                    .iter()
                    .filter(|p| !p.dataset && &p.name == name)
                    .collect();
                if functions.is_empty() {
                    pages()
                        .iter()
                        .filter(|p| p.dataset && &p.name == name)
                        .collect()
                } else {
                    functions
                }
            };
            if found.is_empty() {
                return Err(fail(
                    Diagnostic::error(
                        "Z0101",
                        format!("no function and no dataset is called `{name}`"),
                    )
                    .in_file(ctx.script)
                    .primary(ctx.span_of(WHAT), "nothing of this name to cite")
                    .help("name a function, as `cite(t_test)`, or a dataset, as `cite(wages)`. `cite()` is Zeff itself, and `fit.cite()` the methods a fit used"),
                ));
            }
            let mut cited = Vec::new();
            for page in &found {
                cited.extend(dataset_itself(page).map(|work| Cited {
                    work,
                    locator: None,
                }));
                cited.extend(works_of_page(page, &|_| true));
            }
            let what = if found[0].dataset {
                format!("the dataset `{name}`")
            } else {
                format!("`{name}`")
            };
            if cited.is_empty() {
                ctx.messages.push(Diagnostic::plain_note(format!(
                    "the page of `{name}` names no work: it rests on a definition, and `cite()` gives Zeff itself"
                )));
            }
            (what, cited, Vec::new())
        }
        Some(other) => {
            return Err(fail(
                Diagnostic::error(
                    "Z0401",
                    format!(
                        "`cite` takes the name of a function or a dataset, or a fit, but this is {}",
                        other.type_word()
                    ),
                )
                .in_file(ctx.script)
                .primary(ctx.span_of(WHAT), "nothing to cite")
                .help("write `cite(t_test)` for a function, `cite(wages)` for a dataset, `fit.cite()` for a fitted model, or `cite()` for Zeff itself"),
            ));
        }
    };
    // One work once: the first place given for it is kept.
    let mut seen: Vec<String> = Vec::new();
    cited.retain(|c| {
        let new = !seen.contains(&c.work.key);
        if new {
            seen.push(c.work.key.clone());
        }
        new
    });
    let works: Vec<Work> = cited.iter().map(|c| c.work.clone()).collect();
    let lines: Vec<String> = match form {
        Form::Text => cited
            .iter()
            .map(|c| c.work.line(c.locator.as_deref()))
            .collect(),
        Form::Bibtex | Form::Ris => file_text(&works, form == Form::Bibtex)
            .lines()
            .map(str::to_string)
            .collect(),
    };
    let n = works.len();
    let title = format!(
        "references of {of}: {} {}{}",
        count(n as u64),
        if n == 1 { "work" } else { "works" },
        match form {
            Form::Text => "",
            Form::Bibtex => ", BibTeX",
            Form::Ris => ", RIS",
        }
    );
    Ok(Value::Table(Table {
        title,
        before: lines,
        columns: Vec::new(),
        rows: Vec::new(),
        after,
        more: Vec::new(),
        rules: Vec::new(),
        behind: behind(&works),
    }))
}
