//! SPSS files in `save` (Language Reference, section 6.1, "Saving"; release 0.12.0, step 10).
//!
//! The kernel writes the file (`zeff_columns::sav_write`). This module keeps the tables the
//! reference checks write.

use zeff_columns::sav_write::{self, Packing};
use zeff_columns::{
    Column, Contrast, Frequency, MetadataKey, Table, format_json_strings, format_value_labels,
};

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
