//! Arrow files and opaque columns (release 0.11.0, step 18; Language Reference, sections 6.1
//! and 4.3; testing handbook, section 1.1, "Storage round trips" and "Edge-case datasets").
//!
//! - Every frame of the suite, saved as an Arrow file and imported, comes back the same: the
//!   values, the types, the labels, the categories with their order, and the panel.
//! - The opaque edge-case dataset through every row verb, which keeps its columns, and through
//!   the other functions, which refuse them with a type error.
//! - Every message `import` and `save` can give for an Arrow file.
//!
//! What R's `arrow` reads and writes is in `arrow_r.rs`.

use std::path::Path;
use zeff_columns::{Table, read_arrow_file, write_ipc};
use zeff_data::arrow::{ArrowFile, REFERENCE_ENGINE, arrow_bytes, opaque_edge, sample};
use zeff_data::reader::{Place, ReadOptions, Reader};
use zeff_diagnostics::Span;
use zeff_testkit::{FileSystem, project, reference, root, run, run_script, run_with};

/// A file R wrote, from `tests/reference/r/arrow_files/`.
fn r_file(name: &str) -> Vec<u8> {
    let path = root().join("tests/reference/r/arrow_files").join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The table of an Arrow file, with the `source` key put aside: `import` fills it with the
/// path and the hash of the file read, which is the one thing a round trip changes.
fn table_of(bytes: &[u8]) -> Table {
    read_arrow_file(bytes)
        .unwrap_or_else(|e| panic!("{e}"))
        .table
        .with_source("")
}

/// Runs `first.save("a.arrow")`, imports the file and saves it again, and holds the two frames
/// to each other: equal as tables, and the same bytes in the engine's own layout, which carry
/// every value, every metadata key and the panel.
fn comes_back_the_same(what: &str, first: &str) {
    let (fs, project) = project();
    let script =
        format!("{first}.save(\"a.arrow\")\nimport(\"output/a.arrow\").save(\"b.arrow\")\n");
    let outcome = run_script(&fs, &project, "scripts/main.zeff", &script);
    assert_eq!(outcome.exit_code, 0, "{what}: {}", outcome.output.stderr);
    let read = |name: &str| {
        fs.read(Path::new(&format!("/t/output/{name}")))
            .unwrap_or_else(|_| panic!("{what}: {name} was not written"))
    };
    let (a, b) = (table_of(&read("a.arrow")), table_of(&read("b.arrow")));
    assert!(a == b, "{what}: the frame came back changed");
    assert_eq!(write_ipc(&a).unwrap(), write_ipc(&b).unwrap(), "{what}");
    assert_eq!(a.metadata().panel, b.metadata().panel, "{what}");
}

#[test]
fn every_frame_of_the_suite_comes_back_the_same() {
    // The datasets of the reference, each read with its own options, and the other files of
    // `tests/datasets/` that `import` reads as they are.
    let reference = reference();
    let mut seen = Vec::new();
    for (name, dataset) in &reference.datasets {
        comes_back_the_same(name, &dataset.import_call(""));
        seen.push(dataset.script_path());
    }
    let mut others = 0;
    let folder = root().join("tests/datasets");
    let mut files: Vec<String> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|file| file.ends_with(".csv") || file.ends_with(".arrow"))
        .collect();
    files.sort();
    for file in files {
        let path = format!("data/{file}");
        if seen.contains(&path) {
            continue;
        }
        let call = format!("import(\"{path}\")");
        // A file `import` refuses as it stands is another test's; the others must come back.
        if run(&format!("{call}\n")).exit_code == 0 {
            comes_back_the_same(&file, &call);
            others += 1;
        }
    }
    assert!(
        seen.len() >= 12 && others >= 6,
        "{} and {others}",
        seen.len()
    );

    // The shipped datasets, which carry labels, units, value labels and categories.
    for name in ["wages", "firms", "sleep", "staff", "engagement"] {
        comes_back_the_same(name, &format!("dataset({name})"));
    }
    // A declared panel, a label added in the script, an ordered category, and no rows.
    comes_back_the_same("a panel", "dataset(sleep).panel(id, group)");
    comes_back_the_same(
        "a label and a category",
        "dataset(wages).label(wage, \"Hourly wage, in dollars\").add(band = category(to(educ, Str)))",
    );
    comes_back_the_same("no rows", "dataset(wages).head(0)");
    comes_back_the_same(
        "a column with every value missing",
        "frame(x = [1.5, 2.5]).add(y = to(NA, Float), z = to(NA, Str))",
    );
}

