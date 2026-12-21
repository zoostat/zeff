//! A help page as data (open decision #388; Engine and Project Specification, section 9.1;
//! release 0.11.0, step 38). What holds the form is the writing of a page from it: `written`
//! below reads the record as an interface does, by its member names alone, and lays the parts
//! out as the terminal has them, and for every page of the engine that is the text to the
//! letter. A part the record left out, or gave in other words, would be missing here.

use serde_json::Value;
use std::path::Path;
use zeff_engine::VERSION;
use zeff_engine::fs::MemoryFileSystem;
use zeff_engine::help::{FORMAT, find, find_own, text};
use zeff_engine::project::Project;
use zeff_registry::Registry;

fn registry() -> &'static Registry {
    zeff_engine::registry::registry().unwrap_or_else(|e| panic!("{e:?}"))
}

/// The record of a name, read back as JSON; it stands on one line.
fn record(registry: &Registry, name: &str) -> Value {
    let found = find(registry, name).unwrap_or_else(|e| panic!("{name}: {e}"));
    read(&found.json(registry, name))
}

fn read(line: &str) -> Value {
    assert!(!line.contains('\n'), "{line}");
    serde_json::from_str(line).unwrap_or_else(|e| panic!("{e}: {line}"))
}

// ----- the writing of a page from its parts -----

fn s(value: &Value) -> &str {
    value.as_str().unwrap_or_else(|| panic!("a text: {value}"))
}

fn items(value: &Value) -> &[Value] {
    value
        .as_array()
        .unwrap_or_else(|| panic!("a list: {value}"))
}

fn joined(value: &Value) -> String {
    items(value).iter().map(s).collect::<Vec<_>>().join(", ")
}

fn len(text: &str) -> usize {
    text.chars().count()
}

/// Words set in lines of at most `max`, the first after `first`, the others after `rest`.
fn set(out: &mut String, text: &str, first: &str, rest: &str, max: usize) {
    let mut line = first.to_string();
    let mut begun = false;
    for word in text.split_whitespace() {
        if begun && len(&line) + 1 + len(word) > max {
            out.push_str(&line);
            out.push('\n');
            line = rest.to_string();
        } else if begun {
            line.push(' ');
        }
        line.push_str(word);
        begun = true;
    }
    out.push_str(line.trim_end());
    out.push('\n');
}

fn head(left: String, right: String) -> String {
    let gap = 118_usize.saturating_sub(len(&left) + len(&right)).max(2);
    format!("{left}{}{right}\n", " ".repeat(gap))
}

fn heading(out: &mut String, title: &str) {
    out.push_str(&format!("\n{title}\n"));
}

fn blocks(out: &mut String, value: &Value) {
    for (at, block) in items(value).iter().enumerate() {
        if at > 0 {
            out.push('\n');
        }
        match s(&block["kind"]) {
            "paragraph" => set(out, s(&block["text"]), "    ", "    ", 108),
            "heading" => out.push_str(&format!("    {}\n", s(&block["text"]))),
            "list" => {
                for item in items(&block["items"]) {
                    set(out, s(item), "    - ", "      ", 108);
                }
            }
            "table" => {
                let rows: Vec<Vec<&str>> = std::iter::once(&block["head"])
                    .chain(items(&block["rows"]))
                    .map(|row| items(row).iter().map(s).collect())
                    .collect();
                let widest = |c: usize| rows.iter().map(|r| len(r[c])).max().unwrap_or(0);
                for row in &rows {
                    out.push_str("    ");
                    for (c, cell) in row[..2].iter().enumerate() {
                        out.push_str(cell);
                        out.push_str(&" ".repeat(widest(c) - len(cell) + 3));
                    }
                    out.push_str(&format!("{}\n", row[2]));
                }
            }
            other => panic!("a block of the kind {other}"),
        }
    }
}

/// The statements of an example and what they printed.
fn run(out: &mut String, example: &Value) {
    for line in items(&example["code"]) {
        out.push_str(&format!("    > {}\n", s(line)));
    }
    for line in items(&example["output"]).iter().map(s) {
        if !line.is_empty() {
            out.push_str("    ");
        }
        out.push_str(&format!("{line}\n"));
    }
}

