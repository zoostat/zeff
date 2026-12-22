//! The schema of results (Engine and Project Specification, section 8.3, point 5): a result
//! as Arrow tables with a JSON description of its type, under a version. The description says
//! what the value is and names its tables by number. A table is an Arrow file as `save`
//! writes one, so every column carries its type's extension name and its metadata. The page
//! `docs/spec/zeff_result_schema.md` is the public account of every member written here.
//!
//! A value that is written is read back as the same value: every number to the bit, every
//! frame with its columns' types, levels, labels and declarations. The run record's result
//! hashes and the result cache rest on that, and Zemp, an export and any other tool read the
//! same files and never the engine's own structures.
//!
//! Version 1 is built in three steps of release 0.11.0. This step writes the plain kinds:
//! nothing, `NA`, the scalars, frames, columns, printed tables, lists, records, mappings,
//! type names, distributions, failures kept by `attempt`, and the names a parameter takes.
//! Fits and test results follow in step 27b, and plots, formulas, graphs and functions in
//! step 27c. Until then such a value is reported as not yet written, and nothing is lost.

pub mod json;
mod state;

use json::Json;
use state::Kept;
use std::rc::Rc;
use zeff_columns::{Column, ColumnType, Table as Columns};
use zeff_core::value::{
    Align, Behind, Distribution, Failure, Frame, FunctionValue, Table, Term, TypeValue, Value,
};

/// The version of the schema this engine writes, the member `zeff_result` of a description.
pub const VERSION: u32 = 1;

/// A list of more items than this, all of one plain type, is written as a table of one column
/// and not item by item in the description.
pub const INLINE_ITEMS: usize = 64;

/// How deep a value may nest: a value in a list is 2 deep, a table under a table likewise.
/// No result of a script comes near it, and a description from elsewhere that nests deeper
/// is refused before it can exhaust the stack.
pub const DEEPEST: usize = 100;

/// The name of the one column of a table that holds a column value or the items of a list.
pub const VALUE_COLUMN: &str = "value";

/// A result as it is written: its description, and the tables the description names by their
/// place in this list, counted from 0. A fit, and a test that leaves something for a call
/// that follows it, has a state beside them.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    pub description: String,
    pub tables: Vec<Columns>,
    pub state: Option<State>,
}

/// The state of a result: what the engine holds of its fits and test results beyond their
/// public members, in the same form, a description and tables. It is the engine's own. It
/// names the version of the engine that wrote it, and no other version reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    pub description: String,
    pub tables: Vec<Columns>,
}

/// Why a value was not written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotWritten {
    /// A table could not be made as an Arrow file.
    Table(String),
    /// The scene of a plot is not JSON as this schema holds it, which is a fault of the
    /// engine.
    Scene,
    /// The value nests deeper than [`DEEPEST`]: a list in a list in a list, and so on.
    Deep,
}

impl std::fmt::Display for NotWritten {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NotWritten::Table(why) => {
                write!(f, "a table of the result could not be written: {why}")
            }
            NotWritten::Scene => write!(f, "the scene of a plot could not be written"),
            NotWritten::Deep => write!(
                f,
                "a value nested more than {DEEPEST} deep is not in the schema of results"
            ),
        }
    }
}

/// A description, or a table beside it, that is not a result of this schema: what is wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Malformed(pub String);

impl std::fmt::Display for Malformed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "not a result of the schema, version {VERSION}: {}",
            self.0
        )
    }
}

fn wrong(what: impl Into<String>) -> Malformed {
    Malformed(what.into())
}

/// The hash of a result: of the value's public files, which name no engine, so that it is
/// the same on every machine and from every engine of one version of the schema. Each file
/// is hashed by itself, the description and then each table as its Arrow file; the hash of
/// the result is the hash of those hashes, each written as its 64 hexadecimal digits and a
/// line break, in that order. A tool that holds the files can so take the hash with any
/// BLAKE3 program. A table is hashed as its file is made and is never held whole, and the
/// value's state is not made at all.
pub fn hash(value: &Value) -> Result<String, NotWritten> {
    hash_knowing(value, &|_| None).map(|hashed| hashed.hash)
}

/// The hash of a result, and what was learnt in taking it.
pub struct Hashed {
    pub hash: String,
    /// The hash of each table's Arrow file, in the order of the tables. The table of a
    /// frame is the first.
    pub tables: Vec<String>,
    /// The bytes of the Arrow files made to be hashed: none for a table whose hash was
    /// known.
    pub bytes: u64,
}

/// [`hash`], where `known` gives the hash of a table's Arrow file for a table it knows, as a
/// run does of a frame it has hashed before or imported from a copy that is that file. A
/// table it knows is not made into its file again.
pub fn hash_knowing(
    value: &Value,
    known: &dyn Fn(&Columns) -> Option<String>,
) -> Result<Hashed, NotWritten> {
    let mut writer = Writer {
        tables: Vec::new(),
        depth: 0,
        state_tables: Vec::new(),
        state_values: Vec::new(),
        public_only: true,
        placed: false,
    };
    let node = writer.node(value)?;
    let description = Json::object(vec![
        ("zeff_result", Json::count(VERSION as usize)),
        ("tables", Json::count(writer.tables.len())),
        ("value", node),
    ])
    .write();
    hash_of_files(&description, &writer.tables, known)
}

/// The bytes of a file on their way to nowhere, hashed and counted as they pass.
struct Hashing(zeff_hash::Hasher, u64);

impl std::io::Write for Hashing {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.update(bytes);
        self.1 += bytes.len() as u64;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn hash_of_files(
    description: &str,
    tables: &[Columns],
    known: &dyn Fn(&Columns) -> Option<String>,
) -> Result<Hashed, NotWritten> {
    let mut hashes = zeff_hash::hash_hex(description.as_bytes());
    hashes.push('\n');
    let mut of_tables = Vec::with_capacity(tables.len());
    let mut bytes = 0;
    for table in tables {
        let hash = match known(table) {
            Some(hash) => hash,
            None => {
                let mut hashing = Hashing(zeff_hash::Hasher::new(), 0);
                zeff_columns::look_at_arrow_file(table, &mut hashing)
                    .map_err(|e| NotWritten::Table(e.to_string()))?;
                bytes += hashing.1;
                hashing.0.finish_hex()
            }
        };
        hashes.push_str(&hash);
        hashes.push('\n');
        of_tables.push(hash);
    }
    Ok(Hashed {
        hash: zeff_hash::hash_hex(hashes.as_bytes()),
        tables: of_tables,
        bytes,
    })
}

/// What a value is to a statement that reads it (Engine and Project Specification, section
/// 8.3, point 4: a statement's result is kept under the hashes of its inputs).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    /// A hash of the value whole: of its public files, as [`hash`] takes it, and of its state
    /// taken the same way, the state's description and then each of its tables. Two values
    /// with one hash are the same value to every statement that reads them. The state names
    /// the engine that wrote it, so the hash is of one version of the engine.
    pub hash: String,
    /// Whether the value holds a place of the script: a failure that `attempt` kept, which
    /// has the line it happened at, or a function, which is known by its number among the
    /// functions of the project and by the numbers of the bindings it took with it. Such a
    /// value means the same only in the script as it was written, to the byte.
    pub placed: bool,
}

