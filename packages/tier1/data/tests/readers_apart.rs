//! The readers as the browser's build has them (release 0.11.0, step 19; open decision #384):
//! with the feature `readers-apart` the Parquet reader and the unpacking of zstd are left out
//! of the engine's file, and a file that needs one is refused by name. The readers' own file
//! of step 19b takes their place. The routine and the test job run this file with the
//! feature on. Without it there is nothing here to run.
#![cfg(feature = "readers-apart")]

use zeff_data::arrow::ArrowFile;
use zeff_data::parquet::ParquetFile;
use zeff_data::reader::{Place, ReadOptions, Reader};
use zeff_diagnostics::Span;
use zeff_testkit::root;

fn r_file(folder: &str, name: &str) -> Vec<u8> {
    let path = root().join("tests/reference/r").join(folder).join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn place(path: &str) -> Place<'_> {
    Place {
        path,
        span: Span::new(0, 0),
        file: "scripts/main.zeff",
    }
}

#[test]
fn a_parquet_file_is_refused_as_one_this_build_does_not_read() {
    let bytes = r_file("parquet_files", "r_frame_snappy.parquet");
    let options = ReadOptions::default();
    let at = place("data/r.parquet");
    let read = ParquetFile.read(&bytes, &options, &at).unwrap_err();
    assert_eq!(read.code, "Z0612");
    assert_eq!(
        read.message,
        "`data/r.parquet` is a Parquet file, which this build of Zeff does not read"
    );
    // The checker's question is refused the same way, so the two never disagree.
    let schema = ParquetFile.schema(&bytes, &options, &at).unwrap_err();
    assert_eq!(schema.message, read.message);
}

#[test]
fn an_arrow_file_packed_with_zstd_is_refused_by_name_and_one_packed_with_lz4_reads() {
    let options = ReadOptions::default();
    let zstd = r_file("arrow_files", "r_frame_zstd.arrow");
    let refused = ArrowFile
        .read(&zstd, &options, &place("data/z.arrow"))
        .unwrap_err();
    assert_eq!(refused.code, "Z0612");
    assert_eq!(
        refused.message,
        "`data/z.arrow` is packed with zstd, which this build of Zeff does not unpack"
    );
    let lz4 = r_file("arrow_files", "r_frame.arrow");
    let read = ArrowFile
        .read(&lz4, &options, &place("data/l.arrow"))
        .unwrap();
    assert_eq!(read.table.rows(), 7);
}
