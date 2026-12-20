//! A fresh run and the room of the cache (Engine and Project Specification, section 8.3,
//! point 7, and section 8.7, "Hashing"; open decision #422; release 0.11.0, step 30c).
//!
//! `zeff run --fresh` takes nothing that earlier runs kept: it hashes every file again, reads
//! its columns again, parses every import again, and leaves the cache as a first run leaves
//! it. And a run that is given a limit keeps the cache within it: what no run has used for
//! the longest time goes first, the copies of the import cache counted with the results, and
//! what went is computed again when it is next asked for.

use std::cell::RefCell;
use std::io;
use std::path::{Path, PathBuf};
use zeff_engine::VERSION;
use zeff_engine::fs::{Bytes, Copies, FileInfo, FileSystem, MemoryFileSystem};
use zeff_engine::project::Project;
use zeff_engine::run::{Outcome, ResultUse, RunOptions, run_script_with};

const WAGES: &str = "id,wage,educ\n1,10.5,12\n2,12.0,14\n3,,16\n4,20.0,18\n5,15.5,16\n6,9.0,10\n";
/// Other wages in a file of the same length.
const OTHER_WAGES: &str =
    "id,wage,educ\n1,10.5,12\n2,12.0,14\n3,,16\n4,24.0,18\n5,15.5,16\n6,9.0,10\n";
/// The same file with the wage under another name.
const RENAMED: &str = "id,paid,educ\n1,10.5,12\n2,12.0,14\n3,,16\n4,20.0,18\n5,15.5,16\n6,9.0,10\n";

const FIT: &str = "let w = import(\"data/wages.csv\")\n\
let rich = w.where(wage > 10)\n\
let fit = rich.reg(wage ~ educ)\n\
print(fit.coef(educ))\n\
print(fit)\n";
const MEANS: &str = "let w = import(\"data/wages.csv\")\n\
let schooled = w.where(educ > 11)\n\
print(schooled.aggregate(mean_wage = mean(wage)))\n";
const COUNTS: &str = "let hours = import(\"data/hours.csv\")\n\
let long = hours.where(hours > 30)\n\
print(long)\n";

/// The files of a project in memory, keeping working copies, with a note of every file
/// read, written and removed.
struct Watched {
    files: MemoryFileSystem,
    /// `r`, `w` or `x`, and the path.
    log: RefCell<Vec<(char, String)>>,
}

impl Watched {
    fn note(&self, what: char, path: &Path) {
        self.log
            .borrow_mut()
            .push((what, path.to_string_lossy().into_owned()));
    }
}

impl FileSystem for Watched {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        let bytes = self.files.read(path)?;
        self.note('r', path);
        Ok(bytes)
    }
    fn metadata(&self, path: &Path) -> io::Result<FileInfo> {
        self.files.metadata(path)
    }
    fn list(&self, dir: &Path) -> io::Result<Vec<String>> {
        self.files.list(dir)
    }
    fn is_file(&self, path: &Path) -> bool {
        self.files.is_file(path)
    }
    fn is_dir(&self, path: &Path) -> bool {
        self.files.is_dir(path)
    }
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        self.files.canonicalize(path)
    }
    fn create_dir(&self, path: &Path) -> io::Result<()> {
        self.files.create_dir(path)
    }
    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.files.write(path, bytes)?;
        self.note('w', path);
        Ok(())
    }
    fn remove_dir_all(&self, path: &Path) -> io::Result<()> {
        self.files.remove_dir_all(path)
    }
    fn remove_file(&self, path: &Path) -> io::Result<()> {
        self.files.remove_file(path)?;
        self.note('x', path);
        Ok(())
    }
    fn copies(&self) -> Copies {
        self.files.copies()
    }
    fn map(&self, path: &Path) -> io::Result<Bytes> {
        self.read(path).map(Bytes::from)
    }
    fn now(&self) -> Option<i64> {
        self.files.now()
    }
}

/// A project that stands from one run to the next, with its cache.
struct Lab {
    fs: Watched,
}

