//! Archives read (release 0.11.0, step 21b): those this crate writes, those Python's `zipfile`
//! writes in three forms (`files/make.py`), and the workbooks `save` writes, each entry to its
//! bytes. A damaged archive is refused, at its opening or at the end of the entry it spoils.

use std::io::{Cursor, Read};
use zip::pack::archive;
use zip::read::{ZipArchive, ZipReadOptions};
use zip::result::ZipError;

fn options() -> ZipReadOptions<'static> {
    ZipReadOptions::new().enforce_header_consistency(true)
}

fn file(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/files")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// An entry's name and its bytes, as the archive holds them.
type Entry = (Vec<u8>, Vec<u8>);

/// Every entry of an archive, by its name, read whole.
fn entries(bytes: &[u8]) -> Result<Vec<Entry>, String> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let names: Vec<Vec<u8>> = zip.file_names_raw().map(<[u8]>::to_vec).collect();
    assert_eq!(names.len(), zip.len());
    let mut out = Vec::new();
    for (index, name) in names.into_iter().enumerate() {
        let mut entry = zip
            .by_index_with_options(index, options())
            .map_err(|e| e.to_string())?;
        assert_eq!(entry.name_raw(), name.as_slice());
        let mut data = Vec::new();
        entry.read_to_end(&mut data).map_err(|e| e.to_string())?;
        assert_eq!(data.len() as u64, entry.size());
        out.push((name, data));
    }
    Ok(out)
}

/// The entries `files/make.py` writes.
fn python_entries() -> Vec<(Vec<u8>, Vec<u8>)> {
    let row = format!("<row>{}</row>\n", "value, ".repeat(400));
    vec![
        (b"stored.xml".to_vec(), b"<a>stored as it is</a>".to_vec()),
        (
            b"xl/worksheets/sheet1.xml".to_vec(),
            row.repeat(20).into_bytes(),
        ),
        (b"empty".to_vec(), Vec::new()),
        (
            "données/café.xml".as_bytes().to_vec(),
            "<t>été</t>".as_bytes().to_vec(),
        ),
    ]
}

#[test]
fn the_archives_python_writes_are_read_in_each_form() {
    for name in ["python.zip", "zip64.zip", "streamed.zip"] {
        assert_eq!(entries(&file(name)).unwrap(), python_entries(), "{name}");
    }
    // By name, the name as the archive holds it.
    let bytes = file("streamed.zip");
    let mut zip = ZipArchive::new(Cursor::new(&bytes)).unwrap();
    let mut text = String::new();
    zip.by_name_with_options("données/café.xml", options())
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    assert_eq!(text, "<t>été</t>");
    assert!(matches!(
        zip.by_name_with_options("Données/café.xml", options()),
        Err(ZipError::FileNotFound)
    ));
    assert!(matches!(
        zip.by_index_with_options(4, options()),
        Err(ZipError::FileNotFound)
    ));
}

#[test]
fn an_end_record_of_64_bits_is_followed_where_the_plain_one_is_full() {
    // Python writes the true counts in both end records where they fit. The plain one is
    // filled here with the values that send a reader to the other.
    let mut bytes = file("zip64.zip");
    let end = bytes.len() - 22;
    assert_eq!(bytes[end..end + 4], [0x50, 0x4b, 0x05, 0x06]);
    bytes[end + 8..end + 12].copy_from_slice(&[0xFF; 4]);
    bytes[end + 12..end + 20].copy_from_slice(&[0xFF; 8]);
    assert_eq!(entries(&bytes).unwrap(), python_entries());
}

#[test]
fn what_this_crate_writes_and_the_workbooks_of_save_are_read_back() {
    let long: Vec<u8> = (0..300_000u32).map(|i| (i % 97) as u8).collect();
    let given: Vec<(&str, &[u8])> = vec![("a", b"one"), ("", b""), ("b/c.xml", &long)];
    let read = entries(&archive(&given).unwrap()).unwrap();
    for ((name, data), (given_name, given_data)) in read.iter().zip(&given) {
        assert_eq!(name.as_slice(), given_name.as_bytes());
        assert_eq!(data.as_slice(), *given_data);
    }
    // An archive of two thousand small entries, some 300 kB in all: the bound of 32 bits is
    // on the place where the archive ends, and it is far from it.
    let names: Vec<String> = (0..2_000).map(|i| format!("part/{i:04}.txt")).collect();
    let many: Vec<(&str, &[u8])> = names
        .iter()
        .map(|name| (name.as_str(), name.as_bytes()))
        .collect();
    let packed = archive(&many).unwrap();
    assert!(packed.len() < 400_000, "{}", packed.len());
    let read = entries(&packed).unwrap();
    assert_eq!(read.len(), 2_000);
    assert!(read.iter().all(|(name, data)| name == data));
    let exports =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/reference/exports");
    for name in ["sample.xlsx", "edges.xlsx", "empty.xlsx"] {
        let bytes = std::fs::read(exports.join(name)).unwrap();
        let parts = entries(&bytes).unwrap();
        assert_eq!(parts.len(), 7, "{name}");
        assert!(parts[6].1.starts_with(b"<?xml"), "{name}");
    }
}

