//! Several files read by one `import` (release 0.12.0, step 14a; open decision #421;
//! Language Reference, section 6.1): a pattern or a list of paths, any mix of formats,
//! stacked with a first variable `file` and their variables matched by name.
//!
//! - Which files a pattern finds, and in what order.
//! - The stack is the frames of the files appended one below the other.
//! - Files of several formats in one call, and an option given to the files that take it.
//! - What the files say of a variable: its type, its label and its value labels.
//! - The most files one call reads.
//! - Every message of the step.
//!
//! What R's `readr`, `data.table` and `dplyr` make of the same stacks is in
//! `import_many_r.rs`, and the copies kept of the files in the engine's `import_cache.rs`.

use proptest::prelude::*;
use std::path::Path;
use zeff_columns::{ColumnType, MetadataKey, Table, Value as Cell, read_arrow_file};
use zeff_testkit::{FileSystem, project, run_script};

const JAN: &[u8] = b"id,sales,region\n1,10,north\n2,20,south\n";
const FEB: &[u8] = b"id,sales,region\n3,30.5,north\n4,40,east\n";
const MAR: &[u8] = b"id;sales;bonus\n5;50;1\n6;60;0\n";

/// How a script ended, what it printed, what it said, and the frame it saved as
/// `output/stack.arrow`, where it saved one.
struct Ran {
    exit_code: i32,
    stdout: String,
    stderr: String,
    table: Option<Table>,
}

fn go(files: &[(&str, &[u8])], script: &str) -> Ran {
    let (fs, project) = project();
    for (path, bytes) in files {
        fs.add_file(format!("/t/{path}"), bytes);
    }
    let outcome = run_script(&fs, &project, "scripts/main.zeff", script);
    Ran {
        exit_code: outcome.exit_code,
        stdout: outcome.output.stdout,
        stderr: outcome.output.stderr,
        table: fs
            .read(Path::new("/t/output/stack.arrow"))
            .ok()
            .map(|bytes| read_arrow_file(&bytes).unwrap().table),
    }
}

/// The frame a call gives, saved and read back.
fn frame_of(files: &[(&str, &[u8])], call: &str) -> (Table, String) {
    let ran = go(files, &format!("{call}.save(\"stack.arrow\")\n"));
    assert_eq!(ran.exit_code, 0, "{call}: {}", ran.stderr);
    (ran.table.unwrap(), ran.stderr)
}

/// The text of each row of a text column.
fn text_of(table: &Table, name: &str) -> Vec<String> {
    let column = table.column(name).unwrap();
    (0..column.len())
        .map(|row| match column.get(row).unwrap() {
            Cell::Str(text) | Cell::Category(text) => text.to_string(),
            Cell::Na => "NA".to_string(),
            other => panic!("{name}, row {}: {other:?}", row + 1),
        })
        .collect()
}

/// The files each row came from, one entry for each run of rows.
fn files_in_order(table: &Table) -> Vec<String> {
    let mut files = text_of(table, "file");
    files.dedup();
    files
}

fn sales() -> Vec<(&'static str, &'static [u8])> {
    vec![
        ("data/sales/jan.csv", JAN),
        ("data/sales/feb.csv", FEB),
        ("data/sales/mar.csv", MAR),
    ]
}

#[test]
fn a_pattern_finds_the_files_of_one_folder_in_the_order_of_their_names() {
    let one: &[u8] = b"n\n1\n";
    let files: Vec<(&str, &[u8])> = vec![
        ("data/in/b.csv", one),
        ("data/in/a.csv", one),
        ("data/in/Zebra.csv", one),
        ("data/in/10.csv", one),
        ("data/in/9.csv", one),
        ("data/in/caf\u{e9}.csv", one),
        ("data/in/.hidden.csv", one),
        ("data/in/~$open.csv", one),
        ("data/in/notes.txt", b"not data"),
        ("data/in/a.CSV", one),
        ("data/in/a.csv.bak", one),
        ("data/in/deeper/c.csv", one),
        ("data/in/folder.csv/d.csv", one),
        ("data/a.csv", one),
    ];
    // The names in the order of their code points, as a listing gives them: digits, capital
    // letters, small letters, then letters beyond ASCII. A folder is no file, a file of a
    // folder inside is not looked for, and a name matches letter for letter.
    let (table, said) = frame_of(&files, "import(\"data/in/*.csv\")");
    assert_eq!(
        files_in_order(&table),
        [
            "data/in/10.csv",
            "data/in/9.csv",
            "data/in/Zebra.csv",
            "data/in/a.csv",
            "data/in/b.csv",
            "data/in/caf\u{e9}.csv",
        ]
    );
    // The file that Excel keeps beside an open workbook is passed over, and said.
    assert!(
        said.contains(
            "note: `data/in/~$open.csv` is not read: a name that begins with `~$` is the file Excel keeps beside a workbook that is open"
        ),
        "{said}"
    );
    assert!(!said.contains(".hidden"), "{said}");

    // `?` is one character, and a pattern may have several marks.
    let (table, _) = frame_of(&files, "import(\"data/in/?.csv\")");
    assert_eq!(
        files_in_order(&table),
        ["data/in/9.csv", "data/in/a.csv", "data/in/b.csv"]
    );
    let (table, _) = frame_of(&files, "import(\"data/in/?*.c?v\")");
    assert_eq!(files_in_order(&table).len(), 6);
    // A name that begins with a dot is found by a pattern that begins with one, and the
    // lock file by a pattern that names it.
    let (table, _) = frame_of(&files, "import(\"data/in/.*.csv\")");
    assert_eq!(files_in_order(&table), ["data/in/.hidden.csv"]);
    let (table, said) = frame_of(&files, "import(\"data/in/~$*.csv\")");
    assert_eq!(files_in_order(&table), ["data/in/~$open.csv"]);
    assert!(!said.contains("is not read"), "{said}");
    // A pattern with no folder is matched in the project folder itself.
    let top: Vec<(&str, &[u8])> = vec![("top_a.csv", one), ("top_b.csv", one)];
    let (table, _) = frame_of(&top, "import(\"top_?.csv\")");
    assert_eq!(files_in_order(&table), ["top_a.csv", "top_b.csv"]);
    // A folder is not a file of the pattern, whatever its name, and what it holds is not
    // looked at.
    let two: Vec<(&str, &[u8])> = vec![("data/two/a.csv", one), ("data/two/inner/b.csv", one)];
    let (table, _) = frame_of(&two, "import(\"data/two/*\")");
    assert_eq!(files_in_order(&table), ["data/two/a.csv"]);
    // Several lock files are said together.
    let locks: Vec<(&str, &[u8])> = vec![
        ("data/l/a.csv", one),
        ("data/l/~$a.csv", one),
        ("data/l/~$b.csv", one),
    ];
    let (table, said) = frame_of(&locks, "import(\"data/l/*.csv\")");
    assert_eq!(files_in_order(&table), ["data/l/a.csv"]);
    assert!(
        said.contains(
            "note: `data/l/~$a.csv` and `data/l/~$b.csv` are not read: a name that begins with `~$`"
        ),
        "{said}"
    );
    // The files that ship with Zeff are matched under their own name.
    let (table, _) = frame_of(&[], "import(\"zeff:sleep.??v\")");
    assert_eq!(files_in_order(&table), ["zeff:sleep.csv", "zeff:sleep.sav"]);
}

