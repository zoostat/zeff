//! `cargo run -p xtask -- check-style`: the house style of what users read (open decision #386;
//! release 0.11.0, step 8). It lists the places that break the style in three areas: the
//! messages the engine prints, the prose of the help pages, and the front pages. A place is a
//! sentence, or a title, and the rules are these:
//!
//! - a long dash in a title, where the style writes a colon;
//! - a raised dot between words, and an arrow, in running text;
//! - a semicolon between clauses (one inside brackets, as in a list of citations, is left);
//! - a second colon in a sentence;
//! - a sentence of more than 40 words;
//! - the four words used in a private sense: "carried", "held", "shipped" and "mended".
//!
//! Code (in backticks, in examples and in fenced blocks), tables, lists of names and
//! bibliographies are not prose and are not read. A colon counts where it is punctuation,
//! followed by a space or ending the text: never in `zeff:sleep.csv`, a time or an address. A
//! label that opens a line in a fixed layout is not punctuation either: the kind of a message
//! (`error[Z0203]:`, `note:`, `= help:`), an argument's name in a list of arguments, and a field
//! of a page written in Zeff (`missing values:`).
//!
//! The messages are read as users see them, from the outputs the tests store and the examples of
//! the help pages, so that a message built of several pieces is read whole. A wording that no
//! test stores is not seen; `check-messages` makes sure every code has at least one stored.
//! Messages that differ only in their numbers and in the code they quote are one place.
//!
//! A place that keeps its form on purpose is named in `style-exceptions.txt`, with the reason.
//! An exception that no place needs any more is reported, so the list stays honest. Each area
//! was refused from the step that cleared it, by adding it to [`REFUSED`]. Since step 10g of
//! release 0.11.0 every area is refused, and so is an exception that no place needs.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

/// The areas whose places fail the check: the messages from step 9e of release 0.11.0, which
/// cleared them, and the help pages and the front pages from step 10g, which cleared the last.
const REFUSED: &[Area] = &[Area::Messages, Area::HelpPages, Area::FrontPages];

/// The longest sentence the style allows, in words.
const LONGEST: usize = 40;

/// The words used in a private sense (#386): "uses", "kept" or "stored", "built-in", "fixed".
const PRIVATE: [&str; 4] = ["carried", "held", "shipped", "mended"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Area {
    Messages,
    HelpPages,
    FrontPages,
}

impl Area {
    fn name(self) -> &'static str {
        match self {
            Area::Messages => "messages",
            Area::HelpPages => "help pages",
            Area::FrontPages => "front pages",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rule {
    DashInTitle,
    RaisedDot,
    Arrow,
    Semicolon,
    SecondColon,
    LongSentence(usize),
    PrivateWord(String),
}

impl Rule {
    /// The rule's name, as the exceptions file writes it.
    fn name(&self) -> &'static str {
        match self {
            Rule::DashInTitle => "long dash in a title",
            Rule::RaisedDot => "raised dot",
            Rule::Arrow => "arrow",
            Rule::Semicolon => "semicolon",
            Rule::SecondColon => "second colon",
            Rule::LongSentence(_) => "long sentence",
            Rule::PrivateWord(_) => "private word",
        }
    }

    fn described(&self) -> String {
        match self {
            Rule::LongSentence(words) => format!("long sentence ({words} words)"),
            Rule::PrivateWord(word) => format!("private word \"{word}\""),
            other => other.name().to_string(),
        }
    }
}

/// A piece of text to read: a paragraph, a bullet, a caption, a message or a title, with the
/// line it starts on. A label at its start (a message's kind, an argument's name) is kept apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unit {
    pub line: usize,
    pub label: String,
    pub text: String,
    pub title: bool,
    /// The line each piece of `text` came from: its offset in `text` and its line number.
    pieces: Vec<(usize, usize)>,
}

impl Unit {
    fn new(line: usize, text: &str, title: bool) -> Unit {
        Unit {
            line,
            label: String::new(),
            text: text.to_string(),
            title,
            pieces: vec![(0, line)],
        }
    }

    /// Adds a line of the same paragraph, joined with a space.
    fn join(&mut self, line: usize, text: &str) {
        self.text.push(' ');
        self.pieces.push((self.text.len(), line));
        self.text.push_str(text);
    }

    fn line_at(&self, offset: usize) -> usize {
        self.pieces
            .iter()
            .rev()
            .find(|(at, _)| *at <= offset)
            .map_or(self.line, |(_, line)| *line)
    }
}

/// A place that breaks the style.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    pub area: Area,
    pub path: String,
    pub line: usize,
    pub rule: Rule,
    /// The sentence or the title, as written.
    pub text: String,
}

// ----- reading the texts -----

/// The sections of a page that hold code, lists of names or a bibliography, not prose.
const NOT_PROSE: [&str; 8] = [
    "Call",
    "See also",
    "Functions",
    "Words",
    "What it uses",
    "References",
    "Example",
    "Examples",
];

/// Whether `line` starts a bullet, and the text after its mark.
fn bullet(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    if let Some(rest) = trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("* "))
    {
        return Some(rest);
    }
    let digits = trimmed.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 {
        return trimmed[digits..].strip_prefix(". ");
    }
    None
}

/// The name of an argument at the start of a line, as `data: ` in `data: The frame to filter.`:
/// the length of the label, colon and space included.
fn argument_label(text: &str) -> Option<usize> {
    let name: usize = text
        .char_indices()
        .take_while(|(_, c)| c.is_ascii_alphanumeric() || *c == '_' || *c == '.')
        .map(|(_, c)| c.len_utf8())
        .sum();
    let first = text.chars().next()?;
    (name > 0 && (first.is_ascii_lowercase() || first == '_') && text[name..].starts_with(": "))
        .then_some(name + 2)
}

