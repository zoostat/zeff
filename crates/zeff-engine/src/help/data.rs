//! A help page as data (open decision #388; release 0.11.0, step 38): the parts of each kind
//! of page `zeff help` prints, for an interface that sets the page itself.
//!
//! What an answer holds is one record, on a line:
//!
//! ```text
//! {"type": "help", "format": 1, "name": <what was asked>, "kind": <the kind of page>,
//!  "page": {<the parts of a page of that kind>}, "notes": [{"about", "text"}],
//!  "text": <the page as the command line prints it>}
//! ```
//!
//! The kinds and their parts are written at [`super::Found`]. The parts are the page: put
//! together they give its text, to the letter, and `tests/help_data.rs` does so for every page
//! of the engine from this record alone. A member is never taken out and never given another
//! meaning within a format; a new one may join it, and a reader passes over what it does not
//! know.

use crate::methods::list;
use zeff_diagnostics::json_string;
use zeff_registry::render::{REST_APART, argument_rows, mistake_parts, usage_text};
use zeff_registry::{Block, Example, Registered, RegisteredDataset, Registry};

/// The number of the format: it changes when a reader of the one before would misread this.
pub const FORMAT: u32 = 1;

/// Text, or `null`.
fn text_or_null(text: Option<&str>) -> String {
    text.map_or_else(|| "null".to_string(), json_string)
}

/// A list of what is JSON already.
fn array(items: impl IntoIterator<Item = String>) -> String {
    format!("[{}]", items.into_iter().collect::<Vec<_>>().join(", "))
}

/// The blocks of a part, in order: `{"kind": "paragraph", "text"}`, `{"kind": "heading",
/// "text"}`, `{"kind": "list", "items"}` and `{"kind": "table", "head", "rows"}`.
fn blocks(blocks: &[Block]) -> String {
    array(blocks.iter().map(|block| match block {
        Block::Paragraph(text) => {
            // The words of a paragraph, wherever the page's file breaks its lines.
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            format!(
                "{{\"kind\": \"paragraph\", \"text\": {}}}",
                json_string(&text)
            )
        }
        Block::Heading(text) => {
            format!("{{\"kind\": \"heading\", \"text\": {}}}", json_string(text))
        }
        Block::Bullets(items) => {
            format!("{{\"kind\": \"list\", \"items\": [{}]}}", list(items))
        }
        Block::Table(rows) => format!(
            "{{\"kind\": \"table\", \"head\": [\"Zeff\", \"R\", \"Stata\"], \"rows\": {}}}",
            array(rows.iter().map(|row| format!("[{}]", list(row))))
        ),
    }))
}

/// An example: its caption or `null`, its statements and what the engine printed.
pub(super) fn example(example: &Example) -> String {
    format!(
        "{{\"caption\": {}, \"code\": [{}], \"output\": [{}]}}",
        text_or_null(example.caption.as_deref()),
        list(&example.code),
        list(&example.output)
    )
}

