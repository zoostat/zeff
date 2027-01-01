//! The engine as a worker of the browser hosts it (Engine and Project Specification, section
//! 8.3, point 7: "The engine runs in its own worker (a Web Worker in the browser, a thread
//! natively), so the interface never freezes").
//!
//! A [`Host`] is one project held in memory: the interface gives it the project's files, asks
//! it to run a script, and is told the run's steps and what it prints as it goes, each as one
//! line of JSON, then its outcome. A run is cancelled between two steps by a flag the
//! interface sets in memory it shares with the worker: a worker that is computing reads no
//! message, so the engine asks for the flag itself.
//!
//! The functions here are plain Rust and are tested natively; `browser` binds them for
//! WebAssembly, and `js/` holds the worker script that carries the messages.

use std::path::Path;
use zeff_diagnostics::json_string;
use zeff_engine::control::{Control, Event};
use zeff_engine::fs::MemoryFileSystem;
use zeff_engine::project::Project;
use zeff_engine::run::{Frames, Plots, RunOptions, run_script_showing};

#[cfg(target_arch = "wasm32")]
mod browser;

/// Where the project lies in the worker's memory.
const ROOT: &str = "/project";

/// The largest budget a browser is given by default: 3.5 GB (section 8.3, point 7).
pub const LARGEST_DEFAULT: u64 = 3_500_000_000;

/// The memory budget of a window of the browser, where the project sets none: the smaller of
/// 3.5 GB and half the memory the device reports; 3.5 GB where it reports none.
pub fn default_budget(device_bytes: Option<u64>) -> u64 {
    device_bytes.map_or(LARGEST_DEFAULT, |bytes| (bytes / 2).min(LARGEST_DEFAULT))
}

/// One event of a run as a line of JSON: `type` is `started`, `finished`, `pass` or `output`.
pub fn event_json(event: &Event) -> String {
    match event {
        Event::Started {
            statement,
            of,
            line,
        } => format!(
            "{{\"type\": \"started\", \"statement\": {statement}, \"of\": {of}, \"line\": {line}}}"
        ),
        Event::Finished {
            statement,
            of,
            line,
            failed,
        } => format!(
            "{{\"type\": \"finished\", \"statement\": {statement}, \"of\": {of}, \"line\": {line}, \"failed\": {failed}}}"
        ),
        Event::Pass { pass, of, line } => format!(
            "{{\"type\": \"pass\", \"pass\": {pass}, \"of\": {}, \"line\": {line}}}",
            of.map_or("null".to_string(), |n| n.to_string())
        ),
        Event::Output { stdout, stderr } => format!(
            "{{\"type\": \"output\", \"stdout\": {}, \"stderr\": {}}}",
            json_string(stdout),
            json_string(stderr)
        ),
    }
}

/// The explained page of a diagnostic code (Language Reference, section 11.1), for the
/// interface's log and Help pane: a line of JSON of type `explained` whose `page` is the record
/// `zeff explain <code> --format json` prints, or of type `error` for a code no page explains.
/// The code is taken as it is written in a message, or as the link a diagnostic carries, in
/// either case of its letter. It needs no project.
pub fn explain(code: &str) -> String {
    let asked = code
        .strip_prefix("zeff://explain/")
        .unwrap_or(code)
        .to_ascii_uppercase();
    match zeff_engine::explain::explain(&asked) {
        Ok(page) => format!(
            "{{\"type\": \"explained\", \"page\": {}}}",
            zeff_engine::explain::json(&page)
        ),
        Err(_) => format!(
            "{{\"type\": \"error\", \"message\": {}}}",
            json_string(&format!("no code `{code}` has an explained page"))
        ),
    }
}

/// Every code with an explained page, by family, as a line of JSON of type `codes`: what the
/// Help pane lists before a page is asked for.
pub fn explained_codes() -> String {
    let families: Vec<String> = zeff_engine::explain::families()
        .iter()
        .map(|family| {
            let codes: Vec<String> = family
                .codes
                .iter()
                .map(|(code, title)| {
                    format!(
                        "{{\"code\": {}, \"kind\": {}, \"title\": {}}}",
                        json_string(code),
                        json_string(zeff_engine::explain::kind(code)),
                        json_string(title)
                    )
                })
                .collect();
            format!(
                "{{\"name\": {}, \"area\": {}, \"codes\": [{}]}}",
                json_string(family.name),
                json_string(family.area),
                codes.join(", ")
            )
        })
        .collect();
    format!(
        "{{\"type\": \"codes\", \"families\": [{}]}}",
        families.join(", ")
    )
}

/// The help file of this build (open decision #384, point 2): a line of JSON of type
/// `help_file` with the file's `name`, which carries the engine's version and the digest of
/// its pages, and `waiting`, how many help pages the engine is still without. A build that
/// has its pages inside waits for none. The host fetches the file of that name after the
/// start and gives it with [`supply_help`].
pub fn help_file() -> String {
    match zeff_engine::registry::registry() {
        Ok(registry) => format!(
            "{{\"type\": \"help_file\", \"name\": {}, \"waiting\": {}}}",
            json_string(&zeff_engine::help_file::name()),
            zeff_engine::help_file::waiting(registry)
        ),
        Err(errors) => registry_error(&errors),
    }
}

/// Give the engine its help file. The answer is the line of [`help_file`], with nothing
/// waiting, or a line of type `error` that says why the file was refused: it is of another
/// build, it is damaged, or this engine has its pages inside. A refused file changes nothing.
pub fn supply_help(file: &[u8]) -> String {
    let registry = match zeff_engine::registry::registry() {
        Ok(registry) => registry,
        Err(errors) => return registry_error(&errors),
    };
    match zeff_engine::help_file::supply(registry, file) {
        Ok(_) => help_file(),
        Err(message) => format!(
            "{{\"type\": \"error\", \"message\": {}}}",
            json_string(&message)
        ),
    }
}

