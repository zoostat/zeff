//! The memory budget of a run (release 0.7.0, step 33c; Engine and Project Specification,
//! section 8.3, point 7; Language Reference, section 11, Z0704; open decision #143).

use std::path::Path;
use zeff_engine::VERSION;
use zeff_engine::fs::{FileSystem, MemoryFileSystem};
use zeff_engine::interpreter::MemoryNote;
use zeff_engine::project::Project;
use zeff_engine::run::{Outcome, RunOptions, run_script_with};

/// A column of ten thousand whole numbers as a CSV file: 58,894 bytes of text.
fn one_column() -> String {
    let mut text = String::from("x\n");
    for i in 0..10_000 {
        text.push_str(&format!("{}\n", 10_000 + i * 3));
    }
    text
}

/// A column of ten thousand one-digit numbers: 20,002 bytes of text, and a frame of four
/// times that, since a whole number takes eight bytes however it is written. From release
/// 0.11.0 (step 16) a column read from a file takes its values and no more. Until then it
/// took twice that, and the file above was enough to make a copy of its frame the larger
/// need. This one is for the test that needs it so.
fn one_digit_column() -> String {
    let mut text = String::from("x\n");
    for i in 0..10_000 {
        text.push_str(&format!("{}\n", i % 10));
    }
    text
}

fn project(manifest_memory: Option<&str>) -> (MemoryFileSystem, Project) {
    let fs = MemoryFileSystem::new();
    let memory = manifest_memory.map_or(String::new(), |m| format!("memory = \"{m}\"\n"));
    fs.add_file(
        "/p/zeff.toml",
        format!("[project]\nname = \"p\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\n{memory}"),
    );
    fs.add_file("/p/data/one.csv", one_column());
    fs.add_file("/p/data/digits.csv", one_digit_column());
    let project = Project::open(&fs, Path::new("/p")).unwrap();
    (fs, project)
}

fn run(script: &str, memory: Option<u64>, manifest_memory: Option<&str>) -> Outcome {
    let (fs, project) = project(manifest_memory);
    let options = RunOptions {
        memory,
        ..RunOptions::default()
    };
    run_script_with(&fs, &project, "scripts/main.zeff", script, &options)
}

const READ: &str = "print(\"start\")\nlet d = import(\"data/one.csv\")\nprint(d.n_rows())\n";

/// The bytes of the file, and what the run keeps once the frame is bound.
fn sizes() -> (u64, u64) {
    sizes_of(&one_column(), READ)
}

/// The bytes of a file, and what the run of `script`, which binds its frame to `d`, keeps.
fn sizes_of(text: &str, script: &str) -> (u64, u64) {
    let file = text.len() as u64;
    let out = run(script, None, None);
    assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
    let held = out
        .output
        .memory
        .iter()
        .find_map(|note| match note {
            MemoryNote::Bound {
                name, own, kept, ..
            } if name == "d" => Some((own + kept) as u64),
            _ => None,
        })
        .expect("the frame is bound");
    (file, held)
}

#[test]
fn a_run_without_a_budget_is_the_run_it_was() {
    let out = run(READ, None, None);
    assert_eq!(out.exit_code, 0);
    assert!(
        out.output.stdout.starts_with("start\n10000\n"),
        "{}",
        out.output.stdout
    );
    assert!(!out.output.stderr.contains("Z0704"));
    // A budget far above the need changes nothing either.
    let roomy = run(READ, Some(1_000_000_000), None);
    assert_eq!(roomy, out);
}

#[test]
fn a_budget_below_one_column_refuses_the_file_before_it_is_read() {
    // The one column is 80,000 bytes of numbers at the least; the budget is 64 kB.
    let (fs, project) = project(None);
    let options = RunOptions {
        memory: Some(64_000),
        ..RunOptions::default()
    };
    let out = run_script_with(&fs, &project, "scripts/main.zeff", READ, &options);
    assert_eq!(out.exit_code, 1);
    // The statement before it ran; the file was not read, or the reader would have said so.
    assert_eq!(out.output.stdout, "start\n");
    assert!(
        !out.output.stderr.contains("read as CSV"),
        "{}",
        out.output.stderr
    );
    insta::assert_snapshot!("a_file_over_the_budget", out.output.stderr);
}

