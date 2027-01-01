//! Zip archives, in pure Rust, the same bytes on every target.
//!
//! A workbook of Excel and a spreadsheet of OpenDocument are zip archives of XML parts. This
//! crate writes the archive of the `.xlsx` files `save` writes (release 0.11.0, step 21), and
//! from step 21b reads the archives the spreadsheet crate opens, in the place of the crate of
//! the same name on crates.io (the workspace's `[patch]`). That crate packs and unpacks with a
//! second implementation of deflate, which would change the bytes of every Parquet file `save`
//! packs with gzip. This one has the engine's own: `miniz_oxide`, through `flate2`.

/// An archive open for reading, at the top of the crate as the spreadsheet crate names it.
pub use read::ZipArchive;

/// Archives written.
pub mod pack {
    use flate2::Compression;
    use flate2::write::DeflateEncoder;
    use std::io::Write;

    /// The level of deflate, as for the gzip of Parquet files (zeff_open_decisions.md, #406).
    pub const LEVEL: u32 = 6;

    /// The DOS date of 1 January 1980, the earliest a zip entry can carry; the time is
    /// midnight. A file is the same whenever it is written.
    const FIXED_DATE: u16 = 0x0021;

    /// The version of the format an entry needs: 2.0, which brought deflate.
    const VERSION: u16 = 20;

    /// The method of an entry packed with deflate.
    const DEFLATE: u16 = 8;

    /// The method of an entry kept as it is, not packed.
    const STORED: u16 = 0;

    /// Why an archive cannot be written: the zip format of this crate counts in 32 bits, and
    /// its entries in 16. A workbook never comes near either.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TooLarge;

