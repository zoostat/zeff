//! Two runs of one project at the same time (release 0.11.0, step 39d, found while the example
//! studies were written): a folder that both need, `output/` or `.zeff/`, is made by one of
//! them, and the other, which looked for it a moment before, must not take that as a failure.
//! Before this step a run could stop with Z0707, "`output/` could not be created (File
//! exists)", in about half of the tries.
//!
//! The moment is made here by a file system that does not see a folder until an attempt to
//! create it has failed: what a run finds when the other run makes the folder between its
//! look and its attempt. A last test lets many threads make one folder of the real disk.

use std::cell::Cell;
use std::io;
use std::path::{Path, PathBuf};
use zeff_engine::fs::{FileInfo, FileSystem, MemoryFileSystem, StdFileSystem};
use zeff_engine::project::Project;
use zeff_engine::run::{RunOptions, run_script_with};
use zeff_engine::run_record::{Build, Record, keep};

/// The files of `disk`, with one folder that another program has just made: it is there, but
/// a look does not find it until an attempt to create it has been refused.
struct Late<'a> {
    disk: &'a MemoryFileSystem,
    late: PathBuf,
    tried: Cell<bool>,
}

impl<'a> Late<'a> {
    fn new(disk: &'a MemoryFileSystem, late: &str) -> Self {
        Late {
            disk,
            late: PathBuf::from(late),
            tried: Cell::new(false),
        }
    }
}

impl FileSystem for Late<'_> {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        self.disk.read(path)
    }
    fn metadata(&self, path: &Path) -> io::Result<FileInfo> {
        self.disk.metadata(path)
    }
    fn list(&self, dir: &Path) -> io::Result<Vec<String>> {
        self.disk.list(dir)
    }
    fn is_file(&self, path: &Path) -> bool {
        self.disk.is_file(path)
    }
    fn is_dir(&self, path: &Path) -> bool {
        if path == self.late && !self.tried.get() {
            return false;
        }
        self.disk.is_dir(path)
    }
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        self.disk.canonicalize(path)
    }
    fn create_dir(&self, path: &Path) -> io::Result<()> {
        if path == self.late {
            self.tried.set(true);
        }
        self.disk.create_dir(path)
    }
    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.disk.write(path, bytes)
    }
    fn remove_dir_all(&self, path: &Path) -> io::Result<()> {
        self.disk.remove_dir_all(path)
    }
    fn remove_file(&self, path: &Path) -> io::Result<()> {
        self.disk.remove_file(path)
    }
    fn now(&self) -> Option<i64> {
        self.disk.now()
    }
}

fn a_project() -> (MemoryFileSystem, Project) {
    let fs = MemoryFileSystem::new();
    fs.add_file(
        "/p/zeff.toml",
        format!(
            "[project]\nname = \"p\"\nzeff = \"{}\"\nedition = \"preview\"\n",
            zeff_engine::VERSION
        ),
    );
    // 22 November 2026, 14:03:22, as microseconds.
    fs.set_clock(1_795_356_202_000_000);
    let project = Project::open(&fs, Path::new("/p")).expect("the project opens");
    (fs, project)
}

#[test]
fn a_folder_another_run_has_just_made_is_no_failure() {
    let disk = MemoryFileSystem::new();
    disk.add_dir("/w/output");
    // Creating it is refused, as it is there: what stopped a run before this step.
    let late = Late::new(&disk, "/w/output");
    assert!(!late.is_dir(Path::new("/w/output")));
    assert!(late.create_dir(Path::new("/w/output")).is_err());
    // Making sure of it is not.
    let late = Late::new(&disk, "/w/output");
    late.ensure_dir(Path::new("/w/output")).unwrap();
    assert!(late.tried.get(), "the attempt was made and refused");
    assert!(late.is_dir(Path::new("/w/output")));

    // A folder that is there is left alone, one that is not is made, and a failure that is
    // a failure is still one: no parent, or a file of that name.
    disk.ensure_dir(Path::new("/w/output")).unwrap();
    disk.ensure_dir(Path::new("/w/new")).unwrap();
    assert!(disk.is_dir(Path::new("/w/new")));
    assert!(disk.ensure_dir(Path::new("/w/missing/new")).is_err());
    disk.add_file("/w/a.txt", "a file");
    assert!(disk.ensure_dir(Path::new("/w/a.txt")).is_err());
}

