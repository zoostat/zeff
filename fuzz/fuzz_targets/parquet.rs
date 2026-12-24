//! Any bytes go to the reader of Parquet files (release 0.11.0, step 19), which must answer
//! with a table or a refusal, never a stop that the engine does not itself catch: a footer
//! cut short or with counts that fit no file, a page that unpacks to more than it says, a
//! schema of a type Zeff has none for. The first byte says whether `columns:` is given.
//! Where it is, the first line holds the names asked for, with commas between. The rest is
//! the file. What every target of a reader holds besides is in `shared/reading.rs`.
//!
//! The Parquet crate stops on a few damaged pages, and the engine catches the stop and
//! reports a damaged file (`zeff_columns::parquet`). Such a stop passes here. One that the
//! engine does not catch ends the run.
#![no_main]

#[path = "shared/reading.rs"]
mod reading;

use libfuzzer_sys::fuzz_target;
use zeff_data::reader::{Asked, ReadOptions};
use zeff_diagnostics::Span;

fuzz_target!(|data: &[u8]| {
    let [how, rest @ ..] = data else {
        return;
    };
    let mut options = ReadOptions::default();
    let mut file = rest;
    if how & 1 != 0 {
        let (names, after) = reading::line(rest);
        options.columns = Some(Asked {
            names: names.split(',').map(str::to_string).collect(),
            span: Span::new(0, 0),
        });
        file = after;
    }
    reading::stops_caught_by_the_engine_pass(|| {
        reading::ask(
            reading::reader("parquet"),
            "data/file.parquet",
            file,
            &options,
        );
    });
});
