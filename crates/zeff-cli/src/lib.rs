//! The command line (Engine and Project Specification, section 2, "Command line").
//!
//! What a script prints goes to standard output; messages go to standard error. The exit codes are
//! those of Language Reference section 3.8: 0 success, 1 a mistake in the project, the script or
//! the command, 2 an internal error, 4 an engine, edition or lock that does not match the
//! project. A mistake in how a command was typed is a 1 as well: the user's to fix, not Zeff's.

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;
use zeff_diagnostics::{Diagnostic, Severity, Source, Sources};
use zeff_engine::VERSION;
use zeff_engine::bibliography::Form;
use zeff_engine::create::{InitError, NewError, apply_init, create_project, plan_init};
use zeff_engine::fs::FileSystem;
use zeff_engine::project::{MANIFEST, OpenError, Project, exit_code, not_in_project};
use zeff_engine::run::{Outcome, RunOptions, run_script_with};
use zeff_engine::session::{Opened, SESSION_FILE, Session, is_incomplete, split_statements};

pub mod completions;

pub(crate) const USAGE: &str = "\
Zeff, a language for statistics

Usage: zeff [options] <command>

Commands:
  new <name>        create a project folder named <name> in the current folder
  init [name]       make the current folder a project, named after it unless a name is
                    given: list what is added, then add it, moving and changing nothing
  run [script]      run scripts/main.zeff, or the script named
  check [script]    check a script's names, arguments and types without running it
                    (scripts/main.zeff unless another is named)
  test              run the project's tests: every `assert` of its scripts and every example
                    of the functions in functions/
  fmt               write every script of the project in the one style of the language
                    (with --check: change nothing, and say which scripts would change)
  lsp               start the language server an editor talks to, on standard input and
                    output (the Language Server Protocol)
  repl [script]     open the console: statements typed are kept in .zeff/session.zeff
                    (outside a project, in the scratch project; :help lists its commands)
  eval \"<statement>\"
                    run one statement in the scratch project and print its value
  help <name>       print a function's help page, list a package's functions, or
                    explain a code such as Z0101; `help package <name>` lists a package
                    whose name is also a function's, and `help <name> of a frame` asks
                    for one of two functions of a name; `help methods` lists what Zeff
                    does by topic, and `help method <name>` opens one with its example;
                    `help language` lists the pages of the language itself, `help language
                    <name>` opens one, and `help let` or `help NA` the page of that word
  explain [code]    explain the code of an error or a warning, such as Z0402: its meaning,
                    its common causes, an example and the fix; without a code, list the
                    codes by family
  report-bug [script]
                    build a report of a failure of scripts/main.zeff, or of the script named,
                    for you to read before you attach it to an issue: the error, the failing
                    statement and the statements it depends on, and the names and types of
                    the variables. It holds no data, and nothing is sent anywhere
  engine <command>  the engines installed, which the launcher keeps: `list` them, `install`
                    one (a version, `0.9` for the newest 0.9.x, nothing for the newest, or
                    `--from <file>` for an archive on this machine), `remove` one, say and
                    set the `default`, which runs outside a project, or `use <version>`: run
                    the project on the engine it pins and on another, say what differs, and
                    with `--write` move the pin
  doctor            the launcher's report on this installation: the launcher and the engines,
                    the store, PATH and completions, the settings in effect and where each
                    comes from, the release host, the free disk space and the last selftest,
                    with what to do about each problem
  unlock            clear the project's lock when the program that took it has ended, or
                    when a synced folder brought it from another machine where the project
                    is no longer open
  version           print the version of Zeff
  audit             read the recorded runs of the project against the list of known wrong
                    results, and say which runs an issue affects and which version corrects it
  runs list [script]
                    list the recorded runs of the project, or of one script, the latest
                    first: how each ended, how many statements ran and how long it took
  runs show [run]   one recorded run in plain words, the latest unless one is named (`last`,
                    its name or the beginning of its name): the engine, the options, the
                    files read and written, the messages and each statement
  runs diff [run] [run]
                    say in sentences what differs between two runs: by default the latest
                    and the run of its script before it; one run named is compared with
                    the latest of its script
  cite [script]     the references of the project, or of one script, read from the latest run
                    of each: Zeff at its version, the works behind the functions and options
                    used, and the datasets; as a list, or as a BibTeX or a RIS file
  export replication
                    write the replication package of the project as one zip archive
                    (`replication.zip` unless --out names another): the project file, the
                    scripts and functions, the data the scripts read, the record of each
                    script's latest whole run, and a first page that says how to run it
  verify <package>  run a replication package again in a temporary folder, each script
                    from nothing and in the order its records give, compare every result,
                    output file and message with the author's records, and say `identical`
                    or what differs; the package is a zip archive or the folder one was
                    unpacked into
  selftest          run the conformance cases shipped with the engine against their published
                    results and say whether this installation is conformant
  completions <shell>
                    write the file by which bash, zsh, fish or powershell completes a zeff
                    command line: commands, options, function names and diagnostic codes
  help              show this text

Options:
  -p, --project <dir>     the project to act on (default: the nearest folder with zeff.toml)
  --format text|json      for `run`, `check`, `test`, `version`, `selftest`, `audit`, `runs`, `verify`, `explain`
                          and `help <name>`: text (the default), or JSON records for an editor
  --format text|bibtex|ris
                          for `cite`: a reference list (the default), or the text of a
                          BibTeX or a RIS file
  --color auto|always|never
                          colour in messages; `auto` means a terminal, and NO_COLOR is honoured
  --ascii                 rules and symbols in ASCII, for fonts without them
  --width <n>             the width frames and tables wrap at (default 118, at least 40)
  --memory <size>         the memory budget of the run, as in 2GB (default: `memory` in zeff.toml,
                          or none); a statement that would pass it is not started
  --frozen                nothing is downloaded: an engine the project pins and that is not
                          installed is not fetched (exit code 4)
  --offline               no request is made over the network: for an engine, as above
  -y, --install           install the engine the project pins when it is missing, without the
                          question a terminal is asked
  --yes                   the same as --install
  --deny-warnings         for `run`, `check` and `test`: a warning that no
                          `// zeff: allow(CODE) reason` pragma allows is an error (exit code 3)
  --fresh                 for `run`: take nothing that earlier runs kept: compute every
                          statement, and hash and parse every file again
  --replay                for `run`: `today()` and `now()` give the values the last
                          recorded run of the script read, call by call
  --clean-output          for `run`: first remove each file of `output/` that no script's
                          latest run wrote, and after a run that reaches its end, each file
                          it then left so
  --out <file>            for `export replication`: the file to write; for `cite` too, where
                          `.bib` or `.ris` at the end of its name says the form
  --data copy|checksums   for `export replication`: `checksums` (the default) leaves the
                          files of data roots out and keeps their sizes and hashes; `copy`
                          puts them in the package too
  --data <root>=<folder>  for `verify`: the folder of a data root on this machine, where the
                          package left the files of the root out
  --engine <version>      for `verify`: run the package again on this engine, whatever
                          version the package pins
  --messages full|codes   for `export replication`: `codes` writes the messages of a run
                          on data the package leaves out without their words, and its
                          loops without their values; `full` (the default) keeps them
  --check                 for `fmt`: write nothing; exit code 1 if a script would change
  --include-data          for `report-bug`: write the data files the kept statements read
                          beside the report, shrunk to the lines the failure needs
  --synthetic             for `report-bug`: the same, with the values replaced by made-up
                          ones wherever the failure persists with them
  --line <n>              for `report-bug`, where nothing failed: a line of the statement
                          whose result is wrong; needs --reference
  --reference <file>      for `report-bug`: a text file holding the result that statement
                          should give (what R or Stata prints, or a computation by hand)
  --stdio                 for `lsp`: talk on standard input and output, which it does anyway
  -q, --quiet             hide notes
  -v, --verbose           show timings and build details
";

/// The console's commands, for `:help`.
const CONSOLE_HELP: &str = "\
Type a statement to run it; it is kept in the session script and runs again with the next.
A line beginning with `.` adds a step to the statement before it. A bracket left open, or a
line ending with an operator, continues on the next line.

  :undo             drop the last statement
  :vars             list the session's bindings and their types
  :save <path>      write the session as a script (outside a project: create a project <name>)
  :load <path>      run a script's statements into the session
  :help <name>      a function's help page, a package's functions, or a code such as Z0101
  :help             this text
  :quit             leave the console (so does the end of the input)
";

/// Commands the specification names that this release does not have yet.
const LATER: [&str; 4] = ["selftest", "app", "self", "dataset"];

/// Options the specification names that this release does not have yet.
const LATER_OPTIONS: [&str; 6] = [
    "--install",
    "-y",
    "--yes",
    "--threads",
    "--no-external",
    "--refresh",
];

/// What the command line finds around it: the Zeff folder, the terminal and the input.
pub struct Environment<'a> {
    /// `ZEFF_HOME`, or `~/.zeff`; `None` when neither is known.
    pub zeff_home: Option<PathBuf>,
    /// `NO_COLOR` is set.
    pub no_color: bool,
    /// Standard error is a terminal: colour by default.
    pub stderr_is_terminal: bool,
    /// Standard input is a terminal: the console shows prompts.
    pub stdin_is_terminal: bool,
    /// Standard input, for the console.
    pub input: &'a mut dyn BufRead,
    /// `ZEFF_ENGINE_USE` is set: the launcher's `zeff engine use` is trying this engine on a
    /// project that pins another, and the pin is not checked.
    pub engine_use: bool,
    /// `ZEFF_LAUNCHER`: the version of the launcher that started this engine.
    pub launcher: Option<String>,
    /// The handle by which a run is cancelled from outside: an interrupt of `zeff run` cancels
    /// it, and the run stops before its next step (Z0705).
    pub cancel: zeff_engine::control::Control,
    /// The most memory the program has held at one moment, in bytes, where the program
    /// counts it: the `zeff` program does, and a run's record keeps the figure (open
    /// decision #229, point 2).
    pub peak_memory: Option<fn() -> u64>,
}

/// Whether the command these words give is one an interrupt cancels between its steps, and
/// does not end at once: `zeff run`.
pub fn interruptible(args: &[String]) -> bool {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    take_options(&words).is_ok_and(|(words, _)| words.first() == Some(&"run"))
}

/// `--format text | json` (Engine and Project Specification, section 2.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Text,
    Json,
}

/// The options of section 2.1 that this release has, as given.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Settings {
    format: Format,
    /// `--format bibtex` and `--format ris`, and `text` where it is written, of `zeff cite`:
    /// the form of the bibliography.
    bibliography: Option<Form>,
    project: Option<String>,
    /// `--color`: `Some(true)` always, `Some(false)` never, `None` auto.
    color: Option<bool>,
    ascii: bool,
    width: usize,
    quiet: bool,
    verbose: bool,
    /// `--deny-warnings`: a warning that no pragma allows is an error (exit code 3).
    deny_warnings: bool,
    /// `--fresh`, of `zeff run`: nothing earlier runs kept is taken, neither a result nor
    /// the hash, the columns or the copy of a file.
    fresh: bool,
    /// `--replay`, of `zeff run`: the clock's readings of the last recorded run are given
    /// again.
    replay: bool,
    /// `--clean-output`, of `zeff run`: the files of `output/` that no script's latest run
    /// wrote are removed (open decision #231, L9).
    clean_output: bool,
    /// `--check`, of `zeff fmt`: nothing is written.
    check: bool,
    /// `--stdio`, of `zeff lsp`: said by the editors that start a server so; it is the only
    /// way this server talks.
    stdio: bool,
    /// `--memory <size>`: the memory budget of the run, in bytes.
    memory: Option<u64>,
    /// `--include-data`, of `zeff report-bug`: the data files come with the report.
    include_data: bool,
    /// `--synthetic`, of `zeff report-bug`: they come with made-up values.
    synthetic: bool,
    /// `--line <n>`, of `zeff report-bug`: the statement whose result is believed wrong.
    line: Option<u32>,
    /// `--reference <file>`, of `zeff report-bug`: the result that statement should give.
    reference: Option<String>,
    /// `--out <file>`, of `zeff export replication`: the package to write.
    out: Option<String>,
    /// `--data <word>`, each time it is given. Of `zeff export replication`: whether the
    /// files of the data roots are in the package. Of `zeff verify`: `<root>=<folder>`, the
    /// folder of a data root on this machine.
    data: Vec<String>,
    /// `--engine <version>`, of `zeff verify`: the engine that runs the package again,
    /// whatever version the package pins.
    engine: Option<String>,
    /// `--messages <word>`, of `zeff export replication`, each time it is given: whether
    /// the records in the package keep the words of their messages.
    messages: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            format: Format::Text,
            bibliography: None,
            project: None,
            color: None,
            ascii: false,
            width: RunOptions::default().width,
            quiet: false,
            verbose: false,
            deny_warnings: false,
            fresh: false,
            clean_output: false,
            replay: false,
            check: false,
            stdio: false,
            memory: None,
            include_data: false,
            synthetic: false,
            line: None,
            reference: None,
            out: None,
            data: Vec::new(),
            engine: None,
            messages: Vec::new(),
        }
    }
}

/// The smallest `--width`: a frame's row numbers and a few columns need this much.
const MIN_WIDTH: usize = 40;

