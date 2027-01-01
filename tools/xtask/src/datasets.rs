//! `cargo run -p xtask -- build-datasets`: the Arrow files of the shipped datasets (Engine and
//! Project Specification, section 8.5), built from the CSV files the generating scripts write,
//! with the labels, units, value labels, categories and panel declaration of each dataset, and
//! the BLAKE3 checksums of every shipped file. Continuous integration rebuilds and compares, so a
//! shipped file is always what the scripts and these declarations produce. Parquet, the kept
//! format of section 8.7, arrives with its reader and writer at 0.11.0; until then the Arrow IPC
//! form of the kernel carries the same metadata.

use std::path::Path;
use std::process::ExitCode;
use zeff_columns::{Column, FrameMetadata, MetadataKey, Table, write_ipc};
use zeff_data::csv::{CsvOptions, TypeSpec, read_csv};

/// What a dataset's variables carry beyond their values.
struct Variable {
    name: &'static str,
    ty: TypeSpec,
    label: &'static str,
    unit: &'static str,
    /// Value labels as JSON, `{"0": "male", "1": "female"}`, or empty.
    value_labels: &'static str,
    /// The levels of a category, in order; empty for the other types.
    levels: &'static [&'static str],
}

struct Dataset {
    name: &'static str,
    source: &'static str,
    panel: Option<(&'static str, &'static str)>,
    variables: Vec<Variable>,
}

fn variable(name: &'static str, ty: TypeSpec, label: &'static str) -> Variable {
    Variable {
        name,
        ty,
        label,
        unit: "",
        value_labels: "",
        levels: &[],
    }
}

/// The regions of `staff`, in the order of its sites.
const REGIONS: [&str; 4] = ["North", "East", "South", "West"];

const INDUSTRIES: [&str; 12] = [
    "Agriculture",
    "Mining",
    "Utilities",
    "Construction",
    "Manufacturing",
    "Retail",
    "Transport",
    "Finance",
    "Services",
    "Education",
    "Health",
    "Public administration",
];

