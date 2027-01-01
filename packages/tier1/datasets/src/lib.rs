//! Package datasets (tier 1): the datasets that ship inside the engine (Engine and Project
//! Specification, section 8.5), the `zeff:` data root that serves their files, and the functions
//! `dataset(name)` and `datasets()`. Each dataset is a CSV file written by a committed script in
//! `generate/` and an Arrow IPC file built from it by `cargo run -p xtask -- build-datasets` with
//! the labels, units, value labels, categories and panel declaration; `dataset(name)` reads the
//! Arrow file, `import("zeff:name.csv")` the CSV. Parquet, the kept format of section 8.7,
//! arrives with its reader and writer at 0.11.0. The checksums of every file are in
//! `data/CHECKSUMS`.
//!
//! What the engine must know of a dataset without reading it is in `data/FACTS`, which
//! `build-datasets` writes too: its rows, its variables with their types, labels and counts of
//! missing values, its panel declaration and the sizes of its files. The dataset pages, the
//! listing of `datasets()` and the checker's knowledge of `dataset(name)` come from there.
//!
//! The build for the browser has the feature `data-apart` (open decision #384, point 2): it
//! leaves the data files out and takes them while it runs from the sample data file of the
//! same build, each file checked against `data/CHECKSUMS` ([`supply`]). Until then a script
//! that needs a dataset is told that the data have not arrived (Z0721).

use std::fmt;
use std::rc::Rc;
use std::sync::OnceLock;
use zeff_columns::{MetadataKey, Table, read_ipc};
use zeff_core::runtime::{Args, CallContext, Fail, Function, fail};
use zeff_core::value::{Align, Frame, Value};
use zeff_diagnostics::{Diagnostic, Span, count, did_you_mean};
use zeff_registry::{DatasetSpec, DiagnosticDecl, FormatRow, FunctionSpec, ParamSpec};

/// One shipped dataset.
pub struct Shipped {
    pub name: &'static str,
    /// `synthetic` or `public`.
    pub kind: &'static str,
    pub licence: &'static str,
    pub source: &'static str,
    pub help: &'static str,
}

/// The datasets of this release, in the order `datasets()` lists them.
pub const SHIPPED: [Shipped; 5] = [
    Shipped {
        name: "engagement",
        kind: "synthetic",
        licence: "CC0-1.0",
        source: "generate/engagement.py, seed 20261127",
        help: include_str!("../help/engagement.md"),
    },
    Shipped {
        name: "firms",
        kind: "synthetic",
        licence: "CC0-1.0",
        source: "generate/firms.py, seed 20261102",
        help: include_str!("../help/firms.md"),
    },
    Shipped {
        name: "sleep",
        kind: "public",
        licence: "public domain (Student 1908)",
        source: "Student (1908), Biometrika 6, 1–25; Cushny and Peebles (1905)",
        help: include_str!("../help/sleep.md"),
    },
    Shipped {
        name: "staff",
        kind: "synthetic",
        licence: "CC0-1.0",
        source: "generate/staff.py, seed 20261116",
        help: include_str!("../help/staff.md"),
    },
    Shipped {
        name: "wages",
        kind: "synthetic",
        licence: "CC0-1.0",
        source: "generate/wages.py, seed 20261019",
        help: include_str!("../help/wages.md"),
    },
];

/// The datasets the `zeff:` root serves as an Excel workbook too, `zeff:firms.xlsx`, written
/// by `build-datasets` as `save` writes one: the examples of `import` read it (release
/// 0.11.0, step 21b).
pub const WORKBOOKS: &[&str] = &["firms"];

/// The datasets the `zeff:` root serves as a Stata file too, `zeff:sleep.dta`, written by
/// `build-datasets` as `save` writes one, in version 118: the examples of `import` read it
/// (release 0.11.0, step 22b).
pub const STATA_FILES: &[&str] = &["sleep"];

/// The datasets the `zeff:` root serves as a JSON file too, `zeff:sleep.json`, written by
/// `build-datasets` as an object whose `rows` are the records: the examples of `import` read
/// it with `records:` (release 0.11.0, step 23).
pub const JSON_FILES: &[&str] = &["sleep"];

/// The datasets the `zeff:` root serves as fixed-width text too, `zeff:sleep.fwf`, written by
/// `build-datasets` with each variable right-aligned in a field of six characters and no line
/// of names: the examples of `import` read it with `widths:` and `names:` (release 0.11.0,
/// step 23b).
pub const FIXED_FILES: &[&str] = &["sleep"];

