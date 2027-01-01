//! Any bytes go to the opening of a packed file (release 0.11.0, step 23c; open decisions
//! #117 and #415) and on to the reader its name chooses, as `import` sends them. Three things
//! are held. Nothing stops. A file is never unpacked past the limit it is given, which is
//! small here, so that the bytes can reach it: a file that says it is small and unpacks to
//! more is refused when the limit is met, and so is a workbook, which is a zip archive that
//! its reader unpacks, where the parts a reader opens say they unpack to more (step 66). And
//! what was unpacked is read by its reader as any file is (`shared/reading.rs`).
//!
//! The first byte chooses the name of the file, whether `file:` names a file of an archive,
//! and how the bytes are given: as they are, or packed here, with gzip or as a zip archive of
//! the pieces between the lines of `shared/reading.rs`. Bytes changed at random seldom unpack,
//! and packed here they reach the reader of the content.
#![no_main]

#[path = "shared/reading.rs"]
mod reading;

use libfuzzer_sys::fuzz_target;
use std::io::Write;
use zeff_data::packed::open;
use zeff_data::reader::{ReadOptions, Refused, TEXT_BLOCK, choose, refuse_what_is_not_text};

/// The most a file may unpack to here: 64 KiB.
const LIMIT: u64 = 1 << 16;

const PATHS: [&str; 8] = [
    "data/file.csv.gz",
    "data/file.zip",
    "data/file.csv",
    "data/file.gz",
    "data/file.json.gz",
    "data/file.dta.gz",
    "data/file.xlsx",
    "data/file",
];

/// The names of the files of an archive packed here: text, a folder, a second archive, the
/// folder the Mac's packer adds, and a name that leaves the archive.
const MEMBERS: [&str; 6] = [
    "a.csv",
    "folder/b.json",
    "c.zip",
    "__MACOSX/._a.csv",
    "../d.csv",
    "e.parquet",
];

fuzz_target!(|data: &[u8]| {
    let [how, rest @ ..] = data else {
        return;
    };
    let path = PATHS[usize::from(how >> 2 & 7)];
    let member = match how >> 5 & 3 {
        1 => Some("a.csv"),
        2 => Some("folder/b.json"),
        3 => Some("no such file"),
        _ => None,
    };
    let given = (how & 0b1000_0000 != 0).then_some("csv");
    let packed: Vec<u8> = match how & 3 {
        1 => {
            let mut encoder =
                flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::new(6));
            encoder.write_all(rest).expect("gzip into memory");
            encoder.finish().expect("gzip into memory")
        }
        2 => reading::archive(&MEMBERS, rest),
        _ => rest.to_vec(),
    };
    reading::stops_caught_by_the_engine_pass(|| {
        let Ok(opened) = open(path, &packed, given, member, Some(LIMIT)) else {
            return;
        };
        if opened.packing.is_some() {
            assert!(
                opened.bytes.len() as u64 <= LIMIT,
                "{} bytes were unpacked, past the limit of {LIMIT}",
                opened.bytes.len()
            );
        }
        // A workbook that was opened is one whose parts unpack within the limit, as its
        // directory says, and the zip reader unpacks no part past the size given for it.
        if opened.bytes.starts_with(b"PK\x03\x04") {
            if let Ok(parts) = zeff_columns::packed::members(&opened.bytes) {
                let unpacked = parts
                    .iter()
                    .filter(|part| {
                        let name = part.name.to_ascii_lowercase();
                        name.ends_with(".xml") || name.ends_with(".rels") || name.ends_with(".bin")
                    })
                    .fold(0u64, |sum, part| sum.saturating_add(part.size));
                assert!(
                    unpacked <= LIMIT,
                    "the parts of a workbook unpack to {unpacked} bytes, past the limit of {LIMIT}"
                );
            }
        }
        let Ok(chosen) = choose(&opened.name, given, &opened.bytes) else {
            return;
        };
        // A file to be read as text that is not text is refused before its reader is asked
        // (open decision #464): the byte named is the byte at the place named, within the
        // first block, and no text holds it. The reader is asked all the same, since
        // `format:` sends it such a file.
        if let Err(refused) = refuse_what_is_not_text(&chosen, given, None, &opened.bytes) {
            let Refused::NotText { found } = refused else {
                panic!("a file that is not text is refused as something else");
            };
            assert!(found.at >= 1 && found.at <= TEXT_BLOCK);
            assert_eq!(opened.bytes[found.at - 1], found.byte);
            assert!(found.byte < 0x20 && !matches!(found.byte, b'\t' | b'\n' | b'\r' | 0x0C));
            assert!(given.is_none());
        }
        let mut options = ReadOptions::default();
        chosen.settle(&mut options);
        reading::ask(chosen.reader, &opened.name, &opened.bytes, &options);
    });
});