#[test]
fn an_estimate_that_meets_the_budget_exactly_runs_and_one_byte_less_does_not() {
    let (file, _) = sizes();
    // Rule 1: nothing is held yet, and the file counts five times.
    let exact = run(READ, Some(file * 5), None);
    assert_eq!(exact.exit_code, 0, "{}", exact.output.stderr);
    let short = run(READ, Some(file * 5 - 1), None);
    assert_eq!(short.exit_code, 1);
    assert!(
        short.output.stderr.starts_with("error[Z0704]"),
        "{}",
        short.output.stderr
    );
}

#[test]
fn a_statement_that_builds_a_frame_from_another_counts_it_once_more() {
    let (file, held) = sizes_of(
        &one_digit_column(),
        "let d = import(\"data/digits.csv\")\nprint(d.n_rows())\n",
    );
    // Rule 3: `add` reads `d`, so the estimate is what the run keeps and `d` once more.
    let script =
        "let d = import(\"data/digits.csv\")\nlet e = d.add(y = x * 2)\nprint(e.n_cols())\n";
    // Room for the file, and for the two frames with a copy. The column `add` builds has
    // room to spare in its buffer, which the frame read from the file no longer has, so it
    // is counted as larger than the column it was computed from.
    let roomy = (file * 5).max(held * 4);
    let out = run(script, Some(roomy), None);
    assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
    assert_eq!(out.output.stdout, "2\n");
    // A budget that lets the file in but not the second frame.
    assert!(
        held * 2 > file * 5,
        "the test needs the copy to be the larger need"
    );
    let out = run(script, Some(held * 2 - 1), None);
    assert_eq!(out.exit_code, 1);
    insta::assert_snapshot!("a_copy_over_the_budget", out.output.stderr);
}

#[test]
fn frames_that_share_their_columns_are_counted_once() {
    // `e` keeps the column of `d` and adds one; `f` keeps both and adds a third. Counted
    // frame by frame the three would hold six columns; they hold three.
    let script = "let d = import(\"data/one.csv\")\nlet e = d.add(y = x * 2)\nlet f = e.add(z = x * 3)\nprint(d.n_cols() + e.n_cols() + f.n_cols())\nprint(f.mean(z))\n";
    let out = run(script, None, None);
    assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
    let sizes: Vec<u64> = out
        .output
        .memory
        .iter()
        .filter_map(|note| match note {
            MemoryNote::Bound { own, kept, .. } => Some((own + kept) as u64),
            _ => None,
        })
        .collect();
    assert_eq!(sizes.len(), 3);
    let (one, naive) = (sizes[0], sizes.iter().sum::<u64>());
    // The fourth statement reads the three frames: what the run keeps is three columns, and
    // a copy of what it reads is three more. Six columns fit; the naive count would be twelve.
    let budget = one * 6 + one / 2;
    assert!(budget < naive * 2);
    let out = run(script, Some(budget), None);
    assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
    assert_eq!(out.output.stdout, "6\n74995.5\n");
}

#[test]
fn a_loop_over_a_range_holds_one_item_and_a_list_it_builds_is_counted() {
    // Rule 2 since step 38g: the range is walked, so a loop of a hundred million passes is
    // within a budget of 64 kB (listed first, its items would be 18.4 GB), and it begins at
    // once: this one leaves at its third pass.
    let out = run(
        "for i in 1..100000000 {\n    if i == 3 {\n        break\n    }\n    print(i)\n}\n",
        Some(64_000),
        None,
    );
    assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
    assert_eq!(out.output.stdout, "1\n2\n");
    // A million passes run to the end within one megabyte.
    let out = run(
        "for i in 1..1000000 {\n    let j = i\n}\nprint(\"done\")\n",
        Some(1_000_000),
        None,
    );
    assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
    assert_eq!(out.output.stdout, "done\n");
    // A list built by the loop holds a value for each pass, and is counted with the room a
    // growing list takes.
    let out = run(
        "let squares = [for i in 1..1000000 { i * i }]\n",
        Some(1_000_000),
        None,
    );
    assert_eq!(out.exit_code, 1);
    insta::assert_snapshot!("a_loop_over_the_budget", out.output.stderr);
    // The same list fits a budget above the estimate, and a short one any budget worth the
    // name.
    let out = run(
        "let squares = [for i in 1..1000 { i * i }]\nprint(len(squares))\nprint(squares[1000])\n",
        Some(1_000_000),
        None,
    );
    assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
    assert_eq!(out.output.stdout, "1000\n1000000\n");
    let out = run("for i in 1..10 {\n    print(i)\n}\n", Some(64_000), None);
    assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
    // A loop that reads frames is still judged by rule 3, and its message counts the loop's
    // one item.
    let out = run(
        "let d = import(\"data/one.csv\")\nlet e = d.add(y = x * 2, z = x * 3)\nfor i in 1..3 {\n    print(e.add(w = y * i).n_rows())\n}\n",
        Some(400_000),
        None,
    );
    assert_eq!(out.exit_code, 1, "{}", out.output.stdout);
    assert!(
        out.output
            .stderr
            .contains("192 B for the one item its loop keeps at a time"),
        "{}",
        out.output.stderr
    );
}

