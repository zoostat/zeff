//! SPSS system files written by the kernel (release 0.12.0, step 10a; Language Reference,
//! section 6.1, "Saving"; testing handbook, section 1.1, "Storage round trips").
//!
//! A table is written as a `.sav` and as a `.zsav` and read again by the reader of step 8,
//! and the table read is held to the one written, its labels, value labels, missing codes
//! and measurement levels with its values. Where a file holds a column otherwise than the
//! frame does, the writer says so, and each such departure is held to what is read back.
//! One small file is held byte by byte to the layout of the format, written out here by
//! hand. The property tests draw tables of every kind the format holds.

use proptest::prelude::*;
use zeff_columns::sav_read;
use zeff_columns::sav_write::{self, Departures, Packing, Refusal};
use zeff_columns::{
    Column, ColumnType, Frequency, MetadataKey, Table, format_json_strings, format_value_labels,
};

fn table(columns: Vec<(&str, Column)>) -> Table {
    Table::new(
        columns
            .into_iter()
            .map(|(name, column)| (name.to_owned(), column))
            .collect(),
    )
    .expect("the table builds")
}

/// The table read from the bytes a table is written as, the same from a `.sav` and from a
/// `.zsav`.
fn written_and_read(written: &Table) -> Table {
    let sav = sav_write::write(written, Packing::Codes).expect("the table is written");
    let zsav = sav_write::write(written, Packing::Zlib).expect("the table is written");
    assert!(sav.starts_with(b"$FL2") && zsav.starts_with(b"$FL3"));
    let from_sav = sav_read::read(&sav, None).expect("the file is read");
    let from_zsav = sav_read::read(&zsav, None).expect("the packed file is read");
    assert_eq!(from_sav.facts.packing, sav_read::Packing::Codes);
    assert_eq!(from_zsav.facts.packing, sav_read::Packing::Zlib);
    assert_eq!(from_sav.facts.encoding.as_deref(), Some("UTF-8"));
    assert!(!from_sav.facts.big_endian);
    let names = |table: &Table| table.names().to_vec();
    assert_eq!(names(&from_sav.table), names(&from_zsav.table));
    for ((name, a), (_, b)) in from_sav.table.columns().zip(from_zsav.table.columns()) {
        assert_eq!(a, b, "{name} differs between the .sav and the .zsav");
    }
    // What is read is written again as the same bytes.
    let again = sav_write::write(&from_sav.table, Packing::Codes).expect("written again");
    assert_eq!(again, sav, "a second writing differs from the first");
    from_sav.table
}

/// A column as the reader gives it back: with the format and the level the file names.
fn shown(column: Column, format: &str, measure: &str) -> Column {
    column
        .with_entry(MetadataKey::Format, format)
        .with_entry(MetadataKey::Measure, measure)
}

fn assert_columns(read: &Table, expected: Vec<(&str, Column)>) {
    assert_eq!(
        read.names(),
        expected
            .iter()
            .map(|(name, _)| (*name).to_owned())
            .collect::<Vec<_>>()
    );
    for (name, column) in expected {
        assert_eq!(read.column(name).expect("the column"), &column, "{name}");
    }
}

fn nothing_said(table: &Table) {
    assert_eq!(
        sav_write::check(table).expect("held"),
        Departures::default()
    );
}

// ----- each kind of column -----

#[test]
fn numbers_and_texts_are_read_back_as_they_were_written() {
    let wide = "wide é ".repeat(40) + "end";
    let very_wide = "0123456789".repeat(100) + "é";
    let (real, _) = Column::floats([Some(1.5), None, Some(-0.0), Some(1e300), Some(5e-324)]);
    let (whole_real, _) = Column::floats([Some(1.0), Some(2.0), None, Some(-3.0), Some(0.0)]);
    let written = table(vec![
        (
            "id",
            Column::ints([Some(1), Some(-99), Some(151), Some(152), None]),
        ),
        (
            "big",
            Column::ints([
                Some(9_007_199_254_740_992),
                Some(-9_007_199_254_740_992),
                Some(0),
                Some(-100),
                Some(123_456_789_012),
            ]),
        ),
        ("real", real.clone()),
        ("whole_real", whole_real.clone()),
        (
            "name",
            Column::strs([
                Some("a"),
                Some(""),
                Some("eight888"),
                Some("é"),
                Some("  x"),
            ]),
        ),
        (
            "wide",
            Column::strs([
                Some(wide.as_str()),
                Some("nine99999"),
                Some("b"),
                Some(""),
                Some("c"),
            ]),
        ),
        (
            "very_wide",
            Column::strs([
                Some(very_wide.as_str()),
                Some(""),
                Some("d"),
                Some(&wide),
                Some("e"),
            ]),
        ),
        (
            "Long_Name.of$more#than@eight_bytes_é",
            Column::ints([Some(1), Some(2), Some(3), Some(4), Some(5)]),
        ),
    ]);
    nothing_said(&written);
    let read = written_and_read(&written);
    assert_columns(
        &read,
        vec![
            (
                "id",
                shown(
                    Column::ints([Some(1), Some(-99), Some(151), Some(152), None]),
                    "F8",
                    "scale",
                ),
            ),
            (
                "big",
                shown(written.column("big").expect("big").clone(), "F17", "scale"),
            ),
            ("real", shown(real, "F8.2", "scale")),
            ("whole_real", shown(whole_real, "F8.2", "scale")),
            (
                "name",
                shown(
                    written.column("name").expect("name").clone(),
                    "A8",
                    "nominal",
                ),
            ),
            (
                "wide",
                shown(
                    written.column("wide").expect("wide").clone(),
                    &format!("A{}", wide.len()),
                    "nominal",
                ),
            ),
            (
                "very_wide",
                shown(
                    written.column("very_wide").expect("very_wide").clone(),
                    &format!("A{}", very_wide.len()),
                    "nominal",
                ),
            ),
            (
                "Long_Name.of$more#than@eight_bytes_é",
                shown(
                    Column::ints([Some(1), Some(2), Some(3), Some(4), Some(5)]),
                    "F8",
                    "scale",
                ),
            ),
        ],
    );
    // The zero with a minus sign keeps its sign.
    let back: Vec<Option<f64>> = read
        .column("real")
        .and_then(|c| c.as_floats().map(Iterator::collect))
        .expect("floats");
    assert!(back[2].is_some_and(|zero| zero == 0.0 && zero.is_sign_negative()));
}

#[test]
fn days_moments_spans_and_periods_are_read_back_as_they_were_written() {
    // 1 January 2027 at 12:34:56.789, and the first second SPSS counts.
    let moment = 1_798_806_896_789_000;
    let written = table(vec![
        (
            "day",
            Column::dates([Some(0), Some(-141_428), Some(20_819), None, Some(2_932_896)]),
        ),
        (
            "moment",
            Column::datetimes([
                Some(moment),
                Some(-141_428 * 86_400_000_000),
                Some(0),
                None,
                Some(1_000),
            ]),
        ),
        (
            "second",
            Column::datetimes([
                Some(1_000_000),
                Some(0),
                None,
                Some(-1_000_000),
                Some(60_000_000),
            ]),
        ),
        (
            "span",
            Column::durations([
                Some(0),
                Some(3_600_000_000),
                Some(-1_500_000),
                None,
                Some(360_000_000_000),
            ]),
        ),
        (
            "month",
            Column::periods(
                Frequency::Month,
                [Some(0), Some(-1), Some(684), None, Some(-4_646)],
            ),
        ),
        (
            "quarter",
            Column::periods(
                Frequency::Quarter,
                [Some(0), Some(-1), Some(228), None, Some(-1_548)],
            ),
        ),
    ]);
    // A datetime is written as its clock time in UTC, and that is all the writer says.
    assert_eq!(
        sav_write::check(&written).expect("held"),
        Departures {
            datetimes: vec!["moment".to_owned(), "second".to_owned()],
            ..Departures::default()
        }
    );
    let read = written_and_read(&written);
    let column = |name: &str| written.column(name).expect("the column").clone();
    assert_columns(
        &read,
        vec![
            ("day", shown(column("day"), "DATE11", "scale")),
            ("moment", shown(column("moment"), "DATETIME24.3", "scale")),
            ("second", shown(column("second"), "DATETIME20", "scale")),
            ("span", shown(column("span"), "TIME13.3", "scale")),
            ("month", shown(column("month"), "MOYR8", "scale")),
            ("quarter", shown(column("quarter"), "QYR8", "scale")),
        ],
    );
}

