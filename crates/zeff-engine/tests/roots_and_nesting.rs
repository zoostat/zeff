//! Data roots and projects inside projects (Engine and Project Specification, section 2, "Data
//! roots" and "Paths from the root"; open decision #231, L5 to L7, L14 and L17; release 0.11.0,
//! step 12).
//!
//! The loopholes marked seen are tried as they were seen: a root on the whole disk (L5), a root
//! on the project's own `data/` (L6), and `zeff new` inside a project (L17). Beside them, each
//! way round the remedy: the home folder, the engine's own folder, a folder that holds the
//! project, and a link. A root's folder now comes from each machine (L7), and a name whose
//! accented letters are stored in another form is caught as a difference of case is (L14).

use std::path::{Path, PathBuf};
use zeff_engine::VERSION;
use zeff_engine::create::{NewError, create_project};
use zeff_engine::fs::{FileSystem, MemoryFileSystem};
use zeff_engine::paths::PathProblem;
use zeff_engine::project::{Machine, Project};
use zeff_engine::run::{Outcome, run_script};

const HOME: &str = "/home/ana";
const PROJECT: &str = "/home/ana/work/p";

fn manifest(data: &str) -> String {
    format!(
        "[project]\nname = \"p\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\n\n[data]\n{data}"
    )
}

/// A project at `/home/ana/work/p` with the roots `data` declares, on a machine whose home is
/// `/home/ana`, whose engine folder is `/home/ana/.zeff`, and whose `config.toml` says `roots`.
fn on_a_machine(data: &str, roots: &str) -> (MemoryFileSystem, Project) {
    let fs = MemoryFileSystem::new();
    fs.add_file(format!("{PROJECT}/zeff.toml"), manifest(data));
    fs.add_file(format!("{PROJECT}/data/wages.csv"), "id,wage\n1,23.4\n");
    fs.add_file(
        "/home/ana/.zeff/config.toml",
        format!("[console]\ncolor = \"auto\"\n\n[roots]\n{roots}"),
    );
    fs.add_file("/home/ana/.zeff/secrets.toml", "key = \"k\"\n");
    fs.add_file("/home/ana/surveys/lfs/wages.csv", "id,wage\n1,23.4\n");
    fs.add_file("/home/ana/work/shared/wages.csv", "id,wage\n1,23.4\n");
    let mut project = Project::open(&fs, Path::new(PROJECT)).expect("the project opens");
    project.machine = Machine::read(
        &fs,
        Some(PathBuf::from(HOME)),
        Some(PathBuf::from("/home/ana/.zeff")),
    );
    (fs, project)
}

/// What a run says, without the notes of each import.
fn said(outcome: &Outcome) -> String {
    outcome
        .output
        .stderr
        .lines()
        .filter(|l| !l.contains(" read as CSV: "))
        .map(|l| format!("{l}\n"))
        .collect()
}

// ----- L5 and L6: a root that opens too much -----

