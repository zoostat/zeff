// The messages of the engine's worker (Engine and Project Specification, section 8.3,
// point 7). The interface and the worker speak in messages; this file is the worker's side,
// the same in a Web Worker of the browser and in a worker thread of Node, where it is tested.
//
// Messages in:
//   { type: "open", name, cancel, build? }
//                                       a project called `name`; `cancel` is a
//                                       SharedArrayBuffer of four bytes, the cancel flag;
//                                       `build` names the engine's build beyond its version,
//                                       as a hash of its file does: an engine built from
//                                       source then knows the results it kept before the
//                                       page was opened anew, and without it takes only
//                                       what it kept since it started
//   { type: "file", path, bytes }       a file of the project, as a Uint8Array; where it is a
//                                       file the readers' file reads and the engine is still
//                                       without it, it is answered with "readers_wanted"
//   { type: "run", script, text }       run the text of a script of the project; where the
//                                       run stops for want of the readers' file (Z0723), as
//                                       `save` to a Parquet file does before it has come,
//                                       "readers_wanted" follows the outcome, without a path
//                                       The run is recorded in the project, under
//                                       `.zeff/runs/`, with what each statement printed.
//                                       A `let` whose statement and inputs are as they were
//                                       in an earlier run is read from the result cache and
//                                       not computed: its statement says `cached: true`
//   { type: "standing", script, text }  whether each statement of `text`, the script as it
//                                       stands, still has its result in the last output,
//                                       without a run: its key, `stands`, `kept` (a run
//                                       would read it from the result cache), the statement
//                                       of the last output it was (`was`), and where it does
//                                       not stand, the `reasons`, each with its `what`:
//                                       not_run, statement, setting, meaning, function
//                                       (`name`), reads (`index`, `line`, `name`), file
//                                       (`path`), seed, project
//   { type: "last_run", script }        the last output of a script, without a run: the last
//                                       recorded run with each statement as the outcome of a
//                                       run tells it, the run it is from (`run`) and when it
//                                       began (`began`); a statement that a partial run left
//                                       out comes from the run before it. `run` is null and
//                                       `statements` empty where no run is recorded
//   { type: "files", folder }           the files of a folder of the project and of the
//                                       folders inside it, by their paths from the project's
//                                       folder. An interface that keeps a project between
//                                       visits asks for ".zeff", reads each file with
//                                       "written" and gives it back with "file" when the
//                                       project is next opened: the records of the runs,
//                                       their outputs and the caches. Two working files are
//                                       not listed, and not taken when given: the hashes and
//                                       the schemas, which are one engine's alone
//   { type: "written", path }           a file of the project, by its path from the project's
//                                       folder: what a script wrote with `save` or `export`,
//                                       or what the engine keeps under `.zeff/`
//   { type: "frame", name }             a frame of the last run, by the name of its binding
//   { type: "plot", index, width, height, theme?, mode?, view? }
//                                       a plot of the last run, by its number in the outcome's
//                                       list, laid out on a page of `width` by `height` points
//                                       without a new run; `theme` is journal, minimal, slide
//                                       or screen, and the plot's own when it is left out;
//                                       `mode` is light or dark, the form of the theme, which
//                                       screen alone has in dark: left out, it is the plot's
//                                       own, or the light form of a theme named here; `view`
//                                       is how a viewer looks at it, still without a run:
//                                       { x?: [lower, upper], y?: [lower, upper], fit?,
//                                       hidden?: [{ scale, place }] }, limits along the axes
//                                       in their own units (microseconds since 1970 on an
//                                       axis of dates), whether the axis without limits is
//                                       fitted to the marks in sight, and the keys of legends
//                                       switched off, each by its scale and its place from 1;
//                                       `{}` is the plot as it is
//   { type: "scene", index, view? }     the same plot as its scene, the engine's data of it,
//                                       under a view where one is given
//   { type: "print", statement, width } what a statement of the last run printed, made again
//                                       at `width` characters without a new run; `statement`
//                                       is its place from 1, as the outcome numbers it
//   { type: "report", script, text, line?, reference? }
//                                       "Report a problem": the bug report of a script as it
//                                       stands; for a result believed wrong, `line` is a line
//                                       of its statement and `reference` is { name, text }
//   { type: "explain", code }           the explained page of a diagnostic code such as Z0101,
//                                       or of the link a diagnostic carries; needs no project
//   { type: "codes" }                   every code with a page, by family; needs no project
//   { type: "help_file" }               the name of this build's help file and how many help
//                                       pages and other texts of Help the engine is still
//                                       without; needs no project
//   { type: "supply_help", bytes }      the help file, fetched by the interface after the
//                                       start; answered as "help_file", or with an error for
//                                       a file of another build
//   { type: "help", name }              the page `zeff help <name>` prints; needs no project
//   { type: "data_file" }               the name of this build's sample data file and whether
//                                       the engine is still without it; needs no project
//   { type: "supply_data", bytes }      the sample data file, fetched by the interface after
//                                       the start; answered as "data_file", or with an error
//                                       for a file of another build. Until it is given, a
//                                       script that reads a sample dataset stops with Z0721
//   { type: "readers_file" }            the name of this build's readers' file and whether
//                                       the engine is still without it; needs no project
//   { type: "supply_readers", bytes }   the readers' file, fetched by the interface the first
//                                       time a file of such a format is used; answered as
//                                       "readers_file", or with an error for a file of another
//                                       build, cut short or damaged. Until it is given, a
//                                       script that imports a Parquet file stops with Z0723
// Messages out:
//   { type: "ready", version }          once, when the engine is loaded
//   { type: "opened", name }
//   { type: "started" | "finished" | "pass" | "output", ... }   while a run goes
//   { type: "done", exit_code, stdout, stderr, statements, plots, frames }
//   { type: "last_run", script, script_hash, run, on, at, exit_code, asked, statements }
//   { type: "standing", script, checked, run, statements }
//   { type: "files", folder, files }
//                                       its outcome, with each statement of the script:
//                                       [{ index, line, end_line, ran, name, type, rows,
//                                       columns, length, n, stdout, stderr, reads, calls,
//                                       seeds, draws, reads_file, writes_file, drew, error }];
//                                       `error` is null, or for the statement that stopped the
//                                       run the diagnostic's record: { code, severity, message,
//                                       file, span, labels, help, trace, chain, mark, fixes },
//                                       where `chain` lists what the error came through, the
//                                       innermost first: { kind: "call", function, given:
//                                       [{ name, value }], file, line, column } and { kind:
//                                       "pass", pass, of, variable, value, file, line, column };
//                                       the plots its statements made: [{ index, name, line,
//                                       kind, theme, mode, themed }], where `mode` is there
//                                       only when it is "dark" and `themed` says whether the
//                                       script gives the plot a theme; and the frames its
//                                       bindings hold:
//                                       [{ name, rows, variables }]
//   { type: "plot", index, width, height, theme, mode, svg, frame }
//                                       the plot as an SVG at that size; `mode` is there only
//                                       when it is "dark", and `frame` only when a view was
//                                       given: { coord, panels: [{ panel, left, top, width,
//                                       height, across, up }], keys: [{ scales, place, left,
//                                       top, width, height, hidden }], limits: { x, y } },
//                                       places in points from the top left of the page;
//                                       `across` and `up` are the scales along a panel's width
//                                       and up its height, each { scale, kind, limits }, by
//                                       which a pointer is read as a value; `limits` are those
//                                       the view set, null for an axis left to the plot
//   { type: "scene", index, scene }     the plot's scene: scales, panels, layers and marks
//   { type: "printed", statement, width, stdout }               the statement's print at that
//                                       width, as `zeff run --width` prints it
//   { type: "frame", name, bytes }      the frame as an Arrow stream, in a Uint8Array whose
//                                       buffer is passed to the interface and not copied
//   { type: "written", path, bytes }    the file's bytes, in a Uint8Array whose buffer is
//                                       passed and not copied, or null where there is no
//                                       such file
//   { type: "report", name, kind, code, kept, of, reduced, files, text }
//                                       the report, for the interface to show: nothing is
//                                       written and nothing is sent
//   { type: "explained", page }         the page: { code, kind, title, meaning, causes,
//                                       example, fix, link, text, markdown }; while the help
//                                       file is still to come the engine has the title alone,
//                                       and `page.waiting` says so
//   { type: "codes", families }         [{ name, area, codes: [{ code, kind, title }] }]
//   { type: "help_file", name, waiting }
//                                       `name` carries the engine's version and the digest of
//                                       its pages; `waiting` is 0 once the file was given, and
//                                       always in a build that has its pages inside
//   { type: "help", format, name, kind, page, notes, text }
//                                       the page: `page` in its parts, by its `kind`
//                                       ("function", "functions", "dataset", "package",
//                                       "code", "method", "language_page", "notice" ...),
//                                       `notes` the lines beside it, and `text` as the
//                                       command line prints it; or what the engine has of it
//                                       while its help file is still to come, where
//                                       `page.waiting` says so. The members of each kind are
//                                       written in crates/zeff-engine/src/help/data.rs
//   { type: "data_file", name, waiting }
//                                       `name` carries the engine's version and the digest of
//                                       its sample data; `waiting` is false once the file was
//                                       given, and always in a build that has its data inside
//   { type: "readers_file", name, waiting }
//                                       `name` carries the engine's version and the digest of
//                                       its readers; `waiting` is false once the file was
//                                       given, and always in a build that has its readers
//                                       inside
//   { type: "readers_wanted", name, path }
//                                       the file of the project at `path` is read by the
//                                       readers' file, called `name`, which the engine has not
//                                       been given: the interface fetches it now, so that no
//                                       script waits for it
//   { type: "error", message }          a message the worker could not act on
//
// The readers' file is a WebAssembly file of its own, which this script starts once the engine
// has taken it. The engine asks it through `zeffHost.readers`, in the middle of a run, and is
// answered at once: both are in this worker. A reader that stops on what a file holds ends
// the instance of the readers and nothing else. A new one is started for the next file, and
// the engine is told, which reports a damaged file.
//
// A run is cancelled by the interface writing 1 into the flag: a worker that is computing
// reads no message, so the engine reads the flag before each step. The flag is the
// interface's: it clears it before it asks for a run, and the worker never writes it.