/// The page of a function: `kind` is `function`.
///
/// - `name`; `on`, what it is called on where two functions share the name (`of a frame`),
///   else `null`; `summary`.
/// - `package`, `tier`, `since` (the release), `status`, `class` (of its accuracy).
/// - `waiting`: `null` for a whole page. In a browser whose help file has not arrived, the
///   sentence that says so, and the parts the engine has not yet are empty.
/// - `in_brief`, `description`, `value`, `missing_values`, `details`, `related`: blocks.
/// - `usage`; `arguments`, each with `name`, `option` (written `name:` in a call), `type`,
///   `default` or `null`, `shared` with other functions, and `text`. Any number of further
///   arguments have the name `...`.
/// - `methods`: for a function that gives a result, the methods of the result by group, else
///   `null`.
/// - `messages`: each with its `code`, or `null` for a note, and `when` it is said.
/// - `mistake`: the common mistake, `before`, `example` and `after`, or `null`.
/// - `coming_from`: `equivalent`, the names in R and Stata, or `null`, and `blocks`, the table
///   among them; `null` for a page without the part.
/// - `accuracy`: `class`, `reference` and `last_run`, each of the two or `null`.
/// - `references`, `see_also`, `examples`.
pub(super) fn function(registry: &Registry, f: &Registered, on: Option<&str>) -> String {
    let empty = zeff_registry::HelpDoc::default();
    let whole = f.whole();
    let doc = whole.unwrap_or(&empty);
    let arguments = array(argument_rows(&f.spec, whole.unwrap_or(&f.doc)).iter().map(
        |argument| {
            format!(
                "{{\"name\": {}, \"option\": {}, \"type\": {}, \"default\": {}, \"shared\": {}, \"text\": {}}}",
                json_string(&argument.name),
                argument.option,
                json_string(&argument.ty),
                text_or_null(argument.default.as_deref()),
                argument.shared,
                json_string(&argument.meaning)
            )
        },
    ));
    let methods = match whole.and_then(|_| registry.result_methods(f.spec.returns)) {
        Some(groups) => array(groups.iter().map(|(group, names)| {
            format!(
                "{{\"group\": {}, \"names\": [{}]}}",
                json_string(group),
                list(names)
            )
        })),
        None => "null".to_string(),
    };
    let messages = array(
        f.spec
            .diagnostics
            .iter()
            .filter(|_| whole.is_some())
            .map(|said| {
                format!(
                    "{{\"code\": {}, \"when\": {}}}",
                    text_or_null(Some(said.code).filter(|code| !code.is_empty())),
                    json_string(said.when)
                )
            }),
    );
    let mistake = if doc.mistake.is_empty() && doc.mistake_example.is_none() {
        "null".to_string()
    } else {
        let (before, after) = mistake_parts(doc);
        format!(
            "{{\"before\": {}, \"example\": {}, \"after\": {}}}",
            blocks(before),
            doc.mistake_example
                .as_ref()
                .map_or("null".to_string(), example),
            blocks(after)
        )
    };
    let coming_from = if doc.coming_from.is_empty() {
        "null".to_string()
    } else {
        let equivalent = f.row.equivalent.trim().trim_end_matches('.');
        format!(
            "{{\"equivalent\": {}, \"blocks\": {}}}",
            text_or_null(Some(equivalent).filter(|text| !text.is_empty())),
            blocks(&doc.coming_from)
        )
    };
    let record = f.spec.accuracy.as_ref();
    format!(
        "{{\"name\": {}, \"on\": {}, \"summary\": {}, \"package\": {}, \"tier\": {}, \"since\": {}, \"status\": {}, \"class\": {}, \"waiting\": {}, \"in_brief\": {}, \"usage\": {}, \"description\": {}, \"arguments\": {arguments}, \"value\": {}, \"methods\": {methods}, \"missing_values\": {}, \"details\": {}, \"messages\": {messages}, \"mistake\": {mistake}, \"coming_from\": {coming_from}, \"related\": {}, \"accuracy\": {{\"class\": {}, \"reference\": {}, \"last_run\": {}}}, \"references\": [{}], \"see_also\": [{}], \"examples\": {}}}",
        json_string(f.spec.name),
        text_or_null(on),
        json_string(&f.doc.summary),
        json_string(&f.row.package),
        f.row.tier,
        json_string(&f.row.release),
        json_string(zeff_registry::render::status(&f.row)),
        json_string(&f.row.accuracy_words()),
        text_or_null(whole.is_none().then_some(REST_APART)),
        blocks(&doc.in_brief),
        json_string(&usage_text(&f.spec, &f.row)),
        blocks(&doc.description),
        blocks(&doc.value),
        blocks(&doc.missing_values),
        blocks(&doc.details),
        blocks(&doc.related),
        json_string(&f.row.accuracy_words()),
        text_or_null(record.map(|r| r.reference.trim_end_matches('.'))),
        text_or_null(
            record
                .and_then(|r| r.last_run.as_deref())
                .map(|run| run.trim_end_matches('.'))
        ),
        list(&doc.references),
        list(&doc.see_also),
        array(doc.examples.iter().map(example)),
    )
}

/// The functions of one name, for a name that two have: `kind` is `functions`. `name`, and
/// `functions`, each with `on`, `summary`, `usage`, `package` and `ask`, the words that ask
/// for its page.
pub(super) fn functions(name: &str, found: &[&Registered]) -> String {
    format!(
        "{{\"name\": {}, \"functions\": {}}}",
        json_string(name),
        array(found.iter().map(|f| {
            let on = super::called_on(&f.spec);
            format!(
                "{{\"on\": {}, \"summary\": {}, \"usage\": {}, \"package\": {}, \"ask\": {}}}",
                json_string(on),
                json_string(&f.doc.summary),
                json_string(&usage_text(&f.spec, &f.row)),
                json_string(f.spec.package),
                json_string(&format!("{name} {on}"))
            )
        }))
    )
}

