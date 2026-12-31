//! The index of methods (open decision #211, stage 2; release 0.10.0, step 44): what the
//! engine does, listed by the analyst's work and not by package. A method is what an analyst
//! asks for, which is often an option and not a function: "clustered standard errors" is
//! `reg(cluster:)`. Each has a short page: a line saying what it is, a few sentences, one
//! small example on a shipped dataset with the output the engine printed, the function and
//! options it uses, and how R and Stata write it.
//!
//! The pages are Markdown files in `crates/zeff-engine/methods/`, compiled into the engine
//! ([`crate::method_pages`]). `cargo test` holds every page to its shape, every function and
//! option a page names to the registry, and every example to what the engine prints, as it
//! holds the examples of the function pages. The same index serves `zeff help methods` on the
//! command line and, as JSON, an interface such as Zemp.

use crate::method_pages::{PAGES, TOPICS};
use zeff_diagnostics::json_string;
use zeff_registry::{Example, Registry};

/// A function a method uses, with the options of it that make the method.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Use {
    pub function: String,
    /// Which function of the name, where two share it, by what it is called on: `of a frame`,
    /// `of a plot`, as `zeff help boxplot of a frame` asks for one.
    pub on: Option<String>,
    /// The options, each without its colon.
    pub options: Vec<String>,
}

/// One method of the index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Method {
    /// The folder of its topic.
    pub topic: String,
    /// The name of its file without `.md`: what a link names it by.
    pub slug: String,
    pub name: String,
    /// One line saying what it is.
    pub summary: String,
    /// The call in short, as `reg(cluster:)`.
    pub call: String,
    /// The paragraphs of "What it is".
    pub about: Vec<String>,
    /// The example: its statements and what the engine printed for them.
    pub example: Example,
    pub uses: Vec<Use>,
    /// The rows of the table: Zeff, R, Stata.
    pub counterparts: Vec<[String; 3]>,
    /// The paragraph under the table, if any.
    pub counterparts_note: Vec<String>,
    /// Other methods worth reading with this one, by name.
    pub see_also: Vec<String>,
    /// Whether the engine has only what the index lists of the page, its name, summary and
    /// call: a build that keeps its texts apart and has not been given its help file yet
    /// (`crate::texts_apart`). The other parts are then empty.
    pub waiting: bool,
}

/// A topic of the index with its methods, in the order of their pages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Topic {
    pub slug: String,
    pub name: String,
    pub methods: Vec<Method>,
}

/// What is wrong with the index or with a page of it; each fails `cargo test`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MethodError {
    /// A line of `topics.txt` that is not `folder | name`.
    TopicLine(String),
    /// A page whose folder `topics.txt` does not list.
    UnknownTopic { topic: String, slug: String },
    /// A topic of `topics.txt` with no page.
    EmptyTopic(String),
    /// A page that has not the shape of a method's page.
    Malformed { slug: String, problem: String },
    /// Two methods of one name, or two pages of one file name.
    Twice(String),
    /// A function a page says it uses that the engine has not.
    NoSuchFunction { slug: String, function: String },
    /// A name two functions share, used without saying which: its forms are listed.
    WhichFunction {
        slug: String,
        function: String,
        forms: Vec<String>,
    },
    /// An option a page says it uses that the function has not.
    NoSuchOption {
        slug: String,
        function: String,
        option: String,
    },
    /// A method named under See also that the index has not.
    NoSuchMethod { slug: String, named: String },
}

impl std::fmt::Display for MethodError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MethodError::TopicLine(line) => write!(
                f,
                "methods/topics.txt: `{line}` is not a folder, a bar and a name"
            ),
            MethodError::UnknownTopic { topic, slug } => write!(
                f,
                "the method `{slug}` is in the folder `{topic}`, which methods/topics.txt does not list"
            ),
            MethodError::EmptyTopic(topic) => {
                write!(f, "the topic `{topic}` of methods/topics.txt has no page")
            }
            MethodError::Malformed { slug, problem } => {
                write!(f, "the page of the method `{slug}` is malformed: {problem}")
            }
            MethodError::Twice(name) => write!(f, "two methods are called `{name}`"),
            MethodError::NoSuchFunction { slug, function } => write!(
                f,
                "the method `{slug}` uses `{function}`, which is no function of the engine"
            ),
            MethodError::WhichFunction {
                slug,
                function,
                forms,
            } => write!(
                f,
                "`{slug}` names `{function}`, a name {} functions share: write {}",
                forms.len(),
                forms
                    .iter()
                    .map(|form| format!("`{function} {form}`"))
                    .collect::<Vec<_>>()
                    .join(" or ")
            ),
            MethodError::NoSuchOption {
                slug,
                function,
                option,
            } => write!(
                f,
                "the method `{slug}` uses `{option}:` of `{function}`, which has no such option"
            ),
            MethodError::NoSuchMethod { slug, named } => write!(
                f,
                "the method `{slug}` names `{named}` under See also, which is no method"
            ),
        }
    }
}

