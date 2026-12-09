//! Word and LaTeX tables (Language Reference, section 3.8, "Table, Plot: `.export()` writes
//! them", and section 10.2, "the exported .docx and .tex carry the same layout"; Engine and
//! Project Specification, section 2, "Writes"; release 0.4.0, steps 13 and 19): a table, or a
//! result through its summary table.
//!
//! Both writers are pure functions of the table, so the bytes are the same on every target and
//! the conformance report hashes them. The `.docx` is a minimal WordprocessingML document in a
//! zip container written here by hand, with the stored method and a fixed timestamp, so that no
//! crate is added; the `.tex` is a `tabular` with booktabs rules, the lines above and below the
//! printed grid as table notes, and special characters escaped.

use zeff_core::display::{
    degrees_text, fixed, p_value_text, test_result_after, test_result_before,
};
use zeff_core::runtime::{Args, CallContext, Fail, fail};
use zeff_core::value::{
    Align, FigureFormat, FigureRequest, FigureSize, Plot, Table, TestResult, Value,
};
use zeff_diagnostics::Diagnostic;

/// The slots of `export`: what is written, the path, and for a plot the size of its page and
/// whether its notes are written under it.
const PATH: usize = 1;
const SIZE: usize = 2;
const NOTES: usize = 3;

/// The extensions of the formats a figure is written in.
const FIGURE_EXTENSIONS: [&str; 3] = ["svg", "pdf", "png"];

/// The formats a table is written in, chosen by the path's extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// Word, `.docx`.
    Docx,
    /// LaTeX, `.tex`.
    Tex,
    /// Typst, `.typ`.
    Typ,
}

impl Format {
    /// The format of a path by its extension, compared without regard to case; `None` when the
    /// path has no extension, one Zeff does not write, or no name before it.
    pub fn of(path: &str) -> Option<Format> {
        let name = path.rsplit('/').next().unwrap_or(path);
        let (stem, extension) = name.rsplit_once('.')?;
        if stem.is_empty() {
            return None;
        }
        match extension.to_ascii_lowercase().as_str() {
            "docx" => Some(Format::Docx),
            "tex" => Some(Format::Tex),
            "typ" => Some(Format::Typ),
            _ => None,
        }
    }
}

/// The name of a file without its folders, and its name and extension apart when it has both.
fn parts(path: &str) -> (&str, Option<(&str, &str)>) {
    let name = path.rsplit('/').next().unwrap_or(path);
    let split = name
        .rsplit_once('.')
        .filter(|(stem, extension)| !stem.is_empty() && !extension.is_empty());
    (name, split)
}

/// The path a file is written at: `output/` by default (section 2, "Writes"), so a bare name
/// is written there; a path with a folder, or one of the form `root:file`, goes to the
/// project's rules as written.
fn written_at(path: String) -> String {
    if path.contains('/') || path.contains(':') {
        path
    } else {
        format!("output/{path}")
    }
}