/// Take the options out of the words; what is left is the command and its arguments. The word
/// after `eval` is a statement and is never read as an option.
fn take_options<'a>(words: &[&'a str]) -> Result<(Vec<&'a str>, Settings), String> {
    let mut rest = Vec::with_capacity(words.len());
    let mut settings = Settings::default();
    let mut i = 0;
    let mut statement_next = false;
    while i < words.len() {
        let word = words[i];
        if statement_next || !word.starts_with('-') || word == "-" {
            rest.push(word);
            statement_next = word == "eval" && rest.len() == 1;
            i += 1;
            continue;
        }
        // `--name value` or `--name=value`.
        let (name, inline_value) = match word.split_once('=') {
            Some((name, value)) => (name, Some(value)),
            None => (word, None),
        };
        let mut value = |what: &str| -> Result<&'a str, String> {
            match inline_value {
                Some(value) => Ok(value),
                None => {
                    i += 1;
                    words
                        .get(i)
                        .copied()
                        .ok_or_else(|| format!("`{name}` needs a value: {what}"))
                }
            }
        };
        match name {
            "--format" => {
                settings.bibliography = None;
                settings.format = match value("`text` or `json`")? {
                    "text" => {
                        settings.bibliography = Some(Form::Text);
                        Format::Text
                    }
                    "json" => Format::Json,
                    // The two files of a bibliography, which `zeff cite` alone writes.
                    "bibtex" => {
                        settings.bibliography = Some(Form::Bibtex);
                        Format::Text
                    }
                    "ris" => {
                        settings.bibliography = Some(Form::Ris);
                        Format::Text
                    }
                    other => {
                        return Err(format!(
                            "`--format {other}` is not a format: write `--format text` or `--format json`, or for `zeff cite` `--format bibtex` or `--format ris`"
                        ));
                    }
                }
            }
            "-p" | "--project" => settings.project = Some(value("a folder")?.to_string()),
            "--color" | "--colour" => {
                settings.color = match value("`auto`, `always` or `never`")? {
                    "auto" => None,
                    "always" => Some(true),
                    "never" => Some(false),
                    other => {
                        return Err(format!(
                            "`--color {other}` is not a choice: write `--color auto`, `--color always` or `--color never`"
                        ));
                    }
                }
            }
            "--width" => {
                let text = value("a number of characters")?;
                settings.width = match text.parse::<usize>() {
                    Ok(n) if n >= MIN_WIDTH => n,
                    _ => {
                        return Err(format!(
                            "`--width {text}` is not a width: write a whole number of at least {MIN_WIDTH}"
                        ));
                    }
                }
            }
            "--ascii" => settings.ascii = true,
            // Nothing is downloaded and no request is made by this engine, which has no
            // package, dataset or source to fetch yet: the promise is kept as it stands. The
            // launcher is the one that fetches, and it reads these before the engine does.
            "--frozen" | "--offline" => {}
            "-q" | "--quiet" => settings.quiet = true,
            "-v" | "--verbose" => settings.verbose = true,
            "--deny-warnings" => settings.deny_warnings = true,
            "--fresh" => settings.fresh = true,
            "--replay" => settings.replay = true,
            "--clean-output" => settings.clean_output = true,
            "--check" => settings.check = true,
            "--stdio" => settings.stdio = true,
            "--memory" => {
                let written = value("a size")?;
                settings.memory = match zeff_engine::budget::parse_size(written) {
                    Some(bytes) => Some(bytes),
                    None => {
                        return Err(format!(
                            "`--memory {written}` is not a size: write a number and KB, MB or GB, as in `--memory 2GB`"
                        ));
                    }
                };
            }
            "--include-data" => settings.include_data = true,
            "--synthetic" => settings.synthetic = true,
            "--line" => {
                let written = value("a line of the script")?;
                settings.line = match written.parse::<u32>() {
                    Ok(line) if line >= 1 => Some(line),
                    _ => {
                        return Err(format!(
                            "`--line {written}` is not a line: write the number of a line of the script, counted from 1"
                        ));
                    }
                };
            }
            "--reference" => settings.reference = Some(value("a file")?.to_string()),
            "--out" => settings.out = Some(value("a file")?.to_string()),
            "--data" => settings.data.push(
                value("`copy` or `checksums`, or for `zeff verify` a data root and its folder")?
                    .to_string(),
            ),
            "--engine" => settings.engine = Some(value("a version of Zeff")?.to_string()),
            "--messages" => settings
                .messages
                .push(value("`full` or `codes`")?.to_string()),
            "--help" | "-h" | "--version" | "-V" => rest.push(word),
            later if LATER_OPTIONS.contains(&later) => {
                return Err(format!("`{later}` is not available in this release yet"));
            }
            unknown => return Err(format!("unknown option `{unknown}`")),
        }
        i += 1;
    }
    Ok((rest, settings))
}

/// `·`, `×`, `…`, `→` and `—` in ASCII (`--ascii`, Language Reference, section 3.8).
fn to_ascii(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '·' => out.push('|'),
            '×' => out.push('x'),
            '…' => out.push_str("..."),
            '→' => out.push_str("->"),
            '—' => out.push('-'),
            c => out.push(c),
        }
    }
    out
}

/// A writer that puts the output in ASCII when asked, whole characters at a time.
struct Filtered<'a> {
    inner: &'a mut dyn Write,
    ascii: bool,
    carry: Vec<u8>,
}

impl<'a> Filtered<'a> {
    fn new(inner: &'a mut dyn Write, ascii: bool) -> Self {
        Filtered {
            inner,
            ascii,
            carry: Vec::new(),
        }
    }
}

impl Write for Filtered<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if !self.ascii {
            return self.inner.write(buf);
        }
        self.carry.extend_from_slice(buf);
        let valid = match std::str::from_utf8(&self.carry) {
            Ok(_) => self.carry.len(),
            Err(e) => e.valid_up_to(),
        };
        let text = std::str::from_utf8(&self.carry[..valid]).unwrap_or_default();
        self.inner.write_all(to_ascii(text).as_bytes())?;
        self.carry.drain(..valid);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

impl Drop for Filtered<'_> {
    fn drop(&mut self) {
        if !self.carry.is_empty() {
            let _ = self.inner.write_all(&self.carry);
        }
        let _ = self.inner.flush();
    }
}

/// Messages as they are written: coloured when colour is on (the word before the first colon of
/// an `error`, `warning` or `note` line), and without notes under `--quiet`.
#[derive(Debug, Clone, Copy)]
struct Messages {
    color: bool,
    quiet: bool,
    /// The launcher is trying this engine on a project that pins another (`zeff engine use`):
    /// the pin is not this run's to check.
    any_pin: bool,
}

impl Messages {
    fn text(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        for line in text.split_inclusive('\n') {
            let is_note = line.starts_with("note:") || line.starts_with("note[");
            if self.quiet && is_note {
                continue;
            }
            if self.color {
                let paint = if line.starts_with("error") {
                    Some("1;31")
                } else if line.starts_with("warning") {
                    Some("1;33")
                } else if is_note {
                    Some("1;36")
                } else {
                    None
                };
                if let (Some(code), Some(colon)) = (paint, line.find(':')) {
                    out.push_str(&format!(
                        "\x1b[{code}m{}\x1b[0m{}",
                        &line[..colon],
                        &line[colon..]
                    ));
                    continue;
                }
            }
            out.push_str(line);
        }
        out
    }

    fn show(&self, err: &mut dyn Write, diagnostic: &Diagnostic, sources: &Sources) {
        if self.quiet && diagnostic.severity == Severity::Note {
            return;
        }
        let _ = err.write_all(self.text(&diagnostic.render(sources)).as_bytes());
    }
}

/// Everything a command needs besides its arguments.
struct Command<'a, 'b> {
    fs: &'a dyn FileSystem,
    cwd: PathBuf,
    env: &'a mut Environment<'b>,
    settings: Settings,
    messages: Messages,
}

impl Command<'_, '_> {
    fn run_options(&self) -> RunOptions {
        RunOptions {
            width: self.settings.width,
            deny_warnings: self.settings.deny_warnings,
            memory: self.settings.memory,
            ..RunOptions::default()
        }
    }
}

/// Run one command line. `args` are the words after `zeff`; `cwd` is the current folder.
/// Returns the exit code.
pub fn run(
    args: &[String],
    cwd: &Path,
    fs: &dyn FileSystem,
    env: &mut Environment<'_>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let (words, settings) = match take_options(&words) {
        Ok(taken) => taken,
        Err(message) => return usage_error(err, &message),
    };
    let mut out = Filtered::new(out, settings.ascii);
    let mut err = Filtered::new(err, settings.ascii);
    let color = settings
        .color
        .unwrap_or(env.stderr_is_terminal && !env.no_color);
    let messages = Messages {
        color,
        quiet: settings.quiet,
        any_pin: env.engine_use,
    };
    if settings.format == Format::Json
        && !matches!(
            words.first(),
            Some(
                &("check"
                    | "test"
                    | "version"
                    | "--version"
                    | "-V"
                    | "selftest"
                    | "explain"
                    | "audit"
                    | "runs"
                    | "verify"
                    | "help"
                    | "run")
            )
        )
    {
        return usage_error(
            &mut err,
            "`--format json` applies to `zeff run`, `zeff check`, `zeff test`, `zeff version`, `zeff selftest`, `zeff audit`, `zeff runs`, `zeff verify`, `zeff explain` and `zeff help` in this release",
        );
    }
    if let Some(form @ (Form::Bibtex | Form::Ris)) = settings.bibliography
        && words.first() != Some(&"cite")
    {
        return usage_error(
            &mut err,
            &format!("`--format {}` applies to `zeff cite`", form.word()),
        );
    }
    if settings.deny_warnings
        && !matches!(words.first(), Some(&("run" | "check" | "test" | "export")))
    {
        return usage_error(
            &mut err,
            "`--deny-warnings` applies to `zeff run`, `zeff check`, `zeff test` and `zeff export replication` in this release",
        );
    }
    if settings.check && words.first() != Some(&"fmt") {
        return usage_error(&mut err, "`--check` applies to `zeff fmt`");
    }
    if settings.fresh && words.first() != Some(&"run") {
        return usage_error(&mut err, "`--fresh` applies to `zeff run`");
    }
    if settings.clean_output && words.first() != Some(&"run") {
        return usage_error(&mut err, "`--clean-output` applies to `zeff run`");
    }
    if settings.replay && words.first() != Some(&"run") {
        return usage_error(&mut err, "`--replay` applies to `zeff run`");
    }
    if settings.stdio && words.first() != Some(&"lsp") {
        return usage_error(&mut err, "`--stdio` applies to `zeff lsp`");
    }
    if (settings.include_data
        || settings.synthetic
        || settings.line.is_some()
        || settings.reference.is_some())
        && words.first() != Some(&"report-bug")
    {
        return usage_error(
            &mut err,
            "`--include-data`, `--synthetic`, `--line` and `--reference` apply to `zeff report-bug`",
        );
    }
    if settings.out.is_some() && !matches!(words.first(), Some(&("export" | "cite"))) {
        return usage_error(
            &mut err,
            "`--out` applies to `zeff export replication` and `zeff cite`",
        );
    }
    if !settings.messages.is_empty() && words.first() != Some(&"export") {
        return usage_error(
            &mut err,
            "`--messages` applies to `zeff export replication`",
        );
    }
    if !settings.data.is_empty() && !matches!(words.first(), Some(&("export" | "verify"))) {
        return usage_error(
            &mut err,
            "`--data` applies to `zeff export replication` and `zeff verify`",
        );
    }
    if settings.engine.is_some() && words.first() != Some(&"verify") {
        return usage_error(&mut err, "`--engine` applies to `zeff verify`");
    }
    let cwd = match &settings.project {
        Some(dir) => {
            let dir = cwd.join(dir);
            if !fs.is_dir(&dir) {
                return usage_error(
                    &mut err,
                    &format!("`--project {}` is not a folder", dir.display()),
                );
            }
            dir
        }
        None => cwd.to_path_buf(),
    };
    let mut command = Command {
        fs,
        cwd,
        env,
        settings,
        messages,
    };
    match words.as_slice() {
        ["help"] if command.settings.format == Format::Json => usage_error(
            &mut err,
            "`zeff help --format json` gives the page of a name, as in `zeff help mean --format json`",
        ),
        [] | ["help" | "--help" | "-h"] => {
            let _ = out.write_all(USAGE.as_bytes());
            0
        }
        ["version" | "--version" | "-V"] => version(&command, &mut out),
        ["new", name] => new_project(fs, &command.cwd, name, command.messages, &mut out, &mut err),
        ["new", ..] => usage_error(
            &mut err,
            "`zeff new` takes one name, as in `zeff new schooling`",
        ),
        ["init"] => init_project(&command, None, &mut out, &mut err),
        ["init", name] => init_project(&command, Some(name), &mut out, &mut err),
        ["init", ..] => usage_error(
            &mut err,
            "`zeff init` takes at most one name, as in `zeff init schooling`",
        ),
        ["unlock"] => unlock_command(&command, &mut out, &mut err),
        ["unlock", ..] => usage_error(
            &mut err,
            "`zeff unlock` takes no arguments: it clears the lock of the project it is run in",
        ),
        ["version" | "--version" | "-V", ..] => {
            usage_error(&mut err, "`zeff version` takes no arguments")
        }
        ["runs", "list"] => runs_list_command(&command, None, &mut out, &mut err),
        ["runs", "list", script] => runs_list_command(&command, Some(script), &mut out, &mut err),
        ["runs", "list", ..] => usage_error(
            &mut err,
            "`zeff runs list` takes at most one script, as in `zeff runs list scripts/clean.zeff`",
        ),
        ["runs", "show"] => runs_show_command(&command, "last", &mut out, &mut err),
        ["runs", "show", run] => runs_show_command(&command, run, &mut out, &mut err),
        ["runs", "show", ..] => usage_error(
            &mut err,
            "`zeff runs show` takes at most one run, as in `zeff runs show last`",
        ),
        ["runs", "diff", asked @ ..] if asked.len() <= 2 => {
            runs_diff_command(&command, asked, &mut out, &mut err)
        }
        ["runs", "diff", ..] => usage_error(
            &mut err,
            "`zeff runs diff` compares two runs, as in `zeff runs diff <run> <run>`",
        ),
        ["runs", ..] => usage_error(
            &mut err,
            "`zeff runs` takes `list`, `show` or `diff`, as in `zeff runs list`",
        ),
        ["cite"] => cite_command(&command, None, &mut out, &mut err),
        ["cite", script] => cite_command(&command, Some(script), &mut out, &mut err),
        ["cite", ..] => usage_error(
            &mut err,
            "`zeff cite` takes at most one script, as in `zeff cite scripts/main.zeff`",
        ),
        ["export", "replication"] => export_command(&command, &mut out, &mut err),
        ["export", ..] => usage_error(
            &mut err,
            "`zeff export` takes `replication` and nothing after it, as in `zeff export replication`",
        ),
        ["verify", package] => verify_command(&command, package, &mut out, &mut err),
        ["verify", ..] => usage_error(
            &mut err,
            "`zeff verify` takes one replication package, as in `zeff verify replication.zip`, or the folder one was unpacked into",
        ),
        ["audit"] => audit_command(&command, &mut out, &mut err),
        ["audit", ..] => usage_error(&mut err, "`zeff audit` takes no arguments"),
        ["selftest"] => selftest_command(&command, &mut out),
        ["selftest", ..] => usage_error(&mut err, "`zeff selftest` takes no arguments"),
        ["help", name] => help_command(&command, name, &mut out, &mut err),
        // `zeff help package plot` lists a package whatever else has its name,
        // `zeff help histogram of a frame` asks for one of two functions of a name (open
        // decisions #215 and #216), and `zeff help method clustered standard errors` opens a
        // method of the index (#211) and `zeff help language missing values` a page of the
        // language, quoted or not: the words are given to the help as one.
        ["help", first, rest @ ..]
            if *first == "package"
                || *first == "method"
                || *first == "language"
                || rest.first() == Some(&"of") =>
        {
            let asked = std::iter::once(*first)
                .chain(rest.iter().copied())
                .collect::<Vec<_>>()
                .join(" ");
            help_command(&command, &asked, &mut out, &mut err)
        }
        ["report-bug"] => report_bug_command(&command, None, &mut out, &mut err),
        ["report-bug", script] => report_bug_command(&command, Some(script), &mut out, &mut err),
        ["report-bug", ..] => usage_error(
            &mut err,
            "`zeff report-bug` takes one script, or none for `scripts/main.zeff`",
        ),
        ["explain"] => explain_command(&command, None, &mut out, &mut err),
        ["explain", code] => explain_command(&command, Some(code), &mut out, &mut err),
        ["explain", ..] => usage_error(
            &mut err,
            "`zeff explain` takes one code, such as `zeff explain Z0402`, or none to list them",
        ),
        ["help", ..] => usage_error(
            &mut err,
            "`zeff help` takes one name, as in `zeff help mean` or `zeff help data`",
        ),
        ["check"] => check_command(&command, None, &mut out, &mut err),
        ["check", script] => check_command(&command, Some(script), &mut out, &mut err),
        ["check", ..] => usage_error(
            &mut err,
            "`zeff check` takes at most one script, as in `zeff check scripts/clean.zeff`",
        ),
        ["run"] => run_command(&command, None, &mut out, &mut err),
        ["run", script] => run_command(&command, Some(script), &mut out, &mut err),
        ["run", ..] => usage_error(
            &mut err,
            "`zeff run` takes at most one script, as in `zeff run scripts/clean.zeff`",
        ),
        ["eval", statement] => eval_command(&command, statement, &mut out, &mut err),
        ["eval"] => usage_error(
            &mut err,
            "`zeff eval` takes one statement in quotes, as in `zeff eval \"2 + 2\"`",
        ),
        ["eval", ..] => usage_error(
            &mut err,
            "`zeff eval` takes one statement: put it in quotes, as in `zeff eval \"2 + 2\"`",
        ),
        ["repl"] => repl_command(&mut command, None, &mut out, &mut err),
        ["repl", script] => repl_command(&mut command, Some(script), &mut out, &mut err),
        ["repl", ..] => usage_error(
            &mut err,
            "`zeff repl` takes at most one script to load, as in `zeff repl scripts/clean.zeff`",
        ),
        ["fmt"] => fmt_command(&command, &mut err),
        ["fmt", ..] => usage_error(
            &mut err,
            "`zeff fmt` takes no script: it formats every script of the project",
        ),
        // The language server (section 12): the editor's messages come on standard input
        // and the answers go to standard output, until the editor says `exit`.
        ["lsp"] => zeff_lsp::serve(fs, &mut *command.env.input, &mut out),
        ["lsp", ..] => usage_error(
            &mut err,
            "`zeff lsp` takes no arguments: an editor starts it and talks to it",
        ),
        // The completion file of a shell, on standard output.
        ["completions", shell] => match completions::file(shell) {
            Some(text) => {
                let _ = out.write_all(text.as_bytes());
                0
            }
            None => usage_error(
                &mut err,
                &format!(
                    "`{shell}` is no shell `zeff completions` writes for: bash, zsh, fish or powershell"
                ),
            ),
        },
        ["completions", ..] => usage_error(
            &mut err,
            "`zeff completions` takes one shell: bash, zsh, fish or powershell",
        ),
        ["test"] => test_command(&command, &mut out, &mut err),
        ["test", ..] => usage_error(
            &mut err,
            "`zeff test` takes no script: it runs every test of the project",
        ),
        [word @ ("engine" | "doctor"), ..] => usage_error(
            &mut err,
            &format!(
                "`zeff {word}` is answered by the launcher, and this is an engine run on its own. Run the `zeff` that was installed with it"
            ),
        ),
        [word, ..] if LATER.contains(word) => usage_error(
            &mut err,
            &format!("`zeff {word}` is not available in this release yet"),
        ),
        [word, ..] => usage_error(&mut err, &format!("unknown command `{word}`")),
    }
}