/// The hash of a result and its identity, taken together.
pub struct Identified {
    /// The hash of the public files, as [`hash_knowing`] gives it.
    pub public: Hashed,
    pub identity: Identity,
    /// The bytes of the Arrow files of the state that were made to be hashed.
    pub state_bytes: u64,
    /// The value as it is written, and the hash of the Arrow file of each table of its
    /// state, in their order: with the hashes of the public tables, what the result cache
    /// keeps a value as.
    pub written: Written,
    pub state_tables: Vec<String>,
}

/// The hash and the identity of a value, where `known` gives the hash of a table's Arrow
/// file for a table it knows, as [`hash_knowing`] takes it. The state is made, which a hash
/// alone does not ask for, and its tables are hashed as their files are made, none held
/// whole.
pub fn identify(
    value: &Value,
    known: &dyn Fn(&Columns) -> Option<String>,
) -> Result<Identified, NotWritten> {
    let (written, placed) = write_noting(value)?;
    let public = hash_of_files(&written.description, &written.tables, known)?;
    let mut whole = format!("zeff value 1\n{}\n", public.hash);
    let mut state_bytes = 0;
    let mut state_tables = Vec::new();
    if let Some(state) = &written.state {
        let hashed = hash_of_files(&state.description, &state.tables, known)?;
        whole.push_str(&hashed.hash);
        state_bytes = hashed.bytes;
        state_tables = hashed.tables;
    }
    whole.push('\n');
    Ok(Identified {
        public,
        identity: Identity {
            hash: zeff_hash::hash_hex(whole.as_bytes()),
            placed,
        },
        state_bytes,
        written,
        state_tables,
    })
}

/// The value as a result of the schema.
pub fn write(value: &Value) -> Result<Written, NotWritten> {
    write_noting(value).map(|(written, _)| written)
}

/// [`write`], and whether the value holds a place of the script ([`Identity::placed`]).
fn write_noting(value: &Value) -> Result<(Written, bool), NotWritten> {
    let mut writer = Writer {
        tables: Vec::new(),
        depth: 0,
        state_tables: Vec::new(),
        state_values: Vec::new(),
        public_only: false,
        placed: false,
    };
    let node = writer.node(value)?;
    let description = Json::object(vec![
        ("zeff_result", Json::count(VERSION as usize)),
        ("tables", Json::count(writer.tables.len())),
        ("value", node),
    ])
    .write();
    let state = (!writer.state_values.is_empty()).then(|| State {
        description: Json::object(vec![
            ("zeff_state", Json::text(crate::VERSION)),
            ("tables", Json::count(writer.state_tables.len())),
            ("values", Json::Array(writer.state_values)),
        ])
        .write(),
        tables: writer.state_tables,
    });
    Ok((
        Written {
            description,
            tables: writer.tables,
            state,
        },
        writer.placed,
    ))
}

/// The value a description and its tables are, for a value that has no state.
pub fn read(description: &str, tables: &[Columns]) -> Result<Value, Malformed> {
    read_with_state(description, tables, None)
}

/// The value a description, its tables and its state are.
pub fn read_with_state(
    description: &str,
    tables: &[Columns],
    state: Option<&State>,
) -> Result<Value, Malformed> {
    let json = Json::parse(description).ok_or_else(|| wrong("the description is not JSON"))?;
    match json.get("zeff_result").and_then(Json::as_count) {
        Some(version) if version == VERSION as usize => {}
        Some(version) => {
            return Err(wrong(format!(
                "the description is of version {version}, which this engine does not read"
            )));
        }
        None => return Err(wrong("the description has no `zeff_result`")),
    }
    if json.get("tables").and_then(Json::as_count) != Some(tables.len()) {
        return Err(wrong(format!(
            "the description does not count the {} tables beside it",
            tables.len()
        )));
    }
    let node = json
        .get("value")
        .ok_or_else(|| wrong("the description has no `value`"))?;
    // The state is read only by the version of the engine that wrote it.
    let state_json = match state {
        Some(state) => {
            let json =
                Json::parse(&state.description).ok_or_else(|| wrong("the state is not JSON"))?;
            match json.get("zeff_state").and_then(Json::as_str) {
                Some(version) if version == crate::VERSION => {}
                Some(version) => {
                    return Err(wrong(format!(
                        "the state was written by Zeff {version}, and only that version reads it"
                    )));
                }
                None => return Err(wrong("the state has no `zeff_state`")),
            }
            if json.get("tables").and_then(Json::as_count) != Some(state.tables.len()) {
                return Err(wrong(format!(
                    "the state does not count the {} tables beside it",
                    state.tables.len()
                )));
            }
            Some(json)
        }
        None => None,
    };
    let state_values: &[Json] = match &state_json {
        Some(json) => json
            .get("values")
            .and_then(Json::as_array)
            .ok_or_else(|| wrong("the state has no `values`"))?,
        None => &[],
    };
    let state_tables: &[Columns] = state.map_or(&[], |state| state.tables.as_slice());
    let mut reader = Reader {
        tables,
        used: vec![false; tables.len()],
        depth: 0,
        state: state.is_some().then(|| StateRead {
            values: state_values,
            taken: vec![false; state_values.len()],
            tables: state_tables,
            used: vec![false; state_tables.len()],
        }),
    };
    let value = reader.node(node)?;
    if let Some(unused) = reader.used.iter().position(|used| !used) {
        return Err(wrong(format!(
            "table {unused} belongs to no part of the value"
        )));
    }
    if let Some(state) = &reader.state {
        if let Some(unused) = state.taken.iter().position(|taken| !taken) {
            return Err(wrong(format!(
                "value {unused} of the state belongs to no part of the value"
            )));
        }
        if let Some(unused) = state.used.iter().position(|used| !used) {
            return Err(wrong(format!(
                "table {unused} of the state belongs to no part of the value"
            )));
        }
    }
    Ok(value)
}