/// The parts of a page, in the order they are written; See also may be left out.
const PARTS: [&str; 7] = [
    "Summary",
    "Call",
    "What it is",
    "Example",
    "What it uses",
    "Coming from R or Stata",
    "See also",
];

/// The parts of a page that a build for the browser keeps, as `zeff_registry::text_apart!`
/// takes them: what the index lists of a method.
pub const KEPT: &[&[u8]] = &[b"\n## Summary\n", b"\n## Call\n"];

/// A method of which the engine has only what the index lists: `held` is the page's name,
/// its Summary and its Call.
pub fn listed_alone(topic: &str, slug: &str, held: &str) -> Result<Method, MethodError> {
    let malformed = |problem: &str| MethodError::Malformed {
        slug: slug.to_string(),
        problem: problem.to_string(),
    };
    let name = crate::texts_apart::name_of(held)
        .ok_or_else(|| malformed("the first line must be `# ` and the method's name"))?;
    let summary = crate::texts_apart::paragraph_under(held, "Summary")
        .ok_or_else(|| malformed("the part `## Summary` is missing"))?;
    let call = crate::texts_apart::paragraph_under(held, "Call")
        .ok_or_else(|| malformed("the part `## Call` is missing"))?;
    Ok(Method {
        topic: topic.to_string(),
        slug: slug.to_string(),
        name: name.to_string(),
        summary,
        call,
        about: Vec::new(),
        example: Example {
            caption: None,
            code: Vec::new(),
            output: Vec::new(),
        },
        uses: Vec::new(),
        counterparts: Vec::new(),
        counterparts_note: Vec::new(),
        see_also: Vec::new(),
        waiting: true,
    })
}

