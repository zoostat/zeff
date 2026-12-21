//! The printed help page (Engine and Project Specification, section 9.1; the layout of
//! `docs/spec/zeff_help_examples.md`).
//!
//! ```text
//! where: Keep the rows where a condition is true                   data, tier 1, since 0.2.0, 1.0, exact
//!
//! USAGE
//!     data.where(condition)
//!
//! DESCRIPTION
//!     ...
//! ```
//!
//! The header line is [`PAGE_WIDTH`] columns wide, with the availability at its right end; text
//! is wrapped at [`TEXT_WIDTH`] columns.

use crate::catalogue::CatalogueRow;
use crate::help::{Block, HelpDoc};
use crate::shared::shared_argument;
use crate::spec::{FunctionSpec, Rest};

/// The width of the header line, as the examples of section 9.1 have it.
pub const PAGE_WIDTH: usize = 118;
/// The column at which text is wrapped.
pub const TEXT_WIDTH: usize = 108;
const INDENT: &str = "    ";

fn width(text: &str) -> usize {
    text.chars().count()
}

/// Greedy wrapping on spaces; a word longer than the width stands alone on its line.
pub(crate) fn wrap_text(
    text: &str,
    first_indent: &str,
    rest_indent: &str,
    max: usize,
) -> Vec<String> {
    wrap(text, first_indent, rest_indent, max)
}

fn wrap(text: &str, first_indent: &str, rest_indent: &str, max: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = first_indent.to_string();
    let mut line_has_words = false;
    for word in text.split_whitespace() {
        let candidate = if line_has_words {
            width(&line) + 1 + width(word)
        } else {
            width(&line) + width(word)
        };
        if line_has_words && candidate > max {
            lines.push(line);
            line = format!("{rest_indent}{word}");
        } else {
            if line_has_words {
                line.push(' ');
            }
            line.push_str(word);
        }
        line_has_words = true;
    }
    if line_has_words {
        lines.push(line);
    }
    lines
}

pub(crate) fn blocks(out: &mut String, blocks: &[Block]) {
    for (i, block) in blocks.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        match block {
            Block::Paragraph(text) => {
                for line in wrap(text, INDENT, INDENT, TEXT_WIDTH) {
                    out.push_str(&line);
                    out.push('\n');
                }
            }
            Block::Bullets(items) => {
                for item in items {
                    for line in wrap(item, "    - ", "      ", TEXT_WIDTH) {
                        out.push_str(&line);
                        out.push('\n');
                    }
                }
            }
            // A short heading inside Details: on its own line, in the margin of the text.
            Block::Heading(text) => {
                out.push_str(INDENT);
                out.push_str(text);
                out.push('\n');
            }
            // The table of Coming from R or Stata: three columns, headed, each as wide as its
            // widest cell, the Zeff call first.
            Block::Table(rows) => {
                let head = ["Zeff", "R", "Stata"];
                let widths: Vec<usize> = (0..3)
                    .map(|c| {
                        rows.iter()
                            .map(|r| width(&r[c]))
                            .chain(std::iter::once(width(head[c])))
                            .max()
                            .unwrap_or(0)
                    })
                    .collect();
                let line = |cells: [&str; 3], out: &mut String| {
                    out.push_str(INDENT);
                    for (c, cell) in cells.iter().enumerate() {
                        out.push_str(cell);
                        if c < 2 {
                            out.push_str(&" ".repeat(widths[c] - width(cell) + 3));
                        }
                    }
                    out.push('\n');
                };
                line(head, out);
                for row in rows {
                    line([&row[0], &row[1], &row[2]], out);
                }
            }
        }
    }
}

/// The run of `> ` lines of an example and what it prints, as the page shows them.
fn example_lines(out: &mut String, example: &crate::help::Example) {
    for code in &example.code {
        out.push_str(INDENT);
        out.push_str("> ");
        out.push_str(code);
        out.push('\n');
    }
    for output in &example.output {
        if !output.is_empty() {
            out.push_str(INDENT);
            out.push_str(output);
        }
        out.push('\n');
    }
}

