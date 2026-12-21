//! The bindings of the WebAssembly build: what the worker script calls, and what it must
//! provide.
//!
//! `wasm-bindgen` generates code that uses `unsafe`, which the rest of the workspace denies;
//! the permission is given here and in the conformance crate's entry, and nowhere else
//! (docs/decisions.md).
#![allow(unsafe_code)]

use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen]
extern "C" {
    /// The worker script's `zeffHost.event`: one event of the run, as a line of JSON.
    #[wasm_bindgen(js_namespace = zeffHost, js_name = event)]
    fn host_event(json: &str);

    /// The worker script's `zeffHost.cancelled`: whether the interface has set the flag the
    /// two share.
    #[wasm_bindgen(js_namespace = zeffHost, js_name = cancelled)]
    fn host_cancelled() -> bool;

    /// The worker script's `zeffHost.readers`: a question for the readers' file of the build
    /// and the file to read. What comes back is the answer and one byte more, which says how
    /// the asking ended: 0 for an answer, 1 where a reader stopped on what the file holds,
    /// and 2 where the readers ended otherwise, in which two cases there is no answer.
    #[wasm_bindgen(js_namespace = zeffHost, js_name = readers)]
    fn host_readers(question: &[u8], file: &[u8]) -> Vec<u8>;

    /// The worker script's `zeffHost.now`: the time by the device's clock, in microseconds
    /// since 1970-01-01 00:00:00 of its local wall clock, with no zone. A script that has no
    /// such function is one with no clock.
    #[wasm_bindgen(js_namespace = zeffHost, js_name = now, catch)]
    fn host_now() -> Result<f64, wasm_bindgen::JsValue>;
}

/// The device's clock, as the engine's file system asks it. A worker script that gives no
/// time, or one that is no number, leaves the engine with no clock: its runs are recorded
/// `undated`, and `today()` has nothing to read.
fn device_clock() -> Option<i64> {
    let micros = host_now().ok()?;
    micros.is_finite().then_some(micros as i64)
}

/// The way to the readers' file, as the engine's kernel asks it.
fn through_host(question: &[u8], file: &[u8]) -> zeff_columns::readers::Crossing {
    use zeff_columns::readers::Crossing;
    let mut said = host_readers(question, file);
    match said.pop() {
        Some(0) => Crossing::Answered(said),
        Some(1) => Crossing::Stopped,
        _ => Crossing::NoRoom,
    }
}

fn cancelled() -> bool {
    host_cancelled()
}

/// A project in the worker's memory.
#[wasm_bindgen]
pub struct Engine {
    host: crate::Host,
}

#[wasm_bindgen]
impl Engine {
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str) -> Engine {
        let host = crate::Host::new(name);
        // `today()` and `now()` read the device's clock, and so does the record of a run.
        host.read_clock_from(device_clock);
        Engine { host }
    }

    /// Say what build this is beyond its version (`Host::name_build`).
    pub fn name_build(&self, name: &str) {
        self.host.name_build(name);
    }

    /// Put a file into the project, by its path from the project's folder.
    pub fn add_file(&self, path: &str, bytes: &[u8]) {
        self.host.add_file(path, bytes);
    }

    /// Run a script. `device_bytes` is the memory the device reports, or 0 where it reports
    /// none. The events go to `zeffHost.event`; the outcome comes back as a line of JSON.
    pub fn run(&self, script: &str, text: &str, device_bytes: f64) -> String {
        let device = (device_bytes > 0.0).then_some(device_bytes as u64);
        self.host
            .run(script, text, device, cancelled, &|json| host_event(json))
    }
}

#[wasm_bindgen]
impl Engine {
    /// "Report a problem": the bug report of a script as it stands, as a line of JSON of type
    /// `report`, or of type `error` where there is nothing to report. `line` is the line of a
    /// statement whose result is believed wrong, or 0; with it come the name and the text of
    /// the reference it should agree with. Nothing is written and nothing is sent.
    pub fn report_bug(
        &self,
        script: &str,
        text: &str,
        line: u32,
        reference_name: Option<String>,
        reference_text: Option<String>,
        device_bytes: f64,
    ) -> String {
        let device = (device_bytes > 0.0).then_some(device_bytes as u64);
        let reference = match (&reference_name, &reference_text) {
            (Some(name), Some(text)) => Some((name.as_str(), text.as_str())),
            _ => None,
        };
        self.host.report_bug(
            script,
            text,
            (line > 0).then_some(line),
            reference,
            "WebAssembly, in a browser",
            device,
        )
    }
}

#[wasm_bindgen]
impl Engine {
    /// A frame of the last run as the bytes of an Arrow stream, or nothing where no binding of
    /// that name held a frame. The bytes arrive in a buffer of their own, which the worker
    /// script passes to the interface without a copy.
    pub fn frame(&self, name: &str) -> Option<Vec<u8>> {
        self.host.frame(name)
    }
}