#[test]
fn a_list_is_read_in_its_own_order() {
    let files = sales();
    let (table, _) = frame_of(
        &files,
        "import([\"data/sales/mar.csv\", \"data/sales/jan.csv\", \"data/sales/feb.csv\"])",
    );
    assert_eq!(
        files_in_order(&table),
        [
            "data/sales/mar.csv",
            "data/sales/jan.csv",
            "data/sales/feb.csv"
        ]
    );
    // The variables stand in the order first met: those of the first file, then what the
    // later files add.
    let names: Vec<&str> = table.columns().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["file", "id", "sales", "bonus", "region"]);
    // A text column of paths is a list of them.
    let (from_column, _) = frame_of(
        &files,
        "import(frame(path = [\"data/sales/mar.csv\", \"data/sales/jan.csv\", \"data/sales/feb.csv\"]).values(path))",
    );
    assert!(from_column.clone().with_source("") == table.clone().with_source(""));
    // So is a column of categories, whose labels are the paths.
    let (from_categories, _) = frame_of(
        &files,
        "import(frame(path = [\"data/sales/mar.csv\", \"data/sales/jan.csv\", \"data/sales/feb.csv\"]).add(path = to(path, Category)).values(path))",
    );
    assert!(from_categories.with_source("") == table.clone().with_source(""));
    // A list of one file is still a stack: it has the variable `file`.
    let (one, said) = frame_of(&files, "import([\"data/sales/jan.csv\"])");
    assert_eq!(text_of(&one, "file"), ["data/sales/jan.csv"; 2]);
    assert!(
        said.contains("1 file stacked into 2 rows × 4 variables"),
        "{said}"
    );
}

#[test]
fn the_stack_is_the_frames_appended_under_the_variable_file() {
    let files = sales();
    let stacked = go(
        &files,
        "let d = import(\"data/sales/*.csv\").drop(file)\nprint(d)\nd.describe()\n",
    );
    assert_eq!(stacked.exit_code, 0, "{}", stacked.stderr);
    let by_hand = go(
        &files,
        "let d = import(\"data/sales/feb.csv\").append(import(\"data/sales/jan.csv\")).append(import(\"data/sales/mar.csv\"))\nprint(d)\nd.describe()\n",
    );
    assert_eq!(by_hand.exit_code, 0, "{}", by_hand.stderr);
    assert_eq!(stacked.stdout, by_hand.stdout);
    // The first variable is text, and holds the path as the script would write it.
    let (table, _) = frame_of(&files, "import(\"data/sales/*.csv\")");
    assert_eq!(table.columns().next().unwrap().0, "file");
    assert_eq!(table.column("file").unwrap().ty(), ColumnType::Str);
    assert_eq!(
        text_of(&table, "file"),
        [
            "data/sales/feb.csv",
            "data/sales/feb.csv",
            "data/sales/jan.csv",
            "data/sales/jan.csv",
            "data/sales/mar.csv",
            "data/sales/mar.csv"
        ]
    );
    // Whole numbers in two files and a decimal in one are decimals, and a variable of
    // whole numbers in every file stays whole.
    assert_eq!(table.column("sales").unwrap().ty(), ColumnType::Float);
    assert_eq!(table.column("id").unwrap().ty(), ColumnType::Int);
    assert_eq!(table.column("region").unwrap().n_missing(), 2);
    assert_eq!(table.column("bonus").unwrap().n_missing(), 4);
}

#[test]
fn a_file_with_no_row_gives_no_row_and_keeps_its_variables() {
    let files: Vec<(&str, &[u8])> = vec![
        ("data/a.csv", b"id,x\n1,2.5\n"),
        ("data/b.csv", b"id,x,only_here\n"),
        ("data/c.csv", b"id,x\n3,4\n"),
    ];
    let (table, said) = frame_of(&files, "import(\"data/?.csv\")");
    assert_eq!(table.rows(), 2);
    let names: Vec<&str> = table.columns().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["file", "id", "x", "only_here"]);
    assert_eq!(text_of(&table, "file"), ["data/a.csv", "data/c.csv"]);
    assert_eq!(table.column("x").unwrap().ty(), ColumnType::Float);
    assert!(said.contains("`data/b.csv` (CSV, 0 rows)"), "{said}");
    // Files with no row at all stack into a frame with none.
    let none: Vec<(&str, &[u8])> = vec![("data/a.csv", b"id,x\n"), ("data/b.csv", b"id,y\n")];
    let (table, _) = frame_of(&none, "import(\"data/?.csv\")");
    assert_eq!(table.rows(), 0);
    let names: Vec<&str> = table.columns().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["file", "id", "x", "y"]);
}

#[test]
fn files_of_several_formats_stand_in_one_call() {
    // The same twenty rows in six formats that ship with Zeff, three of them written at
    // steps 8 to 10 of this release. The JSON file keeps its records inside an object, which
    // `records:` names for that file alone.
    let call = "import([\"zeff:sleep.csv\", \"zeff:sleep.sav\", \"zeff:sleep.dta\", \"zeff:sleep.sas7bdat\", \"zeff:sleep.xpt\", \"zeff:sleep.json\"], records: \"rows\")";
    let (table, said) = frame_of(&[], call);
    assert_eq!(table.rows(), 120);
    let names: Vec<&str> = table.columns().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["file", "extra", "group", "id"]);
    assert!(
        said.contains(
            "6 files stacked into 120 rows × 4 variables, the first of them `file`: `zeff:sleep.csv` (CSV, 20 rows), `zeff:sleep.sav` (SPSS, 20 rows), `zeff:sleep.dta` (Stata, version 118, 20 rows), `zeff:sleep.sas7bdat` (SAS, 20 rows), `zeff:sleep.xpt` (SAS, 20 rows), `zeff:sleep.json` (JSON, 20 rows)"
        ),
        "{said}"
    );
    // Each file gives the same values, so each run of twenty rows is the first again.
    for name in ["extra", "group", "id"] {
        let column = table.column(name).unwrap();
        for row in 20..120 {
            assert_eq!(
                format!("{:?}", column.get(row).unwrap()),
                format!("{:?}", column.get(row % 20).unwrap()),
                "{name}, row {}",
                row + 1
            );
        }
    }
    assert_eq!(table.column("extra").unwrap().ty(), ColumnType::Float);
    // The value labels come from the files that carry them, and hold for every row.
    let labels = table
        .column("group")
        .unwrap()
        .metadata()
        .value_labels()
        .unwrap();
    assert_eq!(labels.len(), 2, "{labels:?}");
}

