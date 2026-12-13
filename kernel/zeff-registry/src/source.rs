//! A built-in function written in Zeff (Engine and Project Specification, section 9.1,
//! "Sources" and "Files"): one `.zeff` file per function in its package's `functions/` folder,
//! compiled into the engine, whose `///` lines carry the page. The registry turns those lines
//! into the Markdown a Rust-written page is written in, so that one parser and one set of checks
//! hold every page to the same contract.

/// A `.zeff` file of a package, as the package includes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZeffSource {
    pub package: &'static str,
    /// The function the file defines, which is also the file's stem.
    pub name: &'static str,
    /// The file's path from the repository root, for diagnostics (`core/functions/clamp.zeff`).
    pub file: &'static str,
    pub text: &'static str,
    /// The codes of the functions the body calls that the body cannot raise, each with the
    /// reason in one line (open decision #139): they are left off the page's "Warnings and
    /// notes", which is otherwise everything the called functions declare.
    pub cannot: &'static [(&'static str, &'static str)],
    /// The codes the body raises that no called function declares, each with when: those of
    /// its own operators and conditions (a division, an `if` on `NA`). A note, which has no
    /// code, is listed with an empty one, in either list.
    pub also: &'static [(&'static str, &'static str)],
}

/// The `key: text` line of a `///` page, with its key in lower case: a parameter's name,
/// `returns`, `details`, `reference`, `references` or `see also`.
fn key_line(line: &str) -> Option<(&str, &str)> {
    let (key, rest) = line.split_once(':')?;
    let key = key.trim();
    let plain = !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == ' ')
        && !key.starts_with(|c: char| c.is_ascii_digit());
    plain.then_some((key, rest.trim()))
}

/// A line of the examples as a page writes it: a `> statement` line, with the indent of a
/// statement continued over several lines kept as it is written after the `> `; an `example:`
/// line as the `// ` caption of the example that follows, the first and every later one; any
/// other line as it is, the output printed.
fn example_line(line: &str) -> String {
    if let Some(rest) = line.trim_start().strip_prefix('>') {
        return format!("> {}", rest.strip_prefix(' ').unwrap_or(rest));
    }
    match key_line(line) {
        Some(("example", text)) => format!("// {text}"),
        _ => line.trim_end().to_string(),
    }
}

/// The examples of a function written in Zeff, from the `///` lines above its `fn` (without
/// their marker): from the first `> statement` line on, each run of such lines with the output
/// printed under it, read by the rule of every page (section 9.1), so that `zeff test` runs a
/// project's examples as the engine's own are run.
pub fn doc_examples(doc: &[String]) -> Vec<crate::help::Example> {
    // From the first statement, or from the caption above it.
    let Some(from) = doc.iter().position(|line| {
        line.trim_start().starts_with('>') || matches!(key_line(line), Some(("example", _)))
    }) else {
        return Vec::new();
    };
    let lines: Vec<String> = doc[from..].iter().map(|line| example_line(line)).collect();
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let (mut examples, mut errors) = (Vec::new(), Vec::new());
    crate::help::parse_examples(&lines, &mut examples, &mut errors);
    examples
}