/// The name of a result's description among its files.
pub const DESCRIPTION_FILE: &str = "result.json";

/// The name of table `index` among a result's files.
pub fn table_file(index: usize) -> String {
    format!("table-{index}.arrow")
}

/// The name of the state's description among a result's files.
pub const STATE_FILE: &str = "state.json";

/// The name of table `index` of the state among a result's files.
pub fn state_table_file(index: usize) -> String {
    format!("state-{index}.arrow")
}

fn arrow_file(table: &Columns) -> Result<Vec<u8>, NotWritten> {
    zeff_columns::write_arrow_file(table).map_err(|e| NotWritten::Table(e.to_string()))
}

impl Written {
    /// The hash of the result, as [`hash`] takes it of the value.
    pub fn hash(&self) -> Result<String, NotWritten> {
        hash_of_files(&self.description, &self.tables, &|_| None).map(|hashed| hashed.hash)
    }

    /// The public files of the result: the description, then each table as an Arrow file.
    /// Their bytes are the same on every machine and from every engine of one version of the
    /// schema, so their hash is a hash of the value.
    pub fn public_files(&self) -> Result<Vec<(String, Vec<u8>)>, NotWritten> {
        let mut files = vec![(
            DESCRIPTION_FILE.to_string(),
            self.description.clone().into_bytes(),
        )];
        for (index, table) in self.tables.iter().enumerate() {
            files.push((table_file(index), arrow_file(table)?));
        }
        Ok(files)
    }

    /// Every file of the result: the public files, then the state and its tables where the
    /// value has a state.
    pub fn files(&self) -> Result<Vec<(String, Vec<u8>)>, NotWritten> {
        let mut files = self.public_files()?;
        if let Some(state) = &self.state {
            files.push((
                STATE_FILE.to_string(),
                state.description.clone().into_bytes(),
            ));
            for (index, table) in state.tables.iter().enumerate() {
                files.push((state_table_file(index), arrow_file(table)?));
            }
        }
        Ok(files)
    }
}

/// The value the files of a result are: the description and every table it counts, and the
/// state with its tables where there is one, under the names [`Written::files`] gives them.
pub fn read_files(files: &[(String, Vec<u8>)]) -> Result<Value, Malformed> {
    let file = |name: &str| -> Option<&[u8]> {
        files
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, bytes)| bytes.as_slice())
    };
    let tables_named =
        |name: &dyn Fn(usize) -> String, of: &str| -> Result<Vec<Columns>, Malformed> {
            let mut tables = Vec::new();
            while let Some(bytes) = file(&name(tables.len())) {
                let at = tables.len();
                let read = zeff_columns::read_arrow_file(bytes)
                    .map_err(|e| wrong(format!("table {at}{of} is not an Arrow file: {e}")))?;
                if !read.changes.is_empty() {
                    return Err(wrong(format!(
                        "table {at}{of} holds a column this engine did not write"
                    )));
                }
                tables.push(read.table);
            }
            Ok(tables)
        };
    let description =
        file(DESCRIPTION_FILE).ok_or_else(|| wrong(format!("there is no `{DESCRIPTION_FILE}`")))?;
    let description =
        std::str::from_utf8(description).map_err(|_| wrong("the description is not text"))?;
    let tables = tables_named(&table_file, "")?;
    let state = match file(STATE_FILE) {
        Some(state) => Some(State {
            description: std::str::from_utf8(state)
                .map_err(|_| wrong("the state is not text"))?
                .to_string(),
            tables: tables_named(&state_table_file, " of the state")?,
        }),
        None => None,
    };
    let counted = 1 + tables.len() + state.as_ref().map_or(0, |state| 1 + state.tables.len());
    if files.len() != counted {
        return Err(wrong("there is a file that is no part of the result"));
    }
    read_with_state(description, &tables, state.as_ref())
}

/// The plain types a list's items are written under as one column, and each type's name.
fn plain_kind(value: &Value) -> Option<&'static str> {
    match value {
        Value::Bool(_) => Some("Bool"),
        Value::Int(_) => Some("Int"),
        Value::Float(_) => Some("Float"),
        Value::Str(_) => Some("Str"),
        Value::Date(_) => Some("Date"),
        Value::DateTime(_) => Some("DateTime"),
        _ => None,
    }
}

struct Writer {
    tables: Vec<Columns>,
    depth: usize,
    /// The state of the fits and test results met so far, and the tables it names.
    state_tables: Vec<Columns>,
    state_values: Vec<Json>,
    /// Whether only the public part is wanted, as for a hash: a state is then counted, so
    /// that the description is the one a whole writing gives, and not made.
    public_only: bool,
    /// Whether a value met so far holds a place of the script ([`Identity::placed`]).
    placed: bool,
}

impl Writer {
    /// Keep a table and give its number.
    fn table(&mut self, table: Columns) -> Json {
        self.tables.push(table);
        Json::count(self.tables.len() - 1)
    }

    fn one_column(&mut self, column: Column) -> Result<Json, NotWritten> {
        let table = Columns::new(vec![(VALUE_COLUMN.to_string(), column)])
            .map_err(|e| NotWritten::Table(format!("{e:?}")))?;
        Ok(self.table(table))
    }

    fn typed(ty: &str, mut members: Vec<(&str, Json)>) -> Json {
        members.insert(0, ("type", Json::text(ty)));
        Json::object(members)
    }

    fn frame(&mut self, frame: &Frame) -> Json {
        let (rows, variables) = (frame.table.rows(), frame.table.n_cols());
        let table = self.table((*frame.table).clone());
        Self::typed(
            "Frame",
            vec![
                ("name", Json::optional_text(frame.name.as_deref())),
                ("rows", Json::count(rows)),
                ("variables", Json::count(variables)),
                ("table", table),
            ],
        )
    }