/// The usage: broken after a comma, the rest under the first argument.
fn usage(out: &mut String, usage: &str) {
    if len(usage) + 4 <= 108 {
        out.push_str(&format!("    {usage}\n"));
        return;
    }
    let rest = " ".repeat(4 + usage.find('(').map_or(0, |at| at + 1));
    let mut line = "    ".to_string();
    for (at, piece) in usage.split(", ").enumerate() {
        if at == 0 {
            line.push_str(piece);
        } else if len(&line) + 2 + len(piece) > 108 {
            out.push_str(&format!("{line},\n"));
            line = format!("{rest}{piece}");
        } else {
            line.push_str(&format!(", {piece}"));
        }
    }
    out.push_str(&format!("{line}\n"));
}

fn part(out: &mut String, title: &str, value: &Value) {
    if !items(value).is_empty() {
        heading(out, title);
        blocks(out, value);
    }
}

fn arguments(out: &mut String, value: &Value) {
    heading(out, "ARGUMENTS");
    let shown = |argument: &Value| {
        let colon = if argument["option"] == true { ":" } else { "" };
        format!("{}{colon}", s(&argument["name"]))
    };
    let widest = items(value).iter().map(|a| len(&shown(a))).max();
    let column = widest.unwrap_or(0).max(10) + 2;
    for argument in items(value) {
        let name = shown(argument);
        let mut of_type = s(&argument["type"]).to_string();
        if argument["option"] == true && !argument["default"].is_null() {
            of_type.push_str(&format!(" = {}", s(&argument["default"])));
        }
        let first = format!("    {name}{}", " ".repeat(column - len(&name)));
        let mut lines = String::new();
        set(
            &mut lines,
            &format!("{of_type}. {}", s(&argument["text"])),
            &first,
            &" ".repeat(4 + column),
            108,
        );
        if argument["shared"] == true {
            // At the right end of the last line, or of a line of its own.
            let last = len(lines.trim_end().rsplit('\n').next().unwrap());
            lines.pop();
            if last + 2 + 8 <= 118 {
                lines.push_str(&" ".repeat(118 - last - 8));
            } else {
                lines.push_str(&format!("\n{}", " ".repeat(118 - 8)));
            }
            lines.push_str("(shared)\n");
        }
        out.push_str(&lines);
    }
}

fn capital(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or(String::new(), |first| {
        first.to_uppercase().collect::<String>() + letters.as_str()
    })
}

fn references(out: &mut String, value: &Value) {
    if !items(value).is_empty() {
        heading(out, "REFERENCES");
        for reference in items(value) {
            set(out, s(reference), "    ", "        ", 108);
        }
    }
}

fn function(page: &Value) -> String {
    let title = match page["on"].as_str() {
        Some(on) => format!("{} {on}", s(&page["name"])),
        None => s(&page["name"]).to_string(),
    };
    let mut out = head(
        format!("{title}: {}", s(&page["summary"])),
        format!(
            "{}, tier {}, since {}, {}, {}",
            s(&page["package"]),
            page["tier"],
            s(&page["since"]),
            s(&page["status"]),
            s(&page["class"])
        ),
    );
    if let Some(waiting) = page["waiting"].as_str() {
        heading(&mut out, "USAGE");
        usage(&mut out, s(&page["usage"]));
        arguments(&mut out, &page["arguments"]);
        heading(&mut out, "THE REST OF THIS PAGE");
        set(&mut out, waiting, "    ", "    ", 108);
        return out;
    }
    part(&mut out, "IN BRIEF", &page["in_brief"]);
    heading(&mut out, "USAGE");
    usage(&mut out, s(&page["usage"]));
    part(&mut out, "DESCRIPTION", &page["description"]);
    arguments(&mut out, &page["arguments"]);
    // The methods of a result are sentences at the end of the value.
    let mut value = page["value"].clone();
    if let Some(groups) = page["methods"].as_array() {
        let mut said: Vec<String> = groups
            .iter()
            .map(|group| format!("{}: {}.", s(&group["group"]), joined(&group["names"])))
            .collect();
        if said.is_empty() {
            said.push("No method applies to it in this release.".to_string());
        }
        let said = said.join(" ");
        let parts = value.as_array_mut().unwrap();
        match parts.last_mut() {
            Some(last) if last["kind"] == "paragraph" => {
                last["text"] = Value::String(format!("{} {said}", s(&last["text"])));
            }
            _ => parts.push(serde_json::json!({"kind": "paragraph", "text": said})),
        }
    }
    part(&mut out, "VALUE", &value);
    part(&mut out, "MISSING VALUES", &page["missing_values"]);
    part(&mut out, "DETAILS", &page["details"]);
    if !items(&page["messages"]).is_empty() {
        heading(&mut out, "WARNINGS AND NOTES");
        for message in items(&page["messages"]) {
            let code = message["code"].as_str().unwrap_or("Note");
            set(
                &mut out,
                s(&message["when"]),
                &format!("    {code:<8}"),
                &" ".repeat(12),
                108,
            );
        }
    }
    if !page["mistake"].is_null() {
        let mistake = &page["mistake"];
        heading(&mut out, "A COMMON MISTAKE");
        blocks(&mut out, &mistake["before"]);
        if !mistake["example"].is_null() {
            if !items(&mistake["before"]).is_empty() {
                out.push('\n');
            }
            run(&mut out, &mistake["example"]);
        }
        if !items(&mistake["after"]).is_empty() {
            out.push('\n');
            blocks(&mut out, &mistake["after"]);
        }
    }
    if !page["coming_from"].is_null() {
        let coming = &page["coming_from"];
        heading(&mut out, "COMING FROM R OR STATA");
        if let Some(names) = coming["equivalent"].as_str() {
            set(
                &mut out,
                &format!("Equivalents: {names}."),
                "    ",
                "    ",
                108,
            );
            out.push('\n');
        }
        blocks(&mut out, &coming["blocks"]);
    }
    part(&mut out, "RELATED TASKS", &page["related"]);
    heading(&mut out, "ACCURACY");
    let accuracy = &page["accuracy"];
    let mut said = capital(s(&accuracy["class"]));
    if let Some(reference) = accuracy["reference"].as_str() {
        said.push_str(&format!(": {reference}"));
    }
    said.push('.');
    if let Some(run) = accuracy["last_run"].as_str() {
        said.push_str(&format!(" Last run: {run}."));
    }
    set(&mut out, &said, "    ", "    ", 108);
    references(&mut out, &page["references"]);
    heading(&mut out, "SEE ALSO");
    set(&mut out, &joined(&page["see_also"]), "    ", "    ", 108);
    heading(&mut out, "EXAMPLES");
    for (at, example) in items(&page["examples"]).iter().enumerate() {
        if let Some(caption) = example["caption"].as_str() {
            if at > 0 {
                out.push('\n');
            }
            set(&mut out, caption, "    // ", "    // ", 108);
        }
        run(&mut out, example);
    }
    out
}