/// The prose of a page in Markdown: a help page, a page of the methods, of the language or of a
/// diagnostic code, or a front page. Titles are kept as titles; the captions of examples (`// `)
/// are prose; code and its output, tables and the sections of [`NOT_PROSE`] are left out.
pub fn markdown_prose(text: &str) -> Vec<Unit> {
    let mut units: Vec<Unit> = Vec::new();
    let mut open: Option<Unit> = None;
    let mut fenced = false;
    let mut code = false;
    let mut section = String::new();
    let flush = |open: &mut Option<Unit>, units: &mut Vec<Unit>| {
        if let Some(unit) = open.take() {
            units.push(unit);
        }
    };
    for (at, line) in text.lines().enumerate() {
        let number = at + 1;
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            flush(&mut open, &mut units);
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        if trimmed.is_empty() {
            flush(&mut open, &mut units);
            code = false;
            continue;
        }
        let heading = if at == 0 {
            line.strip_prefix("# ")
        } else {
            ["## ", "### ", "#### "]
                .iter()
                .find_map(|mark| line.strip_prefix(mark))
        };
        if let Some(heading) = heading {
            let heading = heading.trim();
            flush(&mut open, &mut units);
            code = false;
            section = heading.to_string();
            units.push(Unit::new(number, heading, true));
            continue;
        }
        let examples = NOT_PROSE.contains(&section.as_str());
        if let Some(caption) = trimmed.strip_prefix("// ") {
            flush(&mut open, &mut units);
            if section.starts_with("Example") {
                units.push(Unit::new(number, caption, false));
            }
            continue;
        }
        // A line of code opens a block that runs, with its output, to the next blank line.
        if trimmed.starts_with('>') || code || examples {
            flush(&mut open, &mut units);
            code = !examples;
            continue;
        }
        if trimmed.starts_with('|')
            || trimmed.starts_with('<')
            || line.starts_with("    ") && open.is_none()
        {
            flush(&mut open, &mut units);
            continue;
        }
        if let Some(rest) = bullet(line) {
            flush(&mut open, &mut units);
            let mut unit = Unit::new(number, rest, false);
            if section == "Arguments"
                && let Some(label) = argument_label(rest)
            {
                unit.label = rest[..label].to_string();
                unit.text = rest[label..].to_string();
            }
            open = Some(unit);
            continue;
        }
        match open.as_mut() {
            Some(unit) => unit.join(number, trimmed),
            None => open = Some(Unit::new(number, trimmed, false)),
        }
    }
    flush(&mut open, &mut units);
    units
}

/// The fields of a page written in Zeff whose text is prose, after the label; each is one line.
const ZEFF_PROSE_FIELDS: [&str; 7] = [
    "returns",
    "details",
    "in brief",
    "missing values",
    "common mistake",
    "coming from",
    "related",
];

/// The fields of a page written in Zeff that hold code, output, names or a bibliography.
const ZEFF_CODE_FIELDS: [&str; 5] = [
    "mistake call",
    "mistake prints",
    "see also",
    "reference",
    "references",
];

/// The label of a line of a page written in Zeff, as the registry reads it
/// (`kernel/zeff-registry/src/source.rs`): lowercase words before a colon.
fn zeff_field(line: &str) -> Option<&str> {
    let (key, _) = line.split_once(':')?;
    let plain = !key.is_empty()
        && key == key.trim()
        && key
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == ' ')
        && !key.starts_with(|c: char| c.is_ascii_digit());
    plain.then_some(key)
}

/// The prose of the pages written in Zeff in a file: the `///` lines above each function, read
/// as the registry reads them. The first line is the summary; a line with a field's label
/// (`missing values: …`, `related: …`, an argument's `condition: …`) is one unit, its label kept
/// apart; the other lines are the description, in paragraphs. From the first line of code or the
/// first `example:` on, only the captions of the examples are prose.
pub fn zeff_page_prose(text: &str) -> Vec<Unit> {
    let mut units: Vec<Unit> = Vec::new();
    let mut open: Option<Unit> = None;
    let mut first = true;
    let mut examples = false;
    let flush = |open: &mut Option<Unit>, units: &mut Vec<Unit>| {
        if let Some(unit) = open.take() {
            units.push(unit);
        }
    };
    for (at, line) in text.lines().enumerate() {
        let number = at + 1;
        let Some(doc) = line.trim_start().strip_prefix("///") else {
            flush(&mut open, &mut units);
            first = true;
            examples = false;
            continue;
        };
        let doc = doc.strip_prefix(' ').unwrap_or(doc);
        let trimmed = doc.trim();
        if first {
            first = false;
            if !trimmed.is_empty() {
                units.push(Unit::new(number, trimmed, false));
            }
            continue;
        }
        let field = zeff_field(trimmed);
        if field == Some("example") {
            flush(&mut open, &mut units);
            examples = true;
            let mut unit = Unit::new(number, trimmed["example:".len()..].trim(), false);
            unit.label = "example:".to_string();
            units.push(unit);
            continue;
        }
        if examples || trimmed.starts_with('>') {
            flush(&mut open, &mut units);
            examples = true;
            continue;
        }
        if trimmed.is_empty() {
            flush(&mut open, &mut units);
            continue;
        }
        if let Some(key) = field {
            let rest = trimmed[key.len() + 1..].trim();
            let argument = argument_label(trimmed).is_some();
            if ZEFF_CODE_FIELDS.contains(&key) || key == "coming from" && rest.contains('|') {
                flush(&mut open, &mut units);
                continue;
            }
            if ZEFF_PROSE_FIELDS.contains(&key) || argument {
                flush(&mut open, &mut units);
                let mut unit = Unit::new(number, rest, false);
                unit.label = format!("{key}:");
                units.push(unit);
                continue;
            }
        }
        match open.as_mut() {
            Some(unit) => unit.join(number, trimmed),
            None => open = Some(Unit::new(number, trimmed, false)),
        }
    }
    flush(&mut open, &mut units);
    units
}