/// A run that keeps every result it may, takes what is kept, and has all the room it wants.
fn keeping() -> RunOptions {
    RunOptions {
        hash_results: true,
        results: Some(ResultUse {
            fresh: false,
            from_us: 0,
        }),
        cache: Some(u64::MAX),
        ..RunOptions::default()
    }
}

/// The same run, fresh.
fn fresh() -> RunOptions {
    RunOptions {
        results: Some(ResultUse {
            fresh: true,
            from_us: 0,
        }),
        ..keeping()
    }
}

/// The same run, with room for `bytes` in its cache.
fn within(bytes: u64) -> RunOptions {
    RunOptions {
        cache: Some(bytes),
        ..keeping()
    }
}

const CACHE: &str = "/p/.zeff/cache";

impl Lab {
    fn new() -> Lab {
        let files = MemoryFileSystem::new();
        files.add_file(
            "/p/zeff.toml",
            format!("[project]\nname = \"p\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\n"),
        );
        files.add_file("/p/data/wages.csv", WAGES);
        files.add_file(
            "/p/data/hours.csv",
            "id,hours\n1,40\n2,35\n3,20\n4,45\n5,30\n6,38\n",
        );
        files.set_clock(1_795_356_202_000_000);
        files.keep_copies();
        Lab {
            fs: Watched {
                files,
                log: RefCell::default(),
            },
        }
    }

    /// Run `text` as the script `name`, and give the run with what it read, wrote and
    /// removed in the data folder and in the folders of the cache.
    fn run(&self, name: &str, text: &str, options: &RunOptions) -> (Outcome, Vec<String>) {
        let project = Project::open(&self.fs, Path::new("/p")).expect("the project opens");
        self.fs.log.borrow_mut().clear();
        let script = format!("scripts/{name}.zeff");
        let outcome = run_script_with(&self.fs, &project, &script, text, options);
        let log = self
            .fs
            .log
            .borrow()
            .iter()
            .filter(|(_, path)| {
                path.starts_with("/p/data/")
                    || path.starts_with("/p/.zeff/cache/imports/")
                    || path.starts_with("/p/.zeff/cache/results/")
            })
            .map(|(what, path)| format!("{what} {path}"))
            .collect();
        (outcome, log)
    }

    /// Which statements of a run of `text` took their result from the cache, as a row of
    /// `c` and `.`, the run having ended well.
    fn row(&self, name: &str, text: &str, options: &RunOptions) -> String {
        let (outcome, _) = self.run(name, text, options);
        assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
        cached(&outcome)
    }

    /// Every file of the import cache and of the result cache, by its path from the cache's
    /// folder, with its bytes.
    fn cache(&self) -> Vec<(String, Vec<u8>)> {
        let mut found = Vec::new();
        for folder in ["imports", "results", "results/tables"] {
            let mut names = self
                .fs
                .list(Path::new(&format!("{CACHE}/{folder}")))
                .unwrap_or_default();
            names.sort();
            for name in names {
                let path = format!("{CACHE}/{folder}/{name}");
                if self.fs.is_file(Path::new(&path)) {
                    let bytes = self.fs.files.read(Path::new(&path)).expect("a file");
                    found.push((format!("{folder}/{name}"), bytes));
                }
            }
        }
        found
    }

    fn names(&self) -> Vec<String> {
        self.cache().into_iter().map(|(name, _)| name).collect()
    }

    /// The bytes the import cache and the result cache hold.
    fn held(&self) -> u64 {
        self.cache()
            .iter()
            .map(|(_, bytes)| bytes.len() as u64)
            .sum()
    }