/// Each root that would open the disk, the home folder, the engine's own folder with its keys,
/// or this project's files under a second name, is refused at the read, and nothing is read.
#[test]
fn a_root_that_opens_too_much_is_refused() {
    let cases: &[(&str, &str, &str)] = &[
        // L5, as seen.
        ("the_whole_disk", "whole = {}\n", "whole = \"/\"\n"),
        ("the_home_folder", "home = {}\n", "home = \"/home/ana\"\n"),
        (
            "the_home_folder_by_its_sign",
            "home = {}\n",
            "home = \"~/\"\n",
        ),
        (
            "a_folder_holding_the_home_folder",
            "all = {}\n",
            "all = \"/home\"\n",
        ),
        ("the_engines_folder", "zh = {}\n", "zh = \"~/.zeff\"\n"),
        (
            "a_folder_in_the_engines_folder",
            "zh = {}\n",
            "zh = \"/home/ana/.zeff/datasets\"\n",
        ),
        (
            "a_folder_holding_the_project",
            "work = {}\n",
            "work = \"/home/ana/work\"\n",
        ),
        (
            "the_project_itself",
            "own = {}\n",
            "own = \"/home/ana/work/p\"\n",
        ),
        // L6, as seen: a root on the project's own `data/`, by the machine or by the project.
        (
            "a_folder_inside_the_project",
            "own = {}\n",
            "own = \"/home/ana/work/p/data\"\n",
        ),
        (
            "inside_the_project_from_the_project_file",
            "own = { path = \"data\" }\n",
            "",
        ),
        (
            "a_climb_back_into_the_project",
            "own = { path = \"../p/data\" }\n",
            "",
        ),
        // L7: the machine names no folder, or one that is no whole path, or no text.
        ("no_folder_on_this_machine", "lfs = {}\n", ""),
        ("not_a_whole_path", "lfs = {}\n", "lfs = \"surveys/lfs\"\n"),
        (
            "a_path_of_another_system",
            "lfs = {}\n",
            "lfs = \"D:/surveys/lfs\"\n",
        ),
        ("not_text", "lfs = {}\n", "lfs = 3\n"),
        ("empty", "lfs = {}\n", "lfs = \"\"\n"),
    ];
    let mut text = String::new();
    for (name, data, roots) in cases {
        let (fs, project) = on_a_machine(data, roots);
        let root = data.split(' ').next().unwrap();
        let script = format!("let w = import(\"{root}:wages.csv\")\n");
        let outcome = run_script(&fs, &project, "scripts/main.zeff", &script);
        let stderr = said(&outcome);
        assert_eq!(outcome.exit_code, 1, "{name}: {stderr}");
        assert!(stderr.contains("error[Z0720]"), "{name}: {stderr}");
        assert!(outcome.output.files_read.is_empty(), "{name}");
        // `zeff check` says so before any run.
        let registry = zeff_engine::registry::registry().expect("the registry builds");
        let checked = zeff_engine::run::check_in_project(
            &fs,
            &project,
            "scripts/main.zeff",
            &script,
            registry,
        );
        assert!(
            checked
                .checked
                .diagnostics
                .iter()
                .any(|d| d.code == "Z0720"),
            "{name}: the check passed it"
        );
        text.push_str(&format!(
            "--- {name} ---\n[data] {data}[roots] {roots}\n{script}\n{stderr}\n"
        ));
    }
    insta::assert_snapshot!("every_root_refused", text);
}

/// A root that holds the data alone is read, by the machine's folder or by a relative one of
/// the project file, and the machine's own folder comes first.
#[test]
fn a_root_that_holds_the_data_alone_is_read() {
    for (data, roots, folder) in [
        (
            "lfs = {}\n",
            "lfs = \"/home/ana/surveys/lfs\"\n",
            "/home/ana/surveys/lfs",
        ),
        (
            "lfs = {}\n",
            "lfs = \"~/surveys/lfs\"\n",
            "/home/ana/surveys/lfs",
        ),
        (
            "lfs = { path = \"../shared\" }\n",
            "",
            "/home/ana/work/shared",
        ),
        // The machine's folder before the project file's.
        (
            "lfs = { path = \"../shared\" }\n",
            "lfs = \"~/surveys/lfs\"\n",
            "/home/ana/surveys/lfs",
        ),
    ] {
        let (fs, project) = on_a_machine(data, roots);
        assert_eq!(
            project.resolve_read(&fs, "lfs:wages.csv"),
            Ok(Path::new(folder).join("wages.csv")),
            "{data} {roots}"
        );
        let outcome = run_script(
            &fs,
            &project,
            "scripts/main.zeff",
            "import(\"lfs:wages.csv\").n_rows()\n",
        );
        assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
        assert_eq!(outcome.output.stdout, "1\n");
    }
    // A name that is not declared in the project is no root, whatever the machine says.
    let (fs, project) = on_a_machine("", "lfs = \"/home/ana/surveys/lfs\"\n");
    assert_eq!(
        project.resolve_read(&fs, "lfs:wages.csv"),
        Err(PathProblem::UnknownRoot("lfs".into()))
    );
}

