//! Any bytes go to the reader of Arrow files (release 0.11.0, step 18), which must answer
//! with a table or a refusal, never a stop that the engine does not itself catch: a footer
//! cut short, a batch whose buffers lie outside the file, a packed buffer that says it
//! unpacks to more than its packing can give, a dictionary no batch names. The first byte
//! says whether `columns:` is given. Where it is, the first line holds the names asked for,
//! with commas between. The rest is the file. What every target of a reader holds besides is
//! in `shared/reading.rs`.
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
        reading::ask(reading::reader("arrow"), "data/file.arrow", file, &options);
    });
});
