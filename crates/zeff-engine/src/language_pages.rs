//! The pages of the language (open decision #211, item 8; release 0.10.0, step 44g): a short
//! page for each part of the language a script is written in, values and types, `if` and
//! `for`, functions, formulas and the rest, in the form of a method's page. Each has a line
//! saying what it is, a few sentences, one small example with the output the engine printed,
//! the rules worth knowing, how R and Stata write the same thing, and the functions it names.
//!
//! They are for a reader who wants `zeff help for` to find something: the functions have
//! pages, and until these the words of the language itself had none. The words of each page
//! are the engine's own, written from the Language Reference.
//!
//! The pages are Markdown files in `crates/zeff-engine/language_pages/`, compiled into the
//! engine ([`crate::language_page_list`]); `order.txt` there gives their order. `cargo test`
//! holds every page to its shape and every example to what the engine prints. They are
//! served as the methods are: `zeff help language` lists them, `zeff help language <name>`
//! opens one, `zeff help <word>` opens the page of a word of the language that no function
//! has, and an interface is given both as JSON.

use crate::language_page_list::{ORDER, PAGES};
use crate::methods::{counted, list, wrapped};
use zeff_diagnostics::json_string;
use zeff_registry::{Example, Registry};

/// One page of the language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguagePage {
    /// The name of its file without `.md`: what a link names it by.
    pub slug: String,
    pub name: String,
    /// One line saying what it is.
    pub summary: String,
    /// The paragraphs of "What it is".
    pub about: Vec<String>,
    /// The example: its statements and what the engine printed for them.
    pub example: Example,
    /// The rules worth knowing, one to a bullet.
    pub rules: Vec<String>,
    /// The rows of the table: Zeff, R, Stata.
    pub counterparts: Vec<[String; 3]>,
    /// The paragraph under the table, if any.
    pub counterparts_note: Vec<String>,
    /// The functions the page names, each with a help page of its own; where two functions
    /// share a name, the one meant is said by what it is called on, `append of a frame`.
    pub functions: Vec<String>,
    /// The words of the language the page is found by, as `for` and `in`.
    pub words: Vec<String>,
    /// Whether the engine has only what the list gives of the page, its name, summary,
    /// functions and words: a build that keeps its texts apart and has not been given its
    /// help file yet (`crate::texts_apart`). The other parts are then empty.
    pub waiting: bool,
}

/// What is wrong with the pages of the language; each fails `cargo test`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LanguageError {
    /// A line of `order.txt` that is not a file name, a bar and a name.
    OrderLine(String),
    /// A page `order.txt` does not list, or a line of it with no page.
    Unlisted(String),
    /// A page that has not the shape of a page of the language.
    Malformed { slug: String, problem: String },
    /// Two pages of one name, or two that claim one word.
    Twice(String),
    /// A page names a function the engine has not.
    NoSuchFunction { slug: String, function: String },
    /// A page names a name two functions share without saying which: its forms are listed.
    WhichFunction {
        slug: String,
        function: String,
        forms: Vec<String>,
    },
    /// A page claims a word that a function, a package or a dataset has, whose page
    /// `zeff help <word>` opens before it looks here.
    WordTaken { slug: String, word: String },
}

impl std::fmt::Display for LanguageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LanguageError::OrderLine(line) => write!(
                f,
                "language_pages/order.txt: `{line}` is not a file name, a bar and a name"
            ),
            LanguageError::Unlisted(slug) => write!(
                f,
                "the page of the language `{slug}` is not both a file and a line of language_pages/order.txt"
            ),
            LanguageError::Malformed { slug, problem } => {
                write!(
                    f,
                    "the page of the language `{slug}` is malformed: {problem}"
                )
            }
            LanguageError::Twice(name) => {
                write!(
                    f,
                    "two pages of the language are called, or found by, `{name}`"
                )
            }
            LanguageError::NoSuchFunction { slug, function } => write!(
                f,
                "the page of the language `{slug}` names `{function}`, which is no function of this engine"
            ),
            LanguageError::WhichFunction {
                slug,
                function,
                forms,
            } => write!(
                f,
                "the page of the language `{slug}` names `{function}`, a name {} functions share: write {}",
                forms.len(),
                forms
                    .iter()
                    .map(|form| format!("`{function} {form}`"))
                    .collect::<Vec<_>>()
                    .join(" or ")
            ),
            LanguageError::WordTaken { slug, word } => write!(
                f,
                "the page of the language `{slug}` claims the word `{word}`, which `zeff help {word}` already answers"
            ),
        }
    }
}