/// A moment of today has a double for each two microseconds or so, and the double nearest
/// to a count of milliseconds lies nearer to another microsecond for 480 of the 999
/// milliseconds of this second. Each is read back as it was written.
#[test]
fn every_millisecond_of_a_second_of_today_is_read_back() {
    let second = 1_798_806_896_000_000i64;
    let written = table(vec![
        (
            "moment",
            Column::datetimes((0..1_000).map(|ms| Some(second + ms * 1_000))),
        ),
        (
            "span",
            Column::durations((0..1_000).map(|ms| Some(second * 8 + ms * 1_000))),
        ),
    ]);
    assert_eq!(
        sav_write::check(&written).expect("held"),
        Departures {
            datetimes: vec!["moment".to_owned()],
            ..Departures::default()
        }
    );
    let read = written_and_read(&written);
    let column = |name: &str| written.column(name).expect("the column").clone();
    assert_columns(
        &read,
        vec![
            ("moment", shown(column("moment"), "DATETIME24.3", "scale")),
            ("span", shown(column("span"), "TIME17.3", "scale")),
        ],
    );
}

#[test]
fn a_category_is_written_as_its_codes_with_the_levels_as_their_labels() {
    let region = Column::categories(
        vec!["north".to_owned(), "south".to_owned(), "nowhere".to_owned()],
        [Some(0), Some(1), None, Some(0)],
    )
    .expect("a category");
    let grade = Column::categories(
        vec!["low".to_owned(), "mid".to_owned(), "high é".to_owned()],
        [Some(2), Some(1), Some(0), None],
    )
    .expect("a category")
    .with_ordered(true)
    .with_entry(MetadataKey::Label, "The grade, with \"quotes\" and é");
    let written = table(vec![("region", region.clone()), ("grade", grade.clone())]);
    nothing_said(&written);
    let read = written_and_read(&written);
    assert_columns(
        &read,
        vec![
            (
                "region",
                shown(region, "F8", "nominal").with_entry(
                    MetadataKey::ValueLabels,
                    format_value_labels(&[("1", "north"), ("2", "south"), ("3", "nowhere")]),
                ),
            ),
            (
                "grade",
                shown(grade, "F8", "ordinal").with_entry(
                    MetadataKey::ValueLabels,
                    format_value_labels(&[("1", "low"), ("2", "mid"), ("3", "high é")]),
                ),
            ),
        ],
    );
}

#[test]
fn true_and_false_are_written_as_one_and_nought() {
    let written = table(vec![(
        "yes",
        Column::bools([Some(true), Some(false), None]).with_entry(
            MetadataKey::ValueLabels,
            format_value_labels(&[("true", "Yes"), ("false", "No")]),
        ),
    )]);
    nothing_said(&written);
    let read = written_and_read(&written);
    assert_columns(
        &read,
        vec![(
            "yes",
            shown(Column::ints([Some(1), Some(0), None]), "F8", "scale").with_entry(
                MetadataKey::ValueLabels,
                format_value_labels(&[("0", "No"), ("1", "Yes")]),
            ),
        )],
    );
}

// ----- what a file says of its variables -----

/// A table as a file of a survey is read: codes with labels, values declared missing, a
/// level for each variable and a format for each.
fn survey() -> Table {
    let income = Column::ints([Some(100), Some(200), None, Some(400), None, None])
        .with_entry(MetadataKey::Label, "Income of the household")
        .with_entry(
            MetadataKey::ValueLabels,
            format_value_labels(&[
                ("-1", "Refused"),
                ("998", "No answer"),
                ("999", "Not asked"),
            ]),
        )
        .with_entry(
            MetadataKey::MissingCodes,
            format_json_strings(&["998..999", "-1"]),
        )
        .with_entry(MetadataKey::Format, "COMMA9")
        .with_entry(MetadataKey::Measure, "scale");
    let (score, _) = Column::floats([
        Some(1.25),
        Some(2.5),
        Some(3.0),
        None,
        Some(0.0),
        Some(9.75),
    ]);
    let score = score
        .with_entry(
            MetadataKey::MissingCodes,
            format_json_strings(&["lowest..-1", "99.5"]),
        )
        .with_entry(MetadataKey::Format, "F6.2")
        .with_entry(MetadataKey::Measure, "scale");
    let three = Column::ints([Some(1), Some(2), Some(3), Some(1), Some(2), Some(3)])
        .with_entry(
            MetadataKey::MissingCodes,
            format_json_strings(&["7", "8", "9"]),
        )
        .with_entry(MetadataKey::Format, "F1")
        .with_entry(MetadataKey::Measure, "ordinal");
    let upward = Column::ints([Some(1), Some(2), Some(3), Some(1), Some(2), Some(3)])
        .with_entry(
            MetadataKey::MissingCodes,
            format_json_strings(&["90..highest"]),
        )
        .with_entry(MetadataKey::Format, "F2")
        .with_entry(MetadataKey::Measure, "scale");
    // A category read from codes 1, 2 and 5, with 9 declared missing and labelled.
    let agree = Column::categories(
        vec!["No".to_owned(), "Yes".to_owned(), "Unsure".to_owned()],
        [Some(0), Some(1), Some(2), None, Some(1), Some(0)],
    )
    .expect("a category")
    .with_ordered(true)
    .with_entry(
        MetadataKey::ValueLabels,
        format_value_labels(&[("1", "No"), ("2", "Yes"), ("5", "Unsure"), ("9", "Refused")]),
    )
    .with_entry(MetadataKey::MissingCodes, format_json_strings(&["9"]))
    .with_entry(MetadataKey::Format, "F1")
    .with_entry(MetadataKey::Measure, "ordinal");
    // A category read from a text of one letter.
    let sex = Column::categories(
        vec!["female".to_owned(), "male".to_owned()],
        [Some(0), Some(1), Some(1), Some(0), Some(0), Some(1)],
    )
    .expect("a category")
    .with_entry(
        MetadataKey::ValueLabels,
        format_value_labels(&[("f", "female"), ("m", "male"), ("x", "not said")]),
    )
    .with_entry(MetadataKey::MissingCodes, format_json_strings(&["x"]))
    .with_entry(MetadataKey::Format, "A1")
    .with_entry(MetadataKey::Measure, "nominal");
    // A text with labels for some of its values, and one value declared missing.
    let town = Column::strs([
        Some("LON"),
        Some("PAR"),
        Some("Rome, as the form has it"),
        Some(""),
        Some("LON"),
        Some("PAR"),
    ])
    .with_entry(
        MetadataKey::ValueLabels,
        format_value_labels(&[("LON", "London"), ("PAR", "Paris")]),
    )
    .with_entry(MetadataKey::MissingCodes, format_json_strings(&["none"]))
    .with_entry(MetadataKey::Format, "A30")
    .with_entry(MetadataKey::Measure, "nominal");
    let code = Column::strs([
        Some("a"),
        Some("b"),
        Some("c"),
        Some("a"),
        Some("b"),
        Some("zz"),
    ])
    .with_entry(
        MetadataKey::ValueLabels,
        format_value_labels(&[("a", "first"), ("b", "second")]),
    )
    .with_entry(
        MetadataKey::MissingCodes,
        format_json_strings(&["-", "?", "n/a"]),
    )
    .with_entry(MetadataKey::Format, "A3")
    .with_entry(MetadataKey::Measure, "nominal");
    let day = Column::dates([Some(20_819), None, Some(0), Some(1), Some(2), Some(3)])
        .with_entry(MetadataKey::Format, "EDATE10")
        .with_entry(MetadataKey::Measure, "scale");
    table(vec![
        ("income", income),
        ("score", score),
        ("three", three),
        ("upward", upward),
        ("agree", agree),
        ("sex", sex),
        ("town", town),
        ("code", code),
        ("day", day),
    ])
}

#[test]
fn what_a_file_says_of_its_variables_is_written_again() {
    let written = survey();
    nothing_said(&written);
    let read = written_and_read(&written);
    for ((name, before), (_, after)) in written.columns().zip(read.columns()) {
        assert_eq!(before, after, "{name}");
    }
}

