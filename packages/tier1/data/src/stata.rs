//! Stata files in `save` (Language Reference, section 6.1, "Saving"; release 0.11.0, step 22;
//! zeff_open_decisions.md, #411).
//!
//! The kernel writes the file (`zeff_columns::dta_write`). This module says in the engine's
//! words what a Stata file cannot hold, and what it holds otherwise than the frame, and keeps
//! the tables the reference checks write.

use zeff_columns::dta_write::{self, Departures, MAX_LABEL, MAX_VALUE_LABEL, Refusal};
use zeff_columns::{
    Column, Frequency, MetadataKey, Table, format_json_strings, format_value_labels,
};
use zeff_diagnostics::count;

/// The bytes of a table as a `.dta` file of the version, as `save` writes one, the same on
/// every machine.
pub fn dta_bytes(table: &Table, version: u16) -> Result<Vec<u8>, String> {
    dta_write::write(table, version).map_err(|refusal| format!("{refusal:?}"))
}

/// A refusal in words: the message, the label under the call, and the help.
pub fn refusal_words(refusal: &Refusal, version: u16) -> (String, String, String) {
    match refusal {
        Refusal::Kind { column, kind } => (
            format!("`{column}` is a column of {kind} that a Stata file cannot hold"),
            "a frame with a column Stata has no type for".to_owned(),
            match kind.as_str() {
                "Period by week" => format!(
                    "Stata counts 52 weeks in every year, and these are ISO weeks of seven days, so no week would be the same. `drop({column})` before saving, or save as `.parquet` or `.arrow`, which keep every type"
                ),
                "Period by fiscal year" => format!(
                    "Stata has no format for a fiscal year. `drop({column})` before saving, or save as `.parquet` or `.arrow`, which keep every type"
                ),
                _ => format!(
                    "`drop({column})` before saving, or save as `.parquet` or `.arrow`, which keep every type"
                ),
            },
        ),
        Refusal::Columns { n, max } => (
            format!(
                "the frame has {} variables and a Stata file of version {version} holds {}",
                count(*n as u64),
                count(*max as u64)
            ),
            "too many variables for this version".to_owned(),
            if version == 119 {
                "`select` the variables wanted first, or save as `.parquet`, which R, Python and Stata read".to_owned()
            } else {
                "save with `version: 119`, which holds 120,000 variables, or `select` the variables wanted first".to_owned()
            },
        ),
        Refusal::Rows { n, max } => (
            format!(
                "the frame has {} rows and a Stata file of version {version} counts {}",
                count(*n as u64),
                count(*max as u64)
            ),
            "too many rows for this version".to_owned(),
            "save with `version: 118`, the default, which counts more, or save as `.parquet`".to_owned(),
        ),
        Refusal::Text {
            column,
            row,
            length,
            max,
        } => (
            format!(
                "row {} of `{column}` holds a text of {} characters, more than the {max} a Stata file of version {version} holds",
                count(*row as u64),
                count(*length as u64)
            ),
            "a text too long for this version".to_owned(),
            "save with `version: 118`, the default, which holds text of any length, or shorten the text with `substr`".to_owned(),
        ),
        Refusal::Nul { column, row } => (
            format!(
                "row {} of `{column}` holds a text with a NUL character, where a Stata text ends",
                count(*row as u64)
            ),
            "a text Stata would cut short".to_owned(),
            "take the character out of the text first, or save as `.parquet` or `.arrow`, which keep the text as it is".to_owned(),
        ),
        Refusal::Character {
            column,
            row,
            character,
        } => (
            match row {
                Some(row) => format!(
                    "row {} of `{column}` holds `{character}`, which a Stata file of version {version} cannot hold",
                    count(*row as u64)
                ),
                None => format!(
                    "a label of `{column}` holds `{character}`, which a Stata file of version {version} cannot hold"
                ),
            },
            "a character outside Windows-1252".to_owned(),
            "the versions before 118 hold text in Windows-1252, the characters of western Europe. Save with `version: 118`, the default, which holds every character".to_owned(),
        ),
        Refusal::ValueLabel { column, length } => (
            format!(
                "a label of a value of `{column}` is a text of {} bytes, more than the {} a value label of Stata holds",
                count(*length as u64),
                count(MAX_VALUE_LABEL as u64)
            ),
            "a label too long for Stata".to_owned(),
            "save as `.parquet` or `.arrow`, which hold a label of any length".to_owned(),
        ),
    }
}