fn functions(page: &Value) -> String {
    let name = s(&page["name"]);
    let count = match items(&page["functions"]).len() {
        2 => "two",
        3 => "three",
        n => panic!("{n} functions of one name"),
    };
    let mut out = format!("{name} is {count} functions. Choose one by what it is called on.\n");
    for f in items(&page["functions"]) {
        out.push_str(&format!("\n{name} {}: {}\n", s(&f["on"]), s(&f["summary"])));
        usage(&mut out, s(&f["usage"]));
        out.push_str(&format!(
            "    {} package, its page: zeff help {}\n",
            s(&f["package"]),
            s(&f["ask"])
        ));
    }
    out
}

fn thousands(n: &Value) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

fn dataset(page: &Value) -> String {
    let panel = match &page["panel"] {
        Value::Null => String::new(),
        panel => format!(", panel {} × {}", s(&panel["unit"]), s(&panel["time"])),
    };
    let mut out = head(
        format!("{}: {}", s(&page["name"]), s(&page["summary"])),
        format!(
            "datasets, {}, {} rows × {} variables{panel}, {}",
            s(&page["source_kind"]),
            thousands(&page["rows"]),
            page["columns"],
            s(&page["licence"])
        ),
    );
    part(&mut out, "DESCRIPTION", &page["description"]);
    heading(&mut out, "FORMAT");
    let widest = |member: &str, least: usize| {
        let widths = items(&page["format"]).iter().map(|v| len(s(&v[member])));
        widths.max().unwrap_or(least).max(least) + 3
    };
    let (names, types) = (widest("name", 8), widest("type", 4));
    out.push_str(&format!(
        "    {:<names$}{:<types$}label, unit and values\n",
        "variable", "type"
    ));
    for variable in items(&page["format"]) {
        let mut said = s(&variable["label"]).to_string();
        if !s(&variable["unit"]).is_empty() {
            said.push_str(&format!(" ({})", s(&variable["unit"])));
        }
        if !s(&variable["values"]).is_empty() {
            said.push_str(&format!("; {}", s(&variable["values"])));
        }
        if variable["missing"] != 0 {
            said.push_str(&format!("; {} missing", thousands(&variable["missing"])));
        }
        let first = format!(
            "    {:<names$}{:<types$}",
            s(&variable["name"]),
            s(&variable["type"])
        );
        let rest = " ".repeat(len(&first));
        set(&mut out, &said, &first, &rest, 108);
    }
    part(&mut out, "SOURCE", &page["source"]);
    part(&mut out, "GENERATION", &page["generation"]);
    part(
        &mut out,
        "LICENCE AND CITATION",
        &page["licence_and_citation"],
    );
    references(&mut out, &page["references"]);
    if !items(&page["see_also"]).is_empty() {
        heading(&mut out, "SEE ALSO");
        out.push_str(&format!("    {}\n", joined(&page["see_also"])));
    }
    heading(&mut out, "EXAMPLES");
    for example in items(&page["examples"]) {
        run(&mut out, example);
    }
    out
}