#[test]
fn a_format_the_frame_carries_is_kept_only_where_it_shows_the_column() {
    let whole = || Column::ints([Some(1), Some(2)]);
    let real = |values: [f64; 2]| Column::floats(values.map(Some)).0;
    let day = || Column::dates([Some(1), Some(2)]);
    let millis = || Column::datetimes([Some(1_500_000), Some(0)]);
    let second = || Column::datetimes([Some(1_000_000), Some(0)]);
    let month = || Column::periods(Frequency::Month, [Some(1), Some(2)]);
    let text = |first: &str| Column::strs([Some(first), Some("b")]);
    // The column, the format it carries, the format it is written with, and its level.
    let columns: Vec<(&str, Column, &str, &str, &str)> = vec![
        ("int_decimals", whole(), "F6.2", "F8", "scale"),
        ("int_comma", whole(), "COMMA12", "COMMA12", "scale"),
        ("int_text", whole(), "A8", "F8", "scale"),
        ("int_date", whole(), "DATE11", "F8", "scale"),
        ("int_unknown", whole(), "WIDE9", "F8", "scale"),
        ("float_whole", real([1.0, 2.0]), "F5", "F8.2", "scale"),
        ("float_halves", real([0.5, 2.0]), "F5", "F5", "scale"),
        ("float_beyond", real([1e300, 2.0]), "F5", "F5", "scale"),
        (
            "float_decimals",
            real([1.0, 2.0]),
            "DOLLAR9.2",
            "DOLLAR9.2",
            "scale",
        ),
        ("date_plain", day(), "F8", "DATE11", "scale"),
        ("date_american", day(), "ADATE10", "ADATE10", "scale"),
        ("date_moment", day(), "DATETIME20", "DATE11", "scale"),
        (
            "moment_coarse",
            millis(),
            "DATETIME20",
            "DATETIME24.3",
            "scale",
        ),
        (
            "moment_fine",
            millis(),
            "DATETIME26.5",
            "DATETIME26.5",
            "scale",
        ),
        ("moment_other", second(), "YMDHMS19", "YMDHMS19", "scale"),
        ("moment_day", second(), "DATE11", "DATETIME20", "scale"),
        (
            "span_days",
            Column::durations([Some(90_000_000_000), Some(0)]),
            "DTIME12",
            "DTIME12",
            "scale",
        ),
        (
            "span_coarse",
            Column::durations([Some(1_500_000), Some(0)]),
            "TIME8",
            "TIME12.3",
            "scale",
        ),
        ("month", month(), "MOYR6", "MOYR6", "scale"),
        ("month_as_quarter", month(), "QYR6", "MOYR8", "scale"),
        (
            "quarter",
            Column::periods(Frequency::Quarter, [Some(1), Some(2)]),
            "QYR6",
            "QYR6",
            "scale",
        ),
        ("text_wide", text("a"), "A40", "A40", "nominal"),
        ("text_very_wide", text("a"), "A300", "A300", "nominal"),
        ("text_narrow", text("abc"), "A2", "A3", "nominal"),
        ("text_widest", text("a"), "A32767", "A32767", "nominal"),
        ("text_beyond", text("a"), "A32768", "A1", "nominal"),
        ("text_none", text("a"), "A0", "A1", "nominal"),
        ("text_number", text("a"), "F8", "A1", "nominal"),
    ];
    let written = table(
        columns
            .iter()
            .map(|(name, column, carried, _, _)| {
                (
                    *name,
                    column.clone().with_entry(MetadataKey::Format, *carried),
                )
            })
            .collect(),
    );
    assert_eq!(
        sav_write::check(&written).expect("held"),
        Departures {
            datetimes: ["moment_coarse", "moment_fine", "moment_other", "moment_day"]
                .map(str::to_owned)
                .to_vec(),
            ..Departures::default()
        }
    );
    let read = written_and_read(&written);
    assert_columns(
        &read,
        columns
            .into_iter()
            .map(|(name, column, _, format, measure)| (name, shown(column, format, measure)))
            .collect(),
    );
}

#[test]
fn a_text_is_as_wide_as_its_longest_value_or_code() {
    let text = |first: &str| Column::strs([Some(first), Some("b"), Some("c")]);
    let labelled = |column: Column, pairs: &[(&str, &str)]| {
        column.with_entry(MetadataKey::ValueLabels, format_value_labels(pairs))
    };
    let missing = |column: Column, codes: &[&str]| {
        column.with_entry(MetadataKey::MissingCodes, format_json_strings(codes))
    };
    // A label for a code longer than every value, a missing code longer than every value,
    // and labels and missing codes of a text of eight bytes, which the dictionary holds
    // with the variable, and of nine, which it holds apart.
    let by_label = labelled(text("a"), &[("a", "first"), ("a longer code", "unused")]);
    let by_missing = missing(text("a"), &["n/a"]);
    let eight = missing(
        labelled(text("eight888"), &[("b", "second")]),
        &["12345678"],
    );
    let nine = missing(
        labelled(text("nine99999"), &[("b", "second")]),
        &["none", "-"],
    );
    let written = table(vec![
        ("by_label", by_label.clone()),
        ("by_missing", by_missing.clone()),
        ("eight", eight.clone()),
        ("nine", nine.clone()),
    ]);
    nothing_said(&written);
    // The labels and the missing values of a text of eight bytes stand with the variable,
    // and those of a wider text in records of their own.
    let apart = |column: &Column| {
        let sav =
            sav_write::write(&table(vec![("t", column.clone())]), Packing::Codes).expect("written");
        (has_extension(&sav, 21), has_extension(&sav, 22))
    };
    assert_eq!(apart(&eight), (false, false));
    assert_eq!(apart(&nine), (true, true));
    let read = written_and_read(&written);
    assert_columns(
        &read,
        vec![
            ("by_label", shown(by_label, "A13", "nominal")),
            ("by_missing", shown(by_missing, "A3", "nominal")),
            ("eight", shown(eight, "A8", "nominal")),
            ("nine", shown(nine, "A9", "nominal")),
        ],
    );
}

// ----- what a file holds otherwise than the frame -----