/// Names in backticks, joined as a list is said: `a`, `a` and `b`, `a`, `b` and `c`.
fn names_said<S: AsRef<str>>(names: &[S]) -> String {
    let quoted: Vec<String> = names.iter().map(|n| format!("`{}`", n.as_ref())).collect();
    match quoted.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    }
}

/// How many values, said: `1 value`, `3 values`.
fn values(n: usize, one: &str, many: &str) -> String {
    match n {
        1 => format!("1 {one}"),
        n => format!("{} {many}", count(n as u64)),
    }
}

/// The sentences that follow "saved …" for a Stata file: each thing it holds otherwise than
/// the frame, then what it does not keep.
pub fn departures_said(departures: &Departures) -> Vec<String> {
    let mut out = Vec::new();
    let total = |list: &[(String, usize)]| list.iter().map(|(_, n)| n).sum::<usize>();
    let columns =
        |list: &[(String, usize)]| names_said(&list.iter().map(|(n, _)| n).collect::<Vec<_>>());
    let be = |n: usize| if n == 1 { "is" } else { "are" };
    match departures.renamed.as_slice() {
        [] => {}
        [(from, to)] => out.push(format!(
            "the name `{from}` is written as `{to}`, which Stata can hold"
        )),
        renamed => {
            let each: Vec<String> = renamed
                .iter()
                .map(|(from, to)| format!("`{from}` as `{to}`"))
                .collect();
            let (last, rest) = each.split_last().expect("two names or more");
            out.push(format!(
                "{} names are written as Stata can hold them: {} and {last}",
                count(renamed.len() as u64),
                rest.join(", ")
            ));
        }
    }
    if !departures.datetimes.is_empty() {
        out.push(format!(
            "Stata keeps no time zone, so {} {} written as clock times in UTC",
            names_said(&departures.datetimes),
            be(departures.datetimes.len())
        ));
    }
    if !departures.rounded.is_empty() {
        let n = total(&departures.rounded);
        out.push(format!(
            "{} in {} {} rounded to the millisecond, the finest a time of Stata holds",
            values(n, "time", "times"),
            columns(&departures.rounded),
            be(n)
        ));
    }
    if !departures.not_held.is_empty() {
        let n = total(&departures.not_held);
        out.push(format!(
            "{} in {} {} infinite or beyond the largest number Stata holds, and {} written as missing",
            values(n, "value", "values"),
            columns(&departures.not_held),
            be(n),
            be(n)
        ));
    }
    if !departures.inexact.is_empty() {
        let n = total(&departures.inexact);
        out.push(format!(
            "{} in {} {} beyond 2^53 in size, which Stata holds only to the nearest number it can",
            values(n, "whole number", "whole numbers"),
            columns(&departures.inexact),
            be(n)
        ));
    }
    if !departures.missing_text.is_empty() {
        let n = total(&departures.missing_text);
        out.push(format!(
            "{} in {} {} written as empty text, as a text of Stata has no missing value",
            values(n, "missing text", "missing texts"),
            columns(&departures.missing_text),
            be(n)
        ));
    }
    if !departures.out_of_calendar.is_empty() {
        let n = total(&departures.out_of_calendar);
        out.push(format!(
            "{} in {} {} outside the years 100 to 9999, which the calendar of Stata covers, and {} written as the count of days or milliseconds {}",
            values(n, "day", "days"),
            columns(&departures.out_of_calendar),
            if n == 1 { "lies" } else { "lie" },
            be(n),
            if n == 1 { "it is" } else { "they are" }
        ));
    }
    if !departures.labels_cut.is_empty() {
        out.push(format!(
            "the {} of {} {} cut to the {MAX_LABEL} characters a label of Stata holds",
            if departures.labels_cut.len() == 1 {
                "label"
            } else {
                "labels"
            },
            names_said(&departures.labels_cut),
            be(departures.labels_cut.len())
        ));
    }
    if !departures.value_labels_dropped.is_empty() {
        out.push(format!(
            "Stata labels whole numbers alone, so the value labels of {} that are of anything else are not written",
            names_said(&departures.value_labels_dropped)
        ));
    }
    if !departures.category_settings.is_empty() {
        out.push(format!(
            "a Stata file keeps the levels of a category as value labels, and not that {} {} ordered or {} contrasts",
            names_said(&departures.category_settings),
            be(departures.category_settings.len()),
            if departures.category_settings.len() == 1 { "has" } else { "have" }
        ));
    }
    if !departures.missing_codes.is_empty() {
        out.push(format!(
            "the missing values of {} are written as `.`, without the codes they were read with",
            names_said(&departures.missing_codes)
        ));
    }
    if departures.panel {
        out.push(
            "the panel declaration is not written, and `.parquet` or `.arrow` keep it".to_owned(),
        );
    }
    out
}

