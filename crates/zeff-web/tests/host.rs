//! The host of the engine's worker (release 0.7.0, step 33e1), tested natively: a project in
//! memory, a run that tells its events as lines of JSON, a cancel that is asked for, and the
//! browser's default memory budget. The worker script that carries these as messages is tested
//! under Node (`js/worker.test.mjs`).

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use zeff_engine::control::Event;
use zeff_web::{
    Host, LARGEST_DEFAULT, default_budget, event_json, explain, explained_codes, language,
    language_page, method, methods,
};

fn never() -> bool {
    false
}

/// A line with each statement's key cut to the name of its hash: a key is made of the
/// engine's version among other things, and is another at every release.
fn without_keys(line: &str) -> String {
    let mark = "\"key\": \"blake3:";
    let mut out = String::new();
    let mut rest = line;
    while let Some(at) = rest.find(mark) {
        let (before, after) = rest.split_at(at + mark.len());
        out.push_str(before);
        let hash = after.find('"').expect("the key ends");
        assert_eq!(hash, 64, "a key is a whole hash");
        rest = &after[hash..];
    }
    out + rest
}

/// A run with what it told, line by line, and its outcome.
fn run(
    host: &Host,
    text: &str,
    device: Option<u64>,
    cancelled: fn() -> bool,
) -> (Vec<String>, String) {
    let told: RefCell<Vec<String>> = RefCell::default();
    let done = host.run("scripts/main.zeff", text, device, cancelled, &|json| {
        told.borrow_mut().push(json.to_string());
    });
    (told.into_inner(), done)
}

