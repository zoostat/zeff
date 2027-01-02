//! `zeff.toml`, the file that makes a folder a project (Engine and Project Specification,
//! section 2).
//!
//! ```toml
//! [project]
//! name = "schooling"
//! zeff = "0.1.0"          # the exact engine version; never a range
//! edition = "preview"     # "2027" from 1.0.0
//! memory = "3.5GB"        # optional
//! cache = "10GB"          # optional
//! network = false         # optional
//! run = ["scripts/clean.zeff", "scripts/fit.zeff"]   # optional: the scripts, in their order
//!
//! [data]
//! lfs = {}                     # its folder on each machine: `~/.zeff/config.toml`, [roots]
//! shared = { path = "../shared" }  # a folder the same from the project on every machine
//! ```
//!
//! Every problem in the file is reported at once, each at the value that causes it. An unknown key
//! is an error, not a warning: a setting that is silently ignored would break the promise that a
//! copied project re-runs unchanged.

use toml::de::{DeTable, DeValue};
use zeff_diagnostics::{Diagnostic, Diagnostics, Span, did_you_mean};

/// The editions this engine knows. Before 1.0.0 the only one is `"preview"` (section 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edition {
    Preview,
}

impl Edition {
    pub fn name(self) -> &'static str {
        match self {
            Edition::Preview => "preview",
        }
    }
}

/// A folder outside the project that scripts may read, declared under `[data]`.
///
/// The project names the root. Where it lies on a machine is that machine's to say, in
/// `~/.zeff/config.toml` under `[roots]` (open decision #231, L7), so that collaborators share
/// one `zeff.toml`. A `path` in the project file is a relative one, the same from the project
/// on every machine, such as a folder beside it in one repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataRoot {
    pub name: String,
    /// As written, relative to the project folder; `None` when only the machine names it.
    pub path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub name: String,
    /// The engine version the project pins, exactly.
    pub zeff: String,
    /// Where the pin is written in `zeff.toml`, for messages about it.
    pub zeff_span: Span,
    pub edition: Edition,
    /// The memory budget as written (`"3.5GB"`); it is applied by the engine worker (0.7.0).
    pub memory: Option<String>,
    /// The room the cache in `.zeff/cache/` may take on disk, as written (`"10GB"`; section
    /// 8.3, point 7; open decision #422); `zeff run` keeps the cache within it
    /// (`crate::cache_space`).
    pub cache: Option<String>,
    pub network: bool,
    /// The folders of the project, beside `output/`, that a script may write into (section 2,
    /// "Writes"; open decision #231, L1): each a path from the project folder, its parts as
    /// written, without a `/` at either end.
    pub writable: Vec<String>,
    /// The scripts of the project in the order they run (section 2, "Several scripts"; open
    /// decision #395): each a path from the project folder, as `zeff run` takes one. Empty
    /// where the project lists none, and `zeff run` alone then runs `scripts/main.zeff`.
    pub run: Vec<String>,
    pub data_roots: Vec<DataRoot>,
}

const PROJECT_KEYS: [&str; 8] = [
    "name", "zeff", "edition", "memory", "cache", "network", "writable", "run",
];

/// The key of `[project]` that lists the scripts in their order.
pub const RUN: &str = "run";

/// Why a path cannot be listed under `run`; `None` for one that can.
fn unlisted_script(text: &str) -> Option<(String, String)> {
    const AS: &str = "each script by its path from the project folder, as in `run = [\"scripts/clean.zeff\", \"scripts/fit.zeff\"]`";
    let example = format!("list {AS}");
    if text.trim().is_empty() {
        return Some(("a script of `run` needs a name".into(), example));
    }
    if text.contains('\\') {
        return Some((
            format!("the script `{text}` of `run` uses `\\`"),
            "write `/` between folders, on every system".into(),
        ));
    }
    let parts: Vec<&str> = text.split('/').filter(|p| !p.is_empty()).collect();
    if machine_path(text)
        || text.contains(':')
        || parts.iter().any(|part| *part == ".." || *part == ".")
    {
        return Some((
            format!("the script `{text}` of `run` is not named from the project folder"),
            example,
        ));
    }
    if !text.ends_with(".zeff") || parts.last().is_none_or(|name| *name == ".zeff") {
        return Some((
            format!("`{text}` of `run` is not a script"),
            format!("the name of a script ends in `.zeff`. List {AS}"),
        ));
    }
    if parts.len() < 2 || parts[0] != "scripts" {
        return Some((
            format!("the script `{text}` of `run` is not in `scripts/`"),
            format!("the scripts of a project live in `scripts/`. List {AS}"),
        ));
    }
    None
}