#[test]
fn an_option_of_one_format_is_given_to_the_files_of_that_format() {
    let files: Vec<(&str, &[u8])> = vec![
        ("data/a.txt", b"id|sales\n1|10\n"),
        ("data/b.json", b"{\"rows\": [{\"id\": 2, \"sales\": 20}]}"),
    ];
    // `delim:` is for the text file and `records:` for the JSON file. Each file alone
    // refuses the other's option.
    let (table, _) = frame_of(
        &files,
        "import([\"data/a.txt\", \"data/b.json\"], delim: \"|\", records: \"rows\")",
    );
    assert_eq!(table.rows(), 2);
    let names: Vec<&str> = table.columns().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["file", "id", "sales"]);
    for alone in [
        "import(\"data/a.txt\", delim: \"|\", records: \"rows\")\n",
        "import(\"data/b.json\", delim: \"|\", records: \"rows\")\n",
    ] {
        let ran = go(&files, alone);
        assert_eq!(ran.exit_code, 1, "{alone}");
        assert!(ran.stderr.contains("error[Z0401]"), "{}", ran.stderr);
    }
    // An option that no file of the call takes is refused, at the option.
    let ran = go(
        &files,
        "import([\"data/a.txt\", \"data/b.json\"], delim: \"|\", records: \"rows\", sheet: 2)\n",
    );
    assert_eq!(ran.exit_code, 1);
    assert!(
        ran.stderr
            .contains("error[Z0401]: `sheet:` applies to none of the 2 files"),
        "{}",
        ran.stderr
    );
    // A list of names is for the files whose reader takes one, and a file that carries its
    // own names keeps them. Alone, such a file refuses the list.
    let (table, _) = frame_of(
        &[("data/s.csv", b"a,b,c\n0.5,1,99\n")],
        "import([\"data/s.csv\", \"zeff:sleep.sav\"], names: [\"extra\", \"group\", \"id\"])",
    );
    let names: Vec<&str> = table.columns().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["file", "extra", "group", "id"]);
    assert_eq!(table.rows(), 21);
    let ran = go(
        &[],
        "import(\"zeff:sleep.sav\", names: [\"extra\", \"group\", \"id\"])\n",
    );
    assert_eq!(ran.exit_code, 1);
    assert!(ran.stderr.contains("error[Z0401]"), "{}", ran.stderr);
    // A cleaning option, which every reader takes, is given to every file.
    let codes: Vec<(&str, &[u8])> = vec![
        ("data/a.csv", b"id,sales\n1,-99\n"),
        ("data/b.tsv", b"id\tsales\n2\t-99\n3\t5\n"),
    ];
    let (table, _) = frame_of(&codes, "import(\"data/?.?sv\", na_values: [-99])");
    assert_eq!(table.column("sales").unwrap().n_missing(), 2);
    // `format:` names the format of every file of the call.
    let (table, _) = frame_of(
        &[
            ("data/a.dat", b"id,x\n1,2\n"),
            ("data/b.dat", b"id,x\n3,4\n"),
        ],
        "import(\"data/*.dat\", format: \"csv\")",
    );
    assert_eq!(table.rows(), 2);
}

