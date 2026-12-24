//! The references of the help pages as structured entries (Engine and Project Specification,
//! section 9.1; open decision #135; release 0.10.0, step 26). Each package keeps one file,
//! `references.txt`, of the works its pages refer to: authors, year, title, and where the work
//! appeared. A page's References part names a work by its key, with the place in it the page
//! rests on, and the line the reader sees is written from the entry, so a work is spelt one way
//! on every page and `cite` can give it in the form a bibliography wants.
//!
//! The file of a package:
//!
//! ```text
//! # a comment
//! [welch1947]
//! authors: Welch, B. L.
//! year: 1947
//! title: The generalization of "Student's" problem when several different population variances are involved
//! journal: Biometrika
//! volume: 34
//! pages: 28–35
//! ```
//!
//! Several authors are separated by `; `, each as `Family, I. I.`, the family name and the
//! initials as the work prints them; an organisation, or a name the work gives alone such as
//! the pen name `Student`, is written in braces, `{R Core Team}`, and printed without them; a
//! list that goes on is closed by `others` (open decision #418, A3; release 0.11.0, step 64e).
//! The same holds for `editors` and `book_editors`. The
//! fields are `authors`, `editors`, `year`, `title`, `edition`, `book` and `book_editors` (a
//! chapter of an edited book), `journal`, `volume`, `issue`, `pages`, `publisher`, `address`,
//! `note`, `url` and `doi`; only `title` is required.
//!
//! A line of a page's References part is one of:
//!
//! ```text
//! welch1947
//! abramowitz1964, chapter 6
//! mackinnon1985 | se: robust, se: hc2
//! note: The help page of each family for its formula and reference.
//! ```
//!
//! a key; a key with the place in the work, which is the page's own text; either with the
//! options of the function that rest on the work, after ` | `, which `cite` reads for a fit;
//! or a remark, which is printed as it is written and may not itself be a reference.

use std::sync::OnceLock;

/// A work a page refers to.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Work {
    pub key: String,
    pub authors: Vec<String>,
    pub editors: Vec<String>,
    pub year: Option<String>,
    pub title: String,
    pub edition: Option<String>,
    pub book: Option<String>,
    pub book_editors: Vec<String>,
    pub journal: Option<String>,
    pub volume: Option<String>,
    pub issue: Option<String>,
    pub pages: Option<String>,
    pub publisher: Option<String>,
    pub address: Option<String>,
    pub note: Option<String>,
    pub url: Option<String>,
    pub doi: Option<String>,
}