/// The sample data file of this build (open decision #384, point 2): a line of JSON of type
/// `data_file` with the file's `name`, which carries the engine's version and the digest of
/// its sample data, and `waiting`, whether the engine is still without them. A build that has
/// its data inside never waits. The host fetches the file of that name after the start and
/// gives it with [`supply_data`]. Until then a script that reads a sample dataset stops with
/// Z0721.
pub fn data_file() -> String {
    format!(
        "{{\"type\": \"data_file\", \"name\": {}, \"waiting\": {}}}",
        json_string(&zeff_engine::data_file::name()),
        zeff_engine::data_file::waiting()
    )
}

/// Give the engine its sample data file. The answer is the line of [`data_file`], waiting no
/// more, or a line of type `error` that says why the file was refused: it is of another
/// build, it is damaged, or this engine has its data inside. A refused file changes nothing.
pub fn supply_data(file: &[u8]) -> String {
    match zeff_engine::data_file::supply(file) {
        Ok(_) => data_file(),
        Err(message) => format!(
            "{{\"type\": \"error\", \"message\": {}}}",
            json_string(&message)
        ),
    }
}

/// The readers' file of this build (risk R4; release 0.11.0, step 19b): a line of JSON of
/// type `readers_file` with the file's `name`, which carries the engine's version and the
/// digest of its readers, and `waiting`, whether the engine is still without them. A build
/// that has its readers inside never waits. The host fetches the file of that name the first
/// time a file of such a format is put into the project ([`readers_wanted`]) and gives it
/// with [`supply_readers`]. Until then a script that imports such a file stops with Z0723.
pub fn readers_file() -> String {
    format!(
        "{{\"type\": \"readers_file\", \"name\": {}, \"waiting\": {}}}",
        json_string(&zeff_engine::readers_file::name()),
        zeff_engine::readers_file::waiting()
    )
}

/// Give the engine its readers' file. The answer is the line of [`readers_file`], waiting no
/// more, or a line of type `error` that says why the file was refused: it is of another
/// build, it is cut short or damaged, or this engine has its readers inside. A refused file
/// changes nothing. `host` is the way to the file, which the host starts once it is taken.
pub fn supply_readers(file: &[u8], host: zeff_columns::readers::Host) -> String {
    match zeff_engine::readers_file::supply(file, host) {
        Ok(()) => readers_file(),
        Err(refused) => self::refused(&refused.to_string()),
    }
}

/// Be without the readers' file again: a host that could not start the file it gave says so
/// here. The answer is the line of [`readers_file`].
pub fn forget_readers() -> String {
    zeff_engine::readers_file::forget();
    readers_file()
}

/// Whether a file of the project is one the readers' file reads, while the engine is still
/// without it: a Parquet file, an Arrow file or a workbook, by its name or by its first
/// bytes, and not a file of the folders the engine keeps for itself.
pub fn readers_wanted(path: &str, bytes: &[u8]) -> bool {
    zeff_engine::readers_file::wanted(path, bytes)
}

/// The help page `zeff help <name>` prints, a code's among them: a line of JSON of type `help`
/// with the `name` asked for, the `kind` of page, the `page` in its parts and its `text`, the
/// very record of `zeff help <name> --format json` (open decision #388), or of type `error`
/// when nothing is called `name`. Before the help file has been given, a function's page is
/// its header, usage and arguments, and what says where the rest is.
pub fn help(name: &str) -> String {
    let registry = match zeff_engine::registry::registry() {
        Ok(registry) => registry,
        Err(errors) => return registry_error(&errors),
    };
    match zeff_engine::help::find(registry, name) {
        Ok(found) => found.json(registry, name),
        Err(message) => format!(
            "{{\"type\": \"error\", \"message\": {}}}",
            json_string(&message)
        ),
    }
}

/// The line of type `error` for a registry that did not build, which is a bug in Zeff.
fn registry_error<E: ToString>(errors: &[E]) -> String {
    format!(
        "{{\"type\": \"error\", \"message\": {}}}",
        json_string(
            &errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ")
        )
    )
}

/// The index of methods (open decision #211, stage 2): a line of JSON of type `methods`, the
/// engine's version and the topics in their order, each with its methods by name, file name,
/// one line and call. What the Help place lists on its home page.
pub fn methods() -> String {
    match zeff_engine::methods::index() {
        Ok(topics) => zeff_engine::methods::index_json(&topics),
        Err(errors) => format!(
            "{{\"type\": \"error\", \"message\": {}}}",
            json_string(
                &errors
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; ")
            )
        ),
    }
}

/// One method of the index, by its name or its file name: a line of JSON of type `method`
/// whose `page` holds every part of the page (the sentences, the example and what the engine
/// printed for it, the functions and options it uses, each with its line, and how R and Stata
/// write it), or of type `error` for a name no method has.
pub fn method(name: &str) -> String {
    let asked = name.strip_prefix("zeff://method/").unwrap_or(name);
    let found = zeff_engine::methods::index().ok().and_then(|topics| {
        let registry = zeff_engine::registry::registry().ok()?;
        zeff_engine::methods::find(&topics, asked)
            .map(|(topic, method)| zeff_engine::methods::json(topic, method, registry))
    });
    match found {
        Some(page) => format!("{{\"type\": \"method\", \"page\": {page}}}"),
        None => format!(
            "{{\"type\": \"error\", \"message\": {}}}",
            json_string(&format!("no method is called `{name}`"))
        ),
    }
}

