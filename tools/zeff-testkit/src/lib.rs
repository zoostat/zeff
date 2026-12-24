//! Test support for the function tests (testing handbook, sections 1.1, 1.2 and 4): the reference
//! values of `tests/reference/functions.json`, the fixed datasets of `tests/datasets/` (the edge
//! cases among them), a project that holds every dataset, and the comparison of a printed result
//! with its reference. This crate is a development dependency only; nothing of it is linked into
//! the engine.

use serde_json::Value as Json;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use zeff_core::display::format_float;
use zeff_engine::fs::MemoryFileSystem;
use zeff_engine::project::Project;
use zeff_engine::run::Outcome;
pub use zeff_engine::run::run_script;

/// The repository root.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the repository root")
}

/// What a reference says a value is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Expected {
    /// No value: `null` in the reference (nothing to compute from).
    Nothing,
    Na,
    Inf,
    NegInf,
    Number(f64),
}

impl Expected {
    fn parse(json: &Json) -> Expected {
        match json {
            Json::Null => Expected::Nothing,
            Json::String(s) if s == "NA" => Expected::Na,
            Json::String(s) if s == "Inf" => Expected::Inf,
            Json::String(s) if s == "-Inf" => Expected::NegInf,
            Json::String(s) => Expected::Number(
                s.parse()
                    .unwrap_or_else(|_| panic!("`{s}` is not a number in the reference")),
            ),
            other => panic!("unexpected reference value {other}"),
        }
    }

    /// The text Zeff prints for this value (section 3.8); `Nothing` prints as `NA`, since a
    /// statistic of no values is `NA`.
    pub fn printed(&self) -> String {
        match self {
            Expected::Nothing | Expected::Na => "NA".to_string(),
            Expected::Inf => "Inf".to_string(),
            Expected::NegInf => "-Inf".to_string(),
            Expected::Number(x) => format_float(*x),
        }
    }
}

/// The reference statistics of one numeric column.
#[derive(Debug, Clone, PartialEq)]
pub struct ColumnStats {
    pub n: usize,
    pub missing: usize,
    pub mean: Expected,
    pub sd: Expected,
    pub min: Expected,
    pub max: Expected,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Dataset {
    /// The path from the repository root.
    pub file: String,
    pub rows: usize,
    /// The import options the dataset needs before it can be read at all, as a script writes
    /// them after the path: `, types: {hours: Str}`, or nothing.
    pub import_options: String,
    /// The numeric columns, by name, in the file's order.
    pub columns: Vec<(String, ColumnStats)>,
}

impl Dataset {
    /// The file's name as a script reads it: `data/wages.csv`.
    pub fn script_path(&self) -> String {
        format!(
            "data/{}",
            Path::new(&self.file).file_name().unwrap().to_string_lossy()
        )
    }