fn usage_error(err: &mut dyn Write, message: &str) -> i32 {
    let _ = writeln!(
        err,
        "error: {message}\n\nrun `zeff help` to see the commands"
    );
    1
}

/// What this build is, as a run record says it.
fn this_build(command: &Command<'_, '_>) -> zeff_engine::run_record::Build {
    zeff_engine::run_record::Build {
        version: VERSION.to_string(),
        build: build_kind().to_string(),
        target: Some(target_name()),
        commit: Some(env!("ZEFF_BUILD_COMMIT").to_string()),
        toolchain: Some(env!("ZEFF_BUILD_TOOLCHAIN").to_string()),
        launcher: command.env.launcher.clone(),
    }
}

/// `zeff verify <package>` (Engine and Project Specification, section 2.1; open decision
/// #229, points 1 and 3; release 0.11.0, step 34): the package is unpacked into a temporary
/// folder, its scripts run again from nothing, and each new run compared with its author's
/// record. The verdict is the first line. Exit code 0 for *identical*, 1 for *differs* and
/// for what cannot be verified at all, 5 for *identical, external steps not verified* and
/// 6 for *partly verified, data not available*.
fn verify_command(
    command: &Command<'_, '_>,
    package: &str,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    use zeff_engine::verify::{self, Asked};
    let fs = command.fs;
    let any_engine = match &command.settings.engine {
        None => false,
        Some(version) if version == VERSION => true,
        Some(version) => {
            let _ = writeln!(
                err,
                "error: `--engine {version}` names another engine than this one, which is Zeff {VERSION} and runs a package again on itself alone, as `--engine {VERSION}` asks"
            );
            return 1;
        }
    };
    let mut data: Vec<(String, PathBuf)> = Vec::new();
    for word in &command.settings.data {
        let Some((root, folder)) = word
            .split_once('=')
            .filter(|(root, folder)| !root.is_empty() && !folder.is_empty())
        else {
            return usage_error(
                err,
                &format!(
                    "`--data {word}` does not name a data root and its folder: for `zeff verify` write `--data <root>=<folder>`"
                ),
            );
        };
        let path = command.cwd.join(folder);
        if !fs.is_dir(&path) {
            let _ = writeln!(
                err,
                "error: `--data {word}` names `{folder}` for the data root `{root}`, and it is not a folder"
            );
            return 1;
        }
        if data.iter().any(|(name, _)| name == root) {
            return usage_error(
                err,
                &format!("`zeff verify` takes one folder for the data root `{root}`"),
            );
        }
        data.push((root.to_string(), path));
    }
    // The folder of the new runs: one of this command's own, removed when it ends. Its path
    // is used as the system gives it: the engine resolves links where it compares paths, and
    // a resolved path on Windows is of a form in which `/` no longer parts folders.
    let work = std::env::temp_dir().join(format!(
        "zeff-verify-{}-{}",
        std::process::id(),
        fs.now().unwrap_or(0)
    ));
    if fs.is_dir(&work) || verify::make_folders(fs, &work).is_err() {
        let _ = writeln!(
            err,
            "error: the temporary folder `{}` could not be made: the package was not run",
            work.display()
        );
        return 1;
    }
    let verified = verify::verify(
        fs,
        &Asked {
            source: &command.cwd.join(package),
            shown: package,
            work: &work,
            data: &data,
            any_engine,
            build: this_build(command),
        },
    );
    let _ = fs.remove_dir_all(&work);
    match verified {
        Err(reasons) => {
            for reason in reasons {
                let _ = writeln!(err, "error: {reason}");
            }
            1
        }
        Ok(report) => {
            let said = match command.settings.format {
                Format::Json => verify::json(&report, package) + "\n",
                Format::Text if command.settings.quiet => {
                    format!("{}\n", report.verdict.words())
                }
                Format::Text => verify::text(&report, package),
            };
            let _ = out.write_all(said.as_bytes());
            report.verdict.exit_code()
        }
    }
}

/// The machine this engine was built for, named as the archives of an engine name it.
fn target_name() -> String {
    // The system's name is the archive's word for it already: linux, macos, windows.
    let os = std::env::consts::OS;
    let arch = match std::env::consts::ARCH {
        "aarch64" => "arm64",
        "x86_64" => "x86-64",
        other => other,
    };
    format!("{os}-{arch}")
}

/// Whether the release workflow built this engine: `official build`, or `source build` for
/// every other (section 2.1, "Trust").
fn build_kind() -> &'static str {
    match option_env!("ZEFF_OFFICIAL_BUILD") {
        Some("1") => "official",
        _ => "source",
    }
}

/// What this build is, for the keys of the result cache (Engine and Project Specification,
/// section 8.3, point 4), which hold a result for one engine alone: the kind of build, the
/// target and the commit. A build from source adds the size and the time of its own program
/// file, since its code changes while its version and commit stand; where it cannot read
/// them it is `None`, and the run keeps and takes no result.
fn build_identity() -> Option<String> {
    let build = format!(
        "{} {} {}",
        build_kind(),
        target_name(),
        env!("ZEFF_BUILD_COMMIT")
    );
    if build_kind() == "official" {
        return Some(build);
    }
    let program = std::fs::metadata(std::env::current_exe().ok()?).ok()?;
    let written = program
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    Some(format!("{build} {} {}", program.len(), written.as_nanos()))
}

/// A statement that took less than this, in microseconds, is not kept in the result cache:
/// it is computed again sooner than its entry is read.
const KEPT_FROM_US: i64 = 10_000;

/// `zeff version`: the version; with `--verbose`, what the build says of itself, one fact to a
/// line: the launcher that started it, the target, the commit, the toolchain, and whether it
/// is an official build or a source build. `--format json` gives all of it as one record.
fn version(command: &Command<'_, '_>, out: &mut dyn Write) -> i32 {
    let commit = env!("ZEFF_BUILD_COMMIT");
    let toolchain = env!("ZEFF_BUILD_TOOLCHAIN");
    let launcher = command.env.launcher.as_deref();
    match command.settings.format {
        Format::Json => {
            use zeff_diagnostics::json_string;
            let _ = writeln!(
                out,
                "{{\"version\": {}, \"launcher\": {}, \"target\": {}, \"commit\": {}, \"toolchain\": {}, \"build\": {}}}",
                json_string(VERSION),
                launcher.map_or("null".to_string(), json_string),
                json_string(&target_name()),
                json_string(commit),
                json_string(toolchain),
                json_string(build_kind())
            );
        }
        Format::Text => {
            let _ = writeln!(out, "zeff {VERSION}");
            if command.settings.verbose {
                let _ = writeln!(
                    out,
                    "launcher: {}\ntarget: {}\ncommit: {commit}\ntoolchain: {toolchain}\nbuild: {} build",
                    launcher.unwrap_or("none, this engine was run on its own"),
                    target_name(),
                    build_kind()
                );
                // How to cite it, as `cite()` prints it in a script (open decision #135).
                let _ = writeln!(out, "how to cite: {}", zeff_engine::how_to_cite());
            }
        }
    }
    0
}

/// `zeff audit` (Language Reference, section 11.1): the runs `zeff run` recorded in the
/// project, read against the wrong results this engine knows of. Exit code 0 when no recorded
/// run is affected, 1 when one is.
fn audit_command(command: &Command<'_, '_>, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let project = match open_project(command.fs, &command.cwd, command.messages, err) {
        Ok(project) => project,
        Err(code) => return code,
    };
    let records: Vec<zeff_engine::runs::RunRecord> =
        zeff_engine::runs::kept(command.fs, &project.root)
            .into_iter()
            .map(|(_, record)| record)
            .collect();
    let issues = zeff_engine::known_issues::shipped();
    let report = zeff_engine::audit::audit(&records, &issues, &project.manifest.zeff);
    match command.settings.format {
        Format::Json => {
            let _ = writeln!(out, "{}", report.json(VERSION));
        }
        Format::Text => {
            // The year is left out of a day of this year, as it is when a day is spoken.
            let this_year = command
                .fs
                .now()
                .map(|micros| zeff_engine::runs::day_and_time(micros).0[..4].to_string());
            let _ = write!(out, "{}", report.text(VERSION, this_year.as_deref()));
        }
    }
    i32::from(!report.affected.is_empty())
}

/// `zeff export replication [--out <file.zip>] [--data copy | checksums] [--messages full |
/// codes]` (Engine and Project Specification, section 2.1; open decisions #229, points 2 and
/// 5, #231, L4 and L8, and #427; release 0.11.0, steps 33 and 33b): the replication package of
/// the project, as one zip archive. It is made from the record of the latest whole run of
/// each script, and is refused, with what to do, where the project no longer agrees with
/// those records. Where the package leaves data out and its records keep words that can
/// quote that data, each is named (W0711). Exit code 0 when the package is written, 1 when
/// it is not, and 3 when `--deny-warnings` refused it for those words alone.
fn export_command(command: &Command<'_, '_>, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    use zeff_engine::replication::{self, Data};
    let fs = command.fs;
    let project = match open_project(fs, &command.cwd, command.messages, err) {
        Ok(project) => project,
        Err(code) => return code,
    };
    let data = match command.settings.data.as_slice() {
        [] => Data::Checksums,
        [word] => match Data::read(word) {
            Some(data) => data,
            None => {
                return usage_error(
                    err,
                    &format!(
                        "`--data {word}` is not a choice: write `--data checksums`, which leaves the files of data roots out, or `--data copy`"
                    ),
                );
            }
        },
        _ => return usage_error(err, "`zeff export replication` takes `--data` once"),
    };
    let messages = match command.settings.messages.as_slice() {
        [] => replication::Messages::Full,
        [word] => match replication::Messages::read(word) {
            Some(messages) => messages,
            None => {
                return usage_error(
                    err,
                    &format!(
                        "`--messages {word}` is not a choice: write `--messages codes`, which leaves the words of the messages out, or `--messages full`"
                    ),
                );
            }
        },
        _ => return usage_error(err, "`zeff export replication` takes `--messages` once"),
    };
    // The package is written where the command was given, or in the project folder.
    let (path, shown) = match &command.settings.out {
        Some(written) => (command.cwd.join(written), written.clone()),
        None => {
            let path = project.root.join(replication::DEFAULT_OUT);
            let shown = if command.cwd == project.root {
                replication::DEFAULT_OUT.to_string()
            } else {
                path.display().to_string()
            };
            (path, shown)
        }
    };
    if fs.is_dir(&path) {
        let _ = writeln!(
            err,
            "error: `{shown}` is a folder: name the file to write, as in `--out {shown}/replication.zip`"
        );
        return 1;
    }
    if !path.parent().is_some_and(|folder| fs.is_dir(folder)) {
        let _ = writeln!(
            err,
            "error: the folder of `{shown}` is not there: make it first, or name a file in a folder that is"
        );
        return 1;
    }
    let package = match replication::package(fs, &project, data, messages) {
        Ok(package) => package,
        Err(reasons) => {
            for reason in reasons {
                let _ = writeln!(err, "error: {reason}");
            }
            return 1;
        }
    };
    // The words that can quote data the package leaves out are named before anything is
    // written, `--quiet` or not, and `--deny-warnings` then writes nothing.
    let mut quoting = replication::warnings(&package);
    let refused = command.settings.deny_warnings && !quoting.is_empty();
    if refused {
        for warning in &mut quoting {
            warning.severity = Severity::Error;
        }
        if let Some(last) = quoting.last_mut() {
            last.help.push(
                "`--deny-warnings` makes every warning an error, and the package was not written"
                    .to_string(),
            );
        }
    }
    for (at, warning) in quoting.iter().enumerate() {
        if at > 0 {
            let _ = writeln!(err);
        }
        command.messages.show(err, warning, &Sources::new());
    }
    if refused {
        return 3;
    }
    if !quoting.is_empty() {
        let _ = writeln!(err);
    }
    let written = match replication::write(fs, &package, &path) {
        Ok(written) => written,
        Err(reason) => {
            let _ = writeln!(err, "error: {reason}");
            return 1;
        }
    };
    if !command.settings.quiet {
        for note in &package.notes {
            let _ = writeln!(err, "note: {note}");
        }
        if path.starts_with(project.root.join(zeff_engine::outputs::FOLDER)) {
            let _ = writeln!(
                err,
                "note: `output/` is where the scripts write, and no script wrote the package: `zeff check` will name it there (W0709), and `zeff run --clean-output` removes it"
            );
        }
    }
    let _ = writeln!(
        out,
        "wrote {shown}: {} files, {}",
        written.files,
        size_text(usize::try_from(written.bytes).unwrap_or(usize::MAX))
    );
    let scripts: Vec<&str> = package
        .scripts
        .iter()
        .map(|kept| kept.script.as_str())
        .collect();
    let _ = writeln!(out, "  scripts  {}", scripts.join(", then "));
    let inside = package
        .inputs
        .iter()
        .filter(|input| input.entry.is_some())
        .count();
    let outside = package.inputs.len() - inside;
    let files = |n: usize| {
        if n == 1 {
            "1 file".to_string()
        } else {
            format!("{n} files")
        }
    };
    let data_line = match (inside, outside) {
        (0, 0) => "the scripts read no file".to_string(),
        (inside, 0) => format!("{} in the package", files(inside)),
        (inside, outside) => format!(
            "{} in the package, {} of a data root left out with {} (`--data copy` puts {} in)",
            files(inside),
            files(outside),
            if outside == 1 {
                "its hash"
            } else {
                "their hashes"
            },
            if outside == 1 { "it" } else { "them" },
        ),
    };
    let _ = writeln!(out, "  data     {data_line}");
    let _ = writeln!(
        out,
        "Its first page is {}. Check the package with `zeff verify {shown}`.",
        replication::FIRST_PAGE
    );
    0
}

