//! Where the result cache keeps its results (Engine and Project Specification, section 8.3,
//! point 4, and section 8.7): under `.zeff/cache/results/` of the project, an entry for each
//! key (`crate::result_cache`), and under `tables/` there each table a kept value holds, as
//! its Arrow file, named by the hash of that file.
//!
//! An entry is what a statement gave: what it printed, the messages it raised, the value a
//! `let` bound, in the schema of results (`crate::result_schema`), and what the statement
//! met as it ran that no key can hold, the files it read and, where it drew random numbers,
//! the seed and its place among the statements that draw. A run that finds an entry under a
//! statement's key looks at each of these again, and takes the result only where all of them
//! are as they were. The run itself does that (`crate::interpreter`); this module reads and
//! writes.
//!
//! A table is kept once however many results hold it: a frame, and every fit made on it. Its
//! name is the hash of its bytes, so a file that is there and whole is the right one. Beside
//! each table lies a small file with the table's size and times as they were when it was
//! written, and a table that still has them is taken as written, by the rule of the hashes
//! (`crate::hashes`); any other is read whole and hashed before it is believed.
//!
//! The cache is never needed for a right answer. Whatever fails here, an entry that is not
//! what this engine writes, a table that is missing or damaged, a folder that cannot be
//! written, is passed over in silence, and the statement is computed.

use crate::fs::{Copies, FileSystem};
use crate::hashes::ensure_folder;
use crate::interpreter::ResultFacts;
use crate::result_schema::Identity;
use crate::result_schema::json::Json;
use std::path::{Path, PathBuf};
use zeff_columns::Table;
use zeff_diagnostics::{Diagnostic, Edit, Fix, Label, Severity, Span};

/// The folder of the entries, under the project, and the folder of the tables.
pub const RESULTS_FOLDER: &str = ".zeff/cache/results";
pub const TABLES_FOLDER: &str = ".zeff/cache/results/tables";

/// The version of an entry and of the small file beside a table.
const VERSION: usize = 1;

/// A table is written for a result only where it is no larger than this, and
/// [`BYTES_A_MICROSECOND`] more for each microsecond its statement took: a large frame that
/// a fast statement gives costs as much to write as to make again, and twice the room.
pub const BYTES_ALWAYS: u64 = 16 * 1024 * 1024;
/// 256 MiB for each second.
pub const BYTES_A_MICROSECOND: u64 = 268;

/// The result cache of one run: where it keeps, the files of the run, which say what a
/// statement met and are asked whether a file still holds what it held, and how the run
/// uses the cache.
pub struct Results<'a> {
    pub fs: &'a dyn FileSystem,
    /// The project's folder.
    pub root: &'a Path,
    pub files: &'a crate::run::ProjectFiles<'a>,
    /// `zeff run --fresh`: no kept result is read. What the run computes is kept.
    pub fresh: bool,
    /// A statement that took less than this many microseconds is not kept: it is computed
    /// again sooner than its entry is read.
    pub from_us: i64,
    /// The hash of the project's code as this run reads it ([`sources_hash`]).
    pub sources: String,
}

/// The stretches of text that a kept result may point into, so that a place is found again
/// once the text around it has changed: the statement, and then each function of the project
/// the statement reaches, in the order of its key. Each is a file and a stretch of it. The
/// key holds the text of every one of them, so a place counted from the start of its stretch
/// points at the same words wherever the stretch has moved to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anchors {
    pub stretches: Vec<(String, Span)>,
    /// The files of the project that hold code: the script and the modules. A place in any
    /// other file, one of the engine's own, stands for as long as the engine does.
    pub files: Vec<String>,
}

/// A place as it is kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// Counted from the start of a stretch of [`Anchors`].
    Within(usize),
    /// As it was written: a place in a file that is none of the project's code, or no place
    /// at all.
    Fixed,
}

impl Anchors {
    /// How the spans of `file` are kept, all of them by one rule. `None` where they lie in
    /// the project's code and no one stretch holds them all: such a place would stand only
    /// while that code is the same to the byte, and what points there is not kept.
    fn place_of(&self, file: &str, spans: &[Span]) -> Option<Place> {
        if spans.is_empty() {
            return Some(Place::Fixed);
        }
        let within = self.stretches.iter().position(|(of, stretch)| {
            of == file
                && spans
                    .iter()
                    .all(|span| stretch.start <= span.start && span.end <= stretch.end)
        });
        match within {
            Some(at) => Some(Place::Within(at)),
            None => (!self.files.iter().any(|of| of == file)).then_some(Place::Fixed),
        }
    }

    /// The span kept by `place` from `span` as it stands now, and the kept span back again.
    fn kept(&self, place: &Place, span: Span) -> Span {
        match place {
            Place::Within(at) => {
                let start = self.stretches[*at].1.start;
                Span::new(span.start - start, span.end - start)
            }
            Place::Fixed => span,
        }
    }

    fn restored(&self, place: &Place, file: &str, span: Span) -> Option<Span> {
        match place {
            Place::Within(at) => {
                let (of, stretch) = self.stretches.get(*at)?;
                let restored = Span::new(stretch.start + span.start, stretch.start + span.end);
                (of == file && restored.end <= stretch.end).then_some(restored)
            }
            Place::Fixed => Some(span),
        }
    }
}

/// A message as an entry keeps it: the message, with its places kept by one [`Place`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptMessage {
    pub place: Place,
    /// The message with every span as [`Anchors::kept`] gives it.
    pub message: Diagnostic,
}

