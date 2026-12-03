//! The help-file checks of section 9.1: a complete page passes, and each way a page can be
//! incomplete is caught.

use zeff_registry::{
    Catalogue, DiagnosticDecl, FunctionSpec, HelpError, ParamSpec, Registry, RegistryError,
    check_help, parse_help,
};

const GOOD: &str = "# where

## Summary
Keep the rows where a condition is true

## Description
Returns the rows for which `condition` is `true`. Rows where it is `NA` are dropped and counted.

Row order is kept.

## Arguments
- data: The frame to filter.
- condition: An expression over the frame's variables.

## Value
A `Frame` with the same columns and a subset of the rows.

## See also
drop_missing, select, sort

## Examples
> wages.where(year >= 2010).n_rows()
4217
";

/// The same page with the parts the contract of 0.8.0 adds for `where` (what it does with
/// `NA`, its equivalents, a caption): the page a registry accepts now that `where` is off the
/// list of pages not yet revised (release 0.9.0, step 38a2).
const FULL: &str = "# where

## Summary
Keep the rows where a condition is true

## Description
Returns the rows for which `condition` is `true`. Rows where it is `NA` are dropped and counted.

Row order is kept.

## Arguments
- data: The frame to filter.
- condition: An expression over the frame's variables.

## Value
A `Frame` with the same columns and a subset of the rows.

## Missing values
A row where the condition is `NA` is dropped and counted.

## Coming from R or Stata
| d.where(x > 1) | subset(d, x > 1) | keep if x > 1 & !missing(x) |

## See also
drop_missing, select, sort

## Examples
// The rows from 2010 on.
> wages.where(year >= 2010).n_rows()
4217
";

fn where_spec(help: &'static str) -> FunctionSpec {
    FunctionSpec {
        name: "where",
        package: "data",
        method: true,
        params: vec![
            ParamSpec::required("data", "Frame"),
            ParamSpec::required("condition", "Column<Bool>"),
        ],
        rest: None,
        returns: "Frame",
        diagnostics: vec![DiagnosticDecl::note(
            "rows dropped because the condition was NA",
        )],
        help,
        accuracy: None,
    }
}

fn errors_of(help: &'static str) -> Vec<HelpError> {
    let catalogue = Catalogue::compiled().unwrap();
    let spec = where_spec(help);
    let row = catalogue.find("data", "where").unwrap();
    match parse_help(help) {
        Err(errors) => errors,
        Ok(doc) => check_help(&spec, &doc, row, &|name| catalogue.has_name(name)),
    }
}

/// `GOOD` with one change.
fn variant(from: &str, to: &str) -> &'static str {
    assert!(GOOD.contains(from), "{from}");
    Box::leak(GOOD.replacen(from, to, 1).into_boxed_str())
}

#[test]
fn a_complete_page_passes_and_parses() {
    assert_eq!(errors_of(GOOD), Vec::<HelpError>::new());
    let doc = parse_help(GOOD).unwrap();
    assert_eq!(doc.title, "where");
    assert_eq!(doc.summary, "Keep the rows where a condition is true");
    assert_eq!(doc.description.len(), 2, "two paragraphs");
    assert_eq!(doc.arguments.len(), 2);
    assert_eq!(doc.arguments[1].0, "condition");
    assert_eq!(doc.see_also, ["drop_missing", "select", "sort"]);
    assert_eq!(doc.examples.len(), 1);
    assert_eq!(doc.examples[0].code, ["wages.where(year >= 2010).n_rows()"]);
    assert_eq!(doc.examples[0].output, ["4217"]);
}