    impl std::fmt::Display for TooLarge {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("the archive would be larger than a zip archive of 32 bits holds")
        }
    }

    impl std::error::Error for TooLarge {}

    fn u32_of(n: usize) -> Result<u32, TooLarge> {
        u32::try_from(n).map_err(|_| TooLarge)
    }

    /// The entry's data packed with deflate at [`LEVEL`].
    fn deflated(data: &[u8]) -> Vec<u8> {
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::new(LEVEL));
        // Writing to a vector cannot fail.
        encoder
            .write_all(data)
            .expect("deflate into memory does not fail");
        encoder.finish().expect("deflate into memory does not fail")
    }

    /// An archive of the entries in the order given, each packed with deflate, with the fixed
    /// date, no extra fields, no comment and no flags: the local headers with their data, the
    /// central directory, and the end record.
    pub fn archive(entries: &[(&str, &[u8])]) -> Result<Vec<u8>, TooLarge> {
        let count = u16::try_from(entries.len()).map_err(|_| TooLarge)?;
        let mut out: Vec<u8> = Vec::new();
        let mut central: Vec<u8> = Vec::new();
        for (name, data) in entries {
            let offset = u32_of(out.len())?;
            let crc = crc32fast::hash(data);
            let packed = deflated(data);
            let size = u32_of(data.len())?;
            let packed_size = u32_of(packed.len())?;
            let name_len = u16::try_from(name.len()).map_err(|_| TooLarge)?;
            // The local header.
            out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
            out.extend_from_slice(&VERSION.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes()); // flags
            out.extend_from_slice(&DEFLATE.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes()); // time
            out.extend_from_slice(&FIXED_DATE.to_le_bytes());
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&packed_size.to_le_bytes());
            out.extend_from_slice(&size.to_le_bytes());
            out.extend_from_slice(&name_len.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes()); // extra field length
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(&packed);
            // The entry of the central directory.
            central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
            central.extend_from_slice(&VERSION.to_le_bytes()); // made by: 2.0, MS-DOS
            central.extend_from_slice(&VERSION.to_le_bytes()); // needed
            central.extend_from_slice(&0u16.to_le_bytes()); // flags
            central.extend_from_slice(&DEFLATE.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes()); // time
            central.extend_from_slice(&FIXED_DATE.to_le_bytes());
            central.extend_from_slice(&crc.to_le_bytes());
            central.extend_from_slice(&packed_size.to_le_bytes());
            central.extend_from_slice(&size.to_le_bytes());
            central.extend_from_slice(&name_len.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes()); // extra field length
            central.extend_from_slice(&0u16.to_le_bytes()); // comment length
            central.extend_from_slice(&0u16.to_le_bytes()); // disk number
            central.extend_from_slice(&0u16.to_le_bytes()); // internal attributes
            central.extend_from_slice(&0u32.to_le_bytes()); // external attributes
            central.extend_from_slice(&offset.to_le_bytes());
            central.extend_from_slice(name.as_bytes());
        }
        let directory_offset = u32_of(out.len())?;
        let directory_size = u32_of(central.len())?;
        // The end record's offset is counted in 32 bits too.
        u32_of(out.len() + central.len())?;
        out.extend_from_slice(&central);
        out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // this disk
        out.extend_from_slice(&0u16.to_le_bytes()); // the disk of the directory
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&directory_size.to_le_bytes());
        out.extend_from_slice(&directory_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // comment length
        Ok(out)
    }

    /// One entry as [`Writer`] writes it: its local header with its name, its data packed,
    /// and its entry of the central directory. The layout is that of [`archive`], which is
    /// left as it was written so that what the browser is sent keeps its bytes (release
    /// 0.11.0, step 33), and the tests hold the two to the same bytes.
    struct Entry {
        local: Vec<u8>,
        packed: Vec<u8>,
        central: Vec<u8>,
    }

    /// The entry `name` with `data`, packed with deflate, with the fixed date, no extra
    /// fields and no flags, for an archive in which its local header begins at `offset`.
    fn entry(name: &str, data: &[u8], offset: u32) -> Result<Entry, TooLarge> {
        let packed = deflated(data);
        let (local, central) = headers(name, data, packed.len(), DEFLATE, offset)?;
        Ok(Entry {
            local,
            packed,
            central,
        })
    }

    /// The local header and the entry of the central directory of the entry `name` with
    /// `data`, which takes `packed_len` bytes in the archive by `method`.
    fn headers(
        name: &str,
        data: &[u8],
        packed_len: usize,
        method: u16,
        offset: u32,
    ) -> Result<(Vec<u8>, Vec<u8>), TooLarge> {
        let crc = crc32fast::hash(data);
        let size = u32_of(data.len())?;
        let packed_size = u32_of(packed_len)?;
        let name_len = u16::try_from(name.len()).map_err(|_| TooLarge)?;
        // The local header.
        let mut local: Vec<u8> = Vec::with_capacity(30 + name.len());
        local.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        local.extend_from_slice(&VERSION.to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes()); // flags
        local.extend_from_slice(&method.to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes()); // time
        local.extend_from_slice(&FIXED_DATE.to_le_bytes());
        local.extend_from_slice(&crc.to_le_bytes());
        local.extend_from_slice(&packed_size.to_le_bytes());
        local.extend_from_slice(&size.to_le_bytes());
        local.extend_from_slice(&name_len.to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes()); // extra field length
        local.extend_from_slice(name.as_bytes());
        // The entry of the central directory.
        let mut central: Vec<u8> = Vec::with_capacity(46 + name.len());
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&VERSION.to_le_bytes()); // made by: 2.0, MS-DOS
        central.extend_from_slice(&VERSION.to_le_bytes()); // needed
        central.extend_from_slice(&0u16.to_le_bytes()); // flags
        central.extend_from_slice(&method.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // time
        central.extend_from_slice(&FIXED_DATE.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&packed_size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&name_len.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra field length
        central.extend_from_slice(&0u16.to_le_bytes()); // comment length
        central.extend_from_slice(&0u16.to_le_bytes()); // disk number
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attributes
        central.extend_from_slice(&0u32.to_le_bytes()); // external attributes
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
        Ok((local, central))
    }

    /// The end record of an archive of `count` entries whose central directory, of `size`
    /// bytes, begins at `offset`.
    fn end_record(count: u16, size: u32, offset: u32) -> Vec<u8> {
        let mut end: Vec<u8> = Vec::with_capacity(22);
        end.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        end.extend_from_slice(&0u16.to_le_bytes()); // this disk
        end.extend_from_slice(&0u16.to_le_bytes()); // the disk of the directory
        end.extend_from_slice(&count.to_le_bytes());
        end.extend_from_slice(&count.to_le_bytes());
        end.extend_from_slice(&size.to_le_bytes());
        end.extend_from_slice(&offset.to_le_bytes());
        end.extend_from_slice(&0u16.to_le_bytes()); // comment length
        end
    }

    /// Why an archive cannot be written as it goes: it would be too large ([`TooLarge`]), or
    /// what it is written to failed.
    #[derive(Debug)]
    pub enum Failure {
        TooLarge,
        Io(std::io::Error),
    }

    impl std::fmt::Display for Failure {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                Failure::TooLarge => TooLarge.fmt(f),
                Failure::Io(error) => error.fmt(f),
            }
        }
    }

    impl std::error::Error for Failure {}

    impl From<TooLarge> for Failure {
        fn from(_: TooLarge) -> Failure {
            Failure::TooLarge
        }
    }

    impl From<std::io::Error> for Failure {
        fn from(error: std::io::Error) -> Failure {
            Failure::Io(error)
        }
    }

    /// An archive written entry by entry, so that it need not be held whole beside what it
    /// is made of: each entry is packed and written when it is added, and [`Writer::finish`]
    /// writes the central directory and the end record. The bytes are those of [`archive`]
    /// for the same entries in the same order (release 0.11.0, step 33).
    pub struct Writer<W: Write> {
        out: W,
        /// The bytes written so far, which is where the next local header begins.
        at: usize,
        central: Vec<u8>,
        count: u16,
    }

    impl<W: Write> Writer<W> {
        pub fn new(out: W) -> Writer<W> {
            Writer {
                out,
                at: 0,
                central: Vec::new(),
                count: 0,
            }
        }

        /// Add an entry: packed with deflate, with the fixed date, no extra fields and no
        /// flags.
        pub fn add(&mut self, name: &str, data: &[u8]) -> Result<(), Failure> {
            let count = self.count.checked_add(1).ok_or(TooLarge)?;
            let entry = entry(name, data, u32_of(self.at)?)?;
            // Where the entry ends is counted in 32 bits too.
            let end = self
                .at
                .checked_add(entry.local.len())
                .and_then(|end| end.checked_add(entry.packed.len()))
                .ok_or(TooLarge)?;
            u32_of(end)?;
            self.out.write_all(&entry.local)?;
            self.out.write_all(&entry.packed)?;
            self.at = end;
            self.count = count;
            self.central.extend_from_slice(&entry.central);
            Ok(())
        }

        /// Add an entry kept as it is, not packed: an archive made to be read at once and
        /// thrown away, such as a workbook with a sheet rewritten (open decision #471),
        /// spends no time packing what is unpacked a moment later.
        pub fn add_stored(&mut self, name: &str, data: &[u8]) -> Result<(), Failure> {
            let count = self.count.checked_add(1).ok_or(TooLarge)?;
            let (local, central) = headers(name, data, data.len(), STORED, u32_of(self.at)?)?;
            let end = self
                .at
                .checked_add(local.len())
                .and_then(|end| end.checked_add(data.len()))
                .ok_or(TooLarge)?;
            u32_of(end)?;
            self.out.write_all(&local)?;
            self.out.write_all(data)?;
            self.at = end;
            self.count = count;
            self.central.extend_from_slice(&central);
            Ok(())
        }

        /// Write the central directory and the end record, and give back what the archive
        /// was written to.
        pub fn finish(mut self) -> Result<W, Failure> {
            let offset = u32_of(self.at)?;
            let size = u32_of(self.central.len())?;
            // The end record's offset is counted in 32 bits too.
            u32_of(self.at.checked_add(self.central.len()).ok_or(TooLarge)?)?;
            self.out.write_all(&self.central)?;
            self.out.write_all(&end_record(self.count, size, offset))?;
            Ok(self.out)
        }
    }
}