/// `zeff cite [script]` (Engine and Project Specification, section 2.1; open decision #135;
/// release 0.11.0, step 35): the bibliography of the project, or of one script, read from
/// the latest whole run of each script; printed, or written to the file `--out` names. Exit
/// code 1 where no run is recorded or the file cannot be written.
fn cite_command(
    command: &Command<'_, '_>,
    script: Option<&str>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    // The form: the one asked for, else the one the file's extension names.
    let named = command.settings.out.as_deref().and_then(Form::of_file);
    let form = match (command.settings.bibliography, named) {
        (Some(asked), Some(named)) if asked != named => {
            return usage_error(
                err,
                &format!(
                    "`--format {}` and the name of the file `{}` ask for two forms: leave one out",
                    asked.word(),
                    command.settings.out.as_deref().unwrap_or_default()
                ),
            );
        }
        (asked, named) => asked.or(named).unwrap_or(Form::Text),
    };
    let project = match open_project(command.fs, &command.cwd, command.messages, err) {
        Ok(project) => project,
        Err(code) => return code,
    };
    let registry = match zeff_engine::registry::registry() {
        Ok(registry) => registry,
        Err(_) => {
            let _ = writeln!(err, "error: the engine's own functions could not be read");
            return 2;
        }
    };
    let script = script.map(|script| script.trim_start_matches("./").to_string());
    let found = match zeff_engine::bibliography::bibliography(
        command.fs,
        &project,
        registry,
        script.as_deref(),
    ) {
        Ok(found) => found,
        Err(reason) => {
            let _ = writeln!(err, "error: {reason}");
            return 1;
        }
    };
    if !command.settings.quiet {
        for note in &found.notes {
            let _ = writeln!(err, "note: {note}");
        }
    }
    let text = found.text(form);
    let Some(file) = &command.settings.out else {
        let _ = out.write_all(text.as_bytes());
        return 0;
    };
    let path = command.cwd.join(file);
    if command.fs.is_dir(&path) {
        let _ = writeln!(
            err,
            "error: `{file}` is a folder: name the file to write, as in `--out {file}/references.bib`"
        );
        return 1;
    }
    if let Err(error) = command.fs.write(&path, text.as_bytes()) {
        let _ = writeln!(err, "error: `{file}` could not be written: {error}");
        return 1;
    }
    let _ = writeln!(out, "wrote {file}: {}", found.works());
    0
}

/// `zeff runs list [script]` (Engine and Project Specification, section 2.1; release 0.11.0,
/// step 32): the runs recorded in the project, or of one script, the latest first.
fn runs_list_command(
    command: &Command<'_, '_>,
    script: Option<&str>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let project = match open_project(command.fs, &command.cwd, command.messages, err) {
        Ok(project) => project,
        Err(code) => return code,
    };
    // A script is named as `zeff run` names it, from the project's folder.
    let script = script.map(|script| script.trim_start_matches("./").to_string());
    let runs = zeff_engine::runs_read::all(command.fs, &project.root);
    let _ = match command.settings.format {
        Format::Json => writeln!(
            out,
            "{}",
            zeff_engine::runs_read::list_json(&runs, script.as_deref())
        ),
        Format::Text => write!(
            out,
            "{}",
            zeff_engine::runs_read::list_text(&runs, script.as_deref())
        ),
    };
    0
}

/// `zeff runs diff [run] [run]` (Engine and Project Specification, section 2.1; open decision
/// #229, point 3; release 0.11.0, step 32a): what differs between two runs, in sentences.
fn runs_diff_command(
    command: &Command<'_, '_>,
    asked: &[&str],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let project = match open_project(command.fs, &command.cwd, command.messages, err) {
        Ok(project) => project,
        Err(code) => return code,
    };
    let runs = zeff_engine::runs_read::all(command.fs, &project.root);
    let (first, second) = match zeff_engine::runs_diff::pair(&runs, asked) {
        Ok(pair) => pair,
        Err(message) => {
            let _ = writeln!(err, "error: {message}");
            return 1;
        }
    };
    let _ = match command.settings.format {
        Format::Json => writeln!(out, "{}", zeff_engine::runs_diff::diff_json(first, second)),
        Format::Text => write!(out, "{}", zeff_engine::runs_diff::diff_text(first, second)),
    };
    0
}

/// `zeff runs show [run]`: one recorded run, the latest unless another is named.
fn runs_show_command(
    command: &Command<'_, '_>,
    asked: &str,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let project = match open_project(command.fs, &command.cwd, command.messages, err) {
        Ok(project) => project,
        Err(code) => return code,
    };
    let runs = zeff_engine::runs_read::all(command.fs, &project.root);
    let run = match zeff_engine::runs_read::find(&runs, asked) {
        Ok(run) => run,
        Err(message) => {
            let _ = writeln!(err, "error: {message}");
            return 1;
        }
    };
    let _ = match command.settings.format {
        Format::Json => writeln!(out, "{}", zeff_engine::runs_read::show_json(run)),
        Format::Text => {
            // The year is left out of a day of this year, as it is when a day is spoken.
            let this_year = command
                .fs
                .now()
                .map(|micros| zeff_engine::runs::day_and_time(micros).0[..4].to_string());
            write!(
                out,
                "{}",
                zeff_engine::runs_read::show_text(run, this_year.as_deref())
            )
        }
    };
    0
}

/// `zeff selftest`: the conformance cases of this build against the published report (Engine and
/// Project Specification, section 2.1; section 8.3, point 3, "Proof"). Exit code 0 when every
/// case matches, 1 otherwise, with the differing cases named.
fn selftest_command(command: &Command<'_, '_>, out: &mut dyn Write) -> i32 {
    let cases = zeff_conformance::selftest();
    let total = cases.len();
    let differing: Vec<&zeff_conformance::SelftestCase> =
        cases.iter().filter(|c| !c.matches()).collect();
    let target = match std::env::consts::ARCH {
        "x86_64" => "x86-64",
        "aarch64" => "ARM64",
        "wasm32" => "WebAssembly",
        other => other,
    };
    match command.settings.format {
        Format::Json => {
            for case in &cases {
                let published = match case.published {
                    Some(d) => format!("\"{d:016x}\""),
                    None => "null".to_string(),
                };
                let _ = writeln!(
                    out,
                    "{{\"case\": {}, \"published\": {published}, \"actual\": \"{:016x}\", \"match\": {}}}",
                    zeff_diagnostics::json_string(&case.name),
                    case.actual,
                    case.matches()
                );
            }
        }
        Format::Text => {
            if differing.is_empty() {
                let _ = writeln!(
                    out,
                    "conformant: {total} of {total} cases match the published results of Zeff {VERSION} on this machine ({target})"
                );
            } else {
                let _ = writeln!(
                    out,
                    "not conformant: {} of {total} cases differ from the published results of Zeff {VERSION} on this machine ({target})",
                    differing.len()
                );
                for case in &differing {
                    let published = case
                        .published
                        .map_or("not in the published report".to_string(), |d| {
                            format!("published {d:016x}")
                        });
                    let _ = writeln!(
                        out,
                        "  {}: {published}, this build {:016x}",
                        case.name, case.actual
                    );
                }
                let _ = writeln!(
                    out,
                    "  this installation does not reproduce the published results. Please report it with `zeff version --verbose`"
                );
            }
        }
    }
    // Kept for `zeff doctor`, which says when this engine was last proved on this machine:
    // one small file in the store for each engine version. A store that cannot be written is
    // no reason for the proof to fail.
    if let Some(home) = &command.env.zeff_home {
        let folder = home.join("selftest");
        let record = format!(
            "# the last `zeff selftest` of this engine on this machine\nversion = \"{VERSION}\"\nconformant = {}\ncases = {total}\ndiffering = {}\non = \"{}\"\n",
            differing.is_empty(),
            differing.len(),
            chrono::Local::now().format("%Y-%m-%d")
        );
        let _ = std::fs::create_dir_all(&folder)
            .and_then(|()| std::fs::write(folder.join(format!("{VERSION}.toml")), record));
    }
    i32::from(!differing.is_empty())
}

fn new_project(
    fs: &dyn FileSystem,
    cwd: &Path,
    name: &str,
    messages: Messages,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    match create_project(fs, cwd, name) {
        Ok(root) => {
            let _ = writeln!(out, "created the project `{name}` in {}", root.display());
            let _ = writeln!(
                out,
                "  put your data in {name}/data/ and your analysis in {name}/scripts/main.zeff"
            );
            0
        }
        Err(NewError::BadName { name, advice }) => {
            let _ = writeln!(
                err,
                "error: `{name}` is not a good project name\n  help: {advice}"
            );
            1
        }
        Err(NewError::Exists(path)) => {
            let _ = writeln!(
                err,
                "error: {} already exists. `zeff new` does not change an existing folder\n  help: to make that folder a project, run `zeff init` inside it",
                path.display()
            );
            1
        }
        Err(NewError::InsideProject(outer)) => {
            messages.show(err, &inside_project(name, &outer), &Sources::new());
            1
        }
        Err(NewError::Io(message)) => {
            let _ = writeln!(err, "error: could not create the project: {message}");
            1
        }
    }
}

/// Z0707 for a project that would lie inside another (open decision #231, L17).
fn inside_project(name: &str, outer: &Path) -> Diagnostic {
    let folder = outer.parent().unwrap_or(outer);
    Diagnostic::error(
        "Z0707",
        format!(
            "cannot make the project `{name}` inside another project, whose file is {}",
            outer.display()
        ),
    )
    .help(format!(
        "a project inside another is read as part of it. Run `zeff new {name}` in a folder outside {}",
        folder.display()
    ))
}

/// `zeff init [name]`: the folder the command is run in made a project (open decision #231,
/// L16). What is added is listed first, then added. Nothing there is moved or changed.
fn init_project(
    command: &Command<'_, '_>,
    name: Option<&str>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let fs = command.fs;
    let folder = &command.cwd;
    let machine = zeff_engine::project::Machine::from_env(fs);
    let plan = match plan_init(
        fs,
        folder,
        name,
        machine.home.as_deref(),
        command.env.zeff_home.as_deref(),
    ) {
        Ok(plan) => plan,
        Err(error) => return init_refused(command, folder, error, err),
    };
    let _ = writeln!(
        out,
        "making {} the project `{}`, by adding",
        folder.display(),
        plan.name
    );
    for added in &plan.adds {
        let _ = writeln!(out, "  {added}");
    }
    let _ = writeln!(out, "and moving or changing nothing else");
    if let Err(error) = apply_init(fs, &plan) {
        return init_refused(command, folder, error, err);
    }
    // How to run it: `scripts/main.zeff` when there is one, or else the first script there.
    let scripts = folder.join("scripts");
    let mut found: Vec<String> = fs
        .list(&scripts)
        .unwrap_or_default()
        .into_iter()
        .filter(|n| n.ends_with(".zeff") && fs.is_file(&scripts.join(n)))
        .collect();
    found.sort();
    let how = if found.iter().any(|n| n == "main.zeff") || found.is_empty() {
        "Run `zeff run` to run scripts/main.zeff".to_string()
    } else {
        format!(
            "Run `zeff run scripts/{}` to run its first script",
            found[0]
        )
    };
    let _ = writeln!(
        out,
        "made {} the project `{}`. {how}",
        folder.display(),
        plan.name
    );
    if command.settings.quiet {
        return 0;
    }
    if plan.renamed {
        let _ = writeln!(
            err,
            "note: the project is named `{}` after its folder. `zeff init <name>` gives it another name",
            plan.name
        );
    }
    if plan.kept_gitignore {
        let _ = writeln!(
            err,
            "note: your .gitignore is kept as it is. To leave Zeff's caches and records out of Git, add the lines that `zeff new` writes:"
        );
        for line in zeff_engine::create::GITIGNORE
            .lines()
            .filter(|l| l.starts_with(".z"))
        {
            let _ = writeln!(err, "  {line}");
        }
    }
    if plan.data_left_out {
        let _ = writeln!(
            err,
            "note: the new .gitignore leaves data/ out of Git, as `zeff new` does. Delete that line to share the data"
        );
    }
    for script in &plan.loose_scripts {
        let _ = writeln!(
            err,
            "note: `{script}` lies outside scripts/, where `zeff run` looks. Move it there when you are ready"
        );
    }
    0
}

/// The message of a folder that `zeff init` cannot make a project.
fn init_refused(
    command: &Command<'_, '_>,
    folder: &Path,
    error: InitError,
    err: &mut dyn Write,
) -> i32 {
    let name = folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    match error {
        InitError::AlreadyProject(file) => {
            let _ = writeln!(
                err,
                "error: this folder is a project already, whose file is {}",
                file.display()
            );
        }
        InitError::BadName { name, advice } => {
            let _ = writeln!(
                err,
                "error: `{name}` is not a good project name\n  help: {advice}"
            );
        }
        InitError::NoName(folder_name) => {
            let _ = writeln!(
                err,
                "error: no project name can be made of the folder's name `{folder_name}`\n  help: give one, as in `zeff init schooling`"
            );
        }
        InitError::InsideProject(outer) => {
            let outside = outer.parent().unwrap_or(&outer);
            let diagnostic = Diagnostic::error(
                "Z0707",
                format!(
                    "cannot make this folder a project inside another project, whose file is {}",
                    outer.display()
                ),
            )
            .help(format!(
                "a project inside another is read as part of it. Run `zeff init` in a folder outside {}",
                outside.display()
            ));
            command.messages.show(err, &diagnostic, &Sources::new());
        }
        InitError::HoldsProject(inner) => {
            let inner_folder = inner.parent().unwrap_or(&inner);
            let diagnostic = Diagnostic::error(
                "Z0707",
                format!(
                    "cannot make this folder a project around another project, whose file is {}",
                    inner.display()
                ),
            )
            .help(format!(
                "a project inside another is read as part of it. Move {} out of this folder first, or run `zeff init` in a folder beside it",
                inner_folder.display()
            ));
            command.messages.show(err, &diagnostic, &Sources::new());
        }
        InitError::TooWide { folder, what } => {
            let _ = writeln!(
                err,
                "error: {} is {what}, and a project there would hold every folder beneath it\n  help: run `zeff init` in the folder of one piece of work, or `zeff new <name>` to make one",
                folder.display()
            );
        }
        InitError::Io(message) => {
            let _ = writeln!(err, "error: could not make {name} a project: {message}");
        }
    }
    1
}