/// The pages of the language (open decision #211, item 8): a line of JSON of type `language`,
/// the engine's version and the pages in their order, each by name, file name, one line and
/// the words of the language it is found by.
pub fn language() -> String {
    match zeff_engine::language_pages::index() {
        Ok(pages) => zeff_engine::language_pages::index_json(&pages),
        Err(errors) => format!(
            "{{\"type\": \"error\", \"message\": {}}}",
            json_string(
                &errors
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; ")
            )
        ),
    }
}

/// One page of the language, by its name, its file name, the link a page carries or a word of
/// the language it is found by (`for`, `NA`): a line of JSON of type `language_page` whose
/// `page` holds every part of the page (the sentences, the example and what the engine printed
/// for it, the rules, how R and Stata write the same, and the functions it names), or of type
/// `error`.
pub fn language_page(name: &str) -> String {
    let asked = name.strip_prefix("zeff://language/").unwrap_or(name);
    let found = zeff_engine::language_pages::index().ok().and_then(|pages| {
        let registry = zeff_engine::registry::registry().ok()?;
        zeff_engine::language_pages::find(&pages, asked)
            .or_else(|| zeff_engine::language_pages::of_word(&pages, asked))
            .map(|page| zeff_engine::language_pages::json(page, registry))
    });
    match found {
        Some(page) => format!("{{\"type\": \"language_page\", \"page\": {page}}}"),
        None => format!(
            "{{\"type\": \"error\", \"message\": {}}}",
            json_string(&format!("no page of the language is called `{name}`"))
        ),
    }
}

/// A project in memory, and the runs made in it.
pub struct Host {
    fs: MemoryFileSystem,
    /// The frames the bindings of the last run held when it ended, for the interface to show.
    frames: std::cell::RefCell<Frames>,
    /// The plots the statements of the last run made, for the interface to draw at the size
    /// of its pane (open decision #197).
    plots: std::cell::RefCell<Plots>,
    /// What each statement of the last run printed, with the values it printed and their
    /// places in it, for the interface to have the print again at the width of its pane
    /// (open decision #175, C6).
    prints: std::cell::RefCell<Vec<(String, Vec<zeff_core::runtime::Shown>)>>,
    /// What the embedding says of this build, where it says anything ([`Host::name_build`]).
    named: std::cell::RefCell<Option<String>>,
    /// When this host made its first run, where it had a clock: what stands for the build
    /// of an engine built from source that was given no name.
    began: std::cell::OnceCell<Option<i64>>,
}

/// A statement that took less than this, in microseconds, is not kept in the result cache:
/// it is computed again sooner than its entry is read. The same as `zeff run` has.
pub const KEPT_FROM_US: i64 = 10_000;

/// The cache of a project in a browser may take one part in this many of the memory budget,
/// where the project's `zeff.toml` sets no `cache` (open decision #424): the copies of the
/// import cache and the tables of the result cache lie in the same memory as the run.
pub const CACHE_SHARE: u64 = 8;

/// The narrowest page a print is made for, as `--width` has it.
pub const NARROWEST: usize = 40;

/// The working files that are one engine's alone: the hashes and the schemas of the
/// project's files. Each says of a file "as it was when I looked", by its size and its times
/// (Engine and Project Specification, section 8.7, "Hashing"). The times of a project in
/// memory are this engine's own count, and begin again in the next engine. A file changed
/// while the page was closed, and put back at the same size, would then pass for the file it
/// replaced, and its old copy in the import cache would be served for it. So the two files
/// are neither listed for keeping nor taken back; every other working file is found by a
/// hash of bytes, and is safe to keep.
pub const OF_ONE_ENGINE: [&str; 2] = [
    zeff_engine::hashes::HASHES_FILE,
    zeff_engine::schemas::CACHE_FILE,
];

/// What a record says of the engine that made it, for a run in an interface's worker: the
/// version, whether the release workflow built it, and `web` as the machine it was built
/// for. The commit and the compiler are not known here.
pub fn build() -> zeff_engine::run_record::Build {
    let kind = match option_env!("ZEFF_OFFICIAL_BUILD") {
        Some("1") => "official",
        _ => "source",
    };
    zeff_engine::run_record::Build {
        target: Some("web".to_string()),
        ..zeff_engine::run_record::Build::plain(kind)
    }
}

/// A line of JSON of type `error`, for something asked of the host that it cannot give.
fn refused(message: &str) -> String {
    format!(
        "{{\"type\": \"error\", \"message\": {}}}",
        json_string(message)
    )
}