#[test]
fn each_departure_is_said_and_is_what_is_read_back() {
    let moment = 1_798_806_896_789_123;
    let (real, _) = Column::floats([Some(f64::INFINITY), Some(-f64::MAX), Some(2.5)]);
    let codes = |missing: &[&str]| {
        Column::ints([Some(1), Some(2), Some(3)])
            .with_entry(MetadataKey::MissingCodes, format_json_strings(missing))
    };
    let text_codes = |missing: &[&str]| {
        Column::strs([Some("a"), Some("b"), Some("c")])
            .with_entry(MetadataKey::MissingCodes, format_json_strings(missing))
    };
    let written = table(vec![
        ("by", Column::ints([Some(1), Some(2), Some(3)])),
        ("a name", Column::ints([Some(1), Some(2), Some(3)])),
        ("A_NAME", Column::ints([Some(1), Some(2), Some(3)])),
        ("real", real),
        (
            "beyond",
            Column::ints([Some(9_007_199_254_740_993), Some(i64::MIN), Some(1)]),
        ),
        ("text", Column::strs([Some("a"), None, Some("b  ")])),
        ("micro", Column::datetimes([Some(moment), Some(0), None])),
        (
            "long_span",
            Column::durations([Some(9_000_000_000_000_001), Some(1), None]),
        ),
        ("early", Column::dates([Some(-141_429), Some(0), None])),
        (
            "year",
            Column::periods(Frequency::Year, [Some(57), Some(-1), None]),
        ),
        (
            "daily",
            Column::periods(Frequency::Day, [Some(-141_428), Some(-141_429), None]),
        ),
        (
            "early_month",
            Column::periods(Frequency::Month, [Some(-4_648), Some(-4_646), None]),
        ),
        (
            "early_quarter",
            Column::periods(
                Frequency::Quarter,
                [Some(-1_550), Some(i64::MAX), Some(i64::MAX / 4)],
            ),
        ),
        (
            "described",
            Column::ints([Some(1), Some(2), Some(3)])
                .with_entry(MetadataKey::Label, "é".repeat(200)),
        ),
        (
            "dated",
            Column::dates([Some(1), Some(2), Some(3)]).with_entry(
                MetadataKey::ValueLabels,
                format_value_labels(&[("1", "the first day")]),
            ),
        ),
        (
            "coded",
            Column::ints([Some(1), Some(2), Some(3)]).with_entry(
                MetadataKey::ValueLabels,
                format_value_labels(&[("1", "one"), ("x", "not a code")]),
            ),
        ),
        (
            "long_code",
            Column::strs([Some("a"), Some("b"), Some("c")]).with_entry(
                MetadataKey::ValueLabels,
                format_value_labels(&[("a", "first"), ("x".repeat(32_768).as_str(), "no text")]),
            ),
        ),
        (
            "contrasted",
            Column::categories(
                vec!["a".to_owned(), "b".to_owned()],
                [Some(0), Some(1), None],
            )
            .expect("a category")
            .with_contrast(zeff_columns::Contrast::Sum),
        ),
        (
            "levelless",
            Column::categories(Vec::new(), [None, None, None]).expect("a category"),
        ),
        (
            "four_codes",
            Column::ints([Some(1), Some(2), Some(3)]).with_entry(
                MetadataKey::MissingCodes,
                format_json_strings(&["6", "7", "8", "9"]),
            ),
        ),
        (
            "code_in_use",
            Column::ints([Some(1), Some(2), Some(9)])
                .with_entry(MetadataKey::MissingCodes, format_json_strings(&["9"])),
        ),
        (
            "stata_codes",
            Column::ints([Some(1), Some(2), Some(3)])
                .with_entry(MetadataKey::MissingCodes, format_json_strings(&[".a"])),
        ),
        (
            "every_value_labelled",
            Column::ints([Some(1), Some(2), Some(1)])
                .with_entry(
                    MetadataKey::ValueLabels,
                    format_value_labels(&[("1", "one"), ("2", "two")]),
                )
                .with_entry(MetadataKey::Measure, "nominal"),
        ),
        (
            "every_text_labelled",
            Column::strs([Some("a"), Some("b"), Some("a")]).with_entry(
                MetadataKey::ValueLabels,
                format_value_labels(&[("a", "first"), ("b", "second")]),
            ),
        ),
        (
            "text_category",
            Column::categories(
                vec!["female".to_owned(), "male".to_owned()],
                [Some(0), None, Some(1)],
            )
            .expect("a category")
            .with_entry(
                MetadataKey::ValueLabels,
                format_value_labels(&[("f", "female"), ("m", "male")]),
            )
            .with_entry(MetadataKey::Format, "A1"),
        ),
        (
            "odd_label",
            Column::categories(
                vec!["a".to_owned(), "b".to_owned()],
                [Some(0), Some(1), None],
            )
            .expect("a category")
            .with_entry(
                MetadataKey::ValueLabels,
                format_value_labels(&[("1", "a"), ("5", "b"), ("x", "no code")]),
            ),
        ),
        (
            "odd_codes",
            Column::ints([Some(1), Some(2), Some(3)]).with_entry(
                MetadataKey::ValueLabels,
                format_value_labels(&[
                    ("1", "one"),
                    ("1.0", "one again"),
                    ("2", "two"),
                    ("inf", "endless"),
                    ("-1.7976931348623157e308", "the missing number"),
                ]),
            ),
        ),
        (
            "same_code",
            Column::ints([Some(1), Some(2), Some(3)]).with_entry(
                MetadataKey::ValueLabels,
                format_value_labels(&[("1", "one"), ("1.0", "one again")]),
            ),
        ),
        ("two_ranges", codes(&["5..6", "8..9"])),
        ("range_reversed", codes(&["9..7"])),
        ("range_and_two", codes(&["7..9", "11", "12"])),
        ("four_texts", text_codes(&["w", "x", "y", "z"])),
        ("long_text_code", text_codes(&["123456789"])),
        ("text_code_in_use", text_codes(&["c"])),
        (
            "repeated_labels",
            Column::ints([Some(1), Some(2), Some(1)])
                .with_entry(
                    MetadataKey::ValueLabels,
                    format_value_labels(&[("1", "same"), ("2", "same")]),
                )
                .with_entry(MetadataKey::Measure, "nominal"),
        ),
        (
            "some_values_labelled",
            Column::ints([Some(1), Some(2), Some(3)])
                .with_entry(
                    MetadataKey::ValueLabels,
                    format_value_labels(&[("1", "one"), ("2", "two")]),
                )
                .with_entry(MetadataKey::Measure, "ordinal"),
        ),
    ]);
    let own = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
    let counted = |pairs: &[(&str, usize)]| {
        pairs
            .iter()
            .map(|(name, n)| ((*name).to_owned(), *n))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        sav_write::check(&written).expect("held"),
        Departures {
            renamed: vec![
                ("by".to_owned(), "by_".to_owned()),
                ("a name".to_owned(), "a_name".to_owned()),
                ("A_NAME".to_owned(), "A_NAME_2".to_owned()),
            ],
            not_held: counted(&[("real", 2), ("early_quarter", 2)]),
            inexact: counted(&[("beyond", 2)]),
            missing_text: counted(&[("text", 1)]),
            blanks_lost: counted(&[("text", 1)]),
            datetimes: own(&["micro"]),
            moments_inexact: counted(&[("micro", 1), ("long_span", 1)]),
            out_of_calendar: counted(&[
                ("early", 1),
                ("daily", 1),
                ("early_month", 1),
                ("early_quarter", 1),
            ]),
            period_days: own(&["daily"]),
            period_years: own(&["year"]),
            labels_cut: own(&["described"]),
            value_labels_dropped: own(&[
                "dated",
                "coded",
                "long_code",
                "odd_label",
                "odd_codes",
                "same_code",
            ]),
            category_settings: own(&["contrasted"]),
            recoded: own(&["text_category"]),
            no_levels: own(&["levelless"]),
            missing_codes: own(&[
                "four_codes",
                "code_in_use",
                "stata_codes",
                "two_ranges",
                "range_reversed",
                "range_and_two",
                "four_texts",
                "long_text_code",
                "text_code_in_use",
            ]),
            read_as_category: own(&["every_value_labelled", "every_text_labelled"]),
            panel: false,
        }
    );
    let sav = sav_write::write(&written, Packing::Codes).expect("written");
    let read = sav_read::read(&sav, None).expect("read").table;
    assert_eq!(
        read.names()[..3],
        ["by_".to_owned(), "a_name".to_owned(), "A_NAME_2".to_owned()]
    );
    let column = |name: &str| read.column(name).expect("the column");
    let (real, _) = Column::floats([None, None, Some(2.5)]);
    assert_eq!(column("real"), &shown(real, "F8.2", "scale"));
    // A whole number beyond 2^53 is the nearest double, and a column with one that is still
    // beyond 2^53 as a double is read back as Float.
    let (beyond, _) = Column::floats([
        Some(9_007_199_254_740_992.0),
        Some(-9_223_372_036_854_775_808.0),
        Some(1.0),
    ]);
    assert_eq!(column("beyond"), &shown(beyond, "F20", "scale"));
    assert_eq!(
        column("text"),
        &shown(
            Column::strs([Some("a"), Some(""), Some("b")]),
            "A1",
            "nominal"
        )
    );
    // The microseconds of a moment of today are read back to the nearest the double holds.
    let back: Vec<Option<i64>> = column("micro")
        .as_datetimes()
        .map(Iterator::collect)
        .expect("datetimes");
    assert!(back[0].is_some_and(|t| t != moment && (t - moment).abs() <= 1));
    assert_eq!(back[1..], [Some(0), None]);
    assert_eq!(
        column("early"),
        &shown(
            Column::dates([Some(-141_429), Some(0), None]),
            "DATE11",
            "scale"
        )
    );
    assert_eq!(
        column("year"),
        &shown(Column::ints([Some(2027), Some(1969), None]), "F8", "scale")
    );
    assert_eq!(
        column("daily"),
        &shown(
            Column::dates([Some(-141_428), Some(-141_429), None]),
            "DATE11",
            "scale"
        )
    );
    // The month and the quarter before SPSS begins to count are read back, and a quarter
    // no calendar has is missing.
    assert_eq!(
        column("early_month"),
        &shown(
            Column::periods(Frequency::Month, [Some(-4_648), Some(-4_646), None]),
            "MOYR8",
            "scale"
        )
    );
    assert_eq!(
        column("early_quarter"),
        &shown(
            Column::periods(Frequency::Quarter, [Some(-1_550), None, None]),
            "QYR8",
            "scale"
        )
    );
    assert_eq!(
        column("long_code"),
        &shown(
            Column::strs([Some("a"), Some("b"), Some("c")]),
            "A1",
            "nominal"
        )
        .with_entry(
            MetadataKey::ValueLabels,
            format_value_labels(&[("a", "first")]),
        )
    );
    assert_eq!(
        column("described").metadata().get(MetadataKey::Label),
        Some("é".repeat(127).as_str())
    );
    assert_eq!(column("dated").metadata().value_labels(), None);
    assert_eq!(
        column("coded").metadata().value_labels(),
        Some(vec![("1".to_owned(), "one".to_owned())])
    );
    assert_eq!(
        column("contrasted").contrast(),
        Some(zeff_columns::Contrast::default())
    );
    assert_eq!(
        column("levelless"),
        &shown(Column::ints([None, None, None]), "F8", "nominal")
    );
    for name in [
        "four_codes",
        "code_in_use",
        "stata_codes",
        "two_ranges",
        "range_reversed",
        "range_and_two",
        "four_texts",
        "long_text_code",
        "text_code_in_use",
    ] {
        assert_eq!(
            column(name).metadata().get(MetadataKey::MissingCodes),
            None,
            "{name}"
        );
    }
    assert_eq!(column("code_in_use").n_missing(), 0);
    for name in ["every_value_labelled", "every_text_labelled"] {
        assert_eq!(column(name).ty(), ColumnType::Category, "{name}");
    }
    for name in ["repeated_labels", "some_values_labelled"] {
        assert_eq!(column(name).ty(), ColumnType::Int, "{name}");
    }
    assert_eq!(
        column("text_code_in_use"),
        &shown(
            Column::strs([Some("a"), Some("b"), Some("c")]),
            "A1",
            "nominal"
        )
    );
    // The levels of a category with text codes and a missing value are numbered from 1.
    assert_eq!(
        column("text_category"),
        &shown(
            Column::categories(
                vec!["female".to_owned(), "male".to_owned()],
                [Some(0), None, Some(1)],
            )
            .expect("a category"),
            "F8",
            "nominal"
        )
        .with_entry(
            MetadataKey::ValueLabels,
            format_value_labels(&[("1", "female"), ("2", "male")]),
        )
    );
    assert_eq!(
        column("odd_codes").metadata().value_labels(),
        Some(vec![
            ("1".to_owned(), "one".to_owned()),
            ("2".to_owned(), "two".to_owned())
        ])
    );
    assert_eq!(
        column("same_code").metadata().value_labels(),
        Some(vec![("1".to_owned(), "one".to_owned())])
    );
    // The codes of a category are kept where one label beside them is no number.
    assert_eq!(
        column("odd_label").metadata().value_labels(),
        Some(vec![
            ("1".to_owned(), "a".to_owned()),
            ("5".to_owned(), "b".to_owned())
        ])
    );
}

