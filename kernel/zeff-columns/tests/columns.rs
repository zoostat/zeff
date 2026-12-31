//! Columns: the seven types, the Arrow types behind them, missing values, and the edge cases.

use arrow_schema::{DataType, TimeUnit};
use zeff_columns::{Column, ColumnError, ColumnType, Missing, Table, TableError, Value};

fn floats(values: &[Option<f64>]) -> (Column, usize) {
    Column::floats(values.iter().copied())
}

// ----- the Arrow types of the specification's table -----

#[test]
fn each_type_is_stored_as_the_specification_says() {
    let micros = DataType::Timestamp(TimeUnit::Microsecond, Some("UTC".into()));
    let dictionary = DataType::Dictionary(Box::new(DataType::Int32), Box::new(DataType::Utf8));
    let cases: Vec<(Column, ColumnType, DataType)> = vec![
        (
            Column::bools([Some(true)]),
            ColumnType::Bool,
            DataType::Boolean,
        ),
        (Column::ints([Some(1)]), ColumnType::Int, DataType::Int64),
        (floats(&[Some(1.0)]).0, ColumnType::Float, DataType::Float64),
        (
            Column::strs([Some("a")]),
            ColumnType::Str,
            DataType::LargeUtf8,
        ),
        (Column::dates([Some(0)]), ColumnType::Date, DataType::Date32),
        (Column::datetimes([Some(0)]), ColumnType::DateTime, micros),
        (
            Column::categories(vec!["a".into()], [Some(0)]).unwrap(),
            ColumnType::Category,
            dictionary,
        ),
    ];
    for (column, ty, arrow) in cases {
        assert_eq!(column.ty(), ty);
        assert_eq!(ty.arrow_type(), arrow, "{}", ty.name());
        assert_eq!(column.arrow_type(), arrow);
        assert_eq!(
            column.stored_arrow_type(),
            arrow,
            "the data really is stored as {arrow:?}"
        );
    }
}

#[test]
fn the_names_are_the_languages() {
    let names: Vec<&str> = [
        ColumnType::Bool,
        ColumnType::Int,
        ColumnType::Float,
        ColumnType::Str,
        ColumnType::Date,
        ColumnType::DateTime,
        ColumnType::Category,
    ]
    .iter()
    .map(|t| t.name())
    .collect();
    assert_eq!(
        names,
        [
            "Bool", "Int", "Float", "Str", "Date", "DateTime", "Category"
        ]
    );
}

// ----- missing values -----

#[test]
fn a_value_is_there_or_it_is_na() {
    let c = Column::ints([Some(1), None, Some(3), None]);
    assert_eq!((c.len(), c.n_missing(), c.n_valid()), (4, 2, 2));
    assert!(!c.is_na(0) && c.is_na(1) && !c.is_na(2) && c.is_na(3));
    assert!(!c.is_na(99), "beyond the end is not a missing value");
    assert_eq!(c.get(0), Some(Value::Int(1)));
    assert_eq!(c.get(1), Some(Value::Na));
    assert_eq!(c.get(4), None);
    assert_eq!(
        c.as_ints().unwrap().collect::<Vec<_>>(),
        [Some(1), None, Some(3), None]
    );
}

#[test]
fn no_nan_is_ever_stored() {
    let (c, converted) = floats(&[
        Some(1.0),
        Some(f64::NAN),
        Some(f64::INFINITY),
        Some(f64::NEG_INFINITY),
        None,
        Some(-f64::NAN),
        Some(-0.0),
    ]);
    assert_eq!(
        converted, 2,
        "the NaNs that became NA; an NA that was already NA is not counted"
    );
    assert_eq!(c.n_missing(), 3);
    let stored: Vec<Option<f64>> = c.as_floats().unwrap().collect();
    assert!(stored.iter().flatten().all(|v| !v.is_nan()));
    assert_eq!(stored[2], Some(f64::INFINITY));
    assert_eq!(stored[3], Some(f64::NEG_INFINITY));
    // -0.0 is kept as IEEE requires (section 4.1).
    assert_eq!(stored[6].unwrap().to_bits(), (-0.0_f64).to_bits());
}

#[test]
fn floats_at_the_extremes_are_exact() {
    let values = [f64::MAX, f64::MIN, f64::MIN_POSITIVE, 5e-324, 0.1, 1e308];
    let (c, converted) = floats(&values.map(Some));
    assert_eq!(converted, 0);
    for (stored, original) in c.as_floats().unwrap().zip(values) {
        assert_eq!(stored.unwrap().to_bits(), original.to_bits());
    }
}