/// A page from its Markdown: `# Name`, then the parts of [`PARTS`] in that order, each under
/// `## `. The example is a run of `> ` statements followed by what they printed.
pub fn parse(topic: &str, slug: &str, text: &str) -> Result<Method, MethodError> {
    let malformed = |problem: String| MethodError::Malformed {
        slug: slug.to_string(),
        problem,
    };
    let mut lines = text.lines();
    let name = lines
        .next()
        .and_then(|l| l.strip_prefix("# "))
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .ok_or_else(|| malformed("the first line must be `# ` and the method's name".to_string()))?
        .to_string();
    // The parts, each with its lines as written.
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
                "`## {heading}` is not a part of a method's page, or is out of order: the parts are {}",
                PARTS.join(", ")
            )));
        }
    }
    let part = |heading: &str| -> Option<&Vec<String>> {
        parts.iter().find(|(h, _)| h == heading).map(|(_, b)| b)
    };
    let needed = |heading: &str| -> Result<&Vec<String>, MethodError> {
        part(heading).ok_or_else(|| malformed(format!("the part `## {heading}` is missing")))
    };
    let one_line = |heading: &str| -> Result<String, MethodError> {
        let written: Vec<&str> = needed(heading)?
            .iter()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty())
            .collect();
        match written.as_slice() {
            [line] => Ok(line.to_string()),
            _ => Err(malformed(format!("`## {heading}` is one line"))),
        }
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
    let summary = one_line("Summary")?;
    if !summary.ends_with('.') || summary.chars().count() > 100 {
        return Err(malformed(
            "the summary is one sentence of at most 100 characters, with its full stop".to_string(),
        ));
    }
    let call = one_line("Call")?;
    let about = paragraphs(needed("What it is")?);
    if about.is_empty() {
        return Err(malformed("`## What it is` has no sentence".to_string()));
    }
    // The example: statements first, then what they printed, its blank ends left off.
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
    if output.iter().any(|l| l.starts_with("> ")) {
        return Err(malformed(
            "a method has one example: its statements, then what they printed".to_string(),
        ));
    }
    if output.is_empty() {
        return Err(malformed(
            "the example shows what the engine printed".to_string(),
        ));
    }
    let mut uses = Vec::new();
    for line in needed("What it uses")?
        .iter()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
    {
        let mut words = line.split_whitespace().peekable();
        let function = words.next().unwrap_or_default().to_string();
        // `boxplot of a frame group:`: the words from `of` to the first option say which
        // function of the name is meant.
        let mut on: Vec<&str> = Vec::new();
        if words.peek() == Some(&"of") {
            while let Some(word) = words.next_if(|w| !w.ends_with(':')) {
                on.push(word);
            }
        }
        let on = (!on.is_empty()).then(|| on.join(" "));
        let mut options = Vec::new();
        for word in words {
            match word.strip_suffix(':') {
                Some(option) if !option.is_empty() => options.push(option.to_string()),
                _ => {
                    return Err(malformed(format!(
                        "`{line}` under What it uses is not a function followed by its options, each with its colon"
                    )));
                }
            }
        }
        uses.push(Use {
            function,
            on,
            options,
        });
    }
    if uses.is_empty() {
        return Err(malformed("`## What it uses` names no function".to_string()));
    }
    let table = needed("Coming from R or Stata")?;
    let mut counterparts = Vec::new();
    let mut rest: Vec<String> = Vec::new();
    for line in table {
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
    let see_also = part("See also")
        .map(|body| {
            body.iter()
                .flat_map(|l| l.split(','))
                .map(|n| n.trim().to_string())
                .filter(|n| !n.is_empty())
                .collect()
        })
        .unwrap_or_default();
    Ok(Method {
        topic: topic.to_string(),
        slug: slug.to_string(),
        name,
        summary,
        call,
        about,
        example: Example {
            caption: None,
            code,
            output,
        },
        uses,
        counterparts,
        counterparts_note: paragraphs(&rest),
        see_also,
        waiting: false,
    })
}

/// The topics of `topics.txt`, each with its folder, in order.
fn listed_topics() -> Result<Vec<(String, String)>, MethodError> {
    TOPICS
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|line| match line.split_once('|') {
            Some((slug, name)) if !slug.trim().is_empty() && !name.trim().is_empty() => {
                Ok((slug.trim().to_string(), name.trim().to_string()))
            }
            _ => Err(MethodError::TopicLine(line.to_string())),
        })
        .collect()
}

/// The index: every topic with its methods, or everything that is wrong with the pages.
pub fn index() -> Result<Vec<Topic>, Vec<MethodError>> {
    let mut errors = Vec::new();
    let mut topics: Vec<Topic> = match listed_topics() {
        Ok(listed) => listed
            .into_iter()
            .map(|(slug, name)| Topic {
                slug,
                name,
                methods: Vec::new(),
            })
            .collect(),
        Err(error) => return Err(vec![error]),
    };
    for (topic, slug, text) in PAGES {
        // The whole page, or what a build that keeps its texts apart has of it until its
        // help file is given.
        let read = match crate::texts_apart::whole(text) {
            Some(whole) => parse(topic, slug, whole),
            None => listed_alone(topic, slug, crate::texts_apart::held(text)),
        };
        match read {
            Ok(method) => match topics.iter_mut().find(|t| t.slug == *topic) {
                Some(found) => found.methods.push(method),
                None => errors.push(MethodError::UnknownTopic {
                    topic: topic.to_string(),
                    slug: slug.to_string(),
                }),
            },
            Err(error) => errors.push(error),
        }
    }
    for topic in &topics {
        if topic.methods.is_empty() {
            errors.push(MethodError::EmptyTopic(topic.slug.clone()));
        }
    }
    // One method to a name, and one page to a file name, whatever the topic.
    let all: Vec<&Method> = topics.iter().flat_map(|t| &t.methods).collect();
    for (at, method) in all.iter().enumerate() {
        if all[..at]
            .iter()
            .any(|m| m.name.eq_ignore_ascii_case(&method.name) || m.slug == method.slug)
        {
            errors.push(MethodError::Twice(method.name.clone()));
        }
    }
    for method in &all {
        for named in &method.see_also {
            if !all.iter().any(|m| m.name == *named) {
                errors.push(MethodError::NoSuchMethod {
                    slug: method.slug.clone(),
                    named: named.clone(),
                });
            }
        }
    }
    if errors.is_empty() {
        Ok(topics)
    } else {
        Err(errors)
    }
}

