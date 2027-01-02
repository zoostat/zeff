//! Script tests of the real `zeff` program: arguments in, standard output, standard error and the
//! exit code out, in a temporary folder.

use std::path::Path;
use std::process::{Command, Output};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn zeff(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_zeff"))
        .args(args)
        .current_dir(cwd)
        .env_remove("NO_COLOR")
        .env_remove("ZEFF_ENGINE_USE")
        .env_remove("ZEFF_LAUNCHER")
        // A store of the tests' own, never the user's: `selftest` keeps its result there.
        .env("ZEFF_HOME", test_home())
        .output()
        .expect("zeff runs")
}

/// The store the tests of one run share, in the system's temporary folder.
fn test_home() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("zeff-cli-tests-{}", std::process::id()))
}

/// `zeff` with `ZEFF_HOME` set to `home` and `input` on standard input.
fn zeff_with(cwd: &Path, home: &Path, input: &str, args: &[&str]) -> Output {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new(env!("CARGO_BIN_EXE_zeff"))
        .args(args)
        .current_dir(cwd)
        .env("ZEFF_HOME", home)
        .env_remove("NO_COLOR")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("zeff starts");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().expect("zeff runs")
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

/// What was said on standard error, without the closing line of a run (`run recorded:
/// .zeff/runs/<id>`), whose name is the time of the run: [`recorded`] gives that.
fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr)
        .split_inclusive('\n')
        .filter(|line| !line.starts_with("run recorded: "))
        .collect()
}

/// The record a run named in its closing line, by its path from the project folder.
fn recorded(o: &Output) -> Option<String> {
    String::from_utf8_lossy(&o.stderr)
        .lines()
        .find_map(|line| line.strip_prefix("run recorded: ").map(str::to_string))
}

fn code(o: &Output) -> i32 {
    o.status.code().expect("exited normally")
}