/// The folders at the top of a project that no script writes into, whatever `writable` says
/// (open decision #231, L2): the scripts, the project's functions and the engine's own two.
pub const KEPT_FOLDERS: [&str; 4] = ["scripts", "functions", ".zeff", ".zemp"];

/// Why a folder cannot be declared writable; `None` for one that can.
fn unwritable_folder(text: &str) -> Option<(String, String)> {
    let example =
        "write a folder of the project, as in `writable = [\"data/derived\"]`".to_string();
    if text.trim().is_empty() {
        return Some(("a writable folder needs a name".into(), example));
    }
    if text.contains('\\') {
        return Some((
            format!("the writable folder `{text}` uses `\\`"),
            "write `/` between folders, on every system".into(),
        ));
    }
    let bytes = text.as_bytes();
    let absolute = text.starts_with('/')
        || (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':');
    let parts: Vec<&str> = text.split('/').filter(|p| !p.is_empty()).collect();
    if absolute || text.contains(':') {
        return Some((
            format!("the writable folder `{text}` is outside the project"),
            "a script writes only inside its project. ".to_string() + &example,
        ));
    }
    if parts.contains(&"..") {
        return Some((
            format!("the writable folder `{text}` has `..` among its parts"),
            "name the folder by its path from the project folder. ".to_string() + &example,
        ));
    }
    if parts.iter().all(|p| *p == ".") {
        return Some((
            format!("`{text}` is the project folder itself"),
            "the whole project is never writable: it holds the scripts and `zeff.toml`. "
                .to_string()
                + &example,
        ));
    }
    if parts.contains(&".") {
        return Some((
            format!("the writable folder `{text}` has a `.` among its parts"),
            example,
        ));
    }
    let first = parts[0].to_lowercase();
    if KEPT_FOLDERS.contains(&first.as_str()) {
        let why = match first.as_str() {
            "scripts" => "it holds the project's scripts",
            "functions" => "it holds the project's functions",
            _ => "the engine keeps it for itself",
        };
        return Some((
            format!("`{text}` cannot be made writable: {why}"),
            "no script writes into `scripts/`, `functions/`, `.zeff/` or `.zemp/`. ".to_string()
                + &example,
        ));
    }
    None
}
const TOP_KEYS: [&str; 3] = ["project", "data", "packages"];

/// Whether `text` is an exact version: three numbers, and an optional pre-release tag (a
/// development build is `0.1.0-dev`).
pub fn is_exact_version(text: &str) -> bool {
    let (numbers, tag) = match text.split_once('-') {
        Some((numbers, tag)) => (numbers, Some(tag)),
        None => (text, None),
    };
    let parts: Vec<&str> = numbers.split('.').collect();
    let numeric = |p: &&str| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit());
    parts.len() == 3
        && parts.iter().all(numeric)
        && tag.is_none_or(|t| {
            !t.is_empty()
                && t.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        })
}

/// Whether `text` is a size such as `3.5GB`: a positive number and KB, MB or GB.
fn is_size(text: &str) -> bool {
    crate::budget::parse_size(text).is_some()
}