/// The message as an entry keeps it, or `None` for one that is not kept, and its statement
/// with it: one that came through a chain of calls or passes, which only an error does, and
/// one that points into the project's code outside the statement and the functions it
/// reaches.
pub fn keep_message(message: &Diagnostic, script: &str, anchors: &Anchors) -> Option<KeptMessage> {
    if !message.chain.is_empty() {
        return None;
    }
    let file = message.file.as_deref().unwrap_or(script);
    let spans: Vec<Span> = message
        .labels
        .iter()
        .map(|label| label.span)
        .chain(
            message
                .fixes
                .iter()
                .flat_map(|fix| fix.edits.iter().map(|edit| edit.span)),
        )
        .collect();
    let place = anchors.place_of(file, &spans)?;
    let mut kept = message.clone();
    for label in &mut kept.labels {
        label.span = anchors.kept(&place, label.span);
    }
    for edit in kept.fixes.iter_mut().flat_map(|fix| fix.edits.iter_mut()) {
        edit.span = anchors.kept(&place, edit.span);
    }
    Some(KeptMessage {
        place,
        message: kept,
    })
}

/// The message a kept one was, with its places where the text now has them. `None` where a
/// place cannot be found, which a changed key rules out: the entry is then not believed.
pub fn restore_message(kept: &KeptMessage, script: &str, anchors: &Anchors) -> Option<Diagnostic> {
    let mut message = kept.message.clone();
    let file = message.file.clone().unwrap_or_else(|| script.to_string());
    for label in &mut message.labels {
        label.span = anchors.restored(&kept.place, &file, label.span)?;
    }
    for edit in message
        .fixes
        .iter_mut()
        .flat_map(|fix| fix.edits.iter_mut())
    {
        edit.span = anchors.restored(&kept.place, &file, edit.span)?;
    }
    Some(message)
}

/// A file the statement read, as an entry keeps it: the path as the script wrote it, the
/// hash of the bytes read, and where the read is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptRead {
    pub written: String,
    pub hash: String,
    pub script: String,
    pub place: Place,
    pub span: Span,
}

/// The read as an entry keeps it. A read written where no stretch holds it is kept as a
/// read of the statement itself, which is where its warning is printed in any case.
pub fn keep_read(read: &crate::run::FileRead, anchors: &Anchors) -> KeptRead {
    let (script, place, span) = match anchors.place_of(&read.script, &[read.span]) {
        Some(place @ Place::Within(_)) => {
            let span = anchors.kept(&place, read.span);
            (read.script.clone(), place, span)
        }
        _ => {
            let (script, stretch) = &anchors.stretches[0];
            (
                script.clone(),
                Place::Within(0),
                Span::new(0, stretch.end - stretch.start),
            )
        }
    };
    KeptRead {
        written: read.written.clone(),
        hash: read.hash.clone(),
        script,
        place,
        span,
    }
}

/// Where a kept read is written now.
pub fn restore_read(read: &KeptRead, anchors: &Anchors) -> Option<Span> {
    anchors.restored(&read.place, &read.script, read.span)
}

/// The value a `let` bound, as an entry keeps it: its description, the hash of each of its
/// tables in the order of the description, its state the same way, and its identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptValue {
    pub description: String,
    pub tables: Vec<String>,
    pub state: Option<(String, Vec<String>)>,
    pub identity: Identity,
}

/// What a statement gave, and what it met.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The key it is kept under.
    pub key: String,
    pub printed: String,
    /// The messages the statement raised itself, as raised: before any pragma on the
    /// statement silenced one and before `--deny-warnings` refused one, which are both done
    /// again when the entry is used. The messages of the files it read are not among them:
    /// they are raised again by the reads.
    pub messages: Vec<KeptMessage>,
    /// What is said of the result of a statement that is an expression or a `print`. The
    /// facts of a `let` are taken from its value.
    pub facts: Option<ResultFacts>,
    /// Whether the run that kept it took the hash of each result, and the hash of this one.
    pub hashed: bool,
    pub hash: Option<String>,
    /// The value a `let` bound; `None` for any other statement.
    pub value: Option<KeptValue>,
    pub reads: Vec<KeptRead>,
    /// For a statement that drew from the run's stream: the seed, and its place among the
    /// statements that draw, from 1.
    pub drew: Option<(i64, u32)>,
    /// For a result that stands only in the project's text as it was, to the byte, since
    /// its value holds a place of it: the hash of that text ([`sources_hash`]).
    pub sources: Option<String>,
}

fn place_json(place: &Place) -> Json {
    match place {
        Place::Within(at) => Json::count(*at),
        Place::Fixed => Json::text("fixed"),
    }
}

fn place_of_json(json: &Json) -> Option<Place> {
    match json.as_str() {
        Some("fixed") => Some(Place::Fixed),
        Some(_) => None,
        None => json.as_count().map(Place::Within),
    }
}

fn span_json(span: Span) -> Json {
    Json::Array(vec![Json::count(span.start), Json::count(span.end)])
}

fn span_of_json(json: &Json) -> Option<Span> {
    match json.as_array()? {
        [start, end] => {
            let (start, end) = (start.as_count()?, end.as_count()?);
            (start <= end).then(|| Span::new(start, end))
        }
        _ => None,
    }
}

fn texts_of_json(json: &Json) -> Option<Vec<String>> {
    json.as_array()?
        .iter()
        .map(|item| item.as_str().map(str::to_string))
        .collect()
}