#[test]
fn integers_at_the_extremes_are_exact() {
    let c = Column::ints([Some(i64::MIN), Some(i64::MAX), Some(0), Some(-1)]);
    assert_eq!(
        c.as_ints().unwrap().flatten().collect::<Vec<_>>(),
        [i64::MIN, i64::MAX, 0, -1]
    );
}

#[test]
fn text_keeps_unicode_and_tells_empty_from_missing() {
    let long = "x".repeat(200_000);
    let c = Column::strs([
        Some("café".to_string()),
        Some(String::new()),
        None,
        Some("日本語 😀".to_string()),
        Some(long.clone()),
    ]);
    assert_eq!(c.n_missing(), 1);
    assert_eq!(c.get(0), Some(Value::Str("café")));
    assert_eq!(c.get(1), Some(Value::Str("")), "an empty string is a value");
    assert_eq!(c.get(2), Some(Value::Na));
    assert_eq!(c.get(3), Some(Value::Str("日本語 😀")));
    assert_eq!(c.get(4), Some(Value::Str(&long)));
}

#[test]
fn dates_and_times() {
    let d = Column::dates([Some(0), Some(-1), Some(20_000), None]);
    assert_eq!(d.get(1), Some(Value::Date(-1)));
    assert_eq!(d.n_missing(), 1);
    let t = Column::datetimes([Some(0), Some(-1_000_000), Some(1_700_000_000_000_000), None]);
    assert_eq!(t.get(2), Some(Value::DateTime(1_700_000_000_000_000)));
    assert_eq!(t.n_missing(), 1);
}

#[test]
fn the_empty_one_row_and_all_missing_cases() {
    for ty in [
        ColumnType::Bool,
        ColumnType::Int,
        ColumnType::Float,
        ColumnType::Str,
        ColumnType::Date,
        ColumnType::DateTime,
        ColumnType::Category,
    ] {
        let empty = Column::missing(ty, 0);
        assert_eq!((empty.ty(), empty.len(), empty.n_missing()), (ty, 0, 0));
        assert!(empty.is_empty());
        let one = Column::missing(ty, 1);
        assert_eq!((one.len(), one.n_missing(), one.n_valid()), (1, 1, 0));
        let all = Column::missing(ty, 1000);
        assert_eq!((all.len(), all.n_missing()), (1000, 1000));
        assert!((0..1000).all(|i| all.get(i) == Some(Value::Na)));
        assert_eq!(all.stored_arrow_type(), ty.arrow_type());
    }
}

// ----- categories -----

#[test]
fn categories_keep_their_levels_in_order() {
    let levels = vec![
        "school".to_string(),
        "college".to_string(),
        "postgrad".to_string(),
    ];
    let c = Column::categories(levels, [Some(2), Some(0), None, Some(0)]).unwrap();
    assert_eq!(c.levels().unwrap(), ["school", "college", "postgrad"]);
    assert_eq!(
        c.as_codes().unwrap().collect::<Vec<_>>(),
        [Some(2), Some(0), None, Some(0)]
    );
    assert_eq!(
        c.as_labels().unwrap().collect::<Vec<_>>(),
        [Some("postgrad"), Some("school"), None, Some("school")]
    );
    assert_eq!(c.get(0), Some(Value::Category("postgrad")));
    assert_eq!(c.get(2), Some(Value::Na));
    assert_eq!(c.n_missing(), 1);
}

#[test]
fn a_level_that_is_never_used_is_still_a_level() {
    let c = Column::categories(
        vec!["a".into(), "b".into(), "unused".into()],
        [Some(0), Some(1)],
    )
    .unwrap();
    assert_eq!(c.levels().unwrap().len(), 3);
}

#[test]
fn bad_categories_are_refused() {
    assert_eq!(
        Column::categories(vec!["a".into(), "a".into()], [Some(0)]),
        Err(ColumnError::DuplicateLevel("a".into()))
    );
    assert_eq!(
        Column::categories(vec!["a".into()], [Some(0), Some(1)]),
        Err(ColumnError::CodeOutOfRange { code: 1, levels: 1 })
    );
    assert_eq!(
        Column::categories(vec!["a".into()], [Some(-1)]),
        Err(ColumnError::CodeOutOfRange {
            code: -1,
            levels: 1
        })
    );
    assert!(
        Column::categories(Vec::new(), [None, None]).is_ok(),
        "no levels and nothing but NA is fine"
    );
    assert!(Column::categories(Vec::new(), [Some(0)]).is_err());
}

// ----- typed access, slices, numeric values -----

