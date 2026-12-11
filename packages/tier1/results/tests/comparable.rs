//! What two fits must share to be read against each other (open decisions #188 and #189):
//! whether they were computed on the same observations, and what is said where they were
//! not. `report` and `coef_plot` of several fits print by these rules, and their tests hold
//! the sentences on the shipped data; these are the package's own tests of the rules
//! themselves, on small tables (release 0.10.0, step 49a2: the weekly mutation run showed
//! that nothing in this package or the packages it is tested with asked them).

mod common;

use common::{Options, fit_with};
use std::rc::Rc;
use zeff_columns::{Column, Table};
use zeff_core::value::Fit;
use zeff_results::comparable::{apart, one_frame};

fn floats(values: &[f64]) -> Column {
    Column::floats(values.iter().map(|v| Some(*v))).0
}

fn table(columns: Vec<(&str, Column)>) -> Table {
    Table::new(
        columns
            .into_iter()
            .map(|(n, c)| (n.to_string(), c))
            .collect(),
    )
    .unwrap()
}

const Y: [f64; 6] = [1.0, 2.1, 2.9, 4.2, 5.1, 5.8];
const X: [f64; 6] = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
const Z: [f64; 6] = [2.0, 1.0, 4.0, 3.0, 6.0, 5.0];

fn data() -> Table {
    table(vec![
        ("y", floats(&Y)),
        ("x", floats(&X)),
        ("z", floats(&Z)),
    ])
}

fn fit(table: &Table, text: &str) -> Rc<Fit> {
    fit_with(table, text, &Options::default())
}

/// A fit that does not keep its frame.
fn without_its_frame(fit: &Fit) -> Fit {
    let mut bare = fit.clone();
    bare.source = None;
    bare
}

#[test]
fn two_tables_of_the_same_values_are_one_frame() {
    // The same values held twice, as a frame read or filtered twice gives.
    let first = fit(&data(), "y ~ x");
    let again = fit(&data(), "y ~ x + z");
    assert!(!Rc::ptr_eq(
        &first.source.as_ref().unwrap().frame.table,
        &again.source.as_ref().unwrap().frame.table
    ));
    assert_eq!(one_frame(&first, &again), Some(true));
    // A variable added changes none of the variables the two share.
    let wider = data().with_column("w", floats(&[0.0; 6])).unwrap();
    let with_more = fit(&wider, "y ~ x + w");
    assert_eq!(one_frame(&first, &with_more), Some(true));
    assert_eq!(one_frame(&with_more, &first), Some(true));
}

#[test]
fn tables_that_differ_in_a_value_in_their_rows_or_in_every_name_are_not() {
    let first = fit(&data(), "y ~ x");
    // As many rows, and one value of a shared variable is another.
    let mut moved = Z;
    moved[4] = 6.5;
    let changed = data().with_column("z", floats(&moved)).unwrap();
    assert_eq!(one_frame(&first, &fit(&changed, "y ~ x")), Some(false));
    // Fewer rows, whose values are the first rows of the other.
    let shorter = table(vec![
        ("y", floats(&Y[..5])),
        ("x", floats(&X[..5])),
        ("z", floats(&Z[..5])),
    ]);
    assert_eq!(one_frame(&first, &fit(&shorter, "y ~ x")), Some(false));
    // No variable in common: nothing says the rows are the same ones, whether the tables
    // have as many rows or not.
    let other = table(vec![("u", floats(&Y)), ("v", floats(&X))]);
    assert_eq!(one_frame(&first, &fit(&other, "u ~ v")), Some(false));
    let other_and_shorter = table(vec![("u", floats(&Y[..5])), ("v", floats(&X[..5]))]);
    assert_eq!(
        one_frame(&first, &fit(&other_and_shorter, "u ~ v")),
        Some(false)
    );
    // A fit that does not keep its frame cannot be asked.
    assert_eq!(one_frame(&without_its_frame(&first), &first), None);
    assert_eq!(one_frame(&first, &without_its_frame(&first)), None);
}

#[test]
fn what_is_said_of_the_rows_of_two_fits() {
    let first = fit(&data(), "y ~ x");
    // On one frame and the same rows: nothing.
    let same = apart("(1)", "(2)", &first, &fit(&data(), "y ~ x + z"));
    assert_eq!((same.scales, same.rows), (None, None));
    // On another frame, which is said with the rows each used.
    let mut moved = Z;
    moved[4] = 6.5;
    let changed = data().with_column("z", floats(&moved)).unwrap();
    let another = apart("(1)", "(2)", &first, &fit(&changed, "y ~ x"));
    assert_eq!(
        another.rows.as_deref(),
        Some("fitted on another frame than (1): 6 rows, against 6 in (1)")
    );
    // Fits that do not keep their frames have their counts and no more: a line where the
    // counts differ, none where they agree.
    let shorter = table(vec![("y", floats(&Y[..5])), ("x", floats(&X[..5]))]);
    let (six, five) = (
        without_its_frame(&first),
        without_its_frame(&fit(&shorter, "y ~ x")),
    );
    assert_eq!((six.n, five.n), (6, 5));
    let fewer = apart("(1)", "(2)", &six, &five);
    assert_eq!(fewer.rows.as_deref(), Some("5 rows, against 6 in (1)"));
    assert_eq!(fewer.scales, None);
    assert_eq!(apart("(1)", "(2)", &six, &six.clone()).rows, None);
}
