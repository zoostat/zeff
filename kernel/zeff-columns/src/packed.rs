//! Packed files unpacked for `import` (Language Reference, section 6.1; open decisions #117
//! and #415; release 0.11.0, step 23c): a file packed with gzip, and a zip archive of files.
//!
//! The deflate that unpacks both is the engine's one implementation, `miniz_oxide` through
//! `flate2`, which the Parquet writer packs with and the zip archives of workbooks use. Every
//! unpacking stops at a limit the caller gives, so that a small file that unpacks to more than
//! the run can hold is refused before it is held.

use std::io::{Cursor, Read};

/// Why a packed file was not unpacked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackError {
    /// The file is not what its first bytes say, or was cut short: what is wrong, in words
    /// that follow "it", as in "ends before its packed data do".
    Damaged(&'static str),
    /// It unpacks to more bytes than the limit.
    PastLimit,
    /// The member is encrypted.
    Encrypted,
    /// The member is packed with a method other than deflate, or stored.
    OtherMethod,
}

/// What an error of reading says of the packed data.
fn damage(error: &std::io::Error) -> PackError {
    match error.kind() {
        std::io::ErrorKind::UnexpectedEof => PackError::Damaged("ends before its packed data do"),
        _ => {
            let text = error.to_string();
            if text.contains("checksum") || text.contains("crc") {
                PackError::Damaged("unpacks to bytes whose checksum does not match")
            } else if text.contains("shorter") || text.contains("longer") {
                PackError::Damaged("unpacks to another length than it says")
            } else {
                PackError::Damaged("holds packed data that cannot be unpacked")
            }
        }
    }
}

/// Every byte a reader gives, up to `limit`: `PastLimit` where there are more.
fn read_within(mut reader: impl Read, limit: u64) -> Result<Vec<u8>, PackError> {
    let mut out = Vec::new();
    let mut taken = (&mut reader).take(limit.saturating_add(1));
    taken.read_to_end(&mut out).map_err(|e| damage(&e))?;
    if out.len() as u64 > limit {
        return Err(PackError::PastLimit);
    }
    Ok(out)
}

/// Whether bytes begin as a file packed with gzip does.
pub fn is_gzip(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0x1F, 0x8B])
}

/// The content of a file packed with gzip, of every member in turn where the file holds
/// several one after another, as `gzip -d` and R's `gzfile` read them.
pub fn gunzip(bytes: &[u8], limit: u64) -> Result<Vec<u8>, PackError> {
    if bytes.len() < 18 || bytes[2] != 8 {
        return Err(PackError::Damaged(
            "is too short, or not packed with deflate",
        ));
    }
    read_within(flate2::read::MultiGzDecoder::new(bytes), limit)
}

/// A file inside a zip archive: its name as the archive holds it, its size unpacked as the
/// archive says, and its position among the archive's entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub name: String,
    pub size: u64,
    pub index: usize,
}

/// Whether an entry of an archive is a file of the archive's content: not a folder, and not
/// the folder `__MACOSX/` that the Mac's own packer adds beside the files, which holds the
/// files' properties and no data.
fn is_content(name: &str) -> bool {
    !name.ends_with('/') && !name.starts_with("__MACOSX/") && !name.contains("/__MACOSX/")
}

/// The files of a zip archive, in its order, without its folders.
pub fn members(bytes: &[u8]) -> Result<Vec<Member>, PackError> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
        .map_err(|_| PackError::Damaged("has no directory of its files that can be read"))?;
    let names: Vec<String> = archive
        .file_names_raw()
        .map(|raw| String::from_utf8_lossy(raw).into_owned())
        .collect();
    let mut out = Vec::new();
    for (index, name) in names.into_iter().enumerate() {
        if !is_content(&name) {
            continue;
        }
        let size = match archive.by_index_with_options(index, Default::default()) {
            Ok(file) => file.size(),
            // An entry that cannot be opened is listed, and its reading says why.
            Err(_) => 0,
        };
        out.push(Member { name, size, index });
    }
    Ok(out)
}

/// A zip archive of files, each packed with deflate and dated 1 January 1980, so that the
/// same files make the same archive: the archive of a shipped dataset (release 0.11.0, step
/// 23c).
pub fn zip_of(files: &[(&str, &[u8])]) -> Result<Vec<u8>, String> {
    zip::pack::archive(files).map_err(|error| error.to_string())
}