#[test]
fn asking_for_the_wrong_type_gives_none_not_a_panic() {
    let c = Column::ints([Some(1)]);
    assert!(c.as_bools().is_none() && c.as_floats().is_none() && c.as_strs().is_none());
    assert!(c.as_dates().is_none() && c.as_datetimes().is_none());
    assert!(c.levels().is_none() && c.as_codes().is_none() && c.as_labels().is_none());
    assert!(Column::strs([Some("a")]).as_ints().is_none());
}

#[test]
fn a_slice_is_a_column_of_its_own() {
    let c = Column::ints([Some(1), None, Some(3), Some(4), None]);
    let s = c.slice(1, 3);
    assert_eq!(
        s.as_ints().unwrap().collect::<Vec<_>>(),
        [None, Some(3), Some(4)]
    );
    assert_eq!((s.len(), s.n_missing()), (3, 1));
    assert_eq!(c.slice(3, 100).len(), 2, "cut at the end");
    assert_eq!(c.slice(100, 3).len(), 0, "beyond the end is empty");
    assert_eq!(c.slice(0, 0).len(), 0);
    let cat = Column::categories(vec!["a".into(), "b".into()], [Some(1), None, Some(0)]).unwrap();
    assert_eq!(
        cat.slice(1, 2).as_labels().unwrap().collect::<Vec<_>>(),
        [None, Some("a")]
    );
}

#[test]
fn numeric_values_skip_na_and_count_them() {
    let (f, _) = floats(&[Some(1.5), None, Some(f64::INFINITY), Some(-2.0)]);
    let v = f.numeric_values().unwrap();
    assert_eq!(v.values, [1.5, f64::INFINITY, -2.0]);
    assert_eq!(v.missing, 1);

    let i = Column::ints([Some(2), None, Some(-7)])
        .numeric_values()
        .unwrap();
    assert_eq!((i.values, i.missing), (vec![2.0, -7.0], 1));

    // A Bool counts as 0 and 1: the share of true values is its mean (section 3.7).
    let b = Column::bools([Some(true), Some(false), None, Some(true)])
        .numeric_values()
        .unwrap();
    assert_eq!((b.values, b.missing), (vec![1.0, 0.0, 1.0], 1));

    let all_na = Column::missing(ColumnType::Float, 4)
        .numeric_values()
        .unwrap();
    assert_eq!((all_na.values.len(), all_na.missing), (0, 4));

    assert!(Column::strs([Some("a")]).numeric_values().is_none());
    assert!(Column::dates([Some(1)]).numeric_values().is_none());
}

#[test]
fn an_int_beyond_2_to_the_53_loses_exactness_as_a_float() {
    let big = (1_i64 << 53) + 1;
    let v = Column::ints([Some(big)]).numeric_values().unwrap().values[0];
    assert_ne!(v as i64, big, "section 3.7: exact only up to 2^53");
    assert_eq!(
        Column::ints([Some(1 << 53)])
            .numeric_values()
            .unwrap()
            .values[0] as i64,
        1 << 53
    );
}

// ----- tables -----

fn named(name: &str, c: Column) -> (String, Column) {
    (name.to_string(), c)
}

#[test]
fn a_table_holds_named_columns_of_one_length() {
    let t = Table::new(vec![
        named("a", Column::ints([Some(1), Some(2)])),
        named("b", Column::strs([Some("x"), None])),
    ])
    .unwrap();
    assert_eq!((t.rows(), t.n_cols()), (2, 2));
    assert_eq!(t.names(), ["a", "b"]);
    assert_eq!(t.column("b").unwrap().ty(), ColumnType::Str);
    assert_eq!(t.position("b"), Some(1));
    assert!(
        t.column("c").is_none() && t.column("A").is_none(),
        "names are case-sensitive"
    );
    assert_eq!(t.column_at(0).unwrap().ty(), ColumnType::Int);
    assert!(t.column_at(2).is_none());
}

#[test]
fn a_table_refuses_what_is_not_a_table() {
    assert_eq!(
        Table::new(vec![
            named("a", Column::ints([Some(1)])),
            named("a", Column::ints([Some(2)]))
        ]),
        Err(TableError::DuplicateName("a".into()))
    );
    assert_eq!(
        Table::new(vec![
            named("a", Column::ints([Some(1), Some(2)])),
            named("b", Column::ints([Some(1)]))
        ]),
        Err(TableError::LengthMismatch {
            name: "b".into(),
            expected: 2,
            found: 1
        })
    );
    // Names that differ only in case are two names here; the reader decides (section 3.6).
    assert!(
        Table::new(vec![
            named("a", Column::ints([Some(1)])),
            named("A", Column::ints([Some(2)]))
        ])
        .is_ok()
    );
}