fn package(page: &Value) -> String {
    let functions = items(&page["functions"]);
    let widest = functions.iter().map(|f| len(s(&f["name"]))).max();
    let width = widest.unwrap_or(4).max(4) + 3;
    let mut out = format!(
        "{}: tier {}, {} of {} functions in this release\n\n",
        s(&page["name"]),
        page["tier"],
        functions.len(),
        page["planned"]
    );
    for f in functions {
        out.push_str(&format!(
            "  {:<width$}{}\n",
            s(&f["name"]),
            s(&f["summary"])
        ));
    }
    out
}

fn code(page: &Value) -> String {
    let mut out = format!("{}: {}\n", s(&page["code"]), s(&page["title"]));
    // These pages count a letter outside the alphabet by its bytes.
    let set_100 = |out: &mut String, text: &str| {
        let mut line = "    ".to_string();
        for word in text.split_whitespace() {
            if line.len() + word.len() + 1 > 100 && line.len() > 4 {
                out.push_str(&format!("{}\n", line.trim_end()));
                line = "    ".to_string();
            }
            line.push_str(&format!("{word} "));
        }
        out.push_str(&format!("{}\n", line.trim_end()));
    };
    heading(&mut out, "MEANING");
    set_100(&mut out, s(&page["meaning"]));
    heading(&mut out, "COMMON CAUSES");
    for cause in items(&page["causes"]) {
        out.push_str(&format!("    - {}\n", s(cause)));
    }
    heading(&mut out, "EXAMPLE");
    for line in items(&page["example"]) {
        out.push_str(&format!("    {}\n", s(line)));
    }
    heading(&mut out, "FIX");
    set_100(&mut out, s(&page["fix"]));
    out
}

/// The parts a method's page and a page of the language have alike, whose lines are of 100
/// characters, counted with the space after a word but its last.
fn paragraphs(out: &mut String, value: &Value) {
    for (at, paragraph) in items(value).iter().enumerate() {
        if at > 0 {
            out.push('\n');
        }
        set(out, s(paragraph), "    ", "    ", 99);
    }
}

fn counterparts(out: &mut String, page: &Value) {
    heading(out, "COMING FROM R OR STATA");
    for (at, row) in items(&page["counterparts"]).iter().enumerate() {
        if at > 0 {
            out.push('\n');
        }
        for (label, member) in [("Zeff", "zeff"), ("R", "r"), ("Stata", "stata")] {
            out.push_str(&format!("    {label:<8}{}\n", s(&row[member])));
        }
    }
    for paragraph in items(&page["counterparts_note"]) {
        out.push('\n');
        set(out, s(paragraph), "    ", "    ", 99);
    }
}

/// `append of a frame: Stack another frame's rows below`.
fn named(name: &Value, on: &Value, summary: &Value) -> String {
    match on.as_str() {
        Some(on) => format!("{} {on}: {}", s(name), s(summary)),
        None => format!("{}: {}", s(name), s(summary)),
    }
}

fn method(page: &Value) -> String {
    let mut out = format!("{}: {}\n", s(&page["name"]), s(&page["topic"]));
    set(&mut out, s(&page["summary"]), "    ", "    ", 99);
    heading(&mut out, "CALL");
    out.push_str(&format!("    {}\n", s(&page["call"])));
    heading(&mut out, "WHAT IT IS");
    paragraphs(&mut out, &page["about"]);
    heading(&mut out, "EXAMPLE");
    run(&mut out, &page["example"]);
    heading(&mut out, "WHAT IT USES");
    for used in items(&page["uses"]) {
        let line = named(&used["function"], &used["on"], &used["summary"]);
        set(&mut out, &line, "    ", "    ", 99);
        for option in items(&used["options"]) {
            let line = format!("{}: {}", s(&option["name"]), s(&option["text"]));
            set(&mut out, &line, "        ", "        ", 99);
        }
    }
    counterparts(&mut out, page);
    if !items(&page["see_also"]).is_empty() {
        heading(&mut out, "SEE ALSO");
        set(&mut out, &joined(&page["see_also"]), "    ", "    ", 99);
    }
    out
}