/// The files of `from` copied into `to`, but for what runs leave behind: the folder
/// `.zeff` and the folder `output`. A project copied so is as a fresh checkout has it.
fn copy_project(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        let target = to.join(&name);
        if entry.file_type().unwrap().is_dir() {
            if name != ".zeff" && name != "output" {
                copy_project(&entry.path(), &target);
            }
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// The record of a run, read from the folder its closing line names.
fn record_of(project: &Path, o: &Output) -> zeff_engine::run_record::Record {
    let named = recorded(o).expect("the run names its record");
    let kept = std::fs::read_to_string(project.join(&named).join("run.json")).unwrap();
    zeff_engine::run_record::Record::read(&kept).expect("the record reads")
}

/// A new project called `demo` in a fresh temporary folder.
fn demo() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let made = zeff(dir.path(), &["new", "demo"]);
    assert_eq!(code(&made), 0, "{}", err(&made));
    let project = dir.path().join("demo");
    (dir, project)
}

#[test]
fn version_prints_the_version_on_standard_output() {
    let dir = tempfile::tempdir().unwrap();
    for flag in ["version", "--version", "-V"] {
        let o = zeff(dir.path(), &[flag]);
        assert_eq!(code(&o), 0);
        assert_eq!(out(&o), format!("zeff {VERSION}\n"));
        assert_eq!(err(&o), "");
    }
}

#[test]
fn format_json_gives_records_for_version_and_check() {
    let (_dir, project) = demo();
    let o = zeff(&project, &["version", "--format", "json"]);
    assert_eq!(code(&o), 0);
    let record = out(&o);
    assert!(
        record.starts_with(&format!(
            "{{\"version\": \"{VERSION}\", \"launcher\": null, \"target\": \""
        )) && record.ends_with("\"build\": \"source\"}\n"),
        "{record}"
    );
    let o = zeff(&project, &["--format=json", "check"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(out(&o), "[\n]\n");
    assert_eq!(err(&o), "");
    std::fs::write(
        project.join("scripts/main.zeff"),
        "let wages = import(\"data/wages.csv\", heade: false)\nwges.maen(wage)\nlet trim = 3\ntrim(\" a \")\n",
    )
    .unwrap();
    let o = zeff(&project, &["check", "--format", "json"]);
    assert_eq!(code(&o), 1);
    assert_eq!(err(&o), "");
    let text = out(&o);
    // The file does not exist in the new project: the first record is the run-time mark, a
    // note at the path (release 0.6.0, step 20); the errors follow in position order.
    assert!(
        text.starts_with("[\n  {\"code\": \"\", \"severity\": \"note\""),
        "{text}"
    );
    assert!(text.contains("{\"code\": \"Z0404\""), "{text}");
    assert!(
        text.contains("\"span\": {\"line\": 2, \"column\": 1, \"end_line\": 2, \"end_column\": 5}"),
        "{text}"
    );
    assert!(text.contains("\"severity\": \"warning\""), "{text}");
    insta::assert_snapshot!("check_json", text);
    for (args, message) in [
        (&["check", "--format"][..], "needs a value"),
        (&["check", "--format", "xml"][..], "not a format"),
        (
            &["fmt", "--format", "json"][..],
            "applies to `zeff run`, `zeff check`, `zeff test`, `zeff version`, `zeff selftest`, `zeff audit`, `zeff runs`, `zeff verify`, `zeff explain` and `zeff help`",
        ),
    ] {
        let o = zeff(&project, args);
        assert_eq!(code(&o), 1, "{args:?}");
        assert!(err(&o).contains(message), "{args:?}: {}", err(&o));
    }
}

#[test]
fn help_explains_a_code() {
    let dir = tempfile::tempdir().unwrap();
    let o = zeff(dir.path(), &["help", "Z0101"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(err(&o), "");
    let text = out(&o);
    assert!(text.starts_with("Z0101: "), "{text}");
    for part in ["MEANING", "COMMON CAUSES", "EXAMPLE", "FIX"] {
        assert!(text.contains(&format!("\n{part}\n")), "{part} in\n{text}");
    }
    insta::assert_snapshot!("help_Z0101", text);
    let o = zeff(dir.path(), &["help", "Z0000"]);
    assert_eq!(code(&o), 1);
    assert_eq!(err(&o), "error: no code `Z0000`\n");
    assert_eq!(out(&o), "");
}

#[test]
fn no_arguments_and_help_show_the_commands() {
    let dir = tempfile::tempdir().unwrap();
    for args in [&[][..], &["help"], &["--help"], &["-h"]] {
        let o = zeff(dir.path(), args);
        assert_eq!(code(&o), 0);
        assert!(out(&o).contains("new <name>"), "{}", out(&o));
        assert_eq!(err(&o), "");
    }
}

#[test]
fn zeff_new_creates_the_project() {
    let (_dir, project) = demo();
    for path in ["zeff.toml", ".gitignore", "scripts/main.zeff", "data"] {
        assert!(project.join(path).exists(), "{path}");
    }
    let toml = std::fs::read_to_string(project.join("zeff.toml")).unwrap();
    assert!(toml.contains("name = \"demo\"") && toml.contains(&format!("zeff = \"{VERSION}\"")));
}

#[test]
fn zeff_new_says_what_it_made_and_never_overwrites() {
    let dir = tempfile::tempdir().unwrap();
    let first = zeff(dir.path(), &["new", "demo"]);
    assert_eq!(code(&first), 0);
    assert!(out(&first).contains("created the project `demo`"));
    let again = zeff(dir.path(), &["new", "demo"]);
    assert_eq!(code(&again), 1);
    assert!(err(&again).contains("already exists"), "{}", err(&again));
    assert_eq!(out(&again), "");
}

#[test]
fn zeff_new_refuses_bad_names_with_advice() {
    let dir = tempfile::tempdir().unwrap();
    let o = zeff(dir.path(), &["new", "My Project"]);
    assert_eq!(code(&o), 1);
    assert!(err(&o).contains("zeff new my_project"), "{}", err(&o));
    assert!(!dir.path().join("My Project").exists());
    for args in [&["new"][..], &["new", "a", "b"]] {
        let o = zeff(dir.path(), args);
        assert_eq!(code(&o), 1);
        assert!(err(&o).contains("takes one name"));
    }
}

#[test]
fn commands_that_need_a_project_say_so_outside_one() {
    let dir = tempfile::tempdir().unwrap();
    for command in ["run", "check", "fmt", "test"] {
        let o = zeff(dir.path(), &[command]);
        assert_eq!(code(&o), 1, "{command}");
        assert_eq!(out(&o), "");
        assert!(
            err(&o).starts_with(
                "error[Z0709]: not inside a Zeff project. `zeff new <name>` creates one"
            ),
            "{}",
            err(&o)
        );
    }
    insta::assert_snapshot!("outside_a_project", err(&zeff(dir.path(), &["run"])));
}

#[test]
fn a_project_is_found_from_a_folder_inside_it() {
    let (_dir, project) = demo();
    let o = zeff(&project.join("scripts"), &["check"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(err(&o), "checked scripts/main.zeff: no problems\n");
    assert_eq!(out(&o), "");
}

#[test]
fn zeff_check_passes_a_sound_script() {
    let (_dir, project) = demo();
    std::fs::write(
        project.join("scripts/main.zeff"),
        "let wages = import(\"data/wages.csv\", na_values: [-99])\nwages.mean(wage)\nprint(wages.mean(hours), \"hours\")\n",
    )
    .unwrap();
    // The file does not exist in the new project: the frame is checked at run time, which the
    // check says in a note, and is no problem.
    let o = zeff(&project, &["check"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let text = err(&o);
    assert!(
        text.starts_with(
            "note: `data/wages.csv` is checked at run time: the file does not exist yet"
        ),
        "{text}"
    );
    assert!(
        text.ends_with("checked scripts/main.zeff: no problems\n"),
        "{text}"
    );
    // With the file in place the frame's variables are checked, and nothing is said.
    std::fs::write(project.join("data/wages.csv"), "wage,hours\n10,40\n12,38\n").unwrap();
    let o = zeff(&project, &["check"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(err(&o), "checked scripts/main.zeff: no problems\n");
    // A pattern names the files that are there when the script runs, with the file in
    // place or not, and the check says that and not that a file is missing. So does a
    // pattern among the files that ship with Zeff. A list of paths is read at the run, and
    // nothing is said of it.
    for (path, said) in [
        ("\"data/*.csv\"", Some("`data/*.csv`")),
        ("\"data/none/*.csv\"", Some("`data/none/*.csv`")),
        ("\"zeff:sleep.??v\"", Some("`zeff:sleep.??v`")),
        ("[\"data/wages.csv\", \"data/wages.csv\"]", None),
    ] {
        std::fs::write(
            project.join("scripts/main.zeff"),
            format!("let wages = import({path})\nwages.mean(wage)\n"),
        )
        .unwrap();
        let o = zeff(&project, &["check"]);
        assert_eq!(code(&o), 0, "{}", err(&o));
        let text = err(&o);
        match said {
            Some(said) => assert!(
                text.starts_with(&format!(
                    "note: {said} is checked at run time: a pattern is matched against the folder as it stands when the script runs, so the variables of this frame are checked when the script runs\n"
                )),
                "{text}"
            ),
            None => assert_eq!(text, "checked scripts/main.zeff: no problems\n"),
        }
        assert!(!text.contains("does not exist"), "{text}");
    }
    // A pattern that points outside the project is refused by the check, as a file is.
    std::fs::write(
        project.join("scripts/main.zeff"),
        "let wages = import(\"../*.csv\")\n",
    )
    .unwrap();
    let o = zeff(&project, &["check"]);
    assert_eq!(code(&o), 1, "{}", err(&o));
    assert!(
        err(&o).starts_with("error[Z0701]: path `../*.csv` is outside the project\n"),
        "{}",
        err(&o)
    );
}

/// The schema pass (release 0.6.0, step 20): a misspelt variable in the last line of a long
/// script is reported by `zeff check` and by `zeff run` before the first import runs; two
/// errors in one script are both listed; a missing file carries the run-time mark; a stale
/// cache is refreshed when the file changes.
#[test]
fn zeff_check_reads_the_schemas_before_anything_runs() {
    let (_dir, project) = demo();
    std::fs::write(project.join("data/small.csv"), "a,b\n1,2.5\n3,4.5\n").unwrap();
    let mut script = String::from("let d = import(\"data/small.csv\")\nprint(\"started\")\n");
    for _ in 0..40 {
        script.push_str("d.mean(a)\n");
    }
    script.push_str("d.mean(aa)\n");
    std::fs::write(project.join("scripts/main.zeff"), &script).unwrap();
    let o = zeff(&project, &["check"]);
    assert_eq!(code(&o), 1);
    let text = err(&o);
    assert!(
        text.contains("error[Z0101]: no variable `aa` in `d`"),
        "{text}"
    );
    assert!(text.contains("did you mean `a`?"), "{text}");
    assert!(
        text.ends_with("scripts/main.zeff: 1 error, 0 warnings\n"),
        "{text}"
    );
    assert!(
        project.join(".zeff/schemas/schemas.json").is_file(),
        "the cache is written"
    );
    // `zeff run` stops at the check: nothing is printed, not even the first statement.
    let o = zeff(&project, &["run"]);
    assert_eq!(code(&o), 1);
    assert_eq!(out(&o), "");
    assert!(
        err(&o).contains("error[Z0101]: no variable `aa` in `d`"),
        "{}",
        err(&o)
    );
    // Two errors in one script: both listed.
    std::fs::write(
        project.join("scripts/main.zeff"),
        "let d = import(\"data/small.csv\")\nd.mean(aa)\nd.summary([a, bb])\n",
    )
    .unwrap();
    let o = zeff(&project, &["check"]);
    assert_eq!(code(&o), 1);
    let text = err(&o);
    assert!(
        text.contains("no variable `aa` in `d`") && text.contains("no variable `bb` in `d`"),
        "{text}"
    );
    assert!(
        text.ends_with("scripts/main.zeff: 2 errors, 0 warnings\n"),
        "{text}"
    );
    // A missing file: the run-time mark, in the text and in `--format json`.
    std::fs::write(
        project.join("scripts/main.zeff"),
        "let m = import(\"data/missing.csv\")\nm.mean(zzz)\n",
    )
    .unwrap();
    let o = zeff(&project, &["check"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(
        err(&o).contains("is checked at run time: the file does not exist yet"),
        "{}",
        err(&o)
    );
    let o = zeff(&project, &["check", "--format", "json"]);
    assert_eq!(code(&o), 0);
    assert!(out(&o).contains("\"severity\": \"note\""), "{}", out(&o));
    assert!(out(&o).contains("checked at run time"), "{}", out(&o));
    // A stale cache: the file gains a column and loses one; the check sees the new file.
    std::fs::write(project.join("data/small.csv"), "a,c\n1,x\n3,y\n").unwrap();
    std::fs::write(
        project.join("scripts/main.zeff"),
        "let d = import(\"data/small.csv\")\nd.mean(a)\nd.mean(b)\n",
    )
    .unwrap();
    let o = zeff(&project, &["check"]);
    assert_eq!(code(&o), 1);
    let text = err(&o);
    assert!(text.contains("no variable `b` in `d`"), "{text}");
    assert!(
        text.contains("did you mean `a`?") || text.contains("the variables of `d` are"),
        "{text}"
    );
    let cache = std::fs::read_to_string(project.join(".zeff/schemas/schemas.json")).unwrap();
    assert!(
        cache.contains("[\"a\", \"Int\"], [\"c\", \"Str\"]"),
        "{cache}"
    );
    assert!(!cache.contains("\"b\""), "{cache}");
}

#[test]
fn zeff_check_reports_every_problem_and_exits_1() {
    let (_dir, project) = demo();
    std::fs::write(
        project.join("scripts/main.zeff"),
        "use stats\nlet wages = import(\"data/wages.csv\", heade: false)\nwges.maen(wage)\nlet trim = 3\nwages.mean(\"wage\")\ntrim(\" a \")\n",
    )
    .unwrap();
    let o = zeff(&project, &["check"]);
    assert_eq!(code(&o), 1);
    assert_eq!(out(&o), "");
    let text = err(&o);
    for code in ["Z0404", "Z0101", "Z0103", "W0101", "Z0401", "Z0304"] {
        assert!(text.contains(&format!("[{code}]")), "{code} in\n{text}");
    }
    assert!(
        text.ends_with("scripts/main.zeff: 5 errors, 1 warning\n"),
        "{text}"
    );
    insta::assert_snapshot!("check_with_problems", text);
}

#[test]
fn zeff_check_takes_a_script_and_refuses_one_that_is_not_there() {
    let (_dir, project) = demo();
    std::fs::write(project.join("scripts/clean.zeff"), "print(1)\n").unwrap();
    let o = zeff(&project, &["check", "scripts/clean.zeff"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(err(&o), "checked scripts/clean.zeff: no problems\n");
    let o = zeff(&project, &["check", "scripts/other.zeff"]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o).starts_with("error[Z0714]: no script `scripts/other.zeff` in the project"),
        "{}",
        err(&o)
    );
    insta::assert_snapshot!("no_such_script", err(&o));
    let o = zeff(&project, &["check", "../outside.zeff"]);
    assert_eq!(code(&o), 1);
    assert!(err(&o).starts_with("error[Z0701]"), "{}", err(&o));
    let o = zeff(&project, &["check", "a", "b"]);
    assert_eq!(code(&o), 1);
    assert!(err(&o).contains("takes at most one script"));
}

#[test]
fn a_parse_error_is_reported_by_zeff_check_too() {
    let (_dir, project) = demo();
    std::fs::write(project.join("scripts/main.zeff"), "let a = 5.\n").unwrap();
    let o = zeff(&project, &["check"]);
    assert_eq!(code(&o), 1);
    assert!(err(&o).contains("error[Z0310]"), "{}", err(&o));
    assert!(
        err(&o).ends_with("scripts/main.zeff: 1 error, 0 warnings\n"),
        "{}",
        err(&o)
    );
}

#[test]
fn a_project_that_pins_another_engine_is_exit_code_4() {
    let (_dir, project) = demo();
    let path = project.join("zeff.toml");
    let text = std::fs::read_to_string(&path)
        .unwrap()
        .replace(VERSION, "9.9.9");
    std::fs::write(&path, text).unwrap();
    let o = zeff(&project, &["run"]);
    assert_eq!(code(&o), 4);
    assert!(
        err(&o).starts_with("error[Z0710]: this project needs Zeff 9.9.9"),
        "{}",
        err(&o)
    );
    assert!(err(&o).contains("--> zeff.toml:3:8"));
    assert!(
        err(&o).contains("`zeff engine install 9.9.9` installs"),
        "{}",
        err(&o)
    );
    // Under `zeff engine use` the launcher is trying this engine on a project that pins
    // another, and says so: the pin is then not this run's to check.
    let tried = Command::new(env!("CARGO_BIN_EXE_zeff"))
        .args(["run"])
        .current_dir(&project)
        .env("ZEFF_ENGINE_USE", VERSION)
        .output()
        .expect("zeff runs");
    assert_eq!(code(&tried), 0, "{}", err(&tried));
    let o = zeff(&project, &["run"]);
    assert_eq!(code(&o), 4, "and only then");
}

/// The rewrite `zeff engine use --write` applies: a bare call that a built-in would capture
/// carries its full form in the record, in both positions of a call.
#[test]
fn a_captured_name_carries_its_rewrite() {
    let (_dir, project) = demo();
    std::fs::create_dir_all(project.join("functions")).unwrap();
    std::fs::write(
        project.join("functions/helpers.zeff"),
        "/// Twice a number.\n/// x: The number.\n/// returns: Its double.\n/// > helpers::mean(2.0)\n/// 4\nfn mean(x: Float) -> Float { 2.0 * x }\n",
    )
    .unwrap();
    std::fs::write(
        project.join("scripts/main.zeff"),
        "use functions::helpers\nlet a = mean(2.0)\nlet b = 3.0.mean()\nprint(a + b)\n",
    )
    .unwrap();
    let o = zeff(&project, &["check", "--format", "json"]);
    assert_eq!(code(&o), 1);
    let records = out(&o);
    for edit in [
        r#""fixes": [{"description": "write `helpers::mean`", "edits": [{"line": 2, "column": 9, "end_line": 2, "end_column": 13, "replacement": "helpers::mean"}]}]"#,
        r#""edits": [{"line": 3, "column": 13, "end_line": 3, "end_column": 17, "replacement": "helpers::mean"}]"#,
    ] {
        assert!(records.contains(edit), "{records}");
    }
    // Written as the record says, the script runs, and calls what it called.
    std::fs::write(
        project.join("scripts/main.zeff"),
        "use functions::helpers\nlet a = helpers::mean(2.0)\nlet b = 3.0.helpers::mean()\nprint(a + b)\n",
    )
    .unwrap();
    let o = zeff(&project, &["run"]);
    assert_eq!((code(&o), out(&o).as_str()), (0, "10\n"), "{}", err(&o));
}

#[test]
fn an_edition_this_engine_does_not_know_is_exit_code_4() {
    let (_dir, project) = demo();
    let path = project.join("zeff.toml");
    let text = std::fs::read_to_string(&path)
        .unwrap()
        .replace("preview", "2027");
    std::fs::write(&path, text).unwrap();
    let o = zeff(&project, &["check"]);
    assert_eq!(code(&o), 4);
    assert!(err(&o).contains("error[Z0706]"), "{}", err(&o));
}

#[test]
fn a_broken_project_file_is_reported_in_full_with_exit_code_1() {
    let (_dir, project) = demo();
    std::fs::write(
        project.join("zeff.toml"),
        "[project]\nname = 5\nnetwrk = true\n",
    )
    .unwrap();
    let o = zeff(&project, &["check"]);
    assert_eq!(code(&o), 1);
    let text = err(&o);
    assert!(
        text.contains("error[Z0713]: `name` in [project] must be text"),
        "{text}"
    );
    assert!(text.contains("unknown key `netwrk`"), "{text}");
    assert!(text.contains("[project] needs `zeff`"), "{text}");
    std::fs::write(project.join("zeff.toml"), "[project\n").unwrap();
    let o = zeff(&project, &["check"]);
    assert_eq!(code(&o), 1);
    assert!(err(&o).contains("error[Z0712]"));
}

#[test]
fn unknown_and_later_commands() {
    let dir = tempfile::tempdir().unwrap();
    let o = zeff(dir.path(), &["frobnicate"]);
    assert_eq!(code(&o), 1);
    assert!(err(&o).contains("unknown command `frobnicate`") && err(&o).contains("zeff help"));
    // The launcher's command, asked of an engine run on its own.
    let o = zeff(dir.path(), &["engine", "list"]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o).contains("`zeff engine` is answered by the launcher"),
        "{}",
        err(&o)
    );
    let o = zeff(dir.path(), &["doctor"]);
    assert!(
        code(&o) == 1 && err(&o).contains("`zeff doctor` is answered by the launcher"),
        "{}",
        err(&o)
    );
    let o = zeff(dir.path(), &["app"]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o).contains("not available in this release yet"),
        "{}",
        err(&o)
    );
    let o = zeff(dir.path(), &["version", "extra"]);
    assert_eq!(code(&o), 1);
}

// ----- zeff run -----

const WAGES: &str = "id,wage,hours\n1,23.4,40\n2,19.0,35\n3,31.2,\n";

#[test]
fn zeff_run_prints_the_mean_of_a_csv_column() {
    let (_dir, project) = demo();
    std::fs::write(project.join("data/wages.csv"), WAGES).unwrap();
    std::fs::write(
        project.join("scripts/main.zeff"),
        "let wages = import(\"data/wages.csv\")\nwages.mean(wage)\n",
    )
    .unwrap();
    let o = zeff(&project, &["run"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(out(&o), "24.53333\n");
    assert_eq!(
        err(&o),
        "note: data/wages.csv read as CSV: 3 rows × 3 variables, types guessed. CSV carries no labels, value labels or categories (line 1)\nnote: 1 value of hours read as NA: 1 empty cell (line 1)\n"
    );
}

#[test]
fn zeff_run_writes_output_to_stdout_and_messages_to_stderr() {
    let (_dir, project) = demo();
    std::fs::write(project.join("data/wages.csv"), WAGES).unwrap();
    std::fs::write(
        project.join("scripts/main.zeff"),
        "let wages = import(\"data/wages.csv\")\nwages.mean(hours)\nprint(\"done\")\n",
    )
    .unwrap();
    let o = zeff(&project.join("data"), &["run"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(out(&o), "37.5\ndone\n");
    assert_eq!(
        err(&o),
        "note: data/wages.csv read as CSV: 3 rows × 3 variables, types guessed. CSV carries no labels, value labels or categories (line 1)\nnote: 1 value of hours read as NA: 1 empty cell (line 1)\nwarning[W0201]: 1 row with NA in hours was skipped (line 2)\n"
    );
}

#[test]
fn zeff_run_stops_at_the_first_error_with_exit_code_1() {
    let (_dir, project) = demo();
    std::fs::write(project.join("data/wages.csv"), WAGES).unwrap();
    std::fs::write(
        project.join("scripts/main.zeff"),
        "let wages = import(\"data/wages.csv\")\nwages.mean(wge)\nprint(\"not reached\")\n",
    )
    .unwrap();
    let o = zeff(&project, &["run"]);
    assert_eq!(code(&o), 1);
    assert_eq!(out(&o), "");
    assert!(
        err(&o).starts_with("error[Z0101]: no variable `wge` in `wages`"),
        "{}",
        err(&o)
    );
    std::fs::write(project.join("scripts/main.zeff"), "foo\nbar\n").unwrap();
    let o = zeff(&project, &["run"]);
    assert_eq!(code(&o), 1);
    assert_eq!(err(&o).matches("error[").count(), 1, "the first error only");
}

#[test]
fn zeff_run_takes_a_script_and_needs_a_project() {
    let (_dir, project) = demo();
    std::fs::write(project.join("scripts/other.zeff"), "print(1, 2)\n").unwrap();
    let o = zeff(&project, &["run", "scripts/other.zeff"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(out(&o), "1 2\n");
    let o = zeff(&project, &["run", "scripts/none.zeff"]);
    assert_eq!(code(&o), 1);
    assert!(err(&o).starts_with("error[Z0714]"));
    let dir = tempfile::tempdir().unwrap();
    let o = zeff(dir.path(), &["run"]);
    assert_eq!(code(&o), 1);
    assert!(err(&o).starts_with("error[Z0709]"));
    let o = zeff(&project, &["run", "a", "b"]);
    assert_eq!(code(&o), 1);
    assert!(err(&o).contains("takes at most one script"));
}

#[test]
fn a_new_project_runs_to_nothing() {
    let (_dir, project) = demo();
    let o = zeff(&project, &["run"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(out(&o), "");
    assert_eq!(err(&o), "");
}

// ----- zeff help -----

#[test]
fn zeff_help_prints_a_functions_page() {
    let dir = tempfile::tempdir().unwrap();
    let o = zeff(dir.path(), &["help", "mean"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let text = out(&o);
    assert!(text.starts_with("mean: Mean of a variable"), "{text}");
    assert!(
        text.contains("\nUSAGE\n    data.mean(var, by: Vars, weights: Var, weight_type: frequency | analytic | sampling = sampling)\n"),
        "{text}"
    );
    assert!(text.contains("\nEXAMPLES\n"), "{text}");
    assert_eq!(err(&o), "");
    insta::assert_snapshot!("help_mean", text);
    insta::assert_snapshot!("help_import", out(&zeff(dir.path(), &["help", "import"])));
    insta::assert_snapshot!("help_print", out(&zeff(dir.path(), &["help", "print"])));
    // A function returning a result type lists the methods of that type under Value (section
    // 9.1), as sentences after the written text, grouped as the catalogue groups them.
    let reg = out(&zeff(dir.path(), &["help", "reg"]));
    let value = reg
        .split("\nVALUE\n")
        .nth(1)
        .and_then(|rest| rest.split("\nMISSING VALUES\n").next())
        .unwrap_or("")
        .replace("\n    ", " ");
    assert_eq!(
        value.trim(),
        "A `RegFit`, which prints as its summary. Result interface: summary, estimates, std_errors, p_values, ci, n_obs, export. Result plots: plot, coef_plot, residual_plot, influence_plot. Estimator interface: coef, vcov, fit_measures, predict, residuals, fitted, compare, test, margins, derive. Result methods: r_squared, influence, vif, design. Causal graphs: check.",
        "{reg}"
    );
    insta::assert_snapshot!("help_reg", reg);
}

/// `zeff help <name> --format json` (open decision #388): the page in its parts as one record
/// on a line, of the functions of the project too, with the text the command prints without
/// it; a name nothing has is the same error, and the usage text asks for a name.
#[test]
fn help_gives_a_page_as_data() {
    let dir = tempfile::tempdir().unwrap();
    let name = "page";
    assert_eq!(code(&zeff(dir.path(), &["new", name])), 0);
    let project = dir.path().join(name);
    std::fs::create_dir_all(project.join("functions")).unwrap();
    std::fs::write(
        project.join("functions/clean.zeff"),
        "/// Half of a number.\n/// x: The number.\n/// returns: Its half.\n/// > half(3)\n/// 1.5\nfn half(x: Float) -> Float { x / 2 }\n",
    )
    .unwrap();
    for (name, kind) in [
        ("mean", "function"),
        ("histogram", "functions"),
        ("wages", "dataset"),
        ("package plot", "package"),
        ("Z0101", "code"),
        ("methods", "methods"),
        ("half", "project"),
    ] {
        let page = zeff(&project, &["help", name]);
        let o = zeff(&project, &["help", name, "--format", "json"]);
        assert_eq!((code(&page), code(&o)), (0, 0), "{}", err(&o));
        let line = out(&o);
        assert_eq!(line.matches('\n').count(), 1, "{line}");
        let record: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(record["kind"], kind, "{name}");
        assert_eq!(record["name"], name);
        assert_eq!(record["text"], out(&page).as_str(), "{name}");
        assert!(record["page"].is_object(), "{name}");
    }
    let page = zeff(&project, &["help", "nothing_has_this"]);
    let o = zeff(&project, &["help", "nothing_has_this", "--format", "json"]);
    assert_eq!(code(&o), 1);
    assert_eq!((out(&o), err(&o)), (String::new(), err(&page)));
    let o = zeff(&project, &["help", "--format", "json"]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o).starts_with("error: `zeff help --format json` gives the page of a name, as in"),
        "{}",
        err(&o)
    );
}

// ----- zeff explain -----

/// `zeff explain` (Engine and Project Specification, section 2.1; Language Reference, section
/// 11.1, "Explained codes"; release 0.8.0, step 19): the page of an error and of a warning,
/// which is the page `zeff help <code>` prints; the codes by family when none is given; both
/// as JSON; and what is said of a code no page explains, of a word that is no code and of two
/// codes at once.
#[test]
fn zeff_explain_prints_a_codes_page_and_lists_the_codes() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["Z0402", "W1007"] {
        let o = zeff(dir.path(), &["explain", name]);
        assert_eq!(code(&o), 0, "{}", err(&o));
        assert_eq!(err(&o), "");
        let text = out(&o);
        assert!(text.starts_with(&format!("{name}: ")), "{text}");
        for part in ["\nMEANING\n", "\nCOMMON CAUSES\n", "\nEXAMPLE\n", "\nFIX\n"] {
            assert!(text.contains(part), "{name}: {part}");
        }
        assert_eq!(text, out(&zeff(dir.path(), &["help", name])), "{name}");
        insta::assert_snapshot!(format!("explain_{name}"), text);
        // The letter of a code in a small letter is the same code.
        let small = zeff(dir.path(), &["explain", &name.to_lowercase()]);
        assert_eq!(out(&small), text);
        // As JSON: one record on one line, with the parts and the page both ways.
        let o = zeff(dir.path(), &["--format", "json", "explain", name]);
        assert_eq!(code(&o), 0, "{}", err(&o));
        let record: serde_json::Value = serde_json::from_str(&out(&o)).unwrap();
        assert_eq!(out(&o).lines().count(), 1);
        assert_eq!(record["code"], name);
        assert_eq!(
            record["kind"],
            if name.starts_with('W') {
                "warning"
            } else {
                "error"
            }
        );
        assert_eq!(record["text"], text);
        assert_eq!(record["link"], format!("zeff://explain/{name}"));
        assert!(
            record["markdown"]
                .as_str()
                .is_some_and(|page| page.starts_with(&format!("# {name}: ")))
        );
        for part in ["title", "meaning", "fix"] {
            assert!(
                record[part].as_str().is_some_and(|t| !t.is_empty()),
                "{part}"
            );
        }
        for part in ["causes", "example"] {
            assert!(
                record[part].as_array().is_some_and(|l| !l.is_empty()),
                "{part}"
            );
        }
    }
    // What cannot be explained: exit code 1, nothing on standard output.
    let mut refused = String::new();
    for words in [
        vec!["explain", "Z9999"],
        vec!["explain", "mean"],
        vec!["explain", "Z0101", "Z0102"],
        vec!["--format", "json", "explain", "Z9999"],
    ] {
        let o = zeff(dir.path(), &words);
        assert_eq!(code(&o), 1, "{words:?}");
        assert_eq!(out(&o), "", "{words:?}");
        refused.push_str(&format!("$ zeff {}\n{}\n", words.join(" "), err(&o)));
    }
    insta::assert_snapshot!("explain_refused", refused);
    // No code: the codes by family, every code of the engine once.
    let o = zeff(dir.path(), &["explain"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let list = out(&o);
    let codes = zeff_engine::explain::codes();
    assert!(
        list.starts_with(&format!(
            "{} codes are explained. `zeff explain <code>` prints a code's page.\n",
            codes.len()
        )),
        "{list}"
    );
    for name in &codes {
        assert_eq!(
            list.lines()
                .filter(|line| line.starts_with(&format!("    {name}  ")))
                .count(),
            1,
            "{name}"
        );
    }
    insta::assert_snapshot!("explain_list", list);
    // As JSON: a record to a code.
    let o = zeff(dir.path(), &["--format", "json", "explain"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let records: Vec<serde_json::Value> = out(&o)
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), codes.len());
    assert_eq!(
        records[0],
        serde_json::json!({
            "code": "Z0001",
            "kind": "error",
            "family": "Z00xx",
            "area": "Errors a script raises itself",
            "title": "the script stopped itself with error()",
        })
    );
    // It needs no project, and writes nothing but its answer.
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

// ----- zeff report-bug -----

/// `zeff report-bug` (Engine and Project Specification, section 2.1; Language Reference,
/// section 11.1, "Bug reports"; release 0.8.0, step 20a): a report of a failing script written
/// into `.zeff/reports/`, with the data only where `--include-data` asks; a result believed
/// wrong reported with its reference; and exit code 1, with nothing written, where there is
/// nothing to report or the command is not given as it must be.
#[test]
fn zeff_report_bug_writes_a_report_for_the_user_to_read() {
    let (_dir, project) = demo();
    std::fs::create_dir_all(project.join("data")).unwrap();
    std::fs::write(
        project.join("data/pay.csv"),
        "worker,firm,wage\n1,10,23.5\n2,10,19.0\n3,20,31.25\n",
    )
    .unwrap();
    std::fs::write(
        project.join("data/firms.csv"),
        "firm,size,wage\n10,120,1\n20,45,2\n",
    )
    .unwrap();
    let script = "let wages = dataset(wages)\nwages.summary([wage])\nlet pay = import(\"data/pay.csv\")\nlet firms = import(\"data/firms.csv\")\nlet joined = pay.merge(firms, on: firm)\njoined\n";
    std::fs::write(project.join("scripts/main.zeff"), script).unwrap();
    let reports = project.join(".zeff/reports");
    let listed = |folder: &Path| -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder)
            .map(|entries| {
                entries
                    .flatten()
                    .map(|entry| entry.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    };
    let mut said = String::new();
    let mut tell = |words: &[&str], o: &Output| {
        said.push_str(&format!(
            "$ zeff {}\n{}{}exit code {}\n\n",
            words.join(" "),
            out(o),
            err(o),
            code(o)
        ));
    };
    // An error: one file, named after the script and the code, and nothing of the data.
    let o = zeff(&project, &["report-bug"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(err(&o), "");
    tell(&["report-bug"], &o);
    let names = listed(&reports);
    assert_eq!(names.len(), 1, "{names:?}");
    assert!(names[0].starts_with("main-Z0604-") && names[0].ends_with(".md"));
    assert!(out(&o).starts_with(&format!("report written: .zeff/reports/{}\n", names[0])));
    let report = std::fs::read_to_string(reports.join(&names[0])).unwrap();
    assert!(report.starts_with("# Zeff bug report: an error, Z0604\n"));
    assert!(report.contains(&format!("- version: {VERSION}\n- edition: preview\n")));
    assert!(report.contains(&format!(
        "- platform: {} {}\n",
        std::env::consts::ARCH,
        std::env::consts::OS
    )));
    assert!(report.contains("3 of the 6 statements of\n`scripts/main.zeff` (lines 3, 4 and 5)"));
    assert!(!report.contains("wages.summary"));
    for value in ["23.5", "31.25", "120"] {
        assert!(!report.contains(value), "{value}:\n{report}");
    }
    // The same failure again: the same file, not a second one.
    assert_eq!(code(&zeff(&project, &["report-bug"])), 0);
    assert_eq!(listed(&reports), names);
    // With the data: a second report, and the two files beside it, each shrunk to the lines
    // the failure needs, its first line and one row; the project's own files are untouched.
    let o = zeff(&project, &["report-bug", "--include-data"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    tell(&["report-bug", "--include-data"], &o);
    let all = listed(&reports);
    assert_eq!(all.len(), 3, "{all:?}");
    let folder = all.iter().find(|name| name.ends_with("-data")).unwrap();
    let shrunk = std::fs::read_to_string(reports.join(folder).join("data/pay.csv")).unwrap();
    assert_eq!(shrunk.lines().count(), 2, "{shrunk}");
    assert!(shrunk.starts_with("worker,firm,wage\n"), "{shrunk}");
    assert_eq!(
        listed(&reports.join(folder).join("data")),
        ["firms.csv", "pay.csv"]
    );
    assert_eq!(
        std::fs::read_to_string(project.join("data/pay.csv")).unwrap(),
        "worker,firm,wage\n1,10,23.5\n2,10,19.0\n3,20,31.25\n"
    );
    // With made-up values: a third report; no value of the files is in what it brings.
    let o = zeff(&project, &["report-bug", "--synthetic"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    tell(&["report-bug", "--synthetic"], &o);
    let all = listed(&reports);
    assert_eq!(all.len(), 5, "{all:?}");
    let made_up = all
        .iter()
        .find(|name| name.ends_with("-data") && *name != folder)
        .unwrap();
    for file in ["data/pay.csv", "data/firms.csv"] {
        let text = std::fs::read_to_string(reports.join(made_up).join(file)).unwrap();
        assert_eq!(text.lines().count(), 2, "{text}");
        for value in ["23.5", "19.0", "31.25", "120", "45"] {
            assert!(!text.contains(value), "{file}: {value} in {text}");
        }
    }
    // Nothing but the reports was written: the script's runs left no file in the project.
    assert!(listed(&project.join("output")).is_empty());
    assert_eq!(listed(&project.join("data")), ["firms.csv", "pay.csv"]);
    // A result believed wrong, with its reference; and a script named.
    std::fs::write(
        project.join("scripts/mean.zeff"),
        "let pay = import(\"data/pay.csv\")\nprint(\"a line between\")\npay.mean(wage)\n",
    )
    .unwrap();
    std::fs::write(project.join("r.txt"), "[1] 24.58334\n").unwrap();
    let words = [
        "report-bug",
        "scripts/mean.zeff",
        "--line",
        "3",
        "--reference",
        "r.txt",
    ];
    let o = zeff(&project, &words);
    assert_eq!(code(&o), 0, "{}", err(&o));
    tell(&words, &o);
    let wrong = listed(&reports)
        .into_iter()
        .find(|name| name.starts_with("mean-wrong-result-"))
        .unwrap();
    let report = std::fs::read_to_string(reports.join(wrong)).unwrap();
    assert!(report.contains(
        "The reference it should agree with, as given in `r.txt`:\n\n    [1] 24.58334\n"
    ));
    assert!(report.contains("2 of the 3 statements"));
    // Nothing to report, and the command not given as it must be: exit code 1, nothing written.
    let before = listed(&reports);
    for words in [
        &["report-bug", "scripts/mean.zeff"][..],
        &["report-bug", "scripts/mean.zeff", "--line", "3"],
        &["report-bug", "scripts/mean.zeff", "--reference", "r.txt"],
        &[
            "report-bug",
            "scripts/mean.zeff",
            "--line",
            "9",
            "--reference",
            "r.txt",
        ],
        &[
            "report-bug",
            "scripts/mean.zeff",
            "--line",
            "3",
            "--reference",
            "nowhere.txt",
        ],
        &["report-bug", "--line", "5", "--reference", "r.txt"],
        &["report-bug", "--line", "0"],
        &["report-bug", "scripts/nowhere.zeff"],
        &["report-bug", "scripts/main.zeff", "scripts/mean.zeff"],
        &["run", "--include-data"],
    ] {
        let o = zeff(&project, words);
        assert_eq!(code(&o), 1, "{words:?}");
        assert_eq!(out(&o), "", "{words:?}");
        tell(words, &o);
    }
    assert_eq!(listed(&reports), before);
    // The names of the files hold a digest of the report, which the platform line is part of:
    // the stored text has them and the platform's file error left out.
    let digest = |text: &str| -> String {
        let mut cleaned = text.to_string();
        for stem in ["main-Z0604-", "mean-wrong-result-"] {
            let mut out = String::new();
            let mut rest = cleaned.as_str();
            while let Some(at) = rest.find(stem) {
                let end = at + stem.len();
                out.push_str(&rest[..end]);
                out.push_str("<digest>");
                rest = &rest[end + 8..];
            }
            out.push_str(rest);
            cleaned = out;
        }
        cleaned
            .lines()
            .map(|line| match line.split_once("`nowhere.txt`: ") {
                Some((before, _)) => format!("{before}`nowhere.txt`: <the system's message>"),
                None => line.to_string(),
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    insta::assert_snapshot!("report_bug", digest(&said));
    // Outside a project there is nothing to run.
    let outside = tempfile::tempdir().unwrap();
    let o = zeff(outside.path(), &["report-bug"]);
    assert_eq!(code(&o), 1);
    assert!(err(&o).contains("Z0709"), "{}", err(&o));
}

/// The four issue templates (testing handbook, section 3; release 0.8.0, step 20c): a wrong
/// result, with its reference required; a crash or an internal error; an unclear message;
/// slow. Each asks for the version, and names no command and no option that `zeff help` does
/// not have.
#[test]
fn the_issue_templates_ask_for_what_a_report_needs() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/ISSUE_TEMPLATE");
    let mut names: Vec<String> = std::fs::read_dir(&folder)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "1-wrong-result.yml",
            "2-crash-or-internal-error.yml",
            "3-unclear-message.yml",
            "4-slow.yml"
        ]
    );
    let dir = tempfile::tempdir().unwrap();
    let usage = out(&zeff(dir.path(), &["help"]));
    // The parts of a form: each begins `  - type:`, and one that must be filled says so.
    let required = |text: &str, id: &str| -> bool {
        text.split("\n  - type: ")
            .find(|part| part.contains(&format!("\n    id: {id}\n")))
            .is_some_and(|part| {
                part.trim_end()
                    .ends_with("\n    validations:\n      required: true")
            })
    };
    for name in &names {
        let text = std::fs::read_to_string(folder.join(name)).unwrap();
        for key in ["name: ", "description: ", "title: \"", "body:\n"] {
            assert!(
                text.lines()
                    .any(|line| line.starts_with(key.trim_end_matches('\n'))),
                "{name}: no `{key}`"
            );
        }
        assert!(
            required(&text, "version"),
            "{name}: the version is asked for"
        );
        // Every command and option a template names is the command line's own.
        for (at, _) in text.match_indices("`zeff ") {
            let command: String = text[at + 6..]
                .chars()
                .take_while(|c| c.is_ascii_lowercase() || *c == '-')
                .collect();
            assert!(
                usage.contains(&format!("\n  {command} "))
                    || usage.contains(&format!("\n  {command}\n")),
                "{name}: `zeff {command}` is not a command of `zeff help`"
            );
        }
        for word in text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')) {
            if word.starts_with("--") && word.len() > 2 {
                assert!(
                    usage.contains(&format!("  {word} ")) || usage.contains(&format!(", {word} ")),
                    "{name}: `{word}` is not an option of `zeff help`"
                );
            }
        }
    }
    let wrong = std::fs::read_to_string(folder.join("1-wrong-result.yml")).unwrap();
    for id in ["statements", "printed", "reference", "data"] {
        assert!(required(&wrong, id), "a wrong result needs `{id}`");
    }
    assert!(!required(&wrong, "report"));
    let crash = std::fs::read_to_string(folder.join("2-crash-or-internal-error.yml")).unwrap();
    assert!(required(&crash, "message") && required(&crash, "statements"));
    let unclear = std::fs::read_to_string(folder.join("3-unclear-message.yml")).unwrap();
    assert!(required(&unclear, "message") && required(&unclear, "unclear"));
    let slow = std::fs::read_to_string(folder.join("4-slow.yml")).unwrap();
    assert!(required(&slow, "size") && required(&slow, "time"));
}

#[test]
fn zeff_help_lists_the_pages_of_the_language_and_opens_one() {
    // Open decision #211, item 8: the pages of the language, one by its name, quoted or not,
    // and the page of a word of the language that no function has.
    let dir = tempfile::tempdir().unwrap();
    let list = zeff(dir.path(), &["help", "language"]);
    assert_eq!(code(&list), 0, "{}", err(&list));
    let text = out(&list);
    assert!(
        text.starts_with(&format!(
            "The language: Zeff {}, ",
            env!("CARGO_PKG_VERSION")
        )),
        "{text}"
    );
    assert!(text.contains("\n    Missing values "), "{text}");
    let page = zeff(dir.path(), &["help", "language", "missing", "values"]);
    assert_eq!(code(&page), 0, "{}", err(&page));
    insta::assert_snapshot!("help_language", out(&page));
    let quoted = zeff(dir.path(), &["help", "language", "Missing values"]);
    assert_eq!(out(&quoted), out(&page));
    // A word of the language: `zeff help NA`, and `zeff help let`.
    assert_eq!(out(&zeff(dir.path(), &["help", "NA"])), out(&page));
    assert!(
        out(&zeff(dir.path(), &["help", "let"])).starts_with("Names and `let`: the language\n")
    );
    let none = zeff(dir.path(), &["help", "language", "zzz"]);
    assert_eq!(code(&none), 1);
    assert_eq!(
        err(&none),
        "error: no page of the language is called `zzz`. `zeff help language` lists the pages\n"
    );
}

#[test]
fn zeff_help_lists_the_methods_and_opens_one() {
    // Open decision #211, stage 2: the index of methods, and a method's page by its name,
    // quoted or not and in either case of its letters.
    let dir = tempfile::tempdir().unwrap();
    let index = zeff(dir.path(), &["help", "methods"]);
    assert_eq!(code(&index), 0, "{}", err(&index));
    let text = out(&index);
    assert!(
        text.starts_with(&format!(
            "Index of methods: Zeff {}, ",
            env!("CARGO_PKG_VERSION")
        )),
        "{text}"
    );
    assert!(
        text.contains("\nLinear regression\n    Ordinary least squares"),
        "{text}"
    );
    assert_eq!(out(&zeff(dir.path(), &["help", "method"])), text);
    let page = zeff(
        dir.path(),
        &["help", "method", "clustered", "standard", "errors"],
    );
    assert_eq!(code(&page), 0, "{}", err(&page));
    insta::assert_snapshot!("help_method", out(&page));
    let quoted = zeff(dir.path(), &["help", "method", "Clustered standard errors"]);
    assert_eq!(out(&quoted), out(&page));
    let near = zeff(
        dir.path(),
        &["help", "method", "clustered", "standard", "error"],
    );
    assert_eq!(code(&near), 1);
    assert_eq!(
        err(&near),
        "error: no method is called `clustered standard error`. Did you mean `Clustered standard errors`?\n"
    );
    let none = zeff(dir.path(), &["help", "method", "zzz"]);
    assert_eq!(
        err(&none),
        "error: no method is called `zzz`. `zeff help methods` lists the methods\n"
    );
}

#[test]
fn zeff_help_lists_a_package_and_says_when_a_function_arrives() {
    let dir = tempfile::tempdir().unwrap();
    let o = zeff(dir.path(), &["help", "data"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    insta::assert_snapshot!("help_data", out(&o));
    let core = zeff(dir.path(), &["help", "core"]);
    assert!(
        out(&core).starts_with("core: tier 0, 75 of 79 functions in this release"),
        "{}",
        out(&core)
    );
    // A function placed in a release before 1.0 is named with that release (the releases
    // 0.12.0 to 0.17.0, open decision #480), and its further options that stay after 1.0 follow.
    let sooner = zeff(dir.path(), &["help", "did"]);
    assert_eq!(code(&sooner), 0);
    assert!(
        out(&sooner).starts_with("`did` arrives with release 0.15.0, in the `quasi` package: ")
            && out(&sooner)
                .contains("\n`did` arrives with a release after 1.0, in the `quasi` package: "),
        "{}",
        out(&sooner)
    );
    // One that stays on the roadmap comes after 1.0.
    let later = zeff(dir.path(), &["help", "DidFit.combine"]);
    assert_eq!(code(&later), 0);
    assert!(
        out(&later)
            .starts_with("`combine` arrives with a release after 1.0, in the `quasi` package: "),
        "{}",
        out(&later)
    );
    // A name with two homes, one shipped (`data`'s `aggregate`, release 0.6.0) and one to come
    // (`plot`'s, after 1.0): the page, then the line that says when the other arrives.
    let two_homes = zeff(dir.path(), &["help", "aggregate"]);
    let text = out(&two_homes);
    assert!(
        text.starts_with("aggregate: One row per group with reducers"),
        "{text}"
    );
    assert!(
        text.trim_end()
            .lines()
            .last()
            .is_some_and(|l| l.starts_with(
                "Another `aggregate`, of the `plot` package, arrives with a release after 1.0: "
            )),
        "{text}"
    );
    // A name of two functions (open decision #215; release 0.10.0, step 32): `core`'s
    // `append` of a list and `data`'s of a frame. The bare name is answered with a chooser
    // that tells them apart by what each is called on, and no line about a later release;
    // each form has its page, titled by what it is called on.
    let two_tiers = zeff(dir.path(), &["help", "append"]);
    let text = out(&two_tiers);
    assert!(
        text.starts_with("append is two functions. Choose one by what it is called on.\n\nappend of a list: A new list with an item added\n"),
        "{text}"
    );
    assert!(
        text.contains("\nappend of a frame: Stack another frame's rows below")
            && text.contains("    core package, its page: zeff help append of a list\n")
            && text.contains("    data package, its page: zeff help append of a frame\n")
            && !text.contains("arrives with"),
        "{text}"
    );
    let one = zeff(dir.path(), &["help", "append", "of", "a", "frame"]);
    assert_eq!(code(&one), 0);
    assert!(
        out(&one).starts_with("append of a frame: Stack another frame's rows below"),
        "{}",
        out(&one)
    );
    assert!(out(&one).contains("\nUSAGE\n") && !out(&one).contains("of a list"));
    // The words may be given as one argument, and the article left out.
    let quoted = zeff(dir.path(), &["help", "append of frame"]);
    assert_eq!(out(&quoted), out(&one));
    // A form the name does not have says which it has.
    let none = zeff(dir.path(), &["help", "append", "of", "a", "plot"]);
    assert_eq!(code(&none), 1);
    assert_eq!(
        err(&none),
        "error: `append` is not called on a plot. Ask for `zeff help append of a list` or `zeff help append of a frame`\n"
    );
    // A name with one function is its page, whatever is asked of it.
    let single = zeff(dir.path(), &["help", "mean"]);
    assert!(out(&single).starts_with("mean: "), "{}", out(&single));
    // Frames in `data`, results in `results`: the same, by the same rule.
    let two_shipped = zeff(dir.path(), &["help", "summary"]);
    assert!(
        out(&two_shipped).starts_with("summary is two functions. Choose one by what it is called on.\n\nsummary of a frame: Table of N, missing, mean, SD, min and max\n"),
        "{}",
        out(&two_shipped)
    );
    assert!(
        out(&two_shipped)
            .contains("\nsummary of a result: The printed summary of a result as a table\n")
            && !out(&two_shipped).contains("arrives with"),
        "{}",
        out(&two_shipped)
    );
    // A package that shares its name with a function (open decision #216, part 1): the
    // function's page, or the chooser, says so, and `zeff help package <name>` lists it.
    for (name, first) in [
        ("text", "text: tier 1, "),
        ("plot", "plot: tier 1, "),
        (
            "datasets",
            "datasets: tier 1, 2 of 2 functions in this release\n\n  dataset ",
        ),
    ] {
        let page = zeff(dir.path(), &["help", name]);
        assert!(
            out(&page).ends_with(&format!(
                "\n`{name}` is also the name of a package: `zeff help package {name}` lists its functions\n"
            )),
            "{}",
            out(&page)
        );
        let listed = zeff(dir.path(), &["help", "package", name]);
        assert_eq!(code(&listed), 0);
        assert!(out(&listed).starts_with(first), "{}", out(&listed));
    }
    // Any package may be asked for so, and one that does not exist is refused.
    assert_eq!(
        out(&zeff(dir.path(), &["help", "package", "publish"])),
        out(&zeff(dir.path(), &["help", "publish"]))
    );
    let no_package = zeff(dir.path(), &["help", "package", "mean"]);
    assert_eq!(code(&no_package), 1);
    assert!(
        err(&no_package).starts_with("error: no package is called `mean`"),
        "{}",
        err(&no_package)
    );
    // A package's name written nearly right is offered; a name with one function only may be
    // asked for with what it is called on, and a name that is no function says so (found in
    // the coverage report of 10 December 2026, release 0.10.0, step 49a4).
    let near = zeff(dir.path(), &["help", "package", "plott"]);
    assert_eq!(code(&near), 1);
    assert_eq!(
        err(&near),
        "error: no package is called `plott`. Did you mean `plot`?\n"
    );
    assert_eq!(
        out(&zeff(dir.path(), &["help", "reg of a frame"])),
        out(&zeff(dir.path(), &["help", "reg"]))
    );
    let no_function = zeff(dir.path(), &["help", "nosuch of a frame"]);
    assert_eq!(code(&no_function), 1);
    assert!(
        err(&no_function).starts_with("error: no function or package is called `nosuch`"),
        "{}",
        err(&no_function)
    );
    // A package with a function to come before 1.0 and none yet said "its first arrives with
    // release ...": `glm` until release 0.9.0, step 2, `measure` until release 0.10.0, step
    // 10, and `publish` until step 24 of that release, where `report` moved into it. No
    // package of the catalogue is in that state now, so the line is not written by this
    // engine; `publish` lists what it has (both of its functions since step 27, where `cite`
    // arrived), and a package whose functions all come after 1.0 says so.
    let package_part = zeff(dir.path(), &["help", "publish"]);
    assert_eq!(
        out(&package_part),
        "publish: tier 1, 2 of 2 functions in this release\n\n  cite     Citation details, as a table of references\n  report   Publication table of several regressions\n"
    );
    let package_later = zeff(dir.path(), &["help", "web"]);
    assert_eq!(
        out(&package_later),
        "the `web` package has no function in this release. It is on the roadmap after 1.0\n"
    );
}

#[test]
fn zeff_help_refuses_an_unknown_name_with_a_hint() {
    let dir = tempfile::tempdir().unwrap();
    let o = zeff(dir.path(), &["help", "maen"]);
    assert_eq!(code(&o), 1);
    assert_eq!(
        err(&o),
        "error: no function or package is called `maen`. Did you mean `mean`?\n"
    );
    assert_eq!(out(&o), "");
    let o = zeff(dir.path(), &["help", "zzzz"]);
    assert_eq!(code(&o), 1);
    assert!(err(&o).contains("`zeff help data` the functions of a package"));
    let o = zeff(dir.path(), &["help", "a", "b"]);
    assert_eq!(code(&o), 1);
}

#[test]
fn every_sample_project_runs_to_its_stored_output() {
    for name in [
        "first_engine",
        "data_cleaning",
        "simulation",
        "regression",
        "user_functions",
        "panel",
        "tests",
        "instruments",
        "binary",
        "causal_graph",
        "replication",
    ] {
        // The sample is run in a copy of its folder, so that the repository's own keeps
        // no record and no cache of the tests' runs.
        let stored = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../samples/{name}"));
        let dir = tempfile::tempdir().unwrap();
        let sample = dir.path().join(name);
        copy_project(&stored, &sample);
        let o = zeff(&sample, &["run"]);
        assert_eq!(code(&o), 0, "{name}: {}", err(&o));
        let stdout = std::fs::read(sample.join("expected/stdout.txt")).unwrap();
        let stderr = std::fs::read(sample.join("expected/stderr.txt")).unwrap();
        assert!(
            o.stdout == stdout,
            "the output of samples/{name} changed; regenerate expected/stdout.txt with `zeff run` there if that is intended:\n{}",
            out(&o)
        );
        assert!(
            err(&o).as_bytes() == stderr,
            "the messages of samples/{name} changed:\n{}",
            err(&o)
        );
        // The run's record, in the form this engine writes: read back, it is written again
        // to the same bytes, so that it holds every member of the schema and no other.
        let named = recorded(&o).unwrap_or_else(|| panic!("{name}: no record"));
        let kept = std::fs::read_to_string(sample.join(&named).join("run.json")).unwrap();
        let record = zeff_engine::run_record::Record::read(&kept)
            .unwrap_or_else(|| panic!("{name}: the record does not read:\n{kept}"));
        assert_eq!(record.text(), kept, "{name}");
        assert_eq!(record.exit_code, 0, "{name}");
        assert!(
            record.statements.iter().all(|s| s.ran && !s.failed),
            "{name}"
        );
        // The hash of each statement's result (step 28b), which names no machine and no
        // engine: the same wherever the project runs, and held as stored on every target.
        let results: String = record
            .statements
            .iter()
            .map(|s| format!("{} {}\n", s.index, s.result.as_deref().unwrap_or("none")))
            .collect();
        let stored_results = std::fs::read(sample.join("expected/results.txt")).unwrap();
        assert!(
            results.as_bytes() == stored_results,
            "the results of samples/{name} changed; where that is intended, expected/results.txt is now:\n{results}"
        );
        let checked = zeff(&sample, &["check"]);
        assert_eq!(code(&checked), 0, "{name}: {}", err(&checked));
        // Cached and fresh runs (step 30a; section 12 of the Engine and Project
        // Specification): a second run, which takes from the result cache what the first
        // kept, and a run with `--fresh`, which takes nothing, print the same bytes and
        // record the same results. Which statements are slow enough to be kept differs from
        // one machine to the next, so that is not held here.
        assert!(record.statements.iter().all(|s| !s.cached), "{name}");
        for options in [&["run"][..], &["run", "--fresh"], &["run"]] {
            let again = zeff(&sample, options);
            assert_eq!(code(&again), 0, "{name} {options:?}: {}", err(&again));
            assert!(
                again.stdout == stdout,
                "{name} {options:?}:\n{}",
                out(&again)
            );
            assert!(
                err(&again).as_bytes() == stderr,
                "{name} {options:?}:\n{}",
                err(&again)
            );
            let record = record_of(&sample, &again);
            let results: String = record
                .statements
                .iter()
                .map(|s| format!("{} {}\n", s.index, s.result.as_deref().unwrap_or("none")))
                .collect();
            assert!(
                results.as_bytes() == stored_results,
                "{name} {options:?}:\n{results}"
            );
            if options.contains(&"--fresh") {
                assert!(record.statements.iter().all(|s| !s.cached), "{name}");
            }
        }
    }
}

/// The result cache through the program (Engine and Project Specification, section 8.3,
/// point 4; release 0.11.0, step 30a): a statement that takes long enough is kept, a second
/// run takes it from the cache and its record says so, and `--fresh` computes it.
#[test]
fn zeff_run_takes_a_slow_statement_from_the_cache_and_fresh_computes_it() {
    let (_dir, project) = demo();
    // A million numbers sorted: far over the hundredth of a second from which a result is
    // kept, on any machine.
    std::fs::write(
        project.join("scripts/main.zeff"),
        "let big = frame(x = dist.normal().draw(n: 1000000, seed: 1)).sort(x)\n\
let n = 2\n\
print(big.head(n))\n",
    )
    .unwrap();
    let cached = |o: &Output| -> Vec<bool> {
        record_of(&project, o)
            .statements
            .iter()
            .map(|s| s.cached)
            .collect()
    };
    let first = zeff(&project, &["run"]);
    assert_eq!(code(&first), 0, "{}", err(&first));
    assert_eq!(cached(&first), [false, false, false]);
    assert!(project.join(".zeff/cache/results/tables").is_dir());
    // The second run takes the frame; a statement of no length is computed sooner than read.
    let second = zeff(&project, &["run"]);
    assert_eq!(code(&second), 0, "{}", err(&second));
    assert!(cached(&second)[0], "{:?}", cached(&second));
    assert!(!cached(&second)[1]);
    assert_eq!(second.stdout, first.stdout);
    assert_eq!(err(&second), err(&first));
    // `--fresh` takes nothing, and keeps what it computes for the run after it.
    let fresh = zeff(&project, &["run", "--fresh"]);
    assert_eq!(code(&fresh), 0, "{}", err(&fresh));
    assert_eq!(cached(&fresh), [false, false, false]);
    assert_eq!(fresh.stdout, first.stdout);
    let after = zeff(&project, &["run"]);
    assert!(cached(&after)[0]);
    assert_eq!(after.stdout, first.stdout);
    // The statement edited: it is computed, and the edit is seen.
    std::fs::write(
        project.join("scripts/main.zeff"),
        "let big = frame(x = dist.normal().draw(n: 1000000, seed: 2)).sort(x)\n\
let n = 2\n\
print(big.head(n))\n",
    )
    .unwrap();
    let edited = zeff(&project, &["run"]);
    assert_eq!(cached(&edited), [false, false, false]);
    assert_ne!(edited.stdout, first.stdout);
    // The cache thrown away: the run computes, and prints what it printed.
    std::fs::remove_dir_all(project.join(".zeff/cache")).unwrap();
    let cleared = zeff(&project, &["run"]);
    assert_eq!(cached(&cleared), [false, false, false]);
    assert_eq!(cleared.stdout, edited.stdout);
    // The option is `run`'s.
    let o = zeff(&project, &["check", "--fresh"]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o).contains("`--fresh` applies to `zeff run`"),
        "{}",
        err(&o)
    );
}

/// The room of the cache through the program (Engine and Project Specification, section
/// 8.3, point 7; open decision #422; release 0.11.0, step 30c): `cache = "<size>"` in
/// `zeff.toml` is the most the cache may take, and a run of a cache that is over it removes
/// what was used longest ago and never what it used itself.
#[test]
fn zeff_run_keeps_the_cache_within_the_room_the_project_gives_it() {
    let (_dir, project) = demo();
    // Two scripts that each keep a sorted frame of a million numbers, some 8 MB.
    for (name, seed) in [("main", 1), ("other", 2)] {
        std::fs::write(
            project.join(format!("scripts/{name}.zeff")),
            format!(
                "let big = frame(x = dist.normal().draw(n: 1000000, seed: {seed})).sort(x)\n\
print(big.head(2))\n"
            ),
        )
        .unwrap();
    }
    let tables = || -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(project.join(".zeff/cache/results/tables"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".arrow"))
            .collect();
        names.sort();
        names
    };
    let took_the_frame = |o: &Output| record_of(&project, o).statements[0].cached;
    let first = zeff(&project, &["run"]);
    assert_eq!(code(&first), 0, "{}", err(&first));
    let of_main = tables();
    assert_eq!(of_main.len(), 1);
    let other = zeff(&project, &["run", "scripts/other.zeff"]);
    assert_eq!(code(&other), 0, "{}", err(&other));
    // With the room a project has unless it says otherwise, both frames are kept.
    assert_eq!(tables().len(), 2);
    assert!(project.join(".zeff/cache/room.json").is_file());
    assert!(project.join(".zeff/cache/uses/2.json").is_file());
    // The project gives its cache a megabyte. A run keeps what it used itself, which is
    // more than that, and removes the rest.
    let toml = std::fs::read_to_string(project.join("zeff.toml")).unwrap();
    let with_room = |room: &str| {
        toml.replacen(
            "[project]\n",
            &format!("[project]\ncache = \"{room}\"\n"),
            1,
        )
    };
    assert_ne!(with_room("1MB"), toml);
    std::fs::write(project.join("zeff.toml"), with_room("1MB")).unwrap();
    let again = zeff(&project, &["run"]);
    assert_eq!(code(&again), 0, "{}", err(&again));
    assert!(took_the_frame(&again));
    assert_eq!(again.stdout, first.stdout);
    assert_eq!(tables(), of_main);
    // The other script computes its frame again, prints what it printed, and its frame is
    // now the one that is kept.
    let recomputed = zeff(&project, &["run", "scripts/other.zeff"]);
    assert_eq!(code(&recomputed), 0, "{}", err(&recomputed));
    assert!(!took_the_frame(&recomputed));
    assert_eq!(recomputed.stdout, other.stdout);
    assert_eq!(tables().len(), 1);
    assert_ne!(tables(), of_main);
    // A room that is no size is refused where the project is opened.
    std::fs::write(project.join("zeff.toml"), with_room("plenty")).unwrap();
    let refused = zeff(&project, &["run"]);
    assert_eq!(code(&refused), 1);
    assert!(
        err(&refused).contains("`cache = \"plenty\"` is not a size"),
        "{}",
        err(&refused)
    );
}

/// `zeff run --replay` (Engine and Project Specification, section 2.1; Language Reference,
/// section 3.8; open decision #419): a script that reads the clock gives what its last
/// recorded run gave, and a call the record has no reading for reads the clock and says so.
#[test]
fn zeff_run_replay_gives_the_clock_the_last_recorded_run_read() {
    let (_dir, project) = demo();
    let script = project.join("scripts/main.zeff");
    // No run is recorded yet: the clock is read, and the note says why.
    std::fs::write(&script, "let at = now()\nprint(at)\nprint(today())\n").unwrap();
    let none = zeff(&project, &["run", "--replay"]);
    assert_eq!(code(&none), 0, "{}", err(&none));
    assert!(
        err(&none)
            .contains("`--replay` had no value for this call: no run of this script is recorded"),
        "{}",
        err(&none)
    );
    // That run is recorded. A later one replays it to the microsecond, and names it.
    let first = record_of(&project, &none);
    assert_eq!(first.clock.len(), 2);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let again = zeff(&project, &["run", "--replay"]);
    assert_eq!(code(&again), 0, "{}", err(&again));
    assert_eq!(again.stdout, none.stdout);
    assert!(
        err(&again).contains(&format!(
            "now() took the recorded value: {}",
            first.clock[0].value
        )),
        "{}",
        err(&again)
    );
    assert!(
        err(&again).contains(&format!("the run {} read", first.id)),
        "{}",
        err(&again)
    );
    // The replayed run is a record like any other, and can be replayed in its turn.
    let second = record_of(&project, &again);
    assert_eq!(second.clock, first.clock);
    assert_ne!(second.id, first.id);
    let third = zeff(&project, &["run", "--replay"]);
    assert_eq!(third.stdout, none.stdout);
    assert!(err(&third).contains(&format!("the run {} read", second.id)));
    // Without the option the clock is read, and has moved on.
    let plain = zeff(&project, &["run"]);
    assert_ne!(plain.stdout, none.stdout);
    // One more call than the record holds: the first two are replayed, the third reads
    // the clock and says which reading it is.
    std::fs::write(
        &script,
        "let at = now()\nprint(at)\nprint(today())\nlet late = now()\n",
    )
    .unwrap();
    let more = zeff(&project, &["run", "--replay"]);
    assert_eq!(code(&more), 0, "{}", err(&more));
    assert!(
        err(&more).contains("read the clock 2 times, and this is reading 3"),
        "{}",
        err(&more)
    );
    // The option is `run`'s.
    let o = zeff(&project, &["check", "--replay"]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o).contains("`--replay` applies to `zeff run`"),
        "{}",
        err(&o)
    );
}

// ----- the options of section 2.1 -----

/// A file wide enough to wrap at a narrow page.
const WIDE: &str = "a_long_variable_name_01,a_long_variable_name_02,a_long_variable_name_03,a_long_variable_name_04\n1,2,3,4\n5,6,7,8\n";

#[test]
fn width_and_ascii_change_how_a_frame_prints() {
    let (_dir, project) = demo();
    std::fs::write(project.join("data/wide.csv"), WIDE).unwrap();
    std::fs::write(
        project.join("scripts/main.zeff"),
        "let wide = import(\"data/wide.csv\")\nwide\n",
    )
    .unwrap();
    let plain = zeff(&project, &["run", "-q"]);
    assert_eq!(code(&plain), 0, "{}", err(&plain));
    assert_eq!(err(&plain), "", "quiet hides the note");
    assert!(
        out(&plain).contains("wide: 2 rows × 4 variables"),
        "{}",
        out(&plain)
    );
    assert_eq!(out(&plain).lines().count(), 5, "{}", out(&plain));
    let narrow = zeff(&project, &["run", "--width", "60", "--ascii", "--quiet"]);
    assert_eq!(code(&narrow), 0, "{}", err(&narrow));
    let text = out(&narrow);
    assert!(text.starts_with("wide: 2 rows x 4 variables\n"), "{text}");
    assert!(text.lines().all(|l| l.chars().count() <= 60), "{text}");
    assert!(text.lines().count() > 5, "blocks of columns:\n{text}");
    insta::assert_snapshot!("run_width_60_ascii", text);
    for args in [
        &["run", "--width", "20"][..],
        &["run", "--width"][..],
        &["run", "--width=wide"][..],
    ] {
        let o = zeff(&project, args);
        assert_eq!(code(&o), 1, "{args:?}");
        assert!(err(&o).contains("--width"), "{}", err(&o));
    }
}

#[test]
fn colour_quiet_verbose_and_project_options() {
    let (dir, project) = demo();
    std::fs::write(project.join("data/wages.csv"), WAGES).unwrap();
    std::fs::write(
        project.join("scripts/main.zeff"),
        "let wages = import(\"data/wages.csv\")\nwages.mean(hours)\n",
    )
    .unwrap();
    // Off a terminal there is no colour; `--color always` paints the word before the colon.
    let o = zeff(&project, &["run"]);
    assert!(
        err(&o).starts_with("note: data/wages.csv read as CSV"),
        "{}",
        err(&o)
    );
    assert!(
        err(&o).contains("warning[W0201]: 1 row with NA in hours"),
        "{}",
        err(&o)
    );
    let o = zeff(&project, &["run", "--color", "always"]);
    assert!(
        err(&o).contains("\x1b[1;36mnote\x1b[0m: data/wages.csv"),
        "{}",
        err(&o)
    );
    assert!(
        err(&o).contains("\x1b[1;33mwarning[W0201]\x1b[0m: 1 row"),
        "{}",
        err(&o)
    );
    let o = zeff(&project, &["run", "--color", "never"]);
    assert!(!err(&o).contains("\x1b["), "{}", err(&o));
    let o = zeff(&project, &["run", "--color", "sometimes"]);
    assert_eq!(code(&o), 1);
    assert!(err(&o).contains("--color"), "{}", err(&o));
    std::fs::write(project.join("scripts/main.zeff"), "wges\n").unwrap();
    let o = zeff(&project, &["check", "--color=always"]);
    assert!(
        err(&o).starts_with("\x1b[1;31merror[Z0101]\x1b[0m: nothing is called `wges`"),
        "{}",
        err(&o)
    );
    // Quiet hides notes and nothing else.
    std::fs::write(
        project.join("scripts/main.zeff"),
        "let wages = import(\"data/wages.csv\")\nwages.mean(hours)\n",
    )
    .unwrap();
    let o = zeff(&project, &["--quiet", "run"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(
        err(&o),
        "warning[W0201]: 1 row with NA in hours was skipped (line 2)\n"
    );
    assert_eq!(out(&o), "37.5\n");
    // Verbose adds a timing line.
    let o = zeff(&project, &["run", "-v"]);
    assert!(
        err(&o)
            .lines()
            .last()
            .unwrap()
            .starts_with("ran scripts/main.zeff: 2 statements in "),
        "{}",
        err(&o)
    );
    // What the build says of itself: six lines, a source build here, and the launcher that
    // started it when one did; then how to cite it, as `cite()` prints it (release 0.10.0,
    // step 27).
    let o = zeff(&project, &["version", "--verbose"]);
    let lines: Vec<String> = out(&o).lines().map(str::to_string).collect();
    assert_eq!(lines.len(), 7, "{lines:?}");
    assert_eq!(
        lines[6],
        format!(
            "how to cite: Patra, S. (2026), Zeff: a statistics language for empirical and causal research, version {VERSION}, https://github.com/zoostat/zeff."
        )
    );
    assert_eq!(lines[0], format!("zeff {VERSION}"));
    assert_eq!(lines[1], "launcher: none, this engine was run on its own");
    let target = lines[2].strip_prefix("target: ").expect("the target");
    assert!(
        [
            "linux-x86-64",
            "linux-arm64",
            "macos-x86-64",
            "macos-arm64",
            "windows-x86-64",
            "windows-arm64"
        ]
        .contains(&target),
        "{target}"
    );
    let commit = lines[3].strip_prefix("commit: ").expect("the commit");
    assert!(
        commit == "unknown"
            || (commit.len() == 12 && commit.bytes().all(|b| b.is_ascii_hexdigit())),
        "{commit}"
    );
    assert!(lines[4].starts_with("toolchain: rustc "), "{}", lines[4]);
    assert_eq!(lines[5], "build: source build");
    let started = Command::new(env!("CARGO_BIN_EXE_zeff"))
        .args(["version", "--verbose"])
        .current_dir(&project)
        .env("ZEFF_LAUNCHER", "0.9.3")
        .output()
        .expect("zeff runs");
    assert_eq!(out(&started).lines().nth(1), Some("launcher: 0.9.3"));
    let o = zeff(&project, &["version", "-v", "--format", "json"]);
    assert!(
        out(&o).contains(&format!("\"commit\": \"{commit}\"")),
        "{}",
        out(&o)
    );
    // `--project` names the project from anywhere.
    let o = zeff(dir.path(), &["--project", "demo", "check"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(err(&o), "checked scripts/main.zeff: no problems\n");
    let o = zeff(dir.path(), &["-p", "nowhere", "check"]);
    assert_eq!(code(&o), 1);
    assert!(err(&o).contains("is not a folder"), "{}", err(&o));
    // Options of later releases and unknown ones are refused by name.
    let o = zeff(&project, &["run", "--threads", "2"]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o).contains("`--threads` is not available in this release yet"),
        "{}",
        err(&o)
    );
    let o = zeff(&project, &["run", "--bogus"]);
    assert_eq!(code(&o), 1);
    assert!(err(&o).contains("unknown option `--bogus`"), "{}", err(&o));
}

// ----- zeff eval and the scratch project -----

#[test]
fn eval_runs_a_statement_in_the_scratch_project() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("zeff-home");
    let o = zeff_with(dir.path(), &home, "", &["eval", "2 + 2"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(out(&o), "4\n");
    assert_eq!(err(&o), "");
    assert!(home.join("scratch/zeff.toml").is_file());
    assert!(home.join("scratch/scripts/main.zeff").is_file());
    let o = zeff_with(dir.path(), &home, "", &["eval", "foo"]);
    assert_eq!(code(&o), 1);
    assert_eq!(out(&o), "");
    assert!(
        err(&o).starts_with("error[Z0101]: nothing is called `foo` here\n --> eval:1:1"),
        "{}",
        err(&o)
    );
    // A scratch project left by another engine is repinned, not refused.
    std::fs::write(
        home.join("scratch/zeff.toml"),
        "[project]\nname = \"scratch\"\nzeff = \"0.0.1\"\nedition = \"preview\"\n",
    )
    .unwrap();
    let o = zeff_with(dir.path(), &home, "", &["eval", "1.5 * 2"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(out(&o), "3\n");
    for args in [&["eval"][..], &["eval", "2", "+", "2"][..]] {
        let o = zeff_with(dir.path(), &home, "", args);
        assert_eq!(code(&o), 1, "{args:?}");
        assert!(err(&o).contains("zeff eval \"2 + 2\""), "{}", err(&o));
    }
}

// ----- zeff repl -----

#[test]
fn the_console_keeps_a_session_in_the_project() {
    let (_dir, project) = demo();
    let home = project.join("unused-home");
    std::fs::write(project.join("data/wages.csv"), WAGES).unwrap();
    std::fs::write(project.join("scripts/clean.zeff"), "let two = 1 + 1\ntwo\n").unwrap();
    let input = "\
let x = 2
x * 21
let x = 3
:vars
wages
print(1 +
1)
let w = import(\"data/wages.csv\")
w
.describe()
:undo
:save scripts/explore.zeff
:save scripts/explore.zeff
:save scripts/main.zeff
:load scripts/clean.zeff
:help
:bogus
:quit
let never = 1
";
    let o = zeff_with(&project, &home, input, &["repl", "-q"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let (text, messages) = (out(&o), err(&o));
    assert!(
        messages.starts_with(&format!("Zeff {VERSION} console in the project `demo`")),
        "{messages}"
    );
    assert!(text.starts_with("42\nx  Int\n2\n"), "{text}");
    assert!(
        text.contains("w: 3 rows × 3 variables\n\n      id   wage   hours\n"),
        "{text}"
    );
    assert!(
        text.contains("  variable   type    non-missing"),
        "the chain was continued:\n{text}"
    );
    assert!(
        text.contains(":undo             drop the last statement"),
        "{text}"
    );
    assert!(
        messages.contains("error[Z0101]: nothing is called `wages` here"),
        "{messages}"
    );
    assert!(messages.contains("undid: w\n"), "{messages}");
    assert!(
        messages.contains("saved the 5 statements of the session to scripts/explore.zeff\n"),
        "{messages}"
    );
    assert!(
        messages.contains("error: `scripts/main.zeff` already exists"),
        "{messages}"
    );
    assert!(
        messages.contains("loaded 2 statements from scripts/clean.zeff"),
        "{messages}"
    );
    assert!(
        messages.contains("unknown console command `:bogus`"),
        "{messages}"
    );
    assert!(
        !home.exists(),
        "a project's console does not touch the scratch project"
    );
    let session = std::fs::read_to_string(project.join(".zeff/session.zeff")).unwrap();
    assert_eq!(
        session,
        "let x = 2\nx * 21\nlet x = 3\nprint(1 +\n1)\nlet w = import(\"data/wages.csv\")\nlet two = 1 + 1\ntwo\n"
    );
    let explore = std::fs::read_to_string(project.join("scripts/explore.zeff")).unwrap();
    assert_eq!(
        explore,
        "let x = 2\nx * 21\nlet x = 3\nprint(1 +\n1)\nlet w = import(\"data/wages.csv\")\n"
    );
    // A second console resumes the session and `:vars` shows the bindings as they are now.
    let o = zeff_with(&project, &home, "x + two\n:vars\n", &["repl", "--quiet"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(
        err(&o).contains("resumed 7 statements from .zeff/session.zeff"),
        "{}",
        err(&o)
    );
    assert_eq!(out(&o), "5\nx    Int\nw    Frame\ntwo  Int\n");
    // `zeff repl <script>` loads the script first.
    std::fs::remove_file(project.join(".zeff/session.zeff")).unwrap();
    let o = zeff_with(
        &project,
        &home,
        "two + 1\n",
        &["repl", "scripts/clean.zeff"],
    );
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(out(&o), "2\n3\n");
}

#[test]
fn the_console_outside_a_project_uses_the_scratch_project_and_can_make_one() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("zeff-home");
    let input = "let q = 7\nq * 6\n:save\n:save bad name\n:save fresh\n:save fresh\n";
    let o = zeff_with(dir.path(), &home, input, &["repl"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(out(&o), "42\n");
    let messages = err(&o);
    assert!(
        messages.contains("console in the scratch project"),
        "{messages}"
    );
    assert!(messages.contains("`:save` needs a path"), "{messages}");
    assert!(
        messages.contains("is not a good project name"),
        "{messages}"
    );
    assert!(
        messages.contains("created the project `fresh`"),
        "{messages}"
    );
    assert!(messages.contains("already exists"), "{messages}");
    assert_eq!(
        std::fs::read_to_string(dir.path().join("fresh/scripts/main.zeff")).unwrap(),
        "let q = 7\nq * 6\n"
    );
    assert_eq!(
        std::fs::read_to_string(home.join("scratch/.zeff/session.zeff")).unwrap(),
        "let q = 7\nq * 6\n"
    );
    let o = zeff_with(&dir.path().join("fresh"), &home, "", &["run"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(out(&o), "42\n");
}

// ----- zeff selftest (release 0.3.0, step 5) -----

/// `zeff` with one environment variable set.
fn zeff_env(cwd: &Path, key: &str, value: &str, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_zeff"))
        .args(args)
        .current_dir(cwd)
        .env(key, value)
        .env_remove("NO_COLOR")
        .output()
        .expect("zeff runs")
}

#[test]
fn selftest_says_this_build_is_conformant() {
    let dir = tempfile::tempdir().unwrap();
    let o = zeff(dir.path(), &["selftest"]);
    assert_eq!(code(&o), 0, "{}", out(&o));
    let text = out(&o);
    assert!(
        text.starts_with("conformant: ")
            && text.contains(&format!(
                " cases match the published results of Zeff {VERSION} on this machine ("
            )),
        "{text}"
    );
    assert_eq!(err(&o), "");
    // The result is kept in the store, for `zeff doctor`.
    let record =
        std::fs::read_to_string(test_home().join("selftest").join(format!("{VERSION}.toml")))
            .expect("the record of the last selftest");
    assert!(
        record.contains(&format!(
            "version = \"{VERSION}\"\nconformant = true\ncases = "
        )) && record.contains("\ndiffering = 0\non = \"20"),
        "{record}"
    );
    let o = zeff(dir.path(), &["selftest", "--format", "json"]);
    assert_eq!(code(&o), 0);
    let lines: Vec<&str> = out(&o)
        .lines()
        .map(str::to_owned)
        .collect::<Vec<_>>()
        .leak()
        .iter()
        .map(String::as_str)
        .collect();
    assert!(lines.len() > 70, "{}", lines.len());
    assert!(
        lines
            .iter()
            .all(|l| l.starts_with("{\"case\": \"") && l.ends_with("\"match\": true}")),
        "{}",
        lines[0]
    );
    assert!(
        lines
            .iter()
            .any(|l| l.contains("\"case\": \"random/uniform\""))
    );
    let o = zeff(dir.path(), &["selftest", "now"]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o).contains("`zeff selftest` takes no arguments"),
        "{}",
        err(&o)
    );
}

#[test]
fn selftest_names_a_case_that_differs_and_fails() {
    let dir = tempfile::tempdir().unwrap();
    let o = zeff_env(
        dir.path(),
        "ZEFF_SELFTEST_FORCE_MISMATCH",
        "maths/exp",
        &["selftest"],
    );
    assert_eq!(code(&o), 1);
    let text = out(&o);
    assert!(text.starts_with("not conformant: 1 of "), "{text}");
    assert!(
        text.contains("  maths/exp: published 30bcae2e6caaaf20, this build 30bcae2e6caaaf21\n"),
        "{text}"
    );
    assert!(
        text.contains("Please report it with `zeff version --verbose`"),
        "{text}"
    );
    let o = zeff_env(
        dir.path(),
        "ZEFF_SELFTEST_FORCE_MISMATCH",
        "maths/exp",
        &["selftest", "--format", "json"],
    );
    assert_eq!(code(&o), 1);
    assert!(out(&o).contains("{\"case\": \"maths/exp\", \"published\": \"30bcae2e6caaaf20\", \"actual\": \"30bcae2e6caaaf21\", \"match\": false}"), "{}", out(&o));
}

// ----- modules (release 0.5.0, step 8) -----

const CLEAN_MODULE: &str = "/// Share of rows where a variable is missing.\n///\n/// Counts the rows where `var` is `NA` and divides by the row count.\n///\n/// data: The frame to check.\n/// var: The variable whose missing values are counted.\n/// returns: The share, a Float between 0 and 1.\n/// > dataset(wages).share_missing(wage)\n/// 0.0114599\nfn share_missing(data: Frame, var: Var) -> Float {\n    data.where(is_missing(var)).n_rows() / data.n_rows()\n}\n";

#[test]
fn zeff_check_and_run_read_the_project_s_modules() {
    let (_dir, project) = demo();
    std::fs::create_dir_all(project.join("functions")).unwrap();
    std::fs::write(project.join("functions/clean.zeff"), CLEAN_MODULE).unwrap();
    std::fs::write(
        project.join("scripts/main.zeff"),
        "use functions::clean\ndataset(wages).share_missing(wage)\n",
    )
    .unwrap();
    let o = zeff(&project, &["check"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(err(&o), "checked scripts/main.zeff: no problems\n");
    let o = zeff(&project, &["run"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(out(&o), "0.01145992\n");
    // A module whose function lacks its page fails the check, under the module's file.
    std::fs::write(
        project.join("functions/bare.zeff"),
        "/// Halves.\nfn half(x: Float) -> Float { x / 2 }\n",
    )
    .unwrap();
    let o = zeff(&project, &["check"]);
    assert_eq!(code(&o), 1);
    let text = err(&o);
    assert!(text.contains("error[Z0319]"), "{text}");
    assert!(text.contains("--> functions/bare.zeff:2:4"), "{text}");
    insta::assert_snapshot!("check_with_a_module_problem", text);
}

#[test]
fn zeff_help_prints_a_module_function_s_page_inside_the_project() {
    let (_dir, project) = demo();
    std::fs::create_dir_all(project.join("functions")).unwrap();
    std::fs::write(project.join("functions/clean.zeff"), CLEAN_MODULE).unwrap();
    let o = zeff(&project, &["help", "share_missing"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(
        out(&o).starts_with("share_missing: Share of rows where a variable is missing."),
        "{}",
        out(&o)
    );
    assert!(
        out(&o).contains("functions/clean.zeff, a function of this project"),
        "{}",
        out(&o)
    );
    insta::assert_snapshot!("help_module_function", out(&o));
    // The full form, and a built-in's page is still the built-in's.
    let o = zeff(&project, &["help", "clean::share_missing"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let o = zeff(&project, &["help", "mean"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(out(&o).contains("data, tier 1"), "{}", out(&o));
}

#[test]
fn a_failed_assert_stops_the_run_with_exit_code_1() {
    let (_dir, project) = demo();
    std::fs::write(
        project.join("scripts/main.zeff"),
        "let wages = dataset(wages)\nassert(wages.n_rows() > 0, \"no rows\")\nprint(\"checked\")\nassert(wages.n_rows() > 100000, \"the sample is too small\")\nprint(\"never\")\n",
    )
    .unwrap();
    let o = zeff(&project, &["run"]);
    assert_eq!(code(&o), 1, "{}", err(&o));
    assert_eq!(out(&o), "checked\n");
    insta::assert_snapshot!("failed_assert", err(&o));
}

#[test]
fn verbose_prints_the_memory_record_of_a_run() {
    // The memory record of section 6 (release 0.6.0, step 6): what each frame held when bound
    // and when a binding was freed after its last use; the byte counts are Arrow's and masked
    // here, since they may move with its version.
    let (_dir, project) = demo();
    std::fs::write(
        project.join("scripts/main.zeff"),
        "let wages = dataset(wages)\nlet kept = wages.where(hours > 30)\nlet few = wages.where(hours > 44)\nkept.n_rows()\nfew.n_rows()\n",
    )
    .unwrap();
    let o = zeff(&project, &["run", "--verbose"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let memory: Vec<String> = err(&o)
        .lines()
        .filter(|l| l.starts_with("memory:"))
        .map(|l| {
            let mut masked = String::new();
            let mut words = l.split(' ').peekable();
            while let Some(word) = words.next() {
                if word.parse::<f64>().is_ok()
                    && words
                        .peek()
                        .is_some_and(|unit| matches!(unit.trim_end_matches(','), "B" | "kB" | "MB"))
                {
                    masked.push_str("<size> ");
                    let unit = words.next().unwrap();
                    masked.push_str(if unit.ends_with(',') {
                        "<unit>,"
                    } else {
                        "<unit>"
                    });
                } else {
                    masked.push_str(word);
                }
                masked.push(' ');
            }
            masked.trim_end().to_string()
        })
        .collect();
    insta::assert_snapshot!("run_verbose_memory", memory.join("\n"));
    assert!(
        err(&o)
            .lines()
            .last()
            .unwrap()
            .starts_with("ran scripts/main.zeff: 5 statements in"),
        "{}",
        err(&o)
    );
}

/// The schema pass, part 2 (release 0.6.0, step 21): a mistake after a verb is caught at the
/// check; after a run with `to_wide`, a misspelt new column is a warning from last run, not an
/// error; a changed data-root file is warned about; `--format json` carries both marks.
#[test]
fn zeff_check_carries_schemas_through_verbs_and_the_last_run() {
    let (dir, project) = demo();
    std::fs::write(
        project.join("data/sales.csv"),
        "firm,year,sales\n1,2010,5\n1,2011,6\n2,2010,7\n2,2011,9\n",
    )
    .unwrap();
    // After a verb.
    std::fs::write(
        project.join("scripts/main.zeff"),
        "let long = import(\"data/sales.csv\")\nlong.where(year > 2010).add(k = sales * 2).mean(k)\nlong.where(year > 2010).mean(sale)\n",
    )
    .unwrap();
    let o = zeff(&project, &["check"]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o).contains("error[Z0101]: no variable `sale` in `the frame`"),
        "{}",
        err(&o)
    );
    // `to_wide`: the run records its columns; the next check warns from last run and exits 0.
    std::fs::write(
        project.join("scripts/main.zeff"),
        "let long = import(\"data/sales.csv\")\nlet wide = long.to_wide(id: firm, names_from: year, values_from: sales)\nwide.mean(sales_2010)\nwide.mean(sales_2012)\n",
    )
    .unwrap();
    let o = zeff(&project, &["run"]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o).contains("error[Z0101]: no variable `sales_2012` in `wide`"),
        "{}",
        err(&o)
    );
    let o = zeff(&project, &["check"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let text = err(&o);
    assert!(
        text.contains("warning[Z0101]: no variable `sales_2012` in `wide` (from last run)"),
        "{text}"
    );
    assert!(
        text.contains("The columns of the last run are used, marked from last run"),
        "{text}"
    );
    assert!(
        text.ends_with("scripts/main.zeff: 0 errors, 1 warning\n"),
        "{text}"
    );
    let o = zeff(&project, &["check", "--format", "json"]);
    assert_eq!(code(&o), 0);
    let json = out(&o);
    assert!(json.contains("\"mark\": \"checked at run time\""), "{json}");
    assert!(json.contains("\"mark\": \"from last run\""), "{json}");
    assert!(json.contains("\"severity\": \"warning\""), "{json}");
    // A data root's file that changes between runs.
    let shared = dir.path().join("shared");
    std::fs::create_dir_all(&shared).unwrap();
    std::fs::write(shared.join("r.csv"), "a,b\n1,2\n").unwrap();
    let manifest = std::fs::read_to_string(project.join("zeff.toml")).unwrap();
    std::fs::write(
        project.join("zeff.toml"),
        format!("{manifest}\n[data]\nlfs = {{ path = \"../shared\" }}\n"),
    )
    .unwrap();
    std::fs::write(
        project.join("scripts/main.zeff"),
        "let r = import(\"lfs:r.csv\")\nr.mean(a)\n",
    )
    .unwrap();
    let o = zeff(&project, &["run"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(!err(&o).contains("W0701"), "{}", err(&o));
    std::thread::sleep(std::time::Duration::from_millis(1_100));
    std::fs::write(shared.join("r.csv"), "a,b\n1,2\n3,4\n").unwrap();
    let o = zeff(&project, &["run"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(
        err(&o)
            .contains("warning[W0701]: `lfs:r.csv` has changed since the last run: it was read on"),
        "{}",
        err(&o)
    );
    assert_eq!(out(&o), "2\n");
    // The closing line says it once more, after everything the run said (open decision
    // #231, L12): the record's name, then the file.
    let said = String::from_utf8_lossy(&o.stderr).into_owned();
    let last = said.lines().last().expect("a closing line");
    let (named, changed) = last.split_once("; ").expect("two parts");
    assert!(named.starts_with("run recorded: .zeff/runs/"), "{last}");
    assert_eq!(
        changed,
        "a data root's file has changed since the last run (W0701): `lfs:r.csv`"
    );
    // The next run reads the file the last run read, and its closing line is the name alone.
    let o = zeff(&project, &["run"]);
    assert!(!err(&o).contains("has changed"), "{}", err(&o));
    let said = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(!said.contains("W0701"), "{said}");
    let o = zeff(&project, &["run", "--format", "json"]);
    assert!(out(&o).contains("\"changed\": [], "), "{}", out(&o));
    // As JSON, where there is no closing line, the output names the file.
    std::thread::sleep(std::time::Duration::from_millis(1_100));
    std::fs::write(shared.join("r.csv"), "a,b\n1,2\n3,4\n5,6\n").unwrap();
    let o = zeff(&project, &["run", "--format", "json"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(
        out(&o).contains("\"changed\": [\"lfs:r.csv\"], "),
        "{}",
        out(&o)
    );
    // The record marks the file, and the data manifest lists it as this run found it.
    let record = std::fs::read_to_string(
        project
            .join(recorded_json(&o).expect("the output names the record"))
            .join("run.json"),
    )
    .unwrap();
    assert!(record.contains("\"changed\": true"), "{record}");
    let manifest = std::fs::read_to_string(project.join(".zeff/data.json")).unwrap();
    assert!(
        manifest.contains("\"path\": \"lfs:r.csv\"") && manifest.contains("\"bytes\": 16,"),
        "{manifest}"
    );
}

/// The record a run named in its output as JSON, by its path from the project folder.
fn recorded_json(o: &Output) -> Option<String> {
    let text = out(o);
    let rest = text.split_once("\"record\": \"")?.1;
    Some(rest.split_once('"')?.0.to_string())
}

/// A copy of a project that has its data manifest and none of its data says what is missing
/// and checks each file supplied (open decision #231, L11; release 0.11.0, step 28c): what a
/// repository carries of a project made by `zeff new` is its scripts, `zeff.toml` and
/// `.zeff/data.json`, and `zeff check` reads the last.
#[test]
fn a_copy_without_its_data_names_every_file_it_needs() {
    let (dir, project) = demo();
    let wages = "id,wage,educ\n1,12.5,10\n2,14.0,12\n3,9.75,8\n4,21.0,16\n5,17.25,14\n6,11.0,9\n";
    let clean =
        "let w = import(\"data/wages.csv\")\nw.where(wage > 10).save(\"output/clean.csv\")\n";
    let main = "let c = import(\"output/clean.csv\")\nprint(c.mean(wage))\n";
    std::fs::write(project.join("data/wages.csv"), wages).unwrap();
    std::fs::write(project.join("scripts/clean.zeff"), clean).unwrap();
    std::fs::write(project.join("scripts/main.zeff"), main).unwrap();
    let o = zeff(&project, &["run", "scripts/clean.zeff"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let o = zeff(&project, &["run"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(out(&o), "15.15\n");
    let manifest = std::fs::read_to_string(project.join(".zeff/data.json")).unwrap();
    // The `.gitignore` of `zeff new` leaves the data, the records and the caches out, and
    // not the manifest.
    let ignored = std::fs::read_to_string(project.join(".gitignore")).unwrap();
    assert!(ignored.contains("data/\n") && ignored.contains(".zeff/runs/\n"));
    assert!(!ignored.contains("data.json") && !ignored.contains(".zeff/\n"));
    // With its data, the project says only that its two scripts are joined through a file
    // (L10; step 32b).
    let o = zeff(&project, &["check"]);
    assert_eq!(
        err(&o),
        "warning[W0710]: `scripts/main.zeff` reads `output/clean.csv`, which `scripts/clean.zeff` writes\n  = help: the two scripts are joined through the file: run `scripts/clean.zeff` before `scripts/main.zeff`, so that `scripts/main.zeff` reads what `scripts/clean.zeff` makes now\n\nscripts/main.zeff: 0 errors, 1 warning\n"
    );
    // The copy.
    let copy = dir.path().join("copy");
    for folder in ["scripts", "data", ".zeff"] {
        std::fs::create_dir_all(copy.join(folder)).unwrap();
    }
    for file in [
        "zeff.toml",
        "scripts/clean.zeff",
        "scripts/main.zeff",
        ".zeff/data.json",
    ] {
        std::fs::copy(project.join(file), copy.join(file)).unwrap();
    }
    let o = zeff(&copy, &["check"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let said = err(&o);
    let hash = manifest
        .split_once("\"hash\": \"")
        .map(|(_, rest)| &rest[..19])
        .expect("a hash");
    assert!(
        said.contains(&format!(
            "warning[W0707]: `data/wages.csv` is missing: the data manifest lists it, 72 B, read by `scripts/clean.zeff`\n  = help: put the file at `data/wages.csv`. `zeff check` then compares it with the hash the manifest holds, {hash}\n"
        )),
        "{said}"
    );
    assert!(
        said.contains(
            "warning[W0707]: `output/clean.csv` is missing: the data manifest lists it, 63 B, read by `scripts/main.zeff`\n  = help: `scripts/clean.zeff` writes this file. Run it first, with `zeff run scripts/clean.zeff`\n"
        ),
        "{said}"
    );
    assert!(
        said.ends_with("scripts/main.zeff: 0 errors, 3 warnings\n"),
        "{said}"
    );
    // The whole of what is said, as the program prints it.
    insta::assert_snapshot!("check_data_missing", said);
    // As JSON, and refused under `--deny-warnings`.
    let o = zeff(&copy, &["check", "--format", "json"]);
    assert_eq!(
        out(&o).matches("\"code\": \"W0707\"").count(),
        2,
        "{}",
        out(&o)
    );
    let o = zeff(&copy, &["check", "--deny-warnings"]);
    assert_eq!(code(&o), 3, "{}", err(&o));
    // A run in the copy says what the manifest knows of the file it does not find.
    let o = zeff(&copy, &["run"]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o).contains("= help: `scripts/clean.zeff` writes this file. Run it first, with `zeff run scripts/clean.zeff`"),
        "{}",
        err(&o)
    );
    // A file supplied that is not the file listed.
    std::fs::write(copy.join("data/wages.csv"), wages.replace("11.0", "11.5")).unwrap();
    let o = zeff(&copy, &["check"]);
    insta::assert_snapshot!("check_data_not_the_file", err(&o));
    assert!(
        err(&o).contains(&format!(
            "warning[W0708]: `data/wages.csv` is not the file the data manifest lists: its hash begins blake3:ec77e135d89e, and the manifest's begins {hash}\n"
        )),
        "{}",
        err(&o)
    );
    // The file itself, and the script that makes the other: nothing left to say but that
    // the scripts are joined, the same result, and the manifest of the copy is the manifest
    // it came with.
    std::fs::write(copy.join("data/wages.csv"), wages).unwrap();
    let o = zeff(&copy, &["run", "scripts/clean.zeff"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let o = zeff(&copy, &["check"]);
    assert!(
        err(&o).starts_with("warning[W0710]: ") && err(&o).ends_with("0 errors, 1 warning\n"),
        "{}",
        err(&o)
    );
    let o = zeff(&copy, &["run"]);
    assert_eq!(out(&o), "15.15\n");
    assert_eq!(
        std::fs::read_to_string(copy.join(".zeff/data.json")).unwrap(),
        manifest
    );
    // The two pages.
    for code_page in ["W0707", "W0708"] {
        let o = zeff(&copy, &["explain", code_page]);
        assert_eq!(code(&o), 0, "{}", err(&o));
        assert!(out(&o).contains("data manifest"), "{}", out(&o));
    }
}

/// Pragmas and `--deny-warnings` through the program (Language Reference, section 11.1; the
/// exit codes of section 3.8): a warning refused is exit code 3 from `run` and from `check`, a
/// warning allowed passes and is listed by `--verbose` with its reason, and the option applies
/// to those two commands.
#[test]
fn deny_warnings_and_pragmas_through_the_program() {
    let (_dir, project) = demo();
    let main = project.join("scripts/main.zeff");

    // A warning of the run.
    std::fs::write(
        &main,
        "print(\"before\")\nlet a = log(0)\nprint(\"after\")\n",
    )
    .unwrap();
    let o = zeff(&project, &["run"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(out(&o), "before\nafter\n");
    assert!(
        err(&o).starts_with("warning[W0204]: log of zero"),
        "{}",
        err(&o)
    );
    let o = zeff(&project, &["run", "--deny-warnings"]);
    assert_eq!(code(&o), 3, "{}", err(&o));
    assert_eq!(out(&o), "before\n");
    insta::assert_snapshot!("run_deny_warnings", err(&o));
    // The check finds nothing: the warning is the data's.
    let o = zeff(&project, &["check", "--deny-warnings"]);
    assert_eq!(code(&o), 0, "{}", err(&o));

    // Allowed, the run passes, and `--verbose` lists what was silenced.
    std::fs::write(
        &main,
        "print(\"before\")\n// zeff: allow(W0204) a zero is a worker in the first year\nlet a = log(0)\nprint(\"after\")\n",
    )
    .unwrap();
    let o = zeff(&project, &["--deny-warnings", "run", "-v"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(out(&o), "before\nafter\n");
    assert!(
        err(&o).contains(
            "allowed: W0204 at line 3, 1 warning: a zero is a worker in the first year\n"
        ),
        "{}",
        err(&o)
    );
    assert!(
        !err(&o).lines().any(|l| l.starts_with("warning")),
        "{}",
        err(&o)
    );

    // A warning of the check: reported as an error, in the text and in the records.
    std::fs::write(&main, "fn double(x: Float) -> Float { x * 2 }\ndouble(2)\n").unwrap();
    let o = zeff(&project, &["check"]);
    assert_eq!(code(&o), 0);
    assert!(err(&o).contains("0 errors, 1 warning"), "{}", err(&o));
    let o = zeff(&project, &["check", "--deny-warnings"]);
    assert_eq!(code(&o), 3);
    insta::assert_snapshot!("check_deny_warnings", err(&o));
    let o = zeff(&project, &["check", "--deny-warnings", "--format", "json"]);
    assert_eq!(code(&o), 3);
    assert!(
        out(&o).contains("{\"code\": \"W0303\", \"severity\": \"error\""),
        "{}",
        out(&o)
    );
    // An error of the script beside it keeps exit code 1.
    std::fs::write(
        &main,
        "fn double(x: Float) -> Float { x * 2 }\ndouble(nothing)\n",
    )
    .unwrap();
    let o = zeff(&project, &["check", "--deny-warnings"]);
    assert_eq!(code(&o), 1);
    assert!(err(&o).contains("2 errors, 0 warnings"), "{}", err(&o));

    // A pragma that cannot be applied, and its page.
    std::fs::write(&main, "let a = log(0) // zeff: allow(W0204)\n").unwrap();
    let o = zeff(&project, &["run"]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o).starts_with("error[Z0317]: the pragma gives no reason"),
        "{}",
        err(&o)
    );
    let o = zeff(&project, &["help", "Z0317"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(
        out(&o).starts_with("Z0317: a pragma that cannot be applied"),
        "{}",
        out(&o)
    );

    // The option belongs to `run`, `check` and `test`.
    let o = zeff(&project, &["--deny-warnings", "eval", "1 + 1"]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o).contains(
            "`--deny-warnings` applies to `zeff run`, `zeff check`, `zeff test` and `zeff export replication`"
        ),
        "{}",
        err(&o)
    );
}

// ----- zeff fmt (release 0.7.0, step 31b) -----

const UNTIDY: &str = "// Wages and schooling\nlet w=dataset(wages).where(year>=2010&&age>=18).add(lwage=log(wage),exper2=exper^2)   // the sample\n\n\n\nlet m=w.reg(lwage~educ+exper+exper2,fe:firm+year,cluster:firm,se:robust)\nlet means = w.aggregate(mean_lwage=mean(lwage),se=sd(lwage)/sqrt(n()),by:[industry,female])\n";

const TIDY: &str = "// Wages and schooling\nlet w = dataset(wages).where(year >= 2010 && age >= 18).add(lwage = log(wage), exper2 = exper^2)  // the sample\n\n\nlet m = w.reg(lwage ~ educ + exper + exper2, fe: firm + year, cluster: firm, se: robust)\nlet means = w.aggregate(\n    mean_lwage = mean(lwage),\n    se = sd(lwage) / sqrt(n()),\n    by: [industry, female],\n)\n";

/// A project with an untidy script, an untidy function, a script in a folder of `scripts/`
/// written with carriage returns, and the script of `zeff new`, which is tidy.
fn untidy() -> (tempfile::TempDir, std::path::PathBuf) {
    let (dir, project) = demo();
    std::fs::write(project.join("scripts/wages.zeff"), UNTIDY).unwrap();
    std::fs::create_dir_all(project.join("functions")).unwrap();
    std::fs::write(
        project.join("functions/twice.zeff"),
        "/// Twice a number.\n///\n/// The number doubled.\n///\n/// x: The number.\n/// returns: The number times two, a Float.\n/// > twice(2.0)\n/// 4\nfn twice(x:Float)->Float{x*2}\n",
    )
    .unwrap();
    std::fs::create_dir_all(project.join("scripts/old")).unwrap();
    std::fs::write(
        project.join("scripts/old/first.zeff"),
        "let a = 1  \r\nlet b = a + 1\r\n",
    )
    .unwrap();
    (dir, project)
}

#[test]
fn zeff_fmt_writes_every_script_of_the_project_in_the_one_style() {
    let (_dir, project) = untidy();
    let read = |name: &str| std::fs::read_to_string(project.join(name)).unwrap();
    let main = read("scripts/main.zeff");
    let o = zeff(&project, &["fmt"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(out(&o), "");
    assert_eq!(
        err(&o),
        "formatted functions/twice.zeff\nformatted scripts/old/first.zeff\n\
         formatted scripts/wages.zeff\nformatted 3 of 4 scripts\n"
    );
    assert_eq!(read("scripts/wages.zeff"), TIDY);
    assert_eq!(
        read("functions/twice.zeff"),
        "/// Twice a number.\n///\n/// The number doubled.\n///\n/// x: The number.\n/// returns: The number times two, a Float.\n/// > twice(2.0)\n/// 4\nfn twice(x: Float) -> Float { x * 2 }\n"
    );
    assert_eq!(read("scripts/old/first.zeff"), "let a = 1\nlet b = a + 1\n");
    assert_eq!(read("scripts/main.zeff"), main);
    // A second time there is nothing to do, from any folder of the project, or named.
    let o = zeff(&project.join("scripts"), &["fmt"]);
    assert_eq!(code(&o), 0);
    assert_eq!(err(&o), "4 scripts: formatted already\n");
    let parent = project.parent().unwrap();
    let o = zeff(parent, &["fmt", "--check", "--project", "demo"]);
    assert_eq!(code(&o), 0);
    assert_eq!(err(&o), "4 scripts: formatted\n");
    // The script still runs as it did: the formatter changed its spaces alone.
    let o = zeff(&project, &["check", "scripts/wages.zeff"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
}

#[test]
fn zeff_fmt_check_writes_nothing_and_exits_1_when_a_script_would_change() {
    let (_dir, project) = untidy();
    let o = zeff(&project, &["fmt", "--check"]);
    assert_eq!(code(&o), 1);
    assert_eq!(out(&o), "");
    assert_eq!(
        err(&o),
        "would format functions/twice.zeff\nwould format scripts/old/first.zeff\n\
         would format scripts/wages.zeff\n\
         3 of 4 scripts would change: `zeff fmt` formats them\n"
    );
    assert_eq!(
        std::fs::read_to_string(project.join("scripts/wages.zeff")).unwrap(),
        UNTIDY
    );
    assert_eq!(
        std::fs::read(project.join("scripts/old/first.zeff")).unwrap(),
        b"let a = 1  \r\nlet b = a + 1\r\n"
    );
    // One script alone.
    std::fs::remove_file(project.join("functions/twice.zeff")).unwrap();
    std::fs::remove_file(project.join("scripts/old/first.zeff")).unwrap();
    let o = zeff(&project, &["fmt", "--check"]);
    assert_eq!(code(&o), 1);
    assert_eq!(
        err(&o),
        "would format scripts/wages.zeff\n1 of 2 scripts would change: `zeff fmt` formats it\n"
    );
    // The option is before or after the command.
    let o = zeff(&project, &["--check", "fmt"]);
    assert_eq!(code(&o), 1);
    // A project of one script.
    std::fs::remove_file(project.join("scripts/wages.zeff")).unwrap();
    let o = zeff(&project, &["fmt", "--check"]);
    assert_eq!(code(&o), 0);
    assert_eq!(err(&o), "1 script: formatted\n");
    let o = zeff(&project, &["fmt"]);
    assert_eq!(code(&o), 0);
    assert_eq!(err(&o), "1 script: formatted already\n");
    // And of none.
    std::fs::remove_file(project.join("scripts/main.zeff")).unwrap();
    for args in [&["fmt"][..], &["fmt", "--check"]] {
        let o = zeff(&project, args);
        assert_eq!(code(&o), 0);
        assert_eq!(
            err(&o),
            "no scripts to format: the project has no `.zeff` file in `scripts/` or `functions/`\n"
        );
    }
}

#[test]
fn zeff_fmt_leaves_a_script_that_does_not_parse_and_says_why() {
    let (_dir, project) = untidy();
    std::fs::write(project.join("scripts/broken.zeff"), "let a=1\nlet = 3\n").unwrap();
    let o = zeff(&project, &["fmt"]);
    assert_eq!(code(&o), 1);
    assert_eq!(out(&o), "");
    insta::assert_snapshot!("fmt_with_a_script_that_does_not_parse", err(&o));
    // The script is as it was, and the others are formatted.
    assert_eq!(
        std::fs::read_to_string(project.join("scripts/broken.zeff")).unwrap(),
        "let a=1\nlet = 3\n"
    );
    assert_eq!(
        std::fs::read_to_string(project.join("scripts/wages.zeff")).unwrap(),
        TIDY
    );
    let o = zeff(&project, &["fmt", "--check"]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o).ends_with("4 scripts: formatted\n1 script does not parse and was left as it is\n"),
        "{}",
        err(&o)
    );
    // Two of them, and nothing else in the project.
    std::fs::write(project.join("scripts/main.zeff"), "x.\n").unwrap();
    std::fs::remove_file(project.join("scripts/wages.zeff")).unwrap();
    std::fs::remove_file(project.join("scripts/old/first.zeff")).unwrap();
    std::fs::remove_file(project.join("functions/twice.zeff")).unwrap();
    let o = zeff(&project, &["fmt"]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o).ends_with("\n2 scripts do not parse and were left as they are\n"),
        "{}",
        err(&o)
    );
    assert!(!err(&o).contains("formatted"), "{}", err(&o));
}

#[test]
fn zeff_fmt_says_what_it_could_not_read_or_write_or_vouch_for() {
    let (_dir, project) = untidy();
    // A file that is not text.
    std::fs::write(project.join("scripts/latin.zeff"), b"let caf\xe9 = 1\n").unwrap();
    let o = zeff(&project, &["fmt", "--check"]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o).contains("error: cannot read scripts/latin.zeff: "),
        "{}",
        err(&o)
    );
    assert!(
        err(&o).ends_with("3 of 4 scripts would change: `zeff fmt` formats them\n"),
        "{}",
        err(&o)
    );
    std::fs::remove_file(project.join("scripts/latin.zeff")).unwrap();
    // A result the formatter cannot vouch for is not written: an internal error, exit code 2.
    let o = zeff_env(
        &project,
        "ZEFF_FMT_FORCE_INTERNAL",
        "scripts/wages.zeff",
        &["fmt"],
    );
    assert_eq!(code(&o), 2);
    assert!(
        err(&o).contains(
            "error[Z9001]: internal error: this is a bug in Zeff, not in your script\n  \
             the formatter left scripts/wages.zeff as it is: forced by ZEFF_FMT_FORCE_INTERNAL\n"
        ),
        "{}",
        err(&o)
    );
    assert!(
        err(&o).ends_with("formatted 2 of 3 scripts\n"),
        "{}",
        err(&o)
    );
    assert_eq!(
        std::fs::read_to_string(project.join("scripts/wages.zeff")).unwrap(),
        UNTIDY
    );
    // A script that cannot be written (where the system refuses the owner of a read-only
    // file, which it does not for an administrator).
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = project.join("scripts/wages.zeff");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o444)).unwrap();
        if std::fs::OpenOptions::new().write(true).open(&path).is_err() {
            let o = zeff(&project, &["fmt"]);
            assert_eq!(code(&o), 1);
            assert!(
                err(&o).starts_with("error: cannot write scripts/wages.zeff: "),
                "{}",
                err(&o)
            );
            assert!(
                err(&o).ends_with("3 scripts: formatted already\n"),
                "{}",
                err(&o)
            );
        }
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    }
}

#[test]
fn zeff_fmt_takes_no_script_and_check_is_its_option_alone() {
    let (_dir, project) = demo();
    let o = zeff(&project, &["fmt", "scripts/main.zeff"]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o).starts_with(
            "error: `zeff fmt` takes no script: it formats every script of the project\n"
        ),
        "{}",
        err(&o)
    );
    for command in [&["check", "--check"][..], &["run", "--check"], &["--check"]] {
        let o = zeff(&project, command);
        assert_eq!(code(&o), 1);
        assert!(
            err(&o).starts_with("error: `--check` applies to `zeff fmt`\n"),
            "{}",
            err(&o)
        );
    }
    let o = zeff(&project, &["fmt", "--format", "json"]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o).contains("`--format json` applies to"),
        "{}",
        err(&o)
    );
    // The usage text names the command and its option.
    let usage = out(&zeff(&project, &["help"]));
    assert!(
        usage.contains("\n  fmt               write every script of the project"),
        "{usage}"
    );
    assert!(
        usage.contains("\n  --check                 for `fmt`:"),
        "{usage}"
    );
}

// ----- zeff test (release 0.7.0, step 32b) -----

const TWICE: &str = "/// Twice a number.\n///\n/// The number doubled.\n///\n/// x: The number.\n/// returns: The number times two, a Float.\n/// > twice(2.5)\n/// 5\n/// > twice(4) + 1\n/// 9\nfn twice(x: Float) -> Float {\n    x * 2\n}\n";

const CHECKS: &str = "let w = dataset(wages)\nassert(w.n_rows() > 0, \"the wages file has rows\")\nassert(w.min(educ) >= 0, \"schooling is never negative\")\nassert(w.mean(wage) > 0, \"wages are positive on average\")\n";

/// A project whose tests pass: three checks in a script and two examples of a function.
fn tested() -> (tempfile::TempDir, std::path::PathBuf) {
    let (dir, project) = demo();
    std::fs::create_dir_all(project.join("functions")).unwrap();
    std::fs::write(project.join("functions/clean.zeff"), TWICE).unwrap();
    std::fs::write(project.join("scripts/checks.zeff"), CHECKS).unwrap();
    (dir, project)
}

#[test]
fn zeff_test_runs_the_checks_and_the_examples_of_the_project() {
    let (_dir, project) = tested();
    let o = zeff(&project, &["test"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(out(&o), "");
    assert_eq!(err(&o), "5 tests passed\n");
    // With `--verbose`, each test, and the scripts that hold no check.
    let o = zeff(&project, &["test", "--verbose"]);
    assert_eq!(code(&o), 0);
    assert_eq!(
        err(&o),
        "passed: scripts/checks.zeff, 3 checks\n\
         passed: functions/clean.zeff:7, example 1 of `twice`\n\
         passed: functions/clean.zeff:9, example 2 of `twice`\n\
         not run: scripts/main.zeff calls no `assert`\n\
         5 tests passed\n"
    );
    // One test.
    std::fs::remove_file(project.join("functions/clean.zeff")).unwrap();
    std::fs::write(
        project.join("scripts/checks.zeff"),
        "assert(1 + 1 == 2, \"arithmetic\")\n",
    )
    .unwrap();
    let o = zeff(&project, &["test", "-v"]);
    assert_eq!(code(&o), 0);
    assert!(
        err(&o).starts_with("passed: scripts/checks.zeff, 1 check\n")
            && err(&o).ends_with("1 test passed\n"),
        "{}",
        err(&o)
    );
    // None: the project of `zeff new`.
    let (_dir, project) = demo();
    let o = zeff(&project, &["test"]);
    assert_eq!(code(&o), 0);
    assert_eq!(
        err(&o),
        "no tests: no script of the project calls `assert`, and no function of `functions/` has an example\n"
    );
}

/// The same project with two checks that fail, an example that prints something else and a
/// script that stops on an error after its first check.
fn failing() -> (tempfile::TempDir, std::path::PathBuf) {
    let (dir, project) = tested();
    std::fs::write(
        project.join("functions/clean.zeff"),
        TWICE.replace("/// 9\n", "/// 10\n"),
    )
    .unwrap();
    std::fs::write(
        project.join("scripts/checks.zeff"),
        CHECKS
            .replace("w.n_rows() > 0", "w.n_rows() == 12")
            .replace("w.mean(wage) > 0", "w.mean(wage) > 1000"),
    )
    .unwrap();
    std::fs::write(
        project.join("scripts/later.zeff"),
        "assert(1 + 1 == 2, \"arithmetic\")\nerror(\"the data are not ready\")\nassert(false, \"never reached\")\n",
    )
    .unwrap();
    (dir, project)
}

#[test]
fn zeff_test_reports_every_failure_and_exits_1() {
    let (_dir, project) = failing();
    let o = zeff(&project, &["test"]);
    assert_eq!(code(&o), 1);
    assert_eq!(out(&o), "");
    let text = err(&o);
    // Both failed checks of the one script, the script that stopped, and the example.
    assert!(
        text.contains("failed: scripts/checks.zeff, 2 of 3 checks\n"),
        "{text}"
    );
    assert!(
        text.contains("stopped: scripts/later.zeff, after 1 check\n"),
        "{text}"
    );
    assert!(
        text.contains("failed: functions/clean.zeff:9, example 2 of `twice` prints something else than its page says\n"),
        "{text}"
    );
    assert!(text.ends_with("\n7 tests: 3 passed, 4 failed\n"), "{text}");
    insta::assert_snapshot!("test_with_failures", text);
    // `zeff run` is as it was: the first failed check stops the script.
    let o = zeff(&project, &["run", "scripts/checks.zeff"]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o).contains("error[Z0001]: the wages file has rows")
            && !err(&o).contains("wages are positive on average"),
        "{}",
        err(&o)
    );
}

#[test]
fn zeff_test_writes_its_report_as_json() {
    let (_dir, project) = failing();
    let o = zeff(&project, &["test", "--format", "json"]);
    assert_eq!(code(&o), 1);
    assert_eq!(err(&o), "");
    insta::assert_snapshot!("test_json", out(&o));
    let (_dir, project) = tested();
    let o = zeff(&project, &["--format=json", "test"]);
    assert_eq!(code(&o), 0);
    assert!(
        out(&o).starts_with("{\n  \"tests\": 5,\n  \"failed\": 0,\n"),
        "{}",
        out(&o)
    );
    assert!(
        out(&o).contains("\"without_checks\": [\"scripts/main.zeff\"]"),
        "{}",
        out(&o)
    );
}

#[test]
fn zeff_test_under_deny_warnings_stops_a_script_at_its_first_warning() {
    let (_dir, project) = tested();
    std::fs::write(
        project.join("scripts/checks.zeff"),
        "let d = frame(x = [1, NA, 3])\nassert(d.n_rows() == 3, \"three rows\")\nlet m = d.mean(x)\nassert(m == 2, \"the mean of the values present\")\n",
    )
    .unwrap();
    // The warning is a warning, and the checks hold.
    let o = zeff(&project, &["test"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(err(&o), "4 tests passed\n");
    // Refused, it stops the script: exit code 3, since nothing else failed.
    let o = zeff(&project, &["test", "--deny-warnings"]);
    assert_eq!(code(&o), 3);
    let text = err(&o);
    assert!(
        text.starts_with("stopped: scripts/checks.zeff, after 1 check\n"),
        "{text}"
    );
    assert!(text.contains("W0201"), "{text}");
    assert!(text.ends_with("\n4 tests: 3 passed, 1 failed\n"), "{text}");
}

#[test]
fn zeff_test_takes_no_script_and_says_what_it_cannot_read() {
    let (_dir, project) = tested();
    let o = zeff(&project, &["test", "scripts/checks.zeff"]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o)
            .starts_with("error: `zeff test` takes no script: it runs every test of the project\n"),
        "{}",
        err(&o)
    );
    std::fs::write(project.join("scripts/latin.zeff"), b"let caf\xe9 = 1\n").unwrap();
    let o = zeff(&project, &["test"]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o).starts_with("error: cannot read scripts/latin.zeff: "),
        "{}",
        err(&o)
    );
    assert!(err(&o).ends_with("\n5 tests passed\n"), "{}", err(&o));
    // The usage text names the command.
    let usage = out(&zeff(&project, &["help"]));
    assert!(
        usage.contains("\n  test              run the project's tests"),
        "{usage}"
    );
}

// ----- the run as it goes, and its interrupt (release 0.7.0, step 33b) -----

/// `zeff run` writes what a statement prints when the statement ends, and an interrupt
/// cancels the run between two steps: what was printed stays, and the error is Z0705.
#[cfg(unix)]
#[test]
fn zeff_run_prints_as_it_goes_and_an_interrupt_stops_it_between_steps() {
    use std::io::{BufRead, BufReader, Read};
    use std::process::Stdio;
    let (_dir, project) = demo();
    // A statement that prints, then a loop that would take minutes: few passes, so that its
    // list of items is small, each of them reading a dataset.
    std::fs::write(
        project.join("scripts/main.zeff"),
        "print(\"started\")\nfor i in 1..200000 {\n    let rows = dataset(wages).where(year == 2015).n_rows()\n}\nprint(\"never\")\n",
    )
    .unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_zeff"))
        .arg("run")
        .current_dir(&project)
        .env_remove("NO_COLOR")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("zeff starts");
    // The first statement's output arrives while the run is still going.
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut first = String::new();
    stdout.read_line(&mut first).unwrap();
    assert_eq!(first, "started\n");
    assert!(
        child.try_wait().unwrap().is_none(),
        "the run ended by itself"
    );
    let interrupted = Command::new("kill")
        .args(["-INT", &child.id().to_string()])
        .status()
        .expect("kill runs");
    assert!(interrupted.success());
    let status = child.wait().unwrap();
    let mut rest = String::new();
    stdout.read_to_string(&mut rest).unwrap();
    let mut messages = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut messages)
        .unwrap();
    assert_eq!(status.code(), Some(1), "{messages}");
    assert_eq!(rest, "");
    assert!(
        messages.starts_with("error[Z0705]: the run was cancelled before pass "),
        "{messages}"
    );
    assert!(messages.contains(" --> scripts/main.zeff:2:"), "{messages}");
}

#[test]
fn only_zeff_run_is_cancelled_by_an_interrupt() {
    let args = |words: &[&str]| -> Vec<String> { words.iter().map(|w| w.to_string()).collect() };
    for words in [
        &["run"][..],
        &["run", "scripts/clean.zeff"],
        &["--project", "demo", "run"],
        &["-q", "run", "--deny-warnings"],
    ] {
        assert!(zeff_cli::interruptible(&args(words)), "{words:?}");
    }
    for words in [
        &["repl"][..],
        &["check"],
        &["test"],
        &["eval", "run"],
        &["help", "run"],
        &[],
        &["--no-such-option", "run"],
    ] {
        assert!(!zeff_cli::interruptible(&args(words)), "{words:?}");
    }
}

// ----- the memory budget (release 0.7.0, step 33c) -----

#[test]
fn zeff_run_under_a_memory_budget_refuses_a_statement_that_would_pass_it() {
    let (_dir, project) = demo();
    std::fs::write(
        project.join("scripts/main.zeff"),
        "print(\"start\")\nlet w = import(\"zeff:wages.csv\")\nprint(w.n_rows())\n",
    )
    .unwrap();
    // No budget: the run it was.
    let o = zeff(&project, &["run", "-q"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(out(&o), "start\n18412\n");
    // That run kept a copy of the frame (the import cache, from release 0.11.0). It is put
    // away, so that the file is parsed and the parse is what the budget judges.
    let forget = || {
        let _ = std::fs::remove_dir_all(project.join(".zeff/cache"));
    };
    forget();
    // `--memory`: the file counts five times its 875 kB, which 2 MB does not hold.
    let o = zeff(&project, &["run", "-q", "--memory", "2MB"]);
    assert_eq!(code(&o), 1);
    assert_eq!(out(&o), "start\n");
    insta::assert_snapshot!("run_over_the_memory_budget", err(&o));
    assert!(!project.join(".zeff/cache/imports").exists());
    let o = zeff(&project, &["--memory=64MB", "run", "-q"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    // With the copy kept, the frame is read from it as its columns are used, and counts by
    // what is read (Engine and Project Specification, section 8.3, point 7): a run that
    // reads none of its columns is held by the 2 MB that refused the parse.
    let o = zeff(&project, &["run", "-q", "--memory", "2MB"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(out(&o), "start\n18412\n");
    forget();
    // `memory` of the project, and the option over it.
    let manifest = std::fs::read_to_string(project.join("zeff.toml")).unwrap();
    std::fs::write(
        project.join("zeff.toml"),
        manifest.replace("[project]\n", "[project]\nmemory = \"2MB\"\n"),
    )
    .unwrap();
    let o = zeff(&project, &["run", "-q"]);
    assert_eq!(code(&o), 1, "{}", err(&o));
    assert!(
        err(&o).contains("more than the budget of 2.0 MB"),
        "{}",
        err(&o)
    );
    let o = zeff(&project, &["run", "-q", "--memory", "1GB"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    // The explained page.
    let o = zeff(&project, &["help", "Z0704"]);
    assert_eq!(code(&o), 0);
    assert!(
        out(&o).starts_with("Z0704: a step would pass the memory budget\n"),
        "{}",
        out(&o)
    );
}

#[test]
fn memory_takes_a_size() {
    let (_dir, project) = demo();
    for (args, said) in [
        (
            &["run", "--memory", "2gb"][..],
            "`--memory 2gb` is not a size: write a number and KB, MB or GB, as in `--memory 2GB`",
        ),
        (
            &["run", "--memory", "lots"],
            "`--memory lots` is not a size",
        ),
        (&["run", "--memory", "0GB"], "`--memory 0GB` is not a size"),
        (&["run", "--memory"], "`--memory` needs a value: a size"),
    ] {
        let o = zeff(&project, args);
        assert_eq!(code(&o), 1, "{args:?}");
        assert!(err(&o).contains(said), "{args:?}: {}", err(&o));
    }
    let usage = out(&zeff(&project, &["help"]));
    assert!(
        usage.contains("\n  --memory <size>         the memory budget of the run"),
        "{usage}"
    );
}

// ----- zeff lsp -----

/// Messages of the Language Server Protocol, each with its header, one after another.
fn lsp_messages(bodies: &[String]) -> String {
    bodies
        .iter()
        .map(|body| format!("Content-Length: {}\r\n\r\n{body}", body.len()))
        .collect()
}

/// A text as JSON writes it.
fn json_text(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The language server as an editor starts it: the conversation on standard input, the
/// answers on standard output, each with its header; diagnostics for a script as it is typed,
/// not as it is saved; and the exit codes the protocol names.
#[test]
fn zeff_lsp_serves_an_editor_on_standard_input_and_output() {
    let (dir, project) = demo();
    let uri = format!("file://{}/scripts/main.zeff", project.display());
    let saved = std::fs::read_to_string(project.join("scripts/main.zeff")).unwrap();
    let open = |text: &str| {
        format!(
            "{{\"jsonrpc\":\"2.0\",\"method\":\"textDocument/didOpen\",\"params\":{{\"textDocument\":{{\"uri\":{},\"languageId\":\"zeff\",\"version\":1,\"text\":{}}}}}}}",
            json_text(&uri),
            json_text(text)
        )
    };
    let change = |version: u32, text: &str| {
        format!(
            "{{\"jsonrpc\":\"2.0\",\"method\":\"textDocument/didChange\",\"params\":{{\"textDocument\":{{\"uri\":{},\"version\":{version}}},\"contentChanges\":[{{\"text\":{}}}]}}}}",
            json_text(&uri),
            json_text(text)
        )
    };
    let initialize =
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"capabilities\":{}}}"
            .to_string();
    let conversation = [
        initialize.clone(),
        "{\"jsonrpc\":\"2.0\",\"method\":\"initialized\",\"params\":{}}".to_string(),
        open(&saved),
        change(2, "let s = \"😀\"; print(1)\n"),
        change(3, "let d = dataset(wages)\nd.mean(wagee)\n"),
        "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"shutdown\"}".to_string(),
        "{\"jsonrpc\":\"2.0\",\"method\":\"exit\"}".to_string(),
    ];
    let o = zeff_with(&project, dir.path(), &lsp_messages(&conversation), &["lsp"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(err(&o), "");
    let said = out(&o);
    // Five answers, each under its header: the capabilities, the diagnostics of the script
    // three times, and the answer to `shutdown`.
    assert_eq!(said.matches("Content-Length: ").count(), 5, "{said}");
    assert!(said.contains("\"positionEncoding\":\"utf-16\""), "{said}");
    assert!(
        said.contains(&format!(
            "\"serverInfo\":{{\"name\":\"zeff\",\"version\":\"{VERSION}\"}}"
        )),
        "{said}"
    );
    // The script the project was made with has nothing said of it.
    assert!(
        said.contains(&format!(
            "\"params\":{{\"diagnostics\":[],\"uri\":{},\"version\":1}}",
            json_text(&uri)
        )),
        "{said}"
    );
    // The semicolon after the face, at the column the protocol counts: 12, not 11 and not 14.
    assert!(
        said.contains("\"code\":\"Z0315\"")
            && said.contains("\"range\":{\"end\":{\"character\":13,\"line\":0},\"start\":{\"character\":12,\"line\":0}}"),
        "{said}"
    );
    // The misspelt variable, with the suggestion, though the file on disk was never changed.
    assert!(
        said.contains("\"code\":\"Z0101\",\"codeDescription\":{\"href\":\"zeff://explain/Z0101\"},\"message\":\"no variable `wagee` in `d`\\nhelp: did you mean `wage`?"),
        "{said}"
    );
    assert!(
        said.ends_with("{\"id\":2,\"jsonrpc\":\"2.0\",\"result\":null}"),
        "{said}"
    );
    assert_eq!(
        std::fs::read_to_string(project.join("scripts/main.zeff")).unwrap(),
        saved
    );

    // The editor goes away without `exit`: what came is answered, and the program ends with 1.
    let o = zeff_with(
        &project,
        dir.path(),
        &lsp_messages(&conversation[..3]),
        &["lsp"],
    );
    assert_eq!(code(&o), 1);
    assert_eq!(out(&o).matches("Content-Length: ").count(), 2);
    // `exit` without `shutdown` before it ends with 1 too.
    let hasty = [initialize, conversation[6].clone()];
    let o = zeff_with(&project, dir.path(), &lsp_messages(&hasty), &["lsp"]);
    assert_eq!(code(&o), 1);
    // Bytes that are no messages are answered with an error of the protocol, not with a
    // failure of the program.
    let o = zeff_with(
        &project,
        dir.path(),
        "hello\r\n\r\nContent-Length: 3\r\n\r\n{{{",
        &["lsp"],
    );
    assert_eq!(code(&o), 1);
    assert_eq!(err(&o), "");
    assert!(
        out(&o).contains("{\"error\":{\"code\":-32700,\"message\":\"a header line without `:`\"},\"id\":null,\"jsonrpc\":\"2.0\"}"),
        "{}",
        out(&o)
    );
    assert!(
        out(&o).contains("\"message\":\"the message is not JSON\""),
        "{}",
        out(&o)
    );
    // Outside any project it serves all the same: a file is checked alone.
    let alone = [
        conversation[0].clone(),
        "{\"jsonrpc\":\"2.0\",\"method\":\"textDocument/didOpen\",\"params\":{\"textDocument\":{\"uri\":\"untitled:Untitled-1\",\"version\":1,\"text\":\"print(nope)\\n\"}}}".to_string(),
        conversation[5].clone(),
        conversation[6].clone(),
    ];
    let o = zeff_with(dir.path(), dir.path(), &lsp_messages(&alone), &["lsp"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(
        out(&o).contains("\"code\":\"Z0101\",\"codeDescription\":{\"href\":\"zeff://explain/Z0101\"},\"message\":\"nothing is called `nope` here\""),
        "{}",
        out(&o)
    );
    // An editor that starts its servers with `--stdio` is served the same.
    let o = zeff_with(
        &project,
        dir.path(),
        &lsp_messages(&conversation),
        &["lsp", "--stdio"],
    );
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(out(&o), said);
    let o = zeff(&project, &["check", "--stdio"]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o).contains("`--stdio` applies to `zeff lsp`"),
        "{}",
        err(&o)
    );
    // Completion and signature help, asked of the real program at `d.mean(wa|gee)`.
    let ask = |id: u32, method: &str| {
        format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"method\":\"{method}\",\"params\":{{\"textDocument\":{{\"uri\":{}}},\"position\":{{\"line\":1,\"character\":9}}}}}}",
            json_text(&uri)
        )
    };
    let asking = [
        conversation[0].clone(),
        conversation[1].clone(),
        open("let d = dataset(wages)\nd.mean(wagee)\n"),
        ask(5, "textDocument/completion"),
        ask(6, "textDocument/signatureHelp"),
        // What is known of `mean`, the function called at that place.
        ask(7, "textDocument/hover"),
        // The script typed untidily, and formatted.
        change(2, "let   d = dataset( wages )\nd.mean(wage)\n"),
        format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":8,\"method\":\"textDocument/formatting\",\"params\":{{\"textDocument\":{{\"uri\":{}}},\"options\":{{\"tabSize\":4,\"insertSpaces\":true}}}}}}",
            json_text(&uri)
        ),
        conversation[5].clone(),
        conversation[6].clone(),
    ];
    let o = zeff_with(&project, dir.path(), &lsp_messages(&asking), &["lsp"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let answered = out(&o);
    assert!(
        answered
            .contains("\"completionProvider\":{\"triggerCharacters\":[\".\",\"(\",\",\",\":\"]}"),
        "{answered}"
    );
    // The variable of the shipped dataset, with its type and what else is known of it, to
    // be written in the place of the whole word the cursor is in.
    assert!(
        answered.contains(
            "{\"detail\":\"Float\",\"documentation\":\"Hourly wage, 211 missing\",\"kind\":5,\"label\":\"wage\",\"sortText\":\"00000\",\"textEdit\":{\"newText\":\"wage\",\"range\":{\"end\":{\"character\":12,\"line\":1},\"start\":{\"character\":7,\"line\":1}}}}"
        ),
        "{answered}"
    );
    // The usage line of `mean`, the cursor in its variable.
    assert!(
        answered.contains("\"label\":\"data.mean(var, by: Vars, weights: Var, weight_type: frequency | analytic | sampling = sampling)\""),
        "{answered}"
    );
    assert!(
        answered.contains("{\"activeParameter\":1,\"activeSignature\":0,"),
        "{answered}"
    );
    // Hover on a word that is no variable of the frame at that place (`wagee`): nothing.
    assert!(
        answered.contains("{\"id\":7,\"jsonrpc\":\"2.0\",\"result\":null}"),
        "{answered}"
    );
    assert!(
        answered.contains("\"hoverProvider\":true")
            && answered.contains("\"documentFormattingProvider\":true"),
        "{answered}"
    );
    // The one line that was untidy is the one line replaced.
    assert!(
        answered.contains(
            "{\"id\":8,\"jsonrpc\":\"2.0\",\"result\":[{\"newText\":\"let d = dataset(wages)\\n\",\"range\":{\"end\":{\"character\":0,\"line\":1},\"start\":{\"character\":0,\"line\":0}}}]}"
        ),
        "{answered}"
    );
    // It takes no arguments.
    let o = zeff(&project, &["lsp", "now"]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o).contains("`zeff lsp` takes no arguments: an editor starts it and talks to it"),
        "{}",
        err(&o)
    );
}

// ----- zeff completions -----

/// The file each shell completes a `zeff` command line by, written by one command. The four
/// files are stored texts; the version in their heading is the engine's.
#[test]
fn zeff_completions_writes_the_file_of_each_shell() {
    let dir = tempfile::tempdir().unwrap();
    for shell in ["bash", "zsh", "fish", "powershell"] {
        let o = zeff(dir.path(), &["completions", shell]);
        assert_eq!(code(&o), 0, "{shell}: {}", err(&o));
        assert_eq!(err(&o), "");
        let text = out(&o);
        assert!(
            text.contains(&format!(
                "Written by `zeff completions {shell}` of Zeff {VERSION}"
            )),
            "{text}"
        );
        // Every command of `zeff help`, a function with its namespace, a package, a code.
        for word in ["selftest", "completions", "dist.normal", "regress", "Z0101"] {
            assert!(text.contains(word), "{shell} lacks {word}");
        }
        // An option: fish names it without its two dashes.
        assert!(
            text.contains("deny-warnings"),
            "{shell} lacks --deny-warnings"
        );
        insta::assert_snapshot!(
            format!("completions_{shell}"),
            text.replace(VERSION, "(the version of the engine)")
        );
    }
    // A shell there is no file for, and no shell at all.
    let o = zeff(dir.path(), &["completions", "ksh"]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o).contains(
            "`ksh` is no shell `zeff completions` writes for: bash, zsh, fish or powershell"
        ),
        "{}",
        err(&o)
    );
    let o = zeff(dir.path(), &["completions"]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o).contains("`zeff completions` takes one shell: bash, zsh, fish or powershell"),
        "{}",
        err(&o)
    );
    // It needs no project, and writes nothing but its answer.
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

/// Where a program is, among the folders of `PATH`.
fn program(name: &str) -> Option<std::path::PathBuf> {
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|folder| folder.join(name))
            .find(|path| path.is_file())
    })
}

/// Each shell loads its file and completes by it. Bash is on every machine the tests run on;
/// zsh, fish and PowerShell are tried where they are installed, and must be where
/// `ZEFF_SHELLS` names them (the CI job for this test names all four).
#[test]
fn each_shell_loads_its_file_and_completes_by_it() {
    let dir = tempfile::tempdir().unwrap();
    let required: Vec<String> = std::env::var("ZEFF_SHELLS")
        .unwrap_or_else(|_| "bash".to_string())
        .split(',')
        .map(|shell| shell.trim().to_string())
        .collect();
    // The lines to complete, and what each must offer and must not.
    let asked: [(&str, &[&str], &[&str]); 10] = [
        ("zeff he", &["help"], &["new", "mean"]),
        (
            "zeff explain W100",
            &["W1001", "W1007"],
            &["W0201", "Z0101"],
        ),
        ("zeff help med", &["median"], &["mean", "help"]),
        ("zeff help Z010", &["Z0101", "Z0103"], &["W0201", "median"]),
        ("zeff --format ", &["text", "json"], &["help", "auto"]),
        (
            "zeff --color always completions ",
            &["bash", "zsh", "fish", "powershell"],
            &["help"],
        ),
        ("zeff --deny", &["--deny-warnings"], &["--format", "help"]),
        // The words after `zeff runs`, and nothing once one is given.
        ("zeff runs ", &["list", "show", "diff"], &["help", "run"]),
        ("zeff runs s", &["show"], &["list"]),
        ("zeff runs list ", &[], &["list", "show"]),
    ];
    let mut tried = Vec::new();
    for (shell, binary) in [
        ("bash", "bash"),
        ("zsh", "zsh"),
        ("fish", "fish"),
        ("powershell", "pwsh"),
    ] {
        let Some(path) = program(binary) else {
            assert!(
                !required.iter().any(|name| name == shell || name == binary),
                "{binary} is required by ZEFF_SHELLS and is not installed"
            );
            continue;
        };
        tried.push(shell);
        let file = dir.path().join(format!("zeff.{shell}"));
        let written = zeff(dir.path(), &["completions", shell]);
        assert_eq!(code(&written), 0);
        std::fs::write(&file, &written.stdout).unwrap();
        for (line, offered, not_offered) in asked {
            // A driver for the shell: load the file, ask for the completions of the line,
            // print them one to a line.
            let words: Vec<&str> = line.split(' ').collect();
            let mut command = std::process::Command::new(&path);
            // The shells keep their own files in the temporary folder, not in the home, and
            // find the program whose command lines they complete.
            let program_folder = Path::new(env!("CARGO_BIN_EXE_zeff"))
                .parent()
                .expect("the program is in a folder")
                .to_path_buf();
            let searched = std::env::var_os("PATH").unwrap_or_default();
            let folders = std::iter::once(program_folder).chain(std::env::split_paths(&searched));
            command
                .env("PATH", std::env::join_paths(folders).expect("a path"))
                .current_dir(dir.path())
                .env("HOME", dir.path())
                .env("ZDOTDIR", dir.path())
                .env("XDG_CONFIG_HOME", dir.path())
                .env("XDG_DATA_HOME", dir.path())
                .env("XDG_CACHE_HOME", dir.path());
            match shell {
                "bash" => {
                    let list = words
                        .iter()
                        .map(|word| format!("'{word}'"))
                        .collect::<Vec<_>>()
                        .join(" ");
                    command.args([
                        "--noprofile",
                        "--norc",
                        "-c",
                        &format!(
                            "source '{}' && complete -p zeff >/dev/null && COMP_WORDS=({list}) && COMP_CWORD={} && _zeff && printf '%s\\n' \"${{COMPREPLY[@]}}\"",
                            file.display(),
                            words.len() - 1
                        ),
                    ]);
                }
                "zsh" => {
                    // The function is run with the state zsh gives it; what it adds is
                    // caught by standing in for the builtins it calls, with zsh's own
                    // matching of the word being typed.
                    let list = words
                        .iter()
                        .map(|word| format!("'{word}'"))
                        .collect::<Vec<_>>()
                        .join(" ");
                    command.args([
                        "-f",
                        "-c",
                        &format!(
                            "autoload -Uz compinit && compinit -D -u && source '{}' && [[ \"${{_comps[zeff]}}\" == _zeff ]] || exit 3
typed() {{ local word; for word in \"$@\"; do [[ \"$word\" == \"${{words[CURRENT]}}\"* ]] && print -r -- \"$word\"; done; }}
compadd() {{ while [[ \"$1\" == -* ]]; do if [[ \"$1\" == -a ]]; then typed \"${{(P)2[@]}}\"; return; fi; shift; done; typed \"$@\"; }}
_describe() {{ local -a kept; kept=(\"${{(P)2[@]}}\"); typed \"${{kept[@]%%:*}}\"; }}
_files() {{ :; }}
words=({list}); CURRENT=$#words; _zeff; exit 0",
                            file.display()
                        ),
                    ]);
                }
                "fish" => {
                    command.args([
                        "--no-config",
                        "--private",
                        "-c",
                        &format!("source '{}'; complete -C '{line}'", file.display()),
                    ]);
                }
                _ => {
                    command.args([
                        "-NoProfile",
                        "-NonInteractive",
                        "-Command",
                        &format!(
                            "$ErrorActionPreference = 'Stop'; Get-Content -Raw -LiteralPath '{}' | Invoke-Expression; (TabExpansion2 -inputScript '{line}' -cursorColumn {}).CompletionMatches | ForEach-Object {{ $_.CompletionText }}",
                            file.display(),
                            line.len()
                        ),
                    ]);
                }
            }
            let answer = command.output().expect("the shell runs");
            let said = String::from_utf8_lossy(&answer.stdout);
            // Fish writes what a completion says after a tab.
            let got: Vec<&str> = said
                .lines()
                .map(|l| l.split('\t').next().unwrap_or(l).trim())
                .filter(|l| !l.is_empty())
                .collect();
            assert!(
                answer.status.success(),
                "{shell} on `{line}`: {}",
                String::from_utf8_lossy(&answer.stderr)
            );
            for word in offered {
                assert!(
                    got.contains(word),
                    "{shell} on `{line}` lacks {word}: {got:?}"
                );
            }
            for word in not_offered {
                assert!(
                    !got.contains(word),
                    "{shell} on `{line}` offers {word}: {got:?}"
                );
            }
        }
    }
    assert!(tried.contains(&"bash"), "bash was not found");
    for name in &required {
        let shell = if name == "pwsh" {
            "powershell"
        } else {
            name.as_str()
        };
        assert!(
            tried.contains(&shell),
            "{name} is required by ZEFF_SHELLS and was not tried"
        );
    }
}

/// Every `zeff run` leaves its record in the project (Engine and Project Specification,
/// section 2, "Recorded runs"; release 0.11.0, step 28) and names it in its closing line, on
/// standard error. The provisional record of releases 0.9.0 and 0.10.0 is no longer written.
#[test]
fn a_run_leaves_its_record_in_the_project_and_names_it_in_its_closing_line() {
    let (_dir, project) = demo();
    let runs = project.join(".zeff").join("runs");
    assert!(!runs.exists(), "a new project has no run");
    std::fs::write(
        project.join("scripts/main.zeff"),
        "let w = dataset(wages)\nprint(w.mean(wage, weights: hours))\n",
    )
    .unwrap();
    let o = zeff(&project, &["run"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    // The script's own warnings, and after them the closing line, which is the last line of
    // standard error and no part of standard output.
    let said = String::from_utf8_lossy(&o.stderr).into_owned();
    let last = said.lines().last().expect("a closing line");
    let named = recorded(&o).expect("the run names its record");
    assert_eq!(last, format!("run recorded: {named}"));
    assert!(!out(&o).contains("run recorded"), "{}", out(&o));
    assert_eq!(
        err(&o)
            .lines()
            .filter(|line| !line.starts_with("warning[W0201]"))
            .count(),
        0,
        "{}",
        err(&o)
    );
    // The name is a folder of the project that holds the record, called by the day and the
    // time the run began: `.zeff/runs/2026-12-19T14-03-22`.
    let id = named.strip_prefix(".zeff/runs/").expect("in the runs");
    assert!(
        id.len() >= 19
            && id.as_bytes()[10] == b'T'
            && id
                .bytes()
                .all(|b| b.is_ascii_digit() || b == b'-' || b == b'T'),
        "{id}"
    );
    let records = |runs: &Path| -> Vec<String> {
        let mut names: Vec<_> = std::fs::read_dir(runs)
            .unwrap()
            .flatten()
            .map(|entry| entry.path())
            .collect();
        names.sort();
        names
            .iter()
            .map(|path| {
                assert!(path.is_dir(), "no provisional record is written: {path:?}");
                std::fs::read_to_string(path.join("run.json")).unwrap()
            })
            .collect()
    };
    let kept = records(&runs);
    assert_eq!(kept.len(), 1);
    assert_eq!(
        std::fs::read_to_string(project.join(&named).join("run.json")).unwrap(),
        kept[0]
    );
    let record = zeff_engine::run_record::Record::read(&kept[0]).expect("a record");
    assert_eq!(record.id, id);
    assert_eq!(record.text(), kept[0], "written as this engine writes it");
    // What the build says of itself, as `zeff version --verbose` gives it.
    assert_eq!(
        (record.engine.version.as_str(), record.engine.build.as_str()),
        (VERSION, "source")
    );
    let version = zeff(&project, &["version", "--verbose"]);
    for fact in [
        &record.engine.target,
        &record.engine.commit,
        &record.engine.toolchain,
    ] {
        let fact = fact.as_deref().expect("the build says it");
        assert!(out(&version).contains(fact), "{fact} in {}", out(&version));
    }
    assert_eq!(
        (record.script.as_str(), record.exit_code),
        ("scripts/main.zeff", 0)
    );
    assert!(
        record.calls.iter().any(|call| {
            (call.function.as_str(), call.package.as_str()) == ("mean", "data")
                && call.options == ["weights"]
        }),
        "{:?}",
        record.calls
    );
    // Each statement with when it began and how long it took.
    assert_eq!(record.statements.len(), 2);
    for statement in &record.statements {
        assert!(statement.ran && statement.began.is_some() && statement.duration_us.is_some());
    }
    assert!(record.duration_us.is_some() && record.on.is_some() && record.at.is_some());
    // Under `--format json` the record is named in the output, and nothing is said.
    let o = zeff(&project, &["run", "--format", "json"]);
    assert_eq!(code(&o), 0);
    assert_eq!(String::from_utf8_lossy(&o.stderr), "");
    assert!(out(&o).contains("\"record\": \".zeff/runs/"), "{}", out(&o));
    assert_eq!(records(&runs).len(), 2);
    // A run that stops is a run, with how it ended; `check` and `eval` are not runs.
    std::fs::write(
        project.join("scripts/main.zeff"),
        "print(1)\nprint(no_such)\n",
    )
    .unwrap();
    let o = zeff(&project, &["run"]);
    assert_eq!(code(&o), 1);
    assert!(recorded(&o).is_some(), "a run that stops is recorded");
    let _ = zeff(&project, &["check"]);
    let _ = zeff(&project, &["eval", "1 + 1"]);
    let kept = records(&runs);
    assert_eq!(kept.len(), 3);
    assert!(
        kept.iter()
            .any(|record| record.contains("\"exit_code\": 1,\n")),
        "{kept:?}"
    );
    // A project that cannot be written still runs: the record is left out, and so is the
    // line.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::write(project.join("scripts/main.zeff"), "print(2)\n").unwrap();
        std::fs::set_permissions(&runs, std::fs::Permissions::from_mode(0o555)).unwrap();
        let o = zeff(&project, &["run"]);
        std::fs::set_permissions(&runs, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(
            (
                code(&o),
                out(&o).as_str(),
                String::from_utf8_lossy(&o.stderr).as_ref()
            ),
            (0, "2\n", "")
        );
        assert_eq!(records(&runs).len(), 3);
    }
}

/// A text of `zeff runs` with what changes from one run of the tests to the next made
/// still: each run's name, given in the order of `names`, each time a run or a statement
/// took, the line that says when a run began and the engine's line, which names the machine
/// and the commit. Spaces that pad a column are made two, since the width of a column
/// follows what it holds.
fn runs_masked(text: &str, names: &[String]) -> String {
    let mut text = text.replace(VERSION, "<version>");
    for (at, name) in names.iter().enumerate() {
        text = text.replace(name.as_str(), &format!("<run {}>", at + 1));
    }
    let words: Vec<String> = text
        .split('\n')
        .map(|line| {
            let trimmed = line.trim_start();
            if trimmed.starts_with("began ") {
                return "  began <when>".to_string();
            }
            if trimmed.starts_with("engine ") {
                return "  engine <engine>".to_string();
            }
            if trimmed.starts_with("memory ") {
                return "  memory <most>".to_string();
            }
            let mut out: Vec<String> = Vec::new();
            for word in line.split(' ') {
                let took = matches!(word, "ms" | "s")
                    && out.last().is_some_and(|before| {
                        !before.is_empty() && before.chars().all(|c| c.is_ascii_digit() || c == '.')
                    });
                if took {
                    out.pop();
                    out.push("<took>".to_string());
                } else {
                    out.push(word.to_string());
                }
            }
            let joined = out.join(" ");
            let mut squeezed = String::new();
            let mut spaces = 0;
            for c in joined.chars() {
                if c == ' ' {
                    spaces += 1;
                } else {
                    if spaces > 0 {
                        let keep = if squeezed.is_empty() {
                            spaces
                        } else {
                            spaces.min(2)
                        };
                        squeezed.push_str(&" ".repeat(keep));
                    }
                    spaces = 0;
                    squeezed.push(c);
                }
            }
            squeezed
        })
        .collect();
    words.join("\n")
}

/// `zeff check` on the outputs and `zeff run --clean-output` (open decision #231, L9 and
/// L10; release 0.11.0, step 32b): a file of `output/` that no script's latest run wrote,
/// a script that reads what another writes, and the files the option removes.
#[test]
fn check_names_stale_outputs_and_joined_scripts_and_clean_output_removes_them() {
    let (_dir, project) = demo();
    let write = |name: &str, text: &str| std::fs::write(project.join(name), text).unwrap();
    write(
        "scripts/clean.zeff",
        "let w = dataset(wages)\nw.head(5).save(\"output/top.csv\")\nw.save(\"output/clean.csv\")\n",
    );
    write(
        "scripts/report.zeff",
        "let c = import(\"output/clean.csv\")\nprint(c.n_rows())\n",
    );
    let first = zeff(&project, &["run", "scripts/clean.zeff"]);
    assert_eq!(code(&first), 0, "{}", err(&first));
    let o = zeff(&project, &["run", "scripts/report.zeff"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    // The script changed: it now writes `top3.csv`, and `top.csv` stays behind.
    write(
        "scripts/clean.zeff",
        "let w = dataset(wages)\nw.head(3).save(\"output/top3.csv\")\nw.save(\"output/clean.csv\")\n",
    );
    let o = zeff(&project, &["run", "scripts/clean.zeff"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    write("output/hand.txt", "by hand\n");
    let name = recorded(&first)
        .expect("the run names its record")
        .trim_start_matches(".zeff/runs/")
        .to_string();
    let o = zeff(&project, &["check"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    insta::assert_snapshot!("check_outputs", err(&o).replace(&name, "<run>"));
    let o = zeff(&project, &["check", "--deny-warnings"]);
    assert_eq!(code(&o), 3, "{}", err(&o));
    // `--clean-output` removes the two, and says so before the run.
    let o = zeff(&project, &["run", "--clean-output", "scripts/clean.zeff"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(
        err(&o).starts_with(
            "--clean-output removed `output/hand.txt`, which no script's latest run wrote\n--clean-output removed `output/top.csv`, which no script's latest run wrote\n"
        ),
        "{}",
        err(&o)
    );
    assert!(!project.join("output/hand.txt").exists());
    assert!(!project.join("output/top.csv").exists());
    assert!(project.join("output/top3.csv").exists());
    // After a run that reaches its end, what its script no longer writes goes too.
    write(
        "scripts/clean.zeff",
        "let w = dataset(wages)\nw.save(\"output/clean.csv\")\n",
    );
    let o = zeff(&project, &["run", "--clean-output", "scripts/clean.zeff"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(
        err(&o).contains(
            "--clean-output removed `output/top3.csv`, which no script's latest run wrote\n"
        ),
        "{}",
        err(&o)
    );
    assert!(!project.join("output/top3.csv").exists());
    let o = zeff(&project, &["check"]);
    assert!(!err(&o).contains("W0709"), "{}", err(&o));
    assert!(err(&o).contains("warning[W0710]"), "{}", err(&o));
    // The option belongs to `zeff run`.
    let o = zeff(&project, &["check", "--clean-output"]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o).starts_with("error: `--clean-output` applies to `zeff run`\n"),
        "{}",
        err(&o)
    );
    // And the two pages of `zeff explain`.
    for code_name in ["W0709", "W0710"] {
        let o = zeff(&project, &["explain", code_name]);
        assert_eq!(code(&o), 0, "{code_name}");
        assert!(out(&o).contains(&format!("{code_name}: ")), "{}", out(&o));
    }
}

/// `zeff runs list` and `zeff runs show` (Engine and Project Specification, section 2.1;
/// release 0.11.0, step 32): the recorded runs, the latest first, and one run in words.
#[test]
fn runs_list_and_show_read_the_recorded_runs() {
    let (dir, project) = demo();
    let o = zeff(&project, &["runs", "list"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(
        out(&o),
        "this project has no recorded run: `zeff run` records each run\n"
    );
    let o = zeff(&project, &["runs", "show"]);
    assert_eq!(code(&o), 1);
    assert_eq!(
        err(&o),
        "error: this project has no recorded run: `zeff run` records each run\n"
    );
    // A run that ends well, and one that stops.
    std::fs::write(
        project.join("scripts/main.zeff"),
        "let w = dataset(wages)\nlet m = w.mean(wage)\nprint(m)\n",
    )
    .unwrap();
    let first = zeff(&project, &["run"]);
    assert_eq!(code(&first), 0, "{}", err(&first));
    // Two runs within one second are told apart by a number, and so they still are here.
    std::fs::write(
        project.join("scripts/main.zeff"),
        "let w = dataset(wages)\nerror(\"no further\")\n",
    )
    .unwrap();
    let second = zeff(&project, &["run"]);
    assert_eq!(code(&second), 1);
    let names: Vec<String> = [&second, &first]
        .iter()
        .map(|o| {
            recorded(o)
                .expect("the run names its record")
                .trim_start_matches(".zeff/runs/")
                .to_string()
        })
        .collect();
    let o = zeff(&project, &["runs", "list"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    insta::assert_snapshot!("runs_list", runs_masked(&out(&o), &names));
    let o = zeff(&project, &["runs", "list", "./scripts/main.zeff"]);
    assert!(
        out(&o).starts_with("2 runs of `scripts/main.zeff`, the latest first\n"),
        "{}",
        out(&o)
    );
    let o = zeff(&project, &["runs", "list", "scripts/other.zeff"]);
    assert_eq!(
        out(&o),
        "no run of `scripts/other.zeff` is recorded in this project\n"
    );
    // The latest run, shown; and the first, by its name.
    let o = zeff(&project, &["runs", "show"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    insta::assert_snapshot!("runs_show", runs_masked(&out(&o), &names));
    let o = zeff(&project, &["runs", "show", &names[1]]);
    assert!(
        out(&o).starts_with(&format!("run {} of scripts/main.zeff\n", names[1])),
        "{}",
        out(&o)
    );
    assert!(
        out(&o).contains("  ended    at its end (exit code 0)\n"),
        "{}",
        out(&o)
    );
    let o = zeff(&project, &["runs", "show", "last"]);
    assert!(
        out(&o).starts_with(&format!("run {} of scripts/main.zeff\n", names[0])),
        "{}",
        out(&o)
    );
    // In JSON: the list in one line, and a run as its record holds it.
    let o = zeff(&project, &["runs", "list", "--format", "json"]);
    let listed: serde_json::Value = serde_json::from_str(&out(&o)).expect("JSON");
    assert_eq!(listed["type"], "runs");
    assert_eq!(listed["runs"][0]["run"], names[0].as_str());
    assert_eq!(listed["runs"][0]["error"]["code"], "Z0001");
    assert_eq!(listed["runs"][1]["ended"], "at its end");
    let o = zeff(&project, &["--format", "json", "runs", "show", &names[1]]);
    let shown: serde_json::Value = serde_json::from_str(&out(&o)).expect("JSON");
    let file: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(project.join(format!(".zeff/runs/{}/run.json", names[1])))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(shown, file);
    // A run that is not there, and what the command does not take.
    for (args, message) in [
        (
            &["runs", "show", "1999"][..],
            "error: no recorded run is named `1999`: `zeff runs list` lists them\n",
        ),
        (
            &["runs"][..],
            "error: `zeff runs` takes `list`, `show` or `diff`, as in `zeff runs list`\n\nrun `zeff help` to see the commands\n",
        ),
        (
            &["runs", "list", "a", "b"][..],
            "error: `zeff runs list` takes at most one script, as in `zeff runs list scripts/clean.zeff`\n\nrun `zeff help` to see the commands\n",
        ),
        (
            &["runs", "show", "a", "b"][..],
            "error: `zeff runs show` takes at most one run, as in `zeff runs show last`\n\nrun `zeff help` to see the commands\n",
        ),
        (
            &["runs", "diff", "a", "b", "c"][..],
            "error: `zeff runs diff` compares two runs, as in `zeff runs diff <run> <run>`\n\nrun `zeff help` to see the commands\n",
        ),
    ] {
        let o = zeff(&project, args);
        assert_eq!(code(&o), 1, "{args:?}");
        assert_eq!(err(&o), message, "{args:?}");
    }
    let o = zeff(dir.path(), &["runs", "list"]);
    assert!(
        code(&o) == 1 && err(&o).starts_with("error[Z0709]"),
        "{}",
        err(&o)
    );
    // The two runs compared: by default the latest and the one of its script before it.
    let o = zeff(&project, &["runs", "diff"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    insta::assert_snapshot!("runs_diff", runs_masked(&out(&o), &names));
    let o = zeff(&project, &["runs", "diff", &names[0], &names[1]]);
    assert!(
        out(&o).starts_with(&format!(
            "run {} against run {}, both of scripts/main.zeff\n",
            names[0], names[1]
        )),
        "{}",
        out(&o)
    );
    let o = zeff(&project, &["runs", "diff", "--format", "json"]);
    let compared: serde_json::Value = serde_json::from_str(&out(&o)).expect("JSON");
    assert_eq!(compared["type"], "runs_diff");
    assert_eq!(compared["first"]["run"], names[1].as_str());
    assert_eq!(compared["agree"], false);
    assert_eq!(compared["differences"][0]["part"], "ended");
    assert_eq!(compared["differences"][0]["second"]["exit_code"], 1);
    let o = zeff(&project, &["runs", "diff", "1999"]);
    assert_eq!(code(&o), 1);
    assert_eq!(
        err(&o),
        "error: no recorded run is named `1999`: `zeff runs list` lists them\n"
    );
}

/// `zeff audit` (Language Reference, section 11.1; release 0.9.0, step 22c): the recorded runs
/// of the project read against the list this engine carries.
#[test]
fn audit_reads_the_recorded_runs_against_the_known_issues() {
    let (dir, project) = demo();
    // No run yet.
    let o = zeff(&project, &["audit"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(
        out(&o).starts_with("this project has no recorded run: runs are recorded from Zeff 0.9.0"),
        "{}",
        out(&o)
    );
    // A run of this engine, which no known issue affects.
    std::fs::write(
        project.join("scripts/main.zeff"),
        "print(dataset(wages).mad(wage))\n",
    )
    .unwrap();
    assert_eq!(code(&zeff(&project, &["run"])), 0);
    let o = zeff(&project, &["audit"]);
    assert_eq!(code(&o), 0);
    // A build made before the release that corrects issue 3 is counted as having it, since
    // such a build need not carry the correction; the release itself has none.
    let pin = if VERSION.starts_with("0.9.0-") {
        "has 1 known wrong result: issue 3 (`compare`), fixed in 0.9.0\n  the pin does not move by itself: `zeff engine use 0.9.0` runs the project on both engines, says what differs, and moves it"
    } else if VERSION.starts_with("0.10.0-") {
        // Likewise for the six that 0.10.0 corrects (steps 48a and 49c).
        "has 8 known wrong results: issue 4 (`reg`, `ivreg`), fixed in 0.10.0; issue 5 (`correlation`), fixed in 0.10.0; issue 6 (`quantile`), fixed in 0.10.0; issue 7 (`reg`, `ivreg`, `glm`), fixed in 0.10.0; issue 8 (`influence`), fixed in 0.10.0; issue 9 (`t_test` with `weights:`, `anova` with `weights:`, `chi2_test` with `weights:`), fixed in 0.10.0; issue 10 (`cdf`), fixed in 0.10.0; issue 11 (`quantile`), fixed in 0.10.0\n  the pin does not move by itself: `zeff engine use 0.10.0` runs the project on both engines, says what differs, and moves it"
    } else if VERSION.starts_with("0.11.0-") {
        // Likewise for the twelve that 0.11.0 corrects (steps 50b, 52a, 52c, 55a2, 55a4, 64c and 64d).
        "has 12 known wrong results: issue 12 (`pdf`, `cdf`, `quantile`, `draw`), fixed in 0.11.0; issue 13 (`cdf` with `upper:`), fixed in 0.11.0; issue 14 (`reg`, `ivreg`), fixed in 0.11.0; issue 15 (`reg` with `se:` or `cluster:`, `ivreg` with `se:` or `cluster:`), fixed in 0.11.0; issue 16 (`sd` with `weights:`, `summary` with `weights:`), fixed in 0.11.0; issue 17 (`calibration`), fixed in 0.11.0; issue 18 (`quantile`, `bin`, `winsorize`, `quantile_group`), fixed in 0.11.0; issue 19 (`import` with `na_values:`), fixed in 0.11.0; issue 20 (`chi2_test` with `p:`), fixed in 0.11.0; issue 21 (`import` with `na_values:`), fixed in 0.11.0; issue 22 (`quantile`, `draw`), fixed in 0.11.0; issue 23 (`lower`, `upper`), fixed in 0.11.0\n  the pin does not move by itself: `zeff engine use 0.11.0` runs the project on both engines, says what differs, and moves it"
    } else {
        "has no known wrong result"
    };
    assert_eq!(
        out(&o),
        format!(
            "no recorded run of this project is affected by a known issue\nZeff {VERSION}, which this project pins, {pin}\n1 run read against the 23 issues known to Zeff {VERSION}\n"
        )
    );
    // A run made long ago on an engine that issue 1 affects, as its record would say.
    std::fs::write(
        project.join(".zeff/runs/20201012-093000.toml"),
        "format = 0\nengine = \"0.6.0\"\nbuild = \"source\"\non = \"2020-10-12\"\nat = \"09:30:00\"\nscript = \"scripts/main.zeff\"\nexit_code = 0\n\n[[call]]\nfunction = \"mad\"\npackage = \"stats\"\noptions = []\n",
    )
    .unwrap();
    let o = zeff(&project, &["audit"]);
    assert_eq!(code(&o), 1, "a recorded run is affected");
    assert!(
        out(&o).starts_with(
            "your run of 12 October 2020 used `mad`, affected by issue 1, fixed in 0.7.0\n  scripts/main.zeff on Zeff 0.6.0: "
        ),
        "{}",
        out(&o)
    );
    assert!(
        out(&o).contains("\n2 runs read against the 23 issues known to Zeff "),
        "{}",
        out(&o)
    );
    assert_eq!(err(&o), "");
    let o = zeff(&project, &["audit", "--format", "json"]);
    assert_eq!(code(&o), 1);
    assert!(
        out(&o).contains("\"runs\": 2, \"issues\": 23, \"affected\": [{\"issue\": 1, \"fixed\": \"0.7.0\", \"script\": \"scripts/main.zeff\", \"engine\": \"0.6.0\", \"function\": \"mad\""),
        "{}",
        out(&o)
    );
    // It takes nothing after it, and needs a project.
    let o = zeff(&project, &["audit", "everything"]);
    assert!(
        code(&o) == 1 && err(&o).contains("`zeff audit` takes no arguments"),
        "{}",
        err(&o)
    );
    let o = zeff(dir.path(), &["audit"]);
    assert!(
        code(&o) == 1 && err(&o).starts_with("error[Z0709]"),
        "{}",
        err(&o)
    );
}

/// `zeff run --format json` (open decision #175, C5; release 0.9.0, step 26a): the run as one
/// record, each statement with its result's type and dimensions, what it printed and said,
/// and what it depends on; nothing else is written.
#[test]
fn a_run_is_given_as_a_record_of_its_statements() {
    let (_dir, project) = demo();
    std::fs::write(
        project.join("scripts/main.zeff"),
        "seed(3)\nlet w = dataset(wages)\nlet some = w.sample(n: 20)\nlet fit = some.reg(log(wage) ~ educ +\n    exper)\nprint(some.n_rows())\nsome.save(\"output/some.csv\")\n",
    )
    .unwrap();
    std::fs::create_dir_all(project.join("output")).unwrap();
    let o = zeff(&project, &["run", "--format", "json", "--width", "90"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(err(&o), "", "the messages are in the record");
    let record = out(&o);
    assert!(
        record.starts_with(
            r#"{"script": "scripts/main.zeff", "exit_code": 0, "width": 90, "stderr": "note: 20 of 18,412 rows sampled with seed 3 (line 3)\nnote: saved output/some.csv"#
        ),
        "{record}"
    );
    assert_eq!(record.lines().count(), 1, "one record on one line");
    for part in [
        r#"{"index": 1, "line": 1, "end_line": 1, "ran": true, "name": null, "type": null,"#,
        r#"{"index": 2, "line": 2, "end_line": 2, "ran": true, "name": "w", "type": "Frame", "rows": 18412, "columns": 11, "length": null, "n": null,"#,
        r#"{"index": 3, "line": 3, "end_line": 3, "ran": true, "name": "some", "type": "Frame", "rows": 20, "columns": 11,"#,
        r#""reads": [2], "calls": [], "seeds": false, "draws": true, "reads_file": false, "writes_file": false, "drew": true, "error": null, "key": "blake3:"#,
        r#"{"index": 4, "line": 4, "end_line": 5, "ran": true, "name": "fit", "type": "RegFit", "rows": null, "columns": null, "length": null, "n": 20,"#,
        r#""stdout": "20\n", "stderr": "", "reads": [3],"#,
        r#""reads": [3], "calls": [], "seeds": false, "draws": false, "reads_file": false, "writes_file": true, "drew": false, "error": null, "key": "blake3:"#,
    ] {
        assert!(record.contains(part), "{part}\n in {record}");
    }
    // What the plain run prints is unchanged, and is what the statements of the record hold.
    let plain = zeff(&project, &["run"]);
    assert_eq!(out(&plain), "20\n");
    // A run that stops: its exit code, the statement that stopped it, and the rest not run.
    std::fs::write(
        project.join("scripts/main.zeff"),
        "let w = dataset(wages)\nassert(w.n_rows() < 5, \"too many rows\")\nlet late = w.head(2)\n",
    )
    .unwrap();
    let o = zeff(&project, &["--format=json", "run"]);
    assert_eq!(code(&o), 1);
    assert_eq!(err(&o), "");
    let record = out(&o);
    assert!(
        record.starts_with(
            r#"{"script": "scripts/main.zeff", "exit_code": 1, "width": 118, "stderr": ""#
        ),
        "{record}"
    );
    assert!(
        record.contains(
            r#"{"index": 3, "line": 3, "end_line": 3, "ran": false, "name": "late", "type": null,"#
        ),
        "{record}"
    );
    assert!(record.contains("too many rows"), "{record}");
    // The statement that stopped the run carries its error as a record (step 27): the code,
    // the message and the place, where the statements before it have none.
    assert!(
        record.contains(
            r#""drew": false, "error": {"code": "Z0001", "severity": "error", "message": "too many rows", "file": "scripts/main.zeff", "span": {"line": 2, "column": 1, "end_line": 2, "end_column": 7}"#
        ),
        "{record}"
    );
    assert_eq!(record.matches(r#""error": null"#).count(), 2, "{record}");
    // A script that does not pass its check: nothing ran, and the record says why.
    std::fs::write(
        project.join("scripts/main.zeff"),
        "let m = dataset(wages).mean(no_such)\n",
    )
    .unwrap();
    let o = zeff(&project, &["run", "--format", "json"]);
    assert_eq!(code(&o), 1);
    let record = out(&o);
    assert!(
        record.contains(r#""ran": false, "name": "m""#) && record.contains("Z0101"),
        "{record}"
    );
}

/// The chain of an error as fields (open decision #175, C22; release 0.9.0, step 27): the
/// record of a run names, for the statement that stopped it, each call the error came through
/// with what it was given, and each pass of a loop with what the loop variable held; and the
/// plain run prints the message it printed before.
#[test]
fn a_run_that_stops_inside_a_function_and_a_loop_gives_the_chain_as_fields() {
    let (_dir, project) = demo();
    let script = "/// The mean wage of the rows with more schooling than a threshold.\nfn mean_above(data: Frame, years: Float) -> Float {\n    let kept = data.where(educ > years)\n    assert(kept.n_rows() > 0, \"no worker has that much schooling\")\n    kept.mean(wage)\n}\nlet w = dataset(wages)\nfor years in [8.0, 12.0, 40.0, 16.0] {\n    print(w.mean_above(years))\n}\n";
    std::fs::write(project.join("scripts/main.zeff"), script).unwrap();
    let plain = zeff(&project, &["run"]);
    assert_eq!(code(&plain), 1);
    // Printed: the one call, as since 0.7.0, and no line for the pass.
    let said = err(&plain);
    assert!(
        said.contains(
            "= in: `mean_above(data: a frame of 18,412 rows × 11 variables, years: 40)`, called at scripts/main.zeff:9:13"
        ),
        "{said}"
    );
    assert_eq!(said.matches("= in: ").count(), 1, "{said}");
    assert!(!said.contains("pass"), "{said}");
    let o = zeff(&project, &["run", "--format", "json"]);
    assert_eq!(code(&o), 1);
    let record = out(&o);
    // The printed lines, as they were; then the same call as fields, and the pass.
    assert!(
        record.contains(concat!(
            r#""trace": ["`mean_above(data: a frame of 18,412 rows × 11 variables, years: 40)`, called at scripts/main.zeff:9:13"], "#,
            r#""chain": [{"kind": "call", "function": "mean_above", "given": [{"name": "data", "value": "a frame of 18,412 rows × 11 variables"}, {"name": "years", "value": "40"}], "file": "scripts/main.zeff", "line": 9, "column": 13}, "#,
            r#"{"kind": "pass", "pass": 3, "of": 4, "variable": "years", "value": "40", "file": "scripts/main.zeff", "line": 8, "column": 5}], "mark": null"#
        )),
        "{record}"
    );
    // The text of the record's `stderr` is what the plain run printed.
    assert!(
        record.contains("no worker has that much schooling"),
        "{record}"
    );
}

/// `--width` holds for everything a run prints (release 0.9.0, step 26b): a frame printed by
/// `print`, alone, beside other values and inside a loop, as one given by a statement that is
/// an expression. Before this step `print` kept to the default width whatever was asked.
#[test]
fn print_keeps_to_the_width_of_the_run_wherever_it_stands() {
    let (_dir, project) = demo();
    std::fs::write(
        project.join("scripts/main.zeff"),
        "let wide = frame(alpha_long_name = [1.5, 2.5], beta_long_name = [3.5, 4.5], gamma_long_name = [5.5, 6.5], delta_long_name = [7.5, 8.5], epsilon_long = [1.0, 2.0])\nprint(wide)\nfor i in 1..2 { print(wide) }\nprint(\"beside\", wide)\nwide\n",
    )
    .unwrap();
    let narrow = zeff(&project, &["run", "--width", "50"]);
    assert_eq!(code(&narrow), 0, "{}", err(&narrow));
    let text = out(&narrow);
    assert!(
        text.lines().all(|line| line.chars().count() <= 50),
        "{text}"
    );
    // The frame is printed five times, each in three blocks of columns.
    assert_eq!(
        text.matches("alpha_long_name   beta_long_name\n").count(),
        5,
        "{text}"
    );
    assert_eq!(text.matches("      epsilon_long\n").count(), 5, "{text}");
    // At the default width nothing has changed: each print is one block.
    let plain = zeff(&project, &["run"]);
    let text = out(&plain);
    assert_eq!(
        text.lines().map(|line| line.chars().count()).max(),
        Some(89),
        "{text}"
    );
    assert_eq!(text.matches("epsilon_long\n").count(), 5, "{text}");
}

/// Where a script writes and reads, through `zeff run` as a user meets it (open decision
/// #231, L1 to L3; release 0.11.0, step 11). The three loopholes are tried as they were when
/// the decision was written, in a project made by `zeff new`: each is refused and nothing is
/// changed. Then two runs: the record of the first is what lets the second name it.
#[test]
fn a_script_writes_into_output_and_reads_nothing_of_the_engines() {
    let (_dir, project) = demo();
    let wages = "id,wage\n1,23.4\n2,19.0\n";
    std::fs::write(project.join("data/wages.csv"), wages).unwrap();
    let script = |name: &str, text: &str| {
        std::fs::write(project.join("scripts").join(name), text).unwrap();
    };
    let read = "let w = import(\"data/wages.csv\")\n";
    // L1: the input read and replaced. L2: a file placed among the scripts and the runs.
    for (path, why) in [
        (
            "data/wages.csv",
            "`data/` is not a folder that scripts write into",
        ),
        ("scripts/evil.csv", "`scripts/` holds the project's scripts"),
        (
            ".zeff/runs/fake.csv",
            "the engine keeps `.zeff/` for itself",
        ),
    ] {
        script(
            "main.zeff",
            &format!("{read}w.where(wage > 20).save(\"{path}\")\n"),
        );
        let o = zeff(&project, &["run"]);
        assert_eq!(code(&o), 1, "{path}: {}", err(&o));
        assert!(
            err(&o).contains(&format!("error[Z0707]: cannot write `{path}`: {why}")),
            "{}",
            err(&o)
        );
    }
    assert_eq!(
        std::fs::read_to_string(project.join("data/wages.csv")).unwrap(),
        wages
    );
    assert!(!project.join("scripts/evil.csv").exists());
    assert!(!project.join(".zeff/runs/fake.csv").exists());
    // L3: a file among the runs is not read, and `zeff check` says so before any run.
    std::fs::write(project.join(".zeff/runs/fake.csv"), "a\n1\n").unwrap();
    script("main.zeff", "import(\".zeff/runs/fake.csv\")\n");
    for command in ["run", "check"] {
        let o = zeff(&project, &[command]);
        assert_eq!(code(&o), 1, "{command}: {}", err(&o));
        assert!(
            err(&o).contains(
                "error[Z0719]: path `.zeff/runs/fake.csv` is in `.zeff/`, which scripts do not read"
            ),
            "{command}: {}",
            err(&o)
        );
    }
    // One script writes a file of `output/` and another reads it: a warning names the run.
    script("make.zeff", &format!("{read}w.save(\"clean.csv\")\n"));
    script(
        "main.zeff",
        "let c = import(\"output/clean.csv\")\nprint(c.n_rows())\n",
    );
    let o = zeff(&project, &["run", "scripts/make.zeff"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let o = zeff(&project, &["run"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(out(&o), "2\n");
    assert!(
        err(&o).contains(
            "warning[W0704]: `output/clean.csv` was written by an earlier run, the run of `scripts/make.zeff` on 20"
        ),
        "{}",
        err(&o)
    );
    // The script that made the file makes it again, though another has read it since.
    let o = zeff(&project, &["run", "scripts/make.zeff"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    // The records hold what each run read and wrote.
    let mut records: Vec<zeff_engine::run_record::Record> =
        std::fs::read_dir(project.join(".zeff/runs"))
            .unwrap()
            .flatten()
            .filter(|entry| entry.path().is_dir())
            .map(|entry| std::fs::read_to_string(entry.path().join("run.json")).unwrap())
            .map(|text| zeff_engine::run_record::Record::read(&text).expect("a record"))
            .collect();
    records.retain(|record| record.exit_code == 0);
    let paths = |record: &zeff_engine::run_record::Record| -> (Vec<String>, Vec<String>) {
        (
            record.read.iter().map(|file| file.path.clone()).collect(),
            record.wrote.iter().map(|file| file.path.clone()).collect(),
        )
    };
    assert!(
        records.iter().any(|record| paths(record)
            == (
                vec!["data/wages.csv".to_string()],
                vec!["output/clean.csv".to_string()]
            )),
        "{records:?}"
    );
    assert!(
        records
            .iter()
            .any(|record| paths(record).0 == ["output/clean.csv"]),
        "{records:?}"
    );
    // Each file with the hash of its bytes: what one run wrote is what the next read.
    let made = records
        .iter()
        .find_map(|record| record.wrote.first())
        .expect("a file written");
    let used = records
        .iter()
        .find_map(|record| {
            record
                .read
                .iter()
                .find(|file| file.path == "output/clean.csv")
        })
        .expect("the file read");
    assert_eq!((&made.hash, made.bytes), (&used.hash, used.bytes));
    assert_eq!(
        made.hash,
        zeff_engine::run_record::hash_of(&std::fs::read(project.join("output/clean.csv")).unwrap())
    );
    // With `data/` declared writable, the input a run has read is still not replaced by a
    // later run of another script.
    let toml = std::fs::read_to_string(project.join("zeff.toml")).unwrap();
    let declared: String = toml
        .lines()
        .map(|line| {
            if line.starts_with("edition") {
                format!("{line}\nwritable = [\"data\"]\n")
            } else {
                format!("{line}\n")
            }
        })
        .collect();
    assert!(declared.contains("writable"), "{toml}");
    std::fs::write(project.join("zeff.toml"), declared).unwrap();
    script(
        "other.zeff",
        "frame(id = [9], wage = [0.0]).save(\"data/wages.csv\")\n",
    );
    let o = zeff(&project, &["run", "scripts/other.zeff"]);
    assert_eq!(code(&o), 1, "{}", err(&o));
    assert!(
        err(&o).contains("error[Z0718]: cannot overwrite `data/wages.csv`: the run of `scripts/"),
        "{}",
        err(&o)
    );
    assert_eq!(
        std::fs::read_to_string(project.join("data/wages.csv")).unwrap(),
        wages
    );
    // A new file of the declared folder is written.
    script("other.zeff", "frame(id = [9]).save(\"data/made.csv\")\n");
    let o = zeff(&project, &["run", "scripts/other.zeff"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(project.join("data/made.csv").is_file());
}

/// Data roots and projects inside projects through the command line (open decision #231, L5,
/// L7 and L17; release 0.11.0, step 12). The project file names a root, the machine's
/// `config.toml` gives its folder, and a root on the whole disk is refused. `zeff new` inside a
/// project is refused, naming the outer project's file, and makes nothing.
#[test]
fn a_root_comes_from_the_machine_and_no_project_is_made_inside_another() {
    let (dir, project) = demo();
    let home = dir.path().join("zeff-home");
    std::fs::create_dir_all(&home).unwrap();
    let surveys = dir.path().join("surveys");
    std::fs::create_dir_all(&surveys).unwrap();
    std::fs::write(surveys.join("wages.csv"), "id,wage\n1,23.4\n2,19.0\n").unwrap();
    let toml = std::fs::read_to_string(project.join("zeff.toml")).unwrap();
    std::fs::write(
        project.join("zeff.toml"),
        format!("{toml}\n[data]\nlfs = {{}}\n"),
    )
    .unwrap();
    std::fs::write(
        project.join("scripts/main.zeff"),
        "print(import(\"lfs:wages.csv\").n_rows())\n",
    )
    .unwrap();
    // No folder on this machine yet.
    let o = zeff_with(&project, &home, "", &["run"]);
    assert_eq!(code(&o), 1, "{}", err(&o));
    assert!(
        err(&o).contains(
            "error[Z0720]: the data root `lfs` cannot be read: it has no folder on this machine"
        ),
        "{}",
        err(&o)
    );
    // The machine gives it one, and the script reads it.
    let folder = surveys.to_string_lossy().replace('\\', "/");
    std::fs::write(
        home.join("config.toml"),
        format!("[roots]\nlfs = \"{folder}\"\n"),
    )
    .unwrap();
    let o = zeff_with(&project, &home, "", &["run"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(out(&o), "2\n");
    // L5, as seen: a root on the whole disk.
    std::fs::write(home.join("config.toml"), "[roots]\nlfs = \"/\"\n").unwrap();
    for command in ["run", "check"] {
        let o = zeff_with(&project, &home, "", &[command]);
        assert_eq!(code(&o), 1, "{command}: {}", err(&o));
        assert!(
            err(&o).contains("error[Z0720]") && err(&o).contains("is the whole disk"),
            "{command}: {}",
            err(&o)
        );
    }
    // L17, as seen: `zeff new inner` run in `data/` of the project.
    let o = zeff(&project.join("data"), &["new", "inner"]);
    assert_eq!(code(&o), 1, "{}", err(&o));
    // The outer project's file is named, as the system gives the folder.
    let first = err(&o).lines().next().unwrap_or_default().to_string();
    assert!(
        first.starts_with(
            "error[Z0707]: cannot make the project `inner` inside another project, whose file is "
        ) && first.ends_with(&format!("demo{}zeff.toml", std::path::MAIN_SEPARATOR)),
        "{}",
        err(&o)
    );
    assert!(!project.join("data/inner").exists());
    assert_eq!(out(&o), "");
}

// ----- zeff init, the lock and the project's folder (open decision #231, L16 to L18) -----

/// Text that `zeff` printed, with the folder `dir` written as `<dir>` however the system gives
/// it, and with `/` between folders.
fn with_dir(text: &str, dir: &Path) -> String {
    let real = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    text.replace(&real.display().to_string(), "<dir>")
        .replace(&dir.display().to_string(), "<dir>")
        .replace('\\', "/")
}

#[test]
fn zeff_init_lists_what_it_adds_and_moves_and_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    // A folder of data and a script, as it was before Zeff.
    let folder = dir.path().join("My Thesis");
    std::fs::create_dir_all(folder.join("data")).unwrap();
    std::fs::write(folder.join("data/wages.csv"), WAGES).unwrap();
    std::fs::write(folder.join("analysis.zeff"), "print(1)\n").unwrap();
    let o = zeff(&folder, &["init"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    insta::assert_snapshot!(
        "init_a_folder_of_data",
        format!(
            "{}--- messages ---\n{}",
            with_dir(&out(&o), dir.path()),
            with_dir(&err(&o), dir.path())
        )
    );
    // What was there is as it was, and what was added is what `zeff new` writes.
    assert_eq!(
        std::fs::read_to_string(folder.join("data/wages.csv")).unwrap(),
        WAGES
    );
    assert_eq!(
        std::fs::read_to_string(folder.join("analysis.zeff")).unwrap(),
        "print(1)\n"
    );
    let toml = std::fs::read_to_string(folder.join("zeff.toml")).unwrap();
    assert!(
        toml.contains("name = \"my_thesis\"") && toml.contains(&format!("zeff = \"{VERSION}\""))
    );
    let ignore = std::fs::read_to_string(folder.join(".gitignore")).unwrap();
    assert!(ignore.contains(".zeff/open.lock\n") && ignore.contains("data/\n"));
    // It is a project: it runs and reads its data.
    std::fs::write(
        folder.join("scripts/main.zeff"),
        "print(import(\"data/wages.csv\").n_rows())\n",
    )
    .unwrap();
    let o = zeff(&folder, &["run"]);
    assert_eq!((code(&o), out(&o).as_str()), (0, "3\n"), "{}", err(&o));
    // A second `zeff init` changes nothing.
    let o = zeff(&folder, &["init"]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o).starts_with("error: this folder is a project already, whose file is "),
        "{}",
        err(&o)
    );
    assert_eq!(out(&o), "");

    // A folder with scripts of its own and its own .gitignore, given a name: its scripts and
    // its .gitignore are kept as they are, and no `main.zeff` is added.
    let survey = dir.path().join("survey");
    std::fs::create_dir_all(survey.join("scripts")).unwrap();
    std::fs::write(survey.join("scripts/clean.zeff"), "print(2)\n").unwrap();
    std::fs::write(survey.join(".gitignore"), "*.log\n").unwrap();
    let o = zeff(&survey, &["init", "survey_2026"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    insta::assert_snapshot!(
        "init_a_folder_with_scripts",
        format!(
            "{}--- messages ---\n{}",
            with_dir(&out(&o), dir.path()),
            with_dir(&err(&o), dir.path())
        )
    );
    assert_eq!(
        std::fs::read_to_string(survey.join(".gitignore")).unwrap(),
        "*.log\n"
    );
    assert!(!survey.join("scripts/main.zeff").exists());
    let o = zeff(&survey, &["run", "scripts/clean.zeff"]);
    assert_eq!((code(&o), out(&o).as_str()), (0, "2\n"), "{}", err(&o));
}

#[test]
fn zeff_init_refuses_a_folder_inside_around_or_above_what_it_must_not_hold() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(code(&zeff(dir.path(), &["new", "demo"])), 0);
    let project = dir.path().join("demo");
    // Inside a project.
    let inner = project.join("data/inner");
    std::fs::create_dir_all(&inner).unwrap();
    let o = zeff(&inner, &["init"]);
    assert_eq!(code(&o), 1);
    let first = err(&o).lines().next().unwrap_or_default().to_string();
    assert!(
        first.starts_with(
            "error[Z0707]: cannot make this folder a project inside another project, whose file is "
        ) && first.ends_with(&format!("demo{}zeff.toml", std::path::MAIN_SEPARATOR)),
        "{}",
        err(&o)
    );
    // Around one: the folder that holds it.
    let o = zeff(dir.path(), &["init", "outer"]);
    assert_eq!(code(&o), 1);
    let first = err(&o).lines().next().unwrap_or_default().to_string();
    assert!(
        first.starts_with(
            "error[Z0707]: cannot make this folder a project around another project, whose file is "
        ) && first.ends_with(&format!("demo{}zeff.toml", std::path::MAIN_SEPARATOR)),
        "{}",
        err(&o)
    );
    // The home folder, and a folder that holds it.
    let above = dir.path().join("above");
    let home = above.join("home");
    std::fs::create_dir_all(&home).unwrap();
    for (folder, what) in [
        (&home, "is your home folder"),
        (&above, "is a folder that holds your home folder"),
    ] {
        let o = Command::new(env!("CARGO_BIN_EXE_zeff"))
            .arg("init")
            .current_dir(folder)
            .env("HOME", &home)
            .env("USERPROFILE", &home)
            .env("ZEFF_HOME", test_home())
            .output()
            .expect("zeff runs");
        assert_eq!(code(&o), 1, "{}", err(&o));
        assert!(
            err(&o).contains(&format!(
                "{what}, and a project there would hold every folder beneath it\n  help: run `zeff init` in the folder of one piece of work"
            )),
            "{}",
            err(&o)
        );
    }
    // Names: none can be made of the folder's, one given that is not a name, two given.
    let odd = dir.path().join("日本");
    std::fs::create_dir_all(&odd).unwrap();
    let o = zeff(&odd, &["init"]);
    assert_eq!(code(&o), 1);
    assert_eq!(
        err(&o),
        "error: no project name can be made of the folder's name `日本`\n  help: give one, as in `zeff init schooling`\n"
    );
    let o = zeff(&odd, &["init", "Bad Name"]);
    assert!(err(&o).contains("`zeff init bad_name`"), "{}", err(&o));
    let o = zeff(&odd, &["init", "a", "b"]);
    assert!(
        err(&o).contains("`zeff init` takes at most one name"),
        "{}",
        err(&o)
    );
    // Nothing was made anywhere.
    for folder in [&inner, dir.path(), &home, &above, &odd] {
        assert!(!folder.join("zeff.toml").exists(), "{}", folder.display());
        assert!(!folder.join("scripts").exists(), "{}", folder.display());
    }
}

#[test]
fn the_console_holds_the_project_and_a_lock_left_behind_is_cleared_or_reported() {
    use std::process::Stdio;
    let (dir, project) = demo();
    let home = dir.path().join("zeff-home");
    let lock = project.join(".zeff").join("open.lock");
    let read_lock = || std::fs::read_to_string(&lock).unwrap_or_default();
    // A first console, open until its input ends.
    let mut first = Command::new(env!("CARGO_BIN_EXE_zeff"))
        .args(["repl", "-q"])
        .current_dir(&project)
        .env("ZEFF_HOME", &home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("zeff starts");
    let mut waited = 0;
    while !read_lock().contains("program = \"zeff repl\"") && waited < 400 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        waited += 1;
    }
    let held = read_lock();
    assert!(
        held.contains(&format!("process = {}\n", first.id())),
        "{held}"
    );
    let since = held
        .lines()
        .find_map(|line| line.strip_prefix("since = "))
        .expect("the lock says when")
        .trim_matches('"')
        .to_string();
    let machine = held
        .lines()
        .find(|line| line.starts_with("machine = "))
        .expect("the lock names the machine")
        .to_string();
    // A second console is refused, and so is clearing a lock in use.
    let o = zeff_with(&project, &home, ":quit\n", &["repl"]);
    assert_eq!(code(&o), 1);
    assert_eq!(
        err(&o),
        format!(
            "error[Z0722]: the project `demo` is already open in another window: zeff repl, process {}, since {since}\n  = help: close it there first. A project is open in one window at a time, so that two never write its files at once\n",
            first.id()
        )
    );
    let o = zeff(&project, &["unlock"]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o).contains("= help: a lock in use is not cleared. Close the project there first"),
        "{}",
        err(&o)
    );
    // Running and checking open nothing, and are not refused.
    assert_eq!(code(&zeff(&project, &["run"])), 0);
    assert_eq!(code(&zeff(&project, &["check"])), 0);
    // The first console leaves, and gives the lock up.
    drop(first.stdin.take());
    let left = first.wait_with_output().expect("the console ends");
    assert_eq!(left.status.code(), Some(0), "{}", err(&left));
    assert_eq!(read_lock(), "");

    // A lock of this machine whose program ended without closing the project: cleared.
    std::fs::write(
        &lock,
        format!(
            "{machine}\nprogram = \"zeff repl\"\nprocess = 4121\nsince = \"2026-12-15 08:00\"\n"
        ),
    )
    .unwrap();
    let o = zeff_with(&project, &home, ":quit\n", &["repl"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(
        err(&o).starts_with(
            "note: zeff repl, process 4121, since 2026-12-15 08:00 left the project open and has ended. Its lock is cleared\n"
        ),
        "{}",
        err(&o)
    );
    assert_eq!(read_lock(), "");

    // A lock that a sync brought from another machine: reported, and cleared on request.
    std::fs::write(
        &lock,
        "machine = \"office-imac\"\nprogram = \"Zemp Lite\"\nprocess = 977\nsince = \"2026-12-14 09:15\"\n",
    )
    .unwrap();
    let o = zeff_with(&project, &home, ":quit\n", &["repl"]);
    assert_eq!(code(&o), 1);
    insta::assert_snapshot!("lock_from_another_machine", err(&o));
    let o = zeff(&project, &["unlock"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    insta::assert_snapshot!("unlock_a_lock_from_another_machine", out(&o));
    let o = zeff(&project, &["unlock"]);
    assert_eq!(
        (code(&o), out(&o).as_str()),
        (0, "the project `demo` was not locked\n")
    );
    let o = zeff_with(&project, &home, ":quit\n", &["repl"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    // Outside a project there is nothing to unlock.
    let o = zeff(dir.path(), &["unlock"]);
    assert!(err(&o).starts_with("error[Z0709]"), "{}", err(&o));
}

#[test]
fn zeff_check_names_a_project_inside_and_the_copies_a_sync_left() {
    let (_dir, project) = demo();
    std::fs::write(project.join("data/wages.csv"), WAGES).unwrap();
    let copy = project.join("data/wages (conflicted copy 2026-12-15).csv");
    std::fs::write(&copy, WAGES).unwrap();
    let script_copy = project.join("scripts/main.sync-conflict-20261215-140203-ABCDEFG.zeff");
    std::fs::write(&script_copy, "print(1)\n").unwrap();
    let old = project.join("data/old");
    std::fs::create_dir_all(&old).unwrap();
    std::fs::copy(project.join("zeff.toml"), old.join("zeff.toml")).unwrap();
    // A file inside the inner project is no business of this one.
    std::fs::write(old.join("notes (conflicted copy).txt"), "x").unwrap();
    let o = zeff(&project, &["check"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    insta::assert_snapshot!("check_the_project_folder", err(&o));
    // They are warnings, which `--deny-warnings` makes errors.
    let o = zeff(&project, &["check", "--deny-warnings"]);
    assert_eq!(code(&o), 3, "{}", err(&o));
    // A run says nothing of them.
    let o = zeff(&project, &["run"]);
    assert_eq!((code(&o), err(&o).as_str()), (0, ""));
    // Once the copies are gone and the inner project is moved out, nothing is said.
    std::fs::remove_file(&copy).unwrap();
    std::fs::remove_file(&script_copy).unwrap();
    std::fs::remove_dir_all(&old).unwrap();
    let o = zeff(&project, &["check"]);
    assert_eq!(err(&o), "checked scripts/main.zeff: no problems\n");
}

// ----- zeff export replication -----

/// The entries of a zip archive, each with its bytes, in the archive's order.
fn zip_entries(path: &Path) -> Vec<(String, Vec<u8>)> {
    use std::io::Read;
    let bytes = std::fs::read(path).expect("the archive is there");
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("an archive");
    let names: Vec<String> = archive
        .file_names_raw()
        .map(|name| String::from_utf8(name.to_vec()).expect("a name in UTF-8"))
        .collect();
    names
        .into_iter()
        .map(|name| {
            let mut file = archive
                .by_name_with_options(&name, Default::default())
                .expect("the entry opens");
            let mut data = Vec::new();
            file.read_to_end(&mut data).expect("the entry reads");
            (name, data)
        })
        .collect()
}

/// What `zeff export replication` prints, with the size of the package, which the times in
/// its records move, and the names of the runs left out.
fn export_said(text: &str, runs: &[String]) -> String {
    let mut said = String::new();
    for line in text.split_inclusive('\n') {
        match line.split_once(" files, ") {
            Some((before, _)) if line.starts_with("wrote ") => {
                said.push_str(&format!("{before} files, <size>\n"));
            }
            _ => said.push_str(line),
        }
    }
    // Two runs that began within one second are `<name>` and `<name>-2`: the longer name
    // is taken first.
    let mut numbered: Vec<(usize, &String)> = runs.iter().enumerate().collect();
    numbered.sort_by_key(|(_, run)| std::cmp::Reverse(run.len()));
    for (at, run) in numbered {
        said = said.replace(run.as_str(), &format!("<run {}>", at + 1));
    }
    said
}

#[test]
fn zeff_export_replication_writes_the_package_of_the_project() {
    let (_dir, project) = demo();
    let write = |name: &str, text: &str| std::fs::write(project.join(name), text).unwrap();
    // A package is made from the records, and before a run there is none.
    let o = zeff(&project, &["export", "replication"]);
    assert_eq!(code(&o), 1);
    assert_eq!(
        err(&o),
        "error: no script of the project has a recorded whole run, and a package is made from the records. Run each script with `zeff run`, then export\n"
    );
    assert!(!project.join("replication.zip").exists());
    std::fs::create_dir_all(project.join("data")).unwrap();
    write("data/wages.csv", WAGES);
    write(
        "scripts/clean.zeff",
        "let w = import(\"data/wages.csv\")\nw.where(!is_missing(hours)).save(\"output/clean.csv\")\n",
    );
    write(
        "scripts/report.zeff",
        "let c = import(\"output/clean.csv\")\nprint(c.mean(wage))\n",
    );
    let mut runs: Vec<String> = Vec::new();
    for script in ["scripts/clean.zeff", "scripts/report.zeff"] {
        let o = zeff(&project, &["run", script]);
        assert_eq!(code(&o), 0, "{}", err(&o));
        runs.push(
            recorded(&o)
                .expect("the run names its record")
                .trim_start_matches(".zeff/runs/")
                .to_string(),
        );
    }
    let o = zeff(&project, &["export", "replication"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    insta::assert_snapshot!(
        "export_replication",
        format!("{}---\n{}", export_said(&out(&o), &runs), err(&o))
    );
    let entries = zip_entries(&project.join("replication.zip"));
    assert_eq!(entries[0].0, "REPLICATION.md");
    let mut names: Vec<String> = entries
        .iter()
        .map(|(name, _)| export_said(name, &runs))
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            ".zeff/data.json",
            ".zeff/runs/<run 1>/run.json",
            ".zeff/runs/<run 2>/run.json",
            "REPLICATION.md",
            "data/wages.csv",
            "scripts/clean.zeff",
            "scripts/main.zeff",
            "scripts/report.zeff",
            "zeff.toml",
        ]
    );
    let page = String::from_utf8(entries[0].1.clone()).unwrap();
    assert!(
        page.contains(&format!("## Engine\n\nZeff {VERSION}, edition `preview`.")),
        "{page}"
    );
    assert!(
        page.contains("    zeff run scripts/clean.zeff\n    zeff run scripts/report.zeff\n"),
        "{page}"
    );
    // The same project gives the same bytes, and `--quiet` hides the notes.
    let first = std::fs::read(project.join("replication.zip")).unwrap();
    let o = zeff(&project, &["export", "replication", "--quiet"]);
    assert_eq!((code(&o), err(&o).as_str()), (0, ""));
    assert_eq!(
        std::fs::read(project.join("replication.zip")).unwrap(),
        first
    );
    // `--out` names another file, from the folder the command is given in.
    let o = zeff(
        &project.join("scripts"),
        &["export", "replication", "-q", "--out", "../mine.zip"],
    );
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(
        out(&o).starts_with("wrote ../mine.zip: 9 files, "),
        "{}",
        out(&o)
    );
    assert_eq!(std::fs::read(project.join("mine.zip")).unwrap(), first);
    let o = zeff(
        &project,
        &["export", "replication", "--out", "nowhere/p.zip"],
    );
    assert_eq!(code(&o), 1);
    assert_eq!(
        err(&o),
        "error: the folder of `nowhere/p.zip` is not there: make it first, or name a file in a folder that is\n"
    );
    let o = zeff(&project, &["export", "replication", "--out", "data"]);
    assert_eq!(code(&o), 1);
    assert_eq!(
        err(&o),
        "error: `data` is a folder: name the file to write, as in `--out data/replication.zip`\n"
    );
    // A package among the outputs is one no script wrote, and that is said.
    let o = zeff(
        &project,
        &[
            "export",
            "replication",
            "--data",
            "copy",
            "--out",
            "output/p.zip",
        ],
    );
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(
        err(&o).ends_with(
            "note: `output/` is where the scripts write, and no script wrote the package: `zeff check` will name it there (W0709), and `zeff run --clean-output` removes it\n"
        ),
        "{}",
        err(&o)
    );
    assert_eq!(std::fs::read(project.join("output/p.zip")).unwrap(), first);
    // A script that has changed since its run is named, and nothing is written.
    std::fs::remove_file(project.join("replication.zip")).unwrap();
    write(
        "scripts/report.zeff",
        "let c = import(\"output/clean.csv\")\nprint(c.mean(hours))\n",
    );
    let o = zeff(&project, &["export", "replication"]);
    assert_eq!(code(&o), 1);
    assert_eq!(
        export_said(&err(&o), &runs),
        "error: `scripts/report.zeff` has changed since its latest whole run, `<run 2>`. Run it again, then export\n"
    );
    assert!(!project.join("replication.zip").exists());
    // The words of the command line.
    for (words, said) in [
        (
            &["export"][..],
            "`zeff export` takes `replication` and nothing after it, as in `zeff export replication`",
        ),
        (
            &["export", "replication", "now"],
            "`zeff export` takes `replication` and nothing after it, as in `zeff export replication`",
        ),
        (
            &["export", "replication", "--data", "both"],
            "`--data both` is not a choice: write `--data checksums`, which leaves the files of data roots out, or `--data copy`",
        ),
        (
            &["export", "replication", "--data", "copy", "--data", "copy"],
            "`zeff export replication` takes `--data` once",
        ),
        (
            &["run", "--out", "p.zip"],
            "`--out` applies to `zeff export replication` and `zeff cite`",
        ),
        (
            &["check", "--data", "copy"],
            "`--data` applies to `zeff export replication` and `zeff verify`",
        ),
    ] {
        let o = zeff(&project, words);
        assert_eq!(code(&o), 1, "{words:?}");
        assert_eq!(
            err(&o),
            format!("error: {said}\n\nrun `zeff help` to see the commands\n"),
            "{words:?}"
        );
    }
}

/// The sample projects: every folder of `samples/`, by name.
fn sample_names() -> Vec<String> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples");
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap())
        .filter(|entry| entry.file_type().unwrap().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn a_replication_package_of_every_sample_is_built_and_verified() {
    let names = sample_names();
    assert!(names.len() >= 12, "{names:?}");
    for name in names {
        let stored = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../samples/{name}"));
        let dir = tempfile::tempdir().unwrap();
        let sample = dir.path().join(&name);
        copy_project(&stored, &sample);
        let o = zeff(&sample, &["run"]);
        assert_eq!(code(&o), 0, "{name}: {}", err(&o));
        let record = record_of(&sample, &o);
        let run = recorded(&o).unwrap();
        let o = zeff(&sample, &["export", "replication"]);
        assert_eq!(code(&o), 0, "{name}: {}", err(&o));
        assert_eq!(err(&o), "", "{name}");
        let entries = zip_entries(&sample.join("replication.zip"));
        let names: Vec<&str> = entries.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names[0], "REPLICATION.md", "{name}");
        // The project file, the script, its record, every function and every file of data the
        // run read are in the package, each as it is in the project. A file a script wrote,
        // which the replication sample saves and reads back, is an output, made again when
        // the package is verified, and is not packed.
        let data: Vec<String> = record
            .read
            .iter()
            .filter(|file| file.written_by.is_none())
            .map(|file| file.path.clone())
            .collect();
        let mut expected = vec![
            "zeff.toml".to_string(),
            "scripts/main.zeff".to_string(),
            format!("{run}/run.json"),
        ];
        expected.extend(data.iter().cloned());
        if let Ok(functions) = std::fs::read_dir(sample.join("functions")) {
            expected.extend(functions.map(|entry| {
                format!("functions/{}", entry.unwrap().file_name().to_string_lossy())
            }));
        }
        for path in &expected {
            let carried = entries
                .iter()
                .find(|(name, _)| name == path)
                .unwrap_or_else(|| panic!("{name}: `{path}` is not in the package: {names:?}"));
            assert_eq!(
                carried.1,
                std::fs::read(sample.join(path)).unwrap(),
                "{name}: {path}"
            );
        }
        // Nothing else is: no output, no cache, and not the stored results of the sample.
        let extra = usize::from(!data.is_empty());
        assert_eq!(names.len(), expected.len() + 1 + extra, "{name}: {names:?}");
        if name == "replication" {
            assert!(
                record.read.iter().any(|file| file.path == "output/analysis.parquet"
                    && file.written_by.is_some()),
                "{name}: the saved file is not read back"
            );
        }
        let page = String::from_utf8(entries[0].1.clone()).unwrap();
        assert!(
            page.contains(&format!("## Engine\n\nZeff {VERSION}, edition `preview`."))
                && page.contains("\n    zeff run scripts/main.zeff\n")
                && page.contains(&format!(
                    "(run `{}`)",
                    run.trim_start_matches(".zeff/runs/")
                )),
            "{name}:\n{page}"
        );
        // The same project gives the same bytes.
        let first = std::fs::read(sample.join("replication.zip")).unwrap();
        let o = zeff(&sample, &["export", "replication"]);
        assert_eq!(code(&o), 0, "{name}: {}", err(&o));
        assert_eq!(
            std::fs::read(sample.join("replication.zip")).unwrap(),
            first,
            "{name}"
        );
        // The round trip (step 34): the package is run again from nothing in a folder of
        // its own and gives what the record of the run says, and the project is as it was.
        let before = files_under(&sample);
        let o = zeff(&sample, &["verify", "replication.zip"]);
        assert_eq!(code(&o), 0, "{name}: {}{}", out(&o), err(&o));
        assert_eq!(err(&o), "", "{name}");
        assert!(
            out(&o).starts_with(&format!(
                "identical\n  package  replication.zip, pinned to Zeff {VERSION}\n  same     scripts/main.zeff: "
            )),
            "{name}: {}",
            out(&o)
        );
        assert_eq!(out(&o).lines().count(), 3, "{name}: {}", out(&o));
        assert_eq!(files_under(&sample), before, "{name}");
    }
}

#[test]
fn a_run_records_the_most_memory_the_program_held() {
    let (_dir, project) = demo();
    let write = |name: &str, text: &str| std::fs::write(project.join(name), text).unwrap();
    write("scripts/small.zeff", "print(1)\n");
    write(
        "scripts/large.zeff",
        "seed(7)\nlet big = frame(x = dist.normal(mean: 0, sd: 1).draw(3000000))\nprint(big.n_rows())\n",
    );
    let o = zeff(&project, &["run", "scripts/small.zeff"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let small = record_of(&project, &o)
        .peak_memory()
        .expect("the program counts its memory");
    let o = zeff(&project, &["run", "scripts/large.zeff"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let large = record_of(&project, &o)
        .peak_memory()
        .expect("the program counts its memory");
    // The program holds its own tables before a script asks for anything, and three million
    // decimals are 24 MB more: the bound leaves room for what differs between two starts.
    assert!(small > 1_000_000 && small < 200_000_000, "{small}");
    assert!(large > small + 20_000_000, "{small} {large}");
    // A shown run says it, and so does the first page of the package.
    let o = zeff(&project, &["runs", "show"]);
    let shown = out(&o);
    let line = shown
        .lines()
        .find(|line| line.trim_start().starts_with("memory "))
        .unwrap_or_else(|| panic!("no line of memory:\n{shown}"));
    assert!(line.ends_with(" MB at most"), "{line}");
    let o = zeff(&project, &["export", "replication", "-q"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let entries = zip_entries(&project.join("replication.zip"));
    let page = String::from_utf8(entries[0].1.clone()).unwrap();
    let said = page
        .lines()
        .find(|line| line.starts_with("The most memory the program used in one run was "))
        .unwrap_or_else(|| panic!("no sentence of memory:\n{page}"));
    assert!(said.ends_with(" MB, for `scripts/large.zeff`."), "{said}");
}

/// Open decisions #229, point 5, and #427 (release 0.11.0, step 33b): a package that leaves
/// data out names the words of its records that can quote that data (W0711), leaves them out
/// on request, and is refused under `--deny-warnings`.
#[test]
fn zeff_export_replication_names_the_words_that_can_quote_data_left_out() {
    let (dir, project) = demo();
    let write = |name: &str, text: &str| std::fs::write(project.join(name), text).unwrap();
    let manifest = std::fs::read_to_string(project.join("zeff.toml")).unwrap();
    write(
        "zeff.toml",
        &format!("{manifest}\n[data]\nlfs = {{ path = \"../shared\" }}\n"),
    );
    std::fs::create_dir_all(dir.path().join("shared")).unwrap();
    std::fs::write(
        dir.path().join("shared/staff.csv"),
        "id,wage,grade\n1,12.5,A\n2,oops,B\n3,20,B\n4,9,A\n",
    )
    .unwrap();
    std::fs::remove_file(project.join("scripts/main.zeff")).unwrap();
    write(
        "scripts/pay.zeff",
        "let staff = import(\"lfs:staff.csv\")\nlet paid = staff.add(w = to(wage, Float))\nprint(paid.mean(w))\n",
    );
    let o = zeff(&project, &["run", "scripts/pay.zeff"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let run = recorded(&o)
        .expect("the run names its record")
        .trim_start_matches(".zeff/runs/")
        .to_string();
    let own = std::fs::read(project.join(format!(".zeff/runs/{run}/run.json"))).unwrap();
    // The words are named, with `--quiet` too, and the package is written with them.
    let o = zeff(&project, &["export", "replication", "--quiet"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    insta::assert_snapshot!(
        "export_replication_quoted",
        format!(
            "{}---\n{}",
            export_said(&out(&o), std::slice::from_ref(&run)),
            err(&o)
        )
    );
    let record_in = |file: &str| -> Vec<u8> {
        zip_entries(&project.join(file))
            .into_iter()
            .find(|(name, _)| name.ends_with("/run.json"))
            .expect("a record in the package")
            .1
    };
    assert_eq!(record_in("replication.zip"), own);
    // `--messages codes` leaves them out and says nothing, and the project's record stays.
    let o = zeff(
        &project,
        &[
            "export",
            "replication",
            "--messages",
            "codes",
            "--out",
            "bare.zip",
        ],
    );
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(err(&o), "");
    let bare = String::from_utf8(record_in("bare.zip")).unwrap();
    assert!(!bare.contains("became NA"), "{bare}");
    assert_eq!(
        bare.matches("\"message\": \"left out of the package\"")
            .count(),
        3
    );
    assert_eq!(
        std::fs::read(project.join(format!(".zeff/runs/{run}/run.json"))).unwrap(),
        own
    );
    let page = String::from_utf8(zip_entries(&project.join("bare.zip"))[0].1.clone()).unwrap();
    assert!(
        page.contains(
            "The records in this package leave out the words of 3 messages (`--messages codes`)"
        ),
        "{page}"
    );
    // `--deny-warnings` refuses the package for the words, and none is written.
    let o = zeff(
        &project,
        &[
            "export",
            "replication",
            "--deny-warnings",
            "--out",
            "refused.zip",
        ],
    );
    assert_eq!(code(&o), 3, "{}", err(&o));
    assert_eq!(out(&o), "");
    assert!(
        err(&o).starts_with("error[W0711]: the package carries a message of `scripts/pay.zeff`"),
        "{}",
        err(&o)
    );
    assert!(
        err(&o).ends_with("  = help: `--deny-warnings` makes every warning an error, and the package was not written\n"),
        "{}",
        err(&o)
    );
    assert!(!project.join("refused.zip").exists());
    // With the words left out there is nothing to refuse, and nothing with the data inside.
    for words in [
        &[
            "export",
            "replication",
            "--deny-warnings",
            "--messages",
            "codes",
        ][..],
        &["export", "replication", "--deny-warnings", "--data", "copy"],
    ] {
        let o = zeff(&project, words);
        assert_eq!(code(&o), 0, "{words:?}: {}", err(&o));
        assert_eq!(err(&o), "", "{words:?}");
    }
    // The page of the code.
    let o = zeff(&project, &["explain", "W0711"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(
        out(&o).starts_with("W0711: a package carries words of a run on data it leaves out"),
        "{}",
        out(&o)
    );
    // The words of the command line.
    for (words, said) in [
        (
            &["export", "replication", "--messages", "none"][..],
            "`--messages none` is not a choice: write `--messages codes`, which leaves the words of the messages out, or `--messages full`",
        ),
        (
            &[
                "export",
                "replication",
                "--messages",
                "full",
                "--messages",
                "codes",
            ],
            "`zeff export replication` takes `--messages` once",
        ),
        (
            &["run", "--messages", "codes"],
            "`--messages` applies to `zeff export replication`",
        ),
    ] {
        let o = zeff(&project, words);
        assert_eq!(code(&o), 1, "{words:?}");
        assert_eq!(
            err(&o),
            format!("error: {said}\n\nrun `zeff help` to see the commands\n"),
            "{words:?}"
        );
    }
}

// ----- zeff verify -----

/// Every file under `folder`, by its path from it with `/` between the parts, with its bytes.
fn files_under(folder: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(folder: &Path, name: &str, found: &mut Vec<(String, Vec<u8>)>) {
        let mut entries: Vec<_> = std::fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap())
            .collect();
        entries.sort_by_key(std::fs::DirEntry::file_name);
        for entry in entries {
            let named = format!("{name}{}", entry.file_name().to_string_lossy());
            if entry.path().is_dir() {
                walk(&entry.path(), &format!("{named}/"), found);
            } else {
                found.push((named, std::fs::read(entry.path()).unwrap()));
            }
        }
    }
    let mut found = Vec::new();
    walk(folder, "", &mut found);
    found
}

/// `zeff verify` with the temporary folder of the system set to `temp`.
fn zeff_verify(cwd: &Path, temp: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_zeff"))
        .arg("verify")
        .args(args)
        .current_dir(cwd)
        .env("TMPDIR", temp)
        .env("TMP", temp)
        .env("TEMP", temp)
        .output()
        .expect("zeff runs")
}

#[test]
fn zeff_verify_runs_a_package_again_and_says_what_differs() {
    let (dir, project) = demo();
    let write = |name: &str, text: &str| std::fs::write(project.join(name), text).unwrap();
    let manifest = std::fs::read_to_string(project.join("zeff.toml")).unwrap();
    write(
        "zeff.toml",
        &format!("{manifest}\n[data]\nlfs = {{ path = \"../shared\" }}\n"),
    );
    std::fs::create_dir_all(dir.path().join("shared")).unwrap();
    std::fs::write(
        dir.path().join("shared/staff.csv"),
        "id,wage,grade\n1,12.5,A\n2,oops,B\n3,20,B\n4,9,A\n",
    )
    .unwrap();
    write("data/wages.csv", WAGES);
    std::fs::remove_file(project.join("scripts/main.zeff")).unwrap();
    write(
        "scripts/pay.zeff",
        "let staff = import(\"lfs:staff.csv\")\nlet paid = staff.add(w = to(wage, Float))\npaid.save(\"output/paid.csv\")\n",
    );
    write(
        "scripts/tables.zeff",
        "let paid = import(\"output/paid.csv\")\nprint(paid.mean(w))\nprint(today())\n",
    );
    write(
        "scripts/wages.zeff",
        "let w = import(\"data/wages.csv\")\nprint(w.mean(wage))\n",
    );
    let mut runs = Vec::new();
    for script in [
        "scripts/pay.zeff",
        "scripts/tables.zeff",
        "scripts/wages.zeff",
    ] {
        let o = zeff(&project, &["run", script]);
        assert_eq!(code(&o), 0, "{}", err(&o));
        runs.push(
            recorded(&o)
                .expect("the run names its record")
                .trim_start_matches(".zeff/runs/")
                .to_string(),
        );
    }
    let o = zeff(&project, &["export", "replication", "--quiet"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let masked = |text: &str| -> String {
        let mut said = text.replace(VERSION, "<version>");
        // Runs of one second are named alike, the later with a number after the name, so
        // the longest name is taken first.
        let mut order: Vec<usize> = (0..runs.len()).collect();
        order.sort_by_key(|at| std::cmp::Reverse(runs[*at].len()));
        for at in order {
            said = said.replace(runs[at].as_str(), &format!("<run {}>", at + 1));
        }
        said
    };
    let temp = tempfile::tempdir().unwrap();
    let before = files_under(&project);
    // The files of the data root are not in the package: the script that reads them is not
    // run, nor the one that reads what it writes, and the third is verified.
    let o = zeff_verify(&project, temp.path(), &["replication.zip"]);
    assert_eq!(code(&o), 6, "{}{}", out(&o), err(&o));
    assert_eq!(err(&o), "");
    insta::assert_snapshot!("verify_partly", masked(&out(&o)));
    // With the folder of the root named, all of it is run again, the script that writes a
    // file before the one that reads it, and all of it is identical.
    let o = zeff_verify(
        &project,
        temp.path(),
        &["replication.zip", "--data", "lfs=../shared"],
    );
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert_eq!(err(&o), "");
    insta::assert_snapshot!("verify_identical", masked(&out(&o)));
    // `--quiet` gives the verdict alone, and `--format json` the same as data.
    let o = zeff_verify(
        &project,
        temp.path(),
        &["replication.zip", "--data", "lfs=../shared", "-q"],
    );
    assert_eq!((code(&o), out(&o).as_str()), (0, "identical\n"));
    let o = zeff_verify(
        &project,
        temp.path(),
        &["replication.zip", "--format", "json"],
    );
    assert_eq!(code(&o), 6, "{}", err(&o));
    let data: serde_json::Value = serde_json::from_str(&out(&o)).expect("JSON");
    assert_eq!(data["verdict"], "partly verified, data not available");
    assert_eq!(data["exit_code"], 6);
    assert_eq!(data["scripts"][0]["script"], "scripts/pay.zeff");
    assert_eq!(data["scripts"][0]["ran"], false);
    assert_eq!(data["scripts"][2]["ran"], true);
    // A package unpacked into a folder is verified there, and a script changed in it is
    // said to differ, with the sentence of each difference.
    let unpacked = dir.path().join("unpacked");
    for (name, bytes) in zip_entries(&project.join("replication.zip")) {
        let to = unpacked.join(&name);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::write(to, bytes).unwrap();
    }
    let o = zeff_verify(
        dir.path(),
        temp.path(),
        &["unpacked", "--data", "lfs=shared"],
    );
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    std::fs::write(
        unpacked.join("scripts/wages.zeff"),
        "let w = import(\"data/wages.csv\")\nprint(w.mean(hours))\n",
    )
    .unwrap();
    let was = files_under(&unpacked);
    let o = zeff_verify(
        dir.path(),
        temp.path(),
        &["unpacked", "--data", "lfs=shared"],
    );
    assert_eq!(code(&o), 1, "{}{}", out(&o), err(&o));
    let said = out(&o);
    assert!(said.starts_with("differs\n"), "{said}");
    assert!(
        said.contains("  differs  scripts/wages.zeff: the author's run ")
            && said.contains("\n    The script's text changed: blake3:")
            && said.contains("\n    What the statement at line 2 printed differs: blake3:")
            && said.contains("\n  same     scripts/tables.zeff: "),
        "{said}"
    );
    assert_eq!(files_under(&unpacked), was);
    // Nothing was written in the project, and the temporary folder is left empty.
    assert_eq!(files_under(&project), before);
    assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 0);
    // What cannot be verified at all, each with what to write.
    for (args, said) in [
        (
            vec!["replication.zip", "--data", "lfs"],
            "error: `--data lfs` does not name a data root and its folder: for `zeff verify` write `--data <root>=<folder>`\n\nrun `zeff help` to see the commands\n".to_string(),
        ),
        (
            vec!["replication.zip", "--data", "lfs=nowhere"],
            "error: `--data lfs=nowhere` names `nowhere` for the data root `lfs`, and it is not a folder\n".to_string(),
        ),
        (
            vec!["replication.zip", "--data", "census=../shared"],
            "error: `--data census=...` names a data root the package does not have. Its project file names `lfs`\n".to_string(),
        ),
        (
            vec!["zeff.toml"],
            "error: `zeff.toml` is not a replication package: it cannot be read as a zip archive\n".to_string(),
        ),
        (
            vec!["other.zip"],
            "error: `other.zip` is not there: name a replication package, as `zeff export replication` writes one, or the folder one was unpacked into\n".to_string(),
        ),
        (
            vec!["replication.zip", "--engine", "0.1.0"],
            format!("error: `--engine 0.1.0` names another engine than this one, which is Zeff {VERSION} and runs a package again on itself alone, as `--engine {VERSION}` asks\n"),
        ),
        (
            vec![],
            "error: `zeff verify` takes one replication package, as in `zeff verify replication.zip`, or the folder one was unpacked into\n\nrun `zeff help` to see the commands\n".to_string(),
        ),
    ] {
        let o = zeff_verify(&project, temp.path(), &args);
        assert_eq!((code(&o), out(&o).as_str()), (1, ""), "{args:?}");
        assert_eq!(err(&o), said, "{args:?}");
    }
    assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 0);
    // `--engine` with this engine's version runs the package whatever it pins.
    let o = zeff_verify(
        &project,
        temp.path(),
        &[
            "replication.zip",
            "--engine",
            VERSION,
            "--data",
            "lfs=../shared",
            "-q",
        ],
    );
    assert_eq!(
        (code(&o), out(&o).as_str()),
        (0, "identical\n"),
        "{}",
        err(&o)
    );
    // The options of verify belong to it.
    let o = zeff(&project, &["check", "--engine", VERSION]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o).contains("`--engine` applies to `zeff verify`"),
        "{}",
        err(&o)
    );
    let o = zeff(&project, &["check", "--data", "lfs=../shared"]);
    assert!(
        err(&o).contains("`--data` applies to `zeff export replication` and `zeff verify`"),
        "{}",
        err(&o)
    );
}

// ----- zeff cite -----

#[test]
fn zeff_cite_gives_the_references_of_the_projects_runs() {
    let (_dir, project) = demo();
    let write = |name: &str, text: &str| std::fs::write(project.join(name), text).unwrap();
    // No run yet.
    let o = zeff(&project, &["cite"]);
    assert_eq!((code(&o), out(&o).as_str()), (1, ""));
    assert_eq!(
        err(&o),
        "error: no script of the project has a recorded run, and a bibliography is read from the runs. Run each script with `zeff run`, then cite\n"
    );
    write(
        "scripts/main.zeff",
        "let w = dataset(wages)\nprint(w.reg(log(wage) ~ educ + exper, se: robust))\n",
    );
    write("scripts/other.zeff", "print(dataset(sleep).n_rows())\n");
    let o = zeff(&project, &["run", "scripts/main.zeff"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let run = recorded(&o)
        .expect("the run names its record")
        .trim_start_matches(".zeff/runs/")
        .to_string();
    let o = zeff(&project, &["cite"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    insta::assert_snapshot!(
        "cite",
        format!("{}---\n{}", out(&o), err(&o))
            .replace(VERSION, "<version>")
            .replace(&run, "<run>")
    );
    // The two files, by `--format` on standard output and by the file's name.
    for (form, file) in [("bibtex", "refs.bib"), ("ris", "refs.RIS")] {
        let printed = zeff(&project, &["cite", "scripts/main.zeff", "--format", form]);
        assert_eq!((code(&printed), err(&printed).as_str()), (0, ""));
        let o = zeff(&project, &["cite", "./scripts/main.zeff", "--out", file]);
        assert_eq!((code(&o), err(&o).as_str()), (0, ""));
        assert!(
            out(&o).starts_with(&format!("wrote {file}: ")),
            "{}",
            out(&o)
        );
        let written = std::fs::read_to_string(project.join(file)).unwrap();
        assert_eq!(written, out(&printed), "{form}");
        assert!(written.contains("mackinnon1985"), "{written}");
    }
    for (args, said) in [
        (
            &["cite", "--format", "json"][..],
            "`--format json` applies to ",
        ),
        (
            &["cite", "--format", "word"],
            "`--format word` is not a format",
        ),
        (
            &["cite", "--out", "refs.bib", "--format", "ris"],
            "`--format ris` and the name of the file `refs.bib` ask for two forms: leave one out",
        ),
        (
            &["runs", "list", "--format", "bibtex"],
            "`--format bibtex` applies to `zeff cite`",
        ),
        (
            &["cite", "a.zeff", "b.zeff"],
            "`zeff cite` takes at most one script",
        ),
        (&["cite", "--out", "scripts"], "`scripts` is a folder"),
        (
            &["cite", "scripts/other.zeff"],
            "`scripts/other.zeff` has no recorded run",
        ),
    ] {
        let o = zeff(&project, args);
        assert_eq!(code(&o), 1, "{args:?}");
        assert!(err(&o).contains(said), "{args:?}: {}", err(&o));
    }
}

const ORDER_CLEAN: &str = "scripts/z_clean.zeff";
const ORDER_FIT: &str = "scripts/m_fit.zeff";
const ORDER_REPORT: &str = "scripts/a_report.zeff";
const ORDER_CLEAN_TEXT: &str = "let raw = import(\"data/wages.csv\")\nprint(\"clean\")\nraw.where(!is_missing(hours)).save(\"clean.csv\")\n";
const ORDER_FIT_TEXT: &str = "let d = import(\"output/clean.csv\")\nprint(\"fit\")\nd.aggregate(mean_wage = mean(wage)).save(\"means.csv\")\n";
const ORDER_REPORT_TEXT: &str =
    "let m = import(\"output/means.csv\")\nprint(\"report\", m.n_rows())\n";

/// A project of three scripts, each reading what the one before it writes, whose `zeff.toml`
/// lists them in their order (open decision #395). By their names the last would be first.
/// The project has no `scripts/main.zeff`.
fn three_scripts() -> (tempfile::TempDir, std::path::PathBuf) {
    let (dir, project) = demo();
    std::fs::write(project.join("data/wages.csv"), WAGES).unwrap();
    std::fs::remove_file(project.join("scripts/main.zeff")).unwrap();
    std::fs::write(project.join(ORDER_CLEAN), ORDER_CLEAN_TEXT).unwrap();
    std::fs::write(project.join(ORDER_FIT), ORDER_FIT_TEXT).unwrap();
    std::fs::write(project.join(ORDER_REPORT), ORDER_REPORT_TEXT).unwrap();
    list_scripts(&project, &[ORDER_CLEAN, ORDER_FIT, ORDER_REPORT]);
    (dir, project)
}

/// `run` of `zeff.toml` set to `scripts`, in place of what it was.
fn list_scripts(project: &Path, scripts: &[&str]) {
    let file = project.join("zeff.toml");
    let written = std::fs::read_to_string(&file).unwrap();
    let mut lines: Vec<String> = written
        .lines()
        .filter(|line| !line.starts_with("run = "))
        .map(str::to_string)
        .collect();
    let at = lines
        .iter()
        .position(|line| line.starts_with("edition = "))
        .expect("the project file names its edition");
    let listed: Vec<String> = scripts.iter().map(|s| format!("\"{s}\"")).collect();
    lines.insert(at + 1, format!("run = [{}]", listed.join(", ")));
    std::fs::write(&file, lines.join("\n") + "\n").unwrap();
}

/// The lines of standard error that `zeff run` itself writes for a project that lists its
/// scripts: the line that names each script as it begins, and the line of a stop.
fn order_lines(o: &Output) -> Vec<String> {
    String::from_utf8_lossy(&o.stderr)
        .lines()
        .filter(|line| line.starts_with("script ") || line.starts_with("stopped "))
        .map(str::to_string)
        .collect()
}

/// The runs the project has recorded, each by its script, in the order they were made.
fn scripts_recorded(project: &Path) -> Vec<String> {
    let folder = project.join(".zeff/runs");
    let Ok(read) = std::fs::read_dir(&folder) else {
        return Vec::new();
    };
    let mut names: Vec<String> = read
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
        .iter()
        .filter_map(|name| std::fs::read_to_string(folder.join(name).join("run.json")).ok())
        .map(|text| {
            zeff_engine::run_record::Record::read(&text)
                .expect("the record reads")
                .script
        })
        .collect()
}

/// `zeff run` with no script named runs the scripts `zeff.toml` lists, in the order listed,
/// each a run of its own with its own record (open decision #395).
#[test]
fn zeff_run_runs_the_scripts_the_project_lists_in_their_order() {
    let (_dir, project) = three_scripts();
    let o = zeff(&project, &["run"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(out(&o), "clean\nfit\nreport 1\n");
    assert_eq!(
        order_lines(&o),
        [
            format!("script 1 of 3: {ORDER_CLEAN}"),
            format!("script 2 of 3: {ORDER_FIT}"),
            format!("script 3 of 3: {ORDER_REPORT}"),
        ]
    );
    // Each script is named before anything it says, and ends with the line of its record.
    let said = String::from_utf8_lossy(&o.stderr).into_owned();
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines[0], format!("script 1 of 3: {ORDER_CLEAN}"));
    let second = lines
        .iter()
        .position(|line| *line == format!("script 2 of 3: {ORDER_FIT}"))
        .unwrap();
    assert!(lines[second - 1].starts_with("run recorded: "), "{said}");
    assert!(
        lines[lines.len() - 1].starts_with("run recorded: "),
        "{said}"
    );
    assert_eq!(said.matches("run recorded: ").count(), 3, "{said}");
    assert_eq!(
        scripts_recorded(&project),
        [ORDER_CLEAN, ORDER_FIT, ORDER_REPORT]
    );
    // The bindings of one script are not the next one's: each is a program of its own.
    std::fs::write(project.join(ORDER_FIT), "print(raw.n_rows())\n").unwrap();
    let o = zeff(&project, &["run"]);
    assert_eq!(code(&o), 1);
    assert!(err(&o).contains("error[Z0101]"), "{}", err(&o));
    std::fs::write(project.join(ORDER_FIT), ORDER_FIT_TEXT).unwrap();
    // The options given apply to each script.
    let o = zeff(&project, &["run", "--quiet"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(!err(&o).contains("note: "), "{}", err(&o));
    assert_eq!(order_lines(&o).len(), 3);
    // A script that is named is run alone, as in any project, listed or not.
    let o = zeff(&project, &["run", ORDER_REPORT]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(out(&o), "report 1\n");
    assert_eq!(order_lines(&o), Vec::<String>::new());
    std::fs::write(project.join("scripts/main.zeff"), "print(\"main\")\n").unwrap();
    let o = zeff(&project, &["run", "scripts/main.zeff"]);
    assert_eq!(out(&o), "main\n");
    // And `scripts/main.zeff` is no part of `zeff run` alone unless it is listed.
    let o = zeff(&project, &["run"]);
    assert_eq!(out(&o), "clean\nfit\nreport 1\n");
    // The record of each run holds the order, and `zeff runs show` gives the script's place.
    let record = record_of(&project, &o);
    assert_eq!(record.script, ORDER_CLEAN);
    assert_eq!(record.order, [ORDER_CLEAN, ORDER_FIT, ORDER_REPORT]);
    let o = zeff(&project, &["runs", "show"]);
    assert!(
        out(&o).contains(&format!(
            "\n  order    3 of 3: {ORDER_CLEAN}, {ORDER_FIT}, {ORDER_REPORT}\n"
        )),
        "{}",
        out(&o)
    );
    // A list of one script runs that script.
    list_scripts(&project, &[ORDER_REPORT]);
    let o = zeff(&project, &["run"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(out(&o), "report 1\n");
    assert_eq!(order_lines(&o), [format!("script 1 of 1: {ORDER_REPORT}")]);
}

/// The first script that fails ends the command with its exit code, and the scripts after
/// it are not run.
#[test]
fn zeff_run_stops_at_the_first_listed_script_that_fails() {
    let (_dir, project) = three_scripts();
    std::fs::write(
        project.join(ORDER_FIT),
        "print(\"fit\")\nlet d = import(\"output/clean.csv\")\nd.mean(wge)\n",
    )
    .unwrap();
    let o = zeff(&project, &["run"]);
    assert_eq!(code(&o), 1);
    // The script is refused by its check, before its first statement.
    assert_eq!(out(&o), "clean\n");
    assert!(
        err(&o).contains("error[Z0101]: no variable `wge`"),
        "{}",
        err(&o)
    );
    assert_eq!(
        order_lines(&o),
        [
            format!("script 1 of 3: {ORDER_CLEAN}"),
            format!("script 2 of 3: {ORDER_FIT}"),
            format!("stopped at script 2 of 3, {ORDER_FIT}. Not run: {ORDER_REPORT}"),
        ]
    );
    // The line of the stop is the last, after the record of the run that failed.
    let said = String::from_utf8_lossy(&o.stderr).into_owned();
    let lines: Vec<&str> = said.lines().collect();
    assert!(
        lines[lines.len() - 1].starts_with("stopped at script 2 of 3"),
        "{said}"
    );
    assert!(
        lines[lines.len() - 2].starts_with("run recorded: "),
        "{said}"
    );
    assert_eq!(scripts_recorded(&project), [ORDER_CLEAN, ORDER_FIT]);
    assert!(!project.join("output/means.csv").exists());
    // The first that fails: both of the others are named as not run.
    std::fs::write(project.join(ORDER_CLEAN), "print(1 +)\n").unwrap();
    let o = zeff(&project, &["run"]);
    assert_eq!(code(&o), 1);
    assert_eq!(out(&o), "");
    assert_eq!(
        order_lines(&o),
        [
            format!("script 1 of 3: {ORDER_CLEAN}"),
            format!(
                "stopped at script 1 of 3, {ORDER_CLEAN}. Not run: {ORDER_FIT}, {ORDER_REPORT}"
            ),
        ]
    );
    // The last that fails leaves none to name.
    std::fs::write(project.join(ORDER_CLEAN), ORDER_CLEAN_TEXT).unwrap();
    std::fs::write(project.join(ORDER_FIT), ORDER_FIT_TEXT).unwrap();
    std::fs::write(project.join(ORDER_REPORT), "print(nothing_here)\n").unwrap();
    let o = zeff(&project, &["run"]);
    assert_eq!(code(&o), 1);
    assert_eq!(out(&o), "clean\nfit\n");
    assert_eq!(order_lines(&o).len(), 3, "{:?}", order_lines(&o));
    assert!(
        order_lines(&o)
            .iter()
            .all(|line| line.starts_with("script "))
    );
    // A warning refused ends the command too, with the exit code of a warning refused.
    std::fs::write(project.join(ORDER_REPORT), ORDER_REPORT_TEXT).unwrap();
    std::fs::write(
        project.join(ORDER_FIT),
        format!("let a = log(0)\n{ORDER_FIT_TEXT}"),
    )
    .unwrap();
    let o = zeff(&project, &["run", "--deny-warnings"]);
    assert_eq!(code(&o), 3, "{}", err(&o));
    assert_eq!(out(&o), "clean\n");
    assert_eq!(
        order_lines(&o).last().unwrap(),
        &format!("stopped at script 2 of 3, {ORDER_FIT}. Not run: {ORDER_REPORT}")
    );
    // Allowed, the warning stops nothing.
    let o = zeff(&project, &["run"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(out(&o), "clean\nfit\nreport 1\n");
}

/// A script the list names that is not in the project is said before any script runs, and
/// every such script at once.
#[test]
fn zeff_run_looks_for_every_listed_script_before_the_first_runs() {
    let (_dir, project) = three_scripts();
    std::fs::remove_file(project.join(ORDER_REPORT)).unwrap();
    let o = zeff(&project, &["run"]);
    assert_eq!(code(&o), 1);
    assert_eq!(out(&o), "");
    assert_eq!(
        err(&o),
        format!(
            "error[Z0714]: no script `{ORDER_REPORT}` in the project\n  = help: `run` in `zeff.toml` lists it. Put the script in `scripts/` under that name, or take it from the list\n"
        )
    );
    assert_eq!(scripts_recorded(&project), Vec::<String>::new());
    assert!(!project.join("output").join("clean.csv").exists());
    std::fs::remove_file(project.join(ORDER_CLEAN)).unwrap();
    let o = zeff(&project, &["run"]);
    assert_eq!(code(&o), 1);
    assert_eq!(err(&o).matches("error[Z0714]").count(), 2, "{}", err(&o));
    assert!(
        err(&o).contains(&format!("help: `run` in `zeff.toml` lists it. Put the script in `scripts/` under that name, or take it from the list\n\nerror[Z0714]: no script `{ORDER_REPORT}`")),
        "{}",
        err(&o)
    );
    // `zeff check` says the same, and checks the script that is there.
    let o = zeff(&project, &["check"]);
    assert_eq!(code(&o), 1);
    assert_eq!(err(&o).matches("error[Z0714]").count(), 2, "{}", err(&o));
    assert!(
        err(&o).contains(
            "or take it from the list\n\nnote: `output/clean.csv` is checked at run time"
        ) && err(&o).ends_with(&format!("\nchecked {ORDER_FIT}: no problems\n")),
        "{}",
        err(&o)
    );
    // A script named that is not there is told where `zeff run` alone looks.
    let o = zeff(&project, &["run", "scripts/none.zeff"]);
    assert_eq!(code(&o), 1);
    assert_eq!(
        err(&o),
        "error[Z0714]: no script `scripts/none.zeff` in the project\n  = help: scripts live in `scripts/`. `zeff run` and `zeff check` alone take the scripts that `run` lists in `zeff.toml`\n"
    );
    // A list that cannot be read is an error of the project file, and nothing runs.
    list_scripts(&project, &[ORDER_FIT, ORDER_FIT]);
    let o = zeff(&project, &["run"]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o).starts_with(&format!("error[Z0713]: `run` lists `{ORDER_FIT}` twice\n")),
        "{}",
        err(&o)
    );
}

/// Under `--format json` each listed script gives its own object, one to a line, in the
/// order listed, and no line names the scripts on standard error.
#[test]
fn zeff_run_gives_each_listed_script_as_data() {
    let (_dir, project) = three_scripts();
    let o = zeff(&project, &["run", "--format", "json"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(err(&o), "");
    let text = out(&o);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 3, "{text}");
    for (line, script) in lines.iter().zip([ORDER_CLEAN, ORDER_FIT, ORDER_REPORT]) {
        assert!(
            line.starts_with(&format!("{{\"script\": \"{script}\", \"exit_code\": 0, ")),
            "{line}"
        );
    }
    // A script that fails is the last object, and nothing more is said of the stop.
    std::fs::write(project.join(ORDER_FIT), "print(nothing_here)\n").unwrap();
    let o = zeff(&project, &["run", "--format", "json"]);
    assert_eq!(code(&o), 1);
    assert_eq!(err(&o), "");
    let text = out(&o);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{text}");
    assert!(
        lines[1].starts_with(&format!(
            "{{\"script\": \"{ORDER_FIT}\", \"exit_code\": 1, "
        )),
        "{text}"
    );
}

/// `zeff check` with no script named checks every script the project lists, in the order
/// listed. What it finds in the project as a whole is said once, after the last script, and
/// two scripts joined through a file are not named where the list runs the writer first.
#[test]
fn zeff_check_checks_the_scripts_the_project_lists() {
    let (_dir, project) = three_scripts();
    let o = zeff(&project, &["run", "--quiet"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let o = zeff(&project, &["check"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(
        err(&o),
        format!(
            "checked {ORDER_CLEAN}: no problems\n\nchecked {ORDER_FIT}: no problems\n\nchecked {ORDER_REPORT}: no problems\n"
        )
    );
    // A script that is named is checked alone.
    let o = zeff(&project, &["check", ORDER_FIT]);
    assert_eq!(err(&o), format!("checked {ORDER_FIT}: no problems\n"));
    // An error in one script is exit code 1, and the scripts after it are still checked.
    std::fs::write(project.join(ORDER_FIT), "print(nothing_here)\n").unwrap();
    let o = zeff(&project, &["check"]);
    assert_eq!(code(&o), 1);
    let said = err(&o);
    assert!(
        said.starts_with(&format!(
            "checked {ORDER_CLEAN}: no problems\n\nerror[Z0101]"
        )),
        "{said}"
    );
    assert!(
        said.contains(&format!("\n{ORDER_FIT}: 1 error, 0 warnings\n\n")),
        "{said}"
    );
    assert!(
        said.ends_with(&format!("checked {ORDER_REPORT}: no problems\n")),
        "{said}"
    );
    std::fs::write(project.join(ORDER_FIT), ORDER_FIT_TEXT).unwrap();
    // A file of `output/` that no run wrote is named once, with the last script.
    std::fs::write(project.join("output/stray.csv"), "a\n1\n").unwrap();
    let o = zeff(&project, &["check"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let said = err(&o);
    assert_eq!(said.matches("warning[W0709]").count(), 1, "{said}");
    assert!(
        said.starts_with(&format!(
            "checked {ORDER_CLEAN}: no problems\n\nchecked {ORDER_FIT}: no problems\n\nwarning[W0709]: `output/stray.csv`"
        )),
        "{said}"
    );
    assert!(
        said.ends_with(&format!("\n{ORDER_REPORT}: 0 errors, 1 warning\n")),
        "{said}"
    );
    // Refused, the warning is exit code 3; beside an error in another script, 1.
    let o = zeff(&project, &["check", "--deny-warnings"]);
    assert_eq!(code(&o), 3, "{}", err(&o));
    std::fs::write(project.join(ORDER_CLEAN), "print(nothing_here)\n").unwrap();
    let o = zeff(&project, &["check", "--deny-warnings"]);
    assert_eq!(code(&o), 1, "{}", err(&o));
    std::fs::write(project.join(ORDER_CLEAN), ORDER_CLEAN_TEXT).unwrap();
    std::fs::remove_file(project.join("output/stray.csv")).unwrap();
    // As data: an array for each script, in the order listed.
    let o = zeff(&project, &["check", "--format", "json"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(out(&o), "[\n]\n[\n]\n[\n]\n");
    assert_eq!(err(&o), "");

    // The joins. With no list, each script that reads another's file is named (W0710).
    let listed = std::fs::read_to_string(project.join("zeff.toml")).unwrap();
    let unlisted: String = listed
        .lines()
        .filter(|line| !line.starts_with("run = "))
        .map(|line| format!("{line}\n"))
        .collect();
    std::fs::write(project.join("zeff.toml"), unlisted).unwrap();
    let o = zeff(&project, &["check", ORDER_FIT]);
    let said = err(&o);
    assert_eq!(said.matches("warning[W0710]").count(), 2, "{said}");
    assert!(
        said.contains(&format!(
            "warning[W0710]: `{ORDER_FIT}` reads `output/clean.csv`, which `{ORDER_CLEAN}` writes\n  = help: the two scripts are joined through the file: run `{ORDER_CLEAN}` before `{ORDER_FIT}`, so that `{ORDER_FIT}` reads what `{ORDER_CLEAN}` makes now\n"
        )),
        "{said}"
    );
    // Listed with a reader before its writer, that pair is named with the list's fault.
    list_scripts(&project, &[ORDER_FIT, ORDER_CLEAN, ORDER_REPORT]);
    let o = zeff(&project, &["check", ORDER_FIT]);
    let said = err(&o);
    assert_eq!(said.matches("warning[W0710]").count(), 1, "{said}");
    assert!(
        said.contains(&format!(
            "warning[W0710]: `{ORDER_FIT}` reads `output/clean.csv`, which `{ORDER_CLEAN}` writes\n  = help: `run` in `zeff.toml` lists `{ORDER_FIT}` before `{ORDER_CLEAN}`, so `zeff run` runs it before its file is made. List `{ORDER_CLEAN}` first\n"
        )),
        "{said}"
    );
    // With one of a pair not listed, the pair is named, and the list is the way to say it.
    list_scripts(&project, &[ORDER_CLEAN, ORDER_FIT]);
    let o = zeff(&project, &["check", ORDER_FIT]);
    let said = err(&o);
    assert_eq!(said.matches("warning[W0710]").count(), 1, "{said}");
    assert!(
        said.contains(&format!(
            "warning[W0710]: `{ORDER_REPORT}` reads `output/means.csv`, which `{ORDER_FIT}` writes\n  = help: the two scripts are joined through the file: run `{ORDER_FIT}` before `{ORDER_REPORT}`, so that `{ORDER_REPORT}` reads what `{ORDER_FIT}` makes now. List both under `run` in `zeff.toml`, `{ORDER_FIT}` first, and `zeff run` runs them in that order\n"
        )),
        "{said}"
    );
}

/// The round trip of a project that lists its scripts, through the program: `zeff run` runs
/// them from nothing, the package is made, and `zeff verify` finds it identical, its scripts
/// run in the order listed.
#[test]
fn a_project_that_lists_its_scripts_is_packaged_and_verified() {
    let (_dir, project) = three_scripts();
    let o = zeff(&project, &["run"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let o = zeff(&project, &["export", "replication"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(
        out(&o).contains(&format!(
            "  scripts  {ORDER_CLEAN}, then {ORDER_FIT}, then {ORDER_REPORT}\n"
        )),
        "{}",
        out(&o)
    );
    let o = zeff(&project, &["verify", "replication.zip"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let said = format!("{}{}", out(&o), err(&o));
    assert!(said.starts_with("identical\n"), "{said}");
    let at = |script: &str| said.find(&format!("  same     {script}: ")).expect("named");
    assert!(
        at(ORDER_CLEAN) < at(ORDER_FIT) && at(ORDER_FIT) < at(ORDER_REPORT),
        "{said}"
    );
    // A list that runs a reader before its writer is no package.
    list_scripts(&project, &[ORDER_FIT, ORDER_CLEAN, ORDER_REPORT]);
    let o = zeff(&project, &["export", "replication"]);
    assert_eq!(code(&o), 1);
    assert!(
        err(&o).contains(&format!(
            "`run` in `zeff.toml` lists `{ORDER_FIT}` before `{ORDER_CLEAN}`, and `{ORDER_FIT}` read `output/clean.csv`, which `{ORDER_CLEAN}` wrote."
        )),
        "{}",
        err(&o)
    );
}