#[test]
fn each_way_a_page_can_be_wrong_is_caught() {
    let cases: Vec<(&str, HelpError)> = vec![
        (
            variant("# where", "# were"),
            HelpError::Title {
                found: "were".into(),
                expected: "where".into(),
            },
        ),
        (
            variant(
                "## Summary\nKeep the rows where a condition is true\n",
                "## Summary\n\n",
            ),
            HelpError::SummaryEmpty,
        ),
        (
            variant(
                "Keep the rows where a condition is true",
                "Keep the rows where a condition is true.",
            ),
            HelpError::SummaryNotOneLine,
        ),
        (
            variant(
                "Keep the rows where a condition is true",
                "Keep the rows where a condition is true\nand more",
            ),
            HelpError::SummaryNotOneLine,
        ),
        (
            variant(
                "Keep the rows where a condition is true",
                "Keep the rows where a condition is true, which is a sentence that goes on far too long",
            ),
            HelpError::SummaryTooLong(86),
        ),
        (
            variant("## Description\n", "## Overview\n"),
            HelpError::UnknownHeading("Overview".into()),
        ),
        (
            variant("## Value\n", "## Usage\n"),
            HelpError::GeneratedPart("Usage".into()),
        ),
        (
            variant("## See also\n", "## Warnings and notes\n"),
            HelpError::GeneratedPart("Warnings and notes".into()),
        ),
        (
            variant(
                "## Value\nA `Frame`",
                "## Value\nA `Frame`\n\n## Value\nAgain",
            ),
            HelpError::DuplicateHeading("Value".into()),
        ),
        (
            variant(
                "- condition: An expression over the frame's variables.\n",
                "",
            ),
            HelpError::ArgumentWithoutEntry("condition".into()),
        ),
        (
            variant("- condition:", "- cond:"),
            HelpError::EntryNamesNoParameter("cond".into()),
        ),
        (
            variant(
                "- data: The frame to filter.\n",
                "- data: The frame to filter.\n- data: Again.\n",
            ),
            HelpError::DuplicateEntry("data".into()),
        ),
        (
            variant(
                "- data: The frame to filter.",
                "- data The frame to filter.",
            ),
            HelpError::MalformedArgument("- data The frame to filter.".into()),
        ),
        (
            variant(
                "## Value\nA `Frame` with the same columns and a subset of the rows.\n",
                "## Value\n",
            ),
            HelpError::EmptyPart("Value"),
        ),
        (
            variant("drop_missing, select, sort", "drop_missing, selekt, sort"),
            HelpError::UnknownSeeAlso("selekt".into()),
        ),
        (
            variant("> wages.where(year >= 2010).n_rows()\n4217\n", ""),
            HelpError::NoExample,
        ),
        (
            variant("> wages.where(year >= 2010).n_rows()\n4217\n", "4217\n"),
            HelpError::MalformedExample("4217".into()),
        ),
    ];
    for (help, expected) in cases {
        let found = errors_of(help);
        assert!(
            found.contains(&expected),
            "expected {expected:?} in {found:?} for:\n{help}"
        );
    }
    // A missing part names itself.
    let no_value = variant(
        "## Value\nA `Frame` with the same columns and a subset of the rows.\n\n",
        "",
    );
    assert!(errors_of(no_value).contains(&HelpError::MissingHeading("Value")));
    let no_examples = variant(
        "## Examples\n> wages.where(year >= 2010).n_rows()\n4217\n",
        "",
    );
    assert!(errors_of(no_examples).contains(&HelpError::MissingHeading("Examples")));
}

#[test]
fn a_statistical_method_needs_details_and_references() {
    let catalogue = Catalogue::compiled().unwrap();
    let spec = FunctionSpec {
        name: "mean",
        package: "data",
        method: true,
        params: vec![
            ParamSpec::required("data", "Frame"),
            ParamSpec::required("var", "Var"),
        ],
        rest: None,
        returns: "Float",
        diagnostics: vec![],
        help: "# mean\n\n## Summary\nMean of a variable\n\n## Description\nThe arithmetic mean.\n\n## Arguments\n- data: The frame.\n- var: The variable.\n\n## Value\nA Float.\n\n## See also\nsd\n\n## Examples\n> wages.mean(wage)\n23.4\n",
        accuracy: None,
    };
    let row = catalogue.find("data", "mean").unwrap();
    let doc = parse_help(spec.help).unwrap();
    let found = check_help(&spec, &doc, row, &|name| catalogue.has_name(name));
    assert!(found.contains(&HelpError::MissingForStatisticalMethod("Details")));
    assert!(found.contains(&HelpError::MissingForStatisticalMethod("References")));
    // n_rows is exact: no Details or References needed.
    let n_rows = catalogue.find("data", "n_rows").unwrap();
    assert!(!n_rows.is_statistical_method());
}