fn declarations() -> Vec<Dataset> {
    vec![
        Dataset {
            name: "wages",
            source: "zeff:wages.csv (synthetic; generate/wages.py, seed 20261019)",
            panel: Some(("worker", "year")),
            variables: vec![
                variable("worker", TypeSpec::Int, "Worker identifier"),
                variable("year", TypeSpec::Int, "Calendar year"),
                Variable {
                    unit: "USD per hour",
                    ..variable("wage", TypeSpec::Float, "Hourly wage")
                },
                Variable {
                    unit: "years",
                    ..variable("educ", TypeSpec::Int, "Years of schooling")
                },
                Variable {
                    unit: "years",
                    ..variable(
                        "exper",
                        TypeSpec::Int,
                        "Potential labour-market experience: age less schooling less six",
                    )
                },
                Variable {
                    unit: "years",
                    ..variable("age", TypeSpec::Int, "Age")
                },
                Variable {
                    unit: "hours per week",
                    ..variable("hours", TypeSpec::Float, "Hours worked")
                },
                Variable {
                    value_labels: "{\"0\": \"no\", \"1\": \"yes\"}",
                    ..variable("union", TypeSpec::Int, "Union member")
                },
                Variable {
                    value_labels: "{\"0\": \"male\", \"1\": \"female\"}",
                    ..variable("female", TypeSpec::Int, "Sex")
                },
                Variable {
                    levels: &INDUSTRIES,
                    ..variable("industry", TypeSpec::Str, "Industry")
                },
                variable("firm", TypeSpec::Int, "Firm identifier"),
            ],
        },
        Dataset {
            name: "firms",
            source: "zeff:firms.csv (synthetic; generate/firms.py, seed 20261102)",
            panel: None,
            variables: vec![
                variable("firm", TypeSpec::Int, "Firm identifier"),
                Variable {
                    levels: &INDUSTRIES,
                    ..variable("industry", TypeSpec::Str, "Industry")
                },
                Variable {
                    unit: "workers",
                    ..variable("size", TypeSpec::Int, "Workers observed in wages")
                },
                variable("founded", TypeSpec::Date(None), "Date founded"),
            ],
        },
        Dataset {
            name: "staff",
            source: "zeff:staff.csv (synthetic; generate/staff.py, seed 20261116)",
            panel: None,
            variables: vec![
                variable("employee", TypeSpec::Int, "Employee identifier"),
                variable("site", TypeSpec::Int, "Site of work, 1 to 12"),
                Variable {
                    levels: &REGIONS,
                    ..variable("region", TypeSpec::Str, "Region of the site")
                },
                Variable {
                    unit: "years",
                    ..variable("age", TypeSpec::Int, "Age")
                },
                Variable {
                    value_labels: "{\"0\": \"no\", \"1\": \"yes\"}",
                    ..variable(
                        "offer",
                        TypeSpec::Int,
                        "Offered the training course, by lot",
                    )
                },
                Variable {
                    unit: "km",
                    ..variable(
                        "distance",
                        TypeSpec::Float,
                        "Distance from home to the training centre",
                    )
                },
                Variable {
                    value_labels: "{\"0\": \"no\", \"1\": \"yes\"}",
                    ..variable("training", TypeSpec::Int, "Took the training course")
                },
                Variable {
                    unit: "years",
                    ..variable(
                        "tenure",
                        TypeSpec::Float,
                        "Years with the firm since the course",
                    )
                },
                Variable {
                    unit: "units per hour",
                    ..variable(
                        "productivity",
                        TypeSpec::Float,
                        "Output per hour after the course",
                    )
                },
            ],
        },
        Dataset {
            name: "sleep",
            source: "zeff:sleep.csv (Student 1908, from Cushny and Peebles 1905)",
            panel: None,
            variables: vec![
                Variable {
                    unit: "hours",
                    ..variable(
                        "extra",
                        TypeSpec::Float,
                        "Extra hours of sleep, against control",
                    )
                },
                Variable {
                    value_labels: "{\"1\": \"dextro-hyoscyamine\", \"2\": \"laevo-hyoscyamine\"}",
                    ..variable("group", TypeSpec::Int, "Drug given")
                },
                variable("id", TypeSpec::Int, "Patient"),
            ],
        },
        Dataset {
            name: "engagement",
            source: "zeff:engagement.csv (synthetic; generate/engagement.py, seed 20261127)",
            panel: None,
            variables: vec![
                variable(
                    "employee",
                    TypeSpec::Int,
                    "Employee identifier, as in staff",
                ),
                Variable {
                    unit: "1 strongly disagree to 5 strongly agree",
                    ..variable("eng1", TypeSpec::Int, "I look forward to coming to work")
                },
                Variable {
                    unit: "1 strongly disagree to 5 strongly agree",
                    ..variable("eng2", TypeSpec::Int, "My work matters to me")
                },
                Variable {
                    unit: "1 strongly disagree to 5 strongly agree",
                    ..variable(
                        "eng3",
                        TypeSpec::Int,
                        "I put more into my work than is asked",
                    )
                },
                Variable {
                    unit: "1 strongly disagree to 5 strongly agree",
                    ..variable(
                        "eng4",
                        TypeSpec::Int,
                        "I often think of leaving (worded in reverse)",
                    )
                },
                Variable {
                    unit: "1 strongly disagree to 5 strongly agree",
                    ..variable("eng5", TypeSpec::Int, "Time passes quickly when I work")
                },
                Variable {
                    unit: "1 strongly disagree to 5 strongly agree",
                    ..variable("eng6", TypeSpec::Int, "I am proud of what my team does")
                },
                Variable {
                    value_labels: "{\"0\": \"no\", \"1\": \"yes\"}",
                    ..variable(
                        "recommend_before",
                        TypeSpec::Int,
                        "Would recommend the firm, before the course",
                    )
                },
                Variable {
                    value_labels: "{\"0\": \"no\", \"1\": \"yes\"}",
                    ..variable(
                        "recommend_after",
                        TypeSpec::Int,
                        "Would recommend the firm, after the course",
                    )
                },
            ],
        },
    ]
}

