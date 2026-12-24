//! Any bytes go to the reader of Stata files (release 0.11.0, step 22b), which must answer
//! with a table or a refusal, never a stop: a file of each version from 102 to 119 cut short,
//! with counts that point past its end, labels that name no variable, long texts that name no
//! row. The first byte chooses the two cleaning options the reader takes: snake names, and
//! the encoding of the texts of a file older than version 118. The rest is the file. What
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
    reading::ask(reading::reader("dta"), "data/file.dta", file, &options);
});
