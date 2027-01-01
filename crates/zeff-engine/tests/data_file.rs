//! The sample data file of a build (open decision #384, point 2), from the engine's side: its
//! name, what a build with its data inside writes, and what such a build answers when it is
//! given one. The build that keeps its data apart is tested in the datasets package
//! (`cargo test -p zeff-datasets --features data-apart`) and, as the browser has it, by the
//! worker's tests.

use zeff_engine::data_file;

#[test]
fn the_sample_data_file_is_named_with_the_version_and_the_digest_of_the_checksums() {
    let digest = data_file::digest();
    assert_eq!(digest.len(), 16);
    assert!(
        digest
            .chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
    );
    assert_eq!(
        digest,
        zeff_hash::hash_hex(zeff_datasets::CHECKSUMS.as_bytes())[..16]
    );
    assert_eq!(
        data_file::name(),
        format!("zeff-data-{}-{digest}.bin", zeff_engine::VERSION)
    );
}

#[test]
fn a_build_with_its_data_inside_writes_the_file_and_takes_none() {
    assert!(!data_file::waiting());
    let file = data_file::bytes().expect("this build has its data inside");
    // Every file of every dataset is in it, whole.
    let read = zeff_datasets::read_data_file(&file).expect("the file reads back");
    assert_eq!(
        read.len(),
        2 * zeff_datasets::SHIPPED.len()
            + zeff_datasets::WORKBOOKS.len()
            + zeff_datasets::STATA_FILES.len()
            + zeff_datasets::JSON_FILES.len()
            + zeff_datasets::FIXED_FILES.len()
            + zeff_datasets::ZIP_FILES.len()
            + 3 * zeff_datasets::SAS_FILES.len()
            + zeff_datasets::SPSS_FILES.len()
    );
    assert_eq!(zeff_datasets::verify(&read), Ok(()));
    let carried: usize = read.iter().map(|(_, bytes)| bytes.len()).sum();
    assert!(file.len() > carried && file.len() < carried + 1_000);
    // Given a file, it says in plain words why it takes none.
    assert_eq!(
        data_file::supply(&file),
        Err("this engine has its sample data inside and takes no sample data file".to_string())
    );
    assert_eq!(
        data_file::supply(b"wage,year\n"),
        Err("this is not a sample data file of Zeff".to_string())
    );
    assert!(!data_file::waiting());
}