/// The datasets the `zeff:` root serves as a zip archive too, `zeff:sleep.zip`, written by
/// `build-datasets` and holding the dataset's CSV file and its JSON file: the examples of
/// `import` read one of them with `file:` (release 0.11.0, step 23c).
pub const ZIP_FILES: &[&str] = &["sleep"];

/// The datasets the `zeff:` root serves as a SAS data file too, `zeff:sleep.sas7bdat`, with
/// the catalogue of the format one of its columns names, `zeff:sleep.sas7bcat`: the examples
/// of `import` read the two with `catalog:` (release 0.12.0, step 9d). And as a SAS
/// transport file of two tables, `zeff:sleep.xpt`, which the example of `table:` reads
/// (step 9e). Zeff writes no SAS file, so these are laid out by
/// `tests/reference/sas_build.py` and `tests/reference/xpt_build.py`, and `build-datasets`
/// takes their checksums.
pub const SAS_FILES: &[&str] = &["sleep"];

/// The datasets the `zeff:` root serves as an SPSS file too, `zeff:sleep.sav`, written by
/// `build-datasets` as `save` writes one: the example of `import` reads it (release 0.12.0,
/// step 10b).
pub const SPSS_FILES: &[&str] = &["sleep"];

/// Whether this build keeps the sample data apart.
pub const APART: bool = cfg!(feature = "data-apart");

/// The data files inside this build, each by the name the `zeff:` root serves it under: none
/// in a build that keeps the data apart.
#[cfg(not(feature = "data-apart"))]
const INSIDE: &[(&str, &[u8])] = &[
    ("engagement.csv", include_bytes!("../data/engagement.csv")),
    (
        "engagement.arrow",
        include_bytes!("../data/engagement.arrow"),
    ),
    ("firms.csv", include_bytes!("../data/firms.csv")),
    ("firms.arrow", include_bytes!("../data/firms.arrow")),
    ("firms.xlsx", include_bytes!("../data/firms.xlsx")),
    ("sleep.csv", include_bytes!("../data/sleep.csv")),
    ("sleep.arrow", include_bytes!("../data/sleep.arrow")),
    ("sleep.dta", include_bytes!("../data/sleep.dta")),
    ("sleep.json", include_bytes!("../data/sleep.json")),
    ("sleep.fwf", include_bytes!("../data/sleep.fwf")),
    ("sleep.zip", include_bytes!("../data/sleep.zip")),
    ("sleep.sas7bdat", include_bytes!("../data/sleep.sas7bdat")),
    ("sleep.sas7bcat", include_bytes!("../data/sleep.sas7bcat")),
    ("sleep.xpt", include_bytes!("../data/sleep.xpt")),
    ("sleep.sav", include_bytes!("../data/sleep.sav")),
    ("staff.csv", include_bytes!("../data/staff.csv")),
    ("staff.arrow", include_bytes!("../data/staff.arrow")),
    ("wages.csv", include_bytes!("../data/wages.csv")),
    ("wages.arrow", include_bytes!("../data/wages.arrow")),
];
#[cfg(feature = "data-apart")]
const INSIDE: &[(&str, &[u8])] = &[];

/// The data files a sample data file gave to a build that keeps them apart ([`supply`]).
static SUPPLIED: OnceLock<Vec<(String, Vec<u8>)>> = OnceLock::new();

/// The BLAKE3 checksum of every data file, as `build-datasets` wrote them.
pub const CHECKSUMS: &str = include_str!("../data/CHECKSUMS");

/// What the engine knows of each dataset without its data, as `build-datasets` wrote it.
pub const FACTS: &str = include_str!("../data/FACTS");

/// The bytes a `zeff:` path names: `zeff:wages.csv` is the CSV, `zeff:wages.arrow` the Arrow
/// file; `None` for any other name, and for every name while the data have not arrived
/// ([`waiting`]).
pub fn file(name: &str) -> Option<&'static [u8]> {
    if let Some((_, bytes)) = INSIDE.iter().find(|(inside, _)| *inside == name) {
        return Some(bytes);
    }
    SUPPLIED
        .get()?
        .iter()
        .find(|(supplied, _)| supplied == name)
        .map(|(_, bytes)| bytes.as_slice())
}