#[test]
fn the_project_sets_the_budget_and_the_option_overrides_it() {
    // `memory = "64KB"` in zeff.toml refuses the file.
    let out = run(READ, None, Some("64KB"));
    assert_eq!(out.exit_code, 1);
    assert!(
        out.output
            .stderr
            .contains("more than the budget of 64.0 kB"),
        "{}",
        out.output.stderr
    );
    // The option of the run comes first, in either direction.
    let out = run(READ, Some(2_000_000), Some("64KB"));
    assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
    let out = run(READ, Some(64_000), Some("2GB"));
    assert_eq!(out.exit_code, 1);
    let out = run(READ, None, Some("2GB"));
    assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
}

#[test]
fn a_file_that_is_not_there_is_the_readers_error_and_not_the_budgets() {
    let out = run("let d = import(\"data/none.csv\")\n", Some(64_000), None);
    assert_eq!(out.exit_code, 1);
    assert!(
        out.output.stderr.starts_with("error[Z0715]"),
        "{}",
        out.output.stderr
    );
}

#[test]
fn a_packed_file_that_unpacks_past_a_fifth_of_the_budget_is_refused() {
    // A column of a million zeros: 2,000,002 bytes of text, 1,976 bytes packed with gzip. The
    // estimate before the statement counts the packed file, five times 1,976 bytes, well within
    // the budget; unpacking it stops at a fifth of the budget (#415).
    let zeros = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/reference/packed/zeros.csv.gz"),
    )
    .unwrap();
    let script = "let d = import(\"data/zeros.csv.gz\")\nprint(d.n_rows())\n";
    for (budget, refused) in [(5_000_000, true), (10_000_010, false)] {
        let (fs, project) = project(None);
        fs.add_file("/p/data/zeros.csv.gz", &zeros);
        let options = RunOptions {
            memory: Some(budget),
            ..RunOptions::default()
        };
        let out = run_script_with(&fs, &project, "scripts/main.zeff", script, &options);
        if refused {
            assert_eq!(out.exit_code, 1);
            assert!(
                out.output.stderr.starts_with(
                    "error[Z0704]: `data/zeros.csv.gz` unpacks to more than 1.0 MB, a fifth of this run's memory budget of 5.0 MB"
                ),
                "{}",
                out.output.stderr
            );
        } else {
            // A fifth of this budget holds the file unpacked; the frame of a million whole
            // numbers is then within the budget too.
            assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
            assert_eq!(out.output.stdout, "1000000\n");
        }
    }
}

#[test]
fn packed_rows_of_a_sas_file_past_a_fifth_of_the_budget_are_refused() {
    // 400 rows of 4,008 bytes, 1,603,200 bytes in all, packed by run lengths into a file of
    // 17,408 bytes. The estimate before the statement counts the file as it lies. The reader
    // counts what its rows unpack to before it unpacks one (release 0.12.0, step 9c).
    let packed = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/reference/sas/built_packed.sas7bdat"),
    )
    .unwrap();
    assert_eq!(packed.len(), 17_408);
    let script = "let d = import(\"data/packed.sas7bdat\")\nprint(d.n_rows())\n";
    for (budget, refused) in [(5_000_000, true), (8_015_999, true), (8_016_000, false)] {
        let (fs, project) = project(None);
        fs.add_file("/p/data/packed.sas7bdat", &packed);
        let options = RunOptions {
            memory: Some(budget),
            ..RunOptions::default()
        };
        let out = run_script_with(&fs, &project, "scripts/main.zeff", script, &options);
        if refused {
            assert_eq!(out.exit_code, 1);
            assert!(
                out.output.stderr.starts_with(
                    "error[Z0704]: the rows of `data/packed.sas7bdat` unpack to more than "
                ),
                "{}",
                out.output.stderr
            );
            assert_eq!(
                out.output
                    .stderr
                    .contains("more than 1.0 MB, a fifth of this run's memory budget of 5.0 MB"),
                budget == 5_000_000,
                "{}",
                out.output.stderr
            );
        } else {
            // A fifth of this budget is the size of the rows, and the frame of 400 short
            // texts is then well within the budget.
            assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
            assert_eq!(out.output.stdout, "400\n");
        }
    }
    // Without a budget the file is read.
    let (fs, project) = project(None);
    fs.add_file("/p/data/packed.sas7bdat", &packed);
    let out = run_script_with(
        &fs,
        &project,
        "scripts/main.zeff",
        script,
        &RunOptions::default(),
    );
    assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
    assert_eq!(out.output.stdout, "400\n");
}

