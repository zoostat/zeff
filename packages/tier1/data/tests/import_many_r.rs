//! Several delimited files stacked by one `import`, against R (testing handbook, section 1.1;
//! release 0.12.0, step 14a; open decision #421): the files of
//! `tests/reference/r/import_many.R`, read by a list of paths and by a pattern, give the
//! variables, the rows and every value that `readr::read_csv(files, id =)`,
//! `data.table::rbindlist(lapply(files, fread), fill = TRUE, idcol =)` and
//! `dplyr::bind_rows(.id =)` give. Every number is a short decimal that a double holds
//! exactly, so the comparison is exact.
//!
//! Two departures are named. R reads a whole number as a double in `readr` and as an integer
//! in `data.table`, and Zeff keeps a variable of whole numbers as Int. A variable that is a
//! number in one file and text in another is turned into text by `readr` and `data.table`
//! without a word. Zeff refuses it with the files of each type (Z0609), as `dplyr` refuses.

use serde_json::Value as Json;
use std::path::Path;
use zeff_columns::{ColumnType, Table, Value as Cell, read_arrow_file};
use zeff_testkit::{FileSystem, project, root, run_script};

/// The reference file of this file, as the validation record names it.
const REFERENCE: &str = "r/import_many.json";

fn r_reference() -> Json {
    let path = root().join("tests/reference/r/import_many.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

/// The names of the files of a set, in the order the R script read them.
fn files_of(reference: &Json, set: &str) -> Vec<String> {
    reference["files"][set]
        .as_array()
        .unwrap()
        .iter()
        .map(|name| name.as_str().unwrap().to_string())
        .collect()
}

/// How a script ended, and what it said.
struct Said {
    exit_code: i32,
    stderr: String,
}

/// A script run in a project that holds the files of the reference under `data/many/`, and
/// the frame it saved as `output/stack.arrow`, where it saved one.
fn run(script: &str) -> (Said, Option<Table>) {
    let (fs, project) = project();
    let folder = root().join("tests/reference/r/import_many");
    for entry in std::fs::read_dir(&folder).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().to_string_lossy().into_owned();
        fs.add_file(
            format!("/t/data/many/{name}"),
            std::fs::read(entry.path()).unwrap(),
        );
    }
    let outcome = run_script(&fs, &project, "scripts/main.zeff", script);
    let table = fs
        .read(Path::new("/t/output/stack.arrow"))
        .ok()
        .map(|bytes| read_arrow_file(&bytes).unwrap().table);
    (
        Said {
            exit_code: outcome.exit_code,
            stderr: outcome.output.stderr,
        },
        table,
    )
}

/// The call that reads the files of a set as a list of paths, in the order of R.
fn listed(files: &[String]) -> String {
    let paths: Vec<String> = files
        .iter()
        .map(|name| format!("\"data/many/{name}\""))
        .collect();
    format!("import([{}])", paths.join(", "))
}

/// A cell as the reference writes it: text as it is, a number in R's 15 digits, a date in
/// the ISO form, and a missing value as `NA`.
fn written(cell: Cell<'_>) -> String {
    match cell {
        Cell::Na => "NA".to_string(),
        Cell::Int(v) => v.to_string(),
        Cell::Float(v) => {
            // A short decimal: the shortest text that gives the number back, as R's
            // `%.15g` writes it.
            let text = format!("{v}");
            text.strip_suffix(".0").unwrap_or(&text).to_string()
        }
        Cell::Str(text) | Cell::Category(text) => text.to_string(),
        Cell::Date(days) => {
            let (year, month, day) = zeff_dates::civil_from_days(days);
            format!("{year:04}-{month:02}-{day:02}")
        }
        other => panic!("a cell the reference does not hold: {other:?}"),
    }
}

/// Holds a frame of Zeff to a frame of R as the script wrote it: the names in order, the
/// rows, and each value. `classes` gives, for each class of R, the types of Zeff that are
/// the same thing. The count of comparisons made.
fn agrees(what: &str, ours: &Table, theirs: &Json) -> usize {
    let mut compared = 0;
    let names: Vec<&str> = ours.columns().map(|(name, _)| name.as_str()).collect();
    let their_names: Vec<&str> = theirs["names"]
        .as_array()
        .unwrap()
        .iter()
        .map(|name| name.as_str().unwrap())
        .collect();
    assert_eq!(names, their_names, "{what}");
    compared += names.len();
    assert_eq!(
        ours.rows() as u64,
        theirs["rows"].as_u64().unwrap(),
        "{what}"
    );
    compared += 1;
    for (name, column) in ours.columns() {
        let class = theirs["classes"][name].as_str().unwrap();
        let fits = match class {
            "character" => column.ty() == ColumnType::Str,
            // R has one kind of number here, and Zeff keeps whole numbers as Int.
            "numeric" | "integer" => {
                matches!(column.ty(), ColumnType::Int | ColumnType::Float)
            }
            "Date" => column.ty() == ColumnType::Date,
            other => panic!("{what}, {name}: a class the comparison does not know, {other}"),
        };
        assert!(fits, "{what}, {name}: {:?} against {class}", column.ty());
        compared += 1;
        let values = theirs["values"][name].as_array().unwrap();
        assert_eq!(values.len(), column.len(), "{what}, {name}");
        for (row, want) in values.iter().enumerate() {
            let want = want.as_str().unwrap();
            let got = match column.get(row).unwrap() {
                // The variable `file` holds the path in the project, and R the name.
                Cell::Str(path) if name == "file" => {
                    path.strip_prefix("data/many/").unwrap().to_string()
                }
                cell => written(cell),
            };
            assert_eq!(got, want, "{what}, {name}, row {}", row + 1);
            compared += 1;
        }
    }
    compared
}

#[test]
fn files_with_the_same_variables_stack_as_the_three_routes_of_r_stack_them() {
    let reference = r_reference();
    let files = files_of(&reference, "same");
    let (outcome, table) = run(&format!("{}.save(\"stack.arrow\")\n", listed(&files)));
    assert_eq!(outcome.exit_code, 0, "{}", outcome.stderr);
    let table = table.unwrap();
    // Whole numbers in two files and a decimal in the third stack as decimals, and a
    // variable of whole numbers in every file stays one.
    assert_eq!(table.column("sales").unwrap().ty(), ColumnType::Float);
    assert_eq!(table.column("id").unwrap().ty(), ColumnType::Int);
    let mut compared = 0;
    for route in ["readr", "data_table", "dplyr"] {
        compared += agrees(route, &table, &reference["same"][route]);
    }
    // The pattern finds the same files, in the order of their names, which is R's order.
    let (outcome, by_pattern) = run("import(\"data/many/y20??.csv\").save(\"stack.arrow\")\n");
    assert_eq!(outcome.exit_code, 0, "{}", outcome.stderr);
    let by_pattern = by_pattern.unwrap();
    compared += agrees("the pattern", &by_pattern, &reference["same"]["readr"]);
    assert!(
        outcome.stderr.contains(
            "3 files stacked into 5 rows × 4 variables, the first of them `file`: `data/many/y2023.csv` (CSV, 2 rows), `data/many/y2024.csv` (CSV, 2 rows), `data/many/y2025.csv` (CSV, 1 row)"
        ),
        "{}",
        outcome.stderr
    );
    zeff_validation::check("import", REFERENCE, "y2023.csv, y2024.csv, y2025.csv").agreed(
        "three files with the same variables, whole numbers in two and a decimal in the third, read by a list and by a pattern: the names, the rows, the file of each row and every value as readr::read_csv(files, id =), data.table::rbindlist(idcol =) and dplyr::bind_rows(.id =) give them",
        compared,
    );
}

#[test]
fn files_whose_variables_differ_stack_as_rbindlist_and_bind_rows_fill_them() {
    let reference = r_reference();
    // `readr` reads only files whose names agree, so it is no route here.
    assert_eq!(reference["differing"]["readr_refuses"], Json::Bool(true));
    let files = files_of(&reference, "differing");
    let (outcome, table) = run(&format!("{}.save(\"stack.arrow\")\n", listed(&files)));
    assert_eq!(outcome.exit_code, 0, "{}", outcome.stderr);
    let table = table.unwrap();
    let mut compared = 0;
    for route in ["data_table", "dplyr"] {
        compared += agrees(route, &table, &reference["differing"][route]);
    }
    // The note names, for each variable that a file lacks, the files without it.
    assert!(
        outcome.stderr.contains(
            "a variable that a file lacks is NA in the rows of that file: `sales` is not in `data/many/b.csv`, `region` is not in `data/many/c.csv`, `bonus` is in `data/many/b.csv` alone, `extra` is in `data/many/c.csv` alone"
        ),
        "{}",
        outcome.stderr
    );
    zeff_validation::check("import", REFERENCE, "a.csv, b.csv, c.csv").agreed(
        "three files whose variables differ and stand in another order: the variables in the order first met, the rows, and every value, with NA where a file lacks the variable, as data.table::rbindlist(fill = TRUE, idcol =) and dplyr::bind_rows(.id =) give them",
        compared,
    );
}

#[test]
fn a_variable_with_no_value_in_one_file_takes_the_type_of_the_other() {
    let reference = r_reference();
    let files = files_of(&reference, "empty");
    let (outcome, table) = run(&format!("{}.save(\"stack.arrow\")\n", listed(&files)));
    assert_eq!(outcome.exit_code, 0, "{}", outcome.stderr);
    let table = table.unwrap();
    assert_eq!(table.column("score").unwrap().ty(), ColumnType::Float);
    assert_eq!(table.column("day").unwrap().ty(), ColumnType::Date);
    let mut compared = 0;
    for route in ["readr", "data_table", "dplyr"] {
        compared += agrees(route, &table, &reference["empty"][route]);
    }
    // The order of the files does not decide the type.
    let turned: Vec<String> = files.iter().rev().cloned().collect();
    let (outcome, table) = run(&format!("{}.save(\"stack.arrow\")\n", listed(&turned)));
    assert_eq!(outcome.exit_code, 0, "{}", outcome.stderr);
    let table = table.unwrap();
    assert_eq!(table.column("score").unwrap().ty(), ColumnType::Float);
    assert_eq!(table.column("day").unwrap().ty(), ColumnType::Date);
    assert_eq!(table.column("score").unwrap().n_missing(), 2);
    compared += 3;
    zeff_validation::check("import", REFERENCE, "e1.csv, e2.csv").agreed(
        "a variable with no value in one file, and numbers or dates in the other: the type of the other file and every value, as readr, data.table and dplyr give them, whichever file is read first",
        compared,
    );
}

#[test]
fn a_number_in_one_file_and_text_in_another_is_refused_where_r_makes_text() {
    let reference = r_reference();
    // What R does: two routes make text of the numbers without a word, and one refuses.
    for route in ["readr", "data_table"] {
        assert_eq!(reference["clash"][route]["classes"]["code"], "character");
        assert_eq!(reference["clash"][route]["values"]["code"][0], "7");
    }
    assert_eq!(reference["clash"]["dplyr_refuses"], Json::Bool(true));
    let files = files_of(&reference, "clash");
    let (outcome, table) = run(&format!("{}.save(\"stack.arrow\")\n", listed(&files)));
    assert_eq!(outcome.exit_code, 1);
    assert!(table.is_none());
    assert!(
        outcome.stderr.contains(
            "error[Z0609]: `code` is read as Int in `data/many/t1.csv` and as Str in `data/many/t2.csv`"
        ),
        "{}",
        outcome.stderr
    );
    // The way out the message gives reads the files as the two routes of R read them.
    let call = listed(&files).replace(")", ", types: {code: Str})");
    let (outcome, table) = run(&format!("{call}.save(\"stack.arrow\")\n"));
    assert_eq!(outcome.exit_code, 0, "{}", outcome.stderr);
    let table = table.unwrap();
    let mut compared = 0;
    for route in ["readr", "data_table"] {
        compared += agrees(route, &table, &reference["clash"][route]);
    }
    let record = zeff_validation::check("import", REFERENCE, "t1.csv, t2.csv");
    record.edge(
        "a variable that is a number in one file and text in the other: readr and data.table make text of it without a word, dplyr::bind_rows refuses",
        "Z0609, naming the variable and the files of each type",
    );
    record.agreed(
        "the same files with `types: {code: Str}`, as readr and data.table read them",
        compared,
    );
}