/// The Markdown page of a function written in Zeff, from the `///` lines above its `fn` (without
/// their marker, the summary first) and its parameter names: the first line is the Summary, a
/// `name: text` line an Argument, `returns:` the Value, `details:` Details, `reference:` or
/// `references:` a Reference, `see also:` the See also list, a `> statement` line and the lines
/// under it an Example, and every other line Description. The result is what `parse_help` reads,
/// so a Zeff page is checked exactly as a Rust page is.
pub fn page_markdown(name: &str, params: &[&str], doc: &[String]) -> String {
    let mut description: Vec<String> = Vec::new();
    let mut arguments: Vec<(String, String)> = Vec::new();
    let mut value: Vec<String> = Vec::new();
    let mut details: Vec<String> = Vec::new();
    let mut references: Vec<String> = Vec::new();
    let mut see_also: Vec<String> = Vec::new();
    let mut examples: Vec<String> = Vec::new();
    // The parts of the contract of 0.8.0, each from its own key: `in brief:` one bullet per
    // line, `missing values:`, `common mistake:` (its wrong call as `mistake call:` and the
    // lines the engine prints as `mistake prints:`), `coming from:` (a row `zeff | R | Stata`,
    // or a sentence), `related:` one bullet per line, and `example:` the caption of the example
    // that follows.
    let mut in_brief: Vec<String> = Vec::new();
    let mut missing: Vec<String> = Vec::new();
    let mut mistake: Vec<String> = Vec::new();
    let mut coming_from: Vec<String> = Vec::new();
    let mut related: Vec<String> = Vec::new();
    // A `///` summary is written as a sentence, with its full stop; a page's Summary completes
    // "`name` — …" and has none.
    let summary = doc
        .first()
        .map(|s| s.trim().trim_end_matches('.').to_string())
        .unwrap_or_default();
    for line in doc.iter().skip(1) {
        if line.trim_start().starts_with('>') || !examples.is_empty() {
            examples.push(example_line(line));
            continue;
        }
        match key_line(line) {
            Some(("returns", text)) => value.push(text.to_string()),
            Some(("details", text)) => details.push(text.to_string()),
            Some(("reference" | "references", text)) => references.push(text.to_string()),
            Some(("see also", text)) => see_also.push(text.to_string()),
            Some(("in brief", text)) => in_brief.push(format!("- {text}")),
            Some(("missing values", text)) => missing.push(text.to_string()),
            Some(("common mistake", text)) => mistake.push(text.to_string()),
            Some(("mistake call", text)) => mistake.push(format!("> {text}")),
            // A line of help stands two columns in under its message, as the engine prints it;
            // the key's own rule takes the spaces after the colon away.
            Some(("mistake prints", text)) => mistake.push(if text.starts_with("= ") {
                format!("  {text}")
            } else {
                text.to_string()
            }),
            Some(("coming from", text)) => coming_from.push(if text.contains('|') {
                format!("| {text} |")
            } else {
                text.to_string()
            }),
            Some(("related", text)) => related.push(format!("- {text}")),
            Some(("example", text)) => examples.push(format!("// {text}")),
            Some((key, text)) if params.contains(&key) => {
                arguments.push((key.to_string(), text.to_string()));
            }
            _ => description.push(line.trim_end().to_string()),
        }
    }
    let mut out = format!("# {name}\n\n## Summary\n{summary}\n");
    let part = |out: &mut String, heading: &str, lines: &[String]| {
        if !lines.is_empty() {
            out.push_str(&format!("\n## {heading}\n"));
            for line in lines {
                out.push_str(line);
                out.push('\n');
            }
        }
    };
    part(&mut out, "In brief", &in_brief);
    out.push_str("\n## Description\n");
    for line in &description {
        out.push_str(line.trim());
        out.push('\n');
    }
    out.push_str("\n## Arguments\n");
    for (param, text) in &arguments {
        out.push_str(&format!("- {param}: {text}\n"));
    }
    out.push_str("\n## Value\n");
    for line in &value {
        out.push_str(line);
        out.push('\n');
    }
    part(&mut out, "Missing values", &missing);
    if !details.is_empty() {
        out.push_str("\n## Details\n");
        for line in &details {
            out.push_str(line);
            out.push('\n');
        }
    }
    part(&mut out, "A common mistake", &mistake);
    part(&mut out, "Coming from R or Stata", &coming_from);
    part(&mut out, "Related tasks", &related);
    if !references.is_empty() {
        out.push_str("\n## References\n");
        for line in &references {
            out.push_str(line);
            out.push('\n');
        }
    }
    out.push_str("\n## See also\n");
    out.push_str(&see_also.join(", "));
    out.push_str("\n\n## Examples\n");
    for line in &examples {
        out.push_str(line);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.lines().map(str::to_string).collect()
    }

    #[test]
    fn the_page_of_a_zeff_function_is_the_markdown_of_a_rust_one() {
        let doc = lines(
            "Limit x to a range.\n\
             \n\
             Values below `low` become `low` and values above `high` become `high`.\n\
             \n\
             x: The number, or a column of numbers.\n\
             low: The lower bound.\n\
             high: The upper bound.\n\
             returns: A Float between the bounds.\n\
             details: Exact: nothing is rounded.\n\
             reference: None.\n\
             see also: min, max\n\
             > clamp(5, 0, 3)\n\
             3",
        );
        let page = page_markdown("clamp", &["x", "low", "high"], &doc);
        let parsed = crate::help::parse_help(&page).expect("the page parses");
        assert_eq!(parsed.title, "clamp");
        assert_eq!(parsed.summary, "Limit x to a range");
        assert_eq!(
            parsed.arguments,
            vec![
                (
                    "x".to_string(),
                    "The number, or a column of numbers.".to_string()
                ),
                ("low".to_string(), "The lower bound.".to_string()),
                ("high".to_string(), "The upper bound.".to_string()),
            ]
        );
        assert_eq!(parsed.see_also, vec!["min", "max"]);
        assert_eq!(parsed.examples.len(), 1);
        assert_eq!(parsed.examples[0].code, vec!["clamp(5, 0, 3)"]);
        assert_eq!(parsed.examples[0].output, vec!["3"]);
        assert_eq!(parsed.references, vec!["None."]);
        assert!(page.contains("## Details\nExact: nothing is rounded."));
    }

    /// Every example of a function written in Zeff has its caption, not the first alone: until
    /// release 0.8.0, step 22a, an `example:` line after the first example was read as a line
    /// of the output above it.
    #[test]
    fn every_example_of_a_zeff_function_takes_its_caption() {
        let doc = lines(
            "Doubles.\n\
             x: The number.\n\
             returns: Twice the number.\n\
             example: A whole number.\n\
             > f(1)\n\
             2\n\
             example: A fraction, after a binding that prints nothing.\n\
             > let half = 0.5\n\
             > f(half)\n\
             1\n\
             example: Nothing.\n\
             > f(0)\n\
             0",
        );
        let page = page_markdown("f", &["x"], &doc);
        let parsed = crate::help::parse_help(&page).expect("the page parses");
        let captions: Vec<Option<&str>> = parsed
            .examples
            .iter()
            .map(|e| e.caption.as_deref())
            .collect();
        assert_eq!(
            captions,
            [
                Some("A whole number."),
                Some("A fraction, after a binding that prints nothing."),
                Some("Nothing.")
            ]
        );
        assert_eq!(parsed.examples[1].code, ["let half = 0.5", "f(half)"]);
        assert_eq!(parsed.examples[1].output, ["1"]);
        // The examples as `zeff test` reads them are the same three, captions included.
        let run = doc_examples(&doc);
        assert_eq!(run.len(), 3);
        assert_eq!(run[0].caption.as_deref(), Some("A whole number."));
        assert_eq!(run[2].output, ["0"]);
    }

    /// A statement of an example continued over several lines keeps the indent of its later
    /// lines, as a Markdown page does: until release 0.11.0, step 5, the indent was taken off,
    /// and an example laid out by the formatter was shown flat.
    #[test]
    fn a_statement_over_several_lines_keeps_its_indent() {
        let doc = lines(
            "Doubles.\n\
             x: The number.\n\
             returns: Twice the number.\n\
             example: A chain over three lines.\n\
             > dataset(wages)\n\
             >     .where(year == 2019)\n\
             >     .n_rows()\n\
             2187",
        );
        let expected = [
            "dataset(wages)",
            "    .where(year == 2019)",
            "    .n_rows()",
        ];
        assert_eq!(doc_examples(&doc)[0].code, expected);
        let page = page_markdown("f", &["x"], &doc);
        let parsed = crate::help::parse_help(&page).expect("the page parses");
        assert_eq!(parsed.examples[0].code, expected);
    }

    /// The wrong call of a function written in Zeff and what the engine prints for it: the line
    /// of help keeps the two columns it stands in under its message (release 0.8.0, step 22b3).
    #[test]
    fn the_help_line_of_a_mistake_keeps_its_indent() {
        let doc = lines(
            "Doubles.\n\
             x: The number.\n\
             returns: Twice the number.\n\
             common mistake: Giving text.\n\
             mistake call: f(\"a\")\n\
             mistake prints: error[Z0401]: `x` of `f` must be a Float, but this is a Str\n\
             mistake prints:   = help: usage: `f(x)`\n\
             example: A whole number.\n\
             > f(1)\n\
             2",
        );
        let page = page_markdown("f", &["x"], &doc);
        assert!(
            page.contains(
                "> f(\"a\")\nerror[Z0401]: `x` of `f` must be a Float, but this is a Str\n  = help: usage: `f(x)`\n"
            ),
            "{page}"
        );
        let parsed = crate::help::parse_help(&page).expect("the page parses");
        let mistake = parsed.mistake_example.expect("the wrong call");
        assert_eq!(mistake.code, ["f(\"a\")"]);
        assert_eq!(mistake.output.len(), 2);
        assert!(mistake.output[1].starts_with("  = help: "));
    }

    #[test]
    fn a_line_naming_no_parameter_is_description_and_a_missing_part_is_missing() {
        let doc = lines("Doubles.\nk: not a parameter\n> f(1)\n2");
        let page = page_markdown("f", &["x"], &doc);
        assert!(page.contains("## Description\nk: not a parameter\n"));
        // The parts a page must have are there as headings, so `check_help` reports what is
        // missing under them rather than `parse_help` refusing the file.
        let parsed = crate::help::parse_help(&page).expect("the page parses");
        assert!(parsed.value.is_empty() && parsed.arguments.is_empty());
    }
}