fn build_one(
    folder: &Path,
    dataset: &Dataset,
) -> Result<(String, String, Vec<String>, zeff_datasets::Facts), String> {
    let csv_path = folder.join(format!("{}.csv", dataset.name));
    let bytes = std::fs::read(&csv_path).map_err(|e| format!("{}: {e}", csv_path.display()))?;
    let options = CsvOptions {
        types: dataset
            .variables
            .iter()
            .map(|v| (v.name.to_string(), v.ty.clone()))
            .collect(),
        ..CsvOptions::default()
    };
    let read = read_csv(&bytes, &options).map_err(|e| format!("{}: {e:?}", dataset.name))?;
    let mut columns: Vec<(String, Column)> = Vec::new();
    for v in &dataset.variables {
        let column = read
            .table
            .column(v.name)
            .ok_or_else(|| format!("{}: no column `{}` in the CSV", dataset.name, v.name))?;
        let mut column = if v.levels.is_empty() {
            column.clone()
        } else {
            // A category: the levels in the declared order, each row its level's position.
            let labels: Vec<Option<&str>> = column
                .as_strs()
                .ok_or_else(|| format!("{}: `{}` is not text", dataset.name, v.name))?
                .collect();
            let codes = labels.iter().map(|label| {
                label.map(|l| {
                    v.levels
                        .iter()
                        .position(|lvl| *lvl == l)
                        .unwrap_or_else(|| {
                            panic!("{}: `{l}` is not a level of {}", dataset.name, v.name)
                        }) as i32
                })
            });
            Column::categories(v.levels.iter().map(|l| l.to_string()).collect(), codes)
                .map_err(|e| format!("{}: {e}", dataset.name))?
        };
        column = column.with_entry(MetadataKey::Label, v.label);
        if !v.unit.is_empty() {
            column = column.with_entry(MetadataKey::Unit, v.unit);
        }
        if !v.value_labels.is_empty() {
            column = column.with_entry(MetadataKey::ValueLabels, v.value_labels);
        }
        columns.push((v.name.to_string(), column));
    }
    let table = Table::new(columns)
        .map_err(|e| format!("{}: {e}", dataset.name))?
        .with_metadata(FrameMetadata {
            source: Some(dataset.source.to_string()),
            panel: dataset
                .panel
                .map(|(unit, time)| (unit.to_string(), time.to_string())),
        });
    let ipc = write_ipc(&table).map_err(|e| format!("{}: {e}", dataset.name))?;
    let arrow_path = folder.join(format!("{}.arrow", dataset.name));
    std::fs::write(&arrow_path, &ipc).map_err(|e| format!("{}: {e}", arrow_path.display()))?;
    println!(
        "{}: {} rows × {} variables, {} bytes of CSV, {} bytes of Arrow",
        dataset.name,
        table.rows(),
        table.n_cols(),
        bytes.len(),
        ipc.len()
    );
    // The datasets the `zeff:` root serves as an Excel workbook too, for the examples of
    // `import`, written as `save` writes one.
    let workbook = if zeff_datasets::WORKBOOKS.contains(&dataset.name) {
        let xlsx = zeff_columns::workbook_write::write(&table, false)
            .map_err(|e| format!("{}: {e}", dataset.name))?;
        let path = folder.join(format!("{}.xlsx", dataset.name));
        std::fs::write(&path, &xlsx).map_err(|e| format!("{}: {e}", path.display()))?;
        println!("{}: {} bytes of Excel", dataset.name, xlsx.len());
        Some(format!(
            "{}  {}.xlsx",
            zeff_hash::labelled(&xlsx),
            dataset.name
        ))
    } else {
        None
    };
    // And those it serves as a Stata file, of the version `save` writes unless told another.
    let stata = if zeff_datasets::STATA_FILES.contains(&dataset.name) {
        let dta = zeff_columns::dta_write::write(&table, zeff_columns::dta_write::DEFAULT_VERSION)
            .map_err(|e| format!("{}: {e:?}", dataset.name))?;
        let path = folder.join(format!("{}.dta", dataset.name));
        std::fs::write(&path, &dta).map_err(|e| format!("{}: {e}", path.display()))?;
        println!("{}: {} bytes of Stata", dataset.name, dta.len());
        Some(format!(
            "{}  {}.dta",
            zeff_hash::labelled(&dta),
            dataset.name
        ))
    } else {
        None
    };
    // And those it serves as a JSON file, an object whose `rows` are the records, one a line.
    let json = if zeff_datasets::JSON_FILES.contains(&dataset.name) {
        let text = json_of(dataset.name, &table)?;
        let path = folder.join(format!("{}.json", dataset.name));
        std::fs::write(&path, text.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))?;
        println!("{}: {} bytes of JSON", dataset.name, text.len());
        Some(format!(
            "{}  {}.json",
            zeff_hash::labelled(text.as_bytes()),
            dataset.name
        ))
    } else {
        None
    };
    // And those it serves as fixed-width text, each value right-aligned in six characters.
    let fixed = if zeff_datasets::FIXED_FILES.contains(&dataset.name) {
        let text = fixed_of(dataset.name, &table)?;
        let path = folder.join(format!("{}.fwf", dataset.name));
        std::fs::write(&path, text.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))?;
        println!("{}: {} bytes of fixed-width text", dataset.name, text.len());
        Some(format!(
            "{}  {}.fwf",
            zeff_hash::labelled(text.as_bytes()),
            dataset.name
        ))
    } else {
        None
    };
    // And those it serves as a zip archive too, of the CSV file and the JSON file written above.
    let zip = if zeff_datasets::ZIP_FILES.contains(&dataset.name) {
        let json = std::fs::read(folder.join(format!("{}.json", dataset.name)))
            .map_err(|e| format!("{}: the JSON file for the zip archive: {e}", dataset.name))?;
        let csv_name = format!("{}.csv", dataset.name);
        let json_name = format!("{}.json", dataset.name);
        let archive = zeff_columns::packed::zip_of(&[
            (csv_name.as_str(), bytes.as_slice()),
            (json_name.as_str(), json.as_slice()),
        ])
        .map_err(|e| format!("{}: {e}", dataset.name))?;
        let path = folder.join(format!("{}.zip", dataset.name));
        std::fs::write(&path, &archive).map_err(|e| format!("{}: {e}", path.display()))?;
        println!("{}: {} bytes of zip archive", dataset.name, archive.len());
        Some(format!(
            "{}  {}.zip",
            zeff_hash::labelled(&archive),
            dataset.name
        ))
    } else {
        None
    };
    // And those it serves as a SAS data file with a catalogue of formats, and as a SAS
    // transport file. Zeff writes none of them, so they are laid out by
    // `tests/reference/sas_build.py` and `tests/reference/xpt_build.py` and are taken here
    // as they lie.
    let mut sas = Vec::new();
    if zeff_datasets::SAS_FILES.contains(&dataset.name) {
        for extension in ["sas7bdat", "sas7bcat", "xpt"] {
            let name = format!("{}.{extension}", dataset.name);
            let held = std::fs::read(folder.join(&name)).map_err(|e| {
                format!(
                    "{name}: {e}. Run `python3 -I tests/reference/sas_build.py` and `python3 -I tests/reference/xpt_build.py` first"
                )
            })?;
            println!("{}: {} bytes of SAS, {extension}", dataset.name, held.len());
            sas.push(format!("{}  {name}", zeff_hash::labelled(&held)));
        }
    }
    // And those it serves as an SPSS file, packed by codes, as `save` writes a `.sav`.
    let spss = if zeff_datasets::SPSS_FILES.contains(&dataset.name) {
        let sav = zeff_columns::sav_write::write(&table, zeff_columns::sav_write::Packing::Codes)
            .map_err(|e| format!("{}: {e:?}", dataset.name))?;
        let path = folder.join(format!("{}.sav", dataset.name));
        std::fs::write(&path, &sav).map_err(|e| format!("{}: {e}", path.display()))?;
        println!("{}: {} bytes of SPSS", dataset.name, sav.len());
        Some(format!(
            "{}  {}.sav",
            zeff_hash::labelled(&sav),
            dataset.name
        ))
    } else {
        None
    };
    Ok((
        format!("{}  {}.csv", zeff_hash::labelled(&bytes), dataset.name),
        format!("{}  {}.arrow", zeff_hash::labelled(&ipc), dataset.name),
        workbook
            .into_iter()
            .chain(stata)
            .chain(json)
            .chain(fixed)
            .chain(zip)
            .chain(sas)
            .chain(spss)
            .collect(),
        zeff_datasets::facts_of(dataset.name, &table, bytes.len(), ipc.len()),
    ))
}

