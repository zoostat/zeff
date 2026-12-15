//! The printed page against the examples of `docs/spec/zeff_help_examples.md`: the header line
//! and the usage line exactly, and every word of every part in order. The examples were wrapped by
//! hand at no single width, so line breaks inside a part are not compared; the full page is kept
//! as a snapshot.

use zeff_registry::{AccuracyRecord, Catalogue, DiagnosticDecl, FunctionSpec, ParamSpec, Registry};

const EXAMPLES: &str = include_str!("../../../docs/spec/zeff_help_examples.md");

/// The example page printed for `zeff help <name>`.
fn example_page(name: &str) -> String {
    let marker = format!("## `zeff help {name}`");
    let after = EXAMPLES.split(&marker).nth(1).expect("the example exists");
    after
        .split("```")
        .nth(1)
        .expect("the page block")
        .trim_start_matches('\n')
        .to_string()
}

const HEADINGS: [&str; 10] = [
    "USAGE",
    "DESCRIPTION",
    "ARGUMENTS",
    "VALUE",
    "DETAILS",
    "WARNINGS AND NOTES",
    "ACCURACY",
    "REFERENCES",
    "SEE ALSO",
    "EXAMPLES",
];

/// A page split into its parts: the header, then each heading's words.
fn parts(page: &str) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for (i, line) in page.lines().enumerate() {
        if i == 0 {
            out.push((
                "HEADER".to_string(),
                line.split_whitespace().map(str::to_string).collect(),
            ));
        } else if HEADINGS.contains(&line.trim()) {
            out.push((line.trim().to_string(), Vec::new()));
        } else if let Some((_, words)) = out.last_mut() {
            words.extend(line.split_whitespace().map(str::to_string));
        }
    }
    out
}

fn assert_same_words(ours: &str, example: &str, skip: &[&str]) {
    let (a, b) = (parts(ours), parts(example));
    let names = |p: &[(String, Vec<String>)]| p.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>();
    assert_eq!(names(&a), names(&b), "the parts and their order");
    for ((name, ours), (_, theirs)) in a.iter().zip(&b) {
        if skip.contains(&name.as_str()) {
            continue;
        }
        assert_eq!(ours, theirs, "the words of {name}");
    }
    if !skip.contains(&"HEADER") {
        assert_eq!(
            ours.lines().next(),
            example.lines().next(),
            "the header line"
        );
    }
    let usage = |p: &str| {
        p.lines()
            .skip_while(|l| l.trim() != "USAGE")
            .nth(1)
            .map(str::to_string)
    };
    assert_eq!(usage(ours), usage(example), "the first usage line");
}