fn optional_text(json: &Json) -> Option<Option<String>> {
    match json {
        Json::Null => Some(None),
        other => other.as_str().map(|text| Some(text.to_string())),
    }
}

fn optional_count(json: &Json) -> Option<Option<u64>> {
    match json {
        Json::Null => Some(None),
        other => other.as_count().map(|n| Some(n as u64)),
    }
}

fn count_json(n: Option<u64>) -> Json {
    n.map_or(Json::Null, |n| Json::count(n as usize))
}

fn message_json(kept: &KeptMessage) -> Json {
    let message = &kept.message;
    Json::object(vec![
        ("code", Json::text(&message.code)),
        ("severity", Json::text(message.severity.word())),
        ("message", Json::text(&message.message)),
        ("file", Json::optional_text(message.file.as_deref())),
        ("place", place_json(&kept.place)),
        (
            "labels",
            Json::Array(
                message
                    .labels
                    .iter()
                    .map(|label| {
                        Json::object(vec![
                            ("span", span_json(label.span)),
                            ("text", Json::text(&label.text)),
                            ("primary", Json::Bool(label.primary)),
                        ])
                    })
                    .collect(),
            ),
        ),
        ("help", Json::texts(&message.help)),
        (
            "fixes",
            Json::Array(
                message
                    .fixes
                    .iter()
                    .map(|fix| {
                        Json::object(vec![
                            ("description", Json::text(&fix.description)),
                            (
                                "edits",
                                Json::Array(
                                    fix.edits
                                        .iter()
                                        .map(|edit| {
                                            Json::object(vec![
                                                ("span", span_json(edit.span)),
                                                ("replacement", Json::text(&edit.replacement)),
                                            ])
                                        })
                                        .collect(),
                                ),
                            ),
                        ])
                    })
                    .collect(),
            ),
        ),
        ("mark", Json::optional_text(message.mark.as_deref())),
        ("written", Json::Bool(message.written)),
        ("inside", Json::optional_text(message.inside.as_deref())),
    ])
}

fn message_of_json(json: &Json) -> Option<KeptMessage> {
    let severity = match json.get("severity")?.as_str()? {
        "error" => Severity::Error,
        "warning" => Severity::Warning,
        "note" => Severity::Note,
        _ => return None,
    };
    let labels = json
        .get("labels")?
        .as_array()?
        .iter()
        .map(|label| {
            Some(Label {
                span: span_of_json(label.get("span")?)?,
                text: label.get("text")?.as_str()?.to_string(),
                primary: label.get("primary")?.as_bool()?,
            })
        })
        .collect::<Option<Vec<Label>>>()?;
    let fixes = json
        .get("fixes")?
        .as_array()?
        .iter()
        .map(|fix| {
            Some(Fix {
                description: fix.get("description")?.as_str()?.to_string(),
                edits: fix
                    .get("edits")?
                    .as_array()?
                    .iter()
                    .map(|edit| {
                        Some(Edit {
                            span: span_of_json(edit.get("span")?)?,
                            replacement: edit.get("replacement")?.as_str()?.to_string(),
                        })
                    })
                    .collect::<Option<Vec<Edit>>>()?,
            })
        })
        .collect::<Option<Vec<Fix>>>()?;
    Some(KeptMessage {
        place: place_of_json(json.get("place")?)?,
        message: Diagnostic {
            code: json.get("code")?.as_str()?.to_string(),
            severity,
            message: json.get("message")?.as_str()?.to_string(),
            file: optional_text(json.get("file")?)?,
            labels,
            help: texts_of_json(json.get("help")?)?,
            fixes,
            mark: optional_text(json.get("mark")?)?,
            chain: Vec::new(),
            written: json.get("written")?.as_bool()?,
            inside: optional_text(json.get("inside")?)?,
        },
    })
}