/// Names joined as a sentence has them: `A`, `A and B`, `A, B and C`.
fn joined(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

impl Work {
    /// The line a help page prints for the work, with the place in it where one is given:
    /// `Welch, B. L. (1947), The generalization of ..., Biometrika 34, 28–35.`
    pub fn line(&self, locator: Option<&str>) -> String {
        let mut parts: Vec<String> = Vec::new();
        let year = |head: String| match &self.year {
            Some(year) => format!("{head} ({year})"),
            None => head,
        };
        if !self.authors.is_empty() {
            parts.push(year(joined(&self.authors)));
        } else if !self.editors.is_empty() {
            let word = if self.editors.len() == 1 {
                "editor"
            } else {
                "editors"
            };
            parts.push(year(format!("{} ({word})", joined(&self.editors))));
        }
        parts.push(self.title.clone());
        parts.extend(self.edition.clone());
        if let Some(book) = &self.book {
            parts.push(if self.book_editors.is_empty() {
                format!("in {book}")
            } else {
                format!("in {} (eds.), {book}", joined(&self.book_editors))
            });
        }
        if let Some(journal) = &self.journal {
            let mut text = journal.clone();
            if let Some(volume) = &self.volume {
                text.push(' ');
                text.push_str(volume);
                if let Some(issue) = &self.issue {
                    text.push_str(&format!("({issue})"));
                }
            }
            parts.push(text);
            parts.extend(self.pages.clone());
        }
        for field in [&self.publisher, &self.address] {
            parts.extend(field.clone());
        }
        // The pages of a chapter stand after the book and its publisher.
        if self.journal.is_none() {
            parts.extend(self.pages.clone());
        }
        for field in [&self.note, &self.url] {
            parts.extend(field.clone());
        }
        parts.extend(locator.map(str::to_string));
        format!("{}.", parts.join(", "))
    }
}

/// A name of a file as it is printed: `Family, I. I.` as written, an organisation written in
/// braces without them, and `others`; `None` for a name without initials.
fn whole_name(name: &str) -> Option<String> {
    if name == "others" {
        return Some(name.to_string());
    }
    if let Some(body) = name.strip_prefix('{').and_then(|n| n.strip_suffix('}')) {
        let plain = !body.is_empty() && !body.contains(['{', '}', ';']);
        return plain.then(|| body.to_string());
    }
    let (family, initials) = name.split_once(", ")?;
    let initial = |part: &str| {
        // `B.`, `Ch.`, or a hyphened pair, `J.-P.`
        part.split('-').all(|piece| {
            let letters = piece.strip_suffix('.').unwrap_or("");
            let count = letters.chars().count();
            (1..=2).contains(&count)
                && letters.chars().next().is_some_and(char::is_uppercase)
                && letters.chars().all(char::is_alphabetic)
        })
    };
    let good = !family.is_empty()
        && !family.contains(['{', '}', ','])
        && !initials.is_empty()
        && initials.split(' ').all(initial);
    good.then(|| name.to_string())
}

/// Whether a text is a key: lower-case letters, digits and `_`, beginning with a letter.
fn is_key(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_lowercase())
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// The works of a package's file, in the order written; every problem of the file, each with
/// its line.
pub fn parse_works(text: &str) -> Result<Vec<Work>, Vec<String>> {
    let mut works: Vec<Work> = Vec::new();
    let mut problems = Vec::new();
    for (at, line) in text.lines().enumerate() {
        let line = line.trim();
        let n = at + 1;
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(key) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            if !is_key(key) {
                problems.push(format!(
                    "line {n}: `{key}` is not a key (lower-case letters, digits and `_`)"
                ));
            }
            if works.iter().any(|w| w.key == key) {
                problems.push(format!("line {n}: the key `{key}` is written twice"));
            }
            works.push(Work {
                key: key.to_string(),
                ..Work::default()
            });
            continue;
        }
        let Some((field, value)) = line.split_once(": ") else {
            problems.push(format!("line {n}: neither `[key]` nor `field: value`"));
            continue;
        };
        let Some(work) = works.last_mut() else {
            problems.push(format!("line {n}: a field before the first `[key]`"));
            continue;
        };
        let value = value.trim().to_string();
        let mut names = || {
            let mut kept = Vec::new();
            for name in value.split("; ") {
                match whole_name(name) {
                    Some(name) => kept.push(name),
                    None => problems.push(format!(
                        "line {n}: `{name}` has no initials: write `Family, I. I.` as the work prints the name, or `{{{name}}}` for an organisation"
                    )),
                }
            }
            kept
        };
        let slot = match field {
            "authors" => {
                work.authors = names();
                continue;
            }
            "editors" => {
                work.editors = names();
                continue;
            }
            "book_editors" => {
                work.book_editors = names();
                continue;
            }
            "title" => {
                work.title = value;
                continue;
            }
            "year" => &mut work.year,
            "edition" => &mut work.edition,
            "book" => &mut work.book,
            "journal" => &mut work.journal,
            "volume" => &mut work.volume,
            "issue" => &mut work.issue,
            "pages" => &mut work.pages,
            "publisher" => &mut work.publisher,
            "address" => &mut work.address,
            "note" => &mut work.note,
            "url" => &mut work.url,
            "doi" => &mut work.doi,
            other => {
                problems.push(format!("line {n}: `{other}` is not a field of an entry"));
                continue;
            }
        };
        if slot.is_some() {
            problems.push(format!(
                "line {n}: `{field}` is given twice for `{}`",
                work.key
            ));
        }
        *slot = Some(value);
    }
    for work in &works {
        if work.title.is_empty() {
            problems.push(format!("`{}` has no title", work.key));
        }
        if work.journal.is_none() && (work.volume.is_some() || work.issue.is_some()) {
            problems.push(format!(
                "`{}` has a volume or an issue and no journal",
                work.key
            ));
        }
    }
    if problems.is_empty() {
        Ok(works)
    } else {
        Err(problems)
    }
}