/// A count with thousands separators, for the header of a dataset page.
pub(crate) fn count(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn heading(out: &mut String, title: &str) {
    out.push('\n');
    out.push_str(title);
    out.push('\n');
}

/// The availability as the header prints it: `data, tier 1, since 0.2.0, 1.0, exact`.
pub fn availability(row: &CatalogueRow) -> String {
    format!(
        "{}, tier {}, since {}, {}, {}",
        row.package,
        row.tier,
        row.release,
        status(row),
        row.accuracy_words()
    )
}

/// The status as the header prints it: `1.0` for a function planned for 1.0 or implemented,
/// which is part of 1.0, and otherwise the catalogue's word.
pub fn status(row: &CatalogueRow) -> &str {
    match row.status.as_str() {
        "planned" | "implemented" => "1.0",
        other => other,
    }
}

/// The first line: name and summary on the left, availability on the right.
pub fn header(spec: &FunctionSpec, doc: &HelpDoc, row: &CatalogueRow) -> String {
    header_titled(spec.name, doc, row)
}

/// The first line under another title than the bare name: `histogram of a frame`, for a
/// name that two functions share (open decision #215).
pub fn header_titled(title: &str, doc: &HelpDoc, row: &CatalogueRow) -> String {
    let left = format!("{title}: {}", doc.summary);
    let right = availability(row);
    let gap = PAGE_WIDTH
        .saturating_sub(width(&left) + width(&right))
        .max(2);
    format!("{left}{}{right}", " ".repeat(gap))
}

/// The usage as a page and a list show it. A function's is written from its signature; a
/// constant is its bare name, since it takes no parentheses; a block is what the catalogue
/// writes for it, since it is a construct of the language and no call.
pub fn usage_text(spec: &FunctionSpec, row: &CatalogueRow) -> String {
    match row.kind.as_str() {
        "constant" => spec.name.to_string(),
        "block" => row.usage.clone(),
        _ => spec.usage(),
    }
}

/// The usage, wrapped after commas with the continuation aligned under the first argument.
pub fn usage_lines(spec: &FunctionSpec, row: &CatalogueRow) -> Vec<String> {
    let usage = usage_text(spec, row);
    if width(&usage) + INDENT.len() <= TEXT_WIDTH {
        return vec![format!("{INDENT}{usage}")];
    }
    let open = usage.find('(').map_or(0, |p| p + 1);
    let rest_indent = " ".repeat(INDENT.len() + open);
    let mut lines = Vec::new();
    let mut line = INDENT.to_string();
    for (i, piece) in usage.split(", ").enumerate() {
        if i == 0 {
            line.push_str(piece);
        } else if width(&line) + 2 + width(piece) > TEXT_WIDTH {
            line.push(',');
            lines.push(line);
            line = format!("{rest_indent}{piece}");
        } else {
            line.push_str(", ");
            line.push_str(piece);
        }
    }
    lines.push(line);
    lines
}

/// One argument as the page gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArgumentRow {
    /// The parameter's name, or `...` for the open-ended arguments.
    pub name: String,
    /// Whether a call writes it with its name, `name: value`.
    pub option: bool,
    pub ty: String,
    pub default: Option<String>,
    /// Whether it means the same in every function that has it (section 7.2).
    pub shared: bool,
    /// What it is: the meaning of a shared argument, then what the page adds.
    pub meaning: String,
}

/// The arguments of a page: each parameter with its type and its text, then the open-ended
/// arguments as `...` when the function takes them.
pub fn argument_rows(spec: &FunctionSpec, doc: &HelpDoc) -> Vec<ArgumentRow> {
    let written = |key: &str| {
        doc.arguments
            .iter()
            .find(|(n, _)| n == key)
            .map_or("", |(_, t)| t.as_str())
    };
    // The words of the text, wherever the page's file breaks its lines.
    let plain = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut rows: Vec<ArgumentRow> = spec
        .params
        .iter()
        .map(|p| {
            let written = written(p.name);
            let shared = p.is_shared().then(|| shared_argument(p.name)).flatten();
            let meaning = match &shared {
                Some(s) if written.is_empty() => s.meaning.to_string(),
                Some(s) => format!("{} {written}", s.meaning),
                None => written.to_string(),
            };
            ArgumentRow {
                name: p.name.to_string(),
                option: p.option,
                ty: p.ty.to_string(),
                default: p.default.map(|d| d.to_string()),
                shared: shared.is_some(),
                meaning: plain(&meaning),
            }
        })
        .collect();
    let rest = match &spec.rest {
        Some(Rest::Values(ty)) => Some((*ty).to_string()),
        Some(Rest::Definitions(ty)) => Some(format!("name = {ty}")),
        None => None,
    };
    if let Some(ty) = rest {
        rows.push(ArgumentRow {
            name: "...".to_string(),
            option: false,
            ty,
            default: None,
            shared: false,
            meaning: plain(written("...")),
        });
    }
    rows
}