#[test]
fn the_type_of_a_variable_is_said_by_the_files_that_have_values() {
    // Whole numbers with decimals are decimals, wherever the decimal stands.
    for order in [["a", "b", "c"], ["c", "b", "a"], ["b", "c", "a"]] {
        let files: Vec<(&str, &[u8])> = vec![
            ("data/a.csv", b"id,v\n1,1\n2,2\n"),
            ("data/b.csv", b"id,v\n3,\n4,\n"),
            ("data/c.csv", b"id,v\n5,2.5\n"),
        ];
        let paths: Vec<String> = order.iter().map(|n| format!("\"data/{n}.csv\"")).collect();
        let (table, _) = frame_of(&files, &format!("import([{}])", paths.join(", ")));
        let column = table.column("v").unwrap();
        assert_eq!(column.ty(), ColumnType::Float, "{order:?}");
        assert_eq!(column.n_missing(), 2, "{order:?}");
        let sum: f64 = (0..column.len())
            .filter_map(|row| match column.get(row).unwrap() {
                Cell::Float(v) => Some(v),
                _ => None,
            })
            .sum();
        assert_eq!(sum, 5.5, "{order:?}");
    }
    // A variable with no value in any file is text, as it is in each file alone.
    let empty: Vec<(&str, &[u8])> =
        vec![("data/a.csv", b"id,v\n1,\n"), ("data/b.csv", b"id,v\n2,\n")];
    let (table, _) = frame_of(&empty, "import(\"data/?.csv\")");
    assert_eq!(table.column("v").unwrap().ty(), ColumnType::Str);
    assert_eq!(table.column("v").unwrap().n_missing(), 2);
    // Text with values is text, and an empty file of whole numbers beside it is no clash:
    // only files with values are asked.
    let text: Vec<(&str, &[u8])> = vec![
        ("data/a.csv", b"id,v\n1,x\n"),
        ("data/b.csv", b"id,v\n2,\n"),
    ];
    let (table, _) = frame_of(&text, "import(\"data/?.csv\")");
    assert_eq!(text_of(&table, "v"), ["x", "NA"]);
    // Any two other types are refused, with the files of each, three named and the rest
    // counted.
    let clash: Vec<(&str, &[u8])> = vec![
        ("data/a.csv", b"v\n1\n"),
        ("data/b.csv", b"v\nx\n"),
        ("data/c.csv", b"v\n2\n"),
        ("data/d.csv", b"v\n3\n"),
        ("data/e.csv", b"v\n4\n"),
        ("data/f.csv", b"v\n2026-01-02\n"),
    ];
    let ran = go(&clash, "import(\"data/?.csv\")\n");
    assert_eq!(ran.exit_code, 1);
    assert!(
        ran.stderr.contains(
            "error[Z0609]: `v` is read as Int in `data/a.csv`, `data/c.csv`, `data/d.csv` and 1 more and as Str in `data/b.csv` and as Date in `data/f.csv`"
        ),
        "{}",
        ran.stderr
    );
    // A file says the type of a variable by one value. Text beside empty cells is text, and
    // is not passed over as a file with no value is.
    let ran = go(
        &[
            ("data/a.csv", b"id,v\n1,1\n"),
            ("data/b.csv", b"id,v\n2,x\n3,\n"),
        ],
        "import(\"data/?.csv\")\n",
    );
    assert_eq!(ran.exit_code, 1);
    assert!(
        ran.stderr
            .contains("`v` is read as Int in `data/a.csv` and as Str in `data/b.csv`"),
        "{}",
        ran.stderr
    );
    // A variable with a value in no file is of the type the first file gives it, and two
    // files cannot differ on it: here text in the delimited file, a number in Stata's.
    let none = "frame(id = [1, 2], v = [1.5, 2.5]).add(v = v + NA).save(\"n.dta\")\n";
    for (order, ty) in [
        ("[\"data/e.csv\", \"output/n.dta\"]", ColumnType::Str),
        ("[\"output/n.dta\", \"data/e.csv\"]", ColumnType::Float),
    ] {
        let ran = go(
            &[("data/e.csv", b"id,v\n3,\n")],
            &format!("{none}import({order}).save(\"stack.arrow\")\n"),
        );
        assert_eq!(ran.exit_code, 0, "{}", ran.stderr);
        let table = ran.table.unwrap();
        let v = table.column("v").unwrap();
        assert_eq!(v.ty(), ty, "{order}");
        assert_eq!((v.len(), v.n_missing()), (3, 3));
    }
    // A column of categories stacks with a column that has no value, whichever comes first,
    // and the rows of the file with no value are NA.
    let levels =
        "frame(id = [1, 2], g = [\"low\", \"high\"]).add(g = to(g, Category)).save(\"g.arrow\")\n";
    for (order, rows) in [
        (
            "[\"data/e.csv\", \"output/g.arrow\"]",
            [None, Some("low"), Some("high")],
        ),
        (
            "[\"output/g.arrow\", \"data/e.csv\"]",
            [Some("low"), Some("high"), None],
        ),
    ] {
        let ran = go(
            &[("data/e.csv", b"id,g\n3,\n")],
            &format!("{levels}import({order}).save(\"stack.arrow\")\n"),
        );
        assert_eq!(ran.exit_code, 0, "{}", ran.stderr);
        let table = ran.table.unwrap();
        let g = table.column("g").unwrap();
        assert_eq!(g.ty(), ColumnType::Category, "{order}");
        let said: Vec<Option<String>> = (0..3)
            .map(|row| match g.get(row) {
                Some(Cell::Category(level)) => Some(level.to_string()),
                _ => None,
            })
            .collect();
        let wanted: Vec<Option<String>> = rows.iter().map(|r| r.map(str::to_string)).collect();
        assert_eq!(said, wanted, "{order}");
    }
    // A yes / no variable and a number are two types as well.
    let ran = go(
        &[("data/a.csv", b"v\ntrue\n"), ("data/b.csv", b"v\n1\n")],
        "import(\"data/?.csv\")\n",
    );
    assert!(
        ran.stderr
            .contains("`v` is read as Bool in `data/a.csv` and as Int in `data/b.csv`"),
        "{}",
        ran.stderr
    );
}

#[test]
fn labels_are_kept_and_value_labels_put_together() {
    let setup = "let a = frame(id = [1, 2], sex = [0, 1]).label(sex, [0 => \"male\", 1 => \"female\"]).label(sex, \"Sex\")\n\
let b = frame(id = [3], sex = [2]).label(sex, [2 => \"other\", 1 => \"female\"]).label(sex, \"Sex of the respondent\")\n\
let c = frame(id = [4], sex = [1]).label(sex, [1 => \"woman\"]).label(id, \"Person\")\n\
a.save(\"a.dta\")\nb.save(\"b.sav\")\nc.save(\"c.dta\")\n";
    let ran = go(
        &[],
        &format!("{setup}import([\"output/a.dta\", \"output/b.sav\"]).save(\"stack.arrow\")\n"),
    );
    assert_eq!(ran.exit_code, 0, "{}", ran.stderr);
    let table = ran.table.unwrap();
    let sex = table.column("sex").unwrap();
    // The label of the first file that gives one, and a note of the other.
    assert_eq!(sex.metadata().get(MetadataKey::Label), Some("Sex"));
    assert!(
        ran.stderr.contains(
            "note: 1 variable is labelled otherwise in another file, and the label of the first file is kept: `sex` (\"Sex\" in `output/a.dta`, \"Sex of the respondent\" in `output/b.sav`)"
        ),
        "{}",
        ran.stderr
    );
    // The value labels of both files, those of the first file first. A code that both
    // label alike is one label.
    assert_eq!(
        sex.metadata().value_labels().unwrap(),
        [
            ("0".to_string(), "male".to_string()),
            ("1".to_string(), "female".to_string()),
            ("2".to_string(), "other".to_string())
        ]
    );
    // A third file that labels the variable in a third way adds nothing to the note.
    let ran = go(
        &[],
        &format!(
            "{setup}frame(id = [5], sex = [0]).label(sex, \"Gender\").save(\"e.dta\")\nlet d = import([\"output/a.dta\", \"output/b.sav\", \"output/e.dta\"])\n"
        ),
    );
    assert_eq!(ran.exit_code, 0, "{}", ran.stderr);
    assert_eq!(
        ran.stderr.matches("Sex of the respondent").count(),
        1,
        "{}",
        ran.stderr
    );
    assert!(!ran.stderr.contains("Gender"), "{}", ran.stderr);
    // Three variables are named with their labels, and the rest counted.
    let four = "let a = frame(p = [1], q = [1], r = [1], s = [1]).label(p, \"P\").label(q, \"Q\").label(r, \"R\").label(s, \"S\")\n\
let b = frame(p = [2], q = [2], r = [2], s = [2]).label(p, \"P2\").label(q, \"Q2\").label(r, \"R2\").label(s, \"S2\")\n\
a.save(\"a.dta\")\nb.save(\"b.dta\")\nlet d = import(\"output/?.dta\")\n";
    let ran = go(&[], four);
    assert_eq!(ran.exit_code, 0, "{}", ran.stderr);
    assert!(
        ran.stderr.contains(
            "note: 4 variables are labelled otherwise in another file, and the label of the first file is kept: `p` (\"P\" in `output/a.dta`, \"P2\" in `output/b.dta`), `q` (\"Q\" in `output/a.dta`, \"Q2\" in `output/b.dta`), `r` (\"R\" in `output/a.dta`, \"R2\" in `output/b.dta`), and 1 more (line 5)"
        ),
        "{}",
        ran.stderr
    );
    // A code that two files label in two ways is refused, with both.
    let ran = go(
        &[],
        &format!("{setup}import([\"output/b.sav\", \"output/c.dta\"])\n"),
    );
    assert_eq!(ran.exit_code, 1);
    assert!(ran.stderr.contains("error[Z0609]: the value 1 of `sex` is labelled \"female\" in `output/b.sav` and \"woman\" in `output/c.dta`"), "{}", ran.stderr);
    // A label that only a later file gives is kept, without a note.
    let unlabelled: &[u8] = b"id,sex\n9,1\n";
    let ran = go(
        &[("data/plain.csv", unlabelled)],
        &format!("{setup}import([\"data/plain.csv\", \"output/c.dta\"]).save(\"stack.arrow\")\n"),
    );
    assert_eq!(ran.exit_code, 0, "{}", ran.stderr);
    let table = ran.table.unwrap();
    assert_eq!(
        table
            .column("id")
            .unwrap()
            .metadata()
            .get(MetadataKey::Label),
        Some("Person")
    );
    assert_eq!(
        table
            .column("sex")
            .unwrap()
            .metadata()
            .value_labels()
            .unwrap(),
        [("1".to_string(), "woman".to_string())]
    );
    assert!(!ran.stderr.contains("labelled otherwise"), "{}", ran.stderr);
}