/// Two thousand rows of eight whole numbers of six digits as a CSV file, the numbers drawn
/// by a rule that begins at `from`, so that the text does not pack to nothing: 112,016 bytes
/// of text, and a frame of 128,000 bytes, eight to a number.
fn eight_columns(from: u64) -> String {
    let mut text = String::from("a,b,c,d,e,f,g,h\n");
    let mut state = from
        .wrapping_mul(2_862_933_555_777_941_757)
        .wrapping_add(3_037_000_493);
    for _ in 0..2_000 {
        let row: Vec<String> = (0..8)
            .map(|_| {
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                (100_000 + (state >> 33) % 900_000).to_string()
            })
            .collect();
        text.push_str(&row.join(","));
        text.push('\n');
    }
    text
}

fn with_memory(memory: u64) -> RunOptions {
    RunOptions {
        memory: Some(memory),
        ..RunOptions::default()
    }
}

/// The files that one `import` reads together, by a pattern or by a list written out, are
/// judged before the call by what they hold between them (open decision #421, point 6): five
/// times their size while each is read, as one file is, and four times more for the stack of
/// their frames. Each file here is well within the budget by itself.
#[test]
fn the_files_of_one_import_are_judged_by_what_they_hold_together() {
    use zeff_engine::budget::size_text;
    let texts = [eight_columns(1), eight_columns(2), eight_columns(3)];
    let total: u64 = texts.iter().map(|text| text.len() as u64).sum();
    assert_eq!(total, 3 * 112_016);
    let a_project = |copies: bool| {
        let (fs, project) = project(None);
        for (name, text) in ["a", "b", "c"].iter().zip(&texts) {
            fs.add_file(format!("/p/data/m/{name}.csv"), text);
        }
        // The file Excel keeps beside an open workbook is not read, and is not counted.
        fs.add_file("/p/data/m/~$open.csv", eight_columns(9));
        if copies {
            fs.keep_copies();
        }
        (fs, project)
    };
    let by_pattern = "print(\"start\")\nlet d = import(\"data/m/*.csv\")\nprint(d.n_rows())\n";
    let by_list = "print(\"start\")\nlet d = import([\"data/m/a.csv\", \"data/m/b.csv\", \"data/m/c.csv\"])\nprint(d.n_rows())\n";
    for (script, named) in [
        (by_pattern, "that `data/m/*.csv` matches"),
        (by_list, "of the list"),
    ] {
        let (fs, project) = a_project(false);
        let exact = run_script_with(
            &fs,
            &project,
            "scripts/main.zeff",
            script,
            &with_memory(9 * total),
        );
        assert_eq!(exact.exit_code, 0, "{}", exact.output.stderr);
        assert_eq!(exact.output.stdout, "start\n6000\n");
        let short = run_script_with(
            &fs,
            &project,
            "scripts/main.zeff",
            script,
            &with_memory(9 * total - 1),
        );
        assert_eq!(short.exit_code, 1);
        // The statement before it ran, and no file was read.
        assert_eq!(short.output.stdout, "start\n");
        let said = &short.output.stderr;
        assert!(!said.contains("stacked"), "{said}");
        assert!(
            said.starts_with(&format!(
                "error[Z0704]: this statement may need {} bytes of memory, more than the budget of {} bytes\n",
                9 * total,
                9 * total - 1
            )),
            "{said}"
        );
        assert!(
            said.contains(&format!(
                "the estimate is an upper bound, of 0 B the run keeps and {} to read the 3 files {named}, {} together and {} for the stack of their frames\n",
                size_text(5 * total),
                size_text(total),
                size_text(4 * total)
            )),
            "{said}"
        );
        assert!(
            said.contains("= help: read fewer columns with `columns:`, or name fewer files, or raise the budget with `--memory` or `memory` in zeff.toml"),
            "{said}"
        );
        // One file of the three is within the same budget by itself.
        let one = run_script_with(
            &fs,
            &project,
            "scripts/main.zeff",
            "let d = import(\"data/m/a.csv\")\nprint(d.n_rows())\n",
            &with_memory(9 * total - 1),
        );
        assert_eq!(one.exit_code, 0, "{}", one.output.stderr);
    }
    let (fs, project) = a_project(false);
    let short = run_script_with(
        &fs,
        &project,
        "scripts/main.zeff",
        by_pattern,
        &with_memory(9 * total - 1),
    );
    insta::assert_snapshot!("files_together_over_the_budget", short.output.stderr);

    // The files are judged alike where the run keeps copies of what it imports, whether a
    // copy is there yet or not: what a run is refused does not turn on an earlier run.
    let (fs, project) = a_project(true);
    let first = run_script_with(
        &fs,
        &project,
        "scripts/main.zeff",
        by_pattern,
        &RunOptions::default(),
    );
    assert_eq!(first.exit_code, 0, "{}", first.output.stderr);
    let again = run_script_with(
        &fs,
        &project,
        "scripts/main.zeff",
        by_pattern,
        &with_memory(9 * total - 1),
    );
    assert_eq!(again.exit_code, 1);
    assert_eq!(again.output.stderr, short.output.stderr);
    let again = run_script_with(
        &fs,
        &project,
        "scripts/main.zeff",
        by_pattern,
        &with_memory(9 * total),
    );
    assert_eq!(again.exit_code, 0, "{}", again.output.stderr);
    assert_eq!(again.output.stdout, "start\n6000\n");

    // A pattern that the statement does not write out is not judged before the call, as a
    // file so named is not.
    let (fs, project) = a_project(false);
    let computed = "let p = \"data/m/*.csv\"\nlet d = import(p)\nprint(d.n_rows())\n";
    let out = run_script_with(
        &fs,
        &project,
        "scripts/main.zeff",
        computed,
        &with_memory(9 * total - 1),
    );
    assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
    assert_eq!(out.output.stdout, "6000\n");
    // One file that a pattern matches is said as one.
    let one = run_script_with(
        &fs,
        &project,
        "scripts/main.zeff",
        "let d = import(\"data/m/a*.csv\")\n",
        &with_memory(9 * 112_016 - 1),
    );
    assert!(
        one.output.stderr.contains(
            "560.1 kB to read the 1 file that `data/m/a*.csv` matches, 112.0 kB together and 448.1 kB for the stack of their frames\n"
        ),
        "{}",
        one.output.stderr
    );
    // Two imports in one statement: the second is counted where the first names no file.
    let two = run_script_with(
        &fs,
        &project,
        "scripts/main.zeff",
        "print(\"start\")\nlet d = import(\"data/m/*.tsv\").append(import([\"data/m/a.csv\", \"data/m/b.csv\", \"data/m/c.csv\"]))\n",
        &with_memory(9 * total - 1),
    );
    assert_eq!(two.output.stdout, "start\n");
    assert!(
        two.output
            .stderr
            .starts_with("error[Z0704]: this statement may need "),
        "{}",
        two.output.stderr
    );
    // A pattern that matches no file is the call's to refuse, and not the budget's.
    let none = run_script_with(
        &fs,
        &project,
        "scripts/main.zeff",
        "let d = import(\"data/m/*.tsv\")\n",
        &with_memory(1_000),
    );
    assert!(
        none.output.stderr.starts_with("error[Z0715]"),
        "{}",
        none.output.stderr
    );
}

