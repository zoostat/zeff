//! Every page of the language, compiled into the engine (open decision #211, item 8; release
//! 0.10.0, step 44g). The pages are Markdown files in `crates/zeff-engine/language_pages/`;
//! `order.txt` there gives their order. A test keeps this list and the folder the same.

/// The pages in the order `zeff help language` lists them: a line for each, the name of its
/// file without `.md` and the page's name.
pub const ORDER: &str = include_str!("../language_pages/order.txt");

/// Each page: the name of its file without `.md`, and its text.
pub const PAGES: &[(&str, &str)] = &[
    (
        "values-and-types",
        include_str!("../language_pages/values-and-types.md"),
    ),
    (
        "missing-values",
        include_str!("../language_pages/missing-values.md"),
    ),
    (
        "names-and-let",
        include_str!("../language_pages/names-and-let.md"),
    ),
    ("operators", include_str!("../language_pages/operators.md")),
    (
        "text-and-dates",
        include_str!("../language_pages/text-and-dates.md"),
    ),
    (
        "lists-records-and-mappings",
        include_str!("../language_pages/lists-records-and-mappings.md"),
    ),
    (
        "frames-and-variables",
        include_str!("../language_pages/frames-and-variables.md"),
    ),
    (
        "categories-and-labels",
        include_str!("../language_pages/categories-and-labels.md"),
    ),
    (
        "if-else-and-case",
        include_str!("../language_pages/if-else-and-case.md"),
    ),
    ("for-loops", include_str!("../language_pages/for-loops.md")),
    (
        "functions-with-fn",
        include_str!("../language_pages/functions-with-fn.md"),
    ),
    (
        "map-filter-and-reduce",
        include_str!("../language_pages/map-filter-and-reduce.md"),
    ),
];