#[test]
fn the_levels_of_a_category_are_those_of_every_file() {
    let setup = "let a = frame(id = [1, 2], size = [\"small\", \"large\"]).add(size = to(size, Category))\n\
let b = frame(id = [3, 4], size = [\"medium\", \"small\"]).add(size = to(size, Category))\n\
a.save(\"a.arrow\")\nb.save(\"b.arrow\")\n";
    let ran = go(
        &[],
        &format!("{setup}import(\"output/?.arrow\").save(\"stack.arrow\")\n"),
    );
    assert_eq!(ran.exit_code, 0, "{}", ran.stderr);
    let table = ran.table.unwrap();
    let size = table.column("size").unwrap();
    assert_eq!(size.ty(), ColumnType::Category);
    assert_eq!(
        text_of(&table, "size"),
        ["small", "large", "medium", "small"]
    );
    // A category in one file and text in another are two types.
    let ran = go(
        &[("data/c.csv", b"id,size\n5,small\n")],
        &format!("{setup}import([\"output/a.arrow\", \"data/c.csv\"])\n"),
    );
    assert_eq!(ran.exit_code, 1);
    assert!(
        ran.stderr.contains(
            "error[Z0609]: `size` is read as Category in `output/a.arrow` and as Str in `data/c.csv`"
        ),
        "{}",
        ran.stderr
    );
}

#[test]
fn a_panel_that_every_file_declares_is_the_panel_of_the_stack() {
    let setup = "let a = frame(firm = [1, 2], year = [2020, 2020], v = [1.5, 2.5]).panel(unit: firm, time: year)\n\
let b = frame(firm = [1, 2], year = [2021, 2021], v = [3.5, 4.5]).panel(unit: firm, time: year)\n\
let c = frame(firm = [1, 2], year = [2022, 2022], v = [5.5, 6.5])\n\
let d = frame(firm = [1, 2], year = [2023, 2023], v = [7.5, 8.5]).panel(unit: year, time: firm)\n\
a.save(\"a.arrow\")\nb.save(\"b.arrow\")\nc.save(\"c.arrow\")\nd.save(\"d.arrow\")\n";
    let ran = go(&[], &format!("{setup}import(\"output/[ab].arrow\")\n"));
    // Brackets are no part of a pattern. They stand for themselves, so this names one
    // file, which is not there.
    assert!(
        ran.stderr
            .contains("error[Z0715]: no file `output/[ab].arrow` in the project"),
        "{}",
        ran.stderr
    );
    let ran = go(
        &[],
        &format!("{setup}import([\"output/a.arrow\", \"output/b.arrow\"]).save(\"stack.arrow\")\n"),
    );
    assert_eq!(ran.exit_code, 0, "{}", ran.stderr);
    assert_eq!(
        ran.table.unwrap().metadata().panel,
        Some(("firm".to_string(), "year".to_string()))
    );
    assert!(!ran.stderr.contains("dropped"), "{}", ran.stderr);
    // A file without the declaration, or with another, and the stack has none. The note
    // names the file that declares it and the first that does not agree.
    for (files, first, other) in [
        (
            "[\"output/a.arrow\", \"output/b.arrow\", \"output/c.arrow\"]",
            "a",
            "c",
        ),
        ("[\"output/c.arrow\", \"output/b.arrow\"]", "b", "c"),
        ("[\"output/a.arrow\", \"output/d.arrow\"]", "a", "d"),
    ] {
        let ran = go(
            &[],
            &format!("{setup}import({files}).save(\"stack.arrow\")\n"),
        );
        assert_eq!(ran.exit_code, 0, "{}", ran.stderr);
        assert_eq!(ran.table.unwrap().metadata().panel, None, "{files}");
        assert!(
            ran.stderr.contains(&format!(
                "note: the panel declaration `firm × year` of `output/{first}.arrow` dropped: `output/{other}.arrow` has no such declaration"
            )),
            "{files}: {}",
            ran.stderr
        );
    }
    // Files with no declaration say nothing of one.
    let ran = go(
        &[],
        &format!("{setup}import([\"output/c.arrow\"]).save(\"stack.arrow\")\n"),
    );
    assert!(!ran.stderr.contains("panel"), "{}", ran.stderr);
}

#[test]
fn columns_of_lists_stack_where_they_hold_the_same_kind_of_items() {
    let opaque = std::fs::read(zeff_testkit::root().join("tests/datasets/opaque.arrow")).unwrap();
    let files: Vec<(&str, &[u8])> =
        vec![("data/o/one.arrow", &opaque), ("data/o/two.arrow", &opaque)];
    let (alone, _) = frame_of(&files, "import(\"data/o/one.arrow\")");
    let (table, _) = frame_of(&files, "import(\"data/o/*.arrow\")");
    assert_eq!(table.rows(), 2 * alone.rows());
    for (name, column) in alone.columns() {
        let stacked = table.column(name).unwrap();
        assert_eq!(stacked.ty(), column.ty(), "{name}");
        for row in 0..table.rows() {
            assert_eq!(
                format!("{:?}", stacked.get(row).unwrap()),
                format!("{:?}", column.get(row % alone.rows()).unwrap()),
                "{name}, row {}",
                row + 1
            );
        }
    }
    // Lists of other items under one name are refused, as `append` refuses them.
    let r_frame =
        std::fs::read(zeff_testkit::root().join("tests/reference/r/arrow_files/r_frame.arrow"))
            .unwrap();
    let ran = go(
        &[("data/r_frame.arrow", &r_frame)],
        "import(\"data/opaque.arrow\").select([tags]).save(\"x.arrow\")\nimport(\"data/r_frame.arrow\").select([l]).rename(tags = l).save(\"y.arrow\")\nimport(\"output/?.arrow\")\n",
    );
    assert_eq!(ran.exit_code, 1);
    assert!(
        ran.stderr.contains("error[Z0609]: `tags` is a column of "),
        "{}",
        ran.stderr
    );
    assert!(
        ran.stderr
            .contains(" in the files, and they do not hold the same kind of items"),
        "{}",
        ran.stderr
    );
}