#[test]
fn a_shared_argument_needs_no_entry_and_may_add_a_sentence() {
    let catalogue = Catalogue::compiled().unwrap();
    let help: &'static str = "# reg\n\n## Summary\nLinear regression\n\n## Description\nFits.\n\n## Arguments\n- data: The data.\n- formula: The formula.\n- se: With sampling weights the default is `robust`.\n\n## Value\nA RegFit.\n\n## Details\nQR.\n\n## References\nDavidson & MacKinnon (2004).\n\n## See also\nivreg, se: (shared argument)\n\n## Examples\n> wages.reg(lwage ~ educ)\n...\n";
    let spec = FunctionSpec {
        name: "reg",
        package: "regress",
        method: true,
        params: vec![
            ParamSpec::required("data", "Frame"),
            ParamSpec::required("formula", "Formula"),
            ParamSpec::option("fe", "Terms"),
            ParamSpec::option_with_default("se", "classical | robust | hc2 | hc3", "classical"),
            ParamSpec::option("cluster", "Var"),
        ],
        rest: None,
        returns: "RegFit",
        diagnostics: vec![],
        help,
        accuracy: None,
    };
    let row = catalogue.find("regress", "reg").unwrap();
    let doc = parse_help(help).unwrap();
    let known = |name: &str| {
        let first = name.split_whitespace().next().unwrap_or(name);
        first.strip_suffix(':').map_or_else(
            || catalogue.has_name(first),
            |s| zeff_registry::shared_argument(s).is_some(),
        )
    };
    assert_eq!(
        check_help(&spec, &doc, row, &known),
        Vec::<HelpError>::new()
    );
    assert!(spec.param("fe").unwrap().is_shared() && spec.param("cluster").unwrap().is_shared());
    assert!(!spec.param("formula").unwrap().is_shared());
}

#[test]
fn the_registry_refuses_what_the_catalogue_does_not_know() {
    let catalogue = Catalogue::compiled().unwrap();
    let mut unknown = where_spec(GOOD);
    unknown.name = "wher";
    let errors = Registry::build_with(vec![unknown], catalogue.clone()).unwrap_err();
    assert_eq!(
        errors,
        [RegistryError::NotInCatalogue {
            package: "data".into(),
            name: "wher".into()
        }]
    );

    let twice = Registry::build_with(vec![where_spec(FULL), where_spec(FULL)], catalogue.clone())
        .unwrap_err();
    assert_eq!(
        twice,
        [RegistryError::Duplicate {
            package: "data".into(),
            name: "where".into()
        }]
    );

    let mut extra = where_spec(GOOD);
    extra.params.push(ParamSpec::option("verbose", "Bool"));
    let errors = Registry::build_with(vec![extra], catalogue.clone()).unwrap_err();
    assert!(errors.iter().any(|e| matches!(e, RegistryError::NotInCatalogueUsage { parameter, .. } if parameter == "verbose")), "{errors:?}");

    let broken = Registry::build_with(
        vec![where_spec(variant("- data: The frame to filter.\n", ""))],
        catalogue.clone(),
    )
    .unwrap_err();
    assert!(
        matches!(&broken[0], RegistryError::Help { errors, .. } if errors.contains(&HelpError::ArgumentWithoutEntry("data".into())))
    );
    let shown = broken[0].to_string();
    assert!(
        shown.contains("the help page of data::where is incomplete")
            && shown.contains("`data` has no entry"),
        "{shown}"
    );

    let registry = Registry::build_with(vec![where_spec(FULL)], catalogue).unwrap();
    assert_eq!(registry.functions().len(), 1);
    assert_eq!(registry.named("where").len(), 1);
    assert!(
        registry.function("data", "where").is_some()
            && registry.function("core", "where").is_none()
    );
    assert_eq!(registry.packages_shipped(), ["data"]);
}

