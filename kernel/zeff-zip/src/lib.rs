//! Zip archives, in pure Rust, the same bytes on every target.
//!
//! A workbook of Excel and a spreadsheet of OpenDocument are zip archives of XML parts. This
//! crate writes the archive of the `.xlsx` files `save` writes (release 0.11.0, step 21), and
//! from step 21b reads the archives the spreadsheet crate opens, in the place of the crate of
//! the same name on crates.io (the workspace's `[patch]`). That crate packs and unpacks with a
//! second implementation of deflate, which would change the bytes of every Parquet file `save`
//! packs with gzip. This one has the engine's own: `miniz_oxide`, through `flate2`.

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
}