    /// Put `contents` in the place of a data file, and make every working file that knows
    /// the file by its size and times say that it is as it was: what a program does that
    /// changes a file and puts its times back.
    fn change_unseen(&self, file: &str, contents: &str) {
        let path = format!("/p/{file}");
        let before = self.fs.metadata(Path::new(&path)).expect("the file");
        self.fs.files.add_file(&path, contents);
        let after = self.fs.metadata(Path::new(&path)).expect("the file");
        assert_eq!(before.size, after.size, "the trial needs a file as long");
        let (was, is) = (
            before.modified.expect("a time"),
            after.modified.expect("a time"),
        );
        assert_ne!(was, is);
        let mut doctored = 0;
        for known in [
            "/p/.zeff/cache/hashes.json",
            "/p/.zeff/schemas/schemas.json",
        ] {
            let text = self
                .fs
                .files
                .read_to_string(Path::new(known))
                .expect("the working file");
            let size = format!("\"size\": {}, \"modified\": ", before.size);
            let old = format!("{size}{was}");
            if text.contains(&old) {
                doctored += 1;
                // The time of the last change too, which the kept hashes go by where the
                // file system keeps one (open decision #231, L8), as this one does.
                let changed = |info: &FileInfo| {
                    let time = info.changed.map_or("null".to_string(), |t| t.to_string());
                    format!("\"changed\": {time}")
                };
                let text = text
                    .replace(&old, &format!("{size}{is}"))
                    .replace(&changed(&before), &changed(&after));
                self.fs.files.add_file(known, text);
            }
        }
        assert_eq!(doctored, 2, "both working files knew the file");
    }
}

fn cached(outcome: &Outcome) -> String {
    outcome
        .output
        .statements
        .iter()
        .map(|statement| if statement.cached { 'c' } else { '.' })
        .collect()
}

/// The work of a run on its files, from its log: every read in order, and the files it
/// wrote. A fresh run empties the small file of a table before it writes the table again,
/// which a first run has no small file to do to, so the writes are told file by file.
fn work(log: &[String]) -> (Vec<&String>, std::collections::BTreeSet<&String>) {
    (
        log.iter().filter(|line| line.starts_with("r ")).collect(),
        log.iter().filter(|line| line.starts_with("w ")).collect(),
    )
}

/// The names of the cache's files that are in `all` and not in `but`.
fn only_in(all: &[String], but: &[String]) -> Vec<String> {
    all.iter()
        .filter(|name| !but.contains(name))
        .cloned()
        .collect()
}

#[test]
fn a_fresh_run_reads_writes_and_leaves_what_a_first_run_does() {
    let lab = Lab::new();
    let (first, first_log) = lab.run("fit", FIT, &keeping());
    assert_eq!(first.exit_code, 0, "{}", first.output.stderr);
    let after_first = lab.cache();
    assert!(
        first_log.contains(&"r /p/data/wages.csv".to_string()),
        "{first_log:?}"
    );
    // A second run reads the copy and the kept results, and the data file not at all: its
    // hash is taken on the word of its size and times.
    let (second, second_log) = lab.run("fit", FIT, &keeping());
    assert_eq!(cached(&second), ".cccc");
    assert_eq!(second.output.stdout, first.output.stdout);
    assert!(
        !second_log.iter().any(|line| line.contains("/p/data/")),
        "{second_log:?}"
    );
    assert!(
        second_log.iter().all(|line| line.starts_with("r ")),
        "{second_log:?}"
    );
    // A fresh run does what the first run did, read for read and write for write, and takes
    // nothing: no file of the cache is read.
    let (again, fresh_log) = lab.run("fit", FIT, &fresh());
    assert_eq!(cached(&again), ".....");
    assert_eq!(again.output.stdout, first.output.stdout);
    assert_eq!(work(&fresh_log), work(&first_log));
    assert!(
        !fresh_log
            .iter()
            .any(|line| line.starts_with("r /p/.zeff/cache/")),
        "{fresh_log:?}"
    );
    // The cache is the first run's: the same files, the tables and the copy byte for byte,
    // and the entries too but for the small files that hold a file's times.
    let after_fresh = lab.cache();
    assert_eq!(
        after_fresh.iter().map(|(n, _)| n).collect::<Vec<_>>(),
        after_first.iter().map(|(n, _)| n).collect::<Vec<_>>()
    );
    for ((name, now), (_, then)) in after_fresh.iter().zip(&after_first) {
        let times_only = name.starts_with("imports/") || name.starts_with("results/tables/");
        if !(times_only && name.ends_with(".json")) {
            assert_eq!(now, then, "{name}");
        }
    }
    // And the next run takes what the fresh run kept.
    assert_eq!(lab.row("fit", FIT, &keeping()), ".cccc");
}