/// `p.export(path, size:, notes:)` on a plot (release 0.7.0, step 21d; Language Reference,
/// section 7.6): the plot laid out on a page of `size` and written as the figure the
/// extension names. The plot value carries the writer of the `plot` package, which draws it.
fn export_plot(
    ctx: &mut CallContext<'_>,
    plot: &Plot,
    path: String,
    args: &Args,
) -> Result<Value, Fail> {
    let span = ctx.span_of(PATH);
    let (name, split) = parts(&path);
    let extension = split.map(|(_, extension)| extension.to_ascii_lowercase());
    let stem = split.map_or(name.trim_end_matches('.'), |(stem, _)| stem);
    let stem = if stem.is_empty() || stem.starts_with('.') {
        "figure"
    } else {
        stem
    };
    let instead = format!(
        "a plot is written as `.pdf` or `.svg`, drawn with lines and sharp at any size, as `.png`, in dots at 300 to the inch, or as `.typ`, its drawing placed in a Typst document: `output/{stem}.pdf`"
    );
    // A Typst file places the plot as its SVG.
    let as_typst = extension.as_deref() == Some("typ");
    let format = match extension.as_deref() {
        Some("svg" | "typ") => FigureFormat::Svg,
        Some("pdf") => FigureFormat::Pdf,
        Some("png") => FigureFormat::Png,
        Some(table @ ("docx" | "tex")) => {
            return Err(fail(
                Diagnostic::error(
                    "Z0716",
                    format!("`{path}`: `.{table}` is the format of a table, and this is a plot"),
                )
                .in_file(ctx.script)
                .primary(span, "not a format of a figure")
                .help(instead),
            ));
        }
        Some(other) => {
            return Err(fail(
                Diagnostic::error(
                    "Z0716",
                    format!("`{path}` has an extension Zeff does not write"),
                )
                .in_file(ctx.script)
                .primary(span, format!("`.{other}` is not a format of `export`"))
                .help(instead),
            ));
        }
        None => {
            let (message, label) = if name.starts_with('.') && name.len() > 1 {
                (
                    format!("`{path}` has no name before its extension"),
                    "a name is needed",
                )
            } else {
                (
                    format!("`{path}` has no extension, so no format is chosen"),
                    "which format?",
                )
            };
            return Err(fail(
                Diagnostic::error("Z0716", message)
                    .in_file(ctx.script)
                    .primary(span, label)
                    .help(instead),
            ));
        }
    };
    let not_a_size = |ctx: &CallContext<'_>, what: String| {
        fail(
            Diagnostic::error(
                "Z0401",
                format!("`size:` of `export` is one of one_column, two_column and slide, or a width and a height in millimetres, but this is {what}"),
            )
            .in_file(ctx.script)
            .primary(ctx.span_of(SIZE), "not a size")
            .help("write `size: two_column`, or `size: [120, 80]` for 120 mm by 80 mm"),
        )
    };
    let size = match args.get(SIZE) {
        None | Some(Value::Na) => FigureSize::DEFAULT,
        Some(Value::Word(word)) => match word.as_str() {
            "one_column" => FigureSize::OneColumn,
            "two_column" => FigureSize::TwoColumn,
            "slide" => FigureSize::Slide,
            other => return Err(not_a_size(ctx, format!("the word `{other}`"))),
        },
        Some(Value::List(items)) => {
            let lengths: Vec<f64> = items
                .iter()
                .filter_map(|item| match item {
                    Value::Int(n) => Some(*n as f64),
                    Value::Float(x) => Some(*x),
                    _ => None,
                })
                .collect();
            match (lengths.as_slice(), items.len()) {
                ([width, height], 2) => FigureSize::Millimetres(*width, *height),
                (_, 2) => {
                    return Err(not_a_size(
                        ctx,
                        "a list that holds something other than numbers".to_string(),
                    ));
                }
                (_, n) => {
                    return Err(not_a_size(
                        ctx,
                        format!("a list of {n} {}", if n == 1 { "item" } else { "items" }),
                    ));
                }
            }
        }
        Some(other) => return Err(not_a_size(ctx, other.type_word())),
    };
    let notes = matches!(args.get(NOTES), Some(Value::Bool(true)));
    let Some(writer) = plot.figure else {
        return Err(fail(
            Diagnostic::error(
                "Z9001",
                "internal error: this is a bug in Zeff, not in your script",
            )
            .in_file(ctx.script)
            .primary(ctx.callee_span, "a plot without the writer of its package"),
        ));
    };
    let request = FigureRequest {
        format,
        size,
        notes,
    };
    let bytes = (writer.0)(plot, &request).map_err(|problem| {
        let at = if problem.of_size && args.get(SIZE).is_some() {
            ctx.span_of(SIZE)
        } else {
            ctx.callee_span
        };
        fail(
            Diagnostic::error("Z0401", problem.message)
                .in_file(ctx.script)
                .primary(at, problem.label)
                .help(problem.help),
        )
    })?;
    let bytes = if as_typst {
        figure_typ(&String::from_utf8_lossy(&bytes)).into_bytes()
    } else {
        bytes
    };
    ctx.files
        .write(&written_at(path), &bytes, span, ctx.script)?;
    Ok(Value::Nothing)
}