/// A line of a page's References part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reference {
    /// A work of the package's file, by its key.
    Work {
        key: String,
        /// The place in the work the page rests on: `chapter 6`.
        locator: Option<String>,
        /// The options of the function that rest on the work, as the page writes them:
        /// `se: robust`, `cluster`.
        options: Vec<String>,
    },
    /// A remark, printed as written.
    Note(String),
}

/// Why a line of a References part is not taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReferenceError {
    /// A line that is neither a key nor a remark: a reference written out as free text.
    FreeText(String),
    /// A key the package's file does not have.
    UnknownKey(String),
    /// A remark that is itself a reference: it holds a year in brackets.
    NoteIsAReference(String),
}

impl std::fmt::Display for ReferenceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReferenceError::FreeText(line) => write!(
                f,
                "a reference is written out as free text: `{line}`; give the key of its entry in the package's references.txt, `key` or `key, chapter 6`, or begin a remark with `note: `"
            ),
            ReferenceError::UnknownKey(key) => write!(
                f,
                "the reference `{key}` is not in the package's references.txt"
            ),
            ReferenceError::NoteIsAReference(line) => write!(
                f,
                "a remark under References reads as a reference, with a year in brackets: `{line}`; enter the work in the package's references.txt and give its key"
            ),
        }
    }
}

/// Whether a text holds a year in brackets, `(1947)` or `(1994a)`: the mark of a reference.
fn has_year_in_brackets(text: &str) -> bool {
    let bytes = text.as_bytes();
    (0..bytes.len()).any(|i| {
        bytes[i] == b'('
            && bytes.len() > i + 5
            && bytes[i + 1..i + 5].iter().all(u8::is_ascii_digit)
            && (bytes[i + 5] == b')'
                || (bytes[i + 5].is_ascii_lowercase() && bytes.get(i + 6) == Some(&b')')))
    })
}

/// A line of a References part, read.
pub fn parse_reference(line: &str) -> Result<Reference, ReferenceError> {
    let line = line.trim();
    if let Some(note) = line.strip_prefix("note: ") {
        return if has_year_in_brackets(note) {
            Err(ReferenceError::NoteIsAReference(note.to_string()))
        } else {
            Ok(Reference::Note(note.trim().to_string()))
        };
    }
    let (cited, options) = match line.split_once(" | ") {
        Some((cited, options)) => (
            cited.trim(),
            options
                .split(", ")
                .map(|o| o.trim().to_string())
                .filter(|o| !o.is_empty())
                .collect(),
        ),
        None => (line, Vec::new()),
    };
    let (key, locator) = match cited.split_once(", ") {
        Some((key, locator)) => (key, Some(locator.trim().to_string())),
        None => (cited, None),
    };
    if !is_key(key) {
        return Err(ReferenceError::FreeText(line.to_string()));
    }
    Ok(Reference::Work {
        key: key.to_string(),
        locator,
        options,
    })
}

/// The lines of a References part resolved against the works of a package: what each line
/// is, and the line the reader sees for it.
pub fn resolve(
    lines: &[String],
    works: &[Work],
) -> Result<(Vec<Reference>, Vec<String>), Vec<ReferenceError>> {
    let mut cited = Vec::new();
    let mut shown = Vec::new();
    let mut errors = Vec::new();
    for line in lines {
        match parse_reference(line) {
            Ok(Reference::Note(text)) => {
                shown.push(text.clone());
                cited.push(Reference::Note(text));
            }
            Ok(Reference::Work {
                key,
                locator,
                options,
            }) => match works.iter().find(|w| w.key == key) {
                Some(work) => {
                    shown.push(work.line(locator.as_deref()));
                    cited.push(Reference::Work {
                        key,
                        locator,
                        options,
                    });
                }
                None => errors.push(ReferenceError::UnknownKey(key)),
            },
            Err(error) => errors.push(error),
        }
    }
    if errors.is_empty() {
        Ok((cited, shown))
    } else {
        Err(errors)
    }
}