#[test]
fn a_fresh_run_serves_a_second_import_of_the_run_from_the_copy_it_wrote() {
    let twice = "let a = import(\"data/wages.csv\")\nlet b = import(\"data/wages.csv\")\n\
print(a.n_rows() + b.n_rows())\n";
    let lab = Lab::new();
    let (first, first_log) = lab.run("twice", twice, &keeping());
    assert_eq!(first.exit_code, 0, "{}", first.output.stderr);
    let (again, fresh_log) = lab.run("twice", twice, &fresh());
    assert_eq!(again.output.stdout, first.output.stdout);
    assert_eq!(work(&fresh_log), work(&first_log));
    // The copy was written once and read once, by the second import.
    let copies = |what: &str| {
        fresh_log
            .iter()
            .filter(|line| line.starts_with(what) && line.ends_with(".arrow"))
            .count()
    };
    assert_eq!(
        (
            copies("w /p/.zeff/cache/imports/"),
            copies("r /p/.zeff/cache/imports/")
        ),
        (1, 1),
        "{fresh_log:?}"
    );
}

#[test]
fn a_fresh_run_finds_the_change_that_a_kept_hash_hides() {
    let lab = Lab::new();
    let (first, _) = lab.run("fit", FIT, &keeping());
    assert_eq!(first.exit_code, 0, "{}", first.output.stderr);
    // What a run of the other file prints, from a project that never held the first.
    let other = Lab::new();
    other.fs.files.add_file("/p/data/wages.csv", OTHER_WAGES);
    let (wanted, _) = other.run("fit", FIT, &keeping());
    assert_ne!(wanted.output.stdout, first.output.stdout);

    lab.change_unseen("data/wages.csv", OTHER_WAGES);
    // A run that goes by the size and the times takes the file for the one it was: this is
    // what section 8.7 accepts of a file whose times were put back, and what `--fresh` is
    // for.
    let (stale, _) = lab.run("fit", FIT, &keeping());
    assert_eq!(cached(&stale), ".cccc");
    assert_eq!(stale.output.stdout, first.output.stdout);
    // A fresh run hashes the file, and prints what the file holds.
    let (found, _) = lab.run("fit", FIT, &fresh());
    assert_eq!(found.exit_code, 0, "{}", found.output.stderr);
    assert_eq!(cached(&found), ".....");
    assert_eq!(found.output.stdout, wanted.output.stdout);
    // The hash it kept is the file's, and the runs after it stand on that.
    let (next, next_log) = lab.run("fit", FIT, &keeping());
    assert_eq!(cached(&next), ".cccc");
    assert_eq!(next.output.stdout, wanted.output.stdout);
    assert!(
        !next_log.iter().any(|line| line.contains("/p/data/")),
        "{next_log:?}"
    );
}

#[test]
fn a_fresh_run_reads_the_columns_of_a_file_again() {
    let lab = Lab::new();
    let (first, _) = lab.run("fit", FIT, &keeping());
    assert_eq!(first.exit_code, 0, "{}", first.output.stderr);
    lab.change_unseen("data/wages.csv", RENAMED);
    // By the size and the times the file still has a `wage`.
    let (stale, _) = lab.run("fit", FIT, &keeping());
    assert_eq!(stale.exit_code, 0, "{}", stale.output.stderr);
    assert_eq!(stale.output.stdout, first.output.stdout);
    // A fresh run reads the columns, and stops at the check on the one that is gone.
    let (found, log) = lab.run("fit", FIT, &fresh());
    assert_ne!(found.exit_code, 0);
    assert!(
        found.output.stderr.contains("wage") && found.output.stdout.is_empty(),
        "{}",
        found.output.stderr
    );
    assert!(log.contains(&"r /p/data/wages.csv".to_string()), "{log:?}");
}

