//! Any bytes go to the reader of fixed-width text (release 0.11.0, step 23b), which must
//! answer with a table or a refusal, never a stop. The first byte chooses how the fields are
//! given: widths, a negative one passing over characters, or the first and last character of
//! each; whether the fields are named; how many lines are passed over; and the encoding. The
//! bytes after it, up to a zero, are the widths or the positions. The rest is the file. What
//! every target of a reader holds besides is in `shared/reading.rs`.
//!
//! The widths and positions are those `import` lets through to the reader: no width of zero
//! and one field at least, and a first character from 1 that its last does not come before.
//! Anything else is refused where the call is read, which the checker's target tries.
#![no_main]

#[path = "shared/reading.rs"]
mod reading;

use libfuzzer_sys::fuzz_target;
use zeff_data::csv::NameRule;
use zeff_data::reader::ReadOptions;

fuzz_target!(|data: &[u8]| {
    let [how, rest @ ..] = data else {
        return;
    };
    let cut = rest
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(rest.len())
        .min(12);
    let (places, file) = rest.split_at(cut);
    let file = file.strip_prefix(&[0]).unwrap_or(file);
    let mut options = ReadOptions::default();
    if how & 1 == 0 {
        // A width from -15 to 16, with 1 for zero, and a field of 3 where none is read.
        let mut widths: Vec<i64> = places
            .iter()
            .map(|&byte| i64::from(byte % 32) - 15)
            .map(|width| if width == 0 { 1 } else { width })
            .collect();
        if !widths.iter().any(|&width| width > 0) {
            widths.push(3);
        }
        options.fixed.widths = Some(widths);
    } else {
        // A first character from 1 to 32 and a field of 1 to 16 characters, in any order:
        // fields that overlap and fields out of order are among them.
        let mut positions: Vec<(usize, usize)> = places
            .chunks(2)
            .map(|pair| {
                let first = usize::from(pair[0] % 32) + 1;
                let more = usize::from(pair.get(1).copied().unwrap_or(0) % 16);
                (first, first + more)
            })
            .collect();
        if positions.is_empty() {
            positions.push((1, 4));
        }
        options.fixed.positions = Some(positions);
    }
    if how & 2 != 0 {
        options.fixed.names = Some(
            (0..places.len() / (1 + usize::from(how & 1)))
                .map(|i| {
                    if i == 2 && how & 4 != 0 {
                        "a".to_string()
                    } else {
                        format!("f{i}")
                    }
                })
                .chain((how & 4 != 0).then(|| "a".to_string()))
                .collect(),
        );
    }
    options.text.skip = usize::from(how >> 6);
    options.text.names = if how & 8 != 0 {
        NameRule::Snake
    } else {
        NameRule::Keep
    };
    options.text.encoding = match how & 0b0011_0000 {
        0b0001_0000 => Some(encoding_rs::WINDOWS_1252),
        0b0010_0000 => Some(encoding_rs::UTF_16LE),
        0b0011_0000 => Some(encoding_rs::SHIFT_JIS),
        _ => None,
    };
    reading::ask(reading::reader("fwf"), "data/file.fwf", file, &options);
});
