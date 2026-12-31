//! Any bytes go to the reader of SPSS files (release 0.12.0, step 8b), which must answer with
//! a table or a refusal, never a stop: a system file in either order of bytes and each of the
//! three packings cut short, with counts that point past its end, value labels that name no
//! variable, a very long text with too few parts, blocks of zlib that unpack to more or less
//! than they say. The first byte chooses the two cleaning options the reader takes: snake
//! names, and an encoding in place of the one the file names. The rest is the file. What
//! every target of a reader holds besides is in `shared/reading.rs`.
#![no_main]

#[path = "shared/reading.rs"]
mod reading;

use libfuzzer_sys::fuzz_target;
use zeff_data::csv::NameRule;
use zeff_data::reader::ReadOptions;

fuzz_target!(|data: &[u8]| {
    let [how, file @ ..] = data else {
        return;
    };
    let mut options = ReadOptions::default();
    if how & 1 != 0 {
        options.text.names = NameRule::Snake;
    }
    options.text.encoding = match how >> 1 & 3 {
        1 => Some(encoding_rs::WINDOWS_1252),
        2 => Some(encoding_rs::UTF_16LE),
        3 => Some(encoding_rs::SHIFT_JIS),
        _ => None,
    };
    reading::ask(reading::reader("sav"), "data/file.sav", file, &options);
});