#[test]
fn usage_is_generated_from_the_signature() {
    let spec = FunctionSpec {
        name: "merge",
        package: "data",
        method: true,
        params: vec![
            ParamSpec::required("data", "Frame"),
            ParamSpec::required("frame", "Frame"),
            ParamSpec::option("on", "Vars"),
            ParamSpec::option_with_default("join", "left | inner | full", "left"),
            ParamSpec::option("relation", "one_to_one | many_to_one | one_to_many"),
            ParamSpec::option("suffixes", "List"),
        ],
        rest: None,
        returns: "Frame",
        diagnostics: vec![],
        help: "",
        accuracy: None,
    };
    assert_eq!(
        spec.usage(),
        "data.merge(frame, on: Vars, join: left | inner | full = left, relation: one_to_one | many_to_one | one_to_many, suffixes: List)"
    );
    let plain = FunctionSpec {
        name: "attempt",
        package: "core",
        method: false,
        params: vec![ParamSpec::required("expr", "Any")],
        rest: None,
        returns: "Any",
        diagnostics: vec![],
        help: "",
        accuracy: None,
    };
    assert_eq!(plain.usage(), "attempt(expr)");
    assert!(plain.receiver().is_none() && spec.receiver().unwrap().name == "data");
}

// ----- one name, a function of a frame and a function of a plot (release 0.7.0, step 29c1) -----

const BOX_OF_A_FRAME: &str = "# boxplot

## Summary
A box plot of a variable of a frame

## Description
Draws a box over the values of `var`, one for each value of `group`.

## Arguments
- data: The frame whose rows are drawn.
- var: The variable the boxes are of.
- group: The variable with a box for each of its values.

## Value
A `Plot`.

## Missing values
A row with `NA` in `var` belongs to no box.

## Details
The hinges are Tukey's.

## Coming from R or Stata
| d.boxplot(v) | boxplot(d$v) | graph box v |

## References
tukey1977

## See also
plot, histogram

## Examples
// One box of the wages.
> wages.boxplot(wage)
plot
";

const BOX_OF_A_PLOT: &str = "# boxplot

## Summary
A box plot layer

## In brief
- `p.boxplot()`: a box over the values of `y`.
- `outliers: false` leaves out the values beyond the whiskers.

## Description
Adds a layer of boxes to a plot.

## Arguments
- p: The plot.
- data: A frame for this layer alone.
- outliers: Whether the values beyond the whiskers are drawn.

## Value
The `Plot` with the layer added.

## Missing values
A row with `NA` in the variable of `y` belongs to no box.

## Details
The hinges are Tukey's.

## Coming from R or Stata
| p.boxplot() | geom_boxplot() | graph box v |

## References
tukey1977

## See also
plot, histogram

## Examples
// A box of all the rows.
> p.boxplot()
plot
// The rows of another frame, without the values beyond the whiskers.
> p.boxplot(data: earlier, outliers: false)
plot
";

fn box_spec(of_a_frame: bool) -> FunctionSpec {
    FunctionSpec {
        name: "boxplot",
        package: "plot",
        method: true,
        params: if of_a_frame {
            vec![
                ParamSpec::required("data", "Frame"),
                ParamSpec::required("var", "Var"),
                ParamSpec::option("group", "Var"),
            ]
        } else {
            vec![
                ParamSpec::required("p", "Plot"),
                ParamSpec::option("data", "Frame"),
                ParamSpec::option_with_default("outliers", "Bool", "true"),
            ]
        },
        rest: None,
        returns: "Plot",
        diagnostics: Vec::new(),
        help: if of_a_frame {
            BOX_OF_A_FRAME
        } else {
            BOX_OF_A_PLOT
        },
        accuracy: None,
    }
}

