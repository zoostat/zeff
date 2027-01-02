//! What a function body receives when it is called, and how it answers.
//!
//! The interpreter evaluates a call's arguments, then hands them to the body with a context: where
//! the call stands in the script (for messages), a way to read files (which only the engine knows
//! how to do), a place for the statement's printed output, and a place for the warnings and notes
//! the statement raises, which print under its output (Language Reference, section 10.2).

use crate::value::Value;
use zeff_diagnostics::{Diagnostic, Span};
use zeff_numeric::random::Stream;
use zeff_registry::FunctionSpec;

/// The error that stops a script, boxed so that results stay small.
pub type Fail = Box<Diagnostic>;

/// Stop the script with this diagnostic.
pub fn fail(diagnostic: Diagnostic) -> Fail {
    Box::new(diagnostic)
}

/// One file or folder of a listing (open decision #393, point 4): nothing that differs from
/// one computer to the next, so no time and no owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// The path as a script writes it: from the project folder with `/`, or after the name
    /// of a data root.
    pub path: String,
    /// A folder, or else a file.
    pub folder: bool,
    /// The size of a file in bytes; a folder has none.
    pub size: Option<u64>,
}

/// A path as a script wrote it, and where in the script it stands.
#[derive(Debug, Clone, Copy)]
pub struct Written<'a> {
    pub path: &'a str,
    pub span: Span,
}

/// A change a script asks to the files of its project (open decision #393, point 2).
#[derive(Debug, Clone, Copy)]
pub enum FileChange<'a> {
    /// Rename or move a file or a folder. `replace` lets a file take the place of a file.
    Move {
        from: Written<'a>,
        to: Written<'a>,
        replace: bool,
    },
    /// Copy a file or a folder.
    Copy {
        from: Written<'a>,
        to: Written<'a>,
        replace: bool,
    },
    /// Delete a file or an empty folder, or with `recursive` a folder and what it holds.
    Remove { path: Written<'a>, recursive: bool },
    /// Make a folder, and the folders above it that are missing.
    MakeFolder { path: Written<'a> },
}

impl FileChange<'_> {
    /// The change as a verb, for a message: "move", "copy", "remove", "make the folder".
    pub fn verb(&self) -> &'static str {
        match self {
            FileChange::Move { .. } => "move",
            FileChange::Copy { .. } => "copy",
            FileChange::Remove { .. } => "remove",
            FileChange::MakeFolder { .. } => "make the folder",
        }
    }
}

/// The refusal of a run that has no project folder to look at or to change.
fn no_project(what: String, span: Span, script: &str) -> Fail {
    fail(
        Diagnostic::error("Z0707", format!("{what}: this run has no project folder"))
            .in_file(script)
            .primary(span, "no project"),
    )
}

/// The engine's files, as a function sees them: a path written in a script, read by the path rules
/// of the project; a refusal comes back as the diagnostic to show, positioned at the path.
/// A file that the data manifest lists as read by a script: its path as the script writes
/// it, its size in bytes, and what to do where it is not there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Needed {
    pub path: String,
    pub size: u64,
    pub help: String,
}

pub trait Files {
    /// The files and folders under the folder `written`, the project folder for an empty
    /// path, and with `recursive` those of every folder below it too (open decision #393,
    /// point 1). Each level is in the order in which the language sorts text, a folder's
    /// contents directly after it. `.zeff/` and `.zemp/` are left out. The default refuses,
    /// for a run that has no project.
    fn list(
        &self,
        written: &str,
        _recursive: bool,
        span: Span,
        script: &str,
    ) -> Result<Vec<Listed>, Fail> {
        Err(no_project(format!("cannot list `{written}`"), span, script))
    }

    /// Whether a file or a folder is at the path `written`, by the rules a read keeps. The
    /// default refuses, for a run that has no project.
    fn exists(&self, written: &str, span: Span, script: &str) -> Result<bool, Fail> {
        Err(no_project(
            format!("cannot look for `{written}`"),
            span,
            script,
        ))
    }

