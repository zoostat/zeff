//! The `zeff` program.
//!
//! The command runs on a thread with a large stack: the checker and the interpreter recurse over
//! the syntax tree, whose nesting the language limits to 256 levels, and the parser alone needs
//! close to a megabyte at that depth (docs/decisions.md, 18 October 2026, nesting limits).

use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;

/// The stack of the thread the command runs on: that of the engine worker.
const STACK_SIZE: usize = zeff_engine::worker::STACK_SIZE;

/// `ZEFF_HOME`, or `.zeff` in the home folder (Engine and Project Specification, section 2.1).
fn zeff_home() -> Option<PathBuf> {
    if let Some(home) = std::env::var_os("ZEFF_HOME").filter(|h| !h.is_empty()) {
        return Some(PathBuf::from(home));
    }
    let variable = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(variable)
        .filter(|h| !h.is_empty())
        .map(|h| PathBuf::from(h).join(".zeff"))
}

/// The machine's files with its clock: `today()` and `now()` read the local wall-clock time
/// (Language Reference, section 3.8), which the engine itself never reads, so that a run in a
/// test or in the browser has the clock it is given.
struct ClockedFileSystem(zeff_engine::fs::StdFileSystem);

impl zeff_engine::fs::FileSystem for ClockedFileSystem {
    fn read(&self, path: &std::path::Path) -> std::io::Result<Vec<u8>> {
        self.0.read(path)
    }

    fn list(&self, dir: &std::path::Path) -> std::io::Result<Vec<String>> {
        self.0.list(dir)
    }

    fn is_file(&self, path: &std::path::Path) -> bool {
        self.0.is_file(path)
    }

    fn is_dir(&self, path: &std::path::Path) -> bool {
        self.0.is_dir(path)
    }

    fn metadata(&self, path: &std::path::Path) -> std::io::Result<zeff_engine::fs::FileInfo> {
        self.0.metadata(path)
    }

    fn canonicalize(&self, path: &std::path::Path) -> std::io::Result<std::path::PathBuf> {
        self.0.canonicalize(path)
    }

    fn create_dir(&self, path: &std::path::Path) -> std::io::Result<()> {
        self.0.create_dir(path)
    }

    fn copies(&self) -> zeff_engine::fs::Copies {
        self.0.copies()
    }

    fn map(&self, path: &std::path::Path) -> std::io::Result<zeff_engine::fs::Bytes> {
        self.0.map(path)
    }

    fn replace(&self, path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
        self.0.replace(path, bytes)
    }

    fn replace_with(
        &self,
        path: &std::path::Path,
        write: &mut dyn FnMut(&mut dyn std::io::Write) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        self.0.replace_with(path, write)
    }

    fn write(&self, path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
        self.0.write(path, bytes)
    }

    fn remove_dir_all(&self, path: &std::path::Path) -> std::io::Result<()> {
        self.0.remove_dir_all(path)
    }

    fn remove_file(&self, path: &std::path::Path) -> std::io::Result<()> {
        self.0.remove_file(path)
    }

    fn now(&self) -> Option<i64> {
        // The local wall-clock time, its zone forgotten: the instant a clock on the wall shows.
        Some(
            chrono::Local::now()
                .naive_local()
                .and_utc()
                .timestamp_micros(),
        )
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Ok(cwd) = std::env::current_dir() else {
        eprintln!("error: cannot tell which folder this is");
        return ExitCode::from(2);
    };
    // A failure inside the engine is reported as Z9001 by the interpreter (Language Reference,
    // section 11.1); the default hook's own report, with source paths, would only add noise.
    std::panic::set_hook(Box::new(|_| {}));
    // An interrupt of `zeff run` cancels the run, which stops before its next step with what
    // it has printed (Z0705; Engine and Project Specification, section 8.3, point 7); a second
    // interrupt ends the program at once. Every other command ends at the first, as before.
    let cancel = zeff_engine::control::Control::new();
    if zeff_cli::interruptible(&args) {
        let handle = cancel.clone();
        let _ = ctrlc::set_handler(move || {
            if handle.is_cancelled() {
                std::process::exit(130);
            }
            handle.cancel();
        });
    }
    let worker = std::thread::Builder::new()
        .stack_size(STACK_SIZE)
        .spawn(move || {
            let fs = ClockedFileSystem(zeff_engine::fs::StdFileSystem);
            let stdin = std::io::stdin();
            let mut input = stdin.lock();
            let mut env = zeff_cli::Environment {
                zeff_home: zeff_home(),
                no_color: std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty()),
                stderr_is_terminal: std::io::stderr().is_terminal(),
                stdin_is_terminal: std::io::stdin().is_terminal(),
                input: &mut input,
                engine_use: std::env::var_os("ZEFF_ENGINE_USE").is_some_and(|v| !v.is_empty()),
                launcher: std::env::var("ZEFF_LAUNCHER")
                    .ok()
                    .filter(|v| !v.is_empty()),
                cancel,
            };
            let (mut out, mut err) = (std::io::stdout().lock(), std::io::stderr().lock());
            let code = zeff_cli::run(&args, &cwd, &fs, &mut env, &mut out, &mut err);
            let _ = out.flush();
            let _ = err.flush();
            code
        });
    let code = match worker {
        Ok(handle) => handle.join().unwrap_or_else(|_| {
            eprintln!(
                "error[Z9001]: internal error: this is a bug in Zeff, not in your script\n  = help: please report what you ran"
            );
            2
        }),
        Err(_) => 2,
    };
    ExitCode::from(u8::try_from(code).unwrap_or(2))
}
