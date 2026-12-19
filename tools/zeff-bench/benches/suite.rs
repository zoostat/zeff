//! The benchmark suite (testing handbook, section 6): every case at every size, its digest
//! checked against the stored one before it is timed. Run with `cargo bench -p zeff-bench
//! --bench suite`; the nightly job runs it and writes the times to its summary.

use std::hint::black_box;
use std::time::Duration;

use criterion::{Criterion, criterion_group, criterion_main};
use zeff_bench::{
    LONG_ROWS, RANK_SUM_EXPECTED, RANK_SUM_ROWS, SIZES, STACK_ROWS, WIDE_ROWS, aggregate_by, chain,
    csv, digests, group_sums, import, join, large_csv, large_mismatch, mean_by, mismatches,
    rank_sum, reg, reg_two_way, result_hash, stack_digests, stack_mismatches, stacking, summary_by,
    with_units,
};

fn suite(c: &mut Criterion) {
    for &rows in &SIZES {
        let bytes = csv(rows);
        let table = import(&bytes);
        let found = digests(&bytes, &table);
        let wrong = mismatches(rows, &found);
        assert!(
            wrong.is_empty(),
            "a result differs from its stored digest:\n{}",
            wrong.join("\n")
        );
        let mut group = c.benchmark_group(format!("{rows} rows"));
        group.sample_size(10);
        group.measurement_time(Duration::from_secs(if rows >= 10_000_000 {
            20
        } else {
            10
        }));
        group.bench_function("import", |b| b.iter(|| import(black_box(&bytes))));
        group.bench_function("summary by group", |b| {
            b.iter(|| summary_by(black_box(&table)))
        });
        group.bench_function("mean by group", |b| b.iter(|| mean_by(black_box(&table))));
        group.bench_function("aggregate by group", |b| {
            b.iter(|| aggregate_by(black_box(&table)))
        });
        group.bench_function("reg", |b| b.iter(|| reg(black_box(&table))));
        let units = with_units(&table);
        group.bench_function("reg with two-way fixed effects", |b| {
            b.iter(|| reg_two_way(black_box(&units)))
        });
        group.bench_function("column chain", |b| b.iter(|| chain(black_box(&bytes))));
        group.finish();
    }
    // The rank-sum test with its estimate and interval (release 0.8.0, step 20d), at a size
    // where the pairwise differences it once stored are thousands of millions.
    let bytes = csv(RANK_SUM_ROWS);
    assert_eq!(
        zeff_hash::hash_hex(rank_sum(&bytes).as_bytes()),
        RANK_SUM_EXPECTED,
        "the rank-sum test differs from its stored digest"
    );
    let mut group = c.benchmark_group(format!("{RANK_SUM_ROWS} rows"));
    group.sample_size(10);
    group.measurement_time(Duration::from_secs(10));
    group.bench_function("rank-sum test", |b| b.iter(|| rank_sum(black_box(&bytes))));
    group.finish();
    // The long and the wide file of open decision #339, at the sizes of the review's files
    // (release 0.11.0, step 16): 6,841,121 rows of four variables, and 30,490 rows of 1,919.
    let mut group = c.benchmark_group("large files");
    group.sample_size(10);
    group.measurement_time(Duration::from_secs(20));
    for (name, rows) in [("long", LONG_ROWS[1]), ("wide", WIDE_ROWS[1])] {
        let bytes = large_csv(name, rows);
        let wrong = large_mismatch(name, rows, &import(&bytes));
        assert_eq!(wrong, None, "a frame differs from its stored digest");
        group.bench_function(format!("import, the {name} file"), |b| {
            b.iter(|| import(black_box(&bytes)))
        });
    }
    // The stacking script on the same two files, with its join and its group sums apart (step
    // 26): 5,832,737 stacked rows joined to 6,841,121 prices. The script is timed whole, as a
    // run of it is, with the reading of both files. The join and the sums are timed on frames
    // made once.
    let (wide, long) = STACK_ROWS[1];
    let (wide, long) = (large_csv("wide", wide), large_csv("long", long));
    let (found, frames) = stack_digests(&wide, &long);
    let wrong = stack_mismatches(1, &found);
    assert!(
        wrong.is_empty(),
        "a result differs from its stored digest:\n{}",
        wrong.join("\n")
    );
    group.bench_function("join", |b| {
        b.iter(|| join(black_box(&frames.weeks), black_box(&frames.prices)))
    });
    group.bench_function("group sums", |b| {
        b.iter(|| group_sums(black_box(&frames.sold)))
    });
    // The hash a run's record names for the joined frame (step 28b).
    group.bench_function("hash of the joined frame", |b| {
        b.iter(|| result_hash(black_box(&frames.sold)))
    });
    // The script makes its own frames, and the machine need not hold these beside them.
    drop(frames);
    group.measurement_time(Duration::from_secs(60));
    group.bench_function("stacking script", |b| {
        b.iter(|| stacking(black_box(&wide), black_box(&long)))
    });
    group.finish();
}

criterion_group!(benches, suite);
criterion_main!(benches);