/// A view as an interface writes it ([`Host::plot_view`]), or what is wrong with it.
fn view_of(text: &str) -> Result<zeff_plot::view::View, String> {
    use zeff_engine::result_schema::json::Json;
    let parsed = Json::parse(text);
    let Some(Json::Object(members)) = &parsed else {
        return Err(
            "a view is an object with any of `x`, `y`, `fit` and `hidden`, as in `{\"x\": [0, 10], \"fit\": true}`"
                .to_string(),
        );
    };
    if let Some((name, _)) = members
        .iter()
        .find(|(name, _)| !["x", "y", "fit", "hidden"].contains(&name.as_str()))
    {
        return Err(format!(
            "`{name}` is no part of a view, which has any of `x`, `y`, `fit` and `hidden`"
        ));
    }
    let view = parsed.as_ref();
    let limits = |name: &str| -> Result<Option<(f64, f64)>, String> {
        match view.and_then(|view| view.get(name)) {
            None | Some(Json::Null) => Ok(None),
            Some(given) => match given.as_array() {
                Some([lower, upper]) => match (lower, upper) {
                    (Json::Number(lower), Json::Number(upper)) => {
                        match (lower.parse::<f64>(), upper.parse::<f64>()) {
                            (Ok(lower), Ok(upper)) => Ok(Some((lower, upper))),
                            _ => Err(()),
                        }
                    }
                    _ => Err(()),
                },
                _ => Err(()),
            }
            .map_err(|()| {
                format!("`{name}` of a view is the two limits of the axis, as in `[0, 10]`")
            }),
        }
    };
    let fit = match view.and_then(|view| view.get("fit")) {
        None | Some(Json::Null) => false,
        Some(Json::Bool(fit)) => *fit,
        Some(_) => return Err("`fit` of a view is `true` or `false`".to_string()),
    };
    let mut hidden: Vec<(String, usize)> = Vec::new();
    match view.and_then(|view| view.get("hidden")) {
        None | Some(Json::Null) => {}
        Some(given) => {
            let keys = given.as_array().and_then(|keys| {
                keys.iter()
                    .map(|key| {
                        Some((
                            key.get("scale")?.as_str()?.to_string(),
                            key.get("place")?.as_count()?,
                        ))
                    })
                    .collect::<Option<Vec<(String, usize)>>>()
            });
            match keys {
                Some(keys) => hidden = keys,
                None => {
                    return Err(
                        "`hidden` of a view is a list of keys, each with its `scale` and its `place` from 1, as in `[{\"scale\": \"color\", \"place\": 2}]`"
                            .to_string(),
                    );
                }
            }
        }
    }
    Ok(zeff_plot::view::View {
        x: limits("x")?,
        y: limits("y")?,
        fit,
        hidden,
    })
}

impl Host {
    /// A project called `name`, pinned to this engine, with nothing in it yet.
    pub fn new(name: &str) -> Host {
        let fs = MemoryFileSystem::new();
        // The import cache (Engine and Project Specification, section 8.7): a copy of each
        // imported frame, packed, kept beside the project's files for as long as the page
        // holds them, so that a second run of a script does not parse its files again.
        fs.keep_copies();
        fs.add_file(
            format!("{ROOT}/zeff.toml"),
            format!(
                "[project]\nname = {}\nzeff = \"{}\"\nedition = \"preview\"\n",
                json_string(name),
                zeff_engine::VERSION
            ),
        );
        Host {
            fs,
            frames: std::cell::RefCell::default(),
            plots: std::cell::RefCell::default(),
            prints: std::cell::RefCell::default(),
            named: std::cell::RefCell::default(),
            began: std::cell::OnceCell::new(),
        }
    }

    /// Say what build this is beyond its version, in a few characters with no space: a hash
    /// of the engine's file serves. The name goes into the key of every result (Engine and
    /// Project Specification, section 8.3, point 4), so a result is taken from the cache
    /// only by the build that kept it. An interface that keeps a project between visits
    /// gives the name so that an engine built from source knows its own results again after
    /// the page is opened anew; without a name such an engine takes only what it kept
    /// itself, since its code may have changed while its version stood. A build of the
    /// release workflow needs no name: its version says what it is.
    pub fn name_build(&self, name: &str) {
        let name: String = name
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_'))
            .take(64)
            .collect();
        *self.named.borrow_mut() = (!name.is_empty()).then_some(name);
    }

    /// What this build is, for the keys of the result cache: the kind of build, `web`, and
    /// the name the embedding gave. An engine built from source with no name stands as the
    /// time of its own first run, so that nothing it finds from an earlier engine passes for
    /// its own; with no clock either it is `None`, and its runs keep and take no result.
    fn build_identity(&self) -> Option<String> {
        use zeff_engine::fs::FileSystem;
        let kind = build().build;
        if let Some(name) = self.named.borrow().as_deref() {
            return Some(format!("{kind} web {name}"));
        }
        if kind == "official" {
            return Some(format!("{kind} web"));
        }
        let began = (*self.began.get_or_init(|| self.fs.now()))?;
        Some(format!("{kind} web from {began}"))
    }

    /// A frame of the last run as the bytes of an Arrow stream, with its column types, labels
    /// and categories (section 8.3, point 5), or `None` where no binding of that name held a
    /// frame. The worker passes the buffer of these bytes to the interface, which then owns
    /// it: the bytes are not copied between the two (section 8.3, "Browser transfers").
    pub fn frame(&self, name: &str) -> Option<Vec<u8>> {
        let frames = self.frames.borrow();
        let (_, frame) = frames.iter().find(|(bound, _)| bound == name)?;
        zeff_columns::write_ipc(&frame.table).ok()
    }

    /// A file of the project read back, by its path from the project's folder: what a script
    /// wrote with `export` or `save`, or what the interface put in. `None` where there is none.
    pub fn file(&self, path: &str) -> Option<Vec<u8>> {
        use zeff_engine::fs::FileSystem;
        let at = format!("{ROOT}/{}", path.trim_start_matches('/'));
        self.fs.read(Path::new(&at)).ok()
    }