/// Rule 1 counts what a file's columns take by the text of the file, and the variable `file`
/// is of no file. Files of one short column make a stack that is mostly that variable. Once
/// the files are read the sizes are known, and a stack that is past the budget by itself is
/// refused then.
#[test]
fn a_stack_that_cannot_fit_is_refused_when_its_size_is_known() {
    let text = one_digit_column();
    let a_project = || {
        let (fs, project) = project(None);
        for name in ["a", "b", "c"] {
            fs.add_file(format!("/p/data/n/{name}.csv"), &text);
        }
        (fs, project)
    };
    let script = "print(\"start\")\nlet d = import(\"data/n/*.csv\")\nprint(d.n_rows())\n";
    // The estimate before the call is nine times 60,006 bytes, which 700 kB holds.
    let (fs, project) = a_project();
    let out = run_script_with(
        &fs,
        &project,
        "scripts/main.zeff",
        script,
        &with_memory(700_000),
    );
    assert_eq!(out.exit_code, 1);
    assert_eq!(out.output.stdout, "start\n");
    insta::assert_snapshot!("a_stack_over_the_budget", out.output.stderr);
    // What the run keeps of the stack says how much was needed: the frames of the files,
    // 240,000 bytes of numbers and a little beside, and the stack beside them.
    let (fs, project) = a_project();
    let free = run_script_with(
        &fs,
        &project,
        "scripts/main.zeff",
        script,
        &RunOptions::default(),
    );
    assert_eq!(free.exit_code, 0, "{}", free.output.stderr);
    let stack = free
        .output
        .memory
        .iter()
        .find_map(|note| match note {
            MemoryNote::Bound {
                name, own, kept, ..
            } if name == "d" => Some((own + kept) as u64),
            _ => None,
        })
        .expect("the frame is bound");
    for (budget, runs) in [(250_000 + stack, true), (230_000 + stack, false)] {
        let (fs, project) = a_project();
        let out = run_script_with(
            &fs,
            &project,
            "scripts/main.zeff",
            script,
            &with_memory(budget),
        );
        assert_eq!(out.exit_code == 0, runs, "{budget}: {}", out.output.stderr);
        if runs {
            assert_eq!(out.output.stdout, "start\n30000\n");
        } else {
            assert!(
                out.output.stderr.starts_with("error[Z0704]: the frames of the 3 files take 240.3 kB of memory together and their stack 1.0 MB more, with the variable `file`, and the memory budget of this run is 1.2 MB\n"),
                "{}",
                out.output.stderr
            );
        }
    }
}