/// The names of the files the `zeff:` root serves.
pub fn files() -> Vec<String> {
    SHIPPED
        .iter()
        .flat_map(|d| {
            let workbook = WORKBOOKS
                .contains(&d.name)
                .then(|| format!("{}.xlsx", d.name));
            let stata = STATA_FILES
                .contains(&d.name)
                .then(|| format!("{}.dta", d.name));
            let json = JSON_FILES
                .contains(&d.name)
                .then(|| format!("{}.json", d.name));
            let fixed = FIXED_FILES
                .contains(&d.name)
                .then(|| format!("{}.fwf", d.name));
            let zip = ZIP_FILES
                .contains(&d.name)
                .then(|| format!("{}.zip", d.name));
            let sas = SAS_FILES
                .contains(&d.name)
                .then(|| {
                    [
                        format!("{}.sas7bdat", d.name),
                        format!("{}.sas7bcat", d.name),
                        format!("{}.xpt", d.name),
                    ]
                })
                .into_iter()
                .flatten();
            let spss = SPSS_FILES
                .contains(&d.name)
                .then(|| format!("{}.sav", d.name));
            [format!("{}.csv", d.name), format!("{}.arrow", d.name)]
                .into_iter()
                .chain(workbook)
                .chain(stata)
                .chain(json)
                .chain(fixed)
                .chain(zip)
                .chain(sas)
                .chain(spss)
        })
        .collect()
}

/// Whether this build keeps its sample data apart and has not been given them yet.
pub fn waiting() -> bool {
    APART && SUPPLIED.get().is_none()
}

/// The table of a dataset, with its metadata, from its Arrow file.
pub fn table(name: &str) -> Option<Table> {
    let shipped = SHIPPED.iter().find(|d| d.name == name)?;
    read_ipc(file(&format!("{}.arrow", shipped.name))?).ok()
}

/// What the engine knows of a dataset without reading it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    pub name: String,
    pub rows: usize,
    /// The sizes of the CSV and of the Arrow file, in bytes.
    pub csv_bytes: usize,
    pub arrow_bytes: usize,
    /// The unit and the time of a panel.
    pub panel: Option<(String, String)>,
    pub variables: Vec<VariableFacts>,
}

/// One variable of a dataset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableFacts {
    pub name: String,
    /// The type as the checker names it: `Int`, `Float`, `Category`.
    pub ty: String,
    /// How many levels a category has.
    pub levels: Option<usize>,
    pub missing: usize,
    pub label: String,
    pub unit: String,
    /// The value labels as the column stores them, `{"0": "male", "1": "female"}`, or empty.
    pub value_labels: String,
}

/// The facts of a dataset read from its table and the sizes of its two files: what
/// `build-datasets` writes into `data/FACTS`, and what a test holds that file to.
pub fn facts_of(name: &str, table: &Table, csv_bytes: usize, arrow_bytes: usize) -> Facts {
    Facts {
        name: name.to_string(),
        rows: table.rows(),
        csv_bytes,
        arrow_bytes,
        panel: table.metadata().panel.clone(),
        variables: table
            .columns()
            .map(|(name, column)| {
                let metadata = column.metadata();
                let entry = |key| metadata.get(key).unwrap_or("").to_string();
                VariableFacts {
                    name: name.clone(),
                    ty: column.ty().name().to_string(),
                    levels: column.levels().map(|levels| levels.len()),
                    missing: column.n_missing(),
                    label: entry(MetadataKey::Label),
                    unit: entry(MetadataKey::Unit),
                    value_labels: entry(MetadataKey::ValueLabels),
                }
            })
            .collect(),
    }
}

/// The text of `data/FACTS`: a line for each dataset and under it a line for each of its
/// variables, the fields separated by tabs and an empty field written `-`.
pub fn facts_text(facts: &[Facts]) -> String {
    let field = |text: &str| {
        if text.is_empty() {
            "-".to_string()
        } else {
            text.to_string()
        }
    };
    let mut out = String::from(
        "# What the engine knows of each shipped dataset without its data (cargo run -p xtask -- build-datasets)\n",
    );
    for dataset in facts {
        let (unit, time) = dataset.panel.clone().unwrap_or_default();
        out.push_str(&format!(
            "dataset\t{}\t{}\t{}\t{}\t{}\t{}\n",
            dataset.name,
            dataset.rows,
            dataset.csv_bytes,
            dataset.arrow_bytes,
            field(&unit),
            field(&time)
        ));
        for v in &dataset.variables {
            out.push_str(&format!(
                "variable\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                v.name,
                v.ty,
                v.levels.map_or("-".to_string(), |n| n.to_string()),
                v.missing,
                field(&v.label),
                field(&v.unit),
                field(&v.value_labels)
            ));
        }
    }
    out
}