/// The ARGUMENTS part.
fn arguments(out: &mut String, spec: &FunctionSpec, doc: &HelpDoc) {
    heading(out, "ARGUMENTS");
    let rows = argument_rows(spec, doc);
    let shown: Vec<String> = rows
        .iter()
        .map(|row| {
            if row.option {
                format!("{}:", row.name)
            } else {
                row.name.clone()
            }
        })
        .collect();
    let column = shown.iter().map(|s| width(s)).max().unwrap_or(0).max(10) + 2;
    let hanging = " ".repeat(INDENT.len() + column);
    for (row, name) in rows.iter().zip(&shown) {
        let ty = match (row.option, &row.default) {
            (true, Some(default)) => format!("{} = {default}", row.ty),
            _ => row.ty.clone(),
        };
        let text = format!("{ty}. {}", row.meaning);
        let first = format!("{INDENT}{name}{}", " ".repeat(column - width(name)));
        let mut lines = wrap(&text, &first, &hanging, TEXT_WIDTH);
        if row.shared {
            let tag = "(shared)";
            if let Some(last) = lines.last_mut() {
                if width(last) + 2 + tag.len() <= PAGE_WIDTH {
                    let pad = PAGE_WIDTH - width(last) - tag.len();
                    last.push_str(&" ".repeat(pad));
                    last.push_str(tag);
                } else {
                    lines.push(format!("{}{tag}", " ".repeat(PAGE_WIDTH - tag.len())));
                }
            }
        }
        for line in lines {
            out.push_str(&line);
            out.push('\n');
        }
    }
}

/// The common mistake about its run: the text before it, up to a paragraph that ends in a
/// colon, and any text after it, the corrected call.
pub fn mistake_parts(doc: &HelpDoc) -> (&[Block], &[Block]) {
    match doc
        .mistake
        .iter()
        .position(|b| matches!(b, Block::Paragraph(p) if p.ends_with(':')))
    {
        Some(i) => doc.mistake.split_at(i + 1),
        None => (&doc.mistake, &[]),
    }
}