#[test]
fn the_frame_is_known_by_the_files_it_was_made_of() {
    let source = |files: &[(&str, &[u8])], call: &str| {
        frame_of(files, call).0.metadata().source.clone().unwrap()
    };
    let files = sales();
    let by_pattern = source(&files, "import(\"data/sales/*.csv\")");
    assert!(
        by_pattern.starts_with("data/sales/*.csv, 3 files blake3:"),
        "{by_pattern}"
    );
    assert_eq!(by_pattern, source(&files, "import(\"data/sales/*.csv\")"));
    // Another byte in one file, and the frame is another.
    let mut changed = sales();
    changed[1] = (
        "data/sales/feb.csv",
        b"id,sales,region\n3,30.5,north\n4,41,east\n",
    );
    assert_ne!(by_pattern, source(&changed, "import(\"data/sales/*.csv\")"));
    // So it is with one file more, and with the files in another order.
    let mut more = sales();
    more.push(("data/sales/apr.csv", b"id,sales\n7,70\n"));
    assert_ne!(by_pattern, source(&more, "import(\"data/sales/*.csv\")"));
    let listed = source(
        &files,
        "import([\"data/sales/feb.csv\", \"data/sales/jan.csv\", \"data/sales/mar.csv\"])",
    );
    assert!(
        listed.starts_with("a list of paths, 3 files blake3:"),
        "{listed}"
    );
    assert_eq!(
        listed.rsplit(' ').next(),
        by_pattern.rsplit(' ').next(),
        "the same files in the same order"
    );
    assert_ne!(
        listed,
        source(
            &files,
            "import([\"data/sales/jan.csv\", \"data/sales/feb.csv\", \"data/sales/mar.csv\"])"
        )
    );
}

#[test]
fn the_note_of_what_files_lack_names_up_to_three_files_and_twenty_variables() {
    // Six files. `x` is in all, `three` lacks in three, `four` in four, `one` is in one.
    let with: &[u8] = b"x,three,four\n1,2,3\n";
    let files: Vec<(&str, &[u8])> = vec![
        ("d/a.csv", b"x\n1\n"),
        ("d/b.csv", b"x\n1\n"),
        ("d/c.csv", b"x,three,one\n1,2,9\n"),
        ("d/d.csv", with),
        ("d/e.csv", with),
        ("d/f.csv", b"x\n1\n"),
    ];
    let (_, said) = frame_of(&files, "import(\"d/?.csv\")");
    assert!(
        said.contains(
            "note: a variable that a file lacks is NA in the rows of that file: `three` is not in `d/a.csv`, `d/b.csv` and `d/f.csv`, `one` is in `d/c.csv` alone, `four` is in 2 of the 6 files (line 1)"
        ),
        "{said}"
    );
    // Twenty variables are named, and the rest counted.
    let wide: String = (1..=23)
        .map(|i| format!("v{i:02}"))
        .collect::<Vec<_>>()
        .join(",");
    let row: String = vec!["1"; 23].join(",");
    let wide = format!("{wide}\n{row}\n");
    let files: Vec<(&str, &[u8])> = vec![("w/a.csv", b"v01\n1\n"), ("w/b.csv", wide.as_bytes())];
    let (_, said) = frame_of(&files, "import(\"w/?.csv\")");
    assert!(
        said.contains("`v21` is in `w/b.csv` alone, and 2 more (line 1)"),
        "{said}"
    );
    assert!(!said.contains("`v22`"), "{said}");
}

#[test]
fn a_warning_of_any_file_is_said() {
    // Each file is read as one column whose every value holds a space, which is a warning.
    let spaced: Vec<(String, Vec<u8>)> = (1..=23)
        .map(|i| {
            (
                format!("s/f{i:02}.csv"),
                format!("a b\n{i} 2\n").into_bytes(),
            )
        })
        .collect();
    let ran = go(&borrowed(&spaced), "let d = import(\"s/*.csv\")\n");
    assert_eq!(ran.exit_code, 0, "{}", ran.stderr);
    assert_eq!(
        ran.stderr.matches("warning[W0603]").count(),
        23,
        "{}",
        ran.stderr
    );
    assert!(
        ran.stderr.contains("warning[W0603]: `s/f23.csv`, "),
        "{}",
        ran.stderr
    );
    assert!(!ran.stderr.contains("not shown"), "{}", ran.stderr);
    // One note beyond the twenty is counted as one.
    let noted: Vec<(String, Vec<u8>)> = (1..=21)
        .map(|i| {
            (
                format!("w/f{i:02}.csv"),
                format!("id;v\n{i};1\n").into_bytes(),
            )
        })
        .collect();
    let ran = go(&borrowed(&noted), "let d = import(\"w/*.csv\")\n");
    assert!(
        ran.stderr.contains(
            "note: 1 more note of the files is not shown. A file read by itself says all of its own"
        ),
        "{}",
        ran.stderr
    );
}

/// `n` files of one row each in the folder `lots/`.
fn lots(n: usize) -> Vec<(String, Vec<u8>)> {
    (1..=n)
        .map(|i| {
            (
                format!("lots/f{i:04}.csv"),
                format!("n\n{i}\n").into_bytes(),
            )
        })
        .collect()
}

fn borrowed(files: &[(String, Vec<u8>)]) -> Vec<(&str, &[u8])> {
    files
        .iter()
        .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
        .collect()
}