#[test]
fn a_panel_is_said_not_to_be_kept() {
    let frame = zeff_columns::FrameMetadata {
        panel: Some(("id".to_owned(), "year".to_owned())),
        ..zeff_columns::FrameMetadata::default()
    };
    let written = table(vec![
        ("id", Column::ints([Some(1), Some(1)])),
        ("year", Column::ints([Some(2026), Some(2027)])),
    ])
    .with_metadata(frame);
    assert_eq!(
        sav_write::check(&written).expect("held"),
        Departures {
            panel: true,
            ..Departures::default()
        }
    );
}

// ----- what a file cannot hold -----

#[test]
fn what_a_file_cannot_hold_is_refused_by_name() {
    let refused = |column: Column| {
        let table = table(vec![("x", Column::ints([Some(1), Some(2)])), ("y", column)]);
        let refusal = sav_write::check(&table).expect_err("refused");
        assert_eq!(
            sav_write::write(&table, Packing::Codes).expect_err("refused"),
            refusal
        );
        assert_eq!(
            sav_write::write(&table, Packing::Zlib).expect_err("refused"),
            refusal
        );
        refusal
    };
    assert_eq!(
        refused(Column::periods(Frequency::Week, [Some(1), None])),
        Refusal::Kind {
            column: "y".to_owned(),
            kind: "Period by week".to_owned()
        }
    );
    assert_eq!(
        refused(Column::periods(
            Frequency::FiscalYear { first_month: 4 },
            [Some(1), None]
        )),
        Refusal::Kind {
            column: "y".to_owned(),
            kind: "Period by fiscal year".to_owned()
        }
    );
    assert_eq!(
        refused(Column::strs([Some("a"), Some("b\0c")])),
        Refusal::Nul {
            column: "y".to_owned(),
            row: 2
        }
    );
    let long = "é".repeat(16_384);
    assert_eq!(
        refused(Column::strs([Some(long.as_str()), Some("b")])),
        Refusal::Text {
            column: "y".to_owned(),
            row: 1,
            length: 32_768
        }
    );
    // The longest text a file holds is held.
    let longest = "x".repeat(32_767);
    let read = written_and_read(&table(vec![(
        "y",
        Column::strs([Some(longest.as_str()), Some("b")]),
    )]));
    assert_eq!(
        read.column("y").expect("y"),
        &shown(
            Column::strs([Some(longest.as_str()), Some("b")]),
            "A32767",
            "nominal"
        )
    );
    assert_eq!(
        refused(
            Column::categories(vec!["é".repeat(128), "b".to_owned()], [Some(0), Some(1)])
                .expect("a category")
        ),
        Refusal::ValueLabel {
            column: "y".to_owned(),
            length: 256
        }
    );
    assert_eq!(
        refused(Column::ints([Some(1), Some(2)]).with_entry(
            MetadataKey::ValueLabels,
            format_value_labels(&[("1", "x".repeat(256).as_str())]),
        )),
        Refusal::ValueLabel {
            column: "y".to_owned(),
            length: 256
        }
    );
    // A row of more eights of bytes than a file counts: texts read 32,767 bytes wide, each
    // 130 records of 32 eights and one of a single eight.
    let wide = Table::new(
        (0..516_098)
            .map(|at| {
                (
                    format!("t{at}"),
                    Column::strs::<&str>([]).with_entry(MetadataKey::Format, "A32767"),
                )
            })
            .collect(),
    )
    .expect("the table builds");
    assert_eq!(
        sav_write::check(&wide).expect_err("refused"),
        Refusal::Wide {
            eights: 516_098 * 4_161,
            max: 2_147_483_647
        }
    );
    assert_eq!(
        sav_write::check(&wide.select(&(0..516_097).collect::<Vec<_>>())),
        Ok(Departures::default())
    );
    assert_eq!(
        refused(Column::strs([Some("a"), Some("b")]).with_entry(
            MetadataKey::ValueLabels,
            format_value_labels(&[("a", "é".repeat(128).as_str())]),
        )),
        Refusal::ValueLabel {
            column: "y".to_owned(),
            length: 256
        }
    );
    // A label of 255 bytes is held.
    let label = "x".repeat(255);
    let read = written_and_read(&table(vec![(
        "y",
        Column::ints([Some(1), Some(2)]).with_entry(
            MetadataKey::ValueLabels,
            format_value_labels(&[("1", label.as_str())]),
        ),
    )]));
    assert_eq!(
        read.column("y").expect("y").metadata().value_labels(),
        Some(vec![("1".to_owned(), label)])
    );
}

// ----- the names -----

#[test]
fn a_name_spss_cannot_hold_is_changed_the_least_that_makes_it_one() {
    let names = |given: &[&str]| {
        sav_write::spss_names(&given.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>())
    };
    assert_eq!(
        names(&[
            "x", "X", "x_2", "1st", "_y", "a b", "end.", "ALL", "with", "@at", "é", "É"
        ]),
        [
            "x", "X_2", "x_2_2", "v1st", "v_y", "a_b", "end_", "ALL_", "with_", "@at", "é", "É_2"
        ]
    );
    // A name is cut to 64 bytes between characters, and a number is put within the 64.
    let long = "n".repeat(63) + "éé";
    let cut = names(&[&long, &long, ""]);
    assert_eq!(cut, ["n".repeat(63), "n".repeat(62) + "_2", "v".to_owned()]);
}

#[test]
fn the_names_of_eight_bytes_in_the_dictionary_are_each_their_own() {
    // `V1` is a variable's own name, so the name made for a longer one is another.
    let written = table(vec![
        ("v1", Column::ints([Some(1)])),
        ("a_name_of_many_bytes", Column::ints([Some(2)])),
        ("é", Column::ints([Some(3)])),
        ("V3", Column::strs([Some("x".repeat(300))])),
        ("V5", Column::ints([Some(5)])),
    ]);
    nothing_said(&written);
    let read = written_and_read(&written);
    assert_eq!(read.names(), written.names());
    let whole = |name: &str| {
        read.column(name)
            .and_then(|c| c.as_ints().map(|v| v.collect::<Vec<_>>()))
    };
    assert_eq!(whole("v1"), Some(vec![Some(1)]));
    assert_eq!(whole("a_name_of_many_bytes"), Some(vec![Some(2)]));
    assert_eq!(whole("é"), Some(vec![Some(3)]));
    assert_eq!(whole("V5"), Some(vec![Some(5)]));
}

