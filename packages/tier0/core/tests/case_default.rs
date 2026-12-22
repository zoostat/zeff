//! The rows a `case` sends to its catch-all `_` because a condition was `NA` (Language
//! Reference, section 5.1; open decision #239, release 0.11.0, step 45a). The kernel of
//! `core` counts them and names the arms whose `NA` sent them on; here it is run on parts
//! given outright and held against the rule worked row by row.

use proptest::prelude::*;
use zeff_columns::Column;
use zeff_core::cases::{Chosen, Defaulted, Part, choose};
use zeff_core::value::Value;

/// The number of cases of a property run: the usual number, multiplied by
/// `ZEFF_PROPERTY_MULTIPLIER` when the nightly job sets it (testing handbook, section 2.2).
fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

/// A `case` over arms given outright: a condition, or none for the catch-all, and a value.
fn run(arms: &[(Option<Value>, Value)]) -> Chosen {
    let conditions: Vec<bool> = arms.iter().map(|(c, _)| c.is_some()).collect();
    choose(&conditions, |part| match part {
        Part::Condition(k) => arms[k].0.clone().ok_or("no condition".to_string()),
        Part::Value(k) => Ok(arms[k].1.clone()),
        Part::Arm(_) => Err("an arm is not a part to evaluate".to_string()),
    })
    .expect("the case gives a value")
}

fn bools(values: &[Option<bool>]) -> Value {
    Value::Column(Column::bools(values.iter().copied()))
}

fn text(value: &str) -> Value {
    Value::Str(value.to_string())
}

#[test]
fn the_rows_that_reach_the_catch_all_after_na_are_counted() {
    // wage > 30 over five rows, two of them with no wage.
    let chosen = run(&[
        (
            Some(bools(&[Some(true), None, Some(false), None, Some(true)])),
            text("high"),
        ),
        (None, text("low")),
    ]);
    assert_eq!(
        chosen.defaulted,
        Defaulted {
            rows: vec![1, 3],
            arms: vec![0]
        }
    );
    // The rule of section 5.1 stands: they have the value of `_`.
    let Value::Column(column) = &chosen.value else {
        panic!("a column");
    };
    let values: Vec<String> = (0..5)
        .map(|r| format!("{:?}", column.get(r).unwrap()))
        .collect();
    assert!(values[1].contains("low") && values[3].contains("low"));
    assert_eq!(chosen.unmatched, 0);
    assert!(chosen.warning().is_none());
}

#[test]
fn a_row_a_later_arm_takes_is_not_among_them() {
    // The second arm takes row 1, whose first condition was NA; the third arm is NA in
    // row 2, which had been false before.
    let chosen = run(&[
        (Some(bools(&[None, None, Some(false), None])), text("a")),
        (
            Some(bools(&[Some(false), Some(true), None, Some(false)])),
            text("b"),
        ),
        (None, text("c")),
    ]);
    assert_eq!(chosen.defaulted.rows, [0, 2, 3]);
    assert_eq!(chosen.defaulted.arms, [0, 1]);
}

#[test]
fn a_row_whose_condition_is_na_only_after_it_was_decided_is_not_counted() {
    let chosen = run(&[
        (Some(bools(&[Some(true), Some(false)])), text("a")),
        (Some(bools(&[None, Some(false)])), text("b")),
        (None, text("c")),
    ]);
    assert_eq!(chosen.defaulted, Defaulted::default());
}

#[test]
fn a_catch_all_that_leaves_the_row_missing_is_not_counted() {
    // `_ => NA`: the missing value stays missing.
    let chosen = run(&[
        (Some(bools(&[Some(true), None])), text("a")),
        (None, Value::Na),
    ]);
    assert_eq!(chosen.defaulted, Defaulted::default());
    // `_ => x`, where x is itself missing in the row.
    let chosen = run(&[
        (Some(bools(&[Some(true), None, None])), Value::Float(1.0)),
        (
            None,
            Value::Column(Column::floats([Some(5.0), None, Some(7.0)]).0),
        ),
    ]);
    assert_eq!(chosen.defaulted.rows, [2]);
}

#[test]
fn no_catch_all_no_count() {
    // The rows are NA and W0208 counts them, as before.
    let chosen = run(&[(Some(bools(&[Some(true), None])), text("a"))]);
    assert_eq!(chosen.defaulted, Defaulted::default());
    assert_eq!(chosen.unmatched, 1);
}

#[test]
fn one_condition_that_is_na_for_every_row() {
    // Before the first column, and after it.
    let chosen = run(&[
        (Some(Value::Na), text("a")),
        (Some(bools(&[Some(true), Some(false)])), text("b")),
        (None, text("c")),
    ]);
    assert_eq!(chosen.defaulted.rows, [1]);
    assert_eq!(chosen.defaulted.arms, [0]);
    let chosen = run(&[
        (Some(bools(&[Some(true), Some(false)])), text("b")),
        (Some(Value::Na), text("a")),
        (None, text("c")),
    ]);
    assert_eq!(chosen.defaulted.rows, [1]);
    assert_eq!(chosen.defaulted.arms, [1]);
}

