//! A table of references and the files written from it (open decision #135; release 0.10.0,
//! step 27). `cite`, in the package `publish`, makes the table; the frame behind it holds
//! one row for a work and a column of text for each field of an entry, which is what
//! `to(table, Frame)` gives and what `export` writes a `.bib` or a `.ris` file from, whatever
//! form the table was printed in.

use zeff_columns::{Column, Table as Columns};
use zeff_core::value::{Behind, Frame, Table};
use zeff_registry::references::Work;

/// The fields of an entry that the frame behind a table of references keeps, each a column of
/// text; several names are joined by `; `, as a file of entries writes them.
pub const COLUMNS: [&str; 17] = [
    "key",
    "authors",
    "editors",
    "year",
    "title",
    "edition",
    "book",
    "book_editors",
    "journal",
    "volume",
    "issue",
    "pages",
    "publisher",
    "address",
    "note",
    "url",
    "doi",
];

/// The frame behind the table: one row for a work, a column of text for each field.
pub fn behind(works: &[Work]) -> Option<Box<Behind>> {
    let names = |names: &[String]| (!names.is_empty()).then(|| names.join("; "));
    let column = |of: &dyn Fn(&Work) -> Option<String>| Column::strs(works.iter().map(of));
    let columns: Vec<(String, Column)> = vec![
        ("key", column(&|w| Some(w.key.clone()))),
        ("authors", column(&|w| names(&w.authors))),
        ("editors", column(&|w| names(&w.editors))),
        ("year", column(&|w| w.year.clone())),
        ("title", column(&|w| Some(w.title.clone()))),
        ("edition", column(&|w| w.edition.clone())),
        ("book", column(&|w| w.book.clone())),
        ("book_editors", column(&|w| names(&w.book_editors))),
        ("journal", column(&|w| w.journal.clone())),
        ("volume", column(&|w| w.volume.clone())),
        ("issue", column(&|w| w.issue.clone())),
        ("pages", column(&|w| w.pages.clone())),
        ("publisher", column(&|w| w.publisher.clone())),
        ("address", column(&|w| w.address.clone())),
        ("note", column(&|w| w.note.clone())),
        ("url", column(&|w| w.url.clone())),
        ("doi", column(&|w| w.doi.clone())),
    ]
    .into_iter()
    .map(|(name, column)| (name.to_string(), column))
    .collect();
    Columns::new(columns)
        .ok()
        .map(|table| Box::new(Behind(Frame::new(table))))
}

/// The works of the frame behind a table of references, read back: what `export` writes a
/// `.bib` or a `.ris` file from. `None` for a table that is not one of `cite`.
pub fn works_behind(table: &Table) -> Option<Vec<Work>> {
    let frame = &table.behind.as_ref()?.0;
    let columns = &frame.table;
    if columns.names().len() != COLUMNS.len()
        || columns.names().iter().zip(COLUMNS).any(|(a, b)| a != b)
    {
        return None;
    }
    let text = |name: &str| -> Option<Vec<Option<String>>> {
        Some(
            columns
                .column(name)?
                .as_strs()?
                .map(|v| v.map(str::to_string))
                .collect(),
        )
    };
    let fields: Vec<Vec<Option<String>>> =
        COLUMNS.iter().map(|c| text(c)).collect::<Option<_>>()?;
    let names = |value: &Option<String>| -> Vec<String> {
        value
            .as_ref()
            .map_or(Vec::new(), |v| v.split("; ").map(str::to_string).collect())
    };
    Some(
        (0..columns.rows())
            .map(|row| {
                let at = |c: usize| fields[c][row].clone();
                Work {
                    key: at(0).unwrap_or_default(),
                    authors: names(&at(1)),
                    editors: names(&at(2)),
                    year: at(3),
                    title: at(4).unwrap_or_default(),
                    edition: at(5),
                    book: at(6),
                    book_editors: names(&at(7)),
                    journal: at(8),
                    volume: at(9),
                    issue: at(10),
                    pages: at(11),
                    publisher: at(12),
                    address: at(13),
                    note: at(14),
                    url: at(15),
                    doi: at(16),
                }
            })
            .collect(),
    )
}

/// The works as a BibTeX file or a RIS file has them, one after the other.
pub fn file_text(works: &[Work], bibtex: bool) -> String {
    works
        .iter()
        .map(|work| if bibtex { work.bibtex() } else { work.ris() })
        .collect::<Vec<_>>()
        .join("\n")
}
