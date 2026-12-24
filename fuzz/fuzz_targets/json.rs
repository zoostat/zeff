//! Any bytes go to the reader of JSON files (release 0.11.0, step 23), which must answer with
//! a table or a refusal, never a stop. The first byte says whether the file is named as JSON
//! Lines, whether `records:` is given, and which of the cleaning options are: missing codes,
//! a type declared for one variable, snake names. Where `records:` is given, the first line
//! is its path. The rest is the file, read as UTF-8, or as UTF-16 where it begins so. What every target of a reader holds besides is in
//! `shared/reading.rs`.
#![no_main]

#[path = "shared/reading.rs"]
mod reading;

use libfuzzer_sys::fuzz_target;
use zeff_data::csv::{NameRule, TypeSpec};
use zeff_data::reader::ReadOptions;

fuzz_target!(|data: &[u8]| {
    let [how, rest @ ..] = data else {
        return;
    };
    let mut options = ReadOptions::default();
    options.json.lines = how & 1 != 0;
    let mut file = rest;
    if how & 2 != 0 {
        let (path, after) = reading::line(rest);
        options.json.records = Some(path);
        file = after;
    }
    if how & 4 != 0 {
        options.text.na_values = vec!["-99".to_string(), "x".to_string()];
    }
    if how & 8 != 0 {
        options.text.names = NameRule::Snake;
    }
    let declared = match how >> 4 & 7 {
        1 => Some(TypeSpec::Str),
        2 => Some(TypeSpec::Int),
        3 => Some(TypeSpec::Float),
        4 => Some(TypeSpec::Bool),
        5 => Some(TypeSpec::Date(None)),
        6 => Some(TypeSpec::DateTime(None)),
        _ => None,
    };
    if let Some(spec) = declared {
        // The variable declared is `id`, `a` or the first key the file writes.
        let name = match how >> 7 {
            0 => "id".to_string(),
            _ => String::from_utf8_lossy(file)
                .split('"')
                .nth(1)
                .unwrap_or("a")
                .to_string(),
        };
        options.text.types.push((name, spec));
    }
    if file.starts_with(&[0xFF, 0xFE]) {
        options.text.encoding = Some(encoding_rs::UTF_16LE);
    }
    let path = if options.json.lines {
        "data/file.jsonl"
    } else {
        "data/file.json"
    };
    reading::ask(reading::reader("json"), path, file, &options);
});
