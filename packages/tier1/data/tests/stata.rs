//! `save` to a Stata file (release 0.11.0, step 22; Language Reference, section 6.1, "Saving";
//! zeff_open_decisions.md, #411): every message, as snapshots; the version `version:` names
//! in the file itself; and the limits of each version.
//!
//! What a file holds is held to R's `haven` in `stata_r.rs`, and its layout to Stata's own
//! description in `tests/reference/exports.py`.

use std::path::Path;
use zeff_columns::dta_write::{self, Refusal};
use zeff_columns::{Column, Frequency, MetadataKey, Table, format_value_labels};
use zeff_data::stata::refusal_words;
use zeff_testkit::{FileSystem, project, run, run_script};

#[test]
fn every_message_of_a_stata_file() {
    let scripts = [
        "frame(x = [1]).save(\"output/x.dta\", bom: true)\n",
        "frame(x = [1]).save(\"output/x.dta\", codes: true)\n",
        "frame(x = [1]).save(\"output/x.dta\", version: 14)\n",
        "frame(x = [1]).save(\"output/x.dta\", version: 116)\n",
        "frame(x = [1]).save(\"output/x.dta\", version: -1)\n",
        "import(\"data/opaque.arrow\").save(\"output/x.dta\")\n",
        "frame(x = [1]).save(\"output/x.dta\", version: 13)\n",
        "frame(s = [pad(\"x\", 245), \"a\"]).save(\"output/x.dta\", version: 115)\n",
        "frame(s = [\"a\", \"λ\"]).save(\"output/x.dta\", version: 117)\n",
        "frame(x = [1]).label(x, \"A measure of λ\").save(\"output/x.dta\", version: 114)\n",
        "frame(s = [\"a\\u{0}b\"]).save(\"output/x.dta\")\n",
        "frame(x = [1]).save(\"output/x.dta\")\n",
        "frame(x = [1]).save(\"output/x.out\", format: \"stata\")\n",
        "frame(x = [1]).save(\"output/x.dta\", version: 113)\n",
        "frame(at = [datetime(\"2024-01-01T09:30:00.123456\"), NA], x = [Inf, 1e308], big = [9007199254740993, 1], s = [\"a\", NA], g = [\"a\", NA]).add(g = category(g)).label(x, \"A measure\").save(\"output/x.dta\")\n",
        "dataset(wages).save(\"output/wages.dta\")\n",
    ];
    let mut out = String::new();
    for script in scripts {
        let outcome = run(script);
        out.push_str(&format!(
            "{script}---\n{}{}\n",
            outcome.output.stdout, outcome.output.stderr
        ));
    }
    insta::assert_snapshot!("every_message_of_a_stata_file", out);
}

/// The refusals no short script reaches, in the words `save` gives them.
#[test]
fn every_refusal_in_words() {
    let refusals = [
        (
            Refusal::Kind {
                column: "week".to_owned(),
                kind: "Period by week".to_owned(),
            },
            118,
        ),
        (
            Refusal::Kind {
                column: "year".to_owned(),
                kind: "Period by fiscal year".to_owned(),
            },
            118,
        ),
        (
            Refusal::Columns {
                n: 40_000,
                max: 32_767,
            },
            118,
        ),
        (
            Refusal::Columns {
                n: 130_000,
                max: 120_000,
            },
            119,
        ),
        (
            Refusal::Rows {
                n: 3_000_000_000,
                max: 2_147_483_647,
            },
            117,
        ),
        (
            Refusal::ValueLabel {
                column: "answer".to_owned(),
                length: 32_001,
            },
            118,
        ),
    ];
    let mut out = String::new();
    for (refusal, version) in refusals {
        let (message, label, help) = refusal_words(&refusal, version);
        out.push_str(&format!(
            "{refusal:?}, version {version}\n    {message}\n    ^ {label}\n    = help: {help}\n"
        ));
    }
    insta::assert_snapshot!("every_refusal_in_words", out);
}