/// The files of a zip archive that `file:` names by a pattern are held to the budget by
/// what they unpack to together (open decisions #415 and #421, points 6 and 7), and the
/// archive itself is judged once, however many of its files are read.
#[test]
fn the_files_of_an_archive_are_judged_together_and_the_archive_once() {
    let texts: Vec<String> = (0..10).map(eight_columns).collect();
    let files: Vec<(String, &[u8])> = texts
        .iter()
        .enumerate()
        .map(|(at, text)| (format!("m{at}.csv"), text.as_bytes()))
        .collect();
    let borrowed: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(name, bytes)| (name.as_str(), *bytes))
        .collect();
    let archive = zeff_columns::packed::zip_of(&borrowed).unwrap();
    let unpacked: u64 = texts.iter().map(|text| text.len() as u64).sum();
    let packed = archive.len() as u64;
    // The archive is judged once, five times its size. Judged once for each of its ten
    // files it would be past the budget that holds the files unpacked.
    assert!(
        5 * packed <= 9 * unpacked && 10 * 5 * packed > 9 * unpacked,
        "{packed} {unpacked}"
    );
    let a_project = || {
        let (fs, project) = project(None);
        fs.add_file("/p/data/m.zip", &archive);
        fs.keep_copies();
        (fs, project)
    };
    let script = "let d = import(\"data/m.zip\", file: \"m?.csv\")\nprint(d.n_rows())\n";
    // Within the budget: with no copy yet, and again with the copies of the first run.
    let (fs, project) = a_project();
    for _ in 0..2 {
        let out = run_script_with(
            &fs,
            &project,
            "scripts/main.zeff",
            script,
            &with_memory(9 * unpacked),
        );
        assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
        assert_eq!(out.output.stdout, "20000\n");
    }
    assert!(
        !fs.list(Path::new("/p/.zeff/cache/imports"))
            .unwrap_or_default()
            .is_empty()
    );
    // One byte less, and the files unpack to more than a ninth of it.
    let (fs, project) = a_project();
    let out = run_script_with(
        &fs,
        &project,
        "scripts/main.zeff",
        script,
        &with_memory(9 * unpacked - 1),
    );
    assert_eq!(out.exit_code, 1);
    assert_eq!(out.output.stdout, "");
    assert!(
        out.output.stderr.starts_with(&format!(
            "error[Z0704]: the 10 files that `m?.csv` matches in `data/m.zip` unpack to {unpacked} bytes together, more than {} bytes, a ninth of this run's memory budget of 10.1 MB\n",
            unpacked - 1
        )),
        "{}",
        out.output.stderr
    );
    let out = run_script_with(
        &fs,
        &project,
        "scripts/main.zeff",
        script,
        &with_memory(4_500_000),
    );
    assert_eq!(out.exit_code, 1);
    insta::assert_snapshot!("files_of_an_archive_over_the_budget", out.output.stderr);

    // A run that read one file of the archive left a copy of it, so the archive may be
    // served by a copy, and its import waits. The pattern's files have no copies yet. The
    // archive is still judged once, and not once for each file read out of it.
    let (fs, project) = a_project();
    let alone = run_script_with(
        &fs,
        &project,
        "scripts/main.zeff",
        "let d = import(\"data/m.zip\", file: \"m0.csv\")\nprint(d.n_rows())\n",
        &RunOptions::default(),
    );
    assert_eq!(alone.output.stdout, "2000\n", "{}", alone.output.stderr);
    let out = run_script_with(
        &fs,
        &project,
        "scripts/main.zeff",
        script,
        &with_memory(9 * unpacked),
    );
    assert_eq!(out.exit_code, 0, "{}", out.output.stderr);
    assert_eq!(out.output.stdout, "20000\n");

    // The archive is judged with what the run already keeps, as any file is, and alike
    // whether or not the run keeps copies. Each statement here reads the archive again and
    // keeps its stack. With copies, every statement after the first waits for a copy that
    // may serve, and the archive is still judged before it is read.
    let lines: Vec<String> = (0..12)
        .map(|at| format!("let d{at} = import(\"data/m.zip\", file: \"m?.csv\")\nprint({at})\n"))
        .collect();
    // A frame is freed after its last use, so each is used once more at the end.
    let uses: Vec<String> = (0..12).map(|at| format!("d{at}.n_rows()")).collect();
    let many = format!("{}print({})\n", lines.concat(), uses.join(" + "));
    let stopped = |copies: bool| {
        let (fs, project) = self::project(None);
        fs.add_file("/p/data/m.zip", &archive);
        if copies {
            fs.keep_copies();
        }
        let out = run_script_with(
            &fs,
            &project,
            "scripts/main.zeff",
            &many,
            &with_memory(9 * unpacked),
        );
        assert_eq!(out.exit_code, 1, "{}", out.output.stdout);
        assert!(
            out.output
                .stderr
                .contains("error[Z0704]: this statement may need "),
            "{}",
            out.output.stderr
        );
        out.output.stdout
    };
    let without = stopped(false);
    assert!(without.starts_with("0\n1\n"), "{without}");
    assert_eq!(stopped(true), without);
}