#[test]
fn a_run_writes_into_an_output_folder_made_since_it_looked() {
    let script = "frame(a = [1, 2]).save(\"output/a.csv\")\n";
    // The folder is not there: the run makes it.
    let (fs, project) = a_project();
    let outcome = run_script_with(
        &fs,
        &project,
        "scripts/main.zeff",
        script,
        &RunOptions::default(),
    );
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert!(fs.is_file(Path::new("/p/output/a.csv")));

    // Another run makes it between this run's look and its attempt.
    let (fs, project) = a_project();
    fs.add_dir("/p/output");
    let late = Late::new(&fs, "/p/output");
    let outcome = run_script_with(
        &late,
        &project,
        "scripts/main.zeff",
        script,
        &RunOptions::default(),
    );
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert!(late.tried.get(), "the attempt was made and refused");
    assert_eq!(
        fs.read_to_string(Path::new("/p/output/a.csv")).unwrap(),
        "a\n1\n2\n"
    );
}

/// The record of a run is kept in a folder of its own. Where another run that began within
/// the same second took the name after it was found free, the next number is taken; and the
/// folders above, `.zeff/` and `.zeff/runs/`, are shared.
#[test]
fn a_record_takes_the_next_number_when_its_name_was_taken_since_it_looked() {
    let record_of = |fs: &dyn FileSystem, project: &Project| {
        let text = "print(1)\n";
        let options = RunOptions::default();
        let outcome = run_script_with(fs, project, "scripts/main.zeff", text, &options);
        Record::of(
            fs,
            project,
            "scripts/main.zeff",
            text,
            &outcome,
            &options,
            Build {
                version: "0.11.0".to_string(),
                build: "source".to_string(),
                target: None,
                commit: None,
                toolchain: None,
                launcher: None,
            },
            zeff_engine::registry::registry().expect("the registry builds"),
        )
    };
    let (fs, project) = a_project();
    let mut first = record_of(&fs, &project);
    let name = keep(&fs, &project.root, &mut first).unwrap();
    assert_eq!(name, ".zeff/runs/2026-11-22T14-03-22");
    // The second run does not see the first one's folder until its own attempt is refused.
    let late = Late::new(&fs, "/p/.zeff/runs/2026-11-22T14-03-22");
    let mut second = record_of(&fs, &project);
    assert_eq!(
        keep(&late, &project.root, &mut second).unwrap(),
        ".zeff/runs/2026-11-22T14-03-22-2"
    );
    assert!(late.tried.get(), "the attempt was made and refused");
    assert_eq!(second.id, "2026-11-22T14-03-22-2");

    // `.zeff/runs/` made by the other run since it was looked for.
    let (fs, project) = a_project();
    fs.add_dir("/p/.zeff/runs");
    let late = Late::new(&fs, "/p/.zeff/runs");
    let mut record = record_of(&fs, &project);
    assert_eq!(
        keep(&late, &project.root, &mut record).unwrap(),
        ".zeff/runs/2026-11-22T14-03-22"
    );
    assert!(late.tried.get());
}

/// On the real disk: eight threads make sure of one new folder at once, two hundred times
/// over, and none of them fails.
#[test]
fn many_threads_make_one_folder_of_the_disk() {
    let home = tempfile::tempdir().expect("a temporary folder");
    for round in 0..200 {
        let folder = home.path().join(format!("output-{round}"));
        let results: Vec<io::Result<()>> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..8)
                .map(|_| scope.spawn(|| StdFileSystem.ensure_dir(&folder)))
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().expect("the thread ends"))
                .collect()
        });
        for result in results {
            assert!(result.is_ok(), "round {round}: {result:?}");
        }
        assert!(folder.is_dir());
    }
}