#[test]
fn a_package_may_have_a_function_of_a_frame_and_one_of_a_plot_under_one_name() {
    let catalogue = Catalogue::compiled().unwrap();
    // The two are methods of types apart: both are registered, each on its own row of the
    // catalogue, and each is found by the type it is a method of.
    let registry =
        Registry::build_with(vec![box_spec(false), box_spec(true)], catalogue.clone()).unwrap();
    assert_eq!(registry.named("boxplot").len(), 2);
    let (of_a_frame, of_a_plot) = (
        registry.function_on("plot", "boxplot", "Frame").unwrap(),
        registry.function_on("plot", "boxplot", "Plot").unwrap(),
    );
    assert_eq!(
        (of_a_frame.spec.on(), of_a_plot.spec.on()),
        ("Frame", "Plot")
    );
    assert_eq!(of_a_frame.row.usage_parameters()[0], "data");
    assert_eq!(of_a_plot.row.usage_parameters()[0], "p");
    assert_ne!(of_a_frame.row.id, of_a_plot.row.id);
    assert!(registry.function_on("plot", "boxplot", "Table").is_none());
    // By the name alone, the first registered.
    assert_eq!(
        registry.function("plot", "boxplot").unwrap().spec.on(),
        "Plot"
    );
    // A function that is no method is of no type.
    assert_eq!(where_spec(GOOD).on(), "Frame");
    let mut plain = where_spec(GOOD);
    plain.method = false;
    assert_eq!(plain.on(), "");

    // The same one twice is refused, as before.
    let twice =
        Registry::build_with(vec![box_spec(true), box_spec(true)], catalogue.clone()).unwrap_err();
    assert_eq!(
        twice,
        [RegistryError::Duplicate {
            package: "plot".into(),
            name: "boxplot".into()
        }]
    );
    // And so are two whose types overlap: a call on a frame could be either.
    let mut both = box_spec(false);
    both.params[0] = ParamSpec::required("p", "Frame | Plot");
    let overlapping =
        Registry::build_with(vec![box_spec(true), both], catalogue.clone()).unwrap_err();
    assert!(
        overlapping.contains(&RegistryError::Duplicate {
            package: "plot".into(),
            name: "boxplot".into()
        }),
        "{overlapping:?}"
    );
    // And one that is no method beside one that is.
    let mut plain = box_spec(false);
    plain.method = false;
    let mixed = Registry::build_with(vec![box_spec(true), plain], catalogue).unwrap_err();
    assert!(
        mixed.contains(&RegistryError::Duplicate {
            package: "plot".into(),
            name: "boxplot".into()
        }),
        "{mixed:?}"
    );
}

/// A page that meets the contract of 0.8.0 in full (section 9.1, "The contract of 0.8.0"), for a
/// function with several forms, a coded diagnostic and an equivalent in R and Stata.
const REVISED: &str = "# where

## Summary
Keep the rows where a condition is true

## In brief
- `wages.where(year >= 2010)`: the rows where the condition holds.
- `wages.where(is_missing(wage))`: the rows with a missing wage.

## Description
Returns the rows for which `condition` is `true`.

## Arguments
- data: The frame to filter.
- condition: An expression over the frame's variables.
- keep_na: Whether rows where the condition is `NA` are kept.
- limit: At most this many rows.

## Value
A `Frame` with the same columns and a subset of the rows.

## Missing values
Rows where the condition is `NA` are dropped and counted, unless `keep_na: true`.

## Details
### The order of the rows
Row order is kept.

## A common mistake
Comparing a text variable with a number:

> wages.where(industry > 3)
error[Z0203]: `>` does not apply to a category

Write the level in quotes.

## Coming from R or Stata
| where(year >= 2010) | filter(d, year >= 2010) | keep if year >= 2010 |

Stata's `keep if` keeps the rows where the condition is missing.

## Related tasks
- To drop the rows with any `NA`, use `drop_missing`.

## See also
drop_missing, select, sort

## Examples
// The rows of one year.
> wages.where(year >= 2010).n_rows()
4217
// Rows where the condition is NA kept.
> wages.where(wage > 10, keep_na: true, limit: 5000).n_rows()
4230
";

fn revised_spec(help: &'static str) -> FunctionSpec {
    let mut spec = where_spec(help);
    spec.params
        .push(ParamSpec::option_with_default("keep_na", "Bool", "false"));
    spec.params.push(ParamSpec::option("limit", "Int"));
    spec.diagnostics
        .push(DiagnosticDecl::new("Z0203", "a condition that is not Bool"));
    spec
}