#[test]
fn what_one_script_alone_used_goes_when_the_cache_must_fit_and_is_computed_again() {
    // What a project holds in which only the means were ever run.
    let alone = Lab::new();
    assert_eq!(alone.row("means", MEANS, &keeping()), "...");
    let of_means = alone.names();

    let lab = Lab::new();
    let (first, _) = lab.run("fit", FIT, &keeping());
    assert_eq!(first.exit_code, 0, "{}", first.output.stderr);
    assert_eq!(lab.row("means", MEANS, &keeping()), "...");
    let both = lab.names();
    assert!(only_in(&both, &of_means).len() >= 5, "{both:?}");
    // With room for nothing, a run of the means keeps what it used itself and no more: the
    // cache is that of the project that never ran the fit.
    let (run, log) = lab.run("means", MEANS, &within(0));
    assert_eq!(cached(&run), ".cc");
    assert_eq!(lab.names(), of_means);
    let mut removed: Vec<String> = log
        .iter()
        .filter_map(|line| line.strip_prefix("x /p/.zeff/cache/"))
        .map(str::to_string)
        .collect();
    removed.sort();
    assert_eq!(removed, only_in(&both, &of_means));
    // The fit is computed again, prints what it printed, and is kept again.
    let (again, _) = lab.run("fit", FIT, &keeping());
    assert_eq!(cached(&again), ".....");
    assert_eq!(again.output.stdout, first.output.stdout);
    assert_eq!(lab.names(), both);
    assert_eq!(lab.row("fit", FIT, &keeping()), ".cccc");
}

#[test]
fn the_least_recently_used_go_first_and_no_more_than_the_limit_asks() {
    // What each script keeps, from projects that ran one alone.
    let kept_by = |name: &str, text: &str| {
        let alone = Lab::new();
        alone.row(name, text, &keeping());
        alone.names()
    };
    let (of_fit, of_means, of_counts) = (
        kept_by("fit", FIT),
        kept_by("means", MEANS),
        kept_by("counts", COUNTS),
    );
    let lab = Lab::new();
    // Used in this order: the means, then the counts, then the fit. The fit ran first of
    // all, and its second run is what counts. The copy of the wages, which the means read
    // too, was last used by the fit.
    lab.row("fit", FIT, &keeping());
    lab.row("means", MEANS, &keeping());
    lab.row("counts", COUNTS, &keeping());
    assert_eq!(lab.row("fit", FIT, &keeping()), ".cccc");
    let all = lab.cache();
    let held = lab.held();
    let size_of = |name: &str| -> u64 {
        all.iter()
            .filter(|(file, _)| file == name)
            .map(|(_, bytes)| bytes.len() as u64)
            .sum()
    };
    // The order in which the files of the cache may go: those of the means alone, then
    // those of the counts alone, and those of the fit never, for it is still wanted.
    let age = |name: &String| {
        if of_fit.contains(name) {
            2
        } else if of_counts.contains(name) {
            1
        } else {
            assert!(of_means.contains(name), "{name}");
            0
        }
    };
    // A run that uses nothing of the cache and has room for a byte less than is held
    // brings it to nine tenths of that room, and no further.
    let nothing = "print(1 + 1)\n";
    let room = held - 1;
    let ran = RunOptions {
        results: None,
        ..within(room)
    };
    let (_, log) = lab.run("nothing", nothing, &ran);
    let removed: Vec<String> = log
        .iter()
        .filter_map(|line| line.strip_prefix("x /p/.zeff/cache/"))
        .map(str::to_string)
        .collect();
    assert!(!removed.is_empty());
    let ages: Vec<u8> = removed.iter().map(age).collect();
    assert!(ages.is_sorted(), "{removed:?}");
    assert!(!ages.contains(&2), "{removed:?}");
    assert_eq!(
        only_in(&lab.names(), &removed).len(),
        all.len() - removed.len()
    );
    // Enough went, and with the files of the item that went last it was not yet enough.
    let enough = room - room / 10;
    let left = lab.held();
    assert!(left <= enough, "{left} against {enough}");
    let last_item = removed
        .last()
        .and_then(|file| file.rsplit_once('.'))
        .map(|(item, _)| item.to_string())
        .expect("a file with an ending");
    let of_the_last: u64 = removed
        .iter()
        .filter(|file| file.starts_with(&last_item))
        .map(|file| size_of(file))
        .sum();
    assert!(left + of_the_last > enough, "{removed:?}");
    // With room for nothing but what is wanted, everything else goes, the means first.
    let (_, log) = lab.run("fit", FIT, &within(0));
    let then: Vec<u8> = log
        .iter()
        .filter_map(|line| line.strip_prefix("x /p/.zeff/cache/"))
        .map(|file| age(&file.to_string()))
        .collect();
    assert!(then.is_sorted() && !then.contains(&2), "{then:?}");
    assert_eq!(lab.names(), of_fit);
    // The fit is still taken whole from the cache.
    assert_eq!(lab.row("fit", FIT, &keeping()), ".cccc");
}