    /// A plot of the last run as an SVG, laid out on a page of `width` by `height` points
    /// without a new run (open decision #197; Zemp Specification, section 7, "Redraw to
    /// fit"): the interface gives the size of its pane and is given the plot at that size,
    /// its text at the sizes of the theme, never stretched. `index` is the plot's place in the
    /// list the run's outcome gave. `theme` is `journal`, `minimal`, `slide` or `screen`;
    /// without one the plot has the theme its script gave it. `mode` is `light` or `dark`,
    /// the form of the theme (open decision #349): without one the form is the plot's own,
    /// or the light one of a theme named here; `screen` alone has a dark form in this
    /// release, so an interface turns a plot from light to dark and back without a run by
    /// asking for `screen` in each. The layout and the writer are those of
    /// `export`, so at the points of a page `export` writes, the text is the same byte for
    /// byte. What comes back is a line of JSON of type `plot`, or of type `error` with
    /// `of_size` saying whether the size is at fault (a pane too small for the plot's labels)
    /// or the plot.
    pub fn plot_svg(
        &self,
        index: usize,
        width: f64,
        height: f64,
        theme: Option<&str>,
        mode: Option<&str>,
    ) -> String {
        self.plot_drawn(index, width, height, theme, mode, None)
    }

    /// A plot of the last run under a view, laid out at a size without a new run (open
    /// decision #350, points 3, 4 and 7): within limits along its axes, the other axis
    /// fitted where asked, and without the groups whose keys are switched off. `view` is a
    /// JSON object with any of `x` and `y`, each the two limits of an axis in its own units
    /// (on an axis of dates, microseconds since 1970-01-01 00:00:00 UTC), `fit`, whether
    /// the axis without limits is fitted to the marks in sight, and `hidden`, a list of
    /// keys, each with its `scale` and its `place` on it from 1. The limits act as
    /// `scale_x(limits:)` and `scale_y(limits:)` do, and nothing is computed again. The
    /// answer is that of [`Host::plot_svg`] with `frame` after it: where each panel and
    /// each key of a legend stands on the page, the scales of each panel, and the limits
    /// the view set (`zeff_plot::figure::Seen::frame`). A view of `{}` gives the plot as
    /// it is, with its frame.
    pub fn plot_view(
        &self,
        index: usize,
        width: f64,
        height: f64,
        theme: Option<&str>,
        mode: Option<&str>,
        view: &str,
    ) -> String {
        self.plot_drawn(index, width, height, theme, mode, Some(view))
    }

    fn plot_drawn(
        &self,
        index: usize,
        width: f64,
        height: f64,
        theme: Option<&str>,
        mode: Option<&str>,
        view: Option<&str>,
    ) -> String {
        use zeff_core::value::{ThemeMode, ThemeName};
        let view = match view.map(view_of) {
            Some(Err(why)) => return refused(&why),
            Some(Ok(view)) => Some(view),
            None => None,
        };
        let plots = self.plots.borrow();
        let Some(made) = plots.get(index) else {
            return refused(&format!(
                "the last run made {}, and none is numbered {index}",
                match plots.len() {
                    0 => "no plot".to_string(),
                    1 => "1 plot, numbered 0".to_string(),
                    n => format!("{n} plots, numbered 0 to {}", n - 1),
                }
            ));
        };
        let named = match theme {
            None => None,
            Some(name) => match ThemeName::named(name) {
                Some(name) => Some(name),
                None => {
                    return refused(&format!(
                        "`{name}` is no theme of a plot: `journal`, `minimal`, `slide` or `screen`"
                    ));
                }
            },
        };
        let form = match mode {
            None => None,
            Some(name) => match ThemeMode::named(name) {
                Some(mode) => Some(mode),
                None => {
                    return refused(&format!(
                        "`{name}` is no form of a theme: `light` or `dark`"
                    ));
                }
            },
        };
        // The theme and the form the plot is drawn in: those asked for, or the plot's own.
        let drawn_by = named.unwrap_or(made.plot.theme.name);
        let drawn_in = form.unwrap_or(if named.is_some() {
            ThemeMode::Light
        } else {
            made.plot.theme.mode
        });
        if drawn_in == ThemeMode::Dark && drawn_by != ThemeName::Screen {
            return refused(&format!(
                "`dark` is the dark form of `screen`, and `{}` has none",
                drawn_by.name()
            ));
        }
        let drawn = match &view {
            Some(view) => zeff_plot::figure::seen_at(&made.plot, view, width, height, named, form)
                .map(|seen| (seen.svg, Some(seen.frame))),
            None => zeff_plot::figure::svg_at(&made.plot, width, height, named, form)
                .map(|svg| (svg, None)),
        };
        match drawn {
            // The form is told where it is not the light one, so that an answer of an
            // earlier engine reads as it did, and the frame where a view was given.
            Ok((svg, frame)) => format!(
                "{{\"type\": \"plot\", \"index\": {index}, \"width\": {}, \"height\": {}, \"theme\": {},{} \"svg\": {}{}}}",
                zeff_plot::json::number(width),
                zeff_plot::json::number(height),
                json_string(drawn_by.name()),
                if drawn_in == ThemeMode::Dark {
                    " \"mode\": \"dark\","
                } else {
                    ""
                },
                json_string(&svg),
                match frame {
                    Some(frame) => format!(", \"frame\": {frame}"),
                    None => String::new(),
                }
            ),
            Err(problem) => format!(
                "{{\"type\": \"error\", \"message\": {}, \"of_size\": {}}}",
                json_string(&problem.message),
                problem.of_size
            ),
        }
    }

    /// What a statement of the last run printed, made again at `width` characters without a
    /// new run (open decision #175, C6; Zemp Specification, section 5, the opened result):
    /// every frame and table it printed wraps at that width, in blocks of columns, and
    /// everything else is as it was. `statement` is the statement's place from 1, as the
    /// outcome and the events of the run number it. The text is what `zeff run --width
    /// <width>` prints for that statement, character for character. A line of JSON of type
    /// `printed`, or of type `error`.
    pub fn print_at(&self, statement: usize, width: usize) -> String {
        if width < NARROWEST {
            return refused(&format!(
                "a print is at least {NARROWEST} characters wide, and {width} was asked for"
            ));
        }
        let prints = self.prints.borrow();
        let Some((stdout, shown)) = statement.checked_sub(1).and_then(|at| prints.get(at)) else {
            return refused(&format!(
                "the last run ran {}, and none is numbered {statement}",
                match prints.len() {
                    0 => "no statement".to_string(),
                    1 => "1 statement, numbered 1".to_string(),
                    n => format!("{n} statements, numbered 1 to {n}"),
                }
            ));
        };
        format!(
            "{{\"type\": \"printed\", \"statement\": {statement}, \"width\": {width}, \"stdout\": {}}}",
            json_string(&zeff_core::runtime::printed_at(stdout, shown, width))
        )
    }