    /// Make a change to the files of the project, only where scripts write and never to a
    /// file a run has read (open decision #393, point 2). The default refuses, for a run
    /// that has no project.
    fn change(&self, change: FileChange<'_>, script: &str) -> Result<(), Fail> {
        let (path, span) = match change {
            FileChange::Move { from, .. } | FileChange::Copy { from, .. } => (from.path, from.span),
            FileChange::Remove { path, .. } | FileChange::MakeFolder { path } => {
                (path.path, path.span)
            }
        };
        Err(no_project(
            format!("cannot {} `{path}`", change.verb()),
            span,
            script,
        ))
    }

    fn read(&self, written: &str, span: Span, script: &str) -> Result<Vec<u8>, Fail>;

    /// The messages the reads of the statement that just ran left behind (a data root's file
    /// that changed since the last run, W0701), taken once; none unless the file system keeps
    /// such records.
    fn take_messages(&self) -> Vec<Diagnostic> {
        Vec::new()
    }

    /// Write the bytes of a file a script exports or saves: `written` is the path in the script,
    /// resolved under `output/` or a folder the project declares writable (Engine and Project
    /// Specification, section 2, "Writes"; Z0707 elsewhere, Z0718 over a file a run has read). The default refuses, for a run that has no project to write into.
    fn write(&self, written: &str, _bytes: &[u8], span: Span, script: &str) -> Result<(), Fail> {
        Err(fail(
            Diagnostic::error(
                "Z0707",
                format!("cannot write `{written}`: this run has no project folder"),
            )
            .in_file(script)
            .primary(span, "nowhere to write"),
        ))
    }

    /// The files that the project's data manifest lists as read by the script `script` at
    /// its last run (Engine and Project Specification, section 2, "Data manifest"). An
    /// `import` of a pattern reads the files that are there, and asks this to say which of
    /// those it read before have gone (open decision #421, point 8). Empty for a run with no
    /// project or no manifest.
    fn needed_by(&self, _script: &str) -> Vec<Needed> {
        Vec::new()
    }

    /// The size in bytes of a file a script names, where it can be known without reading it:
    /// what the memory budget estimates an `import` from (Engine and Project Specification,
    /// section 8.3, point 7). `None` where the file is not there or the run cannot tell; the
    /// read itself then says what is wrong.
    fn size(&self, _written: &str) -> Option<u64> {
        None
    }

    /// The most bytes a packed file may unpack to in this run (Language Reference, section
    /// 6.1; open decision #415): a fifth of the memory budget, since a file read as text may
    /// need five times its size while its columns are built (Engine and Project Specification,
    /// section 8.3, point 7). `None` where the run has no budget; `import` then keeps to a
    /// ceiling of its own.
    fn unpack_limit(&self) -> Option<u64> {
        None
    }

    /// The frame an earlier `import` of the file `written` gave with the same `options`, and
    /// what that import said, where the run keeps such copies and the file is as it was
    /// (Engine and Project Specification, section 8.7, "The import cache"). The file is then
    /// not read, and counts as read all the same: the run remembers it and raises what a read
    /// raises. `None` is a file to read and parse, for whatever reason, a file that is not
    /// there among them, which the read then reports.
    ///
    /// With `read`, the file has just been read by [`Files::read`], and the question is asked
    /// again of the bytes that were read: a file whose times have changed and whose bytes
    /// have not is known only then, and its copy still spares the parse.
    fn import_kept(
        &self,
        _written: &str,
        _options: &str,
        _span: Span,
        _script: &str,
        _read: bool,
    ) -> Option<(zeff_columns::Table, String)> {
        None
    }

    /// The frames given by imports since this was last asked whose Arrow file the files have
    /// hashed already, each with that hash as 64 hexadecimal digits: a copy kept of an
    /// import is the frame's Arrow file. Asking takes them, so that the files hold no frame
    /// a run has let go. A run that takes the hash of each result has the hash of such a
    /// frame without reading it.
    fn tables_hashed(&self) -> Vec<(zeff_columns::Table, String)> {
        Vec::new()
    }