#[test]
fn a_table_that_was_in_place_is_used_by_the_run_that_keeps_a_result_on_it() {
    let lab = Lab::new();
    lab.row("fit", FIT, &keeping());
    // Another statement that gives the rows the fit's second statement gave: its result is
    // kept on the table that is there, and the run has room for nothing it did not use.
    let same_rows = "let w = import(\"data/wages.csv\")\nlet well_paid = w.where(wage > 10)\n";
    let tables = |lab: &Lab| -> Vec<String> {
        lab.names()
            .into_iter()
            .filter(|name| name.starts_with("results/tables/") && name.ends_with(".arrow"))
            .collect()
    };
    let before = tables(&lab);
    assert_eq!(lab.row("rows", same_rows, &within(0)), "..");
    let left = tables(&lab);
    assert_eq!(left.len(), 1, "{left:?}");
    assert!(
        before.contains(&left[0]),
        "the table was in place: {left:?}"
    );
    assert_eq!(lab.row("rows", same_rows, &keeping()), ".c");
}

#[test]
fn a_result_whose_table_went_is_computed_again_and_its_table_kept_again() {
    let lab = Lab::new();
    let (first, _) = lab.run("fit", FIT, &keeping());
    assert_eq!(first.exit_code, 0, "{}", first.output.stderr);
    let whole = lab.cache();
    let tables: Vec<&String> = whole
        .iter()
        .map(|(name, _)| name)
        .filter(|name| name.starts_with("results/tables/") && name.ends_with(".arrow"))
        .collect();
    assert!(!tables.is_empty());
    for table in &tables {
        lab.fs
            .files
            .remove_file(Path::new(&format!("{CACHE}/{table}")))
            .expect("the table is removed");
    }
    let (again, _) = lab.run("fit", FIT, &keeping());
    assert_eq!(again.exit_code, 0, "{}", again.output.stderr);
    assert_eq!(again.output.stdout, first.output.stdout);
    // Every statement that kept a table is computed, and those that kept none are taken.
    assert!(cached(&again).contains('.') && cached(&again) != ".....");
    assert_eq!(
        lab.names(),
        whole.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>()
    );
    assert_eq!(lab.row("fit", FIT, &keeping()), ".cccc");
}

#[test]
fn a_run_with_no_limit_leaves_the_cache_and_keeps_no_note_of_uses() {
    let lab = Lab::new();
    let unbounded = RunOptions {
        cache: None,
        ..keeping()
    };
    lab.row("fit", FIT, &unbounded);
    assert!(!lab.fs.is_file(Path::new("/p/.zeff/cache/room.json")));
    assert!(!lab.fs.is_dir(Path::new("/p/.zeff/cache/uses")));
    lab.row("fit", FIT, &keeping());
    assert!(lab.fs.is_file(Path::new("/p/.zeff/cache/room.json")));
    assert!(lab.fs.is_file(Path::new("/p/.zeff/cache/uses/1.json")));
}