pub fn build() -> ExitCode {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/tier1/datasets/data");
    let mut checksums: Vec<String> = Vec::new();
    let mut facts: Vec<zeff_datasets::Facts> = Vec::new();
    for dataset in declarations() {
        match build_one(&folder, &dataset) {
            Ok((csv, arrow, workbook, known)) => {
                checksums.push(csv);
                checksums.push(arrow);
                checksums.extend(workbook);
                facts.push(known);
            }
            Err(error) => {
                eprintln!("{error}");
                return ExitCode::from(1);
            }
        }
    }
    checksums.sort();
    let text = format!(
        "# BLAKE3 checksums of the shipped dataset files (cargo run -p xtask -- build-datasets)\n{}\n",
        checksums.join("\n")
    );
    if let Err(e) = std::fs::write(folder.join("CHECKSUMS"), text) {
        eprintln!("CHECKSUMS: {e}");
        return ExitCode::from(1);
    }
    println!("wrote CHECKSUMS");
    // What the engine knows of each dataset without its data: the dataset pages, the listing
    // and the checker read this file, and a build for the browser has it without the data.
    facts.sort_by(|a, b| a.name.cmp(&b.name));
    if let Err(e) = std::fs::write(folder.join("FACTS"), zeff_datasets::facts_text(&facts)) {
        eprintln!("FACTS: {e}");
        return ExitCode::from(1);
    }
    println!("wrote FACTS");
    ExitCode::SUCCESS
}