#[test]
fn one_call_reads_at_most_a_thousand_files_unless_told_otherwise() {
    let files = lots(1_001);
    let files = borrowed(&files);
    // A thousand are read.
    let (table, said) = frame_of(&files[..1_000], "import(\"lots/*.csv\")");
    assert_eq!(table.rows(), 1_000);
    assert!(
        said.contains("`lots/f0020.csv` (CSV, 1 row), and 980 more (980 CSV, 980 rows)"),
        "{said}"
    );
    // One more is refused before a file is read, with the count and the way out.
    let ran = go(&files, "import(\"lots/*.csv\")\n");
    assert_eq!(ran.exit_code, 1);
    assert!(
        ran.stderr.contains(
            "error[Z0704]: `lots/*.csv` matches 1,001 files, and this `import` reads at most 1,000"
        ),
        "{}",
        ran.stderr
    );
    assert!(
        ran.stderr
            .contains("`max_files: 1001` lets the call read them all"),
        "{}",
        ran.stderr
    );
    let (table, _) = frame_of(&files, "import(\"lots/*.csv\", max_files: 1001)");
    assert_eq!(table.rows(), 1_001);
    let n = table.column("n").unwrap();
    assert_eq!(format!("{:?}", n.get(1_000).unwrap()), "Int(1001)");
    // The limit given is kept to the file, below the usual one as above it, for a list as
    // for a pattern.
    for (call, count) in [
        ("import(\"lots/f000?.csv\", max_files: 9)", Some(9)),
        ("import(\"lots/f000?.csv\", max_files: 8)", None),
        (
            "import([\"lots/f0001.csv\", \"lots/f0002.csv\"], max_files: 2)",
            Some(2),
        ),
        (
            "import([\"lots/f0001.csv\", \"lots/f0002.csv\"], max_files: 1)",
            None,
        ),
    ] {
        let ran = go(&files, &format!("{call}.save(\"stack.arrow\")\n"));
        match count {
            Some(rows) => assert_eq!(ran.table.unwrap().rows(), rows, "{call}"),
            None => assert!(
                ran.stderr.contains("error[Z0704]"),
                "{call}: {}",
                ran.stderr
            ),
        }
    }
    let ran = go(
        &files,
        "import([\"lots/f0001.csv\", \"lots/f0002.csv\"], max_files: 1)\n",
    );
    assert!(
        ran.stderr
            .contains("the list of paths names 2 files, and this `import` reads at most 1"),
        "{}",
        ran.stderr
    );
}

#[test]
fn the_note_lists_twenty_files_and_counts_the_rest_by_format() {
    let many: Vec<(String, Vec<u8>)> = (1..=25)
        .map(|i| {
            let (extension, mark) = if i > 22 { ("tsv", "\t") } else { ("csv", ",") };
            (
                format!("many/f{i:02}.{extension}"),
                format!("n{mark}v\n{i}{mark}0\n{i}{mark}1\n").into_bytes(),
            )
        })
        .collect();
    let (table, said) = frame_of(&borrowed(&many), "import(\"many/*\")");
    assert_eq!(table.rows(), 50);
    assert!(
        said.contains(
            "25 files stacked into 50 rows × 3 variables, the first of them `file`: `many/f01.csv` (CSV, 2 rows), "
        ),
        "{said}"
    );
    assert!(
        said.contains("`many/f20.csv` (CSV, 2 rows), and 5 more (2 CSV, 3 TSV, 10 rows)"),
        "{said}"
    );
    // Twenty files are listed whole, with no count after them.
    let (_, said) = frame_of(&borrowed(&many[..20]), "import(\"many/*\")");
    assert!(
        said.contains("`many/f20.csv` (CSV, 2 rows) (line 1)"),
        "{said}"
    );
}

#[test]
fn what_a_reader_says_of_its_file_is_said_under_the_files_name() {
    let files: Vec<(&str, &[u8])> = vec![
        ("data/a.csv", b"id;v\n1;NaN\n"),
        ("data/b.csv", b"id,v\n2,3.5\n"),
    ];
    let ran = go(&files, "let d = import(\"data/?.csv\")\n");
    assert_eq!(ran.exit_code, 0, "{}", ran.stderr);
    assert!(
        ran.stderr
            .contains("note: `data/a.csv`, delimiter `;` detected from the first line"),
        "{}",
        ran.stderr
    );
    assert!(
        ran.stderr
            .contains("note: `data/a.csv`, 1 value of v read as NA from NaN"),
        "{}",
        ran.stderr
    );
    assert!(
        !ran.stderr.contains("note: `data/b.csv`,"),
        "{}",
        ran.stderr
    );
    // A warning is said for every file, and the notes of the first files only, with a
    // count of the rest.
    let spaced: Vec<(String, Vec<u8>)> = (1..=30)
        .map(|i| {
            (
                format!("w/f{i:02}.csv"),
                format!("id;v\n{i};1\n").into_bytes(),
            )
        })
        .collect();
    let ran = go(&borrowed(&spaced), "let d = import(\"w/*.csv\")\n");
    assert_eq!(ran.exit_code, 0, "{}", ran.stderr);
    assert_eq!(ran.stderr.matches("delimiter `;` detected").count(), 20);
    assert!(
        ran.stderr.contains(
            "note: 10 more notes of the files are not shown. A file read by itself says all of its own"
        ),
        "{}",
        ran.stderr
    );
}

#[test]
fn a_file_that_fails_is_named_with_the_pattern_that_found_it() {
    let files: Vec<(&str, &[u8])> = vec![
        ("data/a.csv", b"id,v\n1,2\n"),
        ("data/b.csv", b"id,v\n1,2,3,4\n"),
    ];
    let ran = go(&files, "import(\"data/?.csv\")\n");
    assert_eq!(ran.exit_code, 1);
    assert!(ran.stderr.contains("data/b.csv"), "{}", ran.stderr);
    assert!(
        ran.stderr
            .contains("= help: `data/b.csv` is one of the 2 files that `data/?.csv` matches"),
        "{}",
        ran.stderr
    );
    // A list names its files itself, and nothing is added.
    let ran = go(&files, "import([\"data/a.csv\", \"data/b.csv\"])\n");
    assert_eq!(ran.exit_code, 1);
    assert!(!ran.stderr.contains("is one of the"), "{}", ran.stderr);
}