/// A table of many columns reports the same fault first as a table of few: the first column,
/// in order, whose name an earlier one has or whose length is not the first column's.
#[test]
fn a_wide_table_reports_the_first_fault_as_a_narrow_one_does() {
    let build = |columns: usize, repeated: Option<usize>, short: Option<usize>| {
        Table::new(
            (0..columns)
                .map(|at| {
                    let name = if repeated == Some(at) {
                        "c0".to_owned()
                    } else {
                        format!("c{at}")
                    };
                    let rows = if short == Some(at) { 1 } else { 2 };
                    (name, Column::ints((0..rows).map(Some)))
                })
                .collect(),
        )
    };
    for columns in [3, 32, 33, 40, 500] {
        let last = columns - 1;
        assert_eq!(build(columns, None, None).unwrap().n_cols(), columns);
        assert_eq!(
            build(columns, Some(last), None).err(),
            Some(TableError::DuplicateName("c0".into()))
        );
        assert_eq!(
            build(columns, Some(1), Some(last)).err(),
            Some(TableError::DuplicateName("c0".into()))
        );
        assert_eq!(
            build(columns, Some(last), Some(1)).err(),
            Some(TableError::LengthMismatch {
                name: "c1".into(),
                expected: 2,
                found: 1
            })
        );
        // A column at fault in both ways is reported by its name.
        assert_eq!(
            build(columns, Some(last), Some(last)).err(),
            Some(TableError::DuplicateName("c0".into()))
        );
    }
    // The names of a wide table are looked up, not compared one with another, which took
    // 19 seconds for the 100,000 columns of a file in the released build, and takes longer in
    // this one. The names are of one length, as a file's often are, so that none is told
    // from another by its length alone.
    let named: Vec<(String, Column)> = (0..100_000)
        .map(|at| {
            (
                format!("a_longer_name_for_variable_{at:06}"),
                Column::ints([Some(1)]),
            )
        })
        .collect();
    let begun = std::time::Instant::now();
    assert_eq!(Table::new(named).unwrap().n_cols(), 100_000);
    assert!(
        begun.elapsed() < std::time::Duration::from_secs(10),
        "{:?}",
        begun.elapsed()
    );
}

#[test]
fn an_empty_table_and_a_table_of_empty_columns() {
    let none = Table::new(Vec::new()).unwrap();
    assert_eq!((none.rows(), none.n_cols()), (0, 0));
    let empty_columns = Table::new(vec![named("a", Column::missing(ColumnType::Int, 0))]).unwrap();
    assert_eq!((empty_columns.rows(), empty_columns.n_cols()), (0, 1));
}

#[test]
fn head_takes_the_first_rows() {
    let t = Table::new(vec![named("a", Column::ints((0..20).map(Some)))]).unwrap();
    let h = t.head(10);
    assert_eq!((h.rows(), h.column("a").unwrap().len()), (10, 10));
    assert_eq!(t.head(99).rows(), 20);
    assert_eq!(t.head(0).rows(), 0);
}

// ----- columns built from whole buffers -----

/// The rows that are `NA`, appended a run of rows at a time as a reader appends them.
fn missing_rows(runs: &[(usize, &[usize])]) -> Missing {
    let mut missing = Missing::new();
    for (rows, at) in runs {
        missing.append(*rows, at);
    }
    missing
}

/// The bytes of the Arrow file a one-column table is written as: two columns that give the
/// same bytes are the same column, the validity bitmap and the values under an `NA` included.
fn written(column: &Column) -> Vec<u8> {
    let table = Table::new(vec![("x".to_string(), column.clone())]).unwrap();
    zeff_columns::write_ipc(&table).unwrap()
}