/// A name a data root may have: letters, digits and `_`, not starting with a digit.
/// A path that names a folder of one machine: absolute, a drive, or from the home folder.
fn machine_path(text: &str) -> bool {
    let bytes = text.as_bytes();
    text.starts_with('/')
        || text.starts_with('\\')
        || text.starts_with('~')
        || (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
}

fn is_root_name(text: &str) -> bool {
    text.chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The `[project]` table once it is known to be sound.
struct Project {
    name: String,
    zeff: String,
    zeff_span: Span,
    edition: Edition,
    memory: Option<String>,
    cache: Option<String>,
    network: bool,
    writable: Vec<String>,
    run: Vec<String>,
}

struct Parser<'a> {
    file: &'a str,
    found: Diagnostics,
}

fn span_of<T>(spanned: &toml::Spanned<T>) -> Span {
    let range = spanned.span();
    Span::new(range.start, range.end)
}

fn kind(value: &DeValue<'_>) -> &'static str {
    match value {
        DeValue::String(_) => "text",
        DeValue::Integer(_) => "a whole number",
        DeValue::Float(_) => "a number",
        DeValue::Boolean(_) => "true or false",
        DeValue::Datetime(_) => "a date",
        DeValue::Array(_) => "a list",
        DeValue::Table(_) => "a table",
    }
}

impl Parser<'_> {
    fn error(
        &mut self,
        code: &str,
        message: impl Into<String>,
        span: Span,
        label: impl Into<String>,
        help: Option<String>,
    ) {
        let mut diagnostic = Diagnostic::error(code, message)
            .in_file(self.file)
            .primary(span, label);
        if let Some(help) = help {
            diagnostic = diagnostic.help(help);
        }
        self.found.push(diagnostic);
    }

    fn content(
        &mut self,
        message: impl Into<String>,
        span: Span,
        label: impl Into<String>,
        help: Option<String>,
    ) {
        self.error("Z0713", message, span, label, help);
    }

    /// Every key of `table` that is not in `allowed` is an error, with a suggestion if one is near.
    fn unknown_keys(&mut self, table: &DeTable<'_>, allowed: &[&str], place: &str) {
        for (key, _) in table.iter() {
            let name: &str = key.get_ref();
            if !allowed.contains(&name) {
                let help = did_you_mean(name, allowed.iter().copied())
                    .map(|s| format!("did you mean `{s}`?"))
                    .or_else(|| Some(format!("{place} takes: {}", allowed.join(", "))));
                self.content(
                    format!("unknown key `{name}` in {place}"),
                    span_of(key),
                    "not a setting of Zeff",
                    help,
                );
            }
        }
    }

    fn string(&mut self, table: &DeTable<'_>, key: &str, place: &str) -> Option<(String, Span)> {
        let (_, value) = table.get_key_value(key)?;
        match value.get_ref() {
            DeValue::String(text) => Some((text.to_string(), span_of(value))),
            other => {
                self.content(
                    format!("`{key}` in {place} must be text"),
                    span_of(value),
                    format!("this is {}", kind(other)),
                    Some(format!(
                        "write it between quotation marks, as in `{key} = \"...\"`"
                    )),
                );
                None
            }
        }
    }

    fn project(&mut self, table: &DeTable<'_>, whole: Span) -> Option<Project> {
        self.unknown_keys(table, &PROJECT_KEYS, "[project]");
        let name = self.string(table, "name", "[project]");
        if let Some((text, span)) = &name
            && text.trim().is_empty()
        {
            self.content(
                "the project needs a name",
                *span,
                "empty",
                Some("write a name such as `schooling`".into()),
            );
        }
        let zeff = self.string(table, "zeff", "[project]");
        if let Some((text, span)) = &zeff
            && !is_exact_version(text)
        {
            let exact = text.trim_start_matches(|c: char| !c.is_ascii_digit());
            self.content(
                format!("`zeff = \"{text}\"` is not an exact version"),
                *span,
                "pin one exact engine version",
                Some(if is_exact_version(exact) {
                    format!("write `zeff = \"{exact}\"`. A project never takes a range, so that it re-runs unchanged")
                } else {
                    "write three numbers, as in `zeff = \"0.1.0\"`. A project never takes a range".to_string()
                }),
            );
        }
        let edition = self.string(table, "edition", "[project]");
        let edition = edition.and_then(|(text, span)| self.edition(&text, span));
        let memory = self.string(table, "memory", "[project]");
        if let Some((text, span)) = &memory
            && !is_size(text)
        {
            self.content(
                format!("`memory = \"{text}\"` is not a size"),
                *span,
                "expected a number and KB, MB or GB",
                Some("write a size such as `memory = \"3.5GB\"`".into()),
            );
        }
        let cache = self.string(table, "cache", "[project]");
        if let Some((text, span)) = &cache
            && !is_size(text)
        {
            self.content(
                format!("`cache = \"{text}\"` is not a size"),
                *span,
                "expected a number and KB, MB or GB",
                Some("write a size such as `cache = \"10GB\"`".into()),
            );
        }
        let network = match table.get_key_value("network") {
            None => Some(false),
            Some((_, value)) => match value.get_ref() {
                DeValue::Boolean(b) => Some(*b),
                other => {
                    self.content(
                        "`network` in [project] must be true or false",
                        span_of(value),
                        format!("this is {}", kind(other)),
                        Some("write `network = true` to let `fetch` reach the network, or leave it out".into()),
                    );
                    None
                }
            },
        };
        let writable = self.writable(table);
        let run = self.run(table);
        for key in ["name", "zeff", "edition"] {
            if !table.contains_key(key) {
                self.content(
                    format!("[project] needs `{key}`"),
                    whole,
                    format!("`{key}` is missing"),
                    Some(match key {
                        "name" => "add `name = \"schooling\"`".to_string(),
                        "zeff" => format!(
                            "add `zeff = \"{}\"`, the engine version the project runs on",
                            crate::VERSION
                        ),
                        _ => "add `edition = \"preview\"`".to_string(),
                    }),
                );
            }
        }
        let (zeff, zeff_span) = zeff?;
        Some(Project {
            name: name?.0,
            zeff,
            zeff_span,
            edition: edition?,
            memory: memory.map(|m| m.0),
            cache: cache.map(|c| c.0),
            network: network?,
            writable: writable?,
            run: run?,
        })
    }

    /// `run` of `[project]`: the scripts in the order they run (open decision #395). Each is
    /// kept with its parts joined by `/`. A list is of one script at least, and names none
    /// twice, since a script has one place in the order.
    fn run(&mut self, table: &DeTable<'_>) -> Option<Vec<String>> {
        let Some((_, value)) = table.get_key_value(RUN) else {
            return Some(Vec::new());
        };
        let example = "write `run = [\"scripts/clean.zeff\", \"scripts/fit.zeff\"]`";
        let DeValue::Array(items) = value.get_ref() else {
            self.content(
                "`run` in [project] must be a list of scripts",
                span_of(value),
                format!("this is {}", kind(value.get_ref())),
                Some(example.into()),
            );
            return None;
        };
        if items.is_empty() {
            self.content(
                "`run` in [project] lists no script",
                span_of(value),
                "an empty list",
                Some(format!(
                    "list the scripts in the order they run, or leave `run` out, and `zeff run` alone runs `scripts/main.zeff`. To list them, {example}"
                )),
            );
            return None;
        }
        let mut scripts: Vec<String> = Vec::new();
        for item in items {
            let DeValue::String(text) = item.get_ref() else {
                self.content(
                    "a script of `run` must be text",
                    span_of(item),
                    format!("this is {}", kind(item.get_ref())),
                    Some(format!(
                        "write it between quotation marks. To list scripts, {example}"
                    )),
                );
                continue;
            };
            if let Some((message, help)) = unlisted_script(text) {
                self.content(message, span_of(item), "cannot be listed", Some(help));
                continue;
            }
            let script = text
                .split('/')
                .filter(|p| !p.is_empty())
                .collect::<Vec<&str>>()
                .join("/");
            if scripts.contains(&script) {
                self.content(
                    format!("`run` lists `{script}` twice"),
                    span_of(item),
                    "listed before",
                    Some("a script has one place in the order. To run its statements again, put them in a script of their own".into()),
                );
                continue;
            }
            scripts.push(script);
        }
        // A fault in the list is an error said above, and the file is refused for it.
        Some(scripts)
    }

    /// `writable` of `[project]`: a list of folders of the project (section 2, "Writes"). Each
    /// is kept with its parts joined by `/`; one named twice is kept once.
    fn writable(&mut self, table: &DeTable<'_>) -> Option<Vec<String>> {
        let Some((_, value)) = table.get_key_value("writable") else {
            return Some(Vec::new());
        };
        let DeValue::Array(items) = value.get_ref() else {
            self.content(
                "`writable` in [project] must be a list of folders",
                span_of(value),
                format!("this is {}", kind(value.get_ref())),
                Some("write `writable = [\"data/derived\"]`".into()),
            );
            return None;
        };
        let mut folders: Vec<String> = Vec::new();
        let mut sound = true;
        for item in items {
            let DeValue::String(text) = item.get_ref() else {
                self.content(
                    "a writable folder must be text",
                    span_of(item),
                    format!("this is {}", kind(item.get_ref())),
                    Some(
                        "write it between quotation marks, as in `writable = [\"data/derived\"]`"
                            .into(),
                    ),
                );
                sound = false;
                continue;
            };
            if let Some((message, help)) = unwritable_folder(text) {
                self.content(
                    message,
                    span_of(item),
                    "cannot be made writable",
                    Some(help),
                );
                sound = false;
                continue;
            }
            let folder = text
                .split('/')
                .filter(|p| !p.is_empty())
                .collect::<Vec<&str>>()
                .join("/");
            if !folders.contains(&folder) {
                folders.push(folder);
            }
        }
        sound.then_some(folders)
    }

    /// An edition this engine knows, or Z0706 naming the engine that does (section 2, "Editions").
    fn edition(&mut self, text: &str, span: Span) -> Option<Edition> {
        match text {
            "preview" => Some(Edition::Preview),
            "2027" => {
                self.error(
                    "Z0706",
                    "edition 2027 needs a newer Zeff",
                    span,
                    format!("this is Zeff {}", crate::VERSION),
                    Some("edition 2027 is declared by Zeff 1.0.0. Until then the only edition is `\"preview\"`".into()),
                );
                None
            }
            other => {
                self.error(
                    "Z0706",
                    format!("`{other}` is not an edition this Zeff knows"),
                    span,
                    "unknown edition",
                    Some("before Zeff 1.0.0 the only edition is `\"preview\"`".into()),
                );
                None
            }
        }
    }

    fn data(&mut self, table: &DeTable<'_>) -> Vec<DataRoot> {
        let mut roots = Vec::new();
        for (key, value) in table.iter() {
            let name: &str = key.get_ref();
            if !is_root_name(name) || name == "zeff" || name.len() == 1 {
                let (message, help) = if name == "zeff" {
                    (
                        "`zeff` is the name of the data root that ships with the engine",
                        "choose another name for this folder",
                    )
                } else if is_root_name(name) {
                    (
                        "a data root's name has two characters or more",
                        "one letter before `:` is read as a disk of Windows, as in `D:/surveys`. Write a name such as `lfs`",
                    )
                } else {
                    (
                        "a data root is named with letters, digits and `_`",
                        "write a name such as `lfs`",
                    )
                };
                self.content(
                    message,
                    span_of(key),
                    "cannot be used as a data root",
                    Some(help.to_string()),
                );
                continue;
            }
            let DeValue::Table(inner) = value.get_ref() else {
                self.content(
                    format!("the data root `{name}` must be a table"),
                    span_of(value),
                    format!("this is {}", kind(value.get_ref())),
                    Some(format!(
                        "write `{name} = {{}}`, and give its folder on this machine in ~/.zeff/config.toml under [roots]"
                    )),
                );
                continue;
            };
            for (inner_key, _) in inner.iter() {
                let allowed = ["path"];
                if !allowed.contains(&inner_key.get_ref().as_ref()) {
                    self.content(
                        format!(
                            "unknown key `{}` in the data root `{name}`",
                            inner_key.get_ref()
                        ),
                        span_of(inner_key),
                        "a data root has only a `path`",
                        None,
                    );
                }
            }
            match self.string(inner, "path", &format!("the data root `{name}`")) {
                Some((path, span)) if path.trim().is_empty() => {
                    self.content(
                        "a data root's `path` is empty",
                        span,
                        "empty",
                        Some(format!(
                            "write `{name} = {{}}` and give the folder in ~/.zeff/config.toml under [roots]"
                        )),
                    );
                }
                // A folder of one machine: each machine says where the root lies on it (L7).
                Some((path, span)) if machine_path(&path) => {
                    self.content(
                        format!("the data root `{name}` names a folder of one machine"),
                        span,
                        "the folder of this machine alone",
                        Some(format!(
                            "write `{name} = {{}}` here, and on each machine `{name} = \"{path}\"` under [roots] in ~/.zeff/config.toml. Then collaborators share this file"
                        )),
                    );
                }
                Some((path, span)) if path.contains('\\') => {
                    self.content(
                        format!("the data root `{name}` uses `\\`"),
                        span,
                        "paths are written with `/` on every system",
                        Some("write `/` between folders".into()),
                    );
                }
                Some((path, _)) => roots.push(DataRoot {
                    name: name.to_string(),
                    path: Some(path),
                }),
                None if !inner.contains_key("path") => roots.push(DataRoot {
                    name: name.to_string(),
                    path: None,
                }),
                None => {}
            }
        }
        roots
    }
}

/// Read the text of a `zeff.toml`. `file` is the name used in the messages. On any problem every
/// problem found is returned.
pub fn parse_manifest(file: &str, text: &str) -> Result<Manifest, Diagnostics> {
    let mut parser = Parser {
        file,
        found: Diagnostics::new(),
    };
    let document = match DeTable::parse(text) {
        Ok(document) => document,
        Err(error) => {
            let message = error.message().to_string();
            let span = error
                .span()
                .map(|r| Span::new(r.start, r.end))
                .unwrap_or(Span::new(0, 0));
            parser.error(
                "Z0712",
                format!("zeff.toml is not valid TOML: {message}"),
                span,
                message,
                Some(
                    "a project file looks like `[project]` followed by `name = \"...\"` lines"
                        .into(),
                ),
            );
            return Err(parser.found);
        }
    };
    let root = document.get_ref();
    let first_line = text.find('\n').unwrap_or(text.len()).max(1).min(text.len());
    let whole = Span::new(0, first_line);
    parser.unknown_keys(root, &TOP_KEYS, "zeff.toml");

    let project = match root.get_key_value("project") {
        None => {
            parser.content(
                "zeff.toml needs a [project] table",
                whole,
                "no [project]",
                Some(format!(
                    "start the file with `[project]`, `name = \"...\"`, `zeff = \"{}\"` and `edition = \"preview\"`",
                    crate::VERSION
                )),
            );
            None
        }
        Some((key, value)) => match value.get_ref() {
            DeValue::Table(table) => parser.project(table, span_of(key)),
            other => {
                parser.content(
                    "`project` must be a table",
                    span_of(value),
                    format!("this is {}", kind(other)),
                    Some("write `[project]` on a line of its own".into()),
                );
                None
            }
        },
    };

    let mut data_roots = Vec::new();
    if let Some((key, value)) = root.get_key_value("data") {
        match value.get_ref() {
            DeValue::Table(table) => data_roots = parser.data(table),
            other => parser.content(
                "`data` must be a table of data roots",
                span_of(key),
                format!("this is {}", kind(other)),
                Some("write `[data]` and then `lfs = {}`".into()),
            ),
        }
    }

    if let Some((key, value)) = root.get_key_value("packages") {
        let empty = matches!(value.get_ref(), DeValue::Table(t) if t.is_empty());
        if !empty {
            parser.content(
                "third-party packages are not available yet",
                span_of(key),
                "[packages] must be empty",
                Some("third-party packages arrive with Zeff 2.0. Every function of this release is built in".into()),
            );
        }
    }

    if !parser.found.is_empty() {
        // In the order of the file, not the order in which the checks ran.
        let mut all = parser.found.into_vec();
        all.sort_by_key(|d| d.labels.first().map_or(0, |l| l.span.start));
        let mut sorted = Diagnostics::new();
        all.into_iter().for_each(|d| sorted.push(d));
        return Err(sorted);
    }
    match project {
        Some(project) => Ok(Manifest {
            name: project.name,
            zeff: project.zeff,
            zeff_span: project.zeff_span,
            edition: project.edition,
            memory: project.memory,
            cache: project.cache,
            network: project.network,
            writable: project.writable,
            run: project.run,
            data_roots,
        }),
        None => Err(parser.found),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_versions() {
        for good in ["0.1.0", "1.0.0", "12.3.45", "0.1.0-dev", "0.1.0-rc.1"] {
            assert!(is_exact_version(good), "{good}");
        }
        for bad in [
            "0.1", "^0.1.0", "~0.1.0", ">=0.1.0", "0.1.x", "1.0.0-", "", "v0.1.0", "0.1.0.0",
        ] {
            assert!(!is_exact_version(bad), "{bad}");
        }
    }

    #[test]
    fn sizes() {
        for good in ["3.5GB", "512MB", "1GB", "64KB", "0.5GB"] {
            assert!(is_size(good), "{good}");
        }
        for bad in ["3.5 GB", "GB", "0GB", "-1GB", "3.5gb", "3.5TB", "3.5", ""] {
            assert!(!is_size(bad), "{bad}");
        }
    }

    #[test]
    fn folders_that_can_and_cannot_be_declared_writable() {
        for good in [
            "data",
            "data/derived",
            "paper/tables/",
            "Output",
            "scripts2",
            "a/scripts",
        ] {
            assert!(unwritable_folder(good).is_none(), "{good}");
        }
        for bad in [
            "",
            " ",
            ".",
            "./",
            "a/./b",
            "..",
            "../x",
            "a/../../x",
            "/tmp",
            "C:/x",
            "lfs:x",
            "a\\b",
            "scripts",
            "Scripts/x",
            "functions",
            ".zeff",
            ".zeff/cache",
            ".ZEMP",
            ".zemp/views",
        ] {
            assert!(unwritable_folder(bad).is_some(), "{bad}");
        }
    }

    #[test]
    fn root_names() {
        assert!(is_root_name("lfs") && is_root_name("_x1") && is_root_name("Survey"));
        assert!(
            !is_root_name("")
                && !is_root_name("1x")
                && !is_root_name("a-b")
                && !is_root_name("a b")
        );
    }
}
