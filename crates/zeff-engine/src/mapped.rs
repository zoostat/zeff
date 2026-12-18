//! A file mapped into memory (Engine and Project Specification, section 8.7): the working
//! copies of the import cache on a desktop, whose columns are then read from the file where
//! they lie, a page at a time as each is used.
//!
//! This is the one place where the engine maps a file, and the one line of it that the
//! compiler cannot check.

use std::io;
use std::path::Path;

/// The file's bytes, mapped for reading alone. They live until the last holder lets go.
///
/// A file of no bytes cannot be mapped and is given as no bytes.
#[allow(unsafe_code)]
pub fn map(path: &Path) -> io::Result<bytes::Bytes> {
    let file = std::fs::File::open(path)?;
    if file.metadata()?.len() == 0 {
        return Ok(bytes::Bytes::new());
    }
    // SAFETY: the mapping is of a file opened for reading and is never written through. What
    // the compiler cannot see is another program changing the file while it is mapped: the
    // bytes read would then change under the reader, and a file cut short would stop the
    // engine at the first page past its end. The engine maps only working copies under
    // `.zeff/cache/`, a folder of its own. It writes each copy whole under another name and
    // moves it into place (`FileSystem::replace`), never writes to one again, and replaces
    // one only by moving a new file over it, which leaves the mapped file as it was until
    // the last mapping of it is gone.
    let map = unsafe { memmap2::Mmap::map(&file)? };
    Ok(bytes::Bytes::from_owner(map))
}