#[test]
fn a_span_before_nought_has_room_for_its_sign_and_a_microsecond_its_six_places() {
    let span = Column::durations([Some(-36 * 3_600_000_000), Some(3_600_000_000)]);
    let fine = Column::durations([Some(1), Some(3_600_000_000)]);
    // A sixty-fourth of a second, which a double of seconds holds to the last digit.
    let moment = Column::datetimes([Some(1_798_806_896_015_625), Some(0)]);
    let read = written_and_read(&table(vec![
        ("span", span.clone()),
        ("fine", fine.clone()),
        ("moment", moment.clone()),
    ]));
    assert_columns(
        &read,
        vec![
            ("span", shown(span, "TIME9", "scale")),
            ("fine", shown(fine, "TIME15.6", "scale")),
            ("moment", shown(moment, "DATETIME27.6", "scale")),
        ],
    );
}

#[test]
fn a_category_keeps_the_codes_and_the_missing_codes_it_was_read_with() {
    let answered = Column::categories(
        vec!["yes".to_owned(), "no".to_owned()],
        [Some(0), Some(1), None, Some(1)],
    )
    .expect("a category")
    .with_entry(
        MetadataKey::ValueLabels,
        format_value_labels(&[("1", "yes"), ("2", "no"), ("9", "refused")]),
    )
    .with_entry(MetadataKey::MissingCodes, format_json_strings(&["9"]));
    let written = table(vec![("answered", answered.clone())]);
    nothing_said(&written);
    let read = written_and_read(&written);
    assert_columns(&read, vec![("answered", shown(answered, "F8", "nominal"))]);
}

#[test]
fn what_says_nothing_or_the_same_in_another_order_is_the_same_file() {
    let bytes = |column: Column| {
        sav_write::write(&table(vec![("x", column)]), Packing::Codes).expect("written")
    };
    let number = || Column::ints([Some(1), Some(2)]);
    let short = || Column::strs([Some("a"), Some("b")]);
    let wide = || Column::strs([Some("a"), Some("a text of more than eight bytes")]);
    // An empty list of missing codes declares nothing.
    let nothing: &[&str] = &[];
    for column in [number(), short(), wide()] {
        let listed = column
            .clone()
            .with_entry(MetadataKey::MissingCodes, format_json_strings(nothing));
        assert_eq!(bytes(listed), bytes(column));
    }
    // The labels of values are written in the order of their codes, however they stand.
    let labelled = |column: Column, pairs: &[(&str, &str)]| {
        column.with_entry(MetadataKey::ValueLabels, format_value_labels(pairs))
    };
    for (column, first, second) in [
        (number(), "1", "2"),
        (short(), "a", "b"),
        (wide(), "a", "a text of more than eight bytes"),
    ] {
        assert_eq!(
            bytes(labelled(
                column.clone(),
                &[(second, "second"), (first, "first")]
            )),
            bytes(labelled(column, &[(first, "first"), (second, "second")])),
            "{first} and {second}"
        );
    }
    // A number is scale without a word, and a text is never scale.
    for column in [number(), short()] {
        let scale = column.clone().with_entry(MetadataKey::Measure, "scale");
        assert_eq!(bytes(scale), bytes(column));
    }
}

// ----- the bytes -----

/// The records of the variables of a `.sav`, in their order: the width of each (-1 for a
/// further eight of a text), whether it has a label, how many values it declares missing,
/// and its name of eight bytes.
fn variable_records(sav: &[u8]) -> Vec<(i32, bool, i32, String)> {
    let int = |at: usize| i32::from_le_bytes(sav[at..at + 4].try_into().expect("four"));
    let mut at = 176;
    let mut records = Vec::new();
    while int(at) == 2 {
        let (width, labelled, missing) = (int(at + 4), int(at + 8) == 1, int(at + 12));
        let name = String::from_utf8_lossy(&sav[at + 24..at + 32])
            .trim_end()
            .to_owned();
        at += 32;
        if labelled {
            at += 4 + (int(at) as usize).next_multiple_of(4);
        }
        at += 8 * missing.unsigned_abs() as usize;
        records.push((width, labelled, missing, name));
    }
    records
}

fn holds(bytes: &[u8], wanted: &[u8]) -> bool {
    bytes.windows(wanted.len()).any(|window| window == wanted)
}

/// Whether a file has the extension of a kind, whose content is counted in bytes.
fn has_extension(sav: &[u8], kind: i32) -> bool {
    let head: Vec<u8> = [7, kind, 1].iter().flat_map(|v| v.to_le_bytes()).collect();
    holds(sav, &head)
}

#[test]
fn a_text_wider_than_255_bytes_is_laid_out_in_records_of_255() {
    let written = table(vec![
        (
            "exact",
            Column::strs([Some("e".repeat(255))]).with_entry(MetadataKey::Label, "As wide as one"),
        ),
        (
            "wide",
            Column::strs([Some("w".repeat(600))])
                .with_entry(MetadataKey::Label, "Wider")
                .with_entry(MetadataKey::MissingCodes, format_json_strings(&["none"])),
        ),
        (
            "V2",
            Column::ints([Some(1)])
                .with_entry(MetadataKey::MissingCodes, format_json_strings(&["9"])),
        ),
    ]);
    nothing_said(&written);
    let sav = sav_write::write(&written, Packing::Codes).expect("written");
    let records = variable_records(&sav);
    // A record for each eight of a text after its first: 31 for a record of 255 bytes, and
    // 11 for the last of the wide text, of 96.
    let further = records.iter().filter(|(width, ..)| *width == -1).count();
    assert_eq!(further, 31 + 31 + 31 + 11);
    // The text of 255 bytes is one record. The wide one is three: the first has its name
    // and its label, and the others a name made for each, which is no variable's own.
    let named: Vec<(i32, bool, i32, &str)> = records
        .iter()
        .filter(|(width, ..)| *width != -1)
        .map(|(width, labelled, missing, name)| (*width, *labelled, *missing, name.as_str()))
        .collect();
    assert_eq!(
        named,
        vec![
            (255, true, 0, "EXACT"),
            (255, true, 0, "WIDE"),
            (255, false, 0, "V1"),
            (96, false, 0, "V3"),
            (0, false, 1, "V2"),
        ]
    );
    // The width of the wide text, in five digits, and of no other.
    let mut widths: Vec<u8> = [7, 14, 1, 12]
        .iter()
        .flat_map(|v: &i32| v.to_le_bytes())
        .collect();
    widths.extend_from_slice(b"WIDE=00600\0\t");
    assert!(holds(&sav, &widths));
    let read = written_and_read(&written);
    assert_eq!(read.column("wide").map(Column::ty), Some(ColumnType::Str));
}

