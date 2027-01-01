//! SPSS files in `save` (Language Reference, section 6.1, "Saving"; release 0.12.0, step 10).
//!
//! The kernel writes the file (`zeff_columns::sav_write`). This module says in the engine's
//! words what an SPSS file cannot hold, and what it holds otherwise than the frame, and keeps
//! the tables the reference checks write.

use zeff_columns::sav_write::{
    self, Departures, MAX_LABEL, MAX_TEXT, MAX_VALUE_LABEL, Packing, Refusal,
};
use zeff_columns::{
    Column, Contrast, Frequency, MetadataKey, Table, format_json_strings, format_value_labels,
};
use zeff_diagnostics::count;

/// The bytes of a table as an SPSS file, as `save` writes one, the same on every machine: a
/// `.zsav` where `packed`, and a `.sav` otherwise.
pub fn sav_bytes(table: &Table, packed: bool) -> Result<Vec<u8>, String> {
    let packing = if packed {
        Packing::Zlib
    } else {
        Packing::Codes
    };
    sav_write::write(table, packing).map_err(|refusal| format!("{refusal:?}"))
}

/// A refusal in words: the message, the label under the call, and the help.
pub fn refusal_words(refusal: &Refusal) -> (String, String, String) {
    let kept = "save as `.parquet` or `.arrow`, which keep every type";
    match refusal {
        Refusal::Kind { column, kind } => (
            format!("`{column}` is a column of {kind} that an SPSS file cannot hold"),
            "a frame with a column SPSS has no type for".to_owned(),
            match kind.as_str() {
                "Period by week" => format!(
                    "SPSS counts the weeks of a year from 1 January, and these are ISO weeks, so the weeks would not be the same. `drop({column})` before saving, or {kept}"
                ),
                "Period by fiscal year" => format!(
                    "SPSS has no format for a fiscal year. `drop({column})` before saving, or {kept}"
                ),
                _ => format!("`drop({column})` before saving, or {kept}"),
            },
        ),
        Refusal::Wide { eights, max } => (
            format!(
                "a row of the frame takes {} fields of eight bytes, and an SPSS file counts {} to a row",
                count(*eights as u64),
                count(*max as u64)
            ),
            "too wide for an SPSS file".to_owned(),
            "`select` the variables wanted first, or save as `.parquet` or `.arrow`, which hold a frame of any width".to_owned(),
        ),
        Refusal::Text {
            column,
            row,
            length,
        } => (
            format!(
                "row {} of `{column}` holds a text of {} bytes, more than the {} a text of SPSS holds",
                count(*row as u64),
                count(*length as u64),
                count(MAX_TEXT as u64)
            ),
            "a text too long for SPSS".to_owned(),
            "shorten the text with `substr`, or save as `.parquet` or `.arrow`, which hold text of any length".to_owned(),
        ),
        Refusal::Nul { column, row } => (
            format!(
                "row {} of `{column}` holds a text with a NUL character, where a reader of an SPSS file ends a text",
                count(*row as u64)
            ),
            "a text that would be cut short".to_owned(),
            "take the character out of the text first, or save as `.parquet` or `.arrow`, which keep the text as it is".to_owned(),
        ),
        Refusal::ValueLabel { column, length } => (
            format!(
                "a label of a value of `{column}` is a text of {} bytes, more than the {} a value label of SPSS holds",
                count(*length as u64),
                count(MAX_VALUE_LABEL as u64)
            ),
            "a label too long for SPSS".to_owned(),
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

/// The sentences that follow "saved …" for an SPSS file: each thing it holds otherwise than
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
            "the name `{from}` is written as `{to}`, which SPSS can hold"
        )),
        renamed => {
            let each: Vec<String> = renamed
                .iter()
                .map(|(from, to)| format!("`{from}` as `{to}`"))
                .collect();
            let (last, rest) = each.split_last().expect("two names or more");
            out.push(format!(
                "{} names are written as SPSS can hold them: {} and {last}",
                count(renamed.len() as u64),
                rest.join(", ")
            ));
        }
    }
    if !departures.datetimes.is_empty() {
        out.push(format!(
            "SPSS keeps no time zone, so {} {} written as clock times in UTC",
            names_said(&departures.datetimes),
            be(departures.datetimes.len())
        ));
    }
    if !departures.moments_inexact.is_empty() {
        let n = total(&departures.moments_inexact);
        out.push(format!(
            "{} in {} {} more digits than SPSS holds in a time, and {} written as the nearest {} it holds",
            values(n, "time", "times"),
            columns(&departures.moments_inexact),
            if n == 1 { "has" } else { "have" },
            be(n),
            if n == 1 { "time" } else { "times" }
        ));
    }
    if !departures.not_held.is_empty() {
        let n = total(&departures.not_held);
        out.push(format!(
            "{} in {} {} infinite or otherwise beyond what an SPSS file holds, and {} written as missing",
            values(n, "value", "values"),
            columns(&departures.not_held),
            be(n),
            be(n)
        ));
    }
    if !departures.inexact.is_empty() {
        let n = total(&departures.inexact);
        out.push(format!(
            "{} in {} {} beyond 2^53 in size, which SPSS holds only to the nearest number it can",
            values(n, "whole number", "whole numbers"),
            columns(&departures.inexact),
            be(n)
        ));
    }
    if !departures.missing_text.is_empty() {
        let n = total(&departures.missing_text);
        out.push(format!(
            "{} in {} {} written as empty text, as a text of SPSS has no missing value",
            values(n, "missing text", "missing texts"),
            columns(&departures.missing_text),
            be(n)
        ));
    }
    if !departures.blanks_lost.is_empty() {
        let n = total(&departures.blanks_lost);
        out.push(format!(
            "{} in {} {} in blanks, which SPSS does not keep at the end of a text",
            values(n, "text", "texts"),
            columns(&departures.blanks_lost),
            if n == 1 { "ends" } else { "end" }
        ));
    }
    if !departures.out_of_calendar.is_empty() {
        let n = total(&departures.out_of_calendar);
        out.push(format!(
            "{} in {} {} before 14 October 1582, where the calendar of SPSS begins, and {} written as {} below nought, which SPSS may not show as {}",
            values(n, "value", "values"),
            columns(&departures.out_of_calendar),
            if n == 1 { "lies" } else { "lie" },
            be(n),
            if n == 1 { "a count" } else { "counts" },
            if n == 1 { "a date" } else { "dates" }
        ));
    }
    if !departures.period_days.is_empty() {
        out.push(format!(
            "SPSS has no period by day, so {} {} written as dates",
            names_said(&departures.period_days),
            be(departures.period_days.len())
        ));
    }
    if !departures.period_years.is_empty() {
        out.push(format!(
            "SPSS has no period by year, so {} {} written as the numbers of the years",
            names_said(&departures.period_years),
            be(departures.period_years.len())
        ));
    }
    if !departures.labels_cut.is_empty() {
        out.push(format!(
            "the {} of {} {} cut to the {MAX_LABEL} bytes a label of SPSS holds",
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
            "the value labels of {} whose codes are no value of the variable in SPSS are not written",
            names_said(&departures.value_labels_dropped)
        ));
    }
    if !departures.category_settings.is_empty() {
        out.push(format!(
            "an SPSS file keeps the levels of a category and whether it is ordered, and not the contrasts of {}",
            names_said(&departures.category_settings)
        ));
    }
    if !departures.recoded.is_empty() {
        let one = departures.recoded.len() == 1;
        out.push(format!(
            "{} {} a missing value, which a text of SPSS cannot be, so {} levels are written as the numbers from 1 with their labels and not as the text codes {} read with",
            names_said(&departures.recoded),
            if one { "has" } else { "have" },
            if one { "its" } else { "their" },
            if one { "it was" } else { "they were" }
        ));
    }
    if !departures.no_levels.is_empty() {
        let one = departures.no_levels.len() == 1;
        out.push(format!(
            "{} {} no level, and {} written as {} with no labels",
            names_said(&departures.no_levels),
            if one { "has" } else { "have" },
            be(departures.no_levels.len()),
            if one { "a number" } else { "numbers" }
        ));
    }
    if !departures.missing_codes.is_empty() {
        out.push(format!(
            "the missing codes of {} are not written: SPSS declares three values at most, or a range and one value, and none that is a value of the variable",
            names_said(&departures.missing_codes)
        ));
    }
    if !departures.read_as_category.is_empty() {
        let one = departures.read_as_category.len() == 1;
        out.push(format!(
            "{} {} nominal or ordinal with a label on every value, so `import` reads {} back as {}",
            names_said(&departures.read_as_category),
            be(departures.read_as_category.len()),
            if one { "it" } else { "them" },
            if one { "a category" } else { "categories" }
        ));
    }
    if departures.panel {
        out.push(
            "the panel declaration is not written, and `.parquet` or `.arrow` keep it".to_owned(),
        );
    }
    out
}