/// The table of what a Stata file holds otherwise than the frame, for the reference checks:
/// whole numbers on both sides of each storage type and of 2^53, the largest double Stata
/// holds and the first it does not, text of the longest fixed width and beyond it, days and
/// times on both sides of Stata's calendar and of 1960, times to the microsecond, a category
/// with a level no row has, periods, names Stata cannot hold, a label too long, value labels
/// of whole numbers and of a missing value, and display formats carried and not.
/// `tests/reference/exports/edges.dta` is this table as `save` writes it.
pub fn edges() -> Table {
    let whole = |values: [Option<i64>; 8]| Column::ints(values);
    let (real, _) = Column::floats([
        Some(8.988_465_674_311_579e307),
        Some(f64::from_bits(0x7FE0_0000_0000_0000)),
        Some(f64::INFINITY),
        Some(f64::NEG_INFINITY),
        Some(-1.797_693_134_862_315_7e308),
        Some(5e-324),
        Some(-0.0),
        None,
    ]);
    let (size, _) = Column::floats([
        Some(1.5),
        Some(2.5),
        None,
        Some(0.1),
        Some(1e10),
        Some(-3.0),
        Some(0.0),
        Some(7.0),
    ]);
    let rated = whole([
        Some(1),
        Some(2),
        Some(3),
        None,
        Some(1),
        Some(2),
        Some(3),
        Some(1),
    ])
    .with_entry(
        MetadataKey::ValueLabels,
        format_value_labels(&[
            ("3", "high"),
            ("1", "low"),
            ("2", "mid"),
            (".a", "refused"),
            ("x", "not a code"),
        ]),
    )
    .with_entry(
        MetadataKey::Label,
        format!(
            "{}é",
            "A label of eighty-one characters, of which Stata holds eighty. "
                .repeat(2)
                .chars()
                .take(80)
                .collect::<String>()
        ),
    )
    .with_entry(MetadataKey::MissingCodes, format_json_strings(&[".a"]));
    let group = Column::categories(
        vec!["north".to_owned(), "south".to_owned(), "nowhere".to_owned()],
        [
            Some(0),
            Some(1),
            Some(0),
            Some(1),
            None,
            Some(0),
            Some(1),
            Some(0),
        ],
    )
    .expect("a category with valid codes")
    .with_ordered(true)
    .with_entry(MetadataKey::Label, "Region, with \"quotes\" and é");
    Table::new(vec![
        (
            "whole_byte".to_owned(),
            whole([
                Some(-127),
                Some(100),
                Some(0),
                None,
                Some(1),
                Some(2),
                Some(3),
                Some(4),
            ])
            .with_entry(MetadataKey::Format, "%9s"),
        ),
        (
            "whole_int".to_owned(),
            whole([
                Some(-128),
                Some(101),
                Some(32_740),
                Some(-32_767),
                None,
                Some(0),
                Some(0),
                Some(0),
            ])
            .with_entry(MetadataKey::Format, "%5.0f"),
        ),
        (
            "whole_long".to_owned(),
            whole([
                Some(32_741),
                Some(-32_768),
                Some(2_147_483_620),
                Some(-2_147_483_647),
                None,
                Some(0),
                Some(0),
                Some(0),
            ]),
        ),
        (
            "whole_big".to_owned(),
            whole([
                Some(2_147_483_621),
                Some(-2_147_483_648),
                Some(1 << 53),
                Some((1 << 53) + 1),
                Some(i64::MAX),
                Some(i64::MIN),
                None,
                Some(0),
            ]),
        ),
        (
            "real".to_owned(),
            real.with_entry(MetadataKey::Format, "%12.3f"),
        ),
        (
            "text".to_owned(),
            Column::strs([
                Some(String::new()),
                None,
                Some("a".to_owned()),
                Some("x".repeat(2_045)),
                Some("tab\there".to_owned()),
                Some("naïve café".to_owned()),
                Some("😀 and λ".to_owned()),
                Some(" padded ".to_owned()),
            ])
            .with_entry(MetadataKey::Format, "%-20s"),
        ),
        (
            "long_text".to_owned(),
            Column::strs([
                Some("y".repeat(2_046)),
                Some(String::new()),
                None,
                Some("short".to_owned()),
                Some("é".repeat(2_500)),
                Some("two\nlines".to_owned()),
                Some("😀".to_owned()),
                Some("last ".to_owned()),
            ]),
        ),
        (
            "day".to_owned(),
            Column::dates([
                Some(-3_653),
                Some(-3_654),
                Some(-683_003),
                Some(-683_004),
                Some(2_932_896),
                Some(2_932_897),
                None,
                Some(0),
            ])
            .with_entry(MetadataKey::Format, "%tdDD/NN/CCYY"),
        ),
        (
            "at".to_owned(),
            Column::datetimes([
                Some(0),
                Some(1),
                Some(1_500),
                Some(-1_500),
                Some(-315_619_200_000_000),
                Some(1_700_000_000_123_456),
                None,
                Some(253_402_300_799_999_000),
            ]),
        ),
        ("group".to_owned(), group),
        (
            "year".to_owned(),
            Column::periods(
                Frequency::Year,
                [
                    Some(49),
                    Some(-10),
                    None,
                    Some(0),
                    Some(1),
                    Some(2),
                    Some(3),
                    Some(4),
                ],
            ),
        ),
        (
            "quarter".to_owned(),
            Column::periods(
                Frequency::Quarter,
                [
                    Some(199),
                    Some(-40),
                    Some(-41),
                    None,
                    Some(0),
                    Some(1),
                    Some(2),
                    Some(3),
                ],
            ),
        ),
        (
            "month".to_owned(),
            Column::periods(
                Frequency::Month,
                [
                    Some(590),
                    Some(-120),
                    Some(-121),
                    Some(0),
                    None,
                    Some(1),
                    Some(2),
                    Some(3),
                ],
            ),
        ),
        (
            "daily".to_owned(),
            Column::periods(
                Frequency::Day,
                [
                    Some(19_723),
                    Some(-3_653),
                    Some(0),
                    Some(1),
                    Some(2),
                    None,
                    Some(3),
                    Some(4),
                ],
            ),
        ),
        (
            "gross sales (total)".to_owned(),
            whole([
                Some(1),
                Some(2),
                Some(3),
                Some(4),
                Some(5),
                Some(6),
                Some(7),
                Some(8),
            ]),
        ),
        (
            "2019".to_owned(),
            whole([
                Some(8),
                Some(7),
                Some(6),
                Some(5),
                Some(4),
                Some(3),
                Some(2),
                Some(1),
            ]),
        ),
        (
            "if".to_owned(),
            Column::bools([
                Some(true),
                Some(false),
                None,
                Some(true),
                Some(false),
                Some(true),
                None,
                Some(false),
            ]),
        ),
        (
            "größe".to_owned(),
            size.with_entry(
                MetadataKey::ValueLabels,
                format_value_labels(&[("1.5", "one and a half")]),
            ),
        ),
        ("rated".to_owned(), rated),
    ])
    .expect("the table of edge cases builds")
}