#[test]
fn the_kernel_refuses_what_a_version_cannot_hold() {
    let periods = |frequency| {
        Table::new(vec![(
            "p".to_owned(),
            Column::periods(frequency, [Some(1), None]),
        )])
        .unwrap()
    };
    assert_eq!(
        dta_write::check(&periods(Frequency::Week), 118),
        Err(Refusal::Kind {
            column: "p".to_owned(),
            kind: "Period by week".to_owned()
        })
    );
    assert_eq!(
        dta_write::check(&periods(Frequency::FiscalYear { first_month: 4 }), 118),
        Err(Refusal::Kind {
            column: "p".to_owned(),
            kind: "Period by fiscal year".to_owned()
        })
    );
    for frequency in [
        Frequency::Year,
        Frequency::Quarter,
        Frequency::Month,
        Frequency::Day,
    ] {
        assert!(
            dta_write::check(&periods(frequency), 113).is_ok(),
            "{frequency:?}"
        );
    }
    // The label of a value holds 32,000 bytes.
    let labelled = |length: usize| {
        Table::new(vec![(
            "answer".to_owned(),
            Column::ints([Some(1)]).with_entry(
                MetadataKey::ValueLabels,
                format_value_labels(&[("1", "x".repeat(length))]),
            ),
        )])
        .unwrap()
    };
    assert!(dta_write::check(&labelled(32_000), 118).is_ok());
    assert_eq!(
        dta_write::check(&labelled(32_001), 118),
        Err(Refusal::ValueLabel {
            column: "answer".to_owned(),
            length: 32_001
        })
    );
    // A text of 244 bytes is the longest before version 117, and one of 2,045 the longest of
    // fixed width after it: a longer one is a long text there.
    let text = |length: usize| {
        Table::new(vec![(
            "s".to_owned(),
            Column::strs([Some("é".repeat(length))]),
        )])
        .unwrap()
    };
    assert!(dta_write::check(&text(244), 115).is_ok());
    assert_eq!(
        dta_write::check(&text(245), 115),
        Err(Refusal::Text {
            column: "s".to_owned(),
            row: 1,
            length: 245,
            max: 244
        })
    );
    assert!(dta_write::check(&text(245), 117).is_ok());
    assert!(dta_write::check(&text(100_000), 118).is_ok());
}

#[test]
fn version_119_holds_more_variables_than_the_others() {
    let wide = Table::new(
        (0..32_768)
            .map(|at| (format!("v{at}"), Column::ints([Some(1)])))
            .collect(),
    )
    .unwrap();
    for version in [113, 114, 115, 117, 118] {
        assert_eq!(
            dta_write::check(&wide, version),
            Err(Refusal::Columns {
                n: 32_768,
                max: 32_767
            }),
            "{version}"
        );
    }
    let bytes = dta_write::write(&wide, 119).unwrap();
    let header = b"<stata_dta><header><release>119</release><byteorder>LSF</byteorder><K>";
    assert!(bytes.starts_with(header));
    // The count of variables in four bytes, where the other versions have two.
    assert_eq!(
        bytes[header.len()..header.len() + 4],
        32_768_u32.to_le_bytes()
    );
    assert_eq!(&bytes[header.len() + 4..header.len() + 11], b"</K><N>");
    // Each variable: its type, its name, its place in the sort order, its format, the name of
    // its labels, its label, and one byte of data.
    let fixed = bytes.len() - 32_768 * (2 + 129 + 4 + 57 + 129 + 321 + 1);
    assert!(fixed < 600, "{fixed}");
}

#[test]
fn the_file_is_of_the_version_asked_for() {
    for (version, start) in [
        (None, &b"<stata_dta><header><release>118</release>"[..]),
        (Some(119), b"<stata_dta><header><release>119</release>"),
        (Some(118), b"<stata_dta><header><release>118</release>"),
        (Some(117), b"<stata_dta><header><release>117</release>"),
        (Some(115), b"\x73\x02\x01\x00"),
        (Some(114), b"\x72\x02\x01\x00"),
        (Some(113), b"\x71\x02\x01\x00"),
    ] {
        let (fs, project) = project();
        let option = version.map_or(String::new(), |v| format!(", version: {v}"));
        let script =
            format!("frame(x = [1, 2], s = [\"a\", \"b\"]).save(\"output/x.dta\"{option})\n");
        let outcome = run_script(&fs, &project, "scripts/main.zeff", &script);
        assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
        let bytes = fs.read(Path::new("/t/output/x.dta")).unwrap();
        assert!(bytes.starts_with(start), "{version:?}");
        // The same frame gives the same bytes, with no time stamp in them.
        let again = run_script(&fs, &project, "scripts/main.zeff", &script);
        assert_eq!(again.exit_code, 0);
        assert!(fs.read(Path::new("/t/output/x.dta")).unwrap() == bytes);
    }
}
