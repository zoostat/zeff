//! `save` to an SPSS file (release 0.12.0, step 10b; Language Reference, section 6.1,
//! "Saving"): every message, as snapshots; each refusal and each thing a file holds
//! otherwise than the frame, in words, for one column and for several; and the packing the
//! extension or `format:` names, in the file itself.
//!
//! What a file holds is held to R's `haven` and `foreign` in `spss_r.rs`, and its layout to
//! the format in `tests/reference/exports.py`.

use std::path::Path;
use zeff_columns::sav_write::{Departures, Refusal};
use zeff_data::spss::{departures_said, refusal_words};
use zeff_testkit::{FileSystem, project, run, run_script};

#[test]
fn every_message_of_an_spss_file() {
    let scripts = [
        "frame(x = [1]).save(\"output/x.sav\", bom: true)\n",
        "frame(x = [1]).save(\"output/x.sav\", codes: true)\n",
        "frame(x = [1]).save(\"output/x.zsav\", version: 118)\n",
        "import(\"data/opaque.arrow\").save(\"output/x.sav\")\n",
        "frame(s = [\"a\\u{0}b\"]).save(\"output/x.sav\")\n",
        "frame(s = [pad(\"x\", 32768), \"a\"]).save(\"output/x.sav\")\n",
        "frame(s = [pad(\"x\", 32767), \"a\"]).save(\"output/x.sav\")\n",
        "frame(x = [1]).save(\"output/x.sav\")\n",
        "frame(x = [1]).save(\"output/x.zsav\")\n",
        "frame(x = [1]).save(\"output/x.out\", format: \"spss\")\n",
        "frame(x = [1]).save(\"output/x.out\", format: \"zsav\")\n",
        "frame(at = [datetime(\"2024-01-01T09:30:00.123456\"), NA], x = [Inf, 1e308], big = [9007199254740993, 1], s = [\"a \", NA], g = [\"a\", NA], day = [date(\"1500-01-01\"), NA]).add(g = category(g)).rename(`2026 sales` = x).label(big, \"A count\").save(\"output/odd.sav\")\n",
        "dataset(wages).save(\"output/wages.sav\")\n",
        "dataset(wages).save(\"output/wages.zsav\")\n",
        "dataset(sleep).save(\"output/sleep.por\")\n",
        "dataset(sleep).save(\"output/sleep.sas7bdat\")\n",
        "dataset(sleep).save(\"output/sleep.xpt\")\n",
        "dataset(sleep).save(\"output/sleep.out\", format: \"sas\")\n",
        "dataset(sleep).save(\"output/sleep.out\", format: \"xport\")\n",
    ];
    let mut out = String::new();
    for script in scripts {
        let outcome = run(script);
        out.push_str(&format!(
            "{script}---\n{}{}\n",
            outcome.output.stdout, outcome.output.stderr
        ));
    }
    insta::assert_snapshot!("every_message_of_an_spss_file", out);
}

/// The refusals no short script reaches, with the others, in the words `save` gives them.
#[test]
fn every_refusal_in_words() {
    let refusals = [
        Refusal::Kind {
            column: "week".to_owned(),
            kind: "Period by week".to_owned(),
        },
        Refusal::Kind {
            column: "year".to_owned(),
            kind: "Period by fiscal year".to_owned(),
        },
        Refusal::Kind {
            column: "items".to_owned(),
            kind: "List".to_owned(),
        },
        Refusal::Wide {
            eights: 2_147_483_648,
            max: 2_147_483_647,
        },
        Refusal::Text {
            column: "note".to_owned(),
            row: 1_204,
            length: 40_000,
        },
        Refusal::Nul {
            column: "note".to_owned(),
            row: 3,
        },
        Refusal::ValueLabel {
            column: "answer".to_owned(),
            length: 256,
        },
    ];
    let mut out = String::new();
    for refusal in refusals {
        let (message, label, help) = refusal_words(&refusal);
        out.push_str(&format!(
            "{refusal:?}\n    {message}\n    ^ {label}\n    = help: {help}\n"
        ));
    }
    insta::assert_snapshot!("every_refusal_in_words", out);
}