    /// A plot of the last run as its scene (section 8.3, point 5; Zemp Specification, section
    /// 7): the scales with their breaks and labels, the panels, and every layer's marks in the
    /// units of the data, as the engine's own JSON of a scene, for an interface that reads the
    /// values under the pointer, shows one panel alone, or sets two plots on shared axes. A
    /// line of JSON of type `scene`, or of type `error`.
    pub fn plot_scene(&self, index: usize) -> String {
        let plots = self.plots.borrow();
        match plots.get(index) {
            Some(made) => format!(
                "{{\"type\": \"scene\", \"index\": {index}, \"scene\": {}}}",
                zeff_plot::scene::scene(&made.plot).json().write_line()
            ),
            None => refused(&format!("the last run made no plot numbered {index}")),
        }
    }

    /// The scene of a plot of the last run under a view ([`Host::plot_view`]): the marks in
    /// sight, the scales within the limits, and the keys switched off under `hidden`. A line
    /// of JSON of type `scene`, or of type `error`.
    pub fn scene_view(&self, index: usize, view: &str) -> String {
        let view = match view_of(view) {
            Ok(view) => view,
            Err(why) => return refused(&why),
        };
        let plots = self.plots.borrow();
        let Some(made) = plots.get(index) else {
            return refused(&format!("the last run made no plot numbered {index}"));
        };
        match zeff_plot::figure::scene_seen(&made.plot, &view) {
            Ok(scene) => format!("{{\"type\": \"scene\", \"index\": {index}, \"scene\": {scene}}}"),
            Err(why) => refused(&why),
        }
    }

    /// Whether the project holds a file or a folder at this path from its folder.
    pub fn holds(&self, path: &str) -> bool {
        use zeff_engine::fs::FileSystem;
        let at = format!("{ROOT}/{}", path.trim_start_matches('/'));
        self.fs.is_file(Path::new(&at)) || self.fs.is_dir(Path::new(&at))
    }

    /// Put a file into the project, by its path from the project's folder (`data/wages.csv`,
    /// `functions/clean.zeff`, `zeff.toml`); a file of that path is replaced.
    ///
    /// Two working files of the engine are not taken ([`OF_ONE_ENGINE`]): they vouch for the
    /// project's files by their times, and are an earlier engine's when they are put in.
    pub fn add_file(&self, path: &str, bytes: &[u8]) {
        let path = path.trim_start_matches('/');
        if OF_ONE_ENGINE.contains(&path) {
            return;
        }
        self.fs.add_file(format!("{ROOT}/{path}"), bytes);
    }

    /// Fix the time: microseconds since 1970-01-01 00:00:00 of the local wall clock with no
    /// zone. What `today()` and `now()` read, and when a run and each of its statements is
    /// recorded as having begun. For a host with no clock of its own, as in a test. A host
    /// that was never given the time has no clock, and its runs are `undated`.
    pub fn set_clock(&self, micros: i64) {
        self.fs.set_clock(micros);
    }

    /// Read the time from `source` whenever a run asks for it, in the same count: the
    /// device's clock, which runs. The browser's build gives the worker script's.
    pub fn read_clock_from(&self, source: fn() -> Option<i64>) {
        self.fs.read_clock_from(source);
    }

    /// The last output of `script` (open decision #179): the last recorded run of the script
    /// with each statement as the run told it, the run it is from and when it began, as a
    /// line of JSON of type `last_run` (`zeff_engine::run_output::last`). No script is run.
    /// Where no run of the script is recorded, `run` is null and there are no statements.
    pub fn last_run(&self, script: &str) -> String {
        use zeff_engine::result_schema::json::Json;
        zeff_engine::run_output::last(&self.fs, Path::new(ROOT), script)
            .unwrap_or_else(|| {
                Json::object(vec![
                    ("type", Json::text("last_run")),
                    ("script", Json::text(script)),
                    ("run", Json::Null),
                    ("statements", Json::Array(Vec::new())),
                ])
            })
            .line()
    }

    /// The files of a folder of the project and of the folders inside it, by their paths
    /// from the project's folder, in order, as a line of JSON of type `files`. An interface
    /// that keeps a project between visits asks it for `.zeff`, reads each file back
    /// (`Host::file`) and puts it into the project again when the project is next opened
    /// (`Host::add_file`): the records of the runs, their outputs and the caches. A folder
    /// the project does not hold has no files. The working files of this engine alone
    /// ([`OF_ONE_ENGINE`]) are left out.
    pub fn files(&self, folder: &str) -> String {
        use zeff_engine::fs::FileSystem;
        let folder = folder.trim_matches('/');
        let mut found: Vec<String> = Vec::new();
        let mut open: Vec<String> = vec![folder.to_string()];
        while let Some(inside) = open.pop() {
            let at = if inside.is_empty() {
                ROOT.to_string()
            } else {
                format!("{ROOT}/{inside}")
            };
            for name in self.fs.list(Path::new(&at)).unwrap_or_default() {
                let path = if inside.is_empty() {
                    name
                } else {
                    format!("{inside}/{name}")
                };
                let whole = format!("{ROOT}/{path}");
                if self.fs.is_dir(Path::new(&whole)) {
                    open.push(path);
                } else if !OF_ONE_ENGINE.contains(&path.as_str()) {
                    found.push(path);
                }
            }
        }
        found.sort();
        format!(
            "{{\"type\": \"files\", \"folder\": {}, \"files\": [{}]}}",
            json_string(folder),
            found
                .iter()
                .map(|path| json_string(path))
                .collect::<Vec<_>>()
                .join(", ")
        )
    }