/// Read the text of `data/FACTS`, or `None` where a line is not as [`facts_text`] writes it.
pub fn read_facts(text: &str) -> Option<Vec<Facts>> {
    let field = |text: &str| {
        if text == "-" {
            String::new()
        } else {
            text.to_string()
        }
    };
    let mut facts: Vec<Facts> = Vec::new();
    for line in text.lines().filter(|line| !line.starts_with('#')) {
        let fields: Vec<&str> = line.split('\t').collect();
        match fields.as_slice() {
            ["dataset", name, rows, csv, arrow, unit, time] => facts.push(Facts {
                name: (*name).to_string(),
                rows: rows.parse().ok()?,
                csv_bytes: csv.parse().ok()?,
                arrow_bytes: arrow.parse().ok()?,
                panel: (*unit != "-").then(|| ((*unit).to_string(), (*time).to_string())),
                variables: Vec::new(),
            }),
            [
                "variable",
                name,
                ty,
                levels,
                missing,
                label,
                unit,
                value_labels,
            ] => {
                facts.last_mut()?.variables.push(VariableFacts {
                    name: (*name).to_string(),
                    ty: (*ty).to_string(),
                    levels: match *levels {
                        "-" => None,
                        n => Some(n.parse().ok()?),
                    },
                    missing: missing.parse().ok()?,
                    label: field(label),
                    unit: field(unit),
                    value_labels: field(value_labels),
                });
            }
            _ => return None,
        }
    }
    Some(facts)
}

/// The facts of every dataset of this build, read once from [`FACTS`].
pub fn facts() -> &'static [Facts] {
    static READ: OnceLock<Vec<Facts>> = OnceLock::new();
    READ.get_or_init(|| read_facts(FACTS).expect("data/FACTS is as build-datasets writes it"))
}

/// The facts of one dataset.
pub fn fact(name: &str) -> Option<&'static Facts> {
    facts().iter().find(|facts| facts.name == name)
}

/// The dataset pages for the registry, their Format part generated from the facts.
pub fn dataset_specs() -> Vec<DatasetSpec> {
    SHIPPED
        .iter()
        .map(|d| {
            let facts = fact(d.name).expect("data/FACTS has every shipped dataset");
            let format = facts
                .variables
                .iter()
                .map(|v| FormatRow {
                    name: v.name.clone(),
                    ty: match v.levels {
                        Some(levels) => format!("Category ({levels} levels)"),
                        None => v.ty.clone(),
                    },
                    label: v.label.clone(),
                    unit: v.unit.clone(),
                    values: if v.value_labels.is_empty() {
                        String::new()
                    } else {
                        value_labels_text(&v.value_labels)
                    },
                    missing: v.missing,
                })
                .collect();
            DatasetSpec {
                name: d.name,
                kind: d.kind,
                licence: d.licence,
                rows: facts.rows,
                columns: facts.variables.len(),
                panel: facts.panel.clone(),
                format,
                help: d.help,
            }
        })
        .collect()
}

/// The first line of a sample data file.
pub const DATA_HEAD: &[u8] = b"zeff sample data 1\n";

/// Why a sample data file was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DataError {
    /// The bytes are not a sample data file at all.
    NotADataFile,
    /// The file ends, or goes wrong, in its file of this number, counted from 1.
    Cut(usize),
    /// This engine has its sample data inside.
    DataInside,
    /// A file of the name is in it, and its checksum is not the one this engine was built with.
    NotThisEngines(String),
    /// It has no file of the name.
    Missing(String),
    /// It has a file this engine has not.
    Unknown(String),
}

impl fmt::Display for DataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DataError::NotADataFile => write!(f, "this is not a sample data file of Zeff"),
            DataError::Cut(file) => {
                write!(f, "the sample data file is cut short in its file {file}")
            }
            DataError::DataInside => write!(
                f,
                "this engine has its sample data inside and takes no sample data file"
            ),
            DataError::NotThisEngines(name) => write!(
                f,
                "the sample data file is of another build of Zeff: its `{name}` is not the file of this engine"
            ),
            DataError::Missing(name) => write!(
                f,
                "the sample data file is of another build of Zeff: it has no `{name}`"
            ),
            DataError::Unknown(name) => write!(
                f,
                "the sample data file is of another build of Zeff: it has `{name}`, which this engine has not"
            ),
        }
    }
}