/// Why an archive or an entry cannot be read, as the spreadsheet crate matches it.
pub mod result {
    use std::borrow::Cow;
    use std::fmt;
    use std::io;

    #[derive(Debug)]
    pub enum ZipError {
        /// The reader beneath failed.
        Io(io::Error),
        /// The bytes are not a zip archive, or not one this crate can follow.
        InvalidArchive(Cow<'static, str>),
        /// A zip archive with what the engine does not read: an encrypted entry, or a
        /// packing other than none and deflate.
        UnsupportedArchive(&'static str),
        /// No entry of that name.
        FileNotFound,
    }

    pub type ZipResult<T> = Result<T, ZipError>;

    impl fmt::Display for ZipError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                ZipError::Io(error) => write!(f, "{error}"),
                ZipError::InvalidArchive(why) => {
                    write!(f, "not a zip archive as the format says ({why})")
                }
                ZipError::UnsupportedArchive(what) => write!(f, "a zip archive with {what}"),
                ZipError::FileNotFound => f.write_str("no such entry in the zip archive"),
            }
        }
    }

    impl std::error::Error for ZipError {
        fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
            match self {
                ZipError::Io(error) => Some(error),
                _ => None,
            }
        }
    }

    impl From<io::Error> for ZipError {
        fn from(error: io::Error) -> ZipError {
            ZipError::Io(error)
        }
    }
}