    /// The BLAKE3 hash, as 64 hexadecimal digits, of the bytes the last `read` of `written`
    /// gave, where the files took it while reading: an import then names its source by this
    /// hash and does not hash the file a second time. `None` where no hash was taken.
    fn hash_read(&self, _written: &str) -> Option<String> {
        None
    }

    /// Whether a copy of an earlier import of the file `written`, with whatever options, is
    /// kept and may serve an import of it. A run with a memory budget then judges the import
    /// when it is made and not before its statement (section 8.3, point 7).
    fn import_may_be_kept(&self, _written: &str) -> bool {
        false
    }

    /// The `import` of the file `written` with `options` found no copy and is about to parse
    /// the file: the run's memory budget may refuse it (Engine and Project Specification,
    /// section 8.3, point 7; Z0704). It is asked before the file is read, with `read` false,
    /// and again once it is read and still no copy serves, with `read` true. A run judges at
    /// the first unless a copy may yet serve once the file's bytes are known.
    fn before_parse(&self, _written: &str, _options: &str, _read: bool) -> Result<(), Fail> {
        Ok(())
    }

    /// Keep the frame that the `import` of the file `written` with `options` gave, and what
    /// it said, for [`Files::import_kept`] of a later run. The file is the one this run last
    /// read under that path. Nothing is said where the copy cannot be kept.
    fn keep_import(
        &self,
        _written: &str,
        _options: &str,
        _table: &zeff_columns::Table,
        _said: &str,
    ) {
    }

    /// The machine's local wall-clock time, as microseconds since 1970-01-01 00:00:00 with no
    /// zone (Language Reference, section 3.8: `now()` and `today()`), or `None` when the run
    /// has no clock. The command line reads the machine's clock; tests and the conformance
    /// cases fix one, so that a run never depends on when it happens unless it asks.
    fn now(&self) -> Option<i64> {
        None
    }

    /// The same clock, as the run reads it for its own account: when a statement or a pass
    /// of a loop began and how long it took. [`Files::now`] is what a script's `now()`,
    /// `today()` and `timer` read. They are two calls so that the files can tell a
    /// statement that asked the time, whose result rests on when it ran, from one that was
    /// only timed.
    fn clock(&self) -> Option<i64> {
        self.now()
    }

    /// What a run that replays a recorded run (`zeff run --replay`; Language Reference,
    /// section 3.8) gives the next reading of the clock by `function`, `today` or `now`.
    /// Each asking is one reading, in the order the script makes them.
    fn replayed(&self, _function: &str) -> Replay {
        Replay::NotAsked
    }

    /// `function`, `today` or `now`, gave a script `value`, written as it is printed: the
    /// run keeps each such reading in the order made, for its record. The note of a
    /// reading (W0703) may be silenced by a pragma or said once for the passes of a loop;
    /// the readings are kept whatever becomes of the notes.
    fn reading_made(&self, _function: &str, _value: &str) {}

    /// The readings made since this was last asked, each the function and its value.
    fn take_readings(&self) -> Vec<(String, String)> {
        Vec::new()
    }

    /// The files of the project and of the data roots read since this was last asked, each
    /// the path as the script wrote it and the hash of the bytes read: what a statement
    /// rests on beside its values, for the output of its run.
    fn take_file_reads(&self) -> Vec<(String, String)> {
        Vec::new()
    }
}

/// What a replayed run holds for one reading of the clock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Replay {
    /// The run replays nothing: the clock is read.
    NotAsked,
    /// The recorded run made this reading: its value, as microseconds since 1970-01-01
    /// 00:00:00 with no zone, and the name of the run.
    Recorded { micros: i64, run: String },
    /// The run replays, and has no value for this reading: why, in words that end a
    /// sentence. The clock is read.
    Absent(String),
}