/// The files of the packages of this engine, each compiled in beside the catalogue: the
/// package's name and the text of its `references.txt`.
pub const FILES: [(&str, &str); 14] = [
    (
        "core",
        include_str!("../../../packages/tier0/core/references.txt"),
    ),
    (
        "time",
        include_str!("../../../packages/tier1/time/references.txt"),
    ),
    (
        "text",
        include_str!("../../../packages/tier1/text/references.txt"),
    ),
    (
        "data",
        include_str!("../../../packages/tier1/data/references.txt"),
    ),
    (
        "dist",
        include_str!("../../../packages/tier1/dist/references.txt"),
    ),
    (
        "results",
        include_str!("../../../packages/tier1/results/references.txt"),
    ),
    (
        "stats",
        include_str!("../../../packages/tier1/stats/references.txt"),
    ),
    (
        "plot",
        include_str!("../../../packages/tier1/plot/references.txt"),
    ),
    (
        "datasets",
        include_str!("../../../packages/tier1/datasets/references.txt"),
    ),
    (
        "publish",
        include_str!("../../../packages/tier1/publish/references.txt"),
    ),
    (
        "regress",
        include_str!("../../../packages/tier2/regress/references.txt"),
    ),
    (
        "glm",
        include_str!("../../../packages/tier2/glm/references.txt"),
    ),
    (
        "measure",
        include_str!("../../../packages/tier2/measure/references.txt"),
    ),
    (
        "identify",
        include_str!("../../../packages/tier3/identify/references.txt"),
    ),
];

/// The works of a file, or the problems of the file.
pub type Read = Result<Vec<Work>, Vec<String>>;

/// The works of a package of this engine, read once; `None` for a package that is not one of
/// its own (a fixture of a test), whose pages keep their References part as written. The
/// problems of a file are those of [`parse_works`].
pub fn works_of(package: &str) -> Option<&'static Read> {
    static READ: OnceLock<Vec<(&'static str, Read)>> = OnceLock::new();
    READ.get_or_init(|| {
        FILES
            .iter()
            .map(|(package, text)| (*package, parse_works(text)))
            .collect()
    })
    .iter()
    .find(|(name, _)| *name == package)
    .map(|(_, works)| works)
}

/// The kind of a work, as a bibliography file names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Article,
    Proceedings,
    Chapter,
    Book,
    Other,
}

/// A text inside the braces of a BibTeX field: the characters TeX reads as commands are
/// escaped, and a dash between two numbers is the dash BibTeX writes for a range.
fn tex(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '&' | '%' | '$' | '#' | '_' => {
                out.push('\\');
                out.push(c);
            }
            '{' | '}' | '\\' => {}
            _ => out.push(c),
        }
    }
    out
}

/// Names as BibTeX joins them, `A and B and C`; a name of several words without a comma (an
/// organisation, or a family name with its particles) is kept whole in braces.
fn bibtex_names(names: &[String]) -> String {
    names
        .iter()
        .map(|name| {
            if name == "others" || name.contains(',') || !name.contains(' ') {
                tex(name)
            } else {
                format!("{{{}}}", tex(name))
            }
        })
        .collect::<Vec<_>>()
        .join(" and ")
}

impl Work {
    /// What kind of work the entry is, read from its fields.
    pub fn kind(&self) -> Kind {
        match (&self.journal, &self.book, &self.publisher) {
            (Some(journal), _, _) if journal.starts_with("Proceedings") => Kind::Proceedings,
            (Some(_), _, _) => Kind::Article,
            (None, Some(_), _) => Kind::Chapter,
            (None, None, Some(_)) => Kind::Book,
            (None, None, None) => Kind::Other,
        }
    }