/// The pages held to the registry: every function a method uses is a function of the engine,
/// and every option is an option of a function of that name.
pub fn check(topics: &[Topic], registry: &Registry) -> Vec<MethodError> {
    let mut errors = Vec::new();
    for method in topics.iter().flat_map(|t| &t.methods) {
        for used in &method.uses {
            let functions = match functions_of(registry, &used.function, used.on.as_deref()) {
                Ok(functions) => functions,
                Err(error) => {
                    errors.push(error.of(&method.slug));
                    continue;
                }
            };
            for option in &used.options {
                if !functions
                    .iter()
                    .any(|f| f.spec.params.iter().any(|p| p.name == option))
                {
                    errors.push(MethodError::NoSuchOption {
                        slug: method.slug.clone(),
                        function: used.function.clone(),
                        option: option.clone(),
                    });
                }
            }
        }
    }
    errors
}

/// The functions a page means by a name: the one function of the name, or, where several
/// share it, the one called on what the page says (`of a frame`). A name the engine has not,
/// a shared name with nothing said, and a thing the name is not called on are each refused.
pub(crate) fn functions_of<'a>(
    registry: &'a Registry,
    function: &str,
    on: Option<&str>,
) -> Result<Vec<&'a zeff_registry::Registered>, Unresolved> {
    let named = registry.named(function);
    let forms = || -> Vec<String> {
        named
            .iter()
            .map(|f| crate::help::called_on(&f.spec).to_string())
            .collect()
    };
    match on {
        _ if named.is_empty() => Err(Unresolved::None(function.to_string())),
        None if named.len() > 1 => Err(Unresolved::Which(function.to_string(), forms())),
        None => Ok(named),
        Some(on) => {
            let chosen: Vec<_> = named
                .iter()
                .copied()
                .filter(|f| crate::help::called_on(&f.spec) == on)
                .collect();
            if chosen.len() == 1 {
                Ok(chosen)
            } else {
                Err(Unresolved::None(format!("{function} {on}")))
            }
        }
    }
}

/// Why a name on a page is not one function of the engine.
pub(crate) enum Unresolved {
    /// No function has the name, or none of the name is called on what the page says.
    None(String),
    /// Several functions share the name: what each is called on.
    Which(String, Vec<String>),
}

impl Unresolved {
    fn of(self, slug: &str) -> MethodError {
        match self {
            Unresolved::None(function) => MethodError::NoSuchFunction {
                slug: slug.to_string(),
                function,
            },
            Unresolved::Which(function, forms) => MethodError::WhichFunction {
                slug: slug.to_string(),
                function,
                forms,
            },
        }
    }
}

/// The functions of the engine that no method uses and no page of the language names, each
/// once, in the registry's order: none when the index is closed (release 0.10.0, step 44h).
/// A reader who starts from the index of methods or from the list of the language then
/// reaches the help page of every function the engine has.
pub fn unreached(
    topics: &[Topic],
    pages: &[crate::language_pages::LanguagePage],
    registry: &Registry,
) -> Vec<String> {
    let reached: std::collections::BTreeSet<&str> = topics
        .iter()
        .flat_map(|t| &t.methods)
        .flat_map(|m| &m.uses)
        .map(|used| used.function.as_str())
        .chain(
            pages
                .iter()
                .flat_map(|p| &p.functions)
                .map(|named| crate::language_pages::name_and_on(named).0),
        )
        .collect();
    let mut out: Vec<String> = Vec::new();
    for function in registry.functions() {
        let name = function.spec.name;
        if !reached.contains(name) && !out.iter().any(|n| n == name) {
            out.push(name.to_string());
        }
    }
    out
}

/// The method of a name, or of a file name, whatever the case of its letters.
pub fn find<'a>(topics: &'a [Topic], asked: &str) -> Option<(&'a Topic, &'a Method)> {
    let asked = asked.trim();
    topics.iter().find_map(|topic| {
        topic
            .methods
            .iter()
            .find(|m| m.name.eq_ignore_ascii_case(asked) || m.slug.eq_ignore_ascii_case(asked))
            .map(|method| (topic, method))
    })
}