/// L7: two machines, one project file. Each reads the root from its own settings, and the
/// project file names no folder of either.
#[test]
fn each_machine_gives_its_own_folder() {
    let fs = MemoryFileSystem::new();
    fs.add_file("/shared/p/zeff.toml", manifest("lfs = {}\n"));
    fs.add_file(
        "/mac/.zeff/config.toml",
        "[roots]\nlfs = \"/Volumes/surveys/lfs\"\n",
    );
    fs.add_file(
        "/linux/.zeff/config.toml",
        "[roots]\nlfs = \"/srv/surveys/lfs\"\n",
    );
    fs.add_file("/Volumes/surveys/lfs/x.csv", "a\n1\n");
    fs.add_file("/srv/surveys/lfs/x.csv", "a\n2\n");
    for (home, folder) in [
        ("/mac", "/Volumes/surveys/lfs"),
        ("/linux", "/srv/surveys/lfs"),
    ] {
        let mut project = Project::open(&fs, Path::new("/shared/p")).unwrap();
        project.machine = Machine::read(
            &fs,
            Some(PathBuf::from(home)),
            Some(Path::new(home).join(".zeff")),
        );
        assert_eq!(
            project.resolve_read(&fs, "lfs:x.csv"),
            Ok(Path::new(folder).join("x.csv"))
        );
    }
    // The settings file: `[roots]` alone is read, each value kept with its problem.
    let fs = MemoryFileSystem::new();
    fs.add_file(
        "/h/.zeff/config.toml",
        "[external]\nr = \"/usr/bin/Rscript\"\n\n[roots]\nlfs = \"D:/surveys/lfs\"\ncensus = 3\n",
    );
    let machine = Machine::read(&fs, None, Some(PathBuf::from("/h/.zeff")));
    assert_eq!(machine.root("lfs"), Some(&Ok("D:/surveys/lfs".to_string())));
    assert!(matches!(machine.root("census"), Some(Err(_))));
    assert_eq!(machine.root("r"), None);
    // No settings file, or one that is not TOML: no roots, and nothing else goes wrong.
    for text in [None, Some("[roots\nlfs = ")] {
        let fs = MemoryFileSystem::new();
        if let Some(text) = text {
            fs.add_file("/h/.zeff/config.toml", text);
        }
        let machine = Machine::read(&fs, None, Some(PathBuf::from("/h/.zeff")));
        assert!(machine.roots.is_empty());
    }
}

// ----- L17: a project inside a project -----

/// `zeff new` inside a project is refused, naming the outer project's file, and makes nothing.
#[test]
fn a_project_is_not_made_inside_another() {
    let fs = MemoryFileSystem::new();
    fs.add_file("/w/outer/zeff.toml", manifest(""));
    fs.add_dir("/w/outer/data/deep");
    for parent in ["/w/outer", "/w/outer/data", "/w/outer/data/deep"] {
        assert_eq!(
            create_project(&fs, Path::new(parent), "inner"),
            Err(NewError::InsideProject(PathBuf::from("/w/outer/zeff.toml"))),
            "{parent}"
        );
        assert!(!fs.is_dir(&Path::new(parent).join("inner")));
    }
    // Beside the project, it is made.
    assert!(create_project(&fs, Path::new("/w"), "inner").is_ok());
}

/// L17, as seen: an inner project made inside `data/` of the outer one. A script of the outer
/// project reads nothing of it and writes nothing into it, by any path.
#[test]
fn a_script_reads_and_writes_nothing_of_a_project_inside() {
    let (fs, project) = on_a_machine("", "");
    fs.add_file(format!("{PROJECT}/data/inner/zeff.toml"), manifest(""));
    fs.add_file(format!("{PROJECT}/data/inner/data/x.csv"), "a\n1\n");
    fs.add_file(format!("{PROJECT}/output/made/zeff.toml"), manifest(""));
    let mut text = String::new();
    for (name, script, code) in [
        (
            "a_read",
            "import(\"data/inner/data/x.csv\")\n",
            "error[Z0701]",
        ),
        (
            "its_project_file",
            "import(\"data/inner/zeff.toml\")\n",
            "error[Z0701]",
        ),
        (
            "a_climb_into_it",
            "import(\"output/../data/inner/data/x.csv\")\n",
            "error[Z0701]",
        ),
        (
            "a_write",
            "frame(a = [1]).save(\"output/made/x.csv\")\n",
            "error[Z0707]",
        ),
    ] {
        let outcome = run_script(&fs, &project, "scripts/main.zeff", script);
        let stderr = said(&outcome);
        assert_eq!(outcome.exit_code, 1, "{name}: {stderr}");
        assert!(stderr.contains(code), "{name}: {stderr}");
        text.push_str(&format!("--- {name} ---\n{script}\n{stderr}\n"));
    }
    assert!(!fs.is_file(Path::new("/home/ana/work/p/output/made/x.csv")));
    insta::assert_snapshot!("a_project_inside", text);
    // Its neighbours are read as before.
    fs.add_file(format!("{PROJECT}/data/beside.csv"), "a\n1\n");
    let outcome = run_script(
        &fs,
        &project,
        "scripts/main.zeff",
        "import(\"data/beside.csv\").n_rows()\n",
    );
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
}

// ----- L14: accented letters stored in two forms -----

