//! Every page of the index of methods, compiled into the engine (open decision #211, stage 2;
//! release 0.10.0, step 44). The pages are Markdown files in `crates/zeff-engine/methods/`, a
//! folder for each topic; `topics.txt` there gives the topics and their order. A test keeps
//! this list and the folders the same.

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
];