    fn deeper(&mut self) -> Result<(), NotWritten> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return Err(NotWritten::Deep);
        }
        Ok(())
    }

    /// Terms as they are written, one text for each.
    fn written(terms: &[Term]) -> Json {
        Json::Array(terms.iter().map(|term| Json::text(&term.text)).collect())
    }

    /// Keep the state `write` makes, whose tables go beside the state and not beside the
    /// description, and give its number: the member `state` of the value it belongs to.
    fn state(
        &mut self,
        write: impl FnOnce(&mut Writer) -> Result<Json, NotWritten>,
    ) -> Result<Json, NotWritten> {
        if self.public_only {
            self.state_values.push(Json::Null);
            return Ok(Json::count(self.state_values.len() - 1));
        }
        let mut state = Writer {
            tables: std::mem::take(&mut self.state_tables),
            depth: self.depth,
            state_tables: Vec::new(),
            state_values: Vec::new(),
            public_only: false,
            placed: false,
        };
        let value = write(&mut state)?;
        self.placed |= state.placed;
        self.state_tables = state.tables;
        self.state_values.push(value);
        Ok(Json::count(self.state_values.len() - 1))
    }

    fn printed(&mut self, table: &Table) -> Result<Json, NotWritten> {
        self.deeper()?;
        // The cells as a table of text columns `c1`, `c2`, ..., as many as the longest row
        // has cells. A shorter row ends in missing cells, which are no cells of the table.
        let width = table.rows.iter().map(Vec::len).max().unwrap_or(0);
        let cells = if width == 0 {
            Json::Null
        } else {
            let columns: Vec<(String, Column)> = (0..width)
                .map(|c| {
                    (
                        format!("c{}", c + 1),
                        Column::strs(table.rows.iter().map(|row| row.get(c))),
                    )
                })
                .collect();
            let cells = Columns::new(columns).map_err(|e| NotWritten::Table(format!("{e:?}")))?;
            self.table(cells)
        };
        let more: Result<Vec<Json>, NotWritten> =
            table.more.iter().map(|t| self.printed(t)).collect();
        let behind = match &table.behind {
            Some(behind) => self.frame(&behind.0),
            None => Json::Null,
        };
        self.depth -= 1;
        Ok(Self::typed(
            "Table",
            vec![
                ("title", Json::text(&table.title)),
                ("before", Json::texts(&table.before)),
                (
                    "columns",
                    Json::Array(
                        table
                            .columns
                            .iter()
                            .map(|(name, align)| {
                                Json::object(vec![
                                    ("name", Json::text(name)),
                                    (
                                        "align",
                                        Json::text(match align {
                                            Align::Left => "left",
                                            Align::Right => "right",
                                        }),
                                    ),
                                ])
                            })
                            .collect(),
                    ),
                ),
                ("rows", Json::count(table.rows.len())),
                ("cells", cells),
                (
                    "rules",
                    Json::Array(table.rules.iter().map(|r| Json::count(*r)).collect()),
                ),
                ("after", Json::texts(&table.after)),
                ("more", Json::Array(more?)),
                ("behind", behind),
            ],
        ))
    }

    fn distribution(&mut self, distribution: &Distribution) -> Result<Json, NotWritten> {
        self.deeper()?;
        let node = match distribution {
            Distribution::Family { name, params } => Self::typed(
                "Distribution",
                vec![
                    ("family", Json::text(*name)),
                    (
                        "parameters",
                        Json::Array(
                            params
                                .iter()
                                .map(|(name, value)| {
                                    Json::object(vec![
                                        ("name", Json::text(*name)),
                                        ("value", Json::float(*value)),
                                    ])
                                })
                                .collect(),
                        ),
                    ),
                ],
            ),
            Distribution::Truncated {
                inner,
                lower,
                upper,
            } => Self::typed(
                "Distribution",
                vec![
                    ("family", Json::text("truncated")),
                    ("of", self.distribution(inner)?),
                    ("lower", Json::float(*lower)),
                    ("upper", Json::float(*upper)),
                ],
            ),
            Distribution::Mixture { parts } => {
                let mut nodes = Vec::with_capacity(parts.len());
                for (part, weight) in parts {
                    nodes.push(Json::object(vec![
                        ("weight", Json::float(*weight)),
                        ("of", self.distribution(part)?),
                    ]));
                }
                Self::typed(
                    "Distribution",
                    vec![
                        ("family", Json::text("mixture")),
                        ("parts", Json::Array(nodes)),
                    ],
                )
            }
        };
        self.depth -= 1;
        Ok(node)
    }

    /// The items of a long list of one plain type as a column, where a column can hold
    /// them: a Float column holds no `NaN`, so a list with one is written item by item.
    fn items_column(items: &[Value]) -> Option<(&'static str, Column)> {
        if items.len() <= INLINE_ITEMS {
            return None;
        }
        let kind = items.iter().find_map(plain_kind)?;
        if !items
            .iter()
            .all(|item| matches!(item, Value::Na) || plain_kind(item) == Some(kind))
        {
            return None;
        }
        let column = match kind {
            "Bool" => Column::bools(items.iter().map(|i| match i {
                Value::Bool(b) => Some(*b),
                _ => None,
            })),
            "Int" => Column::ints(items.iter().map(|i| match i {
                Value::Int(n) => Some(*n),
                _ => None,
            })),
            "Float" => {
                if items
                    .iter()
                    .any(|i| matches!(i, Value::Float(x) if x.is_nan()))
                {
                    return None;
                }
                Column::floats(items.iter().map(|i| match i {
                    Value::Float(x) => Some(*x),
                    _ => None,
                }))
                .0
            }
            "Str" => Column::strs(items.iter().map(|i| match i {
                Value::Str(s) => Some(s.as_str()),
                _ => None,
            })),
            "Date" => Column::dates(items.iter().map(|i| match i {
                Value::Date(d) => Some(*d),
                _ => None,
            })),
            _ => Column::datetimes(items.iter().map(|i| match i {
                Value::DateTime(t) => Some(*t),
                _ => None,
            })),
        };
        Some((kind, column))
    }

    fn node(&mut self, value: &Value) -> Result<Json, NotWritten> {
        self.deeper()?;
        let node = self.node_at(value)?;
        self.depth -= 1;
        Ok(node)
    }

    fn node_at(&mut self, value: &Value) -> Result<Json, NotWritten> {
        Ok(match value {
            Value::Nothing => Self::typed("Nothing", Vec::new()),
            Value::Na => Self::typed("NA", Vec::new()),
            Value::Bool(b) => Self::typed("Bool", vec![("value", Json::Bool(*b))]),
            Value::Int(n) => Self::typed("Int", vec![("value", Json::int(*n))]),
            Value::Float(x) => Self::typed("Float", vec![("value", Json::float(*x))]),
            Value::Str(s) => Self::typed("Str", vec![("value", Json::text(s))]),
            // A date is its count of days since 1970-01-01 and a datetime its count of
            // microseconds since the first moment of that day, as the Arrow types hold them.
            // `text` is how the engine prints the value, for a reader's eye.
            Value::Date(days) => Self::typed(
                "Date",
                vec![
                    ("value", Json::int(i64::from(*days))),
                    (
                        "text",
                        Json::text(zeff_core::display::show(value).trim_end()),
                    ),
                ],
            ),
            Value::DateTime(micros) => Self::typed(
                "DateTime",
                vec![
                    ("value", Json::int(*micros)),
                    (
                        "text",
                        Json::text(zeff_core::display::show(value).trim_end()),
                    ),
                ],
            ),
            Value::Frame(frame) => self.frame(frame),
            Value::Table(table) => {
                // `printed` counts its own depth, and so does `distribution` below.
                self.depth -= 1;
                let node = self.printed(table)?;
                self.depth += 1;
                node
            }
            Value::Column(column) => {
                let (of, length) = (column.ty().name(), column.len());
                let table = self.one_column(column.clone())?;
                Self::typed(
                    "Column",
                    vec![
                        ("of", Json::text(of)),
                        ("length", Json::count(length)),
                        ("table", table),
                    ],
                )
            }
            // A range is written as its two ends, as it is held: a long one is never listed
            // (open decision #346).
            Value::Range(from, to) => Self::typed(
                "Range",
                vec![("from", Json::int(*from)), ("to", Json::int(*to))],
            ),
            Value::List(items) => match Self::items_column(items) {
                Some((of, column)) => {
                    let table = self.one_column(column)?;
                    Self::typed(
                        "List",
                        vec![
                            ("length", Json::count(items.len())),
                            ("of", Json::text(of)),
                            ("table", table),
                        ],
                    )
                }
                None => {
                    let nodes: Result<Vec<Json>, NotWritten> =
                        items.iter().map(|item| self.node(item)).collect();
                    Self::typed(
                        "List",
                        vec![
                            ("length", Json::count(items.len())),
                            ("items", Json::Array(nodes?)),
                        ],
                    )
                }
            },
            Value::Record(fields) => {
                let mut members = Vec::with_capacity(fields.len());
                for (name, value) in fields {
                    members.push(Json::object(vec![
                        ("name", Json::text(name)),
                        ("value", self.node(value)?),
                    ]));
                }
                Self::typed("Record", vec![("fields", Json::Array(members))])
            }
            Value::Mapping(entries) => {
                let mut members = Vec::with_capacity(entries.len());
                for (key, value) in entries {
                    members.push(Json::object(vec![
                        ("key", self.node(key)?),
                        ("value", self.node(value)?),
                    ]));
                }
                Self::typed("Mapping", vec![("entries", Json::Array(members))])
            }
            Value::Var(name) => Self::typed("Var", vec![("name", Json::text(name))]),
            Value::Vars(names) => Self::typed("Vars", vec![("names", Json::texts(names))]),
            Value::Word(word) => Self::typed("Word", vec![("word", Json::text(word))]),
            Value::Term(name) => Self::typed("Term", vec![("name", Json::text(name))]),
            Value::Type(ty) => Self::typed(
                "Type",
                vec![
                    ("name", Json::text(&ty.name)),
                    ("format", Json::optional_text(ty.format.as_deref())),
                ],
            ),
            Value::Distribution(distribution) => {
                self.depth -= 1;
                let node = self.distribution(distribution)?;
                self.depth += 1;
                node
            }
            Value::Failed(failure) => {
                self.placed = true;
                Self::typed(
                    "Failed",
                    vec![
                        ("code", Json::text(&failure.code)),
                        ("message", Json::text(&failure.message)),
                        ("line", Json::count(failure.line as usize)),
                        ("file", Json::optional_text(failure.file.as_deref())),
                    ],
                )
            }
            Value::Fit(fit) => {
                let mut members = state::fit_public(fit, self)?;
                members.push(("state", self.state(|w| state::fit_state(fit, w))?));
                Self::typed("Fit", members)
            }
            Value::TestResult(test) => {
                let mut members = state::test_public(test, self)?;
                let state = match &test.follow_up {
                    Some(follow_up) => self.state(|w| state::test_state(follow_up, w))?,
                    None => Json::Null,
                };
                members.push(("state", state));
                Self::typed("TestResult", members)
            }
            Value::Plot(plot) => {
                let mut members = state::plots::plot_public(plot, self)?;
                members.push(("state", self.state(|w| state::plots::plot_state(plot, w))?));
                Self::typed("Plot", members)
            }
            // A formula, terms and an expression are public as they are written. The tree
            // the engine holds of each is its state.
            Value::Formula(formula) => Self::typed(
                "Formula",
                vec![
                    ("text", Json::text(formula.to_string())),
                    (
                        "outcome",
                        Json::optional_text(formula.outcome.as_ref().map(|t| t.text.as_str())),
                    ),
                    ("terms", Self::written(&formula.terms)),
                    ("intercept", Json::Bool(formula.intercept)),
                    ("state", self.state(|w| formula.keep(w))?),
                ],
            ),
            Value::Dag(dag) => {
                let Json::Object(members) = dag.keep(self)? else {
                    unreachable!("a graph is kept as an object")
                };
                let mut node = vec![("type".to_string(), Json::text("Dag"))];
                node.extend(members);
                Json::Object(node)
            }
            Value::Terms(terms) => Self::typed(
                "Terms",
                vec![
                    ("terms", Self::written(terms)),
                    ("state", self.state(|w| terms.keep(w))?),
                ],
            ),
            Value::Instruments {
                endogenous,
                excluded,
                included,
            } => Self::typed(
                "Instruments",
                vec![
                    ("endogenous", Self::written(endogenous)),
                    ("excluded", Self::written(excluded)),
                    ("included", Self::written(included)),
                    (
                        "state",
                        self.state(|w| {
                            Ok(Json::object(vec![
                                ("endogenous", endogenous.keep(w)?),
                                ("excluded", excluded.keep(w)?),
                                ("included", included.keep(w)?),
                            ]))
                        })?,
                    ),
                ],
            ),
            Value::Function(function) => {
                self.placed = true;
                let mut captured = Vec::with_capacity(function.captured.len());
                for (binding, value) in &function.captured {
                    captured.push(Json::object(vec![
                        ("binding", Json::count(*binding)),
                        ("value", self.node(value)?),
                    ]));
                }
                Self::typed(
                    "Fn",
                    vec![
                        ("package", Json::optional_text(function.package.as_deref())),
                        ("name", Json::text(&function.name)),
                        ("signature", Json::text(&function.signature)),
                        ("arity", Json::count(function.arity)),
                        ("rest", Json::Bool(function.rest)),
                        ("script", function.script.map_or(Json::Null, Json::count)),
                        ("captured", Json::Array(captured)),
                    ],
                )
            }
            // A term that is an expression is a term with a state.
            Value::TermExpr { expr, text } => Self::typed(
                "Term",
                vec![
                    ("name", Json::text(text)),
                    ("state", self.state(|w| expr.keep(w))?),
                ],
            ),
            Value::Expr { expr, text } => Self::typed(
                "Expr",
                vec![
                    ("text", Json::text(text)),
                    ("state", self.state(|w| expr.keep(w))?),
                ],
            ),
        })
    }
}