impl std::error::Error for DataError {}

/// A sample data file of `files`: [`DATA_HEAD`], then for each file a line `file <name>
/// <bytes>` and the file, that many bytes.
pub fn write_data_file(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = DATA_HEAD.to_vec();
    for (name, bytes) in files {
        out.extend_from_slice(format!("file {name} {}\n", bytes.len()).as_bytes());
        out.extend_from_slice(bytes);
    }
    out
}

/// The files of a sample data file, in its order.
pub fn read_data_file(file: &[u8]) -> Result<Vec<(&str, &[u8])>, DataError> {
    let mut rest = file
        .strip_prefix(DATA_HEAD)
        .ok_or(DataError::NotADataFile)?;
    let mut files = Vec::new();
    while !rest.is_empty() {
        let cut = DataError::Cut(files.len() + 1);
        let end = rest.iter().position(|b| *b == b'\n').ok_or(cut.clone())?;
        let line = std::str::from_utf8(&rest[..end]).map_err(|_| cut.clone())?;
        let mut words = line.split(' ');
        let (Some("file"), Some(name), Some(length), None) =
            (words.next(), words.next(), words.next(), words.next())
        else {
            return Err(cut);
        };
        let length: usize = length.parse().map_err(|_| cut.clone())?;
        let after = &rest[end + 1..];
        if length > after.len() {
            return Err(cut);
        }
        files.push((name, &after[..length]));
        rest = &after[length..];
    }
    Ok(files)
}

/// The checksum `data/CHECKSUMS` lists for a data file, `blake3:<64 digits>`.
pub fn checksum(name: &str) -> Option<&'static str> {
    CHECKSUMS.lines().find_map(|line| {
        let (sum, listed) = line.split_once("  ")?;
        (listed == name).then_some(sum)
    })
}

/// Whether `files` are the data files of this engine, each once and each with the checksum
/// the engine was built with.
pub fn verify(files: &[(&str, &[u8])]) -> Result<(), DataError> {
    let ours = self::files();
    for (name, bytes) in files {
        if !ours.iter().any(|file| file == name) {
            return Err(DataError::Unknown((*name).to_string()));
        }
        if checksum(name) != Some(zeff_hash::labelled(bytes).as_str()) {
            return Err(DataError::NotThisEngines((*name).to_string()));
        }
    }
    for name in &ours {
        if !files.iter().any(|(file, _)| file == name) {
            return Err(DataError::Missing(name.clone()));
        }
    }
    Ok(())
}

/// The sample data file of this build: every data file, in the order of [`files`]. `None`
/// from a build that keeps the data apart, which has not the files to write.
pub fn data_file() -> Option<Vec<u8>> {
    if APART {
        return None;
    }
    let names = files();
    let inside: Vec<(&str, &[u8])> = names
        .iter()
        .filter_map(|name| Some((name.as_str(), file(name)?)))
        .collect();
    Some(write_data_file(&inside))
}

/// Give the engine its sample data file. It is taken whole or not at all. It is refused
/// unless every file of it is a data file of this engine, by its BLAKE3 checksum, and every
/// data file is in it. The number of files taken is returned. Given again, the same file
/// changes nothing.
pub fn supply(file: &[u8]) -> Result<usize, DataError> {
    let files = read_data_file(file)?;
    if !APART {
        return Err(DataError::DataInside);
    }
    verify(&files)?;
    let count = files.len();
    let _ = SUPPLIED.set(
        files
            .into_iter()
            .map(|(name, bytes)| (name.to_string(), bytes.to_vec()))
            .collect(),
    );
    Ok(count)
}

/// The error of a script that needs a dataset, or a file of the `zeff:` root, before the
/// sample data have arrived (Z0721): `what` is `dataset \`wages\`` or `file \`zeff:wages.csv\``.
pub fn not_arrived(what: &str, script: &str, span: Span) -> Diagnostic {
    Diagnostic::error("Z0721", format!("the sample {what} has not arrived yet"))
        .in_file(script)
        .primary(span, "the sample data are fetched after the start")
        .help("the sample data travel apart from the engine and come a moment after it. Run the script again when they are here")
}