/// The run's randomness (Engine and Project Specification, section 8.3, point 3): the seed the
/// draws derive from, how it was chosen, and whether a statement has drawn yet, so that `seed(n)`
/// can refuse to come second (Z0111). One per run; the interpreter holds it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Randomness {
    /// The seed in force: given by `seed(n)`, or chosen from the system at the first draw.
    pub seed: Option<i64>,
    /// Whether the seed was chosen by the engine rather than written in the script.
    pub chosen: bool,
    /// Whether a statement has drawn from the stream.
    pub used: bool,
    /// How many statements have drawn from the stream so far: the ordinal of the drawing statement
    /// within the run, 1 for the first that draws, which keys its draws. A statement that draws
    /// nothing, `seed(n)` among them, and a call with a `seed:` of its own are not counted, so
    /// neither moves the draws of the statements after it, and the seed the engine notes, written
    /// at the top of the script, repeats the run.
    pub drawing: u32,
    /// The statement and loop pass that drew last and how many calls they have made, so that each
    /// call of one statement in one pass has a stream of its own: the count starts again at each
    /// pass, and the first call of a statement in every pass keeps the stream (seed, ordinal,
    /// pass, 0). `last_statement` is the statement's place among all the statements of the run,
    /// kept only to tell one statement from the next.
    pub last_statement: u32,
    pub last_pass: u32,
    pub calls_in_statement: u32,
    /// The loop pass the interpreter is running, 0 outside a loop (Engine and Project
    /// Specification, section 8.3, point 3): a running count of the passes of every loop within
    /// the statement, so that nested loops never share a key.
    pub pass: u32,
    /// How many calls of `map`, `filter`, `reduce` or `iterate` the interpreter is inside: a
    /// draw made there is one of several of its statement, each with a stream of its own, and a
    /// note may say so of the first as of the rest (release 0.8.0, step 8o). It is no part of
    /// a stream's key.
    pub repeating: u32,
}

impl Randomness {
    /// The stream for a draw in the statement that stands at place `statement` among all the
    /// statements of the run: under `explicit` (a `seed:` given to the call) a stream of its own,
    /// the same wherever the call is written; otherwise the run's seed, chosen from the system at
    /// the first draw and reported back as a note so that the run can be repeated with `seed(n)`.
    /// The run's stream is keyed by the statement's ordinal among those that draw from it (Engine
    /// and Project Specification, section 8.3, point 3: "the ordinal of the drawing statement
    /// within the run"), never by `statement` itself.
    pub fn stream(
        &mut self,
        explicit: Option<i64>,
        statement: u32,
    ) -> (Stream, Option<Diagnostic>) {
        if let Some(seed) = explicit {
            return (Stream::new(seed as u64, 0, 0), None);
        }
        let mut note = None;
        let seed = match self.seed {
            Some(seed) => seed,
            None => {
                let seed = system_seed();
                self.seed = Some(seed);
                self.chosen = true;
                note = Some(Diagnostic::plain_note(format!(
                    "no seed was set, so {seed} was chosen for this run. `seed({seed})` at the top of the script repeats it"
                )));
                seed
            }
        };
        if !self.used || self.last_statement != statement {
            self.drawing += 1;
            self.last_statement = statement;
            self.last_pass = self.pass;
            self.calls_in_statement = 0;
        } else if self.last_pass != self.pass {
            self.last_pass = self.pass;
            self.calls_in_statement = 0;
        }
        self.used = true;
        let call = self.calls_in_statement;
        self.calls_in_statement += 1;
        (
            Stream::for_call(seed as u64, self.drawing, self.pass, call),
            note,
        )
    }
}

/// A seed from the operating system's randomness, as a positive Int a script can write back:
/// below 2^31, so that it reads as an ordinary number.
fn system_seed() -> i64 {
    use std::hash::{BuildHasher, Hasher};
    let raw = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    (raw % 2_147_483_646) as i64 + 1
}

/// What finds the page of a function of the project by its name.
pub type OwnHelp<'a> = &'a dyn Fn(&str) -> Option<String>;