/// The version of the engine in the worker.
#[wasm_bindgen]
impl Engine {
    /// A plot of the last run laid out at a size in points, as a line of JSON holding its SVG
    /// (`Host::plot_svg`); `theme` is left out for the plot's own, and `mode` (`light` or
    /// `dark`) for the form the plot or the theme named has of its own. With `view`, a JSON
    /// object, the plot is laid out under that view and the line holds the frame of the
    /// layout too (`Host::plot_view`).
    pub fn plot(
        &self,
        index: u32,
        width: f64,
        height: f64,
        theme: Option<String>,
        mode: Option<String>,
        view: Option<String>,
    ) -> String {
        match view {
            Some(view) => self.host.plot_view(
                index as usize,
                width,
                height,
                theme.as_deref(),
                mode.as_deref(),
                &view,
            ),
            None => self.host.plot_svg(
                index as usize,
                width,
                height,
                theme.as_deref(),
                mode.as_deref(),
            ),
        }
    }

    /// What a statement of the last run printed, made again at a width, as a line of JSON
    /// (`Host::print_at`).
    pub fn print_at(&self, statement: u32, width: u32) -> String {
        self.host.print_at(statement as usize, width as usize)
    }

    /// A plot of the last run as its scene, a line of JSON (`Host::plot_scene`), under a
    /// view where one is given (`Host::scene_view`).
    pub fn scene(&self, index: u32, view: Option<String>) -> String {
        match view {
            Some(view) => self.host.scene_view(index as usize, &view),
            None => self.host.plot_scene(index as usize),
        }
    }

    /// The last output of a script, without a run, as a line of JSON of type `last_run`
    /// (`Host::last_run`).
    pub fn last_run(&self, script: &str) -> String {
        self.host.last_run(script)
    }

    /// Whether each statement of `text`, the text of a script as it stands, still has its
    /// result in the last output, without a run, as a line of JSON of type `standing`
    /// (`Host::standing`). `device_bytes` is as [`Engine::run`] takes it, since the answer
    /// is given under the options of a run.
    pub fn standing(&self, script: &str, text: &str, device_bytes: f64) -> String {
        let device = (device_bytes > 0.0).then_some(device_bytes as u64);
        self.host.standing(script, text, device)
    }

    /// The files of a folder of the project, as a line of JSON of type `files`
    /// (`Host::files`).
    pub fn files(&self, folder: &str) -> String {
        self.host.files(folder)
    }

    /// A file of the project read back (`Host::file`).
    pub fn file(&self, path: &str) -> Option<Vec<u8>> {
        self.host.file(path)
    }
}

#[wasm_bindgen]
pub fn version() -> String {
    zeff_engine::VERSION.to_string()
}

/// The explained page of a diagnostic code, as a line of JSON of type `explained`, or of type
/// `error` for a code no page explains.
#[wasm_bindgen]
pub fn explain(code: &str) -> String {
    crate::explain(code)
}

/// Every code with an explained page, by family, as a line of JSON of type `codes`.
#[wasm_bindgen]
pub fn explained_codes() -> String {
    crate::explained_codes()
}

/// The help file of this build, as a line of JSON of type `help_file`: its name and how many
/// help pages the engine is still without.
#[wasm_bindgen]
pub fn help_file() -> String {
    crate::help_file()
}

/// Give the engine its help file: the line of `help_file`, or of type `error` for a file that
/// was refused.
#[wasm_bindgen]
pub fn supply_help(file: &[u8]) -> String {
    crate::supply_help(file)
}

/// The sample data file of this build, as a line of JSON of type `data_file`: its name and
/// whether the engine is still without its sample data.
#[wasm_bindgen]
pub fn data_file() -> String {
    crate::data_file()
}

/// Give the engine its sample data file: the line of `data_file`, or of type `error` for a
/// file that was refused.
#[wasm_bindgen]
pub fn supply_data(file: &[u8]) -> String {
    crate::supply_data(file)
}

/// The readers' file of this build, as a line of JSON of type `readers_file`: its name and
/// whether the engine is still without its readers.
#[wasm_bindgen]
pub fn readers_file() -> String {
    crate::readers_file()
}

/// Give the engine its readers' file: the line of `readers_file`, or of type `error` for a
/// file that was refused. The worker script starts the file it gave once it is taken, and
/// the engine asks it through `zeffHost.readers`.
#[wasm_bindgen]
pub fn supply_readers(file: &[u8]) -> String {
    crate::supply_readers(file, through_host)
}

/// Be without the readers' file again, where the worker script could not start it.
#[wasm_bindgen]
pub fn forget_readers() -> String {
    crate::forget_readers()
}

/// Whether a file of the project is one the readers' file reads, while the engine is still
/// without it.
#[wasm_bindgen]
pub fn readers_wanted(path: &str, bytes: &[u8]) -> bool {
    crate::readers_wanted(path, bytes)
}

/// The help page of a name, as a line of JSON of type `help`, or of type `error` when nothing
/// has the name.
#[wasm_bindgen]
pub fn help_page(name: &str) -> String {
    crate::help(name)
}

/// The index of methods, as a line of JSON of type `methods`.
#[wasm_bindgen]
pub fn methods() -> String {
    crate::methods()
}

/// One method of the index by its name or its file name, as a line of JSON of type `method`,
/// or of type `error` for a name no method has.
#[wasm_bindgen]
pub fn method(name: &str) -> String {
    crate::method(name)
}

/// The pages of the language, as a line of JSON of type `language`.
#[wasm_bindgen]
pub fn language() -> String {
    crate::language()
}

/// One page of the language by its name, its file name or a word it is found by, as a line of
/// JSON of type `language_page`, or of type `error` for a name no page has.
#[wasm_bindgen]
pub fn language_page(name: &str) -> String {
    crate::language_page(name)
}
