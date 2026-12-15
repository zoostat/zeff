//! The sample data file of a build (open decision #384, point 2; Engine and Project
//! Specification, section 2.1, the WebAssembly row).
//!
//! The engine built for the browser leaves the files of the sample datasets out, and they are
//! one file of the same build, which the host fetches after the start and gives to the engine
//! (`zeff_datasets::supply`). This module names that file, writes it from a build that has
//! its data inside, and takes it in a build that has not. Each file in it is checked against
//! the BLAKE3 checksum the engine was built with (`data/CHECKSUMS` of the datasets package).
//!
//! The file is named with the engine's version and with a digest of those checksums, so that
//! two builds whose data differ never share a name.

/// The digest of this engine's sample data: the first sixteen digits of the BLAKE3 hash of
/// the list of checksums, which a build without the data has too.
pub fn digest() -> String {
    zeff_hash::hash_hex(zeff_datasets::CHECKSUMS.as_bytes())[..16].to_string()
}

/// The name of the sample data file of this build, `zeff-data-<version>-<digest>.bin`: what
/// a build with its data inside writes the file as, and what a build that keeps them apart
/// asks for.
pub fn name() -> String {
    format!("zeff-data-{}-{}.bin", crate::VERSION, digest())
}

/// The sample data file of this build: the CSV and the Arrow file of every dataset. `None`
/// from a build that keeps the data apart, which has not the files to write.
pub fn bytes() -> Option<Vec<u8>> {
    zeff_datasets::data_file()
}

/// Give the engine its sample data file. It is taken whole or refused, with the reason in
/// plain words: a file of another build, a damaged file, or an engine that has its data
/// inside. The number of files taken is returned.
pub fn supply(file: &[u8]) -> Result<usize, String> {
    zeff_datasets::supply(file).map_err(|error| error.to_string())
}

/// Whether the engine is still without its sample data: never in a build that has them
/// inside, and not once the sample data file has been given.
pub fn waiting() -> bool {
    zeff_datasets::waiting()
}
