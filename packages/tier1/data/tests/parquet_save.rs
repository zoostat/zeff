//! Parquet files through `save` (release 0.11.0, step 20; Language Reference, section 6.1,
//! "Saving"; Engine and Project Specification, section 8.7, "Parquet writing" and "The Zeff
//! Parquet profile"): a frame of every type saved and read back the same, a panel written by
//! unit and time, what a script sees, and the options a Parquet file does not take. The
//! writer's settings and the profile's keys are held in the kernel,
//! `kernel/zeff-columns/tests/parquet_write.rs`, and what R reads from a saved file in
//! `profile_r.rs`.

use zeff_data::arrow::{REFERENCE_ENGINE, opaque_edge, sample};
use zeff_data::parquet::{ParquetFile, parquet_bytes};
use zeff_data::reader::{Place, ReadOptions, Reader};
use zeff_diagnostics::Span;
use zeff_testkit::run;

#[test]
fn the_sample_of_every_type_and_the_opaque_dataset_come_back_the_same() {
    let place = Place {
        path: "data/f.parquet",
        span: Span::new(0, 0),
        file: "scripts/main.zeff",
    };
    for (what, table) in [("sample", sample()), ("opaque", opaque_edge())] {
        let bytes = parquet_bytes(&table, REFERENCE_ENGINE).unwrap();
        // Written again, the same bytes.
        assert!(
            parquet_bytes(&table, REFERENCE_ENGINE).unwrap() == bytes,
            "{what}"
        );
        // A panel is in the file by unit and time.
        let expected = match table.panel_index() {
            Some(order) => table.take_rows(&order),
            None => table.clone(),
        };
        let read = ParquetFile
            .read(&bytes, &ReadOptions::default(), &place)
            .unwrap_or_else(|d| panic!("{what}: {}", d.message));
        assert!(
            read.table == expected,
            "{what}: the frame came back changed"
        );
        assert!(read.messages.is_empty(), "{what}: {:?}", read.messages);
        assert_eq!(read.table.metadata(), table.metadata(), "{what}");
        for ((name, column), (_, back)) in expected.columns().zip(read.table.columns()) {
            assert_eq!(column.ty(), back.ty(), "{what}, {name}");
            assert_eq!(column.levels(), back.levels(), "{what}, {name}");
            assert_eq!(column.is_ordered(), back.is_ordered(), "{what}, {name}");
            assert_eq!(column.contrast(), back.contrast(), "{what}, {name}");
        }
        // Saved again from what was read, the same file. A Parquet file has nothing in the
        // place of a missing value, so the frame read back is equal to the one saved and is
        // not held to the same bytes in memory under its missing values (docs/decisions.md,
        // release 0.11.0, step 20).
        assert!(
            parquet_bytes(&read.table, REFERENCE_ENGINE).unwrap() == bytes,
            "{what}"
        );
    }
    zeff_validation::check("save", zeff_validation::STORED, "edge cases").edge(
        "a Parquet file of every type, with labels, an ordered category with a level no row has, a panel and opaque columns",
        "imported again, the same frame: every value, type, level, metadata key and the panel, the rows by unit and time",
    );
}

/// Runs each script on the project of every dataset, and shows what each printed.
fn shown(cases: &[(&str, &str)]) -> String {
    let mut shown = String::new();
    for (name, script) in cases {
        let outcome = run(script);
        shown.push_str(&format!(
            "=== {name} (exit {}) ===\n{}--- stderr ---\n{}\n",
            outcome.exit_code, outcome.output.stdout, outcome.output.stderr
        ));
    }
    shown
}

#[test]
fn what_a_script_sees_of_a_parquet_file_it_saves() {
    let labelled = "let s = frame(id = [3, 1, 2, 4], x = [1.5, -0.0, NA, 1e300], note = [\"plain\", \"NA\", \"\", NA], level = [\"mid\", \"low\", NA, \"mid\"]).add(level = category(level, levels: [\"low\", \"mid\", \"high\"], ordered: true)).label(x, \"A measure\")\n";
    let cases = [
        (
            "by_the_extension",
            "dataset(firms).save(\"firms.parquet\")\nimport(\"output/firms.parquet\").describe()\n",
        ),
        (
            "by_pq_and_by_format",
            "dataset(sleep).save(\"s.pq\")\ndataset(sleep).save(\"s.data\", format: \"parquet\")\nimport(\"output/s.pq\").head(2)\nimport(\"output/s.data\", format: \"parquet\").n_rows()\n",
        ),
        (
            "labels_levels_and_missing_values_kept",
            &format!(
                "{labelled}s.save(\"s.parquet\")\nlet b = import(\"output/s.parquet\")\nb\nb.describe()\nb.sort(level, desc: true)\n"
            ),
        ),
        (
            "a_panel_written_by_unit_and_time",
            "let p = frame(firm = [\"b\", \"a\", \"b\", \"a\"], year = [2002, 2002, 2001, 2001], sales = [4.0, 2.0, 3.0, 1.0]).panel(firm, year)\np.save(\"p.parquet\")\nimport(\"output/p.parquet\")\nimport(\"output/p.parquet\").add(before = lag(sales))\n",
        ),
        (
            "a_panel_already_in_that_order",
            "dataset(wages).panel(worker, year).save(\"w.parquet\")\nimport(\"output/w.parquet\", columns: [wage, year, worker]).head(3).add(before = lag(wage))\n",
        ),
        (
            "opaque_columns_kept",
            "import(\"data/opaque.arrow\").save(\"o.parquet\")\nimport(\"output/o.parquet\")\n",
        ),
        (
            "no_rows",
            "dataset(firms).head(0).save(\"e.parquet\")\nimport(\"output/e.parquet\").describe()\n",
        ),
        (
            "bom_does_not_apply",
            "dataset(sleep).save(\"s.parquet\", bom: true)\n",
        ),
        (
            "codes_does_not_apply",
            "dataset(sleep).save(\"s.pq\", codes: false)\n",
        ),
        (
            "a_format_that_is_read_and_not_written",
            "dataset(sleep).save(\"s.ods\")\n",
        ),
        ("no_extension", "dataset(sleep).save(\"sleep\")\n"),
    ];
    insta::assert_snapshot!(shown(&cases));
}
