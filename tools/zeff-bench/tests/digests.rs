//! The stored digests of the benchmark suite hold (testing handbook, section 6): at ten thousand
//! rows on every push, and at the larger sizes in the nightly run of the suite itself (and here
//! under `--ignored`, to regenerate them after a deliberate change of results).

use zeff_bench::{
    CASES, LARGE_EXPECTED, LONG_ROWS, SIZES, STACK_ROWS, WIDE_ROWS, csv, digests, import,
    large_csv, large_mismatch, mismatches, stack_digests, stack_mismatches,
};

fn report(rows: usize) -> Vec<String> {
    let bytes = csv(rows);
    let table = import(&bytes);
    assert_eq!(table.rows(), rows);
    let found = digests(&bytes, &table);
    let wrong = mismatches(rows, &found);
    if !wrong.is_empty() {
        let listed: Vec<String> = CASES
            .iter()
            .zip(&found)
            .map(|(name, digest)| format!("    {name}: \"{digest}\""))
            .collect();
        eprintln!("digests at {rows} rows:\n{}", listed.join("\n"));
    }
    wrong
}

#[test]
fn the_digests_at_ten_thousand_rows_hold() {
    let wrong = report(SIZES[0]);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
#[ignore = "the larger sizes: minutes in debug mode; the nightly benchmark checks them"]
fn the_digests_at_the_larger_sizes_hold() {
    for &rows in &SIZES[1..] {
        let wrong = report(rows);
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}

/// The long and the wide file of open decision #339 read as the frames the reader of release
/// 0.10.0 read them as: at the small sizes on every push.
#[test]
fn the_long_and_the_wide_file_read_as_stored() {
    for (name, rows) in [("long", LONG_ROWS[0]), ("wide", WIDE_ROWS[0])] {
        let table = import(&large_csv(name, rows));
        assert_eq!(large_mismatch(name, rows, &table), None);
    }
}

#[test]
#[ignore = "the sizes of the review's files, 210 MB and 120 MB; the nightly benchmark checks them"]
fn the_long_and_the_wide_file_read_as_stored_at_full_size() {
    for (name, rows, _) in LARGE_EXPECTED {
        let table = import(&large_csv(name, rows));
        assert_eq!(large_mismatch(name, rows, &table), None);
    }
}

/// The stacking script of open decision #339, its join and its group sums give their stored
/// digests (release 0.11.0, step 26): at the small size on every push. The first shop's 300
/// rows are stacked into 573,900, of which the prices of the long file reach a part.
#[test]
fn the_stacking_script_the_join_and_the_group_sums_hold() {
    let (wide, long) = STACK_ROWS[0];
    let (found, frames) = stack_digests(&large_csv("wide", wide), &large_csv("long", long));
    assert_eq!(frames.weeks.rows(), wide * zeff_bench::WIDE_COUNTS);
    assert_eq!(frames.sold.rows(), frames.weeks.rows());
    assert_eq!(frames.prices.rows(), long);
    let wrong = stack_mismatches(0, &found);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
#[ignore = "the sizes of the review's files: 5.8 million stacked rows; the nightly benchmark checks them"]
fn the_stacking_script_the_join_and_the_group_sums_hold_at_full_size() {
    let (wide, long) = STACK_ROWS[1];
    let (found, frames) = stack_digests(&large_csv("wide", wide), &large_csv("long", long));
    assert_eq!(frames.sold.rows(), 3_049 * zeff_bench::WIDE_COUNTS);
    let wrong = stack_mismatches(1, &found);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