/// A text as a string of Typst: in quotation marks, with the backslash, the quotation mark
/// and the characters that end a line written as escapes.
fn typst_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The definitions a `.typ` file of named values holds (open decision #219, option A;
/// release 0.10.0, step 39): a line for each name of the record, `#let mean_wage = 27.3712`,
/// in the record's order, under a line that says what the file is and how a paper reads it.
/// A whole number and a number with decimals are written as the engine prints them, and are
/// numbers of Typst; text is a string; yes and no are `true` and `false`; `NA` is `none`.
/// `Err` names the first value that is none of these, with the word for what it is.
pub fn definitions(file: &str, fields: &[(String, Value)]) -> Result<String, (String, String)> {
    let mut text = format!(
        "// Named values written by Zeff. In a paper: #import \"{file}\": *\n// then #name where the value is wanted. Written anew at every run.\n"
    );
    for (name, value) in fields {
        let written = match value {
            Value::Int(i) => i.to_string(),
            Value::Float(x) if x.is_finite() => zeff_core::display::format_float(*x),
            Value::Bool(b) => b.to_string(),
            Value::Str(s) => typst_string(s),
            Value::Na => "none".to_string(),
            Value::Float(_) => {
                return Err((name.clone(), "a number that is not finite".to_string()));
            }
            other => return Err((name.clone(), other.type_word())),
        };
        text.push_str(&format!("#let {name} = {written}\n"));
    }
    Ok(text)
}

/// `export(record, "numbers.typ")`: the named values of a script written for a paper to quote.
fn export_values(
    ctx: &mut CallContext<'_>,
    fields: &[(String, Value)],
    path: String,
) -> Result<Value, Fail> {
    let span = ctx.span_of(PATH);
    let name = path.rsplit('/').next().unwrap_or(&path).to_string();
    let typst = name
        .rsplit_once('.')
        .is_some_and(|(stem, extension)| !stem.is_empty() && extension.eq_ignore_ascii_case("typ"));
    if !typst {
        return Err(fail(
            Diagnostic::error(
                "Z0716",
                format!("`{path}`: named values are written as a `.typ` file of Typst definitions"),
            )
            .in_file(ctx.script)
            .primary(span, "not a `.typ` file")
            .help("write `export({mean_wage: m}, \"output/numbers.typ\")`; a paper imports the file and writes `#mean_wage`"),
        ));
    }
    if fields.is_empty() {
        return Err(fail(
            Diagnostic::error("Z0401", "`export` was given a record with no value in it")
                .in_file(ctx.script)
                .primary(ctx.span_of(0), "nothing to write")
                .help("name each value: `export({mean_wage: m, n: d.n_rows()}, \"output/numbers.typ\")`"),
        ));
    }
    let text = definitions(&name, fields).map_err(|(field, what)| {
        fail(
            Diagnostic::error(
                "Z0401",
                format!(
                    "a named value is a number, text, yes or no, but `{field}` is {what}"
                ),
            )
            .in_file(ctx.script)
            .primary(ctx.span_of(0), format!("`{field}` cannot be written as one value"))
            .help("take the one number wanted from it first, as `d.mean(wage)` or `fit.coef(educ)`; a table or a figure is exported by itself"),
        )
    })?;
    ctx.files
        .write(&written_at(path), text.as_bytes(), span, ctx.script)?;
    Ok(Value::Nothing)
}

/// `x.export(path)` on a table or a result (catalogue row 165): the table with its title, or the
/// result's summary table, as a Word or LaTeX file under the project folder. A bare file name
/// goes to `output/`, which the project's file interface creates as needed. A plot is written
/// as a figure, with `size:` and `notes:` ([`export_plot`]).
pub fn export(ctx: &mut CallContext<'_>, mut args: Args) -> Result<Value, Fail> {
    let receiver = args.take(0);
    if let Some(Value::Plot(plot)) = &receiver {
        let path = match args.get(PATH) {
            Some(Value::Str(path)) => path.clone(),
            _ => String::new(),
        };
        return export_plot(ctx, plot, path, &args);
    }
    // The size of a page and the notes of a plot are not options of a table.
    for (slot, option) in [(SIZE, "size"), (NOTES, "notes")] {
        if args.get(slot).is_some() {
            return Err(fail(
                Diagnostic::error(
                    "Z0401",
                    format!(
                        "`{option}:` belongs to the export of a plot, and this is {}",
                        receiver
                            .as_ref()
                            .map_or("nothing".to_string(), |v| v.type_word())
                    ),
                )
                .in_file(ctx.script)
                .primary(ctx.span_of(slot), "not used for a table or a result")
                .help(if option == "size" {
                    "leave `size:` out; a table takes the width of the page of the document it is put in"
                } else {
                    "leave `notes:` out; the notes of a table are the lines under it, and they are always written"
                }),
            ));
        }
    }
    // A record of named values is written as definitions a paper imports (open decision
    // #219).
    if let Some(Value::Record(fields)) = &receiver {
        let path = match args.get(PATH) {
            Some(Value::Str(path)) => path.clone(),
            _ => String::new(),
        };
        return export_values(ctx, fields, path);
    }
    let table = match receiver.as_ref().and_then(result_table) {
        Some(table) => table,
        None => {
            return Err(fail(
                Diagnostic::error(
                    "Z0401",
                    format!(
                        "`export` writes a table or a result, but this is {}",
                        receiver.map_or("nothing".to_string(), |v| v.type_word())
                    ),
                )
                .in_file(ctx.script)
                .primary(ctx.span_of(0), "not a table or a result"),
            ));
        }
    };
    let path = match args.get(PATH) {
        Some(Value::Str(path)) => path.clone(),
        _ => String::new(),
    };
    let span = ctx.span_of(PATH);
    // A bibliography file, from a table of references (`cite`): BibTeX or RIS by the
    // extension, whatever form the table was printed in.
    let extension = path
        .rsplit('/')
        .next()
        .and_then(|name| name.rsplit_once('.'))
        .filter(|(stem, _)| !stem.is_empty())
        .map(|(_, extension)| extension.to_ascii_lowercase());
    if let Some(extension @ ("bib" | "ris")) = extension.as_deref() {
        let Some(works) = crate::bibliography::works_behind(&table) else {
            return Err(fail(
                Diagnostic::error(
                    "Z0716",
                    format!("`{path}`: `.{extension}` is a file of references, and this table holds none"),
                )
                .in_file(ctx.script)
                .primary(span, "not a table of references")
                .help("a `.bib` or a `.ris` file is written from what `cite` gives: `fit.cite().export(\"output/references.bib\")`; any other table is written as `.docx`, `.tex` or `.typ`"),
            ));
        };
        let text = crate::bibliography::file_text(&works, extension == "bib");
        ctx.files
            .write(&written_at(path), text.as_bytes(), span, ctx.script)?;
        return Ok(Value::Nothing);
    }
    let Some(format) = Format::of(&path) else {
        let name = path.rsplit('/').next().unwrap_or(&path).to_string();
        let d = match name.rsplit_once('.') {
            Some((stem, extension)) if stem.is_empty() && !extension.is_empty() => {
                Diagnostic::error(
                    "Z0716",
                    format!("`{path}` has no name before its extension"),
                )
                .primary(span, "a name is needed")
                .help(format!(
                    "write a name before the extension: `output/table.{extension}`"
                ))
            }
            Some((stem, extension))
                if FIGURE_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str()) =>
            {
                Diagnostic::error(
                    "Z0716",
                    format!(
                        "`{path}`: `.{extension}` is the format of a figure, and this is not a plot"
                    ),
                )
                .primary(span, "not a format of a table")
                .help(format!(
                    "a table is written as `.docx` (Word), `.tex` (LaTeX) or `.typ` (Typst): `output/{stem}.docx`"
                ))
            }
            Some((stem, extension)) if !extension.is_empty() => Diagnostic::error(
                "Z0716",
                format!("`{path}` has an extension Zeff does not write"),
            )
            .primary(span, format!("`.{extension}` is not a format of `export`"))
            .help(format!(
                "a table is written as `.docx` (Word), `.tex` (LaTeX) or `.typ` (Typst): `output/{stem}.docx`"
            )),
            _ => Diagnostic::error(
                "Z0716",
                format!("`{path}` has no extension, so no format is chosen"),
            )
            .primary(span, "which format?")
            .help(format!(
                "write `.docx` for Word, `.tex` for LaTeX or `.typ` for Typst: `output/{}.docx`",
                if name.is_empty() {
                    "table"
                } else {
                    name.trim_end_matches('.')
                }
            )),
        };
        return Err(fail(d.in_file(ctx.script)));
    };
    let bytes = match format {
        Format::Docx => docx(&table),
        Format::Tex => tex(&table).into_bytes(),
        Format::Typ => typ(&table).into_bytes(),
    };
    ctx.files
        .write(&written_at(path), &bytes, span, ctx.script)?;
    Ok(Value::Nothing)
}