#[test]
fn the_sample_of_every_type_and_the_opaque_dataset_come_back_the_same() {
    let place = Place {
        path: "data/f.arrow",
        span: Span::new(0, 0),
        file: "scripts/main.zeff",
    };
    for (what, table) in [("sample", sample()), ("opaque", opaque_edge())] {
        let bytes = arrow_bytes(&table, REFERENCE_ENGINE).unwrap();
        // Written again, the same bytes.
        assert_eq!(
            arrow_bytes(&table, REFERENCE_ENGINE).unwrap(),
            bytes,
            "{what}"
        );
        let read = ArrowFile
            .read(&bytes, &ReadOptions::default(), &place)
            .unwrap_or_else(|d| panic!("{what}: {}", d.message));
        assert!(read.table == table, "{what}: the frame came back changed");
        assert!(read.messages.is_empty(), "{what}: {:?}", read.messages);
        assert_eq!(read.table.metadata(), table.metadata(), "{what}");
        // The hash of a frame is that of these bytes (Engine Specification, section 8.4).
        assert_eq!(
            write_ipc(&read.table).unwrap(),
            write_ipc(&table).unwrap(),
            "{what}"
        );
        for ((name, column), (_, back)) in table.columns().zip(read.table.columns()) {
            assert_eq!(column.ty(), back.ty(), "{what}, {name}");
            assert_eq!(column.is_ordered(), back.is_ordered(), "{what}, {name}");
            assert_eq!(column.contrast(), back.contrast(), "{what}, {name}");
        }
    }
    zeff_validation::check("save", zeff_validation::STORED, "edge cases").edge(
        "an Arrow file of every type, with labels, an ordered category, a panel and opaque columns",
        "imported again, the same frame: every value, type, metadata key and the panel",
    );
}

#[test]
fn the_row_verbs_keep_the_opaque_columns() {
    let outcome = run(r#"let d = import("data/opaque.arrow")
d
d.describe()
d.where(score > 1)
d.sort(score, desc: true)
d.select([id, tags, blob])
d.drop(info)
d.rename(labels = tags).variables()
d.head(2)
d.tail(2)
d.sample(n: 3, seed: 1)
d.append(d.head(2)).tail(3)
d.append(d.select([id])).tail(2)
d.select([id]).append(d).head(2)
d.merge(d.select([id, score]).rename(s2 = score), on: id, relation: one_to_one)
d.select([id, tags]).merge(d.select([id, blob]).where(id > 4), on: id, join: full)
d.distinct(id..blob)
d.distinct(tags)
d.distinct(info)
d.distinct(blob)
d.duplicates(tags)
d.add(copy = tags).variables()
d["blob"]
equal(d["tags"], d["tags"])
equal(d["tags"], d.sort(score)["tags"])
equal(d["tags"], d["blob"])
equal(d.head(2)["info"], d.head(2).sort(id)["info"])
"#);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    insta::assert_snapshot!(format!(
        "{}--- stderr ---\n{}",
        outcome.output.stdout, outcome.output.stderr
    ));
}