/// A dataset as JSON: an object naming the dataset, whose `rows` are its records, one a line.
/// A Float is written with a point, so that it is read back as a Float; a missing value is
/// `null`. Only the types of the datasets that ship as JSON are written.
fn json_of(name: &str, table: &zeff_columns::Table) -> Result<String, String> {
    use zeff_columns::Value;
    let mut out = format!("{{\"dataset\": \"{name}\", \"rows\": [\n");
    for row in 0..table.rows() {
        let mut fields = Vec::new();
        for (column, values) in table.columns() {
            let value = match values.get(row) {
                None | Some(Value::Na) => "null".to_string(),
                Some(Value::Int(i)) => i.to_string(),
                Some(Value::Float(x)) if x.is_finite() => format!("{x:?}"),
                Some(Value::Bool(b)) => b.to_string(),
                Some(other) => {
                    return Err(format!(
                        "{name}: `{column}` holds {other:?}, which this writer does not write"
                    ));
                }
            };
            fields.push(format!("\"{column}\": {value}"));
        }
        let comma = if row + 1 < table.rows() { "," } else { "" };
        out.push_str(&format!("  {{{}}}{comma}\n", fields.join(", ")));
    }
    out.push_str("]}\n");
    Ok(out)
}

/// A dataset as fixed-width text: each value right-aligned in a field of six characters, a
/// missing value blank, and no line of names. Only the types of the datasets that ship as
/// fixed-width text are written.
fn fixed_of(name: &str, table: &zeff_columns::Table) -> Result<String, String> {
    use zeff_columns::Value;
    let mut out = String::new();
    for row in 0..table.rows() {
        for (column, values) in table.columns() {
            let value = match values.get(row) {
                None | Some(Value::Na) => String::new(),
                Some(Value::Int(i)) => i.to_string(),
                Some(Value::Float(x)) if x.is_finite() => format!("{x:?}"),
                Some(other) => {
                    return Err(format!(
                        "{name}: `{column}` holds {other:?}, which this writer does not write"
                    ));
                }
            };
            if value.chars().count() > 6 {
                return Err(format!(
                    "{name}: `{column}` holds {value}, wider than its field"
                ));
            }
            out.push_str(&format!("{value:>6}"));
        }
        out.push('\n');
    }
    Ok(out)
}