/// How many methods the index holds.
pub fn count(topics: &[Topic]) -> usize {
    topics.iter().map(|t| t.methods.len()).sum()
}

pub(crate) fn counted(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// Text wrapped to a page of 100 characters, every line after `indent`.
pub(crate) fn wrapped(text: &str, indent: &str) -> String {
    let mut out = String::new();
    let mut line = indent.to_string();
    for word in text.split_whitespace() {
        if line.chars().count() + word.chars().count() + 1 > 100 && line.len() > indent.len() {
            out.push_str(line.trim_end());
            out.push('\n');
            line = indent.to_string();
        }
        line.push_str(word);
        line.push(' ');
    }
    out.push_str(line.trim_end());
    out.push('\n');
    out
}

/// The index as `zeff help methods` prints it: the topics in their order, each with its
/// methods and the call of each.
pub fn render_index(topics: &[Topic]) -> String {
    let mut out = format!(
        "Index of methods: Zeff {}, {} in {}\n",
        crate::VERSION,
        counted(count(topics), "method", "methods"),
        counted(topics.len(), "topic", "topics")
    );
    let widest = topics
        .iter()
        .flat_map(|t| &t.methods)
        .map(|m| m.name.chars().count())
        .max()
        .unwrap_or(0);
    for topic in topics {
        out.push_str(&format!("\n{}\n", topic.name));
        for method in &topic.methods {
            let gap = widest - method.name.chars().count();
            out.push_str(&format!(
                "    {}{}   {}\n",
                method.name,
                " ".repeat(gap),
                method.call
            ));
        }
    }
    out.push_str("\n`zeff help method \"<name>\"` opens a method: its example and what the engine printed.\n");
    out
}

/// The one line of a function's page, and the first sentence a page gives an option, or the
/// table of shared arguments where the page gives it none.
fn described(registry: &Registry, used: &Use) -> (String, Vec<(String, String)>) {
    let functions = functions_of(registry, &used.function, used.on.as_deref()).unwrap_or_default();
    let summary = functions
        .first()
        .map(|f| f.doc.summary.clone())
        .unwrap_or_default();
    let options = used
        .options
        .iter()
        .map(|option| {
            let text = functions
                .iter()
                .find_map(|f| {
                    f.doc
                        .arguments
                        .iter()
                        .find(|(name, _)| name == option)
                        .map(|(_, text)| text.clone())
                })
                // A shared argument a page adds nothing to (`by:` of `add`) has the text of
                // the table of shared arguments, as on the function's own page.
                .or_else(|| zeff_registry::shared_argument(option).map(|s| s.meaning.to_string()))
                .unwrap_or_default();
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            // The first sentence: up to the first full stop that ends a word.
            let first = match text.find(". ") {
                Some(at) => text[..=at].to_string(),
                None => text,
            };
            (option.clone(), first)
        })
        .collect();
    (summary, options)
}

/// A method's page as `zeff help method "<name>"` prints it: the shape of a help page.
pub fn render(topic: &Topic, method: &Method, registry: &Registry) -> String {
    let mut out = format!("{}: {}\n", method.name, topic.name);
    out.push_str(&wrapped(&method.summary, "    "));
    out.push_str("\nCALL\n");
    out.push_str(&format!("    {}\n", method.call));
    if method.waiting {
        out.push_str("\nTHE REST OF THIS PAGE\n");
        out.push_str(&wrapped(zeff_registry::REST_APART, "    "));
        return out;
    }
    out.push_str("\nWHAT IT IS\n");
    for (at, paragraph) in method.about.iter().enumerate() {
        if at > 0 {
            out.push('\n');
        }
        out.push_str(&wrapped(paragraph, "    "));
    }
    out.push_str("\nEXAMPLE\n");
    for statement in &method.example.code {
        out.push_str(&format!("    > {statement}\n"));
    }
    for line in &method.example.output {
        if line.is_empty() {
            out.push('\n');
        } else {
            out.push_str(&format!("    {line}\n"));
        }
    }
    out.push_str("\nWHAT IT USES\n");
    for used in &method.uses {
        let (summary, options) = described(registry, used);
        // Where two functions share the name, the one meant is said as its chooser says it.
        let name = match &used.on {
            Some(on) => format!("{} {on}", used.function),
            None => used.function.clone(),
        };
        out.push_str(&wrapped(&format!("{name}: {summary}"), "    "));
        for (option, text) in options {
            out.push_str(&wrapped(&format!("{option}: {text}"), "        "));
        }
    }
    out.push_str("\nCOMING FROM R OR STATA\n");
    for (at, [zeff, r, stata]) in method.counterparts.iter().enumerate() {
        if at > 0 {
            out.push('\n');
        }
        out.push_str(&format!("    Zeff    {zeff}\n"));
        out.push_str(&format!("    R       {r}\n"));
        out.push_str(&format!("    Stata   {stata}\n"));
    }
    for paragraph in &method.counterparts_note {
        out.push('\n');
        out.push_str(&wrapped(paragraph, "    "));
    }
    if !method.see_also.is_empty() {
        out.push_str("\nSEE ALSO\n");
        out.push_str(&wrapped(&method.see_also.join(", "), "    "));
    }
    out
}

pub(crate) fn list(items: &[String]) -> String {
    items
        .iter()
        .map(|item| json_string(item))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The index as one JSON record on a line, of type `methods`: the engine's version, and the
/// topics in their order, each with its methods by name, file name, one line and call. What
/// an interface lists before a method is asked for.
pub fn index_json(topics: &[Topic]) -> String {
    let topics: Vec<String> = topics
        .iter()
        .map(|topic| {
            let methods: Vec<String> = topic
                .methods
                .iter()
                .map(|m| {
                    format!(
                        "{{\"name\": {}, \"slug\": {}, \"summary\": {}, \"call\": {}}}",
                        json_string(&m.name),
                        json_string(&m.slug),
                        json_string(&m.summary),
                        json_string(&m.call)
                    )
                })
                .collect();
            format!(
                "{{\"name\": {}, \"slug\": {}, \"methods\": [{}]}}",
                json_string(&topic.name),
                json_string(&topic.slug),
                methods.join(", ")
            )
        })
        .collect();
    format!(
        "{{\"type\": \"methods\", \"version\": {}, \"topics\": [{}]}}",
        json_string(crate::VERSION),
        topics.join(", ")
    )
}

/// A method as one JSON record on a line: every part of its page, the one line of each
/// function it uses and the first sentence of each option, and `text`, the page as the
/// command line prints it.
pub fn json(topic: &Topic, method: &Method, registry: &Registry) -> String {
    let uses: Vec<String> = method
        .uses
        .iter()
        .map(|used| {
            let (summary, options) = described(registry, used);
            let options: Vec<String> = options
                .iter()
                .map(|(name, text)| {
                    format!(
                        "{{\"name\": {}, \"text\": {}}}",
                        json_string(name),
                        json_string(text)
                    )
                })
                .collect();
            // `on` is what the function is called on where two share the name, so that an
            // interface opens the right page of the two: `zeff help boxplot of a frame`.
            format!(
                "{{\"function\": {}, \"on\": {}, \"summary\": {}, \"options\": [{}]}}",
                json_string(&used.function),
                used.on.as_deref().map_or("null".to_string(), json_string),
                json_string(&summary),
                options.join(", ")
            )
        })
        .collect();
    let counterparts: Vec<String> = method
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
    let waiting = if method.waiting {
        format!(", \"waiting\": {}", json_string(zeff_registry::REST_APART))
    } else {
        String::new()
    };
    format!(
        "{{\"name\": {}, \"slug\": {}, \"topic\": {}, \"topic_slug\": {}, \"summary\": {}, \"call\": {}, \"about\": [{}], \"example\": {{\"code\": [{}], \"output\": [{}]}}, \"uses\": [{}], \"counterparts\": [{}], \"counterparts_note\": [{}], \"see_also\": [{}], \"text\": {}{waiting}}}",
        json_string(&method.name),
        json_string(&method.slug),
        json_string(&topic.name),
        json_string(&topic.slug),
        json_string(&method.summary),
        json_string(&method.call),
        list(&method.about),
        list(&method.example.code),
        list(&method.example.output),
        uses.join(", "),
        counterparts.join(", "),
        list(&method.counterparts_note),
        list(&method.see_also),
        json_string(&render(topic, method, registry))
    )
}