/// `café` written with `é` as one character, and as `e` followed by an accent: one name to
/// macOS, two to Linux. Either way round, Z0702 names the file's own form.
#[test]
fn a_name_whose_accents_are_stored_otherwise_is_z0702() {
    let composed = "caf\u{e9}";
    let parted = "cafe\u{301}";
    let mut text = String::new();
    for (name, on_disk, written) in [
        ("written_whole_stored_parted", parted, composed),
        ("written_parted_stored_whole", composed, parted),
    ] {
        let (fs, project) = on_a_machine("", "");
        fs.add_file(format!("{PROJECT}/data/{on_disk}.csv"), "a\n1\n");
        let path = format!("data/{written}.csv");
        assert!(
            matches!(
                project.resolve_read(&fs, &path),
                Err(PathProblem::FormMismatch { .. })
            ),
            "{name}"
        );
        let script = format!("import(\"{path}\")\n");
        let outcome = run_script(&fs, &project, "scripts/main.zeff", &script);
        let stderr = said(&outcome);
        assert!(stderr.contains("error[Z0702]"), "{name}: {stderr}");
        text.push_str(&format!("--- {name} ---\n{stderr}\n"));
        // The name as the file has it is read.
        let outcome = run_script(
            &fs,
            &project,
            "scripts/main.zeff",
            &format!("import(\"data/{on_disk}.csv\").n_rows()\n"),
        );
        assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    }
    // A folder's name as well as a file's, and for a write.
    let (fs, project) = on_a_machine("", "");
    fs.add_file(format!("{PROJECT}/data/{parted}/x.csv"), "a\n1\n");
    fs.add_dir(format!("{PROJECT}/output/{parted}"));
    assert!(matches!(
        project.resolve_read(&fs, &format!("data/{composed}/x.csv")),
        Err(PathProblem::FormMismatch { .. })
    ));
    assert!(matches!(
        project.resolve_script_write(&fs, &format!("output/{composed}/x.csv")),
        Err(PathProblem::FormMismatch { .. })
    ));
    insta::assert_snapshot!("accents_stored_otherwise", text);
}

/// L14 on a real disk, as Linux and macOS store the names (this test runs on both in CI): a
/// file made with its accent as a separate mark is found by the name with the accent whole on
/// neither system without the check, which now names the file's own form.
#[cfg(unix)]
#[test]
fn accents_on_a_real_disk() {
    use zeff_engine::fs::StdFileSystem;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("p");
    std::fs::create_dir_all(root.join("data")).unwrap();
    std::fs::create_dir_all(root.join("scripts")).unwrap();
    std::fs::write(root.join("zeff.toml"), manifest("")).unwrap();
    std::fs::write(root.join("data").join("cafe\u{301}.csv"), "a\n1\n").unwrap();
    let fs = StdFileSystem;
    let project = Project::open(&fs, &root).unwrap();
    let outcome = run_script(
        &fs,
        &project,
        "scripts/main.zeff",
        "import(\"data/caf\u{e9}.csv\")\n",
    );
    assert_eq!(outcome.exit_code, 1);
    assert!(
        outcome.output.stderr.contains("error[Z0702]")
            && outcome.output.stderr.contains("accented letters"),
        "{}",
        outcome.output.stderr
    );
}

/// L5 on a real disk: a root through a link is judged by where the link leads.
#[cfg(unix)]
#[test]
fn a_root_through_a_link_is_judged_by_where_it_leads() {
    use std::os::unix::fs::symlink;
    use zeff_engine::fs::StdFileSystem;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("p");
    std::fs::create_dir_all(root.join("data")).unwrap();
    std::fs::write(
        root.join("zeff.toml"),
        manifest("own = { path = \"../door\" }\n"),
    )
    .unwrap();
    std::fs::write(root.join("data/wages.csv"), "a\n1\n").unwrap();
    // `../door` lies outside the project, and leads back into its `data/`.
    symlink(root.join("data"), dir.path().join("door")).unwrap();
    let fs = StdFileSystem;
    let project = Project::open(&fs, &root).unwrap();
    let outcome = run_script(
        &fs,
        &project,
        "scripts/main.zeff",
        "import(\"own:wages.csv\")\n",
    );
    assert_eq!(outcome.exit_code, 1);
    assert!(
        outcome.output.stderr.contains("error[Z0720]")
            && outcome.output.stderr.contains("lies inside this project"),
        "{}",
        outcome.output.stderr
    );
}