/// The time a lock is taken, as the lock file writes it.
fn lock_time() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M").to_string()
}

/// Z0722: the project is held open by another program, or by a lock from another machine
/// (Engine and Project Specification, section 2, "No duplicate opening"; #231, L18).
fn held_elsewhere(name: &str, held: &zeff_engine::lock::Held, clearing: bool) -> Diagnostic {
    use zeff_engine::lock::Held;
    let close_first = if clearing {
        "a lock in use is not cleared. Close the project there first"
    } else {
        "close it there first. A project is open in one window at a time, so that two never write its files at once"
    };
    match held {
        Held::Open(Some(holder)) => Diagnostic::error(
            "Z0722",
            format!(
                "the project `{name}` is already open in another window: {}",
                holder.described()
            ),
        )
        .help(close_first),
        Held::Open(None) | Held::Unreadable(_) => Diagnostic::error(
            "Z0722",
            format!("the project `{name}` is already open in another window of this machine"),
        )
        .help(close_first),
        Held::Elsewhere(holder) => Diagnostic::error(
            "Z0722",
            format!(
                "the project `{name}` is open on the machine `{}`: {}",
                holder.machine,
                holder.described()
            ),
        )
        .help(
            "a synced folder brought this lock from that machine, whose programs cannot be seen from here. If the project is no longer open there, `zeff unlock` clears the lock",
        ),
    }
}

/// `zeff unlock`: clear the project's lock when its program has ended, or when it came from
/// another machine (open decision #231, L18). A lock in use is not cleared.
fn unlock_command(command: &Command<'_, '_>, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let project = match open_project(command.fs, &command.cwd, command.messages, err) {
        Ok(project) => project,
        Err(code) => return code,
    };
    let name = &project.manifest.name;
    match zeff_engine::lock::clear(&project.root) {
        Ok(None) => {
            let _ = writeln!(out, "the project `{name}` was not locked");
            0
        }
        Ok(Some(holder)) => {
            let here = zeff_engine::lock::machine_name();
            if holder.machine == here {
                let _ = writeln!(
                    out,
                    "cleared the lock of {}, which had ended. The project `{name}` can be opened",
                    holder.described()
                );
            } else {
                let _ = writeln!(
                    out,
                    "cleared the lock that the machine `{}` took for {}. The project `{name}` can be opened",
                    holder.machine,
                    holder.described()
                );
            }
            0
        }
        Err(zeff_engine::lock::Held::Unreadable(why)) => {
            let _ = writeln!(err, "error: cannot clear the project's lock: {why}");
            1
        }
        Err(held) => {
            command
                .messages
                .show(err, &held_elsewhere(name, &held, true), &Sources::new());
            1
        }
    }
}

/// The start of every command that works on a project: find it, read it, check its pin.
/// `Ok(None)` when the folder is not inside a project.
fn find_project(
    fs: &dyn FileSystem,
    cwd: &Path,
    messages: Messages,
    err: &mut dyn Write,
) -> Result<Option<Project>, i32> {
    match Project::open(fs, cwd) {
        Ok(mut project) => {
            project.machine = zeff_engine::project::Machine::from_env(fs);
            if let Err(diagnostic) = project.check_pin()
                && !messages.any_pin
            {
                let mut sources = Sources::new();
                sources.add(Source::new(MANIFEST, project.manifest_text.clone()));
                messages.show(err, &diagnostic, &sources);
                return Err(exit_code(&[&diagnostic]));
            }
            Ok(Some(project))
        }
        Err(OpenError::NotInProject) => Ok(None),
        Err(OpenError::Unreadable { path, message }) => {
            let _ = writeln!(err, "error: cannot read {}: {message}", path.display());
            Err(1)
        }
        Err(OpenError::Invalid { text, diagnostics }) => {
            let mut sources = Sources::new();
            sources.add(Source::new(MANIFEST, text));
            let all: Vec<&Diagnostic> = diagnostics.iter().collect();
            for (i, diagnostic) in all.iter().enumerate() {
                if i > 0 {
                    let _ = writeln!(err);
                }
                messages.show(err, diagnostic, &sources);
            }
            Err(exit_code(&all))
        }
    }
}

/// The project a command needs; outside one, Z0709.
fn open_project(
    fs: &dyn FileSystem,
    cwd: &Path,
    messages: Messages,
    err: &mut dyn Write,
) -> Result<Project, i32> {
    match find_project(fs, cwd, messages, err)? {
        Some(project) => Ok(project),
        None => {
            messages.show(err, &not_in_project(), &Sources::new());
            Err(1)
        }
    }
}

/// A path problem as a message without a position (the path was typed on the command line).
fn path_diagnostic(problem: &zeff_engine::paths::PathProblem, written: &str) -> Diagnostic {
    let d = problem.diagnostic(written, zeff_diagnostics::Span::new(0, 0), "");
    Diagnostic {
        file: None,
        labels: Vec::new(),
        ..d
    }
}

/// The script a command works on: the project, the script's name as shown in messages, and its
/// text; or the exit code after the problem has been reported.
fn script_of(
    command: &Command<'_, '_>,
    script: Option<&str>,
    err: &mut dyn Write,
) -> Result<(Project, String, String), i32> {
    let fs = command.fs;
    let project = open_project(fs, &command.cwd, command.messages, err)?;
    let written = script.unwrap_or("scripts/main.zeff");
    let shown = written.trim_start_matches("./").to_string();
    let path = match project.resolve_read(fs, written) {
        Ok(path) => path,
        Err(problem) => {
            command
                .messages
                .show(err, &path_diagnostic(&problem, written), &Sources::new());
            return Err(1);
        }
    };
    if !fs.is_file(&path) {
        let d = Diagnostic::error("Z0714", format!("no script `{shown}` in the project")).help(
            if project.manifest.run.is_empty() {
                "scripts live in `scripts/`. `zeff run` and `zeff check` alone use `scripts/main.zeff`"
            } else {
                "scripts live in `scripts/`. `zeff run` and `zeff check` alone take the scripts that `run` lists in `zeff.toml`"
            },
        );
        command.messages.show(err, &d, &Sources::new());
        return Err(1);
    }
    match fs.read_to_string(&path) {
        Ok(text) => Ok((project, shown, text)),
        Err(error) => {
            let _ = writeln!(err, "error: cannot read {shown}: {error}");
            Err(1)
        }
    }
}

/// What a run wrote, to the two streams, with the messages filtered as the settings say.
/// `842 B`, `2.1 kB`, `3.0 MB`: decimal units, one decimal from a kilobyte, as the column
/// kernel prints sizes.
fn size_text(bytes: usize) -> String {
    if bytes < 1000 {
        format!("{bytes} B")
    } else if bytes < 1_000_000 {
        format!("{:.1} kB", bytes as f64 / 1000.0)
    } else if bytes < 1_000_000_000 {
        format!("{:.1} MB", bytes as f64 / 1_000_000.0)
    } else {
        format!("{:.1} GB", bytes as f64 / 1_000_000_000.0)
    }
}

/// The files `--clean-output` removed, one to a line on standard error.
fn say_removed(err: &mut dyn Write, removed: &[String]) {
    for path in removed {
        let _ = writeln!(
            err,
            "--clean-output removed `{path}`, which no script's latest run wrote"
        );
    }
}

fn emit(command: &Command<'_, '_>, outcome: &Outcome, out: &mut dyn Write, err: &mut dyn Write) {
    let _ = out.write_all(outcome.output.stdout.as_bytes());
    let _ = err.write_all(command.messages.text(&outcome.output.stderr).as_bytes());
}

/// The project of a command given no script, where its `zeff.toml` lists its scripts in their
/// order under `run` (open decision #395). `Ok(None)` where it lists none, and the command
/// then works on `scripts/main.zeff` as it always did. `Err` with the exit code once a
/// problem of the project has been reported.
fn project_with_order(
    command: &Command<'_, '_>,
    script: Option<&str>,
    err: &mut dyn Write,
) -> Result<Option<Project>, i32> {
    if script.is_some() {
        return Ok(None);
    }
    let project = open_project(command.fs, &command.cwd, command.messages, err)?;
    Ok((!project.manifest.run.is_empty()).then_some(project))
}

/// Whether every script `run` lists is a file of the project. Each that is not is said
/// (Z0714), before any script runs.
fn listed_are_there(command: &Command<'_, '_>, project: &Project, err: &mut dyn Write) -> bool {
    let mut there = true;
    for script in &project.manifest.run {
        let found = project
            .resolve_read(command.fs, script)
            .is_ok_and(|path| command.fs.is_file(&path));
        if found {
            continue;
        }
        if !there {
            let _ = writeln!(err);
        }
        there = false;
        let d = Diagnostic::error("Z0714", format!("no script `{script}` in the project")).help(
            "`run` in `zeff.toml` lists it. Put the script in `scripts/` under that name, or take it from the list",
        );
        command.messages.show(err, &d, &Sources::new());
    }
    there
}

/// `zeff run [script]`: what the script prints goes to standard output, diagnostics to standard
/// error, and the exit code is that of Language Reference section 3.8.
///
/// With no script named, in a project that lists its scripts under `run` of `zeff.toml`, the
/// scripts run in turn, in the order listed (open decision #395). Each is a whole run of its
/// own, with its own bindings and its own record, and the options given apply to each. The
/// first that fails ends the command with its exit code, and the scripts after it are not
/// run. A line on standard error names each script as it begins. Under `--format json` there
/// is no such line, and each script gives its own object, one to a line.
fn run_command(
    command: &Command<'_, '_>,
    script: Option<&str>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let project = match project_with_order(command, script, err) {
        Ok(Some(project)) => project,
        Ok(None) => return run_one(command, script, out, err),
        Err(code) => return code,
    };
    if !listed_are_there(command, &project, err) {
        return 1;
    }
    let scripts = &project.manifest.run;
    let as_json = command.settings.format == Format::Json;
    for (at, script) in scripts.iter().enumerate() {
        if !as_json {
            let _ = writeln!(err, "script {} of {}: {script}", at + 1, scripts.len());
        }
        let code = run_one(command, Some(script), out, err);
        if code != 0 {
            let rest = &scripts[at + 1..];
            if !as_json && !rest.is_empty() {
                let _ = writeln!(
                    err,
                    "stopped at script {} of {}, {script}. Not run: {}",
                    at + 1,
                    scripts.len(),
                    rest.join(", ")
                );
            }
            return code;
        }
    }
    0
}