    /// How a script of `project` is run here, on a device of `device_bytes`: what
    /// [`Host::run`] runs under, and what [`Host::standing`] asks under, so that a key made
    /// without a run is the key the run makes.
    fn options(&self, project: &Project, device_bytes: Option<u64>) -> RunOptions {
        // The memory the run may take, and the room of the cache, which lies in the same
        // memory: the project's own `cache`, or a part of the budget.
        let budget = project
            .manifest
            .memory
            .as_deref()
            .and_then(zeff_engine::budget::parse_size)
            .unwrap_or_else(|| default_budget(device_bytes));
        let room = project
            .manifest
            .cache
            .as_deref()
            .and_then(zeff_engine::budget::parse_size)
            .unwrap_or(budget / CACHE_SHARE);
        let build = self.build_identity();
        RunOptions {
            // The project's own `memory` comes first; without one the browser has a default,
            // where the command line has none.
            memory: match project.manifest.memory {
                Some(_) => None,
                None => Some(default_budget(device_bytes)),
            },
            // The record holds the hash of each statement's result, and each statement is
            // told with its identity, the key of its result (open decision #175, C2).
            hash_results: true,
            result_keys: true,
            // Results kept between two runs (C14): a binding whose statement and whose
            // inputs are as they were is read from the cache and not computed. The cache is
            // held to its room, the least recently used going first.
            results: build.is_some().then_some(zeff_engine::run::ResultUse {
                fresh: false,
                from_us: KEPT_FROM_US,
            }),
            build,
            cache: Some(room),
            ..RunOptions::default()
        }
    }

    /// Whether each statement's result still stands (open decision #175, C3): for the text
    /// of `script` as it stands and without a run, each statement with its key, whether what
    /// the last output shows of it is still the result of the code, whether a run would
    /// read it from the cache, and where it does not stand, why, as a line of JSON of type
    /// `standing` (`zeff_engine::standing::standing`).
    pub fn standing(&self, script: &str, text: &str, device_bytes: Option<u64>) -> String {
        use zeff_engine::result_schema::json::Json;
        let unchecked = || {
            Json::object(vec![
                ("type", Json::text("standing")),
                ("script", Json::text(script)),
                ("checked", Json::Bool(false)),
                ("run", Json::Null),
                ("statements", Json::Array(Vec::new())),
            ])
            .line()
        };
        let Ok(project) = Project::open(&self.fs, Path::new(ROOT)) else {
            return unchecked();
        };
        let Ok(registry) = zeff_engine::registry::registry() else {
            return unchecked();
        };
        let options = self.options(&project, device_bytes);
        zeff_engine::standing::standing(&self.fs, &project, script, text, registry, &options, true)
            .line()
    }

    /// Run the text of `script` (its path in the project). `tell` is given each event as a
    /// line of JSON while the run goes; `cancelled` is asked before each step. The budget is
    /// the project's `memory`, or the browser's default for a device of `device_bytes`. What
    /// comes back is the outcome, as a line of JSON of type `done`.
    ///
    /// The run is recorded in the project as a run of `zeff run` is, with what each statement
    /// printed and said beside the record (`zeff_engine::run_output`), so that the last
    /// output can be shown again without a run ([`Host::last_run`]).
    pub fn run(
        &self,
        script: &str,
        text: &str,
        device_bytes: Option<u64>,
        cancelled: fn() -> bool,
        tell: &dyn Fn(&str),
    ) -> String {
        let project = match Project::open(&self.fs, Path::new(ROOT)) {
            Ok(project) => project,
            Err(_) => {
                self.frames.borrow_mut().clear();
                self.plots.borrow_mut().clear();
                self.prints.borrow_mut().clear();
                return self.done(
                    1,
                    "",
                    "error[Z0709]: the project's `zeff.toml` could not be read\n",
                );
            }
        };
        let options = self.options(&project, device_bytes);
        let control = Control::asking(cancelled);
        let listener = |event: &Event| tell(&event_json(event));
        let (outcome, showing) = run_script_showing(
            &self.fs,
            &project,
            script,
            text,
            &options,
            &control,
            Some(&listener),
        );
        *self.frames.borrow_mut() = showing.frames;
        *self.plots.borrow_mut() = showing.plots;
        *self.prints.borrow_mut() = outcome
            .output
            .statements
            .iter()
            .zip(showing.prints)
            .map(|(statement, shown)| (statement.stdout.clone(), shown))
            .collect();
        // Each statement with its result's type and dimensions and what it depends on (open
        // decision #175, C5), read from the script as it is checked in the project. The
        // record of the run is made from the same, and kept with the output beside it. A
        // project that cannot be written keeps neither, and the run is told all the same.
        let statements = match zeff_engine::registry::registry() {
            Ok(registry) => {
                let (mut record, facts) = zeff_engine::run_record::Record::with_facts(
                    &self.fs,
                    &project,
                    script,
                    text,
                    &outcome,
                    &options,
                    crate::build(),
                    registry,
                );
                if zeff_engine::run_record::keep(&self.fs, &project.root, &mut record).is_ok() {
                    let _ = zeff_engine::run_output::keep(
                        &self.fs,
                        &project.root,
                        &record,
                        &facts,
                        &zeff_engine::run::setting_of(&project, script, &options),
                    );
                }
                zeff_engine::statements::json(&facts)
            }
            Err(_) => "[]".to_string(),
        };
        self.done_with(
            outcome.exit_code,
            &outcome.output.stdout,
            &outcome.output.stderr,
            &statements,
        )
    }