/// Archives read: the items the spreadsheet crate calls, and nothing more. Each entry is
/// unpacked as it is read, and its checksum and its size are checked when its end is reached.
pub mod read {
    use crate::result::{ZipError, ZipResult};
    use flate2::read::DeflateDecoder;
    use std::io::{self, Read, Seek, SeekFrom};
    use std::marker::PhantomData;

    const END: u32 = 0x0605_4b50;
    const END64: u32 = 0x0606_4b50;
    const END64_LOCATOR: u32 = 0x0706_4b50;
    const CENTRAL: u32 = 0x0201_4b50;
    const LOCAL: u32 = 0x0403_4b50;
    /// The end record is 22 bytes and may carry a comment of up to 65,535.
    const LONGEST_END: u64 = 22 + 65_535;

    fn invalid(why: &'static str) -> ZipError {
        ZipError::InvalidArchive(why.into())
    }

    fn u16_at(b: &[u8], at: usize) -> u16 {
        u16::from_le_bytes([b[at], b[at + 1]])
    }

    fn u32_at(b: &[u8], at: usize) -> u32 {
        u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
    }

    fn u64_at(b: &[u8], at: usize) -> u64 {
        let mut word = [0u8; 8];
        word.copy_from_slice(&b[at..at + 8]);
        u64::from_le_bytes(word)
    }

    /// An entry as the central directory gives it.
    #[derive(Debug, Clone)]
    struct Entry {
        name: Vec<u8>,
        flags: u16,
        method: u16,
        crc: u32,
        packed: u64,
        size: u64,
        local: u64,
    }