/// The comments of a script, each run of comment lines a paragraph; a comment that holds code
/// (indented by four spaces or more after its `//`) and a section heading (`// # 2. Describe`,
/// kept as a title) are told apart.
pub fn script_comments(text: &str) -> Vec<Unit> {
    let mut units: Vec<Unit> = Vec::new();
    let mut open: Option<Unit> = None;
    for (at, line) in text.lines().enumerate() {
        let number = at + 1;
        let comment = line
            .trim_start()
            .strip_prefix("//")
            .filter(|_| !line.trim_start().starts_with("///"));
        let Some(comment) = comment else {
            if let Some(unit) = open.take() {
                units.push(unit);
            }
            // A comment at the end of a line of code.
            if let Some((_, after)) = line.split_once(" // ") {
                units.push(Unit::new(number, after.trim(), false));
            }
            continue;
        };
        let body = comment.strip_prefix(' ').unwrap_or(comment);
        if body.trim().is_empty() || body.starts_with("    ") {
            if let Some(unit) = open.take() {
                units.push(unit);
            }
            continue;
        }
        if let Some(title) = body.strip_prefix("# ") {
            if let Some(unit) = open.take() {
                units.push(unit);
            }
            units.push(Unit::new(number, title.trim(), true));
            continue;
        }
        match open.as_mut() {
            Some(unit) => unit.join(number, body.trim()),
            None => open = Some(Unit::new(number, body.trim(), false)),
        }
    }
    if let Some(unit) = open {
        units.push(unit);
    }
    units
}

/// The kinds a message line starts with, as the engine prints them.
const MESSAGE_KINDS: [&str; 6] = [
    "error",
    "warning",
    "note",
    "= help:",
    "= note:",
    "= warning:",
];

/// The messages in a stored output or a page's examples: the lines that start with a message's
/// kind (`error[Z0203]: `, `warning: `, `note: `, `= help: `), each with its kind as its label,
/// and the labels written under the marks that point into the script (`  |  ^^^ not a number`),
/// each with its gutter and marks as its label.
pub fn messages(text: &str) -> Vec<Unit> {
    let mut found = Vec::new();
    for (at, line) in text.lines().enumerate() {
        let mut body = line.trim_start();
        for prefix in ["///", "mistake prints:"] {
            body = body.strip_prefix(prefix).unwrap_or(body).trim_start();
        }
        if let Some(label) = mark_label(body) {
            let mut unit = Unit::new(at + 1, body[label..].trim_end(), false);
            unit.label = body[..label].to_string();
            found.push(unit);
            continue;
        }
        let Some(kind) = MESSAGE_KINDS.iter().find(|k| body.starts_with(**k)) else {
            continue;
        };
        let rest = &body[kind.len()..];
        let label = if kind.starts_with('=') {
            Some(kind.len() + 1)
        } else if let Some(code) = rest.strip_prefix('[') {
            code.find("]: ")
                .filter(|&close| close == 5 && code[1..close].chars().all(|c| c.is_ascii_digit()))
                .map(|close| kind.len() + close + 4)
        } else {
            rest.starts_with(": ").then_some(kind.len() + 2)
        };
        let Some(label) = label.filter(|l| *l <= body.len()) else {
            continue;
        };
        let mut unit = Unit::new(at + 1, body[label..].trim_end(), false);
        unit.label = body[..label].to_string();
        found.push(unit);
    }
    found
}

/// Where the text of a line of marks starts: a gutter `|`, then a run of `^` or `-` under the
/// script, then a space and the words that say what is marked.
fn mark_label(body: &str) -> Option<usize> {
    let after_gutter = body.strip_prefix('|')?;
    let marks_at = body.len() - after_gutter.trim_start().len();
    let marks = &body[marks_at..];
    let run = marks.len() - marks.trim_start_matches(['^', '-']).len();
    if run == 0 || !marks[run..].starts_with(' ') {
        return None;
    }
    let text_at = marks_at + run + 1;
    body[text_at..]
        .chars()
        .next()
        .filter(|c| c.is_alphabetic() || *c == '`')
        .map(|_| text_at)
}

// ----- reading a sentence -----