struct Reader<'a> {
    tables: &'a [Columns],
    /// Each table is a part of one value.
    used: Vec<bool>,
    depth: usize,
    /// The state beside the description, where there is one.
    state: Option<StateRead<'a>>,
}

/// The state as it is read: its values, each the state of one fit or test result, and its
/// tables, each a part of one of them.
struct StateRead<'a> {
    values: &'a [Json],
    taken: Vec<bool>,
    tables: &'a [Columns],
    used: Vec<bool>,
}

fn member<'j>(node: &'j Json, name: &str) -> Result<&'j Json, Malformed> {
    node.get(name)
        .ok_or_else(|| wrong(format!("a value has no `{name}`")))
}

fn text_of(node: &Json, name: &str) -> Result<String, Malformed> {
    member(node, name)?
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| wrong(format!("`{name}` is not text")))
}

fn optional_text_of(node: &Json, name: &str) -> Result<Option<String>, Malformed> {
    match member(node, name)? {
        Json::Null => Ok(None),
        Json::String(s) => Ok(Some(s.clone())),
        _ => Err(wrong(format!("`{name}` is neither text nor null"))),
    }
}

fn count_of(node: &Json, name: &str) -> Result<usize, Malformed> {
    member(node, name)?
        .as_count()
        .ok_or_else(|| wrong(format!("`{name}` is not a count")))
}