    /// How an entry is opened.
    #[derive(Debug, Clone, Copy, Default)]
    pub struct ZipReadOptions<'a> {
        consistent: bool,
        of_the_interface: PhantomData<&'a ()>,
    }

    impl<'a> ZipReadOptions<'a> {
        pub fn new() -> ZipReadOptions<'a> {
            ZipReadOptions::default()
        }

        /// Whether the entry's local header must agree with the central directory: its name
        /// and its packing. Every entry this crate opens is checked so, whatever is asked.
        pub fn enforce_header_consistency(mut self, consistent: bool) -> ZipReadOptions<'a> {
            self.consistent = consistent;
            self
        }
    }

    /// An archive open for reading.
    #[derive(Debug)]
    pub struct ZipArchive<R> {
        reader: R,
        entries: Vec<Entry>,
    }

    impl<R: Read + Seek> ZipArchive<R> {
        /// The archive's central directory read, from the end record found at the end.
        pub fn new(mut reader: R) -> ZipResult<ZipArchive<R>> {
            let length = reader.seek(SeekFrom::End(0))?;
            let tail_length = length.min(LONGEST_END);
            reader.seek(SeekFrom::Start(length - tail_length))?;
            let mut tail = vec![0u8; tail_length as usize];
            reader.read_exact(&mut tail)?;
            let at = (0..=tail.len().saturating_sub(22))
                .rev()
                .find(|&at| tail.len() >= 22 && u32_at(&tail, at) == END)
                .ok_or_else(|| invalid("no end record"))?;
            let end_offset = length - tail_length + at as u64;
            let end = &tail[at..];
            let mut count = u64::from(u16_at(end, 10));
            let mut directory_size = u64::from(u32_at(end, 12));
            let mut directory_offset = u64::from(u32_at(end, 16));
            // An archive of 64 bits says so with the largest values, and gives the true
            // ones in a record of its own, which a locator just before the end record finds.
            if count == 0xFFFF || directory_size == 0xFFFF_FFFF || directory_offset == 0xFFFF_FFFF {
                let locator_at = end_offset
                    .checked_sub(20)
                    .ok_or_else(|| invalid("no locator of the zip64 end record"))?;
                reader.seek(SeekFrom::Start(locator_at))?;
                let mut locator = [0u8; 20];
                reader.read_exact(&mut locator)?;
                if u32_at(&locator, 0) != END64_LOCATOR {
                    return Err(invalid("no locator of the zip64 end record"));
                }
                reader.seek(SeekFrom::Start(u64_at(&locator, 8)))?;
                let mut end64 = [0u8; 56];
                reader.read_exact(&mut end64)?;
                if u32_at(&end64, 0) != END64 {
                    return Err(invalid("no zip64 end record"));
                }
                count = u64_at(&end64, 32);
                directory_size = u64_at(&end64, 40);
                directory_offset = u64_at(&end64, 48);
            }
            if directory_offset
                .checked_add(directory_size)
                .is_none_or(|e| e > length)
            {
                return Err(invalid("a central directory past the end of the file"));
            }
            reader.seek(SeekFrom::Start(directory_offset))?;
            let mut directory = vec![0u8; directory_size as usize];
            reader.read_exact(&mut directory)?;
            let mut entries = Vec::new();
            let mut at = 0usize;
            for _ in 0..count {
                if at + 46 > directory.len() || u32_at(&directory, at) != CENTRAL {
                    return Err(invalid("a central directory cut short"));
                }
                let d = &directory[at..];
                let name_len = usize::from(u16_at(d, 28));
                let extra_len = usize::from(u16_at(d, 30));
                let comment_len = usize::from(u16_at(d, 32));
                let whole = 46 + name_len + extra_len + comment_len;
                if at + whole > directory.len() {
                    return Err(invalid("a central directory cut short"));
                }
                let mut entry = Entry {
                    name: d[46..46 + name_len].to_vec(),
                    flags: u16_at(d, 8),
                    method: u16_at(d, 10),
                    crc: u32_at(d, 16),
                    packed: u64::from(u32_at(d, 20)),
                    size: u64::from(u32_at(d, 24)),
                    local: u64::from(u32_at(d, 42)),
                };
                // The fields of 64 bits, in this order, for those whose 32 bits are full.
                let mut extra = &d[46 + name_len..46 + name_len + extra_len];
                while extra.len() >= 4 {
                    let id = u16_at(extra, 0);
                    let len = usize::from(u16_at(extra, 2));
                    let Some(field) = extra.get(4..4 + len) else {
                        break;
                    };
                    if id == 0x0001 {
                        let mut fields = field
                            .as_chunks::<8>()
                            .0
                            .iter()
                            .map(|c| u64::from_le_bytes(*c));
                        for value in [&mut entry.size, &mut entry.packed, &mut entry.local] {
                            if *value == 0xFFFF_FFFF {
                                *value = fields
                                    .next()
                                    .ok_or_else(|| invalid("a zip64 field cut short"))?;
                            }
                        }
                    }
                    extra = &extra[4 + len..];
                }
                entries.push(entry);
                at += whole;
            }
            Ok(ZipArchive { reader, entries })
        }

        /// The number of entries.
        pub fn len(&self) -> usize {
            self.entries.len()
        }

        pub fn is_empty(&self) -> bool {
            self.entries.is_empty()
        }

        /// The entries' names as the archive holds them, in its order.
        pub fn file_names_raw(&self) -> impl Iterator<Item = &[u8]> {
            self.entries.iter().map(|entry| entry.name.as_slice())
        }

        /// The entry at a position, open for reading.
        pub fn by_index_with_options(
            &mut self,
            index: usize,
            _options: ZipReadOptions<'_>,
        ) -> ZipResult<ZipFile<'_, R>> {
            let entry = self
                .entries
                .get(index)
                .cloned()
                .ok_or(ZipError::FileNotFound)?;
            ZipFile::open(&mut self.reader, entry)
        }

        /// The entry of an exact name, open for reading.
        pub fn by_name_with_options(
            &mut self,
            name: &str,
            options: ZipReadOptions<'_>,
        ) -> ZipResult<ZipFile<'_, R>> {
            let index = self
                .entries
                .iter()
                .position(|entry| entry.name == name.as_bytes())
                .ok_or(ZipError::FileNotFound)?;
            self.by_index_with_options(index, options)
        }
    }

    enum Data<'a, R> {
        Stored(io::Take<&'a mut R>),
        Deflated(DeflateDecoder<io::Take<&'a mut R>>),
    }

    /// An entry being read: its bytes unpacked as they are read.
    pub struct ZipFile<'a, R> {
        name: Vec<u8>,
        data: Data<'a, R>,
        crc: u32,
        size: u64,
        read: u64,
        hasher: crc32fast::Hasher,
    }

    impl<'a, R: Read + Seek> ZipFile<'a, R> {
        fn open(reader: &'a mut R, entry: Entry) -> ZipResult<ZipFile<'a, R>> {
            if entry.flags & 0x0001 != 0 || entry.flags & 0x0040 != 0 {
                return Err(ZipError::UnsupportedArchive("an encrypted entry"));
            }
            if entry.method != 0 && entry.method != 8 {
                return Err(ZipError::UnsupportedArchive(
                    "an entry packed otherwise than with deflate",
                ));
            }
            // The local header agrees with the central directory, by name and packing, so
            // that the entry read is the one a reader of local headers would read.
            reader.seek(SeekFrom::Start(entry.local))?;
            let mut local = [0u8; 30];
            reader.read_exact(&mut local)?;
            if u32_at(&local, 0) != LOCAL {
                return Err(invalid("no local header where the directory says"));
            }
            if u16_at(&local, 8) != entry.method {
                return Err(invalid("a local header that differs from the directory"));
            }
            let name_len = usize::from(u16_at(&local, 26));
            let extra_len = u64::from(u16_at(&local, 28));
            let mut name = vec![0u8; name_len];
            reader.read_exact(&mut name)?;
            if name != entry.name {
                return Err(invalid("a local header that differs from the directory"));
            }
            reader.seek(SeekFrom::Current(extra_len as i64))?;
            let packed = (&mut *reader).take(entry.packed);
            let data = match entry.method {
                0 => {
                    if entry.packed != entry.size {
                        return Err(invalid("a stored entry whose sizes differ"));
                    }
                    Data::Stored(packed)
                }
                _ => Data::Deflated(DeflateDecoder::new(packed)),
            };
            Ok(ZipFile {
                name: entry.name,
                data,
                crc: entry.crc,
                size: entry.size,
                read: 0,
                hasher: crc32fast::Hasher::new(),
            })
        }
    }

    impl<R> ZipFile<'_, R> {
        /// The entry's name as the archive holds it.
        pub fn name_raw(&self) -> &[u8] {
            &self.name
        }

        /// The entry's size unpacked, as the directory says.
        pub fn size(&self) -> u64 {
            self.size
        }
    }

    impl<R: Read> Read for ZipFile<'_, R> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let n = match &mut self.data {
                Data::Stored(data) => data.read(buf)?,
                Data::Deflated(data) => data.read(buf)?,
            };
            self.read += n as u64;
            if self.read > self.size {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "a zip entry longer than its directory says",
                ));
            }
            self.hasher.update(&buf[..n]);
            if n == 0 && !buf.is_empty() {
                if self.read != self.size {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "a zip entry shorter than its directory says",
                    ));
                }
                if self.hasher.clone().finalize() != self.crc {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "a zip entry whose checksum does not match",
                    ));
                }
            }
            Ok(n)
        }
    }
}