fn contract_errors_of(help: &'static str) -> Vec<HelpError> {
    let catalogue = Catalogue::compiled().unwrap();
    let spec = revised_spec(help);
    let row = catalogue.find("data", "where").unwrap();
    match parse_help(help) {
        Err(errors) => errors,
        Ok(doc) => {
            let known = |name: &str| catalogue.has_name(name);
            let mut errors = check_help(&spec, &doc, row, &known);
            errors.extend(zeff_registry::check_contract(&spec, &doc, row, &known));
            errors
        }
    }
}

fn revised_variant(from: &str, to: &str) -> &'static str {
    assert!(REVISED.contains(from), "{from}");
    Box::leak(REVISED.replacen(from, to, 1).into_boxed_str())
}

#[test]
fn a_page_that_meets_the_contract_of_0_8_0_passes_and_parses_its_new_parts() {
    assert_eq!(contract_errors_of(REVISED), Vec::<HelpError>::new());
    let doc = parse_help(REVISED).unwrap();
    assert_eq!(doc.in_brief.len(), 1, "one bullet list");
    assert_eq!(doc.missing_values.len(), 1);
    assert!(
        matches!(doc.details[0], zeff_registry::Block::Heading(ref h) if h == "The order of the rows")
    );
    let mistake = doc.mistake_example.as_ref().expect("the wrong call");
    assert_eq!(mistake.code, ["wages.where(industry > 3)"]);
    assert_eq!(
        mistake.output,
        ["error[Z0203]: `>` does not apply to a category"]
    );
    assert_eq!(
        doc.mistake.len(),
        2,
        "the text before the call and after it"
    );
    assert!(
        matches!(doc.coming_from[0], zeff_registry::Block::Table(ref rows) if rows.len() == 1
        && rows[0] == ["where(year >= 2010)", "filter(d, year >= 2010)", "keep if year >= 2010"])
    );
    assert_eq!(doc.related.len(), 1);
    assert_eq!(doc.examples.len(), 2);
    assert_eq!(
        doc.examples[0].caption.as_deref(),
        Some("The rows of one year.")
    );
    assert_eq!(
        doc.examples[1].caption.as_deref(),
        Some("Rows where the condition is NA kept.")
    );
    assert_eq!(
        doc.examples[1].code,
        ["wages.where(wage > 10, keep_na: true, limit: 5000).n_rows()"]
    );
}

