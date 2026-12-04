//! The recorder of the validation record (Engine and Project Specification, section 13;
//! release 0.10.0, step 45).
//!
//! A reference test has always compared what the engine computes with what the reference
//! program computed, and passed or failed. It kept nothing: not which function it checked,
//! not on which data, not how far the two figures stood apart. The validation record needs
//! all three for every function, so a test now says them where it compares:
//!
//! ```
//! let check = zeff_validation::check("t_test", "r/tests.json", "wages by union");
//! check.close("statistic", -2.025_06, -2.025_06, 1e-10, 0.0);
//! check.same("alternative", "two_sided", "two_sided");
//! check.edge("one group only", "error Z0412");
//! check.limit("a tail", 1.000_000_01, 1.0, 1e-7, "a parameter above 100,000");
//! ```
//!
//! Each call asserts, as the test did before, and writes one line. The lines are written only
//! when the variable `ZEFF_VALIDATION` names a folder, which the routine of a step sets; a
//! test run by hand writes nothing and tests as before. Each test program writes its own
//! file, `<package>__<program>.jsonl`, replaced whenever the program runs again, and
//! `cargo run -p xtask -- validation` gathers the files into `docs/validation/record.json`.
//!
//! The crate has no dependency, so that every crate of the workspace, the kernels among them,
//! may use it in its tests.

use std::fmt::{Debug, Write as _};
use std::fs::File;
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::Mutex;

/// The variable that names the folder the lines are written to.
pub const FOLDER: &str = "ZEFF_VALIDATION";

/// The reference of a function of the stochastic class, where a reference file would stand:
/// the engine itself, run again with the same seed. Another program's draws cannot be met
/// value for value, since its generator is another; what the class promises is that the
/// engine repeats its own (Engine and Project Specification, section 13).
pub const ITSELF: &str = "itself";

/// The reference of a function whose answer its definition fixes, where no file made by
/// another program is held: the definition itself, worked by a second algorithm written for
/// the test that tries every case, with nothing of the engine's method in it. The functions on
/// causal graphs are held so, on every graph of up to five nodes, while the program the
/// specification names for them is not installed where the references are made.
pub const DEFINITION: &str = "definition";

/// The reference of answers a test holds that were worked by hand from the definition, on
/// graphs the textbooks give: weaker than a second algorithm, since a hand can err, and said
/// to be what it is.
pub const BY_HAND: &str = "by hand";

/// The reference of an output whose every character matters and which no other program
/// writes: the output stored with the test, read by a person when it was stored and compared
/// character for character at every build since. It is what the specification names for a
/// plot ("the same scene for the same data") and what holds the layout of a table, a
/// citation and a page. It says that the output has not changed; that it was right when it
/// was stored is the reading's word and not a program's.
pub const STORED: &str = "stored";

/// What a test checks: one function, against one reference file, on one dataset.
#[derive(Debug, Clone)]
pub struct Check {
    function: String,
    reference: String,
    dataset: String,
}

/// A check of `function` against the reference file `reference`, a path under
/// `tests/reference/` (`r/fisher.json`, `special.json`), on `dataset`, the name the test
/// gives its data: a shipped dataset, a file, or a named case of the reference file.
///
/// A function whose name another shares is written with what it is called on, as the help
/// asks for it: `max of a frame`, `boxplot of a plot`.
pub fn check(function: &str, reference: &str, dataset: &str) -> Check {
    Check {
        function: function.to_string(),
        reference: reference.to_string(),
        dataset: dataset.to_string(),
    }
}

/// How far `got` stands from `want`: the relative deviation `|got − want| / |want|`, or the
/// absolute one, `|got − want|`, where the reference is nought. Two missing values (NaN
/// stands for `NA` in a test) and two equal infinities agree exactly; a missing or infinite
/// value against anything else is infinitely far.
pub fn deviation(got: f64, want: f64) -> f64 {
    if got.is_nan() && want.is_nan() {
        0.0
    } else if got.is_nan() || want.is_nan() {
        f64::INFINITY
    } else if got.is_infinite() || want.is_infinite() {
        if got == want { 0.0 } else { f64::INFINITY }
    } else if want == 0.0 {
        (got - want).abs()
    } else {
        ((got - want) / want).abs()
    }
}

/// Whether `got` agrees with `want` within `relative · |want| + absolute`; missing values and
/// infinities as [`deviation`] treats them.
pub fn within(got: f64, want: f64, relative: f64, absolute: f64) -> bool {
    if got.is_nan() || want.is_nan() || got.is_infinite() || want.is_infinite() {
        return deviation(got, want) == 0.0;
    }
    (got - want).abs() <= relative * want.abs() + absolute
}

impl Check {
    /// The same function and reference file on another dataset.
    pub fn on(&self, dataset: &str) -> Check {
        Check {
            dataset: dataset.to_string(),
            ..self.clone()
        }
    }