fn language_page(page: &Value) -> String {
    let mut out = format!("{}: the language\n", s(&page["name"]));
    set(&mut out, s(&page["summary"]), "    ", "    ", 99);
    heading(&mut out, "WHAT IT IS");
    paragraphs(&mut out, &page["about"]);
    heading(&mut out, "EXAMPLE");
    run(&mut out, &page["example"]);
    heading(&mut out, "RULES WORTH KNOWING");
    for rule in items(&page["rules"]) {
        set(&mut out, s(rule), "    - ", "      ", 99);
    }
    counterparts(&mut out, page);
    if !items(&page["functions"]).is_empty() {
        heading(&mut out, "FUNCTIONS");
        for f in items(&page["functions"]) {
            let line = named(&f["name"], &f["on"], &f["summary"]);
            set(&mut out, &line, "    ", "    ", 99);
        }
    }
    out
}

fn counted(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

fn methods(page: &Value) -> String {
    let topics = items(&page["topics"]);
    let all: Vec<&Value> = topics.iter().flat_map(|t| items(&t["methods"])).collect();
    let widest = all.iter().map(|m| len(s(&m["name"]))).max().unwrap_or(0);
    let mut out = format!(
        "Index of methods: Zeff {}, {} in {}\n",
        s(&page["version"]),
        counted(all.len(), "method"),
        counted(topics.len(), "topic")
    );
    for topic in topics {
        heading(&mut out, s(&topic["name"]));
        for one in items(&topic["methods"]) {
            let (name, call) = (s(&one["name"]), s(&one["call"]));
            out.push_str(&format!("    {name:<widest$}   {call}\n"));
        }
    }
    out.push_str("\n`zeff help method \"<name>\"` opens a method: its example and what the engine printed.\n");
    out
}

fn language(page: &Value) -> String {
    let pages = items(&page["pages"]);
    let widest = pages.iter().map(|p| len(s(&p["name"]))).max().unwrap_or(0);
    let mut out = format!(
        "The language: Zeff {}, {}\n\n",
        s(&page["version"]),
        counted(pages.len(), "page")
    );
    for one in pages {
        let first = format!("    {:<widest$}   ", s(&one["name"]));
        let rest = " ".repeat(4 + widest + 3);
        set(&mut out, s(&one["summary"]), &first, &rest, 99);
    }
    out.push_str(
        "\n`zeff help language \"<name>\"` opens a page: its example and what the engine printed.\n",
    );
    out
}

fn project(page: &Value) -> String {
    let pages: Vec<String> = items(&page["functions"])
        .iter()
        .map(|f| {
            let mut out = head(
                format!("{}: {}", s(&f["name"]), s(&f["summary"])),
                format!("{}, a function of this project", s(&f["file"])),
            );
            let lines = |out: &mut String, title: &str, lines: Vec<String>| {
                if !lines.is_empty() {
                    heading(out, title);
                    for line in lines {
                        let margin = if line.is_empty() { "" } else { "    " };
                        out.push_str(&format!("{margin}{line}\n"));
                    }
                }
            };
            let texts = |value: &Value| -> Vec<String> {
                items(value).iter().map(|v| s(v).to_string()).collect()
            };
            lines(&mut out, "USAGE", texts(&serde_json::json!([f["usage"]])));
            let description = texts(&f["description"]).join("\n\n");
            let description = description.lines().map(str::to_string).collect();
            lines(&mut out, "DESCRIPTION", description);
            let written: Vec<(&str, &str)> = items(&f["arguments"])
                .iter()
                .filter_map(|a| Some((s(&a["name"]), a["text"].as_str()?)))
                .collect();
            let widest = written.iter().map(|(n, _)| len(n)).max().unwrap_or(0);
            let written = written
                .iter()
                .map(|(name, text)| format!("{name:<widest$}    {text}"));
            lines(&mut out, "ARGUMENTS", written.collect());
            let mut value = s(&f["value"]["type"]).to_string();
            if let Some(said) = f["value"]["text"].as_str() {
                value.push_str(&format!(": {said}"));
            }
            lines(&mut out, "VALUE", vec![value]);
            lines(&mut out, "DETAILS", texts(&f["details"]));
            lines(&mut out, "REFERENCES", texts(&f["references"]));
            if !items(&f["see_also"]).is_empty() {
                lines(&mut out, "SEE ALSO", vec![joined(&f["see_also"])]);
            }
            if !items(&f["examples"]).is_empty() {
                heading(&mut out, "EXAMPLES");
                for example in items(&f["examples"]) {
                    if let Some(caption) = example["caption"].as_str() {
                        out.push_str(&format!("    // {caption}\n"));
                    }
                    run(&mut out, example);
                }
            }
            out
        })
        .collect();
    pages.join("\n")
}

/// The page of a record, from its kind, its parts and its notes; its `text` is not read.
fn written(record: &Value) -> String {
    let page = &record["page"];
    let mut out = match s(&record["kind"]) {
        "function" => function(page),
        "functions" => functions(page),
        "dataset" => dataset(page),
        "package" => package(page),
        "code" => code(page),
        "methods" => methods(page),
        "method" => method(page),
        "language" => language(page),
        "language_page" => language_page(page),
        "project" => project(page),
        "notice" => {
            assert!(page.is_null());
            let notes = items(&record["notes"]).iter();
            return notes
                .map(|note| format!("{}\n", s(&note["text"])))
                .collect();
        }
        other => panic!("a page of the kind {other}"),
    };
    // A blank line before each kind of note.
    let mut about = "";
    for note in items(&record["notes"]) {
        if s(&note["about"]) != about {
            out.push('\n');
            about = s(&note["about"]);
        }
        out.push_str(&format!("{}\n", s(&note["text"])));
    }
    out
}

/// The first line where two texts part, for a failure that can be read.
fn first_difference(expected: &str, found: &str) -> Option<String> {
    if expected == found {
        return None;
    }
    let pairs = expected.lines().zip(found.lines()).enumerate();
    for (at, (a, b)) in pairs {
        if a != b {
            return Some(format!(
                "line {}:\n  the page: {a}\n  the data: {b}",
                at + 1
            ));
        }
    }
    Some(format!(
        "{} lines and {} lines",
        expected.lines().count(),
        found.lines().count()
    ))
}

// ----- the pages -----

/// Every name `zeff help` answers with a page or a line: each function by its name and, where
/// two share it, each by what it is called on; each dataset, package, code, method and page of
/// the language; the two indexes; and every name of the catalogue still to come or taken out.
fn every_name(registry: &Registry) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for f in registry.functions() {
        names.push(f.spec.name.to_string());
        if registry.named(f.spec.name).len() > 1 {
            let on = zeff_engine::help::called_on(&f.spec);
            names.push(format!("{} {on}", f.spec.name));
        }
    }
    names.extend(registry.datasets().iter().map(|d| d.spec.name.to_string()));
    for row in registry.catalogue().rows() {
        names.push(row.package.clone());
        names.push(format!("package {}", row.package));
        names.push(row.name.clone());
    }
    names.extend(
        zeff_registry::REPLACED
            .iter()
            .map(|(name, _)| name.to_string()),
    );
    names.extend(
        zeff_engine::explain::codes()
            .iter()
            .map(ToString::to_string),
    );
    names.push("methods".to_string());
    for topic in zeff_engine::methods::index().unwrap() {
        names.extend(topic.methods.iter().map(|m| format!("method {}", m.name)));
    }
    names.push("language".to_string());
    for page in zeff_engine::language_pages::index().unwrap() {
        names.push(format!("language {}", page.name));
        names.extend(page.words.iter().cloned());
    }
    names.sort();
    names.dedup();
    names
}