    /// The entry as BibTeX reads it, for LaTeX and Typst.
    pub fn bibtex(&self) -> String {
        let kind = match self.kind() {
            Kind::Article => "article",
            Kind::Proceedings => "inproceedings",
            Kind::Chapter => "incollection",
            Kind::Book => "book",
            Kind::Other => "misc",
        };
        let mut fields: Vec<(&str, String)> = Vec::new();
        if !self.authors.is_empty() {
            fields.push(("author", bibtex_names(&self.authors)));
        }
        if !self.editors.is_empty() {
            fields.push(("editor", bibtex_names(&self.editors)));
        }
        fields.push(("title", format!("{{{}}}", tex(&self.title))));
        let plain = |text: &String| tex(text);
        match self.kind() {
            Kind::Proceedings => {
                fields.extend(self.journal.iter().map(|j| ("booktitle", plain(j))))
            }
            _ => fields.extend(self.journal.iter().map(|j| ("journal", plain(j)))),
        }
        if let Some(book) = &self.book {
            fields.push(("booktitle", tex(book)));
            if !self.book_editors.is_empty() {
                fields.push(("editor", bibtex_names(&self.book_editors)));
            }
        }
        for (name, field) in [
            ("year", &self.year),
            ("volume", &self.volume),
            ("number", &self.issue),
        ] {
            fields.extend(field.iter().map(|v| (name, plain(v))));
        }
        fields.extend(
            self.pages
                .iter()
                .map(|p| ("pages", tex(&p.replace('–', "--")))),
        );
        for (name, field) in [
            ("edition", &self.edition),
            ("publisher", &self.publisher),
            ("address", &self.address),
            ("note", &self.note),
        ] {
            fields.extend(field.iter().map(|v| (name, plain(v))));
        }
        // A DOI and an address of the web are written as they are: their characters are not
        // TeX's, and an underscore escaped in one is another DOI.
        fields.extend(self.doi.iter().map(|d| ("doi", d.clone())));
        fields.extend(self.url.iter().map(|u| ("url", u.clone())));
        let mut out = format!("@{kind}{{{},\n", self.key);
        for (name, value) in &fields {
            out.push_str(&format!("  {name} = {{{value}}},\n"));
        }
        out.push_str("}\n");
        out
    }

    /// The entry in the RIS form, which Zotero and EndNote read.
    pub fn ris(&self) -> String {
        let kind = match self.kind() {
            Kind::Article => "JOUR",
            Kind::Proceedings => "CONF",
            Kind::Chapter => "CHAP",
            Kind::Book => "BOOK",
            Kind::Other => "GEN",
        };
        let mut lines: Vec<(&str, String)> = vec![("TY", kind.to_string())];
        let people = |tag: &'static str, names: &[String]| -> Vec<(&'static str, String)> {
            names
                .iter()
                .filter(|n| *n != "others")
                .map(|n| (tag, n.clone()))
                .collect()
        };
        lines.extend(people("AU", &self.authors));
        lines.extend(people(
            if self.authors.is_empty() { "AU" } else { "A2" },
            &self.editors,
        ));
        lines.extend(self.year.iter().map(|y| ("PY", y.clone())));
        lines.push(("TI", self.title.clone()));
        lines.extend(self.journal.iter().map(|j| {
            (
                if self.kind() == Kind::Article {
                    "JO"
                } else {
                    "T2"
                },
                j.clone(),
            )
        }));
        lines.extend(self.book.iter().map(|b| ("T2", b.clone())));
        lines.extend(people("A2", &self.book_editors));
        lines.extend(self.volume.iter().map(|v| ("VL", v.clone())));
        lines.extend(self.issue.iter().map(|v| ("IS", v.clone())));
        if let Some(pages) = &self.pages {
            match pages.split_once('–') {
                Some((first, last)) => {
                    lines.push(("SP", first.to_string()));
                    lines.push(("EP", last.to_string()));
                }
                None => lines.push(("SP", pages.clone())),
            }
        }
        for (tag, field) in [
            ("ET", &self.edition),
            ("PB", &self.publisher),
            ("CY", &self.address),
            ("N1", &self.note),
            ("UR", &self.url),
            ("DO", &self.doi),
        ] {
            lines.extend(field.iter().map(|v| (tag, v.clone())));
        }
        lines.push(("ID", self.key.clone()));
        let mut out = String::new();
        for (tag, value) in &lines {
            out.push_str(&format!("{tag}  - {value}\n"));
        }
        out.push_str("ER  - \n");
        out
    }
}

/// What a page of the engine refers to, for `cite`: a function's page or a dataset's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub package: String,
    pub name: String,
    pub dataset: bool,
    /// The words a dataset's page asks to be cited by, where it gives them.
    pub cite_as: Option<String>,
    /// The lines of its References part.
    pub cited: Vec<Reference>,
}

static PAGES: OnceLock<Vec<Page>> = OnceLock::new();

/// The pages of the engine's registry, given once by the engine when it has built it, for the
/// functions that read them at run time (`cite`, in a package that cannot see the pages of
/// the packages above it). A second giving changes nothing.
pub fn set_pages(pages: Vec<Page>) {
    let _ = PAGES.set(pages);
}