/// The parts of a page, in the order they are written; Functions and Words may be left out.
const PARTS: [&str; 7] = [
    "Summary",
    "What it is",
    "Example",
    "Rules worth knowing",
    "Coming from R or Stata",
    "Functions",
    "Words",
];

/// The parts of a page that a build for the browser keeps, as `zeff_registry::text_apart!`
/// takes them: what the list of pages gives of each, and what a page is found by.
pub const KEPT: &[&[u8]] = &[b"\n## Summary\n", b"\n## Functions\n", b"\n## Words\n"];

/// A page of which the engine has only what the list gives: `held` is the page's name, its
/// Summary, and the functions and words it is found by.
pub fn listed_alone(slug: &str, held: &str) -> Result<LanguagePage, LanguageError> {
    let malformed = |problem: &str| LanguageError::Malformed {
        slug: slug.to_string(),
        problem: problem.to_string(),
    };
    let name = crate::texts_apart::name_of(held)
        .ok_or_else(|| malformed("the first line must be `# ` and the page's name"))?;
    let summary = crate::texts_apart::paragraph_under(held, "Summary")
        .ok_or_else(|| malformed("the part `## Summary` is missing"))?;
    Ok(LanguagePage {
        slug: slug.to_string(),
        name: name.to_string(),
        summary,
        about: Vec::new(),
        example: Example {
            caption: None,
            code: Vec::new(),
            output: Vec::new(),
        },
        rules: Vec::new(),
        counterparts: Vec::new(),
        counterparts_note: Vec::new(),
        functions: crate::texts_apart::listed_under(held, "Functions"),
        words: crate::texts_apart::listed_under(held, "Words"),
        waiting: true,
    })
}