#[test]
fn a_damaged_archive_is_refused_and_says_why() {
    let good = archive(&[("sheet.xml", b"<sheet>some text to pack, some text</sheet>")]).unwrap();
    let refusal = |bytes: &[u8]| entries(bytes).unwrap_err();
    // Not an archive at all.
    assert!(refusal(b"plain text, not an archive").contains("no end record"));
    assert!(refusal(b"").contains("no end record"));
    // A byte of the packed data changed: the checksum does not match at the entry's end, or
    // deflate finds the stream broken first.
    let mut changed = good.clone();
    changed[30 + 9 + 3] ^= 0x55;
    let why = refusal(&changed);
    assert!(
        why.contains("checksum")
            || why.contains("deflate")
            || why.contains("corrupt")
            || why.contains("than its directory says"),
        "{why}"
    );
    // The checksum in the directory changed.
    let directory = good.len() - 22 - (46 + 9);
    let mut changed = good.clone();
    changed[directory + 16] ^= 1;
    assert!(refusal(&changed).contains("checksum"));
    // The local header names another entry than the directory.
    let mut changed = good.clone();
    changed[30] = b'S';
    assert!(refusal(&changed).contains("differs from the directory"));
    // Encrypted, as the flag says.
    let mut changed = good.clone();
    changed[directory + 8] |= 1;
    assert!(refusal(&changed).contains("encrypted"));
    // Packed another way (method 12, bzip2).
    let mut changed = good.clone();
    changed[directory + 10] = 12;
    assert!(refusal(&changed).contains("otherwise than with deflate"));
    // The directory says the entry is longer than it unpacks to.
    let mut changed = good.clone();
    changed[directory + 24] += 1;
    assert!(refusal(&changed).contains("shorter than its directory says"));
    // Or shorter.
    let mut changed = good;
    changed[directory + 24] -= 1;
    assert!(refusal(&changed).contains("longer than its directory says"));
}

/// The small things the archive says of itself, and the place its end is looked for.
#[test]
fn an_archive_says_whether_it_is_empty_and_what_went_wrong_beneath() {
    let none: [(&str, &[u8]); 0] = [];
    let empty = ZipArchive::new(Cursor::new(archive(&none).unwrap())).unwrap();
    assert!(empty.is_empty());
    assert_eq!(empty.len(), 0);
    let one = archive(&[("a.txt", b"text".as_slice())]).unwrap();
    let full = ZipArchive::new(Cursor::new(one.clone())).unwrap();
    assert!(!full.is_empty());
    assert_eq!(full.len(), 1);
    // An error of the reader beneath is kept as the source of the archive's error, and an
    // error of the archive itself has none.
    use std::error::Error;
    let beneath = ZipError::Io(std::io::Error::other("the disk went away"));
    assert_eq!(
        beneath.source().map(ToString::to_string),
        Some("the disk went away".to_owned())
    );
    assert!(ZipError::FileNotFound.source().is_none());
    assert!(
        ZipError::InvalidArchive("no end record".into())
            .source()
            .is_none()
    );
    assert_eq!(
        zip::pack::TooLarge.to_string(),
        "the archive would be larger than a zip archive of 32 bits holds"
    );
    // The end record is looked for in the last 22 bytes and the longest comment there can
    // be after them, 65,535 bytes, and no further: an archive with more than that after it
    // has no end record.
    let followed_by = |extra: usize| {
        let mut bytes = one.clone();
        bytes.extend(vec![b' '; extra]);
        ZipArchive::new(Cursor::new(bytes)).map(|archive| archive.len())
    };
    assert!(followed_by(65_536).is_err());
    assert!(followed_by(200_000).is_err());
}