/// The table of edge cases a version before 118 holds: text in Windows-1252, and before
/// version 117 no text of more than 244 characters.
pub fn edges_before_118(version: u16) -> Table {
    let edges = edges();
    let kept: Vec<usize> = edges
        .columns()
        .enumerate()
        .filter(|(_, (name, _))| !matches!(name.as_str(), "text" | "long_text"))
        .map(|(at, _)| at)
        .collect();
    let longest = if version >= 117 { 2_045 } else { 244 };
    let table = edges
        .select(&kept)
        .with_column(
            "text",
            Column::strs([
                Some(String::new()),
                None,
                Some("a".to_owned()),
                Some("x".repeat(longest)),
                Some("tab\there".to_owned()),
                Some("naïve café".to_owned()),
                Some("€ and Ÿ, “quoted”".to_owned()),
                Some(" padded ".to_owned()),
            ]),
        )
        .expect("the table of edge cases builds");
    if version < 117 {
        return table;
    }
    table
        .with_column(
            "long_text",
            Column::strs([
                Some("y".repeat(2_046)),
                Some(String::new()),
                None,
                Some("short".to_owned()),
                Some("é".repeat(2_500)),
                Some("two\nlines".to_owned()),
                Some("€".to_owned()),
                Some("last ".to_owned()),
            ]),
        )
        .expect("the table of edge cases builds")
}