/// A page from its Markdown: `# Name`, then the parts of [`PARTS`] in that order, each under
/// `## `. The example is a run of `> ` statements followed by what they printed; the rules are
/// bullets, each starting `- `; the functions and the words are separated by commas.
pub fn parse(slug: &str, text: &str) -> Result<LanguagePage, LanguageError> {
    let malformed = |problem: String| LanguageError::Malformed {
        slug: slug.to_string(),
        problem,
    };
    let mut lines = text.lines();
    let name = lines
        .next()
        .and_then(|l| l.strip_prefix("# "))
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .ok_or_else(|| malformed("the first line must be `# ` and the page's name".to_string()))?
        .to_string();
    let mut parts: Vec<(String, Vec<String>)> = Vec::new();
    for line in lines {
        if let Some(heading) = line.strip_prefix("## ") {
            parts.push((heading.trim().to_string(), Vec::new()));
        } else if let Some((_, body)) = parts.last_mut() {
            body.push(line.to_string());
        } else if !line.trim().is_empty() {
            return Err(malformed(
                "text stands before the first part, `## Summary`".to_string(),
            ));
        }
    }
    let mut expected = PARTS.iter();
    for (heading, _) in &parts {
        if !expected.any(|part| part == heading) {
            return Err(malformed(format!(
                "`## {heading}` is not a part of a page of the language, or is out of order: the parts are {}",
                PARTS.join(", ")
            )));
        }
    }
    let part = |heading: &str| -> Option<&Vec<String>> {
        parts.iter().find(|(h, _)| h == heading).map(|(_, b)| b)
    };
    let needed = |heading: &str| -> Result<&Vec<String>, LanguageError> {
        part(heading).ok_or_else(|| malformed(format!("the part `## {heading}` is missing")))
    };
    let paragraphs = |body: &[String]| -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut current = String::new();
        for line in body {
            if line.trim().is_empty() {
                if !current.is_empty() {
                    out.push(std::mem::take(&mut current));
                }
            } else {
                if !current.is_empty() {
                    current.push(' ');
                }
                current.push_str(line.trim());
            }
        }
        if !current.is_empty() {
            out.push(current);
        }
        out
    };
    let summary = match paragraphs(needed("Summary")?).as_slice() {
        [line] if line.ends_with('.') && line.chars().count() <= 100 => line.clone(),
        _ => {
            return Err(malformed(
                "the summary is one sentence of at most 100 characters, with its full stop"
                    .to_string(),
            ));
        }
    };
    let about = paragraphs(needed("What it is")?);
    if about.is_empty() {
        return Err(malformed("`## What it is` has no sentence".to_string()));
    }
    let written = needed("Example")?;
    let code: Vec<String> = written
        .iter()
        .take_while(|l| l.starts_with("> "))
        .map(|l| l[2..].to_string())
        .collect();
    if code.is_empty() {
        return Err(malformed(
            "the example starts with its statements, each after `> `".to_string(),
        ));
    }
    let mut output: Vec<String> = written[code.len()..]
        .iter()
        .map(|l| l.trim_end().to_string())
        .collect();
    while output.last().is_some_and(|l| l.is_empty()) {
        output.pop();
    }
    if output.is_empty() || output.iter().any(|l| l.starts_with("> ")) {
        return Err(malformed(
            "a page has one example: its statements, then what they printed".to_string(),
        ));
    }
    // The rules: bullets, a line that does not start one continuing the bullet before it.
    let mut rules: Vec<String> = Vec::new();
    for line in needed("Rules worth knowing")?
        .iter()
        .filter(|l| !l.trim().is_empty())
    {
        match (line.strip_prefix("- "), rules.last_mut()) {
            (Some(rule), _) => rules.push(rule.trim().to_string()),
            (None, Some(last)) => {
                last.push(' ');
                last.push_str(line.trim());
            }
            (None, None) => {
                return Err(malformed(
                    "the rules are bullets, each starting `- `".to_string(),
                ));
            }
        }
    }
    if rules.is_empty() {
        return Err(malformed(
            "`## Rules worth knowing` has no rule".to_string(),
        ));
    }
    let mut counterparts = Vec::new();
    let mut rest: Vec<String> = Vec::new();
    for line in needed("Coming from R or Stata")? {
        if let Some(row) = line.trim().strip_prefix('|') {
            let cells: Vec<String> = row
                .trim_end()
                .trim_end_matches('|')
                .split('|')
                .map(|c| c.trim().to_string())
                .collect();
            match <[String; 3]>::try_from(cells) {
                Ok(row) if row.iter().all(|c| !c.is_empty()) && rest.is_empty() => {
                    counterparts.push(row);
                }
                _ => {
                    return Err(malformed(format!(
                        "`{}` is not a row of three cells, Zeff, R and Stata, above any sentence",
                        line.trim()
                    )));
                }
            }
        } else {
            rest.push(line.clone());
        }
    }
    if counterparts.is_empty() {
        return Err(malformed(
            "`## Coming from R or Stata` has no row".to_string(),
        ));
    }
    let named = |heading: &str| -> Vec<String> {
        part(heading)
            .map(|body| {
                body.iter()
                    .flat_map(|l| l.split(','))
                    .map(|w| w.trim().to_string())
                    .filter(|w| !w.is_empty())
                    .collect()
            })
            .unwrap_or_default()
    };
    let (functions, words) = (named("Functions"), named("Words"));
    Ok(LanguagePage {
        slug: slug.to_string(),
        name,
        summary,
        about,
        example: Example {
            caption: None,
            code,
            output,
        },
        rules,
        counterparts,
        counterparts_note: paragraphs(&rest),
        functions,
        words,
        waiting: false,
    })
}

/// Every page, in the order of `order.txt`, or everything that is wrong with them.
pub fn index() -> Result<Vec<LanguagePage>, Vec<LanguageError>> {
    let mut errors = Vec::new();
    let mut order: Vec<String> = Vec::new();
    for line in ORDER
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        match line.split_once('|') {
            Some((slug, name)) if !slug.trim().is_empty() && !name.trim().is_empty() => {
                order.push(slug.trim().to_string());
            }
            _ => errors.push(LanguageError::OrderLine(line.to_string())),
        }
    }
    let mut pages: Vec<LanguagePage> = Vec::new();
    for slug in &order {
        match PAGES.iter().find(|(s, _)| s == slug) {
            // The whole page, or what a build that keeps its texts apart has of it until
            // its help file is given.
            Some((_, text)) => match match crate::texts_apart::whole(text) {
                Some(whole) => parse(slug, whole),
                None => listed_alone(slug, crate::texts_apart::held(text)),
            } {
                Ok(page) => pages.push(page),
                Err(error) => errors.push(error),
            },
            None => errors.push(LanguageError::Unlisted(slug.clone())),
        }
    }
    for (slug, _) in PAGES {
        if !order.iter().any(|listed| listed == slug) {
            errors.push(LanguageError::Unlisted(slug.to_string()));
        }
    }
    // One page to a name, and one page to a word.
    for (at, page) in pages.iter().enumerate() {
        if pages[..at]
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case(&page.name))
        {
            errors.push(LanguageError::Twice(page.name.clone()));
        }
        for word in &page.words {
            if pages[..at].iter().any(|p| p.words.contains(word)) {
                errors.push(LanguageError::Twice(word.clone()));
            }
        }
    }
    if errors.is_empty() {
        Ok(pages)
    } else {
        Err(errors)
    }
}