/// The run of one script, as `zeff run <script>` makes it.
fn run_one(
    command: &Command<'_, '_>,
    script: Option<&str>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let (project, shown, text) = match script_of(command, script, err) {
        Ok(found) => found,
        Err(code) => return code,
    };
    // The engine's own registry first, as `zeff check` has it: when it does not build, the
    // run tells of no statement, and its error, which is written as the statements are told,
    // would be lost.
    if let Err(errors) = zeff_engine::registry::registry() {
        return internal_error(err, errors);
    }
    // `--clean-output` (open decision #231, L9): the files of `output/` that no script's
    // latest run wrote go before the run, so that it cannot read one.
    if command.settings.clean_output {
        say_removed(err, &zeff_engine::outputs::clean(command.fs, &project.root));
    }
    let started = Instant::now();
    zeff_regress::reg::reset_fixed_effect_work();
    // What each statement prints and says is written as the statement ends, so that a long
    // run shows where it stands; the two streams hold what they held when written at the end.
    // With `--format json` the run is given whole at its end, statement by statement, and
    // nothing is written as it goes.
    let as_json = command.settings.format == Format::Json;
    // A run keeps its record, and the record holds the hash of each statement's result. It
    // keeps each result too, in the result cache, and takes from it what earlier runs kept
    // and still stands; `--fresh` computes every statement.
    let build = build_identity();
    let options = RunOptions {
        hash_results: true,
        results: build.is_some().then_some(zeff_engine::run::ResultUse {
            fresh: command.settings.fresh,
            from_us: KEPT_FROM_US,
        }),
        build,
        // The cache is kept within the project's limit, the least recently used going first.
        fresh: command.settings.fresh,
        cache: Some(zeff_engine::cache_space::room_of(&project.manifest)),
        // `--replay`: the clock as the last recorded run of this script read it.
        replay: command.settings.replay.then(|| {
            zeff_engine::run::Replaying::of_the_last_run(command.fs, &project.root, &shown)
        }),
        ..command.run_options()
    };
    let outcome = {
        let streams = std::cell::RefCell::new((&mut *out, &mut *err));
        let listener = |event: &zeff_engine::control::Event| {
            if as_json {
                return;
            }
            if let zeff_engine::control::Event::Output { stdout, stderr } = event {
                let mut streams = streams.borrow_mut();
                let _ = streams.0.write_all(stdout.as_bytes());
                let _ = streams.0.flush();
                let _ = streams
                    .1
                    .write_all(command.messages.text(stderr).as_bytes());
                let _ = streams.1.flush();
            }
        };
        zeff_engine::run::run_script_under(
            command.fs,
            &project,
            &shown,
            &text,
            &options,
            &command.env.cancel,
            Some(&listener),
        )
    };
    let mut recorded: Option<String> = None;
    // The run's record (Engine and Project Specification, section 2, "Recorded runs"): what
    // this run was, in the project's folder of runs, and the closing line that names it, on
    // standard error (section 2.1, "Running"). A project that cannot be written is no reason
    // for the run to fail: the record is then left out, and so is the line.
    if let Ok(registry) = zeff_engine::registry::registry() {
        let (mut record, statements) = zeff_engine::run_record::Record::with_facts(
            command.fs,
            &project,
            &shown,
            &text,
            &outcome,
            &options,
            this_build(command),
            registry,
        );
        // The most memory the program held, read once the run and its record are made.
        if let Some(most) = command.env.peak_memory {
            record.set_peak_memory(most());
        }
        recorded = zeff_engine::run_record::keep(command.fs, &project.root, &mut record).ok();
        // The data manifest follows the record (open decision #231, L11): the list of the
        // files the project's scripts read, which a repository carries where it leaves the
        // data out. Like the record, it is left out where the project cannot be written.
        if recorded.is_some() {
            let _ = zeff_engine::data_manifest::keep(command.fs, &project, &record);
            // And after a run that reached its end, the files its script wrote before and this
            // run did not.
            if command.settings.clean_output && outcome.exit_code == 0 {
                say_removed(err, &zeff_engine::outputs::clean(command.fs, &project.root));
            }
            // What each statement printed and said, beside the record (open decision #179):
            // what an interface shows of the last run when the project is opened.
            let _ = zeff_engine::run_output::keep(
                command.fs,
                &project.root,
                &record,
                &statements,
                &zeff_engine::run::setting_of(&project, &shown, &options),
            );
        }
        if as_json {
            // Each statement with its result's type and dimensions, what it printed and said,
            // what it depends on (open decision #175, C5) and its identity (C2).
            let _ = writeln!(
                out,
                "{{\"script\": {}, \"exit_code\": {}, \"width\": {}, \"stderr\": {}, \"record\": {}, \"changed\": [{}], \"statements\": {}}}",
                zeff_diagnostics::json_string(&shown),
                outcome.exit_code,
                command.settings.width,
                zeff_diagnostics::json_string(&outcome.output.stderr),
                recorded
                    .as_deref()
                    .map_or("null".to_string(), zeff_diagnostics::json_string),
                outcome
                    .output
                    .roots_changed
                    .iter()
                    .map(|path| zeff_diagnostics::json_string(path))
                    .collect::<Vec<_>>()
                    .join(", "),
                zeff_engine::statements::json(&statements)
            );
        }
    }
    if command.settings.verbose {
        // The reused fixed-effect work (Engine and Project Specification, section 8.3, point
        // 10): the sets of group indexes built for `fe:` and the fits that reused one, with the
        // demeaned columns it carried.
        let (built, reused) = zeff_regress::reg::fixed_effect_work();
        if built + reused > 0 {
            let _ = writeln!(
                err,
                "fixed effects: {built} {} built, {reused} reused by later fits",
                if built == 1 {
                    "set of group indexes"
                } else {
                    "sets of group indexes"
                }
            );
        }
        // The memory record (Engine and Project Specification, section 8.3, point 7): what each
        // frame held when bound, its own buffers and the parent buffers it kept alive, and when
        // a binding was freed after its last use (Language Reference, section 6, "Memory").
        for note in &outcome.output.memory {
            match note {
                zeff_engine::interpreter::MemoryNote::Bound {
                    name,
                    line,
                    own,
                    kept,
                    mapped,
                } => {
                    let _ = writeln!(
                        err,
                        "memory: `{name}` bound at line {line} holds {}{}{}",
                        size_text(*own),
                        if *kept > 0 {
                            format!(", keeping {} of a parent", size_text(*kept))
                        } else {
                            String::new()
                        },
                        // A frame read from its copy in `.zeff/cache/` takes memory as its
                        // columns are read, and none when it is bound.
                        if *mapped {
                            ", and takes more as its columns are read from its copy"
                        } else {
                            ""
                        }
                    );
                }
                zeff_engine::interpreter::MemoryNote::Freed {
                    name,
                    line,
                    gathered,
                } => {
                    let _ = writeln!(
                        err,
                        "memory: `{name}` freed after line {line}{}",
                        match gathered {
                            0 => String::new(),
                            1 => ", 1 column gathered from it".to_string(),
                            n => format!(", {n} columns gathered from it"),
                        }
                    );
                }
            }
        }
        // The warnings a pragma silenced (Language Reference, section 11.1), by statement.
        let mut silenced: Vec<(&zeff_engine::pragmas::Allowed, usize)> = Vec::new();
        for allowed in &outcome.output.allowed {
            match silenced.iter_mut().find(|(seen, _)| {
                (&seen.code, &seen.file, seen.line) == (&allowed.code, &allowed.file, allowed.line)
            }) {
                Some((_, count)) => *count += 1,
                None => silenced.push((allowed, 1)),
            }
        }
        for (allowed, count) in silenced {
            let place = if allowed.file == shown {
                format!("line {}", allowed.line)
            } else {
                format!("{}:{}", allowed.file, allowed.line)
            };
            let _ = writeln!(
                err,
                "allowed: {} at {place}, {count} {}: {}",
                allowed.code,
                if count == 1 { "warning" } else { "warnings" },
                allowed.reason
            );
        }
        let n = outcome.output.statements.len();
        let _ = writeln!(
            err,
            "ran {shown}: {n} {} in {} ms",
            if n == 1 { "statement" } else { "statements" },
            started.elapsed().as_millis()
        );
    }
    // The closing line. Under `--format json` the record is named in the output instead. A
    // file of a data root that was not the file the last run read is said here once more,
    // where the warning has scrolled past (W0701; open decision #231, L12).
    if !as_json {
        let changed = changed_said(&outcome.output.roots_changed);
        match (recorded, changed) {
            (Some(recorded), Some(changed)) => {
                let _ = writeln!(err, "run recorded: {recorded}; {changed}");
            }
            (Some(recorded), None) => {
                let _ = writeln!(err, "run recorded: {recorded}");
            }
            (None, Some(changed)) => {
                let _ = writeln!(err, "{changed}");
            }
            (None, None) => {}
        }
    }
    outcome.exit_code
}

