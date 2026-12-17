//! Parquet files through `import` (release 0.11.0, step 19; Language Reference, section 6.1):
//! every message a Parquet file can meet, `columns:` on a Parquet and on an Arrow file, and
//! what `columns:` does to a panel. The values read are held to R's in `parquet_r.rs`, and
//! the reader's own cases are in the kernel, `kernel/zeff-columns/tests/parquet_files.rs`.

use zeff_testkit::{root, run_with};

/// A file R wrote, from `tests/reference/r/`.
fn r_file(folder: &str, name: &str) -> Vec<u8> {
    let path = root().join("tests/reference/r").join(folder).join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn parquet(name: &str) -> Vec<u8> {
    r_file("parquet_files", name)
}

/// Runs each script on a project holding the files, and shows what each printed.
fn shown(files: &[(&str, Vec<u8>)], cases: &[(&str, &str)]) -> String {
    let files: Vec<(&str, &[u8])> = files.iter().map(|(p, b)| (*p, b.as_slice())).collect();
    let mut shown = String::new();
    for (name, script) in cases {
        let outcome = run_with(&files, script);
        shown.push_str(&format!(
            "=== {name} (exit {}) ===\n{}--- stderr ---\n{}\n",
            outcome.exit_code, outcome.output.stdout, outcome.output.stderr
        ));
    }
    shown
}

#[test]
fn every_message_of_a_parquet_file() {
    let frame = parquet("r_frame_snappy.parquet");
    let cut = frame[..frame.len() / 2].to_vec();
    let mut no_end = frame.clone();
    no_end.truncate(frame.len() - 3);
    let files = vec![
        ("data/r_frame.parquet", frame.clone()),
        ("data/r_zstd.parquet", parquet("r_frame_zstd.parquet")),
        ("data/r_gzip.parquet", parquet("r_frame_gzip.parquet")),
        ("data/r_lz4.parquet", parquet("r_frame_lz4.parquet")),
        ("data/r_plain.pq", parquet("r_frame_plain.parquet")),
        ("data/r_types.parquet", parquet("r_types.parquet")),
        (
            "data/r_levels.parquet",
            parquet("r_frame_no_dictionary.parquet"),
        ),
        ("data/r_nested.parquet", parquet("r_nested.parquet")),
        ("data/r_no_rows.parquet", parquet("r_no_rows.parquet")),
        ("data/r_fine.parquet", parquet("r_fine.parquet")),
        ("data/r_beyond.parquet", parquet("r_beyond.parquet")),
        ("data/r_no_type.parquet", parquet("r_no_type.parquet")),
        ("data/cut.parquet", cut),
        ("data/no_end.parquet", no_end),
        ("data/text.parquet", b"x,y\n1,2\n".to_vec()),
        ("data/renamed.csv", frame.clone()),
        ("data/empty.parquet", Vec::new()),
        (
            "data/locked.parquet",
            b"PARE\x08\0\0\0rest\x04\0\0\0PARE".to_vec(),
        ),
    ];
    let cases = [
        ("read_with_its_notes", "import(\"data/r_frame.parquet\")\n"),
        (
            "packed_with_zstd",
            "import(\"data/r_zstd.parquet\").n_rows()\n",
        ),
        (
            "packed_with_gzip",
            "import(\"data/r_gzip.parquet\").n_rows()\n",
        ),
        (
            "packed_with_lz4",
            "import(\"data/r_lz4.parquet\").n_rows()\n",
        ),
        ("the_short_ending", "import(\"data/r_plain.pq\").n_cols()\n"),
        (
            "types_with_their_notes",
            "import(\"data/r_types.parquet\")\n",
        ),
        (
            "a_file_that_keeps_no_levels",
            "import(\"data/r_levels.parquet\").select([f, o]).describe()\n",
        ),
        ("nested_columns", "import(\"data/r_nested.parquet\")\n"),
        ("no_rows", "import(\"data/r_no_rows.parquet\")\n"),
        (
            "finer_than_a_microsecond",
            "import(\"data/r_fine.parquet\")\n",
        ),
        (
            "some_columns_in_the_order_asked",
            "import(\"data/r_frame.parquet\", columns: [raw, i, o])\n",
        ),
        (
            "a_column_the_file_has_not",
            "import(\"data/r_frame.parquet\", columns: [raw, eye])\n",
        ),
        (
            "no_columns_asked",
            "import(\"data/r_frame.parquet\", columns: [])\n",
        ),
        (
            "a_column_asked_twice_is_read_once",
            "import(\"data/r_frame.parquet\", columns: [i, x, i])\n",
        ),
        (
            "a_range_of_columns_and_one_more",
            "import(\"data/r_frame.parquet\", columns: [raw, x..b])\n",
        ),
        (
            "a_range_that_runs_backwards",
            "import(\"data/r_frame.parquet\", columns: [b..x])\n",
        ),
        (
            "a_range_to_a_column_the_file_lacks",
            "import(\"data/r_frame.parquet\", columns: [l..eye])\n",
        ),
        (
            "columns_of_a_text_file",
            "import(\"data/wages.csv\", columns: [wage])\n",
        ),
        ("beyond_an_int", "import(\"data/r_beyond.parquet\")\n"),
        ("no_type_for_it", "import(\"data/r_no_type.parquet\")\n"),
        (
            "no_type_for_it_left_out",
            "import(\"data/r_no_type.parquet\", columns: [id])\n",
        ),
        ("cut_short", "import(\"data/cut.parquet\")\n"),
        ("the_end_missing", "import(\"data/no_end.parquet\")\n"),
        ("text_named_parquet", "import(\"data/text.parquet\")\n"),
        (
            "text_given_as_parquet",
            "import(\"data/wages.csv\", format: \"parquet\")\n",
        ),
        (
            "parquet_named_csv",
            "import(\"data/renamed.csv\").n_rows()\n",
        ),
        (
            "parquet_given_as_csv",
            "import(\"data/r_frame.parquet\", format: \"csv\")\n",
        ),
        (
            "parquet_given_as_arrow",
            "import(\"data/r_frame.parquet\", format: \"arrow\")\n",
        ),
        ("an_empty_file", "import(\"data/empty.parquet\")\n"),
        ("an_encrypted_file", "import(\"data/locked.parquet\")\n"),
        (
            "an_option_of_text_files",
            "import(\"data/r_frame.parquet\", delim: \";\")\n",
        ),
        (
            "a_cleaning_option_not_applied",
            "import(\"data/r_frame.parquet\", na_values: [\"NA\"])\n",
        ),
        (
            "types_not_applied",
            "import(\"data/r_frame.parquet\", types: {i: Float})\n",
        ),
        (
            "written_and_read_back",
            "dataset(wages).save(\"w.parquet\")\nimport(\"output/w.parquet\").n_rows()\n",
        ),
    ];
    insta::assert_snapshot!(shown(&files, &cases));
}

#[test]
fn columns_of_an_arrow_file_and_of_a_panel() {
    let files = vec![("data/r_frame.arrow", r_file("arrow_files", "r_frame.arrow"))];
    let cases = [
        (
            "some_columns_of_an_arrow_file",
            "import(\"data/r_frame.arrow\", columns: [dt, s])\n",
        ),
        (
            "a_column_the_arrow_file_has_not",
            "import(\"data/r_frame.arrow\", columns: [S])\n",
        ),
        (
            "the_panel_kept",
            "dataset(wages).head(4).save(\"w.arrow\")\nlet w = import(\"output/w.arrow\", columns: [wage, year, worker])\nw.add(before = lag(wage))\n",
        ),
        (
            "the_panel_dropped",
            "dataset(wages).head(4).save(\"w.arrow\")\nlet w = import(\"output/w.arrow\", columns: [worker, wage])\nw.add(before = lag(wage))\n",
        ),
        (
            "columns_by_the_names_of_the_file_then_new_names",
            "frame(`Firm ID` = [1, 1, 2, 2], Year = [2001, 2002, 2001, 2002], `Net Sales` = [1.0, 2.0, 5.0, 7.0], spare = [0, 0, 0, 0]).panel(`Firm ID`, Year).save(\"p.arrow\")\nimport(\"output/p.arrow\", columns: [`Net Sales`, Year, `Firm ID`], names: snake).add(before = lag(net_sales))\n",
        ),
    ];
    insta::assert_snapshot!(shown(&files, &cases));
}