/// A packed file among the files of a pattern is stopped as it unpacks, as it is alone, and
/// the message says which of the pattern's files it is.
#[test]
fn a_packed_file_of_a_pattern_is_stopped_as_it_unpacks() {
    let zeros = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/reference/packed/zeros.csv.gz"),
    )
    .unwrap();
    let (fs, project) = project(None);
    fs.add_file("/p/data/g/zeros.csv.gz", &zeros);
    fs.add_file("/p/data/g/a.csv", "x\n1\n2\n");
    let out = run_script_with(
        &fs,
        &project,
        "scripts/main.zeff",
        "let d = import(\"data/g/*\")\nprint(d.n_rows())\n",
        &with_memory(5_000_000),
    );
    assert_eq!(out.exit_code, 1);
    assert!(
        out.output.stderr.starts_with(
            "error[Z0704]: `data/g/zeros.csv.gz` unpacks to more than 1.0 MB, a fifth of this run's memory budget of 5.0 MB\n"
        ),
        "{}",
        out.output.stderr
    );
    assert!(
        out.output.stderr.contains(
            "= help: `data/g/zeros.csv.gz` is one of the 2 files that `data/g/*` matches\n"
        ),
        "{}",
        out.output.stderr
    );
}

#[test]
fn the_parts_of_the_budget_for_files_read_together_agree() {
    assert_eq!(
        zeff_data::many::PARTS_OF_BUDGET,
        zeff_engine::budget::IMPORT_FACTOR + zeff_engine::budget::STACK_FACTOR
    );
}