/// What a build that keeps its pages apart prints of a page whose help file it has not been
/// given (`crate::apart`; open decision #384, point 2): the header, the usage and the
/// arguments, which it has, and where the rest is.
pub fn render_kept(spec: &FunctionSpec, doc: &HelpDoc, row: &CatalogueRow) -> String {
    let mut out = header(spec, doc, row);
    out.push('\n');
    heading(&mut out, "USAGE");
    for line in usage_lines(spec, row) {
        out.push_str(&line);
        out.push('\n');
    }
    arguments(&mut out, spec, doc);
    heading(&mut out, "THE REST OF THIS PAGE");
    for line in wrap(REST_APART, INDENT, INDENT, TEXT_WIDTH) {
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// What [`render_kept`] says of the parts it has not.
pub const REST_APART: &str = "The rest of this page is in the help file of this build, which the engine has not been given yet.";

/// The whole page, without the generated method list of a result type.
pub fn render_page(spec: &FunctionSpec, doc: &HelpDoc, row: &CatalogueRow) -> String {
    render_page_with(spec, doc, row, None)
}

/// The whole page; `methods` is the list of the methods that apply to the result type the
/// function returns, grouped as the catalogue groups them (section 9.1, "Value"), which the
/// registry generates and the Value text ends with, or `None` for a function that returns no
/// result type.
pub fn render_page_with(
    spec: &FunctionSpec,
    doc: &HelpDoc,
    row: &CatalogueRow,
    methods: Option<&[(String, Vec<String>)]>,
) -> String {
    let mut out = header(spec, doc, row);
    out.push('\n');

    if !doc.in_brief.is_empty() {
        heading(&mut out, "IN BRIEF");
        blocks(&mut out, &doc.in_brief);
    }

    heading(&mut out, "USAGE");
    for line in usage_lines(spec, row) {
        out.push_str(&line);
        out.push('\n');
    }

    heading(&mut out, "DESCRIPTION");
    blocks(&mut out, &doc.description);

    arguments(&mut out, spec, doc);

    heading(&mut out, "VALUE");
    match methods {
        // The methods of the result type returned, as sentences after the written text, in the
        // shape of the `reg` page of the help examples: `Result interface: summary, coef.`
        Some(groups) => {
            let sentences = if groups.is_empty() {
                "No method applies to it in this release.".to_string()
            } else {
                groups
                    .iter()
                    .map(|(group, names)| format!("{group}: {}.", names.join(", ")))
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            let mut value = doc.value.clone();
            match value.last_mut() {
                Some(Block::Paragraph(text)) => {
                    text.push(' ');
                    text.push_str(&sentences);
                }
                _ => value.push(Block::Paragraph(sentences)),
            }
            blocks(&mut out, &value);
        }
        None => blocks(&mut out, &doc.value),
    }

    if !doc.missing_values.is_empty() {
        heading(&mut out, "MISSING VALUES");
        blocks(&mut out, &doc.missing_values);
    }

    if !doc.details.is_empty() {
        heading(&mut out, "DETAILS");
        blocks(&mut out, &doc.details);
    }

    if !spec.diagnostics.is_empty() {
        heading(&mut out, "WARNINGS AND NOTES");
        for decl in &spec.diagnostics {
            let code = if decl.code.is_empty() {
                "Note"
            } else {
                decl.code
            };
            let first = format!("{INDENT}{code:<8}");
            for line in wrap(decl.when, &first, &" ".repeat(INDENT.len() + 8), TEXT_WIDTH) {
                out.push_str(&line);
                out.push('\n');
            }
        }
    }

    if !doc.mistake.is_empty() || doc.mistake_example.is_some() {
        heading(&mut out, "A COMMON MISTAKE");
        let (before, after) = mistake_parts(doc);
        blocks(&mut out, before);
        if let Some(example) = &doc.mistake_example {
            if !before.is_empty() {
                out.push('\n');
            }
            example_lines(&mut out, example);
        }
        if !after.is_empty() {
            out.push('\n');
            blocks(&mut out, after);
        }
    }

    if !doc.coming_from.is_empty() {
        heading(&mut out, "COMING FROM R OR STATA");
        // The catalogue's equivalents first, generated, then the table and the differences.
        let equivalent = row.equivalent.trim().trim_end_matches('.');
        if !equivalent.is_empty() {
            for line in wrap(
                &format!("Equivalents: {equivalent}."),
                INDENT,
                INDENT,
                TEXT_WIDTH,
            ) {
                out.push_str(&line);
                out.push('\n');
            }
            out.push('\n');
        }
        blocks(&mut out, &doc.coming_from);
    }

    if !doc.related.is_empty() {
        heading(&mut out, "RELATED TASKS");
        blocks(&mut out, &doc.related);
    }

    heading(&mut out, "ACCURACY");
    let class = {
        let words = row.accuracy_words();
        let mut chars = words.chars();
        match chars.next() {
            Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            None => String::new(),
        }
    };
    let accuracy = match &spec.accuracy {
        Some(record) => {
            let mut text = format!("{class}: {}.", record.reference.trim_end_matches('.'));
            if let Some(run) = &record.last_run {
                text.push_str(&format!(" Last run: {}.", run.trim_end_matches('.')));
            }
            text
        }
        None => format!("{class}."),
    };
    for line in wrap(&accuracy, INDENT, INDENT, TEXT_WIDTH) {
        out.push_str(&line);
        out.push('\n');
    }

    if !doc.references.is_empty() {
        heading(&mut out, "REFERENCES");
        // Each reference from its own line, the lines after the first set further in.
        for reference in &doc.references {
            for line in wrap_text(reference, INDENT, "        ", TEXT_WIDTH) {
                out.push_str(&line);
                out.push('\n');
            }
        }
    }

    heading(&mut out, "SEE ALSO");
    for line in wrap(&doc.see_also.join(", "), INDENT, INDENT, TEXT_WIDTH) {
        out.push_str(&line);
        out.push('\n');
    }

    heading(&mut out, "EXAMPLES");
    for (i, example) in doc.examples.iter().enumerate() {
        // A caption stands above its example as a comment line, with a blank line between
        // examples once they have captions.
        if let Some(caption) = &example.caption {
            if i > 0 {
                out.push('\n');
            }
            for line in wrap(caption, "    // ", "    // ", TEXT_WIDTH) {
                out.push_str(&line);
                out.push('\n');
            }
        }
        example_lines(&mut out, example);
    }
    out
}
