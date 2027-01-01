//! Archives written (release 0.11.0, step 21): read back by a reader written here from the
//! format's own description, the same bytes every time, and these bytes on every target.

use flate2::read::DeflateDecoder;
use std::io::Read;
use zip::pack::archive;

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// The entries of an archive, read through its central directory and checked against each
/// local header: name, data unpacked, and the checksum held.
fn entries(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let end = bytes.len() - 22;
    assert_eq!(u32_at(bytes, end), 0x0605_4b50, "the end record");
    let count = usize::from(u16_at(bytes, end + 10));
    assert_eq!(u16_at(bytes, end + 8), u16_at(bytes, end + 10));
    let size = u32_at(bytes, end + 12) as usize;
    let mut at = u32_at(bytes, end + 16) as usize;
    assert_eq!(
        at + size,
        end,
        "the directory ends where the end record begins"
    );
    let mut out = Vec::new();
    for _ in 0..count {
        assert_eq!(u32_at(bytes, at), 0x0201_4b50);
        assert_eq!(u16_at(bytes, at + 8), 0, "no flags");
        assert_eq!(u16_at(bytes, at + 10), 8, "deflate");
        assert_eq!(u16_at(bytes, at + 12), 0, "midnight");
        assert_eq!(u16_at(bytes, at + 14), 0x0021, "1 January 1980");
        let crc = u32_at(bytes, at + 16);
        let packed = u32_at(bytes, at + 20) as usize;
        let size = u32_at(bytes, at + 24) as usize;
        let name_len = usize::from(u16_at(bytes, at + 28));
        assert_eq!(u16_at(bytes, at + 30), 0, "no extra field");
        assert_eq!(u16_at(bytes, at + 32), 0, "no comment");
        let local = u32_at(bytes, at + 42) as usize;
        let name = String::from_utf8(bytes[at + 46..at + 46 + name_len].to_vec()).unwrap();
        // The local header says the same.
        assert_eq!(u32_at(bytes, local), 0x0403_4b50);
        assert_eq!(bytes[local + 4..local + 30], bytes[at + 6..at + 32]);
        let start = local + 30 + name_len;
        assert_eq!(&bytes[local + 30..start], name.as_bytes());
        let mut data = Vec::new();
        DeflateDecoder::new(&bytes[start..start + packed])
            .read_to_end(&mut data)
            .unwrap();
        assert_eq!(data.len(), size, "{name}");
        assert_eq!(crc32fast::hash(&data), crc, "{name}");
        out.push((name, data));
        at += 46 + name_len;
    }
    assert_eq!(at, end);
    out
}

#[test]
fn every_entry_is_read_back_in_its_order_with_its_checksum() {
    let long: Vec<u8> = (0..200_000u32)
        .flat_map(|i| (i % 251).to_le_bytes())
        .collect();
    let given: Vec<(&str, &[u8])> = vec![
        ("[Content_Types].xml", b"<Types/>"),
        ("empty", b""),
        ("xl/worksheets/sheet1.xml", &long),
        ("naïve/café.xml", "<t>é</t>".as_bytes()),
    ];
    let bytes = archive(&given).unwrap();
    let read = entries(&bytes);
    assert_eq!(read.len(), given.len());
    for ((name, data), (given_name, given_data)) in read.iter().zip(&given) {
        assert_eq!(name, given_name);
        assert_eq!(data.as_slice(), *given_data);
    }
    // The same entries give the same bytes.
    assert_eq!(archive(&given).unwrap(), bytes);
    // No entries: the end record alone.
    let none = archive(&[]).unwrap();
    assert_eq!(none.len(), 22);
    assert!(entries(&none).is_empty());
}

#[test]
fn the_bytes_are_these_on_every_target() {
    // The digest of an archive whose packed data exercise the whole of deflate's work: long
    // matches, literals, and a part that does not pack at all. A change of the packer, of its
    // level or of the layout of the archive changes it.
    let words: Vec<u8> = (0..20_000u32)
        .flat_map(|i| format!("<c r=\"A{i}\"><v>{}</v></c>", i * 7 % 1013).into_bytes())
        .collect();
    let noise: Vec<u8> = (0..4096u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8)
        .collect();
    let bytes = archive(&[("words.xml", &words), ("noise", &noise)]).unwrap();
    assert_eq!(bytes.len(), 95_643);
    assert_eq!(crc32fast::hash(&bytes), 0x0AD8_E391);
}

/// Takes so many bytes and then fails, as a full disk does.
struct Full {
    room: usize,
    taken: Vec<u8>,
}