/// A function as a page names it, `len` or `append of a frame`: the name, and what it is
/// called on where the page says.
pub(crate) fn name_and_on(named: &str) -> (&str, Option<&str>) {
    match named.split_once(" of ") {
        Some((name, _)) => (name.trim(), Some(named[name.len()..].trim())),
        None => (named.trim(), None),
    }
}

/// What the registry finds wrong with the pages: a function a page names that the engine has
/// not, and a word a page claims that a function, a package or a dataset already has.
pub fn check(pages: &[LanguagePage], registry: &Registry) -> Vec<LanguageError> {
    let mut errors = Vec::new();
    for page in pages {
        for named in &page.functions {
            let (function, on) = name_and_on(named);
            match crate::methods::functions_of(registry, function, on) {
                Ok(_) => {}
                Err(crate::methods::Unresolved::None(function)) => {
                    errors.push(LanguageError::NoSuchFunction {
                        slug: page.slug.clone(),
                        function,
                    });
                }
                Err(crate::methods::Unresolved::Which(function, forms)) => {
                    errors.push(LanguageError::WhichFunction {
                        slug: page.slug.clone(),
                        function,
                        forms,
                    });
                }
            }
        }
        for word in &page.words {
            let taken = registry
                .catalogue()
                .rows()
                .iter()
                .any(|row| row.name == *word || row.package == *word)
                || registry.dataset(word).is_some()
                || zeff_registry::replaced(word).is_some()
                || ["methods", "method", "language", "package"].contains(&word.as_str());
            if taken {
                errors.push(LanguageError::WordTaken {
                    slug: page.slug.clone(),
                    word: word.clone(),
                });
            }
        }
    }
    errors
}

/// The page of a name or of a file name, whatever the case of its letters; the backticks of a
/// name such as Names and `let` may be left out, since a shell would take them for its own.
pub fn find<'a>(pages: &'a [LanguagePage], asked: &str) -> Option<&'a LanguagePage> {
    let plain = |text: &str| text.trim().replace('`', "").to_ascii_lowercase();
    let asked = plain(asked);
    pages
        .iter()
        .find(|p| plain(&p.name) == asked || p.slug.eq_ignore_ascii_case(&asked))
}

/// The page that a word of the language is found by, as `for` or `let`: the word exactly.
pub fn of_word<'a>(pages: &'a [LanguagePage], word: &str) -> Option<&'a LanguagePage> {
    pages.iter().find(|p| p.words.iter().any(|w| w == word))
}

/// The list as `zeff help language` prints it: each page with its one line.
pub fn render_index(pages: &[LanguagePage]) -> String {
    let mut out = format!(
        "The language: Zeff {}, {}\n\n",
        crate::VERSION,
        counted(pages.len(), "page", "pages")
    );
    let widest = pages
        .iter()
        .map(|p| p.name.chars().count())
        .max()
        .unwrap_or(0);
    // The name, then its line beside it; a line that runs on continues under its first word.
    let indent = " ".repeat(4 + widest + 3);
    for page in pages {
        let gap = widest - page.name.chars().count();
        let summary = wrapped(&page.summary, &indent);
        out.push_str(&format!(
            "    {}{}   {}",
            page.name,
            " ".repeat(gap),
            &summary[indent.len()..]
        ));
    }
    out.push_str(
        "\n`zeff help language \"<name>\"` opens a page: its example and what the engine printed.\n",
    );
    out
}