    /// Asserts that a number agrees with the reference within `relative · |want| + absolute`,
    /// and records how far it stood from it.
    ///
    /// # Panics
    /// When the two do not agree, naming the function, the dataset, both figures and the
    /// deviation.
    #[track_caller]
    pub fn close(&self, what: &str, got: f64, want: f64, relative: f64, absolute: f64) {
        let apart = deviation(got, want);
        assert!(
            within(got, want, relative, absolute),
            "{} on {}: {what}: the engine gives {got:e} and {} has {want:e}, a deviation of {apart:e}; allowed {relative:e} relative and {absolute:e} absolute",
            self.function,
            self.dataset,
            self.reference,
        );
        self.write(
            "close",
            what,
            &[
                ("deviation", number(apart)),
                ("relative", number(relative)),
                ("absolute", number(absolute)),
            ],
        );
    }

    /// Asserts that a value is the reference's exactly, and records the comparison: the
    /// check of the functions whose accuracy class is exact, and of counts, labels and
    /// layouts everywhere.
    ///
    /// # Panics
    /// When the two differ.
    #[track_caller]
    pub fn same<T: PartialEq + Debug + ?Sized>(&self, what: &str, got: &T, want: &T) {
        assert!(
            got == want,
            "{} on {}: {what}: the engine gives {got:?} and {} has {want:?}",
            self.function,
            self.dataset,
            self.reference,
        );
        self.write("same", what, &[]);
    }

    /// Records that `count` comparisons, each of which the test has just asserted, gave the
    /// reference's answer exactly: for a test that asks many thousands of questions, which
    /// would otherwise write a line for each. A test that asked none has compared nothing.
    ///
    /// # Panics
    /// When `count` is nought.
    #[track_caller]
    pub fn agreed(&self, what: &str, count: usize) {
        assert!(
            count > 0,
            "{} on {}: {what}: no comparison was made",
            self.function,
            self.dataset
        );
        self.write("same", what, &[("count", count.to_string())]);
    }

    /// Records the outcome of an edge case, which the test has just asserted: `what` is the
    /// case (`every value missing`, `one row`, `no variance`) and `outcome` what the function
    /// does there, in a few words: a value, a warning or an error with its code.
    pub fn edge(&self, what: &str, outcome: &str) {
        self.write("edge", what, &[("outcome", text(outcome))]);
    }

    /// Asserts that a number stands within `bound`, relative, of the reference at a place
    /// where the function is known not to meet the tolerance of its class, and records how
    /// far it stood, the bound and the reason: a limit of the function, stated and measured.
    /// It is no part of the function's largest deviation, which is of the cases where the
    /// class is promised; the record keeps it beside them, so that it is seen and not hidden,
    /// and a function that came to do worse than its stated limit fails here.
    ///
    /// # Panics
    /// When the number stands farther from the reference than `bound`.
    #[track_caller]
    pub fn limit(&self, what: &str, got: f64, want: f64, bound: f64, why: &str) {
        let apart = deviation(got, want);
        assert!(
            within(got, want, bound, 0.0),
            "{} on {}: {what}: the engine gives {got:e} and {} has {want:e}, a deviation of {apart:e}, beyond even the limit of {bound:e} stated for {why}",
            self.function,
            self.dataset,
            self.reference,
        );
        self.write(
            "limit",
            what,
            &[
                ("deviation", number(apart)),
                ("bound", number(bound)),
                ("why", text(why)),
            ],
        );
    }

    fn write(&self, kind: &str, what: &str, more: &[(&str, String)]) {
        let mut line = format!(
            "{{\"function\": {}, \"reference\": {}, \"dataset\": {}, \"kind\": {}, \"what\": {}",
            text(&self.function),
            text(&self.reference),
            text(&self.dataset),
            text(kind),
            text(what),
        );
        for (name, value) in more {
            let _ = write!(line, ", {}: {value}", text(name));
        }
        line.push('}');
        record(&line);
    }
}

/// A number as the record keeps it: text, in the shortest form that reads back to the same
/// number, since JSON has no infinity.
fn number(value: f64) -> String {
    text(&format!("{value:e}"))
}