#[test]
fn a_column_from_whole_buffers_is_the_column_built_value_by_value() {
    // Rows 1 and 4 of six are NA, given in two runs of three rows.
    let runs: [(usize, &[usize]); 2] = [(3, &[1]), (3, &[1])];
    let ints = Column::ints_from_parts(vec![7, 0, -2, 9, 0, 4], missing_rows(&runs));
    let one_by_one = Column::ints([Some(7), None, Some(-2), Some(9), None, Some(4)]);
    assert_eq!(ints, one_by_one);
    assert_eq!(written(&ints), written(&one_by_one));

    let (floats, nan) = Column::floats_from_parts(
        vec![0.5, 0.0, -0.0, f64::INFINITY, 0.0, 4.0],
        missing_rows(&runs),
    );
    let (one_by_one, _) = Column::floats([
        Some(0.5),
        None,
        Some(-0.0),
        Some(f64::INFINITY),
        None,
        Some(4.0),
    ]);
    assert_eq!(nan, 0);
    assert_eq!(floats, one_by_one);
    assert_eq!(written(&floats), written(&one_by_one));
    assert_eq!(floats.get(2), Some(Value::Float(-0.0)));
    assert!(matches!(floats.get(2), Some(Value::Float(x)) if x.is_sign_negative()));

    let strs = Column::strs_from_parts(
        "ab\u{e9}cd".to_string(),
        vec![0, 2, 2, 4, 5, 5, 6],
        missing_rows(&runs),
    )
    .unwrap();
    let one_by_one = Column::strs([Some("ab"), None, Some("\u{e9}"), Some("c"), None, Some("d")]);
    assert_eq!(strs, one_by_one);
    assert_eq!(written(&strs), written(&one_by_one));

    let dates = Column::dates_from_parts(vec![1, 0, 3, 4, 0, 6], missing_rows(&runs));
    let one_by_one = Column::dates([Some(1), None, Some(3), Some(4), None, Some(6)]);
    assert_eq!(dates, one_by_one);
    assert_eq!(written(&dates), written(&one_by_one));

    let times = Column::datetimes_from_parts(vec![1, 0, 3, 4, 0, 6], missing_rows(&runs));
    let one_by_one = Column::datetimes([Some(1), None, Some(3), Some(4), None, Some(6)]);
    assert_eq!(times, one_by_one);
    assert_eq!(times.ty(), ColumnType::DateTime);
    assert_eq!(written(&times), written(&one_by_one));
}

#[test]
fn a_column_from_whole_buffers_without_an_na_has_no_bitmap_either() {
    let ints = Column::ints_from_parts(vec![1, 2, 3], missing_rows(&[(3, &[])]));
    assert_eq!(
        written(&ints),
        written(&Column::ints([Some(1), Some(2), Some(3)]))
    );
    assert_eq!(ints.n_missing(), 0);
    let strs =
        Column::strs_from_parts("abc".to_string(), vec![0, 1, 1, 3], Missing::new()).unwrap();
    assert_eq!(
        written(&strs),
        written(&Column::strs([Some("a"), Some(""), Some("bc")]))
    );
    // No rows at all.
    let none = Column::ints_from_parts(Vec::new(), Missing::new());
    assert_eq!(none.len(), 0);
    assert_eq!(written(&none), written(&Column::ints(std::iter::empty())));
    let none = Column::strs_from_parts(String::new(), vec![0], Missing::new()).unwrap();
    assert_eq!(
        written(&none),
        written(&Column::strs(std::iter::empty::<Option<&str>>()))
    );
}

#[test]
fn the_rows_that_are_na_always_agree_with_the_values_in_number() {
    // Fewer rows said than there are values: the rest hold values.
    let ints = Column::ints_from_parts(vec![1, 0, 3, 4], missing_rows(&[(2, &[1])]));
    assert_eq!(ints, Column::ints([Some(1), None, Some(3), Some(4)]));
    // More rows said than there are values: the rows beyond the column are dropped, and a
    // column left with no NA has no bitmap.
    let ints = Column::ints_from_parts(vec![1, 2], missing_rows(&[(4, &[3])]));
    assert_eq!(written(&ints), written(&Column::ints([Some(1), Some(2)])));
    // A position that does not rise, or lies beyond its run, is passed over.
    let missing = missing_rows(&[(3, &[2, 1, 7])]);
    assert_eq!(missing.rows(), 3);
    let ints = Column::ints_from_parts(vec![1, 2, 0], missing);
    assert_eq!(ints, Column::ints([Some(1), Some(2), None]));
}

#[test]
fn a_nan_among_whole_buffers_is_na_as_everywhere() {
    let (floats, nan) =
        Column::floats_from_parts(vec![1.0, f64::NAN, 0.0, 4.0], missing_rows(&[(4, &[2])]));
    assert_eq!(nan, 1);
    assert_eq!(floats, Column::floats([Some(1.0), None, None, Some(4.0)]).0);
    assert_eq!(floats.n_missing(), 2);
}

#[test]
fn text_that_its_offsets_do_not_fit_is_no_column() {
    let text = || "ab\u{e9}".to_string();
    // Not from 0, falling, short of the text, past it, and inside the two bytes of a character.
    for offsets in [
        vec![1, 2, 4],
        vec![0, 2, 1, 4],
        vec![0, 2],
        vec![0, 2, 5],
        vec![0, 3, 4],
        vec![],
    ] {
        assert!(
            Column::strs_from_parts(text(), offsets.clone(), Missing::new()).is_none(),
            "{offsets:?}"
        );
    }
    assert!(Column::strs_from_parts(text(), vec![0, 2, 4], Missing::new()).is_some());
}