/// Where a call stands and where its output and messages go.
pub struct CallContext<'a> {
    pub files: &'a dyn Files,
    /// The script's name, for diagnostics.
    pub script: &'a str,
    /// The script's text, so that a message may quote an argument as written.
    pub text: &'a str,
    /// The receiver's columns that a frame method's arguments named, in the order first used
    /// (`where` names the one with `NA` in its note).
    pub columns_used: Vec<String>,
    /// The frame whose method encloses this call, as the call sees it (the group's rows under
    /// `by:`), for the reducers `n()` and `n_distinct(x)` inside `add` and `aggregate`.
    pub frame: Option<crate::value::Frame>,
    /// Under `by:`, the rows of the enclosing frame that this call sees, in their order there,
    /// counted from 0; `None` when the call sees the whole frame. A column function that refuses
    /// a value names its row of the frame by it ([`CallContext::frame_row`]).
    pub group_rows: Option<std::rc::Rc<[usize]>>,
    /// Where the function's name is written.
    pub callee_span: Span,
    /// Where each argument is written, by parameter position; `None` for an omitted argument.
    pub arg_spans: Vec<Option<Span>>,
    pub rest_spans: Vec<Span>,
    pub definition_spans: Vec<Span>,
    /// The statement's printed output so far.
    pub output: &'a mut String,
    /// Warnings and notes raised by the statement, printed under its output.
    pub messages: &'a mut Vec<Diagnostic>,
    /// The run's randomness, shared by every statement.
    pub random: &'a mut Randomness,
    /// The place of the statement among all the statements of the run, 1 for the first.
    pub statement: u32,
    /// The width a frame or a table wraps at when it is printed (`--width`).
    pub width: usize,
    /// Where each value the statement prints is kept beside its place in the output, for an
    /// interface that asks for the print again at another width (open decision #175, C6);
    /// `None` where nobody asked.
    pub shown: Option<&'a mut Vec<Shown>>,
    /// The page of a function of the project by its name, from its `///` lines, for `help`;
    /// `None` where the caller has no project.
    pub own_help: Option<OwnHelp<'a>>,
}

/// A value a statement printed: where its text stands in the statement's output, and the
/// value, from which the text is made again at any width.
#[derive(Debug, Clone)]
pub struct Shown {
    /// The byte at which its text begins in the statement's output, and how many bytes it is.
    pub at: usize,
    pub len: usize,
    pub value: Value,
}

/// A statement's output made again at `width`: the text as it stands, with each value in
/// `shown` printed anew at that width in its place. At the width of the run it is the output
/// itself.
pub fn printed_at(output: &str, shown: &[Shown], width: usize) -> String {
    let mut text = String::with_capacity(output.len());
    let mut from = 0;
    for piece in shown {
        // A piece that does not stand where it says is left as it was printed.
        if piece.at < from || piece.at + piece.len > output.len() {
            continue;
        }
        text.push_str(&output[from..piece.at]);
        text.push_str(&crate::display::show_width(&piece.value, width));
        from = piece.at + piece.len;
    }
    text.push_str(&output[from..]);
    text
}