    /// "Report a problem" (Language Reference, section 11.1, "Bug reports"; release 0.8.0,
    /// step 20a): the report `zeff report-bug` builds, of the text of `script` as it stands.
    /// The script is run here, once whole and once with the statements kept; nothing is
    /// written and nothing is sent: the report comes back as a line of JSON of type `report`
    /// for the interface to show, with its name, its kind (`error`, `internal error` or
    /// `wrong result`), its code, how many statements it keeps of how many, and the files the
    /// kept statements read, by name. A result believed wrong is named by `line` with its
    /// `reference` (the name of the user's file and its text). Where there is nothing to
    /// report, the line is of type `error` and says why.
    pub fn report_bug(
        &self,
        script: &str,
        text: &str,
        line: Option<u32>,
        reference: Option<(&str, &str)>,
        platform: &str,
        device_bytes: Option<u64>,
    ) -> String {
        use zeff_engine::bug_report::{Asked, build};
        let failed = |message: &str| {
            format!(
                "{{\"type\": \"error\", \"message\": {}}}",
                json_string(message)
            )
        };
        let Ok(project) = Project::open(&self.fs, Path::new(ROOT)) else {
            return failed("the project's `zeff.toml` could not be read");
        };
        let asked = Asked {
            script,
            text,
            line,
            reference,
            include_data: false,
            synthetic: false,
            trials: zeff_engine::bug_report::TRIALS,
            platform,
            options: RunOptions {
                memory: match project.manifest.memory {
                    Some(_) => None,
                    None => Some(default_budget(device_bytes)),
                },
                ..RunOptions::default()
            },
        };
        match build(&self.fs, &project, &asked) {
            Ok(report) => {
                let files: Vec<String> = report
                    .files
                    .iter()
                    .map(|(name, _)| json_string(name))
                    .collect();
                format!(
                    "{{\"type\": \"report\", \"name\": {}, \"kind\": {}, \"code\": {}, \"kept\": {}, \"of\": {}, \"reduced\": {}, \"files\": [{}], \"text\": {}}}",
                    json_string(&report.name),
                    json_string(report.kind.name()),
                    report
                        .code
                        .as_deref()
                        .map_or("null".to_string(), json_string),
                    report.kept,
                    report.of,
                    report.reduced,
                    files.join(", "),
                    json_string(&report.text)
                )
            }
            Err(none) => failed(&none.to_string()),
        }
    }

    /// The outcome of a run as a line of JSON, with the plots its statements made, each with
    /// its number, the name that binds it where one does, the line of its statement, its kind
    /// (the marks of its layers) and its theme, and the frames its bindings hold, each by
    /// name with its rows and variables: what an interface lists before it asks for one.
    fn done(&self, exit_code: i32, stdout: &str, stderr: &str) -> String {
        self.done_with(exit_code, stdout, stderr, "[]")
    }

    /// [`Host::done`] with the statements of the run, a JSON list: each with its place, its
    /// lines, the name it binds, its result's type and dimensions, what it printed and said,
    /// the statements it reads and the functions it calls, and whether it sets the seed,
    /// draws, reads a file or writes one.
    fn done_with(&self, exit_code: i32, stdout: &str, stderr: &str, statements: &str) -> String {
        let frames: Vec<String> = self
            .frames
            .borrow()
            .iter()
            .map(|(name, frame)| {
                format!(
                    "{{\"name\": {}, \"rows\": {}, \"variables\": {}}}",
                    json_string(name),
                    frame.table.rows(),
                    frame.table.names().len()
                )
            })
            .collect();
        let plots: Vec<String> = self
            .plots
            .borrow()
            .iter()
            .enumerate()
            .map(|(index, made)| {
                let mut marks: Vec<&str> = Vec::new();
                for layer in &made.plot.layers {
                    let mark = layer.mark.name();
                    if !marks.contains(&mark) {
                        marks.push(mark);
                    }
                }
                // A plot that draws a diagram has no mark: it is listed as what it is.
                if made.plot.diagram.is_some() {
                    marks.push("diagram");
                }
                // The theme is the plot's own, `journal` where its script gives none, and
                // `themed` says whether the script gives one: an application draws a plot
                // with none in the theme it chooses (open decision #349, point 4). The form
                // is told where it is the dark one.
                format!(
                    "{{\"index\": {index}, \"name\": {}, \"line\": {}, \"kind\": {}, \"theme\": {},{} \"themed\": {}}}",
                    made.name.as_deref().map_or("null".to_string(), json_string),
                    made.line,
                    json_string(&marks.join(", ")),
                    json_string(made.plot.theme.name.name()),
                    if made.plot.theme.mode == zeff_core::value::ThemeMode::Dark {
                        " \"mode\": \"dark\","
                    } else {
                        ""
                    },
                    made.plot.themed
                )
            })
            .collect();
        format!(
            "{{\"type\": \"done\", \"exit_code\": {exit_code}, \"stdout\": {}, \"stderr\": {}, \"statements\": {statements}, \"plots\": [{}], \"frames\": [{}]}}",
            json_string(stdout),
            json_string(stderr),
            plots.join(", "),
            frames.join(", ")
        )
    }
}