#[test]
fn every_message_of_many_files() {
    let mut files = sales();
    files.extend([
        ("data/t/text.csv", &b"id,sales\nA1,x\nA2,y\n"[..]),
        ("data/t/file.csv", &b"id,File\n9,a\n"[..]),
        ("data/t/case.csv", &b"ID,sales\n9,1\n"[..]),
        ("data/t/~$book.xlsx", &b"lock"[..]),
        ("data/t/book.csv", &b"id,sales\n9,1\n"[..]),
        ("data/empty/.keep", &b""[..]),
        ("data/bare/only.txt", &b"x"[..]),
        ("data/caps/Report.csv", &b"id\n1\n"[..]),
        ("data/folders/inner/x.csv", &b"id\n1\n"[..]),
    ]);
    let scripts = [
        "let d = import(\"data/sales/*.csv\")\nprint(d)\nd.describe()\n",
        "let d = import([\"data/sales/jan.csv\", \"data/sales/mar.csv\"])\nprint(d)\n",
        "let d = import([\"zeff:sleep.csv\", \"zeff:sleep.sav\", \"zeff:sleep.dta\"])\nd.describe()\nd.tail(2)\n",
        "let d = import(\"data/t/*book.*\")\nd.n_rows()\n",
        "import(\"data/sales/*.xlsx\")\n",
        "import(\"data/sales/*.CSV\")\n",
        "import(\"data/sales/J*.csv\")\n",
        "import(\"data/empty/*\")\n",
        "import(\"data/t/*.xlsx\")\n",
        "import(\"data/t/c?.csv\")\n",
        "import(\"data/bare/*.csv\")\n",
        "import(\"data/caps/r*.csv\")\n",
        "import(\"data/folders/*.csv\")\n",
        "import(frame(path = [\"data/sales/jan.csv\", NA]).values(path))\n",
        "import([\"zeff:sleep.sav\", \"zeff:sleep.dta\"], delim: \";\")\n",
        "import(\"nowhere/*.csv\")\n",
        "import(\"data/*/jan.csv\")\n",
        "import(\"../*.csv\")\n",
        "import(\"data/sales/jan.csv\", max_files: 3)\n",
        "import(\"data/sales/*.csv\", max_files: 2)\n",
        "import(\"data/sales/*.csv\", max_files: 0)\n",
        "import(\"data/sales/*.csv\", sheet: 2)\n",
        "import([\"data/sales/jan.csv\", \"data/t/text.csv\"])\n",
        "import([\"data/sales/jan.csv\", \"data/t/file.csv\"])\n",
        "import([\"data/sales/jan.csv\", \"data/t/case.csv\"])\n",
        "import([\"data/sales/jan.csv\", \"data/sales/jan.csv\"])\n",
        "import([\"data/sales/jan.csv\", \"data/sales/*.csv\"])\n",
        "import([\"data/sales/jan.csv\", \"data/sales/nope.csv\"])\n",
        "import([\"data/sales/jan.csv\", NA])\n",
        "import([])\n",
        "import([1, 2])\n",
        "import(frame(path = [1, 2]).values(path))\n",
        "import(\"zeff:sleep.*\")\n",
        "let a = frame(id = [1, 2], year = [2010, 2011])\nlet b = frame(id = [3], year = [\"2012\"])\na.append(b)\n",
        "frame(id = [1], d = [date(\"2020-01-01\")]).append(frame(id = [2], d = [\"2020-01-02\"]))\n",
    ];
    let mut out = String::new();
    for script in scripts {
        let ran = go(&files, script);
        out.push_str(&format!("{script}---\n{}{}\n", ran.stdout, ran.stderr));
    }
    insta::assert_snapshot!("every_message_of_many_files", out);
}

/// The number of cases of a property run: the usual number, multiplied by
/// `ZEFF_PROPERTY_MULTIPLIER` when the nightly job sets it (testing handbook, section 2.2).
fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(48)))]

    /// Files drawn with any of four variables, in any order, each variable whole numbers,
    /// decimals or empty in each file: the stack has the rows of every file in the order
    /// read, each value where its file has it and NA elsewhere, and the order of the
    /// variables is that in which the files first name them.
    #[test]
    fn a_stack_holds_each_value_of_each_file_where_its_file_has_it(
        drawn in proptest::collection::vec(
            (
                proptest::sample::subsequence(vec!["a", "b", "c", "d"], 1..=4).prop_shuffle(),
                proptest::collection::vec(proptest::collection::vec(prop_oneof![
                    Just(None),
                    (0i64..40).prop_map(|v| Some(v as f64)),
                    (0i64..40).prop_map(|v| Some(v as f64 + 0.5)),
                ], 4), 0..4),
            ),
            1..6,
        ),
        turned in any::<bool>(),
    ) {
        let mut files: Vec<(String, Vec<u8>)> = Vec::new();
        for (at, (names, rows)) in drawn.iter().enumerate() {
            let mut text = format!("{}\n", names.join(","));
            for row in rows {
                let cells: Vec<String> = row[..names.len()]
                    .iter()
                    .map(|cell| cell.map_or_else(String::new, |v| format!("{v}")))
                    .collect();
                // A line with one empty cell alone would be a blank line, which is skipped.
                text.push_str(&format!("{}\n", if cells.len() == 1 && cells[0].is_empty() { "NA".to_string() } else { cells.join(",") }));
            }
            files.push((format!("data/f{at}.csv"), text.into_bytes()));
        }
        let mut order: Vec<usize> = (0..files.len()).collect();
        if turned {
            order.reverse();
        }
        let paths: Vec<String> = order.iter().map(|at| format!("\"{}\"", files[*at].0)).collect();
        let ran = go(&borrowed(&files), &format!("import([{}]).save(\"stack.arrow\")\n", paths.join(", ")));
        prop_assert_eq!(ran.exit_code, 0, "{}", ran.stderr);
        let table = ran.table.unwrap();

        // The variables in the order first named.
        let mut expected: Vec<&str> = vec!["file"];
        for at in &order {
            for name in &drawn[*at].0 {
                if !expected.contains(name) {
                    expected.push(name);
                }
            }
        }
        let names: Vec<&str> = table.columns().map(|(name, _)| name.as_str()).collect();
        prop_assert_eq!(&names, &expected);

        // Each row, each variable.
        let mut row = 0;
        for at in &order {
            let (their_names, rows) = &drawn[*at];
            for values in rows {
                prop_assert_eq!(
                    format!("{:?}", table.column("file").unwrap().get(row).unwrap()),
                    format!("Str({:?})", files[*at].0)
                );
                for name in &expected[1..] {
                    let want = their_names
                        .iter()
                        .position(|theirs| theirs == name)
                        .and_then(|position| values[position]);
                    let got = match table.column(name).unwrap().get(row).unwrap() {
                        Cell::Na => None,
                        Cell::Int(v) => Some(v as f64),
                        Cell::Float(v) => Some(v),
                        other => panic!("{name}, row {row}: {other:?}"),
                    };
                    prop_assert_eq!(got, want, "{}, row {}", name, row + 1);
                }
                row += 1;
            }
        }
        prop_assert_eq!(table.rows(), row);
        // A variable is whole numbers only where no file gives it a decimal.
        for name in &expected[1..] {
            let mut values = Vec::new();
            for (their_names, rows) in &drawn {
                if let Some(position) = their_names.iter().position(|theirs| theirs == name) {
                    values.extend(rows.iter().filter_map(|row| row[position]));
                }
            }
            let ty = table.column(name).unwrap().ty();
            if values.is_empty() {
                prop_assert_eq!(ty, ColumnType::Str, "{}", name);
            } else if values.iter().all(|v| v.fract() == 0.0) {
                prop_assert_eq!(ty, ColumnType::Int, "{}", name);
            } else {
                prop_assert_eq!(ty, ColumnType::Float, "{}", name);
            }
        }
    }
}