/// The parts of every page the engine has, put together, are its text.
#[test]
fn the_parts_of_every_page_join_to_its_text() {
    let registry = registry();
    let names = every_name(registry);
    let mut kinds: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut wrong: Vec<String> = Vec::new();
    for name in &names {
        let record = record(registry, name);
        assert_eq!(record["type"], "help", "{name}");
        assert_eq!(record["format"], FORMAT, "{name}");
        assert_eq!(record["name"], name.as_str());
        let page = text(name).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(s(&record["text"]), page, "{name}");
        *kinds.entry(s(&record["kind"]).to_string()).or_default() += 1;
        if let Some(difference) = first_difference(&page, &written(&record)) {
            wrong.push(format!("{name}, {difference}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {} pages:\n{}",
        wrong.len(),
        names.len(),
        wrong[..wrong.len().min(12)].join("\n")
    );
    // Every kind of page is among them, each function's page once under a name of its own.
    let counts = |kind: &str| kinds.get(kind).copied().unwrap_or(0);
    assert!(counts("function") >= registry.functions().len());
    assert!(counts("functions") > 5, "{kinds:?}");
    assert_eq!(counts("dataset"), registry.datasets().len());
    assert_eq!(counts("code"), zeff_engine::explain::codes().len());
    assert_eq!((counts("methods"), counts("language")), (1, 1));
    for kind in ["package", "method", "language_page", "notice"] {
        assert!(counts(kind) > 5, "{kind}: {kinds:?}");
    }
}

/// The test of the join is one: a part changed, moved or taken out of the record is seen.
#[test]
fn a_part_changed_or_taken_out_is_seen() {
    let whole = record(registry(), "reg");
    let page = s(&whole["text"]);
    assert_eq!(written(&whole), page);
    let parts: Vec<String> = whole["page"].as_object().unwrap().keys().cloned().collect();
    assert_eq!(parts.len(), 25, "{parts:?}");
    for part in &parts {
        let mut changed = whole.clone();
        let value = &mut changed["page"][part.as_str()];
        *value = match value.take() {
            Value::String(text) => Value::String(format!("{text}x")),
            Value::Number(n) => serde_json::json!(n.as_u64().unwrap() + 1),
            Value::Array(mut list) => {
                assert!(!list.is_empty(), "`reg` has no {part}");
                list.pop();
                Value::Array(list)
            }
            Value::Object(mut members) => {
                let first = members.keys().next().unwrap().clone();
                members[&first] = match members[&first].take() {
                    Value::String(text) => Value::String(format!("{text}x")),
                    Value::Array(_) => serde_json::json!([]),
                    other => panic!("{part}: {other}"),
                };
                Value::Object(members)
            }
            Value::Null => serde_json::json!("x"),
            Value::Bool(b) => Value::Bool(!b),
        };
        assert_ne!(written(&changed), page, "{part} changed and not seen");
    }
}

/// The options of a call, which is what Zemp marks beside a script: every parameter of every
/// function is an argument of its page, in the order of the signature, with its type, whether
/// a call names it, and its default.
#[test]
fn every_parameter_is_an_argument_of_the_page() {
    let registry = registry();
    let mut seen = 0;
    for f in registry.functions() {
        let shared = registry.named(f.spec.name).len() > 1;
        let ask = if shared {
            format!("{} {}", f.spec.name, zeff_engine::help::called_on(&f.spec))
        } else {
            f.spec.name.to_string()
        };
        let record = record(registry, &ask);
        let page = &record["page"];
        assert_eq!(page["name"], f.spec.name);
        assert_eq!(page["package"], f.spec.package, "{ask}");
        assert_eq!(page["on"].is_string(), shared, "{ask}");
        assert!(page["waiting"].is_null());
        let arguments = items(&page["arguments"]);
        assert_eq!(
            arguments.len(),
            f.spec.params.len() + usize::from(f.spec.rest.is_some()),
            "{ask}"
        );
        for (argument, p) in arguments.iter().zip(&f.spec.params) {
            assert_eq!(argument["name"], p.name, "{ask}");
            assert_eq!(argument["type"], p.ty, "{ask}");
            assert_eq!(argument["option"], p.option, "{ask}");
            assert!(!s(&argument["text"]).is_empty(), "{ask}: {}", p.name);
            seen += 1;
        }
        assert!(!items(&page["examples"]).is_empty(), "{ask}");
    }
    assert!(seen > 700, "{seen} parameters");
}

/// The record as it is written: a function's, whole, and the first of each other kind in short.
#[test]
fn the_record_as_it_is_written() {
    let registry = registry();
    let mut shown = String::new();
    for name in [
        "mean",
        "histogram",
        "publish",
        "text",
        "days_between",
        "matching",
    ] {
        let mut record = record(registry, name);
        assert!(record["text"].is_string());
        record["text"] = Value::String("...".to_string());
        // The accuracy of a page is written by the runs of the tests, and changes with them.
        if name == "mean" || name == "text" {
            record["page"]["accuracy"]["reference"] = Value::String("...".to_string());
        }
        shown.push_str(&format!(
            "## {name}\n{}\n\n",
            serde_json::to_string_pretty(&record).unwrap()
        ));
    }
    insta::assert_snapshot!("the_record", shown);
    // In the order the page is written in, not the alphabet's.
    let line = find(registry, "mean").unwrap().json(registry, "mean");
    let places: Vec<usize> = [
        "\"type\": \"help\"",
        "\"format\": 1",
        "\"kind\": \"function\"",
        "\"usage\": ",
        "\"arguments\": ",
        "\"examples\": ",
        "\"notes\": ",
    ]
    .iter()
    .map(|member| line.find(member).unwrap_or_else(|| panic!("{member}")))
    .chain(line.rfind("\"text\": "))
    .collect();
    assert!(places.is_sorted(), "{places:?}");
}

/// A name nothing has is an error in the words of the command, and no record.
#[test]
fn a_name_nothing_has_is_an_error() {
    let registry = registry();
    for name in [
        "ttest",
        "Z9999",
        "package dta",
        "method regresion",
        "language lops",
    ] {
        let why = find(registry, name).map(|_| ()).unwrap_err();
        assert_eq!(Err(why), text(name).map(|_| ()), "{name}");
    }
}

const MODULE: &str = "/// Half of a number.\nfn _half(x: Float) -> Float { x / 2 }\n\n/// The share of a part, in per cent.\n///\n/// A share is of a total,\n/// which may not be zero.\n///\n/// A second paragraph.\n///\n/// total: What the part is a part of.\n/// part: The part.\n/// digits: How many decimals.\n/// returns: The share.\n/// details: The part over the total, times 100.\n/// reference: Any book of arithmetic.\n/// see also: round, mean\n/// example: a fifth\n/// > share(1, 5)\n/// 20\n/// > share(1, 5,\n/// >     digits: 2)\n/// 20\nfn share(part: Float, total: Float, digits: Int = 1, note: Str?) -> Float { round(100 * part / total, digits) }\n";

/// The functions of a project have the same record, from their `///` lines.
#[test]
fn the_functions_of_a_project() {
    let fs = MemoryFileSystem::new();
    fs.add_file(
        "/p/zeff.toml",
        format!("[project]\nname = \"p\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\n"),
    );
    fs.add_file("/p/functions/small.zeff", MODULE);
    fs.add_file(
        "/p/functions/other.zeff",
        "/// Another share.\n/// part: The part.\n/// returns: The part.\n/// > other::share(1)\n/// 1\nfn share(part: Float) -> Float { part }\n",
    );
    let project = Project::open(&fs, Path::new("/p")).unwrap();
    let registry = registry();
    let mut shown = String::new();
    for (name, pages) in [("small::share", 1), ("share", 2), ("_half", 1)] {
        let found = find_own(&fs, &project, registry, name).expect(name);
        let page =
            zeff_engine::help::project_help(&fs, &project, registry, name).expect("its page");
        let record = read(&found.json(registry, name));
        assert_eq!(record["kind"], "project");
        assert_eq!(items(&record["page"]["functions"]).len(), pages, "{name}");
        assert_eq!(s(&record["text"]), page, "{name}");
        assert_eq!(first_difference(&page, &written(&record)), None, "{name}");
        if name != "share" {
            shown.push_str(&format!(
                "## {name}\n{page}\n{}\n\n",
                serde_json::to_string_pretty(&record["page"]).unwrap()
            ));
        }
    }
    insta::assert_snapshot!("a_function_of_the_project", shown);
    assert!(find_own(&fs, &project, registry, "nothing").is_none());
}

/// In a browser whose help file has not arrived: the parts the engine has, and what says that
/// the others are to come; with the file, the whole page.
#[test]
fn a_page_whose_help_file_is_to_come() {
    use zeff_registry::apart;
    let kept: Vec<zeff_core::runtime::Function> = zeff_engine::registry::functions()
        .into_iter()
        .map(|mut f| {
            f.spec.help = Box::leak(apart::kept_text(f.spec.help).into_boxed_str());
            f
        })
        .collect();
    let built = zeff_engine::registry::build(
        &kept,
        &zeff_engine::registry::zeff_sources(),
        zeff_registry::Catalogue::compiled().unwrap(),
        zeff_datasets::dataset_specs(),
    )
    .unwrap_or_else(|errors| panic!("{errors:?}"));
    let mut waiting = 0;
    for name in every_name(&built.registry) {
        let record = record(&built.registry, &name);
        if record["page"]["waiting"].is_string() {
            waiting += 1;
            assert_eq!(items(&record["page"]["examples"]).len(), 0, "{name}");
            assert!(record["page"]["methods"].is_null(), "{name}");
        }
        let difference = first_difference(s(&record["text"]), &written(&record));
        assert_eq!(difference, None, "{name}");
    }
    assert!(waiting > 250, "{waiting} pages wait");
    let file = zeff_engine::help_file::text().expect("a native build writes its help file");
    let taken = built.registry.supply_help(file.as_bytes());
    assert!(taken.is_ok(), "{taken:?}");
    for name in ["mean", "reg", "histogram of a frame"] {
        assert_eq!(
            record(&built.registry, name)["page"],
            record(registry(), name)["page"],
            "{name}"
        );
    }
}
