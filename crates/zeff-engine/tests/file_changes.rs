//! Files and folders from a script (release 0.12.0, step 13a; open decision #393, points 1, 2
//! and 4; Engine and Project Specification, section 2): what a function asks of the engine to
//! list a folder, to say whether a path is there, and to move, copy or remove a file or a
//! folder or make a folder.
//!
//! Every case is asked of the same project twice: on the file system kept in memory, which
//! is the one the browser's engine keeps its project in, and in a real folder. The two must
//! answer alike to the letter, and the answers of one are the snapshot. A case is a list of
//! asks put to one run, so that a file the run has read, or has written, is met as one.

use std::path::{Path, PathBuf};
use zeff_core::runtime::{FileChange, Files, Written};
use zeff_diagnostics::{Source, Sources, Span};
use zeff_engine::VERSION;
use zeff_engine::fs::{FileSystem, MemoryFileSystem, StdFileSystem};
use zeff_engine::project::Project;
use zeff_engine::run::{ProjectFiles, run_script};
use zeff_engine::runs::{RunRecord, keep_provisional};

const SCRIPT: &str = "scripts/main.zeff";

/// One thing asked of the files.
#[derive(Debug, Clone, Copy)]
enum Ask {
    List(&'static str, bool),
    Exists(&'static str),
    Make(&'static str),
    Remove(&'static str, bool),
    Copy(&'static str, &'static str, bool),
    Move(&'static str, &'static str, bool),
    /// A file read by the run, as `import` reads one, and a file written, as `save` writes.
    Read(&'static str),
    Write(&'static str),
}

impl Ask {
    /// The ask as a line of a script would write it, and the places of its paths in it.
    fn line(&self) -> (String, Vec<Span>) {
        let quoted = |path: &str| format!("\"{path}\"");
        let (name, paths, more): (&str, Vec<&str>, &str) = match *self {
            Ask::List(path, false) => ("files", vec![path], ""),
            Ask::List(path, true) => ("files", vec![path], ", recursive: true"),
            Ask::Exists(path) => ("exists", vec![path], ""),
            Ask::Make(path) => ("make_folder", vec![path], ""),
            Ask::Remove(path, false) => ("remove", vec![path], ""),
            Ask::Remove(path, true) => ("remove", vec![path], ", recursive: true"),
            Ask::Copy(from, to, false) => ("copy", vec![from, to], ""),
            Ask::Copy(from, to, true) => ("copy", vec![from, to], ", replace: true"),
            Ask::Move(from, to, false) => ("move", vec![from, to], ""),
            Ask::Move(from, to, true) => ("move", vec![from, to], ", replace: true"),
            Ask::Read(path) => ("import", vec![path], ""),
            Ask::Write(path) => ("frame(x = [1]).save", vec![path], ""),
        };
        let mut line = format!("{name}(");
        let mut spans = Vec::new();
        for (i, path) in paths.iter().enumerate() {
            if i > 0 {
                line.push_str(", ");
            }
            let start = line.len();
            line.push_str(&quoted(path));
            spans.push(Span::new(start, line.len()));
        }
        line.push_str(more);
        line.push_str(")\n");
        (line, spans)
    }
}

fn put(fs: &dyn FileSystem, path: &Path, bytes: &[u8]) {
    let mut above = Vec::new();
    let mut folder = path.parent().map(Path::to_path_buf);
    while let Some(probe) = folder {
        if fs.is_dir(&probe) {
            break;
        }
        above.push(probe.clone());
        folder = probe.parent().map(Path::to_path_buf);
    }
    for folder in above.iter().rev() {
        fs.ensure_dir(folder).expect("a folder is made");
    }
    fs.write(path, bytes).expect("a file is written");
}

/// The project every case begins from, under `base`: the project in `base/p`, and a data
/// root beside it.
fn build(fs: &dyn FileSystem, base: &Path) -> Project {
    let p = base.join("p");
    let file = |path: &str, text: &str| put(fs, &p.join(path), text.as_bytes());
    file(
        "zeff.toml",
        &format!(
            "[project]\nname = \"p\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\nwritable = [\"results\"]\n\n[data]\nlfs = {{ path = \"../roots/lfs\" }}\nold = {{ path = \"../roots/old\" }}\n"
        ),
    );
    file("zeff.lock", "# the lock\n");
    file("scripts/main.zeff", "1\n");
    file("functions/tools.zeff", "");
    file("data/wages.csv", "id,wage\n1,23.4\n2,19.0\n");
    // Names whose order by code point is not the order of a dictionary.
    file("data/Zebra.csv", "a\n1\n");
    file("data/apple.csv", "a\n1\n2\n");
    file("data/_notes.txt", "notes\n");
    file("data/10.csv", "a\n10\n");
    file("data/9.csv", "a\n9\n");
    // `raw.csv` sorts before `raw/a.csv` as a whole path, and after it name by name.
    file("data/raw.csv", "a\n1\n2\n3\n");
    file("data/raw/a.csv", "a\n1\n");
    file("data/raw/deep/b.csv", "b\n2\n");
    // Another project inside this one.
    file(
        "data/inner/zeff.toml",
        &format!("[project]\nname = \"inner\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\n"),
    );
    file("data/inner/x.csv", "x\n1\n");
    // A name with an accent, stored as one letter.
    file("data/caf\u{e9}.csv", "c\n1\n");
    file("output/theirs/zeff.toml", "[project]\n");
    file("output/theirs/y.csv", "y\n1\n");
    // What the engine and Zemp keep for themselves.
    file(".zeff/cache/kept.bin", "kept");
    file(".zemp/state.json", "{}\n");
    file("output/old.csv", "old\n1\n");
    file("output/tables/t1.csv", "t\n1\n");
    file("output/tables/deep/t2.csv", "t\n2\n");
    fs.ensure_dir(&p.join("output/empty")).expect("a folder");
    fs.ensure_dir(&p.join("output/nest")).expect("a folder");
    fs.ensure_dir(&p.join("output/nest/inner"))
        .expect("a folder");
    file("results/r.csv", "r\n1\n");
    put(fs, &base.join("roots/lfs/big.csv"), b"big\n1\n2\n3\n");
    put(fs, &base.join("roots/lfs/sub/more.csv"), b"more\n");
    // In a data root a `zeff.toml` is a file like any other.
    put(fs, &base.join("roots/old/proj/zeff.toml"), b"[project]\n");
    put(fs, &base.join("roots/old/plain.csv"), b"p\n");
    Project::open(fs, &p).expect("the project opens")
}

/// The first eight digits of a hash, or a dash where there is none.
fn short(hash: Option<&String>) -> String {
    hash.map_or_else(|| "-".to_string(), |hash| hash[..8].to_string())
}

/// What the files answer to each ask of `asks`, put in order to one run of the project.
fn answers(fs: &dyn FileSystem, base: &Path, asks: &[Ask]) -> String {
    let project = build(fs, base);
    let files = ProjectFiles::new(fs, &project);
    let mut out = String::new();
    for ask in asks {
        let (line, spans) = ask.line();
        out.push_str(&format!("> {line}"));
        let at = |i: usize, path: &'static str| Written {
            path,
            span: spans[i],
        };
        let answer: Result<String, _> = match *ask {
            Ask::List(path, recursive) => {
                files.list(path, recursive, spans[0], SCRIPT).map(|listed| {
                    let mut text = String::new();
                    for entry in &listed {
                        text.push_str(&match entry.size {
                            _ if entry.folder => format!("  {}/\n", entry.path),
                            Some(size) => format!("  {}  {size} bytes\n", entry.path),
                            None => format!("  {}  size unknown\n", entry.path),
                        });
                    }
                    text
                })
            }
            Ask::Exists(path) => files
                .exists(path, spans[0], SCRIPT)
                .map(|there| format!("  {there}\n")),
            Ask::Make(path) => files
                .change(FileChange::MakeFolder { path: at(0, path) }, SCRIPT)
                .map(|()| String::new()),
            Ask::Remove(path, recursive) => files
                .change(
                    FileChange::Remove {
                        path: at(0, path),
                        recursive,
                    },
                    SCRIPT,
                )
                .map(|()| String::new()),
            Ask::Copy(from, to, replace) => files
                .change(
                    FileChange::Copy {
                        from: at(0, from),
                        to: at(1, to),
                        replace,
                    },
                    SCRIPT,
                )
                .map(|()| String::new()),
            Ask::Move(from, to, replace) => files
                .change(
                    FileChange::Move {
                        from: at(0, from),
                        to: at(1, to),
                        replace,
                    },
                    SCRIPT,
                )
                .map(|()| String::new()),
            Ask::Read(path) => files
                .read(path, spans[0], SCRIPT)
                .map(|bytes| format!("  read, {} bytes\n", bytes.len())),
            Ask::Write(path) => files
                .write(path, b"x\n1\n", spans[0], SCRIPT)
                .map(|()| "  written\n".to_string()),
        };
        match answer {
            Ok(text) => out.push_str(&text),
            Err(refusal) => {
                let mut sources = Sources::new();
                sources.add(Source::new(SCRIPT, line.as_str()));
                let text = refusal.render(&sources);
                out.push_str(&text);
                if !text.ends_with('\n') {
                    out.push('\n');
                }
            }
        }
    }
    let changing = asks.iter().any(|ask| {
        matches!(
            ask,
            Ask::Make(_) | Ask::Remove(..) | Ask::Copy(..) | Ask::Move(..)
        )
    });
    if changing {
        let seen = files.seen.borrow();
        out.push_str("changes kept:\n");
        for change in &seen.changes {
            out.push_str(&format!(
                "  {} {}{}  before {}  after {}{}\n",
                change.what,
                change.path,
                change
                    .to
                    .as_ref()
                    .map_or_else(String::new, |to| format!(" -> {to}")),
                short(change.before.as_ref()),
                short(change.after.as_ref()),
                if change.earlier {
                    "  there before the run"
                } else {
                    ""
                }
            ));
        }
        out.push_str(&format!(
            "written by the run: {}\n",
            seen.written.join(", ")
        ));
        // A hash is kept for each file the run wrote that is still there, and for no other.
        let mut written = seen.written.clone();
        written.sort();
        let hashed: Vec<String> = seen.hashes_written.keys().cloned().collect();
        assert_eq!(written, hashed);
        drop(seen);
        // Where scripts write, and the data, as they stand now.
        out.push_str("now:\n");
        for folder in ["output", "results", "data"] {
            let listed = files
                .list(folder, true, Span::new(0, 0), SCRIPT)
                .unwrap_or_default();
            let names: Vec<String> = listed
                .iter()
                .map(|entry| {
                    if entry.folder {
                        format!("{}/", entry.path)
                    } else {
                        entry.path.clone()
                    }
                })
                .collect();
            out.push_str(&format!("  {}\n", names.join(" ")));
        }
    }
    out
}

/// The cases, each with its name.
fn cases() -> Vec<(&'static str, Vec<Ask>)> {
    use Ask::{Copy, Exists, List, Make, Move, Read, Remove, Write};
    vec![
        // ----- listing -----
        ("the project, one level", vec![List("", false)]),
        ("the project, every level", vec![List("", true)]),
        (
            "a folder, with a slash after it",
            vec![List("data/", false)],
        ),
        ("a data root", vec![List("lfs:", true)]),
        ("a folder of a data root", vec![List("lfs:sub", false)]),
        (
            "the project, by a dot",
            vec![List(".", false), List("./", false)],
        ),
        (
            "a folder by a roundabout path",
            vec![List("output/../data/./raw/", true)],
        ),
        (
            "a data root by a roundabout path",
            vec![List("lfs:sub/..", false), List("lfs:./sub", false)],
        ),
        (
            "a data root with a zeff.toml in a folder",
            vec![List("old:", true), List("old:proj", false)],
        ),
        (
            "the top of the disk",
            vec![List("/", false), List("//", true)],
        ),
        ("an empty folder", vec![List("output/empty", true)]),
        ("the engine's folder", vec![List(".zeff", false)]),
        ("Zemp's folder", vec![List(".zemp/", true)]),
        (
            "a folder outside the project",
            vec![List("../roots", false)],
        ),
        ("an absolute path", vec![List("/etc", false)]),
        ("a file", vec![List("data/wages.csv", false)]),
        ("a folder that is not there", vec![List("nowhere", false)]),
        ("a folder in other capitals", vec![List("Data", false)]),
        (
            "another project inside this one",
            vec![List("data/inner", false)],
        ),
        (
            "a data root that is not declared",
            vec![List("other:", false)],
        ),
        (
            "a folder of the files that ship",
            vec![List("zeff:sub/", false)],
        ),
        // ----- whether a path is there -----
        (
            "what is there and what is not",
            vec![
                Exists("data/wages.csv"),
                Exists("data"),
                Exists("data/"),
                Exists("data/none.csv"),
                Exists("output/empty"),
                Exists("lfs:big.csv"),
                Exists("lfs:sub"),
                Exists("lfs:none.csv"),
                Exists("zeff:sleep.csv"),
                Exists("zeff:none.csv"),
                Exists("zeff.toml"),
            ],
        ),
        (
            "a name in other capitals is not the file",
            vec![Exists("Data/wages.csv"), Exists("data/WAGES.csv")],
        ),
        (
            "a name with its accent stored another way is not the file",
            vec![Exists("data/caf\u{e9}.csv"), Exists("data/cafe\u{301}.csv")],
        ),
        (
            "a path into the engine's folder",
            vec![Exists(".zeff/cache/kept.bin")],
        ),
        ("a path outside the project", vec![Exists("/etc/passwd")]),
        (
            "a path that climbs out",
            vec![Exists("../roots/lfs/big.csv")],
        ),
        (
            "a path into another project",
            vec![Exists("data/inner/x.csv")],
        ),
        ("an empty path", vec![Exists("")]),
        ("a path with a backslash", vec![Exists("data\\wages.csv")]),
        // ----- making a folder -----
        (
            "a folder with the folders above it, and again",
            vec![
                Make("output/new/deep"),
                Make("output/new/deep"),
                Make("output/new/"),
            ],
        ),
        (
            "a folder in a folder declared writable",
            vec![Make("results/tables")],
        ),
        (
            "the folder scripts write into, itself",
            vec![Make("output"), Make("results")],
        ),
        ("a folder beside zeff.toml", vec![Make("figures")]),
        ("a folder in the data", vec![Make("data/new")]),
        ("a folder among the scripts", vec![Make("scripts/old")]),
        ("a folder among the functions", vec![Make("functions/more")]),
        ("a folder in the engine's folder", vec![Make(".zeff/mine")]),
        ("a folder where a file is", vec![Make("output/old.csv")]),
        ("a folder inside a file", vec![Make("output/old.csv/sub")]),
        ("a folder outside the project", vec![Make("../out")]),
        ("a folder in a data root", vec![Make("lfs:new")]),
        ("a folder in other capitals", vec![Make("Output/new")]),
        ("a folder with no name", vec![Make("")]),
        (
            "the folder scripts write into, from the top of the disk",
            vec![Make("/output"), Make("/")],
        ),
        (
            "a folder among the files that ship",
            vec![Make("zeff:mine")],
        ),
        // ----- removing -----
        ("a file", vec![Remove("output/old.csv", false)]),
        (
            "a folder that holds something",
            vec![Remove("output/tables", false)],
        ),
        (
            "a folder that holds one folder",
            vec![Remove("output/nest", false)],
        ),
        (
            "a folder that holds one file",
            vec![Remove("output/tables/deep", false)],
        ),
        (
            "a folder that holds a file this run wrote",
            vec![
                Write("output/tables/new.csv"),
                Remove("output/tables", true),
            ],
        ),
        (
            "a folder with what it holds",
            vec![Remove("output/tables/", true)],
        ),
        ("an empty folder", vec![Remove("output/empty", false)]),
        ("nothing", vec![Remove("output/none.csv", false)]),
        ("a file of the data", vec![Remove("data/wages.csv", false)]),
        ("a folder of the data", vec![Remove("data/raw", true)]),
        ("zeff.toml", vec![Remove("zeff.toml", false)]),
        ("zeff.lock", vec![Remove("zeff.lock", false)]),
        ("a script", vec![Remove("scripts/main.zeff", false)]),
        ("the functions", vec![Remove("functions", true)]),
        (
            "the folder scripts write into, itself",
            vec![Remove("output", true)],
        ),
        (
            "a folder declared writable, itself",
            vec![Remove("results", true)],
        ),
        ("the engine's folder", vec![Remove(".zeff", true)]),
        (
            "a path that climbs back into the data",
            vec![Remove("output/../data/wages.csv", false)],
        ),
        ("a file of a data root", vec![Remove("lfs:big.csv", false)]),
        (
            "the project",
            vec![
                Remove("", true),
                Remove(".", true),
                Remove("output/..", true),
            ],
        ),
        (
            "a file that ships with Zeff",
            vec![Remove("zeff:sleep.csv", false)],
        ),
        (
            "another project among the output",
            vec![
                Remove("output/theirs/zeff.toml", false),
                Remove("output/theirs/y.csv", false),
                Remove("output/theirs", true),
                List("output/theirs", false),
                Exists("output/theirs/y.csv"),
            ],
        ),
        (
            "a file this run has read",
            vec![Read("output/old.csv"), Remove("output/old.csv", false)],
        ),
        (
            "a file this run wrote and then read",
            vec![
                Write("output/mine.csv"),
                Read("output/mine.csv"),
                Remove("output/mine.csv", false),
            ],
        ),
        (
            "a folder that holds a file this run has read",
            vec![
                Read("output/tables/deep/t2.csv"),
                Remove("output/tables", true),
            ],
        ),
        // ----- copying -----
        (
            "a file of the data, into the output",
            vec![Copy("data/wages.csv", "output/wages.csv", false)],
        ),
        (
            "a file onto a file",
            vec![Copy("data/wages.csv", "output/old.csv", false)],
        ),
        (
            "a file onto a file, replacing it",
            vec![Copy("data/wages.csv", "output/old.csv", true)],
        ),
        (
            "a file into the data",
            vec![Copy("data/wages.csv", "data/copy.csv", false)],
        ),
        (
            "a file of a data root",
            vec![Copy("lfs:big.csv", "results/big.csv", false)],
        ),
        (
            "a file that ships with Zeff",
            vec![Copy("zeff:sleep.csv", "output/sleep.csv", false)],
        ),
        (
            "a file that is not there",
            vec![Copy("data/none.csv", "output/none.csv", false)],
        ),
        ("a folder", vec![Copy("data/raw", "output/raw", false)]),
        (
            "a folder of the run's own is removed",
            vec![
                Copy("data/raw", "output/raw", false),
                Make("output/raw/deep"),
                Remove("output/raw", true),
            ],
        ),
        (
            "a file of the run's own is replaced and removed",
            vec![
                Copy("data/wages.csv", "output/own.csv", false),
                Copy("data/apple.csv", "output/own.csv", true),
                Move("output/own.csv", "output/old.csv", true),
                Remove("output/old.csv", false),
            ],
        ),
        (
            "a folder into a folder that is not there",
            vec![Copy("data/raw", "results/new/raw", false)],
        ),
        (
            "a folder into itself",
            vec![Copy("output/tables", "output/tables/inside", false)],
        ),
        (
            "a file onto itself",
            vec![Copy("output/old.csv", "output/old.csv", true)],
        ),
        (
            "a file onto a folder",
            vec![Copy("data/wages.csv", "output/tables", true)],
        ),
        (
            "a folder onto a file",
            vec![Copy("data/raw", "output/old.csv", true)],
        ),
        (
            "a file into a folder that is not there",
            vec![Copy("data/wages.csv", "output/missing/w.csv", false)],
        ),
        (
            "a file of the engine's folder",
            vec![Copy(".zeff/cache/kept.bin", "output/kept.bin", false)],
        ),
        (
            "a file of another project",
            vec![Copy("data/inner/x.csv", "output/x.csv", false)],
        ),
        (
            "another project",
            vec![Copy("data/inner", "output/inner", false)],
        ),
        (
            "a file to a script",
            vec![Copy("data/wages.csv", "scripts/wages.zeff", false)],
        ),
        (
            "a file onto the folder scripts write into",
            vec![Copy("data/wages.csv", "output", true)],
        ),
        (
            "a file to the files that ship",
            vec![Copy("data/wages.csv", "zeff:wages.csv", false)],
        ),
        (
            "a file that does not ship",
            vec![Copy("zeff:none.csv", "output/none.csv", false)],
        ),
        (
            "the files that ship, all",
            vec![Copy("zeff:", "output/all", false)],
        ),
        (
            "the project",
            vec![
                Copy("", "output/all", false),
                Copy(".", "output/all", false),
            ],
        ),
        (
            "a data root, whole",
            vec![Copy("lfs:", "output/lfs", false)],
        ),
        (
            "a data root with a zeff.toml, whole",
            vec![Copy("old:", "output/old", false)],
        ),
        (
            "a file into itself",
            vec![Copy("output/old.csv", "output/old.csv/copy.csv", false)],
        ),
        (
            "a folder of a data root",
            vec![Copy("lfs:sub", "output/sub", false)],
        ),
        (
            "a zeff.toml",
            vec![
                Copy("old:proj/zeff.toml", "output/zeff.toml", false),
                Copy("data/wages.csv", "output/tables/Zeff.TOML", false),
                Copy("old:proj/zeff.toml", "output/zeff_copy.toml", false),
            ],
        ),
        (
            "a file onto one this run has read",
            vec![
                Read("output/old.csv"),
                Copy("data/wages.csv", "output/old.csv", true),
            ],
        ),
        (
            "a copy, and a copy of the copy",
            vec![
                Copy("data/wages.csv", "output/a.csv", false),
                Copy("output/a.csv", "output/b.csv", false),
                Copy("output/a.csv", "output/b.csv", false),
            ],
        ),
        // ----- moving -----
        (
            "a file to another name",
            vec![Move("output/old.csv", "output/new.csv", false)],
        ),
        (
            "a file to another folder scripts write into",
            vec![Move("output/old.csv", "results/old.csv", false)],
        ),
        (
            "a file of the data",
            vec![Move("data/wages.csv", "output/wages.csv", false)],
        ),
        (
            "a file into the data",
            vec![Move("output/old.csv", "data/old.csv", false)],
        ),
        (
            "a folder",
            vec![Move("output/tables", "output/moved", false)],
        ),
        (
            "a folder that holds a file this run wrote",
            vec![
                Write("output/tables/new.csv"),
                Move("output/tables", "output/moved", false),
                Remove("output/moved/new.csv", false),
            ],
        ),
        (
            "a file onto a file",
            vec![Move("output/old.csv", "output/tables/t1.csv", false)],
        ),
        (
            "a file onto a file, replacing it",
            vec![Move("output/old.csv", "output/tables/t1.csv", true)],
        ),
        (
            "a file that is not there",
            vec![Move("output/none.csv", "output/some.csv", false)],
        ),
        (
            "a folder into itself",
            vec![Move("output/tables", "output/tables/deep/x", false)],
        ),
        (
            "the folder scripts write into, itself",
            vec![Move("output", "results/out", false)],
        ),
        (
            "a script",
            vec![Move("scripts/main.zeff", "output/main.zeff", false)],
        ),
        (
            "zeff.toml",
            vec![Move("zeff.toml", "output/zeff.toml", false)],
        ),
        (
            "a file that ships with Zeff",
            vec![Move("zeff:sleep.csv", "output/sleep.csv", false)],
        ),
        (
            "a file of a data root",
            vec![Move("lfs:big.csv", "output/big.csv", false)],
        ),
        (
            "a file into a folder that is not there",
            vec![Move("output/old.csv", "output/missing/old.csv", false)],
        ),
        (
            "a file into a file",
            vec![Move(
                "output/old.csv",
                "output/tables/t1.csv/old.csv",
                false,
            )],
        ),
        (
            "a file to the name zeff.toml",
            vec![Move("output/old.csv", "output/tables/zeff.toml", false)],
        ),
        (
            "a file this run has read",
            vec![
                Read("output/old.csv"),
                Move("output/old.csv", "output/new.csv", false),
            ],
        ),
        (
            "a file this run wrote, and back",
            vec![
                Write("output/mine.csv"),
                Move("output/mine.csv", "output/yours.csv", false),
                Move("output/yours.csv", "output/mine.csv", false),
                Remove("output/mine.csv", false),
            ],
        ),
        (
            "a file found and moved away, and one written in its place",
            vec![
                Move("output/old.csv", "output/new.csv", false),
                Write("output/old.csv"),
                Read("output/old.csv"),
                Remove("output/old.csv", false),
                // What was moved is the run's own now.
                Remove("output/new.csv", false),
            ],
        ),
    ]
}

/// Every case on the two file systems: the same answers, and those of one as the snapshot.
#[test]
fn every_ask_is_answered_alike_in_memory_and_in_a_folder() {
    let mut all = String::new();
    for (name, asks) in cases() {
        let memory = MemoryFileSystem::new();
        let in_memory = answers(&memory, Path::new("/w"), &asks);
        let dir = tempfile::tempdir().expect("a folder for the test");
        let base: PathBuf = dir.path().join("w");
        let in_a_folder = answers(&StdFileSystem, &base, &asks);
        assert_eq!(in_memory, in_a_folder, "{name}");
        all.push_str(&format!("===== {name}\n{in_memory}\n"));
    }
    insta::assert_snapshot!("every_ask_of_the_files", all);
}

/// `output/` is made as it is needed: by the asking for it, and by a copy into it.
#[test]
fn the_output_folder_is_made_as_needed() {
    let dir = tempfile::tempdir().expect("a folder for the test");
    let memory = MemoryFileSystem::new();
    let systems: [(&dyn FileSystem, PathBuf); 2] = [
        (&memory, PathBuf::from("/w/p")),
        (&StdFileSystem, dir.path().join("p")),
    ];
    let nowhere = Span::new(0, 0);
    let at = |path: &'static str| Written {
        path,
        span: nowhere,
    };
    let asks: [(FileChange<'_>, &str); 3] = [
        (
            FileChange::MakeFolder { path: at("output") },
            "make_folder output/",
        ),
        (
            FileChange::Copy {
                from: at("data/a.csv"),
                to: at("output/a.csv"),
                replace: false,
            },
            "copy data/a.csv",
        ),
        (
            FileChange::Copy {
                from: at("data"),
                to: at("output/data"),
                replace: false,
            },
            "copy data/",
        ),
    ];
    for (fs, root) in systems {
        for (change, first) in asks {
            if fs.is_dir(&root.join("output")) {
                fs.remove_dir_all(&root.join("output")).unwrap();
            }
            put(
                fs,
                &root.join("zeff.toml"),
                format!("[project]\nname = \"p\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\n")
                    .as_bytes(),
            );
            put(fs, &root.join("data/a.csv"), b"a\n1\n");
            let project = Project::open(fs, &root).expect("the project opens");
            let files = ProjectFiles::new(fs, &project);
            files.change(change, SCRIPT).expect("the change is made");
            assert!(fs.is_dir(&root.join("output")));
            {
                let seen = files.seen.borrow();
                let kept = &seen.changes[0];
                assert_eq!(format!("{} {}", kept.what, kept.path), first);
            }
            // The folder is the run's own, however the run came to make it.
            files
                .change(FileChange::MakeFolder { path: at("output") }, SCRIPT)
                .expect("a folder that is there is asked for");
            let seen = files.seen.borrow();
            let last = seen.changes.last().expect("a line");
            assert_eq!(
                (last.what, last.path.as_str(), last.earlier),
                ("make_folder", "output/", false)
            );
        }
        // And where a file written made it.
        fs.remove_dir_all(&root.join("output")).unwrap();
        let project = Project::open(fs, &root).expect("the project opens");
        let files = ProjectFiles::new(fs, &project);
        files
            .write("output/w.csv", b"w\n1\n", nowhere, SCRIPT)
            .expect("a file is written");
        files
            .change(FileChange::MakeFolder { path: at("output") }, SCRIPT)
            .expect("a folder that is there is asked for");
        assert!(!files.seen.borrow().changes[0].earlier);
    }
}

/// The files that ship with Zeff are listed under `zeff:`, in the order of text, each with
/// its size.
#[test]
fn the_files_that_ship_are_listed() {
    let fs = MemoryFileSystem::new();
    let project = build(&fs, Path::new("/w"));
    let files = ProjectFiles::new(&fs, &project);
    for written in ["zeff:", "zeff:/"] {
        let listed = files
            .list(written, true, Span::new(0, 0), SCRIPT)
            .expect("the files that ship are listed");
        assert!(listed.len() >= 10, "{}", listed.len());
        assert!(listed.windows(2).all(|pair| pair[0].path < pair[1].path));
        assert!(
            listed
                .iter()
                .all(|entry| !entry.folder && entry.size > Some(0))
        );
        assert!(listed.iter().any(|entry| entry.path == "zeff:sleep.csv"));
    }
}

/// A statement that asked what is there, or changed it, says so to the run, which then keeps
/// no result of it: the folders as they stood are in no hash.
#[test]
fn a_look_at_the_files_and_a_change_are_told_to_the_run() {
    let fs = MemoryFileSystem::new();
    let project = build(&fs, Path::new("/w"));
    let files = ProjectFiles::new(&fs, &project);
    let nowhere = Span::new(0, 0);
    assert!(!files.take_met().listed);
    files.list("data", false, nowhere, SCRIPT).unwrap();
    let met = files.take_met();
    assert!(met.listed && met.asked && !met.wrote);
    files.exists("data/none.csv", nowhere, SCRIPT).unwrap();
    let met = files.take_met();
    assert!(met.listed && met.asked && !met.wrote);
    // A look that is refused was a look all the same.
    assert!(files.list(".zeff", false, nowhere, SCRIPT).is_err());
    assert!(files.take_met().listed);
    let path = Written {
        path: "output/made",
        span: nowhere,
    };
    files
        .change(FileChange::MakeFolder { path }, SCRIPT)
        .unwrap();
    let met = files.take_met();
    assert!(met.wrote && met.asked);
    // And a change that is refused.
    let path = Written {
        path: "data/made",
        span: nowhere,
    };
    assert!(
        files
            .change(FileChange::MakeFolder { path }, SCRIPT)
            .is_err()
    );
    assert!(files.take_met().wrote);
}

/// A file that a recorded run found and read is an input: no later run removes it, moves it
/// or copies over it, and the refusal names the run. A file a recorded run wrote is not one.
#[test]
fn a_file_an_earlier_run_read_is_not_changed() {
    let fs = MemoryFileSystem::new();
    // 22 November 2026, 14:03:22.
    fs.set_clock(1_795_356_202_000_000);
    let project = build(&fs, Path::new("/w"));
    let registry = zeff_engine::registry::registry().expect("the registry builds");
    let keep = |script: &str, text: &str| {
        let outcome = run_script(&fs, &project, script, text);
        assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
        let mut record = RunRecord::of(&fs, &project, script, text, 0, "source", registry);
        record.read = outcome.output.files_read.clone();
        record.wrote = outcome.output.files_written.clone();
        keep_provisional(&fs, &project.root, &record).expect("the record is kept");
        fs.set_clock(fs.now().unwrap() + 60_000_000);
    };
    keep(
        "scripts/first.zeff",
        "let r = import(\"results/r.csv\")\nimport(\"output/tables/deep/t2.csv\")\nr.save(\"output/made.csv\")\n",
    );
    let asks = [
        Ask::Remove("results/r.csv", false),
        Ask::Move("results/r.csv", "output/r.csv", false),
        Ask::Copy("output/old.csv", "results/r.csv", true),
        // A folder that holds such a file is neither removed nor moved, and stays whole.
        Ask::Remove("output/tables", true),
        Ask::Move("output/tables", "output/moved", false),
        // What that run wrote, a later run may change.
        Ask::Move("output/made.csv", "output/kept.csv", false),
        Ask::Remove("output/kept.csv", false),
    ];
    let files = ProjectFiles::new(&fs, &project);
    let mut all = String::new();
    for ask in asks {
        let (line, spans) = ask.line();
        all.push_str(&format!("> {line}"));
        let at = |i: usize, path: &'static str| Written {
            path,
            span: spans[i],
        };
        let change = match ask {
            Ask::Remove(path, recursive) => FileChange::Remove {
                path: at(0, path),
                recursive,
            },
            Ask::Move(from, to, replace) => FileChange::Move {
                from: at(0, from),
                to: at(1, to),
                replace,
            },
            Ask::Copy(from, to, replace) => FileChange::Copy {
                from: at(0, from),
                to: at(1, to),
                replace,
            },
            other => panic!("{other:?}"),
        };
        match files.change(change, SCRIPT) {
            Ok(()) => all.push_str("  done\n"),
            Err(refusal) => {
                let mut sources = Sources::new();
                sources.add(Source::new(SCRIPT, line.as_str()));
                all.push_str(&refusal.render(&sources));
                all.push('\n');
            }
        }
    }
    assert!(fs.is_file(Path::new("/w/p/results/r.csv")));
    assert!(fs.is_file(Path::new("/w/p/output/tables/t1.csv")));
    assert!(fs.is_file(Path::new("/w/p/output/tables/deep/t2.csv")));
    assert!(!fs.is_dir(Path::new("/w/p/output/moved")));
    assert!(!fs.is_file(Path::new("/w/p/output/made.csv")));
    assert!(!fs.is_file(Path::new("/w/p/output/kept.csv")));
    insta::assert_snapshot!("a_file_an_earlier_run_read", all);
    // The input is taken away by hand, and this run writes a file of its name: that file
    // is the run's own, to write again and to remove, whatever an earlier run read there.
    fs.remove_file(Path::new("/w/p/results/r.csv")).unwrap();
    let nowhere = Span::new(0, 0);
    files
        .write("results/r.csv", b"r\n2\n", nowhere, SCRIPT)
        .expect("a file that is not there is written");
    files
        .write("results/r.csv", b"r\n3\n", nowhere, SCRIPT)
        .expect("the run's own file is written again");
    let path = Written {
        path: "results/r.csv",
        span: nowhere,
    };
    files
        .change(
            FileChange::Remove {
                path,
                recursive: false,
            },
            SCRIPT,
        )
        .expect("the run's own file is removed");
    assert!(!fs.is_file(Path::new("/w/p/results/r.csv")));
}

/// Links, which only a person makes: a link to a folder is listed and not gone into, whether
/// it leads out of the project or back into it; a link into the engine's folder is left
/// out; nothing is changed through a link that leaves the project; and a link itself is
/// never moved or removed, alone or in a folder.
#[cfg(unix)]
#[test]
fn a_link_is_listed_and_never_followed_or_changed() {
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().expect("a folder for the test");
    let base = dir.path().join("w");
    let fs = StdFileSystem;
    let project = build(&fs, &base);
    let outside = dir.path().join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("secret.csv"), "s\n1\n").unwrap();
    let p = base.join("p");
    symlink(&outside, p.join("output/link")).unwrap();
    symlink(p.join(".zeff"), p.join("output/engine")).unwrap();
    symlink(p.join(".zeff/cache"), p.join("output/kept")).unwrap();
    symlink(
        base.join("roots/lfs/big.csv"),
        base.join("roots/lfs/alias.csv"),
    )
    .unwrap();
    symlink(&outside, base.join("roots/lfs/away")).unwrap();
    symlink(outside.join("secret.csv"), base.join("roots/lfs/out.csv")).unwrap();
    symlink(p.join("output"), p.join("output/tables/loop")).unwrap();
    symlink(p.join("output/old.csv"), p.join("output/alias.csv")).unwrap();
    symlink(outside.join("secret.csv"), p.join("output/out.csv")).unwrap();
    symlink(p.join("data"), p.join("results/data")).unwrap();
    let files = ProjectFiles::new(&fs, &project);
    let nowhere = Span::new(0, 0);
    let listed: Vec<String> = files
        .list("", true, nowhere, SCRIPT)
        .unwrap()
        .into_iter()
        .filter(|entry| entry.path.starts_with("output") || entry.path.starts_with("results"))
        .map(|entry| match entry.size {
            _ if entry.folder => format!("{}/", entry.path),
            Some(size) => format!("{} {size}", entry.path),
            None => format!("{} -", entry.path),
        })
        .collect();
    assert_eq!(
        listed,
        [
            "output/",
            "output/alias.csv 6",
            "output/empty/",
            "output/link/",
            "output/nest/",
            "output/nest/inner/",
            "output/old.csv 6",
            "output/out.csv -",
            "output/tables/",
            "output/tables/deep/",
            "output/tables/deep/t2.csv 4",
            "output/tables/loop/",
            "output/tables/t1.csv 4",
            "output/theirs/",
            "results/",
            "results/data/",
            "results/r.csv 4",
        ]
    );
    // In a data root the same: a link inside it has its size, and one out of it has none.
    let in_root: Vec<String> = files
        .list("lfs:", true, nowhere, SCRIPT)
        .unwrap()
        .into_iter()
        .map(|entry| match entry.size {
            _ if entry.folder => format!("{}/", entry.path),
            Some(size) => format!("{} {size}", entry.path),
            None => format!("{} -", entry.path),
        })
        .collect();
    assert_eq!(
        in_root,
        [
            "lfs:alias.csv 10",
            "lfs:away/",
            "lfs:big.csv 10",
            "lfs:out.csv -",
            "lfs:sub/",
            "lfs:sub/more.csv 5",
        ]
    );
    // A link that stays in the project is read through, and listed when it is asked for.
    assert!(
        files
            .exists("results/data/wages.csv", nowhere, SCRIPT)
            .unwrap()
    );
    assert_eq!(
        files
            .list("results/data/raw", true, nowhere, SCRIPT)
            .unwrap()
            .len(),
        3
    );
    assert!(
        files
            .exists("output/link/secret.csv", nowhere, SCRIPT)
            .is_err()
    );
    assert!(files.list("output/link", false, nowhere, SCRIPT).is_err());
    let asks = [
        Ask::Remove("output/link/secret.csv", false),
        Ask::Remove("output/link", true),
        Ask::Copy("output/link/secret.csv", "output/mine.csv", false),
        Ask::Copy("data/wages.csv", "output/link/wages.csv", false),
        Ask::Remove("output/alias.csv", false),
        Ask::Move("output/alias.csv", "output/other.csv", false),
        Ask::Remove("output/tables/loop", true),
        Ask::Remove("output/tables", true),
        Ask::Move("output/tables", "output/moved", false),
        Ask::Copy("output/tables", "output/copied", false),
        Ask::Remove("results/data", true),
        Ask::Remove("results/data/wages.csv", false),
    ];
    let mut all = String::new();
    for ask in asks {
        let (line, spans) = ask.line();
        all.push_str(&format!("> {line}"));
        let at = |i: usize, path: &'static str| Written {
            path,
            span: spans[i],
        };
        let change = match ask {
            Ask::Remove(path, recursive) => FileChange::Remove {
                path: at(0, path),
                recursive,
            },
            Ask::Move(from, to, replace) => FileChange::Move {
                from: at(0, from),
                to: at(1, to),
                replace,
            },
            Ask::Copy(from, to, replace) => FileChange::Copy {
                from: at(0, from),
                to: at(1, to),
                replace,
            },
            other => panic!("{other:?}"),
        };
        let refusal = files
            .change(change, SCRIPT)
            .expect_err("a change through a link, or of one, is refused");
        let mut sources = Sources::new();
        sources.add(Source::new(SCRIPT, line.as_str()));
        all.push_str(&refusal.render(&sources));
        all.push('\n');
    }
    insta::assert_snapshot!("changes_through_links", all);
    assert!(files.seen.borrow().changes.is_empty());
    // Nothing moved: the links, what they lead to, and the folders that hold them.
    assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 1);
    for link in [
        "output/link",
        "output/engine",
        "output/kept",
        "output/tables/loop",
        "output/alias.csv",
        "output/out.csv",
        "results/data",
    ] {
        assert!(
            std::fs::symlink_metadata(p.join(link))
                .unwrap()
                .file_type()
                .is_symlink()
        );
    }
    assert!(p.join("output/tables/t1.csv").is_file());
    assert!(p.join("output/old.csv").is_file());
    assert!(p.join("data/wages.csv").is_file());
    assert!(!p.join("output/moved").exists() && !p.join("output/copied").exists());
}