/// The days from 14 October 1582, where SPSS begins to count, to 1970.
const FIRST_DAY: i32 = -141_428;

/// The table of what an SPSS file holds otherwise than the frame, for the reference checks:
/// whole numbers on both sides of the numbers a code of one byte stands for and of 2^53, the
/// largest double, the number that stands for a missing value and the one next to it, text on
/// both sides of eight bytes and of 255 with characters of two bytes where one record of the
/// file ends and the next begins, days on both sides of the first day SPSS counts, times to
/// the millisecond and to the microsecond, spans of time before nought and beyond a day,
/// periods, a category with a level no row has and one with no level, names SPSS cannot
/// hold, a label too long, value labels of numbers, of texts and of what is no code, and
/// missing codes the dictionary declares and cannot.
/// `tests/reference/exports/edges.sav` is this table as `save` writes it.
pub fn edges() -> Table {
    let whole = |values: [Option<i64>; 8]| Column::ints(values);
    let text = |values: [Option<&str>; 8]| Column::strs(values);
    let one_to_eight = || whole([1, 2, 3, 4, 5, 6, 7, 8].map(Some));
    let (real, _) = Column::floats([
        Some(f64::MAX),
        Some(-f64::MAX),
        Some(f64::from_bits((-f64::MAX).to_bits() - 1)),
        Some(f64::INFINITY),
        Some(f64::NEG_INFINITY),
        Some(5e-324),
        Some(-0.0),
        None,
    ]);
    let (whole_real, _) = Column::floats([
        Some(1.0),
        Some(2.0),
        None,
        Some(-3.0),
        Some(0.0),
        Some(7.0),
        Some(100.0),
        Some(151.0),
    ]);
    // 255 bytes, 256 bytes, and 600 bytes with a character of two bytes across the end of
    // each record of 255.
    let text_255 = "x".repeat(253) + "é";
    let text_256 = "y".repeat(254) + "é";
    let text_600 = format!(
        "{}é{}é{}",
        "a".repeat(254),
        "b".repeat(253),
        "c".repeat(600 - 254 - 2 - 253 - 2)
    );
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
    let contrasted = Column::categories(
        vec!["a".to_owned(), "b".to_owned()],
        [
            Some(0),
            Some(1),
            None,
            Some(0),
            Some(1),
            Some(0),
            Some(1),
            Some(0),
        ],
    )
    .expect("a category with valid codes")
    .with_contrast(Contrast::Sum);
    let levelless = Column::categories(Vec::new(), [None; 8]).expect("a category of no level");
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
            ("-9", "refused"),
            ("x", "not a code"),
        ]),
    )
    .with_entry(
        MetadataKey::Label,
        format!(
            "A label of 256 bytes, of which SPSS holds 255: {}é",
            "x".repeat(254 - 47)
        ),
    )
    .with_entry(
        MetadataKey::MissingCodes,
        format_json_strings(&["-9..-7", "99"]),
    );
    Table::new(vec![
        (
            "whole".to_owned(),
            whole([
                Some(-99),
                Some(-100),
                Some(151),
                Some(152),
                Some(0),
                Some(9_007_199_254_740_992),
                Some(-9_007_199_254_740_992),
                None,
            ]),
        ),
        (
            "beyond".to_owned(),
            whole([
                Some(9_007_199_254_740_993),
                Some(i64::MAX),
                Some(i64::MIN),
                Some(1),
                None,
                Some(-9_007_199_254_740_993),
                Some(0),
                Some(2),
            ]),
        ),
        ("real".to_owned(), real),
        ("whole_real".to_owned(), whole_real),
        (
            "text_8".to_owned(),
            text([
                Some(""),
                Some("a"),
                Some("eight888"),
                Some("é"),
                None,
                Some("  lead"),
                Some("trail  "),
                Some("x"),
            ]),
        ),
        (
            "text_9".to_owned(),
            text([
                Some("nine99999"),
                Some(""),
                Some("a"),
                Some("eight888"),
                Some("ééééx"),
                Some("two\nlines"),
                Some("tab\there"),
                Some("€"),
            ]),
        ),
        (
            "text_255".to_owned(),
            text([
                Some(&text_255),
                Some(""),
                Some("a"),
                None,
                Some(&text_255),
                Some("b"),
                Some("c"),
                Some("d"),
            ]),
        ),
        (
            "text_256".to_owned(),
            text([
                Some(&text_256),
                Some(""),
                Some("a"),
                Some(&text_255),
                Some("b"),
                Some("c"),
                Some("d"),
                Some("e"),
            ]),
        ),
        (
            "text_600".to_owned(),
            text([
                Some(&text_600),
                Some(""),
                Some("a"),
                Some(&text_256),
                Some(&text_600[..511]),
                Some(&text_600[..256]),
                Some("d"),
                Some("e"),
            ]),
        ),
        (
            "day".to_owned(),
            Column::dates([
                Some(FIRST_DAY),
                Some(FIRST_DAY - 1),
                Some(0),
                Some(20_819),
                Some(2_932_896),
                None,
                Some(-1),
                Some(1),
            ]),
        ),
        (
            "moment".to_owned(),
            Column::datetimes([
                Some(0),
                Some(1_798_806_896_789_000),
                Some(i64::from(FIRST_DAY) * 86_400_000_000),
                Some(-1_000),
                None,
                Some(253_402_300_799_999_000),
                Some(1_000),
                Some(999_000),
            ]),
        ),
        (
            "second".to_owned(),
            Column::datetimes([
                Some(0),
                Some(1_798_806_896_000_000),
                Some(-1_000_000),
                None,
                Some(1_000_000),
                Some(60_000_000),
                Some(3_600_000_000),
                Some(86_400_000_000),
            ]),
        ),
        (
            "micro".to_owned(),
            Column::datetimes([
                Some(1_798_806_896_789_123),
                Some(1),
                Some(-1),
                None,
                Some(0),
                Some(1_798_806_896_789_000),
                Some(123_456),
                Some(253_402_300_799_999_999),
            ]),
        ),
        (
            "span".to_owned(),
            Column::durations([
                Some(0),
                Some(3_600_000_000),
                Some(-1_500_000),
                Some(360_000_000_000),
                None,
                Some(1_000),
                Some(86_399_999_000),
                Some(-86_400_000_000),
            ]),
        ),
        (
            "month".to_owned(),
            Column::periods(
                Frequency::Month,
                [
                    Some(0),
                    Some(-1),
                    Some(684),
                    None,
                    Some(-4_646),
                    Some(11),
                    Some(12),
                    Some(96_359),
                ],
            ),
        ),
        (
            "quarter".to_owned(),
            Column::periods(
                Frequency::Quarter,
                [
                    Some(0),
                    Some(-1),
                    Some(228),
                    None,
                    Some(-1_548),
                    Some(3),
                    Some(4),
                    Some(32_119),
                ],
            ),
        ),
        (
            "year".to_owned(),
            Column::periods(
                Frequency::Year,
                [
                    Some(0),
                    Some(-1),
                    Some(57),
                    None,
                    Some(-388),
                    Some(1),
                    Some(8_029),
                    Some(30),
                ],
            ),
        ),
        (
            "daily".to_owned(),
            Column::periods(
                Frequency::Day,
                [
                    Some(0),
                    Some(-1),
                    Some(20_819),
                    None,
                    Some(i64::from(FIRST_DAY)),
                    Some(1),
                    Some(2_932_896),
                    Some(59),
                ],
            ),
        ),
        ("group".to_owned(), group),
        ("contrasted".to_owned(), contrasted),
        ("levelless".to_owned(), levelless),
        ("rated".to_owned(), rated),
        (
            "four_codes".to_owned(),
            one_to_eight().with_entry(
                MetadataKey::MissingCodes,
                format_json_strings(&["96", "97", "98", "99"]),
            ),
        ),
        (
            "code_in_use".to_owned(),
            one_to_eight().with_entry(MetadataKey::MissingCodes, format_json_strings(&["8"])),
        ),
        (
            "dated".to_owned(),
            Column::dates([1, 2, 3, 4, 5, 6, 7, 8].map(Some)).with_entry(
                MetadataKey::ValueLabels,
                format_value_labels(&[("1", "the first day")]),
            ),
        ),
        (
            "every_value_labelled".to_owned(),
            whole([1, 2, 1, 2, 1, 2, 1, 2].map(Some))
                .with_entry(
                    MetadataKey::ValueLabels,
                    format_value_labels(&[("1", "one"), ("2", "two")]),
                )
                .with_entry(MetadataKey::Measure, "nominal"),
        ),
        ("by".to_owned(), one_to_eight()),
        ("a name".to_owned(), one_to_eight()),
        ("A_NAME".to_owned(), one_to_eight()),
        ("1st".to_owned(), one_to_eight()),
        (
            format!("a_name_of_seventy_bytes_{}", "é".repeat(23)),
            one_to_eight(),
        ),
        ("v1".to_owned(), one_to_eight()),
    ])
    .expect("the table of edges builds")
}