/// The table a value exports: a table itself, a regression's summary table (section 10.2), or a
/// test's result as a table (its title and header lines, the models it compares when it has
/// them, and its statistic); `None` for anything else.
pub fn result_table(value: &Value) -> Option<Table> {
    match value {
        Value::Table(table) => Some(table.clone()),
        Value::Fit(fit) => Some(fit.summary.clone()),
        Value::TestResult(result) => Some(test_table(result)),
        _ => None,
    }
}

/// A test's result as a table: the models' table with the statistic line under it when the
/// test has one (`compare`); otherwise one row of the statistic, its degrees of freedom and its
/// p-value.
pub fn test_table(result: &TestResult) -> Table {
    let before = test_result_before(result);
    let after = test_result_after(result);
    match &result.table {
        Some(table) => Table {
            behind: None,
            title: result.title.clone(),
            before,
            columns: table.columns.clone(),
            rows: table.rows.clone(),
            after,
            more: table.more.clone(),
            rules: table.rules.clone(),
        },
        // A test with an estimate prints its lines and needs no grid of the statistic.
        None if result.estimate.is_some() => Table {
            behind: None,
            title: result.title.clone(),
            before,
            columns: Vec::new(),
            rows: Vec::new(),
            after,
            more: Vec::new(),
            rules: Vec::new(),
        },
        None => Table {
            behind: None,
            title: result.title.clone(),
            before,
            columns: vec![
                ("statistic".to_string(), Align::Left),
                ("value".to_string(), Align::Right),
                ("df".to_string(), Align::Right),
                ("p value".to_string(), Align::Right),
            ],
            rows: vec![vec![
                result.statistic.name.clone(),
                fixed(result.statistic.value, 2),
                result
                    .statistic
                    .df
                    .iter()
                    .map(|&d| degrees_text(d))
                    .collect::<Vec<_>>()
                    .join(", "),
                p_value_text(result.p_value),
            ]],
            after: after
                .into_iter()
                .filter(|line| !line.starts_with(&result.statistic.name))
                .collect(),
            more: Vec::new(),
            rules: Vec::new(),
        },
    }
}

/// The sample every check exports: the summary of the shipped `wages` regression as `reg` prints
/// it (`help/reg.md`), fixed here so that the reference files under `tests/reference/exports/`,
/// the conformance report and the tests all write one table.
pub fn sample() -> Table {
    let row = |cells: [&str; 6]| -> Vec<String> { cells.iter().map(|c| c.to_string()).collect() };
    Table {
        behind: None,
        title: "reg · log(wage) ~ educ + exper + exper^2 + female".to_string(),
        before: vec![
            "N = 18,179 (233 rows dropped for NA in model variables)".to_string(),
            "standard errors: classical".to_string(),
        ],
        columns: vec![
            ("term".to_string(), Align::Left),
            ("estimate".to_string(), Align::Right),
            ("std.error".to_string(), Align::Right),
            ("t value".to_string(), Align::Right),
            ("p value".to_string(), Align::Right),
            ("95% CI".to_string(), Align::Left),
        ],
        rows: vec![
            row([
                "(intercept)",
                "1.7873",
                "0.0236",
                "75.74",
                "<0.001",
                "[1.7410, 1.8335]",
            ]),
            row([
                "educ",
                "0.0758",
                "0.0014",
                "55.80",
                "<0.001",
                "[0.0731, 0.0785]",
            ]),
            row([
                "exper",
                "0.0421",
                "0.0016",
                "26.36",
                "<0.001",
                "[0.0389, 0.0452]",
            ]),
            row([
                "exper^2",
                "-0.0007",
                "0.0001",
                "-13.09",
                "<0.001",
                "[-0.0008, -0.0006]",
            ]),
            row([
                "female",
                "-0.1319",
                "0.0064",
                "-20.63",
                "<0.001",
                "[-0.1445, -0.1194]",
            ]),
        ],
        after: vec!["R² 0.210 · adjusted R² 0.210".to_string()],
        more: Vec::new(),
        rules: Vec::new(),
    }
}

// ----- LaTeX -----

/// The LaTeX form: a comment with the title, then a `tabular` with booktabs rules (`\toprule`,
/// `\midrule` under the headings and above each row the table rules, `\bottomrule`), each column
/// aligned as the printed table aligns it, and the lines above and below the printed grid as
/// notes under the rules; a further table follows after a blank line. The file is meant for `\input` inside a `table` environment of a
/// document that loads `booktabs`.
pub fn tex(table: &Table) -> String {
    let mut out = String::from("% requires \\usepackage{booktabs}\n");
    table_tex(&mut out, table);
    out
}