impl CallContext<'_> {
    /// The row of the enclosing frame, counted from 1, that holds item `k`, counted from 0, of a
    /// column this call was given: `k + 1` on the whole frame, and under `by:` the place in the
    /// frame of the group's row `k`.
    pub fn frame_row(&self, k: usize) -> usize {
        match &self.group_rows {
            Some(rows) => rows.get(k).map_or(k + 1, |row| row + 1),
            None => k + 1,
        }
    }

    /// The text of the argument at parameter position `i`, as the script writes it.
    pub fn text_of(&self, i: usize) -> &str {
        let span = self.span_of(i);
        self.text.get(span.start..span.end).unwrap_or("")
    }

    /// The span of the argument at parameter position `i`, or the call's name when it was omitted.
    pub fn span_of(&self, i: usize) -> Span {
        self.arg_spans
            .get(i)
            .copied()
            .flatten()
            .unwrap_or(self.callee_span)
    }

    /// A stream of uniform numbers for this call (section 8.3, point 3): under `explicit` its own,
    /// otherwise the run's, whose seed is chosen and noted at the first draw.
    pub fn stream(&mut self, explicit: Option<i64>) -> Stream {
        let (stream, note) = self.random.stream(explicit, self.statement);
        if let Some(note) = note {
            self.messages.push(note);
        }
        stream
    }

    /// Print text as the statement's output.
    pub fn print(&mut self, text: &str) {
        self.output.push_str(text);
    }

    /// Print a value as the statement's output, at the width of the run: a frame or a table
    /// wider than it goes in blocks of columns. The value is kept beside its text where an
    /// interface has asked for that.
    pub fn print_value(&mut self, value: &Value) {
        let text = crate::display::show_width(value, self.width);
        if let Some(shown) = self.shown.as_mut() {
            shown.push(Shown {
                at: self.output.len(),
                len: text.len(),
                value: value.clone(),
            });
        }
        self.output.push_str(&text);
    }

    /// Raise a warning or a note under the statement's output.
    pub fn message(&mut self, diagnostic: Diagnostic) {
        self.messages.push(diagnostic);
    }

    /// Withdraw a note that an earlier call of the same statement raised and that this call has
    /// made untrue (open decision #130, option B: the notes of a statement are those of the
    /// value it ends with). Nothing is removed here, since the interpreter holds positions in the
    /// statement's messages while it runs: a mark is left, and the interpreter takes the note
    /// and the mark out together when the statement ends. A note of an earlier statement has
    /// been printed and stays.
    pub fn withdraw(&mut self, note: &str) {
        self.messages
            .push(Diagnostic::plain_note(format!("{WITHDRAWN}{note}")));
    }
}

/// How the mark [`CallContext::withdraw`] leaves begins: a note without a code whose words
/// start with this, which no message of the engine does (it holds a character no message
/// prints). The interpreter resolves every mark at the end of the statement that holds it, so
/// none is ever printed.
pub const WITHDRAWN: &str = "\u{0}withdrawn\u{0}";

/// The note a mark of [`CallContext::withdraw`] withdraws, or `None` for any other message.
pub fn withdrawn(message: &Diagnostic) -> Option<&str> {
    if message.code.is_empty() {
        message.message.strip_prefix(WITHDRAWN)
    } else {
        None
    }
}

/// The evaluated arguments of a call, in parameter order.
#[derive(Debug, Clone, PartialEq)]
pub struct Args {
    /// One entry per parameter; `None` where the argument was omitted.
    pub values: Vec<Option<Value>>,
    /// Further values, for a function that takes any number.
    pub rest: Vec<Value>,
    /// `name = value` definitions, for a function that takes them.
    pub definitions: Vec<(String, Value)>,
}

impl Args {
    pub fn get(&self, i: usize) -> Option<&Value> {
        self.values.get(i).and_then(Option::as_ref)
    }

    pub fn take(&mut self, i: usize) -> Option<Value> {
        self.values.get_mut(i).and_then(Option::take)
    }
}