/// The calls that an opaque column must stop: one for each kind of place a variable goes.
const REFUSED: &[&str] = &[
    // The reducers and the statistics of a variable.
    "d.mean(tags)",
    "d.sum(blob)",
    "d.median(info)",
    "d.sd(tags)",
    "d.variance(tags)",
    "d.min(blob)",
    "d.max(blob)",
    "d.quantile(tags, 0.5)",
    "d.summary(tags)",
    "d.aggregate(n = n_distinct(tags), by: group)",
    "d.tabulate(tags)",
    "d.tabulate([group, info])",
    // Keys, groups and weights.
    "d.sort(tags)",
    "d.mean(score, by: tags)",
    "d.aggregate(m = mean(score), by: blob)",
    "d.mean(score, weights: blob)",
    "d.merge(d, on: tags)",
    "d.panel(tags, id)",
    "d.panel(id, info)",
    // Operators and the functions of values.
    "d.add(x = tags + 1)",
    "d.add(x = blob == blob)",
    "d.add(x = log(tags))",
    "d.add(x = upper(info))",
    "d.add(x = year(blob))",
    "d.add(x = to(tags, Str))",
    "d.add(x = category(tags))",
    "d.add(x = rank(tags))",
    "d.head(5).panel(group, id).add(x = lag(tags))",
    "d.head(5).panel(group, id).add(x = diff(blob))",
    "d.add(x = running(blob, stat: sum))",
    "d.where(is_missing(tags))",
    "d.where(tags)",
    "d.update(tags = 1)",
    "d.recode(tags, [NA => 0])",
    "d.add(x = bin(tags, n: 3))",
    "d.add(x = fill_missing(blob, value: 0))",
    "d.add(x = fill_missing(tags, method: forward))",
    // One value taken out of a column.
    "d[\"tags\"][1]",
    "first(d[\"tags\"])",
    "d.aggregate(t = last(blob))",
    "d.aggregate(t = first(tags), by: group)",
    "d.add(x = tags, by: group)",
    "to(d[\"info\"], List)",
    // Reshaping.
    "d.add(v_2 = tags).rename(v_1 = tags).to_long(\"v_\", id: id, names_to: \"k\", values_to: \"v\")",
    "d.to_wide(tags, id: id, names_from: group)",
    "d.to_wide(score, id: id, names_from: blob)",
    "d.to_wide(score, id: tags, names_from: group)",
    // Tests and models.
    "d.t_test(tags)",
    "d.t_test(score, group: info)",
    "d.correlation([score, tags])",
    "d.chi2_test(group, tags)",
    "d.reg(score ~ tags)",
    "d.reg(tags ~ score)",
    "d.reg(score ~ id, cluster: blob)",
    "d.reg(score ~ id, fe: tags)",
    "d.glm(tags ~ score, family: binomial)",
    // Plots.
    "d.histogram(tags)",
    "d.scatter(score, blob)",
    "d.boxplot(score, by: info)",
    "d.scatter(score, id, by: tags)",
    "d.plot(x: score, y: id).points().facet(rows: blob)",
    "d.plot(x: score, y: id, color: tags).points()",
    // Files that cannot hold one.
    "d.save(\"o.csv\")",
    "d.save(\"o.tsv\")",
    "d.select([id, blob]).save(\"o.csv\", codes: true)",
];