fn table_tex(out: &mut String, table: &Table) {
    let k = table.columns.len().max(1);
    out.push_str(&format!("% {}\n", table.title.replace('\n', " ")));
    // A result without a grid (a test with an estimate and no table of groups) is its lines
    // alone: one column between two rules. A `tabular` without a column does not compile.
    if table.columns.is_empty() {
        out.push_str("\\begin{tabular}{@{}l@{}}\n\\toprule\n");
        for line in table.before.iter().chain(&table.after) {
            out.push_str(&format!("{} \\\\\n", escape_tex(&tex_note(line))));
        }
        out.push_str("\\bottomrule\n\\end{tabular}\n");
        for further in &table.more {
            out.push('\n');
            table_tex(out, further);
        }
        return;
    }
    let spec: String = table
        .columns
        .iter()
        .map(|(_, align)| match align {
            Align::Left => 'l',
            Align::Right => 'r',
        })
        .collect();
    out.push_str(&format!("\\begin{{tabular}}{{{spec}}}\n\\toprule\n"));
    let row = |cells: Vec<String>| -> String { format!("{} \\\\\n", cells.join(" & ")) };
    out.push_str(&row(table
        .columns
        .iter()
        .map(|(heading, _)| escape_tex(heading))
        .collect()));
    out.push_str("\\midrule\n");
    for (r, cells) in table.rows.iter().enumerate() {
        if table.rules.contains(&r) {
            out.push_str("\\midrule\n");
        }
        let mut escaped: Vec<String> = cells.iter().map(|c| escape_tex(c)).collect();
        escaped.resize(k, String::new());
        out.push_str(&row(escaped));
    }
    out.push_str("\\bottomrule\n");
    for line in table.before.iter().chain(&table.after) {
        out.push_str(&format!(
            "\\multicolumn{{{k}}}{{@{{}}l@{{}}}}{{\\footnotesize {}}} \\\\\n",
            escape_tex(&tex_note(line))
        ));
    }
    out.push_str("\\end{tabular}\n");
    for further in &table.more {
        out.push('\n');
        table_tex(out, further);
    }
}

/// A line under a table as a typeset table carries it (open decision #335). The screen marks
/// a note with `note:` or `warning[W1004]:` and writes names between backticks; in LaTeX a
/// backtick is an opening quotation mark, and a paper has no use for the engine's codes. So a
/// marked line becomes a sentence, after the columns it speaks of: the mark and the code are
/// left out, the first word takes a capital unless it is a name, and a full stop ends it.
/// Names are written in the table's own type, without the backticks, in every line.
fn tex_note(line: &str) -> String {
    // The mark stands at the start of the line or after the columns, `(2) ` or `(1) to (3) `.
    let mark = line.char_indices().map(|(i, _)| i).find_map(|i| {
        if i > 0 && !(line.starts_with('(') && line[..i].ends_with(") ")) {
            return None;
        }
        let rest = &line[i..];
        if rest.starts_with("note: ") {
            Some((i, i + "note: ".len()))
        } else if rest.starts_with("warning: ") {
            Some((i, i + "warning: ".len()))
        } else if rest.starts_with("warning[") {
            rest.find("]: ").map(|end| (i, i + end + "]: ".len()))
        } else {
            None
        }
    });
    let Some((start, end)) = mark else {
        return line.replace('`', "");
    };
    let said = &line[end..];
    let mut sentence = String::with_capacity(said.len() + 1);
    let mut letters = said.chars();
    match letters.next() {
        // A name keeps its own letters: `educ` is not written Educ.
        Some('`') => {}
        Some(first) => sentence.extend(first.to_uppercase()),
        None => {}
    }
    sentence.extend(letters.filter(|c| *c != '`'));
    if !sentence.ends_with(['.', '!', '?']) {
        sentence.push('.');
    }
    format!("{}{sentence}", &line[..start])
}

/// Text as LaTeX writes it: the special characters escaped, the comparison signs in maths mode,
/// and the symbols the printed tables and the lines of a test use (`²`, `·`, `−`, `×`, `…`,
/// `≠`, the Greek letters of the hypotheses) as their commands, so that the file compiles
/// under pdfLaTeX without extra packages.
pub fn escape_tex(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\textbackslash{}"),
            '&' | '%' | '$' | '#' | '_' | '{' | '}' => {
                out.push('\\');
                out.push(c);
            }
            '~' => out.push_str("\\textasciitilde{}"),
            '^' => out.push_str("\\textasciicircum{}"),
            '<' => out.push_str("$<$"),
            '>' => out.push_str("$>$"),
            '²' => out.push_str("\\textsuperscript{2}"),
            '³' => out.push_str("\\textsuperscript{3}"),
            '·' => out.push_str("$\\cdot$"),
            '−' => out.push_str("$-$"),
            '×' => out.push_str("$\\times$"),
            '≤' => out.push_str("$\\leq$"),
            '≥' => out.push_str("$\\geq$"),
            '…' => out.push_str("\\ldots{}"),
            '≠' => out.push_str("$\\neq$"),
            '≈' => out.push_str("$\\approx$"),
            '±' => out.push_str("$\\pm$"),
            '→' => out.push_str("$\\to$"),
            '∞' => out.push_str("$\\infty$"),
            '₁' => out.push_str("$_1$"),
            '₂' => out.push_str("$_2$"),
            'α' => out.push_str("$\\alpha$"),
            'β' => out.push_str("$\\beta$"),
            'γ' => out.push_str("$\\gamma$"),
            'δ' => out.push_str("$\\delta$"),
            'ε' => out.push_str("$\\varepsilon$"),
            'η' => out.push_str("$\\eta$"),
            'θ' => out.push_str("$\\theta$"),
            'λ' => out.push_str("$\\lambda$"),
            'μ' => out.push_str("$\\mu$"),
            'ν' => out.push_str("$\\nu$"),
            'π' => out.push_str("$\\pi$"),
            'ρ' => out.push_str("$\\rho$"),
            'σ' => out.push_str("$\\sigma$"),
            'τ' => out.push_str("$\\tau$"),
            'φ' => out.push_str("$\\varphi$"),
            'χ' => out.push_str("$\\chi$"),
            'ω' => out.push_str("$\\omega$"),
            'Γ' => out.push_str("$\\Gamma$"),
            'Δ' => out.push_str("$\\Delta$"),
            'Σ' => out.push_str("$\\Sigma$"),
            'Φ' => out.push_str("$\\Phi$"),
            other => out.push(other),
        }
    }
    out
}