/// A table as a file of a survey is read, which an SPSS file holds as the frame does: codes
/// with labels, values declared missing one by one and by a range, a level and a format for
/// each variable, a category read from numbers and one read from texts, and texts with
/// labels and missing values on both sides of eight bytes.
/// `tests/reference/exports/survey.sav` is this table as `save` writes it.
pub fn survey() -> Table {
    let with = |column: Column, format: &str, measure: &str| {
        column
            .with_entry(MetadataKey::Format, format)
            .with_entry(MetadataKey::Measure, measure)
    };
    let missing = |column: Column, codes: &[&str]| {
        column.with_entry(MetadataKey::MissingCodes, format_json_strings(codes))
    };
    let labelled = |column: Column, pairs: &[(&str, &str)]| {
        column.with_entry(MetadataKey::ValueLabels, format_value_labels(pairs))
    };
    let income = Column::ints([Some(100), Some(200), None, Some(400), None, None])
        .with_entry(MetadataKey::Label, "Income of the household");
    let income = labelled(
        missing(income, &["998..999", "-1"]),
        &[
            ("-1", "Refused"),
            ("998", "No answer"),
            ("999", "Not asked"),
        ],
    );
    let (score, _) = Column::floats([
        Some(1.25),
        Some(2.5),
        Some(3.0),
        None,
        Some(0.0),
        Some(9.75),
    ]);
    let three = Column::ints([Some(1), Some(2), Some(3), Some(1), Some(2), Some(3)]);
    let agree = Column::categories(
        vec!["No".to_owned(), "Yes".to_owned(), "Unsure".to_owned()],
        [Some(0), Some(1), Some(2), None, Some(1), Some(0)],
    )
    .expect("a category with valid codes")
    .with_ordered(true);
    let agree = labelled(
        missing(agree, &["9"]),
        &[("1", "No"), ("2", "Yes"), ("5", "Unsure"), ("9", "Refused")],
    );
    let sex = Column::categories(
        vec!["female".to_owned(), "male".to_owned()],
        [Some(0), Some(1), Some(1), Some(0), Some(0), Some(1)],
    )
    .expect("a category with valid codes");
    let sex = labelled(
        missing(sex, &["x"]),
        &[("f", "female"), ("m", "male"), ("x", "not said")],
    );
    let town = Column::strs([
        Some("LON"),
        Some("PAR"),
        Some("Rome, as the form has it"),
        Some(""),
        Some("LON"),
        Some("PAR"),
    ]);
    let town = labelled(
        missing(town, &["none"]),
        &[("LON", "London"), ("PAR", "Paris"), ("none", "No town")],
    );
    let code = Column::strs([
        Some("a"),
        Some("b"),
        Some("c"),
        Some("a"),
        Some("b"),
        Some("zz"),
    ]);
    let code = labelled(
        missing(code, &["-", "?", "n/a"]),
        &[("a", "first"), ("b", "second")],
    );
    Table::new(vec![
        ("income".to_owned(), with(income, "COMMA9", "scale")),
        (
            "score".to_owned(),
            with(missing(score, &["lowest..-1", "99.5"]), "F6.2", "scale"),
        ),
        (
            "three".to_owned(),
            with(missing(three.clone(), &["7", "8", "9"]), "F1", "ordinal"),
        ),
        (
            "upward".to_owned(),
            with(missing(three, &["90..highest"]), "F2", "scale"),
        ),
        ("agree".to_owned(), with(agree, "F1", "ordinal")),
        ("sex".to_owned(), with(sex, "A1", "nominal")),
        ("town".to_owned(), with(town, "A30", "nominal")),
        ("code".to_owned(), with(code, "A3", "nominal")),
        (
            "day".to_owned(),
            with(
                Column::dates([Some(20_819), None, Some(0), Some(1), Some(2), Some(3)]),
                "EDATE10",
                "scale",
            ),
        ),
    ])
    .expect("the table of a survey builds")
}

/// The tables the reference checks write, each with its file's name:
/// `tests/reference/exports/<name>` is the table as `save` writes it, a `.zsav` packed by
/// zlib, which R's `haven` reads in `tests/reference/r/sav_save.R`.
pub fn reference_files() -> Vec<(&'static str, Table)> {
    let sample = crate::save::sample();
    let empty = Table::new(vec![
        ("id".to_owned(), Column::ints([])),
        ("name".to_owned(), Column::strs::<&str>([])),
    ])
    .expect("the empty table builds");
    // The sample with its labels, without the columns of kinds no SPSS file holds.
    let described = crate::arrow::sample();
    let held: Vec<usize> = described
        .columns()
        .enumerate()
        .filter(|(_, (name, _))| !matches!(name.as_str(), "tags" | "info" | "blob"))
        .map(|(at, _)| at)
        .collect();
    let described = described.select(&held);
    vec![
        ("sample.sav", sample.clone()),
        ("sample.zsav", sample),
        ("edges.sav", edges()),
        ("edges.zsav", edges()),
        ("survey.sav", survey()),
        ("survey.zsav", survey()),
        ("described.sav", described),
        ("empty.sav", empty.clone()),
        ("empty.zsav", empty),
    ]
}
