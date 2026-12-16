//! Time the reading of a delimited file for a hand measurement (testing handbook, section 6;
//! open decision #339; release 0.11.0, step 16). `cargo run -q --release -p zeff-bench --bin
//! bench_import -- <path> [times]` reads the file `times` times (3 unless given) and prints
//! the fastest and the frame's digest; `bench_import long|wide|suite <rows> <path>` writes
//! one of the suite's generated files. Peak memory is read with `/usr/bin/time -l` around a
//! run with `times` 1: the file's bytes and the frame are both held, as in the engine. The
//! time is the reader's alone. The time the file took to arrive from the disk is printed
//! beside it, for a comparison with a program whose own figure includes it.

use std::io::Write;
use std::time::Instant;

fn usage() -> ! {
    eprintln!(
        "usage: bench_import <path> [times]\n       bench_import long|wide|suite <rows> <path>"
    );
    std::process::exit(2);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [kind, rows, path] if ["long", "wide", "suite"].contains(&kind.as_str()) => {
            let Ok(rows) = rows.parse::<usize>() else {
                usage()
            };
            let bytes = match kind.as_str() {
                "suite" => zeff_bench::csv(rows),
                name => zeff_bench::large_csv(name, rows),
            };
            match std::fs::File::create(path).and_then(|mut f| f.write_all(&bytes)) {
                Ok(()) => println!("wrote {rows} rows, {} bytes, to {path}", bytes.len()),
                Err(e) => {
                    eprintln!("cannot write {path}: {e}");
                    std::process::exit(1);
                }
            }
        }
        [path] | [path, _] => {
            let times = match args.get(1) {
                Some(times) => times.parse::<usize>().unwrap_or_else(|_| usage()),
                None => 3,
            };
            let start = Instant::now();
            let bytes = match std::fs::read(path) {
                Ok(bytes) => bytes,
                Err(e) => {
                    eprintln!("cannot read {path}: {e}");
                    std::process::exit(1);
                }
            };
            let fetched = start.elapsed().as_secs_f64();
            let mut fastest = f64::INFINITY;
            let mut shape = (0, 0);
            let mut digest = String::new();
            for run in 0..times.max(1) {
                let start = Instant::now();
                let table = zeff_bench::import(&bytes);
                let seconds = start.elapsed().as_secs_f64();
                fastest = fastest.min(seconds);
                shape = (table.rows(), table.n_cols());
                // The digest once: it walks every cell, which is not what is timed.
                if run == 0 && times > 1 {
                    digest = zeff_bench::table_digest(&table);
                }
            }
            println!(
                "{path}: {} bytes, {} rows × {} variables, read in {fastest:.3} s (fastest of {times})",
                bytes.len(),
                shape.0,
                shape.1
            );
            println!("the file arrived from the disk in {fetched:.3} s");
            if !digest.is_empty() {
                println!("digest {digest}");
            }
        }
        _ => usage(),
    }
}