impl Entry {
    /// The members of the entry, without the hash that closes it.
    fn members(&self) -> Vec<(&'static str, Json)> {
        vec![
            ("zeff_result_entry", Json::count(VERSION)),
            ("key", Json::text(&self.key)),
            ("printed", Json::text(&self.printed)),
            (
                "messages",
                Json::Array(self.messages.iter().map(message_json).collect()),
            ),
            (
                "facts",
                self.facts.as_ref().map_or(Json::Null, |facts| {
                    Json::object(vec![
                        ("name", Json::optional_text(facts.name.as_deref())),
                        ("type", Json::text(&facts.ty)),
                        ("rows", count_json(facts.rows)),
                        ("columns", count_json(facts.columns)),
                        ("length", count_json(facts.length)),
                        ("n", count_json(facts.n)),
                    ])
                }),
            ),
            ("hashed", Json::Bool(self.hashed)),
            ("hash", Json::optional_text(self.hash.as_deref())),
            (
                "value",
                self.value.as_ref().map_or(Json::Null, |value| {
                    Json::object(vec![
                        ("description", Json::text(&value.description)),
                        ("tables", Json::texts(&value.tables)),
                        (
                            "state",
                            value
                                .state
                                .as_ref()
                                .map_or(Json::Null, |(description, tables)| {
                                    Json::object(vec![
                                        ("description", Json::text(description)),
                                        ("tables", Json::texts(tables)),
                                    ])
                                }),
                        ),
                        ("identity", Json::text(&value.identity.hash)),
                        ("placed", Json::Bool(value.identity.placed)),
                    ])
                }),
            ),
            (
                "reads",
                Json::Array(
                    self.reads
                        .iter()
                        .map(|read| {
                            Json::object(vec![
                                ("path", Json::text(&read.written)),
                                ("hash", Json::text(&read.hash)),
                                ("script", Json::text(&read.script)),
                                ("place", place_json(&read.place)),
                                ("span", span_json(read.span)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "drew",
                self.drew.map_or(Json::Null, |(seed, place)| {
                    Json::object(vec![
                        ("seed", Json::int(seed)),
                        ("place", Json::count(place as usize)),
                    ])
                }),
            ),
            ("sources", Json::optional_text(self.sources.as_deref())),
        ]
    }

    /// The entry as its file holds it: its members, closed by the hash of those members as
    /// they are written, so that an entry cut short or changed by hand is not believed.
    pub fn write(&self) -> String {
        let mut members = self.members();
        let check = zeff_hash::hash_hex(Json::object(self.members()).write().as_bytes());
        members.push(("check", Json::text(check)));
        Json::object(members).write()
    }

    /// The entry a file holds, where it is one that this version writes and is whole.
    pub fn parse(text: &str) -> Option<Entry> {
        let json = Json::parse(text)?;
        if json.get("zeff_result_entry")?.as_count()? != VERSION {
            return None;
        }
        let facts = match json.get("facts")? {
            Json::Null => None,
            facts => Some(ResultFacts {
                name: optional_text(facts.get("name")?)?,
                ty: facts.get("type")?.as_str()?.to_string(),
                rows: optional_count(facts.get("rows")?)?,
                columns: optional_count(facts.get("columns")?)?,
                length: optional_count(facts.get("length")?)?,
                n: optional_count(facts.get("n")?)?,
            }),
        };
        let value = match json.get("value")? {
            Json::Null => None,
            value => Some(KeptValue {
                description: value.get("description")?.as_str()?.to_string(),
                tables: texts_of_json(value.get("tables")?)?,
                state: match value.get("state")? {
                    Json::Null => None,
                    state => Some((
                        state.get("description")?.as_str()?.to_string(),
                        texts_of_json(state.get("tables")?)?,
                    )),
                },
                identity: Identity {
                    hash: value.get("identity")?.as_str()?.to_string(),
                    placed: value.get("placed")?.as_bool()?,
                },
            }),
        };
        let reads = json
            .get("reads")?
            .as_array()?
            .iter()
            .map(|read| {
                Some(KeptRead {
                    written: read.get("path")?.as_str()?.to_string(),
                    hash: read.get("hash")?.as_str()?.to_string(),
                    script: read.get("script")?.as_str()?.to_string(),
                    place: place_of_json(read.get("place")?)?,
                    span: span_of_json(read.get("span")?)?,
                })
            })
            .collect::<Option<Vec<KeptRead>>>()?;
        let drew = match json.get("drew")? {
            Json::Null => None,
            drew => Some((
                drew.get("seed")?.as_int()?,
                u32::try_from(drew.get("place")?.as_count()?).ok()?,
            )),
        };
        let entry = Entry {
            key: json.get("key")?.as_str()?.to_string(),
            printed: json.get("printed")?.as_str()?.to_string(),
            messages: json
                .get("messages")?
                .as_array()?
                .iter()
                .map(message_of_json)
                .collect::<Option<Vec<KeptMessage>>>()?,
            facts,
            hashed: json.get("hashed")?.as_bool()?,
            hash: optional_text(json.get("hash")?)?,
            value,
            reads,
            drew,
            sources: optional_text(json.get("sources")?)?,
        };
        // The file is what this entry is written as, its closing hash among the rest: no
        // member is missing, none is there that this version does not write, and none was
        // changed.
        (entry.write() == text).then_some(entry)
    }
}

/// The hash of the text of a project's code: each file's name and text, the script first and
/// the modules in the order of their names. An entry that holds only in the text as it was
/// carries it.
pub fn sources_hash<'t>(
    script: (&str, &str),
    modules: impl Iterator<Item = (&'t str, &'t str)>,
) -> String {
    let mut modules: Vec<(&str, &str)> = modules.collect();
    modules.sort_unstable();
    let mut whole = String::new();
    for (name, text) in std::iter::once(script).chain(modules) {
        whole.push_str(&format!("{} {}\n{name}\n{text}\n", name.len(), text.len()));
    }
    zeff_hash::hash_hex(whole.as_bytes())
}

fn entry_place(root: &Path, key: &str) -> PathBuf {
    root.join(RESULTS_FOLDER).join(format!("{key}.json"))
}

/// A name of the cache is 64 hexadecimal digits: nothing else is made into a path.
fn is_a_hash(name: &str) -> bool {
    name.len() == 64
        && name
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The entry kept under `key`, where there is one and it is whole.
pub fn find(fs: &dyn FileSystem, root: &Path, key: &str) -> Option<Entry> {
    if !is_a_hash(key) {
        return None;
    }
    let place = entry_place(root, key);
    if !fs.is_file(&place) {
        return None;
    }
    let entry = Entry::parse(&fs.read_to_string(&place).ok()?)?;
    (entry.key == key).then_some(entry)
}

/// Keep the entry under its key, in the place of whatever was kept there. Whether it was
/// kept.
pub fn keep(fs: &dyn FileSystem, root: &Path, entry: &Entry) -> bool {
    is_a_hash(&entry.key)
        && ensure_folder(fs, root, RESULTS_FOLDER).is_ok()
        && fs
            .replace(&entry_place(root, &entry.key), entry.write().as_bytes())
            .is_ok()
}

/// A table, and an entry with the tables it names, as the cache's room counts them
/// (`crate::cache_space`).
pub fn table_item(hash: &str) -> String {
    format!("results/tables/{hash}")
}

pub fn items_of(entry: &Entry) -> Vec<String> {
    let mut items = vec![format!("results/{}", entry.key)];
    if let Some(value) = &entry.value {
        let of_state = value.state.iter().flat_map(|(_, tables)| tables);
        items.extend(
            value
                .tables
                .iter()
                .chain(of_state)
                .map(|hash| table_item(hash)),
        );
    }
    items
}

fn table_place(root: &Path, hash: &str) -> (PathBuf, PathBuf) {
    let folder = root.join(TABLES_FOLDER);
    (
        folder.join(format!("{hash}.arrow")),
        folder.join(format!("{hash}.json")),
    )
}

/// What the small file beside a table says: the table's size and times as it was written.
fn beside_text(info: &crate::fs::FileInfo) -> Option<String> {
    Some(
        Json::object(vec![
            ("zeff_result_table", Json::count(VERSION)),
            ("size", Json::count(usize::try_from(info.size).ok()?)),
            ("modified", Json::int(info.modified?)),
            ("changed", info.changed.map_or(Json::Null, Json::int)),
        ])
        .write(),
    )
}

/// Whether the table file is as it was when it was written, by its size and times.
fn as_written(fs: &dyn FileSystem, file: &Path, beside: &Path) -> bool {
    let Ok(info) = fs.metadata(file) else {
        return false;
    };
    fs.read_to_string(beside)
        .is_ok_and(|said| beside_text(&info).is_some_and(|now| now == said))
}

/// Whether the table whose Arrow file has the hash `hash` is kept, and as it was written.
pub fn has_table(fs: &dyn FileSystem, root: &Path, hash: &str) -> bool {
    if !is_a_hash(hash) {
        return false;
    }
    let (file, beside) = table_place(root, hash);
    fs.is_file(&file) && as_written(fs, &file, &beside)
}

/// Keep `table`, whose Arrow file has the hash `hash`. The file is hashed again on its way
/// out, and a file that is not the one the hash was taken of is left without its small
/// file, so that it is never taken as written and never passes for the table. Whether the
/// table is kept.
pub fn keep_table(
    fs: &dyn FileSystem,
    root: &Path,
    table: &Table,
    hash: &str,
    again: bool,
) -> bool {
    if !is_a_hash(hash) {
        return false;
    }
    if !again && has_table(fs, root, hash) {
        return true;
    }
    let (file, beside) = table_place(root, hash);
    let written_out = || -> std::io::Result<bool> {
        ensure_folder(fs, root, TABLES_FOLDER)?;
        // What the small file said of an earlier file is no longer so.
        if fs.is_file(&beside) {
            fs.replace(&beside, b"")?;
        }
        let mut seen = String::new();
        fs.replace_with(&file, &mut |out| {
            let mut passing = crate::imports::Passing {
                out,
                hasher: zeff_hash::Hasher::new(),
            };
            // The file as the hash of the table was taken of it, which leaves the table as
            // it was: no column still to be gathered is gathered for the cache's sake.
            zeff_columns::look_at_arrow_file(table, &mut passing).map_err(std::io::Error::other)?;
            seen = passing.hasher.finish_hex();
            Ok(())
        })?;
        if seen != hash {
            return Ok(false);
        }
        match beside_text(&fs.metadata(&file)?) {
            Some(said) => {
                fs.replace(&beside, said.as_bytes())?;
                Ok(true)
            }
            // A file system that keeps no times: the table is read whole and hashed each
            // time it is taken.
            None => Ok(true),
        }
    };
    written_out().unwrap_or(false)
}

/// The table whose Arrow file has the hash `hash`, where it is kept and whole: taken as
/// written by its size and times, and read whole and hashed otherwise. On a file system
/// that maps files it is mapped, and read only where its columns are used.
pub fn kept_table(fs: &dyn FileSystem, root: &Path, hash: &str) -> Option<Table> {
    if !is_a_hash(hash) {
        return None;
    }
    let (file, beside) = table_place(root, hash);
    if !fs.is_file(&file) {
        return None;
    }
    let mapped = fs.copies() == Copies::Mapped;
    let bytes = if mapped && as_written(fs, &file, &beside) {
        fs.map(&file).ok()?
    } else {
        let info = fs.metadata(&file).ok()?;
        let bytes = fs.read(&file).ok()?;
        if zeff_hash::hash_hex(&bytes) != hash {
            return None;
        }
        // The table is whole under other times, as after the project was copied to another
        // folder: they are noted, so that the next run maps it without reading it through.
        if !as_written(fs, &file, &beside)
            && fs.metadata(&file).ok().as_ref() == Some(&info)
            && let Some(said) = beside_text(&info)
        {
            let _ = fs.replace(&beside, said.as_bytes());
        }
        if mapped {
            drop(bytes);
            fs.map(&file).ok()?
        } else {
            bytes::Bytes::from(bytes)
        }
    };
    zeff_columns::read_copy(bytes, mapped).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::MemoryFileSystem;

    fn anchors() -> Anchors {
        Anchors {
            stretches: vec![
                ("scripts/main.zeff".to_string(), Span::new(100, 140)),
                ("functions/tools.zeff".to_string(), Span::new(20, 90)),
                ("scripts/main.zeff".to_string(), Span::new(300, 420)),
            ],
            files: vec![
                "scripts/main.zeff".to_string(),
                "functions/tools.zeff".to_string(),
            ],
        }
    }

    fn warning(file: &str, spans: &[(usize, usize)]) -> Diagnostic {
        let mut message = Diagnostic::warning("W1006", "1 observation drives a coefficient")
            .in_file(file)
            .help("check the row's values");
        for (at, (start, end)) in spans.iter().enumerate() {
            let span = Span::new(*start, *end);
            message = if at == 0 {
                message.primary(span, "here")
            } else {
                message.secondary(span, "and here")
            };
        }
        message
    }

    #[test]
    fn a_place_is_kept_from_the_start_of_its_stretch_and_found_where_the_stretch_moved() {
        let before = anchors();
        let in_statement = warning("scripts/main.zeff", &[(110, 118), (120, 139)]);
        let kept = keep_message(&in_statement, "scripts/main.zeff", &before).unwrap();
        assert_eq!(kept.place, Place::Within(0));
        assert_eq!(kept.message.labels[0].span, Span::new(10, 18));
        assert_eq!(kept.message.labels[1].span, Span::new(20, 39));
        // In a function of a module, and in a function of the script.
        let in_module = warning("functions/tools.zeff", &[(30, 40)]);
        let of_module = keep_message(&in_module, "scripts/main.zeff", &before).unwrap();
        assert_eq!(of_module.place, Place::Within(1));
        let in_function = warning("scripts/main.zeff", &[(310, 320)]);
        let of_function = keep_message(&in_function, "scripts/main.zeff", &before).unwrap();
        assert_eq!(of_function.place, Place::Within(2));
        // The text moved: three lines above the statement, a function before the other.
        let mut after = anchors();
        after.stretches[0].1 = Span::new(160, 200);
        after.stretches[1].1 = Span::new(500, 570);
        after.stretches[2].1 = Span::new(7, 127);
        let found = restore_message(&kept, "scripts/main.zeff", &after).unwrap();
        assert_eq!(found.labels[0].span, Span::new(170, 178));
        assert_eq!(found.labels[1].span, Span::new(180, 199));
        assert_eq!(
            Diagnostic {
                labels: in_statement.labels.clone(),
                ..found
            },
            in_statement
        );
        let found = restore_message(&of_module, "scripts/main.zeff", &after).unwrap();
        assert_eq!(found.labels[0].span, Span::new(510, 520));
        let found = restore_message(&of_function, "scripts/main.zeff", &after).unwrap();
        assert_eq!(found.labels[0].span, Span::new(17, 27));
        // Unchanged, every message comes back as it was.
        for message in [&in_statement, &in_module, &in_function] {
            let kept = keep_message(message, "scripts/main.zeff", &before).unwrap();
            assert_eq!(
                restore_message(&kept, "scripts/main.zeff", &before).as_ref(),
                Some(message)
            );
        }
    }

    #[test]
    fn a_place_in_the_projects_code_outside_every_stretch_is_not_kept() {
        let anchors = anchors();
        // Two places that no one stretch holds; a place of the project outside them all;
        // a place that begins in a stretch and ends past it; one in a module, outside its
        // function.
        for (file, spans) in [
            ("scripts/main.zeff", &[(110, 118), (310, 320)][..]),
            ("scripts/main.zeff", &[(200, 210)][..]),
            ("scripts/main.zeff", &[(130, 141)][..]),
            ("scripts/main.zeff", &[(99, 110)][..]),
            ("functions/tools.zeff", &[(5, 9)][..]),
        ] {
            let message = warning(file, spans);
            assert!(
                keep_message(&message, "scripts/main.zeff", &anchors).is_none(),
                "{file} {spans:?}"
            );
        }
        // A fix whose edit lies outside, under a label that lies inside.
        let mut fixed = warning("scripts/main.zeff", &[(110, 118)]);
        fixed.fixes.push(Fix {
            description: "write it above".to_string(),
            edits: vec![Edit {
                span: Span::new(90, 95),
                replacement: String::new(),
            }],
        });
        assert!(keep_message(&fixed, "scripts/main.zeff", &anchors).is_none());
        // A file of the engine's own stands as long as the engine does.
        let message = warning("zeff:core/summary.zeff", &[(5, 9)]);
        let kept = keep_message(&message, "scripts/main.zeff", &anchors).unwrap();
        assert_eq!(kept.place, Place::Fixed);
        assert_eq!(kept.message, message);
        assert_eq!(
            restore_message(&kept, "scripts/main.zeff", &anchors),
            Some(message)
        );
        // A message with no place has none to keep, and its file is the script.
        let plain = Diagnostic::plain_note("12 rows read");
        let kept = keep_message(&plain, "scripts/main.zeff", &anchors).unwrap();
        assert_eq!(kept.place, Place::Fixed);
        assert_eq!(
            restore_message(&kept, "scripts/main.zeff", &anchors),
            Some(plain)
        );
        // A message that came through a chain is an error's, and is not kept.
        let mut chained = warning("scripts/main.zeff", &[(110, 118)]);
        chained.chain.push(zeff_diagnostics::Link::Pass {
            pass: 1,
            of: None,
            variable: "i".to_string(),
            value: "1".to_string(),
            file: "scripts/main.zeff".to_string(),
            line: 1,
            column: 1,
        });
        assert!(keep_message(&chained, "scripts/main.zeff", &anchors).is_none());
    }

    #[test]
    fn a_place_that_its_stretch_no_longer_holds_is_not_found() {
        let before = anchors();
        let message = warning("scripts/main.zeff", &[(130, 140)]);
        let kept = keep_message(&message, "scripts/main.zeff", &before).unwrap();
        let mut shorter = anchors();
        shorter.stretches[0].1 = Span::new(100, 135);
        assert!(restore_message(&kept, "scripts/main.zeff", &shorter).is_none());
        let mut fewer = anchors();
        fewer.stretches.truncate(1);
        let in_function = warning("scripts/main.zeff", &[(310, 320)]);
        let kept = keep_message(&in_function, "scripts/main.zeff", &before).unwrap();
        assert!(restore_message(&kept, "scripts/main.zeff", &fewer).is_none());
        // The stretch is of another file now.
        let mut other = anchors();
        other.stretches[1].0 = "functions/other.zeff".to_string();
        let in_module = warning("functions/tools.zeff", &[(30, 40)]);
        let kept = keep_message(&in_module, "scripts/main.zeff", &before).unwrap();
        assert!(restore_message(&kept, "scripts/main.zeff", &other).is_none());
    }

    #[test]
    fn a_read_is_kept_where_it_is_written_or_as_the_statements_own() {
        let anchors = anchors();
        let read = |script: &str, start, end| crate::run::FileRead {
            written: "data/wages.csv".to_string(),
            hash: "ab".repeat(32),
            script: script.to_string(),
            span: Span::new(start, end),
        };
        let kept = keep_read(&read("functions/tools.zeff", 40, 60), &anchors);
        assert_eq!(kept.place, Place::Within(1));
        assert_eq!(kept.span, Span::new(20, 40));
        assert_eq!(restore_read(&kept, &anchors), Some(Span::new(40, 60)));
        // A read written in a built-in's own text is the statement's.
        let kept = keep_read(&read("zeff:data/import.zeff", 3, 9), &anchors);
        assert_eq!(kept.script, "scripts/main.zeff");
        assert_eq!(kept.place, Place::Within(0));
        assert_eq!(restore_read(&kept, &anchors), Some(Span::new(100, 140)));
    }

    fn entry() -> Entry {
        let anchors = anchors();
        let mut fixed = warning("scripts/main.zeff", &[(110, 118)]);
        fixed.fixes.push(Fix {
            description: "write `wage`".to_string(),
            edits: vec![Edit {
                span: Span::new(110, 118),
                replacement: "wage \"\\\n".to_string(),
            }],
        });
        fixed.mark = Some("checked at run time".to_string());
        Entry {
            key: "0123456789abcdef".repeat(4),
            printed: "a line\nand \"another\" with a tab\t and é\n".to_string(),
            messages: vec![
                keep_message(&fixed, "scripts/main.zeff", &anchors).unwrap(),
                keep_message(
                    &Diagnostic::plain_note("12 rows read"),
                    "scripts/main.zeff",
                    &anchors,
                )
                .unwrap(),
                keep_message(
                    &warning("zeff:core/summary.zeff", &[(5, 9)]),
                    "scripts/main.zeff",
                    &anchors,
                )
                .unwrap(),
                keep_message(
                    &warning("functions/tools.zeff", &[(30, 40), (50, 60)]),
                    "scripts/main.zeff",
                    &anchors,
                )
                .unwrap(),
            ],
            facts: Some(ResultFacts {
                name: Some("fit".to_string()),
                ty: "RegFit".to_string(),
                rows: None,
                columns: Some(3),
                length: None,
                n: Some(18_412),
            }),
            hashed: true,
            hash: Some("f".repeat(64)),
            value: Some(KeptValue {
                description: "{\"zeff_result\":1,\"tables\":1,\"value\":{}}".to_string(),
                tables: vec!["a".repeat(64)],
                state: Some((
                    "{\"zeff_state\":\"0\"}".to_string(),
                    vec!["b".repeat(64), "c".repeat(64)],
                )),
                identity: Identity {
                    hash: "d".repeat(64),
                    placed: true,
                },
            }),
            reads: vec![keep_read(
                &crate::run::FileRead {
                    written: "data/wages.csv".to_string(),
                    hash: "e".repeat(64),
                    script: "scripts/main.zeff".to_string(),
                    span: Span::new(105, 125),
                },
                &anchors,
            )],
            drew: Some((-42, 3)),
            sources: Some("9".repeat(64)),
        }
    }

    #[test]
    fn an_entry_is_read_back_as_it_was_written() {
        let whole = entry();
        assert_eq!(Entry::parse(&whole.write()), Some(whole.clone()));
        let bare = Entry {
            messages: Vec::new(),
            facts: None,
            hashed: false,
            hash: None,
            value: None,
            reads: Vec::new(),
            drew: None,
            sources: None,
            ..whole.clone()
        };
        assert_eq!(Entry::parse(&bare.write()), Some(bare.clone()));
        let stateless = Entry {
            value: whole.value.clone().map(|value| KeptValue {
                state: None,
                ..value
            }),
            ..whole
        };
        assert_eq!(Entry::parse(&stateless.write()), Some(stateless));
    }

    #[test]
    fn an_entry_that_was_changed_or_cut_short_is_not_believed() {
        let text = entry().write();
        // Every byte changed in turn to another that keeps the text JSON where it can.
        let bytes = text.as_bytes();
        let mut refused = 0;
        for at in 0..bytes.len() {
            let other = match bytes[at] {
                b'0'..=b'8' => bytes[at] + 1,
                b'9' => b'0',
                b'a'..=b'y' => bytes[at] + 1,
                b'z' => b'a',
                _ => continue,
            };
            let mut changed = bytes.to_vec();
            changed[at] = other;
            let changed = String::from_utf8(changed).unwrap();
            assert_eq!(Entry::parse(&changed), None, "byte {at} changed");
            refused += 1;
        }
        assert!(refused > 500);
        for cut in [0, 1, text.len() / 2, text.len() - 1] {
            assert_eq!(Entry::parse(&text[..cut]), None);
        }
        assert_eq!(Entry::parse(&format!("{text} ")), None);
        assert_eq!(Entry::parse(&format!("{text}\n")), None);
        // A member this version does not write, with the closing hash made to fit it.
        let json = Json::parse(&text).unwrap();
        let Json::Object(mut members) = json else {
            panic!("an object")
        };
        members.pop();
        members.push(("extra".to_string(), Json::Bool(true)));
        let rest: Vec<(&str, Json)> = members
            .iter()
            .map(|(name, value)| (name.as_str(), value.clone()))
            .collect();
        let check = zeff_hash::hash_hex(Json::object(rest.clone()).write().as_bytes());
        let mut with_check = rest;
        with_check.push(("check", Json::text(check)));
        assert_eq!(Entry::parse(&Json::object(with_check).write()), None);
        // Another version.
        let other = text.replacen("\"zeff_result_entry\": 1", "\"zeff_result_entry\": 2", 1);
        assert_ne!(other, text);
        assert_eq!(Entry::parse(&other), None);
    }

    #[test]
    fn an_entry_is_kept_under_its_key_and_found_there_alone() {
        let fs = MemoryFileSystem::new();
        fs.add_dir("/p");
        let root = Path::new("/p");
        let whole = entry();
        assert_eq!(find(&fs, root, &whole.key), None);
        assert!(keep(&fs, root, &whole));
        assert_eq!(find(&fs, root, &whole.key), Some(whole.clone()));
        assert_eq!(find(&fs, root, &"1".repeat(64)), None);
        // A newer entry takes the place of the older.
        let newer = Entry {
            printed: "newer\n".to_string(),
            ..whole.clone()
        };
        assert!(keep(&fs, root, &newer));
        assert_eq!(find(&fs, root, &whole.key), Some(newer.clone()));
        // An entry that lies under another key than its own is not that key's entry.
        let other = "2".repeat(64);
        fs.add_file(format!("/p/{RESULTS_FOLDER}/{other}.json"), newer.write());
        assert_eq!(find(&fs, root, &other), None);
        // Nothing that is not a hash is made into a path.
        for name in ["", "../../zeff", "0123", &"g".repeat(64), &"A".repeat(64)] {
            assert_eq!(find(&fs, root, name), None);
            assert!(!keep(
                &fs,
                root,
                &Entry {
                    key: name.to_string(),
                    ..whole.clone()
                }
            ));
            assert!(!has_table(&fs, root, name));
            assert!(kept_table(&fs, root, name).is_none());
        }
    }

    fn table(rows: usize) -> Table {
        let x = (0..rows).map(|i| (i % 7 != 3).then_some(i as f64 * 0.25));
        let n = (0..rows).map(|i| (i % 5 != 1).then_some(i as i64 * 3));
        Table::new(vec![
            ("x".to_string(), zeff_columns::Column::floats(x).0),
            ("n".to_string(), zeff_columns::Column::ints(n)),
        ])
        .unwrap()
    }

    #[test]
    fn a_table_is_kept_under_the_hash_of_its_file_and_read_back_the_same() {
        let fs = MemoryFileSystem::new();
        fs.add_dir("/p");
        let root = Path::new("/p");
        let table = table(40);
        let file = zeff_columns::write_arrow_file(&table).unwrap();
        let hash = zeff_hash::hash_hex(&file);
        assert!(!has_table(&fs, root, &hash));
        assert!(kept_table(&fs, root, &hash).is_none());
        assert!(keep_table(&fs, root, &table, &hash, false));
        let read = kept_table(&fs, root, &hash).expect("the table");
        assert_eq!(zeff_columns::write_arrow_file(&read).unwrap(), file);
        // Kept again, it is the same file.
        assert!(keep_table(&fs, root, &table, &hash, false));
        assert_eq!(
            fs.read(&root.join(TABLES_FOLDER).join(format!("{hash}.arrow")))
                .unwrap(),
            file
        );
        // A table is not kept under a hash that is not its own, and what was written under
        // that name is never read as a table.
        let wrong = zeff_hash::hash_hex(b"another");
        assert!(!keep_table(&fs, root, &table, &wrong, false));
        assert!(!has_table(&fs, root, &wrong));
        assert!(kept_table(&fs, root, &wrong).is_none());
    }

    #[test]
    fn a_table_that_was_changed_is_not_read() {
        let fs = MemoryFileSystem::new();
        fs.add_dir("/p");
        let root = Path::new("/p");
        let table = table(40);
        let file = zeff_columns::write_arrow_file(&table).unwrap();
        let hash = zeff_hash::hash_hex(&file);
        assert!(keep_table(&fs, root, &table, &hash, false));
        let place = root.join(TABLES_FOLDER).join(format!("{hash}.arrow"));
        let mut changed = file.clone();
        let at = changed.len() / 2;
        changed[at] ^= 1;
        fs.write(&place, &changed).unwrap();
        assert!(kept_table(&fs, root, &hash).is_none());
        fs.write(&place, &file[..file.len() - 8]).unwrap();
        assert!(kept_table(&fs, root, &hash).is_none());
        // Kept again, it is whole again.
        assert!(keep_table(&fs, root, &table, &hash, false));
        assert!(kept_table(&fs, root, &hash).is_some());
    }
}