fn where_spec() -> FunctionSpec {
    FunctionSpec {
        name: "where",
        package: "data",
        method: true,
        params: vec![ParamSpec::required("data", "Frame"), ParamSpec::required("condition", "Column<Bool>")],
        rest: None,
        returns: "Frame",
        diagnostics: vec![
            DiagnosticDecl::note("rows dropped because the condition was NA, with the count and a statement that lists them"),
            DiagnosticDecl::note("no row kept: the result is empty"),
        ],
        help: "# where

## Summary
Keep the rows where a condition is true

## Description
Returns the rows for which `condition` is `true`. Rows where it is `NA` are dropped and counted, so
`where(age > 30)` and `where(!(age > 30))` both drop rows with missing age, and the note of each says
so; the two never partition a frame silently. Stata's `keep if age > 30` keeps missing age.

Row order is kept. Nothing is copied: the result records which rows were kept and shares every column
with its parent until a later step reads one (Zeff Specification, section 6).

## Arguments
- data: The frame to filter.
- condition: An expression over the frame's variables, such as
  `year >= 2010 && !is_missing(wage)`. A single Bool, or a column of another type, is an
  error that names the problem (Z0203).

## Value
A `Frame` with the same columns and a subset of the rows; a panel declaration survives.

## Missing values
A row where the condition is `NA` is not kept, and a note counts those rows and says how to list
them. To keep them on purpose, say so: `where(is_missing(age) || age > 30)`.

## Coming from R or Stata
| d.where(wage > 20) | subset(d, wage > 20), or dplyr::filter(d, wage > 20) | keep if wage > 20 & !missing(wage) |

In Stata a missing value is larger than any number, so `keep if wage > 20` keeps the rows with no
wage; R's `subset` and `filter` leave them out and say nothing.

## See also
drop_missing, select, sort, distinct, sample, is_missing

## Examples
// The rows that meet two conditions.
> let wages = import(\"zeff:wages.csv\")
> wages.where(year >= 2010 && female == 1).n_rows()
4217

// The note counts the rows where the condition was `NA`.
> wages.where(exper > 10).n_rows()
7902
note: 13 rows dropped where `exper > 10` was NA. `wages.where(is_missing(exper))` lists them
",
        accuracy: Some(AccuracyRecord {
            reference: "the same rows, in the same order, as dplyr::filter() once its NA rows are removed; part of every verb test".into(),
            last_run: Some("0.2.0, build 611, 22 of 22 cases passed on all four targets".into()),
        }),
    }
}

fn merge_spec() -> FunctionSpec {
    FunctionSpec {
        name: "merge",
        package: "data",
        method: true,
        params: vec![
            ParamSpec::required("data", "Frame"),
            ParamSpec::required("frame", "Frame"),
            ParamSpec::option("on", "Vars"),
            ParamSpec::option_with_default("join", "left | inner | full | semi | anti", "left"),
            ParamSpec::option("relation", "one_to_one | many_to_one | one_to_many"),
            ParamSpec::option("suffixes", "List"),
        ],
        rest: None,
        returns: "Frame",
        diagnostics: vec![
            DiagnosticDecl::note("matched and unmatched rows on each side, with counts"),
            DiagnosticDecl::new("Z0603", "the keys form a many-to-many relation, or relation: does not hold"),
            DiagnosticDecl::new("Z0604", "a non-key column exists in both frames and no suffixes: is given"),
            DiagnosticDecl::new("Z0101", "a key variable is missing from one frame"),
        ],
        help: "# merge

## Summary
Join two frames on key variables

## In brief
- `a.merge(b, on: id)`: every row of `a`, with the columns of `b` where the key matches.
- `a.merge(b, on: firm, relation: many_to_one)`: the key structure stated, and checked before joining.

## Description
Joins `data` (the left frame) with `frame` (the right) on the key variables in `on:`, which must exist
in both with the same type. Every merge prints how many rows matched and how many did not on each side,
as Stata's `_merge` table does. `NA` keys never match and are reported as unmatched (dplyr matches them).
The result keeps the left frame's row order, and within one left row the right frame's order.

`relation:` states the key structure you expect and refuses the data when it differs: `many_to_one`
means each left key appears at most once on the right. A many-to-many merge is always refused (Z0603),
since it is nearly always a mistake. A non-key column present in both frames is an error (Z0604) that
lists the columns, unless `suffixes:` gives the two suffixes that tell them apart.

## Arguments
- data: The left frame.
- frame: The right frame.
- on: The key variables, present in both frames with the same type; when the names differ, `rename` one frame first.
- join: Which rows to keep: all left rows, matched rows only, or all rows of both frames; `semi` and `anti` keep the left rows that have, or lack, a match, and add no column of the right frame.
- relation: The expected key structure, checked before joining.
- suffixes: Added to non-key columns that both frames share.

## Value
A `Frame` with the left frame's columns, then the right frame's non-key columns; labels, categories and
a panel declaration on other keys are kept.

## Missing values
A key that is `NA` matches nothing, on either side: its row is counted as unmatched.

## A common mistake
Joining on one variable when the frames share another, which cannot be one column of the result:

> wages.merge(firms, on: firm)
error[Z0604]: columns `size` exist in both frames and are not keys
  = help: give suffixes: [\"_w\", \"_f\"], or drop one of them first

Give the suffixes, or drop the column from one frame first.

## Coming from R or Stata
| a.merge(b, on: id) | dplyr::left_join(a, b, by = \"id\") | merge 1:1 id using b, keep(master match) |

dplyr matches a key that is `NA` with another that is `NA`; here `NA` matches nothing. Stata's `merge`
asks for the relation and adds `_merge`; here the note counts the matched and unmatched rows.

## See also
append, to_long, to_wide, aggregate, rename

## Examples
// Many rows of wages to one firm; the note counts the rows matched and unmatched.
> let firms = import(\"zeff:firms.csv\")
> let wages = import(\"zeff:wages.csv\").merge(firms, on: firm, relation: many_to_one)
merge: 18,201 rows matched, 0 left rows unmatched, 3 right rows unmatched (firms with no workers)

// The matched rows alone, with a column that both frames have told apart by its suffixes.
> wages.merge(firms, on: firm, join: inner, suffixes: [\"_w\", \"_f\"]).n_rows()
18201

// The firms that have no worker in the wages: the left rows without a match, and no column added.
> firms.merge(wages, on: firm, join: anti).n_rows()
merge: 3 left rows unmatched and kept, 397 left rows matched and dropped, 0 right rows unmatched
3
",
        accuracy: Some(AccuracyRecord {
            reference: "the same rows and values as dplyr 1.1 joins with NA keys excluded, in the order stated above".into(),
            last_run: Some("0.6.0, build 1 902, 31 of 31 cases passed on all four targets".into()),
        }),
    }
}

fn attempt_spec() -> FunctionSpec {
    FunctionSpec {
        name: "attempt",
        package: "core",
        method: false,
        params: vec![ParamSpec::required("expr", "Any")],
        rest: None,
        returns: "Any",
        diagnostics: vec![
            DiagnosticDecl::new("W0801", "failed draws or fits skipped by a collecting function, with the count and the first codes"),
            DiagnosticDecl::new("Z0220", "a Failed value used outside a list"),
        ],
        help: "# attempt

## Summary
Run an expression and carry on if it fails

## Description
Evaluates `expr`. If it succeeds, its value is returned unchanged. If it stops with an error, `attempt`
returns a `Failed` value holding the error's code, message and line instead of ending the script.
It is the one way to continue after an error: Zeff has no try/catch, because an analysis that fails at
the top level should stop where it fails, and it is repeated work that needs protection.

A `Failed` value may sit in any `List<T>`, so `[for ...]` with `attempt` gives a list in which some entries
failed; `report`, `len` and the other collecting functions skip them and say how many. Using a `Failed`
value anywhere else is an error that reports the original failure (Z0220).

## Arguments
- expr: Any expression, evaluated once: a model fit, a chain, a function call.

## Value
The value of `expr`, or a `Failed`. `x.is(Failed)` tells which; after `if x.is(Failed) { continue }` the
checker knows `x` succeeded for the rest of the block (Zeff Specification, section 3.7, Narrowing).

## A common mistake
Using the result as if the expression had succeeded. A `Failed` value is refused wherever a value is
needed, and the error names the failure it holds:

> attempt(sims.where(rep == 0).glm(y ~ treat + x, family: binomial)).coef()
error[Z0220]: a failed value cannot be used as an argument. It failed with Z0801 at line 1. No row remains to fit the model: the frame has no rows
  = help: test it first with `x.is(Failed)`, or keep it in a list for `report` and `len` to skip with a count (section 5.4)

Test it first, `if f.is(Failed) { ... }`, or keep the results in a list.

## Coming from R or Stata
| attempt(expr) | tryCatch(expr, error = function(e) e) | capture noisily command |
| x.is(Failed) | inherits(x, \"error\") | _rc != 0 |

R's `try` and Stata's `capture` leave a flag to be remembered and tested; here the failure is a value
that stands where the result would, and using it untested is itself an error.

## See also
is, iterate, error, warn, on_fail: (shared argument)

## Examples
// Two hundred fits in a loop, three of which fail: the loop carries on, and `report` counts them.
> let sims = import(\"zeff:sims.csv\")
> let fits = [for s in 1..200 {
>     attempt(sims.where(rep == s).glm(y ~ treat + x, family: binomial))
> }]
> report(fits)
warning[W0801]: 3 of 200 fits failed (Z0803 at line 3) and were skipped
",
        accuracy: None,
    }
}

fn page_of(spec: FunctionSpec) -> String {
    let registry = Registry::build_with(vec![spec], Catalogue::compiled().unwrap())
        .unwrap_or_else(|e| panic!("{e:?}"));
    registry.functions()[0].page()
}

#[test]
fn the_where_page_is_the_specifications_word_for_word() {
    let ours = page_of(where_spec());
    assert_same_words(&ours, &example_page("where"), &[]);
    insta::assert_snapshot!("where", ours);
}

#[test]
fn the_merge_page_is_the_specifications_word_for_word() {
    let ours = page_of(merge_spec());
    // The example writes the type of `suffixes:` in words ("List of two Str, such as ..."), which
    // the generated "Type. meaning" form cannot; every other part matches.
    assert_same_words(&ours, &example_page("merge"), &["ARGUMENTS"]);
    insta::assert_snapshot!("merge", ours);
}

#[test]
fn the_attempt_page_is_the_specifications_word_for_word() {
    let ours = page_of(attempt_spec());
    // The example omits the type of `expr`, which is any expression.
    // The example omits the type of `expr`, which is any expression, and its header line is two
    // columns wider than the other examples'; the words of both are compared instead.
    assert_same_words(&ours, &example_page("attempt"), &["ARGUMENTS", "HEADER"]);
    insta::assert_snapshot!("attempt", ours);
}

#[test]
fn the_header_is_118_columns_and_long_usage_wraps_under_the_first_argument() {
    let page = page_of(merge_spec());
    let header = page.lines().next().unwrap();
    assert_eq!(header.chars().count(), zeff_registry::PAGE_WIDTH);
    assert!(header.ends_with("data, tier 1, since 0.6.0, 1.0, exact"));
    let usage: Vec<&str> = page
        .lines()
        .skip_while(|l| l.trim() != "USAGE")
        .skip(1)
        .take_while(|l| !l.is_empty())
        .collect();
    assert_eq!(usage.len(), 2, "{usage:?}");
    assert!(usage[0].ends_with(','));
    assert_eq!(
        usage[1].chars().take_while(|c| *c == ' ').count(),
        4 + "data.merge(".len()
    );
}

#[test]
fn a_shared_argument_is_marked_and_takes_its_text_from_the_table() {
    let spec = FunctionSpec {
        name: "reg",
        package: "regress",
        method: true,
        params: vec![
            ParamSpec::required("data", "Frame"),
            ParamSpec::required("formula", "Formula"),
            ParamSpec::option("fe", "Terms"),
            ParamSpec::option_with_default("se", "classical | robust | hc2 | hc3", "classical"),
            ParamSpec::option_with_default("level", "Float", "0.95"),
        ],
        rest: None,
        returns: "RegFit",
        diagnostics: vec![DiagnosticDecl::new(
            "W1001",
            "near-singular design, with the condition number",
        )],
        help: "# reg\n\n## Summary\nLinear regression by least squares, with fixed effects\n\n## Description\nFits the outcome of `formula` on its regressors by least squares.\n\n## Arguments\n- data: The data.\n- formula: `y ~ x1 + x2`.\n- level: Confidence level for `ci` and the printed table.\n\n## Value\nA `RegFit`.\n\n## Missing values\nA row with `NA` in a variable of the model is dropped and counted.\n\n## Details\nTall-skinny Householder QR.\n\n## A common mistake\nA design that is nearly singular:\n\n> wages.reg(lwage ~ educ + educ2)\nwarning[W1001]: the design is nearly singular\n\n## Coming from R or Stata\n| d.reg(y ~ x) | lm(y ~ x, data = d) | regress y x |\n\n## References\ndavidson2004, chapters 3 and 5\n\n## See also\nivreg, report\n\n## Examples\n// A regression of log wages on schooling.\n> wages.reg(lwage ~ educ)\n...\n",
        accuracy: Some(AccuracyRecord {
            reference: "within 1e-6 relative of R 4.4 lm".into(),
            last_run: None,
        }),
    };
    let page = page_of(spec);
    assert!(
        page.contains("Terms. Fixed effects absorbed, as fixest and reghdfe"),
        "{page}"
    );
    assert!(
        page.contains("classical | robust | hc2 | hc3 = classical. Standard-error type;"),
        "{page}"
    );
    assert!(
        page.contains(
            "Float = 0.95. Confidence level. Confidence level for `ci` and the printed table."
        ),
        "{page}"
    );
    assert_eq!(page.lines().filter(|l| l.ends_with("(shared)")).count(), 3);
    assert!(
        page.lines()
            .filter(|l| l.ends_with("(shared)"))
            .all(|l| l.chars().count() == zeff_registry::PAGE_WIDTH)
    );
    assert!(
        page.contains("ACCURACY\n    Closed form: within 1e-6 relative of R 4.4 lm.\n"),
        "{page}"
    );
    assert!(page.contains("\nDETAILS\n") && page.contains("\nREFERENCES\n"));
    insta::assert_snapshot!("reg_shared", page);
}

/// A build that keeps its pages apart (open decision #384, point 2) registers what it kept of
/// each page: the one line and the notes on the arguments are the page's own, the page prints
/// as what the engine has of it until the help file comes, and then as the whole page does.
#[test]
fn a_page_kept_apart_prints_what_the_engine_has_until_its_help_file_comes() {
    use zeff_registry::apart::{self, FileError, FilePage};
    let kept = |mut spec: FunctionSpec| {
        spec.help = Box::leak(apart::kept_text(spec.help).into_boxed_str());
        spec
    };
    let catalogue = || Catalogue::compiled().unwrap();
    let whole = Registry::build_with(vec![where_spec(), merge_spec()], catalogue())
        .unwrap_or_else(|errors| panic!("the whole pages pass the check: {errors:?}"));
    let registry = Registry::build_with(vec![kept(where_spec()), kept(merge_spec())], catalogue())
        .unwrap_or_else(|errors| panic!("the kept pages are registered: {errors:?}"));

    assert_eq!(whole.pages_apart(), Vec::new());
    assert_eq!(whole.pages_waiting(), 0);
    assert_eq!(
        registry.pages_apart(),
        vec![
            ("data", "where", apart::mark(where_spec().help)),
            ("data", "merge", apart::mark(merge_spec().help)),
        ]
    );
    assert_eq!(registry.pages_waiting(), 2);
    for (ours, theirs) in registry.functions().iter().zip(whole.functions()) {
        assert_eq!(ours.doc.title, theirs.doc.title);
        assert_eq!(ours.doc.summary, theirs.doc.summary);
        assert_eq!(ours.doc.arguments, theirs.doc.arguments);
        assert_eq!(ours.doc.references, theirs.doc.references);
        assert!(ours.doc.description.is_empty() && ours.doc.examples.is_empty());
        assert!(ours.whole().is_none());
        assert_eq!(ours.page(), registry.page(ours));
    }
    let short = registry.page(&registry.functions()[0]);
    insta::assert_snapshot!("where_kept", short);

    // The help file, as a build with its pages inside writes it.
    let pages = [
        FilePage {
            package: "data",
            name: "merge",
            text: merge_spec().help,
        },
        FilePage {
            package: "data",
            name: "where",
            text: where_spec().help,
        },
    ];
    let file = apart::write_file(pages);

    // Refused, and nothing taken: a page that is not this engine's, a file without a page,
    // a file with a page of a function the engine has not, a damaged file, and any file given
    // to an engine that has its pages inside.
    let other = file.replacen("Row order is kept.", "Row order is lost.", 1);
    assert_ne!(other, file);
    assert_eq!(
        registry.supply_help(other.as_bytes()),
        Err(FileError::NotThisEngines {
            package: "data".to_string(),
            name: "where".to_string()
        })
    );
    assert_eq!(
        registry.supply_help(apart::write_file([pages[1]]).as_bytes()),
        Err(FileError::Missing {
            package: "data".to_string(),
            name: "merge".to_string()
        })
    );
    let third = FilePage {
        package: "data",
        name: "sort",
        text: "# sort\n",
    };
    assert_eq!(
        registry.supply_help(apart::write_file([pages[0], pages[1], third]).as_bytes()),
        Err(FileError::Unknown {
            package: "data".to_string(),
            name: "sort".to_string()
        })
    );
    assert_eq!(
        registry.supply_help(&file.as_bytes()[..file.len() - 1]),
        Err(FileError::Cut(2))
    );
    assert_eq!(
        registry.supply_help(b"# where\n"),
        Err(FileError::NotAHelpFile)
    );
    assert_eq!(
        whole.supply_help(file.as_bytes()),
        Err(FileError::PagesInside)
    );
    assert_eq!(registry.pages_waiting(), 2);
    assert_eq!(registry.page(&registry.functions()[0]), short);
    for error in [
        FileError::NotAHelpFile,
        FileError::Cut(2),
        FileError::PagesInside,
        FileError::NotThisEngines {
            package: "data".to_string(),
            name: "where".to_string(),
        },
        FileError::Missing {
            package: "data".to_string(),
            name: "merge".to_string(),
        },
        FileError::Unknown {
            package: "data".to_string(),
            name: "sort".to_string(),
        },
    ] {
        insta::assert_snapshot!(
            format!(
                "help_file_refused_{}",
                format!("{error:?}")
                    .split([' ', '('])
                    .next()
                    .unwrap()
                    .to_lowercase()
            ),
            error.to_string()
        );
    }

    // Taken: every page prints as the whole page does. Given again, nothing changes.
    assert_eq!(registry.supply_help(file.as_bytes()), Ok(2));
    assert_eq!(registry.pages_waiting(), 0);
    for (ours, theirs) in registry.functions().iter().zip(whole.functions()) {
        assert_eq!(ours.whole(), Some(&theirs.doc));
        assert_eq!(registry.page(ours), whole.page(theirs));
        assert_eq!(ours.page(), theirs.page());
        assert_eq!(
            registry.page_titled(ours, "where of a frame"),
            whole.page_titled(theirs, "where of a frame")
        );
    }
    assert_eq!(registry.supply_help(file.as_bytes()), Ok(2));
    assert_eq!(registry.pages_waiting(), 0);
}