// ----- Typst -----

/// The first line of every Typst file `export` writes: what it is and how it is placed.
const TYP_HEAD: &str = "// a Zeff export: place it in a document with `#include`\n";

/// The weight of the rules above and below a table, and of those inside it: the proportions of
/// the booktabs rules the LaTeX form draws.
const TYP_OUTER_RULE: &str = "0.8pt";
const TYP_INNER_RULE: &str = "0.5pt";

/// The size of the type of the lines under a table, against the table's own.
const TYP_NOTE_SIZE: &str = "0.85em";

/// The Typst form, in the layout of the LaTeX form: a comment with the title, then a `table`
/// with no cell borders, a rule above the headings, one under them and above each row the
/// table rules, and one below; each column aligned as the printed table aligns it. The lines
/// above and below the printed grid are notes under the table, in smaller type: they stand
/// below it and not in cells across it, so that a long note never widens a column. Table and
/// notes are one block, as wide as the widest of them and no wider than the page, so that a
/// figure centres them together; the block breaks across pages as a table does. The two lines
/// of a test's hypotheses, each in words and in symbols, are set as a grid of two columns, so
/// that the symbols stand under one another. A further table follows after a blank line.
/// Every cell is a string, so that no character of a name or a number is read as markup. The
/// file is content: `#include "table.typ"` places it, and
/// `#figure(include "table.typ", caption: [...])` numbers it. Typst 0.11 or later.
pub fn typ(table: &Table) -> String {
    let mut out = String::from(TYP_HEAD);
    table_typ(&mut out, table);
    out
}

/// A line under a table, or a run of hypothesis lines taken together.
enum TypNote {
    Line(String),
    /// The words and the symbols of each hypothesis, `H0` then `H1`.
    Hypotheses(Vec<(String, String)>),
}

/// The lines under a table as Typst sets them: each line by itself, but for consecutive lines
/// of hypotheses, which the printed form writes as words, a run of spaces and symbols, and
/// which become one grid.
fn typ_notes(lines: impl Iterator<Item = String>) -> Vec<TypNote> {
    let mut notes: Vec<TypNote> = Vec::new();
    for line in lines {
        let trimmed = line.trim();
        let pair = (trimmed.starts_with("H0") || trimmed.starts_with("H1"))
            .then(|| trimmed.split_once("  "))
            .flatten()
            .map(|(words, symbols)| (words.trim().to_string(), symbols.trim().to_string()));
        match (pair, notes.last_mut()) {
            (Some(pair), Some(TypNote::Hypotheses(pairs))) => pairs.push(pair),
            (Some(pair), _) => notes.push(TypNote::Hypotheses(vec![pair])),
            (None, _) => notes.push(TypNote::Line(trimmed.to_string())),
        }
    }
    notes
}