/// A JSON string.
fn text(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The file of this test program, opened at its first line: `None` when no folder is named.
static FILE: Mutex<Option<Option<File>>> = Mutex::new(None);

/// The name of this test program's file: its package and its own name without the hash Cargo
/// adds, so that the file is the same from one build to the next.
pub fn file_name(package: &str, program: &str) -> String {
    let stem = match program.rsplit_once('-') {
        Some((stem, hash)) if hash.len() == 16 && hash.chars().all(|c| c.is_ascii_hexdigit()) => {
            stem
        }
        _ => program,
    };
    format!("{package}__{stem}.jsonl")
}

fn open() -> Option<File> {
    let folder = PathBuf::from(std::env::var_os(FOLDER)?);
    std::fs::create_dir_all(&folder).ok()?;
    // Cargo gives a test program its package's name; a program run outside Cargo has none.
    let package = std::env::var("CARGO_PKG_NAME").unwrap_or_else(|_| "unknown".to_string());
    // The recorder's own tests and the example above compare made-up figures: they are no
    // part of the record.
    if package == env!("CARGO_PKG_NAME") {
        return None;
    }
    let program = std::env::current_exe().ok()?;
    let program = program.file_stem()?.to_string_lossy().to_string();
    File::create(folder.join(file_name(&package, &program))).ok()
}

fn record(line: &str) {
    // A test that failed while holding the lock has already failed; the lines go on.
    let mut file = FILE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(file) = file.get_or_insert_with(open) {
        let _ = writeln!(file, "{line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_deviation_is_relative_and_absolute_at_nought() {
        assert_eq!(deviation(1.5, 1.0), 0.5);
        assert_eq!(deviation(-1.0, 1.0), 2.0);
        assert_eq!(deviation(1e-9, 0.0), 1e-9);
        assert_eq!(deviation(0.0, 0.0), 0.0);
        assert_eq!(deviation(f64::NAN, f64::NAN), 0.0);
        assert_eq!(deviation(f64::NAN, 1.0), f64::INFINITY);
        assert_eq!(deviation(1.0, f64::NAN), f64::INFINITY);
        assert_eq!(deviation(f64::INFINITY, f64::INFINITY), 0.0);
        assert_eq!(deviation(f64::INFINITY, f64::NEG_INFINITY), f64::INFINITY);
        assert_eq!(deviation(1.0, f64::INFINITY), f64::INFINITY);
    }

    #[test]
    fn agreement_is_within_the_relative_and_the_absolute_tolerance() {
        assert!(within(1.0 + 1e-9, 1.0, 1e-8, 0.0));
        assert!(!within(1.0 + 1e-7, 1.0, 1e-8, 0.0));
        assert!(within(1e-12, 0.0, 1e-8, 1e-10));
        assert!(!within(1e-9, 0.0, 1e-8, 1e-10));
        assert!(within(f64::NAN, f64::NAN, 0.0, 0.0));
        assert!(!within(f64::NAN, 0.0, 1.0, 1.0));
        assert!(within(f64::NEG_INFINITY, f64::NEG_INFINITY, 0.0, 0.0));
        assert!(!within(f64::INFINITY, 1e308, 1.0, 1.0));
    }

    #[test]
    fn a_comparison_that_agrees_passes_and_one_that_does_not_names_everything() {
        let check = check("mean", "descriptive.json", "wages");
        check.close("mean of wage", 27.3695, 27.3695, 1e-12, 0.0);
        check.same("rows", &18_412, &18_412);
        check.agreed("every question", 620_000);
        assert!(std::panic::catch_unwind(|| check.agreed("no question", 0)).is_err());
        check.on("all_na.csv").edge("every value missing", "NA");
        check.limit("far tail", 1.0 + 1e-9, 1.0, 1e-8, "a known limit");
        let failed = std::panic::catch_unwind(|| {
            check.limit("far tail", 1.0 + 1e-6, 1.0, 1e-8, "a known limit");
        })
        .unwrap_err();
        assert!(
            failed
                .downcast_ref::<String>()
                .unwrap()
                .contains("beyond even the limit of 1e-8 stated for a known limit")
        );
        let failed = std::panic::catch_unwind(|| {
            check.close("mean of wage", 27.37, 27.3695, 1e-12, 0.0);
        })
        .unwrap_err();
        let message = failed.downcast_ref::<String>().unwrap();
        for part in [
            "mean on wages",
            "mean of wage",
            "descriptive.json",
            "2.737e1",
        ] {
            assert!(message.contains(part), "{message}");
        }
        let failed = std::panic::catch_unwind(|| check.same("rows", "a", "b")).unwrap_err();
        assert!(
            failed
                .downcast_ref::<String>()
                .unwrap()
                .contains("the engine gives \"a\" and descriptive.json has \"b\"")
        );
    }

    #[test]
    fn text_and_numbers_are_written_as_json() {
        assert_eq!(text("a \"b\"\\\n\u{1}"), "\"a \\\"b\\\"\\\\\\n\\u0001\"");
        assert_eq!(number(0.0), "\"0e0\"");
        assert_eq!(number(3.25e-13), "\"3.25e-13\"");
        assert_eq!(number(f64::INFINITY), "\"inf\"");
        assert_eq!("3.25e-13".parse::<f64>().unwrap(), 3.25e-13);
        assert_eq!("inf".parse::<f64>().unwrap(), f64::INFINITY);
    }

    #[test]
    fn a_program_has_one_file_whatever_its_build() {
        assert_eq!(
            file_name("zeff-stats", "fisher-4a0b62e98af6661c"),
            "zeff-stats__fisher.jsonl"
        );
        assert_eq!(
            file_name("zeff-stats", "zeff_stats-0123456789abcdef"),
            "zeff-stats__zeff_stats.jsonl"
        );
        // A name with a hyphen of its own, and one with no hash.
        assert_eq!(file_name("p", "two-sample"), "p__two-sample.jsonl");
        assert_eq!(file_name("p", "plain"), "p__plain.jsonl");
    }
}
