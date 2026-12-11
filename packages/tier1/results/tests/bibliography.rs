//! The frame behind a table of references (open decision #135; release 0.10.0, step 27):
//! what `cite` keeps of each work, and the works read back from it, which is what `export`
//! writes a `.bib` or a `.ris` file from. `cite`, a package above, holds the files written;
//! this is the package's own test of the reading back (release 0.10.0, step 49a2).

use zeff_columns::Table as Columns;
use zeff_core::value::{Align, Behind, Frame, Table};
use zeff_registry::references::Work;
use zeff_results::bibliography::{COLUMNS, behind, works_behind};

fn works() -> Vec<Work> {
    vec![
        Work {
            key: "welch1947".to_string(),
            authors: vec!["Welch, B. L.".to_string()],
            year: Some("1947".to_string()),
            title: "The generalization of Student's problem when several different population variances are involved".to_string(),
            journal: Some("Biometrika".to_string()),
            volume: Some("34".to_string()),
            issue: Some("1-2".to_string()),
            pages: Some("28-35".to_string()),
            doi: Some("10.1093/biomet/34.1-2.28".to_string()),
            ..Work::default()
        },
        Work {
            key: "a_chapter".to_string(),
            authors: vec!["First, A.".to_string(), "Second, B.".to_string()],
            editors: vec!["Third, C.".to_string()],
            year: None,
            title: "A chapter".to_string(),
            edition: Some("2".to_string()),
            book: Some("A book".to_string()),
            book_editors: vec!["Fourth, D.".to_string(), "Fifth, E.".to_string()],
            publisher: Some("A press".to_string()),
            address: Some("Kolkata".to_string()),
            note: Some("in press".to_string()),
            url: Some("https://example.org/chapter".to_string()),
            ..Work::default()
        },
    ]
}

fn table_of(frame: Option<Box<Behind>>) -> Table {
    Table {
        behind: frame,
        title: "references".to_string(),
        columns: vec![("reference".to_string(), Align::Left)],
        rows: vec![vec!["Welch (1947)".to_string()]],
        more: Vec::new(),
        rules: Vec::new(),
        before: Vec::new(),
        after: Vec::new(),
    }
}

#[test]
fn the_works_behind_a_table_of_references_are_read_back_whole() {
    let table = table_of(behind(&works()));
    let frame = &table.behind.as_ref().unwrap().0.table;
    assert_eq!(frame.names(), COLUMNS);
    assert_eq!(frame.rows(), 2);
    // Several names share a cell, and a field a work lacks is `NA`.
    let cell = |name: &str, row: usize| -> Option<String> {
        frame
            .column(name)
            .unwrap()
            .as_strs()
            .unwrap()
            .nth(row)
            .unwrap()
            .map(str::to_string)
    };
    assert_eq!(cell("authors", 1).as_deref(), Some("First, A.; Second, B."));
    assert_eq!(cell("editors", 0), None);
    assert_eq!(cell("year", 1), None);
    assert_eq!(works_behind(&table), Some(works()));
}

#[test]
fn a_table_that_is_not_one_of_references_has_no_works_behind_it() {
    // No frame behind it.
    assert_eq!(works_behind(&table_of(None)), None);
    let whole = behind(&works()).unwrap().0;
    let columns: Vec<(String, zeff_columns::Column)> = whole
        .table
        .names()
        .iter()
        .map(|name| (name.clone(), whole.table.column(name).unwrap().clone()))
        .collect();
    let with = |columns: Vec<(String, zeff_columns::Column)>| -> Table {
        table_of(Some(Box::new(Behind(Frame::new(
            Columns::new(columns).unwrap(),
        )))))
    };
    assert_eq!(works_behind(&with(columns.clone())), Some(works()));
    // The fields in another order: a frame someone else made.
    let mut turned = columns.clone();
    turned.reverse();
    assert_eq!(works_behind(&with(turned)), None);
    // A field more, a field fewer, and a field under another name.
    let mut more = columns.clone();
    more.push(("abstract".to_string(), columns[4].1.clone()));
    assert_eq!(works_behind(&with(more)), None);
    assert_eq!(works_behind(&with(columns[..16].to_vec())), None);
    let mut renamed = columns.clone();
    renamed[16].0 = "identifier".to_string();
    assert_eq!(works_behind(&with(renamed)), None);
    // A field that is not text.
    let mut numbered = columns;
    numbered[3].1 = zeff_columns::Column::floats([Some(1947.0), None]).0;
    assert_eq!(works_behind(&with(numbered)), None);
}