/// A function body: the checked, evaluated arguments in, a value or the error that stops the
/// script out.
pub type Body = fn(&mut CallContext<'_>, Args) -> Result<Value, Fail>;

/// A built-in function: what the registry knows about it, and what runs.
pub struct Function {
    pub spec: FunctionSpec,
    pub body: Body,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_runs_seed_is_chosen_once_and_noted_and_an_explicit_seed_stands_alone() {
        let mut random = Randomness::default();
        let (mut first, note) = random.stream(None, 1);
        let note = note.expect("the first draw notes the chosen seed");
        assert!(note.code.is_empty() && note.message.contains("was chosen for this run"));
        let seed = random.seed.expect("a seed is now in force");
        assert!((1..=2_147_483_647).contains(&seed) && random.chosen && random.used);
        // The second statement draws from the same seed without a second note, and differs.
        let (mut second, note) = random.stream(None, 2);
        assert!(note.is_none());
        assert_ne!(first.uniform(), second.uniform());
        // A seed given to the call is its own stream, the same wherever it is written.
        let (mut a, note) = random.stream(Some(42), 3);
        assert!(note.is_none());
        let (mut b, _) = random.stream(Some(42), 9);
        assert_eq!(a.uniform(), b.uniform());
        // A seed set by the script is used as it is, without a note.
        let mut scripted = Randomness {
            seed: Some(20_261_019),
            ..Randomness::default()
        };
        let (mut s, note) = scripted.stream(None, 1);
        assert!(note.is_none() && !scripted.chosen && scripted.used);
        let mut same = zeff_numeric::random::Stream::new(20_261_019, 1, 0);
        assert_eq!(s.uniform(), same.uniform());
    }

    /// The draws a run makes: one uniform from each call, the calls given as (place of the
    /// statement among all the statements, loop pass, a `seed:` of the call's own).
    fn draws(seed: i64, calls: &[(u32, u32, Option<i64>)]) -> Vec<u64> {
        let mut random = Randomness {
            seed: Some(seed),
            ..Randomness::default()
        };
        calls
            .iter()
            .map(|&(statement, pass, explicit)| {
                random.pass = pass;
                random.stream(explicit, statement).0.uniform().to_bits()
            })
            .collect()
    }

    #[test]
    fn a_draw_is_keyed_by_the_ordinal_of_its_statement_among_those_that_draw() {
        // Two statements that draw, at places 1 and 2 of the run.
        let plain = draws(7, &[(1, 0, None), (2, 0, None)]);
        assert_ne!(plain[0], plain[1], "two identical statements draw apart");
        // The same two after `seed(7)` at place 1, and with statements that draw nothing between
        // them: the same draws, so the seed noted for a run, written at its top, repeats it.
        assert_eq!(draws(7, &[(2, 0, None), (3, 0, None)]), plain);
        assert_eq!(draws(7, &[(4, 0, None), (9, 0, None)]), plain);
        // A place of 0, as a function called outside a run has, counts like any other.
        assert_eq!(draws(7, &[(0, 0, None), (1, 0, None)]), plain);
        // The first that draws has ordinal 1, the second 2.
        let mut first = zeff_numeric::random::Stream::new(7, 1, 0);
        let mut second = zeff_numeric::random::Stream::new(7, 2, 0);
        assert_eq!(
            plain,
            [first.uniform().to_bits(), second.uniform().to_bits()]
        );
        // A statement that draws, put between them, takes the second's draws and moves it to the
        // third's, as in R and Stata.
        let moved = draws(7, &[(1, 0, None), (2, 0, None), (3, 0, None)]);
        assert_eq!(moved[0], plain[0]);
        assert_eq!(moved[1], plain[1]);
        assert_ne!(moved[2], plain[1]);
        // A call with a `seed:` of its own is not counted, wherever it stands.
        let with_own = draws(
            7,
            &[(1, 0, Some(3)), (2, 0, None), (3, 0, Some(3)), (4, 0, None)],
        );
        assert_eq!([with_own[1], with_own[3]], [plain[0], plain[1]]);
        assert_eq!(with_own[0], with_own[2]);
        // Two calls of one statement draw apart, and the second is not the next statement's.
        let two_calls = draws(7, &[(1, 0, None), (1, 0, None), (2, 0, None)]);
        assert_eq!(two_calls[0], plain[0]);
        assert_ne!(two_calls[1], plain[0]);
        assert_ne!(two_calls[1], plain[1]);
        assert_eq!(two_calls[2], plain[1]);
        // The passes of a loop draw apart, each pass counting its calls afresh, and the loop is
        // one statement: the statement after it has ordinal 2.
        let looped = draws(
            7,
            &[
                (1, 1, None),
                (1, 1, None),
                (1, 2, None),
                (1, 2, None),
                (2, 0, None),
            ],
        );
        let mut pass_two = zeff_numeric::random::Stream::for_call(7, 1, 2, 1);
        assert_ne!(looped[0], looped[2]);
        assert_ne!(looped[1], looped[3]);
        assert_eq!(looped[3], pass_two.uniform().to_bits());
        assert_eq!(looped[4], plain[1]);
    }
}
