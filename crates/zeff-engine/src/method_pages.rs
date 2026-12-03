//! Every page of the index of methods, compiled into the engine (open decision #211, stage 2;
//! release 0.10.0, step 44). The pages are Markdown files in `crates/zeff-engine/methods/`, a
//! folder for each topic; `topics.txt` there gives the topics and their order, and the order of
//! the pages here is the order of the methods within a topic. A test keeps this list and the
//! folders the same.

/// The topics, in the order the index lists them: a line for each, the folder and the name.
pub const TOPICS: &str = include_str!("../methods/topics.txt");

/// Each page: the folder of its topic, the name of its file without `.md`, and its text.
pub const PAGES: &[(&str, &str, &str)] = &[
    (
        "linear-regression",
        "ordinary-least-squares",
        include_str!("../methods/linear-regression/ordinary-least-squares.md"),
    ),
    (
        "linear-regression",
        "robust-standard-errors",
        include_str!("../methods/linear-regression/robust-standard-errors.md"),
    ),
    (
        "linear-regression",
        "clustered-standard-errors",
        include_str!("../methods/linear-regression/clustered-standard-errors.md"),
    ),
    (
        "linear-regression",
        "weighted-regression",
        include_str!("../methods/linear-regression/weighted-regression.md"),
    ),
    (
        "linear-regression",
        "categories-and-interactions",
        include_str!("../methods/linear-regression/categories-and-interactions.md"),
    ),
    (
        "linear-regression",
        "wald-tests-of-restrictions",
        include_str!("../methods/linear-regression/wald-tests-of-restrictions.md"),
    ),
    (
        "linear-regression",
        "comparing-nested-models",
        include_str!("../methods/linear-regression/comparing-nested-models.md"),
    ),
    (
        "linear-regression",
        "predictions-and-residuals",
        include_str!("../methods/linear-regression/predictions-and-residuals.md"),
    ),
    (
        "linear-regression",
        "residual-plots",
        include_str!("../methods/linear-regression/residual-plots.md"),
    ),
    (
        "linear-regression",
        "influential-observations",
        include_str!("../methods/linear-regression/influential-observations.md"),
    ),
    (
        "linear-regression",
        "collinearity-and-vif",
        include_str!("../methods/linear-regression/collinearity-and-vif.md"),
    ),
    (
        "panel-data-and-fixed-effects",
        "declaring-a-panel",
        include_str!("../methods/panel-data-and-fixed-effects/declaring-a-panel.md"),
    ),
    (
        "panel-data-and-fixed-effects",
        "fixed-effects-absorbed",
        include_str!("../methods/panel-data-and-fixed-effects/fixed-effects-absorbed.md"),
    ),
    (
        "panel-data-and-fixed-effects",
        "lags-leads-and-differences",
        include_str!("../methods/panel-data-and-fixed-effects/lags-leads-and-differences.md"),
    ),
    (
        "panel-data-and-fixed-effects",
        "event-studies",
        include_str!("../methods/panel-data-and-fixed-effects/event-studies.md"),
    ),
    (
        "panel-data-and-fixed-effects",
        "r-squared-within-and-overall",
        include_str!("../methods/panel-data-and-fixed-effects/r-squared-within-and-overall.md"),
    ),
];