/// The page of a dataset: `kind` is `dataset`. `name`, `summary`, `source_kind` (`synthetic`
/// or `public`), `rows`, `columns`, `panel` (`unit` and `time`, or `null`), `licence`;
/// `description`, `source`, `generation` and `licence_and_citation` as blocks; `format`, each
/// variable with its `name`, `type`, `label`, `unit`, `values` and the count `missing`;
/// `references`, `see_also` and `examples`.
pub(super) fn dataset(dataset: &RegisteredDataset) -> String {
    let (spec, doc) = (&dataset.spec, &dataset.doc);
    let panel = match &spec.panel {
        Some((unit, time)) => format!(
            "{{\"unit\": {}, \"time\": {}}}",
            json_string(unit),
            json_string(time)
        ),
        None => "null".to_string(),
    };
    let format = array(spec.format.iter().map(|variable| {
        format!(
            "{{\"name\": {}, \"type\": {}, \"label\": {}, \"unit\": {}, \"values\": {}, \"missing\": {}}}",
            json_string(&variable.name),
            json_string(&variable.ty),
            json_string(&variable.label),
            json_string(&variable.unit),
            json_string(&variable.values),
            variable.missing
        )
    }));
    format!(
        "{{\"name\": {}, \"summary\": {}, \"source_kind\": {}, \"rows\": {}, \"columns\": {}, \"panel\": {panel}, \"licence\": {}, \"description\": {}, \"format\": {format}, \"source\": {}, \"generation\": {}, \"licence_and_citation\": {}, \"references\": [{}], \"see_also\": [{}], \"examples\": {}}}",
        json_string(spec.name),
        json_string(&doc.summary),
        json_string(spec.kind),
        spec.rows,
        spec.columns,
        json_string(spec.licence),
        blocks(&doc.description),
        blocks(&doc.source),
        blocks(&doc.generation),
        blocks(&doc.licence),
        list(&doc.references),
        list(&doc.see_also),
        array(doc.examples.iter().map(example)),
    )
}

/// The functions of a package: `kind` is `package`. `name`, `tier`, `planned` (how many of 1.0
/// it is to have), and `functions`, each with its `name`, `on` where two functions share the
/// name, else `null`, and `summary`.
pub(super) fn package(registry: &Registry, listed: &super::PackageList<'_>) -> String {
    format!(
        "{{\"name\": {}, \"tier\": {}, \"planned\": {}, \"functions\": {}}}",
        json_string(listed.name),
        listed.tier,
        listed.planned,
        array(listed.functions.iter().map(|f| {
            let shared = registry.named(f.spec.name).len() > 1;
            format!(
                "{{\"name\": {}, \"on\": {}, \"summary\": {}}}",
                json_string(f.spec.name),
                text_or_null(shared.then(|| super::called_on(&f.spec))),
                json_string(&f.doc.summary)
            )
        }))
    )
}

/// The functions of the project that have the name: `kind` is `project`. `functions`, each
/// with its `name`, `module` or `null`, `file`, `summary`, `usage`, `description` (its
/// paragraphs, a line break where the file has one), `arguments` with `name`, `type`,
/// `given` (`required`, `optional` or `default`) and `text` (`null` where nothing is written
/// of it), `value` with `type` and `text`, `details`, `references`, `see_also` and `examples`.
pub(super) fn project(functions: &[super::OwnPage]) -> String {
    let pages = array(functions.iter().map(|page| {
        let arguments = array(page.arguments.iter().map(|argument| {
            format!(
                "{{\"name\": {}, \"type\": {}, \"given\": {}, \"text\": {}}}",
                json_string(&argument.name),
                json_string(&argument.ty),
                json_string(argument.given),
                text_or_null(argument.text.as_deref())
            )
        }));
        format!(
            "{{\"name\": {}, \"module\": {}, \"file\": {}, \"summary\": {}, \"usage\": {}, \"description\": [{}], \"arguments\": {arguments}, \"value\": {{\"type\": {}, \"text\": {}}}, \"details\": [{}], \"references\": [{}], \"see_also\": [{}], \"examples\": {}}}",
            json_string(&page.name),
            text_or_null(page.module.as_deref()),
            json_string(&page.file),
            json_string(&page.summary),
            json_string(&page.usage()),
            list(&page.description),
            json_string(&page.returns),
            text_or_null(Some(page.value.as_str()).filter(|text| !text.is_empty())),
            list(&page.details),
            list(&page.references),
            list(&page.see_also),
            array(page.examples.iter().map(example)),
        )
    }));
    format!("{{\"functions\": {pages}}}")
}