/// What the closing line of a run says of the files of data roots that were not the files
/// the last run read: the first three by name, and how many more.
fn changed_said(changed: &[String]) -> Option<String> {
    let named: Vec<String> = changed
        .iter()
        .take(3)
        .map(|path| format!("`{path}`"))
        .collect();
    let more = match changed.len().saturating_sub(named.len()) {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    match changed.len() {
        0 => None,
        1 => Some(format!(
            "a data root's file has changed since the last run (W0701): {}",
            named[0]
        )),
        n => Some(format!(
            "{n} files of data roots have changed since the last run (W0701): {}{more}",
            named.join(", ")
        )),
    }
}

/// `zeff check [script]`: parse and check a script against the registry, report every problem,
/// and exit 0 when there is none, 1 otherwise (Language Reference, section 3.8, "Exit codes").
/// With `--format json` the problems go to standard output as one JSON array of records, one per
/// line, and nothing is said on standard error; the exit code is the same. With
/// `--deny-warnings` a warning that no pragma allows is reported as an error, and the exit code
/// is 3 when such warnings are the only errors (section 11.1).
///
/// With no script named, in a project that lists its scripts under `run` of `zeff.toml`, every
/// script listed is checked, in the order listed (open decision #395), and what is said of
/// the project as a whole is said once, after the last. The exit code is 1 where a script has
/// an error or is not there, and otherwise 3 where a warning was refused.
fn check_command(
    command: &Command<'_, '_>,
    script: Option<&str>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let project = match project_with_order(command, script, err) {
        Ok(Some(project)) => project,
        Ok(None) => return check_one(command, script, true, out, err),
        Err(code) => return code,
    };
    let there = listed_are_there(command, &project, err);
    let scripts: Vec<&String> = project
        .manifest
        .run
        .iter()
        .filter(|script| {
            project
                .resolve_read(command.fs, script)
                .is_ok_and(|path| command.fs.is_file(&path))
        })
        .collect();
    let mut codes = vec![if there { 0 } else { 1 }];
    for (at, script) in scripts.iter().enumerate() {
        if (at > 0 || !there) && command.settings.format != Format::Json {
            let _ = writeln!(err);
        }
        codes.push(check_one(
            command,
            Some(script),
            at + 1 == scripts.len(),
            out,
            err,
        ));
    }
    // The gravest: the engine itself, then an error, then a warning refused.
    [2, 1, 3]
        .into_iter()
        .find(|code| codes.contains(code))
        .unwrap_or(0)
}

/// The check of one script, as `zeff check <script>` makes it. `whole` says whether what is
/// found in the project as a whole, and not in this script, is said too.
fn check_one(
    command: &Command<'_, '_>,
    script: Option<&str>,
    whole: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let (project, shown, text) = match script_of(command, script, err) {
        Ok(found) => found,
        Err(code) => return code,
    };
    let registry = match zeff_engine::registry::registry() {
        Ok(registry) => registry,
        Err(errors) => return internal_error(err, errors),
    };
    let in_project =
        zeff_engine::run::check_in_project(command.fs, &project, &shown, &text, registry);
    let mut sources = Sources::new();
    sources.add(Source::new(shown.clone(), text));
    for module in in_project.module_sources {
        sources.add(module);
    }
    let deny = command.settings.deny_warnings;
    let (mut errors, mut warnings, mut refused) = (0usize, 0usize, 0usize);
    // After the script's own messages, what the project's folder holds that a run would
    // stumble on (open decision #231, L17 and L18): a project inside it, a sync's copy.
    // Nothing of the project as a whole is looked for where it is not to be said.
    let of_the_project = |find: &dyn Fn() -> Vec<Diagnostic>| {
        if whole { find() } else { Vec::new() }
    };
    let folder =
        of_the_project(&|| zeff_engine::folder::folder_warnings(command.fs, &project.root));
    // Then the project's data against its manifest (L11): a file that is missing, and a
    // file that is not the one listed.
    let data = of_the_project(&|| zeff_engine::data_manifest::warnings(command.fs, &project));
    // Then its outputs (L9, L10): a file of `output/` that no script's latest run wrote, and
    // a script that reads a file another script writes.
    let outputs = of_the_project(&|| zeff_engine::outputs::warnings(command.fs, &project));
    let diagnostics: Vec<Diagnostic> = in_project
        .checked
        .diagnostics
        .iter()
        .chain(folder.iter())
        .chain(data.iter())
        .chain(outputs.iter())
        .map(|diagnostic| {
            if deny && zeff_engine::pragmas::deniable(diagnostic) {
                refused += 1;
                zeff_engine::pragmas::denied(diagnostic)
            } else {
                diagnostic.clone()
            }
        })
        .collect();
    for diagnostic in &diagnostics {
        match diagnostic.severity {
            Severity::Error => errors += 1,
            Severity::Warning => warnings += 1,
            Severity::Note => {}
        }
    }
    // 1 for an error of the script; 3 when the only errors are warnings refused.
    let exit_code = match (errors, refused) {
        (0, _) => 0,
        (e, r) if e == r => 3,
        _ => 1,
    };
    if command.settings.format == Format::Json {
        let _ = writeln!(out, "[");
        let last = diagnostics.len().saturating_sub(1);
        for (i, diagnostic) in diagnostics.iter().enumerate() {
            let comma = if i < last { "," } else { "" };
            let _ = writeln!(out, "  {}{comma}", diagnostic.to_json(&sources));
        }
        let _ = writeln!(out, "]");
        return exit_code;
    }
    let mut first = true;
    for diagnostic in diagnostics.iter() {
        if command.settings.quiet && diagnostic.severity == Severity::Note {
            continue;
        }
        if !first {
            let _ = writeln!(err);
        }
        first = false;
        command.messages.show(err, diagnostic, &sources);
    }
    let plural = |n: usize, word: &str| {
        if n == 1 {
            format!("{n} {word}")
        } else {
            format!("{n} {word}s")
        }
    };
    if errors == 0 && warnings == 0 {
        let _ = writeln!(err, "checked {shown}: no problems");
    } else {
        if !first {
            let _ = writeln!(err);
        }
        let _ = writeln!(
            err,
            "{shown}: {}, {}",
            plural(errors, "error"),
            plural(warnings, "warning")
        );
    }
    exit_code
}

/// `zeff fmt`: every script of the project written in the one style of the language (Language
/// Reference, section 3.5), and with `--check` nothing written and the scripts that would
/// change named. A script that does not parse is left as it is, with its errors shown. Exit
/// code 0; 1 when a script does not parse or cannot be read or written, and under `--check`
/// when a script would change; 2 when the formatter cannot vouch for what it wrote.
fn fmt_command(command: &Command<'_, '_>, err: &mut dyn Write) -> i32 {
    let fs = command.fs;
    let project = match open_project(fs, &command.cwd, command.messages, err) {
        Ok(project) => project,
        Err(code) => return code,
    };
    let check = command.settings.check;
    let scripts = match zeff_engine::project::script_files(fs, &project, &["functions", "scripts"])
    {
        Ok(scripts) => scripts,
        Err(error) => {
            let _ = writeln!(
                err,
                "error: cannot list the scripts of the project: {error}"
            );
            return 1;
        }
    };
    let count = |n: usize| {
        if n == 1 {
            "1 script".to_string()
        } else {
            format!("{n} scripts")
        }
    };
    if scripts.is_empty() {
        let _ = writeln!(
            err,
            "no scripts to format: the project has no `.zeff` file in `scripts/` or `functions/`"
        );
        return 0;
    }
    let (mut changed, mut unparsed, mut failed, mut internal) = (0usize, 0usize, 0usize, 0usize);
    for shown in &scripts {
        let path = project.root.join(shown);
        let text = match fs.read_to_string(&path) {
            Ok(text) => text,
            Err(error) => {
                let _ = writeln!(err, "error: cannot read {shown}: {error}");
                failed += 1;
                continue;
            }
        };
        // `ZEFF_FMT_FORCE_INTERNAL`, naming a script, makes the formatter fail on it: a test
        // hook, so that the path of a result the formatter cannot vouch for is exercised.
        let formatted = if std::env::var("ZEFF_FMT_FORCE_INTERNAL").as_deref() == Ok(shown) {
            Err(zeff_syntax::format::Unformatted::Internal(
                "forced by ZEFF_FMT_FORCE_INTERNAL".to_string(),
            ))
        } else {
            zeff_syntax::format::format(shown, &text)
        };
        match formatted {
            Ok(written) if written == text => {}
            Ok(_) if check => {
                let _ = writeln!(err, "would format {shown}");
                changed += 1;
            }
            Ok(written) => match fs.write(&path, written.as_bytes()) {
                Ok(()) => {
                    let _ = writeln!(err, "formatted {shown}");
                    changed += 1;
                }
                Err(error) => {
                    let _ = writeln!(err, "error: cannot write {shown}: {error}");
                    failed += 1;
                }
            },
            Err(zeff_syntax::format::Unformatted::Syntax(diagnostics)) => {
                let mut sources = Sources::new();
                sources.add(Source::new(shown.clone(), text));
                for diagnostic in diagnostics.iter() {
                    command.messages.show(err, diagnostic, &sources);
                    let _ = writeln!(err);
                }
                unparsed += 1;
            }
            Err(zeff_syntax::format::Unformatted::Internal(what)) => {
                let _ = writeln!(
                    err,
                    "error[Z9001]: internal error: this is a bug in Zeff, not in your script\n  \
                     the formatter left {shown} as it is: {what}"
                );
                internal += 1;
            }
        }
    }
    // The closing line counts the scripts that could be read and parsed.
    let all = scripts.len() - unparsed - failed - internal;
    let _ = match (check, changed) {
        _ if all == 0 => Ok(()),
        (true, 0) => writeln!(err, "{}: formatted", count(all)),
        (true, n) => writeln!(
            err,
            "{n} of {} would change: `zeff fmt` formats {}",
            count(all),
            if n == 1 { "it" } else { "them" }
        ),
        (false, 0) => writeln!(err, "{}: formatted already", count(all)),
        (false, n) => writeln!(err, "formatted {n} of {}", count(all)),
    };
    if unparsed > 0 {
        let _ = writeln!(
            err,
            "{} {} not parse and {} left as {}",
            count(unparsed),
            if unparsed == 1 { "does" } else { "do" },
            if unparsed == 1 { "was" } else { "were" },
            if unparsed == 1 { "it is" } else { "they are" },
        );
    }
    if internal > 0 {
        2
    } else if unparsed > 0 || failed > 0 || (check && changed > 0) {
        1
    } else {
        0
    }
}

/// `zeff test`: the tests of the project (Engine and Project Specification, sections 2.1 and
/// 12): every `assert` of the scripts that call one, a failed one kept so that all are
/// reported, and every `/// >` example of the functions of `functions/`, compared with what its
/// page says. The report goes to standard error, or as one JSON record to standard output; the
/// exit code is that of Language Reference section 3.8.
fn test_command(command: &Command<'_, '_>, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let fs = command.fs;
    let project = match open_project(fs, &command.cwd, command.messages, err) {
        Ok(project) => project,
        Err(code) => return code,
    };
    let tests = zeff_engine::testing::test_project(fs, &project, &command.run_options());
    let (all, failed) = tests.counts();
    if command.settings.format == Format::Json {
        let text = zeff_diagnostics::json_string;
        let list = |lines: &[String]| {
            let items: Vec<String> = lines.iter().map(|line| text(line)).collect();
            format!("[{}]", items.join(", "))
        };
        let _ = writeln!(out, "{{");
        let _ = writeln!(out, "  \"tests\": {all},");
        let _ = writeln!(out, "  \"failed\": {failed},");
        let _ = writeln!(out, "  \"scripts\": [");
        let last = tests.scripts.len().saturating_sub(1);
        for (at, script) in tests.scripts.iter().enumerate() {
            let _ = writeln!(
                out,
                "    {{\"file\": {}, \"checks\": {}, \"failed\": {}, \"stopped\": {}, \"exit_code\": {}}}{}",
                text(&script.file),
                script.checks,
                list(&script.failed),
                script.stopped.as_deref().map_or("null".to_string(), text),
                script.exit_code,
                if at < last { "," } else { "" }
            );
        }
        let _ = writeln!(out, "  ],");
        let _ = writeln!(out, "  \"examples\": [");
        let last = tests.examples.len().saturating_sub(1);
        for (at, example) in tests.examples.iter().enumerate() {
            let _ = writeln!(
                out,
                "    {{\"file\": {}, \"function\": {}, \"example\": {}, \"line\": {}, \"passed\": {}, \"code\": {}, \"expected\": {}, \"found\": {}}}{}",
                text(&example.file),
                text(&example.function),
                example.example,
                example.line,
                example.passed(),
                list(&example.code),
                list(&example.expected),
                list(&example.found),
                if at < last { "," } else { "" }
            );
        }
        let _ = writeln!(out, "  ],");
        let _ = writeln!(
            out,
            "  \"without_checks\": {},",
            list(&tests.without_checks)
        );
        let _ = writeln!(out, "  \"problems\": {}", list(&tests.problems));
        let _ = writeln!(out, "}}");
        return tests.exit_code();
    }
    let count = |n: usize, one: &str, many: &str| {
        if n == 1 {
            format!("1 {one}")
        } else {
            format!("{n} {many}")
        }
    };
    let show = |err: &mut dyn Write, messages: &str| {
        let _ = err.write_all(command.messages.text(messages).as_bytes());
    };
    for problem in &tests.problems {
        let _ = writeln!(err, "error: {problem}\n");
    }
    for script in &tests.scripts {
        let checks = count(script.checks, "check", "checks");
        if script.passed() {
            if command.settings.verbose {
                let _ = writeln!(err, "passed: {}, {checks}", script.file);
            }
            continue;
        }
        if !script.failed.is_empty() {
            let _ = writeln!(
                err,
                "failed: {}, {} of {checks}",
                script.file,
                script.failed.len()
            );
            for failure in &script.failed {
                show(err, failure);
            }
            let _ = writeln!(err);
        }
        if let Some(stopped) = &script.stopped {
            let _ = writeln!(err, "stopped: {}, after {checks}", script.file);
            show(err, stopped);
            let _ = writeln!(err);
        }
    }
    for example in &tests.examples {
        let place = format!(
            "{}:{}, example {} of `{}`",
            example.file, example.line, example.example, example.function
        );
        if example.passed() {
            if command.settings.verbose {
                let _ = writeln!(err, "passed: {place}");
            }
            continue;
        }
        let _ = writeln!(
            err,
            "failed: {place} prints something else than its page says"
        );
        for line in &example.code {
            let _ = writeln!(err, "    > {line}");
        }
        let _ = writeln!(err, "  the page says:");
        for line in &example.expected {
            let _ = writeln!(err, "    {line}");
        }
        let _ = writeln!(err, "  it printed:");
        for line in &example.found {
            let _ = writeln!(err, "    {line}");
        }
        let _ = writeln!(err);
    }
    if command.settings.verbose {
        for file in &tests.without_checks {
            let _ = writeln!(err, "not run: {file} calls no `assert`");
        }
    }
    if all == 0 && tests.problems.is_empty() {
        let _ = writeln!(
            err,
            "no tests: no script of the project calls `assert`, and no function of `functions/` has an example"
        );
    } else if failed == 0 {
        let _ = writeln!(err, "{} passed", count(all, "test", "tests"));
    } else {
        let _ = writeln!(
            err,
            "{}: {} passed, {failed} failed",
            count(all, "test", "tests"),
            all - failed
        );
    }
    tests.exit_code()
}

fn internal_error(err: &mut dyn Write, errors: Vec<zeff_registry::RegistryError>) -> i32 {
    let _ = writeln!(
        err,
        "error[Z9001]: internal error: this is a bug in Zeff, not in your script"
    );
    for problem in errors {
        let _ = writeln!(err, "  {problem}");
    }
    2
}

/// `zeff help <name>`: a function's page, a package's functions, or the explained page of a code
/// such as `Z0101` (Language Reference, section 11.1), on standard output; with `--format
/// json` the page in its parts, as one record (open decision #388).
fn help_command(
    command: &Command<'_, '_>,
    name: &str,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    use zeff_engine::help;
    let registry = match zeff_engine::registry::registry() {
        Ok(registry) => registry,
        Err(errors) => return internal_error(err, errors),
    };
    // Inside a project, a function of its `functions/` folder has a page too (section 5.3).
    let own = if zeff_engine::explain::is_code(name) {
        None
    } else {
        zeff_engine::project::Project::open(command.fs, &command.cwd)
            .ok()
            .and_then(|project| help::find_own(command.fs, &project, registry, name))
    };
    match own.map_or_else(|| help::find(registry, name), Ok) {
        Ok(found) => {
            let text = if command.settings.format == Format::Json {
                format!("{}\n", found.json(registry, name))
            } else {
                found.text(registry)
            };
            let _ = out.write_all(text.as_bytes());
            0
        }
        Err(message) => {
            let _ = writeln!(err, "error: {message}");
            1
        }
    }
}

/// `zeff report-bug [script]` (Engine and Project Specification, section 2.1; Language
/// Reference, section 11.1, "Bug reports"): the script is run, and where it fails a report is
/// written into the project's `.zeff/reports/` for the user to read: what failed, the failing
/// statement and the statements it depends on, and the schema of the data. With `--line` and
/// `--reference` it reports a result believed wrong, where nothing failed; with
/// `--include-data` the files those statements read are written beside it, shrunk to the lines
/// the failure needs, and with `--synthetic` with made-up values where the failure persists
/// with them. Nothing is sent, and no file of the project but the report's is written.
/// Exit code 0 when a report was written; 1 when there is nothing to report or the report
/// could not be built or written; 2 when the engine itself could not start.
fn report_bug_command(
    command: &Command<'_, '_>,
    script: Option<&str>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    use zeff_engine::bug_report::{self, Asked, Kind};
    let (project, shown, text) = match script_of(command, script, err) {
        Ok(found) => found,
        Err(code) => return code,
    };
    if let Err(errors) = zeff_engine::registry::registry() {
        return internal_error(err, errors);
    }
    // The reference is the user's own file, read from where the command was given.
    let reference = match &command.settings.reference {
        Some(written) => match command.fs.read_to_string(&command.cwd.join(written)) {
            Ok(text) => Some((written.as_str(), text)),
            Err(error) => {
                let _ = writeln!(
                    err,
                    "error: cannot read the reference `{written}`: {error}\n  = help: `--reference` names a text file, by its path from the folder the command is given in"
                );
                return 1;
            }
        },
        None => None,
    };
    let platform = format!("{} {}", std::env::consts::ARCH, std::env::consts::OS);
    let asked = Asked {
        script: &shown,
        text: &text,
        line: command.settings.line,
        reference: reference
            .as_ref()
            .map(|(name, text)| (*name, text.as_str())),
        include_data: command.settings.include_data,
        synthetic: command.settings.synthetic,
        trials: bug_report::TRIALS,
        platform: &platform,
        options: command.run_options(),
    };
    let report = match bug_report::build(command.fs, &project, &asked) {
        Ok(report) => report,
        Err(none) => {
            let _ = writeln!(err, "error: {none}");
            return 1;
        }
    };
    let written = match bug_report::write(command.fs, &project, &report) {
        Ok(written) => written,
        Err(error) => {
            let _ = writeln!(
                err,
                "error: the report could not be written into `{}`: {error}",
                bug_report::FOLDER
            );
            return 1;
        }
    };
    let what = match (report.kind, &report.code) {
        (Kind::Error, Some(code)) => format!("an error, {code}"),
        (Kind::Error, None) => "an error".to_string(),
        (Kind::InternalError, _) => "an internal error, a bug in Zeff".to_string(),
        (Kind::WrongResult, _) => "a result believed wrong".to_string(),
    };
    let _ = writeln!(out, "report written: {}", written[0]);
    let _ = writeln!(
        out,
        "  {what}. {} of the {} statements of {shown} are kept{}",
        report.kept,
        report.of,
        if report.reduced || report.of == 0 {
            ""
        } else {
            " (every statement up to the failure)"
        }
    );
    let named = report.files.len();
    if named == 0 {
        let _ = writeln!(out, "  data: the statements kept read no file");
    } else if written.len() > 1 {
        let _ = writeln!(
            out,
            "  data: written beside it, {}:",
            match (report.kind, command.settings.synthetic) {
                (Kind::WrongResult, _) => "as it is",
                (_, true) =>
                    "shrunk to the lines the failure needs, with made-up values where it allows",
                (_, false) => "shrunk to the lines the failure needs",
            }
        );
        for path in &written[1..] {
            // What the shrinking did to the file, where it was shrunk.
            let shrunk = report.shrunk.files.iter().find(|file| {
                path.ends_with(
                    file.name
                        .strip_suffix(" (a file outside the project)")
                        .unwrap_or(&file.name),
                )
            });
            let detail = match shrunk {
                Some(file) => {
                    let variables = file.made_up.len() + file.real.len();
                    let made_up = if command.settings.synthetic && variables > 0 {
                        format!(
                            "; the values of {} of its {variables} variables made up",
                            file.made_up.len()
                        )
                    } else {
                        String::new()
                    };
                    format!(" ({} of {} lines{made_up})", file.kept, file.lines)
                }
                None => String::new(),
            };
            let _ = writeln!(out, "    {path}{detail}");
        }
    } else {
        let _ = writeln!(
            out,
            "  data: not included. {named} {} named in the report (`--include-data` writes {} beside it{})",
            if named == 1 { "file is" } else { "files are" },
            if named == 1 { "it" } else { "them" },
            if report.kind == Kind::WrongResult {
                ""
            } else {
                ", `--synthetic` with made-up values"
            }
        );
    }
    if report.shrunk.stopped {
        let _ = writeln!(
            out,
            "  the shrinking stopped at its limit of {} trial runs: a smaller reproducer may exist",
            bug_report::TRIALS
        );
    }
    let _ = writeln!(
        out,
        "Read it before you attach it anywhere: nothing has been sent."
    );
    0
}

/// `zeff explain [code]` (Engine and Project Specification, section 2.1; Language Reference,
/// section 11.1, "Explained codes"): the page of a code, which is the page `zeff help <code>`
/// prints, or with no code the codes by family; with `--format json`, the page as one record
/// and the list as one record to a code. A code is taken in either case of its letter. Exit
/// code 1 for a word that is no code, or a code no page explains.
fn explain_command(
    command: &Command<'_, '_>,
    code: Option<&str>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    use zeff_engine::explain;
    let json = command.settings.format == Format::Json;
    let Some(asked) = code else {
        let text = if json {
            explain::list_json()
        } else {
            explain::render_list()
        };
        let _ = out.write_all(text.as_bytes());
        return 0;
    };
    let code = asked.to_ascii_uppercase();
    if !explain::is_code(&code) {
        let _ = writeln!(
            err,
            "error: `{asked}` is not a code: a code is Z or W and four digits, such as Z0402\n  = help: `zeff explain` lists the codes. `zeff help {asked}` prints the page of a function"
        );
        return 1;
    }
    match explain::explain(&code) {
        Ok(page) => {
            let text = if json {
                format!("{}\n", explain::json(&page))
            } else {
                explain::render(&page)
            };
            let _ = out.write_all(text.as_bytes());
            0
        }
        Err(problem) => {
            let _ = writeln!(
                err,
                "error: {problem}\n  = help: `zeff explain` lists the codes this version explains"
            );
            1
        }
    }
}

/// The scratch project, or the reason there is none.
fn scratch(command: &Command<'_, '_>, err: &mut dyn Write) -> Result<Project, i32> {
    let Some(home) = &command.env.zeff_home else {
        let _ = writeln!(
            err,
            "error: cannot find your home folder for the scratch project. Set ZEFF_HOME to a folder Zeff may use"
        );
        return Err(1);
    };
    zeff_engine::scratch::open_scratch(command.fs, home).map_err(|message| {
        let _ = writeln!(err, "error: {message}");
        1
    })
}

/// `zeff eval "<statement>"`: one statement run in the scratch project, its value printed.
fn eval_command(
    command: &Command<'_, '_>,
    statement: &str,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let project = match scratch(command, err) {
        Ok(project) => project,
        Err(code) => return code,
    };
    let text = format!("{}\n", statement.trim_end());
    let outcome = run_script_with(command.fs, &project, "eval", &text, &command.run_options());
    emit(command, &outcome, out, err);
    outcome.exit_code
}

/// What the console does after a `:` command.
enum Next {
    Continue,
    Quit,
}

/// The console: the project's session, or the scratch project's outside one.
struct Console<'a, 'b, 'c> {
    command: &'a mut Command<'b, 'c>,
    project: Project,
    /// The session runs in the scratch project (no project around the current folder).
    in_scratch: bool,
    session: Session,
    /// Files `:save` wrote in this session, which it may write again.
    saved: Vec<PathBuf>,
}