/// The text with each span of code in backticks put as one word, `CODE`, so that nothing in
/// code is taken for punctuation; the length of each piece is kept, so that offsets still point
/// into the text as written.
fn masked(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut inside = false;
    for c in text.chars() {
        if c == '`' {
            inside = !inside;
            out.push('`');
        } else if inside {
            // A letter of the same length, so that offsets still match.
            for _ in 0..c.len_utf8() {
                out.push('x');
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Words after which a full stop does not end a sentence.
const ABBREVIATIONS: [&str; 14] = [
    "e.g", "i.e", "cf", "vs", "etc", "al", "no", "fig", "eq", "p", "pp", "vol", "ed", "approx",
];

/// The sentences of a text, each with its offset: a full stop, a question or an exclamation mark
/// followed by a space ends one, unless it closes an abbreviation or an initial.
pub fn sentences(text: &str) -> Vec<(usize, String)> {
    let plain = masked(text);
    let bytes = plain.as_bytes();
    let mut found = Vec::new();
    let mut start = 0;
    for (at, c) in plain.char_indices() {
        if !matches!(c, '.' | '?' | '!') {
            continue;
        }
        let next = at + 1;
        if next < bytes.len() && bytes[next] != b' ' {
            continue;
        }
        let before = &plain[start..at];
        let word = before
            .rsplit(|c: char| c.is_whitespace() || c == '(')
            .next()
            .unwrap_or("")
            .to_lowercase();
        let initial = word.chars().count() == 1 && word.chars().all(char::is_alphabetic);
        if c == '.' && (ABBREVIATIONS.contains(&word.as_str()) || initial) {
            continue;
        }
        let sentence = text[start..next].trim();
        if !sentence.is_empty() {
            found.push((
                start + (text[start..].len() - text[start..].trim_start().len()),
                sentence.to_string(),
            ));
        }
        start = next;
    }
    let rest = text[start..].trim();
    if !rest.is_empty() {
        found.push((
            start + (text[start..].len() - text[start..].trim_start().len()),
            rest.to_string(),
        ));
    }
    found
}

/// The words of a sentence: the pieces between spaces that hold a letter or a digit, a span of
/// code counting as one.
fn words(sentence: &str) -> usize {
    masked(sentence)
        .split_whitespace()
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .count()
}

/// The semicolons of a sentence outside code and outside brackets.
fn semicolons(sentence: &str) -> usize {
    let mut depth = 0usize;
    let mut found = 0;
    for c in masked(sentence).chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            ';' if depth == 0 => found += 1,
            _ => {}
        }
    }
    found
}

/// The colons of a sentence that are punctuation: outside code, followed by a space or ending it.
fn colons(sentence: &str) -> usize {
    let plain = masked(sentence);
    let chars: Vec<char> = plain.chars().collect();
    (0..chars.len())
        .filter(|&i| chars[i] == ':' && chars.get(i + 1).is_none_or(|c| c.is_whitespace()))
        .count()
}

/// The private words a sentence uses, as written.
fn private_words(sentence: &str) -> Vec<String> {
    masked(sentence)
        .split(|c: char| !c.is_alphanumeric() && c != '-')
        .filter(|w| PRIVATE.contains(&w.to_lowercase().as_str()))
        .map(str::to_string)
        .collect()
}

/// The rules a sentence of prose breaks.
pub fn sentence_rules(sentence: &str) -> Vec<Rule> {
    let plain = masked(sentence);
    let mut rules = Vec::new();
    if plain.contains(" · ") {
        rules.push(Rule::RaisedDot);
    }
    if plain.contains('→') || plain.contains('⇒') || plain.contains('←') {
        rules.push(Rule::Arrow);
    }
    if semicolons(sentence) > 0 {
        rules.push(Rule::Semicolon);
    }
    if colons(sentence) > 1 {
        rules.push(Rule::SecondColon);
    }
    let count = words(sentence);
    if count > LONGEST {
        rules.push(Rule::LongSentence(count));
    }
    for word in private_words(sentence) {
        rules.push(Rule::PrivateWord(word));
    }
    rules
}

/// The rules a title breaks: a long dash, where the style writes a colon, a raised dot and an arrow.
pub fn title_rules(title: &str) -> Vec<Rule> {
    let plain = masked(title);
    let mut rules = Vec::new();
    if plain.contains('—') {
        rules.push(Rule::DashInTitle);
    }
    if plain.contains(" · ") {
        rules.push(Rule::RaisedDot);
    }
    if plain.contains('→') {
        rules.push(Rule::Arrow);
    }
    rules
}

/// The findings in the units of one file.
pub fn findings(area: Area, path: &str, units: &[Unit]) -> Vec<Finding> {
    let mut found = Vec::new();
    for unit in units {
        if unit.title {
            for rule in title_rules(&unit.text) {
                found.push(Finding {
                    area,
                    path: path.to_string(),
                    line: unit.line,
                    rule,
                    text: unit.text.clone(),
                });
            }
            continue;
        }
        for (offset, sentence) in sentences(&unit.text) {
            for rule in sentence_rules(&sentence) {
                found.push(Finding {
                    area,
                    path: path.to_string(),
                    line: unit.line_at(offset),
                    rule,
                    text: if offset == 0 && !unit.label.is_empty() && area == Area::Messages {
                        format!("{}{sentence}", unit.label)
                    } else {
                        sentence.clone()
                    },
                });
            }
        }
    }
    found
}

// ----- the exceptions -----

/// A place left in its form on purpose: where, by which rule, a part of the sentence that marks
/// it, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exception {
    pub path: String,
    pub rule: String,
    pub part: String,
    pub why: String,
    pub line: usize,
}

/// Reads the exceptions file: one to a line, `path | rule | part of the sentence | reason`, the
/// path `messages` for a message; blank lines and lines starting `#` are comments.
pub fn exceptions(text: &str) -> Result<Vec<Exception>, String> {
    let mut found = Vec::new();
    for (at, line) in text.lines().enumerate() {
        let line_number = at + 1;
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = trimmed.split(" | ").map(str::trim).collect();
        let [path, rule, part, why] = fields[..] else {
            return Err(format!(
                "line {line_number} of the exceptions is not `path | rule | part | reason`"
            ));
        };
        let known = [
            Rule::DashInTitle,
            Rule::RaisedDot,
            Rule::Arrow,
            Rule::Semicolon,
            Rule::SecondColon,
            Rule::LongSentence(0),
            Rule::PrivateWord(String::new()),
        ];
        if !known.iter().any(|r| r.name() == rule) {
            return Err(format!(
                "line {line_number} of the exceptions names no rule: `{rule}`"
            ));
        }
        if part.is_empty() || why.is_empty() {
            return Err(format!(
                "line {line_number} of the exceptions needs a part of the sentence and a reason"
            ));
        }
        found.push(Exception {
            path: path.to_string(),
            rule: rule.to_string(),
            part: part.to_string(),
            why: why.to_string(),
            line: line_number,
        });
    }
    Ok(found)
}

fn excused(finding: &Finding, exception: &Exception) -> bool {
    let place = if finding.area == Area::Messages {
        "messages"
    } else {
        finding.path.as_str()
    };
    exception.path == place
        && exception.rule == finding.rule.name()
        && finding.text.contains(&exception.part)
}

/// The findings no exception covers, and the exceptions that cover nothing.
pub fn apply(found: Vec<Finding>, excepted: &[Exception]) -> (Vec<Finding>, Vec<Exception>) {
    let mut used = vec![false; excepted.len()];
    let mut left = Vec::new();
    for finding in found {
        let mut covered = false;
        for (i, exception) in excepted.iter().enumerate() {
            if excused(&finding, exception) {
                used[i] = true;
                covered = true;
            }
        }
        if !covered {
            left.push(finding);
        }
    }
    let stale = excepted
        .iter()
        .zip(used)
        .filter(|(_, used)| !used)
        .map(|(exception, _)| exception.clone())
        .collect();
    (left, stale)
}

// ----- the messages, made one place each -----

/// A message's wording with its numbers and the code it quotes put aside: the key under which
/// its stored copies are one place.
fn wording(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '`' {
            // A span of code, whatever it holds, is one mark.
            i += 1;
            while i < chars.len() && chars[i] != '`' {
                i += 1;
            }
            out.push_str("`C`");
            i += 1;
        } else if c.is_ascii_digit() {
            // A number, with its thousands' commas and its decimals.
            while i < chars.len()
                && (chars[i].is_ascii_digit()
                    || matches!(chars[i], ',' | '.')
                        && chars.get(i + 1).is_some_and(char::is_ascii_digit))
            {
                i += 1;
            }
            out.push('N');
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// The findings in messages, one for each wording and rule, with the first file that stores
/// it and how many copies there are.
pub fn one_per_wording(found: Vec<Finding>) -> Vec<(Finding, usize)> {
    let mut kept: BTreeMap<(String, Rule), (Finding, usize)> = BTreeMap::new();
    for finding in found {
        let key = (wording(&finding.text), finding.rule.clone());
        kept.entry(key)
            .and_modify(|(_, copies)| *copies += 1)
            .or_insert((finding, 1));
    }
    let mut out: Vec<(Finding, usize)> = kept.into_values().collect();
    out.sort_by(|a, b| (&a.0.path, a.0.line).cmp(&(&b.0.path, b.0.line)));
    out
}

// ----- the files -----

/// Every file under `folder` whose name ends in one of `endings`, the build folders aside, as
/// paths relative to `root`.
fn files(root: &Path, folder: &str, endings: &[&str], found: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(root.join(folder)) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let relative = format!("{folder}/{name}");
        if entry.path().is_dir() {
            if !matches!(name.as_str(), "target" | "node_modules" | "fuzz")
                && !name.starts_with('.')
            {
                files(root, &relative, endings, found);
            }
        } else if endings.iter().any(|e| name.ends_with(e)) {
            found.push(relative);
        }
    }
}

/// The help pages: of the functions (in Markdown and in Zeff), of the methods, of the language
/// and of the diagnostic codes.
fn help_pages(root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut packages = Vec::new();
    files(root, "packages", &[".md", ".zeff"], &mut packages);
    found.extend(
        packages
            .into_iter()
            .filter(|p| p.contains("/help/") || p.contains("/functions/")),
    );
    for folder in ["methods", "language_pages", "codes"] {
        files(
            root,
            &format!("crates/zeff-engine/{folder}"),
            &[".md"],
            &mut found,
        );
    }
    found.sort();
    found
}

/// The front pages: the README, the comments of the specification's sample script, and the
/// release notes from 0.11.0 on.
fn front_pages(root: &Path) -> Vec<String> {
    let mut found = vec![
        "README.md".to_string(),
        "docs/spec/zeff_samples.zeff".to_string(),
    ];
    let mut notes = Vec::new();
    files(root, "docs/releases", &["-notes.md"], &mut notes);
    for note in notes {
        let version = note
            .trim_start_matches("docs/releases/")
            .trim_end_matches("-notes.md");
        let parts: Vec<u32> = version.split('.').filter_map(|p| p.parse().ok()).collect();
        if parts.len() == 3 && (parts[0], parts[1]) >= (0, 11) {
            found.push(note);
        }
    }
    found.sort();
    found
}

/// The outputs the tests store: the snapshot files and the samples' expected outputs.
fn stored_outputs(root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for folder in ["crates", "packages", "kernel", "tools"] {
        files(root, folder, &[".snap"], &mut found);
    }
    let mut samples = Vec::new();
    files(root, "samples", &[".txt"], &mut samples);
    found.extend(samples.into_iter().filter(|p| p.contains("/expected/")));
    found.sort();
    found
}

/// How many files of each kind were read.
#[derive(Clone, Copy, Debug, Default)]
pub struct Read {
    pub stored_outputs: usize,
    pub help_pages: usize,
    pub front_pages: usize,
}

/// The fewest files of each kind the workspace holds: fewer means the folders moved and the
/// check would read less than it should, which it refuses to do quietly.
const FEWEST: Read = Read {
    stored_outputs: 800,
    help_pages: 500,
    front_pages: 2,
};

/// Every finding of the workspace at `root`, and how many files were read.
pub fn gather(root: &Path) -> std::io::Result<(Vec<Finding>, Read)> {
    let read = |path: &str| std::fs::read_to_string(root.join(path));
    let mut found = Vec::new();
    let mut messages_found = Vec::new();
    let counted = Read {
        stored_outputs: stored_outputs(root).len(),
        help_pages: help_pages(root).len(),
        front_pages: front_pages(root).len(),
    };
    for path in stored_outputs(root) {
        messages_found.extend(findings(Area::Messages, &path, &messages(&read(&path)?)));
    }
    for path in help_pages(root) {
        let text = read(&path)?;
        messages_found.extend(findings(Area::Messages, &path, &messages(&text)));
        let units = if path.ends_with(".zeff") {
            zeff_page_prose(&text)
        } else {
            markdown_prose(&text)
        };
        found.extend(findings(Area::HelpPages, &path, &units));
    }
    for path in front_pages(root) {
        let text = read(&path)?;
        let units = if path.ends_with(".zeff") {
            script_comments(&text)
        } else {
            markdown_prose(&text)
        };
        found.extend(findings(Area::FrontPages, &path, &units));
    }
    found.extend(messages_found);
    Ok((found, counted))
}

/// The text of a finding as a line of the report: shortened to about a line of a terminal.
fn shortened(text: &str) -> String {
    const WIDTH: usize = 160;
    if text.chars().count() <= WIDTH {
        return text.to_string();
    }
    let cut: String = text.chars().take(WIDTH).collect();
    format!("{cut}…")
}

pub fn check() -> ExitCode {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (found, counted) = match gather(&root) {
        Ok(found) => found,
        Err(error) => {
            eprintln!("could not read the workspace: {error}");
            return ExitCode::from(2);
        }
    };
    if counted.stored_outputs < FEWEST.stored_outputs
        || counted.help_pages < FEWEST.help_pages
        || counted.front_pages < FEWEST.front_pages
    {
        eprintln!(
            "too few files found to read ({} stored outputs, {} help pages, {} front pages): have the folders moved?",
            counted.stored_outputs, counted.help_pages, counted.front_pages
        );
        return ExitCode::from(2);
    }
    let listed = match std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("style-exceptions.txt"),
    )
    .map_err(|error| error.to_string())
    .and_then(|text| exceptions(&text))
    {
        Ok(listed) => listed,
        Err(error) => {
            eprintln!("style-exceptions.txt: {error}");
            return ExitCode::from(2);
        }
    };
    let (left, stale) = apply(found, &listed);
    let (in_messages, elsewhere): (Vec<Finding>, Vec<Finding>) =
        left.into_iter().partition(|f| f.area == Area::Messages);
    let in_messages = one_per_wording(in_messages);

    let mut counts: BTreeMap<Area, BTreeMap<&'static str, usize>> = BTreeMap::new();
    for finding in in_messages.iter().map(|(f, _)| f).chain(&elsewhere) {
        *counts
            .entry(finding.area)
            .or_default()
            .entry(finding.rule.name())
            .or_default() += 1;
    }
    for (finding, copies) in &in_messages {
        let stored = if *copies > 1 {
            format!(" ({copies} stored copies)")
        } else {
            String::new()
        };
        println!(
            "{}:{}: {}{stored}: {}",
            finding.path,
            finding.line,
            finding.rule.described(),
            shortened(&finding.text)
        );
    }
    for finding in &elsewhere {
        println!(
            "{}:{}: {}: {}",
            finding.path,
            finding.line,
            finding.rule.described(),
            shortened(&finding.text)
        );
    }
    for exception in &stale {
        println!(
            "style-exceptions.txt:{}: no place needs this exception any more: {} | {} | {}",
            exception.line, exception.path, exception.rule, exception.part
        );
    }
    println!();
    println!(
        "read {} stored outputs, {} help pages and {} front pages",
        counted.stored_outputs, counted.help_pages, counted.front_pages
    );
    let mut total = 0;
    let mut refused = 0;
    for (area, rules) in &counts {
        let sum: usize = rules.values().sum();
        total += sum;
        if REFUSED.contains(area) {
            refused += sum;
        }
        let each: Vec<String> = rules
            .iter()
            .map(|(rule, n)| format!("{n} {rule}"))
            .collect();
        println!("{}: {sum} places ({})", area.name(), each.join(", "));
    }
    let by_area: Vec<String> = [Area::Messages, Area::HelpPages, Area::FrontPages]
        .iter()
        .map(|area| {
            let sum: usize = counts.get(area).map_or(0, |rules| rules.values().sum());
            format!("{} {sum}", area.name())
        })
        .collect();
    let refusing = !stale.is_empty() && !REFUSED.is_empty() || refused > 0;
    println!(
        "house style: {total} places to read ({}); {} exceptions, {} of them no longer needed; {}",
        by_area.join(", "),
        listed.len(),
        stale.len(),
        if REFUSED.is_empty() {
            "reported, nothing refused yet".to_string()
        } else {
            let names: Vec<&str> = REFUSED.iter().map(|a| a.name()).collect();
            match names.split_last() {
                Some((last, rest)) if !rest.is_empty() => {
                    format!("refused in {} and {last}", rest.join(", "))
                }
                _ => format!("refused in {}", names.join("")),
            }
        }
    );
    if refusing {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELP_PAGE: &str = "# where

## Summary
Keep the rows where a condition is true

## Description
Returns the rows for which `condition` is `true`; rows where it is `NA` are dropped and
counted.

## Arguments
- data: The frame to filter.
- condition: An expression such as `x: 1`: true or false in every row: a Bool.

## A common mistake
Joining two conditions with `&`:

> dataset(wages).where(wage > 20 & hours > 40)
error[Z0315]: `&` is not used in Zeff; ever
  = help: write `&&` for and

Write `&&`; it is Zeff.

## Coming from R or Stata
| d.where(a) | subset(d, a); x | keep if a; y |

In R; in Stata.

## References
Cox, D. R. (1972). Regression models; life tables. Journal 34: 187–220.

## See also
select; drop

## Examples
// The rows that meet a condition; the note counts the rest.
> wages.where(wage > 100)
frame: 3 rows × 3 variables; panel

      worker   year
  1       56   2013
note: 211 rows dropped; `x` lists them (line 2)
";

    #[test]
    fn a_help_page_is_read_for_its_prose_alone() {
        let units = markdown_prose(HELP_PAGE);
        let texts: Vec<(&str, &str, bool)> = units
            .iter()
            .map(|u| (u.label.as_str(), u.text.as_str(), u.title))
            .collect();
        assert_eq!(
            texts,
            [
                ("", "where", true),
                ("", "Summary", true),
                ("", "Keep the rows where a condition is true", false),
                ("", "Description", true),
                (
                    "",
                    "Returns the rows for which `condition` is `true`; rows where it is `NA` are dropped and counted.",
                    false
                ),
                ("", "Arguments", true),
                ("data: ", "The frame to filter.", false),
                (
                    "condition: ",
                    "An expression such as `x: 1`: true or false in every row: a Bool.",
                    false
                ),
                ("", "A common mistake", true),
                ("", "Joining two conditions with `&`:", false),
                ("", "Write `&&`; it is Zeff.", false),
                ("", "Coming from R or Stata", true),
                ("", "In R; in Stata.", false),
                ("", "References", true),
                ("", "See also", true),
                ("", "Examples", true),
                (
                    "",
                    "The rows that meet a condition; the note counts the rest.",
                    false
                ),
            ]
        );
        // A paragraph joined from two lines knows the line of each of its sentences.
        let description = &units[4];
        assert_eq!((description.line, description.line_at(90)), (7, 8));
    }

    #[test]
    fn the_findings_of_a_help_page() {
        let found = findings(Area::HelpPages, "where.md", &markdown_prose(HELP_PAGE));
        let seen: Vec<(usize, &str)> = found.iter().map(|f| (f.line, f.rule.name())).collect();
        assert_eq!(
            seen,
            [
                (7, "semicolon"),
                (12, "second colon"),
                (21, "semicolon"),
                (26, "semicolon"),
                (35, "semicolon"),
            ]
        );
    }

    #[test]
    fn the_messages_of_a_stored_output_or_a_page() {
        let units = messages(HELP_PAGE);
        let seen: Vec<(usize, &str, &str)> = units
            .iter()
            .map(|u| (u.line, u.label.as_str(), u.text.as_str()))
            .collect();
        assert_eq!(
            seen,
            [
                (18, "error[Z0315]: ", "`&` is not used in Zeff; ever"),
                (19, "= help: ", "write `&&` for and"),
                (41, "note: ", "211 rows dropped; `x` lists them (line 2)"),
            ]
        );
        // A page in Zeff quotes them after its field; a line that only looks like one is not one.
        let zeff = "/// mistake prints: warning[W0201]: 3 rows; skipped (line 2)\nnote that this is prose\nerror[Z12]: not a code\nwarning: plain: two\n";
        let seen: Vec<String> = messages(zeff)
            .iter()
            .map(|u| format!("{}{}", u.label, u.text))
            .collect();
        assert_eq!(
            seen,
            [
                "warning[W0201]: 3 rows; skipped (line 2)",
                "warning: plain: two"
            ]
        );
    }

    #[test]
    fn the_words_under_the_marks_are_read_as_a_message() {
        let found = messages(
            "error[Z0601]: no such file\n  |\n3 | import(\"a.csv\")\n  |        ^^^^^^^ not a file; check the name\n",
        );
        let words: Vec<&str> = found.iter().map(|u| u.text.as_str()).collect();
        assert_eq!(words, ["no such file", "not a file; check the name"]);
        assert_eq!(found[1].label.trim_end(), "|        ^^^^^^^");
        assert!(mark_label("|").is_none());
        assert!(mark_label("|   ^^^").is_none());
    }

    #[test]
    fn a_message_label_is_not_a_colon_of_its_sentence() {
        let found = findings(
            Area::Messages,
            "a.snap",
            &messages(
                "note: data/x.csv read as CSV: 20 rows\nnote: a: b: c\n= help: one: `two: three`\n",
            ),
        );
        let seen: Vec<(usize, &str, &str)> = found
            .iter()
            .map(|f| (f.line, f.rule.name(), f.text.as_str()))
            .collect();
        assert_eq!(seen, [(2, "second colon", "note: a: b: c")]);
    }

    const ZEFF_PAGE: &str = "/// Stop if a condition is false.
///
/// Checks a result: the error is Z0001; the exit code is 1.
/// When it holds the script carries on.
///
/// condition: The check: a Bool: one.
/// message: What to say when it fails.
/// returns: Nothing.
/// missing values: A condition that is `NA` stops the script.
/// mistake call: assert(d[\"x\"] > 0; 1)
/// mistake prints: error[Z0203]: `assert` needs one Bool; here a column
/// coming from: assert(n == 3) | stopifnot(n == 3) | assert _N == 3
/// coming from: Stata's `assert` checks every row; here the condition is one Bool.
/// related: To stop without a condition, use `error`.
/// see also: error; warn
/// example: A check that holds; nothing is printed.
/// > assert(1 + 1 == 2, \"fine\")
/// frame: 3 rows × 3 variables; panel
/// held: not a field
fn assert(condition: Bool, message: Str) -> Nothing {
    // a comment; not a page
}
";

    #[test]
    fn a_page_written_in_zeff_is_read_for_its_prose_alone() {
        let units = zeff_page_prose(ZEFF_PAGE);
        let seen: Vec<(usize, &str, &str)> = units
            .iter()
            .map(|u| (u.line, u.label.as_str(), u.text.as_str()))
            .collect();
        assert_eq!(
            seen,
            [
                (1, "", "Stop if a condition is false."),
                (
                    3,
                    "",
                    "Checks a result: the error is Z0001; the exit code is 1. When it holds the script carries on."
                ),
                (6, "condition:", "The check: a Bool: one."),
                (7, "message:", "What to say when it fails."),
                (8, "returns:", "Nothing."),
                (
                    9,
                    "missing values:",
                    "A condition that is `NA` stops the script."
                ),
                (
                    13,
                    "coming from:",
                    "Stata's `assert` checks every row; here the condition is one Bool."
                ),
                (14, "related:", "To stop without a condition, use `error`."),
                (16, "example:", "A check that holds; nothing is printed."),
            ]
        );
        let found = findings(Area::HelpPages, "assert.zeff", &units);
        let seen: Vec<(usize, &str)> = found.iter().map(|f| (f.line, f.rule.name())).collect();
        assert_eq!(
            seen,
            [
                (3, "semicolon"),
                (6, "second colon"),
                (13, "semicolon"),
                (16, "semicolon")
            ]
        );
    }

    #[test]
    fn the_comments_of_a_script() {
        let script = "// zeff_samples.zeff: sample code; valid
//
// Project setup:
//     zeff new schooling        creates zeff.toml; and data/
//
// # 1. Import — and clean
let w = import(\"x.csv\")   // read it; once
/// a page, not a comment; left
";
        let units = script_comments(script);
        let seen: Vec<(usize, &str, bool)> = units
            .iter()
            .map(|u| (u.line, u.text.as_str(), u.title))
            .collect();
        assert_eq!(
            seen,
            [
                (1, "zeff_samples.zeff: sample code; valid", false),
                (3, "Project setup:", false),
                (6, "1. Import — and clean", true),
                (7, "read it; once", false),
            ]
        );
        let found = findings(Area::FrontPages, "s.zeff", &units);
        let seen: Vec<(usize, &str)> = found.iter().map(|f| (f.line, f.rule.name())).collect();
        assert_eq!(
            seen,
            [
                (1, "semicolon"),
                (6, "long dash in a title"),
                (7, "semicolon")
            ]
        );
    }

    #[test]
    fn sentences_end_at_a_stop_but_not_after_an_abbreviation_or_an_initial() {
        let text =
            "Cox, D. R. wrote it, e.g. in 1972. Is it so? Yes! See section 3.8 and `a. B`. Last";
        let seen: Vec<String> = sentences(text).into_iter().map(|(_, s)| s).collect();
        assert_eq!(
            seen,
            [
                "Cox, D. R. wrote it, e.g. in 1972.",
                "Is it so?",
                "Yes!",
                "See section 3.8 and `a. B`.",
                "Last"
            ]
        );
        let offsets: Vec<usize> = sentences(text).into_iter().map(|(at, _)| at).collect();
        assert_eq!(offsets, [0, 35, 45, 50, 78]);
    }

    #[test]
    fn colons_count_where_they_are_punctuation() {
        assert_eq!(
            colons("note: read zeff:sleep.csv at 10:30 from https://x.org: done"),
            2
        );
        assert_eq!(colons("`a: b` and `c: d`: one"), 1);
        assert_eq!(colons("ends with a colon:"), 1);
    }

    #[test]
    fn semicolons_count_between_clauses_and_not_inside_brackets() {
        assert_eq!(semicolons("one; two"), 1);
        assert_eq!(semicolons("(Cox 1972; Rubin 1974) and [a; b]"), 0);
        assert_eq!(semicolons("`a; b` and then"), 0);
    }

    #[test]
    fn a_sentence_over_forty_words_is_long() {
        let forty = vec!["word"; 40].join(" ");
        assert_eq!(sentence_rules(&format!("{forty}.")), []);
        assert_eq!(
            sentence_rules(&format!("{forty} `one(span, of, code)` — ×.")),
            [Rule::LongSentence(41)]
        );
    }

    #[test]
    fn the_private_words_are_found_whole() {
        assert_eq!(
            sentence_rules(
                "The value held in the file, Shipped and mended; a holder, `held`, unheld."
            ),
            [
                Rule::Semicolon,
                Rule::PrivateWord("held".to_string()),
                Rule::PrivateWord("Shipped".to_string()),
                Rule::PrivateWord("mended".to_string()),
            ]
        );
    }

    #[test]
    fn marks_in_running_text_and_in_titles() {
        assert_eq!(sentence_rules("a · b → c"), [Rule::RaisedDot, Rule::Arrow]);
        assert_eq!(sentence_rules("`a · b → c` and a·b"), []);
        assert_eq!(
            title_rules("W0101 — a binding hides a function"),
            [Rule::DashInTitle]
        );
        assert_eq!(title_rules("The Kolmogorov–Smirnov test"), []);
    }

    #[test]
    fn an_exception_covers_its_place_and_one_that_covers_nothing_is_reported() {
        let listed = exceptions(
            "# comment\n\nreg.md | raised dot | G/(G − 1) · (n | a product in a formula\nmessages | semicolon | rows dropped; | its two facts\nold.md | arrow | gone | was needed once\n",
        )
        .unwrap();
        assert_eq!(listed.len(), 3);
        let found = vec![
            Finding {
                area: Area::HelpPages,
                path: "reg.md".to_string(),
                line: 3,
                rule: Rule::RaisedDot,
                text: "the adjustment G/(G − 1) · (n − 1)/(n − k)".to_string(),
            },
            Finding {
                area: Area::Messages,
                path: "a.snap".to_string(),
                line: 9,
                rule: Rule::Semicolon,
                text: "note: 3 rows dropped; listed".to_string(),
            },
            Finding {
                area: Area::HelpPages,
                path: "glm.md".to_string(),
                line: 4,
                rule: Rule::RaisedDot,
                text: "G/(G − 1) · (n".to_string(),
            },
        ];
        let (left, stale) = apply(found, &listed);
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].path, "glm.md");
        assert_eq!(stale.len(), 1);
        assert_eq!(stale[0].path, "old.md");
        assert!(exceptions("a.md | no such rule | x | y\n").is_err());
        assert!(exceptions("a.md | semicolon | x\n").is_err());
    }

    #[test]
    fn every_area_is_refused() {
        for area in [Area::Messages, Area::HelpPages, Area::FrontPages] {
            assert!(REFUSED.contains(&area), "{} are not refused", area.name());
        }
    }

    #[test]
    fn copies_of_a_message_are_one_place() {
        let finding = |path: &str, text: &str| Finding {
            area: Area::Messages,
            path: path.to_string(),
            line: 1,
            rule: Rule::Semicolon,
            text: text.to_string(),
        };
        let kept = one_per_wording(vec![
            finding(
                "b.snap",
                "note: 211 rows dropped where `wage > 100` was NA; listed (line 2)",
            ),
            finding(
                "a.snap",
                "note: 3 rows dropped where `x` was NA; listed (line 14)",
            ),
            finding("c.snap", "note: 3 rows kept; listed (line 1)"),
        ]);
        let seen: Vec<(&str, usize)> = kept.iter().map(|(f, n)| (f.path.as_str(), *n)).collect();
        assert_eq!(seen, [("b.snap", 2), ("c.snap", 1)]);
    }
}