/// The pages given by [`set_pages`]; none before the engine has built its registry.
pub fn pages() -> &'static [Page] {
    PAGES.get().map_or(&[], Vec::as_slice)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "# the works of a package\n[welch1947]\nauthors: Welch, B. L.\nyear: 1947\ntitle: The generalization of \"Student's\" problem\njournal: Biometrika\nvolume: 34\npages: 28–35\n\n[abramowitz1964]\nauthors: Abramowitz, M.; Stegun, I. A.\nyear: 1964\ntitle: Handbook of Mathematical Functions\npublisher: National Bureau of Standards\n\n[hampel1974]\nauthors: Hampel, F. R.\nyear: 1974\ntitle: The influence curve and its role in robust estimation\njournal: Journal of the American Statistical Association\nvolume: 69\nissue: 346\npages: 383–393\n\n[stock2005]\nauthors: Stock, J. H.; Yogo, M.\nyear: 2005\ntitle: Testing for weak instruments in linear IV regression\nbook: Identification and Inference for Econometric Models\nbook_editors: Andrews, D. W. K.; Stock, J. H.\npublisher: Cambridge University Press\npages: 80–108\n\n[nist]\neditors: Olver, F. W. J.; others\ntitle: NIST Digital Library of Mathematical Functions\n\n[ieee754]\nauthors: {IEEE Std 754-2019}\ntitle: IEEE Standard for Floating-Point Arithmetic\n\n[language_reference]\ntitle: Language Reference\n";

    #[test]
    fn a_work_is_written_in_one_way() {
        let works = parse_works(FILE).unwrap();
        let line = |key: &str, locator: Option<&str>| {
            works.iter().find(|w| w.key == key).unwrap().line(locator)
        };
        assert_eq!(
            line("welch1947", None),
            "Welch, B. L. (1947), The generalization of \"Student's\" problem, Biometrika 34, 28–35."
        );
        assert_eq!(
            line("abramowitz1964", Some("chapter 6")),
            "Abramowitz, M. and Stegun, I. A. (1964), Handbook of Mathematical Functions, National Bureau of Standards, chapter 6."
        );
        assert_eq!(
            line("hampel1974", None),
            "Hampel, F. R. (1974), The influence curve and its role in robust estimation, Journal of the American Statistical Association 69(346), 383–393."
        );
        assert_eq!(
            line("stock2005", Some("chapter 5")),
            "Stock, J. H. and Yogo, M. (2005), Testing for weak instruments in linear IV regression, in Andrews, D. W. K. and Stock, J. H. (eds.), Identification and Inference for Econometric Models, Cambridge University Press, 80–108, chapter 5."
        );
        assert_eq!(
            line("nist", Some("section 5.12, https://dlmf.nist.gov/5.12")),
            "Olver, F. W. J. and others (editors), NIST Digital Library of Mathematical Functions, section 5.12, https://dlmf.nist.gov/5.12."
        );
        assert_eq!(
            line("ieee754", Some("section 5.7.2 (isFinite)")),
            "IEEE Std 754-2019, IEEE Standard for Floating-Point Arithmetic, section 5.7.2 (isFinite)."
        );
        assert_eq!(
            line(
                "language_reference",
                Some("section 4.1 (the rules of `NA`)")
            ),
            "Language Reference, section 4.1 (the rules of `NA`)."
        );
    }

    /// The kinds of work that no file of this engine holds yet: a book with editors and no
    /// author, a paper in proceedings with one page and an address of the web, a chapter of a
    /// book without editors with a DOI (found in the coverage report of 10 December 2026,
    /// release 0.10.0, step 49a4; until then the underscore of a DOI was escaped in BibTeX).
    #[test]
    fn the_other_kinds_of_work_in_the_three_forms() {
        let works = parse_works(OTHER_KINDS).unwrap();
        let of = |key: &str| works.iter().find(|w| w.key == key).unwrap();
        let book = of("handbook2001");
        assert_eq!(
            book.line(None),
            "Gray, A. and Brown, B. C. (editors) (2001), A Handbook of R&D at 5% & More, North Press, Leeds."
        );
        assert_eq!(
            book.bibtex(),
            "@book{handbook2001,\n  editor = {Gray, A. and Brown, B. C.},\n  title = {{A Handbook of R\\&D at 5\\% \\& More}},\n  year = {2001},\n  publisher = {North Press},\n  address = {Leeds},\n}\n"
        );
        assert_eq!(
            book.ris(),
            "TY  - BOOK\nAU  - Gray, A.\nAU  - Brown, B. C.\nPY  - 2001\nTI  - A Handbook of R&D at 5% & More\nPB  - North Press\nCY  - Leeds\nID  - handbook2001\nER  - \n"
        );
        let talk = of("talk1999");
        assert_eq!(
            talk.line(None),
            "White, C. (1999), Ranks and ties, Proceedings of the Third Meeting on Ranks, 7, https://example.org/ranks."
        );
        assert_eq!(
            talk.bibtex(),
            "@inproceedings{talk1999,\n  author = {White, C.},\n  title = {{Ranks and ties}},\n  booktitle = {Proceedings of the Third Meeting on Ranks},\n  year = {1999},\n  pages = {7},\n  url = {https://example.org/ranks},\n}\n"
        );
        assert_eq!(
            talk.ris(),
            "TY  - CONF\nAU  - White, C.\nPY  - 1999\nTI  - Ranks and ties\nT2  - Proceedings of the Third Meeting on Ranks\nSP  - 7\nUR  - https://example.org/ranks\nID  - talk1999\nER  - \n"
        );
        let part = of("part1988");
        assert_eq!(
            part.line(None),
            "Green, D. (1988), Urn models, in Essays on Counting, South Press, 11–29."
        );
        assert_eq!(
            part.bibtex(),
            "@incollection{part1988,\n  author = {Green, D.},\n  title = {{Urn models}},\n  booktitle = {Essays on Counting},\n  year = {1988},\n  pages = {11--29},\n  publisher = {South Press},\n  doi = {10.1000/urn_1988},\n}\n"
        );
        assert_eq!(
            part.ris(),
            "TY  - CHAP\nAU  - Green, D.\nPY  - 1988\nTI  - Urn models\nT2  - Essays on Counting\nSP  - 11\nEP  - 29\nPB  - South Press\nDO  - 10.1000/urn_1988\nID  - part1988\nER  - \n"
        );
    }

    const OTHER_KINDS: &str = "[handbook2001]\neditors: Gray, A.; Brown, B. C.\nyear: 2001\ntitle: A Handbook of R&D at 5% & More\npublisher: North Press\naddress: Leeds\n[talk1999]\nauthors: White, C.\nyear: 1999\ntitle: Ranks and ties\njournal: Proceedings of the Third Meeting on Ranks\npages: 7\nurl: https://example.org/ranks\n[part1988]\nauthors: Green, D.\nyear: 1988\ntitle: Urn models\nbook: Essays on Counting\npublisher: South Press\npages: 11–29\ndoi: 10.1000/urn_1988\n";

    #[test]
    fn a_line_of_a_page_is_a_key_or_a_remark() {
        assert_eq!(
            parse_reference("welch1947"),
            Ok(Reference::Work {
                key: "welch1947".to_string(),
                locator: None,
                options: Vec::new()
            })
        );
        assert_eq!(
            parse_reference("abramowitz1964, sections 7.1 and 26.2 | se: robust, cluster"),
            Ok(Reference::Work {
                key: "abramowitz1964".to_string(),
                locator: Some("sections 7.1 and 26.2".to_string()),
                options: vec!["se: robust".to_string(), "cluster".to_string()]
            })
        );
        assert_eq!(
            parse_reference("note: The step-wise methods are on the page of `p_adjust`."),
            Ok(Reference::Note(
                "The step-wise methods are on the page of `p_adjust`.".to_string()
            ))
        );
        // A reference written out, as every page had them before this step, is refused.
        let written = "Welch, B. L. (1947), The generalization of \"Student's\" problem, Biometrika 34, 28–35.";
        assert_eq!(
            parse_reference(written),
            Err(ReferenceError::FreeText(written.to_string()))
        );
        // And it does not pass as a remark.
        assert!(matches!(
            parse_reference(&format!("note: {written}")),
            Err(ReferenceError::NoteIsAReference(_))
        ));
        assert!(matches!(
            parse_reference("note: see Hyndman and Fan (1996b) for the nine definitions"),
            Err(ReferenceError::NoteIsAReference(_))
        ));
    }

    #[test]
    fn the_lines_of_a_page_are_resolved_or_every_fault_is_named() {
        let works = parse_works(FILE).unwrap();
        let lines = |text: &[&str]| text.iter().map(|l| l.to_string()).collect::<Vec<_>>();
        let (cited, shown) = resolve(
            &lines(&[
                "welch1947",
                "ieee754, section 4.3",
                "note: Nothing is estimated.",
            ]),
            &works,
        )
        .unwrap();
        assert_eq!(cited.len(), 3);
        assert_eq!(
            shown,
            [
                "Welch, B. L. (1947), The generalization of \"Student's\" problem, Biometrika 34, 28–35.",
                "IEEE Std 754-2019, IEEE Standard for Floating-Point Arithmetic, section 4.3.",
                "Nothing is estimated."
            ]
        );
        let errors =
            resolve(&lines(&["welch1948", "Welch (1947), free text."]), &works).unwrap_err();
        assert_eq!(errors.len(), 2);
        assert_eq!(
            errors[0],
            ReferenceError::UnknownKey("welch1948".to_string())
        );
        assert!(matches!(errors[1], ReferenceError::FreeText(_)));
    }

    #[test]
    fn a_file_with_a_fault_says_where() {
        let problems = parse_works(
            "authors: A\n[Bad Key]\ntitle: T\n[k]\nyear: 1\nyear: 2\nvolume: 3\ncolour: red\nno colon here\n[k]\ntitle: U\nauthors: Welch; Hodges, J. L.; Lehmann, Erich\neditors: {}\n",
        )
        .unwrap_err();
        let all = problems.join("\n");
        for part in [
            "line 1: a field before the first `[key]`",
            "line 2: `Bad Key` is not a key",
            "line 6: `year` is given twice for `k`",
            "line 8: `colour` is not a field of an entry",
            "line 9: neither `[key]` nor `field: value`",
            "line 10: the key `k` is written twice",
            "`k` has no title",
            "`k` has a volume or an issue and no journal",
            "line 12: `Welch` has no initials: write `Family, I. I.` as the work prints the name, or `{Welch}` for an organisation",
            "line 12: `Lehmann, Erich` has no initials",
            "line 13: `{}` has no initials",
        ] {
            assert!(all.contains(part), "{part}\n{all}");
        }
    }

    /// A name is the family name and its initials, an organisation in braces, or `others`.
    #[test]
    fn a_name_has_its_initials_or_is_an_organisation() {
        for (written, read) in [
            ("Welch, B. L.", Some("Welch, B. L.")),
            ("van der Zander, B.", Some("van der Zander, B.")),
            ("Brown, B. C.", Some("Brown, B. C.")),
            ("Lévy, J.-P.", Some("Lévy, J.-P.")),
            ("Šidák, Z.", Some("Šidák, Z.")),
            ("Tchebychev, Ch.", Some("Tchebychev, Ch.")),
            ("{R Core Team}", Some("R Core Team")),
            ("{Student}", Some("Student")),
            ("others", Some("others")),
            ("Welch", None),
            ("Welch,B. L.", None),
            ("Welch, B L.", None),
            ("Welch, Bernard", None),
            ("Welch, Ber.", None),
            ("Welch, b.", None),
            ("Welch, ", None),
            (", B.", None),
            ("{}", None),
            ("{R Core Team", None),
            ("R Core Team}", None),
            ("{a {b}}", None),
        ] {
            assert_eq!(whole_name(written).as_deref(), read, "{written}");
        }
        let works = parse_works("[r]\nauthors: {R Core Team}\ntitle: R\n").unwrap();
        assert_eq!(works[0].authors, ["R Core Team"]);
        assert_eq!(works[0].line(None), "R Core Team, R.");
        assert!(works[0].bibtex().contains("author = {{R Core Team}}"));
    }

    #[test]
    fn every_file_of_this_engine_reads() {
        for (package, _) in FILES {
            let works = works_of(package).expect("a package of the engine");
            assert!(works.is_ok(), "{package}: {works:?}");
        }
        assert!(works_of("a_fixture").is_none());
    }
}