/// A note as a Typst expression; `rows` is the distance between the lines of a grid.
fn typ_note(note: &TypNote, rows: &str) -> String {
    match note {
        TypNote::Line(line) => typ_string(line),
        TypNote::Hypotheses(pairs) => format!(
            "grid(columns: 2, column-gutter: 2em, row-gutter: {rows}, {})",
            pairs
                .iter()
                .map(|(words, symbols)| format!("{}, {}", typ_string(words), typ_string(symbols)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn table_typ(out: &mut String, table: &Table) {
    // A table without a title (a `report`) has no comment for one.
    if !table.title.trim().is_empty() {
        out.push_str(&format!("// {}\n", table.title.replace('\n', " ")));
    }
    let notes = typ_notes(table.before.iter().chain(&table.after).cloned());
    // A result without a grid (a test with an estimate and no table of groups) is its lines
    // alone: one column between two rules, the lines a cell apart as the rows of a table are.
    if table.columns.is_empty() {
        out.push_str("#table(\n  columns: 1,\n  align: left,\n  stroke: none,\n");
        out.push_str(&format!("  table.hline(stroke: {TYP_OUTER_RULE}),\n"));
        for note in &notes {
            out.push_str(&format!("  {},\n", typ_note(note, "10pt")));
        }
        out.push_str(&format!("  table.hline(stroke: {TYP_OUTER_RULE}),\n"));
        out.push_str(")\n");
    } else if notes.is_empty() {
        out.push('#');
        out.push_str(&grid_typ(table, ""));
        out.push('\n');
    } else {
        // The table and its notes in one block: as wide as the widest of them, the page at
        // most, with the notes in from the edge as far as the text of a cell is.
        out.push_str("#layout(size => {\n  let body = ");
        out.push_str(&grid_typ(table, "  "));
        out.push_str("\n  let notes = (\n");
        for note in &notes {
            out.push_str(&format!(
                "    text(size: {TYP_NOTE_SIZE}, {}),\n",
                typ_note(note, "0.65em")
            ));
        }
        out.push_str("  )\n");
        out.push_str(
            "  let widest = calc.max(measure(body).width, ..notes.map(note => measure(note).width + 10pt))\n",
        );
        out.push_str("  block(width: calc.min(size.width, widest), {\n");
        out.push_str("    set align(left)\n    set block(spacing: 0.65em)\n    body\n");
        out.push_str("    for note in notes {\n      block(inset: (x: 5pt), note)\n    }\n");
        out.push_str("  })\n})\n");
    }
    for further in &table.more {
        out.push('\n');
        table_typ(out, further);
    }
}

/// The grid of a table as a Typst `table(...)` expression, its lines `indent` in from the
/// margin after the first.
fn grid_typ(table: &Table, indent: &str) -> String {
    let k = table.columns.len();
    let aligns: Vec<&str> = table
        .columns
        .iter()
        .map(|(_, align)| match align {
            Align::Left => "left",
            Align::Right => "right",
        })
        .collect();
    let mut out = format!(
        "table(\n{indent}  columns: {k},\n{indent}  align: ({},),\n{indent}  stroke: none,\n",
        aligns.join(", ")
    );
    let rule = |weight: &str| format!("{indent}  table.hline(stroke: {weight}),\n");
    out.push_str(&rule(TYP_OUTER_RULE));
    out.push_str(&format!(
        "{indent}  table.header({}),\n",
        table
            .columns
            .iter()
            .map(|(heading, _)| typ_string(heading))
            .collect::<Vec<_>>()
            .join(", ")
    ));
    out.push_str(&rule(TYP_INNER_RULE));
    for (r, cells) in table.rows.iter().enumerate() {
        if table.rules.contains(&r) {
            out.push_str(&rule(TYP_INNER_RULE));
        }
        let mut written: Vec<String> = cells.iter().map(|c| typ_string(c)).collect();
        written.resize(k, typ_string(""));
        out.push_str(&format!("{indent}  {},\n", written.join(", ")));
    }
    out.push_str(&rule(TYP_OUTER_RULE));
    out.push_str(&format!("{indent})"));
    out
}

/// Text as a Typst string: in quotes, the backslash and the quote escaped, a line break, a
/// carriage return and a tab as their escapes. Everything else is written as it is: a Typst
/// file is UTF-8, and inside a string nothing is markup.
pub fn typ_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

/// A plot as a Typst file: its SVG, as the `.svg` export writes it, placed as an image at its
/// own size. The drawing is inside the file, so the file stands alone. Typst 0.13 or later,
/// which reads an image from bytes.
pub fn figure_typ(svg: &str) -> String {
    format!(
        "{TYP_HEAD}#image(bytes({}), format: \"svg\")\n",
        typ_string(svg)
    )
}

// ----- Word -----

const CONTENT_TYPES: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
    "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">",
    "<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>",
    "<Default Extension=\"xml\" ContentType=\"application/xml\"/>",
    "<Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>",
    "</Types>"
);

const RELATIONSHIPS: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
    "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
    "<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/>",
    "</Relationships>"
);

/// The Word form: a zip container with the three parts a document needs, `[Content_Types].xml`,
/// `_rels/.rels` and `word/document.xml`, stored uncompressed with the timestamp of 1 January
/// 1980, so that the bytes depend on the table alone.
pub fn docx(table: &Table) -> Vec<u8> {
    let document = document_xml(table);
    zip(&[
        ("[Content_Types].xml", CONTENT_TYPES.as_bytes()),
        ("_rels/.rels", RELATIONSHIPS.as_bytes()),
        ("word/document.xml", document.as_bytes()),
    ])
}

/// The main part of the Word document: the title in bold, the lines above the grid, the table
/// with a rule above and below it, under its headings and above each row the table rules,
/// numbers to the right as the printed table has them, and the lines below the grid in small
/// type; a further table follows its own title.
pub fn document_xml(table: &Table) -> String {
    let mut x = String::from(concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
        "<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body>"
    ));
    table_xml(&mut x, table);
    x.push_str("</w:body></w:document>");
    x
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Title,
    Plain,
    Note,
}

fn table_xml(x: &mut String, table: &Table) {
    paragraph(x, &table.title, Style::Title);
    for line in &table.before {
        paragraph(x, line, Style::Plain);
    }
    // Column widths in twentieths of a point: five and a half points per character and a margin.
    let widths: Vec<usize> = table
        .columns
        .iter()
        .enumerate()
        .map(|(i, (heading, _))| {
            table
                .rows
                .iter()
                .filter_map(|row| row.get(i))
                .map(|cell| cell.chars().count())
                .chain(std::iter::once(heading.chars().count()))
                .max()
                .unwrap_or(0)
                * 110
                + 220
        })
        .collect();
    // A result without a grid is its lines alone, as paragraphs: a table whose row has no
    // cell is not a document Word opens.
    if table.columns.is_empty() {
        for line in &table.after {
            paragraph(x, line, Style::Plain);
        }
        for further in &table.more {
            paragraph(x, "", Style::Plain);
            table_xml(x, further);
        }
        return;
    }
    x.push_str(concat!(
        "<w:tbl><w:tblPr><w:tblW w:w=\"0\" w:type=\"auto\"/>",
        "<w:tblBorders>",
        "<w:top w:val=\"single\" w:sz=\"12\" w:space=\"0\" w:color=\"000000\"/>",
        "<w:bottom w:val=\"single\" w:sz=\"12\" w:space=\"0\" w:color=\"000000\"/>",
        "</w:tblBorders>",
        "<w:tblCellMar><w:left w:w=\"80\" w:type=\"dxa\"/><w:right w:w=\"80\" w:type=\"dxa\"/></w:tblCellMar>",
        "</w:tblPr><w:tblGrid>"
    ));
    for width in &widths {
        x.push_str(&format!("<w:gridCol w:w=\"{width}\"/>"));
    }
    x.push_str("</w:tblGrid><w:tr><w:trPr><w:tblHeader/></w:trPr>");
    for (i, (heading, align)) in table.columns.iter().enumerate() {
        cell(x, heading, *align, widths[i], true, false);
    }
    x.push_str("</w:tr>");
    for (r, row) in table.rows.iter().enumerate() {
        let rule_above = table.rules.contains(&r);
        x.push_str("<w:tr>");
        for (i, (_, align)) in table.columns.iter().enumerate() {
            cell(
                x,
                row.get(i).map_or("", String::as_str),
                *align,
                widths[i],
                false,
                rule_above,
            );
        }
        x.push_str("</w:tr>");
    }
    x.push_str("</w:tbl>");
    for line in &table.after {
        paragraph(x, line, Style::Note);
    }
    for further in &table.more {
        paragraph(x, "", Style::Plain);
        table_xml(x, further);
    }
}

fn cell(x: &mut String, text: &str, align: Align, width: usize, heading: bool, rule_above: bool) {
    x.push_str(&format!(
        "<w:tc><w:tcPr><w:tcW w:w=\"{width}\" w:type=\"dxa\"/>"
    ));
    if heading {
        x.push_str("<w:tcBorders><w:bottom w:val=\"single\" w:sz=\"6\" w:space=\"0\" w:color=\"000000\"/></w:tcBorders>");
    } else if rule_above {
        x.push_str("<w:tcBorders><w:top w:val=\"single\" w:sz=\"6\" w:space=\"0\" w:color=\"000000\"/></w:tcBorders>");
    }
    x.push_str("</w:tcPr><w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"0\"/>");
    if align == Align::Right {
        x.push_str("<w:jc w:val=\"right\"/>");
    }
    x.push_str("</w:pPr>");
    run(x, text, heading, false);
    x.push_str("</w:p></w:tc>");
}

fn paragraph(x: &mut String, text: &str, style: Style) {
    x.push_str("<w:p>");
    if style == Style::Title {
        x.push_str("<w:pPr><w:keepNext/></w:pPr>");
    }
    run(x, text, style == Style::Title, style == Style::Note);
    x.push_str("</w:p>");
}

fn run(x: &mut String, text: &str, bold: bool, small: bool) {
    if text.is_empty() {
        return;
    }
    x.push_str("<w:r>");
    if bold || small {
        x.push_str("<w:rPr>");
        if bold {
            x.push_str("<w:b/>");
        }
        if small {
            x.push_str("<w:sz w:val=\"18\"/>");
        }
        x.push_str("</w:rPr>");
    }
    x.push_str(&format!(
        "<w:t xml:space=\"preserve\">{}</w:t></w:r>",
        escape_xml(text)
    ));
}

/// Text as XML character data: the five characters with a meaning replaced by their references.
pub fn escape_xml(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
    out
}

// ----- the zip container -----

/// The DOS date of 1 January 1980, the earliest a zip entry can carry; the time is midnight.
const FIXED_DATE: u16 = 0x0021;

/// A zip archive of the entries in the order given, each stored without compression with the
/// fixed timestamp, no extra fields and no comment: local headers with the data, the central
/// directory, and the end record.
pub fn zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    for (name, data) in entries {
        let offset = out.len() as u32;
        let crc = crc32(data);
        let size = data.len() as u32;
        let name_len = name.len() as u16;
        // The local file header.
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed: 2.0
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&0u16.to_le_bytes()); // method: stored
        out.extend_from_slice(&0u16.to_le_bytes()); // time
        out.extend_from_slice(&FIXED_DATE.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&name_len.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra field length
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);
        // The central directory entry.
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central.extend_from_slice(&0u16.to_le_bytes()); // flags
        central.extend_from_slice(&0u16.to_le_bytes()); // method
        central.extend_from_slice(&0u16.to_le_bytes()); // time
        central.extend_from_slice(&FIXED_DATE.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&name_len.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra field length
        central.extend_from_slice(&0u16.to_le_bytes()); // comment length
        central.extend_from_slice(&0u16.to_le_bytes()); // disk number
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attributes
        central.extend_from_slice(&0u32.to_le_bytes()); // external attributes
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let directory_offset = out.len() as u32;
    let directory_size = central.len() as u32;
    let count = entries.len() as u16;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // this disk
    out.extend_from_slice(&0u16.to_le_bytes()); // the disk of the directory
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&directory_size.to_le_bytes());
    out.extend_from_slice(&directory_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // comment length
    out
}

/// The CRC-32 of the zip format (the polynomial of IEEE 802.3, reflected, as every zip reader
/// checks it), computed bit by bit.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}