/// The content of the file of a zip archive at `index`, among all its entries.
pub fn unzip(bytes: &[u8], index: usize, limit: u64) -> Result<Vec<u8>, PackError> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
        .map_err(|_| PackError::Damaged("has no directory of its files that can be read"))?;
    let file = archive
        .by_index_with_options(index, Default::default())
        .map_err(|error| match error {
            zip::result::ZipError::UnsupportedArchive(what) if what.contains("encrypted") => {
                PackError::Encrypted
            }
            zip::result::ZipError::UnsupportedArchive(_) => PackError::OtherMethod,
            _ => PackError::Damaged("has a file whose place in the archive is wrong"),
        })?;
    if file.size() > limit {
        return Err(PackError::PastLimit);
    }
    read_within(file, limit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn gz(content: &[u8]) -> Vec<u8> {
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::new(6));
        encoder.write_all(content).unwrap();
        encoder.finish().unwrap()
    }

    #[test]
    fn a_gzip_file_unpacks_whole_and_its_members_one_after_another() {
        let text = b"x,y\n1,2\n3,4\n";
        assert_eq!(gunzip(&gz(text), 1 << 20).unwrap(), text);
        let mut two = gz(b"x\n1\n");
        two.extend(gz(b"2\n"));
        assert_eq!(gunzip(&two, 1 << 20).unwrap(), b"x\n1\n2\n");
    }

    #[test]
    fn a_gzip_file_past_the_limit_or_damaged_is_refused() {
        let zeros = gz(&vec![b'0'; 100_000]);
        assert!(zeros.len() < 1_000);
        assert_eq!(gunzip(&zeros, 99_999), Err(PackError::PastLimit));
        assert_eq!(gunzip(&zeros, 100_000).unwrap().len(), 100_000);
        let cut = &zeros[..zeros.len() - 6];
        assert!(matches!(gunzip(cut, 1 << 20), Err(PackError::Damaged(_))));
        let mut changed = gz(b"x\n1\n2\n3\n");
        let n = changed.len();
        changed[n - 6] ^= 0xFF;
        assert!(matches!(
            gunzip(&changed, 1 << 20),
            Err(PackError::Damaged(_))
        ));
        assert!(matches!(
            gunzip(&[0x1F, 0x8B], 1 << 20),
            Err(PackError::Damaged(_))
        ));
    }

    #[test]
    fn a_zip_archive_lists_its_files_and_unpacks_each() {
        let archive = zip::pack::archive(&[
            ("data/", b"".as_slice()),
            ("data/a.csv", b"x\n1\n".as_slice()),
            ("__MACOSX/data/._a.csv", b"junk".as_slice()),
            ("b.csv", b"y\n2\n3\n".as_slice()),
        ])
        .unwrap();
        let files = members(&archive).unwrap();
        let names: Vec<&str> = files.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["data/a.csv", "b.csv"]);
        assert_eq!(files[1].size, 6);
        assert_eq!(unzip(&archive, files[0].index, 100).unwrap(), b"x\n1\n");
        assert_eq!(
            unzip(&archive, files[1].index, 5),
            Err(PackError::PastLimit)
        );
        assert!(matches!(
            members(b"PK\x03\x04 cut"),
            Err(PackError::Damaged(_))
        ));
        // A file of exactly the limit is unpacked, and one byte more is past it.
        assert_eq!(unzip(&archive, files[1].index, 6).unwrap(), b"y\n2\n3\n");
        assert_eq!(unzip(&archive, files[0].index, 4).unwrap(), b"x\n1\n");
        assert_eq!(
            unzip(&archive, files[0].index, 3),
            Err(PackError::PastLimit)
        );
    }

    #[test]
    fn damage_is_said_by_what_the_unpacking_met() {
        const CHECKSUM: PackError =
            PackError::Damaged("unpacks to bytes whose checksum does not match");
        const LENGTH: PackError = PackError::Damaged("unpacks to another length than it says");
        const OTHER: PackError = PackError::Damaged("holds packed data that cannot be unpacked");
        const ENDS: PackError = PackError::Damaged("ends before its packed data do");
        // The words of an error of reading, each alone.
        let said = |text: &str| damage(&std::io::Error::other(text.to_owned()));
        assert_eq!(said("Invalid checksum"), CHECKSUM);
        assert_eq!(
            said("the crc of the file is not that of its bytes"),
            CHECKSUM
        );
        assert_eq!(said("the file is shorter than its header says"), LENGTH);
        assert_eq!(said("the file is longer than its header says"), LENGTH);
        assert_eq!(said("invalid stored block lengths"), OTHER);
        assert_eq!(
            damage(&std::io::Error::from(std::io::ErrorKind::UnexpectedEof)),
            ENDS
        );
        // And what a damaged file is said to be: cut short, its checksum changed, its
        // length changed, and its packed bytes changed.
        let whole = gz(b"x\n1\n2\n3\n");
        // A file of fewer than eighteen bytes is too short to be looked into. One of
        // eighteen is, and is said to be what the unpacking finds it to be.
        const SHORT: PackError = PackError::Damaged("is too short, or not packed with deflate");
        assert_eq!(gunzip(&whole[..17], 1_000).err(), Some(SHORT));
        let eighteen = gunzip(&whole[..18], 1_000).err();
        assert!(
            eighteen.is_some() && eighteen != Some(SHORT),
            "{eighteen:?}"
        );
        let n = whole.len();
        let with = |at: usize| {
            let mut changed = whole.clone();
            changed[at] ^= 0xFF;
            gunzip(&changed, 1 << 20)
        };
        assert_eq!(gunzip(&whole[..n - 6], 1 << 20), Err(ENDS));
        assert_eq!(with(n - 6), Err(CHECKSUM));
        assert_eq!(with(n - 2), Err(CHECKSUM));
        // The first packed byte names a kind of block the method does not have.
        let mut no_block = whole.clone();
        no_block[10] = 0x07;
        assert_eq!(gunzip(&no_block, 1 << 20), Err(OTHER));
        // A file of an archive whose head says another checksum, or another length, than its
        // bytes have. Each is written in the file's own head and in the list of files: the
        // checksum 14 and 16 bytes in, and the length it unpacks to 22 and 24 bytes in.
        let whole = zip::pack::archive(&[("a.csv", b"x\n1\n2\n".as_slice())]).unwrap();
        let with_field = |places: [usize; 2], value: u32| {
            let mut archive = whole.clone();
            for (mark, at) in [b"PK\x03\x04", b"PK\x01\x02"].into_iter().zip(places) {
                let head = archive.windows(4).position(|w| w == mark).unwrap();
                archive[head + at..head + at + 4].copy_from_slice(&value.to_le_bytes());
            }
            unzip(&archive, 0, 100)
        };
        assert_eq!(with_field([14, 16], 0x1234_5678), Err(CHECKSUM));
        let saying = |size: u32| with_field([22, 24], size);
        assert_eq!(saying(6).unwrap(), b"x\n1\n2\n");
        assert_eq!(saying(7), Err(LENGTH));
        assert_eq!(saying(5), Err(LENGTH));
    }
}