/// A page as `zeff help language "<name>"` prints it: the shape of a help page.
pub fn render(page: &LanguagePage, registry: &Registry) -> String {
    let mut out = format!("{}: the language\n", page.name);
    out.push_str(&wrapped(&page.summary, "    "));
    if page.waiting {
        out.push_str("\nTHE REST OF THIS PAGE\n");
        out.push_str(&wrapped(zeff_registry::REST_APART, "    "));
        return out;
    }
    out.push_str("\nWHAT IT IS\n");
    for (at, paragraph) in page.about.iter().enumerate() {
        if at > 0 {
            out.push('\n');
        }
        out.push_str(&wrapped(paragraph, "    "));
    }
    out.push_str("\nEXAMPLE\n");
    for statement in &page.example.code {
        out.push_str(&format!("    > {statement}\n"));
    }
    for line in &page.example.output {
        if line.is_empty() {
            out.push('\n');
        } else {
            out.push_str(&format!("    {line}\n"));
        }
    }
    out.push_str("\nRULES WORTH KNOWING\n");
    for rule in &page.rules {
        // A bullet, its later lines under its first word.
        let text = wrapped(rule, "      ");
        out.push_str(&format!("    - {}", &text[6..]));
    }
    out.push_str("\nCOMING FROM R OR STATA\n");
    for (at, [zeff, r, stata]) in page.counterparts.iter().enumerate() {
        if at > 0 {
            out.push('\n');
        }
        out.push_str(&format!("    Zeff    {zeff}\n"));
        out.push_str(&format!("    R       {r}\n"));
        out.push_str(&format!("    Stata   {stata}\n"));
    }
    for paragraph in &page.counterparts_note {
        out.push('\n');
        out.push_str(&wrapped(paragraph, "    "));
    }
    if !page.functions.is_empty() {
        out.push_str("\nFUNCTIONS\n");
        for named in &page.functions {
            // Where two functions share the name, the one meant is said as its chooser says it.
            let name = match name_and_on(named) {
                (function, Some(on)) => format!("{function} {on}"),
                (function, None) => function.to_string(),
            };
            out.push_str(&wrapped(
                &format!("{name}: {}", summary_of(registry, named)),
                "    ",
            ));
        }
    }
    out
}

/// The line of a function's own page: of the one called on what the page says, where two
/// functions share the name.
fn summary_of(registry: &Registry, named: &str) -> String {
    let (function, on) = name_and_on(named);
    crate::methods::functions_of(registry, function, on)
        .ok()
        .and_then(|functions| functions.first().map(|f| f.doc.summary.clone()))
        .unwrap_or_default()
}

/// The list as one JSON record on a line, of type `language`: the engine's version and the
/// pages in their order, each by name, file name, one line and the words it is found by.
pub fn index_json(pages: &[LanguagePage]) -> String {
    let pages: Vec<String> = pages
        .iter()
        .map(|p| {
            format!(
                "{{\"name\": {}, \"slug\": {}, \"summary\": {}, \"words\": [{}]}}",
                json_string(&p.name),
                json_string(&p.slug),
                json_string(&p.summary),
                list(&p.words)
            )
        })
        .collect();
    format!(
        "{{\"type\": \"language\", \"version\": {}, \"pages\": [{}]}}",
        json_string(crate::VERSION),
        pages.join(", ")
    )
}

/// A page as one JSON record on a line: every part of it, the functions each with the line of
/// its own page, and `text`, the page as the command line prints it.
pub fn json(page: &LanguagePage, registry: &Registry) -> String {
    let functions: Vec<String> = page
        .functions
        .iter()
        .map(|named| {
            let (function, on) = name_and_on(named);
            format!(
                "{{\"name\": {}, \"on\": {}, \"summary\": {}}}",
                json_string(function),
                on.map_or("null".to_string(), json_string),
                json_string(&summary_of(registry, named))
            )
        })
        .collect();
    let counterparts: Vec<String> = page
        .counterparts
        .iter()
        .map(|[zeff, r, stata]| {
            format!(
                "{{\"zeff\": {}, \"r\": {}, \"stata\": {}}}",
                json_string(zeff),
                json_string(r),
                json_string(stata)
            )
        })
        .collect();
    // A page of which the engine has only what its index lists says so, in the words a
    // function's page says it with; a whole page has no such member, as before.
    let waiting = if page.waiting {
        format!(", \"waiting\": {}", json_string(zeff_registry::REST_APART))
    } else {
        String::new()
    };
    format!(
        "{{\"name\": {}, \"slug\": {}, \"summary\": {}, \"about\": [{}], \"example\": {{\"code\": [{}], \"output\": [{}]}}, \"rules\": [{}], \"counterparts\": [{}], \"counterparts_note\": [{}], \"functions\": [{}], \"words\": [{}], \"text\": {}{waiting}}}",
        json_string(&page.name),
        json_string(&page.slug),
        json_string(&page.summary),
        list(&page.about),
        list(&page.example.code),
        list(&page.example.output),
        list(&page.rules),
        counterparts.join(", "),
        list(&page.counterparts_note),
        functions.join(", "),
        list(&page.words),
        json_string(&render(page, registry))
    )
}