// Memory an instance of the readers may keep between two files. One that grew beyond it for a
// large file is not kept, since the memory of an instance never shrinks.
const READERS_KEEP_BYTES = 64 * 2 ** 20;

// How an asking of the readers ended, as the last byte of what the engine is given.
const ANSWERED = 0;
const STOPPED = 1;
const ENDED = 2;

export function serve(engine, port, deviceBytes) {
  let project = null;
  let flag = null;
  // The readers' file once the engine has taken it: its compiled module, and the instance in
  // use.
  let readers = null;
  // What the engine calls while it runs.
  globalThis.zeffHost = {
    event(json) {
      port.postMessage(JSON.parse(json));
    },
    cancelled() {
      return flag !== null && Atomics.load(flag, 0) === 1;
    },
    // The time of the device as its local wall clock has it, in microseconds since 1970:
    // what `today()` and `now()` read, and when a run and each of its statements is
    // recorded as having begun.
    now() {
      const now = new Date();
      return (now.getTime() - now.getTimezoneOffset() * 60000) * 1000;
    },
    // A question for the readers' file and the file to read. The answer comes back with one
    // byte after it that says how the asking ended.
    readers(question, file) {
      if (readers === null) return Uint8Array.of(ENDED);
      const asked = readers.instance.exports;
      try {
        const at = asked.zeff_readers_request(question.length, file.length);
        const room = new Uint8Array(asked.memory.buffer, at, question.length + file.length);
        room.set(question);
        room.set(file, question.length);
        const reply = asked.zeff_readers_answer();
        const length = new DataView(asked.memory.buffer).getUint32(reply, true);
        const said = new Uint8Array(length + 1);
        said.set(new Uint8Array(asked.memory.buffer, reply + 4, length));
        said[length] = ANSWERED;
        if (asked.memory.buffer.byteLength > READERS_KEEP_BYTES) {
          readers.instance = new WebAssembly.Instance(readers.module, {});
        }
        return said;
      } catch {
        // The instance has ended. Whether a reader stopped is still to be read from it.
        let stopped = false;
        try {
          stopped = asked.zeff_readers_stopped() === 1;
        } catch {
          stopped = false;
        }
        try {
          readers.instance = new WebAssembly.Instance(readers.module, {});
        } catch {
          readers = null;
          engine.forget_readers();
        }
        return Uint8Array.of(stopped ? STOPPED : ENDED);
      }
    },
  };
  port.onmessage = (message) => {
    const said = message.data ?? message;
    switch (said.type) {
      case "open":
        project = new engine.Engine(said.name);
        if (typeof said.build === "string") project.name_build(said.build);
        flag = said.cancel ? new Int32Array(said.cancel) : null;
        port.postMessage({ type: "opened", name: said.name });
        break;
      case "file":
        if (project === null) {
          port.postMessage({ type: "error", message: "a file was sent before a project was opened" });
          break;
        }
        project.add_file(said.path, said.bytes);
        if (engine.readers_wanted(String(said.path), said.bytes)) {
          const wanted = JSON.parse(engine.readers_file());
          port.postMessage({ type: "readers_wanted", name: wanted.name, path: said.path });
        }
        break;
      case "run":
        if (project === null) {
          port.postMessage({ type: "error", message: "a run was asked for before a project was opened" });
          break;
        }
      {
        const done = JSON.parse(project.run(said.script, said.text, deviceBytes ?? 0));
        port.postMessage(done);
        // A run that stopped for want of the readers' file: the interface is asked to fetch
        // it, as it is when a Parquet file is put into the project. No path is named, since
        // the run may have been writing one.
        if (done.statements?.some((statement) => statement.error?.code === "Z0723")) {
          const wanted = JSON.parse(engine.readers_file());
          if (wanted.waiting) {
            port.postMessage({ type: "readers_wanted", name: wanted.name, path: null });
          }
        }
        break;
      }
      case "standing":
        if (project === null) {
          port.postMessage({ type: "error", message: "whether results stand was asked before a project was opened" });
          break;
        }
        port.postMessage(
          JSON.parse(project.standing(String(said.script ?? ""), String(said.text ?? ""), deviceBytes ?? 0)),
        );
        break;
      case "last_run":
        if (project === null) {
          port.postMessage({ type: "error", message: "the last run was asked for before a project was opened" });
          break;
        }
        port.postMessage(JSON.parse(project.last_run(String(said.script ?? ""))));
        break;
      case "files":
        if (project === null) {
          port.postMessage({ type: "error", message: "the files were asked for before a project was opened" });
          break;
        }
        port.postMessage(JSON.parse(project.files(String(said.folder ?? ""))));
        break;
      case "written": {
        const bytes = project === null ? undefined : project.file(String(said.path));
        if (bytes === undefined) {
          port.postMessage({ type: "written", path: said.path, bytes: null });
          break;
        }
        port.postMessage({ type: "written", path: said.path, bytes }, [bytes.buffer]);
        break;
      }
      case "frame": {
        const bytes = project === null ? undefined : project.frame(said.name);
        if (bytes === undefined) {
          port.postMessage({ type: "error", message: `no frame called \`${String(said.name)}\` in the last run` });
          break;
        }
        // The buffer goes to the interface: named in the transfer list it is moved, and the
        // worker is left with nothing, which is how it is known not to have been copied.
        port.postMessage({ type: "frame", name: said.name, bytes }, [bytes.buffer]);
        if (bytes.byteLength !== 0) {
          port.postMessage({ type: "error", message: `the frame \`${said.name}\` was copied, not passed` });
        }
        break;
      }
      case "plot":
        if (project === null) {
          port.postMessage({ type: "error", message: "a plot was asked for before a project was opened" });
          break;
        }
        port.postMessage(
          JSON.parse(
            project.plot(
              said.index,
              said.width,
              said.height,
              said.theme,
              said.mode,
              said.view === undefined ? undefined : JSON.stringify(said.view),
            ),
          ),
        );
        break;
      case "print":
        if (project === null) {
          port.postMessage({ type: "error", message: "a print was asked for before a project was opened" });
          break;
        }
        port.postMessage(JSON.parse(project.print_at(said.statement, said.width)));
        break;
      case "scene":
        if (project === null) {
          port.postMessage({ type: "error", message: "a scene was asked for before a project was opened" });
          break;
        }
        port.postMessage(
          JSON.parse(project.scene(said.index, said.view === undefined ? undefined : JSON.stringify(said.view))),
        );
        break;
      case "report":
        if (project === null) {
          port.postMessage({ type: "error", message: "a report was asked for before a project was opened" });
          break;
        }
        port.postMessage(
          JSON.parse(
            project.report_bug(
              said.script,
              said.text,
              said.line ?? 0,
              said.reference?.name,
              said.reference?.text,
              deviceBytes ?? 0,
            ),
          ),
        );
        break;
      case "explain":
        port.postMessage(JSON.parse(engine.explain(String(said.code ?? ""))));
        break;
      case "codes":
        port.postMessage(JSON.parse(engine.explained_codes()));
        break;
      case "help_file":
        port.postMessage(JSON.parse(engine.help_file()));
        break;
      case "supply_help":
        port.postMessage(JSON.parse(engine.supply_help(new Uint8Array(said.bytes ?? []))));
        break;
      case "help":
        port.postMessage(JSON.parse(engine.help_page(String(said.name ?? ""))));
        break;
      case "data_file":
        port.postMessage(JSON.parse(engine.data_file()));
        break;
      case "supply_data":
        port.postMessage(JSON.parse(engine.supply_data(new Uint8Array(said.bytes ?? []))));
        break;
      case "readers_file":
        port.postMessage(JSON.parse(engine.readers_file()));
        break;
      case "supply_readers": {
        const bytes = new Uint8Array(said.bytes ?? []);
        // The engine checks the file first: it is this build's, and whole. Only then is it
        // started here.
        const taken = JSON.parse(engine.supply_readers(bytes));
        if (taken.type === "readers_file") {
          try {
            const module = new WebAssembly.Module(bytes);
            readers = { module, instance: new WebAssembly.Instance(module, {}) };
          } catch (problem) {
            readers = null;
            engine.forget_readers();
            port.postMessage({
              type: "error",
              message: `the readers' file could not be started: ${String(problem?.message ?? problem)}`,
            });
            break;
          }
        }
        port.postMessage(taken);
        break;
      }
      default:
        port.postMessage({ type: "error", message: `no such message: ${String(said.type)}` });
    }
  };
  port.postMessage({ type: "ready", version: engine.version() });
}
