//! Every page of the language, compiled into the engine (open decision #211, item 8; release
//! 0.10.0, step 44g). The pages are Markdown files in `crates/zeff-engine/language_pages/`;
//! `order.txt` there gives their order. A test keeps this list and the folder the same.

/// The pages in the order `zeff help language` lists them: a line for each, the name of its
/// file without `.md` and the page's name.
pub const ORDER: &str = include_str!("../language_pages/order.txt");

/// Each page: the name of its file without `.md`, and its text. A build for the browser keeps
/// of the text its name, its Summary, and the functions and words it is found by, and the mark
/// of the whole, which travels in the help file (`crate::texts_apart`; open decision #481,
/// point 2).
pub const PAGES: &[(&str, &str)] = &[
    (
        "values-and-types",
        zeff_registry::text_apart!(
            "../language_pages/values-and-types.md",
            crate::language_pages::KEPT
        ),
    ),
    (
        "missing-values",
        zeff_registry::text_apart!(
            "../language_pages/missing-values.md",
            crate::language_pages::KEPT
        ),
    ),
    (
        "names-and-let",
        zeff_registry::text_apart!(
            "../language_pages/names-and-let.md",
            crate::language_pages::KEPT
        ),
    ),
    (
        "operators",
        zeff_registry::text_apart!(
            "../language_pages/operators.md",
            crate::language_pages::KEPT
        ),
    ),
    (
        "text-and-dates",
        zeff_registry::text_apart!(
            "../language_pages/text-and-dates.md",
            crate::language_pages::KEPT
        ),
    ),
    (
        "lists-records-and-mappings",
        zeff_registry::text_apart!(
            "../language_pages/lists-records-and-mappings.md",
            crate::language_pages::KEPT
        ),
    ),
    (
        "frames-and-variables",
        zeff_registry::text_apart!(
            "../language_pages/frames-and-variables.md",
            crate::language_pages::KEPT
        ),
    ),
    (
        "categories-and-labels",
        zeff_registry::text_apart!(
            "../language_pages/categories-and-labels.md",
            crate::language_pages::KEPT
        ),
    ),
    (
        "if-else-and-case",
        zeff_registry::text_apart!(
            "../language_pages/if-else-and-case.md",
            crate::language_pages::KEPT
        ),
    ),
    (
        "for-loops",
        zeff_registry::text_apart!(
            "../language_pages/for-loops.md",
            crate::language_pages::KEPT
        ),
    ),
    (
        "functions-with-fn",
        zeff_registry::text_apart!(
            "../language_pages/functions-with-fn.md",
            crate::language_pages::KEPT
        ),
    ),
    (
        "map-filter-and-reduce",
        zeff_registry::text_apart!(
            "../language_pages/map-filter-and-reduce.md",
            crate::language_pages::KEPT
        ),
    ),
    (
        "errors-and-attempt",
        zeff_registry::text_apart!(
            "../language_pages/errors-and-attempt.md",
            crate::language_pages::KEPT
        ),
    ),
    (
        "repeating-to-convergence",
        zeff_registry::text_apart!(
            "../language_pages/repeating-to-convergence.md",
            crate::language_pages::KEPT
        ),
    ),
    (
        "formulas",
        zeff_registry::text_apart!("../language_pages/formulas.md", crate::language_pages::KEPT),
    ),
    (
        "the-grammar-of-plots",
        zeff_registry::text_apart!(
            "../language_pages/the-grammar-of-plots.md",
            crate::language_pages::KEPT
        ),
    ),
    (
        "comments-and-sections",
        zeff_registry::text_apart!(
            "../language_pages/comments-and-sections.md",
            crate::language_pages::KEPT
        ),
    ),
    (
        "projects-scripts-and-seeds",
        zeff_registry::text_apart!(
            "../language_pages/projects-scripts-and-seeds.md",
            crate::language_pages::KEPT
        ),
    ),
];