/// `{"0": "male", "1": "female"}` as `0 male, 1 female`, through the column kernel's reader.
fn value_labels_text(json: &str) -> String {
    zeff_columns::parse_value_labels(json)
        .map(|pairs| {
            pairs
                .iter()
                .map(|(k, v)| format!("{k} {v}"))
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default()
}

/// `dataset(name)`: the dataset as a frame with its labels, categories and panel declaration.
pub fn dataset(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    let name = match args.get(0) {
        Some(Value::Var(name)) => name.clone(),
        Some(Value::Str(name)) => name.clone(),
        _ => {
            return Err(fail(
                Diagnostic::error("Z9001", "internal error: this is a bug in Zeff, not in your script (dataset was called without a name)")
                    .in_file(ctx.script)
                    .primary(ctx.callee_span, "the call that failed"),
            ));
        }
    };
    let Some(table) = table(&name) else {
        let names: Vec<&str> = SHIPPED.iter().map(|d| d.name).collect();
        if waiting() && names.contains(&name.as_str()) {
            return Err(fail(not_arrived(
                &format!("dataset `{name}`"),
                ctx.script,
                ctx.span_of(0),
            )));
        }
        let mut d = Diagnostic::error("Z0101", format!("no dataset is called `{name}`"))
            .in_file(ctx.script)
            .primary(ctx.span_of(0), "not a built-in dataset");
        d = match did_you_mean(&name, names.iter().copied()) {
            Some(near) => d.help(format!("did you mean `{near}`?")),
            None => d.help(format!(
                "the datasets of this release: {}; `datasets()` lists them",
                names.join(", ")
            )),
        };
        return Err(fail(d));
    };
    Ok(Value::Frame(Frame {
        table: Rc::new(table),
        name: Some(name),
    }))
}

/// `datasets()`: the table of the shipped datasets.
pub fn datasets(_ctx: &mut CallContext<'_>, _args: Args) -> Result<Value, Fail> {
    let rows = SHIPPED
        .iter()
        .map(|d| {
            let (rows, cols, bytes) = fact(d.name).map_or((0, 0, 0), |facts| {
                (
                    facts.rows,
                    facts.variables.len(),
                    facts.csv_bytes + facts.arrow_bytes,
                )
            });
            vec![
                d.name.to_string(),
                format!("{} × {}", count(rows as u64), count(cols as u64)),
                d.kind.to_string(),
                d.licence.to_string(),
                d.source.to_string(),
                size_text(bytes),
            ]
        })
        .collect();
    Ok(Value::Table(zeff_core::value::Table {
        behind: None,
        title: format!("datasets: {} built in", SHIPPED.len()),
        columns: vec![
            ("name".to_string(), Align::Left),
            ("rows × columns".to_string(), Align::Right),
            ("kind".to_string(), Align::Left),
            ("licence".to_string(), Align::Left),
            ("source".to_string(), Align::Left),
            ("size".to_string(), Align::Right),
        ],
        rows,
        more: Vec::new(),
        rules: Vec::new(),
        before: Vec::new(),
        after: Vec::new(),
    }))
}

fn size_text(bytes: usize) -> String {
    if bytes < 1000 {
        format!("{bytes} B")
    } else if bytes < 1_000_000 {
        format!("{} kB", (bytes + 500) / 1000)
    } else {
        format!("{:.1} MB", bytes as f64 / 1e6)
    }
}

/// The functions of `datasets` in this release, with their help pages.
pub fn functions() -> Vec<Function> {
    vec![
        Function {
            spec: FunctionSpec {
                name: "dataset",
                package: "datasets",
                method: false,
                params: vec![ParamSpec::required("name", "Var")],
                rest: None,
                returns: "Frame",
                diagnostics: vec![
                    DiagnosticDecl::new("Z0101", "no dataset of that name ships with this release"),
                    DiagnosticDecl::new(
                        "Z0721",
                        "in a browser, the sample data have not arrived yet",
                    ),
                ],
                help: zeff_registry::help_page!("../help/dataset.md"),
                accuracy: None,
            },
            body: dataset,
        },
        Function {
            spec: FunctionSpec {
                name: "datasets",
                package: "datasets",
                method: false,
                params: vec![],
                rest: None,
                returns: "Table",
                diagnostics: vec![],
                help: zeff_registry::help_page!("../help/datasets.md"),
                accuracy: None,
            },
            body: datasets,
        },
    ]
}