/// Each thing a file holds otherwise than the frame, said of one column and of several.
#[test]
fn every_departure_in_words() {
    let own = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
    let counted = |pairs: &[(&str, usize)]| {
        pairs
            .iter()
            .map(|(name, n)| ((*name).to_owned(), *n))
            .collect::<Vec<_>>()
    };
    let one = Departures {
        renamed: vec![("2026 sales".to_owned(), "@2026_sales".to_owned())],
        not_held: counted(&[("x", 1)]),
        inexact: counted(&[("big", 1)]),
        missing_text: counted(&[("s", 1)]),
        blanks_lost: counted(&[("s", 1)]),
        datetimes: own(&["at"]),
        moments_inexact: counted(&[("at", 1)]),
        out_of_calendar: counted(&[("day", 1)]),
        period_days: own(&["daily"]),
        period_years: own(&["year"]),
        labels_cut: own(&["x"]),
        value_labels_dropped: own(&["x"]),
        category_settings: own(&["g"]),
        recoded: own(&["g"]),
        no_levels: own(&["g"]),
        missing_codes: own(&["x"]),
        read_as_category: own(&["answer"]),
        panel: true,
    };
    let several = Departures {
        renamed: vec![
            ("2026 sales".to_owned(), "@2026_sales".to_owned()),
            ("by".to_owned(), "by_".to_owned()),
            ("a b".to_owned(), "a_b".to_owned()),
        ],
        not_held: counted(&[("x", 1), ("y", 1_200)]),
        inexact: counted(&[("big", 2), ("bigger", 1)]),
        missing_text: counted(&[("s", 3), ("t", 4)]),
        blanks_lost: counted(&[("s", 2), ("t", 1)]),
        datetimes: own(&["at", "then"]),
        moments_inexact: counted(&[("at", 2), ("then", 1)]),
        out_of_calendar: counted(&[("day", 1), ("at", 1)]),
        period_days: own(&["daily", "each_day"]),
        period_years: own(&["year", "fiscal"]),
        labels_cut: own(&["x", "y"]),
        value_labels_dropped: own(&["x", "y", "z"]),
        category_settings: own(&["g", "h"]),
        recoded: own(&["g", "h"]),
        no_levels: own(&["g", "h"]),
        missing_codes: own(&["x", "y"]),
        read_as_category: own(&["answer", "reply"]),
        panel: false,
    };
    let mut out = String::new();
    for (title, departures) in [("of one column", one), ("of several", several)] {
        out.push_str(&format!("{title}\n"));
        for sentence in departures_said(&departures) {
            out.push_str(&format!("    {sentence}\n"));
        }
    }
    assert!(departures_said(&Departures::default()).is_empty());
    insta::assert_snapshot!("every_departure_in_words", out);
}

#[test]
fn the_file_is_packed_as_its_extension_or_format_says() {
    for (path, option, start) in [
        ("x.sav", "", b"$FL2"),
        ("x.zsav", "", b"$FL3"),
        ("x.SAV", "", b"$FL2"),
        ("x.out", ", format: \"sav\"", b"$FL2"),
        ("x.out", ", format: \"spss\"", b"$FL2"),
        ("x.out", ", format: \"zsav\"", b"$FL3"),
        ("x.zsav", ", format: \"spss\"", b"$FL3"),
        ("x.sav", ", format: \"zsav\"", b"$FL3"),
        ("x.zsav", ", format: \"sav\"", b"$FL2"),
    ] {
        let (fs, project) = project();
        let script =
            format!("frame(x = [1, 2], s = [\"a\", \"b\"]).save(\"output/{path}\"{option})\n");
        let outcome = run_script(&fs, &project, "scripts/main.zeff", &script);
        assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
        let file = format!("/t/output/{path}");
        let bytes = fs.read(Path::new(&file)).unwrap();
        assert!(bytes.starts_with(start), "{path}{option}");
        // The file is the one the kernel reads back, with its two variables.
        let read = zeff_columns::sav_read::read(&bytes, None).expect("read");
        assert_eq!(read.table.names(), ["x", "s"]);
        // The same frame gives the same bytes, with no time stamp in them.
        let again = run_script(&fs, &project, "scripts/main.zeff", &script);
        assert_eq!(again.exit_code, 0);
        assert!(fs.read(Path::new(&file)).unwrap() == bytes);
    }
}

/// The sample the `zeff:` root ships, `zeff:sleep.sav`, is the file `save` writes of the
/// dataset: the builder of the shipped files and `save` pack alike.
#[test]
fn the_shipped_sample_is_the_file_save_writes() {
    let (fs, project) = project();
    let outcome = run_script(
        &fs,
        &project,
        "scripts/main.zeff",
        "dataset(sleep).save(\"output/sleep.sav\")\n",
    );
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let written = fs.read(Path::new("/t/output/sleep.sav")).unwrap();
    let shipped =
        std::fs::read(zeff_testkit::root().join("packages/tier1/datasets/data/sleep.sav")).unwrap();
    assert!(
        written == shipped,
        "{} and {} bytes",
        written.len(),
        shipped.len()
    );
    assert!(written.starts_with(b"$FL2"));
}