/// The table of edge cases without its long text, which R's `haven` 2.5.5 cannot read from a
/// file of version 119: it splits the reference to a long text as version 118 does, two bytes
/// and six, where Stata's description of version 119 has three and five.
fn edges_without_long_text() -> Table {
    let edges = edges();
    let kept: Vec<usize> = edges
        .columns()
        .enumerate()
        .filter(|(_, (name, _))| name.as_str() != "long_text")
        .map(|(at, _)| at)
        .collect();
    edges.select(&kept)
}

/// The name of the kept file of long text in version 119, which the structural check of
/// `tests/reference/exports.py` reads by Stata's description of the format, and `haven` does
/// not.
pub const LONG_TEXT_119: &str = "long_text_119.dta";

/// Long text in two columns with a number between them, for the file of version 119.
pub fn long_text_119() -> Table {
    let edges = edges();
    let column = |name: &str| {
        edges
            .column(name)
            .expect("a column of the edge cases")
            .clone()
    };
    Table::new(vec![
        ("first".to_owned(), column("long_text")),
        ("id".to_owned(), column("whole_long")),
        (
            "second".to_owned(),
            Column::strs(
                (0..8).map(|row| (row % 3 != 1).then(|| format!("{row}{}", "z".repeat(2_050)))),
            ),
        ),
    ])
    .expect("the table of long text builds")
}

/// The tables the reference checks write, each with its file's name and its version:
/// `tests/reference/exports/<name>` is the table as `save` writes it, which R's `haven` reads
/// in `tests/reference/r/dta_save.R`.
pub fn reference_files() -> Vec<(&'static str, Table, u16)> {
    let sample = crate::save::sample();
    let empty = Table::new(vec![
        ("id".to_owned(), Column::ints([])),
        ("name".to_owned(), Column::strs::<&str>([])),
    ])
    .expect("the empty table builds");
    let described = crate::arrow::sample();
    let held: Vec<usize> = described
        .columns()
        .enumerate()
        .filter(|(_, (_, c))| !matches!(c.ty(), zeff_columns::ColumnType::Opaque(_)))
        .map(|(at, _)| at)
        .collect();
    let described = described.select(&held);
    vec![
        ("sample.dta", sample.clone(), 118),
        ("sample_113.dta", sample.clone(), 113),
        ("sample_114.dta", sample.clone(), 114),
        ("sample_115.dta", sample.clone(), 115),
        ("sample_117.dta", sample.clone(), 117),
        ("sample_119.dta", sample, 119),
        ("edges.dta", edges(), 118),
        ("edges_117.dta", edges_before_118(117), 117),
        ("edges_119.dta", edges_without_long_text(), 119),
        ("edges_114.dta", edges_before_118(114), 114),
        ("edges_113.dta", edges_before_118(113), 113),
        ("empty.dta", empty, 118),
        ("described.dta", described, 118),
    ]
}