#[test]
fn a_run_tells_each_event_as_a_line_of_json_and_gives_its_outcome() {
    let host = Host::new("demo");
    let (told, done) = run(&host, "print(\"one\")\nlet a = 2\n", None, never);
    assert_eq!(
        told,
        [
            r#"{"type": "started", "statement": 1, "of": 2, "line": 1}"#,
            r#"{"type": "output", "stdout": "one\n", "stderr": ""}"#,
            r#"{"type": "finished", "statement": 1, "of": 2, "line": 1, "failed": false}"#,
            r#"{"type": "started", "statement": 2, "of": 2, "line": 2}"#,
            r#"{"type": "finished", "statement": 2, "of": 2, "line": 2, "failed": false}"#,
        ]
    );
    assert_eq!(
        without_keys(&done),
        r#"{"type": "done", "exit_code": 0, "stdout": "one\n", "stderr": "", "statements": [{"index": 1, "line": 1, "end_line": 1, "ran": true, "name": null, "type": null, "rows": null, "columns": null, "length": null, "n": null, "stdout": "one\n", "stderr": "", "reads": [], "calls": [], "seeds": false, "draws": false, "reads_file": false, "writes_file": false, "drew": false, "error": null, "key": "blake3:", "cached": false}, {"index": 2, "line": 2, "end_line": 2, "ran": true, "name": "a", "type": "Int", "rows": null, "columns": null, "length": null, "n": null, "stdout": "", "stderr": "", "reads": [], "calls": [], "seeds": false, "draws": false, "reads_file": false, "writes_file": false, "drew": false, "error": null, "key": "blake3:", "cached": false}], "plots": [], "frames": []}"#
    );
    // A pass of a loop, with its total where the loop knows it and `null` where it does not.
    assert_eq!(
        event_json(&Event::Pass {
            pass: 3,
            of: Some(5),
            line: 2
        }),
        r#"{"type": "pass", "pass": 3, "of": 5, "line": 2}"#
    );
    assert_eq!(
        event_json(&Event::Pass {
            pass: 3,
            of: None,
            line: 2
        }),
        r#"{"type": "pass", "pass": 3, "of": null, "line": 2}"#
    );
    // Text is escaped as JSON asks.
    let (_, done) = run(&host, "print(\"a \\\"quoted\\\" word\")\n", None, never);
    assert!(
        done.contains(r#""stdout": "a \"quoted\" word\n""#),
        "{done}"
    );
}

#[test]
fn the_files_of_the_project_are_put_in_by_their_paths() {
    let host = Host::new("demo");
    host.add_file("data/pay.csv", b"id,wage\n1,23.5\n2,19\n3,31.25\n");
    // A leading slash is the project's folder all the same.
    host.add_file("/data/more.csv", b"id\n7\n");
    let (_, done) = run(
        &host,
        "print(import(\"data/pay.csv\").mean(wage))\nprint(import(\"data/more.csv\").n_rows())\n",
        None,
        never,
    );
    assert!(done.contains(r#""exit_code": 0"#), "{done}");
    assert!(done.contains(r#""stdout": "24.58333\n1\n""#), "{done}");
    // A file put in again replaces the one before.
    host.add_file("data/more.csv", b"id\n7\n8\n");
    let (_, done) = run(
        &host,
        "print(import(\"data/more.csv\").n_rows())\n",
        None,
        never,
    );
    assert!(done.contains(r#""stdout": "2\n""#), "{done}");
}

static STOP: AtomicBool = AtomicBool::new(false);

fn stop() -> bool {
    STOP.load(Ordering::SeqCst)
}

#[test]
fn a_run_is_cancelled_when_the_flag_it_asks_for_is_set() {
    let host = Host::new("demo");
    let told: RefCell<Vec<String>> = RefCell::default();
    STOP.store(false, Ordering::SeqCst);
    // The flag is set from outside while the loop goes: here, by the listener at its third
    // pass, as the interface would set it in the memory it shares with the worker.
    let done = host.run(
        "scripts/main.zeff",
        "for i in 1..10 {\n    print(i)\n}\nprint(\"never\")\n",
        None,
        stop,
        &|json| {
            if json.contains(r#""type": "pass", "pass": 3,"#) {
                STOP.store(true, Ordering::SeqCst);
            }
            told.borrow_mut().push(json.to_string());
        },
    );
    STOP.store(false, Ordering::SeqCst);
    assert!(done.contains(r#""exit_code": 1"#), "{done}");
    assert!(done.contains(r#""stdout": "1\n2\n3\n""#), "{done}");
    assert!(
        done.contains("error[Z0705]: the run was cancelled before pass 4 of this loop"),
        "{done}"
    );
}

#[test]
fn a_window_of_the_browser_has_a_budget_by_default() {
    // The smaller of 3.5 GB and half of what the device reports; 3.5 GB where it reports none.
    assert_eq!(default_budget(None), LARGEST_DEFAULT);
    assert_eq!(default_budget(Some(8_000_000_000)), LARGEST_DEFAULT);
    assert_eq!(default_budget(Some(4_000_000_000)), 2_000_000_000);
    assert_eq!(default_budget(Some(7_000_000_000)), LARGEST_DEFAULT);
    assert_eq!(default_budget(Some(6_999_999_998)), 3_499_999_999);
    // On a device said to have 4 MB the shipped wages file, counted five times, does not fit.
    let host = Host::new("demo");
    let text = "let w = import(\"zeff:wages.csv\")\nprint(w.n_rows())\n";
    let (_, done) = run(&host, text, Some(4_000_000), never);
    assert!(done.contains(r#""exit_code": 1"#), "{done}");
    assert!(done.contains("more than the budget of 2.0 MB"), "{done}");
    // The project's own `memory` comes before the default.
    host.add_file(
        "zeff.toml",
        format!(
            "[project]\nname = \"demo\"\nzeff = \"{}\"\nedition = \"preview\"\nmemory = \"64MB\"\n",
            zeff_engine::VERSION
        )
        .as_bytes(),
    );
    let (_, done) = run(&host, text, Some(4_000_000), never);
    assert!(done.contains(r#""exit_code": 0"#), "{done}");
    // A project file that cannot be read is said, not passed over.
    host.add_file("zeff.toml", b"this is not a project file");
    let (told, done) = run(&host, text, None, never);
    assert!(told.is_empty());
    assert!(
        done.contains(r#""exit_code": 1"#) && done.contains("Z0709"),
        "{done}"
    );
}

// ----- the frames of a run, as Arrow bytes (step 33e2) -----

#[test]
fn a_frame_of_the_last_run_is_given_as_an_arrow_stream_with_its_labels_and_categories() {
    let host = Host::new("demo");
    let text = "let pay = frame(region = [\"north\", \"south\", \"north\"], wage = [23.5, NA, 31.25])\n    .add(region = category(region))\n    .label(wage, \"Hourly wage\")\nlet small = pay.where(wage > 30)\nlet n = pay.n_rows()\n";
    let (_, done) = run(&host, text, None, never);
    assert!(done.contains(r#""exit_code": 0"#), "{done}");
    // The outcome lists the frames its bindings hold, with their shapes; a number is no frame.
    assert!(
        done.ends_with(
            r#""frames": [{"name": "pay", "rows": 3, "variables": 2}, {"name": "small", "rows": 1, "variables": 2}]}"#
        ),
        "{done}"
    );
    let bytes = host.frame("pay").expect("the frame is there");
    // The bytes are an Arrow stream: read back, the table is the frame, type by type, value
    // by value, with the label and the category's levels.
    let table = zeff_columns::read_ipc(&bytes).expect("an Arrow stream");
    assert_eq!(table.names(), ["region", "wage"]);
    assert_eq!(table.rows(), 3);
    let region = table.column("region").unwrap();
    assert_eq!(region.ty(), zeff_columns::ColumnType::Category);
    assert_eq!(region.levels().unwrap(), ["north", "south"]);
    let wage = table.column("wage").unwrap();
    assert_eq!(wage.ty(), zeff_columns::ColumnType::Float);
    assert_eq!(
        wage.metadata().get(zeff_columns::MetadataKey::Label),
        Some("Hourly wage")
    );
    assert!(wage.is_na(1), "the missing value stays missing");
    assert!(!wage.is_na(0) && !wage.is_na(2));
    // Written again, the table is the same bytes: nothing was lost on the way.
    assert_eq!(zeff_columns::write_ipc(&table).unwrap(), bytes);
    // The selection is a frame of its own.
    let small = zeff_columns::read_ipc(&host.frame("small").unwrap()).unwrap();
    assert_eq!(small.rows(), 1);
    // A name that holds no frame gives none.
    assert!(host.frame("n").is_none());
    assert!(host.frame("nothing").is_none());
}

#[test]
fn the_frames_are_those_of_the_last_run_and_stay_where_a_run_stops() {
    let host = Host::new("demo");
    // A run that stops: the frame bound before the error is there, the one after is not.
    let (_, done) = run(
        &host,
        "let a = frame(x = [1, 2])\nerror(\"stop\")\nlet b = frame(y = [3])\n",
        None,
        never,
    );
    assert!(done.contains(r#""exit_code": 1"#), "{done}");
    assert!(
        done.ends_with(r#""frames": [{"name": "a", "rows": 2, "variables": 1}]}"#),
        "{done}"
    );
    assert!(host.frame("a").is_some() && host.frame("b").is_none());
    // The next run replaces them.
    let (_, done) = run(&host, "let c = frame(z = [1.5])\n", None, never);
    assert!(
        done.ends_with(r#""frames": [{"name": "c", "rows": 1, "variables": 1}]}"#),
        "{done}"
    );
    assert!(host.frame("a").is_none() && host.frame("c").is_some());
    // A run with no frame has none.
    let (_, done) = run(&host, "print(1)\n", None, never);
    assert!(done.ends_with(r#""frames": []}"#), "{done}");
}

/// The explained page of a code, for Zemp's log and Help pane (release 0.8.0, step 19): the
/// record of `zeff explain --format json` inside a line of type `explained`, by the code or by
/// a diagnostic's link; an error for a code no page explains; and the list by family.
#[test]
fn the_index_of_methods_and_a_method_are_given() {
    // Open decision #211, stage 2: the home page of the Help place lists the methods the
    // engine holds, and a method's page is every word of the engine's.
    let index = methods();
    assert!(!index.contains('\n'));
    assert!(
        index.starts_with(&format!(
            r#"{{"type": "methods", "version": "{}", "topics": [{{"name": "Linear regression", "slug": "linear-regression", "methods": [{{"name": "Ordinary least squares", "slug": "ordinary-least-squares", "summary": "A straight-line model of one outcome on several regressors, fitted by least squares.", "call": "reg(y ~ x1 + x2)"}}, "#,
            zeff_engine::VERSION
        )),
        "{index}"
    );
    // A method is asked for by its name, by its file name, or by the link a page carries.
    let page = method("Clustered standard errors");
    assert!(!page.contains('\n'));
    assert!(
        page.starts_with(
            r#"{"type": "method", "page": {"name": "Clustered standard errors", "slug": "clustered-standard-errors", "topic": "Linear regression", "topic_slug": "linear-regression", "summary": "Standard errors that let the rows of one cluster be correlated with each other.", "call": "reg(cluster:)", "about": ["#
        ),
        "{page}"
    );
    assert!(
        page.contains(r#""standard errors: clustered by worker (3,911 clusters, CR1)""#),
        "{page}"
    );
    assert!(
        page.contains(
            r#""uses": [{"function": "reg", "on": null, "summary": "Linear regression by least squares, with fixed effects", "options": [{"name": "cluster", "text": ""#
        ),
        "{page}"
    );
    // Where two functions share a name, the page says which it uses, for the link to open.
    assert!(
        method("Box plots").contains(
            r#"{"function": "boxplot", "on": "of a frame", "summary": "A box plot of a variable of a frame"#
        ),
        "{}",
        method("Box plots")
    );
    assert_eq!(method("clustered-standard-errors"), page);
    assert_eq!(method("zeff://method/clustered-standard-errors"), page);
    assert_eq!(
        method("no such method"),
        r#"{"type": "error", "message": "no method is called `no such method`"}"#
    );
}

#[test]
fn the_pages_of_the_language_and_one_of_them_are_given() {
    // Open decision #211, item 8: the Help place lists the pages of the language and opens
    // one by its name, its file name, the link a page carries or a word of the language.
    let list = language();
    assert!(!list.contains('\n'));
    assert!(
        list.starts_with(&format!(
            r#"{{"type": "language", "version": "{}", "pages": [{{"name": "Values and types", "slug": "values-and-types", "summary": "What a script computes with: numbers, text, true and false, dates, and the types they have.", "words": ["true", "false", "Int", "Float", "Str", "Bool"]}}, "#,
            zeff_engine::VERSION
        )),
        "{list}"
    );
    let page = language_page("Missing values");
    assert!(!page.contains('\n'));
    assert!(
        page.starts_with(
            r#"{"type": "language_page", "page": {"name": "Missing values", "slug": "missing-values", "summary": "One value, `NA`, for what is not known, and what every operation does when it meets it.", "about": ["#
        ),
        "{page}"
    );
    assert!(
        page.contains(r#""warning[W0201]: 211 rows with NA in wage were skipped (line 6)""#),
        "{page}"
    );
    assert!(
        page.contains(
            r#""functions": [{"name": "is_missing", "on": null, "summary": "True where x is NA"}, "#
        ),
        "{page}"
    );
    assert_eq!(language_page("missing-values"), page);
    assert_eq!(language_page("zeff://language/missing-values"), page);
    assert_eq!(language_page("NA"), page);
    assert_eq!(
        language_page("no such page"),
        r#"{"type": "error", "message": "no page of the language is called `no such page`"}"#
    );
}

#[test]
fn a_code_is_explained_and_the_codes_are_listed() {
    let line = explain("W1007");
    assert!(!line.contains('\n'));
    assert!(
        line.starts_with(r#"{"type": "explained", "page": {"code": "W1007", "kind": "warning", "title": "weak instruments", "#),
        "{line}"
    );
    assert_eq!(explain("zeff://explain/W1007"), line);
    assert_eq!(explain("w1007"), line);
    assert_eq!(
        explain("Z9999"),
        r#"{"type": "error", "message": "no code `Z9999` has an explained page"}"#
    );
    assert_eq!(
        explain(""),
        r#"{"type": "error", "message": "no code `` has an explained page"}"#
    );
    let codes = explained_codes();
    assert!(!codes.contains('\n'));
    assert!(
        codes.starts_with(
            r#"{"type": "codes", "families": [{"name": "Z00xx", "area": "Errors a script raises itself", "codes": [{"code": "Z0001", "kind": "error", "title": "the script stopped itself with error()"}]}, {"name": "Z01xx", "#
        ),
        "{codes}"
    );
    // Every code of the engine is in the list, once.
    for code in zeff_engine::explain::codes() {
        assert_eq!(
            codes.matches(&format!(r#"{{"code": "{code}", "#)).count(),
            1,
            "{code}"
        );
    }
}

/// "Report a problem" (release 0.8.0, step 20a): the report of a failing script as a line of
/// type `report`, with nothing written into the project; a result believed wrong with its
/// reference; and a line of type `error` where there is nothing to report.
#[test]
fn a_problem_is_reported_as_a_line_of_json_and_nothing_is_written() {
    let host = Host::new("demo");
    host.add_file("data/pay.csv", b"id,wage\n1,23.5\n2,19\n3,31.25\n");
    let script = "let pay = import(\"data/pay.csv\")\nprint(\"between\")\npay.mean(wagee)\n";
    let line = host.report_bug("scripts/main.zeff", script, None, None, "a test", None);
    assert!(!line.contains('\n'));
    assert!(
        line.starts_with(r#"{"type": "report", "name": "main-Z0101-"#),
        "{line}"
    );
    for part in [
        r##""kind": "error", "code": "Z0101", "kept": 2, "of": 3, "reduced": true, "files": ["data/pay.csv"], "text": "# Zeff bug report: an error, Z0101\n"##,
        r"- platform: a test\n",
        r"no variable `wagee` in `pay`",
    ] {
        assert!(line.contains(part), "{part}:\n{line}");
    }
    assert!(!line.contains("31.25"), "{line}");
    // A result believed wrong, with what it should be.
    let fine = "let pay = import(\"data/pay.csv\")\npay.mean(wage)\n";
    let wrong = host.report_bug(
        "scripts/main.zeff",
        fine,
        Some(2),
        Some(("r.txt", "[1] 24.58333\n")),
        "a test",
        None,
    );
    assert!(
        wrong.contains(r#""kind": "wrong result", "code": null, "kept": 2, "of": 2"#),
        "{wrong}"
    );
    assert!(wrong.contains(r"[1] 24.58333"), "{wrong}");
    // Nothing to report.
    let none = host.report_bug("scripts/main.zeff", fine, None, None, "a test", None);
    assert!(
        none.starts_with(
            r#"{"type": "error", "message": "the script ran without an error: there is nothing to report"#
        ),
        "{none}"
    );
    // Nothing was written into the project's reports.
    assert!(host.holds("data/pay.csv"));
    assert!(!host.holds(".zeff/reports"));
}

// ----- the plots of a run (open decision #197; release 0.9.0, step 25) -----

const PLOTS: &str = "let d = frame(x = [1.0, 2, 3, 4, 5, 6], y = [2.0, 1, 4, 3, 6, 5], g = [\"a\", \"b\", \"a\", \"b\", \"a\", \"b\"])\nlet p = d.scatter(x, y, color: g)\nlet n = d.n_rows()\nd.histogram(x, bins: 3)\nd.plot(x: x, y: y).lines().points().theme(minimal)\nprint(p)\nlet q = p\n";

/// The list of plots in a run's outcome.
fn plots_of(done: &str) -> &str {
    let from = done
        .find("\"plots\": [")
        .expect("the outcome lists its plots");
    let to = done.find("], \"frames\"").expect("the frames follow");
    &done[from..=to]
}

#[test]
fn the_outcome_of_a_run_lists_the_plots_its_statements_made() {
    let host = Host::new("demo");
    let (_, done) = run(&host, PLOTS, None, never);
    assert!(done.contains(r#""exit_code": 0"#), "{done}");
    // A plot a `let` binds, by its name; one a statement gives, by its line; a number is no
    // plot; a plot that is printed is listed where it was made and not again; a second name
    // for a plot is a plot.
    assert_eq!(
        plots_of(&done),
        r#""plots": [{"index": 0, "name": "p", "line": 2, "kind": "points", "theme": "journal", "themed": false}, {"index": 1, "name": null, "line": 4, "kind": "bars", "theme": "journal", "themed": false}, {"index": 2, "name": null, "line": 5, "kind": "lines, points", "theme": "minimal", "themed": true}, {"index": 3, "name": "q", "line": 7, "kind": "points", "theme": "journal", "themed": false}]"#
    );
    // The frames are listed as before, after them.
    assert!(
        done.ends_with(r#""frames": [{"name": "d", "rows": 6, "variables": 3}]}"#),
        "{done}"
    );
    // A run with no plot lists none, and the plots are those of the last run.
    let (_, done) = run(&host, "let n = 1\n", None, never);
    assert_eq!(plots_of(&done), r#""plots": []"#);
    assert!(
        host.plot_svg(0, 400.0, 300.0, None, None)
            .contains("the last run made no plot")
    );
    // A run that stops keeps the plots made before it stopped.
    let (_, done) = run(
        &host,
        "let d = frame(x = [1.0, 2, 3], y = [3.0, 1, 2])\nlet p = d.scatter(x, y)\nassert(d.n_rows() > 5, \"three rows are too few\")\nlet late = d.scatter(y, x)\n",
        None,
        never,
    );
    assert!(done.contains(r#""exit_code": 1"#), "{done}");
    assert_eq!(
        plots_of(&done),
        r#""plots": [{"index": 0, "name": "p", "line": 2, "kind": "points", "theme": "journal", "themed": false}]"#
    );
}

/// The drawing of a causal graph has no mark, and is listed as what it is, a diagram (found in
/// the coverage report of 10 December 2026, release 0.10.0, step 49a4).
#[test]
fn the_drawing_of_a_causal_graph_is_listed_as_a_diagram() {
    let host = Host::new("demo");
    let (_, done) = run(
        &host,
        "let g = dag {\n    z -> x -> y\n    z -> y\n}\nlet drawn = g.plot()\n",
        None,
        never,
    );
    assert!(done.contains(r#""exit_code": 0"#), "{done}");
    assert_eq!(
        plots_of(&done),
        r#""plots": [{"index": 0, "name": "drawn", "line": 5, "kind": "diagram", "theme": "journal", "themed": false}]"#
    );
    assert!(host.plot_svg(0, 400.0, 300.0, None, None).contains("<svg"));
}

/// The SVG text of a line of JSON of type `plot`.
fn svg_of(line: &str) -> String {
    assert!(line.starts_with(r#"{"type": "plot", "#), "{line}");
    let from = line.find("\"svg\": \"").expect("an svg") + 8;
    // The picture is the last member, or the frame of a view follows it.
    let to = line.rfind("\", \"frame\": {").unwrap_or(line.len() - 2);
    let escaped = &line[from..to];
    // The few escapes a JSON string of an SVG has.
    escaped
        .replace("\\n", "\n")
        .replace("\\\"", "\"")
        .replace("\\\\", "\\")
}

/// The finish line of the step: a plot laid out again at the size of a page is, byte for
/// byte, the file `export` writes at that size, with no `export` in the script that made it.
#[test]
fn a_plot_laid_out_again_is_the_file_export_writes_at_that_size() {
    let host = Host::new("demo");
    let exporting = format!(
        "{PLOTS}p.export(\"output/one.svg\", size: one_column)\np.export(\"output/two.svg\", size: two_column)\np.export(\"output/slide.svg\", size: slide)\np.export(\"output/own.svg\", size: [120, 80])\n"
    );
    let (_, done) = run(&host, &exporting, None, never);
    assert!(done.contains(r#""exit_code": 0"#), "{done}");
    // The same plot from a run that exports nothing.
    let plain = Host::new("demo");
    let (_, done) = run(&plain, PLOTS, None, never);
    assert!(done.contains(r#""exit_code": 0"#), "{done}");
    for (file, wide, high) in [
        ("output/one.svg", 89.0, 66.0),
        ("output/two.svg", 183.0, 110.0),
        ("output/slide.svg", 254.0, 143.0),
        ("output/own.svg", 120.0, 80.0),
    ] {
        let exported = String::from_utf8(host.file(file).expect("the exported file")).unwrap();
        // Millimetres to points as the layout has it: multiplied before it is divided.
        let (width, height) = (wide * 72.0 / 25.4, high * 72.0 / 25.4);
        let laid = svg_of(&plain.plot_svg(0, width, height, None, None));
        assert!(
            exported.starts_with("<svg") || exported.starts_with("<?xml"),
            "{file}"
        );
        assert_eq!(laid, exported, "{file}: not the same bytes");
        // The second name of the same plot gives the same picture.
        assert_eq!(
            svg_of(&plain.plot_svg(3, width, height, None, None)),
            exported,
            "{file}"
        );
    }
    assert!(host.file("output/nothing.svg").is_none());
}

#[test]
fn a_plot_is_drawn_at_any_size_and_theme_without_a_new_run() {
    let host = Host::new("demo");
    let (told, done) = run(&host, PLOTS, None, never);
    assert!(done.contains(r#""exit_code": 0"#), "{done}");
    let events = told.len();
    // Three sizes of a pane, one after another: each is a page of that size, and no run is
    // made for it.
    let mut seen = Vec::new();
    for (width, height) in [(320.0, 240.0), (640.5, 480.25), (1280.0, 720.0)] {
        let line = host.plot_svg(0, width, height, None, None);
        assert!(
            line.starts_with(&format!(
                r#"{{"type": "plot", "index": 0, "width": {width}, "height": {height}, "theme": "journal", "svg": "#
            )),
            "{}",
            &line[..line.len().min(160)]
        );
        let svg = svg_of(&line);
        assert!(
            svg.contains(&format!("width=\"{width}\""))
                || svg.contains(&format!("0 0 {width} {height}")),
            "{}",
            &svg[..svg.len().min(300)]
        );
        assert!(svg.trim_end().ends_with("</svg>"));
        seen.push(svg);
    }
    assert!(seen[0] != seen[1] && seen[1] != seen[2]);
    // The same size twice is the same bytes.
    assert_eq!(svg_of(&host.plot_svg(0, 320.0, 240.0, None, None)), seen[0]);
    // Another theme than the plot's own, and the plot's own named.
    let minimal = svg_of(&host.plot_svg(0, 320.0, 240.0, Some("minimal"), None));
    assert_ne!(minimal, seen[0]);
    assert_eq!(
        svg_of(&host.plot_svg(0, 320.0, 240.0, Some("journal"), None)),
        seen[0]
    );
    assert!(
        host.plot_svg(0, 320.0, 240.0, Some("slide"), None)
            .starts_with(
                r#"{"type": "plot", "index": 0, "width": 320, "height": 240, "theme": "slide""#
            )
            || host
                .plot_svg(0, 320.0, 240.0, Some("slide"), None)
                .contains("\"of_size\": true")
    );
    // The plot whose script gave it a theme keeps it where none is asked for.
    assert!(
        host.plot_svg(2, 400.0, 300.0, None, None)
            .contains(r#""theme": "minimal""#)
    );
    // What cannot be given is said, and whether the size is at fault.
    let small = host.plot_svg(0, 40.0, 30.0, None, None);
    assert!(
        small.starts_with(
            r#"{"type": "error", "message": "a page of 14.1 by 10.6 mm is too small for this plot"#
        ),
        "{small}"
    );
    assert!(small.ends_with(r#""of_size": true}"#), "{small}");
    assert!(
        host.plot_svg(0, 0.0, 300.0, None, None)
            .contains(r#""of_size": true"#)
    );
    assert!(
        host.plot_svg(0, f64::NAN, 300.0, None, None)
            .contains(r#""type": "error""#)
    );
    assert_eq!(
        host.plot_svg(0, 400.0, 300.0, Some("dark"), None),
        r#"{"type": "error", "message": "`dark` is no theme of a plot: `journal`, `minimal`, `slide` or `screen`"}"#
    );
    assert_eq!(
        host.plot_svg(9, 400.0, 300.0, None, None),
        r#"{"type": "error", "message": "the last run made 4 plots, numbered 0 to 3, and none is numbered 9"}"#
    );
    // No run was made for any of it: nothing more was told.
    assert_eq!(told.len(), events);
}

/// The theme `screen` in the layout step (open decision #349, points 2 and 4): a kept plot
/// is turned from light to dark and back, and laid out at another size, without a run; a
/// plot whose script gives it a dark form keeps it where none is asked for; and the dark
/// form of another theme is refused.
#[test]
fn a_plot_is_turned_from_light_to_dark_and_back_without_a_new_run() {
    let host = Host::new("demo");
    let script = format!("{PLOTS}d.scatter(x, y).theme(screen, mode: dark)\n");
    let (told, done) = run(&host, &script, None, never);
    assert!(done.contains(r#""exit_code": 0"#), "{done}");
    let events = told.len();
    // The run's list says which plots have a theme of their script's, and a dark form.
    assert!(
        plots_of(&done).ends_with(
            r#"{"index": 4, "name": null, "line": 8, "kind": "points", "theme": "screen", "mode": "dark", "themed": true}]"#
        ),
        "{}",
        plots_of(&done)
    );
    // Light, dark, and light again: the first and the third are the same bytes.
    let light = host.plot_svg(0, 480.0, 320.0, Some("screen"), None);
    assert!(
        light.starts_with(
            r#"{"type": "plot", "index": 0, "width": 480, "height": 320, "theme": "screen", "svg": "#
        ),
        "{}",
        &light[..light.len().min(160)]
    );
    let dark = host.plot_svg(0, 480.0, 320.0, Some("screen"), Some("dark"));
    assert!(
        dark.starts_with(
            r#"{"type": "plot", "index": 0, "width": 480, "height": 320, "theme": "screen", "mode": "dark", "svg": "#
        ),
        "{}",
        &dark[..dark.len().min(160)]
    );
    let (light, dark) = (svg_of(&light), svg_of(&dark));
    assert_ne!(light, dark);
    assert!(light.contains("#FFFFFF") && !light.contains("#15171D"));
    assert!(dark.contains("#15171D") && !dark.contains("#FFFFFF"));
    assert_eq!(
        svg_of(&host.plot_svg(0, 480.0, 320.0, Some("screen"), Some("light"))),
        light
    );
    // The plot is the same in both: the marks stand where they stood.
    let places = |svg: &str| svg.matches("<circle").count() + svg.matches("<path").count();
    assert_eq!(places(&light), places(&dark));
    // Another size, in the dark form.
    let wide = svg_of(&host.plot_svg(0, 960.0, 540.0, Some("screen"), Some("dark")));
    assert!(wide != dark && wide.contains("#15171D"));
    // Neither is the plot's own theme, which is still given where none is asked for.
    let own = svg_of(&host.plot_svg(0, 480.0, 320.0, None, None));
    assert!(own != light && own != dark);
    // A plot whose script gives it the dark form keeps it, and is turned light when asked.
    let kept = host.plot_svg(4, 480.0, 320.0, None, None);
    assert!(
        kept.contains(r#""theme": "screen", "mode": "dark", "svg""#),
        "{}",
        &kept[..kept.len().min(160)]
    );
    assert_eq!(
        svg_of(&kept),
        svg_of(&host.plot_svg(4, 480.0, 320.0, Some("screen"), Some("dark")))
    );
    let turned = host.plot_svg(4, 480.0, 320.0, None, Some("light"));
    assert!(
        turned.contains(r#""theme": "screen", "svg""#),
        "{}",
        &turned[..turned.len().min(160)]
    );
    assert!(svg_of(&turned).contains("#FFFFFF"));
    // The dark form is `screen`'s alone in this release, and a form has one of two names.
    assert_eq!(
        host.plot_svg(0, 480.0, 320.0, Some("journal"), Some("dark")),
        r#"{"type": "error", "message": "`dark` is the dark form of `screen`, and `journal` has none"}"#
    );
    assert_eq!(
        host.plot_svg(0, 480.0, 320.0, None, Some("dark")),
        r#"{"type": "error", "message": "`dark` is the dark form of `screen`, and `journal` has none"}"#
    );
    assert_eq!(
        host.plot_svg(0, 480.0, 320.0, Some("screen"), Some("auto")),
        r#"{"type": "error", "message": "`auto` is no form of a theme: `light` or `dark`"}"#
    );
    // No run was made for any of it: nothing more was told.
    assert_eq!(told.len(), events);
}

#[test]
fn a_plot_is_given_as_its_scene() {
    let host = Host::new("demo");
    let (_, done) = run(&host, PLOTS, None, never);
    assert!(done.contains(r#""exit_code": 0"#), "{done}");
    let line = host.plot_scene(0);
    assert!(
        line.starts_with(r#"{"type": "scene", "index": 0, "scene": {"zeff_scene": "#),
        "{}",
        &line[..200]
    );
    // The scene holds what an interface reads a mark by: the scales with their limits and
    // breaks, and the values of the layer in the units of the data.
    for part in [
        r#""scales": ["#,
        r#""id": "x""#,
        r#""limits": ["#,
        r#""breaks": ["#,
        r#""panels": ["#,
        r#""layers": ["#,
    ] {
        assert!(
            line.contains(part),
            "{part} in {}",
            &line[..line.len().min(600)]
        );
    }
    assert!(line.ends_with("}}"));
    // The plot of two layers has two.
    assert!(
        host.plot_scene(2).matches(r#""mark": "#).count() >= 2,
        "{}",
        host.plot_scene(2)
    );
    assert_eq!(
        host.plot_scene(7),
        r#"{"type": "error", "message": "the last run made no plot numbered 7"}"#
    );
}

// ----- each statement of a run (open decision #175, C5; release 0.9.0, step 26a) -----

// ----- what a mark stands for, read without a run (open decision #350, points 2 and 7;
// release 0.11.0, step 39) -----

/// The sample project of the plots, as the project holds it.
const PLOTS_SAMPLE: &str = include_str!("../../../samples/plots/scripts/main.zeff");

/// The script of the sample with each of its fifteen figures kept under a name and no file
/// written: the statements that only export are left out, and the two figures the sample
/// exports without naming them are named.
fn figures_of_the_sample() -> String {
    let mut script = String::new();
    for line in PLOTS_SAMPLE.lines() {
        let name = line.split('.').next().unwrap_or_default();
        let only_exports = line.contains(".export(")
            && !name.is_empty()
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            && line[name.len()..].starts_with(".export(");
        if only_exports {
            continue;
        }
        script.push_str(line);
        script.push('\n');
    }
    for (written, named) in [
        (
            "w2010.scatter(educ, log(wage), fit: linear, color: union).export(\"output/fig14_scatter.svg\")",
            "let shorthand = w2010.scatter(educ, log(wage), fit: linear, color: union)",
        ),
        (
            "fit.coef_plot().export(\"output/fig15_coefficients.svg\")",
            "let coefficients = fit.coef_plot()",
        ),
    ] {
        assert_eq!(script.matches(written).count(), 1, "{written}");
        script = script.replace(written, named);
    }
    assert!(!script.contains(".export("));
    script
}

/// The numbers of a member of a layer of a scene, `null` as not a number.
fn numbers_of(layer: &zeff_engine::result_schema::json::Json, member: &str) -> Vec<f64> {
    layer
        .get(member)
        .and_then(|list| list.as_array())
        .map(|list| {
            list.iter()
                .map(|n| n.as_float().unwrap_or(f64::NAN))
                .collect()
        })
        .unwrap_or_default()
}

/// The values a layer says under a name, if it says them.
fn said_of(layer: &zeff_engine::result_schema::json::Json, name: &str) -> Option<Vec<f64>> {
    layer
        .get("values")?
        .as_array()?
        .iter()
        .find(|shown| shown.get("name").and_then(|n| n.as_str()) == Some(name))
        .map(|shown| numbers_of(shown, "values"))
}

#[test]
fn every_figure_of_the_plots_sample_gives_its_values_without_a_run() {
    let host = Host::new("demo");
    let (told, done) = run(&host, &figures_of_the_sample(), None, never);
    assert!(done.contains(r#""exit_code": 0"#), "{done}");
    let events = told.len();
    let listed = plots_of(&done);
    for name in [
        "schooling",
        "logged",
        "by_union",
        "by_hours",
        "sized",
        "by_industry",
        "trend",
        "industries",
        "shape",
        "boxes",
        "stacked",
        "grid",
        "panels",
        "shorthand",
        "coefficients",
    ] {
        assert!(
            listed.contains(&format!("\"name\": \"{name}\"")),
            "{name} in {listed}"
        );
    }
    let figures = listed.matches("\"index\": ").count();
    assert!(figures >= 15, "{listed}");
    // What each kind of layer is read by, and how often it was met.
    let (mut by_row, mut counted, mut boxed, mut curves, mut fixed, mut estimates) =
        (0, 0, 0, 0, 0, 0);
    for index in 0..figures {
        let line = host.plot_scene(index);
        let scene = parsed(&line);
        let panels = scene
            .get("scene")
            .and_then(|scene| scene.get("panels"))
            .and_then(|panels| panels.as_array())
            .unwrap_or_else(|| panic!("no panels in figure {index}"));
        for panel in panels {
            for layer in panel.get("layers").and_then(|l| l.as_array()).unwrap() {
                let mark = layer.get("mark").and_then(|m| m.as_str()).unwrap();
                let marks = numbers_of(layer, "x")
                    .len()
                    .max(numbers_of(layer, "y").len());
                let rows = layer
                    .get("rows")
                    .and_then(|rows| rows.as_array())
                    .map_or(0, |rows| rows.len());
                let at = format!("figure {index}, {mark}");
                let computed = layer.get("computed").and_then(|how| how.as_str());
                match (mark, computed) {
                    // A bin holds its rows between `x` less half its `span` and `x` and
                    // half its `span`, and says how many they are; so does a bar that
                    // counts rows.
                    ("bars", Some("bins" | "count")) => {
                        let count = said_of(layer, "count").unwrap_or_else(|| panic!("{at}"));
                        assert_eq!((count.len(), rows), (marks, 0), "{at}");
                        assert_eq!(numbers_of(layer, "span").len(), marks, "{at}");
                        assert!(count.iter().all(|n| *n >= 0.0 && n.fract() == 0.0), "{at}");
                        counted += 1;
                    }
                    // A box has its five numbers and says how many values they are of.
                    ("boxplot", Some("boxplot")) => {
                        let count = said_of(layer, "count").unwrap_or_else(|| panic!("{at}"));
                        assert_eq!(count.len(), marks, "{at}");
                        for member in ["low", "middle", "y"] {
                            assert_eq!(numbers_of(layer, member).len(), marks, "{at}, {member}");
                        }
                        assert!(layer.get("whiskers").is_some(), "{at}");
                        boxed += 1;
                    }
                    // A curve the engine computed is read by its places, and says nothing
                    // of a row.
                    ("lines" | "ribbon", Some("density" | "fit")) => {
                        assert!(marks > 0 && layer.get("values").is_none(), "{at}");
                        curves += 1;
                    }
                    // A line across the panel and a word set at a place are where the
                    // script put them.
                    ("hline" | "vline" | "text", None) if rows == 0 => fixed += 1,
                    // Every other mark is drawn from one row and read by it, and an
                    // estimate says its standard error and its p value beside it.
                    (_, None) => {
                        assert!(
                            rows == marks && marks > 0,
                            "{at}: {rows} rows, {marks} marks"
                        );
                        if let Some(errors) = said_of(layer, "se") {
                            let p = said_of(layer, "p").unwrap_or_else(|| panic!("{at}"));
                            assert_eq!((errors.len(), p.len()), (marks, marks), "{at}");
                            assert!(errors.iter().all(|e| *e > 0.0), "{at}");
                            assert!(p.iter().all(|p| (0.0..=1.0).contains(p)), "{at}");
                            estimates += 1;
                        }
                        by_row += 1;
                    }
                    (_, Some(how)) => panic!("{at}: computed as `{how}`"),
                }
            }
        }
    }
    assert!(
        by_row >= 15 && counted >= 1 && boxed >= 1 && curves >= 3 && fixed >= 3 && estimates == 2,
        "{by_row} by row, {counted} counted, {boxed} boxed, {curves} curves, {fixed} fixed, {estimates} of estimates"
    );
    // No run was made for any of it: nothing more was told.
    assert_eq!(told.len(), events);
}

#[test]
fn the_scene_of_a_kept_plot_says_what_its_marks_stand_for() {
    let host = Host::new("demo");
    let (_, done) = run(
        &host,
        "let d = frame(x = [1.0, 2, 3, 4, 5, 6, 7, 8], y = [2.1, 3.9, 6.2, 7.8, 9.0, 11.5, 13.2, 15.1], g = [\"a\", \"b\", \"a\", \"b\", \"a\", \"b\", \"a\", \"a\"])\nlet h = d.histogram(x, bins: 4)\nlet b = d.plot(x: g).bars()\nlet k = d.plot(x: g, y: y).boxplot()\nlet m = d.reg(y ~ x)\nlet c = m.coef_plot()\n",
        None,
        never,
    );
    assert!(done.contains(r#""exit_code": 0"#), "{done}");
    let layer = |index: usize, at: usize| {
        let scene = parsed(&host.plot_scene(index));
        scene
            .get("scene")
            .and_then(|scene| scene.get("panels"))
            .and_then(|panels| panels.as_array())
            .and_then(|panels| panels[0].get("layers"))
            .and_then(|layers| layers.as_array())
            .map(|layers| layers[at].clone())
            .unwrap_or_else(|| panic!("no layer {at} in figure {index}"))
    };
    // Eight values in four bins of two.
    assert_eq!(said_of(&layer(0, 0), "count"), Some(vec![2.0; 4]));
    // Five rows of `a` and three of `b`, of eight.
    assert_eq!(said_of(&layer(1, 0), "count"), Some(vec![5.0, 3.0]));
    assert_eq!(said_of(&layer(1, 0), "share"), Some(vec![0.625, 0.375]));
    assert_eq!(said_of(&layer(2, 0), "count"), Some(vec![5.0, 3.0]));
    // The slope of `y` on `x`: R's `summary(lm(y ~ x))` gives its standard error as
    // 0.04231357226 and its p value as 9.885321917e-9 (R 4.6.0).
    let slope = layer(3, 2);
    let (error, p) = (
        said_of(&slope, "se").unwrap()[0],
        said_of(&slope, "p").unwrap()[0],
    );
    assert!((error - 0.042_313_572_26).abs() < 5e-12, "{error}");
    assert!((p / 9.885_321_917e-9 - 1.0).abs() < 5e-10, "{p}");
    // A plot that says nothing more has no such member.
    let (_, done) = run(&host, PLOTS, None, never);
    assert!(done.contains(r#""exit_code": 0"#), "{done}");
    assert!(!host.plot_scene(0).contains("\"values\": [{"));
}

// ----- a kept plot under a view (open decision #350, points 3, 4 and 7; release 0.11.0,
// step 39a) -----

/// The two numbers of a member of an object, as they are written.
fn pair_of(object: &zeff_engine::result_schema::json::Json, member: &str) -> Option<(f64, f64)> {
    let numbers = numbers_of(object, member);
    (numbers.len() == 2).then(|| (numbers[0], numbers[1]))
}

/// The frame of a `plot` answer.
fn frame_in(line: &str) -> zeff_engine::result_schema::json::Json {
    parsed(line)
        .get("frame")
        .cloned()
        .unwrap_or_else(|| panic!("no frame in {}", &line[..line.len().min(200)]))
}

#[test]
fn a_plot_is_laid_out_under_a_view_without_a_new_run() {
    let host = Host::new("demo");
    let (told, done) = run(&host, PLOTS, None, never);
    assert!(done.contains(r#""exit_code": 0"#), "{done}");
    let events = told.len();
    // A view that asks nothing: the picture of `plot`, and the frame of its layout.
    let plain = host.plot_svg(0, 480.0, 320.0, None, None);
    let framed = host.plot_view(0, 480.0, 320.0, None, None, "{}");
    assert_eq!(svg_of(&framed), svg_of(&plain));
    assert!(!plain.contains("\"frame\""));
    let frame = frame_in(&framed);
    assert_eq!(
        frame.get("coord").and_then(|c| c.as_str()),
        Some("cartesian")
    );
    let panels = frame.get("panels").and_then(|p| p.as_array()).unwrap();
    assert_eq!(panels.len(), 1);
    let number = |object: &zeff_engine::result_schema::json::Json, member: &str| {
        object.get(member).and_then(|n| n.as_float()).unwrap()
    };
    let (left, top, wide, high) = (
        number(&panels[0], "left"),
        number(&panels[0], "top"),
        number(&panels[0], "width"),
        number(&panels[0], "height"),
    );
    assert!(left > 0.0 && top > 0.0 && left + wide < 480.0 && top + high < 320.0);
    assert!(wide > 200.0 && high > 150.0, "{wide} by {high}");
    // The scales of the panel are those of the scene.
    let scene = parsed(&host.plot_scene(0));
    let scales = scene
        .get("scene")
        .and_then(|s| s.get("scales"))
        .and_then(|s| s.as_array())
        .unwrap();
    for (side, id) in [("across", "x"), ("up", "y")] {
        let of_scene = scales
            .iter()
            .find(|scale| scale.get("id").and_then(|i| i.as_str()) == Some(id))
            .unwrap();
        let of_frame = panels[0].get(side).unwrap();
        assert_eq!(of_frame.get("scale").and_then(|s| s.as_str()), Some(id));
        assert_eq!(
            of_frame.get("kind").and_then(|k| k.as_str()),
            Some("linear")
        );
        assert_eq!(pair_of(of_frame, "limits"), pair_of(of_scene, "limits"));
    }
    // The two keys of the legend, one under the other at the right of the panel, none hidden.
    let keys = frame.get("keys").and_then(|k| k.as_array()).unwrap();
    assert_eq!(keys.len(), 2);
    for (at, key) in keys.iter().enumerate() {
        assert_eq!(key.get("place").and_then(|p| p.as_count()), Some(at + 1));
        assert_eq!(key.get("hidden").and_then(|h| h.as_bool()), Some(false));
        assert_eq!(
            key.get("scales").map(|s| s.line()),
            Some("[\"color\"]".to_string())
        );
        assert!(number(key, "left") > left + wide && number(key, "width") > 0.0);
    }
    assert!(number(&keys[1], "top") >= number(&keys[0], "top") + number(&keys[0], "height") - 1e-9);
    let limits = frame.get("limits").unwrap();
    assert_eq!(limits.line(), "{\"x\": null, \"y\": null}");
    // Limits along `x`, and `y` fitted to the rows in sight: `x` from 2 to 5 holds `y` of 1,
    // 4, 3 and 6, so `y` runs from 1 to 6 with a twentieth of 5 beyond each end.
    let zoomed = host.plot_view(
        0,
        480.0,
        320.0,
        None,
        None,
        r#"{"x": [1.5, 5.5], "fit": true}"#,
    );
    let frame = frame_in(&zoomed);
    let limits = frame.get("limits").unwrap();
    assert_eq!(pair_of(limits, "x"), Some((1.5, 5.5)));
    assert_eq!(pair_of(limits, "y"), Some((0.75, 6.25)));
    let panel = &frame.get("panels").and_then(|p| p.as_array()).unwrap()[0];
    assert_eq!(
        pair_of(panel.get("across").unwrap(), "limits"),
        Some((1.5, 5.5))
    );
    assert_ne!(svg_of(&zoomed), svg_of(&plain));
    // The same figure, byte for byte, as the script that says those limits makes: what a
    // viewer's Save writes.
    let written = PLOTS.replace(
        "let p = d.scatter(x, y, color: g)\n",
        "let p = d.scatter(x, y, color: g).scale_x(limits: [1.5, 5.5]).scale_y(limits: [0.75, 6.25])\n",
    );
    assert_ne!(written, PLOTS);
    let other = Host::new("demo");
    let (_, done) = run(&other, &written, None, never);
    assert!(done.contains(r#""exit_code": 0"#), "{done}");
    assert_eq!(
        svg_of(&other.plot_svg(0, 480.0, 320.0, None, None)),
        svg_of(&zoomed)
    );
    // And its scene under the view is the scene of that script's plot.
    assert_eq!(
        host.scene_view(0, r#"{"x": [1.5, 5.5], "fit": true}"#),
        other.plot_scene(0)
    );
    // A key switched off: its marks are gone, the key is said to be hidden, and the other
    // group is where it was.
    let off = r#"{"hidden": [{"scale": "color", "place": 1}]}"#;
    let hidden = host.plot_view(0, 480.0, 320.0, None, None, off);
    let frame = frame_in(&hidden);
    let keys = frame.get("keys").and_then(|k| k.as_array()).unwrap();
    assert_eq!(
        keys.iter()
            .map(|key| key.get("hidden").and_then(|h| h.as_bool()))
            .collect::<Vec<_>>(),
        [Some(true), Some(false)]
    );
    assert_ne!(svg_of(&hidden), svg_of(&plain));
    let seen = parsed(&host.scene_view(0, off));
    let seen = seen.get("scene").unwrap();
    assert_eq!(
        seen.get("hidden").map(|h| h.line()),
        Some("[{\"scale\": \"color\", \"place\": 1}]".to_string())
    );
    let layer = &seen
        .get("panels")
        .and_then(|p| p.as_array())
        .and_then(|p| p[0].get("layers"))
        .and_then(|l| l.as_array())
        .unwrap()[0];
    // The rows of `b` are 2, 4 and 6.
    assert_eq!(numbers_of(layer, "rows"), [2.0, 4.0, 6.0]);
    assert_eq!(numbers_of(layer, "x"), [2.0, 4.0, 6.0]);
    assert_eq!(numbers_of(layer, "y"), [1.0, 3.0, 5.0]);
    // In the dark form of the screen's theme too.
    let dark = host.plot_view(0, 480.0, 320.0, Some("screen"), Some("dark"), off);
    assert!(dark.contains(r#""theme": "screen", "mode": "dark", "svg""#));
    assert!(dark.contains("\"frame\": {"));
    // What a view cannot ask is answered in plain words, and nothing is drawn.
    for (view, message) in [
        (
            "[1, 2]",
            "a view is an object with any of `x`, `y`, `fit` and `hidden`, as in `{\"x\": [0, 10], \"fit\": true}`",
        ),
        (
            r#"{"zoom": 2}"#,
            "`zoom` is no part of a view, which has any of `x`, `y`, `fit` and `hidden`",
        ),
        (
            r#"{"x": [1]}"#,
            "`x` of a view is the two limits of the axis, as in `[0, 10]`",
        ),
        (
            r#"{"y": ["a", "b"]}"#,
            "`y` of a view is the two limits of the axis, as in `[0, 10]`",
        ),
        (r#"{"fit": 1}"#, "`fit` of a view is `true` or `false`"),
        (
            r#"{"hidden": [{"scale": "color"}]}"#,
            "`hidden` of a view is a list of keys, each with its `scale` and its `place` from 1, as in `[{\"scale\": \"color\", \"place\": 2}]`",
        ),
        (
            r#"{"x": [5, 2]}"#,
            "the limits of the `x` axis are two numbers, the lower below the upper, and 5 and 2 were given",
        ),
        (
            r#"{"hidden": [{"scale": "color", "place": 3}]}"#,
            "the legend of `color` has 2 keys, numbered from 1, and key 3 was asked for",
        ),
    ] {
        let answer = parsed(&host.plot_view(0, 480.0, 320.0, None, None, view));
        assert_eq!(
            answer.get("type").and_then(|t| t.as_str()),
            Some("error"),
            "{view}"
        );
        assert_eq!(
            answer.get("message").and_then(|m| m.as_str()),
            Some(message),
            "{view}"
        );
        let answer = parsed(&host.scene_view(0, view));
        assert_eq!(
            answer.get("message").and_then(|m| m.as_str()),
            Some(message),
            "{view}"
        );
    }
    // A fault of the view is not one of the size.
    assert!(
        host.plot_view(0, 480.0, 320.0, None, None, r#"{"x": [5, 2]}"#)
            .contains("\"of_size\": false")
    );
    assert_eq!(
        host.plot_view(9, 480.0, 320.0, None, None, "{}"),
        r#"{"type": "error", "message": "the last run made 4 plots, numbered 0 to 3, and none is numbered 9"}"#
    );
    assert_eq!(
        host.scene_view(9, "{}"),
        r#"{"type": "error", "message": "the last run made no plot numbered 9"}"#
    );
    // No run was made for any of it: nothing more was told.
    assert_eq!(told.len(), events);
}

#[test]
fn every_figure_of_the_plots_sample_is_laid_out_within_limits_without_a_run() {
    use zeff_engine::result_schema::json::Json;
    let host = Host::new("demo");
    let (told, done) = run(&host, &figures_of_the_sample(), None, never);
    assert!(done.contains(r#""exit_code": 0"#), "{done}");
    let events = told.len();
    let figures = plots_of(&done).matches("\"index\": ").count();
    let (mut zoomed, mut refused, mut keyed) = (0, 0, 0);
    for index in 0..figures {
        let plain = host.plot_view(index, 720.0, 480.0, None, None, "{}");
        assert_eq!(
            svg_of(&plain),
            svg_of(&host.plot_svg(index, 720.0, 480.0, None, None)),
            "figure {index}"
        );
        let frame = frame_in(&plain);
        let flipped = frame.get("coord").and_then(|c| c.as_str()) == Some("flip");
        let panels = frame.get("panels").and_then(|p| p.as_array()).unwrap();
        assert!(!panels.is_empty(), "figure {index}");
        // Each axis in turn: the middle half of an axis of numbers or of dates, the other
        // fitted, and an axis of categories refused in plain words.
        for (aesthetic, side) in [
            ("x", if flipped { "up" } else { "across" }),
            ("y", if flipped { "across" } else { "up" }),
        ] {
            let scale = panels[0].get(side).unwrap();
            if matches!(scale, Json::Null) {
                continue;
            }
            assert_eq!(
                scale.get("scale").and_then(|s| s.as_str()),
                Some(aesthetic),
                "figure {index}"
            );
            let kind = scale.get("kind").and_then(|k| k.as_str()).unwrap();
            let (lower, upper) = pair_of(scale, "limits").unwrap();
            // The middle half as the scale places its values.
            let (from, to) = match kind {
                "log" => (
                    lower * (upper / lower).powf(0.25),
                    lower * (upper / lower).powf(0.75),
                ),
                _ => (
                    lower + (upper - lower) * 0.25,
                    lower + (upper - lower) * 0.75,
                ),
            };
            let view = format!("{{\"{aesthetic}\": [{from:?}, {to:?}], \"fit\": true}}");
            let answer = host.plot_view(index, 720.0, 480.0, None, None, &view);
            if kind == "category" {
                assert!(
                    answer.contains(&format!(
                        "the `{aesthetic}` axis is of categories, which have their places and take no limits"
                    )),
                    "figure {index}: {answer}"
                );
                refused += 1;
                continue;
            }
            let seen = frame_in(&answer);
            assert_eq!(
                pair_of(seen.get("limits").unwrap(), aesthetic),
                Some((from, to)),
                "figure {index}"
            );
            let panel = &seen.get("panels").and_then(|p| p.as_array()).unwrap()[0];
            // A panel that scales the axis for itself keeps its own; elsewhere the scale is
            // the range in sight.
            let now = pair_of(panel.get(side).unwrap(), "limits").unwrap();
            let scene = host.scene_view(index, &view);
            if !scene.contains("\"own\"") {
                assert_eq!(now, (from, to), "figure {index}, {aesthetic}");
            }
            assert_ne!(
                svg_of(&answer),
                svg_of(&plain),
                "figure {index}, {aesthetic}"
            );
            zoomed += 1;
        }
        // Each key of each legend switched off in turn.
        let keys = frame.get("keys").and_then(|k| k.as_array()).unwrap();
        for key in keys {
            let scale = key
                .get("scales")
                .and_then(|s| s.as_array())
                .and_then(|s| s[0].as_str())
                .unwrap();
            let place = key.get("place").and_then(|p| p.as_count()).unwrap();
            let view = format!("{{\"hidden\": [{{\"scale\": \"{scale}\", \"place\": {place}}}]}}");
            let answer = host.plot_view(index, 720.0, 480.0, None, None, &view);
            if scale == "size" {
                // The keys of a legend of sizes are steps of a scale of numbers, not groups.
                assert!(
                    answer.contains("this plot has no legend of `size`"),
                    "{answer}"
                );
                continue;
            }
            let seen = frame_in(&answer);
            let now = seen.get("keys").and_then(|k| k.as_array()).unwrap();
            assert_eq!(now.len(), keys.len(), "figure {index}");
            let hidden = now
                .iter()
                .filter(|key| key.get("hidden").and_then(|h| h.as_bool()) == Some(true))
                .count();
            assert!(hidden >= 1, "figure {index}, {scale} {place}");
            keyed += 1;
        }
    }
    assert!(
        zoomed >= 20 && refused >= 3 && keyed >= 10,
        "{zoomed} zoomed, {refused} refused, {keyed} keys"
    );
    // No run was made for any of it: nothing more was told.
    assert_eq!(told.len(), events);
}

// ----- the parts and the paths of a causal graph (open decision #350, point 8; release
// 0.11.0, step 39b) -----

/// The graph of the sample project `causal_graph`, drawn for no question and for the effect
/// of the course on output.
const GRAPH: &str = "let g = dag {\n    ability -> training -> productivity\n    ability -> productivity\n    training -> tenure -> productivity\n    [offer, distance, age] -> training\n    site -> region -> training\n    site -> productivity\n    latent ability\n}\nlet plain = g.plot()\nlet asked = g.plot(exposure: training, outcome: productivity)\n";

#[test]
fn the_graph_of_the_causal_sample_gives_its_parts_and_paths_without_a_run() {
    // The statement of the sample project is the one drawn here.
    let sample = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../samples/causal_graph/scripts/main.zeff"),
    )
    .unwrap();
    assert!(sample.contains(&GRAPH[..GRAPH.find("let plain").unwrap()]));
    assert!(sample.contains("g.plot(exposure: training, outcome: productivity)"));
    let host = Host::new("demo");
    let (told, done) = run(&host, GRAPH, None, never);
    assert!(done.contains(r#""exit_code": 0"#), "{done}");
    let events = told.len();
    let causal = |index: usize| {
        let scene = parsed(&host.plot_scene(index));
        scene
            .get("scene")
            .and_then(|scene| scene.get("graph"))
            .and_then(|graph| graph.get("causal"))
            .cloned()
            .unwrap_or_else(|| panic!("no causal section in figure {index}"))
    };
    // Drawn for no question: what each variable causes and is caused by, and no more.
    let plain = causal(0);
    assert_eq!(plain.get("question").and_then(|q| q.as_bool()), Some(false));
    assert!(plain.get("paths").is_none() && plain.get("along").is_none());
    let variables = plain.get("variables").and_then(|v| v.as_array()).unwrap();
    assert_eq!(variables.len(), 9);
    // `training`, the second node: caused by ability, the offer, the distance, age and the
    // region; it causes productivity and tenure.
    assert_eq!(
        variables[1].line(),
        r#"{"causes": [2, 3], "caused_by": [0, 4, 5, 6, 8]}"#
    );
    // Drawn for the effect of the course on output: the whole section, as it is written.
    let asked = causal(1);
    let lines: Vec<String> = [
        r#"{"question": true"#,
        r#" "variables": [{"part": "latent_common_cause", "given": [], "causes": [1, 2], "caused_by": []}"#,
        r#" {"part": "exposure", "given": [], "causes": [2, 3], "caused_by": [0, 4, 5, 6, 8]}"#,
        r#" {"part": "outcome", "given": [], "causes": [], "caused_by": [1, 0, 3, 7]}"#,
        r#" {"part": "mediator", "given": [], "causes": [2], "caused_by": [1]}"#,
        r#" {"part": "instrument", "given": [], "causes": [1], "caused_by": []}"#,
        r#" {"part": "instrument", "given": [], "causes": [1], "caused_by": []}"#,
        r#" {"part": "instrument", "given": [], "causes": [1], "caused_by": []}"#,
        r#" {"part": "common_cause", "given": [], "causes": [8, 2], "caused_by": []}"#,
        r#" {"part": "instrument", "given": [7], "causes": [1], "caused_by": [7]}]"#,
        r#" "unsettled": 0"#,
        r#" "paths": [{"nodes": [1, 2], "edges": [1], "text": "training → productivity", "kind": "causal", "open": true}"#,
        r#" {"nodes": [1, 3, 2], "edges": [3, 4], "text": "training → tenure → productivity", "kind": "causal", "open": true}"#,
        r#" {"nodes": [1, 0, 2], "edges": [0, 2], "text": "training ← ability → productivity", "kind": "back_door", "open": true}"#,
        r#" {"nodes": [1, 8, 7, 2], "edges": [9, 8, 10], "text": "training ← region ← site → productivity", "kind": "back_door", "open": true}]"#,
        r#" "complete": true"#,
        r#" "along": [[2], [0], [2], [1], [1], [], [], [], [3], [3], [3]]}"#,
    ]
    .iter()
    .map(|line| line.to_string())
    .collect();
    // One member or one item of a list to a line, so that a difference is read at once.
    let written = asked.line();
    let mut found: Vec<String> = Vec::new();
    let mut depth = 0;
    let mut current = String::new();
    for c in written.chars() {
        match c {
            '{' | '[' => depth += 1,
            '}' | ']' => depth -= 1,
            _ => {}
        }
        if c == ',' && (depth == 1 || (depth == 2 && current.trim_end().ends_with('}'))) {
            found.push(std::mem::take(&mut current));
        } else {
            current.push(c);
        }
    }
    found.push(current);
    assert_eq!(found, lines, "{written}");
    // The arrow from the site to productivity, the last of the graph: one path runs along
    // it, the back-door path through the region.
    let edges = parsed(&host.plot_scene(1));
    let edges = edges
        .get("scene")
        .and_then(|scene| scene.get("graph"))
        .and_then(|graph| graph.get("edges"))
        .and_then(|edges| edges.as_array())
        .map(|edges| edges.len());
    assert_eq!(edges, Some(11));
    // A view that asks nothing gives the diagram as it is, with a frame of no panel and no
    // key, and one that asks for limits is refused in plain words.
    let framed = host.plot_view(1, 480.0, 320.0, None, None, "{}");
    assert_eq!(
        svg_of(&framed),
        svg_of(&host.plot_svg(1, 480.0, 320.0, None, None))
    );
    assert_eq!(
        frame_in(&framed).line(),
        r#"{"coord": "cartesian", "panels": [], "keys": [], "limits": {"x": null, "y": null}}"#
    );
    let refused = host.plot_view(1, 480.0, 320.0, None, None, r#"{"x": [0, 1]}"#);
    assert!(
        refused.contains("a diagram has no axis to set limits on and no group to hide"),
        "{refused}"
    );
    // No run was made for any of it: nothing more was told.
    assert_eq!(told.len(), events);
}

#[test]
fn the_outcome_of_a_run_says_of_each_statement_what_its_result_is_and_what_it_depends_on() {
    let host = Host::new("demo");
    let text = "seed(5)\nlet d = frame(x = [1.0, 2, 3, 4], y = [2.0, 1, 4, 3])\nlet some = d.sample(n: 2)\nlet fit = d.reg(y ~ x)\nprint(some.n_rows())\n";
    let (_, done) = run(&host, text, None, never);
    assert!(done.contains(r#""exit_code": 0"#), "{done}");
    let from = done.find("\"statements\": [").expect("the statements");
    let to = done.find("], \"plots\"").expect("the plots follow");
    let statements = &done[from..to];
    for part in [
        r#"{"index": 1, "line": 1, "end_line": 1, "ran": true, "name": null, "type": null,"#,
        r#""seeds": true, "draws": false,"#,
        r#"{"index": 2, "line": 2, "end_line": 2, "ran": true, "name": "d", "type": "Frame", "rows": 4, "columns": 2, "length": null, "n": null,"#,
        r#"{"index": 3, "line": 3, "end_line": 3, "ran": true, "name": "some", "type": "Frame", "rows": 2, "columns": 2,"#,
        r#""reads": [2], "calls": [], "seeds": false, "draws": true, "reads_file": false, "writes_file": false, "drew": true, "error": null, "key": "blake3:"#,
        r#"{"index": 4, "line": 4, "end_line": 4, "ran": true, "name": "fit", "type": "RegFit", "rows": null, "columns": null, "length": null, "n": 4,"#,
        r#"{"index": 5, "line": 5, "end_line": 5, "ran": true, "name": null, "type": null, "rows": null, "columns": null, "length": null, "n": null, "stdout": "2\n","#,
        r#""reads": [3], "calls": []"#,
    ] {
        assert!(statements.contains(part), "{part}\n in {statements}");
    }
    // A project whose file cannot be read has no statement to tell of.
    let broken = Host::new("demo");
    broken.add_file("zeff.toml", b"not toml [");
    let (_, done) = run(&broken, "print(1)\n", None, never);
    assert!(
        done.contains(r#""statements": [], "plots": [], "frames": []}"#),
        "{done}"
    );
}

// ----- an error's chain as fields (open decision #175, C22; release 0.9.0, step 27) -----

#[test]
fn the_statement_that_stopped_a_run_carries_its_error_with_the_chain_as_fields() {
    let host = Host::new("demo");
    let text = "/// Half of a positive number.\nfn half(x: Float) -> Float {\n    assert(x > 0, \"a positive number is needed\")\n    x / 2\n}\nlet two = half(4.0)\nlet halves = [for x in [3.0, -1.0, 5.0] { half(x) }]\nprint(\"never\")\n";
    let (_, done) = run(&host, text, None, never);
    assert!(done.contains(r#""exit_code": 1"#), "{done}");
    // The message is the one a run prints, with its one line for the call.
    assert!(
        done.contains(r#"= in: `half(x: -1)`, called at scripts/main.zeff:7:43"#),
        "{done}"
    );
    // The first statement ran and has no error; the second stopped the run: its record has
    // the call with what it was given and the pass with what the loop variable held; the
    // third did not run.
    for part in [
        r#"{"index": 1, "line": 6, "end_line": 6, "ran": true, "name": "two", "type": "Float","#,
        r#""drew": false, "error": null, "key": "blake3:", "cached": false}, {"index": 2, "line": 7, "end_line": 7, "ran": true, "name": "halves", "type": null,"#,
        r#""error": {"code": "Z0001", "severity": "error", "message": "a positive number is needed", "file": "scripts/main.zeff", "span": {"line": 3, "column": 5, "end_line": 3, "end_column": 11}"#,
        r#""trace": ["`half(x: -1)`, called at scripts/main.zeff:7:43"], "chain": [{"kind": "call", "function": "half", "given": [{"name": "x", "value": "-1"}], "file": "scripts/main.zeff", "line": 7, "column": 43}, {"kind": "pass", "pass": 2, "of": 3, "variable": "x", "value": "-1", "file": "scripts/main.zeff", "line": 7, "column": 19}], "mark": null, "fixes": []}, "key": "blake3:", "cached": false}, {"index": 3, "line": 8, "end_line": 8, "ran": false,"#,
    ] {
        assert!(without_keys(&done).contains(part), "{part}\n in {done}");
    }
}

// ----- a statement's print at a width (open decision #175, C6; release 0.9.0, step 26b) -----

/// Statements of the kinds the specification's sample script is made of, which this release
/// does not run whole: frames printed by `print`, as the value of a statement, beside other
/// values and inside a loop; a table; a fit and a test; text and numbers; a `let`, which
/// prints nothing; and a plot.
const PRINTS: &str = "let w = dataset(wages)\nprint(w.head(4))\nw.head(3)\nprint(\"the first rows\", w.head(2), \"and their count\", 2)\nfor k in 2015..2016 { print(w.where(year == k).head(2)) }\nprint(w.describe())\nlet fit = w.reg(log(wage) ~ educ + exper + female + industry)\nprint(fit)\nfit.coef()\nprint(w.t_test(wage, group: female))\nprint(\"a line of text that is longer than forty characters and is never wrapped\")\nprint(1, 2.5, \"three\")\nlet silent = w.n_rows()\nw.scatter(educ, wage)\nprint(w.correlation([wage, educ, exper, age, hours]))\n";

/// What each statement of `text` prints in a run at `width`, by the engine itself.
fn printed_in_a_run_at(text: &str, width: usize) -> Vec<String> {
    use zeff_engine::fs::MemoryFileSystem;
    use zeff_engine::project::Project;
    use zeff_engine::run::{RunOptions, run_script_with};
    let fs = MemoryFileSystem::new();
    fs.add_file(
        "/p/zeff.toml",
        format!(
            "[project]\nname = \"demo\"\nzeff = \"{}\"\nedition = \"preview\"\n",
            zeff_engine::VERSION
        ),
    );
    let project = Project::open(&fs, std::path::Path::new("/p")).expect("the project opens");
    let options = RunOptions {
        width,
        ..RunOptions::default()
    };
    let outcome = run_script_with(&fs, &project, "scripts/main.zeff", text, &options);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    outcome
        .output
        .statements
        .iter()
        .map(|statement| statement.stdout.clone())
        .collect()
}

/// The text of a line of JSON of type `printed`.
fn stdout_of(line: &str) -> String {
    assert!(line.starts_with(r#"{"type": "printed", "#), "{line}");
    let from = line.find("\"stdout\": \"").expect("its text") + 11;
    let mut text = String::new();
    let mut chars = line[from..line.len() - 2].chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            text.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => text.push('\n'),
            Some('t') => text.push('\t'),
            Some('u') => {
                let code: String = chars.by_ref().take(4).collect();
                text.push(char::from_u32(u32::from_str_radix(&code, 16).unwrap()).unwrap());
            }
            Some(other) => text.push(other),
            None => {}
        }
    }
    text
}

/// The finish line of the step: what the host gives for a statement at a width, with no new
/// run, is what `zeff run --width n` prints for that statement, character for character.
#[test]
fn a_statements_print_at_a_width_is_what_a_run_at_that_width_prints() {
    let host = Host::new("demo");
    let (told, done) = run(&host, PRINTS, None, never);
    assert!(done.contains(r#""exit_code": 0"#), "{done}");
    let events = told.len();
    let statements = printed_in_a_run_at(PRINTS, 118).len();
    assert_eq!(statements, 15);
    let mut wrapped_somewhere = 0;
    for width in [40, 55, 72, 90, 118, 160, 400] {
        let fresh = printed_in_a_run_at(PRINTS, width);
        for (at, expected) in fresh.iter().enumerate() {
            let line = host.print_at(at + 1, width);
            assert!(
                line.starts_with(&format!(
                    r#"{{"type": "printed", "statement": {}, "width": {width}, "stdout": "#,
                    at + 1
                )),
                "{}",
                &line[..line.len().min(120)]
            );
            assert_eq!(
                &stdout_of(&line),
                expected,
                "statement {} at width {width}",
                at + 1
            );
        }
        // The widths differ in what they print: the test is not of one text seven times.
        if fresh != printed_in_a_run_at(PRINTS, 118) {
            wrapped_somewhere += 1;
        }
        // The rows of a frame keep to the width, in blocks of columns; its title is one line.
        for line in fresh[1].lines().filter(|line| line.starts_with("  ")) {
            assert!(line.chars().count() <= width, "at width {width}: {line}");
        }
    }
    assert!(
        wrapped_somewhere >= 4,
        "only {wrapped_somewhere} widths differ from the default"
    );
    // A `let` printed nothing at any width, and the text of a line is the same at every width.
    assert_eq!(stdout_of(&host.print_at(13, 40)), "");
    assert_eq!(
        stdout_of(&host.print_at(11, 40)),
        stdout_of(&host.print_at(11, 400))
    );
    // No run was made for any of it.
    assert_eq!(told.len(), events);
}

#[test]
fn a_print_that_cannot_be_given_is_said() {
    let host = Host::new("demo");
    assert_eq!(
        host.print_at(1, 80),
        r#"{"type": "error", "message": "the last run ran no statement, and none is numbered 1"}"#
    );
    let (_, done) = run(
        &host,
        "let a = 1\nprint(a)\nassert(a > 5, \"too small\")\nprint(\"never\")\n",
        None,
        never,
    );
    assert!(done.contains(r#""exit_code": 1"#), "{done}");
    // The statements that ran, the one that stopped the run among them, have a print; the
    // one that did not run has none.
    assert_eq!(stdout_of(&host.print_at(2, 80)), "1\n");
    assert_eq!(stdout_of(&host.print_at(3, 80)), "");
    assert_eq!(
        host.print_at(4, 80),
        r#"{"type": "error", "message": "the last run ran 3 statements, numbered 1 to 3, and none is numbered 4"}"#
    );
    assert_eq!(
        host.print_at(0, 80),
        host.print_at(4, 80).replace("numbered 4", "numbered 0")
    );
    assert_eq!(
        host.print_at(2, 39),
        r#"{"type": "error", "message": "a print is at least 40 characters wide, and 39 was asked for"}"#
    );
}

/// A run of one statement that made one plot: what is said of a number that is not theirs
/// counts each in the singular (release 0.9.0, step 42c3; no test had run so short a script).
#[test]
fn one_statement_and_one_plot_are_counted_as_one() {
    let host = Host::new("demo");
    let (_, done) = run(
        &host,
        "dataset(wages).head(50).scatter(educ, wage)\n",
        None,
        never,
    );
    assert!(done.contains(r#""exit_code": 0"#), "{done}");
    assert_eq!(
        host.plot_svg(3, 400.0, 300.0, None, None),
        r#"{"type": "error", "message": "the last run made 1 plot, numbered 0, and none is numbered 3"}"#
    );
    assert_eq!(
        host.print_at(2, 80),
        r#"{"type": "error", "message": "the last run ran 1 statement, numbered 1, and none is numbered 2"}"#
    );
}

/// A native build has its readers inside: it never waits for the readers' file, wants it for
/// no file of a project, and takes none. The build of the browser, which keeps them apart, is
/// tested in `js/worker.test.mjs` with the readers' file itself.
#[test]
fn a_build_with_its_readers_inside_names_the_readers_file_and_never_waits_for_it() {
    let said = zeff_web::readers_file();
    let name = zeff_engine::readers_file::name();
    assert!(
        name.starts_with(&format!("zeff-readers-{}-", zeff_engine::VERSION))
            && name.ends_with(".wasm"),
        "{name}"
    );
    assert_eq!(
        said,
        format!("{{\"type\": \"readers_file\", \"name\": \"{name}\", \"waiting\": false}}")
    );
    assert!(!zeff_web::readers_wanted("data/w.parquet", b"PAR1"));
    fn no_readers(_: &[u8], _: &[u8]) -> zeff_columns::readers::Crossing {
        zeff_columns::readers::Crossing::NoRoom
    }
    assert_eq!(
        zeff_web::supply_readers(b"\0asm\x01\0\0\0", no_readers),
        "{\"type\": \"error\", \"message\": \"this engine has its readers inside and takes no readers' file\"}"
    );
    assert_eq!(zeff_web::forget_readers(), said);
}

#[test]
fn a_second_run_reads_an_imported_file_from_its_packed_copy() {
    // The import cache in the browser (release 0.11.0, step 25): the copy is kept, packed,
    // among the files the page holds, and a second run says and prints what the first did.
    let host = Host::new("demo");
    let mut text = String::from("id,wage,town\n");
    for i in 0..500 {
        text.push_str(&format!("{i},{}.5,town {}\n", i * 2, i % 7));
    }
    host.add_file("data/w.csv", text.as_bytes());
    let script = "let d = import(\"data/w.csv\")\nprint(d.sum(wage))\nd.head(3)\n";
    let first = run(&host, script, None, never);
    assert!(first.1.contains("\"exit_code\": 0"), "{}", first.1);
    assert!(host.holds(".zeff/cache/hashes.json"));
    let second = run(&host, script, None, never);
    assert_eq!(second, first);
    // A changed file is parsed again, and the copy of the old one is not served.
    host.add_file("data/w.csv", b"id,wage,town\n1,2.5,a\n");
    let third = run(&host, script, None, never);
    assert_ne!(third, first);
    assert!(
        third.0.iter().any(|line| line.contains("2.5")),
        "{:?}",
        third.0
    );
}

// ----- the last run kept for an interface (open decisions #175, C2, and #179; release
// 0.11.0, step 31) -----

/// 22 November 2026, 14:03:22, as the device's local wall clock: microseconds since 1970.
const A_SUNDAY: i64 = 1_795_356_202_000_000;

fn parsed(line: &str) -> zeff_engine::result_schema::json::Json {
    zeff_engine::result_schema::json::Json::parse(line)
        .unwrap_or_else(|| panic!("a line of JSON: {line}"))
}

#[test]
fn the_last_output_of_a_script_is_shown_again_without_a_run() {
    use zeff_engine::result_schema::json::Json;
    let host = Host::new("demo");
    // Before any run there is nothing to show, and the answer says so.
    assert_eq!(
        host.last_run("scripts/main.zeff"),
        r#"{"type": "last_run", "script": "scripts/main.zeff", "run": null, "statements": []}"#
    );
    assert_eq!(
        host.files(".zeff"),
        r#"{"type": "files", "folder": ".zeff", "files": []}"#
    );
    let text =
        "let d = frame(x = [1.0, 2, 3, 4], y = [2.0, 1, 4, 3])\nd.reg(y ~ x)\nprint(today())\n";
    host.set_clock(A_SUNDAY);
    let (_, done) = run(&host, text, None, never);
    let done = parsed(&done);
    assert_eq!(done.get("exit_code").and_then(Json::as_int), Some(0));
    // The run read the clock the host was given.
    assert!(
        done.get("stdout")
            .and_then(Json::as_str)
            .is_some_and(|printed| printed.ends_with("2026-11-22\n")),
        "{done:?}"
    );
    // Nothing runs from here on. The clock moves on, as it does before a project is opened
    // again; the last output is the run's, with when each statement began.
    host.set_clock(A_SUNDAY + 86_400_000_000);
    let line = host.last_run("scripts/main.zeff");
    assert!(!line.contains('\n'), "one line");
    let last = parsed(&line);
    assert_eq!(last.get("type").and_then(Json::as_str), Some("last_run"));
    assert_eq!(
        last.get("run").and_then(Json::as_str),
        Some("2026-11-22T14-03-22")
    );
    assert_eq!(last.get("on").and_then(Json::as_str), Some("2026-11-22"));
    assert_eq!(last.get("at").and_then(Json::as_str), Some("14:03:22"));
    let shown = last.get("statements").and_then(Json::as_array).unwrap();
    let told = done.get("statements").and_then(Json::as_array).unwrap();
    assert_eq!(shown.len(), 3);
    for (shown, told) in shown.iter().zip(told) {
        // Every member the outcome of the run told of the statement, the same: what it
        // printed and said, its result's type and dimensions, its key.
        let Json::Object(members) = told else {
            panic!("a statement is an object")
        };
        for (name, value) in members {
            assert_eq!(shown.get(name), Some(value), "{name}");
        }
        assert_eq!(
            shown.get("run").and_then(Json::as_str),
            Some("2026-11-22T14-03-22")
        );
        assert!(
            shown
                .get("began")
                .and_then(Json::as_str)
                .is_some_and(|began| began.starts_with("2026-11-22T14:03:22")),
            "{shown:?}"
        );
        assert!(
            shown
                .get("key")
                .and_then(Json::as_str)
                .is_some_and(|key| key.starts_with("blake3:"))
        );
    }
    let table = shown[1].get("stdout").and_then(Json::as_str).unwrap();
    assert!(
        table.contains("reg: y ~ x") && table.contains("0.6000"),
        "{table}"
    );
    assert!(shown[2].get("stdout").and_then(Json::as_str) == Some("2026-11-22\n"));
    // Another script has nothing to show.
    assert!(
        host.last_run("scripts/other.zeff")
            .contains(r#""run": null"#)
    );
}

#[test]
fn a_project_put_back_file_by_file_shows_its_last_output() {
    use zeff_engine::result_schema::json::Json;
    let host = Host::new("demo");
    host.add_file("data/w.csv", b"id,wage\n1,2.5\n2,4.5\n3,8.0\n");
    let text = "let d = import(\"data/w.csv\")\nprint(d.mean(wage))\nd\n";
    host.set_clock(A_SUNDAY);
    let (_, done) = run(&host, text, None, never);
    assert!(done.contains(r#""exit_code": 0"#), "{done}");
    let before = host.last_run("scripts/main.zeff");
    // What the engine keeps under `.zeff`, by path and in order: the record of the run with
    // its output beside it, and the caches.
    let listed = parsed(&host.files(".zeff"));
    let files: Vec<&str> = listed
        .get("files")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .map(|path| path.as_str().unwrap())
        .collect();
    let mut sorted = files.clone();
    sorted.sort();
    assert_eq!(files, sorted);
    for path in [
        ".zeff/runs/2026-11-22T14-03-22/run.json",
        ".zeff/runs/2026-11-22T14-03-22/output.json",
    ] {
        assert!(files.contains(&path), "{path} among {files:?}");
    }
    assert!(
        files
            .iter()
            .any(|path| path.starts_with(".zeff/cache/imports/") && path.ends_with(".arrow")),
        "{files:?}"
    );
    assert!(files.iter().all(|path| path.starts_with(".zeff/")));
    // A folder is named with or without its slashes; one the project has not is empty, and
    // the whole project is listed from its own folder.
    assert_eq!(
        parsed(&host.files("/.zeff/runs/")).get("files"),
        parsed(&host.files(".zeff/runs")).get("files")
    );
    assert_eq!(
        host.files("no/such"),
        r#"{"type": "files", "folder": "no/such", "files": []}"#
    );
    let whole = host.files("");
    assert!(
        whole.contains(r#""data/w.csv""#) && whole.contains(r#""zeff.toml""#),
        "{whole}"
    );
    // The page is closed and opened again: a new engine, given the same files back.
    let again = Host::new("demo");
    again.add_file("data/w.csv", b"id,wage\n1,2.5\n2,4.5\n3,8.0\n");
    for path in &files {
        again.add_file(path, &host.file(path).expect("a listed file is read back"));
    }
    assert_eq!(again.last_run("scripts/main.zeff"), before);
    assert!(before.contains(r#""stdout": "5\n""#), "{before}");
    // And a run there is the next run, after the one put back.
    again.set_clock(A_SUNDAY + 60_000_000);
    let (_, done) = run(&again, "print(1)\n", None, never);
    assert!(done.contains(r#""exit_code": 0"#), "{done}");
    let last = parsed(&again.last_run("scripts/main.zeff"));
    assert_eq!(
        last.get("run").and_then(Json::as_str),
        Some("2026-11-22T14-04-22")
    );
}

#[test]
fn a_host_never_given_the_time_records_its_runs_undated() {
    use zeff_engine::result_schema::json::Json;
    let host = Host::new("demo");
    let (_, done) = run(&host, "print(2 + 2)\n", None, never);
    assert!(done.contains(r#""exit_code": 0"#), "{done}");
    let last = parsed(&host.last_run("scripts/main.zeff"));
    assert_eq!(last.get("run").and_then(Json::as_str), Some("undated"));
    assert_eq!(last.get("at"), Some(&Json::Null));
    let shown = last.get("statements").and_then(Json::as_array).unwrap();
    assert_eq!(shown[0].get("began"), Some(&Json::Null));
    assert_eq!(shown[0].get("stdout").and_then(Json::as_str), Some("4\n"));
    // A run that stops is the last run all the same, with what stopped it.
    let (_, done) = run(&host, "print(1)\nassert(1 > 2, \"no\")\n", None, never);
    assert!(done.contains(r#""exit_code": 1"#), "{done}");
    let last = parsed(&host.last_run("scripts/main.zeff"));
    assert_eq!(last.get("run").and_then(Json::as_str), Some("undated-2"));
    assert_eq!(last.get("exit_code").and_then(Json::as_int), Some(1));
    let shown = last.get("statements").and_then(Json::as_array).unwrap();
    assert_eq!(
        shown[1]
            .get("error")
            .and_then(|error| error.get("code"))
            .and_then(Json::as_str),
        Some("Z0001")
    );
}

#[test]
fn a_file_changed_while_the_page_was_closed_is_read_again() {
    // Two of the engine's working files say of a data file "as it was", by its size and its
    // times: the hashes and the schemas. A new engine dates its files afresh, so a file put
    // back changed, at the same size, would pass for the old one. The host neither lists
    // the two nor takes them.
    let before = b"id,wage\n1,2.5\n2,4.5\n3,8.0\n";
    let after = b"id,wage\n1,2.5\n2,4.5\n3,9.5\n";
    assert_eq!(before.len(), after.len());
    let text = "let d = import(\"data/w.csv\")\nprint(d.mean(wage))\n";
    let host = Host::new("demo");
    host.add_file("data/w.csv", before);
    let (_, done) = run(&host, text, None, never);
    assert!(done.contains(r#""stdout": "5\n""#), "{done}");
    assert!(host.holds(".zeff/cache/hashes.json"));
    assert!(host.holds(".zeff/schemas/schemas.json"));
    let listed = host.files(".zeff");
    assert!(!listed.contains("hashes.json"), "{listed}");
    assert!(!listed.contains("schemas.json"), "{listed}");
    assert!(listed.contains(".zeff/cache/"), "{listed}");
    // The page is opened again with the changed file, put in at the same place in the same
    // order, and every working file of the old engine given back, these two among them.
    let again = Host::new("demo");
    again.add_file("data/w.csv", after);
    let whole = host.files("");
    let mut given = 0;
    for path in whole.split('"').filter(|part| part.starts_with(".zeff/")) {
        again.add_file(path, &host.file(path).expect("a listed file"));
        given += 1;
    }
    assert!(given >= 3, "{whole}");
    for path in [".zeff/cache/hashes.json", ".zeff/schemas/schemas.json"] {
        again.add_file(path, &host.file(path).expect("the working file"));
        assert!(!again.holds(path), "{path} is not taken");
    }
    let (_, done) = run(&again, text, None, never);
    assert!(done.contains(r#""stdout": "5.5\n""#), "{done}");
    // The same file put back unchanged is served from its copy: the copy is under the
    // file's hash, which is of its bytes.
    let same = Host::new("demo");
    same.add_file("data/w.csv", before);
    for path in whole.split('"').filter(|part| part.starts_with(".zeff/")) {
        same.add_file(path, &host.file(path).expect("a listed file"));
    }
    let (_, done) = run(&same, text, None, never);
    assert!(done.contains(r#""stdout": "5\n""#), "{done}");
}

static TICKS: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

/// A clock that runs: a second on at every reading, from that Sunday.
fn ticking() -> Option<i64> {
    Some(A_SUNDAY + 1_000_000 * TICKS.fetch_add(1, Ordering::SeqCst))
}

#[test]
fn a_host_with_a_clock_that_runs_records_when_each_statement_began() {
    use zeff_engine::result_schema::json::Json;
    let host = Host::new("demo");
    host.read_clock_from(ticking);
    let (_, done) = run(&host, "let a = 1\nlet b = a + 1\nprint(b)\n", None, never);
    assert!(done.contains(r#""exit_code": 0"#), "{done}");
    let last = parsed(&host.last_run("scripts/main.zeff"));
    assert!(
        last.get("run")
            .and_then(Json::as_str)
            .is_some_and(|run| run.starts_with("2026-11-22T14-0")),
        "{last:?}"
    );
    let began: Vec<&str> = last
        .get("statements")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .map(|statement| statement.get("began").and_then(Json::as_str).unwrap())
        .collect();
    // Each statement began after the one before it, and each took time.
    assert!(began[0] < began[1] && began[1] < began[2], "{began:?}");
    let record = host
        .file(&format!(
            ".zeff/runs/{}/run.json",
            last.get("run").and_then(Json::as_str).unwrap()
        ))
        .expect("the record");
    let record = parsed(std::str::from_utf8(&record).unwrap());
    assert!(
        record
            .get("duration_us")
            .and_then(Json::as_int)
            .is_some_and(|took| took >= 3_000_000),
        "{record:?}"
    );
    assert_eq!(
        record
            .get("engine")
            .and_then(|engine| engine.get("target"))
            .and_then(Json::as_str),
        Some("web")
    );
}

// ----- results kept between two runs (open decision #175, C14; release 0.11.0, step 31a) -----

/// Which statements of a run's outcome came from the result cache, by their places from 1.
fn cached_in(done: &str) -> Vec<usize> {
    use zeff_engine::result_schema::json::Json;
    parsed(done)
        .get("statements")
        .and_then(Json::as_array)
        .expect("the statements")
        .iter()
        .filter(|statement| statement.get("cached") == Some(&Json::Bool(true)))
        .map(|statement| statement.get("index").and_then(Json::as_count).unwrap())
        .collect()
}

/// The outcome with nothing of when and whether: each statement's `cached` set to false.
fn as_computed(done: &str) -> String {
    done.replace("\"cached\": true", "\"cached\": false")
}

const KEPT_SCRIPT: &str = "let d = frame(x = [1.0, 2, 3, 4, 5, 6], y = [2.0, 1, 4, 3, 7, 5])\nlet fit = d.reg(y ~ x)\nprint(fit)\nfit\nd.scatter(x, y)\nlet m = d.mean(y)\nprint(m)\nlet p = d.scatter(x, y, fit: linear)\n";

#[test]
fn a_second_run_reads_its_bindings_from_the_cache_and_shows_what_the_first_did() {
    let host = Host::new("demo");
    host.read_clock_from(ticking);
    let (_, first) = run(&host, KEPT_SCRIPT, None, never);
    assert!(first.contains(r#""exit_code": 0"#), "{first}");
    assert_eq!(cached_in(&first), Vec::<usize>::new());
    let shown = |host: &Host| {
        (
            host.print_at(3, 60),
            host.print_at(4, 100),
            host.print_at(7, 60),
            host.plot_svg(0, 400.0, 300.0, None, None),
            host.plot_svg(1, 400.0, 300.0, None, None),
            host.frame("d"),
        )
    };
    let of_first = shown(&host);
    assert!(of_first.0.contains("reg: y ~ x"), "{}", of_first.0);
    assert!(of_first.3.contains("<svg"), "{}", of_first.3);
    // The second run computes no binding: each `let` is read from the cache. The statements
    // that print and draw are run, on the bindings as they were read.
    let (told, second) = run(&host, KEPT_SCRIPT, None, never);
    let from_cache = cached_in(&second);
    assert!(from_cache.contains(&1) && from_cache.contains(&2) && from_cache.contains(&6));
    assert!(
        from_cache.iter().all(|at| [1, 2, 6, 8].contains(at)),
        "{from_cache:?}"
    );
    // It tells the same as the first: every word printed and said, each result's type and
    // dimensions, each key, the plots and the frames.
    assert_eq!(as_computed(&second), first);
    assert!(told.iter().any(|line| line.contains("reg: y ~ x")));
    // And it shows the same: a print at another width, a plot at a size, a frame.
    assert_eq!(shown(&host), of_first);
    // A host with no cache at all, since it has no clock, tells and shows the same.
    let plain = Host::new("demo");
    let (_, without) = run(&plain, KEPT_SCRIPT, None, never);
    assert!(!plain.holds(".zeff/cache/results"));
    // (Its keys are others: a key holds the build, and this host says nothing of its own.)
    assert_eq!(without_keys(&without), without_keys(&first));
    assert_ne!(without, first);
    assert_eq!(shown(&plain), of_first);
    // One binding is changed: it is computed, and so is what reads it; the others are read.
    let changed = KEPT_SCRIPT.replace("let m = d.mean(y)", "let m = d.median(y)");
    let (_, third) = run(&host, &changed, None, never);
    let from_cache = cached_in(&third);
    assert!(from_cache.contains(&1) && from_cache.contains(&2));
    assert!(!from_cache.contains(&6), "{from_cache:?}");
    assert!(third.contains(r#""stdout": "3.5\n""#), "{third}");
    // The data are changed: nothing that rests on them is read.
    let other = KEPT_SCRIPT.replace("y = [2.0, 1, 4, 3, 7, 5]", "y = [2.0, 1, 4, 3, 7, 9]");
    let (_, fourth) = run(&host, &other, None, never);
    assert_eq!(cached_in(&fourth), Vec::<usize>::new());
    let plain = Host::new("demo");
    let (_, without) = run(&plain, &other, None, never);
    assert_eq!(without_keys(&fourth), without_keys(&without));
    // The cache is held to its room: what the runs used is noted.
    assert!(host.holds(".zeff/cache/room.json"));
    assert!(host.holds(".zeff/cache/results"));
}

#[test]
fn a_binding_that_printed_is_computed_again_so_that_its_print_can_be_shown() {
    let host = Host::new("demo");
    host.read_clock_from(ticking);
    host.add_file(
        "functions/loud.zeff",
        b"/// A sum that says so.\n///\n/// The sum of two numbers, printed on the way.\n///\n/// a: The first number.\n/// b: The second number.\n/// returns: The sum, a Float.\n/// > loud(1.0, 2.0)\n/// 3\nfn loud(a: Float, b: Float) -> Float {\n    print(a + b)\n    a + b\n}\n",
    );
    let text = "use functions::loud\nlet s = loud(1.5, 2.0)\nlet t = s * 2\nprint(t)\n";
    let (_, first) = run(&host, text, None, never);
    assert!(first.contains(r#""exit_code": 0"#), "{first}");
    let (_, second) = run(&host, text, None, never);
    // `s` printed as it was bound: it is run again, and its print is there to be made at
    // another width. `t` printed nothing and is read.
    let from_cache = cached_in(&second);
    assert!(!from_cache.contains(&1), "{from_cache:?}");
    assert!(from_cache.contains(&2), "{from_cache:?}");
    assert_eq!(as_computed(&second), first);
    assert!(host.print_at(1, 60).contains(r#""stdout": "3.5\n""#));
}

#[test]
fn results_are_known_again_after_a_reload_by_the_build_that_kept_them() {
    let script = "let d = frame(x = [1.0, 2, 3, 4, 5, 6], y = [2.0, 1, 4, 3, 7, 5])\nlet fit = d.reg(y ~ x)\nprint(fit)\n";
    let host = Host::new("demo");
    host.read_clock_from(ticking);
    host.name_build("3f9c2a71");
    let (_, first) = run(&host, script, None, never);
    assert!(first.contains(r#""exit_code": 0"#), "{first}");
    let listed = host.files(".zeff");
    let kept: Vec<&str> = listed
        .split('"')
        .filter(|part| part.starts_with(".zeff/"))
        .collect();
    assert!(
        kept.iter()
            .any(|path| path.starts_with(".zeff/cache/results/")),
        "{kept:?}"
    );
    let reopened = |name: Option<&str>| {
        let again = Host::new("demo");
        again.read_clock_from(ticking);
        if let Some(name) = name {
            again.name_build(name);
        }
        for path in &kept {
            again.add_file(path, &host.file(path).expect("a listed file"));
        }
        let (_, done) = run(&again, script, None, never);
        done
    };
    // The same build, opened again: the bindings are read, and the run tells the same.
    let same = reopened(Some("3f9c2a71"));
    assert_eq!(cached_in(&same), [1, 2]);
    assert_eq!(as_computed(&same), first);
    // Another build computes them: a key holds the build, so its keys are others.
    let other = reopened(Some("77aa0b12"));
    assert_eq!(cached_in(&other), Vec::<usize>::new());
    assert_ne!(as_computed(&other), first);
    // A build from source that was given no name takes only what it kept itself.
    let unnamed = reopened(None);
    assert_eq!(cached_in(&unnamed), Vec::<usize>::new());
    // A name is letters, digits and three marks, and no longer than 64 characters; one
    // with nothing of these is no name.
    let odd = Host::new("demo");
    odd.read_clock_from(ticking);
    odd.name_build("  \"; \n");
    let (_, first) = run(&odd, script, None, never);
    let (_, second) = run(&odd, script, None, never);
    assert_eq!(cached_in(&first), Vec::<usize>::new());
    assert_eq!(cached_in(&second), [1, 2]);
}

#[test]
fn the_cache_of_a_browser_is_held_to_the_room_the_project_sets() {
    use zeff_engine::result_schema::json::Json;
    let host = Host::new("demo");
    host.read_clock_from(ticking);
    host.add_file(
        "zeff.toml",
        format!(
            "[project]\nname = \"demo\"\nzeff = \"{}\"\nedition = \"preview\"\ncache = \"40KB\"\n",
            zeff_engine::VERSION
        )
        .as_bytes(),
    );
    // Six frames of two thousand rows each, every one bound and so kept: more than the
    // room holds.
    let mut text = String::from("let grid = frame(i = seq(1, 2000))\n");
    for k in 1..=6 {
        text.push_str(&format!(
            "let f{k} = grid.add(x = i * {k}.5, y = i * i + {k})\n"
        ));
    }
    let held = |host: &Host| -> usize {
        parsed(&host.files(".zeff/cache/results"))
            .get("files")
            .and_then(Json::as_array)
            .unwrap()
            .iter()
            .map(|path| {
                host.file(path.as_str().unwrap())
                    .map_or(0, |bytes| bytes.len())
            })
            .sum()
    };
    let (_, done) = run(&host, &text, None, never);
    assert!(done.contains(r#""exit_code": 0"#), "{done}");
    // What the run at hand used is never removed, so the cache is over its room for now.
    let after_first = held(&host);
    assert!(after_first > 40_000, "{after_first} bytes");
    // A run of something else makes the room: what the first run kept goes, the least
    // recently used first, until the cache is within it.
    let small = "let few = frame(i = seq(1, 20))\nprint(few.n_rows())\n";
    let (_, done_small) = run(&host, small, None, never);
    assert!(done_small.contains(r#""exit_code": 0"#), "{done_small}");
    let after_second = held(&host);
    assert!(after_second > 0, "something is kept");
    assert!(
        after_second <= 40_000,
        "{after_second} bytes in a room of 40,000"
    );
    // The first script run again computes what was let go, and tells the same.
    let (_, again) = run(&host, &text, None, never);
    assert_eq!(as_computed(&again), done);
    assert!(cached_in(&again).len() < 7);
}

/// The statements of an answer of `Host::standing`, each as `k` where it stands and a run
/// would read it from the cache, `s` where it stands, and `.` where it does not.
fn standing_row(answer: &str) -> String {
    use zeff_engine::result_schema::json::Json;
    let flag = |statement: &Json, name: &str| statement.get(name) == Some(&Json::Bool(true));
    parsed(answer)
        .get("statements")
        .and_then(Json::as_array)
        .expect("the statements")
        .iter()
        .map(
            |statement| match (flag(statement, "stands"), flag(statement, "kept")) {
                (true, true) => 'k',
                (true, false) => 's',
                (false, _) => '.',
            },
        )
        .collect()
}

#[test]
fn a_statement_is_known_to_be_stale_with_its_reason_before_anything_runs() {
    use zeff_engine::result_schema::json::Json;
    let host = Host::new("demo");
    host.read_clock_from(ticking);
    host.name_build("3f9c2a71");
    let script = "scripts/main.zeff";
    // Nothing has run: nothing stands, and nothing is written by the asking.
    let never_run = host.standing(script, KEPT_SCRIPT, None);
    assert!(
        never_run.starts_with(
            r#"{"type": "standing", "script": "scripts/main.zeff", "checked": true, "run": null, "#
        ),
        "{never_run}"
    );
    assert_eq!(standing_row(&never_run), "........");
    assert!(!host.holds(".zeff"));
    let (_, first) = run(&host, KEPT_SCRIPT, None, never);
    assert!(first.contains(r#""exit_code": 0"#), "{first}");
    // After the run every statement stands, under the key the run told it with, and the
    // bindings that printed nothing would be read from the cache.
    let after = host.standing(script, KEPT_SCRIPT, None);
    assert_eq!(standing_row(&after), "kksssksk");
    let keys = |line: &str| -> Vec<Json> {
        parsed(line)
            .get("statements")
            .and_then(Json::as_array)
            .expect("the statements")
            .iter()
            .map(|statement| statement.get("key").cloned().expect("a key"))
            .collect()
    };
    assert_eq!(keys(&after), keys(&first));
    // The script is edited and not run: the edited statement and what reads it are marked,
    // each with its reason, and the rest stands.
    let edited = KEPT_SCRIPT.replace("d.mean(y)", "d.median(y)");
    let stale = host.standing(script, &edited, None);
    assert_eq!(standing_row(&stale), "kksss..k");
    let statements = parsed(&stale);
    let statements = statements
        .get("statements")
        .and_then(Json::as_array)
        .expect("the statements");
    assert_eq!(
        statements[5].get("reasons").map(Json::line).as_deref(),
        Some(r#"[{"what": "statement"}]"#)
    );
    assert_eq!(
        statements[6].get("reasons").map(Json::line).as_deref(),
        Some(r#"[{"what": "reads", "index": 6, "line": 6, "name": "m"}]"#)
    );
    // What it says a run would read is what the run then reads.
    let would_read: Vec<usize> = standing_row(&stale)
        .chars()
        .enumerate()
        .filter(|(_, mark)| *mark == 'k')
        .map(|(at, _)| at + 1)
        .collect();
    let (_, second) = run(&host, &edited, None, never);
    assert_eq!(cached_in(&second), would_read);
    assert_eq!(
        standing_row(&host.standing(script, &edited, None)),
        "kksssksk"
    );
    // A script that does not check has nothing to say.
    let broken = host.standing(script, "let d = frame(x = [1.0, 2]\n", None);
    assert!(
        broken.contains(r#""checked": false"#) && broken.contains(r#""statements": []"#),
        "{broken}"
    );
    // Another build has other keys: to it nothing stands, and it says why.
    let other = Host::new("demo");
    other.read_clock_from(ticking);
    other.name_build("0000beef");
    for path in host
        .files(".zeff")
        .split('"')
        .filter(|part| part.starts_with(".zeff/"))
    {
        other.add_file(path, &host.file(path).expect("a listed file"));
    }
    let to_other = other.standing(script, &edited, None);
    assert_eq!(standing_row(&to_other), "........");
    assert!(to_other.contains(r#"{"what": "setting"}"#), "{to_other}");
}