#[test]
fn each_way_a_page_can_fall_short_of_the_contract_of_0_8_0_is_caught() {
    let cases: Vec<(&str, HelpError)> = vec![
        (
            revised_variant(
                "## In brief\n- `wages.where(year >= 2010)`: the rows where the condition holds.\n- `wages.where(is_missing(wage))`: the rows with a missing wage.\n\n",
                "",
            ),
            HelpError::MissingPart {
                part: "In brief",
                why: "the function has more than one way of being called",
            },
        ),
        (
            revised_variant(
                "## Missing values\nRows where the condition is `NA` are dropped and counted, unless `keep_na: true`.\n\n",
                "",
            ),
            HelpError::MissingPart {
                part: "Missing values",
                why: "the function reads data, so the page says what it does with NA",
            },
        ),
        (
            revised_variant(
                "## A common mistake\nComparing a text variable with a number:\n\n> wages.where(industry > 3)\nerror[Z0203]: `>` does not apply to a category\n\nWrite the level in quotes.\n\n",
                "",
            ),
            HelpError::MissingPart {
                part: "A common mistake",
                why: "the function has a coded diagnostic of its own",
            },
        ),
        (
            revised_variant("error[Z0203]: `>` does not apply to a category", "nothing"),
            HelpError::MistakeWithoutDiagnostic,
        ),
        (
            revised_variant(
                "## Coming from R or Stata\n| where(year >= 2010) | filter(d, year >= 2010) | keep if year >= 2010 |\n\nStata's `keep if` keeps the rows where the condition is missing.\n\n",
                "",
            ),
            HelpError::MissingPart {
                part: "Coming from R or Stata",
                why: "the catalogue names an equivalent in R or Stata",
            },
        ),
        (
            revised_variant(
                "| where(year >= 2010) | filter(d, year >= 2010) | keep if year >= 2010 |",
                "| where(year >= 2010) | filter(d, year >= 2010) |",
            ),
            HelpError::MalformedTable("| where(year >= 2010) | filter(d, year >= 2010) |".into()),
        ),
        (
            revised_variant(
                "- To drop the rows with any `NA`, use `drop_missing`.",
                "- To drop the rows with any NA, use drop_missing.",
            ),
            HelpError::UnknownRelated("To drop the rows with any NA, use drop_missing.".into()),
        ),
        (
            revised_variant(
                "- To drop the rows with any `NA`, use `drop_missing`.",
                "- To drop the rows, use `drop_mising`.",
            ),
            HelpError::UnknownRelated("To drop the rows, use `drop_mising`.".into()),
        ),
        (
            revised_variant("// Rows where the condition is NA kept.\n", ""),
            HelpError::ExampleWithoutCaption(2),
        ),
        (
            revised_variant(
                "wages.where(wage > 10, keep_na: true, limit: 5000).n_rows()",
                "wages.where(wage > 10, limit: 5000).n_rows()",
            ),
            HelpError::ArgumentNotInExamples("keep_na".into()),
        ),
        (
            revised_variant(
                "> wages.where(year >= 2010).n_rows()",
                "> import(\"data/wages.csv\").where(year >= 2010).n_rows()",
            ),
            HelpError::ExampleOnOwnFile(
                "import(\"data/wages.csv\").where(year >= 2010).n_rows()".into(),
            ),
        ),
    ];
    for (help, expected) in cases {
        let found = contract_errors_of(help);
        assert!(
            found.contains(&expected),
            "expected {expected:?} in {found:?} for:\n{help}"
        );
    }
    // A shipped dataset is not a file of the page's own.
    let shipped = revised_variant(
        "> wages.where(year >= 2010).n_rows()",
        "> import(\"zeff:wages.csv\").where(year >= 2010).n_rows()",
    );
    assert!(
        !contract_errors_of(shipped)
            .iter()
            .any(|e| matches!(e, HelpError::ExampleOnOwnFile(_)))
    );
}

#[test]
fn a_page_with_one_form_and_no_diagnostic_needs_neither_in_brief_nor_a_mistake() {
    // `GOOD` has one form, one note and reads data: Missing values and the caption are what the
    // contract asks of it, and In brief, A common mistake and Coming from are not.
    let catalogue = Catalogue::compiled().unwrap();
    let spec = where_spec(GOOD);
    let row = catalogue.find("data", "where").unwrap();
    let doc = parse_help(GOOD).unwrap();
    let errors = zeff_registry::check_contract(&spec, &doc, row, &|name| catalogue.has_name(name));
    assert!(!errors.iter().any(|e| matches!(
        e,
        HelpError::MissingPart {
            part: "In brief",
            ..
        }
    )));
    assert!(!errors.iter().any(|e| matches!(
        e,
        HelpError::MissingPart {
            part: "A common mistake",
            ..
        }
    )));
    assert!(errors.iter().any(|e| matches!(
        e,
        HelpError::MissingPart {
            part: "Missing values",
            ..
        }
    )));
    assert!(errors.contains(&HelpError::ExampleWithoutCaption(1)));
}

#[test]
fn the_list_of_unrevised_pages_is_empty_at_0_10_0() {
    // The last pages written before 0.8.0 were revised at release 0.10.0, step 42e, so the list
    // holds no name and none may come back: every page is held to the contract in full. What a
    // line would have to be is still checked, should the list be read before it is removed.
    let pages = zeff_registry::unrevised_pages();
    assert!(
        pages.is_empty(),
        "every page was revised by 0.10.0, and none may be listed again: {pages:?}"
    );
    let mut seen = pages.clone();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), pages.len(), "no page is listed twice");
    let catalogue = Catalogue::compiled().unwrap();
    for (package, name) in &pages {
        let row = catalogue
            .find(package, name)
            .unwrap_or_else(|| panic!("{package}::{name}"));
        assert_ne!(
            row.release, "0.8.0",
            "{package}::{name} is new at 0.8.0 and may not be listed"
        );
    }
}