#[test]
fn over_single_values() {
    let chosen = run(&[
        (Some(Value::Bool(false)), Value::Int(1)),
        (Some(Value::Na), Value::Int(2)),
        (None, Value::Int(3)),
    ]);
    assert_eq!(
        (chosen.value.clone(), chosen.by_rows),
        (Value::Int(3), false)
    );
    assert_eq!(
        chosen.defaulted,
        Defaulted {
            rows: vec![0],
            arms: vec![1]
        }
    );
    // No condition was NA, a true arm before the catch-all, or a catch-all that gives NA.
    for arms in [
        vec![
            (Some(Value::Bool(false)), Value::Int(1)),
            (None, Value::Int(3)),
        ],
        vec![
            (Some(Value::Na), Value::Int(1)),
            (Some(Value::Bool(true)), Value::Int(2)),
            (None, Value::Int(3)),
        ],
        vec![(Some(Value::Na), Value::Int(1)), (None, Value::Na)],
    ] {
        assert_eq!(run(&arms).defaulted, Defaulted::default());
    }
}

#[test]
fn the_words_of_the_warning() {
    let by_rows = run(&[
        (Some(bools(&[Some(true), None, None])), text("high")),
        (None, text("low")),
    ]);
    assert!(by_rows.defaulted_warning(&[], "wage > 30").is_some());
    let said = |chosen: &Chosen, names: &[&str]| {
        let names: Vec<String> = names.iter().map(|n| n.to_string()).collect();
        let warning = chosen.defaulted_warning(&names, "wage > 30").unwrap();
        assert_eq!(warning.code, "W0214");
        format!("{}\n{}", warning.message, warning.help.join(" "))
    };
    let mut all = String::new();
    for names in [
        &[][..],
        &["wage"][..],
        &["wage", "hours"][..],
        &["a", "b", "c"][..],
    ] {
        all.push_str(&said(&by_rows, names));
        all.push_str("\n\n");
    }
    let one_row = run(&[
        (Some(bools(&[Some(true), None])), text("high")),
        (None, text("low")),
    ]);
    all.push_str(&said(&one_row, &["wage"]));
    all.push_str("\n\n");
    let two_arms = run(&[
        (Some(bools(&[None, Some(false)])), text("a")),
        (Some(bools(&[Some(false), None])), text("b")),
        (None, text("c")),
    ]);
    all.push_str(&said(&two_arms, &[]));
    all.push_str("\n\n");
    let single = run(&[(Some(Value::Na), Value::Int(1)), (None, Value::Int(3))]);
    all.push_str(&said(&single, &[]));
    all.push('\n');
    insta::assert_snapshot!("case_default_words", all);
    // Nothing to say where no row is among them.
    let none = run(&[(Some(bools(&[Some(true)])), text("a")), (None, text("b"))]);
    assert!(none.defaulted_warning(&[], "x").is_none());
}

/// A condition for every arm but the last, over the same rows.
fn conditions() -> impl Strategy<Value = (Vec<Vec<Option<bool>>>, Vec<bool>)> {
    (1usize..12, 1usize..5).prop_flat_map(|(rows, arms)| {
        (
            proptest::collection::vec(
                proptest::collection::vec(proptest::option::weighted(0.7, any::<bool>()), rows),
                arms,
            ),
            // Whether the catch-all gives a value in each row, or NA.
            proptest::collection::vec(any::<bool>(), rows),
        )
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(256)))]

    /// The rows counted are those the rule gives when it is worked row by row: the first arm
    /// whose condition is true takes the row, and a row that none takes goes to `_`. It is
    /// counted when one condition before was NA and `_` gives it a value.
    #[test]
    fn the_count_is_the_rule_worked_row_by_row((columns, filled) in conditions()) {
        let rows = filled.len();
        let mut arms: Vec<(Option<Value>, Value)> = columns
            .iter()
            .enumerate()
            .map(|(k, column)| (Some(bools(column)), Value::Int(k as i64)))
            .collect();
        arms.push((
            None,
            Value::Column(Column::ints(filled.iter().map(|f| f.then_some(-1)))),
        ));
        let chosen = run(&arms);
        let mut expected_rows = Vec::new();
        let mut expected_arms = Vec::new();
        for r in 0..rows {
            let taken = columns.iter().any(|column| column[r] == Some(true));
            let na: Vec<usize> = (0..columns.len()).filter(|k| columns[*k][r].is_none()).collect();
            if !taken && !na.is_empty() && filled[r] {
                expected_rows.push(r);
                for k in na {
                    if !expected_arms.contains(&k) {
                        expected_arms.push(k);
                    }
                }
            }
        }
        expected_arms.sort_unstable();
        prop_assert_eq!(&chosen.defaulted.rows, &expected_rows);
        prop_assert_eq!(&chosen.defaulted.arms, &expected_arms);
        prop_assert_eq!(chosen.unmatched, 0);
    }
}