/// `zeff repl [script]`: the console (Engine and Project Specification, section 2.1).
fn repl_command(
    command: &mut Command<'_, '_>,
    script: Option<&str>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let fs = command.fs;
    let (project, in_scratch) = match find_project(fs, &command.cwd, command.messages, err) {
        Ok(Some(project)) => (project, false),
        Ok(None) => match scratch(command, err) {
            Ok(project) => (project, true),
            Err(code) => return code,
        },
        Err(code) => return code,
    };
    // The console holds the project open, as a window does (section 2, "No duplicate opening"):
    // the lock is kept until the console is left.
    let holder = zeff_engine::lock::Holder::this_process("zeff repl", &lock_time());
    let lock = match zeff_engine::lock::take(&project.root, &holder) {
        Ok(lock) => lock,
        Err(zeff_engine::lock::Held::Unreadable(why)) => {
            let _ = writeln!(err, "error: cannot take the project's lock: {why}");
            return 1;
        }
        Err(held) => {
            let name = if in_scratch {
                "scratch"
            } else {
                project.manifest.name.as_str()
            };
            command
                .messages
                .show(err, &held_elsewhere(name, &held, false), &Sources::new());
            return 1;
        }
    };
    let (session, opened) = match Session::open(fs, &project) {
        Ok(opened) => opened,
        Err(message) => {
            let _ = writeln!(err, "error: {message}");
            return 1;
        }
    };
    if let Some(ended) = &lock.cleared
        && !command.settings.quiet
    {
        let _ = writeln!(
            err,
            "note: {} left the project open and has ended. Its lock is cleared",
            ended.described()
        );
    }
    let place = if in_scratch {
        "the scratch project".to_string()
    } else {
        format!("the project `{}`", project.manifest.name)
    };
    let _ = writeln!(
        err,
        "Zeff {VERSION} console in {place}. :help lists the commands, :quit leaves"
    );
    match opened {
        Opened::Fresh => {}
        Opened::Resumed(n) => {
            let _ = writeln!(
                err,
                "resumed {n} {} from {SESSION_FILE}. :vars lists the bindings",
                if n == 1 { "statement" } else { "statements" }
            );
        }
        Opened::SetAside(problem) => {
            let _ = writeln!(
                err,
                "the session in {SESSION_FILE} could not be read ({problem}). It is kept as {} and the console starts afresh",
                zeff_engine::session::PREVIOUS_FILE
            );
        }
    }
    let mut console = Console {
        command,
        project,
        in_scratch,
        session,
        saved: Vec::new(),
    };
    if let Some(script) = script {
        console.load(script, out, err);
    }
    let mut pending = String::new();
    loop {
        if console.command.env.stdin_is_terminal {
            let _ = write!(
                err,
                "{}",
                if pending.is_empty() {
                    "zeff> "
                } else {
                    "  ... "
                }
            );
            let _ = err.flush();
        }
        let mut line = String::new();
        match console.command.env.input.read_line(&mut line) {
            Ok(0) => {
                if console.command.env.stdin_is_terminal {
                    let _ = writeln!(err);
                }
                break;
            }
            Ok(_) => {}
            Err(error) => {
                let _ = writeln!(err, "error: cannot read the input: {error}");
                return 1;
            }
        }
        let line = line.trim_end_matches(['\n', '\r']);
        if pending.is_empty() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some(words) = trimmed.strip_prefix(':') {
                match console.command_line(words, out, err) {
                    Next::Continue => continue,
                    Next::Quit => break,
                }
            }
            if trimmed.starts_with('.') {
                match console.session.pop() {
                    Some(previous) => pending = format!("{previous}\n{line}"),
                    None => {
                        let _ = writeln!(
                            err,
                            "nothing to continue: a line beginning with `.` adds a step to the statement before it"
                        );
                        continue;
                    }
                }
            } else {
                pending = line.to_string();
            }
            if is_incomplete(&pending) {
                continue;
            }
        } else {
            pending.push('\n');
            pending.push_str(line);
            // An empty line ends an unfinished statement: its error is shown, and it is dropped.
            if !line.trim().is_empty() && is_incomplete(&pending) {
                continue;
            }
        }
        let statement = std::mem::take(&mut pending);
        console.run_new(vec![statement], out, err);
    }
    0
}

impl Console<'_, '_, '_> {
    fn messages(&self) -> Messages {
        self.command.messages
    }

    /// Run the session with `statements` added; on an error they are dropped again.
    fn run_new(&mut self, statements: Vec<String>, out: &mut dyn Write, err: &mut dyn Write) {
        let mut added = 0usize;
        for statement in statements {
            // A comment alone is nothing to run or keep.
            if let Ok(items) = split_statements(&statement)
                && items.is_empty()
            {
                continue;
            }
            self.session.push(statement);
            added += 1;
        }
        if added == 0 {
            return;
        }
        let fs = self.command.fs;
        // A session keeps every binding until it is shadowed (Language Reference, section 6,
        // "Memory"); only `zeff run` frees a binding after its last use.
        let options = RunOptions {
            free_bindings: false,
            ..self.command.run_options()
        };
        let outcome = self.session.run(fs, &self.project, &options);
        let output = &outcome.output;
        if outcome.exit_code != 0 {
            // The earlier statements' own messages were shown when they were typed.
            let earlier: String = output
                .statements
                .iter()
                .take(self.session.len() - added)
                .map(|s| s.stderr.as_str())
                .collect();
            let fresh = output
                .stderr
                .strip_prefix(earlier.as_str())
                .unwrap_or(&output.stderr);
            let _ = err.write_all(self.messages().text(fresh).as_bytes());
            for _ in 0..added {
                self.session.pop();
            }
            return;
        }
        let from = output.statements.len().saturating_sub(added);
        for statement in &output.statements[from..] {
            let _ = out.write_all(statement.stdout.as_bytes());
            let _ = err.write_all(self.messages().text(&statement.stderr).as_bytes());
        }
        if let Err(error) = self.session.save(fs, &self.project) {
            let _ = writeln!(err, "error: cannot write {SESSION_FILE}: {error}");
        }
    }

    /// A `:` command; `words` is what follows the colon.
    fn command_line(&mut self, words: &str, out: &mut dyn Write, err: &mut dyn Write) -> Next {
        let (name, argument) = match words.trim().split_once(char::is_whitespace) {
            Some((name, argument)) => (name, argument.trim()),
            None => (words.trim(), ""),
        };
        match (name, argument) {
            ("quit" | "q" | "exit", _) => return Next::Quit,
            ("help", "") => {
                let _ = out.write_all(CONSOLE_HELP.as_bytes());
            }
            ("help", name) => match zeff_engine::help::text(name) {
                Ok(text) => {
                    let _ = out.write_all(text.as_bytes());
                }
                Err(message) => {
                    let _ = writeln!(err, "error: {message}");
                }
            },
            ("undo", _) => match self.session.pop() {
                Some(statement) => {
                    let first = statement.lines().next().unwrap_or_default();
                    let _ = writeln!(err, "undid: {first}");
                    if let Err(error) = self.session.save(self.command.fs, &self.project) {
                        let _ = writeln!(err, "error: cannot write {SESSION_FILE}: {error}");
                    }
                }
                None => {
                    let _ = writeln!(err, "nothing to undo: the session has no statements");
                }
            },
            ("vars", _) => self.vars(out, err),
            ("save", "") => {
                let _ = writeln!(
                    err,
                    "`:save` needs a path, as in `:save scripts/explore.zeff`{}",
                    if self.in_scratch {
                        ". Outside a project, a name, as in `:save schooling`, creates the project"
                    } else {
                        ""
                    }
                );
            }
            ("save", path) => self.save(path, err),
            ("load", "") => {
                let _ = writeln!(
                    err,
                    "`:load` needs a script, as in `:load scripts/main.zeff`"
                );
            }
            ("load", path) => self.load(path, out, err),
            (other, _) => {
                let _ = writeln!(
                    err,
                    "unknown console command `:{other}`. :help lists the commands"
                );
            }
        }
        Next::Continue
    }

    /// `:vars`: the session's bindings with their types, from the checker.
    fn vars(&self, out: &mut dyn Write, err: &mut dyn Write) {
        let registry = match zeff_engine::registry::registry() {
            Ok(registry) => registry,
            Err(errors) => {
                internal_error(err, errors);
                return;
            }
        };
        let checked = zeff_ir::check_source(SESSION_FILE, &self.session.text(), registry);
        // A later `let` shadows an earlier one (Language Reference, section 3.1): the name is
        // listed once, with the type it has now.
        let mut bindings: Vec<&zeff_ir::Binding> = Vec::new();
        for binding in &checked.program.bindings {
            bindings.retain(|b| b.name != binding.name);
            bindings.push(binding);
        }
        if bindings.is_empty() {
            let _ = writeln!(err, "no bindings yet: `let name = ...` makes one");
            return;
        }
        let width = bindings
            .iter()
            .map(|b| b.name.chars().count())
            .max()
            .unwrap_or(0);
        for binding in bindings {
            let _ = writeln!(out, "{:width$}  {}", binding.name, binding.ty);
        }
    }

    /// `:save <path>`: the session as a script of the project; in the scratch project, a new
    /// project named `<path>` with the session as its `scripts/main.zeff`.
    fn save(&mut self, path: &str, err: &mut dyn Write) {
        let fs = self.command.fs;
        let n = self.session.len();
        let count = format!("{n} {}", if n == 1 { "statement" } else { "statements" });
        if self.in_scratch {
            match create_project(fs, &self.command.cwd, path) {
                Ok(root) => {
                    let script = root.join("scripts").join("main.zeff");
                    match fs.write(&script, self.session.text().as_bytes()) {
                        Ok(()) => {
                            let _ = writeln!(
                                err,
                                "created the project `{path}` in {} with the {count} of the session as scripts/main.zeff",
                                root.display()
                            );
                        }
                        Err(error) => {
                            let _ =
                                writeln!(err, "error: cannot write {}: {error}", script.display());
                        }
                    }
                }
                Err(NewError::BadName { name, advice }) => {
                    let _ = writeln!(
                        err,
                        "error: `{name}` is not a good project name\n  help: {advice}"
                    );
                }
                Err(NewError::Exists(existing)) => {
                    let _ = writeln!(
                        err,
                        "error: {} already exists. `:save` makes a new project and never changes an existing folder",
                        existing.display()
                    );
                }
                Err(NewError::InsideProject(outer)) => {
                    self.messages()
                        .show(err, &inside_project(path, &outer), &Sources::new());
                }
                Err(NewError::Io(message)) => {
                    let _ = writeln!(err, "error: could not create the project: {message}");
                }
            }
            return;
        }
        let target = match self.project.resolve_write(fs, path) {
            Ok(target) => target,
            Err(problem) => {
                self.messages()
                    .show(err, &path_diagnostic(&problem, path), &Sources::new());
                return;
            }
        };
        if fs.is_file(&target) && !self.saved.contains(&target) {
            let _ = writeln!(
                err,
                "error: `{path}` already exists. `:save` writes only a new file, or one it wrote in this session"
            );
            return;
        }
        if let Some(parent) = target.parent()
            && !fs.is_dir(parent)
        {
            let _ = writeln!(
                err,
                "error: the folder of `{path}` does not exist. `:save scripts/<name>.zeff` writes beside the other scripts"
            );
            return;
        }
        match fs.write(&target, self.session.text().as_bytes()) {
            Ok(()) => {
                if !self.saved.contains(&target) {
                    self.saved.push(target);
                }
                let _ = writeln!(err, "saved the {count} of the session to {path}");
            }
            Err(error) => {
                let _ = writeln!(err, "error: cannot write {path}: {error}");
            }
        }
    }

    /// `:load <path>`: a script's statements run into the session, as if typed.
    fn load(&mut self, path: &str, out: &mut dyn Write, err: &mut dyn Write) {
        let fs = self.command.fs;
        let file = if self.in_scratch {
            self.command.cwd.join(path)
        } else {
            match self.project.resolve_read(fs, path) {
                Ok(file) => file,
                Err(problem) => {
                    self.messages()
                        .show(err, &path_diagnostic(&problem, path), &Sources::new());
                    return;
                }
            }
        };
        if !fs.is_file(&file) {
            let _ = writeln!(err, "error: no script `{path}`");
            return;
        }
        let text = match fs.read_to_string(&file) {
            Ok(text) => text,
            Err(error) => {
                let _ = writeln!(err, "error: cannot read {path}: {error}");
                return;
            }
        };
        match split_statements(&text) {
            Ok(statements) => {
                let n = statements.len();
                self.run_new(statements, out, err);
                let _ = writeln!(
                    err,
                    "loaded {n} {} from {path}",
                    if n == 1 { "statement" } else { "statements" }
                );
            }
            Err(diagnostics) => {
                let mut sources = Sources::new();
                sources.add(Source::new(path.to_string(), text));
                for diagnostic in diagnostics.iter() {
                    self.messages().show(err, diagnostic, &sources);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_closing_line_names_the_changed_files_of_data_roots() {
        let files =
            |n: usize| -> Vec<String> { (1..=n).map(|k| format!("lfs:f{k}.csv")).collect() };
        assert_eq!(changed_said(&files(0)), None);
        assert_eq!(
            changed_said(&files(1)).as_deref(),
            Some("a data root's file has changed since the last run (W0701): `lfs:f1.csv`")
        );
        assert_eq!(
            changed_said(&files(3)).as_deref(),
            Some(
                "3 files of data roots have changed since the last run (W0701): `lfs:f1.csv`, `lfs:f2.csv`, `lfs:f3.csv`"
            )
        );
        assert_eq!(
            changed_said(&files(5)).as_deref(),
            Some(
                "5 files of data roots have changed since the last run (W0701): `lfs:f1.csv`, `lfs:f2.csv`, `lfs:f3.csv` and 2 more"
            )
        );
    }

    #[test]
    fn options_are_taken_from_anywhere_on_the_line() {
        let words = [
            "--width",
            "60",
            "check",
            "--ascii",
            "-q",
            "x.zeff",
            "--color=never",
        ];
        let (rest, settings) = take_options(&words).unwrap();
        assert_eq!(rest, ["check", "x.zeff"]);
        assert_eq!(settings.width, 60);
        assert!(settings.ascii && settings.quiet && !settings.verbose);
        assert_eq!(settings.color, Some(false));
        let (rest, _) = take_options(&["eval", "-7"]).unwrap();
        assert_eq!(rest, ["eval", "-7"]);
        assert!(take_options(&["--width", "20"]).is_err());
        assert!(take_options(&["--width"]).is_err());
        assert!(
            take_options(&["--threads", "2"])
                .unwrap_err()
                .contains("not available")
        );
        // Nothing is fetched by this engine, so the two that forbid fetching are taken as
        // they stand.
        let (rest, _) = take_options(&["--frozen", "run", "--offline"]).unwrap();
        assert_eq!(rest, ["run"]);
        assert!(
            take_options(&["--bogus"])
                .unwrap_err()
                .contains("unknown option")
        );
    }

    #[test]
    fn ascii_and_colour_filters() {
        assert_eq!(
            to_ascii("w · 2 rows × 3 variables … → —"),
            "w | 2 rows x 3 variables ... -> -"
        );
        let messages = Messages {
            color: true,
            quiet: true,
            any_pin: false,
        };
        let text = "note: skipped (line 1)\nwarning: 1 row with NA in x was skipped (line 2)\nerror[Z0101]: no\n 1 | x\n";
        assert_eq!(
            messages.text(text),
            "\x1b[1;33mwarning\x1b[0m: 1 row with NA in x was skipped (line 2)\n\x1b[1;31merror[Z0101]\x1b[0m: no\n 1 | x\n"
        );
        let mut sink = Vec::new();
        {
            let mut filtered = Filtered::new(&mut sink, true);
            let bytes = "a · b".as_bytes();
            // The two-byte `·` arrives split across writes.
            filtered.write_all(&bytes[..3]).unwrap();
            filtered.write_all(&bytes[3..]).unwrap();
        }
        assert_eq!(String::from_utf8(sink).unwrap(), "a | b");
    }
}