/// One small file, laid out here by hand as the format has it.
#[test]
fn a_small_file_is_these_bytes() {
    let written = table(vec![
        (
            "n",
            Column::ints([Some(7), None, Some(1_000)])
                .with_entry(MetadataKey::Label, "Count")
                .with_entry(
                    MetadataKey::MissingCodes,
                    format_json_strings(&["lowest..-1", "99.5"]),
                ),
        ),
        (
            "g",
            Column::categories(
                vec!["a".to_owned(), "b".to_owned()],
                [Some(1), Some(0), None],
            )
            .expect("a category"),
        ),
        (
            "t",
            Column::strs([Some("ab"), Some(""), Some("abcdefghi")])
                .with_entry(
                    MetadataKey::ValueLabels,
                    format_value_labels(&[("ab", "two letters")]),
                )
                .with_entry(MetadataKey::MissingCodes, format_json_strings(&["none"])),
        ),
    ]);
    let mut e: Vec<u8> = Vec::new();
    let int = |e: &mut Vec<u8>, v: i32| e.extend(v.to_le_bytes());
    let text = |e: &mut Vec<u8>, t: &str, width: usize| {
        e.extend(t.as_bytes());
        e.extend(std::iter::repeat_n(b' ', width - t.len()));
    };
    // The header: 176 bytes.
    e.extend(b"$FL2");
    text(&mut e, "@(#) SPSS DATA FILE - Zeff", 60);
    int(&mut e, 2);
    int(&mut e, 4);
    int(&mut e, 1);
    int(&mut e, 0);
    int(&mut e, 3);
    e.extend(100f64.to_le_bytes());
    e.extend(b"01 Jan 7000:00:00");
    text(&mut e, "", 64);
    e.extend([0, 0, 0]);
    assert_eq!(e.len(), 176);
    // n: a number with a label, shown as F8.0, with a range and a value declared missing:
    // the two ends of the range, the lower an open one, then the value.
    let f8 = (5 << 16) | (8 << 8);
    for v in [2, 0, 1, -3, f8, f8] {
        int(&mut e, v);
    }
    text(&mut e, "N", 8);
    int(&mut e, 5);
    text(&mut e, "Count", 8);
    e.extend(f64::from_bits((-f64::MAX).to_bits() - 1).to_le_bytes());
    e.extend((-1f64).to_le_bytes());
    e.extend(99.5f64.to_le_bytes());
    // g: a number without one.
    for v in [2, 0, 0, 0, f8, f8] {
        int(&mut e, v);
    }
    text(&mut e, "G", 8);
    // t: a text of nine bytes, and the record of its second eight. What it declares missing
    // is not here: it is wider than eight bytes.
    let a9 = (1 << 16) | (9 << 8);
    for v in [2, 9, 0, 0, a9, a9] {
        int(&mut e, v);
    }
    text(&mut e, "T", 8);
    for v in [2, -1, 0, 0, 0, 0] {
        int(&mut e, v);
    }
    text(&mut e, "", 8);
    // The labels of g's values, and the variable they belong to, the second eight of a case.
    int(&mut e, 3);
    int(&mut e, 2);
    for (value, label) in [(1f64, "a"), (2f64, "b")] {
        e.extend(value.to_le_bytes());
        e.push(1);
        text(&mut e, label, 7);
    }
    for v in [4, 1, 2] {
        int(&mut e, v);
    }
    // The machine's whole numbers, and its three numbers of note.
    for v in [7, 3, 4, 8, 1, 0, 0, -1, 1, 1, 2, 65_001] {
        int(&mut e, v);
    }
    for v in [7, 4, 8, 3] {
        int(&mut e, v);
    }
    e.extend((-f64::MAX).to_le_bytes());
    e.extend(f64::MAX.to_le_bytes());
    e.extend(f64::from_bits((-f64::MAX).to_bits() - 1).to_le_bytes());
    // The cases, counted in 64 bits.
    for v in [7, 16, 8, 2] {
        int(&mut e, v);
    }
    e.extend(1i64.to_le_bytes());
    e.extend(3i64.to_le_bytes());
    // Each variable's level, width on the screen and side.
    for v in [7, 11, 4, 9, 3, 8, 1, 1, 8, 1, 1, 9, 0] {
        int(&mut e, v);
    }
    // The names, and the encoding.
    for v in [7, 13, 1, 11] {
        int(&mut e, v);
    }
    e.extend(b"N=n\tG=g\tT=t");
    for v in [7, 20, 1, 5] {
        int(&mut e, v);
    }
    e.extend(b"UTF-8");
    // The labels of the values of t, a text wider than eight bytes: its name, its width, and
    // for each label the value at that width and the label, each with its length before it.
    for v in [7, 21, 1, 41] {
        int(&mut e, v);
    }
    int(&mut e, 1);
    e.extend(b"t");
    int(&mut e, 9);
    int(&mut e, 1);
    int(&mut e, 9);
    text(&mut e, "ab", 9);
    int(&mut e, 11);
    e.extend(b"two letters");
    // What t declares missing: its name, how many values in one byte, and each in eight.
    for v in [7, 22, 1, 18] {
        int(&mut e, v);
    }
    int(&mut e, 1);
    e.extend(b"t");
    e.push(1);
    int(&mut e, 8);
    text(&mut e, "none", 8);
    int(&mut e, 999);
    int(&mut e, 0);
    // The cases: 7, b, "ab" and blanks; missing, a, blanks; 1000, missing, "abcdefgh" "i".
    e.extend([107, 102, 253, 254, 255, 101, 254, 254]);
    text(&mut e, "ab", 8);
    e.extend([253, 255, 253, 253, 0, 0, 0, 0]);
    e.extend(1000f64.to_le_bytes());
    text(&mut e, "abcdefgh", 8);
    text(&mut e, "i", 8);
    let sav = sav_write::write(&written, Packing::Codes).expect("written");
    assert_eq!(sav.len(), e.len());
    for (at, (got, expected)) in sav.iter().zip(&e).enumerate() {
        assert_eq!(got, expected, "byte {at}");
    }
    // The `.zsav` has the same dictionary but for its name, its layout and its packing, then
    // the list of its one block.
    let zsav = sav_write::write(&written, Packing::Zlib).expect("written");
    let dictionary = e.len() - 48;
    let mut head = e[..dictionary].to_vec();
    head[3] = b'3';
    head[64] = 3;
    head[72] = 2;
    assert_eq!(zsav[..dictionary], head[..]);
    let long = |at: usize| i64::from_le_bytes(zsav[at..at + 8].try_into().expect("eight"));
    let short = |at: usize| i32::from_le_bytes(zsav[at..at + 4].try_into().expect("four"));
    let trailer = long(dictionary + 8) as usize;
    assert_eq!(long(dictionary), dictionary as i64);
    assert_eq!(long(dictionary + 16), 48);
    assert_eq!(zsav.len(), trailer + 48);
    assert_eq!(long(trailer), -100);
    assert_eq!(long(trailer + 8), 0);
    assert_eq!(short(trailer + 16), 0x3f_f000);
    assert_eq!(short(trailer + 20), 1);
    assert_eq!(long(trailer + 24), dictionary as i64);
    assert_eq!(long(trailer + 32), dictionary as i64 + 24);
    assert_eq!(short(trailer + 40), 48);
    assert_eq!(short(trailer + 44) as usize, trailer - dictionary - 24);
    let mut unpacked = Vec::new();
    std::io::Read::read_to_end(
        &mut flate2::read::ZlibDecoder::new(&zsav[dictionary + 24..trailer]),
        &mut unpacked,
    )
    .expect("the block unpacks");
    assert_eq!(unpacked, e[dictionary..]);
}

#[test]
fn a_table_without_rows_or_without_columns_is_a_file() {
    let no_rows = table(vec![
        ("id", Column::ints([])),
        ("name", Column::strs::<&str>([])),
    ]);
    nothing_said(&no_rows);
    let read = written_and_read(&no_rows);
    assert_eq!(read.rows(), 0);
    assert_eq!(read.names(), no_rows.names());
    assert_eq!(read.column("name").map(Column::ty), Some(ColumnType::Str));
    let nothing = Table::new(Vec::new()).expect("the table of nothing");
    let read = written_and_read(&nothing);
    assert_eq!((read.rows(), read.n_cols()), (0, 0));
}

/// Cases of more bytes than one block of a `.zsav` unpacks to.
#[test]
fn a_file_of_several_blocks_is_read_back() {
    let rows = 300_000usize;
    // Numbers that no code of one byte stands for, so that each takes nine bytes.
    let (x, _) = Column::floats((0..rows).map(|row| Some(row as f64 * 1.000_001 + 0.5)));
    let written = table(vec![
        ("x", x.clone()),
        (
            "y",
            Column::ints((0..rows).map(|row| Some(row as i64 * 7_919))),
        ),
    ]);
    let zsav = sav_write::write(&written, Packing::Zlib).expect("written");
    let blocks = i32::from_le_bytes(
        zsav[zsav.len() - 24 * 2 - 4..zsav.len() - 24 * 2]
            .try_into()
            .expect("four"),
    );
    assert_eq!(blocks, 2, "the cases fill two blocks");
    // The first block is the cases of the `.sav` packed by zlib at level 6: where the cases
    // begin, where the block lies, and the two sizes stand in the list after the blocks.
    let sav = sav_write::write(&written, Packing::Codes).expect("written");
    let entry = &zsav[zsav.len() - 48..zsav.len() - 24];
    let long = |bytes: &[u8]| i64::from_le_bytes(bytes.try_into().expect("eight")) as usize;
    let int = |bytes: &[u8]| i32::from_le_bytes(bytes.try_into().expect("four")) as usize;
    let (cases_at, packed_at) = (long(&entry[..8]), long(&entry[8..16]));
    let (unpacked, packed) = (int(&entry[16..20]), int(&entry[20..]));
    assert_eq!(unpacked, 0x3f_f000);
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(6));
    std::io::Write::write_all(&mut encoder, &sav[cases_at..cases_at + unpacked])
        .expect("writing to memory");
    assert_eq!(
        encoder.finish().expect("writing to memory"),
        zsav[packed_at..packed_at + packed]
    );
    let read = sav_read::read(&zsav, None).expect("read").table;
    assert_eq!(read.column("x").expect("x"), &shown(x, "F8.2", "scale"));
    assert_eq!(read.rows(), rows);
}

// ----- tables drawn at random -----

/// A text of the characters a value may hold: letters, digits, blanks within, and
/// characters of two, three and four bytes.
fn a_text(most: usize) -> impl Strategy<Value = String> {
    proptest::collection::vec(
        prop_oneof![
            8 => proptest::char::range('a', 'z'),
            2 => proptest::char::range('0', '9'),
            1 => Just(' '),
            1 => Just('é'),
            1 => Just('€'),
            1 => Just('😀'),
        ],
        0..=most,
    )
    .prop_map(|chars| {
        let text: String = chars.into_iter().collect();
        text.trim_end_matches(' ').to_owned()
    })
}