#[test]
fn every_other_function_refuses_an_opaque_column() {
    let mut shown = String::new();
    let mut wrong = Vec::new();
    for call in REFUSED {
        let outcome = run(&format!("let d = import(\"data/opaque.arrow\")\n{call}\n"));
        let title = outcome
            .output
            .stderr
            .lines()
            .find(|line| line.starts_with("error["))
            .unwrap_or("(not refused)");
        // A refusal is an error of the script, never a failure of the engine, and nothing
        // is printed before it.
        if outcome.exit_code != 1 || title.contains("Z9001") || !outcome.output.stdout.is_empty() {
            wrong.push(format!("{call}: exit {}, {title}", outcome.exit_code));
        }
        shown.push_str(&format!("{call}\n    {title}\n"));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    insta::assert_snapshot!(shown);
    zeff_validation::check("import", zeff_validation::STORED, "edge cases").edge(
        "a List, a Record and a Bytes column given to a reducer, a key, an operator, a model, a plot and a text file",
        "each of 65 calls refused with a type error naming the variable, and the row verbs keep the columns",
    );
}

#[test]
fn save_to_a_text_file_names_the_opaque_column_and_arrow_keeps_it() {
    let outcome = run("let d = import(\"data/opaque.arrow\")\nd.save(\"o.csv\")\n");
    assert_eq!(outcome.exit_code, 1);
    assert!(
        outcome
            .output
            .stderr
            .contains("`tags` is a column of List that a text file cannot hold"),
        "{}",
        outcome.output.stderr
    );
    assert!(
        outcome.output.stderr.contains(
            "`drop(tags)` before saving, or save as `.parquet` or `.arrow`, which keep every type"
        ),
        "{}",
        outcome.output.stderr
    );
    // With the opaque columns dropped the text file is written.
    let outcome = run(
        "let d = import(\"data/opaque.arrow\")\nd.drop([tags, info, blob]).save(\"o.csv\")\nimport(\"output/o.csv\").n_cols()\n",
    );
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert_eq!(outcome.output.stdout, "3\n");
}

#[test]
fn feather_is_arrow_and_the_format_can_be_named() {
    // `.feather` is read and written as `.arrow`; `format:` names it for any other ending.
    let outcome = run(r#"let d = dataset(wages).head(3)
d.save("w.feather")
d.save("w.bin", format: "arrow")
d.save("w2.bin", format: "feather")
import("output/w.feather").n_rows()
import("output/w.bin", format: "arrow").n_cols()
import("output/w2.bin", format: "feather").n_cols()
import("output/w.bin").n_cols()
"#);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert_eq!(outcome.output.stdout, "3\n11\n11\n11\n");
}

#[test]
fn a_panel_and_its_new_names_come_through_a_file() {
    // The panel declared before the save is in force after the import, with no call to
    // `panel`, and `names: snake` renames its two variables with the columns.
    let outcome = run(
        r#"let p = frame(`Firm ID` = [1, 1, 2, 2], Year = [2001, 2002, 2001, 2002], y = [1.0, 2.0, 5.0, 7.0]).panel(`Firm ID`, Year)
p.save("p.arrow")
let q = import("output/p.arrow")
q.add(dy = diff(y))
let r = import("output/p.arrow", names: snake)
r.add(ly = lag(y))
"#,
    );
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    insta::assert_snapshot!(format!(
        "{}--- stderr ---\n{}",
        outcome.output.stdout, outcome.output.stderr
    ));
}

#[test]
fn every_message_of_an_arrow_file() {
    let frame = r_file("r_frame.arrow");
    let cut = &frame[..frame.len() / 2];
    let files: Vec<(&str, Vec<u8>)> = vec![
        ("data/r_frame.arrow", frame.clone()),
        ("data/r_frame.arrows", r_file("r_frame.arrows")),
        ("data/r_types.arrow", r_file("r_types.arrow")),
        ("data/r_fine.arrow", r_file("r_fine.arrow")),
        ("data/r_zstd.arrow", r_file("r_frame_zstd.arrow")),
        ("data/r_old.feather", r_file("r_feather1.feather")),
        ("data/r_beyond.arrow", r_file("r_beyond.arrow")),
        ("data/r_no_type.arrow", r_file("r_no_type.arrow")),
        ("data/r_repeated.arrow", r_file("r_repeated.arrow")),
        ("data/cut.arrow", cut.to_vec()),
        ("data/text.arrow", b"x,y\n1,2\n".to_vec()),
        ("data/renamed.csv", frame.clone()),
        ("data/empty.arrow", Vec::new()),
    ];
    let files: Vec<(&str, &[u8])> = files.iter().map(|(p, b)| (*p, b.as_slice())).collect();
    let cases = [
        ("read_with_its_notes", "import(\"data/r_frame.arrow\")\n"),
        (
            "a_stream_known_by_its_first_bytes",
            "import(\"data/r_frame.arrows\").n_rows()\n",
        ),
        ("types_with_their_notes", "import(\"data/r_types.arrow\")\n"),
        (
            "finer_than_a_microsecond",
            "import(\"data/r_fine.arrow\")\n",
        ),
        (
            "packed_with_zstd",
            "import(\"data/r_zstd.arrow\").n_rows()\n",
        ),
        ("feather_version_1", "import(\"data/r_old.feather\")\n"),
        ("beyond_an_int", "import(\"data/r_beyond.arrow\")\n"),
        ("no_type_for_it", "import(\"data/r_no_type.arrow\")\n"),
        ("a_repeated_name", "import(\"data/r_repeated.arrow\")\n"),
        ("cut_short", "import(\"data/cut.arrow\")\n"),
        ("text_named_arrow", "import(\"data/text.arrow\")\n"),
        (
            "text_given_as_arrow",
            "import(\"data/wages.csv\", format: \"arrow\")\n",
        ),
        ("arrow_named_csv", "import(\"data/renamed.csv\").n_rows()\n"),
        (
            "arrow_given_as_csv",
            "import(\"data/r_frame.arrow\", format: \"csv\")\n",
        ),
        ("an_empty_file", "import(\"data/empty.arrow\")\n"),
        (
            "an_option_of_text_files",
            "import(\"data/r_frame.arrow\", delim: \";\")\n",
        ),
        (
            "a_cleaning_option_not_applied",
            "import(\"data/r_frame.arrow\", na_values: [\"NA\"])\n",
        ),
        (
            "types_not_applied",
            "import(\"data/r_frame.arrow\", types: {i: Float})\n",
        ),
        (
            "append_of_lists_of_other_items",
            "let d = import(\"data/opaque.arrow\").select([tags])\nlet e = import(\"data/r_frame.arrow\").select([l]).rename(tags = l)\nd.append(e)\n",
        ),
        (
            "save_with_bom",
            "dataset(wages).save(\"w.arrow\", bom: true)\n",
        ),
        (
            "save_with_codes",
            "dataset(wages).save(\"w.feather\", codes: true)\n",
        ),
        (
            "saved_and_read_with_what_it_carries",
            "dataset(sleep).panel(id, group).save(\"f.arrow\")\nimport(\"output/f.arrow\").n_rows()\n",
        ),
    ];
    let mut shown = String::new();
    for (name, script) in cases {
        let outcome = run_with(&files, script);
        shown.push_str(&format!(
            "=== {name} (exit {}) ===\n{}--- stderr ---\n{}\n",
            outcome.exit_code, outcome.output.stdout, outcome.output.stderr
        ));
    }
    insta::assert_snapshot!(shown);
}

#[test]
fn times_finer_than_a_microsecond_are_cut_and_never_rounded() {
    // One nanosecond before 1970 lies in the last microsecond of 1969: the digits past the
    // sixth are cut, as they are for a time after 1970, and the instant never moves forward.
    let place = Place {
        path: "data/r_fine.arrow",
        span: Span::new(0, 0),
        file: "scripts/main.zeff",
    };
    let read = ArrowFile
        .read(&r_file("r_fine.arrow"), &ReadOptions::default(), &place)
        .unwrap_or_else(|d| panic!("{}", d.message));
    let at: Vec<Option<i64>> = read
        .table
        .column("at")
        .unwrap()
        .as_datetimes()
        .unwrap()
        .collect();
    assert_eq!(at, [Some(1_706_693_400_123_456), None, Some(-1)]);
    assert_eq!(
        read.messages[0].message,
        "2 values of at finer than a microsecond were cut to the microsecond"
    );
    zeff_validation::check("import", zeff_validation::STORED, "edge cases").edge(
        "an Arrow file of times in nanoseconds, one of them a nanosecond before 1970",
        "each cut to the microsecond it lies in, with a note of how many",
    );
}