impl std::io::Write for Full {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if self.taken.len() + bytes.len() > self.room {
            return Err(std::io::Error::other("no room"));
        }
        self.taken.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn an_archive_written_entry_by_entry_has_the_bytes_of_one_written_whole() {
    use zip::pack::{Failure, Writer};
    let long: Vec<u8> = (0..50_000u32)
        .flat_map(|i| (i % 251).to_le_bytes())
        .collect();
    let given: Vec<(&str, &[u8])> = vec![("first.md", b"# A page\n"), ("data/long.bin", &long)];
    let whole = archive(&given).unwrap();
    let mut writer = Writer::new(Vec::new());
    for (name, data) in &given {
        writer.add(name, data).unwrap();
    }
    assert_eq!(writer.finish().unwrap(), whole);
    // Nothing added: the end record alone.
    assert_eq!(Writer::new(Vec::new()).finish().unwrap().len(), 22);
    // What it is written to fails at an entry, or at the directory: the failure is the
    // writer's own, and what was written before it stays written.
    let mut writer = Writer::new(Full {
        room: 100,
        taken: Vec::new(),
    });
    writer.add("first.md", b"# A page\n").unwrap();
    assert!(matches!(
        writer.add("data/long.bin", &long),
        Err(Failure::Io(_))
    ));
    let mut writer = Writer::new(Full {
        room: 60,
        taken: Vec::new(),
    });
    writer.add("first.md", b"# A page\n").unwrap();
    let failed = writer.finish().map(|_| ()).unwrap_err();
    assert!(matches!(failed, Failure::Io(_)));
    assert_eq!(failed.to_string(), "no room");
    assert_eq!(
        Failure::TooLarge.to_string(),
        zip::pack::TooLarge.to_string()
    );
}

/// An entry kept as it is, beside packed ones: the archive holds its very bytes, the reader
/// of this crate reads every entry back, and the failures are the writer's own.
#[test]
fn an_entry_not_packed_is_kept_as_it_is_and_read_back() {
    use std::io::Cursor;
    use zip::pack::{Failure, Writer};
    use zip::read::ZipReadOptions;
    let long: Vec<u8> = (0..50_000u32)
        .flat_map(|i| (i % 251).to_le_bytes())
        .collect();
    let sheet = b"<worksheet><sheetData><row r=\"1\"/></sheetData></worksheet>";
    let mut writer = Writer::new(Vec::new());
    writer.add("first.md", b"# A page\n").unwrap();
    writer
        .add_stored("xl/worksheets/sheet1.xml", sheet)
        .unwrap();
    writer.add_stored("empty", b"").unwrap();
    writer.add("data/long.bin", &long).unwrap();
    let bytes = writer.finish().unwrap();
    // The entry's bytes stand in the archive as they were given, after its local header.
    let at = bytes
        .windows(sheet.len())
        .position(|window| window == sheet)
        .expect("the entry as it was given");
    let local = at - 30 - "xl/worksheets/sheet1.xml".len();
    assert_eq!(u32_at(&bytes, local), 0x0403_4b50);
    assert_eq!(u16_at(&bytes, local + 6), 0, "no flags");
    assert_eq!(u16_at(&bytes, local + 8), 0, "not packed");
    assert_eq!(u16_at(&bytes, local + 12), 0x0021, "1 January 1980");
    assert_eq!(u32_at(&bytes, local + 14), crc32fast::hash(sheet));
    assert_eq!(u32_at(&bytes, local + 18) as usize, sheet.len());
    assert_eq!(u32_at(&bytes, local + 22) as usize, sheet.len());
    // The directory says the same of it, and every entry is read back in its order.
    let mut archive = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
    let names: Vec<Vec<u8>> = archive.file_names_raw().map(<[u8]>::to_vec).collect();
    assert_eq!(
        names,
        [
            b"first.md".to_vec(),
            b"xl/worksheets/sheet1.xml".to_vec(),
            b"empty".to_vec(),
            b"data/long.bin".to_vec()
        ]
    );
    let given: [&[u8]; 4] = [b"# A page\n", sheet, b"", &long];
    for (index, data) in given.iter().enumerate() {
        let mut entry = archive
            .by_index_with_options(index, ZipReadOptions::new())
            .unwrap();
        assert_eq!(entry.size(), data.len() as u64);
        let mut read = Vec::new();
        entry.read_to_end(&mut read).unwrap();
        assert_eq!(&read, data, "entry {index}");
    }
    // What it is written to fails in the entry's header, or in its bytes.
    for room in [10, 60] {
        let mut writer = Writer::new(Full {
            room,
            taken: Vec::new(),
        });
        assert!(matches!(
            writer.add_stored("xl/worksheets/sheet1.xml", sheet),
            Err(Failure::Io(_))
        ));
    }
    // A name longer than a zip entry's can be is refused.
    let mut writer = Writer::new(Vec::new());
    assert!(matches!(
        writer.add_stored(&"n".repeat(70_000), b"x"),
        Err(Failure::TooLarge)
    ));
    assert_eq!(writer.finish().unwrap().len(), 22);
}