/// A column that a file holds as the frame does, of so many rows, with what the reader
/// says of it when it is read back: its format and its level, and with a label or none.
fn a_column(rows: usize) -> impl Strategy<Value = Column> {
    (a_bare_column(rows), proptest::option::of(a_text(40))).prop_map(|(column, label)| match label
        .filter(|label| !label.is_empty())
    {
        Some(label) => column.with_entry(MetadataKey::Label, label),
        None => column,
    })
}

fn a_bare_column(rows: usize) -> impl Strategy<Value = Column> {
    let some = |values: BoxedStrategy<i64>| {
        proptest::collection::vec(proptest::option::weighted(0.85, values), rows)
    };
    let whole = prop_oneof![
        -99i64..=151,
        -1_000i64..1_000,
        any::<i32>().prop_map(i64::from),
        -(1i64 << 53)..=(1i64 << 53),
    ]
    .boxed();
    // Milliseconds from the year 1600 to the year 4000, which a double of seconds holds.
    let millis = (-11_676_096_000_000i64..64_060_588_800_000).boxed();
    prop_oneof![
        some(whole).prop_map(|values| {
            let widest = values
                .iter()
                .flatten()
                .map(|v| v.to_string().len())
                .max()
                .unwrap_or(1)
                .max(8);
            shown(Column::ints(values), &format!("F{widest}"), "scale")
        }),
        proptest::collection::vec(
            proptest::option::weighted(
                0.85,
                prop_oneof![
                    any::<f64>().prop_filter("a number a file holds", |x| x.is_finite()
                        && *x != -f64::MAX),
                    (-200i32..200).prop_map(f64::from),
                    (-2_000i32..2_000).prop_map(|x| f64::from(x) / 8.0),
                ]
            ),
            rows
        )
        .prop_map(|values| shown(Column::floats(values).0, "F8.2", "scale")),
        (1usize..5)
            .prop_flat_map(|kind| a_text([3, 8, 40, 300, 600][kind]))
            .prop_flat_map(move |longest| {
                proptest::collection::vec(a_text(longest.chars().count().min(12)), rows).prop_map(
                    move |mut values| {
                        if let Some(first) = values.first_mut() {
                            first.clone_from(&longest);
                        }
                        let width = values.iter().map(String::len).max().unwrap_or(0).max(1);
                        shown(
                            Column::strs(values.into_iter().map(Some)),
                            &format!("A{width}"),
                            "nominal",
                        )
                    },
                )
            }),
        (1usize..6, any::<bool>()).prop_flat_map(move |(levels, ordered)| {
            proptest::collection::vec(proptest::option::weighted(0.85, 0..levels as i32), rows)
                .prop_map(move |codes| {
                    let labels: Vec<String> =
                        (0..levels).map(|at| format!("level {at} é")).collect();
                    let pairs: Vec<(String, String)> = labels
                        .iter()
                        .enumerate()
                        .map(|(at, label)| ((at + 1).to_string(), label.clone()))
                        .collect();
                    shown(
                        Column::categories(labels, codes)
                            .expect("a category")
                            .with_ordered(ordered),
                        "F8",
                        if ordered { "ordinal" } else { "nominal" },
                    )
                    .with_entry(MetadataKey::ValueLabels, format_value_labels(&pairs))
                })
        }),
        proptest::collection::vec(
            proptest::option::weighted(0.85, -141_428i32..2_932_896),
            rows
        )
        .prop_map(|days| shown(Column::dates(days), "DATE11", "scale")),
        some(millis.clone()).prop_map(|values| {
            let micros: Vec<Option<i64>> =
                values.into_iter().map(|v| v.map(|v| v * 1_000)).collect();
            let format = if micros.iter().flatten().all(|v| v % 1_000_000 == 0) {
                "DATETIME20"
            } else {
                "DATETIME24.3"
            };
            shown(Column::datetimes(micros), format, "scale")
        }),
        some((-360_000_000i64..360_000_000).boxed()).prop_map(|values| {
            let micros: Vec<Option<i64>> =
                values.into_iter().map(|v| v.map(|v| v * 1_000)).collect();
            let hours = micros
                .iter()
                .flatten()
                .map(|v| (v.abs() / 3_600_000_000).to_string().len().max(2) + usize::from(*v < 0))
                .max()
                .unwrap_or(2);
            let format = if micros.iter().flatten().all(|v| v % 1_000_000 == 0) {
                format!("TIME{}", hours + 6)
            } else {
                format!("TIME{}.3", hours + 10)
            };
            shown(Column::durations(micros), &format, "scale")
        }),
        some((-4_646i64..24_000).boxed()).prop_map(|months| shown(
            Column::periods(Frequency::Month, months),
            "MOYR8",
            "scale"
        )),
        some((-1_548i64..8_000).boxed()).prop_map(|quarters| shown(
            Column::periods(Frequency::Quarter, quarters),
            "QYR8",
            "scale"
        )),
    ]
}

fn a_table() -> impl Strategy<Value = Table> {
    (0usize..40, 1usize..7)
        .prop_flat_map(|(rows, columns)| proptest::collection::vec(a_column(rows), columns))
        .prop_map(|columns| {
            Table::new(
                columns
                    .into_iter()
                    .enumerate()
                    .map(|(at, column)| (format!("column_{at}"), column))
                    .collect(),
            )
            .expect("the table builds")
        })
}

fn cases() -> ProptestConfig {
    let multiplier = std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .unwrap_or(1);
    ProptestConfig::with_cases(64 * multiplier)
}

proptest! {
    #![proptest_config(cases())]

    /// A table of the kinds a file holds as the frame does is read back as it was written,
    /// from a `.sav` and from a `.zsav`, and the writer says nothing of it but that its
    /// datetimes are clock times in UTC.
    #[test]
    fn a_table_is_read_back_as_it_was_written(written in a_table()) {
        let said = sav_write::check(&written).expect("held");
        let datetimes: Vec<String> = written
            .columns()
            .filter(|(_, column)| column.ty() == ColumnType::DateTime)
            .map(|(name, _)| name.clone())
            .collect();
        prop_assert_eq!(said, Departures { datetimes, ..Departures::default() });
        let read = written_and_read(&written);
        prop_assert_eq!(read.names(), written.names());
        for ((name, before), (_, after)) in written.columns().zip(read.columns()) {
            prop_assert_eq!(before, after, "{}", name);
        }
    }

    /// Any moment and any span is read back as near as a double of seconds holds it, a part
    /// in 2^52 of its size, and exactly where the writer does not say otherwise.
    #[test]
    fn a_moment_is_read_back_exactly_unless_the_writer_says_not(
        moments in proptest::collection::vec(-12_000_000_000_000_000i64..64_000_000_000_000_000, 1..20),
        spans in proptest::collection::vec(any::<i64>().prop_map(|v| v / 1_024), 20),
    ) {
        let spans = &spans[..moments.len()];
        let written = table(vec![
            ("moment", Column::datetimes(moments.iter().copied().map(Some))),
            ("span", Column::durations(spans.iter().copied().map(Some))),
        ]);
        let said = sav_write::check(&written).expect("held");
        let sav = sav_write::write(&written, Packing::Codes).expect("written");
        let read = sav_read::read(&sav, None).expect("read").table;
        let back: Vec<Option<i64>> = read.column("moment").and_then(|c| c.as_datetimes().map(Iterator::collect)).expect("datetimes");
        let spans_back: Vec<Option<i64>> = read.column("span").and_then(|c| c.as_durations().map(Iterator::collect)).expect("durations");
        let mut inexact = [0usize; 2];
        for (row, moment) in moments.iter().enumerate() {
            let got = back[row].expect("a moment");
            let from_1582 = (moment + 141_428 * 86_400_000_000) as f64;
            prop_assert!((got - moment).abs() as f64 <= 1.0 + from_1582 * 2.3e-16, "{} read as {}", moment, got);
            inexact[0] += usize::from(got != *moment);
            let got = spans_back[row].expect("a span");
            let span = spans[row];
            prop_assert!((got - span).abs() as f64 <= 1.0 + span.abs() as f64 * 2.3e-16, "{} read as {}", span, got);
            inexact[1] += usize::from(got != span);
        }
        let counted = |name: &str| said.moments_inexact.iter().find(|(n, _)| n == name).map_or(0, |(_, n)| *n);
        prop_assert_eq!(counted("moment"), inexact[0]);
        prop_assert_eq!(counted("span"), inexact[1]);
    }
}