fn float_of(node: &Json, name: &str) -> Result<f64, Malformed> {
    member(node, name)?
        .as_float()
        .ok_or_else(|| wrong(format!("`{name}` is not a number")))
}

fn array_of<'j>(node: &'j Json, name: &str) -> Result<&'j [Json], Malformed> {
    member(node, name)?
        .as_array()
        .ok_or_else(|| wrong(format!("`{name}` is not a list")))
}

fn texts_of(node: &Json, name: &str) -> Result<Vec<String>, Malformed> {
    array_of(node, name)?
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_string)
                .ok_or_else(|| wrong(format!("an item of `{name}` is not text")))
        })
        .collect()
}

impl<'a> Reader<'a> {
    fn deeper(&mut self) -> Result<(), Malformed> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return Err(wrong("the value nests too deeply"));
        }
        Ok(())
    }

    /// Read a fit or a test result from its node and its state: `read` is given the state the
    /// node's `state` numbers, or none where that is `null`, and readers of the public tables
    /// and of the state's.
    fn with_state<T>(
        &mut self,
        node: &Json,
        read: impl FnOnce(Option<&Json>, &mut Reader<'a>, &mut Reader<'a>) -> Result<T, Malformed>,
    ) -> Result<T, Malformed> {
        let index = match member(node, "state")? {
            Json::Null => None,
            index => Some(
                index
                    .as_count()
                    .ok_or_else(|| wrong("`state` is neither a count nor null"))?,
            ),
        };
        let Some(index) = index else {
            let mut none = Reader {
                tables: &[],
                used: Vec::new(),
                depth: self.depth,
                state: None,
            };
            return read(None, self, &mut none);
        };
        let Some(state) = self.state.as_mut() else {
            return Err(wrong(
                "the value has a state, which is not beside it: only the engine that wrote the result reads it whole",
            ));
        };
        let value = state
            .values
            .get(index)
            .ok_or_else(|| wrong(format!("the state has no value {index}")))?;
        if std::mem::replace(&mut state.taken[index], true) {
            return Err(wrong(format!("value {index} of the state is named twice")));
        }
        let mut of_state = Reader {
            tables: state.tables,
            used: std::mem::take(&mut state.used),
            depth: self.depth,
            state: None,
        };
        let out = read(Some(value), self, &mut of_state);
        if let Some(state) = self.state.as_mut() {
            state.used = of_state.used;
        }
        out
    }

    /// What the state of a value holds whose state is the whole of what is read back: a
    /// formula, terms, an expression.
    fn kept<T: Kept>(&mut self, node: &Json, what: &str) -> Result<T, Malformed> {
        self.with_state(node, |state, _, s| {
            let state = state.ok_or_else(|| wrong(format!("{what} has no state")))?;
            T::restore(state, s)
        })
    }

    /// The table a member names, which no other part of the value may name.
    fn table(&mut self, node: &Json, name: &str) -> Result<&Columns, Malformed> {
        let index = count_of(node, name)?;
        let table = self
            .tables
            .get(index)
            .ok_or_else(|| wrong(format!("there is no table {index}")))?;
        if std::mem::replace(&mut self.used[index], true) {
            return Err(wrong(format!("table {index} is named twice")));
        }
        Ok(table)
    }

    fn one_column(&mut self, node: &Json, length: usize) -> Result<Column, Malformed> {
        let table = self.table(node, "table")?;
        match (table.n_cols(), table.column(VALUE_COLUMN)) {
            (1, Some(column)) if column.len() == length => Ok(column.clone()),
            _ => Err(wrong(format!(
                "a table of one column `{VALUE_COLUMN}` and {length} rows was expected"
            ))),
        }
    }

    fn frame(&mut self, node: &Json) -> Result<Frame, Malformed> {
        let name = optional_text_of(node, "name")?;
        let (rows, variables) = (count_of(node, "rows")?, count_of(node, "variables")?);
        let table = self.table(node, "table")?;
        if (table.rows(), table.n_cols()) != (rows, variables) {
            return Err(wrong(format!(
                "a frame of {rows} rows and {variables} variables has a table of {} and {}",
                table.rows(),
                table.n_cols()
            )));
        }
        Ok(Frame {
            table: Rc::new(table.clone()),
            name,
        })
    }

    fn printed(&mut self, node: &Json) -> Result<Table, Malformed> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return Err(wrong("the value nests too deeply"));
        }
        let columns: Result<Vec<(String, Align)>, Malformed> = array_of(node, "columns")?
            .iter()
            .map(|column| {
                let align = match text_of(column, "align")?.as_str() {
                    "left" => Align::Left,
                    "right" => Align::Right,
                    other => return Err(wrong(format!("`{other}` is no alignment"))),
                };
                Ok((text_of(column, "name")?, align))
            })
            .collect();
        let count = count_of(node, "rows")?;
        let rows: Vec<Vec<String>> = match member(node, "cells")? {
            Json::Null => vec![Vec::new(); count],
            _ => {
                let cells = self.table(node, "cells")?;
                if cells.rows() != count
                    || cells.columns().enumerate().any(|(c, (name, column))| {
                        *name != format!("c{}", c + 1) || column.ty() != ColumnType::Str
                    })
                {
                    return Err(wrong(
                        "the cells of a table are text columns `c1`, `c2`, ..., a row for each of its rows",
                    ));
                }
                let mut rows = vec![Vec::new(); count];
                for (r, row) in rows.iter_mut().enumerate() {
                    for (_, column) in cells.columns() {
                        match column.get(r) {
                            Some(zeff_columns::Value::Str(cell)) => row.push(cell.to_string()),
                            _ => break,
                        }
                    }
                    // Past a row's last cell there is no other.
                    if cells
                        .columns()
                        .skip(row.len())
                        .any(|(_, column)| !matches!(column.get(r), Some(zeff_columns::Value::Na)))
                    {
                        return Err(wrong("a row of a table has a cell after a missing one"));
                    }
                }
                rows
            }
        };
        let rules: Result<Vec<usize>, Malformed> = array_of(node, "rules")?
            .iter()
            .map(|r| r.as_count().ok_or_else(|| wrong("a rule is not a count")))
            .collect();
        let more: Result<Vec<Table>, Malformed> = array_of(node, "more")?
            .iter()
            .map(|t| self.printed(t))
            .collect();
        let behind = match member(node, "behind")? {
            Json::Null => None,
            frame => Some(Box::new(Behind(self.frame(frame)?))),
        };
        self.depth -= 1;
        Ok(Table {
            title: text_of(node, "title")?,
            before: texts_of(node, "before")?,
            columns: columns?,
            rows,
            after: texts_of(node, "after")?,
            more: more?,
            rules: rules?,
            behind,
        })
    }

    fn distribution(&mut self, node: &Json) -> Result<Distribution, Malformed> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return Err(wrong("the value nests too deeply"));
        }
        let family = text_of(node, "family")?;
        let distribution = match family.as_str() {
            "truncated" => Distribution::Truncated {
                inner: Box::new(self.distribution(member(node, "of")?)?),
                lower: float_of(node, "lower")?,
                upper: float_of(node, "upper")?,
            },
            "mixture" => {
                let parts: Result<Vec<(Distribution, f64)>, Malformed> = array_of(node, "parts")?
                    .iter()
                    .map(|part| {
                        Ok((
                            self.distribution(member(part, "of")?)?,
                            float_of(part, "weight")?,
                        ))
                    })
                    .collect();
                Distribution::Mixture { parts: parts? }
            }
            family => {
                let parameters = array_of(node, "parameters")?;
                let names: Result<Vec<String>, Malformed> =
                    parameters.iter().map(|p| text_of(p, "name")).collect();
                let names = names?;
                let borrowed: Vec<&str> = names.iter().map(String::as_str).collect();
                let (name, fixed) = zeff_dist::fixed_names(family, &borrowed).ok_or_else(|| {
                    wrong(format!("no distribution `{family}` has these parameters"))
                })?;
                let params: Result<Vec<(&'static str, f64)>, Malformed> = fixed
                    .into_iter()
                    .zip(parameters)
                    .map(|(name, p)| Ok((name, float_of(p, "value")?)))
                    .collect();
                Distribution::Family {
                    name,
                    params: params?,
                }
            }
        };
        self.depth -= 1;
        Ok(distribution)
    }

    fn node(&mut self, node: &Json) -> Result<Value, Malformed> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return Err(wrong("the value nests too deeply"));
        }
        let ty = text_of(node, "type")?;
        let value = match ty.as_str() {
            "Nothing" => Value::Nothing,
            "NA" => Value::Na,
            "Bool" => Value::Bool(
                member(node, "value")?
                    .as_bool()
                    .ok_or_else(|| wrong("a Bool is neither true nor false"))?,
            ),
            "Int" => Value::Int(
                member(node, "value")?
                    .as_int()
                    .ok_or_else(|| wrong("an Int is not a whole number of 64 bits"))?,
            ),
            "Float" => Value::Float(float_of(node, "value")?),
            "Str" => Value::Str(text_of(node, "value")?),
            "Date" => Value::Date(
                member(node, "value")?
                    .as_int()
                    .and_then(|days| i32::try_from(days).ok())
                    .ok_or_else(|| wrong("a Date is not a count of days"))?,
            ),
            "DateTime" => Value::DateTime(
                member(node, "value")?
                    .as_int()
                    .ok_or_else(|| wrong("a DateTime is not a count of microseconds"))?,
            ),
            "Frame" => Value::Frame(self.frame(node)?),
            "Table" => {
                // `printed` counts its own depth.
                self.depth -= 1;
                let table = self.printed(node)?;
                self.depth += 1;
                Value::Table(table)
            }
            "Column" => {
                let (of, length) = (text_of(node, "of")?, count_of(node, "length")?);
                let column = self.one_column(node, length)?;
                if column.ty().name() != of {
                    return Err(wrong(format!(
                        "a column said to be of type {of} is of type {}",
                        column.ty().name()
                    )));
                }
                Value::Column(column)
            }
            "List" => {
                let length = count_of(node, "length")?;
                match node.get("items") {
                    Some(items) => {
                        let items = items
                            .as_array()
                            .ok_or_else(|| wrong("`items` is not a list"))?;
                        if items.len() != length {
                            return Err(wrong("a list does not have the items it counts"));
                        }
                        let values: Result<Vec<Value>, Malformed> =
                            items.iter().map(|item| self.node(item)).collect();
                        Value::List(values?)
                    }
                    None => {
                        let of = text_of(node, "of")?;
                        let column = self.one_column(node, length)?;
                        if column.ty().name() != of || length <= INLINE_ITEMS {
                            return Err(wrong(format!(
                                "the items of a list said to be of type {of} are a column of type {}, or too few for a column",
                                column.ty().name()
                            )));
                        }
                        let item = |row: usize| -> Result<Value, Malformed> {
                            Ok(match column.get(row) {
                                Some(zeff_columns::Value::Na) => Value::Na,
                                Some(zeff_columns::Value::Bool(b)) => Value::Bool(b),
                                Some(zeff_columns::Value::Int(n)) => Value::Int(n),
                                Some(zeff_columns::Value::Float(x)) => Value::Float(x),
                                Some(zeff_columns::Value::Str(s)) => Value::Str(s.to_string()),
                                Some(zeff_columns::Value::Date(d)) => Value::Date(d),
                                Some(zeff_columns::Value::DateTime(t)) => Value::DateTime(t),
                                _ => return Err(wrong("an item of a list is of no plain type")),
                            })
                        };
                        let values: Result<Vec<Value>, Malformed> = (0..length).map(item).collect();
                        Value::List(values?)
                    }
                }
            }
            "Record" => {
                let fields: Result<Vec<(String, Value)>, Malformed> = array_of(node, "fields")?
                    .iter()
                    .map(|field| Ok((text_of(field, "name")?, self.node(member(field, "value")?)?)))
                    .collect();
                Value::Record(fields?)
            }
            "Mapping" => {
                let entries: Result<Vec<(Value, Value)>, Malformed> = array_of(node, "entries")?
                    .iter()
                    .map(|entry| {
                        Ok((
                            self.node(member(entry, "key")?)?,
                            self.node(member(entry, "value")?)?,
                        ))
                    })
                    .collect();
                Value::Mapping(entries?)
            }
            "Var" => Value::Var(text_of(node, "name")?),
            "Vars" => Value::Vars(texts_of(node, "names")?),
            "Word" => Value::Word(text_of(node, "word")?),
            // A term with a state is an expression. A term by its name has none.
            "Term" => match node.get("state") {
                None | Some(Json::Null) => Value::Term(text_of(node, "name")?),
                Some(_) => Value::TermExpr {
                    expr: self.kept(node, "a term that is an expression")?,
                    text: text_of(node, "name")?,
                },
            },
            "Expr" => Value::Expr {
                expr: self.kept(node, "an expression")?,
                text: text_of(node, "text")?,
            },
            "Formula" => Value::Formula(self.kept(node, "a formula")?),
            "Terms" => Value::Terms(self.kept(node, "terms")?),
            "Instruments" => {
                let (endogenous, excluded, included) = self.with_state(node, |state, _, s| {
                    let state = state.ok_or_else(|| wrong("instruments have no state"))?;
                    Ok((
                        Kept::restore(member(state, "endogenous")?, s)?,
                        Kept::restore(member(state, "excluded")?, s)?,
                        Kept::restore(member(state, "included")?, s)?,
                    ))
                })?;
                Value::Instruments {
                    endogenous,
                    excluded,
                    included,
                }
            }
            "Dag" => Value::Dag(Rc::new(Kept::restore(node, self)?)),
            "Fn" => {
                let mut captured = Vec::new();
                for kept in array_of(node, "captured")? {
                    captured.push((
                        count_of(kept, "binding")?,
                        self.node(member(kept, "value")?)?,
                    ));
                }
                Value::Function(FunctionValue {
                    package: optional_text_of(node, "package")?,
                    name: text_of(node, "name")?,
                    script: match member(node, "script")? {
                        Json::Null => None,
                        _ => Some(count_of(node, "script")?),
                    },
                    arity: count_of(node, "arity")?,
                    rest: member(node, "rest")?
                        .as_bool()
                        .ok_or_else(|| wrong("`rest` is not true or false"))?,
                    signature: text_of(node, "signature")?,
                    captured,
                })
            }
            "Plot" => {
                let plot = self.with_state(node, |state, p, s| {
                    let state = state.ok_or_else(|| wrong("a plot has no state"))?;
                    state::plots::plot_restore(node, state, p, s)
                })?;
                Value::Plot(Rc::new(plot))
            }
            "Type" => Value::Type(TypeValue {
                name: text_of(node, "name")?,
                format: optional_text_of(node, "format")?,
            }),
            "Range" => {
                let end = |name: &str| {
                    member(node, name)?
                        .as_int()
                        .ok_or_else(|| wrong(format!("`{name}` of a range is not a whole number")))
                };
                let (from, to) = (end("from")?, end("to")?);
                // The engine makes no range whose count is more than an Int holds.
                if to >= from
                    && to
                        .checked_sub(from)
                        .and_then(|d| d.checked_add(1))
                        .is_none()
                {
                    return Err(wrong("a range has more items than an Int counts"));
                }
                Value::Range(from, to)
            }
            "Distribution" => {
                self.depth -= 1;
                let distribution = self.distribution(node)?;
                self.depth += 1;
                Value::Distribution(distribution)
            }
            "Failed" => Value::Failed(Failure {
                code: text_of(node, "code")?,
                message: text_of(node, "message")?,
                line: u32::try_from(count_of(node, "line")?)
                    .map_err(|_| wrong("a line is too large"))?,
                file: optional_text_of(node, "file")?,
            }),
            "Fit" => {
                let fit = self.with_state(node, |state, p, s| {
                    let state = state.ok_or_else(|| wrong("a fit has no state"))?;
                    state::fit_restore(node, state, p, s)
                })?;
                Value::Fit(Rc::new(fit))
            }
            "TestResult" => {
                let test =
                    self.with_state(node, |state, p, s| state::test_restore(node, state, p, s))?;
                Value::TestResult(Rc::new(test))
            }
            other => {
                return Err(wrong(format!(
                    "`{other}` is no type of this version of the schema"
                )));
            }
        };
        self.depth -= 1;
        Ok(value)
    }
}