    /// The `import(...)` call that reads the dataset, with its own options and `extra` (more
    /// options, written after a comma, or nothing).
    pub fn import_call(&self, extra: &str) -> String {
        format!(
            "import(\"{}\"{}{extra})",
            self.script_path(),
            self.import_options
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Reference {
    pub software: String,
    pub python: String,
    pub datasets: BTreeMap<String, Dataset>,
}

/// The reference, read from `tests/reference/functions.json`.
pub fn reference() -> Reference {
    let path = root().join("tests/reference/functions.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let json: Json = serde_json::from_str(&text).expect("functions.json is JSON");
    let mut datasets = BTreeMap::new();
    for (name, dataset) in json["datasets"].as_object().expect("datasets") {
        let columns = dataset["columns"]
            .as_object()
            .expect("columns")
            .iter()
            .map(|(column, stats)| {
                (
                    column.clone(),
                    ColumnStats {
                        n: stats["n"].as_u64().unwrap() as usize,
                        missing: stats["missing"].as_u64().unwrap() as usize,
                        mean: Expected::parse(&stats["mean"]),
                        sd: Expected::parse(&stats["sd"]),
                        min: Expected::parse(&stats["min"]),
                        max: Expected::parse(&stats["max"]),
                    },
                )
            })
            .collect();
        datasets.insert(
            name.clone(),
            Dataset {
                file: dataset["file"].as_str().unwrap().to_string(),
                rows: dataset["rows"].as_u64().unwrap() as usize,
                import_options: dataset["import_options"].as_str().unwrap_or("").to_string(),
                columns,
            },
        );
    }
    Reference {
        software: json["reference"]["software"].as_str().unwrap().to_string(),
        python: json["reference"]["python"].as_str().unwrap().to_string(),
        datasets,
    }
}

/// A project in memory whose `data/` holds every dataset of `tests/datasets/`: the CSV files
/// and the opaque edge-case dataset, which is an Arrow file.
/// The file system of the engine, for a test that reads what a script wrote.
pub use zeff_engine::fs::FileSystem;

pub fn project() -> (MemoryFileSystem, Project) {
    let fs = MemoryFileSystem::new();
    fs.add_file(
        "/t/zeff.toml",
        format!(
            "[project]\nname = \"t\"\nzeff = \"{}\"\nedition = \"preview\"\n",
            zeff_engine::VERSION
        ),
    );
    let folder = root().join("tests/datasets");
    for entry in std::fs::read_dir(&folder).unwrap_or_else(|e| panic!("{}: {e}", folder.display()))
    {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "csv" || e == "arrow") {
            let bytes = std::fs::read(&path).unwrap();
            fs.add_file(
                format!("/t/data/{}", path.file_name().unwrap().to_string_lossy()),
                bytes,
            );
        }
    }
    let project = Project::open(&fs, Path::new("/t")).expect("the test project opens");
    (fs, project)
}

/// Run a script in the project of every dataset.
pub fn run(script: &str) -> Outcome {
    run_with(&[], script)
}

/// Run a script in the project of every dataset with more files added, each given by its path
/// from the project root and its bytes.
pub fn run_with(files: &[(&str, &[u8])], script: &str) -> Outcome {
    let (fs, project) = project();
    for (path, bytes) in files {
        fs.add_file(format!("/t/{path}"), bytes);
    }
    run_script(&fs, &project, "scripts/main.zeff", script)
}

/// A column name as a script writes it: plain, or in backticks. A name holding a backtick cannot
/// be written at all (`names: snake` renames it); `None` for those.
pub fn in_code(name: &str) -> Option<String> {
    let plain = name
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && name != "_";
    if plain {
        Some(name.to_string())
    } else if name.contains('`') || name.contains('\n') {
        None
    } else {
        Some(format!("`{name}`"))
    }
}

/// The accuracy classes of section 13 as the function tests compare printed results: a printed
/// value has seven significant digits, so a closed-form result must print as its reference prints,
/// and an exact result must be identical text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accuracy {
    Exact,
    ClosedForm,
}

/// Compare what a statement printed (one line) with the reference.
pub fn assert_prints(what: &str, printed: &str, expected: &Expected, _class: Accuracy) {
    let printed = printed.trim();
    let wanted = expected.printed();
    assert_eq!(
        printed, wanted,
        "{what}: printed `{printed}`, the reference gives `{wanted}` ({expected:?})"
    );
}

/// A formula value from its text, `lwage ~ educ + exper^2`, as the checker lowers it against
/// this engine's registry and the engine evaluates it; a text that does not check is a panic
/// naming the codes.
pub fn formula(text: &str) -> zeff_core::value::Formula {
    let registry = zeff_engine::registry::registry().expect("the registry builds");
    let script = format!("let f = {text}\n");
    let checked = zeff_ir::check_source("formula.zeff", &script, registry);
    let codes: Vec<String> = checked
        .diagnostics
        .iter()
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect();
    assert!(codes.is_empty(), "`{text}` does not check: {codes:?}");
    let zeff_ir::Statement::Let { value, .. } = &checked.program.statements[0] else {
        panic!("not a let");
    };
    let zeff_ir::ExprKind::Formula(formula) = &value.kind else {
        panic!("`{text}` is not a formula literal");
    };
    zeff_engine::formulas::formula_value(formula).unwrap_or_else(|what| panic!("{what}"))
}

/// Fixed-effect terms as a `fe:` argument carries them: the terms of `y ~ text`, so that a test
/// can call `reg` with `fe:` without a script.
pub fn terms(text: &str) -> Vec<zeff_core::value::Term> {
    formula(&format!("y ~ {text}")).terms
}

/// The items of a list as a statement prints it on one line (Language Reference, section 3.8):
/// `[1, "a, b", NA]` gives `1`, `a, b` and `NA`. Text is given without its quotes, its escapes
/// undone, so that an item compares with a reference as the text it is; an item that is itself
/// a list, a record or a set is given as it prints. `None` when the line is not a printed list.
pub fn list_items(line: &str) -> Option<Vec<String>> {
    let inner = line.strip_prefix('[')?.strip_suffix(']')?;
    if inner.is_empty() {
        return Some(Vec::new());
    }
    let mut items = Vec::new();
    let mut chars = inner.chars().peekable();
    loop {
        // One item: text in quotes, or anything up to a comma outside brackets and quotes.
        let mut item = String::new();
        if chars.peek() == Some(&'"') {
            chars.next();
            loop {
                match chars.next()? {
                    '"' => break,
                    '\\' => item.push(match chars.next()? {
                        'n' => '\n',
                        't' => '\t',
                        'r' => '\r',
                        other => other,
                    }),
                    c => item.push(c),
                }
            }
        } else {
            let mut depth = 0usize;
            let mut in_text = false;
            while let Some(&c) = chars.peek() {
                if in_text {
                    item.push(c);
                    chars.next();
                    if c == '\\' {
                        item.push(chars.next()?);
                    } else if c == '"' {
                        in_text = false;
                    }
                    continue;
                }
                match c {
                    ',' if depth == 0 => break,
                    '[' | '{' | '(' => depth += 1,
                    ']' | '}' | ')' => depth = depth.checked_sub(1)?,
                    '"' => in_text = true,
                    _ => {}
                }
                item.push(c);
                chars.next();
            }
            if depth != 0 || in_text || item.is_empty() {
                return None;
            }
        }
        items.push(item);
        match chars.next() {
            None => return Some(items),
            Some(',') if chars.next() == Some(' ') => {}
            Some(_) => return None,
        }
    }
}

/// What a script printed, line by line, with each printed list spread into its items, one to a
/// line, as lists printed until release 0.11.0: a list on one line, and a list too long for its
/// line, from its opening bracket to its closing one, with the count of the items left out kept
/// as its line. An empty list stays `[]`. A test that reads the values a list holds, and not the
/// layout it prints in, reads them so.
pub fn spread(printed: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut lines = printed.lines();
    while let Some(line) = lines.next() {
        if line == "[" {
            for inside in lines.by_ref() {
                if inside == "]" {
                    break;
                }
                let inside = inside.strip_prefix("    ").unwrap_or(inside);
                if inside.starts_with("… and ") {
                    out.push(inside.to_string());
                    continue;
                }
                // A line of items without parts (numbers, text in quotes, names) is spread; any
                // other line is one item, or a line of an item written over several, and is
                // kept as it stands.
                let item = inside.strip_suffix(',').unwrap_or(inside);
                match list_items(&format!("[{item}]")) {
                    Some(items) if plain_line(item) => out.extend(items),
                    _ => out.push(item.to_string()),
                }
            }
            continue;
        }
        match list_items(line) {
            Some(items) if !items.is_empty() => out.extend(items),
            _ => out.push(line.to_string()),
        }
    }
    out
}

/// Whether a line of a list written over several lines holds items without parts: each of
/// them text in quotes or a word with no space, as a number, a name or `NA` is.
fn plain_line(line: &str) -> bool {
    let mut in_text = false;
    let mut escaped = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if in_text {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_text = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_text = true,
            ',' if chars.peek() == Some(&' ') => {
                chars.next();
            }
            ' ' | '[' | '{' | '(' | ':' => return false,
            _ => {}
        }
    }
    true
}

/// [`spread`] as text: the lines joined, each ending in a line break, so that a test written for
/// lists printed one item to a line compares the whole of what a script printed.
pub fn spread_text(printed: &str) -> String {
    spread(printed)
        .iter()
        .map(|line| format!("{line}\n"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_items_of_a_printed_list_are_read_back() {
        let items = |line: &str| list_items(line).unwrap();
        assert_eq!(items("[]"), Vec::<String>::new());
        assert_eq!(items("[1, 2.5, NA]"), ["1", "2.5", "NA"]);
        assert_eq!(
            items(r#"["a, b", "c", "", "say \"hi\"\\ \n", "[0,100)"]"#),
            ["a, b", "c", "", "say \"hi\"\\ \n", "[0,100)"]
        );
        assert_eq!(
            items(r#"[[1, 2], {a: 1, b: "x, y"}, { age, region }, {}]"#),
            ["[1, 2]", r#"{a: 1, b: "x, y"}"#, "{ age, region }", "{}"]
        );
        assert_eq!(items("[TestResult: test, m]"), ["TestResult: test", "m"]);
        for not_a_list in [
            "", "1", "[0,100)", "[1, 2", "a, b]", "[1,2]", "[\"a]", "[1, ]",
        ] {
            assert_eq!(list_items(not_a_list), None, "{not_a_list}");
        }
    }

    #[test]
    fn printed_lists_are_spread_one_item_to_a_line() {
        let printed = "3\n[1, 2]\n[]\nframe\n[\n    \"a\", \"b, c\",\n    \"d\",\n    … and 2 more items\n]\n[\n    [1, 2],\n    {a: 1},\n    RegFit: reg, y ~ x,\n    dag {\n        a -> b\n    },\n]\n";
        assert_eq!(
            spread(printed),
            [
                "3",
                "1",
                "2",
                "[]",
                "frame",
                "a",
                "b, c",
                "d",
                "… and 2 more items",
                "[1, 2]",
                "{a: 1}",
                "RegFit: reg, y ~ x",
                "dag {",
                "    a -> b",
                "}"
            ]
        );
        assert_eq!(spread_text("1\n[2, 3]\n"), "1\n2\n3\n");
        assert_eq!(spread_text(""), "");
    }
}
