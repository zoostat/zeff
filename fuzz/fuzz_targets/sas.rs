//! Any bytes go to the reader of SAS files (release 0.12.0, step 9c), which must answer with
//! a table or a refusal, never a stop: a data file of 32 bits or of 64 in either order of
//! bytes, with plain rows or with either packing, cut short, with counts that point past its
//! end, packed rows that unpack to more or less than a row, a copy from before the start of
//! a row; and a transport file of version 5 or 8 with tables cut short, descriptions of
//! columns that point past a row, and labels longer than their list says. The first byte
//! chooses what the reader is given besides the file: snake names, an encoding in place of
//! the one the file names, and a limit on what packed rows may unpack to. The rest is the
//! file. What every target of a reader holds besides is in `shared/reading.rs`.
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
    if how & 8 != 0 {
        options.unpack_limit = Some(1 << 16);
    }
    reading::ask(
        reading::reader("sas7bdat"),
        "data/file.sas7bdat",
        file,
        &options,
    );
});
